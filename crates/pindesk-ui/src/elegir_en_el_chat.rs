//! **Elegir varios mensajes de un tiron, sin pantalla** (27-dic-2026, Android
//! `EleccionConDosDedos`, como en el iPhone). En el movil es con dos dedos; en
//! el PC, pulsando y arrastrando con algo ya elegido (o con Ctrl): lo que
//! queda entre donde se empezo y donde esta el raton entra; volviendo atras,
//! sale; y si el primero ya estaba elegido, el gesto los quita. Cerca de los
//! bordes la conversacion corre sola.

use std::collections::BTreeSet;

/// Lo elegido al ir de `a` a `b` partiendo de lo que habia (`base`).
pub fn resultado(
    base: &BTreeSet<String>,
    orden: &[&str],
    a: &str,
    b: &str,
    quitando: bool,
) -> BTreeSet<String> {
    let mut v = base.clone();
    let sitio = |id: &str| orden.iter().position(|o| *o == id);
    let (Some(i), Some(j)) = (sitio(a), sitio(b)) else {
        return v;
    };
    for id in &orden[i.min(j)..=i.max(j)] {
        if quitando {
            v.remove(*id);
        } else {
            v.insert((*id).to_string());
        }
    }
    v
}

/// Lo que corre la conversacion en un fotograma (en pixeles logicos) con el
/// raton a `y`: nada en medio y mas deprisa cuanto mas cerca del borde.
pub fn corrida(y: f32, arriba: f32, abajo: f32) -> f32 {
    let d = if y < arriba {
        (y - arriba) / 6.0
    } else if y > abajo {
        (y - abajo) / 6.0
    } else {
        0.0
    };
    d.clamp(-14.0, 14.0)
}

/// A cuanto del borde empieza a correr sola.
pub const BORDE_QUE_CORRE: f32 = 60.0;

/// La burbuja a la altura `y` o, si cae entre dos (o en la fecha), la mas
/// cercana. Cada una: donde empieza y donde acaba.
pub fn mas_cercana(filas: impl IntoIterator<Item = (usize, i32, i32)>, y: i32) -> Option<usize> {
    filas
        .into_iter()
        .min_by_key(|(_, arriba, abajo)| (arriba - y).max(y - abajo).max(0))
        .map(|(k, _, _)| k)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const ORDEN: [&str; 5] = ["a", "b", "c", "d", "e"];

    fn de(v: &[&str]) -> BTreeSet<String> {
        v.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn entra_lo_de_en_medio_y_volviendo_atras_sale() {
        let nada = BTreeSet::new();
        assert_eq!(
            resultado(&nada, &ORDEN, "b", "d", false),
            de(&["b", "c", "d"])
        );
        assert_eq!(
            resultado(&nada, &ORDEN, "d", "b", false),
            de(&["b", "c", "d"])
        );
        assert_eq!(resultado(&nada, &ORDEN, "b", "b", false), de(&["b"]));
        assert_eq!(
            resultado(&de(&["a", "e"]), &ORDEN, "d", "d", false),
            de(&["a", "d", "e"]),
            "lo de antes se queda"
        );
        assert_eq!(
            resultado(&de(&["a", "b", "c"]), &ORDEN, "b", "d", true),
            de(&["a"]),
            "si el primero lo estaba, quita"
        );
        assert_eq!(resultado(&de(&["a"]), &ORDEN, "x", "b", false), de(&["a"]));
    }

    #[test]
    fn la_mas_cercana_y_lo_que_corre_en_los_bordes() {
        let filas = [(0, 0, 100), (1, 140, 200)];
        assert_eq!(mas_cercana(filas, 50), Some(0));
        assert_eq!(mas_cercana(filas, 115), Some(0));
        assert_eq!(mas_cercana(filas, 130), Some(1));
        assert_eq!(mas_cercana(filas, 900), Some(1));
        assert_eq!(mas_cercana([], 5), None);
        assert_eq!(corrida(300.0, 100.0, 600.0), 0.0);
        assert_eq!(corrida(70.0, 100.0, 600.0), -5.0);
        assert_eq!(corrida(900.0, 100.0, 600.0), 14.0);
    }
}
