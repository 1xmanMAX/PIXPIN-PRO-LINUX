//! **Buscar en un chat, sin pantalla** (27-dic-2026, Android
//! `BuscarEnElChat.kt`, como en el iPhone): la conversacion se queda entera y
//! se salta de un resultado a otro; «Ver en lista» deja solo los que casan.
//!
//! Los hallados van en el orden del chat: el ultimo es el mas nuevo, que es
//! por el que se empieza y al que se llama «1».

use pindesk_geom::Rect;

/// Al resultado de al lado (`paso` +1, el siguiente, mas nuevo); en los
/// extremos da la vuelta.
pub fn mover(actual: usize, paso: i32, cuantos: usize) -> usize {
    if cuantos == 0 {
        return 0;
    }
    (actual as i64 + i64::from(paso)).rem_euclid(cuantos as i64) as usize
}

/// «3 de 12»: el 1 es el mas nuevo.
pub fn posicion(actual: usize, cuantos: usize) -> usize {
    cuantos.saturating_sub(actual)
}

/// El primer mensaje de ese dia o, si no hubo, el siguiente; si no hay ninguno
/// despues, el ultimo. `cuando`, de menor a mayor.
pub fn del_dia(cuando: &[i64], desde: i64) -> Option<usize> {
    if cuando.is_empty() {
        return None;
    }
    Some(
        cuando
            .iter()
            .position(|c| *c >= desde)
            .unwrap_or(cuando.len() - 1),
    )
}

/// **Por cual se va al cambiar los hallados** (al escribir, al llegar algo):
/// el mismo de antes si sigue casando y no se cambio lo buscado; si no, el mas
/// nuevo.
pub fn por_cual(hallados: &[&str], antes: Option<&str>, misma_busqueda: bool) -> usize {
    antes
        .filter(|_| misma_busqueda)
        .and_then(|id| hallados.iter().position(|h| *h == id))
        .unwrap_or(hallados.len().saturating_sub(1))
}

/// Las etiquetas puestas, con cuantas hay de cada una, en el orden de siempre
/// ([`crate::chat::emojis_usados`]).
pub fn etiquetas<'a>(puestas: impl IntoIterator<Item = &'a str>) -> Vec<(String, usize)> {
    let todas: Vec<&str> = puestas.into_iter().collect();
    crate::chat::emojis_usados(todas.iter().copied())
        .into_iter()
        .map(|e| {
            let n = todas.iter().filter(|p| p.trim() == e).count();
            (e, n)
        })
        .collect()
}

/// Lo que se pulsa del pie de buscar, en el sitio de la caja de escribir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pie {
    /// La pastilla del dia, con cuantos hay.
    pub dia: Rect,
    /// Las dos flechas, si hay mas de uno y no se ve en lista.
    pub anterior: Option<Rect>,
    pub siguiente: Option<Rect>,
    /// «Ver en lista» o «Ver en el chat», si hay alguno.
    pub lista: Option<Rect>,
}

/// Lo alto de las pastillas del pie y el aire entre ellas (logicos).
pub const PIE_ALTO: u32 = 40;
const PIE_AIRE: u32 = 8;

/// **Reparte el pie en `sitio`**. `ancho_dia` y `ancho_lista`: lo que piden
/// sus rotulos, ya con su relleno. Lo que cuenta cede sitio antes que los
/// botones.
pub fn pie(
    sitio: Rect,
    ancho_dia: u32,
    ancho_lista: Option<u32>,
    flechas: bool,
    escala: u32,
) -> Pie {
    let e = |v: u32| v * escala / 100;
    let alto = e(PIE_ALTO).min(sitio.alto);
    let y = sitio.y + (sitio.alto as i32 - alto as i32) / 2;
    let aire = e(PIE_AIRE) as i32;
    let mut x = sitio.derecha();
    let mut pedir = |ancho: u32| {
        let ancho = ancho.min((x - sitio.x).max(0) as u32);
        x -= ancho as i32;
        let r = Rect { x, y, ancho, alto };
        x -= aire;
        r
    };
    let lista = ancho_lista.map(&mut pedir);
    let par = flechas.then(|| pedir(2 * alto));
    let dia = Rect {
        x: sitio.x,
        y,
        ancho: ancho_dia.min((x - sitio.x).max(0) as u32),
        alto,
    };
    Pie {
        dia,
        anterior: par.map(|r| Rect {
            ancho: r.ancho / 2,
            ..r
        }),
        siguiente: par.map(|r| Rect {
            x: r.x + (r.ancho / 2) as i32,
            ancho: r.ancho - r.ancho / 2,
            ..r
        }),
        lista,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn de_un_resultado_a_otro_dando_la_vuelta_y_el_1_es_el_mas_nuevo() {
        assert_eq!(posicion(11, 12), 1, "se empieza por el mas nuevo");
        assert_eq!(mover(11, -1, 12), 10);
        assert_eq!(mover(11, 1, 12), 0);
        assert_eq!(mover(0, -1, 12), 11);
        assert_eq!(mover(5, 1, 0), 0);
    }

    #[test]
    fn ir_a_un_dia_o_al_siguiente_con_algo() {
        let v = [100, 200, 300];
        assert_eq!(del_dia(&v, 150), Some(1));
        assert_eq!(del_dia(&v, 999), Some(2), "despues de todo, el ultimo");
        assert_eq!(del_dia(&[], 0), None);
    }

    #[test]
    fn al_escribir_se_empieza_por_el_mas_nuevo_y_al_sincronizar_se_sigue_en_el_mismo() {
        assert_eq!(por_cual(&["a", "b", "c"], Some("a"), false), 2);
        assert_eq!(por_cual(&["a", "b", "c", "d"], Some("b"), true), 1);
        assert_eq!(por_cual(&["a", "c"], Some("b"), true), 1);
        assert_eq!(por_cual(&[], None, false), 0);
    }

    #[test]
    fn las_etiquetas_con_cuantas_hay_de_cada_una() {
        let v = etiquetas(["🔥", "⭐", "⭐"]);
        assert_eq!(v.iter().find(|(e, _)| e == "⭐").unwrap().1, 2);
        assert_eq!(v.iter().find(|(e, _)| e == "🔥").unwrap().1, 1);
        assert_eq!(v.len(), 2);
    }

    #[test]
    fn en_el_pie_lo_que_cuenta_cede_sitio_antes_que_los_botones() {
        let sitio = Rect {
            x: 10,
            y: 100,
            ancho: 600,
            alto: 48,
        };
        let p = pie(sitio, 150, Some(120), true, 100);
        assert_eq!(p.dia.ancho, 150);
        assert_eq!(p.lista.unwrap().derecha(), sitio.derecha());
        assert!(p.siguiente.unwrap().derecha() < p.lista.unwrap().x);
        assert_eq!(p.anterior.unwrap().derecha(), p.siguiente.unwrap().x);
        let estrecho = pie(
            Rect {
                ancho: 260,
                ..sitio
            },
            150,
            Some(120),
            true,
            100,
        );
        assert!(estrecho.dia.ancho < 150);
        assert!(estrecho.dia.derecha() < estrecho.anterior.unwrap().x);
        assert_eq!(estrecho.lista.unwrap().ancho, 120);
        // Sin resultados, solo el dia.
        let solo = pie(sitio, 150, None, false, 100);
        assert_eq!((solo.lista, solo.anterior), (None, None));
    }
}
