//! **La galeria de la comunidad** (Android `comunidad/Comunidad.kt`): lo que
//! dice el servidor (`servidor/pindesk/src/galeria.mjs`), leido, y lo que se
//! le manda, armado. Sin red ni Windows; la red esta en
//! `pindesk_cuenta::comunidad`.
//!
//! - Mirar y descargar no piden cuenta; publicar, «Me gusta», denunciar y
//!   «Mis aportes», si.
//! - Lo descargado se comprueba con su SHA-256 ([`Item::sha256`]) y **solo se
//!   admiten tipos que PinDesk sabe abrir** ([`se_admite`]): es de un
//!   desconocido, y el servidor acepta cualquier nombre. Un `.exe` o un
//!   `.lnk` no se descarga.
//! - Lo que lleva codigo se avisa por como se llama ([`se_llama_codigo`]) y
//!   por lo que trae ([`trae_codigo`]), no por el tipo que dijo su autor.
//! - De las fotos se quitan los metadatos ([`crate::metadatos`]) al armar lo
//!   que se manda: [`Borrador::cuerpo`] no deja salir una sin limpiar.
//! - Publicar esta apagado hasta que el formulario esta completo y el usuario
//!   dice que puede compartirlo ([`Borrador::falta`]).

use base64::Engine;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::metadatos;

/// La ruta de la galeria en el servidor.
pub const RUTA: &str = "/v1/galeria";
/// Los topes del servidor.
pub const MAX_ARCHIVO: usize = 3_000_000;
pub const MAX_VISTA: usize = 400_000;
pub const MAX_TITULO: usize = 80;
pub const MIN_TITULO: usize = 3;
pub const MAX_DESCRIPCION: usize = 1000;
pub const MAX_ETIQUETA: usize = 24;
pub const MAX_ETIQUETAS: usize = 8;
pub const MAX_MOTIVO: usize = 300;
/// Los que se piden de una vez.
pub const POR_PAGINA: usize = 30;
/// Como acaba una figura de la biblioteca cuando viaja por la galeria.
pub const FIGURA: &str = ".figura.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tipo {
    Miniapp,
    Figura,
    Plantilla,
    Lienzo,
    Plano,
    Documento,
    Otro,
}

impl Tipo {
    pub const TODOS: [Tipo; 7] = [
        Tipo::Miniapp,
        Tipo::Figura,
        Tipo::Plantilla,
        Tipo::Lienzo,
        Tipo::Plano,
        Tipo::Documento,
        Tipo::Otro,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Tipo::Miniapp => "miniapp",
            Tipo::Figura => "figura",
            Tipo::Plantilla => "plantilla",
            Tipo::Lienzo => "lienzo",
            Tipo::Plano => "plano",
            Tipo::Documento => "documento",
            Tipo::Otro => "otro",
        }
    }

    pub fn de(id: &str) -> Tipo {
        Tipo::TODOS
            .into_iter()
            .find(|t| t.id() == id)
            .unwrap_or(Tipo::Otro)
    }

    /// El que le toca a un archivo por su nombre.
    pub fn del_nombre(nombre: &str) -> Tipo {
        if nombre.to_lowercase().ends_with(FIGURA) {
            return Tipo::Figura;
        }
        match extension(nombre).as_str() {
            "html" | "htm" => Tipo::Miniapp,
            "dxf" | "dwg" | "ifc" => Tipo::Plano,
            "excalidraw" | "pindesk" => Tipo::Lienzo,
            "pdf" | "docx" | "doc" | "md" | "txt" | "csv" | "xlsx" | "pptx" | "odt" => {
                Tipo::Documento
            }
            "svg" | "png" | "jpg" | "jpeg" | "webp" => Tipo::Figura,
            _ => Tipo::Otro,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orden {
    Populares,
    Nuevas,
    Descargas,
}

impl Orden {
    pub const TODOS: [Orden; 3] = [Orden::Populares, Orden::Nuevas, Orden::Descargas];

    pub fn id(self) -> &'static str {
        match self {
            Orden::Populares => "populares",
            Orden::Nuevas => "nuevas",
            Orden::Descargas => "descargas",
        }
    }
}

/// Como va una contribucion propia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    Publicada,
    EnRevision,
    Rechazada,
    Oculta,
}

/// Una contribucion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub tipo: Tipo,
    pub titulo: String,
    pub descripcion: String,
    pub etiquetas: Vec<String>,
    pub archivo: String,
    pub bytes: u64,
    pub sha256: String,
    pub con_vista: bool,
    /// El nombre de pila de quien la subio (vacio: anonimo).
    pub autor: String,
    pub version: u64,
    pub gustos: u64,
    pub descargas: u64,
    pub me_gusta: bool,
    /// Si es del usuario, como va y, si se rechazo, por que.
    pub mia: Option<(Estado, Option<String>)>,
}

/// Un texto del servidor, sin letras de control: se pinta en la ventana.
fn limpio(v: &Value, clave: &str) -> String {
    v.get(clave)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .chars()
        .map(|c| if c == '\n' { ' ' } else { c })
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

/// Si `id` es de los del servidor (va en la ruta: nada de `../`).
fn id_valido(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl Item {
    /// `None` si no se entiende.
    pub fn de(v: &Value) -> Option<Item> {
        let n = |clave: &str| v.get(clave).and_then(Value::as_u64).unwrap_or(0);
        let si = |clave: &str| v.get(clave).and_then(Value::as_bool).unwrap_or(false);
        let id = v.get("id")?.as_str()?.to_string();
        let archivo = v.get("archivo")?;
        if !id_valido(&id) {
            return None;
        }
        Some(Item {
            id,
            tipo: Tipo::de(&limpio(v, "tipo")),
            titulo: limpio(v, "titulo"),
            descripcion: limpio(v, "descripcion"),
            etiquetas: v
                .get("etiquetas")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|e| Some(e.as_str()?.to_string()))
                .take(MAX_ETIQUETAS)
                .collect(),
            archivo: limpio(archivo, "nombre"),
            bytes: archivo.get("bytes").and_then(Value::as_u64).unwrap_or(0),
            sha256: limpio(archivo, "sha256").to_lowercase(),
            con_vista: si("vista"),
            autor: limpio(v, "autor"),
            version: n("version").max(1),
            gustos: n("gustos"),
            descargas: n("descargas"),
            me_gusta: si("meGusta"),
            mia: si("mia").then(|| {
                let estado = match limpio(v, "estado").as_str() {
                    "publicada" => Estado::Publicada,
                    "rechazada" => Estado::Rechazada,
                    "oculta" => Estado::Oculta,
                    _ => Estado::EnRevision,
                };
                (estado, Some(limpio(v, "motivo")).filter(|m| !m.is_empty()))
            }),
        })
    }
}

fn json_de(cuerpo: &[u8]) -> Option<Value> {
    serde_json::from_slice(cuerpo).ok()
}

/// Una lista (`GET /v1/galeria` o `/mias`): cuantas hay en total y las de
/// esta pagina. Una que no se entienda se salta.
pub fn leer_lista(cuerpo: &[u8]) -> Option<(usize, Vec<Item>)> {
    let v = json_de(cuerpo)?;
    let items: Vec<Item> = v
        .get("items")?
        .as_array()?
        .iter()
        .filter_map(Item::de)
        .collect();
    let total = v
        .get("total")
        .and_then(Value::as_u64)
        .map_or(items.len(), |n| n as usize);
    Some((total, items))
}

/// Una sola: la que contesta «Me gusta», o la de `{"item": …}` al publicar.
pub fn leer_item(cuerpo: &[u8]) -> Option<Item> {
    let v = json_de(cuerpo)?;
    Item::de(v.get("item").unwrap_or(&v))
}

/// Codifica para una direccion.
fn cifrar(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// La ruta de explorar.
pub fn ruta_de_lista(tipo: Option<Tipo>, busqueda: &str, orden: Orden, desde: usize) -> String {
    let mut r = format!("{RUTA}?orden={}&desde={desde}&n={POR_PAGINA}", orden.id());
    if let Some(t) = tipo {
        r.push_str("&tipo=");
        r.push_str(t.id());
    }
    let q: String = busqueda.trim().chars().take(80).collect();
    if !q.is_empty() {
        r.push_str("&q=");
        r.push_str(&cifrar(&q));
    }
    r
}

/// La ruta de una accion sobre `id` (`archivo`, `vista`, `gusta`,
/// `denunciar`, `borrar`). `None` si el id no es de los del servidor.
pub fn ruta_de(id: &str, accion: &str) -> Option<String> {
    id_valido(id).then(|| format!("{RUTA}/{id}/{accion}"))
}

fn extension(nombre: &str) -> String {
    nombre
        .rsplit_once('.')
        .map(|(_, e)| e.trim().to_lowercase())
        .unwrap_or_default()
}

/// Lo que se puede publicar y descargar: lo que PinDesk ensena o abre sin
/// ejecutar nada.
const ADMITIDAS: [&str; 20] = [
    "html",
    "htm",
    "dxf",
    "dwg",
    "ifc",
    "excalidraw",
    "pindesk",
    "pdf",
    "docx",
    "md",
    "txt",
    "csv",
    "xlsx",
    "pptx",
    "odt",
    "svg",
    "png",
    "jpg",
    "jpeg",
    "webp",
];

/// Si un archivo con ese nombre se admite. Sin letras de control ni las que
/// dan la vuelta al texto (con una en medio, un `.exe` se lee `.jpg`).
pub fn se_admite(nombre: &str) -> bool {
    let raro = |c: char| {
        c.is_control()
            || matches!(c, '\u{200E}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
    };
    !nombre.chars().any(raro)
        && (nombre.to_lowercase().ends_with(FIGURA)
            || ADMITIDAS.contains(&extension(nombre).as_str()))
}

/// **Si algo de la galeria es codigo por como se llama**: una pagina o un
/// SVG, se haya publicado como se haya publicado, y lo que dice ser miniapp.
pub fn se_llama_codigo(nombre: &str, tipo: Tipo) -> bool {
    tipo == Tipo::Miniapp || matches!(extension(nombre).as_str(), "html" | "htm" | "svg")
}

/// **Si lo que llego trae codigo dentro**, se llame como se llame: una pagina
/// o un dibujo con guiones, o un `.pindesk` con paginas en su ZIP (los nombres
/// de un ZIP van sin comprimir).
pub fn trae_codigo(b: &[u8]) -> bool {
    let hay = |b: &[u8], que: &[&str]| {
        que.iter().any(|q| {
            b.windows(q.len())
                .any(|w| w.eq_ignore_ascii_case(q.as_bytes()))
        })
    };
    if b.starts_with(b"PK") {
        return hay(b, &[".html", ".htm"]);
    }
    const PAGINA: [&str; 5] = ["<!doctype html", "<html", "<script", "<svg", "<iframe"];
    // En UTF-16 cada letra lleva un cero al lado.
    if b.starts_with(&[0xFF, 0xFE]) || b.starts_with(&[0xFE, 0xFF]) {
        let sin_ceros: Vec<u8> = b.iter().copied().filter(|x| *x != 0).collect();
        return hay(&sin_ceros, &PAGINA);
    }
    hay(b, &PAGINA)
}

/// El nombre con que se guarda aqui lo descargado: sin carpetas ni lo que
/// Windows no deja.
pub fn nombre_seguro(nombre: &str) -> String {
    let ultimo = nombre.rsplit(['/', '\\']).next().unwrap_or_default();
    let s: String = ultimo
        .trim()
        .chars()
        .map(|c| {
            if c.is_control() || r#":*?"<>|"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    // Con la extension siempre, aunque el nombre sea larguisimo.
    let (base, ext) = s.rsplit_once('.').unwrap_or((&s, ""));
    let base: String = base
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .chars()
        .take(80)
        .collect();
    let base = if base.is_empty() { "comunidad" } else { &base };
    let ext: String = ext.trim().to_lowercase().chars().take(12).collect();
    if ext.is_empty() {
        base.to_string()
    } else {
        format!("{base}.{ext}")
    }
}

/// Lo que mide como mucho una portada para ensenarla.
const LADO_VISTA: u32 = 4096;

/// **Si una portada se puede abrir**: un PNG o un JPEG de verdad que no diga
/// medir una barbaridad (unos KB pueden ocupar gigas al abrirse). Solo mira
/// su cabecera.
pub fn vista_abrible(b: &[u8]) -> bool {
    medidas(b).is_some_and(|(w, h)| (1..=LADO_VISTA).contains(&w) && (1..=LADO_VISTA).contains(&h))
}

fn medidas(b: &[u8]) -> Option<(u32, u32)> {
    let n = |i: usize, largo: usize| -> Option<u32> {
        Some(
            b.get(i..i + largo)?
                .iter()
                .fold(0, |a, x| (a << 8) | u32::from(*x)),
        )
    };
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Some((n(16, 4)?, n(20, 4)?));
    }
    if !b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return None;
    }
    // Las marcas del JPEG hasta la del cuadro (SOF), que trae las medidas.
    let mut i = 2;
    loop {
        if *b.get(i)? != 0xFF {
            return None;
        }
        match *b.get(i + 1)? {
            0xFF => i += 1,
            0xC4 | 0xC8 | 0xCC => i += 2 + n(i + 2, 2)? as usize,
            0xC0..=0xCF => return Some((n(i + 7, 2)?, n(i + 5, 2)?)),
            _ => i += 2 + n(i + 2, 2)? as usize,
        }
    }
}

/// La huella de unos bytes, en hexadecimal.
pub fn huella(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// **Si lo que llego es lo publicado**. Sin huella no vale: el servidor la
/// da siempre.
pub fn es_lo_publicado(b: &[u8], it: &Item) -> bool {
    !it.sha256.is_empty() && huella(b) == it.sha256
}

/// Lo que se va a publicar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Borrador {
    pub tipo: Tipo,
    pub titulo: String,
    pub descripcion: String,
    /// Separadas por comas, tal cual se escriben.
    pub etiquetas: String,
    pub nombre: String,
    pub contenido: Vec<u8>,
    /// PNG o JPEG, ya sin metadatos. Sin ella, una version nueva **quita** la
    /// portada de la de antes.
    pub vista: Option<Vec<u8>>,
    /// El id de la suya a la que sustituye.
    pub reemplaza: Option<String>,
    /// «Lo hice yo o puedo compartirlo».
    pub puedo_compartirlo: bool,
}

/// Lo que le falta a un borrador para poder publicarse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Falta {
    Archivo,
    TipoNoAdmitido,
    DemasiadoGrande,
    Titulo,
    Permiso,
    /// Una foto a la que no se le pueden quitar los metadatos.
    Metadatos,
}

impl Borrador {
    pub fn falta(&self) -> Option<Falta> {
        if self.contenido.is_empty() {
            Some(Falta::Archivo)
        } else if !se_admite(&self.nombre) {
            Some(Falta::TipoNoAdmitido)
        } else if self.contenido.len() > MAX_ARCHIVO {
            Some(Falta::DemasiadoGrande)
        } else if self.titulo.trim().chars().count() < MIN_TITULO {
            Some(Falta::Titulo)
        } else if !self.puedo_compartirlo {
            Some(Falta::Permiso)
        } else {
            None
        }
    }

    /// Las etiquetas, limpias y con los topes del servidor.
    pub fn lista_de_etiquetas(&self) -> Vec<String> {
        let mut v: Vec<String> = Vec::new();
        for e in self.etiquetas.split(',') {
            let e: String = e
                .trim()
                .trim_start_matches('#')
                .to_lowercase()
                .chars()
                .take(MAX_ETIQUETA)
                .collect();
            if !e.is_empty() && !v.contains(&e) {
                v.push(e);
            }
        }
        v.truncate(MAX_ETIQUETAS);
        v
    }

    /// El cuerpo de `POST /v1/galeria`, o lo que falta.
    pub fn cuerpo(&self) -> Result<Vec<u8>, Falta> {
        if let Some(f) = self.falta() {
            return Err(f);
        }
        let limpio = metadatos::limpiar(&self.nombre, &self.contenido)
            .map_err(|metadatos::NoSeLimpia| Falta::Metadatos)?;
        let contenido = limpio.as_deref().unwrap_or(&self.contenido);
        let b64 = base64::engine::general_purpose::STANDARD;
        let mut v = json!({
            "tipo": self.tipo.id(),
            "titulo": self.titulo.trim().chars().take(MAX_TITULO).collect::<String>(),
            "descripcion": self.descripcion.trim().chars().take(MAX_DESCRIPCION).collect::<String>(),
            "etiquetas": self.lista_de_etiquetas(),
            "nombre": self.nombre,
            "contenido": b64.encode(contenido),
        });
        if let Some(i) = self.vista.as_ref().filter(|i| i.len() <= MAX_VISTA) {
            v["vista"] = b64.encode(i).into();
        }
        if let Some(r) = &self.reemplaza {
            v["reemplaza"] = r.as_str().into();
            // Callarselo dejaria publica la portada de antes.
            if v.get("vista").is_none() {
                v["vista"] = Value::Null;
            }
        }
        Ok(v.to_string().into_bytes())
    }
}

/// El titulo que se propone para un archivo: su nombre, legible.
pub fn titulo_de(nombre: &str) -> String {
    let base = nombre
        .strip_suffix(FIGURA)
        .or_else(|| nombre.rsplit_once('.').map(|(b, _)| b))
        .unwrap_or(nombre)
        .replace(['-', '_'], " ");
    let mut c = base.trim().chars();
    c.next()
        .map(|p| p.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
        .chars()
        .take(MAX_TITULO)
        .collect()
}

/// **El nombre que se hace publico**: el de pila, como lo saca el servidor
/// de la cuenta (`autorNombre`). `None`: sale como anonimo.
pub fn autor_publico(nombre: Option<&str>) -> Option<String> {
    nombre?
        .split(' ')
        .next()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(|n| n.chars().take(40).collect())
}

/// Por que el servidor dijo que no.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Negativa {
    /// La sesion ya no vale: hay que entrar otra vez.
    SinSesion,
    Bloqueada,
    DemasiadasHoy,
    DemasiadoGrande,
    FaltaTitulo,
    YaNoEsta,
    NoEsTuya,
    Despacio,
    Otra,
}

/// Lo que quiere decir un codigo y el `error` de su cuerpo.
pub fn negativa(codigo: u32, cuerpo: &str) -> Negativa {
    let e = crate::documentos::error_de(cuerpo);
    match (e.as_deref(), codigo) {
        (Some("sin_sesion"), _) => Negativa::SinSesion,
        (Some("cuenta_bloqueada"), _) => Negativa::Bloqueada,
        (Some("demasiadas_hoy"), _) => Negativa::DemasiadasHoy,
        (Some("archivo_demasiado_grande" | "demasiado_grande"), _) => Negativa::DemasiadoGrande,
        (Some("falta_titulo"), _) => Negativa::FaltaTitulo,
        (Some("no_es_tuya"), _) => Negativa::NoEsTuya,
        (Some("no_existe"), _) => Negativa::YaNoEsta,
        (Some("demasiados_intentos"), _) => Negativa::Despacio,
        (_, 401) => Negativa::SinSesion,
        (_, 404) => Negativa::YaNoEsta,
        (_, 413) => Negativa::DemasiadoGrande,
        (_, 429) => Negativa::Despacio,
        _ => Negativa::Otra,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Lo que contesto `galeria.mjs` de verdad (Node 22) a cada peticion:
    /// lo hace `herramientas/muestras-comunidad.mjs`.
    fn muestras() -> Value {
        serde_json::from_str(include_str!("../pruebas/comunidad.json")).unwrap()
    }

    fn bytes(m: &Value, clave: &str) -> Vec<u8> {
        m[clave]["cuerpo"].to_string().into_bytes()
    }

    #[test]
    fn se_lee_lo_que_contesta_el_servidor_de_verdad() {
        let m = muestras();
        // Recien publicada: en revision, y solo su autor la ve.
        assert_eq!(m["publicar"]["codigo"], 200);
        let i = leer_item(&bytes(&m, "publicar")).unwrap();
        assert_eq!(i.mia, Some((Estado::EnRevision, None)));
        assert_eq!(
            (i.tipo, i.version, i.autor.as_str()),
            (Tipo::Figura, 1, "Ana")
        );
        assert_eq!(
            leer_lista(&bytes(&m, "antes_de_revisar")).unwrap(),
            (0, vec![])
        );
        assert_eq!(leer_lista(&bytes(&m, "mias")).unwrap().1.len(), 1);
        // Aprobada, la ve cualquiera, sin saber de quien es salvo el nombre.
        let (total, l) = leer_lista(&bytes(&m, "lista")).unwrap();
        assert_eq!((total, l.len()), (1, 1));
        let v = &l[0];
        assert_eq!(v.titulo, "Árbol de «prueba»");
        assert_eq!(v.etiquetas, ["árboles", "plano"]);
        assert_eq!(v.archivo, "arbol.svg");
        assert!(v.con_vista && v.mia.is_none() && !v.me_gusta);
        assert!(!bytes(&m, "lista").windows(9).any(|w| w == b"ana@x.org"));
        // La huella es la de lo que se mando.
        assert!(es_lo_publicado(&borrador().contenido, v));
        assert!(!es_lo_publicado(b"otra cosa", v));
        let g = leer_item(&bytes(&m, "gusta")).unwrap();
        assert!(g.me_gusta && g.gustos == 1);
        // Rechazada, con su motivo.
        let (_, l) = leer_lista(&bytes(&m, "mias_rechazada")).unwrap();
        assert_eq!(
            l[0].mia,
            Some((Estado::Rechazada, Some("No es tuyo".into())))
        );
        // Las negativas.
        for (clave, que) in [
            ("sin_sesion", Negativa::SinSesion),
            ("bloqueada", Negativa::Bloqueada),
            ("falta_titulo", Negativa::FaltaTitulo),
            ("no_existe", Negativa::YaNoEsta),
            ("no_es_tuya", Negativa::NoEsTuya),
            ("grande", Negativa::DemasiadoGrande),
            ("demasiadas_hoy", Negativa::DemasiadasHoy),
        ] {
            let codigo = m[clave]["codigo"].as_u64().unwrap() as u32;
            assert_eq!(
                negativa(codigo, &m[clave]["cuerpo"].to_string()),
                que,
                "{clave}"
            );
        }
        assert_eq!(negativa(502, "<html>"), Negativa::Otra);
        assert_eq!(negativa(429, ""), Negativa::Despacio);
    }

    fn borrador() -> Borrador {
        Borrador {
            tipo: Tipo::Figura,
            titulo: " Árbol de «prueba» ".into(),
            descripcion: "Para planos".into(),
            etiquetas: "Árboles, #plano,, árboles".into(),
            nombre: "arbol.svg".into(),
            contenido: b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec(),
            vista: Some(vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0]),
            reemplaza: None,
            puedo_compartirlo: true,
        }
    }

    #[test]
    fn el_cuerpo_de_publicar_es_el_que_admitio_el_servidor() {
        let m = muestras();
        let hecho: Value = serde_json::from_slice(&borrador().cuerpo().unwrap()).unwrap();
        assert_eq!(hecho, m["pedido"]);
        let nueva = Borrador {
            reemplaza: Some("abc".into()),
            vista: Some(vec![0; MAX_VISTA + 1]),
            ..borrador()
        };
        let v: Value = serde_json::from_slice(&nueva.cuerpo().unwrap()).unwrap();
        assert_eq!(v["reemplaza"], "abc");
        // Una portada enorme no se manda, y la de antes se quita: el servidor
        // de verdad la deja si no se le dice nada.
        assert_eq!(v.get("vista"), Some(&Value::Null));
        for (clave, sigue) in [("callada", true), ("quitada", false)] {
            assert_eq!(m[clave]["codigo"], 200);
            let i = leer_item(&bytes(&m, clave)).unwrap();
            assert_eq!(i.con_vista, sigue, "{clave}");
        }
        // Una nueva sin portada no tiene nada que quitar.
        let sin = Borrador {
            vista: None,
            ..borrador()
        };
        let v: Value = serde_json::from_slice(&sin.cuerpo().unwrap()).unwrap();
        assert!(v.get("vista").is_none());
    }

    #[test]
    fn de_una_foto_no_salen_sus_metadatos() {
        let mut foto = vec![0xFF, 0xD8, 0xFF, 0xE1, 0, 14];
        foto.extend(b"Exif\0\0GPS:19");
        foto.extend([0xFF, 0xDA, 0, 3, 1, 9, 9, 0xFF, 0xD9]);
        let mut b = Borrador {
            nombre: "casa.jpg".into(),
            contenido: foto,
            ..borrador()
        };
        let v: Value = serde_json::from_slice(&b.cuerpo().unwrap()).unwrap();
        let salio = base64::engine::general_purpose::STANDARD
            .decode(v["contenido"].as_str().unwrap())
            .unwrap();
        assert_eq!(
            salio,
            [0xFF, 0xD8, 0xFF, 0xDA, 0, 3, 1, 9, 9, 0xFF, 0xD9],
            "la imagen y nada mas"
        );
        // Si no se puede, no se publica.
        b.contenido.truncate(12);
        assert_eq!(b.cuerpo(), Err(Falta::Metadatos));
    }

    #[test]
    fn el_codigo_se_reconoce_por_lo_que_es_y_no_por_lo_que_dice_su_autor() {
        for si in ["a.html", "A.HTM", "logo.svg"] {
            assert!(se_llama_codigo(si, Tipo::Documento), "{si}");
        }
        assert!(se_llama_codigo("a.txt", Tipo::Miniapp));
        assert!(!se_llama_codigo("a.pdf", Tipo::Documento));
        let utf16: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain("<script>".bytes().flat_map(|b| [b, 0]))
            .collect();
        for si in [
            &b"\xEF\xBB\xBF  <!DOCTYPE HTML><p>"[..],
            b"hola <SCRIPT src=x>",
            b"<?xml version='1.0'?><svg onload='x'/>",
            b"PK\x03\x04......juegos/Mina.HTML....",
            &utf16,
        ] {
            assert!(trae_codigo(si), "{si:?}");
        }
        for no in [
            &b"%PDF-1.7"[..],
            b"PK\x03\x04word/document.xml",
            b"a < b",
            b"",
        ] {
            assert!(!trae_codigo(no), "{no:?}");
        }
    }

    #[test]
    fn sin_titulo_ni_permiso_no_sale_nada() {
        type Romper = fn(&mut Borrador);
        let casos: [(Romper, Falta); 5] = [
            (|b| b.contenido.clear(), Falta::Archivo),
            (|b| b.nombre = "arbol.exe".into(), Falta::TipoNoAdmitido),
            (
                |b| b.contenido = vec![0; MAX_ARCHIVO + 1],
                Falta::DemasiadoGrande,
            ),
            (|b| b.titulo = " ab ".into(), Falta::Titulo),
            (|b| b.puedo_compartirlo = false, Falta::Permiso),
        ];
        for (romper, falta) in casos {
            let mut b = borrador();
            romper(&mut b);
            assert_eq!(b.falta(), Some(falta));
            assert_eq!(b.cuerpo(), Err(falta));
        }
        assert_eq!(borrador().falta(), None);
    }

    #[test]
    fn nada_que_se_ejecute_y_ningun_nombre_que_se_salga() {
        for si in ["a.html", "Plano.DWG", "b.figura.json", "x.y.pdf"] {
            assert!(se_admite(si), "{si}");
        }
        for no in [
            "a.exe",
            "a.pdf.lnk",
            "a.bat",
            "a.json",
            "sin-extension",
            "a.hta",
            "a\u{202E}fdp.pdf",
            "",
        ] {
            assert!(!se_admite(no), "{no:?}");
        }
        assert_eq!(nombre_seguro("..\\..\\Inicio\\a:b.html"), "a_b.html");
        assert_eq!(nombre_seguro("/etc/passwd"), "passwd");
        assert_eq!(nombre_seguro("...pdf"), "comunidad.pdf");
        assert_eq!(nombre_seguro(""), "comunidad");
        assert_eq!(nombre_seguro("a.PDF\u{3000}"), "a.pdf");
        let largo = nombre_seguro(&format!("{}.pdf", "ñ".repeat(300)));
        assert!(largo.ends_with(".pdf") && largo.chars().count() == 84);
        // Un id raro no llega a la direccion.
        assert_eq!(ruta_de("../v1/cuenta", "borrar"), None);
        assert_eq!(
            ruta_de("a-B_9", "vista").unwrap(),
            "/v1/galeria/a-B_9/vista"
        );
        let raro = json!({"id": "../x", "archivo": {"nombre": "a.pdf"}});
        assert_eq!(Item::de(&raro), None);
    }

    #[test]
    fn una_portada_que_dice_ser_enorme_no_se_abre() {
        let png = |w: u32, h: u32| {
            let mut b = vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0, 0, 13];
            b.extend_from_slice(b"IHDR");
            b.extend_from_slice(&w.to_be_bytes());
            b.extend_from_slice(&h.to_be_bytes());
            b
        };
        assert!(vista_abrible(&png(640, 480)));
        assert!(!vista_abrible(&png(60_000, 60_000)));
        assert!(!vista_abrible(&png(0, 10)));
        // Un JPEG: APP0, una tabla y el cuadro (alto y luego ancho).
        let jpg = [
            0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 1, 2, 0xFF, 0xC4, 0, 3, 9, 0xFF, 0xC0, 0, 17, 8, 1, 0, 2,
            0, 3,
        ];
        assert_eq!(medidas(&jpg), Some((512, 256)));
        assert!(vista_abrible(&jpg));
        for roto in [&jpg[..12], b"<html>", b"", &png(9, 9)[..18]] {
            assert!(!vista_abrible(roto));
        }
    }

    #[test]
    fn las_rutas_los_titulos_y_el_autor() {
        assert_eq!(
            ruta_de_lista(None, "  ", Orden::Populares, 0),
            "/v1/galeria?orden=populares&desde=0&n=30"
        );
        assert_eq!(
            ruta_de_lista(Some(Tipo::Plano), "año & 1", Orden::Nuevas, 30),
            "/v1/galeria?orden=nuevas&desde=30&n=30&tipo=plano&q=a%C3%B1o%20%26%201"
        );
        assert_eq!(titulo_de("mi-app_de notas.html"), "Mi app de notas");
        assert_eq!(titulo_de("árbol.figura.json"), "Árbol");
        assert_eq!(autor_publico(Some("Ana Pérez")).as_deref(), Some("Ana"));
        assert_eq!(autor_publico(Some("")), None);
        assert_eq!(autor_publico(None), None);
        for t in Tipo::TODOS {
            assert_eq!(Tipo::de(t.id()), t);
        }
        assert_eq!(Tipo::del_nombre("a.figura.json"), Tipo::Figura);
        assert_eq!(Tipo::del_nombre("a.HTML"), Tipo::Miniapp);
    }
}
