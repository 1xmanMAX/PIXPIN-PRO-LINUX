//! **Lo que el asistente pide al servidor de PinDesk con la sesion de la
//! cuenta** (12-nov-2026, puerto de `asistente/AlServidorDePinDesk.kt` de
//! Android v0.206): los documentos de verdad (`pindesk_artefactos::
//! documento`) y la memoria de las clases (`/v1/memoria`). La clave de Claude
//! esta alli; aqui solo viaja la sesion (`Authorization: Bearer`), nunca a
//! `tracing`.
//!
//! - [`Servidor`]: la red de verdad (WinHTTP, `pindesk_ia::nube::http`), con
//!   la forma de `pindesk_artefactos::documento::Red`.
//! - [`documentos_disponibles`] / [`memoria_disponible`]: si se le ofrecen
//!   al modelo `crear_documento` y `preguntar_a_la_clase` ([`filtrar`]): con
//!   sesion y la funcion abierta en el catalogo. Si el servidor dice que no,
//!   el resultado le pide al modelo que use Python.

use pindesk_ia::herramientas::Herramienta;
use pindesk_ia::nube::http;
use serde_json::Value;

/// Lo mas que se lee de una respuesta (un documento entero en base64).
const LIMITE: usize = 48 * 1024 * 1024;

/// **El servidor con la sesion de esta cuenta.**
pub struct Servidor {
    base: &'static str,
    sesion: String,
}

impl std::fmt::Debug for Servidor {
    // A mano: la sesion nunca sale por `{:?}`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Servidor")
            .field("base", &self.base)
            .finish()
    }
}

impl Servidor {
    /// Si la compilacion trae servidor y se entro con la cuenta (el
    /// servidor mira el plan, el catalogo y el cupo en cada pedido).
    pub fn con_sesion() -> Option<Servidor> {
        if cfg!(test) {
            return None;
        }
        let (base, sesion) = pindesk_cuenta::asistente_por_el_servidor()?;
        Some(Servidor { base, sesion })
    }

    fn cabeceras(&self, con_cuerpo: bool) -> Vec<(&'static str, String)> {
        let mut c = vec![
            ("Authorization", format!("Bearer {}", self.sesion)),
            (
                "anthropic-version",
                pindesk_ia::nube::claude::VERSION_API.to_string(),
            ),
        ];
        if con_cuerpo {
            c.push(("content-type", "application/json".into()));
        }
        c
    }

    fn hacer(&self, metodo: &str, ruta: &str, cuerpo: &[u8]) -> Option<(u32, String)> {
        let url = format!("{}{ruta}", self.base);
        match http::pedir(
            metodo,
            &url,
            &self.cabeceras(!cuerpo.is_empty()),
            cuerpo,
            LIMITE,
        ) {
            Ok(r) => Some((r.codigo, String::from_utf8_lossy(&r.cuerpo).into_owned())),
            Err(http::Fallo::Http { codigo, cuerpo, .. }) => Some((codigo, cuerpo)),
            Err(http::Fallo::Red(d)) => {
                tracing::info!(%d, ruta, "asistente: sin conexion con el servidor de PinDesk");
                None
            }
        }
    }

    /// `POST` con un JSON.
    pub fn post(&self, ruta: &str, cuerpo: &Value) -> Option<(u32, String)> {
        let bytes = serde_json::to_vec(cuerpo).ok()?;
        self.hacer("POST", ruta, &bytes)
    }
}

impl pindesk_ia::artefactos::documento::Red for Servidor {
    fn post(&self, ruta: &str, cuerpo: &Value) -> Option<(u32, String)> {
        Servidor::post(self, ruta, cuerpo)
    }

    fn get(&self, ruta: &str) -> Option<(u32, String)> {
        self.hacer("GET", ruta, &[])
    }

    fn delete(&self, ruta: &str) {
        let _ = self.hacer("DELETE", ruta, &[]);
    }
}

/// Si hay servidor y sesion en este equipo.
pub fn con_sesion() -> bool {
    !cfg!(test) && pindesk_cuenta::asistente_por_el_servidor().is_some()
}

/// **Si se le ofrece `crear_documento`**: con sesion y la funcion abierta.
pub fn documentos_disponibles() -> bool {
    con_sesion() && pindesk_cuenta::puede(pindesk_cuenta::ids::ASISTENTE_DOCUMENTOS)
}

/// **Si se ofrece la memoria de las clases** (y `preguntar_a_la_clase`).
pub fn memoria_disponible() -> bool {
    con_sesion() && pindesk_cuenta::puede(pindesk_cuenta::ids::MEMORIA_CLASES)
}

/// **Las herramientas que van por el servidor**, solo si se pueden usar.
pub fn filtrar(mut herramientas: Vec<Herramienta>) -> Vec<Herramienta> {
    let documentos = documentos_disponibles();
    let memoria = memoria_disponible();
    herramientas.retain(|h| match h.nombre.as_str() {
        pindesk_ia::artefactos::DOCUMENTO => documentos,
        pindesk_ia::artefactos::CLASE => memoria,
        _ => true,
    });
    herramientas
}
