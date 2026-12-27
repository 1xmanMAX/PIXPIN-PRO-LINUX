//! Pasa planos (DWG o DXF) a DXF 2004 (`escribir2004`) y comprueba que se relee igual.
//!
//! `cargo run --release -p lector-cad --example a_dxf2004 -- <salida> <plano>...`: escribe `<salida>/<nombre>.dxf` y
//! dice qué no pasa tal cual y si al releerlo con lector-cad sale algo distinto.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use lector_cad::escribir2004;
use lector_cad::Opciones;

fn main() {
    let opciones = Opciones {
        hilos: 1,
        ..Default::default()
    };
    let mut a = std::env::args().skip(1);
    let salida = std::path::PathBuf::from(a.next().expect("uso: a_dxf2004 <salida> <plano>..."));
    std::fs::create_dir_all(&salida).unwrap();
    let mut mal = 0;
    for p in a {
        let b = std::fs::read(&p).unwrap();
        let d = match lector_cad::leer(&b, &opciones) {
            Ok(d) => d,
            Err(e) => {
                println!("{p}: no se lee: {e}");
                continue;
            }
        };
        let t = std::time::Instant::now();
        let s = escribir2004::escribir(&d);
        let ms = t.elapsed();
        let nombre = std::path::Path::new(&p)
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let out = salida.join(format!("{nombre}.dxf"));
        std::fs::write(&out, &s.bytes).unwrap();
        let d2 = lector_cad::leer(&s.bytes, &opciones).unwrap();
        let dif = escribir2004::verificar::diferencias(&d, &d2);
        println!(
            "{p}: {} KB en {ms:?}; cambia {:?}; {} diferencias",
            s.bytes.len() / 1024,
            s.perdidas
                .iter()
                .map(|x| format!("{} {}", x.1, x.0))
                .collect::<Vec<_>>(),
            dif.len()
        );
        for x in dif.iter().take(8) {
            println!("   {x}");
        }
        mal += dif.len();
    }
    if mal > 0 {
        std::process::exit(1);
    }
}
