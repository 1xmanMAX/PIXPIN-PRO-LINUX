//! **La edicion de esta compilacion** (docs/ramas.md), como
//! `app/edicion.txt` → `BuildConfig.EDICION` de Android: una palabra en
//! `edicion.txt`, en la raiz del repositorio. `main` y `microsoft-store`
//! dicen `completa`; la rama `restringida` solo cambia ese fichero. Se puede
//! forzar al compilar con la variable `PINDESK_EDICION`.

fn main() {
    let fichero = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../edicion.txt");
    println!("cargo:rerun-if-changed={}", fichero.display());
    println!("cargo:rerun-if-env-changed=PINDESK_EDICION");
    let texto = std::env::var("PINDESK_EDICION")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| std::fs::read_to_string(&fichero).ok())
        .unwrap_or_else(|| "completa".into());
    let edicion = texto.trim().to_ascii_lowercase();
    assert!(
        matches!(edicion.as_str(), "completa" | "restringida"),
        "edicion desconocida en edicion.txt: {edicion:?} (completa o restringida)"
    );
    println!("cargo:rustc-env=PINDESK_EDICION={edicion}");
    // Lo que va dentro del ejecutable (docs/licencias.md): si cambian, se
    // vuelve a compilar.
    for v in [
        "SERVIDOR_PINDESK",
        "FIRMA_PUBLICA",
        "GOOGLE_CLIENTE_ESCRITORIO",
        "GOOGLE_SECRETO_ESCRITORIO",
        "PAGINA_PRO",
    ] {
        println!("cargo:rerun-if-env-changed={v}");
    }
}
