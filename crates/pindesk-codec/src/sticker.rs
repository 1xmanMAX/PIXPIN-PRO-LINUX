//! **Hacer un sticker de una imagen** (27-dic-2026, Android `Stickers.kt`): la
//! que ya viene recortada (con su transparencia), tal cual; de una foto, lo
//! principal ([`crate::sujeto`]). Siempre un PNG recortado a lo pintado y de
//! [`LADO`] como mucho.

use crate::imagen::{ImagenRgba, codificar_png, redimensionar};

/// El lado mayor: de sobra para verlo y ligero para enviarlo.
pub const LADO: u32 = 512;
/// Por debajo de este alfa, el pixel esta vacio; y con mas de este tanto
/// vacio, es un recorte de verdad.
const ALFA_VACIO: u8 = 16;
const PARTE_VACIA: f64 = 0.03;

/// Lo que ocupa lo pintado (`x, y, ancho, alto`), sin los bordes
/// transparentes, y si le falta un trozo de verdad (no un pixel suelto).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Recorte {
    pub caja: (u32, u32, u32, u32),
    pub transparente: bool,
}

/// `None` si la imagen no tiene transparencia o esta vacia entera.
pub fn recorte(i: &ImagenRgba) -> Option<Recorte> {
    if i.ancho == 0 || i.alto == 0 || i.pixeles.len() != i.bytes_esperados() || i.es_opaca() {
        return None;
    }
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
    let mut vacios = 0u64;
    for (k, p) in i.pixeles.chunks_exact(4).enumerate() {
        if p[3] < ALFA_VACIO {
            vacios += 1;
            continue;
        }
        let (x, y) = (k as u32 % i.ancho, k as u32 / i.ancho);
        x0 = x0.min(x);
        x1 = x1.max(x);
        y0 = y0.min(y);
        y1 = y1.max(y);
    }
    if x0 == u32::MAX {
        return None;
    }
    Some(Recorte {
        caja: (x0, y0, x1 - x0 + 1, y1 - y0 + 1),
        transparente: vacios as f64 > f64::from(i.ancho) * f64::from(i.alto) * PARTE_VACIA,
    })
}

/// Un PNG recortado a lo pintado y de [`LADO`] como mucho.
pub fn png(i: &ImagenRgba) -> Option<Vec<u8>> {
    let (x, y, w, h) = recorte(i).map_or((0, 0, i.ancho, i.alto), |r| r.caja);
    let mut pixeles = Vec::with_capacity((w * h * 4) as usize);
    for fila in y..y + h {
        let desde = ((fila * i.ancho + x) * 4) as usize;
        pixeles.extend_from_slice(i.pixeles.get(desde..desde + (w * 4) as usize)?);
    }
    let mut hecha = ImagenRgba {
        ancho: w,
        alto: h,
        pixeles,
    };
    let mayor = w.max(h);
    if mayor > LADO {
        let k =
            |v: u32| ((f64::from(v) * f64::from(LADO) / f64::from(mayor)).round() as u32).max(1);
        hecha = redimensionar(hecha, k(w), k(h)).ok()?;
    }
    codificar_png(&hecha).ok()
}

/// **De una imagen cualquiera, su sticker** (el PNG); `None` si no se
/// distingue nada que recortar.
pub fn hacer(i: &ImagenRgba) -> Option<Vec<u8>> {
    if recorte(i).is_some_and(|r| r.transparente) {
        return png(i);
    }
    png(&crate::sujeto::sacar(i)?)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn figura(lado: u32, dentro: (u32, u32, u32, u32)) -> ImagenRgba {
        let (x0, y0, w, h) = dentro;
        ImagenRgba {
            ancho: lado,
            alto: lado,
            pixeles: (0..lado * lado)
                .flat_map(|k| {
                    let (x, y) = (k % lado, k / lado);
                    let es = (x0..x0 + w).contains(&x) && (y0..y0 + h).contains(&y);
                    [200, 40, 40, if es { 255 } else { 0 }]
                })
                .collect(),
        }
    }

    #[test]
    fn un_recorte_se_conoce_por_lo_que_le_falta() {
        let r = recorte(&figura(100, (10, 20, 30, 40))).unwrap();
        assert_eq!(r.caja, (10, 20, 30, 40));
        assert!(r.transparente);
        // Un pixel suelto no hace un recorte, ni una foto entera.
        let mut casi = figura(100, (0, 0, 100, 100));
        assert_eq!(recorte(&casi), None);
        casi.pixeles[3] = 0;
        assert!(!recorte(&casi).unwrap().transparente);
        assert_eq!(recorte(&figura(10, (0, 0, 0, 0))), None, "vacia entera");
    }

    #[test]
    fn el_png_va_recortado_a_la_figura_y_de_512_como_mucho() {
        let png = hacer(&figura(1200, (100, 100, 1000, 500))).unwrap();
        let hecho = crate::imagen::cargar_bytes(&png).unwrap();
        assert_eq!((hecho.ancho, hecho.alto), (512, 256));
        let chico = hacer(&figura(100, (10, 20, 30, 40))).unwrap();
        let chico = crate::imagen::cargar_bytes(&chico).unwrap();
        assert_eq!((chico.ancho, chico.alto), (30, 40), "no se agranda");
    }
}
