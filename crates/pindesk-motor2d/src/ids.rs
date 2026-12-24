//! **El `id` de lo que nace aqui**: 21 letras al azar, como los de Android
//! (`randomId` de `Rand.kt`) y los de los croquis.
//!
//! Hasta dic-2026 lo nacido en el PC se llamaba `pc<n>`, contando desde lo
//! ultimo que habia en el lienzo: dos PC que dibujaban a la vez daban el mismo
//! a dos figuras distintas, y al sincronizar la fusion las tomaba por una.
//! Los `pc<n>` de los ficheros se quedan como estan, con todo lo que los
//! nombra (rotulos, flechas atadas, clavos).

use std::collections::HashMap;

use crate::elemento::Elemento;

/// El alfabeto de Android (el de `nanoid`): 64 letras.
const LETRAS: &[u8; 64] = b"useandom-26T198340PX75pxJACKVERYMINDBUSHWOLF_GQZbfghjklqvwyzrict";

/// Un `id` que nadie mas va a dar.
pub fn al_azar() -> String {
    use std::hash::{BuildHasher, Hasher, RandomState};
    use std::sync::atomic::{AtomicU64, Ordering};
    static CUENTA: AtomicU64 = AtomicU64::new(0);
    // Las claves de `RandomState` son 128 bits al azar del sistema por hilo;
    // la cuenta y la hora, por si dos procesos salieran de la misma copia.
    let azar = RandomState::new();
    let hora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    let mut letras = String::with_capacity(21);
    for trozo in 0..3u64 {
        let mut h = azar.build_hasher();
        h.write_u64(trozo);
        h.write_u64(CUENTA.fetch_add(1, Ordering::Relaxed));
        h.write_u64(hora);
        h.write_u32(std::process::id());
        let mut n = h.finish();
        for _ in 0..7 {
            letras.push(LETRAS[(n & 63) as usize] as char);
            n >>= 6;
        }
    }
    letras
}

/// **Copias de otros elementos, con ids suyos**: a cada una otro, y lo que se
/// nombra entre ellas (la caja del rotulo, las puntas de la flecha) sigue a
/// las copias. Lo atado a algo que no se copio se suelta: era del original.
pub fn estrenar(copias: &mut [Elemento]) {
    let nuevos: HashMap<String, String> = copias
        .iter_mut()
        .map(|e| {
            let de = crate::enlace::id_de_texto_de(e);
            let a = al_azar();
            e.extras.id_de_fichero = Some(a.clone());
            (de, a)
        })
        .collect();
    seguir(copias, &nuevos);
}

/// Pasa lo que las copias se nombran entre si a sus ids nuevos y suelta lo
/// demas.
pub(crate) fn seguir(copias: &mut [Elemento], nuevos: &HashMap<String, String>) {
    for e in copias {
        let x = &mut e.extras;
        x.contenedor = x.contenedor.take().and_then(|c| nuevos.get(&c).cloned());
        for b in [&mut x.enganche_inicio, &mut x.enganche_fin] {
            *b = b.take().and_then(|mut b| {
                b.elemento = nuevos.get(&b.elemento)?.clone();
                Some(b)
            });
        }
        x.atados.retain_mut(|a| match nuevos.get(&a.id) {
            Some(n) => {
                a.id.clone_from(n);
                true
            }
            None => false,
        });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn son_como_los_de_android_y_no_se_repiten() {
        let v: std::collections::HashSet<String> = (0..20_000).map(|_| al_azar()).collect();
        assert_eq!(v.len(), 20_000);
        for id in &v {
            assert_eq!(id.len(), 21);
            assert!(id.bytes().all(|b| LETRAS.contains(&b)));
        }
        // Y salen todas las letras del alfabeto.
        let letras: std::collections::HashSet<u8> = v.iter().flat_map(|i| i.bytes()).collect();
        let del_alfabeto: std::collections::HashSet<u8> = LETRAS.iter().copied().collect();
        assert_eq!(letras, del_alfabeto);
    }
}
