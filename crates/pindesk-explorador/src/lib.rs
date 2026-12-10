//! **Con que se ensena una carpeta** (7-dic-2026, el dueño: que «Mostrar en
//! carpeta» y «Abrir ubicacion» de PinDesk abran su gestor de archivos,
//! rustyfiles, si lo tiene instalado).
//!
//! Lo que aqui se decide, sin tocar Windows (lo lanza `pindesk_shell::abrir`):
//!
//! - **Donde esta rustyfiles** ([`rustyfiles_instalado`]): su `install.ps1`
//!   lo copia a `%LOCALAPPDATA%\Programs\rustyfiles\rustyfiles.exe`; su
//!   instalador de Velopack (el `Setup.exe` de sus Releases), a
//!   `%LOCALAPPDATA%\rustyfiles\current\rustyfiles.exe`. Se mira en ese
//!   orden.
//! - **Si se usa** ([`con_rustyfiles`]): el ajuste «Abrir carpetas con
//!   rustyfiles» (`[integraciones] rustyfiles`) sin tocar vale «si esta
//!   instalado»; apagado, nunca; encendido sin rustyfiles, el Explorador.
//! - **Con que argumentos** ([`plan`]): rustyfiles entiende `--select
//!   <fichero>` (su `select_arg`, issue 848: abre la carpeta del fichero con
//!   el ya señalado; tambien el `/select,` del Explorador) y una carpeta a
//!   secas como primer argumento. El Explorador, `/select,"<fichero>"` (con
//!   las comillas solo alrededor de la ruta: por eso va «crudo») o la
//!   carpeta. Si rustyfiles no arranca, el siguiente del plan es el
//!   Explorador, como hasta ahora.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

/// El ejecutable de rustyfiles.
pub const EXE: &str = "rustyfiles.exe";

/// Donde deja rustyfiles cada uno de sus instaladores, desde
/// `%LOCALAPPDATA%`, en el orden en que se mira.
pub fn donde_se_instala(local_app_data: &Path) -> [PathBuf; 2] {
    [
        // scripts/install.ps1 (y el zip de una version)
        local_app_data.join("Programs").join("rustyfiles").join(EXE),
        // el Setup.exe de Velopack
        local_app_data.join("rustyfiles").join("current").join(EXE),
    ]
}

/// **rustyfiles, si esta instalado**: el primero de [`donde_se_instala`] que
/// `existe`. Sin `%LOCALAPPDATA%`, ninguno.
pub fn rustyfiles_instalado(
    local_app_data: Option<&Path>,
    existe: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    donde_se_instala(local_app_data?)
        .into_iter()
        .find(|r| existe(r))
}

/// Lo que ensena el interruptor de Ajustes: lo elegido o, sin tocar, si
/// esta instalado.
pub fn interruptor(ajuste: Option<bool>, instalado: bool) -> bool {
    ajuste.unwrap_or(instalado)
}

/// **Si se abre con rustyfiles**: solo si esta, y si el ajuste no lo apago.
pub fn con_rustyfiles(ajuste: Option<bool>, instalado: bool) -> bool {
    instalado && interruptor(ajuste, instalado)
}

/// Lo que se quiere ver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Que<'a> {
    /// La carpeta de este fichero (o de esta carpeta), con el señalado.
    Senalar(&'a Path),
    /// Esta carpeta, abierta.
    Carpeta(&'a Path),
}

/// Un argumento de la linea de mandatos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Argumento {
    /// Uno normal: el que lanza le pone comillas si hacen falta
    /// (`Command::arg`).
    Normal(String),
    /// Tal cual, sin comillas de mas (`CommandExt::raw_arg`): el `/select,`
    /// del Explorador quiere las comillas solo alrededor de la ruta.
    Crudo(String),
}

/// Un programa con sus argumentos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lanzamiento {
    pub programa: PathBuf,
    pub argumentos: Vec<Argumento>,
    /// Si es rustyfiles (si falla, se prueba el siguiente).
    pub rustyfiles: bool,
}

fn texto(r: &Path) -> String {
    r.to_string_lossy().into_owned()
}

/// rustyfiles con `que`.
pub fn con_el_gestor(exe: &Path, que: Que) -> Lanzamiento {
    let argumentos = match que {
        Que::Senalar(r) => vec![
            Argumento::Normal("--select".into()),
            Argumento::Normal(texto(r)),
        ],
        Que::Carpeta(r) => vec![Argumento::Normal(texto(r))],
    };
    Lanzamiento {
        programa: exe.to_path_buf(),
        argumentos,
        rustyfiles: true,
    }
}

/// El Explorador de Windows con `que`.
pub fn con_el_explorador(que: Que) -> Lanzamiento {
    let argumentos = match que {
        // Las comillas importan: sin ellas, una ruta con espacios llega
        // partida y abre la carpeta equivocada; con las de `arg` alrededor
        // de todo, abre «Documentos» y no señala nada.
        Que::Senalar(r) => vec![Argumento::Crudo(format!("/select,\"{}\"", texto(r)))],
        Que::Carpeta(r) => vec![Argumento::Normal(texto(r))],
    };
    Lanzamiento {
        programa: PathBuf::from("explorer.exe"),
        argumentos,
        rustyfiles: false,
    }
}

/// **Lo que se prueba, en orden**: rustyfiles (si se usa, `rustyfiles` es
/// su exe) y despues el Explorador.
pub fn plan(que: Que, rustyfiles: Option<&Path>) -> Vec<Lanzamiento> {
    let mut v = Vec::with_capacity(2);
    if let Some(exe) = rustyfiles {
        v.push(con_el_gestor(exe, que));
    }
    v.push(con_el_explorador(que));
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn local() -> PathBuf {
        PathBuf::from("L")
    }

    #[test]
    fn se_busca_donde_lo_deja_cada_instalador_en_orden() {
        let [ps1, velopack] = donde_se_instala(&local());
        assert_eq!(
            ps1,
            local()
                .join("Programs")
                .join("rustyfiles")
                .join("rustyfiles.exe")
        );
        assert_eq!(
            velopack,
            local()
                .join("rustyfiles")
                .join("current")
                .join("rustyfiles.exe")
        );
        // Los dos: manda el de install.ps1.
        assert_eq!(
            rustyfiles_instalado(Some(&local()), |_| true),
            Some(ps1.clone())
        );
        // Solo el de Velopack.
        assert_eq!(
            rustyfiles_instalado(Some(&local()), |r| r == velopack),
            Some(velopack.clone())
        );
        // Casos negativos: ninguno, o sin %LOCALAPPDATA%.
        assert_eq!(rustyfiles_instalado(Some(&local()), |_| false), None);
        assert_eq!(rustyfiles_instalado(None, |_| true), None);
    }

    #[test]
    fn el_ajuste_sin_tocar_vale_si_esta_instalado() {
        assert!(con_rustyfiles(None, true));
        assert!(interruptor(None, true));
        assert!(!interruptor(None, false));
        // Apagado a mano: nunca, aunque este.
        assert!(!con_rustyfiles(Some(false), true));
        // Encendido sin rustyfiles: el Explorador (el interruptor se ve
        // encendido, que es lo elegido).
        assert!(!con_rustyfiles(Some(true), false));
        assert!(interruptor(Some(true), false));
        assert!(con_rustyfiles(Some(true), true));
    }

    #[test]
    fn rustyfiles_senala_con_select_y_la_ruta_aparte() {
        let exe = PathBuf::from(r"C:\L\Programs\rustyfiles\rustyfiles.exe");
        let f = Path::new(r"C:\Obra 2\plano final.pdf");
        let p = plan(Que::Senalar(f), Some(&exe));
        assert_eq!(p.len(), 2, "rustyfiles y, si falla, el Explorador");
        assert_eq!(p[0].programa, exe);
        assert!(p[0].rustyfiles);
        assert_eq!(
            p[0].argumentos,
            vec![
                Argumento::Normal("--select".into()),
                Argumento::Normal(r"C:\Obra 2\plano final.pdf".into())
            ]
        );
        assert_eq!(p[1].programa, PathBuf::from("explorer.exe"));
        assert!(!p[1].rustyfiles);
        assert_eq!(
            p[1].argumentos,
            vec![Argumento::Crudo(
                r#"/select,"C:\Obra 2\plano final.pdf""#.into()
            )]
        );
    }

    #[test]
    fn una_carpeta_va_sola_como_argumento() {
        let exe = PathBuf::from(r"C:\r\rustyfiles.exe");
        let d = Path::new(r"C:\Mis capturas");
        let p = plan(Que::Carpeta(d), Some(&exe));
        assert_eq!(
            p[0].argumentos,
            vec![Argumento::Normal(r"C:\Mis capturas".into())]
        );
        assert_eq!(
            p[1].argumentos,
            vec![Argumento::Normal(r"C:\Mis capturas".into())]
        );
        // Caso negativo: sin rustyfiles, solo el Explorador.
        let p = plan(Que::Carpeta(d), None);
        assert_eq!(p.len(), 1);
        assert!(!p[0].rustyfiles);
    }
}
