//! **Tareas**: las listas de tareas de todos los chats en una ventana, como
//! la de Windows (`tareas.rs`): lo pendiente arriba (lo que mas lleva
//! esperando primero), lo hecho plegado debajo y un campo para apuntar una
//! tarea rapida en «Mensajes guardados».
//!
//! No hay una segunda copia: cada lista es la mini-app `tareas` de un
//! mensaje, y marcar o apuntar reescribe ese mensaje con las mismas
//! funciones (`mini::alternar`, `mini::anadir_el`, `cuaderno::reemplazar`),
//! asi que viaja al movil y a Windows como cualquier cambio del chat.

use std::path::PathBuf;

use pindesk_proyecto::almacen;
use pindesk_proyecto::cuaderno::{self, Mensaje};
use pindesk_proyecto::mini;
use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Pintor};
use pindesk_ui::funciones::Funcion;

use super::{CABECERA, boton, cabecera, campo, colores, hoy_local};
use crate::chat;
use crate::principal::Colores;
use crate::ui::{Contexto, Pantalla, Respuesta, Tecla, Zonas, caja};

const FILA: f32 = 52.0;

/// Una tarea a la vista: de que lista y que linea es.
#[derive(Debug, Clone)]
struct Fila {
    proyecto: String,
    chat: String,
    codigo: String,
    indice: usize,
    /// La linea tal cual estaba al leerla (para no tachar otra si cambio).
    crudo: String,
    texto: String,
    hecha: bool,
    dias: Option<u32>,
    nivel: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    Campo,
    Anadir,
    Casilla(usize),
    Quitar(usize),
    Fila(usize),
    Hechas,
}

pub struct Tareas {
    raiz: PathBuf,
    c: Colores,
    filas: Vec<Fila>,
    escrito: String,
    ver_hechas: bool,
    zonas: Zonas<Z>,
    encima: Option<Z>,
    desplazado: f32,
    alto_total: f32,
    alto_vista: f32,
    aviso: Option<String>,
}

/// Todas las tareas de todos los chats: pendientes primero (la mas vieja
/// arriba, las sin fecha detras) y luego las hechas.
fn leer(raiz: &std::path::Path) -> Vec<Fila> {
    let hoy = mini::Fecha::de_dias(hoy_local());
    let mut filas = Vec::new();
    for f in chat::proyectos(raiz) {
        for m in chat::mensajes(raiz, &f.id) {
            if m.miniapp.as_deref() != Some("tareas") {
                continue;
            }
            for (i, t) in mini::leer_tareas(&m.texto).into_iter().enumerate() {
                let (visible, creada) = mini::partir(&t.texto);
                let (texto, _) = mini::imagenes_de(visible);
                filas.push(Fila {
                    proyecto: f.id.clone(),
                    chat: f.nombre.clone(),
                    codigo: m.id.clone(),
                    indice: i,
                    crudo: t.texto.clone(),
                    texto,
                    hecha: t.hecha,
                    dias: creada.map(|c| mini::dias_desde(c, hoy)),
                    nivel: t.nivel,
                });
            }
        }
    }
    // Estable: dentro de una lista se queda el orden de la lista.
    filas.sort_by_key(|f| (f.hecha, f.dias.is_none(), std::cmp::Reverse(f.dias)));
    filas
}

impl Tareas {
    pub fn nueva(raiz: PathBuf, oscuro: bool) -> Tareas {
        let mut t = Tareas {
            raiz,
            c: colores(oscuro),
            filas: Vec::new(),
            escrito: String::new(),
            ver_hechas: false,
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

    fn pendientes(&self) -> usize {
        self.filas.iter().filter(|f| !f.hecha).count()
    }

    /// Marca o desmarca la tarea `i` en su mensaje.
    fn alternar(&mut self, i: usize) -> Respuesta {
        let Some(f) = self.filas.get(i).cloned() else {
            return Respuesta::Nada;
        };
        let hecho = (|| -> std::io::Result<bool> {
            let Some(mut m) = mensaje(&self.raiz, &f.proyecto, &f.codigo) else {
                return Ok(false);
            };
            // Si la lista cambio fuera, ese numero puede ser ya otra tarea.
            let sigue = mini::leer_tareas(&m.texto)
                .get(f.indice)
                .is_some_and(|t| t.texto == f.crudo);
            if !sigue {
                return Ok(false);
            }
            m.texto = mini::alternar(&m.texto, f.indice);
            cuaderno::reemplazar(&almacen::carpeta(&self.raiz, &f.proyecto), &m)
        })();
        if matches!(hecho, Ok(true)) {
            crate::sincro::tareas_cambiadas(&f.proyecto);
        }
        self.tras(hecho, "La lista cambió: vuelve a intentarlo")
    }

    /// Quita la tarea `i` (con sus subtareas).
    fn quitar(&mut self, i: usize) -> Respuesta {
        let Some(f) = self.filas.get(i).cloned() else {
            return Respuesta::Nada;
        };
        let hecho = (|| -> std::io::Result<bool> {
            let Some(mut m) = mensaje(&self.raiz, &f.proyecto, &f.codigo) else {
                return Ok(false);
            };
            let tareas = mini::leer_tareas(&m.texto);
            if tareas.get(f.indice).is_none_or(|t| t.texto != f.crudo) {
                return Ok(false);
            }
            m.texto = mini::escribir_tareas(
                &mini::titulo(&m.texto),
                &mini::subtareas::borrar(&tareas, f.indice),
            );
            cuaderno::reemplazar(&almacen::carpeta(&self.raiz, &f.proyecto), &m)
        })();
        if matches!(hecho, Ok(true)) {
            crate::sincro::tareas_cambiadas(&f.proyecto);
        }
        self.tras(hecho, "La lista cambió: vuelve a intentarlo")
    }

    /// Apunta lo escrito en la lista «Tareas» de «Mensajes guardados» (la
    /// crea si no esta).
    fn anadir(&mut self) -> Respuesta {
        let texto = self.escrito.trim().to_string();
        if texto.is_empty() {
            return Respuesta::Nada;
        }
        let hoy = mini::Fecha::de_dias(hoy_local());
        let raiz = self.raiz.clone();
        let hecho = (|| -> std::io::Result<bool> {
            let id = chat::guardados(&raiz)?;
            let carpeta = almacen::carpeta(&raiz, &id);
            let lista = chat::mensajes(&raiz, &id)
                .into_iter()
                .rev()
                .find(|m| m.miniapp.as_deref() == Some("tareas"));
            match lista {
                Some(mut m) => {
                    m.texto = mini::anadir_el(&m.texto, &texto, hoy);
                    cuaderno::reemplazar(&carpeta, &m)
                }
                None => {
                    let doc = mini::anadir_el(&mini::escribir_tareas("Tareas", &[]), &texto, hoy);
                    let m = Mensaje::miniapp("tareas", "Tareas", &doc, &chat::sello(&raiz, &id)?);
                    cuaderno::anadir(&carpeta, &m)?;
                    chat::subir(&raiz, &id, m.cuando, "Tareas")?;
                    Ok(true)
                }
            }
        })();
        if matches!(hecho, Ok(true)) {
            self.escrito.clear();
            if let Ok(id) = chat::guardados(&self.raiz) {
                crate::sincro::tareas_cambiadas(&id);
            }
        }
        self.tras(hecho, "No se pudo apuntar")
    }

    fn tras(&mut self, hecho: std::io::Result<bool>, si_no: &str) -> Respuesta {
        self.aviso = match hecho {
            Ok(true) => None,
            Ok(false) => Some(si_no.to_string()),
            Err(e) => Some(format!("{si_no}: {e}")),
        };
        self.refrescar();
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

    fn pintar_fila(&mut self, p: &Pintor, i: usize, x: f32, y: f32, ancho: f32) {
        let c = self.c;
        let f = &self.filas[i];
        let sangria = f32::from(f.nivel) * 22.0;
        let r = caja(x, y, ancho, FILA - 4.0);
        let sobre =
            matches!(self.encima, Some(Z::Fila(k) | Z::Casilla(k) | Z::Quitar(k)) if k == i);
        p.rellenar_redondeado(r, 12.0, if sobre { c.fila_sobre } else { c.buscador });
        // La casilla redonda.
        let casilla = caja(
            r.x + 12.0 + sangria,
            r.y + (r.alto - 22.0) / 2.0,
            22.0,
            22.0,
        );
        if f.hecha {
            p.circulo((casilla.x + 11.0, casilla.y + 11.0), 11.0, c.enviar);
            p.icono(
                &mi::CHECK,
                caja(casilla.x + 3.0, casilla.y + 3.0, 16.0, 16.0),
                Color::BLANCO,
            );
        } else {
            p.trazar_redondeado(casilla, 11.0, 1.8, c.apagado);
        }
        let tx = casilla.x + 34.0;
        let quitar = caja(
            r.x + r.ancho - 38.0,
            r.y + (r.alto - 28.0) / 2.0,
            28.0,
            28.0,
        );
        let ancho_texto = (quitar.x - tx - 90.0).max(40.0);
        let tinta = if f.hecha { c.apagado } else { c.texto };
        p.texto_linea(&f.texto, tx, r.y + 7.0, 14.0, ancho_texto, tinta);
        if f.hecha {
            let (w, h) = p.medir_texto(&f.texto, 14.0);
            p.rellenar(
                caja(tx, r.y + 7.0 + h / 2.0, w.min(ancho_texto), 1.0),
                c.apagado,
            );
        }
        p.texto_linea(&f.chat, tx, r.y + 27.0, 11.5, ancho_texto, c.apagado);
        if let Some(d) = f.dias {
            let t = match d {
                0 => "hoy".to_string(),
                1 => "1 día".to_string(),
                n => format!("{n} días"),
            };
            let (w, _) = p.medir_texto(&t, 12.0);
            p.texto(&t, quitar.x - 10.0 - w, r.y + 16.0, 12.0, c.apagado);
        }
        if sobre {
            crate::ui::icono_en(p, &mi::CLOSE, quitar, 18.0, c.apagado);
            self.zonas.poner(quitar, Z::Quitar(i));
        }
        self.zonas.poner(casilla, Z::Casilla(i));
        self.zonas.poner(r, Z::Fila(i));
    }
}

/// El mensaje `codigo` del chat `proyecto`, leido del disco ahora.
fn mensaje(raiz: &std::path::Path, proyecto: &str, codigo: &str) -> Option<Mensaje> {
    chat::mensajes(raiz, proyecto)
        .into_iter()
        .find(|m| m.id == codigo)
}

impl Pantalla for Tareas {
    fn fondo(&self) -> u32 {
        0
    }

    fn nombre(&self) -> &'static str {
        "tareas"
    }

    fn refrescar(&mut self) {
        self.filas = leer(&self.raiz);
    }

    fn pintar(&mut self, p: &Pintor, _cx: &mut Contexto, ancho: f32, alto: f32) {
        let c = self.c;
        self.zonas.limpiar();
        p.limpiar(c.lista);
        let pendientes = self.pendientes();
        let hechas = self.filas.len() - pendientes;
        let linea = match pendientes {
            0 => "Nada pendiente".to_string(),
            1 => "1 pendiente".to_string(),
            n => format!("{n} pendientes"),
        };
        cabecera(p, &c, Funcion::Tareas, &linea, ancho);

        // Apuntar una tarea rapida.
        let m = 20.0;
        let anadir = caja(ancho - m - 110.0, CABECERA + 14.0, 110.0, 40.0);
        let r = caja(m, CABECERA + 14.0, anadir.x - m - 10.0, 40.0);
        campo(
            p,
            &c,
            r,
            &self.escrito,
            "Apuntar una tarea en Mensajes guardados · Intro",
            true,
        );
        self.zonas.poner(r, Z::Campo);
        boton(
            p,
            &c,
            anadir,
            Some(&mi::ADD),
            "Añadir",
            true,
            self.encima == Some(Z::Anadir),
        );
        self.zonas.poner(anadir, Z::Anadir);

        let arriba = CABECERA + 70.0;
        self.alto_vista = alto - arriba;
        let ancho_fila = (ancho - 2.0 * m).min(900.0);
        let x = (ancho - ancho_fila) / 2.0;
        let mut y = arriba + 4.0 - self.desplazado;
        let inicio = y;
        p.con_recorte(caja(0.0, arriba, ancho, alto - arriba), |p| {
            if self.filas.is_empty() {
                crate::ui::centrado(
                    p,
                    "No hay tareas en ningún chat. Apunta la primera arriba.",
                    caja(0.0, arriba + 40.0, ancho, 24.0),
                    14.0,
                    c.apagado,
                );
            }
            for i in 0..pendientes {
                if y + FILA > arriba && y < alto {
                    self.pintar_fila(p, i, x, y, ancho_fila);
                }
                y += FILA;
            }
            if hechas > 0 {
                y += 8.0;
                let r = caja(x, y, ancho_fila, 34.0);
                if self.encima == Some(Z::Hechas) {
                    p.rellenar_redondeado(r, 10.0, c.fila_sobre);
                }
                let flecha = if self.ver_hechas {
                    &mi::KEYBOARD_ARROW_DOWN
                } else {
                    &mi::CHEVRON_RIGHT
                };
                p.icono(flecha, caja(r.x + 8.0, r.y + 7.0, 20.0, 20.0), c.apagado);
                crate::ui::negrita(
                    p,
                    &format!("Hechas · {hechas}"),
                    r.x + 34.0,
                    r.y + 8.0,
                    13.0,
                    c.apagado,
                );
                self.zonas.poner(r, Z::Hechas);
                y += 42.0;
                if self.ver_hechas {
                    for i in pendientes..self.filas.len() {
                        if y + FILA > arriba && y < alto {
                            self.pintar_fila(p, i, x, y, ancho_fila);
                        }
                        y += FILA;
                    }
                }
            }
            if let Some(a) = &self.aviso {
                let (w, _) = p.medir_texto(a, 13.0);
                let r = caja((ancho - w - 32.0) / 2.0, alto - 52.0, w + 32.0, 34.0);
                p.rellenar_redondeado(r, 17.0, c.pildora);
                p.texto(a, r.x + 16.0, r.y + 9.0, 13.0, c.pildora_texto);
            }
        });
        self.alto_total = y - inicio + 20.0;
    }

    fn raton(&mut self, x: f32, y: f32) -> Respuesta {
        let z = self.zonas.en(x, y);
        if z != self.encima {
            self.encima = z;
            return Respuesta::Repintar;
        }
        Respuesta::Nada
    }

    fn fuera(&mut self) -> Respuesta {
        self.encima = None;
        Respuesta::Repintar
    }

    fn pulsar(&mut self, x: f32, y: f32, derecho: bool) -> Respuesta {
        if derecho {
            return match self.zonas.en(x, y) {
                Some(Z::Fila(i) | Z::Casilla(i)) => {
                    Respuesta::CopiarTexto(self.filas[i].texto.clone())
                }
                _ => Respuesta::Nada,
            };
        }
        match self.zonas.en(x, y) {
            Some(Z::Anadir) => self.anadir(),
            Some(Z::Casilla(i) | Z::Fila(i)) => self.alternar(i),
            Some(Z::Quitar(i)) => self.quitar(i),
            Some(Z::Hechas) => {
                self.ver_hechas = !self.ver_hechas;
                Respuesta::Repintar
            }
            Some(Z::Campo) | None => Respuesta::Nada,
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
            Tecla::Intro => self.anadir(),
            Tecla::Supr => match self.encima {
                Some(Z::Fila(i) | Z::Casilla(i) | Z::Quitar(i)) => self.quitar(i),
                _ => Respuesta::Nada,
            },
            Tecla::Abajo => self.desplazar(60.0),
            Tecla::Arriba => self.desplazar(-60.0),
            Tecla::AvPag => self.desplazar(self.alto_vista - 60.0),
            Tecla::RePag => self.desplazar(-(self.alto_vista - 60.0)),
            Tecla::Inicio => self.desplazar(-self.alto_total),
            Tecla::Fin => self.desplazar(self.alto_total),
            Tecla::Izquierda | Tecla::Derecha => Respuesta::Nada,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn apuntar_marcar_y_quitar_en_guardados() {
        let raiz = std::env::temp_dir().join(format!("pindesk-tareas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let mut t = Tareas::nueva(raiz.clone(), false);
        assert!(t.filas.is_empty());
        for s in ["comprar tiza", "llamar a Ana"] {
            t.escrito = s.into();
            t.anadir();
        }
        assert_eq!(t.filas.len(), 2, "{:?}", t.aviso);
        assert!(t.filas.iter().all(|f| !f.hecha && f.dias == Some(0)));
        // La lista vive en «Mensajes guardados», como en Windows.
        let id = chat::guardados(&raiz).unwrap();
        let m = chat::mensajes(&raiz, &id);
        assert_eq!(
            m.iter()
                .filter(|m| m.miniapp.as_deref() == Some("tareas"))
                .count(),
            1
        );
        let i = t
            .filas
            .iter()
            .position(|f| f.texto == "llamar a Ana")
            .unwrap();
        t.alternar(i);
        assert!(t.filas.iter().any(|f| f.texto == "llamar a Ana" && f.hecha));
        // Lo hecho baja.
        assert!(t.filas.last().unwrap().hecha);
        t.quitar(0);
        assert_eq!(t.filas.len(), 1);
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
