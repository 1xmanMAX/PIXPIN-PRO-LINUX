//! pindesk-cad — ver planos DWG y DXF en una ventana como un pin, fluido
//! aunque el plano sea grande y el equipo modesto.
//!
//! - [`leer`]: abrir el fichero con `lector-cad` (la libreria propia).
//! - [`convertir`]: del plano a rayas y triangulos ([`modelo::Modelo`]).
//! - [`modelo`]: lo que va a la tarjeta grafica, ordenado para dibujar solo
//!   lo que se ve, y su cache en disco.

// `!(x > 0.0)` es a proposito en todo el crate: un NaN (un plano roto) no
// es mayor que cero y se rechaza en la misma comparacion.
#![allow(clippy::neg_cmp_op_on_partial_ord)]
// Fuera de Windows (Linux, Apple) no van las ventanas del visor ni lo que
// pinta en la tarjeta (D3D11): `gpu`, `gpu3d`, `gpu_orto`, `ventana`,
// `ventana3d` y `ventana_civil` quedan tras `cfg(windows)`. Leer, convertir,
// teselar, medir y pintar en la CPU (`pruebas_png`) es Rust puro y vale en
// todas partes. Lo que solo usan esas ventanas (las piezas de la barra, el
// satelite, las pastillas) queda sin usar fuera de Windows hasta que haya
// visor alli: de ahi el `allow(dead_code)`.
#![cfg_attr(not(windows), allow(dead_code))]

/// Acercar el plano sin vaiven: la rueda, el pellizco y la camara suave.
pub mod a_la_vista;
pub mod acercar;
pub mod anotado;
/// Cuanto se pinta mientras se mueve el plano (como Android).
pub mod calidad;
/// La camara del plano, los enganches y las medidas (sin Windows).
pub mod camara;
/// Encender y apagar las capas de un plano (como Android).
pub mod capas;
/// Lo de Civil 3D al lado del plano leido: el sistema de coordenadas, los
/// puntos COGO y las IMAGE (Android 0.236).
pub mod civil;
pub mod convertir;
pub mod convertir3d;
pub mod croquis;
/// Lo que pasa al pintar un visor (fps, dibujos, lo quitado), al registro.
pub mod diagnostico;
/// Las ortofotos ECW, con el lector propio (Android 0.237).
pub mod ecw;
/// Lo que dice un plano (capas, bloques, textos, cotas, areas), para
/// preguntarle desde el asistente (PXINFO, como Android).
/// Una foto de un modelo 3D en la CPU, para el asistente.
pub mod foto3d;
#[cfg(windows)]
pub mod gpu;
#[cfg(windows)]
pub mod gpu3d;
/// Las nubes de puntos en la tarjeta.
#[cfg(windows)]
pub mod gpu_nube;
/// La ortofoto de un plano de Civil 3D, debajo del plano (Android 0.236).
#[cfg(windows)]
pub mod gpu_orto;
pub mod iconos;
/// El plano sigue un poco al soltarlo (como Android).
pub mod inercia;
pub mod info;
pub mod leer;
pub mod letras;
/// El boton que deja el visor limpio, visto desde el visor.
pub mod limpio;
pub mod marcadores;
pub mod modelo;
pub mod modelo3d;
/// Las nubes de puntos: leerlas, tocar un punto y como se ven.
pub mod nube;
/// La camara del modelo 3D (sin Windows).
pub mod orbita;
/// La ortofoto del plano: buscarla, leerla reducida y colocarla.
pub mod ortofoto;
/// Las otras vistas y laminas del mismo modelo (un Revit) desde el visor de
/// planos.
pub mod otras_vistas;
/// Las presentaciones del plano (espacio papel con sus ventanas graficas),
/// Android 0.237.
pub mod presentaciones;
pub mod proxy;
/// Pintar un plano en la CPU: para las pruebas y, desde el 12-nov-2026,
/// para el asistente (`mirar_zona`: la zona de un plano en una imagen).
/// Guardarlo a PNG, solo con el rasgo `pintar-png` (las pruebas de la app).
pub mod pruebas_png;
/// El raton de juego del paseo (capturado, se mira sin clic ni arrastrar).
#[cfg(windows)]
mod raton_de_juego;
/// El recorte de una ventana grafica (para las presentaciones).
pub mod recorte;
pub mod regla;
pub mod relleno;
/// El fondo de satelite bajo el plano, apagable (Android 0.256+).
pub mod satelite;
pub mod shx;
pub mod teselar;
pub mod texto;
mod trayecto_svg;
/// Rectangulos, rayas y capas en pantalla (sin Windows).
pub(crate) mod trazos;
/// El modelo 3D en trozos con su caja: solo se pinta lo que cae en la
/// pantalla (como Android).
pub mod trozos3d;
#[cfg(windows)]
pub mod ventana;
#[cfg(windows)]
pub mod ventana3d;
/// Las coordenadas de un plano de Civil 3D en el visor (Android 0.236).
pub mod ventana_civil;
pub mod web;
