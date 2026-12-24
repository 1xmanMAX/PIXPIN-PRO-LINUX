//! **La mesa de dibujo del croquis 3D en el PC** (24-dic-2026): dibujar,
//! elegir, mover y borrar con el raton y el teclado. Todo lo de aqui es
//! logica pura, sin ventana: entran puntos de la pantalla y teclas, y salen
//! cambios del croquis ([`Documento`]) y lo que hay que pintar encima
//! ([`Dibujo`]). La ventana es [`crate::ventana3d`].
//!
//! **Donde cae el raton.** Un punto de la pantalla es una recta del mundo.
//! El movil lo resuelve con una hoja que se traza con el dedo; con raton hay
//! ademas tres planos de siempre —el suelo, el frente y el lado—, a la altura
//! de un punto que se elige. El plano es de la ventana, no del croquis: elegir
//! uno aqui no le mueve al movil su hoja.
//!
//! **Lo que se dibuja es lo del movil.** Una raya es un `Trazo3D` de dos
//! puntos, un rectangulo uno de cinco y un circulo el del compas de Android,
//! con sus mismos campos y sin ninguno nuevo: se abre, se pinta y se edita
//! alli como si se hubiera hecho alli. Un metro son [`METRO`] unidades, como
//! en Android (un cuadro del suelo).

mod hojas;
mod mudar;
mod tintas;
mod traer;
pub use hojas::remuestrear;
pub use mudar::{Mudanza, mudar};
pub use tintas::{DE_FABRICA, Material, OPACIDADES, PINCELES, Punta, gordo};

use std::borrow::Cow;
use std::collections::BTreeSet;

use pindesk_sincro::canonico::{Json, Objeto};
use pindesk_sincro::croquis::{Cambio, Documento, nuevo_id, numero};

use super::{
    Croquis, FormaDeBola, Lamina3D, Pincel, Plano3D, Pt, Pt3, Rayo, distancia_del_corte, escalar,
    largo, mas, menos, normalizado, p3, por, producto, vista,
};
use crate::orbita::{FOV, Orbita};

/// Lo que mide un metro en el croquis (`LADO_DEL_CUADRO` de Android).
pub const METRO: f64 = 40.0;
/// Los colores y los gruesos del movil (`COLORES`, `GROSORES`).
pub const COLORES: [&str; 7] = [
    "#1e1e1e", "#f1f3f5", "#e03131", "#1971c2", "#2f9e44", "#f08c00", "#9c36b5",
];
pub const GROSORES: [f64; 5] = [2.0, 4.0, 6.0, 9.0, 14.0];

/// Lo cerca que hay que pasar para engancharse o tocar algo (px logicos).
const IMAN: f64 = 10.0;
const TOQUE: f64 = 8.0;
/// Las rayas con que se resalta lo elegido, como mucho.
const LINEAS_DE_LO_ELEGIDO: usize = 20_000;
/// Menos de esto es un clic, no un arrastre.
const ARRASTRE: f64 = 5.0;
/// Lo menos que se separan en la pantalla dos puntos de la rejilla.
const REJILLA_MINIMA: f64 = 8.0;
/// Los saltos de la rejilla, en metros.
const SALTOS: [f64; 10] = [0.01, 0.05, 0.1, 0.5, 1.0, 5.0, 10.0, 50.0, 100.0, 500.0];
/// Un trazo con mas puntos es a mano alzada: solo engancha por las puntas.
const PUNTOS_CON_VERTICES: usize = 12;
const PASOS_DEL_CIRCULO: usize = 48;
const HISTORIAL: usize = 200;
/// Lo que se deja apartar la linea al aligerar (px): `TOLERANCIA_DE_LA_CURVA`.
const TOLERANCIA: f64 = 0.33;

// ------------------------------------------------------------ la mirada

/// Desde donde se mira: la camara de la ventana, con el origen del modelo.
#[derive(Debug, Clone, Copy)]
pub struct Mirada {
    pub orbita: Orbita,
    pub origen: [f64; 3],
    pub ancho: u32,
    pub alto: u32,
    pub escala: f64,
}

fn de_v(v: [f64; 3]) -> Pt3 {
    p3(v[0], v[1], v[2])
}

impl Mirada {
    fn ojo(&self) -> Pt3 {
        mas(de_v(self.orbita.ojo()), de_v(self.origen))
    }

    fn medio_alto(&self) -> f64 {
        (FOV / 2.0).tan()
    }

    /// Del mundo a los pixeles de la ventana; nada si queda detras del ojo.
    pub fn a_pantalla(&self, p: Pt3) -> Option<Pt> {
        let (r, u, f) = self.orbita.ejes();
        let d = menos(p, self.ojo());
        let z = escalar(d, de_v(f));
        if z <= self.orbita.dist * 1e-3 {
            return None;
        }
        let k = self.alto as f64 / 2.0 / (z * self.medio_alto());
        Some(Pt {
            x: self.ancho as f64 / 2.0 + escalar(d, de_v(r)) * k,
            y: self.alto as f64 / 2.0 - escalar(d, de_v(u)) * k,
        })
    }

    pub fn rayo(&self, p: Pt) -> Rayo {
        Rayo {
            origen: self.ojo(),
            direccion: de_v(self.orbita.rayo(p.x, p.y, self.ancho, self.alto)),
        }
    }

    /// Lo que mide un pixel a la hondura de `p`.
    fn por_pixel(&self, p: Pt3) -> f64 {
        let (_, _, f) = self.orbita.ejes();
        let z = escalar(menos(p, self.ojo()), de_v(f)).max(self.orbita.dist * 1e-3);
        2.0 * z * self.medio_alto() / self.alto.max(1) as f64
    }

    /// Una recta del mundo en la pantalla, cortada donde pasa por el ojo.
    fn tramo(&self, a: Pt3, b: Pt3) -> Option<[Pt; 2]> {
        let (_, _, f) = self.orbita.ejes();
        let cerca = self.orbita.dist * 2e-3;
        let hondo = |p: Pt3| escalar(menos(p, self.ojo()), de_v(f));
        let (za, zb) = (hondo(a), hondo(b));
        if za < cerca && zb < cerca {
            return None;
        }
        let en = |p: Pt3, z: f64, q: Pt3, zq: f64| {
            if z >= cerca {
                p
            } else {
                mas(p, por(menos(q, p), (cerca - z) / (zq - z)))
            }
        };
        Some([
            self.a_pantalla(en(a, za, b, zb))?,
            self.a_pantalla(en(b, zb, a, za))?,
        ])
    }
}

fn lejos(a: Pt, b: Pt) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}

fn al_segmento(p: Pt, a: Pt, b: Pt) -> f64 {
    let (vx, vy) = (b.x - a.x, b.y - a.y);
    let l = vx * vx + vy * vy;
    let t = if l <= 0.0 {
        0.0
    } else {
        (((p.x - a.x) * vx + (p.y - a.y) * vy) / l).clamp(0.0, 1.0)
    };
    lejos(
        p,
        Pt {
            x: a.x + vx * t,
            y: a.y + vy * t,
        },
    )
}

/// El punto de la recta (`a`, `dir` unitaria) que pasa mas cerca del rayo.
/// Nada si van casi paralelos.
pub fn en_la_recta(a: Pt3, dir: Pt3, r: &Rayo) -> Option<Pt3> {
    let b = escalar(dir, r.direccion);
    let det = 1.0 - b * b;
    if det < 1e-6 {
        return None;
    }
    let w = menos(a, r.origen);
    let t = (b * escalar(w, r.direccion) - escalar(w, dir)) / det;
    Some(mas(a, por(dir, t)))
}

/// `indicesAligerados` de Android (Douglas y Peucker): los puntos que dan la
/// forma, con lo que la linea se puede apartar.
pub fn indices_aligerados(p: &[Pt3], tolerancia: f64) -> Vec<usize> {
    let n = p.len();
    if n < 3 {
        return (0..n).collect();
    }
    let tope = if tolerancia > 0.0 { tolerancia } else { 1e-9 };
    let mut queda = vec![false; n];
    queda[0] = true;
    queda[n - 1] = true;
    let mut pila = vec![(0, n - 1)];
    while let Some((a, b)) = pila.pop() {
        let (mut peor, mut cuanto) = (None, tope);
        let v = menos(p[b], p[a]);
        let l = escalar(v, v);
        for i in a + 1..b {
            let t = if l <= 1e-18 {
                0.0
            } else {
                (escalar(menos(p[i], p[a]), v) / l).clamp(0.0, 1.0)
            };
            let d = largo(menos(p[i], mas(p[a], por(v, t))));
            if d > cuanto {
                (peor, cuanto) = (Some(i), d);
            }
        }
        if let Some(i) = peor {
            queda[i] = true;
            pila.push((a, i));
            pila.push((i, b));
        }
    }
    (0..n).filter(|i| queda[*i]).collect()
}

/// `circuloEnElPlano` de Android: cerrado, de `PASOS_DEL_CIRCULO` tramos.
pub fn circulo(centro: Pt3, radio: f64, u: Pt3, v: Pt3) -> Vec<Pt3> {
    (0..=PASOS_DEL_CIRCULO)
        .map(|i| {
            let t =
                std::f64::consts::TAU * (i % PASOS_DEL_CIRCULO) as f64 / PASOS_DEL_CIRCULO as f64;
            mas(
                centro,
                mas(por(u, radio * t.cos()), por(v, radio * t.sin())),
            )
        })
        .collect()
}

/// Lo escrito con el teclado, en metros: `3.5`, `3,5`, `2x4`.
pub fn medidas(texto: &str) -> Vec<f64> {
    texto
        .split(['x', 'X', ';', ' ', '*'])
        .filter_map(|t| t.trim().replace(',', ".").parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .collect()
}

// ------------------------------------------------------------ el plano

/// Sobre que se dibuja.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Plano {
    #[default]
    Suelo,
    Frente,
    Lado,
    /// La hoja que puso el movil, con su curva.
    Hoja,
}

impl Plano {
    /// Los dos ejes del plano y su normal (los de la hoja los da ella).
    fn ejes(self) -> (Pt3, Pt3, Pt3) {
        let (x, y, z) = (p3(1.0, 0.0, 0.0), p3(0.0, 1.0, 0.0), p3(0.0, 0.0, 1.0));
        match self {
            Plano::Suelo | Plano::Hoja => (x, y, z),
            Plano::Frente => (x, z, y),
            Plano::Lado => (y, z, x),
        }
    }
}

/// A que se engancho el raton.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enganche {
    Extremo,
    Medio,
    Eje,
    Rejilla,
    Nada,
}

/// Donde cae el raton en el espacio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Apoyo {
    pub punto: Pt3,
    pub normal: Pt3,
    pub a: Enganche,
}

fn normal_de(q: &[Pt3; 4]) -> Pt3 {
    normalizado(producto(menos(q[1], q[0]), menos(q[3], q[0])))
}

/// Donde corta el rayo a la hoja: el corte mas cercano al ojo o, con un trazo
/// empezado, el mas cercano a por donde iba (`dondeCaeEnElPlano`; fuera de la
/// hoja, nada).
fn en_la_hoja(l: &Lamina3D, r: &Rayo, cerca: Option<Pt3>) -> Option<(Pt3, Pt3)> {
    l.tiras()
        .iter()
        .filter_map(|q| {
            let t = distancia_del_corte(r, q)?;
            let p = mas(r.origen, por(r.direccion, t));
            Some((cerca.map_or(t, |c| largo(menos(p, c))), p, normal_de(q)))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p, n)| (p, n))
}

// ------------------------------------------------------------ lo que se ve

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tono {
    /// Lo elegido y lo que se esta haciendo.
    Azul,
    /// El enganche.
    Naranja,
    /// La rejilla del plano.
    Suave,
    X,
    Y,
    Z,
}

/// Lo que se pinta encima del modelo, en pixeles.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dibujo {
    pub rayas: Vec<([Pt; 2], Tono, f64)>,
    pub discos: Vec<(Pt, f64, Tono)>,
    pub rotulos: Vec<(Pt, String)>,
}

/// Que se le dice abajo a quien dibuja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pista {
    Elegir,
    Elegido,
    Linea,
    LineaEnCurso,
    Rectangulo,
    Circulo,
    Lapiz,
    Nivel,
    Extruir,
    Girar,
    Escalar,
    /// Trazar el eje: con algo elegido, para reflejarlo; sin nada, para el
    /// espejo del croquis.
    Espejo,
    Cuerpo,
    SinHoja,
}

// ------------------------------------------------------------ la mesa

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Herramienta {
    #[default]
    Elegir,
    Linea,
    Rectangulo,
    Circulo,
    Lapiz,
    /// Un clic dice por que punto pasa el plano.
    Nivel,
    /// Levantar lo elegido: el raton (o el teclado) dice cuanto.
    Extruir,
    /// Girar y escalar lo elegido, igual.
    Girar,
    Escalar,
    /// Dos clics, el eje: reflejar lo elegido, o el espejo del croquis.
    Espejo,
    /// El centro y el radio de un cuerpo sobre el que dibujar.
    Cuerpo,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mods {
    pub mayus: bool,
    pub ctrl: bool,
}

/// Una orden del menu, del riel o de una tecla.
#[derive(Debug, Clone, PartialEq)]
pub enum Orden {
    Con(Herramienta),
    Sobre(Plano),
    /// Lo que se dibuje va a este grupo (la capa de Android), o a ninguno.
    EnLaCapa(Option<String>),
    CapaNueva,
    /// Una copia de lo elegido al otro lado del espejo del croquis.
    EnElEspejo,
    /// Dibujar con el espejo del croquis, o sin el.
    ConElEspejo(bool),
    QuitarElEspejo,
    Pincel(Pincel),
    Material(Material),
    Opacidad(f64),
    /// Una tinta de fabrica, por su numero.
    DeFabrica(usize),
    /// Una guardada en el croquis, por su id.
    Tinta(String),
    GuardarTinta,
    /// Un cuerpo: que forma.
    Cuerpo(FormaDeBola),
    HojaDelPlano,
    HojaDeLoElegido,
    QuitarHoja,
    Color(String),
    Grosor(f64),
    Deshacer,
    Rehacer,
    Borrar,
    Duplicar,
    Todo,
    Agrupar,
    Desagrupar,
    Ocultar,
    Ensenar,
}

struct Agarre {
    /// Donde se cogio, y la normal del plano por el que se lleva.
    desde: Pt3,
    delta: Pt3,
    movido: bool,
    /// Lo que se hace si al final era un clic.
    al_soltar: Option<BTreeSet<String>>,
}

pub struct Mesa {
    doc: Documento,
    c: Croquis,
    pub herramienta: Herramienta,
    antes_del_nivel: Herramienta,
    pub plano: Plano,
    /// Por donde pasa el plano.
    pub nivel: Pt3,
    pub color: String,
    pub grosor: f64,
    punta: Punta,
    forma: FormaDeBola,
    elegidos: BTreeSet<String>,
    en_curso: Vec<Pt3>,
    normales: Vec<Pt3>,
    tiempos: Vec<f64>,
    empezo: f64,
    raton: Option<Apoyo>,
    raton_px: Option<Pt>,
    bajado: Option<Pt>,
    agarre: Option<Agarre>,
    marco: Option<(Pt, Pt)>,
    eje: Option<usize>,
    cifras: String,
    /// El grupo al que va lo que se dibuja (`capaActiva`).
    capa: Option<String>,
    /// Extruyendo: hacia donde, y cuanto lleva.
    subida: Option<(Pt3, f64)>,
    /// Girando o escalando.
    manejo: Option<mudar::Manejo>,
    /// Si lo que se dibuja sale tambien al otro lado del espejo.
    espejo_puesto: bool,
    atras: Vec<Vec<Cambio>>,
    adelante: Vec<Vec<Cambio>>,
    /// Sube con cada cambio del croquis.
    version: u64,
}

const COSAS: [&str; 3] = ["trazos", "imagenes", "modelos"];
/// Lo que se mueve, gira y escala: tambien la hoja, si se la elige.
const MUDABLES: [&str; 4] = ["trazos", "imagenes", "modelos", "laminas"];

impl Mesa {
    pub fn nueva(doc: Documento, claro: bool) -> Mesa {
        Mesa {
            c: vista(&doc),
            doc,
            herramienta: Herramienta::Elegir,
            antes_del_nivel: Herramienta::Elegir,
            plano: Plano::Suelo,
            nivel: Pt3::default(),
            color: COLORES[usize::from(!claro)].into(),
            grosor: 6.0,
            punta: Punta::default(),
            forma: FormaDeBola::Bola,
            elegidos: BTreeSet::new(),
            en_curso: Vec::new(),
            normales: Vec::new(),
            tiempos: Vec::new(),
            empezo: 0.0,
            raton: None,
            raton_px: None,
            bajado: None,
            agarre: None,
            marco: None,
            eje: None,
            cifras: String::new(),
            capa: None,
            subida: None,
            manejo: None,
            espejo_puesto: true,
            atras: Vec::new(),
            adelante: Vec::new(),
            version: 0,
        }
    }

    pub fn croquis(&self) -> &Croquis {
        &self.c
    }
    pub fn documento(&self) -> &Documento {
        &self.doc
    }
    pub fn version(&self) -> u64 {
        self.version
    }
    pub fn elegidos(&self) -> &BTreeSet<String> {
        &self.elegidos
    }
    pub fn punta(&self) -> &Punta {
        &self.punta
    }
    pub fn puede_deshacer(&self) -> bool {
        !self.atras.is_empty()
    }
    pub fn puede_rehacer(&self) -> bool {
        !self.adelante.is_empty()
    }

    /// A medio gesto: no es momento de cambiarle el croquis por debajo.
    pub fn ocupada(&self) -> bool {
        self.bajado.is_some() || !self.en_curso.is_empty()
    }

    /// La capa en la que se dibuja, si sigue estando.
    pub fn capa(&self) -> Option<&str> {
        let g = self.capa.as_deref()?;
        self.doc.sitio_de("grupos", g).map(|_| g)
    }

    /// Los colores de la paleta: los del movil y los favoritos del croquis.
    pub fn colores(&self) -> Vec<String> {
        let mut v: Vec<String> = COLORES.iter().map(|c| c.to_string()).collect();
        for c in self
            .doc
            .campo("favoritos")
            .and_then(Json::como_lista)
            .unwrap_or(&[])
            .iter()
            .filter_map(Json::como_cadena)
        {
            if v.len() < 14 && super::color_de(c).is_some() && !v.iter().any(|x| x == c) {
                v.push(c.to_string());
            }
        }
        v
    }

    /// **Lo que llego de otro aparato**: el croquis ya junto. Lo elegido y lo
    /// que se puede deshacer siguen valiendo.
    pub fn releer(&mut self, doc: Documento) {
        if doc == self.doc {
            return;
        }
        self.c = vista(&doc);
        self.doc = doc;
        self.soltar_lo_que_no_esta();
        self.version += 1;
    }

    fn soltar_lo_que_no_esta(&mut self) {
        let doc = &self.doc;
        self.elegidos
            .retain(|id| MUDABLES.iter().any(|l| doc.sitio_de(l, id).is_some()));
    }

    // ---- cambios

    fn anotar(&mut self, cambios: Vec<Cambio>) -> bool {
        if cambios.is_empty() {
            return false;
        }
        self.cambiado(&cambios);
        self.atras.push(cambios);
        if self.atras.len() > HISTORIAL {
            self.atras.remove(0);
        }
        self.adelante.clear();
        true
    }

    /// Pone al dia lo que se ve con lo que se acaba de cambiar. Mover o
    /// pintar unos trazos no obliga a leer otra vez los demas.
    fn cambiado(&mut self, cambios: &[Cambio]) {
        for c in cambios {
            let Cambio::Cosa { lista, id, .. } = c else {
                self.c = vista(&self.doc);
                break;
            };
            let sitio = self.doc.sitio_de("trazos", id);
            // Casi siempre, en el mismo sitio que en el documento.
            let es = |i: &usize| self.c.trazos.get(*i).is_some_and(|t| &t.id == id);
            let hay = sitio
                .filter(es)
                .or_else(|| self.c.trazos.iter().position(|t| &t.id == id));
            let nuevo = sitio.and_then(|i| super::cosa_de(&self.doc.lista("trazos")[i]));
            match (hay, nuevo) {
                (Some(i), Some(t)) if lista == "trazos" => self.c.trazos[i] = t,
                (Some(i), None) if lista == "trazos" && sitio.is_none() => {
                    self.c.trazos.remove(i);
                }
                (None, Some(t))
                    if lista == "trazos" && sitio == Some(self.doc.lista("trazos").len() - 1) =>
                {
                    self.c.trazos.push(t)
                }
                _ => {
                    self.c = vista(&self.doc);
                    break;
                }
            }
        }
        self.soltar_lo_que_no_esta();
        self.version += 1;
    }

    pub fn deshacer(&mut self) -> bool {
        self.cancelar();
        let Some(v) = self.atras.pop() else {
            return false;
        };
        for c in v.iter().rev() {
            self.doc.hacer(&c.al_reves());
        }
        self.cambiado(&v);
        self.adelante.push(v);
        true
    }

    pub fn rehacer(&mut self) -> bool {
        self.cancelar();
        let Some(v) = self.adelante.pop() else {
            return false;
        };
        for c in &v {
            self.doc.hacer(c);
        }
        self.cambiado(&v);
        self.atras.push(v);
        true
    }

    /// Cambia cada cosa elegida (con su lista). Un solo paso para deshacer.
    fn en_lo_elegido(&mut self, listas: &[&str], mut con: impl FnMut(&str, &mut Objeto)) -> bool {
        let mut v = Vec::new();
        for id in self.elegidos.clone() {
            for l in listas {
                v.extend(self.doc.cambiar(l, &id, |o| con(l, o)));
            }
        }
        self.anotar(v)
    }

    /// Hace una orden. Devuelve si cambio algo que haya que repintar.
    pub fn hacer(&mut self, o: Orden) -> bool {
        match o {
            Orden::Con(Herramienta::Extruir) => self.empezar_a_extruir(),
            Orden::Con(h @ (Herramienta::Girar | Herramienta::Escalar)) => {
                self.empezar_a_manejar(h)
            }
            Orden::Con(Herramienta::Espejo) => {
                self.cancelar();
                self.herramienta = Herramienta::Espejo;
                true
            }
            Orden::EnElEspejo => match self.c.espejo {
                Some(e) => self.reflejar_lo_elegido(&Mudanza::de_espejo(&e)),
                None => false,
            },
            Orden::ConElEspejo(si) => {
                self.espejo_puesto = si;
                true
            }
            Orden::QuitarElEspejo => self.quitar_el_espejo(),
            Orden::EnLaCapa(g) => {
                self.capa = g;
                true
            }
            Orden::CapaNueva => {
                let id = nuevo_id();
                let mut g = Objeto::nuevo();
                g.poner("id", Json::cadena(id.clone()));
                g.poner(
                    "nombre",
                    Json::cadena((self.doc.lista("grupos").len() + 1).to_string()),
                );
                self.capa = Some(id);
                let c = self.doc.anadir("grupos", g);
                self.anotar(c.into_iter().collect())
            }
            Orden::Con(h) => {
                self.cancelar();
                if h == Herramienta::Nivel && self.herramienta != Herramienta::Nivel {
                    self.antes_del_nivel = self.herramienta;
                }
                self.herramienta = h;
                if h != Herramienta::Elegir {
                    self.elegidos.clear();
                }
                true
            }
            Orden::Sobre(p) => {
                self.cancelar();
                self.plano = p;
                true
            }
            Orden::Color(c) => {
                self.color = c.clone();
                self.en_lo_elegido(&["trazos"], |_, o| {
                    o.poner("color", Json::cadena(c.clone()))
                });
                true
            }
            Orden::Grosor(g) => {
                self.grosor = g;
                self.en_lo_elegido(&["trazos"], |_, o| {
                    let p = o.obtener("pincel").and_then(super::cosa_de::<Pincel>);
                    let g = numero(gordo(p.unwrap_or_default(), g));
                    o.poner("grosor", g.clone());
                    o.poner("calibre", g);
                });
                true
            }
            Orden::Pincel(p) => {
                self.cambiar_pincel(p);
                true
            }
            Orden::Material(m) => {
                self.cambiar_material(m);
                true
            }
            Orden::Opacidad(v) => {
                self.cambiar_opacidad(v);
                true
            }
            Orden::DeFabrica(i) => self.usar_de_fabrica(i),
            Orden::Tinta(id) => self.usar_tinta(&id),
            Orden::GuardarTinta => self.guardar_tinta(),
            Orden::Cuerpo(f) => {
                self.forma = f;
                self.hacer(Orden::Con(Herramienta::Cuerpo))
            }
            Orden::HojaDelPlano => self.hoja_del_plano(),
            Orden::HojaDeLoElegido => self.hoja_de_lo_elegido(),
            Orden::QuitarHoja => self.quitar_la_hoja(),
            Orden::Deshacer => self.deshacer(),
            Orden::Rehacer => self.rehacer(),
            Orden::Borrar => self.borrar(),
            Orden::Duplicar => self.duplicar(),
            Orden::Todo => {
                self.cancelar();
                self.herramienta = Herramienta::Elegir;
                self.elegidos = self.a_la_vista().map(|(_, id)| id.to_string()).collect();
                true
            }
            Orden::Agrupar => self.agrupar(),
            Orden::Desagrupar => self.desagrupar(),
            Orden::Ocultar => {
                let hecho =
                    self.en_lo_elegido(&COSAS, |_, o| o.poner("oculto", Json::booleano(true)));
                self.elegidos.clear();
                hecho
            }
            Orden::Ensenar => {
                let mut v = Vec::new();
                for l in COSAS {
                    let ids: Vec<String> = self
                        .doc
                        .lista(l)
                        .iter()
                        .filter_map(Json::como_objeto)
                        .filter(|o| o.obtener("oculto") == Some(&Json::booleano(true)))
                        .filter_map(|o| Some(o.obtener("id")?.como_cadena()?.to_string()))
                        .collect();
                    for id in ids {
                        v.extend(self.doc.cambiar(l, &id, |o| {
                            o.quitar("oculto");
                        }));
                    }
                }
                self.anotar(v)
            }
        }
    }

    fn borrar(&mut self) -> bool {
        self.cancelar();
        let mut v = Vec::new();
        for id in std::mem::take(&mut self.elegidos) {
            for l in MUDABLES {
                v.extend(self.doc.quitar(l, &id));
            }
        }
        v.extend(self.sin_grupos_vacios(&v));
        self.anotar(v)
    }

    /// Los grupos de lo que se quito, si no les queda nada
    /// (`sinGruposVacios`). Los que ya estaban vacios no se tocan.
    fn sin_grupos_vacios(&mut self, quitado: &[Cambio]) -> Vec<Cambio> {
        let grupo = |o: &Json| -> Option<String> {
            Some(
                o.como_objeto()?
                    .obtener("grupo")?
                    .como_cadena()?
                    .to_string(),
            )
        };
        let suyos: BTreeSet<String> = quitado
            .iter()
            .filter_map(|c| match c {
                Cambio::Cosa { antes: Some(a), .. } => grupo(a),
                _ => None,
            })
            .collect();
        let vivos: BTreeSet<String> = COSAS
            .iter()
            .flat_map(|l| self.doc.lista(l))
            .filter_map(grupo)
            .collect();
        suyos
            .difference(&vivos)
            // La capa en la que se dibuja no se va aunque se vacie.
            .filter(|g| self.capa.as_ref() != Some(*g))
            .cloned()
            .collect::<Vec<_>>()
            .iter()
            .filter_map(|g| self.doc.quitar("grupos", g))
            .collect()
    }

    fn duplicar(&mut self) -> bool {
        self.cancelar();
        let (u, _, _) = self.plano.ejes();
        let d = por(u, METRO / 4.0);
        let mut v = Vec::new();
        let mut nuevos = BTreeSet::new();
        for id in self.elegidos.clone() {
            for l in COSAS {
                let Some(mut o) = self.doc.cosa(l, &id).cloned() else {
                    continue;
                };
                let nuevo = nuevo_id();
                o.poner("id", Json::cadena(nuevo.clone()));
                // Suelta: en el grupo del original, moverla lo moveria a el.
                o.quitar("grupo");
                mudar(l, &mut o, &Mudanza::Correr(d));
                v.extend(self.doc.anadir(l, o));
                nuevos.insert(nuevo);
            }
        }
        if v.is_empty() {
            return false;
        }
        self.elegidos = nuevos;
        self.anotar(v)
    }

    fn agrupar(&mut self) -> bool {
        if self.elegidos.len() < 2 {
            return false;
        }
        let v = self.en_un_grupo();
        self.anotar(v)
    }

    /// Lo elegido, a un grupo nuevo.
    fn en_un_grupo(&mut self) -> Vec<Cambio> {
        let id = nuevo_id();
        let mut g = Objeto::nuevo();
        g.poner("id", Json::cadena(id.clone()));
        g.poner(
            "nombre",
            Json::cadena((self.doc.lista("grupos").len() + 1).to_string()),
        );
        let mut v: Vec<Cambio> = self.doc.anadir("grupos", g).into_iter().collect();
        for e in self.elegidos.clone() {
            for l in COSAS {
                v.extend(
                    self.doc
                        .cambiar(l, &e, |o| o.poner("grupo", Json::cadena(id.clone()))),
                );
            }
        }
        // El que se quedo sin nada, fuera.
        v.extend(self.sin_grupos_vacios(&v.clone()));
        v
    }

    fn desagrupar(&mut self) -> bool {
        let grupos: BTreeSet<String> = self
            .elegidos
            .iter()
            .filter_map(|id| self.grupo_de(id))
            .collect();
        let mut v = Vec::new();
        for g in &grupos {
            for id in self.del_grupo(g) {
                for l in COSAS {
                    v.extend(self.doc.cambiar(l, &id, |o| {
                        o.quitar("grupo");
                    }));
                }
            }
            v.extend(self.doc.quitar("grupos", g));
        }
        self.anotar(v)
    }

    /// Guarda la vista de ahora como una mas del croquis (`congelarLaVista`).
    pub fn guardar_vista(&mut self, m: &Mirada) -> bool {
        let c = super::camara_de(&m.orbita, m.origen, m.alto, m.escala);
        let punto = |p: Pt3| {
            let mut o = Objeto::nuevo();
            for (k, v) in [("x", p.x), ("y", p.y), ("z", p.z)] {
                o.poner(k, numero(v));
            }
            Json::Objeto(o)
        };
        let mut camara = Objeto::nuevo();
        camara.poner("giro", numero(c.giro));
        camara.poner("inclinacion", numero(c.inclinacion));
        camara.poner("zoom", numero(c.zoom));
        camara.poner("centro", punto(c.centro));
        let mut v = Objeto::nuevo();
        v.poner("id", Json::cadena(nuevo_id()));
        v.poner(
            "nombre",
            Json::cadena((self.doc.lista("vistas").len() + 1).to_string()),
        );
        v.poner("camara", Json::Objeto(camara));
        let c = self.doc.anadir("vistas", v);
        self.anotar(c.into_iter().collect())
    }

    // ---- que hay y que se toca

    /// Lo que se ve y se puede elegir: su lista y su id.
    fn a_la_vista(&self) -> impl Iterator<Item = (&'static str, &str)> {
        let t = self.c.trazos.iter().filter(|t| !t.oculto);
        let i = self.c.imagenes.iter().filter(|i| !i.oculto);
        let m = self.c.modelos.iter().filter(|m| !m.oculto);
        t.map(|t| (COSAS[0], t.id.as_str()))
            .chain(i.map(|i| (COSAS[1], i.id.as_str())))
            .chain(m.map(|m| (COSAS[2], m.id.as_str())))
    }

    /// Las lineas con las que se toca y se resalta algo.
    fn lineas_de(&self, id: &str) -> Vec<Vec<Pt3>> {
        if let Some(t) = self.c.trazos.iter().find(|t| t.id == id) {
            return vec![t.puntos.clone()];
        }
        if let Some(i) = self.c.imagenes.iter().find(|i| i.id == id) {
            let mut v = i.esquinas.clone();
            v.extend(i.esquinas.first().copied());
            return vec![v];
        }
        if let Some(m) = self.c.modelos.iter().find(|m| m.id == id) {
            return m.aristas();
        }
        if let Some(l) = self.c.laminas.iter().find(|l| l.id == id) {
            return Self::lineas_de_la_hoja(l);
        }
        Vec::new()
    }

    /// Todo lo que se ve, con sus lineas: los trazos, sin buscarlos uno a uno
    /// ni copiarlos.
    fn lineas_a_la_vista(&self) -> impl Iterator<Item = (&str, Vec<Cow<'_, [Pt3]>>)> {
        let trazos = self.c.trazos.iter().filter(|t| !t.oculto);
        let trazos = trazos.map(|t| (t.id.as_str(), vec![Cow::Borrowed(t.puntos.as_slice())]));
        let otras = self.a_la_vista().filter(|(l, _)| *l != COSAS[0]);
        trazos.chain(otras.map(|(_, id)| (id, self.lineas_de_otra(id))))
    }

    fn lineas_de_otra(&self, id: &str) -> Vec<Cow<'_, [Pt3]>> {
        self.lineas_de(id).into_iter().map(Cow::Owned).collect()
    }

    /// Las de todo lo elegido, en una pasada.
    fn lineas_elegidas(&self) -> Vec<Vec<Pt3>> {
        let trazos = self
            .c
            .trazos
            .iter()
            .filter(|t| self.elegidos.contains(&t.id));
        let mut v: Vec<Vec<Pt3>> = trazos.map(|t| t.puntos.clone()).collect();
        if v.len() < self.elegidos.len() {
            let otras = self.elegidos.iter();
            let otras = otras.filter(|id| !self.c.trazos.iter().any(|t| &t.id == *id));
            v.extend(otras.flat_map(|id| self.lineas_de(id)));
        }
        v
    }

    fn grupo_de(&self, id: &str) -> Option<String> {
        COSAS.iter().find_map(|l| {
            let o = self.doc.cosa(l, id)?;
            Some(o.obtener("grupo")?.como_cadena()?.to_string())
        })
    }

    /// Lo que se ve de un grupo.
    fn del_grupo(&self, g: &str) -> BTreeSet<String> {
        self.a_la_vista()
            .filter(|(_, id)| self.grupo_de(id).as_deref() == Some(g))
            .map(|(_, id)| id.to_string())
            .collect()
    }

    /// Con todo su grupo: tocar uno los coge a todos.
    fn con_su_grupo(&self, id: &str) -> BTreeSet<String> {
        self.grupo_de(id)
            .map(|g| self.del_grupo(&g))
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| BTreeSet::from([id.to_string()]))
    }

    /// Lo que pasa mas cerca del raton, si pasa cerca.
    pub fn tocado(&self, p: Pt, m: &Mirada) -> Option<String> {
        let mut mejor: Option<(f64, &str)> = None;
        // La hoja, solo de un clic y por su borde: ni el marco ni «todo» la
        // cogen, que es la mesa donde esta lo demas.
        let hojas = self.c.laminas.iter().map(|l| l.id.as_str());
        let hojas = hojas.map(|id| (id, self.lineas_de_otra(id)));
        for (id, lineas) in self.lineas_a_la_vista().chain(hojas) {
            for l in lineas {
                let d = match &*l {
                    [] => continue,
                    [q] => m.a_pantalla(*q).map(|q| lejos(p, q)),
                    _ => l
                        .windows(2)
                        .filter_map(|w| m.tramo(w[0], w[1]))
                        .map(|[a, b]| al_segmento(p, a, b))
                        .min_by(f64::total_cmp),
                };
                if let Some(d) = d.filter(|d| *d <= TOQUE * m.escala)
                    && mejor.is_none_or(|(k, _)| d < k)
                {
                    mejor = Some((d, id));
                }
            }
        }
        // En medio de una foto tambien se la toca, si no hay nada encima.
        mejor.map(|(_, id)| id.to_string()).or_else(|| {
            let r = m.rayo(p);
            self.c
                .imagenes
                .iter()
                .filter(|i| !i.oculto && i.esquinas.len() == 4)
                .filter_map(|i| {
                    let q = [i.esquinas[0], i.esquinas[1], i.esquinas[2], i.esquinas[3]];
                    Some((distancia_del_corte(&r, &q)?, i.id.clone()))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, id)| id)
        })
    }

    fn en_el_marco(&self, a: Pt, b: Pt, m: &Mirada) -> BTreeSet<String> {
        let (x0, x1) = (a.x.min(b.x), a.x.max(b.x));
        let (y0, y1) = (a.y.min(b.y), a.y.max(b.y));
        let dentro = |q: Pt| q.x >= x0 && q.x <= x1 && q.y >= y0 && q.y <= y1;
        let mut v = BTreeSet::new();
        for (id, lineas) in self.lineas_a_la_vista() {
            let mut puntos = lineas.iter().flat_map(|l| l.iter()).peekable();
            // El que ya vino con su grupo no lo trae otra vez.
            if !v.contains(id)
                && puntos.peek().is_some()
                && puntos.all(|q| m.a_pantalla(*q).is_some_and(dentro))
            {
                v.extend(self.con_su_grupo(id));
            }
        }
        v
    }

    // ---- donde cae

    /// El salto de la rejilla que se ve bien a la hondura de `p`.
    pub fn salto(&self, p: Pt3, m: &Mirada) -> f64 {
        let px = m.por_pixel(p) / METRO;
        SALTOS
            .iter()
            .copied()
            .find(|s| s / px >= REJILLA_MINIMA * m.escala)
            .unwrap_or(SALTOS[SALTOS.len() - 1])
    }

    /// Los ejes del plano de ahora y su normal en ese punto.
    fn ejes_en(&self, normal: Pt3) -> (Pt3, Pt3) {
        if self.plano != Plano::Hoja {
            let (u, v, _) = self.plano.ejes();
            return (u, v);
        }
        let x = p3(1.0, 0.0, 0.0);
        let mut u = menos(x, por(normal, escalar(x, normal)));
        if largo(u) < 1e-3 {
            u = producto(normal, p3(0.0, 0.0, 1.0));
        }
        let u = normalizado(u);
        (u, normalizado(producto(normal, u)))
    }

    /// Donde corta el plano de trabajo, sin enganchar a nada.
    fn en_el_plano(&self, p: Pt, m: &Mirada, cerca: Option<Pt3>) -> Option<(Pt3, Pt3)> {
        let r = m.rayo(p);
        if self.plano == Plano::Hoja {
            return en_la_hoja(self.c.laminas.last()?, &r, cerca);
        }
        let (_, _, normal) = self.plano.ejes();
        let plano = Plano3D {
            punto: self.nivel,
            normal,
        };
        let (q, t) = plano.corte(&r)?;
        // Casi de canto, o detras del ojo: un pixel serian kilometros.
        (t > 0.0 && t < m.orbita.dist * 60.0).then_some((q, normal))
    }

    /// **Donde cae el raton**, con sus enganches: las puntas y los medios de
    /// lo dibujado, el eje al que se va atado y la rejilla. Con Ctrl, suelto.
    pub fn apoyo(&self, p: Pt, m: &Mirada, desde: Option<Pt3>, mods: Mods) -> Option<Apoyo> {
        let del_plano = self.en_el_plano(p, m, desde);
        let normal = del_plano.map_or_else(|| self.plano.ejes().2, |x| x.1);
        let punta = (!mods.ctrl).then(|| self.punta_cerca(p, m)).flatten();
        // Atado a un eje: el punto de la recta; una punta enganchada dice
        // hasta donde.
        let eje = desde.and_then(|d| {
            let ejes = [p3(1.0, 0.0, 0.0), p3(0.0, 1.0, 0.0), p3(0.0, 0.0, 1.0)];
            let dir = match self.eje {
                Some(k) => ejes[k],
                None if mods.mayus => self.eje_mas_derecho(p, d, normal, m)?,
                None => return None,
            };
            Some((d, dir))
        });
        if let Some((d, dir)) = eje {
            let punto = match punta {
                Some((q, _)) => mas(d, por(dir, escalar(menos(q, d), dir))),
                None => {
                    let q = en_la_recta(d, dir, &m.rayo(p))?;
                    let cuanto = escalar(menos(q, d), dir);
                    let s = self.salto(q, m) * METRO;
                    let cuanto = if mods.ctrl {
                        cuanto
                    } else {
                        (cuanto / s).round() * s
                    };
                    mas(d, por(dir, cuanto))
                }
            };
            return Some(Apoyo {
                punto,
                normal,
                a: Enganche::Eje,
            });
        }
        if let Some((punto, a)) = punta {
            return Some(Apoyo { punto, normal, a });
        }
        let (q, normal) = del_plano?;
        if mods.ctrl || self.plano == Plano::Hoja {
            return Some(Apoyo {
                punto: q,
                normal,
                a: Enganche::Nada,
            });
        }
        let s = self.salto(q, m) * METRO;
        let (u, v, _) = self.plano.ejes();
        // La rejilla es la del mundo: el cero del croquis cae en ella.
        let al = |e: Pt3| {
            let k = escalar(q, e);
            por(e, (k / s).round() * s - k)
        };
        Some(Apoyo {
            punto: mas(q, mas(al(u), al(v))),
            normal,
            a: Enganche::Rejilla,
        })
    }

    /// De los ejes del plano, el que mejor sigue al raton en la pantalla.
    fn eje_mas_derecho(&self, p: Pt, desde: Pt3, normal: Pt3, m: &Mirada) -> Option<Pt3> {
        let a = m.a_pantalla(desde)?;
        let (u, v) = self.ejes_en(normal);
        let paso = m.por_pixel(desde) * 50.0;
        let ladeo = |e: Pt3| -> f64 {
            let Some(b) = m.a_pantalla(mas(desde, por(e, paso))) else {
                return -1.0;
            };
            let (n, k) = (lejos(a, b), lejos(a, p));
            if n < 1e-6 || k < 1e-6 {
                return -1.0;
            }
            (((b.x - a.x) * (p.x - a.x) + (b.y - a.y) * (p.y - a.y)) / (n * k)).abs()
        };
        Some(if ladeo(u) >= ladeo(v) { u } else { v })
    }

    fn punta_cerca(&self, p: Pt, m: &Mirada) -> Option<(Pt3, Enganche)> {
        let mut mejor: Option<(f64, Pt3, Enganche)> = None;
        let mut probar = |q: Pt3, a: Enganche| {
            let Some(d) = m.a_pantalla(q).map(|s| lejos(p, s)) else {
                return;
            };
            // Un medio cede ante una punta que tambien este a tiro.
            let nota = if a == Enganche::Medio { d + IMAN } else { d };
            if d <= IMAN * m.escala && mejor.is_none_or(|(k, ..)| nota < k) {
                mejor = Some((nota, q, a));
            }
        };
        for t in self.c.trazos.iter().filter(|t| !t.oculto) {
            // Lo que se lleva de la mano no se engancha a si mismo.
            if self.agarre.is_some() && self.elegidos.contains(&t.id) {
                continue;
            }
            let v = &t.puntos;
            if v.len() <= PUNTOS_CON_VERTICES {
                v.iter().for_each(|q| probar(*q, Enganche::Extremo));
                for w in v.windows(2) {
                    probar(por(mas(w[0], w[1]), 0.5), Enganche::Medio);
                }
            } else {
                for q in [v.first(), v.last()].into_iter().flatten() {
                    probar(*q, Enganche::Extremo);
                }
            }
        }
        for i in self.c.imagenes.iter().filter(|i| !i.oculto) {
            i.esquinas
                .iter()
                .for_each(|q| probar(*q, Enganche::Extremo));
        }
        mejor.map(|(_, q, a)| (q, a))
    }

    // ---- el raton

    /// De donde sale lo que se esta trazando o llevando.
    fn desde(&self) -> Option<Pt3> {
        match (&self.agarre, self.herramienta) {
            (Some(a), _) => Some(a.desde),
            (_, Herramienta::Lapiz) => None,
            _ => self.en_curso.last().copied(),
        }
    }

    /// `ahora`: segundos de cualquier reloj que solo avance.
    pub fn mover(&mut self, p: Pt, m: &Mirada, mods: Mods, ahora: f64) -> bool {
        self.raton_px = Some(p);
        if let Some((_, b)) = &mut self.marco {
            *b = p;
            return true;
        }
        if let Some(desde) = self.agarre.as_ref().map(|a| a.desde) {
            let lejano = self
                .bajado
                .is_some_and(|b| lejos(b, p) > ARRASTRE * m.escala);
            let hasta = self.apoyo_al_llevar(p, m, desde, mods);
            if let Some(a) = &mut self.agarre
                && (a.movido || lejano)
                && let Some(h) = hasta
            {
                a.movido = true;
                a.delta = menos(h, desde);
            }
            return true;
        }
        if self.herramienta == Herramienta::Elegir {
            return false;
        }
        if self.herramienta == Herramienta::Extruir {
            self.subir_hasta(p, m, mods);
            return true;
        }
        if self.manejo.is_some() {
            self.manejar(p, m, mods);
            return true;
        }
        if self.herramienta == Herramienta::Lapiz && self.bajado.is_some() {
            let cerca = self.en_curso.last().copied();
            if let Some((q, n)) = self.en_el_plano(p, m, cerca)
                && cerca.is_none_or(|c| largo(menos(q, c)) > m.por_pixel(q) * 0.5)
            {
                self.en_curso.push(q);
                self.normales.push(n);
                self.tiempos.push(ahora - self.empezo);
            }
            return true;
        }
        let desde = self.desde();
        self.raton = self.apoyo(p, m, desde, mods);
        true
    }

    /// Al llevar algo, el plano pasa por donde se cogio.
    fn apoyo_al_llevar(&mut self, p: Pt, m: &Mirada, desde: Pt3, mods: Mods) -> Option<Pt3> {
        let (nivel, plano) = (self.nivel, self.plano);
        self.nivel = desde;
        if plano == Plano::Hoja {
            self.plano = Plano::Suelo;
        }
        let a = self.apoyo(p, m, Some(desde), mods);
        // Por la rejilla se mueve a saltos desde donde estaba, no hasta ella:
        // lo que no estaba en la rejilla no se descoloca.
        let hasta = a.map(|a| {
            if a.a != Enganche::Rejilla {
                return a.punto;
            }
            let (q, _) = self.en_el_plano(p, m, None).unwrap_or((a.punto, a.normal));
            let s = self.salto(q, m) * METRO;
            let d = menos(q, desde);
            let r = |v: f64| (v / s).round() * s;
            mas(desde, p3(r(d.x), r(d.y), r(d.z)))
        });
        (self.nivel, self.plano) = (nivel, plano);
        hasta
    }

    pub fn bajar(&mut self, p: Pt, m: &Mirada, mods: Mods, ahora: f64) -> bool {
        self.raton_px = Some(p);
        self.bajado = Some(p);
        match self.herramienta {
            Herramienta::Elegir => {
                self.cifras.clear();
                self.eje = None;
                // Un edificio lo tapa casi todo: por dentro de su caja solo se
                // lo coge si ya esta elegido (se elige de un clic, al soltar).
                let elegido = || self.modelo_en(p, m).filter(|x| self.elegidos.contains(x));
                let Some(id) = self.tocado(p, m).or_else(elegido) else {
                    self.marco = Some((p, p));
                    if !mods.mayus {
                        self.elegidos.clear();
                    }
                    return true;
                };
                let suyos = self.con_su_grupo(&id);
                let estaba = self.elegidos.contains(&id);
                let mut al_soltar = None;
                if mods.mayus {
                    if estaba {
                        al_soltar = Some(self.elegidos.difference(&suyos).cloned().collect());
                    } else {
                        self.elegidos.extend(suyos);
                    }
                } else if estaba {
                    al_soltar = Some(suyos);
                } else {
                    self.elegidos = suyos;
                }
                let desde = self.donde_se_coge(&id, p, m);
                self.agarre = Some(Agarre {
                    desde,
                    delta: Pt3::default(),
                    movido: false,
                    al_soltar,
                });
            }
            Herramienta::Lapiz => {
                self.en_curso.clear();
                self.normales.clear();
                self.tiempos.clear();
                self.empezo = ahora;
                if let Some((q, n)) = self.en_el_plano(p, m, None) {
                    self.en_curso.push(q);
                    self.normales.push(n);
                    self.tiempos.push(0.0);
                }
            }
            Herramienta::Extruir => {
                self.subir_hasta(p, m, mods);
                self.bajado = None;
                self.acabar_de_extruir();
            }
            Herramienta::Girar | Herramienta::Escalar => {
                self.manejar(p, m, mods);
                self.bajado = None;
                self.acabar_de_manejar();
            }
            Herramienta::Nivel => {
                if let Some(a) = self.apoyo(p, m, None, mods) {
                    self.nivel = a.punto;
                    self.herramienta = self.antes_del_nivel;
                }
                self.bajado = None;
            }
            _ => {
                let desde = self.desde();
                self.raton = self.apoyo(p, m, desde, mods);
                self.poner_punto();
            }
        }
        true
    }

    /// El punto de `id` que hay bajo el raton.
    fn donde_se_coge(&self, id: &str, p: Pt, m: &Mirada) -> Pt3 {
        let lineas = self.lineas_de(id);
        // Una punta cerca, exacta: llevarla de la punta la deja en su sitio.
        let punta = lineas
            .iter()
            .flatten()
            .filter_map(|q| Some((lejos(p, m.a_pantalla(*q)?), *q)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((d, q)) = punta
            && d <= IMAN * m.escala
        {
            return q;
        }
        let r = m.rayo(p);
        lineas
            .iter()
            .flat_map(|l| l.windows(2))
            .filter_map(|w| {
                let v = menos(w[1], w[0]);
                let n = largo(v);
                let q = en_la_recta(w[0], normalizado(v), &r)?;
                let t = escalar(menos(q, w[0]), normalizado(v)).clamp(0.0, n);
                let q = mas(w[0], por(normalizado(v), t));
                Some((lejos(p, m.a_pantalla(q)?), q))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .or(punta)
            .map_or_else(Pt3::default, |x| x.1)
    }

    pub fn subir(&mut self, p: Pt, m: &Mirada, mods: Mods) -> bool {
        let bajado = self.bajado.take();
        let arrastro = bajado.is_some_and(|b| lejos(b, p) > ARRASTRE * m.escala);
        if let Some((a, b)) = self.marco.take() {
            if arrastro {
                let dentro = self.en_el_marco(a, b, m);
                self.elegidos.extend(dentro);
            } else if let Some(id) = self.modelo_en(p, m) {
                self.elegidos.extend(self.con_su_grupo(&id));
            }
            return true;
        }
        if let Some(a) = self.agarre.take() {
            if a.movido {
                self.llevar(a.delta);
            } else if let Some(e) = a.al_soltar {
                self.elegidos = e;
            }
            return true;
        }
        match self.herramienta {
            Herramienta::Lapiz => self.soltar_el_lapiz(m),
            Herramienta::Linea
            | Herramienta::Rectangulo
            | Herramienta::Circulo
            | Herramienta::Espejo
            | Herramienta::Cuerpo
                if arrastro && !self.en_curso.is_empty() =>
            {
                // Arrastrar de una punta a la otra vale como dos clics.
                let desde = self.desde();
                self.raton = self.apoyo(p, m, desde, mods);
                self.poner_punto()
            }
            _ => false,
        }
    }

    pub fn doble(&mut self, p: Pt, m: &Mirada, mods: Mods, ahora: f64) -> bool {
        if self.herramienta == Herramienta::Linea && !self.en_curso.is_empty() {
            // El primer clic ya puso el punto.
            self.cancelar();
            return true;
        }
        self.bajar(p, m, mods, ahora)
    }

    fn llevar(&mut self, d: Pt3) -> bool {
        let d = limpio(d);
        if largo(d) < 1e-9 {
            return false;
        }
        self.mudar_lo_elegido(&Mudanza::Correr(d))
    }

    // ---- dibujar

    /// Pone el punto del raton en lo que se esta trazando.
    fn poner_punto(&mut self) -> bool {
        let Some(a) = self.raton else { return false };
        self.cifras.clear();
        self.eje = None;
        let Some(antes) = self.en_curso.last().copied() else {
            self.en_curso.push(a.punto);
            return true;
        };
        let (u, v) = self.ejes_en(a.normal);
        let hecho = match self.herramienta {
            Herramienta::Linea => {
                if largo(menos(a.punto, antes)) < 1e-6 {
                    return false;
                }
                let primero = self.en_curso[0];
                self.trazo(vec![antes, a.punto], a.normal);
                // Al volver al principio, la figura se cierra y se acaba.
                if self.en_curso.len() > 1 && largo(menos(a.punto, primero)) < 1e-6 {
                    self.en_curso.clear();
                } else {
                    self.en_curso.push(a.punto);
                }
                return true;
            }
            Herramienta::Espejo => {
                if self.espejo_de(antes, a.punto, a.normal) {
                    self.en_curso.clear();
                    self.herramienta = Herramienta::Elegir;
                }
                return true;
            }
            Herramienta::Cuerpo => {
                let radio = largo(en_plano(menos(a.punto, antes), u, v));
                if radio > 1e-6 {
                    self.en_curso.clear();
                    self.cuerpo(antes, radio, a.normal);
                }
                return true;
            }
            Herramienta::Rectangulo => esquinas(antes, a.punto, u, v),
            Herramienta::Circulo => {
                let r = largo(en_plano(menos(a.punto, antes), u, v));
                (r > 1e-6).then(|| circulo(antes, r, u, v))
            }
            _ => None,
        };
        let Some(puntos) = hecho else { return false };
        self.en_curso.clear();
        self.trazo(puntos, a.normal);
        true
    }

    /// Un trazo nuevo del croquis, como los que escribe Android.
    fn trazo(&mut self, puntos: Vec<Pt3>, normal: Pt3) -> bool {
        let c = self.poner_trazo(&puntos, normal);
        let v = self.con_su_reflejo(c);
        self.anotar(v)
    }

    /// [`Mesa::trazo`], sin apuntarlo para deshacer: eso es de quien lo pide.
    fn poner_trazo(&mut self, puntos: &[Pt3], normal: Pt3) -> Option<Cambio> {
        let n = puntos.len();
        let tiempos = (0..n)
            .map(|i| i as f64 / (n.max(2) - 1) as f64)
            .collect::<Vec<_>>();
        // Sin pulso: una arista o un compas salen parejos.
        self.trazo_con(puntos, &tiempos, normal, None, true)
    }

    fn trazo_con(
        &mut self,
        puntos: &[Pt3],
        tiempos: &[f64],
        normal: Pt3,
        normales: Option<&[Pt3]>,
        pareja: bool,
    ) -> Option<Cambio> {
        let lista = |v: &[Pt3]| Json::Lista(v.iter().map(|p| punto_json(limpio(*p))).collect());
        let mut o = Objeto::nuevo();
        o.poner("id", Json::cadena(nuevo_id()));
        o.poner("puntos", lista(puntos));
        o.poner("color", Json::cadena(self.color.clone()));
        let (u, v) = self.ejes_en(normal);
        self.poner_la_punta(&mut o, u, v, pareja);
        o.poner(
            "tiempos",
            Json::Lista(tiempos.iter().map(|t| numero(*t)).collect()),
        );
        o.poner("normal", punto_json(limpio(normal)));
        if let Some(v) = normales {
            o.poner("normales", lista(v));
        }
        if let Some(g) = self.capa() {
            o.poner("grupo", Json::cadena(g));
        }
        self.doc.anadir("trazos", o)
    }

    fn soltar_el_lapiz(&mut self, m: &Mirada) -> bool {
        let bruto = std::mem::take(&mut self.en_curso);
        let normales = std::mem::take(&mut self.normales);
        let tiempos = std::mem::take(&mut self.tiempos);
        let Some(primero) = bruto.first() else {
            return true;
        };
        let px = m.por_pixel(*primero);
        let anda: f64 = bruto.windows(2).map(|w| largo(menos(w[1], w[0]))).sum();
        // Un toque no es un dibujo.
        if anda < ARRASTRE * m.escala * px {
            return true;
        }
        let i = indices_aligerados(&bruto, TOLERANCIA * px);
        let de = |v: &[Pt3]| i.iter().map(|k| v[*k]).collect::<Vec<_>>();
        let nn = de(&normales);
        // Las perpendiculares, solo si la hoja se curva (`curvan`).
        let curva = nn
            .iter()
            .any(|n| escalar(*n, nn[0]) < 5f64.to_radians().cos());
        let t: Vec<f64> = i.iter().map(|k| tiempos[*k]).collect();
        let nn_curva = curva.then_some(nn.as_slice());
        let c = self.trazo_con(&de(&bruto), &t, nn[0], nn_curva, false);
        let v = self.con_su_reflejo(c);
        self.anotar(v)
    }

    // ---- extruir

    /// Los trazos elegidos.
    fn trazos_elegidos(&self) -> impl Iterator<Item = &super::Trazo3D> {
        self.c
            .trazos
            .iter()
            .filter(|t| self.elegidos.contains(&t.id) && !t.puntos.is_empty())
    }

    /// Hacia la normal del primer trazo elegido (o la del plano, si no la
    /// lleva), siempre del lado de arriba.
    fn empezar_a_extruir(&mut self) -> bool {
        self.cancelar();
        let Some(t) = self.trazos_elegidos().next() else {
            return false;
        };
        let base = t.puntos[0];
        let n = normalizado(t.normal.unwrap_or_else(|| self.plano.ejes().2));
        let n = if largo(n) < 0.5 { p3(0.0, 0.0, 1.0) } else { n };
        let n = if n.z < -1e-9 { por(n, -1.0) } else { n };
        self.herramienta = Herramienta::Extruir;
        self.en_curso = vec![base];
        self.subida = Some((n, 0.0));
        true
    }

    fn subir_hasta(&mut self, p: Pt, m: &Mirada, mods: Mods) {
        let (Some(base), Some((n, _))) = (self.en_curso.first().copied(), self.subida) else {
            return;
        };
        let Some(q) = en_la_recta(base, n, &m.rayo(p)) else {
            return;
        };
        let cuanto = escalar(menos(q, base), n);
        let s = self.salto(q, m) * METRO;
        let cuanto = if mods.ctrl {
            cuanto
        } else {
            (cuanto / s).round() * s
        };
        self.subida = Some((n, cuanto));
    }

    /// La tapa y los postes de levantar un trazo.
    fn levantado(&self, d: Pt3) -> Vec<(Vec<Pt3>, bool)> {
        self.trazos_elegidos()
            .flat_map(|t| levantar(&t.puntos, d))
            .collect()
    }

    fn acabar_de_extruir(&mut self) -> bool {
        let subida = self.subida.take();
        self.en_curso.clear();
        self.cifras.clear();
        self.herramienta = Herramienta::Elegir;
        let Some((n, k)) = subida.filter(|s| s.1.abs() > 1e-6) else {
            return true;
        };
        let nuevos = self.levantado(por(n, k));
        // Todo junto en un grupo, para llevarlo de una vez: el que ya tenia
        // lo elegido, o uno nuevo.
        let suyo = self.elegidos.iter().find_map(|id| self.grupo_de(id));
        let capa = std::mem::replace(&mut self.capa, suyo.clone());
        // Un poste no esta tumbado en ninguna hoja: su normal, cualquiera
        // que no vaya con el.
        let (u, _) = self.ejes_en(n);
        let de_lado = normalizado(menos(u, por(n, escalar(u, n))));
        let mut v: Vec<Cambio> = nuevos
            .iter()
            .filter_map(|(p, tapa)| self.poner_trazo(p, if *tapa { n } else { de_lado }))
            .collect();
        self.capa = capa;
        self.elegidos.extend(v.iter().filter_map(|c| match c {
            Cambio::Cosa { id, .. } => Some(id.clone()),
            Cambio::Campo { .. } => None,
        }));
        if suyo.is_none() {
            v.extend(self.en_un_grupo());
        }
        self.anotar(v);
        true
    }

    /// Deja lo que se estaba haciendo. Devuelve si habia algo.
    pub fn cancelar(&mut self) -> bool {
        let habia = self.ocupada() || self.eje.is_some() || !self.cifras.is_empty();
        self.en_curso.clear();
        self.normales.clear();
        self.tiempos.clear();
        self.agarre = None;
        self.marco = None;
        self.bajado = None;
        self.eje = None;
        self.cifras.clear();
        self.subida = None;
        self.manejo = None;
        if matches!(
            self.herramienta,
            Herramienta::Extruir | Herramienta::Girar | Herramienta::Escalar
        ) {
            self.herramienta = Herramienta::Elegir;
        }
        habia
    }

    // ---- el teclado

    /// Una tecla (codigo virtual de Windows). `None`: no es de la mesa y
    /// sigue su camino.
    pub fn tecla(&mut self, vk: u32, mods: Mods) -> Option<bool> {
        let letra = char::from_u32(vk).filter(char::is_ascii_alphabetic);
        if mods.ctrl {
            let o = match letra? {
                'Z' if mods.mayus => Orden::Rehacer,
                'Z' => Orden::Deshacer,
                'Y' => Orden::Rehacer,
                'A' => Orden::Todo,
                'D' => Orden::Duplicar,
                'G' if mods.mayus => Orden::Desagrupar,
                'G' => Orden::Agrupar,
                _ => return None,
            };
            return Some(self.hacer(o));
        }
        let trazando = !self.en_curso.is_empty() && self.herramienta != Herramienta::Lapiz;
        let llevando = self.agarre.is_some();
        match vk {
            // Esc, de dentro afuera: lo que se hace, lo elegido, la
            // herramienta. Con nada de eso, no es de la mesa.
            0x1B => {
                if self.cancelar() {
                    return Some(true);
                }
                if !self.elegidos.is_empty() {
                    self.elegidos.clear();
                    return Some(true);
                }
                if self.herramienta != Herramienta::Elegir {
                    return Some(self.hacer(Orden::Con(Herramienta::Elegir)));
                }
                None
            }
            0x2E => Some(self.hacer(Orden::Borrar)),
            0x08 if !self.cifras.is_empty() => {
                self.cifras.pop();
                Some(true)
            }
            0x08 => Some(false),
            0x0D if trazando || llevando => Some(self.aceptar()),
            0x0D => Some(false),
            // Escribiendo una medida, las cifras llegan como caracteres.
            0x30..=0x39 | 0x60..=0x69 | 0xBC | 0xBE | 0x6E | 0xBA if trazando || llevando => {
                Some(false)
            }
            // El menos de un giro escrito.
            0xBD | 0x6D if self.herramienta == Herramienta::Girar => Some(false),
            _ => {
                let o = match letra? {
                    // La X tambien separa «2x4»: con cifras escritas es eso.
                    'X' if !self.cifras.is_empty() => return Some(false),
                    'E' if self.trazos_elegidos().next().is_some() => {
                        Orden::Con(Herramienta::Extruir)
                    }
                    k @ ('X' | 'Y' | 'Z') if trazando || llevando => {
                        let k = k as usize - 'X' as usize;
                        self.eje = (self.eje != Some(k)).then_some(k);
                        self.cambiar_de_eje();
                        return Some(true);
                    }
                    'S' => Orden::Con(Herramienta::Elegir),
                    'L' => Orden::Con(Herramienta::Linea),
                    'R' => Orden::Con(Herramienta::Rectangulo),
                    'C' if !mods.mayus => Orden::Con(Herramienta::Circulo),
                    'P' => Orden::Con(Herramienta::Lapiz),
                    'N' => Orden::Con(Herramienta::Nivel),
                    'W' => Orden::Sobre(self.plano_siguiente()),
                    'G' if !self.elegidos.is_empty() => Orden::Con(Herramienta::Girar),
                    'K' if !self.elegidos.is_empty() => Orden::Con(Herramienta::Escalar),
                    'J' => Orden::Con(Herramienta::Espejo),
                    'H' if mods.mayus => Orden::Ensenar,
                    'H' => Orden::Ocultar,
                    _ => return None,
                };
                Some(self.hacer(o))
            }
        }
    }

    fn plano_siguiente(&self) -> Plano {
        match self.plano {
            Plano::Suelo => Plano::Frente,
            Plano::Frente => Plano::Lado,
            Plano::Lado if !self.c.laminas.is_empty() => Plano::Hoja,
            _ => Plano::Suelo,
        }
    }

    /// Una cifra de la medida que se escribe mientras se traza.
    pub fn caracter(&mut self, c: char) -> bool {
        let escribe = self.agarre.is_some()
            || (!self.en_curso.is_empty() && self.herramienta != Herramienta::Lapiz);
        let vale = c.is_ascii_digit()
            || matches!(c, '.' | ',')
            || (c == '-' && self.cifras.is_empty() && self.herramienta == Herramienta::Girar)
            || (matches!(c, 'x' | 'X' | ';') && !self.cifras.is_empty());
        if !escribe || !vale || self.cifras.len() >= 24 {
            return false;
        }
        self.cifras.push(c);
        true
    }

    /// Enter: lo escrito, en la direccion del raton. Sin nada escrito, acaba.
    fn aceptar(&mut self) -> bool {
        if self.manejo.is_some() {
            let v = self.valor_escrito(&self.cifras);
            match v {
                Some(v) => self.poner_valor(v),
                None if !self.cifras.is_empty() => {
                    self.cifras.clear();
                    return true;
                }
                None => {}
            }
            return self.acabar_de_manejar();
        }
        let v = medidas(&self.cifras);
        self.cifras.clear();
        let Some(&uno) = v.first() else {
            if self.agarre.is_none() {
                self.cancelar();
            }
            return true;
        };
        let uno = uno * METRO;
        if let Some((n, k)) = self.subida {
            self.subida = Some((n, if k < 0.0 { -uno } else { uno }));
            return self.acabar_de_extruir();
        }
        if let Some(a) = self.agarre.take() {
            self.bajado = None;
            let dir = match self.eje.take() {
                Some(k) => {
                    let e = [p3(1.0, 0.0, 0.0), p3(0.0, 1.0, 0.0), p3(0.0, 0.0, 1.0)][k];
                    por(e, if escalar(a.delta, e) < 0.0 { -1.0 } else { 1.0 })
                }
                None => normalizado(a.delta),
            };
            return self.llevar(por(dir, uno));
        }
        let (Some(desde), Some(r)) = (self.en_curso.last().copied(), self.raton) else {
            return false;
        };
        let (u, w) = self.ejes_en(r.normal);
        let d = menos(r.punto, desde);
        let punto = match self.herramienta {
            Herramienta::Linea => {
                if largo(d) < 1e-9 {
                    return false;
                }
                mas(desde, por(normalizado(d), uno))
            }
            Herramienta::Rectangulo => {
                let otro = v.get(1).map_or(uno, |x| x * METRO);
                let hacia = |e: Pt3| if escalar(d, e) < 0.0 { -1.0 } else { 1.0 };
                mas(desde, mas(por(u, uno * hacia(u)), por(w, otro * hacia(w))))
            }
            Herramienta::Circulo | Herramienta::Cuerpo => mas(desde, por(u, uno)),
            _ => return false,
        };
        self.raton = Some(Apoyo { punto, ..r });
        self.poner_punto()
    }

    // ---- lo que se ve

    pub fn pista(&self) -> Pista {
        if self.plano == Plano::Hoja && self.c.laminas.is_empty() {
            return Pista::SinHoja;
        }
        match self.herramienta {
            Herramienta::Elegir if self.elegidos.is_empty() => Pista::Elegir,
            Herramienta::Elegir => Pista::Elegido,
            Herramienta::Linea if self.en_curso.is_empty() => Pista::Linea,
            Herramienta::Linea => Pista::LineaEnCurso,
            Herramienta::Rectangulo => Pista::Rectangulo,
            Herramienta::Circulo => Pista::Circulo,
            Herramienta::Lapiz => Pista::Lapiz,
            Herramienta::Nivel => Pista::Nivel,
            Herramienta::Extruir => Pista::Extruir,
            Herramienta::Girar => Pista::Girar,
            Herramienta::Escalar => Pista::Escalar,
            Herramienta::Espejo => Pista::Espejo,
            Herramienta::Cuerpo => Pista::Cuerpo,
        }
    }

    /// Lo que mide lo elegido, en metros: el largo si es un trazo, y su caja.
    pub fn medida_de_lo_elegido(&self) -> Option<(Option<f64>, [f64; 3])> {
        let uno = (self.elegidos.len() == 1)
            .then(|| self.elegidos.first())
            .flatten()
            .and_then(|id| self.c.trazos.iter().find(|t| &t.id == id));
        let largo_de = uno.map(|t| {
            t.puntos
                .windows(2)
                .map(|w| largo(menos(w[1], w[0])))
                .sum::<f64>()
                / METRO
        });
        let [a, b] = self.caja_de_lo_elegido()?;
        let d = menos(b, a);
        Some((largo_de, [d.x, d.y, d.z].map(|x| x / METRO)))
    }

    /// Las dos esquinas de la caja de lo elegido, si hay algo.
    pub fn caja_de_lo_elegido(&self) -> Option<[Pt3; 2]> {
        let (mut a, mut b) = ([f64::MAX; 3], [f64::MIN; 3]);
        for q in self.lineas_elegidas().into_iter().flatten() {
            for (k, x) in [q.x, q.y, q.z].into_iter().enumerate() {
                a[k] = a[k].min(x);
                b[k] = b[k].max(x);
            }
        }
        (a[0] <= b[0]).then(|| [a, b].map(|v| p3(v[0], v[1], v[2])))
    }

    pub fn dibujo(&self, m: &Mirada) -> Dibujo {
        let mut d = Dibujo::default();
        let linea = |d: &mut Dibujo, v: &[Pt3], t: Tono, g: f64| {
            for w in v.windows(2) {
                d.rayas
                    .extend(m.tramo(w[0], w[1]).map(|s| (s, t, g * m.escala)));
            }
        };
        self.rejilla(m, &mut d);
        let mudanza = self.mudanza().unwrap_or(Mudanza::Correr(Pt3::default()));
        // El eje del espejo, que lo que se dibuje cruzara.
        if let Some(e) = self.espejo() {
            let lejos = por(normalizado(e.direccion), 10.0 * METRO);
            linea(
                &mut d,
                &[menos(e.punto, lejos), mas(e.punto, lejos)],
                Tono::Naranja,
                1.5,
            );
        }
        let elegidas = self.lineas_elegidas();
        // Con miles de puntos elegidos se pinta uno de cada tantos: esto se
        // hace en cada fotograma.
        let salto = elegidas.iter().map(Vec::len).sum::<usize>() / LINEAS_DE_LO_ELEGIDO + 1;
        for l in elegidas {
            let n = l.len();
            let l: Vec<Pt3> = l
                .iter()
                .enumerate()
                .filter(|(i, _)| i % salto == 0 || i + 1 == n)
                .map(|(_, q)| mudanza.punto(*q))
                .collect();
            linea(&mut d, &l, Tono::Azul, 2.5);
        }
        if let Some((n, k)) = self.subida {
            for (l, _) in self.levantado(por(n, k)) {
                linea(&mut d, &l, Tono::Azul, 2.5);
            }
            let t = if self.cifras.is_empty() {
                en_metros(k)
            } else {
                format!("{} m", self.cifras)
            };
            d.rotulos.extend(self.raton_px.map(|p| (al_lado(p, m), t)));
            return d;
        }
        if let Some(x) = &self.manejo {
            // Del centro al raton, y cuanto.
            if let (Some(c), Some(p)) = (m.a_pantalla(x.centro), self.raton_px) {
                d.rayas.push(([c, p], Tono::Suave, m.escala));
                d.discos.push((c, 4.0 * m.escala, Tono::Naranja));
                let t = self.rotulo_del_manejo();
                d.rotulos.extend(t.map(|t| (al_lado(p, m), t)));
            }
            return d;
        }
        if let Some((a, b)) = self.marco {
            let v = [a, Pt { x: b.x, y: a.y }, b, Pt { x: a.x, y: b.y }, a];
            for w in v.windows(2) {
                d.rayas.push(([w[0], w[1]], Tono::Azul, m.escala));
            }
        }
        if self.herramienta == Herramienta::Lapiz {
            linea(&mut d, &self.en_curso, Tono::Azul, 2.5);
            return d;
        }
        let mut rotulo = None;
        if let (Some(desde), Some(r)) = (self.en_curso.last().copied(), self.raton) {
            let (u, v) = self.ejes_en(r.normal);
            let hacia = menos(r.punto, desde);
            let en = en_plano(hacia, u, v);
            rotulo = Some(match self.herramienta {
                Herramienta::Rectangulo => {
                    linea(
                        &mut d,
                        &esquinas(desde, r.punto, u, v).unwrap_or_default(),
                        Tono::Azul,
                        2.5,
                    );
                    format!(
                        "{} × {}",
                        en_metros(escalar(en, u).abs()),
                        en_metros(escalar(en, v).abs())
                    )
                }
                Herramienta::Circulo | Herramienta::Cuerpo => {
                    linea(&mut d, &circulo(desde, largo(en), u, v), Tono::Azul, 2.5);
                    linea(&mut d, &[desde, mas(desde, en)], Tono::Suave, 1.0);
                    format!("r {}", en_metros(largo(en)))
                }
                _ => {
                    linea(&mut d, &[desde, r.punto], tono_del_eje(hacia), 2.5);
                    en_metros(largo(hacia))
                }
            });
        }
        if let Some(a) = self.agarre.as_ref().filter(|a| a.movido) {
            linea(
                &mut d,
                &[a.desde, mas(a.desde, a.delta)],
                tono_del_eje(a.delta),
                1.5,
            );
            rotulo = Some(en_metros(largo(a.delta)));
        }
        if let Some(r) = self
            .raton
            .filter(|_| self.herramienta != Herramienta::Elegir)
            && let Some(p) = m.a_pantalla(r.punto)
        {
            let (radio, t) = match r.a {
                Enganche::Extremo | Enganche::Medio => (5.0, Tono::Naranja),
                _ => (3.0, Tono::Azul),
            };
            d.discos.push((p, radio * m.escala, t));
        }
        if !self.cifras.is_empty() {
            rotulo = Some(format!("{} m", self.cifras));
        }
        if let (Some(t), Some(p)) = (rotulo, self.raton_px) {
            d.rotulos.push((al_lado(p, m), t));
        }
        d
    }

    /// Un trozo de la rejilla del plano alrededor de donde se dibuja. En el
    /// suelo y a su altura ya esta la del croquis.
    fn rejilla(&self, m: &Mirada, d: &mut Dibujo) {
        let en_el_suelo = self.plano == Plano::Suelo && self.nivel.z.abs() < 1e-9;
        if self.plano == Plano::Hoja || en_el_suelo || self.herramienta == Herramienta::Elegir {
            return;
        }
        let (u, v, _) = self.plano.ejes();
        let centro = self.raton.map_or(self.nivel, |r| {
            let q = r.punto;
            let n = producto(u, v);
            mas(q, por(n, escalar(menos(self.nivel, q), n)))
        });
        let s = self.salto(centro, m) * METRO * 5.0;
        const N: i32 = 8;
        let a_salto = |e: Pt3| por(e, (escalar(centro, e) / s).round() * s - escalar(centro, e));
        let centro = mas(centro, mas(a_salto(u), a_salto(v)));
        let medio = f64::from(N) * s;
        for i in -N..=N {
            let k = f64::from(i) * s;
            for (e, f) in [(u, v), (v, u)] {
                let c = mas(centro, por(e, k));
                d.rayas.extend(
                    m.tramo(menos(c, por(f, medio)), mas(c, por(f, medio)))
                        .map(|t| (t, Tono::Suave, m.escala)),
                );
            }
        }
    }
}

/// Lo que queda de `d` en el plano de `u` y `v`.
fn en_plano(d: Pt3, u: Pt3, v: Pt3) -> Pt3 {
    mas(por(u, escalar(d, u)), por(v, escalar(d, v)))
}

/// Un rectangulo cerrado entre dos esquinas; nada si no tiene ancho o alto.
pub fn esquinas(a: Pt3, b: Pt3, u: Pt3, v: Pt3) -> Option<Vec<Pt3>> {
    let d = menos(b, a);
    let (du, dv) = (por(u, escalar(d, u)), por(v, escalar(d, v)));
    if largo(du) < 1e-6 || largo(dv) < 1e-6 {
        return None;
    }
    Some(vec![a, mas(a, du), mas(mas(a, du), dv), mas(a, dv), a])
}

/// Donde va el letrero que sigue al raton.
fn al_lado(p: Pt, m: &Mirada) -> Pt {
    Pt {
        x: p.x + 16.0 * m.escala,
        y: p.y + 14.0 * m.escala,
    }
}

/// **Levantar un trazo** `d`: su copia arriba (`true`) y los postes que unen
/// las dos (`false`). Un poste por esquina; en un circulo o una curva
/// cerrada, cuatro; en un trazo abierto a mano, uno en cada punta.
pub fn levantar(p: &[Pt3], d: Pt3) -> Vec<(Vec<Pt3>, bool)> {
    let n = p.len();
    if n == 0 {
        return Vec::new();
    }
    let cerrado = n > 2 && largo(menos(p[0], p[n - 1])) < 1e-6;
    let vueltas = if cerrado { n - 1 } else { n };
    let donde: Vec<usize> = if n <= PUNTOS_CON_VERTICES {
        (0..vueltas).collect()
    } else if cerrado {
        (0..4).map(|k| k * vueltas / 4).collect()
    } else {
        vec![0, n - 1]
    };
    let mut v = Vec::new();
    if n > 1 {
        v.push((p.iter().map(|q| mas(*q, d)).collect(), true));
    }
    v.extend(donde.into_iter().map(|i| (vec![p[i], mas(p[i], d)], false)));
    v
}

fn tono_del_eje(d: Pt3) -> Tono {
    let n = normalizado(d);
    if n.x.abs() > 1.0 - 1e-9 {
        Tono::X
    } else if n.y.abs() > 1.0 - 1e-9 {
        Tono::Y
    } else if n.z.abs() > 1.0 - 1e-9 {
        Tono::Z
    } else {
        Tono::Azul
    }
}

/// Una medida del croquis, en metros.
pub fn en_metros(unidades: f64) -> String {
    format!("{:.2} m", unidades / METRO)
}

/// Sin el polvo de las cuentas (`5.6E-14` donde toca un cero).
fn limpio(p: Pt3) -> Pt3 {
    let r = |v: f64| (v * 1e9).round() / 1e9 + 0.0;
    p3(r(p.x), r(p.y), r(p.z))
}

fn punto_json(p: Pt3) -> Json {
    let mut o = Objeto::nuevo();
    for (k, v) in [("x", p.x), ("y", p.y), ("z", p.z)] {
        o.poner(k, numero(v));
    }
    Json::Objeto(o)
}

// ------------------------------------------------------------ la paleta

/// Lo que se elige en la paleta.
#[derive(Debug, Clone, PartialEq)]
pub enum EnLaPaleta {
    Color(String),
    Grosor(f64),
    Pincel(Pincel),
    Material(Material),
    Opacidad(f64),
}

/// El panel de colores y gruesos: su fondo y cada casilla, en pixeles.
/// `derecha` y `arriba` son la esquina de donde cuelga.
pub fn paleta(
    colores: &[String],
    derecha: f64,
    arriba: f64,
    e: f64,
) -> ([f64; 4], Vec<([f64; 4], EnLaPaleta)>) {
    const POR_FILA: usize = 7;
    let (lado, relleno) = (30.0 * e, 6.0 * e);
    let filas = colores.len().div_ceil(POR_FILA);
    let (ancho, alto) = (
        lado * POR_FILA as f64 + 2.0 * relleno,
        lado * (filas + 4) as f64 + 2.0 * relleno,
    );
    let (x0, y0) = ((derecha - ancho).max(0.0), arriba);
    let casilla = |fila: usize, col: usize| {
        let (x, y) = (
            x0 + relleno + col as f64 * lado,
            y0 + relleno + fila as f64 * lado,
        );
        [x, y, x + lado, y + lado]
    };
    let mut v: Vec<([f64; 4], EnLaPaleta)> = colores
        .iter()
        .enumerate()
        .map(|(i, c)| {
            (
                casilla(i / POR_FILA, i % POR_FILA),
                EnLaPaleta::Color(c.clone()),
            )
        })
        .collect();
    v.extend(
        GROSORES
            .iter()
            .enumerate()
            .map(|(i, g)| (casilla(filas, i), EnLaPaleta::Grosor(*g))),
    );
    // Debajo, la punta, de que esta hecha la tinta y lo que tapa.
    let abajo: [Vec<EnLaPaleta>; 3] = [
        PINCELES.map(EnLaPaleta::Pincel).to_vec(),
        Material::TODOS.map(EnLaPaleta::Material).to_vec(),
        OPACIDADES.map(EnLaPaleta::Opacidad).to_vec(),
    ];
    for (f, fila) in abajo.into_iter().enumerate() {
        for (i, x) in fila.into_iter().enumerate() {
            v.push((casilla(filas + 1 + f, i), x));
        }
    }
    ([x0, y0, x0 + ancho, y0 + alto], v)
}

/// Un recorte que lo coge todo: para comprobar que una vista vuelve igual.
#[cfg(test)]
const ENTERO: super::Recorte = super::Recorte {
    x0: 0.0,
    y0: 0.0,
    x1: 1.0,
    y1: 1.0,
};

#[cfg(test)]
mod pruebas;
