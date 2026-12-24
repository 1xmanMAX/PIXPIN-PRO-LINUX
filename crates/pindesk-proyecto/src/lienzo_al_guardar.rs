//! **Guardar un lienzo sin pisar lo que llego mientras estaba abierto.**
//!
//! Quien abre un `.excalidraw`, lo tiene un rato en memoria y lo guarda al
//! final (el editor, el asistente, la tinta de los visores) escribia lo suyo
//! encima de lo que hubiera. Si entre medias la sincronizacion habia traido
//! lo del movil, se perdia aqui y, en la vuelta siguiente, tambien alli: la
//! base ya lo tenia y el PC no, que se lee como «lo borro».
//!
//! Aqui, si el fichero ya no es el que se leyo, se juntan las tres versiones
//! —lo leido, lo de aqui y lo del disco— con la fusion de la sincronizacion
//! (`pindesk_sincro::fusion`): entra lo nuevo de los dos, y lo que uno borro
//! se va si el otro no lo toco. Si lo del disco no se entiende, no se toca:
//! lo de aqui va a una copia a su lado y se dice.
//!
//! **Que nada se cuele en medio.** Leer, juntar y escribir va en un cerrojo
//! de este proceso y, si esta libre, con el turno de la sincronizacion
//! (`protocolo::ocupar`), que es el que usa ella para escribir. Si lo tiene
//! ella (una vuelta dura minutos y cerrar un lienzo no puede esperar), se
//! escribe igual, mirando que el fichero siga siendo el mismo justo antes de
//! sustituirlo, y **se repasa al acabar la vuelta** ([`repasar`]): lo que ella
//! escribiera sin haber visto lo de aqui se junta entonces.
//!
//! **Los croquis 3D, por el mismo camino** (24-dic-2026): un `.croquis.gz` se
//! lee y se escribe comprimido y se junta trazo a trazo con la fusion de los
//! croquis (`pindesk_sincro::croquis`); lo demas es igual.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use pindesk_motor2d::leidos::{Sello, sello_de};
use pindesk_sincro::canonico::Json;
use pindesk_sincro::fusion::{self, Criterio, Cuenta};
use pindesk_sincro::{croquis, disco, protocolo};
use serde_json::{Map, Value};

use crate::vista::DiscoPc;

/// Como quedo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Guardado {
    /// Escrito tal cual: nadie habia tocado el fichero.
    Tal,
    /// Escrito junto con lo que habia llegado. Quien siga editando tiene que
    /// releerlo.
    Junto,
    /// Lo del disco no se entiende: no se toco, y lo de aqui esta en esta
    /// copia.
    Aparte(PathBuf),
}

/// Lo que se sabe de como estaba el fichero al leerlo.
pub struct Antes<'a> {
    /// Su sello, tomado antes de leerlo. `None`: no estaba.
    pub sello: Option<Sello>,
    /// Su texto. Solo se pide si el sello cambio. `None`: no se sabe, y se
    /// junta todo.
    pub texto: &'a dyn Fn() -> Option<String>,
}

// ------------------------------------------------------------ juntar

/// **Junta lo de aqui con lo del disco**, a tres bandas. `None` si alguno no
/// es un lienzo que se deje juntar figura a figura.
pub fn juntar(base: Option<&str>, mio: &str, suyo: &str) -> Option<String> {
    let mut mio = leer(mio)?;
    let mut suyo = leer(suyo)?;
    let mut base = match base {
        Some(b) => Some(leer(b)?),
        None => None,
    };
    separar_los_nuevos(base.as_ref(), &mut mio, &suyo);
    listas_sin_id(base.as_mut(), &mut mio, &mut suyo);
    // Los tres por el mismo camino: un mismo numero escrito de dos maneras
    // (`1.0E-7`, `1e-7`) seria un cambio que no hizo nadie.
    let json = |m: Map<String, Value>| Json::de_valor(&Value::Object(m));
    let (base, mio, suyo) = (base.map(json), json(mio), json(suyo));
    let junto = fusion::json(
        base.as_ref(),
        Some(&mio),
        Some(&suyo),
        &Criterio::default(),
        &mut Cuenta::default(),
    )?;
    Some(junto.a_texto())
}

/// Si `ruta` es un croquis 3D y no un lienzo.
fn es_croquis(ruta: &Path) -> bool {
    ruta.file_name()
        .is_some_and(|n| croquis::es_croquis(&n.to_string_lossy()))
}

/// El texto de lo que hay en el disco. `None` si no se entiende.
fn texto_del_disco(ruta: &Path, bytes: &[u8]) -> Option<String> {
    if es_croquis(ruta) {
        croquis::texto_de(bytes).ok()
    } else {
        String::from_utf8(bytes.to_vec()).ok()
    }
}

/// [`juntar`], o la de los croquis.
fn juntar_en(ruta: &Path, base: Option<&str>, mio: &str, suyo: &str) -> Option<String> {
    if !es_croquis(ruta) {
        return juntar(base, mio, suyo);
    }
    let json = |t: &str| Json::analizar(t).ok().filter(|j| j.como_objeto().is_some());
    // Con una base que no se entiende se junta todo, como sin ella.
    croquis::juntar(
        base.and_then(json).as_ref(),
        &json(mio)?,
        &json(suyo)?,
        &Criterio::default(),
        &mut Cuenta::default(),
    )
    .map(|j| j.a_texto())
}

/// Un lienzo como objeto, con sus figuras con `id` y sin repetir. `None` si no
/// lo es, o si alguna figura no lleva `id` (no se sabria cual es cual).
fn leer(t: &str) -> Option<Map<String, Value>> {
    let Ok(Value::Object(mut m)) = serde_json::from_str::<Value>(t) else {
        return None;
    };
    let figuras = m
        .entry("elements")
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()?;
    // Dos figuras con el mismo id (los hubo, 13-oct-2026): la segunda, con
    // otro, el mismo en las tres versiones.
    let mut veces: HashMap<String, usize> = HashMap::new();
    for f in figuras {
        let id = f.get("id")?.as_str()?.to_string();
        let n = veces.entry(id.clone()).or_insert(0);
        *n += 1;
        if *n > 1 {
            f["id"] = Value::String(format!("{id}~{n}"));
        }
    }
    Some(m)
}

fn por_id(m: &Map<String, Value>) -> HashMap<&str, &Value> {
    m.get("elements")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|f| Some((f.get("id")?.as_str()?, f)))
        .collect()
}

/// **Las figuras que nacieron en los dos lados con el mismo `id`**: a las de
/// aqui, otro, tambien donde se nombran (el rotulo de una caja, la flecha
/// atada). Cada PC numera las suyas (`pc<n>`) desde la ultima que leyo, asi
/// que dos equipos con el mismo lienzo abierto dan el mismo a dos distintas, y
/// la fusion se quedaria con una. Si son iguales, es la misma, ya guardada.
fn separar_los_nuevos(
    base: Option<&Map<String, Value>>,
    mio: &mut Map<String, Value>,
    suyo: &Map<String, Value>,
) {
    let de_antes = base.map(por_id).unwrap_or_default();
    let alli = por_id(suyo);
    let chocan: Vec<String> = por_id(mio)
        .into_iter()
        .filter(|(i, f)| {
            !de_antes.contains_key(i)
                && alli
                    .get(i)
                    .is_some_and(|g| Json::de_valor(f) != Json::de_valor(g))
        })
        .map(|(i, _)| i.to_string())
        .collect();
    if chocan.is_empty() {
        return;
    }
    // Con la forma de los de aqui (`pc` y hexadecimal), por encima de todos.
    let mut n = por_id(mio)
        .into_keys()
        .chain(alli.into_keys())
        .filter_map(|i| u64::from_str_radix(i.strip_prefix("pc")?, 16).ok())
        .max()
        .unwrap_or(0);
    let nuevos: HashMap<String, String> = chocan
        .into_iter()
        .map(|i| {
            n = n.saturating_add(1);
            (i, format!("pc{n:x}"))
        })
        .collect();
    for v in mio.values_mut() {
        renombrar(v, &nuevos);
    }
}

/// Cambia los ids alli donde salgan enteros, menos en lo que se escribe.
fn renombrar(v: &mut Value, nuevos: &HashMap<String, String>) {
    match v {
        Value::String(t) => {
            if let Some(n) = nuevos.get(t.as_str()) {
                *t = n.clone();
            }
        }
        Value::Array(l) => l.iter_mut().for_each(|x| renombrar(x, nuevos)),
        Value::Object(m) => {
            for (k, x) in m.iter_mut() {
                if !matches!(
                    k.as_str(),
                    "text" | "originalText" | "rawText" | "name" | "nombre" | "link"
                ) {
                    renombrar(x, nuevos);
                }
            }
        }
        _ => {}
    }
}

/// **Las listas del lienzo sin `id`** (los clavos de soldar): la fusion las
/// tomaria enteras y se perderia lo de un lado. Aqui, como un conjunto: lo de
/// los dos, menos lo que cualquiera quito.
fn listas_sin_id(
    base: Option<&mut Map<String, Value>>,
    mio: &mut Map<String, Value>,
    suyo: &mut Map<String, Value>,
) {
    let vacio = Map::new();
    let base = base.map_or(&vacio, |b| &*b);
    let claves: Vec<String> = mio
        .iter()
        .filter(|(k, v)| {
            k.as_str() != "elements"
                && matches!((v, suyo.get(*k)), (Value::Array(m), Some(Value::Array(s)))
                    if m != s && !(con_id(m) && con_id(s)))
        })
        .map(|(k, _)| k.clone())
        .collect();
    for k in claves {
        let (Some(Value::Array(m)), Some(Value::Array(s))) = (mio.get(&k), suyo.get(&k)) else {
            continue;
        };
        let b: &[Value] = base
            .get(&k)
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice);
        let mut junta: Vec<Value> = m
            .iter()
            .filter(|x| s.contains(x) || !b.contains(x))
            .cloned()
            .collect();
        for x in s {
            if !b.contains(x) && !junta.contains(x) {
                junta.push(x.clone());
            }
        }
        mio.insert(k.clone(), Value::Array(junta.clone()));
        suyo.insert(k, Value::Array(junta));
    }
}

fn con_id(l: &[Value]) -> bool {
    l.iter().all(|x| x.get("id").is_some_and(Value::is_string))
}

/// Si dicen lo mismo, este como este escrito.
fn iguales(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let v = |t: &str| serde_json::from_str::<Value>(t).ok();
    matches!((v(a), v(b)), (Some(a), Some(b)) if Json::de_valor(&a) == Json::de_valor(&b))
}

// ------------------------------------------------------------ guardar

static CERROJO: Mutex<()> = Mutex::new(());

fn cerrojo() -> MutexGuard<'static, ()> {
    CERROJO.lock().unwrap_or_else(|e| e.into_inner())
}

/// El turno de la sincronizacion, si estaba libre. Se devuelve al soltarlo.
struct Turno(Option<DiscoPc>);

impl Turno {
    fn pedir(raiz: Option<&Path>) -> Turno {
        Turno(raiz.map(DiscoPc::nuevo).filter(protocolo::ocupar))
    }
}

impl Drop for Turno {
    fn drop(&mut self) {
        if let Some(d) = &self.0 {
            protocolo::soltar(d);
        }
    }
}

/// **Guarda `mio` en `ruta`**, junto con lo que hubiera llegado desde
/// `antes`. `raiz` es la carpeta de datos, para el turno de la sincronizacion
/// (`None`: lo de fuera de ella, que no se sincroniza).
pub fn guardar(
    raiz: Option<&Path>,
    ruta: &Path,
    antes: &Antes<'_>,
    mio: &str,
) -> io::Result<Guardado> {
    let raiz = raiz.filter(|r| ruta.starts_with(r));
    let _uno = cerrojo();
    let turno = Turno::pedir(raiz);
    if turno.0.is_some() {
        // Lo que espere de este mismo, antes: lo de ahora parte de ello.
        repasar_uno(ruta);
    }
    let base = std::cell::OnceCell::new();
    let base = || base.get_or_init(|| (antes.texto)()).as_deref();
    let (hecho, puesto) = escribir(ruta, antes.sello, &base, mio)?;
    if let Some(raiz) = raiz.filter(|_| turno.0.is_none())
        && let Some(puesto) = puesto
    {
        dejar_para_repasar(raiz, ruta, base().map(str::to_string), puesto);
    }
    Ok(hecho)
}

/// Junta si hace falta y escribe. Devuelve tambien lo que quedo escrito.
fn escribir<'b>(
    ruta: &Path,
    sello: Option<Sello>,
    base: &dyn Fn() -> Option<&'b str>,
    mio: &str,
) -> io::Result<(Guardado, Option<String>)> {
    loop {
        let ahora = sello_de(ruta);
        let del_disco = match std::fs::read(ruta) {
            Ok(b) => Some(b),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            // Existe y no se deja leer: no se sabe que hay.
            Err(_) => return aparte(ruta, mio),
        };
        let mut hecho = Guardado::Tal;
        let mut texto = mio.to_string();
        if let Some(b) = &del_disco
            && (ahora != sello || sello.is_none())
        {
            let Some(suyo) = texto_del_disco(ruta, b) else {
                return aparte(ruta, mio);
            };
            let suyo = suyo.as_str();
            if iguales(suyo, mio) {
                return Ok((Guardado::Tal, Some(suyo.to_string())));
            }
            let b = base();
            if !b.is_some_and(|b| iguales(b, suyo)) {
                let Some(junto) = juntar_en(ruta, b, mio, suyo) else {
                    return aparte(ruta, mio);
                };
                texto = junto;
                hecho = Guardado::Junto;
            }
        }
        // Lo lento (escribir y bajar) antes de volver a mirar: entre mirar y
        // cambiar el nombre no queda nada.
        let tmp = con_sufijo(ruta, ".guardar.tmp");
        if let Some(p) = ruta.parent() {
            std::fs::create_dir_all(p)?;
        }
        if es_croquis(ruta) {
            std::fs::write(&tmp, croquis::a_gz(&texto)?)?;
        } else {
            std::fs::write(&tmp, &texto)?;
        }
        pindesk_sistema::duradero::bajar(&tmp)?;
        let sigue = match std::fs::read(ruta) {
            Ok(b) => Some(b),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(_) => {
                let _ = std::fs::remove_file(&tmp);
                return aparte(ruta, mio);
            }
        };
        if sigue != del_disco {
            // Alguien escribio mientras se juntaba: otra vez, con lo suyo.
            continue;
        }
        disco::reemplazar(&tmp, ruta)?;
        return Ok((hecho, Some(texto)));
    }
}

/// La copia de cada fichero que no se entiende: quien lo vuelve a intentar
/// (los visores, cada poco) la pone al dia y no deja una cada vez.
static COPIAS: Mutex<Option<HashMap<PathBuf, PathBuf>>> = Mutex::new(None);

/// Lo de aqui, a una copia en `sin-juntar/`, al lado: un `.excalidraw` que se
/// abre arrastrandolo a un chat, en una carpeta que la sincronizacion no mira
/// (solo lo que esta suelto en `lienzos/`).
fn aparte(ruta: &Path, mio: &str) -> io::Result<(Guardado, Option<String>)> {
    let mut copias = COPIAS.lock().unwrap_or_else(|e| e.into_inner());
    let copias = copias.get_or_insert_with(HashMap::new);
    let copia = match copias.get(ruta).filter(|c| c.is_file()) {
        Some(c) => c.clone(),
        None => {
            let nombre = ruta
                .file_name()
                .map(|t| t.to_string_lossy().to_string())
                .unwrap_or_default();
            let (tronco, cola) = if es_croquis(ruta) {
                (nombre.trim_end_matches(".croquis.gz"), "croquis.gz")
            } else {
                (nombre.trim_end_matches(".excalidraw"), "excalidraw")
            };
            let ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            ruta.with_file_name("sin-juntar")
                .join(format!("{tronco}-{ms}.{cola}"))
        }
    };
    if let Some(p) = copia.parent() {
        std::fs::create_dir_all(p)?;
    }
    if es_croquis(ruta) {
        disco::escribir_atomico(&copia, &croquis::a_gz(mio)?)?;
    } else {
        disco::escribir_atomico(&copia, mio.as_bytes())?;
    }
    copias.insert(ruta.to_path_buf(), copia.clone());
    Ok((Guardado::Aparte(copia), None))
}

fn con_sufijo(ruta: &Path, sufijo: &str) -> PathBuf {
    let mut s = ruta.as_os_str().to_owned();
    s.push(sufijo);
    PathBuf::from(s)
}

// ------------------------------------------------------------ repasar

/// Lo escrito con la sincronizacion en marcha.
struct PorRepasar {
    raiz: PathBuf,
    base: Option<String>,
    puesto: String,
}

static POR_REPASAR: Mutex<Option<HashMap<PathBuf, PorRepasar>>> = Mutex::new(None);

fn por_repasar() -> MutexGuard<'static, Option<HashMap<PathBuf, PorRepasar>>> {
    POR_REPASAR.lock().unwrap_or_else(|e| e.into_inner())
}

fn dejar_para_repasar(raiz: &Path, ruta: &Path, base: Option<String>, puesto: String) {
    let mut g = por_repasar();
    let lista = g.get_or_insert_with(|| {
        // El primero lanza el hilo, que se va cuando no queda nada.
        let _ = std::thread::Builder::new()
            .name("repasar-lienzos".into())
            .spawn(|| {
                loop {
                    std::thread::sleep(Duration::from_millis(400));
                    if repasar() == 0 {
                        return;
                    }
                }
            });
        HashMap::new()
    });
    match lista.get_mut(ruta) {
        // Guardado dos veces en la misma vuelta: la base, la primera.
        Some(p) => p.puesto = puesto,
        None => {
            lista.insert(
                ruta.to_path_buf(),
                PorRepasar {
                    raiz: raiz.to_path_buf(),
                    base,
                    puesto,
                },
            );
        }
    }
}

/// **Repasa lo que se guardo durante una vuelta**, si ya acabo: si ella
/// escribio encima sin haberlo visto, se juntan. Devuelve cuantos esperan
/// todavia.
pub fn repasar() -> usize {
    let _uno = cerrojo();
    let rutas: Vec<(PathBuf, PathBuf)> = por_repasar()
        .iter()
        .flatten()
        .map(|(r, p)| (r.clone(), p.raiz.clone()))
        .collect();
    for (ruta, raiz) in rutas {
        let turno = Turno::pedir(Some(&raiz));
        if turno.0.is_some() {
            repasar_uno(&ruta);
        }
    }
    let mut g = por_repasar();
    let quedan = g.as_ref().map_or(0, HashMap::len);
    if quedan == 0 {
        *g = None;
    }
    quedan
}

/// Con el cerrojo y el turno: junta lo que se guardo de `ruta` con lo que
/// la vuelta dejo encima.
fn repasar_uno(ruta: &Path) {
    let Some(p) = por_repasar().as_mut().and_then(|l| l.remove(ruta)) else {
        return;
    };
    match std::fs::read(ruta).map(|b| texto_del_disco(ruta, &b)) {
        // Se fue con su mensaje: borrado a proposito.
        Err(_) => return,
        Ok(Some(s)) if iguales(&s, &p.puesto) => return,
        Ok(_) => {}
    }
    let base = p.base.as_deref();
    let _ = escribir(ruta, None, &|| base, &p.puesto);
}

#[cfg(test)]
mod pruebas;
