//! **Descubrir rapido y prioridad al grabar** (28-oct-2026), lo de este
//! equipo. El cable y las cuentas son `pindesk_sincro::baliza`; la guia para
//! Android, `docs/movil-como-camara.md` («Descubrir rápido y prioridad al
//! grabar»).
//!
//! El usuario: «el MOVIL tarda demasiado en saber si el PC esta grabando y
//! no puedo hacer fotos rapido… cuando el PC grabe, modo PRIORITARIO para la
//! grabacion y sus fotos… perder algo seria perder una reunion».
//!
//! Dos hilos que viven lo que la aplicacion (los arranca la presencia):
//!
//! - **`sincro-baliza`** manda la baliza: cada segundo grabando, cada 15 s
//!   sin grabar, y al momento al empezar, pausar, seguir o acabar
//!   ([`cambio_la_grabacion`], desde el aviso a los moviles). Por difusion y
//!   multidifusion en cada red de este equipo, directa a la ultima direccion
//!   de cada aparato del grupo y, grabando sin oir a nadie, a la red entera.
//!   Al arrancar (y al cambiar de red) pregunta: quien la oye contesta con la
//!   suya, directa, y se sabe de el sin esperar a su latido.
//! - **`sincro-baliza-oye`** oye las de los demas: apunta su direccion (la
//!   del datagrama, que es la de verdad aunque el DHCP la haya cambiado), le
//!   dice a la automatica que esta ([`super::presencia::Novedad::Responde`])
//!   y, si este equipo graba, le manda el anuncio de la camara al momento.
//!
//! **Unirse con un codigo** (3-nov-2026, [`buscar_para_unirse`]): mientras
//! alguien teclea el codigo de un grupo en Sincronizar, el oyente pregunta
//! cada segundo con la clave de ese codigo (`pindesk_sincro::emparejar`) y
//! quien contesta es donde llamar. A la vez que mDNS, y sin depender de el.
//!
//! **El modo prioritario** ([`grabando_alguien`]): mientras este equipo o
//! uno del grupo graba, la sincronizacion automatica no arranca nada (ni la
//! vuelta entera, ni las tareas, ni las personas: `automatica`), la sonda va
//! deprisa y la escucha atiende cada llamada en cuanto llega (espera en un
//! `accept` que Windows despierta, sin mirar a cada rato). Y **este equipo se
//! da por ocupado** ([`pindesk_sincro::protocolo::ocupar`]) mientras graba:
//! quien llame para sincronizar oye «ocupado» y vuelve luego, pero las fotos
//! y clips del movil y el `camara_remota` se atienden igual (`suelto` y la
//! camara no tocan lo sincronizado). Al acabar, el chat de la grabacion sale
//! primero (`automatica::grabacion_guardada`) y lo demas detras.
//!
//! **El cortafuegos**: la baliza escucha en UDP [`b::PUERTO_BALIZA`] el mismo
//! programa que ya escucha en TCP 47474; la regla que crea Windows al pulsar
//! «Permitir» en su aviso vale para los dos protocolos. En una red marcada
//! como «Pública» no entra nada: lo explica la guia y
//! `herramientas/cortafuegos-sincro.ps1` pone las reglas a mano.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::{Duration, Instant};

use pindesk_proyecto::vista::DiscoPc;
use pindesk_sincro::baliza::{self as b, Baliza, Diagnostico, Emisor, Interfaz, Oidas, Oyente};
use pindesk_store::Catalogo;

use super::presencia::{self, Novedad};

/// La grabacion de este equipo, como la cuenta la barra de «Grabar clase»
/// (`camara::para_la_baliza`).
pub(crate) struct Local {
    /// El id de la grabacion (`camara_remota.grabacion`).
    pub id: String,
    pub en_pausa: bool,
    /// En que milisegundo va.
    pub ms: i64,
    /// Si la camara del movil esta encendida en la barra.
    pub camara: bool,
}

/// Lo que se sabe del grupo, para el que oye: lo pone el que manda.
#[derive(Clone)]
struct Grupo {
    clave: [u8; 32],
    yo: String,
    miembros: Vec<String>,
}

/// Lo oido de cada aparato del grupo.
struct Oido {
    cuando: Instant,
    baliza: Baliza,
}

static GRUPO: Mutex<Option<Grupo>> = Mutex::new(None);
static OIDOS: Mutex<Option<HashMap<String, Oido>>> = Mutex::new(None);
/// Si este equipo esta grabando ahora (lo apunta el que manda).
static GRABANDO_AQUI: AtomicBool = AtomicBool::new(false);
/// Cambio la grabacion de este equipo: la baliza sale al momento.
static CAMBIO: AtomicBool = AtomicBool::new(false);
/// Cambiaron las redes de este equipo: el oyente se vuelve a apuntar.
static REDES_NUEVAS: AtomicBool = AtomicBool::new(false);

/// **Lo que despierta a quien manda.** Antes miraba cada 50 ms; ahora duerme
/// hasta su latido (un segundo grabando, quince sin grabar) o hasta que le
/// llega algo de esto.
enum Toque {
    /// Contestar directa a quien pregunto (lo dice el oyente).
    Contestar(Ipv4Addr),
    /// Un aparato del grupo contesto a la sonda (la presencia).
    Contesto,
    /// Cambio la grabacion, la red o la identidad: se mira ya.
    Mirar,
}

/// Por donde se despierta a quien manda (lo pone al arrancar).
static TOQUES: Mutex<Option<mpsc::Sender<Toque>>> = Mutex::new(None);

fn tocar(t: Toque) {
    if let Ok(g) = TOQUES.lock()
        && let Some(tx) = g.as_ref()
    {
        let _ = tx.send(t);
    }
}

/// Sin grupo y sin grabar no hay nada que mandar: se mira esto como mucho
/// (por si otro programa cambio la identidad; lo de este proceso despierta).
const SIN_GRUPO: Duration = Duration::from_secs(60);
/// Cada cuanto se vuelven a leer las redes de este equipo (y al cambiar).
const CADA_REDES: Duration = Duration::from_secs(30);
/// Lo que espera el oyente a que llegue algo cuando no se esta uniendo
/// nadie: las balizas de los demas lo despiertan al llegar, y lo demas
/// (redes nuevas, alguien que teclea un codigo) le da un toque
/// ([`despertar_al_oyente`]). Esto es por si el toque no llega.
const OIR_EN_REPOSO: Duration = Duration::from_secs(30);
/// Y mientras alguien se une con un codigo: pregunta cada segundo.
const OIR_UNIENDO: Duration = Duration::from_millis(200);

/// **Quien se esta uniendo con un codigo** (3-nov-2026, `emparejar`): el
/// oyente pregunta cada segundo con la clave que sale del codigo, desde su
/// propio puerto, y lo que contesta el grupo va por `tx`.
struct Uniendo {
    clave: [u8; 32],
    yo: String,
    puerto_tcp: u16,
    tx: mpsc::Sender<pindesk_sincro::emparejar::Encontrado>,
    vuelta: u32,
    ultima: Option<Instant>,
    secuencia: u32,
}

static UNIENDO: Mutex<Option<Uniendo>> = Mutex::new(None);
/// Si el oyente esta abierto (sin el, nadie oiria la respuesta).
static OYENDO: AtomicBool = AtomicBool::new(false);

/// **Buscar al grupo de `clave` por la baliza** mientras no se llame a
/// [`dejar_de_buscar`]. `None` si la baliza no esta oyendo (presencia
/// apagada u otro programa en el puerto): entonces queda solo mDNS.
pub(crate) fn buscar_para_unirse(
    clave: [u8; 32],
    yo: String,
    puerto_tcp: u16,
) -> Option<mpsc::Receiver<pindesk_sincro::emparejar::Encontrado>> {
    if !OYENDO.load(Ordering::SeqCst) {
        return None;
    }
    let (tx, rx) = mpsc::channel();
    {
        let mut u = UNIENDO.lock().ok()?;
        *u = Some(Uniendo {
            clave,
            yo,
            puerto_tcp,
            tx,
            vuelta: 0,
            ultima: None,
            secuencia: 0,
        });
    }
    // El oyente esperaba largo: que pregunte ya.
    despertar_al_oyente();
    Some(rx)
}

/// Si alguien se esta uniendo con un codigo ahora.
fn uniendo() -> bool {
    UNIENDO.lock().is_ok_and(|u| u.is_some())
}

/// **Un toque al oyente**, que espera largo a que llegue algo: un datagrama
/// a su puerto desde este mismo equipo. No es una baliza (ni de nadie), asi
/// que lo tira sin mas; solo sirve para que mire ya lo que tenga que mirar.
fn despertar_al_oyente() {
    if !OYENDO.load(Ordering::SeqCst) {
        return;
    }
    if let Ok(s) = std::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)) {
        let _ = s.send_to(b"PXB-toque", (Ipv4Addr::LOCALHOST, b::PUERTO_BALIZA));
    }
}

/// Se acabo de buscar para unirse (se encontro, o se rindio).
pub(crate) fn dejar_de_buscar() {
    if let Ok(mut u) = UNIENDO.lock() {
        *u = None;
    }
}

/// Si toca, la pregunta de quien se une, **desde el oyente**: la respuesta
/// del grupo va al puerto de la baliza, y asi el cortafuegos la deja entrar
/// como respuesta a nuestra difusion aunque PinDesk no tenga regla.
fn preguntar_para_unirse(o: &Oyente) {
    let Ok(mut u) = UNIENDO.lock() else {
        return;
    };
    let Some(u) = u.as_mut() else {
        return;
    };
    let cada = Duration::from_millis(pindesk_sincro::emparejar::CADA_PREGUNTA_MS as u64);
    if u.ultima.is_some_and(|t| t.elapsed() < cada) {
        return;
    }
    u.ultima = Some(Instant::now());
    u.secuencia = u.secuencia.wrapping_add(1);
    let p = pindesk_sincro::emparejar::pregunta(
        &u.clave,
        &u.yo,
        u.puerto_tcp,
        super::ahora_ms(),
        u.secuencia,
    );
    let destinos = pindesk_sincro::emparejar::destinos(&redes(), u.vuelta);
    let n = o.mandar(&p, &destinos, b::PUERTO_BALIZA);
    if u.vuelta == 0 {
        tracing::info!(n, "baliza: buscando al grupo del codigo tecleado");
    }
    u.vuelta += 1;
}

/// Si lo oido contesta a quien se une: se le pasa y no sigue.
fn respuesta_para_unirse(bytes: &[u8], de: Ipv4Addr) -> bool {
    let Ok(u) = UNIENDO.lock() else {
        return false;
    };
    let Some(u) = u.as_ref() else {
        return false;
    };
    match pindesk_sincro::emparejar::respuesta(bytes, de, &u.clave, &u.yo) {
        Some(e) => {
            tracing::info!(id = %e.id, host = %e.host, puerto = e.puerto, "baliza: contesto uno del grupo del codigo");
            let _ = u.tx.send(e);
            true
        }
        None => false,
    }
}

/// La baliza sale ya, sin esperar a su latido: empezo, se pauso, siguio o
/// acabo la grabacion (lo llama el aviso a los moviles, `camara`).
pub(crate) fn cambio_la_grabacion() {
    CAMBIO.store(true, Ordering::SeqCst);
    tocar(Toque::Mirar);
}

/// Cambio la red (lo dice la automatica): se vuelven a leer las redes y se
/// pregunta otra vez quien esta.
pub(crate) fn cambio_la_red() {
    REDES_NUEVAS.store(true, Ordering::SeqCst);
    tocar(Toque::Mirar);
}

/// Si este equipo graba ahora.
pub(crate) fn grabando_aqui() -> bool {
    GRABANDO_AQUI.load(Ordering::SeqCst)
}

/// **El modo prioritario**: si este equipo, o alguno del grupo que se ha
/// oido hace menos de [`b::VIGENCIA_GRABANDO_MS`], esta grabando.
pub(crate) fn grabando_alguien() -> bool {
    grabando_aqui() || !otros_grabando().is_empty()
}

/// Los aparatos del grupo que graban ahora, segun su baliza.
pub(crate) fn otros_grabando() -> Vec<String> {
    let vigencia = Duration::from_millis(b::VIGENCIA_GRABANDO_MS as u64);
    OIDOS
        .lock()
        .ok()
        .and_then(|o| {
            o.as_ref().map(|o| {
                o.iter()
                    .filter(|(_, x)| x.baliza.graba() && x.cuando.elapsed() < vigencia)
                    .map(|(id, _)| id.clone())
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// Hace cuanto se oyo a alguien del grupo (ms), o `None` si a nadie.
fn oido_hace() -> Option<i64> {
    OIDOS.lock().ok().and_then(|o| {
        o.as_ref()?
            .values()
            .map(|x| x.cuando.elapsed().as_millis() as i64)
            .min()
    })
}

/// Las redes de este equipo; sin ninguna (Windows no contesto), la de la
/// ruta por defecto como si fuera una /24.
fn redes() -> Vec<Interfaz> {
    let mut v: Vec<Interfaz> = pindesk_shell::red::interfaces_ipv4()
        .into_iter()
        .map(|(ip, prefijo)| Interfaz { ip, prefijo })
        .collect();
    if v.is_empty()
        && let Some(ip) = super::ip_local().and_then(|t| t.parse::<Ipv4Addr>().ok())
    {
        v.push(Interfaz { ip, prefijo: 24 });
    }
    v
}

/// Las ultimas direcciones conocidas de los demas del grupo.
fn conocidas(raiz: &Path, g: &Grupo) -> Vec<Ipv4Addr> {
    super::leer_direcciones(raiz)
        .into_iter()
        .filter(|(id, ..)| *id != g.yo && g.miembros.contains(id))
        .filter_map(|(_, h, _)| h.parse().ok())
        .collect()
}

/// Arranca los dos hilos. Lo llama la presencia, con la puerta ya abierta.
pub(crate) fn instalar(raiz: PathBuf, puerto_tcp: u16) {
    let (tx, rx) = mpsc::channel::<Toque>();
    if let Ok(mut t) = TOQUES.lock() {
        *t = Some(tx.clone());
    }
    // La identidad (unirse, salir, un aparato nuevo en el grupo) avisa al
    // guardarse; la sonda, cuando contesta alguno.
    let t = tx.clone();
    pindesk_proyecto::identidad::al_cambiar(move || {
        let _ = t.send(Toque::Mirar);
    });
    let t = tx.clone();
    presencia::oir_con(move |n| match n {
        Novedad::Responde(_, true) => t.send(Toque::Contesto).is_ok(),
        _ => true,
    });
    let r = raiz.clone();
    let mandar = std::thread::Builder::new()
        .name("sincro-baliza".into())
        .spawn(move || {
            // En los nucleos eficientes (EcoQoS): no tiene prisa.
            pindesk_sistema::hilo_de_fondo();
            mandar(&r, puerto_tcp, rx)
        });
    let oir = std::thread::Builder::new()
        .name("sincro-baliza-oye".into())
        .spawn(move || {
            // En los nucleos eficientes (EcoQoS): no tiene prisa.
            pindesk_sistema::hilo_de_fondo();
            oir(&raiz, tx)
        });
    if mandar.is_err() || oir.is_err() {
        tracing::warn!("no se pudo lanzar la baliza: se descubre solo por mDNS y la sonda");
    }
}

/// Lo de la grabacion de este equipo en cada vuelta del que manda.
struct Grabacion {
    desde: Instant,
    /// Si se oyo a alguien del grupo desde que empezo.
    oido: bool,
    /// Si ya se dijo al usuario que no aparece nadie.
    diagnosticada: bool,
    /// Si este equipo se dio por ocupado (y hay que soltarlo al acabar).
    ocupado: bool,
}

fn mandar(raiz: &Path, puerto_tcp: u16, toques: mpsc::Receiver<Toque>) {
    let mut ritmo = b::Ritmo::default();
    let mut secuencia: u32 = 0;
    let mut identidad =
        pindesk_proyecto::identidad::Leida::nueva(raiz, &super::nombre_del_equipo());
    let mut grupo: Option<Grupo> = None;
    let mut redes_leidas: Option<Instant> = None;
    // Las que se pidieron al abrir el emisor (puede que alguna no se
    // dejara abrir: no por eso se reabre cada medio minuto).
    let mut redes_pedidas: Vec<Interfaz> = Vec::new();
    let mut emisor: Option<Emisor> = None;
    let mut preguntar = true;
    let mut grabacion: Option<Grabacion> = None;
    let disco = DiscoPc::nuevo(raiz);
    // Lo que dice la sonda TCP: si alguno contesta en su ultima direccion,
    // no hace falta decir nada aunque su PinDesk no mande balizas (uno de
    // antes).
    let mut contesto: Option<Instant> = None;
    let mut espera = Duration::ZERO;
    loop {
        // **Duerme hasta su hora o hasta un toque** (antes, cada 50 ms).
        let primero = toques.recv_timeout(espera).ok();
        let mut a_quien: Vec<Ipv4Addr> = Vec::new();
        for t in primero
            .into_iter()
            .chain(std::iter::from_fn(|| toques.try_recv().ok()))
        {
            match t {
                Toque::Contestar(ip) => a_quien.push(ip),
                Toque::Contesto => contesto = Some(Instant::now()),
                Toque::Mirar => {}
            }
        }
        // El grupo, solo si cambio la identidad: sin grupo no hay a quien
        // llamar.
        let (id, releida) = identidad.al_dia();
        if releida {
            grupo = id.and_then(|id| {
                let codigo = id.codigo.clone().filter(|c| !c.trim().is_empty())?;
                Some(Grupo {
                    clave: pindesk_sincro::codigo::clave_de_grupo(&codigo),
                    yo: id.yo.id.clone(),
                    miembros: id.miembros.iter().map(|m| m.id.clone()).collect(),
                })
            });
            if let Ok(mut g) = GRUPO.lock() {
                *g = grupo.clone();
            }
        }
        // Las redes, cada medio minuto o al cambiar, y solo con grupo (sin
        // el no se manda nada; el oyente lee las suyas al abrirse).
        let nuevas = REDES_NUEVAS.swap(false, Ordering::SeqCst);
        if grupo.is_none() {
            if nuevas {
                OYENTE_DE_NUEVO.store(true, Ordering::SeqCst);
                despertar_al_oyente();
            }
            emisor = None;
            redes_leidas = None;
        } else if nuevas || redes_leidas.is_none_or(|l| l.elapsed() >= CADA_REDES) {
            redes_leidas = Some(Instant::now());
            let ahora = redes();
            if nuevas || emisor.is_none() || redes_pedidas != ahora {
                emisor = Emisor::nuevo(b::PUERTO_BALIZA, &ahora).ok();
                redes_pedidas = ahora.clone();
                // Red nueva: se pregunta otra vez quien esta, y el oyente se
                // apunta a la multidifusion en las nuevas.
                preguntar = true;
                OYENTE_DE_NUEVO.store(true, Ordering::SeqCst);
                despertar_al_oyente();
                tracing::info!(redes = ?ahora, "baliza: redes de este equipo");
            }
        }
        let local = super::camara::para_la_baliza(super::ahora_ms());
        let graba = local.is_some();
        let cambio = CAMBIO.swap(false, Ordering::SeqCst) | (graba != grabando_aqui());
        GRABANDO_AQUI.store(graba, Ordering::SeqCst);
        // **Ocupado mientras se graba**: quien llame para sincronizar, que
        // vuelva luego; las fotos y la camara se atienden igual.
        match (&mut grabacion, graba) {
            (None, true) => {
                tracing::info!("baliza: grabando, modo prioritario");
                grabacion = Some(Grabacion {
                    desde: Instant::now(),
                    oido: false,
                    diagnosticada: false,
                    ocupado: false,
                });
            }
            (Some(g), false) => {
                if g.ocupado {
                    pindesk_sincro::protocolo::soltar(&disco);
                }
                grabacion = None;
                tracing::info!("baliza: acabo la grabacion, fin del modo prioritario");
            }
            _ => {}
        }
        if let Some(g) = grabacion.as_mut()
            && !g.ocupado
        {
            // Si habia una vuelta en marcha, se reintenta hasta que acabe.
            g.ocupado = pindesk_sincro::protocolo::ocupar(&disco);
        }
        // Lo siguiente: grabando, cada segundo (el latido, el barrido, el
        // diagnostico y volver a ocupar); sin grupo y sin grabar, nada.
        espera = if graba {
            Duration::from_millis(b::CADA_GRABANDO_MS)
        } else if grupo.is_some() {
            // Con grupo y sin emisor (no se dejo abrir): se reintenta con
            // las redes.
            CADA_REDES
        } else {
            SIN_GRUPO
        };
        let (Some(grupo), Some(emisor)) = (grupo.as_ref(), emisor.as_ref()) else {
            continue;
        };
        let ahora = super::ahora_ms();
        let paquete = |pregunta: bool, secuencia: u32| {
            let mut banderas = 0;
            if pregunta {
                banderas |= b::PREGUNTA;
            }
            let (grabacion, ms_actual) = match &local {
                Some(l) => {
                    banderas |= b::GRABANDO;
                    if l.en_pausa {
                        banderas |= b::EN_PAUSA;
                    }
                    if l.camara {
                        banderas |= b::CAMARA;
                    }
                    (l.id.clone(), l.ms)
                }
                None => (String::new(), 0),
            };
            Baliza {
                etiqueta: b::etiqueta_cruda(&grupo.clave),
                id: grupo.yo.clone(),
                puerto: puerto_tcp,
                reloj: ahora,
                secuencia,
                banderas,
                grabacion,
                ms_actual,
            }
            .escribir(&grupo.clave)
        };
        // A quien pregunto, directa.
        if !a_quien.is_empty() {
            secuencia = secuencia.wrapping_add(1);
            emisor.a(&paquete(false, secuencia), &a_quien);
        }
        if ritmo.toca(ahora, graba, cambio || preguntar) {
            secuencia = secuencia.wrapping_add(1);
            let p = paquete(preguntar, secuencia);
            preguntar = false;
            emisor.difundir(&p);
            emisor.a(&p, &conocidas(raiz, grupo));
        }
        let hace = oido_hace();
        if ritmo.toca_barrer(ahora, graba, hace) {
            let conocidas = conocidas(raiz, grupo);
            secuencia = secuencia.wrapping_add(1);
            let p = paquete(true, secuencia);
            let mut n = 0;
            for red in emisor.redes() {
                n += emisor.a(&p, &b::barrido(&red, &conocidas));
            }
            tracing::info!(n, "baliza: grabando sin oir a nadie, se barre la red");
        }
        if let Some(g) = grabacion.as_mut() {
            g.oido |= hace.is_some_and(|h| h < g.desde.elapsed().as_millis() as i64)
                || contesto.is_some_and(|c| c >= g.desde);
            if !g.diagnosticada {
                let d = b::diagnosticar(
                    g.desde.elapsed().as_millis() as i64,
                    g.oido,
                    &emisor.redes(),
                    &conocidas(raiz, grupo),
                );
                if d != Diagnostico::Bien {
                    g.diagnosticada = true;
                    decir(d);
                }
            }
        }
        // Con grupo: hasta la siguiente baliza (quince segundos sin grabar)
        // o hasta volver a mirar las redes, lo que llegue antes.
        let latido = Duration::from_millis(ritmo.falta(super::ahora_ms(), graba) as u64);
        let redes_en =
            redes_leidas.map_or(Duration::ZERO, |l| CADA_REDES.saturating_sub(l.elapsed()));
        espera = espera.min(latido).min(redes_en);
    }
}

/// Se le dice al usuario, una vez por grabacion, que no aparece el movil.
fn decir(d: Diagnostico) {
    let clave = match d {
        Diagnostico::Bien => return,
        Diagnostico::OtraRed => "baliza-movil-otra-red",
        Diagnostico::Aislados => "baliza-movil-aislado",
    };
    let texto = Catalogo::nuevo(crate::salida::idioma_actual()).t(clave);
    tracing::warn!(
        ?d,
        "baliza: grabando y sin ningun aparato del grupo a la vista"
    );
    presencia::difundir(Novedad::Registro(texto.clone()));
    super::al_movil::avisar(texto);
}

/// El oyente se vuelve a abrir (redes nuevas).
static OYENTE_DE_NUEVO: AtomicBool = AtomicBool::new(false);

fn oir(raiz: &Path, contestar: mpsc::Sender<Toque>) {
    let mut oidas = Oidas::default();
    let mut buf = [0u8; b::TOPE];
    // A quien ya se contesto hace poco: una pregunta llega por tres caminos.
    let mut contestados: HashMap<Ipv4Addr, Instant> = HashMap::new();
    // Quien ya tiene el anuncio de esta grabacion, en que direccion.
    let mut avisados: HashMap<String, IpAddr> = HashMap::new();
    let mut oyente: Option<Oyente> = None;
    let mut fallo: Option<Instant> = None;
    // Lo que espera ahora cada `oir`: largo, salvo uniendose alguien.
    let mut tope: Option<Duration> = None;
    loop {
        if OYENTE_DE_NUEVO.swap(false, Ordering::SeqCst) {
            oyente = None;
        }
        if oyente.is_none() {
            let reintentar = Duration::from_secs(30);
            if let Some(f) = fallo.filter(|f| f.elapsed() < reintentar) {
                // Dormir lo que falta de una vez, no a trozos de 500 ms.
                std::thread::sleep(reintentar.saturating_sub(f.elapsed()));
                continue;
            }
            match Oyente::abrir(b::PUERTO_BALIZA, &redes()) {
                Ok(o) => {
                    oyente = Some(o);
                    tope = None;
                    fallo = None;
                    OYENDO.store(true, Ordering::SeqCst);
                }
                Err(e) => {
                    OYENDO.store(false, Ordering::SeqCst);
                    // Otro programa en el puerto (otro PinDesk abierto): sin
                    // oir, se sigue mandando y quedan mDNS y la sonda.
                    tracing::warn!(?e, puerto = b::PUERTO_BALIZA, "baliza: no se puede oir");
                    fallo = Some(Instant::now());
                    continue;
                }
            }
        }
        let Some(o) = oyente.as_ref() else {
            continue;
        };
        let quiero = if uniendo() {
            OIR_UNIENDO
        } else {
            OIR_EN_REPOSO
        };
        if tope != Some(quiero) && o.esperar(quiero).is_ok() {
            tope = Some(quiero);
        }
        preguntar_para_unirse(o);
        let (n, de) = match o.oir(&mut buf) {
            Ok(Some(x)) => x,
            Ok(None) => continue,
            Err(e) => {
                tracing::info!(?e, "baliza: el oyente fallo, se vuelve a abrir");
                oyente = None;
                fallo = Some(Instant::now());
                continue;
            }
        };
        if let IpAddr::V4(ip) = de.ip()
            && respuesta_para_unirse(&buf[..n], ip)
        {
            continue;
        }
        let Some(g) = GRUPO.lock().ok().and_then(|g| g.clone()) else {
            continue;
        };
        let Ok(baliza) = Baliza::leer(&buf[..n], &g.clave) else {
            continue;
        };
        if baliza.id == g.yo || !oidas.admitir(&baliza, super::ahora_ms()) {
            continue;
        }
        let IpAddr::V4(ip) = de.ip() else {
            continue;
        };
        if baliza.pregunta()
            && contestados
                .get(&ip)
                .is_none_or(|t| t.elapsed().as_secs() >= 1)
        {
            contestados.insert(ip, Instant::now());
            let _ = contestar.send(Toque::Contestar(ip));
        }
        // Firmada con la clave del grupo pero de alguien que aun no esta en
        // la lista (se acaba de unir en otro aparato): que lo vea la sonda.
        if !g.miembros.contains(&baliza.id) {
            presencia::sondear_ya();
            continue;
        }
        oido(raiz, &baliza, ip, &mut avisados);
    }
}

/// Lo que se hace con la baliza de uno del grupo.
fn oido(raiz: &Path, baliza: &Baliza, ip: Ipv4Addr, avisados: &mut HashMap<String, IpAddr>) {
    let host = ip.to_string();
    let puerto = if baliza.puerto == 0 {
        pindesk_sincro::PUERTO
    } else {
        baliza.puerto
    };
    let antes = OIDOS.lock().ok().and_then(|mut o| {
        o.get_or_insert_with(HashMap::new).insert(
            baliza.id.clone(),
            Oido {
                cuando: Instant::now(),
                baliza: baliza.clone(),
            },
        )
    });
    // Su direccion de verdad, aunque el DHCP le haya dado otra.
    let ya = super::leer_direcciones(raiz)
        .into_iter()
        .any(|(i, h, p)| i == baliza.id && h == host && p == puerto);
    if !ya {
        tracing::info!(id = %baliza.id, %host, puerto, "baliza: direccion nueva de un aparato del grupo");
        super::apuntar_direccion(raiz, &baliza.id, &host, puerto);
        presencia::difundir(Novedad::Identidad);
    }
    // Para la automatica: esta, sin esperar a la sonda. Una vez por
    // aparicion (o si cambio de sitio), no a cada latido.
    let reaparece = antes
        .as_ref()
        .is_none_or(|a| a.cuando.elapsed() > Duration::from_secs(30));
    if reaparece || !ya {
        presencia::difundir(Novedad::Responde(baliza.id.clone(), true));
    }
    let empezo_a_grabar = baliza.graba() && antes.as_ref().is_none_or(|a| !a.baliza.graba());
    if empezo_a_grabar {
        tracing::info!(id = %baliza.id, grabacion = %baliza.grabacion, "baliza: otro aparato del grupo graba");
        presencia::difundir(Novedad::Registro(super::texto(
            "sinc-grabando-otro",
            &[("grabacion", &baliza.grabacion)],
        )));
    }
    // **Este equipo graba**: quien aparece (o cambia de sitio) recibe el
    // anuncio de la camara al momento, sin esperar a que pregunte.
    if grabando_aqui() {
        if avisados.get(&baliza.id) != Some(&IpAddr::V4(ip)) {
            avisados.insert(baliza.id.clone(), IpAddr::V4(ip));
            super::camara::avisar_ya(raiz);
        }
    } else {
        avisados.clear();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_oir_a_nadie_no_graba_nadie() {
        // Caso negativo: sin balizas, el modo prioritario depende solo de
        // este equipo.
        if let Ok(mut o) = OIDOS.lock() {
            *o = None;
        }
        assert!(otros_grabando().is_empty());
        assert_eq!(grabando_alguien(), grabando_aqui());
    }

    #[test]
    fn una_baliza_de_grabando_caduca_sola() {
        let viejo = Instant::now()
            .checked_sub(Duration::from_millis(b::VIGENCIA_GRABANDO_MS as u64 + 500))
            .unwrap();
        let grabando = Baliza {
            id: "tel".into(),
            banderas: b::GRABANDO,
            ..Default::default()
        };
        if let Ok(mut o) = OIDOS.lock() {
            let m = o.get_or_insert_with(HashMap::new);
            m.insert(
                "tel".into(),
                Oido {
                    cuando: Instant::now(),
                    baliza: grabando.clone(),
                },
            );
        }
        assert_eq!(otros_grabando(), ["tel"]);
        if let Ok(mut o) = OIDOS.lock() {
            o.get_or_insert_with(HashMap::new).insert(
                "tel".into(),
                Oido {
                    cuando: viejo,
                    baliza: grabando,
                },
            );
        }
        // El movil se apago grabando: a los cuatro segundos ya no cuenta.
        assert!(otros_grabando().is_empty());
        if let Ok(mut o) = OIDOS.lock() {
            *o = None;
        }
    }
}
