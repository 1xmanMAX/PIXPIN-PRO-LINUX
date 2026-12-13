//! **Lo que se copia en cualquier aplicacion entra en la bandeja temporal**,
//! como en Windows (13-dic-2026: «toda captura de pantalla y cosas que copie
//! al clipboard se muestre ahi»).
//!
//! - En X11 (y en Wayland con XWayland, que sincroniza el portapapeles) no se
//!   pregunta a ciegas: la extension XFixes avisa de cada nuevo dueno del
//!   portapapeles y solo entonces se lee. Sin X11 se mira el texto cada poco.
//! - Lo **privado** no entra: lo que KeePassXC y los demas gestores de
//!   contrasenas marcan con `x-kde-passwordManagerHint` (el equivalente de
//!   los formatos de Windows que piden no guardarse).
//! - Lo que copia la propia PinDesk tampoco (las capturas ya entran como
//!   «Captura»): `propio` apunta su huella antes de copiar.
//! - **Sin duplicados**: un fichero que ya estaba, o un texto o una imagen
//!   con la misma huella, solo sube arriba (`anadir_fichero`, `anadir_unico`).
//! - Con «Guardar lo que copio» apagado (`[capturas] guardar_copiado`) no se
//!   guarda nada.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use pindesk_bandeja::Origen;

/// Lo leido del portapapeles, listo para la bandeja.
#[derive(Debug, Clone, PartialEq)]
pub enum Copiado {
    Rutas(Vec<PathBuf>),
    /// Un PNG ya codificado y la huella de sus pixeles.
    Png(Vec<u8>, u64),
    Texto(String),
}

/// Las huellas de lo ultimo que copio PinDesk.
static PROPIAS: Mutex<VecDeque<u64>> = Mutex::new(VecDeque::new());

/// La huella de unos pixeles RGBA (la misma al copiar que al leer).
pub fn huella_de_pixeles(ancho: usize, alto: usize, rgba: &[u8]) -> u64 {
    let mut datos = Vec::with_capacity(rgba.len() + 16);
    datos.extend_from_slice(&(ancho as u64).to_le_bytes());
    datos.extend_from_slice(&(alto as u64).to_le_bytes());
    datos.extend_from_slice(rgba);
    pindesk_bandeja::modelo::huella(&datos)
}

/// La huella de un texto.
pub fn huella_de_texto(t: &str) -> u64 {
    pindesk_bandeja::modelo::huella(t.as_bytes())
}

/// **PinDesk va a copiar esto**: que el vigia no lo meta en la bandeja.
pub fn propio(huella: u64) {
    if let Ok(mut v) = PROPIAS.lock() {
        v.push_back(huella);
        while v.len() > 8 {
            v.pop_front();
        }
    }
}

fn es_propio(huella: u64) -> bool {
    PROPIAS.lock().is_ok_and(|v| v.contains(&huella))
}

/// Si «Guardar lo que copio» esta encendido (lo esta de fabrica).
pub fn guardar_copiado(raiz: &Path) -> bool {
    std::fs::read_to_string(pindesk_sistema::nombre::ajustes_en(raiz))
        .ok()
        .and_then(|t| t.parse::<toml::Table>().ok())
        .and_then(|t| t.get("capturas")?.get("guardar_copiado")?.as_bool())
        .unwrap_or(true)
}

/// **Guarda lo copiado** en la bandeja. `true` si entro algo (nuevo o que
/// subio arriba).
pub fn guardar(raiz: &Path, c: Copiado) -> bool {
    let ahora = crate::bandeja_temporal::ahora_ms();
    let cuando = crate::bandeja_temporal::sello(ahora);
    match c {
        Copiado::Rutas(rutas) => {
            let mut algo = false;
            for r in rutas.iter().filter(|r| r.is_absolute() && r.exists()) {
                algo |= crate::bandeja_temporal::meter(raiz, r, Origen::Copiado).is_ok();
            }
            algo
        }
        Copiado::Png(png, huella) => crate::bandeja_temporal::con_almacen(raiz, |a| {
            a.anadir_unico(
                &format!("Imagen {cuando}.png"),
                &png,
                huella,
                Origen::Copiado,
                ahora,
            )
        })
        .is_ok(),
        Copiado::Texto(t) => crate::bandeja_temporal::con_almacen(raiz, |a| {
            a.anadir_texto(&format!("Texto {cuando}.txt"), &t, Origen::Copiado, ahora)
        })
        .is_ok(),
    }
}

/// Las rutas de una lista `text/uri-list` (o de rutas sueltas).
pub fn rutas_de_uris(texto: &str) -> Vec<PathBuf> {
    texto
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let r = l.strip_prefix("file://").map_or(l, |r| {
                // file://host/ruta: el host se salta.
                r.find('/').map_or(r, |i| &r[i..])
            });
            r.starts_with('/').then(|| PathBuf::from(desescapar(r)))
        })
        .collect()
}

/// `%20` y compania, como los escribe el gestor de archivos.
fn desescapar(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16)
        {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Lee el portapapeles: ficheros, imagen o texto, por ese orden. `None` si
/// no hay nada que guardar (vacio, o lo copio PinDesk).
fn leer(cb: &mut arboard::Clipboard) -> Option<Copiado> {
    if let Ok(f) = cb.get().file_list()
        && !f.is_empty()
    {
        return Some(Copiado::Rutas(f));
    }
    if let Ok(img) = cb.get_image() {
        let h = huella_de_pixeles(img.width, img.height, &img.bytes);
        if es_propio(h) {
            return None;
        }
        let buf =
            image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.bytes.into())?;
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(buf)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .ok()?;
        return Some(Copiado::Png(png, h));
    }
    let t = cb.get_text().ok()?;
    if t.trim().is_empty() || es_propio(huella_de_texto(&t)) {
        return None;
    }
    let rutas = rutas_de_uris(&t);
    if !rutas.is_empty() && t.lines().filter(|l| !l.trim().is_empty()).count() == rutas.len() {
        return Some(Copiado::Rutas(rutas));
    }
    Some(Copiado::Texto(t))
}

/// **Empieza a escuchar** el portapapeles en su hilo. `cambio` se llama
/// cuando entro algo en la bandeja (para repintarla).
pub fn escuchar(raiz: PathBuf, cambio: impl Fn() + Send + 'static) {
    std::thread::Builder::new()
        .name("vigia-portapapeles".into())
        .spawn(move || {
            let hecho = |c: Copiado| {
                if guardar_copiado(&raiz) && guardar(&raiz, c) {
                    cambio();
                }
            };
            if std::env::var_os("DISPLAY").is_some() {
                match x11::escuchar(&hecho) {
                    Ok(()) => return,
                    Err(e) => eprintln!("pindesk: el vigia del portapapeles va sin X11 ({e})"),
                }
            }
            sondear(&hecho);
        })
        .map(drop)
        .unwrap_or_else(|e| eprintln!("pindesk: sin vigia del portapapeles: {e}"));
}

/// Sin X11: el texto cada segundo y medio (leer la imagen tan a menudo
/// costaria demasiado).
fn sondear(hecho: &dyn Fn(Copiado)) {
    let Ok(mut cb) = arboard::Clipboard::new() else {
        return;
    };
    let mut antes = cb.get_text().ok().map(|t| huella_de_texto(&t));
    loop {
        std::thread::sleep(Duration::from_millis(1500));
        let Ok(t) = cb.get_text() else { continue };
        let h = huella_de_texto(&t);
        if antes == Some(h) {
            continue;
        }
        antes = Some(h);
        if !t.trim().is_empty() && !es_propio(h) {
            hecho(Copiado::Texto(t));
        }
    }
}

mod x11 {
    use super::{Copiado, leer};
    use std::time::{Duration, Instant};
    use x11rb::connection::Connection;
    use x11rb::protocol::Event;
    use x11rb::protocol::xfixes::{ConnectionExt as _, SelectionEventMask};
    use x11rb::protocol::xproto::{self, ConnectionExt as _, WindowClass};

    /// Escucha los cambios de dueno del portapapeles con XFixes.
    pub(super) fn escuchar(hecho: &dyn Fn(Copiado)) -> Result<(), String> {
        let (c, pantalla) = x11rb::connect(None).map_err(|e| e.to_string())?;
        c.xfixes_query_version(5, 0)
            .map_err(|e| e.to_string())?
            .reply()
            .map_err(|e| format!("sin XFixes: {e}"))?;
        let raiz = c.setup().roots[pantalla].root;
        let win = c.generate_id().map_err(|e| e.to_string())?;
        c.create_window(
            0,
            win,
            raiz,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            0,
            &Default::default(),
        )
        .map_err(|e| e.to_string())?;
        let atomo = |n: &str| -> Result<u32, String> {
            Ok(c.intern_atom(false, n.as_bytes())
                .map_err(|e| e.to_string())?
                .reply()
                .map_err(|e| e.to_string())?
                .atom)
        };
        let clipboard = atomo("CLIPBOARD")?;
        let targets = atomo("TARGETS")?;
        let prop = atomo("PINDESK_TARGETS")?;
        let privado = atomo("x-kde-passwordManagerHint")?;
        c.xfixes_select_selection_input(win, clipboard, SelectionEventMask::SET_SELECTION_OWNER)
            .map_err(|e| e.to_string())?;
        c.flush().map_err(|e| e.to_string())?;
        let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
        loop {
            let ev = c.wait_for_event().map_err(|e| e.to_string())?;
            let Event::XfixesSelectionNotify(n) = ev else {
                continue;
            };
            if n.owner == x11rb::NONE {
                continue;
            }
            // Que el que copia termine de ofrecerlo.
            std::thread::sleep(Duration::from_millis(120));
            if pide_no_guardarse(&c, win, clipboard, targets, prop, privado, n.timestamp) {
                continue;
            }
            if let Some(copiado) = leer(&mut cb) {
                hecho(copiado);
            }
        }
    }

    /// Si entre los formatos ofrecidos esta la marca de los gestores de
    /// contrasenas. Si el dueno no contesta en medio segundo, se lee igual.
    fn pide_no_guardarse(
        c: &impl Connection,
        win: u32,
        clipboard: u32,
        targets: u32,
        prop: u32,
        privado: u32,
        cuando: u32,
    ) -> bool {
        if c.convert_selection(win, clipboard, targets, prop, cuando)
            .and_then(|_| c.flush())
            .is_err()
        {
            return false;
        }
        let fin = Instant::now() + Duration::from_millis(500);
        while Instant::now() < fin {
            match c.poll_for_event() {
                Ok(Some(Event::SelectionNotify(s))) if s.requestor == win => {
                    if s.property == x11rb::NONE {
                        return false;
                    }
                    let Ok(r) = c
                        .get_property(true, win, prop, xproto::AtomEnum::ATOM, 0, 1024)
                        .map(|r| r.reply())
                    else {
                        return false;
                    };
                    return r
                        .ok()
                        .and_then(|r| r.value32().map(|v| v.collect::<Vec<u32>>()))
                        .is_some_and(|v| v.contains(&privado));
                }
                Ok(Some(_)) => {}
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                Err(_) => return false,
            }
        }
        false
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_rutas_de_una_lista_de_uris() {
        let r =
            rutas_de_uris("file:///home/ana/Mis%20fotos/a.png\r\nfile://equipo/tmp/b.txt\n# x\n");
        assert_eq!(
            r,
            vec![
                PathBuf::from("/home/ana/Mis fotos/a.png"),
                PathBuf::from("/tmp/b.txt")
            ]
        );
        // Caso negativo: un texto cualquiera no es una ruta.
        assert!(rutas_de_uris("hola mundo").is_empty());
    }

    #[test]
    fn lo_copiado_entra_una_vez_y_lo_propio_no() {
        let d = std::env::temp_dir().join(format!("pindesk-vigia-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert!(guardar(&d, Copiado::Texto("Llamar a la ferreteria".into())));
        assert!(guardar(&d, Copiado::Texto("Llamar a la ferreteria".into())));
        let n = crate::bandeja_temporal::con_almacen(&d, |a| a.historial.en_orden().len());
        assert_eq!(n, 1, "el mismo texto solo sube arriba");
        propio(huella_de_texto("de pindesk"));
        assert!(es_propio(huella_de_texto("de pindesk")));
        assert!(!es_propio(huella_de_texto("de otra app")));
        // Apagado en Ajustes.
        assert!(guardar_copiado(&d));
        std::fs::write(
            pindesk_sistema::nombre::ajustes_en(&d),
            "[capturas]\nguardar_copiado = false\n",
        )
        .unwrap();
        assert!(!guardar_copiado(&d));
        let _ = std::fs::remove_dir_all(&d);
    }
}
