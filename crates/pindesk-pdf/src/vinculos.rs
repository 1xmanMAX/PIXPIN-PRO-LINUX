//! **Los vinculos entre zonas, como enlaces internos del PDF** (`EnlacesDelPdf`
//! del iPad y de Android, 2-ene-2027): una anotacion `/Link` sin borde por
//! cada zona que sale, a la hoja y al sitio de la otra. Los enlaces que ya
//! tuvieran las hojas se quedan.

use crate::con_anotaciones::{caja_de, giro_de, lista, nombre, real};
use crate::union::{Archivo, Valor, en, incremental, numero, poner};

/// Una zona en una hoja.
#[derive(Debug, Clone, PartialEq)]
pub struct Zona {
    /// Quien es y a cual lleva (`<par>-a`, `<par>-b`).
    pub nombre: String,
    pub otra: String,
    /// Si lleva a la otra, o solo es la llegada.
    pub sale: bool,
    /// `(x0, y0, x1, y1)` en fracciones de la hoja como se ve, desde arriba a
    /// la izquierda.
    pub caja: [f64; 4],
}

/// La caja de una zona en puntos de la hoja.
fn en_puntos(caja: [f64; 4], giro: i32, z: [f64; 4]) -> [f64; 4] {
    let [x0, y0, x1, y1] = caja;
    let (w, h) = (x1 - x0, y1 - y0);
    let punto = |fx: f64, fy: f64| {
        let (a, b) = (fx.clamp(0.0, 1.0), fy.clamp(0.0, 1.0));
        // En la hoja sin girar, desde su esquina de arriba a la izquierda.
        let (u, v) = match giro {
            90 => (b, 1.0 - a),
            180 => (1.0 - a, 1.0 - b),
            270 => (1.0 - b, a),
            _ => (a, b),
        };
        (x0 + u * w, y1 - v * h)
    };
    let (a, b) = (punto(z[0], z[1]), punto(z[2], z[3]));
    [a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1)]
}

/// **`base` con los enlaces** de las zonas de cada hoja. Un mismo vinculo
/// puede salir en varias hojas (una copiada): lleva a la de su misma hoja o a
/// la primera; si la otra no esta, no hay enlace. `margenes`: lo que se abrio a
/// cada lado de las hojas sin girar (`con_anotaciones`), en anchos de hoja; las
/// cajas van respecto a la hoja sin ellos. `None` si no hay ninguno que
/// poner o el PDF no se deja.
pub fn con_enlaces(base: &[u8], hojas: &[Vec<Zona>], (izq, der): (f64, f64)) -> Option<Vec<u8>> {
    let con_margenes = |giro: i32, c: [f64; 4]| {
        if giro != 0 {
            return c;
        }
        let x = |v: f64| (v + izq) / (1.0 + izq + der);
        [x(c[0]), c[1], x(c[2]), c[3]]
    };
    if hojas.iter().all(|h| !h.iter().any(|z| z.sale)) {
        return None;
    }
    let archivo = Archivo::leer(base)?;
    if archivo.cifrado() {
        return None;
    }
    let paginas = archivo.paginas();
    let geometria: Vec<Option<([f64; 4], i32)>> = paginas
        .iter()
        .map(|&n| {
            let d = archivo.dicc_de(Some(&Valor::Ref(n, 0)))?;
            Some((caja_de(&archivo, &d)?, giro_de(&archivo, &d)))
        })
        .collect();
    let sitio = |h: usize, quien: &str| {
        let z = hojas.get(h)?.iter().find(|z| z.nombre == quien)?;
        let (caja, giro) = (*geometria.get(h)?)?;
        Some((h, caja, en_puntos(caja, giro, con_margenes(giro, z.caja))))
    };
    let mut siguiente = archivo.siguiente_libre();
    let mut nuevos = Vec::new();
    for (i, suyas) in hojas.iter().enumerate().take(paginas.len()) {
        let Some((caja, giro)) = geometria[i] else {
            continue;
        };
        let mut puestos = Vec::new();
        for z in suyas.iter().filter(|z| z.sale) {
            let Some((h, papel, otra)) =
                sitio(i, &z.otra).or_else(|| (0..hojas.len()).find_map(|h| sitio(h, &z.otra)))
            else {
                continue;
            };
            let mut d = Vec::new();
            poner(&mut d, b"Type", nombre(b"Annot"));
            poner(&mut d, b"Subtype", nombre(b"Link"));
            poner(
                &mut d,
                b"Rect",
                lista(&en_puntos(caja, giro, con_margenes(giro, z.caja))),
            );
            poner(&mut d, b"Border", lista(&[0.0, 0.0, 0.0]));
            poner(&mut d, b"F", numero(4));
            // Un poco por encima de la zona, sin salirse de la hoja.
            poner(
                &mut d,
                b"Dest",
                Valor::Lista(vec![
                    Valor::Ref(paginas[h], 0),
                    nombre(b"XYZ"),
                    real(otra[0]),
                    real((otra[3] + 24.0).min(papel[3])),
                    Valor::Nulo,
                ]),
            );
            nuevos.push((siguiente, 0, Valor::Dicc(d)));
            puestos.push(Valor::Ref(siguiente, 0));
            siguiente += 1;
        }
        if puestos.is_empty() {
            continue;
        }
        let mut pagina = archivo.dicc_de(Some(&Valor::Ref(paginas[i], 0)))?;
        let mut anotaciones = match archivo.resolver(en(&pagina, b"Annots")) {
            Some(Valor::Lista(l)) => l,
            _ => Vec::new(),
        };
        anotaciones.extend(puestos);
        poner(&mut pagina, b"Annots", Valor::Lista(anotaciones));
        nuevos.push((paginas[i], 0, Valor::Dicc(pagina)));
    }
    if nuevos.is_empty() {
        return None;
    }
    let salida = incremental(&archivo, base, &nuevos, siguiente);
    // Se vuelve a leer: si no tiene sus hojas, no se entrega.
    (Archivo::leer(&salida)?.paginas().len() == paginas.len()).then_some(salida)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_caja_cae_donde_se_ve_tambien_girada() {
        let hoja = [0.0, 0.0, 600.0, 800.0];
        // Arriba a la izquierda de lo que se ve, un cuarto por un octavo.
        let z = [0.0, 0.0, 0.25, 0.125];
        assert_eq!(en_puntos(hoja, 0, z), [0.0, 700.0, 150.0, 800.0]);
        assert_eq!(en_puntos(hoja, 180, z), [450.0, 0.0, 600.0, 100.0]);
        // Girada a la derecha, lo de arriba a la izquierda es lo de abajo a
        // la izquierda del papel.
        assert_eq!(en_puntos(hoja, 90, z), [0.0, 0.0, 75.0, 200.0]);
        assert_eq!(en_puntos(hoja, 270, z), [525.0, 600.0, 600.0, 800.0]);
    }

    /// Un PDF de dos hojas, con una zona de ida en la primera y su llegada en
    /// la segunda: el enlace se lee con el lector de siempre.
    #[test]
    fn el_enlace_lleva_a_la_otra_hoja_y_solo_sale_el_de_ida() {
        let hoja = || pindesk_motor2d::exportar::Hoja {
            nombre: String::new(),
            caja: (0.0, 0.0, 600.0, 800.0),
            ordenes: Vec::new(),
            marcos: Vec::new(),
            granos: Vec::new(),
            grafitos: Vec::new(),
        };
        let pdf = crate::escribir::de_hojas(&[hoja(), hoja()], None, &|_| None).unwrap();
        let z = |nombre: &str, otra: &str, sale| Zona {
            nombre: nombre.into(),
            otra: otra.into(),
            sale,
            caja: [0.25, 0.5, 0.75, 0.6],
        };
        let hojas = [vec![z("k-a", "k-b", true)], vec![z("k-b", "k-a", false)]];
        let r = con_enlaces(&pdf, &hojas, (0.0, 0.0)).expect("con enlaces");
        let e = crate::enlaces::de_la_hoja(&r, 0);
        assert_eq!(e.len(), 1);
        assert!(
            (e[0].caja[0] - 0.25).abs() < 1e-3 && (e[0].caja[1] - 0.5).abs() < 1e-3,
            "{e:?}"
        );
        let crate::enlaces::Destino::Hoja { hoja, alto } = &e[0].destino else {
            panic!("{e:?}");
        };
        assert!(
            *hoja == 1 && (0.45..0.5).contains(&alto.unwrap()),
            "{alto:?}"
        );
        assert!(crate::enlaces::de_la_hoja(&r, 1).is_empty());
        // Con la otra borrada, o solo la llegada, el PDF se queda como esta.
        assert!(con_enlaces(&pdf, &hojas[..1], (0.0, 0.0)).is_none());
        assert!(con_enlaces(&pdf, &hojas[1..], (0.0, 0.0)).is_none());
    }
}
