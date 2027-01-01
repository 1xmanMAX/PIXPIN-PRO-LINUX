//! **Ajustes › Voz y dictado** (`VozEnAjustes.swift` del iPad): con qué voz
//! habla PinDesk (la suya o la del sistema), bajarla o borrarla, elegir
//! mujer u hombre o una copiada, la velocidad, y **copiar una voz** con la
//! casilla de permiso obligatoria.

use std::io::Read;
use std::process::{Child, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use pindesk_render::icono::material as mi;
use pindesk_render::{Pintor, RectF};

use super::{altavoz, dictado, modelo};
use crate::funciones::{boton, campo, colores};
use crate::principal::Colores;
use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    DePinDesk,
    DelSistema,
    Bajar,
    AhoraNo,
    Cancelar,
    Borrar,
    /// Medir otra vez con cuantos nucleos va mejor.
    Medir,
    /// El acento en ingles: Estados Unidos o Reino Unido.
    Acento(bool),
    /// Cambiar el nombre de una copiada, y el campo mientras.
    Renombrar(usize),
    NuevoNombre,
    Creditos,
    Voz(usize),
    Oir(usize),
    Quitar(usize),
    Menos,
    Mas,
    CopiarVoz,
    // Copiar una voz.
    Nombre,
    Grabar,
    Permiso,
    Volver,
    Copiar,
}

/// La frase que se lee para copiar la voz (la del iPad).
pub const FRASE: &str = "«Hola, esta es mi voz. Mañana revisamos la obra temprano y después te cuento, con calma, todo lo que falta por terminar esta semana.»";

struct Grabando {
    hijo: Child,
    desde: Instant,
}

struct Copia {
    nombre: String,
    permiso: bool,
    grabando: Option<Grabando>,
    /// Lo grabado (24 kHz), que llena el hilo que lee el micrófono.
    audio: Arc<Mutex<Vec<f32>>>,
    aviso: Option<String>,
}

pub struct VozAjustes {
    c: Colores,
    zonas: Zonas<Z>,
    encima: Option<Z>,
    copia: Option<Copia>,
    /// Las voces pintadas (id, nombre, si es copiada): lo que dicen las
    /// zonas `Voz(k)`.
    voces: Vec<(String, String, bool)>,
    /// La copiada a la que se le cambia el nombre (id, lo escrito).
    renombrando: Option<(String, String)>,
}

/// La rapidez medida, como en el iPad y en Windows (`afinado.json`).
fn rapidez() -> String {
    let base = modelo::base();
    let mb = modelo::megas(modelo::ocupa(&base));
    let Some(a) = pindesk_voz::pokka::afinado(&base) else {
        return format!("Bajada: {mb}");
    };
    let nucleos = if a.nucleos == 1 {
        "núcleo"
    } else {
        "núcleos"
    };
    if a.veces < pindesk_voz::pokka::VECES_MINIMAS {
        return format!(
            "{mb} · este equipo va justo ({:.1}×): habla la del sistema",
            a.veces
        );
    }
    format!(
        "{mb} · {:.1} veces más rápida que al hablar, con {} {nucleos}",
        a.veces, a.nucleos
    )
}

fn segundos(n: usize) -> f32 {
    n as f32 / voz_pokka::HERCIOS as f32
}

impl VozAjustes {
    pub fn nueva(oscuro: bool) -> VozAjustes {
        VozAjustes {
            c: colores(oscuro),
            zonas: Zonas::default(),
            encima: None,
            copia: None,
            voces: Vec::new(),
            renombrando: None,
        }
    }

    fn sobre(&self, z: Z) -> bool {
        self.encima == Some(z)
    }

    /// Una fila para elegir (con su círculo marcado o no).
    #[allow(clippy::too_many_arguments)]
    fn fila(
        &mut self,
        p: &Pintor,
        x: f32,
        y: f32,
        w: f32,
        puesta: bool,
        nombre: &str,
        detalle: &str,
        z: Z,
    ) -> f32 {
        let c = self.c;
        let r = caja(x, y, w, 52.0);
        if self.sobre(z) {
            p.rellenar_redondeado(r, 10.0, c.fila_sobre);
        }
        let icono = if puesta {
            &mi::CHECK_CIRCLE
        } else {
            &mi::CHECK_BOX_OUTLINE_BLANK
        };
        ui::icono_en(
            p,
            icono,
            caja(r.x + 6.0, r.y, 32.0, 52.0),
            22.0,
            if puesta { c.enviar } else { c.apagado },
        );
        p.texto(nombre, r.x + 46.0, r.y + 8.0, 14.0, c.texto);
        p.texto_linea(detalle, r.x + 46.0, r.y + 28.0, 12.0, w - 56.0, c.apagado);
        self.zonas.poner(r, z);
        y + 56.0
    }

    fn un_boton(
        &mut self,
        p: &Pintor,
        r: RectF,
        icono: Option<&pindesk_render::icono::Icono>,
        texto: &str,
        fuerte: bool,
        z: Z,
    ) {
        let s = self.sobre(z);
        boton(p, &self.c, r, icono, texto, fuerte, s);
        self.zonas.poner(r, z);
    }

    fn pintar_ajustes(&mut self, p: &Pintor, ancho: f32, alto: f32) {
        let c = self.c;
        let a = super::ajustes();
        let e = super::estado();
        let (x, w) = (20.0, (ancho - 40.0).min(560.0));
        ui::negrita(p, "Voz y dictado", x, 16.0, 20.0, c.texto);
        p.texto_linea(
            "Con ella habla la IA y lee tus mensajes. Se dicta con TinyASR.",
            x,
            44.0,
            12.0,
            w,
            c.apagado,
        );
        let mut y = 76.0;
        let faltan = modelo::falta_bajar(&modelo::base());
        // La pregunta, una vez (manual, §3).
        if super::hay_que_preguntar() {
            let r = caja(x, y, w, 96.0);
            p.rellenar_redondeado(r, 12.0, c.buscador);
            ui::negrita(
                p,
                "¿Bajar la voz de PinDesk?",
                r.x + 14.0,
                r.y + 12.0,
                15.0,
                c.texto,
            );
            p.texto_linea(
                &format!(
                    "Una vez, {}: la voz y el dictado, sin internet después.",
                    modelo::megas(faltan)
                ),
                r.x + 14.0,
                r.y + 36.0,
                12.0,
                w - 28.0,
                c.apagado,
            );
            self.un_boton(
                p,
                caja(r.x + 14.0, r.y + 58.0, 120.0, 30.0),
                Some(&mi::FILE_DOWNLOAD),
                "Bajar",
                true,
                Z::Bajar,
            );
            self.un_boton(
                p,
                caja(r.x + 144.0, r.y + 58.0, 110.0, 30.0),
                None,
                "Ahora no",
                false,
                Z::AhoraNo,
            );
            y += 108.0;
        }
        y = self.fila(
            p,
            x,
            y,
            w,
            a.pindesk,
            "La de PinDesk",
            "Natural, sin internet y sin mandar nada a nadie.",
            Z::DePinDesk,
        );
        y = self.fila(
            p,
            x,
            y,
            w,
            !a.pindesk,
            "La del sistema",
            "speech-dispatcher (spd-say), si lo tienes.",
            Z::DelSistema,
        );
        y += 6.0;
        if a.pindesk {
            if let Some(b) = e.bajando {
                let r = caja(x + 46.0, y + 8.0, w - 160.0, 8.0);
                p.rellenar_redondeado(r, 4.0, c.buscador);
                p.rellenar_redondeado(caja(r.x, r.y, r.ancho * b, r.alto), 4.0, c.enviar);
                p.texto(
                    &format!("Bajando la voz… {} %", (b * 100.0) as u32),
                    r.x,
                    y + 22.0,
                    12.0,
                    c.apagado,
                );
                self.un_boton(
                    p,
                    caja(x + w - 104.0, y, 104.0, 30.0),
                    None,
                    "Cancelar",
                    false,
                    Z::Cancelar,
                );
                y += 48.0;
            } else if super::lista() {
                let t = if e.afinando {
                    "Midiendo este equipo…".to_string()
                } else {
                    rapidez()
                };
                ui::icono_en(
                    p,
                    &mi::CHECK,
                    caja(x + 46.0, y, 18.0, 30.0),
                    16.0,
                    c.apagado,
                );
                p.texto_linea(&t, x + 68.0, y + 8.0, 12.0, w - 300.0, c.apagado);
                if !e.afinando {
                    self.un_boton(
                        p,
                        caja(x + w - 214.0, y, 104.0, 30.0),
                        Some(&mi::SPEED),
                        "Medir",
                        false,
                        Z::Medir,
                    );
                }
                self.un_boton(
                    p,
                    caja(x + w - 104.0, y, 104.0, 30.0),
                    Some(&mi::DELETE),
                    "Borrar",
                    false,
                    Z::Borrar,
                );
                y += 42.0;
                // Las voces.
                p.rellenar(caja(x, y, w, 1.0), c.separador);
                y += 8.0;
                let mut voces: Vec<(String, String, bool)> = vec![
                    ("mujer".into(), "Mujer".into(), false),
                    ("hombre".into(), "Hombre".into(), false),
                ];
                voces.extend(
                    super::copiadas()
                        .into_iter()
                        .map(|v| (v.id, v.nombre, true)),
                );
                let sonando = e.hablando.clone();
                self.voces = voces.clone();
                for (k, (id, nombre, copiada)) in voces.into_iter().enumerate() {
                    let r = caja(x, y, w, 40.0);
                    let z = Z::Voz(k);
                    if self.sobre(z) {
                        p.rellenar_redondeado(r, 8.0, c.fila_sobre);
                    }
                    if a.voz == id {
                        ui::icono_en(
                            p,
                            &mi::CHECK,
                            caja(r.x + 8.0, r.y, 24.0, 40.0),
                            18.0,
                            c.enviar,
                        );
                    }
                    let editando = self
                        .renombrando
                        .as_ref()
                        .filter(|(i, _)| *i == id)
                        .map(|(_, t)| t.clone());
                    if let Some(t) = editando {
                        let f = caja(r.x + 40.0, r.y + 3.0, w - 180.0, 34.0);
                        campo(p, &c, f, &t, "Nombre de esta voz copiada", true);
                        self.zonas.poner(f, Z::NuevoNombre);
                    } else {
                        p.texto_linea(&nombre, r.x + 46.0, r.y + 11.0, 14.0, w - 190.0, c.texto);
                        self.zonas.poner(caja(r.x, r.y, w - 130.0, 40.0), z);
                    }
                    let oir = caja(r.x + w - 40.0, r.y + 2.0, 36.0, 36.0);
                    let z = Z::Oir(k);
                    if self.sobre(z) {
                        p.circulo((oir.x + 18.0, oir.y + 18.0), 17.0, c.fila_sobre);
                    }
                    let suena = sonando.as_deref() == Some(&format!("oir:{id}"));
                    ui::icono_en(
                        p,
                        if suena { &mi::STOP } else { &mi::PLAY_ARROW },
                        oir,
                        22.0,
                        c.texto,
                    );
                    self.zonas.poner(oir, z);
                    if copiada {
                        let q = caja(oir.x - 40.0, oir.y, 36.0, 36.0);
                        let z = Z::Quitar(k);
                        if self.sobre(z) {
                            p.circulo((q.x + 18.0, q.y + 18.0), 17.0, c.fila_sobre);
                        }
                        ui::icono_en(p, &mi::DELETE, q, 20.0, c.apagado);
                        self.zonas.poner(q, z);
                        let n = caja(q.x - 40.0, q.y, 36.0, 36.0);
                        let z = Z::Renombrar(k);
                        if self.sobre(z) {
                            p.circulo((n.x + 18.0, n.y + 18.0), 17.0, c.fila_sobre);
                        }
                        ui::icono_en(p, &mi::EDIT, n, 20.0, c.apagado);
                        self.zonas.poner(n, z);
                    }
                    y += 40.0;
                }
                self.un_boton(
                    p,
                    caja(x, y + 4.0, 190.0, 32.0),
                    Some(&mi::RECORD_VOICE_OVER),
                    "Copiar una voz…",
                    false,
                    Z::CopiarVoz,
                );
                y += 48.0;
            } else {
                self.un_boton(
                    p,
                    caja(x + 46.0, y, 260.0, 32.0),
                    Some(&mi::FILE_DOWNLOAD),
                    &format!("Bajar la voz ({})", modelo::megas(faltan)),
                    true,
                    Z::Bajar,
                );
                p.texto(
                    "Mientras no esté, habla la del sistema.",
                    x + 46.0,
                    y + 40.0,
                    12.0,
                    c.apagado,
                );
                y += 64.0;
            }
        }
        // La velocidad: al sonar, sin tocar el tono.
        p.rellenar(caja(x, y, w, 1.0), c.separador);
        y += 12.0;
        p.texto("Velocidad", x + 6.0, y + 7.0, 14.0, c.texto);
        self.un_boton(
            p,
            caja(x + w - 140.0, y, 36.0, 32.0),
            None,
            "−",
            false,
            Z::Menos,
        );
        ui::centrado(
            p,
            &format!("{:.2}×", a.velocidad).replace('.', ","),
            caja(x + w - 100.0, y, 60.0, 32.0),
            14.0,
            c.texto,
        );
        self.un_boton(
            p,
            caja(x + w - 36.0, y, 36.0, 32.0),
            None,
            "+",
            false,
            Z::Mas,
        );
        y += 46.0;
        // El acento en ingles (Android 0.296 y Windows 0.25.60).
        p.texto("Acento en inglés", x + 6.0, y + 7.0, 14.0, c.texto);
        let gb = a.acento_gb;
        let (wus, wgb) = (140.0, 124.0);
        self.un_boton(
            p,
            caja(x + w - wus - wgb - 8.0, y, wus, 32.0),
            None,
            "Estados Unidos",
            !gb,
            Z::Acento(false),
        );
        self.un_boton(
            p,
            caja(x + w - wgb, y, wgb, 32.0),
            None,
            "Reino Unido",
            gb,
            Z::Acento(true),
        );
        y += 46.0;
        let dicta = if dictado::listo() {
            "Dictar: con TinyASR, en este equipo. El micrófono de la caja."
        } else {
            "Dictar: TinyASR se baja junto con la voz."
        };
        ui::icono_en(p, &mi::MIC, caja(x + 6.0, y, 24.0, 24.0), 18.0, c.apagado);
        p.texto_linea(dicta, x + 36.0, y + 4.0, 12.0, w - 40.0, c.apagado);
        y += 30.0;
        if let Some(f) = &e.fallo {
            p.texto_linea(f, x + 6.0, y, 12.0, w - 12.0, ui::rgb(0xd03a2e));
        }
        // Los creditos: Pokka y las personas que prestaron su voz.
        p.texto_linea(
            "Pokka TTS, de Ben Gubler, y las personas que prestaron su voz.",
            x,
            alto - 30.0,
            11.0,
            w - 130.0,
            c.apagado,
        );
        self.un_boton(
            p,
            caja(x + w - 120.0, alto - 40.0, 120.0, 30.0),
            None,
            "Créditos",
            false,
            Z::Creditos,
        );
    }

    fn pintar_copia(&mut self, p: &Pintor, ancho: f32, _alto: f32) {
        let c = self.c;
        let (x, w) = (20.0, (ancho - 40.0).min(560.0));
        let Some(k) = &self.copia else { return };
        let (nombre, permiso, aviso) = (k.nombre.clone(), k.permiso, k.aviso.clone());
        let grabado = k.audio.lock().map(|a| a.len()).unwrap_or(0);
        let en_marcha = k.grabando.as_ref().map(|g| g.desde.elapsed().as_secs_f32());
        let copiando = super::estado().copiando;
        ui::negrita(p, "Copiar una voz", x, 16.0, 20.0, c.texto);
        let mut y = 52.0;
        for l in partir(FRASE, p, 14.0, w) {
            p.texto(&l, x, y, 14.0, c.texto);
            y += 20.0;
        }
        y += 10.0;
        let r = caja(x, y, w, 38.0);
        campo(p, &c, r, &nombre, "Nombre (p. ej. Mi voz)", true);
        self.zonas.poner(r, Z::Nombre);
        y += 52.0;
        let t = match en_marcha {
            Some(s) => format!("Parar ({s:.0} s)"),
            None if grabado > 0 => format!("Volver a grabar ({:.0} s grabados)", segundos(grabado)),
            None => "Grabar leyendo la frase".into(),
        };
        let icono = if en_marcha.is_some() {
            &mi::STOP
        } else {
            &mi::MIC
        };
        self.un_boton(
            p,
            caja(x, y, 280.0, 34.0),
            Some(icono),
            &t,
            en_marcha.is_none() && grabado == 0,
            Z::Grabar,
        );
        y += 44.0;
        p.texto_linea(
            "De 5 a 10 segundos, una sola persona y sin ruido. También copia el ritmo y el tono.",
            x,
            y,
            12.0,
            w,
            c.apagado,
        );
        y += 30.0;
        let r = caja(x, y, w, 36.0);
        if self.sobre(Z::Permiso) {
            p.rellenar_redondeado(r, 8.0, c.fila_sobre);
        }
        let i = if permiso {
            &mi::CHECK_BOX
        } else {
            &mi::CHECK_BOX_OUTLINE_BLANK
        };
        ui::icono_en(
            p,
            i,
            caja(r.x + 4.0, r.y, 28.0, 36.0),
            22.0,
            if permiso { c.enviar } else { c.texto },
        );
        p.texto(
            "Es mi voz, o tengo permiso de su dueño",
            r.x + 40.0,
            r.y + 9.0,
            14.0,
            c.texto,
        );
        self.zonas.poner(r, Z::Permiso);
        y += 42.0;
        p.texto(
            "Se hace en este equipo y de aquí no sale.",
            x,
            y,
            12.0,
            c.apagado,
        );
        y += 30.0;
        self.un_boton(
            p,
            caja(x, y, 120.0, 34.0),
            None,
            "Cancelar",
            false,
            Z::Volver,
        );
        let vale = puede_copiar(grabado, permiso, en_marcha.is_some()) && !copiando;
        let t = if copiando { "Copiando…" } else { "Copiar" };
        let r = caja(x + 132.0, y, 140.0, 34.0);
        boton(p, &c, r, None, t, vale, vale && self.sobre(Z::Copiar));
        if vale {
            self.zonas.poner(r, Z::Copiar);
        }
        y += 46.0;
        if let Some(a) = aviso {
            p.texto_linea(&a, x, y, 12.0, w, ui::rgb(0xd03a2e));
        }
    }

    fn grabar(&mut self) -> Respuesta {
        let Some(k) = &mut self.copia else {
            return Respuesta::Nada;
        };
        if let Some(mut g) = k.grabando.take() {
            let _ = g.hijo.kill();
            let _ = g.hijo.wait();
            return Respuesta::Repintar;
        }
        let Some(mut orden) = altavoz::grabadora(voz_pokka::HERCIOS as u32, true) else {
            k.aviso = Some(altavoz::SIN_MICRO.into());
            return Respuesta::Repintar;
        };
        match orden
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(mut hijo) => {
                let audio = k.audio.clone();
                if let Ok(mut a) = audio.lock() {
                    a.clear();
                }
                if let Some(mut salida) = hijo.stdout.take() {
                    std::thread::spawn(move || {
                        let mut b = vec![0u8; 4_800];
                        let tope = voz_pokka::HERCIOS * 10;
                        while let Ok(n) = salida.read(&mut b) {
                            if n == 0 {
                                break;
                            }
                            let Ok(mut a) = audio.lock() else { break };
                            a.extend(
                                b[..n & !3]
                                    .chunks_exact(4)
                                    .map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]])),
                            );
                            if a.len() >= tope {
                                a.truncate(tope);
                                break;
                            }
                        }
                    });
                }
                k.aviso = None;
                k.grabando = Some(Grabando {
                    hijo,
                    desde: Instant::now(),
                });
            }
            Err(e) => k.aviso = Some(format!("No se pudo grabar: {e}")),
        }
        Respuesta::Repintar
    }

    fn copiar(&mut self) -> Respuesta {
        let Some(k) = &mut self.copia else {
            return Respuesta::Nada;
        };
        let audio = k.audio.lock().map(|a| a.clone()).unwrap_or_default();
        if !puede_copiar(audio.len(), k.permiso, k.grabando.is_some()) {
            return Respuesta::Nada;
        }
        let nombre = if k.nombre.trim().is_empty() {
            format!("Voz {}", super::copiadas().len() + 1)
        } else {
            k.nombre.trim().to_string()
        };
        super::copiar(audio, &nombre);
        self.copia = None;
        Respuesta::Repintar
    }

    /// La voz de una zona `Voz`/`Oir`/`Quitar`.
    fn voz(&self, z: Z) -> Option<&(String, String, bool)> {
        match z {
            Z::Voz(k) | Z::Oir(k) | Z::Quitar(k) | Z::Renombrar(k) => self.voces.get(k),
            _ => None,
        }
    }

    fn pulsar_en(&mut self, z: Z) -> Respuesta {
        match z {
            Z::DePinDesk => {
                super::callar();
                super::cambiar(|a| a.pindesk = true);
            }
            Z::DelSistema => {
                super::callar();
                super::cambiar(|a| a.pindesk = false);
            }
            Z::Bajar => {
                super::cambiar(|a| a.pindesk = true);
                super::contestar(true);
            }
            Z::AhoraNo => super::contestar(false),
            Z::Cancelar => super::cancelar_bajada(),
            Z::Borrar => super::borrar(),
            Z::Voz(_) | Z::Oir(_) | Z::Quitar(_) | Z::Renombrar(_) if self.voz(z).is_none() => {}
            Z::Medir => super::afinar(),
            Z::Acento(gb) => {
                super::callar();
                super::cambiar(|a| a.acento_gb = gb);
            }
            Z::Renombrar(k) => {
                let (id, nombre, _) = self.voces[k].clone();
                self.renombrando = Some((id, nombre));
            }
            Z::NuevoNombre => {}
            Z::Creditos => return creditos(),
            Z::Voz(k) => {
                let id = self.voces[k].0.clone();
                super::cambiar(|a| a.voz = id);
            }
            Z::Oir(k) => {
                let id = self.voces[k].0.clone();
                let clave = format!("oir:{id}");
                if super::hablando().as_deref() == Some(&clave) {
                    super::callar();
                } else {
                    super::cambiar(|a| a.voz = id);
                    let t = if super::idioma() == "en" {
                        "Hi, this is how I sound. The beam is 4.25 m long."
                    } else {
                        "Hola, así sueno. La viga mide 4,25 m y mañana a las 9:30 te llamo."
                    };
                    super::decir(&clave, t);
                }
            }
            Z::Quitar(k) => {
                let id = self.voces[k].0.clone();
                super::callar();
                super::quitar_copiada(&id);
            }
            Z::Menos | Z::Mas => {
                let paso = if z == Z::Mas { 0.25 } else { -0.25 };
                super::cambiar(|a| a.velocidad = (a.velocidad + paso).clamp(0.75, 2.0));
            }
            Z::CopiarVoz => {
                super::callar();
                self.copia = Some(Copia {
                    nombre: String::new(),
                    permiso: false,
                    grabando: None,
                    audio: Arc::new(Mutex::new(Vec::new())),
                    aviso: None,
                });
            }
            Z::Nombre => {}
            Z::Grabar => return self.grabar(),
            Z::Permiso => {
                if let Some(k) = &mut self.copia {
                    k.permiso = !k.permiso;
                }
            }
            Z::Volver => {
                if let Some(mut k) = self.copia.take()
                    && let Some(g) = &mut k.grabando
                {
                    let _ = g.hijo.kill();
                    let _ = g.hijo.wait();
                }
            }
            Z::Copiar => return self.copiar(),
        }
        Respuesta::Repintar
    }
}

/// **Los creditos de la voz**: los de las voces que trae (CC BY 4.0 obliga a
/// nombrar a sus autores), a un fichero que se abre con su programa.
fn creditos() -> Respuesta {
    const CREDITOS: &str = include_str!("../../../../librerias/voz-pokka/voces/CREDITOS.md");
    let f = modelo::base().join("CREDITOS-voz.md");
    let texto = format!(
        "{CREDITOS}\n# Pokka TTS\n\nBen Gubler, <https://github.com/bgub/pokka>, Apache-2.0.\n\n# TinyASR\n\n<https://github.com/dkaraush/tinyasr>, Apache-2.0.\n"
    );
    let _ = std::fs::create_dir_all(modelo::base());
    match std::fs::write(&f, texto) {
        Ok(()) => Respuesta::AbrirFuera(f),
        Err(e) => Respuesta::Avisar("Créditos".into(), e.to_string()),
    }
}

/// Para copiar hacen falta 5 segundos grabados, la casilla marcada y no
/// estar grabando.
fn puede_copiar(muestras: usize, permiso: bool, grabando: bool) -> bool {
    permiso && !grabando && segundos(muestras) >= 5.0
}

/// Parte un texto en líneas que quepan en `ancho`.
fn partir(t: &str, p: &Pintor, tam: f32, ancho: f32) -> Vec<String> {
    let mut v = Vec::new();
    let mut l = String::new();
    for pal in t.split_whitespace() {
        let prueba = if l.is_empty() {
            pal.to_string()
        } else {
            format!("{l} {pal}")
        };
        if p.medir_texto(&prueba, tam).0 > ancho && !l.is_empty() {
            v.push(std::mem::take(&mut l));
            l = pal.to_string();
        } else {
            l = prueba;
        }
    }
    if !l.is_empty() {
        v.push(l);
    }
    v
}

impl Drop for VozAjustes {
    fn drop(&mut self) {
        if let Some(k) = &mut self.copia
            && let Some(g) = &mut k.grabando
        {
            let _ = g.hijo.kill();
            let _ = g.hijo.wait();
        }
    }
}

impl Pantalla for VozAjustes {
    fn fondo(&self) -> u32 {
        0
    }

    fn nombre(&self) -> &'static str {
        "voz"
    }

    fn latido(&self) -> bool {
        super::estado().bajando.is_some()
            || self.copia.as_ref().is_some_and(|k| k.grabando.is_some())
    }

    fn pintar(&mut self, p: &Pintor, _cx: &mut Contexto, ancho: f32, alto: f32) {
        self.zonas.limpiar();
        p.limpiar(self.c.lista);
        // La grabadora para sola a los 10 s.
        if let Some(k) = &mut self.copia
            && k.grabando.is_some()
            && k.audio
                .lock()
                .is_ok_and(|a| a.len() >= voz_pokka::HERCIOS * 10)
            && let Some(mut g) = k.grabando.take()
        {
            let _ = g.hijo.kill();
            let _ = g.hijo.wait();
        }
        if self.copia.is_some() {
            self.pintar_copia(p, ancho, alto);
        } else {
            self.pintar_ajustes(p, ancho, alto);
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

    fn pulsar(&mut self, x: f32, y: f32, derecho: bool) -> Respuesta {
        match self.zonas.en(x, y) {
            Some(z) if !derecho => self.pulsar_en(z),
            _ => Respuesta::Nada,
        }
    }

    fn tecla(&mut self, t: Tecla, ctrl: bool) -> Respuesta {
        if let Some((id, nombre)) = &mut self.renombrando {
            match t {
                Tecla::Texto(s) if !ctrl => {
                    if nombre.chars().count() < 40 {
                        nombre.push_str(&s);
                    }
                }
                Tecla::Borrar => {
                    nombre.pop();
                }
                Tecla::Intro => {
                    if !nombre.trim().is_empty() {
                        let _ = pindesk_voz::pokka::renombrar_copiada(&modelo::base(), id, nombre);
                    }
                    self.renombrando = None;
                }
                Tecla::Esc => self.renombrando = None,
                _ => return Respuesta::Nada,
            }
            return Respuesta::Repintar;
        }
        if let Some(k) = &mut self.copia {
            match t {
                Tecla::Texto(s) if !ctrl => {
                    if k.nombre.chars().count() < 40 {
                        k.nombre.push_str(&s);
                    }
                    return Respuesta::Repintar;
                }
                Tecla::Borrar => {
                    k.nombre.pop();
                    return Respuesta::Repintar;
                }
                Tecla::Esc => return self.pulsar_en(Z::Volver),
                Tecla::Intro => return self.copiar(),
                _ => {}
            }
        }
        match t {
            Tecla::Esc => Respuesta::Cerrar,
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("w") => Respuesta::Cerrar,
            _ => Respuesta::Nada,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_permiso_no_se_copia() {
        let cinco = voz_pokka::HERCIOS * 5;
        assert!(!puede_copiar(cinco, false, false));
        assert!(!puede_copiar(cinco - 1, true, false));
        assert!(!puede_copiar(cinco, true, true));
        assert!(puede_copiar(cinco, true, false));
    }
}
