//! **El menu del clic derecho de un pin**: lo que en Windows es el menu
//! contextual del pin, para quien no se sabe los atajos. Es una ventanita
//! propia junto al raton (winit no tiene menus): se elige con el raton o
//! con las flechas e Intro, y se cierra al elegir, con Esc o al perder el
//! foco (clic fuera).

use crate::letra::Letra;
use crate::pixeles::{Lienzo, Rect, argb};

/// Lo que se puede pedir al pin desde el menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcion {
    Copiar,
    Guardar,
    TamanoReal,
    Acercar,
    Alejar,
    Cerrar,
}

impl Opcion {
    pub const TODAS: [Opcion; 6] = [
        Opcion::Copiar,
        Opcion::Guardar,
        Opcion::TamanoReal,
        Opcion::Acercar,
        Opcion::Alejar,
        Opcion::Cerrar,
    ];

    fn rotulo(self) -> &'static str {
        match self {
            Opcion::Copiar => "Copiar",
            Opcion::Guardar => "Guardar en la galería",
            Opcion::TamanoReal => "Tamaño real",
            Opcion::Acercar => "Acercar",
            Opcion::Alejar => "Alejar",
            Opcion::Cerrar => "Cerrar el pin",
        }
    }

    fn atajo(self) -> &'static str {
        match self {
            Opcion::Copiar => "Ctrl+C",
            Opcion::Guardar => "Ctrl+S",
            Opcion::TamanoReal => "1",
            Opcion::Acercar => "+",
            Opcion::Alejar => "−",
            Opcion::Cerrar => "Esc",
        }
    }

    /// Una raya encima: separa lo de la imagen, el zoom y cerrar.
    fn separada(self) -> bool {
        matches!(self, Opcion::TamanoReal | Opcion::Cerrar)
    }
}

const ALTO_FILA: i32 = 28;
const SEPARACION: i32 = 9;
const MARGEN: i32 = 6;
const TAM_LETRA: f32 = 14.0;

/// Lo que responde el menu a lo que pasa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Respuesta {
    Nada,
    Repintar,
    Elegida(Opcion),
    Cerrar,
}

pub struct Menu {
    /// La fila bajo el raton o la de las flechas.
    resaltada: Option<usize>,
}

impl Menu {
    pub fn nuevo() -> Menu {
        Menu { resaltada: None }
    }

    /// El rectangulo de cada opcion, de arriba abajo.
    fn filas(ancho: i32) -> Vec<(Rect, Opcion)> {
        let mut y = MARGEN;
        Opcion::TODAS
            .iter()
            .map(|&o| {
                if o.separada() {
                    y += SEPARACION;
                }
                let r = Rect::nuevo(MARGEN, y, ancho - 2 * MARGEN, ALTO_FILA);
                y += ALTO_FILA;
                (r, o)
            })
            .collect()
    }

    /// Lo que mide el menu (pixeles fisicos), con la letra que haya.
    pub fn tamano(letra: Option<&Letra>) -> (u32, u32) {
        let medir =
            |t: &str| letra.map_or(t.chars().count() as f32 * 8.0, |f| f.medir(t, TAM_LETRA));
        let ancho = Opcion::TODAS
            .iter()
            .map(|o| medir(o.rotulo()) + medir(o.atajo()) + 56.0)
            .fold(180.0f32, f32::max)
            .ceil() as i32;
        let separadores = Opcion::TODAS.iter().filter(|o| o.separada()).count() as i32;
        let alto = 2 * MARGEN + ALTO_FILA * Opcion::TODAS.len() as i32 + SEPARACION * separadores;
        (ancho as u32, alto as u32)
    }

    /// Donde abrirlo para que quepa en la pantalla `pantalla` con la
    /// esquina en el raton `(x, y)` (o a su izquierda / encima si no cabe).
    pub fn sitio(raton: (i32, i32), tam: (u32, u32), pantalla: Rect) -> (i32, i32) {
        let (w, h) = (tam.0 as i32, tam.1 as i32);
        let x = if raton.0 + w <= pantalla.derecha() {
            raton.0
        } else {
            raton.0 - w
        };
        let y = if raton.1 + h <= pantalla.abajo() {
            raton.1
        } else {
            raton.1 - h
        };
        (
            x.clamp(pantalla.x, (pantalla.derecha() - w).max(pantalla.x)),
            y.clamp(pantalla.y, (pantalla.abajo() - h).max(pantalla.y)),
        )
    }

    fn fila_en(&self, ancho: i32, p: (i32, i32)) -> Option<usize> {
        Self::filas(ancho).iter().position(|(r, _)| r.contiene(p))
    }

    pub fn raton_movido(&mut self, ancho: i32, p: (i32, i32)) -> Respuesta {
        let nueva = self.fila_en(ancho, p);
        if nueva == self.resaltada {
            return Respuesta::Nada;
        }
        self.resaltada = nueva;
        Respuesta::Repintar
    }

    /// Soltar el boton (izquierdo o derecho) sobre una opcion la elige.
    pub fn soltar(&mut self, ancho: i32, p: (i32, i32)) -> Respuesta {
        match self.fila_en(ancho, p) {
            Some(i) => Respuesta::Elegida(Opcion::TODAS[i]),
            None => Respuesta::Nada,
        }
    }

    pub fn flecha(&mut self, abajo: bool) -> Respuesta {
        let n = Opcion::TODAS.len();
        self.resaltada = Some(match (self.resaltada, abajo) {
            (None, true) => 0,
            (None, false) => n - 1,
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
        });
        Respuesta::Repintar
    }

    pub fn intro(&self) -> Respuesta {
        match self.resaltada {
            Some(i) => Respuesta::Elegida(Opcion::TODAS[i]),
            None => Respuesta::Nada,
        }
    }

    pub fn pintar(&self, l: &mut Lienzo, letra: Option<&Letra>) {
        let fondo = argb(255, 32, 33, 36);
        let texto = argb(255, 235, 235, 238);
        let tenue = argb(255, 150, 152, 158);
        let azul = argb(255, 10, 132, 255);
        l.llenar(argb(255, 70, 72, 78));
        let todo = l.rect();
        l.rellenar(Rect::nuevo(1, 1, todo.ancho - 2, todo.alto - 2), fondo);
        for (i, (r, o)) in Self::filas(todo.ancho).into_iter().enumerate() {
            if o.separada() {
                l.rellenar(
                    Rect::nuevo(r.x + 4, r.y - SEPARACION / 2 - 1, r.ancho - 8, 1),
                    argb(255, 70, 72, 78),
                );
            }
            if self.resaltada == Some(i) {
                l.rellenar_redondeado(r, 5, azul);
            }
            if let Some(f) = letra {
                let base = r.y as f32 + (ALTO_FILA as f32 - TAM_LETRA) / 2.0 + f.ascenso(TAM_LETRA);
                f.pintar(l, o.rotulo(), (r.x + 10) as f32, base, TAM_LETRA, texto);
                let w = f.medir(o.atajo(), TAM_LETRA);
                let color = if self.resaltada == Some(i) {
                    texto
                } else {
                    tenue
                };
                f.pintar(
                    l,
                    o.atajo(),
                    r.derecha() as f32 - 10.0 - w,
                    base,
                    TAM_LETRA,
                    color,
                );
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_elige_con_el_raton() {
        let (w, _) = Menu::tamano(None);
        let mut m = Menu::nuevo();
        let filas = Menu::filas(w as i32);
        let (r, o) = filas[1];
        let centro = (r.x + r.ancho / 2, r.y + r.alto / 2);
        assert_eq!(m.raton_movido(w as i32, centro), Respuesta::Repintar);
        assert_eq!(m.raton_movido(w as i32, centro), Respuesta::Nada);
        assert_eq!(m.soltar(w as i32, centro), Respuesta::Elegida(o));
        assert_eq!(o, Opcion::Guardar);
        // Caso negativo: soltar en el borde (fuera de las filas) no elige.
        assert_eq!(m.soltar(w as i32, (1, 1)), Respuesta::Nada);
    }

    #[test]
    fn se_elige_con_el_teclado_y_da_la_vuelta() {
        let mut m = Menu::nuevo();
        assert_eq!(m.intro(), Respuesta::Nada);
        m.flecha(false);
        assert_eq!(m.intro(), Respuesta::Elegida(Opcion::Cerrar));
        m.flecha(true);
        assert_eq!(m.intro(), Respuesta::Elegida(Opcion::Copiar));
    }

    #[test]
    fn las_filas_no_se_pisan_y_caben() {
        let (w, h) = Menu::tamano(None);
        let filas = Menu::filas(w as i32);
        for par in filas.windows(2) {
            assert!(par[0].0.abajo() <= par[1].0.y);
        }
        assert!(filas.last().unwrap().0.abajo() <= h as i32 - MARGEN);
    }

    #[test]
    fn el_menu_no_se_sale_de_la_pantalla() {
        let p = Rect::nuevo(0, 0, 1280, 800);
        assert_eq!(Menu::sitio((100, 100), (200, 250), p), (100, 100));
        // En la esquina de abajo a la derecha se abre hacia arriba e izquierda.
        assert_eq!(Menu::sitio((1270, 790), (200, 250), p), (1070, 540));
        // Segundo monitor a la derecha.
        let p2 = Rect::nuevo(1280, 0, 1920, 1080);
        assert_eq!(Menu::sitio((1300, 10), (200, 250), p2), (1300, 10));
    }
}
