//! **Adjuntos pesados, a demanda** (`ademanda1`; Android
//! `sincro/DescargaADemanda.kt` y `docs/sincronizacion-a-demanda.md`, con
//! los arreglos de las tres verificaciones y §14).
//!
//! Lo que hace el PC:
//!
//! - **Dice su politica en el saludo** (`Hola.descarga`): **«Todos»** (el
//!   valor por omision que pide §7 para el PC: es la copia que protege de la
//!   unica copia). Asi un Android que dirige le sigue mandando todo, como
//!   antes, y ya sabe que el PC habla `ademanda1`.
//! - **Contesta `ademanda_copias`**: cuantos aparatos mas del grupo (sin
//!   contar a quien pregunta) tienen acordada esa misma version, contando
//!   solo a los vistos en los ultimos [`DIAS_PARA_CONTAR`] dias (W1, sin
//!   copias «fantasma»). Con eso el movil sabe si lo que deja a demanda
//!   esta en una sola copia (la replica minima).
//! - **Contesta `ademanda_ofrezco`** con `{}`. Con la politica «Todos» nadie
//!   deberia ofrecerle nada (se le manda); si llega, no hay registro de
//!   pendientes en el PC todavia y el archivo llegara en la vuelta siguiente
//!   que el PC dirija (trae todo).
//!
//! Solo con quien lo dijo y dentro del grupo (a una persona de un chat
//! compartido, «No sé qué es», como antes). `VERSION` no cambia.
//!
//! - **Al dirigir, aplica la politica del otro**
//!   (`Sesion::apartar_a_demanda`): el adjunto pesado que un movil no baja
//!   solo se le **ofrece**, con su previa, en vez de mandarse. Solo lo que no
//!   tiene en ninguna version; una version nueva va siempre.
//! - **Dice lo que solo esta en este aparato** ([`solo_aqui`]) y, si el
//!   usuario lo pide ([`pedir_copia`]), lo copia a otro en la vuelta
//!   siguiente, diga lo que diga su politica.
//!
//! Lo que **no** hace (ver `docs/almacen-sqlite-windows.md`): el registro de
//! pendientes, la cola y el boton de descarga, que con «Todos» no hacen
//! falta, y los PDF y fotos de lienzo a demanda (§14.1, apagados tambien en
//! Android). La variante de pantalla (`variante1`, encendida en Android)
//! si: el PC la sirve ([`crate::variantes`]).

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::io;

use serde::{Deserialize, Serialize};

use crate::disco::{self, Disco, PORTATIL};
use crate::mensajes::Aparato;
use crate::quitar_aparatos::{TIPO_PC, TIPO_TABLETA};
use crate::{kotlin, registros};

/// La capacidad.
pub const CAPACIDAD: &str = "ademanda1";
/// `{"t":"ademanda_copias","chat":C,"rutas":[…]}` → `tengo`: un numero por
/// ruta, en su orden.
pub const COPIAS: &str = "ademanda_copias";
/// `{"t":"ademanda_ofrezco","chat":C,"archivos":[…]}` → `{}`.
pub const OFREZCO: &str = "ademanda_ofrezco";
/// Hasta cuantos archivos por aviso o rutas por pregunta.
pub const OFRECIDOS_POR_AVISO: usize = 200;
/// «Todos» (`Long.MAX_VALUE`).
pub const TODOS: i64 = i64::MAX;
/// Los dias sin ver a un aparato que hacen que lo acordado con el deje de
/// contar como copia (los mismos que para proponer quitarlo).
pub const DIAS_PARA_CONTAR: i64 = crate::quitar_aparatos::DIAS_SIN_USO as i64;

/// **Lo que un aparato baja solo** por esta conexion (bytes), como va en el
/// saludo (`DescargaADemanda.Politica`). Quien no dice `voz` ni `fotos`:
/// como `tope`; `prefijo` 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Politica {
    pub tope: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fotos: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voz: Option<i64>,
    #[serde(default, skip_serializing_if = "es_cero")]
    pub prefijo: i64,
}

fn es_cero(n: &i64) -> bool {
    *n == 0
}

impl Politica {
    /// La del PC: todo baja solo.
    pub fn del_pc() -> Politica {
        Politica {
            tope: TODOS,
            fotos: Some(TODOS),
            voz: None,
            prefijo: 0,
        }
    }

    /// Si `rel`, que pesa `bytes`, **baja solo** entero (`Politica.sola`).
    pub fn sola(&self, rel: &str, bytes: i64) -> bool {
        let limite = if es_foto(rel) {
            self.fotos.unwrap_or(self.tope).max(self.tope)
        } else if es_voz(rel) {
            self.voz.unwrap_or(self.tope).max(self.tope)
        } else {
            self.tope
        };
        (0..=limite).contains(&bytes)
    }

    /// Guarda copia de todo.
    pub fn todo(&self) -> bool {
        self.tope == TODOS
    }
}

fn extension(rel: &str) -> String {
    let nombre = rel.rsplit('/').next().unwrap_or(rel);
    nombre
        .rsplit_once('.')
        .map_or(String::new(), |(_, e)| e.to_lowercase())
}

pub fn es_foto(rel: &str) -> bool {
    matches!(
        extension(rel).as_str(),
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "heic" | "heif" | "bmp"
    )
}

fn es_voz(rel: &str) -> bool {
    rel.starts_with("voz/")
        || matches!(
            extension(rel).as_str(),
            "m4a" | "ogg" | "oga" | "opus" | "amr" | "aac" | "3gp" | "wav" | "mp3"
        )
}

/// Un binario que pasa entero de un lado a otro: ni texto, ni listas que se
/// juntan, ni `.json`.
pub fn viaja_entero(rel: &str) -> bool {
    !disco::es_texto(rel) && !disco::es_lista_que_se_junta(rel) && !rel.ends_with(".json")
}

/// **Los adjuntos de los mensajes de `chat`** y lo que enlazan sus filas: lo
/// unico que se deja a demanda. El PDF de un proyecto, las fotos de dentro de
/// un lienzo o lo anotado no: nadie ensena un boton de descarga para ellos.
pub fn adjuntos_de<D: Disco + ?Sized>(d: &D, chat: &str) -> io::Result<HashSet<String>> {
    let portatil = |t: Option<&str>| t.and_then(|r| r.strip_prefix(PORTATIL)).map(str::to_string);
    let mut salida = HashSet::new();
    let mut donde = None;
    for m in d.mensajes(chat)? {
        if matches!(
            kotlin::cadena(&m, "clase"),
            Some("IMAGEN" | "ARCHIVO" | "VOZ")
        ) {
            salida.extend(portatil(kotlin::cadena(&m, "ruta")));
        }
        let texto = kotlin::cadena(&m, "texto");
        salida.extend(registros::rutas_de(texto));
        for uid in registros::citas(texto) {
            let donde = donde.get_or_insert_with(|| d.donde_estan(chat));
            salida.extend(donde.get(&uid).and_then(|(_, r)| r.clone()));
        }
    }
    if let Some(p) = d.proyecto_portatil(chat)? {
        for campo in ["pdfOrigen", "pdfLimpio"] {
            if let Some(r) = portatil(kotlin::cadena(&p, campo)) {
                salida.remove(&r);
            }
        }
    }
    salida.retain(|r| disco::permitida(r) && viaja_entero(r));
    Ok(salida)
}

/// Un archivo que quien dirige tiene y no manda, como va en
/// `ademanda_ofrezco`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ofrecido {
    pub ruta: String,
    pub resumen: String,
    pub bytes: i64,
    #[serde(default)]
    pub tocado: i64,
    #[serde(default)]
    pub etiqueta: String,
    /// Su miniatura en Base64, si es una foto.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previa: Option<String>,
    /// Con cuantos aparatos mas esta acordado, sin contar a quien se ofrece.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copias: Option<usize>,
}

/// `{"t":"ademanda_ofrezco","chat":C,"archivos":[…]}`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ofrezco {
    pub t: String,
    pub chat: String,
    pub archivos: Vec<Ofrecido>,
}

// ---------------------------------------------- lo que al otro le falta

/// Un chat → los archivos enteros de aqui que el otro no tiene, con lo que
/// pesan.
pub type Faltan = BTreeMap<String, BTreeMap<String, i64>>;

fn archivo_de_faltan<D: Disco + ?Sized>(d: &D, otro: &str) -> std::path::PathBuf {
    d.sincro()
        .join("falta-alli")
        .join(format!("{}.json", disco::limpio(otro)))
}

/// **Lo que `otro` no tenia la ultima vez que se supo**: lo que se le dejo a
/// demanda, lo que no le cupo o lo que tuvo y quito. Lo acordado no basta
/// para saberlo: no dice si lo sigue teniendo.
pub fn faltan<D: Disco + ?Sized>(d: &D, otro: &str) -> Faltan {
    std::fs::read(archivo_de_faltan(d, otro))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn cambiar_faltan<D: Disco + ?Sized>(
    d: &D,
    otro: &str,
    chat: &str,
    f: impl FnOnce(&mut BTreeMap<String, i64>),
) -> io::Result<()> {
    let antes = faltan(d, otro);
    let mut m = antes.clone();
    f(m.entry(chat.to_string()).or_default());
    m.retain(|_, l| !l.is_empty());
    if m == antes {
        return Ok(());
    }
    disco::escribir_atomico(&archivo_de_faltan(d, otro), &serde_json::to_vec(&m)?)
}

/// Se olvida lo de `otro` (sale del grupo).
pub fn olvidar<D: Disco + ?Sized>(d: &D, otro: &str) {
    let _ = std::fs::remove_file(archivo_de_faltan(d, otro));
}

// ------------------------------------------------------- solo en este aparato

/// Un adjunto de este aparato que ningun otro tiene acordado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoloAqui {
    pub chat: String,
    pub rel: String,
    pub bytes: i64,
}

/// **Los adjuntos que solo estan en este aparato** (`soloAqui`): ningun otro
/// del grupo, de los que cuentan como copia, tiene acordada **la version que
/// hay ahora aqui**. Sin grupo no hay con quien: vacio. Lee el resumen solo
/// de lo que alguien tiene acordado (y se recuerda entre vueltas). Ante la
/// duda, se dice que solo esta aqui.
pub fn solo_aqui<D: Disco + ?Sized>(d: &D, ahora: i64) -> Vec<SoloAqui> {
    solo_aqui_mejor(d, ahora, &|_| true)
}

/// [solo_aqui]; de un archivo que es de varios chats se dice uno que
/// `prefiere`, si lo hay.
pub fn solo_aqui_mejor<D: Disco + ?Sized>(
    d: &D,
    ahora: i64,
    prefiere: &dyn Fn(&str) -> bool,
) -> Vec<SoloAqui> {
    let Ok(id) = d.identidad() else {
        return Vec::new();
    };
    let otros: Vec<&Aparato> = id.miembros.iter().filter(|m| m.id != id.yo.id).collect();
    if id.codigo.is_none() || otros.is_empty() {
        return Vec::new();
    }
    let vivos: Vec<(&str, Faltan)> = otros
        .iter()
        .map(|m| m.id.as_str())
        .filter(|m| cuenta_como_copia(d, m, ahora))
        .map(|m| (m, faltan(d, m)))
        .collect();
    let archivados = d.archivados();
    let mut salida = Vec::new();
    // Uno enlazado desde otro chat es el mismo archivo: cuenta una vez, y
    // basta con que este acordado en uno de los dos.
    let mut vistos: BTreeMap<std::path::PathBuf, (bool, SoloAqui)> = BTreeMap::new();
    for c in d.chats().unwrap_or_default() {
        if crate::turno::es_local(Some(&c.id)) || archivados.contains(&c.id) {
            continue;
        }
        let acordados: Vec<_> = vivos
            .iter()
            .filter_map(|(m, f)| Some((d.base(m, &c.id)?.archivos, f.get(&c.id))))
            .collect();
        let suyos: BTreeSet<String> = adjuntos_de(d, &c.id)
            .unwrap_or_default()
            .into_iter()
            .collect();
        for rel in suyos {
            let f = d.ruta(&c.id, &rel);
            let Ok(meta) = std::fs::metadata(&f) else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let acordadas: Vec<&str> = acordados
                .iter()
                .filter(|(_, faltan)| !faltan.is_some_and(|l| l.contains_key(&rel)))
                .filter_map(|(b, _)| b.obtener(&rel))
                .collect();
            let hay_otra = !acordadas.is_empty()
                && d.resumenes()
                    .resumen(&rel, &f, false)
                    .is_ok_and(|mio| acordadas.contains(&mio.as_str()));
            let este = SoloAqui {
                chat: c.id.clone(),
                rel,
                bytes: meta.len() as i64,
            };
            let v = vistos.entry(f).or_insert_with(|| (false, este.clone()));
            v.0 |= hay_otra;
            if !prefiere(&v.1.chat) && prefiere(&este.chat) {
                v.1 = este;
            }
        }
    }
    salida.extend(vistos.into_values().filter(|(si, _)| !si).map(|(_, s)| s));
    salida
}

/// [solo_aqui], y **cuantos no se pueden copiar** porque su chat no esta
/// marcado para sincronizarse con ningun otro aparato del grupo.
pub fn solo_aqui_y_sin_destino<D: Disco + ?Sized>(d: &D, ahora: i64) -> (Vec<SoloAqui>, usize) {
    let Ok(id) = d.identidad() else {
        return (Vec::new(), 0);
    };
    let chats: Vec<String> = d
        .chats()
        .unwrap_or_default()
        .into_iter()
        .map(|c| c.id)
        .collect();
    // De quien nunca se eligio van todos.
    let marcados: Vec<Option<BTreeSet<String>>> = id
        .miembros
        .iter()
        .filter(|m| m.id != id.yo.id)
        .map(|m| d.elegidos_ahora(&m.id, &chats))
        .collect();
    let va = |chat: &str| {
        marcados
            .iter()
            .any(|l| l.as_ref().is_none_or(|l| l.contains(chat)))
    };
    let l = solo_aqui_mejor(d, ahora, &va);
    let sin = l.iter().filter(|s| !va(&s.chat)).count();
    (l, sin)
}

/// El usuario toco «Copiar a otro aparato»: la vuelta siguiente manda lo que
/// solo esta aqui, diga lo que diga la politica del otro. Olvida a quien no
/// le cupo.
pub fn pedir_copia<D: Disco + ?Sized>(d: &D, si: bool) -> io::Result<()> {
    let c = d.sincro();
    let quitar = |f: &str| match std::fs::remove_file(c.join(f)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    };
    quitar(SIN_SITIO)?;
    if si {
        disco::escribir_atomico(&c.join(PEDIDA), b"1")
    } else {
        quitar(PEDIDA)
    }
}

pub fn copia_pedida<D: Disco + ?Sized>(d: &D) -> bool {
    d.sincro().join(PEDIDA).is_file()
}

const PEDIDA: &str = "copia-pedida";
const SIN_SITIO: &str = "copia-sin-sitio.json";

/// Un aparato al que no le cupo la copia.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SinSitio {
    pub fallos: u32,
    /// Hasta cuando no se le vuelve a intentar.
    pub hasta: i64,
    pub nombre: String,
    /// Lo que se le mando y no quedo como suyo (chat, ruta y peso): no se
    /// repite en cada vuelta.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub en_balde: BTreeSet<(String, String, i64)>,
}

pub fn copia_sin_sitio<D: Disco + ?Sized>(d: &D) -> BTreeMap<String, SinSitio> {
    std::fs::read(d.sincro().join(SIN_SITIO))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Lo que se le mando a `otro` y no quedo alli ([SinSitio::en_balde]).
pub fn en_balde<D: Disco + ?Sized>(d: &D, otro: &str) -> BTreeSet<(String, String, i64)> {
    copia_sin_sitio(d)
        .remove(otro)
        .map(|x| x.en_balde)
        .unwrap_or_default()
}

/// **A `otro` no le cupo**: se espera cada vez el doble, de media hora a un
/// dia.
pub fn apuntar_sin_sitio<D: Disco + ?Sized>(d: &D, otro: &Aparato, ahora: i64) -> io::Result<()> {
    let mut m = copia_sin_sitio(d);
    let s = m.entry(otro.id.clone()).or_default();
    s.fallos += 1;
    s.hasta = ahora + (1_800_000i64 << (s.fallos - 1).min(6)).min(86_400_000);
    s.nombre = otro.nombre.clone();
    disco::escribir_atomico(&d.sincro().join(SIN_SITIO), &serde_json::to_vec(&m)?)
}

/// Se le mando `s` a `otro` y no quedo alli: no se le repite.
pub fn apuntar_en_balde<D: Disco + ?Sized>(d: &D, otro: &Aparato, s: &SoloAqui) -> io::Result<()> {
    let mut m = copia_sin_sitio(d);
    let x = m.entry(otro.id.clone()).or_default();
    x.nombre = otro.nombre.clone();
    x.en_balde.insert((s.chat.clone(), s.rel.clone(), s.bytes));
    disco::escribir_atomico(&d.sincro().join(SIN_SITIO), &serde_json::to_vec(&m)?)
}

/// **A quien se le copia** lo que solo esta aqui: a quien guarda copia de
/// todo, a una tableta o a un PC; a otro telefono solo si en el grupo no hay
/// ninguno de esos. Y nunca a quien no le cupo hace poco.
pub fn vale_para_copia<D: Disco + ?Sized>(
    d: &D,
    otro: &Aparato,
    su_politica: Option<&Politica>,
    ahora: i64,
) -> bool {
    if copia_sin_sitio(d)
        .get(&otro.id)
        .is_some_and(|s| s.hasta > ahora)
    {
        return false;
    }
    let guarda = |a: &Aparato| matches!(a.tipo.as_deref(), Some(TIPO_TABLETA | TIPO_PC));
    if su_politica.is_some_and(Politica::todo) || guarda(otro) {
        return true;
    }
    d.identidad().is_ok_and(|id| {
        !id.miembros
            .iter()
            .any(|m| m.id != id.yo.id && m.id != otro.id && guarda(m))
    })
}

/// **Si lo acordado con `aparato` cuenta como una copia** (W1): solo si se
/// le vio en los ultimos [`DIAS_PARA_CONTAR`] dias. Ante la duda (nunca
/// visto, reloj raro), no cuenta.
pub fn cuenta_como_copia<D: Disco + ?Sized>(d: &D, aparato: &str, ahora: i64) -> bool {
    let visto = d.visto_por_ultima_vez(aparato);
    visto > 0 && ahora - visto >= 0 && ahora - visto < DIAS_PARA_CONTAR * 86_400_000
}

/// Si `otro` tiene confirmada esa version: acordada, y sin saber que ya no
/// esta alli.
pub fn la_tiene<D: Disco + ?Sized>(
    d: &D,
    otro: &str,
    chat: &str,
    rel: &str,
    resumen: &str,
) -> bool {
    d.base(otro, chat)
        .is_some_and(|b| b.archivos.obtener(rel) == Some(resumen))
        && !faltan(d, otro)
            .get(chat)
            .is_some_and(|l| l.contains_key(rel))
}

/// **Cuantos aparatos mas tienen confirmado `rel` con la version
/// `resumen`**: los del grupo, sin este ni `sin` (quien pregunta), con los
/// que lo acordado de ese chat nombra esa misma version y que cuentan como
/// copia. No lee el archivo.
pub fn copias_de<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    rel: &str,
    resumen: &str,
    sin: Option<&str>,
    ahora: i64,
) -> usize {
    let Ok(id) = d.identidad() else {
        return 0;
    };
    id.miembros
        .iter()
        .filter(|m| m.id != id.yo.id && Some(m.id.as_str()) != sin)
        .filter(|m| la_tiene(d, &m.id, chat, rel, resumen))
        .filter(|m| cuenta_como_copia(d, &m.id, ahora))
        .count()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// La de un movil con «5 MB» y Wi-Fi: fotos hasta 15, voz hasta 5.
    #[test]
    fn que_baja_solo_un_movil() {
        const MB: i64 = 1 << 20;
        let p = Politica {
            tope: 5 * MB,
            fotos: Some(15 * MB),
            voz: Some(5 * MB),
            prefijo: 2 * MB,
        };
        assert!(p.sola("guardados/a.pdf", 5 * MB) && !p.sola("guardados/a.pdf", 5 * MB + 1));
        assert!(p.sola("guardados/a.JPG", 15 * MB) && !p.sola("guardados/a.jpg", 16 * MB));
        assert!(!p.sola("guardados/a.mp4", -1), "sin saber cuanto pesa");
        assert!(!p.todo() && Politica::del_pc().todo());
        assert!(Politica::del_pc().sola("guardados/a.mp4", i64::MAX));
        // Con «Nunca», la voz sigue bajando sola.
        let nunca = Politica { tope: 0, ..p };
        assert!(nunca.sola("voz/a.m4a", MB) && !nunca.sola("guardados/a.pdf", 1));
        for r in [
            "a.excalidraw.gz",
            "tablas/a.json",
            disco::BIBLIOTECA_DE_FIGURAS,
        ] {
            assert!(!viaja_entero(r), "{r}");
        }
    }

    /// Los nombres del cable, los de `DescargaADemanda.Ofrezco`.
    #[test]
    fn el_aviso_como_lo_lee_android() {
        let o = Ofrezco {
            t: OFREZCO.into(),
            chat: "p1".into(),
            archivos: vec![Ofrecido {
                ruta: "guardados/a.mp4".into(),
                resumen: "ff".into(),
                bytes: 9,
                tocado: 3,
                etiqueta: "a.mp4".into(),
                previa: None,
                copias: Some(0),
            }],
        };
        assert_eq!(
            serde_json::to_string(&o).unwrap(),
            r#"{"t":"ademanda_ofrezco","chat":"p1","archivos":[{"ruta":"guardados/a.mp4","resumen":"ff","bytes":9,"tocado":3,"etiqueta":"a.mp4","copias":0}]}"#
        );
    }

    #[test]
    fn la_politica_del_pc_en_el_saludo() {
        let t = serde_json::to_string(&Politica::del_pc()).unwrap();
        assert_eq!(
            t,
            r#"{"tope":9223372036854775807,"fotos":9223372036854775807}"#
        );
        // La de un movil, con lo que no conoce: se lee igual.
        let p: Politica = serde_json::from_str(
            r#"{"tope":5242880,"fotos":15728640,"voz":5242880,"prefijo":2097152,"otro":1}"#,
        )
        .unwrap();
        assert_eq!(p.tope, 5_242_880);
        assert_eq!(p.prefijo, 2_097_152);
    }
}
