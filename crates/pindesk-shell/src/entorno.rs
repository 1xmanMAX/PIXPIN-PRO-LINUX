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

/// **Si hay un lector de pantalla de verdad**: NVDA y JAWS encienden
/// `SPI_GETSCREENREADER`. El Narrador no (lo dice la documentacion de
/// Windows), pero apunta en el registro que esta en marcha. Un teclado
/// tactil o un gestor de contrasenas tambien usan UI Automation, y no son
/// ninguno de los dos. Se mira como mucho una vez por segundo.
pub fn lector_de_pantalla() -> bool {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static VISTO: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut v = VISTO.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((cuando, si)) = *v
        && cuando.elapsed() < Duration::from_secs(1)
    {
        return si;
    }
    let si = lector_anunciado() || narrador_en_marcha();
    *v = Some((Instant::now(), si));
    si
}

fn lector_anunciado() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETSCREENREADER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    // Un BOOL de Win32.
    let mut si: i32 = 0;
    // SAFETY: SPI_GETSCREENREADER escribe un BOOL en `si`, una variable
    // local que vive durante la llamada.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETSCREENREADER,
            0,
            Some((&raw mut si).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    ok.is_ok() && si != 0
}

fn narrador_en_marcha() -> bool {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
    use windows::core::w;
    let mut si: u32 = 0;
    let mut mide = size_of::<u32>() as u32;
    // SAFETY: cadenas constantes terminadas en cero; escribe como mucho
    // `mide` bytes en `si`, local.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Narrator\NoRoam"),
            w!("RunningState"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut si).cast()),
            Some(&mut mide),
        )
    };
    // Cerrado de golpe, el registro se queda diciendo que si.
    r.is_ok() && si != 0 && hay_proceso("Narrator.exe")
}

/// Si hay un proceso con ese ejecutable (sin distinguir mayusculas).
fn hay_proceso(exe: &str) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };
    let mut esta = false;
    // SAFETY: la foto se cierra aqui mismo; `e` es nuestro y lleva su tamano.
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return false;
        };
        let mut e = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut hay = Process32FirstW(foto, &mut e).is_ok();
        while hay && !esta {
            let n = e.szExeFile.iter().position(|c| *c == 0);
            let n = n.unwrap_or(e.szExeFile.len());
            esta = String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case(exe);
            hay = Process32NextW(foto, &mut e).is_ok();
        }
        let _ = CloseHandle(foto);
    }
    esta
}

/// **Los colores del contraste alto de Windows** (Configuracion ›
/// Accesibilidad › Temas de contraste), en `0xRRGGBB`: ventana, texto,
/// resaltado, texto resaltado, apagado y enlace. `None` si no esta puesto.
pub fn contraste_alto() -> Option<[u32; 6]> {
    use windows::Win32::Graphics::Gdi::{
        COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_HOTLIGHT, COLOR_WINDOW,
        COLOR_WINDOWTEXT, GetSysColor,
    };
    use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
    use windows::Win32::UI::WindowsAndMessaging::{
        SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
    };
    let mut h = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: escribe en `h`, local y con su tamano puesto. El puntero al
    // nombre del tema que deja dentro es de Windows y no se mira.
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            h.cbSize,
            Some((&raw mut h).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if ok.is_err() || !h.dwFlags.contains(HCF_HIGHCONTRASTON) {
        return None;
    }
    Some(
        [
            COLOR_WINDOW,
            COLOR_WINDOWTEXT,
            COLOR_HIGHLIGHT,
            COLOR_HIGHLIGHTTEXT,
            COLOR_GRAYTEXT,
            COLOR_HOTLIGHT,
        ]
        .map(|cual| {
            // SAFETY: consulta sin precondiciones. Los da como 0x00BBGGRR.
            let c = unsafe { GetSysColor(cual) };
            ((c & 0xFF) << 16) | (c & 0xFF00) | ((c >> 16) & 0xFF)
        }),
    )
}

/// Lo que hay que hacer al ponerlo, quitarlo o cambiar de tema.
static AL_CAMBIAR_EL_CONTRASTE: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();
static CONTRASTE_VISTO: std::sync::Mutex<Option<[u32; 6]>> = std::sync::Mutex::new(None);

/// `f` corre en un hilo aparte cada vez que cambia el contraste alto.
pub fn al_cambiar_el_contraste(f: fn()) {
    *CONTRASTE_VISTO.lock().unwrap_or_else(|e| e.into_inner()) = contraste_alto();
    let _ = AL_CAMBIAR_EL_CONTRASTE.set(f);
}

/// Mira si cambio, y si cambio, avisa: lo llama cada ventana al nacer y al
/// decirle Windows que cambiaron los ajustes o los colores (se lo dice a
/// todas: solo la primera encuentra algo nuevo).
pub(crate) fn mirar_el_contraste() {
    let Some(f) = AL_CAMBIAR_EL_CONTRASTE.get() else {
        return;
    };
    let ahora = contraste_alto();
    let antes = std::mem::replace(
        &mut *CONTRASTE_VISTO.lock().unwrap_or_else(|e| e.into_inner()),
        ahora,
    );
    if antes != ahora {
        let _ = std::thread::Builder::new()
            .name("pindesk-contraste".into())
            .spawn(*f);
    }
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

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_ve_este_proceso_y_no_uno_inventado() {
        let yo = std::env::current_exe().expect("exe");
        let yo = yo
            .file_name()
            .expect("nombre")
            .to_string_lossy()
            .to_string();
        assert!(hay_proceso(&yo.to_uppercase()), "{yo}");
        assert!(!hay_proceso("no-existe-este-proceso.exe"));
    }
}
