//! **Lo de un chat como lo ve el aparato con el que se habla** (`bases1`):
//! el enganche de las reglas puras de [`crate::bases1`] en la
//! sincronizacion. Lo usan los dos papeles, quien dirige y quien responde.
//!
//! - Un par **con `bases1`** (Android 0.289.0, este PC) lo ve todo, y que
//!   algo llegue sin `propiedades` es que alli se quitaron.
//! - A uno **sin `bases1`** no se le mandan y su ausencia no las borra, como
//!   en Android. Tambien a los PC 0.25.28 a 0.25.31, que si las conservan: si
//!   se les dieran, un Android tomaria las suyas por todas las que hay y
//!   perderia las que aun no han viajado. Si las trae el, se suman a las de
//!   aqui: no sabe de las demas.
//! - Lo que un Android de antes pierda al juntar una fila por parrafos se
//!   rescata. (Un PC de antes la junta registro a registro.)
//!
//! **La primera vez con `bases1`**: lo acordado antes de que los dos la
//! dijeran no sirve para saber que se quitaron a proposito. Por eso se apunta
//! con cada aparato en que chats ya se cerro una vuelta con `bases1`
//! (`sincro/bases1/<id>.json`, no viaja). Hasta entonces la ausencia no
//! borra, y ni el cursor ni las diferencias valen: el chat se mira entero. Y
//! antes, este PC recupera lo que le hubieran quitado ([`crate::recuperar`]).

use std::collections::{BTreeSet, HashMap};
use std::io;

use serde::{Deserialize, Serialize};

use crate::bases1;
use crate::canonico::Json;
use crate::disco::{self, Disco};
use crate::kotlin;
use crate::mensajes::Apunte;
use crate::recuperar::{self, DelChat};

/// Lo apuntado de un aparato.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Acuerdo {
    /// Los chats cuya ultima vuelta se cerro con `bases1` en los dos.
    pub con: BTreeSet<String>,
}

impl Acuerdo {
    /// Lo apuntado, **menos lo que apunto de mas la 0.25.32**: cuando un
    /// Android se ponia al dia con un solo lienzo, daba por cerrada una vuelta
    /// con `bases1` del chat entero sin haberlo mirado, y en la siguiente lo
    /// que aqui faltara se borraba en todos. Mirar un chat empieza por
    /// [recuperar::una_vez], asi que sin ella la marca es falsa. Se mira al
    /// leer: no hay nada que migrar ni que un corte deje a medias.
    pub fn leer<D: Disco + ?Sized>(d: &D, otro: &str) -> Acuerdo {
        let mut a: Acuerdo = std::fs::read_to_string(archivo(d, otro))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        if !a.con.is_empty() && como(d) != Como::Pc32 {
            let mirados = recuperar::mirados(d);
            a.con.retain(|c| mirados.contains(c));
        }
        a
    }

    fn guardar<D: Disco + ?Sized>(&self, d: &D, otro: &str) -> io::Result<()> {
        let f = archivo(d, otro);
        if *self == Acuerdo::default() {
            return match std::fs::remove_file(&f) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        disco::escribir_atomico(&f, &serde_json::to_vec(self)?)
    }

    /// Si lo acordado en `chat` (el cursor, las diferencias) es de una vuelta
    /// con la misma idea de `bases1` que esta.
    pub fn vale(&self, chat: &str, bases1: bool) -> bool {
        self.con.contains(chat) == bases1
    }
}

fn archivo<D: Disco + ?Sized>(d: &D, otro: &str) -> std::path::PathBuf {
    d.sincro()
        .join("bases1")
        .join(format!("{}.json", disco::limpio(otro)))
}

/// En que chats vale lo acordado con `otro` ([Acuerdo::vale]).
pub fn donde_vale<D: Disco + ?Sized>(
    d: &D,
    otro: &str,
    sabe: &BTreeSet<String>,
) -> impl Fn(&str) -> bool {
    let acuerdo = (como(d).de_ahora()).then(|| Acuerdo::leer(d, otro));
    let bases1 = sabe.contains(bases1::CAPACIDAD);
    move |chat| acuerdo.as_ref().is_none_or(|a| a.vale(chat, bases1))
}

/// Se olvida lo apuntado de `otro` (sale del grupo).
pub fn olvidar<D: Disco + ?Sized>(d: &D, otro: &str) {
    let _ = std::fs::remove_file(archivo(d, otro));
}

fn sin_propiedades(m: &Json) -> Json {
    let mut m = m.clone();
    if let Json::Objeto(o) = &mut m {
        o.quitar("propiedades");
    }
    m
}

/// El mensaje tal como se guarda de base sin sus `propiedades`, si las tiene.
pub fn texto_de_base_sin(m: &Json) -> Option<String> {
    bases1::propiedades(m).map(|_| kotlin::texto_de_base(&sin_propiedades(m)))
}

/// Un chat, visto por un aparato.
pub struct ParaElPar<'a, D: Disco + ?Sized> {
    d: &'a D,
    otro: &'a str,
    chat: &'a str,
    bases1: bool,
    /// Junta las filas registro a registro: no pierde nada que rescatar.
    por_registros: bool,
    acuerdo: Acuerdo,
    /// Lo que se recupero en este chat y a el aun no se le ha ensenado.
    recuperado: DelChat,
    /// Lo acordado con el, solo si hace falta.
    base: std::cell::OnceCell<Option<crate::base::Base>>,
    /// Y con los demas.
    demas: std::cell::OnceCell<Vec<(String, crate::base::Base)>>,
    como: Como,
}

/// Que hace este aparato. Fuera de las pruebas, siempre lo de esta version.
#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(test), expect(dead_code))]
pub(crate) enum Como {
    Este,
    /// Android 0.289.0: no recupera nada y la ausencia siempre borra.
    Android,
    /// El PC 0.25.31: no sabe de `bases1` y lo guarda todo como llega.
    PcDeAntes,
    /// El PC 0.25.32: se fia de lo que apunto «Ponerme al dia»
    /// ([Acuerdo::leer]).
    Pc32,
}

impl Como {
    /// Recupera lo perdido y apunta con quien se cerro con `bases1`.
    fn de_ahora(self) -> bool {
        matches!(self, Como::Este | Como::Pc32)
    }
}

#[cfg(test)]
pub(crate) static COMO_OTRO: std::sync::Mutex<
    std::collections::BTreeMap<std::path::PathBuf, Como>,
> = std::sync::Mutex::new(std::collections::BTreeMap::new());

#[cfg(test)]
fn como<D: Disco + ?Sized>(d: &D) -> Como {
    let l = COMO_OTRO.lock().unwrap_or_else(|e| e.into_inner());
    // Por la carpeta del aparato: la de cada arranque cambia.
    let raiz = d.raiz();
    raiz.parent()
        .and_then(|p| l.get(p))
        .copied()
        .unwrap_or(Como::Este)
}

#[cfg(not(test))]
fn como<D: Disco + ?Sized>(_d: &D) -> Como {
    Como::Este
}

impl<'a, D: Disco + ?Sized> ParaElPar<'a, D> {
    /// `sabe`, lo que se habla con el (las capacidades de los dos).
    pub fn de(d: &'a D, otro: &'a str, chat: &'a str, sabe: &BTreeSet<String>) -> Self {
        let como = como(d);
        let bases1 = sabe.contains(bases1::CAPACIDAD) || como == Como::PcDeAntes;
        let acuerdo = match como {
            Como::Este | Como::Pc32 => Acuerdo::leer(d, otro),
            _ => Acuerdo {
                con: bases1.then(|| chat.to_string()).into_iter().collect(),
            },
        };
        let ensenado = bases1 && acuerdo.con.contains(chat);
        ParaElPar {
            d,
            otro,
            chat,
            bases1,
            // `marcas1` sin `bases1` solo la han dicho los PC: en Android
            // `bases1` fue antes.
            por_registros: bases1 || sabe.contains(crate::puerta_del_marcador::CAPACIDAD),
            acuerdo,
            recuperado: if ensenado || !como.de_ahora() {
                DelChat::default()
            } else {
                DelChat::de(d, chat)
            },
            base: std::cell::OnceCell::new(),
            demas: std::cell::OnceCell::new(),
            como,
        }
    }

    /// Si el cursor y las diferencias de este chat valen: lo acordado es de
    /// una vuelta con la misma idea de `bases1` que esta.
    pub fn valen_las_diferencias(&self) -> bool {
        self.acuerdo.vale(self.chat, self.bases1)
    }

    /// Si que algo llegue sin `propiedades` las borra.
    fn la_ausencia_borra(&self) -> bool {
        self.bases1 && self.acuerdo.con.contains(self.chat)
    }

    fn como_lo_ve(&self, clave: &str, m: &Json) -> Option<Json> {
        bases1::propiedades(m)?;
        if !self.bases1 {
            return Some(sin_propiedades(m));
        }
        self.sin_lo_ajeno(clave, m, None)
    }

    /// Si esta es la primera vuelta de este chat con el, con `bases1`.
    pub fn es_la_primera(&self) -> bool {
        self.bases1 && !self.acuerdo.con.contains(self.chat)
    }

    /// Lo acordado con el de `clave`.
    fn acordado(&self, clave: &str) -> Option<Json> {
        let b = self
            .base
            .get_or_init(|| self.d.base(self.otro, self.chat))
            .as_ref()?;
        recuperar::en_la_base(self.d, b, clave)
    }

    /// **`m` sin las `propiedades` que el no conocia y no se pusieron aqui**:
    /// las recupero este aparato, o son las que otro le dio. En la primera
    /// vuelta con el no compiten con las suyas, que pueden ser mas nuevas: el
    /// no las mandaba. `None` si no hay ninguna. `suyo`, lo que acaba de
    /// traer: eso ya lo conoce.
    fn sin_lo_ajeno(&self, clave: &str, m: &Json, suyo: Option<&Json>) -> Option<Json> {
        if !self.es_la_primera() {
            return None;
        }
        let acordado = self.acordado(clave);
        let suyas = acordado.as_ref().and_then(bases1::propiedades);
        let trae = suyo.and_then(bases1::propiedades);
        recuperar::sin_estas(m, |c, k, v| {
            recuperar::valor(suyas, c, k).is_none()
                && recuperar::valor(trae, c, k).is_none()
                && (self.recuperado.es(clave, c, k, v) || self.me_la_dio_otro(clave, c, k, v))
        })
    }

    fn me_la_dio_otro(&self, clave: &str, c: &str, k: &str, v: &Json) -> bool {
        self.demas
            .get_or_init(|| {
                let el = disco::limpio(self.otro);
                let l = recuperar::acordados(self.d, self.chat);
                l.into_iter().filter(|(o, _)| *o != el).collect()
            })
            .iter()
            .filter_map(|(_, b)| recuperar::en_la_base(self.d, b, clave))
            .any(|m| recuperar::valor(bases1::propiedades(&m), c, k) == Some(v))
    }

    /// `m` (el mensaje `clave` o, vacia, el proyecto) para juntarlo con lo
    /// suyo.
    pub fn para_juntar(&self, clave: &str, m: &Json) -> Json {
        self.sin_lo_ajeno(clave, m, None)
            .unwrap_or_else(|| m.clone())
    }

    /// Si hay algo que en esta vuelta no se le ha ensenado: va en
    /// la siguiente, asi que el chat no puede darse por quieto.
    pub fn queda_por_ensenar(&self) -> io::Result<bool> {
        if !self.es_la_primera() {
            return Ok(false);
        }
        let mensajes = self.d.mensajes_por_clave(self.chat)?;
        let proyecto = self.d.proyecto_portatil(self.chat)?;
        Ok(mensajes
            .iter()
            .map(|(k, m)| (k.as_str(), m))
            .chain(proyecto.iter().map(|p| ("", p)))
            .any(|(k, m)| self.como_lo_ve(k, m).is_some()))
    }

    /// El mensaje listo para mandarselo.
    pub fn mensaje(&self, m: &Json) -> String {
        self.como_lo_ve(&kotlin::unico(m), m)
            .map_or_else(|| m.a_texto(), |m| m.a_texto())
    }

    /// Uno recien juntado con el suyo: todo lo que lleva lo conoce, o es de
    /// aqui.
    pub fn mensaje_junto(&self, m: &Json) -> String {
        if self.bases1 {
            m.a_texto()
        } else {
            sin_propiedades(m).a_texto()
        }
    }

    /// El resumen con el que el lo apunta.
    pub fn resumen(&self, m: &Json) -> String {
        self.como_lo_ve(&kotlin::unico(m), m)
            .map_or_else(|| kotlin::resumen_de(m), |m| kotlin::resumen_de(&m))
    }

    /// El proyecto para mandarselo despues de recibir el `suyo`.
    pub fn proyecto_de_vuelta(&self, p: &Json, suyo: Option<&Json>) -> Json {
        if self.bases1 {
            self.sin_lo_ajeno("", p, suyo).unwrap_or_else(|| p.clone())
        } else {
            self.proyecto(p)
        }
    }

    pub fn proyecto(&self, p: &Json) -> Json {
        self.como_lo_ve("", p).unwrap_or_else(|| p.clone())
    }

    /// `apuntes` con los resumenes de `mensajes` como los calcula el: si no,
    /// en cada vuelta pareceria cambiado lo que no cambio.
    pub fn corregir(
        &self,
        mut apuntes: Vec<Apunte>,
        mensajes: impl FnOnce() -> io::Result<Vec<(String, Json)>>,
    ) -> io::Result<Vec<Apunte>> {
        if self.bases1 && !self.es_la_primera() {
            return Ok(apuntes);
        }
        let sin: HashMap<String, String> = mensajes()?
            .into_iter()
            .filter_map(|(k, m)| Some((kotlin::resumen_de(&self.como_lo_ve(&k, &m)?), k)))
            .map(|(r, k)| (k, r))
            .collect();
        for a in apuntes.iter_mut().filter(|a| !a.borrado) {
            if let Some(r) = sin.get(&a.sena) {
                a.resumen = r.clone();
            }
        }
        Ok(apuntes)
    }

    /// Los apuntes del chat (`Disco.apuntes(chat, sinPropiedades)`). La
    /// primera vez, con lo que le hubieran quitado ya en su sitio.
    pub fn apuntes(&mut self) -> io::Result<Vec<Apunte>> {
        if self.como.de_ahora() && !self.la_ausencia_borra() {
            recuperar::una_vez(self.d, self.chat)?;
            self.recuperado = DelChat::de(self.d, self.chat);
        }
        let apuntes = self.d.apuntes(self.chat)?;
        self.corregir(apuntes, || self.d.mensajes_por_clave(self.chat))
    }

    fn con_lo_de_aqui(&self, clave: &str, llega: Json, aqui: Option<&Json>) -> Json {
        if self.la_ausencia_borra() {
            return llega;
        }
        // Solo pudo quitar las que tuvo: las demas de aqui se suman.
        let llega = self.recuperado.sin_lo_viejo(clave, llega, aqui);
        let acordado = self.acordado(clave).filter(|_| self.bases1);
        let suyas = acordado.as_ref().and_then(bases1::propiedades);
        let no_sabia = aqui.map(|m| {
            recuperar::sin_estas(m, |c, k, _| recuperar::valor(suyas, c, k).is_some())
                .unwrap_or_else(|| m.clone())
        });
        let llega = bases1::sumar_propiedades(llega, no_sabia.as_ref());
        bases1::al_recibir(llega, aqui, false)
    }

    /// **Lo que llega, listo para ponerlo aqui** (`Disco.aplicarMensajes`
    /// con `conBases1`), o nada si no se le acepta (una coleccion de solo
    /// lectura que no puede editar). `borra`, si ademas trae borrados.
    ///
    /// Lo que se vaya a guardar distinto de como llego se guarda ademas como
    /// objeto tal cual: es lo que el da por acordado, y sin ello la vuelta
    /// siguiente iria sin base.
    pub fn al_llegar(
        &mut self,
        poner: &[String],
        borra: bool,
        dirijo: bool,
    ) -> io::Result<Option<Vec<String>>> {
        if poner.is_empty() && !borra {
            return Ok(Some(Vec::new()));
        }
        let aqui: HashMap<String, Json> =
            self.d.mensajes_por_clave(self.chat)?.into_iter().collect();
        if !bases1::acepta_cambios_de(Some(self.otro), aqui.values()) {
            return Ok(None);
        }
        // Quien dirige ya junto con lo suyo: no hay nada que rescatar. Y el
        // PC junta las filas registro a registro (`fusion::registros_junta`).
        let acordado = (!dirijo && !self.por_registros)
            .then(|| self.d.base(self.otro, self.chat))
            .flatten();
        let mut salida = Vec::with_capacity(poner.len());
        for t in poner {
            let Some(llega) = kotlin::mensaje_de_texto(t) else {
                continue;
            };
            let clave = kotlin::unico(&llega);
            let mio = aqui.get(&clave);
            let mut m = self.con_lo_de_aqui(&clave, llega.clone(), mio);
            m = bases1::sin_cambios_de_permisos(mio, m, Some(self.otro));
            if let (Some(b), Some(mio)) = (&acordado, mio)
                && let Some(texto) = self.rescatado(b, &clave, mio, &m)
            {
                kotlin::poner(&mut m, "texto", Json::cadena(texto));
            }
            if m == llega {
                salida.push(t.clone());
                continue;
            }
            self.d
                .escribir_objeto(&kotlin::resumen_de(&llega), &kotlin::texto_de_base(&llega))?;
            salida.push(m.a_texto());
        }
        Ok(Some(salida))
    }

    fn rescatado(
        &self,
        b: &crate::base::Base,
        clave: &str,
        mio: &Json,
        m: &Json,
    ) -> Option<String> {
        // Sin lo acordado no se sabe que borro el a proposito: sin rescate
        // (nunca se resucita lo borrado).
        let acordado = self.d.objeto(b.mensajes.obtener(clave)?)?;
        let acordado = Json::analizar(&acordado).ok()?;
        bases1::rescatar(
            Some(kotlin::cadena(&acordado, "texto")?),
            kotlin::cadena(mio, "texto")?,
            kotlin::cadena(m, "texto")?,
        )
        .map(|r| r.texto)
    }

    /// El proyecto que llega (o el ya junto), o nada si no se le acepta.
    pub fn proyecto_que_llega(&self, p: Json, aqui: Option<&Json>) -> io::Result<Option<Json>> {
        let p = self.con_lo_de_aqui("", p, aqui);
        if aqui.is_some_and(|a| *a != p) {
            let mensajes = self.d.mensajes_por_clave(self.chat)?;
            let mensajes = mensajes.iter().map(|(_, m)| m);
            if !bases1::acepta_cambios_de(Some(self.otro), mensajes) {
                return Ok(None);
            }
        }
        Ok(Some(p))
    }

    /// **Alrededor de guardar lo acordado**: el chat queda apuntado con la
    /// idea de `bases1` de esta vuelta. Un apagon entre medias deja «sin»,
    /// que es lo que no borra nada.
    pub fn al_cerrar(&mut self, guardar: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
        if !self.como.de_ahora() {
            return guardar();
        }
        if !self.bases1 {
            if self.acuerdo.con.remove(self.chat) {
                self.acuerdo.guardar(self.d, self.otro)?;
            }
            return guardar();
        }
        // Lo que el ve de lo recuperado, tambien como objeto: es lo acordado.
        if self.es_la_primera() || !self.recuperado.vacio() {
            for (k, m) in self.d.mensajes_por_clave(self.chat)? {
                if let Some(m) = self.como_lo_ve(&k, &m) {
                    self.d
                        .escribir_objeto(&kotlin::resumen_de(&m), &kotlin::texto_de_base(&m))?;
                }
            }
        }
        guardar()?;
        if self.acuerdo.con.insert(self.chat.to_string()) {
            self.acuerdo.guardar(self.d, self.otro)?;
        }
        Ok(())
    }
}
