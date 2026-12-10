//! **La memoria de las clases, en este PC** (12-nov-2026, puerto de
//! `guardados/MemoriaEnElTelefono.kt`, `PreguntarALaClase` y `ApuntesEnPdf.kt`
//! de Android v0.206). La logica es de `pindesk_proyecto::memoria_clase`;
//! aqui, donde se guarda, el servidor y los apuntes:
//!
//! - **Se guarda aparte**, en `<datos>/memoria-de-clases/<id de la nota>.json`
//!   (el mismo JSON que Android): no viaja dentro del mensaje, asi el resumen
//!   de sincronizar y la fusion no cambian.
//! - **Por el servidor de PinDesk** (`POST /v1/memoria`, su propio cupo), con
//!   la sesion de la cuenta ([`super::al_servidor`]).
//! - **«Memoria de la clase»** en «Estudiar la clase» ([`empezar`]): hace lo
//!   que falta de la memoria (en su hilo, guardando cada paso) y deja en el
//!   chat de la grabacion **los apuntes en PDF** (el resumen de la clase,
//!   cada seccion con sus minutos, su captura y sus puntos).
//! - **`preguntar_a_la_clase`** ([`contestar`]): el asistente le pregunta a
//!   una grabacion del chat y contesta con los minutos exactos.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use pindesk_proyecto::cuaderno::{Cuaderno, Mensaje};
use pindesk_proyecto::memoria_clase::{self as mc, Fallo, Memoria};
use serde_json::Value;

/// Lo mas que se espera a pasar los apuntes a PDF.
const TOPE_PDF: Duration = Duration::from_secs(90);

fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join("memoria-de-clases")
}

fn fichero(raiz: &Path, id: &str) -> PathBuf {
    let limpio: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    carpeta(raiz).join(format!("{limpio}.json"))
}

/// La memoria guardada de una nota (vacia si no hay).
pub fn leer(raiz: &Path, id: &str) -> Memoria {
    std::fs::read_to_string(fichero(raiz, id))
        .map(|s| mc::de_json(&s))
        .unwrap_or_default()
}

fn guardar(raiz: &Path, id: &str, m: &Memoria) {
    let f = fichero(raiz, id);
    let _ = std::fs::create_dir_all(carpeta(raiz));
    let tmp = f.with_extension("json.tmp");
    if std::fs::write(&tmp, mc::a_json(m)).is_ok() {
        let _ = std::fs::rename(&tmp, &f);
    }
}

/// **`/v1/memoria`**: el texto de la respuesta; sin red, sin cupo o el
/// servidor ocupado, un fallo que se reintenta; sin sesion o con la funcion
/// cerrada, uno definitivo.
fn preguntar(servidor: &super::al_servidor::Servidor, cuerpo: &Value) -> Result<String, Fallo> {
    let fallo = |m: &str, definitivo: bool| Fallo {
        mensaje: m.into(),
        definitivo,
    };
    match servidor.post("/v1/memoria", cuerpo) {
        None => Err(fallo("sin conexion con el servidor de PinDesk", false)),
        Some((200, cuerpo)) => {
            let t = mc::texto_de(&cuerpo);
            if t.trim().is_empty() {
                Err(fallo("el servidor contesto vacio", false))
            } else {
                Ok(t)
            }
        }
        Some((401 | 403, _)) => Err(fallo(
            "la memoria de las clases no esta disponible para esta cuenta",
            true,
        )),
        Some((429, _)) => Err(fallo(
            "se acabo el cupo de hoy de la memoria de las clases",
            false,
        )),
        Some((c, _)) => Err(fallo(&format!("el servidor fallo ({c})"), false)),
    }
}

/// La nota de voz `id` del chat `proyecto`.
fn nota(raiz: &Path, proyecto: &str, id: &str) -> Result<Mensaje, String> {
    let c = Cuaderno::leer_de(&pindesk_proyecto::almacen::carpeta(raiz, proyecto))
        .map_err(|e| e.to_string())?;
    c.mensajes
        .into_iter()
        .rev()
        .find(|m| m.id == id)
        .ok_or_else(|| "esa grabacion ya no esta en el chat".into())
}

fn titulo_de(m: &Mensaje) -> String {
    let n = m.nombre.trim();
    let n = n.rsplit_once('.').map_or(n, |(a, _)| a).trim();
    if !n.is_empty() {
        n.to_string()
    } else if !m.texto.trim().is_empty() {
        m.texto.trim().chars().take(60).collect()
    } else {
        format!("Clase {}", mc::marca(m.duracion_ms))
    }
}

/// **Hace lo que falta de la memoria** de la nota (bloquea: en su hilo).
fn hacer_memoria(
    raiz: &Path,
    m: &Mensaje,
    al_avance: &mut dyn FnMut(usize, usize),
    parar: &dyn Fn() -> bool,
) -> Result<Memoria, String> {
    let t = m
        .transcripcion
        .as_deref()
        .filter(|t| !t.trim().is_empty())
        .ok_or("la grabacion aun no se paso a texto")?;
    let servidor = super::al_servidor::Servidor::con_sesion()
        .ok_or("entra con tu cuenta de PinDesk para hacer la memoria (Ajustes → Cuenta)")?;
    let lineas = mc::lineas(t);
    let fin = mc::construir(
        &titulo_de(m),
        &leer(raiz, &m.id),
        &lineas,
        m.duracion_ms,
        &mut |c| preguntar(&servidor, c),
        &mut |mem| guardar(raiz, &m.id, mem),
        al_avance,
        parar,
    );
    match fin.error {
        Some(e) if fin.memoria.vacia() => Err(e),
        Some(e) => {
            tracing::info!(%e, faltan = fin.faltan, "memoria de la clase: a medias");
            Ok(fin.memoria)
        }
        None => Ok(fin.memoria),
    }
}

/// **Los apuntes en PDF**, en el chat de la grabacion: el mensaje nuevo.
fn apuntes(
    raiz: &Path,
    proyecto: &str,
    m: &Mensaje,
    memoria: &Memoria,
    idioma: pindesk_store::Idioma,
) -> Result<Mensaje, String> {
    if memoria.vacia() {
        return Err("primero hay que crear la memoria de la clase".into());
    }
    let textos = pindesk_store::Catalogo::nuevo(idioma);
    // Las capturas de la clase, con su minuto (en el chat de la grabacion).
    let c =
        Cuaderno::leer_de(&pindesk_proyecto::almacen::carpeta(raiz, proyecto)).unwrap_or_default();
    let por_id: HashMap<&str, &Mensaje> = c.mensajes.iter().map(|x| (x.id.as_str(), x)).collect();
    let capturas: Vec<(i64, PathBuf)> = pindesk_proyecto::clase::capturas_de(&m.resto)
        .into_iter()
        .filter_map(|(ms, id)| {
            let x = por_id.get(id.as_str())?;
            Some((
                ms,
                crate::ventana_chat::fichero_del_mensaje(raiz, proyecto, x)?,
            ))
        })
        .collect();
    let titulo = titulo_de(m);
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("duracion", mc::marca(m.duracion_ms));
    let t = mc::TextosApuntes {
        subtitulo: textos.t_args("memoria-apuntes-sub", &args),
        resumen: textos.t("memoria-resumen-de-la-clase"),
    };
    let html = mc::apuntes_html(&titulo, memoria, &t, &|desde, hasta| {
        let f = mc::captura_del_tramo(&capturas, desde, hasta)?;
        let bytes = std::fs::read(f).ok()?;
        let mime = if pindesk_docs::extension(&f.to_string_lossy()) == "png" {
            "image/png"
        } else {
            "image/jpeg"
        };
        Some(format!(
            "data:{mime};base64,{}",
            pindesk_ia::base64::codificar(&bytes)
        ))
    });
    let temporal = pindesk_web::imprimir::temporal();
    pindesk_web::imprimir::html_a_pdf(
        &html,
        &temporal,
        pindesk_web::imprimir::Hoja {
            ancho: 8.27,
            alto: 11.69,
            horizontal: false,
        },
        TOPE_PDF,
    )
    .map_err(|e| format!("no salieron los apuntes en PDF: {e}"))?;
    let bytes = std::fs::read(&temporal).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&temporal);
    let bytes = bytes?;
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("titulo", titulo);
    let nombre = pindesk_ia::artefactos::nombre_limpio(
        &textos.t_args("memoria-apuntes-nombre", &a),
        Some("pdf"),
    );
    let numero =
        crate::ventana_chat::siguiente_numero_en(raiz, proyecto).map_err(|e| e.to_string())?;
    crate::ventana_chat::adjuntar_con_pie(
        raiz,
        proyecto,
        super::chat::APARATO,
        &nombre,
        &bytes,
        numero,
        "",
        // **Contesta a su clase** (Android 29-nov-2026): asi es de ella y se
        // va con ella al borrarla, como un comentario suyo.
        Some(m.id.clone()),
    )
    .map_err(|e| format!("no se pudo dejar los apuntes en el chat: {e}"))
}

// ---------------------------------------------------------------------------
// «Memoria de la clase» en «Estudiar la clase»

/// Como va la memoria de cada nota (para el boton).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Estado {
    Haciendo { hechos: usize, total: usize },
    Lista,
    Fallo(String),
}

static ESTADOS: Mutex<Option<HashMap<String, Estado>>> = Mutex::new(None);
static PARAR: AtomicBool = AtomicBool::new(false);

fn poner(id: &str, e: Estado) {
    ESTADOS
        .lock()
        .unwrap_or_else(|x| x.into_inner())
        .get_or_insert_with(HashMap::new)
        .insert(id.to_string(), e);
}

/// Como va la de `id`, si se pidio.
pub fn estado(id: &str) -> Option<Estado> {
    ESTADOS.lock().ok()?.as_ref()?.get(id).cloned()
}

/// **Si se ofrece**: con sesion y la funcion abierta (el servidor dice la
/// ultima palabra).
pub fn disponible() -> bool {
    super::al_servidor::memoria_disponible()
}

/// **Hace la memoria y los apuntes** de la nota `id` del chat `proyecto`, en
/// su hilo. Si ya se esta haciendo, nada.
pub fn empezar(raiz: &Path, proyecto: &str, id: &str, idioma: pindesk_store::Idioma) {
    if matches!(estado(id), Some(Estado::Haciendo { .. })) {
        return;
    }
    poner(
        id,
        Estado::Haciendo {
            hechos: 0,
            total: 0,
        },
    );
    let id_de_fuera = id.to_string();
    let (raiz, proyecto, id) = (raiz.to_path_buf(), proyecto.to_string(), id.to_string());
    PARAR.store(false, Ordering::Relaxed);
    let lanzado = std::thread::Builder::new()
        .name("memoria-de-la-clase".into())
        .spawn(move || {
            // Los apuntes se pasan a PDF con WebView2: COM en este hilo.
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let hecho = nota(&raiz, &proyecto, &id).and_then(|m| {
                let memoria = hacer_memoria(
                    &raiz,
                    &m,
                    &mut |hechos, total| poner(&id, Estado::Haciendo { hechos, total }),
                    &|| PARAR.load(Ordering::Relaxed),
                )?;
                apuntes(&raiz, &proyecto, &m, &memoria, idioma)
            });
            match hecho {
                Ok(_) => {
                    poner(&id, Estado::Lista);
                    crate::ventana_chat::refrescar();
                }
                Err(e) => {
                    tracing::warn!(%e, "memoria de la clase: no salio");
                    poner(&id, Estado::Fallo(e));
                }
            }
        });
    if lanzado.is_err() {
        poner(&id_de_fuera, Estado::Fallo("no se pudo empezar".into()));
    }
}

// ---------------------------------------------------------------------------
// preguntar_a_la_clase

/// **Contesta una pregunta sobre una grabacion del chat** (`clase`: su
/// nombre o fecha; sin ella, la ultima pasada a texto), con los minutos.
pub fn contestar(
    raiz: &Path,
    chat: &[Mensaje],
    clase: Option<&str>,
    pregunta: &str,
) -> Result<String, String> {
    use pindesk_ia::artefactos::al_plano::llano;
    let grabaciones: Vec<&Mensaje> = chat
        .iter()
        .rev()
        .filter(|m| {
            m.transcripcion
                .as_deref()
                .is_some_and(|t| !t.trim().is_empty())
        })
        .collect();
    if grabaciones.is_empty() {
        return Err("en este chat no hay ninguna clase ni reunion grabada y pasada a texto".into());
    }
    let m = match clase {
        Some(c) => {
            let q = llano(c);
            grabaciones
                .iter()
                .find(|m| llano(&titulo_de(m)).contains(&q) || llano(&m.texto).contains(&q))
                .copied()
                .ok_or_else(|| {
                    format!(
                        "no encuentro la grabacion «{c}»; hay: {}",
                        grabaciones
                            .iter()
                            .take(10)
                            .map(|m| titulo_de(m))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })?
        }
        None => grabaciones[0],
    };
    let servidor = super::al_servidor::Servidor::con_sesion()
        .ok_or("no hay sesion de PinDesk en este equipo (Ajustes → Cuenta)")?;
    let t = m.transcripcion.as_deref().unwrap_or_default();
    let cuerpo =
        mc::pedido_de_pregunta(&titulo_de(m), &leer(raiz, &m.id), &mc::lineas(t), pregunta);
    let texto = preguntar(&servidor, &cuerpo).map_err(|e| e.mensaje)?;
    let minutos: Vec<String> = mc::minutos_de(&texto).into_iter().map(mc::marca).collect();
    Ok(format!(
        "De «{}» ({}): {texto}{}",
        titulo_de(m),
        mc::marca(m.duracion_ms),
        if minutos.is_empty() {
            String::new()
        } else {
            format!(
                "\n(Minutos citados: {}. El usuario los abre en «Estudiar la clase».)",
                minutos.join(", ")
            )
        }
    ))
}
