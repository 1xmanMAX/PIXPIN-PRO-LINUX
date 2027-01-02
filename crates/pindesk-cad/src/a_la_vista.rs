//! **Lo que se ve ahora en cada ventana de un plano o un modelo**
//! (2-ene-2027, `SujetaMarcas` del iPad 103): con que camara. Cada ventana lo
//! apunta al pintar; el puntero del agente clava asi sus marcas en un punto
//! del dibujo, y siguen en el aunque se mueva o se acerque la vista.

use std::collections::HashMap;
use std::sync::Mutex;

use crate::camara::Camara;
use crate::orbita::{Orbita, punto};

/// La vista de una ventana de `w` x `h`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Vista {
    /// Un plano y la caja de su dibujo (coordenadas de la camara).
    Plano {
        camara: Camara,
        w: u32,
        h: u32,
        caja: [f32; 4],
    },
    Modelo {
        camara: Orbita,
        w: u32,
        h: u32,
    },
}

static VISTAS: Mutex<Option<HashMap<isize, Vista>>> = Mutex::new(None);

/// Apunta la de la ventana `hwnd` (al pintar).
pub fn apuntar(hwnd: isize, v: Vista) {
    if let Ok(mut g) = VISTAS.lock() {
        g.get_or_insert_with(HashMap::new).insert(hwnd, v);
    }
}

/// Se cerro.
pub fn olvidar(hwnd: isize) {
    if let Ok(mut g) = VISTAS.lock()
        && let Some(m) = g.as_mut()
    {
        m.remove(&hwnd);
    }
}

/// La de `hwnd`, si es un plano o un modelo abierto.
pub fn de(hwnd: isize) -> Option<Vista> {
    VISTAS.lock().ok()?.as_ref()?.get(&hwnd).copied()
}

impl Vista {
    /// El punto de lo suyo bajo el pixel `(x, y)` de la ventana. En un modelo,
    /// a la distancia a la que mira la camara.
    pub fn mundo(&self, x: f64, y: f64) -> [f64; 3] {
        match self {
            Vista::Plano { camara, w, h, .. } => {
                let p = camara.plano(x, y, *w, *h);
                [p[0], p[1], 0.0]
            }
            Vista::Modelo { camara, w, h } => {
                let (o, r) = (camara.ojo(), camara.rayo(x, y, *w, *h));
                let k = camara.dist / punto(r, camara.adelante()).max(1e-6);
                [0, 1, 2].map(|i| o[i] + r[i] * k)
            }
        }
    }

    /// El pixel donde cae ahora un punto suyo; `None`, detras de la camara.
    pub fn pantalla(&self, p: [f64; 3]) -> Option<[f64; 2]> {
        match self {
            Vista::Plano { camara, w, h, .. } => Some(camara.pantalla([p[0], p[1]], *w, *h)),
            Vista::Modelo { camara, w, h } => {
                let (o, (r, u, f)) = (camara.ojo(), camara.ejes());
                let d = [0, 1, 2].map(|i| p[i] - o[i]);
                let z = punto(d, f);
                if z <= 1e-9 {
                    return None;
                }
                // Lo que mide un pixel a esa profundidad.
                let por_px = camara.por_pixel(*h) * z / camara.dist;
                Some([
                    *w as f64 / 2.0 + punto(d, r) / por_px,
                    *h as f64 / 2.0 - punto(d, u) / por_px,
                ])
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta_y_sigue_al_dibujo() {
        let plano = |centro, px| Vista::Plano {
            camara: Camara { centro, px },
            w: 800,
            h: 600,
            caja: [0.0; 4],
        };
        let v = plano([10.0, 20.0], 0.5);
        let p = v.mundo(100.0, 50.0);
        let q = v.pantalla(p).unwrap();
        assert!((q[0] - 100.0).abs() < 1e-6 && (q[1] - 50.0).abs() < 1e-6);
        // Se corre 50 unidades (100 pixeles) a la derecha: va a la izquierda.
        let q = plano([60.0, 20.0], 0.5).pantalla(p).unwrap();
        assert!((q[0] - 0.0).abs() < 1e-6);

        let m = |rumbo, dist| Vista::Modelo {
            camara: Orbita {
                objetivo: [1.0, 2.0, 3.0],
                rumbo,
                altura: 0.5,
                dist,
            },
            w: 800,
            h: 600,
        };
        let v = m(0.3, 40.0);
        for (x, y) in [(400.0, 300.0), (120.0, 77.0), (790.0, 590.0)] {
            let q = v.pantalla(v.mundo(x, y)).unwrap();
            assert!((q[0] - x).abs() < 1e-6 && (q[1] - y).abs() < 1e-6, "{q:?}");
        }
        // Mas cerca, se aparta del centro; por detras, no se ve.
        let p = v.mundo(500.0, 300.0);
        assert!(m(0.3, 20.0).pantalla(p).unwrap()[0] > 550.0);
        assert!(
            m(0.3 + std::f64::consts::PI, 1.0)
                .pantalla(v.mundo(400.0, 300.0))
                .is_some()
        );
        let Vista::Modelo { camara, .. } = v else {
            unreachable!()
        };
        let detras = [0, 1, 2].map(|i| camara.ojo()[i] - camara.adelante()[i]);
        assert!(v.pantalla(detras).is_none());
        apuntar(77, v);
        assert_eq!(de(77), Some(v));
        olvidar(77);
        assert!(de(77).is_none());
    }
}
