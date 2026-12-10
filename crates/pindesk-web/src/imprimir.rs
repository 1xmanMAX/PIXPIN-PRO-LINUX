//! **HTML → PDF con el motor del navegador** (7-nov-2026, `crear_pdf` del
//! asistente; en Android, un `WebView` sin pantalla y su
//! `PrintDocumentAdapter`). Aqui, un WebView2 oculto en una ventana de
//! mensajes carga el documento y `ICoreWebView2_7::PrintToPdf` lo escribe:
//! «Guardar como PDF» sin el dialogo, con el CSS de impresion de la pagina
//! (`@page`, `page-break-before`).
//!
//! Corre en un hilo propio con su COM de un solo hilo y su bucle de mensajes
//! (WebView2 los necesita), asi que se puede llamar desde cualquier hilo,
//! tambien el del turno del asistente. Bloquea hasta acabar o hasta el tope.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PRINT_ORIENTATION_LANDSCAPE, COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT,
    ICoreWebView2_7, ICoreWebView2Environment6,
};
use webview2_com::{CoTaskMemPWSTR, NavigationCompletedEventHandler, PrintToPdfCompletedHandler};
use windows::Win32::Foundation::RECT;
use windows::core::{HSTRING, Interface};

use crate::{ErrorWeb, VisorHtml, controlador_cerrado, entorno_y_controlador};

/// El papel: ancho y alto en pulgadas, de pie.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hoja {
    pub ancho: f64,
    pub alto: f64,
    pub horizontal: bool,
}

/// Cuanto se espera, despues de cargar, a fuentes, imagenes y el JS que
/// pinte algo al empezar (lo de Android: 700 ms).
const RESPIRO: Duration = Duration::from_millis(700);

/// Lo mas grande que se pasa con `NavigateToString` (su tope es de 2 MB);
/// lo de mas (las fotos de `juntar_en_pdf`, dentro en `data:`) se sirve
/// desde memoria ([`crate::sin_pantalla`]).
const MAX_EN_CADENA: usize = 1_500_000;

/// De donde se sirve un documento grande.
const ORIGEN_GRANDE: &str = "https://pindesk-imprimir.local/";

/// **Escribe `html` como PDF en `destino`.** `tope`: lo mas que se espera
/// entre cargar e imprimir (una imagen o una fuente que no llega).
pub fn html_a_pdf(html: &str, destino: &Path, hoja: Hoja, tope: Duration) -> Result<(), ErrorWeb> {
    let html = html.to_string();
    let destino = destino.to_path_buf();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("webview2-pdf".into())
        .spawn(move || {
            let _ = tx.send(en_este_hilo(&html, &destino, hoja, tope));
        })
        .map_err(|e| ErrorWeb::Creacion(e.to_string()))?;
    // Un poco mas que el tope del hilo: arrancar el navegador tambien cuenta.
    rx.recv_timeout(tope + Duration::from_secs(30))
        .map_err(|_| ErrorWeb::Navegacion("el PDF tardo demasiado".into()))?
}

/// Atiende los mensajes de este hilo hasta que `listo` o se acabe el tiempo.
pub(crate) fn bombear_hasta(listo: &dyn Fn() -> bool, hasta: Instant) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, MSG, PM_REMOVE, PeekMessageW, TranslateMessage,
    };
    let mut msg = MSG::default();
    while !listo() {
        if Instant::now() >= hasta {
            return false;
        }
        // SAFETY: la cola de mensajes de este hilo; solo se despacha lo que
        // hay.
        let hubo = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool();
        if hubo {
            // SAFETY: el mensaje recien sacado de la cola de este hilo.
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        } else {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    true
}

fn en_este_hilo(html: &str, destino: &Path, hoja: Hoja, tope: Duration) -> Result<(), ErrorWeb> {
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
    };
    // SAFETY: COM en este hilo nuevo, que es suyo hasta que acaba.
    let _com = unsafe {
        windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        )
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
            windows::core::w!("pindesk-pdf"),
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
    let hecho = imprimir(&entorno, &controlador, html, destino, hoja, tope);
    // SAFETY: el controlador es de este hilo y sigue vivo; `Close` apaga su
    // parte del navegador.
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
    hecho
}

fn imprimir(
    entorno: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment,
    controlador: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Controller,
    html: &str,
    destino: &Path,
    hoja: Hoja,
    tope: Duration,
) -> Result<(), ErrorWeb> {
    let error = |e: windows::core::Error| ErrorWeb::Navegacion(e.to_string());
    // SAFETY: el controlador es de este hilo y vive mientras dura esto; la
    // vista sale de el.
    let vista = unsafe { controlador.CoreWebView2() }.map_err(error)?;
    // Un ancho de hoja de verdad (96 ppp), por si la pagina mide algo al
    // cargar; el PDF lo decide el papel.
    let ancho = (hoja.ancho * 96.0) as i32;
    let alto = (hoja.alto * 96.0) as i32;
    // SAFETY: llamadas sobre el controlador vivo de este hilo.
    unsafe {
        let _ = controlador.SetBounds(RECT {
            left: 0,
            top: 0,
            right: ancho,
            bottom: alto,
        });
    }
    let cargada = Arc::new(AtomicBool::new(false));
    let manejador = NavigationCompletedEventHandler::create(Box::new({
        let cargada = cargada.clone();
        move |_v, _a| {
            cargada.store(true, Ordering::Release);
            Ok(())
        }
    }));
    let mut token = 0i64;
    // SAFETY: `token` es un i64 local; WebView2 guarda el manejador. La
    // cadena se copia antes de volver.
    unsafe {
        vista
            .add_NavigationCompleted(&manejador, &mut token)
            .map_err(error)?;
        if html.len() <= MAX_EN_CADENA {
            vista
                .NavigateToString(&HSTRING::from(html))
                .map_err(error)?;
        } else {
            crate::sin_pantalla::servir_desde_memoria(
                &vista,
                entorno,
                ORIGEN_GRANDE,
                Arc::new(html.as_bytes().to_vec()),
            )?;
            vista
                .Navigate(&HSTRING::from(format!("{ORIGEN_GRANDE}index.html")))
                .map_err(error)?;
        }
    }
    let hasta = Instant::now() + tope;
    if !bombear_hasta(&|| cargada.load(Ordering::Acquire), hasta) {
        return Err(ErrorWeb::Navegacion(
            "la pagina no termino de cargar (¿una imagen o una fuente que no llega?)".into(),
        ));
    }
    let respiro = Instant::now() + RESPIRO;
    bombear_hasta(
        &|| Instant::now() >= respiro,
        respiro + Duration::from_millis(50),
    );

    let entorno6 = entorno.cast::<ICoreWebView2Environment6>().map_err(|_| {
        ErrorWeb::Creacion("el WebView2 de este equipo es viejo para hacer PDF".into())
    })?;
    let vista7 = vista.cast::<ICoreWebView2_7>().map_err(|_| {
        ErrorWeb::Creacion("el WebView2 de este equipo es viejo para hacer PDF".into())
    })?;
    // SAFETY: el entorno vive; los ajustes son un objeto nuevo de este hilo.
    let ajustes = unsafe { entorno6.CreatePrintSettings() }.map_err(error)?;
    // SAFETY: llamadas sobre los ajustes recien creados.
    unsafe {
        ajustes
            .SetOrientation(if hoja.horizontal {
                COREWEBVIEW2_PRINT_ORIENTATION_LANDSCAPE
            } else {
                COREWEBVIEW2_PRINT_ORIENTATION_PORTRAIT
            })
            .map_err(error)?;
        ajustes.SetPageWidth(hoja.ancho).map_err(error)?;
        ajustes.SetPageHeight(hoja.alto).map_err(error)?;
        // Sin margenes propios: los pone el `@page` de la pagina, como en
        // Android (`Margins.NO_MARGINS`).
        ajustes.SetMarginTop(0.0).map_err(error)?;
        ajustes.SetMarginBottom(0.0).map_err(error)?;
        ajustes.SetMarginLeft(0.0).map_err(error)?;
        ajustes.SetMarginRight(0.0).map_err(error)?;
        ajustes.SetShouldPrintBackgrounds(true).map_err(error)?;
        ajustes
            .SetShouldPrintHeaderAndFooter(false)
            .map_err(error)?;
    }
    // 0: esperando; 1: bien; 2: mal.
    let estado = Arc::new(AtomicU8::new(0));
    let al_acabar = PrintToPdfCompletedHandler::create(Box::new({
        let estado = estado.clone();
        move |codigo, bien| {
            let ok = codigo.is_ok() && bien;
            estado.store(if ok { 1 } else { 2 }, Ordering::Release);
            Ok(())
        }
    }));
    let ruta = CoTaskMemPWSTR::from(destino.to_string_lossy().as_ref());
    // SAFETY: `ruta` vive hasta el final de esta funcion y WebView2 copia la
    // cadena antes de volver; los ajustes y el manejador son nuestros.
    unsafe {
        vista7
            .PrintToPdf(*ruta.as_ref().as_pcwstr(), &ajustes, &al_acabar)
            .map_err(error)?;
    }
    let hasta = Instant::now() + tope;
    if !bombear_hasta(&|| estado.load(Ordering::Acquire) != 0, hasta) {
        return Err(ErrorWeb::Navegacion("el PDF tardo demasiado".into()));
    }
    // SAFETY: el mismo token que se registro arriba, en la vista viva.
    unsafe {
        let _ = vista.remove_NavigationCompleted(token);
    }
    let escrito = std::fs::metadata(destino).is_ok_and(|m| m.len() > 0);
    if estado.load(Ordering::Acquire) == 1 && escrito {
        Ok(())
    } else {
        Err(ErrorWeb::Navegacion(
            "el navegador no pudo pasar el HTML a PDF".into(),
        ))
    }
}

/// Un nombre de fichero temporal para el PDF a medias.
pub fn temporal() -> PathBuf {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    std::env::temp_dir().join(format!("pindesk-pdf-{}-{n}.pdf", std::process::id()))
}
