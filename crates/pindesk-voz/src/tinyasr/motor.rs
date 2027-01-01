//! **El motor**: una frase, o una grabacion entera, a texto (Android
//! `MotorTinyAsr.kt`). De un solo hilo: quien lo usa lo tiene en el suyo.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use pixpintinyasr::{Cortador, Voz, Word, a_f32, dos};
use tinyasr::lid::Model as Oreja;

use super::catalogo::{OREJA, VOZ};
use super::{Plan, carpeta, listo, plan};
use crate::llamada::dos_idiomas::Par;
use crate::palabras::Palabra;
use crate::tiempos::{PARRAFO_MS, Segmento, Transcripcion};
use crate::{ErrorVoz, HERCIOS};

/// Cuatro caminos a la vez (el de fabrica de TinyASR).
const HAZ: usize = 4;
/// La pausa que acaba una frase al dictar.
pub const PAUSA_MS: usize = 700;
const PAUSA_DE_ARCHIVO_MS: usize = 500;
/// Un silencio asi parte la linea de una grabacion.
const HUECO_MS: i64 = 1_200;
/// Los que se escriben sin espacios entre palabras.
const SIN_ESPACIOS: [&str; 7] = ["zh", "ja", "yue", "th", "lo", "km", "my"];

/// **Lo que oyo**: en que idioma, el texto y sus palabras con su tiempo (ms
/// desde el principio del audio que se le dio).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Dicho {
    pub idioma: String,
    pub texto: String,
    pub palabras: Vec<Palabra>,
}

fn ms(s: f32) -> i64 {
    (f64::from(s.max(0.0)) * 1000.0).round() as i64
}

fn dicho(w: &[Word], idioma: &str, mas_ms: i64) -> Dicho {
    let mut d = Dicho {
        idioma: idioma.to_string(),
        ..Dicho::default()
    };
    for x in w.iter().filter(|x| !x.text.trim().is_empty()) {
        if !d.texto.is_empty() && !x.join {
            d.texto.push(' ');
        }
        d.texto.push_str(&x.text);
        d.palabras.push(Palabra::nueva(
            ms(x.start) + mas_ms,
            ms(x.end) + mas_ms,
            &x.text,
            None,
        ));
    }
    d
}

/// Una palabra o dos: entre esto y esto.
const CORTO_MS: std::ops::RangeInclusive<usize> = 200..=1_200;
/// Lo que se deja a cada lado al volver a oirla (muestras).
const MARGENES: [usize; 2] = [0, HERCIOS as usize / 50];

/// **Lo que suena en un audio corto**, sin el silencio de los lados: de la
/// primera a la ultima trama de 20 ms que pasa de un veinteavo de la mas
/// fuerte. `None` si no es una palabra o dos ([`CORTO_MS`]).
fn lo_que_suena(x: &[f32]) -> Option<(usize, usize)> {
    let trama = HERCIOS as usize / 50;
    let rms: Vec<f32> = x
        .chunks_exact(trama)
        .map(|t| (t.iter().map(|v| v * v).sum::<f32>() / trama as f32).sqrt())
        .collect();
    let suena = rms.iter().copied().fold(0.0f32, f32::max) / 20.0;
    let desde = rms.iter().position(|v| *v > suena)?;
    let hasta = rms.iter().rposition(|v| *v > suena)?;
    CORTO_MS
        .contains(&((hasta - desde + 1) * 20))
        .then_some((desde * trama, (hasta + 1) * trama))
}

fn mal(detalle: String) -> ErrorVoz {
    ErrorVoz::TinyAsr { detalle }
}

/// Los hilos: la mitad de los del equipo (los nucleos de verdad), hasta
/// cuatro. Con uno ya va decenas de veces mas rapido que la voz.
fn hilos() -> usize {
    std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 4))
}

/// Los modelos abiertos para un par de idiomas.
pub struct Motor {
    plan: Plan,
    /// Uno, o dos si cada idioma tiene el suyo.
    voces: Vec<Voz>,
    oreja: Option<Oreja>,
    silero: Vec<u8>,
    /// El idioma de la ultima frase (0 o 1): lo que se supone de una corta.
    antes: usize,
}

impl Motor {
    /// **Abre lo bajado** para ese par (unas decimas).
    pub fn cargar(raiz: &Path, par: &Par) -> Result<Motor, ErrorVoz> {
        let dir = carpeta(raiz);
        let plan = plan(par)
            .filter(|_| listo(raiz, par))
            .ok_or_else(|| mal(format!("sin bajar para {:?}", par.todos())))?;
        let leer = |n: &str| std::fs::read(dir.join(n)).map_err(|e| mal(format!("{n}: {e}")));
        let ruta = |n: &str| dir.join(n).to_string_lossy().into_owned();
        let silero = leer(VOZ.nombre)?;
        let mut unicos = plan.modelos.clone();
        unicos.dedup();
        let voces = unicos
            .iter()
            .map(|m| Voz::abrir(&ruta(m.fichero.nombre), &ruta(VOZ.nombre), hilos()).map_err(mal))
            .collect::<Result<Vec<_>, _>>()?;
        let oreja = if plan.par.dos() {
            let mut o = Oreja::from_bytes(&leer(OREJA.nombre)?).map_err(|e| mal(e.to_string()))?;
            o.set_vad(&silero).map_err(|e| mal(e.to_string()))?;
            Some(o)
        } else {
            None
        };
        Ok(Motor {
            plan,
            voces,
            oreja,
            silero,
            antes: 0,
        })
    }

    /// Los idiomas con que oye.
    pub fn par(&self) -> &Par {
        &self.plan.par
    }

    /// Un cortador de frases para el microfono (con [`PAUSA_MS`]).
    pub fn frases(&self) -> Result<Frases, ErrorVoz> {
        self.frases_con(PAUSA_MS)
    }

    fn frases_con(&self, pausa_ms: usize) -> Result<Frases, ErrorVoz> {
        Cortador::nuevo(&self.silero, pausa_ms)
            .map(Frases)
            .map_err(mal)
    }

    /// **Una frase entera a texto** (mono, 16 kHz). Con dos idiomas, en el
    /// que se hable, y mezclados. Vacia si no se entiende nada creible.
    pub fn frase(&mut self, pcm: &[i16]) -> Result<Dicho, ErrorVoz> {
        self.frase_en(&a_f32(pcm), 0)
    }

    fn frase_en(&mut self, x: &[f32], mas_ms: i64) -> Result<Dicho, ErrorVoz> {
        let (k, d) = self.escribir(x, mas_ms, HAZ)?;
        let (k, d) = if d.texto.is_empty() {
            self.palabra_suelta(x, mas_ms)?.unwrap_or((k, d))
        } else {
            (k, d)
        };
        if !d.texto.is_empty() {
            self.antes = k;
        }
        Ok(d)
    }

    /// **Una palabra suelta** («para», «sí»), que con silencio alrededor se
    /// le escapa casi siempre (Android `5b6f40500`: de 106, de 22 bien a 68, y
    /// nada con 60 ruidos): recortada a lo que suena y por el camino mas
    /// directo, otra vez; y con un poco mas a cada lado.
    fn palabra_suelta(&self, x: &[f32], mas_ms: i64) -> Result<Option<(usize, Dicho)>, ErrorVoz> {
        let Some((desde, hasta)) = lo_que_suena(x) else {
            return Ok(None);
        };
        for m in MARGENES {
            let a = desde.saturating_sub(m);
            let trozo = &x[a..(hasta + m).min(x.len())];
            let (k, d) = self.escribir(trozo, mas_ms + crate::pcm::ms_de_muestra(a), 1)?;
            if !d.texto.is_empty() {
                return Ok(Some((k, d)));
            }
        }
        Ok(None)
    }

    /// Lo que se oye en `x` y en cual de los idiomas; vacio si no es creible.
    fn escribir(&self, x: &[f32], mas_ms: i64, haz: usize) -> Result<(usize, Dicho), ErrorVoz> {
        let todos = self.plan.par.todos();
        let oir = |k: usize| {
            let v = self.voces.get(k).unwrap_or(&self.voces[0]);
            v.frase(x, todos[k], haz, "")
        };
        let (k, w) = match &self.oreja {
            None => (0, oir(0).map_err(mal)?),
            Some(o) => {
                let lid = o
                    .detect(x, &todos)
                    .map(|(l, p)| (usize::from(l == todos[1]), p));
                dos::oir(x.len() as f32 / HERCIOS as f32, lid, self.antes, oir).map_err(mal)?
            }
        };
        let d = dicho(&w, todos[k], mas_ms);
        if d.texto.is_empty() || !crate::creible(&d.texto, &d.idioma) {
            return Ok((
                k,
                Dicho {
                    idioma: d.idioma,
                    ..Dicho::default()
                },
            ));
        }
        Ok((k, d))
    }

    /// **Una grabacion entera**, en lineas con sus palabras: con un idioma,
    /// de corrido (memoria fija); con dos, frase a frase, para que cada una
    /// salga en el suyo.
    pub fn grabacion(
        &mut self,
        pcm: &[i16],
        avance: &mut dyn FnMut(f32),
        cancelado: &AtomicBool,
    ) -> Result<(Vec<Segmento>, Vec<Palabra>), ErrorVoz> {
        let mut segmentos = Vec::new();
        let mut palabras = Vec::new();
        let mut meter = |d: Dicho| {
            segmentos.extend(en_lineas(&d));
            palabras.extend(d.palabras);
        };
        let total = pcm.len().max(1) as f32;
        let mut hecho = 0;
        let mut seguir = |n: usize| {
            hecho += n;
            avance(hecho as f32 / total);
            if cancelado.load(Ordering::Relaxed) {
                return Err(ErrorVoz::Cancelada);
            }
            Ok(())
        };
        if self.plan.par.dos() {
            let mut c = self.frases_con(PAUSA_DE_ARCHIVO_MS)?;
            for t in pcm.chunks(HERCIOS as usize) {
                for (desde, x) in c.dar(t) {
                    meter(self.frase_en(&x, desde)?);
                }
                seguir(t.len())?;
            }
            if let Some((desde, x)) = c.acabar() {
                meter(self.frase_en(&x, desde)?);
            }
        } else {
            let idioma = self.plan.par.primero.clone();
            let mut a = self.voces[0].archivo(&idioma, HAZ, "").map_err(mal)?;
            // Todas juntas: las lineas se parten por el sentido, no por el
            // trozo que se le dio.
            let mut w = Vec::new();
            for t in pcm.chunks(HERCIOS as usize * 10) {
                w.extend(a.dar(&a_f32(t)));
                seguir(t.len())?;
            }
            w.extend(a.acabar());
            meter(dicho(&w, &idioma, 0));
        }
        Ok((segmentos, palabras))
    }

    /// Una nota ya decodificada, como la da `transcribir_con`.
    fn nota(
        &mut self,
        pcm: &[i16],
        avance: &mut dyn FnMut(f32),
        cancelado: &AtomicBool,
    ) -> Result<Transcripcion, ErrorVoz> {
        if pcm.is_empty() {
            return Err(ErrorVoz::AudioVacio);
        }
        let (trozos, palabras) = self.grabacion(pcm, avance, cancelado)?;
        if trozos.is_empty() {
            return Err(ErrorVoz::NoSeEntiendeNada);
        }
        Ok(Transcripcion {
            texto: crate::tiempos::con_tiempos(&trozos, ""),
            segmentos: crate::tiempos::lineas(&trozos),
            estado: crate::EstadoDelTexto::Bien,
            duracion_ms: crate::pcm::duracion_ms(pcm),
            palabras: Some(palabras),
        })
    }
}

/// **Del microfono a frases enteras**: Silero dice cuando se habla y la pausa
/// cierra la frase. A 16 kHz, mono.
pub struct Frases(Cortador);

impl Frases {
    /// Mas audio; las frases que se cierren: donde empieza (ms) y su audio.
    pub fn dar(&mut self, pcm: &[i16]) -> Vec<(i64, Vec<f32>)> {
        self.0.dar(&a_f32(pcm)).into_iter().map(suya).collect()
    }

    /// Lo que quede a medias, al parar.
    pub fn acabar(&mut self) -> Option<(i64, Vec<f32>)> {
        self.0.acabar().map(suya)
    }

    /// Si se esta hablando ahora.
    pub fn hablando(&self) -> bool {
        self.0.hablando()
    }
}

fn suya(f: pixpintinyasr::Frase) -> (i64, Vec<f32>) {
    (crate::pcm::ms_de_muestra(f.desde as usize), f.audio)
}

impl Motor {
    /// Una frase de [`Frases`] a texto.
    pub fn oir(&mut self, x: &[f32]) -> Result<Dicho, ErrorVoz> {
        self.frase_en(x, 0)
    }
}

/// **De palabras a trozos con sentido**: se parte tras . ? ! …, en una pausa
/// larga y a los 15 s ([`PARRAFO_MS`]).
fn en_lineas(d: &Dicho) -> Vec<Segmento> {
    let union = if SIN_ESPACIOS.contains(&d.idioma.as_str()) {
        ""
    } else {
        " "
    };
    let acaba = |t: &str| {
        t.trim_end_matches(['"', '»', '”', ')'])
            .ends_with(['.', '?', '!', '…', '。', '？', '！'])
    };
    d.palabras
        .chunk_by({
            let mut desde = None;
            move |a, b| {
                let inicio = *desde.get_or_insert(a.desde_ms);
                let junta = !acaba(&a.texto)
                    && b.desde_ms - a.hasta_ms <= HUECO_MS
                    && b.hasta_ms - inicio <= PARRAFO_MS;
                if !junta {
                    desde = None;
                }
                junta
            }
        })
        .map(|t| {
            let texto: Vec<&str> = t.iter().map(|p| p.texto.as_str()).collect();
            Segmento::entre(t[0].desde_ms, t[t.len() - 1].hasta_ms, texto.join(union))
        })
        .collect()
}

/// **Pasa una nota a texto con TinyASR** y, si trae turnos, por turnos (como
/// `qwen3::motor::transcribir_con`).
#[cfg(windows)]
pub fn transcribir_con(
    audio: &Path,
    raiz: &Path,
    par: &Par,
    turnos: &[crate::turnos::Turno],
    avance: &mut dyn FnMut(f32),
    cancelado: &AtomicBool,
) -> Result<Transcripcion, ErrorVoz> {
    let mut m = Motor::cargar(raiz, par)?;
    let muestras = crate::pcm::decodificar(audio)?;
    if cancelado.load(Ordering::Relaxed) {
        return Err(ErrorVoz::Cancelada);
    }
    let rangos = crate::turnos::rangos(turnos, muestras.len(), HERCIOS);
    if rangos.is_empty() {
        return m.nota(&muestras, avance, cancelado);
    }
    let total = rangos.len() as f32;
    let mut palabras = Vec::new();
    let mut oidos = Vec::with_capacity(rangos.len());
    for (n, (i, r)) in rangos.iter().enumerate() {
        let desde = crate::pcm::ms_de_muestra(r.start);
        let (s, p) = m.grabacion(
            &muestras[r.clone()],
            &mut |f| avance((n as f32 + f) / total),
            cancelado,
        )?;
        palabras.extend(p.iter().map(|p| p.corrida(desde)));
        oidos.push(crate::turnos::Oido {
            turno: &turnos[*i],
            segmentos: s.into_iter().map(|s| s.corrido(desde)).collect(),
        });
    }
    let con_texto = oidos.iter().filter(|o| !o.segmentos.is_empty()).count();
    if con_texto == 0 {
        return Err(ErrorVoz::NoSeEntiendeNada);
    }
    Ok(Transcripcion {
        texto: crate::turnos::dialogo(&oidos),
        estado: crate::turnos::estado(con_texto, oidos.len()),
        duracion_ms: crate::pcm::ms_de_muestra(muestras.len()),
        segmentos: oidos.into_iter().flat_map(|o| o.segmentos).collect(),
        palabras: Some(palabras),
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn p(t: &str, a: i64, b: i64) -> Palabra {
        Palabra::nueva(a, b, t, None)
    }

    fn lineas(idioma: &str, palabras: Vec<Palabra>) -> Vec<(i64, String)> {
        en_lineas(&Dicho {
            idioma: idioma.into(),
            texto: String::new(),
            palabras,
        })
        .into_iter()
        .map(|s| (s.desde_ms, s.texto))
        .collect()
    }

    #[test]
    fn las_lineas_se_parten_por_el_sentido() {
        let v = lineas(
            "es",
            vec![
                p("Hola,", 100, 400),
                p("Juan.", 400, 800),
                p("Mira", 900, 1_200),
                p("esto", 3_000, 3_300),
            ],
        );
        let esperado = [(100, "Hola, Juan."), (900, "Mira"), (3_000, "esto")];
        assert_eq!(v, esperado.map(|(a, t)| (a, t.to_string())));
        // Sin puntos ni pausas, cada 15 s como mucho.
        let seguidas = (0..40)
            .map(|i| p("a", i * 1_000, i * 1_000 + 900))
            .collect();
        let v = lineas("es", seguidas);
        assert_eq!(
            v.iter().map(|x| x.0).collect::<Vec<_>>(),
            [0, 15_000, 30_000]
        );
        assert_eq!(
            lineas("zh", vec![p("你", 0, 100), p("好", 100, 200)]),
            [(0, "你好".to_string())]
        );
        assert!(lineas("es", vec![]).is_empty());
    }

    #[test]
    fn las_pegadas_no_llevan_espacio() {
        let w = |t: &str, join| Word {
            text: t.into(),
            start: 0.5,
            end: 1.0,
            join,
        };
        let d = dicho(&[w("it", false), w("'s", true), w(" ", false)], "en", 1_000);
        assert_eq!(d.texto, "it's");
        assert_eq!(d.palabras[0], p("it", 1_500, 2_000));
        assert_eq!(d.palabras.len(), 2);
    }

    #[test]
    fn de_un_audio_corto_se_toma_lo_que_suena() {
        let con = |ms: usize| {
            let mut x = vec![0.001f32; 16_000 * 3];
            x[16_000..16_000 + ms * 16].fill(0.3);
            x
        };
        let (a, b) = lo_que_suena(&con(400)).unwrap();
        assert!(a.abs_diff(16_000) <= 320 && b.abs_diff(22_400) <= 320);
        // Casos negativos: un golpe, una frase, nada.
        assert_eq!(lo_que_suena(&con(60)), None);
        assert_eq!(lo_que_suena(&con(1_800)), None);
        assert_eq!(lo_que_suena(&[]), None);
        assert_eq!(lo_que_suena(&[0.0; 16_000]), None);
    }

    /// **Con los modelos de verdad**: `PINDESK_TINYASR` (la carpeta con los
    /// tres ficheros de es+en) y `PINDESK_CLIPS` (con `es.pcm` y `en.pcm`, de
    /// 16 bits a 16 kHz).
    #[test]
    #[ignore = "pide los modelos de TinyASR"]
    fn tinyasr_de_verdad() {
        let de = |k: &str| std::path::PathBuf::from(std::env::var(k).expect(k));
        let raiz = std::env::temp_dir().join(format!("pindesk-tiny-v-{}", std::process::id()));
        let par = crate::llamada::dos_idiomas::par(true, "es", "en");
        std::fs::create_dir_all(carpeta(&raiz)).unwrap();
        for f in plan(&par).unwrap().ficheros() {
            std::fs::copy(
                de("PINDESK_TINYASR").join(f.nombre),
                carpeta(&raiz).join(f.nombre),
            )
            .unwrap();
        }
        let leer = |n: &str| -> Vec<i16> {
            std::fs::read(de("PINDESK_CLIPS").join(n))
                .unwrap()
                .chunks_exact(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]]))
                .collect()
        };
        let (es, en) = (leer("es.pcm"), leer("en.pcm"));
        let mut m = Motor::cargar(&raiz, &par).unwrap();
        for (x, i) in [(&es, "es"), (&en, "en")] {
            let t = std::time::Instant::now();
            let d = m.frase(x).unwrap();
            eprintln!("{i} {:?} {}", t.elapsed(), d.texto);
            assert_eq!(d.idioma, i);
            assert!(d.palabras.len() > 5);
        }
        assert_eq!(m.frase(&[0; 32_000]).unwrap().texto, "");
        // **Palabras sueltas**, con silencio alrededor: se oyen mas que por el
        // camino de siempre, y un ruido no es una palabra.
        let (mut antes, mut ahora, mut todas) = (0, 0, 0);
        for (x, i) in [(&es, "es"), (&en, "en")] {
            for w in m.frase(x).unwrap().palabras {
                let n = |ms: i64| (ms.max(0) as usize * HERCIOS as usize / 1000).min(x.len());
                if !(200..1_000).contains(&(w.hasta_ms - w.desde_ms)) {
                    continue;
                }
                let sola = [
                    &[0i16; 9_600][..],
                    &x[n(w.desde_ms)..n(w.hasta_ms)],
                    &[0; 9_600],
                ]
                .concat();
                let (_, d) = m.escribir(&a_f32(&sola), 0, HAZ).unwrap();
                let f = m.frase(&sola).unwrap();
                todas += 1;
                antes += usize::from(!d.texto.is_empty());
                ahora += usize::from(!f.texto.is_empty());
                eprintln!("{i} {:?}: {:?} -> {:?}", w.texto, d.texto, f.texto);
            }
        }
        eprintln!("sueltas: {antes} -> {ahora} de {todas}");
        assert!(ahora >= antes && ahora * 2 > todas);
        let ruido: Vec<i16> = (0..32_000u32)
            .map(|i| {
                if (12_000..20_000).contains(&i) {
                    ((i * 7_919) % 1_601) as i16 - 800
                } else {
                    0
                }
            })
            .collect();
        assert_eq!(m.frase(&ruido).unwrap().texto, "");
        // Una nota con los dos, con silencio en medio: cada uno en el suyo y
        // en su minuto.
        let mudo = vec![0i16; 24_000];
        let nota = [&es[..], &mudo, &en, &mudo].concat();
        let no = AtomicBool::new(false);
        let t = m.nota(&nota, &mut |_| {}, &no).unwrap();
        eprintln!("{}", t.texto);
        let w = t.palabras.unwrap();
        assert!(w.windows(2).all(|p| p[0].desde_ms <= p[1].desde_ms + 50));
        let en_ms = crate::pcm::ms_de_muestra(es.len() + mudo.len());
        assert!(w.iter().filter(|p| p.desde_ms >= en_ms - 400).count() > 5);
        // Con uno solo, de corrido; y se puede cortar.
        let mut m = Motor::cargar(&raiz, &Par::uno("es")).unwrap();
        assert!(m.nota(&es, &mut |_| {}, &no).unwrap().segmentos.len() == 1);
        assert!(matches!(
            m.nota(&es, &mut |_| {}, &AtomicBool::new(true)),
            Err(ErrorVoz::Cancelada)
        ));
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
