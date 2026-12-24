//! **Lo que un Android le quito a este PC antes de actualizarse** (`bases1`).
//!
//! Un Android con `bases1` no manda las `propiedades` a quien no la dice, y
//! un PC de antes de decirla guardaba lo que le llegaba tal cual: se quedaba
//! sin ellas. Al actualizarse, en su primera vuelta con otro aparato, esa
//! falta pasaba por un borrado y se perdian en todos.
//!
//! La primera vez que esta version mira un chat, antes de decirle nada a
//! nadie, se las devuelve: siguen en el contenido de lo acordado con alguno
//! de los demas (`sincro/base`, `sincro/objetos`). Se escriben aqui, asi que
//! da igual con quien se sincronice antes. **Una sola vez por chat**: lo que
//! se quite despues es a proposito y no vuelve.
//!
//! Lo recuperado puede ser viejo: quien las quito pudo cambiarlas luego. Por
//! eso se apunta que es (`sincro/recuperado.json`, no viaja) y, en la primera
//! vuelta con cada uno, lo que el no conocia y no se cambio aqui no se le
//! ensena ([`crate::para_el_par`]): si tiene otra cosa, gana la suya.

use std::collections::{BTreeMap, BTreeSet};
use std::io;

use serde::{Deserialize, Serialize};

use crate::base::Base;
use crate::bases1::{self, propiedades};
use crate::canonico::Json;
use crate::disco::{self, Disco};
use crate::kotlin;
use crate::para_el_par::Acuerdo;

/// Un chat ya mirado.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DelChat {
    /// Ya esta todo escrito. Sin esto, un apagon entre medias: se repite.
    hecho: bool,
    /// Codigo unico (vacio, el proyecto) → las `propiedades` devueltas.
    que: BTreeMap<String, String>,
}

impl DelChat {
    pub fn de<D: Disco + ?Sized>(d: &D, chat: &str) -> DelChat {
        leer(d).remove(chat).unwrap_or_default()
    }

    pub fn vacio(&self) -> bool {
        self.que.is_empty()
    }

    pub fn tiene(&self, clave: &str) -> bool {
        self.que.contains_key(clave)
    }

    /// Si `v` es lo que se recupero en `clave`.
    pub fn es(&self, clave: &str, coleccion: &str, propiedad: &str, v: &Json) -> bool {
        self.que
            .get(clave)
            .and_then(|t| Json::analizar(t).ok())
            .is_some_and(|p| valor(Some(&p), coleccion, propiedad) == Some(v))
    }

    /// `llega` sin lo recuperado que `mio` ya no tiene asi: se quito o cambio
    /// despues, y quien lo trae aun no lo sabe.
    pub fn sin_lo_viejo(&self, clave: &str, llega: Json, mio: Option<&Json>) -> Json {
        let (Some(p), Some(mio)) = (propiedades(&llega).filter(|_| self.tiene(clave)), mio) else {
            return llega;
        };
        let quedan = quitar(p, |c, k, v| {
            valor(propiedades(mio), c, k) != Some(v) && self.es(clave, c, k, v)
        });
        con_propiedades(&llega, quedan)
    }
}

/// `m` sin las `propiedades` que diga `fuera` (coleccion, propiedad, valor).
/// `None` si no hay ninguna que quitar.
pub fn sin_estas(m: &Json, fuera: impl Fn(&str, &str, &Json) -> bool) -> Option<Json> {
    let quedan = quitar(propiedades(m)?, fuera);
    (Some(&quedan) != propiedades(m)).then(|| con_propiedades(m, quedan))
}

pub fn valor<'a>(p: Option<&'a Json>, coleccion: &str, propiedad: &str) -> Option<&'a Json> {
    let c = p?.como_objeto()?.obtener(coleccion)?;
    c.como_objeto()?.obtener(propiedad)
}

/// `propiedades` sin las que diga `fuera`; la coleccion que se queda sin
/// ninguna, tampoco.
fn quitar(p: &Json, fuera: impl Fn(&str, &str, &Json) -> bool) -> Json {
    let mut quedan = p.clone();
    let Json::Objeto(o) = &mut quedan else {
        return quedan;
    };
    for (coleccion, valores) in p.como_objeto().into_iter().flat_map(|o| o.iter()) {
        let Some(valores) = valores.como_objeto() else {
            continue;
        };
        let mut v = valores.clone();
        for (k, x) in valores.iter() {
            if fuera(coleccion, k, x) {
                v.quitar(k);
            }
        }
        if v.is_empty() && !valores.is_empty() {
            o.quitar(coleccion);
        } else {
            o.poner(coleccion, Json::Objeto(v));
        }
    }
    quedan
}

fn con_propiedades(m: &Json, p: Json) -> Json {
    let mut m = m.clone();
    if let Json::Objeto(o) = &mut m {
        if p.como_objeto().is_some_and(|p| p.is_empty()) {
            o.quitar("propiedades");
        } else {
            o.poner("propiedades", p);
        }
    }
    m
}

fn archivo<D: Disco + ?Sized>(d: &D) -> std::path::PathBuf {
    d.sincro().join("recuperado.json")
}

fn leer<D: Disco + ?Sized>(d: &D) -> BTreeMap<String, DelChat> {
    std::fs::read_to_string(archivo(d))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Los chats en los que ya se hizo [una_vez].
pub fn mirados<D: Disco + ?Sized>(d: &D) -> BTreeSet<String> {
    let l = leer(d).into_iter();
    l.filter(|(_, c)| c.hecho).map(|(chat, _)| chat).collect()
}

fn guardar<D: Disco + ?Sized>(d: &D, chat: &str, c: &DelChat) -> io::Result<()> {
    let mut todos = leer(d);
    todos.insert(chat.to_string(), c.clone());
    disco::escribir_atomico(&archivo(d), &serde_json::to_vec(&todos)?)
}

/// Lo acordado de `chat` con cada aparato (el nombre de su carpeta), lo
/// ultimo primero.
pub fn acordados<D: Disco + ?Sized>(d: &D, chat: &str) -> Vec<(String, Base)> {
    let nombre = format!("{}.json", disco::limpio(chat));
    let mut l: Vec<(std::time::SystemTime, String, Base)> =
        std::fs::read_dir(d.sincro().join("base"))
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let otro = e.file_name().to_string_lossy().to_string();
                let fecha = e.path().join(&nombre).metadata().ok()?.modified().ok()?;
                let b = d.base(&otro, chat)?;
                Some((fecha, otro, b))
            })
            .collect();
    l.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    l.into_iter().map(|(_, o, b)| (o, b)).collect()
}

/// Como era en `b` el mensaje `clave` o, vacia, el proyecto.
pub fn en_la_base<D: Disco + ?Sized>(d: &D, b: &Base, clave: &str) -> Option<Json> {
    if clave.is_empty() {
        return kotlin::proyecto_de_texto(b.proyecto.as_deref()?);
    }
    Json::analizar(&d.objeto(b.mensajes.obtener(clave)?)?).ok()
}

/// `mio` con lo que le quitaron, segun lo acordado con los demas. Si aqui
/// quedan algunas, solo se completan si hay prueba de que alguien se las
/// quito todas: si no, las que faltan las quito el usuario.
fn devuelto(mio: &Json, acordado: &[Json]) -> Option<Json> {
    let las_tenia = acordado.iter().find(|b| propiedades(b).is_some())?;
    let se_las_quitaron = acordado.iter().any(|b| propiedades(b).is_none());
    if propiedades(mio).is_some() && !se_las_quitaron {
        return None;
    }
    let m = if propiedades(mio).is_some() {
        bases1::sumar_propiedades(mio.clone(), Some(las_tenia))
    } else {
        con_propiedades(mio, propiedades(las_tenia)?.clone())
    };
    (m != *mio).then_some(m)
}

/// Lo que de `m` no estaba en `antes`.
fn lo_nuevo(m: &Json, antes: &Json) -> Option<String> {
    let nuevas = quitar(propiedades(m)?, |c, p, _| {
        valor(propiedades(antes), c, p).is_some()
    });
    Some(nuevas.a_texto())
}

/// **Devuelve a `chat` las `propiedades` que le quitaron**, si aun no se
/// hizo. Va antes de calcular lo que se le dice a nadie.
pub fn una_vez<D: Disco + ?Sized>(d: &D, chat: &str) -> io::Result<()> {
    let mut c = DelChat::de(d, chat);
    if c.hecho {
        return Ok(());
    }
    // Con quien ya se hablo con `bases1`, lo que falte es a proposito.
    let bases: Vec<Base> = acordados(d, chat)
        .into_iter()
        .filter(|(o, _)| !Acuerdo::leer(d, o).vale(chat, true))
        .map(|(_, b)| b)
        .collect();
    let mut poner = Vec::new();
    let mut proyecto = None;
    if !bases.is_empty() {
        let resumenes: BTreeMap<String, String> = d
            .apuntes(chat)?
            .into_iter()
            .filter(|a| !a.borrado)
            .map(|a| (a.sena, a.resumen))
            .collect();
        // Solo se abre lo acordado de lo que ya no esta igual.
        let distintos: BTreeSet<&String> = resumenes
            .iter()
            .filter(|(k, r)| {
                bases
                    .iter()
                    .any(|b| b.mensajes.obtener(k).is_some_and(|x| x != r.as_str()))
            })
            .map(|(k, _)| k)
            .collect();
        if !distintos.is_empty() {
            for (k, m) in d.mensajes_por_clave(chat)? {
                if !distintos.contains(&k) {
                    continue;
                }
                let acordado: Vec<Json> =
                    bases.iter().filter_map(|b| en_la_base(d, b, &k)).collect();
                if let Some(n) = devuelto(&m, &acordado) {
                    c.que.extend(lo_nuevo(&n, &m).map(|p| (k, p)));
                    poner.push(n.a_texto());
                }
            }
        }
        if let Some(p) = d.proyecto_portatil(chat)? {
            let acordado: Vec<Json> = bases.iter().filter_map(|b| en_la_base(d, b, "")).collect();
            if let Some(n) = devuelto(&p, &acordado) {
                c.que.extend(lo_nuevo(&n, &p).map(|p| (String::new(), p)));
                proyecto = Some(n);
            }
        }
    }
    if !poner.is_empty() || proyecto.is_some() {
        // Antes que lo escrito: nunca pasa por algo que puso el usuario.
        guardar(d, chat, &c)?;
        d.aplicar_mensajes(chat, &poner, &[], disco::ahora_ms())?;
        if let Some(p) = &proyecto {
            d.guardar_proyecto(p)?;
        }
    }
    c.hecho = true;
    guardar(d, chat, &c)
}
