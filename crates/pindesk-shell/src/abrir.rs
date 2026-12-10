//! Abrir un fichero con su aplicacion, o enseñarlo en el Explorador.
//!
//! Las dos cosas que espera quien tiene una ficha de archivo pineada:
//! doble clic la abre, y «Abrir ubicacion» lleva a su carpeta con el
//! fichero YA seleccionado, que es distinto (y mas util) que abrir la
//! carpeta a secas.
//!
//! **Con rustyfiles si esta** (7-dic-2026): «Abrir ubicacion» y abrir una
//! carpeta van a rustyfiles, el gestor de archivos del dueño, si esta
//! instalado y el ajuste «Abrir carpetas con rustyfiles» no lo apago; si no
//! esta o no arranca, al Explorador como siempre. La eleccion y los
//! argumentos son puros (`pindesk_explorador`); aqui solo se lanza.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};

use windows::Win32::UI::Shell::{
    ASSOCF_INIT_IGNOREUNKNOWN, ASSOCF_NOTRUNCATE, ASSOCSTR, ASSOCSTR_COMMAND,
    ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

/// El valor por debajo del cual `ShellExecuteW` devuelve un codigo de error
/// en vez de un handle de instancia. Es la comprobacion que documenta la
/// propia API, y no comprobarla convierte un fallo en un silencio.
const EXITO_MINIMO: isize = 32;

/// El ajuste `[integraciones] rustyfiles`: 0 sin tocar (si esta
/// instalado), 1 encendido, 2 apagado. Lo pone la app al arrancar y al
/// cerrar Ajustes ([`fijar_rustyfiles`]).
static RUSTYFILES: AtomicU8 = AtomicU8::new(0);

/// Lo que dice el ajuste «Abrir carpetas con rustyfiles» (`None`: sin
/// tocar, que vale «si esta instalado»).
pub fn fijar_rustyfiles(ajuste: Option<bool>) {
    let v = match ajuste {
        None => 0,
        Some(true) => 1,
        Some(false) => 2,
    };
    RUSTYFILES.store(v, Ordering::Relaxed);
}

fn ajuste_rustyfiles() -> Option<bool> {
    match RUSTYFILES.load(Ordering::Relaxed) {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// **rustyfiles, si esta instalado** para este usuario (sus dos
/// instaladores, `pindesk_explorador::donde_se_instala`).
pub fn rustyfiles_instalado() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    pindesk_explorador::rustyfiles_instalado(local.as_deref(), Path::is_file)
}

/// El rustyfiles con que se abre, si se abre con el.
fn rustyfiles_elegido() -> Option<PathBuf> {
    let exe = rustyfiles_instalado();
    pindesk_explorador::con_rustyfiles(ajuste_rustyfiles(), exe.is_some())
        .then_some(exe)
        .flatten()
}

/// Lanza un paso del plan. `false` si no arranco.
fn lanzar(l: &pindesk_explorador::Lanzamiento) -> bool {
    use pindesk_explorador::Argumento;
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(&l.programa);
    for a in &l.argumentos {
        match a {
            Argumento::Normal(t) => {
                c.arg(t);
            }
            Argumento::Crudo(t) => {
                c.raw_arg(t);
            }
        }
    }
    match c.spawn() {
        Ok(_) => true,
        Err(e) => {
            tracing::warn!(?e, programa = %l.programa.display(), "no se pudo ensenar la carpeta");
            false
        }
    }
}

/// Prueba con rustyfiles (si se usa). `true` si arranco.
fn probar_rustyfiles(que: pindesk_explorador::Que) -> bool {
    let Some(exe) = rustyfiles_elegido() else {
        return false;
    };
    lanzar(&pindesk_explorador::con_el_gestor(&exe, que))
}

/// Abre el fichero o la carpeta con la aplicacion predeterminada. Una
/// carpeta, con rustyfiles si esta (ver el principio).
pub fn abrir(ruta: &Path) -> windows::core::Result<()> {
    if ruta.is_dir() && probar_rustyfiles(pindesk_explorador::Que::Carpeta(ruta)) {
        return Ok(());
    }
    let objetivo = HSTRING::from(ruta.as_os_str());
    // SAFETY: cadenas vivas durante toda la llamada; ShellExecuteW no
    // retiene ninguno de los punteros.
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(objetivo.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if r.0 as isize <= EXITO_MINIMO {
        return Err(windows::core::Error::from_thread());
    }
    Ok(())
}

/// **Imprime el fichero con su aplicacion** (el verbo «print» del
/// Explorador, el «Imprimir» de su menu contextual): lo que el visor no sabe
/// pintar en papel por si mismo, como un `.doc` o un `.xls` que se ven con la
/// vista previa de Office. Error si ninguna aplicacion registra ese verbo.
pub fn imprimir_con_su_app(ruta: &Path) -> windows::core::Result<()> {
    let objetivo = HSTRING::from(ruta.as_os_str());
    // SAFETY: igual que en `abrir`.
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("print"),
            PCWSTR(objetivo.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if r.0 as isize <= EXITO_MINIMO {
        return Err(windows::core::Error::from_thread());
    }
    Ok(())
}

/// **El verbo con que se edita** un archivo de esta extension: «edit» si
/// alguna aplicacion lo registra (el Bloc de notas para un `.html`, Word en
/// modo edicion) y si no «open» (Excel con un `.csv`).
fn verbo_de_editar(ruta: &Path) -> &'static str {
    if consultar(ruta, ASSOCSTR_COMMAND, "edit").is_some() {
        "edit"
    } else {
        "open"
    }
}

/// Lo que dice el registro de la extension de `ruta` (`que`), con `verbo`.
fn consultar(ruta: &Path, que: ASSOCSTR, verbo: &str) -> Option<String> {
    let ext = ruta.extension()?.to_string_lossy().to_string();
    let asoc = HSTRING::from(format!(".{ext}"));
    let verbo = HSTRING::from(verbo);
    let mut buf = [0u16; 512];
    let mut largo = buf.len() as u32;
    // SAFETY: las cadenas viven como HSTRING durante la llamada; el buffer es
    // propio y `largo` dice cuantos caracteres caben.
    let hr = unsafe {
        AssocQueryStringW(
            ASSOCF_NOTRUNCATE | ASSOCF_INIT_IGNOREUNKNOWN,
            que,
            &asoc,
            &verbo,
            Some(windows::core::PWSTR(buf.as_mut_ptr())),
            &mut largo,
        )
    };
    if hr.is_err() {
        return None;
    }
    let n = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..n]))
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
}

/// **Con que aplicacion se editaria** `ruta` (su nombre para ensenarlo:
/// «Microsoft Word», «Bloc de notas»), o `None` si Windows no tiene ninguna.
pub fn app_para_editar(ruta: &Path) -> Option<String> {
    consultar(ruta, ASSOCSTR_FRIENDLYAPPNAME, verbo_de_editar(ruta))
}

/// **Abre `ruta` para editarla** con su aplicacion (Android 0.223, «Editar en
/// Universal Editor»: alli otra app del telefono; aqui la de Windows). La
/// aplicacion guarda encima del mismo archivo.
pub fn editar(ruta: &Path) -> windows::core::Result<()> {
    let objetivo = HSTRING::from(ruta.as_os_str());
    let verbo = HSTRING::from(verbo_de_editar(ruta));
    // SAFETY: igual que en `abrir`.
    let r = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verbo.as_ptr()),
            PCWSTR(objetivo.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if r.0 as isize <= EXITO_MINIMO {
        return Err(windows::core::Error::from_thread());
    }
    Ok(())
}

/// Abre el Explorador con el fichero seleccionado (o rustyfiles, si esta:
/// ver el principio).
pub fn abrir_ubicacion(ruta: &Path) -> windows::core::Result<()> {
    if probar_rustyfiles(pindesk_explorador::Que::Senalar(ruta)) {
        return Ok(());
    }
    // Las comillas importan: sin ellas, una ruta con espacios llega al
    // Explorador partida en trozos y abre la carpeta equivocada.
    let parametros = HSTRING::from(format!("/select,\"{}\"", ruta.display()));
    // SAFETY: igual que arriba; explorer.exe es el ejecutable del sistema.
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            w!("explorer.exe"),
            PCWSTR(parametros.as_ptr()),
            None,
            SW_SHOWNORMAL,
        )
    };
    if r.0 as isize <= EXITO_MINIMO {
        return Err(windows::core::Error::from_thread());
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn abrir_una_ruta_inexistente_da_error_en_vez_de_fingir_exito() {
        // Caso negativo: sin comprobar el valor de retorno, ShellExecuteW
        // "funciona" siempre y el usuario ve que no pasa nada sin saber por
        // que. No abre ninguna ventana porque la ruta no existe.
        assert!(abrir(Path::new(r"Z:\no\existe\nada.qqq")).is_err());
    }

    #[test]
    fn editar_una_ruta_inexistente_da_error_y_sin_extension_no_hay_app() {
        assert!(editar(Path::new(r"Z:\no\existe\nada.qqq")).is_err());
        assert_eq!(app_para_editar(Path::new(r"C:\sin-extension")), None);
        assert_eq!(
            app_para_editar(Path::new(r"C:\x.extension-que-nadie-tiene")),
            None
        );
    }
}
