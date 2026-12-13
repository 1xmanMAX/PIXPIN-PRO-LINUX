//! **Lo que deja Windows ahora** para avisar (Android `e1d5905a`: la tarjeta
//! de un recordatorio respeta «No molestar»): `SHQueryUserNotificationState`,
//! que tambien dice las horas de silencio de la Asistencia para la
//! concentracion, una presentacion o un juego a pantalla completa.

use windows::Win32::UI::Shell::{
    QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP, QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE,
    QUNS_QUIET_TIME, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
};

/// Lo que deja Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    /// Se puede avisar con sonido.
    Libre,
    /// Horas de silencio (la Asistencia para la concentracion): avisar sin
    /// sonido.
    Silencio,
    /// Presentando, a pantalla completa u ocupado: lo justo, sin moverse.
    Ocupado,
}

/// **Lo que deja Windows ahora.** Si no se puede saber, libre: un
/// recordatorio que no suena por no saber es peor que uno que suena.
pub fn ahora() -> Estado {
    // SAFETY: sin punteros nuestros; devuelve el estado por valor.
    match unsafe { SHQueryUserNotificationState() } {
        Ok(q) if q == QUNS_ACCEPTS_NOTIFICATIONS || q == QUNS_APP || q == QUNS_NOT_PRESENT => {
            Estado::Libre
        }
        Ok(q) if q == QUNS_QUIET_TIME => Estado::Silencio,
        Ok(_) => Estado::Ocupado,
        Err(_) => Estado::Libre,
    }
}

/// **Si hay algo a pantalla completa delante** (13-dic-2026, la pestana de
/// la bandeja se esconde mientras tanto): un juego, una presentacion o un
/// video a pantalla completa, segun Windows (`QUNS_BUSY`,
/// `QUNS_RUNNING_D3D_FULL_SCREEN`, `QUNS_PRESENTATION_MODE`) o porque la
/// ventana de delante tapa entero su monitor (un navegador con F11, que no
/// siempre lo dice). El escritorio y las ventanas de PinDesk no cuentan.
pub fn pantalla_completa() -> bool {
    // SAFETY: sin punteros nuestros; devuelve el estado por valor.
    let segun_windows = matches!(
        unsafe { SHQueryUserNotificationState() },
        Ok(q) if q == QUNS_BUSY || q == QUNS_RUNNING_D3D_FULL_SCREEN || q == QUNS_PRESENTATION_MODE
    );
    segun_windows || delante_tapa_su_monitor()
}

fn delante_tapa_su_monitor() -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId,
    };
    // SAFETY: consultas de solo lectura sobre la ventana de delante, con
    // estructuras propias del tamano que piden.
    unsafe {
        let h = GetForegroundWindow();
        if h.0.is_null() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == std::process::id() {
            return false;
        }
        let mut clase = [0u16; 64];
        let n = GetClassNameW(h, &mut clase) as usize;
        let clase = String::from_utf16_lossy(&clase[..n.min(64)]);
        if matches!(clase.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
            return false;
        }
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() {
            return false;
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let m = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        if !GetMonitorInfoW(m, &mut info).as_bool() {
            return false;
        }
        let p = info.rcMonitor;
        r.left <= p.left && r.top <= p.top && r.right >= p.right && r.bottom >= p.bottom
    }
}
