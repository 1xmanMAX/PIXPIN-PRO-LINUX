//! **El dialogo de la contrasena de un archivo, de reserva** («Este archivo
//! tiene contrasena»), con los controles de siempre de Windows. Puerto de
//! `conclave/PuertaConClave.kt` de Android 0.210.
//!
//! Desde el 15-nov-2026 el que se ve es el pintado de la app
//! (`apps/pindesk/src/pedir_clave.rs`, con Direct2D); este queda para cuando
//! no hay con que pintar (sin GPU ni WARP), con lo mismo y el mismo
//! [`Intento`].
//!
//! Lleva el nombre del archivo, la caja de la contrasena (tapada, con
//! «Mostrar la contrasena» para verla), «Recordar en este dispositivo»
//! (apagado), Abrir y Cancelar. Con una contrasena mala **no se cierra**:
//! dice que no es la buena, vacia la caja y deja probar otra vez. Mientras se
//! prueba dice «Abriendo…» y no deja tocar nada.
//!
//! Corre en el hilo que lo llama, con su propio bucle de mensajes, y vuelve
//! cuando se abre o se cancela: lo llama el hilo de un visor antes de abrir
//! su ventana. La contrasena no pasa por `tracing` ni se guarda aqui: va a
//! `probar` y se borra del bufer en cuanto vuelve.

use std::cell::Cell;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, CreateFontW, DEFAULT_CHARSET, DeleteObject,
    FF_DONTCARE, FW_NORMAL, FW_SEMIBOLD, GetDC, GetDeviceCaps, GetStockObject, HBRUSH, HDC,
    HGDIOBJ, LOGPIXELSY, OUT_DEFAULT_PRECIS, ReleaseDC, SetBkMode, SetTextColor, TRANSPARENT,
    UpdateWindow, WHITE_BRUSH,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, CreateWindowExW,
    DefWindowProcW, DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL, ES_PASSWORD, GetMessageW,
    GetSystemMetrics, GetWindowTextLengthW, GetWindowTextW, HMENU, IDCANCEL, IDOK,
    IsDialogMessageW, MSG, PostQuitMessage, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW,
    SendMessageW, SetForegroundWindow, SetWindowTextW, ShowWindow, TranslateMessage,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_CTLCOLORSTATIC, WM_DESTROY, WM_SETFONT,
    WNDCLASSW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME, WS_EX_TOPMOST, WS_SYSMENU,
    WS_TABSTOP, WS_VISIBLE,
};
use windows::core::{PCWSTR, w};

/// Los textos del dialogo, ya traducidos (este crate no tiene catalogo).
#[derive(Debug, Clone)]
pub struct Pedido {
    /// «Este archivo tiene contrasena» (titulo de la ventana y cabecera).
    pub titulo: String,
    /// El nombre del archivo.
    pub nombre: String,
    pub contrasena: String,
    pub mostrar: String,
    pub recordar: String,
    pub abrir: String,
    pub cancelar: String,
    /// «La contrasena no es correcta. Prueba otra vez.»
    pub mala: String,
    pub abriendo: String,
}

/// Lo que dice quien prueba la contrasena.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intento {
    /// Era la buena: se cierra y [`pedir`] devuelve `true`.
    Abierto,
    /// No era: se dice y se deja probar otra.
    Mala,
    /// No se puede abrir (ya se dijo por que): se cierra con `false`.
    Fin,
}

const ID_EDIT: i32 = 100;
const ID_MOSTRAR: i32 = 101;
const ID_RECORDAR: i32 = 102;
const ID_ESTADO: i32 = 103;
/// `SS_LEFT`: un texto fijo, a la izquierda.
const SS_LEFT: u32 = 0;
/// `EM_SETPASSWORDCHAR`.
const EM_SETPASSWORDCHAR: u32 = 0x00CC;
/// `BM_GETCHECK` y `BST_CHECKED`.
const BM_GETCHECK: u32 = 0x00F0;
const BST_CHECKED: isize = 1;
/// El punto con que se tapa: `●`.
const PUNTO: usize = 0x25CF;

thread_local! {
    /// Se pulso Abrir (o Intro): el bucle prueba la contrasena.
    static PULSADO: Cell<bool> = const { Cell::new(false) };
    /// Los controles: caja, mostrar, recordar, estado, abrir y cancelar.
    static HIJOS: Cell<[isize; 6]> = const { Cell::new([0; 6]) };
    /// El estado esta diciendo que la contrasena era mala (en rojo).
    static EN_ROJO: Cell<bool> = const { Cell::new(false) };
}

fn hijo(i: usize) -> HWND {
    HWND(HIJOS.with(|c| c.get())[i] as *mut _)
}

fn ancho(v: &str) -> Vec<u16> {
    v.encode_utf16().chain(std::iter::once(0)).collect()
}

fn dpi() -> i32 {
    // SAFETY: el DC de la pantalla se pide y se devuelve en el acto.
    unsafe {
        let dc = GetDC(None);
        let v = GetDeviceCaps(Some(dc), LOGPIXELSY);
        ReleaseDC(None, dc);
        v.max(96)
    }
}

/// **Pide la contrasena** y la prueba con `probar(contrasena, recordar)`
/// hasta que abra o se cancele. `true` si se abrio.
pub fn pedir(p: &Pedido, probar: &mut dyn FnMut(&str, bool) -> Intento) -> bool {
    PULSADO.with(|c| c.set(false));
    EN_ROJO.with(|c| c.set(false));
    let mut abierto = false;
    // SAFETY: todo lo que se crea aqui es de este hilo y muere con su
    // bucle: la clase (registrada una vez; repetir el registro falla sin
    // dano), la ventana y sus hijos, y las fuentes, que se borran al final.
    unsafe {
        let Ok(instancia) = GetModuleHandleW(None) else {
            return false;
        };
        let clase = WNDCLASSW {
            lpfnWndProc: Some(procedimiento),
            hInstance: instancia.into(),
            lpszClassName: w!("PinDeskPedirClave"),
            hbrBackground: HBRUSH(GetStockObject(WHITE_BRUSH).0),
            ..Default::default()
        };
        RegisterClassW(&clase);
        let dpi = dpi();
        let e = |v: i32| v * dpi / 96;
        let estilo = WS_CAPTION | WS_SYSMENU;
        let estilo_ex = WS_EX_TOPMOST | WS_EX_DLGMODALFRAME;
        let (cw, ch) = (e(440), e(250));
        let mut r = RECT {
            left: 0,
            top: 0,
            right: cw,
            bottom: ch,
        };
        let _ = AdjustWindowRectEx(&mut r, estilo, false, estilo_ex);
        let (vw, vh) = (r.right - r.left, r.bottom - r.top);
        let x = (GetSystemMetrics(SM_CXSCREEN) - vw).max(0) / 2;
        let y = (GetSystemMetrics(SM_CYSCREEN) - vh).max(0) / 3;
        let titulo = ancho(&p.titulo);
        let Ok(ventana) = CreateWindowExW(
            estilo_ex,
            w!("PinDeskPedirClave"),
            PCWSTR(titulo.as_ptr()),
            estilo,
            x,
            y,
            vw,
            vh,
            None,
            None,
            Some(instancia.into()),
            None,
        ) else {
            return false;
        };
        let fuente = |peso: i32| {
            CreateFontW(
                -e(15),
                0,
                0,
                0,
                peso,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                FF_DONTCARE.0 as u32,
                w!("Segoe UI"),
            )
        };
        let normal = fuente(FW_NORMAL.0 as i32);
        let gruesa = fuente(FW_SEMIBOLD.0 as i32);
        let control =
            |clase: PCWSTR, texto: &str, estilo: u32, id: i32, caja: (i32, i32, i32, i32)| {
                let t = ancho(texto);
                CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    clase,
                    PCWSTR(t.as_ptr()),
                    WS_CHILD | WS_VISIBLE | WINDOW_STYLE(estilo),
                    e(caja.0),
                    e(caja.1),
                    e(caja.2),
                    e(caja.3),
                    Some(ventana),
                    Some(HMENU(id as isize as *mut _)),
                    Some(instancia.into()),
                    None,
                )
                .ok()
            };
        let m = 18;
        let lleno = 440 - 2 * m;
        let nombre = control(w!("STATIC"), &p.nombre, SS_LEFT, -1, (m, 14, lleno, 40));
        let rotulo = control(w!("STATIC"), &p.contrasena, SS_LEFT, -1, (m, 58, lleno, 20));
        let edit = control(
            w!("EDIT"),
            "",
            WS_BORDER.0 | WS_TABSTOP.0 | (ES_PASSWORD | ES_AUTOHSCROLL) as u32,
            ID_EDIT,
            (m, 80, lleno, 28),
        );
        let mostrar = control(
            w!("BUTTON"),
            &p.mostrar,
            WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
            ID_MOSTRAR,
            (m, 116, lleno, 24),
        );
        let recordar = control(
            w!("BUTTON"),
            &p.recordar,
            WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32,
            ID_RECORDAR,
            (m, 142, lleno, 24),
        );
        let estado = control(w!("STATIC"), "", SS_LEFT, ID_ESTADO, (m, 170, lleno, 36));
        let (bw, bh, by) = (110, 32, 208);
        let abrir = control(
            w!("BUTTON"),
            &p.abrir,
            WS_TABSTOP.0 | BS_DEFPUSHBUTTON as u32,
            IDOK.0,
            (440 - m - 2 * bw - 10, by, bw, bh),
        );
        let cancelar = control(
            w!("BUTTON"),
            &p.cancelar,
            WS_TABSTOP.0 | BS_PUSHBUTTON as u32,
            IDCANCEL.0,
            (440 - m - bw, by, bw, bh),
        );
        for (h, f) in [
            (nombre, gruesa),
            (rotulo, normal),
            (edit, normal),
            (mostrar, normal),
            (recordar, normal),
            (estado, normal),
            (abrir, normal),
            (cancelar, normal),
        ] {
            if let Some(h) = h {
                SendMessageW(h, WM_SETFONT, Some(WPARAM(f.0 as usize)), Some(LPARAM(1)));
            }
        }
        let id = |h: Option<HWND>| h.map(|h| h.0 as isize).unwrap_or(0);
        HIJOS.with(|c| {
            c.set([
                id(edit),
                id(mostrar),
                id(recordar),
                id(estado),
                id(abrir),
                id(cancelar),
            ])
        });
        if let Some(edit) = edit {
            SendMessageW(edit, EM_SETPASSWORDCHAR, Some(WPARAM(PUNTO)), None);
        }
        let _ = ShowWindow(ventana, SW_SHOW);
        let _ = SetForegroundWindow(ventana);
        if let Some(edit) = edit {
            let _ = SetFocus(Some(edit));
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if !IsDialogMessageW(ventana, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if !PULSADO.with(|c| c.replace(false)) {
                continue;
            }
            let Some(edit) = edit else {
                continue;
            };
            let largo = GetWindowTextLengthW(edit).max(0) as usize;
            if largo == 0 {
                continue;
            }
            let mut buf = vec![0u16; largo + 1];
            let n = GetWindowTextW(edit, &mut buf).max(0) as usize;
            let clave = String::from_utf16_lossy(&buf[..n]);
            buf.fill(0);
            let marcado = |h: Option<HWND>| {
                h.is_some_and(|h| SendMessageW(h, BM_GETCHECK, None, None).0 == BST_CHECKED)
            };
            let recordar_si = marcado(recordar);
            decir(estado, &p.abriendo, false);
            activar(&[Some(edit), mostrar, recordar, abrir, cancelar], false);
            let _ = UpdateWindow(ventana);
            let r = probar(&clave, recordar_si);
            // La contrasena fuera de la memoria en cuanto se probo.
            let mut bytes = clave.into_bytes();
            bytes.fill(0);
            match r {
                Intento::Abierto => {
                    abierto = true;
                    let _ = DestroyWindow(ventana);
                }
                Intento::Fin => {
                    let _ = DestroyWindow(ventana);
                }
                Intento::Mala => {
                    let _ = SetWindowTextW(edit, w!(""));
                    activar(&[Some(edit), mostrar, recordar, abrir, cancelar], true);
                    decir(estado, &p.mala, true);
                    let _ = SetFocus(Some(edit));
                }
            }
        }
        // Lo que quede escrito en la caja (si se cancelo) se borra con ella.
        let _ = DeleteObject(HGDIOBJ(normal.0));
        let _ = DeleteObject(HGDIOBJ(gruesa.0));
    }
    HIJOS.with(|c| c.set([0; 6]));
    abierto
}

/// Pone el texto del estado (en rojo si es un aviso).
fn decir(estado: Option<HWND>, texto: &str, rojo: bool) {
    EN_ROJO.with(|c| c.set(rojo));
    if let Some(h) = estado {
        let t = ancho(texto);
        // SAFETY: un control vivo de este hilo y un bufer terminado en cero.
        unsafe {
            let _ = SetWindowTextW(h, PCWSTR(t.as_ptr()));
        }
    }
}

fn activar(controles: &[Option<HWND>], si: bool) {
    for h in controles.iter().flatten() {
        // SAFETY: controles vivos de este hilo.
        unsafe {
            let _ = EnableWindow(*h, si);
        }
    }
}

extern "system" fn procedimiento(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: el procedimiento de la ventana del dialogo; solo recibe
    // mensajes de su propio hilo y llama a user32/gdi32 sobre ella y sus hijos.
    unsafe {
        match msg {
            WM_COMMAND => {
                let id = (wparam.0 & 0xFFFF) as i32;
                if id == IDOK.0 {
                    PULSADO.with(|c| c.set(true));
                } else if id == IDCANCEL.0 {
                    let _ = DestroyWindow(hwnd);
                } else if id == ID_MOSTRAR {
                    // Ver u ocultar lo escrito.
                    let ver = SendMessageW(hijo(1), BM_GETCHECK, None, None).0 == BST_CHECKED;
                    let edit = hijo(0);
                    SendMessageW(
                        edit,
                        EM_SETPASSWORDCHAR,
                        Some(WPARAM(if ver { 0 } else { PUNTO })),
                        None,
                    );
                    let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(edit), None, true);
                    let _ = SetFocus(Some(edit));
                } else if id == ID_EDIT && ((wparam.0 >> 16) & 0xFFFF) as u32 == 0x0300 {
                    // EN_CHANGE: al escribir otra, el aviso de la mala se va.
                    if EN_ROJO.with(|c| c.get()) {
                        decir(Some(hijo(3)), "", false);
                    }
                }
                LRESULT(0)
            }
            WM_CTLCOLORSTATIC => {
                let dc = HDC(wparam.0 as *mut _);
                if lparam.0 == hijo(3).0 as isize && EN_ROJO.with(|c| c.get()) {
                    SetTextColor(dc, COLORREF(0x0020_20C0));
                }
                SetBkMode(dc, TRANSPARENT);
                LRESULT(GetStockObject(WHITE_BRUSH).0 as isize)
            }
            WM_CLOSE => {
                let _ = DestroyWindow(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}
