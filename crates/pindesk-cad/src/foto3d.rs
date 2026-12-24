//! **Una foto de un modelo 3D sin tarjeta ni ventana** (Android,
//! `FotosDeZonas.modelo3D`): para que el asistente mire un modelo
//! (`mirar_zona`). Como los planos (`pruebas_png`), se pinta en la CPU: es una
//! imagen suelta, no toca el visor abierto y sale igual en cualquier equipo.
//!
//! Con la camara del visor ([`Orbita`]): caras con su luz, las opacas con
//! profundidad y las transparentes encima, las aristas que marcan la forma,
//! las rayas y los puntos. Se pinta al doble y se reduce, para que los cantos
//! salgan lisos. Fondo blanco, que es como mejor lo lee la vision.

use crate::modelo3d::Modelo3d;
use crate::orbita::{ALTURA_MAX, Orbita};

/// Desde donde se mira.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mirada {
    /// En perspectiva, la de abrir el visor.
    Iso,
    /// Desde arriba, con el norte arriba.
    Planta,
}

/// La foto, en RGBA opaco.
pub struct Foto {
    pub w: usize,
    pub h: usize,
    pub px: Vec<[u8; 4]>,
}

/// Una arista mas junta que esto (en px de la foto) taparia la cara.
const ARISTAS_JUNTAS: f64 = 3.0;
const TINTA_DE_ARISTA: [f32; 3] = [45.0, 45.0, 50.0];
const LADO_MAXIMO: usize = 4096;

/// La caja que se mira al pedir `zona` (x0, y0, x1, y1 respecto al origen
/// del modelo): el modelo entero, de alto, recortado a ella. `None` si la zona
/// cae fuera.
pub fn caja_de_zona(m: &Modelo3d, zona: [f32; 4]) -> Option<[f32; 6]> {
    let c = m.caja;
    let caja = [
        zona[0].max(c[0]),
        zona[1].max(c[1]),
        c[2],
        zona[2].min(c[3]),
        zona[3].min(c[4]),
        c[5],
    ];
    (caja[0] <= caja[3] && caja[1] <= caja[4]).then_some(caja)
}

/// **Pinta `m`** en una foto de `w` x `h`. Con `caja`, solo lo que hay dentro
/// (el corte del visor) y encuadrado en ella.
pub fn pintar(m: &Modelo3d, mirada: Mirada, caja: Option<[f32; 6]>, w: usize, h: usize) -> Foto {
    let (w, h) = (w.clamp(16, LADO_MAXIMO), h.clamp(16, LADO_MAXIMO));
    let encuadre = caja.unwrap_or_else(|| m.caja_util());
    let mut o = Orbita::encuadrar(encuadre, w as u32, h as u32);
    if mirada == Mirada::Planta {
        o.rumbo = -std::f64::consts::FRAC_PI_2;
        o.altura = ALTURA_MAX;
        o.dist = o
            .distancia_para(encuadre, w as u32, h as u32)
            .max(o.dist * 1e-3);
    }
    let mut l = Lienzo::nuevo(m, &o, caja, w * 2, h * 2);
    for t in m.opacos.chunks_exact(3) {
        l.triangulo(m, t, false);
    }
    // Las aristas de los elementos en que se distinguen.
    let separadas: Vec<bool> = m
        .separacion_de_aristas()
        .iter()
        .map(|s| f64::from(*s) == 0.0 || f64::from(*s) / o.por_pixel(h as u32) >= ARISTAS_JUNTAS)
        .collect();
    for a in m.aristas.chunks_exact(2) {
        let Some(v) = m.vertices.get(a[0] as usize) else {
            continue;
        };
        if separadas.get(v.elemento as usize).copied().unwrap_or(true) {
            l.raya(m, a, Some(TINTA_DE_ARISTA));
        }
    }
    for a in m.lineas.chunks_exact(2) {
        l.raya(m, a, None);
    }
    for p in m.puntos.chunks_exact(6) {
        l.punto(m, p[0]);
    }
    for t in m.transparentes.chunks_exact(3) {
        l.triangulo(m, t, true);
    }
    l.reducida()
}

struct Lienzo {
    w: usize,
    h: usize,
    color: Vec<[f32; 3]>,
    /// La profundidad de cada pixel (0 cerca, 1 lejos).
    fondo: Vec<f32>,
    matriz: [[f32; 4]; 4],
    /// De donde viene la luz: del ojo, algo a la izquierda y de arriba.
    luz: [f32; 3],
    caja: Option<[f32; 6]>,
}

/// Un punto ya en la pantalla: x, y, profundidad y 1/w.
type Pantalla = [f32; 4];

impl Lienzo {
    fn nuevo(m: &Modelo3d, o: &Orbita, caja: Option<[f32; 6]>, w: usize, h: usize) -> Lienzo {
        let c = m.caja;
        let radio = (0..3)
            .map(|k| f64::from(c[k + 3] - c[k]).powi(2))
            .sum::<f64>()
            .sqrt();
        let (derecha, arriba, adelante) = o.ejes();
        let luz = [0, 1, 2].map(|k| -adelante[k] - 0.35 * derecha[k] + 0.45 * arriba[k]);
        let largo = luz.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-9);
        Lienzo {
            w,
            h,
            color: vec![[255.0; 3]; w * h],
            fondo: vec![1.0; w * h],
            matriz: o.matriz(w as u32, h as u32, radio),
            luz: luz.map(|v| (v / largo) as f32),
            // Con un pelo de margen: una pared justo en el borde (o un modelo
            // plano) se iria con los redondeos.
            caja: caja.map(|mut c| {
                for k in 0..3 {
                    c[k] -= radio as f32 * 1e-4;
                    c[k + 3] += radio as f32 * 1e-4;
                }
                c
            }),
        }
    }

    /// `None` si queda detras del ojo (o el punto esta roto).
    fn a_pantalla(&self, p: [f32; 3]) -> Option<Pantalla> {
        let m = &self.matriz;
        let c = |j: usize| p[0] * m[0][j] + p[1] * m[1][j] + p[2] * m[2][j] + m[3][j];
        let w = c(3);
        if !(w > 1e-6) || c(2) < 0.0 {
            return None;
        }
        let q = [
            (c(0) / w + 1.0) * 0.5 * self.w as f32,
            (1.0 - c(1) / w) * 0.5 * self.h as f32,
            c(2) / w,
            1.0 / w,
        ];
        q.iter().all(|v| v.is_finite()).then_some(q)
    }

    fn dentro(&self, p: [f32; 3]) -> bool {
        self.caja
            .is_none_or(|c| (0..3).all(|k| p[k] >= c[k] && p[k] <= c[k + 3]))
    }

    fn triangulo(&mut self, m: &Modelo3d, t: &[u32], mezcla: bool) {
        let Some(v) = trio(m, t) else { return };
        let (Some(a), Some(b), Some(c)) = (
            self.a_pantalla(v[0].pos),
            self.a_pantalla(v[1].pos),
            self.a_pantalla(v[2].pos),
        ) else {
            return;
        };
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-9 {
            return;
        }
        let rango = |k: usize, tope: usize| {
            let min = a[k].min(b[k]).min(c[k]).floor().max(0.0) as usize;
            let max = (a[k].max(b[k]).max(c[k]).ceil().max(0.0) as usize).min(tope);
            min..max
        };
        let (base, alfa) = rgba(v[0].color);
        let luces = v.map(|x| self.luz_de(x.normal));
        for y in rango(1, self.h) {
            for x in rango(0, self.w) {
                let (sx, sy) = (x as f32 + 0.5, y as f32 + 0.5);
                let lado = |p: &Pantalla, q: &Pantalla| {
                    ((q[0] - p[0]) * (sy - p[1]) - (q[1] - p[1]) * (sx - p[0])) / area
                };
                // Cuanto pesa cada vertice en este pixel.
                let k = [lado(&b, &c), lado(&c, &a), lado(&a, &b)];
                if k.iter().any(|v| *v < 0.0) {
                    continue;
                }
                let z = k[0] * a[2] + k[1] * b[2] + k[2] * c[2];
                let i = y * self.w + x;
                if z >= self.fondo[i] {
                    continue;
                }
                if self.caja.is_some() {
                    // El punto del modelo, contando la perspectiva.
                    let p = [k[0] * a[3], k[1] * b[3], k[2] * c[3]];
                    let s = p[0] + p[1] + p[2];
                    let q = [0, 1, 2].map(|e| {
                        (p[0] * v[0].pos[e] + p[1] * v[1].pos[e] + p[2] * v[2].pos[e]) / s
                    });
                    if !self.dentro(q) {
                        continue;
                    }
                }
                let luz = k[0] * luces[0] + k[1] * luces[1] + k[2] * luces[2];
                let a = if mezcla { alfa } else { 1.0 };
                for (p, b) in self.color[i].iter_mut().zip(base) {
                    *p = *p * (1.0 - a) + b * luz * a;
                }
                if !mezcla {
                    self.fondo[i] = z;
                }
            }
        }
    }

    /// Lo clara que queda una cara: la que mira a la luz, entera; la de
    /// canto, a la mitad. Por los dos lados igual (hay mallas al reves).
    fn luz_de(&self, normal: u32) -> f32 {
        let n = [0, 8, 16].map(|s| ((normal >> s) as u8 as i8) as f32 / 127.0);
        let k: f32 = n.iter().zip(self.luz).map(|(a, b)| a * b).sum();
        0.5 + 0.5 * k.abs().min(1.0)
    }

    /// Una raya de 2 px (uno en la foto), algo mas cerca que lo suyo para
    /// que su propia cara no la tape. Sin `tinta`, la de sus vertices.
    fn raya(&mut self, m: &Modelo3d, par: &[u32], tinta: Option<[f32; 3]>) {
        let (Some(v0), Some(v1)) = (
            m.vertices.get(par[0] as usize),
            m.vertices.get(par[1] as usize),
        ) else {
            return;
        };
        let (Some(a), Some(b)) = (self.a_pantalla(v0.pos), self.a_pantalla(v1.pos)) else {
            return;
        };
        let tinta = tinta.unwrap_or_else(|| rgba(v0.color).0);
        // Solo el trozo que cae en la foto: una raya que se va muy lejos
        // tendria millones de pasos.
        let Some((t0, t1)) = self.tramo(&a, &b) else {
            return;
        };
        let largo = (b[0] - a[0]).abs().max((b[1] - a[1]).abs());
        let n = ((t1 - t0) * largo).ceil().clamp(1.0, 20_000.0) as usize;
        for i in 0..=n {
            let t = t0 + (t1 - t0) * i as f32 / n as f32;
            if self.caja.is_some() {
                let (p, q) = ((1.0 - t) * a[3], t * b[3]);
                let s = p + q;
                if !self.dentro([0, 1, 2].map(|e| (p * v0.pos[e] + q * v1.pos[e]) / s)) {
                    continue;
                }
            }
            let en = |k: usize| a[k] + (b[k] - a[k]) * t;
            self.manchar(en(0), en(1), en(2), tinta, 1);
        }
    }

    /// Entre que fracciones de `a`→`b` se esta dentro de la foto.
    fn tramo(&self, a: &Pantalla, b: &Pantalla) -> Option<(f32, f32)> {
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        for (k, tope) in [(0, self.w as f32), (1, self.h as f32)] {
            let d = b[k] - a[k];
            if d.abs() < 1e-6 {
                if a[k] < 0.0 || a[k] > tope {
                    return None;
                }
                continue;
            }
            let (p, q) = ((0.0 - a[k]) / d, (tope - a[k]) / d);
            t0 = t0.max(p.min(q));
            t1 = t1.min(p.max(q));
        }
        (t0 <= t1).then_some((t0, t1))
    }

    fn punto(&mut self, m: &Modelo3d, i: u32) {
        let Some(v) = m.vertices.get(i as usize) else {
            return;
        };
        if self.dentro(v.pos)
            && let Some(p) = self.a_pantalla(v.pos)
        {
            self.manchar(p[0], p[1], p[2], rgba(v.color).0, 5);
        }
    }

    /// Un cuadrado de `radio` + 1 px, si no lo tapa nada.
    fn manchar(&mut self, x: f32, y: f32, z: f32, tinta: [f32; 3], radio: i64) {
        // La profundidad no es lineal: el margen, en lo que falta hasta el
        // fondo, vale lo mismo cerca que lejos.
        let z = z - (1.0 - z) * 2e-3;
        for py in y as i64 - radio / 2..=y as i64 + (radio + 1) / 2 {
            for px in x as i64 - radio / 2..=x as i64 + (radio + 1) / 2 {
                if px < 0 || py < 0 || px >= self.w as i64 || py >= self.h as i64 {
                    continue;
                }
                let i = py as usize * self.w + px as usize;
                if z <= self.fondo[i] {
                    self.color[i] = tinta;
                }
            }
        }
    }

    /// Cada 2 x 2, un pixel.
    fn reducida(self) -> Foto {
        let (w, h) = (self.w / 2, self.h / 2);
        let mut px = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                let i = y * 2 * self.w + x * 2;
                let mut s = [0.0f32; 3];
                for j in [i, i + 1, i + self.w, i + self.w + 1] {
                    for (a, b) in s.iter_mut().zip(self.color[j]) {
                        *a += b;
                    }
                }
                let [r, g, b] = s.map(|v| (v / 4.0).round().clamp(0.0, 255.0) as u8);
                px.push([r, g, b, 255]);
            }
        }
        Foto { w, h, px }
    }
}

fn trio<'a>(m: &'a Modelo3d, t: &[u32]) -> Option<[&'a crate::modelo3d::V3; 3]> {
    let v = |i: usize| m.vertices.get(t[i] as usize);
    Some([v(0)?, v(1)?, v(2)?])
}

/// El color (0 a 255) y el alfa (0 a 1).
fn rgba(c: u32) -> ([f32; 3], f32) {
    (
        [0, 8, 16].map(|s| (c >> s & 0xff) as f32),
        (c >> 24) as f32 / 255.0,
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modelo3d::Constructor3d;

    const ROJO: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
    const VERDE: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

    /// Un cuadrado horizontal de lado 2 con la esquina en `(x, y)`.
    fn losa(c: &mut Constructor3d, x: f64, y: f64, z: f64, color: [f32; 4]) {
        let e = c.elemento("IfcSlab", "losa");
        let p = [
            [x, y, z],
            [x + 2.0, y, z],
            [x + 2.0, y + 2.0, z],
            [x, y + 2.0, z],
        ];
        c.malla(e, &p, None, &[0, 1, 2, 0, 2, 3], color);
    }

    fn en(f: &Foto, x: f64, y: f64) -> [u8; 4] {
        f.px[(y * f.h as f64) as usize * f.w + (x * f.w as f64) as usize]
    }

    #[test]
    fn desde_arriba_lo_alto_tapa_lo_bajo_y_el_norte_va_arriba() {
        let mut c = Constructor3d::nuevo();
        losa(&mut c, 0.0, 0.0, 3.0, ROJO);
        losa(&mut c, 0.0, 0.0, 0.0, VERDE);
        losa(&mut c, 0.0, 4.0, 0.0, VERDE);
        let m = c.terminar();
        let f = pintar(&m, Mirada::Planta, None, 300, 300);
        assert_eq!((f.w, f.h, f.px.len()), (300, 300, 90_000));
        // Abajo (el sur), la losa roja, que esta encima de la verde.
        let sur = en(&f, 0.5, 0.8);
        assert!(sur[0] > 200 && sur[1] < 40, "{sur:?}");
        // Arriba (el norte), la verde de y = 4.
        let norte = en(&f, 0.5, 0.2);
        assert!(norte[1] > 200 && norte[0] < 40, "{norte:?}");
        assert_eq!(en(&f, 0.02, 0.5), [255; 4], "el fondo, blanco");
    }

    #[test]
    fn la_zona_recorta_y_fuera_del_modelo_no_hay_zona() {
        let mut c = Constructor3d::nuevo();
        losa(&mut c, 0.0, 0.0, 0.0, ROJO);
        losa(&mut c, 10.0, 0.0, 0.0, VERDE);
        let m = c.terminar();
        let caja = caja_de_zona(&m, [9.0, -1.0, 13.0, 3.0]).unwrap();
        assert_eq!((caja[0], caja[3]), (9.0, 12.0));
        let f = pintar(&m, Mirada::Planta, Some(caja), 200, 200);
        assert!(f.px.iter().any(|p| p[1] > 200 && p[0] < 40));
        assert!(!f.px.iter().any(|p| p[0] > 200 && p[1] < 40), "sin la roja");
        assert_eq!(caja_de_zona(&m, [50.0, 50.0, 60.0, 60.0]), None);
    }

    #[test]
    fn una_pared_sola_tambien_se_ve_en_su_zona() {
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("IfcWall", "pared");
        let p = [
            [0.1, 7.3, 0.0],
            [5.1, 7.3, 0.0],
            [5.1, 7.3, 3.0],
            [0.1, 7.3, 3.0],
        ];
        c.malla(e, &p, None, &[0, 1, 2, 0, 2, 3], ROJO);
        let m = c.terminar();
        let caja = caja_de_zona(&m, [-1.0, -1.0, 9.0, 1.0]).unwrap();
        let f = pintar(&m, Mirada::Iso, Some(caja), 200, 150);
        let rojos = f.px.iter().filter(|p| p[0] > 100 && p[1] < 40).count();
        assert!(rojos > 1000, "{rojos}");
    }

    #[test]
    fn un_vidrio_deja_ver_lo_de_detras() {
        let mut c = Constructor3d::nuevo();
        losa(&mut c, 0.0, 0.0, 0.0, ROJO);
        losa(&mut c, 0.0, 0.0, 1.0, [0.0, 0.0, 1.0, 0.5]);
        let m = c.terminar();
        let p = en(&pintar(&m, Mirada::Planta, None, 100, 100), 0.5, 0.5);
        assert!(p[0] > 80 && p[2] > 80 && p[1] < 40, "{p:?}");
    }

    #[test]
    fn un_modelo_vacio_o_roto_sale_en_blanco_sin_reventar() {
        let mut m = Modelo3d::default();
        assert!(
            pintar(&m, Mirada::Iso, None, 0, 0)
                .px
                .iter()
                .all(|p| *p == [255; 4])
        );
        m.opacos = vec![0, 1, 9];
        m.aristas = vec![7, 8];
        m.puntos = vec![3; 6];
        pintar(&m, Mirada::Planta, None, 50, 50);
        let mut c = Constructor3d::nuevo();
        losa(&mut c, 0.0, 0.0, 0.0, ROJO);
        let mut m = c.terminar();
        m.vertices[0].pos = [f32::NAN, f32::INFINITY, 1e38];
        m.vertices[3].pos = [1e30, -1e30, 0.0];
        pintar(&m, Mirada::Iso, None, 50, 50);
    }
}
