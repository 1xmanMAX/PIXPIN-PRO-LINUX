//! **PinDesk en Flow Launcher y el catalogo** (9-nov-2026, el id `flow`,
//! docs/licencias.md), como `ProveedorDeFlow.kt` de Android: sin `flow` a la
//! vista no se ensena nada de PinDesk en Flow, y sin poder usarlo no se hace
//! lo que pide.
//!
//! El plugin (`pindesk-lanzador`) corre en el proceso de Flow: la puerta es
//! de la app, en dos sitios.
//!
//! - **Lo que el plugin ensena al buscar** (lo lee el del disco, sin la app):
//!   la app deja `<raiz>/cache/flow-puerta.json` ([`al_dia`]) cuando `flow`
//!   esta oculto o falta entrar con Google, con el titulo y el subtitulo ya en
//!   el idioma de la app; el plugin contesta entonces un solo resultado que
//!   lo dice (`apps/pindesk-lanzador/src/puerta.rs`). Sin el fichero, como
//!   siempre.
//! - **Lo que el plugin pide** (cada pedido suyo lleva `"origen": "flow"`):
//!   [`frenar`] lo para si `flow` no se puede usar. Oculto: un globo que dice
//!   que no esta; de Pro sin Pro: la hoja «Función Pro». Falta entrar: lo para
//!   antes la puerta de la cuenta de `main` (todo pedido), que abre la
//!   ventana de entrar.
//!
//! En la edicion completa todo esta abierto y el fichero no existe.

use std::path::Path;
use std::sync::Mutex;

use pindesk_cuenta::ids;
use pindesk_store::Catalogo;
use serde_json::{Value, json};

/// El fichero que lee el plugin, en `<raiz>/cache` (el mismo nombre que
/// `pindesk_lanzador::puerta::FICHERO`).
pub const FICHERO: &str = "flow-puerta.json";

/// Como esta PinDesk en Flow ahora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Puerta {
    Abierta,
    /// Oculta en el catalogo (la restringida).
    Oculta,
    /// Falta entrar con Google (la cuenta obligatoria).
    Entrar,
}

/// La puerta de ahora (sin red: lo guardado).
pub fn ahora() -> Puerta {
    if pindesk_cuenta::falta_entrar() {
        Puerta::Entrar
    } else if !pindesk_cuenta::ve(ids::FLOW) {
        Puerta::Oculta
    } else {
        Puerta::Abierta
    }
}

/// **Lo que se escribe para el plugin** (`None`: el fichero se quita). Pura.
pub fn contenido(p: Puerta, t: &Catalogo) -> Option<Value> {
    let (puerta, titulo, subtitulo) = match p {
        Puerta::Abierta => return None,
        Puerta::Oculta => (
            "oculta",
            t.t("flow-no-disponible-titulo"),
            t.t("flow-no-disponible-texto"),
        ),
        Puerta::Entrar => (
            "entrar",
            t.t("flow-entrar-titulo"),
            t.t("flow-entrar-texto"),
        ),
    };
    Some(json!({ "version": 1, "puerta": puerta, "titulo": titulo, "subtitulo": subtitulo }))
}

/// **Pone al dia el fichero del plugin** si la puerta cambio desde la ultima
/// vez (al arrancar y en cada vuelta del bucle de `main`: si no cambio, solo
/// mira lo de la cuenta, que esta en memoria).
pub fn al_dia(raiz: &Path, t: &Catalogo) {
    static ULTIMA: Mutex<Option<Puerta>> = Mutex::new(None);
    let p = ahora();
    {
        let mut u = ULTIMA.lock().unwrap_or_else(|e| e.into_inner());
        if *u == Some(p) {
            return;
        }
        *u = Some(p);
    }
    tracing::info!(?p, "PinDesk en Flow: la puerta para el plugin");
    if let Err(e) = escribir(raiz, contenido(p, t).as_ref()) {
        tracing::warn!(?e, "no se pudo dejar la puerta de Flow para el plugin");
    }
}

fn escribir(raiz: &Path, v: Option<&Value>) -> std::io::Result<()> {
    let carpeta = raiz.join("cache");
    let ruta = carpeta.join(FICHERO);
    match v {
        None => match std::fs::remove_file(&ruta) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
        Some(v) => {
            std::fs::create_dir_all(&carpeta)?;
            // Entero o nada: el plugin lo puede leer en cualquier momento.
            let tmp = carpeta.join(format!("{FICHERO}.{}.tmp", std::process::id()));
            std::fs::write(&tmp, v.to_string())?;
            std::fs::rename(&tmp, &ruta)
        }
    }
}

/// Si el pedido viene del plugin de Flow (`"origen": "flow"`).
pub fn es_de_flow(json: &str) -> bool {
    serde_json::from_str::<Value>(json)
        .ok()
        .and_then(|v| Some(v.get("origen")?.as_str()? == "flow"))
        .unwrap_or(false)
}

/// Lo que hace el plugin solo para pintar sus resultados (los iconos de
/// las extensiones): no es «usar» PinDesk en Flow y no abre nada.
fn solo_para_pintar(json: &str) -> bool {
    serde_json::from_str::<Value>(json)
        .ok()
        .and_then(|v| Some(v.get("accion")?.as_str()? == "iconos"))
        .unwrap_or(false)
}

/// **La puerta de un pedido.** `None`: adelante. `Some(aviso)`: no se hace;
/// `aviso` es lo que dice el globo (si es de Pro, la hoja «Función Pro» ya
/// esta abierta y no hay globo).
pub fn frenar(json: &str, t: &Catalogo) -> Option<Option<String>> {
    if !es_de_flow(json) || solo_para_pintar(json) {
        return None;
    }
    if crate::hoja_pro::exigir(ids::FLOW) {
        return None;
    }
    Some((!pindesk_cuenta::ve(ids::FLOW)).then(|| t.t("flow-no-disponible-texto")))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_origen_se_lee_del_pedido() {
        assert!(es_de_flow(
            r#"{"pindesk":1,"accion":"chat","texto":"x","origen":"flow"}"#
        ));
        assert!(!es_de_flow(r#"{"pindesk":1,"accion":"chat","texto":"x"}"#));
        assert!(!es_de_flow(r#"{"pindesk":1,"origen":"otro"}"#));
        assert!(!es_de_flow("roto"));
        assert!(solo_para_pintar(
            r#"{"pindesk":1,"accion":"iconos","origen":"flow"}"#
        ));
    }

    #[test]
    fn abierta_quita_el_fichero_y_las_otras_dicen_su_texto() {
        for idioma in pindesk_store::Idioma::TODOS {
            let t = Catalogo::nuevo(idioma);
            assert_eq!(contenido(Puerta::Abierta, &t), None);
            for (p, cual) in [(Puerta::Oculta, "oculta"), (Puerta::Entrar, "entrar")] {
                let v = contenido(p, &t).unwrap();
                assert_eq!(v["puerta"], cual);
                assert!(!v["titulo"].as_str().unwrap().is_empty());
                assert!(!v["subtitulo"].as_str().unwrap().is_empty());
            }
        }
    }

    #[test]
    fn el_fichero_se_escribe_entero_y_se_quita() {
        let d = std::env::temp_dir().join(format!("pindesk-puerta-flow-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let t = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let v = contenido(Puerta::Oculta, &t).unwrap();
        escribir(&d, Some(&v)).unwrap();
        let leido: Value =
            serde_json::from_slice(&std::fs::read(d.join("cache").join(FICHERO)).unwrap()).unwrap();
        assert_eq!(leido, v);
        escribir(&d, None).unwrap();
        assert!(!d.join("cache").join(FICHERO).exists());
        // Quitarlo otra vez no es un fallo.
        escribir(&d, None).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }
}
