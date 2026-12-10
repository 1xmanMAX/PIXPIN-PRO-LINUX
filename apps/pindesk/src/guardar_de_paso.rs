//! **«Guardar» desde lo abierto de fuera** (27-oct-2026, Android 15a52aed,
//! «Modo de paso: abrir archivos de fuera en su visor sin guardarlos»).
//!
//! Un fichero abierto desde el Explorador, con «Abrir con PinDesk» o con la
//! vista rapida (el espacio) se lee **de paso**: no es de ningun chat, y lo
//! que se anota encima se queda en este PC, junto a el (`<doc>.pixpin-*`) o
//! en la cache (la capa de un plano, los marcadores de un plano o un modelo).
//! Lo de paso no viaja.
//!
//! El boton «Guardar» de su visor (la barra de los lectores como pin,
//! `lector_pin`, y la de los planos y modelos de `pindesk-cad`) pregunta
//! donde, con un menu corto: «Mensajes guardados» primero y despues los
//! chats por el ultimo tocado. Al elegir:
//!
//! 1. el fichero se copia al chat y entra como un mensaje mas, con su codigo
//!    (`ventana_chat::meter_en_proyecto`, el camino de soltar un fichero);
//! 2. lo anotado de paso pasa a los ficheros de ese mensaje nuevo: lo que
//!    cuelga del nombre va junto a la copia, con el nombre de la copia
//!    ([`al_sitio_nuevo`]), y lo de la cache directamente a `anot-<uid>…`
//!    del codigo nuevo (`compartir::exportable::lo_anotado_del_suelto`, la
//!    misma cuenta del `.pindesk` de un fichero suelto);
//! 3. cada visor pasa en el acto lo de junto a la copia a `anot-<uid>…`
//!    con sus unidades ([`pasar_al_mensaje`]), lo mismo que haria al
//!    abrirlo desde el chat la primera vez. Asi, despues, solo viajan el
//!    mensaje y sus `anot-<uid>` de siempre.
//!
//! Lo de paso se queda donde estaba (como en `migrar`: lo viejo no se borra),
//! y el fichero de fuera no se toca.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use pindesk_proyecto::almacen::{self, Indice};
use pindesk_proyecto::cuaderno::Mensaje;
use pindesk_store::Catalogo;

/// Cuantos chats salen en el menu, ademas de «Mensajes guardados».
pub const CHATS_EN_EL_MENU: usize = 12;

// --- Lo de la vista rapida, fuera de la carpeta del usuario -----------------
//
// 5-dic-2026, el usuario: «cuando abro de forma rapida un archivo con el
// espacio se crean archivos de PinDesk en la carpeta y se ve desordenada;
// que se creen en otra parte, de archivos temporales, y se vayan limpiando
// si los cierro; si quiero guardarlos, que se tenga que enviar al chat».
//
// Lo abierto con el espacio (`vista_rapida`) se apunta aqui. Lo que sus
// visores guardan de el (`<doc>.pixpin-*`, ver `pindesk_docs::junto`) va a
// `<datos>/cache/de-paso/<codigo>/`, no junto al fichero. Al cerrar su
// ventana (la ultima, si hay varias) esa carpeta se borra; y al arrancar, lo
// que quedara. «Guardar» en un chat lo copia antes al mensaje
// (`compartir::exportable::lo_anotado_del_suelto` mira tambien ahi).
//
// 6-dic-2026, el dueño: «que ya no tenga que ser espacio sobre el archivo,
// sino directamente doble clic y abre PinDesk». **Lo abierto con doble clic
// o «Abrir con» va igual** (`main`, el pedido de lo tocado): nada junto al
// fichero. Y **lo anotado no se pierde sin avisar**: si al cerrar la carpeta
// temporal tiene algo anotado (tinta, marcos, comentarios, marcas… no solo
// por donde iba) y no se guardo despues en un chat, no se borra: se queda
// [`DIAS_DE_LO_ANOTADO`] dias, vuelve al abrir otra vez el mismo fichero (la
// carpeta es la de su ruta) y una notificacion lo dice (pulsarla lo abre).

/// Lo abierto con el espacio (en minusculas, como lo ve Windows).
static DE_LA_VISTA_RAPIDA: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
/// Cuantas ventanas tiene abiertas cada carpeta temporal.
static ABIERTAS: std::sync::Mutex<Vec<(PathBuf, usize)>> = std::sync::Mutex::new(Vec::new());
/// Cuando se guardo en un chat lo de cada carpeta temporal.
static GUARDADAS: std::sync::Mutex<Vec<(PathBuf, SystemTime)>> = std::sync::Mutex::new(Vec::new());

/// Cuantos dias se queda lo anotado de paso que no se guardo en un chat.
pub const DIAS_DE_LO_ANOTADO: u64 = 30;

/// **Si un fichero de lo de paso es algo anotado**: todo menos por donde
/// iba (`<doc>.pixpin-lectura`), que se escribe solo con leer.
pub fn es_anotado(nombre: &str) -> bool {
    !nombre.ends_with(".pixpin-lectura")
}

/// **Lo ultimo anotado** en `carpeta` (recorre las subcarpetas): la fecha
/// del fichero anotado mas nuevo, o `None` si no hay nada anotado.
pub fn ultimo_anotado(carpeta: &Path) -> Option<SystemTime> {
    let mut mas_nuevo: Option<SystemTime> = None;
    let mut pila = vec![carpeta.to_path_buf()];
    while let Some(d) = pila.pop() {
        let Ok(dentro) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in dentro.flatten() {
            let ruta = e.path();
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                pila.push(ruta);
            } else if es_anotado(&e.file_name().to_string_lossy()) {
                let t = m.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                mas_nuevo = Some(mas_nuevo.map_or(t, |x| x.max(t)));
            }
        }
    }
    mas_nuevo
}

/// Que se hace con la carpeta temporal de un documento al cerrar su ultima
/// ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlCerrar {
    /// Nada anotado, o ya guardado en un chat: fuera.
    Borrar,
    /// Hay algo anotado despues de guardar (o sin guardar): se queda.
    Conservar,
}

/// **Que hacer al cerrar**, puro: lo anotado (su fecha) y cuando se guardo
/// en un chat, si se guardo.
pub fn al_cerrar(anotado: Option<SystemTime>, guardado: Option<SystemTime>) -> AlCerrar {
    match (anotado, guardado) {
        (None, _) => AlCerrar::Borrar,
        (Some(a), Some(g)) if a <= g => AlCerrar::Borrar,
        _ => AlCerrar::Conservar,
    }
}

/// **Si al arrancar se borra** una carpeta temporal: sin nada anotado, o con
/// lo anotado de hace mas de [`DIAS_DE_LO_ANOTADO`] dias.
pub fn se_poda(anotado: Option<SystemTime>, ahora: SystemTime) -> bool {
    match anotado {
        None => true,
        Some(t) => ahora
            .duration_since(t)
            .is_ok_and(|d| d.as_secs() > DIAS_DE_LO_ANOTADO * 24 * 3600),
    }
}

/// Apunta que lo de `doc` se guardo en un chat ahora (si se lee de paso).
fn apuntar_guardado(doc: &Path) {
    let Some(c) = desvio(doc) else { return };
    if let Ok(mut v) = GUARDADAS.lock() {
        v.retain(|(r, _)| *r != c);
        v.push((c, SystemTime::now()));
    }
}

fn clave(doc: &Path) -> String {
    doc.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// La carpeta de lo temporal de lo abierto con el espacio.
pub fn carpeta_de_paso(raiz: &Path) -> PathBuf {
    raiz.join("cache").join("de-paso")
}

/// **Se abre con el espacio, con doble clic o con «Abrir con»**: lo que sus
/// visores guarden ira a la carpeta temporal (lo llaman `vista_rapida` y el
/// pedido de lo tocado, antes de abrirlo).
pub fn apuntar_vista_rapida(rutas: &[PathBuf]) {
    if let Ok(mut v) = DE_LA_VISTA_RAPIDA.lock() {
        for r in rutas {
            let c = clave(r);
            if !v.contains(&c) {
                v.push(c);
            }
        }
    }
}

/// **La regla de `pindesk_docs::junto`** (se registra al arrancar): la
/// carpeta temporal de `doc` si se abrio con el espacio y es de fuera de los
/// datos de la app.
pub fn desvio(doc: &Path) -> Option<PathBuf> {
    let apuntado = DE_LA_VISTA_RAPIDA
        .lock()
        .is_ok_and(|v| v.contains(&clave(doc)));
    if !apuntado {
        return None;
    }
    let u = crate::oscuro::ubicacion()?;
    let raiz = u.raiz();
    let de_fuera = !doc.starts_with(raiz) || doc.starts_with(raiz.join("cache").join("compartido"));
    de_fuera.then(|| carpeta_de_paso(raiz).join(pindesk_docs::junto::nombre_temporal(doc)))
}

/// Pone la regla y borra lo temporal que quedara de otra vez (al arrancar):
/// todo menos lo anotado de los ultimos [`DIAS_DE_LO_ANOTADO`] dias.
pub fn iniciar(raiz: &Path) {
    pindesk_docs::junto::registrar_desvio(desvio);
    let c = carpeta_de_paso(raiz);
    let Ok(dentro) = std::fs::read_dir(&c) else {
        return;
    };
    let ahora = SystemTime::now();
    let (mut borradas, mut quedan) = (0, 0);
    for e in dentro.flatten() {
        let ruta = e.path();
        if !se_poda(ultimo_anotado(&ruta), ahora) {
            quedan += 1;
            continue;
        }
        let hecho = if ruta.is_dir() {
            std::fs::remove_dir_all(&ruta)
        } else {
            std::fs::remove_file(&ruta)
        };
        match hecho {
            Ok(()) => borradas += 1,
            Err(e) => tracing::warn!(?e, "de paso: no se pudo borrar lo temporal"),
        }
    }
    tracing::info!(borradas, quedan, "de paso: lo temporal de otras veces");
}

/// **Mientras vive, la carpeta temporal de un documento abierto con el
/// espacio sigue**; al soltarse el ultimo (se cierra su ventana), se borra.
/// Lo lleva el pin del lector (`lector_pin::PinLector::con_paso`).
#[derive(Debug)]
pub struct Temporal(PathBuf, PathBuf);

impl Temporal {
    /// El de `doc`, si lo suyo va a una carpeta temporal.
    pub fn de(doc: &Path) -> Option<Temporal> {
        let c = desvio(doc)?;
        if let Ok(mut v) = ABIERTAS.lock() {
            match v.iter_mut().find(|(r, _)| *r == c) {
                Some((_, n)) => *n += 1,
                None => v.push((c.clone(), 1)),
            }
        }
        Some(Temporal(c, doc.to_path_buf()))
    }
}

impl Drop for Temporal {
    fn drop(&mut self) {
        let ultima = ABIERTAS.lock().is_ok_and(|mut v| {
            let Some(i) = v.iter().position(|(r, _)| *r == self.0) else {
                return false;
            };
            v[i].1 = v[i].1.saturating_sub(1);
            if v[i].1 == 0 {
                v.remove(i);
                true
            } else {
                false
            }
        });
        if ultima && self.0.exists() {
            let guardado = GUARDADAS
                .lock()
                .ok()
                .and_then(|v| v.iter().find(|(r, _)| *r == self.0).map(|(_, t)| *t));
            if al_cerrar(ultimo_anotado(&self.0), guardado) == AlCerrar::Conservar {
                tracing::info!(
                    doc = %self.1.display(),
                    "de paso: lo anotado sin guardar se queda unos dias"
                );
                avisar_lo_anotado(&self.1);
                return;
            }
            // Si el documento es de un grupo de trabajo, lo suyo (por donde
            // iba, lo anotado) se guarda antes en el grupo.
            crate::grupos_ventanas::al_borrar_de_paso(&self.0);
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

/// **La notificacion de lo anotado que se queda**: pulsarla abre el mismo
/// fichero otra vez (con lo anotado), donde esta «Guardar en un chat».
fn avisar_lo_anotado(doc: &Path) {
    let t = Catalogo::nuevo(crate::salida::idioma_actual());
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("nombre", pindesk_docs::nombre(doc));
    args.set("dias", DIAS_DE_LO_ANOTADO as i64);
    let pedido: serde_json::Value =
        serde_json::from_str(&crate::abrir_de_paso::pedido_tocado(&[doc.to_path_buf()]))
            .unwrap_or_default();
    let toast = pindesk_shell::notificacion::Toast {
        titulo: t.t("paso-anotado-se-queda-titulo"),
        texto: t.t_args("paso-anotado-se-queda", &args),
        imagen: None,
        al_pulsar: pedido.is_object().then_some(pedido),
        botones: Vec::new(),
    };
    pindesk_shell::notificacion::mostrar_o(toast, |_| {});
}

/// **De que visor se guarda**: cada uno pasa su tinta con sus unidades.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visor {
    /// Word, EPUB, texto (`visor`): tinta corrida por la columna, maqueta.
    Documento,
    /// PDF y las paginas de Office (`lector_pdf`): una tinta por hoja.
    Pdf,
    /// Libro de calculo (`visor_hoja`): una tinta por hoja del libro.
    Libro,
    /// Pagina web o nota (`visor_html`, el lector de notas): tinta en
    /// pixeles de la pagina.
    Pagina,
    /// Plano o modelo (`pindesk-cad`): todo va ya en `anot-<uid>…`.
    Plano,
    /// Lo que no anota (la vista previa de Office).
    Otro,
}

/// **Si `ruta` se esta leyendo de paso**: un fichero de fuera del almacen,
/// que no es de ningun chat (`renombrar_doc::Dueno::Suelto`).
pub fn es_de_paso(raiz: &Path, ruta: &Path) -> bool {
    // Lo que llego por el panel Compartir y se abrio con «Abrir en
    // PinDesk» (Android 0.254): esta en la cache de lo compartido, que no
    // es de ningun chat.
    if ruta.is_file() && ruta.starts_with(raiz.join("cache").join("compartido")) {
        return true;
    }
    ruta.is_file()
        && matches!(
            crate::renombrar_doc::dueno(raiz, ruta),
            crate::renombrar_doc::Dueno::Suelto
        )
}

/// Un sitio del menu: el chat (`None`: «Mensajes guardados», que se crea si
/// aun no esta) y su nombre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destino {
    pub chat: Option<String>,
    pub nombre: String,
}

/// **Los sitios del menu**, puro: «Mensajes guardados» primero (aunque aun
/// no exista) y luego hasta `max` chats por el ultimo tocado, sin el del
/// Asistente (lo que se escribe alli es para el modelo).
pub fn destinos(indice: &Indice, max: usize) -> Vec<Destino> {
    let guardados = indice.proyectos.iter().find(|f| f.es_guardados());
    let mut v = vec![Destino {
        chat: guardados.map(|f| f.id.clone()),
        nombre: guardados.map_or_else(
            || almacen::NOMBRE_GUARDADOS.to_string(),
            |f| f.nombre.clone(),
        ),
    }];
    v.extend(
        indice
            .ordenadas()
            .into_iter()
            .filter(|f| !f.es_guardados() && !f.es_asistente())
            .take(max)
            .map(|f| Destino {
                chat: Some(f.id.clone()),
                nombre: f.nombre.clone(),
            }),
    );
    v
}

/// **Donde va en el chat algo de lo anotado**, puro: lo que colgaba del
/// nombre del fichero de fuera (`archivos/<viejo>.pixpin-…`, como lo da
/// `lo_anotado_del_suelto`) cuelga del de la copia (`ruta_nueva`, la del
/// mensaje: `archivos/<nuevo>`, que puede llevar un `(1)`). Lo demas (los
/// `anot-<uid>…`, ya con el codigo nuevo) va tal cual.
pub fn al_sitio_nuevo(rel: &str, nombre_viejo: &str, ruta_nueva: &str) -> String {
    match rel.strip_prefix(&format!("archivos/{nombre_viejo}.pixpin-")) {
        Some(resto) => format!("{ruta_nueva}.pixpin-{resto}"),
        None => rel.to_string(),
    }
}

/// La hoja (desde 0) de una tinta `hoja-<n>.excalidraw` (con `n` desde 1,
/// como la escribe `lector_tinta::ruta_de_hoja`), puro.
pub fn hoja_de(nombre: &str) -> Option<usize> {
    let n: usize = nombre
        .strip_prefix("hoja-")?
        .strip_suffix(".excalidraw")?
        .parse()
        .ok()?;
    n.checked_sub(1)
}

/// Las hojas con tinta junto a `doc` (`<doc>.pixpin-anotado/hoja-<n>…`).
fn hojas_anotadas(doc: &Path) -> Vec<usize> {
    let mut v: Vec<usize> = std::fs::read_dir(crate::lector_tinta::carpeta_de(doc))
        .map(|d| {
            d.flatten()
                .filter_map(|e| hoja_de(&e.file_name().to_string_lossy()))
                .collect()
        })
        .unwrap_or_default();
    v.sort_unstable();
    v
}

/// Lo que quedo guardado.
#[derive(Debug, Clone)]
pub struct Guardado {
    pub chat: String,
    pub mensaje: Mensaje,
    /// La copia, dentro del chat.
    pub ruta: PathBuf,
}

/// **Guarda `original` en `chat`** (`None`: «Mensajes guardados») con lo
/// anotado de paso. `anotado`: lo que el visor tiene fuera de lo que cuelga
/// del nombre (la capa de un plano en la cache).
pub fn guardar(
    raiz: &Path,
    chat: Option<&str>,
    original: &Path,
    visor: Visor,
    anotado: &[PathBuf],
) -> std::io::Result<Guardado> {
    let aparato = crate::letras_que_viajan::aparato(raiz);
    let chat = match chat {
        Some(c) => c.to_string(),
        None => {
            almacen::asegurar_guardados(raiz, pindesk_shell::entorno::ahora_utc_ms(), &aparato)?.id
        }
    };
    let nombre = original
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| std::io::Error::other("el fichero no tiene nombre"))?;
    let bytes = std::fs::read(original)?;
    let mensaje =
        crate::ventana_chat::meter_en_proyecto(raiz, &chat, &[(nombre.clone(), bytes)], &aparato)?
            .pop()
            .ok_or_else(|| std::io::Error::other("no entro en el chat"))?;
    let (Some(uid), Some(rel)) = (mensaje.uid.clone(), mensaje.ruta.clone()) else {
        return Err(std::io::Error::other("el mensaje no tiene codigo ni ruta"));
    };
    let carpeta = almacen::carpeta(raiz, &chat);
    let ruta = carpeta.join(&rel);
    let mut pasados = 0;
    for (de, b) in
        crate::compartir::exportable::lo_anotado_del_suelto(Some(raiz), original, anotado, &uid)
    {
        let destino = carpeta.join(al_sitio_nuevo(&de, &nombre, &rel));
        // Un mensaje recien nacido no tiene nada: si algo esta, no se pisa.
        if destino.exists() {
            continue;
        }
        if let Some(p) = destino.parent() {
            std::fs::create_dir_all(p)?;
        }
        std::fs::write(&destino, b)?;
        pasados += 1;
    }
    pasar_al_mensaje(&ruta, visor);
    apuntar_guardado(original);
    crate::ventana_chat::refrescar();
    tracing::info!(
        chat = %chat,
        uid = %uid,
        pasados,
        de = %original.display(),
        "de paso: guardado en el chat con lo anotado"
    );
    Ok(Guardado {
        chat,
        mensaje,
        ruta,
    })
}

/// **Lo de junto a la copia, a los ficheros de su mensaje**, con las
/// unidades de cada visor: lo mismo que hace el visor al abrir un adjunto
/// la primera vez (`anotado_del_adjunto`, `marcos_doc`).
pub fn pasar_al_mensaje(doc: &Path, visor: Visor) {
    use crate::anotado_del_adjunto as ad;
    match visor {
        Visor::Documento => {
            let _ = ad::leer(doc);
            let _ = ad::leer_capa(doc);
        }
        Visor::Pdf => {
            let _ = ad::leer(doc);
            let adjunto = ad::adjunto_del_pdf(doc);
            for i in hojas_anotadas(doc) {
                let _ = ad::hoja_del_pdf(adjunto.as_ref(), doc, i);
            }
        }
        Visor::Libro => {
            for i in hojas_anotadas(doc) {
                let _ = ad::tinta_de_la_hoja_del_libro(doc, i);
            }
        }
        Visor::Pagina => {
            let _ = ad::tinta_de_la_pagina(doc);
        }
        Visor::Plano | Visor::Otro => {}
    }
    if !matches!(visor, Visor::Plano | Visor::Otro) {
        use pindesk_sincro::anotado::{MARCOS, VISTAS};
        let _ = ad::del_mensaje_o_junto(doc, MARCOS, crate::marcos_doc::ruta(doc));
        let _ = ad::del_mensaje_o_junto(doc, VISTAS, crate::marcos_doc::ruta_de_vistas(doc));
        // Las marcas de texto (de una pagina web o una nota).
        let _ = crate::marcas_web::ruta(doc);
    }
}

/// El texto con el nombre del chat.
fn con_chat(textos: &Catalogo, clave: &str, chat: &str) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("chat", chat.to_string());
    textos.t_args(clave, &args)
}

/// El id de «Una copia tal cual…» en el menu (los chats van de 1 en 1).
const ID_COPIA: u32 = 10_000;

/// **«Una copia tal cual…»** (Android 0.255, «Guardar → En Descargas, tal
/// cual»): el «Guardar como» de Windows con el nombre y la extension del
/// archivo, y los mismos bytes, comprobados. No lo mete en ningun chat ni se
/// lleva lo anotado. Lo dice sobre `padre`.
pub fn guardar_copia_tal_cual(
    padre: windows::Win32::Foundation::HWND,
    original: &Path,
    textos: &Catalogo,
) {
    use pindesk_shell::exportar::informar;
    let nombre = pindesk_docs::nombre(original);
    let ext = pindesk_sistema::tipos_mime::extension(&nombre);
    let tronco = pindesk_docs::sin_extension(&nombre);
    let Some(destino) =
        pindesk_shell::guardar::pedir_ruta_para(padre, &tronco, &ext.to_uppercase(), &ext)
    else {
        return;
    };
    let titulo = textos.t("guardar-de-paso-copia-titulo");
    match pindesk_sistema::archivos::copiar_tal_cual(original, &destino) {
        Ok(_) => {
            let mut args = fluent_bundle::FluentArgs::new();
            args.set("nombre", pindesk_docs::nombre(&destino));
            informar(padre, &titulo, &textos.t_args("compartir-guardado", &args));
        }
        Err(e) => {
            tracing::warn!(?e, ruta = %original.display(), "de paso: no se pudo copiar tal cual");
            let mut args = fluent_bundle::FluentArgs::new();
            args.set("motivo", e.to_string());
            informar(
                padre,
                &titulo,
                &textos.t_args("guardar-de-paso-copia-fallo", &args),
            );
        }
    }
}

/// **El boton «Guardar»**: el menu de donde (junto al raton) y, si se
/// elige, guardar y decirlo sobre `padre`. `true` si quedo guardado en un
/// chat. Al final, «Una copia tal cual…» ([`guardar_copia_tal_cual`]).
pub fn preguntar_y_guardar(
    padre: windows::Win32::Foundation::HWND,
    raiz: &Path,
    original: &Path,
    visor: Visor,
    anotado: &[PathBuf],
    textos: &Catalogo,
) -> bool {
    use pindesk_shell::exportar::{EntradaMenu, informar, menu_emergente};
    let sitios = destinos(&Indice::leer(raiz), CHATS_EN_EL_MENU);
    let mut entradas = Vec::new();
    for (i, d) in sitios.iter().enumerate() {
        if i == 1 {
            entradas.push(EntradaMenu {
                id: 0,
                texto: String::new(),
            });
        }
        entradas.push(EntradaMenu {
            id: i as u32 + 1,
            texto: if i == 0 {
                textos.t("guardar-de-paso-guardados")
            } else {
                con_chat(textos, "guardar-de-paso-en", &d.nombre)
            },
        });
    }
    entradas.push(EntradaMenu {
        id: 0,
        texto: String::new(),
    });
    entradas.push(EntradaMenu {
        id: ID_COPIA,
        texto: textos.t("guardar-de-paso-copia"),
    });
    let raton = pindesk_shell::overlay::raton_en_pantalla();
    let pulsado = menu_emergente(padre, raton.x, raton.y, &entradas);
    if pulsado == Some(ID_COPIA) {
        guardar_copia_tal_cual(padre, original, textos);
        return false;
    }
    let Some(elegido) = pulsado.and_then(|id| sitios.get((id as usize).checked_sub(1)?)) else {
        return false;
    };
    match guardar(raiz, elegido.chat.as_deref(), original, visor, anotado) {
        Ok(g) => {
            tracing::debug!(
                chat = %g.chat,
                mensaje = %g.mensaje.id,
                copia = %g.ruta.display(),
                "de paso: guardado desde su visor"
            );
            informar(
                padre,
                &textos.t("guardar-de-paso"),
                &con_chat(textos, "guardar-de-paso-hecho", &elegido.nombre),
            );
            true
        }
        Err(e) => {
            tracing::warn!(?e, ruta = %original.display(), "de paso: no se pudo guardar");
            informar(
                padre,
                &textos.t("guardar-de-paso"),
                &textos.t("guardar-de-paso-fallo"),
            );
            false
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_proyecto::almacen::Ficha;

    fn raiz(etiqueta: &str) -> PathBuf {
        let r =
            std::env::temp_dir().join(format!("pixpin-de-paso-{etiqueta}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        r
    }

    #[test]
    fn lo_que_colgaba_del_nombre_cuelga_del_de_la_copia() {
        assert_eq!(
            al_sitio_nuevo(
                "archivos/Informe.docx.pixpin-anotado/capa.excalidraw",
                "Informe.docx",
                "archivos/Informe (1).docx"
            ),
            "archivos/Informe (1).docx.pixpin-anotado/capa.excalidraw"
        );
        assert_eq!(
            al_sitio_nuevo(
                "archivos/Informe.docx.pixpin-lectura",
                "Informe.docx",
                "archivos/Informe.docx"
            ),
            "archivos/Informe.docx.pixpin-lectura"
        );
        // Lo que ya es del mensaje (anot-<uid>…) va tal cual.
        assert_eq!(
            al_sitio_nuevo(
                "android/pins/draw/anot-abc.vistas.json",
                "Informe.docx",
                "archivos/Informe (1).docx"
            ),
            "android/pins/draw/anot-abc.vistas.json"
        );
        // Caso negativo: otro fichero que empieza igual no es un hermano.
        assert_eq!(
            al_sitio_nuevo(
                "archivos/Informe.docx2.pixpin-lectura",
                "Informe.docx",
                "archivos/x.docx"
            ),
            "archivos/Informe.docx2.pixpin-lectura"
        );
    }

    #[test]
    fn lo_anotado_sin_guardar_se_queda_y_lo_demas_se_borra() {
        use std::time::Duration;
        let t0 = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        let despues = t0 + Duration::from_secs(60);
        // Solo por donde iba: nada anotado, fuera.
        assert_eq!(al_cerrar(None, None), AlCerrar::Borrar);
        // Anotado y sin guardar: se queda.
        assert_eq!(al_cerrar(Some(t0), None), AlCerrar::Conservar);
        // Guardado en un chat despues de anotar: fuera.
        assert_eq!(al_cerrar(Some(t0), Some(despues)), AlCerrar::Borrar);
        // Caso negativo: anotado otra vez despues de guardar, se queda.
        assert_eq!(al_cerrar(Some(despues), Some(t0)), AlCerrar::Conservar);
        assert!(es_anotado("Plano.pdf.pixpin-marcos"));
        assert!(es_anotado("hoja-1.excalidraw"));
        assert!(!es_anotado("Plano.pdf.pixpin-lectura"));
    }

    #[test]
    fn al_arrancar_se_poda_lo_viejo_y_lo_que_no_tiene_nada_anotado() {
        use std::time::Duration;
        let dia = Duration::from_secs(24 * 3600);
        let ahora = SystemTime::UNIX_EPOCH + dia * 1000;
        assert!(se_poda(None, ahora));
        assert!(!se_poda(Some(ahora - dia), ahora));
        assert!(!se_poda(
            Some(ahora - dia * DIAS_DE_LO_ANOTADO as u32),
            ahora
        ));
        assert!(se_poda(
            Some(ahora - dia * (DIAS_DE_LO_ANOTADO as u32 + 1)),
            ahora
        ));
        // Una fecha en el futuro (reloj cambiado) no se poda.
        assert!(!se_poda(Some(ahora + dia), ahora));
    }

    #[test]
    fn lo_ultimo_anotado_mira_dentro_de_las_subcarpetas() {
        let r = raiz("ultimo-anotado");
        assert_eq!(ultimo_anotado(&r), None);
        std::fs::write(r.join("Libro.epub.pixpin-lectura"), "12").unwrap();
        assert_eq!(ultimo_anotado(&r), None, "por donde iba no es anotar");
        let tinta = r.join("Libro.epub.pixpin-anotado");
        std::fs::create_dir_all(&tinta).unwrap();
        std::fs::write(tinta.join("capa.excalidraw"), "{}").unwrap();
        assert!(ultimo_anotado(&r).is_some());
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn las_hojas_cuentan_desde_uno_en_el_nombre() {
        assert_eq!(hoja_de("hoja-1.excalidraw"), Some(0));
        assert_eq!(hoja_de("hoja-12.excalidraw"), Some(11));
        for n in [
            "hoja-0.excalidraw",
            "capa.excalidraw",
            "hoja-x.excalidraw",
            "hoja-2.hoja",
        ] {
            assert_eq!(hoja_de(n), None, "{n}");
        }
    }

    #[test]
    fn el_menu_empieza_por_guardados_y_sigue_por_el_ultimo_tocado() {
        let mut indice = Indice::default();
        // Sin «Mensajes guardados» todavia: sale igual, para crearlo.
        assert_eq!(
            destinos(&indice, 5),
            vec![Destino {
                chat: None,
                nombre: almacen::NOMBRE_GUARDADOS.to_string(),
            }]
        );
        let mut viejo = Ficha::nueva("Viejo", 1, "PC");
        viejo.tocado = 10;
        let mut nuevo = Ficha::nueva("Nuevo", 1, "PC");
        nuevo.tocado = 20;
        let mut asistente = Ficha::nueva(almacen::NOMBRE_ASISTENTE, 1, "PC");
        almacen::poner_marca_asistente(&mut asistente);
        indice.proyectos = vec![viejo.clone(), asistente, nuevo.clone()];
        let d = destinos(&indice, 5);
        let nombres: Vec<&str> = d.iter().map(|d| d.nombre.as_str()).collect();
        assert_eq!(nombres, [almacen::NOMBRE_GUARDADOS, "Nuevo", "Viejo"]);
        assert_eq!(d[1].chat.as_deref(), Some(nuevo.id.as_str()));
        // Con tope: solo los mas recientes.
        assert_eq!(destinos(&indice, 1).len(), 2);
    }

    /// **Lo anotado de paso pasa al mensaje nuevo**: la tinta de un PDF de
    /// fuera acaba en `anot-<uid>-p<n>` con el codigo del mensaje, y sus
    /// marcos en `anot-<uid>.marcos.json`; el fichero y lo de fuera se quedan.
    #[test]
    fn un_pdf_de_fuera_entra_en_guardados_con_su_tinta_y_sus_marcos() {
        let r = raiz("pdf");
        let datos = r.join("datos");
        std::fs::create_dir_all(&datos).unwrap();
        let fuera = r.join("Descargas");
        std::fs::create_dir_all(&fuera).unwrap();
        let pdf = fuera.join("Plano de obra.pdf");
        std::fs::write(&pdf, b"%PDF-1.4 de prueba").unwrap();
        let tinta = crate::lector_tinta::ruta_de_hoja(&pdf, 1);
        std::fs::create_dir_all(tinta.parent().unwrap()).unwrap();
        let excalidraw = r#"{"type":"excalidraw","version":2,"elements":[]}"#;
        std::fs::write(&tinta, excalidraw).unwrap();
        std::fs::write(crate::marcos_doc::ruta(&pdf), "[[0,0,1,1]]").unwrap();
        assert!(es_de_paso(&datos, &pdf));

        let g = guardar(&datos, None, &pdf, Visor::Pdf, &[]).expect("guardado");
        let indice = Indice::leer(&datos);
        assert!(indice.buscar(&g.chat).is_some_and(|f| f.es_guardados()));
        assert_eq!(std::fs::read(&g.ruta).unwrap(), b"%PDF-1.4 de prueba");
        let uid = g.mensaje.uid.clone().unwrap();
        let base = pindesk_proyecto::anotado::Base {
            raiz: datos.clone(),
            chat: g.chat.clone(),
            base: pindesk_sincro::anotado::de_pagina(&uid, 1),
        };
        assert!(base.tinta().is_file(), "{}", base.tinta().display());
        let marcos = pindesk_proyecto::anotado::Base {
            base: pindesk_sincro::anotado::del_pdf(&uid),
            ..base
        }
        .fichero(pindesk_sincro::anotado::MARCOS);
        assert_eq!(std::fs::read_to_string(marcos).unwrap(), "[[0,0,1,1]]");
        // Lo de fuera no se toca y la copia ya no es de paso.
        assert!(pdf.is_file() && tinta.is_file());
        assert!(!es_de_paso(&datos, &g.ruta));
        // Otra vez el mismo: otro mensaje, con su propio codigo.
        let g2 = guardar(&datos, Some(&g.chat), &pdf, Visor::Pdf, &[]).expect("otra vez");
        assert_ne!(g2.mensaje.uid, g.mensaje.uid);
        assert_ne!(g2.ruta, g.ruta);
        let _ = std::fs::remove_dir_all(&r);
    }
}
