//! **Donde caen las hojas en la pantalla**, para el agente (Android
//! `f581008e`, `CapaDelVisor.encajes`): cada lector abierto apunta, al
//! pintar, su ventana (en pixeles de la pantalla) y cada hoja que se ve con
//! su sitio y su escala. Al mirar la ventana de delante
//! (`agente_global::app`) se sabe asi que pixel de la captura es que punto
//! de que hoja: con eso el agente acerca repintando del documento y marca
//! por coordenadas en la capa de esa hoja.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use pindesk_agente::vista_precisa::{Caja, Encaje, MapaAfin};

/// Una hoja que se ve: su indice, su alto en unidades de la capa (el ancho
/// es `vista::ANCHO_HOJA`), su esquina en pixeles de la ventana y los
/// pixeles por unidad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HojaVista {
    pub hoja: usize,
    pub alto: f32,
    pub x: f32,
    pub y: f32,
    pub escala: f32,
}

/// Lo que apunta un lector.
#[derive(Debug, Clone, PartialEq)]
pub struct DelLector {
    pub ruta: PathBuf,
    /// Su ventana en la pantalla.
    pub area: pindesk_geom::Rect,
    pub hojas: Vec<HojaVista>,
    /// Un PDF (se repinta del documento); un Word, no.
    pub pdf: bool,
}

static LECTORES: Mutex<Option<HashMap<isize, DelLector>>> = Mutex::new(None);

/// **Apunta** lo de la ventana `hwnd` (al pintar).
pub fn apuntar(hwnd: isize, d: DelLector) {
    if let Ok(mut g) = LECTORES.lock() {
        g.get_or_insert_with(HashMap::new).insert(hwnd, d);
    }
}

/// Se cerro el lector.
pub fn olvidar(hwnd: isize) {
    if let Ok(mut g) = LECTORES.lock()
        && let Some(m) = g.as_mut()
    {
        m.remove(&hwnd);
    }
}

/// **El lector que ocupa `rect`** (la ventana de delante, en pixeles de la
/// pantalla): el que tiene su centro dentro.
pub fn del_rectangulo(rect: pindesk_geom::Rect) -> Option<DelLector> {
    let g = LECTORES.lock().ok()?;
    g.as_ref()?
        .values()
        .find(|d| {
            let cx = d.area.x + d.area.ancho as i32 / 2;
            let cy = d.area.y + d.area.alto as i32 / 2;
            cx >= rect.x
                && cx < rect.x + rect.ancho as i32
                && cy >= rect.y
                && cy < rect.y + rect.alto as i32
        })
        .cloned()
}

/// **Los encajes para el agente**: cada hoja, de sus unidades a los pixeles
/// de la foto de `rect` (la ventana fotografiada, que empieza en su esquina).
pub fn encajes(d: &DelLector, rect: pindesk_geom::Rect) -> Vec<Encaje> {
    let (dx, dy) = ((d.area.x - rect.x) as f64, (d.area.y - rect.y) as f64);
    let ruta = d.pdf.then(|| d.ruta.display().to_string());
    d.hojas
        .iter()
        .map(|h| Encaje {
            documento: ruta.clone(),
            parte: Some(h.hoja),
            caja: Caja::nueva(
                0.0,
                0.0,
                pindesk_docs::vista::ANCHO_HOJA as f64,
                h.alto as f64,
            ),
            a_ventana: MapaAfin::escalar(h.escala as f64)
                .luego(MapaAfin::mover(dx + h.x as f64, dy + h.y as f64)),
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_hoja_cae_en_su_sitio_de_la_foto() {
        let area = pindesk_geom::Rect {
            x: 300,
            y: 200,
            ancho: 1000,
            alto: 800,
        };
        let d = DelLector {
            ruta: PathBuf::from("C:/a.pdf"),
            area,
            hojas: vec![HojaVista {
                hoja: 2,
                alto: 1980.0,
                x: 100.0,
                y: -50.0,
                escala: 0.5,
            }],
            pdf: true,
        };
        apuntar(7, d.clone());
        let foto = pindesk_geom::Rect {
            x: 290,
            y: 190,
            ancho: 1020,
            alto: 820,
        };
        let hallado = del_rectangulo(foto).unwrap();
        let e = &encajes(&hallado, foto)[0];
        assert_eq!(e.parte, Some(2));
        // La esquina de la hoja: 10 + 100, 10 - 50 en la foto.
        assert_eq!(e.a_ventana.aplicar(0.0, 0.0), (110.0, -40.0));
        assert_eq!(e.a_ventana.aplicar(1400.0, 0.0).0, 810.0);
        olvidar(7);
        // Caso negativo: cerrado, ya no esta.
        assert!(del_rectangulo(foto).is_none());
    }
}
