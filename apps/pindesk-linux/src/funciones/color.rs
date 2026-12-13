//! **Color del tema**: «¿Qué color de tema quieres?», la paleta de Windows
//! y Android (`pindesk_store::ajustes::ColorTema`). Se guarda en el mismo
//! `color_tema` de `pindesk.toml` y la ventana de PinDesk lo usa al momento
//! (la fila elegida, el boton de enviar, el interruptor).

use std::path::PathBuf;

use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Pintor};
use pindesk_store::ajustes::ColorTema;
use pindesk_ui::funciones::Funcion;

use super::{CABECERA, cabecera, colores};
use crate::principal::Colores;
use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja, rgb};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    Uno(usize),
}

pub struct ColorDelTema {
    raiz: PathBuf,
    c: Colores,
    puesto: String,
    zonas: Zonas<Z>,
    encima: Option<Z>,
    aviso: Option<String>,
}

/// Los que se ofrecen: el de siempre y los doce de la paleta.
fn opciones() -> Vec<ColorTema> {
    std::iter::once(ColorTema::DeSiempre)
        .chain(ColorTema::paleta())
        .collect()
}

/// Su nombre para la gente.
fn rotulo(c: ColorTema) -> &'static str {
    match c {
        ColorTema::DeSiempre => "El de siempre",
        ColorTema::Negro => "Negro",
        ColorTema::DeWindows => "El del sistema",
        ColorTema::Azul => "Azul",
        ColorTema::Indigo => "Índigo",
        ColorTema::Violeta => "Violeta",
        ColorTema::Rosa => "Rosa",
        ColorTema::Rojo => "Rojo",
        ColorTema::Naranja => "Naranja",
        ColorTema::Ambar => "Ámbar",
        ColorTema::Verde => "Verde",
        ColorTema::VerdeAzulado => "Verde azulado",
        ColorTema::Cian => "Cian",
        ColorTema::Grafito => "Grafito",
        ColorTema::Arena => "Arena",
    }
}

impl ColorDelTema {
    pub fn nuevo(raiz: PathBuf, oscuro: bool) -> ColorDelTema {
        ColorDelTema {
            puesto: crate::datos::nombre_del_color_del_tema(&raiz),
            raiz,
            c: colores(oscuro),
            zonas: Zonas::default(),
            encima: None,
            aviso: None,
        }
    }

    fn poner(&mut self, i: usize) -> Respuesta {
        let Some(&c) = opciones().get(i) else {
            return Respuesta::Nada;
        };
        match crate::datos::poner_color_del_tema(&self.raiz, c.nombre()) {
            Ok(()) => {
                self.puesto = c.nombre().to_string();
                self.aviso = None;
                Respuesta::RefrescarTodo
            }
            Err(e) => {
                self.aviso = Some(format!("No se pudo guardar: {e}"));
                Respuesta::Repintar
            }
        }
    }
}

impl Pantalla for ColorDelTema {
    fn fondo(&self) -> u32 {
        0
    }

    fn nombre(&self) -> &'static str {
        "color"
    }

    fn refrescar(&mut self) {
        self.puesto = crate::datos::nombre_del_color_del_tema(&self.raiz);
    }

    fn pintar(&mut self, p: &Pintor, _cx: &mut Contexto, ancho: f32, alto: f32) {
        let c = self.c;
        self.zonas.limpiar();
        p.limpiar(c.lista);
        cabecera(
            p,
            &c,
            Funcion::Color,
            "El mismo ajuste que en Windows y en el móvil",
            ancho,
        );
        ui::negrita(
            p,
            "¿Qué color de tema quieres?",
            24.0,
            CABECERA + 20.0,
            15.0,
            c.texto,
        );
        let lado = 64.0;
        let columnas = ((ancho - 32.0) / (lado + 46.0)).floor().clamp(1.0, 4.0) as usize;
        let paso = (ancho - 32.0) / columnas as f32;
        for (i, op) in opciones().into_iter().enumerate() {
            let (f, k) = (i / columnas, i % columnas);
            let cx = 16.0 + paso * (k as f32 + 0.5);
            let cy = CABECERA + 90.0 + f as f32 * (lado + 44.0);
            if cy > alto {
                break;
            }
            let elegido = self.puesto == op.nombre();
            let sobre = self.encima == Some(Z::Uno(i));
            if elegido || sobre {
                p.circulo(
                    (cx, cy),
                    lado / 2.0 + 5.0,
                    if elegido { c.texto } else { c.separador },
                );
                p.circulo((cx, cy), lado / 2.0 + 2.5, c.lista);
            }
            match op.semilla() {
                Some(s) => p.circulo((cx, cy), lado / 2.0, rgb(s)),
                None => {
                    // El de siempre: medio azul de Telegram y medio el papel.
                    p.circulo((cx, cy), lado / 2.0, c.enviar);
                    p.circulo((cx, cy), lado / 2.0 - 10.0, c.lista);
                }
            }
            if elegido {
                p.icono(
                    &mi::CHECK,
                    caja(cx - 14.0, cy - 14.0, 28.0, 28.0),
                    if op.semilla().is_some() {
                        Color::BLANCO
                    } else {
                        c.texto
                    },
                );
            }
            ui::centrado(
                p,
                rotulo(op),
                caja(cx - paso / 2.0, cy + lado / 2.0 + 8.0, paso, 18.0),
                12.5,
                c.texto,
            );
            self.zonas.poner(
                caja(cx - lado / 2.0, cy - lado / 2.0, lado, lado + 30.0),
                Z::Uno(i),
            );
        }
        if let Some(a) = &self.aviso {
            p.texto(a, 16.0, alto - 26.0, 12.0, ui::tema::ROJO);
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
            Some(Z::Uno(i)) => self.poner(i),
            None => Respuesta::Nada,
        }
    }

    fn tecla(&mut self, t: Tecla, ctrl: bool) -> Respuesta {
        match t {
            Tecla::Esc => Respuesta::Cerrar,
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("w") => Respuesta::Cerrar,
            _ => Respuesta::Nada,
        }
    }
}
