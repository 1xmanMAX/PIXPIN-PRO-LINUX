//! **La sesion de voz** (Android `pin/SesionDeVoz.kt`, `17c5cf1b` y
//! `a27c0c5a`): la voz de la llamada con interrupcion, para cualquier
//! ventana. La usa la barra del agente (`agente_global`): oye con el
//! reconocedor de la llamada (`[llamada] oido`: Whisper, Vosk, el servidor o
//! el de Windows), habla frase a frase con su voz (`[llamada] voz`) y, si se
//! le habla encima, se calla y escucha lo que se le dice.
//!
//! El microfono solo esta abierto mientras se pulsa para hablar (pulsar y
//! hablar), mientras habla (para poder cortarla), un rato despues de que se
//! la corte (para oir lo que se le dijo) y, con **la conversacion seguida**
//! encendida (el microfono de abajo de la pildora, Android `283391f6`),
//! mientras siga encendida: entonces cada frase acabada va sola. Nada se
//! guarda.

use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pindesk_audio::{Rol, Salida};
use pindesk_store::Idioma;
use pindesk_voz::llamada::interrumpir::{DetectorDeInterrupcion, Sensibilidad};
use pindesk_voz::llamada::micro::VadDeEnergia;
use pindesk_voz::llamada::oido::{Oido, Oreja};

use super::{Oyendo, hablar, oir};

/// Lo que cuenta la sesion a quien la usa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Suceso {
    /// Lo que dijo el usuario, ya en texto.
    Oido(String),
    /// Le hablaron encima: se callo y escucha.
    Interrumpida,
    /// Se pulso para hablar y no se entendio nada.
    NadaEntendido,
    /// No hay con que oir.
    SinOido,
    /// **Lo que va oyendo** mientras se le habla (la pista de la hoja), con
    /// el reconocedor del PC si es barato (Vosk o el de Windows).
    Parcial(String),
    /// **La voz en la nube no es para esta cuenta** (su plan, solo de pago
    /// o sin cupo hoy): se oye con lo del PC. Una vez por sesion y motivo.
    SinNube(pindesk_voz::llamada::oido::SinNube),
}

/// Lo que se le manda al hilo que pasa la voz a texto.
enum Trabajo {
    /// Una frase entera: su texto.
    Frase(Vec<i16>),
    /// Una frase que cerro el oido solo (la conversacion seguida o tras
    /// cortarla), no pulsando: puede ser su eco.
    FraseOida(Vec<i16>),
    /// Lo dicho hasta ahora: lo que va entendiendo.
    Parcial(Vec<i16>),
    /// La pista de vocabulario para el servidor.
    Pista(Option<String>),
}

/// Cada cuanto audio nuevo se dice lo que va oyendo mientras se pulsa.
const PARCIAL_CADA: usize = 16 * 1_500;

enum Interno {
    Audio(u64, Option<hablar::Dicha>),
    SinVoz,
    Bajar,
    Reanudar,
    Interrumpe,
    Texto(Option<String>),
    /// El texto de una [`Trabajo::FraseOida`]: pasa por el filtro del eco.
    TextoOido(Option<String>),
    Parcial(String),
}

/// Tras cortarla, lo que se le escucha esperando una frase.
const ESCUCHAR_TRAS_CORTE: Duration = Duration::from_secs(8);

struct Microfono {
    parar: Arc<AtomicBool>,
}

impl Drop for Microfono {
    fn drop(&mut self) {
        self.parar.store(true, Ordering::SeqCst);
    }
}

/// **Una sesion de voz.** Se crea en el hilo de la ventana y se le da una
/// vuelta en cada vuelta de su bucle ([`SesionDeVoz::vuelta`]).
pub struct SesionDeVoz {
    tx: Sender<Interno>,
    rx: Receiver<Interno>,
    voz: Option<hablar::Pedidos>,
    trabajos: Option<Sender<Trabajo>>,
    oyendo: Arc<Oyendo>,
    cfg: oir::Config,
    raiz: PathBuf,
    turno: u64,
    por_decir: usize,
    audios: VecDeque<hablar::Dicha>,
    sonando: Option<Salida>,
    /// El tramo de la referencia de lo que suena (para reanclarlo a lo que
    /// dice el reproductor, Android `63e74e77`).
    sonando_id: u32,
    microfono: Option<Microfono>,
    /// Pulsado para hablar: lo que suena se va juntando.
    pulsado: Arc<AtomicBool>,
    /// Lo juntado mientras se pulsa.
    juntado: Arc<Mutex<Vec<i16>>>,
    escuchar_hasta: Option<Instant>,
    /// Si la frase que llegue es la de despues de cortarla.
    escuchando: Arc<AtomicBool>,
    /// **La conversacion seguida**: el microfono abierto y cada frase, sola.
    seguida: Arc<AtomicBool>,
    /// Lo que suena el microfono ahora (0 a 1, los bits de un `f32`): las
    /// ondas de la pildora.
    nivel: Arc<AtomicU32>,
    /// Ya hay un «lo que va oyendo» pasandose a texto.
    parcial_ocupado: Arc<AtomicBool>,
    /// **El usuario esta hablando ahora** (empezo una frase y aun no acabo):
    /// la respuesta que llegue no le pisa.
    le_hablan: Arc<AtomicBool>,
    /// **Su eco por el texto** (Android `1ed2e144`): lo que dijo hace poco;
    /// una frase oida que es eso no le llega a quien escucha.
    eco: pindesk_voz::llamada::filtro_de_eco::FiltroDeEco,
    /// **Su turno acaba cuando su voz de verdad callo** (Android 0.241,
    /// `EsperaDelMicro`): acabado el ultimo audio, el oido sigue tratando lo
    /// que oye como su eco el margen de la cola de la sala.
    espera: pindesk_voz::llamada::espera_del_micro::EsperaDelMicro,
    /// **El microfono silenciado** (el boton de abajo de la pildora, Android
    /// 0.241): mientras habla no se abre para oirle encima, y la
    /// conversacion seguida no lo abre. Pulsar para hablar si.
    silenciado: bool,
    /// El motivo de [`Suceso::SinNube`] que ya se conto (0, ninguno).
    sin_nube_contado: u8,
    /// **Para medir el turno** (`pindesk_voz::llamada::latencia`): cuando
    /// llego el primer audio de la respuesta y cuando empezo a sonar (ms de
    /// [`SesionDeVoz::ms`]); quien mide los recoge con
    /// [`SesionDeVoz::tomar_sonidos`].
    primer_audio: Option<i64>,
    primer_sonido: Option<i64>,
    despertar: Arc<dyn Fn() + Send + Sync>,
}

impl SesionDeVoz {
    /// Con lo de Ajustes › Voz. `despertar` despierta a la ventana cuando
    /// llega algo de otro hilo.
    pub fn nueva(
        ubicacion: &pindesk_store::Ubicacion,
        idioma: Idioma,
        despertar: Arc<dyn Fn() + Send + Sync>,
    ) -> SesionDeVoz {
        let aj = pindesk_store::cargar(ubicacion).unwrap_or_default();
        let cfg = oir::Config::de(&aj, idioma);
        let raiz = ubicacion.raiz().to_path_buf();
        let (tx, rx) = channel();
        let oyendo = Arc::new(Oyendo::nuevo());
        oir::preparar_en_vivo(&oyendo, &cfg);
        oir::preguntar_al_servidor(Arc::clone(&oyendo));
        // La voz.
        let txv = tx.clone();
        let d = despertar.clone();
        let voz = hablar::lanzar(
            cfg.voz.clone(),
            idioma,
            raiz.clone(),
            move |turno, _, dicha| {
                let ok = if turno == hablar::SIN_VOZ {
                    txv.send(Interno::SinVoz).is_ok()
                } else {
                    txv.send(Interno::Audio(turno, dicha)).is_ok()
                };
                d();
                ok
            },
        );
        // Lo que pasa a texto.
        let (ttx, trx) = channel::<Trabajo>();
        let txt = tx.clone();
        let d = despertar.clone();
        let o = Arc::clone(&oyendo);
        let r = raiz.clone();
        let eleccion = cfg.eleccion;
        let par = cfg.par.clone();
        let parcial_ocupado = Arc::new(AtomicBool::new(false));
        let ocupado = Arc::clone(&parcial_ocupado);
        let trabajos = std::thread::Builder::new()
            .name("voz-a-texto".into())
            .spawn(move || {
                let _com = pindesk_shell::ComDelHilo::iniciar();
                let Some(mut t) = oir::Transcriptor::nuevo(&r, idioma, eleccion, par) else {
                    let _ = txt.send(Interno::Texto(None));
                    d();
                    return;
                };
                t.avisar_en(Arc::clone(&o.sin_nube));
                t.con_en_vivo(o.en_vivo.get().cloned());
                while let Ok(trabajo) = trx.recv() {
                    let i = match trabajo {
                        Trabajo::Pista(p) => {
                            t.poner_pista(p);
                            continue;
                        }
                        // Lo que va oyendo: solo si es barato, y si no hay
                        // otra cosa esperando (la frase entera manda).
                        Trabajo::Parcial(m) => {
                            let texto = if t.parcial_barato() {
                                t.texto_local(&m)
                            } else {
                                String::new()
                            };
                            ocupado.store(false, Ordering::SeqCst);
                            if texto.trim().is_empty() {
                                continue;
                            }
                            Interno::Parcial(texto)
                        }
                        Trabajo::Frase(m) => {
                            Interno::Texto(t.texto(&m, o.servidor.load(Ordering::SeqCst), &o.parar))
                        }
                        Trabajo::FraseOida(m) => Interno::TextoOido(t.texto(
                            &m,
                            o.servidor.load(Ordering::SeqCst),
                            &o.parar,
                        )),
                    };
                    if txt.send(i).is_err() {
                        break;
                    }
                    d();
                }
            })
            .ok()
            .map(|_| ttx);
        SesionDeVoz {
            tx,
            rx,
            voz,
            trabajos,
            oyendo,
            cfg,
            raiz,
            turno: 1,
            por_decir: 0,
            audios: VecDeque::new(),
            sonando: None,
            sonando_id: 0,
            microfono: None,
            pulsado: Arc::new(AtomicBool::new(false)),
            juntado: Arc::default(),
            escuchar_hasta: None,
            escuchando: Arc::new(AtomicBool::new(false)),
            seguida: Arc::new(AtomicBool::new(false)),
            nivel: Arc::new(AtomicU32::new(0)),
            parcial_ocupado,
            le_hablan: Arc::new(AtomicBool::new(false)),
            eco: Default::default(),
            espera: Default::default(),
            silenciado: false,
            sin_nube_contado: 0,
            primer_audio: None,
            primer_sonido: None,
            despertar,
        }
    }

    /// El reloj de la sesion (ms), el de [`SesionDeVoz::cierre`] y
    /// [`SesionDeVoz::tomar_sonidos`].
    pub fn ms(&self) -> i64 {
        self.oyendo.ms()
    }

    /// Cuando dejo de sonar su voz y cuando se cerro su ultima frase (y se
    /// olvida).
    pub fn cierre(&self) -> (Option<i64>, Option<i64>) {
        self.oyendo.tomar_cierre()
    }

    /// Cuando llego el primer audio de lo que se esta diciendo y cuando
    /// empezo a sonar, desde la ultima vez (y se olvida).
    pub fn tomar_sonidos(&mut self) -> (Option<i64>, Option<i64>) {
        (self.primer_audio.take(), self.primer_sonido.take())
    }

    /// Si el usuario esta a media frase (con la conversacion seguida o
    /// escuchando tras cortarla).
    pub fn le_estan_hablando(&self) -> bool {
        self.microfono.is_some() && self.le_hablan.load(Ordering::SeqCst)
    }

    /// **La pista de vocabulario** con la que van las frases al servidor
    /// (Android `PistaDeVoz`): lo que el usuario puede nombrar.
    pub fn poner_pista(&mut self, pista: Option<String>) {
        if let Some(t) = &self.trabajos {
            let _ = t.send(Trabajo::Pista(pista));
        }
    }

    /// **Enciende o apaga la conversacion seguida** (el microfono de abajo
    /// de la pildora): encendida, el microfono se queda abierto y cada frase
    /// acabada llega como [`Suceso::Oido`]; apagada, si estaba hablando,
    /// acaba su frase y luego se suelta el microfono.
    pub fn seguir(&mut self, si: bool) {
        self.seguida.store(si, Ordering::SeqCst);
        if si && !self.silenciado {
            self.abrir_microfono();
        } else if !self.hablando() && !self.pulsado.load(Ordering::SeqCst) {
            self.microfono = None;
            self.nivel.store(0, Ordering::Relaxed);
        }
    }

    /// **Silencia o abre el microfono** (el boton de abajo de la pildora):
    /// silenciado, deja de oir (lo que diga sigue sonando); abierto, vuelve
    /// a oir si la conversacion seguida esta encendida o si esta hablando
    /// (para poder cortarla).
    pub fn silenciar(&mut self, si: bool) {
        self.silenciado = si;
        if si {
            if !self.pulsado.load(Ordering::SeqCst) {
                self.microfono = None;
                self.nivel.store(0, Ordering::Relaxed);
            }
            self.escuchar_hasta = None;
            self.escuchando.store(false, Ordering::SeqCst);
            self.le_hablan.store(false, Ordering::SeqCst);
        } else if self.seguida.load(Ordering::SeqCst) || (self.hablando() && self.cfg.interrumpir) {
            self.abrir_microfono();
        }
    }

    /// Si la conversacion seguida esta encendida.
    pub fn seguida(&self) -> bool {
        self.seguida.load(Ordering::SeqCst)
    }

    /// **Cuanto suena el microfono** ahora, de 0 a 1 (0 con el cerrado).
    pub fn nivel(&self) -> f32 {
        if self.microfono.is_none() {
            return 0.0;
        }
        f32::from_bits(self.nivel.load(Ordering::Relaxed))
    }

    /// El microfono se suelta si nadie lo necesita ya.
    fn soltar_si_sobra(&mut self) {
        if !self.pulsado.load(Ordering::SeqCst)
            && (self.silenciado
                || (self.escuchar_hasta.is_none() && !self.seguida.load(Ordering::SeqCst)))
        {
            self.microfono = None;
            self.nivel.store(0, Ordering::Relaxed);
        }
    }

    /// Si esta hablando (o le queda algo por decir).
    pub fn hablando(&self) -> bool {
        self.sonando.is_some() || self.por_decir > 0
    }

    /// **Si su voz suena ahora** (o tiene algo en cola, o espera a que se
    /// apague su eco): para ver si se atasco (`maquina_de_voz`: «hablando»
    /// sin que suene nada es que una frase no llego).
    pub fn suena(&self) -> bool {
        self.sonando.is_some() || !self.audios.is_empty() || self.espera.esperando()
    }

    /// Si se esta pulsando para hablar o escuchando tras cortarla.
    pub fn escuchando(&self) -> bool {
        self.pulsado.load(Ordering::SeqCst) || self.escuchar_hasta.is_some()
    }

    fn abrir_microfono(&mut self) {
        if self.microfono.is_some() {
            return;
        }
        let parar = Arc::new(AtomicBool::new(false));
        let p = Arc::clone(&parar);
        let tx = self.tx.clone();
        let oyendo = Arc::clone(&self.oyendo);
        let pulsado = Arc::clone(&self.pulsado);
        let juntado = Arc::clone(&self.juntado);
        let escuchando = Arc::clone(&self.escuchando);
        let seguida = Arc::clone(&self.seguida);
        let nivel = Arc::clone(&self.nivel);
        let parcial = Arc::clone(&self.parcial_ocupado);
        let le_hablan = Arc::clone(&self.le_hablan);
        let trabajos = self.trabajos.clone();
        let despertar = self.despertar.clone();
        let detector = self.cfg.interrumpir.then(|| {
            // La de la pildora (Android `4ce6cbcb`): la calla antes y por el
            // altavoz tambien.
            DetectorDeInterrupcion::nuevo(
                Sensibilidad::de_indice(self.cfg.sensibilidad).para_la_barra(),
                oir::eco_guardado(&self.raiz),
                true,
                true,
            )
        });
        let hecho = std::thread::Builder::new()
            .name("voz-microfono".into())
            .spawn(move || {
                microfono(
                    &p,
                    &tx,
                    &oyendo,
                    &pulsado,
                    &juntado,
                    &escuchando,
                    &seguida,
                    &nivel,
                    &parcial,
                    &le_hablan,
                    trabajos,
                    detector,
                    &despertar,
                )
            });
        if hecho.is_ok() {
            self.microfono = Some(Microfono { parar });
        }
    }

    /// **Pulsar para hablar**: desde ahora, lo que suena es lo que se dice
    /// (y si estaba hablando, se calla).
    pub fn pulsar(&mut self) {
        self.callar();
        if let Ok(mut j) = self.juntado.lock() {
            j.clear();
        }
        self.pulsado.store(true, Ordering::SeqCst);
        self.abrir_microfono();
    }

    /// **Soltar**: lo dicho va a pasarse a texto ([`Suceso::Oido`]).
    pub fn soltar(&mut self) {
        if !self.pulsado.swap(false, Ordering::SeqCst) {
            return;
        }
        let audio = self
            .juntado
            .lock()
            .map(|mut j| std::mem::take(&mut *j))
            .unwrap_or_default();
        // Pulsando, deja de hablar al soltar.
        self.oyendo.frase_cerrada(self.oyendo.ms(), 0);
        if audio.len() < 16 * 300 {
            let _ = self.tx.send(Interno::Texto(None));
        } else if let Some(t) = &self.trabajos {
            let _ = t.send(Trabajo::Frase(audio));
        } else {
            let _ = self.tx.send(Interno::Texto(None));
        }
        self.soltar_si_sobra();
    }

    /// **Dice estas frases detras de lo que ya dice** (la respuesta que
    /// llega a trozos y corta: `pindesk_ia::llamada::HablaEnStreaming`). Para
    /// empezar una respuesta nueva (lo que dijera antes, fuera), antes
    /// [`SesionDeVoz::callar`].
    pub fn decir_frases(&mut self, frases: Vec<String>) {
        let Some(v) = &self.voz else {
            return;
        };
        // Vuelve a hablar mientras se esperaba a que callara lo de antes: eso
        // ya no da la palabra (lo de ahora empieza su turno).
        self.espera.cancelar();
        for f in frases {
            self.eco.dicho(&f, self.oyendo.ms());
            if v.send((self.turno, f, false)).is_ok() {
                self.por_decir += 1;
            }
        }
        if self.por_decir > 0 {
            self.oyendo.hablando.store(true, Ordering::SeqCst);
            self.oyendo
                .interrumpible
                .store(self.cfg.interrumpir, Ordering::SeqCst);
            if self.cfg.interrumpir && !self.silenciado {
                self.abrir_microfono();
            }
        }
    }

    /// **Se calla** (lo que suena y lo que faltaba).
    pub fn callar(&mut self) {
        self.espera.cancelar();
        self.turno += 1;
        self.por_decir = 0;
        self.sonando = None;
        self.oyendo.referencia.callada(self.oyendo.ms());
        for a in std::mem::take(&mut self.audios) {
            if !hablar::es_de_la_cache(&a.ruta, &self.raiz) {
                let _ = std::fs::remove_file(&a.ruta);
            }
        }
        self.oyendo.hablando.store(false, Ordering::SeqCst);
        self.soltar_si_sobra();
    }

    /// **Una vuelta**: lo que llego, lo que suena y los plazos.
    pub fn vuelta(&mut self) -> Vec<Suceso> {
        let mut salida = Vec::new();
        // La voz en la nube no es para esta cuenta: se cuenta una vez.
        let n = self.oyendo.sin_nube.load(Ordering::SeqCst);
        if n != self.sin_nube_contado
            && let Some(m) = pindesk_voz::llamada::oido::SinNube::de_numero(n)
        {
            self.sin_nube_contado = n;
            salida.push(Suceso::SinNube(m));
        }
        // Si suena su voz, para la hora del filtro del eco.
        let ms = self.oyendo.ms();
        match (self.sonando.is_some(), self.eco.sonando()) {
            (true, false) => self.eco.habla(ms),
            (false, true) => self.eco.calla(ms),
            _ => {}
        }
        let llegado: Vec<Interno> = self.rx.try_iter().collect();
        for i in llegado {
            // **¿Es su eco?** Lo que cerro el oido solo puede ser su propia
            // voz: se tira, o se queda solo lo nuevo. Lo dicho pulsando, no.
            let i = match i {
                Interno::TextoOido(Some(t)) if !t.trim().is_empty() => {
                    let inicio = self.oyendo.tomar_inicio();
                    let v = self.eco.filtrar(&t, inicio, self.oyendo.ms());
                    // Empezo en la cola de su voz y vale por el texto
                    // (Android `ce4d66f7`): que se vea que no se tiro.
                    if let (Some(ms), Some(_)) = (v.tras_callar_ms, &v.texto) {
                        tracing::info!(ms, porque = %v.porque, "voz: frase en la cola de su voz, vale por el texto");
                    }
                    match v.texto {
                        Some(t) => Interno::Texto(Some(t)),
                        // Su eco: como si no se hubiera oido nada (sigue
                        // escuchando si escuchaba).
                        None => {
                            tracing::info!(
                                descarte = self.eco.ultimo_descarte.as_deref().unwrap_or(""),
                                "voz: eco descartado"
                            );
                            continue;
                        }
                    }
                }

                otro => otro,
            };
            match i {
                Interno::Audio(n, Some(d)) if n == self.turno => {
                    if self.primer_audio.is_none() {
                        self.primer_audio = Some(self.oyendo.ms());
                    }
                    self.audios.push_back(d)
                }
                Interno::Audio(n, None) if n == self.turno => {
                    self.por_decir = self.por_decir.saturating_sub(1);
                }
                Interno::Audio(_, Some(d)) => {
                    if !hablar::es_de_la_cache(&d.ruta, &self.raiz) {
                        let _ = std::fs::remove_file(&d.ruta);
                    }
                }
                Interno::Audio(..) => {}
                Interno::SinVoz => self.voz = None,
                Interno::Bajar => {
                    if let Some(s) = &self.sonando {
                        s.poner_volumen(DetectorDeInterrupcion::VOLUMEN_BAJADO);
                        self.oyendo
                            .referencia
                            .volumen(self.oyendo.ms(), DetectorDeInterrupcion::VOLUMEN_BAJADO);
                    }
                }
                Interno::Reanudar => {
                    if let Some(s) = &self.sonando {
                        s.poner_volumen(1.0);
                        self.oyendo.referencia.volumen(self.oyendo.ms(), 1.0);
                    }
                }
                Interno::Interrumpe => {
                    // Confirmado que le hablan encima: no es solo su eco.
                    self.eco.interrumpida(self.oyendo.ms());
                    if self.hablando() || self.espera.esperando() {
                        self.escuchar_hasta = Some(Instant::now() + ESCUCHAR_TRAS_CORTE);
                        self.escuchando.store(true, Ordering::SeqCst);
                        self.callar();
                        salida.push(Suceso::Interrumpida);
                    }
                }
                Interno::Parcial(t) => salida.push(Suceso::Parcial(t)),
                Interno::Texto(t) | Interno::TextoOido(t) => {
                    self.escuchar_hasta = None;
                    self.escuchando.store(false, Ordering::SeqCst);
                    if !self.hablando() {
                        self.soltar_si_sobra();
                    }
                    match t {
                        Some(t) if !t.trim().is_empty() => salida.push(Suceso::Oido(t)),
                        Some(_) => salida.push(Suceso::NadaEntendido),
                        None if self.trabajos.is_none() => salida.push(Suceso::SinOido),
                        None => salida.push(Suceso::NadaEntendido),
                    }
                }
            }
        }
        if self
            .sonando
            .as_ref()
            .is_some_and(|s| s.termino() || s.fallo())
        {
            self.sonando = None;
            self.oyendo.referencia.callada(self.oyendo.ms());
            self.por_decir = self.por_decir.saturating_sub(1);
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
            match Salida::abrir_por(&a.ruta, Rol::Normal, false) {
                Ok(s) => {
                    let _ = s.tocar(1.0);
                    let id = self.oyendo.referencia.sonando(
                        self.oyendo.ms(),
                        a.sobre,
                        VadDeEnergia::TRAMA_MS,
                    );
                    if let Some(pcm) = a.pcm {
                        self.oyendo.referencia.con_pcm(id, pcm, 16_000);
                    }
                    if self.primer_sonido.is_none() {
                        self.primer_sonido = Some(self.oyendo.ms());
                    }
                    self.sonando_id = id;
                    self.sonando = Some(s);
                }
                Err(e) => {
                    tracing::debug!(?e, "voz: una frase no sono");
                    self.por_decir = self.por_decir.saturating_sub(1);
                }
            }
            if !hablar::es_de_la_cache(&a.ruta, &self.raiz) {
                let _ = std::fs::remove_file(&a.ruta);
            }
        }
        if !self.hablando() {
            // **Acabo de sonar lo ultimo**: su turno acaba cuando de verdad
            // callo y paso el margen del eco de la sala (Android 0.241). En
            // el PC la voz va por los altavoces: el margen del altavoz, o el
            // corto con el cancelador de eco de fiar (Android `63e74e77`).
            use pindesk_voz::llamada::espera_del_micro::margen;
            if self.oyendo.hablando.load(Ordering::SeqCst) && !self.espera.esperando() {
                self.espera.al_acabar();
            }
            let ms = self.oyendo.ms();
            let de_fiar = self.oyendo.referencia.eco_de_fiar_hace(ms, 2_000);
            if !self.espera.esperando() || self.espera.mirar(ms, false, margen(false, de_fiar)) {
                self.oyendo.hablando.store(false, Ordering::SeqCst);
            }
        }
        if !self.hablando() && !self.espera.esperando() {
            if self.escuchar_hasta.is_some_and(|h| Instant::now() > h) {
                self.escuchar_hasta = None;
                self.escuchando.store(false, Ordering::SeqCst);
            }
            self.soltar_si_sobra();
        }
        salida
    }

    /// Si hay algo en marcha que pida vueltas seguidas.
    pub fn activa(&self) -> bool {
        self.hablando() || self.escuchando() || self.microfono.is_some() || self.espera.esperando()
    }
}

impl Drop for SesionDeVoz {
    fn drop(&mut self) {
        self.callar();
        self.microfono = None;
        self.oyendo.parar.store(true, Ordering::SeqCst);
        if let Some(e) = self.oyendo.en_vivo.get()
            && let Ok(mut e) = e.lock()
        {
            e.soltar();
        }
    }
}

/// El microfono de la sesion, en su hilo, mientras no se le diga que pare.
#[allow(clippy::too_many_arguments)] // lo que comparte con la sesion
fn microfono(
    parar: &AtomicBool,
    tx: &Sender<Interno>,
    oyendo: &Arc<Oyendo>,
    pulsado: &AtomicBool,
    juntado: &Mutex<Vec<i16>>,
    escuchando: &AtomicBool,
    seguida: &AtomicBool,
    nivel: &AtomicU32,
    parcial: &AtomicBool,
    le_hablan: &AtomicBool,
    trabajos: Option<Sender<Trabajo>>,
    detector: Option<DetectorDeInterrupcion>,
    despertar: &Arc<dyn Fn() + Send + Sync>,
) {
    let destino = std::env::temp_dir().join(format!("pindesk-voz-{}.m4a", std::process::id()));
    let (sus, receptor) = pindesk_motor_audio::pcm::suscripcion(256);
    let grabadora = match pindesk_audio::Grabadora::empezar_con_pcm(
        &destino,
        pindesk_audio::Fuentes::MICROFONO,
        vec![sus],
    ) {
        Ok(g) => g,
        Err(e) => {
            tracing::warn!(?e, "voz: el microfono no abre");
            let _ = tx.send(Interno::Texto(None));
            despertar();
            return;
        }
    };
    // Con el cancelador de eco propio delante (Android `45d9962e`, y el de
    // `librerias/eco-de-voz` desde `63e74e77`) y la interrupcion por lo que
    // queda tras el eco.
    let mut oreja = Oreja::nueva(None, detector, Some(Arc::clone(&oyendo.referencia)))
        .con_eco(pindesk_voz::llamada::eco::EcoEnElMicro::nuevo(
            Arc::clone(&oyendo.referencia),
            16_000,
        ))
        .con_voz_tras_el_eco(Default::default())
        .con_pcm_limpio({
            let o = Arc::clone(oyendo);
            Box::new(move |p| o.dar_en_vivo(p))
        });
    // **Deja acabar** (Android `5b9e1c6f`): la frase se cierra con mas
    // silencio que en la llamada.
    oreja.poner_base(pindesk_voz::llamada::lo_que_dice::FIN_DE_TURNO_MS);
    // Hasta donde se dijo ya lo que va oyendo (pulsando).
    let mut dicho_hasta = 0usize;
    while !parar.load(Ordering::SeqCst) {
        match receptor.recibir_hasta(Duration::from_millis(200)) {
            Ok(b) => {
                let c = usize::from(b.canales.max(1));
                let mono: Vec<i16> = b
                    .muestras
                    .chunks(c)
                    .map(|x| (x.iter().map(|v| i32::from(*v)).sum::<i32>() / c as i32) as i16)
                    .collect();
                let pcm = pindesk_voz::en_vivo::a_16k(&mono, b.muestreo);
                receptor.devolver(b);
                // Para las ondas: el pico del trozo, con su raiz (la voz
                // normal llena media pildora).
                let pico = pcm.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
                let n = (f32::from(pico) / 12_000.0).clamp(0.0, 1.0).sqrt();
                nivel.store(n.to_bits(), Ordering::Relaxed);
                if pulsado.load(Ordering::SeqCst) {
                    // Pulsando, la oreja no oye: lo que se dice va tambien
                    // a la voz en la nube de alta precision.
                    oyendo.dar_en_vivo(&pcm);
                    if let Ok(mut j) = juntado.lock() {
                        // Como mucho lo que acepta el servidor.
                        if j.len() < 16_000 * pindesk_voz::llamada::oido::MAXIMO_POR_FRASE_S {
                            j.extend_from_slice(&pcm);
                        }
                        if j.len() < dicho_hasta {
                            dicho_hasta = 0;
                        }
                        // Lo que va oyendo, cada poco audio nuevo.
                        if j.len() >= dicho_hasta + PARCIAL_CADA
                            && !parcial.swap(true, Ordering::SeqCst)
                            && let Some(t) = &trabajos
                        {
                            dicho_hasta = j.len();
                            let _ = t.send(Trabajo::Parcial(j.clone()));
                        }
                    }
                    continue;
                }
                dicho_hasta = 0;
                let ia = oyendo.hablando.load(Ordering::SeqCst);
                let base_ms = oreja.base_ms;
                for o in oreja.trozo(
                    &pcm,
                    oyendo.ms(),
                    ia,
                    oyendo.interrumpible.load(Ordering::SeqCst),
                ) {
                    match &o {
                        Oido::Empieza => {
                            le_hablan.store(true, Ordering::SeqCst);
                            oyendo.inicio_frase.store(oyendo.ms(), Ordering::SeqCst);
                        }
                        Oido::Frase { .. } => {
                            le_hablan.store(false, Ordering::SeqCst);
                            oyendo.frase_cerrada(oyendo.ms(), base_ms);
                        }
                        Oido::Ruido => le_hablan.store(false, Ordering::SeqCst),
                        _ => {}
                    }
                    let i = match o {
                        Oido::Bajar => Some(Interno::Bajar),
                        Oido::Reanudar => Some(Interno::Reanudar),
                        Oido::Interrumpe(_) => Some(Interno::Interrumpe),
                        Oido::Frase { audio, .. }
                            if escuchando.load(Ordering::SeqCst)
                                || seguida.load(Ordering::SeqCst) =>
                        {
                            if let Some(t) = &trabajos {
                                let _ = t.send(Trabajo::FraseOida(audio));
                            }
                            None
                        }
                        // Una pausa a media frase: lo que va oyendo.
                        Oido::Pausa { audio, .. }
                            if (escuchando.load(Ordering::SeqCst)
                                || seguida.load(Ordering::SeqCst))
                                && !parcial.swap(true, Ordering::SeqCst) =>
                        {
                            if let Some(t) = &trabajos {
                                let _ = t.send(Trabajo::Parcial(audio));
                            }
                            None
                        }
                        _ => None,
                    };
                    if let Some(i) = i {
                        let _ = tx.send(i);
                        despertar();
                    }
                }
            }
            Err(pindesk_audio::SinBloque::Vacio) => {}
            Err(pindesk_audio::SinBloque::Cerrado) => break,
        }
    }
    grabadora.cancelar();
}
