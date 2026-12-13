//! **La pestana de la bandeja en el borde de la pantalla** (13-dic-2026).
//!
//! El dueno vio la pestana plegada de la barra de los visores (la pastilla
//! blanca con «‹» y el icono de la bandeja) y la quiso «en todo Windows, no
//! dentro del visualizador [...] siempre en el lateral de la pantalla en
//! modo semitransparente». Es esa misma pastilla
//! (`super::fila::pintar_pestana`) en una ventana propia:
//!
//! - **siempre encima, sin boton en la barra de tareas y sin robar el foco**
//!   (`VentanaOverlay::nueva`, que es TOPMOST | TOOLWINDOW, y
//!   `poner_sin_activar`); nace al arrancar PinDesk y vive con el;
//! - **semitransparente en reposo** (la mitad, con la opacidad del
//!   compositor) y opaca con el raton encima;
//! - pegada al **borde derecho del monitor principal**, a la altura que se
//!   la deje: se arrastra arriba y abajo por el borde y la altura se
//!   recuerda (`<datos>\bandeja\pestana.txt`, aparte del TOML de ajustes
//!   para no pisarse con la ventana de Ajustes, que lo reescribe entero);
//! - **se esconde sola** mientras haya algo a pantalla completa delante
//!   (`pindesk_shell::no_molestar::pantalla_completa`) y vuelve al salir;
//! - **un clic** despliega la ventana de la bandeja junto a ella (otro clic,
//!   o `Esc` en la ventana, la pliega); **el clic derecho**: abrirla,
//!   «Agrupar capturas» y «Limpiar»;
//! - **el numero** de elementos de la bandeja, en su insignia (el total: es
//!   lo que hay para jalar; los «nuevos desde la ultima vez» obligarian a
//!   llevar la cuenta de cuando se abrio y no dicen cuanto hay);
//! - **soltar encima** guarda en la bandeja (el mismo
//!   `aceptar_arrastre_de_fuera_con_todo`); **mientras algo se arrastra**
//!   encima o cerca (con el boton pulsado a menos de
//!   `pestana_de_la_bandeja::HOLGURA_X` del borde), crece hasta una franja
//!   de «suelta aqui» y vuelve a encogerse sola al alejarse, soltar o
//!   cancelar;
//! - **tras una captura** ensena su miniatura los `icono_segundos` de los
//!   ajustes (el papel del recuadro de la esquina de la pila de capturas,
//!   que ya no existe) y, con «Agrupar» armado, lleva el borde azul.
//!
//! Lo puro (medidas, sitio, la animacion) en
//! `pindesk_ui::pestana_de_la_bandeja`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use pindesk_geom::{Punto, Rect};
use pindesk_render::icono::material as mi;
use pindesk_render::{Pintor, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, FormaCursorWin, VentanaOverlay};
use pindesk_store::Catalogo;
use pindesk_ui::lista_de_marcos::{Caja, UMBRAL_DE_ARRASTRE};
use pindesk_ui::pestana_de_la_bandeja::{self as pt, Modo};
use windows::Win32::Foundation::HWND;

use super::Fila;
use super::fila::{self, Miniaturas};
use crate::overlay::Recursos;

/// La pestana viva (su `hwnd`; -1 mientras nace).
static VIVA: Mutex<Option<isize>> = Mutex::new(None);
static CERRAR: AtomicBool = AtomicBool::new(false);
/// Donde esta ahora (para abrir la ventana junto a ella), si se ve.
static SITIO: Mutex<Option<Rect>> = Mutex::new(None);
/// Hasta cuando ensena la ultima captura.
static DESTELLO: Mutex<Option<Instant>> = Mutex::new(None);

const OPACIDAD_EN_REPOSO: f32 = 0.5;
const MENU_ABRIR: u32 = 1;
const MENU_AGRUPAR: u32 = 2;
const MENU_LIMPIAR: u32 = 3;

/// **Saca la pestana** (si no esta ya).
pub(crate) fn abrir() {
    {
        let mut v = VIVA.lock().unwrap_or_else(|e| e.into_inner());
        if v.is_some() {
            return;
        }
        *v = Some(-1);
    }
    CERRAR.store(false, Ordering::Relaxed);
    let lanzado = std::thread::Builder::new()
        .name("bandeja-pestana".into())
        .spawn(|| {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let textos = Catalogo::nuevo(crate::salida::idioma_actual());
            let mut e = Estado::default();
            if let Err(err) = crate::dispositivo_perdido::con_recursos("bandeja-pestana", |r| {
                vivir(r, &textos, &mut e)
            }) {
                tracing::warn!(?err, "la pestana de la bandeja no salio");
            }
            *SITIO.lock().unwrap_or_else(|e| e.into_inner()) = None;
            *VIVA.lock().unwrap_or_else(|e| e.into_inner()) = None;
        });
    if let Err(err) = lanzado {
        *VIVA.lock().unwrap_or_else(|e| e.into_inner()) = None;
        tracing::warn!(?err, "sin hilo para la pestana de la bandeja");
    }
}

/// **Quita la pestana** (el interruptor de Ajustes).
pub(crate) fn cerrar() {
    let h = *VIVA.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(h) = h {
        CERRAR.store(true, Ordering::Relaxed);
        if h > 0 {
            pindesk_shell::overlay::despertar(h);
        }
    }
}

/// Donde esta la pestana, si se ve.
pub(crate) fn sitio() -> Option<Rect> {
    *SITIO.lock().unwrap_or_else(|e| e.into_inner())
}

/// **Ensena la ultima captura** un momento (desde el hilo de la bandeja).
pub(crate) fn destello() {
    let s = super::destello_segundos();
    if s == 0 {
        return;
    }
    *DESTELLO.lock().unwrap_or_else(|e| e.into_inner()) =
        Some(Instant::now() + Duration::from_secs(u64::from(s)));
    let h = *VIVA.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(h) = h.filter(|h| *h > 0) {
        pindesk_shell::overlay::despertar(h);
    }
}

fn destellando() -> bool {
    DESTELLO
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some_and(|t| Instant::now() < t)
}

fn ruta_de_la_altura() -> std::path::PathBuf {
    super::carpeta().join("pestana.txt")
}

fn leer_altura() -> f32 {
    std::fs::read_to_string(ruta_de_la_altura())
        .ok()
        .and_then(|t| pt::leer_fraccion(&t))
        .unwrap_or(0.5)
}

fn guardar_altura(f: f32) {
    let ruta = ruta_de_la_altura();
    let _ = ruta.parent().map(std::fs::create_dir_all);
    if let Err(err) = std::fs::write(&ruta, format!("{f:.4}")) {
        tracing::debug!(?err, "pestana: la altura no se guardo");
    }
}

#[derive(Default)]
struct Estado {
    filas: Vec<Fila>,
    version: u64,
    minis: Miniaturas,
    /// Algo de fuera arrastrandose encima (el destino OLE).
    soltando: bool,
}

fn caja(r: Rect) -> Caja {
    Caja {
        x: r.x as f32,
        y: r.y as f32,
        ancho: r.ancho as f32,
        alto: r.alto as f32,
    }
}

fn rect(c: Caja) -> Rect {
    Rect {
        x: c.x.round() as i32,
        y: c.y.round() as i32,
        ancho: c.ancho.round().max(1.0) as u32,
        alto: c.alto.round().max(1.0) as u32,
    }
}

fn vivir(recursos: &Recursos, textos: &Catalogo, e: &mut Estado) -> Result<()> {
    e.minis.soltar();
    e.version = 0;
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let monitor = monitores.principal().context("sin monitor")?.to_owned();
    let area = caja(monitor.area_trabajo);
    let s = monitor.escala_por_cien as f32 / 100.0;
    let mut fraccion = leer_altura();
    let px = |(w, h): (f32, f32)| (w * s, h * s);
    let mut tam = px(pt::medida(Modo::Reposo));
    let mut marco = rect(pt::colocar(area, fraccion, tam));
    let mut ventana = VentanaOverlay::nueva(marco).context("sin ventana para la pestana")?;
    ventana.poner_sin_activar();
    let motor = recursos.motor();
    let superficie = Superficie::nueva(
        &motor,
        &recursos.d3d(),
        ventana.handle(),
        marco.ancho,
        marco.alto,
    )
    .context("sin superficie para la pestana")?;
    let hwnd = ventana.handle();
    let h_isize = hwnd.0 as isize;
    let con_ole = pindesk_shell::soltar_encima::aceptar_arrastre_de_fuera_con_todo(hwnd);
    ventana.aceptar_ficheros(true);
    super::vigilar(h_isize);
    *VIVA.lock().unwrap_or_else(|e| e.into_inner()) = Some(h_isize);
    tracing::info!(con_ole, "bandeja: pestana en el borde");

    let mut escondida = pindesk_shell::no_molestar::pantalla_completa();
    if !escondida {
        ventana.mostrar();
        *SITIO.lock().unwrap_or_else(|e| e.into_inner()) = Some(marco);
    }
    let mut mirado_pantalla = Instant::now();
    let mut opacidad = -1.0f32;
    // Pulsado: donde, el marco de entonces y si ya se arrastra.
    let mut pulsado: Option<(Punto, Rect, bool)> = None;
    let mut hay_que_pintar = true;
    let mut tema_visto = crate::v2::tema::huella();
    let _despertador = crate::v2::tema::Despertador::nuevo(h_isize);
    let mut vivo = true;
    while vivo {
        if CERRAR.swap(false, Ordering::Relaxed) {
            break;
        }
        if crate::v2::tema::cambio(&mut tema_visto) {
            hay_que_pintar = true;
        }
        let v = super::version();
        if v != e.version {
            e.version = v;
            e.filas = super::filas();
            hay_que_pintar = true;
        }
        if e.minis.subir(&motor, &e.filas) {
            hay_que_pintar = true;
        }
        pindesk_shell::overlay::bombear_pendientes();
        let mut clic = false;
        let mut menu = false;
        for (hw, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if hw != hwnd {
                continue;
            }
            hay_que_pintar = true;
            match ev {
                EventoOverlay::Cerrar => vivo = false,
                EventoOverlay::BotonPulsado(p) => {
                    pulsado = Some((p, marco, false));
                    ventana.capturar_raton();
                }
                EventoOverlay::RatonMovido(p) => {
                    if let Some((desde, origen, arrastrando)) = pulsado.as_mut() {
                        let dy = (p.y - desde.y) as f32;
                        if !*arrastrando && dy.abs() > UMBRAL_DE_ARRASTRE * s {
                            *arrastrando = true;
                        }
                        if *arrastrando {
                            // Solo arriba y abajo, por el borde.
                            let centro =
                                (origen.y + p.y - desde.y) as f32 + marco.alto as f32 / 2.0;
                            fraccion = pt::fraccion(area, centro);
                            marco = rect(pt::colocar(area, fraccion, tam));
                            ventana.mover(marco);
                        }
                    }
                }
                EventoOverlay::BotonSoltado(_) => {
                    ventana.soltar_raton();
                    match pulsado.take() {
                        Some((_, _, true)) => guardar_altura(fraccion),
                        Some((_, _, false)) => clic = true,
                        None => {}
                    }
                }
                EventoOverlay::BotonDerechoPulsado(_) => menu = true,
                EventoOverlay::FicherosEncima(_) => e.soltando = true,
                EventoOverlay::FicherosFuera => e.soltando = false,
                EventoOverlay::FicherosSoltados => {
                    e.soltando = false;
                    let rutas = pindesk_shell::overlay::ficheros_soltados();
                    if !rutas.is_empty() {
                        super::guardar_ficheros(rutas, pindesk_bandeja::Origen::Soltado);
                    }
                }
                _ => {}
            }
        }
        if !vivo {
            break;
        }
        if clic {
            if super::ventana::abierta() {
                super::ventana::cerrar();
            } else {
                super::ventana::abrir();
            }
        }
        if menu {
            menu_de_la_pestana(hwnd, textos);
            hay_que_pintar = true;
        }
        // A pantalla completa, fuera (se mira cada segundo).
        if mirado_pantalla.elapsed() > Duration::from_millis(1000) {
            mirado_pantalla = Instant::now();
            let ahora = pindesk_shell::no_molestar::pantalla_completa();
            if ahora != escondida {
                escondida = ahora;
                if escondida {
                    ventana.ocultar();
                    *SITIO.lock().unwrap_or_else(|e| e.into_inner()) = None;
                } else {
                    ventana.mostrar();
                    hay_que_pintar = true;
                }
            }
        }
        // El raton: encima (opaca) o arrastrando algo cerca (crece).
        let cursor = pindesk_shell::overlay::cursor_ahora();
        let q = cursor.map(|c| (c.x as f32, c.y as f32));
        let encima = q.is_some_and(|q| pt::cerca(q, caja(marco), (0.0, 0.0)));
        let arrastre_cerca = pulsado.is_none()
            && !escondida
            && pindesk_shell::entrada::boton_del_raton_pulsado()
            && q.is_some_and(|q| pt::cerca(q, caja(marco), (pt::HOLGURA_X * s, pt::HOLGURA_Y * s)));
        let destello = destellando();
        let modo = if e.soltando || arrastre_cerca {
            Modo::Soltar
        } else if destello {
            Modo::Destello
        } else {
            Modo::Reposo
        };
        let objetivo = px(pt::medida(modo));
        let animando = tam != objetivo;
        if animando {
            tam = pt::acercar(tam, objetivo, 0.4);
            marco = rect(pt::colocar(area, fraccion, tam));
            ventana.mover(marco);
            let _ = superficie.redimensionar(marco.ancho, marco.alto);
            hay_que_pintar = true;
        }
        if !escondida {
            *SITIO.lock().unwrap_or_else(|e| e.into_inner()) = Some(marco);
        }
        let quiere = if encima || modo != Modo::Reposo || super::ventana::abierta() {
            1.0
        } else {
            OPACIDAD_EN_REPOSO
        };
        if quiere != opacidad {
            opacidad = quiere;
            superficie.poner_opacidad(opacidad);
            hay_que_pintar = true;
        }
        ventana.poner_cursor(FormaCursorWin::Giro);
        if hay_que_pintar && !escondida {
            hay_que_pintar = false;
            if let Ok(destino) = superficie.empezar(&motor) {
                let _ = motor.dibujar(&destino, |p: &Pintor| {
                    p.limpiar_transparente();
                    pintar(
                        p,
                        e,
                        modo,
                        encima,
                        (marco.ancho as f32, marco.alto as f32),
                        textos,
                        s,
                    );
                });
                let _ = superficie.presentar();
            }
        }
        let espera = if animando {
            16
        } else if encima
            || modo != Modo::Reposo
            || pindesk_shell::entrada::boton_del_raton_pulsado()
        {
            60
        } else {
            400
        };
        pindesk_shell::overlay::esperar_eventos(Some(espera));
    }
    pindesk_shell::soltar_encima::dejar_arrastre_de_fuera(hwnd);
    super::dejar_de_vigilar(h_isize);
    *SITIO.lock().unwrap_or_else(|e| e.into_inner()) = None;
    ventana.ocultar();
    Ok(())
}

/// El clic derecho de la pestana: abrir la bandeja, «Agrupar capturas»
/// (armar o soltar la tanda) y «Limpiar».
fn menu_de_la_pestana(hwnd: HWND, textos: &Catalogo) {
    let agrupar = if super::agrupando() {
        textos.t("btemp-sin-agrupar-menu")
    } else {
        textos.t("btemp-agrupar-menu")
    };
    let entradas = vec![
        (MENU_ABRIR, textos.t("btemp-desplegar"), true),
        (MENU_AGRUPAR, agrupar, super::agrupar_encendido()),
        (MENU_LIMPIAR, textos.t("btemp-limpiar"), true),
    ];
    match pindesk_shell::menu_llano_con(hwnd, &entradas) {
        Some(MENU_ABRIR) => super::ventana::abrir(),
        Some(MENU_AGRUPAR) => super::armar(!super::agrupando()),
        Some(MENU_LIMPIAR) => {
            let _ = super::preguntar_y_vaciar(hwnd, textos);
        }
        _ => {}
    }
}

fn rf(c: Caja) -> RectF {
    RectF {
        x: c.x,
        y: c.y,
        ancho: c.ancho,
        alto: c.alto,
    }
}

fn pintar(
    p: &Pintor,
    e: &Estado,
    modo: Modo,
    encima: bool,
    (w, h): (f32, f32),
    textos: &Catalogo,
    s: f32,
) {
    let t = crate::v2::pal();
    let c = rf(pt::pastilla(w, h, s));
    let n = e.filas.iter().filter(|f| f.pieza.is_none()).count();
    match modo {
        Modo::Reposo => {
            fila::pintar_pestana(p, c, encima, true, 1.0, s);
            if n > 0 {
                fila::insignia(p, c.x + c.ancho - 6.0 * s, c.y + 38.0 * s, n, 1.0, s);
            }
        }
        Modo::Destello => {
            fila::pintar_pestana(p, c, encima, false, 1.0, s);
            // La ultima captura, encajada a la derecha del «‹».
            let lado = c.alto - 16.0 * s;
            let mini = RectF {
                x: c.x + 26.0 * s,
                y: c.y + 8.0 * s,
                ancho: c.ancho - 34.0 * s,
                alto: lado,
            };
            let ultima = e.filas.iter().find(|f| f.pieza.is_none());
            match ultima.and_then(|f| e.minis.de(f.clave())) {
                Some((b, iw, ih)) => crate::miniaturas::pintar_recortado(p, b, mini, *iw, *ih),
                None => p.rellenar_redondeado(mini, 6.0 * s, t.caja),
            }
            p.trazar_redondeado(mini, 6.0 * s, 1.0 * s, t.borde);
            if let Some(f) = ultima.filter(|f| f.piezas > 1) {
                fila::insignia(
                    p,
                    mini.x + mini.ancho - 4.0 * s,
                    mini.y + 4.0 * s,
                    f.piezas,
                    1.0,
                    s,
                );
            }
            p.icono(
                &mi::INBOX,
                RectF {
                    x: c.x + 5.0 * s,
                    y: c.y + c.alto - 24.0 * s,
                    ancho: 16.0 * s,
                    alto: 16.0 * s,
                },
                t.suave,
            );
        }
        Modo::Soltar => {
            fila::pintar_pestana(p, c, true, false, 1.0, s);
            let dentro = RectF {
                x: c.x + 8.0 * s,
                y: c.y + 30.0 * s,
                ancho: c.ancho - 16.0 * s,
                alto: c.alto - 38.0 * s,
            };
            fila::pintar_hueco(p, dentro, &textos.t("btemp-suelta-aqui"), e.soltando, s);
        }
    }
    if super::agrupando() {
        // «Agrupar» armado: el borde azul del recuadro de antes.
        p.trazar_redondeado(c, 12.0 * s, 2.0 * s, t.acento);
    }
}
