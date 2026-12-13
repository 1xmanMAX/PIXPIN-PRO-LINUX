//! **Chats archivados** (12-dic-2026, puerto de `ArchivadosActivity.kt` y
//! `PiezasDeArchivados.kt` de Android 0.286; el almacen en
//! `pindesk_proyecto::chats_archivados`, el contenedor y la sincronizacion en
//! `pindesk_sincro::archivados`).
//!
//! - **Archivar**: clic derecho en un chat de la lista › «Archivar» (con
//!   varios marcados con Ctrl+clic, todos). Va en su hilo: un chat con videos
//!   tarda en comprimirse y la lista no se queda parada. Al acabar, el aviso
//!   de abajo dice cuantos y cuantos no (con por que).
//! - **«Archivados · N»**: la fila discreta al pie de la lista (solo si hay y
//!   sin buscar), y «Chats archivados» en el menu del clic derecho de la lista
//!   y del «+». Abre esta hoja: cada chat con sus mensajes, su tamano y cuando
//!   se archivo; las casillas eligen varios y «Desarchivar (N)» los devuelve
//!   tal cual. Pulsar un chat lo abre **en solo lectura** (sus mensajes y el
//!   nombre de sus adjuntos), con «Desarchivar» abajo.
//!
//! La hoja es como la de la foto del chat: siempre encima, en su hilo, con los
//! colores del tema del chat.

#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use pindesk_geom::{Punto, Rect};
use pindesk_proyecto::chats_archivados::{self as almacen_arc, Archivado, Archivador, Linea};
use pindesk_render::{Color, Pintor, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_store::Catalogo;

use super::{Tema, encoger, mi};
use crate::overlay::Recursos;
use crate::ventanita::{Botones, dentro};

const VK_ESCAPE: u32 = 0x1B;
const VK_BACK: u32 = 0x08;
const ANCHO: u32 = 440;
const ALTO: u32 = 600;
const MARGEN: f32 = 14.0;
const FILA: f32 = 58.0;
const LINEA: f32 = 44.0;
const AVISO_DURA: Duration = Duration::from_millis(4000);

// --- Archivar desde la lista --------------------------------------------------

/// Lo que dice el aviso de la lista al acabar de archivar: la clave y sus
/// numeros (el catalogo no cruza hilos; se traduce al tomarlo).
static AVISO: Mutex<Vec<(&'static str, String, String)>> = Mutex::new(Vec::new());
/// Si hay un archivar en marcha (no se lanzan dos a la vez).
static ARCHIVANDO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn dejar_aviso(clave: &'static str, arg: &str, valor: String) {
    AVISO
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((clave, arg.to_string(), valor));
    super::refrescar();
}

/// **Archiva las fichas `ids` en su hilo** y, al acabar, deja el aviso y
/// relee la lista.
pub(super) fn archivar_en_fondo(raiz: &Path, ids: Vec<String>) {
    if ids.is_empty() || ARCHIVANDO.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let raiz = raiz.to_path_buf();
    let hilo = std::thread::Builder::new()
        .name("archivar-chats".into())
        .spawn(move || {
            let ahora = pindesk_shell::entorno::ahora_utc_ms();
            match Archivador::nuevo(&raiz).archivar(&ids, ahora) {
                Ok(r) => {
                    tracing::info!(
                        hechos = r.hechos.len(),
                        saltados = r.saltados.len(),
                        "chats archivados"
                    );
                    if !r.hechos.is_empty() {
                        dejar_aviso("arc-hecho", "n", r.hechos.len().to_string());
                    }
                    if !r.saltados.is_empty() {
                        dejar_aviso("arc-saltados", "n", r.saltados.len().to_string());
                    }
                }
                Err(e) => {
                    tracing::warn!(?e, "no se pudieron archivar los chats");
                    dejar_aviso("arc-no-se-pudo", "error", e.to_string());
                }
            }
            ARCHIVANDO.store(false, std::sync::atomic::Ordering::SeqCst);
        });
    if let Err(e) = hilo {
        ARCHIVANDO.store(false, std::sync::atomic::Ordering::SeqCst);
        tracing::warn!(?e, "no se pudo lanzar el hilo de archivar");
    }
}

/// Si se esta archivando ahora (el aviso «Archivando…» de la lista).
pub(super) fn archivando() -> bool {
    ARCHIVANDO.load(std::sync::atomic::Ordering::SeqCst)
}

/// El aviso que toque ensenar en la lista, ya traducido (el ultimo gana).
pub(super) fn tomar_aviso(textos: &Catalogo) -> Option<String> {
    let v: Vec<_> = std::mem::take(&mut *AVISO.lock().unwrap_or_else(|e| e.into_inner()));
    let textos: Vec<String> = v
        .into_iter()
        .map(|(clave, arg, valor)| {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set(arg, valor);
            textos.t_args(clave, &a)
        })
        .collect();
    (!textos.is_empty()).then(|| textos.join(" · "))
}

/// Si la ficha `f` se puede archivar (para ofrecer «Archivar» en su menu).
pub(super) fn archivable(raiz: &Path, f: &pindesk_proyecto::almacen::Ficha) -> bool {
    almacen_arc::motivo_para_no(raiz, f).is_none()
}

/// **La fila «Archivados · N»** al pie de la lista: discreta, con su icono,
/// como en el movil (y en Telegram). `r` es el sitio de la fila.
pub(super) fn pintar_pie(
    p: &Pintor,
    r: RectF,
    tema: &Tema,
    textos: &Catalogo,
    n: usize,
    sobre: bool,
    e: f32,
) {
    if sobre {
        p.rellenar(r, tema.fila_sobre);
    }
    let lado = 20.0 * e;
    let x = r.x + 18.0 * e;
    p.icono(
        &mi::FOLDER,
        RectF {
            x,
            y: r.y + (r.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        tema.apagado,
    );
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("n", n.to_string());
    let t = textos.t_args("arc-archivados-n", &a);
    let tam = 13.0 * e;
    let (_, h) = p.medir_texto(&t, tam);
    let tx = x + lado + 14.0 * e;
    p.texto_linea(
        &t,
        tx,
        r.y + (r.alto - h) / 2.0,
        tam,
        (r.x + r.ancho - tx - 12.0 * e).max(0.0),
        tema.apagado,
    );
}

// --- La hoja ------------------------------------------------------------------

/// Los rotulos, ya traducidos (el `Catalogo` no cruza hilos).
#[derive(Debug, Clone)]
struct Rotulos {
    titulo: String,
    vacio: String,
    explicacion: String,
    solo_lectura: String,
    desarchivar: String,
    desarchivando: String,
    /// Las plantillas con sus `{ $… }`: se rellenan al pintar.
    desarchivar_n: String,
    detalle: String,
    detalle_sin: String,
    total: String,
    adjunto: String,
    hecho: String,
    no_se_pudo: String,
}

/// Una plantilla con huecos `{ $n }`, sin el catalogo: sus textos se
/// tradujeron con marcas y aqui se ponen los valores.
fn rellenar(plantilla: &str, pares: &[(&str, &str)]) -> String {
    let mut t = plantilla.to_string();
    for (k, v) in pares {
        t = t.replace(&format!("\u{1}{k}\u{1}"), v);
    }
    t
}

impl Rotulos {
    fn de(t: &Catalogo) -> Rotulos {
        // Cada plantilla con sus huecos marcados, para rellenarla luego en
        // otro hilo.
        let con = |clave: &str, nombres: &[&str]| {
            let mut a = fluent_bundle::FluentArgs::new();
            for n in nombres {
                a.set(*n, format!("\u{1}{n}\u{1}"));
            }
            t.t_args(clave, &a).replace(['\u{2068}', '\u{2069}'], "")
        };
        Rotulos {
            titulo: t.t("arc-titulo"),
            vacio: t.t("arc-vacio"),
            explicacion: t.t("arc-explicacion"),
            solo_lectura: t.t("arc-solo-lectura"),
            desarchivar: t.t("arc-desarchivar"),
            desarchivando: t.t("arc-desarchivando"),
            desarchivar_n: con("arc-desarchivar-n", &["n"]),
            detalle: con("arc-detalle", &["n", "tamano", "fecha"]),
            detalle_sin: con("arc-detalle-sin-archivos", &["n", "fecha"]),
            total: con("arc-tamano-total", &["n", "tamano"]),
            adjunto: con("arc-adjunto", &["nombre"]),
            hecho: con("arc-desarchivado", &["n"]),
            no_se_pudo: con("arc-no-se-pudo-desarchivar", &["error"]),
        }
    }
}

/// La hoja abierta, si hay una: solo cabe una (`0` mientras nace).
static ABIERTA: Mutex<Option<isize>> = Mutex::new(None);

/// **Abre «Chats archivados»**, o trae delante la que ya esta.
pub(super) fn abrir(raiz: &Path, textos: &Catalogo) {
    {
        let mut g = ABIERTA.lock().unwrap_or_else(|e| e.into_inner());
        match *g {
            Some(0) => return,
            Some(h) => {
                VentanaOverlay::restaurar_de_hwnd(windows::Win32::Foundation::HWND(h as *mut _));
                return;
            }
            None => *g = Some(0),
        }
    }
    let raiz = raiz.to_path_buf();
    let rotulos = Rotulos::de(textos);
    let hecho = std::thread::Builder::new()
        .name("chats-archivados".into())
        .spawn(move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            if let Err(e) = crate::dispositivo_perdido::con_recursos("chats archivados", |r| {
                hoja(r, &raiz, &rotulos)
            }) {
                tracing::warn!(?e, "no se pudo abrir «Chats archivados»");
            }
            *ABIERTA.lock().unwrap_or_else(|e| e.into_inner()) = None;
        });
    if let Err(e) = hecho {
        *ABIERTA.lock().unwrap_or_else(|e| e.into_inner()) = None;
        tracing::warn!(?e, "no se pudo lanzar el hilo de «Chats archivados»");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Accion {
    Cerrar,
    Barra,
    /// Volver de un chat abierto a la lista.
    Volver,
    /// Marcar o desmarcar el de ese lugar.
    Casilla(usize),
    /// Abrir en solo lectura el de ese lugar.
    Abrir(usize),
    Desarchivar,
}

struct Estado {
    lista: Vec<Archivado>,
    elegidos: BTreeSet<String>,
    /// El abierto en solo lectura y sus mensajes.
    abierto: Option<(usize, Vec<Linea>)>,
    scroll: f32,
    aviso: Option<(String, Instant)>,
    /// Desarchivando: se pinta el aviso antes de ponerse a ello.
    ocupado: bool,
}

impl Estado {
    fn releer(&mut self, raiz: &Path) {
        self.lista = almacen_arc::lista(raiz);
        let ids: BTreeSet<String> = self.lista.iter().map(Archivado::id).collect();
        self.elegidos.retain(|i| ids.contains(i));
        self.abierto = None;
        self.scroll = 0.0;
    }
}

struct Sitios {
    barra: RectF,
    cerrar: RectF,
    volver: RectF,
    lista: RectF,
    boton: RectF,
}

fn sitios(w: f32, h: f32, e: f32) -> Sitios {
    let m = MARGEN * e;
    let barra = RectF {
        x: 0.0,
        y: 0.0,
        ancho: w,
        alto: 48.0 * e,
    };
    let pie = 36.0 * e;
    let boton = RectF {
        x: m,
        y: h - m - pie,
        ancho: w - 2.0 * m,
        alto: pie,
    };
    let arriba = barra.alto + 70.0 * e;
    Sitios {
        barra,
        cerrar: RectF {
            x: w - 40.0 * e,
            y: 10.0 * e,
            ancho: 28.0 * e,
            alto: 28.0 * e,
        },
        volver: RectF {
            x: 10.0 * e,
            y: 10.0 * e,
            ancho: 28.0 * e,
            alto: 28.0 * e,
        },
        lista: RectF {
            x: 0.0,
            y: arriba,
            ancho: w,
            alto: (boton.y - 10.0 * e - arriba).max(0.0),
        },
        boton,
    }
}

fn hoja(recursos: &Recursos, raiz: &Path, r: &Rotulos) -> Result<()> {
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let monitor = monitores
        .monitor_en(pindesk_shell::posicion_del_cursor())
        .or_else(|| monitores.principal())
        .context("sin monitor")?
        .to_owned();
    let e = monitor.escala_por_cien as f32 / 100.0;
    let mut marco =
        crate::ventanita::centrado(monitor.area_trabajo, ANCHO, ALTO, monitor.escala_por_cien);
    let mut ventana = VentanaOverlay::nueva(marco).context("no se pudo abrir la hoja")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(
        &motor,
        &recursos.d3d(),
        ventana.handle(),
        marco.ancho,
        marco.alto,
    )
    .context("sin superficie para la hoja")?;
    ventana.mostrar();
    ventana.traer_encima();
    ventana.enfocar();
    *ABIERTA.lock().unwrap_or_else(|e| e.into_inner()) = Some(ventana.handle().0 as isize);
    let tema: &Tema = super::tema_actual();
    let raiz: PathBuf = raiz.to_path_buf();
    // Lo que se corto a medias se termina antes de ensenar nada.
    if let Err(err) = Archivador::nuevo(&raiz).repasar() {
        tracing::warn!(?err, "no se pudo terminar lo archivado a medias");
    }
    let mut estado = Estado {
        lista: Vec::new(),
        elegidos: BTreeSet::new(),
        abierto: None,
        scroll: 0.0,
        aviso: None,
        ocupado: false,
    };
    estado.releer(&raiz);
    let mut botones: Botones<Accion> = Botones::default();
    let mut pulsado: Option<(Punto, Rect, Option<Accion>)> = None;
    let mut vivo = true;
    let mut desarchivar_ya: Option<Vec<String>> = None;
    while vivo {
        pindesk_shell::overlay::bombear_pendientes();
        ventana.seguir_sitio(&mut marco);
        let mut accion = None;
        let s = sitios(marco.ancho as f32, marco.alto as f32, e);
        for (hwnd, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if hwnd != ventana.handle() {
                continue;
            }
            let local = |p: Punto, m: Rect| ((p.x - m.x) as f32, (p.y - m.y) as f32);
            match ev {
                EventoOverlay::Cerrar => vivo = false,
                EventoOverlay::Tecla {
                    vk: VK_ESCAPE | VK_BACK,
                    ..
                } => {
                    if estado.abierto.is_some() {
                        accion = Some(Accion::Volver);
                    } else if matches!(ev, EventoOverlay::Tecla { vk: VK_ESCAPE, .. }) {
                        vivo = false;
                    }
                }
                EventoOverlay::RatonMovido(p) => {
                    botones.raton = local(p, marco);
                    if let Some((desde, origen, Some(Accion::Barra))) = pulsado.as_ref() {
                        marco = Rect {
                            x: origen.x + p.x - desde.x,
                            y: origen.y + p.y - desde.y,
                            ..*origen
                        };
                        ventana.mover(marco);
                        botones.raton = local(p, marco);
                    }
                }
                EventoOverlay::BotonPulsado(p) => {
                    botones.raton = local(p, marco);
                    let que = botones.bajo_el_raton();
                    if que == Some(Accion::Barra) {
                        ventana.capturar_raton();
                    }
                    pulsado = Some((p, marco, que));
                }
                EventoOverlay::BotonSoltado(p) => {
                    botones.raton = local(p, marco);
                    ventana.soltar_raton();
                    if let Some((_, _, Some(a))) = pulsado.take()
                        && botones.bajo_el_raton() == Some(a)
                        && a != Accion::Barra
                    {
                        accion = Some(a);
                    }
                }
                EventoOverlay::Rueda(giro) => {
                    let paso = 3.0 * LINEA * e * giro.signum() as f32;
                    estado.scroll = (estado.scroll - paso).max(0.0);
                }
                _ => {}
            }
        }
        if estado.ocupado {
            // Ya se pinto «Desarchivando…»: ahora se hace.
            if let Some(ids) = desarchivar_ya.take() {
                let n = ids.len();
                match Archivador::nuevo(&raiz).desarchivar(&ids) {
                    Ok(_) => {
                        estado.aviso =
                            Some((rellenar(&r.hecho, &[("n", &n.to_string())]), Instant::now()));
                        super::refrescar();
                    }
                    Err(err) => {
                        tracing::warn!(?err, "no se pudo desarchivar");
                        estado.aviso = Some((
                            rellenar(&r.no_se_pudo, &[("error", &err.to_string())]),
                            Instant::now(),
                        ));
                    }
                }
                estado.elegidos.clear();
                estado.releer(&raiz);
            }
            estado.ocupado = false;
        }
        match accion {
            Some(Accion::Cerrar) => vivo = false,
            Some(Accion::Volver) => {
                estado.abierto = None;
                estado.scroll = 0.0;
            }
            Some(Accion::Casilla(i)) => {
                if let Some(a) = estado.lista.get(i).filter(|a| a.ficha.is_some()) {
                    let id = a.id();
                    if !estado.elegidos.remove(&id) {
                        estado.elegidos.insert(id);
                    }
                }
            }
            Some(Accion::Abrir(i)) => {
                if let Some(a) = estado.lista.get(i) {
                    estado.abierto = Some((i, almacen_arc::mensajes(&raiz, &a.chat.id)));
                    estado.scroll = 0.0;
                }
            }
            Some(Accion::Desarchivar) => {
                let ids: Vec<String> = match &estado.abierto {
                    Some((i, _)) => estado
                        .lista
                        .get(*i)
                        .map(Archivado::id)
                        .into_iter()
                        .collect(),
                    None => estado.elegidos.iter().cloned().collect(),
                };
                if !ids.is_empty() {
                    estado.ocupado = true;
                    desarchivar_ya = Some(ids);
                    estado.aviso = Some((r.desarchivando.clone(), Instant::now()));
                }
            }
            _ => {}
        }
        if !vivo {
            break;
        }
        if !estado.ocupado
            && estado
                .aviso
                .as_ref()
                .is_some_and(|(_, d)| d.elapsed() >= AVISO_DURA)
        {
            estado.aviso = None;
        }
        if let Ok(d) = superficie.empezar(&motor) {
            let _ = motor.dibujar(&d, |p: &Pintor| {
                pintar(p, &s, e, tema, &mut estado, r, &mut botones)
            });
            let _ = superficie.presentar();
        }
        let latido = if estado.ocupado {
            0
        } else if estado.aviso.is_some() {
            200
        } else {
            500
        };
        if latido > 0 {
            pindesk_shell::overlay::esperar_eventos(Some(latido));
        }
    }
    ventana.ocultar();
    Ok(())
}

// --- Pintar -------------------------------------------------------------------

/// La fecha corta de `ms` (UTC) en hora de aqui.
fn fecha(ms: i64) -> String {
    let local = pindesk_shell::entorno::a_local(ms);
    let hoy = pindesk_shell::entorno::a_local(pindesk_shell::entorno::ahora_utc_ms());
    pindesk_ui::chat::etiqueta_fecha(local, hoy)
}

/// El detalle de un chat archivado: mensajes, tamano y cuando.
fn detalle(r: &Rotulos, c: &pindesk_sincro::archivados::ChatArchivado) -> String {
    let n = c.mensajes.to_string();
    let f = fecha(c.archivado);
    let tam = pindesk_sincro::vuelta::tamano_legible(c.bytes());
    if tam.is_empty() {
        rellenar(&r.detalle_sin, &[("n", &n), ("fecha", &f)])
    } else {
        rellenar(&r.detalle, &[("n", &n), ("tamano", &tam), ("fecha", &f)])
    }
}

fn boton(
    p: &Pintor,
    b: &mut Botones<Accion>,
    caja: RectF,
    que: Accion,
    rotulo: &str,
    tema: &Tema,
    activo: bool,
    e: f32,
) {
    let encima = dentro(caja, b.raton);
    let (fondo, texto) = match (activo, encima) {
        (true, true) => (con_alfa(tema.enviar, 0.85), Color::BLANCO),
        (true, false) => (tema.enviar, Color::BLANCO),
        (false, _) => (tema.campo, tema.campo_apagado),
    };
    p.rellenar_redondeado(caja, caja.alto / 2.0, fondo);
    let tam = 13.0 * e;
    let (w, h) = p.medir_texto(rotulo, tam);
    let w = w.min(caja.ancho - 16.0 * e);
    p.texto_linea(
        rotulo,
        caja.x + (caja.ancho - w) / 2.0,
        caja.y + (caja.alto - h) / 2.0,
        tam,
        caja.ancho - 16.0 * e,
        texto,
    );
    if activo {
        b.zona(caja, que);
    }
}

fn con_alfa(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

fn pintar(
    p: &Pintor,
    s: &Sitios,
    e: f32,
    tema: &Tema,
    est: &mut Estado,
    r: &Rotulos,
    b: &mut Botones<Accion>,
) {
    let w = s.barra.ancho;
    let h = s.boton.y + s.boton.alto + MARGEN * e;
    p.limpiar_transparente();
    let todo = RectF {
        x: 0.0,
        y: 0.0,
        ancho: w,
        alto: h,
    };
    p.rellenar_redondeado(todo, 18.0 * e, tema.isla_borde);
    p.rellenar_redondeado(encoger(todo, 1.0), 17.0 * e, tema.isla);
    b.vaciar();
    b.zona(s.barra, Accion::Barra);
    let m = MARGEN * e;

    // Arriba: el titulo (o el nombre del abierto, con su flecha) y el aspa.
    let abierto = est
        .abierto
        .as_ref()
        .and_then(|(i, l)| est.lista.get(*i).map(|a| (a, l)));
    let (titulo, x_titulo) = match abierto {
        Some((a, _)) => {
            if dentro(s.volver, b.raton) {
                p.rellenar_redondeado(s.volver, s.volver.alto / 2.0, tema.boton_sobre);
            }
            p.icono(
                &mi::ARROW_BACK,
                encoger(s.volver, 5.0 * e),
                tema.pildora_texto,
            );
            b.zona(s.volver, Accion::Volver);
            (a.chat.nombre.clone(), s.volver.x + s.volver.ancho + 8.0 * e)
        }
        None => (r.titulo.clone(), m + 4.0 * e),
    };
    let tam = 15.0 * e;
    let (_, th) = p.medir_texto(&titulo, tam);
    p.texto_linea(
        &titulo,
        x_titulo,
        s.cerrar.y + (s.cerrar.alto - th) / 2.0,
        tam,
        (s.cerrar.x - x_titulo - 8.0 * e).max(0.0),
        tema.pildora_texto,
    );
    if dentro(s.cerrar, b.raton) {
        p.rellenar_redondeado(s.cerrar, s.cerrar.alto / 2.0, tema.boton_sobre);
    }
    p.icono(&mi::CLOSE, encoger(s.cerrar, 5.0 * e), tema.campo_apagado);
    b.zona(s.cerrar, Accion::Cerrar);

    // Debajo: lo que es esto (o «solo lectura»), en dos o tres renglones.
    let explica = match abierto {
        Some(_) => r.solo_lectura.clone(),
        None if est.lista.is_empty() => String::new(),
        None => {
            let total: i64 = est.lista.iter().map(|a| a.chat.bytes()).sum();
            format!(
                "{}\n{}",
                rellenar(
                    &r.total,
                    &[
                        ("n", &est.lista.len().to_string()),
                        ("tamano", &pindesk_sincro::vuelta::tamano_legible(total)),
                    ],
                ),
                r.explicacion
            )
        }
    };
    if !explica.is_empty() {
        p.parrafo(
            &explica,
            m,
            s.barra.alto + 4.0 * e,
            11.5 * e,
            w - 2.0 * m,
            &[],
            tema.apagado,
        );
    }

    p.empujar_recorte(s.lista);
    match abierto {
        // En solo lectura: cada mensaje con su hora, su texto y su adjunto.
        Some((_, lineas)) => {
            let alto_total = lineas.len() as f32 * LINEA * e;
            est.scroll = est.scroll.min((alto_total - s.lista.alto).max(0.0));
            for (i, l) in lineas.iter().enumerate() {
                let y = s.lista.y + i as f32 * LINEA * e - est.scroll;
                if y + LINEA * e < s.lista.y || y > s.lista.y + s.lista.alto {
                    continue;
                }
                let texto = if l.texto.trim().is_empty() {
                    l.adjunto
                        .as_ref()
                        .map(|a| rellenar(&r.adjunto, &[("nombre", a)]))
                        .unwrap_or_default()
                } else {
                    l.texto.replace('\n', " ")
                };
                p.texto_linea(&texto, m, y + 4.0 * e, 13.0 * e, w - 2.0 * m, tema.texto);
                let mut pie = fecha(l.cuando);
                if !l.texto.trim().is_empty()
                    && let Some(a) = &l.adjunto
                {
                    pie = format!("{pie} · {}", rellenar(&r.adjunto, &[("nombre", a)]));
                }
                p.texto_linea(&pie, m, y + 23.0 * e, 11.0 * e, w - 2.0 * m, tema.apagado);
            }
        }
        None if est.lista.is_empty() => {
            p.parrafo(
                &r.vacio,
                m,
                s.lista.y + 20.0 * e,
                13.0 * e,
                w - 2.0 * m,
                &[],
                tema.apagado,
            );
        }
        // La lista: casilla, nombre y detalle.
        None => {
            let alto_total = est.lista.len() as f32 * FILA * e;
            est.scroll = est.scroll.min((alto_total - s.lista.alto).max(0.0));
            for (i, a) in est.lista.iter().enumerate() {
                let y = s.lista.y + i as f32 * FILA * e - est.scroll;
                if y + FILA * e < s.lista.y || y > s.lista.y + s.lista.alto {
                    continue;
                }
                let fila = RectF {
                    x: 0.0,
                    y,
                    ancho: w,
                    alto: FILA * e,
                };
                let elegido = est.elegidos.contains(&a.id());
                if elegido {
                    p.rellenar(fila, tema.fila_elegida);
                } else if dentro(fila, b.raton) && dentro(s.lista, b.raton) {
                    p.rellenar(fila, tema.fila_sobre);
                }
                let (c1, c2) = if elegido {
                    (tema.texto_elegido, tema.texto_elegido)
                } else {
                    (tema.texto, tema.apagado)
                };
                let lado = 22.0 * e;
                let casilla = RectF {
                    x: m,
                    y: y + (FILA * e - lado) / 2.0,
                    ancho: lado,
                    alto: lado,
                };
                if a.ficha.is_some() {
                    let icono = if elegido {
                        &mi::CHECK_BOX
                    } else {
                        &mi::CHECK_BOX_OUTLINE_BLANK
                    };
                    p.icono(icono, casilla, c2);
                }
                let tx = casilla.x + lado + 12.0 * e;
                p.texto_linea(&a.chat.nombre, tx, y + 9.0 * e, 14.0 * e, w - tx - m, c1);
                p.texto_linea(
                    &detalle(r, &a.chat),
                    tx,
                    y + 31.0 * e,
                    11.5 * e,
                    w - tx - m,
                    c2,
                );
                if dentro(s.lista, b.raton) {
                    b.zona(
                        RectF {
                            x: 0.0,
                            ancho: tx,
                            ..fila
                        },
                        Accion::Casilla(i),
                    );
                    b.zona(
                        RectF {
                            x: tx,
                            ancho: w - tx,
                            ..fila
                        },
                        Accion::Abrir(i),
                    );
                }
            }
        }
    }
    p.soltar_recorte();

    // Abajo: «Desarchivar (N)» o, con uno abierto, «Desarchivar».
    if let Some((texto, _)) = &est.aviso {
        let tam = 12.0 * e;
        p.texto_linea(
            texto,
            m,
            s.boton.y - 22.0 * e,
            tam,
            w - 2.0 * m,
            tema.pildora_texto,
        );
    }
    let (rotulo, activo) = match abierto {
        Some((a, _)) => (r.desarchivar.clone(), a.ficha.is_some()),
        None => (
            rellenar(&r.desarchivar_n, &[("n", &est.elegidos.len().to_string())]),
            !est.elegidos.is_empty(),
        ),
    };
    if !est.lista.is_empty() {
        boton(
            p,
            b,
            s.boton,
            Accion::Desarchivar,
            &rotulo,
            tema,
            activo && !est.ocupado,
            e,
        );
    }
}
