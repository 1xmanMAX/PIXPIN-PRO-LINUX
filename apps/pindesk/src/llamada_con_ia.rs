//! **La llamada con IA en el PC** (Android v0.206.0 y `49a3cfb8`,
//! `pin/LlamadaSecretaActivity.kt`): contestar una llamada de PinDesk es
//! querer algo.
//!
//! Las llamadas del PC son la llamada secreta de una nota de voz y la clase
//! del horario (`crate::llamada`). Si no se contestan, siguen siendo un
//! recordatorio («Llamada perdida»). **Si se contestan**, tras el recado
//! habla la IA: el modelo rapido sin pensar dice que toca y lo pendiente,
//! pregunta que hacer y conversa por voz; puede **mirar las tareas** al
//! instante (`consultar_tareas`, solo leer, en el PC); **recuerda toda la
//! llamada**; y **se le puede hablar encima** para cortarla. Al colgar, lo
//! hablado va al chat «Asistente» y lo hace el modelo fuerte con las
//! herramientas de siempre (`automatizaciones::encargo::lanzar_con`). Lo puro
//! (instrucciones, turnos, fin, interrupcion y el pedido) es
//! `pindesk_ia::llamada`.
//!
//! ## Las piezas de voz (Android 0.209–0.216)
//!
//! - **Oir** (`oir`): el microfono con la grabadora de las notas (WASAPI,
//!   `pindesk_audio::Grabadora` con una suscripcion al PCM y sin guardar
//!   nada), cortado en frases por **la oreja** de
//!   `pindesk_voz::llamada::oido`: el detector de voz con suelo adaptativo,
//!   histeresis, cierre por caida y tope de 12 s, y **Silero VAD** si esta
//!   bajado. Cada frase pasa a texto con el reconocedor de Ajustes › Voz,
//!   en el orden de Android: Whisper o Vosk en el PC, **el servidor de
//!   PinDesk** (`/v1/voz-a-texto`, solo con su «si» al contestar; a la vez
//!   que el del PC, y su texto si llega en 1,5 s) y el de Windows.
//! - **Hablar** (`hablar`): frase a frase con la **voz de Microsoft**
//!   (neuronal, la de los lectores) o la **de Windows** (SAPI, sin red), por
//!   la salida de las llamadas (`Rol::Comunicaciones`) o por el altavoz.
//! - **Hablarle encima**: mientras habla, el microfono sigue y lo que suena
//!   decide (`pindesk_voz::llamada::interrumpir`): su eco no la corta (se
//!   sabe lo que suena su voz en cada momento); el usuario si: primero se
//!   baja su voz al 20 %, y enseguida se la calla. El saludo no se corta.
//!
//! ## Lo que pide
//!
//! La funcion «Asistente» del catalogo (`pindesk_cuenta::ids::ASISTENTE`,
//! como en Android, que no tiene una propia para la llamada) y con que
//! preguntar: la clave propia de Claude o DeepSeek, o la cuenta de PinDesk
//! por el servidor. Por el servidor, todos los turnos llevan
//! `x-pindesk-grupo: llamada-<id>` y la ejecucion `llamada-<id>:hacer`: la
//! conversacion cuenta un uso del cupo y la ejecucion otro.

mod hablar;
pub mod oir;
/// La voz con interrupcion para cualquier ventana (la barra del agente).
pub mod sesion;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU8, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use pindesk_audio::{Rol, Salida};
use pindesk_ia::llamada::{self as ll, Datos, LlamadaConIa, Marca};
use pindesk_ia::motor::Motor;
use pindesk_ia::nube::{MotorNube, Proveedor, claves};
use pindesk_store::Idioma;
use pindesk_voz::llamada::adelanto::{self, Muletillas, RespuestaAdelantada};
use pindesk_voz::llamada::al_colgar::{self, Dicho, Preferencias};
use pindesk_voz::llamada::latencia::{ETIQUETA, Hito, LatenciaDeVoz};
use serde_json::{Map, Value};

use crate::automatizaciones::encargo::{DeLaApp, Encargo};

// ------------------------------------------------------------ el contexto

/// Lo que hace falta para mandar lo hablado al chat «Asistente», puesto al
/// arrancar ([`preparar`]): la llamada vive en su hilo y no lo tiene.
struct Contexto {
    app: DeLaApp,
}

static CONTEXTO: OnceLock<Mutex<Option<Contexto>>> = OnceLock::new();

/// **Al arrancar**, con el asistente visible: desde aqui, contestar una
/// llamada puede acabar en una conversacion con la IA.
pub fn preparar(app: DeLaApp) {
    let c = CONTEXTO.get_or_init(|| Mutex::new(None));
    if let Ok(mut g) = c.lock() {
        *g = Some(Contexto { app });
    }
}

fn con_el_contexto<T>(f: impl FnOnce(&Contexto) -> T) -> Option<T> {
    let g = CONTEXTO.get()?.lock().ok()?;
    g.as_ref().map(f)
}

/// Los textos de la llamada con IA, ya traducidos en el hilo principal.
#[derive(Debug, Clone, Default)]
pub struct Textos {
    pub conectando: String,
    pub pensando: String,
    pub hablando: String,
    pub escucho: String,
    /// «Se corto la conexion. Lo que hablamos lo hago igual…».
    pub corte: String,
    /// «No puedo oirte. Te dejo.»
    pub sin_oido: String,
    pub adios: String,
    pub repite: String,
    /// Las muletillas: «Vale.», «Mmm, a ver…», «Un segundo, que lo miro.».
    pub muletilla_vale: String,
    pub muletilla_a_ver: String,
    pub muletilla_mirar: String,
    /// **La voz en la nube no es para esta cuenta** (el servidor, Android
    /// `03173ea3`): su plan no la trae, es solo de pago o se acabo la de hoy.
    pub voz_nube_no_permitida: String,
    pub voz_nube_solo_pago: String,
    pub voz_nube_cupo_agotado: String,
}

impl Textos {
    pub fn de(t: &pindesk_store::Catalogo) -> Textos {
        Textos {
            conectando: t.t("llamada-ia-conectando"),
            pensando: t.t("llamada-ia-pensando"),
            hablando: t.t("llamada-ia-hablando"),
            escucho: t.t("llamada-ia-escucho"),
            corte: t.t("llamada-ia-corte"),
            sin_oido: t.t("llamada-ia-sin-oido"),
            adios: t.t("llamada-ia-adios"),
            repite: t.t("llamada-ia-repite"),
            muletilla_vale: t.t("llamada-ia-muletilla-vale"),
            muletilla_a_ver: t.t("llamada-ia-muletilla-a-ver"),
            muletilla_mirar: t.t("llamada-ia-muletilla-mirar"),
            voz_nube_no_permitida: t.t("voz-nube-no-permitida"),
            voz_nube_solo_pago: t.t("voz-nube-solo-pago"),
            voz_nube_cupo_agotado: t.t("voz-nube-cupo-agotado"),
        }
    }
}

// ------------------------------------------------------------ los motores

/// El id de una llamada: `llamada-` y 20 letras de azar (lo que acepta el
/// servidor como grupo).
fn grupo_nuevo() -> String {
    let b = pindesk_ia::conexiones::oauth::aleatorio(10);
    format!(
        "llamada-{}",
        b.iter().map(|x| format!("{x:02x}")).collect::<String>()
    )
}

/// **Los dos motores**: el rapido sin pensar para hablar y el fuerte para
/// hacer lo hablado, los dos del proveedor de Ajustes y con su grupo. `None`
/// si no hay con que preguntar o el asistente no se puede usar.
fn motores(
    ubicacion: &pindesk_store::Ubicacion,
    grupo: &str,
) -> Option<(Arc<dyn Motor>, Arc<dyn Motor>)> {
    if !pindesk_cuenta::puede(pindesk_cuenta::ids::ASISTENTE) {
        return None;
    }
    let aj = pindesk_store::cargar(ubicacion).unwrap_or_default();
    let p: Proveedor = crate::asistente::nube::eleccion(&aj.asistente);
    let hacer = format!("{grupo}:hacer");
    let (rapido, fuerte) = match claves::leer(p) {
        Some(clave) => (
            MotorNube::nuevo(p, clave.clone()).ligero(),
            MotorNube::nuevo(p, clave).fuerte(),
        ),
        None => {
            let (servidor, sesion) = pindesk_cuenta::asistente_por_el_servidor()?;
            (
                MotorNube::por_el_servidor(servidor, sesion.clone())
                    .ligero()
                    .con_grupo(grupo),
                MotorNube::por_el_servidor(servidor, sesion)
                    .con_grupo(hacer)
                    .fuerte(),
            )
        }
    };
    Some((Arc::new(rapido), Arc::new(fuerte)))
}

/// La fecha y la hora locales en palabras sencillas («miércoles
/// 2026-11-11, 18:30»).
fn ahora_en_palabras() -> String {
    let ms = pindesk_shell::entorno::ahora_local_ms();
    let m = pindesk_ia::fechas::Momento::de_ms_locales(ms);
    let (y, mes, d) = pindesk_ia::fechas::fecha_de(m.dia);
    const DIAS: [&str; 7] = [
        "lunes",
        "martes",
        "miércoles",
        "jueves",
        "viernes",
        "sábado",
        "domingo",
    ];
    let dia = DIAS[pindesk_ia::fechas::dia_de_la_semana(m.dia) as usize % 7];
    format!(
        "{dia} {y}-{mes:02}-{d:02}, {:02}:{:02}",
        m.minuto / 60,
        m.minuto % 60
    )
}

/// **Lo que puede mirar**: `consultar_tareas` en las listas de este PC.
fn mirar(raiz: &Path) -> pindesk_ia::llamada::Mirar {
    let raiz = raiz.to_path_buf();
    Box::new(move |nombre, argumentos| {
        if !ll::SOLO_LEER.contains(&nombre) {
            return "ERROR: en la llamada solo se puede mirar".into();
        }
        let filtro = match pindesk_ia::herramientas::reparar_json(argumentos) {
            Some(Value::Object(m)) => m,
            _ => Map::new(),
        };
        let fuente = crate::asistente::acciones::FuenteDeLaApp::nueva(&raiz);
        pindesk_ia::tareas::consultar(&filtro, &fuente).unwrap_or_else(|e| format!("ERROR: {e}"))
    })
}

fn pendientes(raiz: &Path) -> Option<String> {
    let mut filtro = Map::new();
    filtro.insert("estado".into(), Value::from("pendientes"));
    let fuente = crate::asistente::acciones::FuenteDeLaApp::nueva(raiz);
    pindesk_ia::tareas::consultar(&filtro, &fuente).ok()
}

// ------------------------------------------------------------ la conversacion

/// Lo que llega a la ventana de la llamada.
enum Evento {
    /// La IA lista para hablar (o no hay IA: se cuelga tras el recado).
    Lista(Arc<LlamadaConIa>, Arc<dyn Motor>),
    SinIa,
    /// Una frase de la respuesta del turno `n`, para decirla.
    Frase(u64, String),
    /// Acabo la respuesta del turno `n`.
    Fin(u64, Result<(), String>),
    /// La IA del turno `n` se pone a mirar algo en la app.
    Mirando(u64),
    /// La frase del turno `n` (o una muletilla), ya dicha a un fichero (o
    /// nada si no salio).
    Audio(u64, bool, Option<hablar::Dicha>),
    /// Una frase del usuario, ya en texto, oida en la `epoca`.
    Oido(u64, String),
    /// Lo entendido en una pausa a media frase (para adelantar la respuesta).
    Adelanto(u64, String),
    /// Empieza a oirse una frase (para el silencio).
    Voz,
    /// Tras la pausa, siguio hablando.
    Sigue,
    /// Suena algo encima de su voz que puede ser el usuario: bajarla.
    Bajar,
    /// No lo era: su voz, como estaba.
    Reanudar,
    /// Le hablan encima: callarla ya.
    Interrumpe,
    /// No se puede oir.
    SinOido(String),
}

/// En que esta la IA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    Conectando,
    Pensando,
    Hablando,
    Escuchando,
}

/// Lo que comparten la ventana, el oido y la voz.
struct Oyendo {
    parar: AtomicBool,
    /// Si la IA tiene la palabra (el oido escucha si le hablan encima).
    hablando: AtomicBool,
    /// Si ahora se la puede cortar (no en el saludo).
    interrumpible: AtomicBool,
    /// Sube cada vez que se empieza a escuchar de cero: lo oido antes no
    /// cuenta.
    epoca: AtomicU64,
    /// El reloj de la llamada (el mismo para el oido y para lo que suena).
    origen: Instant,
    /// Lo que esta sonando su voz, para saber que es su eco.
    referencia: Arc<pindesk_voz::llamada::interrumpir::ReferenciaDeLaVoz>,
    /// Lo que dijo el servidor de si oye (`oir::SERVIDOR_*`).
    servidor: AtomicU8,
    /// **Por que la voz en la nube no es para esta cuenta**
    /// (`pindesk_voz::llamada::oido::SinNube::numero`; 0, nada): lo apuntan
    /// la pregunta al servidor y sus respuestas; se le dice una vez.
    sin_nube: Arc<AtomicU8>,
    /// Cuando empezo a oirse la ultima frase (ms de [`Oyendo::ms`];
    /// [`SIN_FRASE`] si no hay): la hora del filtro del eco.
    inicio_frase: AtomicI64,
    /// **Para medir el turno** (`pindesk_voz::llamada::latencia`): cuando
    /// dejo de sonar su voz en la ultima frase y cuando se cerro.
    callo: AtomicI64,
    cerrada: AtomicI64,
    /// **La voz en la nube de alta precision** (Android `deccefb7`, Soniox
    /// en streaming con la clave del usuario): si la hay, el microfono le da
    /// lo limpio segun se oye y el que pasa a texto le pide cada frase.
    en_vivo: std::sync::OnceLock<Arc<std::sync::Mutex<pindesk_voz::soniox::EnStreaming>>>,
    /// **El microfono silenciado** (la barra de la llamada, 6-dic-2026): lo
    /// que coge el microfono no llega a la oreja, como el «silenciar» de
    /// cualquier llamada del PC.
    silenciado: AtomicBool,
}

/// [`Oyendo::inicio_frase`] sin frase.
const SIN_FRASE: i64 = i64::MIN;

impl Oyendo {
    fn nuevo() -> Oyendo {
        Oyendo {
            parar: AtomicBool::new(false),
            hablando: AtomicBool::new(false),
            interrumpible: AtomicBool::new(false),
            epoca: AtomicU64::new(0),
            origen: Instant::now(),
            referencia: Arc::default(),
            servidor: AtomicU8::new(oir::SERVIDOR_SIN_SABER),
            sin_nube: Arc::default(),
            inicio_frase: AtomicI64::new(SIN_FRASE),
            callo: AtomicI64::new(SIN_FRASE),
            cerrada: AtomicI64::new(SIN_FRASE),
            en_vivo: std::sync::OnceLock::new(),
            silenciado: AtomicBool::new(false),
        }
    }

    /// Lo limpio del microfono, a la voz en la nube en streaming (si la hay).
    fn dar_en_vivo(&self, pcm: &[i16]) {
        if let Some(e) = self.en_vivo.get()
            && let Ok(mut e) = e.lock()
        {
            if self.parar.load(Ordering::SeqCst) {
                e.soltar();
            } else {
                e.pcm(pcm, self.ms());
            }
        }
    }

    /// **Se cerro una frase** en `ahora` tras `silencio_ms` callado.
    fn frase_cerrada(&self, ahora: i64, silencio_ms: i64) {
        self.cerrada.store(ahora, Ordering::SeqCst);
        self.callo
            .store(ahora - silencio_ms.max(0), Ordering::SeqCst);
    }

    /// Cuando callo y cuando se cerro la ultima frase (y se olvida).
    fn tomar_cierre(&self) -> (Option<i64>, Option<i64>) {
        let f =
            |a: &AtomicI64| Some(a.swap(SIN_FRASE, Ordering::SeqCst)).filter(|x| *x != SIN_FRASE);
        (f(&self.callo), f(&self.cerrada))
    }

    /// Cuando empezo la ultima frase, y se olvida.
    fn tomar_inicio(&self) -> Option<i64> {
        Some(self.inicio_frase.swap(SIN_FRASE, Ordering::SeqCst)).filter(|i| *i != SIN_FRASE)
    }

    /// Los ms del reloj de la llamada.
    fn ms(&self) -> i64 {
        self.origen.elapsed().as_millis() as i64
    }
}

/// Una frase lista para sonar.
struct PorSonar {
    ruta: PathBuf,
    sobre: Option<Vec<f32>>,
    pcm: Option<Arc<Vec<i16>>>,
    texto: String,
    muletilla: bool,
}

/// Las muletillas, en el idioma de la app.
fn muletillas(t: &Textos) -> Muletillas {
    Muletillas::nuevas(
        vec![t.muletilla_vale.clone(), t.muletilla_a_ver.clone()],
        t.muletilla_mirar.clone(),
    )
}

/// **Una llamada con IA en marcha**, en el hilo de la ventana de la llamada:
/// [`Conversacion::vuelta`] en cada vuelta de su bucle.
pub struct Conversacion {
    tx: Sender<Evento>,
    rx: Receiver<Evento>,
    textos: Textos,
    raiz: PathBuf,
    idioma: Idioma,
    nombre: String,
    ia: Option<Arc<LlamadaConIa>>,
    motor: Option<Arc<dyn Motor>>,
    fuerte: Arc<Mutex<Option<Arc<dyn Motor>>>>,
    ubicacion: pindesk_store::Ubicacion,
    /// Que ya no hay nada que hacer (sin IA o se cayo).
    sin_ia: bool,
    recado_acabado: bool,
    estado: Estado,
    /// El turno de la IA en curso: lo de turnos viejos se tira.
    turno: u64,
    /// Frases del turno en curso que faltan por sonar (o por decirse a WAV).
    por_decir: usize,
    respuesta_entera: bool,
    /// Lo que llego antes de que acabara el recado.
    esperando: Vec<String>,
    audios: VecDeque<PorSonar>,
    sonando: Option<Salida>,
    /// El tramo de la referencia de lo que suena (para reanclarlo a lo que
    /// dice el reproductor, Android `63e74e77`).
    sonando_id: u32,
    /// Lo que suena ahora (su texto) y si es una muletilla.
    sonando_texto: Option<(String, bool)>,
    /// Lo que ya sono entero de la respuesta de este turno.
    sonado: String,
    altavoz: bool,
    /// Lo que va diciendo la IA en este turno (para el eco y la ventana).
    dicho: String,
    empezo_ms: Option<u64>,
    escuchando_desde: u64,
    silencios: u32,
    /// Tras ◐ u ○: desde cuando, cuanto se le deja y que marca fue.
    espera_marca: Option<(u64, u64, Marca)>,
    /// Colgar en cuanto acabe de decir lo que dice.
    colgar_al_callar: bool,
    colgar: bool,
    mandado: bool,
    oyendo: Arc<Oyendo>,
    oido_lanzado: bool,
    voz_tx: Option<hablar::Pedidos>,
    /// Lo de Ajustes › Voz.
    cfg: oir::Config,
    /// **La respuesta adelantada**: la que se pidio en la pausa (su id y su
    /// turno), lo que dijo mientras (sin decirlo) y como acabo.
    adelanto: RespuestaAdelantada,
    adelantada: Option<(u32, u64)>,
    retenidas: Vec<String>,
    fin_retenido: Option<Result<(), String>>,
    /// **Las muletillas** y desde cuando espera el usuario (ms de `vuelta`).
    muletillas: Muletillas,
    espera_desde: Option<u64>,
    ultimo_del_usuario: String,
    /// **Su eco por el texto** (Android `1ed2e144`): lo que dijo hace poco;
    /// una frase que es eso no se le contesta.
    eco: pindesk_voz::llamada::filtro_de_eco::FiltroDeEco,
    /// **El aviso de la voz en la nube** (su plan no la trae, solo de pago o
    /// sin cupo): lo que dice la ventana bajo el nombre hasta su hora (ms de
    /// `vuelta`), y el motivo ya contado.
    aviso_de_voz: Option<(String, u64)>,
    sin_nube_contado: u8,
    /// **Lo que tarda el turno de ahora**, etapa a etapa (Android
    /// `1bd0915e`), en el reloj de [`Oyendo::ms`]: al registro al sonar.
    latencia: Option<LatenciaDeVoz>,
    /// **Los subtitulos de lo que dice el usuario** (Android `d13bb292`): lo
    /// entendido en la pausa en gris y la frase cerrada en tinta, con la
    /// ficha del idioma (el del texto: `pindesk_docs::idioma_del_texto`).
    subtitulos: pindesk_voz::subtitulos::Pizarra,
}

/// Cuanto se ve el aviso de la voz en la nube.
const AVISO_DE_VOZ_MS: u64 = 8_000;

impl Conversacion {
    /// **Empieza a preparar la IA** en cuanto se contesta (mientras suena el
    /// recado, para que no haya silencio al acabar: la clave, lo pendiente,
    /// la voz y la primera respuesta ya pedida). `None` si no hay contexto
    /// (sin asistente en esta compilacion o sin arrancar).
    pub fn empezar(
        nombre: &str,
        recado: Option<&str>,
        la_pidio: bool,
        textos: Textos,
    ) -> Option<Conversacion> {
        let ubicacion = con_el_contexto(|c| c.app.entorno.ubicacion.clone())?;
        let idioma = con_el_contexto(|c| c.app.idioma)?;
        if !pindesk_cuenta::puede(pindesk_cuenta::ids::ASISTENTE) {
            return None;
        }
        let raiz = ubicacion.raiz().to_path_buf();
        let aj = pindesk_store::cargar(&ubicacion).unwrap_or_default();
        let cfg = oir::Config::de(&aj, idioma);
        let (tx, rx) = channel();
        let m = muletillas(&textos);
        let mut c = Conversacion {
            tx,
            rx,
            textos,
            raiz,
            idioma,
            nombre: nombre.to_string(),
            ia: None,
            motor: None,
            fuerte: Arc::new(Mutex::new(None)),
            ubicacion,
            sin_ia: false,
            recado_acabado: false,
            estado: Estado::Conectando,
            turno: 1,
            por_decir: 0,
            respuesta_entera: false,
            esperando: Vec::new(),
            audios: VecDeque::new(),
            sonando: None,
            sonando_id: 0,
            sonando_texto: None,
            sonado: String::new(),
            altavoz: false,
            dicho: String::new(),
            empezo_ms: None,
            escuchando_desde: 0,
            silencios: 0,
            espera_marca: None,
            colgar_al_callar: false,
            colgar: false,
            mandado: false,
            oyendo: Arc::new(Oyendo::nuevo()),
            oido_lanzado: false,
            voz_tx: None,
            cfg,
            adelanto: RespuestaAdelantada::default(),
            adelantada: None,
            retenidas: Vec::new(),
            fin_retenido: None,
            muletillas: m,
            espera_desde: None,
            ultimo_del_usuario: String::new(),
            eco: Default::default(),
            aviso_de_voz: None,
            sin_nube_contado: 0,
            latencia: None,
            subtitulos: Default::default(),
        };
        // El servidor: si oye (se pregunta mientras suena el recado).
        oir::preguntar_al_servidor(Arc::clone(&c.oyendo));
        // Silero y Smart Turn, si faltan: para la proxima vez.
        if c.cfg.turnos_listos {
            oir::bajar_turnos(c.raiz.clone(), None);
        }
        c.lanzar_voz();
        // Las muletillas, ya dichas (las de Microsoft quedan en su cache y
        // luego suenan al instante).
        if c.cfg.muletillas
            && let Some(v) = &c.voz_tx
        {
            for m in c.muletillas.todas() {
                let _ = v.send((0, m, true));
            }
        }
        oir::preparar_en_vivo(&c.oyendo, &c.cfg);
        c.preparar(recado.map(str::to_string), la_pidio);
        Some(c)
    }

    fn preparar(&self, recado: Option<String>, la_pidio: bool) {
        let tx = self.tx.clone();
        let raiz = self.raiz.clone();
        let ubicacion = self.ubicacion.clone();
        let nombre = self.nombre.clone();
        let idioma = self.idioma;
        // Con dos idiomas, contesta en el de la ultima frase (Android `49ee1085`).
        let segundo = self.cfg.par.segundo.clone();
        let textos = self.textos.clone();
        let fuerte = Arc::clone(&self.fuerte);
        let hecho = std::thread::Builder::new()
            .name("llamada-ia-preparar".into())
            .spawn(move || {
                let grupo = grupo_nuevo();
                let Some((rapido, f)) = motores(&ubicacion, &grupo) else {
                    let _ = tx.send(Evento::SinIa);
                    return;
                };
                if let Ok(mut g) = fuerte.lock() {
                    *g = Some(f);
                }
                if !oir::puede_oir(&ubicacion, idioma) {
                    tracing::info!("llamada con IA: sin reconocedor de voz, solo el recado");
                    let _ = tx.send(Evento::SinIa);
                    return;
                }
                let datos = Datos {
                    nombre,
                    recado,
                    pendientes: pendientes(&raiz),
                    ahora: ahora_en_palabras(),
                    idioma: idioma.nombre_propio().to_string(),
                    segundo_idioma: segundo
                        .as_deref()
                        .map(pindesk_voz::llamada::dos_idiomas::nombre),
                    grupo,
                    la_pidio,
                    preferencias: preferencias(&raiz),
                };
                let ia = Arc::new(
                    LlamadaConIa::con_herramientas(
                        datos,
                        ll::herramientas_de_mirar(),
                        mirar(&raiz),
                    )
                    .con_frases(&textos.adios, &textos.repite),
                );
                let _ = tx.send(Evento::Lista(Arc::clone(&ia), Arc::clone(&rapido)));
                // La primera respuesta, ya pedida: el turno 1.
                let r = ia.contestar(rapido.as_ref(), &mut |f| {
                    let _ = tx.send(Evento::Frase(1, f.to_string()));
                });
                let _ = tx.send(Evento::Fin(1, r.map(|_| ()).map_err(|e| e.to_string())));
            });
        if let Err(e) = hecho {
            tracing::warn!(?e, "llamada con IA: no se pudo preparar");
            let _ = self.tx.send(Evento::SinIa);
        }
    }

    /// **La voz**: un hilo que dice cada frase a un fichero y avisa.
    fn lanzar_voz(&mut self) {
        let tx = self.tx.clone();
        self.voz_tx = hablar::lanzar(
            self.cfg.voz.clone(),
            self.idioma,
            self.raiz.clone(),
            move |turno, muletilla, dicha| {
                if turno == hablar::SIN_VOZ {
                    return tx.send(Evento::SinIa).is_ok();
                }
                tx.send(Evento::Audio(turno, muletilla, dicha)).is_ok()
            },
        );
    }

    /// **Si la voz en la nube no es para esta cuenta** (lo dijo el servidor):
    /// la ventana lo dice un rato, una vez por motivo, y se oye con lo del PC.
    fn mirar_la_voz_en_la_nube(&mut self, ahora: u64) {
        use pindesk_voz::llamada::oido::SinNube;
        let n = self.oyendo.sin_nube.load(Ordering::SeqCst);
        if n != self.sin_nube_contado
            && let Some(m) = SinNube::de_numero(n)
        {
            self.sin_nube_contado = n;
            tracing::info!(
                ?m,
                "llamada con IA: la voz en la nube no es para esta cuenta"
            );
            let t = match m {
                SinNube::NoPermitida => &self.textos.voz_nube_no_permitida,
                SinNube::SoloPago => &self.textos.voz_nube_solo_pago,
                SinNube::CupoAgotado => &self.textos.voz_nube_cupo_agotado,
            };
            self.aviso_de_voz = Some((t.clone(), ahora + AVISO_DE_VOZ_MS));
        }
        if self
            .aviso_de_voz
            .as_ref()
            .is_some_and(|(_, hasta)| ahora >= *hasta)
        {
            self.aviso_de_voz = None;
        }
    }

    /// Lo que dice la ventana bajo el nombre, y lo ultimo que dijo la IA.
    pub fn que_hace(&self) -> Option<(&str, &str)> {
        if self.sin_ia {
            return None;
        }
        if let Some((aviso, _)) = &self.aviso_de_voz {
            return Some((aviso.as_str(), self.dicho.as_str()));
        }
        let estado = match self.estado {
            Estado::Conectando => &self.textos.conectando,
            Estado::Pensando => &self.textos.pensando,
            Estado::Hablando => &self.textos.hablando,
            Estado::Escuchando => &self.textos.escucho,
        };
        Some((estado.as_str(), self.dicho.as_str()))
    }

    /// **Los subtitulos del usuario** mientras la IA le escucha o piensa (las
    /// dos lineas, si cada una es definitiva, y la ficha del idioma); `None`
    /// mientras habla la IA o sin nada que ensenar.
    pub fn subtitulos(&self) -> Option<(Vec<(String, bool)>, Option<String>)> {
        if self.sin_ia
            || !matches!(self.estado, Estado::Escuchando | Estado::Pensando)
            || self.subtitulos.vacia()
        {
            return None;
        }
        Some((
            pindesk_voz::subtitulos::a_la_vista(&self.subtitulos),
            pindesk_voz::subtitulos::ficha(self.subtitulos.idioma.as_deref()),
        ))
    }

    /// Si ya no hay IA (no habia o se cayo): la llamada cuelga como antes.
    pub fn sin_ia(&self) -> bool {
        self.sin_ia
    }

    /// Si toca colgar (se despidio, se cayo, demasiado callado o largo).
    pub fn toca_colgar(&self) -> bool {
        self.colgar
    }

    /// El altavoz: lo que suene despues va por el (su eco se oye mas: el
    /// oido pide mas para cortarla).
    pub fn poner_altavoz(&mut self, si: bool) {
        self.altavoz = si;
    }

    /// **Silencia el microfono** (o lo vuelve a abrir): la IA no oye nada y,
    /// mientras tanto, no cuenta como que el usuario se quedo callado.
    pub fn silenciar(&mut self, si: bool) {
        self.oyendo.silenciado.store(si, Ordering::SeqCst);
    }

    pub fn silenciado(&self) -> bool {
        self.oyendo.silenciado.load(Ordering::SeqCst)
    }

    /// **Lo hablado hasta ahora**, turno a turno (`true`, del usuario): lo
    /// que ensena la barra con «Ver lo hablado». Vacio sin IA.
    pub fn hablado(&self) -> Vec<(bool, String)> {
        self.ia
            .as_ref()
            .map(|ia| {
                ia.conversacion()
                    .into_iter()
                    .map(|t| (t.del_usuario, t.texto))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// **Acabo el recado**: si la primera respuesta ya llego, se dice.
    pub fn recado_acabado(&mut self, ahora: u64) {
        if self.recado_acabado {
            return;
        }
        self.recado_acabado = true;
        self.empezo_ms = Some(ahora);
        for f in std::mem::take(&mut self.esperando) {
            self.decir(f);
        }
        if self.ia.is_some() && !self.oido_lanzado {
            self.lanzar_oido();
        }
        if self.estado == Estado::Conectando && self.ia.is_some() {
            self.estado = Estado::Pensando;
        }
    }

    fn decir(&mut self, frase: String) {
        self.eco.dicho(&frase, self.oyendo.ms());
        if !self.dicho.is_empty() {
            self.dicho.push(' ');
        }
        self.dicho.push_str(&frase);
        self.estado = Estado::Hablando;
        self.espera_desde = None;
        self.oyendo.hablando.store(true, Ordering::SeqCst);
        // El saludo no se corta.
        self.oyendo
            .interrumpible
            .store(self.cfg.interrumpir && self.turno > 1, Ordering::SeqCst);
        self.por_decir += 1;
        if let Some(v) = &self.voz_tx
            && v.send((self.turno, frase, false)).is_ok()
        {
            return;
        }
        self.por_decir -= 1;
    }

    /// **Una muletilla** («Vale.», «Mmm, a ver…»): suena sin contar como
    /// dicho, mientras piensa.
    fn decir_muletilla(&mut self, m: String, ahora: u64) {
        self.muletillas.sono(ahora as i64);
        self.eco.dicho(&m, self.oyendo.ms());
        if let Some(v) = &self.voz_tx {
            let _ = v.send((self.turno, m, true));
        }
    }

    fn rol(&self) -> Rol {
        if self.altavoz {
            Rol::Normal
        } else {
            Rol::Comunicaciones
        }
    }

    /// Apunta un hito del turno de ahora (si se esta midiendo uno).
    fn medir(&mut self, h: Hito) {
        let ms = self.oyendo.ms();
        if let Some(l) = &mut self.latencia {
            l.marcar(h, ms);
        }
    }

    /// **Empieza a medir un turno** con su texto ya oido: cuando callo y se
    /// cerro su frase (lo apunta el oido).
    fn medir_desde_el_texto(&mut self) {
        let (callo, cerrada) = self.oyendo.tomar_cierre();
        let mut l = LatenciaDeVoz::nueva();
        if let Some(c) = callo {
            l.marcar(Hito::Callo, c);
        }
        if let Some(c) = cerrada {
            l.marcar(Hito::Turno, c);
        }
        l.marcar(Hito::Texto, self.oyendo.ms());
        self.latencia = Some(l);
    }

    /// Ya sono: la linea del turno, al registro (`PinDeskLatencia`).
    fn contar_latencia(&mut self) {
        if let Some(l) = self.latencia.take() {
            tracing::info!(target: ETIQUETA, "llamada con IA: {}", l.linea());
        }
    }

    /// **Le toca a la IA**: contesta a lo dicho hasta ahora, frase a frase.
    fn turno_ia(&mut self) {
        self.lanzar_turno(None);
    }

    /// Lanza un turno; con `adelantada`, es la respuesta adelantada de esa
    /// pausa: lo que diga se guarda hasta saber si la frase acabo igual.
    fn lanzar_turno(&mut self, adelantada: Option<u32>) {
        let (Some(ia), Some(motor)) = (self.ia.clone(), self.motor.clone()) else {
            return;
        };
        if adelantada.is_none() {
            self.callar_voz();
        }
        self.turno += 1;
        let n = self.turno;
        self.retenidas.clear();
        self.fin_retenido = None;
        self.adelantada = adelantada.map(|id| (id, n));
        if adelantada.is_none() {
            self.por_decir = 0;
            self.respuesta_entera = false;
            self.dicho.clear();
            self.sonado.clear();
            self.estado = Estado::Pensando;
        }
        match adelantada {
            // Pedida en la pausa, antes del texto bueno: se mide desde ahi.
            Some(_) => {
                let mut l = LatenciaDeVoz::nueva();
                l.especulativo = true;
                self.latencia = Some(l);
            }
            None if self.latencia.is_none() => self.latencia = Some(LatenciaDeVoz::nueva()),
            None => {}
        }
        self.medir(Hito::Pedido);
        let tx = self.tx.clone();
        let hecho = std::thread::Builder::new()
            .name("llamada-ia-turno".into())
            .spawn(move || {
                let tx2 = tx.clone();
                let r = ia.contestar_con(
                    motor.as_ref(),
                    &mut || {},
                    &mut || {
                        let _ = tx2.send(Evento::Mirando(n));
                    },
                    &mut |f| {
                        let _ = tx.send(Evento::Frase(n, f.to_string()));
                    },
                );
                let _ = tx.send(Evento::Fin(n, r.map(|_| ()).map_err(|e| e.to_string())));
            });
        if let Err(e) = hecho {
            tracing::warn!(?e, "llamada con IA: no se pudo lanzar el turno");
            self.colgar = true;
        }
    }

    /// Su voz, a `v` (1: normal): mientras se decide si le hablan encima.
    fn volumen(&mut self, v: f64) {
        if let Some(s) = &self.sonando {
            s.poner_volumen(v);
            self.oyendo.referencia.volumen(self.oyendo.ms(), v);
        }
    }

    fn soltar_audio(&self, a: &Path) {
        if !hablar::es_de_la_cache(a, &self.raiz) {
            let _ = std::fs::remove_file(a);
        }
    }

    /// **Lo que el usuario llego a oir** de la respuesta de este turno: lo
    /// que sono entero y la parte de la frase que sonaba (por donde iba).
    fn lo_oido(&self) -> String {
        let mut s = self.sonado.clone();
        if let (Some((t, false)), Some(sal)) = (&self.sonando_texto, &self.sonando) {
            let dura = sal.duracion_ms();
            let fr = if dura > 0 {
                sal.posicion_ms() as f64 / dura as f64
            } else {
                0.0
            };
            let parte = pindesk_voz::llamada::habla::parte_dicha(t, fr);
            if !parte.is_empty() {
                if !s.is_empty() {
                    s.push(' ');
                }
                s.push_str(&parte);
            }
        }
        s
    }

    /// Lo que suena, fuera (y lo que faltaba por sonar de este turno).
    fn callar_voz(&mut self) {
        self.sonando = None;
        self.sonando_texto = None;
        self.oyendo.referencia.callada(self.oyendo.ms());
        for a in std::mem::take(&mut self.audios) {
            self.soltar_audio(&a.ruta);
        }
        self.oyendo.hablando.store(false, Ordering::SeqCst);
    }

    /// **Le hablaron encima**: fuera la voz, fuera lo que le faltaba por
    /// escribir, y a escuchar. En la conversacion queda lo que llego a oir.
    fn callar_ia(&mut self) {
        let oido = self.lo_oido();
        if let Some(ia) = &self.ia {
            ia.interrumpir_con(Some(&oido));
        }
        self.descartar_adelanto("le hablaron encima");
        self.turno += 1;
        self.callar_voz();
        self.por_decir = 0;
        self.estado = Estado::Escuchando;
    }

    /// Tras hablar: escuchar de cero, o colgar si se despidio o ya es larga.
    fn siguiente(&mut self, ahora: u64) {
        self.oyendo.hablando.store(false, Ordering::SeqCst);
        // Lo que se oyo mientras hablaba podia ser su voz: de cero.
        self.oyendo.epoca.fetch_add(1, Ordering::SeqCst);
        let larga = self
            .empezo_ms
            .is_some_and(|e| ahora.saturating_sub(e) > ll::MAXIMO_MS);
        if self.colgar_al_callar || larga || self.ia.as_ref().is_none_or(|ia| ia.terminada()) {
            self.colgar = true;
            return;
        }
        self.estado = Estado::Escuchando;
        self.escuchando_desde = ahora;
    }

    fn tomar_frase(&mut self, texto: &str, ahora: u64) {
        self.silencios = 0;
        self.espera_marca = None;
        self.escuchando_desde = ahora;
        self.ultimo_del_usuario = texto.to_string();
        self.muletillas.turno_nuevo();
        self.espera_desde = Some(ahora);
        if let Some(ia) = &self.ia {
            ia.oir(texto);
        }
        self.turno_ia();
    }

    /// Tira la respuesta adelantada que hubiera.
    fn descartar_adelanto(&mut self, porque: &'static str) {
        for a in self.adelanto.cancelar(porque) {
            self.aplicar(a, 0);
        }
    }

    /// **Lo que dice la respuesta adelantada** que hay que hacer.
    fn aplicar(&mut self, a: adelanto::Accion, ahora: u64) {
        self.aplicar_con(a, ahora, None);
    }

    /// Lo mismo, con **la version corregida** de la frase (la de la segunda
    /// pasada, Android 0.248): al soltar lo adelantado con el mismo sentido,
    /// es la que queda en la conversacion.
    fn aplicar_con(&mut self, a: adelanto::Accion, ahora: u64, corregida: Option<&str>) {
        match a {
            adelanto::Accion::Pedir { id, texto } => {
                if let Some(ia) = &self.ia {
                    ia.oir_adelantado(&texto);
                }
                tracing::debug!(id, "llamada con IA: respuesta adelantada");
                self.lanzar_turno(Some(id));
            }
            adelanto::Accion::Cancelar { id, porque } => {
                if self.adelantada.is_some_and(|(a, _)| a == id) {
                    tracing::debug!(id, porque, "llamada con IA: adelantada fuera");
                    if let Some(ia) = &self.ia {
                        ia.retirar();
                    }
                    self.adelantada = None;
                    self.retenidas.clear();
                    self.fin_retenido = None;
                    // Lo que llegue de ella, de un turno viejo.
                    self.turno += 1;
                }
            }
            adelanto::Accion::Soltar { id } => {
                let Some((a, n)) = self.adelantada.take() else {
                    return;
                };
                if a != id {
                    return;
                }
                tracing::debug!(id, "llamada con IA: adelantada, dicha");
                if let Some(ia) = &self.ia {
                    ia.confirmar_adelantado(corregida);
                }
                self.silencios = 0;
                self.espera_marca = None;
                self.muletillas.turno_nuevo();
                self.espera_desde = Some(ahora);
                self.por_decir = 0;
                self.respuesta_entera = false;
                self.dicho.clear();
                self.sonado.clear();
                self.estado = Estado::Pensando;
                for f in std::mem::take(&mut self.retenidas) {
                    self.decir(f);
                }
                if let Some(r) = self.fin_retenido.take() {
                    self.fin(n, r, ahora);
                }
            }
        }
    }

    /// **Una vuelta** del bucle de la llamada: lo que llego, la voz que
    /// suena y los tiempos. `ahora`: ms del reloj de la llamada.
    pub fn vuelta(&mut self, ahora: u64) {
        // Si suena su voz, para la hora del filtro del eco.
        let ms = self.oyendo.ms();
        match (self.sonando.is_some(), self.eco.sonando()) {
            (true, false) => self.eco.habla(ms),
            (false, true) => self.eco.calla(ms),
            _ => {}
        }
        let eventos: Vec<Evento> = self.rx.try_iter().collect();
        for ev in eventos {
            self.atender(ev, ahora);
        }
        self.mirar_la_voz_en_la_nube(ahora);
        if self.sin_ia || self.colgar {
            return;
        }
        // Silenciado no es quedarse callado: la IA no pregunta si sigue ahi.
        if self.silenciado() {
            self.escuchando_desde = ahora;
        }
        // Lo que suena: al acabar una frase, la siguiente.
        if self
            .sonando
            .as_ref()
            .is_some_and(|s| s.termino() || s.fallo())
        {
            self.sonando = None;
            self.oyendo.referencia.callada(self.oyendo.ms());
            if let Some((t, muletilla)) = self.sonando_texto.take()
                && !muletilla
            {
                if !self.sonado.is_empty() {
                    self.sonado.push(' ');
                }
                self.sonado.push_str(&t);
                self.por_decir = self.por_decir.saturating_sub(1);
            }
            // Una muletilla acabada mientras piensa: deja de tener la palabra.
            if self.estado != Estado::Hablando && self.audios.is_empty() {
                self.oyendo.hablando.store(false, Ordering::SeqCst);
            }
        }
        // **Lo que suena, a la hora del reproductor** (Android `63e74e77`):
        // la referencia del cancelador de eco empieza cuando de verdad
        // empezo a sonar, no cuando se pidio.
        if let Some(s) = &self.sonando {
            self.oyendo.referencia.reanclar_por_posicion(
                self.sonando_id,
                self.oyendo.ms(),
                s.posicion_ms(),
            );
        }
        if self.sonando.is_none()
            && let Some(a) = self.audios.pop_front()
        {
            match Salida::abrir_por(&a.ruta, self.rol(), false) {
                Ok(s) => {
                    let _ = s.tocar(1.0);
                    let id = self.oyendo.referencia.sonando(
                        self.oyendo.ms(),
                        a.sobre,
                        pindesk_voz::llamada::micro::VadDeEnergia::TRAMA_MS,
                    );
                    if let Some(pcm) = a.pcm {
                        self.oyendo.referencia.con_pcm(id, pcm, 16_000);
                    }
                    if !a.muletilla {
                        self.medir(Hito::Suena);
                        self.contar_latencia();
                    }
                    self.sonando_id = id;
                    self.sonando = Some(s);
                    self.sonando_texto = Some((a.texto, a.muletilla));
                    if a.muletilla {
                        self.oyendo.hablando.store(true, Ordering::SeqCst);
                    }
                }
                Err(e) => {
                    tracing::debug!(?e, "llamada con IA: una frase no sono");
                    if !a.muletilla {
                        self.por_decir = self.por_decir.saturating_sub(1);
                    }
                }
            }
            self.soltar_audio(&a.ruta);
        }
        if self.estado == Estado::Hablando
            && self.por_decir == 0
            && self.respuesta_entera
            && self.sonando.is_none()
        {
            self.siguiente(ahora);
        }
        // Tarda en contestar: una muletilla.
        if self.cfg.muletillas
            && self.estado == Estado::Pensando
            && self.sonando.is_none()
            && self.audios.is_empty()
            && let Some(d) = self.espera_desde
            && ahora.saturating_sub(d) >= Muletillas::ESPERA_MS as u64
        {
            let marca = self
                .ia
                .as_ref()
                .and_then(|ia| ia.marca_de_ahora())
                .map(marca_de);
            if let Some(m) =
                self.muletillas
                    .al_tardar(ahora as i64, marca, &self.ultimo_del_usuario)
            {
                self.decir_muletilla(m, ahora);
            }
            self.espera_desde = None;
        }
        // Tras ◐ u ○ y sin que siga: se le empuja.
        if self.estado == Estado::Escuchando
            && let Some((desde, ms, marca)) = self.espera_marca
            && ahora.saturating_sub(desde) > ms
        {
            self.espera_marca = None;
            if let Some(ia) = &self.ia {
                ia.no_siguio(marca);
            }
            self.escuchando_desde = ahora;
            self.turno_ia();
        }
        // Callado: la IA pregunta si sigue ahi; a la tercera, se despide.
        let espera = if self.silencios == 0 {
            ll::SILENCIO_MS
        } else {
            ll::SILENCIO_OTRA_MS
        };
        if self.estado == Estado::Escuchando
            && self.espera_marca.is_none()
            && ahora.saturating_sub(self.escuchando_desde) > espera
        {
            self.silencios += 1;
            self.escuchando_desde = ahora;
            if self.silencios >= 3 {
                self.colgar_al_callar = true;
                self.respuesta_entera = true;
                let t = self.textos.adios.clone();
                self.decir(t);
            } else {
                self.turno_ia();
            }
        }
    }

    /// Acabo la respuesta del turno `n`.
    fn fin(&mut self, n: u64, r: Result<(), String>, ahora: u64) {
        if n != self.turno {
            return;
        }
        // La adelantada aun no se sabe si vale: se guarda.
        if self.adelantada.is_some_and(|(_, t)| t == n) {
            let marca = self.ia.as_ref().map(|ia| ia.marca());
            if r.is_err() || marca.is_some_and(|m| m != Marca::Completa) {
                if let Some((id, _)) = self.adelantada {
                    for a in self.adelanto.descartada(id) {
                        self.aplicar(a, ahora);
                    }
                }
            } else {
                self.fin_retenido = Some(r);
            }
            return;
        }
        match r {
            Ok(()) => {
                self.respuesta_entera = true;
                let marca = self.ia.as_ref().map_or(Marca::Completa, |ia| ia.marca());
                if marca != Marca::Completa && self.recado_acabado {
                    // ◐ u ○: no contesta, se le sigue escuchando.
                    let ms = if marca == Marca::PideTiempo {
                        ll::ESPERA_TIEMPO_MS
                    } else {
                        ll::ESPERA_CORTADA_MS
                    };
                    self.espera_marca = Some((ahora, ms, marca));
                    self.espera_desde = None;
                    self.estado = Estado::Escuchando;
                    self.escuchando_desde = ahora;
                    return;
                }
                if self.por_decir == 0 && self.esperando.is_empty() && self.recado_acabado {
                    self.siguiente(ahora);
                }
            }
            Err(e) => {
                tracing::info!(%e, "llamada con IA: el turno fallo");
                self.respuesta_entera = true;
                // Sin conexion o sin cupo: si ya se hablo algo, se hace
                // igual al colgar.
                if self.ia.as_ref().is_some_and(|ia| ia.hablo()) {
                    self.colgar_al_callar = true;
                    let corte = self.textos.corte.clone();
                    self.decir(corte);
                } else if self.recado_acabado {
                    self.colgar = true;
                } else {
                    self.sin_ia = true;
                }
            }
        }
    }

    fn atender(&mut self, ev: Evento, ahora: u64) {
        match ev {
            Evento::SinIa => {
                self.sin_ia = true;
                self.oyendo.parar.store(true, Ordering::SeqCst);
            }
            Evento::Lista(ia, motor) => {
                self.ia = Some(ia);
                self.motor = Some(motor);
                if self.recado_acabado {
                    self.lanzar_oido();
                    self.estado = Estado::Pensando;
                }
            }
            Evento::Frase(n, f) if n == self.turno => {
                // La llamada recibe la respuesta ya en frases: lo primero del
                // modelo y el primer trozo llegan a la vez.
                self.medir(Hito::Token);
                self.medir(Hito::Trozo);
                if self.adelantada.is_some_and(|(_, t)| t == n) {
                    self.retenidas.push(f);
                } else if self.recado_acabado {
                    self.decir(f);
                } else {
                    self.esperando.push(f);
                }
            }
            Evento::Frase(..) => {}
            Evento::Fin(n, r) => self.fin(n, r, ahora),
            Evento::Mirando(n) => {
                if self.cfg.muletillas
                    && n == self.turno
                    && self.adelantada.is_none()
                    && self.sonando.is_none()
                    && self.audios.is_empty()
                {
                    // Si ya dijo «Déjame mirar.», no.
                    let ya = pindesk_voz::llamada::normalizar(&self.dicho).contains("mir");
                    if let Some(m) = self.muletillas.al_mirar(ahora as i64, ya) {
                        self.decir_muletilla(m, ahora);
                    }
                }
            }
            Evento::Audio(n, muletilla, dicha) => match dicha {
                Some(d) if n == self.turno && n != 0 => {
                    if !muletilla {
                        self.medir(Hito::Audio);
                    }
                    self.audios.push_back(PorSonar {
                        ruta: d.ruta,
                        sobre: d.sobre,
                        pcm: d.pcm,
                        texto: d.texto,
                        muletilla,
                    })
                }
                Some(d) => self.soltar_audio(&d.ruta),
                None if n == self.turno && !muletilla => {
                    self.por_decir = self.por_decir.saturating_sub(1);
                }
                None => {}
            },
            Evento::Voz => {
                if self.estado == Estado::Escuchando {
                    self.escuchando_desde = ahora;
                }
            }
            Evento::Adelanto(epoca, texto) => {
                if self.estado == Estado::Escuchando {
                    self.subtitulos.parcial(&texto);
                }
                if self.cfg.adelantar
                    && self.estado == Estado::Escuchando
                    && epoca == self.oyendo.epoca.load(Ordering::SeqCst)
                    && self.ia.is_some()
                {
                    for a in self.adelanto.pausa(&texto) {
                        self.aplicar(a, ahora);
                    }
                }
            }
            Evento::Sigue => {
                for a in self.adelanto.sigue() {
                    self.aplicar(a, ahora);
                }
            }
            Evento::Bajar => {
                if self.estado == Estado::Hablando || self.sonando.is_some() {
                    self.volumen(
                        pindesk_voz::llamada::interrumpir::DetectorDeInterrupcion::VOLUMEN_BAJADO,
                    );
                }
            }
            Evento::Reanudar => self.volumen(1.0),
            Evento::Interrumpe => {
                // Le hablan encima: fuera la voz y a escuchar (su frase
                // llegara entera, desde que empezo a hablar).
                if matches!(self.estado, Estado::Hablando | Estado::Pensando)
                    || self.sonando.is_some()
                {
                    tracing::info!("llamada con IA: interrumpida");
                    // Confirmado que le hablan encima: lo que se oiga desde
                    // ahi no es solo su eco.
                    self.eco.interrumpida(self.oyendo.ms());
                    self.callar_ia();
                    self.escuchando_desde = ahora;
                }
            }
            Evento::Oido(epoca, texto) => self.oido(epoca, &texto, ahora),
            Evento::SinOido(motivo) => {
                tracing::warn!(%motivo, "llamada con IA: no se puede oir");
                self.callar_ia();
                self.colgar_al_callar = true;
                self.respuesta_entera = true;
                let t = self.textos.sin_oido.clone();
                self.decir(t);
                self.oyendo.parar.store(true, Ordering::SeqCst);
            }
        }
    }

    /// **Una frase del usuario.**
    fn oido(&mut self, epoca: u64, texto: &str, ahora: u64) {
        let texto = texto.trim();
        if texto.is_empty() || self.colgar_al_callar {
            return;
        }
        // **¿Es su eco?** (Android `1ed2e144`): lo que dijo ella misma no es
        // el usuario; se tira, o se queda solo lo nuevo. Mientras habla ya lo
        // mira `es_interrupcion`.
        let inicio = self.oyendo.tomar_inicio();
        let limpio;
        let texto = if self.estado == Estado::Hablando {
            texto
        } else {
            let v = self.eco.filtrar(texto, inicio, self.oyendo.ms());
            // Empezo en la cola de su voz y vale por el texto (Android
            // `ce4d66f7`): que se vea en el registro que no se tiro.
            if let (Some(ms), Some(_)) = (v.tras_callar_ms, &v.texto) {
                tracing::info!(ms, porque = %v.porque, "llamada con IA: frase en la cola de su voz, vale por el texto");
            }
            match v.texto {
                Some(t) => {
                    if t != texto {
                        tracing::info!(porque = %v.porque, "llamada con IA: frase sin su eco");
                    }
                    limpio = t;
                    limpio.as_str()
                }
                None => {
                    tracing::info!(
                        descarte = self.eco.ultimo_descarte.as_deref().unwrap_or(""),
                        "llamada con IA: eco descartado"
                    );
                    return;
                }
            }
        };
        if texto.trim().is_empty() {
            return;
        }
        // Al subtitulo, con el idioma del texto.
        self.subtitulos.frase(texto);
        let idioma = pindesk_docs::idioma_del_texto::identificar(texto);
        self.subtitulos.poner_idioma(idioma.as_deref());
        // Desde aqui se mide el turno (lo adelantado ya tenia su pedido).
        match &mut self.latencia {
            Some(l) if l.especulativo && self.adelantada.is_some() => {
                let (callo, cerrada) = self.oyendo.tomar_cierre();
                let ms = self.oyendo.ms();
                if let Some(c) = callo {
                    l.marcar(Hito::Callo, c);
                }
                if let Some(c) = cerrada {
                    l.marcar(Hito::Turno, c);
                }
                l.marcar(Hito::Texto, ms);
            }
            _ => self.medir_desde_el_texto(),
        }
        // La respuesta adelantada: si acabo como se pidio, se suelta.
        if self.adelantada.is_some() {
            let acciones = self.adelanto.frase(texto);
            let soltada = acciones
                .iter()
                .any(|a| matches!(a, adelanto::Accion::Soltar { .. }));
            for a in acciones {
                self.aplicar_con(a, ahora, Some(texto));
            }
            if soltada {
                return;
            }
        } else {
            let _ = self.adelanto.frase(texto);
        }
        match self.estado {
            // Mientras habla solo llega lo de una interrupcion que aun no
            // la habia callado: si no es su eco, cuenta.
            Estado::Hablando => {
                if ll::es_interrupcion(texto, &self.dicho) && !ll::es_acuse(texto) {
                    self.callar_ia();
                    self.tomar_frase(texto, ahora);
                }
            }
            Estado::Escuchando => {
                if epoca == self.oyendo.epoca.load(Ordering::SeqCst) {
                    self.tomar_frase(texto, ahora);
                }
            }
            // Pensando: lo que se siga diciendo va junto, con la respuesta
            // de lo anterior cortada (sin nada dicho).
            Estado::Pensando => {
                if self.ia.is_some() && self.recado_acabado {
                    if let Some(ia) = &self.ia {
                        ia.interrumpir_con(Some(""));
                    }
                    self.callar_voz();
                    self.tomar_frase(texto, ahora);
                }
            }
            Estado::Conectando => {}
        }
    }

    /// **El oido**: el microfono, frases y texto, en dos hilos.
    fn lanzar_oido(&mut self) {
        if self.oido_lanzado {
            return;
        }
        self.oido_lanzado = true;
        let (ftx, frx) = channel::<oir::Trabajo>();
        let tx = self.tx.clone();
        let oyendo = Arc::clone(&self.oyendo);
        let cfg = self.cfg.clone();
        let raiz = self.raiz.clone();
        let hecho = std::thread::Builder::new()
            .name("llamada-ia-oido".into())
            .spawn(move || oir::oir(&tx, &oyendo, &ftx, &cfg, &raiz));
        if let Err(e) = hecho {
            let _ = self.tx.send(Evento::SinOido(e.to_string()));
            return;
        }
        let tx = self.tx.clone();
        let oyendo = Arc::clone(&self.oyendo);
        let ubicacion = self.ubicacion.clone();
        let idioma = self.idioma;
        let eleccion = self.cfg.eleccion;
        let par = self.cfg.par.clone();
        let hecho = std::thread::Builder::new()
            .name("llamada-ia-texto".into())
            .spawn(move || {
                oir::pasar_a_texto(&tx, &oyendo, &frx, &ubicacion, idioma, eleccion, par)
            });
        if let Err(e) = hecho {
            let _ = self.tx.send(Evento::SinOido(e.to_string()));
        }
    }

    /// **Al colgar** (Android `0add7e95`): se para todo y, **solo si se pidio
    /// algo**, va al chat «Asistente» un pedido con la lista de lo que hay que
    /// hacer, para el modelo fuerte. Con solo preguntas, nada. El modelo
    /// rapido dice que hay que hacer y que aprende de como le gustan las
    /// llamadas (`llamadas.md` de la memoria). Una vez; en su hilo.
    pub fn colgar(&mut self, ahora: u64) {
        self.oyendo.parar.store(true, Ordering::SeqCst);
        self.descartar_adelanto("colgó");
        self.callar_voz();
        self.voz_tx = None;
        if self.mandado {
            return;
        }
        self.mandado = true;
        let Some(ia) = self.ia.clone() else {
            return;
        };
        let segundos = self.empezo_ms.map_or(0, |e| ahora.saturating_sub(e) / 1000);
        let turnos: Vec<Dicho> = ia
            .conversacion()
            .into_iter()
            .map(|t| Dicho {
                del_usuario: t.del_usuario,
                texto: t.texto,
            })
            .collect();
        if !turnos.iter().any(|t| t.del_usuario) {
            return;
        }
        let fuerte = self.fuerte.lock().ok().and_then(|g| g.clone());
        let rapido = self.motor.clone();
        let nombre = self.nombre.clone();
        let raiz = self.raiz.clone();
        let hecho = std::thread::Builder::new()
            .name("llamada-ia-al-colgar".into())
            .spawn(move || hacer_al_colgar(&raiz, &nombre, segundos, &turnos, rapido, fuerte));
        if let Err(e) = hecho {
            tracing::warn!(?e, "llamada con IA: no se pudo lanzar lo de al colgar");
        }
    }
}

/// La marca de la llamada, para las muletillas.
fn marca_de(m: Marca) -> pindesk_voz::llamada::turnos::Marca {
    match m {
        Marca::Completa => pindesk_voz::llamada::turnos::Marca::Completa,
        Marca::Cortada => pindesk_voz::llamada::turnos::Marca::Cortada,
        Marca::PideTiempo => pindesk_voz::llamada::turnos::Marca::PideTiempo,
    }
}

/// **Lo que sabe de como le gustan las llamadas** (`llamadas.md` de la
/// memoria del asistente, que viaja a sus aparatos).
fn preferencias(raiz: &Path) -> Vec<String> {
    use pindesk_ia::memoria::Almacen;
    let Some(a) = crate::asistente::memoria::almacen_de(raiz) else {
        return Vec::new();
    };
    Preferencias::leer(a.leer(Preferencias::FICHERO).ok().flatten().as_deref())
}

/// **Lo de al colgar**, en su hilo: el analisis con el modelo rapido, lo
/// aprendido a la memoria y, si se pidio algo, el pedido al chat.
fn hacer_al_colgar(
    raiz: &Path,
    nombre: &str,
    segundos: u64,
    turnos: &[Dicho],
    rapido: Option<Arc<dyn Motor>>,
    fuerte: Option<Arc<dyn Motor>>,
) {
    use pindesk_ia::memoria::Almacen;
    let sabidas = preferencias(raiz);
    let analisis = rapido.and_then(|m| {
        let mut p = pindesk_ia::motor::Peticion::nueva(vec![
            pindesk_ia::motor::Mensaje::sistema(al_colgar::instrucciones_del_analisis(&sabidas)),
            pindesk_ia::motor::Mensaje::usuario(al_colgar::conversacion(turnos)),
        ]);
        p.max_tokens = 500;
        p.temperatura = 0.0;
        p.pensar = false;
        let r = m
            .completar(&p, &mut |_| pindesk_ia::motor::Seguir::Si)
            .map_err(|e| tracing::info!(%e, "llamada con IA: sin análisis al colgar"))
            .ok()?;
        al_colgar::leer_analisis(&r.texto)
    });
    // Lo que aprende de como le gustan las llamadas.
    if let Some(a) = &analisis
        && !a.preferencias.is_empty()
        && let Some(m) = crate::asistente::memoria::almacen_de(raiz)
    {
        let juntas = Preferencias::fusionar(&sabidas, &a.preferencias);
        if juntas != sabidas
            && let Err(e) = m.escribir(Preferencias::FICHERO, &Preferencias::texto(&juntas))
        {
            tracing::warn!(?e, "llamada con IA: no se pudo apuntar lo aprendido");
        }
    }
    // Solo lo pedido.
    let Some(acciones) = al_colgar::decidir(turnos, analisis.as_ref()) else {
        tracing::info!(segundos, "llamada con IA: solo preguntas; nada que hacer");
        return;
    };
    let texto = al_colgar::pedido(nombre, segundos, &acciones, turnos);
    let Some(app) = con_el_contexto(|c| DeLaApp {
        entorno: c.app.entorno.clone(),
        idioma: c.app.idioma,
        opciones: c.app.opciones,
    }) else {
        return;
    };
    tracing::info!(
        segundos,
        acciones = acciones.len(),
        "llamada con IA: lo pedido, al chat «Asistente»"
    );
    crate::automatizaciones::encargo::lanzar_con(
        app,
        Encargo {
            texto,
            ..Encargo::default()
        },
        fuerte,
    );
}

impl Drop for Conversacion {
    fn drop(&mut self) {
        self.oyendo.parar.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_grupo_de_una_llamada_lo_acepta_el_servidor() {
        let g = grupo_nuevo();
        assert!(g.starts_with("llamada-"));
        assert!((8..=80).contains(&g.len()));
        assert!(
            g.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b':')
        );
        assert_ne!(g, grupo_nuevo(), "uno por llamada");
    }

    #[test]
    fn la_hora_va_en_palabras_que_entiende_el_modelo() {
        let a = ahora_en_palabras();
        assert!(a.contains('-') && a.contains(':'), "{a}");
    }
}
