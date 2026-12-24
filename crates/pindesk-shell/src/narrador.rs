//! **El Narrador y NVDA leen y manejan PinDesk**: UI Automation sobre el
//! arbol de cada ventana (`pindesk-accesible`), que sale de lo que se pinta.
//!
//! Un lector de pantalla llama desde otro proceso, a la hora que quiere y
//! por hilos de UI Automation que no son los nuestros. Por eso aqui:
//!
//! - **Los objetos COM no guardan nada de la ventana**: solo su `Arc` y la
//!   clave de un elemento. Cada llamada mira el arbol del ultimo fotograma,
//!   que no cambia, y si la ventana se cerro o el elemento ya no esta,
//!   contesta «no disponible». Nunca entran en panico (el ejecutable va con
//!   `panic = "abort"`): nada de indices ni `unwrap` con lo que manda el otro.
//! - **Nada se hace en la llamada**: pulsar, enfocar o escribir se apunta y
//!   lo atiende el hilo de la ventana en su vuelta, como un clic de verdad y
//!   por el mismo camino.
//! - **Los avisos salen de su propio hilo**, con cola corta: si un lector se
//!   queda colgado al recibirlos, se pierden avisos, no la ventana.
//! - **Sin lector no cuesta**: `uiautomationcore.dll` se carga con la primera
//!   pregunta (`WM_GETOBJECT`), y hasta entonces no se apunta nada.
//!
//! Se escribio con el crate `windows` y no con `accesskit` por lo que
//! cuenta docs/accesibilidad-windows.md.

// Las constantes de UI Automation van con su nombre de siempre en los `match`.
#![allow(non_upper_case_globals)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, OnceLock};

use pindesk_accesible::arbol::{Arbol, CLAVE_RAIZ, Elemento};
use pindesk_accesible::texto::{self, Unidad};
use pindesk_accesible::ventana::{self, Ganchos, Pedido, Ventana};
use pindesk_accesible::{Aviso, Papel, Vivo};
use pindesk_geom::Punto;
use windows::Win32::Foundation::{
    E_INVALIDARG, E_POINTER, HWND, LPARAM, LRESULT, POINT, RECT, S_OK, WPARAM,
};
use windows::Win32::Graphics::Gdi::{ClientToScreen, InvalidateRect};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, SAFEARRAY};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::System::Ole::{SafeArrayCreateVector, SafeArrayDestroy, SafeArrayPutElement};
use windows::Win32::System::Variant::{VARENUM, VARIANT, VT_I4, VT_R8, VT_UNKNOWN};
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, GetWindowTextW, PostMessageW, SetForegroundWindow, WM_APP, WM_CHAR, WM_DESTROY,
    WM_GETOBJECT, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_RBUTTONDOWN, WM_SETFOCUS,
};
use windows::core::{
    BOOL, BSTR, Error, HRESULT, IUnknown, Interface, PCWSTR, Ref, implement, s, w,
};

use crate::overlay::EventoOverlay;

type Resultado<T> = windows::core::Result<T>;

/// Hay pedidos del lector esperando en [`Ventana::tomar_pedido`].
const MSG_PEDIDO: u32 = WM_APP + 0x2A1;

/// Lo mas que se escribe de golpe por encargo del lector.
const TOPE_ESCRIBIR: usize = 20_000;

fn hwnd_de(v: &Ventana) -> HWND {
    HWND(v.hwnd() as *mut c_void)
}

// --- uiautomationcore.dll, al vuelo -------------------------------------------

/// Un `VARIANT` prestado: UI Automation los recibe por valor y no los libera.
#[repr(C)]
#[derive(Clone, Copy)]
struct Prestado([u64; 3]);

const _: () = assert!(size_of::<Prestado>() == size_of::<VARIANT>());

fn prestar(v: &VARIANT) -> Prestado {
    // SAFETY: mismo tamano (comprobado arriba) y son bytes sin mas; el
    // original vive mas que la llamada que usa la copia y es quien libera.
    unsafe { std::mem::transmute_copy(v) }
}

type FnDevolver = unsafe extern "system" fn(HWND, WPARAM, LPARAM, *mut c_void) -> LRESULT;
type FnAnfitrion = unsafe extern "system" fn(HWND, *mut *mut c_void) -> HRESULT;
type FnEvento = unsafe extern "system" fn(*mut c_void, i32) -> HRESULT;
type FnPropiedad = unsafe extern "system" fn(*mut c_void, i32, Prestado, Prestado) -> HRESULT;
type FnHijos = unsafe extern "system" fn(*mut c_void, i32, *mut i32, i32) -> HRESULT;
type FnEscuchan = unsafe extern "system" fn() -> BOOL;
type FnNoSe = unsafe extern "system" fn(*mut *mut c_void) -> HRESULT;

/// Lo que se usa de `uiautomationcore.dll`. Se busca con la primera pregunta
/// de un lector, no al arrancar.
struct Uia {
    devolver: FnDevolver,
    anfitrion: FnAnfitrion,
    evento: FnEvento,
    propiedad: FnPropiedad,
    hijos: FnHijos,
    escuchan: FnEscuchan,
    no_se: FnNoSe,
}

fn uia() -> Option<&'static Uia> {
    static UIA: OnceLock<Option<Uia>> = OnceLock::new();
    UIA.get_or_init(|| {
        // SAFETY: carga una DLL del sistema, solo de System32, y busca
        // funciones documentadas; cada tipo es el de su documentacion. La DLL
        // no se descarga nunca, asi que los punteros valen siempre.
        unsafe {
            let dll = LoadLibraryExW(
                w!("uiautomationcore.dll"),
                None,
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
            .ok()?;
            macro_rules! buscar {
                ($nombre:literal, $tipo:ty) => {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $tipo>(
                        GetProcAddress(dll, s!($nombre))?,
                    )
                };
            }
            Some(Uia {
                devolver: buscar!("UiaReturnRawElementProvider", FnDevolver),
                anfitrion: buscar!("UiaHostProviderFromHwnd", FnAnfitrion),
                evento: buscar!("UiaRaiseAutomationEvent", FnEvento),
                propiedad: buscar!("UiaRaiseAutomationPropertyChangedEvent", FnPropiedad),
                hijos: buscar!("UiaRaiseStructureChangedEvent", FnHijos),
                escuchan: buscar!("UiaClientsAreListening", FnEscuchan),
                no_se: buscar!("UiaGetReservedNotSupportedValue", FnNoSe),
            })
        }
    })
    .as_ref()
}

fn hay_lector() -> bool {
    // SAFETY: consulta sin precondiciones de una DLL cargada.
    uia().is_some_and(|u| unsafe { (u.escuchan)() }.as_bool())
}

// --- En el hilo de la ventana --------------------------------------------------

/// El titulo y el tamano de la ventana, para su raiz.
fn titulo_y_tamano(hwnd: HWND) -> (String, f32, f32) {
    let mut buffer = [0u16; 256];
    let mut r = RECT::default();
    // SAFETY: consultas sobre una ventana propia, con salidas locales.
    let n = unsafe {
        let _ = GetClientRect(hwnd, &mut r);
        GetWindowTextW(hwnd, &mut buffer)
    };
    let n = usize::try_from(n).unwrap_or(0).min(buffer.len());
    (
        String::from_utf16_lossy(&buffer[..n]),
        r.right as f32,
        r.bottom as f32,
    )
}

fn repintar(hwnd: HWND) {
    // SAFETY: solo marca la ventana para pintar; con un handle muerto falla
    // sin mas. Vale desde cualquier hilo.
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

fn poner_los_ganchos() {
    static UNA: std::sync::Once = std::sync::Once::new();
    UNA.call_once(|| {
        ventana::poner_ganchos(Ganchos {
            avisar: mandar_avisos,
            hay_lector,
            tras_el_fotograma: |v| {
                if let Some(k) = v.dar_el_tab() {
                    enfocar(v, k);
                }
                if !v.por_escribir() {
                    return;
                }
                // En un bucle que atiende de uno en uno se pinta con cosas
                // en la cola: un clic que aun no se ha visto podria llevarse
                // el foco antes que lo que se escriba detras.
                if crate::overlay::hay_entrada_pendiente(hwnd_de(v)) {
                    repintar(hwnd_de(v));
                    return;
                }
                if let Some(t) = v.lo_que_se_escribe()
                    && atiende(hwnd_de(v))
                {
                    escribir(&t, &encolar_en(v));
                    crate::overlay::despertar(v.hwnd());
                }
            },
        });
    });
}

/// **Lo que hay de esto en el WndProc**, antes que nada. `Some` si el
/// mensaje ya esta atendido. Sin lector ni Tab cuesta mirar un atomico.
pub(crate) fn mensaje(
    hwnd: HWND,
    mensaje: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    encolar: &dyn Fn(EventoOverlay),
) -> Option<LRESULT> {
    if mensaje == WM_GETOBJECT {
        return contestar(hwnd, wparam, lparam);
    }
    let v = ventana::de(hwnd.0 as isize)?;
    match mensaje {
        WM_SETFOCUS => {
            v.poner_foco(true);
            if let Some(f) = v.foto().foco().filter(|_| v.leida()) {
                mandar_avisos(&v, vec![Aviso::Foco(f.clave)]);
            }
            None
        }
        WM_KILLFOCUS => {
            v.poner_foco(false);
            None
        }
        WM_DESTROY => {
            ventana::cerrar(hwnd.0 as isize);
            // Lo que pide UI Automation al morir una ventana: que suelte lo
            // que guardaba de ella.
            if let Some(u) = uia().filter(|_| v.leida()) {
                // SAFETY: la forma documentada, con el proveedor nulo.
                unsafe {
                    (u.devolver)(hwnd, WPARAM(0), LPARAM(0), std::ptr::null_mut());
                }
            }
            None
        }
        MSG_PEDIDO => {
            // Con un cuadro de Windows delante la ventana esta apagada: un
            // clic de verdad no le llegaria, y lo que pida el lector tampoco.
            let atiende = atiende(hwnd);
            if !atiende {
                v.no_escribir();
            }
            while let Some((clave, p)) = v.tomar_pedido() {
                if atiende {
                    atender(&v, clave, p, encolar);
                }
            }
            Some(LRESULT(0))
        }
        // Un clic de verdad deja de andar con el teclado.
        WM_LBUTTONDOWN | WM_RBUTTONDOWN => {
            if v.navegar(None) {
                repintar(hwnd);
            }
            None
        }
        WM_KEYDOWN => tecla(&v, wparam.0 as u32, encolar),
        WM_CHAR => {
            if TRAGAR.with(|t| t.replace(false)) {
                return Some(LRESULT(0));
            }
            // Escribir es de la caja de siempre, no del boton con el anillo.
            if wparam.0 >= 0x20 && v.navegar(None) {
                repintar(hwnd);
            }
            None
        }
        _ => None,
    }
}

thread_local! {
    /// La letra (Intro, espacio) de una tecla que ya se atendio.
    static TRAGAR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Las teclas mientras se anda con Tab: Intro y espacio pulsan, las flechas
/// recorren la lista; cualquier otra lo deja y sigue su camino.
fn tecla(v: &Arc<Ventana>, vk: u32, encolar: &dyn Fn(EventoOverlay)) -> Option<LRESULT> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU};
    const ENTRAR: u32 = 0x0D;
    const ESPACIO: u32 = 0x20;
    const ARRIBA: u32 = 0x26;
    const ABAJO: u32 = 0x28;
    TRAGAR.with(|t| t.set(false));
    // Solas no hacen nada; Tab lo reparte la ventana ([`tabular`]).
    const TABULADOR: u32 = 0x09;
    const SOLAS: [u32; 6] = [0x10, 0x11, 0x12, 0x14, 0x5B, 0x5C];
    let clave = v.navega()?;
    // Se abrio otra cosa encima (un menu): las teclas son suyas.
    if v.foto().de(clave).is_none() {
        v.navegar(None);
        return None;
    }
    if vk == TABULADOR || SOLAS.contains(&vk) {
        return None;
    }
    // Cualquier otra tecla (o una con Ctrl) es de la ventana: sin soltar el
    // anillo, el Intro de despues pulsaria el boton en vez de enviar.
    let soltar = || {
        v.navegar(None);
        v.remontar();
        repintar(hwnd_de(v));
        None
    };
    // SAFETY: consultas del teclado sin precondiciones.
    if unsafe { GetKeyState(VK_CONTROL.0 as i32) < 0 || GetKeyState(VK_MENU.0 as i32) < 0 } {
        return soltar();
    }
    match vk {
        ENTRAR | ESPACIO => {
            TRAGAR.with(|t| t.set(true));
            pulsar(v, clave, encolar);
            Some(LRESULT(0))
        }
        ARRIBA | ABAJO => {
            let Some(otra) = v.foto().flecha(clave, vk == ARRIBA) else {
                return soltar();
            };
            enfocar_con(v, otra, encolar);
            Some(LRESULT(0))
        }
        _ => soltar(),
    }
}

/// **Tab en una ventana que no lo usa para otra cosa**: lleva el foco al
/// control siguiente (o al anterior), con su anillo. Vale sin lector.
pub fn tabular(hwnd: HWND, atras: bool) {
    poner_los_ganchos();
    let (titulo, ancho, alto) = titulo_y_tamano(hwnd);
    let v = ventana::asegurar(hwnd.0 as isize, &titulo, ancho, alto);
    // SAFETY: consulta del foco de este hilo.
    v.poner_foco(unsafe { GetFocus() } == hwnd);
    v.pedir_tab(atras);
    repintar(hwnd);
}

fn encolar_en(v: &Ventana) -> impl Fn(EventoOverlay) {
    let h = hwnd_de(v);
    move |e| crate::overlay::encolar_para(h, e)
}

fn enfocar(v: &Arc<Ventana>, clave: u64) {
    enfocar_con(v, clave, &encolar_en(v));
    // Desde el pintado el evento queda en la cola: que la vuelta no duerma.
    crate::overlay::despertar(v.hwnd());
}

/// Lleva el foco del teclado a un elemento. Una caja de escribir se pulsa,
/// que es como la ventana sabe que se escribe en ella.
fn enfocar_con(v: &Arc<Ventana>, clave: u64, encolar: &dyn Fn(EventoOverlay)) {
    let foto = v.foto();
    let Some(e) = foto.de(clave) else {
        return;
    };
    if e.papel.se_escribe() {
        v.navegar(None);
        if foto.foco().map(|f| f.clave) != Some(clave) {
            pulsar(v, clave, encolar);
        }
    } else {
        v.navegar(e.papel.se_enfoca().then_some(clave));
        if e.fuera {
            encolar(EventoOverlay::LlevarALaVista(clave));
        }
    }
    v.remontar();
    repintar(hwnd_de(v));
}

/// **Pulsa un elemento como con el raton**: los mismos eventos, en su
/// sitio de ahora, asi que hace exactamente lo mismo que un clic.
fn pulsar(v: &Ventana, clave: u64, encolar: &dyn Fn(EventoOverlay)) {
    let foto = v.foto();
    let Some(e) = foto.de(clave).filter(|e| !e.desactivado) else {
        return;
    };
    if e.fuera {
        encolar(EventoOverlay::LlevarALaVista(clave));
        return;
    }
    let Some((x, y)) = e.punto else {
        return;
    };
    let p = en_pantalla(hwnd_de(v), x, y);
    encolar(EventoOverlay::RatonMovido(p));
    encolar(EventoOverlay::BotonPulsado(p));
    encolar(EventoOverlay::BotonSoltado(p));
    // El raton de verdad no se movio: que lo resaltado vuelva a ser lo suyo.
    if let Some(p) = crate::overlay::cursor_ahora() {
        encolar(EventoOverlay::RatonMovido(p));
    }
}

/// Un punto de la ventana, en el escritorio.
fn en_pantalla(hwnd: HWND, x: f32, y: f32) -> Punto {
    let mut p = POINT {
        x: x as i32,
        y: y as i32,
    };
    // SAFETY: conversion con una salida local; no manda mensajes, vale desde
    // cualquier hilo. Con un handle muerto deja `p` como estaba.
    unsafe {
        let _ = ClientToScreen(hwnd, &mut p);
    }
    Punto { x: p.x, y: p.y }
}

fn atender(v: &Arc<Ventana>, clave: u64, p: Pedido, encolar: &dyn Fn(EventoOverlay)) {
    match p {
        Pedido::Pulsar => pulsar(v, clave, encolar),
        Pedido::Foco => {
            // SAFETY: trae al frente una ventana propia, en su hilo.
            unsafe {
                let _ = SetForegroundWindow(hwnd_de(v));
            }
            if clave != CLAVE_RAIZ {
                enfocar_con(v, clave, encolar);
            }
        }
        Pedido::Ver => encolar(EventoOverlay::LlevarALaVista(clave)),
        Pedido::Escribir(t) => {
            // Pudo cambiar desde que se pidio. Y no se teclea hasta que un
            // fotograma diga que el foco esta en ella: seria en otra caja.
            let foto = v.foto();
            if !admite_escribir(v, &foto, clave) {
                return;
            }
            v.escribir_al_enfocar(clave, t);
            v.navegar(None);
            if foto.foco().map(|f| f.clave) != Some(clave) {
                pulsar(v, clave, encolar);
            }
            repintar(hwnd_de(v));
        }
    }
}

/// Si la ventana atiende al usuario (no hay un cuadro de Windows delante).
fn atiende(hwnd: HWND) -> bool {
    // SAFETY: consulta sin precondiciones; con un handle muerto da `false`.
    unsafe { IsWindowEnabled(hwnd) }.as_bool()
}

/// Si se puede escribir en esa caja por encargo: esta a la vista y
/// encendida. En una de clave, ademas, solo con el foco ya en ella, que es
/// que alguien esta delante.
fn admite_escribir(v: &Ventana, foto: &Arbol, clave: u64) -> bool {
    foto.de(clave).is_some_and(|e| {
        e.papel.se_escribe()
            && !e.desactivado
            && !e.fuera
            && e.punto.is_some()
            && (e.papel != Papel::Clave
                || (v.con_foco() && foto.foco().is_some_and(|f| f.clave == clave)))
    })
}

/// Sustituye lo escrito en la caja del foco por `t`, como tecleandolo.
fn escribir(t: &str, encolar: &dyn Fn(EventoOverlay)) {
    const LETRA_A: u32 = 0x41;
    const SUPRIMIR: u32 = 0x2E;
    let tecla = |vk, ctrl| EventoOverlay::Tecla {
        vk,
        shift: false,
        ctrl,
        alt: false,
    };
    encolar(tecla(LETRA_A, true));
    if t.is_empty() {
        encolar(tecla(SUPRIMIR, false));
    }
    for c in t.chars().take(TOPE_ESCRIBIR) {
        // Un salto de linea seria Intro, que envia.
        let c = if c.is_control() { ' ' } else { c };
        encolar(EventoOverlay::Caracter(c));
    }
}

/// `WM_GETOBJECT`: alguien pregunta que hay en la ventana.
fn contestar(hwnd: HWND, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    // El lparam puede venir con signo o sin el, segun quien mande.
    let que = lparam.0 as i32;
    if que != UiaRootObjectId {
        return None;
    }
    // Lo que pregunta la propia captura para ajustarse a las ventanas no es
    // un lector: que se quede con la ventana entera, como siempre.
    if crate::uia::preguntando() {
        return None;
    }
    let u = uia()?;
    poner_los_ganchos();
    let (titulo, ancho, alto) = titulo_y_tamano(hwnd);
    let (v, nueva) = ventana::preguntar(hwnd.0 as isize, &titulo, ancho, alto);
    // SAFETY: consulta del foco de este hilo, el de la ventana.
    v.poner_foco(unsafe { GetFocus() } == hwnd);
    if nueva {
        repintar(hwnd);
    }
    let raiz = Nodo::de(&v, CLAVE_RAIZ);
    // SAFETY: la ventana es la del WndProc y el proveedor vive durante la
    // llamada; UI Automation toma sus propias referencias.
    Some(unsafe { (u.devolver)(hwnd, wparam, lparam, raiz.as_raw()) })
}

// --- Los avisos, desde su hilo ---------------------------------------------------

/// Los fotogramas con avisos que esperan. Con un lector colgado se llena y
/// los demas se pierden.
const COLA_DE_AVISOS: usize = 64;

fn mandar_avisos(v: &Arc<Ventana>, avisos: Vec<Aviso>) {
    type Cola = SyncSender<(Arc<Ventana>, Vec<Aviso>)>;
    static COLA: OnceLock<Option<Cola>> = OnceLock::new();
    let cola = COLA.get_or_init(|| {
        let (envia, recibe) = sync_channel::<(Arc<Ventana>, Vec<Aviso>)>(COLA_DE_AVISOS);
        std::thread::Builder::new()
            .name("pindesk-narrador".into())
            .spawn(move || {
                // SAFETY: COM de este hilo, que vive lo que el proceso.
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                }
                for (v, avisos) in recibe {
                    for a in avisos {
                        if !v.viva() {
                            break;
                        }
                        avisar(&v, a);
                    }
                }
            })
            .ok()
            .map(|_| envia)
    });
    if let Some(c) = cola {
        let _ = c.try_send((v.clone(), avisos));
    }
}

/// Un aviso a UI Automation. Los fallos (el elemento ya no esta, el lector
/// se fue) no le importan a nadie.
fn avisar(v: &Arc<Ventana>, a: Aviso) {
    let Some(u) = uia() else {
        return;
    };
    let foto = v.foto();
    let evento = |clave: u64, que: UIA_EVENT_ID| {
        let n = Nodo::de(v, clave);
        // SAFETY: el proveedor vive durante la llamada.
        unsafe {
            let _ = (u.evento)(n.as_raw(), que.0);
        }
    };
    let propiedad = |clave: u64, que: UIA_PROPERTY_ID, valor: VARIANT| {
        let n = Nodo::de(v, clave);
        let antes = VARIANT::default();
        // SAFETY: el proveedor y los dos `VARIANT` viven durante la llamada,
        // que no los libera.
        unsafe {
            let _ = (u.propiedad)(n.as_raw(), que.0, prestar(&antes), prestar(&valor));
        }
    };
    match a {
        Aviso::Foco(k) => evento(k, UIA_AutomationFocusChangedEventId),
        Aviso::Vivo(k) => evento(k, UIA_LiveRegionChangedEventId),
        Aviso::Texto(k) => {
            evento(k, UIA_Text_TextChangedEventId);
            if let Some(e) = foto.de(k) {
                propiedad(k, UIA_ValueValuePropertyId, valor_de(e).as_str().into());
            }
        }
        Aviso::Rayita(k) => evento(k, UIA_Text_TextSelectionChangedEventId),
        Aviso::Hijos(k) => {
            let n = Nodo::de(v, k);
            let mut id = id_de(k);
            // SAFETY: el proveedor y el identificador viven durante la llamada.
            unsafe {
                let _ = (u.hijos)(
                    n.as_raw(),
                    StructureChangeType_ChildrenInvalidated.0,
                    id.as_mut_ptr(),
                    id.len() as i32,
                );
            }
        }
        Aviso::Nombre(k) => {
            if let Some(e) = foto.de(k) {
                propiedad(k, UIA_NamePropertyId, e.nombre.as_str().into());
            }
        }
        Aviso::Valor(k) => {
            if let Some(e) = foto.de(k) {
                propiedad(k, UIA_ValueValuePropertyId, valor_de(e).as_str().into());
            }
        }
        Aviso::Marcado(k) => {
            if let Some(m) = foto.de(k).and_then(|e| e.marcado) {
                propiedad(k, UIA_ToggleToggleStatePropertyId, estado(m).0.into());
            }
        }
        Aviso::Elegido(k) => {
            if let Some(si) = foto.de(k).and_then(|e| e.elegido) {
                propiedad(k, UIA_SelectionItemIsSelectedPropertyId, si.into());
                if si {
                    evento(k, UIA_SelectionItem_ElementSelectedEventId);
                }
            }
        }
        Aviso::Desactivado(k) => {
            if let Some(e) = foto.de(k) {
                propiedad(k, UIA_IsEnabledPropertyId, (!e.desactivado).into());
            }
        }
    }
}

// --- Los objetos que ve el lector --------------------------------------------------

fn no_esta() -> Error {
    Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTAVAILABLE as i32))
}

fn no_se_puede() -> Error {
    Error::from_hresult(HRESULT(UIA_E_INVALIDOPERATION as i32))
}

fn estado(marcado: bool) -> ToggleState {
    if marcado {
        ToggleState_On
    } else {
        ToggleState_Off
    }
}

fn id_de(clave: u64) -> [i32; 3] {
    [
        UiaAppendRuntimeId as i32,
        (clave >> 32) as i32,
        clave as i32,
    ]
}

/// Lo escrito en una caja, o el valor que diga. De una clave, nada.
fn valor_de(e: &Elemento) -> String {
    match (&e.escrito, &e.valor) {
        _ if e.papel == Papel::Clave => String::new(),
        (Some(t), _) => t.texto.clone(),
        (None, Some(v)) => v.clone(),
        _ => String::new(),
    }
}

/// Un vector de COM con lo que haya en `de`. Quien lo recibe lo libera.
fn vector<T>(tipo: VARENUM, de: &[T], puntero: impl Fn(&T) -> *const c_void) -> *mut SAFEARRAY {
    let Ok(n) = u32::try_from(de.len()) else {
        return std::ptr::null_mut();
    };
    // SAFETY: vector nuevo de `n` elementos de `tipo`; cada uno se copia (con
    // su referencia, si es una interfaz) desde un puntero vivo, en un indice
    // que cabe. Si algo falla se destruye entero.
    unsafe {
        let v = SafeArrayCreateVector(tipo, 0, n);
        if v.is_null() {
            return v;
        }
        for (i, x) in de.iter().enumerate() {
            let i = i as i32;
            if SafeArrayPutElement(v, &i, puntero(x)).is_err() {
                let _ = SafeArrayDestroy(v);
                return std::ptr::null_mut();
            }
        }
        v
    }
}

fn vector_de_interfaces(de: &[IUnknown]) -> *mut SAFEARRAY {
    vector(VT_UNKNOWN, de, |u| u.as_raw())
}

/// **Las tres interfaces de siempre, con las salidas a la vista.** Las del
/// crate `windows` no dejan escribir un puntero nulo cuando «no hay» (un
/// elemento sin padre, la ventana sin foco): la salida se quedaria con lo que
/// trajera, y quien llame y no la haya puesto a cero se iria a un puntero
/// cualquiera. Aqui se pone a nulo siempre, antes que nada. Mismos
/// identificadores y mismo orden que en `UIAutomationCore.h`.
mod crudas {
    use super::{HRESULT, IUnknown, SAFEARRAY, UiaRect, VARIANT, c_void};
    use windows::core::{IUnknown_Vtbl, interface};

    pub type Salida = *mut *mut c_void;

    #[interface("d6dd68d1-86fd-4332-8666-9abedea2d24c")]
    pub unsafe trait ISencillo: IUnknown {
        pub unsafe fn opciones(&self, sale: *mut i32) -> HRESULT;
        pub unsafe fn patron(&self, cual: i32, sale: Salida) -> HRESULT;
        pub unsafe fn propiedad(&self, cual: i32, sale: *mut VARIANT) -> HRESULT;
        pub unsafe fn anfitrion(&self, sale: Salida) -> HRESULT;
    }

    #[interface("f7063da8-8359-439c-9297-bbc5299a7d87")]
    pub unsafe trait IFragmento: IUnknown {
        pub unsafe fn ir(&self, hacia: i32, sale: Salida) -> HRESULT;
        pub unsafe fn identificador(&self, sale: *mut *mut SAFEARRAY) -> HRESULT;
        pub unsafe fn caja(&self, sale: *mut UiaRect) -> HRESULT;
        pub unsafe fn raices_de_dentro(&self, sale: *mut *mut SAFEARRAY) -> HRESULT;
        pub unsafe fn enfocar(&self) -> HRESULT;
        pub unsafe fn raiz(&self, sale: Salida) -> HRESULT;
    }

    #[interface("620ce2a5-ab8f-40a9-86cb-de3c75599b58")]
    pub unsafe trait IRaiz: IUnknown {
        pub unsafe fn en_el_punto(&self, x: f64, y: f64, sale: Salida) -> HRESULT;
        pub unsafe fn con_foco(&self, sale: Salida) -> HRESULT;
    }
}

use crudas::{IFragmento, IFragmento_Impl, IRaiz, IRaiz_Impl, ISencillo, ISencillo_Impl, Salida};

/// Escribe en la salida de COM `vacio` y despues, si lo hay, lo que da
/// `que`.
///
/// # Safety
/// `sale` es nulo o la salida que da quien llama, valida para escribir un
/// `T` (sin nada dentro que haya que soltar).
unsafe fn salir<T>(sale: *mut T, vacio: T, que: impl FnOnce() -> Resultado<T>) -> HRESULT {
    if sale.is_null() {
        return E_POINTER;
    }
    // SAFETY: lo de arriba; `write` no suelta lo que hubiera.
    unsafe { sale.write(vacio) };
    match que() {
        Ok(x) => {
            // SAFETY: lo mismo; `vacio` no tiene nada que soltar.
            unsafe { sale.write(x) };
            S_OK
        }
        Err(e) => e.code(),
    }
}

/// Como [`salir`], para una interfaz: sin ella, nulo y bien.
///
/// # Safety
/// La de [`salir`].
unsafe fn dar<I: Interface>(sale: Salida, que: impl FnOnce() -> Resultado<Option<I>>) -> HRESULT {
    // SAFETY: la obligacion pasa a quien llama; la referencia tambien.
    unsafe {
        salir(sale, std::ptr::null_mut(), || {
            Ok(que()?.map_or(std::ptr::null_mut(), Interface::into_raw))
        })
    }
}

/// **Un elemento de una ventana**, para el lector.
#[implement(
    ISencillo,
    IFragmento,
    IRaiz,
    IInvokeProvider,
    IToggleProvider,
    ISelectionItemProvider,
    ISelectionProvider,
    IValueProvider,
    IScrollItemProvider,
    ITextProvider,
    IGridProvider,
    IGridItemProvider,
    ITableProvider,
    ITableItemProvider
)]
struct Nodo {
    v: Arc<Ventana>,
    clave: u64,
}

impl Nodo {
    fn de(v: &Arc<Ventana>, clave: u64) -> ISencillo {
        Nodo {
            v: v.clone(),
            clave,
        }
        .into()
    }

    fn fragmento(&self, clave: u64) -> IFragmento {
        Nodo {
            v: self.v.clone(),
            clave,
        }
        .into()
    }

    /// El arbol de ahora; si hacia rato que no se preguntaba, que se vuelva
    /// a apuntar.
    fn foto(&self) -> Resultado<Arc<Arbol>> {
        if !self.v.viva() {
            return Err(no_esta());
        }
        if self.v.tocar() {
            repintar(hwnd_de(&self.v));
        }
        Ok(self.v.foto())
    }

    fn con<R>(&self, f: impl FnOnce(&Arbol, &Elemento) -> R) -> Resultado<R> {
        let foto = self.foto()?;
        let e = foto.de(self.clave).ok_or_else(no_esta)?;
        Ok(f(&foto, e))
    }

    fn pedir(&self, p: Pedido) -> Resultado<()> {
        let apagado = self.con(|_, e| e.desactivado)?;
        if apagado {
            return Err(Error::from_hresult(HRESULT(UIA_E_ELEMENTNOTENABLED as i32)));
        }
        if !self.v.pedir(self.clave, p) {
            return Err(no_se_puede());
        }
        // SAFETY: deja un mensaje en la cola de la ventana, sin punteros.
        unsafe { PostMessageW(Some(hwnd_de(&self.v)), MSG_PEDIDO, WPARAM(0), LPARAM(0)) }
    }

    /// La tabla donde esta la celda.
    fn tabla(&self) -> Resultado<u64> {
        let foto = self.foto()?;
        let mut k = self.clave;
        for _ in 0..16 {
            match foto.padre(k) {
                Some(p) if p.papel == Papel::Tabla => return Ok(p.clave),
                Some(p) => k = p.clave,
                None => break,
            }
        }
        Err(no_se_puede())
    }

    /// Las cabeceras a la vista de una tabla (todas, o las de una columna).
    fn cabeceras(&self, tabla: u64, columna: Option<u32>) -> Resultado<*mut SAFEARRAY> {
        let foto = self.foto()?;
        let v: Vec<IUnknown> = celdas(&foto, tabla)
            .filter(|e| e.papel == Papel::CabeceraDeColumna)
            .filter(|e| columna.is_none() || e.celda.map(|c| c.1) == columna)
            .filter_map(|e| Nodo::de(&self.v, e.clave).cast().ok())
            .collect();
        Ok(vector_de_interfaces(&v))
    }

    fn trozo(&self, desde: usize, hasta: usize) -> ITextRangeProvider {
        Trozo {
            v: self.v.clone(),
            clave: self.clave,
            desde: AtomicUsize::new(desde),
            hasta: AtomicUsize::new(hasta),
        }
        .into()
    }
}

/// Las celdas de una tabla, tambien las que cuelgan de una fila.
fn celdas(foto: &Arbol, tabla: u64) -> impl Iterator<Item = &Elemento> {
    foto.elementos().iter().filter(move |e| {
        e.celda.is_some() && {
            let mut k = e.clave;
            let mut dentro = false;
            for _ in 0..16 {
                match foto.padre(k) {
                    Some(p) if p.papel == Papel::Tabla => {
                        dentro = p.clave == tabla;
                        break;
                    }
                    Some(p) => k = p.clave,
                    None => break,
                }
            }
            dentro
        }
    })
}

fn tipo_de(p: Papel) -> UIA_CONTROLTYPE_ID {
    match p {
        Papel::Ventana | Papel::Dialogo => UIA_WindowControlTypeId,
        Papel::Grupo => UIA_GroupControlTypeId,
        Papel::BarraDeHerramientas => UIA_ToolBarControlTypeId,
        Papel::Boton => UIA_ButtonControlTypeId,
        Papel::Casilla => UIA_CheckBoxControlTypeId,
        Papel::Opcion => UIA_RadioButtonControlTypeId,
        Papel::Pestana => UIA_TabItemControlTypeId,
        Papel::Lista => UIA_ListControlTypeId,
        Papel::Fila => UIA_ListItemControlTypeId,
        Papel::Menu => UIA_MenuControlTypeId,
        Papel::EntradaDeMenu => UIA_MenuItemControlTypeId,
        Papel::Cuadro | Papel::Clave => UIA_EditControlTypeId,
        Papel::Enlace => UIA_HyperlinkControlTypeId,
        Papel::Imagen => UIA_ImageControlTypeId,
        Papel::Titulo | Papel::Texto | Papel::Aviso => UIA_TextControlTypeId,
        Papel::Tabla => UIA_TableControlTypeId,
        Papel::Celda => UIA_DataItemControlTypeId,
        Papel::CabeceraDeColumna => UIA_HeaderItemControlTypeId,
        Papel::Documento => UIA_PaneControlTypeId,
    }
}

/// Lo que sabe hacer un elemento, en patrones de UI Automation.
fn sabe(foto: &Arbol, e: &Elemento, patron: UIA_PATTERN_ID) -> bool {
    let excluyente = matches!(e.papel, Papel::Opcion | Papel::Pestana);
    match patron {
        UIA_InvokePatternId => {
            e.punto.is_some() && e.marcado.is_none() && !excluyente && !e.papel.se_escribe()
        }
        UIA_TogglePatternId => e.marcado.is_some(),
        UIA_SelectionItemPatternId => excluyente || e.elegido.is_some(),
        UIA_SelectionPatternId => {
            e.papel.agrupa()
                && e.hijos
                    .iter()
                    .any(|h| foto.elementos()[*h].elegido.is_some())
        }
        UIA_ValuePatternId => e.papel.se_escribe() || e.valor.is_some() || e.escrito.is_some(),
        UIA_ScrollItemPatternId => e.fuera || e.papel == Papel::Fila,
        UIA_TextPatternId => e.escrito.is_some(),
        UIA_GridPatternId | UIA_TablePatternId => e.papel == Papel::Tabla && e.medidas.is_some(),
        UIA_GridItemPatternId | UIA_TableItemPatternId => e.celda.is_some(),
        _ => false,
    }
}

/// Las propiedades de un elemento; vacio, lo que no se sabe.
fn propiedad_de(foto: &Arbol, e: &Elemento, cual: i32, con_foco: bool) -> VARIANT {
    let vacio = VARIANT::default;
    match UIA_PROPERTY_ID(cual) {
        UIA_ControlTypePropertyId => tipo_de(e.papel).0.into(),
        UIA_NamePropertyId => e.nombre.as_str().into(),
        UIA_HelpTextPropertyId | UIA_FullDescriptionPropertyId => {
            e.ayuda.as_deref().map_or_else(vacio, Into::into)
        }
        UIA_AutomationIdPropertyId => format!("{:x}", e.clave).as_str().into(),
        UIA_FrameworkIdPropertyId | UIA_ClassNamePropertyId => "PinDesk".into(),
        UIA_IsEnabledPropertyId => (!e.desactivado).into(),
        UIA_IsKeyboardFocusablePropertyId => (e.papel.se_enfoca() || e.clave == CLAVE_RAIZ).into(),
        UIA_HasKeyboardFocusPropertyId => {
            let suyo = match foto.foco() {
                Some(f) => f.clave == e.clave,
                None => e.clave == CLAVE_RAIZ,
            };
            (con_foco && suyo).into()
        }
        UIA_IsOffscreenPropertyId => e.fuera.into(),
        UIA_IsPasswordPropertyId => (e.papel == Papel::Clave).into(),
        UIA_IsControlElementPropertyId | UIA_IsContentElementPropertyId => true.into(),
        UIA_IsDialogPropertyId => (e.papel == Papel::Dialogo).into(),
        UIA_HeadingLevelPropertyId if e.papel == Papel::Titulo => HeadingLevel1.0.into(),
        UIA_LiveSettingPropertyId => match e.vivo {
            Vivo::No => Off,
            Vivo::Cortes => Polite,
            Vivo::Urgente => Assertive,
        }
        .0
        .into(),
        UIA_PositionInSetPropertyId => e.lugar.map_or_else(vacio, |(n, _)| (n as i32).into()),
        UIA_SizeOfSetPropertyId => e.lugar.map_or_else(vacio, |(_, n)| (n as i32).into()),
        _ => vacio(),
    }
}

impl Nodo {
    /// La ventana de Windows que hay debajo de la raiz.
    fn de_windows(&self) -> Resultado<Option<IUnknown>> {
        if self.clave != CLAVE_RAIZ {
            return Ok(None);
        }
        if !self.v.viva() {
            return Err(no_esta());
        }
        let u = uia().ok_or_else(no_esta)?;
        let mut p = std::ptr::null_mut();
        // SAFETY: salida local; si va bien, `p` trae una referencia que pasa
        // a ser nuestra.
        unsafe {
            (u.anfitrion)(hwnd_de(&self.v), &mut p).ok()?;
            Ok((!p.is_null()).then(|| IUnknown::from_raw(p)))
        }
    }

    fn rectangulo(&self) -> Resultado<UiaRect> {
        // La raiz es la ventana: ya lo sabe UI Automation.
        if self.clave == CLAVE_RAIZ {
            return Ok(UiaRect::default());
        }
        let c = self.con(|_, e| e.caja)?;
        let o = en_pantalla(hwnd_de(&self.v), 0.0, 0.0);
        Ok(UiaRect {
            left: f64::from(o.x) + f64::from(c.x),
            top: f64::from(o.y) + f64::from(c.y),
            width: f64::from(c.ancho),
            height: f64::from(c.alto),
        })
    }
}

// SAFETY (los tres): `sale` es la salida que da UI Automation, y `salir` y
// `dar` miran que no sea nula; nada mas de lo que mandan se toma por bueno.
impl ISencillo_Impl for Nodo_Impl {
    unsafe fn opciones(&self, sale: *mut i32) -> HRESULT {
        // Sin `UseComThreading`: llaman desde sus hilos, no por el nuestro.
        // SAFETY: la del bloque.
        unsafe { salir(sale, 0, || Ok(ProviderOptions_ServerSideProvider.0)) }
    }

    unsafe fn patron(&self, cual: i32, sale: Salida) -> HRESULT {
        // El mismo objeto sabe de todos: UI Automation le pide luego la
        // interfaz que toca.
        // SAFETY: la del bloque.
        unsafe {
            dar(sale, || {
                let si = self.con(|foto, e| sabe(foto, e, UIA_PATTERN_ID(cual)))?;
                Ok(si.then(|| Nodo::de(&self.v, self.clave)))
            })
        }
    }

    unsafe fn propiedad(&self, cual: i32, sale: *mut VARIANT) -> HRESULT {
        let con_foco = self.v.con_foco();
        // SAFETY: la del bloque.
        unsafe {
            salir(sale, VARIANT::default(), || {
                self.con(|foto, e| propiedad_de(foto, e, cual, con_foco))
            })
        }
    }

    unsafe fn anfitrion(&self, sale: Salida) -> HRESULT {
        // SAFETY: la del bloque.
        unsafe { dar(sale, || self.de_windows()) }
    }
}

impl IFragmento_Impl for Nodo_Impl {
    unsafe fn ir(&self, hacia: i32, sale: Salida) -> HRESULT {
        // SAFETY: la del bloque.
        unsafe {
            dar(sale, || {
                let foto = self.foto()?;
                let k = self.clave;
                let otro = match NavigateDirection(hacia) {
                    NavigateDirection_Parent => foto.padre(k),
                    NavigateDirection_NextSibling => foto.siguiente(k),
                    NavigateDirection_PreviousSibling => foto.anterior(k),
                    NavigateDirection_FirstChild => foto.primer_hijo(k),
                    NavigateDirection_LastChild => foto.ultimo_hijo(k),
                    _ => None,
                };
                Ok(otro.map(|e| self.fragmento(e.clave)))
            })
        }
    }

    unsafe fn identificador(&self, sale: *mut *mut SAFEARRAY) -> HRESULT {
        // SAFETY: la del bloque.
        unsafe {
            salir(sale, std::ptr::null_mut(), || {
                // El de la raiz lo pone UI Automation con el de su ventana.
                if self.clave == CLAVE_RAIZ {
                    return Ok(std::ptr::null_mut());
                }
                Ok(vector(VT_I4, &id_de(self.clave), |i| {
                    std::ptr::from_ref(i).cast()
                }))
            })
        }
    }

    unsafe fn caja(&self, sale: *mut UiaRect) -> HRESULT {
        // SAFETY: la del bloque.
        unsafe { salir(sale, UiaRect::default(), || self.rectangulo()) }
    }

    unsafe fn raices_de_dentro(&self, sale: *mut *mut SAFEARRAY) -> HRESULT {
        // SAFETY: la del bloque.
        unsafe { salir(sale, std::ptr::null_mut(), || Ok(std::ptr::null_mut())) }
    }

    unsafe fn enfocar(&self) -> HRESULT {
        self.pedir(Pedido::Foco).into()
    }

    unsafe fn raiz(&self, sale: Salida) -> HRESULT {
        // SAFETY: la del bloque.
        unsafe {
            dar(sale, || {
                self.fragmento(CLAVE_RAIZ).cast::<IRaiz>().map(Some)
            })
        }
    }
}

impl IRaiz_Impl for Nodo_Impl {
    unsafe fn en_el_punto(&self, x: f64, y: f64, sale: Salida) -> HRESULT {
        // SAFETY: la del bloque.
        unsafe {
            dar(sale, || {
                let foto = self.foto()?;
                let o = en_pantalla(hwnd_de(&self.v), 0.0, 0.0);
                let e = foto.en((x - f64::from(o.x)) as f32, (y - f64::from(o.y)) as f32);
                Ok(Some(self.fragmento(e.clave)))
            })
        }
    }

    unsafe fn con_foco(&self, sale: Salida) -> HRESULT {
        // SAFETY: la del bloque.
        unsafe {
            dar(sale, || {
                let foto = self.foto()?;
                let f = foto.foco().filter(|_| self.v.con_foco());
                Ok(f.map(|f| self.fragmento(f.clave)))
            })
        }
    }
}

impl IInvokeProvider_Impl for Nodo_Impl {
    fn Invoke(&self) -> Resultado<()> {
        self.pedir(Pedido::Pulsar)
    }
}

impl IToggleProvider_Impl for Nodo_Impl {
    fn Toggle(&self) -> Resultado<()> {
        self.pedir(Pedido::Pulsar)
    }

    fn ToggleState(&self) -> Resultado<ToggleState> {
        self.con(|_, e| e.marcado.map_or(ToggleState_Indeterminate, estado))
    }
}

impl ISelectionItemProvider_Impl for Nodo_Impl {
    fn Select(&self) -> Resultado<()> {
        if self.con(|_, e| e.elegido == Some(true))? {
            return Ok(());
        }
        self.pedir(Pedido::Pulsar)
    }

    fn AddToSelection(&self) -> Resultado<()> {
        self.Select()
    }

    fn RemoveFromSelection(&self) -> Resultado<()> {
        Err(no_se_puede())
    }

    fn IsSelected(&self) -> Resultado<BOOL> {
        self.con(|_, e| (e.elegido == Some(true)).into())
    }

    fn SelectionContainer(&self) -> Resultado<IRawElementProviderSimple> {
        let padre = self.foto()?.padre(self.clave).ok_or_else(no_esta)?.clave;
        Nodo::de(&self.v, padre).cast()
    }
}

impl ISelectionProvider_Impl for Nodo_Impl {
    fn GetSelection(&self) -> Resultado<*mut SAFEARRAY> {
        let elegidos = self.con(|foto, e| {
            e.hijos
                .iter()
                .filter_map(|h| foto.elementos().get(*h))
                .filter(|h| h.elegido == Some(true))
                .filter_map(|h| Nodo::de(&self.v, h.clave).cast().ok())
                .collect::<Vec<IUnknown>>()
        })?;
        Ok(vector_de_interfaces(&elegidos))
    }

    fn CanSelectMultiple(&self) -> Resultado<BOOL> {
        Ok(false.into())
    }

    fn IsSelectionRequired(&self) -> Resultado<BOOL> {
        Ok(false.into())
    }
}

impl IValueProvider_Impl for Nodo_Impl {
    fn SetValue(&self, valor: &PCWSTR) -> Resultado<()> {
        let foto = self.foto()?;
        foto.de(self.clave).ok_or_else(no_esta)?;
        if !admite_escribir(&self.v, &foto, self.clave) {
            return Err(no_se_puede());
        }
        if valor.is_null() {
            return Err(Error::from_hresult(E_INVALIDARG));
        }
        // SAFETY: cadena terminada en cero que da UI Automation, viva durante
        // la llamada. Lo que no sea UTF-16 bueno sale como el signo de duda.
        let t = String::from_utf16_lossy(unsafe { valor.as_wide() });
        self.pedir(Pedido::Escribir(t))
    }

    fn Value(&self) -> Resultado<BSTR> {
        self.con(|_, e| BSTR::from(valor_de(e)))
    }

    fn IsReadOnly(&self) -> Resultado<BOOL> {
        self.con(|_, e| (!e.papel.se_escribe() || e.punto.is_none() || e.desactivado).into())
    }
}

impl IScrollItemProvider_Impl for Nodo_Impl {
    fn ScrollIntoView(&self) -> Resultado<()> {
        if self.con(|_, e| e.fuera)? {
            self.pedir(Pedido::Ver)
        } else {
            Ok(())
        }
    }
}

impl IGridProvider_Impl for Nodo_Impl {
    fn GetItem(&self, fila: i32, columna: i32) -> Resultado<IRawElementProviderSimple> {
        let foto = self.foto()?;
        let (Ok(f), Ok(c)) = (u32::try_from(fila), u32::try_from(columna)) else {
            return Err(Error::from_hresult(E_INVALIDARG));
        };
        // De las que no se ven no hay elemento.
        celdas(&foto, self.clave)
            .find(|e| e.celda == Some((f, c)))
            .ok_or_else(|| Error::from_hresult(E_INVALIDARG))
            .and_then(|e| Nodo::de(&self.v, e.clave).cast())
    }

    fn RowCount(&self) -> Resultado<i32> {
        self.con(|_, e| e.medidas.map_or(0, |m| m.0 as i32))
    }

    fn ColumnCount(&self) -> Resultado<i32> {
        self.con(|_, e| e.medidas.map_or(0, |m| m.1 as i32))
    }
}

impl IGridItemProvider_Impl for Nodo_Impl {
    fn Row(&self) -> Resultado<i32> {
        self.con(|_, e| e.celda.map_or(0, |c| c.0 as i32))
    }

    fn Column(&self) -> Resultado<i32> {
        self.con(|_, e| e.celda.map_or(0, |c| c.1 as i32))
    }

    fn RowSpan(&self) -> Resultado<i32> {
        Ok(1)
    }

    fn ColumnSpan(&self) -> Resultado<i32> {
        Ok(1)
    }

    fn ContainingGrid(&self) -> Resultado<IRawElementProviderSimple> {
        Nodo::de(&self.v, self.tabla()?).cast()
    }
}

impl ITableProvider_Impl for Nodo_Impl {
    fn GetRowHeaders(&self) -> Resultado<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn GetColumnHeaders(&self) -> Resultado<*mut SAFEARRAY> {
        self.cabeceras(self.clave, None)
    }

    fn RowOrColumnMajor(&self) -> Resultado<RowOrColumnMajor> {
        Ok(RowOrColumnMajor_RowMajor)
    }
}

impl ITableItemProvider_Impl for Nodo_Impl {
    fn GetRowHeaderItems(&self) -> Resultado<*mut SAFEARRAY> {
        Ok(std::ptr::null_mut())
    }

    fn GetColumnHeaderItems(&self) -> Resultado<*mut SAFEARRAY> {
        let columna = self.con(|_, e| e.celda.map(|c| c.1))?;
        match columna {
            Some(c) => self.cabeceras(self.tabla()?, Some(c)),
            None => Ok(std::ptr::null_mut()),
        }
    }
}

impl ITextProvider_Impl for Nodo_Impl {
    fn GetSelection(&self) -> Resultado<*mut SAFEARRAY> {
        let (a, b) = self
            .con(|_, e| {
                e.escrito.as_ref().map(|t| {
                    if t.elegido.0 == t.elegido.1 {
                        (t.cursor, t.cursor)
                    } else {
                        t.elegido
                    }
                })
            })?
            .ok_or_else(no_se_puede)?;
        Ok(vector_de_interfaces(&[self.trozo(a, b).cast()?]))
    }

    fn GetVisibleRanges(&self) -> Resultado<*mut SAFEARRAY> {
        Ok(vector_de_interfaces(&[self.DocumentRange()?.cast()?]))
    }

    fn RangeFromChild(&self, _: Ref<IRawElementProviderSimple>) -> Resultado<ITextRangeProvider> {
        Err(Error::from_hresult(E_INVALIDARG))
    }

    fn RangeFromPoint(&self, _: &UiaPoint) -> Resultado<ITextRangeProvider> {
        // Que letra hay debajo no se apunta: donde esta la rayita.
        let i = self.con(|_, e| e.escrito.as_ref().map_or(0, |t| t.cursor))?;
        Ok(self.trozo(i, i))
    }

    fn DocumentRange(&self) -> Resultado<ITextRangeProvider> {
        let n = self.con(|_, e| e.escrito.as_ref().map_or(0, |t| t.texto.len()))?;
        Ok(self.trozo(0, n))
    }

    fn SupportedTextSelection(&self) -> Resultado<SupportedTextSelection> {
        Ok(SupportedTextSelection_Single)
    }
}

/// **Un trozo de lo escrito en una caja**, por donde el lector se mueve
/// letra a letra. Lo escrito puede haber cambiado desde que lo pidio: las
/// puntas se ajustan a lo que hay en cada llamada.
#[implement(ITextRangeProvider)]
struct Trozo {
    v: Arc<Ventana>,
    clave: u64,
    desde: AtomicUsize,
    hasta: AtomicUsize,
}

fn unidad_de(u: TextUnit) -> Unidad {
    match u {
        TextUnit_Character => Unidad::Letra,
        TextUnit_Format | TextUnit_Word => Unidad::Palabra,
        TextUnit_Line | TextUnit_Paragraph => Unidad::Renglon,
        _ => Unidad::Todo,
    }
}

impl Trozo {
    /// Lo escrito ahora y las puntas dentro de ello.
    fn ahora(&self) -> Resultado<(String, usize, usize)> {
        if !self.v.viva() {
            return Err(no_esta());
        }
        let foto = self.v.foto();
        let t = foto
            .de(self.clave)
            .and_then(|e| e.escrito.as_ref())
            .ok_or_else(no_esta)?
            .texto
            .clone();
        let en = |a: &AtomicUsize| texto::unidad_en(&t, a.load(Ordering::Relaxed), Unidad::Letra).0;
        let (a, b) = (en(&self.desde), en(&self.hasta));
        Ok((t, a, b.max(a)))
    }

    fn poner(&self, desde: usize, hasta: usize) {
        self.desde.store(desde, Ordering::Relaxed);
        self.hasta.store(hasta, Ordering::Relaxed);
    }

    fn otro(&self, desde: usize, hasta: usize) -> ITextRangeProvider {
        Trozo {
            v: self.v.clone(),
            clave: self.clave,
            desde: AtomicUsize::new(desde),
            hasta: AtomicUsize::new(hasta),
        }
        .into()
    }
}

/// Las puntas de otro trozo, que tiene que ser uno de los nuestros y de la
/// misma caja: comparar con otro no quiere decir nada.
fn puntas(de: Ref<ITextRangeProvider>, nuestro: &Trozo) -> Resultado<(usize, usize)> {
    let otro = de.ok()?.cast_object_ref::<Trozo>()?;
    if otro.clave != nuestro.clave || !Arc::ptr_eq(&otro.v, &nuestro.v) {
        return Err(Error::from_hresult(E_INVALIDARG));
    }
    let (_, a, b) = otro.ahora()?;
    Ok((a, b))
}

impl ITextRangeProvider_Impl for Trozo_Impl {
    fn Clone(&self) -> Resultado<ITextRangeProvider> {
        let (_, a, b) = self.ahora()?;
        Ok(self.otro(a, b))
    }

    fn Compare(&self, con: Ref<ITextRangeProvider>) -> Resultado<BOOL> {
        let (_, a, b) = self.ahora()?;
        Ok((puntas(con, self)? == (a, b)).into())
    }

    fn CompareEndpoints(
        &self,
        mia: TextPatternRangeEndpoint,
        con: Ref<ITextRangeProvider>,
        suya: TextPatternRangeEndpoint,
    ) -> Resultado<i32> {
        let (_, a, b) = self.ahora()?;
        let (c, d) = puntas(con, self)?;
        let punta = |cual, ini: usize, fin: usize| {
            if cual == TextPatternRangeEndpoint_Start {
                ini
            } else {
                fin
            }
        };
        Ok(punta(mia, a, b).cmp(&punta(suya, c, d)) as i32)
    }

    fn ExpandToEnclosingUnit(&self, unidad: TextUnit) -> Resultado<()> {
        let (t, a, _) = self.ahora()?;
        let (a, b) = texto::unidad_en(&t, a, unidad_de(unidad));
        self.poner(a, b);
        Ok(())
    }

    fn FindAttribute(
        &self,
        _: UIA_TEXTATTRIBUTE_ID,
        _: &VARIANT,
        _: BOOL,
    ) -> Resultado<ITextRangeProvider> {
        Err(no_se_puede())
    }

    fn FindText(&self, que: &BSTR, atras: BOOL, sin: BOOL) -> Resultado<ITextRangeProvider> {
        let (t, a, b) = self.ahora()?;
        let que = String::from_utf16_lossy(que);
        texto::buscar(&t, (a, b), &que, atras.as_bool(), sin.as_bool())
            .map(|(a, b)| self.otro(a, b))
            .ok_or_else(no_se_puede)
    }

    fn GetAttributeValue(&self, cual: UIA_TEXTATTRIBUTE_ID) -> Resultado<VARIANT> {
        if cual == UIA_IsReadOnlyAttributeId {
            return Ok(false.into());
        }
        let u = uia().ok_or_else(no_se_puede)?;
        let mut p = std::ptr::null_mut();
        // SAFETY: salida local; si va bien, la referencia es nuestra.
        unsafe {
            (u.no_se)(&mut p).ok()?;
            if p.is_null() {
                return Err(no_se_puede());
            }
            Ok(IUnknown::from_raw(p).into())
        }
    }

    fn GetBoundingRectangles(&self) -> Resultado<*mut SAFEARRAY> {
        let (_, a, b) = self.ahora()?;
        if a == b {
            return Ok(vector::<f64>(VT_R8, &[], |_| std::ptr::null()));
        }
        // Donde cae cada letra no se apunta: la caja entera.
        let foto = self.v.foto();
        let c = foto.de(self.clave).ok_or_else(no_esta)?.caja;
        let o = en_pantalla(hwnd_de(&self.v), c.x, c.y);
        let r = [
            f64::from(o.x),
            f64::from(o.y),
            f64::from(c.ancho),
            f64::from(c.alto),
        ];
        Ok(vector(VT_R8, &r, |x| std::ptr::from_ref(x).cast()))
    }

    fn GetEnclosingElement(&self) -> Resultado<IRawElementProviderSimple> {
        Nodo::de(&self.v, self.clave).cast()
    }

    fn GetText(&self, tope: i32) -> Resultado<BSTR> {
        let (t, a, b) = self.ahora()?;
        let trozo: Vec<u16> = t.get(a..b).unwrap_or("").encode_utf16().collect();
        let n = usize::try_from(tope)
            .unwrap_or(trozo.len())
            .min(trozo.len());
        Ok(BSTR::from_wide(&trozo[..n]))
    }

    fn Move(&self, unidad: TextUnit, cuantos: i32) -> Resultado<i32> {
        let (t, a, b) = self.ahora()?;
        let (a, b, dados) = texto::mover_trozo(&t, (a, b), unidad_de(unidad), cuantos);
        self.poner(a, b);
        Ok(dados)
    }

    fn MoveEndpointByUnit(
        &self,
        cual: TextPatternRangeEndpoint,
        unidad: TextUnit,
        cuantos: i32,
    ) -> Resultado<i32> {
        let (t, a, b) = self.ahora()?;
        if cual == TextPatternRangeEndpoint_Start {
            let (a, n) = texto::mover(&t, a, unidad_de(unidad), cuantos);
            self.poner(a, b.max(a));
            Ok(n)
        } else {
            let (b, n) = texto::mover(&t, b, unidad_de(unidad), cuantos);
            self.poner(a.min(b), b);
            Ok(n)
        }
    }

    fn MoveEndpointByRange(
        &self,
        cual: TextPatternRangeEndpoint,
        con: Ref<ITextRangeProvider>,
        suya: TextPatternRangeEndpoint,
    ) -> Resultado<()> {
        let (_, a, b) = self.ahora()?;
        let (c, d) = puntas(con, self)?;
        let a_donde = if suya == TextPatternRangeEndpoint_Start {
            c
        } else {
            d
        };
        if cual == TextPatternRangeEndpoint_Start {
            self.poner(a_donde, b.max(a_donde));
        } else {
            self.poner(a.min(a_donde), a_donde);
        }
        Ok(())
    }

    fn Select(&self) -> Resultado<()> {
        Err(no_se_puede())
    }

    fn AddToSelection(&self) -> Resultado<()> {
        Err(no_se_puede())
    }

    fn RemoveFromSelection(&self) -> Resultado<()> {
        Err(no_se_puede())
    }

    fn ScrollIntoView(&self, _: BOOL) -> Resultado<()> {
        Ok(())
    }

    fn GetChildren(&self) -> Resultado<*mut SAFEARRAY> {
        Ok(vector_de_interfaces(&[]))
    }
}

#[cfg(test)]
mod pruebas {
    //! De punta a punta: una ventana de verdad, su bucle, y un cliente de UI
    //! Automation en otro hilo que la recorre y la maneja como el Narrador.

    use super::*;
    use crate::overlay::{VentanaOverlay, bombear_pendientes, tomar_eventos_pendientes};
    use pindesk_accesible::ventana::Capa;
    use pindesk_accesible::{Caja, Zona, apunte, clave};
    use pindesk_geom::Rect;
    use std::time::{Duration, Instant};
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};

    fn pintar(h: isize, marcada: bool, escrito: &str) {
        ventana::empezar(h, Capa::Escena);
        if pindesk_accesible::apuntando() {
            let caja = |y: f32| Caja::nueva(10.0, y, 100.0, 20.0);
            apunte::zona(
                Zona::nueva(Papel::Cuadro, caja(0.0))
                    .clave("caja")
                    .nombre("Mensaje")
                    .escrito(escrito, escrito.len(), (0, 0))
                    .foco(true),
            );
            apunte::zona(
                Zona::nueva(Papel::Clave, caja(30.0))
                    .clave("clave")
                    .nombre("Clave")
                    .valor("secreta"),
            );
            apunte::zona(
                Zona::nueva(Papel::Casilla, caja(60.0))
                    .clave("casilla")
                    .nombre("Con sonido")
                    .marcado(marcada),
            );
            apunte::abrir(
                Zona::nueva(Papel::Lista, Caja::nueva(0.0, 90.0, 200.0, 60.0))
                    .clave("lista")
                    .nombre("Chats"),
            );
            for (i, n) in ["Ana", "Luis"].iter().enumerate() {
                let y = 90.0 + 30.0 * i as f32;
                apunte::zona(
                    Zona::nueva(Papel::Fila, caja(y))
                        .clave(n)
                        .elegido(i == 0)
                        .lugar(i + 1, 2),
                );
                apunte::texto(Caja::nueva(12.0, y + 2.0, 50.0, 14.0), n);
            }
            apunte::zona(
                Zona::nueva(Papel::Fila, caja(400.0))
                    .clave("lejos")
                    .nombre("Lejos")
                    .elegido(false)
                    .fuera(true),
            );
            apunte::cerrar();
        }
        ventana::acabar(Some("Prueba".into()), Some((200.0, 200.0)));
    }

    /// Lo que ve el cliente, y lo que hizo la ventana con ello.
    #[test]
    fn un_cliente_recorre_y_maneja_una_ventana_y_no_ve_las_claves() {
        let area = Rect {
            x: 50,
            y: 60,
            ancho: 200,
            alto: 200,
        };
        let v = VentanaOverlay::nueva_normal(area, "Prueba").expect("ventana");
        v.mostrar();
        let h = v.handle().0 as isize;
        // Sin preguntar no se apunta nada.
        pintar(h, false, "hola");
        assert!(ventana::de(h).is_none());

        let cliente = std::thread::spawn(move || cliente(h));
        let mut marcada = false;
        let mut hechos: Vec<EventoOverlay> = Vec::new();
        let tope = Instant::now() + Duration::from_secs(60);
        while !cliente.is_finished() && Instant::now() < tope {
            bombear_pendientes();
            for (_, e) in tomar_eventos_pendientes() {
                // La casilla: lo que haria la ventana con ese clic.
                if let EventoOverlay::BotonPulsado(p) = e
                    && (60 + 60..60 + 80).contains(&p.y)
                {
                    marcada = !marcada;
                }
                if !matches!(
                    e,
                    EventoOverlay::Pintar
                        | EventoOverlay::Despierta
                        | EventoOverlay::RatonMovido(_)
                ) {
                    hechos.push(e);
                }
            }
            pintar(h, marcada, "hola mundo");
            crate::overlay::esperar_eventos(Some(10));
        }
        assert!(cliente.is_finished(), "el cliente se quedo colgado");
        let visto = match cliente.join() {
            Ok(Some(v)) => v,
            Ok(None) => {
                eprintln!("sin cliente de UI Automation en este equipo");
                return;
            }
            Err(e) => std::panic::resume_unwind(e),
        };
        println!("{visto}");
        assert!(!visto.contains("secreta"));
        assert!(visto.contains("Chats") && visto.contains("Ana") && visto.contains("Luis"));
        assert!(
            visto.contains("valor de la caja: Ok(\"hola mundo\")"),
            "{visto}"
        );
        assert!(visto.contains("casilla: Off -> On"), "{visto}");
        assert!(visto.contains("caja de Ana: 60,150,100,20"), "{visto}");
        assert!(
            hechos.contains(&EventoOverlay::BotonPulsado(Punto { x: 110, y: 160 })),
            "{hechos:?}"
        );
        assert!(hechos.contains(&EventoOverlay::LlevarALaVista(clave("lejos"))));
        assert!(
            hechos.ends_with(&[EventoOverlay::Caracter('ñ'), EventoOverlay::Caracter('u')]),
            "{hechos:?}"
        );
        // Cerrada la ventana, lo que tuviera el lector contesta «ya no esta».
        let suelta = ventana::de(h).expect("se preguntaba por ella");
        let n: IRawElementProviderSimple = Nodo::de(&suelta, clave("Ana")).cast().unwrap();
        drop(v);
        assert!(!suelta.viva());
        // SAFETY: llamadas a un objeto COM propio y vivo.
        unsafe {
            assert!(n.GetPropertyValue(UIA_NamePropertyId).is_err());
            assert!(n.cast::<IInvokeProvider>().unwrap().Invoke().is_err());
        }
    }

    fn cliente(h: isize) -> Option<String> {
        use std::fmt::Write;
        let mut s = String::new();
        // SAFETY: cliente COM corriente en su hilo; punteros que da la API.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let auto: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)
                .inspect_err(|e| eprintln!("CUIAutomation: {e:?}"))
                .ok()?;
            let raiz = auto
                .ElementFromHandle(HWND(h as *mut _))
                .inspect_err(|e| eprintln!("ElementFromHandle: {e:?}"))
                .ok()?;
            // Wine no tiene `RawViewWalker`; buscar entre los hijos, si.
            let todo = auto.CreateTrueCondition().ok()?;
            let hijos_de = |e: &IUIAutomationElement| -> Vec<IUIAutomationElement> {
                let Ok(v) = e.FindAll(TreeScope_Children, &todo) else {
                    return Vec::new();
                };
                (0..v.Length().unwrap_or(0))
                    .filter_map(|i| v.GetElement(i).ok())
                    .collect()
            };
            // La primera pregunta llega antes que el fotograma apuntado.
            let tope = Instant::now() + Duration::from_secs(10);
            while hijos_de(&raiz).is_empty() && Instant::now() < tope {
                std::thread::sleep(Duration::from_millis(30));
            }
            let mut pila = vec![(raiz, 0)];
            while let Some((e, hondo)) = pila.pop() {
                let _ = write!(
                    s,
                    "{}{}|{}",
                    "  ".repeat(hondo),
                    e.CurrentControlType().map(|t| t.0).unwrap_or(0),
                    e.CurrentName().map(|b| b.to_string()).unwrap_or_default()
                );
                s.push('\n');
                pila.extend(hijos_de(&e).into_iter().rev().map(|x| (x, hondo + 1)));
                if e.CurrentName().is_ok_and(|n| n == "Ana")
                    && let Ok(r) = e.CurrentBoundingRectangle()
                {
                    let (w, h) = (r.right - r.left, r.bottom - r.top);
                    let _ = writeln!(s, "caja de Ana: {},{},{w},{h}", r.left, r.top);
                }
            }
            // El cliente de wine no sabe de patrones: a los nuestros, desde
            // este hilo ajeno, que es como los llama UI Automation.
            let v = ventana::de(h)?;
            let nodo = |k: &str| Nodo::de(&v, clave(k));
            let _ = writeln!(s, "valor de la caja: {:?}", {
                let p: IValueProvider = nodo("caja").cast().ok()?;
                p.Value().map(|b| b.to_string())
            });
            let _ = nodo("Ana").cast::<IInvokeProvider>().ok()?.Invoke();
            let _ = nodo("lejos")
                .cast::<IScrollItemProvider>()
                .ok()?
                .ScrollIntoView();
            let p: IToggleProvider = nodo("casilla").cast().ok()?;
            let antes = p.ToggleState().unwrap_or_default();
            let _ = p.Toggle();
            let tope = Instant::now() + Duration::from_secs(5);
            while p.ToggleState().unwrap_or_default() == antes && Instant::now() < tope {
                std::thread::sleep(Duration::from_millis(20));
            }
            let como = |t: ToggleState| if t == ToggleState_On { "On" } else { "Off" };
            let _ = writeln!(
                s,
                "casilla: {} -> {}",
                como(antes),
                como(p.ToggleState().unwrap_or_default())
            );
            // Y escribir en la caja.
            let p: IValueProvider = nodo("caja").cast().ok()?;
            let nuevo: Vec<u16> = "ñu\0".encode_utf16().collect();
            let _ = p.SetValue(PCWSTR(nuevo.as_ptr()));
            std::thread::sleep(Duration::from_millis(200));
        }
        Some(s)
    }

    /// Lo que se lee de una caja, sin cliente: el objeto COM a pelo.
    #[test]
    fn lo_escrito_se_lee_por_palabras_y_lo_raro_no_rompe_nada() {
        let h = 0x7001;
        let (v, _) = ventana::preguntar(h, "", 10.0, 10.0);
        pintar(h, false, "año nuevo");
        let de = |k: u64| -> IRawElementProviderSimple { Nodo::de(&v, k).cast().unwrap() };
        let caja = de(clave("caja"));
        // SAFETY: llamadas a objetos COM propios y vivos.
        unsafe {
            let t: ITextProvider = caja.cast().unwrap();
            let r = t.DocumentRange().unwrap();
            assert_eq!(r.GetText(-1).unwrap(), "año nuevo");
            assert_eq!(r.GetText(3).unwrap(), "año");
            r.ExpandToEnclosingUnit(TextUnit_Word).unwrap();
            assert_eq!(r.GetText(-1).unwrap(), "año ");
            assert_eq!(r.Move(TextUnit_Word, i32::MAX).unwrap(), 1);
            assert_eq!(r.GetText(-1).unwrap(), "nuevo");
            let todo = t.DocumentRange().unwrap();
            assert_eq!(
                todo.CompareEndpoints(
                    TextPatternRangeEndpoint_Start,
                    &r,
                    TextPatternRangeEndpoint_Start
                )
                .unwrap(),
                -1
            );
            assert!(todo.Compare(&todo).unwrap().as_bool());
            assert!(todo.Compare(None).is_err());
            assert!(
                todo.FindText(&BSTR::from("NUEVO"), false, true)
                    .unwrap()
                    .Compare(&r)
                    .unwrap()
                    .as_bool()
            );
            // La clave no tiene ni valor ni texto.
            let c = de(clave("clave"));
            assert_eq!(c.cast::<IValueProvider>().unwrap().Value().unwrap(), "");
            // A pelo: `VariantToBoolean` no esta en wine.
            let si = |que| {
                let v = c.GetPropertyValue(que).unwrap();
                v.Anonymous.Anonymous.Anonymous.boolVal.as_bool()
            };
            assert!(si(UIA_IsPasswordPropertyId) && !si(UIA_IsOffscreenPropertyId));
            assert!(c.GetPatternProvider(UIA_TextPatternId).is_err());
            // Preguntar por lo que no hay, con cualquier cosa.
            let nadie = de(12345);
            assert!(nadie.GetPropertyValue(UIA_NamePropertyId).is_err());
            let f: IRawElementProviderFragment = nadie.cast().unwrap();
            assert!(f.Navigate(NavigateDirection_NextSibling).is_err());
            assert!(f.Navigate(NavigateDirection(99)).is_err());
            // Sin padre: nulo y bien, no lo que trajera la salida.
            let raiz: IFragmento = Nodo::de(&v, CLAVE_RAIZ).cast().unwrap();
            let mut sale = 0xDEAD_usize as *mut c_void;
            assert_eq!(raiz.ir(NavigateDirection_Parent.0, &mut sale), S_OK);
            assert!(sale.is_null());
            assert_eq!(raiz.ir(0, std::ptr::null_mut()), E_POINTER);
            let g: IGridProvider = caja.cast().unwrap();
            assert!(g.GetItem(-1, i32::MAX).is_err());
            assert!(
                caja.GetPropertyValue(UIA_PROPERTY_ID(-7))
                    .unwrap()
                    .is_empty()
            );
            let val: IValueProvider = caja.cast().unwrap();
            assert!(val.SetValue(PCWSTR::null()).is_err());
            // UTF-16 roto: medio par subrogado.
            let roto = [0xD800u16, 0x41, 0];
            let _ = val.SetValue(PCWSTR(roto.as_ptr()));
        }
        ventana::cerrar(h);
    }

    /// Solo se escribe en la caja pedida, y con el foco ya en ella.
    #[test]
    fn lo_que_manda_escribir_el_lector_no_acaba_en_otra_caja() {
        let h = 0x7002;
        poner_los_ganchos();
        let (v, _) = ventana::preguntar(h, "", 10.0, 10.0);
        // Cada caja: su clave, si tiene el foco, si esta fuera y si apagada.
        let foto = |cajas: &[(&str, Papel, bool, bool, bool)]| {
            ventana::empezar(h, Capa::Escena);
            for (i, (k, papel, foco, fuera, apagada)) in cajas.iter().enumerate() {
                apunte::zona(
                    Zona::nueva(*papel, Caja::nueva(0.0, 30.0 * i as f32, 90.0, 20.0))
                        .clave(k)
                        .nombre(*k)
                        .foco(*foco)
                        .fuera(*fuera)
                        .desactivado(*apagada),
                );
            }
            ventana::acabar(None, Some((200.0, 200.0)));
        };
        let hechos = std::cell::RefCell::new(Vec::new());
        let pedir = |k: &str| {
            hechos.borrow_mut().clear();
            atender(&v, clave(k), Pedido::Escribir("hola".into()), &|e| {
                hechos.borrow_mut().push(e)
            });
        };
        let clics = || {
            let h = hechos.borrow();
            assert!(!h.iter().any(|e| matches!(e, EventoOverlay::Caracter(_))));
            h.iter()
                .filter(|e| matches!(e, EventoOverlay::BotonPulsado(_)))
                .count()
        };
        use Papel::{Clave, Cuadro};
        foto(&[
            ("a", Cuadro, true, false, false),
            ("b", Cuadro, false, false, false),
            ("lejos", Cuadro, false, true, false),
            ("apagada", Cuadro, false, false, true),
            ("clave", Clave, false, false, false),
        ]);
        v.poner_foco(true);
        for k in ["lejos", "apagada", "clave", "no esta"] {
            pedir(k);
            assert_eq!(clics(), 0, "{k}");
            assert_eq!(v.lo_que_se_escribe(), None, "{k}");
        }
        // A la que no tiene el foco se la pulsa, y se espera a verlo.
        pedir("b");
        assert_eq!(clics(), 1);
        assert_eq!(v.lo_que_se_escribe(), None, "el foco sigue en la otra");
        foto(&[("b", Cuadro, true, false, false)]);
        // El fotograma con el foco lo teclea; aqui no hay ventana que
        // atienda, asi que se pierde: nunca queda para despues.
        assert_eq!(v.lo_que_se_escribe(), None);
        // La de clave, solo con el foco en ella y en la ventana.
        foto(&[("clave", Clave, true, false, false)]);
        pedir("clave");
        assert_eq!(
            (clics(), v.lo_que_se_escribe().as_deref()),
            (0, Some("hola"))
        );
        v.poner_foco(false);
        pedir("clave");
        assert_eq!(v.lo_que_se_escribe(), None);
        ventana::cerrar(h);
    }

    /// En un bucle de uno en uno (`bucle_modal`) se pinta con eventos en la
    /// cola: con uno del usuario delante no se escribe, y despues si.
    #[test]
    fn con_un_clic_por_atender_no_se_escribe_todavia() {
        let area = Rect {
            x: 50,
            y: 60,
            ancho: 200,
            alto: 200,
        };
        let w = VentanaOverlay::nueva_normal(area, "Prueba").expect("ventana");
        let h = w.handle();
        poner_los_ganchos();
        let (v, _) = ventana::preguntar(h.0 as isize, "", 200.0, 200.0);
        let _ = tomar_eventos_pendientes();
        let letras = || {
            tomar_eventos_pendientes()
                .iter()
                .filter(|(_, e)| matches!(e, EventoOverlay::Caracter(_)))
                .count()
        };
        pintar(h.0 as isize, false, "");
        v.escribir_al_enfocar(clave("caja"), "hola".into());
        crate::overlay::encolar_para(h, EventoOverlay::BotonPulsado(Punto { x: 1, y: 1 }));
        pintar(h.0 as isize, false, "");
        assert_eq!(letras(), 0, "el clic podria cambiar el foco");
        // Atendido (la cola ya esta vacia), el fotograma siguiente la teclea.
        pintar(h.0 as isize, false, "");
        assert_eq!(letras(), 4);
        pintar(h.0 as isize, false, "");
        assert_eq!(letras(), 0, "una sola vez");
    }

    #[test]
    fn el_anillo_se_suelta_con_las_teclas_de_la_ventana() {
        let h = 0x7003;
        let (v, _) = ventana::preguntar(h, "", 10.0, 10.0);
        pintar(h, false, "");
        let k = clave("casilla");
        let nada = |_: EventoOverlay| {};
        // Tab, Mayus, Ctrl solo y Bloq Mayus no lo sueltan.
        for vk in [0x09, 0x10, 0x11, 0x14] {
            v.navegar(Some(k));
            assert!(tecla(&v, vk, &nada).is_none());
            assert_eq!(v.navega(), Some(k), "{vk:x}");
        }
        // Retroceso, izquierda, derecha, Esc, Inicio, una letra: si.
        for vk in [0x08, 0x25, 0x27, 0x1B, 0x24, 0x56] {
            v.navegar(Some(k));
            assert!(tecla(&v, vk, &nada).is_none(), "sigue su camino");
            assert_eq!(v.navega(), None, "{vk:x}");
            // Y el Intro de despues ya no es del boton.
            assert!(tecla(&v, 0x0D, &nada).is_none());
        }
        v.navegar(Some(k));
        assert!(tecla(&v, 0x0D, &nada).is_some());
        ventana::cerrar(h);
    }
}
