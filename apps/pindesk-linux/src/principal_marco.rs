//! **La barra de titulo y la pestana Funciones** de la ventana de PinDesk,
//! como las de Windows (`ventana_chat/interruptor.rs` y
//! `ventana_chat/funciones.rs`):
//!
//! - La ventana no lleva el marco del escritorio: arriba va la barra de 24
//!   de Windows con «PinDesk», el interruptor **Chat · Mesa · Funciones** en el
//!   centro y minimizar, maximizar y cerrar a la derecha. Se arrastra para
//!   mover la ventana, doble clic la maximiza y los bordes cambian el tamano
//!   (`app.rs`, `marco_propio`). Asi se ve igual en GNOME, KDE, XFCE, en
//!   X11 y en Wayland.
//! - Funciones ocupa la columna de la lista (el chat sigue a la derecha):
//!   la rejilla de `pindesk_ui::funciones`, con los mismos diez mosaicos,
//!   iconos y colores. Se mueve con las flechas e Intro la abre.

use std::time::{Duration, Instant};

use pindesk_geom::{Punto, Rect};
use pindesk_render::icono::{Icono, material as mi};
use pindesk_render::{Color, Pintor, RectF};
use pindesk_ui::funciones::{self as fu, Funcion};
use pindesk_ui::interruptor as int;

use super::{Principal, Z};
use crate::orden::Orden;
use crate::ui::{self, Respuesta, Tecla, caja, rgb};

/// El alto de la barra de titulo (`pindesk_ui::chat::BARRA`).
pub(super) const BARRA: f32 = pindesk_ui::chat::BARRA as f32;
/// El ancho de cada boton de la ventana (`BOTON_BARRA_ANCHO`).
const BOTON: f32 = pindesk_ui::chat::BOTON_BARRA_ANCHO as f32;
/// Lo que separa dos clics para que sean doble clic.
const DOBLE_CLIC: Duration = Duration::from_millis(400);

/// Lo que se ve en la columna de la izquierda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Parte {
    Chat,
    /// Las paginas y las colecciones (`principal_mesa.rs`).
    Mesa,
    Funciones,
}

/// Lo que se puede pulsar en la barra de titulo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EnBarra {
    Minimizar,
    Maximizar,
    Cerrar,
    Parte(Parte),
}

/// El estado de la barra y de la rejilla.
#[derive(Debug)]
pub(super) struct Marco {
    pub parte: Parte,
    pub sobre: Option<EnBarra>,
    interruptor: Option<int::Interruptor>,
    ancho: f32,
    ultimo_clic: Option<Instant>,
    /// El mosaico con el teclado (`None`: ninguno).
    pub elegida: Option<usize>,
    columnas: usize,
}

impl Default for Marco {
    fn default() -> Self {
        Marco {
            parte: Parte::Chat,
            sobre: None,
            interruptor: None,
            ancho: 0.0,
            ultimo_clic: None,
            elegida: None,
            columnas: 1,
        }
    }
}

/// **Los mosaicos de Linux**: los de Windows menos la Comunidad, que
/// necesita la cuenta de PinDesk (`pindesk-cuenta` aun no compila aqui).
/// Mesa, tras el color, como en Windows 0.25.39 (el orden del iPhone).
pub(crate) const MOSAICOS: [Funcion; 11] = [
    Funcion::Grabar,
    Funcion::Lienzo,
    Funcion::CuadernoDelLienzo,
    Funcion::Tareas,
    Funcion::Timeline,
    Funcion::Horario,
    Funcion::Galeria,
    Funcion::Figuras,
    Funcion::Cuadernos,
    Funcion::Color,
    Funcion::Mesa,
];

/// El icono de cada funcion (`ventana_chat/funciones.rs::icono`).
pub(crate) fn icono(f: Funcion) -> &'static Icono {
    match f {
        Funcion::Grabar => &mi::MIC,
        Funcion::Lienzo => &mi::DRAW,
        Funcion::Tareas => &mi::CHECKLIST,
        Funcion::Timeline => &mi::TIMELINE,
        Funcion::Horario => &mi::CALENDAR_MONTH,
        Funcion::Galeria => &mi::PHOTO_LIBRARY,
        Funcion::Figuras => &mi::LAYERS,
        Funcion::Cuadernos => &mi::MENU_BOOK,
        Funcion::CuadernoDelLienzo => &mi::EDIT_NOTE,
        Funcion::Comunidad => &mi::PUBLIC,
        Funcion::Color => &mi::PALETTE,
        Funcion::Mesa => &mi::TABLE_CHART,
    }
}

/// El color del circulo de su icono, el mismo de dia y de noche
/// (`ventana_chat/funciones.rs::acento`).
pub(crate) fn acento(f: Funcion) -> Color {
    rgb(match f {
        Funcion::Grabar => 0xE5484D,
        Funcion::Lienzo => 0x8E4EC6,
        Funcion::Tareas => 0x1F7A3A,
        Funcion::Timeline => 0x0090FF,
        Funcion::Horario => 0xF76B15,
        Funcion::Galeria => 0x12A594,
        Funcion::Figuras => 0x3E63DD,
        Funcion::Cuadernos => 0x7A5900,
        Funcion::CuadernoDelLienzo => 0xAB4ABA,
        Funcion::Comunidad => 0xE54666,
        Funcion::Color => 0xD6409F,
        Funcion::Mesa => 0x12A594,
    })
}

/// Sus textos en espanol (los de `funciones-*` del catalogo de Windows).
pub(crate) fn textos(f: Funcion) -> (&'static str, &'static str) {
    match f {
        Funcion::Grabar => (
            "Grabar reunión",
            "Clase o reunión, con capturas y transcripción",
        ),
        Funcion::Lienzo => ("Nuevo lienzo", "Un lienzo en blanco para dibujar o calcar"),
        Funcion::Tareas => ("Tareas", "Las listas de tareas de todos tus chats"),
        Funcion::Timeline => ("Timeline", "Tu día minuto a minuto, y las lecciones"),
        Funcion::Horario => ("Horario", "Tus clases de la semana, con aviso antes"),
        Funcion::Galeria => ("Capturas", "Todas las capturas que has guardado"),
        Funcion::Figuras => ("Figuras", "Tu biblioteca de figuras para los lienzos"),
        Funcion::Cuadernos => ("Cuadernos", "Todos tus cuadernos, de todos los chats"),
        Funcion::CuadernoDelLienzo => (
            "Cuaderno de hojas",
            "Un lienzo en hojas A4 de cuaderno, una debajo de otra",
        ),
        Funcion::Comunidad => ("Comunidad", "Lo que comparte la gente, y lo tuyo"),
        Funcion::Color => ("Color del tema", "Elige el color de toda la aplicación"),
        Funcion::Mesa => ("Mesa", "Bases de datos"),
    }
}

fn rf(r: Rect) -> RectF {
    caja(r.x as f32, r.y as f32, r.ancho as f32, r.alto as f32)
}

fn encoger(r: RectF, d: f32) -> RectF {
    caja(r.x + d, r.y + d, r.ancho - 2.0 * d, r.alto - 2.0 * d)
}

fn con_alfa(c: Color, a: f32) -> Color {
    Color { a: c.a * a, ..c }
}

impl Marco {
    /// Los tres botones de la ventana, de izquierda a derecha.
    fn botones(&self) -> [(EnBarra, RectF); 3] {
        let x = self.ancho - 3.0 * BOTON;
        [
            (EnBarra::Minimizar, caja(x, 0.0, BOTON, BARRA)),
            (EnBarra::Maximizar, caja(x + BOTON, 0.0, BOTON, BARRA)),
            (EnBarra::Cerrar, caja(x + 2.0 * BOTON, 0.0, BOTON, BARRA)),
        ]
    }

    /// Que hay en la barra bajo el punto.
    pub fn en(&self, x: f32, y: f32) -> Option<EnBarra> {
        if !(0.0..BARRA).contains(&y) {
            return None;
        }
        if let Some((b, _)) = self
            .botones()
            .into_iter()
            .find(|(_, r)| x >= r.x && x < r.x + r.ancho)
        {
            return Some(b);
        }
        let i = self.interruptor?;
        let p = Punto {
            x: x as i32,
            y: y as i32,
        };
        if i.funciones.contiene(p) {
            Some(EnBarra::Parte(Parte::Funciones))
        } else if i.mesa.contiene(p) {
            Some(EnBarra::Parte(Parte::Mesa))
        } else if i.caja.contiene(p) {
            Some(EnBarra::Parte(Parte::Chat))
        } else {
            None
        }
    }
}

impl Principal {
    /// **La barra de titulo**: el nombre, el interruptor y los botones.
    pub(super) fn pintar_titulo(&mut self, p: &Pintor, ancho: f32) {
        let c = self.c;
        let m = &mut self.marco;
        m.ancho = ancho;
        p.rellenar(caja(0.0, 0.0, ancho, BARRA), c.barra);
        p.rellenar(caja(0.0, BARRA - 1.0, ancho, 1.0), c.separador);
        let tam = pindesk_ui::chat::TITULO_TAM;
        let (w, h) = p.medir_texto("PinDesk", tam);
        p.texto("PinDesk", 12.0, (BARRA - h) / 2.0, tam, c.texto);

        // El interruptor, entre el nombre y los botones.
        let barra = Rect {
            x: 0,
            y: 0,
            ancho: ancho as u32,
            alto: BARRA as u32,
        };
        let hasta = (ancho - 3.0 * BOTON) as i32;
        let i = int::interruptor(barra, (24.0 + w) as i32, hasta, 100);
        m.interruptor = Some(i);
        let radio = i.caja.alto as f32 / 2.0;
        p.rellenar_redondeado(rf(i.caja), radio, c.boton_sobre);
        let puesta = match m.parte {
            Parte::Chat => i.chat,
            Parte::Mesa => i.mesa,
            Parte::Funciones => i.funciones,
        };
        p.rellenar_redondeado(encoger(rf(puesta), 2.0), radio - 2.0, c.fila_elegida);
        let partes = [
            (i.chat, "Chat", m.parte == Parte::Chat),
            (i.mesa, "Mesa", m.parte == Parte::Mesa),
            (i.funciones, "Funciones", m.parte == Parte::Funciones),
        ];
        // Con poco sitio encogen las tres palabras a la vez (Windows
        // 0.25.39, `pindesk_ui::interruptor::letra`).
        let anchos = partes.map(|(_, t, _)| p.medir_texto(t, int::INTERRUPTOR_TAM).0);
        let tam = int::letra(&anchos, i.chat.ancho.min(i.funciones.ancho), 1.0);
        for (mitad, t, elegida) in partes {
            let (w, h) = p.medir_texto(t, tam);
            p.texto(
                t,
                mitad.x as f32 + (mitad.ancho as f32 - w) / 2.0,
                mitad.y as f32 + (mitad.alto as f32 - h) / 2.0,
                tam,
                if elegida { c.texto_elegido } else { c.apagado },
            );
        }

        // Los botones de Windows: raya, cuadro y aspa, con su resaltado.
        for (b, r) in m.botones() {
            let sobre = m.sobre == Some(b);
            if sobre {
                p.rellenar(
                    r,
                    if b == EnBarra::Cerrar {
                        c.cerrar_sobre
                    } else {
                        c.boton_sobre
                    },
                );
            }
            let color = if sobre && b == EnBarra::Cerrar {
                Color::BLANCO
            } else {
                c.texto
            };
            let (cx, cy) = (r.x + r.ancho / 2.0, r.y + r.alto / 2.0);
            match b {
                EnBarra::Minimizar => p.rellenar(caja(cx - 6.0, cy - 0.5, 12.0, 1.0), color),
                EnBarra::Maximizar => p.trazar(caja(cx - 5.5, cy - 5.5, 11.0, 11.0), 1.0, color),
                _ => {
                    let l = 5.0;
                    p.linea((cx - l, cy - l), (cx + l, cy + l), 1.0, color);
                    p.linea((cx - l, cy + l), (cx + l, cy - l), 1.0, color);
                }
            }
        }
    }

    /// El raton por encima de la barra: `true` si cambio lo resaltado.
    pub(super) fn raton_en_barra(&mut self, x: f32, y: f32) -> bool {
        let nuevo = self.marco.en(x, y);
        let cambio = nuevo != self.marco.sobre;
        self.marco.sobre = nuevo;
        cambio
    }

    /// Un clic en la barra de titulo.
    pub(super) fn pulsar_barra(&mut self, x: f32, y: f32, derecho: bool) -> Respuesta {
        if derecho {
            return Respuesta::Nada;
        }
        match self.marco.en(x, y) {
            Some(EnBarra::Minimizar) => Respuesta::Minimizar,
            Some(EnBarra::Maximizar) => Respuesta::Maximizar,
            Some(EnBarra::Cerrar) => Respuesta::Cerrar,
            Some(EnBarra::Parte(parte)) => self.cambiar_a(parte),
            None => {
                // Doble clic maximiza (o la devuelve); uno, arrastra.
                let ahora = Instant::now();
                let doble = self
                    .marco
                    .ultimo_clic
                    .is_some_and(|t| ahora.duration_since(t) < DOBLE_CLIC);
                if doble {
                    self.marco.ultimo_clic = None;
                    Respuesta::Maximizar
                } else {
                    self.marco.ultimo_clic = Some(ahora);
                    Respuesta::ArrastrarVentana
                }
            }
        }
    }

    /// Cambia la columna de la izquierda entre los chats y las funciones.
    pub(super) fn cambiar_a(&mut self, parte: Parte) -> Respuesta {
        if self.marco.parte == parte {
            return Respuesta::Nada;
        }
        self.marco.parte = parte;
        self.mesa.elegir(parte == Parte::Mesa);
        self.menu = None;
        self.menu_mas = false;
        if parte != Parte::Chat {
            self.marco.elegida = None;
            if self.archivo.is_some() {
                self.archivo = None;
                self.visto = None;
            }
        }
        Respuesta::Repintar
    }

    /// **La rejilla de Funciones** en la columna de la lista.
    pub(super) fn pintar_funciones(&mut self, p: &Pintor, lista: f32, alto: f32) {
        let c = self.c;
        p.rellenar(caja(0.0, 0.0, lista, alto), c.lista);
        p.rellenar(caja(lista - 1.0, 0.0, 1.0, alto), c.separador);
        let zona = Rect {
            x: 0,
            y: 0,
            ancho: (lista - 1.0) as u32,
            alto: (alto - super::barra::RESERVA).max(0.0) as u32,
        };
        let g = fu::rejilla(zona, MOSAICOS.len(), 100);
        self.marco.columnas = g.columnas;
        p.con_recorte(rf(zona), |p| {
            if g.titulo.alto > 0 {
                let tam = fu::TITULO_TAM;
                let (_, h) = p.medir_texto("Funciones", tam);
                ui::negrita(
                    p,
                    "Funciones",
                    g.titulo.x as f32,
                    g.titulo.y as f32 + (g.titulo.alto as f32 - h) / 2.0,
                    tam,
                    c.texto,
                );
            }
            for (i, (f, r)) in MOSAICOS.iter().zip(&g.mosaicos).enumerate() {
                let elegido = self.marco.elegida == Some(i);
                let sobre = self.encima == Some(Z::Funcion(i));
                pintar_mosaico(p, *f, rf(*r), &g, elegido, sobre, &c);
                self.zonas.poner(rf(*r), Z::Funcion(i));
            }
        });
        self.pintar_pie_de_lista(p, lista, alto, false);
    }

    /// Las teclas con la pestana Funciones delante.
    pub(super) fn tecla_en_funciones(&mut self, t: &Tecla) -> Option<Respuesta> {
        let paso = match t {
            Tecla::Arriba => fu::Paso::Arriba,
            Tecla::Abajo => fu::Paso::Abajo,
            Tecla::Inicio => fu::Paso::Inicio,
            Tecla::Fin => fu::Paso::Fin,
            Tecla::Izquierda => fu::Paso::Izquierda,
            Tecla::Derecha => fu::Paso::Derecha,
            Tecla::Intro => {
                return Some(match self.marco.elegida {
                    Some(i) => self.abrir_mosaico(i),
                    None => Respuesta::Nada,
                });
            }
            Tecla::Esc => return Some(self.cambiar_a(Parte::Chat)),
            _ => return None,
        };
        self.marco.elegida = fu::mover(
            self.marco.elegida,
            paso,
            self.marco.columnas,
            MOSAICOS.len(),
        );
        Some(Respuesta::Repintar)
    }

    /// Lo que hace pulsar el mosaico `i`: Mesa es la otra parte del
    /// interruptor, en esta misma ventana; las demas, su ventana.
    pub(super) fn abrir_mosaico(&mut self, i: usize) -> Respuesta {
        if MOSAICOS.get(i) == Some(&Funcion::Mesa) {
            return self.cambiar_a(Parte::Mesa);
        }
        abrir(i)
    }
}

/// Lo que hace pulsar el mosaico `i`.
pub(super) fn abrir(i: usize) -> Respuesta {
    match MOSAICOS.get(i) {
        Some(&f) => Respuesta::Hacer(Orden::Funcion(f)),
        None => Respuesta::Nada,
    }
}

/// Un mosaico: el circulo de color con el icono en blanco, el titulo y su
/// linea (o, bajito, el icono y el titulo al lado).
fn pintar_mosaico(
    p: &Pintor,
    f: Funcion,
    caja_m: RectF,
    g: &fu::Rejilla,
    elegido: bool,
    sobre: bool,
    c: &super::Colores,
) {
    let (fondo, texto, detalle) = if elegido {
        (
            c.fila_elegida,
            c.texto_elegido,
            con_alfa(c.texto_elegido, 0.8),
        )
    } else if sobre {
        (c.fila_sobre, c.texto, c.apagado)
    } else {
        (c.buscador, c.texto, c.apagado)
    };
    p.rellenar_redondeado(caja_m, fu::RADIO, fondo);
    let lado = fu::ICONO_LADO as f32;
    let relleno = fu::RELLENO as f32;
    let circulo = |cx: f32, cy: f32| {
        p.circulo((cx, cy), lado / 2.0, acento(f));
        let l = lado * 0.58;
        p.icono(
            icono(f),
            caja(cx - l / 2.0, cy - l / 2.0, l, l),
            Color::BLANCO,
        );
    };
    if g.solo_iconos {
        circulo(caja_m.x + caja_m.ancho / 2.0, caja_m.y + caja_m.alto / 2.0);
        return;
    }
    let (titulo, linea) = textos(f);
    let ancho_texto = (caja_m.ancho - 2.0 * relleno).max(0.0);
    let tam = fu::TAM_TITULO;
    if g.con_detalle {
        circulo(
            caja_m.x + relleno + lado / 2.0,
            caja_m.y + relleno + lado / 2.0,
        );
        let y = caja_m.y + relleno + lado + 8.0;
        p.texto_linea(titulo, caja_m.x + relleno, y, tam, ancho_texto, texto);
        let (_, h) = p.medir_texto(titulo, tam);
        p.texto_linea(
            linea,
            caja_m.x + relleno,
            y + h + 2.0,
            fu::TAM_DETALLE,
            ancho_texto,
            detalle,
        );
    } else {
        let cy = caja_m.y + caja_m.alto / 2.0;
        circulo(caja_m.x + relleno + lado / 2.0, cy);
        let (_, h) = p.medir_texto(titulo, tam);
        let x = caja_m.x + relleno + lado + 10.0;
        p.texto_linea(
            titulo,
            x,
            cy - h / 2.0,
            tam,
            (caja_m.x + caja_m.ancho - relleno - x).max(0.0),
            texto,
        );
    }
}
