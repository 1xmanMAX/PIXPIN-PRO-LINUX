//! **Los chats y sus mensajes, para el agente** (Android `9407ed83`,
//! `AccionesDeLaApp` y `LoDelChat`): crear, renombrar, borrar y compartir
//! chats; escribir, reenviar, mover, fijar, copiar y borrar mensajes.
//!
//! Hace lo mismo que los botones del chat sobre lo guardado (el indice, los
//! cuadernos y sus adjuntos, con su marca de borrado para el movil) y
//! despues avisa a la ventana del chat para que relea
//! (`ventana_chat::refrescar`). Lo que borra, mueve o comparte pregunta
//! antes, en el idioma de la app.

use std::collections::BTreeSet;
use std::path::Path;

use pindesk_proyecto::almacen;
use pindesk_proyecto::cuaderno::{self, Clase, Cuaderno, Mensaje};
use pindesk_store::Catalogo;
use serde_json::{Value, json};

use super::{Contexto, mandar, texto_de, visible};

/// Como se dice «este chat» (sin tildes, en minusculas).
const ESTE: &[&str] = &[
    "este",
    "este chat",
    "esta",
    "aqui",
    "actual",
    "el actual",
    "el de ahora",
    "this",
    "this chat",
    "here",
    "current",
];

/// Como se dice «el ultimo».
const ULTIMO: &[&str] = &[
    "ultimo",
    "el ultimo",
    "la ultima",
    "ultima",
    "el ultimo mensaje",
    "last",
    "the last one",
    "last message",
];

fn si_no(args: &Value, campo: &str) -> Option<bool> {
    match args.get(campo)? {
        Value::Bool(b) => Some(*b),
        Value::String(s) => match pindesk_ia::acciones::normalizar(s.trim()).as_str() {
            "true" | "si" | "yes" => Some(true),
            "false" | "no" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

/// Un texto con sus argumentos, en el idioma de la app.
fn t(cx: &Contexto, clave: &str, args: &[(&str, String)]) -> String {
    let mut a = fluent_bundle::FluentArgs::new();
    for (k, v) in args {
        a.set(*k, v.clone());
    }
    Catalogo::nuevo(cx.idioma).t_args(clave, &a)
}

/// Lo que se le dice al modelo cuando falta algo: no se hizo nada y se
/// pregunta.
fn falta(que: &str) -> String {
    format!("No hice nada: falta información ({que}). Pregúntaselo al usuario en una frase.")
}

/// **El chat que dice `nombre`** («este» o nada: el abierto en la ventana
/// del chat). Con `con_guardados`, tambien «Mensajes guardados».
fn el_chat(
    cx: &Contexto,
    nombre: Option<&str>,
    con_guardados: bool,
) -> Result<pindesk_ia::tareas::Chat, String> {
    let fuente = crate::asistente::acciones::FuenteDeLaApp::nueva(cx.raiz());
    let chats = pindesk_ia::tareas::FuenteTareas::chats(&fuente);
    let q = nombre.map(|n| pindesk_ia::acciones::normalizar(n.trim()));
    let c = match q.as_deref() {
        None | Some("") => {
            abierto(&chats).ok_or_else(|| falta("qué chat: no hay ninguno abierto"))?
        }
        Some(q) if ESTE.contains(&q) => {
            abierto(&chats).ok_or_else(|| falta("qué chat: no hay ninguno abierto"))?
        }
        Some(_) => pindesk_ia::tareas::buscar_chat(&chats, nombre.unwrap_or_default())?.clone(),
    };
    if c.guardados && !con_guardados {
        return Err(falta(
            "qué chat: «Mensajes guardados» no se puede cambiar así",
        ));
    }
    Ok(c)
}

/// El chat abierto en la ventana del chat, si hay uno.
fn abierto(chats: &[pindesk_ia::tareas::Chat]) -> Option<pindesk_ia::tareas::Chat> {
    let (_, p) = crate::al_frente::chat()?;
    let (id, _) = p?;
    chats.iter().find(|c| c.id == id).cloned()
}

/// El chat donde escribir: el que diga, el abierto o «Mensajes guardados».
fn chat_para_escribir(
    cx: &Contexto,
    nombre: Option<&str>,
) -> Result<pindesk_ia::tareas::Chat, String> {
    if nombre.is_none() {
        let fuente = crate::asistente::acciones::FuenteDeLaApp::nueva(cx.raiz());
        let chats = pindesk_ia::tareas::FuenteTareas::chats(&fuente);
        if let Some(c) = abierto(&chats) {
            return Ok(c);
        }
        if let Some(c) = chats.into_iter().find(|c| c.guardados) {
            return Ok(c);
        }
    }
    el_chat(cx, nombre, true)
}

/// Los mensajes que se ven de un chat (sin los del sistema).
fn mensajes_de(raiz: &Path, id: &str) -> Vec<Mensaje> {
    Cuaderno::leer_de(&almacen::carpeta(raiz, id))
        .map(|c| {
            c.mensajes
                .into_iter()
                .filter(|m| !m.en_buzon && !cuaderno::es_de_sistema(m))
                .collect()
        })
        .unwrap_or_default()
}

/// **El mensaje que dice `consulta`** en el chat `id` (vacio o «el
/// ultimo»: el ultimo), de una de `clases` si se dan.
fn el_mensaje(
    raiz: &Path,
    id: &str,
    consulta: Option<&str>,
    clases: Option<&[Clase]>,
) -> Result<Mensaje, String> {
    let todos: Vec<Mensaje> = mensajes_de(raiz, id)
        .into_iter()
        .filter(|m| clases.is_none_or(|c| m.clase.as_ref().is_some_and(|x| c.contains(x))))
        .collect();
    if todos.is_empty() {
        return Err("en ese chat no hay nada así".into());
    }
    let q = consulta
        .map(|c| pindesk_ia::acciones::normalizar(c.trim()))
        .unwrap_or_default();
    if q.is_empty() || ULTIMO.contains(&q.as_str()) {
        return todos
            .into_iter()
            .max_by_key(|m| m.cuando)
            .ok_or_else(|| "en ese chat no hay nada".into());
    }
    let consulta = consulta.unwrap_or_default();
    let mut puntuados: Vec<(u32, &Mensaje)> = todos
        .iter()
        .map(|m| {
            let nombre = pindesk_ia::tareas::parecido(consulta, &visible(m));
            let texto = pindesk_ia::tareas::parecido(consulta, &m.texto).saturating_sub(10);
            (nombre.max(texto), m)
        })
        .filter(|(p, _)| *p > 0)
        .collect();
    puntuados.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cuando.cmp(&a.1.cuando)));
    let Some(&(mejor, m)) = puntuados.first() else {
        return Err(falta(&format!(
            "cuál: no encuentro «{consulta}» en ese chat"
        )));
    };
    let empatados: BTreeSet<String> = puntuados
        .iter()
        .filter(|(p, _)| *p == mejor)
        .map(|(_, m)| visible(m))
        .collect();
    if empatados.len() > 1 {
        let lista: Vec<String> = empatados
            .iter()
            .take(5)
            .map(|v| format!("«{}»", v.chars().take(60).collect::<String>()))
            .collect();
        return Err(falta(&format!("cuál de estos: {}", lista.join(", "))));
    }
    Ok(m.clone())
}

fn corto(t: &str) -> String {
    t.chars().take(60).collect()
}

/// Si el chat `id` es compartido con otras personas.
fn es_compartido(raiz: &Path, id: &str) -> bool {
    let chat = pindesk_proyecto::vista::chat_de_ficha(raiz, id).unwrap_or_else(|| id.to_string());
    let c = pindesk_sincro::compartidos::CompartidosEnDisco::nuevo(raiz);
    c.de(&chat).is_some() || c.de(id).is_some()
}

/// **Hace una de las de los chats.**
pub fn hacer(herramienta: &str, args: &Value, cx: &Contexto) -> Result<String, String> {
    use pindesk_ia::la_app as h;
    let r = match herramienta {
        h::CREAR_CHAT => crear(args, cx),
        h::RENOMBRAR_CHAT => renombrar(args, cx),
        h::BORRAR_CHAT => borrar_chat(args, cx),
        h::COMPARTIR_CHAT => compartir(args, cx),
        h::NOTA_EN_CHAT => nota(args, cx),
        h::REENVIAR => reenviar_o_mover(args, cx, false),
        h::MOVER => reenviar_o_mover(args, cx, true),
        h::FIJAR => fijar(args, cx),
        h::COPIAR => copiar(args, cx),
        h::BORRAR_MENSAJE => borrar_mensaje(args, cx),
        h::ANKI => anki(args, cx),
        otra => Err(format!("la herramienta «{otra}» no es de los chats")),
    };
    // Lo que falta se le dice al modelo como respuesta (que pregunte), no
    // como fallo.
    match r {
        Err(e) if e.starts_with("No hice nada: falta") => Ok(e),
        otro => otro,
    }
}

fn crear(args: &Value, cx: &Contexto) -> Result<String, String> {
    let nombre = texto_de(args, "nombre").ok_or_else(|| falta("cómo se llama el chat nuevo"))?;
    let compartido = si_no(args, "compartido") == Some(true);
    if compartido
        && !(cx.confirmar)(&t(
            cx,
            "agente-preg-chat-compartido",
            &[("nombre", nombre.to_string())],
        ))
    {
        return Ok("El usuario dijo que no; no creé nada.".into());
    }
    let raiz = cx.raiz();
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    let aparato = crate::letras_que_viajan::aparato(raiz);
    let mut indice = almacen::Indice::leer(raiz);
    let ya = indice.proyectos.iter().any(|f| {
        pindesk_ia::acciones::normalizar(&f.nombre) == pindesk_ia::acciones::normalizar(nombre)
    });
    let ficha = almacen::Ficha::nueva(nombre, ahora, &aparato);
    indice.proyectos.push(ficha.clone());
    indice
        .guardar(raiz)
        .map_err(|e| format!("no se pudo crear el chat: {e}"))?;
    let mut nota = String::new();
    if compartido {
        let chat = pindesk_proyecto::vista::chat_de_ficha(raiz, &ficha.id)
            .unwrap_or_else(|| ficha.id.clone());
        match crate::sincronizar::compartidos_ui::compartir_chat_nuevo(raiz, &chat, nombre) {
            Ok(()) => {
                crate::sincronizar::compartir_con_personas(
                    cx.idioma,
                    cx.ubicacion.clone(),
                    chat,
                    nombre.to_string(),
                );
                nota = " Compartido: abiertas sus personas para invitar.".into();
            }
            Err(e) => {
                tracing::warn!(?e, "agente: no se pudo compartir el chat nuevo");
                nota = " No se pudo compartir: quedó como chat normal.".into();
            }
        }
    }
    crate::ventana_chat::refrescar();
    if si_no(args, "abrir") != Some(false) {
        mandar(
            cx,
            json!({"pindesk": 1, "accion": "ventana_principal", "proyecto": ficha.id}),
        )?;
    }
    Ok(format!(
        "Creado el chat «{nombre}»{}.{nota}",
        if ya {
            " (ya había otro con ese nombre)"
        } else {
            ""
        }
    ))
}

fn renombrar(args: &Value, cx: &Contexto) -> Result<String, String> {
    let nuevo = texto_de(args, "nombre").ok_or_else(|| falta("el nombre nuevo"))?;
    let c = el_chat(cx, texto_de(args, "chat"), false)?;
    let raiz = cx.raiz();
    let mut indice = almacen::Indice::leer(raiz);
    let f = indice
        .proyectos
        .iter_mut()
        .find(|f| f.id == c.id)
        .ok_or("ese chat ya no está")?;
    f.nombre = nuevo.to_string();
    indice
        .guardar(raiz)
        .map_err(|e| format!("no se pudo cambiar el nombre: {e}"))?;
    crate::ventana_chat::refrescar();
    Ok(format!("Renombrado «{}» → «{nuevo}».", c.nombre))
}

fn borrar_chat(args: &Value, cx: &Contexto) -> Result<String, String> {
    let c = el_chat(cx, texto_de(args, "chat"), false)?;
    if !(cx.confirmar)(&t(
        cx,
        "agente-preg-borrar-chat",
        &[("nombre", c.nombre.clone())],
    )) {
        return Ok("El usuario dijo que no; no borré nada.".into());
    }
    let ids = vec![c.id.clone()];
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    let (quitados, _) = almacen::borrar_proyectos(cx.raiz(), &ids, ahora)
        .map_err(|e| format!("no se pudo borrar: {e}"))?;
    crate::ventana_chat::refrescar();
    if quitados == 0 {
        return Err("ese chat ya no estaba".into());
    }
    Ok(format!(
        "Borrado el chat «{}» (está en la papelera, en Sincronizar › Copias).",
        c.nombre
    ))
}

fn compartir(args: &Value, cx: &Contexto) -> Result<String, String> {
    let c = el_chat(cx, texto_de(args, "chat"), false)?;
    if !(cx.confirmar)(&t(
        cx,
        "agente-preg-compartir-chat",
        &[("nombre", c.nombre.clone())],
    )) {
        return Ok("El usuario dijo que no; no compartí nada.".into());
    }
    let raiz = cx.raiz();
    let ya = es_compartido(raiz, &c.id);
    let chat = pindesk_proyecto::vista::chat_de_ficha(raiz, &c.id).unwrap_or_else(|| c.id.clone());
    crate::sincronizar::compartir_con_personas(
        cx.idioma,
        cx.ubicacion.clone(),
        chat,
        c.nombre.clone(),
    );
    Ok(format!(
        "{}: abiertas sus personas en Sincronizar para invitar (código y QR).",
        if ya {
            format!("«{}» ya era compartido", c.nombre)
        } else {
            format!("Compartiendo «{}»", c.nombre)
        }
    ))
}

fn nota(args: &Value, cx: &Contexto) -> Result<String, String> {
    let texto = texto_de(args, "texto").ok_or_else(|| falta("qué escribo"))?;
    let c = chat_para_escribir(cx, texto_de(args, "chat"))?;
    // **A un chat compartido, preguntando** (lo guardado por el agente,
    // Android `AccionesDeEstudiar`): lo veran sus personas.
    if si_no(args, "preguntar_si_compartido") == Some(true)
        && !c.guardados
        && es_compartido(cx.raiz(), &c.id)
        && !(cx.confirmar)(&t(
            cx,
            "agente-preg-mandar-compartido",
            &[("chat", c.nombre.clone())],
        ))
    {
        return Ok("El usuario dijo que no; no hice nada.".into());
    }
    // La imagen que miro el agente (la zona marcada), solo de su carpeta.
    let imagenes = imagenes_del_agente(args);
    let con_imagen = !imagenes.is_empty();
    mandar(
        cx,
        json!({"pindesk": 1, "accion": "chat", "texto": texto, "proyecto": c.id,
               "imagenes": imagenes}),
    )?;
    let mut hecho = format!("Escrito en «{}».", c.nombre);
    if con_imagen {
        hecho.push_str(pindesk_agente::estudio::CON_LA_IMAGEN);
    }
    Ok(hecho)
}

/// **La carpeta de las imagenes del agente**: donde deja la zona marcada o
/// la captura para mandarla a un chat con lo guardado. `nota_en_chat` solo
/// adjunta imagenes de aqui (el modelo no puede colar otro archivo del
/// disco en un chat).
pub(crate) fn carpeta_de_imagenes() -> std::path::PathBuf {
    std::env::temp_dir().join("pindesk-agente-imagenes")
}

/// Las `imagenes` de `args` que son de [`carpeta_de_imagenes`] y estan.
fn imagenes_del_agente(args: &Value) -> Vec<std::path::PathBuf> {
    imagenes_de_la_carpeta(args, &carpeta_de_imagenes())
}

fn imagenes_de_la_carpeta(args: &Value, carpeta: &Path) -> Vec<std::path::PathBuf> {
    args.get("imagenes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(std::path::PathBuf::from)
        .filter(|r| r.parent() == Some(carpeta))
        .filter(|r| {
            r.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| !n.contains("..") && n.starts_with("imagen-"))
        })
        .filter(|r| r.is_file())
        .take(4)
        .collect()
}

/// **Reenvia** (copia) un mensaje a otro chat, con su fichero o su lienzo,
/// como «Reenviar» del chat (`ventana_chat::reenviar_con`): un mensaje nuevo
/// alli con su numero, su codigo y su fichero copiado.
fn copiar_a(raiz: &Path, desde: &str, m: &Mensaje, destino: &str) -> Result<(), String> {
    let error = |e: std::io::Error| format!("no se pudo copiar: {e}");
    let carpeta = almacen::carpeta(raiz, destino);
    let alli = Cuaderno::leer_de(&carpeta).unwrap_or_default();
    let numero = alli.mensajes.iter().map(|m| m.numero).max().unwrap_or(0) + 1;
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    let mut copia = m.clone();
    copia.id = format!("{ahora}");
    copia.cuando = ahora;
    copia.numero = numero;
    copia.uid = Some(pindesk_proyecto::codigos::nuevo());
    copia.aparato = Some(crate::letras_que_viajan::aparato(raiz));
    copia.letra = None;
    copia.origen = Some(pindesk_proyecto::asignatura::origen_de(m));
    copia.proyecto = Some(destino.to_string());
    copia.fijado = false;
    copia.en_buzon = false;
    copia.responde_a = None;
    pindesk_proyecto::versiones::sin_vinculo(&mut copia);
    match super::ruta_de(raiz, desde, m) {
        Some(ruta) if ruta.is_file() => {
            let bytes = std::fs::read(&ruta).map_err(error)?;
            let nombre = if m.nombre.trim().is_empty() {
                ruta.file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "archivo".into())
            } else {
                m.nombre.clone()
            };
            copia.ruta =
                Some(almacen::guardar_adjunto(raiz, destino, &nombre, &bytes).map_err(error)?);
        }
        Some(_) => copia.ruta = None,
        None => {}
    }
    if m.clase == Some(Clase::Dibujo)
        && let Some(id) = m.referencia.as_deref().filter(|r| !r.is_empty())
    {
        let origen = almacen::lienzo(raiz, desde, id);
        let alli = almacen::lienzo(raiz, destino, id);
        if origen.is_file() && !alli.exists() {
            if let Some(p) = alli.parent() {
                std::fs::create_dir_all(p).map_err(error)?;
            }
            std::fs::copy(&origen, &alli).map_err(error)?;
        }
    }
    cuaderno::anadir(&carpeta, &copia).map_err(error)?;
    let mut indice = almacen::Indice::leer(raiz);
    if let Some(f) = indice.proyectos.iter_mut().find(|f| f.id == destino) {
        f.tocado = ahora;
        f.resumen = copia.resumen();
        let _ = indice.guardar(raiz);
    }
    Ok(())
}

/// **Borra mensajes** de un chat como el chat (`borrar_mensajes`): fuera del
/// cuaderno, con su marca de borrado para el movil, y su fichero adjunto
/// (un lienzo o una pagina no: son hojas del proyecto).
fn quitar(raiz: &Path, id: &str, ms: &[Mensaje]) -> Result<(), String> {
    quitar_como(raiz, id, ms, false)
}

/// [quitar]; con `movido`, sin pasar por la papelera (mover no es borrar).
fn quitar_como(raiz: &Path, id: &str, ms: &[Mensaje], movido: bool) -> Result<(), String> {
    let carpeta = almacen::carpeta(raiz, id);
    let ids: BTreeSet<String> = ms.iter().map(|m| m.id.clone()).collect();
    let quitados =
        cuaderno::quitar(&carpeta, &ids).map_err(|e| format!("no se pudo borrar: {e}"))?;
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    let apuntado = if movido {
        pindesk_proyecto::vista::anotar_movidos(raiz, id, &quitados, ahora)
    } else {
        pindesk_proyecto::vista::anotar_borrados(raiz, id, &quitados, ahora)
    };
    if let Err(e) = apuntado {
        tracing::warn!(?e, "agente: no se pudo apuntar lo borrado para sincronizar");
    }
    for m in &quitados {
        if !matches!(m.clase, Some(Clase::Archivo | Clase::Imagen | Clase::Voz)) {
            continue;
        }
        if let Some(ruta) = super::ruta_de(raiz, id, m).filter(|r| r.is_file()) {
            crate::aligerar::cancelar(&ruta);
            if let Err(e) = std::fs::remove_file(&ruta) {
                tracing::warn!(?e, ruta = %ruta.display(), "agente: adjunto que no se pudo borrar");
            }
        }
    }
    Ok(())
}

fn reenviar_o_mover(args: &Value, cx: &Contexto, mover: bool) -> Result<String, String> {
    let raiz = cx.raiz();
    let desde = el_chat(cx, texto_de(args, "desde"), true)?;
    let m = el_mensaje(raiz, &desde.id, texto_de(args, "mensaje"), None)?;
    let destino = el_chat(
        cx,
        Some(texto_de(args, "destino").ok_or_else(|| falta("a qué chat"))?),
        true,
    )?;
    if destino.id == desde.id {
        return Err(falta(&format!(
            "a qué otro chat (ya está en «{}»)",
            destino.nombre
        )));
    }
    let que = corto(&visible(&m));
    let pregunta = if mover {
        Some(t(
            cx,
            "agente-preg-mover-mensaje",
            &[("mensaje", que.clone()), ("chat", destino.nombre.clone())],
        ))
    } else if es_compartido(raiz, &destino.id) {
        Some(t(
            cx,
            "agente-preg-reenviar-compartido",
            &[("mensaje", que.clone()), ("chat", destino.nombre.clone())],
        ))
    } else {
        None
    };
    if let Some(q) = pregunta
        && !(cx.confirmar)(&q)
    {
        return Ok("El usuario dijo que no; no hice nada.".into());
    }
    copiar_a(raiz, &desde.id, &m, &destino.id)?;
    if mover {
        quitar_como(raiz, &desde.id, std::slice::from_ref(&m), true)?;
    }
    crate::ventana_chat::refrescar();
    Ok(format!(
        "{} «{que}» a «{}».",
        if mover { "Movido" } else { "Reenviado" },
        destino.nombre
    ))
}

fn fijar(args: &Value, cx: &Contexto) -> Result<String, String> {
    let raiz = cx.raiz();
    let c = el_chat(cx, texto_de(args, "chat"), true)?;
    let m = el_mensaje(raiz, &c.id, texto_de(args, "mensaje"), None)?;
    let si = si_no(args, "fijar") != Some(false);
    cuaderno::cambiar(&almacen::carpeta(raiz, &c.id), &m.id, |x| {
        let cambia = x.fijado != si;
        x.fijado = si;
        cambia
    })
    .map_err(|e| format!("no se pudo: {e}"))?
    .ok_or("ese mensaje ya no está")?;
    crate::ventana_chat::refrescar();
    Ok(format!(
        "{} «{}».",
        if si { "Fijado" } else { "Soltado" },
        corto(&visible(&m))
    ))
}

fn copiar(args: &Value, cx: &Contexto) -> Result<String, String> {
    let c = el_chat(cx, texto_de(args, "chat"), true)?;
    let m = el_mensaje(cx.raiz(), &c.id, texto_de(args, "mensaje"), None)?;
    let texto = if m.texto.trim().is_empty() {
        m.transcripcion.clone().unwrap_or_default()
    } else {
        m.texto.clone()
    };
    if texto.trim().is_empty() {
        return Err("ese mensaje no tiene texto que copiar".into());
    }
    pindesk_codec::portapapeles::copiar_texto(&texto)
        .map_err(|e| format!("no se pudo copiar: {e}"))?;
    Ok(format!(
        "Copiado al portapapeles ({} caracteres).",
        texto.chars().count()
    ))
}

fn borrar_mensaje(args: &Value, cx: &Contexto) -> Result<String, String> {
    let raiz = cx.raiz();
    let c = el_chat(cx, texto_de(args, "chat"), true)?;
    let m = el_mensaje(raiz, &c.id, texto_de(args, "mensaje"), None)?;
    let que = corto(&visible(&m));
    // **Una clase, una reunion o un cuaderno se borran con todo lo que
    // contienen** (Android 0.246): se pregunta con cuantos.
    let todos = Cuaderno::leer_de(&almacen::carpeta(raiz, &c.id))
        .map(|x| x.mensajes)
        .unwrap_or_default();
    let plan = pindesk_proyecto::contenedores::plan(std::slice::from_ref(&m), &todos);
    let pregunta = if plan.con_contenido() {
        t(
            cx,
            "borr-cont-agente-pregunta",
            &[("nombre", que.clone()), ("n", plan.cuantos().to_string())],
        )
    } else {
        t(
            cx,
            "agente-preg-borrar-mensaje",
            &[("mensaje", que.clone())],
        )
    };
    if !(cx.confirmar)(&pregunta) {
        return Ok("El usuario dijo que no; no borré nada.".into());
    }
    let van: Vec<Mensaje> = plan.a_borrar(false).into_iter().cloned().collect();
    quitar(raiz, &c.id, &van)?;
    crate::ventana_chat::refrescar();
    if plan.con_contenido() {
        return Ok(format!(
            "Borrado «{que}» y los {} elementos que contenía, de «{}».",
            plan.cuantos(),
            c.nombre
        ));
    }
    Ok(format!("Borrado «{que}» de «{}».", c.nombre))
}

/// El mazo de un chat (como «Enviar a Anki» del chat).
fn mazo_de(chat: &str) -> String {
    format!("PinDesk::{}", chat.trim().replace("::", ":"))
}

/// **Tarjetas a Anki**: las escritas (que quedan tambien como nota en el
/// chat) o las de una nota que ya esta; directas con AnkiConnect o, sin
/// Anki abierto, un fichero para importar en `<raiz>/anki/`.
fn anki(args: &Value, cx: &Contexto) -> Result<String, String> {
    let raiz = cx.raiz();
    let (texto, chat) = match texto_de(args, "tarjetas") {
        Some(t) => {
            let texto = match texto_de(args, "titulo") {
                Some(ti) => format!("# {ti}\n\n{t}"),
                None => t.to_string(),
            };
            let c = chat_para_escribir(cx, texto_de(args, "chat"))?;
            if pindesk_anki::tarjetas::de_la_nota(&texto).is_empty() {
                return Err(
                    "no salió ninguna tarjeta: escribe una por línea como «pregunta :: respuesta»"
                        .into(),
                );
            }
            mandar(
                cx,
                json!({"pindesk": 1, "accion": "chat", "texto": texto, "proyecto": c.id}),
            )?;
            (texto, c)
        }
        None => {
            let c = el_chat(cx, texto_de(args, "chat"), true)?;
            let consulta =
                texto_de(args, "mensaje").ok_or_else(|| falta("qué tarjetas (o de qué nota)"))?;
            let m = el_mensaje(raiz, &c.id, Some(consulta), None)?;
            if matches!(m.clase, Some(Clase::Voz | Clase::Imagen)) {
                return Err(format!(
                    "«{}» es una clase grabada o una foto: sus tarjetas se mandan con «Enviar a Anki» del menú del mensaje (llevan las imágenes)",
                    corto(&visible(&m))
                ));
            }
            (m.texto, c)
        }
    };
    let mut tarjetas = pindesk_anki::tarjetas::de_la_nota(&texto);
    if tarjetas.is_empty() {
        return Err("esa nota no tiene tarjetas («pregunta :: respuesta»)".into());
    }
    let etiquetas = vec![
        "pindesk".to_string(),
        pindesk_anki::tarjetas::etiqueta(&chat.nombre),
    ];
    for t in &mut tarjetas {
        t.etiquetas = etiquetas.clone();
    }
    let mazo = mazo_de(&chat.nombre);
    match pindesk_anki::conectar::anadir(&mazo, &tarjetas) {
        Ok(0) => Ok(format!("Esas tarjetas ya estaban en Anki ({mazo}).")),
        Ok(n) => Ok(format!("Mandadas {n} tarjetas a Anki, al mazo {mazo}.")),
        Err(pindesk_anki::conectar::Fallo::SinAnki) => {
            let carpeta = raiz.join("anki");
            std::fs::create_dir_all(&carpeta).map_err(|e| e.to_string())?;
            let nombre: String = mazo
                .chars()
                .map(|c| if c.is_alphanumeric() { c } else { '-' })
                .collect();
            let ruta = carpeta.join(format!(
                "{nombre}-{}.txt",
                pindesk_shell::entorno::ahora_utc_ms()
            ));
            std::fs::write(&ruta, pindesk_anki::fichero::texto(&mazo, &tarjetas))
                .map_err(|e| e.to_string())?;
            Ok(format!(
                "Anki no está abierto: dejé {} tarjetas en {} para «Archivo › Importar».",
                tarjetas.len(),
                ruta.display()
            ))
        }
        Err(e) => Err(format!("Anki no admitió las tarjetas: {e}")),
    }
}

#[cfg(test)]
mod pruebas_de_imagenes {
    use super::*;

    #[test]
    fn solo_se_adjuntan_las_imagenes_de_la_carpeta_del_agente() {
        let base = std::env::temp_dir().join(format!("pindesk-img-agente-{}", std::process::id()));
        let carpeta = base.join("agente");
        std::fs::create_dir_all(&carpeta).unwrap();
        let buena = carpeta.join("imagen-1.jpg");
        std::fs::write(&buena, b"jpg").unwrap();
        let fuera = base.join("secreto.txt");
        std::fs::write(&fuera, b"no").unwrap();
        let args = json!({"imagenes": [
            buena.to_string_lossy(),
            fuera.to_string_lossy(),
            carpeta.join("..").join("secreto.txt").to_string_lossy(),
            carpeta.join("imagen-no-esta.jpg").to_string_lossy(),
        ]});
        assert_eq!(imagenes_de_la_carpeta(&args, &carpeta), vec![buena]);
        // Caso negativo: sin imagenes, ninguna.
        assert!(imagenes_de_la_carpeta(&json!({"texto": "x"}), &carpeta).is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }
}
