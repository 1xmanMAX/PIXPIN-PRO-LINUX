//! pindesk-render — el backend de dibujo: Direct2D + DirectWrite en Windows
//! y, fuera de Windows, la CPU (`src/cpu/`: tiny-skia y ab_glyph) con el
//! mismo `Pintor`, los mismos nombres y el mismo significado.
//!
//! Frontera unica de dibujo del proyecto: todo lo que se pinta pasa por
//! aqui. Este crate habla con el sistema; `unsafe` permitido con `// SAFETY:`
//! en cada bloque. El bucle de render es dirigido por eventos, nunca por
//! fotogramas: sin trabajo no se dibuja nada, y de ahi sale el 0% de CPU.
#![deny(clippy::undocumented_unsafe_blocks)]

#[cfg(windows)]
pub mod motor;
#[cfg(not(windows))]
#[path = "cpu/motor.rs"]
pub mod motor;

pub use motor::{Color, ErrorRender, MotorRender, premultiplicar, validar_tamano_rgba};

#[cfg(windows)]
pub mod accesible;
#[cfg(not(windows))]
#[path = "cpu/accesible.rs"]
pub mod accesible;
pub mod cache_presupuesto;
#[cfg(windows)]
pub mod capa_estatica;
#[cfg(windows)]
pub mod foto_capa;
#[cfg(windows)]
pub mod fuera_de_pantalla;
#[cfg(windows)]
mod glifos_en_color;
#[cfg(windows)]
pub mod grafito;
#[cfg(windows)]
pub mod grano;
#[cfg(windows)]
mod halo;
pub mod hoja_iconos;
#[cfg(windows)]
pub mod hoja_office;
pub mod icono;
pub mod iconos_excalidraw;
#[cfg(windows)]
pub mod idioma;
#[cfg(windows)]
pub mod imprimir;
#[cfg(windows)]
pub mod imprimir_moderno;
#[cfg(windows)]
pub mod lectura;
#[cfg(windows)]
pub mod letras;
#[cfg(not(windows))]
#[path = "cpu/letras.rs"]
pub mod letras;
#[cfg(windows)]
pub mod lienzo;
#[cfg(not(windows))]
#[path = "cpu/lienzo.rs"]
pub mod lienzo;
#[cfg(windows)]
pub mod mapa_de_vista;
pub mod memoria;
pub mod oscuro;

/// Lo que solo existe en el pintor de CPU (fuera de Windows).
/// Lo que solo existe en el pintor de CPU (fuera de Windows).
#[cfg(not(windows))]
mod cpu {
    pub(crate) mod icono;
    pub(crate) mod texto;
}
#[cfg(not(windows))]
pub use motor::Mapa;
#[cfg(windows)]
pub mod pagina_office;
#[cfg(windows)]
pub mod perdida;
#[cfg(windows)]
pub mod puntos;
/// Los fotogramas de DWM para medir la latencia del arrastre (Windows 11,
/// buscados en `dcomp.dll` al usarse; en Windows 10, nada).
#[cfg(windows)]
pub mod reloj_dwm;
#[cfg(windows)]
pub mod superficie;
#[cfg(windows)]
pub mod tinta;
pub mod trayecto_svg;
#[cfg(windows)]
pub mod vectorial;

#[cfg(windows)]
pub use superficie::{RitmoComposicion, Superficie};

#[cfg(windows)]
pub use capa_estatica::{CapaEstatica, Estampa, sigue_valiendo};
#[cfg(windows)]
pub use foto_capa::FotoDeCapa;
#[cfg(windows)]
pub use grafito::{CacheGrafito, MapaGrafito};
#[cfg(windows)]
pub use grano::{CacheGrano, GRADOS_DEL_GRANO};
pub use lienzo::{EstiloTexto, Interpolacion, Pintor, RectF, Tramo};
#[cfg(windows)]
pub use tinta::{CacheTinta, PasoTrayecto, pasos_de_tinta, retardo_nitido};
