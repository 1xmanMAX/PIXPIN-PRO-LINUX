//! **La voz de la llamada con IA** (Android `72093540`, `d7011b37`): frase a
//! frase con la voz neuronal de Microsoft (la de los lectores,
//! `pindesk_voz::edge`) o la de Windows (SAPI, sin red), segun Ajustes ›
//! Voz. Si Microsoft falla dos veces, la de Windows lo que queda de llamada.
//! De cada frase se saca su **envolvente** (lo que suena cada 20 ms), para
//! que el oido sepa que es su eco y que no (`interrumpir`), y **su PCM a
//! 16 kHz**, para que el cancelador de eco propio lo reste del microfono
//! (`pindesk_voz::llamada::eco`, Android `45d9962e`).

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use pindesk_store::Idioma;
use pindesk_voz::llamada::habla::VozElegida;
use pindesk_voz::llamada::interrumpir::envolvente;
use pindesk_voz::llamada::micro::VadDeEnergia;

/// Una frase ya dicha a un fichero, con su envolvente.
pub struct Dicha {
    pub ruta: PathBuf,
    pub sobre: Option<Vec<f32>>,
    /// Lo que suena, muestra a muestra a 16 kHz (para el cancelador de eco).
    pub pcm: Option<std::sync::Arc<Vec<i16>>>,
    /// Lo que dice (para saber que parte se oyo si se la corta).
    pub texto: String,
}

/// Lo que se le pide: (turno, frase, si es una muletilla). Lo que da: lo
/// mismo con la frase dicha, o nada si no salio.
pub type Pedidos = Sender<(u64, String, bool)>;

/// El turno con el que avisa de que no hay ninguna voz.
pub const SIN_VOZ: u64 = u64::MAX;

/// Cuantos fallos de Microsoft seguidos antes de quedarse con la de Windows.
const FALLOS_DE_MICROSOFT: u32 = 2;

/// El PCM de un WAV de SAPI (16 bits): las muestras de despues de `data`.
fn pcm_del_wav(w: &[u8]) -> Option<(Vec<i16>, u32)> {
    if w.len() < 44 || &w[..4] != b"RIFF" {
        return None;
    }
    let mut p = 12;
    let mut hz = 0u32;
    let mut canales = 1u16;
    while p + 8 <= w.len() {
        let id = &w[p..p + 4];
        let largo = u32::from_le_bytes([w[p + 4], w[p + 5], w[p + 6], w[p + 7]]) as usize;
        if id == b"fmt " && p + 16 <= w.len() {
            canales = u16::from_le_bytes([w[p + 10], w[p + 11]]);
            hz = u32::from_le_bytes([w[p + 12], w[p + 13], w[p + 14], w[p + 15]]);
        }
        if id == b"data" {
            let fin = (p + 8 + largo).min(w.len());
            let m: Vec<i16> = w[p + 8..fin]
                .chunks_exact(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]]))
                .collect();
            let c = usize::from(canales.max(1));
            let mono = m.chunks(c).map(|x| x[0]).collect();
            return Some((mono, hz.max(1)));
        }
        p += 8 + largo + (largo % 2);
    }
    None
}

/// El PCM a 16 kHz (lineal: para restar su eco basta).
fn a_16k(pcm: &[i16], hz: u32) -> Vec<i16> {
    if hz == 16_000 || hz == 0 || pcm.is_empty() {
        return pcm.to_vec();
    }
    let n = (pcm.len() as u64 * 16_000 / u64::from(hz)) as usize;
    (0..n)
        .map(|i| {
            let x = i as f64 * f64::from(hz) / 16_000.0;
            let a = x.floor() as usize;
            let f = x - a as f64;
            let p = f64::from(pcm[a.min(pcm.len() - 1)]);
            let q = f64::from(pcm[(a + 1).min(pcm.len() - 1)]);
            (p + (q - p) * f) as i16
        })
        .collect()
}

/// **La voz**: un hilo con COM que dice cada frase a un fichero y avisa por
/// `al_acabar`. `None` si no hay ninguna voz.
pub fn lanzar(
    elegida: VozElegida,
    idioma: Idioma,
    raiz: PathBuf,
    al_acabar: impl Fn(u64, bool, Option<Dicha>) -> bool + Send + 'static,
) -> Option<Pedidos> {
    let (vtx, vrx): (Pedidos, Receiver<(u64, String, bool)>) = channel();
    let codigo = crate::voz::idioma_de_voz(idioma).to_string();
    let hecho = std::thread::Builder::new()
        .name("llamada-ia-voz".into())
        .spawn(move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let sapi = pindesk_voz::sapi::Sintetizador::nuevo(&codigo)
                .or_else(|| pindesk_voz::sapi::Sintetizador::nuevo("es"))
                .or_else(|| pindesk_voz::sapi::Sintetizador::nuevo("en"));
            let carpeta_edge = crate::leer_en_voz::carpeta_de_edge(&raiz);
            // La voz de Microsoft: la elegida, o la mejor del idioma.
            let mut microsoft: Option<String> = match &elegida {
                VozElegida::Windows => None,
                VozElegida::Microsoft(v) => Some(v.clone()),
                VozElegida::Automatica => {
                    let voces = pindesk_voz::edge::voces(&carpeta_edge);
                    pindesk_voz::edge::elegir(&voces, &codigo, None).map(|v| v.nombre)
                }
            };
            if microsoft.is_none() && sapi.is_none() {
                tracing::warn!("llamada con IA: sin voz para hablar");
                let _ = al_acabar(SIN_VOZ, false, None);
                return;
            }
            tracing::info!(
                ?microsoft,
                windows = sapi.is_some(),
                "llamada con IA: con que voz"
            );
            let carpeta = std::env::temp_dir().join("pindesk-llamada");
            let _ = std::fs::create_dir_all(&carpeta);
            let mut n = 0u64;
            let mut fallos = 0u32;
            while let Ok((turno, texto, muletilla)) = vrx.recv() {
                let mut dicha = None;
                if let Some(v) = &microsoft {
                    match pindesk_voz::edge::archivo(&carpeta_edge, &texto, v, |t| {
                        vec![t.to_string()]
                    }) {
                        Ok(ruta) => {
                            fallos = 0;
                            let pcm = pindesk_voz::pcm::decodificar(&ruta).ok();
                            let sobre = pcm
                                .as_ref()
                                .map(|pcm| envolvente(pcm, 16_000, VadDeEnergia::TRAMA_MS));
                            dicha = Some(Dicha {
                                ruta,
                                sobre,
                                pcm: pcm.map(std::sync::Arc::new),
                                texto: texto.clone(),
                            });
                        }
                        Err(e) => {
                            fallos += 1;
                            tracing::info!(%e, "llamada con IA: Microsoft no dio la voz");
                            if fallos >= FALLOS_DE_MICROSOFT && sapi.is_some() {
                                microsoft = None;
                            }
                        }
                    }
                }
                if dicha.is_none()
                    && let Some(s) = &sapi
                {
                    n += 1;
                    let ruta = carpeta.join(format!("{}-{n}.wav", std::process::id()));
                    if let Some(w) = s.wav(&texto)
                        && std::fs::write(&ruta, &w).is_ok()
                    {
                        let leido = pcm_del_wav(&w);
                        let sobre = leido
                            .as_ref()
                            .map(|(pcm, hz)| envolvente(pcm, *hz, VadDeEnergia::TRAMA_MS));
                        dicha = Some(Dicha {
                            ruta,
                            sobre,
                            pcm: leido.map(|(pcm, hz)| std::sync::Arc::new(a_16k(&pcm, hz))),
                            texto: texto.clone(),
                        });
                    }
                }
                if dicha.is_none() {
                    tracing::debug!("llamada con IA: una frase sin voz");
                }
                if !al_acabar(turno, muletilla, dicha) {
                    break;
                }
            }
        });
    match hecho {
        Ok(_) => Some(vtx),
        Err(e) => {
            tracing::warn!(?e, "llamada con IA: no se pudo lanzar la voz");
            None
        }
    }
}

/// Si el fichero es de la cache de Microsoft (no se borra al sonar).
pub fn es_de_la_cache(ruta: &std::path::Path, raiz: &std::path::Path) -> bool {
    ruta.starts_with(crate::leer_en_voz::carpeta_de_edge(raiz))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_pcm_de_un_wav_de_sapi() {
        let w = pindesk_voz::llamada::oido::wav_16k(&[100, -100, 300]);
        let (pcm, hz) = pcm_del_wav(&w).unwrap();
        assert_eq!(pcm, [100, -100, 300]);
        assert_eq!(hz, 16_000);
        assert!(pcm_del_wav(b"nada").is_none());
    }

    #[test]
    fn el_pcm_a_16k() {
        let x: Vec<i16> = (0..22_050).map(|i| (i % 100) as i16).collect();
        assert_eq!(a_16k(&x, 22_050).len(), 16_000);
        assert_eq!(a_16k(&x, 16_000), x);
        assert!(a_16k(&[], 22_050).is_empty());
    }
}
