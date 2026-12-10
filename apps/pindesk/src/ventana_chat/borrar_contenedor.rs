//! **Borrar una clase borra todo lo que contiene** (Android 0.246,
//! `guardados/BorrarContenedorUi.kt`; la logica, pura, en
//! `pindesk_proyecto::contenedores`).
//!
//! Antes, borrar la tarjeta de una clase, una reunion o un cuaderno quitaba
//! solo la tarjeta y lo de dentro salia suelto en el chat. Ahora, si lo que
//! se borra lleva algo dentro, se pregunta con cuantos elementos: «Borrar
//! todo», «Conservar las fotos en el chat» (las fotos se quedan, sin su
//! `enGrabacion`) o «Cancelar». Todo va junto a la papelera.

use pindesk_proyecto::{almacen, contenedores, cuaderno};
use pindesk_store::Catalogo;

use super::Abierto;

/// Lo que se decidio.
pub(super) enum Que {
    /// Nada que contenga otras cosas: se borra como siempre (con su
    /// pregunta de siempre).
    Normal,
    /// Ya preguntado: estos son los indices que se borran.
    Estos {
        indices: Vec<usize>,
        /// El nombre del contenedor, para «Borrado «…» con N elementos».
        nombre: String,
        /// Cuantos se van de dentro (sin lo elegido).
        dentro: usize,
        /// Las fotos que se conservaron en el chat, tal como eran: el
        /// «Deshacer» las devuelve a su clase.
        sueltas: Vec<cuaderno::Mensaje>,
    },
    Cancelar,
}

fn con(textos: &Catalogo, clave: &str, pares: &[(&str, String)]) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    for (k, v) in pares {
        args.set(*k, v.clone());
    }
    textos.t_args(clave, &args)
}

/// Si lo elegido (`indices` de `a.mensajes`) lleva contenedores, pregunta y
/// devuelve todo lo que se borra; si no, [`Que::Normal`].
pub(super) fn que_borrar(
    hwnd: windows::Win32::Foundation::HWND,
    textos: &Catalogo,
    raiz: &std::path::Path,
    a: &Abierto,
    indices: &[usize],
) -> Que {
    let elegidos: Vec<cuaderno::Mensaje> = indices
        .iter()
        .filter_map(|&i| a.mensajes.get(i).cloned())
        .collect();
    let plan = contenedores::plan(&elegidos, &a.mensajes);
    if !plan.con_contenido() {
        return Que::Normal;
    }
    let titulo = if plan.nombre.trim().is_empty() {
        textos.t("borr-cont-pregunta-sin-nombre")
    } else {
        con(
            textos,
            "borr-cont-pregunta",
            &[("nombre", plan.nombre.clone())],
        )
    };
    let texto = con(
        textos,
        "borr-cont-texto",
        &[
            ("n", plan.cuantos().to_string()),
            (
                "dias",
                pindesk_sincro::borrados::DIAS_EN_LA_PAPELERA.to_string(),
            ),
        ],
    );
    let hay_fotos = !plan.fotos().is_empty();
    let eleccion = if hay_fotos {
        pindesk_shell::dialogo::elegir_entre_tres(
            hwnd,
            &titulo,
            &texto,
            &textos.t("borr-cont-borrar-todo"),
            &textos.t("borr-cont-conservar-fotos"),
            &textos.t("borr-cancelar"),
        )
    } else if pindesk_shell::confirmar_destructivo(hwnd, &titulo, &texto) {
        pindesk_shell::dialogo::Eleccion::Si
    } else {
        pindesk_shell::dialogo::Eleccion::Luego
    };
    let conservar_fotos = match eleccion {
        pindesk_shell::dialogo::Eleccion::Si => false,
        pindesk_shell::dialogo::Eleccion::No => true,
        pindesk_shell::dialogo::Eleccion::Luego => return Que::Cancelar,
    };
    let sueltas: Vec<cuaderno::Mensaje> = if conservar_fotos {
        plan.fotos().into_iter().cloned().collect()
    } else {
        Vec::new()
    };
    if conservar_fotos {
        // Las fotos se quedan como mensajes sueltos de verdad.
        let carpeta = almacen::carpeta(raiz, &a.ficha.id);
        for f in plan.fotos() {
            if let Err(e) = cuaderno::cambiar(&carpeta, &f.id, contenedores::soltar_de_la_grabacion)
            {
                tracing::warn!(?e, "no se pudo soltar la foto de su clase");
            }
        }
    }
    let van: std::collections::HashSet<&str> = plan
        .a_borrar(conservar_fotos)
        .into_iter()
        .map(|m| m.id.as_str())
        .collect();
    let indices: Vec<usize> = a
        .mensajes
        .iter()
        .enumerate()
        .filter(|(_, m)| van.contains(m.id.as_str()))
        .map(|(i, _)| i)
        .collect();
    Que::Estos {
        dentro: van.len().saturating_sub(plan.elegidos.len()),
        indices,
        nombre: plan.nombre.clone(),
        sueltas,
    }
}
