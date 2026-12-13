//! **La app para el agente** (Android 0.225–0.228): lo que hacen las filas
//! de `pindesk_ia::la_app`.
//!
//! ## La app legible (Android `a1642fd5`)
//!
//! - **El arbol de la pantalla** ([`arbol`]): en Android sale de la
//!   semantica de Compose y de las vistas. **En el PC la interfaz es
//!   Direct2D propio**: ni el chat ni los visores tienen controles de
//!   Windows, asi que UI Automation solo veria un lienzo vacio por ventana.
//!   Por eso el arbol se arma **del estado de la app**: las ventanas de este
//!   proceso de delante a atras (`colocacion::ventanas_del_proceso`, que ya
//!   vienen en orden Z), lo que cada una dice que es (el registro de
//!   `grupos_ventanas`: el lector y su documento, el lienzo, la nota; el
//!   chat y su proyecto de `al_frente`; la seccion de `ventana_ajustes`) y
//!   lo guardado (la lista de chats, los ultimos mensajes del abierto). Cada
//!   nodo lleva lo que se hace al pulsarlo, que es un pedido de los de
//!   siempre (abrir ese chat, ese mensaje, ese documento) y no un clic en
//!   unas coordenadas: no se rompe si la ventana cambia de tamano.
//! - **El mapa** (`pindesk_frase::mapa`): las pantallas, las secciones de
//!   Ajustes y lo de dentro (chats, documentos, listas), con lo oculto en la
//!   edicion fuera.
//! - **Ir en la app**: el sitio del mapa que pide el objetivo, con Jev
//!   (`pindesk_typesafe::en_la_app`, una peticion) si hay clave y su
//!   interruptor «Ir rápido por la app»; si no, las reglas del mapa. Dice
//!   cuanto tardo: «Hecho en 0,4 s · 1 paso de Jev».
//! - **Buscar en otros documentos** (`pindesk_frase::otros_documentos`):
//!   lee el texto de los otros documentos del chat sin abrirlos.
//!
//! El arbol, pulsar e ir solo con «Dejar que el agente maneje la app»
//! (`[agente] manejar`, [`filtrar`]).
//!
//! ## Todo lo de la app (Android `9407ed83`)
//!
//! [`chats`] (crear, renombrar, borrar y compartir chats; escribir,
//! reenviar, mover, fijar, copiar y borrar mensajes; tarjetas de Anki),
//! [`horario`] (consultar, añadir, cambiar y quitar clases) y el estado de
//! la cuenta. Lo que borra, mueve o comparte pregunta antes, en el idioma de
//! la app. Lo que ya tenia herramienta se deja: `grabar_voz`,
//! `transcribir_audio` (pasar a texto), `comprimir_pdf`, `leer_documento`,
//! `anotar_documento`, `sincronizar_movil`, `capturar_*`… En el PC no hay
//! chats archivados (la lista no los aparta), ni escaner con la camara, ni
//! «unirse con un codigo» fuera de Sincronizar: esas no se ofrecen.

pub(crate) mod chats;
mod horario;

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Instant;

use pindesk_frase::arbol::{Accion as AccionDelArbol, Arbol, Nodo};
use pindesk_frase::mapa::{self, Documento, Fuentes, Ir, Mapa};
use pindesk_ia::acciones::AccionApp;
use pindesk_ia::la_app as h;
use pindesk_proyecto::almacen;
use pindesk_proyecto::cuaderno::{Clase, Cuaderno};
use pindesk_store::{Catalogo, Ubicacion};
use serde_json::{Value, json};

use super::acciones::Mandar;
use crate::grupos_ventanas::Clase as ClaseDeVentana;

/// Lo que necesitan estas herramientas.
pub struct Contexto<'a> {
    pub ubicacion: &'a Ubicacion,
    pub idioma: pindesk_store::Idioma,
    pub mandar: &'a Mandar,
    pub confirmar: &'a dyn Fn(&str) -> bool,
    /// Por donde va (la burbuja o la hoja de la pildora).
    pub avisar: &'a dyn Fn(&str),
    pub parar: &'a AtomicBool,
}

impl Contexto<'_> {
    fn raiz(&self) -> &Path {
        self.ubicacion.raiz()
    }
}

/// **Hace una herramienta de la tabla.** `Ok`: lo que se le dice al modelo.
pub fn hacer(a: &AccionApp, cx: &Contexto) -> Result<String, String> {
    let args = &a.pedido;
    if h::DE_MANEJAR.contains(&a.herramienta) && !manejar(cx.ubicacion) {
        return Err(
            "el usuario apagó «Dejar que el agente maneje la app» (Ajustes › Asistente): usa las herramientas de abrir de siempre"
                .into(),
        );
    }
    match a.herramienta {
        h::ARBOL => Ok(arbol(cx).para_el_modelo(pindesk_frase::arbol::MAX_LETRAS)),
        h::PULSAR => pulsar(texto_de(args, "elemento").unwrap_or_default(), cx),
        h::MAPA => {
            let m = Mapa::nuevo(fuentes(cx), &ve);
            let tipo = texto_de(args, "tipo").and_then(mapa::Tipo::de);
            let consulta = texto_de(args, "consulta").unwrap_or_default();
            // Los documentos que salen, para «ábrelo» o «el segundo».
            apuntar_hallados(
                m.buscar(consulta, tipo, mapa::MAXIMO)
                    .into_iter()
                    .filter_map(|d| match d.ir {
                        Ir::Documento(r) if Path::new(&r).is_file() => {
                            Some((d.nombre, Abrir::Fichero(r)))
                        }
                        _ => None,
                    })
                    .collect(),
            );
            Ok(m.consultar(consulta, tipo, mapa::MAXIMO))
        }
        h::IR => ir_en_la_app(texto_de(args, "objetivo").unwrap_or_default(), cx),
        h::OTROS => otros_documentos(args, cx),
        h::ESTADO_CUENTA => Ok(estado_de_la_cuenta()),
        h::TRADUCIR => {
            let idioma = texto_de(args, "idioma").unwrap_or("español");
            let t = crate::agente_global::traducir_lo_que_se_ve(
                cx.ubicacion,
                cx.idioma,
                idioma,
                cx.parar,
                cx.avisar,
            )?;
            Ok(format!(
                "Esta es la traducción; contesta con ella tal cual, sin repetirla ni resumirla:\n\n{t}"
            ))
        }
        h::DELEGAR => {
            let tarea = texto_de(args, "tarea").ok_or("falta la tarea")?;
            crate::agente_global::delegar_al_chat(tarea).map(|r| {
                format!("{r} (lo hace el asistente del chat «Asistente» en segundo plano; dilo así, corto)")
            })
        }
        h::ABRIR_DOCUMENTO => abrir_hallado(texto_de(args, "cual").unwrap_or_default(), cx),
        x if h::DEL_HORARIO.contains(&x) => horario::hacer(x, args, cx),
        x => chats::hacer(x, args, cx),
    }
}

/// **El estado de la cuenta**, en una linea y sin nada secreto (ni la sesion
/// ni claves).
fn estado_de_la_cuenta() -> String {
    let f = pindesk_cuenta::ficha();
    let mut s = match &f.cuenta {
        Some(c) => format!(
            "Cuenta: {} ({}).",
            c.nombre.clone().unwrap_or_else(|| c.email.clone()),
            c.email
        ),
        None if pindesk_cuenta::falta_entrar() => "Sin entrar en la cuenta de PinDesk.".into(),
        None => "Esta versión no usa cuenta.".into(),
    };
    if let Some(l) = &f.licencia {
        s.push_str(&format!(
            " Plan: {}",
            format!("{:?}", l.plan).to_lowercase()
        ));
        if let Some(h) = l.hasta
            && let Some(fecha) = pindesk_ia::fechas::fecha_y_hora(h, super::desfase_local_ms())
        {
            s.push_str(&format!(" hasta {fecha}"));
        }
        s.push('.');
    }
    if let Some(c) = f.cupo {
        s.push_str(&format!(
            " Cupo del asistente hoy: quedan {} de {}.",
            c.quedan, c.total
        ));
    }
    s
}

fn texto_de<'a>(args: &'a Value, campo: &str) -> Option<&'a str> {
    args.get(campo)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Lo que se ve en esta edicion (el catalogo de funciones).
fn ve(f: &str) -> bool {
    pindesk_cuenta::ve(f)
}

/// Si «Dejar que el agente maneje la app» esta encendido (de serie, si).
fn manejar(u: &Ubicacion) -> bool {
    pindesk_store::cargar(u)
        .map(|a| a.agente.manejar)
        .unwrap_or(true)
}

/// **Las de la app que se ensenan este turno**: las de manejar, solo con
/// «Dejar que el agente maneje la app»; buscar en otros documentos, solo con
/// los visores en esta edicion.
pub fn filtrar(herramientas: Vec<pindesk_ia::Herramienta>) -> Vec<pindesk_ia::Herramienta> {
    if herramientas.iter().all(|x| !h::es_de_la_app(&x.nombre)) {
        return herramientas;
    }
    let manejar = crate::oscuro::ubicacion()
        .map(|u| manejar(&u))
        .unwrap_or(true);
    // Lo de una funcion oculta en esta edicion ni se ofrece (Android:
    // `AccionDePantalla.funcion`).
    use pindesk_cuenta::ids;
    let puede = |f: &str| pindesk_cuenta::puede(f);
    let (visores, chats, horario, anki) = (
        puede(ids::VISORES),
        puede(ids::CHATS),
        puede(ids::HORARIO),
        puede(ids::ANKI),
    );
    herramientas
        .into_iter()
        .filter(|x| {
            let n = x.nombre.as_str();
            (manejar || !h::DE_MANEJAR.contains(&n))
                && (visores || n != h::OTROS)
                && (chats || !h::DE_LOS_CHATS.contains(&n))
                && (horario || !h::DEL_HORARIO.contains(&n))
                && (anki || n != h::ANKI)
                // Delegar al chat, solo desde la pildora: el chat no se
                // delega a si mismo.
                && (n != h::DELEGAR || crate::agente_global::abierta())
        })
        .collect()
}

fn mandar(cx: &Contexto, pedido: Value) -> Result<(), String> {
    match (cx.mandar)(&pedido.to_string()) {
        pindesk_shell::mensajero::respuesta::ACEPTADO => Ok(()),
        _ => Err("PinDesk no aceptó el pedido".into()),
    }
}

// ---------------------------------------------------------------------------
// El arbol de la pantalla

/// Cuantos chats y mensajes se ensenan de una ventana.
const CHATS_EN_EL_ARBOL: usize = 25;
const MENSAJES_EN_EL_ARBOL: usize = 12;

/// Lo que se ve de un mensaje: su nombre o el principio de su texto.
pub(crate) fn visible(m: &pindesk_proyecto::cuaderno::Mensaje) -> String {
    if !m.nombre.trim().is_empty() {
        return m.nombre.trim().to_string();
    }
    let t = m
        .texto
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or_default();
    t.chars().take(80).collect()
}

/// El rol de un mensaje en el arbol.
fn rol_de(m: &pindesk_proyecto::cuaderno::Mensaje) -> &'static str {
    match m.clase {
        Some(Clase::Nota) | None => "nota",
        Some(Clase::Imagen) => "foto",
        Some(Clase::Archivo) | Some(Clase::Pagina) => "archivo",
        Some(Clase::Voz) => "voz",
        Some(Clase::Dibujo) => "lienzo",
        Some(Clase::MiniApp) => "miniapp",
        _ => "mensaje",
    }
}

/// Los nodos de un chat abierto: sus ultimos mensajes.
fn nodos_del_chat(raiz: &Path, id: &str) -> Vec<Nodo> {
    let Ok(c) = Cuaderno::leer_de(&almacen::carpeta(raiz, id)) else {
        return Vec::new();
    };
    let mut v: Vec<&pindesk_proyecto::cuaderno::Mensaje> = c
        .mensajes
        .iter()
        .filter(|m| !m.en_buzon && !pindesk_proyecto::cuaderno::es_de_sistema(m))
        .collect();
    v.sort_by_key(|m| m.cuando);
    let desde = v.len().saturating_sub(MENSAJES_EN_EL_ARBOL);
    v[desde..]
        .iter()
        .map(|m| {
            let mut n = Nodo::nuevo(format!("mensaje:{}", m.id), rol_de(m), visible(m)).con_accion(
                AccionDelArbol::AbrirMensaje {
                    proyecto: id.to_string(),
                    codigo: m.id.clone(),
                },
            );
            if m.fijado {
                n = n.con_estado("fijado");
            }
            n
        })
        .collect()
}

/// **El arbol de la pantalla**, de lo que la app sabe de sus ventanas.
pub fn arbol(cx: &Contexto) -> Arbol {
    let raiz = cx.raiz();
    let textos = Catalogo::nuevo(cx.idioma);
    let delante = pindesk_shell::colocacion::de_delante();
    let registradas = crate::grupos_ventanas::abiertas();
    let chat = crate::al_frente::chat();
    let ajustes = crate::ventana_ajustes::abierta();
    let mut ventanas = Vec::new();
    for hw in pindesk_shell::colocacion::ventanas_del_proceso() {
        if !pindesk_shell::colocacion::es_principal(hw) {
            continue;
        }
        let titulo = pindesk_shell::colocacion::titulo(hw);
        let mut v = Nodo::nuevo(format!("ventana:{hw}"), "ventana", titulo.clone())
            .con_accion(AccionDelArbol::Traer(hw));
        if hw == delante {
            v = v.con_estado("delante, con el foco");
        }
        let mut hijos = Vec::new();
        if let Some((_, proyecto)) = chat.as_ref().filter(|(c, _)| *c == hw) {
            v.rol = "ventana del chat".into();
            match proyecto {
                Some((id, nombre)) => {
                    hijos.push(
                        Nodo::nuevo(format!("chat:{id}"), "chat", nombre.clone())
                            .con_estado("abierto")
                            .con_hijos(nodos_del_chat(raiz, id)),
                    );
                }
                None => {
                    let indice = almacen::Indice::leer(raiz);
                    let lista: Vec<Nodo> = indice
                        .ordenadas()
                        .into_iter()
                        .take(CHATS_EN_EL_ARBOL)
                        .map(|f| {
                            Nodo::nuevo(format!("chat:{}", f.id), "chat", f.nombre.clone())
                                .con_accion(AccionDelArbol::AbrirChat {
                                    id: f.id.clone(),
                                    nombre: f.nombre.clone(),
                                })
                        })
                        .collect();
                    hijos.push(
                        Nodo::nuevo("lista:chats", "lista de chats", "")
                            .con_estado(format!("{} chats", indice.proyectos.len()))
                            .con_hijos(lista),
                    );
                }
            }
        } else if let Some((_, seccion)) = ajustes.filter(|(a, _)| *a == hw) {
            v.rol = "ventana de Ajustes".into();
            hijos = crate::ventana_ajustes::secciones(&textos)
                .into_iter()
                .map(|(id, t)| {
                    let n = Nodo::nuevo(format!("seccion:{id}"), "seccion", t)
                        .con_accion(AccionDelArbol::Ajustes(id.to_string()));
                    if id == seccion {
                        n.con_estado("abierta")
                    } else {
                        n
                    }
                })
                .collect();
        } else if let Some((clase, _)) = registradas.iter().find(|(_, w)| *w == hw) {
            match clase {
                ClaseDeVentana::Lector { ruta } => {
                    v.rol = "lector".into();
                    let nombre = ruta
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    hijos.push(
                        Nodo::nuevo(
                            format!("doc:{}", ruta.display()),
                            "documento",
                            nombre.clone(),
                        )
                        .con_estado(mapa::tipo_de(&nombre))
                        .con_estado("abierto"),
                    );
                }
                ClaseDeVentana::Lienzo {
                    proyecto,
                    referencia,
                } => {
                    v.rol = "lienzo".into();
                    let chat = almacen::Indice::leer(raiz)
                        .buscar(proyecto)
                        .map(|f| f.nombre.clone())
                        .unwrap_or_default();
                    hijos.push(
                        Nodo::nuevo(format!("lienzo:{referencia}"), "lienzo", v.texto.clone())
                            .con_estado(format!("del chat «{chat}»")),
                    );
                }
                ClaseDeVentana::Nota { .. } => v.rol = "editor de notas".into(),
                // Los pines no se apuntan como ventanas (los lleva su gestor).
                ClaseDeVentana::Pin { .. } => {}
            }
        }
        ventanas.push(v.con_hijos(hijos));
    }
    let mut a = Arbol { ventanas };
    a.numerar();
    a
}

/// **Pulsa un nodo del arbol**: lo que hace es un pedido de los de siempre.
fn pulsar(que: &str, cx: &Contexto) -> Result<String, String> {
    let a = arbol(cx);
    let Some(n) = a.buscar(que) else {
        return Err(format!(
            "no hay ningún «{que}» en la pantalla; mira primero arbol_de_la_pantalla"
        ));
    };
    let Some(accion) = n.accion.clone() else {
        return Err(format!(
            "«{}» ({}) no se puede pulsar: es solo para leer",
            n.texto, n.rol
        ));
    };
    hacer_accion(&accion, cx)?;
    Ok(format!("Hecho: {} «{}».", n.rol, n.texto))
}

/// Hace lo de un nodo.
fn hacer_accion(a: &AccionDelArbol, cx: &Contexto) -> Result<(), String> {
    match a {
        AccionDelArbol::Traer(hw) => {
            pindesk_shell::overlay::VentanaOverlay::restaurar_de_hwnd(
                windows::Win32::Foundation::HWND(*hw as *mut _),
            );
            Ok(())
        }
        AccionDelArbol::AbrirChat { id, .. } => mandar(
            cx,
            json!({"pindesk": 1, "accion": "ventana_principal", "proyecto": id}),
        ),
        AccionDelArbol::AbrirMensaje { proyecto, codigo } => mandar(
            cx,
            json!({"pindesk": 1, "accion": "abrir", "que": {"tipo": "mensaje", "proyecto": proyecto, "codigo": codigo}}),
        ),
        AccionDelArbol::AbrirDocumento(ruta) => mandar(
            cx,
            json!({"pindesk": 1, "accion": "abrir", "que": {"tipo": "fichero", "ruta": ruta}}),
        ),
        AccionDelArbol::Ajustes(s) => ir(&Ir::Ajustes(s.clone()), cx),
        AccionDelArbol::Ventana(v) => ir(&Ir::Ventana(v.clone()), cx),
    }
}

// ---------------------------------------------------------------------------
// Lo que se acaba de encontrar (Android `d4e17f85`, `DocumentosHallados`)

/// Como se abre un documento encontrado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Abrir {
    Fichero(String),
    Mensaje { proyecto: String, codigo: String },
}

/// Los documentos que dijo la ultima busqueda (el mapa, otros documentos,
/// filtrar), para «ábrelo», «el segundo» o «ese PDF».
static HALLADOS: std::sync::Mutex<Vec<(pindesk_frase::agente::Hallado, Abrir)>> =
    std::sync::Mutex::new(Vec::new());

/// **Apunta lo encontrado** (lo de antes se olvida). Vacio no borra: una
/// busqueda sin documentos no hace olvidar los de antes.
pub(crate) fn apuntar_hallados(v: Vec<(String, Abrir)>) {
    if v.is_empty() {
        return;
    }
    if let Ok(mut g) = HALLADOS.lock() {
        *g = v
            .into_iter()
            .map(|(nombre, a)| {
                let tipo = mapa::tipo_de(&nombre).to_string();
                (pindesk_frase::agente::Hallado { nombre, tipo }, a)
            })
            .collect();
    }
}

fn abrir_hallado(cual: &str, cx: &Contexto) -> Result<String, String> {
    let v = HALLADOS.lock().map(|g| g.clone()).unwrap_or_default();
    let solo: Vec<pindesk_frase::agente::Hallado> = v.iter().map(|(h, _)| h.clone()).collect();
    let i = match pindesk_frase::agente::elegir_hallado(&solo, cual) {
        Ok(i) => i,
        // Un fallo, no un «hecho»: el modelo (y la pildora) lo dicen.
        Err(e) => return Err(format!("no abrí nada: {e}")),
    };
    let (h, a) = &v[i];
    let pedido = match a {
        Abrir::Fichero(r) => {
            json!({"pindesk": 1, "accion": "abrir", "que": {"tipo": "fichero", "ruta": r}})
        }
        Abrir::Mensaje { proyecto, codigo } => {
            json!({"pindesk": 1, "accion": "abrir", "que": {"tipo": "mensaje", "proyecto": proyecto, "codigo": codigo}})
        }
    };
    mandar(cx, pedido)?;
    Ok(format!("Abierto «{}».", h.nombre))
}

// ---------------------------------------------------------------------------
// El mapa

/// Cuantos documentos de los chats van al mapa como mucho.
const DOCUMENTOS_EN_EL_MAPA: usize = 400;

/// La ruta de verdad del fichero de un mensaje en este PC.
pub(crate) fn ruta_de(
    raiz: &Path,
    proyecto: &str,
    m: &pindesk_proyecto::cuaderno::Mensaje,
) -> Option<PathBuf> {
    let r = m.ruta.as_deref().filter(|r| !r.is_empty())?;
    let ruta = pindesk_proyecto::vista::ruta_real(raiz, proyecto, r)?;
    Some(pindesk_proyecto::vista::con_la_extension_del_nombre(
        raiz, ruta, &m.nombre,
    ))
}

/// **Los documentos de los chats**, lo mas nuevo antes.
pub(crate) fn documentos(raiz: &Path) -> Vec<Documento> {
    let mut v = Vec::new();
    for f in almacen::Indice::leer(raiz).proyectos {
        if f.es_asistente() {
            continue;
        }
        let Ok(c) = Cuaderno::leer_de(&almacen::carpeta(raiz, &f.id)) else {
            continue;
        };
        for m in &c.mensajes {
            if m.en_buzon {
                continue;
            }
            let (tipo, ruta) = match m.clase {
                Some(Clase::Dibujo) => ("lienzo".to_string(), None),
                Some(Clase::Archivo | Clase::Pagina | Clase::Imagen) => {
                    let Some(r) = ruta_de(raiz, &f.id, m).filter(|r| r.is_file()) else {
                        continue;
                    };
                    let nombre = r
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();
                    (mapa::tipo_de(&nombre).to_string(), Some(r))
                }
                _ => continue,
            };
            let nombre = match &ruta {
                Some(r) if m.nombre.trim().is_empty() => r
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                _ => visible(m),
            };
            v.push(Documento {
                nombre,
                tipo,
                chat: Some(f.nombre.clone()),
                cuando: m.cuando,
                ruta: ruta.map(|r| r.display().to_string()),
            });
        }
    }
    v.sort_by_key(|d| std::cmp::Reverse(d.cuando));
    v.truncate(DOCUMENTOS_EN_EL_MAPA);
    v
}

/// **Lo de dentro de la app** para el mapa.
fn fuentes(cx: &Contexto) -> Fuentes {
    let raiz = cx.raiz();
    let textos = Catalogo::nuevo(cx.idioma);
    let chats = almacen::Indice::leer(raiz)
        .ordenadas()
        .into_iter()
        .filter(|f| !f.es_asistente())
        .map(|f| f.nombre.clone())
        .collect();
    let listas = crate::tareas::reunir(raiz)
        .0
        .iter()
        .map(|l| mapa::Lista {
            titulo: l.titulo.clone(),
            chat: Some(l.chat.clone()),
            pendientes: l.filas.iter().filter(|f| !f.hecha).count(),
        })
        .collect();
    Fuentes {
        chats,
        documentos: documentos(raiz),
        listas,
        secciones: crate::ventana_ajustes::secciones(&textos)
            .into_iter()
            .map(|(i, t)| (i.to_string(), t))
            .collect(),
    }
}

/// **Va a un sitio del mapa** con los pedidos de siempre.
fn ir(destino: &Ir, cx: &Contexto) -> Result<(), String> {
    let raiz = cx.raiz();
    match destino {
        Ir::Ventana(v) if v == "chats" => {
            mandar(cx, json!({"pindesk": 1, "accion": "ventana_principal"}))
        }
        Ir::Ventana(v) if v == "asistente" => {
            let id = almacen::Indice::leer(raiz)
                .proyectos
                .into_iter()
                .find(|f| f.es_asistente())
                .map(|f| f.id);
            mandar(
                cx,
                json!({"pindesk": 1, "accion": "ventana_principal", "proyecto": id}),
            )
        }
        Ir::Ventana(v) => mandar(cx, json!({"pindesk": 1, "accion": "ventana", "cual": v})),
        Ir::Chat(nombre) => {
            let fuente = super::acciones::FuenteDeLaApp::nueva(raiz);
            let chats = pindesk_ia::tareas::FuenteTareas::chats(&fuente);
            let c = pindesk_ia::tareas::buscar_chat(&chats, nombre)?;
            mandar(
                cx,
                json!({"pindesk": 1, "accion": "ventana_principal", "proyecto": c.id}),
            )
        }
        Ir::Documento(ruta) if Path::new(ruta).is_file() => mandar(
            cx,
            json!({"pindesk": 1, "accion": "abrir", "que": {"tipo": "fichero", "ruta": ruta}}),
        ),
        Ir::Documento(nombre) => Err(format!(
            "«{nombre}» no tiene archivo en este PC: ábrelo con abrir_por_nombre"
        )),
        Ir::Ajustes(s) => {
            if !crate::ventana_ajustes::ir_a_seccion(s) {
                return Err(format!("no hay ninguna sección de Ajustes «{s}»"));
            }
            mandar(
                cx,
                json!({"pindesk": 1, "accion": "ventana", "cual": "ajustes"}),
            )
        }
        Ir::Navegar | Ir::PorNombre(_) => {
            Err(format!("para ir ahí hace falta más: {}", destino.dicho()))
        }
    }
}

/// **Ir en la app**: el sitio que pide el objetivo (Jev, o las reglas del
/// mapa) y abrirlo, diciendo cuanto tardo.
fn ir_en_la_app(objetivo: &str, cx: &Contexto) -> Result<String, String> {
    if objetivo.is_empty() {
        return Err("falta el objetivo".into());
    }
    let inicio = Instant::now();
    let m = Mapa::nuevo(fuentes(cx), &ve);
    let candidatos: Vec<mapa::Destino> = m
        .buscar(objetivo, None, pindesk_typesafe::en_la_app::MAX_CANDIDATOS)
        .into_iter()
        .filter(|d| d.ir.directo())
        .collect();
    if candidatos.is_empty() {
        return Ok(format!(
            "No sé dónde está eso en PinDesk; no abrí nada.\n{}",
            m.consultar("", None, mapa::MAXIMO)
        ));
    }
    let mut pasos_de_jev = 0;
    let elegido = match crate::jev::para(cx.ubicacion, crate::jev::Funcion::EnLaApp) {
        Some(cliente) => {
            let renglones: Vec<String> = candidatos.iter().map(|d| d.renglon()).collect();
            let delante =
                pindesk_shell::colocacion::titulo(pindesk_shell::colocacion::de_delante());
            match pindesk_typesafe::en_la_app::elegir(&cliente, objetivo, &delante, &renglones) {
                Ok((e, _)) => {
                    pasos_de_jev = 1;
                    match e {
                        pindesk_typesafe::en_la_app::Eleccion::Ir(i) => Some(i),
                        pindesk_typesafe::en_la_app::Eleccion::Dudar(v) => {
                            let dudas: Vec<String> =
                                v.iter().map(|i| format!("- {}", renglones[*i])).collect();
                            return Ok(format!(
                                "No abrí nada: dudo entre estos sitios; elige tú (o pregunta al usuario):\n{}",
                                dudas.join("\n")
                            ));
                        }
                        pindesk_typesafe::en_la_app::Eleccion::Ninguno => None,
                    }
                }
                Err(e) => {
                    tracing::info!("jev: sin elegir el sitio de la app ({e}); por las reglas");
                    Some(0)
                }
            }
        }
        None => Some(0),
    };
    let Some(i) = elegido else {
        return Ok(format!(
            "Ninguno de los sitios del mapa parece ser ese; no abrí nada.\n{}",
            m.consultar(objetivo, None, 8)
        ));
    };
    let d = &candidatos[i];
    if cx.parar.load(std::sync::atomic::Ordering::SeqCst) {
        return Err("parado por el usuario".into());
    }
    ir(&d.ir, cx)?;
    let mut args = fluent_bundle::FluentArgs::new();
    args.set(
        "segundos",
        format!("{:.1}", inicio.elapsed().as_secs_f32()).replace('.', ","),
    );
    args.set("pasos", pasos_de_jev as i64);
    let hecho = Catalogo::nuevo(cx.idioma).t_args("agente-en-la-app-hecho", &args);
    (cx.avisar)(&hecho);
    Ok(format!(
        "Abierto {} «{}» ({hecho}).",
        d.tipo.nombre(),
        d.nombre
    ))
}

// ---------------------------------------------------------------------------
// Buscar en otros documentos

struct TextoDeDocumentos;

impl pindesk_frase::otros_documentos::Fuente for TextoDeDocumentos {
    fn texto(&self, d: &Documento) -> Option<String> {
        let ruta = PathBuf::from(d.ruta.as_ref()?);
        let unidades = super::documentos::leer_fichero(&ruta).ok()?;
        let mut s = String::new();
        for (i, u) in unidades.iter().enumerate() {
            s.push_str(&format!("[pág. {}]\n", u.pagina.unwrap_or(i as u32 + 1)));
            s.push_str(u.texto.trim());
            s.push_str("\n\n");
        }
        (!s.trim().is_empty()).then_some(s)
    }
}

fn otros_documentos(args: &Value, cx: &Contexto) -> Result<String, String> {
    let pregunta = texto_de(args, "pregunta").ok_or("falta qué buscar")?;
    // El documento de delante: el que se diga, o el titulo de la ventana.
    let delante = pindesk_shell::colocacion::titulo(pindesk_shell::colocacion::de_delante());
    let actual = texto_de(args, "documento")
        .map(str::to_string)
        .or_else(|| {
            crate::grupos_ventanas::abiertas()
                .into_iter()
                .find_map(|(c, _)| match c {
                    ClaseDeVentana::Lector { ruta } => {
                        ruta.file_name().map(|n| n.to_string_lossy().to_string())
                    }
                    _ => None,
                })
        })
        .or_else(|| (!delante.trim().is_empty()).then_some(delante));
    let docs = documentos(cx.raiz());
    let textos = Catalogo::nuevo(cx.idioma);
    let todos = |n: usize| {
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("n", n as i64);
        textos.t_args("agente-preg-otros-todos", &a)
    };
    let seguir = |mirados: &str, quedan: usize, chat: Option<&str>| {
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("mirados", mirados.to_string());
        a.set("n", quedan as i64);
        match chat {
            Some(c) => {
                a.set("chat", c.to_string());
                textos.t_args("agente-preg-otros-seguir-chat", &a)
            }
            None => textos.t_args("agente-preg-otros-seguir", &a),
        }
    };
    let r = pindesk_frase::otros_documentos::buscar(
        &docs,
        &TextoDeDocumentos,
        pregunta,
        actual.as_deref(),
        texto_de(args, "chat"),
        &pindesk_frase::otros_documentos::Preguntas {
            todos: &todos,
            seguir: &seguir,
        },
        cx.confirmar,
        &|nombre| {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("nombre", nombre.to_string());
            (cx.avisar)(&textos.t_args("agente-buscando-en", &a));
        },
    );
    // Los documentos donde estaba, para «ábrelo».
    let mut vistos = std::collections::BTreeSet::new();
    apuntar_hallados(
        r.hallazgos
            .iter()
            .filter(|h| vistos.insert(h.documento.clone()))
            .filter_map(|h| {
                let d = docs.iter().find(|d| d.nombre == h.documento)?;
                Some((d.nombre.clone(), Abrir::Fichero(d.ruta.clone()?)))
            })
            .collect(),
    );
    Ok(r.texto)
}
