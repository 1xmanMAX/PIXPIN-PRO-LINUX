//! **Que cambio entre un fotograma y el siguiente**: solo de eso se avisa
//! al lector de pantalla. Sin esto habria que decirle «cambio todo» en cada
//! repintado, y volveria a leer la ventana entera.

use crate::arbol::{Arbol, CLAVE_RAIZ, Elemento};
use crate::{Papel, Vivo};

/// Un aviso para el lector, con la clave del elemento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Aviso {
    /// El foco paso a este.
    Foco(u64),
    /// Cambiaron los hijos de este.
    Hijos(u64),
    Nombre(u64),
    Valor(u64),
    Marcado(u64),
    Elegido(u64),
    Desactivado(u64),
    /// Cambio lo escrito en una caja.
    Texto(u64),
    /// Se movio la rayita o lo elegido de una caja.
    Rayita(u64),
    /// Una region viva dice algo nuevo.
    Vivo(u64),
}

/// Con mas cambios que estos de golpe (otro chat, otra seccion) se dice
/// «cambio la ventana» y ya.
const TOPE: usize = 40;

/// Lo que cambio de `antes` a `ahora`. `con_foco`: si la ventana tiene el
/// teclado (sin el, el foco no se anuncia).
pub fn entre(antes: &Arbol, ahora: &Arbol, con_foco: bool) -> Vec<Aviso> {
    let mut v = Vec::new();
    let mut hijos: Vec<u64> = Vec::new();
    for e in ahora.elementos() {
        let viejo = antes.de(e.clave);
        if e.vivo != Vivo::No
            && !e.nombre.is_empty()
            && viejo.is_none_or(|o| o.nombre != e.nombre || o.vivo == Vivo::No)
        {
            v.push(Aviso::Vivo(e.clave));
        }
        let Some(o) = viejo else {
            continue;
        };
        if claves(antes, o) != claves(ahora, e) {
            hijos.push(e.clave);
        }
        de_uno(o, e, &mut v);
    }
    if hijos.len() > 4 || v.len() > TOPE {
        hijos = vec![CLAVE_RAIZ];
        v.retain(|a| matches!(a, Aviso::Vivo(_)));
    }
    v.extend(hijos.into_iter().map(Aviso::Hijos));
    // El foco, lo ultimo: cuando ya se sabe lo demas.
    if con_foco
        && let Some(f) = ahora.foco()
        && antes.foco().map(|o| o.clave) != Some(f.clave)
    {
        v.push(Aviso::Foco(f.clave));
    }
    v
}

fn claves<'a>(a: &'a Arbol, e: &'a Elemento) -> Vec<u64> {
    e.hijos.iter().map(|h| a.elementos()[*h].clave).collect()
}

fn de_uno(o: &Elemento, e: &Elemento, v: &mut Vec<Aviso>) {
    let k = e.clave;
    if o.nombre != e.nombre && e.vivo == Vivo::No && e.papel != Papel::Texto {
        v.push(Aviso::Nombre(k));
    }
    if o.valor != e.valor {
        v.push(Aviso::Valor(k));
    }
    if o.marcado != e.marcado {
        v.push(Aviso::Marcado(k));
    }
    if o.elegido != e.elegido {
        v.push(Aviso::Elegido(k));
    }
    if o.desactivado != e.desactivado {
        v.push(Aviso::Desactivado(k));
    }
    if let (Some(a), Some(b)) = (&o.escrito, &e.escrito) {
        if a.texto != b.texto {
            v.push(Aviso::Texto(k));
        }
        if (a.cursor, a.elegido) != (b.cursor, b.elegido) {
            v.push(Aviso::Rayita(k));
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::apunte::{Apunte, Zona};
    use crate::arbol::{Contexto, montar};
    use crate::{Caja, clave};

    fn a(zonas: Vec<Zona>) -> Arbol {
        let v: Vec<Apunte> = zonas
            .into_iter()
            .map(|z| Apunte::Zona(Box::new(z)))
            .collect();
        montar(&[&v], &Contexto::default())
    }

    fn z(papel: Papel, y: f32, k: &str) -> Zona {
        Zona::nueva(papel, Caja::nueva(0.0, y, 100.0, 20.0))
            .clave(k)
            .nombre(k)
    }

    #[test]
    fn repintar_lo_mismo_o_moverlo_no_avisa_de_nada() {
        let uno = a(vec![z(Papel::Boton, 0.0, "a"), z(Papel::Boton, 30.0, "b")]);
        let dos = a(vec![z(Papel::Boton, 5.0, "a"), z(Papel::Boton, 35.0, "b")]);
        assert_eq!(entre(&uno, &uno, true), []);
        assert_eq!(entre(&uno, &dos, true), []);
    }

    #[test]
    fn cada_cambio_avisa_de_lo_suyo() {
        let uno = a(vec![
            z(Papel::Casilla, 0.0, "a").marcado(false),
            z(Papel::Cuadro, 30.0, "b").escrito("hol", 3, (3, 3)),
        ]);
        let dos = a(vec![
            z(Papel::Casilla, 0.0, "a").marcado(true),
            z(Papel::Cuadro, 30.0, "b")
                .escrito("hola", 4, (4, 4))
                .foco(true),
            z(Papel::Boton, 60.0, "c"),
        ]);
        assert_eq!(
            entre(&uno, &dos, true),
            [
                Aviso::Marcado(clave("a")),
                Aviso::Texto(clave("b")),
                Aviso::Rayita(clave("b")),
                Aviso::Hijos(CLAVE_RAIZ),
                Aviso::Foco(clave("b")),
            ]
        );
        // Sin el teclado en la ventana, el foco no se anuncia.
        assert!(!entre(&uno, &dos, false).contains(&Aviso::Foco(clave("b"))));
    }

    #[test]
    fn una_region_viva_avisa_al_salir_y_al_cambiar_y_no_al_repintarse() {
        let aviso = |t: &str| {
            a(vec![
                Zona::nueva(Papel::Aviso, Caja::nueva(0.0, 0.0, 100.0, 20.0))
                    .clave("aviso")
                    .nombre(t)
                    .vivo(Vivo::Cortes),
            ])
        };
        let nada = a(vec![]);
        assert!(entre(&nada, &aviso("Copiado"), true).contains(&Aviso::Vivo(clave("aviso"))));
        assert_eq!(entre(&aviso("Copiado"), &aviso("Copiado"), true), []);
        assert_eq!(
            entre(&aviso("Copiado"), &aviso("Pegado"), true),
            [Aviso::Vivo(clave("aviso"))]
        );
    }

    #[test]
    fn cambiar_de_pantalla_se_dice_una_vez() {
        let v = |t: &str| {
            a((0..200)
                .map(|i| z(Papel::Boton, i as f32 * 30.0, &i.to_string()).nombre(format!("{t}{i}")))
                .collect())
        };
        assert_eq!(entre(&v("a"), &v("b"), true), [Aviso::Hijos(CLAVE_RAIZ)]);
    }
}
