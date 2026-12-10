//! **El navegador del agente** («Navegar», Android 0.221-0.222): un
//! WebView2 que **si** navega por internet, dentro de una ventana de quien
//! llama (la del visor, con su barra). A diferencia de [`crate::VisorHtml`],
//! que abre un fichero del disco, aqui la pagina es cualquier web `http(s)`:
//!
//! - **Endurecido**: sin objetos del anfitrion ni mensajes a la app (la
//!   pagina no puede hablar con PinDesk), sin las herramientas de
//!   desarrollo, solo `http(s)` (lo demas se para y se avisa,
//!   [`SucesoNav::Bloqueado`]); una ventana nueva se abre en la misma vista;
//!   **las descargas se paran siempre** y se avisan ([`SucesoNav::Descarga`])
//!   para que quien lo lleva pregunte.
//! - **Para el agente**: [`NavegadorWeb::ejecutar`] (los guiones de la foto y
//!   de cada accion, `ExecuteScript`), [`NavegadorWeb::captura`] (el
//!   protocolo de DevTools, `Page.captureScreenshot` en JPEG) y
//!   [`NavegadorWeb::devtools`] para lo demas.
//! - **Para el usuario**: atras, adelante, recargar, parar y el esquema de
//!   color (la luna/sol, `prefers-color-scheme`).
//!
//! Todo en el hilo de la ventana: los avisos llegan al bombear sus mensajes
//! y se recogen con [`NavegadorWeb::tomar_sucesos`].

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use pindesk_geom::Rect;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2, ICoreWebView2_4, ICoreWebView2Controller, ICoreWebView2Settings2,
};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, CoTaskMemPWSTR, DocumentTitleChangedEventHandler,
    DownloadStartingEventHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::HWND;
use windows::core::{Interface, PWSTR};

use crate::ErrorWeb;

/// Lo que va pasando en el navegador, para quien lo lleva.
type Sucesos = Rc<RefCell<VecDeque<SucesoNav>>>;

/// Lo que paso en el navegador desde la ultima vez.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SucesoNav {
    /// Empezo a cargar una pagina.
    Cargando(String),
    /// Acabo de cargar (bien o no).
    Cargado { ok: bool },
    /// Cambio el titulo.
    Titulo(String),
    /// La pagina quiso bajar un archivo: se paro.
    Descarga(String),
    /// La pagina quiso ir a algo que no es `http(s)`: se paro.
    Bloqueado(String),
    /// Esc o F11 dentro de la pagina.
    Tecla(u32),
}

/// Si se deja ir a esta direccion.
pub fn se_puede_abrir(uri: &str) -> bool {
    let u = uri.trim().to_ascii_lowercase();
    u.starts_with("https://") || u.starts_with("http://") || u == "about:blank"
}

/// **El navegador**, dentro de una ventana de quien llama. Soltarlo lo cierra.
pub struct NavegadorWeb {
    controlador: ICoreWebView2Controller,
    vista: ICoreWebView2,
    sucesos: Rc<RefCell<VecDeque<SucesoNav>>>,
}

fn error(e: windows::core::Error) -> ErrorWeb {
    ErrorWeb::Creacion(e.to_string())
}

impl NavegadorWeb {
    /// Crea el WebView2 dentro de `padre`, en `area` (pixeles de su zona de
    /// cliente), en blanco. Navegar es [`NavegadorWeb::ir`].
    pub fn nuevo(padre: HWND, area: Rect) -> Result<NavegadorWeb, ErrorWeb> {
        if !crate::VisorHtml::hay_runtime() {
            return Err(ErrorWeb::SinRuntime);
        }
        let t0 = std::time::Instant::now();
        let (_entorno, controlador) = crate::entorno_y_controlador(padre)?;
        match Self::montar(&controlador, area, t0) {
            Ok((vista, sucesos)) => Ok(NavegadorWeb {
                controlador,
                vista,
                sucesos,
            }),
            Err(e) => {
                crate::cerrar_tras_fallo(&controlador, &e);
                Err(e)
            }
        }
    }

    /// Lo de [`NavegadorWeb::nuevo`] con el controlador ya hecho.
    fn montar(
        controlador: &ICoreWebView2Controller,
        area: Rect,
        t0: std::time::Instant,
    ) -> Result<(ICoreWebView2, Sucesos), ErrorWeb> {
        // SAFETY: `controlador` acaba de llegar de WebView2 y es valido; el
        // RECT se construye aqui.
        let vista = unsafe {
            controlador
                .SetBounds(crate::a_rect(area))
                .and_then(|()| controlador.SetIsVisible(true))
                .and_then(|()| controlador.CoreWebView2())
        }
        .map_err(error)?;
        crate::medir_carga(&vista, "navegador", t0);
        // SAFETY: `vista` es valida; los ajustes son propiedades simples.
        unsafe {
            let a = vista.Settings().map_err(error)?;
            // La pagina no habla con la app: ni objetos ni mensajes.
            let _ = a.SetAreHostObjectsAllowed(false);
            let _ = a.SetIsWebMessageEnabled(false);
            let _ = a.SetAreDevToolsEnabled(false);
            let _ = a.SetIsStatusBarEnabled(true);
            let _ = a.SetIsZoomControlEnabled(true);
            let _ = a.SetAreDefaultContextMenusEnabled(true);
        }
        let sucesos: Rc<RefCell<VecDeque<SucesoNav>>> = Rc::default();
        escuchar(&vista, controlador, sucesos.clone())?;
        Ok((vista, sucesos))
    }

    /// **Va a `url`** (solo `http(s)`; lo demas no se abre).
    pub fn ir(&self, url: &str) -> Result<(), ErrorWeb> {
        if !se_puede_abrir(url) {
            return Err(ErrorWeb::Navegacion(format!("solo http(s): {url}")));
        }
        let u = CoTaskMemPWSTR::from(url);
        // SAFETY: `u` vive durante la llamada y WebView2 la copia.
        unsafe { self.vista.Navigate(*u.as_ref().as_pcwstr()) }
            .map_err(|e| ErrorWeb::Navegacion(e.to_string()))
    }

    /// Vuelve atras; `false` si no habia.
    pub fn atras(&self) -> bool {
        let mut puede = windows::core::BOOL::default();
        // SAFETY: vista viva; `puede` es local.
        unsafe {
            if self.vista.CanGoBack(&mut puede).is_err() || !puede.as_bool() {
                return false;
            }
            self.vista.GoBack().is_ok()
        }
    }

    /// Adelante; `false` si no habia.
    pub fn adelante(&self) -> bool {
        let mut puede = windows::core::BOOL::default();
        // SAFETY: vista viva; `puede` es local.
        unsafe {
            if self.vista.CanGoForward(&mut puede).is_err() || !puede.as_bool() {
                return false;
            }
            self.vista.GoForward().is_ok()
        }
    }

    pub fn recargar(&self) {
        // SAFETY: vista viva.
        let _ = unsafe { self.vista.Reload() };
    }

    pub fn detener(&self) {
        // SAFETY: vista viva.
        let _ = unsafe { self.vista.Stop() };
    }

    /// La direccion de ahora.
    pub fn url(&self) -> String {
        let mut u = PWSTR::null();
        // SAFETY: vista viva; la cadena se libera con `take_pwstr`.
        if unsafe { self.vista.Source(&mut u) }.is_ok() {
            take_pwstr(u)
        } else {
            String::new()
        }
    }

    /// El titulo de la pagina.
    pub fn titulo(&self) -> String {
        let mut t = PWSTR::null();
        // SAFETY: vista viva; la cadena se libera con `take_pwstr`.
        if unsafe { self.vista.DocumentTitle(&mut t) }.is_ok() {
            take_pwstr(t)
        } else {
            String::new()
        }
    }

    /// **El agente de usuario** con que se presenta a las webs (`None` si
    /// este WebView2 no lo deja leer).
    pub fn agente_de_usuario(&self) -> Option<String> {
        // SAFETY: vista viva; la cadena se libera con `take_pwstr`.
        unsafe {
            let a: ICoreWebView2Settings2 = self.vista.Settings().ok()?.cast().ok()?;
            let mut u = PWSTR::null();
            a.UserAgent(&mut u).ok()?;
            Some(take_pwstr(u))
        }
    }

    /// **Cambia el agente de usuario** (para las paginas que se abran desde
    /// ahora). `false` si este WebView2 no lo deja.
    pub fn poner_agente_de_usuario(&self, agente: &str) -> bool {
        let u = CoTaskMemPWSTR::from(agente);
        // SAFETY: vista viva; `u` vive durante la llamada y WebView2 la copia.
        unsafe {
            self.vista
                .Settings()
                .and_then(|a| a.cast::<ICoreWebView2Settings2>())
                .and_then(|a| a.SetUserAgent(*u.as_ref().as_pcwstr()))
                .is_ok()
        }
    }

    /// **Corre `js`** y le da a `al_volver` lo que devuelva, en JSON.
    pub fn ejecutar(&self, js: &str, al_volver: Box<dyn FnOnce(String) + 'static>) {
        crate::ejecutar_en(&self.vista, js, al_volver);
    }

    /// **Un metodo del protocolo de DevTools** (`Page.captureScreenshot`…),
    /// con sus parametros en JSON; `al_volver` recibe la respuesta en JSON o
    /// `None` si fallo.
    pub fn devtools(
        &self,
        metodo: &str,
        parametros: &str,
        al_volver: Box<dyn FnOnce(Option<String>) + 'static>,
    ) {
        let m = CoTaskMemPWSTR::from(metodo);
        let p = CoTaskMemPWSTR::from(parametros);
        let manejador =
            CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hecho, json| {
                al_volver(hecho.is_ok().then_some(json));
                Ok(())
            }));
        // SAFETY: las cadenas viven durante la llamada y WebView2 las copia;
        // el manejador es un objeto COM que WebView2 retiene hasta llamarlo.
        if let Err(e) = unsafe {
            self.vista.CallDevToolsProtocolMethod(
                *m.as_ref().as_pcwstr(),
                *p.as_ref().as_pcwstr(),
                &manejador,
            )
        } {
            tracing::warn!(error = %e, metodo, "no se pudo llamar a DevTools");
        }
    }

    /// **Una captura de lo que se ve**, en JPEG (DevTools
    /// `Page.captureScreenshot`).
    pub fn captura(&self, al_volver: Box<dyn FnOnce(Option<Vec<u8>>) + 'static>) {
        self.devtools(
            "Page.captureScreenshot",
            r#"{"format":"jpeg","quality":70}"#,
            Box::new(move |r| {
                let bytes = r
                    .and_then(|j| crate::puente::campo_de_texto(&j, "data"))
                    .and_then(|b| crate::base64::descodificar(&b));
                al_volver(bytes);
            }),
        );
    }

    /// El esquema de color que se le pide a la pagina.
    pub fn poner_oscuro(&self, oscuro: bool) {
        crate::poner_esquema(&self.controlador, oscuro);
    }

    pub fn redimensionar(&self, area: Rect) {
        // SAFETY: controlador vivo; el RECT es local.
        unsafe {
            let _ = self.controlador.SetBounds(crate::a_rect(area));
            let _ = self.controlador.NotifyParentWindowPositionChanged();
        }
    }

    pub fn enfocar(&self) {
        crate::enfocar(&self.controlador);
    }

    pub fn pedir_memoria(&self, poca: bool) -> bool {
        crate::pedir_memoria(&self.controlador, poca)
    }

    /// Lo que paso desde la ultima vez.
    pub fn tomar_sucesos(&self) -> Vec<SucesoNav> {
        self.sucesos.borrow_mut().drain(..).collect()
    }
}

impl Drop for NavegadorWeb {
    fn drop(&mut self) {
        // SAFETY: el controlador sigue vivo; `Close` apaga su navegador.
        if let Err(e) = unsafe { self.controlador.Close() } {
            tracing::warn!(error = %e, "el navegador del agente no cerro limpiamente");
        }
        crate::controlador_cerrado();
    }
}

fn escuchar(
    vista: &ICoreWebView2,
    controlador: &ICoreWebView2Controller,
    sucesos: Rc<RefCell<VecDeque<SucesoNav>>>,
) -> Result<(), ErrorWeb> {
    let s1 = sucesos.clone();
    let empieza = NavigationStartingEventHandler::create(Box::new(move |_v, args| {
        let Some(args) = args else { return Ok(()) };
        let mut uri = PWSTR::null();
        // SAFETY: `args` vive durante el evento; la cadena se libera abajo.
        unsafe { args.Uri(&mut uri)? };
        let uri = take_pwstr(uri);
        if se_puede_abrir(&uri) {
            s1.borrow_mut().push_back(SucesoNav::Cargando(uri));
        } else {
            // SAFETY: propiedad del propio evento.
            unsafe { args.SetCancel(true)? };
            s1.borrow_mut().push_back(SucesoNav::Bloqueado(uri));
        }
        Ok(())
    }));
    let s2 = sucesos.clone();
    let acaba = NavigationCompletedEventHandler::create(Box::new(move |_v, args| {
        let mut ok = windows::core::BOOL::default();
        if let Some(a) = args {
            // SAFETY: `args` vive durante el evento; `ok` es local.
            let _ = unsafe { a.IsSuccess(&mut ok) };
        }
        s2.borrow_mut()
            .push_back(SucesoNav::Cargado { ok: ok.as_bool() });
        Ok(())
    }));
    let s3 = sucesos.clone();
    let titulo = DocumentTitleChangedEventHandler::create(Box::new(move |v, _| {
        if let Some(v) = v {
            let mut t = PWSTR::null();
            // SAFETY: la vista vive durante el evento; la cadena se libera.
            if unsafe { v.DocumentTitle(&mut t) }.is_ok() {
                s3.borrow_mut().push_back(SucesoNav::Titulo(take_pwstr(t)));
            }
        }
        Ok(())
    }));
    // Una ventana nueva (target=_blank, window.open): en la misma vista.
    let nueva = NewWindowRequestedEventHandler::create(Box::new(move |v, args| {
        let Some(args) = args else { return Ok(()) };
        let mut uri = PWSTR::null();
        // SAFETY: `args` vive durante el evento; la cadena se libera abajo.
        unsafe {
            args.Uri(&mut uri)?;
            args.SetHandled(true)?;
        }
        let uri = take_pwstr(uri);
        if let Some(v) = v
            && se_puede_abrir(&uri)
        {
            let u = CoTaskMemPWSTR::from(uri.as_str());
            // SAFETY: la vista vive durante el evento; `u` durante la llamada.
            let _ = unsafe { v.Navigate(*u.as_ref().as_pcwstr()) };
        }
        Ok(())
    }));
    let mut token = 0i64;
    // SAFETY: `token` es local; los manejadores quedan referenciados por
    // WebView2.
    unsafe {
        vista
            .add_NavigationStarting(&empieza, &mut token)
            .map_err(error)?;
        vista
            .add_NavigationCompleted(&acaba, &mut token)
            .map_err(error)?;
        vista
            .add_DocumentTitleChanged(&titulo, &mut token)
            .map_err(error)?;
        vista
            .add_NewWindowRequested(&nueva, &mut token)
            .map_err(error)?;
    }
    // Las descargas: siempre paradas, y se avisa.
    if let Ok(v4) = vista.cast::<ICoreWebView2_4>() {
        let s4 = sucesos.clone();
        let descarga = DownloadStartingEventHandler::create(Box::new(move |_v, args| {
            let Some(args) = args else { return Ok(()) };
            let mut uri = PWSTR::null();
            // SAFETY: `args` vive durante el evento; la operacion y su cadena
            // tambien (la cadena se libera con `take_pwstr`).
            unsafe {
                args.SetCancel(true)?;
                if let Ok(op) = args.DownloadOperation()
                    && op.Uri(&mut uri).is_ok()
                {
                    s4.borrow_mut()
                        .push_back(SucesoNav::Descarga(take_pwstr(uri)));
                }
            }
            Ok(())
        }));
        // SAFETY: como arriba.
        unsafe { v4.add_DownloadStarting(&descarga, &mut token) }.map_err(error)?;
    }
    // Esc y F11 dentro de la pagina.
    let s5 = sucesos;
    crate::conectar_teclas(
        controlador,
        Rc::new(move |vk| s5.borrow_mut().push_back(SucesoNav::Tecla(vk))),
        Rc::new(std::cell::Cell::new(false)),
    )?;
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_se_abre_lo_de_internet() {
        assert!(se_puede_abrir("https://www.iberia.com/"));
        assert!(se_puede_abrir("HTTP://a.es"));
        assert!(se_puede_abrir("about:blank"));
        // Caso negativo: ni ficheros, ni guiones, ni otras apps.
        for u in [
            "file:///C:/x.html",
            "javascript:alert(1)",
            "ms-settings:",
            "data:text/html,x",
        ] {
            assert!(!se_puede_abrir(u), "{u}");
        }
    }
}
