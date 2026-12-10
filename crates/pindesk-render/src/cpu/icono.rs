//! Los iconos SVG y los recortes con figura, en el pintor de CPU: lo mismo
//! que la parte de Direct2D de `icono.rs`.

use std::cell::RefCell;
use std::collections::HashMap;

use tiny_skia::{LineCap, LineJoin, Path, PathBuilder, Stroke, Transform};

use crate::icono::{Icono, Pintura, encaje};
use crate::lienzo::{Pintor, RectF};
use crate::motor::Color;
use crate::trayecto_svg::{Tramo, analizar};

thread_local! {
    /// Los trazados de los iconos, por la direccion de su texto estatico.
    static TRAZADOS: RefCell<HashMap<usize, Option<Path>>> = RefCell::new(HashMap::new());
}

fn trazado(d: &'static str) -> Option<Path> {
    let clave = d.as_ptr() as usize ^ d.len().rotate_left(48);
    if let Some(t) = TRAZADOS.with(|t| t.borrow().get(&clave).cloned()) {
        return t;
    }
    let t = analizar(d).ok().and_then(|tramos| {
        let mut pb = PathBuilder::new();
        for t in tramos {
            match t {
                Tramo::Mover((x, y)) => pb.move_to(x, y),
                Tramo::Linea((x, y)) => pb.line_to(x, y),
                Tramo::Cubica { c1, c2, fin } => pb.cubic_to(c1.0, c1.1, c2.0, c2.1, fin.0, fin.1),
                Tramo::Cerrar => pb.close(),
            }
        }
        pb.finish()
    });
    TRAZADOS.with(|m| m.borrow_mut().insert(clave, t.clone()));
    t
}

impl Pintor<'_> {
    /// Pinta `icono` encajado en `caja` con `color` como `currentColor`.
    pub fn icono(&self, icono: &Icono, caja: RectF, color: Color) {
        self.icono_con(icono, caja, color, false);
    }

    /// Como [`Pintor::icono`] pero reflejado de izquierda a derecha.
    pub fn icono_volteado(&self, icono: &Icono, caja: RectF, color: Color) {
        self.icono_con(icono, caja, color, true);
    }

    fn icono_con(&self, icono: &Icono, caja: RectF, color: Color, volteado: bool) {
        let (escala, dx, dy) = encaje(icono.vista, caja);
        let mut base = self.transformada();
        if volteado {
            base = base.pre_concat(Transform::from_row(
                -1.0,
                0.0,
                0.0,
                1.0,
                2.0 * caja.x + caja.ancho,
                0.0,
            ));
        }
        let a_caja = base.pre_concat(Transform::from_row(escala, 0.0, 0.0, escala, dx, dy));
        for t in icono.trazos {
            let Some(camino) = trazado(t.d) else {
                continue;
            };
            let tr = match t.matriz {
                Some([a, b, c, d, e, f]) => {
                    a_caja.pre_concat(Transform::from_row(a, b, c, d, e, f))
                }
                None => a_caja,
            };
            let con_mascara = t
                .mascara
                .and_then(trazado)
                .is_some_and(|m| self.apilar_camino(&m, tr));
            let tinte = |p: Pintura| -> Option<Color> {
                let base = match p {
                    Pintura::Nada => return None,
                    Pintura::Actual => color,
                    Pintura::Blanco => Color::BLANCO,
                };
                Some(Color {
                    a: base.a * t.opacidad,
                    ..base
                })
            };
            if let Some(c) = tinte(t.relleno) {
                self.llenar_camino(&camino, c, t.par_impar, tr);
            }
            if t.grosor > 0.0 {
                if let Some(c) = tinte(t.trazo) {
                    let trazo = Stroke {
                        width: t.grosor,
                        line_cap: if t.extremo_redondo {
                            LineCap::Round
                        } else {
                            LineCap::Butt
                        },
                        line_join: if t.union_redonda {
                            LineJoin::Round
                        } else {
                            LineJoin::Miter
                        },
                        ..Stroke::default()
                    };
                    self.trazar_camino_con(&camino, c, &trazo, tr);
                }
            }
            if con_mascara {
                self.soltar_recorte();
            }
        }
    }

    /// Recorta lo que se pinte despues a un rectangulo de esquinas redondas,
    /// hasta [`Pintor::soltar_recorte_redondeado`].
    pub fn empujar_recorte_redondeado(&self, caja: RectF, radio: f32) -> bool {
        let Some(c) = Pintor::camino_redondeado(caja, radio) else {
            return false;
        };
        self.apilar_camino(&c, self.transformada())
    }

    /// Recorta lo que se pinte despues a un poligono.
    pub fn empujar_recorte_poligono(&self, vertices: &[(f32, f32)]) -> bool {
        if vertices.len() < 3 {
            return false;
        }
        let Some(c) = Pintor::camino_de(vertices, true) else {
            return false;
        };
        self.apilar_camino(&c, self.transformada())
    }

    /// Cierra el recorte de `empujar_recorte_redondeado` o `_poligono`.
    pub fn soltar_recorte_redondeado(&self) {
        self.soltar_recorte();
    }
}

#[cfg(test)]
mod pruebas {
    use crate::icono::{Icono, Pintura, TrazoIcono};
    use crate::lienzo::RectF;
    use crate::motor::{Color, MotorRender};

    const CUADRADO: Icono = Icono {
        vista: (0.0, 0.0, 10.0, 10.0),
        trazos: &[TrazoIcono {
            d: "M0 0H5V10H0Z",
            relleno: Pintura::Actual,
            trazo: Pintura::Nada,
            grosor: 0.0,
            extremo_redondo: false,
            union_redonda: false,
            opacidad: 1.0,
            par_impar: false,
            matriz: None,
            mascara: None,
        }],
    };

    #[test]
    fn el_icono_se_encaja_y_se_voltea() {
        let motor = MotorRender::nuevo().unwrap();
        let caja = RectF {
            x: 0.0,
            y: 0.0,
            ancho: 20.0,
            alto: 20.0,
        };
        for (volteado, lleno, vacio) in [(false, 3, 17), (true, 17, 3)] {
            let m = motor.mapa_de_dibujo(20, 20).unwrap();
            motor
                .dibujar(&m, |p| {
                    if volteado {
                        p.icono_volteado(&CUADRADO, caja, Color::NEGRO)
                    } else {
                        p.icono(&CUADRADO, caja, Color::NEGRO)
                    }
                })
                .unwrap();
            let v = m.a_rgba();
            let a = |x: usize| v[(10 * 20 + x) * 4 + 3];
            assert_eq!(a(lleno), 255, "volteado {volteado}");
            assert_eq!(a(vacio), 0, "volteado {volteado}");
        }
    }

    #[test]
    fn recorte_redondeado() {
        let motor = MotorRender::nuevo().unwrap();
        let m = motor.mapa_de_dibujo(20, 20).unwrap();
        motor
            .dibujar(&m, |p| {
                let caja = RectF {
                    x: 0.0,
                    y: 0.0,
                    ancho: 20.0,
                    alto: 20.0,
                };
                assert!(p.empujar_recorte_redondeado(caja, 10.0));
                p.rellenar(caja, Color::NEGRO);
                p.soltar_recorte_redondeado();
            })
            .unwrap();
        let v = m.a_rgba();
        assert_eq!(v[3], 0, "la esquina queda fuera");
        assert_eq!(v[(10 * 20 + 10) * 4 + 3], 255);
    }
}
