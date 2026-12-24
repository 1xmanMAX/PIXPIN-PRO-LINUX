//! **El navegador del agente** («Navegar», Android 0.221-0.222): un
//! WebView2 que **si** navega por internet, dentro de una ventana de quien
//! llama (la del visor, con su barra). A diferencia de [`crate::VisorHtml`],
//! que abre un fichero del disco, aqui la pagina es cualquier web `http(s)`:
//!
//! - **Endurecido**: sin objetos del anfitrion ni mensajes a la app (la
//!   pagina no puede hablar con PinDesk), sin las herramientas de
//!   desarrollo, solo `http(s)` (lo demas se para y se avisa,
//!   [`SucesoNav::Bloqueado`]); una ventana nueva se abre en la misma vista;
//!   **las descargas se paran** y se avisan ([`SucesoNav::Descarga`])
//!   para que quien lo lleva pregunte, salvo las que quien lo lleva desvia a
//!   un fichero suyo ([`NavegadorWeb::desviar_descargas`]: los PDF, al
//!   lector).
//! - **Para el agente**: [`NavegadorWeb::ejecutar`] (los guiones de la foto y
//!   de cada accion, `ExecuteScript`), [`NavegadorWeb::captura`] (el
//!   protocolo de DevTools, `Page.captureScreenshot` en JPEG) y
//!   [`NavegadorWeb::devtools`] para lo demas.
//! - **Varias paginas**: cada una es un `NavegadorWeb`; las de fondo se
//!   esconden y se duermen ([`NavegadorWeb::suspender`]).
//! - **Para el usuario**: atras, adelante, recargar, parar y el esquema de
//!   color (la luna/sol, `prefers-color-scheme`); el video a pantalla
//!   completa de la pagina ([`SucesoNav::PantallaCompleta`]); el bloqueo de
//!   anuncios ([`NavegadorWeb::filtrar`]: lo que el filtro dice se contesta
//!   vacio) y la pagina en PDF ([`NavegadorWeb::guardar_pdf`],
//!   `PrintToPdf`) (Android 0.282).
//!
//! Todo en el hilo de la ventana: los avisos llegan al bombear sus mensajes
//! y se recogen con [`NavegadorWeb::tomar_sucesos`].

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::Path;
use std::rc::Rc;

use pindesk_geom::Rect;
use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_BROWSING_DATA_KINDS, COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE,
    COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY, COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE,
    COREWEBVIEW2_BROWSING_DATA_KINDS_DOWNLOAD_HISTORY,
    COREWEBVIEW2_BROWSING_DATA_KINDS_GENERAL_AUTOFILL, COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED,
    COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS, COREWEBVIEW2_PERMISSION_KIND_CAMERA,
    COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, COREWEBVIEW2_PERMISSION_KIND_UNKNOWN_PERMISSION,
    COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PERMISSION_STATE_DENY,
    COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER, COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT, ICoreWebView2, ICoreWebView2_3, ICoreWebView2_4,
    ICoreWebView2_7, ICoreWebView2_8, ICoreWebView2_13, ICoreWebView2_14, ICoreWebView2_16,
    ICoreWebView2Controller, ICoreWebView2Environment, ICoreWebView2Environment6,
    ICoreWebView2PermissionRequestedEventArgs3, ICoreWebView2Profile2, ICoreWebView2Settings2,
};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, CoTaskMemPWSTR,
    ContainsFullScreenElementChangedEventHandler, DocumentTitleChangedEventHandler,
    DownloadStartingEventHandler, NavigationCompletedEventHandler, NavigationStartingEventHandler,
    NewWindowRequestedEventHandler, PrintToPdfCompletedHandler, WebResourceRequestedEventHandler,
    take_pwstr,
};
use windows::Win32::Foundation::HWND;
use windows::core::{Interface, PWSTR};

use crate::ErrorWeb;

/// Lo que va pasando en el navegador, para quien lo lleva.
type Sucesos = Rc<RefCell<VecDeque<SucesoNav>>>;
/// El [`Desvio`] de ahora (se cambia con el navegador ya hecho).
type ElDesvio = Rc<RefCell<Option<Desvio>>>;

/// Lo que paso en el navegador desde la ultima vez.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SucesoNav {
    /// Empezo a cargar una pagina.
    Cargando(String),
    /// **La direccion de lo que ya se ve** (`Source`): la unica que se
    /// ensena. La de [`SucesoNav::Cargando`] es adonde se quiere ir, y una
    /// pagina puede dejarla colgada para parecer otra.
    Direccion(String),
    /// El certificado de ese servidor no vale (WebView2 avisa el mismo).
    CertificadoMalo(String),
    /// La pagina suena, o dejo de sonar.
    Suena(bool),
    /// Un atajo de [`NavegadorWeb::poner_atajos`] pulsado en la pagina.
    Atajo {
        vk: u32,
        ctrl: bool,
        shift: bool,
        alt: bool,
    },
    /// Acabo de cargar (bien o no).
    Cargado { ok: bool },
    /// Cambio el titulo.
    Titulo(String),
    /// La pagina quiso bajar un archivo: se paro.
    Descarga(String),
    /// Una descarga desviada ([`NavegadorWeb::desviar_descargas`]) ya esta
    /// en `ruta`.
    Bajada {
        descarga: Descarga,
        ruta: std::path::PathBuf,
    },
    /// La pagina quiso ir a algo que no es `http(s)`: se paro.
    Bloqueado(String),
    /// Esc o F11 dentro de la pagina.
    Tecla(u32),
    /// Un elemento de la pagina (el video) entro o salio de pantalla
    /// completa.
    PantallaCompleta(bool),
    /// La pagina se quiere cerrar (`window.close()`).
    Cerrar,
}

/// **Una descarga que empieza**, con lo que dice de si misma.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Descarga {
    pub uri: String,
    /// `Content-Type`, tal cual.
    pub tipo: String,
    /// `Content-Disposition`, tal cual.
    pub disposicion: String,
    /// La ruta que propone el navegador (de ahi el nombre).
    pub sugerida: String,
    /// Lo que dice que mide, si lo dice.
    pub bytes: Option<u64>,
}

/// **Quien decide si una descarga se desvia**: la ruta (temporal, propia)
/// donde la deja el navegador, o `None` para pararla y avisar
/// ([`SucesoNav::Descarga`]).
pub type Desvio = Rc<dyn Fn(&Descarga) -> Option<std::path::PathBuf>>;

/// **El filtro de lo que pide la pagina**: `(recurso, pagina, principal)`;
/// `true` se contesta vacio (204) sin salir a la red.
pub type Filtro = Rc<dyn Fn(&str, &str, bool) -> bool>;

/// Si se deja ir a esta direccion.
pub fn se_puede_abrir(uri: &str) -> bool {
    let u = uri.trim().to_ascii_lowercase();
    u.starts_with("https://") || u.starts_with("http://") || u == "about:blank"
}

/// **El navegador**, dentro de una ventana de quien llama. Soltarlo lo cierra.
pub struct NavegadorWeb {
    controlador: ICoreWebView2Controller,
    vista: ICoreWebView2,
    entorno: ICoreWebView2Environment,
    sucesos: Rc<RefCell<VecDeque<SucesoNav>>>,
    filtro: Rc<RefCell<Option<Filtro>>>,
    desvio: ElDesvio,
    pedidos: Pedidos,
}

/// **Quien decide si una ventana nueva** (`window.open`, `target=_blank`)
/// va a una ventana propia: `(direccion, pedida con un toque, con medidas
/// propias)` (un `window.open(…, "width=…")` es una emergente; un enlace
/// `target=_blank`, no). Si no, se abre en la misma vista.
pub type Emergente = Rc<dyn Fn(&str, bool, bool) -> bool>;

/// Lo que la pagina pide y espera respuesta (de quien lleva el navegador).
#[derive(Clone, Default)]
struct Pedidos {
    emergente: Rc<RefCell<Option<Emergente>>>,
    ventanas: Rc<RefCell<VecDeque<VentanaPedida>>>,
    micros: Rc<RefCell<VecDeque<MicroPedido>>>,
}

/// **Una ventana emergente pedida** (el «Continuar con Microsoft…» de un
/// inicio de sesion): espera a que quien lleva el navegador le de una vista
/// nueva ([`VentanaPedida::poner_en`]) o la deje en la misma
/// ([`VentanaPedida::en_la_misma`]). Soltarla sin mas es lo segundo.
pub struct VentanaPedida {
    args: webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2NewWindowRequestedEventArgs,
    aplazado: webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Deferral,
    vista: ICoreWebView2,
    pub uri: String,
    /// Las medidas que pidio la pagina (pixeles), si las pidio.
    pub medidas: Option<(u32, u32)>,
    hecha: bool,
}

impl VentanaPedida {
    /// La ventana se abre en `nav` (recien hecho, sin haber navegado).
    pub fn poner_en(mut self, nav: &NavegadorWeb) -> bool {
        // SAFETY: los argumentos y su aplazamiento siguen vivos (los
        // retenemos); la vista nueva es del mismo entorno.
        let bien = unsafe {
            self.args
                .SetNewWindow(&nav.vista)
                .and_then(|()| self.args.SetHandled(true))
                .and_then(|()| self.aplazado.Complete())
        };
        self.hecha = bien.is_ok();
        if let Err(e) = bien {
            tracing::warn!(error = %e, "navegador: la ventana nueva no se pudo poner");
        }
        self.hecha
    }

    /// Como antes: la direccion, en la misma vista.
    pub fn en_la_misma(self) {}
}

impl Drop for VentanaPedida {
    fn drop(&mut self) {
        if self.hecha {
            return;
        }
        // SAFETY: como en `poner_en`; `Handled` evita la ventana de serie
        // de WebView2 (sin endurecer).
        unsafe {
            let _ = self.args.SetHandled(true);
            let _ = self.aplazado.Complete();
        }
        if se_puede_abrir(&self.uri) {
            let u = CoTaskMemPWSTR::from(self.uri.as_str());
            // SAFETY: la vista vive; `u` durante la llamada.
            let _ = unsafe { self.vista.Navigate(*u.as_ref().as_pcwstr()) };
        }
    }
}

/// **La pagina pide el microfono**: espera [`MicroPedido::contestar`].
/// Soltarlo sin contestar es negarlo.
pub struct MicroPedido {
    args: webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2PermissionRequestedEventArgs,
    aplazado: webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Deferral,
    pub uri: String,
    pub con_un_toque: bool,
    contestado: bool,
}

impl MicroPedido {
    pub fn contestar(mut self, si: bool) {
        self.responder(si);
    }

    fn responder(&mut self, si: bool) {
        if self.contestado {
            return;
        }
        self.contestado = true;
        let estado = if si {
            COREWEBVIEW2_PERMISSION_STATE_ALLOW
        } else {
            COREWEBVIEW2_PERMISSION_STATE_DENY
        };
        // SAFETY: los argumentos y su aplazamiento siguen vivos (los
        // retenemos hasta aqui).
        unsafe {
            let _ = self.args.SetState(estado);
            let _ = self.aplazado.Complete();
        }
    }
}

impl Drop for MicroPedido {
    fn drop(&mut self) {
        self.responder(false);
    }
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
        let (entorno, controlador) = crate::entorno_y_controlador(padre)?;
        match Self::montar(&controlador, area, t0) {
            Ok((vista, sucesos, desvio, pedidos)) => Ok(NavegadorWeb {
                controlador,
                vista,
                entorno,
                sucesos,
                filtro: Rc::default(),
                desvio,
                pedidos,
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
    ) -> Result<(ICoreWebView2, Sucesos, ElDesvio, Pedidos), ErrorWeb> {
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
        let desvio: ElDesvio = Rc::default();
        let pedidos = Pedidos::default();
        escuchar(
            &vista,
            controlador,
            sucesos.clone(),
            desvio.clone(),
            pedidos.clone(),
        )?;
        Ok((vista, sucesos, desvio, pedidos))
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

    /// **Los atajos del navegador** (Ctrl+L, Ctrl+T…): `es` dice si una
    /// tecla con sus modificadores (Ctrl, Mayus, Alt) lo es; entonces la
    /// pagina no la ve y llega como [`SucesoNav::Atajo`]. Se llama una vez.
    pub fn poner_atajos(&self, es: Rc<dyn Fn(u32, bool, bool, bool) -> bool>) {
        use webview2_com::AcceleratorKeyPressedEventHandler;
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN,
        };
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            GetKeyState, VIRTUAL_KEY, VK_CONTROL, VK_MENU, VK_SHIFT,
        };
        let sucesos = self.sucesos.clone();
        let manejador = AcceleratorKeyPressedEventHandler::create(Box::new(move |_c, args| {
            let Some(args) = args else { return Ok(()) };
            let (mut clase, mut vk) = (Default::default(), 0u32);
            // SAFETY: `args` vive durante el evento; las salidas son locales.
            unsafe {
                args.KeyEventKind(&mut clase)?;
                args.VirtualKey(&mut vk)?;
            }
            if clase != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                && clase != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
            {
                return Ok(());
            }
            // SAFETY: solo lee el estado de una tecla.
            let pulsada = |t: VIRTUAL_KEY| unsafe { GetKeyState(i32::from(t.0)) < 0 };
            let (ctrl, shift, alt) = (pulsada(VK_CONTROL), pulsada(VK_SHIFT), pulsada(VK_MENU));
            if es(vk, ctrl, shift, alt) {
                // SAFETY: propiedad del propio evento.
                unsafe { args.SetHandled(true)? };
                sucesos.borrow_mut().push_back(SucesoNav::Atajo {
                    vk,
                    ctrl,
                    shift,
                    alt,
                });
            }
            Ok(())
        }));
        let mut token = 0i64;
        // SAFETY: controlador vivo; el manejador queda referenciado por el.
        if let Err(e) = unsafe {
            self.controlador
                .add_AcceleratorKeyPressed(&manejador, &mut token)
        } {
            tracing::warn!(error = %e, "navegador: sin atajos");
        }
    }

    /// **Se ve o no** (una pagina de fondo no pinta).
    pub fn mostrar(&self, si: bool) {
        // SAFETY: controlador vivo.
        let _ = unsafe { self.controlador.SetIsVisible(si) };
    }

    /// **Duerme una pagina que no se ve** (`TrySuspend`): sin temporizadores
    /// ni guiones, y con la memoria baja. Al ensenarla despierta sola.
    pub fn suspender(&self) {
        let manejador =
            webview2_com::TrySuspendCompletedHandler::create(Box::new(move |hecho, si| {
                tracing::debug!(bien = hecho.is_ok(), si, "navegador: pagina suspendida");
                Ok(())
            }));
        // SAFETY: vista viva; el manejador lo retiene WebView2 hasta llamarlo.
        let hecho = unsafe {
            self.vista
                .cast::<ICoreWebView2_3>()
                .and_then(|v| v.TrySuspend(&manejador))
        };
        if let Err(e) = hecho {
            tracing::debug!(error = %e, "navegador: la pagina no se pudo suspender");
        }
        self.pedir_memoria(true);
    }

    /// La despierta (y a ensenarla: [`NavegadorWeb::mostrar`]).
    pub fn despertar(&self) {
        // SAFETY: vista viva. Falla si no estaba suspendida, y da igual.
        let _ = unsafe {
            self.vista
                .cast::<ICoreWebView2_3>()
                .and_then(|v| v.Resume())
        };
        self.pedir_memoria(false);
    }

    /// El zoom de la pagina (`ZoomFactor`, 1 es el 100 %).
    pub fn zoom(&self) -> f64 {
        crate::zoom_de(&self.controlador)
    }

    pub fn poner_zoom(&self, zoom: f64) {
        crate::poner_zoom_en(&self.controlador, zoom);
    }

    /// **Imprimir**: la vista previa del navegador (`ShowPrintUI`), que la
    /// pagina no puede cambiar; con un WebView2 viejo, su `window.print()`.
    pub fn imprimir(&self) {
        // SAFETY: vista viva.
        let hecho = unsafe {
            self.vista
                .cast::<ICoreWebView2_16>()
                .and_then(|v| v.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER))
        };
        if let Err(e) = hecho {
            tracing::debug!(error = %e, "navegador: sin ShowPrintUI");
            self.ejecutar("window.print()", Box::new(|_| {}));
        }
    }

    /// **Corta (o deja) las cookies de terceros** en esta pagina, desde la
    /// proxima carga. WebView2 no tiene un ajuste para esto: se usa el del
    /// protocolo de DevTools (`Network.setCookieControls`), que es por
    /// pagina y solo vale con `Network.enable` (sin guardar los cuerpos de
    /// lo que baja). `al_volver`: si este WebView2 lo entiende.
    pub fn cortar_cookies_de_terceros(
        &self,
        cortar: bool,
        al_volver: Box<dyn FnOnce(bool) + 'static>,
    ) {
        self.devtools(
            "Network.enable",
            r#"{"maxTotalBufferSize":0,"maxResourceBufferSize":0}"#,
            Box::new(|_| {}),
        );
        self.devtools(
            "Network.setCookieControls",
            &format!(
                r#"{{"enableThirdPartyCookieRestriction":{cortar},"disableThirdPartyCookieMetadata":{cortar},"disableThirdPartyCookieHeuristics":{cortar}}}"#
            ),
            Box::new(move |r| al_volver(r.is_some())),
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

    /// **Filtra lo que pide la pagina** (el bloqueo de anuncios): desde
    /// ahora, lo que `filtro` diga se contesta vacio. Se escucha la primera
    /// vez; despues solo se cambia el filtro (`None`: nada se para).
    pub fn filtrar(&self, filtro: Option<Filtro>) -> Result<(), ErrorWeb> {
        let ya = self.filtro.borrow().is_some();
        *self.filtro.borrow_mut() = filtro;
        if ya || self.filtro.borrow().is_none() {
            return Ok(());
        }
        let f = self.filtro.clone();
        let entorno = self.entorno.clone();
        let manejador = WebResourceRequestedEventHandler::create(Box::new(move |v, args| {
            let (Some(v), Some(args)) = (v, args) else {
                return Ok(());
            };
            let Some(filtro) = f.borrow().clone() else {
                return Ok(());
            };
            let mut uri = PWSTR::null();
            let mut pagina = PWSTR::null();
            let mut contexto = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
            // SAFETY: `args` y la vista viven durante el evento; las cadenas
            // se liberan con `take_pwstr`.
            let (uri, pagina) = unsafe {
                args.Request()?.Uri(&mut uri)?;
                let _ = v.Source(&mut pagina);
                let _ = args.ResourceContext(&mut contexto);
                (take_pwstr(uri), take_pwstr(pagina))
            };
            let principal = contexto == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT;
            if filtro(&uri, &pagina, principal) {
                // SAFETY: el entorno vive; la respuesta es nueva y la toma
                // la peticion.
                unsafe {
                    let r = entorno.CreateWebResourceResponse(
                        None,
                        204,
                        windows::core::w!("No Content"),
                        windows::core::w!(""),
                    )?;
                    args.SetResponse(&r)?;
                }
            }
            Ok(())
        }));
        let mut token = 0i64;
        // SAFETY: vista viva; el manejador queda referenciado por WebView2.
        unsafe {
            self.vista
                .add_WebResourceRequested(&manejador, &mut token)
                .map_err(error)?;
            self.vista
                .AddWebResourceRequestedFilter(
                    windows::core::w!("*"),
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                )
                .map_err(error)?;
        }
        Ok(())
    }

    /// **La pagina en PDF** (A4, con fondos, sin cabecera ni pie), como
    /// «Imprimir → Guardar como PDF» sin el dialogo. `al_volver` llega en el
    /// hilo de la ventana con si quedo escrito.
    pub fn guardar_pdf(&self, destino: &Path, al_volver: Box<dyn FnOnce(bool) + 'static>) {
        let viejo =
            || ErrorWeb::Creacion("el WebView2 de este equipo es viejo para hacer PDF".into());
        let preparado = (|| -> Result<_, ErrorWeb> {
            let e6 = self
                .entorno
                .cast::<ICoreWebView2Environment6>()
                .map_err(|_| viejo())?;
            let v7 = self.vista.cast::<ICoreWebView2_7>().map_err(|_| viejo())?;
            // SAFETY: el entorno vive; los ajustes son un objeto nuevo.
            let a = unsafe { e6.CreatePrintSettings() }.map_err(error)?;
            // SAFETY: llamadas sobre los ajustes recien creados.
            unsafe {
                a.SetOrientation(COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT)
                    .map_err(error)?;
                // A4 en pulgadas.
                a.SetPageWidth(8.27).map_err(error)?;
                a.SetPageHeight(11.69).map_err(error)?;
                a.SetShouldPrintBackgrounds(true).map_err(error)?;
                a.SetShouldPrintHeaderAndFooter(false).map_err(error)?;
            }
            Ok((v7, a))
        })();
        let (v7, ajustes) = match preparado {
            Ok(x) => x,
            Err(e) => {
                tracing::warn!(%e, "navegador: sin PDF");
                al_volver(false);
                return;
            }
        };
        let destino_ = destino.to_path_buf();
        let mut al_volver = Some(al_volver);
        let al_acabar = PrintToPdfCompletedHandler::create(Box::new(move |codigo, bien| {
            let escrito = std::fs::metadata(&destino_).is_ok_and(|m| m.len() > 0);
            if let Some(f) = al_volver.take() {
                f(codigo.is_ok() && bien && escrito);
            }
            Ok(())
        }));
        let ruta = CoTaskMemPWSTR::from(destino.to_string_lossy().as_ref());
        // SAFETY: `ruta` vive durante la llamada y WebView2 la copia; los
        // ajustes y el manejador son nuestros.
        if let Err(e) = unsafe { v7.PrintToPdf(*ruta.as_ref().as_pcwstr(), &ajustes, &al_acabar) } {
            tracing::warn!(error = %e, "navegador: PrintToPdf no empezo");
        }
    }

    /// **Las descargas que se quedan**: `desvio` dice a que fichero propio
    /// va cada una (el PDF de una web, al lector de PinDesk); las demas se
    /// siguen parando.
    pub fn desviar_descargas(&self, desvio: Option<Desvio>) {
        *self.desvio.borrow_mut() = desvio;
    }

    /// **Las ventanas emergentes** que van a una ventana propia
    /// ([`NavegadorWeb::tomar_ventanas`]); sin esto, todas en la misma vista.
    pub fn ventanas_propias(&self, emergente: Option<Emergente>) {
        *self.pedidos.emergente.borrow_mut() = emergente;
    }

    /// Las ventanas emergentes que esperan su vista.
    pub fn tomar_ventanas(&self) -> Vec<VentanaPedida> {
        self.pedidos.ventanas.borrow_mut().drain(..).collect()
    }

    /// Lo que espera respuesta sobre el microfono (la camara y lo demas que
    /// no sea de serie se niega solo).
    pub fn tomar_micros(&self) -> Vec<MicroPedido> {
        self.pedidos.micros.borrow_mut().drain(..).collect()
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

/// **Borra los datos de navegacion** del perfil: cookies y lo que las
/// paginas guardan en el equipo, la cache, el historial, la lista de
/// descargas (no los ficheros) y lo recordado de los formularios. Las
/// contrasenas guardadas y los ajustes, no. El perfil es el mismo de los
/// visores de PinDesk: lo que un HTML abierto alli guardara en el
/// navegador se va tambien. Solo tras confirmarlo la persona.
pub(crate) fn borrar_datos_de(vista: &ICoreWebView2, al_volver: Box<dyn FnOnce(bool) + 'static>) {
    let que = COREWEBVIEW2_BROWSING_DATA_KINDS(
        COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE.0
            | COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0
            | COREWEBVIEW2_BROWSING_DATA_KINDS_DOWNLOAD_HISTORY.0
            | COREWEBVIEW2_BROWSING_DATA_KINDS_GENERAL_AUTOFILL.0
            | COREWEBVIEW2_BROWSING_DATA_KINDS_BROWSING_HISTORY.0,
    );
    let al_volver = Rc::new(RefCell::new(Some(al_volver)));
    let avisar = al_volver.clone();
    let manejador =
        webview2_com::ClearBrowsingDataCompletedHandler::create(Box::new(move |hecho| {
            if let Some(f) = avisar.borrow_mut().take() {
                f(hecho.is_ok());
            }
            Ok(())
        }));
    // SAFETY: vista viva; el perfil sale de ella y el manejador lo
    // retiene WebView2 hasta llamarlo.
    let pedido = unsafe {
        vista
            .cast::<ICoreWebView2_13>()
            .and_then(|v| v.Profile())
            .and_then(|p| p.cast::<ICoreWebView2Profile2>())
            .and_then(|p| p.ClearBrowsingData(que, &manejador))
    };
    if let Err(e) = pedido {
        tracing::warn!(error = %e, "navegador: no se pudieron borrar los datos");
        if let Some(f) = al_volver.borrow_mut().take() {
            f(false);
        }
    }
}

fn escuchar(
    vista: &ICoreWebView2,
    controlador: &ICoreWebView2Controller,
    sucesos: Rc<RefCell<VecDeque<SucesoNav>>>,
    desvio: ElDesvio,
    pedidos: Pedidos,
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
    // La direccion de lo que se ve: cambia al llegar la pagina nueva (y con
    // `pushState`), no al pedirla.
    let s8 = sucesos.clone();
    let direccion = webview2_com::SourceChangedEventHandler::create(Box::new(move |v, _| {
        if let Some(v) = v {
            let mut u = PWSTR::null();
            // SAFETY: la vista vive durante el evento; la cadena se libera.
            if unsafe { v.Source(&mut u) }.is_ok() {
                s8.borrow_mut()
                    .push_back(SucesoNav::Direccion(take_pwstr(u)));
            }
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
    // Una ventana nueva (target=_blank, window.open): en la misma vista,
    // salvo las que quien lo lleva quiere en una ventana propia (el inicio
    // de sesion de «Continuar con...», que vuelve a su pagina).
    let p1 = pedidos.clone();
    let nueva = NewWindowRequestedEventHandler::create(Box::new(move |v, args| {
        let Some(args) = args else { return Ok(()) };
        let mut uri = PWSTR::null();
        let mut toque = windows::core::BOOL::default();
        let mut medidas = None;
        // SAFETY: `args` vive durante el evento; la cadena se libera abajo;
        // lo demas son valores locales.
        unsafe {
            args.Uri(&mut uri)?;
            let _ = args.IsUserInitiated(&mut toque);
            if let Ok(f) = args.WindowFeatures() {
                let mut con = windows::core::BOOL::default();
                let (mut ancho, mut alto) = (0u32, 0u32);
                if f.HasSize(&mut con).is_ok()
                    && con.as_bool()
                    && f.Width(&mut ancho).is_ok()
                    && f.Height(&mut alto).is_ok()
                {
                    medidas = Some((ancho, alto));
                }
            }
        }
        let uri = take_pwstr(uri);
        let propia = se_puede_abrir(&uri)
            && p1
                .emergente
                .borrow()
                .as_ref()
                .is_some_and(|f| f(&uri, toque.as_bool(), medidas.is_some()));
        if propia
            && let Some(v) = v.clone()
            // SAFETY: `args` vive durante el evento; el aplazamiento lo
            // retenemos hasta contestar.
            && let Ok(aplazado) = unsafe { args.GetDeferral() }
        {
            p1.ventanas.borrow_mut().push_back(VentanaPedida {
                args: args.clone(),
                aplazado,
                vista: v,
                uri,
                medidas,
                hecha: false,
            });
            return Ok(());
        }
        // SAFETY: propiedad del propio evento.
        unsafe { args.SetHandled(true)? };
        if let Some(v) = v
            && se_puede_abrir(&uri)
        {
            let u = CoTaskMemPWSTR::from(uri.as_str());
            // SAFETY: la vista vive durante el evento; `u` durante la llamada.
            let _ = unsafe { v.Navigate(*u.as_ref().as_pcwstr()) };
        }
        Ok(())
    }));
    // `window.close()` de la pagina (la ventana del inicio de sesion, al
    // acabar).
    let s7 = sucesos.clone();
    let cierra = webview2_com::WindowCloseRequestedEventHandler::create(Box::new(move |_v, _| {
        s7.borrow_mut().push_back(SucesoNav::Cerrar);
        Ok(())
    }));
    // **Los permisos** (Android ee125307): el microfono se pregunta (lo
    // lleva quien tiene el navegador, recordado por sitio); la camara, no;
    // lo demas, como siempre.
    let p2 = pedidos;
    let permiso =
        webview2_com::PermissionRequestedEventHandler::create(Box::new(move |_v, args| {
            let Some(args) = args else { return Ok(()) };
            let mut tipo = COREWEBVIEW2_PERMISSION_KIND_UNKNOWN_PERMISSION;
            // SAFETY: `args` vive durante el evento; `tipo` es local.
            unsafe { args.PermissionKind(&mut tipo)? };
            if tipo == COREWEBVIEW2_PERMISSION_KIND_CAMERA {
                // SAFETY: propiedad del propio evento.
                unsafe { args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)? };
                return Ok(());
            }
            if tipo != COREWEBVIEW2_PERMISSION_KIND_MICROPHONE {
                return Ok(());
            }
            let mut uri = PWSTR::null();
            let mut toque = windows::core::BOOL::default();
            // SAFETY: `args` vive durante el evento; la cadena se libera abajo.
            // Lo decidido no se guarda en el perfil: lo recuerda PinDesk.
            let aplazado = unsafe {
                args.Uri(&mut uri)?;
                let _ = args.IsUserInitiated(&mut toque);
                if let Ok(a3) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                    let _ = a3.SetSavesInProfile(false);
                }
                args.GetDeferral()
            };
            let uri = take_pwstr(uri);
            match aplazado {
                Ok(aplazado) => p2.micros.borrow_mut().push_back(MicroPedido {
                    args: args.clone(),
                    aplazado,
                    uri,
                    con_un_toque: toque.as_bool(),
                    contestado: false,
                }),
                // SAFETY: propiedad del propio evento.
                Err(_) => unsafe { args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)? },
            }
            Ok(())
        }));
    // El video (u otro elemento) a pantalla completa: la ventana lo sigue.
    let s6 = sucesos.clone();
    let completa = ContainsFullScreenElementChangedEventHandler::create(Box::new(move |v, _| {
        if let Some(v) = v {
            let mut si = windows::core::BOOL::default();
            // SAFETY: la vista vive durante el evento; `si` es local.
            if unsafe { v.ContainsFullScreenElement(&mut si) }.is_ok() {
                s6.borrow_mut()
                    .push_back(SucesoNav::PantallaCompleta(si.as_bool()));
            }
        }
        Ok(())
    }));
    let mut token = 0i64;
    // SAFETY: `token` es local; los manejadores quedan referenciados por
    // WebView2.
    unsafe {
        vista
            .add_ContainsFullScreenElementChanged(&completa, &mut token)
            .map_err(error)?;
        vista
            .add_NavigationStarting(&empieza, &mut token)
            .map_err(error)?;
        vista
            .add_SourceChanged(&direccion, &mut token)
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
        vista
            .add_WindowCloseRequested(&cierra, &mut token)
            .map_err(error)?;
        vista
            .add_PermissionRequested(&permiso, &mut token)
            .map_err(error)?;
    }
    // Si suena (una pagina que suena no se duerme al pasar al fondo).
    if let Ok(v8) = vista.cast::<ICoreWebView2_8>() {
        let s9 = sucesos.clone();
        let suena = webview2_com::IsDocumentPlayingAudioChangedEventHandler::create(Box::new(
            move |v, _| {
                let mut si = windows::core::BOOL::default();
                if let Some(v) = v
                    && let Ok(v8) = v.cast::<ICoreWebView2_8>()
                    // SAFETY: la vista vive durante el evento; `si` es local.
                    && unsafe { v8.IsDocumentPlayingAudio(&mut si) }.is_ok()
                {
                    s9.borrow_mut().push_back(SucesoNav::Suena(si.as_bool()));
                }
                Ok(())
            },
        ));
        // SAFETY: como arriba.
        let _ = unsafe { v8.add_IsDocumentPlayingAudioChanged(&suena, &mut token) };
    }
    // Un certificado que no vale: se apunta (la direccion no sale como
    // segura aunque se siga) y el aviso lo pone WebView2, como siempre.
    if let Ok(v14) = vista.cast::<ICoreWebView2_14>() {
        let s10 = sucesos.clone();
        let malo = webview2_com::ServerCertificateErrorDetectedEventHandler::create(Box::new(
            move |_v, args| {
                if let Some(args) = args {
                    let mut u = PWSTR::null();
                    // SAFETY: `args` vive durante el evento; la cadena se libera.
                    if unsafe { args.RequestUri(&mut u) }.is_ok() {
                        s10.borrow_mut()
                            .push_back(SucesoNav::CertificadoMalo(take_pwstr(u)));
                    }
                }
                Ok(())
            },
        ));
        // SAFETY: como arriba.
        let _ = unsafe { v14.add_ServerCertificateErrorDetected(&malo, &mut token) };
    }
    // Las descargas: siempre paradas, y se avisa.
    if let Ok(v4) = vista.cast::<ICoreWebView2_4>() {
        let s4 = sucesos.clone();
        let descarga = DownloadStartingEventHandler::create(Box::new(move |_v, args| {
            let Some(args) = args else { return Ok(()) };
            // SAFETY: `args` vive durante el evento, y su operacion tambien.
            let op = unsafe { args.DownloadOperation() }?;
            let d = leer_descarga(&op, &args);
            let destino = desvio.borrow().as_ref().and_then(|f| f(&d));
            if let Some(destino) = destino
                && desviar(&args, &op, &destino, d.clone(), s4.clone())
            {
                return Ok(());
            }
            // SAFETY: propiedad del propio evento.
            unsafe { args.SetCancel(true)? };
            s4.borrow_mut().push_back(SucesoNav::Descarga(d.uri));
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

type Operacion = webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadOperation;
type ArgsDescarga =
    webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2DownloadStartingEventArgs;

/// Lo que dice de si misma una descarga.
fn leer_descarga(op: &Operacion, args: &ArgsDescarga) -> Descarga {
    let cadena = |f: &dyn Fn(*mut PWSTR) -> windows::core::Result<()>| {
        let mut p = PWSTR::null();
        if f(&mut p).is_ok() {
            take_pwstr(p)
        } else {
            String::new()
        }
    };
    let mut total = -1i64;
    // SAFETY: `op` y `args` viven durante el evento; cada cadena se escribe
    // en un puntero local y se libera con `take_pwstr`.
    unsafe {
        let _ = op.TotalBytesToReceive(&mut total);
        Descarga {
            uri: cadena(&|p| op.Uri(p)),
            tipo: cadena(&|p| op.MimeType(p)),
            disposicion: cadena(&|p| op.ContentDisposition(p)),
            sugerida: cadena(&|p| args.ResultFilePath(p)),
            bytes: u64::try_from(total).ok(),
        }
    }
}

/// La descarga, al fichero `destino` sin la barra de descargas; al acabar,
/// [`SucesoNav::Bajada`] (o, si se corta, [`SucesoNav::Descarga`]).
fn desviar(
    args: &ArgsDescarga,
    op: &Operacion,
    destino: &Path,
    d: Descarga,
    sucesos: Sucesos,
) -> bool {
    let ruta = CoTaskMemPWSTR::from(destino.to_string_lossy().as_ref());
    // SAFETY: `args` vive durante el evento; `ruta` durante la llamada y
    // WebView2 la copia.
    let puesto = unsafe {
        args.SetResultFilePath(*ruta.as_ref().as_pcwstr())
            .and_then(|()| args.SetHandled(true))
    };
    if let Err(e) = puesto {
        tracing::warn!(error = %e, "navegador: no se pudo desviar la descarga");
        return false;
    }
    let destino = destino.to_path_buf();
    let mut d = Some(d);
    let cambio = webview2_com::StateChangedEventHandler::create(Box::new(move |op, _| {
        let Some(op) = op else { return Ok(()) };
        let mut estado = COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
        // SAFETY: la operacion vive durante el evento; `estado` es local.
        unsafe { op.State(&mut estado)? };
        if estado == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
            return Ok(());
        }
        let Some(d) = d.take() else { return Ok(()) };
        if estado == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
            sucesos.borrow_mut().push_back(SucesoNav::Bajada {
                descarga: d,
                ruta: destino.clone(),
            });
        } else {
            let _ = std::fs::remove_file(&destino);
            sucesos.borrow_mut().push_back(SucesoNav::Descarga(d.uri));
        }
        Ok(())
    }));
    let mut token = 0i64;
    // SAFETY: la operacion la mantiene viva WebView2 mientras exista la
    // descarga; el manejador queda referenciado por ella.
    if let Err(e) = unsafe { op.add_StateChanged(&cambio, &mut token) } {
        tracing::warn!(error = %e, "navegador: sin el final de la descarga");
    }
    true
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
