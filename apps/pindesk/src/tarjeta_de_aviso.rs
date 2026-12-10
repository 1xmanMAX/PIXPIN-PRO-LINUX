//! **La tarjeta de un recordatorio de tarea** (Android `e1d5905a`,
//! `TarjetaDeAviso`; el usuario: «que no se funda con el entorno»): una
//! ventanita encima de todo con su propio degradado (por el tema de la tarea
//! o rojo si es urgente, `pindesk_frase::estilo_de_tarjeta`), un fondo de
//! emojis del tema en baja opacidad y el texto **entero**: crece hasta un
//! maximo y luego se desplaza con la rueda; la letra baja con lo largo.
//!
//! - **La burbuja de la esquina** marca o desmarca la tarea
//!   ([`crate::avisos_de_tareas::marcar`]) y el vigia rehace sus avisos (los
//!   previos que quedaban se quitan). Hecha, se ve el ✓ un momento y se va,
//!   como en el movil.
//! - **Pide atencion hasta que se ve** (`pindesk_frase::avisos::Atencion`, lo
//!   que en el movil es la vibracion): el borde late y, si Ajustes lo deja y
//!   Windows no esta en «No molestar», suena bajito unas pocas veces. Para en
//!   cuanto el raton pasa por encima, se pulsa o se teclea, y siempre en su
//!   tope.
//!
//! **Apiladas** (29-nov-2026, el dueno: «que salgan como ventanas flotantes,
//! apiladas en la pantalla, llamativas, como en Android»): cada recordatorio
//! que toca es su propia ventana, siempre encima y sin quitar el foco, en
//! **una columna arriba a la derecha** del area de trabajo del monitor, la
//! mas nueva arriba; entra deslizandose y, cuando una se cierra, las demas
//! se deslizan a tapar su hueco. Si no caben, una tarjetita **«+N»** debajo
//! pasa a las que no se ven. Las cuentas son puras
//! (`pindesk_ui::pila_de_avisos`, con sus pruebas); aqui, [`PILA`], lo que
//! comparten los hilos de las tarjetas. Arrastrar una por su cabecera la
//! saca de la pila: se queda donde se suelte y las demas se recolocan.
//!
//! **A un lado, como burbuja** (Android `4f22834d`, 29-nov-2026, el usuario:
//! «parecía una notificación, no se puede mover»): soltada en el canto de la
//! pantalla (con buena parte fuera, o con el raton pegado al borde) o con su
//! boton «Achicar», la tarjeta se hace una **burbuja pegada al canto, medio
//! escondida**, con el emoji de su tema. La burbuja se arrastra (vuelve al
//! canto mas cercano) y pulsarla abre la tarjeta otra vez, en su sitio de la
//! pila. Varias burbujas se apilan sin taparse. Achicarla tambien cuenta como
//! vista: deja de pedir atencion. Las cuentas, en
//! `pindesk_ui::pila_de_avisos` ([`pila::al_soltar`], [`pila::burbuja_en`]).
//!
//! **Posponer, Abrir y Hecha** (6-dic-2026, el dueno: «mas pensada para
//! una computadora … entendible»): bajo el texto, una fila de botones con
//! nombre, como los avisos del escritorio: «Posponer» 5 min, 1 h o mañana a
//! las 9 (le cambia la hora a la tarea, lo mismo que «Volver a llamar en»
//! y lo que ya viaja al movil: [`crate::avisos_de_tareas::volver_a_poner`]),
//! «Abrir» (la lista en la ventana de tareas, por el bucle principal:
//! [`tomar_abrir`]) y «Hecha» (lo mismo que la burbuja). Si no caben en una
//! fila, van en dos (`pindesk_ui::voz_de_escritorio::en_filas`). Posponer
//! solo sale a la hora: en un aviso previo moveria la tarea hacia atras.
//!
//! Cada tarjeta va en su hilo, como la llamada: el bucle principal sigue a lo
//! suyo. Una tarjeta nueva de la misma tarea cierra la de antes (y ocupa su
//! sitio arriba). Si no se puede abrir, sale lo de siempre (la notificacion
//! de Windows, `respaldo`).

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use anyhow::{Context, Result};
use pindesk_frase::avisos::{self, ModoDeAtencion};
use pindesk_frase::estilo_de_tarjeta::{self as estilo, Estilo};
use pindesk_geom::{Punto, Rect};
use pindesk_render::{Color, Pintor, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_ui::pila_de_avisos as pila;

use crate::overlay::Recursos;
use crate::ventanita::Botones;

/// Los rotulos, ya traducidos.
#[derive(Debug, Clone)]
pub struct Rotulos {
    pub completar: String,
    pub descompletar: String,
    pub hecha: String,
    pub cerrar: String,
    /// La pista del boton de achicarla a burbuja.
    pub achicar: String,
    /// El de la tarjetita «+N» («Más recordatorios · pulsa para verlos»).
    pub ver_mas: String,
    /// La fila de abajo: «Posponer», sus tres tiempos, «Abrir» y «Hecha».
    pub posponer: String,
    pub cinco_min: String,
    pub una_hora: String,
    pub manana: String,
    pub abrir: String,
    pub hecho: String,
    /// «Te lo recuerdo: 18:05», con [`HUECO`] donde va la hora.
    pub pospuesta: String,
}

/// Lo que se cambia por la hora en [`Rotulos::pospuesta`].
pub const HUECO: &str = "\u{1}";

/// Lo que ensena una tarjeta y de que tarea es.
#[derive(Debug, Clone)]
pub struct Tarjeta {
    /// Una por tarea (`avisos::clave`).
    pub clave: String,
    pub carpeta: PathBuf,
    pub mensaje: String,
    /// La tarea tal cual, sin la hora: lo que busca la burbuja.
    pub sin_hora: String,
    pub titulo: String,
    pub nota: Option<String>,
    pub lista: String,
    /// «10:00», «mañana 10:00».
    pub hora: String,
    /// «Es la hora», «Falta 30 min».
    pub cuando: String,
    /// «Urgente», «Sin prisa»… (nada si es normal).
    pub urgencia: Option<String>,
    pub estilo: Estilo,
    pub intensidad: u8,
    pub modo: ModoDeAtencion,
    pub rotulos: Rotulos,
    /// Si la tarjeta no se puede abrir: la notificacion de siempre.
    pub respaldo: Option<pindesk_shell::notificacion::Toast>,
    /// La ventana principal (para el globo si falla la notificacion).
    pub hwnd_app: isize,
    /// Si se puede posponer: solo a la hora, no en un aviso previo.
    pub posponer: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Accion {
    Burbuja,
    Cerrar,
    Achicar,
    Posponer(Posponer),
    Abrir,
}

use pindesk_ui::voz_de_escritorio::{self as vz, Posponer};

/// Las listas que pidio abrir una tarjeta (`<proyecto>/<mensaje>`, la clave
/// de `tareas::Lista`), esperando al bucle principal: es quien sabe abrir
/// la ventana de tareas.
static ABRIR: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Las listas por abrir desde la ultima vez, y deja la cola vacia.
pub fn tomar_abrir() -> Vec<String> {
    ABRIR
        .lock()
        .map(|mut v| std::mem::take(&mut *v))
        .unwrap_or_default()
}

/// La clave de la lista de la tarea de `t` en la ventana de tareas.
fn clave_de_la_lista(t: &Tarjeta) -> Option<String> {
    let proyecto = t.carpeta.file_name()?.to_str()?;
    Some(format!("{proyecto}/{}", t.mensaje))
}

/// **La fila de abajo**: cada boton (o el rotulo «Posponer», sin accion)
/// con su texto, en orden.
fn acciones(t: &Tarjeta) -> Vec<(Option<Accion>, &str)> {
    let r = &t.rotulos;
    let mut v = Vec::new();
    if t.posponer {
        v.push((None, r.posponer.as_str()));
        v.push((
            Some(Accion::Posponer(Posponer::CincoMinutos)),
            r.cinco_min.as_str(),
        ));
        v.push((
            Some(Accion::Posponer(Posponer::UnaHora)),
            r.una_hora.as_str(),
        ));
        v.push((Some(Accion::Posponer(Posponer::Manana)), r.manana.as_str()));
    }
    v.push((Some(Accion::Abrir), r.abrir.as_str()));
    v.push((Some(Accion::Burbuja), r.hecho.as_str()));
    v
}

/// Lo alto de un boton de la fila y el hueco entre filas (logicos).
const ALTO_ACCION: f32 = 30.0;
const ENTRE_FILAS: f32 = 8.0;
const TAM_ACCION: f32 = 13.0;

/// Los ultimos de [`acciones`] que van a la derecha: «Abrir» y «Hecha».
const A_LA_DERECHA: usize = 2;

/// **Donde va cada boton de la fila** en una tarjeta de `ancho` (fisico):
/// lo de posponer, de izquierda a derecha (en dos filas si no cabe); «Abrir»
/// y «Hecha», pegados a la derecha, en la misma fila si caben y si no en la
/// siguiente. Sus cajas, relativas a lo alto de la fila, y lo alto de todo.
fn colocar_acciones(anchos_texto: &[(bool, f32)], ancho: f32, s: f32) -> (Vec<RectF>, f32) {
    let anchos: Vec<f32> = anchos_texto
        .iter()
        .map(|(boton, w)| if *boton { w + 20.0 * s } else { w + 2.0 * s })
        .collect();
    let hueco = 6.0 * s;
    let corte = anchos.len().saturating_sub(A_LA_DERECHA);
    let mut puestos = vz::en_filas(ancho, &anchos[..corte], hueco);
    let derecha = &anchos[corte..];
    let total = derecha.iter().sum::<f32>() + derecha.len().saturating_sub(1) as f32 * hueco;
    let fila = match puestos.last() {
        None => 0,
        Some(&(f, x)) if x + anchos[corte - 1] + hueco + total <= ancho => f,
        Some(&(f, _)) => f + 1,
    };
    let mut x = (ancho - total).max(0.0);
    for a in derecha {
        puestos.push((fila, x));
        x += a + hueco;
    }
    let alto = vz::filas(&puestos) as f32 * (ALTO_ACCION + ENTRE_FILAS) * s - ENTRE_FILAS * s;
    let cajas = puestos
        .iter()
        .zip(&anchos)
        .map(|(&(fila, x), &a)| RectF {
            x,
            y: fila as f32 * (ALTO_ACCION + ENTRE_FILAS) * s,
            ancho: a,
            alto: ALTO_ACCION * s,
        })
        .collect();
    (cajas, alto.max(0.0))
}

// --- La pila -----------------------------------------------------------------

/// Una tarjeta de la pila.
struct EnPila {
    id: u64,
    clave: String,
    cerrar: Arc<AtomicBool>,
    /// Su ventana, para despertarla cuando cambia su sitio (0 hasta que
    /// la tiene).
    hwnd: isize,
    /// Su ancho y su alto, en pixeles fisicos.
    tam: (u32, u32),
    /// La saco el usuario arrastrandola: ya no se coloca.
    suelta: bool,
    /// Achicada a burbuja en un canto: donde esta (fuera de la columna; las
    /// demas burbujas se apilan sin taparla).
    burbuja: Option<Rect>,
    /// Donde va, o `None` si no cabe en la pagina que se ve.
    destino: Option<Rect>,
}

/// **Lo que comparten los hilos de las tarjetas**: las que hay, de la mas
/// vieja a la mas nueva, el monitor donde se apilan y la tarjetita «+N».
struct Pila {
    tarjetas: Vec<EnPila>,
    siguiente_id: u64,
    /// La pagina que se ve (`pila_de_avisos::siguiente`).
    desde: usize,
    visibles: usize,
    /// El area de trabajo y la escala del monitor de la pila (los de la
    /// primera tarjeta, mientras quede alguna).
    area: Rect,
    escala: u32,
    mas: Option<pila::Mas>,
    ver_mas: String,
    /// La ventana de la «+N» y si su hilo esta vivo.
    mas_hwnd: isize,
    mas_vivo: bool,
}

/// Las tarjetas en pantalla (una nueva de la misma tarea cierra la vieja).
static PILA: Mutex<Pila> = Mutex::new(Pila {
    tarjetas: Vec::new(),
    siguiente_id: 1,
    desde: 0,
    visibles: 0,
    area: Rect {
        x: 0,
        y: 0,
        ancho: 0,
        alto: 0,
    },
    escala: 100,
    mas: None,
    ver_mas: String::new(),
    mas_hwnd: 0,
    mas_vivo: false,
});

fn la_pila() -> MutexGuard<'static, Pila> {
    PILA.lock().unwrap_or_else(|e| e.into_inner())
}

impl Pila {
    /// **Recoloca la pila** y despierta a todas sus ventanas para que vayan
    /// a su sitio nuevo (y saca la «+N» si hace falta).
    fn recolocar(&mut self) {
        let en: Vec<usize> = (0..self.tarjetas.len())
            .filter(|&i| self.tarjetas[i].en_columna())
            .collect();
        let tamanos: Vec<(u32, u32)> = en.iter().map(|&i| self.tarjetas[i].tam).collect();
        let c = pila::colocar(self.area, self.escala, &tamanos, self.desde);
        if self.desde >= tamanos.len() {
            self.desde = 0;
        }
        for (k, &i) in en.iter().enumerate() {
            self.tarjetas[i].destino = c.puestos[k];
        }
        self.visibles = c.visibles;
        self.mas = c.mas;
        for t in &self.tarjetas {
            if t.hwnd != 0 {
                pindesk_shell::overlay::despertar(t.hwnd);
            }
        }
        if self.mas_hwnd != 0 {
            pindesk_shell::overlay::despertar(self.mas_hwnd);
        }
        if self.mas.is_some() && !self.mas_vivo {
            self.mas_vivo = true;
            let lanzado = std::thread::Builder::new()
                .name("tarjeta-de-aviso-mas".into())
                .spawn(|| {
                    let _com = pindesk_shell::ComDelHilo::iniciar();
                    if let Err(e) = Recursos::nuevos().and_then(|r| flotar_mas(&r)) {
                        tracing::warn!(?e, "no se pudo abrir la tarjeta de «+N»");
                        let mut p = la_pila();
                        p.mas_vivo = false;
                        p.mas_hwnd = 0;
                    }
                });
            if let Err(e) = lanzado {
                tracing::warn!(?e, "no se pudo lanzar el hilo de la tarjeta de «+N»");
                self.mas_vivo = false;
            }
        }
    }

    fn de(&mut self, id: u64) -> Option<&mut EnPila> {
        self.tarjetas.iter_mut().find(|t| t.id == id)
    }

    /// Las burbujas que hay, menos la de `id`.
    fn otras_burbujas(&self, id: u64) -> Vec<Rect> {
        self.tarjetas
            .iter()
            .filter(|t| t.id != id)
            .filter_map(|t| t.burbuja)
            .collect()
    }
}

impl EnPila {
    /// Si va en la columna de la pila (ni sacada a mano ni burbuja).
    fn en_columna(&self) -> bool {
        !self.suelta && self.burbuja.is_none()
    }
}

/// **Entra una tarjeta** de `tam` en la pila (arriba del todo) y dice su
/// numero. Si ya habia una de la misma tarea, la cierra y la saca.
fn entrar(clave: &str, cerrar: Arc<AtomicBool>, tam: (u32, u32), ver_mas: &str) -> u64 {
    let mut p = la_pila();
    p.tarjetas.retain(|t| {
        let misma = t.clave == clave;
        if misma {
            t.cerrar.store(true, Ordering::SeqCst);
            if t.hwnd != 0 {
                pindesk_shell::overlay::despertar(t.hwnd);
            }
        }
        !misma
    });
    let id = p.siguiente_id;
    p.siguiente_id += 1;
    p.ver_mas = ver_mas.to_string();
    // Lo nuevo se ve: la pagina vuelve a las mas nuevas.
    p.desde = 0;
    p.tarjetas.push(EnPila {
        id,
        clave: clave.to_string(),
        cerrar,
        hwnd: 0,
        tam,
        suelta: false,
        burbuja: None,
        destino: None,
    });
    p.recolocar();
    id
}

/// El monitor de la pila: el de las tarjetas que ya hay o, sin ninguna, el
/// del cursor (o el principal). Su area de trabajo y su escala.
fn monitor_de_la_pila() -> Result<(Rect, u32)> {
    {
        let p = la_pila();
        if !p.tarjetas.is_empty() && p.area.ancho > 0 {
            return Ok((p.area, p.escala));
        }
    }
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let monitor = monitores
        .monitor_en(pindesk_shell::posicion_del_cursor())
        .or_else(|| monitores.principal())
        .context("sin monitor")?
        .to_owned();
    let (area, escala) = (monitor.area_trabajo, monitor.escala_por_cien);
    let mut p = la_pila();
    if p.tarjetas.is_empty() {
        p.area = area;
        p.escala = escala;
    }
    Ok((p.area, p.escala))
}

/// **Saca la tarjeta**, en su hilo.
pub fn mostrar(t: Tarjeta) {
    let cerrar = Arc::new(AtomicBool::new(false));
    let hecho = std::thread::Builder::new()
        .name("tarjeta-de-aviso".into())
        .spawn(move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let mut id = None;
            let r = Recursos::nuevos().and_then(|r| flotar(&r, &t, &cerrar, &mut id));
            if let Some(id) = id {
                let mut p = la_pila();
                let antes = p.tarjetas.len();
                p.tarjetas.retain(|x| x.id != id);
                if p.tarjetas.len() != antes {
                    p.recolocar();
                }
            }
            if let Err(e) = r {
                tracing::warn!(?e, "no se pudo abrir la tarjeta del recordatorio");
                respaldo(&t);
            }
        });
    if let Err(e) = hecho {
        tracing::warn!(?e, "no se pudo lanzar el hilo de la tarjeta");
    }
}

/// Lo de siempre, si la tarjeta no sale.
fn respaldo(t: &Tarjeta) {
    let Some(toast) = t.respaldo.clone() else {
        return;
    };
    let h = t.hwnd_app;
    pindesk_shell::notificacion::mostrar_o(toast, move |x| {
        let hwnd = windows::Win32::Foundation::HWND(h as *mut _);
        let _ = pindesk_shell::aviso::Aviso::sobre_la_bandeja(hwnd).mostrar(&x.titulo, &x.texto);
    });
}

/// Un color `0xAARRGGBB` de `estilo_de_tarjeta`.
fn argb(c: u32) -> Color {
    Color {
        r: ((c >> 16) & 0xFF) as f32 / 255.0,
        g: ((c >> 8) & 0xFF) as f32 / 255.0,
        b: (c & 0xFF) as f32 / 255.0,
        a: ((c >> 24) & 0xFF) as f32 / 255.0,
    }
}

fn con_alfa(mut c: Color, a: f32) -> Color {
    c.a = a;
    c
}

/// Las medidas logicas de la tarjeta (se multiplican por la escala).
/// 420 y no los 400 de antes: cabe la fila de Posponer / Abrir / Hecha.
const ANCHO: f32 = 420.0;
const MARGEN: f32 = 18.0;
const CABECERA: f32 = 58.0;
const PIE: f32 = 18.0;
/// Lo mas alto que se deja crecer el texto antes de desplazarse.
const TEXTO_MAXIMO: f32 = 300.0;
const BURBUJA: f32 = 17.0;
/// Lo que se ve el ✓ de hecha antes de irse (como el movil).
const HECHA_MS: u128 = 1_400;
/// Lo que se ve «Te lo recuerdo: …» antes de irse.
const POSPUESTA_MS: u128 = 1_800;
/// De donde entra una tarjeta nueva: un poco a la derecha (logico).
const ENTRA_DESDE: f32 = 48.0;
/// Un fotograma mientras se mueve.
const FOTOGRAMA_MS: u32 = 16;
/// Lo transparente de alrededor de la burbuja.
const NADA: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.0,
};

/// Lo que se ensena del texto (el titulo y, debajo, la nota).
fn cuerpo(t: &Tarjeta) -> String {
    match &t.nota {
        Some(n) => format!("{}\n\n💬 {}", t.titulo, n.trim()),
        None => t.titulo.clone(),
    }
}

/// Un sonido corto y suave de Windows, si lo hay.
fn sonido_suave() -> Option<PathBuf> {
    let windir = std::env::var_os("WINDIR").map(PathBuf::from)?;
    ["Windows Notify.wav", "notify.wav", "Windows Ding.wav"]
        .iter()
        .map(|n| windir.join("Media").join(n))
        .find(|p| p.is_file())
}

fn flotar(
    recursos: &Recursos,
    t: &Tarjeta,
    cerrar: &Arc<AtomicBool>,
    id: &mut Option<u64>,
) -> Result<()> {
    let (area, escala) = monitor_de_la_pila()?;
    let s = escala as f32 / 100.0;
    let motor = recursos.motor();
    let texto = cuerpo(t);
    let tam = estilo::tamano_de_letra(texto.chars().count()) * s;
    // Sin salirse del area con los margenes de la pila.
    let ancho = (ANCHO * s).min(area.ancho as f32 - 2.0 * pila::MARGEN as f32 * s);
    let ancho_texto = ancho - 2.0 * MARGEN * s;
    let (_, alto_texto) = motor.medir_texto_ajustado(&texto, tam, ancho_texto);
    let visible = alto_texto.min(TEXTO_MAXIMO * s).max(tam * 1.4);
    let anchos: Vec<(bool, f32)> = acciones(t)
        .iter()
        .map(|(a, texto)| {
            (
                a.is_some(),
                motor.medir_texto(texto, TAM_ACCION * s, f32::MAX).0,
            )
        })
        .collect();
    let (cajas, alto_acciones) = colocar_acciones(&anchos, ancho_texto, s);
    let alto = (CABECERA * s + visible + PIE * s + alto_acciones + MARGEN * s).ceil();
    let tam_ventana = (ancho as u32, alto as u32);
    let mio = entrar(&t.clave, cerrar.clone(), tam_ventana, &t.rotulos.ver_mas);
    *id = Some(mio);
    correr(
        recursos,
        t,
        cerrar,
        mio,
        area,
        s,
        &Medido {
            texto: &texto,
            tam,
            alto_texto,
            visible,
            cajas: &cajas,
        },
        tam_ventana,
    )
}

/// Lo medido antes de abrir la ventana: el texto y la fila de abajo.
struct Medido<'a> {
    texto: &'a str,
    tam: f32,
    alto_texto: f32,
    visible: f32,
    /// Las cajas de [`acciones`], relativas a lo alto de la fila.
    cajas: &'a [RectF],
}

/// Su sitio en la pila ahora: donde va y si la saco el usuario.
fn sitio_en_la_pila(id: u64) -> (Option<Rect>, bool) {
    let mut p = la_pila();
    match p.de(id) {
        Some(t) => (t.destino, t.suelta),
        None => (None, false),
    }
}

#[allow(clippy::too_many_arguments)] // lo medido antes de abrir la ventana
fn correr(
    recursos: &Recursos,
    t: &Tarjeta,
    cerrar: &AtomicBool,
    id: u64,
    area: Rect,
    s: f32,
    medido: &Medido,
    (ancho, alto): (u32, u32),
) -> Result<()> {
    let Medido {
        texto,
        tam,
        alto_texto,
        visible,
        cajas,
    } = *medido;
    // Nace donde le toca (o arriba a la derecha si aun no se ve) y se
    // ensena cuando tiene sitio.
    let mut marco = sitio_en_la_pila(id).0.unwrap_or(Rect {
        x: area.derecha() - ancho as i32,
        y: area.y,
        ancho,
        alto,
    });
    let mut ventana = VentanaOverlay::nueva(marco).context("sin ventana para la tarjeta")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(
        &motor,
        &recursos.d3d(),
        ventana.handle(),
        marco.ancho,
        marco.alto,
    )
    .map_err(|e| anyhow::anyhow!("sin superficie para la tarjeta: {e:?}"))?;
    ventana.redondear_esquinas();
    ventana.poner_sin_activar();
    {
        let mut p = la_pila();
        if let Some(e) = p.de(id) {
            e.hwnd = ventana.handle().0 as isize;
        }
    }
    let atencion = avisos::atencion(t.intensidad);
    let desde = Instant::now();
    let mut visto = t.modo == ModoDeAtencion::Quieta;
    let mut sonados: u64 = 0;
    let suave = (t.modo == ModoDeAtencion::Repetida)
        .then(sonido_suave)
        .flatten();
    let mut sonando: Option<pindesk_audio::Salida> = None;
    let mut hecha: Option<Instant> = None;
    // Pospuesta: desde cuando y lo que dice («Te lo recuerdo: 18:05»).
    let mut pospuesta: Option<(Instant, String)> = None;
    let mut scroll = 0.0f32;
    let max_scroll = (alto_texto - visible).max(0.0);
    let mut botones: Botones<Accion> = Botones::default();
    let mut aviso: Option<String> = None;
    let mut vivo = true;
    // Desde cuando se ve (la entrada) y el ultimo paso de la pila.
    let mut entro: Option<Instant> = None;
    let mut mostrada = false;
    let mut ultimo_paso = Instant::now();
    let escala = (s * 100.0).round() as u32;
    // Achicada a burbuja: en que canto. Y la burbuja pulsada: donde, su
    // marco de entonces y si ya se arrastra.
    let mut burbuja: Option<pila::Lado> = None;
    let mut agarre: Option<(Punto, Rect, bool)> = None;
    // La movio el usuario y aun no se sabe si la solto en un canto.
    let mut por_soltar = false;
    while vivo && !cerrar.load(Ordering::SeqCst) {
        pindesk_shell::overlay::bombear_pendientes();
        let (destino, suelta) = sitio_en_la_pila(id);
        // **La movio el usuario** (por su cabecera): se queda donde la deje
        // y las demas se recolocan.
        if ventana.seguir_sitio(&mut marco) && burbuja.is_none() && entro.is_some() {
            por_soltar = true;
            if !suelta {
                let mut p = la_pila();
                if let Some(e) = p.de(id) {
                    e.suelta = true;
                }
                p.recolocar();
            }
        }
        // **Soltada en el canto**: se hace burbuja ahi.
        if por_soltar && !pindesk_shell::entrada::boton_del_raton_pulsado() {
            por_soltar = false;
            let areas: Vec<Rect> = monitores().iter().map(|m| m.0).collect();
            let cursor = pindesk_shell::posicion_del_cursor();
            if let Some(lado) = pila::al_soltar(marco, cursor, &areas, escala) {
                visto = true;
                burbuja = a_burbuja(&mut ventana, &superficie, &mut marco, id, Some(lado), s);
            }
        }
        let mut pulsado = None;
        let mut abrir = false;
        let mut pegar = false;
        for (hwnd, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if hwnd != ventana.handle() {
                continue;
            }
            // **La burbuja**: se arrastra con el raton (vuelve al canto mas
            // cercano al soltarla) y un clic sin moverla abre la tarjeta.
            if burbuja.is_some() {
                match ev {
                    EventoOverlay::Cerrar | EventoOverlay::Tecla { vk: 0x1B, .. } => vivo = false,
                    EventoOverlay::BotonPulsado(p) => agarre = Some((p, marco, false)),
                    EventoOverlay::RatonMovido(p) => {
                        if let Some((p0, m0, arrastra)) = agarre.as_mut() {
                            let (dx, dy) = (p.x - p0.x, p.y - p0.y);
                            let minimo = (pila::ARRASTRE_MINIMO as f32 * s) as i32;
                            if *arrastra || dx.abs().max(dy.abs()) > minimo {
                                *arrastra = true;
                                let nuevo = Rect {
                                    x: m0.x + dx,
                                    y: m0.y + dy,
                                    ..*m0
                                };
                                ventana.mover(nuevo);
                                marco = nuevo;
                            }
                        }
                    }
                    EventoOverlay::BotonSoltado(_) => {
                        if let Some((_, _, arrastra)) = agarre.take() {
                            if arrastra {
                                pegar = true;
                            } else {
                                abrir = true;
                            }
                        }
                    }
                    _ => {}
                }
                continue;
            }
            match ev {
                EventoOverlay::Cerrar => vivo = false,
                EventoOverlay::RatonMovido(p) => {
                    botones.raton = ((p.x - marco.x) as f32, (p.y - marco.y) as f32);
                    visto = true;
                }
                EventoOverlay::BotonPulsado(p) => {
                    botones.raton = ((p.x - marco.x) as f32, (p.y - marco.y) as f32);
                    pulsado = botones.bajo_el_raton();
                    visto = true;
                }
                EventoOverlay::Rueda(d) => {
                    scroll = (scroll - d as f32 / 120.0 * 48.0 * s).clamp(0.0, max_scroll);
                    visto = true;
                }
                EventoOverlay::Tecla { vk: 0x1B, .. } => vivo = false,
                EventoOverlay::Tecla { .. } => visto = true,
                _ => {}
            }
        }
        if pegar {
            burbuja = a_burbuja(&mut ventana, &superficie, &mut marco, id, None, s).or(burbuja);
        }
        if abrir {
            burbuja = None;
            de_burbuja(&mut ventana, &superficie, &mut marco, id, (ancho, alto));
        }
        // Ya hecha o pospuesta, la fila de abajo no hace nada mas.
        if pospuesta.is_some() || hecha.is_some() {
            pulsado = pulsado.filter(|a| matches!(a, Accion::Cerrar | Accion::Burbuja));
        }
        match pulsado {
            Some(Accion::Cerrar) => vivo = false,
            Some(Accion::Posponer(cual)) => {
                visto = true;
                let ahora = pindesk_shell::entorno::ahora_local_ms();
                let local = cual.hora(ahora);
                let id = avisos::id_de_llamada(&t.mensaje, &t.sin_hora);
                match crate::avisos_de_tareas::volver_a_poner(
                    &t.carpeta,
                    &id,
                    crate::recordatorios::de_local_a_utc(local),
                ) {
                    Ok(true) => {
                        let cuando = crate::recordatorios::cuando_legible(local, ahora);
                        pospuesta =
                            Some((Instant::now(), t.rotulos.pospuesta.replace(HUECO, &cuando)));
                        aviso = None;
                    }
                    Ok(false) => aviso = Some("⚠".into()),
                    Err(e) => {
                        tracing::warn!(?e, "la tarjeta no pudo posponer la tarea");
                        aviso = Some("⚠".into());
                    }
                }
            }
            Some(Accion::Abrir) => {
                if let Some(clave) = clave_de_la_lista(t)
                    && let Ok(mut v) = ABRIR.lock()
                {
                    v.push(clave);
                    pindesk_shell::despertar(windows::Win32::Foundation::HWND(
                        t.hwnd_app as *mut _,
                    ));
                }
                vivo = false;
            }
            Some(Accion::Achicar) => {
                visto = true;
                burbuja = a_burbuja(&mut ventana, &superficie, &mut marco, id, None, s);
            }
            Some(Accion::Burbuja) => {
                let marcar = hecha.is_none();
                match crate::avisos_de_tareas::marcar(&t.carpeta, &t.mensaje, &t.sin_hora, marcar) {
                    Ok(true) => {
                        hecha = marcar.then(Instant::now);
                        aviso = None;
                    }
                    Ok(false) => aviso = Some("⚠".into()),
                    Err(e) => {
                        tracing::warn!(?e, "la burbuja no pudo marcar la tarea");
                        aviso = Some("⚠".into());
                    }
                }
            }
            None => {}
        }
        // Hecha o pospuesta: lo dicho un momento y se va.
        if hecha.is_some_and(|h| h.elapsed().as_millis() >= HECHA_MS)
            || pospuesta
                .as_ref()
                .is_some_and(|(p, _)| p.elapsed().as_millis() >= POSPUESTA_MS)
        {
            vivo = false;
        }
        if !vivo {
            break;
        }
        // **A su sitio en la pila**: entra deslizandose desde la derecha y
        // aparece; luego sigue a su sitio si la pila se recoloca. Si no cabe
        // en la pagina que se ve, se esconde (sin cerrarse).
        let mut moviendose = false;
        if !suelta && burbuja.is_none() {
            match destino {
                Some(d) => {
                    let dt = (ultimo_paso.elapsed().as_millis() as u64).max(1);
                    let empezo = *entro.get_or_insert_with(Instant::now);
                    let k = pila::entrada(empezo.elapsed().as_millis() as u64);
                    let corrido = ((1.0 - k) * ENTRA_DESDE * s).round() as i32;
                    let nuevo = if !mostrada {
                        // Aparece en su sitio (entrando, un poco a la derecha).
                        Rect {
                            x: d.x + corrido,
                            ..d
                        }
                    } else if k < 1.0 {
                        Rect {
                            x: d.x + corrido,
                            y: pila::acercar(marco.y, d.y, dt),
                            ..d
                        }
                    } else {
                        Rect {
                            x: pila::acercar(marco.x, d.x, dt),
                            y: pila::acercar(marco.y, d.y, dt),
                            ..d
                        }
                    };
                    if nuevo != marco {
                        ventana.mover(nuevo);
                        marco = nuevo;
                    }
                    superficie.poner_opacidad(k.max(0.05));
                    if !mostrada {
                        ventana.mostrar();
                        ventana.traer_encima();
                        mostrada = true;
                    }
                    moviendose = k < 1.0 || marco != d;
                }
                None => {
                    if mostrada {
                        ventana.ocultar();
                        mostrada = false;
                    }
                }
            }
        }
        ultimo_paso = Instant::now();
        let ms = desde.elapsed().as_millis() as u64;
        // El sonido suave, una vez por vuelta y con su tope (escondida tras
        // la «+N», no suena: aun no se ve).
        if !visto
            && mostrada
            && let Some(ruta) = &suave
            && sonados < u64::from(atencion.sonidos_max)
            && atencion.vueltas_hasta(ms) > sonados
            && ms < atencion.tope_ms
        {
            sonados += 1;
            sonando =
                pindesk_audio::Salida::abrir_por(ruta, pindesk_audio::Rol::Normal, false).ok();
            if let Some(x) = &sonando {
                let _ = x.tocar(0.45);
            }
        }
        let brillo = if visto { 0.0 } else { atencion.brillo(ms) };
        if let Ok(d) = superficie.empezar(&motor) {
            let _ = motor.dibujar(&d, |p: &Pintor| match burbuja {
                Some(lado) => {
                    let encima = marco.contiene(pindesk_shell::posicion_del_cursor());
                    pintar_burbuja(p, t, marco, s, lado, encima || agarre.is_some())
                }
                None => pintar(
                    p,
                    t,
                    marco,
                    s,
                    texto,
                    tam,
                    visible,
                    scroll,
                    brillo,
                    hecha.is_some(),
                    pospuesta.as_ref().map(|(_, d)| d.as_str()),
                    aviso.as_deref(),
                    cajas,
                    &mut botones,
                ),
            });
            let _ = superficie.presentar();
        }
        if burbuja.is_none() {
            crate::ventanita::arrastre_por_arriba(&ventana, marco.ancho, CABECERA * s, &botones);
        }
        let latiendo = !visto && ms < atencion.tope_ms;
        let espera = if moviendose || por_soltar || agarre.is_some() {
            FOTOGRAMA_MS
        } else if burbuja.is_some() {
            // Sin aviso de «el raton se fue»: se mira cada poco para el
            // resaltado de encima.
            120
        } else if latiendo {
            33
        } else if let Some(h) = hecha {
            (HECHA_MS.saturating_sub(h.elapsed().as_millis()) as u32).clamp(1, 250)
        } else if let Some((p, _)) = &pospuesta {
            (POSPUESTA_MS.saturating_sub(p.elapsed().as_millis()) as u32).clamp(1, 250)
        } else {
            250
        };
        pindesk_shell::overlay::esperar_eventos(Some(espera));
    }
    drop(sonando);
    ventana.ocultar();
    Ok(())
}

// --- La burbuja del canto -----------------------------------------------------

/// Los monitores: su area entera y la de trabajo (sin la barra de tareas).
fn monitores() -> Vec<(Rect, Rect)> {
    pindesk_capture::enumerar_monitores()
        .map(|d| {
            d.monitores()
                .iter()
                .map(|m| (m.area, m.area_trabajo))
                .collect()
        })
        .unwrap_or_default()
}

/// **La hace burbuja** pegada al canto `lado` (o al mas cercano), a su
/// altura y apilada con las demas burbujas: la ventana se achica y se pega
/// al canto, medio escondida. Devuelve el canto, o `None` si no hay monitor.
fn a_burbuja(
    ventana: &mut VentanaOverlay,
    superficie: &Superficie,
    marco: &mut Rect,
    id: u64,
    lado: Option<pila::Lado>,
    s: f32,
) -> Option<pila::Lado> {
    let mons = monitores();
    let areas: Vec<Rect> = mons.iter().map(|m| m.0).collect();
    let monitor = pila::monitor_de(*marco, pindesk_shell::posicion_del_cursor(), &areas)?;
    let trabajo = mons
        .iter()
        .find(|m| m.0 == monitor)
        .map_or(monitor, |m| m.1);
    let lado = lado.unwrap_or_else(|| pila::lado_mas_cercano(*marco, monitor));
    let t = (pila::BURBUJA as f32 * s).round() as u32;
    let deseada = pila::burbuja_en(lado, marco.y, t, monitor, trabajo);
    let b = {
        let mut p = la_pila();
        let b = pila::apilar_burbuja(
            deseada,
            &p.otras_burbujas(id),
            trabajo,
            (pila::HUECO as f32 * s) as i32,
        );
        if let Some(e) = p.de(id) {
            e.burbuja = Some(b);
        }
        p.recolocar();
        b
    };
    if (b.ancho, b.alto) != (marco.ancho, marco.alto)
        && let Err(e) = superficie.redimensionar(b.ancho, b.alto)
    {
        tracing::warn!(?e, "la burbuja del recordatorio no cambio de tamano");
    }
    superficie.poner_opacidad(1.0);
    ventana.mover(b);
    ventana.esquinas_rectas();
    // La burbuja se arrastra a mano (para saber si fue un clic).
    ventana.poner_arrastre(Vec::new(), Vec::new());
    *marco = b;
    Some(lado)
}

/// **Abre la burbuja**: la tarjeta vuelve a su tamano, sale de donde estaba
/// la burbuja (dentro de la pantalla) y vuelve a su sitio de la pila.
fn de_burbuja(
    ventana: &mut VentanaOverlay,
    superficie: &Superficie,
    marco: &mut Rect,
    id: u64,
    (ancho, alto): (u32, u32),
) {
    {
        let mut p = la_pila();
        if let Some(e) = p.de(id) {
            e.burbuja = None;
            e.suelta = false;
        }
        p.recolocar();
    }
    let centro = Punto {
        x: marco.x + marco.ancho as i32 / 2,
        y: marco.y + marco.alto as i32 / 2,
    };
    let trabajo = monitores()
        .into_iter()
        .find(|m| m.0.contiene(centro))
        .map_or(*marco, |m| m.1);
    let nuevo = Rect {
        x: marco
            .x
            .clamp(trabajo.x, (trabajo.derecha() - ancho as i32).max(trabajo.x)),
        y: marco
            .y
            .clamp(trabajo.y, (trabajo.abajo() - alto as i32).max(trabajo.y)),
        ancho,
        alto,
    };
    if let Err(e) = superficie.redimensionar(ancho, alto) {
        tracing::warn!(?e, "la tarjeta del recordatorio no volvio a su tamano");
    }
    ventana.mover(nuevo);
    ventana.redondear_esquinas();
    *marco = nuevo;
}

/// **La burbuja**: un circulo con el degradado del tema de la tarea, su filo
/// blanco y el emoji en la mitad que se ve (la otra queda fuera de la
/// pantalla).
fn pintar_burbuja(p: &Pintor, t: &Tarjeta, marco: Rect, s: f32, lado: pila::Lado, encima: bool) {
    let (w, h) = (marco.ancho as f32, marco.alto as f32);
    p.limpiar(NADA);
    let c = (w / 2.0, h / 2.0);
    let r = w.min(h) / 2.0 - 2.0 * s;
    let colores = &t.estilo.degradado.0;
    let fuera = argb(colores[0]);
    let dentro = argb(*colores.last().unwrap_or(&colores[0]));
    p.circulo(c, r + 1.5 * s, con_alfa(Color::NEGRO, 0.25));
    p.circulo_degradado(c, r, dentro, fuera);
    p.anillo(
        c,
        r,
        2.0 * s,
        con_alfa(Color::BLANCO, if encima { 1.0 } else { 0.85 }),
    );
    let emoji = match t.estilo.urgencia {
        estilo::Urgencia::MuyUrgente => "🚨",
        estilo::Urgencia::Urgente => "❗",
        _ => t.estilo.emojis.first().copied().unwrap_or("⏰"),
    };
    let tam = 20.0 * s;
    let (ew, eh) = p.medir_texto(emoji, tam);
    // En la mitad que se ve: pegada al canto izquierdo, la de la derecha.
    let x = match lado {
        pila::Lado::Izquierda => w - ew - 8.0 * s,
        pila::Lado::Derecha => 8.0 * s,
    };
    p.texto(emoji, x, (h - eh) / 2.0, tam, Color::BLANCO);
}

// --- La tarjetita «+N» ---------------------------------------------------------

/// Lo que ve el hilo de la «+N» en cada vuelta.
fn lo_de_mas() -> Option<(pila::Mas, String, u32)> {
    let mut p = la_pila();
    match p.mas {
        Some(m) => Some((m, p.ver_mas.clone(), p.escala)),
        None => {
            // Ya no hace falta: se va (y otra la sacara si vuelve a hacer
            // falta).
            p.mas_vivo = false;
            p.mas_hwnd = 0;
            None
        }
    }
}

/// **La tarjetita «+N»**, en su hilo mientras haga falta: debajo de las que
/// se ven, dice cuantas no caben; pulsarla pasa a las siguientes.
fn flotar_mas(recursos: &Recursos) -> Result<()> {
    let Some((primero, _, escala)) = lo_de_mas() else {
        return Ok(());
    };
    let s = escala as f32 / 100.0;
    let mut marco = primero.marco;
    let mut ventana = VentanaOverlay::nueva(marco).context("sin ventana para la «+N»")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(
        &motor,
        &recursos.d3d(),
        ventana.handle(),
        marco.ancho,
        marco.alto,
    )
    .map_err(|e| anyhow::anyhow!("sin superficie para la «+N»: {e:?}"))?;
    ventana.redondear_esquinas();
    ventana.poner_sin_activar();
    la_pila().mas_hwnd = ventana.handle().0 as isize;
    ventana.mostrar();
    ventana.traer_encima();
    let mut ultimo_paso = Instant::now();
    loop {
        pindesk_shell::overlay::bombear_pendientes();
        ventana.seguir_sitio(&mut marco);
        let Some((mas, rotulo, _)) = lo_de_mas() else {
            break;
        };
        let mut pulsada = false;
        for (hwnd, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if hwnd != ventana.handle() {
                continue;
            }
            if let EventoOverlay::BotonPulsado(_) = ev {
                pulsada = true;
            }
        }
        // Sin aviso de «el raton se fue»: se mira donde esta.
        let encima = marco.contiene(pindesk_shell::posicion_del_cursor());
        if pulsada {
            let mut p = la_pila();
            let total = p.tarjetas.iter().filter(|t| t.en_columna()).count();
            p.desde = pila::siguiente(p.desde, p.visibles, total);
            p.recolocar();
        }
        // A su sitio, deslizandose como las tarjetas.
        let d = mas.marco;
        let dt = (ultimo_paso.elapsed().as_millis() as u64).max(1);
        ultimo_paso = Instant::now();
        let nuevo = Rect {
            x: pila::acercar(marco.x, d.x, dt),
            y: pila::acercar(marco.y, d.y, dt),
            ..d
        };
        if nuevo != marco {
            if (nuevo.ancho, nuevo.alto) != (marco.ancho, marco.alto) {
                superficie
                    .redimensionar(nuevo.ancho, nuevo.alto)
                    .map_err(|e| anyhow::anyhow!("la «+N» no cambio de tamano: {e:?}"))?;
            }
            ventana.mover(nuevo);
            marco = nuevo;
        }
        if let Ok(dib) = superficie.empezar(&motor) {
            let _ = motor.dibujar(&dib, |p: &Pintor| {
                pintar_mas(p, marco, s, mas.escondidas, &rotulo, encima)
            });
            let _ = superficie.presentar();
        }
        let espera = if marco != d {
            FOTOGRAMA_MS
        } else if encima {
            60
        } else {
            250
        };
        pindesk_shell::overlay::esperar_eventos(Some(espera));
    }
    ventana.ocultar();
    Ok(())
}

/// La «+N»: oscura, con el filo claro, el numero grande y su rotulo.
fn pintar_mas(p: &Pintor, marco: Rect, s: f32, escondidas: usize, rotulo: &str, encima: bool) {
    let (w, h) = (marco.ancho as f32, marco.alto as f32);
    let todo = RectF {
        x: 0.0,
        y: 0.0,
        ancho: w,
        alto: h,
    };
    let fondo = if encima {
        argb(0xFF37_474F)
    } else {
        argb(0xFF26_3238)
    };
    p.limpiar(fondo);
    p.trazar(
        RectF {
            x: 1.0 * s,
            y: 1.0 * s,
            ancho: w - 2.0 * s,
            alto: h - 2.0 * s,
        },
        1.5 * s,
        con_alfa(Color::BLANCO, if encima { 0.75 } else { 0.45 }),
    );
    let numero = format!("+{escondidas}");
    let tam = 18.0 * s;
    let (nw, nh) = p.medir_texto(&numero, tam);
    let m = 16.0 * s;
    p.texto(&numero, m, (h - nh) / 2.0, tam, Color::BLANCO);
    let x = m + nw + 12.0 * s;
    p.texto_ajustado(
        rotulo,
        x,
        (h - 13.0 * s * 1.3) / 2.0,
        13.0 * s,
        (todo.ancho - x - m).max(0.0),
        con_alfa(Color::BLANCO, 0.85),
    );
}

#[allow(clippy::too_many_arguments)] // lo que se pinta en un fotograma
fn pintar(
    p: &Pintor,
    t: &Tarjeta,
    marco: Rect,
    s: f32,
    texto: &str,
    tam: f32,
    visible: f32,
    scroll: f32,
    brillo: f32,
    hecha: bool,
    pospuesta: Option<&str>,
    aviso: Option<&str>,
    cajas: &[RectF],
    botones: &mut Botones<Accion>,
) {
    botones.vaciar();
    let (w, h) = (marco.ancho as f32, marco.alto as f32);
    let todo = RectF {
        x: 0.0,
        y: 0.0,
        ancho: w,
        alto: h,
    };
    let colores = &t.estilo.degradado.0;
    let n = colores.len().max(2) as f32 - 1.0;
    let paradas: Vec<(f32, Color)> = colores
        .iter()
        .enumerate()
        .map(|(i, c)| (i as f32 / n, argb(*c)))
        .collect();
    p.limpiar(argb(colores[0]));
    p.rect_degradado_paradas(todo, (0.0, 0.0), (w, h), &paradas);
    // El fondo de emojis del tema, en rejilla y en baja opacidad: se pintan
    // enteros y se tapan con el mismo degradado casi opaco.
    let paso = 62.0 * s;
    let tam_emo = 24.0 * s;
    let mut k = 0usize;
    let mut fila = 0;
    let mut y = 8.0 * s;
    while y < h {
        let mut x = if fila % 2 == 0 { 6.0 * s } else { paso / 2.0 };
        while x < w {
            let e = t.estilo.emojis[k % t.estilo.emojis.len()];
            p.texto(e, x, y, tam_emo, Color::BLANCO);
            k += 1;
            x += paso;
        }
        y += paso * 0.8;
        fila += 1;
    }
    let tapa: Vec<(f32, Color)> = paradas
        .iter()
        .map(|(i, c)| (*i, con_alfa(*c, 1.0 - t.estilo.opacidad_de_emojis)))
        .collect();
    p.rect_degradado_paradas(todo, (0.0, 0.0), (w, h), &tapa);
    // El borde, que late mientras pide atencion.
    let borde = argb(t.estilo.borde);
    p.trazar(
        RectF {
            x: 1.0 * s,
            y: 1.0 * s,
            ancho: w - 2.0 * s,
            alto: h - 2.0 * s,
        },
        2.0 * s,
        borde,
    );
    if brillo > 0.0 {
        p.trazar(
            RectF {
                x: 2.0 * s,
                y: 2.0 * s,
                ancho: w - 4.0 * s,
                alto: h - 4.0 * s,
            },
            (3.0 + 3.0 * brillo) * s,
            con_alfa(Color::BLANCO, 0.25 + 0.65 * brillo),
        );
    }
    let blanco = argb(t.estilo.tinta);
    let sombra = con_alfa(Color::NEGRO, 0.35);
    let m = MARGEN * s;
    // Arriba: la lista y cuando; a la derecha, la burbuja y cerrar.
    let r_b = BURBUJA * s;
    let c_burbuja = (w - m - r_b + 4.0 * s, m + r_b - 4.0 * s);
    let c_cerrar = (c_burbuja.0 - 2.0 * r_b - 8.0 * s, c_burbuja.1);
    let c_achicar = (c_cerrar.0 - 2.0 * r_b - 4.0 * s, c_burbuja.1);
    let mut arriba = format!("⏰ {} · {}", t.hora, t.cuando);
    if let Some(u) = &t.urgencia {
        let marca = match t.estilo.urgencia {
            estilo::Urgencia::MuyUrgente => "🚨",
            estilo::Urgencia::Urgente => "❗",
            _ => "🌿",
        };
        arriba = format!("{marca} {u} · {arriba}");
    }
    let ancho_arriba = c_achicar.0 - r_b - 8.0 * s - m;
    p.texto_ajustado(
        &t.lista,
        m,
        10.0 * s,
        12.5 * s,
        ancho_arriba,
        con_alfa(blanco, 0.85),
    );
    p.texto_ajustado(&arriba, m, 30.0 * s, 13.0 * s, ancho_arriba, blanco);
    // La burbuja: marca o desmarca la tarea.
    let caja_b = RectF {
        x: c_burbuja.0 - r_b,
        y: c_burbuja.1 - r_b,
        ancho: 2.0 * r_b,
        alto: 2.0 * r_b,
    };
    let encima_b = botones.encima(caja_b);
    let fondo_b = if hecha {
        crate::ventanita::VERDE
    } else {
        con_alfa(Color::BLANCO, if encima_b { 0.38 } else { 0.22 })
    };
    p.circulo(c_burbuja, r_b, fondo_b);
    p.anillo(c_burbuja, r_b, 1.5 * s, con_alfa(Color::BLANCO, 0.8));
    let marca = aviso.unwrap_or(if hecha { "✓" } else { "○" });
    let (mw, mh) = p.medir_texto(marca, 16.0 * s);
    p.texto(
        marca,
        c_burbuja.0 - mw / 2.0,
        c_burbuja.1 - mh / 2.0,
        16.0 * s,
        blanco,
    );
    botones.zona(caja_b, Accion::Burbuja);
    // Cerrar.
    let caja_c = RectF {
        x: c_cerrar.0 - r_b,
        y: c_cerrar.1 - r_b,
        ancho: 2.0 * r_b,
        alto: 2.0 * r_b,
    };
    if botones.encima(caja_c) {
        p.circulo(c_cerrar, r_b, con_alfa(Color::BLANCO, 0.22));
    }
    let (xw, xh) = p.medir_texto("✕", 15.0 * s);
    p.texto(
        "✕",
        c_cerrar.0 - xw / 2.0,
        c_cerrar.1 - xh / 2.0,
        15.0 * s,
        blanco,
    );
    botones.zona(caja_c, Accion::Cerrar);
    // Achicar: a un lado, como burbuja.
    let caja_a = RectF {
        x: c_achicar.0 - r_b,
        y: c_achicar.1 - r_b,
        ancho: 2.0 * r_b,
        alto: 2.0 * r_b,
    };
    if botones.encima(caja_a) {
        p.circulo(c_achicar, r_b, con_alfa(Color::BLANCO, 0.22));
    }
    let l = 6.0 * s;
    p.linea(
        (c_achicar.0 - l, c_achicar.1 + 1.0 * s),
        (c_achicar.0 + l, c_achicar.1 + 1.0 * s),
        2.0 * s,
        blanco,
    );
    botones.zona(caja_a, Accion::Achicar);
    // La pista de la burbuja, cuando se tiene el raton encima.
    if encima_b {
        let pista = if hecha {
            &t.rotulos.descompletar
        } else {
            &t.rotulos.completar
        };
        let (pw, _) = p.medir_texto(pista, 12.0 * s);
        p.texto_con_fondo(
            pista,
            (w - m - pw - 8.0 * s).max(m),
            caja_b.y + caja_b.alto + 4.0 * s,
            12.0 * s,
            blanco,
            con_alfa(Color::NEGRO, 0.55),
        );
    } else if botones.encima(caja_a) {
        let (pw, _) = p.medir_texto(&t.rotulos.achicar, 12.0 * s);
        p.texto_con_fondo(
            &t.rotulos.achicar,
            (c_achicar.0 - pw / 2.0).clamp(m, (w - m - pw).max(m)),
            caja_a.y + caja_a.alto + 4.0 * s,
            12.0 * s,
            blanco,
            con_alfa(Color::NEGRO, 0.55),
        );
    } else if botones.encima(caja_c) {
        let (pw, _) = p.medir_texto(&t.rotulos.cerrar, 12.0 * s);
        p.texto_con_fondo(
            &t.rotulos.cerrar,
            (c_cerrar.0 - pw / 2.0).max(m),
            caja_c.y + caja_c.alto + 4.0 * s,
            12.0 * s,
            blanco,
            con_alfa(Color::NEGRO, 0.55),
        );
    }
    // El texto entero, con sombra; lo que no cabe se desplaza.
    let zona = RectF {
        x: m,
        y: CABECERA * s,
        ancho: w - 2.0 * m,
        alto: visible,
    };
    let ancho_texto = zona.ancho;
    p.con_recorte(zona, |p| {
        let y = zona.y - scroll;
        p.texto_ajustado(
            texto,
            zona.x + 1.0 * s,
            y + 1.2 * s,
            tam,
            ancho_texto,
            sombra,
        );
        p.texto_ajustado(
            texto,
            zona.x,
            y,
            tam,
            ancho_texto,
            if hecha { con_alfa(blanco, 0.7) } else { blanco },
        );
    });
    // La fila de abajo: Posponer, Abrir y Hecha; ya hecha o pospuesta, lo
    // que paso.
    let y0 = CABECERA * s + visible + PIE * s;
    let dicho = if hecha {
        Some(t.rotulos.hecha.as_str())
    } else {
        pospuesta
    };
    if let Some(d) = dicho {
        p.texto_ajustado(
            d,
            m,
            y0 + 6.0 * s,
            13.0 * s,
            w - 2.0 * m,
            con_alfa(blanco, 0.95),
        );
        return;
    }
    let tam = TAM_ACCION * s;
    for (caja, (que, texto)) in cajas.iter().zip(acciones(t)) {
        let caja = RectF {
            x: caja.x + m,
            y: caja.y + y0,
            ..*caja
        };
        let (tw, th) = p.medir_texto(texto, tam);
        let ty = caja.y + (caja.alto - th) / 2.0;
        let Some(que) = que else {
            // El rotulo «Posponer»: solo texto.
            p.texto(texto, caja.x, ty, tam, con_alfa(blanco, 0.85));
            continue;
        };
        let encima = botones.encima(caja);
        let (fondo, tinta) = if que == Accion::Burbuja {
            // «Hecha», la principal: llena.
            (
                con_alfa(Color::BLANCO, if encima { 1.0 } else { 0.92 }),
                Color::NEGRO,
            )
        } else {
            (
                con_alfa(Color::BLANCO, if encima { 0.36 } else { 0.22 }),
                blanco,
            )
        };
        p.rellenar_redondeado(caja, caja.alto / 2.0, fondo);
        p.texto(texto, caja.x + (caja.ancho - tw) / 2.0, ty, tam, tinta);
        botones.zona(caja, que);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_colores_del_estilo_pasan_a_los_del_pintor() {
        let c = argb(0x80FF_0000);
        assert!((c.r - 1.0).abs() < 1e-6 && c.g == 0.0 && c.b == 0.0);
        assert!((c.a - 128.0 / 255.0).abs() < 1e-6);
    }

    #[test]
    fn la_fila_de_abajo_va_en_una_fila_o_en_dos_sin_salirse() {
        // «Posponer», tres tiempos, «Abrir» y «Hecha».
        let anchos = [
            (false, 50.0),
            (true, 30.0),
            (true, 18.0),
            (true, 44.0),
            (true, 32.0),
            (true, 36.0),
        ];
        let (cajas, alto) = colocar_acciones(&anchos, 364.0, 1.0);
        assert_eq!(cajas.len(), 6);
        assert!((alto - ALTO_ACCION).abs() < 0.01, "en una fila: {alto}");
        assert!(
            cajas
                .iter()
                .all(|c| c.x >= 0.0 && c.x + c.ancho <= 364.0 + 0.01)
        );
        // Abrir y Hecha, pegados a la derecha.
        assert!((cajas[5].x + cajas[5].ancho - 364.0).abs() < 0.01);
        assert!(cajas[4].x + cajas[4].ancho < cajas[5].x);
        // Con letra grande (otro idioma, escala 150 %), en dos filas: lo de
        // posponer arriba y Abrir y Hecha abajo a la derecha.
        let (cajas, alto2) = colocar_acciones(&anchos, 364.0, 1.5);
        assert!(alto2 > alto + 1.0, "{alto} → {alto2}");
        assert!(
            cajas
                .iter()
                .all(|c| c.x >= 0.0 && c.x + c.ancho <= 364.0 + 0.01)
        );
        assert!(cajas[5].y > cajas[0].y);
        // Sin posponer (un aviso previo): solo Abrir y Hecha, en una fila.
        let (cajas, alto) = colocar_acciones(&anchos[4..], 364.0, 1.0);
        assert_eq!(cajas.len(), 2);
        assert!((alto - ALTO_ACCION).abs() < 0.01);
    }
}
