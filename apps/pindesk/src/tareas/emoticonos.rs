//! **Las etiquetas de una tarea son sus emoticonos** (tareas-v4).
//!
//! El usuario (5-oct): «sobre eso haya el texto y algunas etiquetas que sean
//! emoticones, solo emoticones». No hay un campo de etiquetas en el
//! cuaderno (ni en el movil): las etiquetas son los emoticonos que ya se
//! escriben en la tarea. Desde la tarjeta de Android (9-dic-2026) van en
//! su texto, como los escribio; aqui solo queda separarlos donde haga
//! falta (`frase::a_la_vista`). El texto guardado no se toca.
//!
//! El parser, los tonos pastel y la pila de circulos viven en
//! `pindesk_timeline::emoticonos` (con sus pruebas), compartidos con el
//! timeline: antes habia dos copias que discrepaban (⌚ si aqui, no alli).
//! Aqui solo se reexporta lo que usan las tareas.

#![forbid(unsafe_code)]

pub use pindesk_timeline::emoticonos::emoticonos_de;
