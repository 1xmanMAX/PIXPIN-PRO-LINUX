//! **Una pagina de un desconocido** (lo descargado de la comunidad), aparte
//! de las demas.
//!
//! Un `.html` del chat se abre con `file:`, y todas las de `file:` comparten
//! el mismo almacen (`localStorage`, `IndexedDB`): una miniapp de otro leeria
//! lo que guardan las del usuario. Esta va distinta:
//!
//! - **Con su propia carpeta de datos** ([`carpeta`]): otro navegador, sin las
//!   cookies ni las sesiones del de PinDesk.
//! - **Con su propio origen** ([`origen_de`]), uno por archivo: se le sirve
//!   desde `https://p….comunidad.invalid/`, que no sale a internet. Tampoco
//!   ve lo de otra de la comunidad, y desde ahi `file:` no se puede pedir.
//! - **De fuera solo `https` a un sitio publico** ([`que_es`]): ni `file:`,
//!   ni `\\servidor\…` (Windows le mandaria la clave del usuario), ni el
//!   router, este PC o la red de la oficina, ni abrir otros programas.
//! - **No se va a otra pagina**: un enlace que se pulsa se le da a quien
//!   lleva el visor ([`Enlaces`]), que lo abre en el navegador.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
    ICoreWebView2, ICoreWebView2_4, ICoreWebView2_18, ICoreWebView2_22, ICoreWebView2Environment,
    ICoreWebView2NavigationStartingEventArgs,
};
use webview2_com::{
    CoTaskMemPWSTR, LaunchingExternalUriSchemeEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, WebResourceRequestedEventHandler, take_pwstr,
};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{Interface, PWSTR, w};

use crate::ErrorWeb;

/// Los enlaces que pulso el usuario, por abrir fuera.
pub type Enlaces = Rc<RefCell<Vec<String>>>;

/// Lo que se guarda de una vez de [`Enlaces`]: un clic, un enlace.
const MAX_ENLACES: usize = 4;

/// La carpeta de datos de estas paginas (ver [`crate::carpeta_de_datos`]).
pub fn carpeta() -> PathBuf {
    match std::env::var_os("PINDESK_WEB_DATOS") {
        Some(d) => PathBuf::from(d).join("comunidad"),
        None => std::env::temp_dir().join("pixpin-web-comunidad"),
    }
}

/// **El origen de `ruta`**: siempre el mismo para el mismo archivo (lo que
/// guarde una miniapp sigue ahi al volver) y distinto del de los demas.
pub fn origen_de(ruta: &Path) -> String {
    let texto = ruta.to_string_lossy().replace('/', "\\").to_lowercase();
    // FNV-1a: estable entre versiones.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in texto.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("https://p{h:016x}.comunidad.invalid/")
}

/// Que es una direccion para una pagina aislada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Que {
    /// Ella misma.
    Ella,
    /// Lo que ella misma hizo (`data:`, `blob:`, `about:blank`).
    DeElla,
    /// `https` a un sitio publico.
    Publica,
    /// Lo demas: no.
    No,
}

/// Que es `uri` para la pagina de `origen`.
pub fn que_es(uri: &str, origen: &str) -> Que {
    let m = uri.trim().to_ascii_lowercase();
    if let Some(resto) = m.strip_prefix(origen) {
        let camino = resto.split(['?', '#']).next().unwrap_or_default();
        return if camino.is_empty() {
            Que::Ella
        } else {
            Que::No
        };
    }
    if m.starts_with("data:") || m.starts_with("blob:") {
        return Que::DeElla;
    }
    if m == "about:blank" || m == "about:srcdoc" || m.starts_with("about:blank#") {
        return Que::DeElla;
    }
    match m.strip_prefix("https://") {
        Some(r) if sitio_publico(r.split(['/', '\\', '?', '#']).next().unwrap_or_default()) => {
            Que::Publica
        }
        _ => Que::No,
    }
}

/// Si `sitio` (con su puerto) es un nombre de internet: no una IP, ni el
/// nombre suelto de un equipo, ni uno de los que son de la red de casa.
fn sitio_publico(sitio: &str) -> bool {
    const DE_CASA: [&str; 12] = [
        "local",
        "localhost",
        "localdomain",
        "internal",
        "intranet",
        "lan",
        "home",
        "corp",
        "private",
        "arpa",
        "invalid",
        "test",
    ];
    let nombre = match sitio.rsplit_once(':') {
        Some((n, puerto)) if puerto.bytes().all(|b| b.is_ascii_digit()) => n,
        Some(_) => return false,
        None => sitio,
    };
    let nombre = nombre.strip_suffix('.').unwrap_or(nombre);
    let Some((antes, fin)) = nombre.rsplit_once('.') else {
        return false;
    };
    !antes.is_empty()
        && nombre
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
        // `127.0.0.1`, `0x7f.1`: lo ultimo de un nombre empieza por letra.
        && fin.starts_with(|c: char| c.is_ascii_alphabetic())
        && !DE_CASA.contains(&fin)
}

/// Lo que la pagina puede pedir, dicho tambien al navegador: cubre lo que no
/// pasa por el filtro (los marcos y los `WebSocket`).
fn politica(con_hilos: bool) -> String {
    format!(
        "default-src 'self' https: data: blob: 'unsafe-inline' 'unsafe-eval'; \
         connect-src 'self' https: data: blob:; frame-src data: blob:; \
         worker-src {}; object-src 'none'; form-action 'none'; base-uri 'none'",
        // Sin poder mirar lo que piden, no hay hilos.
        if con_hilos { "blob:" } else { "'none'" }
    )
}

/// Las cabeceras de la pagina. Sin decir las letras (un html viejo que no va
/// en UTF-8), las dice su `<meta>`.
fn cabeceras(pagina: &[u8], con_hilos: bool) -> String {
    let letras = if std::str::from_utf8(pagina).is_ok() {
        "; charset=utf-8"
    } else {
        ""
    };
    format!(
        "Content-Type: text/html{letras}\r\nCache-Control: no-store\r\n\
         Referrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\n\
         Content-Security-Policy: {}",
        politica(con_hilos)
    )
}

/// **Prepara `vista`** para la pagina de `ruta` y devuelve la direccion que
/// hay que abrir. Si algo no se puede poner, falla: no se abre a medias.
pub(crate) fn preparar(
    vista: &ICoreWebView2,
    entorno: &ICoreWebView2Environment,
    ruta: &Path,
    enlaces: &Enlaces,
) -> Result<String, ErrorWeb> {
    let error = |e: windows::core::Error| ErrorWeb::Creacion(e.to_string());
    let origen = origen_de(ruta);
    let mut token = 0i64;

    // Lo que pide.
    let con_hilos = match vista.cast::<ICoreWebView2_22>() {
        // SAFETY: interfaz recien consultada de la vista viva.
        Ok(v) => unsafe {
            v.AddWebResourceRequestedFilterWithRequestSourceKinds(
                w!("*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
            )
        }
        .is_ok(),
        Err(_) => false,
    };
    if !con_hilos {
        // SAFETY: la vista vive.
        unsafe {
            vista.AddWebResourceRequestedFilter(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)
        }
        .map_err(error)?;
    }
    let (o, e, r) = (origen.clone(), entorno.clone(), ruta.to_path_buf());
    let pide = WebResourceRequestedEventHandler::create(Box::new(move |_v, args| {
        let Some(args) = args else { return Ok(()) };
        let mut uri = PWSTR::null();
        // SAFETY: `args` vive durante el evento; la cadena se libera con
        // `take_pwstr`.
        unsafe { args.Request()?.Uri(&mut uri)? };
        let uri = take_pwstr(uri);
        let (codigo, motivo, bytes, cab) = match que_es(&uri, &o) {
            Que::DeElla | Que::Publica => return Ok(()),
            // Se lee cada vez: «Recargar» ensena lo de ahora.
            Que::Ella => match std::fs::read(&r) {
                Ok(b) => {
                    let c = cabeceras(&b, con_hilos);
                    (200, w!("OK"), b, c)
                }
                Err(_) => (404, w!("Not Found"), Vec::new(), String::new()),
            },
            Que::No => (403, w!("Forbidden"), Vec::new(), String::new()),
        };
        let cab = CoTaskMemPWSTR::from(cab.as_str());
        // SAFETY: `SHCreateMemStream` copia los bytes; las cadenas viven
        // durante la llamada y WebView2 las copia.
        unsafe {
            let flujo = SHCreateMemStream(Some(&bytes));
            let respuesta = e.CreateWebResourceResponse(
                flujo.as_ref(),
                codigo,
                motivo,
                *cab.as_ref().as_pcwstr(),
            )?;
            args.SetResponse(&respuesta)
        }
    }));
    // SAFETY: `token` es local; el manejador queda referenciado por WebView2.
    unsafe { vista.add_WebResourceRequested(&pide, &mut token) }.map_err(error)?;

    // Adonde quiere irse, ella o un marco de dentro.
    let ir = |solo_ella: bool| {
        let (o, enlaces) = (origen.clone(), Rc::clone(enlaces));
        NavigationStartingEventHandler::create(Box::new(
            move |_v, args: Option<ICoreWebView2NavigationStartingEventArgs>| {
                let Some(args) = args else { return Ok(()) };
                let mut uri = PWSTR::null();
                let mut pulsado = windows::core::BOOL(0);
                // SAFETY: `args` vive durante el evento; las salidas son
                // locales y la cadena se libera con `take_pwstr`.
                unsafe {
                    args.Uri(&mut uri)?;
                    args.IsUserInitiated(&mut pulsado)?;
                }
                let uri = take_pwstr(uri);
                let que = que_es(&uri, &o);
                if que == Que::Ella || (que == Que::DeElla && !solo_ella) {
                    return Ok(());
                }
                // SAFETY: propiedad del propio evento.
                unsafe { args.SetCancel(true)? };
                apuntar(&enlaces, uri, que, pulsado.as_bool());
                Ok(())
            },
        ))
    };
    // SAFETY: `token` es local; los manejadores quedan referenciados por
    // WebView2.
    unsafe {
        vista
            .add_NavigationStarting(&ir(true), &mut token)
            .and_then(|()| vista.add_FrameNavigationStarting(&ir(false), &mut token))
    }
    .map_err(error)?;

    // Las ventanas nuevas.
    let (o, en) = (origen.clone(), Rc::clone(enlaces));
    let nueva = NewWindowRequestedEventHandler::create(Box::new(move |_v, args| {
        let Some(args) = args else { return Ok(()) };
        let mut uri = PWSTR::null();
        let mut pulsado = windows::core::BOOL(0);
        // SAFETY: como arriba.
        unsafe {
            args.SetHandled(true)?;
            args.Uri(&mut uri)?;
            args.IsUserInitiated(&mut pulsado)?;
        }
        let uri = take_pwstr(uri);
        let que = que_es(&uri, &o);
        apuntar(&en, uri, que, pulsado.as_bool());
        Ok(())
    }));
    // SAFETY: como arriba.
    unsafe { vista.add_NewWindowRequested(&nueva, &mut token) }.map_err(error)?;

    // Los programas (`ms-…:`, `search-ms:`). Un runtime sin esto pregunta el
    // solo antes de abrirlos.
    if let Ok(v) = vista.cast::<ICoreWebView2_18>() {
        let fuera = LaunchingExternalUriSchemeEventHandler::create(Box::new(|_v, args| {
            match args {
                // SAFETY: propiedad del propio evento.
                Some(args) => unsafe { args.SetCancel(true) },
                None => Ok(()),
            }
        }));
        // SAFETY: como arriba.
        unsafe { v.add_LaunchingExternalUriScheme(&fuera, &mut token) }.map_err(error)?;
    }
    // Sin poder desviar descargas (`ICoreWebView2_4`) el runtime es tan viejo
    // que no se sabe que mas le falta.
    vista.cast::<ICoreWebView2_4>().map_err(error)?;
    Ok(origen)
}

/// Un enlace publico que pulso el usuario, para abrirlo fuera.
fn apuntar(enlaces: &Enlaces, uri: String, que: Que, pulsado: bool) {
    let mut v = enlaces.borrow_mut();
    if que == Que::Publica && pulsado && v.len() < MAX_ENLACES {
        v.push(uri);
    } else {
        tracing::info!("pagina de la comunidad: no se va a donde pide");
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_archivo_tiene_su_origen_y_siempre_el_mismo() {
        let a = origen_de(Path::new(r"C:\D\proyectos\a\Mina.html"));
        assert_eq!(a, origen_de(Path::new("c:/d/proyectos/a/mina.html")));
        assert_ne!(a, origen_de(Path::new(r"C:\D\proyectos\b\Mina.html")));
        assert!(a.starts_with("https://p") && a.ends_with(".comunidad.invalid/"));
        assert_ne!(carpeta(), crate::carpeta_de_datos());
    }

    #[test]
    fn de_fuera_solo_https_a_un_sitio_publico() {
        let o = origen_de(Path::new(r"C:\a.html"));
        for si in ["", "#sitio", "?v=2"] {
            assert_eq!(que_es(&format!("{o}{si}"), &o), Que::Ella, "{si}");
        }
        for (uri, que) in [
            ("https://cdn.jsdelivr.net/npm/x.js", Que::Publica),
            ("https://a.example.com:8443?x", Que::Publica),
            ("data:text/html,hola", Que::DeElla),
            ("blob:https://p.comunidad.invalid/1", Que::DeElla),
            ("about:blank", Que::DeElla),
        ] {
            assert_eq!(que_es(uri, &o), que, "{uri}");
        }
        let otra = origen_de(Path::new(r"C:\b.html"));
        for no in [
            // Los archivos del PC y los de la red (la clave de Windows).
            "file:///C:/Users/Ana/notas.txt",
            "FILE://servidor/compartida/x.png",
            r"\\servidor\compartida\x.png",
            // Sin cifrar, y la red de casa.
            "http://example.com/",
            "https://servidor/",
            "https://localhost/",
            "https://nas.local/",
            "https://impresora.lan:631/",
            "https://127.0.0.1/",
            "https://192.168.1.1/",
            "https://2130706433/",
            "https://0x7f.0x1/",
            "https://[::1]/",
            "https://nas.local./",
            r"https://servidor\@example.com/",
            "https://a.com@servidor/",
            // Otra pagina de la comunidad, y lo que no hay en la suya.
            &otra,
            &format!("{o}otro.html"),
            "search-ms:query=x",
            "ms-settings:",
            "javascript:alert(1)",
            "edge://settings",
            "about:version",
            "",
        ] {
            assert_eq!(que_es(no, &o), Que::No, "{no}");
        }
    }

    #[test]
    fn la_politica_no_deja_marcos_de_fuera_ni_conexiones_sin_cifrar() {
        let c = cabeceras("ñ".as_bytes(), false);
        assert!(c.contains("text/html; charset=utf-8\r\n"));
        assert!(c.contains("frame-src data: blob:;") && c.contains("worker-src 'none'"));
        assert!(!c.contains("ws:") && !c.contains("http:") && !c.contains("file:"));
        assert!(cabeceras(b"\xF1", true).contains("Content-Type: text/html\r\n"));
        assert!(politica(true).contains("worker-src blob:;"));
        // Una sola linea por cabecera.
        assert_eq!(c.lines().count(), 5);
    }

    #[test]
    fn solo_se_abre_fuera_lo_que_pulsa_el_usuario() {
        let e = Enlaces::default();
        apuntar(&e, "https://a.com/".into(), Que::Publica, false);
        apuntar(&e, "file:///c:/x".into(), Que::No, true);
        assert!(e.borrow().is_empty());
        for _ in 0..9 {
            apuntar(&e, "https://a.com/".into(), Que::Publica, true);
        }
        assert_eq!(e.borrow().len(), MAX_ENLACES);
    }
}
