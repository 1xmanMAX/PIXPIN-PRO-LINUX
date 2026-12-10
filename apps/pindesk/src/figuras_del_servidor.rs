//! **Las figuras de serie del servidor, en este PC** (Android v0.207.0,
//! `motor/FigurasDelServidor.kt`; el usuario: «que todas las figuras esten
//! en el servidor; que cada uno descargue lo que necesita, elija solo
//! algunas y haga su propia lista, y suba sus propias figuras en SVG»).
//!
//! La ventana de las figuras del lienzo (`ventana_editor/figuras/ventana`)
//! tiene «Más figuras»: los paquetes del servidor, uno por categoria
//! (`pindesk_cuenta::figuras`, `GET /v1/figuras` y `/v1/figuras/<id>`):
//!
//! - **Descargar** uno lo guarda en `<raiz>/figuras-del-servidor/<id>.json.gz`
//!   (con su huella comprobada) y sus figuras entran en la biblioteca por su
//!   id: las de serie que el PC ya traia se sustituyen por las del servidor,
//!   que son las mismas piezas, y las nuevas salen en su categoria.
//! - **Ver y elegir** baja un paquete solo a la cache, para marcar algunas y
//!   pasarlas a «Mis figuras» (copias propias, que viajan al movil).
//! - **Quitar** borra el fichero y saca de la biblioteca las figuras que
//!   solo traia el paquete: las propias y las que el PC ya trae de fabrica
//!   se quedan (quitar deja la biblioteca como antes de descargar).
//!
//! A diferencia de Android, el PC sigue trayendo sus 627 de serie dentro
//! (`pindesk_motor2d::figuras_de_serie`): sin red, todo sigue como estaba.
//! El indice visto la ultima vez se guarda para ensenarlo sin conexion.
//!
//! Lo puro (leer el indice, ids, fusionar, «Mias») vive en
//! `pindesk_motor2d::figuras_del_servidor`; aqui, el disco, el gzip y la
//! huella. Todo bloquea: se llama desde un hilo de fondo.

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};

use pindesk_motor2d::biblioteca::FiguraGuardada;
use pindesk_motor2d::figuras_del_servidor::{self as serv, Indice, Paquete};
use sha2::{Digest, Sha256};

/// Lo mas que se descomprime de un paquete (el mas grande abierto son
/// unos pocos MB): un gzip roto o malicioso no llena la memoria.
const MAX_ABIERTO: u64 = 64 * 1024 * 1024;

/// La carpeta de lo descargado, en la raiz de los datos (no viaja: cada
/// aparato baja lo suyo).
pub fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join("figuras-del-servidor")
}

fn archivo(raiz: &Path, id: &str) -> Option<PathBuf> {
    serv::id_valido(id).then(|| carpeta(raiz).join(format!("{id}.json.gz")))
}

fn indice_guardado(raiz: &Path) -> PathBuf {
    carpeta(raiz).join("indice.json")
}

/// La huella de unos bytes, en hex (la del indice).
pub fn huella(b: &[u8]) -> String {
    Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// **Abre un paquete**: comprueba su huella (si el indice trae una) y lo
/// descomprime. `Err` en palabras si llego danado o no es lo que dice.
pub fn abrir(gz: &[u8], sha256: &str) -> Result<Vec<FiguraGuardada>, String> {
    if !sha256.is_empty() && huella(gz) != sha256 {
        return Err("el paquete llegó dañado; vuelve a intentarlo".into());
    }
    let mut texto = String::new();
    flate2::read::GzDecoder::new(gz)
        .take(MAX_ABIERTO)
        .read_to_string(&mut texto)
        .map_err(|e| format!("el paquete no se pudo abrir: {e}"))?;
    let figuras = serv::leer_paquete(&texto);
    if figuras.is_empty() {
        return Err("el paquete no trae ninguna figura".into());
    }
    Ok(figuras)
}

/// **Lo que hay en el servidor**, en el orden del menu. Con red, el de
/// ahora (y se guarda); sin ella, el ultimo que se vio.
pub fn indice(raiz: &Path) -> Result<Indice, String> {
    let ahora = pindesk_cuenta::figuras::indice();
    let texto = match ahora {
        Ok(t) => {
            let _ = std::fs::create_dir_all(carpeta(raiz));
            let _ = escribir(&indice_guardado(raiz), t.as_bytes());
            t
        }
        Err(e) => std::fs::read_to_string(indice_guardado(raiz)).map_err(|_| e.to_string())?,
    };
    let mut i = serv::leer_indice(&texto).ok_or("el servidor no dio la lista de figuras")?;
    serv::ordenar(&mut i.paquetes);
    Ok(i)
}

/// Los ids de los paquetes descargados.
pub fn descargados(raiz: &Path) -> HashSet<String> {
    std::fs::read_dir(carpeta(raiz))
        .map(|d| {
            d.flatten()
                .filter_map(|e| {
                    let n = e.file_name().to_string_lossy().into_owned();
                    n.strip_suffix(".json.gz")
                        .filter(|id| serv::id_valido(id))
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Escribe al lado y renombra: un corte a medias no deja un paquete roto.
fn escribir(destino: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = destino.with_extension("tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, destino)
}

fn bajar(p: &Paquete) -> Result<Vec<u8>, String> {
    pindesk_cuenta::figuras::paquete(&p.id).map_err(|e| e.to_string())
}

/// **Descargar** un paquete para tenerlo siempre (tambien sin red): si el
/// que ya esta tiene la huella del indice, no se vuelve a bajar. Devuelve
/// sus figuras.
pub fn descargar(raiz: &Path, p: &Paquete) -> Result<Vec<FiguraGuardada>, String> {
    let destino = archivo(raiz, &p.id).ok_or("ese paquete no vale")?;
    if let Ok(ya) = std::fs::read(&destino)
        && !p.sha256.is_empty()
        && huella(&ya) == p.sha256
        && let Ok(f) = abrir(&ya, &p.sha256)
    {
        return Ok(f);
    }
    let gz = bajar(p)?;
    let figuras = abrir(&gz, &p.sha256)?;
    std::fs::create_dir_all(carpeta(raiz)).map_err(|e| e.to_string())?;
    escribir(&destino, &gz).map_err(|e| e.to_string())?;
    Ok(figuras)
}

/// **Ver** un paquete sin descargarlo: el descargado si esta; si no, bajado
/// a la carpeta temporal (por su huella: dos veces el mismo no se baja dos
/// veces).
pub fn ver(raiz: &Path, p: &Paquete) -> Result<Vec<FiguraGuardada>, String> {
    if let Some(f) = archivo(raiz, &p.id)
        && let Ok(gz) = std::fs::read(f)
        && let Ok(fs) = abrir(&gz, "")
    {
        return Ok(fs);
    }
    if !serv::id_valido(&p.id) {
        return Err("ese paquete no vale".into());
    }
    let cache = std::env::temp_dir().join("pindesk-figuras");
    let f = cache.join(format!(
        "{}-{}.json.gz",
        p.id,
        p.sha256.get(..12).unwrap_or("sin-huella")
    ));
    if !p.sha256.is_empty()
        && let Ok(gz) = std::fs::read(&f)
        && let Ok(fs) = abrir(&gz, &p.sha256)
    {
        return Ok(fs);
    }
    let gz = bajar(p)?;
    let fs = abrir(&gz, &p.sha256)?;
    let _ = std::fs::create_dir_all(&cache);
    let _ = escribir(&f, &gz);
    Ok(fs)
}

/// Las figuras de un paquete descargado (vacio si no esta o no se lee).
pub fn figuras_descargadas(raiz: &Path, id: &str) -> Vec<FiguraGuardada> {
    archivo(raiz, id)
        .and_then(|f| std::fs::read(f).ok())
        .and_then(|gz| abrir(&gz, "").ok())
        .unwrap_or_default()
}

/// **Quitar** un paquete descargado: devuelve sus figuras (para sacarlas de
/// la biblioteca) y borra el fichero.
pub fn quitar(raiz: &Path, id: &str) -> Vec<FiguraGuardada> {
    let figuras = figuras_descargadas(raiz, id);
    if let Some(f) = archivo(raiz, id) {
        let _ = std::fs::remove_file(f);
    }
    figuras
}

/// **Subir SVG**: cada fichero elegido, a figura propia (`Ok`), o el motivo
/// por el que no (`Err` con el nombre delante). Hasta 400 KB por fichero,
/// como el movil (el lector corta en 200 KB y lo dice).
pub fn leer_svgs(rutas: &[PathBuf]) -> Vec<Result<FiguraGuardada, String>> {
    rutas
        .iter()
        .map(|r| {
            let nombre = r
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let leido = std::fs::metadata(r)
                .map_err(|e| e.to_string())
                .and_then(|m| {
                    if m.len() > 400_000 {
                        Err(format!(
                            "ocupa demasiado ({} KB; hasta 200 KB)",
                            m.len() / 1024
                        ))
                    } else {
                        std::fs::read(r).map_err(|e| e.to_string())
                    }
                })
                .and_then(|b| String::from_utf8(b).map_err(|_| "no es texto".to_string()))
                .and_then(|t| pindesk_ia::svg::figura_de_svg(&t, &nombre));
            leido.map_err(|e| format!("{nombre}: {e}"))
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::io::Write;

    fn gz(texto: &str) -> Vec<u8> {
        let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        e.write_all(texto.as_bytes()).unwrap();
        e.finish().unwrap()
    }

    const PAQUETE: &str = r##"[{"id":"serie-gratitud","nombre":"Diario · Gratitud","propia":true,"elementos":[
        {"id":"a","type":"rectangle","x":0,"y":0,"width":30,"height":10,"strokeColor":"#1e1e1e",
         "backgroundColor":"transparent","opacity":100,"seed":1,"version":1,"isDeleted":false}]}]"##;

    #[test]
    fn un_paquete_se_abre_con_su_huella_y_uno_danado_no() {
        let b = gz(PAQUETE);
        let h = huella(&b);
        assert_eq!(h.len(), 64);
        let fs = abrir(&b, &h).unwrap();
        assert_eq!(fs[0].id, "serie-gratitud");
        // Sin huella (lo ya guardado), tambien.
        assert_eq!(abrir(&b, "").unwrap().len(), 1);
        // Casos negativos: otra huella, bytes que no son gzip, o vacio.
        assert!(abrir(&b, &"0".repeat(64)).is_err());
        assert!(abrir(b"no es gzip", "").is_err());
        assert!(abrir(&gz("[]"), "").is_err());
    }

    #[test]
    fn lo_descargado_se_lista_y_se_quita_sin_salirse_de_la_carpeta() {
        let raiz =
            std::env::temp_dir().join(format!("pindesk-figuras-serv-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(carpeta(&raiz)).unwrap();
        std::fs::write(archivo(&raiz, "diario").unwrap(), gz(PAQUETE)).unwrap();
        std::fs::write(carpeta(&raiz).join("indice.json"), b"{}").unwrap();
        std::fs::write(carpeta(&raiz).join("Malo.json.gz"), b"x").unwrap();
        assert_eq!(descargados(&raiz), HashSet::from(["diario".to_string()]));
        assert_eq!(figuras_descargadas(&raiz, "diario").len(), 1);
        assert_eq!(quitar(&raiz, "diario").len(), 1);
        assert!(descargados(&raiz).is_empty());
        // Un id que no vale no toca nada.
        assert!(archivo(&raiz, "../fuera").is_none());
        assert!(quitar(&raiz, "../fuera").is_empty());
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
