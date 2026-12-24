//! **Los lectores de pantalla en el pintor de CPU** (fuera de Windows): las
//! mismas llamadas que `accesible.rs` (el Narrador por UI Automation), sin
//! nadie que las lea todavia. No hacen nada y no gastan: `que` ni se llama.

use pindesk_accesible::{Caja, Zona};

use crate::RectF;
use crate::lienzo::Pintor;

impl From<RectF> for Caja {
    fn from(r: RectF) -> Caja {
        Caja::nueva(r.x, r.y, r.ancho, r.alto)
    }
}

/// Lo que da [`Pintor::abrir_grupo`]: el grupo se cierra al soltarlo.
#[must_use = "el grupo se cierra al soltarlo"]
pub struct GrupoAbierto;

impl Pintor<'_> {
    /// Dice que es lo que se acaba de pintar (aqui, a nadie).
    pub fn accesible(&self, _que: impl FnOnce() -> Zona) {}

    /// Un grupo: lo que `pintar` apunte es suyo.
    pub fn grupo_accesible<R>(&self, _que: impl FnOnce() -> Zona, pintar: impl FnOnce() -> R) -> R {
        pintar()
    }

    /// Como [`Self::grupo_accesible`], hasta que se suelte lo que da.
    pub fn abrir_grupo(&self, _que: impl FnOnce() -> Zona) -> GrupoAbierto {
        GrupoAbierto
    }

    /// Si ya se dijo un control justo en `r`.
    pub fn ya_dicho(&self, _r: RectF) -> bool {
        false
    }
}
