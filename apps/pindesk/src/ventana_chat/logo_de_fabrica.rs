//! **El logo de fabrica de los chats de la app** (22-nov-2026, el dueno:
//! «Asistente, Enviados y Mensajes guardados tienen que venir con un logo
//! por defecto en la bola donde iria la foto»): el circulo en degradado de
//! Aurora con un dibujo blanco encima, como las fotos de emoji
//! (`logo::pintar_fondo`). Cual toca y con que color lo dice
//! `pindesk_proyecto::avatar::DeFabrica`; aqui solo se pinta.
//!
//! - «Asistente»: las chispas (`auto_awesome`), el icono del asistente en
//!   el movil.
//! - «Enviados»: el avion de papel (`send`), lo que llega de mis aparatos.
//! - «Mensajes guardados»: el marcador lleno (`bookmark`), el del movil.
//!
//! Lo pinta `logo::pintar` cuando el chat no tiene foto propia, asi que sale
//! en todos los sitios donde va su bola: la lista, la cabecera, la ficha
//! del chat y los resultados de buscar en los chats. Una foto que ponga el
//! usuario (imagen, emoji o fondo) manda sobre el.

use pindesk_proyecto::almacen::Ficha;
use pindesk_proyecto::avatar::DeFabrica;
use pindesk_render::icono::{Icono, material as mi};
use pindesk_render::{Color, Pintor, RectF};

/// Lo que mide el dibujo respecto del circulo: como el emoji de una foto
/// (`logo::pintar_emoji`, 0.52), un pelo mas porque un icono de Material
/// deja aire dentro de su caja de 24.
const DIBUJO: f32 = 0.56;

/// El dibujo de cada uno.
fn dibujo(f: DeFabrica) -> &'static Icono {
    match f {
        DeFabrica::Asistente => &mi::AUTO_AWESOME,
        DeFabrica::Enviados => &mi::SEND,
        DeFabrica::Guardados => &mi::BOOKMARK,
    }
}

/// Lo que se corre el dibujo para que se vea centrado, en fracciones del
/// circulo: el avion de `send` tiene su peso a la izquierda (la punta, a la
/// derecha, es fina) y centrado por su caja parece caido hacia atras.
fn correccion(f: DeFabrica) -> (f32, f32) {
    match f {
        DeFabrica::Enviados => (0.03, 0.0),
        _ => (0.0, 0.0),
    }
}

/// **Pinta el logo de fabrica de `f`** en `caja` si es uno de los chats de
/// la app. `false` si no lo es: quien llama pinta lo suyo.
pub(super) fn pintar(p: &Pintor, f: &Ficha, caja: RectF) -> bool {
    let Some(cual) = DeFabrica::de(f) else {
        return false;
    };
    pintar_el(p, cual, caja);
    true
}

/// El circulo y su dibujo.
pub(super) fn pintar_el(p: &Pintor, cual: DeFabrica, caja: RectF) {
    super::logo::pintar_fondo(p, caja, cual.fondo());
    let lado = caja.ancho.min(caja.alto) * DIBUJO;
    let (dx, dy) = correccion(cual);
    p.icono(
        dibujo(cual),
        RectF {
            x: caja.x + (caja.ancho - lado) / 2.0 + dx * caja.ancho,
            y: caja.y + (caja.alto - lado) / 2.0 + dy * caja.alto,
            ancho: lado,
            alto: lado,
        },
        Color::BLANCO,
    );
}

/// El dibujo solo, para un menu o una lista con iconos en vez de bolas (los
/// destinos de «Reenviar»).
pub(super) fn icono(f: &Ficha) -> Option<&'static Icono> {
    DeFabrica::de(f).map(dibujo)
}
