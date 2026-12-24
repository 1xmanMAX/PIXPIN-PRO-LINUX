//! **Lo que la Mesa de Windows toma de su ventana**, hecho en Linux.
//!
//! En Windows la Mesa vive dentro de `ventana_chat` y usa de alli el
//! fichero de un mensaje, el aviso de refrescar, los iconos de tipo, el
//! portapapeles de `pindesk_codec`, los comentarios, la tabla nueva de
//! `pedidos` y el asistente. Aqui va lo mismo con lo de Linux (arboard,
//! `xdg-open`, el reloj del sistema), para que los archivos de la Mesa se
//! copien de Windows casi sin tocar.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use pindesk_proyecto::{almacen, cuaderno};

/// La hora local en ms (la UTC mas el desfase del sistema).
pub(super) fn reloj_local_ms() -> i64 {
    super::reloj_ms() + pindesk_sistema::entorno::desfase_local_ms()
}

/// El separador decimal del idioma del sistema (`LC_NUMERIC`, `LANG`).
pub(super) fn separador_decimal() -> char {
    let idioma = ["LC_ALL", "LC_NUMERIC", "LANG"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|v| !v.is_empty())
        .unwrap_or_default();
    let punto = ["en", "ja", "ko", "zh", "hi", "C"];
    if idioma.is_empty() || punto.iter().any(|p| idioma.starts_with(p)) {
        '.'
    } else {
        ','
    }
}

/// En Linux no hay asistente (sin claves ni motores): lo de la IA queda
/// apagado con su aviso.
pub(super) fn hay_asistente() -> bool {
    false
}

/// Abre un enlace o un fichero con el programa del escritorio.
pub(super) fn abrir_fuera(ruta: &Path) -> std::io::Result<()> {
    std::process::Command::new("xdg-open")
        .arg(ruta)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
}

/// Copia texto al portapapeles del sistema (arboard).
pub(super) fn copiar_texto(t: &str) -> Option<()> {
    arboard::Clipboard::new().ok()?.set_text(t.to_owned()).ok()
}

/// El texto del portapapeles del sistema, si lo hay.
pub(super) fn leer_texto() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

/// Los ficheros copiados en el gestor de archivos.
pub(super) fn ficheros_copiados() -> Vec<PathBuf> {
    arboard::Clipboard::new()
        .ok()
        .and_then(|mut c| c.get().file_list().ok())
        .unwrap_or_default()
}

/// La imagen copiada (de un recorte, de otro programa), en PNG.
pub(super) fn foto_copiada() -> Option<Vec<u8>> {
    let i = arboard::Clipboard::new().ok()?.get_image().ok()?;
    let img = image::RgbaImage::from_raw(i.width as u32, i.height as u32, i.bytes.into_owned())?;
    let mut png = std::io::Cursor::new(Vec::new());
    img.write_to(&mut png, image::ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

// --- Refrescar --------------------------------------------------------------

/// Lo hecho en otro hilo (un trabajo de la Mesa, la sincronizacion) pide
/// releer: la ventana lo mira en su latido.
pub(super) static REFRESCAR: AtomicBool = AtomicBool::new(false);

pub(super) fn refrescar() {
    REFRESCAR.store(true, Ordering::SeqCst);
}

/// Si alguien pidio releer (y lo deja apagado).
pub(crate) fn tomar_refrescar() -> bool {
    REFRESCAR.swap(false, Ordering::SeqCst)
}

// --- Ficheros de los mensajes ----------------------------------------------

fn ruta_del_mensaje(raiz: &Path, proyecto: &str, m: &cuaderno::Mensaje) -> Option<PathBuf> {
    let relativa = m.ruta.as_deref().filter(|r| !r.is_empty())?;
    let ruta = pindesk_proyecto::vista::ruta_real(raiz, proyecto, relativa)?;
    Some(pindesk_proyecto::vista::con_la_extension_del_nombre(
        raiz, ruta, &m.nombre,
    ))
}

/// **El fichero de un mensaje que esta en el disco**: el de su `ruta` o, en
/// un lienzo sin `ruta`, su dibujo en `lienzos/`.
pub(crate) fn fichero_del_mensaje(
    raiz: &Path,
    proyecto: &str,
    m: &cuaderno::Mensaje,
) -> Option<PathBuf> {
    ruta_del_mensaje(raiz, proyecto, m)
        .filter(|r| r.is_file())
        .or_else(|| {
            let id = m
                .referencia
                .as_deref()
                .filter(|r| !r.is_empty() && m.clase == Some(cuaderno::Clase::Dibujo))?;
            Some(almacen::lienzo(raiz, proyecto, id)).filter(|r| r.is_file())
        })
}

/// La primera pagina de un PDF pintada: en Linux no hay visor de PDF, asi
/// que un PDF va con el logo de su tipo.
pub(super) fn pagina_de_pdf(_raiz: &Path, _pdf: &Path) -> Option<(PathBuf, u32, u32)> {
    None
}

// --- Iconos de tipo ---------------------------------------------------------

/// El logo del formato de un archivo (la «R» de Revit, la «W» de Word...),
/// como el del chat de Windows.
pub(super) mod icono_de_tipo {
    use pindesk_render::icono::archivo::TEXTO_OSCURO;
    use pindesk_render::{Color, Pintor, RectF};
    use pindesk_ui::logo_de_tipo as logo;

    /// Pinta el logo del tipo de `nombre` en `caja`.
    pub(crate) fn pintar(p: &Pintor, nombre: &str, caja: RectF) {
        let l = logo::de(nombre);
        let (r, g, b) = logo::rgb(&l);
        let letra = if l.texto_oscuro {
            TEXTO_OSCURO
        } else {
            Color::BLANCO
        };
        p.logo_de_archivo(caja, Color { r, g, b, a: 1.0 }, l.marca, &l.rotulo, letra);
    }

    /// El logo de `nombre` en el centro de `celda`, cuadrado: ocupa `parte`
    /// del lado menor.
    pub(crate) fn pintar_en_el_centro(p: &Pintor, nombre: &str, celda: RectF, parte: f32) {
        let lado = (celda.ancho.min(celda.alto) * parte).max(1.0);
        pintar(
            p,
            nombre,
            RectF {
                x: celda.x + (celda.ancho - lado) / 2.0,
                y: celda.y + (celda.alto - lado) / 2.0,
                ancho: lado,
                alto: lado,
            },
        );
    }
}

// --- Comentarios ------------------------------------------------------------

/// Quien escribe en este equipo: su nombre y su codigo de aparato.
pub(super) struct Quien {
    pub autor: String,
    pub aparato: String,
}

pub(super) fn quien(raiz: Option<&Path>) -> Quien {
    match raiz.and_then(|r| pindesk_proyecto::identidad::Identidad::leer_o_crear(r, "PC").ok()) {
        Some(i) => Quien {
            autor: i.yo.nombre,
            aparato: i.yo.id,
        },
        None => Quien {
            autor: "PC".into(),
            aparato: "pc".into(),
        },
    }
}

// --- La tabla nueva (exportar una vista a tabla) ----------------------------

/// El numero del siguiente mensaje de un proyecto: el mayor mas uno.
fn siguiente_numero_en(raiz: &Path, proyecto: &str) -> std::io::Result<i64> {
    match cuaderno::Cuaderno::leer_de(&almacen::carpeta(raiz, proyecto)) {
        Ok(c) => Ok(c.mensajes.iter().map(|m| m.numero).max().unwrap_or(0) + 1),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(1),
        Err(e) => Err(e),
    }
}

/// **Una tabla nueva en el chat `proyecto`** con unas filas de texto (la
/// primera, la cabecera si `cabecera`).
pub(super) fn nueva_tabla(
    raiz: &Path,
    proyecto: &str,
    aparato: &str,
    nombre: &str,
    filas: &[Vec<String>],
    cabecera: bool,
    ahora: i64,
) -> Result<cuaderno::Mensaje, String> {
    let t = tabla_de_filas(nombre, filas, cabecera, ahora);
    let nombre = t.nombre.clone();
    let documento = t.escribir().map_err(|e| e.to_string())?;
    let numero = siguiente_numero_en(raiz, proyecto).map_err(|e| e.to_string())?;
    let m = cuaderno::Mensaje::miniapp(
        pindesk_proyecto::tabla::MINIAPP,
        &nombre,
        &documento,
        &cuaderno::Sello {
            cuando: super::reloj_ms(),
            numero,
            aparato: aparato.to_string(),
            proyecto: proyecto.to_string(),
        },
    );
    cuaderno::anadir(&almacen::carpeta(raiz, proyecto), &m).map_err(|e| e.to_string())?;
    if let Err(e) = almacen::Indice::cambiar_ficha(raiz, proyecto, |f| {
        f.tocado = m.cuando;
        f.resumen = nombre.clone();
    }) {
        tracing::warn!(?e, "no se pudo subir el proyecto en la lista");
    }
    Ok(m)
}

fn tabla_de_filas(
    nombre: &str,
    filas: &[Vec<String>],
    cabecera: bool,
    ahora: i64,
) -> pindesk_proyecto::tabla::Tabla {
    use pindesk_proyecto::tabla::{EstiloDeCelda, Ref, Tabla, ref_a};
    let nombre = match nombre.trim() {
        "" => "Tabla",
        n => n,
    };
    let mut t = Tabla {
        nombre: nombre.to_string(),
        tocado: ahora,
        ..Default::default()
    };
    for (f, fila) in filas.iter().enumerate().take(5000) {
        for (c, texto) in fila.iter().enumerate().take(200) {
            let r = Ref {
                columna: c as u32,
                fila: f as u32,
            };
            let texto = texto.trim();
            let valor = if f == 0 && cabecera {
                texto.to_string()
            } else {
                como_numero(texto).unwrap_or_else(|| texto.to_string())
            };
            t.poner(r, &valor);
            if f == 0 && cabecera && !texto.is_empty() {
                t.estilos.insert(
                    ref_a(r),
                    EstiloDeCelda {
                        n: true,
                        ..Default::default()
                    },
                );
            }
        }
    }
    let columnas = filas.iter().map(Vec::len).max().unwrap_or(0).min(200);
    for c in 0..columnas {
        let letras = filas
            .iter()
            .filter_map(|f| f.get(c))
            .map(|s| s.trim().chars().count())
            .max()
            .unwrap_or(0);
        let ancho = (letras as u32 * 8 + 16).clamp(64, 320);
        if ancho > 88 {
            t.anchos.insert(
                ref_a(Ref {
                    columna: c as u32,
                    fila: 0,
                })
                .trim_end_matches(|c: char| c.is_ascii_digit())
                .to_string(),
                ancho,
            );
        }
    }
    t
}

/// **Un numero escrito como en un papel**, en la forma que entiende la hoja
/// (`1250.5`): con miles con espacio, punto o coma («1 250», «1.250,50»,
/// «1,250.50»), signo y moneda delante. `None` si no es un numero (un
/// codigo como «R-1» o una fecha se quedan como texto). Con un solo
/// separador seguido de 3 cifras, son miles («1.250» = 1250), como lo leeria
/// una persona en una tabla de costos.
pub(super) fn como_numero(s: &str) -> Option<String> {
    let t = s
        .trim()
        .trim_start_matches(['$', '€', 'S', '/', '.'])
        .trim();
    let t: String = t
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{a0}')
        .collect();
    let (signo, t) = match t.strip_prefix('-') {
        Some(r) => ("-", r.to_string()),
        None => ("", t),
    };
    if t.is_empty()
        || !t
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
        || !t.starts_with(|c: char| c.is_ascii_digit())
    {
        return None;
    }
    let ultimo = t.rfind(['.', ',']);
    let limpio = match ultimo {
        None => t.clone(),
        Some(i) => {
            let sep = t.as_bytes()[i] as char;
            let otros = t.matches(['.', ',']).count();
            let decimales = t.len() - i - 1;
            let mezcla = t.contains('.') && t.contains(',');
            if mezcla || (otros == 1 && decimales != 3) {
                // El ultimo es el decimal; los demas, miles.
                let (ent, dec) = t.split_at(i);
                let ent: String = ent.chars().filter(char::is_ascii_digit).collect();
                format!("{ent}.{}", &dec[1..])
            } else if t.matches(sep).count() == otros {
                // Uno o varios del mismo con grupos de 3: miles.
                let grupos: Vec<&str> = t.split(sep).collect();
                if grupos[1..].iter().all(|g| g.len() == 3) {
                    grupos.concat()
                } else {
                    return None;
                }
            } else {
                return None;
            }
        }
    };
    limpio.parse::<f64>().ok().filter(|n| n.is_finite())?;
    let limpio = limpio.trim_start_matches('0');
    let limpio = if limpio.is_empty() || limpio.starts_with('.') {
        format!("0{limpio}")
    } else {
        limpio.to_string()
    };
    Some(format!("{signo}{limpio}"))
}

// --- El asistente -----------------------------------------------------------

/// **Lo de `pindesk_ia` que usa la IA de la Mesa**, sin motores: ese crate
/// tira de WinHTTP y DPAPI y no compila fuera de Windows. En Linux no hay
/// claves, asi que el proveedor dice que no esta y no se llama nunca.
pub(super) mod ia_linux {
    pub mod nube {
        /// Los proveedores del asistente (los mismos nombres que Windows).
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Proveedor {
            Claude,
            #[allow(dead_code)]
            DeepSeek,
        }
    }

    pub mod motor {
        /// Un motor del asistente: en Linux no hay ninguno.
        pub trait Motor: Send + Sync {}
    }

    pub mod filas_de_coleccion {
        use std::sync::Arc;
        use std::sync::atomic::AtomicBool;

        use pindesk_bases::ia::{
            CodigoDeFalloIa, Disponibilidad, FalloDeIa, PeticionDeIa, ProveedorDeIa,
        };

        use super::motor::Motor;

        type ElMotor = Box<dyn Fn() -> Option<Arc<dyn Motor>> + Send + Sync>;

        /// El proveedor de la IA de filas con el motor elegido (sin motor,
        /// cada pedido falla con «sin clave»).
        pub struct ProveedorConMotor {
            motor: ElMotor,
            estado: Box<dyn Fn() -> Disponibilidad + Send + Sync>,
            lee_pdf: bool,
            cancelado: Arc<AtomicBool>,
        }

        impl ProveedorConMotor {
            pub fn new(
                motor: impl Fn() -> Option<Arc<dyn Motor>> + Send + Sync + 'static,
                estado: impl Fn() -> Disponibilidad + Send + Sync + 'static,
                lee_pdf: bool,
            ) -> Self {
                ProveedorConMotor {
                    motor: Box::new(motor),
                    estado: Box::new(estado),
                    lee_pdf,
                    cancelado: Arc::default(),
                }
            }

            pub fn cancelador(&self) -> Arc<AtomicBool> {
                self.cancelado.clone()
            }
        }

        impl ProveedorDeIa for ProveedorConMotor {
            fn disponibilidad(&self) -> Disponibilidad {
                (self.estado)()
            }

            fn lee_pdf(&self) -> bool {
                self.lee_pdf
            }

            fn ve_imagenes(&self) -> bool {
                false
            }

            fn pedir(&self, _p: &PeticionDeIa) -> Result<String, FalloDeIa> {
                let _ = (self.motor)();
                Err(FalloDeIa::de(CodigoDeFalloIa::SinClave))
            }
        }
    }
}

/// El asistente de Windows (`asistente::nube`): en Linux no hay claves, asi
/// que la IA de la Mesa dice que falta la clave.
pub(super) mod nube {
    use std::path::Path;
    use std::sync::Arc;

    use super::ia_linux::nube::Proveedor;

    pub fn eleccion_reciente(_raiz: &Path) -> Proveedor {
        Proveedor::Claude
    }

    pub fn nombre_corto(p: Proveedor) -> &'static str {
        match p {
            Proveedor::Claude => "Claude",
            Proveedor::DeepSeek => "DeepSeek",
        }
    }

    pub fn motor(
        _p: Proveedor,
        _pensar: bool,
    ) -> Result<Arc<dyn super::ia_linux::motor::Motor>, String> {
        Err("sin asistente en Linux".into())
    }
}

/// Si el equipo no tiene ninguna red.
pub(super) fn sin_red() -> bool {
    false
}

/// **De donde viene lo que se abre desde una fila** (`crate::procedencia`
/// de Windows): en Linux los visores son los del escritorio y no llevan
/// barra, asi que solo se guarda para quien la quiera recoger.
pub(crate) mod de_la_fila {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use pindesk_bases::modelo::{IdBase, IdFila, IdProp, RefArchivo};

    const ESPERA: Duration = Duration::from_secs(60);

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) struct Procedencia {
        pub raiz: PathBuf,
        pub base: IdBase,
        pub nombre_base: String,
        pub fila: IdFila,
        pub nombre_fila: String,
        pub prop: Option<IdProp>,
        pub archivo: RefArchivo,
        /// El chat y el mensaje, si hay un chat que ensenar.
        pub en_el_chat: Option<(String, String)>,
        pub se_puede_quitar: bool,
    }

    impl Procedencia {
        /// «Clientes › Pepito».
        #[allow(dead_code)]
        pub fn rotulo(&self) -> String {
            format!("{} › {}", self.nombre_base, self.nombre_fila)
        }
    }

    struct Esperada {
        rutas: Vec<PathBuf>,
        desde: Instant,
        de: Procedencia,
    }

    static ESPERADAS: Mutex<Vec<Esperada>> = Mutex::new(Vec::new());

    /// **Se va a abrir un archivo desde una fila.**
    #[allow(dead_code)]
    pub(crate) fn esperar(rutas: &[PathBuf], de: Procedencia) {
        if let Ok(mut l) = ESPERADAS.lock() {
            l.retain(|e| e.desde.elapsed() < ESPERA && !e.rutas.iter().any(|r| rutas.contains(r)));
            l.push(Esperada {
                rutas: rutas.to_vec(),
                desde: Instant::now(),
                de,
            });
        }
    }

    /// Lo dicho de `ruta`, una sola vez.
    #[allow(dead_code)]
    pub(crate) fn tomar(ruta: &Path) -> Option<Procedencia> {
        let mut l = ESPERADAS.lock().ok()?;
        l.retain(|e| e.desde.elapsed() < ESPERA);
        let i = l.iter().position(|e| e.rutas.iter().any(|r| r == ruta))?;
        Some(l.remove(i).de)
    }
}
