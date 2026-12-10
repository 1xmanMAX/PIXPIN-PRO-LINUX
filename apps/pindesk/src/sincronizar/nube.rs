//! **La nube de los chats compartidos, en el PC** (1-nov-2026).
//!
//! Lo de dentro —el protocolo, los deltas de trazos, juntar, «Sin
//! conexión»— esta en `pindesk_sincro::nube`, sin ventanas y probado alli
//! (tambien contra la nube de referencia). Aqui:
//!
//! - **Los ajustes**: la direccion de la web (`sincro/nube/ajustes.json`,
//!   que no viaja) y la llave `pxn_…` del aparato, cifrada con DPAPI en
//!   `%LOCALAPPDATA%\PinDesk\claves\nube.clave` como las de la IA.
//! - **El hilo de la nube**, que vive lo que la aplicacion: cuando Windows
//!   avisa de un cambio bajo `proyectos\` (o cada cinco minutos, por si no
//!   avisa) mira si cambio algo en la carpeta de un chat de la nube y,
//!   cuando lleva unos segundos quieto, sube (solo lo que cambio). La
//!   direccion y la llave se leen al guardarlas, no a cada vuelta. Otro hilo espera
//!   las novedades con la conexion abierta (`novedades?espera=25`) y baja en
//!   cuanto otro sube. Sin red, espera creciente (`reintentos`).
//! - **Lo que ve la ventana**: el estado de cada chat (subiendo, al dia,
//!   sin red) para la chapa de la lista, y el modo (Local o Nube) de cada
//!   chat compartido.
//! - **«En línea / Sin conexión»** de los visores ([`documento`]).
//!
//! Los chats propios siguen solo por la red local.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use pindesk_proyecto::vista::DiscoPc;
use pindesk_sincro::compartidos::CompartidosEnDisco;
use pindesk_sincro::nube::cliente::{Contestado, FalloNube, LIMITE_EN_MEMORIA, Nube, Transporte};
use pindesk_sincro::nube::estado::{self, ChatsEnLaNube, EstadoDeChat, Modo};
use pindesk_sincro::nube::sin_conexion::SinConexion;
use pindesk_sincro::nube::vuelta::{self, Opciones};
use pindesk_sincro::reintentos;
use serde::{Deserialize, Serialize};

/// El fichero de la llave, junto a las de la IA.
const FICHERO_LLAVE: &str = "nube.clave";
/// Cada cuanto se vuelve a mirar un chat de la nube que cambio y aun no
/// subio (porque no lleva [`QUIETO`] quieto, o porque la vuelta fallo).
const MIRAR_CADA: Duration = Duration::from_secs(3);
/// **Lo demas, por el aviso de Windows** (`vigia_carpeta`, compartido con la
/// automatica): sin cambios en `proyectos\` no se recorre ninguna carpeta.
/// Y por si el aviso no llega (una unidad de red, un USB), cada esto.
const RESPALDO: Duration = Duration::from_secs(5 * 60);
/// Sin configurar y con la sesion bloqueada (`pindesk_sistema::presencia`),
/// cada esto; al desbloquear se mira ya.
const SIN_CONFIGURAR_EN_REPOSO: Duration = Duration::from_secs(30 * 60);
/// Cada cuanto se vuelven a leer la direccion y la llave aunque nadie las
/// cambie desde aqui (los ajustes avisan al guardarse: [`despertar`]).
const RELEER_AJUSTES: Duration = Duration::from_secs(5 * 60);
/// Cuanto tiene que llevar quieto un chat para subirlo (juntar cambios).
const QUIETO: Duration = Duration::from_secs(4);
/// Cada cuanto se baja aunque no llegue ninguna novedad.
const BAJAR_CADA: Duration = Duration::from_secs(10 * 60);

// ------------------------------------------------------------------ ajustes

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Ajustes {
    direccion: String,
}

fn sincro(raiz: &Path) -> PathBuf {
    raiz.join("sincro")
}

fn ruta_ajustes(raiz: &Path) -> PathBuf {
    estado::carpeta(&sincro(raiz)).join("ajustes.json")
}

fn leer_ajustes(raiz: &Path) -> Ajustes {
    std::fs::read_to_string(ruta_ajustes(raiz))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// La direccion de la web de la nube (sin barra final), o vacia.
pub(crate) fn direccion(raiz: &Path) -> String {
    leer_ajustes(raiz).direccion
}

/// Si una direccion se puede usar: `https://`, o `http://` hacia este
/// equipo (una nube de pruebas).
pub(crate) fn direccion_valida(d: &str) -> bool {
    pindesk_ia::nube::http::partir(d.trim()).is_some()
}

fn llave() -> Option<String> {
    let f = pindesk_ia::nube::claves::carpeta()?.join(FICHERO_LLAVE);
    let claro = pindesk_ia::nube::claves::descifrar(&std::fs::read(f).ok()?).ok()?;
    String::from_utf8(claro)
        .ok()
        .filter(|l| !l.trim().is_empty())
}

/// La llave enmascarada, para ensenarla (`pxn…a1b2`).
pub(crate) fn llave_a_la_vista() -> Option<String> {
    llave().map(|l| pindesk_ia::nube::claves::enmascarar(&l))
}

/// **Guarda los ajustes**: la direccion y, si viene, la llave (cifrada).
pub(crate) fn guardar(raiz: &Path, direccion: &str, llave: Option<&str>) -> Result<(), String> {
    let direccion = direccion.trim().trim_end_matches('/').to_string();
    if !direccion.is_empty() && !direccion_valida(&direccion) {
        return Err("direccion".into());
    }
    if let Some(l) = llave.map(str::trim).filter(|l| !l.is_empty()) {
        if !pindesk_sincro::nube::llave_valida(l) {
            return Err("llave".into());
        }
        let carpeta = pindesk_ia::nube::claves::carpeta().ok_or("LOCALAPPDATA")?;
        std::fs::create_dir_all(&carpeta).map_err(|e| e.to_string())?;
        let cifrado = pindesk_ia::nube::claves::cifrar(l.as_bytes())?;
        pindesk_sincro::disco::escribir_atomico(&carpeta.join(FICHERO_LLAVE), &cifrado)
            .map_err(|e| e.to_string())?;
    }
    let t = serde_json::to_vec_pretty(&Ajustes { direccion }).map_err(|e| e.to_string())?;
    pindesk_sincro::disco::escribir_atomico(&ruta_ajustes(raiz), &t).map_err(|e| e.to_string())?;
    despertar();
    Ok(())
}

/// Olvida la llave de este aparato.
pub(crate) fn olvidar_llave() {
    if let Some(c) = pindesk_ia::nube::claves::carpeta() {
        let _ = std::fs::remove_file(c.join(FICHERO_LLAVE));
    }
    despertar();
}

/// Suena al guardar los ajustes, olvidar la llave o pedir una vuelta
/// ([`despertar`]): lo que tiene leido [`conexion`] se vuelve a leer.
static AJUSTES: pindesk_sistema::campana::Campana = pindesk_sistema::campana::Campana::nueva();

/// La conexion leida la ultima vez: de que raiz, con que numero de
/// [`AJUSTES`] y cuando.
type Leida = (PathBuf, u64, Instant, Option<(String, String)>);

static CONEXION: Mutex<Option<Leida>> = Mutex::new(None);

fn leer_conexion(raiz: &Path) -> Option<(String, String)> {
    let d = direccion(raiz);
    if d.is_empty() {
        return None;
    }
    Some((d, llave()?))
}

/// **La direccion y la llave**, sin ir al disco (ni a DPAPI) cada vez: se
/// releen cuando suenan los [`AJUSTES`] o pasado [`RELEER_AJUSTES`].
fn conexion(raiz: &Path) -> Option<(String, String)> {
    let v = AJUSTES.version();
    let mut g = CONEXION.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((r, version, cuando, valor)) = g.as_ref()
        && r == raiz
        && *version == v
        && cuando.elapsed() < RELEER_AJUSTES
    {
        return valor.clone();
    }
    let valor = leer_conexion(raiz);
    *g = Some((raiz.to_path_buf(), v, Instant::now(), valor.clone()));
    valor
}

/// La conexion, solo si Sincronizar se puede usar (el catalogo,
/// docs/licencias.md). Si no, los hilos esperan como sin configurar: lo ya
/// bajado sigue en el disco y se ve igual.
fn conexion_con_pro(raiz: &Path) -> Option<(String, String)> {
    if !pindesk_cuenta::puede(pindesk_cuenta::ids::SINCRONIZAR) {
        return None;
    }
    conexion(raiz)
}

/// Si hay direccion y llave.
pub(crate) fn configurada(raiz: &Path) -> bool {
    conexion(raiz).is_some()
}

// ---------------------------------------------------------------- transporte

/// **WinHTTP**, el de la IA (`pindesk_ia::nube::http::pedir`): el TLS y el
/// proxy del sistema. El JSON de la API se lee entero, como mucho
/// [`LIMITE_EN_MEMORIA`]; los objetos (hasta 512 MB) suben y bajan a trozos
/// (9-nov-2026: antes se juntaban enteros en memoria, hasta 600 MB).
struct WinHttp;

fn contestado(
    r: Result<pindesk_ia::nube::http::Respuesta, pindesk_ia::nube::http::Fallo>,
) -> Result<Contestado, String> {
    use pindesk_ia::nube::http::Fallo;
    match r {
        Ok(r) => Ok(Contestado {
            codigo: r.codigo as u16,
            cuerpo: r.cuerpo,
        }),
        Err(Fallo::Http { codigo, cuerpo, .. }) => Ok(Contestado {
            codigo: codigo as u16,
            cuerpo: cuerpo.into_bytes(),
        }),
        Err(Fallo::Red(m)) => Err(m),
    }
}

impl Transporte for WinHttp {
    fn enviar(
        &self,
        metodo: &str,
        url: &str,
        cabeceras: &[(&'static str, String)],
        cuerpo: &[u8],
        _tiempo: Duration,
    ) -> Result<Contestado, String> {
        contestado(pindesk_ia::nube::http::pedir(
            metodo,
            url,
            cabeceras,
            cuerpo,
            LIMITE_EN_MEMORIA,
        ))
    }

    fn subir_desde(
        &self,
        metodo: &str,
        url: &str,
        cabeceras: &[(&'static str, String)],
        fuente: &mut dyn std::io::Read,
        largo: u64,
        _tiempo: Duration,
    ) -> Result<Contestado, String> {
        contestado(pindesk_ia::nube::http::pedir_desde(
            metodo,
            url,
            cabeceras,
            fuente,
            largo,
            LIMITE_EN_MEMORIA,
        ))
    }

    fn bajar_en(
        &self,
        url: &str,
        cabeceras: &[(&'static str, String)],
        destino: &mut dyn std::io::Write,
        _tiempo: Duration,
    ) -> Result<Contestado, String> {
        use pindesk_ia::motor::Seguir;
        use pindesk_ia::nube::http::{Fallo, bajar_a_trozos};
        let mut al_escribir = None;
        let r = bajar_a_trozos(url, cabeceras, &mut |t| match destino.write_all(t) {
            Ok(()) => Seguir::Si,
            Err(e) => {
                al_escribir = Some(e.to_string());
                Seguir::Parar
            }
        });
        if let Some(e) = al_escribir {
            return Err(super::texto(
                "sinc-err-escribir-bajada",
                &[("error", &e.to_string())],
            ));
        }
        match r {
            Ok(_) => Ok(Contestado {
                codigo: 200,
                cuerpo: Vec::new(),
            }),
            Err(Fallo::Http { codigo, cuerpo, .. }) => Ok(Contestado {
                codigo: codigo as u16,
                cuerpo: cuerpo.into_bytes(),
            }),
            Err(Fallo::Red(m)) => Err(m),
        }
    }
}

// ------------------------------------------------------------------ estado

/// Como va un chat de la nube, para la chapa de la lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EstadoNube {
    Subiendo,
    AlDia,
    SinRed,
    /// La llave no vale o no deja: hay que mirar los ajustes.
    Llave,
}

#[derive(Default)]
struct Compartido {
    /// Por chat.
    estados: HashMap<String, EstadoNube>,
    /// Chats con una novedad que bajar.
    pendientes: BTreeSet<String>,
    /// Algo pidio una vuelta ya (ajustes, modo, volver a en linea).
    despierto: bool,
    /// Cambio algo bajo `proyectos\` (el aviso de Windows).
    carpetas: bool,
    /// La ultima prueba de la conexion (para Ajustes).
    ultimo: Option<Result<String, String>>,
}

fn compartido() -> &'static (Mutex<Compartido>, Condvar) {
    static C: OnceLock<(Mutex<Compartido>, Condvar)> = OnceLock::new();
    C.get_or_init(|| (Mutex::new(Compartido::default()), Condvar::new()))
}

fn con<T>(f: impl FnOnce(&mut Compartido) -> T) -> T {
    let mut g = compartido().0.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut g)
}

/// Que el hilo de la nube de una vuelta ya.
pub(crate) fn despertar() {
    AJUSTES.tocar();
    con(|c| c.despierto = true);
    compartido().1.notify_all();
}

fn poner_estado(chat: &str, e: EstadoNube) {
    let cambio = con(|c| c.estados.insert(chat.to_string(), e) != Some(e));
    if cambio {
        crate::ventana_chat::refrescar();
    }
}

/// El estado del chat de la nube de esta ficha, o `None` si no va por la nube.
pub(crate) fn estado_de_ficha(raiz: &Path, ficha: &str) -> Option<EstadoNube> {
    let chat = pindesk_proyecto::vista::chat_de_ficha(raiz, ficha)?;
    if modo(raiz, &chat) != Modo::Nube {
        return None;
    }
    Some(
        con(|c| c.estados.get(&chat).copied()).unwrap_or(if configurada(raiz) {
            EstadoNube::Subiendo
        } else {
            EstadoNube::SinRed
        }),
    )
}

/// Lo que dijo la ultima vez la nube al probarla (Ajustes).
pub(crate) fn ultimo_saludo() -> Option<Result<String, String>> {
    con(|c| c.ultimo.clone())
}

// -------------------------------------------------------------------- modos

/// Por donde va un chat compartido.
pub(crate) fn modo(raiz: &Path, chat: &str) -> Modo {
    if raiz.as_os_str().is_empty() {
        return Modo::Local;
    }
    ChatsEnLaNube::leer(&sincro(raiz)).modo(chat)
}

/// Cambia por donde va un chat compartido.
pub(crate) fn poner_modo(raiz: &Path, chat: &str, m: Modo) -> std::io::Result<()> {
    estado::cambiar_chats(&sincro(raiz), |c| c.poner(chat, m))?;
    if m == Modo::Local {
        con(|c| c.estados.remove(chat));
    }
    crate::ventana_chat::refrescar();
    despertar();
    Ok(())
}

// --------------------------------------------------------------- el hilo

/// La firma de la carpeta de un chat: cuantos ficheros, el mayor tamano y
/// la ultima fecha. Barata: no lee nada, solo mira.
fn firma_de(dir: &Path) -> (u64, u64, u128) {
    let mut f = (0u64, 0u64, 0u128);
    let mut pila = vec![dir.to_path_buf()];
    while let Some(d) = pila.pop() {
        let Ok(l) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in l.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                pila.push(e.path());
            } else {
                f.0 += 1;
                f.1 = f.1.wrapping_add(m.len());
                let t = m
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_millis());
                f.2 = f.2.max(t);
            }
        }
    }
    f
}

fn carpeta_del_chat(d: &DiscoPc, raiz: &Path, chat: &str) -> Option<PathBuf> {
    d.ficha_de(chat)
        .map(|f| pindesk_proyecto::almacen::carpeta(raiz, &f.id))
}

fn disco(raiz: &Path) -> DiscoPc {
    DiscoPc::nuevo(raiz).con_avisos(|c| {
        if c != pindesk_sincro::disco::Cambio::Identidad {
            crate::ventana_chat::refrescar();
            crate::tareas::refrescar();
            // Y los lectores de PDF y Office abiertos: las capas y los
            // comentarios que acaban de llegar se ven sin esperar.
            crate::lector_pdf::despertar_todos();
        }
    })
}

/// **Arranca la nube** (al arrancar la aplicacion, con la presencia).
pub(crate) fn instalar(raiz: PathBuf) {
    static UNA: OnceLock<()> = OnceLock::new();
    if UNA.set(()).is_err() {
        return;
    }
    let r = raiz.clone();
    let _ = std::thread::Builder::new()
        .name("nube".into())
        .spawn(move || {
            // En los nucleos eficientes (EcoQoS): no tiene prisa.
            pindesk_sistema::hilo_de_fondo();
            bucle(r)
        });
    let _ = std::thread::Builder::new()
        .name("nube-novedades".into())
        .spawn(move || {
            // En los nucleos eficientes (EcoQoS): no tiene prisa.
            pindesk_sistema::hilo_de_fondo();
            novedades(raiz)
        });
}

/// Presenta la persona de este aparato si la nube aun no la conoce.
fn presentarse(raiz: &Path, n: &Nube<'_>, h: &pindesk_sincro::nube::tipos::Hola) {
    let d = DiscoPc::nuevo(raiz);
    let Ok(yo) = CompartidosEnDisco::nuevo(raiz).yo_de(&d) else {
        return;
    };
    if h.aparato.persona.as_deref() == Some(yo.id.as_str()) {
        return;
    }
    let firma = pindesk_sincro::nube::firma_de_yo(&yo.llaves, &h.aparato.id, &yo.id);
    if let Err(e) = n.presentar(&yo.id, &yo.clave(), &firma) {
        tracing::warn!(%e, "la nube no acepto la persona de este aparato");
    }
}

/// Los compartidos que otros pusieron en la nube y donde estoy: entran solos.
fn adoptar(raiz: &Path, n: &Nube<'_>) -> Result<(), FalloNube> {
    let s = sincro(raiz);
    for c in n.chats()? {
        if c.compartido != Some(true) {
            continue;
        }
        vuelta::conocer_espacio(&s, &c.chat, &c.espacio)?;
        let mut nuevo = false;
        estado::cambiar_chats(&s, |l| nuevo = l.adoptar(&c.chat))?;
        if nuevo {
            con(|x| x.pendientes.insert(c.chat.clone()));
        }
    }
    Ok(())
}

/// Prueba la conexion (el boton «Probar» de Ajustes): `Ok` con el espacio y
/// la persona, o el error para ensenarlo.
pub(crate) fn probar(raiz: &Path) -> Result<(String, Option<String>), String> {
    let (direccion, llave) = conexion(raiz).ok_or_else(|| "sin-configurar".to_string())?;
    let t = WinHttp;
    let n = Nube {
        direccion,
        llave,
        t: &t,
    };
    let r = n.hola();
    let dicho = r
        .as_ref()
        .map(|h| h.aparato.espacio.clone())
        .map_err(|e| e.to_string());
    con(|c| c.ultimo = Some(dicho));
    match r {
        Ok(h) => {
            presentarse(raiz, &n, &h);
            despertar();
            Ok((h.aparato.espacio, h.aparato.persona))
        }
        Err(e) => Err(e.to_string()),
    }
}

fn bucle(raiz: PathBuf) {
    let t = WinHttp;
    // Uno para todo el hilo: su mapa de chats (la firma del indice) sirve de
    // una vuelta a la siguiente.
    let d = disco(&raiz);
    // Lo que cambie bajo `proyectos\` despierta al hilo; sin eso no se
    // recorre ninguna carpeta (salvo el [`RESPALDO`]).
    let _oido = pindesk_shell::vigia_carpeta::oir(&raiz.join("proyectos"), || {
        con(|c| c.carpetas = true);
        compartido().1.notify_all();
    });
    // **Con la sesion bloqueada no hay recorrido de respaldo** (lo que avise
    // Windows se mira igual); al desbloquear, una mirada a todo ya.
    pindesk_sistema::presencia::al_volver(|| {
        con(|c| c.carpetas = true);
        compartido().1.notify_all();
    });
    let mut saludo: Option<(String, bool)> = None;
    let mut firmas: HashMap<String, ((u64, u64, u128), Instant)> = HashMap::new();
    let mut subidas: HashMap<String, (u64, u64, u128)> = HashMap::new();
    let mut bajado = Instant::now();
    let mut mirado: Option<Instant> = None;
    // Si algun chat cambio y aun no subio: entonces se vuelve a mirar pronto.
    let mut inquietos = false;
    let mut siguiente = MIRAR_CADA;
    let mut fallos = 0u32;
    loop {
        let espera = if fallos > 0 {
            Duration::from_millis(reintentos::espera_tras_fallo(
                fallos,
                reintentos::azar_del_sistema(),
            ) as u64)
        } else {
            siguiente
        };
        let carpetas = {
            let (m, cv) = compartido();
            let g = m.lock().unwrap_or_else(|e| e.into_inner());
            let (mut g, _) = cv
                .wait_timeout_while(g, espera, |c| {
                    !c.despierto && !c.carpetas && c.pendientes.is_empty()
                })
                .unwrap_or_else(|e| e.into_inner());
            let mut carpetas = std::mem::take(&mut g.carpetas);
            if g.despierto {
                g.despierto = false;
                fallos = 0;
                carpetas = true;
            }
            carpetas
        };
        let Some((direccion, llave)) = conexion_con_pro(&raiz) else {
            // Sin configurar (lo de casi todos): nada que mirar hasta que
            // se guarden los ajustes ([`despertar`]).
            saludo = None;
            siguiente = pindesk_sistema::presencia::periodo(RESPALDO, SIN_CONFIGURAR_EN_REPOSO);
            continue;
        };
        let chats = ChatsEnLaNube::leer(&sincro(&raiz)).chats;
        let n = Nube {
            direccion: direccion.clone(),
            llave,
            t: &t,
        };
        if saludo.as_ref().is_none_or(|(d, _)| *d != direccion) {
            match n.hola() {
                Ok(h) => {
                    presentarse(&raiz, &n, &h);
                    if let Err(e) = adoptar(&raiz, &n) {
                        tracing::info!(%e, "nube: no se pudieron mirar los chats compartidos");
                    }
                    saludo = Some((direccion.clone(), h.sabe(pindesk_sincro::nube::DELTAS)));
                }
                Err(e) => {
                    fallos += 1;
                    let est = if matches!(e, FalloNube::Llave(_)) {
                        EstadoNube::Llave
                    } else {
                        EstadoNube::SinRed
                    };
                    for c in &chats {
                        poner_estado(c, est);
                    }
                    continue;
                }
            }
        }
        let deltas = saludo.as_ref().is_some_and(|s| s.1);
        let sc = SinConexion::nuevo(&sincro(&raiz));
        let toca_bajar = bajado.elapsed() > BAJAR_CADA;
        if toca_bajar {
            bajado = Instant::now();
        }
        // Las carpetas, solo si algo cambio, si alguna esperaba a subir o
        // por el respaldo.
        let reposo = pindesk_sistema::presencia::fondo_en_reposo();
        let mirar =
            carpetas || inquietos || mirado.is_none_or(|m| !reposo && m.elapsed() >= RESPALDO);
        if mirar {
            mirado = Some(Instant::now());
        }
        inquietos = false;
        let mut fallo = false;
        for chat in &chats {
            let pendiente = con(|c| c.pendientes.remove(chat));
            if !(mirar || pendiente || toca_bajar) {
                continue;
            }
            let Some(dir) = carpeta_del_chat(&d, &raiz, chat) else {
                // Un compartido que aun no esta aqui: se baja entero.
                if pendiente || EstadoDeChat::leer(&sincro(&raiz), chat).revision == 0 {
                    fallo |= una_vuelta(&d, &n, chat, deltas, &sc, true);
                }
                continue;
            };
            let f = firma_de(&dir);
            let quieto = match firmas.get(chat) {
                Some((g, desde)) if *g == f => desde.elapsed() >= QUIETO,
                _ => {
                    firmas.insert(chat.clone(), (f, Instant::now()));
                    false
                }
            };
            let cambio = subidas.get(chat) != Some(&f) && quieto;
            if pendiente || toca_bajar || cambio {
                fallo |= una_vuelta(&d, &n, chat, deltas, &sc, pendiente || toca_bajar);
                if !fallo {
                    // Lo que acaba de escribir la vuelta tambien es «visto».
                    let f = firma_de(&dir);
                    subidas.insert(chat.clone(), f);
                    firmas.insert(chat.clone(), (f, Instant::now()));
                }
            }
            // Cambiado y sin subir (aun no quieto, o fallo): se vuelve a mirar.
            inquietos |= subidas.get(chat) != firmas.get(chat).map(|(f, _)| f);
        }
        fallos = if fallo { fallos + 1 } else { 0 };
        siguiente = if inquietos {
            MIRAR_CADA
        } else {
            // Hasta la bajada de cada diez minutos o el respaldo (que con
            // la sesion bloqueada no se hace).
            let respaldo = if reposo {
                BAJAR_CADA
            } else {
                mirado.map_or(Duration::ZERO, |m| RESPALDO.saturating_sub(m.elapsed()))
            };
            BAJAR_CADA
                .saturating_sub(bajado.elapsed())
                .min(respaldo)
                .max(Duration::from_secs(1))
        };
    }
}

/// Una vuelta de un chat; dice si fallo por la red.
fn una_vuelta(
    d: &DiscoPc,
    n: &Nube<'_>,
    chat: &str,
    deltas: bool,
    sc: &SinConexion,
    bajar: bool,
) -> bool {
    poner_estado(chat, EstadoNube::Subiendo);
    let op = Opciones {
        deltas,
        ahora: super::ahora_ms(),
        retencion: sc,
        bajar,
    };
    match vuelta::vuelta_de_chat(d, n, chat, &op) {
        Ok(i) => {
            if i.subido || i.bajados > 0 {
                tracing::info!(
                    chat,
                    subido = i.subido,
                    bajados = i.bajados,
                    objetos = i.objetos,
                    bytes = i.bytes_de_objetos + i.bytes_de_parches,
                    "nube: vuelta"
                );
            }
            poner_estado(chat, EstadoNube::AlDia);
            false
        }
        Err(e) => {
            tracing::info!(chat, %e, "nube: la vuelta no salio");
            poner_estado(
                chat,
                if matches!(e, FalloNube::Llave(_)) {
                    EstadoNube::Llave
                } else {
                    EstadoNube::SinRed
                },
            );
            e.pasajero()
        }
    }
}

/// **Las novedades, con la conexion abierta**: en cuanto otro sube un chat
/// de la nube, se apunta y se despierta al hilo de la nube.
fn novedades(raiz: PathBuf) {
    let t = WinHttp;
    let mut fallos = 0u32;
    loop {
        if fallos > 0 {
            std::thread::sleep(Duration::from_millis(reintentos::espera_tras_fallo(
                fallos,
                reintentos::azar_del_sistema(),
            ) as u64));
        }
        let Some((direccion, llave)) = conexion_con_pro(&raiz) else {
            // Sin configurar: hasta que se guarden los ajustes, o un rato.
            let v = AJUSTES.version();
            AJUSTES.esperar(v, Duration::from_secs(60));
            continue;
        };
        let n = Nube {
            direccion,
            llave,
            t: &t,
        };
        let s = sincro(&raiz);
        let desde = ChatsEnLaNube::leer(&s).seq;
        match n.novedades(desde, 25) {
            Ok(nv) => {
                fallos = 0;
                let chats = ChatsEnLaNube::leer(&s);
                let mut hay = nv.reiniciar;
                for c in &nv.cambios {
                    if c.borrado == Some(true) {
                        continue;
                    }
                    if c.compartido == Some(true) && !chats.locales.contains(&c.chat) {
                        let _ = vuelta::conocer_espacio(&s, &c.chat, &c.espacio);
                        let _ = estado::cambiar_chats(&s, |l| {
                            l.adoptar(&c.chat);
                        });
                    }
                    if ChatsEnLaNube::leer(&s).modo(&c.chat) == Modo::Nube
                        && EstadoDeChat::leer(&s, &c.chat).revision < c.revision
                    {
                        con(|x| x.pendientes.insert(c.chat.clone()));
                        hay = true;
                    }
                }
                let _ = estado::cambiar_chats(&s, |l| l.seq = nv.seq);
                if nv.reiniciar {
                    let _ = adoptar(&raiz, &n);
                    con(|x| x.pendientes.extend(chats.chats.iter().cloned()));
                }
                if hay {
                    compartido().1.notify_all();
                }
            }
            Err(_) => fallos += 1,
        }
    }
}

// ------------------------------------------------- «En línea / Sin conexión»

/// Lo anotado de un visor en un chat de la nube: la carpeta de datos, el
/// chat y la clave de lo anotado (el codigo del adjunto, `anot-<uid>…`, o la
/// referencia de un lienzo, `pins/draw/<referencia>.excalidraw.gz`).
pub(crate) type Sitio = (PathBuf, String, String);

/// El documento de un visor, si es un adjunto de un chat de la nube.
///
/// - **El PDF de un proyecto** (`lector_pdf`, `capas_del_pdf`): sus
///   marcadores van en `anot-<unico del proyecto>…` y su tinta en el lienzo
///   de cada hoja, asi que la clave lleva el codigo y esos lienzos
///   ([clave_del_pdf_del_proyecto]).
/// - Un adjunto del chat: el codigo de su mensaje.
/// - Lo demas que tiene base `anot-<codigo>` (una nota de un proyecto en el
///   lector de notas, `cache/riel-notas/…`): ese codigo.
pub(crate) fn documento(doc: &Path) -> Option<Sitio> {
    if let Some(s) = clave_del_pdf_del_proyecto(doc) {
        return Some(s);
    }
    let (raiz, chat, codigo) = match pindesk_proyecto::anotado::raiz_de(doc)
        .and_then(|r| Some((pindesk_proyecto::anotado::adjunto_de(&r, doc)?, r)))
    {
        Some((x, raiz)) => (raiz, x.chat, x.uid),
        None => {
            let b = crate::anotado_del_adjunto::base_de(doc)?;
            let codigo =
                pindesk_sincro::anotado::uid_del_nombre(&format!("{}.marcas", b.base))?.to_string();
            (b.raiz, b.chat, codigo)
        }
    };
    (modo(&raiz, &chat) == Modo::Nube).then_some((raiz, chat, codigo))
}

/// **La clave del PDF de un proyecto** de un chat de la nube: el codigo de
/// sus marcadores y el dibujo de cada hoja con pagina (los que el lector
/// escribe, `lector_pdf_proyecto::DondeVa`, con la misma huella).
fn clave_del_pdf_del_proyecto(pdf: &Path) -> Option<Sitio> {
    if !pdf
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
    {
        return None;
    }
    let raiz = pindesk_proyecto::anotado::raiz_de(pdf)?;
    use pindesk_proyecto::capas_del_pdf;
    let p = capas_del_pdf::de_este_pdf(&raiz, pdf)?;
    let b = pindesk_proyecto::anotado::base_del_pdf(&raiz, pdf, Some(&p.ficha))?;
    if modo(&raiz, &b.chat) != Modo::Nube {
        return None;
    }
    let codigo = b.base.strip_prefix(pindesk_sincro::anotado::PREFIJO)?;
    let huella = capas_del_pdf::huella(&pdf.to_string_lossy());
    let lienzos = capas_del_pdf::dibujos_de_las_paginas(&raiz, &p.ficha, &huella);
    let clave = pindesk_sincro::nube::sin_conexion::clave_con_lienzos(codigo, &lienzos);
    Some((raiz, b.chat, clave))
}

/// El lienzo `referencia` de la ficha `ficha` (una hoja DIBUJO o PAGINA, o
/// el lienzo de una foto), si su chat va por la nube.
pub(crate) fn lienzo(raiz: &Path, ficha: &str, referencia: &str) -> Option<Sitio> {
    if referencia.is_empty() || raiz.as_os_str().is_empty() {
        return None;
    }
    let chat = pindesk_proyecto::vista::chat_de_ficha(raiz, ficha)?;
    (modo(raiz, &chat) == Modo::Nube).then(|| (raiz.to_path_buf(), chat, referencia.to_string()))
}

/// Si lo anotado de `sitio` esta «Sin conexión».
pub(crate) fn sin_conexion((raiz, chat, clave): &Sitio) -> bool {
    SinConexion::nuevo(&sincro(raiz)).esta(chat, clave)
}

/// **Pasa lo anotado a sin conexion o lo vuelve a en linea** (lo de aqui
/// sube en la vuelta siguiente, solo los trazos nuevos).
pub(crate) fn poner_sin_conexion((raiz, chat, clave): &Sitio, sin: bool) {
    let sc = SinConexion::nuevo(&sincro(raiz));
    let r = if sin {
        sc.retener(&DiscoPc::nuevo(raiz), chat, clave, super::ahora_ms())
    } else {
        sc.volver(chat, clave)
    };
    if let Err(e) = r {
        tracing::warn!(?e, "no se pudo cambiar «Sin conexión»");
    }
    despertar();
}

/// **Al salir de un documento sin conexion** (despues de que el visor
/// guarde lo suyo): se pregunta. «Sí» (lo de por omision, como pidio el
/// usuario) descarta lo anotado sin conexion; «No» vuelve a en linea y lo
/// sube; «Cancelar» lo deja sin conexion para la proxima vez que se abra.
pub(crate) fn al_cerrar((raiz, chat, clave): &Sitio, textos: &pindesk_store::Catalogo) {
    let sc = SinConexion::nuevo(&sincro(raiz));
    if !sc.esta(chat, clave) {
        return;
    }
    use pindesk_shell::dialogo::{Eleccion, elegir_al_frente};
    match elegir_al_frente(
        &textos.t("nube-cerrar-titulo"),
        &textos.t("nube-cerrar-pregunta"),
    ) {
        Eleccion::Si => {
            if let Err(e) = sc.descartar(&disco(raiz), chat, clave) {
                tracing::warn!(?e, "no se pudo descartar lo anotado sin conexion");
            }
        }
        Eleccion::No => {
            let _ = sc.volver(chat, clave);
            despertar();
        }
        Eleccion::Luego => {}
    }
}
