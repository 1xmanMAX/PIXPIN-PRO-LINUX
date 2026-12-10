//! La version, en los formatos que pide Windows. build.rs lo incluye con
//! `#[path]` (el recurso `VERSIONINFO`), asi que solo usa `std`.

#![allow(dead_code)]

/// `0.23.0` → `[0, 23, 0, 0]`: los cuatro numeros de `FILEVERSION`. Lo de
/// despues de `-` o `+` no cuenta; lo que falta es 0 y lo que sobra (un
/// quinto numero) se ignora. `None` si no empieza por un numero.
pub fn cuatro_numeros(version: &str) -> Option<[u16; 4]> {
    let v = version.trim().trim_start_matches('v');
    let v = v.split(['-', '+']).next()?;
    let mut n = [0u16; 4];
    let mut alguno = false;
    for (i, parte) in v.split('.').enumerate() {
        let x: u16 = parte.parse().ok()?;
        if i < 4 {
            n[i] = x;
        }
        alguno = true;
    }
    alguno.then_some(n)
}

/// `VersionMajor` y `VersionMinor` de «Aplicaciones instaladas».
pub fn mayor_y_menor(version: &str) -> (u32, u32) {
    let n = cuatro_numeros(version).unwrap_or_default();
    (u32::from(n[0]), u32::from(n[1]))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_la_version_del_workspace() {
        assert_eq!(cuatro_numeros("0.23.0"), Some([0, 23, 0, 0]));
        assert_eq!(cuatro_numeros("v1.2"), Some([1, 2, 0, 0]));
        assert_eq!(cuatro_numeros("0.23.0-restringida"), Some([0, 23, 0, 0]));
        assert_eq!(cuatro_numeros("1.2.3.4.5"), Some([1, 2, 3, 4]));
        assert_eq!(cuatro_numeros("raro"), None);
        assert_eq!(cuatro_numeros("1..2"), None);
        assert_eq!(cuatro_numeros("70000.0"), None);
        assert_eq!(mayor_y_menor("0.23.0"), (0, 23));
        assert_eq!(mayor_y_menor("raro"), (0, 0));
        // La de este instalador se entiende.
        assert!(cuatro_numeros(env!("CARGO_PKG_VERSION")).is_some());
    }
}
