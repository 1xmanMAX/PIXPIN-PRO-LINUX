//! **Grabar reunión**: la clase o la reunion con el microfono, como el
//! «Grabar» de Windows, guardada como nota de voz en «Mensajes guardados»
//! (un audio del chat, que se oye en Windows y en el movil).
//!
//! En Linux graba lo que haya: PipeWire (`pw-record`), PulseAudio
//! (`parecord`) o ALSA (`arecord`), en ese orden. Parar le manda SIGINT
//! para que cierre bien el WAV, y el fichero entra en el chat con la fecha
//! en el nombre.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Instant;

use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Pintor};
use pindesk_ui::funciones::Funcion;

use super::{CABECERA, cabecera, colores};
use crate::chat;
use crate::principal::{Colores, acento_de_funcion};
use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    Boton,
}

struct EnCurso {
    hijo: Child,
    fichero: PathBuf,
    desde: Instant,
    programa: &'static str,
}

pub struct Grabar {
    raiz: PathBuf,
    c: Colores,
    grabando: Option<EnCurso>,
    zonas: Zonas<Z>,
    encima: Option<Z>,
    estado: String,
    hechas: usize,
}

/// La orden para grabar `fichero` con el primer programa que haya.
fn orden_para(fichero: &Path) -> Option<(&'static str, Command)> {
    let hay = |p: &str| {
        std::env::var_os("PATH")
            .is_some_and(|ps| std::env::split_paths(&ps).any(|d| d.join(p).is_file()))
    };
    if hay("pw-record") {
        let mut c = Command::new("pw-record");
        c.args(["--rate", "48000", "--channels", "1"]).arg(fichero);
        return Some(("PipeWire", c));
    }
    if hay("parecord") {
        let mut c = Command::new("parecord");
        c.args(["--channels=1", "--file-format=wav"]).arg(fichero);
        return Some(("PulseAudio", c));
    }
    if hay("arecord") {
        let mut c = Command::new("arecord");
        c.args(["-q", "-f", "S16_LE", "-r", "44100", "-c", "1"])
            .arg(fichero);
        return Some(("ALSA", c));
    }
    None
}

/// `mm:ss` (o `h:mm:ss`).
pub fn reloj(segundos: u64) -> String {
    let (h, m, s) = (segundos / 3600, segundos / 60 % 60, segundos % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

impl Grabar {
    pub fn nueva(raiz: PathBuf, oscuro: bool) -> Grabar {
        Grabar {
            raiz,
            c: colores(oscuro),
            grabando: None,
            zonas: Zonas::default(),
            encima: None,
            estado: "Pulsa el micrófono para empezar".into(),
            hechas: 0,
        }
    }

    fn empezar(&mut self) -> Respuesta {
        let carpeta = self.raiz.join("grabaciones");
        if let Err(e) = std::fs::create_dir_all(&carpeta) {
            self.estado = format!("No se pudo preparar la carpeta: {e}");
            return Respuesta::Repintar;
        }
        let ahora = pindesk_sistema::entorno::ahora_utc_ms();
        let (a, m, d) = ui::fecha_de_dia(ui::dia_local(ahora));
        let nombre = format!(
            "Reunión {a}-{m:02}-{d:02} {}.wav",
            ui::hora(ahora).replace(':', ".")
        );
        let fichero = carpeta.join(nombre);
        let Some((programa, mut orden)) = orden_para(&fichero) else {
            self.estado =
                "No hay con qué grabar: instala pipewire-utils, pulseaudio-utils o alsa-utils"
                    .into();
            return Respuesta::Repintar;
        };
        match orden
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(hijo) => {
                self.grabando = Some(EnCurso {
                    hijo,
                    fichero,
                    desde: Instant::now(),
                    programa,
                });
                self.estado = format!("Grabando con {programa}…");
            }
            Err(e) => self.estado = format!("No se pudo grabar: {e}"),
        }
        Respuesta::Repintar
    }

    fn parar(&mut self) -> Respuesta {
        let Some(mut g) = self.grabando.take() else {
            return Respuesta::Nada;
        };
        // SIGINT: el programa cierra el WAV con su cabecera bien puesta.
        unsafe {
            libc::kill(g.hijo.id() as i32, libc::SIGINT);
        }
        let _ = g.hijo.wait();
        let vale = std::fs::metadata(&g.fichero).is_ok_and(|m| m.len() > 44);
        if !vale {
            let _ = std::fs::remove_file(&g.fichero);
            self.estado = format!("{} no grabó nada: ¿hay micrófono?", g.programa);
            return Respuesta::Repintar;
        }
        let hecho =
            chat::guardados(&self.raiz).and_then(|id| chat::adjuntar(&self.raiz, &id, &g.fichero));
        let _ = std::fs::remove_file(&g.fichero);
        match hecho {
            Ok(_) => {
                self.hechas += 1;
                self.estado = format!(
                    "Guardada en Mensajes guardados ({})",
                    reloj(g.desde.elapsed().as_secs())
                );
                Respuesta::RefrescarTodo
            }
            Err(e) => {
                self.estado = format!("No se pudo guardar: {e}");
                Respuesta::Repintar
            }
        }
    }
}

impl Drop for Grabar {
    fn drop(&mut self) {
        // Cerrar la ventana grabando guarda lo grabado, no lo pierde.
        if self.grabando.is_some() {
            let _ = self.parar();
        }
    }
}

impl Pantalla for Grabar {
    fn fondo(&self) -> u32 {
        0
    }

    fn nombre(&self) -> &'static str {
        "grabar"
    }

    fn latido(&self) -> bool {
        self.grabando.is_some()
    }

    fn pintar(&mut self, p: &Pintor, _cx: &mut Contexto, ancho: f32, alto: f32) {
        let c = self.c;
        self.zonas.limpiar();
        p.limpiar(c.lista);
        cabecera(
            p,
            &c,
            Funcion::Grabar,
            "Clase o reunión, como nota de voz en Mensajes guardados",
            ancho,
        );
        let cy = CABECERA + (alto - CABECERA) * 0.42;
        let cx = ancho / 2.0;
        let rojo = acento_de_funcion(Funcion::Grabar);
        let radio = 58.0;
        if let Some(g) = &self.grabando {
            // Un halo que late con los segundos.
            let t = g.desde.elapsed().as_millis() as f32 / 1000.0;
            let halo = radio + 10.0 + 8.0 * (t * std::f32::consts::PI).sin().abs();
            p.circulo((cx, cy), halo, Color { a: 0.18, ..rojo });
        } else if self.encima == Some(Z::Boton) {
            p.circulo((cx, cy), radio + 8.0, Color { a: 0.12, ..rojo });
        }
        p.circulo((cx, cy), radio, rojo);
        let icono = if self.grabando.is_some() {
            &mi::STOP
        } else {
            &mi::MIC
        };
        p.icono(icono, caja(cx - 30.0, cy - 30.0, 60.0, 60.0), Color::BLANCO);
        self.zonas.poner(
            caja(cx - radio, cy - radio, radio * 2.0, radio * 2.0),
            Z::Boton,
        );
        let tiempo = self
            .grabando
            .as_ref()
            .map_or(0, |g| g.desde.elapsed().as_secs());
        let t = reloj(tiempo);
        let (w, _) = p.medir_texto(&t, 34.0);
        ui::negrita(p, &t, cx - w / 2.0, cy + radio + 24.0, 34.0, c.texto);
        ui::centrado(
            p,
            &self.estado,
            caja(0.0, cy + radio + 76.0, ancho, 20.0),
            13.0,
            c.apagado,
        );
        if self.hechas > 0 {
            ui::centrado(
                p,
                &format!("Grabadas en esta ventana: {}", self.hechas),
                caja(0.0, alto - 40.0, ancho, 20.0),
                12.0,
                c.apagado,
            );
        }
    }

    fn raton(&mut self, x: f32, y: f32) -> Respuesta {
        let z = self.zonas.en(x, y);
        if z != self.encima {
            self.encima = z;
            return Respuesta::Repintar;
        }
        Respuesta::Nada
    }

    fn pulsar(&mut self, x: f32, y: f32, _derecho: bool) -> Respuesta {
        match self.zonas.en(x, y) {
            Some(Z::Boton) if self.grabando.is_some() => self.parar(),
            Some(Z::Boton) => self.empezar(),
            None => Respuesta::Nada,
        }
    }

    fn tecla(&mut self, t: Tecla, ctrl: bool) -> Respuesta {
        match t {
            Tecla::Texto(s) if s == " " && self.grabando.is_some() => self.parar(),
            Tecla::Texto(s) if s == " " => self.empezar(),
            Tecla::Intro if self.grabando.is_some() => self.parar(),
            Tecla::Esc if self.grabando.is_none() => Respuesta::Cerrar,
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("w") => Respuesta::Cerrar,
            _ => Respuesta::Nada,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_reloj_de_la_grabacion() {
        assert_eq!(reloj(0), "00:00");
        assert_eq!(reloj(75), "01:15");
        assert_eq!(reloj(3725), "1:02:05");
    }
}
