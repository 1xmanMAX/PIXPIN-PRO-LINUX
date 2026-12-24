//! **Lo guardado con una vuelta de la sincronizacion en marcha**, hasta que
//! acaba y se repasa.
//!
//! La vuelta pudo leer el lienzo en cualquier momento —antes del primer
//! guardado, entre dos o despues del ultimo— y escribe lo suyo encima. Con
//! apuntar solo el ultimo guardado no basta (se perdia el primero, dic-2026),
//! y apuntarlos todos enteros seria uno por segundo en un croquis 3D. Lo que
//! se apunta vale lo mismo que aplicarlos en orden y no crece con ellos:
//!
//! - lo que habia en el disco antes del primero (`base`);
//! - lo que quedo tras el ultimo (`puesto`), que lleva los de todas las
//!   ventanas, cada uno juntado con su propia base al guardarse;
//! - y **de cada figura que se cambio aqui, el resumen de todas las versiones
//!   por las que paso** (`vistas`).
//!
//! Al repasar, una figura del disco que es una de esas versiones no la cambio
//! nadie mas: solo es de un guardado anterior, y manda lo ultimo de aqui,
//! tambien si fue borrarla. Las demas son cambios de otro, y se juntan.
//!
//! Va en `sincro/por-repasar/`, que no se sincroniza, un fichero por lienzo y
//! escrito antes que el.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::OnceLock;
use std::time::Duration;

use pindesk_sincro::canonico::{self, Objeto, sha256_hex};
use pindesk_sincro::disco::Disco;
use serde::{Deserialize, Serialize};

use super::*;

/// De cada pieza (ver [`piezas`]), los resumenes de sus versiones.
type Vistas = BTreeMap<String, BTreeSet<String>>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub(super) struct Pendiente {
    /// El fichero, desde la carpeta de datos.
    ruta: String,
    /// Lo que habia en el disco antes del primero; al ver que la vuelta
    /// escribio, lo que escribio. `None`: no estaba.
    pub base: Option<String>,
    /// Lo que quedo tras el ultimo.
    pub puesto: String,
    vistas: Vistas,
    /// Su chat y como se llama al viajar.
    #[serde(default)]
    sitio: Option<(String, String)>,
    /// Los resumenes de lo que se tapo ([`Pendiente::guardar_lo_tapado`]).
    #[serde(default)]
    tapados: BTreeSet<String>,
}

impl Pendiente {
    pub fn nuevo(base: Option<String>) -> Pendiente {
        Pendiente {
            base,
            ..Pendiente::default()
        }
    }

    /// Un guardado mas: sobre `antes` quedo `texto`.
    pub fn anotar(&mut self, ruta: &Path, antes: Option<&str>, texto: &str) {
        self.puesto = texto.to_string();
        let Some(ahora) = arbol(ruta, texto) else {
            return;
        };
        let antes = antes.and_then(|t| arbol(ruta, t)).unwrap_or_default();
        let (antes, ahora) = (piezas(&antes), piezas(&ahora));
        for (k, v) in &ahora {
            if antes.get(k) != Some(v) {
                let vistas = self.vistas.entry(k.clone()).or_default();
                vistas.insert(resumen(v));
                vistas.extend(antes.get(k).map(|v| resumen(v)));
            }
        }
        for (k, v) in antes.iter().filter(|(k, _)| !ahora.contains_key(*k)) {
            self.vistas.entry(k.clone()).or_default().insert(resumen(v));
        }
    }

    /// **Lo que se va a tapar, por si la vuelta lo da por acordado.** Al
    /// cerrar, ella apunta el resumen de lo que paso y busca su texto en el
    /// lienzo; si ya es otro, se queda sin el, y la vuelta siguiente junta sin
    /// base: vuelve todo lo borrado en cualquiera de los dos.
    pub fn guardar_lo_tapado(&mut self, raiz: &Path, ruta: &Path, texto: &str) {
        let d = DiscoPc::nuevo(raiz);
        if self.sitio.is_none() {
            self.sitio = sitio_de(&d, raiz, ruta);
        }
        let Some((chat, rel)) = &self.sitio else {
            return;
        };
        let c = canonico::de(&d.a_portatil(chat, rel, texto.to_string()));
        let r = sha256_hex(c.as_bytes());
        // Lo que ya estuviera no es de aqui: no se quita luego.
        if !d.hay_objeto(&r) && d.escribir_objeto(&r, &c).is_ok() {
            self.tapados.insert(r);
        }
    }

    /// Quita los que la vuelta no llego a apuntar. Con el turno.
    fn quitar_lo_tapado(&self, raiz: &Path) {
        let Some((chat, rel)) = &self.sitio else {
            return;
        };
        let d = DiscoPc::nuevo(raiz);
        // Sin saber con quien se acordo no se quita nada: lo hace la limpieza
        // de cada dia (`Disco::recoger_objetos_sueltos`).
        let Ok(id) = d.identidad() else {
            return;
        };
        let bases: Vec<_> = id
            .miembros
            .iter()
            .filter_map(|m| d.base(&m.id, chat))
            .collect();
        for r in &self.tapados {
            if !bases.iter().any(|b| b.archivos.obtener(rel) == Some(r)) {
                let _ = std::fs::remove_file(d.archivo_de_objeto(r));
            }
        }
    }

    /// **Lo del disco (`suyo`) con todo lo de aqui**, y las figuras de aqui
    /// que tuvieron que cambiar de `id`. `None` si no se deja juntar.
    pub fn poner_sobre(&self, ruta: &Path, suyo: &str) -> Option<(String, Vec<Renombre>)> {
        let base = self.base_para(ruta, &arbol(ruta, suyo)?)?;
        let (junto, nombres) = juntar_en(ruta, Some(&base), &self.puesto, suyo)?;
        let mio = arbol(ruta, &self.puesto)?;
        let mias = piezas(&mio);
        let nombres = nombres
            .into_iter()
            .map(|(de, a)| {
                let k = format!("elements/{de}");
                let mut versiones = self.vistas.get(&k).cloned().unwrap_or_default();
                versiones.extend(mias.get(&k).map(|v| resumen(v)));
                Renombre { de, a, versiones }
            })
            .collect();
        Some((junto, nombres))
    }

    /// La base con la que juntar `suyo`: la de antes del primer guardado y, de
    /// cada pieza que alli esta en una version de aqui, esa version.
    fn base_para(&self, ruta: &Path, suyo: &Objeto) -> Option<String> {
        let mut base = match &self.base {
            Some(b) => arbol(ruta, b)?,
            None => Objeto::nuevo(),
        };
        let es_de_aqui = |k: &str, v: &Json| {
            self.vistas
                .get(k)
                .is_some_and(|vistas| vistas.contains(&resumen(v)))
        };
        for (k, v) in suyo.iter() {
            match v {
                Json::Lista(l) if con_nombre(l) => {
                    let mut lista = match base.obtener(k) {
                        Some(Json::Lista(b)) if con_nombre(b) => b.clone(),
                        None | Some(Json::Nulo) => Vec::new(),
                        Some(_) => continue,
                    };
                    let mut sitio = 0;
                    for x in l {
                        let id = id_de(x);
                        let esta = lista.iter().position(|y| id_de(y) == id);
                        if es_de_aqui(&format!("{k}/{}", id.unwrap_or_default()), x) {
                            match esta {
                                Some(i) => lista[i] = x.clone(),
                                None => lista.insert(sitio, x.clone()),
                            }
                            sitio = esta.unwrap_or(sitio) + 1;
                        } else if let Some(i) = esta {
                            sitio = i + 1;
                        }
                    }
                    if !lista.is_empty() {
                        base.poner(k, Json::Lista(lista));
                    }
                }
                Json::Objeto(o) => {
                    let mut dentro = match base.obtener(k) {
                        Some(Json::Objeto(b)) => b.clone(),
                        None | Some(Json::Nulo) => Objeto::nuevo(),
                        Some(_) => continue,
                    };
                    for (c, x) in o.iter() {
                        if es_de_aqui(&format!("{k}/{c}"), x) {
                            dentro.poner(c, x.clone());
                        }
                    }
                    if !dentro.is_empty() {
                        base.poner(k, Json::Objeto(dentro));
                    }
                }
                v if es_de_aqui(k, v) => base.poner(k, v.clone()),
                _ => {}
            }
        }
        Some(base.a_texto())
    }
}

/// El lienzo o el croquis por dentro, como lo ve la fusion.
fn arbol(ruta: &Path, texto: &str) -> Option<Objeto> {
    let json = if es_croquis(ruta) {
        Json::analizar(texto).ok()?
    } else {
        Json::de_valor(&Value::Object(leer(texto)?))
    };
    match json {
        Json::Objeto(o) => Some(o),
        _ => None,
    }
}

/// De que chat es `ruta` y con que nombre viaja, si viaja.
fn sitio_de(d: &DiscoPc, raiz: &Path, ruta: &Path) -> Option<(String, String)> {
    let mut partes = ruta.strip_prefix(raiz).ok()?.components();
    if partes.next()?.as_os_str() != "proyectos" {
        return None;
    }
    let ficha = partes.next()?.as_os_str().to_string_lossy().to_string();
    let chat = crate::vista::chat_de_ficha(raiz, &ficha)?;
    let (rel, _) = d
        .alcance(&chat)
        .ok()?
        .into_iter()
        .find(|(rel, _)| d.ruta(&chat, rel) == ruta)?;
    Some((chat, rel))
}

fn id_de(e: &Json) -> Option<&str> {
    e.como_objeto()?.obtener("id")?.como_cadena()
}

/// Una lista de cosas con `id`, que no este vacia (no se sabria de que es).
fn con_nombre(l: &[Json]) -> bool {
    !l.is_empty() && fusion::con_ids(l)
}

/// **Las piezas que se juntan por separado**: cada cosa con `id` de una lista
/// (`elements/<id>`), cada entrada de un objeto (`files/<id>`) y lo demas,
/// entero.
fn piezas(o: &Objeto) -> HashMap<String, &Json> {
    let mut salida = HashMap::new();
    for (k, v) in o.iter() {
        match v {
            Json::Lista(l) if con_nombre(l) => salida.extend(
                l.iter()
                    .filter_map(|x| Some((format!("{k}/{}", id_de(x)?), x))),
            ),
            // Vacia: lo que hubiera dentro ya no esta, que es lo que cuenta.
            Json::Lista(l) if l.is_empty() => {}
            Json::Objeto(d) => {
                salida.extend(d.iter().map(|(c, x)| (format!("{k}/{c}"), x)));
            }
            v => {
                salida.insert(k.to_string(), v);
            }
        }
    }
    salida
}

fn resumen(v: &Json) -> String {
    let mut h = sha256_hex(v.a_texto().as_bytes());
    h.truncate(20);
    h
}

// ------------------------------------------------------------ los nombres

/// **Una figura de aqui que cambio de `id`** porque la vuelta trajo otra con
/// el mismo. Quien la tenga en memoria la sigue llamando como antes, y sin
/// saberlo tomaria la del otro por la suya.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Renombre {
    de: String,
    a: String,
    /// Las versiones de la de aqui, para no confundirla con la otra.
    versiones: BTreeSet<String>,
}

/// Mientras viva el proceso: despues ya nadie la tiene en memoria.
static NOMBRES: Mutex<Option<HashMap<PathBuf, Vec<Renombre>>>> = Mutex::new(None);

pub(super) fn recordar_nombres(ruta: &Path, nombres: Vec<Renombre>) {
    if nombres.is_empty() {
        return;
    }
    let mut g = NOMBRES.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_default()
        .entry(ruta.to_path_buf())
        .or_default()
        .extend(nombres);
}

/// Lo que tiene quien guarda (lo que leyo y lo suyo), con los nombres que sus
/// figuras tienen ahora en el disco.
pub(super) fn con_los_nombres_de_ahora(
    ruta: &Path,
    base: Option<&str>,
    mio: &str,
    recientes: &[Renombre],
) -> (Option<String>, String) {
    let igual = || (base.map(str::to_string), mio.to_string());
    let g = NOMBRES.lock().unwrap_or_else(|e| e.into_inner());
    let todos: Vec<&Renombre> = g
        .iter()
        .filter_map(|m| m.get(ruta))
        .flatten()
        .chain(recientes)
        .collect();
    if todos.is_empty() || es_croquis(ruta) {
        return igual();
    }
    let (Some(mut b), Some(mut m)) = (base.and_then(leer), leer(mio)) else {
        return igual();
    };
    for r in todos {
        let es_la_de_aqui = por_id(&b)
            .get(r.de.as_str())
            .is_some_and(|f| r.versiones.contains(&resumen(&Json::de_valor(f))));
        if !es_la_de_aqui {
            continue;
        }
        let mut nuevos = Nombres::from([(r.de.clone(), r.a.clone())]);
        // Si aqui ya se llama asi otra, a esa uno libre.
        if let Some(f) = por_id(&m).get(r.a.as_str()) {
            nuevos.insert(r.a.clone(), otro_nombre(&r.a, f));
        }
        for v in b.values_mut().chain(m.values_mut()) {
            renombrar(v, &nuevos);
        }
    }
    let texto = |m: Map<String, Value>| Value::Object(m).to_string();
    (Some(texto(b)), texto(m))
}

// ------------------------------------------------------------ la lista

#[derive(Default)]
struct Lista {
    /// Por carpeta de datos y fichero.
    todos: HashMap<(PathBuf, PathBuf), Pendiente>,
    /// Las carpetas de las que ya se leyo lo que dejo otra sesion.
    leidas: HashSet<PathBuf>,
    /// Si hay un hilo esperando a que acabe la vuelta.
    hilo: bool,
}

static LISTA: Mutex<Option<Lista>> = Mutex::new(None);

fn lista<T>(f: impl FnOnce(&mut Lista) -> T) -> T {
    let mut g = LISTA.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_default())
}

/// Quien dice al usuario que algo quedo en una copia.
static AVISAR: OnceLock<fn(&Path)> = OnceLock::new();

fn carpeta(raiz: &Path) -> PathBuf {
    DiscoPc::nuevo(raiz).sincro().join("por-repasar")
}

fn relativa(raiz: &Path, ruta: &Path) -> String {
    ruta.strip_prefix(raiz)
        .unwrap_or(ruta)
        .to_string_lossy()
        .replace('\\', "/")
}

fn apunte(raiz: &Path, ruta: &Path) -> PathBuf {
    let h = sha256_hex(relativa(raiz, ruta).as_bytes());
    carpeta(raiz).join(format!("{}.json", &h[..32]))
}

/// Lo que dejo una sesion que se cerro a medias, una vez por carpeta.
fn cargar(raiz: &Path, l: &mut Lista) {
    if !l.leidas.insert(raiz.to_path_buf()) {
        return;
    }
    for e in std::fs::read_dir(carpeta(raiz))
        .into_iter()
        .flatten()
        .flatten()
    {
        let f = e.path();
        if f.extension().is_none_or(|x| x != "json") {
            continue;
        }
        let Ok(bytes) = std::fs::read(&f) else {
            continue;
        };
        match serde_json::from_slice::<Pendiente>(&bytes) {
            // Solo lo de dentro: es un fichero, y dice donde escribir.
            Ok(p) if !p.ruta.is_empty() && dentro(&p.ruta) => {
                let ruta = raiz.join(&p.ruta);
                l.todos.entry((raiz.to_path_buf(), ruta)).or_insert(p);
            }
            _ => {
                let _ = std::fs::rename(&f, f.with_extension("roto"));
            }
        }
    }
}

fn dentro(rel: &str) -> bool {
    Path::new(rel)
        .components()
        .all(|c| matches!(c, std::path::Component::Normal(_)))
}

/// Lo que espera de `ruta`.
pub(super) fn de(raiz: &Path, ruta: &Path) -> Option<Pendiente> {
    lista(|l| {
        cargar(raiz, l);
        l.todos
            .get(&(raiz.to_path_buf(), ruta.to_path_buf()))
            .cloned()
    })
}

/// **Lo leido de `ruta`, con lo de aqui que la vuelta tapo** y aun no se ha
/// repasado: quien lo tiene abierto y lo vuelve a leer a media vuelta no ve
/// desaparecer lo que acaba de dibujar.
pub fn con_lo_que_espera(raiz: &Path, ruta: &Path, texto: String) -> String {
    match de(raiz, ruta) {
        Some(p) if !iguales(&p.puesto, &texto) => {
            p.poner_sobre(ruta, &texto).map_or(texto, |(t, _)| t)
        }
        _ => texto,
    }
}

/// Lo apunta, en memoria y en el disco. Si el disco no deja, queda en memoria:
/// el lienzo se guarda igual.
pub(super) fn apuntar(raiz: &Path, ruta: &Path, mut p: Pendiente) {
    p.ruta = relativa(raiz, ruta);
    if let Ok(b) = serde_json::to_vec(&p) {
        let _ = disco::escribir_atomico(&apunte(raiz, ruta), &b);
    }
    lista(|l| {
        l.todos.insert((raiz.to_path_buf(), ruta.to_path_buf()), p);
        esperar(l);
    });
}

pub(super) fn olvidar(raiz: &Path, ruta: &Path) {
    let habia = lista(|l| l.todos.remove(&(raiz.to_path_buf(), ruta.to_path_buf())));
    if let Some(p) = habia {
        p.quitar_lo_tapado(raiz);
        let _ = std::fs::remove_file(apunte(raiz, ruta));
    }
}

/// Pone el hilo que repasa al acabar la vuelta, que se va cuando no queda nada.
fn esperar(l: &mut Lista) {
    if l.hilo || l.todos.is_empty() {
        return;
    }
    l.hilo = std::thread::Builder::new()
        .name("repasar-lienzos".into())
        .spawn(|| {
            loop {
                std::thread::sleep(Duration::from_millis(400));
                repasar();
                let fin = lista(|l| {
                    l.hilo = !l.todos.is_empty();
                    !l.hilo
                });
                if fin {
                    return;
                }
            }
        })
        .is_ok();
}

/// **Al arrancar**: lo que se guardo con una vuelta en marcha y PinDesk se
/// cerro antes de repasarlo. `avisar` dice al usuario donde quedo lo que no
/// se pudo juntar. Devuelve cuantos hay; se repasan en su hilo.
pub fn recuperar(raiz: &Path, avisar: fn(&Path)) -> usize {
    let _ = AVISAR.set(avisar);
    lista(|l| {
        cargar(raiz, l);
        esperar(l);
        l.todos.len()
    })
}

/// **Repasa lo que se guardo durante una vuelta**, si ya acabo: si ella
/// escribio encima sin haberlo visto, se juntan. Devuelve cuantos esperan
/// todavia.
pub fn repasar() -> usize {
    let _uno = cerrojo();
    let todos: Vec<(PathBuf, PathBuf)> = lista(|l| l.todos.keys().cloned().collect());
    for (raiz, ruta) in todos {
        let turno = Turno::pedir(Some(&raiz));
        // Si algo falla (el fichero cogido por otro), sigue esperando.
        if turno.0.is_some() && matches!(repasar_uno(&raiz, &ruta), Ok(true)) {
            olvidar(&raiz, &ruta);
        }
    }
    lista(|l| l.todos.len())
}

/// Con el cerrojo y el turno: junta lo que se guardo de `ruta` con lo que hay.
fn repasar_uno(raiz: &Path, ruta: &Path) -> io::Result<bool> {
    let Some(p) = de(raiz, ruta) else {
        return Ok(true);
    };
    loop {
        let habia = leer_bytes(ruta)?;
        let Some(bytes) = &habia else {
            // No esta. Si es que no llego a estar (se cerro entre apuntarlo y
            // ponerlo), se pone; si estaba, se fue con su mensaje.
            let tmp = temporal(ruta);
            if p.base.is_none() && tmp.is_file() {
                disco::reemplazar(&preparar(ruta, &p.puesto)?, ruta)?;
            }
            return Ok(true);
        };
        let junto = match texto_del_disco(ruta, bytes) {
            Some(s) if iguales(&s, &p.puesto) => return Ok(true),
            Some(s) => p.poner_sobre(ruta, &s),
            None => None,
        };
        let Some((texto, nombres)) = junto else {
            if let Guardado::Aparte(copia) = aparte(ruta, &p.puesto)?
                && let Some(avisar) = AVISAR.get()
            {
                avisar(&copia);
            }
            return Ok(true);
        };
        if poner(&preparar(ruta, &texto)?, ruta, &habia)? {
            recordar_nombres(ruta, nombres);
            return Ok(true);
        }
    }
}

/// **Para las pruebas: como si PinDesk se cerrara**, sin repasar nada. Lo que
/// queda es lo del disco.
#[doc(hidden)]
pub fn olvidar_la_sesion(raiz: &Path) {
    let _uno = cerrojo();
    lista(|l| {
        l.todos.retain(|(r, _), _| r != raiz);
        l.leidas.remove(raiz);
    });
    if let Some(m) = NOMBRES.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        m.retain(|r, _| !r.starts_with(raiz));
    }
}
