//! **La capa de texto de los PDF escaneados** (Android `17fd5876`,
//! `pdf/nativo/OcrDeEscaneados.kt`): las hojas sin texto se pasan por el OCR
//! del equipo (`pindesk_ocr`: Windows o Indra) y lo leido —cada renglon y
//! cada palabra con su caja— se guarda en el lector propio
//! (`pindesk_pdf::rapido::Documento::poner_ocr`, en `<datos>\pdf-ocr`, un
//! archivo por documento). Desde ese momento la hoja tiene texto como la de
//! cualquier PDF: la busqueda con su indice, elegir y copiar en el lector y
//! la lectura del agente van igual. Se hace una vez por documento: otro dia
//! ya esta.
//!
//! Se lee hoja a hoja y se guarda cada una al acabarla (si se para, lo leido
//! no se pierde); si quien pidio la lectura para antes de acabar, el resto
//! sigue en segundo plano (un hilo por documento, de baja prioridad). **Un
//! PDF con contrasena no se guarda**: su texto no se escribe en el disco en
//! claro (la misma regla que los indices de busqueda).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use pindesk_pdf::rapido::{self, ocr};

/// El ancho de la hoja pintada para el OCR (el del lector y el asistente).
pub const ANCHO: u32 = 1700;

/// Donde se guardan las capas: en los datos y no en la cache (leer un
/// escaneado cuesta minutos; el indice, que se rehace en segundos, si va en
/// la cache).
pub fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join("pdf-ocr")
}

/// La carpeta de datos (la de [`preparar`]), para los indices de busqueda.
static RAIZ: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Le dice al lector propio donde guardar las capas, una vez (lo llama
/// `main` al arrancar y el agente al buscar).
pub fn preparar(raiz: &Path) {
    if ocr::carpeta().is_none() {
        ocr::poner_carpeta(Some(&carpeta(raiz)));
    }
    let mut g = RAIZ.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        *g = Some(raiz.to_path_buf());
    }
}

/// Si lo leido de `ruta` puede guardarse en el disco (no si pide contrasena,
/// ni abierto en PinDesk con ella). Uno con solo contrasena de propietario
/// si (Android `4bb94442`).
pub fn guardable(ruta: &Path) -> bool {
    !pindesk_conclave::archivos::tiene_clave(ruta) && !pindesk_conclave::archivos::esta(ruta)
}

/// Lo que da el OCR, a lo que guarda el lector propio.
pub fn lineas_leidas(lineas: &[pindesk_ocr::Linea]) -> Vec<ocr::LineaLeida> {
    lineas
        .iter()
        .map(|l| ocr::LineaLeida {
            x: l.caja.x as f32,
            y: l.caja.y as f32,
            ancho: l.caja.ancho as f32,
            alto: l.caja.alto as f32,
            texto: l.texto.clone(),
            palabras: l
                .palabras
                .iter()
                .map(|p| ocr::PalabraLeida {
                    x: p.caja.x as f32,
                    y: p.caja.y as f32,
                    ancho: p.caja.ancho as f32,
                    alto: p.caja.alto as f32,
                    texto: p.texto.clone(),
                })
                .collect(),
        })
        .collect()
}

/// **Guarda en el lector propio lo leido** de la hoja `i` de `ruta` (de una
/// imagen de la hoja entera de `ancho` x `alto`), si se puede guardar.
/// Devuelve si quedo guardado.
pub fn guardar(
    ruta: &Path,
    i: usize,
    lineas: &[pindesk_ocr::Linea],
    ancho: u32,
    alto: u32,
) -> bool {
    if !guardable(ruta) || ocr::carpeta().is_none() {
        return false;
    }
    let Some(d) = rapido::abierto(ruta) else {
        return false;
    };
    d.poner_ocr(i, &lineas_leidas(lineas), ancho, alto)
}

/// **El texto ya leido por el OCR** de la hoja `i` (de otro dia, o de otro
/// visor), como el del lector: sin volver a leerla.
pub fn ya_leida(ruta: &Path, i: usize) -> Option<pindesk_pdf::texto::PaginaDeTexto> {
    let d = rapido::abierto(ruta)?;
    if !d.con_ocr().contains(&i) {
        return None;
    }
    rapido::pagina_de_texto(&d, i)
}

/// **Lee con el OCR la hoja `i`** de `doc` (pintada a [`ANCHO`]) y la
/// guarda. Devuelve lo leido (vacio: una hoja en blanco, que se guarda igual
/// para no volver a leerla).
pub fn una_hoja(doc: &pindesk_pdf::Documento, i: usize) -> Option<Vec<pindesk_ocr::Linea>> {
    let img = doc
        .renderizar(i as u32, ANCHO)
        .map_err(|e| {
            tracing::warn!(
                ?e,
                hoja = i,
                "ocr de escaneados: hoja que no se pudo dibujar"
            )
        })
        .ok()?;
    let lineas = pindesk_ocr::reconocer(img.ancho, img.alto, &img.pixeles)
        .map_err(|e| tracing::warn!(?e, hoja = i, "ocr de escaneados: el OCR fallo"))
        .ok()?;
    guardar(doc.ruta(), i, &lineas, img.ancho, img.alto);
    Some(lineas)
}

/// Las hojas de `ruta` que faltan por leer (sin texto propio ni OCR
/// guardado), o ninguna si no se puede guardar.
pub fn pendientes(ruta: &Path) -> Vec<usize> {
    if !guardable(ruta) {
        return Vec::new();
    }
    let raiz = RAIZ.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let dir = raiz.and_then(|r| rapido::carpeta_de_indices(&r, ruta));
    rapido::abierto(ruta)
        .and_then(|d| {
            d.sin_texto(
                dir.as_deref(),
                crate::asistente::documentos_acciones::hilos_para_indexar(),
            )
        })
        .unwrap_or_default()
}

/// **Lee todas las hojas que falten** de `ruta`, una a una, avisando por
/// cual va (`avisar`: hoja leida, total) y parando si `parar`. Si se para con
/// hojas por leer, el resto sigue en segundo plano. Devuelve las leidas
/// aqui.
pub fn leer_pendientes(ruta: &Path, parar: &AtomicBool, avisar: &dyn Fn(usize, usize)) -> usize {
    if !pindesk_ocr::disponible() || ocr::carpeta().is_none() {
        return 0;
    }
    let faltan = pendientes(ruta);
    if faltan.is_empty() {
        return 0;
    }
    let Ok(doc) = pindesk_pdf::Documento::abrir(ruta) else {
        return 0;
    };
    let mut hechas = 0;
    for (k, &i) in faltan.iter().enumerate() {
        if parar.load(Ordering::Relaxed) {
            segundo_plano(ruta);
            break;
        }
        avisar(k + 1, faltan.len());
        if una_hoja(&doc, i).is_some_and(|l| !l.is_empty()) {
            hechas += 1;
        }
    }
    hechas
}

static EN_MARCHA: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);

/// Sigue leyendo en un hilo aparte las hojas que falten (uno por documento
/// a la vez), con prioridad baja.
pub fn segundo_plano(ruta: &Path) {
    let ruta = ruta.to_path_buf();
    {
        let mut g = EN_MARCHA.lock().unwrap_or_else(|e| e.into_inner());
        if !g.get_or_insert_with(HashSet::new).insert(ruta.clone()) {
            return;
        }
    }
    let r = ruta.clone();
    let lanzado = std::thread::Builder::new()
        .name("ocr-escaneado".into())
        .spawn(move || {
            let _ = pindesk_shell::prioridad::hilo_por_debajo_de_lo_normal();
            if let Ok(doc) = pindesk_pdf::Documento::abrir(&r) {
                for i in pendientes(&r) {
                    if !r.is_file() {
                        break;
                    }
                    let _ = una_hoja(&doc, i);
                }
            }
            if let Some(s) = EN_MARCHA.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                s.remove(&r);
            }
        });
    if lanzado.is_err()
        && let Some(s) = EN_MARCHA.lock().unwrap_or_else(|e| e.into_inner()).as_mut()
    {
        s.remove(&ruta);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_del_ocr_pasa_al_lector_con_sus_cajas() {
        let caja = |x, y, ancho, alto| pindesk_geom::Rect { x, y, ancho, alto };
        let l = pindesk_ocr::Linea {
            caja: caja(10, 20, 100, 10),
            texto: "Hola mundo".into(),
            palabras: vec![
                pindesk_ocr::Palabra {
                    caja: caja(10, 20, 40, 10),
                    texto: "Hola".into(),
                },
                pindesk_ocr::Palabra {
                    caja: caja(60, 20, 50, 10),
                    texto: "mundo".into(),
                },
            ],
        };
        let v = lineas_leidas(&[l]);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].texto, "Hola mundo");
        assert_eq!(v[0].palabras[1].texto, "mundo");
        assert_eq!((v[0].palabras[1].x, v[0].palabras[1].ancho), (60.0, 50.0));
        let r = ocr::a_renglones(&v, 200, 400);
        assert!((r[0].palabras[0].1[2] - 0.25).abs() < 1e-6);
        assert!(lineas_leidas(&[]).is_empty(), "caso negativo: nada, nada");
    }

    #[test]
    fn la_carpeta_va_en_los_datos_y_no_en_la_cache() {
        let c = carpeta(Path::new("datos"));
        assert_eq!(c, Path::new("datos").join("pdf-ocr"));
        assert!(!c.starts_with(Path::new("datos").join("cache")));
    }
}
