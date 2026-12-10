//! **Ctrl+G: lo de delante, a su grupo** (6-dic-2026, el dueño: «con Ctrl+G
//! pueda rapidamente añadir cualquier captura… y cualquier formato de
//! archivo que esta abierto con la visualizacion rapida»).
//!
//! Los pines y los visores (PDF, planos, modelos, notas, hojas…) son
//! ventanas de clases y bucles distintos, cada uno en su hilo; ensenarles a
//! todos la misma tecla seria tocar cada uno y olvidar el siguiente. Un
//! gancho de teclado de bajo nivel, como el del espacio de la vista rapida
//! (`espacio_explorador`), mira **solo Ctrl+G** (con o sin Mayusculas): si la
//! ventana de delante es de este proceso y la app dice que se puede agrupar
//! (`agrupable`, que tiene que contestar en microsegundos: Windows quita un
//! gancho lento), se traga la pulsacion y se la pasa a un hilo, que avisa a
//! la app. Si no (el lienzo, que agrupa sus figuras con Ctrl+G; el chat; otro
//! programa), la tecla sigue su camino como si nada.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GA_ROOTOWNER, GetAncestor, GetForegroundWindow, GetWindowThreadProcessId,
    HC_ACTION, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED, SetWindowsHookExW, UnhookWindowsHookEx,
    WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

const VK_G: u32 = 0x47;

/// Lo que dice la app de una ventana de delante: si es suya y se agrupa.
type Agrupable = fn(isize) -> bool;

static AGRUPABLE: Mutex<Option<Agrupable>> = Mutex::new(None);
static TRABAJO: Mutex<Option<Sender<(isize, bool)>>> = Mutex::new(None);
/// Se trago una G y falta su soltada: tambien se traga.
static TRAGANDO: AtomicBool = AtomicBool::new(false);

/// **La decision del gancho**, sin Windows (para probarla): la G con Ctrl,
/// sin Alt ni Windows, y la ventana de delante de este proceso.
pub fn es_ctrl_g(vk: u32, ctrl: bool, alt: bool, win: bool, de_este_proceso: bool) -> bool {
    vk == VK_G && ctrl && !alt && !win && de_este_proceso
}

fn pulsada(tecla: VIRTUAL_KEY) -> bool {
    // SAFETY: GetAsyncKeyState solo lee el estado de una tecla.
    (unsafe { GetAsyncKeyState(tecla.0 as i32) } as u16 & 0x8000) != 0
}

/// La ventana de delante (la duena, si es una barra o un panel suyo) si es
/// de este proceso.
fn delante_nuestra() -> Option<isize> {
    // SAFETY: llamadas de solo lectura sobre la ventana de delante; si ya no
    // existe devuelven cero.
    unsafe {
        let h = GetForegroundWindow();
        if h.0.is_null() {
            return None;
        }
        let raiz = GetAncestor(h, GA_ROOTOWNER);
        let h = if raiz.0.is_null() { h } else { raiz };
        let mut suyo = 0u32;
        GetWindowThreadProcessId(h, Some(&mut suyo));
        (suyo == windows::Win32::System::Threading::GetCurrentProcessId()).then_some(h.0 as isize)
    }
}

extern "system" fn procedimiento(codigo: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if codigo == HC_ACTION as i32 {
        // SAFETY: con HC_ACTION, lparam apunta a un KBDLLHOOKSTRUCT valido
        // durante la llamada (contrato de WH_KEYBOARD_LL).
        let k = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let inyectada = (k.flags.0 & LLKHF_INJECTED.0) != 0;
        if k.vkCode == VK_G && !inyectada {
            let m = wparam.0 as u32;
            if TRAGANDO.load(Ordering::Relaxed) {
                if m == WM_KEYUP || m == WM_SYSKEYUP {
                    TRAGANDO.store(false, Ordering::Relaxed);
                }
                return LRESULT(1);
            }
            if m == WM_KEYDOWN || m == WM_SYSKEYDOWN {
                let ctrl = pulsada(VK_CONTROL);
                // Lo barato primero: casi todas las G se escriben sin Ctrl.
                let delante = if ctrl { delante_nuestra() } else { None };
                let para_grupo = es_ctrl_g(
                    k.vkCode,
                    ctrl,
                    pulsada(VK_MENU),
                    pulsada(VK_LWIN) || pulsada(VK_RWIN),
                    delante.is_some(),
                ) && delante
                    .is_some_and(|h| AGRUPABLE.lock().ok().and_then(|f| *f).is_some_and(|f| f(h)));
                if let (true, Some(h)) = (para_grupo, delante) {
                    let enviado = TRABAJO
                        .lock()
                        .ok()
                        .and_then(|t| t.as_ref().map(|t| t.send((h, pulsada(VK_SHIFT))).is_ok()))
                        .unwrap_or(false);
                    if enviado {
                        TRAGANDO.store(true, Ordering::Relaxed);
                        return LRESULT(1);
                    }
                }
            }
        }
    }
    // SAFETY: pasar el evento al siguiente gancho, como pide Windows.
    unsafe { CallNextHookEx(None, codigo, wparam, lparam) }
}

/// El gancho instalado (se quita al soltarlo).
pub struct GanchoGrupo {
    hilo: Option<std::thread::JoinHandle<()>>,
    id_hilo: u32,
}

impl GanchoGrupo {
    /// `agrupable(ventana)` decide en el gancho (deprisa); `al_pulsar(ventana,
    /// con_mayusculas)` corre despues en un hilo propio.
    pub fn instalar(
        agrupable: Agrupable,
        al_pulsar: impl Fn(isize, bool) + Send + 'static,
    ) -> windows::core::Result<Self> {
        use windows::Win32::System::Threading::GetCurrentThreadId;
        use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG};
        let error = |e: String| windows::core::Error::new(windows::core::HRESULT(-1), e);
        if let Ok(mut a) = AGRUPABLE.lock() {
            *a = Some(agrupable);
        }
        let (tx, rx) = channel::<(isize, bool)>();
        std::thread::Builder::new()
            .name("atajo-de-grupo".into())
            .spawn(move || {
                while let Ok((h, mayusculas)) = rx.recv() {
                    al_pulsar(h, mayusculas);
                }
            })
            .map_err(|e| error(e.to_string()))?;
        if let Ok(mut t) = TRABAJO.lock() {
            *t = Some(tx);
        }
        let (listo_tx, listo_rx) = channel::<windows::core::Result<u32>>();
        let hilo = std::thread::Builder::new()
            .name("gancho-grupo".into())
            .spawn(move || {
                // SAFETY: gancho global de teclado con un procedimiento
                // `extern "system"` estatico; se quita en este mismo hilo.
                let gancho: HHOOK = match unsafe {
                    SetWindowsHookExW(
                        windows::Win32::UI::WindowsAndMessaging::WH_KEYBOARD_LL,
                        Some(procedimiento),
                        None,
                        0,
                    )
                } {
                    Ok(g) => g,
                    Err(e) => {
                        let _ = listo_tx.send(Err(e));
                        return;
                    }
                };
                // SAFETY: id del hilo propio.
                let _ = listo_tx.send(Ok(unsafe { GetCurrentThreadId() }));
                let mut msg = MSG::default();
                // SAFETY: bucle de mensajes de este hilo (el gancho de bajo
                // nivel lo necesita para que Windows lo llame).
                while unsafe { GetMessageW(&mut msg, None, 0, 0) }.0 > 0 {}
                // SAFETY: el gancho es de este hilo.
                unsafe {
                    let _ = UnhookWindowsHookEx(gancho);
                }
            })
            .map_err(|e| error(e.to_string()))?;
        let id_hilo = listo_rx.recv().map_err(|e| error(e.to_string()))??;
        Ok(Self {
            hilo: Some(hilo),
            id_hilo,
        })
    }
}

impl Drop for GanchoGrupo {
    fn drop(&mut self) {
        use windows::Win32::UI::WindowsAndMessaging::{PostThreadMessageW, WM_QUIT};
        if let Ok(mut t) = TRABAJO.lock() {
            *t = None;
        }
        // SAFETY: WM_QUIT al hilo del gancho, que es nuestro.
        unsafe {
            let _ = PostThreadMessageW(self.id_hilo, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        if let Some(h) = self.hilo.take() {
            let _ = h.join();
        }
    }
}

/// La clase de ventana de `h` («PinDeskPin», «PinDeskOverlay»…).
pub fn clase_de(h: isize) -> String {
    let mut b = [0u16; 64];
    // SAFETY: escribe como mucho `b.len()` caracteres en el buffer propio.
    let n = unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetClassNameW(HWND(h as *mut _), &mut b)
    };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_ctrl_g_con_una_ventana_nuestra_delante() {
        assert!(es_ctrl_g(VK_G, true, false, false, true));
        // Casos negativos: sin Ctrl, con Alt o Windows, otra tecla u otro
        // programa delante.
        assert!(!es_ctrl_g(VK_G, false, false, false, true));
        assert!(!es_ctrl_g(VK_G, true, true, false, true));
        assert!(!es_ctrl_g(VK_G, true, false, true, true));
        assert!(!es_ctrl_g(0x48, true, false, false, true));
        assert!(!es_ctrl_g(VK_G, true, false, false, false));
    }
}
