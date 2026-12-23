//! **Lo que dice el escritorio de Linux** y que PinDesk sigue en vez de
//! traer su propio criterio, como hace cualquier app de GNOME o KDE:
//!
//! - **Claro u oscuro**: la preferencia del sistema
//!   (`org.freedesktop.appearance color-scheme` del portal de ajustes, la
//!   que cambian GNOME, KDE y los demas con su interruptor de modo oscuro);
//!   sin portal, `gsettings` de GNOME y `GTK_THEME`. `pindesk.toml` puede
//!   forzarlo (`[apariencia] tema = "claro" | "oscuro" | "sistema"`).
//! - **Donde guardar**: la carpeta de imagenes del usuario
//!   (`XDG_PICTURES_DIR` de `user-dirs.dirs`, «Imágenes» o «Pictures»),
//!   como las capturas del propio escritorio.

use std::path::{Path, PathBuf};

/// El tema que toca: `true` oscuro.
pub fn oscuro(raiz: &Path) -> bool {
    if let Ok(t) = std::env::var("PINDESK_TEMA") {
        if let Some(o) = de_nombre(&t) {
            return o;
        }
    }
    let toml = std::fs::read_to_string(raiz.join("pindesk.toml")).unwrap_or_default();
    if let Some(o) = del_toml(&toml) {
        return o;
    }
    del_sistema().unwrap_or(false)
}

fn de_nombre(t: &str) -> Option<bool> {
    match t.trim().to_lowercase().as_str() {
        "oscuro" | "dark" | "noche" => Some(true),
        "claro" | "light" | "dia" | "día" => Some(false),
        _ => None,
    }
}

fn del_toml(texto: &str) -> Option<bool> {
    let tabla = texto.parse::<toml::Table>().ok()?;
    let t = tabla.get("apariencia")?.get("tema")?.as_str()?;
    de_nombre(t)
}

/// Lo que diga el sistema, si dice algo.
pub fn del_sistema() -> Option<bool> {
    del_portal().or_else(del_gsettings).or_else(|| {
        let g = std::env::var("GTK_THEME").ok()?;
        Some(g.to_lowercase().contains("dark"))
    })
}

/// `org.freedesktop.portal.Settings.Read("org.freedesktop.appearance",
/// "color-scheme")`: 1 oscuro, 2 claro, 0 sin preferencia.
fn del_portal() -> Option<bool> {
    use zbus::zvariant::OwnedValue;
    let c = zbus::blocking::Connection::session().ok()?;
    let r = c
        .call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.Settings"),
            "Read",
            &("org.freedesktop.appearance", "color-scheme"),
        )
        .ok()?;
    let v: OwnedValue = r.body().deserialize().ok()?;
    let n = esquema_de(&v)?;
    match n {
        1 => Some(true),
        2 => Some(false),
        _ => None,
    }
}

/// El numero del esquema, venga envuelto en una o dos variantes (los
/// portales viejos devuelven `v` dentro de `v`).
fn esquema_de(v: &zbus::zvariant::Value<'_>) -> Option<u32> {
    use zbus::zvariant::Value;
    match v {
        Value::U32(n) => Some(*n),
        Value::Value(dentro) => esquema_de(dentro),
        _ => None,
    }
}

fn del_gsettings() -> Option<bool> {
    let s = std::process::Command::new("gsettings")
        .args(["get", "org.gnome.desktop.interface", "color-scheme"])
        .output()
        .ok()?;
    let t = String::from_utf8_lossy(&s.stdout);
    if t.contains("dark") {
        Some(true)
    } else if t.contains("light") {
        Some(false)
    } else {
        None
    }
}

/// La carpeta de imagenes del usuario y, dentro, `PinDesk`.
pub fn carpeta_de_imagenes() -> PathBuf {
    let casa = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| casa.join(".config"));
    let dirs = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    imagenes_de(&dirs, &casa)
        .unwrap_or_else(|| casa.join("Pictures"))
        .join("PinDesk")
}

fn imagenes_de(dirs: &str, casa: &Path) -> Option<PathBuf> {
    let linea = dirs
        .lines()
        .find(|l| l.trim_start().starts_with("XDG_PICTURES_DIR="))?;
    let v = linea.split_once('=')?.1.trim().trim_matches('"');
    let v = v.replace("$HOME", &casa.to_string_lossy());
    let v = v.trim_end_matches('/');
    (!v.is_empty() && Path::new(v) != casa).then(|| PathBuf::from(v))
}

/// **Elegir archivos** con el dialogo del escritorio: el del portal
/// (`org.freedesktop.portal.FileChooser`, el de GNOME o KDE segun donde se
/// este, y el unico que funciona dentro de Flatpak) y si no hay portal,
/// `zenity` o `kdialog`. Bloquea: se llama desde un hilo aparte. Vacio si
/// se cancelo.
pub fn elegir_archivos(titulo: &str) -> Result<Vec<PathBuf>, String> {
    match del_portal_elegir(titulo) {
        Ok(v) => return Ok(v),
        Err(e) if e == "cancelado" => return Ok(Vec::new()),
        Err(_) => {}
    }
    let intentos: [(&str, Vec<&str>); 2] = [
        (
            "zenity",
            vec![
                "--file-selection",
                "--multiple",
                "--separator=\n",
                "--title",
                titulo,
            ],
        ),
        (
            "kdialog",
            vec![
                "--getopenfilename",
                ".",
                "--multiple",
                "--separate-output",
                "--title",
                titulo,
            ],
        ),
    ];
    for (programa, args) in intentos {
        let Ok(salida) = std::process::Command::new(programa).args(&args).output() else {
            continue;
        };
        let texto = String::from_utf8_lossy(&salida.stdout);
        return Ok(texto
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(PathBuf::from)
            .collect());
    }
    Err("No hay dialogo de archivos (ni el portal del escritorio, ni zenity, ni kdialog). Arrastra el archivo a la ventana.".into())
}

/// **Donde guardar** un archivo llamado `nombre` (`.extension`): el dialogo
/// de `zenity` o `kdialog` y, sin ninguno, la carpeta de descargas. `None`
/// si se cancelo. Bloquea: se llama desde un hilo aparte.
pub fn guardar_como(nombre: &str, extension: &str) -> Option<PathBuf> {
    let ext = extension.trim_start_matches('.');
    let nombre = if ext.is_empty()
        || nombre
            .to_lowercase()
            .ends_with(&format!(".{}", ext.to_lowercase()))
    {
        nombre.to_string()
    } else {
        format!("{nombre}.{ext}")
    };
    let carpeta = carpeta_de_descargas();
    let propuesta = carpeta.join(&nombre);
    let propuesta = propuesta.to_string_lossy().into_owned();
    let intentos: [(&str, Vec<String>); 2] = [
        (
            "zenity",
            vec![
                "--file-selection".into(),
                "--save".into(),
                "--confirm-overwrite".into(),
                format!("--filename={propuesta}"),
            ],
        ),
        (
            "kdialog",
            vec!["--getsavefilename".into(), propuesta.clone()],
        ),
    ];
    for (programa, args) in intentos {
        let Ok(salida) = std::process::Command::new(programa).args(&args).output() else {
            continue;
        };
        let t = String::from_utf8_lossy(&salida.stdout).trim().to_string();
        return (!t.is_empty()).then(|| PathBuf::from(t));
    }
    let _ = std::fs::create_dir_all(&carpeta);
    Some(carpeta.join(nombre))
}

/// La carpeta de descargas (`xdg-user-dir DOWNLOAD`, o `~/Descargas`).
pub fn carpeta_de_descargas() -> PathBuf {
    let casa = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    if let Ok(o) = std::process::Command::new("xdg-user-dir")
        .arg("DOWNLOAD")
        .output()
    {
        let v = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if !v.is_empty() && Path::new(&v) != casa {
            return PathBuf::from(v);
        }
    }
    let es = casa.join("Descargas");
    if es.is_dir() {
        es
    } else {
        casa.join("Downloads")
    }
}

fn del_portal_elegir(titulo: &str) -> Result<Vec<PathBuf>, String> {
    use std::collections::HashMap;
    use zbus::zvariant::{OwnedValue, Value};
    let c = zbus::blocking::Connection::session().map_err(|e| e.to_string())?;
    let nombre = c
        .unique_name()
        .ok_or("sin nombre en el bus")?
        .trim_start_matches(':')
        .replace('.', "_");
    let token = format!("pindesk{}", std::process::id());
    let ruta = format!("/org/freedesktop/portal/desktop/request/{nombre}/{token}");
    // Escuchar la respuesta antes de pedir, para no perderla.
    let peticion = zbus::blocking::Proxy::new(
        &c,
        "org.freedesktop.portal.Desktop",
        ruta.as_str(),
        "org.freedesktop.portal.Request",
    )
    .map_err(|e| e.to_string())?;
    let mut respuestas = peticion
        .receive_signal("Response")
        .map_err(|e| e.to_string())?;
    let mut opciones: HashMap<&str, Value<'_>> = HashMap::new();
    opciones.insert("handle_token", Value::from(token.as_str()));
    opciones.insert("multiple", Value::from(true));
    c.call_method(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.portal.FileChooser"),
        "OpenFile",
        &("", titulo, opciones),
    )
    .map_err(|e| e.to_string())?;
    let m = respuestas.next().ok_or("el portal no contesto")?;
    let (codigo, resultados): (u32, HashMap<String, OwnedValue>) =
        m.body().deserialize().map_err(|e| e.to_string())?;
    if codigo != 0 {
        return Err("cancelado".into());
    }
    let uris: Vec<String> = resultados
        .get("uris")
        .and_then(|v| Vec::<String>::try_from(v.clone()).ok())
        .unwrap_or_default();
    Ok(uris.iter().filter_map(|u| de_uri(u)).collect())
}

/// `file:///home/ana/Mis%20fotos/a.png` → la ruta.
fn de_uri(u: &str) -> Option<PathBuf> {
    let resto = u.strip_prefix("file://")?;
    let b = resto.as_bytes();
    let mut v = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(n) = u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).ok()?, 16) {
                v.push(n);
                i += 3;
                continue;
            }
        }
        v.push(b[i]);
        i += 1;
    }
    use std::os::unix::ffi::OsStringExt;
    Some(PathBuf::from(std::ffi::OsString::from_vec(v)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn uris_de_archivos() {
        assert_eq!(
            de_uri("file:///home/ana/Mis%20fotos/a%C3%B1o.png"),
            Some(PathBuf::from("/home/ana/Mis fotos/año.png"))
        );
        assert_eq!(de_uri("https://x"), None);
    }

    #[test]
    fn tema_del_toml() {
        assert_eq!(del_toml("[apariencia]\ntema = \"oscuro\"\n"), Some(true));
        assert_eq!(del_toml("[apariencia]\ntema = \"claro\"\n"), Some(false));
        assert_eq!(del_toml("[apariencia]\ntema = \"sistema\"\n"), None);
        assert_eq!(del_toml(""), None);
    }

    #[test]
    fn carpeta_de_imagenes_de_user_dirs() {
        let casa = Path::new("/home/ana");
        let d = "# comentario\nXDG_DESKTOP_DIR=\"$HOME/Escritorio\"\nXDG_PICTURES_DIR=\"$HOME/Imágenes\"\n";
        assert_eq!(
            imagenes_de(d, casa),
            Some(PathBuf::from("/home/ana/Imágenes"))
        );
        // Apuntar a la casa es «sin carpeta» segun la especificacion.
        assert_eq!(imagenes_de("XDG_PICTURES_DIR=\"$HOME/\"", casa), None);
        assert_eq!(imagenes_de("", casa), None);
    }
}
