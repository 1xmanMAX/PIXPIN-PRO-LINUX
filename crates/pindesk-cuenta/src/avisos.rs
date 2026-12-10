//! **Los avisos del servidor en el PC** (Android `39b7c616`, `Avisos.kt`):
//! se pregunta de fondo al arrancar y cada 6 horas (`GET /v1/avisos`,
//! firmado), nunca se espera a la red para abrir y sin red no pasa nada. Lo
//! que llega bien firmado se guarda (`avisos.json`, junto a las claves) y se
//! filtra con `pindesk_licencia::avisos::filtrar`.
//!
//! En el movil son tarjetas arriba de la lista de chats con su X; en el PC
//! cada aviso sale **una vez** como notificacion de Windows (la X es la del
//! Centro de actividades) y queda apuntado (`avisos-vistos.json`): no vuelve
//! hasta que el panel suba su «edicion».
//!
//! **Con imagen y boton** (Android 0.278): la imagen `https://` se baja de
//! fondo a una cache acotada ([`imagen`], junto a las claves, en
//! `avisos-imagenes`) y va dentro de la notificacion; sin red, sale sin
//! ella. El boton es el de la notificacion (lo monta quien la ensena).

use std::path::PathBuf;
use std::sync::Arc;

pub use pindesk_licencia::avisos::Aviso;

use crate::{ahora_ms, config, red};

fn carpeta() -> Option<PathBuf> {
    pindesk_ia::nube::claves::carpeta()
}

fn cache() -> Option<PathBuf> {
    carpeta().map(|c| c.join("avisos.json"))
}

fn vistos_ruta() -> Option<PathBuf> {
    carpeta().map(|c| c.join("avisos-vistos.json"))
}

fn carpeta_de_imagenes() -> Option<PathBuf> {
    carpeta().map(|c| c.join("avisos-imagenes"))
}

/// **La imagen del aviso en la cache**, bajandola si hace falta (bloquea:
/// desde un hilo de fondo, como el de [`vigilar`]). `None`: sin imagen, sin
/// red, o lo que llego no es una imagen; el aviso sale igual.
pub fn imagen(a: &Aviso) -> Option<PathBuf> {
    use pindesk_licencia::avisos as av;
    let url = a.imagen.as_deref()?;
    let dir = carpeta_de_imagenes()?;
    let ruta = dir.join(av::nombre_en_cache(url));
    if ruta.is_file() {
        return Some(ruta);
    }
    let bytes = match red::imagen(url, av::IMAGEN_BYTES_MAX) {
        Ok(b) => b,
        Err(e) => {
            tracing::info!(aviso = %a.id, "aviso sin su imagen: {e}");
            return None;
        }
    };
    if !av::es_imagen(&bytes) {
        tracing::info!(aviso = %a.id, "lo que llego como imagen del aviso no lo es");
        return None;
    }
    std::fs::create_dir_all(&dir).ok()?;
    std::fs::write(&ruta, bytes).ok()?;
    podar(&dir);
    Some(ruta)
}

/// Deja la cache en su tope (se van las mas viejas).
fn podar(dir: &std::path::Path) {
    let Ok(leidas) = std::fs::read_dir(dir) else {
        return;
    };
    let guardadas: Vec<(String, u64)> = leidas
        .flatten()
        .filter_map(|e| {
            let cuando = e
                .metadata()
                .ok()?
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_secs();
            Some((e.file_name().to_string_lossy().into_owned(), cuando))
        })
        .collect();
    for n in pindesk_licencia::avisos::sobran(guardadas, pindesk_licencia::avisos::IMAGENES_MAX) {
        let _ = std::fs::remove_file(dir.join(n));
    }
}

/// Los ya ensenados (`id#edicion`).
fn vistos() -> Vec<String> {
    vistos_ruta()
        .and_then(|r| std::fs::read(r).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn apuntar_visto(clave: String) {
    let Some(r) = vistos_ruta() else {
        return;
    };
    let mut v = vistos();
    if v.contains(&clave) {
        return;
    }
    v.push(clave);
    if let Ok(t) = serde_json::to_vec(&v) {
        let _ = std::fs::write(r, t);
    }
}

/// Los avisos de `doc` (el documento firmado tal como llega) que tocan a
/// este PC en `idioma`, sin los ya ensenados.
fn de_documento(doc: &serde_json::Value, idioma: &str) -> Vec<Aviso> {
    let Some(datos) = config::publica().and_then(|k| k.comprobar(doc)) else {
        return Vec::new();
    };
    if datos.get("tipo").and_then(|t| t.as_str()) != Some("avisos") {
        return Vec::new();
    }
    pindesk_licencia::avisos::filtrar(
        datos.get("avisos"),
        config::edicion().texto(),
        idioma,
        &vistos(),
        ahora_ms(),
    )
}

/// **Pregunta al servidor** (bloquea; desde un hilo de fondo). Lo bien
/// firmado se guarda; si no contesta, lo guardado de la ultima vez.
fn mirar(idioma: &str) -> Vec<Aviso> {
    if !config::configurado() {
        return Vec::new();
    }
    if let Ok(doc) = red::avisos()
        && config::publica().is_some_and(|k| k.comprobar(&doc).is_some())
    {
        if let (Some(r), Ok(t)) = (cache(), serde_json::to_vec(&doc)) {
            let _ = std::fs::write(r, t);
        }
        return de_documento(&doc, idioma);
    }
    cache()
        .and_then(|r| std::fs::read(r).ok())
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .map(|doc| de_documento(&doc, idioma))
        .unwrap_or_default()
}

/// **Vigila los avisos** (una vez por proceso): al arrancar (a los 5 s) y
/// cada 6 horas; cada uno nuevo se da a `ensenar` y queda apuntado.
/// `idioma` es la etiqueta de la app (`es`, `pt-BR`…: vale la primera parte).
pub fn vigilar(idioma: String, ensenar: Arc<dyn Fn(&Aviso) + Send + Sync>) {
    static UNA: std::sync::Once = std::sync::Once::new();
    if !config::configurado() {
        return;
    }
    let lengua: String = idioma
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect::<String>()
        .to_ascii_lowercase();
    UNA.call_once(|| {
        crate::en_su_hilo("cuenta-avisos", move || {
            std::thread::sleep(std::time::Duration::from_secs(5));
            loop {
                for a in mirar(&lengua) {
                    tracing::info!(aviso = %a.id, edicion = a.edicion, "aviso del servidor");
                    ensenar(&a);
                    apuntar_visto(a.clave());
                }
                std::thread::sleep(std::time::Duration::from_secs(6 * 3600));
            }
        })
    });
}
