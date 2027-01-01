//! **La voz de PinDesk: Pokka Mini** (version 99 del iPad, 1-ene-2027, el
//! dueno: «implementa este al igual que el iPad»). Texto a voz en este equipo,
//! sin internet tras bajar el modelo (~157 MB), en Rust y en los nucleos del
//! procesador: `librerias/voz-pokka` (Apache-2.0, la misma carpeta que en el
//! iPad y en Android).
//!
//! Aqui, lo de PinDesk alrededor (`habla.rs` del iPad, sin `uniffi`): que se
//! baja y que sea de verdad ([`bajar`]), el modelo abierto una vez para toda
//! la app y soltado al rato ([`decir`]), las voces que trae y las copiadas
//! ([`Quien`], [`copiar`]) y con cuantos nucleos va mejor ([`afinar`]).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use voz_pokka::{ANCHO, Habla};
pub use voz_pokka::{HERCIOS, Palabra};

use crate::ErrorVoz;

/// La version del modelo, fija: si lo cambian, no nos cambia a nosotros.
const REVISION: &str = "1d01f1defb43f71f35869675f0dd00be3a366ed1";

struct Fichero {
    nombre: &'static str,
    bytes: u64,
    sha256: &'static str,
}

const fn f(nombre: &'static str, bytes: u64, sha256: &'static str) -> Fichero {
    Fichero {
        nombre,
        bytes,
        sha256,
    }
}

const FICHEROS: &[Fichero] = &[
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

fn raiz_de(raiz: &Path) -> PathBuf {
    raiz.join("pokka")
}

/// `<datos>/pokka/<revision>/`.
pub fn carpeta(raiz: &Path) -> PathBuf {
    raiz_de(raiz).join(&REVISION[..12])
}

fn faltan(raiz: &Path) -> impl Iterator<Item = &'static Fichero> {
    let dir = carpeta(raiz);
    FICHEROS
        .iter()
        .filter(move |f| !std::fs::metadata(dir.join(f.nombre)).is_ok_and(|m| m.len() == f.bytes))
}

/// Si esta todo para hablar.
pub fn listo(raiz: &Path) -> bool {
    faltan(raiz).next().is_none()
}

/// Lo que falta por bajar, en bytes.
pub fn falta_bajar(raiz: &Path) -> u64 {
    faltan(raiz).map(|f| f.bytes).sum()
}

/// Si hay algo bajado (aunque sea a medias): para ofrecer «Borrar».
pub fn algo_bajado(raiz: &Path) -> bool {
    std::fs::read_dir(raiz_de(raiz)).is_ok_and(|mut d| d.next().is_some())
}

/// Borra el modelo (las voces copiadas se quedan).
pub fn borrar(raiz: &Path) -> std::io::Result<()> {
    *motor() = None;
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

/// **Baja lo que falte.** Lo que no cuadra con su tamano y su sha256 no
/// entra.
#[cfg(windows)]
pub fn bajar(
    raiz: &Path,
    avance: &mut dyn FnMut(f32),
    cancelado: &AtomicBool,
) -> Result<(), ErrorVoz> {
    bajar_con(raiz, avance, cancelado, |url, a, leidos, c| {
        crate::whisper::bajar::bajar(url, a, leidos, c).map(|_| ())
    })
}

/// Lo mismo con quien baja aparte, para probarlo sin red.
#[cfg_attr(not(windows), allow(dead_code))]
fn bajar_con(
    raiz: &Path,
    avance: &mut dyn FnMut(f32),
    cancelado: &AtomicBool,
    mut baja: impl FnMut(&str, &Path, Leidos<'_>, &AtomicBool) -> Result<(), ErrorVoz>,
) -> Result<(), ErrorVoz> {
    let dir = carpeta(raiz);
    std::fs::create_dir_all(dir.join("assets")).map_err(|e| fallo("Pokka", e))?;
    let faltan: Vec<_> = faltan(raiz).collect();
    let total = faltan.iter().map(|f| f.bytes).sum::<u64>().max(1) as f32;
    let mut hecho = 0u64;
    for f in &faltan {
        let parte = dir.join(format!("{}.parte", f.nombre));
        let url = format!(
            "https://huggingface.co/bgub/pokka/resolve/{REVISION}/pokka-mini-q8/{}",
            f.nombre
        );
        let mut leidos = |n: u64, _: Option<u64>| {
            avance(((hecho + n.min(f.bytes)) as f32 / total).min(0.99));
        };
        let r = baja(&url, &parte, &mut leidos, cancelado).and_then(|()| {
            let mal = |e: std::io::Error| fallo(f.nombre, e);
            if std::fs::metadata(&parte).map_err(mal)?.len() != f.bytes
                || crate::qwen3::sha256_de(&parte).map_err(mal)? != f.sha256
            {
                return Err(fallo(f.nombre, "lo bajado no es el fichero de verdad"));
            }
            let destino = dir.join(f.nombre);
            let _ = std::fs::remove_file(&destino);
            std::fs::rename(&parte, &destino).map_err(mal)
        });
        let _ = std::fs::remove_file(&parte);
        r?;
        hecho += f.bytes;
        if cancelado.load(Ordering::Relaxed) {
            return Err(ErrorVoz::Cancelada);
        }
    }
    avance(1.0);
    Ok(())
}

// ------------------------------------------------------------------ las voces

/// **Con que voz se habla**: una de las que trae, de mujer o de hombre, o una
/// copiada de una grabacion (su id).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Quien {
    #[default]
    Mujer,
    Hombre,
    Copiada(String),
}

impl Quien {
    /// Lo guardado (`[voz] habla_voz`): vacio, mujer.
    pub fn de(guardada: &str) -> Quien {
        match guardada.trim() {
            "" | "mujer" => Quien::Mujer,
            "hombre" => Quien::Hombre,
            id => Quien::Copiada(id.to_string()),
        }
    }

    pub fn guardar(&self) -> String {
        match self {
            Quien::Mujer => String::new(),
            Quien::Hombre => "hombre".into(),
            Quien::Copiada(id) => id.clone(),
        }
    }
}

/// «es-PE» → «es», si Pokka lo habla.
pub fn idioma_de(idioma: &str) -> Option<&'static str> {
    let c = crate::llamada::dos_idiomas::codigo(idioma);
    voz_pokka::VOCES.iter().map(|v| v.1).find(|i| *i == c)
}

/// El ingles, con acento del Reino Unido (Android 0.296); si no, de Estados
/// Unidos.
static BRITANICO: AtomicBool = AtomicBool::new(false);

/// Con que acento se habla en ingles.
pub fn fijar_acento_britanico(si: bool) {
    BRITANICO.store(si, Ordering::Relaxed);
}

/// La voz que trae para ese idioma: la pedida o, si no la hay, la otra.
fn la_que_trae(idioma: &str, mujer: bool, britanico: bool) -> Option<&'static str> {
    let del = || voz_pokka::VOCES.iter().filter(|v| v.1 == idioma);
    del()
        .find(|v| v.2 == mujer && v.0.contains("-gb") == (britanico && idioma == "en"))
        .or_else(|| del().find(|v| v.2 == mujer))
        .or_else(|| del().next())
        .map(|v| v.0)
}

/// Una voz copiada.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Copiada {
    pub id: String,
    pub nombre: String,
}

fn carpeta_de_copiadas(raiz: &Path) -> PathBuf {
    raiz.join("voces-copiadas")
}

/// Las voces copiadas, en orden.
pub fn copiadas(raiz: &Path) -> Vec<Copiada> {
    std::fs::read(carpeta_de_copiadas(raiz).join("voces.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn guardar_copiadas(raiz: &Path, v: &[Copiada]) -> std::io::Result<()> {
    let dir = carpeta_de_copiadas(raiz);
    std::fs::create_dir_all(&dir)?;
    let parte = dir.join("voces.json.parte");
    std::fs::write(&parte, serde_json::to_vec(v)?)?;
    std::fs::rename(parte, dir.join("voces.json"))
}

/// Cambia el nombre de una voz copiada.
pub fn renombrar_copiada(raiz: &Path, id: &str, nombre: &str) -> std::io::Result<()> {
    let mut v = copiadas(raiz);
    for c in v.iter_mut().filter(|c| c.id == id) {
        c.nombre = nombre.trim().to_string();
    }
    guardar_copiadas(raiz, &v)
}

/// Quita una voz copiada.
pub fn quitar_copiada(raiz: &Path, id: &str) -> std::io::Result<()> {
    let mut v = copiadas(raiz);
    v.retain(|c| c.id != id);
    guardar_copiadas(raiz, &v)?;
    let _ = std::fs::remove_file(carpeta_de_copiadas(raiz).join(format!("{id}.voz")));
    Ok(())
}

/// La huella de una voz: los numeros con que habla.
fn huella(raiz: &Path, quien: &Quien, idioma: &str) -> Result<Vec<f32>, String> {
    if let Quien::Copiada(id) = quien
        && copiadas(raiz).iter().any(|c| c.id == *id)
        && let Ok(b) = std::fs::read(carpeta_de_copiadas(raiz).join(format!("{id}.voz")))
    {
        let v: Vec<f32> = b
            .chunks_exact(4)
            .map(|x| f32::from_le_bytes([x[0], x[1], x[2], x[3]]))
            .collect();
        if !v.is_empty() && v.len() % ANCHO == 0 && v.iter().all(|x| x.is_finite()) {
            return Ok(v);
        }
    }
    // Una copiada que ya no esta: la de siempre.
    let nombre = la_que_trae(
        idioma,
        *quien != Quien::Hombre,
        BRITANICO.load(Ordering::Relaxed),
    )
    .ok_or("no habla ese idioma")?;
    voz_pokka::voz(nombre)
}

// ------------------------------------------------------------------- el motor

/// Lo que dura abierto sin hablar (ocupa unos 250 MB).
const OCIO: Duration = Duration::from_secs(120);

struct Abierto {
    habla: Habla,
    carpeta: PathBuf,
    usado: Instant,
}

static MOTOR: Mutex<Option<Abierto>> = Mutex::new(None);
static VIGILADO: AtomicBool = AtomicBool::new(false);

fn motor() -> MutexGuard<'static, Option<Abierto>> {
    MOTOR.lock().unwrap_or_else(|e| e.into_inner())
}

/// Con el modelo abierto (lo abre si hace falta). Uno cada vez en toda la
/// app.
fn con_motor<T>(raiz: &Path, hacer: impl FnOnce(&Habla) -> Result<T, String>) -> Result<T, String> {
    let dir = carpeta(raiz);
    let mut m = motor();
    if m.as_ref().is_none_or(|a| a.carpeta != dir) {
        if !listo(raiz) {
            return Err("falta bajar la voz".into());
        }
        let habla = Habla::abrir(&dir.to_string_lossy())?;
        if let Some(a) = afinado(raiz) {
            voz_pokka::nucleos(a.nucleos);
        }
        *m = Some(Abierto {
            habla,
            carpeta: dir,
            usado: Instant::now(),
        });
        vigilar();
    }
    let Some(a) = m.as_mut() else {
        return Err("sin motor".into());
    };
    let r = hacer(&a.habla);
    a.usado = Instant::now();
    r
}

/// Suelta el modelo cuando lleva [`OCIO`] sin usarse.
fn vigilar() {
    if VIGILADO.swap(true, Ordering::SeqCst) {
        return;
    }
    let lanzado = std::thread::Builder::new()
        .name("pokka-soltar".into())
        .spawn(|| {
            loop {
                std::thread::sleep(OCIO / 4);
                let mut m = motor();
                if m.as_ref().is_none_or(|a| a.usado.elapsed() >= OCIO) {
                    *m = None;
                    VIGILADO.store(false, Ordering::SeqCst);
                    return;
                }
            }
        });
    if lanzado.is_err() {
        VIGILADO.store(false, Ordering::SeqCst);
    }
}

/// Lo dicho: el audio (24 kHz, 16 bits, un canal) y cada palabra con su
/// muestra y su sitio en el texto (en bytes).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dicho {
    pub pcm: Vec<i16>,
    pub palabras: Vec<Palabra>,
}

/// **Dice `texto`.** Bloquea: en su propio hilo. `sigue`: `false` lo corta en
/// el siguiente trozo (sale lo que hubiera).
pub fn decir(
    raiz: &Path,
    texto: &str,
    idioma: &str,
    quien: &Quien,
    sigue: &dyn Fn() -> bool,
) -> Result<Dicho, String> {
    let idioma = idioma_de(idioma).ok_or("no habla ese idioma")?;
    let voz = huella(raiz, quien, idioma)?;
    let mut d = Dicho::default();
    con_motor(raiz, |h| {
        h.decir(texto, idioma, &voz, |pcm, palabras| {
            d.pcm
                .extend(pcm.iter().map(|x| (x.clamp(-1.0, 1.0) * 32_767.0) as i16));
            d.palabras.extend(palabras);
            sigue()
        })
    })?;
    Ok(d)
}

/// La palabra que suena a los `ms` de un [`Dicho`]: su sitio en el texto.
pub fn palabra_en(palabras: &[Palabra], ms: i64) -> Option<std::ops::Range<usize>> {
    let m = (ms.max(0) as u128 * HERCIOS as u128 / 1_000) as usize;
    let k = palabras.partition_point(|p| p.muestra <= m);
    palabras.get(k.checked_sub(1)?).map(|p| p.ini..p.fin)
}

/// **Copia una voz** de una grabacion (24 kHz, un canal): de 5 a 10 segundos
/// de una persona hablando. Se guarda solo su huella (unos kB), en este
/// equipo. Devuelve su id.
pub fn copiar(raiz: &Path, pcm: &[i16], nombre: &str) -> Result<String, String> {
    let x: Vec<f32> = pcm.iter().map(|m| f32::from(*m) / 32_768.0).collect();
    let v = con_motor(raiz, |h| h.copiar(&x))?;
    let cuando = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis());
    let id = format!("copiada-{cuando}");
    let mal = |e: std::io::Error| e.to_string();
    let dir = carpeta_de_copiadas(raiz);
    std::fs::create_dir_all(&dir).map_err(mal)?;
    let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    std::fs::write(dir.join(format!("{id}.voz")), b).map_err(mal)?;
    let mut todas = copiadas(raiz);
    todas.push(Copiada {
        id: id.clone(),
        nombre: nombre.trim().to_string(),
    });
    guardar_copiadas(raiz, &todas).map_err(mal)?;
    Ok(id)
}

// ---------------------------------------------------------------- lo que corre

/// Con cuantos nucleos va mejor este equipo y cuantas veces mas deprisa que
/// el habla.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Afinado {
    pub nucleos: usize,
    pub veces: f64,
}

/// Por debajo, la voz se entrecortaria: de fabrica habla la de Windows.
pub const VECES_MINIMAS: f64 = 1.3;

/// Lo que se midio aqui, si se midio.
pub fn afinado(raiz: &Path) -> Option<Afinado> {
    let b = std::fs::read(carpeta(raiz).join("afinado.json")).ok()?;
    serde_json::from_slice(&b).ok()
}

/// **Mide este equipo** (unos segundos): una vez, tras bajar el modelo.
pub fn afinar(raiz: &Path) -> Result<Afinado, String> {
    let voz = voz_pokka::voz("es")?;
    let (nucleos, veces) = con_motor(raiz, |h| h.afinar("es", &voz))?;
    let a = Afinado { nucleos, veces };
    let b = serde_json::to_vec(&a).map_err(|e| e.to_string())?;
    std::fs::write(carpeta(raiz).join("afinado.json"), b).map_err(|e| e.to_string())?;
    Ok(a)
}

/// Si va de sobra en este equipo (sin medir aun, si).
pub fn corre_bastante(raiz: &Path) -> bool {
    afinado(raiz).is_none_or(|a| a.veces >= VECES_MINIMAS)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn temporal(nombre: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pindesk-pokka-{nombre}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn el_ingles_tiene_dos_acentos_y_lo_demas_no_cambia() {
        assert_eq!(la_que_trae("en", true, false), Some("en-us-f"));
        assert_eq!(la_que_trae("en", false, true), Some("en-gb-m"));
        assert_eq!(la_que_trae("es", false, true), Some("es-m"));
        // Donde hay una sola, esa.
        assert_eq!(la_que_trae("fr", false, true), Some("fr"));
    }

    #[test]
    fn una_copiada_cambia_de_nombre() {
        let r = std::env::temp_dir().join(format!("pokka-nombre-{}", std::process::id()));
        let c = |n: &str| Copiada {
            id: "a".into(),
            nombre: n.into(),
        };
        guardar_copiadas(&r, &[c("Mi voz")]).unwrap();
        renombrar_copiada(&r, "a", " Ana ").unwrap();
        assert_eq!(copiadas(&r), [c("Ana")]);
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn lo_que_no_cuadra_no_entra_y_nada_queda_a_medias() {
        let r = temporal("bajar");
        assert!(!listo(&r) && !algo_bajado(&r));
        assert_eq!(falta_bajar(&r).div_ceil(1_000_000), 157);
        let no = AtomicBool::new(false);
        let e = bajar_con(&r, &mut |_| {}, &no, |url, a, _, _| {
            assert!(url.contains(REVISION) && url.ends_with("config.json"));
            std::fs::write(a, b"no soy yo").unwrap();
            Ok(())
        });
        assert!(e.is_err() && !listo(&r));
        assert!(!carpeta(&r).join("config.json.parte").exists());
        assert!(decir(&r, "Hola", "es", &Quien::Mujer, &|| true).is_err());
        borrar(&r).unwrap();
        assert!(!algo_bajado(&r));
    }

    #[test]
    fn cada_idioma_tiene_su_voz_y_lo_guardado_va_y_vuelve() {
        assert_eq!(idioma_de("es-PE"), Some("es"));
        assert_eq!(idioma_de("ja"), None);
        assert_eq!(la_que_trae("es", true, false), Some("es"));
        assert_eq!(la_que_trae("es", false, false), Some("es-m"));
        // Del portugues solo hay de hombre, y del frances de mujer.
        assert_eq!(la_que_trae("pt", true, false), Some("pt"));
        assert_eq!(la_que_trae("fr", false, false), Some("fr"));
        for q in [Quien::Mujer, Quien::Hombre, Quien::Copiada("x1".into())] {
            assert_eq!(Quien::de(&q.guardar()), q);
        }
    }

    #[test]
    fn la_palabra_que_suena() {
        let p = |muestra, ini, fin| Palabra { muestra, ini, fin };
        let v = [p(0, 0, 4), p(12_000, 5, 9)];
        assert_eq!(palabra_en(&v, 100), Some(0..4));
        assert_eq!(palabra_en(&v, 500), Some(5..9));
        assert_eq!(palabra_en(&[p(2_400, 0, 4)], 50), None);
    }

    /// Con `POKKA_PRUEBA=<carpeta del modelo>`: habla, se corta, copia una voz
    /// y se mide de verdad.
    #[test]
    #[ignore = "pide el modelo de Pokka"]
    fn habla_de_verdad() {
        let de = PathBuf::from(std::env::var("POKKA_PRUEBA").expect("POKKA_PRUEBA"));
        let r = temporal("verdad");
        std::fs::create_dir_all(carpeta(&r).join("assets")).unwrap();
        for f in FICHEROS {
            std::fs::copy(de.join(f.nombre), carpeta(&r).join(f.nombre)).unwrap();
        }
        assert!(listo(&r));
        let t =
            "La viga del eje B mide 4.25 m y lleva f'c = 210 kg/cm². Mañana a las 9:30 te llamo.";
        let i = Instant::now();
        let d = decir(&r, t, "es-PE", &Quien::Mujer, &|| true).unwrap();
        let s = d.pcm.len() as f64 / HERCIOS as f64;
        eprintln!("{s:.1} s de voz en {:?}", i.elapsed());
        assert!(s > 5.0 && s < 20.0);
        assert_eq!(&t[d.palabras[1].ini..d.palabras[1].fin], "viga");
        // Cortada a medias.
        let corta = decir(&r, t, "es", &Quien::Hombre, &|| false).unwrap();
        assert!(corta.pcm.len() < d.pcm.len() / 2);
        let id = copiar(&r, &d.pcm, " La mía ").unwrap();
        assert_eq!(copiadas(&r)[0].nombre, "La mía");
        let c = decir(&r, "Hola.", "en", &Quien::Copiada(id.clone()), &|| true).unwrap();
        assert!(c.pcm.len() > 4_000);
        quitar_copiada(&r, &id).unwrap();
        assert!(copiadas(&r).is_empty());
        assert!(copiar(&r, &[0; 24_000], "nada").is_err());
        let a = afinar(&r).unwrap();
        eprintln!("{a:?}");
        assert!(a.nucleos >= 1 && afinado(&r) == Some(a));
        let _ = borrar(&r);
        let _ = std::fs::remove_dir_all(&r);
    }
}
