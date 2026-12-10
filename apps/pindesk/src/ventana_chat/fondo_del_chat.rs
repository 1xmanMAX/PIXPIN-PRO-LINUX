//! **El fondo de cada chat**, como en Telegram (22-nov-2026): un degradado
//! suave de hasta cuatro colores con un dibujo repetido encima (lapices,
//! reglas, libros, edificios, compases…) y su intensidad, elegido chat a
//! chat o para todos.
//!
//! Dos partes:
//!
//! - **Pintarlo en el chat** ([`preparar`], [`pintar`], [`pintar_velos`]):
//!   el fondo entero se compone UNA vez en pixeles
//!   (`pindesk_ui::fondo_del_chat::componer`) y se sube como un mapa; cada
//!   fotograma solo lo copia, debajo de todo lo del historial. Se rehace si
//!   cambia el fondo, el tema, la escala o el tamano (redondeado a 128 px,
//!   asi que agrandar la ventana un poco no lo rehace). Desplazar las
//!   burbujas no toca nada de esto.
//! - **La hoja de elegirlo** ([`abrir`]): como la de la foto del chat, su
//!   propia ventanita en su hilo. De arriba abajo: la vista previa (el fondo
//!   con dos burbujas de muestra), las muestras, los dibujos, la intensidad,
//!   los colores propios (hasta cuatro, con su cuadro de color y su tira de
//!   tonos), «Usar en todos los chats», y Restablecer, Cancelar y Guardar.
//!   Mientras esta abierta, **el chat de detras ya se ve con lo elegido**.
//!
//! Lo que se guarda y como viaja: `pindesk_proyecto::fondo`.

#![forbid(unsafe_code)]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use pindesk_geom::{Punto, Rect};
use pindesk_motor2d::elemento::ColorRgba;
use pindesk_proyecto::almacen::Ficha;
use pindesk_proyecto::fondo::{self as guardado, FondoGuardado};
use pindesk_render::{Color, Interpolacion, MotorRender, Pintor, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_store::Catalogo;
use pindesk_ui::chat::Disposicion;
use pindesk_ui::fondo_del_chat::{self as ui, Fondo, MUESTRAS, Muestra, Patron};
use pindesk_ui::selector_color::{Hsv, tono_puro};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

use super::{Abierto, Pinta, Tema, encoger, hex, mi};
use crate::overlay::Recursos;
use crate::ventanita::{Botones, dentro};

// --- En el chat ---------------------------------------------------------------

/// Lo que la hoja abierta esta probando, para que el chat de detras ya se
/// vea asi: `(chat, fondo)`, y `None` dentro es «sin fondo».
static PROBANDO: Mutex<Option<(String, Option<Fondo>)>> = Mutex::new(None);
/// Cambio algo que el chat tiene que repintar (lo que se prueba, o el fondo
/// de todos).
static CAMBIO: AtomicBool = AtomicBool::new(false);
/// Cuantas veces se cambio el fondo de todos: el chat lo relee al cambiar.
static GENERACION: AtomicU64 = AtomicU64::new(0);

/// Lo ya compuesto y subido.
struct Hecho {
    clave: (u64, u32, u32, bool, u32),
    bitmap: ID2D1Bitmap1,
}

thread_local! {
    static HECHO: RefCell<Option<Hecho>> = const { RefCell::new(None) };
    /// El fondo de todos, leido, y de que generacion.
    static GENERAL: RefCell<(u64, Option<FondoGuardado>)> = const { RefCell::new((u64::MAX, None)) };
    /// Si este fotograma lleva fondo (lo decide `preparar`).
    static ACTIVO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Si el chat tiene que repintarse por el fondo: lo mira el bucle.
pub(super) fn tomar_cambio() -> bool {
    CAMBIO.swap(false, Ordering::SeqCst)
}

fn avisar_al_chat() {
    CAMBIO.store(true, Ordering::SeqCst);
    let ya = super::ABIERTA.load(Ordering::SeqCst);
    if ya > 0 {
        pindesk_shell::overlay::despertar(ya);
    }
}

/// Un fondo guardado, para pintar. Uno que no es propio, ninguno.
pub(super) fn para_pintar(g: &FondoGuardado) -> Option<Fondo> {
    g.es_propio().then(|| {
        Fondo::nuevo(
            &g.los_colores(),
            Patron::de_id(g.el_dibujo()),
            g.la_intensidad() as f32 / 100.0,
        )
    })
}

fn general_leido(raiz: &Path) -> Option<FondoGuardado> {
    let gen_ahora = GENERACION.load(Ordering::SeqCst);
    GENERAL.with_borrow_mut(|(gen_leida, g)| {
        if *gen_leida != gen_ahora {
            *g = guardado::general(raiz);
            *gen_leida = gen_ahora;
        }
        g.clone()
    })
}

/// El fondo del chat abierto: lo que prueba la hoja, el suyo o el de todos.
fn el_de(raiz: &Path, f: &Ficha) -> Option<Fondo> {
    if let Some((id, probado)) = PROBANDO.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        && *id == f.id
    {
        return probado.clone();
    }
    let general = general_leido(raiz);
    guardado::el_que_se_pinta(f, general.as_ref())
        .as_ref()
        .and_then(para_pintar)
}

/// **Antes del fotograma**: decide si el chat abierto lleva fondo y, si lo
/// que hay subido no vale (otro fondo, tema, escala o tamano), lo compone y
/// lo sube. Las fichas son las de la lista (la del abierto puede quedarse
/// vieja tras guardar en la hoja).
pub(super) fn preparar(
    motor: &MotorRender,
    raiz: &Path,
    fichas: &[Ficha],
    a: Option<&Abierto>,
    d: &Disposicion,
    escala: u32,
    claro: bool,
) {
    let fondo = a.and_then(|a| {
        let f = fichas
            .iter()
            .find(|f| f.id == a.ficha.id)
            .unwrap_or(&a.ficha);
        el_de(raiz, f)
    });
    let Some(fondo) = fondo.filter(|_| d.chat.ancho > 0 && d.chat.alto > 0) else {
        ACTIVO.set(false);
        return;
    };
    let (w, h) = (
        ui::lado_guardado(d.chat.ancho),
        ui::lado_guardado(d.chat.alto),
    );
    let clave = (fondo.huella(), w, h, !claro, escala);
    let vale = HECHO.with_borrow(|h| h.as_ref().is_some_and(|h| h.clave == clave));
    if !vale {
        let px = ui::componer(&fondo, w, h, escala as f32 / 100.0, !claro);
        match motor.bitmap_desde_pixeles(w, h, &px) {
            Ok(bitmap) => HECHO.set(Some(Hecho { clave, bitmap })),
            Err(e) => {
                tracing::warn!(?e, "no se pudo subir el fondo del chat");
                HECHO.set(None);
            }
        }
    }
    ACTIVO.set(HECHO.with_borrow(Option::is_some));
}

/// Copia el trozo `zona` del fondo (en pixeles de la ventana) con su
/// opacidad. `false` si este fotograma no lleva fondo.
fn copiar(p: &Pintor, d: &Disposicion, zona: RectF, opacidad: f32) -> bool {
    if !ACTIVO.get() {
        return false;
    }
    HECHO.with_borrow(|h| {
        let Some(h) = h else {
            return false;
        };
        if zona.ancho > 0.0 && zona.alto > 0.0 {
            let fuente = RectF {
                x: zona.x - d.chat.x as f32,
                y: zona.y - d.chat.y as f32,
                ..zona
            };
            p.bitmap_translucido(
                &h.bitmap,
                zona,
                Some(fuente),
                Interpolacion::Vecino,
                opacidad,
            );
        }
        true
    })
}

/// **El fondo, debajo de todo lo del historial**: tapa el papel de siempre
/// en toda la columna del chat (tambien detras de la cabecera flotante y de
/// la caja de escribir).
pub(super) fn pintar(p: &Pintor, d: &Disposicion) -> bool {
    copiar(p, d, super::rf(d.chat), 1.0)
}

/// Cuantas franjas hacen el velo: a 2 px cada una no se ven los escalones.
const FRANJAS: usize = 12;

/// **Los velos con fondo**: lo mismo que `super::pintar_velos` (lo que pasa
/// por detras de la cabecera y de la caja se apaga), pero contra el fondo
/// y no contra un color: el mismo fondo, en franjas de mas a menos opacas.
/// `false` si no hay fondo y los pinta el papel de siempre.
pub(super) fn pintar_velos(p: &Pintor, d: &Disposicion, c: &Pinta, a: &Abierto) -> bool {
    if !ACTIVO.get() {
        return false;
    }
    let e = c.escala as f32 / 100.0;
    let (x, ancho) = (d.chat.x as f32, d.chat.ancho as f32);
    // Un degradado de `desde` (opacidad 1) a `hasta` (0), en franjas.
    let velo = |y0: f32, alto: f32, hacia_abajo: bool| {
        let franja = alto / FRANJAS as f32;
        for i in 0..FRANJAS {
            let t = (i as f32 + 0.5) / FRANJAS as f32;
            let opacidad = if hacia_abajo { 1.0 - t } else { t };
            copiar(
                p,
                d,
                RectF {
                    x,
                    y: y0 + i as f32 * franja,
                    ancho,
                    alto: franja,
                },
                opacidad,
            );
        }
    };
    let cab = d.cabecera_chat;
    if cab.ancho > 0 && cab.alto > 0 {
        velo(
            cab.y as f32,
            (super::VELO_ARRIBA * e).min(cab.alto as f32),
            true,
        );
    }
    if a.ficha.es_asistente() {
        return true;
    }
    let caja = d.redaccion(a.alto_caja.get(), c.escala);
    if caja.alto == 0 {
        return true;
    }
    // Sin franja opaca, como `super::pintar_velos`: la isla flota y lo que
    // pasa por detras se sigue viendo; solo un velo suave del fondo, de nada
    // en el borde del area a `VELO_ABAJO_ALFA` en el de la ventana.
    let (y0, y1) = (caja.y as f32, d.chat.abajo() as f32);
    if y1 > y0 {
        let franja = (y1 - y0) / FRANJAS as f32;
        for i in 0..FRANJAS {
            let t = (i as f32 + 0.5) / FRANJAS as f32;
            copiar(
                p,
                d,
                RectF {
                    x,
                    y: y0 + i as f32 * franja,
                    ancho,
                    alto: franja,
                },
                t * super::VELO_ABAJO_ALFA,
            );
        }
    }
    true
}

// --- La hoja ------------------------------------------------------------------

const VK_ESCAPE: u32 = 0x1B;
const VK_RETURN: u32 = 0x0D;
/// El tamano logico de la hoja.
const ANCHO: u32 = 380;
const ALTO: u32 = 628;
const MARGEN: f32 = 14.0;
const AVISO_DURA: Duration = Duration::from_millis(2500);

/// Que chat cambia de fondo y como esta ahora.
#[derive(Debug, Clone)]
pub(super) struct Pedido {
    pub raiz: PathBuf,
    pub id: String,
    pub nombre: String,
    /// El suyo, si tiene uno propio.
    pub propio: Option<FondoGuardado>,
    /// El de todos, si hay.
    pub general: Option<FondoGuardado>,
    /// El papel de siempre, en el tema de ahora: lo que se ve sin fondo.
    pub papel: (Color, Color),
    pub claro: bool,
}

/// Los rotulos, ya traducidos (el `Catalogo` no cruza hilos).
#[derive(Debug, Clone)]
pub(super) struct Rotulos {
    titulo: String,
    colores: String,
    dibujo: String,
    intensidad: String,
    propios: String,
    todos: String,
    restablecer: String,
    guardar: String,
    cancelar: String,
    error: String,
    muestra_otro: String,
    muestra_mio: String,
    dibujos: Vec<String>,
}

impl Rotulos {
    pub(super) fn de(t: &Catalogo) -> Rotulos {
        Rotulos {
            titulo: t.t("fondo-chat-titulo"),
            colores: t.t("fondo-chat-colores"),
            dibujo: t.t("fondo-chat-dibujo"),
            intensidad: t.t("fondo-chat-intensidad"),
            propios: t.t("fondo-chat-propios"),
            todos: t.t("fondo-chat-todos"),
            restablecer: t.t("fondo-chat-restablecer"),
            guardar: t.t("fondo-chat-guardar"),
            cancelar: t.t("fondo-chat-cancelar"),
            error: t.t("fondo-chat-error"),
            muestra_otro: t.t("fondo-chat-muestra-otro"),
            muestra_mio: t.t("fondo-chat-muestra-mio"),
            dibujos: Patron::TODOS.iter().map(|p| t.t(p.clave())).collect(),
        }
    }
}

/// La hoja abierta, si hay una: solo cabe una (`0` mientras nace).
static ABIERTA: Mutex<Option<isize>> = Mutex::new(None);

/// **Abre la hoja del fondo de `f`**, o trae delante la que ya esta.
/// `papel` es el de siempre en el tema de ahora, para la vista previa sin
/// fondo.
pub(super) fn abrir(raiz: &Path, f: &Ficha, textos: &Catalogo, papel: (Color, Color), claro: bool) {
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
    let pedido = Pedido {
        raiz: raiz.to_path_buf(),
        id: f.id.clone(),
        nombre: f.nombre.clone(),
        propio: guardado::de_ficha(f).filter(FondoGuardado::es_propio),
        general: guardado::general(raiz),
        papel,
        claro,
    };
    let rotulos = Rotulos::de(textos);
    let soltar = || *ABIERTA.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let hecho = std::thread::Builder::new()
        .name("fondo-del-chat".into())
        .spawn(move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            if let Err(e) = crate::dispositivo_perdido::con_recursos("fondo del chat", |r| {
                hoja(r, &pedido, &rotulos)
            }) {
                tracing::warn!(?e, "no se pudo abrir el fondo del chat");
            }
            // Lo que se probaba se deja de probar, se guardara o no.
            *PROBANDO.lock().unwrap_or_else(|e| e.into_inner()) = None;
            avisar_al_chat();
            *ABIERTA.lock().unwrap_or_else(|e| e.into_inner()) = None;
        });
    if let Err(e) = hecho {
        soltar();
        tracing::warn!(?e, "no se pudo lanzar el hilo del fondo del chat");
    }
}

// --- Lo elegido ---------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
struct Estado {
    colores: Vec<u32>,
    patron: Patron,
    /// 0-1.
    intensidad: f32,
    /// Con fondo propio (o para todos). `false` tras Restablecer: el papel
    /// de siempre.
    activo: bool,
    todos: bool,
    /// El color propio que se edita.
    hueco: usize,
    /// El tono que se estaba eligiendo: un gris no tiene, y sin esto la
    /// tira volveria al rojo al bajar la saturacion.
    tono: f32,
    tocado: bool,
}

impl Estado {
    fn de(p: &Pedido) -> Estado {
        let (g, activo, todos) = match (&p.propio, &p.general) {
            (Some(g), _) => (Some(g), true, false),
            (None, Some(g)) => (Some(g), true, true),
            (None, None) => (None, false, false),
        };
        let (colores, patron, intensidad) = match g {
            Some(g) => (
                g.los_colores(),
                Patron::de_id(g.el_dibujo()),
                g.la_intensidad() as f32 / 100.0,
            ),
            None => (
                MUESTRAS[0].colores.to_vec(),
                MUESTRAS[0].patron,
                ui::INTENSIDAD,
            ),
        };
        let mut e = Estado {
            colores,
            patron,
            intensidad,
            activo,
            todos,
            hueco: 0,
            tono: 0.0,
            tocado: false,
        };
        e.tono = Hsv::de(rgba(e.colores[0])).h;
        e
    }

    fn fondo(&self) -> Fondo {
        Fondo::nuevo(&self.colores, self.patron, self.intensidad)
    }

    /// Lo que se vera en el chat al guardar.
    fn lo_que_se_ve(&self, p: &Pedido) -> Option<Fondo> {
        if self.activo {
            Some(self.fondo())
        } else if !self.todos {
            p.general.as_ref().and_then(para_pintar)
        } else {
            None
        }
    }

    fn tocar(&mut self) {
        self.activo = true;
        self.tocado = true;
    }

    fn poner_muestra(&mut self, m: &Muestra) {
        self.colores = m.colores.to_vec();
        // El dibujo de la muestra solo si no se habia elegido otro.
        if !self.activo || self.patron == Patron::Ninguno {
            self.patron = m.patron;
        }
        self.hueco = 0;
        self.tono = Hsv::de(rgba(self.colores[0])).h;
        self.tocar();
    }

    fn poner_patron(&mut self, p: Patron) {
        self.patron = p;
        self.tocar();
    }

    fn poner_intensidad(&mut self, t: f32) {
        self.intensidad = t.clamp(0.0, 1.0);
        if self.patron == Patron::Ninguno {
            self.patron = MUESTRAS[0].patron;
        }
        self.tocar();
    }

    fn elegir_hueco(&mut self, i: usize) {
        if i < self.colores.len() {
            self.hueco = i;
            self.tono = Hsv::de(rgba(self.colores[i])).h;
        }
    }

    /// Otro color, copia del ultimo un poco movido de tono.
    fn anadir_color(&mut self) {
        if self.colores.len() >= ui::MAX_COLORES {
            return;
        }
        let ultimo = *self.colores.last().unwrap_or(&0x86bfb2);
        let mut hsv = Hsv::de(rgba(ultimo));
        hsv.h = (hsv.h + 40.0).rem_euclid(360.0);
        self.colores.push(de_rgba(hsv.color()));
        self.elegir_hueco(self.colores.len() - 1);
        self.tocar();
    }

    fn quitar_color(&mut self) {
        if self.colores.len() <= 1 {
            return;
        }
        self.colores.remove(self.hueco.min(self.colores.len() - 1));
        self.elegir_hueco(self.hueco.min(self.colores.len() - 1));
        self.tocar();
    }

    /// El color del hueco con saturacion y brillo (del cuadro) o tono (de
    /// la tira) nuevos.
    fn poner_hsv(&mut self, s: Option<f32>, v: Option<f32>, h: Option<f32>) {
        let Some(c) = self.colores.get(self.hueco).copied() else {
            return;
        };
        let mut hsv = Hsv::de(rgba(c));
        hsv.h = h.unwrap_or(self.tono);
        if let Some(s) = s {
            hsv.s = s.clamp(0.0, 1.0);
        }
        if let Some(v) = v {
            hsv.v = v.clamp(0.0, 1.0);
        }
        self.tono = hsv.h;
        self.colores[self.hueco] = de_rgba(hsv.color());
        self.tocar();
    }

    fn restablecer(&mut self) {
        self.activo = false;
        self.tocado = true;
    }
}

fn rgba(c: u32) -> ColorRgba {
    ColorRgba::opaco(
        ((c >> 16) & 0xff) as f32 / 255.0,
        ((c >> 8) & 0xff) as f32 / 255.0,
        (c & 0xff) as f32 / 255.0,
    )
}

fn de_rgba(c: ColorRgba) -> u32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (b(c.r) << 16) | (b(c.g) << 8) | b(c.b)
}

fn color(c: ColorRgba) -> Color {
    Color {
        r: c.r,
        g: c.g,
        b: c.b,
        a: 1.0,
    }
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// **Guarda lo elegido**. `false` si no habia nada que guardar.
fn guardar(p: &Pedido, e: &Estado) -> Result<bool> {
    if !e.tocado {
        return Ok(false);
    }
    let cuando = ahora_ms();
    let papel = Muestra::de_colores(&e.colores).map(|m| m.id);
    let elegido = FondoGuardado::propio(
        &e.colores,
        e.patron.id(),
        (e.intensidad * 100.0).round() as u8,
        papel,
        cuando,
    );
    match (e.activo, e.todos) {
        (true, true) => {
            guardado::poner_general(&p.raiz, Some(&elegido))?;
            guardado::poner(&p.raiz, &p.id, &FondoGuardado::general(cuando))?;
        }
        (true, false) => guardado::poner(&p.raiz, &p.id, &elegido)?,
        (false, todos) => {
            if todos {
                guardado::poner_general(&p.raiz, None)?;
            }
            guardado::poner(&p.raiz, &p.id, &FondoGuardado::general(cuando))?;
        }
    }
    GENERACION.fetch_add(1, Ordering::SeqCst);
    Ok(true)
}

// --- Donde va cada cosa -------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Accion {
    Cerrar,
    Guardar,
    Restablecer,
    Todos,
    Muestra(usize),
    Patron(usize),
    Intensidad,
    Hueco(usize),
    Anadir,
    Quitar,
    Cuadro,
    Tono,
    /// La barra de arriba: se arrastra la hoja.
    Barra,
}

impl Accion {
    /// Las que se arrastran (y responden al pulsar, no al soltar).
    fn se_arrastra(self) -> bool {
        matches!(
            self,
            Accion::Intensidad | Accion::Cuadro | Accion::Tono | Accion::Barra
        )
    }
}

/// Las muestras van en dos filas.
const MUESTRAS_POR_FILA: usize = 6;

/// Los sitios de la hoja, en pixeles de la ventana.
struct Sitios {
    cerrar: RectF,
    barra: RectF,
    vista: RectF,
    rotulo_colores_y: f32,
    muestras: RectF,
    rotulo_dibujo_y: f32,
    patrones: RectF,
    rotulo_intensidad_y: f32,
    intensidad: RectF,
    rotulo_propios_y: f32,
    huecos: RectF,
    cuadro: RectF,
    tono: RectF,
    todos: RectF,
    restablecer: RectF,
    cancelar: RectF,
    guardar: RectF,
}

fn sitios(w: f32, h: f32, e: f32) -> Sitios {
    let m = MARGEN * e;
    let dentro_w = w - 2.0 * m;
    let rotulo = 18.0 * e;
    let vista = RectF {
        x: m,
        y: 48.0 * e,
        ancho: dentro_w,
        alto: 150.0 * e,
    };
    let rotulo_colores_y = vista.y + vista.alto + 10.0 * e;
    let muestras = RectF {
        x: m,
        y: rotulo_colores_y + rotulo,
        ancho: dentro_w,
        alto: 2.0 * 30.0 * e,
    };
    let rotulo_dibujo_y = muestras.y + muestras.alto + 8.0 * e;
    let patrones = RectF {
        x: m,
        y: rotulo_dibujo_y + rotulo,
        ancho: dentro_w,
        alto: 46.0 * e,
    };
    let rotulo_intensidad_y = patrones.y + patrones.alto + 10.0 * e;
    let intensidad = RectF {
        x: m,
        y: rotulo_intensidad_y + rotulo,
        ancho: dentro_w,
        alto: 20.0 * e,
    };
    let rotulo_propios_y = intensidad.y + intensidad.alto + 10.0 * e;
    let huecos = RectF {
        x: m,
        y: rotulo_propios_y + rotulo,
        ancho: 6.0 * 32.0 * e,
        alto: 28.0 * e,
    };
    let cuadro = RectF {
        x: m,
        y: huecos.y + huecos.alto + 8.0 * e,
        ancho: dentro_w,
        alto: 64.0 * e,
    };
    let tono = RectF {
        x: m,
        y: cuadro.y + cuadro.alto + 8.0 * e,
        ancho: dentro_w,
        alto: 12.0 * e,
    };
    let todos = RectF {
        x: m,
        y: tono.y + tono.alto + 10.0 * e,
        ancho: dentro_w,
        alto: 24.0 * e,
    };
    let pie = 32.0 * e;
    let guardar = RectF {
        x: w - m - 96.0 * e,
        y: h - m - pie,
        ancho: 96.0 * e,
        alto: pie,
    };
    Sitios {
        cerrar: RectF {
            x: w - 40.0 * e,
            y: 10.0 * e,
            ancho: 28.0 * e,
            alto: 28.0 * e,
        },
        barra: RectF {
            x: 0.0,
            y: 0.0,
            ancho: w,
            alto: 44.0 * e,
        },
        vista,
        rotulo_colores_y,
        muestras,
        rotulo_dibujo_y,
        patrones,
        rotulo_intensidad_y,
        intensidad,
        rotulo_propios_y,
        huecos,
        cuadro,
        tono,
        todos,
        restablecer: RectF {
            x: m,
            ancho: 110.0 * e,
            ..guardar
        },
        cancelar: RectF {
            x: guardar.x - 8.0 * e - 96.0 * e,
            ..guardar
        },
        guardar,
    }
}

/// La muestra `i`: un circulo en su fila.
fn muestra(s: &Sitios, e: f32, i: usize) -> RectF {
    let paso = s.muestras.ancho / MUESTRAS_POR_FILA as f32;
    let lado = 26.0 * e;
    RectF {
        x: s.muestras.x + (i % MUESTRAS_POR_FILA) as f32 * paso + (paso - lado) / 2.0,
        y: s.muestras.y + (i / MUESTRAS_POR_FILA) as f32 * 30.0 * e + 2.0 * e,
        ancho: lado,
        alto: lado,
    }
}

/// El dibujo `i`: una tarjetita en la fila.
fn patron(s: &Sitios, e: f32, i: usize) -> RectF {
    let n = Patron::TODOS.len() as f32;
    let hueco = 6.0 * e;
    let ancho = (s.patrones.ancho - hueco * (n - 1.0)) / n;
    RectF {
        x: s.patrones.x + i as f32 * (ancho + hueco),
        y: s.patrones.y,
        ancho,
        alto: s.patrones.alto,
    }
}

/// El hueco de color `i` (y tras los colores, `+` y `−`).
fn hueco(s: &Sitios, e: f32, i: usize) -> RectF {
    let lado = s.huecos.alto;
    RectF {
        x: s.huecos.x + i as f32 * 32.0 * e,
        y: s.huecos.y,
        ancho: lado,
        alto: lado,
    }
}

// --- Los mapas de la hoja -------------------------------------------------------

/// Lo compuesto en la hoja y para que.
struct Mapas {
    vista: Option<(u64, ID2D1Bitmap1)>,
    /// Las muestras, una vez.
    muestras: Vec<Option<ID2D1Bitmap1>>,
    /// Los dibujos con los colores de ahora, y de que colores.
    patrones: Option<(u64, Vec<Option<ID2D1Bitmap1>>)>,
}

fn subir(
    motor: &MotorRender,
    f: &Fondo,
    w: f32,
    h: f32,
    e: f32,
    oscuro: bool,
) -> Option<ID2D1Bitmap1> {
    let (w, h) = (w.round().max(1.0) as u32, h.round().max(1.0) as u32);
    let px = ui::componer(f, w, h, e, oscuro);
    motor
        .bitmap_desde_pixeles(w, h, &px)
        .inspect_err(|err| tracing::warn!(?err, "no se pudo subir la muestra del fondo"))
        .ok()
}

impl Mapas {
    fn nuevos(motor: &MotorRender, s: &Sitios, e: f32, oscuro: bool) -> Mapas {
        let muestras = MUESTRAS
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let c = muestra(s, e, i);
                // Sin dibujo: a ese tamano solo se veria ruido.
                let f = Fondo::nuevo(&m.colores, Patron::Ninguno, 0.0);
                subir(motor, &f, c.ancho, c.alto, e, oscuro)
            })
            .collect();
        Mapas {
            vista: None,
            muestras,
            patrones: None,
        }
    }

    /// Rehace lo que haya cambiado con el estado.
    fn al_dia(&mut self, motor: &MotorRender, s: &Sitios, e: f32, est: &Estado, p: &Pedido) {
        let oscuro = !p.claro;
        let visto = est.lo_que_se_ve(p);
        let huella = visto.as_ref().map_or(0, Fondo::huella);
        if self.vista.as_ref().map(|(h, _)| *h) != Some(huella) {
            self.vista = visto.as_ref().and_then(|f| {
                Some((
                    huella,
                    subir(motor, f, s.vista.ancho, s.vista.alto, e, oscuro)?,
                ))
            });
        }
        let colores = Fondo::nuevo(&est.colores, Patron::Ninguno, est.intensidad).huella();
        if self.patrones.as_ref().map(|(h, _)| *h) != Some(colores) {
            let v = Patron::TODOS
                .iter()
                .enumerate()
                .map(|(i, pat)| {
                    let c = patron(s, e, i);
                    let f = Fondo::nuevo(&est.colores, *pat, est.intensidad.max(0.6));
                    subir(motor, &f, c.ancho, c.alto, e, oscuro)
                })
                .collect();
            self.patrones = Some((colores, v));
        }
    }
}

// --- La ventana -----------------------------------------------------------------

fn hoja(recursos: &Recursos, pedido: &Pedido, r: &Rotulos) -> Result<()> {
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

    let mut estado = Estado::de(pedido);
    let mut probado = estado.clone();
    let s0 = sitios(marco.ancho as f32, marco.alto as f32, e);
    let mut mapas = Mapas::nuevos(&motor, &s0, e, !pedido.claro);
    let mut botones: Botones<Accion> = Botones::default();
    let mut aviso: Option<(String, Instant)> = None;
    // Lo pulsado: donde, el marco de entonces y que habia debajo.
    let mut pulsado: Option<(Punto, Rect, Option<Accion>)> = None;
    let mut vivo = true;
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
                EventoOverlay::Cerrar | EventoOverlay::Tecla { vk: VK_ESCAPE, .. } => vivo = false,
                EventoOverlay::Tecla { vk: VK_RETURN, .. } => accion = Some(Accion::Guardar),
                EventoOverlay::RatonMovido(p) => {
                    botones.raton = local(p, marco);
                    if let Some((desde, origen, Some(que))) = pulsado.as_ref() {
                        if *que == Accion::Barra {
                            marco = Rect {
                                x: origen.x + p.x - desde.x,
                                y: origen.y + p.y - desde.y,
                                ..*origen
                            };
                            ventana.mover(marco);
                            botones.raton = local(p, marco);
                        } else if que.se_arrastra() {
                            arrastrar(&mut estado, &s, *que, botones.raton);
                        }
                    }
                }
                EventoOverlay::BotonPulsado(p) => {
                    botones.raton = local(p, marco);
                    let que = botones.bajo_el_raton();
                    if let Some(q) = que.filter(|q| q.se_arrastra()) {
                        ventana.capturar_raton();
                        arrastrar(&mut estado, &s, q, botones.raton);
                    }
                    pulsado = Some((p, marco, que));
                }
                EventoOverlay::BotonSoltado(p) => {
                    botones.raton = local(p, marco);
                    ventana.soltar_raton();
                    if let Some((_, _, Some(a))) = pulsado.take()
                        && !a.se_arrastra()
                        && botones.bajo_el_raton() == Some(a)
                    {
                        accion = Some(a);
                    }
                }
                EventoOverlay::Rueda(giro) if dentro(s.intensidad, botones.raton) => {
                    let paso = if giro > 0 { 0.05 } else { -0.05 };
                    estado.poner_intensidad(estado.intensidad + paso);
                }
                _ => {}
            }
        }
        match accion {
            Some(Accion::Cerrar) => vivo = false,
            Some(Accion::Guardar) => match guardar(pedido, &estado) {
                Ok(_) => {
                    super::refrescar();
                    vivo = false;
                }
                Err(err) => {
                    tracing::warn!(?err, "no se pudo guardar el fondo del chat");
                    aviso = Some((r.error.clone(), Instant::now()));
                }
            },
            Some(Accion::Restablecer) => estado.restablecer(),
            Some(Accion::Todos) => {
                estado.todos = !estado.todos;
                estado.tocado = true;
            }
            Some(Accion::Muestra(i)) => estado.poner_muestra(&MUESTRAS[i]),
            Some(Accion::Patron(i)) => estado.poner_patron(Patron::TODOS[i]),
            Some(Accion::Hueco(i)) => estado.elegir_hueco(i),
            Some(Accion::Anadir) => estado.anadir_color(),
            Some(Accion::Quitar) => estado.quitar_color(),
            _ => {}
        }
        if !vivo {
            break;
        }
        if aviso
            .as_ref()
            .is_some_and(|(_, d)| d.elapsed() >= AVISO_DURA)
        {
            aviso = None;
        }
        // El chat de detras, con lo que se prueba: al soltar lo que se
        // arrastra, no en cada movimiento (recomponer el chat entero cuesta
        // mas que la vista previa).
        let arrastrando = pulsado
            .as_ref()
            .is_some_and(|(_, _, q)| q.is_some_and(|q| q.se_arrastra() && q != Accion::Barra));
        if estado != probado && !arrastrando {
            if estado.tocado {
                *PROBANDO.lock().unwrap_or_else(|e| e.into_inner()) =
                    Some((pedido.id.clone(), estado.lo_que_se_ve(pedido)));
                avisar_al_chat();
            }
            probado = estado.clone();
        }

        mapas.al_dia(&motor, &s, e, &estado, pedido);
        if let Ok(d) = superficie.empezar(&motor) {
            let _ = motor.dibujar(&d, |p: &Pintor| {
                pintar_hoja(
                    p,
                    &s,
                    e,
                    tema,
                    &estado,
                    pedido,
                    r,
                    &mapas,
                    aviso.as_ref().map(|(t, _)| t.as_str()),
                    &mut botones,
                )
            });
            let _ = superficie.presentar();
        }
        let latido = if aviso.is_some() || pulsado.is_some() {
            30
        } else {
            500
        };
        pindesk_shell::overlay::esperar_eventos(Some(latido));
    }
    ventana.ocultar();
    Ok(())
}

/// Lo que hace arrastrar (o pulsar) la intensidad, el cuadro o la tira.
fn arrastrar(est: &mut Estado, s: &Sitios, que: Accion, raton: (f32, f32)) {
    let en = |r: RectF| {
        (
            ((raton.0 - r.x) / r.ancho.max(1.0)).clamp(0.0, 1.0),
            ((raton.1 - r.y) / r.alto.max(1.0)).clamp(0.0, 1.0),
        )
    };
    match que {
        Accion::Intensidad => est.poner_intensidad(en(s.intensidad).0),
        Accion::Cuadro => {
            let (u, v) = en(s.cuadro);
            est.poner_hsv(Some(u), Some(1.0 - v), None);
        }
        Accion::Tono => est.poner_hsv(None, None, Some(en(s.tono).0 * 359.9)),
        _ => {}
    }
}

// --- Pintar la hoja -------------------------------------------------------------

/// Un boton redondeado con su rotulo centrado (y que no se sale).
#[allow(clippy::too_many_arguments)]
fn boton(
    p: &Pintor,
    b: &mut Botones<Accion>,
    caja: RectF,
    que: Accion,
    rotulo: &str,
    tema: &Tema,
    fuerte: bool,
    e: f32,
) {
    let encima = dentro(caja, b.raton);
    let (fondo, texto) = match (fuerte, encima) {
        (true, _) => (tema.enviar, Color::BLANCO),
        (false, true) => (tema.boton_sobre, tema.texto),
        (false, false) => (tema.campo, tema.texto),
    };
    p.rellenar_redondeado(caja, caja.alto / 2.0, fondo);
    let tam = 12.5 * e;
    let hueco = 8.0 * e;
    let (w, h) = p.medir_texto(rotulo, tam);
    let w = w.min(caja.ancho - 2.0 * hueco);
    p.texto_linea(
        rotulo,
        caja.x + (caja.ancho - w) / 2.0,
        caja.y + (caja.alto - h) / 2.0,
        tam,
        caja.ancho - 2.0 * hueco,
        texto,
    );
    b.zona(caja, que);
}

/// Un rotulo pequeno de seccion.
fn rotulo(p: &Pintor, texto: &str, x: f32, y: f32, ancho: f32, tema: &Tema, e: f32) {
    p.texto_linea(texto, x, y, 12.0 * e, ancho, tema.campo_apagado);
}

/// Un mapa en su caja redondeada (o, sin el, la caja de un color).
fn mapa_redondeado(p: &Pintor, caja: RectF, radio: f32, bm: Option<&ID2D1Bitmap1>, si_no: Color) {
    if p.empujar_recorte_redondeado(caja, radio) {
        match bm {
            Some(bm) => p.bitmap_con(bm, caja, None, Interpolacion::Lineal),
            None => p.rellenar(caja, si_no),
        }
        p.soltar_recorte_redondeado();
    }
}

#[allow(clippy::too_many_arguments)]
fn pintar_hoja(
    p: &Pintor,
    s: &Sitios,
    e: f32,
    tema: &Tema,
    est: &Estado,
    pedido: &Pedido,
    r: &Rotulos,
    mapas: &Mapas,
    aviso: Option<&str>,
    b: &mut Botones<Accion>,
) {
    let (w, h) = (s.barra.ancho, s.guardar.y + s.guardar.alto + MARGEN * e);
    let m = MARGEN * e;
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

    // Arriba: el titulo con el nombre del chat, y el aspa.
    let tam = 15.0 * e;
    let titulo = format!("{} · {}", r.titulo, pedido.nombre);
    let (_, th) = p.medir_texto(&titulo, tam);
    p.texto_linea(
        &titulo,
        m + 4.0 * e,
        s.cerrar.y + (s.cerrar.alto - th) / 2.0,
        tam,
        (s.cerrar.x - m - 8.0 * e).max(0.0),
        tema.pildora_texto,
    );
    if dentro(s.cerrar, b.raton) {
        p.rellenar_redondeado(s.cerrar, s.cerrar.alto / 2.0, tema.boton_sobre);
    }
    p.icono(&mi::CLOSE, encoger(s.cerrar, 5.0 * e), tema.campo_apagado);
    b.zona(s.cerrar, Accion::Cerrar);

    // La vista previa: el fondo (o el papel de siempre) con dos burbujas.
    let v = s.vista;
    match mapas.vista.as_ref() {
        Some((_, bm)) => mapa_redondeado(p, v, 12.0 * e, Some(bm), tema.campo),
        None => {
            if p.empujar_recorte_redondeado(v, 12.0 * e) {
                p.rect_degradado(
                    v,
                    (v.x, v.y),
                    (v.x, v.y + v.alto),
                    pedido.papel.0,
                    pedido.papel.1,
                );
                p.soltar_recorte_redondeado();
            }
        }
    }
    let tam = 12.5 * e;
    let burbuja = |texto: &str, y: f32, mia: bool| {
        let (tw, th) = p.medir_texto(texto, tam);
        let tw = tw.min(v.ancho * 0.7);
        let caja = RectF {
            x: if mia {
                v.x + v.ancho - tw - 34.0 * e
            } else {
                v.x + 12.0 * e
            },
            y,
            ancho: tw + 22.0 * e,
            alto: th + 14.0 * e,
        };
        let (fondo, tinta) = if mia {
            (tema.burbuja_mia, tema.texto_mio)
        } else {
            (tema.burbuja_otra, tema.texto)
        };
        p.rellenar_redondeado(caja, 12.0 * e, fondo);
        p.texto_linea(
            texto,
            caja.x + 11.0 * e,
            caja.y + 7.0 * e,
            tam,
            tw + 1.0,
            tinta,
        );
    };
    burbuja(&r.muestra_otro, v.y + 22.0 * e, false);
    burbuja(&r.muestra_mio, v.y + v.alto - 52.0 * e, true);

    // El aro de lo elegido (o de lo que tiene el raton encima): se pinta
    // ANTES que la cosa, con un hueco del color de la hoja entre los dos.
    let marcado = |p: &Pintor, caja: RectF, radio: f32, si: bool, encima: bool| {
        if si || encima {
            let fuera = 3.5 * e;
            let hueco = 1.75 * e;
            let crecida = |d: f32| RectF {
                x: caja.x - d,
                y: caja.y - d,
                ancho: caja.ancho + 2.0 * d,
                alto: caja.alto + 2.0 * d,
            };
            p.rellenar_redondeado(
                crecida(fuera),
                radio + fuera,
                if si { tema.enviar } else { tema.campo_apagado },
            );
            p.rellenar_redondeado(crecida(hueco), radio + hueco, tema.isla);
        }
    };

    // Las muestras.
    rotulo(p, &r.colores, m, s.rotulo_colores_y, w - 2.0 * m, tema, e);
    let elegida = Muestra::de_colores(&est.colores).filter(|_| est.activo);
    for (i, mu) in MUESTRAS.iter().enumerate() {
        let c = muestra(s, e, i);
        let bm = mapas.muestras.get(i).and_then(Option::as_ref);
        marcado(
            p,
            c,
            c.alto / 2.0,
            elegida.is_some_and(|x| x.id == mu.id),
            dentro(c, b.raton),
        );
        mapa_redondeado(p, c, c.alto / 2.0, bm, hex(mu.colores[0]));
        b.zona(c, Accion::Muestra(i));
    }

    // Los dibujos, con los colores de ahora; su nombre junto al rotulo.
    let sobre = Patron::TODOS
        .iter()
        .enumerate()
        .find(|(i, _)| dentro(patron(s, e, *i), b.raton))
        .map(|(_, p)| *p);
    let nombre = r
        .dibujos
        .get(sobre.unwrap_or(est.patron) as usize)
        .cloned()
        .unwrap_or_default();
    rotulo(
        p,
        &format!("{} · {}", r.dibujo, nombre),
        m,
        s.rotulo_dibujo_y,
        w - 2.0 * m,
        tema,
        e,
    );
    for (i, pat) in Patron::TODOS.iter().enumerate() {
        let c = patron(s, e, i);
        let bm = mapas
            .patrones
            .as_ref()
            .and_then(|(_, v)| v.get(i))
            .and_then(Option::as_ref);
        marcado(
            p,
            c,
            8.0 * e,
            est.activo && est.patron == *pat,
            dentro(c, b.raton),
        );
        mapa_redondeado(p, c, 8.0 * e, bm, tema.campo);
        if *pat == Patron::Ninguno {
            // «Ninguno»: una raya cruzada.
            p.linea(
                (c.x + c.ancho * 0.3, c.y + c.alto * 0.7),
                (c.x + c.ancho * 0.7, c.y + c.alto * 0.3),
                (1.5 * e).max(1.0),
                tema.campo_apagado,
            );
        }
        b.zona(c, Accion::Patron(i));
    }

    // La intensidad.
    rotulo(
        p,
        &format!(
            "{} · {} %",
            r.intensidad,
            (est.intensidad * 100.0).round() as u32
        ),
        m,
        s.rotulo_intensidad_y,
        w - 2.0 * m,
        tema,
        e,
    );
    let pista = s.intensidad;
    let alto_pista = 4.0 * e;
    let cy = pista.y + pista.alto / 2.0;
    let barra = RectF {
        x: pista.x,
        y: cy - alto_pista / 2.0,
        ancho: pista.ancho,
        alto: alto_pista,
    };
    p.rellenar_redondeado(barra, alto_pista / 2.0, tema.campo);
    p.rellenar_redondeado(
        RectF {
            ancho: pista.ancho * est.intensidad,
            ..barra
        },
        alto_pista / 2.0,
        tema.enviar,
    );
    let kx = pista.x + pista.ancho * est.intensidad;
    p.circulo((kx, cy), 8.0 * e, tema.enviar);
    p.circulo((kx, cy), 5.0 * e, Color::BLANCO);
    b.zona(pista, Accion::Intensidad);

    // Los colores propios: los huecos, + y −, el cuadro y la tira.
    rotulo(p, &r.propios, m, s.rotulo_propios_y, w - 2.0 * m, tema, e);
    for (i, c) in est.colores.iter().enumerate() {
        let caja = hueco(s, e, i);
        marcado(
            p,
            caja,
            caja.alto / 2.0,
            i == est.hueco,
            dentro(caja, b.raton),
        );
        p.circulo(
            (caja.x + caja.ancho / 2.0, caja.y + caja.alto / 2.0),
            caja.ancho / 2.0,
            hex(*c),
        );
        b.zona(caja, Accion::Hueco(i));
    }
    let mut n = est.colores.len();
    for (que, icono, vale) in [
        (
            Accion::Anadir,
            &mi::ADD,
            est.colores.len() < ui::MAX_COLORES,
        ),
        (Accion::Quitar, &mi::DELETE, est.colores.len() > 1),
    ] {
        if !vale {
            continue;
        }
        let caja = hueco(s, e, n);
        n += 1;
        let fondo = if dentro(caja, b.raton) {
            tema.boton_sobre
        } else {
            tema.campo
        };
        p.rellenar_redondeado(caja, caja.alto / 2.0, fondo);
        p.icono(icono, encoger(caja, 6.0 * e), tema.texto);
        b.zona(caja, que);
    }
    let actual = Hsv::de(rgba(est.colores[est.hueco.min(est.colores.len() - 1)]));
    let cuadro = s.cuadro;
    if p.empujar_recorte_redondeado(cuadro, 8.0 * e) {
        p.rect_degradado(
            cuadro,
            (cuadro.x, cuadro.y),
            (cuadro.x + cuadro.ancho, cuadro.y),
            Color::BLANCO,
            color(tono_puro(est.tono)),
        );
        let negro = Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        p.rect_degradado(
            cuadro,
            (cuadro.x, cuadro.y),
            (cuadro.x, cuadro.y + cuadro.alto),
            Color { a: 0.0, ..negro },
            negro,
        );
        p.soltar_recorte_redondeado();
    }
    let punto = (
        cuadro.x + cuadro.ancho * actual.s,
        cuadro.y + cuadro.alto * (1.0 - actual.v),
    );
    p.anillo(punto, 6.0 * e, (2.0 * e).max(1.0), Color::BLANCO);
    b.zona(cuadro, Accion::Cuadro);
    let tira = s.tono;
    if p.empujar_recorte_redondeado(tira, tira.alto / 2.0) {
        let tramo = tira.ancho / 6.0;
        for i in 0..6 {
            let x = tira.x + i as f32 * tramo;
            p.rect_degradado(
                RectF {
                    x,
                    ancho: tramo + 1.0,
                    ..tira
                },
                (x, tira.y),
                (x + tramo, tira.y),
                color(tono_puro(i as f32 * 60.0)),
                color(tono_puro((i + 1) as f32 * 60.0)),
            );
        }
        p.soltar_recorte_redondeado();
    }
    p.anillo(
        (
            tira.x + tira.ancho * est.tono / 360.0,
            tira.y + tira.alto / 2.0,
        ),
        tira.alto / 2.0 + 2.0 * e,
        (2.0 * e).max(1.0),
        Color::BLANCO,
    );
    b.zona(tira, Accion::Tono);

    // Para todos los chats.
    let t = s.todos;
    let lado = 18.0 * e;
    p.icono(
        if est.todos {
            &mi::CHECK_BOX
        } else {
            &mi::CHECK_BOX_OUTLINE_BLANK
        },
        RectF {
            x: t.x,
            y: t.y + (t.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        if est.todos {
            tema.enviar
        } else {
            tema.campo_apagado
        },
    );
    let tam = 12.5 * e;
    let (_, th) = p.medir_texto(&r.todos, tam);
    p.texto_linea(
        &r.todos,
        t.x + lado + 8.0 * e,
        t.y + (t.alto - th) / 2.0,
        tam,
        t.ancho - lado - 8.0 * e,
        tema.texto,
    );
    b.zona(t, Accion::Todos);

    // Abajo: lo que se dijo, Restablecer, Cancelar y Guardar.
    if let Some(t) = aviso {
        p.texto_linea(
            t,
            m,
            s.guardar.y - 20.0 * e,
            12.0 * e,
            w - 2.0 * m,
            hex(0xe05a4f),
        );
    }
    boton(
        p,
        b,
        s.restablecer,
        Accion::Restablecer,
        &r.restablecer,
        tema,
        false,
        e,
    );
    boton(
        p,
        b,
        s.cancelar,
        Accion::Cerrar,
        &r.cancelar,
        tema,
        false,
        e,
    );
    boton(p, b, s.guardar, Accion::Guardar, &r.guardar, tema, true, e);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pedido(raiz: &Path, id: &str) -> Pedido {
        Pedido {
            raiz: raiz.to_path_buf(),
            id: id.into(),
            nombre: "Casa".into(),
            propio: None,
            general: None,
            papel: (Color::BLANCO, Color::BLANCO),
            claro: true,
        }
    }

    #[test]
    fn todo_cabe_en_la_hoja_y_nada_se_pisa() {
        for e in [1.0, 1.25, 1.5, 2.0] {
            let (w, h) = (ANCHO as f32 * e, ALTO as f32 * e);
            let s = sitios(w, h, e);
            let abajo = |r: RectF| r.y + r.alto;
            assert!(s.vista.y >= abajo(s.barra) - 1.0, "{e}");
            assert!(s.rotulo_colores_y > abajo(s.vista), "{e}");
            assert!(s.muestras.y > s.rotulo_colores_y, "{e}");
            let ultima = muestra(&s, e, MUESTRAS.len() - 1);
            assert!(abajo(ultima) <= abajo(s.muestras) + 0.01, "{e}");
            assert!(ultima.x + ultima.ancho <= s.muestras.x + s.muestras.ancho + 0.01);
            assert!(s.rotulo_dibujo_y > abajo(s.muestras), "{e}");
            let ultimo = patron(&s, e, Patron::TODOS.len() - 1);
            assert!(ultimo.x + ultimo.ancho <= w - MARGEN * e + 0.01, "{e}");
            assert!(s.rotulo_intensidad_y > abajo(s.patrones), "{e}");
            assert!(s.rotulo_propios_y > abajo(s.intensidad), "{e}");
            // Cuatro colores y el + y el − caben en su fila.
            let fin = hueco(&s, e, ui::MAX_COLORES + 1);
            assert!(fin.x + fin.ancho <= w - MARGEN * e, "{e}");
            assert!(s.cuadro.y > abajo(s.huecos), "{e}");
            assert!(s.tono.y > abajo(s.cuadro), "{e}");
            assert!(s.todos.y > abajo(s.tono), "{e}");
            assert!(
                s.guardar.y > abajo(s.todos) + 18.0 * e,
                "{e}: el aviso cabe entre la casilla y los botones"
            );
            assert!(s.restablecer.x + s.restablecer.ancho < s.cancelar.x, "{e}");
            assert!(s.guardar.x + s.guardar.ancho <= w);
        }
    }

    #[test]
    fn elegir_toca_y_restablecer_vuelve_al_papel() {
        let raiz = std::env::temp_dir();
        let p = pedido(&raiz, "x");
        let mut est = Estado::de(&p);
        assert!(!est.activo, "sin fondo, se abre sin fondo");
        assert_eq!(est.lo_que_se_ve(&p), None);
        est.poner_muestra(&MUESTRAS[3]);
        assert!(est.activo && est.tocado);
        assert_eq!(est.colores, MUESTRAS[3].colores.to_vec());
        assert_eq!(est.patron, MUESTRAS[3].patron);
        // Elegido un dibujo, otra muestra no lo cambia.
        est.poner_patron(Patron::Cielo);
        est.poner_muestra(&MUESTRAS[0]);
        assert_eq!(est.patron, Patron::Cielo);
        assert!(est.lo_que_se_ve(&p).is_some());
        est.restablecer();
        assert_eq!(est.lo_que_se_ve(&p), None);
        // Con un fondo de todos, restablecer este chat ensena el de todos;
        // marcando «todos», ninguno.
        let mut p2 = p.clone();
        p2.general = Some(FondoGuardado::propio(&[0x112233], "cielo", 50, None, 1));
        assert!(est.lo_que_se_ve(&p2).is_some());
        est.todos = true;
        assert_eq!(est.lo_que_se_ve(&p2), None);
    }

    #[test]
    fn los_colores_propios_se_anaden_quitan_y_cambian() {
        let p = pedido(&std::env::temp_dir(), "x");
        let mut est = Estado::de(&p);
        est.colores = vec![0xff0000];
        est.hueco = 0;
        est.anadir_color();
        assert_eq!(est.colores.len(), 2);
        assert_eq!(est.hueco, 1, "se edita el nuevo");
        assert_ne!(est.colores[0], est.colores[1]);
        est.anadir_color();
        est.anadir_color();
        est.anadir_color();
        assert_eq!(est.colores.len(), ui::MAX_COLORES, "no pasa de cuatro");
        // Blanco en el cuadro: saturacion cero y brillo entero.
        est.elegir_hueco(0);
        est.poner_hsv(Some(0.0), Some(1.0), None);
        assert_eq!(est.colores[0], 0xffffff);
        // El tono se recuerda aunque el blanco no tenga.
        est.poner_hsv(None, None, Some(120.0));
        est.poner_hsv(Some(1.0), Some(1.0), None);
        assert_eq!(est.colores[0], 0x00ff00);
        while est.colores.len() > 1 {
            est.quitar_color();
        }
        // Caso negativo: el ultimo no se quita.
        est.quitar_color();
        assert_eq!(est.colores.len(), 1);
        assert!(est.hueco < est.colores.len());
    }

    #[test]
    fn guardar_este_chat_o_todos_y_restablecer() {
        let raiz = std::env::temp_dir().join(format!("pixpin-hoja-fondo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let f = Ficha::nueva("Casa", 1, "PC01");
        pindesk_proyecto::almacen::Indice {
            proyectos: vec![f.clone()],
            ..Default::default()
        }
        .guardar(&raiz)
        .unwrap();
        let leer = || {
            pindesk_proyecto::almacen::Indice::leer(&raiz)
                .buscar(&f.id)
                .cloned()
                .unwrap()
        };
        let p = pedido(&raiz, &f.id);
        let mut est = Estado::de(&p);
        // Caso negativo: sin tocar nada no se escribe nada.
        assert!(!guardar(&p, &est).unwrap());
        assert!(guardado::de_ficha(&leer()).is_none());
        // Solo este chat, con su papel del movil.
        est.poner_muestra(&MUESTRAS[0]);
        est.poner_intensidad(0.3);
        assert!(guardar(&p, &est).unwrap());
        let g = guardado::de_ficha(&leer()).unwrap();
        assert!(g.es_propio());
        assert_eq!(g.papel.as_deref(), Some("mar"));
        assert_eq!(g.la_intensidad(), 30);
        assert!(guardado::general(&raiz).is_none());
        // Para todos: el de todos y este chat lo sigue.
        est.todos = true;
        assert!(guardar(&p, &est).unwrap());
        assert!(guardado::general(&raiz).is_some());
        assert!(!guardado::de_ficha(&leer()).unwrap().es_propio());
        assert!(guardado::el_que_se_pinta(&leer(), guardado::general(&raiz).as_ref()).is_some());
        // Restablecer con «todos»: nadie tiene fondo.
        est.restablecer();
        assert!(guardar(&p, &est).unwrap());
        assert!(guardado::general(&raiz).is_none());
        assert!(guardado::el_que_se_pinta(&leer(), None).is_none());
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn un_fondo_guardado_se_pinta_como_se_guardo() {
        let g = FondoGuardado::propio(&[0x112233, 0x445566], "geometria", 70, None, 1);
        let f = para_pintar(&g).unwrap();
        assert_eq!(f.colores, vec![0x112233, 0x445566]);
        assert_eq!(f.patron, Patron::Geometria);
        assert!((f.intensidad - 0.7).abs() < 1e-6);
        assert!(para_pintar(&FondoGuardado::general(1)).is_none());
    }
}
