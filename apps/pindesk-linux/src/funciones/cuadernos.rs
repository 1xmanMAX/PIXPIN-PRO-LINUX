//! **Cuadernos**: todos los lienzos y cuadernos de todos los chats en una
//! rejilla con su miniatura, como «Todos los cuadernos» de Windows
//! (`ventana_chat/todos_los_cuadernos.rs`). Pulsar uno lo abre para seguir
//! dibujando (`lienzo.rs`); se busca por su nombre o por el del chat.

use std::path::PathBuf;

use pindesk_motor2d::elemento::Elemento;
use pindesk_motor2d::excalidraw;
use pindesk_proyecto::almacen;
use pindesk_proyecto::cuaderno::Clase;
use pindesk_render::Pintor;
use pindesk_ui::funciones::Funcion;

use super::{CABECERA, cabecera, campo, colores};
use crate::chat;
use crate::orden::Orden;
use crate::principal::Colores;
use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja};

const LADO: f32 = 190.0;

struct Cuaderno {
    proyecto: String,
    referencia: String,
    nombre: String,
    chat: String,
    cuando: i64,
    elementos: Vec<Elemento>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    Uno(usize),
}

pub struct Cuadernos {
    raiz: PathBuf,
    c: Colores,
    todos: Vec<Cuaderno>,
    buscado: String,
    zonas: Zonas<Z>,
    encima: Option<Z>,
    desplazado: f32,
    alto_total: f32,
    alto_vista: f32,
}

fn leer(raiz: &std::path::Path) -> Vec<Cuaderno> {
    let mut v = Vec::new();
    for f in chat::proyectos(raiz) {
        for m in chat::mensajes(raiz, &f.id) {
            let Some(referencia) = m.referencia.clone() else {
                continue;
            };
            if m.clase != Some(Clase::Dibujo) {
                continue;
            }
            let ruta = almacen::lienzo(raiz, &f.id, &referencia);
            let elementos = std::fs::read_to_string(&ruta)
                .ok()
                .and_then(|t| excalidraw::leer(&t).ok())
                .map(|l| l.elementos())
                .unwrap_or_default();
            v.push(Cuaderno {
                proyecto: f.id.clone(),
                referencia,
                nombre: m.nombre.clone(),
                chat: f.nombre.clone(),
                cuando: m.cuando,
                elementos,
            });
        }
    }
    v.sort_by_key(|c| std::cmp::Reverse(c.cuando));
    v
}

impl Cuadernos {
    pub fn nuevos(raiz: PathBuf, oscuro: bool) -> Cuadernos {
        let mut c = Cuadernos {
            raiz,
            c: colores(oscuro),
            todos: Vec::new(),
            buscado: String::new(),
            zonas: Zonas::default(),
            encima: None,
            desplazado: 0.0,
            alto_total: 0.0,
            alto_vista: 0.0,
        };
        c.refrescar();
        c
    }

    fn visibles(&self) -> Vec<usize> {
        let q = ui::sin_acentos(&self.buscado);
        (0..self.todos.len())
            .filter(|&i| {
                q.is_empty()
                    || ui::sin_acentos(&self.todos[i].nombre).contains(&q)
                    || ui::sin_acentos(&self.todos[i].chat).contains(&q)
            })
            .collect()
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

impl Pantalla for Cuadernos {
    fn fondo(&self) -> u32 {
        0
    }

    fn nombre(&self) -> &'static str {
        "cuadernos"
    }

    fn refrescar(&mut self) {
        self.todos = leer(&self.raiz);
    }

    fn pintar(&mut self, p: &Pintor, _cx: &mut Contexto, ancho: f32, alto: f32) {
        let c = self.c;
        self.zonas.limpiar();
        p.limpiar(c.lista);
        let linea = match self.todos.len() {
            0 => "Ningún lienzo todavía".to_string(),
            1 => "1 lienzo en tus chats".to_string(),
            n => format!("{n} lienzos y cuadernos en tus chats"),
        };
        cabecera(p, &c, Funcion::Cuadernos, &linea, ancho);
        let buscar = caja(20.0, CABECERA + 14.0, (ancho - 40.0).min(420.0), 38.0);
        campo(
            p,
            &c,
            buscar,
            &self.buscado,
            "Buscar por nombre o por chat",
            true,
        );

        let arriba = CABECERA + 66.0;
        self.alto_vista = alto - arriba;
        let columnas = ((ancho - 20.0) / (LADO + 14.0)).floor().max(1.0) as usize;
        let x0 = (ancho - columnas as f32 * (LADO + 14.0) + 14.0) / 2.0;
        let visibles = self.visibles();
        let filas = visibles.len().div_ceil(columnas);
        self.alto_total = filas as f32 * (LADO + 64.0) + 20.0;
        p.con_recorte(caja(0.0, arriba, ancho, alto - arriba), |p| {
            if visibles.is_empty() {
                ui::centrado(
                    p,
                    if self.todos.is_empty() {
                        "Crea uno con «Nuevo lienzo» o «Cuaderno de hojas» en Funciones."
                    } else {
                        "Ninguno se llama así."
                    },
                    caja(0.0, arriba + 50.0, ancho, 24.0),
                    14.0,
                    c.apagado,
                );
            }
            for (k, &i) in visibles.iter().enumerate() {
                let (fi, co) = (k / columnas, k % columnas);
                let x = x0 + co as f32 * (LADO + 14.0);
                let y = arriba + 10.0 + fi as f32 * (LADO + 64.0) - self.desplazado;
                if y > alto || y + LADO + 60.0 < arriba {
                    continue;
                }
                let u = &self.todos[i];
                let r = caja(x, y, LADO, LADO);
                let sobre = self.encima == Some(Z::Uno(i));
                p.rellenar_redondeado(r, 12.0, if sobre { c.fila_sobre } else { c.buscador });
                super::lienzo::miniatura(p, &u.elementos, r);
                p.texto_linea(
                    &u.nombre,
                    x + 2.0,
                    y + LADO + 8.0,
                    13.5,
                    LADO - 4.0,
                    c.texto,
                );
                let (_, m, d) = ui::fecha_de_dia(ui::dia_local(u.cuando));
                p.texto_linea(
                    &format!("{} · {d:02}/{m:02}", u.chat),
                    x + 2.0,
                    y + LADO + 28.0,
                    11.5,
                    LADO - 4.0,
                    c.apagado,
                );
                self.zonas.poner(caja(x, y, LADO, LADO + 46.0), Z::Uno(i));
            }
        });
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
            Some(Z::Uno(i)) => {
                let u = &self.todos[i];
                Respuesta::Hacer(Orden::AbrirLienzo(u.proyecto.clone(), u.referencia.clone()))
            }
            None => Respuesta::Nada,
        }
    }

    fn rueda(&mut self, pasos: f32) -> Respuesta {
        self.desplazar(-pasos * 60.0)
    }

    fn tecla(&mut self, t: Tecla, ctrl: bool) -> Respuesta {
        match t {
            Tecla::Esc if !self.buscado.is_empty() => {
                self.buscado.clear();
                Respuesta::Repintar
            }
            Tecla::Esc => Respuesta::Cerrar,
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("w") => Respuesta::Cerrar,
            Tecla::Texto(_) if ctrl => Respuesta::Nada,
            Tecla::Texto(s) => {
                self.buscado.push_str(&s);
                self.desplazado = 0.0;
                Respuesta::Repintar
            }
            Tecla::Borrar => {
                self.buscado.pop();
                Respuesta::Repintar
            }
            Tecla::Arriba => self.desplazar(-60.0),
            Tecla::Abajo => self.desplazar(60.0),
            Tecla::RePag => self.desplazar(-(self.alto_vista - 60.0)),
            Tecla::AvPag => self.desplazar(self.alto_vista - 60.0),
            _ => Respuesta::Nada,
        }
    }
}
