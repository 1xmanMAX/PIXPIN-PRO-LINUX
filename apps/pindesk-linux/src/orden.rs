//! Las ordenes que entiende PinDesk, vengan de la linea de comandos, de la
//! bandeja, del atajo o de otra copia de `pindesk` por el enchufe de la
//! instancia unica. Logica pura: se prueba sin pantalla.

use std::path::PathBuf;

/// Lo que se le puede pedir a la app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Orden {
    /// Abrir la captura: elegir zona y luego copiar, pinear o guardar.
    Capturar,
    /// Capturar la pantalla entera y copiarla sin preguntar.
    CapturarYCopiar,
    /// Dejar flotando la imagen del portapapeles.
    PinearPortapapeles,
    /// Dejar flotando una imagen del disco.
    Pinear(PathBuf),
    /// Abrir la carpeta de la galeria en el gestor de ficheros.
    AbrirGaleria,
    /// Cerrar PinDesk.
    Salir,
}

impl Orden {
    /// La linea que viaja por el enchufe (una orden por linea).
    pub fn a_linea(&self) -> String {
        match self {
            Orden::Capturar => "capturar".into(),
            Orden::CapturarYCopiar => "copiar-pantalla".into(),
            Orden::PinearPortapapeles => "pinear-portapapeles".into(),
            Orden::Pinear(ruta) => format!("pinear {}", ruta.display()),
            Orden::AbrirGaleria => "galeria".into(),
            Orden::Salir => "salir".into(),
        }
    }

    /// Entiende una linea del enchufe. `None` si no es una orden.
    pub fn de_linea(linea: &str) -> Option<Orden> {
        let linea = linea.trim_end_matches(['\r', '\n']);
        let (cabeza, resto) = match linea.split_once(' ') {
            Some((c, r)) => (c, Some(r)),
            None => (linea, None),
        };
        Some(match (cabeza, resto) {
            ("capturar", None) => Orden::Capturar,
            ("copiar-pantalla", None) => Orden::CapturarYCopiar,
            ("pinear-portapapeles", None) => Orden::PinearPortapapeles,
            ("pinear", Some(r)) if !r.is_empty() => Orden::Pinear(PathBuf::from(r)),
            ("galeria", None) => Orden::AbrirGaleria,
            ("salir", None) => Orden::Salir,
            _ => return None,
        })
    }
}

/// Lo que pide la linea de comandos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pedido {
    /// Sin argumentos: arrancar (o, si ya corre, no hacer nada).
    Arrancar,
    /// Ordenes para la app (arrancandola si no corre).
    Ordenes(Vec<Orden>),
    Ayuda,
    Version,
}

/// Entiende los argumentos (sin el nombre del programa). `actual` es la
/// carpeta de trabajo, para que `pindesk pinear foto.png` funcione desde
/// cualquier sitio aunque la app que lo reciba viva en otra carpeta.
/// Una orden `Pinear` por ruta, cada una hecha absoluta.
fn pinear(rutas: &[String], actual: &std::path::Path) -> Pedido {
    // `join` con una ruta absoluta la deja como esta.
    Pedido::Ordenes(
        rutas
            .iter()
            .map(|r| Orden::Pinear(actual.join(r)))
            .collect(),
    )
}

pub fn de_argumentos(args: &[String], actual: &std::path::Path) -> Result<Pedido, String> {
    let Some(primero) = args.first() else {
        return Ok(Pedido::Arrancar);
    };
    let solo = |o: Orden| {
        if args.len() == 1 {
            Ok(Pedido::Ordenes(vec![o]))
        } else {
            Err(format!("«{primero}» no lleva mas argumentos"))
        }
    };
    match primero.as_str() {
        "capturar" | "--capturar" => solo(Orden::Capturar),
        "copiar-pantalla" | "--copiar-pantalla" => solo(Orden::CapturarYCopiar),
        "pinear-portapapeles" | "--pinear-portapapeles" => solo(Orden::PinearPortapapeles),
        "galeria" | "--galeria" => solo(Orden::AbrirGaleria),
        "salir" | "--salir" => solo(Orden::Salir),
        "pinear" | "--pinear" if args.len() > 1 => Ok(pinear(&args[1..], actual)),
        "pinear" | "--pinear" => Err("uso: pindesk pinear <imagen>...".into()),
        "-h" | "--help" | "ayuda" => Ok(Pedido::Ayuda),
        "-V" | "--version" => Ok(Pedido::Version),
        // «Abrir con PinDesk» del gestor de ficheros (`Exec=pindesk %F`):
        // rutas sueltas, que se pinean.
        _ if args.iter().all(|a| actual.join(a).is_file()) => Ok(pinear(args, actual)),
        otro => Err(format!(
            "orden desconocida: «{otro}» (prueba pindesk --help)"
        )),
    }
}

/// El texto de `pindesk --help`.
pub const AYUDA: &str = "\
PinDesk para Linux: capturas, pines flotantes y galeria.

Uso:
  pindesk                       Arranca en la bandeja (si ya corre, no hace nada)
  pindesk capturar              Elegir una zona: Intro copia, Ctrl+P pinea, Ctrl+S guarda
  pindesk copiar-pantalla       Copia la pantalla entera sin preguntar
  pindesk pinear <imagen>       Deja una imagen flotando encima de todo
  pindesk pinear-portapapeles   Deja flotando la imagen del portapapeles
  pindesk galeria               Abre la carpeta de las capturas
  pindesk salir                 Cierra PinDesk

En X11 el atajo de fabrica es Ctrl+Alt+X (el de [atajos] region en
pindesk.toml). En Wayland, asigna «pindesk capturar» a un atajo en los
ajustes de teclado de tu escritorio.
";

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::path::Path;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn cada_orden_va_y_vuelve_por_el_enchufe() {
        for o in [
            Orden::Capturar,
            Orden::CapturarYCopiar,
            Orden::PinearPortapapeles,
            Orden::Pinear(PathBuf::from("/home/ana/foto con espacios.png")),
            Orden::AbrirGaleria,
            Orden::Salir,
        ] {
            assert_eq!(Orden::de_linea(&format!("{}\n", o.a_linea())), Some(o));
        }
    }

    #[test]
    fn una_linea_rara_no_es_una_orden() {
        assert_eq!(Orden::de_linea(""), None);
        assert_eq!(Orden::de_linea("borrar todo"), None);
        assert_eq!(Orden::de_linea("pinear "), None);
        assert_eq!(Orden::de_linea("capturar ya"), None);
    }

    #[test]
    fn sin_argumentos_arranca() {
        assert_eq!(de_argumentos(&[], Path::new("/")), Ok(Pedido::Arrancar));
    }

    #[test]
    fn pinear_una_ruta_relativa_la_hace_absoluta() {
        assert_eq!(
            de_argumentos(&args(&["pinear", "a.png"]), Path::new("/home/ana")),
            Ok(Pedido::Ordenes(vec![Orden::Pinear(PathBuf::from(
                "/home/ana/a.png"
            ))]))
        );
        assert_eq!(
            de_argumentos(&args(&["pinear", "/tmp/b.png"]), Path::new("/home/ana")),
            Ok(Pedido::Ordenes(vec![Orden::Pinear(PathBuf::from(
                "/tmp/b.png"
            ))]))
        );
    }

    #[test]
    fn los_errores_se_dicen() {
        assert!(de_argumentos(&args(&["pinear"]), Path::new("/")).is_err());
        assert!(de_argumentos(&args(&["capturar", "x"]), Path::new("/")).is_err());
        assert!(de_argumentos(&args(&["volar"]), Path::new("/")).is_err());
        assert_eq!(
            de_argumentos(&args(&["--capturar"]), Path::new("/")),
            Ok(Pedido::Ordenes(vec![Orden::Capturar]))
        );
    }

    #[test]
    fn rutas_sueltas_se_pinean_como_abrir_con() {
        let dir = std::env::temp_dir().join("pindesk-linux-abrir-con");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.png"), b"").unwrap();
        std::fs::write(dir.join("b.png"), b"").unwrap();
        assert_eq!(
            de_argumentos(&args(&["a.png", "b.png"]), &dir),
            Ok(Pedido::Ordenes(vec![
                Orden::Pinear(dir.join("a.png")),
                Orden::Pinear(dir.join("b.png")),
            ]))
        );
        // Caso negativo: si una no existe, no se toma por fichero.
        assert!(de_argumentos(&args(&["a.png", "no-esta.png"]), &dir).is_err());
    }
}
