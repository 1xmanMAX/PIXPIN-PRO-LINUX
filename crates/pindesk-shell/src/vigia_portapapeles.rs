//! **El vigia del portapapeles** (13-dic-2026, la bandeja en todo Windows:
//! «toda captura de pantalla y cosas que copie al clipboard se muestre
//! ahi»).
//!
//! Un hilo propio con una ventana solo-mensajes (`HWND_MESSAGE`) apuntada
//! con `AddClipboardFormatListener`: Windows le manda `WM_CLIPBOARDUPDATE`
//! cada vez que alguien copia algo. Aqui solo se avisa (con el numero de
//! secuencia del portapapeles, para no avisar dos veces del mismo cambio);
//! leer lo copiado, mirar su privacidad y guardarlo es de quien escucha
//! (`pindesk_codec::portapapeles::leer_para_la_bandeja` y la bandeja), en
//! este mismo hilo o en el suyo: nunca en el principal.
//!
//! Una vez por proceso: llamar otra vez a [`escuchar`] solo cambia a quien
//! se avisa.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, GetClipboardSequenceNumber, RemoveClipboardFormatListener,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG,
    RegisterClassW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLIPBOARDUPDATE, WNDCLASSW,
};
use windows::core::w;

type Aviso = Box<dyn Fn(u32) + Send + 'static>;

static QUIEN: Mutex<Option<Aviso>> = Mutex::new(None);
static LANZADO: AtomicBool = AtomicBool::new(false);
static ULTIMA: Mutex<u32> = Mutex::new(0);

/// **Avisa a `al_copiar`** (con el numero de secuencia del portapapeles)
/// cada vez que alguien copia algo, desde el hilo del vigia. `false` si no
/// se pudo lanzar el hilo.
pub fn escuchar(al_copiar: impl Fn(u32) + Send + 'static) -> bool {
    *QUIEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(al_copiar));
    if LANZADO.swap(true, Ordering::SeqCst) {
        return true;
    }
    let lanzado = std::thread::Builder::new()
        .name("vigia-portapapeles".into())
        .spawn(|| {
            if let Err(err) = vigilar() {
                tracing::warn!(?err, "el vigia del portapapeles no arranco");
                LANZADO.store(false, Ordering::SeqCst);
            }
        });
    if lanzado.is_err() {
        LANZADO.store(false, Ordering::SeqCst);
        return false;
    }
    true
}

/// Deja de avisar (el hilo sigue dormido, sin coste).
pub fn callar() {
    *QUIEN.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn vigilar() -> windows::core::Result<()> {
    // SAFETY: modulo propio; la clase apunta a un procedimiento estatico y a
    // un nombre estatico. Registrarla dos veces falla sin efecto, y
    // CreateWindowExW informa del fallo real si lo hubiera.
    let hwnd = unsafe {
        let instancia = GetModuleHandleW(None)?;
        let clase = WNDCLASSW {
            lpfnWndProc: Some(procedimiento),
            hInstance: instancia.into(),
            lpszClassName: w!("PinDeskVigiaPortapapeles"),
            ..Default::default()
        };
        let _ = RegisterClassW(&clase);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("PinDeskVigiaPortapapeles"),
            w!(""),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instancia.into()),
            None,
        )?
    };
    // SAFETY: la ventana es de este hilo y vive mientras el; se quita la
    // escucha al salir del bucle.
    unsafe {
        AddClipboardFormatListener(hwnd)?;
        *ULTIMA.lock().unwrap_or_else(|e| e.into_inner()) = GetClipboardSequenceNumber();
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }
        let _ = RemoveClipboardFormatListener(hwnd);
    }
    Ok(())
}

extern "system" fn procedimiento(
    hwnd: HWND,
    mensaje: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if mensaje == WM_CLIPBOARDUPDATE {
        // SAFETY: sin argumentos; solo lee un contador de la sesion.
        let n = unsafe { GetClipboardSequenceNumber() };
        let nuevo = {
            let mut u = ULTIMA.lock().unwrap_or_else(|e| e.into_inner());
            let nuevo = *u != n;
            *u = n;
            nuevo
        };
        if nuevo && let Some(f) = QUIEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            f(n);
        }
        return LRESULT(0);
    }
    // SAFETY: lo de siempre con los mismos argumentos que paso Windows.
    unsafe { DefWindowProcW(hwnd, mensaje, wparam, lparam) }
}
