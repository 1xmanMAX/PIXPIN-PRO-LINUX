//! pindesk-codec — codificacion y decodificacion de imagen.
//!
//! Este crate habla con librerias C. El `unsafe` esta permitido, pero cada
//! bloque lleva su comentario `// SAFETY:`.
//!
//! **Fuera de Windows** (Linux; ver docs/investigacion/2026-12-10-linux.md)
//! lo que alli hace el sistema queda tras `#[cfg(windows)]` y tiene su
//! pareja con la misma firma: los formatos de WIC los lee `image` con mas
//! formatos compilados (GIF, TIFF, ICO, TGA, QOI, PNM; HEIC, AVIF, JPEG XL y
//! RAW dan `ErrorCodec::NoSoportadoAqui`), leer reducido es leer entera y
//! reducir, y el portapapeles va por `arboard` (X11 y Wayland).
#![deny(clippy::undocumented_unsafe_blocks)]

pub mod cosido;
pub mod filtros;
pub mod gif;
pub mod imagen;
pub mod portapapeles;
pub mod sticker;
pub mod sujeto;
pub mod vista;
pub mod wic;

pub use cosido::{
    Cosedor, Orden, Plan, Resultado, SIN_ENCAJE, encontrar_desplazamiento, es_lisa, firmas,
    franjas_fijas,
};
pub use gif::{ErrorGif, OpcionesGif, codificar as codificar_gif};
pub use imagen::{
    ErrorCodec, FormatoImagen, ImagenRgba, cargar, codificar_png, guardar, redimensionar,
};
#[cfg(windows)]
pub use portapapeles::construir_hdrop;
pub use portapapeles::{
    ContenidoPortapapeles, copiar_ficheros, copiar_imagen, copiar_imagen_y_ficheros, copiar_texto,
    leer,
};
