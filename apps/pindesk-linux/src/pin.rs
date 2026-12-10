//! **Un pin**: una imagen flotando encima de todo, sin marco. Se arrastra
//! con el izquierdo (lo mueve el propio escritorio, como en Windows
//! `HTCAPTION`), la rueda la agranda o la achica, doble clic o Esc la
//! cierran, Ctrl+C la copia y Ctrl+S la guarda en la galeria.
//!
//! La imagen escalada se calcula solo al cambiar de tamano y se guarda: un
//! repintado (taparla y destaparla) es una copia de filas.

use crate::pixeles::{Imagen, Lienzo, Rect, argb};

const AZUL: u32 = argb(255, 10, 132, 255);
pub const ZOOM_MIN: f32 = 0.1;
pub const ZOOM_MAX: f32 = 8.0;

#[derive(Debug, Clone, PartialEq)]
pub enum AccionPin {
    Nada,
    Repintar,
    /// Pedir a la ventana este tamano (pixeles fisicos).
    Redimensionar(u32, u32),
    Cerrar,
    Copiar,
    Guardar,
}

pub struct Pin {
    pub imagen: Imagen,
    zoom: f32,
    vista: Option<Imagen>,
    pub encima: bool,
}

impl Pin {
    /// Un pin a `zoom` (1.0 = pixel por pixel).
    pub fn nuevo(imagen: Imagen, zoom: f32) -> Pin {
        Pin {
            imagen,
            zoom: zoom.clamp(ZOOM_MIN, ZOOM_MAX),
            vista: None,
            encima: false,
        }
    }

    /// El zoom para que una imagen quepa en `max` (nunca mas de 1).
    pub fn zoom_para_caber(imagen: &Imagen, max: (u32, u32)) -> f32 {
        let zx = max.0 as f32 / imagen.ancho.max(1) as f32;
        let zy = max.1 as f32 / imagen.alto.max(1) as f32;
        zx.min(zy).min(1.0)
    }

    pub fn tamano(&self) -> (u32, u32) {
        (
            ((self.imagen.ancho as f32 * self.zoom).round() as u32).max(8),
            ((self.imagen.alto as f32 * self.zoom).round() as u32).max(8),
        )
    }

    /// Rueda: un paso arriba agranda un 10 %.
    pub fn rueda(&mut self, pasos: f32) -> AccionPin {
        let nuevo = (self.zoom * 1.1f32.powf(pasos)).clamp(ZOOM_MIN, ZOOM_MAX);
        if (nuevo - self.zoom).abs() < f32::EPSILON {
            return AccionPin::Nada;
        }
        self.zoom = nuevo;
        let (w, h) = self.tamano();
        AccionPin::Redimensionar(w, h)
    }

    pub fn tamano_real(&mut self) -> AccionPin {
        self.zoom = 1.0;
        let (w, h) = self.tamano();
        AccionPin::Redimensionar(w, h)
    }

    pub fn tecla(&mut self, letra: Option<char>, escape: bool, ctrl: bool) -> AccionPin {
        match (letra, escape, ctrl) {
            (_, true, _) => AccionPin::Cerrar,
            (Some('c'), _, true) => AccionPin::Copiar,
            (Some('s'), _, true) => AccionPin::Guardar,
            (Some('w'), _, true) => AccionPin::Cerrar,
            (Some('1'), _, _) => self.tamano_real(),
            (Some('+'), _, _) | (Some('='), _, _) => self.rueda(1.0),
            (Some('-'), _, _) => self.rueda(-1.0),
            _ => AccionPin::Nada,
        }
    }

    /// Pinta el pin en un bufer de `ancho`x`alto` (el de la ventana, que
    /// el escritorio puede haber dejado de otro tamano que el pedido).
    pub fn pintar(&mut self, l: &mut Lienzo) {
        let (w, h) = (l.ancho.max(1) as u32, l.alto.max(1) as u32);
        if self
            .vista
            .as_ref()
            .is_none_or(|v| (v.ancho, v.alto) != (w, h))
        {
            self.vista = Some(self.imagen.escalar(w, h));
        }
        let vista = self.vista.as_ref().expect("recien hecha");
        if vista.pixeles.iter().any(|p| p >> 24 != 255) {
            // Transparente: sobre un damero, como cualquier visor.
            for y in (0..l.alto).step_by(8) {
                for x in (0..l.ancho).step_by(8) {
                    let claro = ((x / 8) + (y / 8)) % 2 == 0;
                    let c = if claro {
                        argb(255, 250, 250, 250)
                    } else {
                        argb(255, 220, 220, 220)
                    };
                    l.rellenar(Rect::nuevo(x, y, 8, 8), c);
                }
            }
            l.componer(vista, (0, 0));
        } else {
            l.copiar(vista, vista.rect(), (0, 0));
        }
        let todo = l.rect();
        let dentro = Rect::nuevo(1, 1, todo.ancho - 2, todo.alto - 2);
        let color = if self.encima { AZUL } else { argb(90, 0, 0, 0) };
        l.borde(dentro, 1, color);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_rueda_agranda_y_tiene_tope() {
        let mut p = Pin::nuevo(Imagen::vacia(100, 50, 0xFF000000), 1.0);
        assert_eq!(p.rueda(1.0), AccionPin::Redimensionar(110, 55));
        for _ in 0..100 {
            p.rueda(1.0);
        }
        assert_eq!(p.tamano(), (800, 400));
        // Caso negativo: en el tope no se pide nada.
        assert_eq!(p.rueda(1.0), AccionPin::Nada);
        assert_eq!(
            p.tecla(Some('1'), false, false),
            AccionPin::Redimensionar(100, 50)
        );
    }

    #[test]
    fn una_captura_grande_cabe_en_la_pantalla() {
        let img = Imagen::vacia(4000, 1000, 0);
        let z = Pin::zoom_para_caber(&img, (2000, 2000));
        assert!((z - 0.5).abs() < 1e-6);
        assert_eq!(
            Pin::zoom_para_caber(&Imagen::vacia(10, 10, 0), (2000, 2000)),
            1.0
        );
    }

    #[test]
    fn teclas_del_pin() {
        let mut p = Pin::nuevo(Imagen::vacia(10, 10, 0), 1.0);
        assert_eq!(p.tecla(None, true, false), AccionPin::Cerrar);
        assert_eq!(p.tecla(Some('c'), false, true), AccionPin::Copiar);
        assert_eq!(p.tecla(Some('s'), false, true), AccionPin::Guardar);
        assert_eq!(p.tecla(Some('c'), false, false), AccionPin::Nada);
    }

    #[test]
    fn pinta_al_tamano_que_dio_el_escritorio() {
        let mut p = Pin::nuevo(Imagen::vacia(10, 10, 0xFF112233), 1.0);
        let mut px = vec![0u32; 20 * 20];
        let mut l = Lienzo {
            px: &mut px,
            ancho: 20,
            alto: 20,
        };
        p.pintar(&mut l);
        assert_eq!(px[10 * 20 + 10], 0xFF112233);
    }
}
