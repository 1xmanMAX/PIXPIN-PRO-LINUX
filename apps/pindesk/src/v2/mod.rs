//! **El sistema de diseno v2** (6-oct-2026): los colores, radios, letras y
//! medidas que comparten las cuatro ventanas del rediseno (galeria, tareas,
//! timeline y lecciones), y las piezas que se repetian en cada una (el aviso
//! de abajo, el boton de icono, la tarjeta, el estado vacio, pegar del
//! portapapeles).
//!
//! POR QUE un modulo aparte: cada ventana se habia hecho su propia copia de
//! `blanco()`, `mezcla()`, `encoger()`, su aviso y su boton, con valores que
//! ya no casaban (un aviso con radio 10 y otro con 14, tres azules). El
//! revisor lo marco como lo que mas restaba. Aqui hay UNA fuente: si un valor
//! cambia, cambia en las cuatro.
//!
//! Los valores son los mas usados hoy en las maquetas v2 (`*2*.dc.html`), en
//! pixeles logicos: se multiplican por la escala del monitor al pintar.

#![forbid(unsafe_code)]

pub mod aviso;
pub mod boton;
pub mod color;
pub mod geom;
pub mod pegar;
pub mod pista;
pub mod tarjeta;
pub mod tema;

pub use boton::boton_icono;
pub use tarjeta::vacio;

// ---------------------------------------------------------------- colores

// Los colores ya no son constantes oscuras (el v2 nacio sin tema claro):
// salen de `tema`, que sigue el dia o la noche y el color del tema del chat.
pub use tema::{pal, velo};

/// La letra y el enlace del **cristal oscuro** de lo que flota encima de
/// todo (el aviso de abajo, la pista): va oscuro de dia y de noche, como el
/// cristal de los visores, y por eso su tinta no cambia con el tema.
pub const TINTA_CRISTAL: pindesk_render::Color = crate::caja_dibujo::hex(0xF5F5F7);
pub const ENLACE_CRISTAL: pindesk_render::Color = crate::caja_dibujo::hex(0x64D2FF);

// ---------------------------------------------------------------- radios

/// La chapita de un atajo o un numero.
#[allow(dead_code)] // lo adoptan tareas y timeline en la siguiente tanda
pub const RADIO_CHAPA: f32 = 5.0;
pub const RADIO_BOTON: f32 = 10.0;
pub const RADIO_TARJETA: f32 = 12.0;
/// Lo que flota sobre lo demas: menu, aviso, barra, caja.
pub const RADIO_FLOTANTE: f32 = 14.0;

// ---------------------------------------------------------------- letras

#[allow(dead_code)] // lo adoptan tareas y timeline en la siguiente tanda
pub const LETRA_TITULO_VENTANA: f32 = 17.0;
#[allow(dead_code)] // lo adoptan tareas y timeline en la siguiente tanda
pub const LETRA_SUBTITULO: f32 = 12.0;
pub const LETRA_TITULO_TARJETA: f32 = 15.0;
pub const LETRA_CUERPO: f32 = 14.0;
pub const LETRA_SECUNDARIO: f32 = 13.0;
#[allow(dead_code)] // lo adoptan tareas y timeline en la siguiente tanda
pub const LETRA_CHAPA: f32 = 11.5;

// ---------------------------------------------------------------- medidas

#[allow(dead_code)] // lo adoptan tareas y timeline en la siguiente tanda
pub const CABECERA: f32 = 64.0;
/// Alto de un boton y de una caja de texto.
pub const BOTON: f32 = 40.0;
#[allow(dead_code)] // lo adoptan tareas y timeline en la siguiente tanda
pub const FILA_MENU: f32 = 44.0;
#[allow(dead_code)] // lo adoptan tareas y timeline en la siguiente tanda
pub const CHAPA: f32 = 20.0;
pub const MARGEN: f32 = 16.0;
pub const HUECO: f32 = 8.0;
pub const HUECO_GRANDE: f32 = 12.0;
/// Lo minimo que mide algo que se pulsa, aunque se vea mas pequeno: con
/// menos, el raton se queda corto (principio aprobado del v2).
pub const OBJETIVO_MINIMO: f32 = 40.0;
