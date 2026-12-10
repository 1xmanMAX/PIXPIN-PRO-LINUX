//! **Los fotogramas de DWM, para medir** cuanto tarda lo que se arrastra en
//! llegar a la pantalla (`PINDESK_MEDIR_ARRASTRE`, ver
//! `docs/investigacion/2026-11-11-arrastre-del-lienzo.md`).
//!
//! En Windows 11 DirectComposition dice, de cada fotograma que compone DWM,
//! cuando empezo y para cuando lo quiere en pantalla
//! (`DCompositionGetFrameId` y `DCompositionGetStatistics`). En Windows 10
//! esas dos funciones **no existen**: no se enlazan, se buscan en
//! `dcomp.dll` al primer uso (`GetProcAddress`). Si no estan, todo devuelve
//! `None` y quien mide se queda con la estimacion de siempre
//! (`IDCompositionDevice::GetFrameStatistics`, desde Windows 8).
//!
//! Solo lee: ni espera a DWM ni toca el arbol de composicion. Las horas van
//! en ticks del contador de rendimiento, el reloj que usan DWM y DXGI.

use std::sync::OnceLock;

use windows::Win32::Graphics::DirectComposition::{
    COMPOSITION_FRAME_ID_COMPLETED, COMPOSITION_FRAME_ID_CREATED, COMPOSITION_FRAME_ID_TYPE,
    COMPOSITION_FRAME_STATS, COMPOSITION_TARGET_ID,
};
use windows::core::HRESULT;

/// El contador de rendimiento ahora mismo.
pub fn qpc() -> i64 {
    let mut t = 0i64;
    // SAFETY: salida a una variable local; sin precondiciones.
    unsafe {
        let _ = windows::Win32::System::Performance::QueryPerformanceCounter(&mut t);
    }
    t
}

/// Ticks del contador de rendimiento por segundo.
pub fn frecuencia() -> i64 {
    static F: OnceLock<i64> = OnceLock::new();
    *F.get_or_init(|| {
        let mut f = 0i64;
        // SAFETY: salida a una variable local; sin precondiciones.
        unsafe {
            let _ = windows::Win32::System::Performance::QueryPerformanceFrequency(&mut f);
        }
        f.max(1)
    })
}

/// De ticks a milisegundos.
pub fn a_ms(ticks: i64) -> f64 {
    ticks as f64 * 1000.0 / frecuencia() as f64
}

/// Un fotograma compuesto por DWM (Windows 11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FotogramaDwm {
    pub id: u64,
    /// Cuando empezo a componerlo (ticks).
    pub inicio: i64,
    /// Cuando lo quiere en pantalla: el refresco al que va (ticks).
    pub objetivo: i64,
    /// Cada cuanto compone (ticks).
    pub periodo: i64,
}

type ObtenerId = unsafe extern "system" fn(COMPOSITION_FRAME_ID_TYPE, *mut u64) -> HRESULT;
type ObtenerEstadisticas = unsafe extern "system" fn(
    u64,
    *mut COMPOSITION_FRAME_STATS,
    u32,
    *mut COMPOSITION_TARGET_ID,
    *mut u32,
) -> HRESULT;

/// Lo que devuelve `GetProcAddress`.
type Crudo = unsafe extern "system" fn() -> isize;

struct Win11 {
    obtener_id: ObtenerId,
    obtener_estadisticas: ObtenerEstadisticas,
}

/// Las dos funciones de Windows 11, si estan.
fn win11() -> Option<&'static Win11> {
    static W: OnceLock<Option<Win11>> = OnceLock::new();
    W.get_or_init(|| {
        use windows::Win32::System::LibraryLoader::{
            GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
        };
        use windows::core::{s, w};
        // SAFETY: `dcomp.dll` ya esta cargada (la superficie crea su
        // dispositivo con ella) y, si no, se carga de System32; los nombres
        // son constantes. Los punteros que da `GetProcAddress` se convierten
        // a la firma documentada de cada funcion en `dcomp.h`, y la
        // biblioteca no se descarga nunca (ni `FreeLibrary` ni cuenta que lo
        // haga), asi que siguen valiendo toda la vida del proceso.
        unsafe {
            let modulo = GetModuleHandleW(w!("dcomp.dll"))
                .or_else(|_| LoadLibraryExW(w!("dcomp.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32))
                .ok()?;
            let id = GetProcAddress(modulo, s!("DCompositionGetFrameId"))?;
            let est = GetProcAddress(modulo, s!("DCompositionGetStatistics"))?;
            Some(Win11 {
                obtener_id: std::mem::transmute::<Crudo, ObtenerId>(id),
                obtener_estadisticas: std::mem::transmute::<Crudo, ObtenerEstadisticas>(est),
            })
        }
    })
    .as_ref()
}

/// Si este Windows dice de cada fotograma de DWM cuando va a pantalla.
pub fn hay_fotogramas_de_windows_11() -> bool {
    win11().is_some()
}

fn id(tipo: COMPOSITION_FRAME_ID_TYPE) -> Option<u64> {
    let w = win11()?;
    let mut id = 0u64;
    // SAFETY: la funcion es la de `dcomp.dll` con su firma; la salida es
    // local.
    unsafe { (w.obtener_id)(tipo, &mut id) }.ok().ok()?;
    Some(id)
}

/// El ultimo fotograma que DWM ha empezado a componer.
pub fn ultimo_empezado() -> Option<u64> {
    id(COMPOSITION_FRAME_ID_CREATED)
}

/// El ultimo fotograma que DWM ha terminado (ya se sabe para cuando era).
pub fn ultimo_terminado() -> Option<u64> {
    id(COMPOSITION_FRAME_ID_COMPLETED)
}

/// Lo que se sabe del fotograma `id`.
pub fn fotograma(id: u64) -> Option<FotogramaDwm> {
    let w = win11()?;
    let mut e = COMPOSITION_FRAME_STATS::default();
    // SAFETY: sin objetivos que pedir (cuenta 0 y punteros nulos, como
    // permite la API); la salida es local.
    unsafe { (w.obtener_estadisticas)(id, &mut e, 0, std::ptr::null_mut(), std::ptr::null_mut()) }
        .ok()
        .ok()?;
    Some(FotogramaDwm {
        id,
        inicio: e.startTime as i64,
        objetivo: e.targetTime as i64,
        periodo: e.framePeriod as i64,
    })
}

/// **En que fotograma entro algo publicado a la hora `publicado`**: el
/// primero que DWM empezo despues (un `Commit` o un `Present` se recogen al
/// empezar a componer, no a mitad). De entre `fotogramas`, en orden.
pub fn el_que_lo_recoge(publicado: i64, fotogramas: &[FotogramaDwm]) -> Option<FotogramaDwm> {
    fotogramas.iter().copied().find(|f| f.inicio >= publicado)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn f(id: u64, inicio: i64) -> FotogramaDwm {
        FotogramaDwm {
            id,
            inicio,
            objetivo: inicio + 166_667,
            periodo: 166_667,
        }
    }

    #[test]
    fn lo_publicado_entra_en_el_primer_fotograma_que_empieza_despues() {
        let lista = [f(10, 1_000), f(11, 167_667), f(12, 334_334)];
        assert_eq!(el_que_lo_recoge(500, &lista).map(|f| f.id), Some(11));
        assert_eq!(el_que_lo_recoge(1_000, &lista).map(|f| f.id), Some(10));
        assert_eq!(el_que_lo_recoge(400_000, &lista), None);
    }

    #[test]
    fn el_reloj_dice_milisegundos() {
        assert!(frecuencia() > 0);
        assert!((a_ms(frecuencia()) - 1000.0).abs() < 1e-6);
        let a = qpc();
        assert!(qpc() >= a);
    }
}
