//! **El croquis 3D del movil, para escribirlo sin perder nada** (24-dic-2026).
//!
//! Android guarda cada croquis en `croquis3d/<id>.croquis.gz`: el JSON de
//! `Croquis3D.kt` en gzip, sin los campos que valen lo de fabrica
//! (`encodeDefaults = false`). Aqui esta lo que toca a su **formato**, aparte
//! de lo que se ve (eso es `pindesk_cad::croquis`):
//!
//! - [`Documento`]: el croquis entero tal como se leyo, sobre el arbol
//!   [`Json`] que conserva cada numero como estaba escrito. Los campos y las
//!   cosas que este programa no conoce se quedan donde estan; se cambia un
//!   trazo y los demas no se mueven ni una cifra. Cada cambio ([`Cambio`]) se
//!   puede deshacer, tambien despues de juntar lo que llego de otro aparato.
//! - [`juntar`]: la fusion a tres bandas de siempre ([`crate::fusion`], la de
//!   Android: por el `id` de cada trazo y propiedad a propiedad), con tres
//!   arreglos que un croquis necesita. Es la misma al sincronizar y al
//!   guardar con el croquis abierto.
//!
//! Los arreglos:
//!
//! 1. **Una lista que falta es una lista vacia.** Kotlin no escribe
//!    `"trazos"` si no queda ninguno; la fusion general lo lee como «borro la
//!    clave entera», y con cualquier cambio en el otro lado volvia todo lo
//!    borrado.
//! 2. **Los puntos y sus listas paralelas van juntos.** `presiones`,
//!    `tiempos` y `normales` llevan uno por punto. Si un lado recorto el
//!    trazo y el otro lo movio, los puntos salian de uno y el pulso del otro,
//!    con largos distintos.
//! 3. **Un grupo con algo dentro no se va.** El que se quedo vacio en un lado
//!    y recibio un trazo en el otro sigue estando.

use std::collections::HashSet;
use std::io::{Read, Write};

use crate::canonico::{Json, Objeto, double_de_kotlin};
use crate::fusion::{self, Criterio, Cuenta};

/// Las listas de un croquis cuyas cosas llevan `id`.
pub const LISTAS: [&str; 7] = [
    "trazos", "laminas", "grupos", "imagenes", "vistas", "puntas", "modelos",
];

/// Las que llevan un valor por punto del trazo.
const PARALELAS: [&str; 3] = ["presiones", "tiempos", "normales"];

/// Un croquis no llega ni de lejos a esto descomprimido: mas es un fichero
/// roto o malicioso.
const TOPE: u64 = 512 << 20;

/// Si `rel` es el fichero de un croquis.
pub fn es_croquis(rel: &str) -> bool {
    rel.ends_with(".croquis.gz")
}

/// El texto de unos bytes: gzip (el fichero) o JSON a secas (el de dentro de
/// un `.pindesk`).
pub fn texto_de(bytes: &[u8]) -> Result<String, String> {
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return String::from_utf8(bytes.to_vec()).map_err(|_| "no es texto".to_string());
    }
    let mut s = String::new();
    flate2::read::GzDecoder::new(bytes)
        .take(TOPE + 1)
        .read_to_string(&mut s)
        .map_err(|e| format!("gzip: {e}"))?;
    if s.len() as u64 > TOPE {
        return Err("demasiado grande".into());
    }
    Ok(s)
}

/// El texto comprimido, como lo guarda Android.
pub fn a_gz(texto: &str) -> std::io::Result<Vec<u8>> {
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    gz.write_all(texto.as_bytes())?;
    gz.finish()
}

/// Un numero como lo escribe Kotlin (`1.0`, `7.2E-12`). Lo que no es finito
/// no es JSON y dejaria el croquis sin abrir en los dos aparatos: va un cero.
pub fn numero(v: f64) -> Json {
    Json::Literal(double_de_kotlin(if v.is_finite() { v } else { 0.0 }))
}

/// **Un `id` como los de Android** (`randomId`): 21 letras al azar.
pub fn nuevo_id() -> String {
    use rand_core::RngCore;
    const LETRAS: &[u8; 64] = b"useandom-26T198340PX75pxJACKVERYMINDBUSHWOLF_GQZbfghjklqvwyzrict";
    let mut b = [0u8; 21];
    rand_core::OsRng.fill_bytes(&mut b);
    b.iter()
        .map(|x| LETRAS[(x & 63) as usize] as char)
        .collect()
}

fn id_de(e: &Json) -> Option<&str> {
    e.como_objeto()?.obtener("id")?.como_cadena()
}

// ------------------------------------------------------------ el documento

/// Un cambio en el croquis, con lo de antes y lo de despues.
#[derive(Debug, Clone, PartialEq)]
pub enum Cambio {
    /// Una cosa de una de las [`LISTAS`]: `None` es «no esta». `sitio` es su
    /// posicion en la lista (si se quito, donde estaba).
    Cosa {
        lista: String,
        id: String,
        sitio: usize,
        antes: Option<Json>,
        despues: Option<Json>,
    },
    /// Un campo suelto del croquis (`colorDelFondo`, `sol`...).
    Campo {
        clave: String,
        antes: Option<Json>,
        despues: Option<Json>,
    },
}

impl Cambio {
    /// El que lo deja como estaba.
    pub fn al_reves(&self) -> Cambio {
        match self.clone() {
            Cambio::Cosa {
                lista,
                id,
                sitio,
                antes,
                despues,
            } => Cambio::Cosa {
                lista,
                id,
                sitio,
                antes: despues,
                despues: antes,
            },
            Cambio::Campo {
                clave,
                antes,
                despues,
            } => Cambio::Campo {
                clave,
                antes: despues,
                despues: antes,
            },
        }
    }
}

/// El croquis entero, como se leyo.
#[derive(Debug, Default)]
pub struct Documento {
    raiz: Objeto,
    sitios: std::cell::RefCell<Sitios>,
}

/// Donde esta cada cosa de cada lista, para no recorrerla entera cada vez que
/// se cambian miles. Se hace cuando se pregunta varias veces seguidas sin que
/// entre ni salga nada; no es parte del documento.
#[derive(Debug, Default)]
struct Sitios {
    de: std::collections::HashMap<String, std::collections::HashMap<String, usize>>,
    preguntas: usize,
}

impl Clone for Documento {
    fn clone(&self) -> Documento {
        Documento::de_raiz(self.raiz.clone())
    }
}

impl PartialEq for Documento {
    fn eq(&self, otro: &Documento) -> bool {
        self.raiz == otro.raiz
    }
}

impl Documento {
    pub fn nuevo() -> Documento {
        Documento::default()
    }

    fn de_raiz(raiz: Objeto) -> Documento {
        Documento {
            raiz,
            sitios: Default::default(),
        }
    }

    /// De los bytes del fichero, o del JSON de un `.pindesk`.
    pub fn leer(bytes: &[u8]) -> Result<Documento, String> {
        Documento::de_texto(&texto_de(bytes)?)
    }

    pub fn de_texto(texto: &str) -> Result<Documento, String> {
        match Json::analizar(texto).map_err(|e| e.to_string())? {
            Json::Objeto(raiz) => Ok(Documento::de_raiz(raiz)),
            _ => Err("no es un croquis".into()),
        }
    }

    /// Como se guarda: sin tocar nada, es lo que se leyo.
    pub fn texto(&self) -> String {
        self.raiz.a_texto()
    }

    pub fn campo(&self, clave: &str) -> Option<&Json> {
        self.raiz.obtener(clave)
    }

    pub fn raiz(&self) -> &Objeto {
        &self.raiz
    }

    pub fn lista(&self, lista: &str) -> &[Json] {
        self.raiz
            .obtener(lista)
            .and_then(Json::como_lista)
            .unwrap_or(&[])
    }

    pub fn sitio_de(&self, lista: &str, id: &str) -> Option<usize> {
        /// Preguntando menos, sale mejor recorrer la lista.
        const PARA_APUNTARLOS: usize = 8;
        let l = self.lista(lista);
        let mut s = self.sitios.borrow_mut();
        s.preguntas += 1;
        if s.preguntas > PARA_APUNTARLOS && !s.de.contains_key(lista) {
            let mut v = std::collections::HashMap::with_capacity(l.len());
            for (i, e) in l.iter().enumerate() {
                if let Some(id) = id_de(e) {
                    v.entry(id.to_string()).or_insert(i);
                }
            }
            s.de.insert(lista.to_string(), v);
        }
        match s.de.get(lista) {
            Some(v) => v.get(id).copied(),
            None => l.iter().position(|e| id_de(e) == Some(id)),
        }
    }

    pub fn cosa(&self, lista: &str, id: &str) -> Option<&Objeto> {
        self.lista(lista)[self.sitio_de(lista, id)?].como_objeto()
    }

    /// **Pone una cosa nueva** al final de su lista. `None` si no lleva `id`
    /// o ya hay una con el.
    pub fn anadir(&mut self, lista: &str, cosa: Objeto) -> Option<Cambio> {
        let id = cosa.obtener("id")?.como_cadena()?.to_string();
        if self.sitio_de(lista, &id).is_some() {
            return None;
        }
        let c = Cambio::Cosa {
            lista: lista.into(),
            id,
            sitio: self.lista(lista).len(),
            antes: None,
            despues: Some(Json::Objeto(cosa)),
        };
        self.hacer(&c).then_some(c)
    }

    pub fn quitar(&mut self, lista: &str, id: &str) -> Option<Cambio> {
        let c = Cambio::Cosa {
            lista: lista.into(),
            id: id.into(),
            sitio: self.sitio_de(lista, id)?,
            antes: Some(Json::Objeto(self.cosa(lista, id)?.clone())),
            despues: None,
        };
        self.hacer(&c).then_some(c)
    }

    /// Cambia campos de una cosa; los demas, conocidos o no, se quedan.
    /// `None` si no esta o si no cambio nada.
    pub fn cambiar(
        &mut self,
        lista: &str,
        id: &str,
        con: impl FnOnce(&mut Objeto),
    ) -> Option<Cambio> {
        let antes = self.cosa(lista, id)?.clone();
        let mut despues = antes.clone();
        con(&mut despues);
        if despues == antes || despues.obtener("id") != antes.obtener("id") {
            return None;
        }
        let c = Cambio::Cosa {
            lista: lista.into(),
            id: id.into(),
            sitio: self.sitio_de(lista, id)?,
            antes: Some(Json::Objeto(antes)),
            despues: Some(Json::Objeto(despues)),
        };
        self.hacer(&c).then_some(c)
    }

    /// Un campo suelto: `None` lo quita (vuelve a lo de fabrica).
    pub fn poner_campo(&mut self, clave: &str, valor: Option<Json>) -> Option<Cambio> {
        let antes = self.raiz.obtener(clave).cloned();
        if antes == valor {
            return None;
        }
        let c = Cambio::Campo {
            clave: clave.into(),
            antes,
            despues: valor,
        };
        self.hacer(&c).then_some(c)
    }

    /// **Hace un cambio** (tambien el de rehacer y, al reves, el de
    /// deshacer). Si lo que hay ya no es lo de `antes` —llego algo de otro
    /// aparato entre medias—, se juntan las tres versiones en vez de pisarlo.
    /// Devuelve si cambio algo.
    pub fn hacer(&mut self, c: &Cambio) -> bool {
        match c {
            Cambio::Cosa {
                lista,
                id,
                sitio,
                antes,
                despues,
            } => {
                let hay = self.sitio_de(lista, id);
                let ahora = hay.map(|i| &self.lista(lista)[i]);
                let queda = tres(antes.as_ref(), despues.as_ref(), ahora);
                if queda.as_ref() == ahora {
                    return false;
                }
                // Si entra, sale o cambia de codigo, los sitios ya no valen.
                if hay.is_none() || queda.as_ref().and_then(id_de) != Some(id.as_str()) {
                    *self.sitios.get_mut() = Sitios::default();
                }
                // En su sitio: copiar la lista entera a cada trazo se nota en
                // cuanto hay unos miles.
                if !matches!(self.raiz.obtener(lista), Some(Json::Lista(_))) {
                    self.raiz.poner(lista.clone(), Json::Lista(Vec::new()));
                }
                let Some(Json::Lista(l)) = self.raiz.obtener_mut(lista) else {
                    return false;
                };
                match (hay, queda) {
                    (Some(i), Some(q)) => l[i] = q,
                    (Some(i), None) => {
                        l.remove(i);
                    }
                    (None, Some(q)) => l.insert((*sitio).min(l.len()), q),
                    (None, None) => {}
                }
                // La ultima que se va deja `[]`, no la clave fuera: para la
                // fusion de Android, sin la clave se borro la lista entera y
                // volveria con el primer cambio del otro lado.
                true
            }
            Cambio::Campo {
                clave,
                antes,
                despues,
            } => {
                *self.sitios.get_mut() = Sitios::default();
                let ahora = self.raiz.obtener(clave).cloned();
                let queda = tres(antes.as_ref(), despues.as_ref(), ahora.as_ref());
                if queda == ahora {
                    return false;
                }
                match queda {
                    Some(q) => self.raiz.poner(clave.clone(), q),
                    None => {
                        self.raiz.quitar(clave);
                    }
                }
                true
            }
        }
    }
}

/// Lo que queda de `ahora` al pasar de `antes` a `despues`.
fn tres(antes: Option<&Json>, despues: Option<&Json>, ahora: Option<&Json>) -> Option<Json> {
    if ahora == antes {
        return despues.cloned();
    }
    let mut j = fusion::json(
        antes,
        despues,
        ahora,
        &Criterio::default(),
        &mut Cuenta::default(),
    )?;
    if let Json::Objeto(o) = &mut j {
        casar_listas(o, &[despues, ahora]);
    }
    Some(j)
}

// ------------------------------------------------------------ juntar

/// La fusion de un archivo de texto cualquiera: la de los croquis si lo es, y
/// si no la de siempre. Por aqui pasa la sincronizacion.
pub fn juntar_archivo(
    rel: &str,
    base: Option<&Json>,
    mio: &Json,
    suyo: &Json,
    c: &Criterio,
    cuenta: &mut Cuenta,
) -> Option<Json> {
    if es_croquis(rel) {
        juntar(base, mio, suyo, c, cuenta)
    } else {
        fusion::json(base, Some(mio), Some(suyo), c, cuenta)
    }
}

/// **Junta dos versiones de un croquis** desde la ultima en comun. `None` si
/// el resultado es «no esta» (nunca, si los dos son croquis).
pub fn juntar(
    base: Option<&Json>,
    mio: &Json,
    suyo: &Json,
    c: &Criterio,
    cuenta: &mut Cuenta,
) -> Option<Json> {
    let (Json::Objeto(om), Json::Objeto(os)) = (mio, suyo) else {
        return fusion::json(base, Some(mio), Some(suyo), c, cuenta);
    };
    let ob = base.and_then(Json::como_objeto);
    let (mut m, mut s) = (om.clone(), os.clone());
    let mut b = ob.cloned();
    for k in LISTAS {
        let hay = m.contiene(k) || s.contiene(k) || b.as_ref().is_some_and(|b| b.contiene(k));
        if !hay {
            continue;
        }
        for o in [Some(&mut m), Some(&mut s), b.as_mut()]
            .into_iter()
            .flatten()
        {
            if matches!(o.obtener(k), None | Some(Json::Nulo)) {
                o.poner(k, Json::Lista(Vec::new()));
            }
        }
    }
    let junto = fusion::json(
        b.map(Json::Objeto).as_ref(),
        Some(&Json::Objeto(m.clone())),
        Some(&Json::Objeto(s.clone())),
        c,
        cuenta,
    )?;
    let Json::Objeto(mut j) = junto else {
        return Some(junto);
    };
    casar_trazos(&mut j, &m, &s);
    grupos_con_algo(&mut j, &[Some(&m), Some(&s), ob]);
    // Lo que se puso para juntar no se queda escrito: el resultado tiene que
    // salir igual que el lado que ya lo decia, o viajaria otra vez para nada.
    for k in LISTAS {
        let vacia = matches!(j.obtener(k), Some(Json::Lista(l)) if l.is_empty());
        if vacia && !(om.contiene(k) && os.contiene(k)) {
            j.quitar(k);
        }
    }
    Some(Json::Objeto(j))
}

fn largo(o: &Objeto, k: &str) -> Option<usize> {
    o.obtener(k).and_then(Json::como_lista).map(<[Json]>::len)
}

/// Los puntos de `o`, con las listas paralelas del lado de donde salieron, si
/// los largos no casan.
fn casar_listas(o: &mut Objeto, lados: &[Option<&Json>]) {
    let Some(n) = largo(o, "puntos") else { return };
    let mal = |o: &Objeto| {
        PARALELAS
            .iter()
            .any(|k| largo(o, k).is_some_and(|m| m != n))
    };
    if !mal(o) {
        return;
    }
    let suyo = lados
        .iter()
        .flatten()
        .filter_map(|l| l.como_objeto())
        .find(|l| l.obtener("puntos") == o.obtener("puntos") && !mal(l));
    let Some(l) = suyo else { return };
    for k in PARALELAS {
        match l.obtener(k) {
            Some(v) => o.poner(k, v.clone()),
            None => {
                o.quitar(k);
            }
        }
    }
}

fn casar_trazos(j: &mut Objeto, m: &Objeto, s: &Objeto) {
    let lista = |o: &Objeto| -> Vec<Json> {
        o.obtener("trazos")
            .and_then(Json::como_lista)
            .unwrap_or(&[])
            .to_vec()
    };
    let mut trazos = lista(j);
    let mut tocado = false;
    for t in &mut trazos {
        let Some(id) = id_de(t).map(str::to_string) else {
            continue;
        };
        let Json::Objeto(o) = t else { continue };
        let n = largo(o, "puntos");
        if PARALELAS
            .iter()
            .all(|k| largo(o, k).is_none() || largo(o, k) == n)
        {
            continue;
        }
        let en = |l: &Objeto| -> Option<Json> {
            lista(l).into_iter().find(|e| id_de(e) == Some(id.as_str()))
        };
        let (a, b) = (en(m), en(s));
        casar_listas(o, &[a.as_ref(), b.as_ref()]);
        tocado = true;
    }
    if tocado {
        j.poner("trazos", Json::Lista(trazos));
    }
}

/// Vuelve el grupo que alguien quito por vacio si algo de lo junto lo nombra.
fn grupos_con_algo(j: &mut Objeto, de_donde: &[Option<&Objeto>]) {
    let lista = |o: &Objeto, k: &str| -> Vec<Json> {
        o.obtener(k)
            .and_then(Json::como_lista)
            .unwrap_or(&[])
            .to_vec()
    };
    let mut grupos = lista(j, "grupos");
    let mut hay: HashSet<String> = grupos
        .iter()
        .filter_map(|g| id_de(g).map(str::to_string))
        .collect();
    let mut faltan = Vec::new();
    for k in ["trazos", "imagenes", "modelos"] {
        for e in j.obtener(k).and_then(Json::como_lista).unwrap_or(&[]) {
            if let Some(g) = e
                .como_objeto()
                .and_then(|o| o.obtener("grupo"))
                .and_then(Json::como_cadena)
                && hay.insert(g.to_string())
            {
                faltan.push(g.to_string());
            }
        }
    }
    let antes = grupos.len();
    for g in faltan {
        let suyo = de_donde.iter().flatten().find_map(|o| {
            lista(o, "grupos")
                .into_iter()
                .find(|x| id_de(x) == Some(&g))
        });
        grupos.extend(suyo);
    }
    if grupos.len() != antes {
        j.poner("grupos", Json::Lista(grupos));
    }
}

#[cfg(test)]
mod pruebas;
