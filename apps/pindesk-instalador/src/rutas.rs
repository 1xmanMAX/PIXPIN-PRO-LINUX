//! **Donde va cada cosa**: las mismas carpetas y nombres que `Instalar.cmd`
//! (`.github/workflows/entrega.yml`) y `herramientas/instalar.ps1`, para que
//! actualizar con el ZIP de antes o con este instalador deje lo mismo en el
//! disco. Puro: las carpetas base llegan como parametro.

use std::path::{Path, PathBuf};

/// `%LOCALAPPDATA%\Programs\PinDesk`: el sitio fijo de siempre. El arranque
/// con Windows (`HKCU\...\Run`), el plugin de Flow, el puente del navegador
/// y el actualizador (`pindesk_cuenta::actualizacion::instalada_normal`)
/// cuentan con que PinDesk este aqui.
pub fn carpeta_instalacion(localappdata: &Path) -> PathBuf {
    localappdata.join("Programs").join("PinDesk")
}

/// `%LOCALAPPDATA%\Programs\PixPinMax`: la de cuando se llamaba PixPin Max
/// (docs/nombre-pindesk.md).
pub fn carpeta_vieja(localappdata: &Path) -> PathBuf {
    localappdata.join("Programs").join("PixPinMax")
}

/// `%APPDATA%\Microsoft\Windows\Start Menu\Programs`: el menu Inicio de este
/// usuario (el `%INICIO%` de `Instalar.cmd`).
pub fn menu_inicio(appdata: &Path) -> PathBuf {
    appdata
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
}

/// Los datos de la persona: `%APPDATA%\PinDesk` (o el `PixPinMax` de antes,
/// si la app aun no lo movio) y `%LOCALAPPDATA%\PinDesk` (las claves cifradas
/// de la cuenta y de la IA). «Desinstalar» no los toca salvo que se pida.
pub fn datos_de_usuario(appdata: &Path, localappdata: &Path) -> [PathBuf; 3] {
    [
        appdata.join("PinDesk"),
        appdata.join("PixPinMax"),
        localappdata.join("PinDesk"),
    ]
}

/// El programa principal.
pub const PRINCIPAL: &str = "pindesk.exe";
/// PinDesk Plantillas: su acceso solo si viene en la carga.
pub const PLANTILLAS: &str = "pindesk-plantillas.exe";
/// El servidor MCP y su nombre de antes (ver [`necesita_mcp_viejo`]).
pub const MCP: &str = "pindesk-mcp.exe";
pub const MCP_VIEJO: &str = "pixpin-mcp.exe";
/// La copia del instalador que se queda en la carpeta: es la que abre
/// «Desinstalar» de Configuracion (y sirve para reparar).
pub const INSTALADOR: &str = "PinDesk-Setup.exe";

/// Lo que trae la entrega (el ZIP y la carga): «Desinstalar» lo quita aunque
/// la copia del instalador que lo hace sea de otra version.
pub const PROGRAMAS: [&str; 7] = [
    "pindesk.exe",
    "pindesk-aligerar.exe",
    "pindesk-lanzador.exe",
    "pindesk-puente.exe",
    "pindesk-mcp.exe",
    "pindesk-plantillas.exe",
    "THIRD-PARTY-NOTICES.md",
];

/// Lo que `Instalar.cmd` cierra antes de copiar (sin `.exe`), los nombres
/// nuevos y los de PixPin Max. `pindesk-mcp` no: lo tiene abierto Claude y
/// no se bloquea solo (se reemplaza igual, ver `sistema::poner`).
pub const PROCESOS: [&str; 9] = [
    "pindesk",
    "pixpinmax",
    "pindesk-aligerar",
    "pixpin-aligerar",
    "pindesk-lanzador",
    "pixpin-lanzador",
    "pindesk-puente",
    "pixpin-puente",
    "pindesk-plantillas",
];

/// Lo que ya no va en la carpeta de PinDesk: el lector de MS Project de
/// antes del 10-nov-2026 (ahora va dentro de pindesk.exe,
/// docs/lector-project.md) y los ayudantes con el nombre de PixPin.
pub const OBSOLETOS: [&str; 7] = [
    "lector_project.dll",
    "lector_project-LICENSE.txt",
    "lector_project-NOTICE.txt",
    "lector_project-fuentes.zip",
    "pixpin-aligerar.exe",
    "pixpin-lanzador.exe",
    "pixpin-puente.exe",
];

/// Los `.exe` de PixPin Max en su carpeta, que se quitan si no es una copia
/// portable (con [`AJUSTES_VIEJOS`] al lado, que tiene datos).
pub const VIEJOS_PIXPINMAX: [&str; 5] = [
    "pixpinmax.exe",
    "pixpin-aligerar.exe",
    "pixpin-lanzador.exe",
    "pixpin-puente.exe",
    "pixpin-mcp.exe",
];
pub const AJUSTES_VIEJOS: &str = "pixpinmax.toml";
/// Junto al `.exe`, cualquiera de estos hace la copia portable (con los
/// datos al lado): desinstalar no borra la carpeta entera.
pub const AJUSTES_PORTABLES: [&str; 2] = ["pindesk.toml", "pixpinmax.toml"];

/// Los accesos del menu Inicio (y el del escritorio, con el mismo nombre).
pub const ACCESO: &str = "PinDesk.lnk";
pub const ACCESO_PLANTILLAS: &str = "PinDesk Plantillas.lnk";
pub const ACCESO_VIEJO: &str = "PixPin Max.lnk";

/// Los ficheros que se escriben al lado antes de ponerlos en su sitio, y los
/// que se apartan si Windows no deja reemplazarlos (se borran la proxima vez).
pub const SUFIJO_NUEVO: &str = ".pindesk-nuevo";
pub const SUFIJO_APARTADO: &str = ".pindesk-viejo";

/// La configuracion de Claude que puede nombrar aun `pixpin-mcp.exe`.
pub fn configs_de_claude(appdata: &Path, perfil: &Path) -> [PathBuf; 2] {
    [
        appdata.join("Claude").join("claude_desktop_config.json"),
        perfil.join(".claude.json"),
    ]
}

/// Si hay que dejar `pixpin-mcp.exe` como copia de `pindesk-mcp.exe`: solo
/// si ya estaba y la configuracion de Claude lo sigue nombrando (para no
/// romperla); si no, se quita. Lo mismo que el `findstr` de `Instalar.cmd`.
pub fn necesita_mcp_viejo(estaba: bool, configs: &[String]) -> bool {
    estaba && configs.iter().any(|c| c.contains("pixpin-mcp"))
}

/// Donde va en el disco un fichero de la carga (`a/b.txt` → `dest\a\b.txt`).
pub fn en_disco(dest: &Path, nombre: &str) -> PathBuf {
    nombre.split('/').fold(dest.to_path_buf(), |r, p| r.join(p))
}

/// `pindesk.exe` → `pindesk.exe.pindesk-nuevo` (o el sufijo que sea).
pub fn con_sufijo(ruta: &Path, sufijo: &str) -> PathBuf {
    let mut s = ruta.as_os_str().to_os_string();
    s.push(sufijo);
    PathBuf::from(s)
}

/// La orden del arranque con Windows (`HKCU\...\Run`, valor `PinDesk`): la
/// misma que escribe `Instalar.cmd` al migrar la de PixPin Max.
pub fn orden_de_arranque(dest: &Path) -> String {
    format!("\"{}\"", dest.join(PRINCIPAL).display())
}

/// Si una orden de arranque es la de PinDesk instalado en `dest` (para no
/// borrar al desinstalar la de una copia portable que la persona puso).
pub fn arranque_apunta_a(orden: &str, dest: &Path) -> bool {
    let quitar = |s: &str| s.trim().trim_matches('"').to_ascii_lowercase();
    let exe = quitar(&dest.join(PRINCIPAL).display().to_string());
    let orden = orden.trim();
    // `"C:\...\pindesk.exe" --bandeja` → `C:\...\pindesk.exe`.
    let primero = if let Some(resto) = orden.strip_prefix('"') {
        resto.split('"').next().unwrap_or_default()
    } else {
        orden.split(' ').next().unwrap_or_default()
    };
    quitar(primero) == exe
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_carpetas_de_instalar_cmd() {
        let local = Path::new("L");
        assert_eq!(
            carpeta_instalacion(local),
            Path::new("L").join("Programs").join("PinDesk")
        );
        assert_eq!(
            carpeta_vieja(local),
            Path::new("L").join("Programs").join("PixPinMax")
        );
        assert_eq!(
            menu_inicio(Path::new("A")),
            Path::new("A")
                .join("Microsoft")
                .join("Windows")
                .join("Start Menu")
                .join("Programs")
        );
        let [datos, viejos, claves] = datos_de_usuario(Path::new("A"), local);
        assert_eq!(datos, Path::new("A").join("PinDesk"));
        assert_eq!(viejos, Path::new("A").join("PixPinMax"));
        assert_eq!(claves, Path::new("L").join("PinDesk"));
    }

    #[test]
    fn la_carga_se_pone_en_su_sitio() {
        let d = Path::new("D");
        assert_eq!(en_disco(d, "pindesk.exe"), d.join("pindesk.exe"));
        assert_eq!(en_disco(d, "a/b.txt"), d.join("a").join("b.txt"));
        assert_eq!(
            con_sufijo(&d.join("pindesk.exe"), SUFIJO_NUEVO),
            d.join("pindesk.exe.pindesk-nuevo")
        );
    }

    #[test]
    fn el_mcp_viejo_solo_si_claude_lo_nombra() {
        let con = vec![r#"{"command": "C:\\...\\pixpin-mcp.exe"}"#.to_string()];
        let sin = vec![r#"{"command": "pindesk-mcp.exe"}"#.to_string()];
        assert!(necesita_mcp_viejo(true, &con));
        assert!(!necesita_mcp_viejo(true, &sin));
        assert!(!necesita_mcp_viejo(true, &[]));
        // Si no estaba, no se crea.
        assert!(!necesita_mcp_viejo(false, &con));
    }

    #[test]
    fn el_arranque_con_windows() {
        let d = Path::new(r"C:\Users\Ana\AppData\Local\Programs\PinDesk");
        let orden = orden_de_arranque(d);
        assert!(orden.starts_with('"') && orden.ends_with("pindesk.exe\""));
        assert!(arranque_apunta_a(&orden, d));
        assert!(arranque_apunta_a(&format!("{orden} --bandeja"), d));
        assert!(arranque_apunta_a(&orden.to_uppercase(), d));
        assert!(!arranque_apunta_a(r#""D:\portable\pindesk.exe""#, d));
        assert!(!arranque_apunta_a("", d));
    }

    #[test]
    fn se_cierra_lo_mismo_que_en_instalar_cmd() {
        assert!(PROCESOS.contains(&"pindesk"));
        assert!(PROCESOS.contains(&"pixpinmax"));
        assert!(!PROCESOS.iter().any(|p| p.ends_with(".exe")));
        assert!(!PROCESOS.contains(&"pindesk-mcp"));
        assert!(OBSOLETOS.contains(&"lector_project.dll"));
    }
}
