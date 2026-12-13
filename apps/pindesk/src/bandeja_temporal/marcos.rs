//! **La seccion «Marcos» de la bandeja** (13-dic-2026, el dueno: los marcos
//! de los visores recogidos en la bandeja, aparte del historial, agrupados
//! por documento y cada uno con su miniatura, con los mismos gestos que las
//! demas filas).
//!
//! - **No se guardan otra vez**: se leen de donde ya estan
//!   (`marcos_doc::leer`, el `<fichero>.pixpin-marcos` o el del mensaje de
//!   un adjunto). La bandeja solo apunta que documentos tienen marcos (el
//!   `marcos.txt` de su carpeta, `pindesk_bandeja::marcos::Indice`).
//! - **Se entera sola**: cada visor que abre un documento con marcos, o que
//!   los guarda al poner, quitar u ordenar uno, llama a [`conocer`]
//!   (`marcos_doc::Marcos::de` y `guardar`). Asi un marco borrado en el
//!   visor se va tambien de aqui, y un documento sin marcos sale de la
//!   seccion. Con la ventana abierta, ademas, [`releer`] mira cada pocos
//!   segundos si cambio algun fichero de marcos por fuera (otro aparato).
//! - **Los recortes**, en su hilo («bandeja-marcos») y en una cache
//!   (`<bandeja>\marcos\<documento>\<recorte>\`): el PNG con el nombre que
//!   se lleva al soltarlo («plano - Marco 3.png») y su miniatura. Se pintan
//!   del PDF (las mismas piezas que la barra de marcos del lector,
//!   `lector_pdf::panel_de_marcos::pintar_piezas`) o se recortan de la
//!   imagen (los marcos de un pin de foto, en sus pixeles). De lo demas
//!   (Word, libros, hojas de calculo, paginas) no hay recorte: la fila
//!   lleva su numero y un doble clic abre el documento. La carpeta de un
//!   recorte cambia con el marco, su numero o el documento, y lo que ya no
//!   sirve se barre.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, mpsc};
use std::time::SystemTime;

use pindesk_bandeja::marcos::{self as bm, Indice};
use pindesk_bandeja::{Origen, Tipo};
use pindesk_codec::ImagenRgba;
use pindesk_store::Catalogo;
use pindesk_ui::panel_de_marcos as pm;

use super::{Fila, MarcoDe};
use crate::marcos_doc::Marco;

/// Cada cuanto se mira, como mucho, si cambio algun fichero de marcos.
const MS_RELEER: u64 = 3_000;

/// Un documento con marcos, como se leyo.
#[derive(Clone)]
struct Doc {
    ruta: PathBuf,
    /// El fichero de sus marcos y su fecha al leerlo.
    guardado: Option<PathBuf>,
    visto: Option<SystemTime>,
    lista: Vec<Marco>,
    /// Fecha y peso del documento: si cambia, los recortes se rehacen.
    sello: u64,
}

/// Los documentos con marcos, en el orden del indice (el ultimo tocado
/// primero). `None` hasta que el hilo lee el indice.
static DOCS: Mutex<Option<Vec<Doc>>> = Mutex::new(None);
static TRABAJADOR: Mutex<Option<mpsc::Sender<Encargo>>> = Mutex::new(None);
static ULTIMO_RELEER: AtomicU64 = AtomicU64::new(0);

enum Encargo {
    Conocer {
        doc: PathBuf,
        lista: Vec<Marco>,
        guardado: Option<PathBuf>,
    },
    Releer,
}

fn cache() -> PathBuf {
    super::carpeta().join("marcos")
}

fn fichero_del_indice() -> PathBuf {
    super::carpeta().join("marcos.txt")
}

/// **Un visor leyo o guardo los marcos de `doc`** (desde cualquier hilo).
pub(crate) fn conocer(doc: &Path, lista: &[Marco], guardado: Option<&Path>) {
    encargar(Encargo::Conocer {
        doc: doc.to_path_buf(),
        lista: lista.to_vec(),
        guardado: guardado.map(Path::to_path_buf),
    });
}

/// **Mira si cambio algun fichero de marcos** (o lee el indice la primera
/// vez); como mucho una vez cada [`MS_RELEER`].
pub(crate) fn releer() {
    let ahora = super::ahora();
    let antes = ULTIMO_RELEER.load(Ordering::Relaxed);
    if ahora.saturating_sub(antes) < MS_RELEER {
        return;
    }
    ULTIMO_RELEER.store(ahora, Ordering::Relaxed);
    encargar(Encargo::Releer);
}

fn encargar(e: Encargo) {
    // En las pruebas no se escribe en los datos del usuario.
    if cfg!(test) {
        return;
    }
    let mut g = TRABAJADOR.lock().unwrap_or_else(|e| e.into_inner());
    let e = match g.as_ref() {
        Some(tx) => match tx.send(e) {
            Ok(()) => return,
            Err(mpsc::SendError(e)) => e,
        },
        None => e,
    };
    let (tx, rx) = mpsc::channel::<Encargo>();
    let lanzado = std::thread::Builder::new()
        .name("bandeja-marcos".into())
        .spawn(move || {
            let _ = pindesk_shell::prioridad::hilo_por_debajo_de_lo_normal();
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let mut hilo = Hilo::default();
            while let Ok(e) = rx.recv() {
                hilo.atender(e);
            }
        });
    match lanzado {
        Ok(_) => {
            if tx.send(e).is_ok() {
                *g = Some(tx);
            }
        }
        Err(err) => tracing::warn!(?err, "bandeja: sin hilo de marcos"),
    }
}

fn fecha(r: &Path) -> Option<SystemTime> {
    std::fs::metadata(r).and_then(|m| m.modified()).ok()
}

fn sello_de(doc: &Path) -> u64 {
    let Ok(m) = std::fs::metadata(doc) else {
        return 0;
    };
    let s = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    s ^ m.len().rotate_left(32)
}

fn leer_doc(ruta: &Path) -> Doc {
    let (lista, guardado) = crate::marcos_doc::leer(ruta);
    let guardado = guardado.map(|g| g.ruta);
    Doc {
        ruta: ruta.to_path_buf(),
        visto: guardado.as_deref().and_then(fecha),
        guardado,
        lista,
        sello: sello_de(ruta),
    }
}

/// Lo que lleva el hilo: los recortes que no salieron (no se reintentan
/// mientras viva).
#[derive(Default)]
struct Hilo {
    fallidos: HashSet<PathBuf>,
}

impl Hilo {
    fn atender(&mut self, e: Encargo) {
        let mut docs = DOCS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .unwrap_or_else(|| {
                let texto = std::fs::read_to_string(fichero_del_indice()).unwrap_or_default();
                Indice::de_texto(&texto)
                    .documentos
                    .iter()
                    .map(|d| leer_doc(d))
                    .filter(|d| !d.lista.is_empty())
                    .collect()
            });
        let mut indice = Indice {
            documentos: docs.iter().map(|d| d.ruta.clone()).collect(),
        };
        let huella = |docs: &[Doc]| -> Vec<(PathBuf, Vec<Marco>)> {
            docs.iter()
                .map(|d| (d.ruta.clone(), d.lista.clone()))
                .collect()
        };
        let antes = huella(&docs);
        let primera = DOCS.lock().unwrap_or_else(|e| e.into_inner()).is_none();
        let mut tocados: Vec<PathBuf> = Vec::new();
        let es_releer = matches!(e, Encargo::Releer);
        match e {
            Encargo::Conocer {
                doc,
                lista,
                guardado,
            } => {
                docs.retain(|d| d.ruta != doc);
                if !lista.is_empty() {
                    docs.insert(
                        0,
                        Doc {
                            visto: guardado.as_deref().and_then(fecha),
                            guardado,
                            lista,
                            sello: sello_de(&doc),
                            ruta: doc.clone(),
                        },
                    );
                }
                tocados.push(doc);
            }
            Encargo::Releer => {
                for d in &mut docs {
                    let ahora = d.guardado.as_deref().and_then(fecha);
                    if ahora != d.visto || sello_de(&d.ruta) != d.sello {
                        *d = leer_doc(&d.ruta);
                    }
                }
                docs.retain(|d| !d.lista.is_empty() && d.ruta.exists());
                tocados.extend(docs.iter().map(|d| d.ruta.clone()));
            }
        }
        let nuevo = Indice {
            documentos: docs.iter().map(|d| d.ruta.clone()).collect(),
        };
        if nuevo != indice {
            indice = nuevo;
            let f = fichero_del_indice();
            let escrito = f
                .parent()
                .is_some_and(|c| std::fs::create_dir_all(c).is_ok())
                && std::fs::write(&f, indice.a_texto()).is_ok();
            if !escrito {
                tracing::warn!("bandeja: no se pudo escribir el indice de marcos");
            }
        }
        let cambiado = primera || huella(&docs) != antes;
        *DOCS.lock().unwrap_or_else(|e| e.into_inner()) = Some(docs.clone());
        if cambiado {
            super::cambio();
        }
        // Los recortes que falten de lo tocado (y lo viejo, barrido).
        let textos = super::textos();
        for ruta in &tocados {
            if let Some(d) = docs.iter().find(|d| &d.ruta == ruta) {
                if self.recortar(d, &textos) {
                    super::cambio();
                }
            } else {
                let _ = std::fs::remove_dir_all(bm::carpeta_del_documento(&cache(), ruta));
            }
        }
        if es_releer {
            barrer_documentos(&indice);
        }
    }

    /// Hace los recortes que falten de `d` y barre los que ya no sirven.
    /// `true` si hizo alguno.
    fn recortar(&mut self, d: &Doc, textos: &Catalogo) -> bool {
        let cache = cache();
        let mut vivos = HashSet::new();
        let mut hecho = false;
        let mut pdf: Option<Option<(pindesk_pdf::Documento, pindesk_docs::vista::Hojas)>> = None;
        let mut imagen: Option<Option<ImagenRgba>> = None;
        for (k, m) in d.lista.iter().enumerate() {
            let (dir, png, mini) = sitio(&cache, d, k, m, textos);
            vivos.insert(dir.clone());
            if png.exists() || self.fallidos.contains(&dir) {
                continue;
            }
            let img = match clase(&d.ruta) {
                Clase::Pdf => {
                    let abierto = pdf.get_or_insert_with(|| {
                        let doc = pindesk_pdf::Documento::abrir(&d.ruta)
                            .map_err(|err| tracing::debug!(?err, "bandeja: el PDF no se abre"))
                            .ok()?;
                        let hojas = pindesk_docs::vista::Hojas::colocar(&doc.medidas());
                        Some((doc, hojas))
                    });
                    abierto.as_ref().and_then(|(doc, hojas)| {
                        let salida = pm::medidas_del_recorte(
                            m.ancho(),
                            m.alto(),
                            crate::lector_pdf::panel_de_marcos::LADO_DEL_RECORTE,
                        );
                        let piezas = pm::piezas(
                            m.caja,
                            pindesk_docs::vista::ANCHO_HOJA,
                            &hojas.arriba,
                            &hojas.altos,
                            salida,
                        );
                        crate::lector_pdf::panel_de_marcos::pintar_piezas(doc, &piezas, salida)
                    })
                }
                Clase::Imagen => {
                    let entera = imagen.get_or_insert_with(|| pindesk_codec::cargar(&d.ruta).ok());
                    entera.as_ref().and_then(|i| {
                        let (ancho, alto, pixeles) =
                            bm::recortar(i.ancho, i.alto, &i.pixeles, m.caja)?;
                        Some(ImagenRgba {
                            ancho,
                            alto,
                            pixeles,
                        })
                    })
                }
                Clase::Otra => None,
            };
            let guardado = img.is_some_and(|img| {
                std::fs::create_dir_all(&dir).is_ok()
                    && super::miniatura_de_imagen(&img).is_some_and(|m| {
                        pindesk_codec::guardar(&m, &mini, pindesk_codec::FormatoImagen::Png).is_ok()
                    })
                    && pindesk_codec::guardar(&img, &png, pindesk_codec::FormatoImagen::Png).is_ok()
            });
            if guardado {
                hecho = true;
            } else {
                self.fallidos.insert(dir);
            }
        }
        // Lo de marcos que ya no estan (o que cambiaron).
        let carpeta = bm::carpeta_del_documento(&cache, &d.ruta);
        if let Ok(rd) = std::fs::read_dir(&carpeta) {
            for e in rd.flatten() {
                if !vivos.contains(&e.path()) {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        }
        hecho
    }
}

/// Barre las carpetas de documentos que ya no estan en el indice.
fn barrer_documentos(indice: &Indice) {
    let cache = cache();
    let vivas: HashSet<PathBuf> = indice
        .documentos
        .iter()
        .map(|d| bm::carpeta_del_documento(&cache, d))
        .collect();
    if let Ok(rd) = std::fs::read_dir(&cache) {
        for e in rd.flatten() {
            if !vivas.contains(&e.path()) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
}

enum Clase {
    Pdf,
    Imagen,
    Otra,
}

fn clase(doc: &Path) -> Clase {
    let ext = doc
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if ext == "pdf" {
        Clase::Pdf
    } else if pindesk_codec::FormatoImagen::por_extension(&ext).is_some() {
        Clase::Imagen
    } else {
        Clase::Otra
    }
}

/// La carpeta del recorte del marco `k` de `d`, su PNG y su miniatura.
fn sitio(
    cache: &Path,
    d: &Doc,
    k: usize,
    m: &Marco,
    textos: &Catalogo,
) -> (PathBuf, PathBuf, PathBuf) {
    let dir = bm::carpeta_del_recorte(cache, &d.ruta, pm::clave(m.caja, m.parte), k + 1, d.sello);
    let stem = d
        .ruta
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let png = dir.join(format!("{stem} - {}.png", nombre_del_marco(k + 1, textos)));
    let mini = dir.join("miniatura.png");
    (dir, png, mini)
}

fn nombre_del_marco(n: usize, textos: &Catalogo) -> String {
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("n", n);
    textos.t_args("marcos-lista-fila", &a)
}

/// La clave de una fila de marcos: aparte de las del historial (el bit de
/// arriba), por documento y numero (0, la cabecera del documento).
fn clave(doc: &Path, n: usize) -> u64 {
    let h = pindesk_bandeja::modelo::huella(doc.to_string_lossy().as_bytes());
    (1 << 63) | ((h & 0x0007_FFFF_FFFF_FFFF) << 12) | (n as u64 & 0xFFF)
}

/// **Las filas de la seccion «Marcos»**: por documento, su cabecera (el
/// nombre del fichero) y debajo una fila por marco, en su orden.
pub(crate) fn filas(textos: &Catalogo) -> Vec<Fila> {
    let docs = DOCS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default();
    let cache = cache();
    let mut v = Vec::new();
    for d in &docs {
        let usado_ms = d
            .visto
            .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
            .map_or(0, |t| t.as_millis() as u64);
        let nombre = d
            .ruta
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
        let base = Fila {
            id: 0,
            pieza: None,
            piezas: 0,
            desplegada: false,
            nombre,
            extracto: None,
            rutas: Vec::new(),
            origen: Origen::Marco,
            tipo: Tipo::Imagen,
            ruta: d.ruta.clone(),
            miniatura: None,
            fijado: false,
            enlace: false,
            usado_ms,
            existe: false,
            marco: Some(MarcoDe {
                doc: d.ruta.clone(),
                n: d.lista.len(),
                clave: clave(&d.ruta, 0),
            }),
            cabecera: true,
        };
        v.push(base.clone());
        for (k, m) in d.lista.iter().enumerate() {
            let (_, png, mini) = sitio(&cache, d, k, m, textos);
            let existe = png.exists();
            v.push(Fila {
                nombre: nombre_del_marco(k + 1, textos),
                rutas: if existe {
                    vec![png.clone()]
                } else {
                    Vec::new()
                },
                miniatura: mini.exists().then_some(mini),
                ruta: png,
                existe,
                marco: Some(MarcoDe {
                    doc: d.ruta.clone(),
                    n: k + 1,
                    clave: clave(&d.ruta, k + 1),
                }),
                cabecera: false,
                ..base.clone()
            });
        }
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_claves_de_los_marcos_no_chocan_con_las_del_historial() {
        let d = Path::new("C:\\planos\\casa.pdf");
        let k = clave(d, 3);
        assert_ne!(k & (1 << 63), 0);
        assert_ne!(k, clave(d, 0));
        assert_ne!(k, clave(Path::new("C:\\planos\\otra.pdf"), 3));
        // Caso negativo: una del historial nunca lleva el bit de arriba.
        assert_eq!(super::super::clave(123_456, Some(2)) & (1 << 63), 0);
    }

    #[test]
    fn de_que_se_saca_el_recorte() {
        assert!(matches!(clase(Path::new("a.PDF")), Clase::Pdf));
        assert!(matches!(clase(Path::new("a.png")), Clase::Imagen));
        assert!(matches!(clase(Path::new("a.docx")), Clase::Otra));
    }
}
