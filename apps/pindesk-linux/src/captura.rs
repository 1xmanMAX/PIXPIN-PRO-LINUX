//! **Congelar la pantalla**: lo que en Windows hace `pindesk-capture` con
//! DXGI/Windows.Graphics.Capture.
//!
//! - **X11**: `GetImage` de la ventana raiz (todas las pantallas de una
//!   vez) y los monitores de RandR para saber donde esta cada uno.
//! - **Wayland**: ningun programa puede leer la pantalla por su cuenta; se
//!   le pide al portal de escritorio (`org.freedesktop.portal.Screenshot`,
//!   el que usan GNOME, KDE, Sway/Hyprland con xdg-desktop-portal-wlr...). La
//!   primera vez el escritorio puede preguntar al usuario si deja.
//!
//! Se llama desde un hilo aparte: el portal puede tardar (o esperar al
//! permiso) y la interfaz no se queda colgada mientras.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use crate::pixeles::{Imagen, Rect};

/// La pantalla congelada y donde cae cada monitor dentro de ella.
#[derive(Debug, Clone)]
pub struct Pantalla {
    pub imagen: Imagen,
    /// En pixeles de `imagen`. Nunca vacio (al menos la imagen entera).
    pub monitores: Vec<Rect>,
}

/// Que hay debajo: decide como se captura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sesion {
    X11,
    Wayland,
}

pub fn sesion() -> Sesion {
    sesion_de(
        std::env::var("XDG_SESSION_TYPE").ok().as_deref(),
        std::env::var_os("WAYLAND_DISPLAY").is_some(),
    )
}

fn sesion_de(tipo: Option<&str>, hay_wayland: bool) -> Sesion {
    match tipo {
        Some("wayland") => Sesion::Wayland,
        Some("x11") => Sesion::X11,
        _ if hay_wayland => Sesion::Wayland,
        _ => Sesion::X11,
    }
}

pub fn capturar() -> Result<Pantalla, String> {
    match sesion() {
        Sesion::X11 => capturar_x11(),
        Sesion::Wayland => capturar_portal(),
    }
}

fn capturar_x11() -> Result<Pantalla, String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::randr::ConnectionExt as _;
    use x11rb::protocol::xproto::{ConnectionExt as _, ImageFormat};

    let (c, n) = x11rb::connect(None).map_err(|e| format!("X11: {e}"))?;
    let pantalla = &c.setup().roots[n];
    let raiz = pantalla.root;
    let (w, h) = (pantalla.width_in_pixels, pantalla.height_in_pixels);
    let profundidad = pantalla.root_depth;
    let bpp = c
        .setup()
        .pixmap_formats
        .iter()
        .find(|f| f.depth == profundidad)
        .map(|f| f.bits_per_pixel)
        .unwrap_or(0);
    if bpp != 32 || !(24..=32).contains(&profundidad) {
        return Err(format!(
            "X11: pantalla de {profundidad} bits ({bpp} por pixel) no soportada"
        ));
    }
    let r = c
        .get_image(ImageFormat::Z_PIXMAP, raiz, 0, 0, w, h, !0)
        .map_err(|e| format!("X11: {e}"))?
        .reply()
        .map_err(|e| format!("X11 GetImage: {e}"))?;
    let imagen = Imagen::de_bgrx(u32::from(w), u32::from(h), &r.data);

    let mut monitores: Vec<Rect> = c
        .randr_get_monitors(raiz, true)
        .ok()
        .and_then(|m| m.reply().ok())
        .map(|m| {
            m.monitors
                .iter()
                .map(|m| {
                    Rect::nuevo(
                        i32::from(m.x),
                        i32::from(m.y),
                        i32::from(m.width),
                        i32::from(m.height),
                    )
                })
                .filter(|r| !r.vacio())
                .collect()
        })
        .unwrap_or_default();
    if monitores.is_empty() {
        monitores.push(imagen.rect());
    }
    Ok(Pantalla { imagen, monitores })
}

fn capturar_portal() -> Result<Pantalla, String> {
    let ruta = pedir_al_portal().map_err(|e| format!("portal de captura: {e}"))?;
    let leida = crate::datos::leer_imagen(&ruta);
    // El portal deja el fichero donde quiere (GNOME, en Imagenes). Es una
    // captura que el usuario no pidio guardar: se borra si es temporal o
    // si acaba de nacer en Imagenes con el nombre del portal.
    if es_fichero_del_portal(&ruta) {
        let _ = std::fs::remove_file(&ruta);
    }
    let imagen = leida?;
    let monitores = vec![imagen.rect()];
    Ok(Pantalla { imagen, monitores })
}

fn es_fichero_del_portal(ruta: &std::path::Path) -> bool {
    let nombre = ruta
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let temporal = ["/tmp/", "/run/user/", "/.cache/"]
        .iter()
        .any(|t| ruta.to_string_lossy().contains(t));
    let reciente = std::fs::metadata(ruta)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|d| d < Duration::from_secs(30));
    temporal || (reciente && (nombre.starts_with("screenshot") || nombre.starts_with("captura")))
}

/// `Screenshot` del portal sin dialogo (`interactive = false`) y la
/// respuesta por la senal `Response` del `Request`.
fn pedir_al_portal() -> Result<PathBuf, String> {
    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

    let con = Connection::session().map_err(|e| e.to_string())?;
    let remitente = con
        .unique_name()
        .ok_or("sin nombre en el bus")?
        .trim_start_matches(':')
        .replace('.', "_");
    let ficha = format!("pindesk{}", std::process::id());
    let camino = format!("/org/freedesktop/portal/desktop/request/{remitente}/{ficha}");
    // Se escucha la respuesta ANTES de pedir: si no, una respuesta rapida
    // se perderia.
    let peticion = Proxy::new(
        &con,
        "org.freedesktop.portal.Desktop",
        camino.as_str(),
        "org.freedesktop.portal.Request",
    )
    .map_err(|e| e.to_string())?;
    let mut respuestas = peticion
        .receive_signal("Response")
        .map_err(|e| e.to_string())?;
    let portal = Proxy::new(
        &con,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Screenshot",
    )
    .map_err(|e| e.to_string())?;
    let mut opciones: HashMap<&str, Value> = HashMap::new();
    opciones.insert("handle_token", Value::from(ficha.as_str()));
    opciones.insert("interactive", Value::from(false));
    let _: OwnedObjectPath = portal
        .call("Screenshot", &("", opciones))
        .map_err(|e| e.to_string())?;
    let msg = respuestas.next().ok_or("el portal no contesto")?;
    let (codigo, resultados): (u32, HashMap<String, OwnedValue>) =
        msg.body().deserialize().map_err(|e| e.to_string())?;
    match codigo {
        0 => {}
        1 => return Err("el usuario no dio permiso".into()),
        _ => return Err("el portal no pudo capturar".into()),
    }
    let uri: String = resultados
        .get("uri")
        .and_then(|v| String::try_from(v.clone()).ok())
        .ok_or("el portal no dio la ruta")?;
    ruta_de_uri(&uri).ok_or_else(|| format!("ruta rara del portal: {uri}"))
}

/// `file:///home/ana/Im%C3%A1genes/x.png` -> la ruta.
fn ruta_de_uri(uri: &str) -> Option<PathBuf> {
    let resto = uri.strip_prefix("file://")?;
    let mut bytes = Vec::with_capacity(resto.len());
    let mut it = resto.bytes();
    while let Some(b) = it.next() {
        if b == b'%' {
            let hex = [it.next()?, it.next()?];
            bytes.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            bytes.push(b);
        }
    }
    use std::os::unix::ffi::OsStringExt;
    Some(PathBuf::from(std::ffi::OsString::from_vec(bytes)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_sesion_se_decide_por_el_tipo_y_si_no_por_wayland_display() {
        assert_eq!(sesion_de(Some("wayland"), false), Sesion::Wayland);
        assert_eq!(sesion_de(Some("x11"), true), Sesion::X11);
        assert_eq!(sesion_de(None, true), Sesion::Wayland);
        assert_eq!(sesion_de(Some("tty"), false), Sesion::X11);
    }

    #[test]
    fn la_uri_del_portal_se_desescapa() {
        assert_eq!(
            ruta_de_uri("file:///home/ana/Im%C3%A1genes/Screenshot%201.png"),
            Some(PathBuf::from("/home/ana/Imágenes/Screenshot 1.png"))
        );
        assert_eq!(ruta_de_uri("https://x/y.png"), None);
        assert_eq!(ruta_de_uri("file:///a%2"), None);
    }

    #[test]
    fn solo_se_borra_lo_que_dejo_el_portal() {
        assert!(es_fichero_del_portal(std::path::Path::new("/tmp/x.png")));
        // Caso negativo: una foto vieja del usuario no se toca.
        assert!(!es_fichero_del_portal(std::path::Path::new(
            "/home/ana/Imagenes/Screenshot-de-2020.png"
        )));
    }
}
