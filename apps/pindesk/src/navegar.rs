//! **«Navegar»: el navegador del agente** (Android 0.221-0.222, 14-nov-2026;
//! el dueño: «le digo "busca una gráfica en tal tienda" y Jev y Claude abren
//! el navegador y empiezan a entrar en páginas y buscar rápido»).
//!
//! - **La ventana**: un visor como los demás (`lector_pin`: la barra con el
//!   nombre y su pastilla **WEB** de color propio, la luna/sol, pantalla
//!   completa, fijar y cerrar) con un WebView2 que sí navega
//!   (`pindesk_web::navegador`, endurecido) y sus botones: atrás, adelante,
//!   recargar, **día/noche de esta web** (recordado por dominio, con el
//!   guion nocturno de `pindesk_navegar::guion`), abrir en otro navegador y
//!   **Parar** mientras trabaja el agente. Lo que hace el agente sale en
//!   **una burbuja** sobre la página («Jev · Pulsando «Buscar»… 2,1 s»).
//!   Vive en su hilo; el turno del asistente le habla por un canal
//!   ([`Ventanilla`], la `Fachada` de `pindesk_navegar`).
//! - **Las herramientas** (`pindesk_ia::navegar`): [`hacer`]. `navegar_web`
//!   es la vía rápida (la orden del modelo en sus argumentos y los pasos de
//!   Jev, `pindesk_navegar::navegante`); las demás actúan en la página con
//!   las reglas de `pindesk_navegar::seguridad` (nunca contraseñas ni pagos;
//!   preguntar en la burbuja del chat antes de lo delicado).
//! - **La puerta**: la función «Asistente» del catálogo
//!   (`pindesk_cuenta::ids::ASISTENTE`, como Android `Disponible.ASISTENTE`)
//!   y `[navegar] encendido`; Jev, con su clave y su interruptor
//!   (`[jev] navegar`) y la función `jev` del catálogo. Sin eso las
//!   herramientas ni se ofrecen ([`filtrar`]).

#![forbid(unsafe_code)]

use std::net::ToSocketAddrs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use pindesk_ia::acciones::AccionApp;
use pindesk_ia::navegar as h;
use pindesk_navegar::acciones::{Acciones, Fachada};
use pindesk_navegar::encargo::Encargo;
use pindesk_navegar::guion;
use pindesk_navegar::instantanea::dominio_de;
use pindesk_navegar::navegante::{self, Entorno, Sesion};
use pindesk_navegar::noche::Noche;
use pindesk_render::icono::material;
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_store::Catalogo;
use pindesk_web::navegador::{NavegadorWeb, SucesoNav};
use serde_json::Value;

use crate::lector_pin::{AccionPin, BotonLector, PinLector};

/// **Si el navegador del agente se puede usar**: el asistente en esta
/// edición y encendido en Ajustes.
pub fn disponible(a: &pindesk_store::Ajustes) -> bool {
    a.navegar.encendido && pindesk_cuenta::puede(pindesk_cuenta::ids::ASISTENTE)
}

fn disponible_ahora() -> bool {
    crate::oscuro::ubicacion()
        .map(|u| disponible(&pindesk_store::cargar(&u).unwrap_or_default()))
        .unwrap_or(false)
}

/// **Las herramientas de un turno, sin las del navegador** si no se puede
/// usar.
pub fn filtrar(herramientas: Vec<pindesk_ia::Herramienta>) -> Vec<pindesk_ia::Herramienta> {
    if herramientas.iter().all(|x| !h::es_de_navegar(&x.nombre)) || disponible_ahora() {
        return herramientas;
    }
    herramientas
        .into_iter()
        .filter(|x| !h::es_de_navegar(&x.nombre))
        .collect()
}

// ---------------------------------------------------------------------------
// La ventana, en su hilo

/// Lo que el turno le pide a la ventana.
enum Orden {
    Ping,
    Abrir(String, Sender<Result<(), String>>),
    Guion(String, Sender<Option<String>>),
    Cargando(Sender<bool>),
    Url(Sender<String>),
    Atras(Sender<bool>),
    Captura(Sender<Option<Vec<u8>>>),
    Burbuja(String),
    Trabajando(bool),
}

/// La ventana abierta (su canal), o ninguna.
static VENTANA: Mutex<Option<Sender<Orden>>> = Mutex::new(None);
/// «Parar» de su barra.
static PARAR: AtomicBool = AtomicBool::new(false);
/// La navegación en curso (para `seguir`).
static SESION: Mutex<Option<Sesion>> = Mutex::new(None);

/// Cuánto se espera a que cargue una página (luego se sigue con lo que haya).
const ESPERA_CARGA: Duration = Duration::from_secs(20);
const ESPERA_GUION: Duration = Duration::from_secs(8);

/// Los botones propios de la barra.
const ATRAS: u8 = 0;
const ADELANTE: u8 = 1;
const RECARGAR: u8 = 2;
const NOCHE: u8 = 3;
const FUERA: u8 = 4;
const PARAR_AGENTE: u8 = 5;

fn botones(de_noche: bool, trabajando: bool) -> Vec<BotonLector> {
    let mut v = vec![
        BotonLector {
            id: ATRAS,
            icono: &material::ARROW_BACK,
            encendido: false,
        },
        BotonLector {
            id: ADELANTE,
            icono: &material::ARROW_FORWARD,
            encendido: false,
        },
        BotonLector {
            id: RECARGAR,
            icono: &material::REPLAY,
            encendido: false,
        },
        BotonLector {
            id: NOCHE,
            icono: if de_noche {
                &material::DARK_MODE
            } else {
                &material::LIGHT_MODE
            },
            encendido: de_noche,
        },
        BotonLector {
            id: FUERA,
            icono: &material::OPEN_IN_NEW,
            encendido: false,
        },
    ];
    if trabajando {
        v.push(BotonLector {
            id: PARAR_AGENTE,
            icono: &material::STOP,
            encendido: true,
        });
    }
    v
}

fn pistas(t: &Catalogo) -> Vec<(u8, String)> {
    vec![
        (ATRAS, t.t("navegar-atras")),
        (ADELANTE, t.t("navegar-adelante")),
        (RECARGAR, t.t("navegar-recargar")),
        (NOCHE, t.t("navegar-noche")),
        (FUERA, t.t("navegar-abrir-fuera")),
        (PARAR_AGENTE, t.t("navegar-parar")),
    ]
}

/// Donde se recuerda el día y la noche de cada web.
fn fichero_noche() -> Option<PathBuf> {
    crate::oscuro::ubicacion().map(|u| u.raiz().join("navegador-noche.json"))
}

fn fondo(oscuro: bool) -> (u8, u8, u8) {
    crate::visor_html::fondo(oscuro)
}

/// **El canal con la ventana**: la abre si no lo estaba (y espera a que
/// esté).
fn canal() -> Result<Sender<Orden>, String> {
    let mut g = VENTANA.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(tx) = g.as_ref()
        && tx.send(Orden::Ping).is_ok()
    {
        return Ok(tx.clone());
    }
    if !pindesk_web::VisorHtml::hay_runtime() {
        return Err(
            "falta el runtime de WebView2 en este PC: el navegador del agente no se puede abrir"
                .into(),
        );
    }
    let (tx, rx) = channel();
    let (listo_tx, listo_rx) = channel::<Result<(), String>>();
    let idioma = crate::oscuro::ubicacion()
        .map(|u| crate::compartir::idioma_de(&u))
        .unwrap_or(pindesk_store::Idioma::Espanol);
    let lanzado = std::thread::Builder::new()
        .name("navegador-agente".into())
        .spawn(move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let textos = Catalogo::nuevo(idioma);
            if let Err(e) = bucle(&textos, rx, &listo_tx) {
                tracing::warn!(?e, "navegador del agente: no se pudo abrir");
                let _ = listo_tx.send(Err(format!("el navegador no se abrió: {e}")));
            }
            // Cerrado: ya no hay ventana.
            let mut g = VENTANA.lock().unwrap_or_else(|e| e.into_inner());
            if g.as_ref().is_some_and(|t| t.send(Orden::Ping).is_err()) {
                *g = None;
            }
        });
    if lanzado.is_err() {
        return Err("no se pudo lanzar el navegador".into());
    }
    match listo_rx.recv_timeout(Duration::from_secs(30)) {
        Ok(Ok(())) => {
            *g = Some(tx.clone());
            Ok(tx)
        }
        Ok(Err(e)) => Err(e),
        Err(_) => Err("el navegador tardó demasiado en abrirse".into()),
    }
}

/// Lo que lleva la ventana mientras vive.
struct EnLaVentana {
    titulo: String,
    url: String,
    cargando: bool,
    /// Lo que espera a que empiece la carga pedida (y luego a que acabe):
    /// asi el final de la carga de antes no contesta por la nueva.
    por_empezar: Vec<Sender<Result<(), String>>>,
    esperando: Vec<Sender<Result<(), String>>>,
    burbuja: String,
    quitar_burbuja: Option<Instant>,
    trabajando: bool,
    noche: Noche,
    de_noche: bool,
}

impl EnLaVentana {
    fn nombre(&self) -> String {
        let n = if self.titulo.trim().is_empty() {
            dominio_de(&self.url)
        } else {
            self.titulo.clone()
        };
        crate::lector_pin::nombre_limpio(&n)
    }
}

/// Pone el día o la noche de la web de ahora en la página.
fn aplicar_noche(nav: &NavegadorWeb, de_noche: bool) {
    nav.poner_oscuro(de_noche);
    let js = if de_noche {
        guion::NOCHE_ENCENDER
    } else {
        guion::NOCHE_APAGAR
    };
    nav.ejecutar(js, Box::new(|_| {}));
}

/// **La ventana del navegador**: hasta que se cierra.
fn bucle(textos: &Catalogo, rx: Receiver<Orden>, listo: &Sender<Result<(), String>>) -> Result<()> {
    let (area_pin, _) = crate::lector_pin::area_inicial();
    // La escala del monitor donde nace, no la del principal (8-dic-2026).
    let e = pindesk_shell::overlay::escala_por_cien_en(area_pin) as f32 / 100.0;
    let mut pin = PinLector::nuevo(area_pin, e).con_extension("web");
    let mut ventana = VentanaOverlay::nueva_llana(pin.area, "Web — PinDesk")
        .context("no se pudo abrir la ventana del navegador")?;
    pin.al_nacer(&ventana);
    // Llevada a otro monitor, con la escala de Windows de ese monitor.
    pin.seguir_dpi(&ventana);
    ventana.mostrar();
    let hwnd = ventana.handle().0 as isize;
    pindesk_web::pintar_fondo(hwnd, fondo(pin.oscuro()));
    let recursos = crate::overlay::Recursos::nuevos()
        .map_err(|e| tracing::warn!(?e, "navegador sin barra"))
        .ok();
    let motor = recursos.as_ref().map(|r| r.motor());
    if let (Some(r), Some(m)) = (&recursos, &motor) {
        pin.crear_barra(m, &r.d3d(), &ventana);
    }
    pin.poner_pistas(pistas(textos));
    let nav = NavegadorWeb::nuevo(ventana.handle(), pin.area_de_la_vista())
        .map_err(|e| anyhow::anyhow!("no se pudo crear el navegador: {e}"))?;
    // **El sitio de escritorio** (Android 61be6565): en el PC el WebView2 ya
    // es el Edge de Windows; si algo lo dejara como movil, el de PC.
    if let Some(agente) = nav.agente_de_usuario() {
        if pindesk_navegar::escritorio::es_de_movil(&agente) {
            let pc = pindesk_navegar::escritorio::agente_de_escritorio(&agente);
            let puesto = nav.poner_agente_de_usuario(&pc);
            tracing::info!(
                puesto,
                "navegador: el agente de usuario era de movil; ahora de PC"
            );
        }
    }
    let noche = fichero_noche()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|t| Noche::de_json(&t))
        .unwrap_or_default();
    let mut st = EnLaVentana {
        titulo: String::new(),
        url: String::new(),
        cargando: false,
        por_empezar: Vec::new(),
        esperando: Vec::new(),
        burbuja: String::new(),
        quitar_burbuja: None,
        trabajando: false,
        noche,
        de_noche: pin.oscuro(),
    };
    nav.poner_oscuro(st.de_noche);
    let _ = listo.send(Ok(()));
    tracing::info!("navegador del agente: a la vista");

    let mut area = pin.area;
    let mut vivo = true;
    let mut memoria = crate::visor_html::MemoriaAlMinimizar::default();
    let mut desplazar = Desplazamiento::default();
    while vivo {
        pindesk_shell::overlay::bombear_pendientes();
        memoria.vuelta(ventana.minimizada(), |poca| nav.pedir_memoria(poca));
        let mut teclas: Vec<u32> = Vec::new();
        // Lo que paso en la pagina.
        for s in nav.tomar_sucesos() {
            match s {
                SucesoNav::Cargando(u) => {
                    st.cargando = true;
                    st.url = u;
                    // Una pagina nueva empieza con los botones a la vista.
                    desplazar.pagina_nueva();
                    let empezadas: Vec<_> = st.por_empezar.drain(..).collect();
                    st.esperando.extend(empezadas);
                }
                SucesoNav::Cargado { .. } => {
                    st.cargando = false;
                    st.url = nav.url();
                    st.titulo = nav.titulo();
                    // Lo que este en la pagina, aunque no cargara del todo.
                    for r in st.esperando.drain(..) {
                        let _ = r.send(Ok(()));
                    }
                    st.de_noche = st.noche.de_noche(&dominio_de(&st.url), pin.oscuro());
                    aplicar_noche(&nav, st.de_noche);
                    if !st.burbuja.is_empty() {
                        nav.ejecutar(&guion::burbuja(&st.burbuja, st.de_noche), Box::new(|_| {}));
                    }
                }
                SucesoNav::Titulo(t) => st.titulo = t,
                SucesoNav::Descarga(u) => {
                    // Siempre preguntadas: se bajan con el navegador de siempre.
                    let mut args = fluent_bundle::FluentArgs::new();
                    args.set("direccion", u.clone());
                    if pindesk_shell::dialogo::preguntar(
                        ventana.handle(),
                        &textos.t("navegar-descargar-titulo"),
                        &textos.t_args("navegar-descargar-mensaje", &args),
                    ) && let Err(e) = pindesk_shell::abrir::abrir(Path::new(&u))
                    {
                        tracing::warn!(?e, "navegador: no se pudo abrir la descarga fuera");
                    }
                }
                SucesoNav::Bloqueado(u) => {
                    tracing::info!(dominio = %dominio_de(&u), "navegador: direccion que no es http(s), parada")
                }
                SucesoNav::Tecla(vk) => teclas.push(vk),
            }
        }
        // Lo que pide el turno.
        loop {
            match rx.try_recv() {
                Ok(o) => atender(o, &nav, &mut st),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
            }
        }
        if st.quitar_burbuja.is_some_and(|t| Instant::now() >= t) {
            st.quitar_burbuja = None;
            st.burbuja.clear();
            nav.ejecutar(&guion::burbuja("", st.de_noche), Box::new(|_| {}));
        }
        for (hw, evento) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if pin.es_de_la_barra(hw) {
                let (accion, _) = pin.evento_barra(&evento, &mut ventana);
                match accion {
                    Some(AccionPin::Propio(ATRAS)) => {
                        nav.atras();
                    }
                    Some(AccionPin::Propio(ADELANTE)) => {
                        nav.adelante();
                    }
                    Some(AccionPin::Propio(RECARGAR)) => nav.recargar(),
                    Some(AccionPin::Propio(NOCHE)) => {
                        st.de_noche = st.noche.cambiar(&dominio_de(&st.url), pin.oscuro());
                        if let Some(f) = fichero_noche()
                            && let Err(e) = std::fs::write(&f, st.noche.a_json())
                        {
                            tracing::warn!(?e, "navegador: no se pudo guardar el día y la noche");
                        }
                        aplicar_noche(&nav, st.de_noche);
                    }
                    Some(AccionPin::Propio(FUERA)) => {
                        if pindesk_navegar::seguridad::es_esquema_permitido(&st.url)
                            && let Err(e) = pindesk_shell::abrir::abrir(Path::new(&st.url))
                        {
                            tracing::warn!(?e, "navegador: no se pudo abrir fuera");
                        }
                    }
                    Some(AccionPin::Propio(PARAR_AGENTE)) => PARAR.store(true, Ordering::SeqCst),
                    Some(AccionPin::PantallaCompleta) => {
                        pin.alternar_pantalla_completa(&mut ventana)
                    }
                    Some(AccionPin::Fijar) => pin.alternar_fijado(&ventana),
                    Some(AccionPin::Cerrar) => vivo = false,
                    _ => {}
                }
                continue;
            }
            if hw != ventana.handle() {
                continue;
            }
            if pin.evento_ventana(&evento, &mut ventana).consumido {
                continue;
            }
            match evento {
                EventoOverlay::Cerrar => vivo = false,
                EventoOverlay::Tecla { vk, .. } => {
                    teclas.push(vk);
                    nav.enfocar();
                }
                EventoOverlay::Pintar | EventoOverlay::CambioDpi => {
                    pindesk_web::pintar_fondo(hwnd, fondo(st.de_noche))
                }
                _ => {}
            }
        }
        for vk in teclas {
            match crate::lector_pin::tecla(vk, pin.pantalla_completa) {
                Some(true) => vivo = false,
                Some(false) => pin.alternar_pantalla_completa(&mut ventana),
                None => {}
            }
        }
        if !vivo {
            break;
        }
        pin.seguir_ventana(&mut ventana);
        if pin.area != area {
            area = pin.area;
            nav.redimensionar(pin.area_de_la_vista());
            pindesk_web::pintar_fondo(hwnd, fondo(st.de_noche));
        }
        // **Bajar la pagina aparta la barra; subirla la trae** (Android
        // 61be6565, como la de Chrome); con el raton en su sitio o en el
        // borde de arriba de la ventana (el asa del PC), o mientras trabaja el
        // agente (su «Parar»), se queda.
        let retener = st.trabajando
            || pin.raton_en_la_barra()
            || en_el_borde_de_arriba(
                pin.area,
                pindesk_shell::overlay::raton_en_pantalla(),
                pin.escala(),
            );
        desplazar.vuelta(&nav, ventana.minimizada(), retener, &mut pin);
        let propios = botones(st.de_noche, st.trabajando);
        if let Some(m) = &motor
            && pin.actualizar(m, &st.nombre(), &propios)
        {
            // Cambio el tema de los visores: la web sigue el suyo, salvo
            // que se eligiera otro para ella.
            st.de_noche = st.noche.de_noche(&dominio_de(&st.url), pin.oscuro());
            aplicar_noche(&nav, st.de_noche);
            pindesk_web::pintar_fondo(hwnd, fondo(st.de_noche));
        }
        let tope = if pin.quiere_reloj() { 50 } else { 100 };
        let tope = desplazar
            .proxima_ms()
            .map_or(tope, |ms| ms.min(u64::from(tope)) as u32);
        pindesk_shell::overlay::esperar_eventos(Some(tope));
    }
    // Cerrar: lo que esperaba una carga se entera ya.
    for r in st.esperando.drain(..).chain(st.por_empezar.drain(..)) {
        let _ = r.send(Err("el usuario cerró el navegador".into()));
    }
    drop(pin);
    ventana.ocultar();
    drop(nav);
    drop(ventana);
    Ok(())
}

/// **El alto del asa del PC**, en pixeles logicos: con el raton en esta franja
/// de arriba de la ventana, la barra vuelve (en el movil es una pestanita en el
/// borde; aqui el raton ya sabe ir arriba, como en un navegador a pantalla
/// completa).
const ASA_ALTO: f32 = 14.0;

/// Si `raton` esta en la franja de arriba de la ventana ([`ASA_ALTO`]).
fn en_el_borde_de_arriba(area: pindesk_geom::Rect, raton: pindesk_geom::Punto, e: f32) -> bool {
    let alto = (ASA_ALTO * e).round() as i32;
    raton.x >= area.x
        && raton.x < area.x + area.ancho as i32
        && raton.y >= area.y
        && raton.y < area.y + alto
}

/// Cada cuanto se pregunta a la pagina por donde va (`window.scrollY`). La
/// pagina no habla con la app (`pindesk_web::navegador`, endurecido): es la
/// app quien pregunta.
const MIRAR_DESPLAZAMIENTO: Duration = Duration::from_millis(120);

/// **Por donde va la pagina**, para apartar la barra al bajar
/// (`pindesk_ui::barras_al_mover::BarrasAlMover::al_desplazar`).
#[derive(Default)]
struct Desplazamiento {
    barras: pindesk_ui::barras_al_mover::BarrasAlMover,
    /// La ultima altura leida (`None`: pagina nueva, aun sin leer).
    antes: Option<f64>,
    /// Lo que contesto la pagina y si se esta esperando.
    leido: std::rc::Rc<std::cell::Cell<Option<f64>>>,
    esperando: std::rc::Rc<std::cell::Cell<bool>>,
    mirado: Option<Instant>,
}

impl Desplazamiento {
    fn pagina_nueva(&mut self) {
        self.antes = None;
        self.barras.traer(crate::lector::ahora_ms());
    }

    /// La vuelta del bucle: pregunta si toca, aparta o trae la barra con lo
    /// contestado y le pone su opacidad al pin.
    fn vuelta(&mut self, nav: &NavegadorWeb, minimizada: bool, retener: bool, pin: &mut PinLector) {
        let ahora = crate::lector::ahora_ms();
        if !minimizada
            && !self.esperando.get()
            && self
                .mirado
                .is_none_or(|t| t.elapsed() >= MIRAR_DESPLAZAMIENTO)
        {
            self.mirado = Some(Instant::now());
            self.esperando.set(true);
            let (leido, esperando) = (self.leido.clone(), self.esperando.clone());
            nav.ejecutar(
                "window.scrollY",
                Box::new(move |s| {
                    leido.set(s.trim().parse::<f64>().ok().filter(|y| y.is_finite()));
                    esperando.set(false);
                }),
            );
        }
        let dy = match (self.leido.take(), self.antes) {
            (Some(y), Some(a)) => {
                self.antes = Some(y);
                y - a
            }
            (Some(y), None) => {
                self.antes = Some(y);
                0.0
            }
            (None, _) => 0.0,
        };
        self.barras.al_desplazar(ahora, dy, true, retener);
        pin.poner_alfa_al_mover(self.barras.opacidad(ahora));
    }

    /// Cuanto dormir como mucho mientras se funde la barra.
    fn proxima_ms(&self) -> Option<u64> {
        self.barras.proxima_ms(crate::lector::ahora_ms())
    }
}

fn atender(o: Orden, nav: &NavegadorWeb, st: &mut EnLaVentana) {
    match o {
        Orden::Ping => {}
        Orden::Abrir(u, r) => match nav.ir(&u) {
            Ok(()) => {
                st.cargando = true;
                st.por_empezar.push(r);
            }
            Err(e) => {
                let _ = r.send(Err(e.to_string()));
            }
        },
        Orden::Guion(js, r) => nav.ejecutar(
            &js,
            Box::new(move |s| {
                let _ = r.send((s != "null").then_some(s));
            }),
        ),
        Orden::Cargando(r) => {
            let _ = r.send(st.cargando);
        }
        Orden::Url(r) => {
            let _ = r.send(nav.url());
        }
        Orden::Atras(r) => {
            let _ = r.send(nav.atras());
        }
        Orden::Captura(r) => nav.captura(Box::new(move |b| {
            let _ = r.send(b);
        })),
        Orden::Burbuja(t) => {
            st.burbuja = t;
            st.quitar_burbuja = None;
            nav.ejecutar(&guion::burbuja(&st.burbuja, st.de_noche), Box::new(|_| {}));
        }
        Orden::Trabajando(si) => {
            st.trabajando = si;
            if !si {
                // Lo ultimo se queda un momento y se va.
                st.quitar_burbuja = Some(Instant::now() + Duration::from_secs(5));
            }
        }
    }
}

// ---------------------------------------------------------------------------
// La fachada: el navegador visto desde el turno

/// **El navegador visto desde el hilo del turno**: cada cosa, una orden a
/// la ventana y su respuesta (con su tiempo).
pub struct Ventanilla {
    tx: Sender<Orden>,
}

impl Ventanilla {
    fn pedir<T>(
        &self,
        orden: impl FnOnce(Sender<T>) -> Orden,
        tope: Duration,
    ) -> Result<T, RecvTimeoutError> {
        let (t, r) = channel();
        if self.tx.send(orden(t)).is_err() {
            return Err(RecvTimeoutError::Disconnected);
        }
        r.recv_timeout(tope)
    }
}

impl Fachada for Ventanilla {
    fn url(&self) -> Option<String> {
        self.pedir(Orden::Url, Duration::from_secs(2))
            .ok()
            .filter(|u| !u.is_empty() && u != "about:blank")
    }

    fn abrir(&self, url: &str) -> Result<(), String> {
        match self.pedir(|t| Orden::Abrir(url.to_string(), t), ESPERA_CARGA) {
            Ok(r) => r,
            // Sigue cargando: se sigue con lo que haya.
            Err(RecvTimeoutError::Timeout) => Ok(()),
            Err(RecvTimeoutError::Disconnected) => Err("el navegador se cerró".into()),
        }
    }

    fn guion(&self, js: &str) -> Option<String> {
        self.pedir(|t| Orden::Guion(js.to_string(), t), ESPERA_GUION)
            .ok()
            .flatten()
    }

    fn esperar_tras_accion(&self) {
        // Un momento para que empiece a navegar, si va a hacerlo.
        std::thread::sleep(Duration::from_millis(350));
        let hasta = Instant::now() + Duration::from_secs(10);
        while Instant::now() < hasta {
            match self.pedir(Orden::Cargando, Duration::from_secs(2)) {
                Ok(true) => std::thread::sleep(Duration::from_millis(150)),
                _ => break,
            }
        }
    }

    fn atras(&self) -> bool {
        let si = self
            .pedir(Orden::Atras, Duration::from_secs(2))
            .unwrap_or(false);
        if si {
            self.esperar_tras_accion();
        }
        si
    }

    fn captura(&self) -> Option<Vec<u8>> {
        self.pedir(Orden::Captura, Duration::from_secs(10))
            .ok()
            .flatten()
    }
}

/// **Que una direccion se pueda abrir**: `http(s)` y nada de este PC ni de
/// la red de casa, tambien despues de resolver el nombre (como la web del
/// asistente, `pindesk_paginas::direccion`).
fn comprobar(u: &str) -> Result<String, String> {
    let url = pindesk_paginas::direccion::leer(u)?;
    let ips: Vec<std::net::IpAddr> = (url.servidor.as_str(), url.puerto)
        .to_socket_addrs()
        .map(|v| v.map(|a| a.ip()).collect())
        .map_err(|_| {
            format!(
                "no se encontró el servidor «{}» (¿hay internet?)",
                url.servidor
            )
        })?;
    pindesk_paginas::direccion::comprobar_ips(&url.servidor, &ips)?;
    Ok(url.texto())
}

fn texto<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn entero(v: &Value, k: &str) -> Option<i64> {
    v.get(k).and_then(|x| {
        x.as_i64().or_else(|| {
            x.as_str()
                .and_then(|s| s.trim().trim_matches(['[', ']']).parse().ok())
        })
    })
}

/// **Hace una herramienta del navegador** (en el hilo del turno). Da el
/// texto para el modelo y, con `ver_pagina`, la captura.
pub fn hacer(
    a: &AccionApp,
    confirmar: &dyn Fn(&str) -> bool,
    parar: &Arc<AtomicBool>,
    al_paso: &dyn Fn(&str),
) -> Result<(String, Option<Vec<u8>>), String> {
    if !disponible_ahora() {
        return Err(
            "el navegador del agente está apagado en Ajustes o no está en esta edición".into(),
        );
    }
    let tx = canal()?;
    let v = Ventanilla { tx: tx.clone() };
    let mut acc = Acciones::nuevas(&v, confirmar, &comprobar);
    let p = &a.pedido;
    let id = || entero(p, "id").ok_or_else(|| "falta el número del elemento (id)".to_string());
    let con_foto = |acc: &Acciones, r: Result<String, String>| r.map(|t| (acc.con_foto(t), None));
    match a.herramienta {
        h::NAVEGAR => navegar_web(p, &mut acc, &tx, parar, al_paso).map(|t| (t, None)),
        h::ABRIR => {
            let r = acc.abrir_url(texto(p, "url").ok_or("falta la dirección (url)")?);
            con_foto(&acc, r)
        }
        h::LEER => acc
            .leer(entero(p, "desde").unwrap_or(0).max(0) as usize)
            .map(|t| (t, None)),
        h::PULSAR => {
            let r = acc.pulsar(id()?);
            con_foto(&acc, r)
        }
        h::ESCRIBIR => {
            let t = p
                .get("texto")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let enviar = p.get("enviar").and_then(Value::as_bool) == Some(true);
            let r = acc.escribir(id()?, &t, enviar);
            con_foto(&acc, r)
        }
        h::ELEGIR => {
            let r = acc.elegir(id()?, texto(p, "opcion").unwrap_or(""));
            con_foto(&acc, r)
        }
        h::DESPLAZAR => {
            let abajo = texto(p, "direccion") != Some("arriba");
            let r = acc.desplazar(abajo, entero(p, "veces").unwrap_or(1).clamp(1, 5) as u32);
            con_foto(&acc, r)
        }
        h::VOLVER => {
            let r = acc.volver();
            con_foto(&acc, r)
        }
        h::ENVIAR => {
            let r = acc.enviar_formulario(id()?);
            con_foto(&acc, r)
        }
        h::MARCAR => acc
            .marcar(id()?, texto(p, "nota").unwrap_or(""))
            .map(|t| (t, None)),
        h::VER => {
            let b = acc.captura()?;
            let titulo = acc
                .mirar_o_la_ultima()
                .map(|p| p.titulo)
                .filter(|t| !t.trim().is_empty())
                .unwrap_or_else(|| "la página".into());
            Ok((format!("Captura de «{titulo}»; mírala."), Some(b)))
        }
        otra => Err(format!("«{otra}» no es una herramienta del navegador")),
    }
}

/// **`navegar_web`**: la orden del modelo (sus argumentos) y los pasos de
/// Jev.
fn navegar_web(
    p: &Value,
    acc: &mut Acciones,
    tx: &Sender<Orden>,
    parar: &Arc<AtomicBool>,
    al_paso: &dyn Fn(&str),
) -> Result<String, String> {
    let objetivo = texto(p, "objetivo").ok_or("falta el objetivo")?.to_string();
    let seguir = p.get("seguir").and_then(Value::as_bool) == Some(true);
    let ahora =
        pindesk_frase::fechas::Momento::de_ms_locales(pindesk_shell::entorno::ahora_local_ms());
    let mut g = SESION.lock().unwrap_or_else(|e| e.into_inner());
    let mut ses = match g.take() {
        Some(s) if seguir => s,
        _ => Sesion {
            encargo: Encargo::leer(&objetivo, p, &Encargo::de_reglas(&objetivo, ahora)),
            ..Default::default()
        },
    };
    tracing::info!(encargo = %ses.encargo.en_corto(), seguir, "navegar: empieza");
    // Jev: con su clave, su interruptor y su funcion del catalogo.
    let cliente =
        crate::oscuro::ubicacion().and_then(|u| crate::jev::para(&u, crate::jev::Funcion::Navegar));
    PARAR.store(false, Ordering::SeqCst);
    let _ = tx.send(Orden::Trabajando(true));
    let t0 = Instant::now();
    let reloj = move || t0.elapsed().as_millis() as u64;
    let paso = |t: &str| {
        let _ = tx.send(Orden::Burbuja(t.to_string()));
        al_paso(t);
    };
    let detener = || PARAR.load(Ordering::SeqCst) || parar.load(Ordering::Relaxed);
    let ent = Entorno {
        jev: cliente
            .as_ref()
            .map(|c| c as &dyn pindesk_navegar::jev::Preguntar),
        al_paso: &paso,
        parar: &detener,
        reloj: &reloj,
    };
    let r = navegante::navegar(&mut ses, seguir, acc, &ent);
    for (que, ms) in &r.tiempos {
        tracing::info!(ms, "navegar: {que}");
    }
    tracing::info!(total = %r.en_corto(), motivo = ?r.motivo, "navegar: acaba");
    let _ = tx.send(Orden::Burbuja(format!("✓ {}", r.en_corto())));
    let _ = tx.send(Orden::Trabajando(false));
    *g = Some(ses);
    Ok(format!("{}\n(Tardó {}.)", r.texto, r.en_corto()))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_puerta_es_la_del_asistente_y_su_interruptor() {
        let mut a = pindesk_store::Ajustes::default();
        assert_eq!(
            disponible(&a),
            pindesk_cuenta::puede(pindesk_cuenta::ids::ASISTENTE)
        );
        a.navegar.encendido = false;
        // Caso negativo: apagado en Ajustes, nunca.
        assert!(!disponible(&a));
    }

    #[test]
    fn sin_ajustes_a_mano_las_del_navegador_no_se_ofrecen() {
        // En las pruebas no hay ubicacion: fuera las del navegador, el resto
        // tal cual.
        let todas = pindesk_ia::herramientas::catalogo();
        let n = todas.len();
        let quedan = filtrar(todas);
        if crate::oscuro::ubicacion().is_none() {
            assert_eq!(quedan.len(), n - h::NOMBRES.len());
            assert!(quedan.iter().all(|x| !h::es_de_navegar(&x.nombre)));
        }
    }

    #[test]
    fn los_numeros_llegan_como_numero_o_como_texto() {
        let v = serde_json::json!({"id": 12, "otro": "[7]", "malo": "x"});
        assert_eq!(entero(&v, "id"), Some(12));
        assert_eq!(entero(&v, "otro"), Some(7));
        assert_eq!(entero(&v, "malo"), None);
    }
}
