//! **Las cuentas del hueco de una foto en su burbuja** (27-dic-2026, Android
//! `EncajeDeFoto`, las del iPhone): la foto sale **entera**, de borde a borde,
//! y es la burbuja la que se ajusta a ella. Y lo que mide un sticker, que no
//! lleva burbuja.

/// Lo mas ancha que sale una foto, y lo menos que se le da (logicos).
pub const ANCHO: f32 = 340.0;
pub const ANCHO_MINIMO: f32 = 160.0;
/// Hasta aqui se agranda una foto pequena: que quepan el codigo y la hora.
pub const MINIMO: f32 = 200.0;
/// Un tercio mas de alto que de ancho.
pub const ALTO_POR_ANCHO: f32 = 1.35;
/// El cuadro en el que cabe un sticker.
pub const STICKER: f32 = 176.0;

/// Lo mas que ocupa una foto con `tope` de ancho en la burbuja (en pixeles, a
/// la escala `e`).
pub fn hueco(tope: f32, e: f32) -> (f32, f32) {
    let ancho = (ANCHO * e).min(tope.max(ANCHO_MINIMO * e));
    (ancho, ancho * ALTO_POR_ANCHO)
}

/// Lo que ocupa una imagen de `ancho` x `alto` pixeles dentro de `hueco`,
/// entera: a dos pixeles por punto (a la escala `e`) si cabe, y encogida si no.
/// Una muy pequena se agranda solo hasta `minimo` de ancho.
pub fn tamano(ancho: f32, alto: f32, hueco: (f32, f32), minimo: f32, e: f32) -> (f32, f32) {
    if ancho <= 0.0 || alto <= 0.0 {
        return hueco;
    }
    let k = (hueco.0 / ancho)
        .min(hueco.1 / alto)
        .min((e / 2.0).max(minimo * e / ancho));
    ((ancho * k).max(1.0), (alto * k).max(1.0))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_foto_sale_entera_por_el_ancho_o_por_el_alto() {
        let h = hueco(318.0, 1.0);
        assert_eq!(h, (318.0, 318.0 * 1.35));
        assert_eq!(hueco(600.0, 1.0).0, 340.0, "nunca mas de 340");
        assert_eq!(hueco(600.0, 1.5).0, 510.0, "a la escala de la ventana");
        assert_eq!(tamano(2000.0, 1000.0, h, MINIMO, 1.0), (318.0, 159.0));
        let alta = tamano(1000.0, 3000.0, h, MINIMO, 1.0);
        assert!((alta.1 - h.1).abs() < 0.01 && (alta.0 - h.1 / 3.0).abs() < 0.01);
        assert_eq!(tamano(0.0, 0.0, h, MINIMO, 1.0), h);
        // Una mediana, a dos pixeles por punto; una muy chica, hasta 200.
        assert_eq!(tamano(500.0, 300.0, h, MINIMO, 1.0), (250.0, 150.0));
        assert_eq!(
            tamano(500.0, 300.0, (477.0, 644.0), MINIMO, 1.5),
            (375.0, 225.0)
        );
        assert_eq!(tamano(100.0, 50.0, h, MINIMO, 1.0), (200.0, 100.0));
    }
}
