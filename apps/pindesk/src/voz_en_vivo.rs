//! **Con que se escucha en vivo una reunion** (1-nov-2026): lo de siempre
//! (el reconocedor de Windows o Whisper *base*, frase a frase) o **Vosk** en
//! cuanto esta bajado (desde el motor de voz unico, 17-nov-2026, ya no se
//! elige: `motor_de_voz`), que se baja aparte (unos 55 MB: la biblioteca y el modelo
//! pequeno del idioma; `pindesk_voz::vosk_instalar`) y da lo que se va oyendo
//! mientras se habla y la frase a las decimas de callarse
//! (`pindesk_voz::vosk_vivo`, medido en `docs/probar-ideas-sin-interfaz.md`).
//!
//! Como Qwen3-ASR (`voz_motor`): la fila del motor de voz empieza la descarga
//! en un hilo, con su avance en la propia fila; nunca se baja sola. Sin
//! bajar, en un idioma que no tiene (hoy castellano e ingles) o si falla al
//! cargarse, la escucha sigue con lo de siempre.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use pindesk_store::Idioma;
use pindesk_voz::vosk_instalar;

/// Milesimas de la descarga en curso (0-1000).
static AVANCE: AtomicU32 = AtomicU32::new(0);
static BAJANDO: AtomicBool = AtomicBool::new(false);
static CANCELAR: AtomicBool = AtomicBool::new(false);
static FALLO: Mutex<Option<String>> = Mutex::new(None);

/// Si la escucha en vivo va con Vosk en ese idioma: **en cuanto esta
/// bajado**, en las dos gamas del motor de voz unico (Android `45d9962e`;
/// antes habia que elegirlo, `[voz] en_vivo`).
pub fn con_vosk(raiz: &Path, idioma: Idioma) -> bool {
    vosk_instalar::listo(raiz, crate::voz::idioma_de_voz(idioma))
}

pub fn bajando() -> bool {
    BAJANDO.load(Ordering::Relaxed)
}

/// **Baja los modelos de Vosk de estos idiomas** (codigos de dos letras),
/// uno detras de otro y solo los que falten: el de la app y, para entender
/// dos idiomas a la vez en la llamada (Android `49ee1085`), el segundo.
pub fn empezar_descargas(raiz: PathBuf, idiomas: Vec<String>) {
    let faltan: Vec<String> = idiomas
        .into_iter()
        .filter(|c| vosk_instalar::falta_bajar(&raiz, c) > 0)
        .collect();
    if faltan.is_empty() || BAJANDO.swap(true, Ordering::SeqCst) {
        return;
    }
    CANCELAR.store(false, Ordering::SeqCst);
    AVANCE.store(0, Ordering::Relaxed);
    if let Ok(mut f) = FALLO.lock() {
        *f = None;
    }
    let lanzado = std::thread::Builder::new()
        .name("bajar-vosk".into())
        .spawn(move || {
            pindesk_shell::prioridad::hilo_por_debajo_de_lo_normal();
            for voz in &faltan {
                AVANCE.store(0, Ordering::Relaxed);
                let r = vosk_instalar::bajar(
                    &raiz,
                    voz,
                    &mut |a| {
                        let nuevo = (a.clamp(0.0, 1.0) * 1000.0) as u32;
                        if AVANCE.swap(nuevo, Ordering::Relaxed) / 10 != nuevo / 10 {
                            crate::voz_motor::avisar();
                        }
                    },
                    &CANCELAR,
                );
                match r {
                    Ok(()) => tracing::info!(idioma = %voz, "Vosk bajado para escuchar en vivo"),
                    Err(pindesk_voz::ErrorVoz::Cancelada) => {
                        tracing::info!("descarga de Vosk cancelada");
                        break;
                    }
                    Err(e) => {
                        tracing::warn!(error = %e, "no se pudo bajar Vosk");
                        if let Ok(mut f) = FALLO.lock() {
                            *f = Some(e.to_string());
                        }
                        break;
                    }
                }
            }
            BAJANDO.store(false, Ordering::SeqCst);
            crate::voz_motor::avisar();
        });
    if lanzado.is_err() {
        BAJANDO.store(false, Ordering::SeqCst);
    }
}

/// Corta la descarga en curso (volver a lo de siempre, cerrar la app).
pub fn cancelar_descarga() {
    CANCELAR.store(true, Ordering::SeqCst);
}

/// Si hay algo bajado que borrar.
pub fn algo_bajado(raiz: &Path) -> bool {
    vosk_instalar::algo_bajado(raiz)
}

/// Borra lo bajado. Si una escucha lo tiene cargado, Windows no deja borrar
/// la DLL: se dice en el registro y queda para la proxima vez.
pub fn borrar(raiz: &Path) {
    cancelar_descarga();
    if let Err(e) = vosk_instalar::borrar(raiz) {
        tracing::warn!(?e, "no se pudo borrar Vosk");
    }
    crate::voz_motor::avisar();
}

/// El ultimo fallo de la descarga de Vosk, si lo hubo.
pub fn fallo() -> Option<String> {
    FALLO.lock().ok().and_then(|f| f.clone())
}
