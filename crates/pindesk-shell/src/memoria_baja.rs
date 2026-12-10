//! **Cuando a Windows le falta memoria** (rendimiento, 29-nov-2026).
//!
//! Un hilo dormido en la notificacion de poca memoria del sistema
//! (`CreateMemoryResourceNotification(LowMemoryResourceNotification)`):
//! no gasta nada hasta que Windows la enciende. Entonces decide **cuanto**
//! soltar (`pindesk_nivel::presion::recorte_de`, 3-dic-2026, como el
//! `onTrimMemory` por niveles de Android): con PinDesk delante, las caches a
//! la mitad; con PinDesk detras, con la memoria en las ultimas o si la mitad
//! no basto (el aviso sigue encendido a la vuelta), todo lo que no se ve.
//! Avisa a las ventanas (`pindesk_nivel::presion::avisar`: cada una recorta
//! sus caches y devuelve la reserva de la GPU en su siguiente vuelta),
//! recorta las caches del proceso apuntadas (`presion::recortar`) y compacta
//! el monton del proceso ([`crate::prioridad::compactar_monton`]). Una
//! ventana quieta no tiene vuelta hasta que algo la despierte: a cada ventana
//! de PinDesk (las de la clase de `overlay`) le llega un `Despierta`.
//!
//! Mientras siga faltando, la notificacion sigue encendida: se vuelve a
//! mirar cada [`ENTRE_AVISOS`], no sin parar. Un aviso cada medio minuto es
//! lo justo para que lo que se volvio a llenar se suelte otra vez sin tirar
//! cada segundo lo que se esta usando.

use std::time::Duration;

/// Lo que se espera entre un aviso y el siguiente mientras siga faltando.
pub const ENTRE_AVISOS: Duration = Duration::from_secs(30);

/// **Empieza a vigilar** (una vez; las siguientes no hacen nada). Si este
/// Windows no da la notificacion, no se vigila y ya.
pub fn vigilar() {
    static UNA_VEZ: std::sync::Once = std::sync::Once::new();
    UNA_VEZ.call_once(|| {
        let lanzado = std::thread::Builder::new()
            .name("memoria-baja".into())
            .spawn(bucle);
        if let Err(e) = lanzado {
            tracing::warn!(?e, "sin vigia de la memoria baja");
        }
    });
}

fn bucle() {
    use windows::Win32::Foundation::WAIT_OBJECT_0;
    use windows::Win32::System::Memory::{
        CreateMemoryResourceNotification, LowMemoryResourceNotification,
    };
    use windows::Win32::System::Threading::{INFINITE, WaitForSingleObject};
    // SAFETY: sin precondiciones; el handle es del sistema y vive lo que el
    // proceso (este hilo no acaba), asi que no se cierra.
    let Ok(aviso) = (unsafe { CreateMemoryResourceNotification(LowMemoryResourceNotification) })
    else {
        tracing::debug!("este Windows no avisa de la memoria baja");
        return;
    };
    // Cuantos avisos seguidos sin que la notificacion se apague entre medias.
    let mut seguidos = 0u32;
    let mut aviso_dado = false;
    loop {
        // Aun encendida despues de soltar y esperar: la mitad no basto.
        // SAFETY: el handle es nuestro y sigue vivo; mirar no toca memoria.
        if aviso_dado && unsafe { WaitForSingleObject(aviso, 0) } == WAIT_OBJECT_0 {
            seguidos = seguidos.saturating_add(1);
        } else {
            seguidos = 0;
            // SAFETY: lo mismo, esperando hasta que se encienda.
            if unsafe { WaitForSingleObject(aviso, INFINITE) } != WAIT_OBJECT_0 {
                return;
            }
        }
        let memoria = pindesk_nivel::presion::Memoria {
            seguidos,
            delante: pindesk_delante(),
            ..memoria_fisica()
        };
        let recorte = pindesk_nivel::presion::recorte_de(memoria);
        aviso_dado = true;
        let n = pindesk_nivel::presion::avisar(recorte);
        let caches = pindesk_nivel::presion::recortar(recorte);
        let (ventanas, escondidas) = despertar_y_contar();
        let libre = crate::prioridad::compactar_monton();
        tracing::info!(
            aviso = n,
            ?recorte,
            seguidos,
            delante = memoria.delante,
            libre_mb = memoria.libre >> 20,
            caches,
            ventanas,
            escondidas,
            libre,
            "a Windows le falta memoria: las ventanas recortan sus caches"
        );
        std::thread::sleep(ENTRE_AVISOS);
    }
}

/// La memoria fisica del equipo y la libre, de `GlobalMemoryStatusEx` (en
/// cero si no responde: entonces no se da por critica).
fn memoria_fisica() -> pindesk_nivel::presion::Memoria {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut estado = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: estructura propia con su tamano puesto.
    if unsafe { GlobalMemoryStatusEx(&mut estado) }.is_err() {
        return pindesk_nivel::presion::Memoria::default();
    }
    pindesk_nivel::presion::Memoria {
        total: estado.ullTotalPhys,
        libre: estado.ullAvailPhys,
        ..Default::default()
    }
}

/// Si la ventana de delante es de este proceso (el chat, un visor, un pin
/// con el foco): PinDesk es lo que se esta mirando.
fn pindesk_delante() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    // SAFETY: consultas de solo lectura; sin ventana delante, pid 0.
    let pid = unsafe {
        let h = GetForegroundWindow();
        let mut pid = 0u32;
        if !h.is_invalid() {
            GetWindowThreadProcessId(h, Some(&mut pid));
        }
        pid
    };
    pid != 0 && pid == std::process::id()
}

/// Un `Despierta` a cada ventana de PinDesk de la clase de `overlay` (las
/// demas clases del proceso, como las del navegador, no saben que es ese
/// mensaje). Devuelve a cuantas. Tambien lo usa `sesion` al desbloquear.
pub(crate) fn despertar_las_ventanas() -> usize {
    despertar_y_contar().0
}

/// [`despertar_las_ventanas`], y cuantas de ellas estan escondidas: una
/// ventana que nadie ve y sigue viva (un visor cerrado que no se
/// destruyo) gasta memoria igual. Va en el registro del aviso de memoria
/// para saber, la proxima vez, si las «31 ventanas» eran fugas.
pub(crate) fn despertar_y_contar() -> (usize, usize) {
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsWindowVisible,
    };
    use windows::core::BOOL;
    struct Busca {
        pid: u32,
        clase: Vec<u16>,
        v: Vec<isize>,
        escondidas: usize,
    }
    extern "system" fn una(h: HWND, l: LPARAM) -> BOOL {
        // SAFETY: `l` apunta a la `Busca` de abajo, viva durante EnumWindows;
        // lo demas son consultas de solo lectura con buferes locales.
        unsafe {
            let b = &mut *(l.0 as *mut Busca);
            let mut pid = 0;
            GetWindowThreadProcessId(h, Some(&mut pid));
            if pid == b.pid {
                let mut nombre = [0u16; 32];
                let n = GetClassNameW(h, &mut nombre).max(0) as usize;
                if nombre[..n] == b.clase[..] {
                    b.v.push(h.0 as isize);
                    if !IsWindowVisible(h).as_bool() {
                        b.escondidas += 1;
                    }
                }
            }
        }
        BOOL(1)
    }
    let mut b = Busca {
        pid: std::process::id(),
        clase: crate::overlay::CLASE.encode_utf16().collect(),
        v: Vec::new(),
        escondidas: 0,
    };
    // SAFETY: EnumWindows llama a `una` en este hilo, con el puntero a `b`.
    let _ = unsafe { EnumWindows(Some(una), LPARAM(&mut b as *mut Busca as isize)) };
    for &h in &b.v {
        crate::overlay::despertar(h);
    }
    (b.v.len(), b.escondidas)
}
