//! **El chat «Ejemplos» al entrar** (Android `5ccc8c2d`, 6-dic-2026): la
//! primera vez que alguien entra con su cuenta en este PC, se crea el chat
//! con un ejemplo de cada cosa que PinDesk abre y se abre delante. La regla
//! y lo de disco son de `pindesk_proyecto::ejemplos`; aqui solo los ficheros
//! (dentro del `.exe`, unos 490 KB) y el abrirlo.

use pindesk_proyecto::ejemplos;
use pindesk_store::{Catalogo, Idioma, Ubicacion};

use crate::ventana_chat::OpcionesLienzo;

/// Los ficheros, por su ruta dentro de `ejemplos/`.
macro_rules! ficheros {
    ($($ruta:literal),* $(,)?) => {
        &[$(($ruta, include_bytes!(concat!("../recursos/ejemplos/", $ruta)) as &[u8])),*]
    };
}

const FICHEROS: &[(&str, &[u8])] = ficheros![
    "comunes/melodia.m4a",
    "comunes/pindesk-promo.mp4",
    "es/apuntes.md",
    "es/carta.docx",
    "es/casita.dxf",
    "es/casita.ifc",
    "es/cronograma.xer",
    "es/guia-rapida.pdf",
    "es/lienzo.excalidraw",
    "es/presentacion.pptx",
    "es/presupuesto.xlsx",
    "en/apuntes.md",
    "en/carta.docx",
    "en/casita.dxf",
    "en/casita.ifc",
    "en/cronograma.xer",
    "en/guia-rapida.pdf",
    "en/lienzo.excalidraw",
    "en/presentacion.pptx",
    "en/presupuesto.xlsx",
];

fn leer(ruta: &str) -> Option<Vec<u8>> {
    FICHEROS
        .iter()
        .find(|(r, _)| *r == ruta)
        .map(|(_, b)| b.to_vec())
}

/// **Al entrar**: `faltaba` es si faltaba entrar antes (nadie dentro). Si
/// toca (la primera vez en este PC, con la cuenta ya dentro), crea el chat
/// en su hilo y lo abre.
pub fn al_entrar(faltaba: bool, idioma: Idioma, ubicacion: Ubicacion, opciones: OpcionesLienzo) {
    let raiz = ubicacion.raiz().to_path_buf();
    if !ejemplos::abrir_al_entrar(
        !faltaba,
        pindesk_cuenta::con_cuenta(),
        ejemplos::ya_creados(&raiz),
    ) {
        return;
    }
    crear_y_abrir(idioma, ubicacion, opciones);
}

/// **Al arrancar recien instalada** (Android 0.278): sin cuenta obligatoria,
/// el chat «Ejemplos» delante la primera vez en este PC.
/// `recien_instalada`: no habia ajustes guardados al arrancar.
pub fn al_arrancar(
    recien_instalada: bool,
    idioma: Idioma,
    ubicacion: Ubicacion,
    opciones: OpcionesLienzo,
) {
    if !ejemplos::abrir_al_arrancar(
        pindesk_cuenta::cuenta_obligatoria(),
        pindesk_cuenta::con_cuenta(),
        ejemplos::ya_creados(ubicacion.raiz()),
        recien_instalada,
    ) {
        return;
    }
    crear_y_abrir(idioma, ubicacion, opciones);
}

/// Crea el chat en su hilo y lo abre.
fn crear_y_abrir(idioma: Idioma, ubicacion: Ubicacion, opciones: OpcionesLienzo) {
    let raiz = ubicacion.raiz().to_path_buf();
    let lanzado = std::thread::Builder::new()
        .name("ejemplos".into())
        .spawn(move || {
            let textos = Catalogo::nuevo(idioma);
            let t = |k: &str| textos.t(k);
            let ahora = pindesk_shell::entorno::ahora_utc_ms();
            match ejemplos::crear(&raiz, idioma.etiqueta(), &t, &leer, ahora) {
                Ok(Some(chat)) => {
                    tracing::info!("chat «Ejemplos» creado: se abre");
                    crate::ventana_chat::refrescar();
                    crate::ventana_chat::ir_a(idioma, ubicacion, opciones, chat, None);
                }
                Ok(None) => {}
                Err(e) => tracing::warn!(?e, "no se pudieron crear los ejemplos"),
            }
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el hilo de los ejemplos");
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn estan_todos_los_ficheros_de_los_ejemplos() {
        for idioma in ["es", "en"] {
            for a in ejemplos::ARCHIVOS {
                assert!(leer(&a.ruta(idioma)).is_some(), "falta {}", a.ruta(idioma));
            }
            assert!(leer(&format!("{idioma}/{}", ejemplos::LIENZO)).is_some());
        }
    }
}
