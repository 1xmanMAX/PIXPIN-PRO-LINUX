//! **Los archivos que nadie busca** (Android, `FormatosQueNoSeBuscan`; el
//! usuario, 8-dic-2026: «que excluya formatos que no se suelen buscar como
//! los .ico y otros que no son usados ni un usuario necesita verlos»).
//!
//! La misma lista que el movil, para Flow y para «Buscar en PinDesk». **Nada
//! se pierde a proposito**: quien escribe la extension («.ico», «*.ico») o
//! el nombre entero («thumbs.db») los ve igual ([`pedido_explicito`]), y en
//! su chat siguen donde estaban.
//!
//! - Iconos y cursores: recursos de programas, que llegan al compartir una
//!   carpeta entera.
//! - Temporales, a medio bajar, cerrojos y copias automaticas: el de verdad
//!   tiene otro nombre.
//! - Codigo compilado. Los instaladores (`.exe`, `.apk`) **no** se esconden:
//!   se comparten y se buscan. Tampoco `.log`, que se guarda a proposito.
//! - Lo que el sistema escribe para si (`thumbs.db`, `desktop.ini`,
//!   `.DS_Store`...), los diarios de SQLite y lo oculto.

const EXTENSIONES: [&str; 28] = [
    // Iconos y cursores.
    "ico",
    "icns",
    "cur",
    "ani",
    // Temporales, a medio bajar, cerrojos y copias automaticas.
    "tmp",
    "temp",
    "part",
    "partial",
    "crdownload",
    "download",
    "cache",
    "lock",
    "lck",
    "bak",
    "old",
    "swp",
    "swo", // Compilado.
    "dll",
    "so",
    "dex",
    "odex",
    "oat",
    "vdex",
    "class",
    "o",
    "a",
    "pyc",
    "pyo",
];

/// La terminacion tras el guion de los diarios de SQLite (`datos.db-wal`).
const DIARIOS: [&str; 3] = ["journal", "wal", "shm"];

const METADATOS: [&str; 6] = [
    "thumbs.db",
    "ehthumbs.db",
    "desktop.ini",
    ".ds_store",
    ".nomedia",
    "icon\r",
];

const CARPETAS_DEL_SISTEMA: [&str; 5] = [
    "android/data",
    "android/obb",
    "lost.dir",
    "__macosx",
    "__pycache__",
];

/// El ultimo tramo de un nombre o una ruta, en minusculas.
fn base(nombre: &str) -> String {
    nombre
        .trim()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .to_lowercase()
}

/// La extension, en minusculas y sin el punto. Vacia si no tiene o si el
/// punto es el primero (`.nomedia` es un nombre).
pub fn extension(nombre: &str) -> String {
    match base(nombre).rsplit_once('.') {
        Some((antes, ext)) if !antes.is_empty() => ext.to_string(),
        _ => String::new(),
    }
}

/// Si `nombre` (el que se ve, o una ruta relativa) es de los que no se
/// buscan.
pub fn se_esconde(nombre: &str) -> bool {
    let b = base(nombre);
    if b.is_empty() {
        return false;
    }
    // Ocultos (y los `._algo` de macOS), los `~$` de Office con un documento
    // abierto y los `nombre~` de los editores.
    if METADATOS.contains(&b.as_str())
        || b.starts_with('.')
        || b.starts_with("~$")
        || b.ends_with('~')
    {
        return true;
    }
    let ext = extension(&b);
    if EXTENSIONES.contains(&ext.as_str())
        || ext
            .rsplit_once('-')
            .is_some_and(|(_, d)| DIARIOS.contains(&d))
    {
        return true;
    }
    en_carpeta_escondida(nombre)
}

/// Si la ruta pasa por una carpeta oculta (`/.thumbnails/`) o del sistema.
/// El ultimo tramo no cuenta.
fn en_carpeta_escondida(ruta: &str) -> bool {
    let r = ruta.trim().replace('\\', "/").to_lowercase();
    let Some((carpetas, _)) = r.trim_matches('/').rsplit_once('/') else {
        return false;
    };
    let tramos: Vec<&str> = carpetas.split('/').filter(|t| !t.is_empty()).collect();
    if tramos
        .iter()
        .any(|t| t.starts_with('.') && *t != "." && *t != "..")
    {
        return true;
    }
    let entera = format!("/{}/", tramos.join("/"));
    CARPETAS_DEL_SISTEMA
        .iter()
        .any(|c| entera.contains(&format!("/{c}/")))
}

/// Las extensiones que se escriben con su punto («.ico», «*.ico»,
/// «.db-wal»), en minusculas y sin el.
fn extensiones_pedidas(consulta: &str) -> Vec<String> {
    consulta
        .split([' ', '\t', ','])
        .filter_map(|t| {
            let t = t.trim().to_lowercase();
            let e = t.strip_prefix('*').unwrap_or(&t).strip_prefix('.')?;
            (!e.is_empty()
                && e.chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_'))
            .then(|| e.to_string())
        })
        .collect()
}

/// Si `consulta` pide **a proposito** el archivo `nombre`: su extension, su
/// terminacion o su nombre entero.
pub fn pedido_explicito(consulta: &str, nombre: &str) -> bool {
    let b = base(nombre);
    let q = consulta.trim().to_lowercase();
    if b.is_empty() || q.is_empty() {
        return false;
    }
    if q == b || q.strip_prefix('*') == Some(b.as_str()) {
        return true;
    }
    extensiones_pedidas(&q)
        .iter()
        .any(|e| b.ends_with(&format!(".{e}")) || b.strip_prefix('.') == Some(e.as_str()))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_esconde_lo_que_nadie_busca_y_no_lo_que_alguien_guardo() {
        for n in [
            "favicon.ico",
            "Logo.ICNS",
            "informe.docx.tmp",
            "pelicula.mkv.crdownload",
            "~$memoria.docx",
            "notas.txt~",
            "Thumbs.db",
            "desktop.ini",
            ".DS_Store",
            "._foto.jpg",
            "datos.sqlite-journal",
            "datos.db-WAL",
            "libreria.dll",
            "obra/.thumbnails/1.jpg",
            r"copia\Android\data\x.jpg",
        ] {
            assert!(se_esconde(n), "{n}");
        }
        // Caso negativo: lo que se comparte y se busca.
        for n in [
            "instalador.exe",
            "app.apk",
            "registro.log",
            "plano.dwg",
            "Obra 1.0",
            "a.b.pdf",
            "Android data.pdf",
            "mi-journal.md",
            "",
        ] {
            assert!(!se_esconde(n), "{n}");
        }
    }

    #[test]
    fn se_ensena_si_se_pide_a_proposito() {
        assert!(pedido_explicito(".ico", "favicon.ico"));
        assert!(pedido_explicito("logo *.ICO", "favicon.ico"));
        assert!(pedido_explicito("THUMBS.DB", "Thumbs.db"));
        assert!(pedido_explicito(".db-wal", "datos.db-wal"));
        assert!(pedido_explicito(".nomedia", ".nomedia"));
        // Caso negativo: la palabra suelta no la pide.
        for q in ["ico", "favicon", "", ".pdf", "."] {
            assert!(!pedido_explicito(q, "favicon.ico"), "{q}");
        }
    }
}
