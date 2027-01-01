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
    /// Abrir la galeria de capturas (la ventana).
    AbrirGaleria,
    /// Abrir la carpeta de las capturas en el gestor de ficheros.
    AbrirCarpetaGaleria,
    /// Abrir la ventana de PinDesk: los proyectos y su chat.
    AbrirPinDesk,
    /// Abrir el panel de la bandeja (el clic izquierdo en el icono).
    AbrirPanel,
    /// Abrir el fichero de ajustes (`pindesk.toml`).
    AbrirAjustes,
    /// Ajustes › Voz y dictado (la voz de PinDesk y el dictado).
    AbrirVoz,
    /// Capturar dentro de tantos segundos (para menus que se cierran al
    /// mover el raton).
    CapturarEn(u32),
    /// Ocultar los pines, o volver a ensenarlos si ya estaban ocultos.
    OcultarPines,
    /// Cerrar todos los pines.
    CerrarPines,
    /// Capturar la pantalla entera y abrirla ya con el lapiz.
    AnotarPantalla,
    /// Capturar con la zona de la vez anterior ya elegida.
    CapturarUltima,
    /// El cuentagotas: copiar el color de un punto de la pantalla.
    Cuentagotas,
    /// Que los clics atraviesen los pines (o vuelvan a pararse en ellos).
    DejarPasarClics,
    /// Callar el atajo de capturar (para jugar o presentar), o devolverlo.
    SilenciarAtajos,
    /// Abrir la bandeja temporal: lo capturado y lo soltado, a mano.
    BandejaTemporal,
    /// Abrir la bandeja temporal, o cerrarla si ya esta abierta (el clic en
    /// la pestana del borde).
    AlternarBandejaTemporal,
    /// Sacar la pestana de la bandeja en el borde de la pantalla.
    AbrirPestana,
    /// Una de las funciones de la pestana Funciones (como en Windows).
    Funcion(pindesk_ui::funciones::Funcion),
    /// Abrir para dibujar el lienzo (chat, referencia).
    AbrirLienzo(String, String),
    /// Llevar un archivo a una base de la Mesa (el «Enviar a una base» de
    /// Windows): la Mesa pregunta a cual y que hacer con el.
    AUnaBase(PathBuf),
    /// Abrir una base de datos en la Mesa (su id y, si viene, la vista):
    /// `pindesk base <id> [--vista V]` o `pindesk pindesk://base/<id>?vista=<V>`.
    AbrirBase(String, Option<String>),
    /// El menu del clic derecho de la pestana de la bandeja.
    MenuPestana,
    /// Armar o soltar «Agrupar capturas» (la tanda de la bandeja).
    AgruparCapturas,
    /// Vaciar la bandeja temporal (lo fijado se queda).
    LimpiarBandeja,
    /// Abrir la ventana de Sincronizar.
    AbrirSincronizar,
    /// Sincronizar ahora con todos los aparatos, sin abrir nada.
    SincronizarYa,
    /// Cerrar PinDesk.
    Salir,
}

/// Las ordenes sin argumentos y su palabra (en la linea de comandos y en
/// el enchufe).
const PALABRAS: [(&str, Orden); 25] = [
    ("capturar", Orden::Capturar),
    ("menu-pestana", Orden::MenuPestana),
    ("agrupar-capturas", Orden::AgruparCapturas),
    ("limpiar-bandeja", Orden::LimpiarBandeja),
    ("copiar-pantalla", Orden::CapturarYCopiar),
    ("pinear-portapapeles", Orden::PinearPortapapeles),
    ("galeria", Orden::AbrirGaleria),
    ("carpeta", Orden::AbrirCarpetaGaleria),
    ("abrir", Orden::AbrirPinDesk),
    ("panel", Orden::AbrirPanel),
    ("ajustes", Orden::AbrirAjustes),
    ("voz", Orden::AbrirVoz),
    ("ocultar-pines", Orden::OcultarPines),
    ("cerrar-pines", Orden::CerrarPines),
    ("anotar", Orden::AnotarPantalla),
    ("ultima-zona", Orden::CapturarUltima),
    ("color", Orden::Cuentagotas),
    ("dejar-pasar", Orden::DejarPasarClics),
    ("silenciar-atajos", Orden::SilenciarAtajos),
    ("bandeja-temporal", Orden::BandejaTemporal),
    ("alternar-bandeja", Orden::AlternarBandejaTemporal),
    ("pestana", Orden::AbrirPestana),
    ("sincronizar", Orden::AbrirSincronizar),
    ("sincronizar-ya", Orden::SincronizarYa),
    ("salir", Orden::Salir),
];

impl Orden {
    /// Si congela la pantalla: lo que se abrio para pedirla (el panel, el
    /// menu de la bandeja) tiene que haberse ido antes, o saldria.
    pub fn mira_la_pantalla(&self) -> bool {
        matches!(
            self,
            Orden::Capturar
                | Orden::CapturarYCopiar
                | Orden::AnotarPantalla
                | Orden::CapturarUltima
                | Orden::Cuentagotas
        )
    }

    /// La linea que viaja por el enchufe (una orden por linea).
    pub fn a_linea(&self) -> String {
        match self {
            Orden::Pinear(ruta) => format!("pinear {}", ruta.display()),
            Orden::CapturarEn(s) => format!("capturar-en {s}"),
            Orden::Funcion(f) => format!("funcion {}", f.nombre()),
            Orden::AbrirLienzo(p, r) => format!("lienzo {p} {r}"),
            Orden::AUnaBase(ruta) => format!("a-una-base {}", ruta.display()),
            Orden::AbrirBase(id, None) => format!("base {id}"),
            Orden::AbrirBase(id, Some(v)) => format!("base {id} {v}"),
            otra => PALABRAS
                .iter()
                .find(|(_, o)| o == otra)
                .map(|(p, _)| p.to_string())
                .unwrap_or_default(),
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
            ("pinear", Some(r)) if !r.is_empty() => Orden::Pinear(PathBuf::from(r)),
            ("a-una-base", Some(r)) if !r.is_empty() => Orden::AUnaBase(PathBuf::from(r)),
            ("base", Some(r)) => {
                let mut partes = r.split(' ');
                let id = partes.next().filter(|s| id_valido(s))?;
                let vista = partes.next().filter(|s| id_valido(s));
                Orden::AbrirBase(id.to_string(), vista.map(str::to_string))
            }
            ("capturar-en", Some(r)) => Orden::CapturarEn(r.parse().ok().filter(|s| *s <= 60)?),
            ("funcion", Some(r)) => Orden::Funcion(funcion(r)?),
            ("lienzo", Some(r)) => {
                let (p, r) = r.split_once(' ')?;
                Orden::AbrirLienzo(p.to_string(), r.to_string())
            }
            (c, None) => palabra(c)?,
            _ => return None,
        })
    }
}

/// La funcion que se llama `nombre` (`Funcion::nombre`).
pub fn funcion(nombre: &str) -> Option<pindesk_ui::funciones::Funcion> {
    pindesk_ui::funciones::Funcion::TODAS
        .into_iter()
        .find(|f| f.nombre() == nombre)
}

fn palabra(p: &str) -> Option<Orden> {
    PALABRAS
        .iter()
        .find(|(x, _)| *x == p)
        .map(|(_, o)| o.clone())
}

/// Lo que pide la linea de comandos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pedido {
    /// Sin argumentos (el lanzador del menu de aplicaciones): la ventana de
    /// PinDesk, arrancando la app si no corre.
    Arrancar,
    /// `--bandeja` (el arranque al entrar en la sesion): solo el icono, sin
    /// abrir nada; si ya corre, no hace nada.
    EnLaBandeja,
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
    if let Some(o) = palabra(primero.trim_start_matches("--")) {
        return solo(o);
    }
    match primero.as_str() {
        "capturar-en" | "--capturar-en" => match args.get(1).and_then(|s| s.parse::<u32>().ok()) {
            Some(s) if args.len() == 2 && s <= 60 => {
                Ok(Pedido::Ordenes(vec![Orden::CapturarEn(s)]))
            }
            _ => Err("uso: pindesk capturar-en <segundos, hasta 60>".into()),
        },
        "pinear" | "--pinear" if args.len() > 1 => Ok(pinear(&args[1..], actual)),
        "pinear" | "--pinear" => Err("uso: pindesk pinear <imagen>...".into()),
        "a-una-base" | "--a-una-base" if args.len() > 1 => Ok(Pedido::Ordenes(
            args[1..]
                .iter()
                .map(|r| Orden::AUnaBase(actual.join(r)))
                .collect(),
        )),
        "a-una-base" | "--a-una-base" => Err("uso: pindesk a-una-base <archivo>...".into()),
        "base" | "--base" => {
            let id = args.get(1).filter(|s| id_valido(s));
            let vista = match (args.get(2).map(String::as_str), args.get(3)) {
                (Some("--vista"), Some(v)) if id_valido(v) && args.len() == 4 => Some(v.clone()),
                (None, _) => None,
                _ => return Err("uso: pindesk base <id> [--vista V]".into()),
            };
            match id {
                Some(id) => Ok(Pedido::Ordenes(vec![Orden::AbrirBase(id.clone(), vista)])),
                None => Err("uso: pindesk base <id> [--vista V]".into()),
            }
        }
        e if e.starts_with("pindesk://") && args.len() == 1 => match de_enlace(e) {
            Some(o) => Ok(Pedido::Ordenes(vec![o])),
            None => Err(format!("no se entiende el enlace «{e}»")),
        },
        "funcion" | "--funcion" => match args.get(1).and_then(|n| funcion(n)) {
            Some(f) if args.len() == 2 => Ok(Pedido::Ordenes(vec![Orden::Funcion(f)])),
            _ => Err(format!(
                "uso: pindesk funcion <{}>",
                pindesk_ui::funciones::Funcion::TODAS
                    .map(|f| f.nombre())
                    .join("|")
            )),
        },
        "--bandeja" | "bandeja" if args.len() == 1 => Ok(Pedido::EnLaBandeja),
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
  pindesk                       Abre la ventana de PinDesk (los chats),
                                arrancando la app si no corre
  pindesk --bandeja             Arranca solo en la bandeja (al entrar en la sesion)
  pindesk abrir                 Abre la ventana de PinDesk: los chats
  pindesk panel                 Abre el panel de la bandeja
  pindesk capturar              Elegir una zona y anotarla: Intro copia, Ctrl+P
                                pinea, Ctrl+M al chat, Ctrl+S guarda en Imagenes
  pindesk anotar                La pantalla entera, para dibujar encima
  pindesk ultima-zona           Captura con la zona de la vez anterior
  pindesk bandeja-temporal      La bandeja temporal: lo capturado y lo soltado
  pindesk color                 Cuentagotas: copia el color de un punto
  pindesk copiar-pantalla       Copia la pantalla entera sin preguntar
  pindesk pinear <imagen>       Deja una imagen flotando encima de todo
  pindesk pinear-portapapeles   Deja flotando la imagen del portapapeles
  pindesk a-una-base <archivo>  Lleva un archivo a una base de datos de Mesa
  pindesk base <id> [--vista V] Abre esa base de datos en la Mesa (o su enlace pindesk://base/...)
  pindesk capturar-en <s>       Captura dentro de <s> segundos
  pindesk galeria               Abre la galeria de capturas
  pindesk carpeta               Abre la carpeta de las capturas
  pindesk ocultar-pines         Oculta los pines (otra vez: los vuelve a ensenar)
  pindesk cerrar-pines          Cierra todos los pines
  pindesk dejar-pasar           Los clics atraviesan los pines (otra vez: no)
  pindesk silenciar-atajos      Calla el atajo de capturar (otra vez: lo devuelve)
  pindesk funcion <nombre>      Abre una de las Funciones: grabar, lienzo,
                                cuaderno-lienzo, tareas, timeline, horario,
                                galeria, figuras, cuadernos, color
  pindesk sincronizar           Sincronizar con el movil y otros equipos
  pindesk sincronizar-ya        Sincroniza ahora con todos, sin abrir nada
  pindesk ajustes               Abre pindesk.toml
  pindesk salir                 Cierra PinDesk

En X11 el atajo de fabrica es Ctrl+Alt+X (el de [atajos] region en
pindesk.toml). En Wayland, asigna «pindesk capturar» a un atajo en los
ajustes de teclado de tu escritorio.
";

/// Un id de base o de vista: letras y cifras, como lo comprueba Windows.
fn id_valido(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric())
}

/// **`pindesk://base/<id>?vista=<id>`** (el que copia «Copiar enlace a la
/// vista»): abrir esa base en la Mesa.
fn de_enlace(e: &str) -> Option<Orden> {
    let resto = e.strip_prefix("pindesk://base/")?;
    let (id, consulta) = resto.split_once('?').unwrap_or((resto, ""));
    let id = id.trim_end_matches('/');
    if !id_valido(id) {
        return None;
    }
    let vista = consulta
        .split('&')
        .find_map(|par| par.strip_prefix("vista="))
        .filter(|v| id_valido(v))
        .map(str::to_string);
    Some(Orden::AbrirBase(id.to_string(), vista))
}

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
            Orden::AbrirCarpetaGaleria,
            Orden::AbrirPinDesk,
            Orden::AbrirPanel,
            Orden::AbrirAjustes,
            Orden::AbrirVoz,
            Orden::CapturarEn(3),
            Orden::OcultarPines,
            Orden::CerrarPines,
            Orden::AnotarPantalla,
            Orden::CapturarUltima,
            Orden::Cuentagotas,
            Orden::DejarPasarClics,
            Orden::SilenciarAtajos,
            Orden::Funcion(pindesk_ui::funciones::Funcion::Tareas),
            Orden::Funcion(pindesk_ui::funciones::Funcion::CuadernoDelLienzo),
            Orden::AbrirLienzo("p-1".into(), "abc".into()),
            Orden::AbrirSincronizar,
            Orden::SincronizarYa,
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
        assert_eq!(
            de_argumentos(&args(&["--bandeja"]), Path::new("/")),
            Ok(Pedido::EnLaBandeja)
        );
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

    #[test]
    fn el_enlace_de_una_vista_abre_su_base() {
        assert_eq!(
            de_enlace("pindesk://base/ab12?vista=v9"),
            Some(Orden::AbrirBase("ab12".into(), Some("v9".into())))
        );
        assert_eq!(
            de_enlace("pindesk://base/ab12"),
            Some(Orden::AbrirBase("ab12".into(), None))
        );
        assert_eq!(de_enlace("pindesk://base/a.b"), None);
        let o = Orden::AbrirBase("ab12".into(), Some("v9".into()));
        assert_eq!(Orden::de_linea(&o.a_linea()), Some(o));
    }
}
