//! **El motor con el que se pasan a texto las notas y las grabaciones**:
//! Whisper *base*, el de siempre, o Qwen3-ASR-0.6B, que se baja aparte (ver
//! `docs/voz-qwen3.md`). Desde el 17-nov-2026 lo decide **el motor de voz
//! unico** (`motor_de_voz`): Qwen3-ASR en gama alta, Whisper en gama baja.
//!
//! «Pasar a texto» llama a `pindesk_voz::transcribir_con`, que mira lo que se
//! le dice aqui: con Qwen3-ASR elegido y bajado transcribe Qwen3-ASR; si no
//! esta bajado o falla, Whisper. Nadie mas tiene que saber cual es.
//!
//! La descarga es opt-in y se avisa antes de lo que pesa, la memoria que
//! pide y su licencia (Apache-2.0): elegir Qwen3-ASR en Ajustes la empieza en
//! un hilo, con su avance en la propia fila; nunca se baja sola. Solo se
//! ofrece en equipos con ~4 GB o mas ([`pindesk_voz::qwen3::se_ofrece`]).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use pindesk_store::Ubicacion;
use pindesk_store::ajustes::Ajustes;
use pindesk_voz::motor_unico::Gama;
use pindesk_voz::qwen3;

/// Milesimas de la descarga en curso (0-1000).
static AVANCE: AtomicU32 = AtomicU32::new(0);
static BAJANDO: AtomicBool = AtomicBool::new(false);
static CANCELAR: AtomicBool = AtomicBool::new(false);
/// El ultimo fallo de la descarga, para ensenarlo en la fila.
static FALLO: Mutex<Option<String>> = Mutex::new(None);
/// La memoria fisica del equipo en MB (la fija `turno_pesado` al arrancar).
static MEMORIA_MB: AtomicU64 = AtomicU64::new(0);
/// Sube con cada cambio que la ventana de ajustes tiene que pintar.
static NOVEDADES: AtomicU64 = AtomicU64::new(0);
type Despertar = Arc<dyn Fn() + Send + Sync>;
static DESPERTAR: Mutex<Option<Despertar>> = Mutex::new(None);

/// Para la ventana de ajustes: cambia cuando hay algo nuevo que pintar.
pub fn novedades() -> u64 {
    NOVEDADES.load(Ordering::SeqCst)
}

/// La ventana de ajustes se apunta para que la despierten.
pub fn al_cambiar(f: Despertar) {
    if let Ok(mut d) = DESPERTAR.lock() {
        *d = Some(f);
    }
}

/// Despierta a la ventana de ajustes (tambien la descarga de Vosk,
/// `voz_en_vivo`).
pub(crate) fn avisar() {
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
    if let Some(f) = DESPERTAR.lock().ok().and_then(|d| d.clone()) {
        f();
    }
}

/// La memoria del equipo, para decidir si se ofrece (la apunta
/// `turno_pesado::fijar_equipo`).
pub fn fijar_memoria(ram_fisica_bytes: u64) {
    MEMORIA_MB.store(ram_fisica_bytes / (1024 * 1024), Ordering::Relaxed);
}

/// La memoria del equipo en MB (0: aun no se sabe).
pub fn memoria_mb() -> u64 {
    MEMORIA_MB.load(Ordering::Relaxed)
}

/// Si se ofrece Qwen3-ASR en este equipo. Sin saber la memoria (0), si: el
/// usuario lo elige a sabiendas y la fila dice lo que pide.
pub fn se_ofrece() -> bool {
    let mb = MEMORIA_MB.load(Ordering::Relaxed);
    mb == 0 || qwen3::se_ofrece(mb)
}

/// Lo que se le dice a `pindesk-voz` con la gama del motor de voz (pura,
/// para probarla).
pub fn motor_de(gama: Gama, se_ofrece: bool) -> pindesk_voz::MotorDeNotas {
    match pindesk_voz::motor_unico::para_notas(gama) {
        pindesk_voz::MotorDeNotas::Qwen3 if se_ofrece => pindesk_voz::MotorDeNotas::Qwen3,
        _ => pindesk_voz::MotorDeNotas::Whisper,
    }
}

/// **Aplica el motor de voz** (`[voz] gama`): al arrancar y al cerrar los
/// ajustes con cambios.
pub fn aplicar(ubicacion: &Ubicacion, a: &Ajustes) {
    crate::motor_de_voz::aplicar(a);
    let m = motor_de(crate::motor_de_voz::gama(), se_ofrece());
    tracing::info!(
        motor = ?m,
        qwen3_bajado = qwen3::modelo_listo(ubicacion.raiz()),
        "motor de pasar a texto"
    );
    pindesk_voz::fijar_motor_de_notas(m);
}

/// Si hay algo que borrar (entero o a medias).
pub fn qwen3_bajado_algo(raiz: &Path) -> bool {
    qwen3::algo_bajado(raiz)
}

pub fn bajando() -> bool {
    BAJANDO.load(Ordering::Relaxed)
}

/// **Empieza a bajar Qwen3-ASR** en un hilo (si no esta ya en ello). Lo
/// configurado no cambia: en cuanto estan los ficheros, la siguiente nota
/// ya va con Qwen3-ASR, sin reiniciar.
pub fn empezar_descarga(raiz: PathBuf) {
    if BAJANDO.swap(true, Ordering::SeqCst) {
        return;
    }
    CANCELAR.store(false, Ordering::SeqCst);
    AVANCE.store(0, Ordering::Relaxed);
    if let Ok(mut f) = FALLO.lock() {
        *f = None;
    }
    let lanzado = std::thread::Builder::new()
        .name("bajar-qwen3-asr".into())
        .spawn(move || {
            pindesk_shell::prioridad::hilo_por_debajo_de_lo_normal();
            let t = std::time::Instant::now();
            let r = qwen3::motor::bajar_modelo(
                &raiz,
                &mut |a| {
                    let nuevo = (a.clamp(0.0, 1.0) * 1000.0) as u32;
                    if AVANCE.swap(nuevo, Ordering::Relaxed) / 10 != nuevo / 10 {
                        avisar();
                    }
                },
                &CANCELAR,
            );
            match r {
                Ok(()) => tracing::info!(segundos = t.elapsed().as_secs(), "Qwen3-ASR bajado"),
                Err(pindesk_voz::ErrorVoz::Cancelada) => {
                    tracing::info!("descarga de Qwen3-ASR cancelada")
                }
                Err(e) => {
                    tracing::warn!(error = %e, "no se pudo bajar Qwen3-ASR");
                    if let Ok(mut f) = FALLO.lock() {
                        *f = Some(e.to_string());
                    }
                }
            }
            BAJANDO.store(false, Ordering::SeqCst);
            avisar();
        });
    if lanzado.is_err() {
        BAJANDO.store(false, Ordering::SeqCst);
    }
}

/// Corta la descarga en curso (volver a Whisper, cerrar la app).
pub fn cancelar_descarga() {
    CANCELAR.store(true, Ordering::SeqCst);
}

/// Borra lo bajado (el runtime se queda: lo usan Whisper e Indra).
pub fn borrar(raiz: &Path) {
    cancelar_descarga();
    if let Err(e) = qwen3::borrar(raiz) {
        tracing::warn!(?e, "no se pudo borrar Qwen3-ASR");
    }
    avisar();
}

/// El ultimo fallo de la descarga de Qwen3-ASR, si lo hubo.
pub fn fallo() -> Option<String> {
    FALLO.lock().ok().and_then(|f| f.clone())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn gama_baja_whisper_y_alta_qwen3_si_se_ofrece() {
        assert_eq!(
            motor_de(Gama::Baja, true),
            pindesk_voz::MotorDeNotas::Whisper
        );
        assert_eq!(motor_de(Gama::Alta, true), pindesk_voz::MotorDeNotas::Qwen3);
        assert_eq!(
            motor_de(Gama::Alta, false),
            pindesk_voz::MotorDeNotas::Whisper,
            "en un equipo sin memoria, Whisper aunque el TOML diga otra cosa"
        );
    }
}
