//! **La llamada secreta** (B11, v0.72 del movil): una nota de voz con hora
//! suena como si llamaran, y al contestar se oye **por el aparato de las
//! llamadas**.
//!
//! Es `pin/LlamadaSecretaActivity.kt` y el trozo de `RecordatorioReceiver`
//! que la dispara: **no hay campo nuevo**, es `clase = VOZ` con `recuerdaEn`.
//! Al llegar la hora:
//!
//! - **Sonando**: una ventanita «Llamada entrante» encima de todo, con el
//!   nombre de la nota, Contestar y Colgar, y el tono de llamada de Windows
//!   (`C:\Windows\Media\Ring01.wav`) por los altavoces, en bucle. Si nadie
//!   contesta en [`SEGUNDOS_SONANDO`], se corta y queda dicho como «llamada
//!   perdida»: un globo (`pindesk_shell::aviso`) y un pin, que es lo que de
//!   verdad avisa.
//! - **Contestada**: la nota por **la salida de comunicaciones** de Windows
//!   (`eCommunications`: los cascos con microfono, el auricular), que es el
//!   `MODE_IN_COMMUNICATION` del movil: nadie alrededor oye el recado. Hay
//!   altavoz, como en el movil, y el reloj de la llamada. Al acabar la nota,
//!   cuelga sola.
//!
//! No toca el audio del sistema: pedir la salida de llamadas a Media
//! Foundation no cambia nada de lo que el usuario tiene puesto.
//!
//! **Hecha para el PC** (6-dic-2026, el dueno: «mas pensada para una
//! computadora, que aparezca de una forma buena, entendible»): ya no es la
//! pantalla de telefono de 340 x 520 con redondos enormes. Sonando es una
//! tarjeta baja junto a la bandeja (Contestar / Colgar y «Volver a llamar
//! en»); contestada, **una barra de llamada** que no tapa el trabajo: quien
//! llama, el reloj, que hace la IA y, a la derecha, Más tarde, Lo hablado,
//! Silenciar, Altavoz y Colgar. Se arrastra por cualquier sitio que no sea
//! un boton y crece hacia arriba al abrir lo hablado. Con el teclado: Intro
//! o Espacio contestan, Esc cuelga, M silencia, A pone el altavoz y T
//! ensena lo hablado (`pindesk_ui::voz_de_escritorio`). Los colores son los
//! de las barras de Aurora, de dia o de noche como Windows.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::{Context, Result};
use pindesk_audio::{Rol, Salida};
use pindesk_geom::Rect;
use pindesk_proyecto::cuaderno::{Clase, Cuaderno};
use pindesk_render::{Color, Pintor, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};

use crate::caja_dibujo::hex;
use crate::overlay::Recursos;
use crate::v2::pal;
use crate::ventanita::{Botones, centrado_en};

/// Cuanto suena antes de darla por perdida (`SEGUNDOS_SONANDO = 45`).
pub const SEGUNDOS_SONANDO: u64 = 45;

/// Lo que tarda en colgar sola tras acabar la nota (`postDelayed(..., 900)`).
const COLGAR_TRAS_MS: u64 = 900;

/// Los tonos de llamada que trae Windows, por orden de preferencia.
const TONOS: [&str; 3] = ["Ring01.wav", "Windows Ringin.wav", "Ring02.wav"];

/// Una llamada que sonar: el audio, quien «llama» y de que mensaje es (para
/// volver a llamar mas tarde).
///
/// **La misma tarjeta sirve para el horario de clases** (17-oct-2026,
/// `horario.rs`): entonces quien «llama» es la asignatura, `detalle` dice
/// su hora y su aula, la tarjeta sale en el centro de la pantalla (como un
/// anuncio, lo pidio el usuario) y al contestar suena la nota de voz de esa
/// clase o, si no hay, la voz de la app lee `texto`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Llamada {
    /// La nota de voz que se oye al contestar, si hay.
    pub audio: Option<PathBuf>,
    pub nombre: String,
    /// La carpeta de la conversacion y el `id` de la nota de voz
    /// (`EXTRA_MENSAJE` del movil, v0.98.6). En una clase, la carpeta va
    /// vacia y `mensaje` es el id de su aviso (`horario:…`).
    pub carpeta: PathBuf,
    pub mensaje: String,
    /// Lo que se lee bajo el nombre (la hora y el aula de la clase). Vacio
    /// en la llamada secreta.
    pub detalle: String,
    /// Lo que lee la voz de la app al contestar, tras la nota si la hay.
    pub texto: Option<String>,
    /// **Sin tono** (Android `e1d5905a`): la llamada de una tarea de nivel 2
    /// con Windows en «No molestar», o la del 3 si Ajustes no deja sonar.
    pub sin_tono: bool,
}

impl Llamada {
    /// La de una clase: en el centro de la pantalla y no en la esquina.
    pub fn es_de_horario(&self) -> bool {
        self.mensaje.starts_with(crate::horario::PREFIJO)
    }
}

/// **Los minutos de «Volver a llamar en»** (`VOLVER_EN` del movil, v0.98.6,
/// pedido por el usuario: «si se tiene que cortar y no escucha, que pueda
/// ponerlo para que me llame en 5 min, 15, 30, 1 hora o 2»).
pub const VOLVER_EN: [u32; 5] = [5, 15, 30, 60, 120];

/// Lo que dice el boton de volver en `minutos`: «5 min» o «1 h», como el
/// movil (`if (min < 60) "$min min" else "${min / 60} h"`).
pub fn rotulo_de_volver(minutos: u32) -> String {
    if minutos < 60 {
        format!("{minutos} min")
    } else {
        format!("{} h", minutos / 60)
    }
}

/// La hora (UTC) a la que vuelve a llamar si se pide en `minutos`.
pub fn hora_de_volver(ahora_utc_ms: i64, minutos: u32) -> i64 {
    ahora_utc_ms + i64::from(minutos) * 60_000
}

/// **Quien «llama»**: lo guarda el movil en sus preferencias
/// (`llamada_secreta`, clave `quien:<mensaje>`), en el aparato y fuera del
/// mensaje, asi que no viaja con la sincronizacion. Aqui igual: un fichero
/// junto a los datos con las mismas claves.
const FICHERO_QUIEN: &str = "llamada_secreta.json";

fn clave_quien(mensaje: &str) -> String {
    format!("quien:{mensaje}")
}

fn leer_quien(raiz: &Path) -> serde_json::Map<String, serde_json::Value> {
    std::fs::read_to_string(raiz.join(FICHERO_QUIEN))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// El nombre que el usuario le puso a la llamada de la nota `mensaje`, o
/// `None` si no le puso ninguno (entonces sale el nombre de la nota).
pub fn quien_llama(raiz: &Path, mensaje: &str) -> Option<String> {
    leer_quien(raiz)
        .get(&clave_quien(mensaje))?
        .as_str()
        .filter(|t| !t.trim().is_empty())
        .map(str::to_string)
}

/// Apunta (o, en blanco, olvida) quien llama en la nota `mensaje`
/// (`ponerQuienLlama`). Va por un temporal: un corte a medias no puede dejar
/// los nombres de todas las llamadas en un fichero roto.
pub fn poner_quien_llama(raiz: &Path, mensaje: &str, nombre: &str) -> std::io::Result<()> {
    let mut todos = leer_quien(raiz);
    let nombre = nombre.trim();
    if nombre.is_empty() {
        todos.remove(&clave_quien(mensaje));
    } else {
        todos.insert(clave_quien(mensaje), serde_json::Value::from(nombre));
    }
    std::fs::create_dir_all(raiz)?;
    let destino = raiz.join(FICHERO_QUIEN);
    let temporal = destino.with_extension("json.tmp");
    std::fs::write(&temporal, serde_json::to_vec_pretty(&todos)?)?;
    std::fs::rename(&temporal, &destino)
}

/// Quien llama en `m`, que vive en `carpeta` (`<raiz>/proyectos/<id>`): el
/// que se le puso al programarla y, si no, el nombre de la nota sin
/// extension (vacio si no tiene; quien pinta pone «Llamada»).
pub fn quien_llama_en(carpeta: &Path, m: &pindesk_proyecto::cuaderno::Mensaje) -> String {
    carpeta
        .parent()
        .and_then(Path::parent)
        .and_then(|raiz| quien_llama(raiz, &m.id))
        .unwrap_or_else(|| nombre_de_la_llamada(&m.nombre))
}

/// **Si un recordatorio vencido es una llamada secreta**: el mensaje `id`
/// de la conversacion en `carpeta` es una nota de voz y su audio esta en
/// este equipo. Si no, `None`, y el recordatorio sale como siempre (un pin).
pub fn de_un_recordatorio(carpeta: &Path, id: &str) -> Option<Llamada> {
    let c = Cuaderno::leer_de(carpeta).ok()?;
    de_un_cuaderno(&c, carpeta, id)
}

/// Lo mismo sobre un cuaderno ya leido (para las pruebas).
pub fn de_un_cuaderno(c: &Cuaderno, carpeta: &Path, id: &str) -> Option<Llamada> {
    let m = c.mensajes.iter().find(|m| m.id == id)?;
    if m.clase != Some(Clase::Voz) {
        return None;
    }
    // `carpeta` es `<raiz>/proyectos/<id>`: de ahi salen los dos para
    // resolver la ruta como el chat (tambien las `pixpin:files/…`).
    let proyecto = carpeta.file_name()?.to_string_lossy().into_owned();
    let raiz = carpeta.parent()?.parent()?;
    let audio = pindesk_proyecto::vista::ruta_real(raiz, &proyecto, m.ruta.as_deref()?)?;
    if !audio.is_file() {
        return None;
    }
    Some(Llamada {
        audio: Some(audio),
        nombre: quien_llama_en(carpeta, m),
        carpeta: carpeta.to_path_buf(),
        mensaje: m.id.clone(),
        detalle: String::new(),
        texto: None,
        sin_tono: false,
    })
}

/// «Quien llama»: el nombre del fichero sin extension
/// (`nombre.substringBeforeLast('.')`), o vacio si no tiene; quien pinta
/// pone entonces «Llamada».
pub fn nombre_de_la_llamada(nombre: &str) -> String {
    match nombre.rsplit_once('.') {
        Some((antes, _)) => antes.to_string(),
        None => nombre.to_string(),
    }
}

/// Los rotulos, ya traducidos en el hilo principal (el `Catalogo` no cruza
/// hilos).
#[derive(Debug, Clone)]
pub struct Rotulos {
    pub entrante: String,
    pub contestar: String,
    pub colgar: String,
    pub llamada: String,
    pub perdida: String,
    /// «Volver a llamar en», encima de los botones de los minutos.
    pub volver_en: String,
    /// Los de la llamada con IA (`crate::llamada_con_ia`).
    pub ia: crate::llamada_con_ia::Textos,
    /// Los de la barra de la llamada en el PC.
    pub barra: TextosDeLaBarra,
}

/// **Los textos de la barra de la llamada** (6-dic-2026), ya traducidos:
/// las pistas de sus botones (con su tecla) y lo que dice en cada estado.
#[derive(Debug, Clone, Default)]
pub struct TextosDeLaBarra {
    pub silenciar: String,
    pub activar: String,
    pub silenciado: String,
    pub hablado: String,
    pub mas_tarde: String,
    pub altavoz: String,
    pub colgar: String,
    /// «Intro contesta · Esc cuelga», junto a los botones de la entrante.
    pub teclas: String,
    pub tu: String,
    pub ia_nombre: String,
    pub sin_hablado: String,
    pub en_llamada: String,
}

impl TextosDeLaBarra {
    pub fn de(t: &pindesk_store::Catalogo) -> TextosDeLaBarra {
        TextosDeLaBarra {
            silenciar: t.t("llamada-barra-silenciar"),
            activar: t.t("llamada-barra-activar"),
            silenciado: t.t("llamada-barra-silenciado"),
            hablado: t.t("llamada-barra-hablado"),
            mas_tarde: t.t("llamada-barra-mas-tarde"),
            altavoz: t.t("llamada-barra-altavoz"),
            colgar: t.t("llamada-barra-colgar"),
            teclas: t.t("llamada-barra-teclas"),
            tu: t.t("llamada-barra-tu"),
            ia_nombre: t.t("llamada-ia-nombre"),
            sin_hablado: t.t("llamada-barra-sin-hablado"),
            en_llamada: t.t("llamada-barra-en-llamada"),
        }
    }
}

/// Una llamada que hay que volver a poner: la nota y la hora (UTC). La
/// escribe en el cuaderno el bucle principal, que es quien lleva el vigia
/// de los recordatorios, igual que saca el pin de las perdidas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Volver {
    pub carpeta: PathBuf,
    pub mensaje: String,
    pub cuando_utc_ms: i64,
}

/// Las llamadas que piden volver, esperando al bucle principal.
static VOLVER: Mutex<Vec<Volver>> = Mutex::new(Vec::new());

/// Las que piden volver desde la ultima vez, y deja la lista vacia.
pub fn tomar_volver() -> Vec<Volver> {
    VOLVER
        .lock()
        .map(|mut v| std::mem::take(&mut *v))
        .unwrap_or_default()
}

/// **Volver a llamar dentro de `minutos`** (`volverALlamar` del movil): la
/// misma alarma de la nota, a otra hora. Se apunta para el bucle principal
/// y se le da un toque; quien llama cuelga despues.
fn pedir_volver(llamada: &Llamada, minutos: u32, ahora_utc_ms: i64, hwnd_app: isize) {
    let v = Volver {
        carpeta: llamada.carpeta.clone(),
        mensaje: llamada.mensaje.clone(),
        cuando_utc_ms: hora_de_volver(ahora_utc_ms, minutos),
    };
    tracing::info!(minutos, mensaje = %v.mensaje, "la llamada secreta vuelve mas tarde");
    if let Ok(mut cola) = VOLVER.lock() {
        cola.push(v);
    }
    pindesk_shell::despertar(windows::Win32::Foundation::HWND(hwnd_app as *mut _));
}

/// Las llamadas que nadie contesto, esperando a que el bucle principal saque
/// su pin (es el que tiene los pines).
static PERDIDAS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Las perdidas desde la ultima vez, y deja la lista vacia.
pub fn tomar_perdidas() -> Vec<String> {
    PERDIDAS
        .lock()
        .map(|mut v| std::mem::take(&mut *v))
        .unwrap_or_default()
}

/// **Hace sonar la llamada**, en su propio hilo. `hwnd_app` es la ventana
/// principal como entero (`HWND` no cruza hilos): a ella se le da el toque
/// si se pierde, y su icono de la bandeja lleva el globo.
pub fn lanzar(llamada: Llamada, rotulos: Rotulos, hwnd_app: isize) {
    lanzar_con(llamada, rotulos, hwnd_app, false);
}

/// **Llamar a la IA ya** (la entrada «Llamar a la IA…» de la bandeja): la
/// tarjeta sale ya contestada, sin tono ni recado, y habla la IA
/// (`crate::llamada_con_ia`). Sin «volver a llamar»: no hay nota que
/// volver a poner.
pub fn lanzar_contestada(llamada: Llamada, rotulos: Rotulos, hwnd_app: isize) {
    lanzar_con(llamada, rotulos, hwnd_app, true);
}

fn lanzar_con(llamada: Llamada, rotulos: Rotulos, hwnd_app: isize, contestada: bool) {
    let hecho = std::thread::Builder::new()
        .name("llamada-secreta".into())
        .spawn(move || {
            let pedida = std::time::Instant::now();
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let r = Recursos::nuevos()
                .and_then(|r| sonar(&r, &llamada, &rotulos, hwnd_app, pedida, contestada));
            if let Err(e) = r {
                tracing::warn!(?e, "no se pudo abrir la llamada secreta");
            }
        });
    if let Err(e) = hecho {
        tracing::warn!(?e, "no se pudo lanzar el hilo de la llamada");
    }
}

/// El tono de llamada de Windows que haya en este equipo.
pub fn tono() -> Option<PathBuf> {
    let windir = std::env::var_os("WINDIR").map(PathBuf::from)?;
    TONOS
        .iter()
        .map(|t| windir.join("Media").join(t))
        .find(|p| p.is_file())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Accion {
    Contestar,
    Colgar,
    Altavoz,
    /// «Volver a llamar en» tantos minutos.
    VolverEn(u32),
    /// El microfono, cerrado o abierto (la IA no oye).
    Silenciar,
    /// Ensenar u ocultar lo hablado.
    Hablado,
    /// Ensenar u ocultar la fila de «Volver a llamar en».
    MasTarde,
}

/// En que punto esta la llamada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fase {
    Sonando,
    Contestada,
}

/// Que hacer con el tiempo que pasa (pura, para probarla): colgar sola si
/// suena demasiado o si la nota ya acabo hace un rato.
pub fn toca_colgar(fase: Fase, desde_ms: u64, ahora_ms: u64, acabo_en: Option<u64>) -> bool {
    match fase {
        Fase::Sonando => ahora_ms.saturating_sub(desde_ms) >= SEGUNDOS_SONANDO * 1000,
        Fase::Contestada => acabo_en.is_some_and(|t| ahora_ms.saturating_sub(t) >= COLGAR_TRAS_MS),
    }
}

/// **Las pastillas de «Volver a llamar en»**, con el fondo de abajo en
/// `abajo`: cada una su texto (`anchos`) mas 10 de relleno a cada lado y 9
/// arriba y abajo, repartidas a lo ancho con el mismo hueco entre ellas y
/// en los bordes (`Arrangement.SpaceEvenly`). Si no caben, se encogen los
/// rellenos y nunca se salen de la ventana.
pub fn fila_de_volver(ancho: f32, abajo: f32, anchos: &[f32], escala: f32) -> Vec<RectF> {
    let alto = 13.0 * escala * 1.33 + 18.0 * escala;
    let n = anchos.len() as f32;
    let mut relleno = 10.0 * escala;
    let suma = |r: f32| anchos.iter().map(|a| a + 2.0 * r).sum::<f32>();
    if suma(relleno) > ancho {
        relleno = ((ancho - anchos.iter().sum::<f32>()) / (2.0 * n)).max(0.0);
    }
    let hueco = ((ancho - suma(relleno)) / (n + 1.0)).max(0.0);
    let mut x = hueco;
    anchos
        .iter()
        .map(|a| {
            let caja = RectF {
                x,
                y: abajo - alto,
                ancho: a + 2.0 * relleno,
                alto,
            };
            x += caja.ancho + hueco;
            caja
        })
        .collect()
}

/// **El tamano logico** de la ventanita: la tarjeta baja de la entrante
/// (con su fila de «Volver a llamar en» si va) o la barra de la llamada en
/// curso con lo que tenga abierto debajo.
fn tamano(fase: Fase, con_volver: bool, hablado: bool, mas_tarde: bool) -> (u32, u32) {
    use pindesk_ui::voz_de_escritorio as v;
    match fase {
        Fase::Sonando if con_volver => v::ENTRANTE_CON_MAS_TARDE,
        Fase::Sonando => v::ENTRANTE,
        Fase::Contestada => v::tamano_de_la_barra(hablado, mas_tarde && con_volver),
    }
}

/// La ventanita: abajo a la derecha del monitor del raton (junto a la
/// bandeja), encima de todo. La de una clase, en el centro (`centrada`):
/// tiene que verse si o si. `antes`: donde estaba, si ya se veia (cambia de
/// tamano sin saltar de sitio).
fn marco_de_la_llamada(
    area: Rect,
    escala_por_cien: u32,
    centrada: bool,
    logico: (u32, u32),
    antes: Option<Rect>,
) -> Rect {
    use pindesk_ui::voz_de_escritorio as v;
    if centrada {
        v::en_el_centro(area, escala_por_cien, logico, antes)
    } else {
        v::en_la_esquina(area, escala_por_cien, logico, antes)
    }
}

/// Lo que tardo la ultima tarjeta desde que se pidio hasta su primer
/// fotograma en pantalla, en ms (para el registro y las pruebas).
static ULTIMA_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Lo que tardo en salir la ultima tarjeta, en ms (0 si aun no salio ninguna).
#[allow(dead_code)] // para mirarlo desde un depurador o una prueba
pub fn ultima_tardanza_ms() -> u64 {
    ULTIMA_MS.load(std::sync::atomic::Ordering::Relaxed)
}

/// **Lo que tarda la tarjeta en tener su primer fotograma**, sin
/// ensenarla: los mismos pasos que [`sonar`] (recursos de la GPU, ventana,
/// superficie, pintar y presentar) con la ventana oculta. Para la prueba de
/// la latencia; devuelve los ms.
#[cfg(test)]
fn medir_primer_fotograma(llamada: &Llamada, rotulos: &Rotulos) -> Result<u64> {
    let pedida = std::time::Instant::now();
    let recursos = Recursos::nuevos()?;
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let monitor = monitores.principal().context("sin monitor")?.to_owned();
    let escala = monitor.escala_por_cien as f32 / 100.0;
    let marco = marco_de_la_llamada(
        monitor.area_trabajo,
        monitor.escala_por_cien,
        true,
        tamano(Fase::Sonando, true, false, false),
        None,
    );
    let ventana = VentanaOverlay::nueva(marco).context("sin ventana")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(
        &motor,
        &recursos.d3d(),
        ventana.handle(),
        marco.ancho,
        marco.alto,
    )
    .map_err(|e| anyhow::anyhow!("sin superficie: {e:?}"))?;
    let mut botones: Botones<Accion> = Botones::default();
    let d = superficie
        .empezar(&motor)
        .map_err(|e| anyhow::anyhow!("sin fotograma: {e:?}"))?;
    let c = paleta();
    let _ = motor.dibujar(&d, |p: &Pintor| {
        pintar(
            p,
            marco,
            escala,
            rotulos,
            &Vista::entrante(&llamada.nombre, &llamada.detalle, true),
            &c,
            &mut botones,
        )
    });
    let _ = superficie.presentar();
    let ms = pedida.elapsed().as_millis() as u64;
    ventana.ocultar();
    Ok(ms)
}

/// La voz de la app leyendo `texto` (SAPI, la de Windows: ya esta en el
/// equipo y no hace falta red). `None` si no hay nada que leer o no hay voz.
fn leer_en_voz(texto: Option<&str>) -> Option<pindesk_voz::sapi::Lector> {
    let t = texto.map(str::trim).filter(|t| !t.is_empty())?;
    let l = pindesk_voz::sapi::Lector::nuevo("es")?;
    l.leer(t);
    Some(l)
}

fn sonar(
    recursos: &Recursos,
    llamada: &Llamada,
    rotulos: &Rotulos,
    hwnd_app: isize,
    pedida: std::time::Instant,
    contestada: bool,
) -> Result<()> {
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let monitor = monitores
        .monitor_en(pindesk_shell::posicion_del_cursor())
        .or_else(|| monitores.principal())
        .context("sin monitor")?
        .to_owned();
    let escala = monitor.escala_por_cien as f32 / 100.0;
    let centrada = llamada.es_de_horario();
    let con_volver = !llamada.mensaje.is_empty();
    // Lo abierto debajo de la barra: lo hablado y la fila de «Más tarde».
    let mut panel_hablado = false;
    let mut panel_mas_tarde = false;
    let mut logico = tamano(Fase::Sonando, con_volver, false, false);
    let mut marco = marco_de_la_llamada(
        monitor.area_trabajo,
        monitor.escala_por_cien,
        centrada,
        logico,
        None,
    );
    let mut ventana = VentanaOverlay::nueva(marco).context("no se pudo abrir la llamada")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(
        &motor,
        &recursos.d3d(),
        ventana.handle(),
        marco.ancho,
        marco.alto,
    )
    .context("sin superficie para la llamada")?;
    ventana.mostrar();
    ventana.traer_encima();
    // Pedida a mano («Llamar a la IA…»): el foco, para que valgan sus
    // teclas en seguida. Una que suena no lo quita: se estaria escribiendo.
    if contestada {
        ventana.enfocar();
    }
    let colores = paleta();

    // El tono, por la salida normal y en bucle: una llamada se oye en el
    // cuarto; lo secreto es lo que se dice despues.
    // Pedida a mano, ya contestada: sin tono.
    let mut timbre = tono()
        .filter(|_| !contestada && !llamada.sin_tono)
        .and_then(|t| Salida::abrir_por(&t, Rol::Normal, true).ok());
    let mut contestar_ya = contestada;
    if let Some(t) = &timbre {
        let _ = t.tocar(1.0);
    }
    let nombre = if llamada.nombre.trim().is_empty() {
        rotulos.llamada.clone()
    } else {
        llamada.nombre.clone()
    };
    let mut fase = Fase::Sonando;
    let mut desde = pindesk_shell::entorno::ahora_utc_ms() as u64;
    let mut voz: Option<Salida> = None;
    // La voz de la app, si la clase tiene algo apuntado y no nota de voz (o
    // tras ella).
    let mut lector: Option<pindesk_voz::sapi::Lector> = None;
    let mut por_leer = false;
    let mut en_altavoz = false;
    let mut acabo_en: Option<u64> = None;
    // Al pasar al altavoz: por donde seguir en cuanto la otra salida cargue.
    let mut salto: Option<i64> = None;
    let mut botones: Botones<Accion> = Botones::default();
    let mut primera = true;
    let mut vivo = true;
    // **La llamada con IA** (Android v0.206.0): al contestar se prepara y,
    // al acabar el recado, habla. Sin IA, cuelga sola como siempre.
    let mut conv: Option<crate::llamada_con_ia::Conversacion> = None;
    let mut recado_terminado = false;
    while vivo {
        pindesk_shell::overlay::bombear_pendientes();
        // Donde esta la ventana AHORA: si otro la movio (AltSnap, Win+flecha),
        // los clics se reparten desde ahi y no desde donde se abrio
        // (docs/ventanas.md).
        ventana.seguir_sitio(&mut marco);
        let ahora = pindesk_shell::entorno::ahora_utc_ms() as u64;
        let mut pulsado = std::mem::take(&mut contestar_ya).then_some(Accion::Contestar);
        for (hwnd, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if hwnd != ventana.handle() {
                continue;
            }
            match ev {
                EventoOverlay::Cerrar => vivo = false,
                EventoOverlay::RatonMovido(p) => {
                    botones.raton = ((p.x - marco.x) as f32, (p.y - marco.y) as f32);
                }
                EventoOverlay::BotonPulsado(p) => {
                    botones.raton = ((p.x - marco.x) as f32, (p.y - marco.y) as f32);
                    pulsado = botones.bajo_el_raton();
                }
                EventoOverlay::Tecla { vk, .. } => {
                    use pindesk_ui::voz_de_escritorio::{TeclaDeLlamada as T, tecla_de_llamada};
                    pulsado = match tecla_de_llamada(vk, fase == Fase::Sonando) {
                        Some(T::Contestar) => Some(Accion::Contestar),
                        Some(T::Colgar) => Some(Accion::Colgar),
                        Some(T::Silenciar) => Some(Accion::Silenciar),
                        Some(T::Altavoz) => Some(Accion::Altavoz),
                        Some(T::Hablado) => Some(Accion::Hablado),
                        None => pulsado,
                    };
                }
                _ => {}
            }
        }
        match pulsado {
            Some(Accion::Colgar) => vivo = false,
            // Sonando o ya contestada: la misma alarma mas tarde, y cuelga.
            Some(Accion::VolverEn(minutos)) => {
                pedir_volver(llamada, minutos, ahora as i64, hwnd_app);
                vivo = false;
            }
            Some(Accion::Contestar) if fase == Fase::Sonando => {
                timbre = None;
                fase = Fase::Contestada;
                desde = ahora;
                conv = crate::llamada_con_ia::Conversacion::empezar(
                    &nombre,
                    llamada.texto.as_deref(),
                    contestada,
                    rotulos.ia.clone(),
                );
                if let Some(audio) = &llamada.audio {
                    match Salida::abrir_por(audio, Rol::Comunicaciones, false) {
                        Ok(s) => {
                            let _ = s.tocar(1.0);
                            voz = Some(s);
                        }
                        Err(e) => tracing::warn!(?e, "la llamada no pudo abrir su nota"),
                    }
                }
                if voz.is_some() {
                    por_leer = true;
                } else {
                    lector = leer_en_voz(llamada.texto.as_deref());
                }
                if voz.is_none() && lector.is_none() {
                    // Nada que decir: cuelga en seguida (o habla la IA).
                    recado_terminado = true;
                    acabo_el_recado(conv.as_mut(), &mut acabo_en, ahora);
                }
            }
            Some(Accion::Silenciar) => {
                if let Some(c) = conv.as_mut().filter(|c| !c.sin_ia()) {
                    let si = !c.silenciado();
                    c.silenciar(si);
                }
            }
            Some(Accion::Hablado) if conv.as_ref().is_some_and(|c| !c.sin_ia()) => {
                panel_hablado = !panel_hablado;
            }
            Some(Accion::MasTarde) => panel_mas_tarde = !panel_mas_tarde,
            Some(Accion::Altavoz) if fase == Fase::Contestada => {
                // La voz de la IA, por el altavoz desde la siguiente frase.
                if let Some(c) = conv.as_mut() {
                    c.poner_altavoz(!en_altavoz);
                    if voz.is_none() {
                        en_altavoz = !en_altavoz;
                    }
                }
                // Otra salida es otro motor: se abre en la otra y se sigue
                // por donde iba.
                if let Some(audio) = &llamada.audio
                    && voz.is_some()
                {
                    let por = voz.as_ref().map(|v| v.posicion_ms()).unwrap_or(0);
                    en_altavoz = !en_altavoz;
                    let rol = if en_altavoz {
                        Rol::Normal
                    } else {
                        Rol::Comunicaciones
                    };
                    voz = None;
                    if let Ok(s) = Salida::abrir_por(audio, rol, false) {
                        // El salto espera a que Media Foundation sepa cuanto
                        // dura (ver abajo): esperarlo aqui pararia la ventana.
                        salto = Some(por);
                        voz = Some(s);
                    }
                }
            }
            _ => {}
        }
        if let Some(ms) = salto
            && let Some(v) = &voz
            && (v.lista() || v.fallo())
        {
            v.ir_a_ms(ms);
            let _ = v.tocar(1.0);
            salto = None;
        }
        if voz.as_ref().is_some_and(|v| v.termino() || v.fallo()) {
            voz = None;
            if std::mem::take(&mut por_leer) {
                lector = leer_en_voz(llamada.texto.as_deref());
            }
            if lector.is_none() && acabo_en.is_none() && !recado_terminado {
                recado_terminado = true;
                acabo_el_recado(conv.as_mut(), &mut acabo_en, ahora);
            }
        }
        if lector.as_ref().is_some_and(|l| l.acabado()) {
            lector = None;
            if acabo_en.is_none() && !recado_terminado {
                recado_terminado = true;
                acabo_el_recado(conv.as_mut(), &mut acabo_en, ahora);
            }
        }
        // La IA: lo que llego, lo que suena y si ya cuelga. Si no hubo IA
        // (sin clave, sin reconocedor), cuelga como siempre tras el recado.
        if let Some(c) = conv.as_mut() {
            c.vuelta(ahora);
            if c.toca_colgar() {
                vivo = false;
            }
            if c.sin_ia() && recado_terminado && acabo_en.is_none() {
                acabo_en = Some(ahora);
            }
        }
        if toca_colgar(fase, desde, ahora, acabo_en) {
            if fase == Fase::Sonando {
                perdida(&nombre, rotulos, hwnd_app);
            }
            vivo = false;
        }
        if !vivo {
            break;
        }
        // Cada estado tiene su tamano: si cambio, la ventana tambien, sin
        // saltar de donde la dejo el usuario.
        let con_ia = conv.as_ref().is_some_and(|c| !c.sin_ia());
        let quiere = tamano(fase, con_volver, panel_hablado && con_ia, panel_mas_tarde);
        if quiere != logico {
            logico = quiere;
            marco = marco_de_la_llamada(
                monitor.area_trabajo,
                monitor.escala_por_cien,
                centrada,
                logico,
                Some(marco),
            );
            ventana.mover(marco);
            if let Err(e) = superficie.redimensionar(marco.ancho, marco.alto) {
                tracing::warn!(?e, "no se pudo redimensionar la llamada");
            }
        }
        if let Ok(d) = superficie.empezar(&motor) {
            let ia = conv.as_ref().and_then(|c| c.que_hace());
            let subtitulos = conv.as_ref().and_then(|c| c.subtitulos());
            let hablado = if panel_hablado && con_ia {
                conv.as_ref().map(|c| c.hablado()).unwrap_or_default()
            } else {
                Vec::new()
            };
            let vista = Vista {
                nombre: &nombre,
                detalle: &llamada.detalle,
                fase,
                llevado_ms: ahora.saturating_sub(desde),
                en_altavoz,
                silenciado: conv.as_ref().is_some_and(|c| c.silenciado()),
                ia,
                subtitulos: subtitulos.as_ref(),
                hablado: &hablado,
                con_volver,
                con_ia,
                panel_hablado: panel_hablado && con_ia,
                panel_mas_tarde,
            };
            let _ = motor.dibujar(&d, |p: &Pintor| {
                pintar(p, marco, escala, rotulos, &vista, &colores, &mut botones)
            });
            let _ = superficie.presentar();
            // Se arrastra por todo lo que no es un boton: la tarjeta entera
            // sonando, la barra de arriba en curso.
            let alto_arrastre = match fase {
                Fase::Sonando => marco.alto as f32,
                Fase::Contestada => pindesk_ui::voz_de_escritorio::BARRA.1 as f32 * escala,
            };
            crate::ventanita::arrastre_por_arriba(&ventana, marco.ancho, alto_arrastre, &botones);
            if std::mem::take(&mut primera) {
                let ms = pedida.elapsed().as_millis() as u64;
                ULTIMA_MS.store(ms, std::sync::atomic::Ordering::Relaxed);
                tracing::info!(ms, nombre = %nombre, "la tarjeta de la llamada ya esta en pantalla");
            }
        }
        let rapido = salto.is_some() || lector.is_some() || conv.is_some();
        pindesk_shell::overlay::esperar_eventos(Some(if rapido { 20 } else { 250 }));
    }
    // Al colgar (a mano, sola o «volver a llamar»), lo hablado con la IA va
    // al chat «Asistente».
    if let Some(mut c) = conv {
        c.colgar(pindesk_shell::entorno::ahora_utc_ms() as u64);
    }
    drop(timbre);
    drop(voz);
    if let Some(l) = lector {
        l.callar();
    }
    ventana.ocultar();
    Ok(())
}

/// **Acabo el recado**: si hay IA, le toca hablar; si no, se cuelga en un
/// momento como siempre.
fn acabo_el_recado(
    conv: Option<&mut crate::llamada_con_ia::Conversacion>,
    acabo_en: &mut Option<u64>,
    ahora: u64,
) {
    match conv {
        Some(c) if !c.sin_ia() => c.recado_acabado(ahora),
        _ => {
            if acabo_en.is_none() {
                *acabo_en = Some(ahora);
            }
        }
    }
}

/// Nadie contesto: el globo ahora y el pin cuando lo saque el bucle
/// principal (`pinTexto("Llamada perdida · $nombre")`).
fn perdida(nombre: &str, rotulos: &Rotulos, hwnd_app: isize) {
    let texto = format!("{} · {nombre}", rotulos.perdida);
    tracing::info!(%nombre, "llamada secreta perdida");
    let hwnd = windows::Win32::Foundation::HWND(hwnd_app as *mut _);
    let mut aviso = pindesk_shell::aviso::Aviso::sobre_la_bandeja(hwnd);
    if let Err(e) = aviso.mostrar(&rotulos.perdida, &texto) {
        tracing::warn!(?e, "no se pudo avisar de la llamada perdida");
    }
    if let Ok(mut v) = PERDIDAS.lock() {
        v.push(texto);
    }
    pindesk_shell::despertar(hwnd);
}

/// **Los colores de la llamada**: los de las barras de Aurora (papel, filete,
/// tinta, tenue, velo y acento), de dia o de noche como Windows; colgar y
/// contestar van con el rojo y el verde de siempre.
struct Paleta {
    fondo: Color,
    borde: Color,
    tinta: Color,
    tenue: Color,
    velo: Color,
    acento: Color,
}

fn paleta() -> Paleta {
    let noche = !pindesk_shell::entorno::tema_claro();
    let b = pindesk_ui::aurora::barra(pindesk_ui::aurora::juego(noche));
    let mut velo = hex(b.velo);
    velo.a = if noche { 0.14 } else { 0.08 };
    Paleta {
        fondo: hex(b.fondo),
        borde: hex(b.borde),
        tinta: hex(b.tinta),
        tenue: hex(b.tenue),
        velo,
        acento: hex(b.acento),
    }
}

fn con_alfa(mut c: Color, a: f32) -> Color {
    c.a = a;
    c
}

fn aclarar(c: Color) -> Color {
    Color {
        r: (c.r + 0.08).min(1.0),
        g: (c.g + 0.08).min(1.0),
        b: (c.b + 0.08).min(1.0),
        a: c.a,
    }
}

/// **Lo que ensena la ventanita** en este fotograma.
struct Vista<'a> {
    nombre: &'a str,
    detalle: &'a str,
    fase: Fase,
    llevado_ms: u64,
    en_altavoz: bool,
    silenciado: bool,
    /// La llamada con IA: que hace y lo ultimo que dijo.
    ia: Option<(&'a str, &'a str)>,
    /// Los subtitulos del usuario mientras le escucha (Android `d13bb292`):
    /// las lineas (si son definitivas) y la ficha del idioma.
    subtitulos: Option<&'a (Vec<(String, bool)>, Option<String>)>,
    /// Lo hablado, turno a turno (`true`, del usuario), si se ensena.
    hablado: &'a [(bool, String)],
    /// Si va «Volver a llamar en» (no en una pedida a mano).
    con_volver: bool,
    /// Si habla la IA (y entonces hay silenciar y lo hablado).
    con_ia: bool,
    panel_hablado: bool,
    panel_mas_tarde: bool,
}

impl<'a> Vista<'a> {
    /// La de una llamada que suena.
    #[cfg(test)]
    fn entrante(nombre: &'a str, detalle: &'a str, con_volver: bool) -> Vista<'a> {
        Vista {
            nombre,
            detalle,
            fase: Fase::Sonando,
            llevado_ms: 0,
            en_altavoz: false,
            silenciado: false,
            ia: None,
            subtitulos: None,
            hablado: &[],
            con_volver,
            con_ia: false,
            panel_hablado: false,
            panel_mas_tarde: false,
        }
    }
}

fn pintar(
    p: &Pintor,
    marco: Rect,
    s: f32,
    r: &Rotulos,
    v: &Vista,
    c: &Paleta,
    botones: &mut Botones<Accion>,
) {
    let (w, h) = (marco.ancho as f32, marco.alto as f32);
    p.limpiar_transparente();
    p.rellenar_redondeado(
        RectF {
            x: 0.0,
            y: 0.0,
            ancho: w,
            alto: h,
        },
        12.0 * s,
        c.borde,
    );
    p.rellenar_redondeado(
        RectF {
            x: 1.0,
            y: 1.0,
            ancho: w - 2.0,
            alto: h - 2.0,
        },
        11.0 * s,
        c.fondo,
    );
    botones.vaciar();
    match v.fase {
        Fase::Sonando => pintar_entrante(p, w, h, s, r, v, c, botones),
        Fase::Contestada => pintar_en_curso(p, w, h, s, r, v, c, botones),
    }
}

/// El ancho de una pastilla con su texto (y su icono, si lleva).
fn ancho_de_pastilla(p: &Pintor, texto: &str, con_icono: bool, s: f32) -> f32 {
    let icono = if con_icono { 22.0 * s } else { 0.0 };
    p.medir_texto(texto, 13.0 * s).0 + icono + 28.0 * s
}

/// **Una pastilla con texto** (y su icono): el boton de la barra.
#[allow(clippy::too_many_arguments)]
fn pastilla(
    p: &Pintor,
    botones: &mut Botones<Accion>,
    caja: RectF,
    icono: Option<&pindesk_render::icono::Icono>,
    texto: &str,
    fondo: Color,
    tinta: Color,
    que: Accion,
    s: f32,
) {
    let fondo = if botones.encima(caja) {
        aclarar(fondo)
    } else {
        fondo
    };
    p.rellenar_redondeado(caja, caja.alto / 2.0, fondo);
    let tam = 13.0 * s;
    let (tw, th) = p.medir_texto(texto, tam);
    let lado = 16.0 * s;
    let con = if icono.is_some() { lado + 6.0 * s } else { 0.0 };
    let x = caja.x + (caja.ancho - tw - con) / 2.0;
    if let Some(i) = icono {
        p.icono(
            i,
            RectF {
                x,
                y: caja.y + (caja.alto - lado) / 2.0,
                ancho: lado,
                alto: lado,
            },
            tinta,
        );
    }
    p.texto(texto, x + con, caja.y + (caja.alto - th) / 2.0, tam, tinta);
    botones.zona(caja, que);
}

/// **«Volver a llamar en»** con sus minutos, en una fila de `alto` desde
/// `y`: el rotulo a la izquierda y las pastillas repartidas a su derecha.
#[allow(clippy::too_many_arguments)]
fn fila_mas_tarde(
    p: &Pintor,
    w: f32,
    y: f32,
    alto: f32,
    s: f32,
    r: &Rotulos,
    c: &Paleta,
    botones: &mut Botones<Accion>,
) {
    let m = 16.0 * s;
    let tam = 12.5 * s;
    let (rw, rh) = p.medir_texto(&r.volver_en, tam);
    let rw = rw.min(w * 0.4);
    p.texto_linea(&r.volver_en, m, y + (alto - rh) / 2.0, tam, rw, c.tenue);
    let x0 = m + rw + 6.0 * s;
    let rotulos_min: Vec<String> = VOLVER_EN.iter().map(|&m| rotulo_de_volver(m)).collect();
    let tam_p = 13.0 * s;
    let anchos: Vec<f32> = rotulos_min
        .iter()
        .map(|t| p.medir_texto(t, tam_p).0)
        .collect();
    let alto_p = 13.0 * s * 1.33 + 18.0 * s;
    let abajo = y + (alto + alto_p) / 2.0;
    let pastillas = fila_de_volver(w - x0 - m + 6.0 * s, abajo, &anchos, s);
    for ((caja, texto), &minutos) in pastillas.iter().zip(&rotulos_min).zip(&VOLVER_EN) {
        let caja = RectF {
            x: caja.x + x0 - 6.0 * s,
            ..*caja
        };
        let fondo = if botones.encima(caja) {
            con_alfa(c.velo, c.velo.a * 2.0)
        } else {
            c.velo
        };
        p.rellenar_redondeado(caja, caja.alto / 2.0, fondo);
        let (tw, th) = p.medir_texto(texto, tam_p);
        p.texto(
            texto,
            caja.x + (caja.ancho - tw) / 2.0,
            caja.y + (caja.alto - th) / 2.0,
            tam_p,
            c.tinta,
        );
        botones.zona(caja, Accion::VolverEn(minutos));
    }
}

/// **Sonando**: una tarjeta baja. Quien llama y lo que dice; abajo, la pista
/// de las teclas y Colgar / Contestar; y debajo, «Volver a llamar en».
#[allow(clippy::too_many_arguments)]
fn pintar_entrante(
    p: &Pintor,
    w: f32,
    _h: f32,
    s: f32,
    r: &Rotulos,
    v: &Vista,
    c: &Paleta,
    botones: &mut Botones<Accion>,
) {
    use pindesk_render::icono::material as mi;
    let m = 16.0 * s;
    // El aviso: el telefono en el acento, en su circulo.
    let centro = (m + 20.0 * s, m + 20.0 * s);
    p.circulo(centro, 20.0 * s, con_alfa(c.acento, 0.16));
    let l = 22.0 * s;
    p.icono(
        &mi::CALL,
        RectF {
            x: centro.0 - l / 2.0,
            y: centro.1 - l / 2.0,
            ancho: l,
            alto: l,
        },
        c.acento,
    );
    let x = m + 52.0 * s;
    let ancho = w - x - m;
    p.texto_linea(&r.entrante, x, m - 4.0 * s, 12.0 * s, ancho, c.tenue);
    p.texto_linea(v.nombre, x, m + 12.0 * s, 16.0 * s, ancho, c.tinta);
    // La hora y el aula de una clase (o lo que diga), en dos renglones.
    for (k, renglon) in v.detalle.lines().take(2).enumerate() {
        p.texto_linea(
            renglon,
            x,
            m + (36.0 + 16.0 * k as f32) * s,
            12.5 * s,
            ancho,
            c.tenue,
        );
    }
    // Colgar y Contestar, a la derecha; la pista de las teclas, a la izquierda.
    let alto_b = 32.0 * s;
    let y_b = pindesk_ui::voz_de_escritorio::ENTRANTE.1 as f32 * s - 14.0 * s - alto_b;
    let a_contestar = ancho_de_pastilla(p, &r.contestar, true, s);
    let a_colgar = ancho_de_pastilla(p, &r.colgar, true, s);
    let x_contestar = w - m - a_contestar;
    let x_colgar = x_contestar - 8.0 * s - a_colgar;
    pastilla(
        p,
        botones,
        RectF {
            x: x_colgar,
            y: y_b,
            ancho: a_colgar,
            alto: alto_b,
        },
        Some(&mi::CALL_END),
        &r.colgar,
        pal().rojo,
        Color::BLANCO,
        Accion::Colgar,
        s,
    );
    pastilla(
        p,
        botones,
        RectF {
            x: x_contestar,
            y: y_b,
            ancho: a_contestar,
            alto: alto_b,
        },
        Some(&mi::CALL),
        &r.contestar,
        pal().verde,
        Color::BLANCO,
        Accion::Contestar,
        s,
    );
    let tam = 11.5 * s;
    let th = p.medir_texto(&r.barra.teclas, tam).1;
    p.texto_linea(
        &r.barra.teclas,
        m,
        y_b + (alto_b - th) / 2.0,
        tam,
        (x_colgar - m - 8.0 * s).max(0.0),
        c.tenue,
    );
    if v.con_volver {
        let y = pindesk_ui::voz_de_escritorio::ENTRANTE.1 as f32 * s;
        p.rellenar_redondeado(
            RectF {
                x: m,
                y: y - 1.0 * s,
                ancho: w - 2.0 * m,
                alto: 1.0 * s,
            },
            0.0,
            c.velo,
        );
        fila_mas_tarde(
            p,
            w,
            y,
            (pindesk_ui::voz_de_escritorio::ENTRANTE_CON_MAS_TARDE.1
                - pindesk_ui::voz_de_escritorio::ENTRANTE.1) as f32
                * s
                - 6.0 * s,
            s,
            r,
            c,
            botones,
        );
    }
}

/// **Contestada: la barra de la llamada.** A la izquierda, el punto del
/// estado, quien y el reloj, y lo que pasa («Te escucho…», «Micrófono
/// silenciado» o la pista del boton bajo el raton); a la derecha, los
/// botones. Debajo, si se abren, «Volver a llamar en» y lo hablado.
#[allow(clippy::too_many_arguments)]
fn pintar_en_curso(
    p: &Pintor,
    w: f32,
    h: f32,
    s: f32,
    r: &Rotulos,
    v: &Vista,
    c: &Paleta,
    botones: &mut Botones<Accion>,
) {
    use pindesk_render::icono::material as mi;
    use pindesk_ui::voz_de_escritorio as vz;
    let alto_barra = vz::BARRA.1 as f32 * s;
    let m = 16.0 * s;
    // Los botones: (que, icono, lleno, puesto, pista).
    let mut acciones: Vec<(
        Accion,
        &pindesk_render::icono::Icono,
        Option<Color>,
        bool,
        &str,
    )> = Vec::new();
    if v.con_volver {
        acciones.push((
            Accion::MasTarde,
            &mi::ALARM,
            None,
            v.panel_mas_tarde,
            &r.barra.mas_tarde,
        ));
    }
    if v.con_ia {
        acciones.push((
            Accion::Hablado,
            &mi::SUBTITLES,
            None,
            v.panel_hablado,
            &r.barra.hablado,
        ));
        if v.silenciado {
            acciones.push((
                Accion::Silenciar,
                &mi::MIC_OFF,
                Some(pal().rojo),
                true,
                &r.barra.activar,
            ));
        } else {
            acciones.push((Accion::Silenciar, &mi::MIC, None, false, &r.barra.silenciar));
        }
    }
    acciones.push((
        Accion::Altavoz,
        &mi::VOLUME_UP,
        None,
        v.en_altavoz,
        &r.barra.altavoz,
    ));
    acciones.push((
        Accion::Colgar,
        &mi::CALL_END,
        Some(pal().rojo),
        false,
        &r.barra.colgar,
    ));
    let lado = 36.0 * s;
    let xs = vz::a_la_derecha(w, lado, 6.0 * s, 14.0 * s, acciones.len());
    let mut pista: Option<&str> = None;
    for (&x, &(que, icono, lleno, puesto, texto)) in xs.iter().zip(&acciones) {
        let caja = RectF {
            x,
            y: (alto_barra - lado) / 2.0,
            ancho: lado,
            alto: lado,
        };
        let encima = botones.encima(caja);
        if encima {
            pista = Some(texto);
        }
        let centro = (x + lado / 2.0, caja.y + lado / 2.0);
        let tinta = match (lleno, puesto) {
            (Some(f), _) => {
                p.circulo(centro, lado / 2.0, if encima { aclarar(f) } else { f });
                Color::BLANCO
            }
            (None, true) => {
                p.circulo(centro, lado / 2.0, con_alfa(c.acento, 0.2));
                c.acento
            }
            (None, false) => {
                if encima {
                    p.circulo(centro, lado / 2.0, c.velo);
                }
                c.tinta
            }
        };
        let l = 20.0 * s;
        p.icono(
            icono,
            RectF {
                x: centro.0 - l / 2.0,
                y: centro.1 - l / 2.0,
                ancho: l,
                alto: l,
            },
            tinta,
        );
        botones.zona(caja, que);
    }
    // El punto del estado: rojo silenciado, verde escuchando, acento si
    // habla o piensa; sin IA, el verde de una llamada.
    let escuchando = v.ia.is_some_and(|(e, _)| e == r.ia.escucho);
    let punto = if v.silenciado {
        pal().rojo
    } else if v.ia.is_none() || escuchando {
        pal().verde
    } else {
        c.acento
    };
    p.circulo((m + 5.0 * s, alto_barra / 2.0), 5.0 * s, punto);
    let x = m + 18.0 * s;
    let ancho = (xs.first().copied().unwrap_or(w - m) - x - 10.0 * s).max(0.0);
    let arriba = format!(
        "{} · {}",
        v.nombre,
        pindesk_ui::voz_de_escritorio::reloj(v.llevado_ms)
    );
    p.texto_linea(&arriba, x, 13.0 * s, 14.0 * s, ancho, c.tinta);
    let (linea, color) = if let Some(t) = pista {
        (t.to_string(), c.tenue)
    } else if v.silenciado {
        (r.barra.silenciado.clone(), pal().rojo)
    } else if let Some((estado, dicho)) = v.ia {
        let dicho = dicho.trim();
        if dicho.is_empty() {
            (estado.to_string(), c.tenue)
        } else {
            (format!("{estado} {dicho}"), c.tenue)
        }
    } else {
        (
            v.detalle
                .lines()
                .next()
                .filter(|l| !l.trim().is_empty())
                .unwrap_or(&r.barra.en_llamada)
                .to_string(),
            c.tenue,
        )
    };
    p.texto_linea(&linea, x, 34.0 * s, 12.5 * s, ancho, color);

    let mut y = alto_barra;
    if v.panel_mas_tarde && v.con_volver {
        p.rellenar_redondeado(
            RectF {
                x: m,
                y,
                ancho: w - 2.0 * m,
                alto: 1.0 * s,
            },
            0.0,
            c.velo,
        );
        let alto = vz::PANEL_MAS_TARDE as f32 * s;
        fila_mas_tarde(p, w, y, alto, s, r, c, botones);
        y += alto;
    }
    if v.panel_hablado {
        p.rellenar_redondeado(
            RectF {
                x: m,
                y,
                ancho: w - 2.0 * m,
                alto: 1.0 * s,
            },
            0.0,
            c.velo,
        );
        let zona = RectF {
            x: m,
            y: y + 8.0 * s,
            ancho: w - 2.0 * m,
            alto: (h - y - 16.0 * s).max(0.0),
        };
        pintar_hablado(p, zona, s, r, v, c);
    }
}

/// **Lo hablado**: turno a turno, lo ultimo abajo (lo que no cabe se va por
/// arriba). Lo que aun se esta diciendo, en tenue.
fn pintar_hablado(p: &Pintor, zona: RectF, s: f32, r: &Rotulos, v: &Vista, c: &Paleta) {
    let mut lineas: Vec<(String, Color)> = v
        .hablado
        .iter()
        .map(|(del_usuario, t)| {
            let quien = if *del_usuario {
                &r.barra.tu
            } else {
                &r.barra.ia_nombre
            };
            (format!("{quien}: {}", t.trim()), c.tinta)
        })
        .collect();
    // Lo que dice la IA en este turno, si aun no esta entre lo hablado.
    if let Some((_, dicho)) = v.ia {
        let dicho = dicho.trim();
        let ya = v
            .hablado
            .iter()
            .rev()
            .find(|(u, _)| !u)
            .is_some_and(|(_, t)| t.trim() == dicho);
        if !dicho.is_empty() && !ya {
            lineas.push((format!("{}: {dicho}", r.barra.ia_nombre), c.tenue));
        }
    }
    // Lo que va diciendo el usuario y aun no es definitivo.
    if let Some((subs, _)) = v.subtitulos {
        for (t, definitiva) in subs {
            if !definitiva && !t.trim().is_empty() {
                lineas.push((format!("{}: {}", r.barra.tu, t.trim()), c.tenue));
            }
        }
    }
    let tam = 13.0 * s;
    if lineas.is_empty() {
        centrado_en(
            p,
            &r.barra.sin_hablado,
            zona,
            zona.y + 8.0 * s,
            tam,
            c.tenue,
        );
        return;
    }
    p.con_recorte(zona, |p| {
        let mut abajo = zona.y + zona.alto;
        for (t, color) in lineas.iter().rev() {
            let (_, th) = p.medir_texto_ajustado(t, tam, zona.ancho);
            let y = abajo - th;
            p.texto_ajustado(t, zona.x, y, tam, zona.ancho, *color);
            abajo = y - 6.0 * s;
            if abajo < zona.y {
                break;
            }
        }
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_proyecto::cuaderno::Mensaje;

    fn carpeta() -> PathBuf {
        let raiz = std::env::temp_dir().join(format!("pixpin-llamada-{}", std::process::id()));
        let c = raiz.join("proyectos").join("p1");
        std::fs::create_dir_all(c.join("archivos")).unwrap();
        c
    }

    #[test]
    fn una_nota_de_voz_con_su_audio_es_una_llamada_con_el_nombre_sin_extension() {
        let c = carpeta();
        std::fs::write(c.join("archivos/recado.m4a"), b"x").unwrap();
        let cu = Cuaderno {
            mensajes: vec![Mensaje {
                id: "m1".into(),
                clase: Some(Clase::Voz),
                ruta: Some("archivos/recado.m4a".into()),
                nombre: "recado.m4a".into(),
                ..Mensaje::default()
            }],
            ..Cuaderno::default()
        };
        let l = de_un_cuaderno(&cu, &c, "m1").expect("es una llamada");
        assert_eq!(l.nombre, "recado");
        assert_eq!(l.audio, Some(c.join("archivos/recado.m4a")));
    }

    #[test]
    fn una_nota_escrita_o_una_voz_sin_su_audio_no_son_llamadas() {
        let c = carpeta();
        let cu = Cuaderno {
            mensajes: vec![
                Mensaje {
                    id: "texto".into(),
                    clase: Some(Clase::Nota),
                    texto: "a las diez".into(),
                    ..Mensaje::default()
                },
                Mensaje {
                    id: "sin-audio".into(),
                    clase: Some(Clase::Voz),
                    ruta: Some("archivos/no-esta.m4a".into()),
                    ..Mensaje::default()
                },
            ],
            ..Cuaderno::default()
        };
        assert!(de_un_cuaderno(&cu, &c, "texto").is_none());
        assert!(
            de_un_cuaderno(&cu, &c, "sin-audio").is_none(),
            "el audio no llego a este equipo"
        );
        assert!(de_un_cuaderno(&cu, &c, "no-existe").is_none());
    }

    #[test]
    fn sin_contestar_se_cuelga_a_los_cuarenta_y_cinco_segundos() {
        assert!(!toca_colgar(Fase::Sonando, 1_000, 45_999, None));
        assert!(toca_colgar(Fase::Sonando, 1_000, 46_000, None));
    }

    #[test]
    fn contestada_cuelga_sola_un_poco_despues_de_acabar_la_nota() {
        assert!(
            !toca_colgar(Fase::Contestada, 0, 999_999, None),
            "mientras suena, no"
        );
        assert!(!toca_colgar(Fase::Contestada, 0, 10_500, Some(10_000)));
        assert!(toca_colgar(Fase::Contestada, 0, 10_900, Some(10_000)));
    }

    #[test]
    fn el_nombre_de_quien_llama_es_el_del_fichero_sin_extension() {
        assert_eq!(nombre_de_la_llamada("recado.largo.m4a"), "recado.largo");
        assert_eq!(nombre_de_la_llamada("sin_extension"), "sin_extension");
        assert_eq!(nombre_de_la_llamada(""), "");
    }

    #[test]
    fn la_ventanita_va_abajo_a_la_derecha_dentro_del_monitor() {
        let area = Rect {
            x: 1920,
            y: 0,
            ancho: 1920,
            alto: 1040,
        };
        let logico = tamano(Fase::Sonando, true, false, false);
        let m = marco_de_la_llamada(area, 100, false, logico, None);
        assert!(m.x >= area.x && m.x + m.ancho as i32 <= area.x + area.ancho as i32);
        assert!(m.y + m.alto as i32 <= area.alto as i32);
        assert!(m.x > area.x + area.ancho as i32 / 2, "a la derecha");
        assert!(m.y > area.alto as i32 / 2, "abajo, junto a la bandeja");
        // Contestada es una barra baja, no una pantalla de telefono.
        let barra = marco_de_la_llamada(
            area,
            100,
            false,
            tamano(Fase::Contestada, true, false, false),
            Some(m),
        );
        assert!(barra.alto <= 80 && barra.ancho <= 480, "{barra:?}");
        assert_eq!(barra.x + barra.ancho as i32, m.x + m.ancho as i32);
        // Con lo hablado abierto crece hacia arriba, sin moverse de abajo.
        let abierta = marco_de_la_llamada(
            area,
            100,
            false,
            tamano(Fase::Contestada, true, true, false),
            Some(barra),
        );
        assert!(abierta.alto > barra.alto);
        assert_eq!(abierta.y + abierta.alto as i32, barra.y + barra.alto as i32);
        // Sin «volver a llamar» (pedida a mano) no hay fila de Más tarde.
        assert_eq!(
            tamano(Fase::Contestada, false, false, true),
            tamano(Fase::Contestada, false, false, false)
        );
    }

    #[test]
    fn windows_trae_un_tono_de_llamada() {
        // En un Windows de verdad esta; si no, `tono` dice que no y la
        // llamada suena sin timbre en vez de fallar.
        if let Some(t) = tono() {
            assert!(t.is_file());
        }
    }

    /// **La tarjeta de una clase sale en menos de medio segundo** (desde
    /// que se pide hasta su primer fotograma presentado, con la ventana
    /// oculta para no tapar nada). En frio, la primera vez en el proceso,
    /// que es el peor caso: crear el dispositivo de la GPU.
    #[test]
    #[ignore = "necesita GPU; mide la latencia de la tarjeta"]
    fn la_tarjeta_sale_en_menos_de_medio_segundo() {
        let _com = pindesk_shell::ComDelHilo::iniciar();
        let r = Rotulos {
            entrante: "Llamada entrante".into(),
            contestar: "Contestar".into(),
            colgar: "Colgar".into(),
            llamada: "Llamada".into(),
            perdida: "Llamada perdida".into(),
            volver_en: "Volver a llamar en".into(),
            ia: Default::default(),
            barra: Default::default(),
        };
        let l = Llamada {
            audio: None,
            nombre: "Geometría".into(),
            carpeta: PathBuf::new(),
            mensaje: "horario:clase:1:Geometría".into(),
            detalle: "08:00–10:00 · A-12\n📝 Evaluación Geometría · vie 23/10 09:00".into(),
            texto: None,
            sin_tono: false,
        };
        let frio = medir_primer_fotograma(&l, &r).expect("tarjeta");
        let caliente = medir_primer_fotograma(&l, &r).expect("tarjeta");
        println!("primer fotograma: en frio {frio} ms, en caliente {caliente} ms");
        assert!(frio < 500, "en frio {frio} ms");
    }

    /// `cargo test -p pindesk --bin pindesk muestra_de_la_llamada --
    /// --ignored --nocapture`: sonando y contestada.
    #[test]
    #[ignore = "necesita GPU; genera PNG para mirarlos"]
    fn muestra_de_la_llamada() {
        let r = Rotulos {
            entrante: "Llamada entrante".into(),
            contestar: "Contestar".into(),
            colgar: "Colgar".into(),
            llamada: "Llamada".into(),
            perdida: "Llamada perdida".into(),
            volver_en: "Volver a llamar en".into(),
            ia: Default::default(),
            barra: Default::default(),
        };
        let c = paleta();
        let mut b = Botones::default();
        let (ew, eh) = tamano(Fase::Sonando, true, false, false);
        let entrante = Rect {
            x: 0,
            y: 0,
            ancho: ew,
            alto: eh,
        };
        crate::ventanita::muestra("llamada-sonando", ew, eh, |p, _| {
            let detalle = "08:00–10:00 · Aula A-12\nHoy: evaluación";
            pintar(
                p,
                entrante,
                1.0,
                &r,
                &Vista::entrante("Geometría", detalle, true),
                &c,
                &mut b,
            )
        });
        let hablado = vec![
            (
                false,
                "Toca comprar el cargador. ¿Hacemos algo?".to_string(),
            ),
            (true, "Sí, apúntalo para mañana.".to_string()),
        ];
        let (bw, bh) = tamano(Fase::Contestada, true, true, false);
        let barra = Rect {
            x: 0,
            y: 0,
            ancho: bw,
            alto: bh,
        };
        crate::ventanita::muestra("llamada-contestada", bw, bh, |p, _| {
            let v = Vista {
                fase: Fase::Contestada,
                llevado_ms: 83_000,
                en_altavoz: true,
                ia: Some(("Te escucho…", "Hecho, mañana a las 9.")),
                hablado: &hablado,
                con_ia: true,
                panel_hablado: true,
                ..Vista::entrante("recado", "", true)
            };
            pintar(p, barra, 1.0, &r, &v, &c, &mut b)
        });
    }

    #[test]
    fn las_perdidas_se_toman_una_vez() {
        PERDIDAS
            .lock()
            .unwrap()
            .push("Llamada perdida · recado".into());
        assert_eq!(
            tomar_perdidas(),
            vec!["Llamada perdida · recado".to_string()]
        );
        assert!(tomar_perdidas().is_empty());
    }

    /// Una conversacion propia de cada prueba: el fichero de quien llama
    /// vive en la raiz y no puede pisarse entre pruebas.
    fn carpeta_propia(etiqueta: &str) -> PathBuf {
        let raiz =
            std::env::temp_dir().join(format!("pixpin-llamada-{etiqueta}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let c = raiz.join("proyectos").join("p1");
        std::fs::create_dir_all(c.join("archivos")).unwrap();
        c
    }

    fn voz(id: &str, nombre: &str) -> Mensaje {
        Mensaje {
            id: id.into(),
            clase: Some(Clase::Voz),
            ruta: Some("archivos/recado.m4a".into()),
            nombre: nombre.into(),
            ..Mensaje::default()
        }
    }

    #[test]
    fn quien_llama_es_el_nombre_que_se_le_puso_y_si_no_el_de_la_nota() {
        let c = carpeta_propia("quien");
        let raiz = c.parent().unwrap().parent().unwrap();
        std::fs::write(c.join("archivos/recado.m4a"), b"x").unwrap();
        let cu = Cuaderno {
            mensajes: vec![voz("m1", "recado.m4a"), voz("m2", "otra.m4a")],
            ..Cuaderno::default()
        };
        assert_eq!(quien_llama(raiz, "m1"), None, "sin poner, nada");
        poner_quien_llama(raiz, "m1", "  Mama  ").unwrap();
        assert_eq!(quien_llama(raiz, "m1").as_deref(), Some("Mama"));
        let l = de_un_cuaderno(&cu, &c, "m1").unwrap();
        assert_eq!(l.nombre, "Mama");
        assert_eq!(
            (l.carpeta.as_path(), l.mensaje.as_str()),
            (c.as_path(), "m1")
        );
        // Caso negativo: la otra nota sigue con su nombre.
        assert_eq!(de_un_cuaderno(&cu, &c, "m2").unwrap().nombre, "otra");
        // En blanco se olvida y vuelve el de la nota.
        poner_quien_llama(raiz, "m1", "   ").unwrap();
        assert_eq!(quien_llama(raiz, "m1"), None);
        assert_eq!(de_un_cuaderno(&cu, &c, "m1").unwrap().nombre, "recado");
        let _ = std::fs::remove_dir_all(raiz);
    }

    #[test]
    fn un_fichero_de_nombres_roto_se_lee_como_si_no_hubiera_ninguno() {
        let c = carpeta_propia("quien-roto");
        let raiz = c.parent().unwrap().parent().unwrap();
        std::fs::write(raiz.join(FICHERO_QUIEN), b"{no es json").unwrap();
        assert_eq!(quien_llama(raiz, "m1"), None);
        // Y poner uno lo deja sano otra vez.
        poner_quien_llama(raiz, "m1", "Jefe").unwrap();
        assert_eq!(quien_llama(raiz, "m1").as_deref(), Some("Jefe"));
        let _ = std::fs::remove_dir_all(raiz);
    }

    #[test]
    fn volver_a_llamar_ofrece_los_minutos_del_movil_con_su_rotulo() {
        assert_eq!(VOLVER_EN, [5, 15, 30, 60, 120]);
        let rotulos: Vec<String> = VOLVER_EN.iter().map(|&m| rotulo_de_volver(m)).collect();
        assert_eq!(rotulos, ["5 min", "15 min", "30 min", "1 h", "2 h"]);
        assert_eq!(hora_de_volver(1_000, 15), 1_000 + 15 * 60_000);
    }

    #[test]
    fn las_pastillas_de_volver_caben_sin_pisarse_y_encima_de_los_redondos() {
        let anchos = [32.0, 40.0, 40.0, 18.0, 18.0];
        for (ancho, escala) in [(340.0, 1.0), (510.0, 1.5), (200.0, 1.0)] {
            let v = fila_de_volver(ancho, 360.0 * escala, &anchos, escala);
            assert_eq!(v.len(), 5);
            for par in v.windows(2) {
                assert!(par[0].x + par[0].ancho <= par[1].x + 0.01, "{par:?}");
            }
            assert!(
                v[0].x >= 0.0 && v[4].x + v[4].ancho <= ancho + 0.01,
                "{ancho}: {v:?}"
            );
            assert!(v.iter().all(|c| c.y + c.alto <= 360.0 * escala + 0.01));
        }
        // Caso negativo: sin minutos, ninguna.
        assert!(fila_de_volver(340.0, 360.0, &[], 1.0).is_empty());
    }

    #[test]
    fn volver_a_llamar_se_apunta_para_el_bucle_principal_una_vez() {
        let l = Llamada {
            audio: Some(PathBuf::from("recado.m4a")),
            nombre: "Mama".into(),
            carpeta: PathBuf::from("proyectos/p1"),
            mensaje: "m1".into(),
            detalle: String::new(),
            texto: None,
            sin_tono: false,
        };
        pedir_volver(&l, 30, 1_000, 0);
        assert_eq!(
            tomar_volver(),
            vec![Volver {
                carpeta: PathBuf::from("proyectos/p1"),
                mensaje: "m1".into(),
                cuando_utc_ms: 1_000 + 30 * 60_000,
            }]
        );
        assert!(tomar_volver().is_empty());
    }
}
