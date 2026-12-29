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
//! escribiera sin haber visto lo de aqui se junta entonces. Lo que espera
//! ([`pendientes`]) cuenta con todos los guardados de esa vuelta, no solo con
//! el ultimo, y esta en el disco antes que el lienzo: si PinDesk se cierra a
//! medias, se repasa al volver a abrirlo ([`recuperar`]).
//!
//! **Los croquis 3D, por el mismo camino** (24-dic-2026): un `.croquis.gz` se
//! lee y se escribe comprimido y se junta trazo a trazo con la fusion de los
//! croquis (`pindesk_sincro::croquis`); lo demas es igual.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use pindesk_motor2d::leidos::{Sello, sello_de};
use pindesk_sincro::canonico::Json;
use pindesk_sincro::fusion::{self, Criterio, Cuenta};
use pindesk_sincro::{croquis, disco, protocolo};
use serde_json::{Map, Value};

use crate::vista::DiscoPc;

pub mod en_vivo;
mod pendientes;
use pendientes::Pendiente;
pub use pendientes::{con_lo_que_espera, olvidar_la_sesion, recuperar, repasar};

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
    /// Su texto. `None`: no se sabe, y se junta todo si el sello cambio.
    pub texto: &'a dyn Fn() -> Option<String>,
}

// ------------------------------------------------------------ juntar

/// **Junta lo de aqui con lo del disco**, a tres bandas. `None` si alguno no
/// es un lienzo que se deje juntar figura a figura.
pub fn juntar(base: Option<&str>, mio: &str, suyo: &str) -> Option<String> {
    juntar_y_nombres(base, mio, suyo).map(|(t, _)| t)
}

/// Los `id` que cambiaron al juntar: el de antes y el de ahora.
type Nombres = HashMap<String, String>;

/// [`juntar`], y que figuras de aqui cambiaron de `id`.
fn juntar_y_nombres(base: Option<&str>, mio: &str, suyo: &str) -> Option<(String, Nombres)> {
    let mut mio = leer(mio)?;
    let mut suyo = leer(suyo)?;
    let mut base = match base {
        Some(b) => Some(leer(b)?),
        None => None,
    };
    let nombres = separar_los_nuevos(base.as_ref(), &mut mio, &suyo);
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
    Some((junto.a_texto(), nombres))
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
fn juntar_en(ruta: &Path, base: Option<&str>, mio: &str, suyo: &str) -> Option<(String, Nombres)> {
    if !es_croquis(ruta) {
        return juntar_y_nombres(base, mio, suyo);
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
    // Cada trazo de un croquis lleva un `id` al azar: no hay dos iguales.
    .map(|j| (j.a_texto(), Nombres::new()))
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
/// atada). Hasta dic-2026 cada PC numeraba las suyas (`pc<n>`) desde la ultima
/// que leyo, y dos equipos con el mismo lienzo abierto daban el mismo a dos
/// distintas; uno sin actualizar lo sigue haciendo. La fusion se quedaria con
/// una. Si son iguales, es la misma, ya guardada.
fn separar_los_nuevos(
    base: Option<&Map<String, Value>>,
    mio: &mut Map<String, Value>,
    suyo: &Map<String, Value>,
) -> Nombres {
    let de_antes = base.map(por_id).unwrap_or_default();
    let alli = por_id(suyo);
    let mut chocan: Vec<String> = por_id(mio)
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
        return Nombres::new();
    }
    // Siempre los mismos nombres para lo mismo.
    chocan.sort();
    let nuevos: Nombres = {
        let mias = por_id(mio);
        chocan
            .into_iter()
            .map(|i| {
                let n = otro_nombre(&i, mias[i.as_str()]);
                (i, n)
            })
            .collect()
    };
    for v in mio.values_mut() {
        renombrar(v, &nuevos);
    }
    nuevos
}

/// Un `id` para la figura `f`, que se llamaba `id`, y que no de nadie mas:
/// siempre el mismo para la misma, que se calcula mas de una vez.
fn otro_nombre(id: &str, f: &Value) -> String {
    let mut h = pindesk_sincro::canonico::sha256_hex(format!("{id} {f}").as_bytes());
    h.truncate(21);
    h
}

/// **Lo que se cambio aqui y en el disco esta borrado, se queda** como se
/// dejo, igual que si alli faltara: la vuelta puede volver a ensenar algo ya
/// borrado, y quien lo cambia lo tiene delante. Sin esto, el cambio entraba en
/// la figura borrada (`isDeleted`) y no se veia.
fn rescatar_lo_cambiado(base: &mut String, mio: &str, sobre: &str) {
    let (Some(mut b), Some(m), Some(s)) = (leer(base), leer(mio), leer(sobre)) else {
        return;
    };
    let borrada = |f: &Value| f.get("isDeleted") == Some(&Value::Bool(true));
    let (m, s) = (por_id(&m), por_id(&s));
    let Some(figuras) = b.get_mut("elements").and_then(Value::as_array_mut) else {
        return;
    };
    let mut hay = false;
    for f in figuras {
        let Some(id) = f.get("id").and_then(Value::as_str) else {
            continue;
        };
        if let (Some(m), Some(s)) = (m.get(id), s.get(id))
            && borrada(s)
            && !borrada(m)
            && *m != &*f
        {
            *f = (*s).clone();
            hay = true;
        }
    }
    if hay {
        *base = Value::Object(b).to_string();
    }
}

/// Cambia los ids alli donde salgan enteros, menos en lo que se escribe.
fn renombrar(v: &mut Value, nuevos: &Nombres) {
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

/// Mientras viva, nadie guarda: lo pide la vuelta para poner lo suyo
/// (`Disco::antes_de_poner`). Sin esto, entre mirar el fichero y sustituirlo
/// cabia lo que ella escribiera, y se tapaba sin haberlo visto.
pub(crate) fn mientras_se_pone() -> impl std::any::Any {
    cerrojo()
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
    let esperando = raiz.and_then(|r| pendientes::de(r, ruta));
    let base = std::cell::OnceCell::new();
    let base = || base.get_or_init(|| (antes.texto)()).as_deref();
    loop {
        let ahora = sello_de(ruta);
        let Ok(bytes) = leer_bytes(ruta) else {
            // Existe y no se deja leer: no se sabe que hay.
            return aparte_con(raiz, ruta, esperando, base(), mio);
        };
        let suyo = match &bytes {
            Some(b) => match texto_del_disco(ruta, b) {
                Some(t) => Some(t),
                None => return aparte_con(raiz, ruta, esperando, base(), mio),
            },
            None => None,
        };
        // 1. Lo del disco, con lo que esperaba de este fichero si la vuelta
        // escribio encima: el guardado de ahora puede partir de ello.
        let mut nombres = Vec::new();
        let mut pisado = false;
        let mut sobre = suyo.clone();
        if let (Some(p), Some(s)) = (&esperando, &suyo)
            && !iguales(s, &p.puesto)
        {
            let Some((t, n)) = p.poner_sobre(ruta, s) else {
                return aparte_con(raiz, ruta, esperando, base(), mio);
            };
            (sobre, nombres, pisado) = (Some(t), n, true);
        }
        // 2. Y sobre eso, lo de ahora con su propia base.
        // Un croquis se guarda cada segundo y su base es el texto tal cual: se
        // compara, que dos escrituras en el mismo tic del reloj del disco y
        // del mismo largo dan el mismo sello. La de un lienzo pasa por
        // `excalidraw::escribir` y no sale letra a letra: vale el sello.
        let mismo_texto = || base().is_none_or(|b| Some(b) == suyo.as_deref());
        let intacto = !pisado
            && antes.sello.is_some()
            && ahora == antes.sello
            && (!es_croquis(ruta) || mismo_texto());
        let texto = match sobre.as_deref() {
            None => mio.to_string(),
            Some(_) if intacto => mio.to_string(),
            Some(s) if iguales(s, mio) => s.to_string(),
            Some(s) if base().is_some_and(|b| iguales(b, s)) => mio.to_string(),
            Some(s) => {
                let (mut b, m) = pendientes::con_los_nombres_de_ahora(ruta, base(), mio, &nombres);
                if !es_croquis(ruta)
                    && let Some(b) = &mut b
                {
                    rescatar_lo_cambiado(b, &m, s);
                }
                match juntar_en(ruta, b.as_deref(), &m, s) {
                    Some((t, _)) => t,
                    None => return aparte_con(raiz, ruta, esperando, base(), mio),
                }
            }
        };
        let hecho = if texto == mio || iguales(&texto, mio) {
            Guardado::Tal
        } else {
            Guardado::Junto
        };
        let cambia = suyo.as_deref() != Some(texto.as_str());
        // 3. Apuntarlo antes de escribirlo, si la vuelta esta en marcha: ella
        // puede haber leido ya el de antes. Con algo apuntado, tambien.
        let apunte = match (raiz, &esperando) {
            (Some(r), Some(p)) => Some((r, p.clone())),
            (Some(r), None) if turno.0.is_none() && cambia => {
                Some((r, Pendiente::nuevo(suyo.clone())))
            }
            _ => None,
        };
        let apunte = apunte.map(|(r, mut p)| {
            if pisado {
                p.base = suyo.clone();
            }
            p.anotar(ruta, sobre.as_deref(), &texto);
            if turno.0.is_none()
                && cambia
                && let Some(s) = &suyo
            {
                p.guardar_lo_tapado(r, ruta, s);
            }
            (r, p)
        });
        let tmp = cambia.then(|| preparar(ruta, &texto)).transpose()?;
        if let Some((r, p)) = apunte {
            pendientes::apuntar(r, ruta, p);
        }
        if let Some(tmp) = tmp
            && !poner(&tmp, ruta, &bytes)?
        {
            // Alguien escribio mientras se juntaba: otra vez, con lo suyo.
            continue;
        }
        pendientes::recordar_nombres(ruta, nombres);
        if turno.0.is_some()
            && let Some(r) = raiz
        {
            pendientes::olvidar(r, ruta);
        }
        return Ok(hecho);
    }
}

/// Lo que hay en `ruta`; `None` si no esta.
fn leer_bytes(ruta: &Path) -> io::Result<Option<Vec<u8>>> {
    match std::fs::read(ruta) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

fn temporal(ruta: &Path) -> PathBuf {
    let mut s = ruta.as_os_str().to_owned();
    s.push(".guardar.tmp");
    PathBuf::from(s)
}

/// Lo lento (escribir y bajar), antes de volver a mirar: entre mirar y cambiar
/// el nombre ([`poner`]) no queda nada.
fn preparar(ruta: &Path, texto: &str) -> io::Result<PathBuf> {
    let tmp = temporal(ruta);
    if let Some(p) = ruta.parent() {
        std::fs::create_dir_all(p)?;
    }
    if es_croquis(ruta) {
        std::fs::write(&tmp, croquis::a_gz(texto)?)?;
    } else {
        std::fs::write(&tmp, texto)?;
    }
    pindesk_sistema::duradero::bajar(&tmp)?;
    Ok(tmp)
}

/// Pone `tmp` en su sitio si alli sigue habiendo `habia`; si no, `false`.
fn poner(tmp: &Path, ruta: &Path, habia: &Option<Vec<u8>>) -> io::Result<bool> {
    if leer_bytes(ruta)? != *habia {
        return Ok(false);
    }
    disco::reemplazar(tmp, ruta)?;
    Ok(true)
}

/// Lo de ahora, aparte, junto con lo que esperaba del mismo fichero: la copia
/// es una sola y no puede perder lo de otra ventana.
fn aparte_con(
    raiz: Option<&Path>,
    ruta: &Path,
    esperando: Option<Pendiente>,
    base: Option<&str>,
    mio: &str,
) -> io::Result<Guardado> {
    let Some((raiz, mut p)) = raiz.zip(esperando) else {
        return aparte(ruta, mio);
    };
    let texto = juntar_en(ruta, base, mio, &p.puesto).map_or_else(|| mio.to_string(), |(t, _)| t);
    let antes = p.puesto.clone();
    p.anotar(ruta, Some(&antes), &texto);
    pendientes::apuntar(raiz, ruta, p);
    aparte(ruta, &texto)
}

/// La copia de cada fichero que no se entiende: quien lo vuelve a intentar
/// (los visores, cada poco) la pone al dia y no deja una cada vez.
static COPIAS: Mutex<Option<HashMap<PathBuf, PathBuf>>> = Mutex::new(None);

/// Lo de aqui, a una copia en `sin-juntar/`, al lado: un `.excalidraw` que se
/// abre arrastrandolo a un chat, en una carpeta que la sincronizacion no mira
/// (solo lo que esta suelto en `lienzos/`).
fn aparte(ruta: &Path, mio: &str) -> io::Result<Guardado> {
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
    Ok(Guardado::Aparte(copia))
}

#[cfg(test)]
mod pruebas;
