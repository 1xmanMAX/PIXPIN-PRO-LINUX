//! Abre una nube de puntos en el visor de modelos:
//! `cargo run -p pindesk-cad --example nube -- <fichero>`.

#[cfg(windows)]
fn main() {
    use pindesk_cad::{nube, ventana3d as v};
    let Some(ruta) = std::env::args_os().nth(1).map(std::path::PathBuf::from) else {
        eprintln!("uso: nube <fichero>");
        return;
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let r = ruta.clone();
    std::thread::spawn(move || {
        let t = std::time::Instant::now();
        let m = nube::leer(&r, nube::tope(pindesk_cad::calidad::gama()));
        eprintln!("leida en {:?}", t.elapsed());
        let _ = tx.send(m);
    });
    let extras = v::Extras {
        nube: true,
        ..Default::default()
    };
    if let Err(e) = v::ver_con(
        &ruta.to_string_lossy(),
        rx,
        v::TextosUi3d::default(),
        extras,
    ) {
        eprintln!("{e}");
    }
}

#[cfg(not(windows))]
fn main() {}
