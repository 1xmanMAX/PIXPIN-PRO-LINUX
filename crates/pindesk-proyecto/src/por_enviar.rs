//! **Lo que espera en la caja de escribir** (Android `507a55f32`,
//! `guardados/PendientesDelChat.kt`, 26-dic-2026, como en el iPhone): lo que
//! se graba, se arrastra o se pega no se envia solo; se queda encima de lo
//! escrito. Se oye o se ve, se ordena, se quita, se envia, o se mantiene
//! «Enviar» para que avise o llame. No se pierde si la app se cierra: los
//! ficheros van en `por-enviar/<id>/<nombre>` y su lista en
//! `por-enviar/lista.json`, con las mismas palabras que el movil. No viaja.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

pub const TOPE: usize = 30;
pub const CARPETA: &str = "por-enviar";
const LISTA: &str = "lista.json";

/// Lo que puede esperar. El video corto y el sticker los ponen su grabadora
/// y su coleccion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Clase {
    #[serde(rename = "VOZ")]
    Voz,
    #[serde(rename = "VIDEO")]
    Video,
    #[serde(rename = "ARCHIVO")]
    Archivo,
    #[serde(rename = "STICKER")]
    Sticker,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pendiente {
    pub id: String,
    pub nombre: String,
    pub clase: Clase,
    #[serde(rename = "duracionMs", default)]
    pub duracion_ms: i64,
    #[serde(default)]
    pub picos: Vec<i32>,
    /// Lo que no se entiende, tal cual.
    #[serde(flatten)]
    pub resto: serde_json::Map<String, serde_json::Value>,
}

const FOTOS: [&str; 9] = [
    "png", "jpg", "jpeg", "heic", "heif", "gif", "webp", "bmp", "avif",
];

impl Pendiente {
    pub fn es_foto(&self) -> bool {
        self.clase == Clase::Sticker
            || self
                .nombre
                .rsplit_once('.')
                .is_some_and(|(_, e)| FOTOS.contains(&e.to_lowercase().as_str()))
    }

    pub fn fichero(&self, raiz: &Path) -> PathBuf {
        raiz.join(CARPETA).join(&self.id).join(&self.nombre)
    }
}

type PorChat = BTreeMap<String, Vec<Pendiente>>;

static CANDADO: Mutex<()> = Mutex::new(());

fn leer_todo(raiz: &Path) -> PorChat {
    std::fs::read(raiz.join(CARPETA).join(LISTA))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn guardar_todo(raiz: &Path, mut v: PorChat) -> std::io::Result<()> {
    v.retain(|_, l| !l.is_empty());
    let c = raiz.join(CARPETA);
    std::fs::create_dir_all(&c)?;
    let nuevo = c.join("lista.json.nuevo");
    std::fs::write(&nuevo, serde_json::to_vec(&v)?)?;
    std::fs::rename(&nuevo, c.join(LISTA))
}

/// Lo que espera en `chat`. Lo que perdio su fichero no sale.
pub fn de(raiz: &Path, chat: &str) -> Vec<Pendiente> {
    leer_todo(raiz)
        .remove(chat)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.fichero(raiz).is_file())
        .collect()
}

/// **Al arrancar**: fuera las carpetas de algo que ya no espera (se cerro a
/// medias de quitarlo).
pub fn limpiar(raiz: &Path) {
    let _c = CANDADO.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(dir) = std::fs::read_dir(raiz.join(CARPETA)) else {
        return;
    };
    // Con la lista ilegible no se borra nada: no se sabe que esperaba.
    let lista = raiz.join(CARPETA).join(LISTA);
    let Ok(todo) = std::fs::read(&lista)
        .map_err(|_| ())
        .and_then(|b| serde_json::from_slice::<PorChat>(&b).map_err(|_| ()))
    else {
        return;
    };
    for e in dir.flatten() {
        let id = e.file_name().to_string_lossy().into_owned();
        if e.path().is_dir() && !todo.values().flatten().any(|p| p.id == id) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Un nombre que valga de fichero: sin barras, sin lo que Windows no admite
/// y sin nada que se salga de su carpeta.
pub fn nombre_seguro(n: &str) -> String {
    let limpio: String = n
        .chars()
        .map(|c| {
            if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let limpio = limpio
        .trim()
        .trim_start_matches('.')
        .trim_end_matches(['.', ' '])
        .to_string();
    if limpio.is_empty() {
        return "archivo".into();
    }
    if limpio.chars().count() <= 120 {
        return limpio;
    }
    let ext: String = limpio
        .rsplit_once('.')
        .map(|(_, e)| e.chars().take(10).collect())
        .unwrap_or_default();
    let mut corto: String = limpio.chars().take(119 - ext.chars().count()).collect();
    if !ext.is_empty() {
        corto.push('.');
        corto.push_str(&ext);
    }
    corto
}

/// Lo que se deja esperando: un fichero que se mueve aqui (lo grabado) o que
/// se copia (lo de fuera, que sigue siendo suyo), o unos bytes (lo pegado).
pub enum Origen<'a> {
    Mover(&'a Path),
    Copiar(&'a Path),
    Bytes(&'a [u8]),
}

/// **Deja algo esperando en `chat`.** `Ok(None)` si no cabe.
pub fn poner(
    raiz: &Path,
    chat: &str,
    id: &str,
    nombre: &str,
    clase: Clase,
    origen: Origen,
) -> std::io::Result<Option<Pendiente>> {
    let _c = CANDADO.lock().unwrap_or_else(|e| e.into_inner());
    let mut todo = leer_todo(raiz);
    if todo.get(chat).is_some_and(|l| l.len() >= TOPE) {
        return Ok(None);
    }
    let p = Pendiente {
        id: id.to_string(),
        nombre: nombre_seguro(nombre),
        clase,
        duracion_ms: 0,
        picos: Vec::new(),
        resto: Default::default(),
    };
    let destino = p.fichero(raiz);
    let casa = raiz.join(CARPETA).join(&p.id);
    std::fs::create_dir_all(&casa)?;
    let hecho = match origen {
        Origen::Mover(o) => std::fs::rename(o, &destino).or_else(|_| {
            std::fs::copy(o, &destino)?;
            std::fs::remove_file(o)
        }),
        Origen::Copiar(o) => std::fs::copy(o, &destino).map(|_| ()),
        Origen::Bytes(b) => std::fs::write(&destino, b),
    };
    let hecho = hecho.and_then(|()| {
        todo.entry(chat.to_string()).or_default().push(p.clone());
        guardar_todo(raiz, todo)
    });
    if let Err(e) = hecho {
        let _ = std::fs::remove_dir_all(&casa);
        return Err(e);
    }
    Ok(Some(p))
}

/// **Guarda la fila de `chat` tal como queda**: ordenada, o con algo
/// cambiado (la duracion de una voz, de foto a sticker).
pub fn dejar(raiz: &Path, chat: &str, lista: &[Pendiente]) -> std::io::Result<()> {
    let _c = CANDADO.lock().unwrap_or_else(|e| e.into_inner());
    let mut todo = leer_todo(raiz);
    todo.insert(chat.to_string(), lista.to_vec());
    guardar_todo(raiz, todo)
}

/// Ya enviado (o quitado): fuera su apunte y su fichero.
pub fn borrar(raiz: &Path, chat: &str, id: &str) -> std::io::Result<()> {
    let _c = CANDADO.lock().unwrap_or_else(|e| e.into_inner());
    let mut todo = leer_todo(raiz);
    if let Some(l) = todo.get_mut(chat) {
        l.retain(|p| p.id != id);
    }
    guardar_todo(raiz, todo)?;
    let _ = std::fs::remove_dir_all(raiz.join(CARPETA).join(id));
    Ok(())
}

// ------------------------------------------------------------- el envio

/// **Que va a cada mensaje** (`EnvioDeLaCaja.plan`): lo escrito y lo que
/// esperaba, en su orden. Con una foto o un archivo, lo escrito es su pie;
/// con una voz, un video o un sticker, va aparte. La hora se le pone a lo
/// que habla; si no, a lo primero; sin nada esperando, a la nota.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    /// Si lo escrito va en su propia nota, delante de lo demas.
    pub nota_aparte: bool,
    /// El que lleva lo escrito de pie.
    pub con_pie: Option<usize>,
    /// A cual se le pone la hora; `None`, a la nota.
    pub con_hora: Option<usize>,
}

pub fn plan(texto: &str, van: &[Clase]) -> Plan {
    let hay_texto = !texto.trim().is_empty();
    let con_pie = hay_texto
        .then(|| van.iter().position(|c| *c == Clase::Archivo))
        .flatten();
    let habla = van
        .iter()
        .position(|c| matches!(c, Clase::Voz | Clase::Video));
    Plan {
        nota_aparte: hay_texto && con_pie.is_none(),
        con_pie,
        con_hora: habla.or((!van.is_empty()).then_some(0)),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn raiz(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("por-enviar-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn lo_que_espera_sigue_al_volver_a_abrir_y_cada_chat_con_lo_suyo() {
        let r = raiz("vuelve");
        let fuera = r.join("plano.pdf");
        std::fs::write(&fuera, b"%PDF").unwrap();
        let a = poner(
            &r,
            "c1",
            "a",
            "plano.pdf",
            Clase::Archivo,
            Origen::Copiar(&fuera),
        )
        .unwrap()
        .unwrap();
        let grabado = r.join("voz.parcial");
        std::fs::write(&grabado, b"m4a").unwrap();
        let mut v = poner(
            &r,
            "c1",
            "v",
            "voz.m4a",
            Clase::Voz,
            Origen::Mover(&grabado),
        )
        .unwrap()
        .unwrap();
        poner(&r, "c2", "b", "f.png", Clase::Archivo, Origen::Bytes(b"x")).unwrap();
        // Lo de fuera se queda donde estaba; lo grabado se lleva.
        assert!(fuera.is_file() && !grabado.exists());
        v.duracion_ms = 4_000;
        v.picos = vec![1, 2];
        dejar(&r, "c1", &[v.clone(), a.clone()]).unwrap();
        assert_eq!(de(&r, "c1"), [v, a.clone()]);
        assert_eq!(de(&r, "c2").len(), 1);
        assert!(de(&r, "otro").is_empty());
        borrar(&r, "c1", "v").unwrap();
        assert_eq!(de(&r, "c1"), std::slice::from_ref(&a));
        assert!(!r.join(CARPETA).join("v").exists());
        // Sin su fichero, no sale.
        std::fs::remove_file(a.fichero(&r)).unwrap();
        assert!(de(&r, "c1").is_empty());
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn el_formato_es_el_del_movil() {
        let r = raiz("formato");
        std::fs::create_dir_all(r.join(CARPETA).join("x")).unwrap();
        std::fs::write(r.join(CARPETA).join("x").join("n.m4a"), b"").unwrap();
        let texto = r#"{"":[{"id":"x","nombre":"n.m4a","clase":"VOZ","duracionMs":5,"picos":[3],"nuevo":true}]}"#;
        std::fs::write(r.join(CARPETA).join(LISTA), texto).unwrap();
        let v = de(&r, "");
        assert_eq!((v[0].clase, v[0].duracion_ms), (Clase::Voz, 5));
        dejar(&r, "", &v).unwrap();
        let sale = std::fs::read_to_string(r.join(CARPETA).join(LISTA)).unwrap();
        assert_eq!(sale, texto);
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn al_limpiar_se_va_lo_huerfano_y_con_la_lista_rota_nada() {
        let r = raiz("limpia");
        poner(&r, "c", "a", "f.png", Clase::Archivo, Origen::Bytes(b"x")).unwrap();
        let huerfano = r.join(CARPETA).join("h");
        std::fs::create_dir_all(&huerfano).unwrap();
        limpiar(&r);
        assert!(!huerfano.exists() && de(&r, "c").len() == 1);
        std::fs::write(r.join(CARPETA).join(LISTA), "roto").unwrap();
        limpiar(&r);
        assert!(r.join(CARPETA).join("a").exists());
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn hay_un_tope_y_los_nombres_no_se_salen_de_su_carpeta() {
        let r = raiz("tope");
        for i in 0..TOPE {
            let id = i.to_string();
            assert!(
                poner(&r, "c", &id, "f.png", Clase::Archivo, Origen::Bytes(b""))
                    .unwrap()
                    .is_some()
            );
        }
        let uno_mas = poner(&r, "c", "de-mas", "f", Clase::Archivo, Origen::Bytes(b"")).unwrap();
        assert!(uno_mas.is_none());
        assert_eq!(nombre_seguro("../a:b.png"), "_a_b.png");
        assert_eq!(nombre_seguro(" ... "), "archivo");
        let largo = nombre_seguro(&format!("{}.pdf", "ñ".repeat(200)));
        assert_eq!(largo.chars().count(), 120);
        assert!(largo.ends_with(".pdf"));
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn lo_escrito_va_de_pie_de_un_archivo_y_aparte_de_una_voz() {
        use Clase::*;
        let p = |t: &str, v: &[Clase]| {
            let p = plan(t, v);
            (p.nota_aparte, p.con_pie, p.con_hora)
        };
        assert_eq!(p("hola", &[]), (true, None, None));
        assert_eq!(p("hola", &[Archivo, Archivo]), (false, Some(0), Some(0)));
        assert_eq!(p("hola", &[Voz]), (true, None, Some(0)));
        assert_eq!(
            p("hola", &[Sticker, Voz, Archivo]),
            (false, Some(2), Some(1))
        );
        assert_eq!(p("  ", &[Archivo]), (false, None, Some(0)));
    }
}
