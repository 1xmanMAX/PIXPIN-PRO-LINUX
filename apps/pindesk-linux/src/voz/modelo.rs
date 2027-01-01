//! **Lo que se baja para la voz** (manual de la voz, 1-ene-2027, §3): Pokka
//! Mini (≈157 MB) para leer y TinyASR (≈38 MB, el de español) para dictar.
//!
//! - Cada fichero con su tamaño y su sha256, de una **revisión fija**: lo que
//!   no cuadra no entra (Hugging Face, cuando limita, manda una página en su
//!   lugar). Se escribe a un `.parte` y se renombra.
//! - Se guarda fuera de los datos de PinDesk, que se sincronizan:
//!   `$XDG_DATA_HOME/pindesk-modelos` (o `~/.local/share/pindesk-modelos`).
//! - Se baja con `curl`, que tienen todos los escritorios; el avance, por lo
//!   que ya ocupa el `.parte`.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

/// La revisión de Pokka Mini en Hugging Face (la del iPad).
pub const REVISION: &str = "1d01f1defb43f71f35869675f0dd00be3a366ed1";

/// Un fichero de Pokka: su nombre (con carpeta), lo que pesa y su sha256.
pub struct Fichero {
    pub nombre: &'static str,
    pub bytes: u64,
    pub sha: &'static str,
}

const fn f(nombre: &'static str, bytes: u64, sha: &'static str) -> Fichero {
    Fichero { nombre, bytes, sha }
}

/// Los de Pokka Mini (`habla.rs` del iPad, `FICHEROS`).
pub const POKKA: &[Fichero] = &[
    f(
        "config.json",
        1_687,
        "315296e750449ce832c087687698a7d61ffd7b29407d9e45d9b91c1812931cdf",
    ),
    f(
        "tokenizer-v5.json",
        961_201,
        "631b948cc618319785a833f1d210b2d4c4278e7a2690cc0d559578e771036b46",
    ),
    f(
        "assets/en_us.json.gz",
        1_347_651,
        "321b89f9cb51f374bee52c06d29a12af8bace6319266568d37c61185163f99b0",
    ),
    f(
        "assets/en_pos.bin.gz",
        1_217_674,
        "bc01b62dbef62ebc5620f0b43671598dd4b2543bba663fc7e4ff4c46a21f5327",
    ),
    f(
        "assets/fr_ipa.json.gz",
        1_087_353,
        "48d90776a0cbcf27e947a4a48f24c73117ae3a2aba37d53ea1568740a9e3dae9",
    ),
    f(
        "model.safetensors",
        151_480_484,
        "67bc4bab4f51d418e4252bb4cdacfe4f68e52df6de38977519cc12731d7d869c",
    ),
];

/// De dónde se baja un fichero de Pokka.
pub fn sitio(f: &Fichero) -> String {
    format!(
        "https://huggingface.co/bgub/pokka/resolve/{REVISION}/pokka-mini-q8/{}",
        f.nombre
    )
}

/// **La carpeta de los modelos**, fuera de lo que se sincroniza.
pub fn base() -> PathBuf {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir)
        .join("pindesk-modelos")
}

/// `<base>/pokka/<revisión>/`.
pub fn carpeta_pokka(base: &Path) -> PathBuf {
    base.join("pokka").join(&REVISION[..12])
}

/// Los de Pokka que faltan (o no pesan lo que deben) en `dir`.
pub fn faltan_pokka(dir: &Path) -> Vec<&'static Fichero> {
    POKKA
        .iter()
        .filter(|f| !std::fs::metadata(dir.join(f.nombre)).is_ok_and(|m| m.len() == f.bytes))
        .collect()
}

/// El par de TinyASR de la app: el español (el de la app), que trae también
/// inglés, italiano y portugués.
pub fn par_dictado() -> pindesk_voz::llamada::dos_idiomas::Par {
    pindesk_voz::llamada::dos_idiomas::Par::uno("es")
}

/// Los de TinyASR que faltan para dictar.
pub fn faltan_dictado(base: &Path) -> Vec<pindesk_voz::tinyasr::catalogo::Fichero> {
    let dir = pindesk_voz::tinyasr::carpeta(base);
    pindesk_voz::tinyasr::plan(&par_dictado())
        .map(|p| p.ficheros())
        .unwrap_or_default()
        .into_iter()
        .filter(|f| !std::fs::metadata(dir.join(f.nombre)).is_ok_and(|m| m.len() == f.abierto))
        .collect()
}

/// **Lo que falta por bajar** de los dos, en bytes: lo que se dice al
/// preguntar.
pub fn falta_bajar(base: &Path) -> u64 {
    faltan_pokka(&carpeta_pokka(base))
        .iter()
        .map(|f| f.bytes)
        .sum::<u64>()
        + faltan_dictado(base).iter().map(|f| f.bytes).sum::<u64>()
}

/// «157 MB».
pub fn megas(b: u64) -> String {
    format!("{} MB", (b as f64 / 1e6).round() as u64)
}

/// El sha256 de un fichero, en hexadecimal.
pub fn sha256_de(ruta: &Path) -> std::io::Result<String> {
    let mut de = std::fs::File::open(ruta)?;
    let (mut sha, mut b) = (Sha256::new(), vec![0u8; 1 << 20]);
    loop {
        let k = de.read(&mut b)?;
        if k == 0 {
            break;
        }
        sha.update(&b[..k]);
    }
    Ok(sha.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// **Baja `url` a `a`** con `curl`, contando lo bajado en `avance`. Para
/// al momento si se cancela.
pub fn bajar_a(
    url: &str,
    a: &Path,
    avance: &mut dyn FnMut(u64),
    cancelado: &AtomicBool,
) -> Result<(), String> {
    if let Some(d) = a.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_file(a);
    let mut hijo = Command::new("curl")
        .args(["-fsSL", "--retry", "3", "--connect-timeout", "20", "-o"])
        .arg(a)
        .arg(url)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "Falta «curl» para bajar la voz (sudo apt install curl).".to_string())?;
    loop {
        if cancelado.load(Ordering::Relaxed) {
            let _ = hijo.kill();
            let _ = hijo.wait();
            let _ = std::fs::remove_file(a);
            return Err("cancelado".into());
        }
        if let Some(st) = hijo.try_wait().map_err(|e| e.to_string())? {
            if st.success() {
                return Ok(());
            }
            let mut e = String::new();
            if let Some(mut s) = hijo.stderr.take() {
                let _ = s.read_to_string(&mut e);
            }
            let _ = std::fs::remove_file(a);
            return Err(format!("no se pudo bajar: {}", e.trim()));
        }
        avance(std::fs::metadata(a).map(|m| m.len()).unwrap_or(0));
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// **Comprueba lo bajado** (`parte`) y lo pone en `destino`: si no pesa lo
/// que debe o su sha256 no cuadra, no entra.
pub fn guardar(parte: &Path, destino: &Path, bytes: u64, sha: &str) -> Result<(), String> {
    let n = std::fs::metadata(parte).map(|m| m.len()).unwrap_or(0);
    let bueno = n == bytes && sha256_de(parte).is_ok_and(|s| s == sha);
    if !bueno {
        let _ = std::fs::remove_file(parte);
        return Err(format!(
            "{}: lo bajado no es el fichero de verdad (se vuelve a intentar luego)",
            destino.file_name().unwrap_or_default().to_string_lossy()
        ));
    }
    std::fs::rename(parte, destino).map_err(|e| e.to_string())
}

/// **Baja lo que falte de los dos**: el avance va de 0 a 1 sobre todo lo
/// que faltaba.
pub fn bajar_todo(
    base: &Path,
    avance: &mut dyn FnMut(f32),
    cancelado: &AtomicBool,
) -> Result<(), String> {
    let total = falta_bajar(base).max(1) as f32;
    let mut hecho = 0u64;
    let dir = carpeta_pokka(base);
    for f in faltan_pokka(&dir) {
        let destino = dir.join(f.nombre);
        let parte = destino.with_extension("parte");
        bajar_a(
            &sitio(f),
            &parte,
            &mut |n| avance(((hecho + n.min(f.bytes)) as f32 / total).min(0.99)),
            cancelado,
        )?;
        guardar(&parte, &destino, f.bytes, f.sha)?;
        hecho += f.bytes;
    }
    // Los de otra revisión ya no sirven.
    for x in std::fs::read_dir(base.join("pokka"))
        .into_iter()
        .flatten()
        .flatten()
    {
        if x.path() != dir {
            let _ = std::fs::remove_dir_all(x.path());
        }
    }
    let dir = pindesk_voz::tinyasr::carpeta(base);
    for f in faltan_dictado(base) {
        let gz = dir.join(format!("{}.gz", f.nombre));
        let mut ultimo = Err("sin sitio".to_string());
        for url in f.sitios() {
            ultimo = bajar_a(
                &url,
                &gz,
                &mut |n| avance(((hecho + n.min(f.bytes)) as f32 / total).min(0.99)),
                cancelado,
            )
            .and_then(|()| abrir_gz(&gz, &dir, &f));
            let _ = std::fs::remove_file(&gz);
            if ultimo.is_ok() || cancelado.load(Ordering::Relaxed) {
                break;
            }
        }
        ultimo?;
        hecho += f.bytes;
    }
    avance(1.0);
    Ok(())
}

/// Comprueba el `.gz` de TinyASR y lo deja abierto en su sitio (entero o
/// nada), como `pindesk_voz::tinyasr::abrir`.
fn abrir_gz(
    gz: &Path,
    dir: &Path,
    f: &pindesk_voz::tinyasr::catalogo::Fichero,
) -> Result<(), String> {
    if sha256_de(gz).map_err(|e| e.to_string())? != f.sha256 {
        return Err(format!("{}: el sha256 no cuadra", f.nombre));
    }
    let parte = dir.join(format!("{}.parte", f.nombre));
    let hecho = (|| {
        let mut entrada =
            flate2::read::GzDecoder::new(std::fs::File::open(gz)?).take(f.abierto + 1);
        let n = std::io::copy(&mut entrada, &mut std::fs::File::create(&parte)?)?;
        if n != f.abierto {
            return Err(std::io::Error::other(format!("abierto ocupa {n}")));
        }
        std::fs::rename(&parte, dir.join(f.nombre))
    })();
    let _ = std::fs::remove_file(&parte);
    hecho.map_err(|e| format!("{}: {e}", f.nombre))
}

/// Lo que ocupa lo bajado (para Ajustes).
pub fn ocupa(base: &Path) -> u64 {
    fn en(d: &Path) -> u64 {
        std::fs::read_dir(d)
            .into_iter()
            .flatten()
            .flatten()
            .map(|x| match x.file_type() {
                Ok(t) if t.is_dir() => en(&x.path()),
                _ => x.metadata().map(|m| m.len()).unwrap_or(0),
            })
            .sum()
    }
    en(&base.join("pokka")) + en(&base.join("tinyasr"))
}

/// Borra la voz de PinDesk (las copiadas se quedan).
pub fn borrar_pokka(base: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(base.join("pokka")) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_no_cuadra_no_entra() {
        let d = std::env::temp_dir().join(format!("pindesk-modelo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(faltan_pokka(&carpeta_pokka(&d)).len(), POKKA.len());
        // Lo que manda Hugging Face cuando limita no es el fichero.
        let parte = d.join("config.parte");
        std::fs::write(&parte, b"We had to rate limit your IP").unwrap();
        assert!(guardar(&parte, &d.join("config.json"), 1_687, POKKA[0].sha).is_err());
        assert!(!parte.exists() && !d.join("config.json").exists());
        // Lo que si cuadra entra.
        std::fs::write(&parte, b"hola").unwrap();
        let sha = sha256_de(&parte).unwrap();
        guardar(&parte, &d.join("hola"), 4, &sha).unwrap();
        assert_eq!(std::fs::read(d.join("hola")).unwrap(), b"hola");
        // Lo que falta, de los dos: algo menos de 200 MB.
        let total = falta_bajar(&d);
        assert!(total > 150_000_000 && total < 200_000_000, "{total}");
        assert_eq!(megas(157_000_000), "157 MB");
        assert!(sitio(&POKKA[5]).contains(REVISION));
        let _ = std::fs::remove_dir_all(&d);
    }
}
