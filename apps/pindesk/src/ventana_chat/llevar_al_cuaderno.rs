//! **Llevar al cuaderno arrastrando** (17-nov-2026, el dueno: «en los
//! cuadernos, que en Windows se pueda jalar y soltar al cuaderno directamente
//! cualquier documento, de forma que los pueda ordenar tambien todo de acuerdo
//! a lo que necesite»).
//!
//! Dos caminos llegan aqui, y los dos acaban igual:
//!
//! - **Una burbuja del chat** (un documento, una foto, una nota, un lienzo,
//!   otro cuaderno…) que se agarra y se arrastra en cualquier direccion (sin
//!   «deslizar para responder» en Windows desde el 17-nov-2026). Dentro de la
//!   ventana, el fantasma de lo que se lleva la sigue y la tarjeta de un
//!   cuaderno del hilo de debajo se resalta: soltarla ahi la mete en el.
//!   **Fuera de la ventana, a otro programa**: el arrastre de siempre
//!   (`pindesk_pin::arrastrar`), con el fichero de verdad.
//! - **Ficheros del Explorador o del escritorio** que pasan por encima
//!   (`EventoOverlay::FicherosEncima`, OLE: `pindesk_shell::soltar_encima`).
//!   Soltados en la tarjeta de un cuaderno entran en el chat como siempre
//!   que se suelta en el (`adjuntar`) y dentro del cuaderno; soltados en
//!   otro sitio, el cuadro de enviar de siempre.
//!
//! **Sin barra ni bandeja** (29-nov-2026, el dueno: «cuando arrastro un
//! archivo no debe aparecer la barra lateral; arrastro para mandarlo a otra
//! aplicacion, no para ordenarlo dentro de PinDesk»): la barra de soltar que
//! salia del borde de la pantalla con todos los cuadernos y los chats, y la
//! bandeja de dentro del chat que la suplia, se fueron. **Esc** cancela.
//!
//! Cada movimiento solo mira cajas, con la ultima posicion
//! (`docs/investigacion/2026-11-11-arrastre-del-lienzo.md`).

use pindesk_geom::{Punto, Rect};
use pindesk_proyecto::carpeta_de_paginas as cp;
use pindesk_render::{Pintor, RectF};
use pindesk_store::{Catalogo, Ubicacion};
use pindesk_ui::chat::Disposicion;

use super::{Abierto, Efecto, Pinta, area_del_historial, carpetas, con_alfa, mi, rf};

/// Que se lleva.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Que {
    /// El mensaje del chat, por su posicion en `Abierto::mensajes`.
    Mensaje(usize),
    /// Ficheros de fuera, que aun no son mensajes.
    Ficheros,
}

/// Lo que se esta llevando.
#[derive(Debug, Clone)]
pub(super) struct Llevar {
    pub que: Que,
    /// Donde va el raton (en la ventana).
    pub ahora: Punto,
    /// El cuaderno del hilo que hay debajo ahora, por su posicion en
    /// `Abierto::mensajes`.
    pub sobre: Option<usize>,
}

impl Llevar {
    /// **Empieza a llevar `que`**.
    pub(super) fn empezar(que: Que, ahora: Punto) -> Llevar {
        Llevar {
            que,
            ahora,
            sobre: None,
        }
    }

    /// **Lo que hay debajo de `l`**: la tarjeta de un cuaderno del hilo
    /// donde pueda ir lo que se lleva. Solo cajas: se llama en cada
    /// movimiento.
    pub(super) fn mirar(&mut self, a: &Abierto, d: &Disposicion, escala: u32, l: Punto) {
        self.ahora = l;
        let area = area_del_historial(d, a, escala);
        self.sobre = tarjeta_bajo(a, area, l).filter(|&j| match self.que {
            Que::Mensaje(i) => a
                .mensajes
                .get(i)
                .is_some_and(|m| cp::puede_ir_en(m, &a.mensajes[j], &a.mensajes)),
            Que::Ficheros => cp::Carpeta::de_mensaje(&a.mensajes[j]).is_some(),
        });
    }
}

/// **El cuaderno del hilo bajo `l`** para ficheros soltados sin haberlos
/// visto pasar (sin OLE, solo `WM_DROPFILES`).
pub(super) fn tarjeta_para_ficheros(
    a: &Abierto,
    d: &Disposicion,
    escala: u32,
    l: Punto,
) -> Option<usize> {
    let area = area_del_historial(d, a, escala);
    tarjeta_bajo(a, area, l).filter(|&j| cp::Carpeta::de_mensaje(&a.mensajes[j]).is_some())
}

/// **La tarjeta de cuaderno del hilo bajo `l`**, por su posicion en los
/// mensajes.
fn tarjeta_bajo(a: &Abierto, area: Rect, l: Punto) -> Option<usize> {
    let c = a.colocado.borrow();
    let scroll = a
        .scroll
        .unwrap_or_else(|| pindesk_ui::historial::scroll_maximo(area, a.alto.get()));
    let cual = pindesk_ui::historial::mensaje_en(area, &c.puestos, scroll, l)?;
    let j = c.mensaje(cual)?;
    a.mensajes.get(j).filter(|m| cp::es_carpeta(m)).map(|_| j)
}

/// **Suelta el mensaje `i`** en el cuaderno del hilo de debajo (`sobre`).
/// Sin nada debajo, no hace nada.
pub(super) fn soltar_mensaje(
    ubicacion: &Ubicacion,
    a: &mut Abierto,
    i: usize,
    sobre: Option<usize>,
    textos: &Catalogo,
) -> Efecto {
    let Some(id) = sobre.and_then(|j| a.mensajes.get(j)).map(|m| m.id.clone()) else {
        return Efecto::Nada;
    };
    carpetas::anadir(ubicacion, a, i, &id, textos)
}

/// **Ficheros soltados en el cuaderno `j`** del hilo: entran en el chat
/// como siempre (`adjuntar`, sin pie) y, uno a uno, en el cuaderno. Dice
/// donde entraron.
pub(super) fn soltar_ficheros(
    ubicacion: &Ubicacion,
    a: &mut Abierto,
    rutas: &[std::path::PathBuf],
    j: usize,
    identidad: &str,
    textos: &Catalogo,
) -> Efecto {
    let Some(destino) = a.mensajes.get(j).map(|m| m.id.clone()) else {
        return Efecto::Aviso(textos.t("carpeta-no-esta"));
    };
    let mut entraron = 0usize;
    let mut ultimo = Efecto::Nada;
    for ruta in rutas {
        let nombre = ruta
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "archivo".into());
        let bytes = match std::fs::read(ruta) {
            Ok(b) => b,
            Err(e) => {
                tracing::warn!(?e, ruta = %ruta.display(), "no se pudo leer");
                continue;
            }
        };
        if let Err(e) = super::adjuntar(ubicacion, a, identidad, &nombre, &bytes, "") {
            tracing::warn!(?e, nombre, "no se pudo guardar el adjunto");
            continue;
        }
        let i = a.mensajes.len() - 1;
        ultimo = carpetas::anadir(ubicacion, a, i, &destino, textos);
        entraron += 1;
    }
    if entraron == 0 {
        return Efecto::Aviso(textos.t("carpeta-no-entro"));
    }
    if entraron > 1
        && let Some(c) = a.mensajes.iter().find(|m| m.id == destino)
    {
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("n", entraron as i64);
        args.set("carpeta", super::nombre_de_la_fila(c, textos));
        return Efecto::Aviso(textos.t_args("carpeta-metidos", &args));
    }
    ultimo
}

/// **Pinta lo que se lleva**: la tarjeta de debajo resaltada y el fantasma
/// junto al cursor. Encima del historial.
pub(super) fn pintar(p: &Pintor, d: &Disposicion, c: &Pinta, a: &Abierto) {
    let Some(ll) = &a.llevar else {
        return;
    };
    let (tema, escala, textos) = (c.tema, c.escala, c.textos);
    let e = escala as f32 / 100.0;
    let area = area_del_historial(d, a, escala);
    // La tarjeta del hilo de debajo: su caja, resaltada.
    if let Some(j) = ll.sobre {
        let co = a.colocado.borrow();
        let scroll = a
            .scroll
            .map(|s| s + a.corrimiento.get())
            .unwrap_or_else(|| pindesk_ui::historial::scroll_maximo(area, a.alto.get()));
        if let Some(cual) = co.puesto_de(j)
            && let Some(puesto) = co.puestos.get(cual)
        {
            let b = Rect {
                y: puesto.burbuja.y + area.y - scroll,
                ..puesto.burbuja
            };
            if b.abajo() > area.y && b.y < area.abajo() {
                p.rellenar_redondeado(rf(b), 12.0 * e, con_alfa(tema.enviar, 0.22));
                p.trazar(rf(b), 3.0 * e, tema.enviar);
            }
        }
    }
    // El fantasma: lo que se lleva, pegado al cursor.
    let rotulo = match ll.que {
        Que::Mensaje(i) => a
            .mensajes
            .get(i)
            .map(|m| super::nombre_de_la_fila(m, textos))
            .unwrap_or_default(),
        Que::Ficheros => String::new(),
    };
    if !rotulo.is_empty() {
        let w = 220.0 * e;
        let h = 40.0 * e;
        let fantasma = RectF {
            x: ll.ahora.x as f32 + 14.0 * e,
            y: ll.ahora.y as f32 + 10.0 * e,
            ancho: w,
            alto: h,
        };
        p.rellenar_redondeado(fantasma, 10.0 * e, con_alfa(tema.barra, 0.92));
        p.trazar(fantasma, 1.5 * e, tema.enviar);
        p.icono(
            &mi::DESCRIPTION,
            RectF {
                x: fantasma.x + 10.0 * e,
                y: fantasma.y + (h - 20.0 * e) / 2.0,
                ancho: 20.0 * e,
                alto: 20.0 * e,
            },
            tema.texto,
        );
        let (_, th) = p.medir_texto(&rotulo, 13.0 * e);
        p.texto_linea(
            &rotulo,
            fantasma.x + 38.0 * e,
            fantasma.y + (h - th) / 2.0,
            13.0 * e,
            w - 46.0 * e,
            tema.texto,
        );
    }
}
