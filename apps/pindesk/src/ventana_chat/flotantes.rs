//! **Lo que flota sobre el historial** (22-nov-2026, el dueno, probando la
//! v0.24.8 en su equipo: «la barra de los mensajes fijados sigue siendo un
//! rectangulo» y «la de abajo no flota de verdad: sigue dentro de una caja
//! oscura»). Lo que va encima de las burbujas no es una franja de lado a
//! lado sino pastillas sueltas con su sombra, y lo que hay detras se sigue
//! viendo alrededor: como la barra de fijados nueva de Telegram y como la
//! isla y la cabecera del movil (`CabeceraFlotante.kt`).
//!
//! Aqui, la pieza comun: la pastilla con sombra. La geometria del fijado es
//! `Disposicion::fijado_pastilla` (`pindesk_ui::chat`, con sus pruebas).

use super::Tema;
use pindesk_render::{Pintor, RectF};

/// **Una pastilla flotante**: extremos redondos enteros, la sombra suave de
/// la isla (`caja_dibujo::sombra_isla`, la `shadowElevation` del movil) y el
/// relleno y el filete de las pastillas de la cabecera (`pildora`).
pub(super) fn pastilla(p: &Pintor, tema: &Tema, r: RectF, e: f32) {
    if r.ancho <= 0.0 || r.alto <= 0.0 {
        return;
    }
    let radio = r.alto.min(r.ancho) / 2.0;
    crate::caja_dibujo::sombra_isla(p, r, radio, e);
    super::pildora(p, tema, r, e);
}
