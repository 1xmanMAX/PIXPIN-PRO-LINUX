//! **La carga**: los ficheros de PinDesk que el instalador lleva dentro.
//!
//! La escribe `build.rs` al compilar (desde la carpeta de `PINDESK_CARGA`)
//! y la lee el instalador al instalar. Este fichero lo usan los dos (build.rs
//! lo incluye con `#[path]`), asi que solo puede usar `std` y `flate2`.
//!
//! El formato, `PDC1`, es a proposito de lo mas simple:
//!
//! ```text
//! "PDC1"                         4 bytes
//! n                              u32 LE: cuantos ficheros
//! n × { largo u16 LE, nombre UTF-8, tamano u64 LE }   el indice
//! zlib( los n contenidos, uno detras de otro, en el orden del indice )
//! ```
//!
//! El indice va fuera de lo comprimido para saber que hay y cuanto ocupa
//! (la barra de avance, el tamano de «Aplicaciones instaladas» y lo que
//! borra «Desinstalar») sin descomprimir nada. zlib lleva su propia suma
//! (Adler-32): una carga cortada o cambiada da un error, no un programa
//! roto en el disco.
//!
//! Los nombres son relativos y con `/` (`pindesk.exe`, `carpeta/otro.txt`):
//! nada de `..`, rutas absolutas, `\`, `:` ni nombres vacios
//! ([`nombre_valido`]); se comprueba al escribir y al leer.

#![allow(dead_code)]

use std::io::{self, Read, Write};

/// Las cuatro primeras letras de una carga.
pub const MAGIA: &[u8; 4] = b"PDC1";

/// Un fichero de la carga.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entrada {
    pub nombre: String,
    pub tamano: u64,
}

/// Lo que puede salir mal leyendo una carga.
#[derive(Debug)]
pub enum Fallo {
    /// El instalador se compilo sin `PINDESK_CARGA`: no trae nada.
    Vacia,
    /// No empieza por `PDC1`, el indice esta cortado o un nombre no vale.
    Rota(String),
    /// Al descomprimir o al escribir.
    Io(io::Error),
}

impl std::fmt::Display for Fallo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fallo::Vacia => write!(f, "el instalador no trae los archivos de PinDesk"),
            Fallo::Rota(m) => write!(f, "la carga del instalador esta rota: {m}"),
            Fallo::Io(e) => write!(f, "{e}"),
        }
    }
}

impl From<io::Error> for Fallo {
    fn from(e: io::Error) -> Self {
        Fallo::Io(e)
    }
}

/// Si `nombre` puede ir en una carga: relativo, con `/`, sin `..` ni `.`,
/// sin `\` ni `:` (una unidad o un flujo alternativo de NTFS) y sin
/// partes vacias.
pub fn nombre_valido(nombre: &str) -> bool {
    !nombre.is_empty()
        && nombre.len() <= u16::MAX as usize
        && !nombre.contains(['\\', ':', '\0'])
        && nombre
            .split('/')
            .all(|p| !p.is_empty() && p != "." && p != ".." && p.trim() == p)
}

/// Si un fichero de la carpeta de la entrega va a la carga. `Instalar.cmd`
/// (y cualquier `.cmd`) no: es el instalador del ZIP, y este lo sustituye.
pub fn se_empaqueta(nombre: &str) -> bool {
    !nombre.to_ascii_lowercase().ends_with(".cmd")
}

/// Escribe una carga con estos ficheros (nombre y contenido), comprimida
/// con `nivel` (0-9). La usa build.rs; las pruebas, tambien.
pub fn escribir<W: Write>(
    mut salida: W,
    ficheros: &[(String, Vec<u8>)],
    nivel: u32,
) -> io::Result<W> {
    let invalido = |m: String| io::Error::new(io::ErrorKind::InvalidInput, m);
    if ficheros.len() > u32::MAX as usize {
        return Err(invalido("demasiados ficheros".into()));
    }
    salida.write_all(MAGIA)?;
    salida.write_all(&(ficheros.len() as u32).to_le_bytes())?;
    for (nombre, datos) in ficheros {
        if !nombre_valido(nombre) {
            return Err(invalido(format!(
                "nombre no valido en la carga: {nombre:?}"
            )));
        }
        salida.write_all(&(nombre.len() as u16).to_le_bytes())?;
        salida.write_all(nombre.as_bytes())?;
        salida.write_all(&(datos.len() as u64).to_le_bytes())?;
    }
    let mut z = flate2::write::ZlibEncoder::new(salida, flate2::Compression::new(nivel));
    for (_, datos) in ficheros {
        z.write_all(datos)?;
    }
    z.finish()
}

/// El indice de una carga y donde empieza lo comprimido.
pub fn indice(carga: &[u8]) -> Result<(Vec<Entrada>, usize), Fallo> {
    if carga.is_empty() {
        return Err(Fallo::Vacia);
    }
    let rota = |m: &str| Fallo::Rota(m.to_string());
    if carga.len() < 8 || &carga[..4] != MAGIA {
        return Err(rota("no empieza por PDC1"));
    }
    let n = u32::from_le_bytes(carga[4..8].try_into().expect("4 bytes")) as usize;
    let mut i = 8;
    let mut entradas = Vec::with_capacity(n.min(4096));
    for _ in 0..n {
        let largo = carga.get(i..i + 2).ok_or_else(|| rota("indice cortado"))?;
        let largo = u16::from_le_bytes(largo.try_into().expect("2 bytes")) as usize;
        i += 2;
        let nombre = carga
            .get(i..i + largo)
            .ok_or_else(|| rota("indice cortado"))?;
        let nombre = std::str::from_utf8(nombre)
            .map_err(|_| rota("un nombre no es UTF-8"))?
            .to_string();
        if !nombre_valido(&nombre) {
            return Err(Fallo::Rota(format!("nombre no valido: {nombre:?}")));
        }
        i += largo;
        let tamano = carga.get(i..i + 8).ok_or_else(|| rota("indice cortado"))?;
        let tamano = u64::from_le_bytes(tamano.try_into().expect("8 bytes"));
        i += 8;
        entradas.push(Entrada { nombre, tamano });
    }
    Ok((entradas, i))
}

/// Lo que ocupan todos los ficheros, ya descomprimidos.
pub fn total(entradas: &[Entrada]) -> u64 {
    entradas.iter().map(|e| e.tamano).sum()
}

/// **Saca los ficheros de la carga**, uno detras de otro: `cada` recibe la
/// entrada y un lector con exactamente su contenido (lo que no lea se
/// salta). Al final se comprueba que lo comprimido acaba donde debe (la
/// suma de zlib): una carga cortada es un error aunque los ficheros ya
/// escritos parecieran enteros, asi que quien llama no debe dar por buena
/// la instalacion hasta que esto devuelva `Ok`.
pub fn recorrer(
    carga: &[u8],
    mut cada: impl FnMut(&Entrada, &mut dyn Read) -> io::Result<()>,
) -> Result<Vec<Entrada>, Fallo> {
    let (entradas, inicio) = indice(carga)?;
    let mut z = flate2::read::ZlibDecoder::new(&carga[inicio..]);
    for e in &entradas {
        let mut trozo = (&mut z).take(e.tamano);
        cada(e, &mut trozo)?;
        // Lo que `cada` no leyo, fuera; si falta, la carga esta cortada.
        io::copy(&mut trozo, &mut io::sink())?;
        if trozo.limit() != 0 {
            return Err(Fallo::Rota(format!("{} esta cortado", e.nombre)));
        }
    }
    // Despues del ultimo fichero no queda nada: leer hasta el final hace
    // que zlib compruebe su suma.
    let mut resto = [0u8; 1];
    if z.read(&mut resto)? != 0 {
        return Err(Fallo::Rota("sobran datos al final".into()));
    }
    Ok(entradas)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ejemplo() -> Vec<(String, Vec<u8>)> {
        vec![
            ("pindesk.exe".into(), b"MZ el programa".repeat(1000)),
            ("vacio.txt".into(), Vec::new()),
            ("THIRD-PARTY-NOTICES.md".into(), "avisos ñ".into()),
            ("sub/otro.bin".into(), (0..=255u8).collect()),
        ]
    }

    #[test]
    fn ida_y_vuelta() {
        let carga = escribir(Vec::new(), &ejemplo(), 9).unwrap();
        assert_eq!(&carga[..4], MAGIA);
        let (idx, _) = indice(&carga).unwrap();
        assert_eq!(idx.len(), 4);
        assert_eq!(idx[0].nombre, "pindesk.exe");
        assert_eq!(
            total(&idx),
            ejemplo().iter().map(|f| f.1.len() as u64).sum::<u64>()
        );
        let mut leidos = Vec::new();
        recorrer(&carga, |e, r| {
            let mut v = Vec::new();
            r.read_to_end(&mut v)?;
            leidos.push((e.nombre.clone(), v));
            Ok(())
        })
        .unwrap();
        assert_eq!(leidos, ejemplo());
        // Comprimido de verdad: lo repetido ocupa mucho menos.
        assert!(carga.len() < 2000, "{}", carga.len());
    }

    #[test]
    fn lo_que_no_se_lee_se_salta() {
        let carga = escribir(Vec::new(), &ejemplo(), 1).unwrap();
        let mut ultimo = Vec::new();
        recorrer(&carga, |e, r| {
            if e.nombre == "sub/otro.bin" {
                r.read_to_end(&mut ultimo)?;
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(ultimo, (0..=255u8).collect::<Vec<_>>());
    }

    #[test]
    fn vacia_cortada_o_cambiada_es_un_error() {
        assert!(matches!(indice(&[]), Err(Fallo::Vacia)));
        assert!(matches!(recorrer(&[], |_, _| Ok(())), Err(Fallo::Vacia)));
        assert!(matches!(indice(b"ZIP!...."), Err(Fallo::Rota(_))));
        let carga = escribir(Vec::new(), &ejemplo(), 6).unwrap();
        // El indice cortado.
        assert!(matches!(indice(&carga[..12]), Err(Fallo::Rota(_))));
        // Lo comprimido cortado.
        let corta = &carga[..carga.len() - 10];
        assert!(recorrer(corta, |_, _| Ok(())).is_err());
        // Un byte cambiado: zlib no cuadra.
        let mut cambiada = carga.clone();
        let medio = cambiada.len() - 6;
        cambiada[medio] ^= 0x55;
        assert!(recorrer(&cambiada, |_, _| Ok(())).is_err());
    }

    #[test]
    fn los_nombres_raros_no_entran_ni_salen() {
        for malo in [
            "",
            "../fuera.exe",
            "a/../b",
            "C:/Windows/x.exe",
            "/raiz.exe",
            "a\\b.exe",
            "pindesk.exe:flujo",
            "a//b",
            "./a",
            " espacio.exe",
        ] {
            assert!(!nombre_valido(malo), "{malo:?}");
            assert!(escribir(Vec::new(), &[(malo.to_string(), vec![1])], 1).is_err());
        }
        assert!(nombre_valido("pindesk-mcp.exe"));
        assert!(nombre_valido("carpeta/THIRD PARTY.md"));
        // Uno colado a mano en el indice tampoco sale.
        let mut carga = escribir(Vec::new(), &[("ab/x.exe".to_string(), vec![1])], 1).unwrap();
        carga[10] = b'.';
        carga[11] = b'.';
        assert!(matches!(indice(&carga), Err(Fallo::Rota(_))));
    }

    #[test]
    fn instalar_cmd_no_va_en_la_carga() {
        assert!(!se_empaqueta("Instalar.cmd"));
        assert!(!se_empaqueta("INSTALAR.CMD"));
        assert!(se_empaqueta("pindesk.exe"));
        assert!(se_empaqueta("THIRD-PARTY-NOTICES.md"));
    }
}
