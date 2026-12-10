//! **El [`Documento`] fuera de Windows** (Linux; 10-dic-2026): las hojas las
//! pinta solo el motor propio (`pindesk_pdf_rapido::dibujo`, sobre
//! `librerias/lector-pdf`), que en Windows va primero y tiene a
//! `Windows.Data.Pdf` de red.
//!
//! Aqui no hay red, asi que una hoja que el motor no pintaria en automatico
//! (pasa el presupuesto de su gama, tiene algo que no cubre del todo, o esta
//! puesto el «PDF: dibujo ligero», que alli es pintar con Windows) se pinta
//! **igual, con el motor y sin politica** ([`rapido::Documento::pintar`]):
//! mejor la hoja con lo que el motor sabe que una hoja en blanco. Solo se da
//! error si el motor falla de verdad, si pide una contrasena que no se tiene
//! o si el tamano no vale.
//!
//! La misma forma que el de Windows: `abrir`, `paginas`, `ruta`, `medidas`,
//! `renderizar`, `renderizar_trozo`, `pinta_el_propio`. Este si es `Send`
//! (no hay COM que soltar en el mismo hilo).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use pindesk_codec::imagen::ImagenRgba;

use crate::rapido::dibujo::{self, NoDibuja};
use crate::{ANCHO_MAXIMO, ErrorPdf, leer_cabecera, parece_pdf, rapido};

/// Un PDF abierto con el lector propio, listo para preguntarle paginas.
pub struct Documento {
    paginas: u32,
    ruta: PathBuf,
}

impl Documento {
    /// Abre el PDF de `ruta`. Los mismos finales malos que en Windows: no
    /// existe, no es un PDF, esta cifrado, esta danado o no tiene hojas.
    pub fn abrir(ruta: &Path) -> Result<Documento, ErrorPdf> {
        if !ruta.is_file() {
            return Err(ErrorPdf::NoExiste(ruta.to_path_buf()));
        }
        let legible = pindesk_conclave::archivos::legible(ruta);
        if !parece_pdf(&leer_cabecera(legible.as_path())) {
            return Err(ErrorPdf::NoEsPdf(ruta.to_path_buf()));
        }
        let Some(d) = rapido::abierto(ruta) else {
            return Err(ErrorPdf::Corrupto {
                ruta: ruta.to_path_buf(),
                fuente: std::io::Error::other("el lector propio no lo entiende"),
            });
        };
        if d.necesita_clave() {
            return Err(ErrorPdf::Cifrado(ruta.to_path_buf()));
        }
        let paginas = d.paginas() as u32;
        if paginas == 0 {
            return Err(ErrorPdf::SinPaginas(ruta.to_path_buf()));
        }
        Ok(Documento {
            paginas,
            ruta: ruta.to_path_buf(),
        })
    }

    /// Cuantas paginas tiene. Nunca cero: un PDF sin paginas no se abre.
    pub fn paginas(&self) -> u32 {
        self.paginas
    }

    /// La ruta con la que se abrio.
    pub fn ruta(&self) -> &Path {
        &self.ruta
    }

    /// **Lo que mide cada pagina**, ya girada (lo que se ve), sin dibujar
    /// ninguna, en las unidades de `PdfPage.Size` de Windows (DIP: un punto
    /// son 4/3), que es lo que esperan el lector y el vistazo. `(0, 0)` si
    /// una no se puede medir.
    pub fn medidas(&self) -> Vec<(f32, f32)> {
        if let Some(m) = rapido::medidas(&self.ruta)
            && m.len() == self.paginas as usize
        {
            return m;
        }
        const DIP_POR_PUNTO: f64 = 96.0 / 72.0;
        let d = self.propio();
        (0..self.paginas as usize)
            .map(|i| {
                d.as_ref()
                    .and_then(|d| d.tamano_pt(i))
                    .map_or((0.0, 0.0), |(w, h)| {
                        ((w * DIP_POR_PUNTO) as f32, (h * DIP_POR_PUNTO) as f32)
                    })
            })
            .collect()
    }

    /// Dibuja la pagina `indice` (desde 0) con este ancho en pixeles; el
    /// alto, de la proporcion de la pagina. El ancho que sale es el pedido.
    pub fn renderizar(&self, indice: u32, ancho: u32) -> Result<ImagenRgba, ErrorPdf> {
        if ancho == 0 || ancho > ANCHO_MAXIMO {
            return Err(ErrorPdf::AnchoInvalido { ancho });
        }
        self.comprobar_indice(indice)?;
        let d = self.propio_o_error()?;
        let (pw, ph) = d
            .tamano_pt(indice as usize)
            .ok_or(ErrorPdf::RenderVacio { indice })?;
        let alto = dibujo::alto_para(ancho, pw, ph).ok_or(ErrorPdf::RenderVacio { indice })?;
        match d.dibujar_hoja(indice as usize, ancho) {
            Ok(img) => Ok(de_imagen(&img)),
            Err(e) => self.a_la_fuerza(&d, indice, [0.0, 0.0, 1.0, 1.0], ancho, alto, e),
        }
    }

    /// **Un trozo de la pagina** (`trozo`: x, y, ancho y alto en fracciones
    /// de la pagina) a `ancho` x `alto` pixeles: lo que usa el lienzo para
    /// verse nitido al acercarse.
    pub fn renderizar_trozo(
        &self,
        indice: u32,
        trozo: (f32, f32, f32, f32),
        ancho: u32,
        alto: u32,
    ) -> Result<ImagenRgba, ErrorPdf> {
        if ancho == 0 || ancho > ANCHO_MAXIMO || alto == 0 || alto > ANCHO_MAXIMO {
            return Err(ErrorPdf::AnchoInvalido { ancho });
        }
        self.comprobar_indice(indice)?;
        let (fx, fy, fw, fh) = trozo;
        if !(fw > 0.0 && fh > 0.0) {
            return Err(ErrorPdf::RenderVacio { indice });
        }
        let d = self.propio_o_error()?;
        let nucleos = std::thread::available_parallelism().map_or(1, |n| n.get());
        let hilos = rapido::teselas::cuantos_hilos(4, nucleos);
        let f = [fx, fy, fw, fh];
        match d.dibujar_trozo(indice as usize, f, ancho, alto, hilos) {
            Ok(img) => Ok(de_imagen(&img)),
            Err(e) => self.a_la_fuerza(&d, indice, f, ancho, alto, e),
        }
    }

    /// Si la hoja la pinta el motor propio por su camino de siempre (con lo
    /// guardado y las teselas). Fuera de Windows todas las pinta el motor;
    /// esto dice si ademas va por su camino rapido.
    pub fn pinta_el_propio(&self, indice: u32) -> bool {
        indice < self.paginas
            && self
                .propio()
                .is_some_and(|d| d.usar_propio(indice as usize).is_ok())
    }

    fn comprobar_indice(&self, indice: u32) -> Result<(), ErrorPdf> {
        if indice >= self.paginas {
            return Err(ErrorPdf::PaginaFueraDeRango {
                indice,
                paginas: self.paginas,
            });
        }
        Ok(())
    }

    /// El documento del lector propio (se pide cada vez: `rapido::soltar`
    /// tiene que poder soltarlo antes de escribir encima).
    fn propio(&self) -> Option<Arc<rapido::Documento>> {
        rapido::abierto(&self.ruta)
    }

    fn propio_o_error(&self) -> Result<Arc<rapido::Documento>, ErrorPdf> {
        self.propio().ok_or_else(|| ErrorPdf::Corrupto {
            ruta: self.ruta.clone(),
            fuente: std::io::Error::other("el lector propio ya no lo abre"),
        })
    }

    /// Lo que en Windows iria a `Windows.Data.Pdf`: aqui, el motor sin
    /// politica. `antes` es por que no salio por el camino de siempre.
    fn a_la_fuerza(
        &self,
        d: &rapido::Documento,
        indice: u32,
        f: [f32; 4],
        ancho: u32,
        alto: u32,
        antes: NoDibuja,
    ) -> Result<ImagenRgba, ErrorPdf> {
        match antes {
            NoDibuja::Clave => return Err(ErrorPdf::Cifrado(self.ruta.clone())),
            NoDibuja::Tamano => return Err(ErrorPdf::AnchoInvalido { ancho }),
            _ => {}
        }
        tracing::debug!(motivo = ?antes, hoja = indice, "pdf: la hoja, con el motor sin politica");
        let (pw, ph) = d
            .tamano_pt(indice as usize)
            .ok_or(ErrorPdf::RenderVacio { indice })?;
        let disp = dibujo::transformacion(f, pw, ph, ancho, alto);
        let largo = ancho as usize * alto as usize * 4;
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(largo)
            .map_err(|_| ErrorPdf::AnchoInvalido { ancho })?;
        rgba.resize(largo, 0);
        match d.pintar(indice as usize, disp, ancho, alto, &mut rgba, None) {
            Ok(_) => Ok(ImagenRgba {
                ancho,
                alto,
                pixeles: rgba,
            }),
            Err(NoDibuja::Clave) => Err(ErrorPdf::Cifrado(self.ruta.clone())),
            Err(e) => Err(ErrorPdf::Corrupto {
                ruta: self.ruta.clone(),
                fuente: std::io::Error::other(format!("la hoja {indice} no se pinta: {e:?}")),
            }),
        }
    }
}

fn de_imagen(img: &dibujo::Imagen) -> ImagenRgba {
    ImagenRgba {
        ancho: img.ancho,
        alto: img.alto,
        pixeles: img.rgba.clone(),
    }
}
