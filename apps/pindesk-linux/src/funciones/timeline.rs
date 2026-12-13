//! **Timeline**: lo que pasa en el dia, apuntado al momento, como la linea
//! de tiempo vertical de Windows (`timeline/ventana.rs`), sobre el MISMO
//! `timeline/momentos.jsonl` (`pindesk_timeline::almacen`).
//!
//! Se ve un dia (hoy al abrir); ← y → cambian de dia. Abajo se escribe un
//! momento y con Intro queda apuntado con la hora de ahora: lo que va
//! antes de un punto es el titulo y el resto, su descripcion.

use std::path::PathBuf;

use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Pintor};
use pindesk_timeline::almacen::Almacen;
use pindesk_timeline::momento::{self, Momento};
use pindesk_ui::funciones::Funcion;

use super::{CABECERA, cabecera, campo, colores, desfase_ms};
use crate::principal::{Colores, acento_de_funcion};
use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    Antes,
    Despues,
    Hoy,
    Momento(usize),
    Campo,
}

pub struct Timeline {
    raiz: PathBuf,
    c: Colores,
    todos: Vec<Momento>,
    /// El dia que se ve, en dias desde 1970 (hora local).
    dia: i64,
    escrito: String,
    zonas: Zonas<Z>,
    encima: Option<Z>,
    desplazado: f32,
    alto_total: f32,
    alto_vista: f32,
    aviso: Option<String>,
}

/// El dia local de un instante.
fn dia_de(utc_ms: i64) -> i64 {
    (utc_ms + desfase_ms()).div_euclid(86_400_000)
}

/// El titulo y la descripcion de lo escrito: hasta el primer punto (o
/// salto) el titulo.
pub fn partir(texto: &str) -> (String, String) {
    let t = texto.trim();
    match t.find(['.', '\n']) {
        Some(i) if i + 1 < t.len() => (t[..i].trim().to_string(), t[i + 1..].trim().to_string()),
        _ => (t.trim_end_matches('.').to_string(), String::new()),
    }
}

impl Timeline {
    pub fn nuevo(raiz: PathBuf, oscuro: bool) -> Timeline {
        let mut t = Timeline {
            raiz,
            c: colores(oscuro),
            todos: Vec::new(),
            dia: super::hoy_local(),
            escrito: String::new(),
            zonas: Zonas::default(),
            encima: None,
            desplazado: 0.0,
            alto_total: 0.0,
            alto_vista: 0.0,
            aviso: None,
        };
        t.refrescar();
        t
    }

    fn almacen(&self) -> Almacen {
        Almacen::en(&self.raiz)
    }

    fn del_dia(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.todos.len())
            .filter(|&i| dia_de(self.todos[i].cuando) == self.dia)
            .collect();
        v.sort_by_key(|&i| self.todos[i].cuando);
        v
    }

    fn apuntar(&mut self) -> Respuesta {
        let texto = self.escrito.trim().to_string();
        if texto.is_empty() {
            return Respuesta::Nada;
        }
        let ahora = pindesk_sistema::entorno::ahora_utc_ms();
        let (titulo, descripcion) = partir(&texto);
        let m = Momento::nuevo(momento::id_nuevo(ahora, 0), ahora, titulo, descripcion);
        match self.almacen().anadir(&m) {
            Ok(()) => {
                self.escrito.clear();
                self.aviso = None;
                self.dia = super::hoy_local();
                self.refrescar();
                // Lo nuevo va abajo del todo: que se vea.
                self.desplazado = f32::MAX;
            }
            Err(e) => self.aviso = Some(format!("No se pudo apuntar: {e}")),
        }
        Respuesta::Repintar
    }

    fn cambiar_dia(&mut self, d: i64) -> Respuesta {
        self.dia += d;
        self.desplazado = 0.0;
        Respuesta::Repintar
    }

    fn desplazar(&mut self, dy: f32) -> Respuesta {
        let max = (self.alto_total - self.alto_vista).max(0.0);
        let nuevo = (self.desplazado + dy).clamp(0.0, max);
        if nuevo == self.desplazado {
            return Respuesta::Nada;
        }
        self.desplazado = nuevo;
        Respuesta::Repintar
    }
}

impl Pantalla for Timeline {
    fn fondo(&self) -> u32 {
        0
    }

    fn nombre(&self) -> &'static str {
        "timeline"
    }

    fn refrescar(&mut self) {
        self.todos = self.almacen().leer();
    }

    fn pintar(&mut self, p: &Pintor, _cx: &mut Contexto, ancho: f32, alto: f32) {
        let c = self.c;
        self.zonas.limpiar();
        p.limpiar(c.lista);
        let hoy = super::hoy_local();
        let (a, m, d) = ui::fecha_de_dia(self.dia);
        let nombre_dia = match hoy - self.dia {
            0 => "Hoy".to_string(),
            1 => "Ayer".to_string(),
            _ => format!("{d:02}/{m:02}/{a}"),
        };
        let del_dia = self.del_dia();
        let linea = format!(
            "{nombre_dia} · {}",
            match del_dia.len() {
                0 => "nada apuntado".to_string(),
                1 => "1 momento".to_string(),
                n => format!("{n} momentos"),
            }
        );
        cabecera(p, &c, Funcion::Timeline, &linea, ancho);
        // ← Hoy →
        let mut x = ancho - 16.0;
        for (z, icono) in [
            (Z::Despues, &mi::CHEVRON_RIGHT),
            (Z::Hoy, &mi::CALENDAR_MONTH),
            (Z::Antes, &mi::CHEVRON_LEFT),
        ] {
            x -= 38.0;
            let r = caja(x, 13.0, 36.0, 36.0);
            let apagado = z == Z::Despues && self.dia >= hoy;
            if self.encima == Some(z) && !apagado {
                p.circulo((r.x + 18.0, r.y + 18.0), 18.0, c.fila_sobre);
            }
            ui::icono_en(
                p,
                icono,
                r,
                22.0,
                if apagado { c.separador } else { c.texto },
            );
            if !apagado {
                self.zonas.poner(r, z);
            }
        }

        let abajo = alto - 70.0;
        let arriba = CABECERA;
        self.alto_vista = abajo - arriba;
        let col = (ancho - 40.0).min(680.0);
        let x0 = (ancho - col) / 2.0;
        let raya_x = x0 + 64.0;
        let acento = acento_de_funcion(Funcion::Timeline);
        // Lo que mide todo, para desplazar.
        let alturas: Vec<f32> = del_dia
            .iter()
            .map(|&i| {
                let m = &self.todos[i];
                let w = col - 100.0;
                let mut h = 24.0;
                if !m.descripcion.is_empty() {
                    h += p.medir_parrafo(&m.descripcion, 13.0, w, &[]).1 + 6.0;
                }
                if !m.fotos.is_empty() || m.audio.is_some() {
                    h += 20.0;
                }
                h + 22.0
            })
            .collect();
        self.alto_total = alturas.iter().sum::<f32>() + 40.0;
        let max = (self.alto_total - self.alto_vista).max(0.0);
        self.desplazado = self.desplazado.min(max);
        let mut y = arriba + 20.0 - self.desplazado;
        p.con_recorte(caja(0.0, arriba, ancho, abajo - arriba), |p| {
            if del_dia.is_empty() {
                ui::centrado(
                    p,
                    if self.dia == hoy {
                        "Apunta abajo lo que está pasando: queda con su hora."
                    } else {
                        "Este día no tiene nada apuntado."
                    },
                    caja(0.0, arriba + 60.0, ancho, 24.0),
                    14.0,
                    c.apagado,
                );
                return;
            }
            p.rellenar(
                caja(raya_x - 1.0, y - 10.0, 2.0, self.alto_total - 30.0),
                Color { a: 0.35, ..acento },
            );
            for (k, &i) in del_dia.iter().enumerate() {
                let m = &self.todos[i];
                let h = alturas[k];
                let r = caja(x0, y - 6.0, col, h - 8.0);
                if self.encima == Some(Z::Momento(i)) {
                    p.rellenar_redondeado(r, 10.0, c.fila_sobre);
                }
                p.texto(&ui::hora(m.cuando), x0 + 4.0, y, 12.5, c.apagado);
                p.circulo((raya_x, y + 8.0), 6.0, acento);
                p.circulo((raya_x, y + 8.0), 2.5, Color::BLANCO);
                let tx = raya_x + 20.0;
                let w = col - (tx - x0) - 8.0;
                let titulo = if m.titulo.is_empty() {
                    m.animo.as_deref().unwrap_or("Momento")
                } else {
                    &m.titulo
                };
                ui::negrita(p, titulo, tx, y, 14.5, c.texto);
                let mut yy = y + 24.0;
                if !m.descripcion.is_empty() {
                    p.parrafo(&m.descripcion, tx, yy, 13.0, w, &[], c.texto);
                    yy += p.medir_parrafo(&m.descripcion, 13.0, w, &[]).1 + 6.0;
                }
                let mut extra = Vec::new();
                if !m.fotos.is_empty() {
                    extra.push(format!("📷 {}", m.fotos.len()));
                }
                if m.audio.is_some() {
                    extra.push(format!("🎙 {} s", m.duracion_ms / 1000));
                }
                if !extra.is_empty() {
                    p.texto(&extra.join("   "), tx, yy, 12.0, c.apagado);
                }
                self.zonas.poner(r, Z::Momento(i));
                y += h;
            }
        });

        // Apuntar.
        let r = caja(x0, abajo + 14.0, col, 42.0);
        campo(
            p,
            &c,
            r,
            &self.escrito,
            "¿Qué está pasando? · Intro lo apunta con la hora de ahora",
            true,
        );
        self.zonas.poner(r, Z::Campo);
        if let Some(a) = &self.aviso {
            p.texto(a, x0, abajo - 18.0, 12.0, crate::ui::tema::ROJO);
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
            Some(Z::Antes) => self.cambiar_dia(-1),
            Some(Z::Despues) => self.cambiar_dia(1),
            Some(Z::Hoy) => {
                self.dia = super::hoy_local();
                Respuesta::Repintar
            }
            Some(Z::Momento(i)) if derecho => {
                let m = &self.todos[i];
                let t = if m.descripcion.is_empty() {
                    m.titulo.clone()
                } else {
                    format!("{}. {}", m.titulo, m.descripcion)
                };
                Respuesta::CopiarTexto(t)
            }
            _ => Respuesta::Nada,
        }
    }

    fn rueda(&mut self, pasos: f32) -> Respuesta {
        self.desplazar(-pasos * 60.0)
    }

    fn tecla(&mut self, t: Tecla, ctrl: bool) -> Respuesta {
        match t {
            Tecla::Esc if !self.escrito.is_empty() => {
                self.escrito.clear();
                Respuesta::Repintar
            }
            Tecla::Esc => Respuesta::Cerrar,
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("w") => Respuesta::Cerrar,
            Tecla::Texto(_) if ctrl => Respuesta::Nada,
            Tecla::Texto(s) => {
                self.escrito.push_str(&s);
                Respuesta::Repintar
            }
            Tecla::Borrar => {
                self.escrito.pop();
                Respuesta::Repintar
            }
            Tecla::Intro => self.apuntar(),
            Tecla::Izquierda if self.escrito.is_empty() => self.cambiar_dia(-1),
            Tecla::Derecha if self.escrito.is_empty() && self.dia < super::hoy_local() => {
                self.cambiar_dia(1)
            }
            Tecla::Arriba => self.desplazar(-60.0),
            Tecla::Abajo => self.desplazar(60.0),
            Tecla::RePag => self.desplazar(-(self.alto_vista - 60.0)),
            Tecla::AvPag => self.desplazar(self.alto_vista - 60.0),
            _ => Respuesta::Nada,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn apuntar_un_momento_en_el_fichero_de_windows() {
        assert_eq!(
            partir("Llegué. Había tráfico"),
            ("Llegué".into(), "Había tráfico".into())
        );
        assert_eq!(
            partir("Solo titulo."),
            ("Solo titulo".into(), String::new())
        );
        let raiz = std::env::temp_dir().join(format!("pindesk-timeline-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let mut t = Timeline::nuevo(raiz.clone(), true);
        t.escrito = "Reunión con Ana. Cerramos el presupuesto".into();
        t.apuntar();
        assert_eq!(t.todos.len(), 1);
        assert_eq!(t.del_dia().len(), 1);
        let leido = Almacen::en(&raiz).leer();
        assert_eq!(leido[0].titulo, "Reunión con Ana");
        assert_eq!(leido[0].descripcion, "Cerramos el presupuesto");
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
