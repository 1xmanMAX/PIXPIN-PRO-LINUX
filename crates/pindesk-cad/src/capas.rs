//! **Encender y apagar capas del plano** (26-dic-2026, Android
//! `planos/CapasALaVista.kt`). El plano que se pinta viene ya fundido, sin
//! decir de que capa es cada raya; con otras capas elegidas se vuelve a leer
//! solo con ellas ([`Eleccion`]), en el origen y con la caja del entero: lo
//! anotado, las cotas, los marcos y la vista no se mueven.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::modelo::{Marco, Modelo};

/// Las capas que se ven y el marco del plano entero.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Eleccion {
    /// Por su nombre, en orden (la huella no depende de como se eligieron).
    pub capas: Vec<String>,
    pub marco: Marco,
}

impl Eleccion {
    pub fn nueva(capas: &HashSet<String>, entero: &Modelo) -> Eleccion {
        let mut capas: Vec<String> = capas.iter().cloned().collect();
        capas.sort();
        Eleccion {
            capas,
            marco: Marco {
                origen: entero.origen,
                caja: entero.caja,
            },
        }
    }
}

/// **La huella de unas capas**, para el nombre en la cache (FNV-1a de 64
/// bits, como la del plano).
pub fn huella(capas: &HashSet<String>) -> String {
    let mut v: Vec<&String> = capas.iter().collect();
    v.sort();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in v.iter().flat_map(|c| c.bytes().chain(std::iter::once(0))) {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Lee el plano solo con esas capas y con las letras del usuario. Bloquea:
/// proceso aparte. El modelo sale con el marco del entero aunque no quede
/// nada encendido.
pub fn convertir(
    entrada: &Path,
    letras: Option<PathBuf>,
    eleccion: &Eleccion,
) -> Result<Modelo, String> {
    crate::letras::con_las_letras(letras, || {
        let doc = crate::leer::leer(entrada)?;
        let nombres: HashSet<String> = eleccion.capas.iter().cloned().collect();
        let (m, _) = crate::convertir::Convertidor::nuevo(&doc)
            .con_solo_capas(&nombres, eleccion.marco)
            .convertir();
        Ok(m)
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use lector_cad::{Capa, Dibujo, Entidad, Forma};

    fn plano() -> Dibujo {
        let mut d = Dibujo::default();
        d.capas.push(Capa::cero());
        for (nombre, encendida) in [("Muros", true), ("Cotas", true), ("Oculta", false)] {
            d.capas.push(Capa {
                nombre: nombre.into(),
                encendida,
                ..Capa::cero()
            });
        }
        let raya = |capa: u32, y: f64| {
            let mut e = Entidad::nueva(Forma::Linea {
                a: [1000.0, y, 0.0],
                b: [1000.0 + 100.0 * f64::from(capa), y, 0.0],
            });
            e.capa = capa;
            e
        };
        d.bloques.push(lector_cad::Bloque {
            nombre: "*Model_Space".into(),
            entidades: vec![raya(1, 0.0), raya(2, 50.0), raya(3, 90.0)],
            ..Default::default()
        });
        d
    }

    #[test]
    fn solo_salen_las_elegidas_y_en_el_sitio_del_entero() {
        let d = plano();
        let (entero, _) = crate::convertir::Convertidor::nuevo(&d).convertir();
        let con = |v: &[&str]| {
            let capas: HashSet<String> = v.iter().map(|s| s.to_string()).collect();
            let e = Eleccion::nueva(&capas, &entero);
            crate::convertir::Convertidor::nuevo(&d)
                .con_solo_capas(&capas, e.marco)
                .convertir()
                .0
        };
        let ys = |m: &Modelo| {
            let mut v: Vec<i64> = m
                .vertices
                .iter()
                .map(|p| (f64::from(p.y) + m.origen[1]).round() as i64)
                .collect();
            v.sort_unstable();
            v.dedup();
            v
        };
        assert_eq!(ys(&entero), [0, 50], "la apagada no sale");
        let muros = con(&["Muros"]);
        assert_eq!(ys(&muros), [0]);
        assert_eq!((muros.origen, muros.caja), (entero.origen, entero.caja));
        // Una apagada en el plano se puede encender.
        assert_eq!(ys(&con(&["Muros", "Oculta"])), [0, 90]);
        // Sin ninguna, nada; pero en su marco.
        let nada = con(&[]);
        assert!(nada.vacio());
        assert_eq!((nada.origen, nada.caja), (entero.origen, entero.caja));
    }

    #[test]
    fn la_huella_no_depende_del_orden_y_si_de_cuales() {
        let de = |v: &[&str]| huella(&v.iter().map(|s| s.to_string()).collect());
        assert_eq!(de(&["a", "b"]), de(&["b", "a"]));
        assert_ne!(de(&["a", "b"]), de(&["ab"]));
        assert_ne!(de(&[]), de(&["a"]));
    }
}
