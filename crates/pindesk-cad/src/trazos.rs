//! **Rectangulos, rayas y capas en pantalla** sobre un [`Constructor`]
//! (sacado de `ventana` el 10-dic-2026 para que no dependa de Windows): la
//! barra y las cotas de las ventanas, las pastillas del satelite y de las
//! marcas.

use crate::modelo::Constructor;

/// Un rectangulo de esquinas redondas (radio `r`), en abanico desde el centro.
#[allow(clippy::too_many_arguments)]
pub(crate) fn redondeado_en(
    c: &mut Constructor,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    r: f64,
    color: u32,
    capa: f64,
) {
    let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0).max(0.0);
    let mut borde = Vec::with_capacity(28);
    for (cx, cy, a0) in [
        (x1 - r, y0 + r, -90.0f64),
        (x1 - r, y1 - r, 0.0),
        (x0 + r, y1 - r, 90.0),
        (x0 + r, y0 + r, 180.0),
    ] {
        for k in 0..=6 {
            let a = (a0 + k as f64 * 15.0).to_radians();
            borde.push([cx + r * a.cos(), cy + r * a.sin()]);
        }
    }
    let centro = [(x0 + x1) / 2.0, (y0 + y1) / 2.0];
    let mut tri = Vec::with_capacity(borde.len() * 3);
    for k in 0..borde.len() {
        tri.extend_from_slice(&[centro, borde[k], borde[(k + 1) % borde.len()]]);
    }
    c.triangulos(&tri, color, Some(capa));
}

/// Lo que va encima se dibuja despues: el modelo ordena por tamano (mayor
/// primero) y por sitio, asi que en la barra y en las cotas el «tamano» es
/// la capa: fondo, rayas, pastillas y marcas, en ese orden.
pub(crate) const CAPA_FONDO: f64 = 1e9;
pub(crate) const CAPA_RAYAS: f64 = 1e7;
pub(crate) const CAPA_ENCIMA: f64 = 1e5;
pub(crate) const CAPA_ARRIBA: f64 = 1e3;

pub(crate) fn rect_en(
    c: &mut Constructor,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    color: u32,
    capa: f64,
) {
    c.triangulos(
        &[[x0, y0], [x1, y0], [x0, y1], [x1, y0], [x1, y1], [x0, y1]],
        color,
        Some(capa),
    );
}

pub(crate) fn rect(c: &mut Constructor, x0: f64, y0: f64, x1: f64, y1: f64, color: u32) {
    rect_en(c, x0, y0, x1, y1, color, CAPA_ENCIMA);
}

/// Una raya gruesa (de `g` pixeles) en pantalla.
pub(crate) fn raya(c: &mut Constructor, a: [f64; 2], b: [f64; 2], g: f64, color: u32) {
    raya_en(c, a, b, g, color, CAPA_RAYAS);
}

pub(crate) fn raya_en(
    c: &mut Constructor,
    a: [f64; 2],
    b: [f64; 2],
    g: f64,
    color: u32,
    capa: f64,
) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l = dx.hypot(dy);
    if l < 1e-9 {
        return;
    }
    let (nx, ny) = (-dy / l * g / 2.0, dx / l * g / 2.0);
    c.triangulos(
        &[
            [a[0] + nx, a[1] + ny],
            [a[0] - nx, a[1] - ny],
            [b[0] + nx, b[1] + ny],
            [a[0] - nx, a[1] - ny],
            [b[0] - nx, b[1] - ny],
            [b[0] + nx, b[1] + ny],
        ],
        color,
        Some(capa),
    );
}
