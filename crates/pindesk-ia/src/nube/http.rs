//! **Un POST por HTTPS que se lee a trozos**, con WinHTTP (lo que ya trae
//! Windows).
//!
//! Por que WinHTTP y no un cliente de crates.io: PinDesk ya lo usa para subir
//! (`pindesk_shell::subir`) y para bajar modelos (`pindesk-voz`); trae el TLS
//! del sistema (con sus certificados y su proxy) y no anade ni un byte de
//! criptografia propia al ejecutable.
//!
//! Lo unico especial aqui es que la respuesta se entrega **a medida que
//! llega** (las API de la nube contestan con Server-Sent Events) y que
//! `al_trozo` puede pedir parar entre trozo y trozo.
//!
//! `http://` solo se acepta hacia `127.0.0.1`/`localhost`: es para el
//! servidor falso de las pruebas. Una clave nunca sale sin cifrar a la red.
//! La excepcion es [`bajar_web`] (el asistente que lee paginas): sin clave,
//! sin cookies y sin credenciales, hacia una direccion ya comprobada.
//!
//! Este modulo habla con el sistema operativo: cada `unsafe` lleva su
//! `// SAFETY:`.

use std::ffi::c_void;
use std::io::Read;
use std::time::{Duration, Instant};

use windows::Win32::Networking::WinHttp::{
    WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
    WINHTTP_ACCESS_TYPE_NO_PROXY, WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH,
    WINHTTP_DISABLE_AUTHENTICATION, WINHTTP_DISABLE_COOKIES, WINHTTP_DISABLE_REDIRECTS,
    WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_OPTION_AUTOLOGON_POLICY,
    WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_QUERY_CUSTOM, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_RAW_HEADERS_CRLF, WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse,
    WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts, WinHttpWriteData,
};
use windows::core::{HSTRING, PCWSTR};

use crate::motor::Seguir;

/// Un asa de WinHTTP que se cierra sola.
struct Asa(*mut c_void);

impl Drop for Asa {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: el asa la devolvio WinHTTP, es de este `Asa` y no se
            // ha cerrado antes.
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

/// Por que no salio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fallo {
    /// No se llego a hablar con el servidor (sin red, DNS, TLS, tiempo).
    Red(String),
    /// El servidor contesto con un codigo que no es 2xx. `cuerpo` es el
    /// principio de lo que dijo (su JSON de error).
    Http {
        codigo: u32,
        cuerpo: String,
        /// Lo que pidio esperar con `retry-after`, si lo dijo.
        esperar: Option<Duration>,
    },
}

/// Lo que se manda.
pub struct Pedido<'a> {
    pub url: &'a str,
    /// Cabeceras extra (la clave va aqui: nunca se escribe en un registro).
    pub cabeceras: Vec<(&'static str, String)>,
    pub cuerpo: &'a [u8],
}

/// Una direccion partida: si va cifrada, servidor, puerto y ruta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Direccion {
    pub segura: bool,
    pub servidor: String,
    pub puerto: u16,
    pub ruta: String,
}

/// Parte `https://servidor[:puerto]/ruta`. `http://` solo hacia este mismo
/// equipo.
pub fn partir(url: &str) -> Option<Direccion> {
    let (segura, resto) = if let Some(r) = url.strip_prefix("https://") {
        (true, r)
    } else {
        (false, url.strip_prefix("http://")?)
    };
    let (anfitrion, ruta) = match resto.find('/') {
        Some(i) => (&resto[..i], &resto[i..]),
        None => (resto, "/"),
    };
    let (servidor, puerto) = match anfitrion.rsplit_once(':') {
        Some((s, p)) => (s, p.parse::<u16>().ok()?),
        None => (anfitrion, if segura { 443 } else { 80 }),
    };
    if servidor.is_empty() {
        return None;
    }
    if !segura && !matches!(servidor, "127.0.0.1" | "localhost") {
        return None;
    }
    Some(Direccion {
        segura,
        servidor: servidor.to_string(),
        puerto,
        ruta: ruta.to_string(),
    })
}

/// **Manda el POST** y entrega la respuesta a trozos. Bloquea: llamarlo
/// desde un hilo de fondo. Devuelve `Ok(true)` si `al_trozo` pidio parar.
pub fn enviar(p: &Pedido, al_trozo: &mut dyn FnMut(&[u8]) -> Seguir) -> Result<bool, Fallo> {
    let mut cabeceras = vec![
        ("Content-Type", "application/json".to_string()),
        ("Accept", "text/event-stream".to_string()),
    ];
    cabeceras.extend(p.cabeceras.iter().cloned());
    let a = abrir(
        "POST",
        p.url,
        &cabeceras,
        Cuerpo::Bytes(p.cuerpo),
        Modo::Api,
    )?;
    let mut buf = vec![0u8; 16 * 1024];
    loop {
        let mut n: u32 = 0;
        // SAFETY: el asa de la peticion vive en `a` y ya recibio la
        // respuesta; el bufer vive durante la llamada y se pasa su largo.
        unsafe {
            WinHttpReadData(
                a.peticion.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut n,
            )
        }
        .map_err(|e| Fallo::Red(format!("se corto la respuesta: {}", e.message())))?;
        if n == 0 {
            return Ok(false);
        }
        if al_trozo(&buf[..n as usize]) == Seguir::Parar {
            return Ok(true);
        }
    }
}

/// Lo que contesto una peticion entera ([`pedir`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Respuesta {
    pub codigo: u32,
    pub cuerpo: Vec<u8>,
    /// La cabecera `Location` (la subida reanudable de Drive la usa).
    pub ubicacion: Option<String>,
}

/// **Una peticion cualquiera** (GET, POST, PUT...) leida entera, con las
/// cabeceras que diga quien llama (las conexiones del asistente: Google
/// Drive y su OAuth). El mismo camino de WinHTTP que [`enviar`]: mismo
/// proxy, mismos tiempos, y `http://` solo hacia este equipo. Una respuesta
/// de mas de `limite` bytes se corta con error (nada de llenar la memoria).
/// Un codigo que no es 2xx es [`Fallo::Http`]. Bloquea.
pub fn pedir(
    metodo: &str,
    url: &str,
    cabeceras: &[(&'static str, String)],
    cuerpo: &[u8],
    limite: usize,
) -> Result<Respuesta, Fallo> {
    let a = abrir(metodo, url, cabeceras, Cuerpo::Bytes(cuerpo), Modo::Api)?;
    leer_entera(a, limite)
}

/// **Como [`pedir`], pero el cuerpo sale de `fuente` a trozos** (9-nov-2026:
/// los objetos de la nube, hasta 512 MB, ya no se juntan en memoria para
/// subirlos). Se mandan exactamente `largo` bytes; si `fuente` se acaba
/// antes, es [`Fallo::Red`]. La respuesta (un JSON corto) se lee entera,
/// como mucho `limite` bytes. Bloquea.
pub fn pedir_desde(
    metodo: &str,
    url: &str,
    cabeceras: &[(&'static str, String)],
    fuente: &mut dyn Read,
    largo: u64,
    limite: usize,
) -> Result<Respuesta, Fallo> {
    let a = abrir(
        metodo,
        url,
        cabeceras,
        Cuerpo::Lector(fuente, largo),
        Modo::Api,
    )?;
    leer_entera(a, limite)
}

/// Lee entera la respuesta de una peticion ya abierta, como mucho `limite`
/// bytes.
fn leer_entera(a: Abierta, limite: usize) -> Result<Respuesta, Fallo> {
    let mut buf = vec![0u8; 64 * 1024];
    let mut todo = Vec::new();
    loop {
        let mut n: u32 = 0;
        // SAFETY: como en `enviar`.
        unsafe {
            WinHttpReadData(
                a.peticion.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut n,
            )
        }
        .map_err(|e| Fallo::Red(format!("se corto la respuesta: {}", e.message())))?;
        if n == 0 {
            break;
        }
        todo.extend_from_slice(&buf[..n as usize]);
        if todo.len() > limite {
            return Err(Fallo::Red(format!(
                "la respuesta pasa de {} MB",
                (limite / (1024 * 1024)).max(1)
            )));
        }
    }
    // SAFETY: el asa sigue viva en `a` y ya recibio la respuesta.
    let ubicacion = unsafe { cabecera(a.peticion.0, "Location") };
    Ok(Respuesta {
        codigo: a.codigo,
        cuerpo: todo,
        ubicacion,
    })
}

/// **Un GET grande, a trozos** (7-nov-2026: el ZIP de una actualizacion de
/// PinDesk, que no cabe en [`pedir`]). El mismo camino que [`pedir`] (las
/// redirecciones de https a https se siguen, como las de las descargas de
/// GitHub), pero cada trozo va a `al_trozo` en cuanto llega. Devuelve
/// `Ok(true)` si `al_trozo` pidio parar. Bloquea.
pub fn bajar_a_trozos(
    url: &str,
    cabeceras: &[(&'static str, String)],
    al_trozo: &mut dyn FnMut(&[u8]) -> Seguir,
) -> Result<bool, Fallo> {
    let a = abrir("GET", url, cabeceras, Cuerpo::Bytes(&[]), Modo::Api)?;
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let mut n: u32 = 0;
        // SAFETY: como en `enviar`.
        unsafe {
            WinHttpReadData(
                a.peticion.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut n,
            )
        }
        .map_err(|e| Fallo::Red(format!("se corto la descarga: {}", e.message())))?;
        if n == 0 {
            return Ok(false);
        }
        if al_trozo(&buf[..n as usize]) == Seguir::Parar {
            return Ok(true);
        }
    }
}

/// Lo que contesto una pagina web ([`bajar_web`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RespuestaWeb {
    pub codigo: u32,
    pub cuerpo: Vec<u8>,
    /// La cabecera `Content-Type`.
    pub tipo: Option<String>,
    /// A donde manda una redireccion (3xx), sin seguirla.
    pub ubicacion: Option<String>,
}

/// Como se presenta PinDesk a las paginas: como un navegador (algunas no
/// contestan a lo que no lo parece) que dice quien es.
const AGENTE_WEB: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) PinDesk/1.0 (asistente; lee la pagina para el usuario)";

/// **Un GET a una pagina cualquiera de internet** (el asistente que lee la
/// web, `crate::web`). Lo que la hace distinta de [`pedir`]:
///
/// - `http://` hacia cualquier servidor (quien llama ya comprobo que es
///   publico con `pindesk_paginas::direccion`);
/// - **sin cookies ni credenciales** (ni las de Windows de la intranet ni
///   las de una ventana de inicio de sesion) y **sin seguir
///   redirecciones**: una 3xx vuelve con su `ubicacion` para que quien llama
///   la compruebe otra vez antes de seguirla;
/// - tiempos cortos (10 s para conectar, 20 s sin recibir nada) y un
///   `plazo` para la respuesta entera; mas de `limite` bytes, error.
///
/// Un codigo que no es 2xx ni 3xx es [`Fallo::Http`]. Bloquea.
pub fn bajar_web(
    url: &str,
    cabeceras: &[(&'static str, String)],
    limite: usize,
    plazo: Duration,
) -> Result<RespuestaWeb, Fallo> {
    let empezo = Instant::now();
    let a = abrir("GET", url, cabeceras, Cuerpo::Bytes(&[]), Modo::Web)?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut todo = Vec::new();
    loop {
        if empezo.elapsed() > plazo {
            return Err(Fallo::Red(format!(
                "la pagina tarda demasiado (mas de {} s)",
                plazo.as_secs()
            )));
        }
        let mut n: u32 = 0;
        // SAFETY: como en `enviar`.
        unsafe {
            WinHttpReadData(
                a.peticion.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut n,
            )
        }
        .map_err(|e| Fallo::Red(format!("se corto la pagina: {}", e.message())))?;
        if n == 0 {
            break;
        }
        todo.extend_from_slice(&buf[..n as usize]);
        if todo.len() > limite {
            return Err(Fallo::Red(format!(
                "la pagina pasa de {} MB",
                (limite / (1024 * 1024)).max(1)
            )));
        }
    }
    // SAFETY: el asa sigue viva en `a` y ya recibio la respuesta.
    let (tipo, ubicacion) = unsafe {
        (
            cabecera(a.peticion.0, "Content-Type"),
            cabecera(a.peticion.0, "Location"),
        )
    };
    Ok(RespuestaWeb {
        codigo: a.codigo,
        cuerpo: todo,
        tipo,
        ubicacion,
    })
}

/// **Una respuesta de un conector MCP abierta** ([`abrir_mcp`]): su codigo
/// (sea el que sea), todas sus cabeceras y el cuerpo, que se lee a trozos
/// con [`Read`] (un flujo SSE puede no cerrarse: quien lee para cuando
/// tiene lo suyo, y al soltarla se cierra).
pub struct FlujoMcp {
    a: Abierta,
    pub codigo: u32,
    pub cabeceras: Vec<(String, String)>,
}

impl Read for FlujoMcp {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let mut n: u32 = 0;
        // SAFETY: el asa de la peticion vive en `self.a` y ya recibio la
        // respuesta; el bufer vive durante la llamada y se pasa su largo.
        unsafe {
            WinHttpReadData(
                self.a.peticion.0,
                buf.as_mut_ptr().cast(),
                buf.len().min(u32::MAX as usize) as u32,
                &mut n,
            )
        }
        .map_err(|e| std::io::Error::other(format!("se corto la respuesta: {}", e.message())))?;
        Ok(n as usize)
    }
}

/// **Una peticion a un conector MCP** (los servidores del agente y su
/// OAuth, `pindesk_agente::conectores`). Como [`pedir`] (mismo proxy,
/// `https://` o `http://` solo hacia este equipo), pero:
///
/// - **sin seguir redirecciones, sin cookies y sin las credenciales de
///   Windows**: con la cabecera del token puesta no se va a otro sitio;
/// - cualquier codigo vuelve como respuesta (un 401 trae su
///   `WWW-Authenticate`, un 400 su error JSON-RPC), con todas sus
///   cabeceras;
/// - el cuerpo se lee a trozos ([`FlujoMcp`]).
///
/// Los fallos no llevan la direccion. Bloquea.
pub fn abrir_mcp(
    metodo: &str,
    url: &str,
    cabeceras: &[(String, String)],
    cuerpo: &[u8],
) -> Result<FlujoMcp, Fallo> {
    let extra: Vec<(&str, String)> = cabeceras
        .iter()
        .map(|(k, v)| (k.as_str(), v.clone()))
        .collect();
    let a = abrir(metodo, url, &extra, Cuerpo::Bytes(cuerpo), Modo::Mcp).map_err(|e| match e {
        // `abrir` dice la direccion si no vale: aqui no (puede ser la de un
        // servidor privado del usuario).
        Fallo::Red(m) if m.starts_with("direccion no valida") => {
            Fallo::Red("direccion no valida".into())
        }
        otro => otro,
    })?;
    // SAFETY: el asa sigue viva en `a` y ya recibio la respuesta.
    let cabeceras = unsafe { todas_las_cabeceras(a.peticion.0) };
    Ok(FlujoMcp {
        codigo: a.codigo,
        cabeceras,
        a,
    })
}

/// Hacia donde va una peticion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Modo {
    /// Las API de la nube y las conexiones: `https://` (o `http://` solo
    /// hacia este equipo, las pruebas), con el proxy y los tiempos de
    /// siempre.
    Api,
    /// Una pagina de internet ([`bajar_web`]).
    Web,
    /// Un conector MCP ([`abrir_mcp`]): como `Api`, sin redirecciones ni
    /// credenciales, y cualquier codigo es respuesta.
    Mcp,
}

/// Lo que lleva una peticion.
enum Cuerpo<'a> {
    /// Ya en memoria (lo de siempre: JSON).
    Bytes(&'a [u8]),
    /// Exactamente estos bytes de un lector, a trozos ([`pedir_desde`]).
    Lector(&'a mut dyn Read, u64),
}

/// Una peticion mandada y con la respuesta empezada (codigo 2xx, o 3xx en
/// [`Modo::Web`]). Los campos se sueltan en este orden: peticion,
/// conexion, sesion.
struct Abierta {
    peticion: Asa,
    _conexion: Asa,
    _sesion: Asa,
    codigo: u32,
}

/// Abre la sesion, manda la peticion y espera la cabecera de la respuesta.
/// Un codigo que no es 2xx se lee aqui (su JSON de error) y es
/// [`Fallo::Http`].
fn abrir(
    metodo: &str,
    url: &str,
    extra: &[(&str, String)],
    cuerpo: Cuerpo<'_>,
    modo: Modo,
) -> Result<Abierta, Fallo> {
    let d = match modo {
        Modo::Api | Modo::Mcp => partir(url),
        Modo::Web => pindesk_paginas::direccion::leer(url)
            .ok()
            .map(|u| Direccion {
                segura: u.segura,
                servidor: u.servidor,
                puerto: u.puerto,
                ruta: u.ruta,
            }),
    }
    .ok_or_else(|| Fallo::Red(format!("direccion no valida: {url}")))?;
    let mut cabeceras = String::new();
    for (k, v) in extra {
        cabeceras.push_str(k);
        cabeceras.push_str(": ");
        cabeceras.push_str(v);
        cabeceras.push_str("\r\n");
    }
    let cabeceras = HSTRING::from(cabeceras);
    let error = |que: &str| {
        Fallo::Red(format!(
            "{que}: {}",
            windows::core::Error::from_thread().message()
        ))
    };
    let (en_memoria, total, mut lector): (&[u8], u64, Option<&mut dyn Read>) = match cuerpo {
        Cuerpo::Bytes(b) => (b, b.len() as u64, None),
        Cuerpo::Lector(r, n) => (&[], n, Some(r)),
    };
    if total > u64::from(u32::MAX) {
        return Err(Fallo::Red("la peticion es demasiado grande".into()));
    }
    // SAFETY: las cadenas son literales o `HSTRING` vivos durante cada
    // llamada; cada asa se envuelve en `Asa` en cuanto existe, asi que se
    // cierra en todos los caminos y en orden inverso. Los bufferes que se
    // pasan a WinHTTP viven mientras dura cada llamada, que es sincrona.
    unsafe {
        let local = !d.segura && modo != Modo::Web;
        let agente = HSTRING::from(match modo {
            Modo::Api | Modo::Mcp => "PinDesk",
            Modo::Web => AGENTE_WEB,
        });
        let mut sesion = Asa(WinHttpOpen(
            &agente,
            if local {
                WINHTTP_ACCESS_TYPE_NO_PROXY
            } else {
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY
            },
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if sesion.0.is_null() && !local {
            sesion = Asa(WinHttpOpen(
                &agente,
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ));
        }
        if sesion.0.is_null() {
            return Err(error("sin conexion"));
        }
        // 20 s para conectar y mandar; hasta 3 min sin recibir nada (un
        // modelo que piensa mucho antes de escribir manda latidos, pero
        // mejor holgado).
        let _ = match modo {
            Modo::Api | Modo::Mcp => WinHttpSetTimeouts(sesion.0, 20_000, 20_000, 30_000, 180_000),
            Modo::Web => WinHttpSetTimeouts(sesion.0, 10_000, 10_000, 15_000, 20_000),
        };
        let conexion = Asa(WinHttpConnect(
            sesion.0,
            &HSTRING::from(d.servidor.as_str()),
            d.puerto,
            0,
        ));
        if conexion.0.is_null() {
            return Err(error("no se pudo conectar"));
        }
        let peticion = Asa(WinHttpOpenRequest(
            conexion.0,
            &HSTRING::from(metodo),
            &HSTRING::from(d.ruta.as_str()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_OPEN_REQUEST_FLAGS(if d.segura { WINHTTP_FLAG_SECURE.0 } else { 0 }),
        ));
        if peticion.0.is_null() {
            return Err(error("no se pudo preparar la peticion"));
        }
        if modo != Modo::Api {
            // Sin cookies, sin credenciales y sin seguir redirecciones (ver
            // `bajar_web` y `abrir_mcp`). Si no se pudiera apagar, no se sigue: mejor no
            // leer la pagina que leerla mandando lo que no toca.
            let fuera = (WINHTTP_DISABLE_COOKIES
                | WINHTTP_DISABLE_REDIRECTS
                | WINHTTP_DISABLE_AUTHENTICATION)
                .to_ne_bytes();
            WinHttpSetOption(
                Some(peticion.0),
                WINHTTP_OPTION_DISABLE_FEATURE,
                Some(&fuera),
            )
            .map_err(|e| Fallo::Red(format!("no se pudo preparar la peticion: {}", e.message())))?;
            let nivel = WINHTTP_AUTOLOGON_SECURITY_LEVEL_HIGH.to_ne_bytes();
            let _ = WinHttpSetOption(
                Some(peticion.0),
                WINHTTP_OPTION_AUTOLOGON_POLICY,
                Some(&nivel),
            );
        }
        WinHttpSendRequest(
            peticion.0,
            Some(&cabeceras),
            (!en_memoria.is_empty()).then(|| en_memoria.as_ptr().cast()),
            en_memoria.len() as u32,
            total as u32,
            0,
        )
        .map_err(|e| Fallo::Red(format!("no se pudo mandar: {}", e.message())))?;
        if let Some(r) = lector.as_mut() {
            // El cuerpo a trozos de 64 KB: lo que ocupa en memoria es el
            // trozo, no el fichero.
            let mut buf = vec![0u8; 64 * 1024];
            let mut quedan = total;
            while quedan > 0 {
                let pide = buf.len().min(quedan as usize);
                let n = match r.read(&mut buf[..pide]) {
                    Ok(0) => {
                        return Err(Fallo::Red("el fichero se acorto mientras se subia".into()));
                    }
                    Ok(n) => n,
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(Fallo::Red(format!("no se pudo leer: {e}"))),
                };
                let mut hecho = 0usize;
                while hecho < n {
                    let mut escrito: u32 = 0;
                    WinHttpWriteData(
                        peticion.0,
                        Some(buf[hecho..n].as_ptr().cast()),
                        (n - hecho) as u32,
                        &mut escrito,
                    )
                    .map_err(|e| Fallo::Red(format!("no se pudo mandar: {}", e.message())))?;
                    if escrito == 0 {
                        return Err(Fallo::Red("no se pudo mandar: conexion cerrada".into()));
                    }
                    hecho += escrito as usize;
                }
                quedan -= n as u64;
            }
        }
        WinHttpReceiveResponse(peticion.0, std::ptr::null_mut())
            .map_err(|e| Fallo::Red(format!("el servidor no contesto: {}", e.message())))?;
        let mut codigo: u32 = 0;
        let mut largo = std::mem::size_of::<u32>() as u32;
        let _ = WinHttpQueryHeaders(
            peticion.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut codigo as *mut u32).cast()),
            &mut largo,
            std::ptr::null_mut(),
        );
        let redireccion = modo == Modo::Web && (300..400).contains(&codigo);
        if !(200..300).contains(&codigo) && !redireccion && modo != Modo::Mcp {
            let esperar = cabecera(peticion.0, "retry-after")
                .and_then(|s| s.trim().parse::<f64>().ok())
                .filter(|s| s.is_finite() && *s >= 0.0)
                .map(|s| Duration::from_secs_f64(s.min(120.0)));
            let mut buf = vec![0u8; 16 * 1024];
            let mut cuerpo = Vec::new();
            loop {
                let mut n: u32 = 0;
                if WinHttpReadData(
                    peticion.0,
                    buf.as_mut_ptr().cast(),
                    buf.len() as u32,
                    &mut n,
                )
                .is_err()
                    || n == 0
                {
                    break;
                }
                cuerpo.extend_from_slice(&buf[..n as usize]);
                if cuerpo.len() > 64 * 1024 {
                    break;
                }
            }
            return Err(Fallo::Http {
                codigo,
                cuerpo: String::from_utf8_lossy(&cuerpo).into_owned(),
                esperar,
            });
        }
        Ok(Abierta {
            peticion,
            _conexion: conexion,
            _sesion: sesion,
            codigo,
        })
    }
}

/// **Todas las cabeceras de la respuesta** (`Nombre: valor`, sin la linea
/// de estado).
///
/// # Safety
/// `peticion` tiene que ser un asa de peticion de WinHTTP viva que ya
/// recibio la respuesta.
unsafe fn todas_las_cabeceras(peticion: *mut c_void) -> Vec<(String, String)> {
    let mut buf = vec![0u16; 4096];
    for _ in 0..2 {
        let mut largo = (buf.len() * 2) as u32;
        // SAFETY: el bufer vive durante la llamada y su tamano en bytes es
        // el que se pasa.
        let r = unsafe {
            WinHttpQueryHeaders(
                peticion,
                WINHTTP_QUERY_RAW_HEADERS_CRLF,
                PCWSTR::null(),
                Some(buf.as_mut_ptr().cast()),
                &mut largo,
                std::ptr::null_mut(),
            )
        };
        if r.is_ok() {
            let n = (largo as usize / 2).min(buf.len());
            return String::from_utf16_lossy(&buf[..n])
                .split("\r\n")
                .skip(1)
                .filter_map(|l| l.split_once(':'))
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                .collect();
        }
        let hace_falta = largo as usize / 2 + 1;
        if hace_falta <= buf.len() || hace_falta > 256 * 1024 {
            break;
        }
        buf = vec![0u16; hace_falta];
    }
    Vec::new()
}

/// El valor de una cabecera de la respuesta, si esta.
///
/// # Safety
/// `peticion` tiene que ser un asa de peticion de WinHTTP viva que ya
/// recibio la respuesta.
unsafe fn cabecera(peticion: *mut c_void, nombre: &str) -> Option<String> {
    let nombre = HSTRING::from(nombre);
    let mut buf = vec![0u16; 256];
    // Una vez con 256 letras y, si no cabia (una `Location` larga), otra
    // con lo que dijo WinHTTP que hace falta (hasta 16 000).
    for _ in 0..2 {
        let mut largo = (buf.len() * 2) as u32;
        // SAFETY: el bufer vive durante la llamada y su tamano en bytes es
        // el que se pasa; el nombre es un `HSTRING` vivo.
        let r = unsafe {
            WinHttpQueryHeaders(
                peticion,
                WINHTTP_QUERY_CUSTOM,
                &nombre,
                Some(buf.as_mut_ptr().cast()),
                &mut largo,
                std::ptr::null_mut(),
            )
        };
        if r.is_ok() {
            let n = (largo as usize / 2).min(buf.len());
            return Some(String::from_utf16_lossy(&buf[..n]));
        }
        let hace_falta = largo as usize / 2 + 1;
        if hace_falta <= buf.len() || hace_falta > 16_000 {
            return None;
        }
        buf = vec![0u16; hace_falta];
    }
    None
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn https_con_y_sin_puerto() {
        let d = partir("https://api.anthropic.com/v1/messages").unwrap();
        assert!(d.segura);
        assert_eq!(
            (d.servidor.as_str(), d.puerto, d.ruta.as_str()),
            ("api.anthropic.com", 443, "/v1/messages")
        );
        let d = partir("https://x.y:8443").unwrap();
        assert_eq!((d.puerto, d.ruta.as_str()), (8443, "/"));
    }

    #[test]
    fn http_sin_cifrar_solo_hacia_este_equipo() {
        assert!(partir("http://127.0.0.1:5555/v1/messages").is_some());
        assert!(partir("http://localhost:1/a").is_some());
        assert!(partir("http://api.deepseek.com/chat/completions").is_none());
        assert!(partir("ftp://x").is_none());
        assert!(partir("https://:44/").is_none());
        assert!(partir("https://x:noesnumero/").is_none());
    }
}
