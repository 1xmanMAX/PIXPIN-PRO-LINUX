//! **El oido de la llamada con IA en el PC** (Android 0.209–0.216): el
//! microfono a frases con la oreja de `pindesk_voz::llamada::oido` (el
//! detector de voz con suelo adaptativo, Silero si esta bajado, las pausas
//! para Smart Turn y la interrupcion) y cada frase a texto con el
//! reconocedor que toca: Whisper o Vosk en el PC, el de Windows, o **el
//! servidor de PinDesk** (`/v1/voz-a-texto`, con la sesion de la cuenta y
//! solo si al contestar ha dicho que si).
//!
//! **Ingles y espanol a la vez** (Android `49ee1085`,
//! `pindesk_voz::llamada::dos_idiomas`): el servidor con los dos idiomas
//! (Whisper detecta), Whisper del PC con los dos y, sin el servidor, los
//! dos Vosk si estan bajados (vale el mas seguro). El de Windows oye en uno.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use pindesk_store::Idioma;
use pindesk_voz::llamada::adelanto::RespuestaAdelantada;
use pindesk_voz::llamada::dos_idiomas::{self, Par};
use pindesk_voz::llamada::interrumpir::{DetectorDeInterrupcion, EcoDelPc, Sensibilidad};
use pindesk_voz::llamada::oido::{
    self, EleccionDelOido, Nube, Oido, OidosDelPc, Oreja, Reconocedor, Texto,
};
use pindesk_voz::llamada::silero::{PuertaDeSilero, SileroOnnx};
use pindesk_voz::llamada::smart_turn::{self, ModeloDeTurno, SmartTurnOnnx};
use pindesk_voz::llamada::{modelos, turnos::FinDeTurno};

use super::{Evento, Oyendo};

/// Lo de Ajustes › Voz que usa la llamada (`[llamada]`).
#[derive(Debug, Clone)]
pub struct Config {
    pub eleccion: EleccionDelOido,
    pub voz: pindesk_voz::llamada::habla::VozElegida,
    pub interrumpir: bool,
    pub sensibilidad: u8,
    pub turnos_listos: bool,
    pub adelantar: bool,
    pub muletillas: bool,
    /// Los idiomas con que se oye: el de la app y, con `[llamada]
    /// dos_idiomas`, el segundo de `[voz]` (o el ingles).
    pub par: Par,
    /// **La voz en la nube de alta precision** (`[agente] voz_en_vivo`,
    /// Android `deccefb7`): Soniox con la clave del usuario, si la hay.
    pub en_vivo: bool,
}

/// Lo que se le pide al hilo de pasar a texto.
pub enum Trabajo {
    /// Una frase acabada, oida en la `epoca`.
    Frase(u64, Vec<i16>),
    /// **Una pausa a media frase**: su texto, para adelantar la respuesta
    /// (solo con el reconocedor del PC: no gasta el cupo del servidor).
    Pausa(u64, Vec<i16>),
}

impl Config {
    pub fn de(aj: &pindesk_store::Ajustes, idioma: Idioma) -> Config {
        let a = &aj.llamada;
        Config {
            eleccion: EleccionDelOido::de(&a.oido),
            voz: pindesk_voz::llamada::habla::VozElegida::de(&a.voz),
            interrumpir: a.interrumpir,
            sensibilidad: a.sensibilidad,
            turnos_listos: a.turnos_listos,
            adelantar: a.adelantar,
            muletillas: a.muletillas,
            par: dos_idiomas::par(
                a.dos_idiomas,
                crate::voz::idioma_de_voz(idioma),
                &aj.voz.segundo_idioma,
            ),
            en_vivo: aj.agente.voz_en_vivo,
        }
    }
}

/// **Prepara la voz en la nube de alta precision** (Android `deccefb7` y
/// `b975f747`): con el ajuste encendido y la clave de Soniox del usuario, la
/// sesion de streaming que oye lo limpio del microfono y da cada frase. Sin
/// clave o apagada, nada: se oye como siempre.
pub(super) fn preparar_en_vivo(oyendo: &Oyendo, cfg: &Config) {
    if !cfg.en_vivo {
        tracing::info!("voz en la nube de alta precision: apagada en Ajustes");
        return;
    }
    let Some(clave) = crate::clave_de_soniox::leer() else {
        tracing::info!("voz en la nube de alta precision: sin clave de Soniox (Ajustes › Agente)");
        return;
    };
    let opciones = pindesk_voz::soniox::protocolo::Opciones {
        idiomas: cfg.par.todos().into_iter().map(str::to_string).collect(),
        ..Default::default()
    };
    let e = pindesk_voz::soniox::EnStreaming::nueva(
        Box::new(pindesk_voz::soniox::Soniox::con_clave(&clave)),
        opciones,
    );
    if oyendo
        .en_vivo
        .set(Arc::new(std::sync::Mutex::new(e)))
        .is_ok()
    {
        tracing::info!("voz en la nube de alta precision: Soniox, con la clave de este PC");
    }
}

// ------------------------------------------------------------ lo que hay

fn con_whisper(raiz: &Path, idioma: Idioma) -> bool {
    let exe = pindesk_shell::entorno::directorio_del_ejecutable().ok();
    pindesk_voz::whisper_posible(raiz, exe.as_deref(), crate::voz::idioma_de_voz(idioma))
        && pindesk_voz::whisper::modelo_listo(raiz)
}

fn vosk_bajado(raiz: &Path, idioma: Idioma) -> Option<(PathBuf, PathBuf)> {
    vosk_bajado_en(raiz, crate::voz::idioma_de_voz(idioma))
}

fn vosk_bajado_en(raiz: &Path, codigo: &str) -> Option<(PathBuf, PathBuf)> {
    if !pindesk_voz::vosk_instalar::listo(raiz, codigo) {
        return None;
    }
    Some((
        pindesk_voz::idiomas::buscar_motor(raiz, None)?,
        pindesk_voz::idiomas::buscar_modelo(raiz, codigo)?,
    ))
}

/// **Lo que hay en este PC para oir**, con lo que dijo el servidor.
pub fn oidos(raiz: &Path, idioma: Idioma, servidor: u8) -> OidosDelPc {
    OidosDelPc {
        whisper: con_whisper(raiz, idioma),
        vosk: vosk_bajado(raiz, idioma).is_some(),
        windows: crate::voz::windows_sabe(idioma),
        servidor: pindesk_cuenta::voz_a_texto::hay_sesion() && servidor != SERVIDOR_NO,
        servidor_confirmado: servidor == SERVIDOR_SI,
    }
}

/// Si hay con que pasar lo oido a texto (ya o con el servidor).
pub fn puede_oir(u: &pindesk_store::Ubicacion, idioma: Idioma) -> bool {
    let o = oidos(u.raiz(), idioma, SERVIDOR_SIN_SABER);
    o.whisper || o.vosk || o.windows || o.servidor
}

pub const SERVIDOR_SIN_SABER: u8 = 0;
pub const SERVIDOR_SI: u8 = 1;
pub const SERVIDOR_NO: u8 = 2;

/// **Pregunta al servidor si oye** (`GET /v1/voz-a-texto`, sin gastar
/// nada), en su hilo: lo que diga va a `oyendo.servidor`.
pub(super) fn preguntar_al_servidor(oyendo: Arc<Oyendo>) {
    if !pindesk_cuenta::voz_a_texto::hay_sesion() {
        oyendo.servidor.store(SERVIDOR_NO, Ordering::SeqCst);
        return;
    }
    let hecho = std::thread::Builder::new()
        .name("llamada-ia-servidor".into())
        .spawn(move || {
            let r = pindesk_cuenta::voz_a_texto::estado();
            let estado = r.as_deref().ok().and_then(oido::leer_estado);
            let si = estado.as_ref().is_some_and(|e| e.vale());
            match (&r, &estado) {
                (Ok(_), Some(e)) => tracing::info!(
                    si,
                    permitida = e.permitida,
                    modelo = e.modelo.as_deref().unwrap_or("-"),
                    modo = e.modo.as_deref().unwrap_or("-"),
                    "llamada con IA: el servidor dice si oye"
                ),
                (Ok(_), None) => tracing::info!("llamada con IA: el servidor no dice si oye"),
                (Err(e), _) => tracing::info!(%e, "llamada con IA: el servidor no dice si oye"),
            }
            // **Sin la voz en la nube por su plan o su cupo** (el servidor,
            // Android `03173ea3`): se le dira una vez; se oye con lo del PC.
            if let Some(m) = estado.as_ref().and_then(oido::EstadoDelServidor::sin_nube) {
                oyendo.sin_nube.store(m.numero(), Ordering::SeqCst);
            }
            oyendo
                .servidor
                .store(if si { SERVIDOR_SI } else { SERVIDOR_NO }, Ordering::SeqCst);
        });
    if hecho.is_err() {
        tracing::warn!("llamada con IA: no se pudo preguntar al servidor");
    }
}

// ------------------------------------------------------------ el eco aprendido

fn ruta_del_eco(raiz: &Path) -> PathBuf {
    modelos::carpeta(raiz).join("eco.txt")
}

/// Lo aprendido del eco de su voz en este PC (en otras llamadas).
pub fn eco_guardado(raiz: &Path) -> EcoDelPc {
    let t = std::fs::read_to_string(ruta_del_eco(raiz)).unwrap_or_default();
    let mut p = t
        .split_whitespace()
        .map(|x| x.parse::<f64>().ok().filter(|v| *v > 0.0));
    EcoDelPc {
        acople: p.next().flatten(),
        techo: p.next().flatten(),
    }
}

fn guardar_eco(raiz: &Path, ahora: EcoDelPc) {
    if ahora.acople.is_none() && ahora.techo.is_none() {
        return;
    }
    let e = eco_guardado(raiz).con(ahora);
    let n = |x: Option<f64>| x.map_or("0".to_string(), |v| format!("{v}"));
    let _ = std::fs::create_dir_all(modelos::carpeta(raiz));
    let _ = std::fs::write(
        ruta_del_eco(raiz),
        format!("{} {}\n", n(e.acople), n(e.techo)),
    );
}

// ------------------------------------------------------------ los modelos de los turnos

static BAJANDO_TURNOS: AtomicBool = AtomicBool::new(false);

/// **Baja Silero y Smart Turn** si faltan (11 MB, en su hilo; una vez).
pub fn bajar_turnos(raiz: PathBuf, avisar: Option<Arc<dyn Fn(f32) + Send + Sync>>) {
    if modelos::listos(&raiz) || BAJANDO_TURNOS.swap(true, Ordering::SeqCst) {
        return;
    }
    let hecho = std::thread::Builder::new()
        .name("bajar-turnos".into())
        .spawn(move || {
            pindesk_shell::prioridad::hilo_por_debajo_de_lo_normal();
            let parar = AtomicBool::new(false);
            let r = modelos::asegurar(
                &raiz,
                &mut |a| {
                    if let Some(f) = &avisar {
                        f(a);
                    }
                },
                &parar,
            );
            match r {
                Ok(()) => tracing::info!("Silero y Smart Turn bajados"),
                Err(e) => tracing::warn!(%e, "no se pudieron bajar Silero y Smart Turn"),
            }
            BAJANDO_TURNOS.store(false, Ordering::SeqCst);
            if let Some(f) = &avisar {
                f(if modelos::listos(&raiz) { 1.0 } else { -1.0 });
            }
        });
    if hecho.is_err() {
        BAJANDO_TURNOS.store(false, Ordering::SeqCst);
    }
}

pub fn bajando_turnos() -> bool {
    BAJANDO_TURNOS.load(Ordering::SeqCst)
}

fn runtime(raiz: &Path) -> Option<&'static pindesk_voz::ort::Runtime> {
    let exe = pindesk_shell::entorno::directorio_del_ejecutable().ok();
    pindesk_voz::ort::Runtime::del_proceso(raiz, exe.as_deref())
        .map_err(|e| tracing::info!(%e, "llamada con IA: sin ONNX Runtime para Silero"))
        .ok()
}

fn cargar_silero(raiz: &Path) -> Option<PuertaDeSilero> {
    let ruta = modelos::archivo(raiz, &modelos::SILERO)?;
    let rt = runtime(raiz)?;
    match SileroOnnx::abrir(rt, &ruta) {
        Ok(s) => Some(PuertaDeSilero::nueva(Box::new(s))),
        Err(e) => {
            tracing::warn!(%e, "llamada con IA: Silero no carga; solo lo que suena");
            None
        }
    }
}

/// **El juez de Smart Turn**, en su hilo: se le da (pausa, audio) y
/// contesta (pausa, probabilidad, si es lento en este PC).
type Juez = (Sender<(u32, Vec<i16>)>, Receiver<(u32, Option<f32>, bool)>);

fn lanzar_juez(raiz: &Path) -> Option<Juez> {
    let ruta = modelos::archivo(raiz, &modelos::SMART_TURN)?;
    let rt = runtime(raiz)?;
    let (ptx, prx) = channel::<(u32, Vec<i16>)>();
    let (rtx, rrx) = channel();
    std::thread::Builder::new()
        .name("llamada-ia-juez".into())
        .spawn(move || {
            let mut modelo = match SmartTurnOnnx::abrir(rt, &ruta) {
                Ok(m) => m,
                Err(e) => {
                    tracing::warn!(%e, "llamada con IA: Smart Turn no carga");
                    return;
                }
            };
            let mut tiempos: Vec<u128> = Vec::new();
            let mut fallos = 0;
            while let Ok(mut pedido) = prx.recv() {
                // Si llegaron mas mientras pensaba, solo el ultimo.
                while let Ok(otro) = prx.try_recv() {
                    pedido = otro;
                }
                let t0 = Instant::now();
                let c = smart_turn::caracteristicas(&smart_turn::ultimos_8s(&pedido.1));
                let p = modelo.probabilidad(&c);
                let ms = t0.elapsed().as_millis();
                tiempos.push(ms);
                if tiempos.len() > 5 {
                    tiempos.remove(0);
                }
                let mut orden = tiempos.clone();
                orden.sort_unstable();
                let lento = orden[orden.len() / 2] > smart_turn::DecisionDeTurno::LENTO_MS as u128;
                let p = match p {
                    Ok(p) => {
                        fallos = 0;
                        Some(p)
                    }
                    Err(e) => {
                        fallos += 1;
                        tracing::debug!(%e, "Smart Turn fallo");
                        None
                    }
                };
                tracing::debug!(?p, ms, "Smart Turn");
                if rtx.send((pedido.0, p, lento)).is_err() || fallos >= 3 {
                    break;
                }
            }
        })
        .ok()?;
    Some((ptx, rrx))
}

// ------------------------------------------------------------ el microfono

/// Mono: la media de los canales.
fn a_mono(m: &[i16], canales: u16) -> Vec<i16> {
    let c = usize::from(canales.max(1));
    if c == 1 {
        return m.to_vec();
    }
    m.chunks(c)
        .map(|x| (x.iter().map(|v| i32::from(*v)).sum::<i32>() / c as i32) as i16)
        .collect()
}

/// **El microfono a frases**, con la oreja. Lo grabado no se guarda.
pub(super) fn oir(
    tx: &Sender<Evento>,
    oyendo: &Arc<Oyendo>,
    frases: &Sender<Trabajo>,
    cfg: &Config,
    raiz: &Path,
) {
    let destino = std::env::temp_dir().join(format!("pindesk-llamada-{}.m4a", std::process::id()));
    let (sus, receptor) = pindesk_motor_audio::pcm::suscripcion(256);
    let grabadora = match pindesk_audio::Grabadora::empezar_con_pcm(
        &destino,
        pindesk_audio::Fuentes::MICROFONO,
        vec![sus],
    ) {
        Ok(g) => g,
        Err(e) => {
            let _ = tx.send(Evento::SinOido(e.to_string()));
            return;
        }
    };
    let silero = if cfg.turnos_listos {
        cargar_silero(raiz)
    } else {
        None
    };
    let detector = cfg.interrumpir.then(|| {
        // En el PC no hay cancelador de eco en el microfono.
        DetectorDeInterrupcion::nuevo(
            Sensibilidad::de_indice(cfg.sensibilidad),
            eco_guardado(raiz),
            false,
            true,
        )
    });
    tracing::info!(
        silero = silero.is_some(),
        interrumpir = detector.is_some(),
        "llamada con IA: oyendo"
    );
    // **El cancelador de eco propio** (Android `45d9962e`; el de
    // `librerias/eco-de-voz` desde `63e74e77`): lo que suena (su PCM, que da
    // `hablar`) se resta del microfono antes de todo, y con el aprendido lo
    // que queda decide si le hablan encima.
    let mut oreja = Oreja::nueva(silero, detector, Some(Arc::clone(&oyendo.referencia)))
        .con_eco(pindesk_voz::llamada::eco::EcoEnElMicro::nuevo(
            Arc::clone(&oyendo.referencia),
            16_000,
        ))
        .con_voz_tras_el_eco(Default::default())
        .con_pcm_limpio({
            let o = Arc::clone(oyendo);
            Box::new(move |p| o.dar_en_vivo(p))
        });
    // **El fin de frase que aprende** (`FinDeTurno`): sube si se le corta
    // pronto, baja con cada turno que sale bien.
    let mut fin = FinDeTurno::default();
    oreja.poner_base(fin.espera(None));
    let mut ia_antes = false;
    let mut ia_empezo: Option<i64> = None;
    let mut ultimo_cierre: Option<i64> = None;
    let mut cortada_en_este_turno = false;
    let juez = if cfg.turnos_listos {
        lanzar_juez(raiz)
    } else {
        None
    };
    let mut epoca_de_la_frase = oyendo.epoca.load(Ordering::SeqCst);
    let mut mudo_dicho = false;
    while !oyendo.parar.load(Ordering::SeqCst) {
        match receptor.recibir_hasta(Duration::from_millis(200)) {
            Ok(b) => {
                let mono = a_mono(&b.muestras, b.canales);
                let mut pcm = pindesk_voz::en_vivo::a_16k(&mono, b.muestreo);
                // Silenciado desde la barra: la oreja oye silencio.
                if oyendo.silenciado.load(Ordering::SeqCst) {
                    pcm.fill(0);
                }
                receptor.devolver(b);
                if let Some((_, r)) = &juez {
                    while let Ok((id, p, lento)) = r.try_recv() {
                        oreja.turno(id, p, lento);
                    }
                }
                let ahora = oyendo.ms();
                let ia = oyendo.hablando.load(Ordering::SeqCst);
                if ia && !ia_antes {
                    ia_empezo = Some(ahora);
                    cortada_en_este_turno = false;
                } else if !ia && ia_antes && !cortada_en_este_turno {
                    fin.turno_limpio();
                    oreja.poner_base(fin.espera(None));
                }
                ia_antes = ia;
                let eventos =
                    oreja.trozo(&pcm, ahora, ia, oyendo.interrumpible.load(Ordering::SeqCst));
                for o in eventos {
                    match o {
                        Oido::Empieza => {
                            epoca_de_la_frase = oyendo.epoca.load(Ordering::SeqCst);
                            oyendo.inicio_frase.store(ahora, Ordering::SeqCst);
                            // Siguio hablando tras cerrarse su frase sin que
                            // la IA dijera nada: tendria que haber esperado.
                            if let Some(c) = ultimo_cierre
                                && ia_empezo.is_none_or(|e| e < c)
                            {
                                fin.pausa(ahora - c);
                                oreja.poner_base(fin.espera(None));
                            }
                            let _ = tx.send(Evento::Voz);
                        }
                        Oido::Pausa { id, audio } => {
                            if let Some((p, _)) = &juez {
                                let _ = p.send((id, audio.clone()));
                            }
                            let voz_ms = audio.len() as i64 / 16;
                            if cfg.adelantar && voz_ms <= RespuestaAdelantada::MAXIMO_DE_VOZ_MS {
                                let _ = frases.send(Trabajo::Pausa(epoca_de_la_frase, audio));
                            }
                        }
                        Oido::Sigue => {
                            let _ = tx.send(Evento::Sigue);
                        }
                        Oido::Frase { audio, cierre, .. } => {
                            tracing::debug!(
                                cierre = cierre.rotulo(),
                                ms = audio.len() / 16,
                                "llamada con IA: frase"
                            );
                            ultimo_cierre = Some(ahora);
                            oyendo.frase_cerrada(ahora, oreja.base_ms);
                            if frases
                                .send(Trabajo::Frase(epoca_de_la_frase, audio))
                                .is_err()
                            {
                                break;
                            }
                        }
                        Oido::Ruido => {}
                        Oido::Bajar => {
                            let _ = tx.send(Evento::Bajar);
                        }
                        Oido::Reanudar => {
                            let _ = tx.send(Evento::Reanudar);
                        }
                        Oido::Interrumpe(i) => {
                            tracing::info!(
                                voz_ms = i.voz_ms,
                                desde_ms = i.desde_ms,
                                "llamada con IA: le hablan encima"
                            );
                            cortada_en_este_turno = true;
                            if let (Some(e), Some(c)) = (ia_empezo, ultimo_cierre)
                                && e >= c
                            {
                                fin.interrumpio_pronto(e - c, ahora - e, "");
                                oreja.poner_base(fin.espera(None));
                            }
                            epoca_de_la_frase = oyendo.epoca.load(Ordering::SeqCst);
                            let _ = tx.send(Evento::Interrumpe);
                        }
                        Oido::Eco(e) => guardar_eco(raiz, e),
                        Oido::Mudo => {
                            if !mudo_dicho {
                                mudo_dicho = true;
                                tracing::warn!("llamada con IA: el microfono da silencio digital");
                            }
                        }
                    }
                }
            }
            Err(pindesk_audio::SinBloque::Vacio) => {}
            Err(pindesk_audio::SinBloque::Cerrado) => break,
        }
    }
    if let Some(s) = oreja.silero() {
        tracing::info!(%s, ruido = oreja.ruido(), "llamada con IA: al colgar");
    }
    grabadora.cancelar();
}

// ------------------------------------------------------------ a texto

/// Un reconocedor del PC, cargado.
enum Local {
    Whisper(Box<pindesk_voz::whisper::Whisper>),
    /// El del primer idioma y, con dos y su modelo bajado, el del segundo.
    Vosk(
        pindesk_voz::vosk_vivo::ModeloVosk,
        Option<pindesk_voz::vosk_vivo::ModeloVosk>,
    ),
    Windows(pindesk_voz::sapi::DeFrases),
}

fn cargar(r: Reconocedor, raiz: &Path, idioma: Idioma, par: &Par) -> Option<Local> {
    let codigo = crate::voz::idioma_de_voz(idioma);
    match r {
        Reconocedor::Whisper => {
            let exe = pindesk_shell::entorno::directorio_del_ejecutable().ok();
            pindesk_voz::whisper::Whisper::cargar(raiz, exe.as_deref())
                .map_err(|e| tracing::warn!(?e, "llamada con IA: Whisper no carga"))
                .ok()
                .map(|w| Local::Whisper(Box::new(w)))
        }
        Reconocedor::Vosk => {
            let (dll, modelo) = vosk_bajado(raiz, idioma)?;
            let vosk = pindesk_voz::vosk_vivo::Vosk::cargar(&dll)
                .map_err(|e| tracing::warn!(?e, "llamada con IA: Vosk no carga"))
                .ok()?;
            let primero = pindesk_voz::vosk_vivo::ModeloVosk::cargar(&vosk, &modelo)
                .map_err(|e| tracing::warn!(?e, "llamada con IA: el modelo de Vosk no carga"))
                .ok()?;
            // **El del segundo idioma**, si esta bajado: oye con el primero
            // cuando no va el servidor (vale el mas seguro).
            let segundo = par
                .segundo
                .as_deref()
                .and_then(|s| vosk_bajado_en(raiz, s))
                .and_then(|(_, m)| {
                    pindesk_voz::vosk_vivo::ModeloVosk::cargar(&vosk, &m)
                        .map_err(|e| tracing::info!(?e, "Vosk del segundo idioma: no carga"))
                        .ok()
                });
            tracing::info!(
                segundo = segundo.is_some(),
                "llamada con IA: Vosk del segundo idioma"
            );
            Some(Local::Vosk(primero, segundo))
        }
        Reconocedor::Windows => Some(Local::Windows(pindesk_voz::sapi::DeFrases::nuevo(codigo))),
        Reconocedor::Servidor => None,
    }
}

/// Lo que saca un Vosk de una frase, con lo seguro que esta.
fn vosk_de_la_frase(
    m: &pindesk_voz::vosk_vivo::ModeloVosk,
    muestras: &[i16],
) -> dos_idiomas::DeVosk {
    use pindesk_voz::vosk_vivo::Reconocedor as _;
    let Ok(mut r) = m.reconocedor() else {
        return dos_idiomas::leer_vosk(&[]);
    };
    let mut partes = Vec::new();
    for t in muestras.chunks(1_600) {
        if r.comer(t) {
            partes.push(r.resultado());
        }
    }
    partes.push(r.acabar());
    dos_idiomas::leer_vosk(&partes)
}

/// `dos`: si se oye en los dos idiomas (sin el servidor; con el, el texto
/// bueno es el suyo y el segundo Vosk seria gastar). En `idioma`, **el
/// idioma que se oyo** (Android `17eb6e82`), si se sabe.
fn texto_local(
    l: &mut Local,
    muestras: &[i16],
    par: &Par,
    dos: bool,
    idioma: &mut Option<String>,
) -> String {
    let codigo = par.primero.as_str();
    let parar = AtomicBool::new(false);
    match l {
        Local::Whisper(w) => {
            // Un trabajo gordo a la vez en un equipo justo de memoria.
            let _turno = crate::turno_pesado::tomar("llamada con IA");
            let idiomas = if dos {
                par.para_whisper()
            } else {
                pindesk_voz::Idiomas::uno(codigo)
            };
            w.transcribir_pcm_con(muestras, &idiomas, &mut |_| {}, &parar)
                .map(|t| {
                    t.segmentos
                        .iter()
                        .map(|s| s.texto.trim())
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default()
        }
        Local::Vosk(m, segundo) => {
            let a = vosk_de_la_frase(m, muestras);
            match segundo.as_ref().filter(|_| dos) {
                Some(s) => {
                    let b = vosk_de_la_frase(s, muestras);
                    let r = dos_idiomas::elegir_vosk(a.clone(), b);
                    *idioma = if r != a {
                        tracing::debug!("voz: valio el Vosk del segundo idioma");
                        par.segundo.clone()
                    } else {
                        Some(par.primero.clone())
                    };
                    r.texto
                }
                None => {
                    *idioma = Some(par.primero.clone());
                    a.texto
                }
            }
        }
        Local::Windows(r) => r.pasar(muestras, &parar).unwrap_or_default(),
    }
}

/// La frase al servidor, en su hilo; lo que conteste llega por `tx`. Si dice
/// que la voz en la nube no es para esta cuenta (su plan, solo de pago o sin
/// cupo), va tambien a `sin_nube` ([`oido::SinNube::numero`]).
fn al_servidor(
    muestras: &[i16],
    par: &Par,
    pista: Option<String>,
    tx: Sender<Nube>,
    sin_nube: Arc<AtomicU8>,
) {
    let wav = oido::wav_16k(&muestras[..muestras.len().min(16_000 * oido::MAXIMO_POR_FRASE_S)]);
    let codigo = par.primero.clone();
    let idiomas: Vec<String> = par.todos().into_iter().map(str::to_string).collect();
    let hecho = std::thread::Builder::new()
        .name("llamada-ia-voz-a-texto".into())
        .spawn(move || {
            use pindesk_cuenta::voz_a_texto::{Fallo, transcribir_en};
            let idiomas: Vec<&str> = idiomas.iter().map(String::as_str).collect();
            let n = match transcribir_en(&wav, &codigo, pista.as_deref(), &idiomas) {
                Ok(j) => match oido::leer_texto(&j) {
                    Some(t) => Nube::Llego(t),
                    None => Nube::Fallo {
                        motivo: "respuesta sin texto".into(),
                        definitivo: false,
                    },
                },
                Err(Fallo::Servidor { codigo, cuerpo }) => {
                    if let Some(m) = oido::SinNube::de_respuesta(&cuerpo) {
                        sin_nube.store(m.numero(), Ordering::SeqCst);
                    }
                    Nube::Fallo {
                        definitivo: oido::fallo_definitivo(codigo, &cuerpo),
                        motivo: format!("{codigo}"),
                    }
                }
                Err(e) => Nube::Fallo {
                    motivo: e.to_string(),
                    definitivo: matches!(e, Fallo::SinSesion),
                },
            };
            let _ = tx.send(n);
        });
    if hecho.is_err() {
        tracing::warn!("llamada con IA: no se pudo mandar la frase al servidor");
    }
}

/// **Qwen3-ASR para afinar cada frase** (gama alta del motor de voz unico,
/// Android `6110c57e` y `45d9962e`): cargado una vez en el hilo que pasa a
/// texto, con el contexto de la pista y lo que va aprendiendo de lo que tarda.
struct Fino {
    qwen3: pindesk_voz::qwen3::motor::Qwen3,
    contexto: Vec<i64>,
    ritmo: pindesk_voz::motor_unico::RitmoDelOidoFino,
    /// Fallo o lento: lo que queda de sesion, sin el.
    fuera: bool,
}

/// El contexto de Qwen3-ASR para esta pista (los nombres de la pantalla y
/// los terminos de la app).
fn contexto_de(q: &pindesk_voz::qwen3::motor::Qwen3, pista: Option<&str>) -> Vec<i64> {
    let texto = pindesk_voz::qwen3::guion::contexto(
        pista,
        &pindesk_voz::terminos::terminos(),
        pindesk_voz::qwen3::guion::MAX_CONTEXTO,
    );
    q.codificar_contexto(&texto)
}

/// Qwen3-ASR, si toca afinar con el (gama alta y bajado).
fn cargar_fino(raiz: &Path) -> Option<Fino> {
    use pindesk_voz::motor_unico::Afinado;
    if crate::motor_de_voz::afinado(raiz, false) != Afinado::Qwen3 {
        return None;
    }
    let exe = pindesk_shell::entorno::directorio_del_ejecutable().ok();
    let t = Instant::now();
    match pindesk_voz::qwen3::motor::Qwen3::cargar(
        raiz,
        exe.as_deref(),
        pindesk_voz::qwen3::motor::reparto_de_este_equipo(),
    ) {
        Ok(q) => {
            tracing::info!(
                ms = t.elapsed().as_millis() as u64,
                "voz: Qwen3-ASR cargado para afinar cada frase"
            );
            let contexto = contexto_de(&q, None);
            Some(Fino {
                qwen3: q,
                contexto,
                ritmo: Default::default(),
                fuera: false,
            })
        }
        Err(e) => {
            tracing::warn!(%e, "voz: Qwen3-ASR no carga; se afina como en gama baja");
            None
        }
    }
}

/// **Lo que pasa frases a texto**: el reconocedor del PC que toca (cargado
/// una vez) y el servidor a la vez si ha dicho que si (su texto si llega en
/// 1,5 s). Lo usan la llamada y la barra del agente.
///
/// **El motor de voz unico** (Android `45d9962e`): en automatico oye con
/// Vosk si esta; en gama alta cada frase cerrada se afina con Qwen3-ASR en
/// el PC (con la pista como contexto, 2,6 s de plazo) y el servidor solo si
/// Qwen3-ASR queda fuera; en gama baja, con el servidor. El texto final pasa
/// por los terminos de la app (`pindesk_voz::terminos`).
pub struct Transcriptor {
    local: Option<Local>,
    cual: Option<Reconocedor>,
    base: OidosDelPc,
    eleccion: EleccionDelOido,
    /// Los idiomas con que se oye (uno, o dos a la vez).
    par: Par,
    servidor_fuera: bool,
    /// **La pista de vocabulario** para el servidor (la pildora del agente:
    /// sus chats, lo abierto, «Canvas», «Revit»…).
    pista: Option<String>,
    /// Donde se apunta por que la nube no es para esta cuenta
    /// ([`oido::SinNube::numero`]; 0, nada): el de [`Oyendo`] si se da
    /// ([`Transcriptor::avisar_en`]).
    sin_nube: Arc<AtomicU8>,
    fino: Option<Fino>,
    /// El idioma en que se oyo la ultima frase.
    idioma_oido: Option<String>,
    /// **La voz en la nube de alta precision** ([`preparar_en_vivo`]): la
    /// primera para cada frase; lo de siempre, de respaldo.
    en_vivo: Option<Arc<std::sync::Mutex<pindesk_voz::soniox::EnStreaming>>>,
    /// La raiz de los datos (las palabras que el usuario le enseno a la voz).
    raiz: PathBuf,
}

impl Transcriptor {
    /// **Donde apuntar** que la voz en la nube no es para esta cuenta (el de
    /// la llamada o la sesion de voz, que se lo dicen al usuario).
    pub fn avisar_en(&mut self, sin_nube: Arc<AtomicU8>) {
        self.sin_nube = sin_nube;
    }

    /// **Con la voz en la nube de alta precision** (la de [`Oyendo`], si la
    /// hay): cada frase se le pide primero.
    pub fn con_en_vivo(
        &mut self,
        e: Option<Arc<std::sync::Mutex<pindesk_voz::soniox::EnStreaming>>>,
    ) {
        self.en_vivo = e;
        self.opciones_en_vivo();
    }

    /// Lo que se le da a la proxima sesion de Soniox: los idiomas, los
    /// nombres de la pista y la pista entera como lo de alrededor.
    fn opciones_en_vivo(&self) {
        let Some(e) = &self.en_vivo else {
            return;
        };
        // Las palabras que enseno el usuario (Android `24ca7223`), primero.
        let mut terminos = crate::asistente::palabras_de_voz::textos(&self.raiz);
        terminos.extend(pindesk_voz::terminos::nombres_de_la_pista(
            self.pista.as_deref(),
        ));
        let o = pindesk_voz::soniox::protocolo::Opciones {
            idiomas: self.par.todos().into_iter().map(str::to_string).collect(),
            terminos,
            texto: self.pista.clone().unwrap_or_default(),
            ..Default::default()
        };
        if let Ok(mut e) = e.lock() {
            e.poner_opciones(o);
        }
    }

    /// **La frase con la voz en la nube de alta precision**: se hace
    /// definitivo lo oido y se espera su `<fin>` (como mucho
    /// [`pindesk_voz::soniox::PLAZO_MS`]). `None`: no la tiene, fallo o no
    /// llego a tiempo; va a lo de siempre.
    fn frase_en_vivo(&self, muestras: &[i16], parar: &AtomicBool) -> Option<String> {
        use pindesk_voz::soniox::{PLAZO_MS, Resultado};
        let e = self.en_vivo.as_ref()?;
        let t0 = Instant::now();
        let ahora = || t0.elapsed().as_millis() as i64;
        let ms_frase = muestras.len() as i64 * 1000 / 16_000;
        if !e.lock().ok()?.pedir(ms_frase, ahora()) {
            tracing::debug!("voz: el streaming no tenia el audio de la frase; lo de siempre");
            return None;
        }
        loop {
            let pasado = ahora() >= PLAZO_MS || parar.load(Ordering::SeqCst);
            match e.lock().ok()?.resultado(pasado, ahora()) {
                Resultado::Esperando => std::thread::sleep(Duration::from_millis(30)),
                Resultado::Texto(t, confianza) => {
                    tracing::debug!(
                        ms = ahora(),
                        ?confianza,
                        "voz: frase de la nube de alta precision"
                    );
                    return Some(t).filter(|t| !t.trim().is_empty() && !oido::es_invento(t));
                }
                Resultado::Nada(motivo) => {
                    tracing::info!(%motivo, "voz: la nube de alta precision no dio la frase; lo de siempre");
                    return None;
                }
            }
        }
    }

    /// Con que pista de vocabulario van las frases al servidor desde ahora.
    pub fn poner_pista(&mut self, pista: Option<String>) {
        self.pista = pista.filter(|p| !p.trim().is_empty());
        self.opciones_en_vivo();
        if let Some(f) = &mut self.fino {
            f.contexto = contexto_de(&f.qwen3, self.pista.as_deref());
        }
    }

    /// Si lo del PC es barato para ir diciendo lo oido mientras se habla
    /// (Vosk o el de Windows; Whisper no: se come el equipo).
    pub fn parcial_barato(&self) -> bool {
        matches!(self.cual, Some(Reconocedor::Vosk | Reconocedor::Windows))
    }

    /// Con lo de este PC (en el hilo que lo vaya a usar: Whisper y SAPI son
    /// de su hilo). `None` si no hay con que oir.
    pub fn nuevo(
        raiz: &Path,
        idioma: Idioma,
        eleccion: EleccionDelOido,
        par: Par,
    ) -> Option<Transcriptor> {
        let base = oidos(raiz, idioma, SERVIDOR_SIN_SABER);
        // El motor de voz unico: en automatico, Vosk si esta.
        let eleccion = pindesk_voz::motor_unico::eleccion_del_oido(eleccion, base.vosk);
        let mut local = None;
        let mut cual = None;
        for r in oido::orden(eleccion, base) {
            if r == Reconocedor::Servidor {
                continue;
            }
            if let Some(l) = cargar(r, raiz, idioma, &par) {
                local = Some(l);
                cual = Some(r);
                break;
            }
        }
        if local.is_none() && !base.servidor {
            return None;
        }
        // Qwen3-ASR, solo detras de algo ligero (no detras de Whisper: seria
        // pasar dos modelos gordos por frase).
        let fino = if matches!(cual, None | Some(Reconocedor::Vosk | Reconocedor::Windows)) {
            cargar_fino(raiz)
        } else {
            None
        };
        tracing::info!(
            ?cual,
            ?eleccion,
            gama = ?crate::motor_de_voz::gama(),
            afina_qwen3 = fino.is_some(),
            idiomas = ?par.todos(),
            "voz: con que se oye"
        );
        Some(Transcriptor {
            local,
            cual,
            base,
            eleccion,
            par,
            servidor_fuera: false,
            pista: None,
            sin_nube: Arc::default(),
            fino,
            idioma_oido: None,
            en_vivo: None,
            raiz: raiz.to_path_buf(),
        })
    }

    /// Lo que entiende el del PC (vacio sin el), en el primer idioma: lo
    /// que va oyendo y lo de las pausas, que tiene que ser barato.
    pub fn texto_local(&mut self, muestras: &[i16]) -> String {
        self.texto_del_pc(muestras, false)
    }

    /// Lo que entiende el del PC, con los dos idiomas si `dos`.
    fn texto_del_pc(&mut self, muestras: &[i16], dos: bool) -> String {
        let par = self.par.clone();
        match &mut self.local {
            Some(l) => texto_local(l, muestras, &par, dos && par.dos(), &mut self.idioma_oido),
            None => String::new(),
        }
    }

    /// **Una frase a texto.** `servidor`: lo que dijo el servidor de si oye
    /// (`SERVIDOR_*`); `parar` corta la espera.
    pub fn texto(&mut self, muestras: &[i16], servidor: u8, parar: &AtomicBool) -> Option<String> {
        let t0 = Instant::now();
        let bruto = self.texto_sin_terminos(muestras, servidor, parar)?;
        // **Los terminos de la app**, en lo que oyo cualquier motor
        // (Android `6110c57e`): «pe de efe» → PDF, los chats de la pista.
        let extras = pindesk_voz::terminos::nombres_de_la_pista(self.pista.as_deref());
        let c = pindesk_voz::terminos::corregir(&bruto, &extras);
        if !c.cambios.is_empty() {
            tracing::debug!(cambios = ?c.cambios, "voz: terminos de la app");
        }
        tracing::debug!(
            ms = t0.elapsed().as_millis() as u64,
            idioma = self.idioma_oido.as_deref().unwrap_or(""),
            "voz: frase a texto"
        );
        Some(c.texto)
    }

    /// **Afina con Qwen3-ASR** lo que oyo el del PC (vacio: nada), con su
    /// plazo (lo que no llega se corta y vale lo de antes).
    fn afinar(&mut self, muestras: &[i16], con_local: bool) -> Option<String> {
        use pindesk_voz::motor_unico::ESPERA_QWEN3_MS;
        let idioma = self
            .idioma_oido
            .clone()
            .unwrap_or_else(|| self.par.primero.clone());
        let f = self.fino.as_mut().filter(|f| !f.fuera)?;
        let segundos = muestras.len() as f64 / 16_000.0;
        let plazo = if con_local {
            ESPERA_QWEN3_MS
        } else {
            ESPERA_QWEN3_MS.max(oido::ESPERA_SIN_LOCAL_MS)
        };
        // El plazo lo vigila otro hilo: al pasar, corta a Qwen3-ASR (mira el
        // corte en cada token); al acabar antes, el hilo se va.
        let cortar = Arc::new(AtomicBool::new(false));
        let (fin_tx, fin_rx) = channel::<()>();
        let c = Arc::clone(&cortar);
        let _ = std::thread::Builder::new()
            .name("voz-plazo-qwen3".into())
            .spawn(move || {
                if let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
                    fin_rx.recv_timeout(Duration::from_millis(plazo as u64))
                {
                    c.store(true, Ordering::SeqCst);
                }
            });
        let t0 = Instant::now();
        let r = f.qwen3.frase(muestras, &idioma, &f.contexto, &cortar);
        drop(fin_tx);
        let ms = t0.elapsed().as_millis() as i64;
        match r {
            Ok(texto) => {
                f.ritmo.medir(ms, segundos);
                tracing::debug!(ms, segundos, "voz: Qwen3-ASR afino la frase");
                texto.filter(|t| !oido::es_invento(t))
            }
            Err(pindesk_voz::ErrorVoz::Cancelada) => {
                f.ritmo.tarde(plazo, segundos);
                if f.ritmo.lento() {
                    f.fuera = true;
                    tracing::info!("voz: Qwen3-ASR no llega a tiempo en este equipo; fuera");
                }
                None
            }
            Err(e) => {
                f.fuera = true;
                tracing::warn!(%e, "voz: Qwen3-ASR fallo; fuera lo que queda de sesion");
                None
            }
        }
    }

    fn texto_sin_terminos(
        &mut self,
        muestras: &[i16],
        servidor: u8,
        parar: &AtomicBool,
    ) -> Option<String> {
        // **La nube de alta precision primero** (Android `deccefb7`): lo de
        // siempre queda de respaldo, por si no hay red, clave o cupo.
        if let Some(t) = self.frase_en_vivo(muestras, parar) {
            return Some(t);
        }
        // Gama alta: Qwen3-ASR afina si le da tiempo (lo dice su ritmo); si
        // no, el servidor como en gama baja.
        let segundos = muestras.len() as f64 / 16_000.0;
        let con_fino = self.fino.as_ref().is_some_and(|f| {
            !f.fuera
                && f.ritmo
                    .cabe(segundos, pindesk_voz::motor_unico::ESPERA_QWEN3_MS)
        });
        let t = OidosDelPc {
            servidor: self.base.servidor
                && !self.servidor_fuera
                && servidor != SERVIDOR_NO
                && !con_fino,
            servidor_confirmado: servidor == SERVIDOR_SI,
            ..self.base
        };
        let orden = oido::orden(self.eleccion, t);
        let primero = orden.first().copied();
        let usa_servidor = t.servidor
            && (primero == Some(Reconocedor::Servidor)
                || oido::con_servidor_a_la_vez(self.cual, t)
                || self.local.is_none());
        let (ntx, nrx) = channel();
        let mut nube = if usa_servidor {
            al_servidor(
                muestras,
                &self.par,
                self.pista.clone(),
                ntx,
                Arc::clone(&self.sin_nube),
            );
            Nube::Pendiente
        } else {
            Nube::NoHay
        };
        let t0 = Instant::now();
        // Con el servidor primero, el del PC solo si falla.
        let servidor_primero = primero == Some(Reconocedor::Servidor) || self.local.is_none();
        // Con el servidor, el del PC oye en el primero (para no gastar dos
        // veces); sin el, con los dos idiomas.
        let dos = !usa_servidor;
        let mut texto = if servidor_primero {
            String::new()
        } else {
            self.texto_del_pc(muestras, dos)
        };
        let mut probado_local = !servidor_primero;
        let decidido = loop {
            if let Ok(n) = nrx.try_recv() {
                self.mirar_fallo(&n);
                nube = n;
            }
            match oido::decidir_texto(&texto, &nube, t0.elapsed().as_millis() as i64) {
                Texto::Nada if !probado_local => {
                    probado_local = true;
                    // El servidor fallo: el del PC, ya con los dos.
                    texto = self.texto_del_pc(muestras, true);
                }
                Texto::Esperar => {
                    if parar.load(Ordering::SeqCst) {
                        break Texto::Nada;
                    }
                    if let Ok(n) = nrx.recv_timeout(Duration::from_millis(100)) {
                        self.mirar_fallo(&n);
                        nube = n;
                    }
                }
                otra => break otra,
            }
        };
        let local = match decidido {
            Texto::Usar {
                texto,
                del_servidor,
            } => {
                tracing::debug!(del_servidor, "voz: frase entendida");
                Some(texto)
            }
            _ => None,
        };
        if con_fino && !parar.load(Ordering::SeqCst) {
            let con_local = local.as_deref().is_some_and(|t| !t.trim().is_empty());
            if let Some(afinado) = self.afinar(muestras, con_local) {
                return Some(afinado);
            }
        }
        local
    }

    fn mirar_fallo(&mut self, n: &Nube) {
        if let Nube::Fallo { motivo, definitivo } = n {
            tracing::info!(%motivo, definitivo, "voz: el servidor no paso la frase");
            if *definitivo {
                self.servidor_fuera = true;
            }
        }
    }
}

/// **Las palabras que enseno el usuario**, tambien en la llamada (Android
/// 0.248: la llamada oye como el dictado y el agente). «dipsik» →
/// «DeepSeek»: lo que ve, lo que lee el modelo y lo que va al chat al
/// colgar. Sin palabras ensenadas, la frase tal cual.
fn con_sus_palabras(raiz: &Path, texto: String) -> String {
    let terminos = crate::asistente::palabras_de_voz::terminos(raiz);
    let c = pindesk_agente::vocabulario::corregir(&texto, &terminos);
    if c.cambios.is_empty() {
        return texto;
    }
    tracing::debug!(cambios = ?c.cambios, "llamada con IA: las palabras del usuario");
    c.texto
}

/// **Las frases de la llamada a texto**, en su hilo.
pub(super) fn pasar_a_texto(
    tx: &Sender<Evento>,
    oyendo: &Oyendo,
    frases: &Receiver<Trabajo>,
    ubicacion: &pindesk_store::Ubicacion,
    idioma: Idioma,
    eleccion: EleccionDelOido,
    par: Par,
) {
    let _com = pindesk_shell::ComDelHilo::iniciar();
    let Some(mut tr) = Transcriptor::nuevo(ubicacion.raiz(), idioma, eleccion, par) else {
        let _ = tx.send(Evento::SinOido("sin reconocedor de voz".into()));
        return;
    };
    tr.avisar_en(Arc::clone(&oyendo.sin_nube));
    tr.con_en_vivo(oyendo.en_vivo.get().cloned());
    let mut siguiente: Option<Trabajo> = None;
    while let Some(trabajo) = siguiente.take().or_else(|| frases.recv().ok()) {
        if oyendo.parar.load(Ordering::SeqCst) {
            break;
        }
        match trabajo {
            Trabajo::Pausa(e, m) => {
                // Si ya llego otra cosa (la frase entera), la pausa sobra: no
                // se le hace esperar.
                if let Ok(otro) = frases.try_recv() {
                    siguiente = Some(otro);
                    continue;
                }
                // Lo que se entiende en la pausa, con el del PC.
                let t = tr.texto_local(&m);
                if !t.trim().is_empty() && tx.send(Evento::Adelanto(e, t)).is_err() {
                    break;
                }
            }
            Trabajo::Frase(e, m) => {
                let servidor = oyendo.servidor.load(Ordering::SeqCst);
                if let Some(t) = tr.texto(&m, servidor, &oyendo.parar)
                    && tx
                        .send(Evento::Oido(e, con_sus_palabras(ubicacion.raiz(), t)))
                        .is_err()
                {
                    break;
                }
            }
        }
    }
}
