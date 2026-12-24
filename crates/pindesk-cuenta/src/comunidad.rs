//! **La galeria de la comunidad**, por el mismo WinHTTP y el mismo servidor
//! que la cuenta (Android `Comunidad.kt`). Lo que va y lo que viene lo arma y
//! lo lee `pindesk_licencia::comunidad`. Bloquea: desde un hilo de fondo.
//!
//! La sesion va siempre que la hay, como en Android: sin ella, la lista no
//! sabria decir que le gusta al usuario ni cuales son suyas. **Publicar solo
//! pasa por [`publicar`]**, con un borrador al que no le falta nada.

pub use pindesk_licencia::comunidad::*;

use pindesk_ia::nube::http::{self, Fallo as FalloHttp};

use crate::config;

/// Lo mas que pesa una lista.
const LIMITE_LISTA: usize = 1024 * 1024;

/// Por que no salio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fallo {
    /// Esta compilacion no trae servidor.
    SinServidor,
    /// Hace falta la cuenta y no hay.
    SinCuenta,
    SinRed(String),
    Negado(Negativa),
    /// Contesto algo que no se entiende.
    Raro,
    /// Lo que llego no es lo publicado, o no es de un tipo admitido.
    NoEsLoPublicado,
    TipoNoAdmitido,
    Falta(Falta),
}

/// Si esta compilacion puede hablar con la galeria.
pub fn hay_servidor() -> bool {
    config::servidor().is_some()
}

fn sesion() -> Option<String> {
    crate::con(|x| x.g.sesion.clone()).filter(|s| !s.is_empty())
}

fn pedir(
    metodo: &str,
    ruta: &str,
    cuerpo: &[u8],
    con_cuenta: bool,
    limite: usize,
) -> Result<Vec<u8>, Fallo> {
    let base = config::servidor().ok_or(Fallo::SinServidor)?;
    let mut cabeceras = vec![("Accept", "application/json".to_string())];
    match sesion() {
        Some(s) => cabeceras.push(("Authorization", format!("Bearer {s}"))),
        None if con_cuenta => return Err(Fallo::SinCuenta),
        None => {}
    }
    if metodo == "POST" {
        cabeceras.push(("Content-Type", "application/json".to_string()));
    }
    http::pedir(metodo, &format!("{base}{ruta}"), &cabeceras, cuerpo, limite)
        .map(|r| r.cuerpo)
        .map_err(|f| match f {
            FalloHttp::Red(e) => Fallo::SinRed(e),
            FalloHttp::Http { codigo, cuerpo, .. } => Fallo::Negado(negativa(codigo, &cuerpo)),
        })
}

/// **Explorar**: cuantas hay y las de esta pagina.
pub fn lista(
    tipo: Option<Tipo>,
    busqueda: &str,
    orden: Orden,
    desde: usize,
) -> Result<(usize, Vec<Item>), Fallo> {
    let r = ruta_de_lista(tipo, busqueda, orden, desde);
    leer_lista(&pedir("GET", &r, &[], false, LIMITE_LISTA)?).ok_or(Fallo::Raro)
}

/// **«Mis aportes»**, con como va cada uno.
pub fn mias() -> Result<Vec<Item>, Fallo> {
    let b = pedir("GET", &format!("{RUTA}/mias"), &[], true, LIMITE_LISTA)?;
    leer_lista(&b).map(|(_, l)| l).ok_or(Fallo::Raro)
}

/// La portada (PNG o JPEG).
pub fn vista(id: &str) -> Result<Vec<u8>, Fallo> {
    let r = ruta_de(id, "vista").ok_or(Fallo::Raro)?;
    pedir("GET", &r, &[], false, MAX_VISTA)
}

/// **Descarga** lo publicado y comprueba que es lo que dice la galeria.
pub fn descargar(it: &Item) -> Result<Vec<u8>, Fallo> {
    if !se_admite(&it.archivo) {
        return Err(Fallo::TipoNoAdmitido);
    }
    let r = ruta_de(&it.id, "archivo").ok_or(Fallo::Raro)?;
    // Con holgura: el tope del servidor se puede subir.
    let b = pedir("GET", &r, &[], false, MAX_ARCHIVO * 4)?;
    if es_lo_publicado(&b, it) {
        Ok(b)
    } else {
        Err(Fallo::NoEsLoPublicado)
    }
}

pub fn gusta(id: &str, si: bool) -> Result<Item, Fallo> {
    let r = ruta_de(id, "gusta").ok_or(Fallo::Raro)?;
    let cuerpo = serde_json::json!({ "si": si }).to_string();
    leer_item(&pedir("POST", &r, cuerpo.as_bytes(), true, LIMITE_LISTA)?).ok_or(Fallo::Raro)
}

pub fn denunciar(id: &str, motivo: &str) -> Result<(), Fallo> {
    let r = ruta_de(id, "denunciar").ok_or(Fallo::Raro)?;
    let motivo: String = motivo.trim().chars().take(MAX_MOTIVO).collect();
    let cuerpo = serde_json::json!({ "motivo": motivo }).to_string();
    pedir("POST", &r, cuerpo.as_bytes(), true, LIMITE_LISTA).map(|_| ())
}

/// Quita de la galeria una propia.
pub fn borrar(id: &str) -> Result<(), Fallo> {
    let r = ruta_de(id, "borrar").ok_or(Fallo::Raro)?;
    pedir("POST", &r, b"{}", true, LIMITE_LISTA).map(|_| ())
}

/// **Publica** (o sube una version nueva): lo que esta en `b` pasa a poder
/// verlo y descargarlo cualquiera en cuanto se revise.
pub fn publicar(b: &Borrador) -> Result<Item, Fallo> {
    let cuerpo = b.cuerpo().map_err(Fallo::Falta)?;
    leer_item(&pedir("POST", RUTA, &cuerpo, true, LIMITE_LISTA)?).ok_or(Fallo::Raro)
}
