//! **El portapapeles fuera de Windows** (Linux con X11 o Wayland, y Mac),
//! con las mismas firmas que la version de Win32, por `arboard`.
//!
//! En X11 y Wayland lo copiado es de quien lo copio: si se suelta el
//! `Clipboard`, desaparece. Por eso hay **uno solo para todo el proceso**,
//! vivo mientras la app (con su hilo que atiende a quien pega), creado la
//! primera vez que se copia o se lee.
//!
//! Diferencias con Windows, dichas:
//!
//! - `copiar_imagen_y_ficheros`: un solo formato a la vez. Con una sola
//!   ruta va la imagen (lo que pegan el navegador, el chat o GIMP); con
//!   varias, la lista de ficheros (`text/uri-list`, lo que pega el gestor de
//!   ficheros).
//! - `secuencia`: no hay contador del sistema que leer. Sube con cada copia
//!   de este proceso y cuando cambia el texto copiado por otros; una imagen
//!   copiada fuera no la mueve.

use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};

use super::ContenidoPortapapeles;
use crate::imagen::{ErrorCodec, ImagenRgba};

/// El de todo el proceso; `None` dentro si no hay pantalla (una prueba sin
/// X11 ni Wayland): entonces copiar falla y leer no ve nada.
static PORTAPAPELES: Mutex<Option<arboard::Clipboard>> = Mutex::new(None);

/// Copias hechas desde aqui (la mitad de `secuencia`).
static COPIAS: AtomicU32 = AtomicU32::new(0);

fn con<T>(f: impl FnOnce(&mut arboard::Clipboard) -> Option<T>) -> Option<T> {
    let mut guardado: MutexGuard<'_, _> = PORTAPAPELES.lock().unwrap_or_else(|e| e.into_inner());
    if guardado.is_none() {
        *guardado = arboard::Clipboard::new().ok();
    }
    f(guardado.as_mut()?)
}

fn escribir(
    f: impl FnOnce(&mut arboard::Clipboard) -> Result<(), arboard::Error>,
) -> Result<(), ErrorCodec> {
    con(|c| f(c).ok()).ok_or(ErrorCodec::Portapapeles)?;
    COPIAS.fetch_add(1, Ordering::Relaxed);
    Ok(())
}

fn comprobar(imagen: &ImagenRgba) -> Result<(), ErrorCodec> {
    if imagen.ancho == 0 || imagen.alto == 0 {
        return Err(ErrorCodec::Vacia {
            ancho: imagen.ancho,
            alto: imagen.alto,
        });
    }
    let espera = imagen.bytes_esperados();
    if imagen.pixeles.len() != espera {
        return Err(ErrorCodec::TamanoIncoherente {
            ancho: imagen.ancho,
            alto: imagen.alto,
            tiene: imagen.pixeles.len(),
            espera,
        });
    }
    Ok(())
}

fn a_datos(imagen: &ImagenRgba) -> arboard::ImageData<'_> {
    arboard::ImageData {
        width: imagen.ancho as usize,
        height: imagen.alto as usize,
        bytes: std::borrow::Cow::Borrowed(&imagen.pixeles),
    }
}

/// Las rutas que se pueden copiar: absolutas y sin NUL (como en Windows).
fn comprobar_rutas(rutas: &[PathBuf]) -> Result<(), ErrorCodec> {
    let malas = rutas.is_empty()
        || rutas
            .iter()
            .any(|r| !r.is_absolute() || r.as_os_str().as_encoded_bytes().contains(&0));
    if malas {
        Err(ErrorCodec::Portapapeles)
    } else {
        Ok(())
    }
}

/// Copia la imagen (RGBA) al portapapeles.
pub fn copiar_imagen(imagen: &ImagenRgba) -> Result<(), ErrorCodec> {
    comprobar(imagen)?;
    escribir(|c| c.set_image(a_datos(imagen)))
}

/// La imagen o los ficheros: ver la cabecera del modulo.
pub fn copiar_imagen_y_ficheros(imagen: &ImagenRgba, rutas: &[PathBuf]) -> Result<(), ErrorCodec> {
    comprobar(imagen)?;
    comprobar_rutas(rutas)?;
    if rutas.len() == 1 {
        copiar_imagen(imagen)
    } else {
        copiar_ficheros(rutas)
    }
}

/// Copia texto plano.
pub fn copiar_texto(texto: &str) -> Result<(), ErrorCodec> {
    escribir(|c| c.set_text(texto))
}

/// Copia ficheros como `text/uri-list` (y `x-special/gnome-copied-files`).
pub fn copiar_ficheros(rutas: &[PathBuf]) -> Result<(), ErrorCodec> {
    comprobar_rutas(rutas)?;
    escribir(|c| c.set().file_list(rutas))
}

/// Copia HTML con su texto plano de respaldo (las celdas de una tabla).
pub(super) fn copiar_html(html: &str, texto: &str) -> Result<(), ErrorCodec> {
    escribir(|c| c.set_html(html, Some(texto)))
}

/// El HTML copiado, si lo hay.
pub(super) fn leer_html() -> Option<String> {
    con(|c| c.get().html().ok()).filter(|h| !h.trim().is_empty())
}

/// Solo el texto plano copiado.
pub(super) fn leer_texto() -> Option<String> {
    con(|c| c.get_text().ok()).filter(|t| !t.is_empty())
}

fn leer_imagen() -> Option<ImagenRgba> {
    con(|c| c.get_image().ok()).map(|i| ImagenRgba {
        ancho: i.width as u32,
        alto: i.height as u32,
        pixeles: i.bytes.into_owned(),
    })
}

/// Lee el portapapeles con la prioridad de Windows: ficheros, imagen, texto
/// (y sin texto plano, el de un HTML).
pub fn leer() -> Option<ContenidoPortapapeles> {
    if let Some(rutas) = con(|c| c.get().file_list().ok()).filter(|r| !r.is_empty()) {
        return Some(ContenidoPortapapeles::Rutas(rutas));
    }
    if let Some(imagen) = leer_imagen() {
        return Some(ContenidoPortapapeles::Imagen(imagen));
    }
    leer_texto_solo().map(ContenidoPortapapeles::Texto)
}

/// La imagen copiada como PNG (el portapapeles de X11/Wayland la da como
/// `image/png`; `arboard` la entrega ya descomprimida y aqui se vuelve a
/// comprimir, sin perder la transparencia).
pub fn leer_png() -> Option<Vec<u8>> {
    crate::codificar_png(&leer_imagen()?).ok()
}

/// Solo el texto (el plano o, sin el, el de un HTML), aunque haya imagen.
pub fn leer_texto_solo() -> Option<String> {
    leer_texto().or_else(|| {
        leer_html()
            .map(|h| super::texto_plano::texto_de_html(&super::tabla::fragmento_de(h.as_bytes())))
            .filter(|t| !t.trim().is_empty())
    })
}

/// Ver la cabecera del modulo: copias propias mas la huella del texto.
pub fn secuencia() -> u32 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    leer_texto().hash(&mut h);
    (h.finish() as u32).wrapping_add(COPIAS.load(Ordering::Relaxed))
}

/// Si hay algo copiado (texto, imagen o ficheros).
pub fn hay_algo() -> bool {
    con(|c| {
        Some(
            c.get_text().is_ok_and(|t| !t.is_empty())
                || c.get().file_list().is_ok_and(|f| !f.is_empty())
                || c.get_image().is_ok(),
        )
    })
    .unwrap_or(false)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_no_se_puede_copiar_falla_antes_de_tocar_nada() {
        let vacia = ImagenRgba {
            ancho: 0,
            alto: 0,
            pixeles: vec![],
        };
        assert!(matches!(
            copiar_imagen(&vacia),
            Err(ErrorCodec::Vacia { .. })
        ));
        let rota = ImagenRgba {
            ancho: 2,
            alto: 2,
            pixeles: vec![0; 3],
        };
        assert!(matches!(
            copiar_imagen(&rota),
            Err(ErrorCodec::TamanoIncoherente { .. })
        ));
        // Caso negativo: rutas vacias o relativas no se copian.
        assert!(copiar_ficheros(&[]).is_err());
        assert!(copiar_ficheros(&[PathBuf::from("relativa.png")]).is_err());
    }

    /// Con pantalla (X11 o Wayland): lo copiado se lee igual. Sin ella
    /// (la CI sin Xvfb) no hay nada que probar.
    #[test]
    fn ida_y_vuelta_si_hay_pantalla() {
        if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
            return;
        }
        let antes = secuencia();
        copiar_texto("año ñandú").unwrap();
        assert_eq!(leer_texto_solo().as_deref(), Some("año ñandú"));
        assert_ne!(secuencia(), antes);
        let img = ImagenRgba {
            ancho: 2,
            alto: 1,
            pixeles: vec![255, 0, 0, 255, 0, 0, 255, 128],
        };
        copiar_imagen(&img).unwrap();
        assert_eq!(leer(), Some(ContenidoPortapapeles::Imagen(img.clone())));
        assert!(hay_algo());
        let png = leer_png().unwrap();
        assert_eq!(crate::imagen::cargar_bytes(&png).unwrap(), img);
    }
}
