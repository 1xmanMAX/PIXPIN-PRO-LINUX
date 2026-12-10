//! **Una sola PinDesk por sesion**, con un enchufe Unix en
//! `$XDG_RUNTIME_DIR/pindesk.sock`. La primera copia escucha; las demas le
//! mandan su orden y se van. Es lo que en Windows hace el mutex con nombre y
//! `WM_COPYDATA` (`pindesk-shell/src/instancia.rs`), y lo que permite que un
//! atajo del escritorio (`pindesk capturar`) llegue a la app en marcha.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::Duration;

use crate::orden::Orden;

/// Donde vive el enchufe. `$XDG_RUNTIME_DIR` es solo del usuario y se borra
/// al cerrar la sesion; sin el, una ruta en `/tmp` con el uid.
pub fn ruta_del_enchufe() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR").filter(|d| !d.is_empty()) {
        Some(d) => PathBuf::from(d).join("pindesk.sock"),
        // SAFETY: getuid no falla ni toca memoria.
        None => PathBuf::from(format!("/tmp/pindesk-{}.sock", unsafe { libc::getuid() })),
    }
}

/// Manda `ordenes` a la PinDesk que ya corre (ninguna: solo mira si
/// corre). `Ok(false)` si no corre ninguna.
pub fn mandar(ordenes: &[Orden]) -> std::io::Result<bool> {
    let ruta = ruta_del_enchufe();
    let mut c = match UnixStream::connect(&ruta) {
        Ok(c) => c,
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
            ) =>
        {
            return Ok(false);
        }
        Err(e) => return Err(e),
    };
    c.set_write_timeout(Some(Duration::from_secs(2)))?;
    for o in ordenes {
        writeln!(c, "{}", o.a_linea())?;
    }
    Ok(true)
}

/// Se queda con el enchufe: a partir de aqui esta es la PinDesk de la
/// sesion. `None` si otra ya escucha. Un enchufe que quedo de una PinDesk que
/// se cerro de golpe (nadie contesta) se borra y se vuelve a crear.
pub fn escuchar(al_llegar: impl Fn(Orden) + Send + 'static) -> std::io::Result<Option<Guardia>> {
    let ruta = ruta_del_enchufe();
    if UnixStream::connect(&ruta).is_ok() {
        return Ok(None);
    }
    let _ = std::fs::remove_file(&ruta);
    let oyente = UnixListener::bind(&ruta)?;
    std::fs::set_permissions(&ruta, std::fs::Permissions::from_mode(0o600))?;
    std::thread::Builder::new()
        .name("pindesk-instancia".into())
        .spawn(move || {
            for c in oyente.incoming().flatten() {
                let _ = c.set_read_timeout(Some(Duration::from_secs(2)));
                for linea in BufReader::new(c).lines().map_while(Result::ok) {
                    if let Some(o) = Orden::de_linea(&linea) {
                        al_llegar(o);
                    }
                }
            }
        })?;
    Ok(Some(Guardia(ruta)))
}

/// Borra el enchufe al cerrar la app.
pub struct Guardia(PathBuf);

impl Drop for Guardia {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
