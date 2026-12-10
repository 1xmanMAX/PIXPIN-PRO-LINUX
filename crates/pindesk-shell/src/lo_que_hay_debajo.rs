//! **Lo que hay debajo de la pildora del agente**, por UI Automation y sin
//! bloquear jamas (Android 0.249, `LoQueHayDebajo.kt`).
//!
//! La pildora va siempre encima; para saber si tapa algo que se toca hay que
//! mirar la ventana de DEBAJO, no la del punto (que es la propia pildora):
//! se baja por el orden Z desde la pildora hasta la primera ventana que se
//! ve y cae sobre su sitio, y de esa se recorre el arbol de UI Automation
//! solo por las ramas que caen sobre el sitio (como Android con la
//! semantica), apuntando cada elemento con si se toca (boton, casilla,
//! campo, enlace, fila...) y esta encendido. La decision la toma
//! `pindesk_ui::lo_que_hay_debajo`, que es portable.
//!
//! UIA es COM entre procesos y puede tardar o colgarse con una aplicacion
//! que no responde: como en [`crate::uia`], la consulta va en su hilo, la
//! peticion nueva pisa a la vieja (canal de capacidad 1), el resultado se
//! deja bajo un Mutex breve y se despierta a la pildora con
//! `MSG_DESPIERTA`. Las consultas llevan un tope de tiempo
//! ([`TOPE_UIA_MS`]) y de elementos ([`TOPE_ELEMENTOS`]).
//!
//! Las ventanas de PinDesk (clase `PinDeskOverlay`) no se recorren: se
//! pintan enteras con Direct2D y no tienen elementos de UIA, y preguntarles
//! seria mandar mensajes a un hilo de la propia app. La caja de escribir del
//! chat ya la esquiva la pildora por su cuenta (`isla_en_pantalla`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Instant;

use pindesk_geom::Rect;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomation2, IUIAutomationElement, IUIAutomationTreeWalker,
    UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID, UIA_CheckBoxControlTypeId,
    UIA_ComboBoxControlTypeId, UIA_DataItemControlTypeId, UIA_EditControlTypeId,
    UIA_HyperlinkControlTypeId, UIA_ListItemControlTypeId, UIA_MenuItemControlTypeId,
    UIA_RadioButtonControlTypeId, UIA_SliderControlTypeId, UIA_SpinnerControlTypeId,
    UIA_SplitButtonControlTypeId, UIA_TabItemControlTypeId, UIA_TreeItemControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GW_HWNDNEXT, GWL_EXSTYLE, GetClassNameW, GetWindow, GetWindowLongPtrW, IsIconic,
    IsWindowVisible, PostMessageW, WS_EX_TRANSPARENT,
};
use windows::core::Interface;

use crate::overlay::MSG_DESPIERTA;

/// Lo que tarda como mucho una llamada de UIA a otra aplicacion.
pub const TOPE_UIA_MS: u32 = 400;
/// Cuantos elementos se miran como mucho en una consulta.
pub const TOPE_ELEMENTOS: usize = 400;
/// Hasta donde se baja por el arbol.
const TOPE_HONDO: usize = 24;
/// Cuantas ventanas de debajo se miran como mucho por el orden Z.
const TOPE_VENTANAS: usize = 512;

/// **Lo que se vio debajo de un sitio**: la ventana de debajo (su marco) y
/// sus elementos de UIA sobre el sitio, cada uno con si se toca.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visto {
    /// El sitio por el que se pregunto.
    pub sitio: Rect,
    /// El marco de la ventana de debajo (vacio si no habia ninguna).
    pub ventana: Rect,
    pub elementos: Vec<(Rect, bool)>,
    /// Cuando se vio.
    pub cuando: Instant,
}

enum Peticion {
    Mirar { sitio: Rect, propia: isize },
    Parar,
}

/// **El hilo que mira lo de debajo** de una ventana (la pildora).
pub struct LoQueHayDebajo {
    envia: SyncSender<Peticion>,
    resultado: Arc<Mutex<Option<Visto>>>,
    hilo: Option<JoinHandle<()>>,
    parar: Arc<AtomicBool>,
}

impl LoQueHayDebajo {
    /// `notificar`: la ventana a la que se despierta al tener respuesta.
    pub fn nuevo(notificar: HWND) -> Option<LoQueHayDebajo> {
        let (envia, recibe) = sync_channel::<Peticion>(1);
        let resultado = Arc::new(Mutex::new(None));
        let resultado_hilo = Arc::clone(&resultado);
        let parar = Arc::new(AtomicBool::new(false));
        let parar_hilo = Arc::clone(&parar);
        let notificar = notificar.0 as isize;
        let hilo = std::thread::Builder::new()
            .name("pindesk-debajo".into())
            .spawn(move || trabajar(recibe, resultado_hilo, notificar, parar_hilo))
            .ok()?;
        Some(LoQueHayDebajo {
            envia,
            resultado,
            hilo: Some(hilo),
            parar,
        })
    }

    /// **Que mire debajo de `sitio`** (pixeles fisicos de la pantalla), por
    /// debajo de `propia` en el orden Z. NUNCA bloquea: si el hilo esta
    /// ocupado, se descarta y ya llegara la siguiente.
    pub fn pedir(&self, sitio: Rect, propia: HWND) {
        let p = Peticion::Mirar {
            sitio,
            propia: propia.0 as isize,
        };
        match self.envia.try_send(p) {
            Ok(()) | Err(TrySendError::Full(_)) | Err(TrySendError::Disconnected(_)) => {}
        }
    }

    /// Lo ultimo que se vio (el Mutex se toma solo para clonarlo).
    pub fn visto(&self) -> Option<Visto> {
        self.resultado.lock().ok().and_then(|v| v.clone())
    }
}

impl Drop for LoQueHayDebajo {
    fn drop(&mut self) {
        // Como `Uia`: se avisa sin esperar. El hilo sale en cuanto vuelva de
        // la consulta que tenga entre manos (con su tope de tiempo), y el
        // canal ya cerrado no le deja empezar otra.
        self.parar.store(true, Ordering::SeqCst);
        let _ = self.envia.try_send(Peticion::Parar);
        if let Some(h) = self.hilo.take()
            && crate::uia::esperar_bombeando(&h, std::time::Duration::from_millis(300))
        {
            let _ = h.join();
        }
    }
}

fn trabajar(
    recibe: Receiver<Peticion>,
    resultado: Arc<Mutex<Option<Visto>>>,
    notificar: isize,
    parar: Arc<AtomicBool>,
) {
    // SAFETY: cada hilo inicializa COM una vez y lo libera al salir.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    // SAFETY: CoCreateInstance del CLSID documentado; None si no hay UIA.
    let auto: Option<IUIAutomation> =
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok() };
    if let Some(a2) = auto.as_ref().and_then(|a| a.cast::<IUIAutomation2>().ok()) {
        // SAFETY: solo pone los topes de las llamadas de este objeto.
        unsafe {
            let _ = a2.SetConnectionTimeout(TOPE_UIA_MS);
            let _ = a2.SetTransactionTimeout(TOPE_UIA_MS);
        }
    }
    while let Ok(Peticion::Mirar { sitio, propia }) = recibe.recv() {
        if parar.load(Ordering::SeqCst) {
            break;
        }
        let (ventana, elementos) = match ventana_de_debajo(HWND(propia as *mut _), sitio) {
            Some((h, marco, de_pindesk)) => {
                let elementos = match (&auto, de_pindesk) {
                    (Some(a), false) => elementos_sobre(a, h, sitio),
                    _ => Vec::new(),
                };
                (marco, elementos)
            }
            None => (
                Rect {
                    x: 0,
                    y: 0,
                    ancho: 0,
                    alto: 0,
                },
                Vec::new(),
            ),
        };
        if let Ok(mut r) = resultado.lock() {
            *r = Some(Visto {
                sitio,
                ventana,
                elementos,
                cuando: Instant::now(),
            });
        }
        // SAFETY: PostMessageW tolera ventanas destruidas; es el WM_APP
        // privado del overlay.
        unsafe {
            let _ = PostMessageW(
                Some(HWND(notificar as *mut _)),
                MSG_DESPIERTA,
                Default::default(),
                Default::default(),
            );
        }
    }
    // Soltar el objeto COM antes de CoUninitialize (ver `uia::trabajar`).
    drop(auto);
    // SAFETY: empareja el CoInitializeEx de arriba; ya no vive ninguna
    // interfaz COM de este hilo.
    unsafe { CoUninitialize() };
}

fn de_rect(r: RECT) -> Rect {
    Rect {
        x: r.left,
        y: r.top,
        ancho: (r.right - r.left).max(0) as u32,
        alto: (r.bottom - r.top).max(0) as u32,
    }
}

/// **La ventana de debajo de `propia` que cae sobre `sitio`**: la primera
/// por el orden Z que se ve (visible, no minimizada, no encapotada, no
/// transparente a los clics) y se cruza con el sitio; con su marco y si es
/// de PinDesk.
fn ventana_de_debajo(propia: HWND, sitio: Rect) -> Option<(HWND, Rect, bool)> {
    // SAFETY: consultas de solo lectura sobre el estado global de ventanas;
    // un handle muerto da error o «no», y se sigue con la siguiente.
    unsafe {
        let mut h = GetWindow(propia, GW_HWNDNEXT).ok()?;
        for _ in 0..TOPE_VENTANAS {
            if h.0.is_null() {
                return None;
            }
            if IsWindowVisible(h).as_bool()
                && !IsIconic(h).as_bool()
                && (GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0) == 0
            {
                let mut encapotada: u32 = 0;
                let cloaked = DwmGetWindowAttribute(
                    h,
                    DWMWA_CLOAKED,
                    &mut encapotada as *mut u32 as *mut _,
                    size_of::<u32>() as u32,
                )
                .is_ok()
                    && encapotada != 0;
                let mut r = RECT::default();
                let marco = DwmGetWindowAttribute(
                    h,
                    DWMWA_EXTENDED_FRAME_BOUNDS,
                    &mut r as *mut RECT as *mut _,
                    size_of::<RECT>() as u32,
                )
                .ok()
                .map(|_| de_rect(r));
                if !cloaked
                    && let Some(m) = marco
                    && m.interseccion(sitio).is_some()
                {
                    let mut clase = [0u16; 32];
                    let n = GetClassNameW(h, &mut clase);
                    let de_pindesk =
                        n > 0 && String::from_utf16_lossy(&clase[..n as usize]) == "PinDeskOverlay";
                    return Some((h, m, de_pindesk));
                }
            }
            h = GetWindow(h, GW_HWNDNEXT).ok()?;
        }
        None
    }
}

/// Lo que se toca: los tipos de control que son para pulsar o escribir.
const SE_TOCAN: [UIA_CONTROLTYPE_ID; 14] = [
    UIA_ButtonControlTypeId,
    UIA_CheckBoxControlTypeId,
    UIA_ComboBoxControlTypeId,
    UIA_DataItemControlTypeId,
    UIA_EditControlTypeId,
    UIA_HyperlinkControlTypeId,
    UIA_ListItemControlTypeId,
    UIA_MenuItemControlTypeId,
    UIA_RadioButtonControlTypeId,
    UIA_SliderControlTypeId,
    UIA_SpinnerControlTypeId,
    UIA_SplitButtonControlTypeId,
    UIA_TabItemControlTypeId,
    UIA_TreeItemControlTypeId,
];

/// **Los elementos de `h` sobre `sitio`**: de la raiz hacia abajo, solo por
/// las ramas que caen sobre el sitio, hasta [`TOPE_ELEMENTOS`]. Cualquier
/// fallo de COM corta esa rama y se sigue con lo demas.
fn elementos_sobre(auto: &IUIAutomation, h: HWND, sitio: Rect) -> Vec<(Rect, bool)> {
    let mut v = Vec::new();
    // SAFETY: llamadas COM de solo lectura; los errores cortan con ok().
    unsafe {
        let Ok(raiz) = auto.ElementFromHandle(h) else {
            return v;
        };
        let Ok(caminante) = auto.ControlViewWalker() else {
            return v;
        };
        let mut vistos = 0usize;
        bajar(&caminante, &raiz, sitio, 0, &mut vistos, &mut v);
    }
    v
}

/// # Safety
/// Solo llamadas COM de lectura sobre elementos vivos de este hilo.
unsafe fn bajar(
    caminante: &IUIAutomationTreeWalker,
    el: &IUIAutomationElement,
    sitio: Rect,
    hondo: usize,
    vistos: &mut usize,
    v: &mut Vec<(Rect, bool)>,
) {
    *vistos += 1;
    if *vistos > TOPE_ELEMENTOS || hondo > TOPE_HONDO {
        return;
    }
    // SAFETY: ver arriba.
    unsafe {
        let Ok(r) = el.CurrentBoundingRectangle() else {
            return;
        };
        let rect = de_rect(r);
        // La raiz siempre se baja; lo demas, solo si cae sobre el sitio.
        if hondo > 0 && rect.interseccion(sitio).is_none() {
            return;
        }
        if el.CurrentIsOffscreen().is_ok_and(|b| b.as_bool()) {
            return;
        }
        if hondo > 0 {
            let tipo = el.CurrentControlType().unwrap_or(UIA_CONTROLTYPE_ID(0));
            let encendido = el.CurrentIsEnabled().is_ok_and(|b| b.as_bool());
            v.push((rect, encendido && SE_TOCAN.contains(&tipo)));
        }
        let mut hijo = caminante.GetFirstChildElement(el).ok();
        while let Some(h) = hijo {
            bajar(caminante, &h, sitio, hondo + 1, vistos, v);
            if *vistos > TOPE_ELEMENTOS {
                return;
            }
            hijo = caminante.GetNextSiblingElement(&h).ok();
        }
    }
}
