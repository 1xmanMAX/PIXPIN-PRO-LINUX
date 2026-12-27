//! **El fondo de la llamada** (Android `507a55f32`, `PantallaDeLlamada.kt`,
//! `MallaDeLlamada`, 26-dic-2026, como en el iPhone): manchas de color que
//! se mueven despacio; el tono sale del nombre, asi que cada uno llama
//! siempre con el suyo. Es la malla de 3 × 3 de iOS, calculada en una imagen
//! diminuta que se estira al pintarla.

/// El tono, de 0 a 359, que le toca a un nombre. El mismo que en el movil.
pub fn tono(nombre: &str) -> u32 {
    nombre.chars().fold(7u64, |t, c| (t * 31 + c as u64) % 360) as u32
}

/// `h` de 0 a 360, `s` y `v` de 0 a 1.
fn hsv(h: f32, s: f32, v: f32) -> [f32; 3] {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match (h / 60.0) as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r + m, g + m, b + m]
}

/// Los nueve nudos: cuanto se corre el tono, la saturacion y el brillo.
const NUDOS: [(f32, f32, f32); 9] = [
    (0.0, 0.6, 0.62),
    (0.06, 0.55, 0.7),
    (0.12, 0.6, 0.55),
    (0.96, 0.65, 0.42),
    (0.02, 0.6, 0.5),
    (0.1, 0.65, 0.38),
    (0.0, 0.7, 0.16),
    (0.05, 0.7, 0.2),
    (0.1, 0.7, 0.14),
];

/// Lo que se oscurece por encima, para que lo blanco se lea.
const VELO: f32 = 0.88;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Malla {
    colores: [[f32; 3]; 9],
}

impl Malla {
    pub fn de(nombre: &str) -> Malla {
        let t = tono(nombre) as f32;
        Malla {
            colores: NUDOS.map(|(mas, s, b)| hsv((t + mas * 360.0) % 360.0, s, b)),
        }
    }

    /// La imagen de `ancho` × `alto` en RGBA para una `fase` de 0 a 1.
    pub fn pintar(&self, ancho: usize, alto: usize, fase: f32) -> Vec<u8> {
        let w = std::f32::consts::TAU * fase;
        let (a, b) = ((w * 5.0).sin() * 0.14, (w * 4.0).cos() * 0.12);
        let mezcla = |x: f32, y: f32, t: f32| x + (y - x) * t;
        let mut v = Vec::with_capacity(ancho * alto * 4);
        for j in 0..alto {
            for i in 0..ancho {
                let x = i as f32 / (ancho.max(2) - 1) as f32;
                let y = j as f32 / (alto.max(2) - 1) as f32;
                // Por donde pasan ahi la columna y la fila del medio: los
                // nudos del centro y de los lados se mueven.
                let xm = if y < 0.5 {
                    mezcla(0.5 + b, 0.5 + a, y * 2.0)
                } else {
                    mezcla(0.5 + a, 0.5 - a, y * 2.0 - 1.0)
                };
                let ym = if x < 0.5 {
                    mezcla(0.5 - b, 0.5 + b, x * 2.0)
                } else {
                    mezcla(0.5 + b, 0.5 + a, x * 2.0 - 1.0)
                };
                let u = if x < xm {
                    x / xm
                } else {
                    1.0 + (x - xm) / (1.0 - xm)
                };
                let t = if y < ym {
                    y / ym
                } else {
                    1.0 + (y - ym) / (1.0 - ym)
                };
                let c = self.color(u, t);
                v.extend(c.map(|k| (k * VELO * 255.0).round().clamp(0.0, 255.0) as u8));
                v.push(255);
            }
        }
        v
    }

    /// El color en (`u`, `v`), de 0 a 2: entre los cuatro nudos de
    /// alrededor, con las entradas y salidas suaves.
    fn color(&self, u: f32, v: f32) -> [f32; 3] {
        let suave = |t: f32| t * t * (3.0 - 2.0 * t);
        let (i, j) = (usize::from(u >= 1.0), usize::from(v >= 1.0));
        let s = suave((u - i as f32).clamp(0.0, 1.0));
        let t = suave((v - j as f32).clamp(0.0, 1.0));
        std::array::from_fn(|k| {
            let c = |ii: usize, jj: usize| self.colores[jj * 3 + ii][k];
            let arriba = c(i, j) + (c(i + 1, j) - c(i, j)) * s;
            let abajo = c(i, j + 1) + (c(i + 1, j + 1) - c(i, j + 1)) * s;
            arriba + (abajo - arriba) * t
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_nombre_llama_con_su_color() {
        assert_eq!(tono(""), 7);
        // 7·31 + 'A'(65) = 282.
        assert_eq!(tono("A"), 282);
        assert_eq!(tono("Mamá"), tono("Mamá"));
        assert_ne!(Malla::de("Mamá"), Malla::de("Papá"));
    }

    #[test]
    fn lo_blanco_se_lee_encima_en_cualquier_momento() {
        for nombre in ["A", "Mamá", "Entregar el avance", "Física", "", "Zoé"] {
            let m = Malla::de(nombre);
            for f in 0..10 {
                let v = m.pintar(12, 24, f as f32 / 10.0);
                assert_eq!(v.len(), 12 * 24 * 4);
                for p in v.chunks(4) {
                    let c = u32::from(p[0]) << 16 | u32::from(p[1]) << 8 | u32::from(p[2]);
                    let k = crate::aurora::contraste(0xFFFFFF, c);
                    // Letra grande y en negrita: 2 a 1 es el peor sitio, arriba.
                    assert!(k > 1.9, "{nombre:?} {c:06X} {k:.2}");
                }
            }
        }
    }
}
