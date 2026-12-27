//! **Los colores del iPhone, el iPad y el Mac** (Android `505b3660e`,
//! `Paleta` de `ui/theme/Theme.kt`, 26-dic-2026; el dueno, con su guia de
//! funciones: «que use los mismos colores»): el gris agrupado y los colores
//! de sistema de iOS, cada uno con su par de dia y de noche. De aqui sale el
//! estilo **de siempre** (el chat, las ventanas de las funciones, Ajustes y
//! la bandeja); con Aurora, un color del tema o Cosmos mandan los suyos.
//!
//! El acento lleva blanco encima, como en iOS: 4,0 a 1 de dia y 3,6 de
//! noche, por encima del 3 a 1 de iconos y letra grande pero por debajo del
//! 4,5 de la letra pequena. Es a proposito, y [`MINIMO_ACENTO`] y
//! [`MINIMO_GRIS`] son lo que piden las pruebas a esos pares.
//!
//! El verde y el naranja de iOS **no se leen como letra sobre blanco** (2,2
//! a 1): para letras de dia estan los tonos hondos de
//! [`crate::paleta_ventanas`].

/// Un color de dia y su pareja de noche, en `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Par {
    pub dia: u32,
    pub noche: u32,
}

impl Par {
    pub const fn de(self, noche: bool) -> u32 {
        if noche { self.noche } else { self.dia }
    }
}

const fn par(dia: u32, noche: u32) -> Par {
    Par { dia, noche }
}

pub const ACENTO: Par = par(0x007AFF, 0x0A84FF);
pub const FONDO: Par = par(0xF2F2F7, 0x1C1C1E);
pub const TARJETA: Par = par(0xFFFFFF, 0x2A2A2D);
pub const TARJETA_ENCIMA: Par = par(0xE9E9EE, 0x313134);
pub const CAJA: Par = par(0xE5E5EA, 0x2C2C2E);
pub const CAJA_ELEGIDA: Par = par(0xD1D1D6, 0x3A3A3C);
pub const TEXTO: Par = par(0x1C1C1E, 0xF5F5F7);
pub const GRIS: Par = par(0x6E6E73, 0x98989D);
pub const ROJO: Par = par(0xFF3B30, 0xFF453A);
pub const VERDE: Par = par(0x34C759, 0x30D158);
pub const NARANJA: Par = par(0xFF9500, 0xFF9F0A);

/// El degradado de un recordatorio y el de una llamada, de la esquina de
/// arriba a la izquierda a la de abajo a la derecha. No cambian de noche.
pub const RECORDATORIO: [u32; 2] = [0xD9480F, 0xF08C00];
pub const LLAMADA: [u32; 2] = [0x15803D, 0x27A857];

/// Los contenedores del esquema de siempre del movil (`LightColors` y
/// `DarkColors`): lo elegido aguado y lo que avisa, con su tinta.
pub const CONTENEDOR: Par = par(0xD6E8FF, 0x0B3A6B);
pub const SOBRE_CONTENEDOR: Par = par(0x00305F, 0xD6E8FF);
pub const SECUNDARIO: Par = par(0xE1EEFF, 0x1F3A57);
pub const SOBRE_SECUNDARIO: Par = par(0x00284F, 0xD6E8FF);
pub const TERCIARIO: Par = par(0xB25000, 0xFF9F0A);
pub const SOBRE_TERCIARIO: Par = par(0xFFFFFF, 0x2B1700);
pub const TERCIARIO_CONTENEDOR: Par = par(0xFFE3BF, 0x5C3A00);
pub const SOBRE_TERCIARIO_CONTENEDOR: Par = par(0x3A1D00, 0xFFE0B5);

/// Lo que se le pide al blanco sobre el acento o el rojo, y al acento como
/// icono o letra grande.
pub const MINIMO_ACENTO: f64 = 3.0;
/// Lo que se le pide al texto gris sobre las cajas.
pub const MINIMO_GRIS: f64 = 3.9;

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::aurora::contraste;

    /// Los de la guia, uno a uno: si cambian, dejan de ser los del iPhone.
    #[test]
    fn son_los_del_iphone() {
        for (p, dice) in [
            (ACENTO, "007AFF/0A84FF"),
            (FONDO, "F2F2F7/1C1C1E"),
            (TARJETA, "FFFFFF/2A2A2D"),
            (CAJA, "E5E5EA/2C2C2E"),
            (TEXTO, "1C1C1E/F5F5F7"),
            (GRIS, "6E6E73/98989D"),
            (ROJO, "FF3B30/FF453A"),
            (VERDE, "34C759/30D158"),
            (NARANJA, "FF9500/FF9F0A"),
        ] {
            assert_eq!(format!("{:06X}/{:06X}", p.dia, p.noche), dice);
        }
    }

    #[test]
    fn se_lee_de_dia_y_de_noche() {
        for noche in [false, true] {
            let c = |a: Par, b: Par| contraste(a.de(noche), b.de(noche));
            for f in [FONDO, TARJETA, TARJETA_ENCIMA, CAJA] {
                assert!(c(TEXTO, f) >= 4.5);
                assert!(c(GRIS, f) >= MINIMO_GRIS, "{f:?} {}", c(GRIS, f));
            }
            for (t, f) in [
                (SOBRE_CONTENEDOR, CONTENEDOR),
                (SOBRE_SECUNDARIO, SECUNDARIO),
                (SOBRE_TERCIARIO, TERCIARIO),
                (SOBRE_TERCIARIO_CONTENEDOR, TERCIARIO_CONTENEDOR),
            ] {
                assert!(c(t, f) >= 4.5, "{t:?} sobre {f:?}");
            }
            for p in [ACENTO, ROJO] {
                assert!(contraste(0xFFFFFF, p.de(noche)) >= MINIMO_ACENTO);
                assert!(c(p, FONDO) >= MINIMO_ACENTO);
            }
        }
        // Caso negativo: el naranja de iOS no vale de letra sobre blanco.
        assert!(contraste(NARANJA.dia, 0xFFFFFF) < 3.0);
        assert!(contraste(TERCIARIO.dia, 0xFFFFFF) >= 4.5);
    }
}
