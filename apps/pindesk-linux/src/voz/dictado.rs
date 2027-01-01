//! **Dictar con TinyASR** (manual de la voz, §2): el botón del micrófono de
//! la caja escucha, corta en frases con Silero y cada frase se escribe
//! según se cierra. Lo mismo que el dictado por defecto de Windows, iPad y
//! Android; sin red, tras bajarlo con la voz.
//!
//! El micrófono, con lo que haya (`altavoz::grabadora`, 16 kHz, 16 bits).

use std::io::Read;
use std::process::Stdio;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

static EN_MARCHA: AtomicBool = AtomicBool::new(false);
static PARAR: AtomicBool = AtomicBool::new(false);
static MICRO: AtomicU32 = AtomicU32::new(0);
/// Lo oído que aún no ha recogido la caja.
static OIDO: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Si se está dictando.
pub fn en_marcha() -> bool {
    EN_MARCHA.load(Ordering::SeqCst)
}

/// Si está bajado lo de dictar.
pub fn listo() -> bool {
    super::modelo::faltan_dictado(&super::modelo::base()).is_empty()
}

/// Las frases oídas desde la última vez (se vacían).
pub fn recoger() -> Vec<String> {
    OIDO.lock()
        .map(|mut o| std::mem::take(&mut *o))
        .unwrap_or_default()
}

/// Lo que falla al dictar se enseña en Ajustes › Voz y dictado.
fn fallar(f: String) {
    super::con_estado(|e| e.fallo = Some(f));
}

/// **Empieza a dictar**. `Err` con lo que falta si no se puede.
pub fn empezar() -> Result<(), String> {
    if en_marcha() {
        return Ok(());
    }
    if !listo() {
        return Err("Aún no está el dictado: se baja con la voz (Ajustes › Voz y dictado).".into());
    }
    let mut c = super::altavoz::grabadora(16_000, false).ok_or(super::altavoz::SIN_MICRO)?;
    PARAR.store(false, Ordering::SeqCst);
    EN_MARCHA.store(true, Ordering::SeqCst);
    let lanzado = std::thread::Builder::new()
        .name("dictado".into())
        .spawn(move || {
            let r = escuchar(&mut c);
            MICRO.store(0, Ordering::SeqCst);
            EN_MARCHA.store(false, Ordering::SeqCst);
            if let Err(f) = r {
                fallar(f);
            }
            super::avisar();
        });
    if lanzado.is_err() {
        EN_MARCHA.store(false, Ordering::SeqCst);
        return Err("no se pudo empezar a dictar".into());
    }
    super::avisar();
    Ok(())
}

/// **Para de dictar**: lo que quedaba a medias se escribe igual.
pub fn parar() {
    PARAR.store(true, Ordering::SeqCst);
    let pid = MICRO.swap(0, Ordering::SeqCst);
    if pid != 0 {
        // SAFETY: solo manda SIGINT a la grabadora que se lanzo aqui.
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGINT);
        }
    }
}

fn escuchar(c: &mut std::process::Command) -> Result<(), String> {
    let base = super::modelo::base();
    let mut motor = pindesk_voz::tinyasr::Motor::cargar(&base, &super::modelo::par_dictado())
        .map_err(|e| e.to_string())?;
    let mut frases = motor.frases().map_err(|e| e.to_string())?;
    let mut hijo = c
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    MICRO.store(hijo.id(), Ordering::SeqCst);
    let mut salida = hijo.stdout.take().ok_or("sin micrófono")?;
    let mut b = vec![0u8; 3_200];
    let oir = |x: Vec<f32>, motor: &mut pindesk_voz::tinyasr::Motor| {
        if let Ok(d) = motor.oir(&x) {
            let t = d.texto.trim().to_string();
            if !t.is_empty() {
                if let Ok(mut o) = OIDO.lock() {
                    o.push(t);
                }
                super::avisar();
            }
        }
    };
    loop {
        if PARAR.load(Ordering::SeqCst) {
            break;
        }
        let n = match salida.read(&mut b) {
            Ok(0) | Err(_) => break,
            Ok(n) => n & !1,
        };
        let pcm: Vec<i16> = b[..n]
            .chunks_exact(2)
            .map(|x| i16::from_le_bytes([x[0], x[1]]))
            .collect();
        for (_, x) in frases.dar(&pcm) {
            oir(x, &mut motor);
        }
    }
    let _ = hijo.kill();
    let _ = hijo.wait();
    if let Some((_, x)) = frases.acabar() {
        oir(x, &mut motor);
    }
    Ok(())
}

/// Junta lo oído a lo escrito: con un espacio si hace falta, y con
/// mayúscula al empezar frase.
pub fn juntar(escrito: &str, oido: &str) -> String {
    let oido = oido.trim();
    if oido.is_empty() {
        return escrito.to_string();
    }
    let antes = escrito.trim_end();
    let empieza = antes.is_empty() || antes.ends_with(['.', '?', '!', '…', '\n']);
    let mut o = oido.to_string();
    if empieza && let Some(p) = o.chars().next() {
        o = p.to_uppercase().collect::<String>() + &o[p.len_utf8()..];
    }
    if antes.is_empty() {
        o
    } else if escrito.ends_with([' ', '\n']) {
        format!("{escrito}{o}")
    } else {
        format!("{escrito} {o}")
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_oido_se_junta_a_lo_escrito() {
        assert_eq!(juntar("", "hola qué tal"), "Hola qué tal");
        assert_eq!(juntar("Ya está.", "mañana sigo"), "Ya está. Mañana sigo");
        assert_eq!(juntar("La viga", "mide cuatro"), "La viga mide cuatro");
        assert_eq!(juntar("La viga ", "mide"), "La viga mide");
        assert_eq!(juntar("algo", "  "), "algo");
    }
}
