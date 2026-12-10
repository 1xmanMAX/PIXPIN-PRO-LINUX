//! **Lo que deja Windows ahora** para avisar (Android `e1d5905a`: la tarjeta
//! de un recordatorio respeta «No molestar»): `SHQueryUserNotificationState`,
//! que tambien dice las horas de silencio de la Asistencia para la
//! concentracion, una presentacion o un juego a pantalla completa.

use windows::Win32::UI::Shell::{
    QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP, QUNS_NOT_PRESENT, QUNS_QUIET_TIME,
    SHQueryUserNotificationState,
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
