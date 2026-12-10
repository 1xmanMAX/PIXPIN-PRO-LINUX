//! **Las figuras de serie del servidor** (Android v0.207.0,
//! `servidor/pindesk/src/figuras.mjs`): el indice y cada paquete, por el
//! mismo WinHTTP y el mismo servidor que la cuenta.
//!
//! - `GET /v1/figuras`: el indice, en JSON
//!   (`pindesk_motor2d::figuras_del_servidor::leer_indice`).
//! - `GET /v1/figuras/<id>`: el paquete en gzip, tal cual (la huella la
//!   comprueba quien lo guarda).
//!
//! **Sin sesion**, como en Android: el servidor las da a todos (son las de
//! serie) con un tope por IP; mandar la sesion no aporta nada y la dejaria en
//! un registro mas. Bloquea: se llama desde un hilo de fondo.

use pindesk_ia::nube::http::{self, Fallo as FalloHttp};
use pindesk_licencia::documentos::error_de;

use crate::config;

/// Lo mas que pesa una respuesta: el paquete mas grande del catalogo son
/// unos cientos de KB comprimidos; 8 MB deja sitio a que crezca sin dejar
/// que una respuesta rota llene la memoria.
const LIMITE: usize = 8 * 1024 * 1024;

/// Por que no salio, en palabras para la ventana.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fallo {
    /// Esta compilacion no trae servidor.
    SinServidor,
    /// Sin red, DNS, TLS o tiempo.
    SinRed(String),
    /// 404: ese paquete ya no esta.
    NoExiste,
    /// 429: demasiadas peticiones seguidas.
    Demasiadas,
    /// Otro codigo del servidor.
    Otro(String),
}

impl std::fmt::Display for Fallo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fallo::SinServidor => f.write_str("sin servidor de PinDesk"),
            Fallo::SinRed(e) => write!(f, "sin conexion: {e}"),
            Fallo::NoExiste => f.write_str("no_existe"),
            Fallo::Demasiadas => f.write_str("demasiados_intentos"),
            Fallo::Otro(e) => f.write_str(e),
        }
    }
}

fn de_http(f: FalloHttp) -> Fallo {
    match f {
        FalloHttp::Red(e) => Fallo::SinRed(e),
        FalloHttp::Http { codigo: 404, .. } => Fallo::NoExiste,
        FalloHttp::Http { codigo: 429, .. } => Fallo::Demasiadas,
        FalloHttp::Http { codigo, cuerpo, .. } => Fallo::Otro(format!(
            "el servidor dijo {codigo}: {}",
            error_de(&cuerpo).unwrap_or_else(|| cuerpo.chars().take(160).collect())
        )),
    }
}

fn get(ruta: &str, acepta: &str) -> Result<Vec<u8>, Fallo> {
    let base = config::servidor().ok_or(Fallo::SinServidor)?;
    http::pedir(
        "GET",
        &format!("{base}{ruta}"),
        &[("Accept", acepta.to_string())],
        &[],
        LIMITE,
    )
    .map(|r| r.cuerpo)
    .map_err(de_http)
}

/// Si esta compilacion puede pedir figuras (trae la direccion del servidor;
/// no hace falta la clave publica: no hay nada firmado que comprobar).
pub fn hay_servidor() -> bool {
    config::servidor().is_some()
}

/// **El indice** (`GET /v1/figuras`), en texto.
pub fn indice() -> Result<String, Fallo> {
    let b = get(
        pindesk_motor2d::figuras_del_servidor::RUTA,
        "application/json",
    )?;
    String::from_utf8(b).map_err(|_| Fallo::Otro("el indice no es texto".into()))
}

/// **Un paquete** (`GET /v1/figuras/<id>`), en gzip tal cual. Un id que no
/// vale ni se pide.
pub fn paquete(id: &str) -> Result<Vec<u8>, Fallo> {
    let ruta = pindesk_motor2d::figuras_del_servidor::ruta_de(id).ok_or(Fallo::NoExiste)?;
    get(&ruta, "application/gzip")
}
