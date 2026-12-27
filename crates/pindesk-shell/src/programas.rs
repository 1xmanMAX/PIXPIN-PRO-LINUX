//! **Los programas del menu Inicio** (para «Buscar en PinDesk»): la carpeta
//! virtual `shell:AppsFolder`, que junta los de siempre y los de la Store con
//! el nombre que se ve. Se abren con `ShellExecute` sobre
//! `shell:AppsFolder\<id>` ([`crate::abrir::abrir`]).

use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::{
    BHID_EnumItems, IEnumShellItems, IShellItem, SHCreateItemFromParsingName, SIGDN,
    SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING,
};
use windows::core::w;

/// Nunca mas de estos: una carpeta rota no deja el hilo dando vueltas.
const TOPE: usize = 5_000;

/// El nombre y el identificador de cada programa, en el orden de Windows.
/// Lee del disco (decimas de segundo): fuera del hilo de la ventana, y con
/// COM iniciado ([`crate::ComDelHilo`]).
pub fn listar() -> windows::core::Result<Vec<(String, String)>> {
    let mut v = Vec::new();
    // SAFETY: COM lo inicio quien llama en este hilo; las interfaces son
    // propias y se sueltan solas, y `Next` escribe como mucho un elemento en
    // un hueco de uno.
    unsafe {
        let carpeta: IShellItem = SHCreateItemFromParsingName(w!("shell:AppsFolder"), None)?;
        let lista: IEnumShellItems = carpeta.BindToHandler(None, &BHID_EnumItems)?;
        while v.len() < TOPE {
            let mut hueco = [None];
            // Al acabar da S_FALSE, sin nada en el hueco.
            if lista.Next(&mut hueco, None).is_err() {
                break;
            }
            let Some(uno) = hueco[0].take() else {
                break;
            };
            if let (Some(nombre), Some(id)) = (
                nombre_de(&uno, SIGDN_NORMALDISPLAY),
                nombre_de(&uno, SIGDN_PARENTRELATIVEPARSING),
            ) {
                v.push((nombre, id));
            }
        }
    }
    Ok(v)
}

fn nombre_de(uno: &IShellItem, cual: SIGDN) -> Option<String> {
    // SAFETY: Windows da una cadena acabada en cero que es nuestra; se copia
    // y se libera una vez con el liberador de COM.
    unsafe {
        let p = uno.GetDisplayName(cual).ok()?;
        let t = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const core::ffi::c_void));
        t.filter(|t| !t.trim().is_empty())
    }
}
