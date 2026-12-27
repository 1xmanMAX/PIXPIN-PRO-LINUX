//! **Los colores del lienzo** (27-dic-2026, Android `motor/PaletaDelLienzo.kt`
//! y el iPhone): doce tintas y doce fondos a la vista y de un clic; cada uno
//! se cambia por otro y, aparte, los favoritos. Lo recuerda este equipo
//! (`estado.toml`, con las claves y el formato del movil: `lienzo_trazos`,
//! `lienzo_fondos` y `colores_marcados`, `#rrggbb` separados por comas): un
//! dibujo guarda sus colores, no la paleta.
//!
//! Los recientes van aparte ([`crate::selector_color::Recientes`]), como
//! siempre.

use pindesk_motor2d::elemento::ColorRgba;

use crate::selector_color::{escribir_codigo, iguales, leer_codigo};

/// Cuantos colores hay de cada.
pub const CUANTOS: usize = 12;
pub const POR_FILA: usize = 6;
pub const MAXIMO_DE_FAVORITOS: usize = 12;

const fn de_rgb(rgb: u32) -> ColorRgba {
    ColorRgba::opaco(
        ((rgb >> 16) & 0xff) as f32 / 255.0,
        ((rgb >> 8) & 0xff) as f32 / 255.0,
        (rgb & 0xff) as f32 / 255.0,
    )
}

/// Tintas que se leen en papel claro y en papel oscuro, del mismo peso
/// entre si.
pub const TRAZOS: [ColorRgba; CUANTOS] = [
    de_rgb(0x1e1e1e),
    de_rgb(0xe5484d),
    de_rgb(0xf76b15),
    de_rgb(0xffb224),
    de_rgb(0x30a46c),
    de_rgb(0x12a594),
    de_rgb(0x6b7280),
    de_rgb(0x0ea5e9),
    de_rgb(0x3e63dd),
    de_rgb(0x8e4ec6),
    de_rgb(0xe93d82),
    de_rgb(0x9a6b4f),
];

/// Los mismos, claros, para rellenar.
pub const FONDOS: [ColorRgba; CUANTOS] = [
    de_rgb(0xffffff),
    de_rgb(0xffd1d3),
    de_rgb(0xffdcc3),
    de_rgb(0xffecb8),
    de_rgb(0xc4edd6),
    de_rgb(0xbfede6),
    de_rgb(0xe5e7eb),
    de_rgb(0xc4e9fb),
    de_rgb(0xd0dbfb),
    de_rgb(0xe7d3f5),
    de_rgb(0xfbd0e1),
    de_rgb(0xebddd2),
];

/// Los que van en la fila corta del panel: la tinta (en los fondos, nada),
/// el rojo, el verde, el azul y el ambar de la paleta de ahora.
pub const CORTOS: [usize; 5] = [0, 1, 4, 8, 3];

#[derive(Debug, Clone, PartialEq)]
pub struct PaletaDelLienzo {
    pub trazos: [ColorRgba; CUANTOS],
    pub fondos: [ColorRgba; CUANTOS],
    pub favoritos: Vec<ColorRgba>,
}

impl Default for PaletaDelLienzo {
    fn default() -> Self {
        PaletaDelLienzo {
            trazos: TRAZOS,
            fondos: FONDOS,
            favoritos: Vec::new(),
        }
    }
}

impl PaletaDelLienzo {
    pub fn de(&self, fondo: bool) -> &[ColorRgba; CUANTOS] {
        if fondo { &self.fondos } else { &self.trazos }
    }

    /// Pone `c` en el sitio `i`. Devuelve si cambio algo.
    pub fn poner(&mut self, c: ColorRgba, i: usize, fondo: bool) -> bool {
        let lista = if fondo {
            &mut self.fondos
        } else {
            &mut self.trazos
        };
        let c = ColorRgba { a: 1.0, ..c };
        match lista.get_mut(i) {
            Some(x) if *x != c => {
                *x = c;
                true
            }
            _ => false,
        }
    }

    pub fn es_favorito(&self, c: ColorRgba) -> bool {
        self.favoritos.iter().any(|f| iguales(*f, c))
    }

    /// Lo pone delante, o lo quita si ya estaba.
    pub fn alternar_favorito(&mut self, c: ColorRgba) {
        if self.es_favorito(c) {
            self.favoritos.retain(|f| !iguales(*f, c));
        } else {
            self.favoritos.insert(0, ColorRgba { a: 1.0, ..c });
            self.favoritos.truncate(MAXIMO_DE_FAVORITOS);
        }
    }

    /// Si se cambio algun color, para ofrecer volver a los de fabrica.
    pub fn cambiada(&self, fondo: bool) -> bool {
        let fabrica = if fondo { &FONDOS } else { &TRAZOS };
        self.de(fondo)
            .iter()
            .zip(fabrica)
            .any(|(a, b)| !iguales(*a, *b))
    }

    pub fn como_de_fabrica(&mut self, fondo: bool) {
        if fondo {
            self.fondos = FONDOS;
        } else {
            self.trazos = TRAZOS;
        }
    }

    /// Si `c` esta en la paleta o en los favoritos.
    pub fn tiene(&self, c: ColorRgba) -> bool {
        self.trazos
            .iter()
            .chain(&self.fondos)
            .chain(&self.favoritos)
            .any(|x| iguales(*x, c))
    }

    /// Los del abanico del punto: los favoritos primero y, detras, los de la
    /// paleta, sin el que ya esta puesto.
    pub fn del_abanico(&self, puesto: ColorRgba, tope: usize) -> Vec<ColorRgba> {
        self.favoritos
            .iter()
            .chain(self.trazos.iter().filter(|c| !self.es_favorito(**c)))
            .copied()
            .filter(|c| !iguales(*c, puesto))
            .take(tope)
            .collect()
    }

    /// Lo guardado; una paleta que no tiene las doce (o ninguna) es la de
    /// fabrica.
    pub fn leer(trazos: &str, fondos: &str, favoritos: &str) -> PaletaDelLienzo {
        let doce = |t: &str, fabrica: [ColorRgba; CUANTOS]| {
            <[ColorRgba; CUANTOS]>::try_from(de_texto(t)).unwrap_or(fabrica)
        };
        let mut sin_repetir: Vec<ColorRgba> = Vec::new();
        for c in de_texto(favoritos) {
            if !sin_repetir.iter().any(|x| iguales(*x, c)) {
                sin_repetir.push(c);
            }
        }
        sin_repetir.truncate(MAXIMO_DE_FAVORITOS);
        PaletaDelLienzo {
            trazos: doce(trazos, TRAZOS),
            fondos: doce(fondos, FONDOS),
            favoritos: sin_repetir,
        }
    }
}

/// `#rrggbb` separados por comas, como lo escriben el movil y el iPhone.
pub fn a_texto(colores: &[ColorRgba]) -> String {
    colores
        .iter()
        .map(|c| {
            format!(
                "#{}",
                escribir_codigo(*c, 1.0)
                    .trim_start_matches('#')
                    .to_ascii_lowercase()
            )
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn de_texto(t: &str) -> Vec<ColorRgba> {
    t.split(',')
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .filter_map(|x| leer_codigo(x).map(|(c, _)| ColorRgba { a: 1.0, ..c }))
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn va_y_vuelve_como_lo_escribe_el_movil() {
        let mut p = PaletaDelLienzo::default();
        assert!(p.poner(de_rgb(0x123456), 2, false));
        assert!(!p.poner(de_rgb(0x123456), 2, false), "ya estaba");
        assert!(!p.poner(de_rgb(0x123456), 12, false), "no hay trece");
        p.alternar_favorito(de_rgb(0xABCDEF));
        let (t, f, m) = (
            a_texto(&p.trazos),
            a_texto(&p.fondos),
            a_texto(&p.favoritos),
        );
        assert!(t.starts_with("#1e1e1e,#e5484d,#123456,#ffb224"), "{t}");
        assert_eq!(m, "#abcdef");
        assert_eq!(PaletaDelLienzo::leer(&t, &f, &m), p);
        // Lo que no es una paleta entera es la de fabrica.
        assert_eq!(
            PaletaDelLienzo::leer("", "#fff,nada", ""),
            PaletaDelLienzo::default()
        );
    }

    #[test]
    fn se_cambia_un_color_y_se_vuelve_a_los_de_fabrica() {
        let mut p = PaletaDelLienzo::default();
        assert!(!p.cambiada(false) && !p.cambiada(true));
        p.poner(de_rgb(0x010203), 0, true);
        assert!(p.cambiada(true) && !p.cambiada(false));
        p.como_de_fabrica(true);
        assert_eq!(p, PaletaDelLienzo::default());
    }

    #[test]
    fn los_favoritos_van_delante_y_con_tope() {
        let mut p = PaletaDelLienzo::default();
        for i in 0..20 {
            p.alternar_favorito(de_rgb(0x100000 + i));
        }
        assert_eq!(p.favoritos.len(), MAXIMO_DE_FAVORITOS);
        assert!(p.es_favorito(de_rgb(0x100000 + 19)));
        p.alternar_favorito(de_rgb(0x100000 + 19));
        assert!(!p.es_favorito(de_rgb(0x100000 + 19)));
        // El abanico: los favoritos y luego la paleta, sin el puesto.
        p.favoritos = vec![TRAZOS[1]];
        let a = p.del_abanico(TRAZOS[0], 10);
        assert_eq!(a.len(), 10);
        assert_eq!((a[0], a[1]), (TRAZOS[1], TRAZOS[2]));
    }
}
