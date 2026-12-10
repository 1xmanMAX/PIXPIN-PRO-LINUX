//! **Hablar con Google y con el servidor de PinDesk** (WinHTTP, en el hilo
//! de quien llama). Las rutas son las de `servidor/pindesk`:
//! `POST /v1/entrar`, `POST /v1/correo/codigo`, `POST /v1/correo/entrar`,
//! `GET /v1/estado`, `GET /v1/catalogo`, `GET /v1/version`.

use std::sync::atomic::AtomicBool;

use pindesk_ia::conexiones::guardado::Cliente;
use pindesk_ia::conexiones::{Servicio, oauth};
use pindesk_ia::nube::http::{self, Fallo as FalloHttp};
use pindesk_licencia::Respuesta;
use pindesk_licencia::correo::{self, Envio, FalloCodigo, FalloEnvio};
use pindesk_licencia::documentos::error_de;
use serde_json::Value;

use crate::config;

/// Entrar con Google para la cuenta de PinDesk: solo `openid email profile`,
/// sin tocar nada de su Drive. `select_account`: que elija la cuenta aunque
/// el navegador ya tenga una abierta.
const GOOGLE: Servicio = Servicio {
    id: "pindesk_cuenta",
    nombre: "PinDesk",
    autorizar: "https://accounts.google.com/o/oauth2/v2/auth",
    token: "https://oauth2.googleapis.com/token",
    revocar: "",
    api: "",
    subida: "",
    alcances: &["openid", "email", "profile"],
    extra_autorizar: &[("prompt", "select_account")],
    consola: "console.cloud.google.com",
};

/// Por que no salio.
#[derive(Debug, Clone)]
pub(crate) enum Fallo {
    /// 401: la sesion ya no vale (o Google no dejo entrar).
    SinSesion,
    /// 403: la cuenta esta bloqueada desde el panel.
    Bloqueada,
    /// Sin red, DNS, TLS, tiempo.
    SinRed(String),
    Otro(String),
}

impl Fallo {
    pub(crate) fn mensaje(&self) -> String {
        match self {
            Fallo::SinSesion => "sin_sesion".into(),
            Fallo::Bloqueada => "cuenta_bloqueada".into(),
            Fallo::SinRed(e) => format!("sin conexion: {e}"),
            Fallo::Otro(e) => e.clone(),
        }
    }
}

fn de_http(f: FalloHttp) -> Fallo {
    match f {
        FalloHttp::Red(e) => Fallo::SinRed(e),
        FalloHttp::Http { codigo: 401, .. } => Fallo::SinSesion,
        FalloHttp::Http { codigo: 403, .. } => Fallo::Bloqueada,
        FalloHttp::Http { codigo, cuerpo, .. } => Fallo::Otro(format!(
            "el servidor dijo {codigo}: {}",
            error_de(&cuerpo).unwrap_or_else(|| cuerpo.chars().take(160).collect())
        )),
    }
}

fn base() -> Result<&'static str, Fallo> {
    config::servidor().ok_or_else(|| Fallo::Otro("sin servidor de PinDesk".into()))
}

const LIMITE_RESPUESTA: usize = 512 * 1024;

fn get(ruta: &str, sesion: Option<&str>) -> Result<Vec<u8>, Fallo> {
    let mut cab = vec![("Accept", "application/json".to_string())];
    if let Some(s) = sesion {
        cab.push(("Authorization", format!("Bearer {s}")));
    }
    http::pedir(
        "GET",
        &format!("{}{ruta}", base()?),
        &cab,
        &[],
        LIMITE_RESPUESTA,
    )
    .map(|r| r.cuerpo)
    .map_err(de_http)
}

/// Abre el navegador del sistema. Solo `https://`.
pub(crate) fn abrir_navegador(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("direccion no segura".into());
    }
    pindesk_shell::abrir::abrir(std::path::Path::new(url))
        .map_err(|e| format!("no se pudo abrir el navegador: {}", e.message()))
}

/// **Entrar con Google** y en el servidor: el `id_token` de Google (su `aud`
/// es el ID de escritorio, que tiene que estar en `GOOGLE_CLIENT_IDS` del
/// servidor) a `POST /v1/entrar`. Bloquea hasta que vuelve el navegador (o
/// `parar`, o 5 minutos).
pub(crate) fn entrar_con_google(parar: &AtomicBool) -> Result<Respuesta, Fallo> {
    let (id, secreto) = config::cliente_google()
        .ok_or_else(|| Fallo::Otro("sin ID de cliente de Google".into()))?;
    let cliente = Cliente {
        id: id.into(),
        secreto: secreto.into(),
    };
    let v = oauth::autorizar_valor(
        &GOOGLE,
        &GOOGLE.extremos(),
        &cliente,
        &abrir_navegador,
        parar,
        oauth::ESPERA,
    )
    .map_err(Fallo::Otro)?;
    let id_token = v
        .get("id_token")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .ok_or_else(|| Fallo::Otro("Google no dio el id_token".into()))?;
    let cuerpo = serde_json::json!({ "idToken": id_token }).to_string();
    let r = http::pedir(
        "POST",
        &format!("{}/v1/entrar", base()?),
        &[
            ("Content-Type", "application/json".to_string()),
            ("Accept", "application/json".to_string()),
        ],
        cuerpo.as_bytes(),
        LIMITE_RESPUESTA,
    )
    .map_err(|f| match f {
        // En `/v1/entrar` un 400 tambien es que el servidor no acepto el
        // token (Android 0.254: «401/400, el servidor rechazo la cuenta»).
        FalloHttp::Http { codigo: 400, .. } => Fallo::Otro("token_no_valido (400)".into()),
        f => match de_http(f) {
            // En `/v1/entrar` un 401 es que el servidor no acepto el token de
            // Google (lo mas comun: falta el ID de escritorio en
            // GOOGLE_CLIENT_IDS).
            Fallo::SinSesion => Fallo::Otro("token_no_valido".into()),
            otro => otro,
        },
    })?;
    Respuesta::de(&r.cuerpo).map_err(Fallo::Otro)
}

/// **Borra la cuenta en el servidor** (Android `Cuenta.borrarCuenta`,
/// `c78f78af`): `DELETE /v1/cuenta` con la sesion.
pub(crate) fn borrar_cuenta(sesion: &str) -> pindesk_licencia::borrar_cuenta::Resultado {
    use pindesk_licencia::borrar_cuenta::{RUTA, Resultado, resultado_de};
    let Ok(base) = base() else {
        return Resultado::Error;
    };
    match http::pedir(
        "DELETE",
        &format!("{base}{RUTA}"),
        &[
            ("Accept", "application/json".to_string()),
            ("Authorization", format!("Bearer {sesion}")),
        ],
        &[],
        LIMITE_RESPUESTA,
    ) {
        Ok(_) => Resultado::Borrada,
        Err(FalloHttp::Http { codigo, .. }) => resultado_de(codigo),
        Err(FalloHttp::Red(_)) => Resultado::SinConexion,
    }
}

/// Un `POST` con JSON al servidor: lo que contesto (2xx) o el fallo.
fn post_json(ruta: &str, cuerpo: &Value) -> Result<Vec<u8>, FalloHttp> {
    let base =
        config::servidor().ok_or_else(|| FalloHttp::Red("sin servidor de PinDesk".into()))?;
    http::pedir(
        "POST",
        &format!("{base}{ruta}"),
        &[
            ("Content-Type", "application/json".to_string()),
            ("Accept", "application/json".to_string()),
        ],
        cuerpo.to_string().as_bytes(),
        LIMITE_RESPUESTA,
    )
    .map(|r| r.cuerpo)
}

/// El `error` y un numero (`reenviarEn`, `quedan`) del JSON de un fallo.
fn error_y(cuerpo: &str, campo: &str) -> (Option<String>, Option<u32>) {
    let v: Option<Value> = serde_json::from_str(cuerpo).ok();
    let error = v
        .as_ref()
        .and_then(|v| v.get("error")?.as_str().map(str::to_string));
    let n = v
        .as_ref()
        .and_then(|v| v.get(campo)?.as_u64())
        .map(|n| n.min(u32::MAX as u64) as u32);
    (error, n)
}

/// **Pide el codigo de 6 cifras** para entrar con `correo` (ya normalizado):
/// `POST /v1/correo/codigo` (Android `EntradaPorCorreo`).
pub(crate) fn pedir_codigo(direccion: &str) -> Envio {
    match post_json(
        "/v1/correo/codigo",
        &serde_json::json!({ "correo": direccion }),
    ) {
        Ok(c) => {
            let v: Option<Value> = serde_json::from_slice(&c).ok();
            let en = v
                .as_ref()
                .and_then(|v| v.get("reenviarEn")?.as_u64())
                .map(|n| n.min(3600) as u32);
            correo::envio_de(200, None, en)
        }
        Err(FalloHttp::Red(_)) => Envio::Fallo {
            que: FalloEnvio::SinRed,
            reenviar_en: None,
        },
        Err(FalloHttp::Http { codigo, cuerpo, .. }) => {
            let (error, en) = error_y(&cuerpo, "reenviarEn");
            correo::envio_de(codigo, error.as_deref(), en)
        }
    }
}

/// **Entra con el codigo**: `POST /v1/correo/entrar`, que contesta lo mismo
/// que `/v1/entrar` (la sesion, la cuenta y la licencia firmadas).
pub(crate) fn entrar_con_codigo(direccion: &str, codigo: &str) -> Result<Respuesta, FalloCodigo> {
    let cuerpo = serde_json::json!({ "correo": direccion, "codigo": codigo });
    match post_json("/v1/correo/entrar", &cuerpo) {
        Ok(c) => Respuesta::de(&c).map_err(|e| {
            tracing::warn!("cuenta: respuesta del correo que no se entiende: {e}");
            FalloCodigo::Otro(200)
        }),
        Err(FalloHttp::Red(e)) => {
            tracing::info!("cuenta: sin red al entrar con el correo ({e})");
            Err(FalloCodigo::SinRed)
        }
        Err(FalloHttp::Http { codigo, cuerpo, .. }) => {
            let (error, quedan) = error_y(&cuerpo, "quedan");
            Err(correo::fallo_al_entrar(codigo, error.as_deref(), quedan))
        }
    }
}

/// **Lo de ahora con la sesion**: licencia, catalogo, cupo y la sesion
/// renovada.
pub(crate) fn estado(sesion: &str) -> Result<Respuesta, Fallo> {
    Respuesta::de(&get("/v1/estado", Some(sesion))?).map_err(Fallo::Otro)
}

/// El catalogo firmado (igual para todos), sin sesion.
pub(crate) fn catalogo() -> Result<Value, Fallo> {
    serde_json::from_slice(&get("/v1/catalogo", None)?).map_err(|e| Fallo::Otro(e.to_string()))
}

/// La ultima version, firmada.
pub(crate) fn version() -> Result<Value, Fallo> {
    serde_json::from_slice(&get("/v1/version", None)?).map_err(|e| Fallo::Otro(e.to_string()))
}

/// Lo de las releases de GitHub: 30 releases con sus notas caben de sobra.
const LIMITE_RELEASES: usize = 4 * 1024 * 1024;

/// **Las ultimas releases de GitHub** (`url` de
/// `pindesk_licencia::version::url_de_releases`), sin token: el repositorio
/// publico contesta a cualquiera (60 preguntas por hora y direccion, y aqui
/// se pregunta cada 6 horas). Un repositorio privado contesta 404.
pub(crate) fn releases(url: &str) -> Result<Value, FalloHttp> {
    let r = http::pedir(
        "GET",
        url,
        &[
            ("Accept", "application/vnd.github+json".to_string()),
            ("X-GitHub-Api-Version", "2022-11-28".to_string()),
        ],
        &[],
        LIMITE_RELEASES,
    )?;
    serde_json::from_slice(&r.cuerpo).map_err(|e| FalloHttp::Red(e.to_string()))
}

/// **Si el servidor contesta ahora** (`GET /salud`, Android 0.278
/// `Cuenta.servidorResponde`): antes de abrir el navegador de Google.
pub(crate) fn salud() -> bool {
    let Ok(b) = base() else {
        return false;
    };
    http::pedir("GET", &format!("{b}/salud"), &[], &[], 16 * 1024).is_ok()
}

/// **Una imagen de un aviso** (solo `https://`, como mucho `limite` bytes).
pub(crate) fn imagen(url: &str, limite: usize) -> Result<Vec<u8>, String> {
    if !pindesk_licencia::avisos::es_https(url) {
        return Err("direccion no segura".into());
    }
    http::pedir("GET", url, &[], &[], limite)
        .map(|r| r.cuerpo)
        .map_err(|e| format!("{e:?}"))
}

/// Los avisos de la app, firmados (`/v1/avisos`, Android 0.278).
pub(crate) fn avisos() -> Result<Value, Fallo> {
    serde_json::from_slice(&get("/v1/avisos", None)?).map_err(|e| Fallo::Otro(e.to_string()))
}
