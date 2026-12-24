//! **El arbol de accesibilidad de cada ventana**, sacado de lo que pinta.
//!
//! PinDesk se dibuja a mano: para el Narrador o NVDA una ventana suya era un
//! rectangulo mudo. Aqui esta la pieza comun que lo arregla, sin Windows:
//!
//! - [`apunte`]: mientras se pinta un fotograma, el `Pintor` apunta cada
//!   texto que dibuja y cada control que se le dice (`Pintor::accesible`),
//!   con la caja y el recorte de ese momento. No hay una lista aparte que
//!   mantener: si algo deja de pintarse, deja de estar.
//! - [`arbol`]: con esos apuntes, un [`Arbol`] de elementos (papel, nombre,
//!   valor, estado, caja y accion), en el orden en que se lee.
//! - [`novedades`]: que cambio entre un arbol y el siguiente, para avisar
//!   solo de eso.
//! - [`ventana`]: lo ultimo que se pinto de cada ventana, para quien lo pida
//!   desde otro hilo.
//!
//! **Sin lector no cuesta nada**: hasta que alguien pregunta por una ventana
//! no se apunta ni un texto (una lectura de un atomico por fotograma y de un
//! `Cell` por texto).
//!
//! **Nada secreto**: un campo de clave ([`Papel::Clave`]) nunca lleva valor
//! ni lo pintado dentro, y lo que se pinta dentro de [`apunte::secreto`]
//! (codigos, claves a la vista) no se apunta. Y lo que aun asi parezca una
//! clave (un enlace con `?token=`) sale tapado ([`claves`]).
//!
//! El reparto por ventanas, en docs/accesibilidad-windows.md.
#![forbid(unsafe_code)]

pub mod apunte;
pub mod arbol;
pub mod claves;
pub mod novedades;
pub mod texto;
pub mod ventana;

pub use apunte::{Zona, apuntando};
pub use arbol::{Arbol, Elemento};
pub use novedades::Aviso;
pub use ventana::Ventana;

use pindesk_geom::Rect;

/// Que es un elemento, para el lector de pantalla.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Papel {
    /// La raiz: la ventana.
    Ventana,
    /// Una parte de la ventana con su nombre (la lista, la conversacion).
    Grupo,
    /// Un cuadro que espera una respuesta.
    Dialogo,
    BarraDeHerramientas,
    Boton,
    /// Si o no: casillas e interruptores.
    Casilla,
    /// Una de varias, excluyentes.
    Opcion,
    Pestana,
    Lista,
    /// Una fila de una lista (un chat, un mensaje).
    Fila,
    Menu,
    EntradaDeMenu,
    /// Una caja de escribir.
    Cuadro,
    /// Una caja de escribir una clave: se anuncia como protegida y nunca
    /// lleva lo escrito.
    Clave,
    Enlace,
    Imagen,
    Titulo,
    Texto,
    /// Lo que dice la aplicacion por su cuenta (el aviso de abajo).
    Aviso,
    Tabla,
    Celda,
    CabeceraDeColumna,
    /// Un lienzo, una pagina, un plano: se dice que es, no lo de dentro.
    Documento,
}

impl Papel {
    /// Si agrupa a otros: los textos de dentro siguen siendo suyos. Los
    /// demas se quedan con los textos que llevan pintados encima.
    pub fn agrupa(self) -> bool {
        matches!(
            self,
            Papel::Ventana
                | Papel::Grupo
                | Papel::Dialogo
                | Papel::BarraDeHerramientas
                | Papel::Lista
                | Papel::Menu
                | Papel::Tabla
                | Papel::Documento
        )
    }

    /// Si se llega a el con el teclado.
    pub fn se_enfoca(self) -> bool {
        matches!(
            self,
            Papel::Boton
                | Papel::Casilla
                | Papel::Opcion
                | Papel::Pestana
                | Papel::Fila
                | Papel::EntradaDeMenu
                | Papel::Cuadro
                | Papel::Clave
                | Papel::Enlace
                | Papel::Celda
        )
    }

    /// Si lleva texto que se escribe.
    pub fn se_escribe(self) -> bool {
        matches!(self, Papel::Cuadro | Papel::Clave)
    }

    /// Si sus hijos van en el orden en que se apuntaron (una lista ya viene
    /// en orden) y no segun donde caen.
    fn en_su_orden(self) -> bool {
        matches!(self, Papel::Lista | Papel::Menu | Papel::Tabla)
    }
}

/// Si un cambio se dice solo, sin que el foco este encima.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Vivo {
    #[default]
    No,
    /// Cuando el lector acabe lo que esta diciendo.
    Cortes,
    /// Cortando lo que este diciendo (un fallo).
    Urgente,
}

/// Una caja en pixeles de la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

impl Caja {
    pub fn nueva(x: f32, y: f32, ancho: f32, alto: f32) -> Caja {
        Caja { x, y, ancho, alto }
    }

    pub fn derecha(&self) -> f32 {
        self.x + self.ancho
    }

    pub fn abajo(&self) -> f32 {
        self.y + self.alto
    }

    pub fn vacia(&self) -> bool {
        // Con `!(> 0)` un NaN tambien es vacia.
        !(self.ancho > 0.0 && self.alto > 0.0)
    }

    pub fn centro(&self) -> (f32, f32) {
        (self.x + self.ancho / 2.0, self.y + self.alto / 2.0)
    }

    pub fn contiene(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.derecha() && y >= self.y && y < self.abajo()
    }

    /// Lo comun a las dos (vacia si no se tocan).
    pub fn cruce(&self, o: &Caja) -> Caja {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        Caja {
            x,
            y,
            ancho: (self.derecha().min(o.derecha()) - x).max(0.0),
            alto: (self.abajo().min(o.abajo()) - y).max(0.0),
        }
    }

    /// Si `o` la tapa entera (con un pixel de manga: los bordes caen en
    /// medios pixeles).
    pub fn tapada_por(&self, o: &Caja) -> bool {
        const MANGA: f32 = 1.0;
        !self.vacia()
            && self.x >= o.x - MANGA
            && self.y >= o.y - MANGA
            && self.derecha() <= o.derecha() + MANGA
            && self.abajo() <= o.abajo() + MANGA
    }
}

impl From<Rect> for Caja {
    fn from(r: Rect) -> Caja {
        Caja {
            x: r.x as f32,
            y: r.y as f32,
            ancho: r.ancho as f32,
            alto: r.alto as f32,
        }
    }
}

/// La clave de un elemento sacada de lo que lo distingue (el id de un
/// mensaje, la accion de un boton): la misma en cada fotograma, para que el
/// lector no pierda donde estaba.
pub fn clave(de: impl std::hash::Hash) -> u64 {
    use std::hash::Hasher;
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    de.hash(&mut h);
    // El 0 es la raiz.
    h.finish().max(1)
}

/// FNV-1a: estable entre ejecuciones y sin dependencias.
struct Fnv(u64);

impl std::hash::Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}
