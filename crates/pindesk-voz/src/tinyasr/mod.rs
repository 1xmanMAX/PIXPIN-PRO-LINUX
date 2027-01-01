//! **TinyASR, el tercer motor de voz** (Android `e869e9dac`, 31-dic-2026),
//! a prueba y sin quitar los otros: Ajustes › Voz.
//!
//! Oye **frases enteras**: se habla, se hace una pausa y la frase se pasa a
//! texto de una vez, en este equipo y sin red. Ligero (~40 MB que se bajan al
//! elegirlo, ~110 MB de memoria y decimas por frase en un solo nucleo) y con
//! dos idiomas a la vez, tambien mezclados en la misma frase.
//!
//! El motor es `librerias/voz-tinyasr` (Apache-2.0, igual que en Android):
//! Rust puro, sin ONNX Runtime ni DLL. Aqui, que se baja ([`catalogo`]), para
//! que idiomas ([`Plan`]) y el [`Motor`], que es de un solo hilo.

#![cfg_attr(not(windows), allow(dead_code))]

pub mod catalogo;
mod motor;

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use catalogo::{Fichero, MODELOS, Modelo, OREJA, REVISION, VOZ};
#[cfg(windows)]
pub use motor::transcribir_con;
pub use motor::{Dicho, Frases, Motor, PAUSA_MS};

use crate::ErrorVoz;
use crate::dos_idiomas::{Idiomas, ModoDeIdiomas};
use crate::llamada::dos_idiomas::{Par, codigo};

/// El modelo de un idioma («es-PE» → el de espanol), si TinyASR lo sabe.
pub fn modelo_de(idioma: &str) -> Option<&'static Modelo> {
    let c = codigo(idioma);
    MODELOS.iter().find(|m| m.idiomas.contains(&c.as_str()))
}

/// **Con que se oye**: el par que TinyASR sabe y el modelo de cada idioma
/// (el mismo para los dos si hay uno que los sepa).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub par: Par,
    pub modelos: Vec<&'static Modelo>,
}

impl Plan {
    /// Lo que hace falta en el disco.
    pub fn ficheros(&self) -> Vec<Fichero> {
        let mut v = vec![VOZ];
        if self.par.dos() {
            v.push(OREJA);
        }
        for m in &self.modelos {
            if !v.contains(&m.fichero) {
                v.push(m.fichero);
            }
        }
        v
    }
}

/// **El plan para un par**; `None` si no sabe el primero. Si no sabe el
/// segundo, solo el primero.
pub fn plan(par: &Par) -> Option<Plan> {
    let uno = modelo_de(&par.primero)?;
    let solo = || Plan {
        par: Par {
            primero: par.primero.clone(),
            segundo: None,
        },
        modelos: vec![uno],
    };
    let Some(otro) = par.segundo.as_deref() else {
        return Some(solo());
    };
    let sabe = |m: &&Modelo| m.idiomas.contains(&par.primero.as_str()) && m.idiomas.contains(&otro);
    let modelos = match (MODELOS.iter().find(sabe), modelo_de(otro)) {
        (Some(m), _) => vec![m, m],
        (None, Some(dos)) => vec![uno, dos],
        (None, None) => return Some(solo()),
    };
    Some(Plan {
        par: par.clone(),
        modelos,
    })
}

/// Los idiomas de una nota como par. `None` con «todo en el primero», que
/// pide traducir y eso TinyASR no lo hace.
pub fn par_de(i: &Idiomas) -> Option<Par> {
    (i.otro.is_none() || i.modo == ModoDeIdiomas::CadaUno).then(|| Par {
        primero: codigo(&i.principal),
        segundo: i.otro.as_deref().map(codigo),
    })
}

fn raiz_de(raiz: &Path) -> PathBuf {
    raiz.join("tinyasr")
}

/// `<datos>/tinyasr/<revision>/`.
pub fn carpeta(raiz: &Path) -> PathBuf {
    raiz_de(raiz).join(&REVISION[..12])
}

fn entero(dir: &Path, f: &Fichero) -> bool {
    std::fs::metadata(dir.join(f.nombre)).is_ok_and(|m| m.len() == f.abierto)
}

fn faltan(raiz: &Path, par: &Par) -> Vec<Fichero> {
    let dir = carpeta(raiz);
    plan(par).map_or_else(Vec::new, |p| {
        p.ficheros()
            .into_iter()
            .filter(|f| !entero(&dir, f))
            .collect()
    })
}

/// Si esta todo para oir en ese par.
pub fn listo(raiz: &Path, par: &Par) -> bool {
    plan(par).is_some() && faltan(raiz, par).is_empty()
}

/// Lo que falta por bajar, en bytes.
pub fn falta_bajar(raiz: &Path, par: &Par) -> u64 {
    faltan(raiz, par).iter().map(|f| f.bytes).sum()
}

/// Si hay algo bajado (aunque sea a medias): para ofrecer «Borrar».
pub fn algo_bajado(raiz: &Path) -> bool {
    std::fs::read_dir(raiz_de(raiz)).is_ok_and(|mut d| d.next().is_some())
}

pub fn borrar(raiz: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(raiz_de(raiz)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn fallo(que: &str, detalle: impl std::fmt::Display) -> ErrorVoz {
    ErrorVoz::Descarga {
        que: que.to_string(),
        detalle: detalle.to_string(),
    }
}

/// Un avance por fichero: lo leido y, si se sabe, el total.
type Leidos<'a> = &'a mut dyn FnMut(u64, Option<u64>);

/// **Baja lo que falte** para ese par, de su primer sitio o del segundo.
#[cfg(windows)]
pub fn bajar(
    raiz: &Path,
    par: &Par,
    avance: &mut dyn FnMut(f32),
    cancelado: &AtomicBool,
) -> Result<(), ErrorVoz> {
    bajar_con(raiz, par, avance, cancelado, |url, a, leidos, c| {
        crate::whisper::bajar::bajar(url, a, leidos, c).map(|_| ())
    })
}

/// Lo mismo con quien baja aparte, para probarlo sin red.
fn bajar_con(
    raiz: &Path,
    par: &Par,
    avance: &mut dyn FnMut(f32),
    cancelado: &AtomicBool,
    mut baja: impl FnMut(&str, &Path, Leidos<'_>, &AtomicBool) -> Result<(), ErrorVoz>,
) -> Result<(), ErrorVoz> {
    let dir = carpeta(raiz);
    std::fs::create_dir_all(&dir).map_err(|e| fallo("TinyASR", e))?;
    let faltan = faltan(raiz, par);
    let total = faltan.iter().map(|f| f.bytes).sum::<u64>().max(1) as f32;
    let mut hecho = 0u64;
    for f in &faltan {
        let gz = dir.join(format!("{}.gz", f.nombre));
        let mut ultimo = Ok(());
        for url in f.sitios() {
            let mut leidos = |n: u64, _: Option<u64>| {
                avance(((hecho + n.min(f.bytes)) as f32 / total).min(0.99));
            };
            ultimo = baja(&url, &gz, &mut leidos, cancelado).and_then(|()| abrir(&gz, &dir, f));
            let _ = std::fs::remove_file(&gz);
            match &ultimo {
                Ok(()) | Err(ErrorVoz::Cancelada) => break,
                Err(e) => tracing::warn!(error = %e, %url, "TinyASR: de aqui no se pudo bajar"),
            }
        }
        ultimo?;
        hecho += f.bytes;
        if cancelado.load(Ordering::Relaxed) {
            return Err(ErrorVoz::Cancelada);
        }
    }
    // Los de una revision anterior ya no sirven.
    for x in std::fs::read_dir(raiz_de(raiz))
        .into_iter()
        .flatten()
        .flatten()
    {
        if x.path() != dir {
            let _ = std::fs::remove_dir_all(x.path());
        }
    }
    avance(1.0);
    Ok(())
}

/// Comprueba el `.gz` y lo deja abierto en su sitio (entero o nada).
fn abrir(gz: &Path, dir: &Path, f: &Fichero) -> Result<(), ErrorVoz> {
    let mal = |e: std::io::Error| fallo(f.nombre, e);
    if crate::qwen3::sha256_de(gz).map_err(mal)? != f.sha256 {
        return Err(fallo(f.nombre, "el sha256 no cuadra"));
    }
    let parte = dir.join(format!("{}.parte", f.nombre));
    let hecho = (|| {
        let mut entrada =
            flate2::read::GzDecoder::new(std::fs::File::open(gz)?).take(f.abierto + 1);
        let n = std::io::copy(&mut entrada, &mut std::fs::File::create(&parte)?)?;
        if n != f.abierto {
            return Err(std::io::Error::other(format!("abierto ocupa {n}")));
        }
        let destino = dir.join(f.nombre);
        let _ = std::fs::remove_file(&destino);
        std::fs::rename(&parte, &destino)
    })();
    let _ = std::fs::remove_file(&parte);
    hecho.map_err(mal)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::llamada::dos_idiomas::par;

    #[test]
    fn el_plan_de_cada_par() {
        // Uno que sabe los dos: un modelo, y la oreja para saber cual se habla.
        let p = plan(&par(true, "es-PE", "en")).unwrap();
        assert_eq!(p.modelos[0], p.modelos[1]);
        let n: Vec<&str> = p.ficheros().iter().map(|f| f.nombre).collect();
        assert_eq!(n, ["silero_vad.onnx", "tinylid.bin", "en-es-it-pt.tzf"]);
        // De dos modelos.
        let p = plan(&par(true, "es", "fr")).unwrap();
        assert_eq!(p.ficheros().len(), 4);
        // Uno solo, sin oreja; y si no sabe el segundo, solo el primero.
        assert_eq!(plan(&par(false, "ja", "")).unwrap().ficheros().len(), 2);
        assert!(!plan(&par(true, "es", "eu")).unwrap().par.dos());
        assert!(plan(&par(false, "eu", "")).is_none());
        // El del uzbeko tambien sabe ingles, pero no es el del ingles.
        assert_eq!(modelo_de("en").unwrap().fichero.nombre, "en-es-it-pt.tzf");
    }

    #[test]
    fn los_catorce_idiomas_de_la_app() {
        for i in [
            "ar", "de", "en", "es", "fr", "hi", "id", "it", "ja", "ko", "pt", "ru", "tr", "zh",
        ] {
            assert!(modelo_de(i).is_some(), "{i}");
        }
        for f in MODELOS.iter().map(|m| m.fichero).chain([VOZ, OREJA]) {
            assert!(f.sha256.len() == 64 && f.bytes < f.abierto, "{f:?}");
        }
    }

    #[test]
    fn traducir_no_es_de_tinyasr() {
        assert!(par_de(&Idiomas::con("en", "es", ModoDeIdiomas::TodoEnUno)).is_none());
        let p = par_de(&Idiomas::con("es", "en", ModoDeIdiomas::CadaUno)).unwrap();
        assert_eq!(p.todos(), ["es", "en"]);
        assert!(!par_de(&Idiomas::uno("es-ES")).unwrap().dos());
    }

    #[test]
    fn lo_que_llega_mal_no_se_queda_y_se_prueba_el_segundo_sitio() {
        let raiz = std::env::temp_dir().join(format!("pindesk-tinyasr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let es = par(false, "es", "");
        let mut pedidos = Vec::new();
        let r = bajar_con(
            &raiz,
            &es,
            &mut |_| {},
            &AtomicBool::new(false),
            |url, a, _, _| {
                pedidos.push(url.to_string());
                std::fs::write(a, b"no es").unwrap();
                Ok(())
            },
        );
        assert!(matches!(r, Err(ErrorVoz::Descarga { .. })));
        assert!(pedidos.len() == 2 && pedidos[1].contains("huggingface"));
        assert!(std::fs::read_dir(carpeta(&raiz)).unwrap().next().is_none());
        // Cancelada no prueba en el otro.
        let mut veces = 0;
        let r = bajar_con(
            &raiz,
            &es,
            &mut |_| {},
            &AtomicBool::new(false),
            |_, _, _, _| {
                veces += 1;
                Err(ErrorVoz::Cancelada)
            },
        );
        assert!(matches!(r, Err(ErrorVoz::Cancelada)) && veces == 1);
        assert!(!listo(&raiz, &es) && falta_bajar(&raiz, &es) > 30_000_000);
        borrar(&raiz).unwrap();
        borrar(&raiz).unwrap();
        assert!(!algo_bajado(&raiz));
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
