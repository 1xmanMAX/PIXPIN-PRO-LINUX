//! **Lo que se escribe y se borra en el registro** (todo en `HKCU`, sin
//! administrador). Puro: las claves y los valores, sin tocar Windows.

use std::path::Path;

use crate::rutas;

/// La entrada de «Aplicaciones instaladas» (Configuracion → Aplicaciones) y
/// del Panel de control.
pub const CLAVE_DESINSTALAR: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\PinDesk";
/// El arranque con Windows. La app escribe ahi su valor `PinDesk`
/// (`pindesk_shell::arranque`); el instalador solo migra el `PixPinMax` de
/// antes, como `Instalar.cmd`.
pub const CLAVE_RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const VALOR_RUN: &str = "PinDesk";
pub const VALOR_RUN_VIEJO: &str = "PixPinMax";

/// La argumento de «Desinstalar».
pub const ARG_DESINSTALAR: &str = "--desinstalar";

/// El editor que sale en «Aplicaciones instaladas»: los autores del
/// workspace.
pub const EDITOR: &str = env!("CARGO_PKG_AUTHORS");
pub const WEB: &str = "https://github.com/1xmanMAX/PINDESK-";

/// Un valor del registro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Valor {
    Texto(String),
    Numero(u32),
}

/// **Los valores de [`CLAVE_DESINSTALAR`]**. `tamano` en bytes (Windows lo
/// quiere en KB), `fecha` como `AAAAMMDD`.
pub fn valores_desinstalar(
    dest: &Path,
    version: &str,
    tamano: u64,
    fecha: &str,
) -> Vec<(&'static str, Valor)> {
    let instalador = dest.join(rutas::INSTALADOR).display().to_string();
    let (mayor, menor) = crate::version::mayor_y_menor(version);
    let t = |s: String| Valor::Texto(s);
    vec![
        ("DisplayName", t("PinDesk".into())),
        ("DisplayVersion", t(version.to_string())),
        ("Publisher", t(EDITOR.replace(':', ", "))),
        (
            "DisplayIcon",
            t(format!("{},0", dest.join(rutas::PRINCIPAL).display())),
        ),
        ("InstallLocation", t(dest.display().to_string())),
        (
            "UninstallString",
            t(format!("\"{instalador}\" {ARG_DESINSTALAR}")),
        ),
        (
            "QuietUninstallString",
            t(format!("\"{instalador}\" {ARG_DESINSTALAR} /S")),
        ),
        ("URLInfoAbout", t(WEB.into())),
        ("HelpLink", t(format!("{WEB}/blob/main/docs/instalar.md"))),
        ("InstallDate", t(fecha.to_string())),
        (
            "EstimatedSize",
            Valor::Numero(tamano.div_ceil(1024).min(u64::from(u32::MAX)) as u32),
        ),
        ("VersionMajor", Valor::Numero(mayor)),
        ("VersionMinor", Valor::Numero(menor)),
        ("NoModify", Valor::Numero(1)),
        ("NoRepair", Valor::Numero(1)),
    ]
}

/// Lo que la app escribe en `HKCU` y que «Desinstalar» quita, para no dejar
/// «Abrir con PinDesk» ni el protocolo `pindesk:` apuntando a un `.exe` que
/// ya no esta. Son las claves de `pindesk_shell::asociaciones`,
/// `abrir_con` y `notificacion` (el registro de esos modulos manda: si se
/// cambian, aqui tambien). Arboles enteros.
pub const ARBOLES_DE_LA_APP: [&str; 10] = [
    r"Software\Classes\PinDesk.Imagen",
    r"Software\Classes\PinDesk.Video",
    r"Software\Classes\PinDesk.Audio",
    r"Software\Classes\PinDesk.Lienzo",
    r"Software\PinDesk",
    r"Software\Classes\AppUserModelId\PinDesk.App",
    r"Software\Classes\pindesk",
    r"Software\Classes\pixpinmax",
    r"Software\Classes\Applications\pindesk.exe",
    CLAVE_DESINSTALAR,
];

/// Los ProgID de antes del 6-dic-2026 (uno por familia), que cuelgan como
/// valor de `Software\Classes\.<ext>\OpenWithProgids`.
pub const PROGIDS: [&str; 4] = [
    "PinDesk.Imagen",
    "PinDesk.Video",
    "PinDesk.Audio",
    "PinDesk.Lienzo",
];

/// Las extensiones de los ProgID de antes.
pub const EXTENSIONES: [&str; 37] = [
    "png",
    "jpg",
    "jpeg",
    "jfif",
    "gif",
    "bmp",
    "webp",
    "tif",
    "tiff",
    "ico",
    "heic",
    "heif",
    "avif",
    "jxl",
    "jxr",
    "mp4",
    "mkv",
    "webm",
    "mov",
    "avi",
    "m4v",
    "wmv",
    "mpg",
    "mpeg",
    "ts",
    "mp3",
    "m4a",
    "wav",
    "aac",
    "flac",
    "ogg",
    "opus",
    "wma",
    "3gp",
    "amr",
    "pindesk",
    "excalidraw",
];

/// **Donde apunta la app sus formatos** (`pindesk_shell::asociaciones`, un
/// tipo por extension desde el 6-dic-2026: `.pdf` → `PinDesk.pdf`). Se lee
/// antes de borrar [`ARBOLES_DE_LA_APP`] (cuelga de `Software\PinDesk`), y
/// asi se quita lo que haya puesto esa version, sea cual sea la lista.
pub const ASOCIACIONES: &str = r"Software\PinDesk\Capabilities\FileAssociations";

/// **Lo que se borra por cada formato apuntado** en [`ASOCIACIONES`]: de
/// cada `(".pdf", "PinDesk.pdf")`, el valor de «Abrir con» de la extension y
/// el arbol del tipo. Solo los tipos de PinDesk (`PinDesk.` y letras, cifras
/// o `_`): lo de otro programa no se toca aunque alguien lo hubiera escrito
/// ahi.
pub fn de_las_asociaciones(pares: &[(String, String)]) -> (Vec<(String, String)>, Vec<String>) {
    let mut valores = Vec::new();
    let mut arboles = Vec::new();
    for (ext, tipo) in pares {
        let ext = ext.trim_start_matches('.');
        let propio = tipo.strip_prefix("PinDesk.").is_some_and(|r| {
            !r.is_empty() && r.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        });
        let ext_valida = !ext.is_empty() && !ext.contains(['\\', '/']);
        if !propio || !ext_valida {
            continue;
        }
        valores.push((
            format!(r"Software\Classes\.{ext}\OpenWithProgids"),
            tipo.clone(),
        ));
        let arbol = format!(r"Software\Classes\{tipo}");
        if !arboles.contains(&arbol) {
            arboles.push(arbol);
        }
    }
    (valores, arboles)
}

/// Los valores sueltos que se borran al desinstalar, como (clave, valor).
/// El de [`CLAVE_RUN`] va aparte: solo si apunta a esta instalacion.
pub fn valores_de_la_app() -> Vec<(String, &'static str)> {
    let mut v = vec![(r"Software\RegisteredApplications".to_string(), "PinDesk")];
    for ext in EXTENSIONES {
        for progid in PROGIDS {
            v.push((format!(r"Software\Classes\.{ext}\OpenWithProgids"), progid));
        }
    }
    v
}

/// `AAAAMMDD` de una fecha.
pub fn fecha(anio: u16, mes: u16, dia: u16) -> String {
    format!("{anio:04}{mes:02}{dia:02}")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_entrada_de_aplicaciones_instaladas() {
        let d = Path::new(r"C:\Users\Ana\AppData\Local\Programs\PinDesk");
        let v = valores_desinstalar(d, "0.23.0", 52_000_001, "20261116");
        let de = |k: &str| v.iter().find(|(n, _)| *n == k).map(|(_, x)| x.clone());
        assert_eq!(de("DisplayName"), Some(Valor::Texto("PinDesk".into())));
        assert_eq!(de("DisplayVersion"), Some(Valor::Texto("0.23.0".into())));
        let Some(Valor::Texto(u)) = de("UninstallString") else {
            panic!("sin UninstallString")
        };
        assert!(u.starts_with('"'));
        assert!(u.ends_with("PinDesk-Setup.exe\" --desinstalar"), "{u}");
        let Some(Valor::Texto(q)) = de("QuietUninstallString") else {
            panic!("sin QuietUninstallString")
        };
        assert!(q.ends_with("--desinstalar /S"));
        let Some(Valor::Texto(icono)) = de("DisplayIcon") else {
            panic!("sin icono")
        };
        assert!(icono.ends_with("pindesk.exe,0"));
        // En KB, hacia arriba.
        assert_eq!(de("EstimatedSize"), Some(Valor::Numero(50_782)));
        assert_eq!(de("VersionMinor"), Some(Valor::Numero(23)));
        assert_eq!(de("InstallDate"), Some(Valor::Texto("20261116".into())));
        let Some(Valor::Texto(editor)) = de("Publisher") else {
            panic!("sin editor")
        };
        assert!(!editor.is_empty());
        assert_eq!(fecha(2026, 1, 5), "20260105");
    }

    #[test]
    fn desinstalar_quita_cada_formato_apuntado_y_nada_ajeno() {
        let pares = vec![
            (".pdf".to_string(), "PinDesk.pdf".to_string()),
            (".$2k".to_string(), "PinDesk._2k".to_string()),
            (".dwg".to_string(), "PinDesk.dwg".to_string()),
            // Caso negativo: lo de otro programa, o un tipo raro, se queda.
            (".txt".to_string(), "txtfile".to_string()),
            (".x".to_string(), r"PinDesk.a\..\b".to_string()),
            (r"..\a".to_string(), "PinDesk.a".to_string()),
        ];
        let (valores, arboles) = de_las_asociaciones(&pares);
        assert_eq!(
            valores,
            vec![
                (
                    r"Software\Classes\.pdf\OpenWithProgids".to_string(),
                    "PinDesk.pdf".to_string()
                ),
                (
                    r"Software\Classes\.$2k\OpenWithProgids".to_string(),
                    "PinDesk._2k".to_string()
                ),
                (
                    r"Software\Classes\.dwg\OpenWithProgids".to_string(),
                    "PinDesk.dwg".to_string()
                ),
            ]
        );
        assert_eq!(arboles.len(), 3);
        assert!(arboles.contains(&r"Software\Classes\PinDesk.dwg".to_string()));
        assert!(ASOCIACIONES.starts_with(r"Software\PinDesk\"));
    }

    #[test]
    fn desinstalar_quita_lo_que_puso_la_app() {
        assert!(ARBOLES_DE_LA_APP.contains(&CLAVE_DESINSTALAR));
        let v = valores_de_la_app();
        assert_eq!(v.len(), 1 + EXTENSIONES.len() * PROGIDS.len());
        assert!(v.contains(&(
            r"Software\Classes\.png\OpenWithProgids".into(),
            "PinDesk.Imagen"
        )));
        // Nada fuera de HKCU\Software, y nada de otros programas.
        for a in ARBOLES_DE_LA_APP {
            assert!(a.starts_with(r"Software\"), "{a}");
            assert!(a.contains("PinDesk") || a.contains("pindesk") || a.contains("pixpinmax"));
        }
    }
}
