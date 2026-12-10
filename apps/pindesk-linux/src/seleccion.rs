//! **Elegir la zona y anotarla**: la pantalla congelada a oscuras, la zona
//! que se arrastra en claro y, ya elegida, las barras de `captura2` de
//! Windows:
//!
//! - **arriba**, la medida y las herramientas (mover la zona, lapiz,
//!   marcador, rectangulo, flecha, texto, ocultar y borrador; teclas 1-8),
//!   y deshacer y rehacer (Ctrl+Z, Ctrl+Y);
//! - **al lado**, el color y el grosor del trazo;
//! - **abajo**, Copiar (Intro), Pinear (Ctrl+P), Al chat (Ctrl+M, con la
//!   lista de chats y un comentario), Guardar (Ctrl+S) y Descartar (Esc).
//!
//! Sin herramienta, como siempre: P toma la pantalla entera, R repite la
//! ultima zona, C copia el color bajo el raton. Tambien es el cuentagotas
//! del panel (`Seleccion::cuentagotas`): un clic copia el color y sale.
//!
//! El fondo (la pantalla velada, la zona en claro, la lupa) se pinta a
//! pixeles en `pintar`, que solo copia filas; lo de encima (lo dibujado y
//! las barras) con el `Pintor` de `pindesk-render`, en `pintar_encima`. La
//! logica es pura y se prueba sin pantalla.

use pindesk_render::icono::{Icono, material};
use pindesk_render::{Color, Pintor, RectF};

use crate::anotar::{self, Figura, Forma, Herramienta};
use crate::letra::Letra;
use crate::pixeles::{Imagen, Lienzo, Rect, argb};

const AZUL: u32 = argb(255, 10, 132, 255);
const BLANCO: u32 = argb(255, 255, 255, 255);
const FONDO_AVISO: u32 = argb(235, 28, 28, 30);
const TAM_LETRA: f32 = 14.0;
/// Por debajo de esto un arrastre se toma por un clic.
const MINIMO: i32 = 4;
/// Cuantos chats salen en la lista de «Al chat».
const CHATS_A_LA_VISTA: usize = 5;

/// Lo que se puede pulsar en las barras.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boton {
    Herramienta(Herramienta),
    Color(usize),
    Grosor(usize),
    Deshacer,
    Rehacer,
    Copiar,
    Pinear,
    AlChat,
    Guardar,
    Cancelar,
    /// Un chat de la lista (su sitio entre los que se ven).
    Chat(usize),
    BuscarChat,
    Comentario,
    Enviar,
}

impl Boton {
    fn pista(self) -> String {
        match self {
            Boton::Herramienta(h) => format!("{} ({})", h.nombre(), h.tecla()),
            Boton::Deshacer => "Deshacer (Ctrl+Z)".into(),
            Boton::Rehacer => "Rehacer (Ctrl+Y)".into(),
            Boton::Copiar => "Copiar (Intro)".into(),
            Boton::Pinear => "Pinear (Ctrl+P)".into(),
            Boton::AlChat => "Al chat (Ctrl+M)".into(),
            Boton::Guardar => "Guardar en Imágenes (Ctrl+S)".into(),
            Boton::Cancelar => "Descartar (Esc)".into(),
            _ => String::new(),
        }
    }
}

/// Las teclas que entiende la seleccion (ya traducidas desde `winit`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tecla {
    Escape,
    Intro,
    Borrar,
    Tab,
    /// Lo escrito, con sus mayusculas.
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
    /// Mandarla al chat `id`, con un comentario (puede ir vacio).
    AlChat(Imagen, String, String),
    /// Copiar el color bajo el raton (`#RRGGBB`).
    CopiarColor(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Arrastre {
    Nada,
    Nueva { desde: (i32, i32) },
    Mover { desde: (i32, i32), antes: Rect },
    Dibujar,
}

/// Un paso que se puede deshacer.
#[derive(Debug, Clone, PartialEq)]
enum Paso {
    Anadir(Figura),
    Quitar(usize, Figura),
}

/// La lista de chats de «Al chat».
#[derive(Debug, Clone, Default)]
struct Selector {
    buscado: String,
    comentario: String,
    en_comentario: bool,
    elegido: usize,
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
    /// Pixeles de la ventana por pixel logico (para las barras).
    e: f32,
    zona: Option<Rect>,
    arrastre: Arrastre,
    raton: (i32, i32),
    ultima: Option<Rect>,
    botones: Vec<(Rect, Boton)>,
    /// Lo que ocupan las barras, para no dibujar debajo.
    barras: Vec<Rect>,
    herramienta: Herramienta,
    color: usize,
    grosor: usize,
    figuras: Vec<Figura>,
    en_curso: Option<Figura>,
    hecho: Vec<Paso>,
    deshecho: Vec<Paso>,
    /// Los chats a donde mandar: `(id, nombre)`, el primero el de siempre.
    chats: Vec<(String, String)>,
    selector: Option<Selector>,
    /// Solo coger un color (el cuentagotas del panel).
    cuentagotas: bool,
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
            e: 1.0,
            zona: None,
            arrastre: Arrastre::Nada,
            raton: (-1, -1),
            ultima,
            botones: Vec::new(),
            barras: Vec::new(),
            herramienta: Herramienta::Zona,
            color: 1,
            grosor: 1,
            figuras: Vec::new(),
            en_curso: None,
            hecho: Vec::new(),
            deshecho: Vec::new(),
            chats: Vec::new(),
            selector: None,
            cuentagotas: false,
        }
    }

    /// Los chats para «Al chat».
    pub fn con_chats(mut self, chats: Vec<(String, String)>) -> Self {
        self.chats = chats;
        self
    }

    /// Pixeles de ventana por pixel logico.
    pub fn con_escala_ui(mut self, e: f32) -> Self {
        self.e = e.clamp(0.5, 4.0);
        self
    }

    /// El cuentagotas: un clic copia el color y sale.
    pub fn como_cuentagotas(mut self) -> Self {
        self.cuentagotas = true;
        self
    }

    /// Empezar con la pantalla entera elegida y el lapiz en la mano
    /// («Anotar la pantalla»), o con la zona de antes («la ultima zona»).
    pub fn empezando(mut self, como: Empezar) -> Self {
        match como {
            Empezar::Anotar => {
                self.zona = Some(self.area());
                self.herramienta = Herramienta::Lapiz;
            }
            Empezar::UltimaZona => {
                if let Some(u) = self.ultima {
                    let z = u.cortar(&self.area());
                    self.zona = (!z.vacio()).then_some(z);
                }
            }
        }
        self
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

    /// La imagen de la zona (o de la pantalla entera si no hay zona), con
    /// lo dibujado encima.
    fn recorte(&mut self) -> Imagen {
        self.terminar_texto();
        let z = self.zona.unwrap_or(self.area());
        let crudo = self.original.recortar(self.a_original(z));
        if self.figuras.is_empty() {
            return crudo;
        }
        // Las figuras van respecto a la esquina de la zona; si la zona se
        // salia del area, el recorte empieza mas adentro.
        let dentro = z.cortar(&self.area());
        let (dx, dy) = ((z.x - dentro.x) as f32, (z.y - dentro.y) as f32);
        let figuras: Vec<Figura> = self
            .figuras
            .iter()
            .map(|f| desplazada(f, (dx, dy)))
            .collect();
        anotar::hornear(&crudo, &figuras, self.escala)
    }

    fn hacer(&mut self, b: Boton) -> Accion {
        match b {
            Boton::Copiar => Accion::Copiar(self.recorte()),
            Boton::Pinear => {
                let r = self.zona.unwrap_or(self.area());
                Accion::Pinear(self.recorte(), r)
            }
            Boton::Guardar => Accion::Guardar(self.recorte()),
            Boton::AlChat => {
                if self.chats.is_empty() {
                    return Accion::Nada;
                }
                self.terminar_texto();
                self.selector = match self.selector {
                    Some(_) => None,
                    None => Some(Selector::default()),
                };
                Accion::Repintar
            }
            Boton::Cancelar => Accion::Cancelar,
            Boton::Herramienta(h) => {
                self.terminar_texto();
                self.herramienta = h;
                self.selector = None;
                Accion::Repintar
            }
            Boton::Color(i) => {
                self.color = i.min(anotar::COLORES.len() - 1);
                Accion::Repintar
            }
            Boton::Grosor(i) => {
                self.grosor = i.min(anotar::GROSORES.len() - 1);
                Accion::Repintar
            }
            Boton::Deshacer => self.deshacer(),
            Boton::Rehacer => self.rehacer(),
            Boton::Chat(n) => self.enviar_al_chat(Some(n)),
            Boton::Enviar => self.enviar_al_chat(None),
            Boton::BuscarChat | Boton::Comentario => {
                if let Some(s) = &mut self.selector {
                    s.en_comentario = b == Boton::Comentario;
                }
                Accion::Repintar
            }
        }
    }

    /// Los chats que casan con lo buscado, a lo sumo cinco.
    fn chats_a_la_vista(&self) -> Vec<usize> {
        let q = self
            .selector
            .as_ref()
            .map(|s| crate::ui::sin_acentos(&s.buscado))
            .unwrap_or_default();
        (0..self.chats.len())
            .filter(|&i| q.is_empty() || crate::ui::sin_acentos(&self.chats[i].1).contains(&q))
            .take(CHATS_A_LA_VISTA)
            .collect()
    }

    fn enviar_al_chat(&mut self, n: Option<usize>) -> Accion {
        let Some(s) = &self.selector else {
            return Accion::Nada;
        };
        let k = n.unwrap_or(s.elegido);
        let comentario = s.comentario.trim().to_string();
        let Some(&i) = self.chats_a_la_vista().get(k) else {
            return Accion::Nada;
        };
        let id = self.chats[i].0.clone();
        Accion::AlChat(self.recorte(), id, comentario)
    }

    fn deshacer(&mut self) -> Accion {
        self.terminar_texto();
        match self.hecho.pop() {
            Some(Paso::Anadir(f)) => {
                self.figuras.pop();
                self.deshecho.push(Paso::Anadir(f));
            }
            Some(Paso::Quitar(i, f)) => {
                self.figuras.insert(i.min(self.figuras.len()), f.clone());
                self.deshecho.push(Paso::Quitar(i, f));
            }
            None => return Accion::Nada,
        }
        Accion::Repintar
    }

    fn rehacer(&mut self) -> Accion {
        match self.deshecho.pop() {
            Some(Paso::Anadir(f)) => {
                self.figuras.push(f.clone());
                self.hecho.push(Paso::Anadir(f));
            }
            Some(Paso::Quitar(i, f)) => {
                if i < self.figuras.len() {
                    self.figuras.remove(i);
                }
                self.hecho.push(Paso::Quitar(i, f));
            }
            None => return Accion::Nada,
        }
        Accion::Repintar
    }

    fn anadir(&mut self, f: Figura) {
        if f.sirve() {
            self.figuras.push(f.clone());
            self.hecho.push(Paso::Anadir(f));
            self.deshecho.clear();
        }
    }

    /// El texto que se estaba escribiendo pasa a ser una figura.
    fn terminar_texto(&mut self) {
        if let Some(f) = self.en_curso.take() {
            if matches!(f.forma, Forma::Texto(..)) {
                self.anadir(f);
            } else {
                self.en_curso = Some(f);
            }
        }
    }

    fn escribiendo(&self) -> bool {
        matches!(
            self.en_curso.as_ref().map(|f| &f.forma),
            Some(Forma::Texto(..))
        )
    }

    /// Un punto de la ventana, respecto a la esquina de la zona.
    fn en_la_zona(&self, p: (i32, i32)) -> (f32, f32) {
        let z = self.zona.unwrap_or(self.area());
        ((p.0 - z.x) as f32, (p.1 - z.y) as f32)
    }

    fn color_bajo_el_raton(&self) -> Option<u32> {
        let (x, y) = self.raton;
        let p = self.a_original(Rect::nuevo(x, y, 1, 1));
        (!p.vacio()).then(|| self.original.en(p.x as u32, p.y as u32))
    }

    fn hex_bajo_el_raton(&self) -> Option<String> {
        self.color_bajo_el_raton()
            .map(|c| format!("#{:06X}", c & 0x00FF_FFFF))
    }

    fn boton_en(&self, p: (i32, i32)) -> Option<Boton> {
        self.botones
            .iter()
            .rev()
            .find(|(r, _)| r.contiene(p))
            .map(|(_, b)| *b)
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
            Arrastre::Dibujar => {
                let q = self.en_la_zona(p);
                if let Some(f) = &mut self.en_curso {
                    f.seguir(q);
                }
            }
        }
        Accion::Repintar
    }

    /// Boton izquierdo pulsado (`true`) o soltado (`false`).
    pub fn boton_izquierdo(&mut self, pulsado: bool) -> Accion {
        let p = self.raton;
        if pulsado {
            if self.cuentagotas {
                return match self.hex_bajo_el_raton() {
                    Some(h) => Accion::CopiarColor(h),
                    None => Accion::Cancelar,
                };
            }
            self.colocar();
            if let Some(b) = self.boton_en(p) {
                return self.hacer(b);
            }
            if self.barras.iter().any(|r| r.contiene(p)) {
                return Accion::Nada;
            }
            if self.selector.take().is_some() {
                return Accion::Repintar;
            }
            let en_zona = self.zona.is_some_and(|z| z.contiene(p));
            match self.herramienta {
                Herramienta::Zona => {
                    self.arrastre = match self.zona {
                        Some(z) if z.contiene(p) => Arrastre::Mover { desde: p, antes: z },
                        // Con algo dibujado la zona ya no se cambia por otra:
                        // solo se mueve.
                        Some(_) if !self.figuras.is_empty() => Arrastre::Nada,
                        _ => {
                            self.zona = None;
                            Arrastre::Nueva { desde: p }
                        }
                    };
                }
                Herramienta::Borrador if en_zona => {
                    let q = self.en_la_zona(p);
                    let medir = |t: &str, tam: f32| medir_aprox(t, tam);
                    if let Some(i) = self.figuras.iter().rposition(|f| f.toca(q, &medir)) {
                        let f = self.figuras.remove(i);
                        self.hecho.push(Paso::Quitar(i, f));
                        self.deshecho.clear();
                    }
                }
                Herramienta::Texto if en_zona => {
                    self.terminar_texto();
                    let q = self.en_la_zona(p);
                    self.en_curso = Figura::nueva(
                        Herramienta::Texto,
                        q,
                        anotar::COLORES[self.color],
                        self.grosor,
                    );
                }
                h if en_zona => {
                    self.terminar_texto();
                    let q = self.en_la_zona(p);
                    self.en_curso = Figura::nueva(h, q, anotar::COLORES[self.color], self.grosor);
                    self.arrastre = Arrastre::Dibujar;
                }
                _ => {}
            }
            return Accion::Repintar;
        }
        let antes = self.arrastre;
        self.arrastre = Arrastre::Nada;
        match antes {
            Arrastre::Nueva { .. } => {
                if self
                    .zona
                    .is_some_and(|z| z.ancho < MINIMO || z.alto < MINIMO)
                {
                    self.zona = None;
                }
            }
            Arrastre::Dibujar => {
                if let Some(f) = self.en_curso.take() {
                    self.anadir(f);
                }
            }
            _ => {}
        }
        Accion::Repintar
    }

    /// Boton derecho: suelta lo que se esta haciendo; sin nada, quita la
    /// zona; sin zona, sale.
    pub fn boton_derecho(&mut self) -> Accion {
        if self.selector.take().is_some() {
            return Accion::Repintar;
        }
        if self.en_curso.take().is_some() {
            self.arrastre = Arrastre::Nada;
            return Accion::Repintar;
        }
        if self.herramienta != Herramienta::Zona {
            self.herramienta = Herramienta::Zona;
            return Accion::Repintar;
        }
        if self.zona.take().is_some() {
            self.arrastre = Arrastre::Nada;
            self.figuras.clear();
            self.hecho.clear();
            self.deshecho.clear();
            Accion::Repintar
        } else {
            Accion::Cancelar
        }
    }

    pub fn tecla(&mut self, t: Tecla, ctrl: bool, mayus: bool) -> Accion {
        if self.cuentagotas {
            return match t {
                Tecla::Escape => Accion::Cancelar,
                Tecla::Intro | Tecla::Letra('c') => match self.hex_bajo_el_raton() {
                    Some(h) => Accion::CopiarColor(h),
                    None => Accion::Nada,
                },
                _ => Accion::Nada,
            };
        }
        if self.selector.is_some() {
            return self.tecla_del_selector(t, ctrl);
        }
        if self.escribiendo() && !ctrl {
            let Some(Figura {
                forma: Forma::Texto(_, texto),
                ..
            }) = &mut self.en_curso
            else {
                return Accion::Nada;
            };
            match t {
                Tecla::Letra(c) => texto.push(c),
                Tecla::Borrar => {
                    texto.pop();
                }
                Tecla::Intro if mayus => texto.push('\n'),
                Tecla::Intro | Tecla::Escape | Tecla::Tab => self.terminar_texto(),
                Tecla::Flecha(..) => {}
            }
            return Accion::Repintar;
        }
        let letra = match &t {
            Tecla::Letra(c) => Some(c.to_ascii_lowercase()),
            _ => None,
        };
        match (t, ctrl) {
            (Tecla::Escape, _) => Accion::Cancelar,
            (Tecla::Intro, _) => self.hacer(Boton::Copiar),
            (Tecla::Letra(_), true) => match letra {
                Some('c') => self.hacer(Boton::Copiar),
                Some('p') => self.hacer(Boton::Pinear),
                Some('s') => self.hacer(Boton::Guardar),
                Some('m') => self.hacer(Boton::AlChat),
                Some('z') if mayus => self.rehacer(),
                Some('z') => self.deshacer(),
                Some('y') => self.rehacer(),
                Some('a') => {
                    self.zona = Some(self.area());
                    Accion::Repintar
                }
                _ => Accion::Nada,
            },
            (Tecla::Letra(c), false) if ('1'..='8').contains(&c) => {
                let i = (c as u8 - b'1') as usize;
                self.hacer(Boton::Herramienta(Herramienta::TODAS[i]))
            }
            (Tecla::Letra(_), false) if self.herramienta == Herramienta::Zona => match letra {
                Some('p') => {
                    self.zona = Some(self.area());
                    Accion::Repintar
                }
                Some('r') => match self.ultima {
                    Some(u) => {
                        let z = u.cortar(&self.area());
                        self.zona = (!z.vacio()).then_some(z);
                        Accion::Repintar
                    }
                    None => Accion::Nada,
                },
                Some('c') => match self.hex_bajo_el_raton() {
                    Some(h) => Accion::CopiarColor(h),
                    None => Accion::Nada,
                },
                _ => Accion::Nada,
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

    fn tecla_del_selector(&mut self, t: Tecla, ctrl: bool) -> Accion {
        let n = self.chats_a_la_vista().len();
        let Some(s) = &mut self.selector else {
            return Accion::Nada;
        };
        match t {
            Tecla::Escape => {
                self.selector = None;
                return Accion::Repintar;
            }
            Tecla::Intro => return self.enviar_al_chat(None),
            Tecla::Tab => s.en_comentario = !s.en_comentario,
            Tecla::Flecha(_, dy) if n > 0 && dy != 0 => {
                s.elegido = ((s.elegido as i32 + dy).rem_euclid(n as i32)) as usize;
            }
            Tecla::Borrar => {
                if s.en_comentario {
                    s.comentario.pop();
                } else {
                    s.buscado.pop();
                    s.elegido = 0;
                }
            }
            Tecla::Letra(c) if ctrl && c.eq_ignore_ascii_case(&'m') => {
                self.selector = None;
            }
            Tecla::Letra(c)
                if !s.en_comentario && s.buscado.is_empty() && ('1'..='5').contains(&c) =>
            {
                let k = (c as u8 - b'1') as usize;
                if k < n {
                    return self.enviar_al_chat(Some(k));
                }
            }
            Tecla::Letra(c) if !ctrl => {
                if s.en_comentario {
                    s.comentario.push(c);
                } else {
                    s.buscado.push(c);
                    s.elegido = 0;
                }
            }
            _ => {}
        }
        Accion::Repintar
    }

    // ---- Donde va cada barra ---------------------------------------------

    /// Coloca las barras alrededor de la zona y apunta sus botones.
    fn colocar(&mut self) {
        self.botones.clear();
        self.barras.clear();
        let Some(z) = self.zona else { return };
        if matches!(self.arrastre, Arrastre::Nueva { .. }) || self.cuentagotas {
            return;
        }
        let e = self.e;
        let (vw, vh) = self.ventana;
        let n = |v: f32| (v * e).round() as i32;
        let lado = n(36.0);
        let alto = n(46.0);
        let hueco = n(10.0);

        // Arriba: la medida, las herramientas y deshacer/rehacer.
        let medida = n(96.0);
        let ancho_arriba = medida + 8 * lado + n(14.0) + 2 * lado + n(12.0);
        let x = z.x.clamp(4, (vw - ancho_arriba - 4).max(4));
        let y = if z.y - hueco - alto >= 4 {
            z.y - hueco - alto
        } else {
            (z.y + hueco).min(vh - alto - 4)
        };
        let barra = Rect::nuevo(x, y, ancho_arriba, alto);
        self.barras.push(barra);
        let mut cx = x + medida;
        let cy = y + (alto - lado) / 2;
        for h in Herramienta::TODAS {
            self.botones
                .push((Rect::nuevo(cx, cy, lado, lado), Boton::Herramienta(h)));
            cx += lado;
        }
        cx += n(14.0);
        self.botones
            .push((Rect::nuevo(cx, cy, lado, lado), Boton::Deshacer));
        cx += lado;
        self.botones
            .push((Rect::nuevo(cx, cy, lado, lado), Boton::Rehacer));
        let arriba = barra;

        // Abajo: Copiar, Pinear, Al chat, Guardar y Descartar.
        let anchos = [
            (Boton::Copiar, n(44.0)),
            (Boton::Pinear, n(104.0)),
            (Boton::AlChat, n(118.0)),
            (Boton::Guardar, n(44.0)),
            (Boton::Cancelar, n(44.0)),
        ];
        let ancho_abajo: i32 = anchos.iter().map(|a| a.1).sum::<i32>() + n(6.0) * 6;
        let alto_abajo = n(44.0);
        let x = z.x.clamp(4, (vw - ancho_abajo - 4).max(4));
        let y = if z.abajo() + hueco + alto_abajo <= vh - 4 {
            z.abajo() + hueco
        } else {
            (z.abajo() - hueco - alto_abajo).max(arriba.abajo() + hueco)
        };
        let barra = Rect::nuevo(x, y, ancho_abajo, alto_abajo);
        self.barras.push(barra);
        let mut cx = x + n(6.0);
        let mut al_chat = barra;
        for (b, w) in anchos {
            let r = Rect::nuevo(cx, y + n(5.0), w, alto_abajo - n(10.0));
            if b == Boton::AlChat {
                al_chat = r;
            }
            self.botones.push((r, b));
            cx += w + n(6.0);
        }
        let abajo = barra;

        // Al lado: color y grosor, con una herramienta que los use.
        if self.herramienta.con_trazo() {
            let ancho = n(176.0);
            let alto_p = n(128.0);
            let x = if z.x - hueco - ancho >= 4 {
                z.x - hueco - ancho
            } else if z.derecha() + hueco + ancho <= vw - 4 {
                z.derecha() + hueco
            } else {
                4
            };
            let mut y = arriba.y.clamp(4, (vh - alto_p - 4).max(4));
            // Sin sitio al lado (la pantalla entera): debajo de la barra.
            let pisa = |y: i32| {
                x < arriba.derecha()
                    && arriba.x < x + ancho
                    && y < arriba.abajo()
                    && arriba.y < y + alto_p
            };
            if pisa(y) {
                y = arriba.abajo() + hueco;
            }
            let panel = Rect::nuevo(x, y, ancho, alto_p);
            self.barras.push(panel);
            let lado_c = n(26.0);
            for i in 0..anotar::COLORES.len() {
                self.botones.push((
                    Rect::nuevo(
                        x + n(12.0) + i as i32 * n(31.0),
                        y + n(32.0),
                        lado_c,
                        lado_c,
                    ),
                    Boton::Color(i),
                ));
            }
            for i in 0..anotar::GROSORES.len() {
                self.botones.push((
                    Rect::nuevo(
                        x + n(12.0) + i as i32 * n(42.0),
                        y + n(88.0),
                        n(36.0),
                        n(28.0),
                    ),
                    Boton::Grosor(i),
                ));
            }
        }

        // La lista de chats, encima de «Al chat» (o debajo si no cabe).
        if self.selector.is_some() {
            let filas = self.chats_a_la_vista().len().max(1) as i32;
            let ancho = n(330.0);
            let alto_s = n(12.0 + 40.0 + 26.0 + 12.0 + 44.0 + 12.0) + filas * n(42.0);
            let x = al_chat.x.clamp(4, (vw - ancho - 4).max(4));
            let y = if abajo.y - n(8.0) - alto_s >= 4 {
                abajo.y - n(8.0) - alto_s
            } else {
                (abajo.abajo() + n(8.0)).min(vh - alto_s - 4)
            };
            let caja = Rect::nuevo(x, y, ancho, alto_s);
            self.barras.push(caja);
            self.botones.push((
                Rect::nuevo(x + n(12.0), y + n(12.0), ancho - n(24.0), n(40.0)),
                Boton::BuscarChat,
            ));
            let mut fy = y + n(12.0 + 40.0 + 26.0);
            for k in 0..filas as usize {
                self.botones.push((
                    Rect::nuevo(x + n(8.0), fy, ancho - n(16.0), n(40.0)),
                    Boton::Chat(k),
                ));
                fy += n(42.0);
            }
            let fy = caja.abajo() - n(12.0 + 44.0);
            self.botones.push((
                Rect::nuevo(x + n(12.0), fy, ancho - n(24.0 + 92.0), n(44.0)),
                Boton::Comentario,
            ));
            self.botones.push((
                Rect::nuevo(x + ancho - n(12.0 + 84.0), fy, n(84.0), n(44.0)),
                Boton::Enviar,
            ));
        }
    }

    // ---- Pintar ------------------------------------------------------------

    /// Pinta el fondo: la pantalla velada, la zona en claro, la lupa.
    pub fn pintar(&mut self, l: &mut Lienzo, letra: Option<&Letra>) {
        let medir =
            |t: &str| letra.map_or(t.chars().count() as f32 * 8.0, |f| f.medir(t, TAM_LETRA));
        self.colocar();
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
                // Mientras se arrastra, la medida encima (luego va en la
                // barra).
                if matches!(self.arrastre, Arrastre::Nueva { .. }) {
                    let real = self.a_original(z);
                    let medida = format!("{} × {}", real.ancho, real.alto);
                    let w = medir(&medida) as i32 + 16;
                    let y = if z.y >= 30 { z.y - 28 } else { z.y + 4 };
                    let caja = Rect::nuevo(z.x, y, w, 24);
                    l.rellenar_redondeado(caja, 6, FONDO_AVISO);
                    texto(l, &medida, caja.x + 8, caja.y + 4, BLANCO);
                }
            }
            None => {
                let aviso = if self.cuentagotas {
                    "Haz clic en un color para copiarlo   ·   Esc sale"
                } else {
                    "Arrastra para elegir una zona   ·   P pantalla entera   ·   R la de antes   ·   C copia el color   ·   Esc sale"
                };
                let w = medir(aviso) as i32 + 32;
                let caja = Rect::nuevo((self.ventana.0 - w) / 2, 24, w, 34);
                l.rellenar_redondeado(caja, 12, FONDO_AVISO);
                texto(l, aviso, caja.x + 16, caja.y + 9, BLANCO);
            }
        }
        let sobre_barra = self.barras.iter().any(|r| r.contiene(self.raton));
        let con_lupa = self.cuentagotas
            || (self.herramienta == Herramienta::Zona
                && !matches!(self.arrastre, Arrastre::Mover { .. })
                && self.selector.is_none());
        if con_lupa && !sobre_barra {
            self.pintar_lupa(l, letra);
        }
    }

    /// Pinta lo de encima: lo dibujado y las barras.
    pub fn pintar_encima(&mut self, p: &Pintor) {
        self.colocar();
        let Some(z) = self.zona else { return };
        let e = self.e;
        let zf = caja_f(z);
        // Lo dibujado, recortado a la zona.
        p.con_recorte(zf, |p| {
            for f in self.figuras.iter().chain(self.en_curso.as_ref()) {
                if let Forma::Ocultar(a, b) = &f.forma {
                    self.pintar_oculto(p, *a, *b, z);
                } else {
                    anotar::pintar(p, f, (z.x as f32, z.y as f32), 1.0);
                }
            }
            // El cursor del texto que se escribe.
            if let Some(
                f @ Figura {
                    forma: Forma::Texto(q, t),
                    ..
                },
            ) = &self.en_curso
            {
                let tam = f.tam_letra();
                let ultima = t.rsplit('\n').next().unwrap_or("");
                let lineas = t.split('\n').count().max(1) as f32 - 1.0;
                let (w, _) = p.medir_texto(ultima, tam);
                let x = z.x as f32 + q.0 + w + 1.0;
                let y = z.y as f32 + q.1 + lineas * tam * 1.25;
                p.rellenar(
                    RectF {
                        x,
                        y,
                        ancho: 2.0,
                        alto: tam * 1.2,
                    },
                    anotar::color(f.color, 1.0),
                );
            }
        });
        if matches!(self.arrastre, Arrastre::Nueva { .. }) {
            return;
        }

        let encima = self.boton_en(self.raton);
        let barras = self.barras.clone();
        let botones = self.botones.clone();
        let blanco = Color::BLANCO;
        let tinta = anotar::color(0x1e1e1e, 1.0);
        let suave = anotar::color(0x5c5c66, 1.0);
        let activo = anotar::color(0xe0dfff, 1.0);
        let sobre = anotar::color(0xf1f0ff, 1.0);
        let violeta = anotar::color(0x4a47b1, 1.0);
        let r = |q: Rect| caja_f(q);

        // Las barras, blancas, con su sombra.
        for (k, b) in barras.iter().enumerate() {
            let es_selector = self.selector.is_some() && k == barras.len() - 1;
            let fondo = if es_selector {
                anotar::color(0x232327, 1.0)
            } else {
                blanco
            };
            p.rellenar_redondeado(
                RectF {
                    y: b.y as f32 + 2.0 * e,
                    ..r(*b)
                },
                10.0 * e,
                Color {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.22,
                },
            );
            p.rellenar_redondeado(r(*b), 10.0 * e, fondo);
        }
        // La medida, al principio de la barra de arriba.
        if let Some(arriba) = barras.first() {
            let real = self.a_original(z);
            let t = format!("{} × {}", real.ancho, real.alto);
            let (w, h) = p.medir_texto(&t, 13.0 * e);
            let ancho_m = 96.0 * e;
            p.texto(
                &t,
                arriba.x as f32 + (ancho_m - w) / 2.0,
                arriba.y as f32 + (arriba.alto as f32 - h) / 2.0,
                13.0 * e,
                suave,
            );
            p.rellenar(
                RectF {
                    x: arriba.x as f32 + ancho_m - 1.0,
                    y: arriba.y as f32 + 10.0 * e,
                    ancho: 1.0,
                    alto: arriba.alto as f32 - 20.0 * e,
                },
                anotar::color(0xe3e3e8, 1.0),
            );
        }

        for (q, b) in botones {
            let rf = r(q);
            let sobre_este = encima == Some(b);
            match b {
                Boton::Herramienta(h) => {
                    if self.herramienta == h {
                        p.rellenar_redondeado(rf, 8.0 * e, activo);
                    } else if sobre_este {
                        p.rellenar_redondeado(rf, 8.0 * e, sobre);
                    }
                    let color = if self.herramienta == h {
                        violeta
                    } else {
                        tinta
                    };
                    icono_de_herramienta(p, h, rf, e, color);
                    let t = h.tecla().to_string();
                    p.texto(
                        &t,
                        rf.x + rf.ancho - 9.0 * e,
                        rf.y + rf.alto - 12.0 * e,
                        8.5 * e,
                        suave,
                    );
                }
                Boton::Deshacer | Boton::Rehacer => {
                    let puede = if b == Boton::Deshacer {
                        !self.hecho.is_empty()
                    } else {
                        !self.deshecho.is_empty()
                    };
                    if sobre_este && puede {
                        p.rellenar_redondeado(rf, 8.0 * e, sobre);
                    }
                    let icono = if b == Boton::Deshacer {
                        &material::UNDO
                    } else {
                        &material::REDO
                    };
                    icono_en(
                        p,
                        icono,
                        rf,
                        20.0 * e,
                        if puede {
                            tinta
                        } else {
                            anotar::color(0xb8b8c0, 1.0)
                        },
                    );
                }
                Boton::Color(i) => {
                    let c = (rf.x + rf.ancho / 2.0, rf.y + rf.alto / 2.0);
                    if self.color == i {
                        p.circulo(c, rf.ancho / 2.0 + 2.0 * e, violeta);
                        p.circulo(c, rf.ancho / 2.0, blanco);
                    }
                    p.circulo(
                        c,
                        rf.ancho / 2.0 - 3.0 * e,
                        anotar::color(anotar::COLORES[i], 1.0),
                    );
                }
                Boton::Grosor(i) => {
                    p.rellenar_redondeado(
                        rf,
                        7.0 * e,
                        if self.grosor == i {
                            activo
                        } else if sobre_este {
                            sobre
                        } else {
                            anotar::color(0xf4f4f6, 1.0)
                        },
                    );
                    let g = anotar::GROSORES[i] * e;
                    p.rellenar_redondeado(
                        RectF {
                            x: rf.x + 9.0 * e,
                            y: rf.y + (rf.alto - g) / 2.0,
                            ancho: rf.ancho - 18.0 * e,
                            alto: g,
                        },
                        g / 2.0,
                        tinta,
                    );
                }
                Boton::Copiar
                | Boton::Pinear
                | Boton::AlChat
                | Boton::Guardar
                | Boton::Cancelar => {
                    let resaltado =
                        b == Boton::Copiar || (b == Boton::AlChat && self.selector.is_some());
                    if resaltado {
                        p.rellenar_redondeado(rf, 8.0 * e, activo);
                    } else if sobre_este {
                        p.rellenar_redondeado(rf, 8.0 * e, sobre);
                    }
                    let color = if resaltado { violeta } else { tinta };
                    let (icono, rotulo): (&Icono, &str) = match b {
                        Boton::Copiar => (&material::CONTENT_COPY, ""),
                        Boton::Pinear => (&material::PUSH_PIN, "Pinear"),
                        Boton::AlChat => (&material::FORUM, "Al chat"),
                        Boton::Guardar => (&material::FILE_DOWNLOAD, ""),
                        _ => (&material::CLOSE, ""),
                    };
                    if rotulo.is_empty() {
                        icono_en(p, icono, rf, 20.0 * e, color);
                    } else {
                        let lado = 20.0 * e;
                        let ic = RectF {
                            x: rf.x + 12.0 * e,
                            y: rf.y,
                            ancho: lado,
                            alto: rf.alto,
                        };
                        icono_en(p, icono, ic, lado, color);
                        let (_, h) = p.medir_texto(rotulo, 14.0 * e);
                        p.texto(
                            rotulo,
                            rf.x + 40.0 * e,
                            rf.y + (rf.alto - h) / 2.0,
                            14.0 * e,
                            color,
                        );
                        if b == Boton::AlChat {
                            icono_en(
                                p,
                                &material::KEYBOARD_ARROW_UP,
                                RectF {
                                    x: rf.x + rf.ancho - 24.0 * e,
                                    y: rf.y,
                                    ancho: 18.0 * e,
                                    alto: rf.alto,
                                },
                                16.0 * e,
                                color,
                            );
                        }
                    }
                }
                Boton::BuscarChat | Boton::Chat(_) | Boton::Comentario | Boton::Enviar => {}
            }
        }

        // Los rotulos del panel de trazo.
        if self.herramienta.con_trazo() && barras.len() >= 3 {
            let panel = barras[2];
            p.texto(
                "Trazo",
                panel.x as f32 + 12.0 * e,
                panel.y as f32 + 10.0 * e,
                12.0 * e,
                suave,
            );
            p.texto(
                if self.herramienta == Herramienta::Texto {
                    "Tamaño"
                } else {
                    "Grosor del trazo"
                },
                panel.x as f32 + 12.0 * e,
                panel.y as f32 + 66.0 * e,
                12.0 * e,
                suave,
            );
        }

        if self.selector.is_some() {
            self.pintar_selector(p, encima);
        }

        // La pista del boton bajo el raton.
        if let Some(b) = encima {
            let t = b.pista();
            if !t.is_empty() {
                if let Some(&(q, _)) = self.botones.iter().find(|(_, x)| *x == b) {
                    let (w, h) = p.medir_texto(&t, 12.0 * e);
                    let caja = RectF {
                        x: (q.x as f32 + q.ancho as f32 / 2.0 - w / 2.0 - 8.0 * e)
                            .clamp(4.0, self.ventana.0 as f32 - w - 20.0 * e),
                        y: q.abajo() as f32 + 10.0 * e,
                        ancho: w + 16.0 * e,
                        alto: h + 10.0 * e,
                    };
                    p.rellenar_redondeado(caja, 6.0 * e, anotar::color(0x1e1e1e, 0.92));
                    p.texto(&t, caja.x + 8.0 * e, caja.y + 5.0 * e, 12.0 * e, blanco);
                }
            }
        }
    }

    fn pintar_selector(&self, p: &Pintor, encima: Option<Boton>) {
        let e = self.e;
        let Some(s) = &self.selector else { return };
        let blanco = Color::BLANCO;
        let gris = anotar::color(0x9a9aa2, 1.0);
        let azul = anotar::color(0x0a84ff, 1.0);
        let buscar = self.botones.iter().find(|(_, b)| *b == Boton::BuscarChat);
        let Some(&(rb, _)) = buscar else { return };
        let rb = caja_f(rb);
        p.rellenar_redondeado(rb, 9.0 * e, anotar::color(0x2c2c30, 1.0));
        p.trazar_redondeado(
            rb,
            9.0 * e,
            1.5 * e,
            if s.en_comentario {
                anotar::color(0x3a3a40, 1.0)
            } else {
                azul
            },
        );
        icono_en(
            p,
            &material::SEARCH,
            RectF {
                x: rb.x + 6.0 * e,
                y: rb.y,
                ancho: 26.0 * e,
                alto: rb.alto,
            },
            18.0 * e,
            gris,
        );
        campo(
            p,
            RectF {
                x: rb.x + 36.0 * e,
                ancho: rb.ancho - 44.0 * e,
                ..rb
            },
            &s.buscado,
            "Buscar chat…",
            !s.en_comentario,
            14.0 * e,
        );
        p.texto(
            "Recientes",
            rb.x + 2.0 * e,
            rb.y + rb.alto + 6.0 * e,
            12.0 * e,
            gris,
        );
        let vistos = self.chats_a_la_vista();
        if vistos.is_empty() {
            p.texto(
                "Ningún chat se llama así",
                rb.x + 6.0 * e,
                rb.y + rb.alto + 36.0 * e,
                13.0 * e,
                gris,
            );
        }
        for (q, b) in &self.botones {
            let rf = caja_f(*q);
            match b {
                Boton::Chat(k) => {
                    let Some(&i) = vistos.get(*k) else { continue };
                    if s.elegido == *k {
                        p.rellenar_redondeado(rf, 8.0 * e, anotar::color(0x1f3a5c, 1.0));
                    } else if encima == Some(*b) {
                        p.rellenar_redondeado(rf, 8.0 * e, anotar::color(0x2f2f34, 1.0));
                    }
                    icono_en(
                        p,
                        if i == 0 {
                            &material::BOOKMARK
                        } else {
                            &material::FORUM
                        },
                        RectF {
                            x: rf.x + 8.0 * e,
                            ancho: 22.0 * e,
                            ..rf
                        },
                        17.0 * e,
                        azul,
                    );
                    let (_, h) = p.medir_texto("Ag", 14.0 * e);
                    p.texto_linea(
                        &self.chats[i].1,
                        rf.x + 38.0 * e,
                        rf.y + (rf.alto - h) / 2.0,
                        14.0 * e,
                        rf.ancho - 80.0 * e,
                        blanco,
                    );
                    if s.buscado.is_empty() && !s.en_comentario {
                        let t = (k + 1).to_string();
                        let ch = RectF {
                            x: rf.x + rf.ancho - 28.0 * e,
                            y: rf.y + (rf.alto - 20.0 * e) / 2.0,
                            ancho: 20.0 * e,
                            alto: 20.0 * e,
                        };
                        p.trazar_redondeado(ch, 4.0 * e, 1.0, anotar::color(0x55555c, 1.0));
                        let (w, h) = p.medir_texto(&t, 11.0 * e);
                        p.texto(
                            &t,
                            ch.x + (ch.ancho - w) / 2.0,
                            ch.y + (ch.alto - h) / 2.0,
                            11.0 * e,
                            gris,
                        );
                    }
                }
                Boton::Comentario => {
                    p.rellenar_redondeado(rf, 9.0 * e, anotar::color(0x2c2c30, 1.0));
                    if s.en_comentario {
                        p.trazar_redondeado(rf, 9.0 * e, 1.5 * e, azul);
                    }
                    campo(
                        p,
                        RectF {
                            x: rf.x + 12.0 * e,
                            ancho: rf.ancho - 20.0 * e,
                            ..rf
                        },
                        &s.comentario,
                        "Añade un comentario (opcional)",
                        s.en_comentario,
                        13.0 * e,
                    );
                }
                Boton::Enviar => {
                    p.rellenar_redondeado(
                        rf,
                        9.0 * e,
                        if encima == Some(*b) {
                            anotar::color(0x2b95ff, 1.0)
                        } else {
                            azul
                        },
                    );
                    let (w, h) = p.medir_texto("Enviar", 14.0 * e);
                    p.texto(
                        "Enviar",
                        rf.x + (rf.ancho - w) / 2.0,
                        rf.y + (rf.alto - h) / 2.0,
                        14.0 * e,
                        blanco,
                    );
                }
                _ => {}
            }
        }
    }

    /// Lo oculto, ya pixelado, con los pixeles de la pantalla clara.
    fn pintar_oculto(&self, p: &Pintor, a: (f32, f32), b: (f32, f32), z: Rect) {
        let area = self.area();
        let r = anotar::rect_oculto(a, b, (z.x as f32, z.y as f32), 1.0);
        let r = r.cortar(&area);
        let bloque = (anotar::BLOQUE).round() as i32;
        let mut y = r.y;
        while y < r.abajo() {
            let mut x = r.x;
            while x < r.derecha() {
                let w = bloque.min(r.derecha() - x);
                let h = bloque.min(r.abajo() - y);
                let (cx, cy) = (x + w / 2 - area.x, y + h / 2 - area.y);
                let c = self.clara.en(cx.max(0) as u32, cy.max(0) as u32);
                p.rellenar(
                    RectF {
                        x: x as f32,
                        y: y as f32,
                        ancho: w as f32,
                        alto: h as f32,
                    },
                    anotar::color(c & 0x00FF_FFFF, 1.0),
                );
                x += bloque;
            }
            y += bloque;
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
        l.rellenar(caja, FONDO_AVISO);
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

/// Como empieza la seleccion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Empezar {
    /// La pantalla entera, con el lapiz.
    Anotar,
    /// La zona de la vez anterior.
    UltimaZona,
}

fn caja_f(r: Rect) -> RectF {
    RectF {
        x: r.x as f32,
        y: r.y as f32,
        ancho: r.ancho as f32,
        alto: r.alto as f32,
    }
}

fn icono_en(p: &Pintor, i: &Icono, r: RectF, lado: f32, color: Color) {
    p.icono(
        i,
        RectF {
            x: r.x + (r.ancho - lado) / 2.0,
            y: r.y + (r.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        color,
    );
}

/// El icono de cada herramienta; la flecha y el rectangulo, dibujados.
fn icono_de_herramienta(p: &Pintor, h: Herramienta, r: RectF, e: f32, c: Color) {
    let (cx, cy) = (r.x + r.ancho / 2.0, r.y + r.alto / 2.0);
    let m = 7.0 * e;
    match h {
        Herramienta::Rectangulo => p.trazar_redondeado(
            RectF {
                x: cx - m,
                y: cy - m * 0.8,
                ancho: 2.0 * m,
                alto: 1.6 * m,
            },
            2.5 * e,
            1.8 * e,
            c,
        ),
        Herramienta::Flecha => {
            anotar::flecha(p, (cx - m, cy + m), (cx + m, cy - m), 1.8 * e, c);
        }
        _ => {
            let icono = match h {
                Herramienta::Zona => &material::CROP_FREE,
                Herramienta::Lapiz => &material::EDIT,
                Herramienta::Marcador => &material::DRAW,
                Herramienta::Texto => &material::TEXT_FIELDS,
                Herramienta::Ocultar => &material::VISIBILITY_OFF,
                _ => &material::FORMAT_CLEAR,
            };
            icono_en(p, icono, r, 19.0 * e, c);
        }
    }
}

/// Un campo de una linea: lo escrito o, vacio, la pista; con cursor.
fn campo(p: &Pintor, r: RectF, escrito: &str, pista: &str, foco: bool, tam: f32) {
    let blanco = Color::BLANCO;
    let gris = anotar::color(0x8a8a92, 1.0);
    let (_, h) = p.medir_texto("Ag", tam);
    let y = r.y + (r.alto - h) / 2.0;
    if escrito.is_empty() {
        p.texto_linea(pista, r.x, y, tam, r.ancho, gris);
        if foco {
            p.rellenar(
                RectF {
                    x: r.x,
                    y,
                    ancho: 1.5,
                    alto: h,
                },
                blanco,
            );
        }
    } else {
        p.texto_linea(escrito, r.x, y, tam, r.ancho, blanco);
        if foco {
            let (w, _) = p.medir_texto(escrito, tam);
            p.rellenar(
                RectF {
                    x: (r.x + w + 1.0).min(r.x + r.ancho),
                    y,
                    ancho: 1.5,
                    alto: h,
                },
                blanco,
            );
        }
    }
}

/// La misma figura con sus puntos movidos `d`.
fn desplazada(f: &Figura, d: (f32, f32)) -> Figura {
    let m = |q: (f32, f32)| (q.0 + d.0, q.1 + d.1);
    let forma = match &f.forma {
        Forma::Mano(v) => Forma::Mano(v.iter().map(|q| m(*q)).collect()),
        Forma::Marcador(v) => Forma::Marcador(v.iter().map(|q| m(*q)).collect()),
        Forma::Rect(a, b) => Forma::Rect(m(*a), m(*b)),
        Forma::Flecha(a, b) => Forma::Flecha(m(*a), m(*b)),
        Forma::Texto(q, t) => Forma::Texto(m(*q), t.clone()),
        Forma::Ocultar(a, b) => Forma::Ocultar(m(*a), m(*b)),
    };
    Figura { forma, ..f.clone() }
}

/// Una medida aproximada del texto, sin letra (para el borrador).
fn medir_aprox(t: &str, tam: f32) -> (f32, f32) {
    let lineas = t.split('\n');
    let ancho = lineas.clone().map(|l| l.chars().count()).max().unwrap_or(0) as f32 * tam * 0.55;
    (ancho, t.split('\n').count() as f32 * tam * 1.25)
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

    fn pulsar(s: &mut Seleccion, b: Boton) -> Accion {
        s.colocar();
        let (r, _) = *s
            .botones
            .iter()
            .find(|(_, x)| *x == b)
            .unwrap_or_else(|| panic!("sin {b:?}"));
        s.raton_movido((r.x + 2, r.y + 2));
        let a = s.boton_izquierdo(true);
        s.boton_izquierdo(false);
        a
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
        // Una pantalla grande, para que las barras no tapen la zona.
        let mut s = Seleccion::nueva(Imagen::vacia(900, 600, 0), (900, 600), None);
        arrastrar(&mut s, (300, 200), (400, 300));
        arrastrar(&mut s, (350, 250), (2000, 2000));
        assert_eq!(s.zona(), Some(Rect::nuevo(800, 500, 100, 100)));
        s.tecla(Tecla::Flecha(-1, 0), false, true);
        assert_eq!(s.zona().unwrap().x, 790);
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
        let mut s = Seleccion::nueva(pantalla(), (900, 600), None);
        arrastrar(&mut s, (200, 200), (500, 400));
        assert!(matches!(pulsar(&mut s, Boton::Pinear), Accion::Pinear(..)));
    }

    #[test]
    fn dibujar_deshacer_y_hornear() {
        let blanca = Imagen::vacia(900, 600, argb(255, 255, 255, 255));
        let mut s = Seleccion::nueva(blanca, (900, 600), None);
        arrastrar(&mut s, (200, 200), (500, 400));
        // La flecha con la tecla 5 y en rojo (el de fabrica).
        s.tecla(Tecla::Letra('5'), false, false);
        assert_eq!(s.herramienta, Herramienta::Flecha);
        arrastrar(&mut s, (220, 220), (400, 350));
        assert_eq!(s.figuras.len(), 1);
        // Un rectangulo y deshacer: queda solo la flecha.
        s.tecla(Tecla::Letra('4'), false, false);
        arrastrar(&mut s, (300, 230), (480, 380));
        assert_eq!(s.figuras.len(), 2);
        assert_eq!(s.tecla(Tecla::Letra('z'), true, false), Accion::Repintar);
        assert_eq!(s.figuras.len(), 1);
        assert_eq!(s.tecla(Tecla::Letra('y'), true, false), Accion::Repintar);
        assert_eq!(s.figuras.len(), 2);
        // Con algo dibujado, un clic fuera no tira la zona.
        s.tecla(Tecla::Letra('1'), false, false);
        arrastrar(&mut s, (700, 500), (800, 550));
        assert_eq!(s.zona(), Some(Rect::nuevo(200, 200, 300, 200)));
        match s.tecla(Tecla::Intro, false, false) {
            Accion::Copiar(img) => {
                assert_eq!((img.ancho, img.alto), (300, 200));
                // La flecha va de (20,20) a (200,150) de la zona: su mitad
                // es roja; la esquina de abajo a la izquierda sigue blanca.
                let c = img.en(110, 85);
                assert!((c >> 16) & 0xff > 180 && (c >> 8) & 0xff < 120, "{c:08x}");
                assert_eq!(img.en(5, 195), argb(255, 255, 255, 255));
            }
            otra => panic!("{otra:?}"),
        }
    }

    #[test]
    fn escribir_un_texto_y_borrarlo_con_el_borrador() {
        let blanca = Imagen::vacia(900, 600, argb(255, 255, 255, 255));
        let mut s = Seleccion::nueva(blanca, (900, 600), None);
        arrastrar(&mut s, (200, 200), (500, 400));
        s.tecla(Tecla::Letra('6'), false, false);
        arrastrar(&mut s, (230, 230), (230, 230));
        for c in "Hola P".chars() {
            // Mientras se escribe, «P» es una letra y no la pantalla entera.
            assert_eq!(s.tecla(Tecla::Letra(c), false, false), Accion::Repintar);
        }
        s.tecla(Tecla::Borrar, false, false);
        s.tecla(Tecla::Intro, false, false);
        assert_eq!(
            s.figuras[0].forma,
            Forma::Texto((30.0, 30.0), "Hola ".into())
        );
        s.tecla(Tecla::Letra('8'), false, false);
        arrastrar(&mut s, (240, 240), (240, 240));
        assert!(s.figuras.is_empty());
        s.tecla(Tecla::Letra('z'), true, false);
        assert_eq!(s.figuras.len(), 1);
    }

    #[test]
    fn al_chat_con_la_lista_y_un_comentario() {
        let mut s = Seleccion::nueva(pantalla(), (900, 600), None).con_chats(vec![
            ("g".into(), "Mensajes guardados".into()),
            ("t".into(), "Tesis".into()),
            ("o".into(), "Obra Miraflores".into()),
        ]);
        arrastrar(&mut s, (200, 200), (500, 400));
        assert_eq!(s.tecla(Tecla::Letra('m'), true, false), Accion::Repintar);
        assert!(s.selector.is_some());
        // Buscar sin tildes y escribir el comentario tras Tab.
        for c in "obra".chars() {
            s.tecla(Tecla::Letra(c), false, false);
        }
        s.tecla(Tecla::Tab, false, false);
        for c in "ojo".chars() {
            s.tecla(Tecla::Letra(c), false, false);
        }
        match s.tecla(Tecla::Intro, false, false) {
            Accion::AlChat(_, id, comentario) => {
                assert_eq!(id, "o");
                assert_eq!(comentario, "ojo");
            }
            otra => panic!("{otra:?}"),
        }
        // Con la lista recien abierta, el numero elige.
        s.selector = Some(Selector::default());
        assert!(matches!(
            s.tecla(Tecla::Letra('2'), false, false),
            Accion::AlChat(_, id, _) if id == "t"
        ));
        // Y un clic en la fila tambien.
        s.selector = Some(Selector::default());
        assert!(matches!(pulsar(&mut s, Boton::Chat(0)), Accion::AlChat(_, id, _) if id == "g"));
    }

    #[test]
    fn el_cuentagotas_copia_al_primer_clic() {
        let mut s = Seleccion::nueva(pantalla(), (200, 100), None).como_cuentagotas();
        s.raton_movido((20, 10));
        assert_eq!(
            s.boton_izquierdo(true),
            Accion::CopiarColor("#123456".into())
        );
    }

    #[test]
    fn anotar_la_pantalla_empieza_con_todo_y_el_lapiz() {
        let s = Seleccion::nueva(pantalla(), (200, 100), None).empezando(Empezar::Anotar);
        assert_eq!(s.zona(), Some(Rect::nuevo(0, 0, 200, 100)));
        assert_eq!(s.herramienta, Herramienta::Lapiz);
        let u = Seleccion::nueva(pantalla(), (200, 100), Some(Rect::nuevo(5, 5, 50, 50)))
            .empezando(Empezar::UltimaZona);
        assert_eq!(u.zona(), Some(Rect::nuevo(5, 5, 50, 50)));
    }
}
