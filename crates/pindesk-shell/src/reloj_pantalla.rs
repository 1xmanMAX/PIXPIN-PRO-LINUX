//! **El reloj de la pantalla** (rendimiento, 8-nov-2026): las animaciones
//! al ritmo del monitor y no al reloj de 15,6 ms de Windows.
//!
//! Dos caras, las dos con las cuentas de `pindesk_sistema::ritmo`:
//!
//! - [`esperar_fotograma`]: lo usa `overlay::esperar_eventos` cuando el tope
//!   es corto (un fotograma de animacion). Duerme hasta el proximo refresco
//!   con un temporizador de alta resolucion, despertando antes si llega un
//!   mensaje, como siempre. Asi TODOS los bucles que bombean a mano (el
//!   chat y su rueda suave, el lector de PDF, el visor...) van a 60 sin
//!   tocar cada uno.
//! - [`poner`] / [`quitar`] / [`atendido`]: para las ventanas que animan con
//!   `WM_TIMER` (el zoom de un pin, la rueda de las notas, DirectManipulation).
//!   Un solo hilo para todo el proceso duerme hasta cada refresco y le pone
//!   a cada suscrito un `WM_TIMER` con su numero, de modo que el codigo que
//!   ya atendia el temporizador sigue igual. Uno en vuelo por suscrito: hasta
//!   que no llama a [`atendido`] no le llega el siguiente. Sin suscritos el
//!   hilo duerme del todo (en reposo no despierta nunca).
//!
//! Es el mismo patron que el ritmo del video del pin (`pindesk_pin::video`),
//! hecho comun.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use pindesk_sistema::ritmo::{self, Suscritos};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, WPARAM};

/// Lo que dice el compositor del refresco: `(ahora, vblank, periodo,
/// frecuencia)` en ticks del contador de rendimiento. `None` si no lo dice.
fn tiempos_del_compositor() -> Option<(i64, i64, i64, i64)> {
    use windows::Win32::Graphics::Dwm::{DWM_TIMING_INFO, DwmGetCompositionTimingInfo};
    use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
    let mut info = DWM_TIMING_INFO {
        cbSize: std::mem::size_of::<DWM_TIMING_INFO>() as u32,
        ..Default::default()
    };
    let (mut ahora, mut frecuencia) = (0i64, 0i64);
    // SAFETY: estructura propia con su tamano y salidas a locales; sin
    // ventana (desde Windows 8.1 es la del escritorio entero).
    let ok = unsafe {
        let ok = DwmGetCompositionTimingInfo(HWND::default(), &mut info).is_ok();
        let _ = QueryPerformanceCounter(&mut ahora);
        let _ = QueryPerformanceFrequency(&mut frecuencia);
        ok
    };
    if !ok || info.qpcRefreshPeriod == 0 {
        return None;
    }
    Some((
        ahora,
        info.qpcVBlank as i64,
        info.qpcRefreshPeriod as i64,
        frecuencia,
    ))
}

/// Cuanto falta para el proximo refresco del monitor, segun el compositor.
/// `None` si no lo dice (sin DWM, no deberia pasar desde Windows 8).
pub fn hasta_el_proximo_refresco() -> Option<Duration> {
    let (ahora, vblank, periodo, frecuencia) = tiempos_del_compositor()?;
    let ticks = ritmo::hasta_el_refresco(ahora, vblank, periodo);
    Some(ritmo::ticks_a_duracion(ticks, frecuencia))
}

/// **Cada cuanto refresca el monitor**, segun el compositor (16,7 ms a
/// 60 Hz, 6,9 a 144). `None` si no lo dice. Para el ritmo de los
/// repintados por entrada (`ritmo::conviene_esperar`).
pub fn periodo_del_refresco() -> Option<Duration> {
    let (_, _, periodo, frecuencia) = tiempos_del_compositor()?;
    Some(ritmo::ticks_a_duracion(periodo, frecuencia)).filter(|d| !d.is_zero())
}

/// Un temporizador de alta resolucion por hilo, para [`esperar_fotograma`].
struct Fino(HANDLE);

impl Drop for Fino {
    fn drop(&mut self) {
        // SAFETY: el handle lo creo `fino`, es nuestro y se cierra una vez.
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

thread_local! {
    static FINO: Option<Fino> = {
        use windows::Win32::System::Threading::{
            CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, TIMER_ALL_ACCESS,
        };
        // SAFETY: sin atributos ni nombre; la bandera es la documentada (en
        // un Windows anterior a 1803 falla y se espera como siempre).
        unsafe {
            CreateWaitableTimerExW(
                None,
                None,
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )
        }
        .ok()
        .map(Fino)
    };
}

/// **Duerme un fotograma**: hasta el proximo refresco (sin pasar de
/// `tope_ms`), o hasta que llegue un mensaje. Devuelve `false` si el tope no
/// es de fotograma o no hay temporizador fino: quien llama espera como
/// siempre. Con `MWMO_INPUTAVAILABLE`, como `esperar_eventos`: vuelve
/// tambien si ya habia mensajes sin sacar en la cola.
pub fn esperar_fotograma(tope_ms: u32) -> bool {
    use windows::Win32::System::Threading::SetWaitableTimer;
    use windows::Win32::UI::WindowsAndMessaging::{
        MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, QS_ALLINPUT,
    };
    if ritmo::espera_de_fotograma(tope_ms, None).is_none() {
        return false;
    }
    let Some(espera) = ritmo::espera_de_fotograma(tope_ms, hasta_el_proximo_refresco()) else {
        return false;
    };
    FINO.with(|f| {
        let Some(f) = f else {
            return false;
        };
        // En unidades de 100 ns y en negativo: tiempo RELATIVO.
        let plazo = -((espera.as_micros() as i64 * 10).max(1));
        // SAFETY: el handle es de este hilo y esta vivo; `plazo` vive
        // durante la llamada; sin rutina de finalizacion.
        if unsafe { SetWaitableTimer(f.0, &plazo, 0, None, None, false) }.is_err() {
            return false;
        }
        let handles = [f.0];
        // El tope de la espera es un seguro: el temporizador despierta antes.
        // SAFETY: el handle vive durante la espera y la cola es la del hilo.
        unsafe {
            MsgWaitForMultipleObjectsEx(
                Some(&handles),
                tope_ms + 16,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
        }
        true
    })
}

/// A quien se avisa: la ventana y el numero de su temporizador.
type Destino = (isize, usize);

struct Reloj {
    suscritos: Mutex<Suscritos<Destino>>,
    hilo: Option<std::thread::Thread>,
}

fn reloj() -> &'static Reloj {
    static RELOJ: OnceLock<Reloj> = OnceLock::new();
    RELOJ.get_or_init(|| {
        let hilo = std::thread::Builder::new()
            .name("reloj-pantalla".into())
            .spawn(latir)
            .ok()
            .map(|h| h.thread().clone());
        Reloj {
            suscritos: Mutex::new(Suscritos::default()),
            hilo,
        }
    })
}

/// El hilo: duerme hasta cada refresco y avisa a quien toque.
fn latir() {
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_TIMER};
    loop {
        let r = reloj();
        let vacia = r.suscritos.lock().map(|s| s.vacia()).unwrap_or(true);
        if vacia {
            // Sin nadie animando no se despierta nunca: `poner` lo despierta.
            std::thread::park();
            continue;
        }
        // `thread::sleep` usa en Windows el temporizador de alta resolucion:
        // no se redondea a 15,6 ms como `SetTimer`.
        let espera = hasta_el_proximo_refresco()
            .map(|d| d + ritmo::MARGEN_TRAS_EL_REFRESCO)
            .unwrap_or(Duration::from_micros(16_667));
        std::thread::sleep(espera.min(Duration::from_millis(50)));
        let avisar = match r.suscritos.lock() {
            Ok(mut s) => s.a_avisar(Instant::now()),
            Err(_) => return,
        };
        for (hwnd, id) in avisar {
            // SAFETY: mensaje a una ventana; si ya no existe, PostMessage
            // falla y se deja de avisarla.
            let ok = unsafe {
                PostMessageW(Some(HWND(hwnd as *mut _)), WM_TIMER, WPARAM(id), LPARAM(0))
            };
            if ok.is_err()
                && let Ok(mut s) = r.suscritos.lock()
            {
                s.quitar(&(hwnd, id));
            }
        }
    }
}

/// **Como `SetTimer(hwnd, id, 16)`, pero en cada refresco del monitor**: le
/// llega `WM_TIMER` con `wparam == id`. Quien lo atiende llama a
/// [`atendido`] al acabar, o no le llega el siguiente (ver el modulo). Si el
/// hilo del reloj no pudo nacer, es un `SetTimer` de los de siempre.
pub fn poner(hwnd: HWND, id: usize) {
    let r = reloj();
    let Some(hilo) = &r.hilo else {
        use windows::Win32::UI::WindowsAndMessaging::SetTimer;
        // SAFETY: temporizador sobre una ventana del hilo que llama.
        unsafe { SetTimer(Some(hwnd), id, 16, None) };
        return;
    };
    if let Ok(mut s) = r.suscritos.lock() {
        s.poner((hwnd.0 as isize, id));
    }
    hilo.unpark();
}

/// Como `KillTimer`.
pub fn quitar(hwnd: HWND, id: usize) {
    let r = reloj();
    if r.hilo.is_none() {
        use windows::Win32::UI::WindowsAndMessaging::KillTimer;
        // SAFETY: el temporizador es de la ventana; si no existe, falla y se
        // ignora.
        unsafe {
            let _ = KillTimer(Some(hwnd), id);
        }
        return;
    }
    if let Ok(mut s) = r.suscritos.lock() {
        s.quitar(&(hwnd.0 as isize, id));
    }
}

/// El `WM_TIMER` de `id` ya se atendio: en el proximo refresco va otro.
pub fn atendido(hwnd: HWND, id: usize) {
    if let Ok(mut s) = reloj().suscritos.lock() {
        s.atendido(&(hwnd.0 as isize, id));
    }
}

/// Si `id` de `hwnd` esta puesto.
pub fn puesto(hwnd: HWND, id: usize) -> bool {
    reloj()
        .suscritos
        .lock()
        .is_ok_and(|s| s.tiene(&(hwnd.0 as isize, id)))
}

/// **Si lo decorativo de `hwnd` se ve** (3-dic-2026, el reloj comun de
/// `pindesk_sistema::reloj_decorativo`): no si esta minimizada, tapada por
/// DWM (en otro escritorio virtual, o una ventana de la tienda suspendida:
/// `DWMWA_CLOAKED`) o con la sesion bloqueada. Entonces sus animaciones
/// decorativas no piden paso y la ventana duerme. Al desbloquear se
/// despiertan todas las ventanas de PinDesk (`sesion`); al volver de otro
/// escritorio, cualquier evento de la ventana la pone al dia.
pub fn decorado_a_la_vista(hwnd: HWND) -> bool {
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows::Win32::UI::WindowsAndMessaging::IsIconic;
    if pindesk_sistema::presencia::presencia_del_usuario()
        == pindesk_sistema::presencia::Presencia::Bloqueado
    {
        return false;
    }
    // SAFETY: consulta de solo lectura del estado de una ventana.
    if unsafe { IsIconic(hwnd) }.as_bool() {
        return false;
    }
    let mut tapada = 0u32;
    // SAFETY: salida a un u32 local de su tamano; si la ventana no existe o
    // DWM no responde, falla y se da por vista (como siempre).
    let ok = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            (&mut tapada as *mut u32).cast(),
            std::mem::size_of::<u32>() as u32,
        )
    }
    .is_ok();
    !(ok && tapada != 0)
}
