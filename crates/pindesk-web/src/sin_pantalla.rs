//! **Un WebView2 sin pantalla para el asistente** (7-nov-2026, puerto de
//! `asistente/EnVivo.kt` y `asistente/PythonDelTelefono.kt` de Android
//! v0.180.0). Dos usos:
//!
//! - [`probar`]: **la prueba en vivo** de lo que crea el asistente. Abre la
//!   pagina a tamano de telefono, recoge lo que mande por
//!   `chrome.webview.postMessage` (el guion espia de errores que pasa quien
//!   llama) y le saca una foto JPEG con el protocolo de DevTools
//!   (`Emulation.setDeviceMetricsOverride` + `Page.captureScreenshot`: el
//!   tamano de un telefono aunque el controlador no este en pantalla) o, si
//!   no sale, con `CapturePreview`. Si tampoco, sigue sin foto: los errores
//!   valen igual.
//! - [`python`]: **la pagina de trabajo de Python** (Pyodide). Se queda viva
//!   en su hilo entre llamadas (Python ya cargado: la segunda vez va al
//!   momento) y se cierra sola tras un rato sin uso; si un programa se pasa
//!   del tope (un bucle sin fin), se tira entera.
//!
//! Las dos sirven su pagina **desde memoria** en un origen `https://` propio
//! (como `loadDataWithBaseURL("https://pindesk.local/")` en Android: hay
//! `localStorage`), no dejan navegar a otro sitio ni abrir ventanas, y no
//! ven el disco. Este crate no sabe de herramientas: la pagina, el guion y
//! el pedido los pone la app (`pindesk_artefactos`).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, ICoreWebView2, ICoreWebView2Controller,
    ICoreWebView2Environment,
};
use webview2_com::{
    AddScriptToExecuteOnDocumentCreatedCompletedHandler,
    CallDevToolsProtocolMethodCompletedHandler, CoTaskMemPWSTR, NavigationCompletedEventHandler,
    NavigationStartingEventHandler, NewWindowRequestedEventHandler, WebMessageReceivedEventHandler,
    WebResourceRequestedEventHandler, take_pwstr,
};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{HSTRING, PWSTR};

use crate::imprimir::bombear_hasta;
use crate::{ErrorWeb, VisorHtml, controlador_cerrado, entorno_y_controlador};

/// Lo que dio abrir una pagina: lo que mando y su foto.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Prueba {
    /// Lo que mando por `chrome.webview.postMessage`, en su orden.
    pub mensajes: Vec<String>,
    /// La foto (JPEG), si salio.
    pub captura: Option<Vec<u8>>,
}

/// Lo que se le pide a [`probar`].
#[derive(Debug, Clone)]
pub struct Pantalla {
    /// El tamano de la pantalla, en px de CSS.
    pub ancho: u32,
    pub alto: u32,
    /// Los px de la foto por cada px de CSS (2: como un telefono).
    pub escala: f64,
    /// Si se hace pasar por un telefono (`mobile` de DevTools).
    pub movil: bool,
    /// Cuanto se espera, ya cargada, antes de la foto.
    pub espera: Duration,
    /// Lo mas que se espera a que cargue.
    pub tope: Duration,
    /// La calidad JPEG de la foto (1-100).
    pub calidad: u8,
}

/// El origen de la prueba en vivo.
const ORIGEN_PRUEBA: &str = "https://pindesk-en-vivo.local/";
/// El de Python.
const ORIGEN_PYTHON: &str = "https://pindesk-python.local/";

// ---------------------------------------------------------------------------
// Las piezas

/// Un WebView2 oculto en una ventana de mensajes de este hilo. Al soltarlo
/// se cierra entero, en el orden que pide WebView2 (`imprimir`).
struct Oculto {
    hwnd: HWND,
    entorno: ICoreWebView2Environment,
    controlador: ICoreWebView2Controller,
    vista: ICoreWebView2,
}

impl Oculto {
    /// **Entre dos programas de Python** (9-nov-2026): sin ensenarse y con
    /// poca memoria ([`crate::pedir_memoria`]) mientras espera, y como
    /// siempre al volver a usarlo. Nadie lo ve, pero visible el navegador
    /// mantiene lo de pintar y no recorta lo suyo.
    fn en_reposo(&self, reposo: bool) {
        // SAFETY: el controlador es de este hilo y esta vivo.
        let _ = unsafe { self.controlador.SetIsVisible(!reposo) };
        crate::pedir_memoria(&self.controlador, reposo);
    }
}

impl Oculto {
    fn nuevo(ancho: i32, alto: i32) -> Result<Oculto, ErrorWeb> {
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
        };
        if !VisorHtml::hay_runtime() {
            return Err(ErrorWeb::SinRuntime);
        }
        // SAFETY: una ventana de mensajes de la clase de sistema «Static», de
        // este hilo; solo hace de padre del controlador oculto.
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                windows::core::w!("Static"),
                windows::core::w!("pindesk-sin-pantalla"),
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }
        .map_err(|e| ErrorWeb::Creacion(e.to_string()))?;
        let (entorno, controlador) = match entorno_y_controlador(hwnd) {
            Ok(x) => x,
            Err(e) => {
                // SAFETY: ventana nuestra, de este hilo.
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                return Err(e);
            }
        };
        // SAFETY: el controlador es de este hilo y esta vivo; la vista sale
        // de el.
        let vista = unsafe {
            let _ = controlador.SetBounds(RECT {
                left: 0,
                top: 0,
                right: ancho,
                bottom: alto,
            });
            let _ = controlador.SetIsVisible(true);
            controlador.CoreWebView2()
        };
        let vista = match vista {
            Ok(v) => v,
            Err(e) => {
                Oculto::cerrar_partes(hwnd, controlador, entorno);
                return Err(ErrorWeb::Creacion(e.to_string()));
            }
        };
        // Sin herramientas de desarrollo ni menus: nadie la ve.
        // SAFETY: ajustes de la vista viva de este hilo.
        unsafe {
            if let Ok(a) = vista.Settings() {
                let _ = a.SetAreDefaultContextMenusEnabled(false);
                let _ = a.SetIsStatusBarEnabled(false);
                let _ = a.SetAreHostObjectsAllowed(false);
            }
        }
        Ok(Oculto {
            hwnd,
            entorno,
            controlador,
            vista,
        })
    }

    fn cerrar_partes(
        hwnd: HWND,
        controlador: ICoreWebView2Controller,
        entorno: ICoreWebView2Environment,
    ) {
        use windows::Win32::UI::WindowsAndMessaging::DestroyWindow;
        // SAFETY: el controlador es de este hilo y sigue vivo; `Close` apaga
        // su parte del navegador.
        unsafe {
            let _ = controlador.Close();
        }
        drop(controlador);
        drop(entorno);
        controlador_cerrado();
        // SAFETY: ventana nuestra, de este hilo, ya sin hijos vivos.
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    }

    fn cerrar(self) {
        let Oculto {
            hwnd,
            entorno,
            controlador,
            vista,
        } = self;
        drop(vista);
        Oculto::cerrar_partes(hwnd, controlador, entorno);
    }

    /// **Sirve `pagina` desde memoria** en `origen` (lo demas que pida bajo
    /// el, 404) y no deja ir a otro sitio ni abrir ventanas. Lo que mande la
    /// pagina queda en la cola que devuelve.
    fn preparar(
        &self,
        origen: &'static str,
        pagina: Arc<Vec<u8>>,
    ) -> Result<Rc<RefCell<VecDeque<String>>>, ErrorWeb> {
        let error = |e: windows::core::Error| ErrorWeb::Creacion(e.to_string());
        servir_desde_memoria(&self.vista, &self.entorno, origen, pagina)?;
        let cola: Rc<RefCell<VecDeque<String>>> = Rc::default();
        let c = cola.clone();
        let mensajes = WebMessageReceivedEventHandler::create(Box::new(move |_v, args| {
            if let Some(args) = args {
                let mut m = PWSTR::null();
                // SAFETY: `args` vive durante el evento; la cadena se libera
                // con `take_pwstr`.
                if unsafe { args.TryGetWebMessageAsString(&mut m) }.is_ok() {
                    c.borrow_mut().push_back(take_pwstr(m));
                }
            }
            Ok(())
        }));
        let navegar = NavigationStartingEventHandler::create(Box::new(move |_v, args| {
            let Some(args) = args else { return Ok(()) };
            let mut uri = PWSTR::null();
            // SAFETY: `args` vive durante el evento; la cadena se libera abajo.
            unsafe { args.Uri(&mut uri)? };
            if !take_pwstr(uri).starts_with(origen) {
                // SAFETY: propiedad del propio evento.
                unsafe { args.SetCancel(true)? };
            }
            Ok(())
        }));
        let ventana = NewWindowRequestedEventHandler::create(Box::new(move |_v, args| {
            if let Some(args) = args {
                // SAFETY: propiedad del propio evento: no se abre nada.
                unsafe { args.SetHandled(true)? };
            }
            Ok(())
        }));
        let mut token = 0i64;
        // SAFETY: `token` es local; los manejadores quedan referenciados por
        // WebView2 mientras viva la vista.
        unsafe {
            self.vista
                .add_WebMessageReceived(&mensajes, &mut token)
                .map_err(error)?;
            self.vista
                .add_NavigationStarting(&navegar, &mut token)
                .map_err(error)?;
            self.vista
                .add_NewWindowRequested(&ventana, &mut token)
                .map_err(error)?;
        }
        Ok(cola)
    }

    /// Mete `guion` antes de que cargue cada documento.
    fn guion_al_crear(&self, guion: &str) -> Result<(), ErrorWeb> {
        let hecho = Rc::new(std::cell::Cell::new(false));
        let h = hecho.clone();
        let manejador = AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(
            move |_c, _id| {
                h.set(true);
                Ok(())
            },
        ));
        let guion = CoTaskMemPWSTR::from(guion);
        // SAFETY: `guion` vive durante la llamada y WebView2 la copia.
        unsafe {
            self.vista
                .AddScriptToExecuteOnDocumentCreated(*guion.as_ref().as_pcwstr(), &manejador)
        }
        .map_err(|e| ErrorWeb::Creacion(e.to_string()))?;
        // Hasta que este puesto: si no, la pagina podria cargar antes.
        bombear_hasta(&|| hecho.get(), Instant::now() + Duration::from_secs(10));
        Ok(())
    }

    /// Va a la pagina de `origen` y espera a que cargue (o al tope).
    fn cargar(&self, origen: &str, hasta: Instant) -> Result<(), ErrorWeb> {
        let error = |e: windows::core::Error| ErrorWeb::Navegacion(e.to_string());
        let cargada = Rc::new(std::cell::Cell::new(false));
        let c = cargada.clone();
        let manejador = NavigationCompletedEventHandler::create(Box::new(move |_v, _a| {
            c.set(true);
            Ok(())
        }));
        let mut token = 0i64;
        // SAFETY: `token` es local; la direccion se copia antes de volver.
        unsafe {
            self.vista
                .add_NavigationCompleted(&manejador, &mut token)
                .map_err(error)?;
            self.vista
                .Navigate(&HSTRING::from(format!("{origen}index.html")))
                .map_err(error)?;
        }
        let bien = bombear_hasta(&|| cargada.get(), hasta);
        // SAFETY: el mismo token que se registro arriba, en la vista viva.
        unsafe {
            let _ = self.vista.remove_NavigationCompleted(token);
        }
        if bien {
            Ok(())
        } else {
            Err(ErrorWeb::Navegacion(
                "la pagina no termino de cargar a tiempo".into(),
            ))
        }
    }

    /// Un metodo del protocolo de DevTools; su respuesta (JSON) o `None`.
    fn devtools(&self, metodo: &str, parametros: &str, hasta: Instant) -> Option<String> {
        let respuesta: Rc<RefCell<Option<Option<String>>>> = Rc::default();
        let r = respuesta.clone();
        let manejador =
            CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hecho, json| {
                *r.borrow_mut() = Some(hecho.is_ok().then_some(json));
                Ok(())
            }));
        let metodo = CoTaskMemPWSTR::from(metodo);
        let parametros = CoTaskMemPWSTR::from(parametros);
        // SAFETY: las cadenas viven durante la llamada y WebView2 las copia;
        // el manejador es un objeto COM propio que WebView2 retiene.
        let llamado = unsafe {
            self.vista.CallDevToolsProtocolMethod(
                *metodo.as_ref().as_pcwstr(),
                *parametros.as_ref().as_pcwstr(),
                &manejador,
            )
        };
        if llamado.is_err() {
            return None;
        }
        bombear_hasta(&|| respuesta.borrow().is_some(), hasta);
        respuesta.borrow_mut().take().flatten()
    }

    /// **La foto con `CapturePreview`** (JPEG, del tamano del controlador):
    /// el respaldo si DevTools no la dio.
    fn foto_de_la_vista(&self, hasta: Instant) -> Option<Vec<u8>> {
        use webview2_com::CapturePreviewCompletedHandler;
        use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG;
        use windows::Win32::System::Com::{STREAM_SEEK_END, STREAM_SEEK_SET};
        // SAFETY: un flujo en memoria nuevo, nuestro.
        let flujo = unsafe { SHCreateMemStream(None) }?;
        let estado: Rc<std::cell::Cell<u8>> = Rc::default();
        let e = estado.clone();
        let manejador = CapturePreviewCompletedHandler::create(Box::new(move |hecho| {
            e.set(if hecho.is_ok() { 1 } else { 2 });
            Ok(())
        }));
        // SAFETY: el flujo y el manejador son objetos COM nuestros que
        // WebView2 retiene hasta acabar.
        unsafe {
            self.vista
                .CapturePreview(
                    COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG,
                    &flujo,
                    &manejador,
                )
                .ok()?;
        }
        if !bombear_hasta(&|| estado.get() != 0, hasta) || estado.get() != 1 {
            return None;
        }
        let mut largo = 0u64;
        // SAFETY: llamadas sobre el flujo nuestro; `largo` es un u64 local y
        // `trozo` un buffer local del tamano que se le dice.
        unsafe {
            flujo.Seek(0, STREAM_SEEK_END, Some(&mut largo)).ok()?;
            flujo.Seek(0, STREAM_SEEK_SET, None).ok()?;
            let mut bytes = vec![0u8; usize::try_from(largo).ok()?];
            let mut leidos = 0u32;
            flujo
                .Read(
                    bytes.as_mut_ptr().cast(),
                    u32::try_from(bytes.len()).ok()?,
                    Some(&mut leidos),
                )
                .ok()
                .ok()?;
            bytes.truncate(leidos as usize);
            (!bytes.is_empty()).then_some(bytes)
        }
    }

    fn mandar(&self, texto: &str) -> Result<(), ErrorWeb> {
        let t = CoTaskMemPWSTR::from(texto);
        // SAFETY: `t` vive durante la llamada y WebView2 la copia.
        unsafe { self.vista.PostWebMessageAsString(*t.as_ref().as_pcwstr()) }
            .map_err(|e| ErrorWeb::Navegacion(e.to_string()))
    }
}

/// **Sirve `pagina` desde memoria** en `origen` (`origen` e
/// `origen` + `index.html`; lo demas que pida bajo el, 404). Sirve para
/// paginas de mas de 2 MB, que `NavigateToString` no admite (las fotos de
/// `juntar_en_pdf` van dentro, en `data:`).
pub(crate) fn servir_desde_memoria(
    vista: &ICoreWebView2,
    entorno: &ICoreWebView2Environment,
    origen: &'static str,
    pagina: Arc<Vec<u8>>,
) -> Result<(), ErrorWeb> {
    let error = |e: windows::core::Error| ErrorWeb::Creacion(e.to_string());
    let filtro = CoTaskMemPWSTR::from(format!("{origen}*").as_str());
    // SAFETY: `filtro` vive durante la llamada y WebView2 la copia.
    unsafe {
        vista.AddWebResourceRequestedFilter(
            *filtro.as_ref().as_pcwstr(),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        )
    }
    .map_err(error)?;
    let entorno = entorno.clone();
    let servir = WebResourceRequestedEventHandler::create(Box::new(move |_v, args| {
        let Some(args) = args else { return Ok(()) };
        let mut uri = PWSTR::null();
        // SAFETY: `args` lo da WebView2 durante el evento; la cadena se
        // libera con `take_pwstr`.
        unsafe { args.Request()?.Uri(&mut uri)? };
        let uri = take_pwstr(uri);
        let resto = uri.strip_prefix(origen).unwrap_or("x");
        let (codigo, motivo, bytes, cabeceras): (i32, &str, &[u8], &str) =
            if resto.is_empty() || resto == "index.html" {
                (
                    200,
                    "OK",
                    pagina.as_slice(),
                    "Content-Type: text/html; charset=utf-8\r\nCache-Control: no-store",
                )
            } else {
                (404, "Not Found", &[], "")
            };
        // SAFETY: `SHCreateMemStream` copia los bytes; las cadenas viven
        // durante la llamada y WebView2 las copia.
        unsafe {
            let flujo = SHCreateMemStream(Some(bytes));
            let motivo = CoTaskMemPWSTR::from(motivo);
            let cabeceras = CoTaskMemPWSTR::from(cabeceras);
            let respuesta = entorno.CreateWebResourceResponse(
                flujo.as_ref(),
                codigo,
                *motivo.as_ref().as_pcwstr(),
                *cabeceras.as_ref().as_pcwstr(),
            )?;
            args.SetResponse(&respuesta)?;
        }
        Ok(())
    }));
    let mut token = 0i64;
    // SAFETY: `token` es local; el manejador queda referenciado por WebView2
    // mientras viva la vista.
    unsafe { vista.add_WebResourceRequested(&servir, &mut token) }.map_err(error)?;
    Ok(())
}

/// COM de un solo hilo para el hilo que llama (que es nuevo y suyo).
fn com_del_hilo() {
    // SAFETY: COM en este hilo nuevo, que es suyo hasta que acaba.
    let _ = unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        )
    };
}

/// El `"data"` de una respuesta de `Page.captureScreenshot`.
pub fn datos_de_la_foto(json: &str) -> Option<Vec<u8>> {
    let i = json.find("\"data\"")?;
    let resto = &json[i + 6..];
    let inicio = resto.find('"')? + 1;
    let fin = resto[inicio..].find('"')? + inicio;
    crate::base64::descodificar(&resto[inicio..fin])
}

// ---------------------------------------------------------------------------
// La prueba en vivo

/// **Abre `html` a tamano de `pantalla`** con `guion` metido antes de que
/// cargue, espera, y devuelve lo que la pagina mando y su foto. Corre en un
/// hilo propio (WebView2 quiere su COM y su bucle de mensajes): se puede
/// llamar desde cualquiera. Bloquea unos segundos.
pub fn probar(html: &str, guion: &str, pantalla: Pantalla) -> Result<Prueba, ErrorWeb> {
    let pagina = Arc::new(html.as_bytes().to_vec());
    let guion = guion.to_string();
    let tope = pantalla.tope + pantalla.espera + Duration::from_secs(30);
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("webview2-en-vivo".into())
        .spawn(move || {
            com_del_hilo();
            let _ = tx.send(probar_en_este_hilo(pagina, &guion, &pantalla));
        })
        .map_err(|e| ErrorWeb::Creacion(e.to_string()))?;
    rx.recv_timeout(tope)
        .map_err(|_| ErrorWeb::Navegacion("la prueba en vivo tardo demasiado".into()))?
}

fn probar_en_este_hilo(
    pagina: Arc<Vec<u8>>,
    guion: &str,
    p: &Pantalla,
) -> Result<Prueba, ErrorWeb> {
    let oculto = Oculto::nuevo(p.ancho as i32, p.alto as i32)?;
    let hecho = (|| {
        let cola = oculto.preparar(ORIGEN_PRUEBA, pagina)?;
        if !guion.trim().is_empty() {
            oculto.guion_al_crear(guion)?;
        }
        let corto = || Instant::now() + Duration::from_secs(10);
        // El tamano de un telefono, antes de cargar: la pagina se maqueta ya
        // con ese ancho.
        let _ = oculto.devtools(
            "Emulation.setDeviceMetricsOverride",
            &format!(
                "{{\"width\":{},\"height\":{},\"deviceScaleFactor\":{},\"mobile\":{}}}",
                p.ancho, p.alto, p.escala, p.movil
            ),
            corto(),
        );
        oculto.cargar(ORIGEN_PRUEBA, Instant::now() + p.tope)?;
        let hasta = Instant::now() + p.espera;
        bombear_hasta(
            &|| Instant::now() >= hasta,
            hasta + Duration::from_millis(50),
        );
        let captura = oculto
            .devtools(
                "Page.captureScreenshot",
                &format!(
                    "{{\"format\":\"jpeg\",\"quality\":{},\"captureBeyondViewport\":false}}",
                    p.calidad.clamp(1, 100)
                ),
                corto(),
            )
            .and_then(|j| datos_de_la_foto(&j))
            .filter(|b| !b.is_empty())
            // Si DevTools no la dio, la de la vista (del tamano del controlador).
            .or_else(|| oculto.foto_de_la_vista(corto()));
        if captura.is_none() {
            tracing::info!("en vivo: la pagina abrio pero no salio su foto");
        }
        let mensajes = cola.borrow_mut().drain(..).collect();
        Ok(Prueba { mensajes, captura })
    })();
    oculto.cerrar();
    hecho
}

// ---------------------------------------------------------------------------
// Python

/// Un programa para el hilo de Python.
struct Encargo {
    pagina: Arc<Vec<u8>>,
    pedido: String,
    tope: Duration,
    vivo: Duration,
    responder: Sender<Result<String, ErrorWeb>>,
}

/// El buzon del hilo de Python, si esta vivo.
static PYTHON: Mutex<Option<Sender<Encargo>>> = Mutex::new(None);

/// **Corre un pedido en la pagina de Python** (`pagina`, que contesta por
/// `chrome.webview.postMessage`): se lo manda con `PostWebMessageAsString` y
/// devuelve lo primero que conteste. El navegador se queda vivo `vivo` sin
/// uso (y entre tanto, oculto y con poca memoria: `Oculto::en_reposo`); si no contesta en `tope` (un bucle sin fin, o sin internet para
/// bajar Python), se tira entero y la proxima vez se arranca de nuevo.
/// Bloquea hasta acabar. Los pedidos de dos chats van uno detras de otro.
pub fn python(
    pagina: &str,
    pedido: String,
    tope: Duration,
    vivo: Duration,
) -> Result<String, ErrorWeb> {
    let (tx, rx) = mpsc::channel();
    let encargo = Encargo {
        pagina: Arc::new(pagina.as_bytes().to_vec()),
        pedido,
        tope,
        vivo,
        responder: tx,
    };
    {
        let mut buzon = PYTHON.lock().unwrap_or_else(|e| e.into_inner());
        // Al hilo vivo; si no hay (o se iba justo), a uno nuevo.
        let pendiente = match buzon.as_ref() {
            Some(b) => match b.send(encargo) {
                Ok(()) => None,
                Err(mpsc::SendError(e)) => Some(e),
            },
            None => Some(encargo),
        };
        if let Some(e) = pendiente {
            let (tx, rx) = mpsc::channel::<Encargo>();
            let _ = tx.send(e);
            *buzon = Some(tx);
            std::thread::Builder::new()
                .name("webview2-python".into())
                .spawn(move || hilo_de_python(rx))
                .map_err(|e| ErrorWeb::Creacion(e.to_string()))?;
        }
    }
    rx.recv_timeout(tope + Duration::from_secs(90))
        .map_err(|_| ErrorWeb::Navegacion("Python no contesto".into()))?
}

/// La pagina de Python ya cargada, con su cola de mensajes.
struct Viva {
    oculto: Oculto,
    cola: Rc<RefCell<VecDeque<String>>>,
}

fn hilo_de_python(rx: Receiver<Encargo>) {
    com_del_hilo();
    let mut viva: Option<Viva> = None;
    let mut vivo = Duration::from_secs(120);
    let mut ultimo = Instant::now();
    loop {
        match rx.try_recv() {
            Ok(e) => {
                vivo = e.vivo;
                let (r, sigue) = hacer_encargo(&mut viva, &e);
                if !sigue && let Some(v) = viva.take() {
                    v.oculto.cerrar();
                }
                let _ = e.responder.send(r);
                ultimo = Instant::now();
            }
            Err(mpsc::TryRecvError::Disconnected) => break,
            Err(mpsc::TryRecvError::Empty) => {
                if ultimo.elapsed() >= vivo {
                    // Se va solo si nadie mando nada mientras tanto (con el
                    // buzon cerrado, el siguiente arranca otro hilo).
                    let mut buzon = PYTHON.lock().unwrap_or_else(|e| e.into_inner());
                    match rx.try_recv() {
                        Ok(e) => {
                            drop(buzon);
                            vivo = e.vivo;
                            let (r, sigue) = hacer_encargo(&mut viva, &e);
                            if !sigue && let Some(v) = viva.take() {
                                v.oculto.cerrar();
                            }
                            let _ = e.responder.send(r);
                            ultimo = Instant::now();
                            continue;
                        }
                        _ => {
                            *buzon = None;
                            break;
                        }
                    }
                }
                // Mientras espera, el navegador sigue atendido.
                let hasta = Instant::now() + Duration::from_millis(40);
                bombear_hasta(
                    &|| Instant::now() >= hasta,
                    hasta + Duration::from_millis(5),
                );
            }
        }
    }
    if let Some(v) = viva.take() {
        v.oculto.cerrar();
    }
}

/// Hace un encargo. Devuelve su respuesta y si la pagina sigue sirviendo
/// (si no contesto a tiempo, no: se tira).
fn hacer_encargo(viva: &mut Option<Viva>, e: &Encargo) -> (Result<String, ErrorWeb>, bool) {
    let hasta = Instant::now() + e.tope;
    if viva.is_none() {
        let abierta = (|| {
            let oculto = Oculto::nuevo(800, 600)?;
            let cola = match oculto.preparar(ORIGEN_PYTHON, e.pagina.clone()) {
                Ok(c) => c,
                Err(err) => {
                    oculto.cerrar();
                    return Err(err);
                }
            };
            if let Err(err) = oculto.cargar(ORIGEN_PYTHON, hasta) {
                oculto.cerrar();
                return Err(err);
            }
            Ok(Viva { oculto, cola })
        })();
        match abierta {
            Ok(v) => *viva = Some(v),
            Err(err) => return (Err(err), true),
        }
    }
    let Some(v) = viva.as_ref() else {
        return (
            Err(ErrorWeb::Creacion("sin pagina de Python".into())),
            false,
        );
    };
    v.oculto.en_reposo(false);
    v.cola.borrow_mut().clear();
    if let Err(err) = v.oculto.mandar(&e.pedido) {
        return (Err(err), false);
    }
    if bombear_hasta(&|| !v.cola.borrow().is_empty(), hasta) {
        let r = v.cola.borrow_mut().pop_front().unwrap_or_default();
        // Hasta el siguiente, oculto y con poca memoria.
        v.oculto.en_reposo(true);
        (Ok(r), true)
    } else {
        (
            Err(ErrorWeb::Navegacion("Python no acabo a tiempo".into())),
            false,
        )
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_foto_sale_del_json_de_devtools() {
        assert_eq!(datos_de_la_foto(r#"{"data":"AQID"}"#), Some(vec![1, 2, 3]));
        assert_eq!(
            datos_de_la_foto(r#"{ "data" : "AQID" }"#),
            Some(vec![1, 2, 3])
        );
        assert_eq!(datos_de_la_foto("{}"), None);
    }
}
