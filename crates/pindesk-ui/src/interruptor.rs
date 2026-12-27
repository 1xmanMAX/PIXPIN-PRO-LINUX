//! El **interruptor Chat · Mesa · Funciones** de la barra de titulo del
//! chat: las cuentas, sin pintar nada.
//!
//! Desde el 13-dic-2026 vuelve a tener tres partes: Mesa (Android PT5, las
//! paginas y las colecciones) va entre el chat y las funciones, como en el
//! movil.
//!
//! Hasta el 25-oct-2026 tenia tres partes (Chat · Proyectos · Figuras). La
//! pantalla de Proyectos se quito (el usuario: «los proyectos no sirven»), y
//! «Figuras» paso a ser «Funciones»: la rejilla de las funciones fuertes
//! (`funciones`), con las figuras dentro.

use pindesk_geom::Rect;

/// El interruptor de la barra de titulo, con sus tres partes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Interruptor {
    pub caja: Rect,
    pub chat: Rect,
    /// Mesa: las paginas y las colecciones (Android PT5).
    pub mesa: Rect,
    /// Las funciones (`funciones`); hasta el 25-oct-2026, las figuras.
    pub funciones: Rect,
}

/// Lo que mide cada parte del interruptor.
pub const INTERRUPTOR_MITAD: u32 = 76;
/// Lo que se le quita al alto de la barra, repartido arriba y abajo.
pub const INTERRUPTOR_AIRE_Y: u32 = 3;
/// Cuantas partes tiene.
pub const PARTES: u32 = 3;
/// La letra de sus palabras.
pub const INTERRUPTOR_TAM: f32 = 11.0;
/// Lo mas pequena que se queda en una ventana estrecha.
pub const INTERRUPTOR_TAM_MIN: f32 = 7.5;
/// Lo que le deja a cada lado su palabra.
pub const INTERRUPTOR_AIRE_X: f32 = 5.0;

/// **Una sola letra para las tres partes** (Android `1b03a587f`,
/// 27-dic-2026): con poco sitio encogen todas a la vez, no solo la que no
/// cabe. `anchos`, lo que miden las palabras a [`INTERRUPTOR_TAM`]; `parte`,
/// lo que mide cada parte (los dos, en pixeles fisicos; `e`, la escala). En
/// logicos.
pub fn letra(anchos: &[f32], parte: u32, e: f32) -> f32 {
    let mayor = anchos.iter().copied().fold(0.0, f32::max);
    let sitio = parte as f32 - 2.0 * INTERRUPTOR_AIRE_X * e;
    if mayor <= sitio {
        return INTERRUPTOR_TAM;
    }
    (INTERRUPTOR_TAM * sitio / mayor).max(INTERRUPTOR_TAM_MIN)
}

fn e(v: u32, escala: u32) -> u32 {
    v * escala / 100
}

/// El interruptor, centrado en la barra de titulo y sin pisar sus botones:
/// en una ventana estrecha se corre a la izquierda de ellos. `hasta` es donde
/// empiezan los botones de minimizar, maximizar y cerrar; `desde`, donde acaba
/// el nombre del programa.
pub fn interruptor(barra: Rect, desde: i32, hasta: i32, escala: u32) -> Interruptor {
    let aire = e(INTERRUPTOR_AIRE_Y, escala);
    // En una ventana estrecha las partes se encogen para caber entre el
    // nombre del programa y los botones de la ventana.
    let sitio = (hasta - desde - aire as i32).max(0) as u32 / PARTES;
    let mitad = e(INTERRUPTOR_MITAD, escala).min(sitio.max(1));
    let ancho = PARTES * mitad;
    let alto = barra.alto.saturating_sub(2 * aire).max(1);
    let centrado = barra.x + (barra.ancho as i32 - ancho as i32) / 2;
    let x = centrado.min(hasta - ancho as i32 - aire as i32).max(desde);
    let caja = Rect {
        x,
        y: barra.y + aire as i32,
        ancho,
        alto,
    };
    Interruptor {
        caja,
        chat: Rect {
            ancho: mitad,
            ..caja
        },
        mesa: Rect {
            x: caja.x + mitad as i32,
            ancho: mitad,
            ..caja
        },
        funciones: Rect {
            x: caja.x + 2 * mitad as i32,
            ancho: mitad,
            ..caja
        },
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn r(x: i32, y: i32, ancho: u32, alto: u32) -> Rect {
        Rect { x, y, ancho, alto }
    }

    #[test]
    fn con_poco_sitio_encogen_las_tres_palabras_a_la_vez() {
        // Caben: la de siempre.
        assert_eq!(letra(&[22.0, 26.0, 50.0], 76, 1.0), INTERRUPTOR_TAM);
        // «Funktionen» no cabe en 58: la misma letra, menor, para todas.
        let t = letra(&[22.0, 26.0, 60.0], 58, 1.0);
        assert!((t - 11.0 * 48.0 / 60.0).abs() < 1e-4);
        // A 200 % sale lo mismo, y nunca baja de la minima.
        assert!((letra(&[44.0, 52.0, 120.0], 116, 2.0) - t).abs() < 1e-4);
        assert_eq!(letra(&[60.0], 5, 1.0), INTERRUPTOR_TAM_MIN);
    }

    #[test]
    fn el_interruptor_va_centrado_y_no_pisa_los_botones_de_la_ventana() {
        let barra = r(0, 0, 1024, 24);
        let i = interruptor(barra, 80, 1024 - 108, 100);
        assert_eq!(i.caja.x, (1024 - 3 * 76) / 2);
        assert_eq!(i.chat.derecha(), i.mesa.x);
        assert_eq!(i.mesa.derecha(), i.funciones.x);
        assert_eq!(i.funciones.derecha(), i.caja.derecha());
        assert!(i.caja.alto < 24);
        // Estrecha: se corre a la izquierda de los botones, pero nunca encima
        // del nombre del programa.
        let estrecha = interruptor(r(0, 0, 380, 24), 80, 380 - 108, 100);
        assert!(estrecha.caja.derecha() <= 380 - 108);
        assert!(estrecha.caja.x >= 80);
    }
}
