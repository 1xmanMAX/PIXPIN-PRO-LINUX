//! **La prueba en vivo de lo que crea el asistente** (7-nov-2026, puerto de
//! `asistente/EnVivo.kt` de Android v0.180.0): la miniapp abierta a tamano
//! de telefono en un WebView2 sin pantalla (sus errores de JavaScript y su
//! foto), la primera hoja de un PDF (el lector de PDF de Windows), la imagen
//! de un grafico y el plano dibujado. La foto (JPEG de 1000 px de lado como
//! mucho) va al modelo con el resultado de su herramienta
//! (`Ejecutor::tomar_captura`), asi **ve** lo que hizo y lo arregla.
//!
//! Lo que no sale (sin WebView2, un PDF que no se abre) no para nada: el
//! archivo ya esta en el chat y el modelo sigue sin foto. Bloquea unos
//! segundos: se llama desde el hilo del turno.

use std::path::Path;
use std::time::Duration;

use pindesk_codec::imagen::{self, ImagenRgba};
use pindesk_ia::artefactos::{dxf, en_vivo as ev};
use pindesk_web::sin_pantalla::{self, Pantalla};

/// Las pruebas no arrancan un navegador por cada pagina que crean; las de
/// verdad (el banco del agente, `probar_agente`) lo encienden.
static EN_PRUEBAS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn apagado() -> bool {
    cfg!(test) && !EN_PRUEBAS.load(std::sync::atomic::Ordering::SeqCst)
}

/// Enciende la prueba en vivo dentro de las pruebas (`#[ignore]` de verdad).
#[cfg(test)]
pub fn encender_en_pruebas() {
    EN_PRUEBAS.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Lo mas que se espera a que cargue una miniapp.
const TOPE: Duration = Duration::from_secs(25);

/// La pantalla de la prueba: `ancho` × `alto` px de CSS, con la escala que
/// deja la foto en [`ev::LADO_FOTO`] (asi no hay que reducirla luego).
fn pantalla(ancho: u32, alto: u32, movil: bool) -> Pantalla {
    let escala = (f64::from(ev::LADO_FOTO) / f64::from(ancho.max(alto).max(1))).min(2.0);
    Pantalla {
        ancho,
        alto,
        escala,
        movil,
        espera: Duration::from_millis(ev::ESPERA_MS),
        tope: TOPE,
        calidad: ev::CALIDAD_FOTO,
    }
}

/// **Una miniapp (o un SVG) en vivo**: lo que se le cuenta al modelo (sus
/// errores de JavaScript o que no hubo) y su foto. `None`: no es algo que se
/// vea, o no se pudo abrir (sin WebView2).
pub fn miniapp(nombre: &str, texto: &str) -> Option<(String, Option<Vec<u8>>)> {
    let html = ev::pagina_de(nombre, texto)?;
    if apagado() {
        return None;
    }
    let prueba = match sin_pantalla::probar(
        &html,
        ev::ESPIA,
        pantalla(ev::ANCHO_CSS, ev::ALTO_CSS, true),
    ) {
        Ok(p) => p,
        Err(e) => {
            tracing::info!(%e, "asistente: no se pudo probar en vivo «{nombre}»");
            return None;
        }
    };
    let errores: Vec<String> = prueba
        .mensajes
        .iter()
        .filter_map(|m| ev::error_de_mensaje(m))
        .take(ev::MAX_ERRORES)
        .collect();
    let dicho = ev::para_el_modelo(&errores, prueba.captura.is_some());
    Some((dicho, prueba.captura))
}

/// **El plano dibujado** (su SVG, en el mismo navegador), como foto.
pub fn plano(p: &dxf::Plano) -> Option<Vec<u8>> {
    if apagado() {
        return None;
    }
    let (ancho, alto) = ev::pantalla_del_plano(p);
    sin_pantalla::probar(&ev::svg_del_plano(p), "", pantalla(ancho, alto, false))
        .map_err(|e| tracing::info!(%e, "asistente: no se pudo dibujar el plano para el modelo"))
        .ok()?
        .captura
}

/// La imagen reducida a [`ev::LADO_FOTO`] y en JPEG.
fn jpeg(i: ImagenRgba) -> Option<Vec<u8>> {
    let (a, h) = ev::tamano_foto(i.ancho, i.alto);
    let i = if (a, h) == (i.ancho, i.alto) {
        i
    } else {
        imagen::redimensionar(i, a, h).ok()?
    };
    imagen::codificar_jpg(&i, ev::CALIDAD_FOTO).ok()
}

/// **La primera hoja de un PDF**, como foto.
pub fn pdf(ruta: &Path) -> Option<Vec<u8>> {
    let d = pindesk_pdf::Documento::abrir(ruta)
        .map_err(|e| tracing::info!(%e, "asistente: no se pudo pintar la primera hoja"))
        .ok()?;
    jpeg(d.renderizar(0, 900).ok()?)
}

/// **Una imagen** (el grafico de Python), reducida para el modelo.
pub fn imagen(ruta: &Path) -> Option<Vec<u8>> {
    jpeg(imagen::cargar(ruta).ok()?)
}

/// La foto de un archivo que dejo Python, segun lo que sea.
pub fn de_archivo(ruta: &Path) -> Option<Vec<u8>> {
    let nombre = ruta.file_name()?.to_string_lossy().to_string();
    match pindesk_ia::artefactos::extension(&nombre).as_str() {
        "png" | "jpg" | "jpeg" | "webp" => imagen(ruta),
        "pdf" => pdf(ruta),
        "html" | "htm" | "svg" => {
            let texto = std::fs::read_to_string(ruta).ok()?;
            miniapp(&nombre, &texto)?.1
        }
        _ => None,
    }
}
