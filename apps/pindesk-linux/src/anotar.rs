//! **Lo que se dibuja encima de una captura** antes de copiarla, pinearla o
//! mandarla al chat: el lapiz, el marcador, el rectangulo, la flecha, el
//! texto y la zona oculta (pixelada), como la barra de `captura2` de
//! Windows.
//!
//! Cada figura guarda sus puntos respecto a la esquina de la zona, en
//! pixeles de la ventana: si la zona se mueve, lo dibujado va con ella, y
//! al «hornear» la captura se escala a los pixeles de verdad de la
//! pantalla (`hornear`).

use pindesk_render::{Color, MotorRender, Pintor, RectF};

use crate::pixeles::{Imagen, Rect};

/// Las herramientas de la barra, en su orden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Herramienta {
    /// Elegir y mover la zona.
    Zona,
    Lapiz,
    Marcador,
    Rectangulo,
    Flecha,
    Texto,
    Ocultar,
    Borrador,
}

impl Herramienta {
    pub const TODAS: [Herramienta; 8] = [
        Herramienta::Zona,
        Herramienta::Lapiz,
        Herramienta::Marcador,
        Herramienta::Rectangulo,
        Herramienta::Flecha,
        Herramienta::Texto,
        Herramienta::Ocultar,
        Herramienta::Borrador,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Herramienta::Zona => "Mover la zona",
            Herramienta::Lapiz => "Lápiz",
            Herramienta::Marcador => "Marcador",
            Herramienta::Rectangulo => "Rectángulo",
            Herramienta::Flecha => "Flecha",
            Herramienta::Texto => "Texto",
            Herramienta::Ocultar => "Ocultar (pixelar)",
            Herramienta::Borrador => "Borrador",
        }
    }

    /// Su tecla: el numero de su sitio en la barra.
    pub fn tecla(self) -> char {
        let i = Herramienta::TODAS
            .iter()
            .position(|h| *h == self)
            .unwrap_or(0);
        char::from(b'1' + i as u8)
    }

    /// Si lleva color y grosor.
    pub fn con_trazo(self) -> bool {
        !matches!(
            self,
            Herramienta::Zona | Herramienta::Ocultar | Herramienta::Borrador
        )
    }
}

/// Los colores del trazo (los de Excalidraw, como `captura2`).
pub const COLORES: [u32; 5] = [0x1e1e1e, 0xe03131, 0x2f9e44, 0x1971c2, 0xf08c00];
/// Los grosores, en pixeles de la ventana.
pub const GROSORES: [f32; 3] = [2.0, 4.0, 8.0];
/// El tamano de la letra de cada grosor.
const LETRAS: [f32; 3] = [18.0, 26.0, 38.0];

#[derive(Debug, Clone, PartialEq)]
pub enum Forma {
    Mano(Vec<(f32, f32)>),
    Marcador(Vec<(f32, f32)>),
    Rect((f32, f32), (f32, f32)),
    Flecha((f32, f32), (f32, f32)),
    Texto((f32, f32), String),
    Ocultar((f32, f32), (f32, f32)),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Figura {
    pub forma: Forma,
    pub color: u32,
    /// El indice en `GROSORES`.
    pub grosor: usize,
}

impl Figura {
    pub fn nueva(h: Herramienta, p: (f32, f32), color: u32, grosor: usize) -> Option<Figura> {
        let forma = match h {
            Herramienta::Lapiz => Forma::Mano(vec![p]),
            Herramienta::Marcador => Forma::Marcador(vec![p]),
            Herramienta::Rectangulo => Forma::Rect(p, p),
            Herramienta::Flecha => Forma::Flecha(p, p),
            Herramienta::Texto => Forma::Texto(p, String::new()),
            Herramienta::Ocultar => Forma::Ocultar(p, p),
            Herramienta::Zona | Herramienta::Borrador => return None,
        };
        Some(Figura {
            forma,
            color,
            grosor: grosor.min(GROSORES.len() - 1),
        })
    }

    /// El raton siguio hasta `p` mientras se dibuja.
    pub fn seguir(&mut self, p: (f32, f32)) {
        match &mut self.forma {
            Forma::Mano(v) | Forma::Marcador(v) => {
                if v.last().is_none_or(|u| (u.0 - p.0).hypot(u.1 - p.1) >= 1.5) {
                    v.push(p);
                }
            }
            Forma::Rect(_, b) | Forma::Flecha(_, b) | Forma::Ocultar(_, b) => *b = p,
            Forma::Texto(..) => {}
        }
    }

    /// Si vale la pena guardarla (un clic suelto con la flecha no).
    pub fn sirve(&self) -> bool {
        match &self.forma {
            Forma::Mano(v) | Forma::Marcador(v) => !v.is_empty(),
            Forma::Rect(a, b) | Forma::Ocultar(a, b) => {
                (a.0 - b.0).abs() >= 3.0 && (a.1 - b.1).abs() >= 3.0
            }
            Forma::Flecha(a, b) => (a.0 - b.0).hypot(a.1 - b.1) >= 6.0,
            Forma::Texto(_, t) => !t.trim().is_empty(),
        }
    }

    pub fn tam_letra(&self) -> f32 {
        LETRAS[self.grosor.min(LETRAS.len() - 1)]
    }

    /// La caja que ocupa (para el borrador), sin escalar.
    pub fn caja(&self, medir: &dyn Fn(&str, f32) -> (f32, f32)) -> (f32, f32, f32, f32) {
        let g = GROSORES[self.grosor]
            * if matches!(self.forma, Forma::Marcador(_)) {
                3.0
            } else {
                1.0
            };
        let de_puntos = |v: &[(f32, f32)]| {
            let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            for p in v {
                x0 = x0.min(p.0);
                y0 = y0.min(p.1);
                x1 = x1.max(p.0);
                y1 = y1.max(p.1);
            }
            (x0 - g, y0 - g, x1 + g, y1 + g)
        };
        match &self.forma {
            Forma::Mano(v) | Forma::Marcador(v) => de_puntos(v),
            Forma::Rect(a, b) | Forma::Flecha(a, b) | Forma::Ocultar(a, b) => de_puntos(&[*a, *b]),
            Forma::Texto(p, t) => {
                let (w, h) = medir(t, self.tam_letra());
                (p.0, p.1, p.0 + w, p.1 + h)
            }
        }
    }

    /// Si `p` cae encima (con algo de margen).
    pub fn toca(&self, p: (f32, f32), medir: &dyn Fn(&str, f32) -> (f32, f32)) -> bool {
        let (x0, y0, x1, y1) = self.caja(medir);
        p.0 >= x0 - 6.0 && p.0 <= x1 + 6.0 && p.1 >= y0 - 6.0 && p.1 <= y1 + 6.0
    }
}

pub fn color(c: u32, alfa: f32) -> Color {
    Color {
        r: ((c >> 16) & 0xff) as f32 / 255.0,
        g: ((c >> 8) & 0xff) as f32 / 255.0,
        b: (c & 0xff) as f32 / 255.0,
        a: alfa,
    }
}

fn caja_de(a: (f32, f32), b: (f32, f32)) -> RectF {
    RectF {
        x: a.0.min(b.0),
        y: a.1.min(b.1),
        ancho: (a.0 - b.0).abs(),
        alto: (a.1 - b.1).abs(),
    }
}

/// Pinta `f` con su esquina en `origen` y todo por `escala`. Las zonas
/// ocultas no: esas las pinta quien tiene los pixeles de debajo.
pub fn pintar(p: &Pintor, f: &Figura, origen: (f32, f32), escala: f32) {
    let t = |q: (f32, f32)| (origen.0 + q.0 * escala, origen.1 + q.1 * escala);
    let g = GROSORES[f.grosor] * escala;
    let c = color(f.color, 1.0);
    match &f.forma {
        Forma::Mano(v) => {
            let v: Vec<_> = v.iter().map(|q| t(*q)).collect();
            if v.len() == 1 {
                p.circulo(v[0], g / 2.0, c);
            } else {
                p.polilinea(&v, g, c);
            }
        }
        Forma::Marcador(v) => {
            let v: Vec<_> = v.iter().map(|q| t(*q)).collect();
            let c = color(f.color, 0.38);
            if v.len() == 1 {
                p.circulo(v[0], g * 1.5, c);
            } else {
                p.polilinea(&v, g * 3.0, c);
            }
        }
        Forma::Rect(a, b) => p.trazar(caja_de(t(*a), t(*b)), g, c),
        Forma::Flecha(a, b) => flecha(p, t(*a), t(*b), g, c),
        Forma::Texto(q, texto) => {
            let q = t(*q);
            for (n, linea) in texto.split('\n').enumerate() {
                let tam = f.tam_letra() * escala;
                p.texto(linea, q.0, q.1 + n as f32 * tam * 1.25, tam, c);
            }
        }
        Forma::Ocultar(..) => {}
    }
}

/// Una flecha de `a` a `b`, con la punta rellena.
pub fn flecha(p: &Pintor, a: (f32, f32), b: (f32, f32), grosor: f32, c: Color) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let largo = dx.hypot(dy);
    if largo < 1.0 {
        return;
    }
    let (ux, uy) = (dx / largo, dy / largo);
    let punta = (grosor * 4.0).max(12.0).min(largo * 0.6);
    let ancho = punta * 0.55;
    let base = (b.0 - ux * punta, b.1 - uy * punta);
    p.linea(
        a,
        (b.0 - ux * punta * 0.6, b.1 - uy * punta * 0.6),
        grosor,
        c,
    );
    p.poligono(
        &[
            b,
            (base.0 - uy * ancho, base.1 + ux * ancho),
            (base.0 + uy * ancho, base.1 - ux * ancho),
        ],
        c,
    );
}

/// El tamano del bloque de lo oculto, en pixeles de la ventana.
pub const BLOQUE: f32 = 12.0;

/// Pixela `r` de `img` en su sitio, con bloques de `bloque` pixeles (la
/// media de cada uno): no se puede deshacer leyendo la captura.
pub fn pixelar(img: &mut Imagen, r: Rect, bloque: i32) {
    let r = r.cortar(&img.rect());
    let b = bloque.max(2);
    let ancho = img.ancho as i32;
    let mut y = r.y;
    while y < r.abajo() {
        let mut x = r.x;
        let alto_b = b.min(r.abajo() - y);
        while x < r.derecha() {
            let ancho_b = b.min(r.derecha() - x);
            let (mut sr, mut sg, mut sb, mut n) = (0u64, 0u64, 0u64, 0u64);
            for j in y..y + alto_b {
                for i in x..x + ancho_b {
                    let c = img.pixeles[(j * ancho + i) as usize];
                    sr += u64::from((c >> 16) & 0xff);
                    sg += u64::from((c >> 8) & 0xff);
                    sb += u64::from(c & 0xff);
                    n += 1;
                }
            }
            let n = n.max(1);
            let media =
                0xFF00_0000 | ((sr / n) as u32) << 16 | ((sg / n) as u32) << 8 | (sb / n) as u32;
            for j in y..y + alto_b {
                for i in x..x + ancho_b {
                    img.pixeles[(j * ancho + i) as usize] = media;
                }
            }
            x += b;
        }
        y += b;
    }
}

/// La zona oculta `a`-`b` (relativa a `origen`, sin escalar) a un `Rect`
/// de pixeles de `img`, a `escala`.
pub fn rect_oculto(a: (f32, f32), b: (f32, f32), origen: (f32, f32), escala: f32) -> Rect {
    let r = caja_de(a, b);
    let x0 = (origen.0 + r.x * escala).round() as i32;
    let y0 = (origen.1 + r.y * escala).round() as i32;
    let x1 = (origen.0 + (r.x + r.ancho) * escala).round() as i32;
    let y1 = (origen.1 + (r.y + r.alto) * escala).round() as i32;
    Rect::nuevo(x0, y0, x1 - x0, y1 - y0)
}

/// **La captura con lo dibujado**: `recorte` (pixeles de verdad) con las
/// figuras encima, que estan en pixeles de la ventana (`escala` pixeles de
/// verdad por cada uno).
pub fn hornear(recorte: &Imagen, figuras: &[Figura], escala: f32) -> Imagen {
    let mut img = recorte.clone();
    for f in figuras {
        if let Forma::Ocultar(a, b) = &f.forma {
            let r = rect_oculto(*a, *b, (0.0, 0.0), escala);
            pixelar(&mut img, r, (BLOQUE * escala).round() as i32);
        }
    }
    if figuras
        .iter()
        .all(|f| matches!(f.forma, Forma::Ocultar(..)))
    {
        return img;
    }
    let (w, h) = (img.ancho, img.alto);
    let Ok(motor) = MotorRender::nuevo() else {
        return img;
    };
    let (Ok(base), Ok(mapa)) = (
        motor.bitmap_desde_pixeles(w, h, &img.rgba()),
        motor.mapa_de_dibujo(w, h),
    ) else {
        return img;
    };
    let hecho = motor.dibujar(&mapa, |p| {
        p.bitmap(
            &base,
            RectF {
                x: 0.0,
                y: 0.0,
                ancho: w as f32,
                alto: h as f32,
            },
            None,
            true,
        );
        for f in figuras {
            pintar(p, f, (0.0, 0.0), escala);
        }
    });
    if hecho.is_err() {
        return img;
    }
    Imagen::de_rgba(w, h, &mapa.a_rgba())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pixeles::argb;

    #[test]
    fn figuras_que_sirven_y_las_que_no() {
        let mut f = Figura::nueva(Herramienta::Flecha, (10.0, 10.0), COLORES[1], 1).unwrap();
        assert!(!f.sirve());
        f.seguir((40.0, 30.0));
        assert!(f.sirve());
        assert!(Figura::nueva(Herramienta::Zona, (0.0, 0.0), 0, 0).is_none());
        let t = Figura::nueva(Herramienta::Texto, (0.0, 0.0), 0, 0).unwrap();
        assert!(!t.sirve());
        assert_eq!(Herramienta::Lapiz.tecla(), '2');
        assert!(!Herramienta::Ocultar.con_trazo());
    }

    #[test]
    fn pixelar_borra_el_detalle() {
        let mut img = Imagen::vacia(20, 20, argb(255, 255, 255, 255));
        img.pixeles[5 * 20 + 5] = argb(255, 0, 0, 0);
        pixelar(&mut img, Rect::nuevo(0, 0, 10, 10), 10);
        let c = img.en(5, 5);
        assert_eq!(c, img.en(0, 0));
        assert_ne!(c, argb(255, 0, 0, 0));
        // Fuera de la zona, igual que antes.
        assert_eq!(img.en(15, 15), argb(255, 255, 255, 255));
    }

    #[test]
    fn hornear_pinta_lo_dibujado_a_escala() {
        let img = Imagen::vacia(100, 60, argb(255, 255, 255, 255));
        let mut f = Figura::nueva(Herramienta::Rectangulo, (5.0, 5.0), 0xe03131, 2).unwrap();
        f.seguir((40.0, 25.0));
        // La ventana va a mitad de tamano: el rectangulo cae al doble.
        let h = hornear(&img, &[f], 2.0);
        assert_eq!((h.ancho, h.alto), (100, 60));
        let rojo = h.en(10, 30);
        assert!(
            (rojo >> 16) & 0xff > 200 && (rojo >> 8) & 0xff < 80,
            "{rojo:08x}"
        );
        assert_eq!(h.en(50, 30), argb(255, 255, 255, 255));
    }
}
