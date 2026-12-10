//! **La letra de la interfaz**: la sans-serif del sistema, la que da
//! fontconfig (`fc-match`), rasterizada con `ab_glyph`. Se busca una vez al
//! arrancar y se queda en memoria (es un `mmap` de unos cientos de KB).
//! Sin letra la app funciona igual: solo no rotula.

use ab_glyph::{Font, FontArc, PxScale, ScaleFont};

use crate::pixeles::Lienzo;

pub struct Letra {
    fuente: FontArc,
}

/// Las de siempre, por si no hay `fc-match` (contenedores minimos).
const CONOCIDAS: [&str; 6] = [
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
];

impl Letra {
    pub fn del_sistema() -> Option<Letra> {
        let por_fc = std::process::Command::new("fc-match")
            .args(["-f", "%{file}", "sans-serif:style=Regular"])
            .output()
            .ok()
            .filter(|s| s.status.success())
            .and_then(|s| String::from_utf8(s.stdout).ok());
        por_fc
            .into_iter()
            .chain(CONOCIDAS.iter().map(|s| s.to_string()))
            .filter(|r| r.ends_with(".ttf") || r.ends_with(".otf"))
            .find_map(|r| {
                let bytes = std::fs::read(r).ok()?;
                FontArc::try_from_vec(bytes).ok()
            })
            .map(|fuente| Letra { fuente })
    }

    /// Ancho de `texto` a `tam` pixeles.
    pub fn medir(&self, texto: &str, tam: f32) -> f32 {
        let f = self.fuente.as_scaled(PxScale::from(tam));
        let mut x = 0.0;
        let mut previo = None;
        for c in texto.chars() {
            let id = f.glyph_id(c);
            if let Some(p) = previo {
                x += f.kern(p, id);
            }
            x += f.h_advance(id);
            previo = Some(id);
        }
        x
    }

    /// Pinta `texto` con la linea de base en `y` y empezando en `x`.
    pub fn pintar(&self, l: &mut Lienzo, texto: &str, x: f32, y: f32, tam: f32, color: u32) {
        let f = self.fuente.as_scaled(PxScale::from(tam));
        let mut cx = x;
        let mut previo = None;
        for c in texto.chars() {
            let id = f.glyph_id(c);
            if let Some(p) = previo {
                cx += f.kern(p, id);
            }
            let glifo = id.with_scale_and_position(tam, ab_glyph::point(cx, y));
            cx += f.h_advance(id);
            previo = Some(id);
            if let Some(contorno) = self.fuente.outline_glyph(glifo) {
                let caja = contorno.px_bounds();
                contorno.draw(|gx, gy, cob| {
                    l.punto(
                        caja.min.x as i32 + gx as i32,
                        caja.min.y as i32 + gy as i32,
                        color,
                        cob,
                    );
                });
            }
        }
    }

    /// Altura de las mayusculas por encima de la base, para centrar.
    pub fn ascenso(&self, tam: f32) -> f32 {
        self.fuente.as_scaled(PxScale::from(tam)).ascent()
    }
}
