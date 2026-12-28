//! **Los stickers del chat**, como en Windows 0.25.38 (el `Stickers.kt` de
//! Android, «como en el iPhone»).
//!
//! Un sticker es una foto PNG con transparencia que se llama
//! `sticker-<huella>.png` (`pindesk_proyecto::stickers`): no hay carpeta
//! aparte, **la coleccion son los que hay en los chats**, y llega a los demas
//! aparatos con la sincronizacion de siempre. Se ve sin burbuja.
//!
//! - **Crear sticker**: clic derecho en una foto; el recorte de lo principal
//!   es el de Windows (`pindesk_codec::sticker`), hecho aqui sin mandar la
//!   foto a ningun sitio. Espera en la caja como lo demas.
//! - **Mandar uno**: el boton de la carita de la caja abre la coleccion.

use std::path::{Path, PathBuf};

use pindesk_proyecto::por_enviar::{self, Clase, Origen};
use pindesk_proyecto::stickers as ps;
use pindesk_proyecto::{almacen, cuaderno, vista};
use pindesk_store::Ubicacion;

pub use ps::{Guardado, es};

/// Hace el sticker de la imagen `foto` y lo deja en la cache con su nombre.
/// `None` si no se lee o no se distingue nada que recortar.
pub fn de_fichero(raiz: &Path, foto: &Path) -> Option<PathBuf> {
    let imagen = pindesk_codec::vista::cargar_para_ver(foto, (1024, 1024))
        .map(|v| v.imagen)
        .or_else(|_| pindesk_codec::imagen::cargar(foto))
        .ok()?;
    let png = pindesk_codec::sticker::hacer(&imagen)?;
    let carpeta = raiz.join("cache").join("stickers");
    std::fs::create_dir_all(&carpeta).ok()?;
    let ruta = carpeta.join(ps::nombre(&png));
    std::fs::write(&ruta, png).ok()?;
    Some(ruta)
}

/// **«Crear sticker»** de la foto `foto`: a la caja del chat `chat`, a
/// esperar el «Enviar». El error, en palabras.
pub fn crear(raiz: &Path, chat: &str, foto: &Path) -> Result<(), String> {
    let hecho = de_fichero(raiz, foto).ok_or("No se distingue nada que recortar en esa foto.")?;
    let nombre = hecho
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let id = format!(
        "sticker-{}-{}",
        pindesk_sistema::entorno::ahora_utc_ms(),
        std::process::id()
    );
    match por_enviar::poner(
        raiz,
        chat,
        &id,
        &nombre,
        Clase::Sticker,
        Origen::Mover(&hecho),
    ) {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err("La caja está llena: envía lo que espera antes.".into()),
        Err(e) => Err(e.to_string()),
    }
}

fn ubicacion(raiz: &Path) -> Ubicacion {
    Ubicacion::Instalado {
        raiz: raiz.to_path_buf(),
    }
}

/// **La coleccion**: los de todos los chats, sin repetir y el ultimo usado
/// primero, menos los quitados en este equipo.
pub fn coleccion(raiz: &Path) -> Vec<Guardado> {
    let mut c = ps::Coleccion::default();
    for ficha in almacen::Indice::leer(raiz).proyectos {
        let Ok(cuaderno) = cuaderno::Cuaderno::leer_de(&almacen::carpeta(raiz, &ficha.id)) else {
            continue;
        };
        c.sumar(&cuaderno.mensajes, |m| {
            vista::ruta_real(raiz, &ficha.id, m.ruta.as_deref()?).filter(|r| r.is_file())
        });
    }
    c.lista(&pindesk_store::estado::cargar(&ubicacion(raiz)).stickers_quitados)
}

/// Lo manda al chat: es una foto mas, con su mismo nombre. Volver a usarlo
/// lo devuelve a la coleccion si se habia quitado.
pub fn mandar(raiz: &Path, chat: &str, s: &Guardado) -> std::io::Result<()> {
    crate::chat::adjuntar_como(raiz, chat, &s.ruta, &s.nombre)?;
    let u = ubicacion(raiz);
    let mut e = pindesk_store::estado::cargar(&u);
    if e.stickers_quitados.iter().any(|q| q == &s.nombre) {
        e.stickers_quitados.retain(|q| q != &s.nombre);
        let _ = pindesk_store::estado::guardar(&u, &e);
    }
    Ok(())
}

/// Lo quita de la coleccion, solo en este equipo (en los chats sigue).
pub fn quitar(raiz: &Path, nombre: &str) {
    let u = ubicacion(raiz);
    let mut e = pindesk_store::estado::cargar(&u);
    if !e.stickers_quitados.iter().any(|q| q == nombre) {
        e.stickers_quitados.push(nombre.to_string());
        let _ = pindesk_store::estado::guardar(&u, &e);
    }
}

/// Lo que mide en el chat, sin burbuja: entero dentro de su cuadrado.
pub fn tamano(ancho: u32, alto: u32) -> (f32, f32) {
    let lado = pindesk_ui::foto_en_la_burbuja::STICKER;
    let (w, h) = (ancho.max(1) as f32, alto.max(1) as f32);
    let k = (lado / w).min(lado / h);
    (w * k, h * k)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn recorte(raiz: &Path) -> PathBuf {
        let lado = 60u32;
        let imagen = pindesk_codec::ImagenRgba {
            ancho: lado,
            alto: lado,
            pixeles: (0..lado * lado)
                .flat_map(|k| [20, 90, 200, if k % lado < 30 { 255 } else { 0 }])
                .collect(),
        };
        let foto = raiz.join("recorte.png");
        std::fs::write(&foto, pindesk_codec::codificar_png(&imagen).unwrap()).unwrap();
        foto
    }

    #[test]
    fn de_una_foto_sale_un_sticker_que_espera_se_envia_y_entra_en_la_coleccion() {
        let raiz = std::env::temp_dir().join(format!("pindesk-stickers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let chat = crate::chat::guardados(&raiz).unwrap();
        crear(&raiz, &chat, &recorte(&raiz)).unwrap();
        let espera = crate::espera::de(&raiz, &chat);
        assert_eq!(espera.len(), 1);
        assert!(espera[0].nombre.starts_with("sticker-") && espera[0].es_foto());
        assert!(crate::espera::enviar(&raiz, &chat, "").unwrap());
        let m = crate::chat::mensajes(&raiz, &chat).pop().unwrap();
        assert!(es(&m), "{m:?}");
        let c = coleccion(&raiz);
        assert_eq!(c.len(), 1);
        // Quitado de la coleccion; mandarlo otra vez lo devuelve.
        quitar(&raiz, &c[0].nombre);
        assert!(coleccion(&raiz).is_empty());
        mandar(&raiz, &chat, &c[0]).unwrap();
        assert_eq!(coleccion(&raiz).len(), 1);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn mide_lo_de_su_cuadrado_sin_deformarse() {
        let (w, h) = tamano(400, 200);
        assert_eq!(w, pindesk_ui::foto_en_la_burbuja::STICKER);
        assert!((w / h - 2.0).abs() < 1e-3);
    }
}
