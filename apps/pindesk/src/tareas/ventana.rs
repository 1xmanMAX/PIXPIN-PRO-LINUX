//! **La cabecera, la de Android** (11-dic-2026, `TodasLasTareasActivity`):
//! el titulo con su resumen y, a la derecha, la lupa, la campana
//! (Programadas) y el conmutador Kanban · Horario, y la ✕ de la ventana. Sin
//! telefono ni reloj, que Android tampoco tiene a la vista: la hora (y la
//! llamada, tambien «con mi voz» tras grabar con el microfono de la caja)
//! se elige con la pulsacion larga de «Enviar», que en el PC es el clic
//! derecho o Mayus+Intro. La caja de apuntar, como la de Android: el chip
//! del padre en su fila encima, y en la caja el clip, el microfono y
//! «Enviar».
//!
//! **tareas-v4** (5-oct): arriba, la barra comun de Galeria, Lecciones,
//! Tareas y Timeline ([`crate::cabecera`]) con el titulo, el buscador y el
//! conmutador Kanban / Horario (la vista Lista se quito el 25-oct-2026 y la
//! de Tarjetas en rejilla el 29-nov-2026, como en Android a05992b9: quien
//! tenia una de ellas abre en Kanban). En «Kanban» (17-oct-2026) cada lista
//! es una columna ([`super::kanban`]) y cada tarea un cuadrado
//! ([`super::rejilla`]) con su primera foto de fondo, sus emoticonos como
//! estados de WeChat ([`super::emoticonos`]) y, con varias fotos, la pila de
//! bordes detras; arrastrar una a otra columna la pasa a esa lista. En «Horario» (25-oct-2026) la ventana se
//! ensancha y ensena el calendario semanal de las clases
//! ([`crate::horario::panel`], el mismo `horario.md` de las llamadas), con
//! las tareas con hora de la semana como chapitas en su dia; «Horario de
//! clases…» abre esta ventana en esa vista. La vista elegida se recuerda en
//! `tareas-vista.txt`.
//!
//! La ventana de Tareas (tareas-v3): arriba del todo el buscador, debajo la
//! caja para apuntar en el Inbox de «Mensajes guardados», y debajo las
//! tareas, **una tarjeta por tarea**, agrupadas por su lista con un
//! encabezado (la lista · su chat · cuantas quedan): lo pendiente primero y,
//! plegado en «Hechas (N)», lo hecho, atenuado y tachado.
//!
//! Cada tarjeta es como la fila del movil (`DeTareas` de `MiniActivity.kt`)
//! y la del panel del chat, en grande: la casilla, el texto entero en los
//! renglones que haga falta, sus imagenes y cuantos dias lleva. **La casilla
//! es lo unico que tacha**, como alli. Lo que se acaba de tachar se queda
//! unos segundos en su sitio antes de irse a «Hechas»: un clic sin querer se
//! deshace con otro en el mismo sitio.
//!
//! **Buscar** filtra al instante las tareas de todas las listas (ver
//! [`super::tarjetas`]); buscando, cada tarjeta lleva la chapita de su lista
//! y su chat, porque los grupos se mezclan, y lo hecho que coincide se ve.
//!
//! **Quitar y borrar** (el usuario, 4-oct: «añade la opcion de quitar tareas
//! y eliminar grupos de tareas facilmente»): con el raton encima, cada
//! tarjeta ensena su aspa, que la quita al momento (`Tareas.borrar` del
//! movil) con «Deshacer» en el aviso; y cada encabezado, su papelera, que
//! borra la lista entera tras preguntar, por el mismo camino que borrar el
//! mensaje en el chat (asi el movil tambien la quita).
//!
//! **Teclado**: Ctrl+F al buscador; Tab da la vuelta buscador, caja,
//! tarjetas; las flechas pasan de tarjeta en tarjeta, Espacio marca la del
//! foco, Supr la quita (y Ctrl+Z la devuelve mientras dura el aviso) e
//! Intro abre su «Mover a…» (y en la eleccion, las flechas eligen e
//! Intro mueve). Esc va por capas: cierra la eleccion, vacia lo escrito,
//! vacia la busqueda y, por ultimo, cierra la ventana.
//!
//! Una sola ventana, en su propio hilo, como la galeria de capturas. Se pone
//! al dia sola mirando cada segundo la huella de los cuadernos
//! ([`super::firma`]): lo que se tacha en el chat, en el movil o aqui sale
//! en todas partes.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result};
use pindesk_geom::Rect;
use pindesk_proyecto::{grupos_de_tareas, mini};
use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Pintor, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_store::{Catalogo, Idioma, Ubicacion};

use super::rejilla::{self, Recordada, Vista};
use super::{Fila, Lista, kanban, tarjetas};
use crate::caja_dibujo::hex;
use crate::caja_texto::CajaLinea;
use crate::horario::panel::{Panel, Salida, TareaConHora};
use crate::lecciones::ui;
use crate::overlay::Recursos;
use crate::v2::aviso::Aviso;
use crate::v2::color::{con_alfa, mezcla, negro};
use crate::v2::geom::encoger;
use crate::v2::pegar::{self, Pegada};
use crate::v2::{pal, velo};
use crate::ventanita::{Botones, centrado, dentro};
use pindesk_proyecto::programadas::{self, Programada};
use pindesk_ui::tareas_padre::{self, Padre};
use pindesk_ui::tareas_quietas::Quietas;
use pindesk_ui::tarjeta_kanban as tk;

mod programadas_ui;
mod tarjeta;

// Los colores, radios y piezas son los del sistema de diseno v2
// (`crate::v2`), los mismos de la galeria y el timeline. Aqui solo lo que es
// de las tareas.
/// Lo buscado, resaltado en el texto de la tarea.
const RESALTE: Color = Color {
    a: 0.38,
    ..hex(0xB38F00)
};
/// La ficha `[img 01]` de una imagen pegada: la letra del color del tema
/// sobre el mismo aguado, para que se vea que no es texto.
fn ficha_letra() -> Color {
    pal().acento
}
fn ficha_fondo() -> Color {
    con_alfa(pal().acento, 0.24)
}
/// Lado mayor de la vista de una ficha con el raton encima.
const VISTA: f32 = 160.0;

#[cfg(test)]
const VK_RETROCESO: u32 = 0x08;
const VK_TAB: u32 = 0x09;
const VK_ENTRAR: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_ESPACIO: u32 = 0x20;
const VK_FIN: u32 = 0x23;
const VK_INICIO: u32 = 0x24;
const VK_IZQUIERDA: u32 = 0x25;
const VK_ARRIBA: u32 = 0x26;
const VK_DERECHA: u32 = 0x27;
const VK_ABAJO: u32 = 0x28;
const VK_INSERTAR: u32 = 0x2D;
const VK_SUPRIMIR: u32 = 0x2E;
const VK_F: u32 = 0x46;
#[cfg(test)]
const VK_H: u32 = 0x48;
#[cfg(test)]
const VK_K: u32 = 0x4B;
#[cfg(test)]
const VK_L: u32 = 0x4C;
#[cfg(test)]
const VK_T: u32 = 0x54;
const VK_V: u32 = 0x56;
const VK_Z: u32 = 0x5A;
const VK_F2: u32 = 0x71;

/// Dos clics en lo mismo antes de esto son un doble clic (el de la galeria).
const DOBLE_CLIC: Duration = Duration::from_millis(500);

/// El tamano de la ventana, en pixeles logicos.
#[cfg(test)]
const ANCHO_VENTANA: u32 = pindesk_ui::vista_tareas::ANCHO_TAREAS;
const ALTO_VENTANA: u32 = 800;

/// Medidas, en pixeles logicos.
/// El lado de referencia de cada cuadrado (el de la rejilla de antes; ahora
/// la rueda y el alto de las tarjetas), y el hueco entre ellos.
const LADO_CUADRADO: f32 = 200.0;
const HUECO_REJILLA: f32 = 12.0;
/// El ancho de cada columna del tablero Kanban: lo menos (con menos sitio,
/// la siguiente baja a otra banda) y lo mas, y el relleno de dentro.
const COLUMNA_MIN: f32 = 240.0;
const COLUMNA_MAX: f32 = 340.0;
const RELLENO_COLUMNA: f32 = 8.0;
/// Encima de cada bloque de cuadrados: donde asoma la pila de los que
/// llevan varias fotos.
const RESPIRO: f32 = 12.0;
/// Lo que guarda una columna vacia para su «Suelta aquí».
const VACIA: f32 = 56.0;
const CAJA: f32 = 44.0;
const MARGEN: f32 = 16.0;
/// En cuadrados, la rueda baja media fila de la rejilla por muesca: con el
/// paso de la lista se tardaba una eternidad en pasar una fila de 212.
const MEDIA_FILA_REJILLA: f32 = (LADO_CUADRADO + HUECO_REJILLA) / 2.0;
/// El encabezado de una columna: el nombre en dos renglones y el pie
/// (Android `EncabezadoFila`).
const ENCABEZADO: f32 = 70.0;
const LETRA_ENCABEZADO: f32 = 17.0;
const LETRA_ENCABEZADO_PIE: f32 = 12.0;
const PLIEGUE: f32 = 40.0;
const ENTRE_GRUPOS: f32 = 18.0;
/// El objetivo de la casilla (el dibujo, de 24, va en medio).
const CASILLA: f32 = 40.0;
/// El objetivo del boton que quita una tarea, y de la papelera de una lista:
/// el boton de icono del v2.
const ASPA: f32 = crate::v2::BOTON;

/// La ventana abierta (su HWND), -1 mientras nace, 0 sin ventana: una sola
/// a la vez, y pedirla otra vez la trae delante.
static ABIERTA: AtomicIsize = AtomicIsize::new(0);

/// La lista a la que hay que ir al abrir (su `Lista::clave`), si se pidio una:
/// al pulsar una lista de tareas en el chat se abre ESTA ventana en ella, y
/// no un panel distinto (el usuario, 8-oct-2026: «que la interfaz sea
/// unificada»).
/// Una cadena vacia es «abierta desde el boton»: la caja vuelve a apuntar en
/// el Inbox.
static PEDIDA: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub(super) fn abrir_en(
    idioma: Idioma,
    ubicacion: Ubicacion,
    aparato: String,
    lista: Option<String>,
) {
    *PEDIDA.lock().unwrap_or_else(|e| e.into_inner()) = Some(lista.unwrap_or_default());
    lanzar(idioma, ubicacion, aparato);
}

pub(super) fn abrir(idioma: Idioma, ubicacion: Ubicacion, aparato: String) {
    abrir_en(idioma, ubicacion, aparato, None);
}

/// La vista a la que hay que pasar al abrir (o ya abierta), si se pidio una:
/// «Horario de clases…» abre ESTA ventana en el Horario (25-oct-2026).
static VISTA_PEDIDA: std::sync::Mutex<Option<Vista>> = std::sync::Mutex::new(None);

pub(super) fn abrir_horario(idioma: Idioma, ubicacion: Ubicacion, aparato: String) {
    *VISTA_PEDIDA.lock().unwrap_or_else(|e| e.into_inner()) = Some(Vista::Horario);
    lanzar(idioma, ubicacion, aparato);
}

/// Llego algo de otro aparato que puede tocar las tareas: la ventana relee
/// ya, sin esperar a su mirada de cada segundo (ni a que el disco mueva la
/// fecha del cuaderno). Ver [`refrescar`].
static LLEGO: AtomicBool = AtomicBool::new(false);

/// Windows aviso de que algo cambio bajo `proyectos\` (`vigia_carpeta`):
/// la huella de las tareas se mira ya (como mucho una vez por
/// [`MIRAR_COMO_MUCHO`]) y no cada segundo.
static EN_EL_DISCO: AtomicBool = AtomicBool::new(false);

/// Lo minimo entre dos miradas a la huella aunque lleguen avisos seguidos
/// (una vuelta de sincronizar escribe muchos ficheros).
const MIRAR_COMO_MUCHO: Duration = Duration::from_secs(1);
/// **Sin avisos, cada esto** (rendimiento fase 2, 8-nov-2026): lo que cambia
/// otro programa o un disco que no avisa, y la medianoche. Antes la ventana
/// despertaba cada segundo a mirarlo.
const RESPALDO: Duration = Duration::from_secs(30);

/// Lo que se espera sin nada en marcha: hasta el respaldo, hasta el aviso
/// pendiente (sin pasar de [`MIRAR_COMO_MUCHO`] desde la ultima mirada) y,
/// en el Horario, hasta el minuto siguiente (la rayita de ahora). Puro.
fn espera_en_reposo(
    desde_la_mirada: Duration,
    aviso_pendiente: bool,
    hasta_el_minuto: Option<Duration>,
) -> Duration {
    let mut t = RESPALDO.saturating_sub(desde_la_mirada);
    if aviso_pendiente {
        t = t.min(MIRAR_COMO_MUCHO.saturating_sub(desde_la_mirada));
    }
    if let Some(m) = hasta_el_minuto {
        t = t.min(m);
    }
    t.max(Duration::from_millis(1))
}

/// Se volvio a pedir la ventana estando abierta (el boton, el atajo, una
/// lista pulsada en el chat): es volver a Tareas, y lo tachado mientras se
/// estaba fuera ya no se queda arriba (`Estado::quietas`).
static VOLVER: AtomicBool = AtomicBool::new(false);

/// **Releer al momento** lo llegado de otro aparato (lo llama la
/// sincronizacion cada vez que escribe, de los dos lados). Sin ventana
/// abierta solo queda la marca, que se borra al abrir.
pub(super) fn refrescar() {
    LLEGO.store(true, Ordering::SeqCst);
    let ya = ABIERTA.load(Ordering::SeqCst);
    if ya > 0 {
        pindesk_shell::overlay::despertar(ya);
    }
}

fn lanzar(idioma: Idioma, ubicacion: Ubicacion, aparato: String) {
    let ya = ABIERTA.load(Ordering::SeqCst);
    if ya > 0 {
        VOLVER.store(true, Ordering::SeqCst);
        VentanaOverlay::restaurar_de_hwnd(windows::Win32::Foundation::HWND(ya as *mut _));
        pindesk_shell::overlay::despertar(ya);
        return;
    }
    if ya < 0 {
        return;
    }
    ABIERTA.store(-1, Ordering::SeqCst);
    let lanzado = std::thread::Builder::new()
        .name("tareas".into())
        .spawn(move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let textos = Catalogo::nuevo(idioma);
            let hecho = crate::dispositivo_perdido::con_recursos("tareas", |r| {
                bucle(r, &textos, idioma, &ubicacion, &aparato)
            });
            if let Err(e) = hecho {
                tracing::warn!(?e, "no se pudo abrir la ventana de tareas");
            }
            ABIERTA.store(0, Ordering::SeqCst);
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el hilo de las tareas");
        ABIERTA.store(0, Ordering::SeqCst);
    }
}

// ------------------------------------------------------------ la caja

/// **La caja de una linea para apuntar.** Es la caja comun de la app
/// (`caja_texto::CajaLinea`, regla del usuario: un solo componente con
/// variables), asi que tiene todo lo de una caja de Windows: Ctrl+Retroceso
/// y Ctrl+Supr, Ctrl+flechas, elegir con Mayusculas y con el raton
/// (arrastrar, doble clic), deshacer, copiar y pegar, y la rayita donde se
/// escribe. Aqui queda solo lo suyo: las fichas de las imagenes.
///
/// **Ctrl+V con una imagen** (un mapa de bits, o un fichero de imagen
/// copiado en el Explorador) mete en el cursor una ficha `[img 01]`, como
/// pegar una imagen en la terminal de Claude Code: se pinta como una chapa
/// de otro color (`CajaLinea::pintar_con_fichas`), Retroceso a su lado la
/// borra entera, las flechas la saltan (`CajaLinea::tecla_con_piezas`) y con
/// el raton encima ensena la imagen. Las imagenes se quedan aqui (las pegadas
/// como mapa, en un PNG temporal) hasta Intro, que las copia al chat del
/// Inbox (`tareas::apuntar_con`); la ficha que se borro del texto se lleva
/// su imagen (y Ctrl+Z la devuelve con ella).
#[derive(Debug, Clone)]
struct Campo {
    /// Lo escrito, con su rayita, su deshacer y su raton. Quieta: esta
    /// ventana no repinta sola.
    caja: CajaLinea,
    /// Las imagenes pegadas (`v2::pegar`, con su huella: una imagen, un
    /// nombre), cada una con el numero de su ficha.
    pegadas: Vec<(u32, Pegada)>,
    /// Lo que hay que decir despues de una tecla (la clave del aviso): un
    /// Ctrl+V con algo que no se puede pegar.
    aviso: Option<&'static str>,
    /// La ficha que va en el aviso (`$ficha`): la de una imagen que ya estaba.
    aviso_ficha: Option<String>,
    /// **Lo que va pegado y no es una imagen** (Android 0.280, el clip y el
    /// microfono que graba): la grabacion del dictado y los archivos
    /// elegidos, que se ven como chapas en la caja hasta Intro. Cada uno con
    /// si es un temporal nuestro (la grabacion), que se borra al soltarlo.
    adjuntos: Vec<(PathBuf, bool)>,
}

impl Default for Campo {
    fn default() -> Self {
        Campo {
            caja: CajaLinea::nueva().sin_parpadeo(),
            pegadas: Vec::new(),
            aviso: None,
            aviso_ficha: None,
            adjuntos: Vec::new(),
        }
    }
}

/// Donde van los PNG de los mapas de bits pegados, hasta Intro.
fn carpeta_de_pegadas() -> PathBuf {
    std::env::temp_dir().join("pixpin-tareas")
}

impl Campo {
    fn texto(&self) -> &str {
        self.caja.texto()
    }

    fn vaciar(&mut self) {
        self.caja.vaciar();
        for (_, p) in self.pegadas.drain(..) {
            p.soltar();
        }
        for k in (0..self.adjuntos.len()).rev() {
            self.quitar_adjunto(k);
        }
    }

    /// Suelta el adjunto `k` (su ✕): la grabacion temporal se borra.
    fn quitar_adjunto(&mut self, k: usize) {
        if k < self.adjuntos.len() {
            let (ruta, temporal) = self.adjuntos.remove(k);
            if temporal {
                let _ = std::fs::remove_file(ruta);
            }
        }
    }

    /// Si va con una grabacion (y puede llamar «con mi voz»).
    fn tiene_grabacion(&self) -> bool {
        self.adjuntos.iter().any(|(r, _)| {
            pindesk_proyecto::adjuntos_de_tarea::tipo(&r.to_string_lossy())
                == pindesk_proyecto::adjuntos_de_tarea::Tipo::Audio
        })
    }

    /// **Lo elegido con el clip**: las imagenes, como fichas en el texto
    /// (como pegarlas); lo demas, como adjunto.
    fn adjuntar(&mut self, rutas: Vec<PathBuf>) {
        let (imagenes, otros): (Vec<PathBuf>, Vec<PathBuf>) =
            rutas.into_iter().partition(|r| crate::tareas::es_imagen(r));
        self.elegidas(imagenes);
        for r in otros {
            if !self.adjuntos.iter().any(|(a, _)| *a == r) {
                self.adjuntos.push((r, false));
            }
        }
    }

    /// Las imagenes y los adjuntos que van con la tarea, numerados (los
    /// adjuntos tras la ultima imagen), y el texto con las fichas de los
    /// adjuntos delante de la hora `⏰` (como `AdjuntosDeTarea.enApuntada`).
    fn con_adjuntos(&self, texto: &str) -> (String, Vec<(u32, PathBuf)>) {
        let mut v = self.imagenes();
        if self.adjuntos.is_empty() {
            return (texto.to_string(), v);
        }
        let mut n = self.pegadas.iter().map(|(n, _)| *n).max().unwrap_or(0);
        let hora = crate::tareas::hora_de_tarea(texto);
        let mut t = crate::tareas::sin_hora(texto).trim_end().to_string();
        for (r, _) in &self.adjuntos {
            n += 1;
            if !t.is_empty() {
                t.push(' ');
            }
            t.push_str(&mini::ficha_de_imagen(n));
            v.push((n, r.clone()));
        }
        if let Some(h) = hora {
            t = crate::tareas::con_hora(&t, h);
        }
        (t, v)
    }

    /// Pone `t` como si se acabara de abrir la caja (corregir una tarea).
    fn poner(&mut self, t: &str) {
        self.vaciar();
        self.caja.poner_texto(t);
    }

    /// Cambia lo escrito sin soltar las imagenes pegadas («Enviar» con
    /// aviso reescribe la marca `⏰`; el dictado añade lo dicho); la rayita,
    /// al final.
    fn cambiar_texto(&mut self, t: &str) {
        self.caja.poner_texto(t);
        self.caja.al_final();
    }

    /// Donde esta cada ficha de una imagen pegada que sigue en el texto (la
    /// primera vez que sale), ordenadas, con su numero y su imagen.
    fn fichas(&self) -> Vec<(std::ops::Range<usize>, u32, &Pegada)> {
        let texto = self.caja.texto();
        let mut v: Vec<_> = self
            .pegadas
            .iter()
            .filter_map(|(n, p)| {
                let f = mini::ficha_de_imagen(*n);
                texto.find(&f).map(|i| (i..i + f.len(), *n, p))
            })
            .collect();
        v.sort_by_key(|(r, _, _)| r.start);
        v
    }

    /// Solo donde estan las fichas: las piezas enteras de la caja.
    fn piezas(&self) -> Vec<std::ops::Range<usize>> {
        self.fichas().into_iter().map(|(r, _, _)| r).collect()
    }

    /// Las imagenes que van con la tarea: las que aun tienen su ficha.
    fn imagenes(&self) -> Vec<(u32, PathBuf)> {
        self.fichas()
            .into_iter()
            .map(|(_, n, p)| (n, p.ruta.clone()))
            .collect()
    }

    /// Lo que dice el aviso de la tarea apuntada: el texto sin las fichas.
    fn lo_que_se_lee(&self) -> String {
        let mut s = self.caja.texto().to_string();
        for (r, _, _) in self.fichas().into_iter().rev() {
            s.replace_range(r, " ");
        }
        let s = mini::saneado(&s);
        match self.fichas().first() {
            Some((_, n, _)) if s.is_empty() => mini::ficha_de_imagen(*n),
            _ => s,
        }
    }

    /// Mete la ficha de una imagen en el cursor, separada por blancos de lo
    /// que tenga alrededor.
    fn meter_imagen(&mut self, pegada: Pegada) {
        let numero = self.pegadas.iter().map(|(n, _)| *n).max().unwrap_or(0) + 1;
        let mut ficha = String::new();
        let pos = self.caja.pos();
        let elegido = self.caja.seleccionado().is_some();
        if !elegido
            && self.caja.texto()[..pos]
                .chars()
                .next_back()
                .is_some_and(|c| !c.is_whitespace())
        {
            ficha.push(' ');
        }
        ficha.push_str(&mini::ficha_de_imagen(numero));
        ficha.push(' ');
        self.caja.pegar_texto(&ficha);
        self.pegadas.push((numero, pegada));
    }

    /// **Una imagen, un nombre**: la ficha que sigue en el texto con una
    /// imagen de esa huella. Pegarla otra vez no mete nada; se avisa.
    fn ya_pegada(&mut self, huella: u64) -> bool {
        let Some(numero) = self
            .fichas()
            .into_iter()
            .find(|(_, _, p)| p.huella == huella)
            .map(|(_, n, _)| n)
        else {
            return false;
        };
        self.aviso = Some("tareas-pegar-repetida");
        self.aviso_ficha = Some(mini::ficha_de_imagen(numero));
        true
    }

    /// Mete las imagenes leidas del portapapeles o elegidas en el Explorador
    /// (las repetidas no: se avisa y su PNG temporal se borra).
    fn meter_imagenes(&mut self, nuevas: Vec<Pegada>) {
        for p in nuevas {
            if self.ya_pegada(p.huella) {
                p.soltar();
            } else {
                self.meter_imagen(p);
            }
        }
    }

    /// Lo que hace Ctrl+V con lo que haya en el portapapeles: el texto se
    /// escribe; las imagenes las lee `v2::pegar`, como en el timeline.
    fn pegar(&mut self, contenido: Option<pindesk_codec::ContenidoPortapapeles>) {
        use pindesk_codec::ContenidoPortapapeles as C;
        match contenido {
            Some(C::Texto(t)) => self.escribir(&t),
            Some(c @ (C::Imagen(_) | C::Rutas(_))) => {
                // Un mapa vacio no es nada que avisar: no habia imagen.
                let vacio = matches!(&c, C::Imagen(img) if img.ancho == 0 || img.alto == 0);
                let nuevas = pegar::pegadas_de(Some(c), &carpeta_de_pegadas());
                if nuevas.is_empty() && !vacio {
                    self.aviso = Some("tareas-pegar-no-imagen");
                }
                self.meter_imagenes(nuevas);
            }
            _ => {}
        }
    }

    /// Las imagenes elegidas con el icono de imagen de la caja: como si se
    /// hubieran copiado en el Explorador y pegado.
    fn elegidas(&mut self, rutas: Vec<PathBuf>) {
        if rutas.is_empty() {
            return;
        }
        self.pegar(Some(pindesk_codec::ContenidoPortapapeles::Rutas(rutas)));
    }

    /// Escribe `s` donde esta la rayita (sobre lo elegido). Una tarea es una
    /// linea: lo pegado con saltos se junta.
    fn escribir(&mut self, s: &str) {
        self.caja.pegar_texto(s);
    }

    /// Una letra escrita (`WM_CHAR`). Las de control llegan por [`tecla`].
    fn letra(&mut self, c: char) -> bool {
        self.caja.caracter(c)
    }

    /// Atiende una tecla. Devuelve si era suya. Pegar (Ctrl+V y
    /// Mayus+Insertar) es de aqui, porque puede traer imagenes; lo demas lo
    /// hace la caja comun, con las fichas como piezas enteras.
    fn tecla(&mut self, vk: u32, ctrl: bool, shift: bool) -> bool {
        if (vk == VK_V && ctrl && !shift) || (vk == VK_INSERTAR && shift && !ctrl) {
            self.pegar(pindesk_codec::portapapeles::leer());
            return true;
        }
        let piezas = self.piezas();
        self.caja
            .tecla_con_piezas(
                vk,
                shift,
                ctrl,
                &mut crate::caja_texto::PortapapelesWindows,
                &piezas,
            )
            .atendida()
    }

    /// Boton pulsado en `l` (coordenadas de la ventana). Devuelve si cayo en
    /// lo escrito: la rayita va alli (nunca en medio de una ficha).
    fn pulsar(&mut self, l: pindesk_geom::Punto, shift: bool) -> bool {
        if !self.caja.pulsar(l, shift, Instant::now()) {
            return false;
        }
        let piezas = self.piezas();
        self.caja.fuera_de_piezas(&piezas);
        true
    }
}

// --------------------------------------------------------------- la ventana

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Accion {
    Mover,
    Cerrar,
    /// Lo que no hace nada: el fondo, y la caja del aviso fuera de su boton.
    #[default]
    Fondo,
    Apuntar,
    /// Pulsar el buscador: el foco a el.
    EnfocarBuscar,
    /// Pulsar la caja de apuntar: el foco a ella.
    EnfocarApuntar,
    /// La ✕ del buscador (o el boton del estado vacio de la busqueda).
    VaciarBusqueda,
    /// Pulsar una tarjeta fuera de sus botones: el foco a ella.
    Enfocar(usize, usize),
    /// La casilla de la tarea `.1` (su `Fila::indice`, que es tambien su
    /// sitio en `Lista::filas`) de la lista `.0`.
    Marcar(usize, usize),
    /// Abrir o cerrar las hechas de la lista `.0`.
    Plegar(usize),
    /// «Mover a…» de la tarea `.1` del Inbox (lista `.0`): abre la eleccion
    /// del grupo.
    Repartir(usize, usize),
    /// El grupo `.0` de `Estado::destinos`, elegido para la tarea que se
    /// reparte.
    Destino(usize),
    /// Cerrar la eleccion del grupo sin mover nada.
    SoltarMenu,
    /// La imagen `.2` de la tarea `.1` de la lista `.0`: pinearla, como
    /// «Pinear» del chat.
    Imagen(usize, usize, usize),
    /// El aspa de la tarea `.1` de la lista `.0` (o Supr con su foco):
    /// quitarla, al momento y con «Deshacer» en el aviso.
    Quitar(usize, usize),
    /// La papelera del encabezado de la lista `.0`: borrarla entera, tras
    /// preguntar.
    BorrarLista(usize),
    /// Compartir la lista `.0` entera (8-oct-2026): la hoja de compartir de
    /// toda la app, con PDF, texto, HTML...
    CompartirLista(usize),
    /// «Deshacer» del aviso (o Ctrl+Z): devolver la ultima tarea quitada.
    Deshacer,
    /// El conmutador de la barra de arriba: tarjetas, tablero u horario.
    Vista(Vista),
    /// En el Horario, el boton «Domingo» de la barra: ensenarlo o no.
    HorarioDomingo,
    /// En el Horario, «Como texto»: el `horario.md` en el editor de notas.
    HorarioComoTexto,
    /// El icono de imagen de la caja de apuntar: elegir imagenes en el
    /// Explorador (lo mismo que pegarlas con Ctrl+V).
    ElegirImagen,
    /// La chapa «+N» de un cuadrado, o «Pinear imagenes» del menu: todas
    /// las imagenes de la tarea `.1` de la lista `.0` a la pantalla.
    PinearTodas(usize, usize),
    /// La chapita `.2` (urgencia o etiqueta) de la tarea `.1` de la lista
    /// `.0`: buscar las tareas que la llevan.
    BuscarChapa(usize, usize, usize),
    /// Corregir el texto de la tarea `.1` de la lista `.0` (doble clic en
    /// su texto, F2 o «Editar» del menu): pasa a la caja de apuntar.
    Editar(usize, usize),
    /// «Copiar texto» del menu: el texto de la tarea al portapapeles.
    CopiarTexto(usize, usize),
    /// «Recordarmelo» de la tarea `.1` de la lista `.0`, a la hora local
    /// `.2` (8-oct-2026): la marca `⏰` va en su texto (`tareas::RELOJ`).
    Recordar(usize, usize, i64),
    /// Quitarle la hora a la tarea.
    OlvidarHora(usize, usize),
    /// **Su nivel de aviso** (Android `e1d5905a`): la tarea `.1` de la lista
    /// `.0` avisa con el nivel `.2` (1 tarjeta, 2 llamada, 3 escalonado).
    Nivel(usize, usize, u8),
    /// «Elegir día y hora…» de la tarea `.1` de la lista `.0` (Android
    /// 0.242): la hoja de elegir dia y hora (`crate::hoja_fecha`) y, si se
    /// elige, lo mismo que [`Accion::Recordar`].
    ElegirHora(usize, usize),
    /// «Fijar como pin» (17-oct-2026): la tarea a un pin pequeño con su
    /// titulo y la nota de por que no se esta haciendo.
    FijarPin(usize, usize),
    /// La ✕ del chip de la tarea elegida como padre (Android `9605801d`):
    /// la caja vuelve a apuntar tareas.
    SoltarPadre,
    /// El «＋» del encabezado de la lista `.0` (1-nov-2026): lo que se
    /// apunte en la caja va a ella.
    ApuntarEn(usize),
    /// **Subtareas** (Android `46c5bec7`): la casilla de la subtarea `.2`
    /// (su sitio en `Fila::subtareas`) de la tarea `.1` de la lista `.0`.
    MarcarSub(usize, usize, usize),
    /// El renglon de esa subtarea: el clic da el foco a su tarea y el boton
    /// derecho abre su menu.
    Sub(usize, usize, usize),
    /// «Añadir subtarea» dentro de la tarea `.1` (`.2` = `None`) o de su
    /// subtarea `.2`: la caja de apuntar pasa a apuntar ahi.
    NuevaSub(usize, usize, Option<usize>),
    /// Subir o bajar la subtarea entre sus hermanas, o quitarla.
    SubirSub(usize, usize, usize),
    BajarSub(usize, usize, usize),
    QuitarSub(usize, usize, usize),
    /// El microfono de la caja: dictar la tarea (un clic empieza, otro
    /// para), como el «dictado» de la entrada unica del movil.
    Dictar,
    /// La campana de la barra: la pantalla Programadas, lo que va a sonar.
    Recordatorios,
    /// La flecha ← de Programadas (o Esc): de vuelta al tablero.
    VolverDeProgramadas,
    /// La fila `.0` de Programadas (de arriba abajo): abrir su tarea en su
    /// tarjeta.
    ProgAbrir(usize),
    /// El reloj de esa fila: cambiarle la hora y como avisa.
    ProgHora(usize),
    /// El reloj tachado de esa fila: quitarle el aviso.
    ProgQuitarAviso(usize),
    /// La ✕ del aviso `.0` que no es una tarea (nota de voz o mensaje).
    ProgQuitarOtro(usize),
    /// **El «⋮» de una tarjeta** (Android): su menu, el mismo del boton
    /// derecho.
    Mas(usize, usize),
    /// El «⋮» de la subtarea `.2`: su menu.
    MasSub(usize, usize, usize),
    /// La fila de progreso de las subtareas de la tarea `.1`: plegarlas o
    /// desplegarlas (Android las tiene plegadas de serie).
    PlegarSubs(usize, usize),
    /// La chapa de como avisa la tarea (o «Nivel de aviso…» del menu):
    /// elegir otro nivel.
    NivelDe(usize, usize),
    /// La lupa de la barra (Android, «una sola entrada»): la busqueda ocupa
    /// el sitio de la caja de apuntar; otra vez, la cierra.
    Lupa,
    /// «Llamarme…» del menu: el dia y la hora, y que a esa hora llame.
    Llamarme(usize, usize),
    /// La ✕ del adjunto `.0` de la caja (Android 0.280, el clip): soltarlo.
    QuitarAdjunto(usize),
    /// **«＋ Nuevo grupo»** al final del tablero (Android 0.280): nombre y
    /// uso, y una lista vacia en «Mensajes guardados».
    NuevoGrupo,
    /// **«Archivados: N»** al final del tablero: la lista para recuperarlos.
    Archivados,
    /// El «⋮» del encabezado de la lista `.0` (o su boton derecho): el uso
    /// del grupo y «Archivar ahora».
    MenuGrupo(usize),
    /// «Deshacer» del aviso de un grupo terminado y archivado.
    DeshacerArchivo,
}

/// Una tarjeta pulsada en el tablero Kanban: hasta que el raton se aleja
/// es un clic; luego, un arrastre que se suelta en otra columna.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Agarre {
    lista: usize,
    fila: usize,
    /// Donde se pulso, en la ventana.
    desde: (f32, f32),
    arrastrando: bool,
}

/// La ultima tarea quitada, para «Deshacer»: de que lista era, en que sitio
/// estaba y como estaba escrita (con su fecha y su estado), con sus
/// subtareas detras (su bloque, Android `46c5bec7`).
#[derive(Debug, Clone)]
struct Quitada {
    proyecto: String,
    codigo: String,
    indice: usize,
    bloque: Vec<mini::Tarea>,
}

/// La tarea de una accion, si es de una tarea: lo que hay bajo el raton
/// cuando se pulsa el boton derecho (su menu es el de esa tarea).
fn tarea_de(a: Accion) -> Option<(usize, usize)> {
    match a {
        Accion::Enfocar(l, f)
        | Accion::Marcar(l, f)
        | Accion::Repartir(l, f)
        | Accion::Imagen(l, f, _)
        | Accion::Quitar(l, f)
        | Accion::PinearTodas(l, f)
        | Accion::BuscarChapa(l, f, _)
        | Accion::Editar(l, f)
        | Accion::CopiarTexto(l, f)
        | Accion::Recordar(l, f, _)
        | Accion::ElegirHora(l, f)
        | Accion::Nivel(l, f, _)
        | Accion::OlvidarHora(l, f)
        | Accion::MarcarSub(l, f, _)
        | Accion::Sub(l, f, _)
        | Accion::MasSub(l, f, _)
        | Accion::NuevaSub(l, f, _)
        | Accion::Mas(l, f)
        | Accion::PlegarSubs(l, f)
        | Accion::NivelDe(l, f)
        | Accion::Llamarme(l, f) => Some((l, f)),
        _ => None,
    }
}

/// La subtarea de una accion, si es de una subtarea: con el boton derecho
/// encima se abre su menu y no el de su tarea.
fn sub_de_accion(a: Accion) -> Option<(usize, usize, usize)> {
    match a {
        Accion::MarcarSub(l, f, k) | Accion::Sub(l, f, k) | Accion::MasSub(l, f, k) => {
            Some((l, f, k))
        }
        _ => None,
    }
}

/// Lo que hace un **doble clic** en una tarea fuera de sus botones (el
/// primer clic ya le dio el foco): corregir el texto. Sus imagenes se pinean
/// con un clic en su miniatura. Lo que no es una tarea se queda como estaba.
fn al_doble_clic(a: Accion) -> Accion {
    match a {
        Accion::Enfocar(l, f) => Accion::Editar(l, f),
        otra => otra,
    }
}

/// Las entradas del **menu «⋮»** de una tarea (y del boton derecho), con su
/// atajo tras un tabulador (como el de la galeria) y la accion de cada una.
/// Primero las de Android, en su orden (`pindesk_ui::tarjeta_kanban::menu`:
/// Añadir subtarea, Mover a…, Recordar…/Otra hora…, Llamarme…/Nivel de
/// aviso…, No recordar), luego lo que el PC ya tenia (marcar, corregir,
/// copiar, pinear las imagenes, el pin pequeño) y al final Quitar. Lo que no
/// se puede hacer no se ofrece.
fn menu_de_tarea(
    li: usize,
    fi: usize,
    hecha: bool,
    imagenes: usize,
    con_hora: bool,
    textos: &Catalogo,
) -> Vec<(u32, String, Accion)> {
    use pindesk_ui::tarjeta_kanban::Entrada;
    let mut v = Vec::new();
    let mut quitar = None;
    for (k, entrada) in pindesk_ui::tarjeta_kanban::menu(hecha, con_hora)
        .into_iter()
        .enumerate()
    {
        let id = 40 + k as u32;
        let (texto, accion) = match entrada {
            Entrada::AnadirSubtarea => (
                textos.t("tareas-sub-anadir"),
                Accion::NuevaSub(li, fi, None),
            ),
            Entrada::MoverA => (
                format!("{}\tIntro", textos.t("tareas-mover")),
                Accion::Repartir(li, fi),
            ),
            Entrada::Recordar => (textos.t("tareas6-recordar"), Accion::ElegirHora(li, fi)),
            Entrada::OtraHora => (textos.t("tareas6-otra-hora"), Accion::ElegirHora(li, fi)),
            Entrada::Llamarme => (textos.t("tareas6-llamarme"), Accion::Llamarme(li, fi)),
            Entrada::ComoAvisa => (textos.t("tareas6-nivel"), Accion::NivelDe(li, fi)),
            Entrada::NoRecordar => (textos.t("tareas6-no-recordar"), Accion::OlvidarHora(li, fi)),
            Entrada::Quitar => {
                quitar = Some((
                    6,
                    format!("{}\tSupr", textos.t("tareas5-quitar")),
                    Accion::Quitar(li, fi),
                ));
                continue;
            }
        };
        v.push((id, texto, accion));
    }
    v.push((
        1,
        format!(
            "{}\tEspacio",
            textos.t(if hecha {
                "tareas5-desmarcar"
            } else {
                "tareas5-marcar"
            })
        ),
        Accion::Marcar(li, fi),
    ));
    v.push((
        2,
        format!("{}\tF2", textos.t("tareas5-editar")),
        Accion::Editar(li, fi),
    ));
    v.push((
        4,
        textos.t("tareas5-copiar-texto"),
        Accion::CopiarTexto(li, fi),
    ));
    if imagenes > 0 {
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("n", imagenes as i64);
        v.push((
            5,
            textos.t_args("tareas5-pinear-imagenes", &args),
            Accion::PinearTodas(li, fi),
        ));
    }
    // El pin pequeño de la tarea, que solo ensena su titulo (17-oct-2026).
    if !hecha {
        v.push((21, textos.t("tareas-fijar-pin"), Accion::FijarPin(li, fi)));
    }
    v.extend(quitar);
    v
}

/// Donde va lo que se teclea.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Foco {
    Buscar,
    /// La caja de apuntar: el foco al abrir, como siempre.
    Apuntar,
    /// La tarjeta de la tarea `.1` de la lista `.0`: Espacio la marca, Intro
    /// abre «Mover a…».
    Tarjeta(usize, usize),
}

struct Estado {
    /// Las listas que se ensenan: las que tienen alguna tarea, el Inbox el
    /// primero.
    listas: Vec<Lista>,
    /// Los chats (por su `id`) que son compartidos: sus listas llevan la
    /// insignia verde de las dos personas, como en la lista de chats.
    compartidos: HashSet<String>,
    /// Quien apunto cada lista de un chat compartido, si fue otra persona
    /// (por la clave de la lista, `tareas::autor`): su inicial y su color van
    /// detras de la insignia, como encima de sus burbujas en el chat.
    autores: HashMap<String, String>,
    /// Adonde se puede mover lo del Inbox: todas las demas listas, tambien
    /// las vacias.
    destinos: Vec<Lista>,
    /// La tarea del Inbox que se esta repartiendo (lista y `Fila::indice`),
    /// con la eleccion del grupo abierta encima.
    repartiendo: Option<(usize, usize)>,
    /// El renglon de la eleccion del grupo que eligen las flechas.
    destino_elegido: usize,
    /// Los chats que se miraron, para la huella.
    proyectos: Vec<String>,
    firma: Vec<Option<(SystemTime, u64)>>,
    campo: Campo,
    /// Lo que se busca (una linea; Ctrl+V solo pega texto).
    buscar: ui::Campo,
    foco: Foco,
    /// Las listas con las hechas a la vista (por su clave). Empiezan todas
    /// plegadas; buscando se abren todas, para ver lo encontrado.
    abiertas: HashSet<String>,
    /// Lo que no se mueve bajo el raton mientras se mira (1-nov-2026): lo
    /// recien tachado se queda arriba, tachado, y el orden que se ve no
    /// cambia hasta salir de Tareas (cerrar, minimizar, volver a pedirla,
    /// otra vista u otra busqueda). Ver `pindesk_ui::tareas_quietas`.
    quietas: Quietas,
    hoy: pindesk_proyecto::mini::Fecha,
    scroll: f32,
    alto_contenido: f32,
    /// Lo colocado en el ultimo fotograma (desde lo alto del contenido): por
    /// donde van las flechas y que hay bajo el raton.
    colocadas: Vec<tarjetas::Colocada>,
    /// La pieza bajo el raton en el ultimo fotograma.
    encima: Option<tarjetas::Pieza>,
    /// Con que se busco esa pieza (el area desplazable, lo alto de la barra
    /// y el margen del ultimo fotograma): mover el raton la vuelve a buscar
    /// sin pintar, para saber si hay que repintar ([`pieza_bajo`]).
    geo_encima: Option<(RectF, f32, f32)>,
    /// La chapita de Jev bajo el raton y su porque: su pista va encima de
    /// todo, al final del fotograma.
    pista_de_jev: Option<(RectF, String)>,
    /// Desplazar en el proximo fotograma lo justo para ver la tarjeta con
    /// el foco (se movio con las flechas).
    seguir_foco: bool,
    botones: Botones<Accion>,
    /// El aviso de abajo (`v2::aviso`, el mismo de la galeria y el
    /// timeline); con una tarea recien quitada lleva su «Deshacer».
    aviso: Option<Aviso<Accion>>,
    /// Arrastrando la ventana por su cabecera: donde se pulso, en pantalla,
    /// y donde estaba la ventana entonces.
    moviendo: Option<(pindesk_geom::Punto, Rect)>,
    /// Donde esta en este equipo cada imagen de una tarea, por su chat y su
    /// enlace. `None` es «aun no llego»: se vuelve a mirar al releer.
    rutas: HashMap<(String, String), Option<PathBuf>>,
    /// Las miniaturas de las imagenes (de las tareas y de lo pegado).
    minis: crate::miniaturas::Miniaturas,
    /// Donde quedo pintada cada ficha de la caja, y su imagen: con el raton
    /// encima se ensena.
    fichas_pintadas: Vec<(RectF, PathBuf)>,
    /// La tarea recien quitada, mientras su aviso ofrece «Deshacer».
    deshacer: Option<Quitada>,
    /// La ventana, duena del cuadro que pregunta antes de borrar una lista.
    hwnd: Option<windows::Win32::Foundation::HWND>,
    /// Kanban u Horario: la elegida se recuerda en
    /// `tareas-vista.txt`.
    vista: Vista,
    /// El calendario semanal de la vista Horario, leido al entrar en ella
    /// la primera vez.
    horario: Option<Panel>,
    /// Las tareas con hora que se pasaron al horario (lista y `Fila::indice`),
    /// en el orden de sus chapitas.
    con_hora: Vec<(usize, usize)>,
    idioma: Idioma,
    /// En la vista de cuadrados, la caja de cada pieza del ultimo fotograma
    /// (desde el borde y lo alto del contenido): con ellas se pinta, se
    /// acierta el clic y se mueven las flechas. En la lista, vacia.
    celdas: Vec<rejilla::Celda>,
    /// En el tablero Kanban, cada columna (su lista y su caja, desde el
    /// borde y lo alto del contenido): donde se suelta una tarjeta.
    columnas: Vec<kanban::Columna>,
    /// La tarjeta pulsada en el tablero (lista, `Fila::indice`), donde se
    /// pulso y si ya es un arrastre (el raton se fue mas de
    /// `kanban::UMBRAL_ARRASTRE`).
    agarre: Option<Agarre>,
    /// La tarea que se esta corrigiendo en la caja de apuntar (como se
    /// leyo: al guardar se comprueba que sigue igual), o `None` si la caja
    /// apunta una nueva.
    corrigiendo: Option<(Lista, Fila)>,
    /// El ultimo clic y cuando: dos en lo mismo seguidos son un doble clic.
    ultimo_clic: Option<(Accion, Instant)>,
    /// La lista a la que llevar la vista en el proximo fotograma (ver
    /// [`PEDIDA`]).
    ir_a_lista: Option<String>,
    /// Abierta desde una lista del chat, lo apuntado va a ESA lista (como en
    /// el panel del chat que sustituye); desde el boton, al Inbox.
    apuntar_en: Option<Lista>,
    /// La asignatura elegida en el desplegable de la caja (18-oct-2026): lo
    /// apuntado va a su lista del chat «Asignaturas» (`horario::asignaturas`).
    asignatura: Option<String>,
    /// El nivel de aviso elegido para la tarea nueva en la hoja de «Enviar»
    /// con aviso (Android `e1d5905a`); sin elegir, el de Ajustes.
    nivel_nuevo: Option<pindesk_frase::avisos::Nivel>,
    /// La tarea (o subtarea) dentro de la que la caja apunta una subtarea
    /// (Android `46c5bec7`), o `None` si apunta tareas.
    sub_de: Option<SubDe>,
    /// El dictado de la caja (`lecciones::dictar`).
    dictado: crate::lecciones::dictar::Dictado,
    /// Las tareas con las subtareas desplegadas (su lista y lo que dice):
    /// como en Android, plegadas de serie tras su fila de progreso.
    subs_abiertas: HashSet<(String, String)>,
    /// Los niveles de aviso elegidos a mano, leidos al releer: la chapa de
    /// como avisa de cada tarjeta.
    niveles: pindesk_frase::avisos::Niveles,
    /// La tarea a la que se fue desde Programadas o el Horario (su lista y lo
    /// que dice) y desde cuando: un filo de su color un momento.
    resaltada: Option<(String, String, Instant)>,
    /// La lupa abierta: la busqueda ocupa el sitio de la caja de apuntar
    /// (Android, «una sola entrada»).
    lupa: bool,
    /// **Los grupos de un solo uso y los archivados** (Android 0.280,
    /// `pindesk_proyecto::grupos_de_tareas`), leidos al releer.
    grupos: grupos_de_tareas::Estado,
    /// Las listas archivadas, que no salen en el tablero, en «Mover a…» ni
    /// en el horario: las de «Archivados: N».
    archivadas: Vec<Lista>,
    /// Desde cuando espera un grupo terminado a archivarse (el respiro de
    /// `grupos_de_tareas::RESPIRO_MS`: el ultimo clic se ve tachado).
    respiro: Option<Instant>,
    /// **El ultimo toque aqui** que cambia las listas (marcar, quitar, mover,
    /// subtareas, apuntar; Android 0.284): el respiro antes de archivar es
    /// para un clic sin querer. Lo que llega sin tocar nada (al abrir, del
    /// chat o del movil) se repasa ya.
    ultimo_toque: Option<Instant>,
    /// El grupo elegido en el tablero con el que se repasaron los grupos por
    /// ultima vez (su clave de Android): al elegir otro se repasa otra vez,
    /// y el que estaba elegido y vacio se archiva (Android 0.284).
    elegida_repasada: Option<String>,
    /// Los grupos que se acaban de archivar solos: los que devuelve el
    /// «Deshacer» de su aviso.
    archivo_deshacer: Vec<String>,
    /// El clip pidio una captura de la pantalla: la hace el bucle, que
    /// tiene la ventana para apartarla mientras.
    pedir_captura: bool,
    /// Lo que hay que decir de los grupos tras releer (la clave del aviso y
    /// el nombre del grupo): releer no tiene los textos.
    por_decir: Option<(&'static str, String)>,
    /// **La pantalla Programadas** abierta con la campana (Android
    /// `RecordatoriosActivity`): ocupa la ventana hasta volver con ← o Esc.
    prog: Option<programadas_ui::Pantalla>,
}

/// Dentro de que se apunta una subtarea: la lista, la linea del documento y
/// como decia (se comprueba al guardar) y su texto, para la pista. Es **la
/// tarea elegida como padre** (Android `9605801d`): se elige con un clic en
/// la tarjeta o en el renglon de una subtarea, o con «Añadir subtarea».
#[derive(Debug, Clone)]
struct SubDe {
    lista: Lista,
    indice: usize,
    crudo: String,
    nombre: String,
}

impl SubDe {
    fn padre(&self) -> Padre {
        Padre {
            lista: self.lista.clave(),
            indice: self.indice,
            crudo: self.crudo.clone(),
        }
    }
}

impl Estado {
    fn nuevo() -> Estado {
        Estado {
            listas: Vec::new(),
            destinos: Vec::new(),
            repartiendo: None,
            destino_elegido: 0,
            proyectos: Vec::new(),
            firma: Vec::new(),
            campo: Campo::default(),
            buscar: ui::Campo::default(),
            foco: Foco::Apuntar,
            abiertas: HashSet::new(),
            quietas: Quietas::default(),
            hoy: super::hoy(),
            scroll: 0.0,
            alto_contenido: 0.0,
            colocadas: Vec::new(),
            encima: None,
            geo_encima: None,
            pista_de_jev: None,
            seguir_foco: false,
            botones: Botones::default(),
            aviso: None,
            moviendo: None,
            rutas: HashMap::new(),
            minis: crate::miniaturas::Miniaturas::con_lado(VISTA as u32 * 2),
            fichas_pintadas: Vec::new(),
            deshacer: None,
            hwnd: None,
            vista: Vista::Kanban,
            horario: None,
            con_hora: Vec::new(),
            idioma: Idioma::Espanol,
            celdas: Vec::new(),
            columnas: Vec::new(),
            agarre: None,
            corrigiendo: None,
            ultimo_clic: None,
            ir_a_lista: None,
            apuntar_en: None,
            asignatura: None,
            nivel_nuevo: None,
            sub_de: None,
            dictado: crate::lecciones::dictar::Dictado::Nada,
            subs_abiertas: HashSet::new(),
            niveles: Default::default(),
            resaltada: None,
            lupa: false,
            grupos: grupos_de_tareas::Estado::default(),
            archivadas: Vec::new(),
            respiro: None,
            ultimo_toque: None,
            elegida_repasada: None,
            archivo_deshacer: Vec::new(),
            pedir_captura: false,
            por_decir: None,
            prog: None,
            compartidos: HashSet::new(),
            autores: HashMap::new(),
        }
    }

    /// Quien apunto la lista `li`, si es de un chat compartido y no fui yo.
    fn autor(&self, li: usize) -> Option<&str> {
        self.listas
            .get(li)
            .and_then(|l| self.autores.get(&l.clave()))
            .map(String::as_str)
    }

    /// Si la lista `li` viene de un chat compartido.
    fn compartida(&self, li: usize) -> bool {
        self.listas
            .get(li)
            .is_some_and(|l| self.compartidos.contains(&l.proyecto))
    }

    fn recargar(&mut self, ubicacion: &Ubicacion) {
        let raiz = ubicacion.raiz();
        let (todas, proyectos) = super::reunir(raiz);
        // **Los grupos** (Android 0.280): las de un solo uso terminadas se
        // archivan (tras su respiro), las archivadas a las que llego algo
        // pendiente vuelven, y lo archivado no sale en el tablero.
        let mut todas = self.repasar_grupos(raiz, todas);
        // La prioridad de cada tarea por su contexto (Jev; sin clave, nada).
        // Con Tareas abierta se pregunta tambien por las listas de otro
        // aparato cuya revision aun no ha llegado.
        crate::jev::urgencia::aplicar(ubicacion, &mut todas, false);
        self.firma = super::firma(raiz, &proyectos);
        self.compartidos = todas
            .iter()
            .map(|l| l.proyecto.clone())
            .filter(|id| crate::sincronizar::compartidos_ui::personas_del_chat(raiz, id).is_some())
            .collect();
        self.autores = todas
            .iter()
            .filter(|l| self.compartidos.contains(&l.proyecto))
            .filter_map(|l| {
                let cc = crate::sincronizar::compartidos_ui::del_chat(raiz, &l.proyecto)?;
                Some((l.clave(), super::autor(l, &cc.lados)?))
            })
            .collect();
        // Las imagenes de las tareas, resueltas una vez por lectura y no en
        // cada fotograma (resolver un enlace lee el indice). Lo que ya se
        // encontro no se vuelve a buscar.
        let mut rutas = HashMap::new();
        for l in &todas {
            for f in &l.filas {
                for enlace in &f.imagenes {
                    let clave = (l.proyecto.clone(), enlace.clone());
                    let ya = self
                        .rutas
                        .get(&clave)
                        .cloned()
                        .flatten()
                        .filter(|r| r.is_file());
                    let ruta = ya.or_else(|| super::ruta_de_imagen(raiz, &l.proyecto, enlace));
                    rutas.insert(clave, ruta);
                }
            }
        }
        self.rutas = rutas;
        // Adonde se puede mover una tarea: a cualquier otra lista (Android,
        // «Mover a…» en todas), tambien al Inbox y a las vacias.
        self.destinos = todas.clone();
        self.niveles = crate::avisos_de_tareas::niveles(raiz);
        // La tarea con el foco, por lo que es y no por su numero: releida,
        // puede estar en otro sitio.
        let con_foco = match self.foco {
            Foco::Tarjeta(li, fi) => self
                .listas
                .get(li)
                .and_then(|l| Some((l.clave(), l.filas.get(fi)?.crudo.clone()))),
            _ => None,
        };
        let repartiendo = self.repartiendo.and_then(|(li, fi)| {
            let l = self.listas.get(li)?;
            Some((l.clave(), l.filas.get(fi)?.crudo.clone()))
        });
        // **Todas, tambien las vacias** (Android `Kanban.columnas`, «con
        // todo»): sin buscar, cada lista es una columna, que es donde se
        // suelta una tarea para empezar a llenarla.
        self.listas = todas;
        if let Some((clave, crudo)) = con_foco {
            self.foco = match tarjetas::reubicar(&self.listas, &clave, &crudo) {
                Some((li, fi)) => Foco::Tarjeta(li, fi),
                None => Foco::Apuntar,
            };
        }
        // Releida, la tarea que se repartia puede estar en otro sitio: se la
        // busca por lo que es, y la eleccion sigue abierta si aun esta (lo
        // que llega de otro aparato mientras se elige no la cierra).
        self.repartiendo =
            repartiendo.and_then(|(clave, crudo)| tarjetas::reubicar(&self.listas, &clave, &crudo));
        self.destino_elegido = self
            .destino_elegido
            .min(self.destinos.len().saturating_sub(1));
        // Y la que se esta corrigiendo, tambien por lo que es: si llego otra
        // tarea delante, su numero cambio, y guardar con el de antes diria
        // «cambio la lista» y tiraria lo escrito. Si ya no esta tal cual
        // (la cambiaron en otro aparato), se queda la de antes y guardar lo
        // dira.
        if let Some((lista, fila)) = &self.corrigiendo
            && let Some((li, fi)) = tarjetas::reubicar(&self.listas, &lista.clave(), &fila.crudo)
        {
            self.corrigiendo = Some((self.listas[li].clone(), self.listas[li].filas[fi].clone()));
        }
        self.proyectos = proyectos;
        self.hoy = super::hoy();
        self.soltar_padre_si_no_sigue();
        // Programadas abierta: lo suyo, con los sitios nuevos de las listas.
        if let Some(scroll) = self.prog.as_ref().map(|p| p.scroll) {
            self.prog = Some(programadas_ui::leer(self, raiz, scroll));
        }
    }

    /// **Repasa los grupos** (`grupos_de_tareas::repasar`) y devuelve las
    /// listas que se ven; las archivadas quedan en [`Estado::archivadas`].
    /// Un grupo de un solo uso que se va tras un clic aqui espera su
    /// respiro; lo que llega sin tocar nada (al abrir, del chat o del movil)
    /// se va ya (Android 0.284: antes el respiro era siempre). Al irse, el
    /// aviso lo dice con «Deshacer». El grupo elegido en el tablero, si esta
    /// vacio, no se va mientras se mira.
    fn repasar_grupos(&mut self, raiz: &std::path::Path, todas: Vec<Lista>) -> Vec<Lista> {
        let leido = leer_grupos(raiz);
        let vistas: Vec<grupos_de_tareas::Lista> = todas.iter().map(de_grupo).collect();
        let elegida = self.clave_elegida(&todas);
        let ahora = pindesk_shell::entorno::ahora_utc_ms();
        let r = grupos_de_tareas::repasar(&leido, &vistas, ahora, elegida.as_deref());
        self.elegida_repasada = elegida;
        let mut estado = leido;
        let respiro = Duration::from_millis(grupos_de_tareas::RESPIRO_MS);
        let esperar =
            !r.archivadas.is_empty() && self.ultimo_toque.is_some_and(|t| t.elapsed() < respiro);
        if esperar {
            // Aun no: se vuelve a mirar cuando pase el respiro del clic.
            self.respiro = self.ultimo_toque;
        } else {
            self.respiro = None;
            if r.cambio {
                estado = r.estado;
                guardar_grupos(raiz, &estado);
            }
            let nombre = |k: &String| {
                todas
                    .iter()
                    .find(|l| de_grupo(l).clave == *k)
                    .map(|l| l.titulo.clone())
                    .unwrap_or_default()
            };
            if let Some(k) = r.archivadas.first() {
                // Vacio o terminado, cada uno con su aviso.
                let vacio = vistas.iter().any(|l| l.clave == *k && l.tareas.is_empty());
                let aviso = if vacio {
                    "kanban-vacio-archivado"
                } else {
                    "kanban-terminado-archivado"
                };
                self.por_decir = Some((aviso, nombre(k)));
                self.archivo_deshacer = r.archivadas.clone();
            } else if let Some(k) = r.vueltas.first() {
                self.por_decir = Some(("kanban-vuelto", nombre(k)));
            }
        }
        let (archivadas, vistas): (Vec<Lista>, Vec<Lista>) = todas
            .into_iter()
            .partition(|l| estado.archivada(&de_grupo(l).clave));
        self.grupos = estado;
        self.archivadas = archivadas;
        vistas
    }

    /// **El grupo elegido en el tablero** (su clave de Android), entre
    /// `listas`: el de la columna adonde va lo apuntado. En el horario,
    /// ninguno (Android 0.284: «en cuanto se pasa a otro grupo o al horario,
    /// se archiva»).
    fn clave_elegida<'a>(&self, listas: impl IntoIterator<Item = &'a Lista>) -> Option<String> {
        if self.vista != Vista::Kanban {
            return None;
        }
        let l = match (&self.asignatura, &self.apuntar_en) {
            (Some(a), _) => listas.into_iter().find(|l| {
                l.chat == crate::horario::asignaturas::NOMBRE_CHAT
                    && super::destino::mismo(a, &l.titulo)
            })?,
            (None, Some(d)) => d,
            (None, None) => return None,
        };
        Some(de_grupo(l).clave)
    }

    /// Un aviso nuevo tapa al anterior, y con el su «Deshacer»: lo que se
    /// ofrece deshacer es siempre lo que dice el aviso que se ve.
    fn decir(&mut self, t: String) {
        self.aviso = Some(Aviso::nuevo(t));
        self.deshacer = None;
    }

    fn buscando(&self) -> bool {
        !self.buscar.texto().trim().is_empty()
    }

    fn fila(&self, li: usize, fi: usize) -> Option<(&Lista, &Fila)> {
        let l = self.listas.get(li)?;
        Some((l, l.filas.get(fi)?))
    }

    /// Si la tarea tiene «Mover a…»: todas (Android), no solo lo del Inbox.
    fn se_reparte(&self, li: usize, fi: usize) -> bool {
        self.fila(li, fi).is_some()
    }

    /// **Adonde se puede mover la tarea que se reparte**: todas las demas
    /// listas (no la suya), en su orden.
    fn otras(&self) -> Vec<Lista> {
        let desde = self
            .repartiendo
            .and_then(|(li, _)| self.listas.get(li))
            .map(Lista::clave);
        self.destinos
            .iter()
            .filter(|l| Some(l.clave()) != desde)
            .cloned()
            .collect()
    }

    /// **Lo que ocupa el sitio de la caja**: el buscador con la lupa abierta
    /// (o algo buscado), si no la caja de apuntar.
    fn entrada(&self) -> Foco {
        if pindesk_ui::tarjeta_kanban::buscando(self.lupa, self.buscar.texto()) {
            Foco::Buscar
        } else {
            Foco::Apuntar
        }
    }

    /// Donde esta la imagen `k` de la tarea `f` de la lista `l`.
    fn ruta_de(&self, l: &Lista, f: &Fila, k: usize) -> Option<PathBuf> {
        let enlace = f.imagenes.get(k)?;
        self.rutas
            .get(&(l.proyecto.clone(), enlace.clone()))
            .cloned()
            .flatten()
    }

    /// Las imagenes que se van a pintar: las de las tareas y las pegadas.
    fn imagenes_a_cargar(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = self.campo.imagenes().into_iter().map(|(_, r)| r).collect();
        // Solo las fotos: una grabacion o un PDF adjuntos no tienen miniatura.
        v.extend(
            self.rutas
                .values()
                .flatten()
                .filter(|r| crate::tareas::es_imagen(r))
                .cloned(),
        );
        v
    }

    /// Vacia la busqueda y cierra la lupa: la caja de apuntar vuelve a su
    /// sitio (la ✕ de Android).
    fn vaciar_busqueda(&mut self) {
        self.buscar.poner("");
        self.lupa = false;
        if self.foco == Foco::Buscar {
            self.foco = Foco::Apuntar;
        }
        self.scroll = 0.0;
        self.seguir_foco = true;
    }

    /// Abre la lupa con el foco en el buscador.
    fn abrir_lupa(&mut self) {
        self.lupa = true;
        self.foco = Foco::Buscar;
        self.buscar.al_final();
    }

    /// Donde estan las imagenes de la tarea que ya estan en este equipo.
    fn rutas_de_todas(&self, li: usize, fi: usize) -> Vec<PathBuf> {
        let Some((l, f)) = self.fila(li, fi) else {
            return Vec::new();
        };
        (0..f.imagenes.len())
            .filter_map(|k| self.ruta_de(l, f, k))
            .collect()
    }

    /// Al pasar al Horario: el calendario, leido la primera vez (las demas
    /// ya esta, y se relee solo si `horario.md` cambio).
    fn entrar_en_horario(&mut self, raiz: &std::path::Path) {
        if self.horario.is_none() {
            let mut h = Panel::nuevo(self.idioma);
            h.abrir(raiz);
            self.horario = Some(h);
        }
    }

    /// Las tareas pendientes con hora (`⏰`), para el horario: lo que se lee
    /// en su chapita, su hora y el color de su lista; y de que lista y que
    /// tarea es cada una.
    fn tareas_con_hora(&self) -> (Vec<TareaConHora>, Vec<(usize, usize)>) {
        let mut tareas = Vec::new();
        let mut sitios = Vec::new();
        for (li, l) in self.listas.iter().enumerate() {
            for (fi, f) in l.filas.iter().enumerate().filter(|(_, f)| !f.hecha) {
                let Some(cuando) = super::hora_de_tarea(&f.texto) else {
                    continue;
                };
                let texto = super::frase::a_la_vista(&super::sin_hora(&f.texto), None).texto;
                tareas.push(TareaConHora {
                    texto,
                    cuando,
                    color: degradado_de_lista(self, li).0,
                    compartida: self.compartida(li),
                });
                sitios.push((li, fi));
            }
        }
        (tareas, sitios)
    }

    /// Deja de corregir: la caja vuelve a apuntar tareas nuevas, vacia.
    /// **La columna adonde va lo apuntado**: la de la asignatura elegida, la
    /// de la lista elegida o, sin elegir, la del Inbox. `None` si no se ve
    /// (una asignatura aun sin lista).
    fn lista_destino(&self) -> Option<usize> {
        match (&self.asignatura, &self.apuntar_en) {
            (Some(a), _) => self.listas.iter().position(|l| {
                l.chat == crate::horario::asignaturas::NOMBRE_CHAT
                    && super::destino::mismo(a, &l.titulo)
            }),
            (None, Some(d)) => self.listas.iter().position(|l| l.clave() == d.clave()),
            (None, None) => self.listas.iter().position(super::es_inbox),
        }
    }

    /// El nombre de adonde va lo apuntado, para la pista de la caja.
    fn nombre_del_destino(&self) -> Option<String> {
        match (&self.asignatura, &self.apuntar_en) {
            (Some(a), _) => Some(a.clone()),
            (None, Some(l)) => Some(l.titulo.clone()),
            (None, None) => self
                .lista_destino()
                .and_then(|li| self.listas.get(li))
                .map(|l| l.titulo.clone()),
        }
    }

    /// Si la tarea elegida como padre ya no esta tal cual (tachada, quitada o
    /// cambiada en otro aparato), deja de serlo: no se escribe en el aire.
    fn soltar_padre_si_no_sigue(&mut self) {
        let Some(p) = self.sub_de.as_ref().map(SubDe::padre) else {
            return;
        };
        let claves: Vec<String> = self.listas.iter().map(Lista::clave).collect();
        let pendientes = self.listas.iter().zip(&claves).flat_map(|(l, c)| {
            l.filas.iter().filter(|f| !f.hecha).flat_map(move |f| {
                std::iter::once((c.as_str(), f.indice, f.crudo.as_str())).chain(
                    f.subtareas
                        .iter()
                        .filter(|s| !s.hecha)
                        .map(move |s| (c.as_str(), s.indice, s.crudo.as_str())),
                )
            })
        });
        if !tareas_padre::sigue(&p, pendientes) {
            self.sub_de = None;
        }
    }

    fn soltar_correccion(&mut self) {
        if self.corrigiendo.take().is_some() {
            self.campo.vaciar();
        }
    }
}

/// El **menu del boton derecho** de una tarea, donde este el raton (el
/// mismo menu del sistema que el de la galeria). Devuelve si la ventana
/// sigue.
fn menu(
    e: &mut Estado,
    li: usize,
    fi: usize,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
    aparato: &str,
) -> bool {
    let Some(hwnd) = e.hwnd else {
        return true;
    };
    let Some((_, f)) = e.fila(li, fi) else {
        return true;
    };
    let con_hora = super::hora_de_tarea(&f.texto).is_some();
    let entradas = menu_de_tarea(li, fi, f.hecha, f.imagenes.len(), con_hora, textos);
    e.foco = Foco::Tarjeta(li, fi);
    let lista: Vec<(u32, String)> = entradas.iter().map(|(id, t, _)| (*id, t.clone())).collect();
    match pindesk_shell::menu_llano(hwnd, &lista)
        .and_then(|id| entradas.iter().find(|(i, _, _)| *i == id))
    {
        Some(&(_, _, a)) => hacer(e, a, textos, ubicacion, aparato),
        None => true,
    }
}

/// El menu del boton derecho de una **subtarea** (Android `46c5bec7`):
/// marcarla, anadir otra dentro, subirla, bajarla o quitarla.
fn menu_de_sub(
    e: &mut Estado,
    li: usize,
    fi: usize,
    k: usize,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
    aparato: &str,
) -> bool {
    let Some(hwnd) = e.hwnd else {
        return true;
    };
    let Some(sub) = e
        .fila(li, fi)
        .and_then(|(_, f)| f.subtareas.get(k))
        .cloned()
    else {
        return true;
    };
    e.foco = Foco::Tarjeta(li, fi);
    let entradas = [
        (
            1,
            textos.t(if sub.hecha {
                "tareas5-desmarcar"
            } else {
                "tareas5-marcar"
            }),
            Accion::MarcarSub(li, fi, k),
        ),
        (
            2,
            textos.t("tareas-sub-anadir-dentro"),
            Accion::NuevaSub(li, fi, Some(k)),
        ),
        (3, textos.t("tareas-sub-subir"), Accion::SubirSub(li, fi, k)),
        (4, textos.t("tareas-sub-bajar"), Accion::BajarSub(li, fi, k)),
        (
            5,
            textos.t("tareas-sub-quitar"),
            Accion::QuitarSub(li, fi, k),
        ),
    ];
    let lista: Vec<(u32, String)> = entradas.iter().map(|(id, t, _)| (*id, t.clone())).collect();
    match pindesk_shell::menu_llano(hwnd, &lista)
        .and_then(|id| entradas.iter().find(|(i, _, _)| *i == id))
    {
        Some(&(_, _, a)) => hacer(e, a, textos, ubicacion, aparato),
        None => true,
    }
}

/// Hace `cambio` en la subtarea `k` de la tarea `fi` de la lista `li` y
/// relee. Si la lista cambio fuera, lo dice y no toca nada.
fn cambiar_sub(
    e: &mut Estado,
    li: usize,
    fi: usize,
    k: usize,
    cambio: super::CambioDeSub,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
) {
    let Some((l, sub)) = e
        .fila(li, fi)
        .and_then(|(l, f)| Some((l.clone(), f.subtareas.get(k)?.clone())))
    else {
        return;
    };
    match super::cambiar_sub(ubicacion.raiz(), &l, sub.indice, &sub.crudo, &cambio) {
        Ok(true) => {
            if cambio == super::CambioDeSub::Quitar {
                let mut args = fluent_bundle::FluentArgs::new();
                args.set("tarea", sub.texto.clone());
                e.decir(textos.t_args("tareas3-quitada", &args));
            }
            crate::ventana_chat::refrescar();
        }
        Ok(false) => e.decir(textos.t("tareas-cambio")),
        Err(err) => {
            tracing::warn!(?err, "tareas: no se pudo cambiar la subtarea");
            e.decir(err.aviso(textos));
        }
    }
    e.recargar(ubicacion);
}

/// **Lo guardado de los grupos** (`<datos>/grupos-de-tareas.json`, el JSON
/// de `GruposDeTareas.Estado` del movil). Lo roto o lo que no esta, vacio.
fn leer_grupos(raiz: &std::path::Path) -> grupos_de_tareas::Estado {
    std::fs::read_to_string(raiz.join(grupos_de_tareas::FICHERO))
        .map(|t| grupos_de_tareas::Estado::leer(&t))
        .unwrap_or_default()
}

fn guardar_grupos(raiz: &std::path::Path, e: &grupos_de_tareas::Estado) {
    if let Err(err) = std::fs::write(raiz.join(grupos_de_tareas::FICHERO), e.escribir()) {
        tracing::warn!(?err, "tareas: no se pudo guardar el uso de los grupos");
    }
}

/// Una lista como la miran los grupos: con la clave de Android.
fn de_grupo(l: &Lista) -> grupos_de_tareas::Lista {
    grupos_de_tareas::Lista {
        clave: grupos_de_tareas::clave_de_android(&l.proyecto, l.guardados, &l.codigo),
        inbox: super::es_inbox(l),
        cuando: l.cuando,
        tareas: l
            .filas
            .iter()
            .map(|f| grupos_de_tareas::Tarea {
                crudo: f.crudo.clone(),
                hecha: f.hecha,
                subtareas: f
                    .subtareas
                    .iter()
                    .map(|s| (s.crudo.clone(), s.hecha))
                    .collect(),
            })
            .collect(),
    }
}

/// **«＋ Nuevo grupo»** (Android 0.280): el nombre en la caja de texto de
/// Windows, el uso en un menu (un solo uso o varios) y una lista vacia en
/// «Mensajes guardados», como cualquier otra (se ve en el chat y viaja).
fn nuevo_grupo(e: &mut Estado, textos: &Catalogo, ubicacion: &Ubicacion, aparato: &str) {
    let Some(hwnd) = e.hwnd else {
        return;
    };
    let raiz = ubicacion.raiz();
    let caja = pindesk_shell::caja_de_texto::abrir(pindesk_shell::caja_de_texto::Pedido {
        titulo: textos.t("kanban-nombre-del-grupo"),
        texto: String::new(),
        guardar: textos.t("kanban-crear"),
        cancelar: textos.t("kanban-cancelar"),
    });
    let Ok(Some(escrito)) = caja.recv() else {
        return;
    };
    let nombre = match grupos_de_tareas::nombre(&escrito) {
        Ok(n) => n,
        Err(grupos_de_tareas::Fallo::Vacio) => {
            e.decir(textos.t("kanban-nombre-vacio"));
            return;
        }
        Err(grupos_de_tareas::Fallo::EsElInbox) => {
            e.decir(textos.t("kanban-nombre-inbox"));
            return;
        }
    };
    let entradas = [
        (0, textos.t("kanban-uso-titulo"), false),
        (
            1,
            format!(
                "{} — {}",
                textos.t("kanban-uso-varios"),
                textos.t("kanban-uso-varios-explica")
            ),
            true,
        ),
        (
            2,
            format!(
                "{} — {}",
                textos.t("kanban-uso-uno"),
                textos.t("kanban-uso-uno-explica")
            ),
            true,
        ),
    ];
    let uso = match pindesk_shell::menu_llano_con(hwnd, &entradas) {
        Some(1) => grupos_de_tareas::Uso::Varios,
        Some(2) => grupos_de_tareas::Uso::Uno,
        _ => return,
    };
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    let creada = crate::pedidos::ficha_de(raiz, None, aparato, ahora).and_then(|f| {
        crate::pedidos::nueva_lista(raiz, &f.id, aparato, &nombre).map(|m| (f.id, m))
    });
    match creada {
        Ok((proyecto, m)) => {
            if uso == grupos_de_tareas::Uso::Uno {
                let clave = grupos_de_tareas::clave_de_android(&proyecto, true, &m.id);
                guardar_grupos(raiz, &leer_grupos(raiz).con_uso(&clave, uso));
            }
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("nombre", nombre);
            e.decir(textos.t_args("kanban-grupo-creado", &a));
            crate::ventana_chat::refrescar();
            e.recargar(ubicacion);
            e.ir_a_lista = Some(format!("{proyecto}/{}", m.id));
        }
        Err(err) => {
            tracing::warn!(?err, "tareas: no se pudo crear el grupo");
            e.decir(err.aviso(textos));
        }
    }
}

/// **«Archivados: N»**: los grupos archivados, cada uno con lo hecho; el
/// elegido vuelve al tablero tal cual («Recuperar»).
fn menu_de_archivados(e: &mut Estado, textos: &Catalogo, ubicacion: &Ubicacion) {
    let Some(hwnd) = e.hwnd else {
        return;
    };
    let mut entradas = vec![(0, textos.t("kanban-archivados-titulo"), false)];
    if e.archivadas.is_empty() {
        entradas.push((0, textos.t("kanban-archivados-vacio"), false));
    }
    for (i, l) in e.archivadas.iter().enumerate() {
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("nombre", l.titulo.clone());
        let mut h = fluent_bundle::FluentArgs::new();
        h.set("hechas", l.filas.iter().filter(|f| f.hecha).count() as i64);
        h.set("total", l.filas.len() as i64);
        entradas.push((
            i as u32 + 1,
            format!(
                "↩ {}\t{} · {}",
                textos.t_args("kanban-recuperar-desc", &a),
                l.chat,
                textos.t_args("kanban-hechas-de", &h)
            ),
            true,
        ));
    }
    let Some(l) = pindesk_shell::menu_llano_con(hwnd, &entradas)
        .and_then(|id| e.archivadas.get((id as usize).checked_sub(1)?).cloned())
    else {
        return;
    };
    let raiz = ubicacion.raiz();
    guardar_grupos(raiz, &leer_grupos(raiz).recuperar(&de_grupo(&l)));
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("nombre", l.titulo.clone());
    e.decir(textos.t_args("kanban-recuperado", &a));
    e.recargar(ubicacion);
    e.ir_a_lista = Some(l.clave());
}

/// **El menu de un grupo** (su «⋮» o el boton derecho en su encabezado):
/// el uso, marcado el de ahora, y «Archivar ahora». El Inbox no tiene.
fn menu_de_grupo(e: &mut Estado, li: usize, textos: &Catalogo, ubicacion: &Ubicacion) {
    let (Some(hwnd), Some(l)) = (e.hwnd, e.listas.get(li).cloned()) else {
        return;
    };
    if super::es_inbox(&l) {
        return;
    }
    let g = de_grupo(&l);
    let uso = e.grupos.uso(&g.clave);
    let marca = |u| if u == uso { "✓ " } else { "" };
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("nombre", l.titulo.clone());
    let entradas = [
        (0, textos.t_args("kanban-menu-grupo", &a), false),
        (
            1,
            format!(
                "{}{}",
                marca(grupos_de_tareas::Uso::Varios),
                textos.t("kanban-uso-varios")
            ),
            true,
        ),
        (
            2,
            format!(
                "{}{}",
                marca(grupos_de_tareas::Uso::Uno),
                textos.t("kanban-uso-uno")
            ),
            true,
        ),
        (3, textos.t("kanban-archivar"), true),
    ];
    let raiz = ubicacion.raiz();
    match pindesk_shell::menu_llano_con(hwnd, &entradas) {
        Some(1) => guardar_grupos(
            raiz,
            &leer_grupos(raiz).con_uso(&g.clave, grupos_de_tareas::Uso::Varios),
        ),
        Some(2) => guardar_grupos(
            raiz,
            &leer_grupos(raiz).con_uso(&g.clave, grupos_de_tareas::Uso::Uno),
        ),
        Some(3) => {
            guardar_grupos(raiz, &leer_grupos(raiz).archivar(&g));
            e.decir(textos.t_args("kanban-archivado", &a));
        }
        _ => return,
    }
    e.recargar(ubicacion);
}

/// **El clip de la caja** (Android 0.280: camara, galeria o archivo): en el
/// PC, una imagen, cualquier archivo o una captura de la pantalla.
fn menu_del_clip(e: &mut Estado, textos: &Catalogo) {
    let Some(h) = e.hwnd else {
        return;
    };
    let entradas = [
        (0, textos.t("tareas-adjuntar"), false),
        (
            1,
            format!("🖼 {}", textos.t("tareas-adjuntar-galeria")),
            true,
        ),
        (
            2,
            format!("📄 {}", textos.t("tareas-adjuntar-archivo")),
            true,
        ),
        (
            3,
            format!("📷 {}", textos.t("tareas-adjuntar-captura")),
            true,
        ),
    ];
    let rutas = match pindesk_shell::menu_llano_con(h, &entradas) {
        Some(1) => pindesk_shell::elegir::pedir_imagenes(h),
        Some(2) => pindesk_shell::elegir::pedir_ficheros(h),
        Some(3) => {
            e.pedir_captura = true;
            Vec::new()
        }
        _ => Vec::new(),
    };
    e.foco = Foco::Apuntar;
    e.campo.caja.al_final();
    e.campo.adjuntar(rutas);
    avisar_de_la_caja(e, textos);
}

/// **Lo programado de las tareas** de `e.listas` (Android `9605801d`): cada
/// tarea o subtarea pendiente con su `⏰`, con como avisa.
fn programadas(e: &Estado, raiz: &std::path::Path) -> Vec<Programada> {
    let niveles = crate::avisos_de_tareas::niveles(raiz);
    let defecto = crate::avisos_de_tareas::ajustes().nivel();
    let tipo = |l: &Lista, crudo: &str| {
        let n = pindesk_frase::avisos::nivel(&niveles, &l.codigo, &super::sin_hora(crudo), defecto);
        match n {
            pindesk_frase::avisos::Nivel::Voz => programadas::Tipo::Voz,
            n if n.llama() => programadas::Tipo::Llamada,
            _ => programadas::Tipo::Recordatorio,
        }
    };
    let mut v = Vec::new();
    for (li, l) in e.listas.iter().enumerate() {
        let mut anadir = |indice: usize, crudo: &str, texto: &str, subtarea: bool| {
            if let Some(hora) = super::hora_de_tarea(crudo) {
                let visto = super::frase::a_la_vista(texto, None).texto;
                v.push(Programada {
                    lista: li,
                    indice,
                    crudo: crudo.to_string(),
                    texto: if visto.trim().is_empty() {
                        super::sin_hora(texto)
                    } else {
                        visto
                    },
                    hora,
                    tipo: tipo(l, crudo),
                    subtarea,
                });
            }
        };
        // Las subtareas de una tarea hecha tambien se dan por hechas.
        for f in l.filas.iter().filter(|f| !f.hecha) {
            anadir(f.indice, &f.crudo, &f.texto, false);
            for sub in f.subtareas.iter().filter(|s| !s.hecha) {
                anadir(sub.indice, &sub.crudo, &sub.texto, true);
            }
        }
    }
    v
}

/// «Vencidas», «Hoy», «Mañana» o «Martes 15 dic»: el titulo de un grupo de
/// Programadas, en el idioma de la app.
fn rotulo_de_grupo(g: programadas::Grupo, textos: &Catalogo) -> String {
    match g {
        programadas::Grupo::Vencidas => textos.t("prog-vencidas"),
        programadas::Grupo::Hoy => textos.t("fecha-hoy"),
        programadas::Grupo::Manana => textos.t("fecha-manana"),
        programadas::Grupo::OtroDia(dias) => {
            let f = mini::Fecha::de_dias(dias);
            let mut a = fluent_bundle::FluentArgs::new();
            a.set(
                "semana",
                textos.t(&format!(
                    "galeria-dia-{}",
                    programadas::dia_de_la_semana(dias)
                )),
            );
            a.set("numero", f.dia.to_string());
            a.set("mes", textos.t(&format!("fecha-mes-{}", f.mes)));
            let t = textos.t_args("fecha-dia-mes", &a);
            let mut letras = t.chars();
            match letras.next() {
                Some(c) => c.to_uppercase().chain(letras).collect(),
                None => t,
            }
        }
    }
}

/// La hora de una programada: «18:00»; en una vencida, con su dia delante
/// («7 dic · 18:00»), que si no no se sabe de cuando es.
fn rotulo_de_programada(p: &Programada, vencida: bool, textos: &Catalogo) -> String {
    const DIA: i64 = 86_400_000;
    let min = p.hora.rem_euclid(DIA) / 60_000;
    let hora = format!("{}:{:02}", min / 60, min % 60);
    if !vencida {
        return hora;
    }
    let f = mini::Fecha::de_ms_locales(p.hora);
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("numero", f.dia.to_string());
    a.set("mes", textos.t(&format!("fecha-mes-{}", f.mes)));
    a.set("hora", hora);
    textos.t_args("prog-vencida-cuando", &a)
}

/// **Cambiar la hora y como avisa** una programada (Android 0.280: la hoja
/// unificada, con «Cómo avisar»). Si cambia el tipo, se guarda su nivel.
fn cambiar_hora_de_programada(
    e: &mut Estado,
    p: &Programada,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
) {
    let raiz = ubicacion.raiz();
    let Some(l) = e.listas.get(p.lista).cloned() else {
        return;
    };
    let vencida = programadas::vencida(p, pindesk_shell::entorno::ahora_local_ms());
    let antes = crate::avisos_de_tareas::nivel_de(raiz, &l.codigo, &p.crudo);
    let grabada = pindesk_proyecto::adjuntos_de_tarea::tiene_grabacion(&p.crudo);
    if let Some((t, n)) = hora_y_aviso(textos, (!vencida).then_some(p.hora), antes, grabada) {
        if n != antes
            && let Err(err) = crate::avisos_de_tareas::poner_nivel(raiz, &l.codigo, &p.crudo, n)
        {
            tracing::warn!(?err, "tareas: no se pudo poner el nivel de aviso");
        }
        e.niveles = crate::avisos_de_tareas::niveles(raiz);
        poner_hora_de_programada(e, p, Some(t), textos, ubicacion);
    }
}

/// **Quita el aviso `k` de Programadas que no es una tarea** (una nota de
/// voz o un mensaje con hora), como su ✕ en Android.
fn quitar_otro_aviso(e: &mut Estado, k: usize, textos: &Catalogo, ubicacion: &Ubicacion) {
    let Some(o) = e.prog.as_ref().and_then(|p| p.otros.get(k)).cloned() else {
        return;
    };
    let carpeta = pindesk_proyecto::almacen::carpeta(ubicacion.raiz(), &o.proyecto);
    match crate::recordatorios::guardar(&carpeta, &o.p.mensaje, None) {
        Ok(_) => {
            crate::recordatorios::cancelar(&o.p.mensaje);
            crate::sincronizar::automatica::algo_cambio();
            e.decir(textos.t("rec-quitado"));
        }
        Err(err) => tracing::warn!(?err, "tareas: no se pudo quitar el recordatorio"),
    }
}

/// **El boton derecho en una fila de Programadas**: abrirla, cambiar la hora
/// o quitar el aviso, en un menu (lo mismo que sus botones). Devuelve si la
/// ventana sigue.
fn menu_de_programada(
    e: &mut Estado,
    k: usize,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
    aparato: &str,
) -> bool {
    let Some(hwnd) = e.hwnd else {
        return true;
    };
    let acciones = [
        (1, textos.t("prog-abrir")),
        (2, textos.t("prog-cambiar-hora")),
        (3, textos.t("prog-quitar-aviso")),
    ];
    let a = match pindesk_shell::menu_llano(hwnd, &acciones) {
        Some(1) => Accion::ProgAbrir(k),
        Some(2) => Accion::ProgHora(k),
        Some(3) => Accion::ProgQuitarAviso(k),
        _ => return true,
    };
    hacer(e, a, textos, ubicacion, aparato)
}

/// **Abre una programada en su tarjeta**: el tablero, sin buscar, con el
/// foco en la tarjeta de su tarea (la de su madre, si es una subtarea) y
/// llevada a la vista.
fn abrir_programada(
    e: &mut Estado,
    p: &Programada,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
    aparato: &str,
) -> bool {
    let vivo = hacer(e, Accion::Vista(Vista::Kanban), textos, ubicacion, aparato);
    e.vaciar_busqueda();
    let sitio = e.listas.get(p.lista).and_then(|l| {
        l.filas
            .iter()
            .position(|f| f.indice == p.indice || f.subtareas.iter().any(|s| s.indice == p.indice))
    });
    if let Some(fi) = sitio {
        e.foco = Foco::Tarjeta(p.lista, fi);
        e.seguir_foco = true;
        seguir_destino(e, p.lista, ubicacion.raiz());
        resaltar(e, p.lista, fi);
    }
    vivo
}

/// **Resalta un momento** la tarjeta de la tarea `(li, fi)`, a la que se
/// acaba de ir (Android: un filo de su color, 1,6 s).
fn resaltar(e: &mut Estado, li: usize, fi: usize) {
    e.resaltada = e
        .fila(li, fi)
        .map(|(l, f)| (l.clave(), f.crudo.clone(), Instant::now()));
}

/// **El nivel de aviso** de una tarea (su chapa o «Nivel de aviso…»): un
/// menu con los tres y el de ahora marcado. Devuelve si la ventana sigue.
fn menu_de_nivel(
    e: &mut Estado,
    li: usize,
    fi: usize,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
    aparato: &str,
) -> bool {
    let Some(hwnd) = e.hwnd else {
        return true;
    };
    let Some((actual, grabada)) = e.fila(li, fi).map(|(l, f)| {
        (
            tarjeta::nivel_de(e, l, f),
            pindesk_proyecto::adjuntos_de_tarea::tiene_grabacion(&f.crudo),
        )
    }) else {
        return true;
    };
    e.foco = Foco::Tarjeta(li, fi);
    let mut entradas = vec![(0, textos.t("tareas6-nivel"), false)];
    // «Llamada con mi voz» (Android 0.280), solo si la tarea lleva su
    // grabacion.
    for n in pindesk_frase::avisos::Nivel::CON_VOZ {
        if n == pindesk_frase::avisos::Nivel::Voz && !grabada && actual != n {
            continue;
        }
        let marca = if n == actual { "✓ " } else { "" };
        entradas.push((
            u32::from(n.numero()),
            format!("{marca}{}", crate::avisos_de_tareas::rotulo(textos, n)),
            true,
        ));
    }
    match pindesk_shell::menu_llano_con(hwnd, &entradas) {
        Some(n) => hacer(
            e,
            Accion::Nivel(li, fi, n as u8),
            textos,
            ubicacion,
            aparato,
        ),
        None => true,
    }
}

/// Le pone a una programada la hora `hora` (o se la quita) y lo dice.
fn poner_hora_de_programada(
    e: &mut Estado,
    p: &Programada,
    hora: Option<i64>,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
) {
    let raiz = ubicacion.raiz();
    let Some(l) = e.listas.get(p.lista).cloned() else {
        return;
    };
    match super::poner_hora_en(raiz, &l, p.indice, &p.crudo, hora) {
        Ok(true) => {
            crate::recordatorios::releer(raiz);
            crate::ventana_chat::refrescar();
            match hora {
                Some(t) => {
                    let mut args = fluent_bundle::FluentArgs::new();
                    args.set(
                        "cuando",
                        crate::recordatorios::cuando_legible(
                            t,
                            pindesk_shell::entorno::ahora_local_ms(),
                        ),
                    );
                    e.decir(textos.t_args("tareas-recordare", &args));
                }
                None => e.decir(textos.t("tareas-sin-recordatorio")),
            }
        }
        Ok(false) => e.decir(textos.t("tareas-cambio")),
        Err(err) => {
            tracing::warn!(?err, "tareas: no se pudo cambiar la hora");
            e.decir(err.aviso(textos));
        }
    }
    e.recargar(ubicacion);
}

/// **La hora y como avisar** (Android 0.280, `ElegirHora.pedirConAviso`,
/// la hoja unificada de las tareas): la hoja de las ruedas con la fila
/// «Cómo avisar» (notificacion, llamada que lee el texto o llamada con mi
/// voz). `antes`: el nivel de ahora (el escalonado se conserva si se deja
/// «llamada»); `grabacion`: si la tarea lleva (o llevara) su grabacion. Lo
/// usan «Enviar» con el boton derecho, «Recordar…» y «Llamarme…» de una
/// tarjeta, «Cambiar la hora…» de Programadas y «Recordar…» de la hoja de
/// Tareas del chat.
pub(crate) fn hora_y_aviso(
    textos: &Catalogo,
    inicial: Option<i64>,
    antes: pindesk_frase::avisos::Nivel,
    grabacion: bool,
) -> Option<(i64, pindesk_frase::avisos::Nivel)> {
    use pindesk_frase::avisos::Tipo;
    use pindesk_ui::selector_de_fecha::{AvisoDelSelector, TipoDeAviso};
    let a_selector = |t: Tipo| match t {
        Tipo::Notificacion => TipoDeAviso::Notificacion,
        Tipo::Llamada => TipoDeAviso::Llamada,
        Tipo::Voz => TipoDeAviso::Voz,
    };
    let aviso = AvisoDelSelector {
        inicial: a_selector(Tipo::de_nivel(antes)),
        hay_grabacion: grabacion,
    };
    let opciones = crate::hoja_fecha::Opciones {
        con_atajos: true,
        aviso: Some(aviso),
        ..Default::default()
    };
    let pedido = crate::hoja_fecha::Pedido {
        textos,
        // Sin titulo propio: sigue al tipo elegido.
        titulo: String::new(),
        inicial,
    };
    let e = crate::hoja_fecha::elegir_con(&pedido, opciones)?;
    let tipo = match e.tipo.unwrap_or_else(|| aviso.tipo_inicial()) {
        TipoDeAviso::Notificacion => Tipo::Notificacion,
        TipoDeAviso::Llamada => Tipo::Llamada,
        TipoDeAviso::Voz => Tipo::Voz,
    };
    Some((e.momento, tipo.nivel(Some(antes))))
}

/// **Enviar con aviso** (Android `6e5fa0ff`, la pulsacion larga de
/// «Añadir»): el boton derecho en «Enviar» o Mayus+Intro. Un menu pequeño,
/// «Recordatorio (notificación)» o «Llamada», luego el dia y la hora en la
/// hoja de elegir, y lo escrito se apunta con esa hora y ese aviso (dentro
/// de la tarea elegida como padre, si hay una). Devuelve si la ventana sigue.
fn menu_de_enviar(e: &mut Estado, textos: &Catalogo, ubicacion: &Ubicacion, aparato: &str) -> bool {
    if e.hwnd.is_none() {
        return true;
    }
    if e.campo.texto().trim().is_empty() && e.campo.adjuntos.is_empty() {
        e.decir(textos.t("tareas-enviar-vacio"));
        return true;
    }
    // Android 0.280: directamente la hoja con «Cómo avisar» (sin el menu
    // de antes). Con la grabacion del microfono, tambien «con mi voz».
    let ahora = super::frase::ahora();
    let actual = super::frase::hora_escrita(e.campo.texto(), ahora)
        .map(|m| (m.dia * 1440 + i64::from(m.minuto)) * 60_000);
    let antes = e
        .nivel_nuevo
        .unwrap_or_else(|| crate::avisos_de_tareas::ajustes().nivel());
    let Some((ms, nivel)) = hora_y_aviso(textos, actual, antes, e.campo.tiene_grabacion()) else {
        e.foco = Foco::Apuntar;
        return true;
    };
    let m = pindesk_ia::fechas::Momento::de_ms_locales(ms);
    let t = super::frase::con_hora_escrita(e.campo.texto(), Some(m), ahora);
    e.campo.cambiar_texto(&t);
    e.nivel_nuevo = Some(nivel);
    e.foco = Foco::Apuntar;
    hacer(e, Accion::Apuntar, textos, ubicacion, aparato)
}

/// **La pantalla en la que esta Tareas**, entera (el «hacer una foto» del
/// clip de Android, en el PC).
fn captura_de_pantalla(marco: Rect) -> Result<pindesk_codec::ImagenRgba> {
    let d = pindesk_capture::Dispositivo::nuevo().context("sin dispositivo de captura")?;
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let centro = pindesk_geom::Punto {
        x: marco.x + marco.ancho as i32 / 2,
        y: marco.y + marco.alto as i32 / 2,
    };
    let m = monitores
        .monitores()
        .iter()
        .find(|m| m.area.contiene(centro))
        .or_else(|| monitores.principal())
        .context("sin monitor")?;
    let foto = pindesk_capture::capturar_monitor_seguro(
        &d,
        m.id,
        m.area,
        pindesk_ui::vigia_captura::TOPE_WGC,
    )
    .context("sin captura")?;
    pindesk_capture::a_imagen(&d, &foto).context("sin imagen")
}

fn bucle(
    recursos: &Recursos,
    textos: &Catalogo,
    idioma: Idioma,
    ubicacion: &Ubicacion,
    aparato: &str,
) -> Result<()> {
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let monitor = pindesk_shell::pantalla_de::monitor_de_la_ventana_activa()
        .and_then(|r| monitores.monitores().iter().find(|m| m.area == r))
        .or_else(|| monitores.principal())
        .context("sin monitor")?
        .to_owned();
    let escala = monitor.escala_por_cien as f32 / 100.0;
    let mut e = Estado::nuevo();
    e.idioma = idioma;
    e.vista = Vista::leer(ubicacion.raiz());
    // Abierta desde «Horario de clases…»: ya en el Horario, y del ancho de
    // el desde el primer fotograma.
    if let Some(v) = VISTA_PEDIDA
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        && v != e.vista
    {
        e.vista = v;
        v.guardar(ubicacion.raiz());
    }
    // El ancho, el de la vista: el horario necesita sitio para la semana.
    let mut ancho_de_la_vista = e.vista.ancho();
    let mut marco = centrado(
        monitor.area_trabajo,
        ancho_de_la_vista,
        ALTO_VENTANA,
        monitor.escala_por_cien,
    );
    let mut ventana = VentanaOverlay::nueva_normal(marco, &textos.t("tareas-titulo"))
        .context("no se pudo abrir la ventana de tareas")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(
        &motor,
        &recursos.d3d(),
        ventana.handle(),
        marco.ancho,
        marco.alto,
    )
    .context("sin superficie para las tareas")?;
    ventana.mostrar();
    ventana.enfocar();
    ABIERTA.store(ventana.handle().0 as isize, Ordering::SeqCst);

    e.hwnd = Some(ventana.handle());
    // Las miniaturas, leidas en su hilo: leerlas aqui de cuatro en cuatro
    // entre fotogramas eran tirones al abrir con muchas fotos. Cada una que
    // llega despierta a la ventana.
    e.minis = std::mem::replace(
        &mut e.minis,
        crate::miniaturas::Miniaturas::con_lado(VISTA as u32 * 2),
    )
    .en_segundo_plano(ventana.handle().0 as isize);
    LLEGO.store(false, Ordering::SeqCst);
    e.recargar(ubicacion);
    if e.vista == Vista::Horario {
        e.entrar_en_horario(ubicacion.raiz());
    }
    tracing::info!(
        listas = e.listas.len(),
        vista = e.vista.como_texto(),
        "ventana de tareas abierta"
    );
    let mut mirado = Instant::now();
    // El minuto de la ultima mirada (para la rayita del Horario).
    let minuto_de = || pindesk_shell::entorno::ahora_local_ms().div_euclid(60_000);
    let mut minuto = minuto_de();
    // **Lo que cambie en los chats despierta a la ventana** (la vigia de
    // `proyectos\` de todo el proceso); lo de este proceso llega ademas por
    // [`refrescar`].
    EN_EL_DISCO.store(false, Ordering::SeqCst);
    let hwnd_de_la_vigia = ventana.handle().0 as isize;
    let _vigia =
        pindesk_shell::vigia_carpeta::oir(&ubicacion.raiz().join("proyectos"), move || {
            EN_EL_DISCO.store(true, Ordering::SeqCst);
            pindesk_shell::overlay::despertar(hwnd_de_la_vigia);
        });
    let mut minimizada = false;
    VOLVER.store(false, Ordering::SeqCst);
    let mut vivo = true;
    let mut pintar = true;
    // El dia o la noche y el color del tema, los del chat: si cambian con la
    // ventana abierta, se repinta entera (y Ajustes la despierta).
    let mut tema_visto = crate::v2::tema::huella();
    let _despertador = crate::v2::tema::Despertador::nuevo(ventana.handle().0 as isize);
    while vivo {
        pindesk_shell::overlay::bombear_pendientes();
        if crate::v2::tema::cambio(&mut tema_visto) {
            pintar = true;
        }
        // Donde esta la ventana AHORA: si otro la movio (AltSnap, Win+flecha),
        // los clics se reparten desde ahi y no desde donde se abrio
        // (docs/ventanas.md).
        ventana.seguir_sitio(&mut marco);
        if let Some(k) = PEDIDA.lock().unwrap_or_else(|e| e.into_inner()).take() {
            e.apuntar_en = e
                .listas
                .iter()
                .chain(&e.destinos)
                .find(|l| !k.is_empty() && l.clave() == k)
                .cloned();
            // Una lista pedida (pulsada en el chat) se ve en el tablero.
            if !k.is_empty() && e.vista == Vista::Horario {
                vivo = hacer(
                    &mut e,
                    Accion::Vista(Vista::Kanban),
                    textos,
                    ubicacion,
                    aparato,
                );
            }
            e.ir_a_lista = (!k.is_empty()).then_some(k);
            pintar = true;
        }
        if let Some(v) = VISTA_PEDIDA
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            vivo = hacer(&mut e, Accion::Vista(v), textos, ubicacion, aparato);
            pintar = true;
        }
        for (h, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if h != ventana.handle() {
                continue;
            }
            let local = |p: pindesk_geom::Punto, m: Rect| ((p.x - m.x) as f32, (p.y - m.y) as f32);
            // En el Horario, lo de debajo de la barra es del calendario.
            // Con Programadas abierta, todo es suyo (sus zonas y su rueda).
            let en_programadas = e.prog.is_some();
            let en_horario = e.vista == Vista::Horario && e.horario.is_some() && !en_programadas;
            // **Mover el raton solo repinta si cambia algo de lo pintado**
            // (rendimiento, 8-nov-2026): entra o sale de un boton, de una
            // tarjeta o de algo que se resalta; o se esta arrastrando o
            // eligiendo. El Horario lleva su propio raton: ahi, siempre.
            pintar |= match ev {
                EventoOverlay::RatonMovido(p) => {
                    let nuevo = local(p, marco);
                    e.vista == Vista::Horario
                        || e.moviendo.is_some()
                        || e.agarre.is_some()
                        || e.campo.caja.eligiendo()
                        || e.botones.cambia_lo_de_debajo(nuevo)
                        || pieza_bajo(&e, e.botones.raton) != pieza_bajo(&e, nuevo)
                }
                _ => true,
            };
            match ev {
                EventoOverlay::Cerrar => vivo = false,
                EventoOverlay::RatonMovido(p) => {
                    if let Some((desde, origen)) = e.moviendo {
                        marco = Rect {
                            x: origen.x + (p.x - desde.x),
                            y: origen.y + (p.y - desde.y),
                            ..origen
                        };
                        ventana.mover(marco);
                    }
                    e.botones.raton = local(p, marco);
                    if en_horario && let Some(hor) = e.horario.as_mut() {
                        hor.raton_movido(local(p, marco), escala);
                    }
                    // Una tarjeta pulsada en el tablero pasa a arrastrarse
                    // cuando el raton se aleja lo bastante.
                    if let Some(ag) = e.agarre.as_mut()
                        && !ag.arrastrando
                        && kanban::es_arrastre(ag.desde, e.botones.raton, escala)
                    {
                        ag.arrastrando = true;
                    }
                    // Eligiendo lo escrito con el boton pulsado.
                    if e.campo.caja.eligiendo() {
                        e.campo.caja.arrastrar(pindesk_geom::Punto {
                            x: p.x - marco.x,
                            y: p.y - marco.y,
                        });
                    }
                }
                EventoOverlay::BotonPulsado(p) => {
                    e.botones.raton = local(p, marco);
                    // En el Horario: lo que no es de la barra (o todo, con la
                    // ficha de una clase abierta) es del calendario.
                    let de_la_barra =
                        !matches!(e.botones.bajo_el_raton(), None | Some(Accion::Fondo));
                    if en_horario
                        && let Some(hor) = e.horario.as_mut()
                        && (hor.con_ficha() || !de_la_barra)
                    {
                        match hor.pulsado(local(p, marco), textos, ubicacion, aparato) {
                            Salida::Capturar => ventana.capturar_raton(),
                            salida => vivo = atender(&mut e, salida, textos, ubicacion, aparato),
                        }
                        continue;
                    }
                    // En lo escrito de la caja de apuntar (lo de encima es la
                    // caja, no un boton suyo ni la eleccion de un grupo): la
                    // rayita donde cae el clic, dos la palabra, tres todo, y
                    // arrastrando se elige, como en cualquier caja.
                    if e.repartiendo.is_none()
                        && e.botones.bajo_el_raton() == Some(Accion::EnfocarApuntar)
                    {
                        let shift = pindesk_shell::entrada::modificadores_pulsados().shift;
                        let l = pindesk_geom::Punto {
                            x: p.x - marco.x,
                            y: p.y - marco.y,
                        };
                        if e.campo.pulsar(l, shift) {
                            e.foco = Foco::Apuntar;
                            ventana.capturar_raton();
                            continue;
                        }
                    }
                    match e.botones.bajo_el_raton() {
                        Some(Accion::Mover) => {
                            e.moviendo = Some((p, marco));
                            ventana.capturar_raton();
                        }
                        Some(a) => {
                            let doble = e
                                .ultimo_clic
                                .is_some_and(|(b, t)| b == a && t.elapsed() < DOBLE_CLIC);
                            // Tras un doble clic se empieza de cero: un
                            // tercero no es otro doble.
                            e.ultimo_clic = (!doble).then(|| (a, Instant::now()));
                            let a = if doble {
                                // El primer clic la eligio como padre; el doble
                                // es para otra cosa (corregir).
                                if matches!(a, Accion::Enfocar(..)) {
                                    e.sub_de = None;
                                }
                                al_doble_clic(a)
                            } else {
                                a
                            };
                            // En el tablero, pulsar una tarjeta (fuera de sus
                            // botones) puede ser el principio de un arrastre.
                            if let (Vista::Kanban, Accion::Enfocar(lista, fila)) = (e.vista, a) {
                                e.agarre = Some(Agarre {
                                    lista,
                                    fila,
                                    desde: e.botones.raton,
                                    arrastrando: false,
                                });
                                ventana.capturar_raton();
                            }
                            vivo = hacer(&mut e, a, textos, ubicacion, aparato);
                        }
                        None => {}
                    }
                }
                EventoOverlay::BotonDerechoPulsado(p) => {
                    e.botones.raton = local(p, marco);
                    if en_programadas {
                        if let Some(
                            Accion::ProgAbrir(k) | Accion::ProgHora(k) | Accion::ProgQuitarAviso(k),
                        ) = e.botones.bajo_el_raton()
                        {
                            vivo = menu_de_programada(&mut e, k, textos, ubicacion, aparato);
                        }
                    } else if en_horario && let Some(hor) = e.horario.as_mut() {
                        hor.derecho(local(p, marco), ubicacion.raiz(), textos);
                    } else if e.botones.bajo_el_raton() == Some(Accion::Apuntar)
                        && e.corrigiendo.is_none()
                    {
                        // El boton derecho en «Enviar» es la pulsacion larga
                        // del movil: con recordatorio o con llamada.
                        vivo = menu_de_enviar(&mut e, textos, ubicacion, aparato);
                    } else if let Some((li, fi, k)) =
                        e.botones.bajo_el_raton().and_then(sub_de_accion)
                    {
                        vivo = menu_de_sub(&mut e, li, fi, k, textos, ubicacion, aparato);
                    } else if let Some((li, fi)) = e.botones.bajo_el_raton().and_then(tarea_de) {
                        vivo = menu(&mut e, li, fi, textos, ubicacion, aparato);
                    } else if let Some(tarjetas::Pieza::Encabezado(li)) = e.encima {
                        // El boton derecho en el encabezado: el menu del grupo.
                        menu_de_grupo(&mut e, li, textos, ubicacion);
                    }
                }
                EventoOverlay::BotonSoltado(p) => {
                    e.botones.raton = local(p, marco);
                    if en_horario
                        && let Some(hor) = e.horario.as_mut()
                        && hor.soltado(local(p, marco), ubicacion.raiz(), textos)
                    {
                        ventana.soltar_raton();
                    }
                    if let Some(ag) = e.agarre.take() {
                        ventana.soltar_raton();
                        if ag.arrastrando {
                            soltar_tarjeta(&mut e, ag, escala, textos, ubicacion);
                        } else {
                            // Un clic sin arrastrar: la elige como padre (o
                            // la suelta), Android `9605801d`.
                            elegir_padre(&mut e, ag.lista, ag.fila, None);
                        }
                    }
                    if e.moviendo.take().is_some() | e.campo.caja.soltar_raton() {
                        ventana.soltar_raton();
                    }
                }
                // La rueda llega en 120 por muesca (y en trozos desde un
                // panel tactil). En cuadrados y en el tablero, media fila
                // de la rejilla; en el horario, una asignatura por muesca.
                EventoOverlay::Rueda(m) => {
                    if let Some(pan) = e.prog.as_mut() {
                        pan.scroll -= m as f32 / 120.0 * MEDIA_FILA_REJILLA * escala;
                    } else if en_horario && let Some(hor) = e.horario.as_mut() {
                        hor.rueda(m);
                    } else {
                        e.scroll -= m as f32 / 120.0 * MEDIA_FILA_REJILLA * escala;
                    }
                }
                EventoOverlay::Caracter(_) if en_programadas => {}
                EventoOverlay::Caracter(c) => {
                    if en_horario && let Some(hor) = e.horario.as_mut() {
                        hor.caracter(c);
                    } else {
                        letra(&mut e, c);
                    }
                }
                EventoOverlay::Tecla {
                    vk, ctrl, shift, ..
                } => vivo = tecla(&mut e, vk, ctrl, shift, textos, ubicacion, aparato),
                _ => {}
            }
        }
        if !vivo {
            // Los PNG temporales de lo pegado y sin apuntar, fuera.
            e.campo.vaciar();
            break;
        }

        // Otra vista, otro ancho: la ventana crece (o vuelve) desde su
        // centro, sin salirse de la pantalla.
        if e.vista.ancho() != ancho_de_la_vista {
            ancho_de_la_vista = e.vista.ancho();
            marco = pindesk_ui::vista_tareas::marco_para(
                marco,
                monitor.area_trabajo,
                ancho_de_la_vista,
                monitor.escala_por_cien,
            );
            ventana.mover(marco);
            if let Err(err) = superficie.redimensionar(marco.ancho, marco.alto) {
                tracing::warn!(?err, "tareas: no se pudo cambiar el ancho de la ventana");
            }
            pintar = true;
        }

        // Lo que cambio fuera (el chat, el movil): la huella, cuando Windows
        // avisa de un cambio en los chats (o cada [`RESPALDO`]); y al
        // momento, lo que la sincronizacion dice que acaba de escribir (que
        // puede ser tambien el horario).
        let llego = LLEGO.swap(false, Ordering::SeqCst);
        if llego {
            e.recargar(ubicacion);
            pintar = true;
        }
        let otro_minuto = e.vista == Vista::Horario && minuto_de() != minuto;
        if llego
            || otro_minuto
            || mirado.elapsed() >= RESPALDO
            || (EN_EL_DISCO.load(Ordering::SeqCst) && mirado.elapsed() >= MIRAR_COMO_MUCHO)
        {
            mirado = Instant::now();
            minuto = minuto_de();
            EN_EL_DISCO.store(false, Ordering::SeqCst);
            // En el Horario: el horario cambiado fuera, las tareas de las
            // asignaturas y la rayita de ahora.
            if e.vista == Vista::Horario
                && let Some(hor) = e.horario.as_mut()
                && hor.mirar(ubicacion.raiz())
            {
                pintar = true;
            }
            if super::firma(ubicacion.raiz(), &e.proyectos) != e.firma {
                e.recargar(ubicacion);
                pintar = true;
            }
            // Pasada la medianoche, «hoy» cambia y con el la edad de todo.
            let hoy = super::hoy();
            if hoy != e.hoy {
                e.hoy = hoy;
                pintar = true;
            }
        }
        // Minimizada (o pedida otra vez estando abierta) es haber salido de
        // Tareas: lo tachado se va a «Hechas» y todo se vuelve a ordenar.
        let ahora_minimizada = ventana.minimizada();
        if (ahora_minimizada && !minimizada) | VOLVER.swap(false, Ordering::SeqCst) {
            e.quietas.soltar();
            pintar = true;
        }
        minimizada = ahora_minimizada;
        if e.aviso.as_ref().is_some_and(Aviso::caducado) {
            // Ido el aviso, ya no se ofrece deshacer: lo quitado, quitado.
            e.aviso = None;
            e.deshacer = None;
            pintar = true;
        }
        if let Some(hor) = e.horario.as_mut()
            && hor.caducar_aviso()
        {
            pintar = true;
        }

        // Lo que dicen los grupos tras releer (Android 0.280): uno de un
        // solo uso terminado y archivado (con «Deshacer»), o uno archivado
        // que vuelve porque le llego algo pendiente.
        if let Some((clave, nombre)) = e.por_decir.take() {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("nombre", nombre);
            let t = textos.t_args(clave, &a);
            let archivado = matches!(
                clave,
                "kanban-terminado-archivado" | "kanban-vacio-archivado"
            );
            if e.archivo_deshacer.is_empty() || !archivado {
                e.decir(t);
            } else {
                e.aviso = Some(Aviso::con_deshacer(
                    t,
                    textos.t("tareas3-deshacer"),
                    Accion::DeshacerArchivo,
                ));
                e.deshacer = None;
            }
            pintar = true;
        }
        // Pasado el respiro, el grupo terminado se archiva. Y al elegir otro
        // grupo en el tablero (o pasar al horario) se repasa otra vez: el que
        // estaba elegido y vacio se va (Android 0.284).
        let otra_elegida =
            e.clave_elegida(e.listas.iter().chain(&e.archivadas)) != e.elegida_repasada;
        if otra_elegida
            || e.respiro
                .is_some_and(|t| t.elapsed() >= Duration::from_millis(grupos_de_tareas::RESPIRO_MS))
        {
            e.recargar(ubicacion);
            pintar = true;
        }
        // La captura del clip: la ventana se aparta, se fotografia la
        // pantalla en la que estaba y vuelve con la foto pegada en la caja.
        if std::mem::take(&mut e.pedir_captura) {
            ventana.ocultar();
            std::thread::sleep(Duration::from_millis(250));
            match captura_de_pantalla(marco) {
                Ok(img) => {
                    e.campo
                        .pegar(Some(pindesk_codec::ContenidoPortapapeles::Imagen(img)));
                    avisar_de_la_caja(&mut e, textos);
                }
                Err(err) => {
                    tracing::warn!(?err, "tareas: no se pudo capturar la pantalla");
                    e.decir(textos.t("tareas-adjunto-no-se-pudo"));
                }
            }
            ventana.mostrar();
            ventana.enfocar();
            pintar = true;
        }

        // El dictado de la caja (su hilo).
        match e.dictado.avanzar(ubicacion, idioma, textos) {
            crate::lecciones::dictar::Salida::Nada => {}
            crate::lecciones::dictar::Salida::Texto(dicho) => {
                let ya = e.campo.texto().trim_end().to_string();
                let junto = if ya.is_empty() {
                    dicho
                } else {
                    format!("{ya} {dicho}")
                };
                e.campo.cambiar_texto(&junto);
                e.foco = Foco::Apuntar;
                pintar = true;
            }
            // Lo dicho y su grabacion (Android 0.280): la grabacion se queda
            // en la caja como adjunto hasta enviar.
            crate::lecciones::dictar::Salida::Grabada(dicho, grabacion) => {
                let ya = e.campo.texto().trim_end().to_string();
                let junto = match (ya.is_empty(), dicho.is_empty()) {
                    (_, true) => ya,
                    (true, false) => dicho,
                    (false, false) => format!("{ya} {dicho}"),
                };
                e.campo.cambiar_texto(&junto);
                e.campo.adjuntos.push((grabacion, true));
                e.foco = Foco::Apuntar;
                pintar = true;
            }
            crate::lecciones::dictar::Salida::Fallo(m) => {
                e.decir(m);
                pintar = true;
            }
        }
        if e.minis.recoger() {
            pintar = true;
        }
        let mut faltan_minis = false;
        if pintar {
            // Las miniaturas, leidas y subidas ANTES del fotograma: crear
            // recursos de dibujo a medias no se puede. Las que no quepan en
            // este, en el siguiente.
            let rutas = e.imagenes_a_cargar();
            if !rutas.is_empty() {
                faltan_minis = e.minis.asegurar(&rutas, &motor);
            }
            if let Ok(d) = superficie.empezar(&motor) {
                let _ = motor.dibujar(&d, |p: &Pintor| {
                    pintar_todo(&mut e, p, marco, escala, textos)
                });
                let _ = superficie.presentar();
            }
            pintar = faltan_minis;
        }
        // Las tareas de las asignaturas, despues de lo primero visible del
        // horario: leer el chat no retrasa ensenar la semana.
        if e.vista == Vista::Horario
            && let Some(hor) = e.horario.as_mut()
            && hor.leer_tareas_si_falta(ubicacion.raiz())
        {
            pintar = true;
            continue;
        }
        let (arrastrando, con_aviso) = e
            .horario
            .as_ref()
            .map_or((false, false), |h| (h.arrastrando(), h.con_aviso()));
        // El resalte de la tarea a la que se fue se apaga solo.
        if e.resaltada
            .as_ref()
            .is_some_and(|(_, _, t)| t.elapsed() >= Duration::from_millis(tk::DURA_RESALTE_MS))
        {
            e.resaltada = None;
            pintar = true;
            continue;
        }
        let espera = if faltan_minis || arrastrando {
            16
        } else if e.resaltada.is_some() {
            100
        } else if e.dictado.activo() {
            // Grabando o pasando a texto: el estado se repinta.
            pintar = true;
            100
        } else if e.aviso.is_some() || con_aviso {
            250
        } else {
            let hasta_el_minuto = (e.vista == Vista::Horario).then(|| {
                let ms = 60_000 - pindesk_shell::entorno::ahora_local_ms().rem_euclid(60_000);
                Duration::from_millis(ms as u64)
            });
            espera_en_reposo(
                mirado.elapsed(),
                EN_EL_DISCO.load(Ordering::SeqCst),
                hasta_el_minuto,
            )
            .as_millis()
            .min(u32::MAX as u128) as u32
        };
        pindesk_shell::overlay::esperar_eventos(Some(espera));
    }
    tracing::info!("ventana de tareas cerrada");
    Ok(())
}

/// Lo que pide el horario tras un evento. Devuelve si la ventana sigue.
fn atender(
    e: &mut Estado,
    salida: Salida,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
    aparato: &str,
) -> bool {
    match salida {
        Salida::Nada | Salida::Capturar => true,
        Salida::Cerrar => false,
        // «Abrir en Tareas» de una asignatura: el tablero, y lo apuntado
        // va a su lista, como al abrir desde una lista del chat.
        Salida::IrATareas(clave) => {
            let sigue = hacer(e, Accion::Vista(Vista::Kanban), textos, ubicacion, aparato);
            if let Some(k) = clave {
                e.apuntar_en = e
                    .listas
                    .iter()
                    .chain(&e.destinos)
                    .find(|l| l.clave() == k)
                    .cloned();
                e.ir_a_lista = Some(k);
            }
            sigue
        }
        // La chapita de una tarea con hora: esa tarea, con el foco (que la
        // trae a la vista y la resalta), en el tablero.
        Salida::Tarea(k) => {
            let Some(&(li, fi)) = e.con_hora.get(k) else {
                return true;
            };
            let sigue = hacer(e, Accion::Vista(Vista::Kanban), textos, ubicacion, aparato);
            e.vaciar_busqueda();
            e.foco = Foco::Tarjeta(li, fi);
            e.seguir_foco = true;
            resaltar(e, li, fi);
            sigue
        }
    }
}

/// Una letra escrita (`WM_CHAR`): a la caja con el foco. Con el foco en una
/// tarjeta, el blanco es el de Espacio (ya marco) y se traga; lo demas va al
/// buscador si se esta buscando y si no a la caja de apuntar, como siempre.
fn letra(e: &mut Estado, c: char) {
    match e.foco {
        Foco::Buscar => {
            if e.buscar.letra(c) {
                e.scroll = 0.0;
            }
        }
        Foco::Apuntar => {
            e.campo.letra(c);
        }
        Foco::Tarjeta(..) if c == ' ' || c.is_control() => {}
        Foco::Tarjeta(..) if e.buscando() => {
            e.foco = Foco::Buscar;
            e.buscar.al_final();
            e.buscar.letra(c);
            e.scroll = 0.0;
        }
        Foco::Tarjeta(..) if e.lupa => {
            e.foco = Foco::Buscar;
            e.buscar.al_final();
            e.buscar.letra(c);
            e.scroll = 0.0;
        }
        Foco::Tarjeta(..) => {
            e.foco = Foco::Apuntar;
            e.campo.letra(c);
        }
    }
}

/// Una tecla (`WM_KEYDOWN`). Devuelve si la ventana sigue.
#[allow(clippy::too_many_arguments)] // estado, tecla, modificadores, textos y donde escribir
fn tecla(
    e: &mut Estado,
    vk: u32,
    ctrl: bool,
    shift: bool,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
    aparato: &str,
) -> bool {
    // En Programadas: Esc vuelve al tablero; las flechas desplazan.
    if let Some(pan) = e.prog.as_mut() {
        match vk {
            VK_ESCAPE => e.prog = None,
            VK_ARRIBA => pan.scroll -= MEDIA_FILA_REJILLA,
            VK_ABAJO => pan.scroll += MEDIA_FILA_REJILLA,
            VK_INICIO => pan.scroll = 0.0,
            VK_FIN => pan.scroll = f32::MAX,
            _ => {}
        }
        return true;
    }
    // La vista, con el teclado: Ctrl+K el tablero Kanban, Ctrl+H el
    // horario (ni las cajas ni las tarjetas las usan). La
    // tecla virtual de una letra es la letra en mayuscula.
    if ctrl && let Some(v) = char::from_u32(vk).and_then(Vista::de_atajo) {
        return hacer(e, Accion::Vista(v), textos, ubicacion, aparato);
    }
    // En el Horario, las teclas son del calendario.
    if e.vista == Vista::Horario
        && let Some(hor) = e.horario.as_mut()
    {
        let salida = hor.tecla(vk, shift, ctrl, textos, ubicacion, aparato);
        return atender(e, salida, textos, ubicacion, aparato);
    }
    // Con la eleccion del grupo abierta, las teclas son suyas.
    if e.repartiendo.is_some() {
        match vk {
            VK_ESCAPE => e.repartiendo = None,
            VK_ARRIBA => e.destino_elegido = e.destino_elegido.saturating_sub(1),
            VK_ABAJO => {
                e.destino_elegido = (e.destino_elegido + 1).min(e.otras().len().saturating_sub(1))
            }
            VK_ENTRAR if !e.otras().is_empty() => {
                let d = e.destino_elegido.min(e.otras().len() - 1);
                return hacer(e, Accion::Destino(d), textos, ubicacion, aparato);
            }
            _ => {}
        }
        return true;
    }
    let orden = tarjetas::en_orden(&e.colocadas);
    let a_tarjeta = |e: &mut Estado, t: Option<(usize, usize)>| {
        if let Some((li, fi)) = t {
            e.foco = Foco::Tarjeta(li, fi);
            e.seguir_foco = true;
            // Lo apuntado, a la columna de la tarjeta con el foco.
            seguir_destino(e, li, ubicacion.raiz());
        }
    };
    match (vk, e.foco) {
        (VK_F, _) if ctrl => e.abrir_lupa(),
        (VK_F2, Foco::Tarjeta(li, fi)) => {
            return hacer(e, Accion::Editar(li, fi), textos, ubicacion, aparato);
        }
        // Corrigiendo, Esc deja la tarea como estaba y la caja vuelve a
        // apuntar: antes que vaciar la busqueda o cerrar.
        (VK_ESCAPE, _) if e.corrigiendo.is_some() => {
            e.soltar_correccion();
            e.foco = Foco::Apuntar;
        }
        // Apuntando una subtarea, Esc vuelve a apuntar tareas.
        (VK_ESCAPE, _) if e.sub_de.is_some() => {
            e.sub_de = None;
            e.campo.vaciar();
            e.foco = Foco::Apuntar;
        }
        // Ctrl+Z, mientras el aviso lo ofrece, es su «Deshacer», salvo que la
        // caja con el foco tenga algo suyo que deshacer: eso va primero.
        (VK_Z, f)
            if ctrl
                && e.deshacer.is_some()
                && !(f == Foco::Apuntar && e.campo.caja.hay_deshacer())
                && !(f == Foco::Buscar && e.buscar.hay_deshacer()) =>
        {
            return hacer(e, Accion::Deshacer, textos, ubicacion, aparato);
        }
        // Supr sobre la tarjeta con el foco la quita, como su aspa.
        (VK_SUPRIMIR, Foco::Tarjeta(li, fi)) => {
            return hacer(e, Accion::Quitar(li, fi), textos, ubicacion, aparato);
        }
        // La lupa abierta sin nada buscado: Esc la cierra.
        (VK_ESCAPE, _) if e.lupa && e.buscar.texto().is_empty() => e.vaciar_busqueda(),
        (VK_ESCAPE, _) => {
            match tarjetas::escape(
                false,
                e.foco == Foco::Apuntar,
                e.campo.texto().is_empty(),
                e.buscar.texto().is_empty(),
            ) {
                tarjetas::Escape::Cerrar => return false,
                tarjetas::Escape::VaciarCaja => e.campo.vaciar(),
                tarjetas::Escape::VaciarBusqueda => e.vaciar_busqueda(),
                tarjetas::Escape::SoltarMenu => {}
            }
        }
        // Tab da la vuelta: la entrada de arriba (la caja, o el buscador con
        // la lupa abierta) y las tarjetas.
        (VK_TAB, f) => {
            let entrada = e.entrada();
            e.foco = match (f, orden.first().copied()) {
                (Foco::Tarjeta(..), _) | (_, None) => entrada,
                (_, Some((l, f))) => Foco::Tarjeta(l, f),
            };
            e.seguir_foco = true;
        }
        (VK_ABAJO, Foco::Buscar | Foco::Apuntar) => a_tarjeta(e, orden.first().copied()),
        // En el tablero, arriba y abajo por la columna y a los lados de
        // columna en columna.
        (VK_ABAJO | VK_ARRIBA | VK_IZQUIERDA | VK_DERECHA, Foco::Tarjeta(li, fi))
            if e.vista.con_cuadrados() =>
        {
            let d = match vk {
                VK_ABAJO => rejilla::Direccion::Abajo,
                VK_ARRIBA => rejilla::Direccion::Arriba,
                VK_IZQUIERDA => rejilla::Direccion::Izquierda,
                _ => rejilla::Direccion::Derecha,
            };
            match kanban::vecina(&e.celdas, Some((li, fi)), d) {
                Some(t) => a_tarjeta(e, Some(t)),
                None => e.foco = e.entrada(),
            }
        }
        (VK_ABAJO | VK_ARRIBA, Foco::Tarjeta(li, fi)) => {
            let paso = if vk == VK_ABAJO { 1 } else { -1 };
            match tarjetas::vecina(&orden, Some((li, fi)), paso) {
                Some(t) => a_tarjeta(e, Some(t)),
                None => e.foco = e.entrada(),
            }
        }
        (VK_INICIO, Foco::Tarjeta(..)) => a_tarjeta(e, orden.first().copied()),
        (VK_FIN, Foco::Tarjeta(..)) => a_tarjeta(e, orden.last().copied()),
        (VK_ESPACIO, Foco::Tarjeta(li, fi)) => {
            return hacer(e, Accion::Marcar(li, fi), textos, ubicacion, aparato);
        }
        // Intro en una tarjeta: «Mover a…», como en su menu.
        (VK_ENTRAR, Foco::Tarjeta(li, fi)) if e.se_reparte(li, fi) => {
            return hacer(e, Accion::Repartir(li, fi), textos, ubicacion, aparato);
        }
        // Intro en el buscador lleva a lo primero encontrado.
        (VK_ENTRAR, Foco::Buscar) => a_tarjeta(e, orden.first().copied()),
        // Mayus+Intro: enviar con recordatorio o con llamada (el boton
        // derecho en «Enviar»).
        (VK_ENTRAR, Foco::Apuntar) if shift && e.corrigiendo.is_none() => {
            return menu_de_enviar(e, textos, ubicacion, aparato);
        }
        (VK_ENTRAR, Foco::Apuntar) => {
            return hacer(e, Accion::Apuntar, textos, ubicacion, aparato);
        }
        (_, Foco::Buscar) => {
            let antes = e.buscar.texto().to_owned();
            e.buscar.tecla(vk, ctrl, shift, false);
            if e.buscar.texto() != antes {
                e.scroll = 0.0;
            }
        }
        (_, Foco::Apuntar) => {
            e.campo.tecla(vk, ctrl, shift);
            avisar_de_la_caja(e, textos);
        }
        _ => {}
    }
    true
}

/// Lo que la caja de apuntar dejo por decir (un Ctrl+V sin imagen, una
/// imagen que ya estaba), al aviso de abajo.
fn avisar_de_la_caja(e: &mut Estado, textos: &Catalogo) {
    if let Some(clave) = e.campo.aviso.take() {
        let aviso = match e.campo.aviso_ficha.take() {
            Some(ficha) => {
                let mut args = fluent_bundle::FluentArgs::new();
                args.set("ficha", ficha);
                textos.t_args(clave, &args)
            }
            None => textos.t(clave),
        };
        e.decir(aviso);
    }
}

/// **Lo que cambia las listas con un clic** (marcar, quitar, mover,
/// subtareas, apuntar): tras ello, un grupo que se va espera el respiro
/// (`grupos_de_tareas::RESPIRO_MS`), por si fue sin querer.
fn cambia_las_listas(a: Accion) -> bool {
    matches!(
        a,
        Accion::Apuntar
            | Accion::Marcar(..)
            | Accion::Quitar(..)
            | Accion::Deshacer
            | Accion::Destino(_)
            | Accion::MarcarSub(..)
            | Accion::SubirSub(..)
            | Accion::BajarSub(..)
            | Accion::QuitarSub(..)
    )
}

/// Pasa la tarea `fila` de `desde` a `hasta` (el «Mover a…» del Inbox y
/// soltarla en otra columna del tablero) y lo dice en el aviso.
fn mover_tarea(
    e: &mut Estado,
    desde: &Lista,
    fila: &Fila,
    hasta: &Lista,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
) {
    e.ultimo_toque = Some(Instant::now());
    match super::mover(ubicacion.raiz(), desde, fila, hasta) {
        Ok(true) => {
            let mut args = fluent_bundle::FluentArgs::new();
            args.set("lista", hasta.titulo.clone());
            e.decir(textos.t_args("tareas-movida", &args));
            crate::ventana_chat::refrescar();
        }
        Ok(false) => e.decir(textos.t("tareas-cambio")),
        Err(err) => {
            tracing::warn!(?err, "tareas: no se pudo mover");
            e.decir(err.aviso(textos));
        }
    }
    e.recargar(ubicacion);
}

/// El punto `raton` de la ventana en las coordenadas del contenido (desde
/// el borde de las tarjetas y lo alto de lo desplazable), las de
/// `Estado::celdas` y `Estado::columnas`.
fn al_contenido(e: &Estado, raton: (f32, f32), s: f32) -> (f32, f32) {
    let (_, arriba) = e.alturas(s);
    (raton.0 - MARGEN * s, raton.1 - arriba + e.scroll)
}

/// **Soltar una tarjeta arrastrada en el tablero**: en otra columna, la
/// tarea pasa a esa lista (al final, como «Mover a…»); en la suya o fuera
/// de todas, se queda como estaba.
fn soltar_tarjeta(e: &mut Estado, ag: Agarre, s: f32, textos: &Catalogo, ubicacion: &Ubicacion) {
    let (x, y) = al_contenido(e, e.botones.raton, s);
    let Some(destino) = kanban::destino_al_soltar(&e.columnas, ag.lista, x, y) else {
        return;
    };
    let (Some(desde), Some(hasta)) = (
        e.listas.get(ag.lista).cloned(),
        e.listas.get(destino).cloned(),
    ) else {
        return;
    };
    let Some(fila) = desde.filas.get(ag.fila).cloned() else {
        return;
    };
    mover_tarea(e, &desde, &fila, &hasta, textos, ubicacion);
    // El foco, a la tarea en su nueva lista (va al final de ella).
    let nueva = e
        .listas
        .iter()
        .position(|l| l.clave() == hasta.clave())
        .and_then(|li| {
            e.listas[li]
                .filas
                .iter()
                .rposition(|f| f.crudo == fila.crudo)
                .map(|fi| (li, fi))
        });
    if let Some((li, fi)) = nueva {
        e.foco = Foco::Tarjeta(li, fi);
    }
}

/// Lo que hace un clic (o Intro). Devuelve si la ventana sigue.
fn hacer(
    e: &mut Estado,
    a: Accion,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
    aparato: &str,
) -> bool {
    let raiz = ubicacion.raiz();
    if cambia_las_listas(a) {
        e.ultimo_toque = Some(Instant::now());
    }
    // **Lo que se ve es el destino** (Android `6e5fa0ff`): tocar algo de una
    // columna del tablero la deja como adonde va lo que se apunte.
    if let Some(li) = columna_de_accion(a) {
        seguir_destino(e, li, raiz);
    }
    match a {
        Accion::Mover | Accion::Fondo => {}
        Accion::Cerrar => return false,
        Accion::Vista(v) => {
            if e.vista != v {
                e.vista = v;
                // Otra vista es mirar de otra manera: lo tachado, a «Hechas».
                e.quietas.soltar();
                v.guardar(raiz);
                // La tarjeta con el foco sigue a la vista en su nuevo sitio.
                e.seguir_foco = true;
                e.agarre = None;
                if v == Vista::Horario {
                    e.entrar_en_horario(raiz);
                }
            }
        }
        Accion::HorarioDomingo => {
            if let Some(h) = e.horario.as_mut() {
                h.cambiar_domingo();
            }
        }
        Accion::HorarioComoTexto => {
            if let Some(h) = &e.horario {
                h.como_texto(ubicacion);
            }
        }
        Accion::EnfocarBuscar => e.foco = Foco::Buscar,
        Accion::EnfocarApuntar => e.foco = Foco::Apuntar,
        Accion::VaciarBusqueda => {
            e.vaciar_busqueda();
            e.foco = Foco::Buscar;
        }
        Accion::Enfocar(li, fi) => e.foco = Foco::Tarjeta(li, fi),
        Accion::Plegar(i) => {
            if let Some(l) = e.listas.get(i) {
                let clave = l.clave();
                if !e.abiertas.remove(&clave) {
                    e.abiertas.insert(clave);
                }
            }
        }
        // Corrigiendo, Intro guarda la tarea corregida en su sitio, por el
        // mismo camino que marcarla (`cuaderno::reemplazar` del mensaje).
        Accion::Apuntar if e.corrigiendo.is_some() => {
            let Some((lista, fila)) = e.corrigiendo.clone() else {
                return true;
            };
            // Lo escrito se vuelve a entender (18-oct-2026): «urgente», una
            // #etiqueta o «mañana 7» anadidos al corregir valen como al apuntar.
            let con_imagenes = !e.campo.imagenes().is_empty() || !fila.imagenes.is_empty();
            let texto =
                super::frase::a_guardar(e.campo.texto(), con_imagenes, super::frase::ahora());
            match super::corregir(raiz, &lista, &fila, &texto, &e.campo.imagenes()) {
                Ok(true) => {
                    e.decir(textos.t("tareas5-corregida"));
                    // La hora pudo cambiar: al vigia.
                    crate::recordatorios::releer(raiz);
                    e.soltar_correccion();
                    crate::ventana_chat::refrescar();
                }
                Ok(false) => {
                    e.decir(textos.t("tareas-cambio"));
                    e.soltar_correccion();
                }
                Err(err) => {
                    tracing::warn!(?err, "tareas: no se pudo corregir");
                    e.decir(err.aviso(textos));
                }
            }
            e.recargar(ubicacion);
            // El foco, a la corregida: su texto cambio, pero no su numero
            // en el documento (su sitio en `Lista::filas` sale de el).
            let sitio = e
                .listas
                .iter()
                .position(|l| l.clave() == lista.clave())
                .and_then(|li| Some((li, e.listas[li].sitio(fila.indice)?)));
            if let Some((li, fi)) = sitio {
                e.foco = Foco::Tarjeta(li, fi);
                e.seguir_foco = true;
            }
        }
        Accion::Apuntar if e.sub_de.is_some() => {
            let Some(d) = e.sub_de.clone() else {
                return true;
            };
            if mini::saneado(e.campo.texto()).is_empty() {
                return true;
            }
            // Entendida como una tarea (su hora, su urgencia, sus #etiquetas)
            // y sin fecha de creacion: la lleva la cabecera.
            let ahora = super::frase::ahora();
            let con_hora = super::frase::leer(e.campo.texto(), ahora).hora.is_some();
            let texto = super::frase::a_guardar(e.campo.texto(), false, ahora);
            let cambio = super::CambioDeSub::Anadir(texto.clone());
            match super::cambiar_sub(raiz, &d.lista, d.indice, &d.crudo, &cambio) {
                Ok(true) => {
                    // El nivel de aviso elegido (clic derecho en enviar), a la
                    // nueva; con hora, al vigia.
                    if let Some(n) = e.nivel_nuevo.take()
                        && let Err(err) = crate::avisos_de_tareas::poner_nivel(
                            raiz,
                            &d.lista.codigo,
                            &mini::saneado(&texto),
                            n,
                        )
                    {
                        tracing::warn!(?err, "tareas: no se pudo poner el nivel de aviso");
                    }
                    if con_hora {
                        crate::recordatorios::releer(raiz);
                    }
                    let mut args = fluent_bundle::FluentArgs::new();
                    args.set("tarea", d.nombre.clone());
                    e.decir(textos.t_args("tareas-sub-anadida", &args));
                    e.campo.vaciar();
                    // Se sigue apuntando dentro de la misma: varias seguidas.
                    if let Ok(m) =
                        crate::pedidos::mensaje_de(raiz, &d.lista.proyecto, &d.lista.codigo)
                    {
                        let ya = mini::leer_tareas(&m.texto);
                        if ya.get(d.indice).is_none_or(|t| t.texto != d.crudo) {
                            e.sub_de = None;
                        }
                    }
                    crate::ventana_chat::refrescar();
                }
                Ok(false) => {
                    e.decir(textos.t("tareas-cambio"));
                    e.sub_de = None;
                }
                Err(err) => {
                    tracing::warn!(?err, "tareas: no se pudo anadir la subtarea");
                    e.decir(err.aviso(textos));
                }
            }
            e.recargar(ubicacion);
        }
        Accion::NuevaSub(li, fi, k) => {
            let Some((l, f)) = e.fila(li, fi).map(|(l, f)| (l.clone(), f.clone())) else {
                return true;
            };
            let (indice, crudo, nombre) = match k.and_then(|k| f.subtareas.get(k)) {
                Some(sub) => (sub.indice, sub.crudo.clone(), sub.texto.clone()),
                None => (f.indice, f.crudo.clone(), f.texto.clone()),
            };
            e.soltar_correccion();
            e.sub_de = Some(SubDe {
                lista: l,
                indice,
                crudo,
                nombre,
            });
            e.repartiendo = None;
            e.foco = Foco::Apuntar;
        }
        Accion::MarcarSub(li, fi, k) => {
            let hecha = e
                .fila(li, fi)
                .and_then(|(_, f)| f.subtareas.get(k))
                .is_some_and(|s| !s.hecha);
            cambiar_sub(
                e,
                li,
                fi,
                k,
                super::CambioDeSub::Marcar(hecha),
                textos,
                ubicacion,
            );
            e.foco = Foco::Tarjeta(li, fi);
        }
        // Un clic en una subtarea la elige como padre (o la suelta).
        Accion::Sub(li, fi, k) => {
            e.foco = Foco::Tarjeta(li, fi);
            elegir_padre(e, li, fi, Some(k));
        }
        Accion::SoltarPadre => {
            e.sub_de = None;
            e.foco = Foco::Apuntar;
        }
        Accion::SubirSub(li, fi, k) => {
            let c = super::CambioDeSub::Mover { arriba: true };
            cambiar_sub(e, li, fi, k, c, textos, ubicacion);
        }
        Accion::BajarSub(li, fi, k) => {
            let c = super::CambioDeSub::Mover { arriba: false };
            cambiar_sub(e, li, fi, k, c, textos, ubicacion);
        }
        Accion::QuitarSub(li, fi, k) => {
            cambiar_sub(e, li, fi, k, super::CambioDeSub::Quitar, textos, ubicacion);
        }
        // El microfono transcribe **y guarda la grabacion** (Android 0.280):
        // va pegada a la tarea al enviarla y es la de «Llamada con mi voz».
        Accion::Dictar => {
            let carpeta = raiz.join("cache");
            let _ = std::fs::create_dir_all(&carpeta);
            let fichero = carpeta.join(format!(
                "tarea-voz-{}.m4a",
                pindesk_shell::entorno::ahora_utc_ms()
            ));
            if let Some(aviso) = e
                .dictado
                .pulsar_conservando(ubicacion, e.idioma, textos, fichero)
            {
                e.decir(aviso);
            }
            e.foco = Foco::Apuntar;
        }
        // **La campana: Programadas** (Android `RecordatoriosActivity`): la
        // pantalla entera, con su ← para volver.
        Accion::Recordatorios => {
            e.prog = Some(programadas_ui::leer(e, raiz, 0.0));
            e.agarre = None;
        }
        Accion::VolverDeProgramadas => e.prog = None,
        Accion::ProgAbrir(k) => {
            let Some(p) = e.prog.as_ref().and_then(|x| x.programada(k)).cloned() else {
                return true;
            };
            e.prog = None;
            return abrir_programada(e, &p, textos, ubicacion, aparato);
        }
        Accion::ProgHora(k) => {
            if let Some(p) = e.prog.as_ref().and_then(|x| x.programada(k)).cloned() {
                cambiar_hora_de_programada(e, &p, textos, ubicacion);
            }
        }
        Accion::ProgQuitarAviso(k) => {
            if let Some(p) = e.prog.as_ref().and_then(|x| x.programada(k)).cloned() {
                poner_hora_de_programada(e, &p, None, textos, ubicacion);
            }
        }
        Accion::ProgQuitarOtro(k) => {
            quitar_otro_aviso(e, k, textos, ubicacion);
            let scroll = e.prog.as_ref().map_or(0.0, |p| p.scroll);
            e.prog = Some(programadas_ui::leer(e, raiz, scroll));
        }
        Accion::Mas(li, fi) => return menu(e, li, fi, textos, ubicacion, aparato),
        Accion::MasSub(li, fi, k) => {
            return menu_de_sub(e, li, fi, k, textos, ubicacion, aparato);
        }
        Accion::PlegarSubs(li, fi) => {
            if let Some((l, f)) = e.fila(li, fi) {
                let k = tarjeta::clave_de_subs(l, f);
                if !e.subs_abiertas.remove(&k) {
                    e.subs_abiertas.insert(k);
                }
            }
            e.foco = Foco::Tarjeta(li, fi);
        }
        Accion::NivelDe(li, fi) => return menu_de_nivel(e, li, fi, textos, ubicacion, aparato),
        Accion::Lupa => {
            if pindesk_ui::tarjeta_kanban::buscando(e.lupa, e.buscar.texto()) {
                e.vaciar_busqueda();
            } else {
                e.abrir_lupa();
            }
        }
        // «Llamarme…» (Android): el dia y la hora en la hoja de siempre y,
        // elegidos, la hora en su texto y que a esa hora llame.
        Accion::Llamarme(li, fi) => {
            let Some((l, f)) = e.fila(li, fi).map(|(l, f)| (l.clone(), f.clone())) else {
                return true;
            };
            // La hoja unificada, que sale en «llamada» (o «con mi voz» si ya
            // la tenia).
            let ahora = crate::avisos_de_tareas::nivel_de(raiz, &l.codigo, &f.crudo);
            let antes = if ahora.llama() {
                ahora
            } else {
                pindesk_frase::avisos::Nivel::Llamada
            };
            let grabada = pindesk_proyecto::adjuntos_de_tarea::tiene_grabacion(&f.crudo);
            if let Some((t, n)) =
                hora_y_aviso(textos, super::hora_de_tarea(&f.texto), antes, grabada)
            {
                if let Err(err) = crate::avisos_de_tareas::poner_nivel(raiz, &l.codigo, &f.crudo, n)
                {
                    tracing::warn!(?err, "tareas: no se pudo poner la llamada");
                }
                e.niveles = crate::avisos_de_tareas::niveles(raiz);
                return hacer(e, Accion::Recordar(li, fi, t), textos, ubicacion, aparato);
            }
        }
        Accion::QuitarAdjunto(k) => {
            e.campo.quitar_adjunto(k);
            e.foco = Foco::Apuntar;
        }
        Accion::NuevoGrupo => nuevo_grupo(e, textos, ubicacion, aparato),
        Accion::Archivados => menu_de_archivados(e, textos, ubicacion),
        Accion::MenuGrupo(li) => menu_de_grupo(e, li, textos, ubicacion),
        Accion::DeshacerArchivo => {
            let claves = std::mem::take(&mut e.archivo_deshacer);
            let mut g = leer_grupos(raiz);
            for l in e
                .archivadas
                .iter()
                .filter(|l| claves.contains(&de_grupo(l).clave))
            {
                g = g.recuperar(&de_grupo(l));
            }
            guardar_grupos(raiz, &g);
            e.aviso = None;
            e.recargar(ubicacion);
        }
        Accion::Editar(li, fi) => {
            let Some((l, f)) = e.fila(li, fi).map(|(l, f)| (l.clone(), f.clone())) else {
                return true;
            };
            e.sub_de = None;
            e.campo.poner(&f.texto);
            e.corrigiendo = Some((l, f));
            e.repartiendo = None;
            e.foco = Foco::Apuntar;
        }
        // El clip (Android 0.280): una imagen, un archivo o una captura.
        Accion::ElegirImagen => menu_del_clip(e, textos),
        Accion::PinearTodas(li, fi) => {
            let rutas = e.rutas_de_todas(li, fi);
            if rutas.is_empty() {
                e.decir(textos.t("tareas-imagen-no-esta"));
            } else if pindesk_shell::mensajero::enviar_ficheros(&rutas) {
                e.decir(textos.t("chat-pineado"));
            } else {
                tracing::warn!("tareas: no contesta la ventana principal");
            }
        }
        Accion::BuscarChapa(li, fi, k) => {
            let q = e.fila(li, fi).and_then(|(_, f)| {
                super::frase::a_la_vista_con(&f.texto, None, f.prioridad)
                    .chapas
                    .get(k)
                    .map(super::frase::Chapa::busqueda)
            });
            if let Some(q) = q.filter(|q| !q.is_empty()) {
                e.buscar.poner(&q);
                e.abrir_lupa();
                e.scroll = 0.0;
            }
        }
        Accion::ElegirHora(li, fi) => {
            // «Recordar…»: la hoja unificada con «Cómo avisar», en el tipo
            // con que avisa ahora.
            let Some((l, f)) = e.fila(li, fi).map(|(l, f)| (l.clone(), f.clone())) else {
                return true;
            };
            let antes = crate::avisos_de_tareas::nivel_de(raiz, &l.codigo, &f.crudo);
            let grabada = pindesk_proyecto::adjuntos_de_tarea::tiene_grabacion(&f.crudo);
            if let Some((t, n)) =
                hora_y_aviso(textos, super::hora_de_tarea(&f.texto), antes, grabada)
            {
                if n != antes
                    && let Err(err) =
                        crate::avisos_de_tareas::poner_nivel(raiz, &l.codigo, &f.crudo, n)
                {
                    tracing::warn!(?err, "tareas: no se pudo poner el nivel de aviso");
                }
                e.niveles = crate::avisos_de_tareas::niveles(raiz);
                return hacer(e, Accion::Recordar(li, fi, t), textos, ubicacion, aparato);
            }
        }
        Accion::Recordar(li, fi, _) | Accion::OlvidarHora(li, fi) => {
            let Some((l, f)) = e.fila(li, fi).map(|(l, f)| (l.clone(), f.clone())) else {
                return true;
            };
            let (texto, cuando) = match a {
                Accion::Recordar(_, _, t) => (super::con_hora(&f.texto, t), Some(t)),
                _ => (super::sin_hora(&f.texto), None),
            };
            match super::corregir(raiz, &l, &f, &texto, &[]) {
                Ok(true) => {
                    // Al vigia, para que suene (o deje de sonar).
                    crate::recordatorios::releer(raiz);
                    crate::ventana_chat::refrescar();
                    e.recargar(ubicacion);
                    match cuando {
                        Some(t) => {
                            let mut args = fluent_bundle::FluentArgs::new();
                            args.set(
                                "cuando",
                                crate::recordatorios::cuando_legible(
                                    t,
                                    pindesk_shell::entorno::ahora_local_ms(),
                                ),
                            );
                            e.decir(textos.t_args("tareas-recordare", &args));
                        }
                        None => e.decir(textos.t("tareas-sin-recordatorio")),
                    }
                }
                Ok(false) => e.recargar(ubicacion),
                Err(err) => {
                    tracing::warn!(?err, "tareas: no se pudo poner la hora");
                    e.decir(err.aviso(textos));
                }
            }
        }
        Accion::Nivel(li, fi, n) => {
            let (Some((l, f)), Some(n)) = (
                e.fila(li, fi).map(|(l, f)| (l.clone(), f.clone())),
                pindesk_frase::avisos::Nivel::de_numero(n),
            ) else {
                return true;
            };
            match crate::avisos_de_tareas::poner_nivel(raiz, &l.codigo, &f.crudo, n) {
                Ok(()) => {
                    e.niveles = crate::avisos_de_tareas::niveles(raiz);
                    let mut args = fluent_bundle::FluentArgs::new();
                    args.set("nivel", crate::avisos_de_tareas::rotulo(textos, n));
                    e.decir(textos.t_args("aviso-puesto", &args));
                }
                Err(err) => tracing::warn!(?err, "tareas: no se pudo poner el nivel de aviso"),
            }
        }
        Accion::FijarPin(li, fi) => {
            if let Some((l, f)) = e.fila(li, fi) {
                if super::pedir_pin(raiz, &l.proyecto, &l.codigo, f.indice) {
                    e.decir(textos.t("chat-pineado"));
                } else {
                    tracing::warn!("tareas: no contesta la ventana principal");
                }
            }
        }
        Accion::CopiarTexto(li, fi) => {
            let Some((_, f)) = e.fila(li, fi) else {
                return true;
            };
            match pindesk_codec::portapapeles::copiar_texto(&f.texto) {
                Ok(()) => e.decir(textos.t("tareas5-copiada")),
                Err(err) => tracing::warn!(?err, "tareas: no se pudo copiar el texto"),
            }
        }
        Accion::Apuntar => {
            if e.campo.texto().trim().is_empty() && e.campo.adjuntos.is_empty() {
                return true;
            }
            // Lo reconocido al escribir (17 y 18-oct-2026): urgencia,
            // #etiquetas y la hora de recordar salen del titulo y van como
            // marcas (`pindesk_frase::tarea`, el mismo parser que Flow).
            let ahora = super::frase::ahora();
            let frase = super::frase::leer(e.campo.texto(), ahora);
            let con_algo = !e.campo.imagenes().is_empty() || !e.campo.adjuntos.is_empty();
            let texto = super::frase::a_guardar(e.campo.texto(), con_algo, ahora);
            // Los adjuntos (la grabacion, los archivos del clip), como las
            // imagenes: fichas en el texto, delante de la hora.
            let (texto, imagenes) = e.campo.con_adjuntos(&texto);
            let hecho = match (&e.asignatura, &e.apuntar_en) {
                (Some(a), _) => {
                    crate::horario::asignaturas::apuntar(raiz, aparato, a, &texto, &imagenes)
                }
                (None, Some(l)) => super::apuntar_en(raiz, aparato, l, &texto, &imagenes)
                    .map(|m| (l.proyecto.clone(), m)),
                (None, None) => {
                    super::apuntar_con(raiz, aparato, &texto, &imagenes).and_then(|m| {
                        let ahora = pindesk_shell::entorno::ahora_utc_ms();
                        Ok((crate::pedidos::ficha_de(raiz, None, aparato, ahora)?.id, m))
                    })
                }
            };
            match hecho {
                Ok((proyecto, lista)) => {
                    // El nivel de aviso elegido en el selector, a la nueva.
                    if let Some(n) = e.nivel_nuevo.take()
                        && let Some(t) = pindesk_proyecto::mini::leer_tareas(&lista.texto).last()
                        && let Err(err) =
                            crate::avisos_de_tareas::poner_nivel(raiz, &lista.id, &t.texto, n)
                    {
                        tracing::warn!(?err, "tareas: no se pudo poner el nivel de aviso");
                    }
                    // Con hora: al vigia, y directamente su pin en la pantalla.
                    if frase.hora.is_some() {
                        crate::recordatorios::releer(raiz);
                        let n = pindesk_proyecto::mini::leer_tareas(&lista.texto).len();
                        if n > 0 {
                            super::pedir_pin(raiz, &proyecto, &lista.id, n - 1);
                        }
                    }
                    let mut args = fluent_bundle::FluentArgs::new();
                    args.set("tarea", e.campo.lo_que_se_lee());
                    args.set("lista", crate::pedidos::nombre_de_lista(&lista));
                    e.decir(textos.t_args("pedido-tarea-anadida", &args));
                    e.campo.vaciar();
                    crate::ventana_chat::refrescar();
                    e.recargar(ubicacion);
                }
                Err(err) => {
                    tracing::warn!(?err, "tareas: no se pudo apuntar");
                    e.decir(err.aviso(textos));
                }
            }
        }
        Accion::ApuntarEn(li) => {
            if let Some(l) = e.listas.get(li).cloned() {
                let nombres = crate::horario::asignaturas::nombres(raiz);
                elegir_destino(e, super::destino::de_la_lista(&l, &nombres));
                e.foco = Foco::Apuntar;
            }
        }
        Accion::Imagen(li, fi, k) => {
            let ruta = e.fila(li, fi).and_then(|(l, f)| e.ruta_de(l, f, k));
            // Una grabacion o un archivo (Android 0.280): se abre con su
            // programa (la grabacion suena en el reproductor de Windows).
            if let Some(r) = ruta
                .as_ref()
                .filter(|r| !pindesk_proyecto::adjuntos_de_tarea::es_imagen(&r.to_string_lossy()))
            {
                if let Err(err) = pindesk_shell::abrir::abrir(r) {
                    tracing::warn!(?err, "tareas: no se pudo abrir el adjunto");
                    e.decir(textos.t("tareas-adjunto-sin-app"));
                }
                return true;
            }
            match ruta {
                // Al `main`, como «Pinear» del chat: es quien tiene los pines.
                Some(r) if pindesk_shell::mensajero::enviar_ficheros(std::slice::from_ref(&r)) => {
                    e.decir(textos.t("chat-pineado"));
                }
                Some(r) => {
                    tracing::warn!(ruta = %r.display(), "tareas: no contesta la ventana principal")
                }
                None => e.decir(textos.t("tareas-imagen-no-esta")),
            }
        }
        Accion::Repartir(li, fi) => {
            e.foco = Foco::Tarjeta(li, fi);
            e.repartiendo = Some((li, fi));
            e.destino_elegido = 0;
        }
        Accion::SoltarMenu => e.repartiendo = None,
        Accion::Destino(di) => {
            let Some((li, fi)) = e.repartiendo else {
                return true;
            };
            let otra = e.otras().get(di).cloned();
            e.repartiendo = None;
            let (Some(desde), Some(hasta)) = (e.listas.get(li).cloned(), otra) else {
                return true;
            };
            let Some(fila) = desde.filas.get(fi).cloned() else {
                return true;
            };
            mover_tarea(e, &desde, &fila, &hasta, textos, ubicacion);
        }
        Accion::Marcar(li, fi) => {
            let Some(lista) = e.listas.get(li).cloned() else {
                return true;
            };
            let Some(fila) = lista.filas.get(fi).cloned() else {
                return true;
            };
            let hecha = !fila.hecha;
            match super::marcar(raiz, &lista, &fila, hecha) {
                Ok(true) => {
                    // Se guarda ya; lo que se queda quieto es la vista.
                    e.quietas.marcar(&lista.clave(), &fila.crudo, hecha);
                    crate::ventana_chat::refrescar();
                }
                Ok(false) => e.decir(textos.t("tareas-cambio")),
                Err(err) => {
                    tracing::warn!(?err, "tareas: no se pudo marcar");
                    e.decir(err.aviso(textos));
                }
            }
            // Se relee siempre: con lo escrito, o con lo que cambio fuera.
            e.recargar(ubicacion);
        }
        Accion::Quitar(li, fi) => {
            let Some((lista, fila)) = e.fila(li, fi).map(|(l, f)| (l.clone(), f.clone())) else {
                return true;
            };
            // Si el foco era suyo pasa a la de al lado (la de abajo, o la de
            // arriba si era la ultima): asi se quitan varias seguidas con Supr.
            let siguiente = if e.foco == Foco::Tarjeta(li, fi) {
                let orden = tarjetas::en_orden(&e.colocadas);
                orden
                    .iter()
                    .position(|&x| x == (li, fi))
                    .and_then(|p| {
                        orden
                            .get(p + 1)
                            .or_else(|| p.checked_sub(1).and_then(|q| orden.get(q)))
                    })
                    .and_then(|&(l, f)| e.fila(l, f))
                    .map(|(l, f)| (l.clave(), f.crudo.clone()))
            } else {
                None
            };
            match super::quitar(raiz, &lista, &fila) {
                Ok(Some(bloque)) => {
                    let mut args = fluent_bundle::FluentArgs::new();
                    let nombre = if fila.texto.is_empty() {
                        mini::ficha_de_imagen(1)
                    } else {
                        fila.texto.clone()
                    };
                    args.set("tarea", nombre);
                    e.decir(textos.t_args("tareas3-quitada", &args));
                    // Despues de `decir`, que suelta el «Deshacer» anterior:
                    // el aviso con su boton, y lo que deshace.
                    e.aviso = Some(Aviso::con_deshacer(
                        textos.t_args("tareas3-quitada", &args),
                        textos.t("tareas3-deshacer"),
                        Accion::Deshacer,
                    ));
                    e.deshacer = Some(Quitada {
                        proyecto: lista.proyecto.clone(),
                        codigo: lista.codigo.clone(),
                        indice: fila.indice,
                        bloque,
                    });
                    e.quietas.quitar(&lista.clave(), &fila.crudo);
                    crate::ventana_chat::refrescar();
                }
                Ok(None) => e.decir(textos.t("tareas3-cambio-quitar")),
                Err(err) => {
                    tracing::warn!(?err, "tareas: no se pudo quitar");
                    e.decir(err.aviso(textos));
                }
            }
            e.recargar(ubicacion);
            if let Some((l, f)) =
                siguiente.and_then(|(clave, crudo)| tarjetas::reubicar(&e.listas, &clave, &crudo))
            {
                e.foco = Foco::Tarjeta(l, f);
                e.seguir_foco = true;
            }
        }
        Accion::Deshacer => {
            let Some(q) = e.deshacer.take() else {
                return true;
            };
            let crudo = q
                .bloque
                .first()
                .map(|t| t.texto.clone())
                .unwrap_or_default();
            match super::reponer(raiz, &q.proyecto, &q.codigo, q.indice, &q.bloque) {
                Ok(()) => {
                    e.decir(textos.t("tareas3-repuesta"));
                    crate::ventana_chat::refrescar();
                }
                Err(err) => {
                    tracing::warn!(?err, "tareas: no se pudo devolver la tarea");
                    e.decir(err.aviso(textos));
                }
            }
            e.recargar(ubicacion);
            // La devuelta, con el foco: se ve donde volvio.
            let clave = format!("{}/{}", q.proyecto, q.codigo);
            if let Some((l, f)) = tarjetas::reubicar(&e.listas, &clave, &crudo) {
                e.foco = Foco::Tarjeta(l, f);
                e.seguir_foco = true;
            }
        }
        Accion::CompartirLista(li) => {
            let Some(lista) = e.listas.get(li).cloned() else {
                return true;
            };
            match crate::pedidos::mensaje_de(raiz, &lista.proyecto, &lista.codigo) {
                Ok(m) => crate::compartir::ventana::abrir(
                    crate::compartir::idioma_de(ubicacion),
                    ubicacion.clone(),
                    crate::compartir::Cosa::Mensajes {
                        raiz: raiz.to_path_buf(),
                        proyecto: lista.proyecto.clone(),
                        titulo: lista.titulo.clone(),
                        mensajes: vec![m],
                    },
                ),
                Err(err) => {
                    tracing::warn!(?err, "tareas: no se pudo leer la lista para compartirla");
                    e.decir(err.aviso(textos));
                }
            }
        }
        Accion::BorrarLista(li) => {
            let Some(lista) = e.listas.get(li).cloned() else {
                return true;
            };
            // Se lleva todas sus tareas y no tiene «Deshacer»: se pregunta,
            // con «No» por defecto, como al borrar mensajes en el chat.
            let mut args = fluent_bundle::FluentArgs::new();
            args.set("lista", lista.titulo.clone());
            args.set("chat", lista.chat.clone());
            args.set("n", lista.filas.len() as i64);
            let pregunta = textos.t_args("tareas3-borrar-lista-aviso", &args);
            let si = e.hwnd.is_some_and(|h| {
                pindesk_shell::confirmar_destructivo(
                    h,
                    &textos.t("tareas3-borrar-lista"),
                    &pregunta,
                )
            });
            if !si {
                return true;
            }
            match super::borrar_lista(raiz, &lista) {
                Ok(()) => {
                    e.decir(textos.t_args("tareas3-lista-borrada", &args));
                    e.abiertas.remove(&lista.clave());
                    crate::ventana_chat::refrescar();
                }
                Err(err) => {
                    tracing::warn!(?err, "tareas: no se pudo borrar la lista");
                    e.decir(err.aviso(textos));
                }
            }
            e.recargar(ubicacion);
        }
    }
    true
}

// ---------------------------------------------------------------- pintar

/// Donde va la caja de apuntar (debajo de la barra comun de arriba, que
/// lleva el buscador) y donde empieza el contenido desplazable, ya con la
/// escala: `(caja, contenido)`.
fn alturas(s: f32, con_chip: bool) -> (f32, f32) {
    let caja = crate::cabecera::ALTO * s
        + 12.0 * s
        + if con_chip {
            alto_chip(s) + 6.0 * s
        } else {
            0.0
        };
    (caja, caja + CAJA * s + 16.0 * s)
}

impl Estado {
    /// Si va el chip del padre encima de la caja de apuntar: con una tarea
    /// elegida como padre, apuntando (no corrigiendo ni con la lupa
    /// abierta), como el `ChipDePadre` de Android, que va con el campo.
    fn con_chip(&self) -> bool {
        self.sub_de.is_some() && self.corrigiendo.is_none() && self.entrada() == Foco::Apuntar
    }

    /// [`alturas`] de esta ventana, con o sin el chip del padre.
    fn alturas(&self, s: f32) -> (f32, f32) {
        alturas(s, self.con_chip())
    }
}

/// Los dos botones del conmutador de la vista, con su pista (y su atajo).
fn conmutador<'a>(
    vista: Vista,
    pistas: &'a [String; 2],
) -> [crate::cabecera::SegmentoIcono<'a, Accion>; 2] {
    let icono = |v: Vista| match v {
        Vista::Kanban => &mi::VIEW_KANBAN,
        Vista::Horario => &mi::CALENDAR_MONTH,
    };
    let [a, b] = Vista::TODAS;
    [(a, 0), (b, 1)].map(|(v, k)| crate::cabecera::SegmentoIcono {
        icono: icono(v),
        activo: vista == v,
        accion: Accion::Vista(v),
        pista: &pistas[k],
    })
}

/// Las pistas del conmutador, en el orden de `Vista::TODAS`.
fn pistas_del_conmutador(textos: &Catalogo) -> [String; 2] {
    Vista::TODAS.map(|v| {
        textos.t(match v {
            Vista::Kanban => "tareas5-vista-kanban",
            Vista::Horario => "tareas5-vista-horario",
        })
    })
}

/// **La vista Horario**: la barra comun (con el conmutador, «Domingo» y
/// «Como texto»), debajo el calendario semanal ([`Panel`]) con las tareas
/// con hora de la semana, y encima de todo lo suyo (la ficha, el aviso).
fn pintar_horario(e: &mut Estado, p: &Pintor, marco: Rect, s: f32, textos: &Catalogo) {
    let (w, h) = (marco.ancho as f32, marco.alto as f32);
    p.limpiar(pal().fondo);
    e.botones.vaciar();
    e.botones.zona(
        RectF {
            x: 0.0,
            y: 0.0,
            ancho: w,
            alto: h,
        },
        Accion::Fondo,
    );
    let (tareas, sitios) = e.tareas_con_hora();
    e.con_hora = sitios;
    let Some(hor) = e.horario.as_mut() else {
        return;
    };
    let arriba = crate::cabecera::ALTO * s + crate::v2::HUECO * s;
    // **Lo propio del horario, en su fila** (Android `PanelDelHorario`:
    // «Como texto» es un boton redondo a la derecha y el domingo un chip,
    // fuera de la cabecera): a la izquierda «Domingo», que se enciende y se
    // apaga, y a la derecha el lapiz de «Como texto». La cabecera se queda
    // como la de Android: la campana y el conmutador.
    let fila = 36.0 * s;
    let domingo = textos.t("horario-domingo");
    let con_domingo = hor.con_domingo();
    let ancho_d = ui::ancho_de_boton(p, false, &domingo, None, s);
    let r_domingo = RectF {
        x: MARGEN * s,
        y: arriba,
        ancho: ancho_d,
        alto: fila,
    };
    ui::boton_v2(
        p,
        &mut e.botones,
        r_domingo,
        Accion::HorarioDomingo,
        None,
        &domingo,
        None,
        Some(if con_domingo {
            crate::v2::pal().relleno
        } else {
            velo(0.08)
        }),
        if con_domingo {
            Color::BLANCO
        } else {
            pal().texto
        },
        s,
    );
    let r_texto = RectF {
        x: (w - MARGEN * s - fila).max(r_domingo.x + r_domingo.ancho + 8.0 * s),
        y: arriba,
        ancho: fila,
        alto: fila,
    };
    let sobre_texto = e.botones.encima(r_texto);
    p.rellenar_redondeado(
        r_texto,
        fila / 2.0,
        velo(if sobre_texto { 0.14 } else { 0.08 }),
    );
    p.icono(
        &mi::EDIT,
        crate::v2::geom::centrado((r_texto.x + fila / 2.0, r_texto.y + fila / 2.0), 18.0 * s),
        pal().texto,
    );
    e.botones.zona(r_texto, Accion::HorarioComoTexto);
    let arriba = arriba + fila + 8.0 * s;
    let area = RectF {
        x: 0.0,
        y: arriba,
        ancho: w,
        alto: (h - arriba).max(0.0),
    };
    hor.pintar(p, area, s, textos, &tareas);
    let titulo = textos.t("tareas-titulo");
    let subtitulo = hor.subtitulo(textos);
    let pistas = pistas_del_conmutador(textos);
    // Como en Android: la campana (sin lupa: el horario no busca) y el
    // conmutador.
    let cab = crate::cabecera::Cabecera {
        titulo: &titulo,
        subtitulo: &subtitulo,
        buscador: None,
        botones: vec![campana()],
        dia_noche: None,
        mover: Accion::Mover,
        cerrar: Accion::Cerrar,
    };
    crate::cabecera::pintar_con_iconos(
        p,
        &mut e.botones,
        w,
        s,
        &cab,
        &conmutador(e.vista, &pistas),
    );
    hor.pintar_encima(p, w, h, s, textos);
    let todo = RectF {
        x: 0.0,
        y: 0.0,
        ancho: w,
        alto: h,
    };
    pistas_de_la_barra(e, p, textos, todo, s);
    if sobre_texto {
        crate::v2::pista::pintar(p, r_texto, &textos.t("horario-como-texto"), todo, s);
    }
}

/// Los grupos que se ensenan, **quietos** (1-nov-2026): lo recien tachado
/// sigue arriba en su sitio, lo recien destachado sigue en «Hechas», y las
/// listas y sus tareas en el orden en que ya se veian (`Estado::quietas`).
/// Lo de todas las vistas: tarjetas, cuadrados y tablero salen de aqui.
fn grupos_quietos(e: &mut Estado, palabras: &[String]) -> Vec<tarjetas::Grupo> {
    let quietas = &mut e.quietas;
    let listas = &e.listas;
    let mut grupos = tarjetas::agrupar(listas, palabras, e.hoy, &|l, f| {
        quietas.sigue_arriba(&l.clave(), &f.crudo)
    });
    for g in &mut grupos {
        let Some(l) = listas.get(g.lista) else {
            continue;
        };
        let crudo = |i: &usize| l.filas.get(*i).map(|f| f.crudo.clone()).unwrap_or_default();
        quietas.ordenar_tareas(&l.clave(), &mut g.arriba, &mut g.hechas, crudo);
    }
    quietas.ordenar_listas(&mut grupos, |g| {
        listas.get(g.lista).map(Lista::clave).unwrap_or_default()
    });
    grupos
}

/// La pieza de la rejilla que queda bajo `raton`, con la geometria del
/// ultimo fotograma.
fn pieza_bajo(e: &Estado, raton: (f32, f32)) -> Option<tarjetas::Pieza> {
    let (area, arriba, m) = e.geo_encima?;
    if !dentro(area, raton) || e.repartiendo.is_some() {
        return None;
    }
    rejilla::pieza_en(&e.celdas, raton.0 - m, raton.1 - arriba + e.scroll)
}

fn pintar_todo(e: &mut Estado, p: &Pintor, marco: Rect, s: f32, textos: &Catalogo) {
    if e.prog.is_some() {
        return programadas_ui::pintar(e, p, marco, s, textos);
    }
    if e.vista == Vista::Horario && e.horario.is_some() {
        return pintar_horario(e, p, marco, s, textos);
    }
    let (w, h) = (marco.ancho as f32, marco.alto as f32);
    p.limpiar(pal().fondo);
    e.botones.vaciar();
    let todo = RectF {
        x: 0.0,
        y: 0.0,
        ancho: w,
        alto: h,
    };
    e.botones.zona(todo, Accion::Fondo);
    e.pista_de_jev = None;
    let m = MARGEN * s;
    let ancho = w - 2.0 * m;
    let (y_caja, arriba) = e.alturas(s);

    // Lo que sale y donde: agrupar, medir cada tarjeta y colocarlas en el
    // tablero.
    let palabras = tarjetas::palabras(e.buscar.texto());
    let buscando = !palabras.is_empty();
    e.quietas.buscar(e.buscar.texto());
    let mut grupos = grupos_quietos(e, &palabras);
    // Sin buscar, cada lista es una columna aunque este vacia: es donde se
    // suelta una tarea para empezar a llenarla (Android 0.279).
    {
        let orden: Vec<usize> = grupos.iter().map(|g| g.lista).collect();
        let todas = tk::con_las_vacias(
            &orden,
            e.listas.len(),
            tk::buscando(e.lupa, e.buscar.texto()),
        );
        let mut viejos = std::mem::take(&mut grupos);
        for li in todas {
            match viejos.iter().position(|g| g.lista == li) {
                Some(k) => grupos.push(viejos.swap_remove(k)),
                None => grupos.push(tarjetas::Grupo {
                    lista: li,
                    arriba: Vec::new(),
                    hechas: Vec::new(),
                }),
            }
        }
    }
    let mut columnas = Vec::new();
    let (colocadas, celdas, total) = {
        let abierta = |li: usize| {
            buscando
                || e.listas
                    .get(li)
                    .is_some_and(|l| e.abiertas.contains(&l.clave()))
        };
        match e.vista {
            Vista::Kanban => {
                let est: &Estado = e;
                let (c, cols, total) = kanban::disponer(
                    &grupos,
                    &abierta,
                    &mut |li, fi, lado| tarjeta::alto(est, p, li, fi, lado, s),
                    &kanban::Medidas {
                        ancho,
                        columna_min: COLUMNA_MIN * s,
                        columna_max: COLUMNA_MAX * s,
                        hueco: HUECO_REJILLA * s,
                        relleno: RELLENO_COLUMNA * s,
                        encabezado: ENCABEZADO * s,
                        pliegue: PLIEGUE * s,
                        entre_bandas: ENTRE_GRUPOS * s,
                        vacia: VACIA * s,
                        escala: s,
                    },
                );
                columnas = cols;
                (rejilla::colocadas(&c), c, total)
            }
            // El horario se pinta en `pintar_horario`; sin calendario (no
            // deberia pasar), nada.
            Vista::Horario => (Vec::new(), Vec::new(), 0.0),
        }
    };
    e.colocadas = colocadas;
    e.celdas = celdas;
    e.columnas = columnas;
    e.alto_contenido = total + 24.0 * s;
    // Al final del tablero, «＋ Nuevo grupo» y «Archivados: N» (Android
    // 0.280); tambien con el tablero vacio.
    let pie_grupos = e.vista == Vista::Kanban && !buscando;
    if pie_grupos {
        e.alto_contenido += PIE_GRUPOS * s;
    }
    let area = RectF {
        x: 0.0,
        y: arriba,
        ancho: w,
        alto: (h - arriba).max(0.0),
    };
    // Abierta desde una lista del chat: su encabezado arriba del todo.
    if let Some(k) = e.ir_a_lista.take()
        && let Some(li) = e.listas.iter().position(|l| l.clave() == k)
        && let Some(c) = e
            .colocadas
            .iter()
            .find(|c| c.pieza == tarjetas::Pieza::Encabezado(li))
    {
        e.scroll = (c.y - 8.0 * s).max(0.0);
    }
    if std::mem::take(&mut e.seguir_foco) {
        match e.foco {
            Foco::Tarjeta(li, fi) => {
                if let Some(c) = tarjetas::sitio_de(&e.colocadas, li, fi) {
                    e.scroll =
                        tarjetas::a_la_vista(c.y - 8.0 * s, c.alto + 16.0 * s, e.scroll, area.alto);
                }
            }
            _ => e.scroll = 0.0,
        }
    }
    e.scroll = e.scroll.clamp(0.0, (e.alto_contenido - area.alto).max(0.0));
    e.geo_encima = Some((area, arriba, m));
    e.encima = pieza_bajo(e, e.botones.raton);

    // El contenido, desplazable, ANTES que lo de arriba: asi la cabecera y
    // las cajas se apuntan despues y le ganan a una tarjeta que asome por
    // debajo.
    p.con_recorte(area, |p| {
        let y0 = arriba - e.scroll;
        if pie_grupos {
            let y_pie = if e.listas.is_empty() {
                area.y + 330.0 * s
            } else {
                y0 + total + 12.0 * s
            };
            pintar_pie_de_grupos(e, p, m, y_pie, s, textos);
        }
        if e.listas.is_empty() {
            let zona = RectF {
                x: m,
                y: area.y,
                ancho,
                alto: area.alto.min(320.0 * s),
            };
            crate::v2::vacio(p, zona, &mi::CHECKLIST, &textos.t("tareas-vacia"), s);
        } else if grupos.is_empty() {
            pintar_sin_resultados(e, p, m, area.y, ancho, s, textos);
        } else {
            // Cada pieza en su caja de ventana: la de la lista ocupa todo lo
            // ancho; la de la rejilla, la que le dio `rejilla::disponer`.
            let piezas: Vec<(tarjetas::Pieza, RectF)> = e
                .celdas
                .iter()
                .map(|c| {
                    let r = RectF {
                        x: m + c.caja.x,
                        y: y0 + c.caja.y,
                        ..c.caja
                    };
                    (c.pieza, r)
                })
                .collect();
            // El tablero: el fondo de cada columna, debajo de todo, y la
            // columna adonde iria la tarjeta arrastrada, resaltada.
            let arrastrada = e.agarre.filter(|a| a.arrastrando);
            if e.vista == Vista::Kanban {
                let (cx, cy) = al_contenido(e, e.botones.raton, s);
                let destino = arrastrada
                    .and_then(|a| kanban::destino_al_soltar(&e.columnas, a.lista, cx, cy));
                // **La columna limpia** (Android 0.279): sin fondo propio. Un
                // filo fino del color de su lista en la de adonde va lo
                // apuntado (Android `6e5fa0ff`, con mas de una) y, tenida de
                // su color, aquella sobre la que se lleva una tarjeta.
                let apuntada = e.lista_destino().filter(|_| !buscando);
                let n_cols = e.columnas.len();
                for col in &e.columnas {
                    let r = RectF {
                        x: m + col.caja.x,
                        y: y0 + col.caja.y,
                        ..col.caja
                    };
                    let sobre = destino == Some(col.lista);
                    let (color, _) = degradado_de_lista(e, col.lista);
                    let tinte = tk::tinte_de_columna(sobre);
                    let radio = crate::v2::RADIO_BOTON * s * 1.5;
                    if tinte > 0.0 {
                        p.rellenar_redondeado(r, radio, con_alfa(color, tinte));
                    }
                    if tk::filo_de_columna(apuntada == Some(col.lista), n_cols, sobre) {
                        p.trazar_redondeado(
                            encoger(r, 0.5 * s),
                            radio,
                            1.0 * s,
                            con_alfa(mezcla(color, Color::BLANCO, 0.25), 0.7),
                        );
                    }
                    // Vacia: «Suelta aquí», donde iria la primera tarjeta.
                    let vacia = grupos.iter().any(|g| {
                        g.lista == col.lista && g.arriba.is_empty() && g.hechas.is_empty()
                    });
                    if vacia {
                        let tam = 12.5 * s;
                        let (_, th) = p.medir_texto("Ag", tam);
                        p.texto_linea(
                            &textos.t("tareas6-suelta-aqui"),
                            r.x + RELLENO_COLUMNA * s + 8.0 * s,
                            r.y + ENCABEZADO * s + (VACIA * s - th) / 2.0,
                            tam,
                            (r.ancho - 2.0 * (RELLENO_COLUMNA + 8.0) * s).max(0.0),
                            con_alfa(pal().texto, 0.7),
                        );
                    }
                }
            }
            // La pila de un cuadrado asoma un poco por encima: se cuenta.
            let asoma = 2.0 * RESPIRO * s;
            let mut fantasma = None;
            for (pieza, r) in piezas {
                if r.y + r.alto < area.y || r.y - asoma > area.y + area.alto {
                    continue;
                }
                match pieza {
                    // El encabezado y el pliegue, en su caja: a todo lo ancho
                    // en la lista y la rejilla, del ancho de su columna en el
                    // tablero.
                    tarjetas::Pieza::Encabezado(li) => {
                        if let Some(g) = grupos.iter().find(|g| g.lista == li) {
                            pintar_encabezado(e, p, g, r.x, r.y, r.ancho, s, textos);
                        }
                    }
                    tarjetas::Pieza::Pliegue(li) => {
                        let n = grupos
                            .iter()
                            .find(|g| g.lista == li)
                            .map_or(0, |g| g.hechas.len());
                        pintar_pliegue(e, p, li, n, r.x, r.y, r.ancho, s, buscando, textos);
                    }
                    // La que se arrastra deja su hueco marcado y se pinta
                    // despues, bajo el raton.
                    tarjetas::Pieza::Tarjeta(li, fi)
                        if arrastrada.is_some_and(|a| (a.lista, a.fila) == (li, fi)) =>
                    {
                        p.rellenar_redondeado(r, crate::v2::RADIO_BOTON * s, velo(0.04));
                        p.trazar_discontinuo(encoger(r, 1.0 * s), 1.5 * s, velo(0.25));
                        fantasma = Some((li, fi, r));
                    }
                    // La tarjeta de Android, pendiente o hecha (tachada).
                    tarjetas::Pieza::Tarjeta(li, fi) => {
                        tarjeta::pintar(e, p, li, fi, r, s, &palabras, textos)
                    }
                }
            }
            // La tarjeta arrastrada, encima de todo y movida lo que se movio
            // el raton desde que se pulso.
            if let (Some(a), Some((li, fi, r))) = (arrastrada, fantasma) {
                let (dx, dy) = (e.botones.raton.0 - a.desde.0, e.botones.raton.1 - a.desde.1);
                let r = RectF {
                    x: r.x + dx,
                    y: r.y + dy,
                    ..r
                };
                p.rellenar_redondeado(
                    RectF {
                        x: r.x + 3.0 * s,
                        y: r.y + 6.0 * s,
                        ..r
                    },
                    crate::v2::RADIO_BOTON * s,
                    negro(0.35),
                );
                tarjeta::pintar(e, p, li, fi, r, s, &palabras, textos);
            }
        }
    });

    // Lo de arriba, tapando lo que se desplazo bajo ello: el fondo de la
    // caja de apuntar, la caja, y encima de todo la barra comun.
    p.rellenar(
        RectF {
            x: 0.0,
            y: 0.0,
            ancho: w,
            alto: arriba,
        },
        pal().fondo,
    );
    // El subtitulo dice cuantas listas hay (o, buscando, cuantas salen): lo
    // pendiente ya lo cuenta cada grupo en su encabezado, y repetirlo arriba
    // era decir dos veces lo mismo.
    // Como en Android: «N pendientes · M listas» (buscando, cuantas salen).
    let resumen = if buscando {
        let n: usize = grupos.iter().map(|g| g.arriba.len() + g.hechas.len()).sum();
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("n", n as i64);
        textos.t_args("tareas3-encontradas", &args)
    } else {
        let pendientes: usize = grupos
            .iter()
            .filter_map(|g| e.listas.get(g.lista).map(|l| g.pendientes(l)))
            .sum();
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("n", pendientes as i64);
        let cuenta = mayuscula_inicial(&textos.t_args("tareas3-pendientes", &args));
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("listas", e.listas.len() as i64);
        format!("{cuenta} · {}", textos.t_args("tareas5-subtitulo", &args))
    };
    // **Una sola entrada** (Android): con la lupa abierta, el buscador
    // ocupa el sitio de la caja de apuntar.
    if e.entrada() == Foco::Buscar {
        pintar_buscar(e, p, m, y_caja, ancho, s, textos);
    } else {
        if e.con_chip() {
            let y_chip = y_caja - 6.0 * s - alto_chip(s);
            pintar_chip_del_padre(e, p, m, y_chip, ancho, s, textos);
        }
        pintar_caja(e, p, m, y_caja, ancho, s, textos);
    }
    // **La cabecera de Android** (`TodasLasTareasActivity`, 11-dic-2026; el
    // dueño: «en Android no tiene tantos botones como acá»): el titulo con
    // su resumen y, a la derecha, la lupa (abre la busqueda en el sitio de
    // la caja; abierta, la lupa tachada la cierra), la campana (Programadas)
    // y el conmutador Kanban · Horario; luego la ✕ de la ventana. Sin el
    // telefono (la llamada con tu voz: microfono de la caja y clic derecho
    // en «Enviar», «Con mi voz») ni el reloj (clic derecho en «Enviar» o
    // Mayus+Intro), que Android tampoco tiene a la vista.
    let titulo = textos.t("tareas-titulo");
    let pistas = pistas_del_conmutador(textos);
    let lupa_abierta = e.entrada() == Foco::Buscar;
    let cab = crate::cabecera::Cabecera {
        titulo: &titulo,
        subtitulo: &resumen,
        buscador: None,
        botones: vec![
            crate::cabecera::Boton {
                icono: Some(if lupa_abierta {
                    &mi::SEARCH_OFF
                } else {
                    &mi::SEARCH
                }),
                rotulo: "",
                chapa: None,
                activo: lupa_abierta,
                accion: Accion::Lupa,
            },
            campana(),
        ],
        dia_noche: None,
        mover: Accion::Mover,
        cerrar: Accion::Cerrar,
    };
    crate::cabecera::pintar_con_iconos(
        p,
        &mut e.botones,
        w,
        s,
        &cab,
        &conmutador(e.vista, &pistas),
    );
    pistas_de_la_barra(e, p, textos, todo, s);

    if e.repartiendo.is_some() {
        pintar_eleccion(e, p, w, h, s, textos);
    } else {
        pintar_vista_de_ficha(e, p, w, s);
        // El porque de la prioridad de Jev, con el raton en su chapita.
        if let Some((ancla, texto)) = e.pista_de_jev.take() {
            crate::v2::pista::pintar(p, ancla, &texto, todo, s);
        }
    }

    // El aviso de abajo, el de todas las ventanas v2 (con su «Deshacer»
    // dentro cuando se acaba de quitar una tarea).
    if let Some(a) = &e.aviso {
        crate::v2::aviso::pintar(a, p, &mut e.botones, todo, s);
    }
}

/// **La campana** de la cabecera (Android: `NotificationsActive`, en el
/// tablero y en el horario): Programadas, lo que va a sonar.
fn campana() -> crate::cabecera::Boton<'static, Accion> {
    crate::cabecera::Boton {
        icono: Some(&mi::NOTIFICATIONS_ACTIVE),
        rotulo: "",
        chapa: None,
        activo: false,
        accion: Accion::Recordatorios,
    }
}

/// Las pistas de la lupa y la campana de la barra (son solo icono), donde
/// las dejo la barra comun.
fn pistas_de_la_barra(e: &Estado, p: &Pintor, textos: &Catalogo, todo: RectF, s: f32) {
    for (accion, clave) in [
        (Accion::Lupa, "tareas6-buscar"),
        (Accion::Recordatorios, "prog-pista"),
    ] {
        if let Some(r) = e.botones.zona_de(accion)
            && e.botones.encima(r)
        {
            crate::v2::pista::pintar(p, r, &textos.t(clave), todo, s);
        }
    }
}

/// La caja para apuntar: con el foco, lo que se escribe va a ella e Intro
/// lo apunta en el Inbox (o, corrigiendo, guarda la tarea corregida).
///
/// Sencilla a proposito (tareas-v5): a la izquierda el «+» (o el lapiz al
/// corregir), la pista «Nueva tarea…» y a la derecha el icono de imagen en
/// gris, que recuerda que Ctrl+V pega imagenes y, pulsado, deja elegirlas.
/// Antes la pista explicaba todo eso en una frase que no cabia.
fn pintar_caja(e: &mut Estado, p: &Pintor, x: f32, y: f32, ancho: f32, s: f32, textos: &Catalogo) {
    let caja = RectF {
        x,
        y,
        ancho,
        alto: CAJA * s,
    };
    let foco = e.foco == Foco::Apuntar;
    let borde = if foco {
        con_alfa(pal().acento, 0.6)
    } else if e.botones.encima(caja) {
        velo(0.2)
    } else {
        velo(0.1)
    };
    let radio = crate::v2::RADIO_TARJETA * s;
    p.rellenar_redondeado(caja, radio, borde);
    p.rellenar_redondeado(
        encoger(caja, 1.0 * s),
        radio - 1.0 * s,
        crate::v2::pal().caja,
    );
    e.botones.zona(caja, Accion::EnfocarApuntar);
    let tam = 15.0 * s;
    let (_, alto_linea) = p.medir_texto("Ag", tam);
    let ty = y + (caja.alto - alto_linea) / 2.0;
    let li = 18.0 * s;
    // Como en Android, lo escrito empieza a 14 del borde, sin «+» delante;
    // corrigiendo una tarea (F2, doble clic), el lapiz dice que se corrige.
    let mut tx = x + 14.0 * s;
    if e.corrigiendo.is_some() {
        p.icono(
            &mi::EDIT,
            RectF {
                x: tx,
                y: y + (caja.alto - li) / 2.0,
                ancho: li,
                alto: li,
            },
            pal().acento,
        );
        tx += li + 10.0 * s;
    }
    let limite = RectF {
        x: 0.0,
        y: 0.0,
        ancho: x + ancho + MARGEN * s,
        alto: 100_000.0,
    };

    // **Enviar** (Android `9605801d`, antes «Apuntar»): a la derecha del
    // todo, un boton redondo con el avion de papel, como el de mandar del
    // chat; sin nada escrito, apagado. Un clic (o Intro) apunta; el boton
    // derecho (o Mayus+Intro) apunta con recordatorio o con llamada.
    // Corrigiendo, el boton «Guardar» de siempre.
    let lado = crate::v2::BOTON * s;
    let hay_texto = !e.campo.texto().trim().is_empty();
    let mut sobre_enviar = None;
    let enviar_x = if e.corrigiendo.is_some() {
        if hay_texto {
            let rotulo = textos.t("tareas5-guardar");
            let intro = textos.t("tecla-intro");
            let bw = ui::ancho_de_boton(p, false, &rotulo, Some(&intro), s);
            let b = RectF {
                x: x + ancho - 4.0 * s - bw,
                y: y + 4.0 * s,
                ancho: bw,
                alto: caja.alto - 8.0 * s,
            };
            ui::boton_v2(
                p,
                &mut e.botones,
                b,
                Accion::Apuntar,
                None,
                &rotulo,
                Some(&intro),
                Some(crate::v2::pal().relleno),
                Color::BLANCO,
                s,
            );
            b.x - 4.0 * s
        } else {
            x + ancho - 2.0 * s
        }
    } else {
        let d = caja.alto - 10.0 * s;
        let b = RectF {
            x: x + ancho - 5.0 * s - d,
            y: y + 5.0 * s,
            ancho: d,
            alto: d,
        };
        let sobre = e.botones.encima(b);
        let fondo = match (hay_texto, sobre) {
            (true, true) => mezcla(crate::v2::pal().relleno, Color::BLANCO, 0.12),
            (true, false) => crate::v2::pal().relleno,
            (false, _) => velo(0.08),
        };
        p.rellenar_redondeado(b, d / 2.0, fondo);
        p.icono(
            &mi::SEND,
            crate::v2::geom::centrado((b.x + d / 2.0, b.y + d / 2.0), 18.0 * s),
            if hay_texto { Color::BLANCO } else { velo(0.35) },
        );
        e.botones.zona(b, Accion::Apuntar);
        if sobre {
            sobre_enviar = Some(b);
        }
        b.x - 2.0 * s
    };

    // A su izquierda, el microfono, y a la izquierda de este el clip: el
    // orden de Android (clip, microfono, enviar). 40 de objetivo, 18 de
    // dibujo. Sin el reloj de antes: la hora se pone como en Android, con
    // la pulsacion larga de «Enviar» (clic derecho o Mayus+Intro), o
    // escribiendola («mañana a las 10»).
    //
    // El microfono dicta la tarea y guarda la grabacion (Android
    // `46c5bec7`, 0.280); rojo mientras escucha.
    let mic = RectF {
        x: enviar_x - lado,
        y: y + (caja.alto - lado) / 2.0,
        ancho: lado,
        alto: lado,
    };
    let sobre_mic = e.botones.encima(mic);
    let escuchando = matches!(e.dictado, crate::lecciones::dictar::Dictado::Grabando(_));
    p.icono(
        &mi::MIC,
        crate::v2::geom::centrado((mic.x + lado / 2.0, mic.y + lado / 2.0), li),
        if escuchando {
            pal().rojo
        } else if e.dictado.activo() {
            pal().acento
        } else if sobre_mic {
            pal().texto
        } else {
            pal().gris
        },
    );
    e.botones.zona(mic, Accion::Dictar);
    // El clip (Android 0.280): imagen, archivo o captura.
    let imagen = RectF {
        x: mic.x - lado,
        ..mic
    };
    let sobre_imagen = e.botones.encima(imagen);
    p.icono(
        &mi::ATTACH_FILE,
        crate::v2::geom::centrado((imagen.x + lado / 2.0, imagen.y + lado / 2.0), li),
        if sobre_imagen {
            pal().texto
        } else {
            pal().gris
        },
    );
    e.botones.zona(imagen, Accion::ElegirImagen);
    let mut fin = imagen.x - 4.0 * s;
    // **Lo que va pegado y no es imagen** (Android 0.280: «lo pendiente se
    // ve encima del campo»; en el PC, como chapas a la izquierda de los
    // iconos): la grabacion «🎙 Grabación 0:12» y cada archivo con su nombre,
    // cada una con su ✕.
    for k in (0..e.campo.adjuntos.len()).rev() {
        let (ruta, _) = &e.campo.adjuntos[k];
        let nombre = ruta
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let audio = pindesk_proyecto::adjuntos_de_tarea::tipo(&nombre)
            == pindesk_proyecto::adjuntos_de_tarea::Tipo::Audio;
        let rotulo = if audio {
            format!("🎙 {}", textos.t("tareas-grabacion"))
        } else {
            format!("📄 {nombre}")
        };
        let tam_c = 12.5 * s;
        let alto_c = 26.0 * s;
        let aspa = 18.0 * s;
        let (rw, rh) = p.medir_texto(&rotulo, tam_c);
        let ancho_c = (10.0 * s + rw + 4.0 * s + aspa + 4.0 * s).min(150.0 * s);
        if fin - ancho_c < tx + 60.0 * s {
            break;
        }
        let chip = RectF {
            x: fin - ancho_c,
            y: y + (caja.alto - alto_c) / 2.0,
            ancho: ancho_c,
            alto: alto_c,
        };
        p.rellenar_redondeado(chip, alto_c / 2.0, con_alfa(pal().acento, 0.16));
        let x_aspa = chip.x + chip.ancho - 4.0 * s - aspa;
        p.texto_linea(
            &rotulo,
            chip.x + 10.0 * s,
            chip.y + (alto_c - rh) / 2.0,
            tam_c,
            (x_aspa - chip.x - 12.0 * s).max(0.0),
            pal().texto,
        );
        let objetivo = RectF {
            x: x_aspa - 2.0 * s,
            y: chip.y,
            ancho: aspa + 6.0 * s,
            alto: alto_c,
        };
        let sobre = e.botones.encima(objetivo);
        p.icono(
            &mi::CLOSE,
            crate::v2::geom::centrado((x_aspa + aspa / 2.0, chip.y + alto_c / 2.0), 12.0 * s),
            if sobre { pal().texto } else { pal().gris },
        );
        e.botones.zona(objetivo, Accion::QuitarAdjunto(k));
        fin = chip.x - 6.0 * s;
    }

    let hueco = (fin - tx).max(10.0);
    let recorte = RectF {
        x: tx,
        y,
        ancho: hueco,
        alto: caja.alto,
    };
    // Lo escrito, con la caja comun: sus fichas como chapas y la rayita
    // donde se escribe. Vacia, la pista 3 px a la derecha de la rayita:
    // pegada a ella parecia que la rayita era su primera letra.
    pintar_texto_de_la_caja(e, p, recorte, tx, hueco, foco, s);
    if e.campo.texto().is_empty() {
        let pista = match &e.corrigiendo {
            _ if e.dictado.activo() => e.dictado.estado(textos).unwrap_or_default(),
            None if e.sub_de.is_some() => {
                let mut a = fluent_bundle::FluentArgs::new();
                a.set(
                    "tarea",
                    e.sub_de
                        .as_ref()
                        .map(|d| d.nombre.clone())
                        .unwrap_or_default(),
                );
                textos.t_args("tareas-sub-pista", &a)
            }
            Some(_) => textos.t("tareas5-corregir-pista"),
            None if e.asignatura.is_some() => {
                let mut a = fluent_bundle::FluentArgs::new();
                a.set("asignatura", e.asignatura.clone().unwrap_or_default());
                textos.t_args("tareas-apuntar-en-asignatura", &a)
            }
            // Siempre dice adonde ira: la columna en la que se esta.
            None => match e.nombre_del_destino() {
                Some(lista) => {
                    let mut a = fluent_bundle::FluentArgs::new();
                    a.set("lista", lista);
                    textos.t_args("tareas-apuntar-en-pista", &a)
                }
                None => textos.t("tareas5-apuntar-pista"),
            },
        };
        p.texto_linea(&pista, tx + 3.0 * s, ty, tam, hueco - 3.0 * s, pal().gris);
    }
    if sobre_imagen {
        crate::v2::pista::pintar(p, imagen, &textos.t("tareas5-imagen-pista"), limite, s);
    }
    if sobre_mic {
        crate::v2::pista::pintar(p, mic, &textos.t("tareas-dictar-pista"), limite, s);
    }
    if let Some(b) = sobre_enviar {
        crate::v2::pista::pintar(p, b, &textos.t("tareas-enviar-pista"), limite, s);
    }
}

/// **El chip del padre, encima de la caja** (Android `ChipDePadre`:
/// «↳ Subtarea de «Práctica 4»  ✕», en su propia fila sobre el campo):
/// dice adonde va lo que se escriba; su ✕ lo suelta (como Esc). En `y`, de
/// `alto_chip(s)` de alto y como mucho `ancho` de ancho.
fn pintar_chip_del_padre(
    e: &mut Estado,
    p: &Pintor,
    x: f32,
    y: f32,
    ancho: f32,
    s: f32,
    textos: &Catalogo,
) {
    let Some(d) = e.sub_de.as_ref() else {
        return;
    };
    let mut a = fluent_bundle::FluentArgs::new();
    a.set(
        "tarea",
        d.nombre.trim().chars().take(60).collect::<String>(),
    );
    let rotulo = textos.t_args("tareas-padre-chip", &a);
    let tam = 13.0 * s;
    let (rw, rh) = p.medir_texto(&rotulo, tam);
    let alto_c = alto_chip(s);
    let aspa = 36.0 * s;
    let ancho_c = (12.0 * s + rw + 2.0 * s + aspa).min(ancho);
    let chip = RectF {
        x,
        y,
        ancho: ancho_c,
        alto: alto_c,
    };
    p.rellenar_redondeado(chip, alto_c / 2.0, con_alfa(pal().acento, 0.14));
    p.trazar_redondeado(chip, alto_c / 2.0, 1.0 * s, con_alfa(pal().acento, 0.55));
    let x_aspa = chip.x + chip.ancho - aspa;
    p.texto_linea(
        &rotulo,
        chip.x + 12.0 * s,
        chip.y + (alto_c - rh) / 2.0,
        tam,
        (x_aspa - chip.x - 14.0 * s).max(0.0),
        pal().acento,
    );
    let objetivo = RectF {
        x: x_aspa,
        y: chip.y,
        ancho: aspa,
        alto: alto_c,
    };
    let sobre = e.botones.encima(objetivo);
    p.icono(
        &mi::CLOSE,
        crate::v2::geom::centrado((x_aspa + aspa / 2.0, chip.y + alto_c / 2.0), 16.0 * s),
        if sobre { pal().texto } else { pal().acento },
    );
    e.botones.zona(objetivo, Accion::SoltarPadre);
    if sobre {
        let limite = RectF {
            x: 0.0,
            y: 0.0,
            ancho: x + ancho + MARGEN * s,
            alto: 100_000.0,
        };
        crate::v2::pista::pintar(p, objetivo, &textos.t("tareas-padre-quitar"), limite, s);
    }
}

/// El alto del chip del padre, y lo que deja debajo antes de la caja.
fn alto_chip(s: f32) -> f32 {
    30.0 * s
}

/// **El buscador en el sitio de la caja** (Android: la lupa de la cabecera
/// cambia la entrada de apuntar por la de buscar; una sola entrada). La
/// lupa, el texto con su cursor, la pista «Buscar tareas…» y, con algo
/// escrito, la ✕ que lo borra.
fn pintar_buscar(
    e: &mut Estado,
    p: &Pintor,
    x: f32,
    y: f32,
    ancho: f32,
    s: f32,
    textos: &Catalogo,
) {
    let caja = RectF {
        x,
        y,
        ancho,
        alto: CAJA * s,
    };
    let foco = e.foco == Foco::Buscar;
    let borde = if foco {
        con_alfa(pal().acento, 0.6)
    } else if e.botones.encima(caja) {
        velo(0.2)
    } else {
        velo(0.1)
    };
    let radio = crate::v2::RADIO_TARJETA * s;
    p.rellenar_redondeado(caja, radio, borde);
    p.rellenar_redondeado(
        encoger(caja, 1.0 * s),
        radio - 1.0 * s,
        crate::v2::pal().caja,
    );
    e.botones.zona(caja, Accion::EnfocarBuscar);
    let li = 18.0 * s;
    p.icono(
        &mi::SEARCH,
        RectF {
            x: x + 14.0 * s,
            y: y + (caja.alto - li) / 2.0,
            ancho: li,
            alto: li,
        },
        if foco { pal().acento } else { pal().gris },
    );
    let tx = x + 14.0 * s + li + 10.0 * s;
    let texto = e.buscar.texto().to_string();
    let derecha = if texto.is_empty() {
        12.0 * s
    } else {
        let l = 32.0 * s;
        let xr = RectF {
            x: x + ancho - 6.0 * s - l,
            y: y + (caja.alto - l) / 2.0,
            ancho: l,
            alto: l,
        };
        if e.botones.encima(xr) {
            p.rellenar_redondeado(xr, 8.0 * s, velo(0.08));
        }
        p.icono(&mi::CLOSE, encoger(xr, 8.0 * s), pal().gris);
        e.botones.zona(xr, Accion::VaciarBusqueda);
        l + 10.0 * s
    };
    let campo = RectF {
        x: tx,
        y,
        ancho: (x + ancho - derecha - tx).max(0.0),
        alto: caja.alto,
    };
    let tam = 15.0 * s;
    let (_, th) = p.medir_texto("Ag", tam);
    let ty = y + (caja.alto - th) / 2.0;
    let pos = e.buscar.pos().min(texto.len());
    p.con_recorte(campo, |p| {
        if texto.is_empty() {
            p.texto_linea(
                &textos.t("tareas6-buscar"),
                tx,
                ty,
                tam,
                campo.ancho,
                pal().gris,
            );
        } else {
            p.texto(&texto, tx, ty, tam, pal().texto);
        }
        if foco {
            let cx = if texto.is_empty() {
                0.0
            } else {
                let mut con_marca = texto.clone();
                con_marca.insert(pos, '\u{200B}');
                let i = texto[..pos].encode_utf16().count() as u32;
                p.cajas_de_trozo(&con_marca, tam, 100_000.0, &[], i, 1)
                    .first()
                    .map_or(0.0, |b| b.x)
            };
            p.linea((tx + cx, ty), (tx + cx, ty + th), 1.5 * s, pal().acento);
        }
    });
}

/// `texto` con su primera letra en mayuscula («3 pendientes» sigue igual;
/// «nada pendiente», «Nada pendiente»).
fn mayuscula_inicial(texto: &str) -> String {
    let mut letras = texto.chars();
    match letras.next() {
        Some(c) => c.to_uppercase().chain(letras).collect(),
        None => String::new(),
    }
}

/// Lo escrito en la caja (`CajaLinea::pintar_con_fichas`): el texto, cada
/// ficha de imagen como una chapa, lo elegido y la rayita. Apunta donde quedo
/// cada chapa, para ensenar su imagen con el raton encima.
#[allow(clippy::too_many_arguments)] // estado, pintor, recorte, sitio, hueco, foco y escala
fn pintar_texto_de_la_caja(
    e: &mut Estado,
    p: &Pintor,
    recorte: RectF,
    tx: f32,
    hueco: f32,
    foco: bool,
    s: f32,
) {
    let fichas: Vec<(std::ops::Range<usize>, PathBuf)> = e
        .campo
        .fichas()
        .into_iter()
        .map(|(r, _, peg)| (r, peg.ruta.clone()))
        .collect();
    let rangos: Vec<std::ops::Range<usize>> = fichas.iter().map(|(r, _)| r.clone()).collect();
    // El hueco del texto: un poco de aire a la derecha para que la rayita
    // al final no quede pegada al boton.
    let texto = RectF {
        x: tx,
        ancho: (hueco - 4.0 * s).max(1.0),
        ..recorte
    };
    let chapas = e.campo.caja.pintar_con_fichas(
        p,
        texto,
        texto,
        15.0 * s,
        "",
        &crate::caja_texto::Colores {
            texto: pal().texto,
            invitacion: pal().gris,
            seleccion: con_alfa(pal().acento, 0.35),
            rayita: pal().acento,
        },
        foco,
        Instant::now(),
        Some(&crate::caja_texto::Fichas {
            rangos: &rangos,
            fondo: ficha_fondo(),
            letra: ficha_letra(),
            radio: crate::v2::RADIO_CHAPA * s,
        }),
    );
    // Solo las chapas que se ven: las corridas fuera no ensenan nada.
    e.fichas_pintadas = chapas
        .into_iter()
        .zip(fichas)
        .filter(|(c, _)| c.x + c.ancho > recorte.x && c.x < recorte.x + recorte.ancho)
        .map(|(c, (_, ruta))| (c, ruta))
        .collect();
}

/// La imagen de la ficha que tiene el raton encima, en un recuadro debajo
/// de ella, entera y con su proporcion.
fn pintar_vista_de_ficha(e: &Estado, p: &Pintor, w: f32, s: f32) {
    let Some((chapa, ruta)) = e.fichas_pintadas.iter().find(|(r, _)| e.botones.encima(*r)) else {
        return;
    };
    let Some((b, iw, ih)) = e.minis.ya(ruta) else {
        return;
    };
    let lado = VISTA * s;
    let f = (lado / iw.max(1) as f32).min(lado / ih.max(1) as f32);
    let (dw, dh) = (iw as f32 * f, ih as f32 * f);
    let pad = 6.0 * s;
    let x = chapa.x.min(w - dw - 2.0 * pad - 8.0 * s).max(8.0 * s);
    let marco = RectF {
        x,
        y: chapa.y + chapa.alto + 8.0 * s,
        ancho: dw + 2.0 * pad,
        alto: dh + 2.0 * pad,
    };
    p.rellenar_redondeado(marco, crate::v2::RADIO_BOTON * s, crate::v2::pal().caja);
    p.bitmap_con(
        b,
        RectF {
            x: marco.x + pad,
            y: marco.y + pad,
            ancho: dw,
            alto: dh,
        },
        None,
        pindesk_render::Interpolacion::Lineal,
    );
}

/// La eleccion del grupo adonde mover una tarea del Inbox: un velo que la
/// cierra al pulsarlo y, encima, una tarjeta flotante con un renglon por
/// grupo (su titulo y su chat). Las flechas eligen e Intro mueve.
fn pintar_eleccion(e: &mut Estado, p: &Pintor, w: f32, h: f32, s: f32, textos: &Catalogo) {
    let Some((li, fi)) = e.repartiendo else {
        return;
    };
    let tarea = e
        .fila(li, fi)
        .map(|(_, f)| f.texto.clone())
        .unwrap_or_default();
    let todo = RectF {
        x: 0.0,
        y: 0.0,
        ancho: w,
        alto: h,
    };
    p.rellenar(todo, negro(0.55));
    e.botones.zona(todo, Accion::SoltarMenu);
    let renglon = 48.0 * s;
    let pad = 16.0 * s;
    let ancho = (w - 2.0 * MARGEN * s).min(460.0 * s);
    let cabeza = 52.0 * s;
    let pie = 40.0 * s;
    let otras = e.otras();
    let cuantos = otras.len().max(1);
    let alto = (cabeza + cuantos as f32 * renglon + pie).min(h - 80.0 * s);
    let caja = RectF {
        x: (w - ancho) / 2.0,
        y: ((h - alto) / 2.0).max(40.0 * s),
        ancho,
        alto,
    };
    // Lo flotante del v2: radio 14 y un canto de blanco al 10 %.
    let radio = crate::v2::RADIO_FLOTANTE * s;
    p.rellenar_redondeado(encoger(caja, -s), radio + 1.0 * s, velo(0.1));
    p.rellenar_redondeado(caja, radio, crate::v2::pal().caja);
    // La tarjeta se traga sus clics: fuera de un renglon no cierra.
    e.botones.zona(caja, Accion::Fondo);
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("tarea", tarea);
    p.texto_linea(
        &textos.t_args("tareas-mover-titulo", &args),
        caja.x + pad,
        caja.y + 16.0 * s,
        15.0 * s,
        caja.ancho - 2.0 * pad,
        pal().texto,
    );
    // Abajo, los atajos: «↑↓ Intro» elige, «Esc» cierra.
    let yc = caja.y + caja.alto - pie / 2.0;
    let mut xx = caja.x + pad;
    for (t, rotulo) in [
        ("↑↓".to_string(), None),
        (
            textos.t("tecla-intro"),
            Some(textos.t("tareas3-mover-intro")),
        ),
        ("Esc".to_string(), Some(textos.t("tareas3-mover-esc"))),
    ] {
        xx += ui::chapa(p, &t, xx, yc, crate::v2::pal().cuerpo, pal().caja, s) + 6.0 * s;
        if let Some(r) = rotulo {
            let (rw, rh) = p.medir_texto(&r, 12.5 * s);
            p.texto(&r, xx, yc - rh / 2.0, 12.5 * s, pal().gris);
            xx += rw + 14.0 * s;
        }
    }
    if otras.is_empty() {
        p.texto_ajustado(
            &textos.t("tareas-sin-grupos"),
            caja.x + pad,
            caja.y + cabeza,
            13.5 * s,
            caja.ancho - 2.0 * pad,
            pal().gris,
        );
        return;
    }
    let vista = RectF {
        y: caja.y + cabeza,
        alto: caja.alto - cabeza - pie,
        ..caja
    };
    let elegido = e.destino_elegido.min(otras.len() - 1);
    // Lo elegido con las flechas siempre a la vista.
    let corrido = ((elegido + 1) as f32 * renglon - vista.alto).max(0.0);
    p.con_recorte(vista, |p| {
        for (di, d) in otras.iter().enumerate() {
            let r = RectF {
                x: caja.x + 6.0 * s,
                y: vista.y + di as f32 * renglon - corrido,
                ancho: caja.ancho - 12.0 * s,
                alto: renglon,
            };
            if r.y > vista.y + vista.alto || r.y + r.alto < vista.y {
                continue;
            }
            if di == elegido {
                p.rellenar_redondeado(r, 8.0 * s, con_alfa(pal().acento, 0.22));
            } else if e.botones.encima(r) {
                p.rellenar_redondeado(r, 8.0 * s, velo(0.06));
            }
            p.texto_linea(
                &d.titulo,
                r.x + pad - 6.0 * s,
                r.y + 6.0 * s,
                14.5 * s,
                r.ancho - 2.0 * pad,
                pal().texto,
            );
            p.texto_linea(
                &d.chat,
                r.x + pad - 6.0 * s,
                r.y + 26.0 * s,
                12.0 * s,
                r.ancho - 2.0 * pad,
                pal().gris,
            );
        }
    });
    for di in 0..otras.len() {
        let r = RectF {
            x: caja.x + 6.0 * s,
            y: vista.y + di as f32 * renglon - corrido,
            ancho: caja.ancho - 12.0 * s,
            alto: renglon,
        };
        if r.y < vista.y - 1.0 || r.y + r.alto > vista.y + vista.alto + 1.0 {
            continue;
        }
        e.botones.zona(r, Accion::Destino(di));
    }
}

/// Buscando sin nada que coincida: el estado vacio comun con lo que se
/// busco, como buscar mejor y un boton para vaciar la busqueda (o Esc).
fn pintar_sin_resultados(
    e: &mut Estado,
    p: &Pintor,
    x: f32,
    y: f32,
    ancho: f32,
    s: f32,
    textos: &Catalogo,
) {
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("busqueda", ui::corto(e.buscar.texto().trim(), 40));
    let titulo = textos.t_args("tareas3-sin-resultados", &args);
    let zona = RectF {
        x,
        y,
        ancho,
        alto: 220.0 * s,
    };
    crate::v2::vacio(p, zona, &mi::SEARCH, &titulo, s);
    let mut y = zona.y + zona.alto;
    let anch = ancho.min(460.0 * s);
    let pista = textos.t("tareas3-sin-resultados-pista");
    let tam = crate::v2::LETRA_SECUNDARIO * s;
    let (pw, ph) = p.medir_texto_ajustado(&pista, tam, anch);
    p.texto_ajustado(&pista, x + (ancho - pw) / 2.0, y, tam, anch, pal().gris);
    y += ph + 18.0 * s;
    let rotulo = textos.t("tareas3-vaciar-busqueda");
    let bw = ui::ancho_de_boton(p, false, &rotulo, Some("Esc"), s);
    let b = RectF {
        x: x + (ancho - bw) / 2.0,
        y,
        ancho: bw,
        alto: crate::v2::BOTON * s,
    };
    ui::boton_v2(
        p,
        &mut e.botones,
        b,
        Accion::VaciarBusqueda,
        None,
        &rotulo,
        Some("Esc"),
        Some(crate::v2::pal().caja),
        pal().texto,
        s,
    );
}

/// La columna del tablero de una accion: la de la tarea (o subtarea) que se
/// toca, la del pliegue de sus hechas. Lo que no es de una columna, nada.
fn columna_de_accion(a: Accion) -> Option<usize> {
    match a {
        Accion::Plegar(li) => Some(li),
        otra => tarea_de(otra).map(|(li, _)| li),
    }
}

/// **El destino sigue a la columna `li`** (Android `6e5fa0ff`, «lo apuntado
/// va a la tarjeta que se ve, sin desplegable»): en el escritorio se ven
/// todas, asi que la que cuenta es aquella en la que se esta, la del ultimo
/// clic o la del foco del teclado. Solo en el tablero y sin corregir nada.
fn seguir_destino(e: &mut Estado, li: usize, raiz: &std::path::Path) {
    if e.vista != Vista::Kanban || e.corrigiendo.is_some() || e.lista_destino() == Some(li) {
        return;
    }
    let Some(l) = e.listas.get(li).cloned() else {
        return;
    };
    let nombres = crate::horario::asignaturas::nombres(raiz);
    elegir_destino(e, super::destino::de_la_lista(&l, &nombres));
}

/// **Un clic en una tarea (o en su subtarea `k`) la elige como padre**
/// (Android `9605801d`): lo que se escriba en la caja ira dentro, una tras
/// otra; en la elegida, la suelta. Lo hecho no se elige. Elegida, se escribe:
/// el foco va a la caja.
fn elegir_padre(e: &mut Estado, li: usize, fi: usize, k: Option<usize>) {
    let Some((l, f)) = e.fila(li, fi).map(|(l, f)| (l.clone(), f.clone())) else {
        return;
    };
    let (indice, crudo, nombre, hecha) = match k {
        Some(k) => match f.subtareas.get(k) {
            Some(sub) => (sub.indice, sub.crudo.clone(), sub.texto.clone(), sub.hecha),
            None => return,
        },
        None => (f.indice, f.crudo.clone(), f.texto.clone(), f.hecha),
    };
    if hecha || f.hecha {
        return;
    }
    let tocada = Padre {
        lista: l.clave(),
        indice,
        crudo: crudo.clone(),
    };
    let actual = e.sub_de.as_ref().map(SubDe::padre);
    if tareas_padre::alternar(actual.as_ref(), tocada).is_some() {
        e.soltar_correccion();
        e.repartiendo = None;
        let nombre = super::frase::a_la_vista(&nombre, None).texto;
        e.sub_de = Some(SubDe {
            lista: l,
            indice,
            crudo,
            nombre: if nombre.trim().is_empty() {
                f.texto
            } else {
                nombre
            },
        });
        e.foco = Foco::Apuntar;
    } else {
        e.sub_de = None;
        e.foco = Foco::Tarjeta(li, fi);
    }
}

/// Lo elegido con el «＋» de una lista o con un clic en su columna: adonde
/// va lo que se apunte en la caja. La tarea elegida como padre, si es de
/// otra lista, se suelta.
fn elegir_destino(e: &mut Estado, d: super::destino::Destino) {
    use super::destino::Destino;
    match d {
        Destino::Inbox => {
            e.asignatura = None;
            e.apuntar_en = None;
        }
        Destino::Asignatura(n) => {
            e.asignatura = Some(n);
            e.apuntar_en = None;
        }
        Destino::Lista(k) => {
            e.asignatura = None;
            e.apuntar_en = e
                .listas
                .iter()
                .chain(&e.destinos)
                .find(|l| l.clave() == k)
                .cloned();
        }
    }
    let ahora = e
        .lista_destino()
        .and_then(|li| e.listas.get(li))
        .map(Lista::clave);
    if e.sub_de
        .as_ref()
        .is_some_and(|d| Some(d.lista.clave()) != ahora)
    {
        e.sub_de = None;
    }
}

/// **El encabezado de una columna, como en Android** (`EncabezadoFila`, 8-dic-2026:
/// «sin fondo propio; el título en negrita, como un título, y que no se
/// corte tan pronto»): la barrita del color de la lista, el nombre en
/// negrita en hasta dos renglones y debajo, en pequeño, el chat (si no se
/// llama igual) y cuantas quedan; el «＋» a la derecha. Con el raton
/// encima, ademas, compartir y borrar la lista (lo del PC).
#[allow(clippy::too_many_arguments)] // estado, pintor, grupo, sitio, escala y textos
/// Lo alto del pie del tablero con «＋ Nuevo grupo» y «Archivados: N».
const PIE_GRUPOS: f32 = 56.0;

/// **El pie del tablero** (Android 0.280, `GruposDelKanban`): «＋ Nuevo
/// grupo» y, si hay, «Archivados: N», que abre la lista para recuperarlos.
fn pintar_pie_de_grupos(e: &mut Estado, p: &Pintor, x: f32, y: f32, s: f32, textos: &Catalogo) {
    let alto = 36.0 * s;
    let nuevo = textos.t("kanban-nuevo-grupo");
    let w = ui::ancho_de_boton(p, true, &nuevo, None, s);
    let b = RectF {
        x,
        y,
        ancho: w,
        alto,
    };
    ui::boton_v2(
        p,
        &mut e.botones,
        b,
        Accion::NuevoGrupo,
        Some(&mi::ADD),
        &nuevo,
        None,
        Some(velo(0.06)),
        pal().texto,
        s,
    );
    if !e.archivadas.is_empty() {
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("n", e.archivadas.len() as i64);
        let rotulo = textos.t_args("kanban-archivados", &a);
        let w2 = ui::ancho_de_boton(p, false, &rotulo, None, s);
        let b2 = RectF {
            x: b.x + b.ancho + 10.0 * s,
            ancho: w2,
            ..b
        };
        ui::boton_v2(
            p,
            &mut e.botones,
            b2,
            Accion::Archivados,
            None,
            &rotulo,
            None,
            None,
            con_alfa(pal().texto, 0.8),
            s,
        );
    }
}

fn pintar_encabezado(
    e: &mut Estado,
    p: &Pintor,
    g: &tarjetas::Grupo,
    x: f32,
    y: f32,
    ancho: f32,
    s: f32,
    textos: &Catalogo,
) {
    let Some(l) = e.listas.get(g.lista).cloned() else {
        return;
    };
    let alto = ENCABEZADO * s;
    let cy = y + alto / 2.0;
    // A la derecha, el «＋» (1-nov-2026): lo que se apunte en la caja va a
    // esta lista.
    let lado = ASPA * s;
    let mas = RectF {
        x: x + ancho - 2.0 * s - lado,
        y: cy - lado / 2.0,
        ancho: lado,
        alto: lado,
    };
    crate::v2::boton_icono(
        p,
        &mut e.botones,
        mas,
        Accion::ApuntarEn(g.lista),
        &mi::ADD,
        false,
        false,
        s,
    );
    let mut derecha = mas.x;
    if e.encima == Some(tarjetas::Pieza::Encabezado(g.lista)) {
        // El «⋮» del grupo (Android 0.280): su uso y «Archivar ahora». El
        // Inbox no lo tiene: nunca se archiva.
        let mut botones = vec![
            (Accion::BorrarLista(g.lista), &mi::DELETE),
            (Accion::CompartirLista(g.lista), &mi::IOS_SHARE),
        ];
        if !super::es_inbox(&l) {
            botones.insert(0, (Accion::MenuGrupo(g.lista), &mi::MORE_VERT));
        }
        for (accion, icono) in botones {
            let r = RectF {
                x: derecha - 2.0 * s - lado,
                ..mas
            };
            crate::v2::boton_icono(p, &mut e.botones, r, accion, icono, false, false, s);
            derecha = r.x;
        }
    }
    // Su color: la barrita delante del nombre.
    let (color_grupo, _) = degradado_de_lista(e, g.lista);
    let bx = x + 6.0 * s;
    p.rellenar_redondeado(
        RectF {
            x: bx,
            y: cy - 11.0 * s,
            ancho: 5.0 * s,
            alto: 22.0 * s,
        },
        3.0 * s,
        mezcla(color_grupo, Color::BLANCO, 0.15),
    );
    let mut tx = bx + 5.0 * s + 10.0 * s;
    let libre = (derecha - 4.0 * s - tx).max(0.0);
    // De un chat compartido: la insignia verde delante del nombre, y la
    // inicial de quien la apunto si no fui yo (Android `MarcaDeCompartida`).
    let tam = LETRA_ENCABEZADO * s;
    let (_, renglon) = p.medir_texto("Ag", tam);
    let insignia = 16.0 * s;
    let mut marcas = 0.0;
    if e.compartida(g.lista) {
        marcas += insignia + 4.0 * s;
    }
    let autor = e.autor(g.lista).map(str::to_string);
    if autor.is_some() {
        marcas += insignia + 4.0 * s;
    }
    let ancho_titulo = (libre - marcas).max(0.0);
    let titulo = if l.titulo.trim().is_empty() {
        textos.t("tareas-titulo")
    } else {
        l.titulo.clone()
    };
    let titulo = rejilla::recortar_a_renglones(&titulo, renglon * 2.0 + 1.0, &mut |t| {
        ui::medir_negrita(p, t, tam, ancho_titulo).1
    });
    let (_, th) = ui::medir_negrita(p, &titulo, tam, ancho_titulo);
    // Debajo: el chat (si no se llama igual que la lista) y cuantas quedan.
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("n", g.pendientes(&l) as i64);
    let cuenta = textos.t_args("tareas3-pendientes", &args);
    let con_chat = !super::es_inbox(&l)
        && !l.chat.trim().is_empty()
        && !pindesk_ui::tarjeta_kanban::mismo_nombre(&l.titulo, &l.chat);
    let segunda = if con_chat {
        format!("{}  ·  {cuenta}", l.chat)
    } else {
        cuenta
    };
    let tam2 = LETRA_ENCABEZADO_PIE * s;
    let (_, h2) = p.medir_texto("Ag", tam2);
    let arriba = cy - (th + 2.0 * s + h2) / 2.0;
    if e.compartida(g.lista) {
        crate::ventana_chat::pintar_insignia_compartido(
            p,
            RectF {
                x: tx,
                y: arriba + (renglon - insignia) / 2.0,
                ancho: insignia,
                alto: insignia,
            },
        );
        tx += insignia + 4.0 * s;
    }
    if let Some(nombre) = &autor {
        pintar_inicial_de_persona(
            p,
            RectF {
                x: tx,
                y: arriba + (renglon - insignia) / 2.0,
                ancho: insignia,
                alto: insignia,
            },
            nombre,
        );
        tx += insignia + 4.0 * s;
    }
    ui::negrita(p, &titulo, tx, arriba, tam, ancho_titulo, pal().texto);
    let x2 = bx + 15.0 * s;
    p.texto_linea(
        &segunda,
        x2,
        arriba + th + 2.0 * s,
        tam2,
        (derecha - 4.0 * s - x2).max(0.0),
        con_alfa(pal().texto, 0.62),
    );
}

/// El circulo de una persona con su inicial, en su color: el mismo que lleva
/// su nombre encima de sus burbujas en el chat compartido.
fn pintar_inicial_de_persona(p: &Pintor, caja: RectF, nombre: &str) {
    p.rellenar_redondeado(
        caja,
        caja.ancho / 2.0,
        crate::ventana_chat::color_de_persona(nombre),
    );
    let letra = pindesk_ui::conversacion::inicial(nombre);
    let tam = caja.alto * 0.58;
    let (wl, hl) = p.medir_texto(&letra, tam);
    p.texto(
        &letra,
        caja.x + (caja.ancho - wl) / 2.0,
        caja.y + (caja.alto - hl) / 2.0,
        tam,
        Color::BLANCO,
    );
}

/// «Hechas (N)» con su flecha: abre y cierra lo hecho de la lista. Buscando
/// esta abierto siempre (lo encontrado se ve), y es solo un rotulo.
#[allow(clippy::too_many_arguments)] // estado, pintor, lista, cuantas, sitio, escala, si se busca y textos
fn pintar_pliegue(
    e: &mut Estado,
    p: &Pintor,
    li: usize,
    n: usize,
    x: f32,
    y: f32,
    ancho: f32,
    s: f32,
    buscando: bool,
    textos: &Catalogo,
) {
    let r = RectF {
        x,
        y,
        ancho,
        alto: PLIEGUE * s,
    };
    let abierta = buscando
        || e.listas
            .get(li)
            .is_some_and(|l| e.abiertas.contains(&l.clave()));
    if !buscando && e.encima == Some(tarjetas::Pieza::Pliegue(li)) {
        p.rellenar_redondeado(r, crate::v2::RADIO_BOTON * s, velo(0.05));
    }
    let mut tx = x + 8.0 * s;
    if !buscando {
        let flecha = if abierta {
            &mi::KEYBOARD_ARROW_UP
        } else {
            &mi::KEYBOARD_ARROW_DOWN
        };
        p.icono(
            flecha,
            RectF {
                x: tx,
                y: y + (r.alto - 22.0 * s) / 2.0,
                ancho: 22.0 * s,
                alto: 22.0 * s,
            },
            pal().gris,
        );
        tx += 28.0 * s;
        e.botones.zona(r, Accion::Plegar(li));
    }
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("n", n as i64);
    let rotulo = textos.t_args("tareas-hechas", &args);
    let (_, rh) = p.medir_texto(&rotulo, 13.5 * s);
    p.texto(&rotulo, tx, y + (r.alto - rh) / 2.0, 13.5 * s, pal().gris);
}

/// El rotulo de la edad de una tarea («hace 2 días»), si tiene fecha.
fn edad(f: &Fila, hoy: pindesk_proyecto::mini::Fecha, textos: &Catalogo) -> Option<String> {
    let creada = f.creada?;
    let mut args = fluent_bundle::FluentArgs::new();
    args.set(
        "dias",
        i64::from(pindesk_proyecto::mini::dias_desde(creada, hoy)),
    );
    Some(textos.t_args("mini-tarea-edad", &args))
}

// ------------------------------------------- piezas comunes de las tarjetas
//
// La tarjeta de la lista, el cuadrado y la fila de una hecha llevan las
// mismas cosas (el texto con lo buscado y el tachado, la casilla, los
// emoticonos, quitar): una sola funcion para cada una, asi no se separan.

/// Como se pinta el texto de una tarea.
#[derive(Clone, Copy)]
struct Letra {
    tam: f32,
    negrita: bool,
}

impl Letra {
    /// Los tramos de `texto` con esta letra: ninguno en la normal (la de
    /// `texto_ajustado`), uno entero en negrita.
    fn tramos(self, texto: &str) -> Vec<pindesk_render::Tramo> {
        if !self.negrita {
            return Vec::new();
        }
        vec![pindesk_render::Tramo {
            inicio: 0,
            longitud: texto.encode_utf16().count() as u32,
            estilo: pindesk_render::EstiloTexto {
                negrita: true,
                ..Default::default()
            },
        }]
    }
}

/// **El texto de una tarea** en `(x, y)`, partido a `ancho`: lo buscado con
/// un fondo amarillo debajo (en las mismas cajas que pinta DirectWrite), con
/// `sombra` una copia negra 1 px mas abajo (sobre una foto, para que el
/// blanco no se pierda en lo claro), y lo hecho tachado renglon a renglon,
/// como en el movil.
#[allow(clippy::too_many_arguments)] // pintor, texto, sitio, letra, palabras, color, estados y escala
fn pintar_texto_tarea(
    p: &Pintor,
    texto: &str,
    x: f32,
    y: f32,
    ancho: f32,
    letra: Letra,
    palabras: &[String],
    color: Color,
    hecha: bool,
    sombra: bool,
    s: f32,
) {
    if texto.is_empty() {
        return;
    }
    let tramos = letra.tramos(texto);
    let cajas =
        |inicio: u32, largo: u32| p.cajas_de_trozo(texto, letra.tam, ancho, &tramos, inicio, largo);
    for palabra in palabras {
        for t in pindesk_ui::resaltado::coincidencias(texto, palabra) {
            let (inicio, largo) = t.en_utf16(texto);
            if largo == 0 {
                continue;
            }
            for b in cajas(inicio, largo) {
                p.rellenar_redondeado(
                    RectF {
                        x: x + b.x - 1.0 * s,
                        y: y + b.y,
                        ancho: b.ancho + 2.0 * s,
                        alto: b.alto,
                    },
                    3.0 * s,
                    RESALTE,
                );
            }
        }
    }
    let pintar = |x: f32, y: f32, c: Color| {
        if letra.negrita {
            p.parrafo(texto, x, y, letra.tam, ancho, &tramos, c);
        } else {
            p.texto_ajustado(texto, x, y, letra.tam, ancho, c);
        }
    };
    if sombra {
        pintar(x, y + 1.0 * s, negro(0.7));
    }
    pintar(x, y, color);
    if hecha {
        let largo = texto.encode_utf16().count() as u32;
        for b in cajas(0, largo) {
            let ly = y + b.y + b.alto * 0.55;
            p.linea((x + b.x, ly), (x + b.x + b.ancho, ly), 1.2 * s, color);
        }
    }
}

/// **La casilla** de la tarea `(li, fi)` en `objetivo` (40 px, el dibujo de
/// 24 en medio): lo unico que la tacha. Sobre una foto lleva un circulo
/// oscuro detras para que se vea. `apagada`: la de una fila hecha, a media
/// opacidad como el resto de la fila.
#[allow(clippy::too_many_arguments)] // estado, pintor, sitio, tarea, estados y escala
fn pintar_casilla(
    e: &mut Estado,
    p: &Pintor,
    objetivo: RectF,
    (li, fi): (usize, usize),
    hecha: bool,
    sobre_foto: bool,
    apagada: bool,
    s: f32,
) {
    let centro = (
        objetivo.x + objetivo.ancho / 2.0,
        objetivo.y + objetivo.alto / 2.0,
    );
    if sobre_foto {
        p.circulo(centro, 15.0 * s, negro(0.45));
    }
    if e.botones.encima(objetivo) {
        p.circulo(centro, 18.0 * s, velo(0.12));
    }
    let icono = if hecha {
        &mi::CHECK_BOX
    } else {
        &mi::CHECK_BOX_OUTLINE_BLANK
    };
    let tinta = match (hecha, sobre_foto) {
        (true, _) => pal().acento,
        (false, true) => Color::BLANCO,
        (false, false) => pal().gris,
    };
    let tinta = if apagada { con_alfa(tinta, 0.5) } else { tinta };
    p.icono(icono, encoger(objetivo, (CASILLA - 24.0) / 2.0 * s), tinta);
    e.botones.zona(objetivo, Accion::Marcar(li, fi));
}

// ----------------------------------------------------------- las tarjetas

/// Los degradados de los grupos: doce tonos bien distintos entre si
/// (violeta, verde, rojo, naranja, azul, rosa, turquesa, oliva, marron,
/// anil, magenta y dorado), hondos para que el texto claro se lea encima.
const DEGRADADOS: [(u32, u32); 12] = [
    (0x5B2DA8, 0x3A1F7A),
    (0x0F7A4A, 0x0B5236),
    (0xA8323E, 0x6E1F33),
    (0xB8650F, 0x7A3D0C),
    (0x1767A8, 0x0F3F75),
    (0xA8306E, 0x6B1F52),
    (0x0E7C86, 0x0A4F5E),
    (0x6E7A12, 0x434D0C),
    (0x7A4A2A, 0x4D2C1A),
    (0x3A44B8, 0x232A7A),
    (0x8A2AA8, 0x561A70),
    (0x9C7A0E, 0x5E4808),
];

/// **El color de cada lista** (su sitio en [`DEGRADADOS`]), sin repetir
/// mientras haya colores (10-oct-2026, el usuario: «que cada grupo de tareas
/// tenga un color diferente, no el mismo color»). Antes salia solo de la
/// clave y dos listas podian caer en el mismo. Cada lista parte del color de
/// su clave y, si ya lo tiene otra, toma el siguiente libre; se reparten
/// por orden de clave (no por el de la ventana, que cambia al tachar), asi
/// una lista no cambia de color mientras no se creen o borren otras. Las
/// listas vacias no gastan color.
fn colores_de_listas(claves: &[(String, bool)]) -> Vec<usize> {
    let n = DEGRADADOS.len();
    // FNV-1a: estable entre versiones, a diferencia de `DefaultHasher`.
    let semilla = |c: &str| {
        c.bytes().fold(0x811c_9dc5u32, |h, b| {
            (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
        }) as usize
            % n
    };
    let mut orden: Vec<usize> = (0..claves.len()).filter(|&i| claves[i].1).collect();
    orden.sort_by(|a, b| claves[*a].0.cmp(&claves[*b].0));
    let mut usado = vec![false; n];
    let mut out: Vec<usize> = claves.iter().map(|(c, _)| semilla(c)).collect();
    for i in orden {
        let desde = semilla(&claves[i].0);
        let k = (0..n)
            .map(|d| (desde + d) % n)
            .find(|k| !usado[*k])
            .unwrap_or(desde);
        usado[k] = true;
        out[i] = k;
    }
    out
}

/// **El degradado de la lista `li`** de la ventana (ver [`colores_de_listas`]).
fn degradado_de_lista(e: &Estado, li: usize) -> (Color, Color) {
    // La de una asignatura, con el color de la asignatura (1-nov-2026): el
    // mismo que en la vista Horario.
    if let Some(c) = e.listas.get(li).and_then(|l| l.asignatura) {
        let base = hex(c);
        return (base, mezcla(base, Color::NEGRO, 0.35));
    }
    let claves: Vec<(String, bool)> = e
        .listas
        .iter()
        .map(|l| (l.clave(), !l.filas.is_empty()))
        .collect();
    let k = colores_de_listas(&claves).get(li).copied().unwrap_or(0);
    let (a, b) = DEGRADADOS[k % DEGRADADOS.len()];
    (hex(a), hex(b))
}

#[cfg(test)]
mod pruebas_colores {
    use super::*;

    #[test]
    fn cada_lista_tiene_su_color_sin_repetir() {
        let claves: Vec<(String, bool)> = (0..12).map(|i| (format!("lista {i}"), true)).collect();
        let c = colores_de_listas(&claves);
        let mut vistos = c.clone();
        vistos.sort();
        vistos.dedup();
        assert_eq!(vistos.len(), 12, "{c:?}");
        // El orden de la ventana no cambia el color de cada una.
        let mut al_reves = claves.clone();
        al_reves.reverse();
        let r = colores_de_listas(&al_reves);
        assert_eq!(r.iter().rev().copied().collect::<Vec<_>>(), c);
        // Caso negativo: una lista vacia no quita color a las demas.
        let mut con_vacia = claves[..11].to_vec();
        con_vacia.push(("vacia".into(), false));
        let v = colores_de_listas(&con_vacia);
        let mut d = v[..11].to_vec();
        d.sort();
        d.dedup();
        assert_eq!(d.len(), 11);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn en_reposo_duerme_hasta_el_respaldo_el_aviso_o_el_minuto() {
        let s = Duration::from_secs;
        // Sin nada: hasta el respaldo, y no cada segundo.
        assert_eq!(espera_en_reposo(s(0), false, None), RESPALDO);
        assert_eq!(espera_en_reposo(s(10), false, None), s(20));
        // Un aviso de Windows: en cuanto pase el segundo desde la mirada.
        assert_eq!(espera_en_reposo(s(0), true, None), MIRAR_COMO_MUCHO);
        assert_eq!(espera_en_reposo(s(5), true, None), Duration::from_millis(1));
        // El Horario: hasta el minuto siguiente si llega antes.
        assert_eq!(espera_en_reposo(s(0), false, Some(s(7))), s(7));
        // Caso negativo: nunca cero (seria girar sin dormir).
        assert!(espera_en_reposo(s(40), false, None) > Duration::ZERO);
    }

    #[test]
    fn la_caja_escribe_borra_y_se_mueve_por_letras_y_no_por_bytes() {
        let mut c = Campo::default();
        for l in "año".chars() {
            c.letra(l);
        }
        assert!(c.tecla(VK_IZQUIERDA, false, false));
        assert!(c.tecla(VK_IZQUIERDA, false, false));
        c.letra('x');
        assert_eq!(c.texto(), "axño");
        c.tecla(VK_SUPRIMIR, false, false);
        assert_eq!(c.texto(), "axo");
        c.tecla(VK_FIN, false, false);
        c.tecla(VK_RETROCESO, false, false);
        assert_eq!(c.texto(), "ax");
        // Una tarea es una linea: lo pegado con saltos se junta.
        c.vaciar();
        c.escribir("comprar\r\npan");
        assert_eq!(c.texto(), "comprar pan", "los saltos pasan a un espacio");
        // Ctrl+Retroceso se lleva la palabra.
        c.tecla(VK_RETROCESO, true, false);
        assert_eq!(c.texto(), "comprar ");
        // Caso negativo: una letra de control no se escribe, e Intro no es
        // de la caja (es apuntar).
        assert!(!c.letra('\u{8}'));
        assert!(!c.tecla(VK_ENTRAR, false, false));
    }

    /// Una imagen de muestra, de colores para que se vea en el PNG.
    fn foto(nombre: &str, color: [u8; 3]) -> PathBuf {
        let carpeta = std::env::temp_dir().join("pixpin-tareas-pruebas");
        std::fs::create_dir_all(&carpeta).unwrap();
        let (w, h) = (64u32, 48u32);
        let mut pixeles = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let t = (x + y) as f32 / (w + h) as f32;
                pixeles.extend_from_slice(&[
                    (color[0] as f32 * (0.5 + t / 2.0)) as u8,
                    (color[1] as f32 * (0.5 + t / 2.0)) as u8,
                    (color[2] as f32 * (0.5 + t / 2.0)) as u8,
                    255,
                ]);
            }
        }
        let r = carpeta.join(nombre);
        let img = pindesk_codec::ImagenRgba {
            ancho: w,
            alto: h,
            pixeles,
        };
        pindesk_codec::guardar(&img, &r, pindesk_codec::FormatoImagen::Png).unwrap();
        r
    }

    #[test]
    fn pegar_una_imagen_mete_su_ficha_y_retroceso_la_borra_entera() {
        let mut c = Campo::default();
        c.escribir("comprar yeso");
        c.pegar(Some(pindesk_codec::ContenidoPortapapeles::Imagen(
            pindesk_codec::ImagenRgba {
                ancho: 1,
                alto: 1,
                pixeles: vec![1, 2, 3, 255],
            },
        )));
        assert_eq!(c.texto(), "comprar yeso [img 01] ");
        let temporal = c.pegadas[0].1.ruta.clone();
        assert!(
            c.pegadas[0].1.temporal && temporal.is_file(),
            "el mapa va a un PNG temporal"
        );
        // Un fichero de imagen copiado del Explorador: su ficha, sin copia.
        let a = foto("explorador.png", [10, 200, 10]);
        c.pegar(Some(pindesk_codec::ContenidoPortapapeles::Rutas(vec![
            a.clone(),
        ])));
        assert_eq!(c.texto(), "comprar yeso [img 01] [img 02] ");
        assert_eq!(c.imagenes(), vec![(1, temporal.clone()), (2, a.clone())]);
        // Retroceso tras el blanco borra el blanco; el siguiente, la ficha entera.
        c.tecla(VK_RETROCESO, false, false);
        c.tecla(VK_RETROCESO, false, false);
        assert_eq!(c.texto(), "comprar yeso [img 01] ");
        assert_eq!(
            c.imagenes(),
            vec![(1, temporal.clone())],
            "la borrada se lleva su imagen"
        );
        // Ctrl+Z la devuelve con su imagen (la caja comun tiene deshacer), y
        // Ctrl+Mayus+Z la vuelve a quitar.
        assert!(c.tecla(VK_Z, true, false));
        assert_eq!(
            c.imagenes().len(),
            2,
            "deshacer devuelve la ficha y su imagen"
        );
        assert!(c.tecla(VK_Z, true, true));
        assert_eq!(c.imagenes(), vec![(1, temporal.clone())]);
        // Las flechas la saltan de una vez, y Supr delante la borra.
        c.tecla(VK_IZQUIERDA, false, false);
        c.tecla(VK_IZQUIERDA, false, false);
        assert_eq!(c.caja.pos(), "comprar yeso ".len());
        assert!(c.piezas().contains(&(13..21)), "{:?}", c.piezas());
        c.letra('x');
        assert_eq!(c.texto(), "comprar yeso x[img 01] ");
        // Una imagen nueva no repite el numero de la borrada.
        c.tecla(VK_FIN, false, false);
        c.pegar(Some(pindesk_codec::ContenidoPortapapeles::Rutas(vec![
            a.clone(),
        ])));
        assert!(c.texto().ends_with("[img 03] "), "{}", c.texto());
        assert_eq!(c.lo_que_se_lee(), "comprar yeso x");
        // El texto pegado sigue entrando como texto.
        c.pegar(Some(pindesk_codec::ContenidoPortapapeles::Texto(
            "y arena".into(),
        )));
        assert!(c.texto().ends_with("[img 03] y arena"));
        assert!(c.aviso.is_none());
        // Vaciar borra el PNG temporal, pero no el fichero del Explorador.
        c.vaciar();
        assert!(!temporal.exists() && a.is_file());
        assert!(c.pegadas.is_empty());
    }

    #[test]
    fn una_imagen_un_nombre_pegarla_otra_vez_no_mete_otra_ficha() {
        let mapa = || {
            Some(pindesk_codec::ContenidoPortapapeles::Imagen(
                pindesk_codec::ImagenRgba {
                    ancho: 1,
                    alto: 1,
                    pixeles: vec![9, 8, 7, 255],
                },
            ))
        };
        let mut c = Campo::default();
        c.pegar(mapa());
        assert!(c.aviso.is_none());
        c.pegar(mapa());
        assert_eq!(c.texto(), "[img 01] ", "la misma imagen no es [img 02]");
        assert_eq!(
            (c.aviso, c.aviso_ficha.as_deref()),
            (Some("tareas-pegar-repetida"), Some("[img 01]"))
        );
        // El mismo fichero del Explorador, igual (por su contenido).
        let a = foto("una-vez.png", [200, 10, 10]);
        c.aviso = None;
        c.pegar(Some(pindesk_codec::ContenidoPortapapeles::Rutas(vec![
            a.clone(),
        ])));
        c.pegar(Some(pindesk_codec::ContenidoPortapapeles::Rutas(vec![
            a.clone(),
        ])));
        assert_eq!(c.texto(), "[img 01] [img 02] ");
        assert_eq!(c.aviso_ficha.as_deref(), Some("[img 02]"));
        // Caso negativo: otra imagen distinta si entra, y borrada la ficha
        // la misma imagen vuelve a poder pegarse.
        c.aviso = None;
        c.pegar(Some(pindesk_codec::ContenidoPortapapeles::Imagen(
            pindesk_codec::ImagenRgba {
                ancho: 1,
                alto: 1,
                pixeles: vec![1, 1, 1, 255],
            },
        )));
        assert!(
            c.texto().ends_with("[img 03] ") && c.aviso.is_none(),
            "{}",
            c.texto()
        );
        c.vaciar();
        c.pegar(mapa());
        assert_eq!(c.texto(), "[img 01] ");
        assert!(c.aviso.is_none());
        c.vaciar();
    }

    #[test]
    fn caso_negativo_lo_que_no_es_imagen_ni_texto_no_se_pega() {
        let mut c = Campo::default();
        let txt = std::env::temp_dir().join("pixpin-tareas-pruebas-nota.txt");
        std::fs::write(&txt, "x").unwrap();
        c.pegar(Some(pindesk_codec::ContenidoPortapapeles::Rutas(vec![txt])));
        assert_eq!(c.texto(), "");
        assert_eq!(c.aviso, Some("tareas-pegar-no-imagen"));
        // Una ficha escrita a mano, sin imagen pegada, es texto.
        let mut c = Campo::default();
        c.escribir("[img 01] ");
        assert!(c.imagenes().is_empty());
        c.tecla(VK_RETROCESO, false, false);
        c.tecla(VK_RETROCESO, false, false);
        assert_eq!(c.texto(), "[img 01", "se borra letra a letra");
        // Un mapa vacio no mete nada.
        c.pegar(Some(pindesk_codec::ContenidoPortapapeles::Imagen(
            pindesk_codec::ImagenRgba {
                ancho: 0,
                alto: 0,
                pixeles: vec![],
            },
        )));
        assert_eq!(c.texto(), "[img 01");
    }

    fn muestra_estado() -> Estado {
        let lista = |proyecto: &str, chat: &str, titulo: &str, cuando: i64, doc: &str| Lista {
            proyecto: proyecto.into(),
            chat: chat.into(),
            guardados: false,
            codigo: format!("m{cuando}"),
            titulo: titulo.into(),
            cuando,
            filas: super::super::filas_de(doc),
            aparato: None,
            asignatura: None,
            uid: None,
        };
        let mut e = Estado::nuevo();
        e.hoy = pindesk_proyecto::mini::Fecha {
            anio: 2026,
            mes: 10,
            dia: 3,
        };
        e.listas = vec![
            lista(
                "g",
                "Mensajes guardados",
                super::super::INBOX,
                30,
                "- [ ] llamar al fontanero por la fuga del baño ⏫ #casa #baño ➕ 2026-09-28\n- [ ] comprar pan 🔼 #compra ➕ 2026-10-03\n- [x] pagar la luz ➕ 2026-09-20\n- [ ] repasar el presupuesto de la cocina con Ana antes del viernes y mandarle las dudas sobre los muebles altos ➕ 2026-10-02\n- [ ] sin fecha",
            ),
            lista(
                "o",
                "Obra Miraflores",
                "Pendientes de obra",
                20,
                "- [ ] revisar puntales del segundo piso ➕ 2026-10-01\n- [x] pedir yeso ➕ 2026-10-02\n- [x] pedir arena",
            ),
            lista(
                "t",
                "Tesis",
                "Lecturas",
                10,
                "- [ ] leer el capítulo 3 de Fontana ➕ 2026-10-03",
            ),
        ];
        e.listas[0].guardados = true;
        // Una tarea con dos imagenes: una que esta y otra que aun no llego.
        let enlace = |n: &str| format!("pixpin:files/guardados/pc/general/archivos/{n}");
        e.listas[0].filas.insert(
            1,
            super::super::filas_de(&format!(
                "- [ ] grieta en el muro ![img 01]({}) ![img 02]({}) ➕ 2026-10-02",
                enlace("a.png"),
                enlace("b.png")
            ))
            .remove(0),
        );
        for (i, f) in e.listas[0].filas.iter_mut().enumerate() {
            f.indice = i;
        }
        e.rutas.insert(
            ("g".into(), enlace("a.png")),
            Some(foto("muro.png", [220, 120, 60])),
        );
        e.rutas.insert(("g".into(), enlace("b.png")), None);
        e.destinos = vec![e.listas[1].clone(), e.listas[2].clone()];
        e.abiertas.insert(e.listas[1].clave());
        e
    }

    /// Las miniaturas, todas antes de pintar (en la ventana se cargan de
    /// cuatro en cuatro, entre fotogramas).
    fn cargar_minis(e: &mut Estado, motor: &pindesk_render::MotorRender) {
        // Cada muestra trae su propio motor: los mapas del anterior no valen.
        e.minis.soltar();
        let rutas = e.imagenes_a_cargar();
        while e.minis.asegurar(&rutas, motor) {}
    }

    /// Las piezas colocadas como lo haria un fotograma, con tarjetas de alto
    /// fijo: para probar el teclado sin pintar.
    /// Las tarjetas como las pinta la vista de siempre (el tablero Kanban,
    /// desde que se quitaron la Lista el 25-oct y la rejilla de Tarjetas
    /// el 29-nov): `colocadas` y `celdas`, que es por donde andan las
    /// flechas.
    fn colocar(e: &mut Estado) {
        let palabras = tarjetas::palabras(e.buscar.texto());
        let g = tarjetas::agrupar(&e.listas, &palabras, e.hoy, &|_, _| false);
        let (c, cols, _) = kanban::disponer(
            &g,
            &|_| false,
            &mut |_, _, l| l,
            &kanban::Medidas {
                ancho: 628.0,
                columna_min: COLUMNA_MIN,
                columna_max: COLUMNA_MAX,
                hueco: HUECO_REJILLA,
                relleno: RELLENO_COLUMNA,
                encabezado: ENCABEZADO,
                pliegue: PLIEGUE,
                entre_bandas: ENTRE_GRUPOS,
                vacia: VACIA,
                escala: 1.0,
            },
        );
        e.colocadas = rejilla::colocadas(&c);
        e.celdas = c;
        e.columnas = cols;
    }

    #[test]
    fn las_listas_de_un_chat_compartido_llevan_su_insignia_tambien_en_el_horario() {
        let mut e = muestra_estado();
        assert!(
            !(0..e.listas.len()).any(|li| e.compartida(li)),
            "nada compartido"
        );
        e.compartidos.insert("o".into());
        let li = e.listas.iter().position(|l| l.proyecto == "o").unwrap();
        assert!(e.compartida(li));
        // Caso negativo: las demas siguen sin ella, y una lista que no esta
        // tampoco.
        assert!(!e.compartida(0) && !e.compartida(99));
        // Quien la apunto: solo si fue otra persona (lo mio no lleva inicial).
        assert_eq!(e.autor(li), None);
        e.autores.insert(e.listas[li].clave(), "Ana".into());
        assert_eq!(e.autor(li), Some("Ana"));
        assert_eq!(e.autor(0), None);
        assert_eq!(e.autor(99), None);
        // Una tarea con hora de esa lista sale en el horario con su insignia.
        e.listas[li]
            .filas
            .push(super::super::filas_de("- [ ] reunion ⏰ 2026-10-05 10:00")[0].clone());
        let (tareas, sitios) = e.tareas_con_hora();
        assert!(sitios.iter().any(|(de, _)| *de == li), "{sitios:?}");
        for (t, (de, _)) in tareas.iter().zip(&sitios) {
            assert_eq!(t.compartida, *de == li, "{}", t.texto);
        }
    }

    #[test]
    fn el_teclado_lleva_el_foco_del_buscador_a_las_tarjetas_y_esc_va_por_capas() {
        let textos = Catalogo::nuevo(Idioma::Espanol);
        let u = Ubicacion::Portable {
            raiz: std::env::temp_dir().join("pixpin-tareas-teclado-no-existe"),
        };
        let mut e = muestra_estado();
        colocar(&mut e);
        let t =
            |e: &mut Estado, vk: u32, ctrl: bool| tecla(e, vk, ctrl, false, &textos, &u, "PC01");
        assert_eq!(e.foco, Foco::Apuntar, "al abrir se apunta, como siempre");
        // Ctrl+F al buscador; lo escrito va a el y no a la caja.
        assert!(t(&mut e, VK_F, true));
        assert_eq!(e.foco, Foco::Buscar);
        for c in "PAN".chars() {
            letra(&mut e, c);
        }
        assert_eq!((e.buscar.texto(), e.campo.texto()), ("PAN", ""));
        colocar(&mut e);
        // Abajo, a lo primero encontrado; Espacio no se escribe en ningun sitio.
        t(&mut e, VK_ABAJO, false);
        assert_eq!(e.foco, Foco::Tarjeta(0, 2), "comprar pan");
        letra(&mut e, ' ');
        assert_eq!(e.buscar.texto(), "PAN");
        // Arriba de la primera vuelve al buscador (se esta buscando).
        t(&mut e, VK_ARRIBA, false);
        assert_eq!(e.foco, Foco::Buscar);
        // Esc: primero vacia la busqueda y cierra la lupa (vuelve la caja),
        // luego cierra.
        assert!(t(&mut e, VK_ESCAPE, false));
        assert!(e.buscar.texto().is_empty() && !e.lupa);
        assert_eq!(e.foco, Foco::Apuntar);
        colocar(&mut e);
        // Sin buscar: Tab va de la caja a las tarjetas y vuelve; abajo, a la
        // primera tarjeta y otra vez abajo la siguiente de su columna.
        let orden = tarjetas::en_orden(&e.colocadas);
        t(&mut e, VK_TAB, false);
        assert_eq!(e.foco, Foco::Tarjeta(orden[0].0, orden[0].1));
        t(&mut e, VK_TAB, false);
        assert_eq!(e.foco, Foco::Apuntar);
        t(&mut e, VK_ABAJO, false);
        assert_eq!(e.foco, Foco::Tarjeta(orden[0].0, orden[0].1));
        t(&mut e, VK_ABAJO, false);
        assert_eq!(e.foco, Foco::Tarjeta(orden[1].0, orden[1].1));
        // Intro en una tarjeta abre «Mover a…» y las flechas eligen.
        let sin_fotos = *orden
            .iter()
            .find(|(l, f)| e.se_reparte(*l, *f))
            .expect("una tarea");
        e.foco = Foco::Tarjeta(sin_fotos.0, sin_fotos.1);
        t(&mut e, VK_ENTRAR, false);
        assert_eq!(e.repartiendo, Some(sin_fotos));
        t(&mut e, VK_ABAJO, false);
        t(&mut e, VK_ABAJO, false);
        assert_eq!(e.destino_elegido, 1, "no se pasa del ultimo");
        assert!(t(&mut e, VK_ESCAPE, false));
        assert_eq!(e.repartiendo, None);
        // Caso negativo: Intro en una tarjeta que ya no esta no abre nada, y
        // Esc sin nada escrito ni buscado cierra.
        e.foco = Foco::Tarjeta(99, 0);
        t(&mut e, VK_ENTRAR, false);
        assert_eq!(e.repartiendo, None);
        assert!(!t(&mut e, VK_ESCAPE, false));
    }

    /// Las capturas de la ventana, en `PINDESK_MUESTRAS` (o en el temporal).
    #[test]
    #[ignore = "necesita GPU; ejecutar con --ignored y mirar el PNG"]
    fn muestra_de_la_ventana() {
        let textos = Catalogo::nuevo(Idioma::Espanol);
        let (w, h) = (ANCHO_VENTANA, ALTO_VENTANA);
        let marco = Rect {
            x: 0,
            y: 0,
            ancho: w,
            alto: h,
        };
        let mut e = muestra_estado();
        // Sin buscar, con el raton encima de la tarea con imagenes del Inbox.
        crate::ventanita::muestra("tareas-v5-sin-buscar", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos);
            let c = tarjetas::sitio_de(&e.colocadas, 0, 1).expect("la grieta");
            let (_, arriba) = e.alturas(1.0);
            e.botones.raton = (300.0, arriba - e.scroll + c.y + 20.0);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        // Buscando «fontan»: el fontanero del Inbox y el libro de la tesis,
        // con su chapita.
        e.botones.raton = (0.0, 0.0);
        e.buscar.poner("fontan");
        e.foco = Foco::Buscar;
        crate::ventanita::muestra("tareas-v5-buscando", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        e.buscar.poner("ayer pedir");
        crate::ventanita::muestra("tareas-v5-buscando-ayer", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        e.buscar.poner("ventanas");
        crate::ventanita::muestra("tareas-v5-sin-resultados", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        // Teclado: el foco en la tarjeta de la grieta, y luego su «Mover a…».
        e.buscar.poner("");
        e.foco = Foco::Tarjeta(0, 1);
        e.campo.escribir("regar las plantas");
        // Con el aviso de una tarea recien quitada, con su «Deshacer».
        e.aviso = Some(Aviso::con_deshacer(
            "«comprar pan» quitada",
            "Deshacer",
            Accion::Deshacer,
        ));
        crate::ventanita::muestra("tareas-v5-foco", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        e.repartiendo = Some((0, 1));
        e.aviso = None;
        crate::ventanita::muestra("tareas-v5-mover", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        e.campo.vaciar();
        // Sin ninguna tarea.
        let mut v = Estado::nuevo();
        crate::ventanita::muestra("tareas-v5-vacia", w, h, |p, _| {
            pintar_todo(&mut v, p, marco, 1.0, &textos)
        });

        // tareas-v4: los cuadrados, con fotos, pilas y emoticonos.
        e.repartiendo = None;
        con_fotos_y_emoticonos(&mut e);
        e.foco = Foco::Apuntar;
        crate::ventanita::muestra("tareas-v5-lista", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        e.vista = Vista::Kanban;
        crate::ventanita::muestra("tareas-v5-tarjetas", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos);
            // El raton encima de la grieta (dos fotos, del Inbox).
            let c = e
                .celdas
                .iter()
                .find(|c| c.pieza == tarjetas::Pieza::Tarjeta(0, 1))
                .expect("la grieta")
                .caja;
            let (_, arriba) = e.alturas(1.0);
            e.botones.raton = (MARGEN + c.x + 100.0, arriba - e.scroll + c.y + 100.0);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        e.botones.raton = (0.0, 0.0);
        e.scroll = 520.0;
        e.foco = Foco::Tarjeta(2, 1);
        crate::ventanita::muestra("tareas-v5-tarjetas-abajo", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        e.scroll = 0.0;
        e.foco = Foco::Buscar;
        e.buscar.poner("fontan");
        crate::ventanita::muestra("tareas-v5-tarjetas-buscando", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        // tareas-v5: las hechas en filas (abiertas las de la tesis), bajando
        // hasta ellas; y corrigiendo una tarea, con el raton en el icono de
        // imagen de la caja.
        e.buscar.poner("");
        e.abiertas.insert(e.listas[2].clave());
        e.foco = Foco::Apuntar;
        e.scroll = 100_000.0;
        crate::ventanita::muestra("tareas-v5-tarjetas-hechas", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        e.scroll = 0.0;
        e.corrigiendo = Some((e.listas[1].clone(), e.listas[1].filas[0].clone()));
        e.campo.escribir("revisar puntales del segundo piso");
        let (y_caja, _) = e.alturas(1.0);
        e.botones.raton = (w as f32 - MARGEN - 22.0, y_caja + CAJA / 2.0);
        crate::ventanita::muestra("tareas-v5-corrigiendo", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        e.corrigiendo = None;
        e.campo.vaciar();
        // La tarea elegida como padre: su chip encima de la caja, como en
        // Android, y la caja con el clip, el microfono y «Enviar».
        elegir_padre(&mut e, 0, 0, None);
        e.botones.raton = (0.0, 0.0);
        crate::ventanita::muestra("tareas-chip-del-padre", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        e.sub_de = None;
        e.campo.vaciar();
        // La caja comun: una ficha de imagen como chapa y la rayita en
        // medio de lo escrito (Ctrl+izquierda), con «arena» elegida.
        e.foco = Foco::Apuntar;
        e.campo.escribir("comprar yeso ");
        e.campo
            .pegar(Some(pindesk_codec::ContenidoPortapapeles::Rutas(vec![
                foto("caja-cursor.png", [200, 120, 40]),
            ])));
        e.campo.escribir("y arena fina");
        e.campo.tecla(VK_IZQUIERDA, true, false);
        e.campo.tecla(VK_IZQUIERDA, true, true);
        crate::ventanita::muestra("tareas-v5-caja-cursor", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        e.campo.vaciar();
        // El raton en el conmutador de la vista: su pista con el atajo.
        e.botones.raton = (w as f32 - 16.0 - 40.0 - 12.0 - 30.0, 32.0);
        crate::ventanita::muestra("tareas-v5-conmutador", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        // El tablero Kanban (17-oct): a su ancho de siempre y ancho, y una
        // tarjeta del Inbox a medio arrastrar sobre la columna de la obra.
        e.botones.raton = (0.0, 0.0);
        e.vista = Vista::Kanban;
        e.foco = Foco::Apuntar;
        crate::ventanita::muestra("tareas-kanban", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.0, &textos)
        });
        let ancho = Rect {
            ancho: 1200,
            ..marco
        };
        crate::ventanita::muestra("tareas-kanban-ancho", 1200, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, ancho, 1.0, &textos)
        });
        crate::ventanita::muestra("tareas-kanban-arrastrando", 1200, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, ancho, 1.0, &textos);
            let (_, arriba) = e.alturas(1.0);
            let c = e
                .celdas
                .iter()
                .find(|c| c.pieza == tarjetas::Pieza::Tarjeta(0, 1))
                .expect("comprar pan")
                .caja;
            let col = e
                .columnas
                .iter()
                .find(|c| c.lista == 1)
                .expect("la obra")
                .caja;
            let desde = (MARGEN + c.x + 40.0, arriba + c.y + 30.0);
            e.agarre = Some(Agarre {
                lista: 0,
                fila: 1,
                desde,
                arrastrando: true,
            });
            e.botones.raton = (MARGEN + col.x + 60.0, arriba + col.y + 140.0);
            pintar_todo(&mut e, p, ancho, 1.0, &textos)
        });
        e.agarre = None;
    }

    /// **El tablero para la captura de la Store**: 1600 x 900 a 125 %, con
    /// la obra, un curso de ingenieria y lo guardado. Datos de ejemplo,
    /// nunca del usuario.
    #[test]
    #[ignore = "necesita GPU; genera la muestra de la Store"]
    fn muestra_del_tablero_para_la_tienda() {
        let textos = Catalogo::nuevo(Idioma::Espanol);
        let mut e = muestra_estado();
        e.listas[1].filas = super::super::filas_de(
            "- [ ] revisar puntales del segundo piso ⏫ #estructura ➕ 2026-10-01\n\
             - [ ] vaciado de la losa del piso 3 el jueves 8:00 🔼 #concreto ➕ 2026-10-02\n\
             - [ ] pedir probetas a 7 días al laboratorio #calidad ➕ 2026-10-02\n\
             - [ ] metrado de acero de las vigas del piso 4 #estructura ➕ 2026-10-03\n\
             - [ ] replanteo de tabiquería piso 2 #arquitectura\n\
             - [x] pedir yeso ➕ 2026-10-02\n\
             - [x] pedir arena gruesa 12 m³\n\
             - [x] informe semanal 13",
        );
        e.listas[2].chat = "Concreto armado II".into();
        e.listas[2].titulo = "Tareas del curso".into();
        e.listas[2].filas = super::super::filas_de(
            "- [ ] diseñar la viga V-101 por flexión ⏫ #tarea3 ➕ 2026-10-03\n\
             - [ ] leer ACI 318 capítulo 9 📚 ➕ 2026-10-01\n\
             - [ ] resolver los ejercicios de cortante #práctica\n\
             - [x] entregar el informe de laboratorio de vigas",
        );
        for l in &mut e.listas {
            for (i, f) in l.filas.iter_mut().enumerate() {
                f.indice = i;
            }
        }
        e.vista = Vista::Kanban;
        e.foco = Foco::Apuntar;
        let (w, h) = (1600, 900);
        let marco = Rect {
            x: 0,
            y: 0,
            ancho: w,
            alto: h,
        };
        crate::ventanita::muestra("tareas-kanban-tienda", w, h, |p, motor| {
            cargar_minis(&mut e, motor);
            pintar_todo(&mut e, p, marco, 1.25, &textos)
        });
    }

    /// La muestra con mas de todo para la vista en cuadrados: emoticonos en
    /// varias tareas, una con tres fotos, una solo foto ya hecha. Datos de
    /// ejemplo, nunca del usuario.
    fn con_fotos_y_emoticonos(e: &mut Estado) {
        let enlace = |n: &str| format!("pixpin:files/tesis/pc/general/archivos/{n}");
        let mas = super::super::filas_de(&format!(
            "- [ ] 🔥 ❤️ 🇵🇪 👨‍💻 planos de la casa nueva para la reunion del lunes ![img 01]({}) ![img 02]({}) ![img 03]({}) ➕ 2026-10-01\n- [ ] 📚 resumen del articulo de Ostrom 🧠\n- [x] ![img 01]({}) ➕ 2026-09-30\n- [ ] ✅ 🛒 comprar cartulinas y cola",
            enlace("p1.png"),
            enlace("p2.png"),
            enlace("p3.png"),
            enlace("hecha.png"),
        ));
        let l = &mut e.listas[2];
        l.filas.extend(mas);
        for (i, f) in l.filas.iter_mut().enumerate() {
            f.indice = i;
        }
        for (n, color) in [
            ("p1.png", [60, 120, 220]),
            ("p2.png", [60, 200, 120]),
            ("p3.png", [200, 60, 160]),
            ("hecha.png", [230, 200, 60]),
        ] {
            e.rutas
                .insert(("t".into(), enlace(n)), Some(foto(n, color)));
        }
        e.listas[0].filas[0].texto.push_str(" 🔧 🚿");
    }

    #[test]
    fn en_el_tablero_las_flechas_bajan_por_la_columna_y_la_vista_se_cambia() {
        let textos = Catalogo::nuevo(Idioma::Espanol);
        let raiz = std::env::temp_dir().join(format!("pixpin-tareas-v4-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        let u = Ubicacion::Portable { raiz: raiz.clone() };
        let mut e = muestra_estado();
        hacer(&mut e, Accion::Vista(Vista::Horario), &textos, &u, "PC01");
        assert!(hacer(
            &mut e,
            Accion::Vista(Vista::Kanban),
            &textos,
            &u,
            "PC01"
        ));
        assert_eq!(Vista::leer(&raiz), Vista::Kanban, "se recuerda");
        colocar(&mut e);
        let orden = tarjetas::en_orden(&e.colocadas);
        let t = |e: &mut Estado, vk: u32| tecla(e, vk, false, false, &textos, &u, "PC01");
        t(&mut e, VK_ABAJO);
        assert_eq!(e.foco, Foco::Tarjeta(orden[0].0, orden[0].1));
        t(&mut e, VK_ABAJO);
        assert_eq!(e.foco, Foco::Tarjeta(orden[1].0, orden[1].1));
        // Caso negativo: arriba desde lo alto de la columna sale a la caja,
        // y en el horario las flechas no mueven el foco de las tarjetas (son
        // del calendario).
        t(&mut e, VK_ARRIBA);
        t(&mut e, VK_ARRIBA);
        assert_eq!(e.foco, Foco::Apuntar);
        hacer(&mut e, Accion::Vista(Vista::Horario), &textos, &u, "PC01");
        assert!(e.horario.is_some(), "el calendario, leido al entrar");
        e.foco = Foco::Tarjeta(orden[1].0, orden[1].1);
        t(&mut e, VK_DERECHA);
        assert_eq!(e.foco, Foco::Tarjeta(orden[1].0, orden[1].1));
        assert_eq!(Vista::leer(&raiz), Vista::Horario);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// El tablero de prueba: el Inbox con «arena» y «pan» y la lista «Obra»
    /// con «yeso», de verdad en disco, leido y colocado como lo haria
    /// `pintar_todo` (sin ventana).
    fn tablero_de_prueba(nombre: &str) -> (PathBuf, Ubicacion, Estado) {
        use pindesk_proyecto::almacen;
        let raiz =
            std::env::temp_dir().join(format!("pixpin-kanban-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let obra = almacen::Ficha::nueva("Obra", 1, "PC01");
        almacen::Indice {
            proyectos: vec![obra.clone()],
            ..Default::default()
        }
        .guardar(&raiz)
        .unwrap();
        crate::pedidos::anadir_tarea(&raiz, &obra.id, "PC01", None, "yeso", "Obra").unwrap();
        super::super::apuntar(&raiz, "PC01", "arena").unwrap();
        super::super::apuntar(&raiz, "PC01", "pan").unwrap();
        let u = Ubicacion::Portable { raiz: raiz.clone() };
        let mut e = Estado::nuevo();
        e.vista = Vista::Kanban;
        e.recargar(&u);
        colocar_tablero(&mut e);
        (raiz, u, e)
    }

    fn colocar_tablero(e: &mut Estado) {
        let g = tarjetas::agrupar(&e.listas, &[], e.hoy, &|_, _| false);
        let (c, cols, _) = kanban::disponer(
            &g,
            &|_| false,
            &mut |_, _, l| l * 0.6,
            &kanban::Medidas {
                ancho: 628.0,
                columna_min: COLUMNA_MIN,
                columna_max: COLUMNA_MAX,
                hueco: HUECO_REJILLA,
                relleno: RELLENO_COLUMNA,
                encabezado: ENCABEZADO,
                pliegue: PLIEGUE,
                entre_bandas: ENTRE_GRUPOS,
                vacia: VACIA,
                escala: 1.0,
            },
        );
        e.colocadas = rejilla::colocadas(&c);
        e.celdas = c;
        e.columnas = cols;
    }

    /// El punto de la ventana en el centro de la columna de la lista `li`.
    fn sobre_la_columna(e: &Estado, li: usize) -> (f32, f32) {
        let c = e.columnas.iter().find(|c| c.lista == li).unwrap().caja;
        let (_, arriba) = e.alturas(1.0);
        (
            MARGEN + c.x + c.ancho / 2.0,
            arriba + c.y + c.alto - 4.0 - e.scroll,
        )
    }

    #[test]
    fn arrastrar_una_tarjeta_a_otra_columna_la_pasa_a_esa_lista() {
        let textos = Catalogo::nuevo(Idioma::Espanol);
        let (raiz, u, mut e) = tablero_de_prueba("mover");
        let inbox = e.listas.iter().position(super::super::es_inbox).unwrap();
        let obra = e.listas.iter().position(|l| !l.guardados).unwrap();
        // Dos columnas, una por lista.
        assert_eq!(e.columnas.len(), 2);
        let arena = e.listas[inbox]
            .filas
            .iter()
            .position(|f| f.texto == "arena")
            .unwrap();
        e.botones.raton = sobre_la_columna(&e, obra);
        let ag = Agarre {
            lista: inbox,
            fila: arena,
            desde: (0.0, 0.0),
            arrastrando: true,
        };
        soltar_tarjeta(&mut e, ag, 1.0, &textos, &u);
        // En disco: «arena» salio del Inbox y entro al final de «Obra».
        let (listas, _) = super::super::reunir(&raiz);
        let textos_de = |l: &Lista| l.filas.iter().map(|f| f.texto.clone()).collect::<Vec<_>>();
        let inbox2 = listas.iter().find(|l| super::super::es_inbox(l)).unwrap();
        let obra2 = listas.iter().find(|l| !l.guardados).unwrap();
        assert_eq!(textos_de(inbox2), ["pan"]);
        assert_eq!(textos_de(obra2), ["yeso", "arena"]);
        // El foco sigue a la tarea en su nueva lista.
        let li = e.listas.iter().position(|l| !l.guardados).unwrap();
        assert_eq!(e.foco, Foco::Tarjeta(li, 1));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn soltarla_en_su_columna_o_fuera_del_tablero_no_mueve_nada() {
        let textos = Catalogo::nuevo(Idioma::Espanol);
        let (raiz, u, mut e) = tablero_de_prueba("quieta");
        let inbox = e.listas.iter().position(super::super::es_inbox).unwrap();
        let antes = super::super::reunir(&raiz).0;
        let ag = Agarre {
            lista: inbox,
            fila: 0,
            desde: (0.0, 0.0),
            arrastrando: true,
        };
        // En su misma columna.
        e.botones.raton = sobre_la_columna(&e, inbox);
        soltar_tarjeta(&mut e, ag, 1.0, &textos, &u);
        // Muy por debajo de todas las columnas.
        e.botones.raton = (100.0, 5_000.0);
        soltar_tarjeta(&mut e, ag, 1.0, &textos, &u);
        let despues = super::super::reunir(&raiz).0;
        let cuantas = |v: &[Lista]| v.iter().map(|l| l.filas.len()).collect::<Vec<_>>();
        assert_eq!(cuantas(&antes), cuantas(&despues));
        assert!(e.aviso.is_none(), "ni siquiera un aviso");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn el_tablero_se_elige_con_ctrl_k_y_se_recuerda() {
        let textos = Catalogo::nuevo(Idioma::Espanol);
        let raiz = std::env::temp_dir().join(format!("pixpin-kanban-ctrlk-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        let u = Ubicacion::Portable { raiz: raiz.clone() };
        let mut e = muestra_estado();
        assert!(tecla(&mut e, VK_K, true, false, &textos, &u, "PC01"));
        assert_eq!(e.vista, Vista::Kanban);
        assert_eq!(Vista::leer(&raiz), Vista::Kanban, "se recuerda");
        // Caso negativo: K sin Ctrl no cambia la vista.
        e.foco = Foco::Tarjeta(0, 0);
        tecla(&mut e, VK_T, false, false, &textos, &u, "PC01");
        assert_eq!(e.vista, Vista::Kanban);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn el_doble_clic_en_una_tarjeta_la_corrige() {
        let a = Accion::Enfocar(0, 1);
        assert_eq!(al_doble_clic(a), Accion::Editar(0, 1));
        // Caso negativo: el doble clic en la casilla o en un boton sigue
        // siendo lo mismo (marcar dos veces es marcar y desmarcar), y la
        // miniatura se pinea con un clic, no se corrige.
        assert_eq!(al_doble_clic(Accion::Marcar(0, 1)), Accion::Marcar(0, 1));
        assert_eq!(al_doble_clic(Accion::Fondo), Accion::Fondo);
        assert_eq!(
            al_doble_clic(Accion::Imagen(0, 1, 0)),
            Accion::Imagen(0, 1, 0)
        );
    }

    #[test]
    fn un_clic_elige_al_padre_y_lo_apuntado_va_a_la_columna_en_la_que_se_esta() {
        use super::super::destino::Destino;
        let mut e = muestra_estado();
        // Sin elegir nada, lo apuntado va al Inbox, la primera columna.
        assert_eq!(e.lista_destino(), Some(0));
        assert_eq!(columna_de_accion(Accion::Enfocar(1, 0)), Some(1));
        assert_eq!(columna_de_accion(Accion::Sub(2, 0, 0)), Some(2));
        assert_eq!(columna_de_accion(Accion::Plegar(1)), Some(1));
        assert_eq!(columna_de_accion(Accion::Apuntar), None);
        let obra = e.listas[1].clave();
        elegir_destino(&mut e, Destino::Lista(obra));
        assert_eq!(e.lista_destino(), Some(1));
        assert_eq!(
            e.nombre_del_destino().as_deref(),
            Some("Pendientes de obra")
        );
        // Un clic en su tarea la elige como padre (y se escribe); otro la suelta.
        elegir_padre(&mut e, 1, 0, None);
        assert_eq!(
            e.sub_de.as_ref().map(|d| d.indice),
            Some(e.listas[1].filas[0].indice)
        );
        assert_eq!(e.foco, Foco::Apuntar);
        elegir_padre(&mut e, 1, 0, None);
        assert!(e.sub_de.is_none());
        assert_eq!(e.foco, Foco::Tarjeta(1, 0));
        // Caso negativo: lo hecho no se elige.
        let hecha = e.listas[1].filas.iter().position(|f| f.hecha).unwrap();
        elegir_padre(&mut e, 1, hecha, None);
        assert!(e.sub_de.is_none());
        // Elegido, irse a otra columna lo suelta.
        elegir_padre(&mut e, 1, 0, None);
        let tesis = e.listas[2].clave();
        elegir_destino(&mut e, Destino::Lista(tesis));
        assert!(e.sub_de.is_none());
        // Y si su tarea cambia en otro aparato, al releer, tambien.
        elegir_padre(&mut e, 2, 0, None);
        assert!(e.sub_de.is_some());
        e.soltar_padre_si_no_sigue();
        assert!(e.sub_de.is_some(), "sigue ahi tal cual");
        e.listas[2].filas[0].crudo = "otra cosa".into();
        e.soltar_padre_si_no_sigue();
        assert!(e.sub_de.is_none());
    }

    #[test]
    fn programadas_dice_el_dia_y_la_hora_en_el_idioma_de_la_app() {
        let es = Catalogo::nuevo(Idioma::Espanol);
        let en = Catalogo::nuevo(Idioma::Ingles);
        // El martes 15 de diciembre de 2026, a las 9:05.
        let dia = mini::Fecha {
            anio: 2026,
            mes: 12,
            dia: 15,
        }
        .dias();
        let p = Programada {
            lista: 0,
            indice: 0,
            crudo: "x".into(),
            texto: "x".into(),
            hora: (dia * 1440 + 9 * 60 + 5) * 60_000,
            tipo: programadas::Tipo::Recordatorio,
            subtarea: false,
        };
        assert_eq!(
            rotulo_de_grupo(programadas::Grupo::OtroDia(dia), &es),
            "Martes 15 dic"
        );
        assert_eq!(rotulo_de_grupo(programadas::Grupo::Hoy, &es), "Hoy");
        assert_eq!(rotulo_de_programada(&p, false, &es), "9:05");
        // La vencida lleva su dia delante, en el orden de cada idioma.
        assert_eq!(rotulo_de_programada(&p, true, &es), "15 dic · 9:05");
        assert!(rotulo_de_programada(&p, true, &en).ends_with("15 · 9:05"));
        // En la pantalla de Programadas, la vencida en dos renglones.
        assert_eq!(
            programadas_ui::renglones_de_hora(&p, true, &es),
            (Some("15 dic".to_string()), "9:05".to_string())
        );
        assert_eq!(
            programadas_ui::renglones_de_hora(&p, false, &es),
            (None, "9:05".to_string())
        );
    }

    #[test]
    fn el_boton_derecho_sabe_de_que_tarea_es_cada_zona() {
        assert_eq!(tarea_de(Accion::Mas(2, 3)), Some((2, 3)));
        assert_eq!(tarea_de(Accion::PlegarSubs(2, 3)), Some((2, 3)));
        assert_eq!(tarea_de(Accion::NivelDe(2, 3)), Some((2, 3)));
        assert_eq!(tarea_de(Accion::PinearTodas(1, 0)), Some((1, 0)));
        assert_eq!(tarea_de(Accion::Imagen(0, 4, 1)), Some((0, 4)));
        // Caso negativo: el fondo, la caja o un encabezado no tienen menu.
        assert_eq!(tarea_de(Accion::Fondo), None);
        assert_eq!(tarea_de(Accion::EnfocarApuntar), None);
        assert_eq!(tarea_de(Accion::BorrarLista(0)), None);
    }

    #[test]
    fn el_menu_de_una_tarea_va_en_el_orden_de_android_y_solo_ofrece_lo_que_se_puede_hacer() {
        let textos = Catalogo::nuevo(Idioma::Espanol);
        let acciones = |hecha, imagenes, con_hora| -> Vec<Accion> {
            menu_de_tarea(0, 1, hecha, imagenes, con_hora, &textos)
                .into_iter()
                .map(|(_, _, a)| a)
                .collect()
        };
        // Pendiente sin hora: lo de Android primero, lo del PC despues y
        // Quitar al final.
        assert_eq!(
            acciones(false, 2, false),
            [
                Accion::NuevaSub(0, 1, None),
                Accion::Repartir(0, 1),
                Accion::ElegirHora(0, 1),
                Accion::Llamarme(0, 1),
                Accion::Marcar(0, 1),
                Accion::Editar(0, 1),
                Accion::CopiarTexto(0, 1),
                Accion::PinearTodas(0, 1),
                Accion::FijarPin(0, 1),
                Accion::Quitar(0, 1),
            ]
        );
        // Con hora: «Otra hora…», «Nivel de aviso…» y «No recordar».
        let con = acciones(false, 0, true);
        assert_eq!(
            &con[..5],
            [
                Accion::NuevaSub(0, 1, None),
                Accion::Repartir(0, 1),
                Accion::ElegirHora(0, 1),
                Accion::NivelDe(0, 1),
                Accion::OlvidarHora(0, 1),
            ]
        );
        let m = menu_de_tarea(0, 1, false, 0, true, &textos);
        assert!(m.iter().any(|(_, t, _)| t == "Otra hora…"), "{m:?}");
        assert!(m.iter().any(|(_, t, _)| t.starts_with("Mover a")), "{m:?}");
        // Caso negativo: una hecha no se recuerda ni se fija como pin, sin
        // imagenes no hay «Pinear», y los numeros no se repiten.
        let hecha = acciones(true, 0, false);
        assert!(!hecha.contains(&Accion::ElegirHora(0, 1)));
        assert!(!hecha.contains(&Accion::Llamarme(0, 1)));
        assert!(!hecha.contains(&Accion::FijarPin(0, 1)));
        assert!(!hecha.contains(&Accion::PinearTodas(0, 1)));
        let m = menu_de_tarea(0, 1, true, 0, false, &textos);
        assert!(
            m.iter()
                .any(|(_, t, _)| t.starts_with("Marcar como pendiente")),
            "{m:?}"
        );
        let ids: HashSet<u32> = menu_de_tarea(0, 1, false, 1, true, &textos)
            .iter()
            .map(|x| x.0)
            .collect();
        assert_eq!(
            ids.len(),
            menu_de_tarea(0, 1, false, 1, true, &textos).len()
        );
    }

    #[test]
    fn el_chip_del_padre_va_encima_de_la_caja_y_baja_lo_demas_como_en_android() {
        let mut e = muestra_estado();
        let (caja, contenido) = e.alturas(1.0);
        assert!(!e.con_chip());
        // Elegida una tarea como padre, el chip ocupa su fila sobre la caja:
        // la caja y las tarjetas bajan lo que mide (y su hueco).
        elegir_padre(&mut e, 0, 0, None);
        assert!(e.sub_de.is_some() && e.con_chip());
        let (caja2, contenido2) = e.alturas(1.0);
        assert_eq!(caja2 - caja, alto_chip(1.0) + 6.0);
        assert_eq!(contenido2 - contenido, alto_chip(1.0) + 6.0);
        // Con la escala, crece con ella.
        assert_eq!(
            e.alturas(2.0).0 - alturas(2.0, false).0,
            (alto_chip(1.0) + 6.0) * 2.0
        );
        // Caso negativo: con la lupa abierta (la busqueda ocupa el sitio de
        // la caja) o corrigiendo una tarea, sin chip.
        e.abrir_lupa();
        assert!(!e.con_chip());
        assert_eq!(e.alturas(1.0), (caja, contenido));
        e.vaciar_busqueda();
        assert!(e.con_chip());
        e.corrigiendo = Some((e.listas[1].clone(), e.listas[1].filas[0].clone()));
        assert!(!e.con_chip());
    }

    /// **La cabecera y la caja de Android a cualquier ancho y escala**: lupa,
    /// campana y Kanban · Horario (y la ✕) en ese orden; en la caja el clip,
    /// el microfono y «Enviar»; nada montado en nada de 360 a 1600 de ancho.
    #[test]
    #[ignore = "necesita GPU; ejecutar con --ignored"]
    fn la_cabecera_y_la_caja_son_las_de_android_sin_pisarse_a_ningun_ancho() {
        let textos = Catalogo::nuevo(Idioma::Espanol);
        let mut e = muestra_estado();
        elegir_padre(&mut e, 0, 0, None);
        let solapan = |a: RectF, b: RectF| {
            a.x < b.x + b.ancho - 0.5
                && b.x < a.x + a.ancho - 0.5
                && a.y < b.y + b.alto - 0.5
                && b.y < a.y + a.alto - 0.5
        };
        for escala in [1.0_f32, 1.5, 2.0] {
            for logico in [360_u32, 480, 660, 900, 1200, 1600] {
                let w = (logico as f32 * escala) as u32;
                let h = (800.0 * escala) as u32;
                let marco = Rect {
                    x: 0,
                    y: 0,
                    ancho: w,
                    alto: h,
                };
                crate::ventanita::muestra(
                    &format!("tareas-cabecera-{logico}-x{escala}"),
                    w,
                    h,
                    |p, motor| {
                        cargar_minis(&mut e, motor);
                        pintar_todo(&mut e, p, marco, escala, &textos);
                    },
                );
                let zona = |a: Accion| {
                    e.botones
                        .zona_de(a)
                        .unwrap_or_else(|| panic!("{a:?} a {logico} x{escala}"))
                };
                let barra = [
                    zona(Accion::Lupa),
                    zona(Accion::Recordatorios),
                    zona(Accion::Vista(Vista::Kanban)),
                    zona(Accion::Vista(Vista::Horario)),
                    zona(Accion::Cerrar),
                ];
                let caja = [
                    zona(Accion::ElegirImagen),
                    zona(Accion::Dictar),
                    zona(Accion::Apuntar),
                ];
                let chip = zona(Accion::SoltarPadre);
                // En el orden de Android, de izquierda a derecha, sin pisarse
                // y dentro de la ventana.
                for fila in [&barra[..], &caja[..]] {
                    for par in fila.windows(2) {
                        assert!(
                            par[0].x + par[0].ancho <= par[1].x + 0.5,
                            "{par:?} a {logico} x{escala}"
                        );
                    }
                    assert!(
                        fila[0].x >= 0.0
                            && fila[fila.len() - 1].x + fila[fila.len() - 1].ancho <= w as f32
                    );
                }
                // El titulo (20 del borde) cabe antes de la lupa.
                assert!(
                    barra[0].x >= 20.0 * escala + 40.0 * escala,
                    "a {logico} x{escala}"
                );
                // El chip, en su fila encima de la caja.
                let (y_caja, _) = e.alturas(escala);
                assert!(chip.y + chip.alto <= y_caja, "a {logico} x{escala}");
                for b in barra.iter().chain(caja.iter()) {
                    assert!(
                        !solapan(chip, *b),
                        "el chip pisa {b:?} a {logico} x{escala}"
                    );
                }
            }
        }
    }

    #[test]
    fn f2_pone_la_tarea_en_la_caja_y_esc_la_deja_como_estaba() {
        let textos = Catalogo::nuevo(Idioma::Espanol);
        let u = Ubicacion::Portable {
            raiz: std::env::temp_dir().join("pixpin-tareas-f2-no-existe"),
        };
        let mut e = muestra_estado();
        e.foco = Foco::Tarjeta(1, 0);
        assert!(tecla(&mut e, VK_F2, false, false, &textos, &u, "PC01"));
        assert_eq!(e.foco, Foco::Apuntar);
        assert_eq!(e.campo.texto(), "revisar puntales del segundo piso");
        assert_eq!(e.corrigiendo.as_ref().map(|(_, f)| f.indice), Some(0));
        // Esc suelta la correccion y vacia la caja, sin cerrar la ventana.
        assert!(tecla(&mut e, VK_ESCAPE, false, false, &textos, &u, "PC01"));
        assert!(e.corrigiendo.is_none() && e.campo.texto().is_empty());
        // Caso negativo: F2 sin una tarea con el foco no hace nada.
        tecla(&mut e, VK_F2, false, false, &textos, &u, "PC01");
        assert!(e.corrigiendo.is_none());
    }

    #[test]
    fn ctrl_k_y_ctrl_h_cambian_la_vista_y_la_lupa_busca_en_el_sitio_de_la_caja() {
        let textos = Catalogo::nuevo(Idioma::Espanol);
        let raiz = std::env::temp_dir().join(format!("pixpin-tareas-v5-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        let u = Ubicacion::Portable { raiz: raiz.clone() };
        let mut e = muestra_estado();
        con_fotos_y_emoticonos(&mut e);
        assert_eq!(e.vista, Vista::Kanban, "se abre en el tablero");
        // Caso negativo: la H sin Ctrl no cambia la vista, y ni Ctrl+L (la
        // lista) ni Ctrl+T (las tarjetas), quitadas, tampoco.
        tecla(&mut e, VK_H, false, false, &textos, &u, "PC01");
        assert_eq!(e.vista, Vista::Kanban);
        tecla(&mut e, VK_L, true, false, &textos, &u, "PC01");
        assert_eq!(e.vista, Vista::Kanban);
        tecla(&mut e, VK_H, true, false, &textos, &u, "PC01");
        assert_eq!(e.vista, Vista::Horario);
        tecla(&mut e, VK_T, true, false, &textos, &u, "PC01");
        assert_eq!(e.vista, Vista::Horario);
        // Y del horario se vuelve con Ctrl+K (sus teclas son del calendario,
        // los atajos de la vista no).
        tecla(&mut e, VK_K, true, false, &textos, &u, "PC01");
        assert_eq!(e.vista, Vista::Kanban);
        assert_eq!(Vista::leer(&raiz), Vista::Kanban);
        // La lupa (Ctrl+F): la busqueda ocupa el sitio de la caja, y un
        // emoticono escrito en ella encuentra lo que lo lleva.
        tecla(&mut e, VK_F, true, false, &textos, &u, "PC01");
        assert!(e.lupa);
        assert_eq!((e.foco, e.entrada()), (Foco::Buscar, Foco::Buscar));
        e.buscar.poner("🔥");
        let g = tarjetas::agrupar(
            &e.listas,
            &tarjetas::palabras(e.buscar.texto()),
            e.hoy,
            &|_, _| false,
        );
        let salen: usize = g.iter().map(|g| g.arriba.len() + g.hechas.len()).sum();
        assert_eq!(salen, 1, "solo la que lleva 🔥");
        // La lupa tachada (la de Android, `SearchOff`) la cierra: vuelve la
        // caja de apuntar.
        hacer(&mut e, Accion::Lupa, &textos, &u, "PC01");
        assert!(!e.lupa && e.buscar.texto().is_empty());
        assert_eq!(e.entrada(), Foco::Apuntar);
        // Caso negativo: Esc con la lupa abierta y nada escrito la cierra,
        // sin cerrar la ventana.
        tecla(&mut e, VK_F, true, false, &textos, &u, "PC01");
        assert!(tecla(&mut e, VK_ESCAPE, false, false, &textos, &u, "PC01"));
        assert!(!e.lupa);
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
