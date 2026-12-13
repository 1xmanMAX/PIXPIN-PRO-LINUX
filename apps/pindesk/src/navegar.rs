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
//! - **Lo de 0.282** (Android `80168dd6`, `afbfee67`, `3d1c9319`,
//!   `086aa6c4`): **sin anuncios** de serie (`pindesk_navegar::anuncios`,
//!   con el boton del ojo para permitirlos en esta web, recordado), **la
//!   pagina en PDF a «Mensajes guardados»** (`PrintToPdf`), el **video a
//!   pantalla completa** con la ventana y el aviso del **inicio de sesion
//!   de Google** (solo en `accounts.google.<pais>` exacto). El sonido sigue
//!   al minimizar: minimizada solo se le pide menos memoria, no se duerme.
//! - **Lo de 0.282 que faltaba** (Android `ee125307`, `afbfee67`): la
//!   pagina tambien **en HTML** (un solo fichero, `pindesk_navegar::
//!   guardar_pagina`), los **PDF de la web al lector** de PinDesk (la
//!   descarga desviada, `pindesk_navegar::pdfs`, y «Abrir en el lector» en
//!   una pagina que es un PDF) y el menu de **asistentes web**.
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

use std::cell::{Cell, RefCell};
use std::net::ToSocketAddrs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use pindesk_geom::Rect;
use pindesk_ia::acciones::AccionApp;
use pindesk_ia::navegar as h;
use pindesk_navegar::acciones::{Acciones, Fachada};
use pindesk_navegar::anuncios::{self, Anuncios};
use pindesk_navegar::encargo::Encargo;
use pindesk_navegar::guion;
use pindesk_navegar::instantanea::dominio_de;
use pindesk_navegar::navegante::{self, Entorno, Sesion};
use pindesk_navegar::noche::Noche;
use pindesk_navegar::{guardar_pagina, pdfs, permisos};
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
const ANUNCIOS: u8 = 6;
const GUARDAR: u8 = 7;
const ASISTENTES: u8 = 8;
const LECTOR: u8 = 9;

fn botones(de_noche: bool, sin_anuncios: bool, trabajando: bool, es_pdf: bool) -> Vec<BotonLector> {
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
            id: ANUNCIOS,
            icono: if sin_anuncios {
                &material::VISIBILITY_OFF
            } else {
                &material::VISIBILITY
            },
            encendido: sin_anuncios,
        },
        BotonLector {
            id: ASISTENTES,
            icono: &material::FORUM,
            encendido: false,
        },
        BotonLector {
            id: GUARDAR,
            icono: &material::BOOKMARK_ADD,
            encendido: false,
        },
        BotonLector {
            id: FUERA,
            icono: &material::OPEN_IN_NEW,
            encendido: false,
        },
    ];
    if es_pdf {
        // La pagina es un PDF: al lector de PinDesk (Android ee125307).
        v.insert(
            0,
            BotonLector {
                id: LECTOR,
                icono: &material::MENU_BOOK,
                encendido: true,
            },
        );
    }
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
        (ANUNCIOS, t.t("navegar-anuncios")),
        (ASISTENTES, t.t("navegar-asistentes")),
        (GUARDAR, t.t("navegar-guardar-en-chat")),
        (LECTOR, t.t("navegar-pdf-lector")),
        (FUERA, t.t("navegar-abrir-fuera")),
        (PARAR_AGENTE, t.t("navegar-parar")),
    ]
}

/// Donde se recuerda el día y la noche de cada web.
fn fichero_noche() -> Option<PathBuf> {
    crate::oscuro::ubicacion().map(|u| u.raiz().join("navegador-noche.json"))
}

/// Donde se recuerda el bloqueo de anuncios y sus excepciones.
fn fichero_anuncios() -> Option<PathBuf> {
    crate::oscuro::ubicacion().map(|u| u.raiz().join("navegador-anuncios.json"))
}

/// El nombre del PDF de una pagina: su titulo (o su dominio) sin lo que
/// Windows no deja en un nombre.
fn nombre_del_pdf(titulo: &str, url: &str) -> String {
    let base = if titulo.trim().is_empty() {
        dominio_de(url)
    } else {
        titulo.to_string()
    };
    let limpio: String = base
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let limpio: String = limpio.split_whitespace().collect::<Vec<_>>().join(" ");
    let limpio: String = limpio.chars().take(80).collect();
    let limpio = limpio.trim_end_matches(['.', ' ']);
    format!("{}.pdf", if limpio.is_empty() { "web" } else { limpio })
}

/// **El PDF de la pagina, a «Mensajes guardados»**: si entro.
fn al_chat(pdf: &Path, nombre: &str) -> bool {
    let Some(raiz) = crate::oscuro::ubicacion().map(|u| u.raiz().to_path_buf()) else {
        return false;
    };
    let aparato = crate::letras_que_viajan::aparato(&raiz);
    let metido = pindesk_proyecto::almacen::asegurar_guardados(
        &raiz,
        pindesk_shell::entorno::ahora_utc_ms(),
        &aparato,
    )
    .and_then(|ficha| {
        let bytes = std::fs::read(pdf)?;
        crate::ventana_chat::meter_en_proyecto(
            &raiz,
            &ficha.id,
            &[(nombre.to_string(), bytes)],
            &aparato,
        )
    });
    let _ = std::fs::remove_file(pdf);
    match metido {
        Ok(m) if !m.is_empty() => {
            crate::ventana_chat::refrescar();
            true
        }
        Ok(_) => false,
        Err(e) => {
            tracing::warn!(?e, "navegador: el PDF no entro en el chat");
            false
        }
    }
}

/// **La pagina en un solo HTML** (Android afbfee67): el guion la copia
/// aqui; otro hilo baja estilos e imagenes (solo direcciones publicas, sin
/// cookies, sin anuncios) y deja el fichero; llega por `listo`.
fn guardar_html(nav: &NavegadorWeb, st: &EnLaVentana, listo: Sender<(Option<PathBuf>, String)>) {
    let nombre = guardar_pagina::nombre(&st.titulo, &st.url, "html");
    let anuncios = st.anuncios.borrow().clone();
    let pagina = st.url.clone();
    nav.ejecutar(
        guardar_pagina::GUION,
        Box::new(move |crudo| {
            let hilo = std::thread::Builder::new()
                .name("navegador-html".into())
                .spawn(move || {
                    let hecho = guardar_pagina::leer_copia(&crudo).and_then(|copia| {
                        let html = guardar_pagina::incrustar(&copia, &mut bajar_para_html, &|u| {
                            anuncios.bloquea(u, &pagina, false)
                        });
                        let ruta = std::env::temp_dir().join(format!(
                            "pindesk-web-{}.html",
                            pindesk_shell::entorno::ahora_utc_ms()
                        ));
                        std::fs::write(&ruta, html).ok().map(|()| ruta)
                    });
                    let _ = listo.send((hecho, nombre));
                });
            if let Err(e) = hilo {
                tracing::warn!(?e, "navegador: sin hilo para el HTML");
            }
        }),
    );
}

/// Un estilo o una imagen para el HTML: solo de direcciones publicas
/// ([`comprobar`], tambien tras cada redireccion), sin cookies.
fn bajar_para_html(url: &str, tope: usize) -> Option<guardar_pagina::Bajado> {
    let mut u = url.to_string();
    for _ in 0..5 {
        let bueno = comprobar(&u).ok()?;
        let r =
            pindesk_ia::nube::http::bajar_web(&bueno, &[], tope, Duration::from_secs(20)).ok()?;
        if (300..400).contains(&r.codigo) {
            u = guardar_pagina::resolver(&bueno, r.ubicacion.as_deref()?);
            continue;
        }
        if !(200..300).contains(&r.codigo) {
            return None;
        }
        return Some(guardar_pagina::Bajado {
            bytes: r.cuerpo,
            tipo: r.tipo.unwrap_or_default(),
        });
    }
    None
}

/// Donde se recuerdan los sitios con el microfono permitido.
fn fichero_micro() -> Option<PathBuf> {
    crate::oscuro::ubicacion().map(|u| u.raiz().join("navegador-microfono.json"))
}

/// **La pagina pide el microfono** (su modo de voz): lo recordado, o se
/// pregunta (el si se guarda); con el agente navegando, no.
fn contestar_micro(
    m: pindesk_web::navegador::MicroPedido,
    micro: &mut permisos::Microfono,
    agente: bool,
    ventana: &VentanaOverlay,
    textos: &Catalogo,
) {
    let sitio = permisos::sitio(&m.uri);
    let si = match micro.decidir(&sitio, agente) {
        permisos::Micro::Conceder => true,
        permisos::Micro::Negar => false,
        permisos::Micro::Preguntar => {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("sitio", dominio_de(&sitio));
            let si = pindesk_shell::dialogo::preguntar(
                ventana.handle(),
                &textos.t("navegar-micro-titulo"),
                &textos.t_args("navegar-micro-texto", &a),
            );
            if micro.responder(&sitio, si)
                && let Some(f) = fichero_micro()
                && let Err(e) = std::fs::write(&f, micro.a_json())
            {
                tracing::warn!(?e, "navegador: no se pudo guardar lo del microfono");
            }
            si
        }
    };
    m.contestar(si);
}

/// **Una ventana de inicio de sesion** (el `window.open` de «Continuar
/// con…»): un visor propio con su barra (cerrar, fijar) y el mismo perfil;
/// se cierra sola con `window.close()`.
struct Emergente {
    // Antes que la ventana: el navegador se suelta primero.
    nav: NavegadorWeb,
    pin: PinLector,
    ventana: VentanaOverlay,
    area: Rect,
    titulo: String,
}

fn abrir_emergente(
    pedida: pindesk_web::navegador::VentanaPedida,
    padre: &PinLector,
    recursos: Option<&crate::overlay::Recursos>,
) -> Option<Emergente> {
    let e = padre.escala();
    let (ancho, alto) = permisos::medidas_de_la_ventana(pedida.medidas);
    let (ancho, alto) = ((ancho as f32 * e) as u32, (alto as f32 * e) as u32);
    let p = padre.area;
    let area = Rect {
        x: p.x + (p.ancho as i32 - ancho as i32) / 2,
        y: p.y + (40.0 * e) as i32,
        ancho,
        alto,
    };
    let mut pin = PinLector::nuevo(area, e).con_extension("web");
    let ventana = VentanaOverlay::nueva_llana(pin.area, "Web — PinDesk")
        .map_err(|e| tracing::warn!(?e, "navegador: sin ventana emergente"))
        .ok()?;
    pin.al_nacer(&ventana);
    ventana.mostrar();
    pindesk_web::pintar_fondo(ventana.handle().0 as isize, fondo(pin.oscuro()));
    if let Some(r) = recursos {
        pin.crear_barra(&r.motor(), &r.d3d(), &ventana);
    }
    let nav = NavegadorWeb::nuevo(ventana.handle(), pin.area_de_la_vista())
        .map_err(|e| tracing::warn!(%e, "navegador: sin la vista de la emergente"))
        .ok()?;
    // Sin el sitio de serie (`pedida` soltada), en la misma vista.
    if !pedida.poner_en(&nav) {
        return None;
    }
    let area = pin.area;
    Some(Emergente {
        nav,
        pin,
        ventana,
        area,
        titulo: String::new(),
    })
}

/// Un evento de la ventana emergente; si se cierra.
fn evento_emergente(
    x: &mut Emergente,
    hw: windows::Win32::Foundation::HWND,
    ev: &EventoOverlay,
) -> bool {
    if x.pin.es_de_la_barra(hw) {
        let (accion, _) = x.pin.evento_barra(ev, &mut x.ventana);
        match accion {
            Some(AccionPin::Cerrar) => return true,
            Some(AccionPin::Fijar) => x.pin.alternar_fijado(&x.ventana),
            Some(AccionPin::PantallaCompleta) => x.pin.alternar_pantalla_completa(&mut x.ventana),
            _ => {}
        }
        return false;
    }
    if x.pin.evento_ventana(ev, &mut x.ventana).consumido {
        return false;
    }
    match ev {
        EventoOverlay::Cerrar => return true,
        EventoOverlay::Tecla { .. } => x.nav.enfocar(),
        EventoOverlay::Pintar | EventoOverlay::CambioDpi => {
            pindesk_web::pintar_fondo(x.ventana.handle().0 as isize, fondo(x.pin.oscuro()))
        }
        _ => {}
    }
    false
}

/// Una vuelta de la ventana emergente; `false` si se cierra.
fn vuelta_emergente(x: &mut Emergente, motor: Option<&pindesk_render::MotorRender>) -> bool {
    for s in x.nav.tomar_sucesos() {
        match s {
            SucesoNav::Cerrar => return false,
            SucesoNav::Titulo(t) => x.titulo = t,
            SucesoNav::Tecla(vk) => match crate::lector_pin::tecla(vk, x.pin.pantalla_completa) {
                Some(true) => return false,
                Some(false) => x.pin.alternar_pantalla_completa(&mut x.ventana),
                None => {}
            },
            _ => {}
        }
    }
    x.pin.seguir_ventana(&mut x.ventana);
    if x.pin.area != x.area {
        x.area = x.pin.area;
        x.nav.redimensionar(x.pin.area_de_la_vista());
    }
    if let Some(m) = motor {
        let nombre = crate::lector_pin::nombre_limpio(&x.titulo);
        x.pin.actualizar(m, &nombre, &[]);
    }
    true
}

/// Donde se dejan los PDF de la web que van al lector.
fn carpeta_de_pdfs() -> PathBuf {
    std::env::temp_dir().join("pindesk-web-pdf")
}

/// Lo de mas de dos dias de la carpeta de los PDF (ya leidos).
fn limpiar_pdfs_viejos() {
    let Ok(dentro) = std::fs::read_dir(carpeta_de_pdfs()) else {
        return;
    };
    let tope = Duration::from_secs(2 * 24 * 3600);
    for e in dentro.flatten() {
        let viejo = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|d| d > tope);
        if viejo {
            let p = e.path();
            let _ = if p.is_dir() {
                std::fs::remove_dir_all(&p)
            } else {
                std::fs::remove_file(&p)
            };
        }
    }
}

/// **El PDF bajado, al lector de PinDesk** («de paso»: su barra trae
/// guardar en el chat). Falso si no era un PDF.
fn abrir_pdf_bajado(d: &pindesk_web::navegador::Descarga, ruta: &Path) -> bool {
    use std::io::Read as _;
    let mut cabeza = [0u8; 1024];
    let leidos = std::fs::File::open(ruta)
        .and_then(|mut f| f.read(&mut cabeza))
        .unwrap_or(0);
    if !pdfs::parece_un_pdf(&cabeza[..leidos]) {
        let _ = std::fs::remove_file(ruta);
        return false;
    }
    let nombre = match Path::new(&d.sugerida).file_name() {
        Some(f) if pdfs::nombre_de_la_disposicion(&d.disposicion).is_none() => {
            pdfs::nombre(&format!("/{}", f.to_string_lossy()), "")
        }
        _ => pdfs::nombre(&d.uri, &d.disposicion),
    };
    let carpeta = carpeta_de_pdfs().join(pindesk_shell::entorno::ahora_utc_ms().to_string());
    let destino = carpeta.join(&nombre);
    if std::fs::create_dir_all(&carpeta)
        .and_then(|()| std::fs::rename(ruta, &destino))
        .is_err()
    {
        let _ = std::fs::remove_file(ruta);
        return false;
    }
    let pedido = crate::abrir_de_paso::pedido_tocado(&[destino]);
    crate::asistente::acciones::mandar_a_pindesk()(&pedido);
    true
}

/// Un aviso en la burbuja de la pagina, que se va solo.
fn avisar(nav: &NavegadorWeb, st: &mut EnLaVentana, texto: String, segundos: u64) {
    st.burbuja = texto;
    st.quitar_burbuja = Some(Instant::now() + Duration::from_secs(segundos));
    nav.ejecutar(&guion::burbuja(&st.burbuja, st.de_noche), Box::new(|_| {}));
}

/// Los guiones de quitar anuncios en la pagina de ahora.
fn aplicar_anuncios(nav: &NavegadorWeb, anuncios: &Anuncios, url: &str) {
    let d = dominio_de(url);
    let guiones = anuncios.guiones(&d);
    if guiones.is_empty() {
        nav.ejecutar(anuncios::GUION_QUITAR_HUECOS, Box::new(|_| {}));
    }
    for g in guiones {
        nav.ejecutar(g, Box::new(|_| {}));
    }
}

fn fondo(oscuro: bool) -> (u8, u8, u8) {
    crate::visor_html::fondo(oscuro)
}

/// **Abrir una web pedida al asistente** («abre ChatGPT», Android
/// ee125307): en el navegador de PinDesk si se puede usar; si no, en el
/// navegador del sistema. Solo `https://`.
pub fn abrir_web(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        // El agente ya solo pide `https://` (`asistentes_web::direccion`).
        return Err(url.to_string());
    }
    if disponible_ahora() {
        let tx = canal()?;
        let (r, _no_se_espera) = channel();
        if tx.send(Orden::Abrir(url.to_string(), r)).is_ok() {
            return Ok(());
        }
    }
    pindesk_shell::abrir::abrir(Path::new(url)).map_err(|e| e.to_string())
}

/// La pagina con la que nace el navegador abierto desde la barra inferior.
const PAGINA_DE_INICIO: &str = "https://www.google.com/";

/// **Abre el navegador** (el hueco «Navegador» de la barra inferior,
/// Android 0.284): si ya esta abierto se deja como esta (el agente puede
/// estar trabajando en el); si no, nace en la pagina de inicio. Espera a
/// que nazca: llamarlo fuera del hilo de una ventana.
pub fn abrir_navegador() -> Result<(), String> {
    let ya = VENTANA
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|tx| tx.send(Orden::Ping).is_ok());
    if ya {
        return Ok(());
    }
    abrir_web(PAGINA_DE_INICIO)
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
    /// El bloqueo de anuncios (lo lee tambien el filtro del navegador).
    anuncios: Rc<RefCell<Anuncios>>,
    /// La pagina de ahora es un PDF (por la direccion o por su tipo).
    es_pdf: Rc<Cell<bool>>,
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
        anuncios: Rc::new(RefCell::new(
            fichero_anuncios()
                .and_then(|f| std::fs::read_to_string(f).ok())
                .map(|t| Anuncios::de_json(&t))
                .unwrap_or_default(),
        )),
        es_pdf: Rc::default(),
    };
    nav.poner_oscuro(st.de_noche);
    {
        let a = st.anuncios.clone();
        let filtro: pindesk_web::navegador::Filtro = Rc::new(move |recurso, pagina, principal| {
            a.borrow().bloquea(recurso, pagina, principal)
        });
        if let Err(e) = nav.filtrar(Some(filtro)) {
            tracing::warn!(%e, "navegador: sin bloqueo de anuncios");
        }
    }
    // El PDF de la pagina que se esta haciendo (llega en este hilo).
    let pdf_hecho: Rc<RefCell<Option<(PathBuf, String, bool)>>> = Rc::default();
    // El HTML de la pagina (lo hace otro hilo: baja estilos e imagenes).
    let (html_tx, html_rx) = channel::<(Option<PathBuf>, String)>();
    // **Los PDF de la web, al lector** (Android ee125307): la descarga de
    // un PDF (o la pedida con «Abrir en el lector») se queda en una carpeta
    // de paso en vez de pararse.
    let pedido_lector: Rc<Cell<Option<Instant>>> = Rc::default();
    {
        let pedido = pedido_lector.clone();
        let desvio: pindesk_web::navegador::Desvio = Rc::new(move |d| {
            let pedida = pedido
                .get()
                .is_some_and(|t| t.elapsed() < Duration::from_secs(20));
            if !(pdfs::es_pdf(&d.uri, &d.tipo, &d.disposicion) || pedida)
                || d.bytes.is_some_and(|b| b > pdfs::LIMITE)
            {
                return None;
            }
            pedido.set(None);
            let carpeta = carpeta_de_pdfs();
            std::fs::create_dir_all(&carpeta).ok()?;
            Some(carpeta.join(format!(
                "bajada-{}.pdf",
                pindesk_shell::entorno::ahora_utc_ms()
            )))
        });
        nav.desviar_descargas(Some(desvio));
    }
    limpiar_pdfs_viejos();
    // **El microfono y las ventanas de inicio de sesion** (Android
    // ee125307): el micro se pregunta por sitio; la emergente de un toque,
    // a su ventana. Nada de eso mientras navega el agente.
    let agente_navega: Rc<Cell<bool>> = Rc::default();
    let mut micro = fichero_micro()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|t| permisos::Microfono::de_json(&t))
        .unwrap_or_default();
    {
        let agente = agente_navega.clone();
        nav.ventanas_propias(Some(Rc::new(move |u, toque, medidas| {
            permisos::ventana_propia(u, toque, medidas, agente.get())
        })));
    }
    let mut emergentes: Vec<Emergente> = Vec::new();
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
                SucesoNav::Bajada { descarga, ruta } => {
                    if !abrir_pdf_bajado(&descarga, &ruta) {
                        avisar(&nav, &mut st, textos.t("navegar-pdf-mal"), 5);
                    }
                }
                SucesoNav::Cargando(u) => {
                    st.es_pdf.set(pdfs::direccion_de_pdf(&u));
                    // **El inicio de sesion de Google** (Android 086aa6c4):
                    // puede negarse dentro de una app; se avisa de abrirlo
                    // fuera, sin parar nada.
                    if anuncios::es_login_de_google(&u) && !st.trabajando {
                        st.burbuja = textos.t("navegar-login-google");
                        st.quitar_burbuja = Some(Instant::now() + Duration::from_secs(12));
                    }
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
                    // Un PDF que no acaba en `.pdf`: por su tipo.
                    if !st.es_pdf.get() {
                        let es = st.es_pdf.clone();
                        nav.ejecutar(
                            pdfs::GUION_TIPO,
                            Box::new(move |t| {
                                if pdfs::es_pdf("", t.trim_matches('"'), "") {
                                    es.set(true);
                                }
                            }),
                        );
                    }
                    // Lo que este en la pagina, aunque no cargara del todo.
                    for r in st.esperando.drain(..) {
                        let _ = r.send(Ok(()));
                    }
                    st.de_noche = st.noche.de_noche(&dominio_de(&st.url), pin.oscuro());
                    aplicar_noche(&nav, st.de_noche);
                    aplicar_anuncios(&nav, &st.anuncios.borrow(), &st.url);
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
                // El video a pantalla completa: la ventana tambien (y al
                // salir, vuelve).
                // La pagina principal no se cierra a si misma.
                SucesoNav::Cerrar => {}
                SucesoNav::PantallaCompleta(si) => {
                    if si != pin.pantalla_completa {
                        pin.alternar_pantalla_completa(&mut ventana);
                    }
                }
            }
        }
        // El PDF de la pagina, ya escrito: a «Mensajes guardados».
        let hecho = pdf_hecho.borrow_mut().take();
        if let Some((pdf, nombre, bien)) = hecho {
            let texto = if bien && al_chat(&pdf, &nombre) {
                let mut a = fluent_bundle::FluentArgs::new();
                a.set("nombre", nombre);
                textos.t_args("navegar-guardado-pdf", &a)
            } else {
                tracing::warn!(bien, "navegador: la pagina no se guardo en PDF");
                let _ = std::fs::remove_file(&pdf);
                textos.t("navegar-guardar-pdf-mal")
            };
            avisar(&nav, &mut st, texto, 5);
        }
        // El HTML de la pagina, ya hecho: a «Mensajes guardados».
        while let Ok((ruta, nombre)) = html_rx.try_recv() {
            let texto = match ruta {
                Some(r) if al_chat(&r, &nombre) => {
                    let mut a = fluent_bundle::FluentArgs::new();
                    a.set("nombre", nombre);
                    textos.t_args("navegar-guardado-pdf", &a)
                }
                _ => textos.t("navegar-guardar-html-mal"),
            };
            avisar(&nav, &mut st, texto, 5);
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
        agente_navega.set(st.trabajando);
        for pedida in nav.tomar_ventanas() {
            if let Some(x) = abrir_emergente(pedida, &pin, recursos.as_ref()) {
                emergentes.push(x);
            }
        }
        let micros: Vec<_> = nav
            .tomar_micros()
            .into_iter()
            .chain(emergentes.iter().flat_map(|x| x.nav.tomar_micros()))
            .collect();
        for m in micros {
            contestar_micro(m, &mut micro, st.trabajando, &ventana, textos);
        }
        for (hw, evento) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if let Some(i) = emergentes
                .iter()
                .position(|x| x.pin.es_de_la_barra(hw) || x.ventana.handle() == hw)
            {
                if evento_emergente(&mut emergentes[i], hw, &evento) {
                    emergentes.remove(i);
                }
                continue;
            }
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
                    Some(AccionPin::Propio(ANUNCIOS)) => {
                        let d = dominio_de(&st.url);
                        st.anuncios.borrow_mut().cambiar(&d);
                        if let Some(f) = fichero_anuncios()
                            && let Err(e) = std::fs::write(&f, st.anuncios.borrow().a_json())
                        {
                            tracing::warn!(?e, "navegador: no se pudo guardar lo de los anuncios");
                        }
                        // Lo ya cargado no vuelve: se recarga sin (o con) ellos.
                        nav.recargar();
                    }
                    Some(AccionPin::Propio(ASISTENTES)) => {
                        // **Los accesos a los asistentes web** (Android
                        // ee125307): ChatGPT, DeepSeek, Claude... en esta
                        // misma ventana.
                        let lista = pindesk_frase::asistentes_web::DE_SERIE;
                        let entradas: Vec<(u32, String)> = lista
                            .iter()
                            .enumerate()
                            .map(|(i, a)| (i as u32 + 1, a.nombre.to_string()))
                            .collect();
                        if let Some(i) = pindesk_shell::menu_llano(ventana.handle(), &entradas)
                            && let Some(a) = lista.get(i as usize - 1)
                            && let Err(e) = nav.ir(a.url)
                        {
                            tracing::warn!(%e, "navegador: no se pudo abrir el asistente");
                        }
                    }
                    Some(AccionPin::Propio(GUARDAR)) => {
                        // **En PDF o en HTML** (Android afbfee67).
                        let entradas = [
                            (1, textos.t("navegar-formato-pdf")),
                            (2, textos.t("navegar-formato-html")),
                        ];
                        match pindesk_shell::menu_llano(ventana.handle(), &entradas) {
                            Some(1) => {
                                let nombre = nombre_del_pdf(&st.titulo, &st.url);
                                let pdf = std::env::temp_dir().join(format!(
                                    "pindesk-web-{}.pdf",
                                    pindesk_shell::entorno::ahora_utc_ms()
                                ));
                                let hecho = pdf_hecho.clone();
                                let ruta = pdf.clone();
                                nav.guardar_pdf(
                                    &pdf,
                                    Box::new(move |bien| {
                                        *hecho.borrow_mut() = Some((ruta, nombre, bien))
                                    }),
                                );
                            }
                            Some(2) => {
                                avisar(&nav, &mut st, textos.t("navegar-guardando-html"), 30);
                                guardar_html(&nav, &st, html_tx.clone());
                            }
                            _ => {}
                        }
                    }
                    Some(AccionPin::Propio(LECTOR)) => {
                        // La pagina es un PDF: se descarga desde ella misma
                        // (con su sesion) y la descarga va al lector.
                        pedido_lector.set(Some(Instant::now()));
                        nav.ejecutar(
                            pdfs::GUION_BAJAR,
                            Box::new(|r| {
                                if r != "true" {
                                    tracing::warn!(%r, "navegador: el PDF no se pudo pedir");
                                }
                            }),
                        );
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
        emergentes.retain_mut(|x| vuelta_emergente(x, motor.as_deref()));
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
        let sin_anuncios = st.anuncios.borrow().activo_en(&dominio_de(&st.url));
        let propios = botones(st.de_noche, sin_anuncios, st.trabajando, st.es_pdf.get());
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
    fn el_pdf_se_llama_como_la_pagina() {
        assert_eq!(
            super::nombre_del_pdf("Precios: A/B «2026»?", "https://x.es"),
            "Precios A B «2026».pdf"
        );
        assert_eq!(
            super::nombre_del_pdf("  ", "https://www.iberia.com/es/"),
            "iberia.com.pdf"
        );
        assert_eq!(super::nombre_del_pdf("...", ""), "web.pdf");
    }

    #[test]
    fn los_numeros_llegan_como_numero_o_como_texto() {
        let v = serde_json::json!({"id": 12, "otro": "[7]", "malo": "x"});
        assert_eq!(entero(&v, "id"), Some(12));
        assert_eq!(entero(&v, "otro"), Some(7));
        assert_eq!(entero(&v, "malo"), None);
    }
}
