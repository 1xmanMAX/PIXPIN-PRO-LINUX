//! **El cromo de los visores, del tono de lo que se ve** (26-dic-2026, Android
//! `ui/CromoDelVisor.kt`): de dia, piezas casi blancas con el dibujo en negro;
//! de noche, casi negras con el dibujo en blanco y un filo fino. Antes eran
//! siempre un cristal oscuro con la tinta blanca, tambien sobre una hoja de
//! dia.
//!
//! Lo usa todo lo que flota sobre un documento: la barra de arriba, el riel,
//! las pastillas, la caja de buscar y el boton de pantalla completa. «De
//! noche» es la luna/sol de los visores, no el tema de la aplicacion. Colores
//! en `0xRRGGBB`; el alfa lo pone quien pinta.

/// Los colores de las piezas, en un tono.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cromo {
    pub fondo: u32,
    pub tinta: u32,
    pub gris: u32,
    /// Una raya que separa, y el fondo de una pastilla de dentro.
    pub raya: u32,
    /// Lo que se senala dentro de una pieza (el capitulo que se lee, sin
    /// conexion): dorado; de dia, mas oscuro para que se lea.
    pub destacado: u32,
}

pub const DIA: Cromo = Cromo {
    fondo: 0xfcfcfd,
    tinta: 0x111113,
    gris: 0x6b6b73,
    raya: 0xd9d9df,
    destacado: 0x9a6a00,
};

pub const NOCHE: Cromo = Cromo {
    fondo: 0x1c1c1e,
    tinta: 0xf5f5f7,
    gris: 0x9a9aa2,
    raya: 0x3a3a42,
    destacado: 0xe8c06a,
};

pub const fn de(noche: bool) -> &'static Cromo {
    if noche { &NOCHE } else { &DIA }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// El contraste de WCAG entre dos colores.
    fn contraste(a: u32, b: u32) -> f64 {
        let luz = |c: u32| {
            let v = |d: u32| {
                let x = f64::from((c >> d) & 0xff) / 255.0;
                if x <= 0.03928 {
                    x / 12.92
                } else {
                    ((x + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * v(16) + 0.7152 * v(8) + 0.0722 * v(0)
        };
        let (x, y) = (luz(a), luz(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn todo_se_lee_en_los_dos_tonos() {
        for c in [DIA, NOCHE] {
            assert!(contraste(c.tinta, c.fondo) > 12.0, "{c:?}");
            assert!(contraste(c.gris, c.fondo) > 4.5, "{c:?}");
            assert!(contraste(c.destacado, c.fondo) > 4.5, "{c:?}");
        }
        assert_eq!(de(true), &NOCHE);
        assert_eq!(de(false), &DIA);
    }
}
