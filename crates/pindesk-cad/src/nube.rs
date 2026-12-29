//! **Las nubes de puntos** (28-dic-2026, como en el iPhone): lo que sale de
//! un escaner laser, de un dron o del LiDAR de un movil (LAS, LAZ, E57, PLY,
//! PCD, XYZ, PTS, PTX, splats). Las lee `lector-nubes` y se ven en el visor
//! de modelos ([`crate::ventana3d`]): la camara, medir, la caja de seccion,
//! los marcadores y los marcos son los suyos.
//!
//! Los puntos vienen barajados: pintar los primeros es ver la nube entera
//! con menos detalle; asi se mueve suelta y al parar se completa. Aqui, las
//! cuentas (sin Windows); pintarlas, en `gpu_nube`.

use std::path::Path;
use std::sync::Arc;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::calidad::Gama;
use crate::modelo3d::Modelo3d;

/// Los puntos leidos, compartidos entre la tarjeta y lo que se toca.
#[derive(Clone)]
pub struct NubeDePuntos(pub Arc<lector_nubes::Nube>);

impl std::fmt::Debug for NubeDePuntos {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "NubeDePuntos({})", self.0.puntos.len())
    }
}

impl PartialEq for NubeDePuntos {
    fn eq(&self, otra: &Self) -> bool {
        Arc::ptr_eq(&self.0, &otra.0)
    }
}

/// Con que se colorea. Los numeros son los del iPhone (viajan en los
/// marcadores).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorDeNube {
    Foto,
    Altura,
    Intensidad,
    Clase,
}

impl ColorDeNube {
    pub const TODOS: [ColorDeNube; 4] = [
        ColorDeNube::Foto,
        ColorDeNube::Altura,
        ColorDeNube::Intensidad,
        ColorDeNube::Clase,
    ];

    /// Los que da esta nube; el primero, con el que se abre.
    pub fn de(n: &lector_nubes::Nube) -> Vec<ColorDeNube> {
        Self::TODOS
            .into_iter()
            .filter(|c| match c {
                ColorDeNube::Foto => n.con_color,
                ColorDeNube::Altura => true,
                ColorDeNube::Intensidad => n.con_intensidad,
                ColorDeNube::Clase => n.con_clases,
            })
            .collect()
    }
}

/// Los tamanos del menu (1, el que junta los puntos).
pub const TAMANOS: [f64; 4] = [0.6, 1.0, 1.7, 2.8];

/// Como se ve la nube.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aspecto {
    pub color: ColorDeNube,
    pub tamano: f64,
    /// Oscurecer los que quedan detras de sus vecinos: sin luces ni caras,
    /// es lo que deja ver la forma.
    pub relieve: bool,
}

impl Default for Aspecto {
    fn default() -> Self {
        Aspecto {
            color: ColorDeNube::Altura,
            tamano: 1.0,
            relieve: true,
        }
    }
}

/// Lo de la nube en un marcador, con las claves del iPhone: `desde` y
/// `hasta`, entre que alturas se ve (de 0 a 1).
///
/// En una nube el `objetivo` del marcador va **respecto a su origen**, como
/// lo escriben el iPhone y Android. Ese origen es el medio de los puntos que
/// caben en cada aparato y puede no ser el mismo en otro: `origen` dice cual
/// era (el iPhone no lo pone; entonces, el de aqui).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EstadoDeNube {
    #[serde(default)]
    pub color: i64,
    #[serde(default = "uno")]
    pub tamano: f64,
    #[serde(default)]
    pub desde: f64,
    #[serde(default = "uno")]
    pub hasta: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origen: Option<[f64; 3]>,
}

fn uno() -> f64 {
    1.0
}

impl EstadoDeNube {
    /// Lo de ahora; `caja` y `seccion`, respecto al mismo origen.
    pub fn de(
        a: &Aspecto,
        origen: [f64; 3],
        caja: [f32; 6],
        seccion: Option<[f32; 6]>,
    ) -> EstadoDeNube {
        let alto = (caja[5] - caja[2]).max(1e-6);
        let k = |z: f32| f64::from(((z - caja[2]) / alto).clamp(0.0, 1.0));
        EstadoDeNube {
            color: a.color as i64,
            tamano: a.tamano,
            desde: seccion.map_or(0.0, |s| k(s[2])),
            hasta: seccion.map_or(1.0, |s| k(s[5])),
            origen: Some(origen),
        }
    }

    /// Pone en `a` lo guardado que esta nube pueda dar.
    pub fn poner(&self, a: &mut Aspecto, n: &lector_nubes::Nube) {
        if let Some(c) = ColorDeNube::de(n)
            .into_iter()
            .find(|c| *c as i64 == self.color)
        {
            a.color = c;
        }
        if self.tamano.is_finite() {
            a.tamano = self.tamano.clamp(0.4, 4.0);
        }
    }

    /// El corte por alturas de un marcador del iPhone (que no lleva caja de
    /// seccion), como caja; `None` si se veia entera.
    pub fn seccion(&self, caja: [f32; 6]) -> Option<[f32; 6]> {
        if self.desde <= 0.001 && self.hasta >= 0.999 {
            return None;
        }
        let desde = self.desde.clamp(0.0, 0.99);
        let hasta = self.hasta.clamp(desde + 0.01, 1.0);
        let mut c = holgada(caja);
        let z = |k: f64| caja[2] + (caja[5] - caja[2]) * k as f32;
        if desde > 0.001 {
            c[2] = z(desde);
        }
        if hasta < 0.999 {
            c[5] = z(hasta);
        }
        Some(c)
    }

    /// Si dos cortan a la misma altura.
    pub fn mismo_corte(&self, otra: &EstadoDeNube) -> bool {
        (self.desde - otra.desde).abs() < 5e-3 && (self.hasta - otra.hasta).abs() < 5e-3
    }
}

/// La caja con algo de aire: que no corte los puntos del borde.
fn holgada(c: [f32; 6]) -> [f32; 6] {
    let aire = ((c[3] - c[0]).max(c[4] - c[1]).max(c[5] - c[2]) * 0.02).max(1e-3);
    [
        c[0] - aire,
        c[1] - aire,
        c[2] - aire,
        c[3] + aire,
        c[4] + aire,
        c[5] + aire,
    ]
}

/// Si `ruta` se abre como nube de puntos. Un `.ply`, siempre (de una malla se
/// ven sus vertices); un texto, solo si es un escaneo y no un levantamiento.
pub fn es_nube(ruta: &Path) -> bool {
    lector_nubes::es_nube(ruta) || (se_abre(&extension(ruta)) && extension(ruta) == "ply")
}

/// Por la extension: las que solo pueden ser una nube.
pub fn se_abre(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "las" | "laz" | "e57" | "ply" | "pcd" | "ptx" | "splat" | "spz"
    )
}

fn extension(ruta: &Path) -> String {
    ruta.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// Cuantos puntos se leen como mucho (16 bytes en la tarjeta y otros tantos
/// en la memoria por cada uno).
pub fn tope(g: Gama) -> usize {
    match g {
        Gama::Baja => 3_000_000,
        Gama::Media => 8_000_000,
        Gama::Alta => 14_000_000,
    }
}

/// Cuantos de `total` se pintan mientras se mueve: menos con cada nivel de
/// los que pide lo medido.
pub fn en_marcha(total: u32, nivel: usize, g: Gama) -> u32 {
    let base: u32 = match g {
        Gama::Baja => 1_000_000,
        Gama::Media => 2_500_000,
        Gama::Alta => 6_000_000,
    };
    total.min((base >> nivel.min(6)).max(60_000))
}

/// **Lee la nube** como un modelo del visor. Bloquea y usa todos los nucleos.
pub fn leer(ruta: &Path, tope: usize) -> Result<Modelo3d, String> {
    // Un fichero roto no se lleva a nadie por delante.
    let n = std::panic::catch_unwind(|| lector_nubes::leer(ruta, tope))
        .map_err(|_| "el fichero esta dañado".to_string())??;
    Ok(modelo(n))
}

pub fn modelo(n: lector_nubes::Nube) -> Modelo3d {
    Modelo3d {
        origen: n.origen,
        caja: n.caja,
        metros: 1.0,
        nube: Some(NubeDePuntos(Arc::new(n))),
        ..Default::default()
    }
}

/// Lo que separa dos puntos vecinos, mas o menos: van por superficies, asi
/// que se reparten las caras de la caja.
pub fn espacio(c: [f32; 6], n: usize) -> f32 {
    let (x, y, z) = (c[3] - c[0], c[4] - c[1], c[5] - c[2]);
    let area = (x * y + (x * z + y * z) * 0.5).max(1e-9);
    (area / n.max(1) as f32).sqrt()
}

/// Un numero de puntos legible: «830 000», «12.4 M».
pub fn cuenta(n: u64) -> String {
    if n >= 1_000_000 {
        return format!("{:.1} M", n as f64 / 1e6);
    }
    let t = n.to_string();
    let mut s = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i) % 3 == 0 {
            s.push('\u{a0}');
        }
        s.push(c);
    }
    s
}

/// **El punto que se toca**: de los que caen a menos de `cerca` pixeles de
/// `(x, y)`, el de delante (y no el de detras que se ve por un hueco).
/// `mvp`, por filas (`p * M`), como [`crate::orbita::Orbita::matriz`].
pub fn elegir(
    puntos: &[[f32; 3]],
    mvp: &[[f32; 4]; 4],
    seccion: Option<[f32; 6]>,
    (x, y): (f64, f64),
    (ancho, alto): (u32, u32),
    cerca: f64,
) -> Option<[f32; 3]> {
    let (w, h) = (f64::from(ancho), f64::from(alto));
    puntos
        .par_iter()
        .filter_map(|p| {
            if seccion.is_some_and(|s| (0..3).any(|k| p[k] < s[k] || p[k] > s[k + 3])) {
                return None;
            }
            let c = |j: usize| p[0] * mvp[0][j] + p[1] * mvp[1][j] + p[2] * mvp[2][j] + mvp[3][j];
            let lejos = c(3);
            if lejos <= 0.0 || c(2) < 0.0 {
                return None;
            }
            let dx = (f64::from(c(0) / lejos) + 1.0) * 0.5 * w - x;
            let dy = (1.0 - f64::from(c(1) / lejos)) * 0.5 * h - y;
            let d = dx.hypot(dy);
            // Los de al lado pagan algo: que gane el de debajo del raton.
            (d <= cerca).then(|| (f64::from(lejos) * (1.0 + d / cerca * 0.05), *p))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|x| x.1)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::orbita::Orbita;

    /// Una pared de puntos (x, z) en y = 0 y otra detras, en y = 5.
    fn paredes() -> Modelo3d {
        let mut t = String::new();
        for y in [0, 5] {
            for i in 0..40 {
                for j in 0..40 {
                    t.push_str(&format!(
                        "{} {} {} {} 20 30\n",
                        500_000.0 + f64::from(i) * 0.25,
                        8_000_000 + y,
                        100.0 + f64::from(j) * 0.25,
                        i * 6
                    ));
                }
            }
        }
        modelo(lector_nubes::leer_bytes(t.as_bytes(), "xyz", 100_000).unwrap())
    }

    #[test]
    fn se_toca_el_punto_de_delante_y_no_lo_cortado() {
        let m = paredes();
        let n = &m.nube.as_ref().unwrap().0;
        assert_eq!((n.total, n.puntos.len(), n.con_color), (3200, 3200, true));
        assert!(!m.vacio());
        let mut o = Orbita::encuadrar(m.caja, 800, 600);
        // De frente, desde las y negativas.
        o.rumbo = -std::f64::consts::FRAC_PI_2;
        o.altura = 0.0;
        let mvp = o.matriz(800, 600, 10.0);
        let toca = |s| elegir(&n.puntos, &mvp, s, (400.0, 300.0), (800, 600), 30.0);
        let p = toca(None).expect("hay un punto en el centro");
        assert!((f64::from(p[1]) + m.origen[1] - 8_000_000.0).abs() < 0.01);
        // Cortando la pared de delante, el de la de detras.
        let mut s = holgada(m.caja);
        s[1] = (8_000_002.0 - m.origen[1]) as f32;
        let p = toca(Some(s)).expect("se ve la de detras");
        assert!((f64::from(p[1]) + m.origen[1] - 8_000_005.0).abs() < 0.01);
        // En una esquina no hay nada.
        assert_eq!(
            elegir(&n.puntos, &mvp, None, (2.0, 2.0), (800, 600), 5.0),
            None
        );
    }

    #[test]
    fn el_corte_del_iphone_es_una_caja_y_vuelve_igual() {
        let caja = [0.0, 0.0, 10.0, 4.0, 4.0, 20.0];
        let e: EstadoDeNube =
            serde_json::from_str(r#"{"color":2,"tamano":9,"desde":0.25,"hasta":1}"#).unwrap();
        let s = e.seccion(caja).unwrap();
        assert!((s[2] - 12.5).abs() < 1e-4 && s[5] > 20.0 && s[0] < 0.0);
        let mut a = Aspecto::default();
        // Sin intensidad en la nube, el color no cambia; el tamano, dentro.
        e.poner(&mut a, &paredes().nube.unwrap().0);
        assert_eq!((a.color, a.tamano), (ColorDeNube::Altura, 4.0));
        assert!(EstadoDeNube::de(&a, [0.0; 3], caja, Some(s)).mismo_corte(&e));
        assert!(!EstadoDeNube::de(&a, [0.0; 3], caja, None).mismo_corte(&e));
        assert_eq!(
            EstadoDeNube::de(&a, [0.0; 3], caja, None).seccion(caja),
            None
        );
    }

    #[test]
    fn moviendo_se_pintan_menos_y_las_cuentas_se_leen() {
        assert_eq!(en_marcha(500, 3, Gama::Baja), 500);
        assert_eq!(en_marcha(9_000_000, 0, Gama::Media), 2_500_000);
        assert!(en_marcha(9_000_000, 2, Gama::Media) < 1_000_000);
        assert!(en_marcha(9_000_000, 99, Gama::Baja) >= 60_000);
        assert_eq!(cuenta(999), "999");
        assert_eq!(cuenta(830_000), "830\u{a0}000");
        assert_eq!(cuenta(12_440_000), "12.4 M");
    }

    #[test]
    fn un_escaneo_es_una_nube_y_un_levantamiento_no() {
        let d = std::env::temp_dir().join(format!("pindesk-nubes-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let puntos = d.join("replanteo.txt");
        std::fs::write(
            &puntos,
            "1,8000000.10,500000.20,100.5,BM\n2,8000010.10,500010.20,101.5,ARBOL\n",
        )
        .unwrap();
        assert!(!es_nube(&puntos));
        assert!(es_nube(Path::new("obra.LAZ")) && es_nube(Path::new("a.ply")));
        assert!(!es_nube(Path::new("plano.dwg")));
        assert!(leer(&puntos.with_extension("las"), 10).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
