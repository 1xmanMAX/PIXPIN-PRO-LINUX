//! **`Ctrl` + arrastrar: sale el fichero original** (6-dic-2026, el dueño:
//! «mantengo presionado Control, doy clic al PDF y lo arrastro y sale su
//! archivo original; si lo quiero con sus anotaciones, el botón de
//! compartir; que funcione con todos los formatos»).
//!
//! El gesto es uno solo para todos los visores
//! (`pindesk_shell::arrastrar_original`); aqui solo se le pone la pista de la
//! app: el globo de las barras (`globo_pista`) bajo el cursor, con
//! «Arrastra para enviar el original» en el idioma de la app.
//!
//! Quien lo usa: los lectores como pin al nacer (`lector_pin::PinLector::
//! al_nacer`, con su fichero original: PDF, Word, PowerPoint, hojas,
//! documentos y textos, Office, HTML y obra), el replanteo, y los planos y
//! modelos (`pindesk_cad::ventana::al_crear_ventana`). Los pines de fotos,
//! videos y fichas tienen su propio `Ctrl` + arrastrar (`pindesk_pin`).

use std::path::Path;
use std::rc::Rc;

use pindesk_geom::Rect;
use windows::Win32::Foundation::HWND;

/// La ventana `hwnd` ensena `original`: `Ctrl` + arrastrar lo saca. Si es
/// una copia leida en nombre de otro (`pindesk_proyecto::anotado::suplir`:
/// el PDF de paginas de un Word, la pagina de un cronograma), sale ese otro;
/// y si ese ya no esta, la copia.
pub fn apuntar(hwnd: HWND, original: &Path) {
    let suplido = pindesk_proyecto::anotado::original_de(original);
    let pista: pindesk_shell::arrastrar_original::Pista = Rc::new(|donde| match donde {
        Some((p, e)) => {
            let texto = crate::ventana_editor::exportar::textos().t("arrastrar-original-pista");
            // Bajo la punta del cursor, sin taparla.
            let bajo_el_cursor = Rect {
                x: p.x,
                y: p.y,
                ancho: 0,
                alto: (16.0 * e).round() as u32,
            };
            crate::globo_pista::mostrar(&texto, bajo_el_cursor, e);
        }
        None => crate::globo_pista::ocultar(),
    });
    let (original, mostrada) = match &suplido {
        Some(o) => (o.as_path(), Some(original)),
        None => (original, None),
    };
    pindesk_shell::arrastrar_original::apuntar(hwnd, original, mostrada, Some(pista));
}

/// Para los visores de `pindesk-cad`: cada ventana que nazca en este hilo
/// ofrece `original` (hasta la siguiente llamada).
pub fn en_las_ventanas_de_cad(original: &Path) {
    let original = original.to_path_buf();
    pindesk_cad::ventana::al_crear_ventana(Some(Rc::new(move |hwnd| apuntar(hwnd, &original))));
}
