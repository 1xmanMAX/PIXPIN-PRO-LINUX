//! **El altavoz y el micrófono** de la voz: Linux no trae una API de audio
//! que valga en todos los escritorios, así que se usa lo que haya, como en
//! «Grabar»: PipeWire (`pw-play`/`pw-record`), PulseAudio
//! (`paplay`/`parecord`) o ALSA (`aplay`/`arecord`), en ese orden.
//!
//! - Lo que sale de Pokka (24 kHz, un canal, `f32`) se le da por la entrada
//!   según sale: suena en cuanto llega y, mientras suena, se prepara lo
//!   siguiente (la tubería hace de cola).
//! - La velocidad (0,75× a 2×) se cambia **al sonar** y sin tocar el tono
//!   ([`Estirar`], WSOLA): no se vuelve a generar.
//! - Callar es al momento: se mata el reproductor.

use std::io::Write;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};

/// Si el programa está en el `PATH`.
pub fn hay(programa: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|ps| std::env::split_paths(&ps).any(|d| d.join(programa).is_file()))
}

/// El reproductor de audio en bruto, mono, a `hercios`, en `f32`.
fn reproductor(hercios: u32) -> Option<Command> {
    let r = hercios.to_string();
    if hay("pw-play") {
        let mut c = Command::new("pw-play");
        c.args(["--rate", &r, "--channels", "1", "--format", "f32", "-"]);
        return Some(c);
    }
    if hay("paplay") {
        let mut c = Command::new("paplay");
        c.arg("--raw")
            .arg(format!("--rate={r}"))
            .args(["--channels=1", "--format=float32le"]);
        return Some(c);
    }
    if hay("aplay") {
        let mut c = Command::new("aplay");
        c.args([
            "-q", "-t", "raw", "-f", "FLOAT_LE", "-r", &r, "-c", "1", "-",
        ]);
        return Some(c);
    }
    None
}

/// **La grabadora** en bruto, mono, a `hercios`: en `f32` o en 16 bits.
pub fn grabadora(hercios: u32, flotante: bool) -> Option<Command> {
    let r = hercios.to_string();
    if hay("pw-record") {
        let mut c = Command::new("pw-record");
        c.args(["--rate", &r, "--channels", "1", "--format"])
            .arg(if flotante { "f32" } else { "s16" })
            .arg("-");
        return Some(c);
    }
    if hay("parecord") {
        let mut c = Command::new("parecord");
        c.arg("--raw")
            .arg(format!("--rate={r}"))
            .arg("--channels=1")
            .arg(if flotante {
                "--format=float32le"
            } else {
                "--format=s16le"
            });
        return Some(c);
    }
    if hay("arecord") {
        let mut c = Command::new("arecord");
        c.args(["-q", "-t", "raw", "-f"])
            .arg(if flotante { "FLOAT_LE" } else { "S16_LE" })
            .args(["-r", &r, "-c", "1", "-"]);
        return Some(c);
    }
    None
}

/// Lo que dice si no hay con qué.
pub const SIN_ALTAVOZ: &str =
    "No hay con qué sonar: instala pipewire-bin, pulseaudio-utils o alsa-utils.";
pub const SIN_MICRO: &str =
    "No hay con qué grabar: instala pipewire-bin, pulseaudio-utils o alsa-utils.";

enum Salida {
    Proceso(Child, ChildStdin),
    /// Para probar sin altavoz (`PINDESK_ALTAVOZ=<fichero>`): lo que sonaría.
    Fichero(std::fs::File),
}

/// **Lo que suena ahora.**
pub struct Altavoz {
    salida: Salida,
    estirar: Estirar,
}

impl Altavoz {
    /// Abre el altavoz a 24 kHz con esa velocidad.
    pub fn abrir(velocidad: f32) -> Result<Altavoz, String> {
        let estirar = Estirar::nuevo(velocidad);
        if let Some(f) = std::env::var_os("PINDESK_ALTAVOZ") {
            let f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(Path::new(&f))
                .map_err(|e| e.to_string())?;
            return Ok(Altavoz {
                salida: Salida::Fichero(f),
                estirar,
            });
        }
        let mut c = reproductor(voz_pokka::HERCIOS as u32).ok_or(SIN_ALTAVOZ)?;
        let mut hijo = c
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let entrada = hijo.stdin.take().ok_or("sin entrada")?;
        Ok(Altavoz {
            salida: Salida::Proceso(hijo, entrada),
            estirar,
        })
    }

    /// El proceso que suena (para callarlo desde otro hilo).
    pub fn pid(&self) -> Option<u32> {
        match &self.salida {
            Salida::Proceso(h, _) => Some(h.id()),
            Salida::Fichero(_) => None,
        }
    }

    /// Más audio. `false` si el altavoz ya no está (lo han callado).
    pub fn dar(&mut self, pcm: &[f32]) -> bool {
        let x = self.estirar.dar(pcm);
        self.escribir(&x)
    }

    fn escribir(&mut self, x: &[f32]) -> bool {
        if x.is_empty() {
            return true;
        }
        let b: Vec<u8> = x.iter().flat_map(|v| v.to_le_bytes()).collect();
        match &mut self.salida {
            Salida::Proceso(_, e) => e.write_all(&b).is_ok(),
            Salida::Fichero(f) => f.write_all(&b).is_ok(),
        }
    }

    /// Lo que queda, y espera a que acabe de sonar.
    pub fn acabar(mut self) {
        let x = self.estirar.acabar();
        self.escribir(&x);
        if let Salida::Proceso(mut h, e) = self.salida {
            drop(e);
            let _ = h.wait();
        }
    }
}

/// Calla al momento el proceso `pid` (el reproductor).
pub fn matar(pid: u32) {
    // SAFETY: `kill` solo manda una señal a un proceso; un pid que ya no
    // existe da error y no pasa nada.
    unsafe {
        libc::kill(pid as libc::pid_t, libc::SIGKILL);
    }
}

/// **Cambiar la velocidad sin tocar el tono** (WSOLA): se toman trozos de
/// 40 ms del audio, un poco antes o después de donde tocaría para que casen
/// con lo anterior, y se solapan a la mitad. A 1× no toca nada.
pub struct Estirar {
    velocidad: f64,
    /// La entrada que aún hace falta; `base` es la muestra de su principio.
    ent: Vec<f32>,
    base: usize,
    /// El siguiente trozo (su número) y dónde acabó el anterior.
    k: usize,
    antes: Option<usize>,
    /// Lo que aún se suma del trozo anterior.
    cola: Vec<f32>,
}

const N: usize = 960;
const SALTO: usize = N / 2;
const BUSCAR: usize = 240;

impl Estirar {
    pub fn nuevo(velocidad: f32) -> Estirar {
        Estirar {
            velocidad: f64::from(velocidad.clamp(0.5, 2.5)),
            ent: Vec::new(),
            base: 0,
            k: 0,
            antes: None,
            cola: vec![0.0; N - SALTO],
        }
    }

    fn igual(&self) -> bool {
        (self.velocidad - 1.0).abs() < 1e-3
    }

    fn ventana(i: usize) -> f32 {
        let x = std::f32::consts::PI * 2.0 * i as f32 / N as f32;
        0.5 - 0.5 * x.cos()
    }

    /// Más audio; lo que ya se puede sonar.
    pub fn dar(&mut self, pcm: &[f32]) -> Vec<f32> {
        if self.igual() {
            return pcm.to_vec();
        }
        self.ent.extend_from_slice(pcm);
        let mut sale = Vec::new();
        loop {
            let ideal = (self.k as f64 * SALTO as f64 * self.velocidad) as usize;
            // Hace falta lo de la busqueda entera.
            if ideal + BUSCAR + N > self.base + self.ent.len() {
                break;
            }
            let x = self.elegir(ideal);
            self.sumar(x, &mut sale);
        }
        // Lo que ya no se va a mirar.
        let ideal = (self.k as f64 * SALTO as f64 * self.velocidad) as usize;
        let minimo = ideal
            .saturating_sub(BUSCAR)
            .min(self.antes.map_or(usize::MAX, |a| a + SALTO));
        if minimo > self.base {
            let quitar = (minimo - self.base).min(self.ent.len());
            self.ent.drain(..quitar);
            self.base += quitar;
        }
        sale
    }

    /// Dónde tomar el trozo: cerca de `ideal`, lo que mejor case con la
    /// continuación natural del anterior.
    fn elegir(&self, ideal: usize) -> usize {
        let Some(a) = self.antes else {
            return ideal;
        };
        let natural = a + SALTO;
        let de = |i: usize| {
            self.ent
                .get(i.wrapping_sub(self.base))
                .copied()
                .unwrap_or(0.0)
        };
        let desde = ideal.saturating_sub(BUSCAR).max(self.base);
        let mut mejor = (ideal, f32::MIN);
        let mut x = desde;
        while x <= ideal + BUSCAR {
            let mut s = 0.0f32;
            for j in (0..N / 2).step_by(4) {
                s += de(x + j) * de(natural + j);
            }
            if s > mejor.1 {
                mejor = (x, s);
            }
            x += 8;
        }
        mejor.0
    }

    fn sumar(&mut self, x: usize, sale: &mut Vec<f32>) {
        let de = |i: usize| {
            self.ent
                .get(i.wrapping_sub(self.base))
                .copied()
                .unwrap_or(0.0)
        };
        let trozo: Vec<f32> = (0..N).map(|i| de(x + i) * Self::ventana(i)).collect();
        // Lo del anterior más la primera mitad de este ya es definitivo.
        for (i, v) in trozo.iter().take(SALTO).enumerate() {
            sale.push(self.cola[i] + v);
        }
        self.cola = trozo[SALTO..].to_vec();
        self.antes = Some(x);
        self.k += 1;
    }

    /// Lo que queda al acabar.
    pub fn acabar(&mut self) -> Vec<f32> {
        if self.igual() {
            return Vec::new();
        }
        let mut sale = self.dar(&vec![0.0; N + BUSCAR]);
        sale.extend(std::mem::take(&mut self.cola));
        sale
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn mas_deprisa_dura_menos_y_a_1x_no_toca_nada() {
        let seno: Vec<f32> = (0..48_000)
            .map(|i| (i as f32 * 2.0 * std::f32::consts::PI * 220.0 / 24_000.0).sin() * 0.5)
            .collect();
        let mut igual = Estirar::nuevo(1.0);
        assert_eq!(igual.dar(&seno), seno);
        assert!(igual.acabar().is_empty());
        for v in [1.5f32, 2.0, 0.75] {
            let mut e = Estirar::nuevo(v);
            let mut x = Vec::new();
            for t in seno.chunks(3_000) {
                x.extend(e.dar(t));
            }
            x.extend(e.acabar());
            let esperado = seno.len() as f32 / v;
            assert!(
                (x.len() as f32 - esperado).abs() < 3_000.0,
                "{v}: {} frente a {esperado}",
                x.len()
            );
            // Suena igual de fuerte: la suma de ventanas no hace baches.
            let pico = x[2_000..x.len() - 2_000]
                .iter()
                .fold(0.0f32, |m, y| m.max(y.abs()));
            assert!(pico > 0.35 && pico < 0.65, "{v}: pico {pico}");
        }
    }
}
