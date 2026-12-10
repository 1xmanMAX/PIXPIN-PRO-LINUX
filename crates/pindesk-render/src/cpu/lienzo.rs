//! **El pintor fuera de Windows**: el mismo `Pintor` de `lienzo.rs`, con
//! las mismas funciones y el mismo significado, pintando con `tiny-skia`
//! en un [`Mapa`] de memoria.
//!
//! Lo que en Direct2D es estado del contexto aqui vive en el pintor: la
//! transformada (`desplazar`, `poner_vista`...) y la pila de recortes, que
//! son mascaras de cobertura (`Mask`) que se cortan unas con otras al
//! apilarse. Todo lo que se pinta pasa por la transformada y por la
//! mascara de arriba, igual que en Direct2D.

use std::cell::{Cell, RefCell, RefMut};
use std::collections::HashMap;
use std::rc::Rc;

use tiny_skia::{
    FillRule, FilterQuality, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path,
    PathBuilder, Pattern, Pixmap, PixmapPaint, Point, RadialGradient, Rect, Shader, SpreadMode,
    Stroke, StrokeDash, Transform,
};

use crate::cpu::texto::{self, Disposicion, LetraPedida};
use crate::motor::{Color, ErrorRender, Mapa, MotorRender};

/// Rectangulo en coordenadas de pintado (DIP).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

impl RectF {
    pub fn desde(r: pindesk_geom_compat::Rect) -> RectF {
        RectF {
            x: r.0 as f32,
            y: r.1 as f32,
            ancho: r.2 as f32,
            alto: r.3 as f32,
        }
    }

    fn a_skia(self) -> Option<Rect> {
        Rect::from_xywh(self.x, self.y, self.ancho, self.alto)
    }
}

/// Como se estira un mapa al pintarlo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interpolacion {
    Vecino,
    Lineal,
    Cubica,
}

impl Interpolacion {
    fn a_skia(self) -> FilterQuality {
        match self {
            Interpolacion::Vecino => FilterQuality::Nearest,
            Interpolacion::Lineal => FilterQuality::Bilinear,
            Interpolacion::Cubica => FilterQuality::Bicubic,
        }
    }
}

pub mod pindesk_geom_compat {
    pub type Rect = (i32, i32, u32, u32);
}

/// Estilo de un tramo de texto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct EstiloTexto {
    pub negrita: bool,
    pub cursiva: bool,
    pub mono: bool,
}

/// Un tramo de texto con estilo: posiciones en unidades UTF-16, como en
/// DirectWrite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Tramo {
    pub inicio: u32,
    pub longitud: u32,
    pub estilo: EstiloTexto,
}

/// El texto en una sola linea: cada salto, tabulador o separador de
/// renglon pasa a un espacio. Igual que en Windows.
pub fn en_una_linea(texto: &str) -> std::borrow::Cow<'_, str> {
    let corta = |c: char| {
        matches!(
            c,
            '\n' | '\r' | '\t' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
    };
    if !texto.contains(corta) {
        return std::borrow::Cow::Borrowed(texto);
    }
    std::borrow::Cow::Owned(texto.replace("\r\n", " ").replace(corta, " "))
}

/// La disposicion de un parrafo para preguntarle por varios trozos.
pub struct Trozos(Rc<Disposicion>);

impl Trozos {
    /// Las cajas de las letras `inicio..inicio+largo`, como
    /// [`Pintor::cajas_de_trozo`].
    pub fn cajas(&self, inicio: u32, largo: u32) -> Vec<RectF> {
        self.0.cajas(inicio, largo)
    }
}

/// El lado del mapa de un brillo.
const LADO_BRILLO: u32 = 128;

/// Los pixeles de un brillo: `rgb` con alfa que cae del centro al borde.
pub fn pixeles_de_brillo(rgb: [u8; 3], lado: u32) -> Vec<u8> {
    let mut v = vec![0u8; (lado * lado * 4) as usize];
    let r = lado as f32 / 2.0;
    for y in 0..lado {
        for x in 0..lado {
            let (dx, dy) = (x as f32 + 0.5 - r, y as f32 + 0.5 - r);
            let a = (1.0 - (dx * dx + dy * dy).sqrt() / r).clamp(0.0, 1.0);
            let i = ((y * lado + x) * 4) as usize;
            v[i..i + 3].copy_from_slice(&rgb);
            v[i + 3] = (255.0 * a).round() as u8;
        }
    }
    v
}

impl MotorRender {
    /// **Pinta en `destino`**: `pintar` recibe el pintor con la transformada
    /// en la identidad y sin recortes. Como `BeginDraw`/`EndDraw`.
    pub fn dibujar(&self, destino: &Mapa, pintar: impl FnOnce(&Pintor)) -> Result<(), ErrorRender> {
        let lienzo = destino.pixmap_mut();
        let pintor = Pintor {
            motor: self,
            lienzo: RefCell::new(lienzo),
            transformada: Cell::new(Transform::identity()),
            recortes: RefCell::new(Vec::new()),
        };
        pintar(&pintor);
        Ok(())
    }
}

/// **El pintor**: lo que se le pide se pinta en el mapa de `dibujar`.
pub struct Pintor<'a> {
    pub(crate) motor: &'a MotorRender,
    lienzo: RefCell<RefMut<'a, Pixmap>>,
    transformada: Cell<Transform>,
    /// La pila de recortes: cada uno ya cortado con los de debajo.
    recortes: RefCell<Vec<Mask>>,
}

/// Un rectangulo de esquinas redondas como trazado.
fn camino_redondeado(r: RectF, radio: f32) -> Option<Path> {
    let radio = radio.min(r.ancho / 2.0).min(r.alto / 2.0).max(0.0);
    if radio <= 0.0 {
        return PathBuilder::from_rect(r.a_skia()?).into();
    }
    // Un cuarto de circulo en cubica: la constante de siempre.
    let k = radio * 0.552_284_8;
    let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.ancho, r.y + r.alto);
    let mut pb = PathBuilder::new();
    pb.move_to(x0 + radio, y0);
    pb.line_to(x1 - radio, y0);
    pb.cubic_to(x1 - radio + k, y0, x1, y0 + radio - k, x1, y0 + radio);
    pb.line_to(x1, y1 - radio);
    pb.cubic_to(x1, y1 - radio + k, x1 - radio + k, y1, x1 - radio, y1);
    pb.line_to(x0 + radio, y1);
    pb.cubic_to(x0 + radio - k, y1, x0, y1 - radio + k, x0, y1 - radio);
    pb.line_to(x0, y0 + radio);
    pb.cubic_to(x0, y0 + radio - k, x0 + radio - k, y0, x0 + radio, y0);
    pb.close();
    pb.finish()
}

/// Una polilinea (cerrada o no) como trazado.
fn camino_de(vertices: &[(f32, f32)], cerrado: bool) -> Option<Path> {
    let mut pb = PathBuilder::new();
    poner_figura(&mut pb, vertices, cerrado);
    pb.finish()
}

fn poner_figura(pb: &mut PathBuilder, vertices: &[(f32, f32)], cerrado: bool) {
    let mut v = vertices
        .iter()
        .filter(|(x, y)| x.is_finite() && y.is_finite());
    let Some(&(x, y)) = v.next() else {
        return;
    };
    pb.move_to(x, y);
    for &(x, y) in v {
        pb.line_to(x, y);
    }
    if cerrado {
        pb.close();
    }
}

fn paradas(p: &[(f32, Color)]) -> Vec<GradientStop> {
    p.iter()
        .map(|(pos, c)| GradientStop::new(pos.clamp(0.0, 1.0), c.a_skia()))
        .collect()
}

thread_local! {
    /// Los contornos de las letras, en unidades de la letra (y hacia
    /// arriba), por letra y glifo.
    static CONTORNOS: RefCell<HashMap<(usize, u16), Option<Path>>> = RefCell::new(HashMap::new());
}

/// Cuantos contornos de letra se guardan por hilo antes de vaciar.
const MAX_CONTORNOS: usize = 8192;

fn contorno_de_glifo(fuente: usize, id: ab_glyph::GlyphId) -> Option<Path> {
    use ab_glyph::{Font, OutlineCurve};
    let clave = (fuente, id.0);
    if let Some(c) = CONTORNOS.with(|c| c.borrow().get(&clave).cloned()) {
        return c;
    }
    let f = texto::fuente(fuente);
    let camino = f.outline(id).and_then(|o| {
        let mut pb = PathBuilder::new();
        let mut fin: Option<ab_glyph::Point> = None;
        for curva in &o.curves {
            let (p0, ultimo) = match *curva {
                OutlineCurve::Line(a, b) => (a, b),
                OutlineCurve::Quad(a, _, c) => (a, c),
                OutlineCurve::Cubic(a, _, _, d) => (a, d),
            };
            if fin != Some(p0) {
                if fin.is_some() {
                    pb.close();
                }
                pb.move_to(p0.x, p0.y);
            }
            match *curva {
                OutlineCurve::Line(_, b) => pb.line_to(b.x, b.y),
                OutlineCurve::Quad(_, b, c) => pb.quad_to(b.x, b.y, c.x, c.y),
                OutlineCurve::Cubic(_, b, c, d) => pb.cubic_to(b.x, b.y, c.x, c.y, d.x, d.y),
            }
            fin = Some(ultimo);
        }
        if fin.is_some() {
            pb.close();
        }
        pb.finish()
    });
    CONTORNOS.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= MAX_CONTORNOS {
            c.clear();
        }
        c.insert(clave, camino.clone());
    });
    camino
}

/// **Todas las letras de una disposicion en un solo trazado**, con el
/// origen del texto en `(x, y)`. `elegir` decide que letras entran.
fn camino_de_texto(d: &Disposicion, x: f32, y: f32, elegir: impl Fn(u32) -> bool) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for g in &d.glifos {
        if !elegir(g.u16) {
            continue;
        }
        let Some(c) = contorno_de_glifo(g.fuente, g.id) else {
            continue;
        };
        let t = Transform::from_row(g.escala, 0.0, 0.0, -g.escala, x + g.x, y + g.base);
        if let Some(c) = c.transform(t) {
            pb.push_path(&c);
        }
    }
    pb.finish()
}

/// La matriz de color de Direct2D (5x4, vector fila) aplicada a un pixel
/// RGBA premultiplicado; devuelve el pixel premultiplicado.
fn aplicar_matriz(m: &[[f32; 4]; 5], p: &mut [u8]) {
    let a = p[3] as f32 / 255.0;
    let recto = |c: u8| if a > 0.0 { c as f32 / 255.0 / a } else { 0.0 };
    let v = [recto(p[0]), recto(p[1]), recto(p[2]), a];
    let col = |j: usize| ((0..4).map(|i| v[i] * m[i][j]).sum::<f32>() + m[4][j]).clamp(0.0, 1.0);
    let na = col(3);
    for (j, c) in p.iter_mut().take(3).enumerate() {
        *c = (col(j) * na * 255.0).round() as u8;
    }
    p[3] = (na * 255.0).round() as u8;
}

impl<'a> Pintor<'a> {
    pub fn motor(&self) -> &MotorRender {
        self.motor
    }

    /// La transformada puesta (para quien compone la suya encima).
    pub fn transformada(&self) -> Transform {
        self.transformada.get()
    }

    fn mascara(&self) -> std::cell::Ref<'_, [Mask]> {
        std::cell::Ref::map(self.recortes.borrow(), |v| v.as_slice())
    }

    fn llenar_con(&self, camino: &Path, paint: &Paint, regla: FillRule, t: Transform) {
        let m = self.mascara();
        self.lienzo
            .borrow_mut()
            .fill_path(camino, paint, regla, t, m.last());
    }

    fn llenar(&self, camino: &Path, color: Color, regla: FillRule) {
        if color.a <= 0.0 {
            return;
        }
        let mut paint = Paint::default();
        paint.set_color(color.a_skia());
        paint.anti_alias = true;
        self.llenar_con(camino, &paint, regla, self.transformada.get());
    }

    fn trazar_camino(&self, camino: &Path, color: Color, trazo: &Stroke) {
        if color.a <= 0.0 || trazo.width <= 0.0 {
            return;
        }
        let mut paint = Paint::default();
        paint.set_color(color.a_skia());
        paint.anti_alias = true;
        let m = self.mascara();
        self.lienzo.borrow_mut().stroke_path(
            camino,
            &paint,
            trazo,
            self.transformada.get(),
            m.last(),
        );
    }

    fn trazo(grosor: f32) -> Stroke {
        Stroke {
            width: grosor,
            ..Stroke::default()
        }
    }

    fn trazo_redondo(grosor: f32) -> Stroke {
        Stroke {
            width: grosor,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        }
    }

    /// El discontinuo de Direct2D (`D2D1_DASH_STYLE_DASH`): rayas y huecos
    /// de dos grosores, puntas redondas.
    fn trazo_discontinuo(grosor: f32) -> Stroke {
        Stroke {
            width: grosor,
            line_cap: LineCap::Butt,
            line_join: LineJoin::Round,
            dash: StrokeDash::new(vec![2.0 * grosor, 2.0 * grosor], 0.0),
            ..Stroke::default()
        }
    }

    // ---- Estado: limpiar, transformadas y recortes -----------------------

    /// Llena todo el mapa de `color`, sin mirar transformada ni recorte
    /// (como `Clear`... salvo que Direct2D si respeta el recorte del eje).
    pub fn limpiar(&self, color: Color) {
        if self.recortes.borrow().is_empty() {
            self.lienzo.borrow_mut().fill(color.a_skia());
            return;
        }
        // Con recorte: se sustituye lo de dentro (no se mezcla).
        let mut l = self.lienzo.borrow_mut();
        let (w, h) = (l.width(), l.height());
        let Some(mut nuevo) = Pixmap::new(w, h) else {
            return;
        };
        nuevo.fill(color.a_skia());
        let recortes = self.recortes.borrow();
        let Some(m) = recortes.last() else {
            return;
        };
        let cob = m.data();
        let destino = l.data_mut();
        for (i, (d, s)) in destino
            .chunks_exact_mut(4)
            .zip(nuevo.data().chunks_exact(4))
            .enumerate()
        {
            let c = cob[i] as u32;
            if c == 0 {
                continue;
            }
            for k in 0..4 {
                d[k] = ((s[k] as u32 * c + d[k] as u32 * (255 - c) + 127) / 255) as u8;
            }
        }
    }

    pub fn limpiar_transparente(&self) {
        self.limpiar(Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        });
    }

    /// Pone la transformada en una traslacion (no se acumula).
    pub fn desplazar(&self, dx: f32, dy: f32) {
        self.transformada.set(Transform::from_translate(dx, dy));
    }

    /// Recorta lo que pinte `pintar` al rectangulo `r`.
    pub fn con_recorte(&self, r: RectF, pintar: impl FnOnce(&Pintor)) {
        self.empujar_recorte(r);
        pintar(self);
        self.soltar_recorte();
    }

    /// Gira en cuartos de vuelta y voltea alrededor de `centro`, sobre la
    /// traslacion `base`, pinta, y deja la transformada en `base`.
    pub fn con_giro(
        &self,
        base: (f32, f32),
        centro: (f32, f32),
        cuartos: u8,
        volteo_h: bool,
        volteo_v: bool,
        pintar: impl FnOnce(&Pintor),
    ) {
        let (cos, sin) = match cuartos % 4 {
            0 => (1.0f32, 0.0f32),
            1 => (0.0, 1.0),
            2 => (-1.0, 0.0),
            _ => (0.0, -1.0),
        };
        let (fx, fy) = (
            if volteo_h { -1.0f32 } else { 1.0 },
            if volteo_v { -1.0f32 } else { 1.0 },
        );
        let (m11, m12) = (fx * cos, fx * sin);
        let (m21, m22) = (-fy * sin, fy * cos);
        let t = Transform::from_row(
            m11,
            m12,
            m21,
            m22,
            centro.0 - (centro.0 * m11 + centro.1 * m21) + base.0,
            centro.1 - (centro.0 * m12 + centro.1 * m22) + base.1,
        );
        self.transformada.set(t);
        pintar(self);
        self.desplazar(base.0, base.1);
    }

    /// Una mascara nueva: la de arriba (o todo) cortada con `camino`.
    fn apilar(&self, camino: &Path, regla: FillRule, suave: bool, t: Transform) -> bool {
        let (w, h) = {
            let l = self.lienzo.borrow();
            (l.width(), l.height())
        };
        let mut recortes = self.recortes.borrow_mut();
        let nueva = match recortes.last() {
            Some(m) => {
                let mut m = m.clone();
                m.intersect_path(camino, regla, suave, t);
                m
            }
            None => {
                let Some(mut m) = Mask::new(w, h) else {
                    return false;
                };
                m.fill_path(camino, regla, suave, t);
                m
            }
        };
        recortes.push(nueva);
        true
    }

    /// Recorta a `r` (en las coordenadas puestas) hasta `soltar_recorte`.
    pub fn empujar_recorte(&self, r: RectF) {
        let camino = r
            .a_skia()
            .map(PathBuilder::from_rect)
            .or_else(|| PathBuilder::from_rect(Rect::from_xywh(0.0, 0.0, 0.0001, 0.0001)?).into());
        let apilado = match camino {
            Some(c) => self.apilar(&c, FillRule::Winding, false, self.transformada.get()),
            None => false,
        };
        if !apilado {
            // Un recorte vacio: no se pinta nada hasta soltarlo.
            let (w, h) = {
                let l = self.lienzo.borrow();
                (l.width(), l.height())
            };
            if let Some(m) = Mask::new(w, h) {
                self.recortes.borrow_mut().push(m);
            }
        }
    }

    pub fn soltar_recorte(&self) {
        self.recortes.borrow_mut().pop();
    }

    /// Escala y desplazamiento de vista sobre la traslacion `base`.
    pub fn poner_vista(&self, base: (f32, f32), escala: f32, desplazamiento: (f32, f32)) {
        self.transformada.set(Transform::from_row(
            escala,
            0.0,
            0.0,
            escala,
            base.0 + desplazamiento.0,
            base.1 + desplazamiento.1,
        ));
    }

    /// Una vista (escala y desplazamiento) encima de la puesta, para
    /// `pintar`; luego vuelve la de antes.
    pub fn con_vista_encima(
        &self,
        escala: f32,
        desplazamiento: (f32, f32),
        pintar: impl FnOnce(&Pintor),
    ) {
        let antes = self.transformada.get();
        self.transformada.set(antes.pre_concat(Transform::from_row(
            escala,
            0.0,
            0.0,
            escala,
            desplazamiento.0,
            desplazamiento.1,
        )));
        pintar(self);
        self.transformada.set(antes);
    }

    /// Escala alrededor de `centro`, encima de la transformada puesta.
    pub fn con_escala(&self, centro: (f32, f32), sx: f32, sy: f32, pintar: impl FnOnce(&Pintor)) {
        let antes = self.transformada.get();
        let (dx, dy) = (centro.0 * (1.0 - sx), centro.1 * (1.0 - sy));
        self.transformada
            .set(antes.pre_concat(Transform::from_row(sx, 0.0, 0.0, sy, dx, dy)));
        pintar(self);
        self.transformada.set(antes);
    }

    /// **Invierte los colores ya pintados** en `zona` (redondeada si
    /// `radio > 0`), como el modo `MASK_INVERT` de Direct2D.
    pub fn invertir_colores(&self, zona: RectF, radio: f32) {
        if !(zona.ancho > 0.0 && zona.alto > 0.0) {
            return;
        }
        let Some(camino) = camino_redondeado(zona, radio) else {
            return;
        };
        let (w, h) = {
            let l = self.lienzo.borrow();
            (l.width(), l.height())
        };
        let Some(mut m) = Mask::new(w, h) else {
            return;
        };
        m.fill_path(&camino, FillRule::Winding, true, self.transformada.get());
        if let Some(arriba) = self.recortes.borrow().last() {
            for (c, r) in m.data_mut().iter_mut().zip(arriba.data()) {
                *c = ((*c as u32 * *r as u32 + 127) / 255) as u8;
            }
        }
        let mut l = self.lienzo.borrow_mut();
        for (p, &c) in l.data_mut().chunks_exact_mut(4).zip(m.data()) {
            if c == 0 {
                continue;
            }
            let (c, a) = (c as u32, p[3] as u32);
            for k in &mut p[..3] {
                let inv = a - (*k as u32).min(a);
                *k = ((inv * c + *k as u32 * (255 - c) + 127) / 255) as u8;
            }
        }
    }

    // ---- Formas -----------------------------------------------------------

    pub fn rellenar(&self, r: RectF, color: Color) {
        if let Some(c) = r.a_skia().map(PathBuilder::from_rect) {
            self.llenar(&c, color, FillRule::Winding);
        }
    }

    pub fn rellenar_redondeado(&self, r: RectF, radio: f32, color: Color) {
        if let Some(c) = camino_redondeado(r, radio) {
            self.llenar(&c, color, FillRule::Winding);
        }
    }

    pub fn trazar_redondeado(&self, r: RectF, radio: f32, grosor: f32, color: Color) {
        if let Some(c) = camino_redondeado(r, radio) {
            self.trazar_camino(&c, color, &Self::trazo(grosor));
        }
    }

    pub fn circulo(&self, centro: (f32, f32), radio: f32, color: Color) {
        if let Some(c) = PathBuilder::from_circle(centro.0, centro.1, radio) {
            self.llenar(&c, color, FillRule::Winding);
        }
    }

    pub fn anillo(&self, centro: (f32, f32), radio: f32, grosor: f32, color: Color) {
        if let Some(c) = PathBuilder::from_circle(centro.0, centro.1, radio) {
            self.trazar_camino(&c, color, &Self::trazo(grosor));
        }
    }

    pub fn circulo_degradado(&self, centro: (f32, f32), radio: f32, dentro: Color, fuera: Color) {
        let Some(c) = PathBuilder::from_circle(centro.0, centro.1, radio) else {
            return;
        };
        let p = Point::from_xy(centro.0, centro.1);
        let Some(shader) = RadialGradient::new(
            p,
            p,
            radio,
            paradas(&[(0.0, dentro), (1.0, fuera)]),
            SpreadMode::Pad,
            Transform::identity(),
        ) else {
            return;
        };
        self.llenar_shader(&c, shader);
    }

    fn llenar_shader(&self, camino: &Path, shader: Shader) {
        let paint = Paint {
            shader,
            anti_alias: true,
            ..Paint::default()
        };
        self.llenar_con(camino, &paint, FillRule::Winding, self.transformada.get());
    }

    pub fn rect_degradado(
        &self,
        r: RectF,
        desde: (f32, f32),
        hasta: (f32, f32),
        a: Color,
        b: Color,
    ) {
        self.rect_degradado_paradas(r, desde, hasta, &[(0.0, a), (1.0, b)]);
    }

    pub fn rect_degradado_paradas(
        &self,
        r: RectF,
        desde: (f32, f32),
        hasta: (f32, f32),
        paradas_: &[(f32, Color)],
    ) {
        let Some(c) = r.a_skia().map(PathBuilder::from_rect) else {
            return;
        };
        if paradas_.is_empty() {
            return;
        }
        if paradas_.len() == 1 || desde == hasta {
            self.llenar(&c, paradas_[paradas_.len() - 1].1, FillRule::Winding);
            return;
        }
        let Some(shader) = LinearGradient::new(
            Point::from_xy(desde.0, desde.1),
            Point::from_xy(hasta.0, hasta.1),
            paradas(paradas_),
            SpreadMode::Pad,
            Transform::identity(),
        ) else {
            return;
        };
        self.llenar_shader(&c, shader);
    }

    /// Un brillo redondo de `color` que se apaga hacia el borde.
    pub fn brillo(&self, centro: (f32, f32), radio: f32, color: Color, opacidad: f32) {
        let a_u8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let rgb = [a_u8(color.r), a_u8(color.g), a_u8(color.b)];
        let existente = self.motor.brillos.borrow().get(&rgb).cloned();
        let mapa = existente.or_else(|| {
            let pixeles = pixeles_de_brillo(rgb, LADO_BRILLO);
            let b = self
                .motor
                .bitmap_desde_pixeles_premultiplicado(LADO_BRILLO, LADO_BRILLO, &pixeles)
                .ok()?;
            self.motor.brillos.borrow_mut().insert(rgb, b.clone());
            Some(b)
        });
        let destino = RectF {
            x: centro.0 - radio,
            y: centro.1 - radio,
            ancho: 2.0 * radio,
            alto: 2.0 * radio,
        };
        if let Some(b) = mapa {
            self.bitmap_translucido(&b, destino, None, Interpolacion::Lineal, opacidad);
        }
    }

    /// Un dibujo hecho a pixeles una vez y guardado por `clave`.
    pub fn dibujo_cacheado(
        &self,
        clave: u64,
        destino: RectF,
        pixeles: impl FnOnce() -> Option<(u32, Vec<u8>)>,
    ) {
        let existente = self.motor.dibujos.borrow().get(&clave).cloned();
        let mapa = existente.or_else(|| {
            let (lado, mut rgba) = pixeles()?;
            let b = self
                .motor
                .bitmap_premultiplicando(lado, lado, &mut rgba)
                .ok()?;
            self.motor.dibujos.borrow_mut().insert(clave, b.clone());
            Some(b)
        });
        if let Some(b) = mapa {
            self.bitmap_con(&b, destino, None, Interpolacion::Lineal);
        }
    }

    pub fn trazar(&self, r: RectF, grosor: f32, color: Color) {
        if let Some(c) = r.a_skia().map(PathBuilder::from_rect) {
            self.trazar_camino(&c, color, &Self::trazo(grosor));
        }
    }

    pub fn trazar_discontinuo(&self, r: RectF, grosor: f32, color: Color) {
        if let Some(c) = r.a_skia().map(PathBuilder::from_rect) {
            self.trazar_camino(&c, color, &Self::trazo_discontinuo(grosor));
        }
    }

    pub fn linea(&self, desde: (f32, f32), hasta: (f32, f32), grosor: f32, color: Color) {
        if let Some(c) = camino_de(&[desde, hasta], false) {
            self.trazar_camino(&c, color, &Self::trazo(grosor));
        }
    }

    pub fn poligono(&self, vertices: &[(f32, f32)], color: Color) {
        if vertices.len() < 3 {
            return;
        }
        if let Some(c) = camino_de(vertices, true) {
            self.llenar(&c, color, FillRule::EvenOdd);
        }
    }

    /// El contorno de un trazo a mano, relleno con la regla del devanado.
    pub fn tinta(&self, contorno: &[(f32, f32)], color: Color) {
        if contorno.len() < 3 {
            return;
        }
        if let Some(c) = camino_de(contorno, true) {
            self.llenar(&c, color, FillRule::Winding);
        }
    }

    /// Todo menos `hueco` dentro de `marco` (el velo de la seleccion).
    pub fn velo(&self, marco: RectF, hueco: &[(f32, f32)], color: Color) {
        if hueco.len() < 3 {
            self.rellenar(marco, color);
            return;
        }
        let esquinas = [
            (marco.x, marco.y),
            (marco.x + marco.ancho, marco.y),
            (marco.x + marco.ancho, marco.y + marco.alto),
            (marco.x, marco.y + marco.alto),
        ];
        let mut pb = PathBuilder::new();
        poner_figura(&mut pb, &esquinas, true);
        poner_figura(&mut pb, hueco, true);
        if let Some(c) = pb.finish() {
            self.llenar(&c, color, FillRule::EvenOdd);
        }
    }

    /// Varias figuras de una vez: cerradas se rellenan (devanado), abiertas
    /// se trazan con puntas redondas.
    pub fn figuras(&self, figuras: &[Vec<(f32, f32)>], cerradas: bool, grosor: f32, color: Color) {
        let minimo = if cerradas { 3 } else { 2 };
        let mut pb = PathBuilder::new();
        for f in figuras.iter().filter(|f| f.len() >= minimo) {
            poner_figura(&mut pb, f, cerradas);
        }
        let Some(c) = pb.finish() else {
            return;
        };
        if cerradas {
            self.llenar(&c, color, FillRule::Winding);
        } else {
            self.trazar_camino(&c, color, &Self::trazo_redondo(grosor));
        }
    }

    pub fn polilinea(&self, vertices: &[(f32, f32)], grosor: f32, color: Color) {
        if vertices.len() < 2 {
            return;
        }
        if let Some(c) = camino_de(vertices, false) {
            self.trazar_camino(&c, color, &Self::trazo_redondo(grosor));
        }
    }

    pub fn polilinea_discontinua(&self, vertices: &[(f32, f32)], grosor: f32, color: Color) {
        if vertices.len() < 2 {
            return;
        }
        if let Some(c) = camino_de(vertices, false) {
            self.trazar_camino(&c, color, &Self::trazo_discontinuo(grosor));
        }
    }

    /// El marco discontinuo de una seleccion, girado `angulo` radianes.
    pub fn marco(&self, caja: (f32, f32, f32, f32), angulo: f32, escala: f32) {
        let (x0, y0, x1, y1) = caja;
        let escala = escala.max(0.01);
        let h = 4.0 * escala;
        let grosor = (1.5 * escala).max(1.0);
        if angulo == 0.0 {
            self.trazar_discontinuo(
                RectF {
                    x: x0 - h,
                    y: y0 - h,
                    ancho: (x1 - x0) + 2.0 * h,
                    alto: (y1 - y0) + 2.0 * h,
                },
                grosor,
                Color::ACENTO,
            );
            return;
        }
        let cx = (x0 + x1) / 2.0;
        let cy = (y0 + y1) / 2.0;
        let (s, c) = angulo.sin_cos();
        let girar = |x: f32, y: f32| -> (f32, f32) {
            let dx = x - cx;
            let dy = y - cy;
            (cx + dx * c - dy * s, cy + dx * s + dy * c)
        };
        let e = [
            girar(x0 - h, y0 - h),
            girar(x1 + h, y0 - h),
            girar(x1 + h, y1 + h),
            girar(x0 - h, y1 + h),
        ];
        self.polilinea_discontinua(&[e[0], e[1], e[2], e[3], e[0]], grosor, Color::ACENTO);
    }

    /// El rectangulo de arrastrar para seleccionar.
    pub fn marquesina(&self, caja: (f32, f32, f32, f32), escala: f32) {
        let (x0, y0, x1, y1) = caja;
        let r = RectF {
            x: x0.min(x1),
            y: y0.min(y1),
            ancho: (x1 - x0).abs(),
            alto: (y1 - y0).abs(),
        };
        self.rellenar(
            r,
            Color {
                a: 0.12,
                ..Color::ACENTO
            },
        );
        self.trazar_discontinuo(r, (1.5 * escala.max(0.01)).max(1.0), Color::ACENTO);
    }

    // ---- Mapas -------------------------------------------------------------

    /// Pinta `b` (o su trozo `fuente`) en `destino`.
    pub fn bitmap(&self, b: &Mapa, destino: RectF, fuente: Option<RectF>, nitido: bool) {
        let modo = if nitido {
            Interpolacion::Vecino
        } else {
            Interpolacion::Lineal
        };
        self.bitmap_translucido(b, destino, fuente, modo, 1.0);
    }

    pub fn bitmap_con(&self, b: &Mapa, destino: RectF, fuente: Option<RectF>, modo: Interpolacion) {
        self.bitmap_translucido(b, destino, fuente, modo, 1.0);
    }

    pub fn bitmap_translucido(
        &self,
        b: &Mapa,
        destino: RectF,
        fuente: Option<RectF>,
        modo: Interpolacion,
        opacidad: f32,
    ) {
        // El mismo mapa en el que se pinta: Direct2D lo prohibe tambien.
        let Some(origen) = b.intentar() else {
            return;
        };
        self.pintar_pixmap(&origen, destino, fuente, modo, opacidad);
    }

    fn pintar_pixmap(
        &self,
        origen: &Pixmap,
        destino: RectF,
        fuente: Option<RectF>,
        modo: Interpolacion,
        opacidad: f32,
    ) {
        let fuente = fuente.unwrap_or(RectF {
            x: 0.0,
            y: 0.0,
            ancho: origen.width() as f32,
            alto: origen.height() as f32,
        });
        if !(fuente.ancho > 0.0 && fuente.alto > 0.0 && destino.ancho > 0.0 && destino.alto > 0.0) {
            return;
        }
        let (sx, sy) = (destino.ancho / fuente.ancho, destino.alto / fuente.alto);
        let t = self.transformada.get();
        // Sin estirar ni girar, a pixel entero y sin trozo: se copia tal cual.
        let entero = |v: f32| (v - v.round()).abs() < 1e-4;
        let completo = fuente.x == 0.0
            && fuente.y == 0.0
            && fuente.ancho as u32 == origen.width()
            && fuente.alto as u32 == origen.height();
        if completo
            && sx == 1.0
            && sy == 1.0
            && t.sx == 1.0
            && t.sy == 1.0
            && t.kx == 0.0
            && t.ky == 0.0
            && entero(destino.x + t.tx)
            && entero(destino.y + t.ty)
        {
            let paint = PixmapPaint {
                opacity: opacidad.clamp(0.0, 1.0),
                ..PixmapPaint::default()
            };
            let m = self.mascara();
            self.lienzo.borrow_mut().draw_pixmap(
                (destino.x + t.tx).round() as i32,
                (destino.y + t.ty).round() as i32,
                origen.as_ref(),
                &paint,
                Transform::identity(),
                m.last(),
            );
            return;
        }
        let patron = Pattern::new(
            origen.as_ref(),
            SpreadMode::Pad,
            modo.a_skia(),
            opacidad.clamp(0.0, 1.0),
            Transform::from_row(
                sx,
                0.0,
                0.0,
                sy,
                destino.x - fuente.x * sx,
                destino.y - fuente.y * sy,
            ),
        );
        let paint = Paint {
            shader: patron,
            anti_alias: false,
            ..Paint::default()
        };
        if let Some(c) = destino.a_skia().map(PathBuilder::from_rect) {
            self.llenar_con(&c, &paint, FillRule::Winding, t);
        }
    }

    fn bitmap_con_matriz(
        &self,
        b: &Mapa,
        destino: RectF,
        fuente: Option<RectF>,
        m: &[[f32; 4]; 5],
    ) {
        let Some(origen) = b.intentar() else {
            return;
        };
        let mut copia = origen.clone();
        drop(origen);
        for p in copia.data_mut().chunks_exact_mut(4) {
            aplicar_matriz(m, p);
        }
        self.pintar_pixmap(&copia, destino, fuente, Interpolacion::Lineal, 1.0);
    }

    /// El mapa con los colores del modo oscuro de lectura.
    pub fn bitmap_oscuro(&self, b: &Mapa, destino: RectF, fuente: Option<RectF>) {
        self.bitmap_con_matriz(b, destino, fuente, &crate::oscuro::matriz_d2d());
    }

    /// El mapa en negativo.
    pub fn bitmap_negativo(&self, b: &Mapa, destino: RectF, fuente: Option<RectF>) {
        let m = [
            [-1.0, 0.0, 0.0, 0.0],
            [0.0, -1.0, 0.0, 0.0],
            [0.0, 0.0, -1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0, 0.0],
        ];
        self.bitmap_con_matriz(b, destino, fuente, &m);
    }

    // ---- Texto -------------------------------------------------------------

    fn pintar_disposicion(&self, d: &Disposicion, x: f32, y: f32, color: Color) {
        if let Some(c) = camino_de_texto(d, x, y, |_| true) {
            self.llenar(&c, color, FillRule::Winding);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn parrafo(
        &self,
        texto: &str,
        x: f32,
        y: f32,
        tam: f32,
        ancho_max: f32,
        tramos: &[Tramo],
        color: Color,
    ) {
        let d = texto::disponer(texto, tam, ancho_max, tramos, None, false);
        self.pintar_disposicion(&d, x, y, color);
    }

    /// Como [`Pintor::parrafo`], con los `enlaces` (inicio y largo en
    /// UTF-16) en `color_enlace` y subrayados.
    #[allow(clippy::too_many_arguments)]
    pub fn parrafo_con_enlaces(
        &self,
        texto: &str,
        x: f32,
        y: f32,
        tam: f32,
        ancho_max: f32,
        tramos: &[Tramo],
        color: Color,
        enlaces: &[(u32, u32)],
        color_enlace: Color,
    ) {
        let d = texto::disponer(texto, tam, ancho_max, tramos, None, false);
        let en_enlace = |u: u32| {
            enlaces
                .iter()
                .any(|&(i, l)| u >= i && u < i.saturating_add(l))
        };
        if let Some(c) = camino_de_texto(&d, x, y, |u| !en_enlace(u)) {
            self.llenar(&c, color, FillRule::Winding);
        }
        if let Some(c) = camino_de_texto(&d, x, y, en_enlace) {
            self.llenar(&c, color_enlace, FillRule::Winding);
        }
        let grosor = (tam * 0.06).max(1.0);
        for &(i, l) in enlaces {
            for caja in d.cajas(i, l) {
                let base = d
                    .glifos
                    .iter()
                    .find(|g| {
                        g.u16 >= i && (d.renglones[g.renglon as usize].y - caja.y).abs() < 0.01
                    })
                    .map_or(caja.y + caja.alto * 0.8, |g| g.base);
                self.rellenar(
                    RectF {
                        x: x + caja.x,
                        y: y + base + tam * 0.1,
                        ancho: caja.ancho,
                        alto: grosor,
                    },
                    color_enlace,
                );
            }
        }
    }

    pub fn medir_parrafo(
        &self,
        texto: &str,
        tam: f32,
        ancho_max: f32,
        tramos: &[Tramo],
    ) -> (f32, f32) {
        self.motor.medir_parrafo(texto, tam, ancho_max, tramos)
    }

    pub fn cajas_de_trozo(
        &self,
        texto: &str,
        tam: f32,
        ancho_max: f32,
        tramos: &[Tramo],
        inicio: u32,
        largo: u32,
    ) -> Vec<RectF> {
        self.trozos(texto, tam, ancho_max, tramos)
            .map(|t| t.cajas(inicio, largo))
            .unwrap_or_default()
    }

    pub fn trozos(
        &self,
        texto: &str,
        tam: f32,
        ancho_max: f32,
        tramos: &[Tramo],
    ) -> Option<Trozos> {
        Some(Trozos(texto::disponer(
            texto, tam, ancho_max, tramos, None, false,
        )))
    }

    /// Una linea, recortada con «…» si pasa de `ancho_max`.
    pub fn texto_linea(&self, texto: &str, x: f32, y: f32, tam: f32, ancho_max: f32, color: Color) {
        let d = texto::disponer(texto, tam, ancho_max, &[], None, true);
        self.pintar_disposicion(&d, x, y, color);
    }

    pub fn medir_texto_ajustado(&self, texto: &str, tam: f32, ancho_max: f32) -> (f32, f32) {
        self.motor.medir_texto_ajustado(texto, tam, ancho_max)
    }

    pub fn texto_ajustado(
        &self,
        texto: &str,
        x: f32,
        y: f32,
        tam: f32,
        ancho_max: f32,
        color: Color,
    ) {
        let d = texto::disponer(texto, tam, ancho_max, &[], None, false);
        self.pintar_disposicion(&d, x, y, color);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn texto_con_letra(
        &self,
        texto: &str,
        x: f32,
        y: f32,
        tam: f32,
        ancho_max: f32,
        letra: &crate::letras::Letra,
        color: Color,
    ) {
        let d = texto::disponer(
            texto,
            tam,
            ancho_max,
            &[],
            Some(&LetraPedida::de(letra)),
            false,
        );
        self.pintar_disposicion(&d, x, y, color);
    }

    /// Texto en una linea con un halo de `grosor` alrededor de cada letra.
    #[allow(clippy::too_many_arguments)]
    pub fn texto_con_halo(
        &self,
        texto: &str,
        x: f32,
        y: f32,
        tam: f32,
        letra: &crate::letras::Letra,
        color: Color,
        color_halo: Color,
        grosor: f32,
    ) {
        let d = texto::disponer(
            texto,
            tam,
            crate::letras::SIN_PARTIR,
            &[],
            Some(&LetraPedida::de(letra)),
            false,
        );
        let Some(c) = camino_de_texto(&d, x, y, |_| true) else {
            return;
        };
        if grosor > 0.0 && color_halo.a > 0.0 {
            self.trazar_camino(&c, color_halo, &Self::trazo_redondo(grosor));
        }
        self.llenar(&c, color, FillRule::Winding);
    }

    pub fn medir_con_letra(
        &self,
        texto: &str,
        tam: f32,
        ancho_max: f32,
        letra: &crate::letras::Letra,
    ) -> (f32, f32) {
        let d = texto::disponer(
            texto,
            tam,
            ancho_max,
            &[],
            Some(&LetraPedida::de(letra)),
            false,
        );
        (d.ancho, d.alto)
    }

    /// Lo que mide `texto` sin partir.
    pub fn medir_texto(&self, texto: &str, tam: f32) -> (f32, f32) {
        self.motor.medir_texto(texto, tam, f32::MAX)
    }

    /// `texto` con la esquina de arriba a la izquierda en `(x, y)`.
    pub fn texto(&self, texto: &str, x: f32, y: f32, tam: f32, color: Color) {
        let d = texto::disponer(texto, tam, f32::MAX, &[], None, false);
        self.pintar_disposicion(&d, x, y, color);
    }

    pub fn texto_color(&self, texto: &str, x: f32, y: f32, tam: f32, color: Color) {
        self.texto(texto, x, y, tam, color);
    }

    pub fn texto_con_fondo(
        &self,
        texto: &str,
        x: f32,
        y: f32,
        tam: f32,
        color_texto: Color,
        color_fondo: Color,
    ) {
        let (ancho, alto) = self.medir_texto(texto, tam);
        let relleno = tam * 0.4;
        self.rellenar_redondeado(
            RectF {
                x: x - relleno,
                y: y - relleno * 0.5,
                ancho: ancho + relleno * 2.0,
                alto: alto + relleno,
            },
            tam * 0.25,
            color_fondo,
        );
        self.texto(texto, x, y, tam, color_texto);
    }

    // ---- Para los iconos (cpu/icono.rs) -------------------------------------

    pub(crate) fn llenar_camino(&self, camino: &Path, color: Color, par_impar: bool, t: Transform) {
        if color.a <= 0.0 {
            return;
        }
        let mut paint = Paint::default();
        paint.set_color(color.a_skia());
        paint.anti_alias = true;
        let regla = if par_impar {
            FillRule::EvenOdd
        } else {
            FillRule::Winding
        };
        self.llenar_con(camino, &paint, regla, t);
    }

    pub(crate) fn trazar_camino_con(
        &self,
        camino: &Path,
        color: Color,
        trazo: &Stroke,
        t: Transform,
    ) {
        if color.a <= 0.0 || trazo.width <= 0.0 {
            return;
        }
        let mut paint = Paint::default();
        paint.set_color(color.a_skia());
        paint.anti_alias = true;
        let m = self.mascara();
        self.lienzo
            .borrow_mut()
            .stroke_path(camino, &paint, trazo, t, m.last());
    }

    /// Apila un recorte con `camino` bajo `t`, suavizado.
    pub(crate) fn apilar_camino(&self, camino: &Path, t: Transform) -> bool {
        self.apilar(camino, FillRule::Winding, true, t)
    }

    pub(crate) fn camino_redondeado(r: RectF, radio: f32) -> Option<Path> {
        camino_redondeado(r, radio)
    }

    pub(crate) fn camino_de(vertices: &[(f32, f32)], cerrado: bool) -> Option<Path> {
        camino_de(vertices, cerrado)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pixel(m: &Mapa, x: u32, y: u32) -> [u8; 4] {
        let (w, _) = m.tamano();
        let v = m.a_rgba();
        let i = ((y * w + x) * 4) as usize;
        [v[i], v[i + 1], v[i + 2], v[i + 3]]
    }

    fn con(w: u32, h: u32, f: impl FnOnce(&Pintor)) -> Mapa {
        let motor = MotorRender::nuevo().unwrap();
        let m = motor.mapa_de_dibujo(w, h).unwrap();
        motor.dibujar(&m, f).unwrap();
        m
    }

    const ROJO: Color = Color {
        r: 1.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };

    #[test]
    fn rellenar_y_desplazar() {
        let m = con(20, 20, |p| {
            p.limpiar(Color::BLANCO);
            p.desplazar(10.0, 10.0);
            p.rellenar(
                RectF {
                    x: 0.0,
                    y: 0.0,
                    ancho: 5.0,
                    alto: 5.0,
                },
                ROJO,
            );
        });
        assert_eq!(pixel(&m, 12, 12), [255, 0, 0, 255]);
        assert_eq!(pixel(&m, 2, 2), [255, 255, 255, 255]);
        // desplazar no se acumula
    }

    #[test]
    fn el_recorte_corta_y_se_suelta() {
        let todo = RectF {
            x: 0.0,
            y: 0.0,
            ancho: 20.0,
            alto: 20.0,
        };
        let m = con(20, 20, |p| {
            p.con_recorte(
                RectF {
                    x: 0.0,
                    y: 0.0,
                    ancho: 10.0,
                    alto: 20.0,
                },
                |p| p.rellenar(todo, ROJO),
            );
        });
        assert_eq!(pixel(&m, 5, 5)[3], 255);
        assert_eq!(pixel(&m, 15, 5)[3], 0);
        let m = con(20, 20, |p| {
            p.empujar_recorte(RectF {
                x: 0.0,
                y: 0.0,
                ancho: 10.0,
                alto: 20.0,
            });
            p.empujar_recorte(RectF {
                x: 5.0,
                y: 0.0,
                ancho: 15.0,
                alto: 20.0,
            });
            p.rellenar(todo, ROJO);
            p.soltar_recorte();
            p.soltar_recorte();
        });
        assert_eq!(pixel(&m, 2, 5)[3], 0);
        assert_eq!(pixel(&m, 7, 5)[3], 255);
        assert_eq!(pixel(&m, 12, 5)[3], 0);
    }

    #[test]
    fn invertir_y_velo() {
        let m = con(10, 10, |p| {
            p.limpiar(Color::BLANCO);
            p.invertir_colores(
                RectF {
                    x: 0.0,
                    y: 0.0,
                    ancho: 5.0,
                    alto: 10.0,
                },
                0.0,
            );
        });
        assert_eq!(pixel(&m, 2, 2), [0, 0, 0, 255]);
        assert_eq!(pixel(&m, 7, 2), [255, 255, 255, 255]);
        let m = con(10, 10, |p| {
            p.velo(
                RectF {
                    x: 0.0,
                    y: 0.0,
                    ancho: 10.0,
                    alto: 10.0,
                },
                &[(4.0, 4.0), (8.0, 4.0), (8.0, 8.0), (4.0, 8.0)],
                Color::NEGRO,
            );
        });
        assert_eq!(pixel(&m, 1, 1)[3], 255);
        assert_eq!(pixel(&m, 6, 6)[3], 0);
    }

    #[test]
    fn un_mapa_se_estira_y_se_copia() {
        let motor = MotorRender::nuevo().unwrap();
        let fuente = motor
            .bitmap_desde_pixeles(2, 1, &[255, 0, 0, 255, 0, 0, 255, 255])
            .unwrap();
        let m = motor.mapa_de_dibujo(8, 4).unwrap();
        motor
            .dibujar(&m, |p| {
                p.bitmap(
                    &fuente,
                    RectF {
                        x: 0.0,
                        y: 0.0,
                        ancho: 8.0,
                        alto: 4.0,
                    },
                    None,
                    true,
                );
            })
            .unwrap();
        assert_eq!(pixel(&m, 1, 1), [255, 0, 0, 255]);
        assert_eq!(pixel(&m, 6, 2), [0, 0, 255, 255]);
        // Copia directa a pixel entero.
        let m2 = motor.mapa_de_dibujo(4, 4).unwrap();
        motor
            .dibujar(&m2, |p| {
                p.bitmap(
                    &fuente,
                    RectF {
                        x: 1.0,
                        y: 1.0,
                        ancho: 2.0,
                        alto: 1.0,
                    },
                    None,
                    false,
                );
                // Pintarse a si mismo no rompe nada.
                p.bitmap(
                    &m2,
                    RectF {
                        x: 0.0,
                        y: 0.0,
                        ancho: 4.0,
                        alto: 4.0,
                    },
                    None,
                    false,
                );
            })
            .unwrap();
        assert_eq!(pixel(&m2, 1, 1), [255, 0, 0, 255]);
        assert_eq!(pixel(&m2, 2, 1), [0, 0, 255, 255]);
        assert_eq!(pixel(&m2, 0, 0)[3], 0);
    }

    #[test]
    fn negativo() {
        let motor = MotorRender::nuevo().unwrap();
        let fuente = motor.bitmap_desde_pixeles(1, 1, &[255, 0, 0, 255]).unwrap();
        let m = motor.mapa_de_dibujo(2, 2).unwrap();
        motor
            .dibujar(&m, |p| {
                p.bitmap_negativo(
                    &fuente,
                    RectF {
                        x: 0.0,
                        y: 0.0,
                        ancho: 2.0,
                        alto: 2.0,
                    },
                    None,
                )
            })
            .unwrap();
        assert_eq!(pixel(&m, 0, 0), [0, 255, 255, 255]);
    }

    #[test]
    fn el_texto_pinta_algo_donde_dice_que_mide() {
        if !texto::hay_letras() {
            return;
        }
        let m = con(120, 40, |p| {
            let (w, h) = p.medir_texto("Hola", 20.0);
            assert!(w > 20.0 && h > 15.0, "{w}x{h}");
            p.texto("Hola", 10.0, 5.0, 20.0, Color::NEGRO);
        });
        let v = m.a_rgba();
        let tinta = v.chunks_exact(4).filter(|p| p[3] > 128).count();
        assert!(tinta > 30, "{tinta}");
        // Nada a la izquierda del origen.
        assert!((0..40).all(|y| pixel(&m, 5, y)[3] == 0));
    }

    #[test]
    fn giro_de_un_cuarto() {
        let m = con(20, 20, |p| {
            p.con_giro((0.0, 0.0), (10.0, 10.0), 1, false, false, |p| {
                // Arriba a la izquierda girado un cuarto (horario) queda
                // arriba a la derecha.
                p.rellenar(
                    RectF {
                        x: 0.0,
                        y: 0.0,
                        ancho: 5.0,
                        alto: 5.0,
                    },
                    ROJO,
                );
            });
        });
        assert_eq!(pixel(&m, 17, 2)[3], 255);
        assert_eq!(pixel(&m, 2, 2)[3], 0);
    }
}
