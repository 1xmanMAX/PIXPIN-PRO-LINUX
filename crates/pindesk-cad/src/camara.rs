//! **La camara del plano, los enganches de la cota y como se escribe una
//! medida** (sacado de `ventana` el 10-dic-2026 para que no dependa de
//! Windows): lo usan la regla, la pagina web, el satelite y las ventanas de
//! Windows; en Linux y en Apple, sus visores.

use crate::modelo::Modelo;

/// La camara: que punto del plano (respecto a su origen) esta en el centro
/// y cuantas unidades del plano mide un pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camara {
    pub centro: [f64; 2],
    pub px: f64,
}

/// **Ver todo** (Android 0.254): lo que importa, no la caja entera (un
/// objeto suelto a kilometros dejaba el plano diminuto, la pantalla en
/// blanco; ver [`Modelo::caja_util`]). Si hay algo lejos (`lejano`) y la
/// camara (`ahora`) ya enseña el dibujo encuadrado, la caja entera, con lo
/// lejano; si no, el dibujo. Devuelve la camara y si enseña la entera.
pub fn ver_todo(
    util: [f32; 4],
    entera: [f32; 4],
    lejano: bool,
    ahora: &Camara,
    w: u32,
    h: u32,
) -> (Camara, bool) {
    let dibujo = Camara::encuadrar(util, w, h);
    if lejano && *ahora == dibujo {
        (Camara::encuadrar(entera, w, h), true)
    } else {
        (dibujo, false)
    }
}

impl Camara {
    /// El plano entero en una ventana de `w` x `h`, con un margen.
    pub fn encuadrar(caja: [f32; 4], w: u32, h: u32) -> Camara {
        let (cw, ch) = (
            (caja[2] - caja[0]).max(1e-9) as f64,
            (caja[3] - caja[1]).max(1e-9) as f64,
        );
        let px = (cw / (w.max(1) as f64 * 0.92)).max(ch / (h.max(1) as f64 * 0.92));
        Camara {
            centro: [
                (caja[0] + caja[2]) as f64 / 2.0,
                (caja[1] + caja[3]) as f64 / 2.0,
            ],
            px: if px.is_finite() && px > 0.0 { px } else { 1.0 },
        }
    }

    /// El punto del plano bajo el pixel (x, y) de una ventana `w` x `h`.
    pub fn plano(&self, x: f64, y: f64, w: u32, h: u32) -> [f64; 2] {
        [
            self.centro[0] + (x - w as f64 / 2.0) * self.px,
            self.centro[1] - (y - h as f64 / 2.0) * self.px,
        ]
    }

    /// El pixel de un punto del plano.
    pub fn pantalla(&self, p: [f64; 2], w: u32, h: u32) -> [f64; 2] {
        [
            (p[0] - self.centro[0]) / self.px + w as f64 / 2.0,
            h as f64 / 2.0 - (p[1] - self.centro[1]) / self.px,
        ]
    }

    /// Acercar `factor` (>1 aleja) dejando quieto el punto bajo (x, y).
    pub fn zoom(&self, factor: f64, x: f64, y: f64, w: u32, h: u32) -> Camara {
        let antes = self.plano(x, y, w, h);
        let px = (self.px * factor).clamp(1e-9, 1e9);
        let mut c = Camara {
            centro: self.centro,
            px,
        };
        let despues = c.plano(x, y, w, h);
        c.centro = [
            c.centro[0] + antes[0] - despues[0],
            c.centro[1] + antes[1] - despues[1],
        ];
        c
    }

    /// Lo que pide el sombreador de D3D11 (solo Windows).
    #[cfg(windows)]
    pub(crate) fn vista(&self, w: u32, h: u32, color7: [f32; 4], modo: f32) -> crate::gpu::Vista {
        crate::gpu::Vista {
            escala: [
                (2.0 / (w as f64 * self.px)) as f32,
                (2.0 / (h as f64 * self.px)) as f32,
            ],
            centro: [self.centro[0] as f32, self.centro[1] as f32],
            color7,
            px: self.px as f32,
            modo,
            relleno: [0.0; 2],
        }
    }
}

// ------------------------------------------------------------------ enganche

/// Los puntos donde se engancha la cota: los vertices de lo dibujado y los
/// centros y extremos de los circulos y arcos. Ordenados por celda para
/// buscar solo cerca del cursor.
pub struct Enganches {
    celda: f64,
    claves: Vec<(u64, [f32; 2])>,
}

fn clave(x: f64, y: f64, celda: f64) -> u64 {
    let cx = ((x / celda).floor() as i64 + (1 << 30)) as u64 & 0xffff_ffff;
    let cy = ((y / celda).floor() as i64 + (1 << 30)) as u64 & 0xffff_ffff;
    cx << 32 | cy
}

impl Enganches {
    pub fn de(m: &Modelo) -> Enganches {
        let lado = ((m.caja[2] - m.caja[0]).max(m.caja[3] - m.caja[1]) as f64).max(1e-6);
        let celda = lado / 256.0;
        let mut puntos: Vec<[f32; 2]> = m.vertices.iter().map(|v| [v.x, v.y]).collect();
        for a in &m.arcos {
            puntos.push(a.centro);
            // Menos que una vuelta entera (con su margen de redondeo).
            if a.barrido < std::f32::consts::TAU - 0.003 {
                for ang in [a.inicio, a.inicio + a.barrido] {
                    puntos.push([
                        a.centro[0] + a.radio * ang.cos(),
                        a.centro[1] + a.radio * ang.sin(),
                    ]);
                }
            } else {
                for k in 0..4 {
                    let ang = k as f32 * std::f32::consts::FRAC_PI_2;
                    puntos.push([
                        a.centro[0] + a.radio * ang.cos(),
                        a.centro[1] + a.radio * ang.sin(),
                    ]);
                }
            }
        }
        let mut claves: Vec<(u64, [f32; 2])> = puntos
            .into_iter()
            .map(|p| (clave(p[0] as f64, p[1] as f64, celda), p))
            .collect();
        claves.sort_unstable_by_key(|c| c.0);
        claves.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
        Enganches { celda, claves }
    }

    /// El punto mas cercano a `p` a menos de `radio` (unidades del plano).
    pub fn cerca(&self, p: [f64; 2], radio: f64) -> Option<[f64; 2]> {
        let n = (radio / self.celda).ceil() as i64;
        if n > 8 {
            return None; // muy de lejos: no vale la pena
        }
        let (cx, cy) = (
            (p[0] / self.celda).floor() as i64,
            (p[1] / self.celda).floor() as i64,
        );
        let mut mejor: Option<([f64; 2], f64)> = None;
        for i in cx - n..=cx + n {
            for j in cy - n..=cy + n {
                let k = ((i + (1 << 30)) as u64 & 0xffff_ffff) << 32
                    | ((j + (1 << 30)) as u64 & 0xffff_ffff);
                let desde = self.claves.partition_point(|c| c.0 < k);
                for (kk, q) in &self.claves[desde..] {
                    if *kk != k {
                        break;
                    }
                    let d = (q[0] as f64 - p[0]).hypot(q[1] as f64 - p[1]);
                    if d <= radio && mejor.is_none_or(|(_, m)| d < m) {
                        mejor = Some(([q[0] as f64, q[1] as f64], d));
                    }
                }
            }
        }
        mejor.map(|(q, _)| q)
    }
}

/// Las unidades del plano para escribir una medida.
pub fn sufijo(unidades: u32) -> &'static str {
    match unidades {
        1 => " in",
        2 => " ft",
        4 => " mm",
        5 => " cm",
        6 => " m",
        7 => " km",
        14 => " dm",
        _ => "",
    }
}

/// Una medida con sus decimales justos y su unidad.
pub fn medida(d: f64, unidades: u32) -> String {
    let dec = if d >= 1000.0 {
        1
    } else if d >= 100.0 {
        2
    } else {
        3
    };
    format!("{:.*}{}", dec, d, sufijo(unidades))
}

// ------------------------------------------------------------------ pintar
