//! **El pintor de Linux**: imagenes en `u32` (`0xAARRGGBB`, el orden que
//! quiere `softbuffer` en sus 24 bits bajos) y lo poco que hace falta para
//! pintar la captura y los pines: copiar filas, mezclar un color encima,
//! escalar con interpolacion bilineal y trazar bordes.
//!
//! Sin GPU a proposito: lo caro (oscurecer la pantalla congelada, escalar
//! el pin) se hace **una vez** y se guarda; cada fotograma solo copia filas
//! (`copy_from_slice`, un `memcpy`) y pinta unos pocos rectangulos. En un
//! 1080p eso es ~1 ms y no hay drivers que puedan fallar.

/// Un rectangulo en pixeles enteros. `ancho`/`alto` nunca negativos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub ancho: i32,
    pub alto: i32,
}

impl Rect {
    pub const fn nuevo(x: i32, y: i32, ancho: i32, alto: i32) -> Rect {
        Rect { x, y, ancho, alto }
    }

    /// El rectangulo entre dos esquinas cualesquiera.
    pub fn entre(a: (i32, i32), b: (i32, i32)) -> Rect {
        Rect {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            ancho: (a.0 - b.0).abs(),
            alto: (a.1 - b.1).abs(),
        }
    }

    pub fn derecha(&self) -> i32 {
        self.x + self.ancho
    }

    pub fn abajo(&self) -> i32 {
        self.y + self.alto
    }

    pub fn vacio(&self) -> bool {
        self.ancho <= 0 || self.alto <= 0
    }

    pub fn contiene(&self, p: (i32, i32)) -> bool {
        p.0 >= self.x && p.1 >= self.y && p.0 < self.derecha() && p.1 < self.abajo()
    }

    /// Lo comun de los dos (vacio si no se tocan).
    pub fn cortar(&self, otro: &Rect) -> Rect {
        let x = self.x.max(otro.x);
        let y = self.y.max(otro.y);
        let d = self.derecha().min(otro.derecha());
        let a = self.abajo().min(otro.abajo());
        Rect::nuevo(x, y, (d - x).max(0), (a - y).max(0))
    }
}

/// Una imagen en memoria, fila a fila, `0xAARRGGBB` sin premultiplicar.
#[derive(Clone, PartialEq, Eq)]
pub struct Imagen {
    pub ancho: u32,
    pub alto: u32,
    pub pixeles: Vec<u32>,
}

impl std::fmt::Debug for Imagen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Imagen({}x{})", self.ancho, self.alto)
    }
}

#[inline]
pub const fn argb(a: u8, r: u8, g: u8, b: u8) -> u32 {
    (a as u32) << 24 | (r as u32) << 16 | (g as u32) << 8 | b as u32
}

impl Imagen {
    pub fn vacia(ancho: u32, alto: u32, color: u32) -> Imagen {
        Imagen {
            ancho,
            alto,
            pixeles: vec![color; ancho as usize * alto as usize],
        }
    }

    /// Desde RGBA de 8 bits (lo de `image` y `arboard`).
    pub fn de_rgba(ancho: u32, alto: u32, rgba: &[u8]) -> Imagen {
        let pixeles = rgba
            .chunks_exact(4)
            .map(|p| argb(p[3], p[0], p[1], p[2]))
            .collect();
        Imagen {
            ancho,
            alto,
            pixeles,
        }
    }

    /// Desde BGRX de 32 bits (lo de X11 con profundidad 24/32): opaca.
    pub fn de_bgrx(ancho: u32, alto: u32, bgrx: &[u8]) -> Imagen {
        let pixeles = bgrx
            .chunks_exact(4)
            .map(|p| argb(255, p[2], p[1], p[0]))
            .collect();
        Imagen {
            ancho,
            alto,
            pixeles,
        }
    }

    /// A RGBA de 8 bits, para guardar y para el portapapeles.
    pub fn rgba(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(self.pixeles.len() * 4);
        for &p in &self.pixeles {
            v.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, (p >> 24) as u8]);
        }
        v
    }

    pub fn en(&self, x: u32, y: u32) -> u32 {
        self.pixeles[y as usize * self.ancho as usize + x as usize]
    }

    pub fn rect(&self) -> Rect {
        Rect::nuevo(0, 0, self.ancho as i32, self.alto as i32)
    }

    /// La parte de dentro de `r` (cortada a la imagen).
    pub fn recortar(&self, r: Rect) -> Imagen {
        let r = r.cortar(&self.rect());
        let (w, h) = (r.ancho as usize, r.alto as usize);
        let mut pixeles = Vec::with_capacity(w * h);
        for y in r.y as usize..r.y as usize + h {
            let ini = y * self.ancho as usize + r.x as usize;
            pixeles.extend_from_slice(&self.pixeles[ini..ini + w]);
        }
        Imagen {
            ancho: w as u32,
            alto: h as u32,
            pixeles,
        }
    }

    /// Escalada a `ancho`x`alto` con interpolacion bilineal (y vecino mas
    /// cercano si es el mismo tamano: entonces es una copia).
    pub fn escalar(&self, ancho: u32, alto: u32) -> Imagen {
        let (ancho, alto) = (ancho.max(1), alto.max(1));
        if ancho == self.ancho && alto == self.alto {
            return self.clone();
        }
        if self.ancho == 0 || self.alto == 0 {
            return Imagen::vacia(ancho, alto, 0);
        }
        let sx = self.ancho as f32 / ancho as f32;
        let sy = self.alto as f32 / alto as f32;
        let (mw, mh) = (self.ancho - 1, self.alto - 1);
        // Las columnas de origen y su peso, una vez por columna.
        let cols: Vec<(u32, u32, u32)> = (0..ancho)
            .map(|x| {
                let fx = ((x as f32 + 0.5) * sx - 0.5).max(0.0);
                let x0 = (fx as u32).min(mw);
                let peso = ((fx - x0 as f32) * 256.0) as u32;
                (x0, (x0 + 1).min(mw), peso.min(256))
            })
            .collect();
        let mut pixeles = Vec::with_capacity(ancho as usize * alto as usize);
        for y in 0..alto {
            let fy = ((y as f32 + 0.5) * sy - 0.5).max(0.0);
            let y0 = (fy as u32).min(mh);
            let y1 = (y0 + 1).min(mh);
            let wy = (((fy - y0 as f32) * 256.0) as u32).min(256);
            let f0 = &self.pixeles[(y0 * self.ancho) as usize..((y0 + 1) * self.ancho) as usize];
            let f1 = &self.pixeles[(y1 * self.ancho) as usize..((y1 + 1) * self.ancho) as usize];
            for &(x0, x1, wx) in &cols {
                let arriba = mezclar_canales(f0[x0 as usize], f0[x1 as usize], wx);
                let abajo = mezclar_canales(f1[x0 as usize], f1[x1 as usize], wx);
                pixeles.push(mezclar_canales(arriba, abajo, wy));
            }
        }
        Imagen {
            ancho,
            alto,
            pixeles,
        }
    }

    /// Cada pixel mezclado con `color` a `alfa`/255 (para el velo oscuro de
    /// la captura). Se hace una vez por captura.
    pub fn velada(&self, color: u32, alfa: u8) -> Imagen {
        let a = u32::from(alfa) + u32::from(alfa > 127);
        Imagen {
            ancho: self.ancho,
            alto: self.alto,
            pixeles: self
                .pixeles
                .iter()
                .map(|&p| mezclar_canales(p, color, a) | 0xFF00_0000)
                .collect(),
        }
    }
}

/// `a` hacia `b` con peso `t` de 0 (todo `a`) a 256 (todo `b`), canal a canal.
#[inline]
fn mezclar_canales(a: u32, b: u32, t: u32) -> u32 {
    let s = 256 - t;
    let rb = ((a & 0x00FF_00FF) * s + (b & 0x00FF_00FF) * t) >> 8;
    let ag = ((a >> 8) & 0x00FF_00FF) * s + ((b >> 8) & 0x00FF_00FF) * t;
    (rb & 0x00FF_00FF) | (ag & 0xFF00_FF00)
}

/// **Un fotograma**: el bufer de la ventana (`softbuffer`) con su ancho.
pub struct Lienzo<'a> {
    pub px: &'a mut [u32],
    pub ancho: i32,
    pub alto: i32,
}

impl Lienzo<'_> {
    pub fn rect(&self) -> Rect {
        Rect::nuevo(0, 0, self.ancho, self.alto)
    }

    pub fn llenar(&mut self, color: u32) {
        self.px.fill(color);
    }

    /// Copia la parte `fuente` de `img` con su esquina en `destino`, sin
    /// mezclar (la pantalla congelada es opaca): filas enteras con memcpy.
    pub fn copiar(&mut self, img: &Imagen, fuente: Rect, destino: (i32, i32)) {
        let dx = destino.0 - fuente.x;
        let dy = destino.1 - fuente.y;
        let visible = fuente
            .cortar(&img.rect())
            .cortar(&Rect::nuevo(-dx, -dy, self.ancho, self.alto));
        if visible.vacio() {
            return;
        }
        let w = visible.ancho as usize;
        for y in visible.y..visible.abajo() {
            let o = y as usize * img.ancho as usize + visible.x as usize;
            let d = (y + dy) as usize * self.ancho as usize + (visible.x + dx) as usize;
            self.px[d..d + w].copy_from_slice(&img.pixeles[o..o + w]);
        }
    }

    /// Pinta `img` entera en `destino` mezclando por su alfa (un pin de un
    /// PNG con transparencia), sobre lo que ya hay.
    pub fn componer(&mut self, img: &Imagen, destino: (i32, i32)) {
        let visible = img
            .rect()
            .cortar(&Rect::nuevo(-destino.0, -destino.1, self.ancho, self.alto));
        for y in visible.y..visible.abajo() {
            for x in visible.x..visible.derecha() {
                let p = img.en(x as u32, y as u32);
                let d = (y + destino.1) as usize * self.ancho as usize + (x + destino.0) as usize;
                let a = p >> 24;
                self.px[d] = match a {
                    255 => p,
                    0 => self.px[d],
                    _ => mezclar_canales(self.px[d], p, a + (a >> 7)),
                };
            }
        }
    }

    /// Un rectangulo de `color` (con su alfa) mezclado encima.
    pub fn rellenar(&mut self, r: Rect, color: u32) {
        let r = r.cortar(&self.rect());
        let a = color >> 24;
        if r.vacio() || a == 0 {
            return;
        }
        let t = a + (a >> 7);
        for y in r.y..r.abajo() {
            let fila = y as usize * self.ancho as usize;
            let tramo = &mut self.px[fila + r.x as usize..fila + r.derecha() as usize];
            if a == 255 {
                tramo.fill(color);
            } else {
                for p in tramo {
                    *p = mezclar_canales(*p, color, t);
                }
            }
        }
    }

    /// Un rectangulo con las esquinas redondeadas de radio `radio`.
    pub fn rellenar_redondeado(&mut self, r: Rect, radio: i32, color: u32) {
        let radio = radio.min(r.ancho / 2).min(r.alto / 2).max(0);
        if radio == 0 {
            return self.rellenar(r, color);
        }
        // El centro en tres bandas y las esquinas fila a fila.
        self.rellenar(
            Rect::nuevo(r.x, r.y + radio, r.ancho, r.alto - 2 * radio),
            color,
        );
        for i in 0..radio {
            let dy = radio as f32 - i as f32 - 0.5;
            let dx = (radio as f32 * radio as f32 - dy * dy).max(0.0).sqrt();
            let sangria = radio - dx.round() as i32;
            let w = r.ancho - 2 * sangria;
            self.rellenar(Rect::nuevo(r.x + sangria, r.y + i, w, 1), color);
            self.rellenar(Rect::nuevo(r.x + sangria, r.abajo() - 1 - i, w, 1), color);
        }
    }

    /// El borde de `r` hacia fuera, de `grosor` pixeles.
    pub fn borde(&mut self, r: Rect, grosor: i32, color: u32) {
        let g = grosor;
        self.rellenar(Rect::nuevo(r.x - g, r.y - g, r.ancho + 2 * g, g), color);
        self.rellenar(Rect::nuevo(r.x - g, r.abajo(), r.ancho + 2 * g, g), color);
        self.rellenar(Rect::nuevo(r.x - g, r.y, g, r.alto), color);
        self.rellenar(Rect::nuevo(r.derecha(), r.y, g, r.alto), color);
    }

    /// Mezcla un pixel con cobertura `cobertura` (0..=1) de `color`: lo usa
    /// el texto.
    #[inline]
    pub fn punto(&mut self, x: i32, y: i32, color: u32, cobertura: f32) {
        if x < 0 || y < 0 || x >= self.ancho || y >= self.alto {
            return;
        }
        let a = ((color >> 24) as f32 * cobertura.clamp(0.0, 1.0)) as u32;
        if a == 0 {
            return;
        }
        let d = y as usize * self.ancho as usize + x as usize;
        self.px[d] = mezclar_canales(self.px[d], color, a + (a >> 7));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn rgba_va_y_vuelve() {
        let rgba = [1u8, 2, 3, 4, 250, 251, 252, 253];
        let img = Imagen::de_rgba(2, 1, &rgba);
        assert_eq!(img.pixeles[0], 0x04010203);
        assert_eq!(img.rgba(), rgba);
    }

    #[test]
    fn bgrx_de_x11_es_opaco() {
        let img = Imagen::de_bgrx(1, 1, &[10, 20, 30, 0]);
        assert_eq!(img.pixeles[0], 0xFF1E140A);
    }

    #[test]
    fn recortar_se_queda_dentro() {
        let mut img = Imagen::vacia(4, 4, 0);
        img.pixeles[5] = 7; // (1,1)
        let r = img.recortar(Rect::nuevo(1, 1, 10, 10));
        assert_eq!((r.ancho, r.alto), (3, 3));
        assert_eq!(r.pixeles[0], 7);
        // Caso negativo: fuera de la imagen sale vacia.
        let fuera = img.recortar(Rect::nuevo(9, 9, 2, 2));
        assert_eq!((fuera.ancho, fuera.alto), (0, 0));
    }

    #[test]
    fn escalar_un_color_liso_lo_conserva() {
        let img = Imagen::vacia(3, 2, 0xFF336699);
        for (w, h) in [(1, 1), (7, 5), (3, 2)] {
            let e = img.escalar(w, h);
            assert_eq!((e.ancho, e.alto), (w, h));
            assert!(e.pixeles.iter().all(|&p| p == 0xFF336699), "{w}x{h}");
        }
    }

    #[test]
    fn el_rectangulo_entre_dos_esquinas() {
        assert_eq!(Rect::entre((10, 5), (2, 9)), Rect::nuevo(2, 5, 8, 4));
        assert!(Rect::entre((3, 3), (3, 8)).vacio());
    }

    #[test]
    fn copiar_recorta_a_los_bordes_del_lienzo() {
        let img = Imagen::vacia(4, 4, 0xFFFFFFFF);
        let mut px = vec![0u32; 9];
        let mut l = Lienzo {
            px: &mut px,
            ancho: 3,
            alto: 3,
        };
        l.copiar(&img, img.rect(), (1, 1));
        assert_eq!(px, [0, 0, 0, 0, !0, !0, 0, !0, !0]);
    }

    #[test]
    fn rellenar_mezcla_por_el_alfa() {
        let mut px = vec![0xFF000000u32; 1];
        let mut l = Lienzo {
            px: &mut px,
            ancho: 1,
            alto: 1,
        };
        l.rellenar(Rect::nuevo(0, 0, 1, 1), 0x80FFFFFF);
        let g = (px[0] >> 8) & 0xFF;
        assert!((126..=130).contains(&g), "{g}");
    }
}
