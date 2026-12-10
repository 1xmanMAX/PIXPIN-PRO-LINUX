//! **Elegir la zona**: la pantalla congelada a oscuras, la zona que se
//! arrastra en claro, su medida, la lupa con el color y la barra de
//! despues de elegir (Copiar, Pinear, Guardar), con las mismas teclas que en
//! Windows (`apps/pindesk/src/captura2`): Intro copia, Ctrl+P pinea, Ctrl+S
//! guarda, P toma la pantalla entera, R repite la ultima zona, C copia el
//! color y Esc sale.
//!
//! La logica (que hace cada clic y cada tecla) es pura y se prueba sin
//! pantalla; `pintar` solo copia filas ya preparadas.

use crate::letra::Letra;
use crate::pixeles::{Imagen, Lienzo, Rect, argb};

const AZUL: u32 = argb(255, 10, 132, 255);
const BLANCO: u32 = argb(255, 255, 255, 255);
const FONDO_BARRA: u32 = argb(235, 28, 28, 30);
const FONDO_BOTON: u32 = argb(255, 58, 58, 60);
const ALTO_BARRA: i32 = 36;
const TAM_LETRA: f32 = 14.0;
/// Por debajo de esto un arrastre se toma por un clic.
const MINIMO: i32 = 4;

/// Lo que puede pedir la barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boton {
    Copiar,
    Pinear,
    AlChat,
    Guardar,
    Cancelar,
}

impl Boton {
    const TODOS: [Boton; 5] = [
        Boton::Copiar,
        Boton::Pinear,
        Boton::AlChat,
        Boton::Guardar,
        Boton::Cancelar,
    ];

    fn rotulo(self) -> &'static str {
        match self {
            Boton::Copiar => "Copiar  ⏎",
            Boton::Pinear => "Pinear  Ctrl P",
            Boton::AlChat => "Al chat  Ctrl M",
            Boton::Guardar => "Guardar  Ctrl S",
            Boton::Cancelar => "×  Esc",
        }
    }
}

/// Las teclas que entiende la seleccion (ya traducidas desde `winit`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tecla {
    Escape,
    Intro,
    Letra(char),
    Flecha(i32, i32),
}

/// Lo que la app tiene que hacer despues de un evento.
#[derive(Debug, Clone, PartialEq)]
pub enum Accion {
    Nada,
    Repintar,
    Cancelar,
    /// Copiar la imagen de la zona.
    Copiar(Imagen),
    /// Dejarla flotando; con la zona en pixeles de la ventana, para poner
    /// el pin justo encima de donde estaba.
    Pinear(Imagen, Rect),
    Guardar(Imagen),
    /// Mandarla al chat («Mensajes guardados»), como en Windows.
    AlChat(Imagen),
    /// Copiar el color bajo el raton (`#RRGGBB`).
    CopiarColor(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arrastre {
    Nada,
    Nueva { desde: (i32, i32) },
    Mover { desde: (i32, i32), antes: Rect },
}

pub struct Seleccion {
    /// La parte de la pantalla congelada de este monitor, a tamano real.
    original: Imagen,
    /// La misma, ajustada a la ventana, en claro y velada.
    clara: Imagen,
    velada: Imagen,
    /// Donde cae `clara` dentro de la ventana y cuantos pixeles de
    /// `original` hay por pixel de ventana.
    origen: (i32, i32),
    escala: f32,
    ventana: (i32, i32),
    zona: Option<Rect>,
    arrastre: Arrastre,
    raton: (i32, i32),
    ultima: Option<Rect>,
    botones: Vec<(Rect, Boton)>,
}

impl Seleccion {
    /// `original` es lo de este monitor; `ventana`, el tamano de la ventana
    /// a pantalla completa en pixeles fisicos; `ultima`, la zona de la vez
    /// anterior (para `R`).
    pub fn nueva(original: Imagen, ventana: (u32, u32), ultima: Option<Rect>) -> Seleccion {
        let (vw, vh) = (ventana.0.max(1), ventana.1.max(1));
        let escala = (original.ancho as f32 / vw as f32)
            .max(original.alto as f32 / vh as f32)
            .max(f32::MIN_POSITIVE);
        let (w, h) = (
            ((original.ancho as f32 / escala).round() as u32).clamp(1, vw),
            ((original.alto as f32 / escala).round() as u32).clamp(1, vh),
        );
        let clara = original.escalar(w, h);
        let velada = clara.velada(argb(255, 0, 0, 0), 110);
        Seleccion {
            original,
            origen: (((vw - w) / 2) as i32, ((vh - h) / 2) as i32),
            escala,
            clara,
            velada,
            ventana: (vw as i32, vh as i32),
            zona: None,
            arrastre: Arrastre::Nada,
            raton: (-1, -1),
            ultima,
            botones: Vec::new(),
        }
    }

    /// Para que tamano de ventana se preparo.
    pub fn tamano_de_ventana(&self) -> (i32, i32) {
        self.ventana
    }

    /// La zona elegida, en pixeles de la ventana.
    pub fn zona(&self) -> Option<Rect> {
        self.zona
    }

    fn area(&self) -> Rect {
        Rect::nuevo(
            self.origen.0,
            self.origen.1,
            self.clara.ancho as i32,
            self.clara.alto as i32,
        )
    }

    /// De pixeles de ventana a pixeles de la imagen original.
    fn a_original(&self, r: Rect) -> Rect {
        let x0 = ((r.x - self.origen.0) as f32 * self.escala).round() as i32;
        let y0 = ((r.y - self.origen.1) as f32 * self.escala).round() as i32;
        let x1 = ((r.derecha() - self.origen.0) as f32 * self.escala).round() as i32;
        let y1 = ((r.abajo() - self.origen.1) as f32 * self.escala).round() as i32;
        Rect::nuevo(x0, y0, x1 - x0, y1 - y0).cortar(&self.original.rect())
    }

    /// La imagen de la zona (o de la pantalla entera si no hay zona).
    fn recorte(&self) -> Imagen {
        match self.zona {
            Some(z) => self.original.recortar(self.a_original(z)),
            None => self.original.clone(),
        }
    }

    fn hacer(&self, b: Boton) -> Accion {
        match b {
            Boton::Copiar => Accion::Copiar(self.recorte()),
            Boton::Pinear => Accion::Pinear(self.recorte(), self.zona.unwrap_or(self.area())),
            Boton::Guardar => Accion::Guardar(self.recorte()),
            Boton::AlChat => Accion::AlChat(self.recorte()),
            Boton::Cancelar => Accion::Cancelar,
        }
    }

    fn color_bajo_el_raton(&self) -> Option<u32> {
        let (x, y) = self.raton;
        let p = self.a_original(Rect::nuevo(x, y, 1, 1));
        (!p.vacio()).then(|| self.original.en(p.x as u32, p.y as u32))
    }

    pub fn raton_movido(&mut self, p: (i32, i32)) -> Accion {
        self.raton = p;
        let dentro = self.area();
        let pegado = (
            p.0.clamp(dentro.x, dentro.derecha()),
            p.1.clamp(dentro.y, dentro.abajo()),
        );
        match self.arrastre {
            Arrastre::Nada => {}
            Arrastre::Nueva { desde } => self.zona = Some(Rect::entre(desde, pegado)),
            Arrastre::Mover { desde, antes } => {
                let x = (antes.x + p.0 - desde.0).clamp(dentro.x, dentro.derecha() - antes.ancho);
                let y = (antes.y + p.1 - desde.1).clamp(dentro.y, dentro.abajo() - antes.alto);
                self.zona = Some(Rect { x, y, ..antes });
            }
        }
        Accion::Repintar
    }

    /// Boton izquierdo pulsado (`true`) o soltado (`false`).
    pub fn boton_izquierdo(&mut self, pulsado: bool) -> Accion {
        let p = self.raton;
        if pulsado {
            if let Some(&(_, b)) = self.botones.iter().find(|(r, _)| r.contiene(p)) {
                return self.hacer(b);
            }
            self.arrastre = match self.zona {
                Some(z) if z.contiene(p) => Arrastre::Mover { desde: p, antes: z },
                _ => {
                    self.zona = None;
                    Arrastre::Nueva { desde: p }
                }
            };
            return Accion::Repintar;
        }
        let era_nueva = matches!(self.arrastre, Arrastre::Nueva { .. });
        self.arrastre = Arrastre::Nada;
        if era_nueva
            && self
                .zona
                .is_some_and(|z| z.ancho < MINIMO || z.alto < MINIMO)
        {
            self.zona = None;
        }
        Accion::Repintar
    }

    /// Boton derecho: quita la zona; sin zona, sale.
    pub fn boton_derecho(&mut self) -> Accion {
        if self.zona.take().is_some() {
            self.arrastre = Arrastre::Nada;
            Accion::Repintar
        } else {
            Accion::Cancelar
        }
    }

    pub fn tecla(&mut self, t: Tecla, ctrl: bool, mayus: bool) -> Accion {
        match (t, ctrl) {
            (Tecla::Escape, _) => Accion::Cancelar,
            (Tecla::Intro, _) | (Tecla::Letra('c'), true) => self.hacer(Boton::Copiar),
            (Tecla::Letra('p'), true) => self.hacer(Boton::Pinear),
            (Tecla::Letra('s'), true) => self.hacer(Boton::Guardar),
            (Tecla::Letra('m'), true) => self.hacer(Boton::AlChat),
            (Tecla::Letra('a'), true) | (Tecla::Letra('p'), false) => {
                self.zona = Some(self.area());
                Accion::Repintar
            }
            (Tecla::Letra('r'), false) => match self.ultima {
                Some(u) => {
                    let z = u.cortar(&self.area());
                    self.zona = (!z.vacio()).then_some(z);
                    Accion::Repintar
                }
                None => Accion::Nada,
            },
            (Tecla::Letra('c'), false) => match self.color_bajo_el_raton() {
                Some(c) => Accion::CopiarColor(format!("#{:06X}", c & 0x00FF_FFFF)),
                None => Accion::Nada,
            },
            (Tecla::Flecha(dx, dy), _) => match self.zona {
                Some(z) => {
                    let paso = if mayus { 10 } else { 1 };
                    let a = self.area();
                    self.zona = Some(Rect {
                        x: (z.x + dx * paso).clamp(a.x, a.derecha() - z.ancho),
                        y: (z.y + dy * paso).clamp(a.y, a.abajo() - z.alto),
                        ..z
                    });
                    Accion::Repintar
                }
                None => Accion::Nada,
            },
            _ => Accion::Nada,
        }
    }

    /// Coloca la barra debajo de la zona (o encima si no cabe, o dentro).
    fn colocar_barra(&mut self, medir: &dyn Fn(&str) -> f32) {
        self.botones.clear();
        let Some(z) = self.zona else { return };
        if self.arrastre != Arrastre::Nada {
            return;
        }
        let anchos: Vec<i32> = Boton::TODOS
            .iter()
            .map(|b| medir(b.rotulo()).ceil() as i32 + 24)
            .collect();
        let total: i32 = anchos.iter().sum::<i32>() + 4 * (anchos.len() as i32 + 1);
        let x = (z.derecha() - total).clamp(0, (self.ventana.0 - total).max(0));
        let y = if z.abajo() + 8 + ALTO_BARRA <= self.ventana.1 {
            z.abajo() + 8
        } else if z.y - 8 - ALTO_BARRA >= 0 {
            z.y - 8 - ALTO_BARRA
        } else {
            z.abajo() - ALTO_BARRA - 8
        };
        let mut cx = x + 4;
        for (b, w) in Boton::TODOS.iter().zip(anchos) {
            self.botones
                .push((Rect::nuevo(cx, y + 4, w, ALTO_BARRA - 8), *b));
            cx += w + 4;
        }
    }

    /// Pinta el fotograma entero.
    pub fn pintar(&mut self, l: &mut Lienzo, letra: Option<&Letra>) {
        let medir =
            |t: &str| letra.map_or(t.chars().count() as f32 * 8.0, |f| f.medir(t, TAM_LETRA));
        self.colocar_barra(&medir);
        l.llenar(argb(255, 0, 0, 0));
        let area = self.area();
        l.copiar(&self.velada, self.velada.rect(), (area.x, area.y));

        let texto = |l: &mut Lienzo, t: &str, x: i32, y: i32, color: u32| {
            if let Some(f) = letra {
                let base = y as f32 + f.ascenso(TAM_LETRA);
                f.pintar(l, t, x as f32, base, TAM_LETRA, color);
            }
        };

        match self.zona {
            Some(z) => {
                let fuente = Rect::nuevo(z.x - area.x, z.y - area.y, z.ancho, z.alto);
                l.copiar(&self.clara, fuente, (z.x, z.y));
                l.borde(z, 2, AZUL);
                // La medida en pixeles de verdad, encima de la zona.
                let real = self.a_original(z);
                let medida = format!("{} × {}", real.ancho, real.alto);
                let w = medir(&medida) as i32 + 16;
                let y = if z.y >= 30 { z.y - 28 } else { z.y + 4 };
                let caja = Rect::nuevo(z.x, y, w, 24);
                l.rellenar_redondeado(caja, 6, FONDO_BARRA);
                texto(l, &medida, caja.x + 8, caja.y + 4, BLANCO);

                if let (Some(primero), Some(ultimo)) = (self.botones.first(), self.botones.last()) {
                    let barra = Rect::nuevo(
                        primero.0.x - 4,
                        primero.0.y - 4,
                        ultimo.0.derecha() - primero.0.x + 8,
                        ALTO_BARRA,
                    );
                    l.rellenar_redondeado(barra, 10, FONDO_BARRA);
                    for &(r, b) in &self.botones {
                        let sobre = r.contiene(self.raton);
                        let fondo = match (b, sobre) {
                            (Boton::Copiar, false) => AZUL,
                            (Boton::Copiar, true) => argb(255, 64, 160, 255),
                            (_, true) => argb(255, 84, 84, 88),
                            _ => FONDO_BOTON,
                        };
                        l.rellenar_redondeado(r, 7, fondo);
                        let tw = medir(b.rotulo()) as i32;
                        texto(l, b.rotulo(), r.x + (r.ancho - tw) / 2, r.y + 6, BLANCO);
                    }
                }
            }
            None => {
                let aviso = "Arrastra para elegir una zona   ·   P pantalla entera   ·   R la de antes   ·   C copia el color   ·   Esc sale";
                let w = medir(aviso) as i32 + 32;
                let caja = Rect::nuevo((self.ventana.0 - w) / 2, 24, w, 34);
                l.rellenar_redondeado(caja, 12, FONDO_BARRA);
                texto(l, aviso, caja.x + 16, caja.y + 9, BLANCO);
            }
        }
        if !matches!(self.arrastre, Arrastre::Mover { .. }) {
            self.pintar_lupa(l, letra);
        }
    }

    /// La lupa junto al raton: 11×11 pixeles a 10 aumentos y el color.
    fn pintar_lupa(&self, l: &mut Lienzo, letra: Option<&Letra>) {
        const LADO: i32 = 11;
        const AUMENTO: i32 = 10;
        let Some(color) = self.color_bajo_el_raton() else {
            return;
        };
        let tam = LADO * AUMENTO;
        let (mx, my) = self.raton;
        let mut x = mx + 24;
        let mut y = my + 24;
        if x + tam > self.ventana.0 {
            x = mx - 24 - tam;
        }
        if y + tam + 30 > self.ventana.1 {
            y = my - 24 - tam - 30;
        }
        let centro = self.a_original(Rect::nuevo(mx, my, 1, 1));
        for j in 0..LADO {
            for i in 0..LADO {
                let (ox, oy) = (centro.x + i - LADO / 2, centro.y + j - LADO / 2);
                let c = if ox >= 0
                    && oy >= 0
                    && ox < self.original.ancho as i32
                    && oy < self.original.alto as i32
                {
                    self.original.en(ox as u32, oy as u32) | 0xFF00_0000
                } else {
                    argb(255, 0, 0, 0)
                };
                l.rellenar(
                    Rect::nuevo(x + i * AUMENTO, y + j * AUMENTO, AUMENTO, AUMENTO),
                    c,
                );
            }
        }
        let medio = Rect::nuevo(
            x + (LADO / 2) * AUMENTO,
            y + (LADO / 2) * AUMENTO,
            AUMENTO,
            AUMENTO,
        );
        l.borde(medio, 1, BLANCO);
        l.borde(Rect::nuevo(x, y, tam, tam), 2, BLANCO);
        let hex = format!("#{:06X}", color & 0x00FF_FFFF);
        let caja = Rect::nuevo(x - 2, y + tam + 2, tam + 4, 26);
        l.rellenar(caja, FONDO_BARRA);
        l.rellenar(
            Rect::nuevo(caja.x + 6, caja.y + 6, 14, 14),
            color | 0xFF00_0000,
        );
        if let Some(f) = letra {
            f.pintar(
                l,
                &hex,
                (caja.x + 26) as f32,
                caja.y as f32 + 6.0 + f.ascenso(13.0),
                13.0,
                BLANCO,
            );
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pantalla() -> Imagen {
        let mut img = Imagen::vacia(200, 100, argb(255, 255, 255, 255));
        img.pixeles[10 * 200 + 20] = argb(255, 0x12, 0x34, 0x56);
        img
    }

    fn arrastrar(s: &mut Seleccion, a: (i32, i32), b: (i32, i32)) {
        s.raton_movido(a);
        s.boton_izquierdo(true);
        s.raton_movido(b);
        s.boton_izquierdo(false);
    }

    #[test]
    fn arrastrar_elige_y_copiar_da_ese_trozo() {
        let mut s = Seleccion::nueva(pantalla(), (200, 100), None);
        arrastrar(&mut s, (50, 40), (10, 5));
        assert_eq!(s.zona(), Some(Rect::nuevo(10, 5, 40, 35)));
        match s.tecla(Tecla::Intro, false, false) {
            Accion::Copiar(img) => {
                assert_eq!((img.ancho, img.alto), (40, 35));
                assert_eq!(img.en(10, 5), argb(255, 0x12, 0x34, 0x56));
            }
            otra => panic!("{otra:?}"),
        }
    }

    #[test]
    fn un_clic_no_es_una_zona_y_sin_zona_se_copia_todo() {
        let mut s = Seleccion::nueva(pantalla(), (200, 100), None);
        arrastrar(&mut s, (50, 40), (52, 41));
        assert_eq!(s.zona(), None);
        match s.tecla(Tecla::Letra('c'), true, false) {
            Accion::Copiar(img) => assert_eq!((img.ancho, img.alto), (200, 100)),
            otra => panic!("{otra:?}"),
        }
    }

    #[test]
    fn la_zona_se_mueve_sin_salirse() {
        let mut s = Seleccion::nueva(pantalla(), (200, 100), None);
        arrastrar(&mut s, (10, 10), (60, 60));
        arrastrar(&mut s, (30, 30), (500, 500));
        assert_eq!(s.zona(), Some(Rect::nuevo(150, 50, 50, 50)));
        s.tecla(Tecla::Flecha(-1, 0), false, true);
        assert_eq!(s.zona().unwrap().x, 140);
    }

    #[test]
    fn en_una_ventana_mas_pequena_se_recorta_a_tamano_real() {
        // Pantalla de 200×100 en una ventana de 100×50 (escala 2).
        let mut s = Seleccion::nueva(pantalla(), (100, 50), None);
        arrastrar(&mut s, (5, 2), (25, 22));
        match s.tecla(Tecla::Letra('s'), true, false) {
            Accion::Guardar(img) => {
                assert_eq!((img.ancho, img.alto), (40, 40));
                assert_eq!(img.en(10, 6), argb(255, 0x12, 0x34, 0x56));
            }
            otra => panic!("{otra:?}"),
        }
    }

    #[test]
    fn teclas_de_la_captura() {
        let mut s = Seleccion::nueva(pantalla(), (200, 100), Some(Rect::nuevo(1, 2, 3, 4)));
        assert_eq!(s.tecla(Tecla::Letra('r'), false, false), Accion::Repintar);
        assert_eq!(s.zona(), Some(Rect::nuevo(1, 2, 3, 4)));
        s.tecla(Tecla::Letra('p'), false, false);
        assert_eq!(s.zona(), Some(Rect::nuevo(0, 0, 200, 100)));
        s.raton_movido((20, 10));
        assert_eq!(
            s.tecla(Tecla::Letra('c'), false, false),
            Accion::CopiarColor("#123456".into())
        );
        assert!(matches!(
            s.tecla(Tecla::Letra('p'), true, false),
            Accion::Pinear(_, r) if r == Rect::nuevo(0, 0, 200, 100)
        ));
        assert_eq!(s.tecla(Tecla::Escape, false, false), Accion::Cancelar);
        // Caso negativo: R sin zona de antes no hace nada.
        let mut t = Seleccion::nueva(pantalla(), (200, 100), None);
        assert_eq!(t.tecla(Tecla::Letra('r'), false, false), Accion::Nada);
    }

    #[test]
    fn el_derecho_quita_la_zona_y_luego_sale() {
        let mut s = Seleccion::nueva(pantalla(), (200, 100), None);
        arrastrar(&mut s, (10, 10), (60, 60));
        assert_eq!(s.boton_derecho(), Accion::Repintar);
        assert_eq!(s.zona(), None);
        assert_eq!(s.boton_derecho(), Accion::Cancelar);
    }

    #[test]
    fn la_barra_se_pulsa_con_el_raton() {
        let mut s = Seleccion::nueva(pantalla(), (400, 300), None);
        arrastrar(&mut s, (10, 10), (100, 100));
        let mut px = vec![0u32; 400 * 300];
        let mut l = Lienzo {
            px: &mut px,
            ancho: 400,
            alto: 300,
        };
        s.pintar(&mut l, None);
        let (r, b) = s.botones[1];
        assert_eq!(b, Boton::Pinear);
        s.raton_movido((r.x + 2, r.y + 2));
        assert!(matches!(s.boton_izquierdo(true), Accion::Pinear(..)));
    }
}
