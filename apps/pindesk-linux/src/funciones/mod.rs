//! **Las Funciones en Linux**: cada mosaico de la pestana Funciones abre su
//! ventana, como en Windows (`ventana_chat/funciones.rs::hacer`), sobre los
//! MISMOS ficheros, para que lo hecho aqui se vea en Windows y en Android:
//!
//! - Tareas: las mini-apps `tareas` de todos los chats (`mini`).
//! - Horario: `horario.md`, el texto de las clases de Windows.
//! - Timeline: `timeline/momentos.jsonl` (`pindesk_timeline`).
//! - Figuras: la biblioteca del chat «Asistente» (`biblioteca`).
//! - Cuadernos: los lienzos de todos los chats.
//! - Lienzo y Cuaderno de hojas: un lienzo nuevo en «Mensajes guardados»,
//!   en el formato unico (`.excalidraw` con sus hojas).
//! - Grabar: la reunion o la clase, con el microfono de PipeWire o ALSA,
//!   como nota de voz en «Mensajes guardados».
//! - Color del tema: `color_tema` de `pindesk.toml`, el mismo ajuste.
//!
//! La galeria de capturas ya tenia su ventana (`galeria.rs`).

use std::path::PathBuf;

use pindesk_render::icono::Icono;
use pindesk_render::{Color, Pintor, RectF};
use pindesk_ui::funciones::Funcion;
use winit::window::{Window, WindowAttributes};

use crate::principal::{CLARO, Colores, OSCURO};
use crate::ui::{self, Pantalla, caja};

mod color;
mod cuadernos;
mod figuras;
mod grabar;
mod horario;
pub mod lienzo;
mod tareas;
mod timeline;

/// La ventana de la funcion `f` (todas menos la galeria, que es la suya).
pub fn ventana(f: Funcion, raiz: PathBuf, oscuro: bool) -> (WindowAttributes, Box<dyn Pantalla>) {
    let (titulo, _) = crate::principal::textos_de_funcion(f);
    let (ancho, alto, pantalla): (f64, f64, Box<dyn Pantalla>) = match f {
        Funcion::Tareas => (760.0, 680.0, Box::new(tareas::Tareas::nueva(raiz, oscuro))),
        Funcion::Horario => (
            980.0,
            700.0,
            Box::new(horario::Horario::nuevo(raiz, oscuro)),
        ),
        Funcion::Timeline => (
            720.0,
            760.0,
            Box::new(timeline::Timeline::nuevo(raiz, oscuro)),
        ),
        Funcion::Figuras => (
            900.0,
            680.0,
            Box::new(figuras::Figuras::nuevas(raiz, oscuro)),
        ),
        Funcion::Cuadernos => (
            860.0,
            680.0,
            Box::new(cuadernos::Cuadernos::nuevos(raiz, oscuro)),
        ),
        Funcion::Lienzo => (
            1100.0,
            760.0,
            Box::new(lienzo::Lienzo::nuevo(raiz, lienzo::Clase::Lienzo, oscuro)),
        ),
        Funcion::CuadernoDelLienzo => (
            1100.0,
            820.0,
            Box::new(lienzo::Lienzo::nuevo(raiz, lienzo::Clase::Cuaderno, oscuro)),
        ),
        Funcion::Grabar => (460.0, 560.0, Box::new(grabar::Grabar::nueva(raiz, oscuro))),
        Funcion::Color => (
            520.0,
            600.0,
            Box::new(color::ColorDelTema::nuevo(raiz, oscuro)),
        ),
        // La galeria la abre `app.rs` con la suya; la comunidad no sale en
        // Linux (sin cuenta). Por si acaso, la de Color.
        // Mesa es una parte de la ventana de PinDesk (`principal_marco.rs`).
        Funcion::Galeria | Funcion::Comunidad | Funcion::Mesa => (
            520.0,
            600.0,
            Box::new(color::ColorDelTema::nuevo(raiz, oscuro)),
        ),
    };
    let atr = Window::default_attributes()
        .with_title(format!("PinDesk — {titulo}"))
        .with_inner_size(winit::dpi::LogicalSize::new(ancho, alto))
        .with_min_inner_size(winit::dpi::LogicalSize::new(420.0, 360.0));
    (atr, pantalla)
}

/// Los colores de la ventana de PinDesk, los mismos aqui.
pub(crate) fn colores(oscuro: bool) -> Colores {
    if oscuro { OSCURO } else { CLARO }
}

/// El alto de la cabecera de una ventana de funcion.
pub(crate) const CABECERA: f32 = 64.0;

/// **La cabecera de una funcion**: el circulo de su color con su icono, su
/// nombre y una linea debajo. Devuelve donde acaba el texto (para poner
/// botones a la derecha).
pub(crate) fn cabecera(p: &Pintor, c: &Colores, f: Funcion, linea: &str, ancho: f32) -> f32 {
    p.rellenar(caja(0.0, 0.0, ancho, CABECERA), c.lista);
    p.rellenar(caja(0.0, CABECERA - 1.0, ancho, 1.0), c.separador);
    let lado = 38.0;
    let (cx, cy) = (16.0 + lado / 2.0, CABECERA / 2.0);
    p.circulo((cx, cy), lado / 2.0, crate::principal::acento_de_funcion(f));
    let l = lado * 0.58;
    p.icono(
        crate::principal::icono_de_funcion(f),
        caja(cx - l / 2.0, cy - l / 2.0, l, l),
        Color::BLANCO,
    );
    let (titulo, _) = crate::principal::textos_de_funcion(f);
    ui::negrita(p, titulo, 66.0, 13.0, 17.0, c.texto);
    let hueco = (ancho - 260.0).max(80.0);
    p.texto_linea(linea, 66.0, 37.0, 12.0, hueco, c.apagado);
    // Termina donde acabe lo mas ancho: el titulo o la linea de debajo.
    let w = p
        .medir_texto(titulo, 17.0)
        .0
        .max(p.medir_texto(linea, 12.0).0.min(hueco));
    66.0 + w
}

/// Un boton de pastilla con icono (opcional) y texto. `fuerte`: relleno del
/// color de enviar, con letra blanca.
#[allow(clippy::too_many_arguments)]
pub(crate) fn boton(
    p: &Pintor,
    c: &Colores,
    r: RectF,
    icono: Option<&Icono>,
    texto: &str,
    fuerte: bool,
    sobre: bool,
) {
    let (fondo, tinta) = if fuerte {
        (c.enviar, Color::BLANCO)
    } else {
        (c.buscador, c.texto)
    };
    p.rellenar_redondeado(r, r.alto / 2.0, fondo);
    if sobre {
        p.rellenar_redondeado(r, r.alto / 2.0, Color { a: 0.12, ..c.texto });
    }
    let (w, h) = p.medir_texto(texto, 13.0);
    let con_icono = if icono.is_some() { 24.0 } else { 0.0 };
    let x = r.x + (r.ancho - w - con_icono) / 2.0;
    if let Some(i) = icono {
        p.icono(i, caja(x, r.y + (r.alto - 18.0) / 2.0, 18.0, 18.0), tinta);
    }
    p.texto(texto, x + con_icono, r.y + (r.alto - h) / 2.0, 13.0, tinta);
}

/// Un campo de una linea, redondo, con su pista cuando esta vacio.
pub(crate) fn campo(p: &Pintor, c: &Colores, r: RectF, escrito: &str, pista: &str, foco: bool) {
    p.rellenar_redondeado(r, r.alto / 2.0, c.buscador);
    if foco {
        p.trazar_redondeado(r, r.alto / 2.0, 1.5, c.enviar);
    }
    let (texto, color) = if escrito.is_empty() {
        (pista, c.apagado)
    } else {
        (escrito, c.texto)
    };
    let (_, h) = p.medir_texto("Ag", 14.0);
    let y = r.y + (r.alto - h) / 2.0;
    let ancho = r.ancho - 32.0;
    // Lo ultimo escrito siempre a la vista: si no cabe, se ve el final.
    let (w, _) = p.medir_texto(texto, 14.0);
    let x = if w > ancho && !escrito.is_empty() {
        r.x + 16.0 - (w - ancho)
    } else {
        r.x + 16.0
    };
    p.con_recorte(caja(r.x + 12.0, r.y, r.ancho - 24.0, r.alto), |p| {
        p.texto(texto, x, y, 14.0, color);
        if foco {
            let cx = if escrito.is_empty() {
                r.x + 16.0
            } else {
                x + w + 1.0
            };
            p.rellenar(caja(cx, y, 1.5, h), c.texto);
        }
    });
}

/// Hoy, en dias desde 1970 en la hora local (para las fechas de las tareas
/// y del timeline).
pub(crate) fn hoy_local() -> i64 {
    ui::dia_local(pindesk_sistema::entorno::ahora_utc_ms())
}

/// El desfase de la hora local respecto de UTC, en milisegundos.
pub(crate) fn desfase_ms() -> i64 {
    pindesk_sistema::entorno::desfase_local_ms()
}
