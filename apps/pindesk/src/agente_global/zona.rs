//! **«Marcar zona»** del asistente de estudio (Android `7a3dddd5` y
//! `35d3c340`, `ZonaDeEstudio` y `MarcoDeLaZona`; el dueño: «que pueda
//! marcar un rectángulo y que solo se mande ese recorte»).
//!
//! En el móvil la zona se marca sobre el visor; en el PC lo de delante puede
//! ser cualquier ventana (un visor de PinDesk, el navegador, otra
//! aplicación), así que se elige **con el recorte de la captura de siempre**
//! (`ModoConfirmacion::ZonaGrabacion`, el mismo de la zona de la clase): el
//! botón de la hoja de la píldora (o «marca una zona») lo pide al bucle
//! principal con [`pedir`]; confirmar trae la imagen ([`llego`]), la píldora
//! se abre con «Zona marcada» y **el pedido siguiente lleva solo ese
//! recorte** ([`tomar`]): al modelo que ve, la imagen; al que no, su texto
//! por OCR. Va también con lo que se guarde («guárdalo»), sin decirlo.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use pindesk_codec::ImagenRgba;

/// La zona marcada, hasta que se pregunta por ella o se quita.
static ZONA: Mutex<Option<ImagenRgba>> = Mutex::new(None);
/// Se pidio una zona y la captura esta abierta para ella.
static ESPERANDO: AtomicBool = AtomicBool::new(false);

/// **Pide la zona**: abre el recorte de la captura en el bucle principal.
/// `false` si no se pudo pedir.
pub fn pedir() -> bool {
    ESPERANDO.store(true, Ordering::SeqCst);
    let pedido = pindesk_shell::mensajero::pedir_ventana_principal(crate::ID_ZONA_DEL_AGENTE);
    if !pedido {
        ESPERANDO.store(false, Ordering::SeqCst);
    }
    pedido
}

/// Si la captura abierta es para el agente (y no para la zona de la clase).
pub fn esperando() -> bool {
    ESPERANDO.load(Ordering::SeqCst)
}

/// La captura que se abre no es para el agente.
pub fn no_esperar() {
    ESPERANDO.store(false, Ordering::SeqCst);
}

/// **Llega la zona** del recorte (`None`: se cancelo). Con ella, la pildora
/// se abre con la hoja para preguntar.
pub fn llego(imagen: Option<ImagenRgba>) {
    ESPERANDO.store(false, Ordering::SeqCst);
    let Some(imagen) = imagen.filter(|i| i.ancho >= MINIMO && i.alto >= MINIMO) else {
        return;
    };
    if let Ok(mut z) = ZONA.lock() {
        *z = Some(imagen);
    }
    super::abrir();
}

/// Lo mas pequeno que se toma como zona (un clic sin arrastrar no marca).
const MINIMO: u32 = 8;

/// Si hay una zona marcada.
pub fn hay() -> bool {
    ZONA.lock().is_ok_and(|z| z.is_some())
}

/// Quita la zona marcada.
pub fn quitar() {
    if let Ok(mut z) = ZONA.lock() {
        *z = None;
    }
}

/// **La zona para el pedido** (y ya no queda marcada).
pub fn tomar() -> Option<ImagenRgba> {
    ZONA.lock().ok().and_then(|mut z| z.take())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn imagen(ancho: u32, alto: u32) -> ImagenRgba {
        ImagenRgba {
            ancho,
            alto,
            pixeles: vec![0; (ancho * alto * 4) as usize],
        }
    }

    #[test]
    fn la_zona_se_toma_una_vez_y_un_clic_no_marca() {
        quitar();
        // Caso negativo: un clic sin arrastrar (2 x 2) no es una zona.
        ESPERANDO.store(true, Ordering::SeqCst);
        llego(Some(imagen(2, 2)));
        assert!(!esperando());
        assert!(!hay());
        llego(None);
        assert!(!hay());
        // Una de verdad queda hasta que se toma.
        if let Ok(mut z) = ZONA.lock() {
            *z = Some(imagen(40, 20));
        }
        assert!(hay());
        assert_eq!(tomar().map(|i| (i.ancho, i.alto)), Some((40, 20)));
        assert!(tomar().is_none());
    }
}
