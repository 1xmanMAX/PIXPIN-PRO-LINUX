//! **Los conectores de este PC** (Android `Conectores.kt`, `751dab1a`;
//! `docs/mcp.md`): la lista, sus clientes MCP, el inicio de sesion con
//! OAuth y lo que pinta Ajustes › Asistente › Conectores. Lo puro (el
//! cliente, el OAuth, las acciones) esta en `pindesk_agente::conectores`.
//!
//! - **Donde**: la lista (nombre, direccion, herramientas) en
//!   `%LOCALAPPDATA%\PinDesk\conectores\lista.json`; el secreto de cada uno
//!   (el token de la cabecera o los de OAuth), **cifrado con DPAPI** como la
//!   clave de Soniox (`crate::clave_de_soniox`), en
//!   `%LOCALAPPDATA%\PinDesk\claves\conector-<id>.clave`. Nada de esto esta
//!   en la carpeta de datos que se sincroniza o se exporta, ni en el TOML de
//!   ajustes, ni en `tracing`: un token se ensena con `claves::enmascarar`.
//! - **La red**: WinHTTP (`pindesk_ia::nube::http::abrir_mcp`), sin seguir
//!   redirecciones ni mandar las credenciales de Windows.
//! - **OAuth**: [`iniciar_sesion`] abre el navegador y espera la vuelta a
//!   `http://127.0.0.1:<puerto>/` (RFC 8252) en su hilo.
//! - **El agente**: [`acciones`] y [`usar`] (desde `agente_global::app`).
//!
//! Todo lo de la red va en un hilo de fondo; la ventana de Ajustes se
//! despierta al acabar ([`novedades`]).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use fluent_bundle::FluentArgs;
use pindesk_agente::conectores::acciones::{self as ac, AccionDeConector};
use pindesk_agente::conectores::oauth::{self, OAuthMcp, Tokens, Vuelta};
use pindesk_agente::conectores::{
    Auth, ClienteMcp, Conector, Credencial, Desafio, ErrorMcp, PeticionHttp, RespuestaHttp,
    ResultadoMcp, Transporte, cliente, conector,
};
use pindesk_ia::nube::{claves, http};
use serde_json::Value;

/// **La red de los conectores**: WinHTTP.
struct RedDeWindows;

impl Transporte for RedDeWindows {
    fn pedir(&self, p: &PeticionHttp) -> Result<RespuestaHttp, String> {
        let mut f =
            http::abrir_mcp(p.metodo, &p.url, &p.cabeceras, &p.cuerpo).map_err(|e| match e {
                http::Fallo::Red(m) => m,
                http::Fallo::Http { codigo, .. } => format!("{codigo}"),
            })?;
        let cabeceras = std::mem::take(&mut f.cabeceras);
        Ok(RespuestaHttp {
            codigo: f.codigo.min(u32::from(u16::MAX)) as u16,
            cabeceras,
            cuerpo: Box::new(f),
        })
    }
}

fn red() -> Arc<dyn Transporte> {
    Arc::new(RedDeWindows)
}

fn azar(b: &mut [u8]) {
    let a = pindesk_ia::conexiones::oauth::aleatorio(b.len());
    b.copy_from_slice(&a);
}

fn oauth() -> OAuthMcp {
    OAuthMcp::nuevo(red(), azar)
}

/// Como acabo lo ultimo de un conector (para su linea en Ajustes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Estado {
    Probando,
    Vale {
        herramientas: usize,
        servidor: Option<String>,
    },
    PideSesion,
    /// Esperando al navegador.
    Esperando,
    Fallo(String),
}

#[derive(Default)]
struct Todo {
    cargados: bool,
    lista: Vec<Conector>,
    clientes: HashMap<String, Arc<Mutex<ClienteMcp>>>,
    estados: HashMap<String, Estado>,
    /// Para cortar una espera al navegador (otra vez, o al quitar).
    espera: Option<Arc<AtomicBool>>,
}

static TODO: LazyLock<Mutex<Todo>> = LazyLock::new(Mutex::default);
static NOVEDADES: AtomicU64 = AtomicU64::new(0);

fn con<R>(f: impl FnOnce(&mut Todo) -> R) -> R {
    let mut g = TODO.lock().unwrap_or_else(|e| e.into_inner());
    if !g.cargados {
        g.lista = leer_lista();
        g.cargados = true;
    }
    f(&mut g)
}

/// Sube cuando cambia algo de los conectores: Ajustes repinta.
pub fn novedades() -> u64 {
    NOVEDADES.load(Ordering::SeqCst)
}

fn avisar(despertar: &(dyn Fn() + Send + Sync)) {
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
    despertar();
}

// ------------------------------------------------------------------ el disco

fn fichero() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    Some(
        pindesk_sistema::nombre::carpeta_local()?
            .join("conectores")
            .join("lista.json"),
    )
}

fn leer_lista() -> Vec<Conector> {
    fichero()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|t| conector::lista_de_json(&t))
        .unwrap_or_default()
}

fn escribir_lista(l: &[Conector]) {
    let Some(f) = fichero() else {
        return;
    };
    let r = (|| -> std::io::Result<()> {
        if let Some(d) = f.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = f.with_extension("json.parte");
        std::fs::write(&tmp, conector::lista_a_json(l))?;
        std::fs::rename(&tmp, &f)
    })();
    if let Err(e) = r {
        tracing::warn!(%e, "conectores: no se pudo guardar la lista");
    }
}

fn fichero_secreto(id: &str) -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    // El id lo pone la app (letras y cifras), nunca lo escrito.
    let id: String = id.chars().filter(char::is_ascii_alphanumeric).collect();
    Some(claves::carpeta()?.join(format!("conector-{id}.clave")))
}

fn leer_secreto(id: &str) -> Option<String> {
    let cifrado = std::fs::read(fichero_secreto(id)?).ok()?;
    let claro = claves::descifrar(&cifrado).ok()?;
    String::from_utf8(claro)
        .ok()
        .filter(|s| !s.trim().is_empty())
}

fn guardar_secreto(id: &str, claro: &str) -> Result<(), String> {
    let ruta = fichero_secreto(id).ok_or("no se encuentra LOCALAPPDATA")?;
    let cifrado = claves::cifrar(claro.as_bytes())?;
    if let Some(d) = ruta.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let tmp = ruta.with_extension("clave.parte");
    std::fs::write(&tmp, &cifrado).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &ruta).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

fn borrar_secreto(id: &str) {
    if let Some(f) = fichero_secreto(id) {
        let _ = std::fs::remove_file(f);
    }
}

// ------------------------------------------------------------------ la lista

/// **Los conectores** de este PC.
pub fn lista() -> Vec<Conector> {
    con(|t| t.lista.clone())
}

pub fn buscar(id: &str) -> Option<Conector> {
    con(|t| t.lista.iter().find(|c| c.id == id).cloned())
}

pub fn estado(id: &str) -> Option<Estado> {
    con(|t| t.estados.get(id).cloned())
}

fn poner_estado(id: &str, e: Option<Estado>) {
    con(|t| match e {
        Some(e) => {
            t.estados.insert(id.to_string(), e);
        }
        None => {
            t.estados.remove(id);
        }
    });
}

/// Cambia un conector y guarda la lista. Si cambia como entra, su cliente
/// se hace otra vez.
fn cambiar(id: &str, f: impl FnOnce(&mut Conector)) {
    con(|t| {
        let Some(c) = t.lista.iter_mut().find(|c| c.id == id) else {
            return;
        };
        let antes = (c.url.clone(), c.auth, c.cabecera.clone());
        f(c);
        if antes != (c.url.clone(), c.auth, c.cabecera.clone()) {
            t.clientes.remove(id);
        }
        escribir_lista(&t.lista);
    });
}

fn id_nuevo() -> String {
    pindesk_ia::conexiones::oauth::aleatorio(6)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// **Anade** un conector con lo escrito (`https://…` o `Nombre https://…`)
/// y lo prueba. `Err`: lo que se le dice (la direccion no vale).
pub fn anadir(escrito: &str, despertar: Arc<dyn Fn() + Send + Sync>) -> Result<(), &'static str> {
    let Some((nombre, url)) = conector::nombre_y_url(escrito) else {
        return Err("conectores-solo-https");
    };
    let vale = pindesk_agente::conectores::url::Url::leer(&url).is_some_and(|u| u.segura());
    if !vale {
        return Err("conectores-solo-https");
    }
    let c = Conector::nuevo(&id_nuevo(), &nombre, &url);
    let id = c.id.clone();
    con(|t| {
        t.lista.push(c);
        escribir_lista(&t.lista);
    });
    probar(&id, despertar);
    Ok(())
}

/// **Quita** un conector y su secreto.
pub fn quitar(id: &str, despertar: Arc<dyn Fn() + Send + Sync>) {
    borrar_secreto(id);
    con(|t| {
        if let Some(p) = t.espera.take() {
            p.store(true, Ordering::SeqCst);
        }
        t.clientes.remove(id);
        t.estados.remove(id);
        t.lista.retain(|c| c.id != id);
        escribir_lista(&t.lista);
    });
    avisar(despertar.as_ref());
}

/// **Enciende o apaga** una herramienta de un conector.
pub fn encender(id: &str, herramienta: &str, si: bool) {
    cambiar(id, |c| {
        if si {
            c.apagadas.remove(herramienta);
        } else {
            c.apagadas.insert(herramienta.to_string());
        }
    });
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
}

/// **Como entra** (sin nada, OAuth o cabecera con token).
pub fn poner_auth(id: &str, auth: Auth, despertar: Arc<dyn Fn() + Send + Sync>) {
    let antes = buscar(id).map(|c| c.auth);
    if antes == Some(auth) {
        return;
    }
    // El secreto de otra forma de entrar no vale para esta.
    borrar_secreto(id);
    cambiar(id, |c| c.auth = auth);
    poner_estado(id, None);
    avisar(despertar.as_ref());
}

/// **El token de la cabecera** (lo pega el usuario: suelto, o `Cabecera:
/// valor`): se cifra y se guarda, y se prueba. Vacio: se prueba el que hay.
pub fn guardar_token(id: &str, escrito: &str, despertar: Arc<dyn Fn() + Send + Sync>) {
    if !escrito.trim().is_empty() {
        let (cabecera, token) = conector::cabecera_y_token(escrito);
        if let Err(e) = guardar_secreto(id, &token) {
            // El motivo es del disco, no lleva el token.
            tracing::warn!("conectores: el token no se guardo: {e}");
            poner_estado(id, Some(Estado::Fallo(e)));
            avisar(despertar.as_ref());
            return;
        }
        cambiar(id, |c| {
            c.auth = Auth::Cabecera;
            c.cabecera = cabecera;
        });
        con(|t| t.clientes.remove(id));
    }
    probar(id, despertar);
}

/// **El `client_id` de OAuth puesto a mano** (para los servidores que no
/// dejan registrarse solo). Vacio: se quita.
pub fn guardar_client_id(id: &str, escrito: &str, despertar: Arc<dyn Fn() + Send + Sync>) {
    let v = escrito.trim();
    cambiar(id, |c| {
        c.client_id = (!v.is_empty()).then(|| v.to_string());
    });
    avisar(despertar.as_ref());
}

/// Si hay secreto guardado.
pub fn hay_secreto(id: &str) -> bool {
    leer_secreto(id).is_some()
}

/// El token de la cabecera, tapado, para ensenarlo.
pub fn token_tapado(id: &str) -> Option<String> {
    leer_secreto(id).map(|t| claves::enmascarar(&t))
}

// ------------------------------------------------------------------ los clientes

/// **Lo que se manda para entrar**: el token de la cabecera, o el de OAuth
/// (refrescado si caduco).
fn credencial(id: &str, auth: Auth, cabecera: &str) -> Option<Credencial> {
    match auth {
        Auth::Ninguna => None,
        Auth::Cabecera => leer_secreto(id).map(|t| conector::valor_de_cabecera(cabecera, &t)),
        Auth::OAuth => {
            let t = Tokens::de(&leer_secreto(id)?)?;
            let vale = if t.caducado(oauth::ahora_ms()) {
                let nuevo = oauth().refrescar(&t)?;
                if let Err(e) = guardar_secreto(id, &nuevo.json()) {
                    tracing::warn!("conectores: el token renovado no se guardo: {e}");
                }
                nuevo
            } else {
                t
            };
            Some(Credencial {
                cabecera: "Authorization".into(),
                valor: format!("Bearer {}", vale.acceso),
            })
        }
    }
}

/// **El cliente MCP** de un conector (uno por conector: guarda la epoca del
/// servidor y la sesion).
fn cliente_de(c: &Conector) -> Result<Arc<Mutex<ClienteMcp>>, ErrorMcp> {
    if let Some(x) = con(|t| t.clientes.get(&c.id).cloned()) {
        return Ok(x);
    }
    let (id, auth, cabecera) = (c.id.clone(), c.auth, c.cabecera.clone());
    let mut cli = ClienteMcp::nuevo(&c.url, red(), false)?
        .con_version(env!("CARGO_PKG_VERSION"))
        .con_credencial(move || credencial(&id, auth, &cabecera));
    cli.conocer(&c.herramientas);
    let x = Arc::new(Mutex::new(cli));
    con(|t| t.clientes.insert(c.id.clone(), x.clone()));
    Ok(x)
}

/// **Prueba la conexion** y guarda sus herramientas (`tools/list`), en su
/// hilo.
pub fn probar(id: &str, despertar: Arc<dyn Fn() + Send + Sync>) {
    poner_estado(id, Some(Estado::Probando));
    avisar(despertar.as_ref());
    let en_el_hilo = id.to_string();
    let d = despertar.clone();
    let lanzado = std::thread::Builder::new()
        .name("conector-probar".into())
        .spawn(move || {
            probar_aqui(&en_el_hilo);
            avisar(d.as_ref());
        });
    if lanzado.is_err() {
        poner_estado(id, Some(Estado::Fallo("no se pudo probar".into())));
        avisar(despertar.as_ref());
    }
}

fn probar_aqui(id: &str) {
    let Some(c) = buscar(id) else {
        return;
    };
    let r = cliente_de(&c).and_then(|x| {
        let mut g = x.lock().unwrap_or_else(|e| e.into_inner());
        let hs = g.herramientas()?;
        Ok((hs, g.servidor.clone()))
    });
    let e = match r {
        Ok((hs, servidor)) => {
            let n = hs.len();
            cambiar(id, |c| {
                c.herramientas = hs;
                c.probado = oauth::ahora_ms();
            });
            Estado::Vale {
                herramientas: n,
                servidor,
            }
        }
        Err(ErrorMcp::FaltaPermiso { .. }) => {
            // Sin nada y pide entrar: lo natural es OAuth (se ofrece
            // «Iniciar sesión»).
            if c.auth == Auth::Ninguna {
                cambiar(id, |c| c.auth = Auth::OAuth);
            }
            Estado::PideSesion
        }
        Err(e) => {
            tracing::info!("conectores: la prueba de «{}» fallo: {e}", c.nombre);
            Estado::Fallo(e.to_string())
        }
    };
    poner_estado(id, Some(e));
}

/// Abre la pagina de permiso en el navegador. Solo `https://` (o este
/// equipo).
fn abrir_navegador(url: &str) -> Result<(), String> {
    if !pindesk_agente::conectores::url::segura(url) {
        return Err("la página de permiso no es segura".into());
    }
    pindesk_shell::abrir::abrir(std::path::Path::new(url))
        .map_err(|e| format!("no se pudo abrir el navegador: {}", e.message()))
}

/// **Inicia sesion con OAuth**: pide sin token para leer el desafio,
/// descubre el servidor de autorizacion, se registra, abre el navegador y
/// espera la vuelta; guarda los tokens cifrados y prueba. En su hilo.
pub fn iniciar_sesion(id: &str, despertar: Arc<dyn Fn() + Send + Sync>) {
    let parar = Arc::new(AtomicBool::new(false));
    con(|t| {
        if let Some(antes) = t.espera.replace(parar.clone()) {
            antes.store(true, Ordering::SeqCst);
        }
    });
    poner_estado(id, Some(Estado::Esperando));
    avisar(despertar.as_ref());
    let id = id.to_string();
    let d = despertar.clone();
    let lanzado = std::thread::Builder::new()
        .name("conector-oauth".into())
        .spawn(move || {
            let r = sesion_aqui(&id, &parar);
            match r {
                Ok(()) => probar_aqui(&id),
                Err(e) if e == "cancelado" => poner_estado(&id, None),
                Err(e) => {
                    tracing::info!("conectores: no se inicio sesion: {e}");
                    poner_estado(&id, Some(Estado::Fallo(e)));
                }
            }
            avisar(d.as_ref());
        });
    if lanzado.is_err() {
        avisar(despertar.as_ref());
    }
}

fn sesion_aqui(id: &str, parar: &AtomicBool) -> Result<(), String> {
    let c = buscar(id).ok_or("el conector ya no existe")?;
    let desafio = match ClienteMcp::nuevo(&c.url, red(), false)
        .map_err(|e| e.to_string())?
        .herramientas()
    {
        Err(ErrorMcp::FaltaPermiso { desafio, .. }) => desafio,
        _ => Desafio::default(),
    };
    let o = oauth();
    let vuelta = Vuelta::abrir()?;
    let d = o.descubrir(&c.url, &desafio).map_err(|e| e.to_string())?;
    let client_id = o
        .registrar(
            &d,
            c.client_id.as_deref(),
            oauth::CLIENTE_CIMD,
            &vuelta.redireccion,
        )
        .map_err(|e| e.to_string())?;
    let (url, pendiente) = o.empezar(&c.id, &d, &client_id, &vuelta.redireccion);
    abrir_navegador(&url)?;
    let parametros = vuelta.esperar(parar, oauth::ESPERA)?;
    let tokens = o
        .terminar(&pendiente, &parametros)
        .map_err(|e| e.to_string())?;
    guardar_secreto(id, &tokens.json())?;
    cambiar(id, |c| c.auth = Auth::OAuth);
    con(|t| t.clientes.remove(id));
    Ok(())
}

// ------------------------------------------------------------------ el agente

/// **Las acciones del agente** de los conectores de este PC (sin la funcion
/// del catalogo, ninguna).
pub fn acciones() -> Vec<AccionDeConector> {
    if !pindesk_cuenta::puede(ac::FUNCION) {
        return Vec::new();
    }
    ac::acciones(&lista())
}

/// **Usa una herramienta** de un conector (el agente ya pregunto).
pub fn usar(a: &AccionDeConector, args: &Value) -> Result<ResultadoMcp, ErrorMcp> {
    let c = buscar(&a.conector_id).ok_or_else(|| ErrorMcp::m("el conector ya no existe"))?;
    let x = cliente_de(&c)?;
    let r = x.lock().unwrap_or_else(|e| e.into_inner()).llamar(
        &a.herramienta.nombre,
        args,
        cliente::MAX_TEXTO,
    );
    if let Err(ErrorMcp::FaltaPermiso { .. }) = &r {
        // Que Ajustes lo vea: «Pide iniciar sesión».
        poner_estado(&c.id, Some(Estado::PideSesion));
        NOVEDADES.fetch_add(1, Ordering::SeqCst);
    }
    r
}

// ------------------------------------------------------------------ Ajustes

/// **La linea de estado** de un conector, para su fila de Ajustes.
pub fn estado_texto(c: &Conector, t: &pindesk_store::Catalogo) -> String {
    let mut args = FluentArgs::new();
    let e = match estado(&c.id) {
        Some(Estado::Probando) => t.t("conectores-probando"),
        Some(Estado::Esperando) => t.t("conectores-esperando"),
        Some(Estado::PideSesion) => t.t("conectores-pide-sesion"),
        Some(Estado::Vale { herramientas, .. }) => {
            args.set("n", herramientas);
            t.t_args("conectores-vale", &args)
        }
        Some(Estado::Fallo(m)) => {
            args.set("motivo", m);
            t.t_args("conectores-fallo", &args)
        }
        None if c.probado > 0 => {
            args.set("n", c.herramientas.len());
            t.t_args("conectores-vale", &args)
        }
        None => String::new(),
    };
    if e.is_empty() {
        c.url.clone()
    } else {
        format!("{} · {e}", c.url)
    }
}

/// Lo que se dice de una herramienta: si solo lee, si pregunta o si puede
/// borrar.
pub fn tipo_de(h: &pindesk_agente::conectores::HerramientaMcp) -> &'static str {
    if h.solo_lee == Some(true) {
        "conectores-solo-lee"
    } else if h.destructiva == Some(true) {
        "conectores-destructiva"
    } else {
        "conectores-pregunta"
    }
}

/// Si toca «Iniciar sesión» (OAuth sin tokens, o el servidor los rechazo).
pub fn pide_sesion(c: &Conector) -> bool {
    c.auth == Auth::OAuth
        && (matches!(estado(&c.id), Some(Estado::PideSesion)) || !hay_secreto(&c.id))
}

/// Lo que fallo al anadir el ultimo (una clave del catalogo), para la
/// ayuda de la caja.
static AVISO_DE_ANADIR: Mutex<Option<&'static str>> = Mutex::new(None);

pub fn aviso_de_anadir() -> Option<&'static str> {
    *AVISO_DE_ANADIR.lock().unwrap_or_else(|e| e.into_inner())
}

/// «Añadir y probar» en Ajustes: lo escrito, y si no vale, el aviso.
pub fn anadir_desde_ajustes(escrito: &str, despertar: Arc<dyn Fn() + Send + Sync>) {
    let r = anadir(escrito, despertar.clone());
    *AVISO_DE_ANADIR.lock().unwrap_or_else(|e| e.into_inner()) = r.err();
    avisar(despertar.as_ref());
}

/// Si el conector espera al navegador o se esta probando (el boton espera).
pub fn ocupado(id: &str) -> bool {
    matches!(estado(id), Some(Estado::Probando | Estado::Esperando))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_disco_en_las_pruebas_y_solo_https() {
        let nada: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        assert_eq!(
            anadir("http://inseguro.example/mcp", nada.clone()),
            Err("conectores-solo-https")
        );
        assert_eq!(anadir("sin direccion", nada), Err("conectores-solo-https"));
        assert!(!hay_secreto("x"));
        assert_eq!(
            tipo_de(&pindesk_agente::conectores::HerramientaMcp {
                nombre: "a".into(),
                titulo: None,
                descripcion: String::new(),
                esquema: Value::Null,
                solo_lee: None,
                destructiva: None,
                cabeceras: Vec::new(),
            }),
            "conectores-pregunta"
        );
    }
}
