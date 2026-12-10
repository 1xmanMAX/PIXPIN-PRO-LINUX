//! Lo que hay que preguntarle a Windows antes de arrancar.
//!
//! Casi todo vive ahora en `pindesk_sistema::entorno`, que tiene version de
//! Windows y portable (para que `pindesk-store` y `pindesk-proyecto` compilen
//! tambien en Mac). Se reexporta aqui con el nombre de siempre. Solo se
//! queda lo que es del escritorio de Windows.

pub use pindesk_sistema::entorno::*;

/// Donde esta el puntero, en pixeles fisicos del escritorio virtual.
///
/// Decide en que monitor nace un pin del portapapeles: donde estan los ojos
/// del usuario, no en el principal por defecto.
pub fn posicion_del_cursor() -> pindesk_geom::Punto {
    let mut p = windows::Win32::Foundation::POINT::default();
    // SAFETY: escribe en una variable local propia; sin precondiciones.
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
    }
    pindesk_geom::Punto { x: p.x, y: p.y }
}

/// **Si Windows tiene las animaciones quitadas** (Accesibilidad › Efectos
/// visuales › Efectos de animacion, `SPI_GETCLIENTAREAANIMATION`): lo que
/// se mueve solo (la pildora del agente) se queda quieto.
pub fn animaciones_quitadas() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    // Un BOOL de Win32.
    let mut si: i32 = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION escribe un BOOL en `si`, una
    // variable local que vive durante la llamada.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut si).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    ok.is_ok() && si == 0
}

/// **Si el panel tactil desplaza «natural»**: el contenido sigue a los dedos
/// (Configuracion › Bluetooth y dispositivos › Panel tactil › Direccion de
/// desplazamiento, «El movimiento hacia abajo desplaza hacia arriba», lo de
/// Windows por omision en los paneles de precision). Lo usa deslizar para
/// responder o volver (`pindesk_ui::deslizar`, 21-nov-2026, «como
/// Telegram»): con el, la burbuja se corre hacia donde van los dedos.
///
/// Windows lo guarda en `PrecisionTouchPad\ScrollDirection`: 0 (o sin la
/// clave, que es lo de omision) es el natural; cualquier otro valor, el de
/// siempre.
pub fn panel_natural() -> bool {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;

    let mut valor: u32 = 0;
    let mut tam = size_of::<u32>() as u32;
    // SAFETY: rutas constantes terminadas en cero; se pide un DWORD y se
    // entrega un u32 propio con su tamano exacto. RegGetValueW no guarda
    // ninguno de los dos punteros.
    let estado = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\PrecisionTouchPad"),
            w!("ScrollDirection"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut valor as *mut u32 as *mut _),
            Some(&mut tam),
        )
    };
    estado != ERROR_SUCCESS || valor == 0
}

/// **Cuando nacio este proceso**, en ms UTC desde 1970 (`GetProcessTimes`).
/// Es lo mas cerca del doble clic que se puede saber desde dentro: cuenta
/// tambien lo que tardo Windows en cargar el ejecutable.
pub fn nacimiento_del_proceso_ms() -> Option<i64> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let (mut creado, mut a, mut b, mut c) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: el pseudo-handle del propio proceso y cuatro FILETIME locales.
    unsafe { GetProcessTimes(GetCurrentProcess(), &mut creado, &mut a, &mut b, &mut c) }.ok()?;
    // FILETIME: centenas de ns desde 1601; de 1601 a 1970 van 11 644 473 600 s.
    let cien_ns = (u64::from(creado.dwHighDateTime) << 32) | u64::from(creado.dwLowDateTime);
    let ms = (cien_ns / 10_000) as i64 - 11_644_473_600_000;
    (ms > 0).then_some(ms)
}
