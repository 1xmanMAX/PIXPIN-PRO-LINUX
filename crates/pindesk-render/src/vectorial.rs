//! **Trayectos sueltos con su matriz, su recorte y su pluma**: lo que hace
//! falta para pintar en vectores una figura vectorial de «Mias» (el SVG
//! propio de «Tomar del PDF», `pindesk_motor2d::figuras_propias::vectorial`)
//! o el contorno de lo elegido. Va aparte de los dibujos del lienzo porque
//! aqui manda la figura: cada trayecto trae su matriz, su relleno par-impar o
//! no, su grosor en sus unidades y su pila de recortes.
//!
//! Las geometrias son recursos de la fabrica, no del dispositivo: quien las
//! pinta muchas veces (cada fotograma) las guarda y no se pierden con el
//! dispositivo.

use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
    D2D1_FIGURE_END_OPEN, D2D1_FILL_MODE_ALTERNATE, D2D1_FILL_MODE_WINDING,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_CAP_STYLE, D2D1_CAP_STYLE_FLAT, D2D1_CAP_STYLE_ROUND,
    D2D1_CAP_STYLE_SQUARE, D2D1_DASH_STYLE_CUSTOM, D2D1_DASH_STYLE_SOLID, D2D1_LAYER_OPTIONS1_NONE,
    D2D1_LAYER_PARAMETERS1, D2D1_LINE_JOIN, D2D1_LINE_JOIN_BEVEL, D2D1_LINE_JOIN_MITER_OR_BEVEL,
    D2D1_LINE_JOIN_ROUND, D2D1_QUADRATIC_BEZIER_SEGMENT, D2D1_STROKE_STYLE_PROPERTIES1,
    D2D1_STROKE_TRANSFORM_TYPE_HAIRLINE, D2D1_STROKE_TRANSFORM_TYPE_NORMAL, ID2D1PathGeometry1,
    ID2D1StrokeStyle,
};
use windows::core::Interface;
use windows_numerics::{Matrix3x2, Vector2};

use crate::lienzo::Pintor;
use crate::motor::{Color, MotorRender};

/// Un paso de un trayecto, en las unidades de su matriz.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PasoVectorial {
    Mover(f32, f32),
    Linea(f32, f32),
    Cuadratica([f32; 4]),
    Cubica([f32; 6]),
    Cerrar,
}

/// Una geometria ya hecha, para pintarla muchas veces.
#[derive(Clone)]
pub struct Geometria(ID2D1PathGeometry1);

/// Como acaba y como dobla una linea.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Extremo {
    #[default]
    Plano,
    Redondo,
    Cuadrado,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Doblez {
    #[default]
    Inglete,
    Redondo,
    Bisel,
}

/// La pluma de un trazo (sin el grosor, que va al pintar).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pluma {
    pub extremo: Extremo,
    pub doblez: Doblez,
    pub inglete: f32,
    /// Los guiones y su fase, en unidades del trayecto (como en SVG).
    pub guiones: Option<(Vec<f32>, f32)>,
}

/// Un estilo de trazo ya hecho (`None`: el de siempre).
#[derive(Clone, Default)]
pub struct EstiloDeTrazo(Option<ID2D1StrokeStyle>);

/// Una matriz afin como en PDF/SVG: `[a b c d e f]`.
pub type Afin = [f32; 6];

fn matriz(m: &Afin) -> Matrix3x2 {
    Matrix3x2 {
        M11: m[0],
        M12: m[1],
        M21: m[2],
        M22: m[3],
        M31: m[4],
        M32: m[5],
    }
}

impl MotorRender {
    /// **La geometria de unos pasos** (par-impar o no). `None` si no se
    /// puede hacer.
    pub fn geometria_vectorial(
        &self,
        pasos: &[PasoVectorial],
        par_impar: bool,
    ) -> Option<Geometria> {
        let v = |x: f32, y: f32| Vector2 { X: x, Y: y };
        // SAFETY: la geometria se abre, se rellena y se cierra aqui mismo;
        // si algo falla a mitad se descarta sin dibujarla.
        unsafe {
            let g = self.fabrica().CreatePathGeometry().ok()?;
            let s = g.Open().ok()?;
            s.SetFillMode(if par_impar {
                D2D1_FILL_MODE_ALTERNATE
            } else {
                D2D1_FILL_MODE_WINDING
            });
            let mut abierta = false;
            for p in pasos {
                match *p {
                    PasoVectorial::Mover(x, y) => {
                        if abierta {
                            s.EndFigure(D2D1_FIGURE_END_OPEN);
                        }
                        s.BeginFigure(v(x, y), D2D1_FIGURE_BEGIN_FILLED);
                        abierta = true;
                    }
                    _ if !abierta => {}
                    PasoVectorial::Linea(x, y) => s.AddLine(v(x, y)),
                    PasoVectorial::Cuadratica(q) => {
                        s.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                            point1: v(q[0], q[1]),
                            point2: v(q[2], q[3]),
                        })
                    }
                    PasoVectorial::Cubica(c) => s.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: v(c[0], c[1]),
                        point2: v(c[2], c[3]),
                        point3: v(c[4], c[5]),
                    }),
                    PasoVectorial::Cerrar => {
                        s.EndFigure(D2D1_FIGURE_END_CLOSED);
                        abierta = false;
                    }
                }
            }
            if abierta {
                s.EndFigure(D2D1_FIGURE_END_OPEN);
            }
            s.Close().ok()?;
            Some(Geometria(g))
        }
    }

    /// **El estilo de una pluma**. Con `fino`, la linea de un pixel de la
    /// pantalla a cualquier aumento (una mas fina que un pixel, como en el
    /// visor); los guiones de Direct2D van en multiplos del grosor, asi que
    /// se pasan con el `grosor` con que se pintara.
    pub fn estilo_de_trazo(&self, pluma: &Pluma, grosor: f32, fino: bool) -> EstiloDeTrazo {
        let cap: D2D1_CAP_STYLE = match pluma.extremo {
            Extremo::Plano => D2D1_CAP_STYLE_FLAT,
            Extremo::Redondo => D2D1_CAP_STYLE_ROUND,
            Extremo::Cuadrado => D2D1_CAP_STYLE_SQUARE,
        };
        let union: D2D1_LINE_JOIN = match pluma.doblez {
            Doblez::Inglete => D2D1_LINE_JOIN_MITER_OR_BEVEL,
            Doblez::Redondo => D2D1_LINE_JOIN_ROUND,
            Doblez::Bisel => D2D1_LINE_JOIN_BEVEL,
        };
        let g = if fino { 1.0 } else { grosor.max(1e-3) };
        let guiones: Option<Vec<f32>> = pluma
            .guiones
            .as_ref()
            .map(|(v, _)| v.iter().map(|x| x / g).collect());
        let props = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: cap,
            endCap: cap,
            dashCap: cap,
            lineJoin: union,
            miterLimit: pluma.inglete.max(1.0),
            dashStyle: if guiones.is_some() {
                D2D1_DASH_STYLE_CUSTOM
            } else {
                D2D1_DASH_STYLE_SOLID
            },
            dashOffset: pluma.guiones.as_ref().map_or(0.0, |(_, f)| f / g),
            transformType: if fino {
                D2D1_STROKE_TRANSFORM_TYPE_HAIRLINE
            } else {
                D2D1_STROKE_TRANSFORM_TYPE_NORMAL
            },
        };
        // SAFETY: fabrica viva; los guiones son un slice local.
        let s = unsafe {
            self.fabrica()
                .CreateStrokeStyle(&props, guiones.as_deref())
                .ok()
                .and_then(|s| s.cast::<ID2D1StrokeStyle>().ok())
        };
        EstiloDeTrazo(s)
    }
}

impl Pintor<'_> {
    /// La escala de lo que ya hay puesto (la raiz del determinante de la
    /// transformada de ahora): cuantos pixeles mide una unidad.
    pub fn escala_puesta(&self) -> f32 {
        let mut t = Matrix3x2::default();
        // SAFETY: lectura de la transformada del contexto vivo.
        unsafe { self.ctx().GetTransform(&mut t) };
        (t.M11 * t.M22 - t.M12 * t.M21).abs().sqrt()
    }

    /// **Pinta con `m` encima de la transformada de ahora** (un punto pasa
    /// primero por `m`), que se repone al acabar.
    pub fn con_afin(&self, m: &Afin, pintar: impl FnOnce(&Pintor)) {
        let c = self.ctx();
        let mut antes = Matrix3x2::default();
        // SAFETY: GetTransform/SetTransform sobre el contexto vivo, dentro
        // del fotograma; la de antes se repone siempre justo despues.
        unsafe {
            c.GetTransform(&mut antes);
            c.SetTransform(&(matriz(m) * antes));
        }
        pintar(self);
        // SAFETY: lo mismo; vuelve la de antes.
        unsafe { c.SetTransform(&antes) };
    }

    /// **Pinta recortado por `g`** (puesta con `m` encima de la transformada
    /// de ahora), con su borde suavizado.
    pub fn con_recorte_de(&self, g: &Geometria, m: &Afin, pintar: impl FnOnce(&Pintor)) {
        let c = self.ctx();
        let parametros = D2D1_LAYER_PARAMETERS1 {
            contentBounds: D2D_RECT_F {
                left: -1.0e7,
                top: -1.0e7,
                right: 1.0e7,
                bottom: 1.0e7,
            },
            geometricMask: std::mem::ManuallyDrop::new(g.0.cast().ok()),
            maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            maskTransform: matriz(m),
            opacity: 1.0,
            opacityBrush: std::mem::ManuallyDrop::new(None),
            layerOptions: D2D1_LAYER_OPTIONS1_NONE,
        };
        // SAFETY: capa emparejada con el PopLayer de abajo, en el mismo
        // fotograma.
        unsafe { c.PushLayer(&parametros, None) };
        // La geometria viajaba en un ManuallyDrop: se suelta aqui para no
        // fugar su cuenta de referencias.
        drop(std::mem::ManuallyDrop::into_inner(parametros.geometricMask));
        pintar(self);
        // SAFETY: cierra el PushLayer de arriba.
        unsafe { c.PopLayer() };
    }

    /// Rellena `g` de `color`.
    pub fn rellenar_geometria(&self, g: &Geometria, color: Color) {
        if let Some(p) = self.motor.pincel(color) {
            // SAFETY: dentro del fotograma; geometria y pincel vivos.
            unsafe { self.ctx().FillGeometry(&g.0, &p, None) };
        }
    }

    /// Traza `g` de `color` con `grosor` (en sus unidades) y `estilo`.
    pub fn trazar_geometria(
        &self,
        g: &Geometria,
        color: Color,
        grosor: f32,
        estilo: &EstiloDeTrazo,
    ) {
        if let Some(p) = self.motor.pincel(color) {
            // SAFETY: dentro del fotograma; geometria, pincel y estilo vivos.
            unsafe {
                self.ctx()
                    .DrawGeometry(&g.0, &p, grosor.max(0.0), estilo.0.as_ref())
            };
        }
    }
}
