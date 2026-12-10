//! **Si la sesion esta bloqueada** (rendimiento, fase 2, 8-nov-2026): lo
//! que Windows cuenta de la sesion, apuntado en
//! `pindesk_sistema::presencia` para que los hilos de fondo vayan despacio
//! mientras nadie mira.
//!
//! - `WTSRegisterSessionNotification` sobre la ventana de mensajes: llegan
//!   `WM_WTSSESSION_CHANGE` al bloquear, al desbloquear y al conectarse o
//!   desconectarse la consola o una sesion remota (el cambio rapido de
//!   usuario). Es un aviso dirigido a la ventana, no un mensaje a todas, asi
//!   que llega tambien a una ventana `HWND_MESSAGE` como la nuestra.
//! - Al conectarse no se sabe aun si la sesion esta bloqueada (vuelve el
//!   usuario a una sesion con la pantalla de bloqueo delante): se le
//!   pregunta a Windows con `WTSQuerySessionInformationW` (la misma pregunta
//!   del arranque).
//! - Si Windows no admite el aviso, un hilo pregunta lo mismo cada minuto:
//!   es el respaldo lento.
//!
//! **Y la corriente** ([`vigilar_energia`]): si va con bateria
//! (`GUID_ACDC_POWER_SOURCE`) y si esta encendido el ahorro de bateria
//! (`GUID_POWER_SAVING_STATUS`) o el ahorro de energia de Windows 11
//! (`GUID_ENERGY_SAVER_STATUS`). Con `PowerSettingRegisterNotification` y
//! una funcion, no con `RegisterPowerSettingNotification` sobre la ventana:
//! es el mismo aviso, pero no depende de que Windows lo mande a una ventana
//! de solo mensajes (ver `red::al_despertar`). Windows dice el valor de cada
//! uno nada mas apuntarse, asi que no hace falta preguntar al arrancar.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Duration;

use pindesk_sistema::presencia;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTSDisconnected,
    WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSRegisterSessionNotification,
    WTSSessionInfoEx, WTSUnRegisterSessionNotification,
};
use windows::Win32::UI::WindowsAndMessaging::{
    WTS_CONSOLE_CONNECT, WTS_CONSOLE_DISCONNECT, WTS_REMOTE_CONNECT, WTS_REMOTE_DISCONNECT,
    WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
};

/// La ventana que se apunto (0: ninguna), para soltarla al destruirla.
static APUNTADA: AtomicIsize = AtomicIsize::new(0);

/// Cada cuanto se pregunta si Windows no avisa.
const SIN_AVISO: Duration = Duration::from_secs(60);

/// Lo que dice un `WM_WTSSESSION_CHANGE` (su `wParam`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lectura {
    /// Bloqueada o desconectada: nadie mira.
    Bloquea,
    /// Desbloqueada: vuelve alguien.
    Desbloquea,
    /// Se conecto: hay que preguntar si sigue bloqueada.
    Preguntar,
    /// Lo demas (iniciar o cerrar sesion, el control remoto).
    Nada,
}

/// Lo puro de [`al_cambiar_la_sesion`].
pub fn leer(codigo: u32) -> Lectura {
    match codigo {
        WTS_SESSION_LOCK | WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT => Lectura::Bloquea,
        WTS_SESSION_UNLOCK => Lectura::Desbloquea,
        WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT => Lectura::Preguntar,
        _ => Lectura::Nada,
    }
}

/// Lo que dice `WTSINFOEX_LEVEL1_W`: desconectada, o los `SessionFlags`
/// (`WTS_SESSIONSTATE_LOCK` = 0, `WTS_SESSIONSTATE_UNLOCK` = 1, -1 si no
/// se sabe). `None`: no se sabe.
pub fn bloqueada_segun(desconectada: bool, banderas: i32) -> Option<bool> {
    if desconectada {
        return Some(true);
    }
    match banderas {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

/// **Apunta la ventana de mensajes** para los avisos de la sesion y mira
/// como esta ahora. Una vez, al arrancar. `false` si Windows no lo admitio
/// (entonces se pregunta cada minuto).
pub fn vigilar(hwnd: HWND) -> bool {
    comprobar();
    // SAFETY: `hwnd` es la ventana de mensajes, viva; se suelta en
    // [`soltar`] antes de destruirla.
    let r = unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) };
    if let Err(e) = r {
        tracing::info!(?e, "sin aviso de la sesion: se pregunta cada minuto");
        let lanzado = std::thread::Builder::new()
            .name("sesion-respaldo".into())
            .spawn(|| {
                pindesk_sistema::hilo_de_fondo();
                loop {
                    std::thread::sleep(SIN_AVISO);
                    comprobar();
                }
            });
        if lanzado.is_err() {
            tracing::warn!("no se pudo lanzar el respaldo de la sesion");
        }
        return false;
    }
    APUNTADA.store(hwnd.0 as isize, Ordering::SeqCst);
    true
}

/// Suelta el aviso de `hwnd` si era la apuntada (al destruir la ventana).
pub fn soltar(hwnd: HWND) {
    if APUNTADA
        .compare_exchange(hwnd.0 as isize, 0, Ordering::SeqCst, Ordering::SeqCst)
        .is_ok()
    {
        // SAFETY: la ventana sigue viva (se llama antes de `DestroyWindow`)
        // y estaba apuntada.
        let _ = unsafe { WTSUnRegisterSessionNotification(hwnd) };
    }
}

/// **Un `WM_WTSSESSION_CHANGE`** (lo llama el procedimiento de la ventana).
/// Corto: apunta y toca la campana, y quien escucha solo despierta hilos.
pub fn al_cambiar_la_sesion(codigo: u32) {
    let cambio = match leer(codigo) {
        Lectura::Bloquea => presencia::poner_bloqueado(true),
        Lectura::Desbloquea => presencia::poner_bloqueado(false),
        Lectura::Preguntar => comprobar(),
        Lectura::Nada => false,
    };
    if cambio {
        tracing::info!(
            codigo,
            presencia = ?presencia::presencia_del_usuario(),
            "sesion: cambio la presencia"
        );
        // Bloqueada, lo decorativo de las ventanas se paro
        // (`reloj_pantalla::decorado_a_la_vista`): al volver, que despierten
        // y lo pongan en marcha sin esperar a que se toque nada.
        if presencia::presencia_del_usuario() == presencia::Presencia::Activo {
            crate::memoria_baja::despertar_las_ventanas();
        }
    }
}

/// Pregunta a Windows si la sesion esta bloqueada y lo apunta. Devuelve si
/// cambio algo.
pub fn comprobar() -> bool {
    match bloqueada() {
        Some(b) => presencia::poner_bloqueado(b),
        None => false,
    }
}

/// Si esta sesion esta bloqueada o desconectada, segun Windows.
fn bloqueada() -> Option<bool> {
    let mut buf = windows::core::PWSTR::null();
    let mut n = 0u32;
    // SAFETY: Windows deja en `buf` un `WTSINFOEXW` suyo, que se libera con
    // `WTSFreeMemory` abajo.
    unsafe {
        WTSQuerySessionInformationW(
            Some(WTS_CURRENT_SERVER_HANDLE),
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &mut buf,
            &mut n,
        )
    }
    .ok()?;
    if buf.is_null() {
        return None;
    }
    let leido = if (n as usize) >= size_of::<WTSINFOEXW>() {
        // SAFETY: `buf` apunta a `n` bytes de Windows, que caben un
        // `WTSINFOEXW`; con nivel 1, la union es `WTSInfoExLevel1`.
        let info = unsafe { &*(buf.0 as *const WTSINFOEXW) };
        (info.Level == 1).then(|| {
            // SAFETY: nivel 1, ver arriba.
            let l1 = unsafe { info.Data.WTSInfoExLevel1 };
            bloqueada_segun(l1.SessionState == WTSDisconnected, l1.SessionFlags)
        })
    } else {
        None
    };
    // SAFETY: `buf` es de WTSQuerySessionInformationW y no se usa despues.
    unsafe { WTSFreeMemory(buf.0 as *mut std::ffi::c_void) };
    leido.flatten()
}

/// `GUID_ENERGY_SAVER_STATUS` (Windows 11 24H2; el crate `windows` aun no
/// lo trae): 0 apagado, 1 normal, 2 ahorro alto.
const GUID_ENERGY_SAVER_STATUS: windows::core::GUID =
    windows::core::GUID::from_u128(0x550e8400_e29b_41d4_a716_446655440000);
/// `GUID_ACDC_POWER_SOURCE`: 0 enchufado, 1 bateria, 2 un SAI.
const GUID_ACDC_POWER_SOURCE: windows::core::GUID =
    windows::core::GUID::from_u128(0x5d3e9a59_e9d5_4b00_a6bd_ff34ff516548);
/// `GUID_POWER_SAVING_STATUS`: el ahorro de bateria, 0 o 1.
const GUID_POWER_SAVING_STATUS: windows::core::GUID =
    windows::core::GUID::from_u128(0xe00958c0_c213_4ace_ac77_fecced2eeea5);

/// Que aviso de la corriente es, con su valor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Corriente {
    /// Con bateria (o un SAI) y no enchufado.
    Bateria(bool),
    /// Un ahorro, encendido o no.
    Ahorro(presencia::Ahorro, bool),
}

/// Lo puro del aviso: el ajuste que cambio y su valor (un `DWORD`).
pub fn leer_corriente(ajuste: &windows::core::GUID, valor: u32) -> Option<Corriente> {
    if *ajuste == GUID_ACDC_POWER_SOURCE {
        Some(Corriente::Bateria(valor != 0))
    } else if *ajuste == GUID_POWER_SAVING_STATUS {
        Some(Corriente::Ahorro(presencia::Ahorro::Bateria, valor != 0))
    } else if *ajuste == GUID_ENERGY_SAVER_STATUS {
        Some(Corriente::Ahorro(presencia::Ahorro::Energia, valor != 0))
    } else {
        None
    }
}

/// **Apunta los avisos de la corriente** (una vez, al arrancar). Dice cuantos
/// admitio Windows (el de ahorro de energia solo existe en Windows 11).
/// Viven lo que la aplicacion: no se sueltan.
pub fn vigilar_energia() -> usize {
    use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
    use windows::Win32::System::Power::{
        DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, POWERBROADCAST_SETTING,
        PowerSettingRegisterNotification,
    };
    use windows::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_POWERSETTINGCHANGE};

    unsafe extern "system" fn al_cambiar(
        _contexto: *const std::ffi::c_void,
        tipo: u32,
        ajuste: *const std::ffi::c_void,
    ) -> u32 {
        if tipo != PBT_POWERSETTINGCHANGE || ajuste.is_null() {
            return 0;
        }
        // SAFETY: con PBT_POWERSETTINGCHANGE, Windows pasa un
        // POWERBROADCAST_SETTING vivo durante la llamada, con `DataLength`
        // bytes en `Data`.
        let (guid, valor) = unsafe {
            let s = &*(ajuste as *const POWERBROADCAST_SETTING);
            if (s.DataLength as usize) < size_of::<u32>() {
                return 0;
            }
            let datos = std::ptr::addr_of!(s.Data) as *const u8;
            (
                s.PowerSetting,
                std::ptr::read_unaligned(datos as *const u32),
            )
        };
        let cambio = match leer_corriente(&guid, valor) {
            Some(Corriente::Bateria(si)) => presencia::poner_en_bateria(si),
            Some(Corriente::Ahorro(de, si)) => presencia::poner_ahorro(de, si),
            None => false,
        };
        if cambio {
            tracing::info!(
                bateria = presencia::en_bateria(),
                ahorro = presencia::ahorro_de_energia(),
                "corriente: cambio"
            );
        }
        0
    }

    // Filtrado a proposito: Windows puede llamar mientras viva el proceso.
    let parametros: &'static mut DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS =
        Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(al_cambiar),
            Context: std::ptr::null_mut(),
        }));
    let destino = HANDLE(parametros as *mut DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS as *mut _);
    let mut admitidos = 0;
    for guid in [
        GUID_ACDC_POWER_SOURCE,
        GUID_POWER_SAVING_STATUS,
        GUID_ENERGY_SAVER_STATUS,
    ] {
        let mut registro: *mut std::ffi::c_void = std::ptr::null_mut();
        // SAFETY: `parametros` vive lo que el proceso; con
        // DEVICE_NOTIFY_CALLBACK el destino es un puntero a esa estructura.
        let r = unsafe {
            PowerSettingRegisterNotification(&guid, DEVICE_NOTIFY_CALLBACK, destino, &mut registro)
        };
        if r == ERROR_SUCCESS {
            admitidos += 1;
        } else {
            tracing::info!(?guid, ?r, "corriente: aviso no admitido");
        }
    }
    admitidos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_avisos_de_la_corriente_se_leen() {
        assert_eq!(
            leer_corriente(&GUID_ACDC_POWER_SOURCE, 1),
            Some(Corriente::Bateria(true))
        );
        assert_eq!(
            leer_corriente(&GUID_ACDC_POWER_SOURCE, 0),
            Some(Corriente::Bateria(false))
        );
        assert_eq!(
            leer_corriente(&GUID_POWER_SAVING_STATUS, 1),
            Some(Corriente::Ahorro(presencia::Ahorro::Bateria, true))
        );
        // El de energia: 1 normal y 2 alto son los dos «encendido».
        assert_eq!(
            leer_corriente(&GUID_ENERGY_SAVER_STATUS, 2),
            Some(Corriente::Ahorro(presencia::Ahorro::Energia, true))
        );
        assert_eq!(
            leer_corriente(&GUID_ENERGY_SAVER_STATUS, 0),
            Some(Corriente::Ahorro(presencia::Ahorro::Energia, false))
        );
        // Caso negativo: otro ajuste no dice nada.
        assert_eq!(leer_corriente(&windows::core::GUID::zeroed(), 1), None);
    }

    #[test]
    fn bloquear_y_desconectar_bloquean_y_conectar_pregunta() {
        assert_eq!(leer(WTS_SESSION_LOCK), Lectura::Bloquea);
        assert_eq!(leer(WTS_CONSOLE_DISCONNECT), Lectura::Bloquea);
        assert_eq!(leer(WTS_REMOTE_DISCONNECT), Lectura::Bloquea);
        assert_eq!(leer(WTS_SESSION_UNLOCK), Lectura::Desbloquea);
        assert_eq!(leer(WTS_CONSOLE_CONNECT), Lectura::Preguntar);
        assert_eq!(leer(WTS_REMOTE_CONNECT), Lectura::Preguntar);
        // Caso negativo: iniciar sesion (5) o el control remoto (9).
        assert_eq!(leer(5), Lectura::Nada);
        assert_eq!(leer(9), Lectura::Nada);
    }

    #[test]
    fn lo_que_dice_windows_de_la_sesion() {
        assert_eq!(bloqueada_segun(false, 0), Some(true));
        assert_eq!(bloqueada_segun(false, 1), Some(false));
        assert_eq!(
            bloqueada_segun(false, -1),
            None,
            "caso negativo: no se sabe"
        );
        assert_eq!(
            bloqueada_segun(true, 1),
            Some(true),
            "desconectada: nadie mira"
        );
    }

    #[test]
    fn la_sesion_de_las_pruebas_se_puede_preguntar() {
        // En la CI de Windows hay sesion (de servicio, puede que sin
        // escritorio): lo que importa es que preguntar no reviente.
        let _ = bloqueada();
    }
}
