//! **Que trozo de una hoja se pinta en una foto** (el asistente mirando un
//! rango: `rangoDeHoja` de Android): que celdas, donde cae su esquina en la
//! rejilla y a que escala, para que la imagen tenga el lado pedido y se lea.
//! Aqui solo cuentas; pintarla es de `pindesk-render::hoja_office`.

use crate::hoja::Rango;
use crate::rejilla::Rejilla;

/// Sin rango pedido, de `A1` hasta aqui como mucho (los del movil).
const FILAS_SIN_PEDIR: u32 = 40;
const COLUMNAS_SIN_PEDIR: u32 = 15;
/// Y pedido, tampoco mas que esto: no se leeria nada.
const FILAS_MAXIMAS: u32 = 300;
const COLUMNAS_MAXIMAS: u32 = 80;
/// Por debajo de esta escala las letras no se leen: antes se recorta.
const ESCALA_MINIMA: f64 = 0.45;
/// Y no se agranda mas que esto (como en el movil).
const ESCALA_MAXIMA: f64 = 2.2;
/// Lo que ocupan los encabezados al 100 %, a ojo: letras arriba y numeros a
/// la izquierda (`pindesk_render::hoja_office::medidas_encabezados`).
const ENCABEZADOS: (f64, f64) = (52.0, 20.0);

/// Una foto de un rango: lo que hay que pintar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Encuadre {
    /// Lo que de verdad sale (puede ser menos de lo pedido).
    pub rango: Rango,
    /// La esquina en la rejilla, en px al 100 %.
    pub x: f64,
    pub y: f64,
    pub escala: f64,
    /// La imagen, en px, encabezados incluidos.
    pub ancho: u32,
    pub alto: u32,
}

/// El rango que se mira sin pedir ninguno: lo usado (`ultima_fila` y
/// `ultima_col`, desde 0), desde `A1` y acotado.
pub fn sin_pedir(ultima_fila: u32, ultima_col: u32) -> Rango {
    Rango {
        fila0: 0,
        col0: 0,
        fila1: ultima_fila.min(FILAS_SIN_PEDIR - 1),
        col1: ultima_col.min(COLUMNAS_SIN_PEDIR - 1),
    }
}

/// La ultima fila que puede salir de `pedido`: hasta aqui hay que leer.
pub fn ultima_fila(pedido: Rango) -> u32 {
    pedido
        .fila1
        .min(pedido.fila0.saturating_add(FILAS_MAXIMAS - 1))
}

/// **Encuadra `pedido`** en una imagen con su lado mayor de `lado` px. Si no
/// cabe leyendose, se le quitan filas y columnas del final. `None` si todo lo
/// pedido esta oculto.
pub fn encuadrar(r: &Rejilla, pedido: Rango, lado: u32) -> Option<Encuadre> {
    let lado = f64::from(lado.max(64));
    let mut rango = Rango {
        fila1: ultima_fila(pedido),
        col1: pedido
            .col1
            .min(pedido.col0.saturating_add(COLUMNAS_MAXIMAS - 1)),
        ..pedido
    };
    // Lo que cabe a la escala minima, en px al 100 %.
    let cabe = lado / ESCALA_MINIMA;
    let mide = |g: Rango| {
        let c = r.caja(g);
        (c[2] + ENCABEZADOS.0, c[3] + ENCABEZADOS.1)
    };
    while mide(rango).0 > cabe && rango.col1 > rango.col0 {
        rango.col1 -= 1;
    }
    while mide(rango).1 > cabe && rango.fila1 > rango.fila0 {
        rango.fila1 -= 1;
    }
    let caja = r.caja(rango);
    if caja[2] <= 0.0 || caja[3] <= 0.0 {
        return None;
    }
    let (w, h) = mide(rango);
    // Una sola celda enorme pasa de lo que cabe: la imagen se corta en
    // `lado`, no crece.
    let escala = (lado / w.max(h)).clamp(ESCALA_MINIMA, ESCALA_MAXIMA);
    let px = |v: f64| (v * escala).ceil().clamp(1.0, lado) as u32;
    Some(Encuadre {
        rango,
        x: caja[0],
        y: caja[1],
        escala,
        ancho: px(w),
        alto: px(h),
    })
}

/// `A1:F20` de un rango.
pub fn nombre(r: Rango) -> String {
    let celda = |f: u32, c: u32| format!("{}{}", crate::nombre_columna(c), f + 1);
    format!("{}:{}", celda(r.fila0, r.col0), celda(r.fila1, r.col1))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::{Fuente, Hoja};

    fn rejilla() -> Rejilla {
        let hoja = Hoja::desde_filas(
            "Hoja1".into(),
            Default::default(),
            Default::default(),
            Vec::new(),
            Vec::new(),
        );
        Rejilla::nueva(&hoja, &Fuente::default())
    }

    #[test]
    fn el_rango_sale_entero_y_llena_el_lado() {
        let r = rejilla();
        let p = Rango::leer("B3:F20").unwrap();
        let e = encuadrar(&r, p, 1280).unwrap();
        assert_eq!(e.rango, p);
        assert_eq!((e.x, e.y), (r.x(1), r.y(2)));
        assert!(
            e.ancho.max(e.alto) <= 1280 && e.ancho.max(e.alto) > 700,
            "{e:?}"
        );
        assert_eq!(nombre(e.rango), "B3:F20");
        // Un rango chico no se agranda sin fin.
        let e = encuadrar(&r, Rango::leer("A1").unwrap(), 1280).unwrap();
        assert_eq!(e.escala, ESCALA_MAXIMA);
        assert!(e.ancho < 400, "{e:?}");
    }

    #[test]
    fn un_rango_enorme_se_recorta_hasta_que_se_lea() {
        let r = rejilla();
        let e = encuadrar(&r, Rango::leer("A1:XFD1048576").unwrap(), 768).unwrap();
        assert!(
            e.escala >= ESCALA_MINIMA && e.ancho <= 768 && e.alto <= 768,
            "{e:?}"
        );
        assert!(
            e.rango.col1 < 80 && e.rango.fila1 < 300 && e.rango.fila1 > 20,
            "{e:?}"
        );
        // En la ultima celda de Excel no se desborda.
        let e = encuadrar(&r, Rango::leer("XFD1048576").unwrap(), 768).unwrap();
        assert_eq!(nombre(e.rango), "XFD1048576:XFD1048576");
    }

    #[test]
    fn sin_pedir_nada_sale_lo_usado_desde_a1() {
        assert_eq!(nombre(sin_pedir(4, 2)), "A1:C5");
        assert_eq!(nombre(sin_pedir(9999, 99)), "A1:O40");
    }
}
