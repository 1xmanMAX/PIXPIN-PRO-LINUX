//! **La galeria de capturas** (la de Windows v2, `galeria_capturas.rs`):
//! las capturas guardadas, agrupadas por dia (Hoy, Ayer, el dia de la
//! semana, la fecha), en una cuadricula que se adapta al ancho.
//!
//! Con el raton encima de una salen sus acciones: pinear, copiar, mandarla
//! al chat («Mensajes guardados», que es como en Windows se conserva una
//! captura) y mandarla a la papelera. Un clic la pinea. El buscador filtra
//! por el nombre y por el dia («ayer», «martes», «oct»).
//!
//! Teclado: escribir busca; Esc borra lo buscado y luego cierra;
//! ↑ ↓ AvPag RePag Inicio Fin desplazan.

use std::collections::HashSet;
use std::path::PathBuf;

use pindesk_render::icono::{Icono, material};
use pindesk_render::{Pintor, RectF};

use crate::orden::Orden;
use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja, tema};
use crate::{chat, datos};

const CABECERA: f32 = 64.0;
const MARGEN: f32 = 20.0;
const ANCHO_M: f32 = 196.0;
const ALTO_M: f32 = 140.0;
const HUECO: f32 = 12.0;
const TITULO_DIA: f32 = 40.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Hacer {
    Pinear,
    Copiar,
    AlChat,
    Borrar,
}

const ACCIONES: [(Hacer, &Icono, &str); 4] = [
    (Hacer::Pinear, &material::PUSH_PIN, "Pinear"),
    (Hacer::Copiar, &material::CONTENT_COPY, "Copiar"),
    (Hacer::AlChat, &material::FORUM, "Al chat"),
    (Hacer::Borrar, &material::DELETE, "A la papelera"),
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    Buscar,
    Carpeta,
    Captura(usize),
    Accion(usize, Hacer),
}

struct Captura {
    ruta: PathBuf,
    dia: i64,
    nombre: String,
}

pub struct Galeria {
    raiz: PathBuf,
    capturas: Vec<Captura>,
    al_chat: HashSet<PathBuf>,
    buscado: String,
    desplazado: f32,
    alto_total: f32,
    alto_vista: f32,
    zonas: Zonas<Z>,
    encima: Option<Z>,
    raton: (f32, f32),
}

impl Galeria {
    pub fn nueva(raiz: PathBuf) -> Galeria {
        let mut g = Galeria {
            raiz,
            capturas: Vec::new(),
            al_chat: HashSet::new(),
            buscado: String::new(),
            desplazado: 0.0,
            alto_total: 0.0,
            alto_vista: 0.0,
            zonas: Zonas::default(),
            encima: None,
            raton: (-1.0, -1.0),
        };
        g.refrescar();
        g
    }

    fn hoy() -> i64 {
        ui::dia_local(pindesk_sistema::entorno::ahora_utc_ms())
    }

    /// Las que casan con lo buscado, agrupadas por dia: (dia, indices).
    fn grupos(&self) -> Vec<(i64, Vec<usize>)> {
        let hoy = Self::hoy();
        let q = self.buscado.to_lowercase();
        let mut grupos: Vec<(i64, Vec<usize>)> = Vec::new();
        for (i, c) in self.capturas.iter().enumerate() {
            if !q.is_empty() {
                let donde = format!(
                    "{} {} {}",
                    c.nombre.to_lowercase(),
                    ui::nombre_de_dia(c.dia, hoy).to_lowercase(),
                    ui::fecha_corta(c.dia)
                );
                if !q.split_whitespace().all(|w| donde.contains(w)) {
                    continue;
                }
            }
            match grupos.last_mut() {
                Some((d, v)) if *d == c.dia => v.push(i),
                _ => grupos.push((c.dia, vec![i])),
            }
        }
        grupos
    }

    fn desplazar(&mut self, dy: f32) -> Respuesta {
        let max = (self.alto_total - self.alto_vista).max(0.0);
        let nuevo = (self.desplazado + dy).clamp(0.0, max);
        if nuevo == self.desplazado {
            return Respuesta::Nada;
        }
        self.desplazado = nuevo;
        let (x, y) = self.raton;
        let _ = self.raton(x, y);
        Respuesta::Repintar
    }

    fn hacer(&mut self, i: usize, h: Hacer) -> Respuesta {
        let Some(c) = self.capturas.get(i) else {
            return Respuesta::Nada;
        };
        let ruta = c.ruta.clone();
        match h {
            Hacer::Pinear => Respuesta::Hacer(Orden::Pinear(ruta)),
            Hacer::Copiar => Respuesta::CopiarImagen(ruta),
            Hacer::AlChat => {
                let hecho = chat::guardados(&self.raiz)
                    .and_then(|id| chat::adjuntar(&self.raiz, &id, &ruta));
                match hecho {
                    Ok(_) => {
                        self.al_chat.insert(ruta);
                        Respuesta::Avisar(
                            "En el chat".into(),
                            "La captura está en «Mensajes guardados» y ya no se pierde.".into(),
                        )
                    }
                    Err(e) => Respuesta::Avisar("No se pudo mandar al chat".into(), e.to_string()),
                }
            }
            Hacer::Borrar => match datos::a_la_papelera(&ruta) {
                Ok(()) => {
                    self.capturas.remove(i);
                    self.encima = None;
                    Respuesta::Repintar
                }
                Err(e) => Respuesta::Avisar("No se pudo borrar".into(), e),
            },
        }
    }

    fn pintar_vacia(&self, p: &Pintor, ancho: f32, alto: f32) {
        let centro = caja(0.0, CABECERA, ancho, alto - CABECERA);
        let (t, s) = if self.capturas.is_empty() {
            (
                "Aún no hay capturas",
                "Haz una con el atajo o desde la bandeja y pulsa Guardar (Ctrl+S).",
            )
        } else {
            (
                "Nada se llama así",
                "Prueba con un día: «hoy», «ayer», «oct»…",
            )
        };
        ui::icono_en(
            p,
            &material::PHOTO_LIBRARY,
            caja(0.0, centro.y + centro.alto / 2.0 - 70.0, ancho, 48.0),
            44.0,
            tema::TEXTO_3,
        );
        ui::centrado(
            p,
            t,
            caja(0.0, centro.y + centro.alto / 2.0 - 10.0, ancho, 24.0),
            17.0,
            tema::TEXTO,
        );
        ui::centrado(
            p,
            s,
            caja(0.0, centro.y + centro.alto / 2.0 + 18.0, ancho, 20.0),
            13.0,
            tema::TEXTO_2,
        );
    }

    fn pintar_miniatura(&mut self, p: &Pintor, cx: &mut Contexto, i: usize, r: RectF) {
        p.rellenar_redondeado(r, 6.0, tema::TARJETA);
        let c = &self.capturas[i];
        if let Some(m) = cx.miniaturas.de(p.motor(), &c.ruta, 400) {
            ui::imagen_cubriendo(p, &m, r, 6.0);
        }
        self.zonas.poner(r, Z::Captura(i));
        let encima = matches!(self.encima, Some(Z::Captura(k) | Z::Accion(k, _)) if k == i);
        if c.ruta
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("gif"))
        {
            let et = caja(r.x + 8.0, r.y + r.alto - 30.0, 36.0, 22.0);
            p.rellenar_redondeado(et, 6.0, ui::rgba(0x000000, 0.65));
            ui::centrado(p, "GIF", et, 12.0, tema::TEXTO);
        }
        if self.al_chat.contains(&c.ruta) {
            p.circulo((r.x + r.ancho - 16.0, r.y + 16.0), 11.0, tema::VERDE);
            ui::icono_en(
                p,
                &material::CHECK,
                caja(r.x + r.ancho - 27.0, r.y + 5.0, 22.0, 22.0),
                16.0,
                pindesk_render::Color::BLANCO,
            );
        }
        if encima {
            p.trazar_redondeado(r, 6.0, 2.0, tema::ACENTO);
            // Las acciones, abajo a la derecha.
            let lado = 30.0;
            let n = ACCIONES.len() as f32;
            let x0 = r.x + r.ancho - n * (lado + 4.0) - 4.0;
            let fondo = caja(
                x0 - 4.0,
                r.y + r.alto - lado - 12.0,
                n * (lado + 4.0) + 4.0,
                lado + 8.0,
            );
            p.rellenar_redondeado(fondo, 9.0, ui::rgba(0x1c1c1e, 0.88));
            for (k, (h, icono, _)) in ACCIONES.iter().enumerate() {
                let b = caja(
                    x0 + k as f32 * (lado + 4.0),
                    r.y + r.alto - lado - 8.0,
                    lado,
                    lado,
                );
                let z = Z::Accion(i, *h);
                if self.encima == Some(z) {
                    p.rellenar_redondeado(b, 7.0, tema::TARJETA_ENCIMA);
                }
                let color = if *h == Hacer::Borrar {
                    tema::ROJO
                } else {
                    tema::TEXTO
                };
                ui::icono_en(p, icono, b, 18.0, color);
                self.zonas.poner(b, z);
            }
            // Que dice el boton bajo el raton.
            if let Some(Z::Accion(_, h)) = self.encima
                && let Some((_, _, t)) = ACCIONES.iter().find(|(k, _, _)| *k == h)
            {
                let (ancho, _) = p.medir_texto(t, 12.0);
                let globo = caja(r.x + 8.0, r.y + 8.0, ancho + 16.0, 24.0);
                p.rellenar_redondeado(globo, 6.0, ui::rgba(0x000000, 0.8));
                ui::centrado(p, t, globo, 12.0, tema::TEXTO);
            }
        }
    }
}

impl Pantalla for Galeria {
    fn nombre(&self) -> &'static str {
        "galeria"
    }

    fn refrescar(&mut self) {
        self.capturas = datos::capturas(&self.raiz)
            .into_iter()
            .map(|(ruta, cuando)| Captura {
                nombre: ruta
                    .file_stem()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                dia: ui::dia_local(cuando),
                ruta,
            })
            .collect();
    }

    fn pintar(&mut self, p: &Pintor, cx: &mut Contexto, ancho: f32, alto: f32) {
        self.zonas.limpiar();
        self.alto_vista = alto - CABECERA;
        p.limpiar(tema::FONDO_C);
        let grupos = self.grupos();
        let hoy = Self::hoy();

        // El contenido, desplazado y recortado bajo la cabecera.
        let columnas =
            (((ancho - 2.0 * MARGEN + HUECO) / (ANCHO_M + HUECO)).floor() as usize).max(1);
        let mut y = CABECERA + 16.0 - self.desplazado;
        p.con_recorte(caja(0.0, CABECERA, ancho, alto - CABECERA), |p| {
            for (dia, indices) in &grupos {
                if y + TITULO_DIA > CABECERA - 60.0 && y < alto {
                    let nombre = ui::nombre_de_dia(*dia, hoy);
                    ui::negrita(p, &nombre, MARGEN, y + 8.0, 15.0, tema::TEXTO);
                    let (ancho_n, _) = p.medir_texto(&nombre, 15.0);
                    let n = indices.len();
                    // El dia de la semana solo si el titulo no lo dice ya.
                    let fecha = match hoy - dia {
                        0 | 1 => ui::fecha_corta(*dia),
                        2..=6 => ui::fecha_sin_dia(*dia),
                        _ => ui::fecha_corta(*dia)
                            .split(' ')
                            .next()
                            .unwrap_or_default()
                            .to_string(),
                    };
                    let detalle = format!(
                        "{fecha} · {n} {}",
                        if n == 1 { "captura" } else { "capturas" }
                    );
                    p.texto(
                        &detalle,
                        MARGEN + ancho_n + 14.0,
                        y + 10.0,
                        13.0,
                        tema::TEXTO_2,
                    );
                }
                y += TITULO_DIA;
                for (k, &i) in indices.iter().enumerate() {
                    let (col, fila) = (k % columnas, k / columnas);
                    let r = caja(
                        MARGEN + col as f32 * (ANCHO_M + HUECO),
                        y + fila as f32 * (ALTO_M + HUECO),
                        ANCHO_M,
                        ALTO_M,
                    );
                    if r.y + r.alto > CABECERA && r.y < alto {
                        self.pintar_miniatura(p, cx, i, r);
                    }
                }
                let filas = indices.len().div_ceil(columnas);
                y += filas as f32 * (ALTO_M + HUECO) + 16.0;
            }
        });
        self.alto_total = y + self.desplazado - CABECERA + 8.0;
        if grupos.is_empty() {
            self.pintar_vacia(p, ancho, alto);
        }
        // Las zonas de las miniaturas que quedan bajo la cabecera no valen.
        // (Se pintan despues, encima: ganan al buscar.)

        // La cabecera.
        p.rellenar(caja(0.0, 0.0, ancho, CABECERA), tema::FONDO_C);
        p.rellenar(caja(0.0, CABECERA - 1.0, ancho, 1.0), tema::BORDE);
        ui::negrita(p, "Capturas", MARGEN, 12.0, 18.0, tema::TEXTO);
        let n = self.capturas.len();
        p.texto(
            &format!(
                "{n} {} · en la carpeta de PinDesk",
                if n == 1 { "captura" } else { "capturas" }
            ),
            MARGEN,
            38.0,
            12.0,
            tema::TEXTO_2,
        );
        let carpeta = caja(ancho - MARGEN - 150.0, 12.0, 150.0, 40.0);
        p.rellenar_redondeado(
            carpeta,
            10.0,
            if self.encima == Some(Z::Carpeta) {
                tema::TARJETA_ENCIMA
            } else {
                tema::TARJETA
            },
        );
        ui::icono_en(
            p,
            &material::FOLDER,
            caja(carpeta.x + 8.0, carpeta.y, 30.0, 40.0),
            20.0,
            tema::TEXTO,
        );
        ui::texto_en(
            p,
            "Abrir carpeta",
            caja(carpeta.x + 42.0, carpeta.y, 104.0, 40.0),
            14.0,
            tema::TEXTO,
        );
        self.zonas.poner(carpeta, Z::Carpeta);
        let ancho_b = (ancho - 2.0 * MARGEN - 150.0 - 160.0 - 24.0).clamp(160.0, 520.0);
        let buscar = caja((ancho - ancho_b) / 2.0, 12.0, ancho_b, 40.0);
        ui::campo(
            p,
            buscar,
            &self.buscado,
            "Buscar por nombre o por día (hoy, ayer, oct)",
            true,
            true,
        );
        self.zonas.poner(buscar, Z::Buscar);
        // Lo de la cabecera tapa las miniaturas que pasan por debajo.
        self.zonas.poner(caja(0.0, 0.0, ancho, CABECERA), Z::Buscar);
        self.zonas.poner(buscar, Z::Buscar);
        self.zonas.poner(carpeta, Z::Carpeta);

        // La barra de desplazamiento.
        if self.alto_total > self.alto_vista {
            let proporcion = self.alto_vista / self.alto_total;
            let alto_barra = (self.alto_vista * proporcion).max(30.0);
            let y = CABECERA
                + (self.alto_vista - alto_barra) * self.desplazado
                    / (self.alto_total - self.alto_vista);
            p.rellenar_redondeado(
                caja(ancho - 8.0, y + 2.0, 4.0, alto_barra - 4.0),
                2.0,
                ui::rgba(0xffffff, 0.25),
            );
        }
    }

    fn raton(&mut self, x: f32, y: f32) -> Respuesta {
        self.raton = (x, y);
        let z = self.zonas.en(x, y);
        if z != self.encima {
            self.encima = z;
            return Respuesta::Repintar;
        }
        Respuesta::Nada
    }

    fn fuera(&mut self) -> Respuesta {
        self.raton = (-1.0, -1.0);
        self.encima = None;
        Respuesta::Repintar
    }

    fn pulsar(&mut self, x: f32, y: f32, derecho: bool) -> Respuesta {
        match self.zonas.en(x, y) {
            Some(Z::Carpeta) => Respuesta::Hacer(Orden::AbrirCarpetaGaleria),
            Some(Z::Captura(i)) if derecho => self.hacer(i, Hacer::AlChat),
            Some(Z::Captura(i)) => self.hacer(i, Hacer::Pinear),
            Some(Z::Accion(i, h)) => self.hacer(i, h),
            _ => Respuesta::Nada,
        }
    }

    fn rueda(&mut self, pasos: f32) -> Respuesta {
        self.desplazar(-pasos * 60.0)
    }

    fn tecla(&mut self, t: Tecla, ctrl: bool) -> Respuesta {
        let pagina = (self.alto_vista - 60.0).max(60.0);
        match t {
            Tecla::Esc if !self.buscado.is_empty() => {
                self.buscado.clear();
                Respuesta::Repintar
            }
            Tecla::Esc => Respuesta::Cerrar,
            Tecla::Borrar => {
                self.buscado.pop();
                self.desplazado = 0.0;
                Respuesta::Repintar
            }
            Tecla::Supr => match self.encima {
                Some(Z::Captura(i) | Z::Accion(i, _)) => self.hacer(i, Hacer::Borrar),
                _ => Respuesta::Nada,
            },
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("c") => match self.encima {
                Some(Z::Captura(i) | Z::Accion(i, _)) => self.hacer(i, Hacer::Copiar),
                _ => Respuesta::Nada,
            },
            Tecla::Texto(_) if ctrl => Respuesta::Nada,
            Tecla::Texto(s) => {
                self.buscado.push_str(&s);
                self.desplazado = 0.0;
                Respuesta::Repintar
            }
            Tecla::Abajo => self.desplazar(60.0),
            Tecla::Arriba => self.desplazar(-60.0),
            Tecla::AvPag => self.desplazar(pagina),
            Tecla::RePag => self.desplazar(-pagina),
            Tecla::Inicio => self.desplazar(-self.alto_total),
            Tecla::Fin => self.desplazar(self.alto_total),
            Tecla::Intro | Tecla::Izquierda | Tecla::Derecha => Respuesta::Nada,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn galeria(dias: &[i64]) -> Galeria {
        let mut g = Galeria::nueva(PathBuf::from("/no-existe"));
        g.capturas = dias
            .iter()
            .enumerate()
            .map(|(n, &dia)| Captura {
                ruta: PathBuf::from(format!("/c/{n}.png")),
                dia,
                nombre: format!("captura-{n}"),
            })
            .collect();
        g
    }

    #[test]
    fn agrupa_por_dia_y_busca_por_dia() {
        let hoy = Galeria::hoy();
        let mut g = galeria(&[hoy, hoy, hoy - 1, hoy - 9]);
        let grupos = g.grupos();
        assert_eq!(grupos.len(), 3);
        assert_eq!(grupos[0].1, vec![0, 1]);
        for c in "ayer".chars() {
            g.tecla(Tecla::Texto(c.to_string()), false);
        }
        assert_eq!(g.grupos(), vec![(hoy - 1, vec![2])]);
        assert_eq!(g.tecla(Tecla::Esc, false), Respuesta::Repintar);
        assert_eq!(g.tecla(Tecla::Esc, false), Respuesta::Cerrar);
    }
}
