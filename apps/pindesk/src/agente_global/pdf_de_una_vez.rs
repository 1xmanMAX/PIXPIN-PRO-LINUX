//! **Un PDF entero de una vez** (Android `4ce6cbcb`, `PdfDeUnaVez`): para
//! «resume este PDF», «¿de qué trata el documento X?» o «léeme el informe»,
//! el PDF va **entero en la peticion** como bloque `document` de Claude
//! (`pindesk_ia::motor::Parte::Documento`), y el modelo lo lee de una vez:
//! con su texto, sus tablas y lo escaneado, sin el OCR hoja a hoja ni leer
//! por partes.
//!
//! - **Cual**: el que tiene delante (la ventana del visor lleva su nombre) o
//!   el que nombra, de los adjuntos de los chats.
//! - **Hasta [`MAX_HOJAS`] hojas y [`MAX_BYTES`]** (lo que admite Claude en
//!   una peticion); mas, o con DeepSeek (no lee documentos), o un PDF con
//!   contrasena: como antes, con sus herramientas (el texto, el OCR).
//! - Por el servidor de PinDesk hace falta que deje preguntas grandes (en
//!   Android se subio a 32 MB, `MENSAJES_MAX_BYTES`).

use std::path::{Path, PathBuf};

/// Lo mas que va en una peticion (Claude: 100 hojas y 32 MB con el resto).
pub const MAX_HOJAS: usize = 100;
pub const MAX_BYTES: u64 = 22 * 1024 * 1024;

fn llano(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            otro => otro,
        })
        .collect()
}

/// **Si el pedido quiere el documento entero**: resumirlo, de que trata,
/// leerlo, explicarlo… y nombra un documento (o «este»).
pub fn pide_entero(pedido: &str) -> bool {
    let t = llano(pedido);
    let palabras: Vec<&str> = t
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let verbo = palabras.iter().any(|w| {
        [
            "resum", "summari", "leeme", "lee", "leer", "explica", "explain",
        ]
        .iter()
        .any(|v| w.starts_with(v))
    }) || t.contains("de que trata")
        || t.contains("que dice")
        || t.contains("what is it about")
        || t.contains("what does it say");
    let documento = palabras.iter().any(|w| {
        [
            "pdf",
            "documento",
            "libro",
            "informe",
            "articulo",
            "archivo",
            "tesis",
            "document",
            "book",
            "report",
            "paper",
        ]
        .contains(w)
    });
    verbo && documento
}

/// **El PDF del pedido**: de `candidatos` (nombre, ruta), el de la ventana
/// de delante o el que nombra el pedido (por su nombre sin extension).
pub fn elegir<'a>(
    candidatos: &'a [(String, PathBuf)],
    pedido: &str,
    delante: Option<&str>,
) -> Option<&'a Path> {
    let pdfs: Vec<&(String, PathBuf)> = candidatos
        .iter()
        .filter(|(n, _)| llano(n).ends_with(".pdf"))
        .collect();
    let base = |n: &str| llano(n.trim_end_matches(".pdf").trim_end_matches(".PDF"));
    let largo = |n: &str| base(n).chars().count();
    // El de delante primero; si no, el nombrado (el nombre mas largo que
    // encaje, para no confundir «Plano» con «Plano Juliaca»).
    let en = |texto: &str| {
        let t = llano(texto);
        pdfs.iter()
            .filter(|(n, _)| {
                let b = base(n);
                b.chars().count() >= 3 && t.contains(&b)
            })
            .max_by_key(|(n, _)| largo(n))
            .map(|(_, r)| r.as_path())
    };
    delante.and_then(en).or_else(|| en(pedido))
}

/// **El documento para la peticion**, si cabe: sus bytes. `None` si es
/// muy grande, tiene contrasena o no se abre. Uno con solo contrasena de
/// propietario va descifrado con la vacia (Android `4bb94442`: la nube no
/// abre uno cifrado).
pub fn leer_si_cabe(ruta: &Path) -> Option<Vec<u8>> {
    if pindesk_conclave::archivos::tiene_clave(ruta) {
        return None;
    }
    let bytes = std::fs::metadata(ruta).ok()?.len();
    if bytes > MAX_BYTES {
        return None;
    }
    let hojas = pindesk_pdf::rapido::paginas(ruta)
        .or_else(|| Some(pindesk_pdf::Documento::abrir(ruta).ok()?.medidas().len()))?;
    if hojas == 0 || hojas > MAX_HOJAS {
        return None;
    }
    pindesk_conclave::archivos::pdf_en_claro(std::fs::read(ruta).ok()?)
}

/// Los PDF de los chats, como (nombre, ruta).
pub fn de_los_chats(raiz: &Path) -> Vec<(String, PathBuf)> {
    crate::asistente::documentos_acciones::candidatos(raiz)
        .into_iter()
        .map(|c| (c.nombre, c.ruta))
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn quiere_el_documento_entero() {
        for si in [
            "resume este PDF",
            "¿de qué trata el documento de la obra?",
            "léeme el informe de suelos",
            "summarize this document",
        ] {
            assert!(pide_entero(si), "{si}");
        }
        for no in ["abre el pdf", "resume mis tareas", "busca el plano"] {
            assert!(!pide_entero(no), "{no}");
        }
    }

    #[test]
    fn elige_el_de_delante_o_el_nombrado() {
        let c = vec![
            ("Plano.pdf".to_string(), PathBuf::from("a/Plano.pdf")),
            (
                "Plano Juliaca.pdf".to_string(),
                PathBuf::from("b/Plano Juliaca.pdf"),
            ),
            (
                "Informe de suelos.PDF".to_string(),
                PathBuf::from("c/i.PDF"),
            ),
            ("Hoja.xlsx".to_string(), PathBuf::from("d/Hoja.xlsx")),
        ];
        assert_eq!(
            elegir(&c, "resume este pdf", Some("Plano Juliaca.pdf - PinDesk")),
            Some(Path::new("b/Plano Juliaca.pdf"))
        );
        assert_eq!(
            elegir(&c, "léeme el informe de suelos", Some("Tareas")),
            Some(Path::new("c/i.PDF"))
        );
        assert_eq!(elegir(&c, "resume la hoja", None), None);
    }
}
