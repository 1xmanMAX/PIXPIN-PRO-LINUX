//! **Horario**: la semana de clases de `horario.md`, el MISMO fichero que
//! escribe Windows (`horario.rs`), pintada como su calendario semanal.
//!
//! Se escribe a mano, como en Windows, una linea por clase:
//!
//! ```text
//! Lun Mie 8:00-10:00 Geometría @A-12
//! Asignatura Geometría @A-12 #4F8EF7
//! ```
//!
//! «Editar horario» abre el fichero con el editor de texto del escritorio
//! (la forma de Linux) y la ventana lo relee en cuanto cambia. Lo que no es
//! una clase (comentarios, evaluaciones, `avisar`) se queda en el texto.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Pintor};
use pindesk_ui::funciones::Funcion;

use super::{CABECERA, boton, cabecera, colores};
use crate::principal::Colores;
use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja, rgb};

/// La plantilla de Windows (`horario::PLANTILLA`).
const PLANTILLA: &str = "# Horario de clases

Una línea por clase: los días, la hora y la asignatura (el aula con @).
Debajo de una clase, lo que empieza por > lo lee la voz al contestar.
También puedes pegar una tabla (de Excel o de la web).

<!-- Ejemplo (quita estas dos líneas de comentario para usarlo):
Lun Mie 8:00-10:00 Geometría @A-12
> traer el compás
Mar Jue 10:15-12:00 Física
Evaluación Geometría 23/10
-->

avisar 10 min antes
";

const DIAS: [&str; 7] = ["Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"];

/// Una clase: el dia (0 lunes), los minutos de inicio y fin, el nombre y el
/// aula.
#[derive(Debug, Clone, PartialEq)]
pub struct Clase {
    pub dia: u8,
    pub desde: u32,
    pub hasta: u32,
    pub nombre: String,
    pub aula: Option<String>,
}

fn sin_tildes(s: &str) -> String {
    ui::sin_acentos(s)
}

/// El dia de una palabra (`Lun`, `lunes`, `Mié`...).
fn dia_de(p: &str) -> Option<u8> {
    let p = sin_tildes(p.trim_end_matches([',', '.']));
    let tres: String = p.chars().take(3).collect();
    Some(match tres.as_str() {
        "lun" => 0,
        "mar" => 1,
        "mie" => 2,
        "jue" => 3,
        "vie" => 4,
        "sab" => 5,
        "dom" => 6,
        _ => return None,
    })
}

/// `8:00` → 480.
fn minutos(t: &str) -> Option<u32> {
    let (h, m) = t.split_once(':').unwrap_or((t, "0"));
    let (h, m): (u32, u32) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Las clases y los colores de las asignaturas de un `horario.md`. Lo que
/// esta entre `<!--` y `-->` no cuenta (el ejemplo de la plantilla).
pub fn leer(texto: &str) -> (Vec<Clase>, Vec<(String, u32)>) {
    let (mut clases, mut colores) = (Vec::new(), Vec::new());
    let mut en_comentario = false;
    for linea in texto.lines() {
        let l = linea.trim();
        if en_comentario {
            en_comentario = !l.contains("-->");
            continue;
        }
        if l.starts_with("<!--") {
            en_comentario = !l.contains("-->");
            continue;
        }
        let palabras: Vec<&str> = l.split_whitespace().collect();
        if palabras
            .first()
            .is_some_and(|p| sin_tildes(p) == "asignatura")
        {
            let (nombre, _) = nombre_y_aula(&palabras[1..]);
            let color = palabras
                .iter()
                .find_map(|p| p.strip_prefix('#'))
                .and_then(|h| u32::from_str_radix(h, 16).ok());
            if let (false, Some(c)) = (nombre.is_empty(), color) {
                colores.push((nombre, c));
            }
            continue;
        }
        let dias: Vec<u8> = palabras.iter().map_while(|p| dia_de(p)).collect();
        let Some(tramo) = palabras.get(dias.len()) else {
            continue;
        };
        let Some((a, b)) = tramo.split_once('-') else {
            continue;
        };
        let (Some(desde), Some(hasta)) = (minutos(a), minutos(b)) else {
            continue;
        };
        if dias.is_empty() || hasta <= desde {
            continue;
        }
        let (nombre, aula) = nombre_y_aula(&palabras[dias.len() + 1..]);
        if nombre.is_empty() {
            continue;
        }
        for d in dias {
            clases.push(Clase {
                dia: d,
                desde,
                hasta,
                nombre: nombre.clone(),
                aula: aula.clone(),
            });
        }
    }
    (clases, colores)
}

/// El nombre y el aula (`@A-12` o `@(Lab de física)`); lo de `avisar` y
/// los colores no son parte del nombre.
fn nombre_y_aula(palabras: &[&str]) -> (String, Option<String>) {
    let (mut nombre, mut aula) = (Vec::new(), None);
    let mut i = 0;
    while i < palabras.len() {
        let p = palabras[i];
        if let Some(a) = p.strip_prefix("@(") {
            let mut v = vec![a];
            while !v.last().is_some_and(|x| x.ends_with(')')) && i + 1 < palabras.len() {
                i += 1;
                v.push(palabras[i]);
            }
            let a = v.join(" ");
            aula = Some(a.trim_end_matches(')').trim().to_string());
        } else if let Some(a) = p.strip_prefix('@').filter(|a| !a.is_empty()) {
            aula = Some(a.to_string());
        } else if sin_tildes(p) == "avisar" {
            break;
        } else if !p.starts_with('#') {
            nombre.push(p);
        }
        i += 1;
    }
    (nombre.join(" "), aula)
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    Editar,
    Clase(usize),
}

pub struct Horario {
    raiz: PathBuf,
    c: Colores,
    clases: Vec<Clase>,
    colores: Vec<(String, u32)>,
    leido: Option<SystemTime>,
    zonas: Zonas<Z>,
    encima: Option<Z>,
    elegida: Option<usize>,
}

fn ruta(raiz: &Path) -> PathBuf {
    raiz.join("horario.md")
}

/// Un color estable para una asignatura sin color propio.
fn color_de(nombre: &str, colores: &[(String, u32)]) -> Color {
    if let Some((_, c)) = colores
        .iter()
        .find(|(n, _)| sin_tildes(n) == sin_tildes(nombre))
    {
        return rgb(*c);
    }
    const PALETA: [u32; 8] = [
        0x4F8EF7, 0xE5484D, 0x12A594, 0xF76B15, 0x8E4EC6, 0x3E63DD, 0xD6409F, 0x1F7A3A,
    ];
    let suma: u32 = sin_tildes(nombre).bytes().map(u32::from).sum();
    rgb(PALETA[suma as usize % PALETA.len()])
}

impl Horario {
    pub fn nuevo(raiz: PathBuf, oscuro: bool) -> Horario {
        let mut h = Horario {
            raiz,
            c: colores(oscuro),
            clases: Vec::new(),
            colores: Vec::new(),
            leido: None,
            zonas: Zonas::default(),
            encima: None,
            elegida: None,
        };
        h.refrescar();
        h
    }

    /// Relee si el fichero cambio (lo edita el editor de texto).
    fn al_dia(&mut self) {
        let fecha = std::fs::metadata(ruta(&self.raiz))
            .and_then(|m| m.modified())
            .ok();
        if fecha != self.leido {
            self.leido = fecha;
            // Uno que esta y no se puede leer no vacia la vista: se queda lo
            // de antes y se vuelve a intentar.
            match std::fs::read_to_string(ruta(&self.raiz)) {
                Ok(texto) => {
                    (self.clases, self.colores) = leer(&texto);
                    self.elegida = None;
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    (self.clases, self.colores) = leer("");
                    self.elegida = None;
                }
                Err(_) => self.leido = None,
            }
        }
    }

    fn editar(&self) -> Respuesta {
        let f = ruta(&self.raiz);
        // `create_new` (como Windows): uno que esta y no se puede mirar no
        // se pisa con la plantilla.
        let _ = std::fs::create_dir_all(&self.raiz);
        use std::io::Write;
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&f)
            .and_then(|mut x| x.write_all(PLANTILLA.as_bytes()))
        {
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {
                return Respuesta::Avisar("No se pudo crear el horario".into(), e.to_string());
            }
            _ => {}
        }
        Respuesta::AbrirFuera(f)
    }
}

impl Pantalla for Horario {
    fn fondo(&self) -> u32 {
        0
    }

    fn nombre(&self) -> &'static str {
        "horario"
    }

    fn refrescar(&mut self) {
        self.leido = None;
        self.al_dia();
    }

    fn pintar(&mut self, p: &Pintor, _cx: &mut Contexto, ancho: f32, alto: f32) {
        self.al_dia();
        let c = self.c;
        self.zonas.limpiar();
        p.limpiar(c.lista);
        let linea = match self.clases.len() {
            0 => "Sin clases todavía: escribe tu horario".to_string(),
            1 => "1 clase a la semana".to_string(),
            n => format!("{n} clases a la semana"),
        };
        cabecera(p, &c, Funcion::Horario, &linea, ancho);
        let editar = caja(ancho - 186.0, 14.0, 170.0, 36.0);
        boton(
            p,
            &c,
            editar,
            Some(&mi::EDIT),
            "Editar horario",
            true,
            self.encima == Some(Z::Editar),
        );
        self.zonas.poner(editar, Z::Editar);

        // La rejilla: de la primera clase a la ultima (8 a 18 si no hay).
        let desde_h = self
            .clases
            .iter()
            .map(|k| k.desde / 60)
            .min()
            .unwrap_or(8)
            .min(8);
        let hasta_h = self
            .clases
            .iter()
            .map(|k| k.hasta.div_ceil(60))
            .max()
            .unwrap_or(18)
            .clamp(18, 24);
        let horas = (hasta_h - desde_h).max(1) as f32;
        let (izq, arriba) = (58.0, CABECERA + 40.0);
        let (an_dia, alto_hora) = (
            ((ancho - izq - 16.0) / 7.0).max(40.0),
            ((alto - arriba - 16.0) / horas).max(24.0),
        );
        let hoy = {
            // 1970-01-01 fue jueves: el lunes es el 0.
            ((super::hoy_local() + 3).rem_euclid(7)) as usize
        };
        for (d, nombre) in DIAS.iter().enumerate() {
            let x = izq + d as f32 * an_dia;
            if d == hoy {
                p.rellenar(
                    caja(x, arriba, an_dia, horas * alto_hora),
                    Color {
                        a: 0.06,
                        ..c.enviar
                    },
                );
            }
            let tinta = if d == hoy { c.enviar } else { c.apagado };
            ui::centrado(
                p,
                nombre,
                caja(x, CABECERA + 10.0, an_dia, 22.0),
                13.0,
                tinta,
            );
            p.rellenar(caja(x, arriba, 1.0, horas * alto_hora), c.separador);
        }
        for h in 0..=(hasta_h - desde_h) {
            let y = arriba + h as f32 * alto_hora;
            p.rellenar(caja(izq, y, 7.0 * an_dia, 1.0), c.separador);
            if h < hasta_h - desde_h {
                p.texto(
                    &format!("{:02}:00", desde_h + h),
                    12.0,
                    y + 4.0,
                    11.5,
                    c.apagado,
                );
            }
        }
        // La raya de ahora, en el dia de hoy.
        let ahora = ui::minutos_del_dia(pindesk_sistema::entorno::ahora_utc_ms());
        if (desde_h * 60..hasta_h * 60).contains(&ahora) {
            let y = arriba + (ahora - desde_h * 60) as f32 / 60.0 * alto_hora;
            let x = izq + hoy as f32 * an_dia;
            p.rellenar(caja(x, y - 1.0, an_dia, 2.0), rgb(0xE5484D));
            p.circulo((x, y), 4.0, rgb(0xE5484D));
        }
        for (i, k) in self.clases.iter().enumerate() {
            let x = izq + f32::from(k.dia) * an_dia + 3.0;
            let y = arriba + (k.desde as f32 - (desde_h * 60) as f32) / 60.0 * alto_hora + 2.0;
            let h = (k.hasta - k.desde) as f32 / 60.0 * alto_hora - 4.0;
            let r = caja(x, y, an_dia - 6.0, h.max(14.0));
            let color = color_de(&k.nombre, &self.colores);
            p.rellenar_redondeado(r, 8.0, color);
            if self.encima == Some(Z::Clase(i)) || self.elegida == Some(i) {
                p.trazar_redondeado(r, 8.0, 2.0, c.texto);
            }
            p.con_recorte(r, |p| {
                p.texto_linea(
                    &k.nombre,
                    r.x + 7.0,
                    r.y + 5.0,
                    12.5,
                    r.ancho - 12.0,
                    Color::BLANCO,
                );
                let hora = format!(
                    "{}:{:02}–{}:{:02}{}",
                    k.desde / 60,
                    k.desde % 60,
                    k.hasta / 60,
                    k.hasta % 60,
                    k.aula
                        .as_deref()
                        .map(|a| format!(" · {a}"))
                        .unwrap_or_default()
                );
                p.texto_linea(
                    &hora,
                    r.x + 7.0,
                    r.y + 22.0,
                    11.0,
                    r.ancho - 12.0,
                    Color {
                        a: 0.85,
                        ..Color::BLANCO
                    },
                );
            });
            self.zonas.poner(r, Z::Clase(i));
        }
        if self.clases.is_empty() {
            let r = caja(izq, arriba + 40.0, 7.0 * an_dia, 60.0);
            ui::centrado(
                p,
                "Pulsa «Editar horario» y escribe una línea por clase:",
                caja(r.x, r.y, r.ancho, 22.0),
                14.0,
                c.texto,
            );
            ui::centrado(
                p,
                "Lun Mie 8:00-10:00 Geometría @A-12",
                caja(r.x, r.y + 26.0, r.ancho, 22.0),
                14.0,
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
            Some(Z::Editar) => self.editar(),
            Some(Z::Clase(i)) => {
                self.elegida = Some(i);
                Respuesta::Repintar
            }
            None => Respuesta::Nada,
        }
    }

    fn tecla(&mut self, t: Tecla, ctrl: bool) -> Respuesta {
        match t {
            Tecla::Esc => Respuesta::Cerrar,
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("w") => Respuesta::Cerrar,
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("e") => self.editar(),
            _ => Respuesta::Nada,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_el_horario_de_windows() {
        // La plantilla solo trae el ejemplo comentado: ninguna clase.
        assert!(leer(PLANTILLA).0.is_empty());
        let (clases, colores) = leer(
            "# Horario\nLun Mie 8:00-10:00 Geometría @A-12\n> traer el compás\n\
             Mar 10:15-12:00 Física @(Lab de física) avisar 15\n\
             Asignatura Física #4F8EF7\nEvaluación Geometría 23/10\n",
        );
        assert_eq!(clases.len(), 3);
        assert_eq!(clases[0].dia, 0);
        assert_eq!(clases[1].dia, 2);
        assert_eq!((clases[0].desde, clases[0].hasta), (480, 600));
        assert_eq!(clases[0].aula.as_deref(), Some("A-12"));
        assert_eq!(clases[2].nombre, "Física");
        assert_eq!(clases[2].aula.as_deref(), Some("Lab de física"));
        assert_eq!(colores, vec![("Física".to_string(), 0x4F8EF7)]);
    }
}
