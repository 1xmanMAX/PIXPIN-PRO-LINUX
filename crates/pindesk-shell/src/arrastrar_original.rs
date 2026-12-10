//! **`Ctrl` + arrastrar el fichero original fuera de un visor** (6-dic-2026,
//! el dueño: «tengo un PDF abierto en la visualización rápida y quiero
//! enviarlo: mantengo Control, doy clic, lo arrastro y sale su archivo
//! original; con sus anotaciones, el botón de compartir. Que funcione con
//! todos los formatos»).
//!
//! Un solo sitio para todos los visores: cada uno dice, al abrir su ventana,
//! cual es su fichero ([`apuntar`]); aqui se engancha el procedimiento de esa
//! ventana (por delante del suyo, sin tocarlo) y se hace el gesto:
//!
//! - `Ctrl` + pulsar se queda en espera, sin llegar al visor;
//! - si el raton pasa el umbral de Windows (`SM_CXDRAG`), sale el fichero
//!   con el objeto de datos de la propia Shell (el mismo que da el
//!   Explorador: `CF_HDROP`, la lista de la Shell y el descriptor de
//!   ficheros), asi que lo aceptan el Explorador, el escritorio, WhatsApp,
//!   Telegram, Outlook o la subida de un navegador, con su miniatura;
//! - si se suelta sin moverse, el visor recibe el clic entero, como siempre.
//!
//! Solo se ofrece COPIAR: soltar en una carpeta del mismo disco nunca se
//! lleva el original del usuario.
//!
//! Con `Ctrl` quieto encima un momento, el cursor pasa a la mano y, las
//! primeras veces, sale la pista («Arrastra para enviar el original») con lo
//! que pinte quien apunto la ventana. La parte pura (el umbral, que fichero)
//! esta en `pindesk_sistema::arrastre_saliente`, con sus pruebas.

use std::cell::{Cell, RefCell};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use pindesk_geom::Punto;
use pindesk_sistema::arrastre_saliente::{ClicConCtrl, Paso, ruta_a_arrastrar};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_NONE, IDropSource, OleInitialize};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, VK_CONTROL, VK_ESCAPE, VK_LBUTTON, VK_MBUTTON,
    VK_RBUTTON,
};
use windows::Win32::UI::Shell::{
    BHID_DataObject, IShellItem, SHCreateItemFromParsingName, SHDoDragDrop,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DefWindowProcW, GA_ROOT, GWLP_WNDPROC, GetAncestor, GetCursorPos,
    GetSystemMetrics, HTCLIENT, IDC_HAND, KillTimer, LoadCursorW, SM_CXDRAG, SM_CYDRAG,
    SendMessageW, SetCursor, SetTimer, SetWindowLongPtrW, WM_CANCELMODE, WM_CAPTURECHANGED,
    WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCDESTROY, WM_NCHITTEST, WM_RBUTTONDOWN,
    WM_SETCURSOR, WM_SYSKEYDOWN, WM_TIMER, WNDPROC, WindowFromPoint,
};
use windows::core::PCWSTR;

/// La parte pura (el umbral, que fichero se lleva), para quien la quiera sin
/// depender de `pindesk-sistema` (los pines).
pub use pindesk_sistema::arrastre_saliente as puro;

/// Lo que pinta la pista: `Some((punto del cursor en pantalla, escala))`
/// para ensenarla, `None` para quitarla. Corre en el hilo de la ventana.
pub type Pista = Rc<dyn Fn(Option<(Punto, f32)>)>;

/// El temporizador de la pista (en la ventana apuntada).
const ID_PISTA: usize = 0x4F52_4947;
/// `Ctrl` quieto encima este rato antes de que salga la pista: un `Ctrl+C`
/// o `Ctrl` + rueda no la llegan a ver.
const ESPERA_PISTA_MS: u32 = 450;
/// Cada cuanto se mira, con la pista fuera, si sigue haciendo falta (la
/// ventana puede no tener el teclado y no enterarse de que se solto `Ctrl`).
const VIGILAR_PISTA_MS: u32 = 150;

const MK_LBUTTON: usize = 0x0001;
const MK_RBUTTON: usize = 0x0002;
const MK_CONTROL: usize = 0x0008;
const MK_MBUTTON: usize = 0x0010;

/// Ya hizo el gesto una vez en esta sesion: la pista no hace falta mas (la
/// mano del cursor si sigue).
static YA_SABE: AtomicBool = AtomicBool::new(false);

struct Apuntada {
    hwnd: HWND,
    /// El procedimiento que tenia la ventana.
    anterior: isize,
    original: PathBuf,
    mostrada: Option<PathBuf>,
    pista: Option<Pista>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EstadoPista {
    Nada,
    Armada(HWND),
    Fuera(HWND),
}

thread_local! {
    static APUNTADAS: RefCell<Vec<Apuntada>> = const { RefCell::new(Vec::new()) };
    /// El `Ctrl` + pulsar en espera: de que ventana, el clic y su mensaje
    /// (para devolverselo al visor si no fue un arrastre).
    static PULSADO: Cell<Option<(HWND, ClicConCtrl, WPARAM, LPARAM)>> = const { Cell::new(None) };
    /// El clic devuelto al visor pasa por aqui otra vez: este no se para.
    static DEJAR_PASAR: Cell<bool> = const { Cell::new(false) };
    static PISTA: Cell<EstadoPista> = const { Cell::new(EstadoPista::Nada) };
    static OLE: Cell<bool> = const { Cell::new(false) };
}

/// **La ventana `hwnd` ensena `original`**: desde ahora, `Ctrl` + arrastrar
/// sobre ella lo saca. `mostrada` es lo que se lleva si el original ya no
/// esta (una pagina hecha a partir de el). Llamarla otra vez cambia el
/// fichero (un visor que pasa a otro). Hay que llamarla desde el hilo de la
/// ventana; al destruirse la ventana se olvida sola.
pub fn apuntar(hwnd: HWND, original: &Path, mostrada: Option<&Path>, pista: Option<Pista>) {
    let ya = APUNTADAS.with(|a| {
        let mut a = a.borrow_mut();
        if let Some(x) = a.iter_mut().find(|x| x.hwnd == hwnd) {
            x.original = original.to_path_buf();
            x.mostrada = mostrada.map(Path::to_path_buf);
            x.pista = pista.clone();
            true
        } else {
            false
        }
    });
    if ya {
        return;
    }
    // SAFETY: `hwnd` es una ventana de este hilo (lo pide la funcion); el
    // procedimiento nuevo vive lo que el programa y llama al de antes.
    let anterior =
        unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, procedimiento as *const () as isize) };
    if anterior == 0 {
        tracing::warn!("arrastrar original: no se pudo enganchar la ventana");
        return;
    }
    APUNTADAS.with(|a| {
        a.borrow_mut().push(Apuntada {
            hwnd,
            anterior,
            original: original.to_path_buf(),
            mostrada: mostrada.map(Path::to_path_buf),
            pista,
        })
    });
}

/// La ventana ya no ofrece su fichero (el procedimiento sigue enganchado,
/// pero deja pasar todo).
pub fn olvidar(hwnd: HWND) {
    APUNTADAS.with(|a| {
        if let Some(x) = a.borrow_mut().iter_mut().find(|x| x.hwnd == hwnd) {
            x.original = PathBuf::new();
            x.mostrada = None;
            x.pista = None;
        }
    });
}

/// **Arrastra `ruta` hacia otra aplicacion** y no vuelve hasta que se suelta
/// o se cancela. `Ok(true)` si alguien se lo quedo. Solo copiar.
///
/// Con el boton principal ya suelto no entra en `SHDoDragDrop` (devuelve
/// `Ok(false)`): el bucle modal de OLE soltaria el fichero donde estuviera
/// el cursor o se quedaria esperando una soltada que ya paso
/// ([`puro::Arranque`]).
pub fn arrastrar_fichero(hwnd: Option<HWND>, ruta: &Path) -> windows::core::Result<bool> {
    if !boton_principal_abajo() {
        tracing::info!("arrastre hacia fuera: el boton ya no esta pulsado; no se empieza");
        return Ok(false);
    }
    // Nadie del hilo puede tener el raton capturado: OLE lo lleva el solo.
    soltar_captura_del_hilo();
    asegurar_ole()?;
    let ancha: Vec<u16> = ruta
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `ancha` acaba en NUL y vive durante la llamada; la Shell da su
    // propio objeto de datos, el mismo que arrastra el Explorador.
    let datos: IDataObject = unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(ancha.as_ptr()), None)?;
        item.BindToHandler(None, &BHID_DataObject)?
    };
    // SAFETY: objeto de datos vivo; sin origen propio, la Shell pone el suyo
    // (con la imagen del arrastre). Es sincrona y modal.
    let efecto = unsafe { SHDoDragDrop(hwnd, &datos, None::<&IDropSource>, DROPEFFECT_COPY) }?;
    Ok(efecto != DROPEFFECT_NONE)
}

/// `DoDragDrop` pide OLE en el hilo. No se baja al salir: el hilo del visor
/// es quien lo usa y se va con el (como en los pines).
fn asegurar_ole() -> windows::core::Result<()> {
    OLE.with(|listo| {
        if listo.get() {
            return Ok(());
        }
        // SAFETY: sin precondiciones; el parametro reservado va en nulo.
        unsafe { OleInitialize(None) }?;
        listo.set(true);
        Ok(())
    })
}

fn xy(l: LPARAM) -> (i32, i32) {
    (
        (l.0 & 0xffff) as i16 as i32,
        ((l.0 >> 16) & 0xffff) as i16 as i32,
    )
}

fn umbral() -> (i32, i32) {
    // SAFETY: consultas sin precondiciones.
    unsafe { (GetSystemMetrics(SM_CXDRAG), GetSystemMetrics(SM_CYDRAG)) }
}

/// El umbral de arrastre de Windows (`SM_CXDRAG`, `SM_CYDRAG`), en pixeles
/// fisicos a cada lado de la pulsacion.
pub fn umbral_de_arrastre() -> (i32, i32) {
    umbral()
}

/// **Si el boton principal del raton esta abajo AHORA** (el fisico, con
/// `GetAsyncKeyState`; con los botones cambiados de mano, el derecho).
/// No se fia de lo que dijo el ultimo mensaje: es justo lo que falla cuando
/// la soltada se pierde.
pub fn boton_principal_abajo() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::WindowsAndMessaging::SM_SWAPBUTTON;
    // SAFETY: consultas sin precondiciones.
    unsafe {
        let vk = if GetSystemMetrics(SM_SWAPBUTTON) != 0 {
            VK_RBUTTON
        } else {
            VK_LBUTTON
        };
        (GetAsyncKeyState(vk.0 as i32) as u16 & 0x8000) != 0
    }
}

/// **Si un arrastre hacia fuera que empezo en `desde` puede arrancar con el
/// raton en `ahora`** (las dos en las mismas coordenadas, en pixeles
/// fisicos): el boton sigue abajo y se paso el umbral de Windows
/// ([`puro::decidir_arranque`]).
pub fn arranque(desde: (i32, i32), ahora: (i32, i32)) -> puro::Arranque {
    puro::decidir_arranque(boton_principal_abajo(), desde, ahora, umbral())
}

/// Suelta la captura del raton si la tiene una ventana de este hilo.
fn soltar_captura_del_hilo() {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetCapture;
    // SAFETY: consulta y liberacion de la captura de este hilo.
    unsafe {
        if !GetCapture().is_invalid() {
            let _ = ReleaseCapture();
        }
    }
}

fn tecla(vk: u16) -> bool {
    // SAFETY: consulta sin precondiciones.
    unsafe { GetKeyState(vk as i32) < 0 }
}

/// Lo que se llevaria ahora la ventana, si algo.
fn ruta_de(hwnd: HWND) -> Option<PathBuf> {
    let (original, mostrada) = APUNTADAS.with(|a| {
        a.borrow()
            .iter()
            .find(|x| x.hwnd == hwnd)
            .map(|x| (x.original.clone(), x.mostrada.clone()))
    })?;
    let original = (!original.as_os_str().is_empty()).then_some(original);
    ruta_a_arrastrar(original.as_deref(), mostrada.as_deref(), |r| r.is_file())
}

/// El cursor esta sobre el cuerpo de la ventana (no sobre otra encima, ni
/// en su cabecera de arrastrar).
fn cursor_dentro(hwnd: HWND) -> Option<POINT> {
    let mut p = POINT::default();
    // SAFETY: salida local; consultas sobre ventanas que pueden no ser
    // nuestras, sin escribir en ellas.
    unsafe {
        GetCursorPos(&mut p).ok()?;
        let bajo = WindowFromPoint(p);
        if bajo != hwnd && GetAncestor(bajo, GA_ROOT) != GetAncestor(hwnd, GA_ROOT) {
            return None;
        }
        let lp = LPARAM(((p.y as u16 as isize) << 16) | (p.x as u16 as isize));
        let ht = SendMessageW(hwnd, WM_NCHITTEST, None, Some(lp));
        (ht.0 == HTCLIENT as isize).then_some(p)
    }
}

fn armar_pista(hwnd: HWND) {
    if PISTA.with(|p| p.get()) != EstadoPista::Nada || ruta_de(hwnd).is_none() {
        return;
    }
    PISTA.with(|p| p.set(EstadoPista::Armada(hwnd)));
    // SAFETY: temporizador de una ventana de este hilo.
    unsafe { SetTimer(Some(hwnd), ID_PISTA, ESPERA_PISTA_MS, None) };
}

fn ocultar_pista(hwnd: HWND) {
    let antes = PISTA.with(|p| p.get());
    let de_esta = matches!(antes, EstadoPista::Armada(h) | EstadoPista::Fuera(h) if h == hwnd);
    if !de_esta {
        return;
    }
    PISTA.with(|p| p.set(EstadoPista::Nada));
    // SAFETY: temporizador de una ventana de este hilo.
    unsafe {
        let _ = KillTimer(Some(hwnd), ID_PISTA);
    }
    if matches!(antes, EstadoPista::Fuera(_)) {
        if let Some(f) = pista_de(hwnd) {
            f(None);
        }
        // El cursor de siempre: que el visor lo vuelva a poner.
        if cursor_dentro(hwnd).is_some() {
            // SAFETY: mensaje a una ventana de este hilo.
            unsafe {
                SendMessageW(
                    hwnd,
                    WM_SETCURSOR,
                    Some(WPARAM(hwnd.0 as usize)),
                    Some(LPARAM(HTCLIENT as isize | ((WM_MOUSEMOVE as isize) << 16))),
                );
            }
        }
    }
}

fn pista_de(hwnd: HWND) -> Option<Pista> {
    APUNTADAS.with(|a| {
        a.borrow()
            .iter()
            .find(|x| x.hwnd == hwnd)
            .and_then(|x| x.pista.clone())
    })
}

/// La pista sigue haciendo falta: `Ctrl` pulsado, sin botones, encima.
fn hace_falta_la_pista(hwnd: HWND) -> Option<POINT> {
    let botones = tecla(VK_LBUTTON.0) || tecla(VK_RBUTTON.0) || tecla(VK_MBUTTON.0);
    if !tecla(VK_CONTROL.0) || botones || PULSADO.with(|p| p.get()).is_some() {
        return None;
    }
    cursor_dentro(hwnd)
}

fn al_temporizador(hwnd: HWND) {
    let Some(p) = hace_falta_la_pista(hwnd) else {
        ocultar_pista(hwnd);
        return;
    };
    if PISTA.with(|e| e.get()) == EstadoPista::Armada(hwnd) {
        PISTA.with(|e| e.set(EstadoPista::Fuera(hwnd)));
        // SAFETY: cursor del sistema y temporizador de una ventana de este
        // hilo.
        unsafe {
            if let Ok(mano) = LoadCursorW(None, IDC_HAND) {
                SetCursor(Some(mano));
            }
            SetTimer(Some(hwnd), ID_PISTA, VIGILAR_PISTA_MS, None);
        }
        if !YA_SABE.load(Ordering::Relaxed)
            && let Some(f) = pista_de(hwnd)
        {
            // SAFETY: consulta sobre una ventana de este hilo.
            let escala = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0;
            f(Some((Punto { x: p.x, y: p.y }, escala)));
        }
    }
}

/// Lo que este enganche hace con el mensaje; `None`: sigue al visor.
fn atender(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    let pulsado = PULSADO.with(|p| p.get()).filter(|(h, ..)| *h == hwnd);
    match msg {
        WM_LBUTTONDOWN if !DEJAR_PASAR.with(|d| d.get()) && wp.0 & MK_CONTROL != 0 => {
            ocultar_pista(hwnd);
            ruta_de(hwnd)?;
            PULSADO.with(|p| p.set(Some((hwnd, ClicConCtrl { desde: xy(lp) }, wp, lp))));
            // SAFETY: captura de una ventana de este hilo: el gesto no se
            // pierde al salir del borde.
            unsafe { SetCapture(hwnd) };
            Some(LRESULT(0))
        }
        WM_MOUSEMOVE => {
            if let Some((_, clic, ..)) = pulsado {
                // El boton ya no esta abajo (la soltada se perdio): el gesto
                // se abandona, nunca se arrastra.
                if !boton_principal_abajo() {
                    PULSADO.with(|p| p.set(None));
                    // SAFETY: suelta la captura propia.
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    tracing::info!("arrastrar original: el boton ya estaba suelto; nada");
                    return Some(LRESULT(0));
                }
                if clic.mover(xy(lp), umbral()) == Paso::Arrastrar {
                    PULSADO.with(|p| p.set(None));
                    // SAFETY: suelta la captura propia; `DoDragDrop` lleva el
                    // raton el solo.
                    unsafe {
                        let _ = ReleaseCapture();
                    }
                    if let Some(r) = ruta_de(hwnd) {
                        match arrastrar_fichero(Some(hwnd), &r) {
                            Ok(soltado) => {
                                if soltado {
                                    YA_SABE.store(true, Ordering::Relaxed);
                                }
                                tracing::info!(soltado, "fichero original arrastrado fuera");
                            }
                            Err(e) => tracing::warn!(?e, "no se pudo arrastrar el original"),
                        }
                    }
                }
                return Some(LRESULT(0));
            }
            let botones = wp.0 & (MK_LBUTTON | MK_RBUTTON | MK_MBUTTON) != 0;
            if wp.0 & MK_CONTROL != 0 && !botones {
                armar_pista(hwnd);
            } else {
                ocultar_pista(hwnd);
            }
            None
        }
        WM_LBUTTONUP => {
            if let Some((_, clic, wd, ld)) = pulsado {
                // Quieto: era un `Ctrl` + clic de siempre. El visor recibe su
                // pulsar ahora y el soltar sigue su camino.
                debug_assert_eq!(clic.soltar(), Paso::DevolverClic);
                PULSADO.with(|p| p.set(None));
                DEJAR_PASAR.with(|d| d.set(true));
                // SAFETY: mensaje a una ventana de este hilo.
                unsafe { SendMessageW(hwnd, WM_LBUTTONDOWN, Some(wd), Some(ld)) };
                DEJAR_PASAR.with(|d| d.set(false));
            }
            None
        }
        WM_CAPTURECHANGED | WM_CANCELMODE => {
            if pulsado.is_some() {
                PULSADO.with(|p| p.set(None));
            }
            None
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if wp.0 == VK_ESCAPE.0 as usize && pulsado.is_some() {
                PULSADO.with(|p| p.set(None));
                // SAFETY: suelta la captura propia.
                unsafe {
                    let _ = ReleaseCapture();
                }
                return Some(LRESULT(0));
            }
            // `Ctrl` recien pulsado (no la repeticion): se arma la pista;
            // cualquier otra tecla es un atajo y la quita.
            let repeticion = lp.0 & (1 << 30) != 0;
            if wp.0 == VK_CONTROL.0 as usize {
                if !repeticion && cursor_dentro(hwnd).is_some() {
                    armar_pista(hwnd);
                }
            } else {
                ocultar_pista(hwnd);
            }
            None
        }
        WM_KEYUP if wp.0 == VK_CONTROL.0 as usize => {
            ocultar_pista(hwnd);
            None
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_KILLFOCUS => {
            ocultar_pista(hwnd);
            None
        }
        WM_TIMER if wp.0 == ID_PISTA => {
            al_temporizador(hwnd);
            Some(LRESULT(0))
        }
        WM_SETCURSOR
            if (lp.0 & 0xffff) as u32 == HTCLIENT
                && PISTA.with(|p| p.get()) == EstadoPista::Fuera(hwnd)
                && tecla(VK_CONTROL.0) =>
        {
            // SAFETY: cursor del sistema.
            unsafe {
                if let Ok(mano) = LoadCursorW(None, IDC_HAND) {
                    SetCursor(Some(mano));
                }
            }
            Some(LRESULT(1))
        }
        _ => None,
    }
}

unsafe extern "system" fn procedimiento(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let anterior = APUNTADAS.with(|a| {
        a.borrow()
            .iter()
            .find(|x| x.hwnd == hwnd)
            .map(|x| x.anterior)
    });
    let Some(anterior) = anterior else {
        // SAFETY: reenvio estandar (no deberia pasar: solo se engancha una
        // ventana apuntada).
        return unsafe { DefWindowProcW(hwnd, msg, wp, lp) };
    };
    if let Some(r) = atender(hwnd, msg, wp, lp) {
        return r;
    }
    if msg == WM_NCDESTROY {
        ocultar_pista(hwnd);
        if PULSADO.with(|p| p.get()).is_some_and(|(h, ..)| h == hwnd) {
            PULSADO.with(|p| p.set(None));
        }
        APUNTADAS.with(|a| a.borrow_mut().retain(|x| x.hwnd != hwnd));
    }
    // SAFETY: `anterior` es el procedimiento que devolvio SetWindowLongPtrW
    // al enganchar esta misma ventana: un WNDPROC valido.
    unsafe {
        let anterior: WNDPROC = std::mem::transmute::<isize, WNDPROC>(anterior);
        CallWindowProcW(anterior, hwnd, msg, wp, lp)
    }
}
