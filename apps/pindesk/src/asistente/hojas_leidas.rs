//! **Lo leido de un PDF escaneado, guardado por documento** (Android
//! `d7efdc36`, `LecturaDeHojas`: «PDF escaneados: OCR o visión por tandas con
//! progreso, caché por documento»).
//!
//! Un PDF sin capa de texto se lee con el OCR del PC (`pindesk_ocr`: Indra o
//! el de Windows) hoja a hoja. Antes cada busqueda o cada anotacion lo volvia
//! a leer (y solo las 12 primeras hojas); ahora **lo leido se guarda** en
//! `<datos>\cache\agente-hojas\<huella>.json` (la huella es la ruta, el
//! tamano y la fecha: si el PDF cambia, se lee otra vez), asi:
//!
//! - buscar, anotar o leer en el mismo escaneado la segunda vez es al
//!   instante, y se llega a [`MAX_HOJAS`] hojas (antes 12);
//! - **el progreso** ([`progreso`]) lo ensena la pildora del agente mientras
//!   lee («Leyendo la página 5 de 22…»).
//!
//! Lo de un PDF con contrasena no se guarda en el disco (en claro, no): solo
//! vive lo que dura la lectura.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use pindesk_pdf::texto::PaginaDeTexto;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Lo mas que se le pasa al OCR de un documento (y se guarda).
pub const MAX_HOJAS: usize = 60;

/// Una hoja leida: su texto y la caja de cada letra (fracciones de la hoja).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct Hoja {
    texto: String,
    cajas: Vec<Option<[f32; 4]>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Fichero {
    /// Las hojas por su numero (desde 0); `None`: aun no se leyo.
    hojas: Vec<Option<Hoja>>,
}

/// **Las hojas leidas de un documento**, con donde se guardan.
pub struct Leidas {
    ruta: Option<PathBuf>,
    f: Fichero,
    cambiado: bool,
}

/// La carpeta de la cache.
fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join("cache").join("agente-hojas")
}

/// La huella del documento: ruta, tamano y fecha.
fn huella(pdf: &Path) -> Option<String> {
    let f = pindesk_ia::documentos::Firma::de(pdf)?;
    let mut h = Sha256::new();
    h.update(pdf.to_string_lossy().to_lowercase().as_bytes());
    h.update(f.bytes.to_le_bytes());
    h.update(f.modificado.to_le_bytes());
    Some(
        h.finalize()
            .iter()
            .take(16)
            .map(|b| format!("{b:02x}"))
            .collect(),
    )
}

impl Leidas {
    /// Lo guardado de `pdf` (vacio si nada, o si tiene contrasena: entonces
    /// tampoco se guarda).
    pub fn de(raiz: &Path, pdf: &Path) -> Leidas {
        let ruta = if pindesk_conclave::archivos::tiene_clave(pdf) {
            None
        } else {
            huella(pdf).map(|h| carpeta(raiz).join(format!("{h}.json")))
        };
        let f = ruta
            .as_ref()
            .and_then(|r| std::fs::read(r).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Leidas {
            ruta,
            f,
            cambiado: false,
        }
    }

    /// La hoja `i` si ya se leyo.
    pub fn hoja(&self, i: usize) -> Option<PaginaDeTexto> {
        self.f.hojas.get(i)?.as_ref().map(|h| PaginaDeTexto {
            texto: h.texto.clone(),
            cajas: h.cajas.clone(),
        })
    }

    /// Apunta lo leido de la hoja `i`.
    pub fn poner(&mut self, i: usize, p: &PaginaDeTexto) {
        if self.f.hojas.len() <= i {
            self.f.hojas.resize(i + 1, None);
        }
        self.f.hojas[i] = Some(Hoja {
            texto: p.texto.clone(),
            cajas: p.cajas.clone(),
        });
        self.cambiado = true;
    }

    /// Cuantas hay leidas.
    #[cfg(test)]
    pub fn cuantas(&self) -> usize {
        self.f.hojas.iter().filter(|h| h.is_some()).count()
    }

    /// **Lo guarda** (si cambio y se puede).
    pub fn guardar(&mut self) {
        let Some(r) = &self.ruta else {
            return;
        };
        if !self.cambiado {
            return;
        }
        if let Some(d) = r.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        match serde_json::to_vec(&self.f) {
            Ok(b) => {
                if let Err(e) = std::fs::write(r, b) {
                    tracing::debug!(?e, "hojas leidas: no se pudo guardar");
                }
            }
            Err(e) => tracing::debug!(?e, "hojas leidas: no se pudo escribir"),
        }
        self.cambiado = false;
    }
}

/// **Lo que se esta leyendo ahora**: el nombre del documento, la hoja y
/// cuantas hay. `None` sin lectura.
static PROGRESO: Mutex<Option<(String, usize, usize)>> = Mutex::new(None);

/// Lo que se lee ahora (la pildora lo ensena).
pub fn progreso() -> Option<(String, usize, usize)> {
    PROGRESO.lock().ok()?.clone()
}

/// Apunta por donde va (o que acabo, con `None`).
pub fn apuntar(p: Option<(String, usize, usize)>) {
    if let Ok(mut g) = PROGRESO.lock() {
        *g = p;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_leido_se_guarda_y_se_relee_por_documento() {
        let dir = std::env::temp_dir().join(format!(
            "pindesk-hojas-leidas-{}",
            pindesk_shell::entorno::ahora_utc_ms()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let pdf = dir.join("escaneado.pdf");
        std::fs::write(&pdf, b"%PDF-1.4 de mentira").unwrap();
        let mut l = Leidas::de(&dir, &pdf);
        assert_eq!(l.cuantas(), 0);
        l.poner(
            2,
            &PaginaDeTexto {
                texto: "JR. ANTISUYO".into(),
                cajas: vec![Some([0.1, 0.1, 0.2, 0.2]); 12],
            },
        );
        l.guardar();
        let otra = Leidas::de(&dir, &pdf);
        assert_eq!(otra.cuantas(), 1);
        assert_eq!(otra.hoja(2).unwrap().texto, "JR. ANTISUYO");
        assert!(otra.hoja(0).is_none());
        // Si el PDF cambia, lo de antes ya no vale.
        std::fs::write(&pdf, b"%PDF-1.4 otro distinto y mas largo").unwrap();
        assert_eq!(Leidas::de(&dir, &pdf).cuantas(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
