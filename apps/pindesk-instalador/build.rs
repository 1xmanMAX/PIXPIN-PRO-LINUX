//! Lo que el instalador lleva dentro, preparado al compilar:
//!
//! 1. **La carga** (`OUT_DIR/carga.pdc`, ver `src/carga.rs`): los ficheros de
//!    la carpeta de `PINDESK_CARGA` (la carpeta `PinDesk` que arma
//!    `entrega.yml`, la misma del ZIP), comprimidos. Los `.cmd` no van
//!    (`Instalar.cmd` es el instalador del ZIP). Sin `PINDESK_CARGA` (la CI,
//!    Clippy, las pruebas) la carga queda vacia: compila igual y al abrirlo
//!    dice que no trae nada que instalar. `PINDESK_CARGA_NIVEL` (0-9, 9 de
//!    fabrica) cambia cuanto se comprime.
//! 2. **Los textos** (`OUT_DIR/textos.rs`): las claves `instalador-*` de los
//!    catorce catalogos de la app (crates/pindesk-store/i18n).
//! 3. **El icono, el manifiesto y la version** (`VERSIONINFO`: lo que se ve
//!    en Propiedades → Detalles), como pindesk.exe. Sin compilador de
//!    recursos (revisar desde Linux o Mac) se salta con
//!    `PINDESK_SIN_RECURSOS`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

#[path = "src/carga.rs"]
mod carga;
#[path = "src/version.rs"]
mod version;

const ETIQUETAS: [&str; 14] = [
    "es-ES", "en-US", "zh-CN", "hi-IN", "ar-SA", "pt-BR", "fr-FR", "de-DE", "ja-JP", "ru-RU",
    "ko-KR", "it-IT", "id-ID", "tr-TR",
];

fn main() {
    let manifiesto =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let salida = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/carga.rs");
    println!("cargo:rerun-if-changed=src/version.rs");
    preparar_la_carga(&salida);
    preparar_los_textos(&manifiesto, &salida);
    preparar_los_recursos(&manifiesto, &salida);
}

fn preparar_la_carga(salida: &Path) {
    println!("cargo:rerun-if-env-changed=PINDESK_CARGA");
    println!("cargo:rerun-if-env-changed=PINDESK_CARGA_NIVEL");
    let destino = salida.join("carga.pdc");
    let Some(origen) = std::env::var_os("PINDESK_CARGA").filter(|o| !o.is_empty()) else {
        std::fs::write(&destino, []).expect("se puede escribir en OUT_DIR");
        return;
    };
    let origen = PathBuf::from(origen);
    assert!(
        origen.is_dir(),
        "PINDESK_CARGA tiene que ser la carpeta con los programas de PinDesk (la del ZIP, ya \
         descomprimida): {}",
        origen.display()
    );
    let mut ficheros = Vec::new();
    juntar(&origen, &origen, &mut ficheros);
    ficheros.sort_by(|a, b| a.0.cmp(&b.0));
    assert!(
        ficheros.iter().any(|(n, _)| n == "pindesk.exe"),
        "PINDESK_CARGA no tiene pindesk.exe: {}",
        origen.display()
    );
    let nivel = std::env::var("PINDESK_CARGA_NIVEL")
        .ok()
        .and_then(|n| n.parse::<u32>().ok())
        .unwrap_or(9)
        .min(9);
    let f = std::io::BufWriter::new(std::fs::File::create(&destino).expect("OUT_DIR"));
    carga::escribir(f, &ficheros, nivel).expect("se escribe la carga");
    let total: usize = ficheros.iter().map(|f| f.1.len()).sum();
    let comprimida = std::fs::metadata(&destino).map(|m| m.len()).unwrap_or(0);
    println!(
        "cargo:warning=carga: {} ficheros, {} MB -> {} MB (nivel {nivel})",
        ficheros.len(),
        total / 1_000_000,
        comprimida / 1_000_000
    );
}

/// Los ficheros de `dir` (y sus subcarpetas), con su nombre relativo a
/// `raiz` y separado por `/`.
fn juntar(raiz: &Path, dir: &Path, ficheros: &mut Vec<(String, Vec<u8>)>) {
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut hijos: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("no se lee {}: {e}", dir.display()))
        .map(|e| e.expect("entrada de carpeta").path())
        .collect();
    hijos.sort();
    for ruta in hijos {
        if ruta.is_dir() {
            juntar(raiz, &ruta, ficheros);
            continue;
        }
        let nombre = ruta
            .strip_prefix(raiz)
            .expect("dentro de la raiz")
            .components()
            .map(|c| c.as_os_str().to_str().expect("nombres en UTF-8"))
            .collect::<Vec<_>>()
            .join("/");
        if !carga::se_empaqueta(&nombre) {
            continue;
        }
        println!("cargo:rerun-if-changed={}", ruta.display());
        let datos =
            std::fs::read(&ruta).unwrap_or_else(|e| panic!("no se lee {}: {e}", ruta.display()));
        ficheros.push((nombre, datos));
    }
}

fn preparar_los_textos(manifiesto: &Path, salida: &Path) {
    let i18n = manifiesto.join("../../crates/pindesk-store/i18n");
    let mut rs = String::from(
        "// Generado por build.rs: las claves `instalador-*` de cada catalogo.\n\
         pub(crate) const CATALOGOS: [(&str, &[(&str, &str)]); 14] = [\n",
    );
    for etiqueta in ETIQUETAS {
        let ftl = i18n.join(etiqueta).join("main.ftl");
        println!("cargo:rerun-if-changed={}", ftl.display());
        let texto = std::fs::read_to_string(&ftl).unwrap_or_default();
        writeln!(rs, "    ({etiqueta:?}, &[").unwrap();
        for linea in texto.lines() {
            let Some(resto) = linea.strip_prefix("instalador-") else {
                continue;
            };
            let Some((clave, valor)) = resto.split_once('=') else {
                continue;
            };
            writeln!(rs, "        ({:?}, {:?}),", clave.trim(), valor.trim()).unwrap();
        }
        writeln!(rs, "    ]),").unwrap();
    }
    rs.push_str("];\n");
    std::fs::write(salida.join("textos.rs"), rs).expect("se puede escribir en OUT_DIR");
}

fn preparar_los_recursos(manifiesto: &Path, salida: &Path) {
    println!("cargo:rerun-if-env-changed=PINDESK_SIN_RECURSOS");
    println!("cargo:rerun-if-env-changed=PIXPIN_SIN_RECURSOS");
    let windows = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|o| o == "windows");
    if !windows
        || std::env::var_os("PINDESK_SIN_RECURSOS").is_some()
        || std::env::var_os("PIXPIN_SIN_RECURSOS").is_some()
    {
        return;
    }
    let rc = salida.join("instalador.rc");
    std::fs::write(&rc, guion_de_recursos(manifiesto)).expect("se puede escribir en OUT_DIR");
    println!("cargo:rerun-if-changed=instalador.manifest");
    println!("cargo:rerun-if-changed=../pindesk/recursos/pindesk.ico");
    embed_resource::compile(&rc, embed_resource::NONE)
        .manifest_required()
        .expect("el manifiesto es obligatorio: sin el, Windows pediria administrador");
}

/// Un texto entre comillas de un `.rc` (`\` y `"` escapados).
fn rc(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\"\""))
}

/// El `.rc`: el icono (el de pindesk.exe), el manifiesto y la version.
fn guion_de_recursos(manifiesto: &Path) -> String {
    let version = env!("CARGO_PKG_VERSION");
    let [a, b, c, d] = version::cuatro_numeros(version).expect("la version del workspace se lee");
    let icono = manifiesto.join("../pindesk/recursos/pindesk.ico");
    let manif = manifiesto.join("instalador.manifest");
    let autores = env!("CARGO_PKG_AUTHORS").replace(':', ", ");
    let mut s = String::new();
    writeln!(s, "1 ICON {}", rc(&icono.display().to_string())).unwrap();
    // 24 = RT_MANIFEST, 1 = el del proceso.
    writeln!(s, "1 24 {}", rc(&manif.display().to_string())).unwrap();
    let valores = [
        ("CompanyName", autores.clone()),
        ("FileDescription", "Instalador de PinDesk".to_string()),
        ("FileVersion", version.to_string()),
        ("InternalName", "pindesk-instalador".to_string()),
        ("LegalCopyright", format!("Copyright (C) {autores}")),
        ("OriginalFilename", "PinDesk-Setup.exe".to_string()),
        ("ProductName", "PinDesk".to_string()),
        ("ProductVersion", version.to_string()),
    ];
    writeln!(s, "1 VERSIONINFO").unwrap();
    writeln!(s, "FILEVERSION {a},{b},{c},{d}").unwrap();
    writeln!(s, "PRODUCTVERSION {a},{b},{c},{d}").unwrap();
    // VS_FFI_FILEFLAGSMASK, VOS_NT_WINDOWS32, VFT_APP.
    s.push_str(
        "FILEFLAGSMASK 0x3F\nFILEFLAGS 0x0\nFILEOS 0x40004\nFILETYPE 0x1\nFILESUBTYPE 0x0\n",
    );
    s.push_str("BEGIN\n  BLOCK \"StringFileInfo\"\n  BEGIN\n    BLOCK \"040904B0\"\n    BEGIN\n");
    for (k, v) in valores {
        writeln!(s, "      VALUE {}, {}", rc(k), rc(&v)).unwrap();
    }
    s.push_str("    END\n  END\n  BLOCK \"VarFileInfo\"\n  BEGIN\n    VALUE \"Translation\", 0x409, 1200\n  END\nEND\n");
    s
}
