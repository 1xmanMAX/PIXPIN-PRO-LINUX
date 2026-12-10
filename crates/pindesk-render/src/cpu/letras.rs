//! **Las letras fuera de Windows**: los mismos nombres que `letras.rs`.
//!
//! En Windows las familias propias (Excalifont, Nunito, Caveat...) van
//! dentro del binario en woff2 y DirectWrite las desempaqueta. Aqui, de
//! momento, se piden por su nombre a fontconfig: si estan instaladas (el
//! paquete las puede llevar a `/usr/share/fonts`) se usan, y si no, la
//! sans-serif del sistema, que es la misma reserva que usa Windows cuando
//! no puede montar las suyas.

/// Las familias que trae la aplicacion, por el nombre con que se piden.
pub const FAMILIAS_PROPIAS: [&str; 9] = [
    "Excalifont",
    "Nunito",
    "Lilita One",
    "Comic Shanns",
    "Work Sans",
    "Fraunces",
    "Caveat",
    "Noto Serif",
    "Roboto",
];

/// La letra de reserva, por el nombre de Windows (aqui es la sans-serif).
pub const LETRA_DEL_SISTEMA: &str = "Segoe UI";

/// Con que se escribe un texto: familia, marcas e interlineado fijo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Letra<'a> {
    pub familia: &'a str,
    pub negrita: bool,
    pub cursiva: bool,
    /// `None`: el de la propia fuente. `Some(k)`: renglones a `tam * k`.
    pub interlineado: Option<f32>,
}

impl<'a> Letra<'a> {
    /// Una familia sin marcas ni interlineado fijo.
    pub fn de(familia: &'a str) -> Self {
        Letra {
            familia,
            negrita: false,
            cursiva: false,
            interlineado: None,
        }
    }
}

/// Si `familia` es de las que trae la aplicacion (sin distinguir mayusculas).
pub fn es_propia(familia: &str) -> bool {
    FAMILIAS_PROPIAS
        .iter()
        .any(|f| f.eq_ignore_ascii_case(familia.trim()))
}

/// Si las letras propias estan montadas. Fuera de Windows aun no se
/// desempaqueta el woff2: se usan las instaladas o la reserva.
pub fn disponibles() -> bool {
    false
}

/// Los nombres de las familias propias cargadas (ninguna, ver arriba).
pub fn nombres_cargados() -> Vec<String> {
    Vec::new()
}

/// A partir de este ancho la disposicion no parte renglones.
pub const SIN_PARTIR: f32 = 1.0e6;

/// Lo que ocupa un texto escrito con `letra`, sin fotograma. Los renglones
/// vacios cuentan como un espacio, como en Windows. `None` si no hay
/// ninguna letra en el sistema.
pub fn medir(texto: &str, tam: f32, letra: &Letra) -> Option<(f32, f32)> {
    if !crate::cpu::texto::hay_letras() {
        return None;
    }
    let relleno: String = texto
        .split('\n')
        .map(|r| if r.is_empty() { " " } else { r })
        .collect::<Vec<_>>()
        .join("\n");
    let d = crate::cpu::texto::disponer(
        &relleno,
        tam,
        SIN_PARTIR,
        &[],
        Some(&crate::cpu::texto::LetraPedida::de(letra)),
        false,
    );
    Some((d.ancho, d.alto))
}

/// Las caras de una familia propia como TTF llano: fuera de Windows no
/// hay desempaquetador de woff2 todavia.
pub fn ficheros_llanos(_familia: &str) -> Vec<Vec<u8>> {
    Vec::new()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn propias_sin_mayusculas() {
        assert!(es_propia(" excalifont "));
        assert!(!es_propia("Arial"));
    }

    #[test]
    fn medir_cuenta_renglones_vacios() {
        let Some((_, uno)) = medir("a", 20.0, &Letra::de("Nunito")) else {
            return;
        };
        let (_, tres) = medir("a\n\n", 20.0, &Letra::de("Nunito")).unwrap();
        assert!((tres - 3.0 * uno).abs() < 0.01);
    }
}
