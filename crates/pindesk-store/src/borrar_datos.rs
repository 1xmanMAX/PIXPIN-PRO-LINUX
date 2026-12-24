//! **«Borrar todos mis datos»** (Android `PrivacidadYDatos`, que llama a
//! `clearApplicationUserData`): borrar las carpetas de PinDesk de este PC y
//! nada mas. En Windows no lo hace el sistema: lo hace esto, con PinDesk ya
//! cerrado (`apps/pindesk/src/borrar_mis_datos.rs`).
//!
//! Las reglas:
//!
//! - **Solo carpetas de PinDesk**, por su nombre exacto ([`carpetas`]) y solo
//!   si son carpetas de verdad: si la de datos es ella misma un enlace, no se
//!   toca nada ([`Fallo::EsEnlace`]).
//! - **Nunca se sigue un enlace** simbolico ni una union de NTFS: se quita el
//!   enlace y lo de su destino se queda. Es lo normal con un proyecto puesto
//!   en otra carpeta (`pindesk_proyecto::ubicacion`): esa carpeta es del
//!   usuario, y se le dice cual es ([`Medida::enlazadas`]).
//! - **Que no viaje como un borrado**: lo primero que se va, y de un golpe
//!   (un renombrado), es `sincro/`: la identidad de este aparato y lo
//!   acordado con los demas. Sin ello este PC es otro aparato, sin nada que
//!   decir de lo que falta. Si no se puede quitar, **no se borra nada**: con
//!   lo acordado en su sitio y los archivos borrados, la vuelta siguiente
//!   les diria a los demas que los borraran tambien.
//! - **Lo que no se puede borrar se cuenta** ([`Informe::quedan`]), sin
//!   dejar de borrar lo demas.
//!
//! La copia de antes ([`copiar`]) es un ZIP comprobado; si no sale entera,
//! quien llama no borra.

use std::fs::{self, File};
use std::io::{self, Read, Seek, Write};
use std::path::{Path, PathBuf};

use pindesk_sistema::nombre::{CARPETA_DATOS, CARPETA_DATOS_VIEJA};

/// La carpeta de la sincronizacion dentro de la de datos.
const SINCRO: &str = "sincro";
/// Como se aparta mientras se borra. Si algo se corta a medias, este nombre
/// no lo lee nadie.
const SINCRO_APARTADA: &str = "sincro.borrandose";

/// **Las carpetas de PinDesk en la temporal de Windows**, por su nombre
/// exacto: los datos de las paginas web, lo abierto, lo del asistente. Lo
/// suelto con un numero detras lo limpia Windows.
pub const TEMPORALES: [&str; 10] = [
    "PinDesk",
    "pixpin-web-datos",
    "pixpin-web-comunidad",
    "pixpin-asistente",
    "pixpin-abrir",
    "pixpin-portadas",
    "pixpin-tareas",
    "pindesk-web-pdf",
    "pindesk-figuras",
    "pindesk-agente-imagenes",
];

/// Lo que no va en la copia: lo que se vuelve a hacer o a bajar, y la
/// sincronizacion (una copia restaurada con lo acordado de hace un mes les
/// diria a los demas aparatos cosas que ya no son). De `cache` y de `sincro`
/// si va lo que es trabajo del usuario ([`es_del_usuario`]).
const SIN_COPIAR: [&str; 10] = [
    "cache",
    ".cache",
    // Los modelos bajados.
    "whisper",
    "vosk",
    "turnos",
    "qwen3-asr",
    "indra",
    "registros",
    SINCRO,
    SINCRO_APARTADA,
];

/// Las carpetas de `cache` que no se pueden volver a hacer: lo anotado sobre
/// archivos de fuera (`guardar_de_paso`), las marcas del riel de las notas,
/// las fotos de la camara, lo que mando otra app, lo impreso sin recoger, lo
/// pegado en el lanzador, el avance de un replanteo suelto y lo que creo el
/// agente.
const CACHE_DEL_USUARIO: [&str; 8] = [
    "de-paso",
    "riel-notas",
    "camara",
    "compartido",
    "impresora",
    "lanzador-imagenes",
    "replanteo",
    "pixagent",
];

/// **Si `rel` (desde la carpeta de datos) es trabajo del usuario** aunque
/// este en una carpeta de [`SIN_COPIAR`]:
///
/// - las carpetas de [`CACHE_DEL_USUARIO`];
/// - lo anotado que cuelga de una copia de la cache, este donde este: la capa
///   de un plano o de un modelo (`cad/<clave>.anot.excalidraw`), y las marcas,
///   la tinta, los marcos y los comentarios de un documento
///   (`<doc>.pixpin-*`, `<doc>.comentarios.json`);
/// - lo que se estaba grabando, suelto en `cache` (un dictado, la voz de una
///   tarea o de una leccion);
/// - `sincro/versiones-en-curso.json`: las versiones empezadas y sin mandar.
///   Es de este PC, no de lo acordado con los demas.
pub fn es_del_usuario(rel: &Path) -> bool {
    let v: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_lowercase())
        .collect();
    match v.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [SINCRO, nombre] => nombre == "versiones-en-curso.json",
        ["cache", ref dentro @ ..] if !dentro.is_empty() => {
            CACHE_DEL_USUARIO.contains(&dentro[0])
                || dentro.iter().any(|n| n.contains(".pixpin-"))
                || dentro.last().is_some_and(|n| {
                    n.contains(".anot.")
                        || n.ends_with(".comentarios.json")
                        || n.ends_with(".replanteo.json")
                })
                || dentro.len() == 1
                    && [".m4a", ".wav", ".mp4", ".parcial", "-foto.jpg"]
                        .iter()
                        .any(|e| dentro[0].ends_with(e))
        }
        _ => false,
    }
}

/// Por que no se borra.
#[derive(Debug, thiserror::Error)]
pub enum Fallo {
    /// La carpeta de datos es un enlace o una union a otro sitio.
    #[error("{0} es un enlace")]
    EsEnlace(PathBuf),
    /// Lo de la sincronizacion no se puede apartar (algo lo tiene abierto):
    /// no se ha borrado nada.
    #[error("la sincronizacion no se puede apartar: {0}")]
    Sincro(io::Error),
}

/// **Las carpetas que se borran**, las que hay: las de datos (la de ahora y
/// la de antes de PinDesk) en `%APPDATA%` y `%LOCALAPPDATA%`, y las de la
/// temporal. La primera es la de los datos de verdad.
pub fn carpetas(appdata: &Path, local: Option<&Path>, temporal: Option<&Path>) -> Vec<PathBuf> {
    let mut v = Vec::new();
    for base in [Some(appdata), local].into_iter().flatten() {
        v.extend([CARPETA_DATOS, CARPETA_DATOS_VIEJA].map(|n| base.join(n)));
    }
    if let Some(t) = temporal {
        v.extend(TEMPORALES.map(|n| t.join(n)));
    }
    // Una base relativa o vacia acabaria borrando donde este el programa.
    v.retain(|c| c.is_absolute() && fs::symlink_metadata(c).is_ok());
    v
}

/// Si `m` es un enlace: simbolico o una union (Windows las cuenta como
/// enlaces: son puntos de analisis que llevan a otro nombre).
///
/// En Windows, ademas, cualquier carpeta con punto de analisis cuenta como
/// enlace: ante la duda no se entra.
fn es_enlace(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const DIRECTORIO: u32 = 0x10;
        const PUNTO_DE_ANALISIS: u32 = 0x400;
        let a = m.file_attributes();
        if a & PUNTO_DE_ANALISIS != 0 && a & DIRECTORIO != 0 {
            return true;
        }
    }
    m.file_type().is_symlink()
}

/// **Que ninguna sea un enlace**: se mira todo antes de borrar nada.
pub fn comprobar(carpetas: &[PathBuf]) -> Result<(), Fallo> {
    for c in carpetas {
        if fs::symlink_metadata(c).is_ok_and(|m| es_enlace(&m)) {
            return Err(Fallo::EsEnlace(c.clone()));
        }
    }
    Ok(())
}

/// Lo que se va a borrar, para decirlo antes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Medida {
    pub archivos: u64,
    pub bytes: u64,
    /// Adonde apuntan los enlaces de dentro: lo que se queda.
    pub enlazadas: Vec<PathBuf>,
}

/// Cuenta lo de `carpetas`, sin entrar en los enlaces.
pub fn medir(carpetas: &[PathBuf]) -> Medida {
    fn una(dir: &Path, m: &mut Medida) {
        let Ok(l) = fs::read_dir(dir) else {
            return;
        };
        for e in l.flatten() {
            let ruta = e.path();
            let Ok(meta) = fs::symlink_metadata(&ruta) else {
                continue;
            };
            if es_enlace(&meta) {
                if let Ok(d) = fs::read_link(&ruta) {
                    m.enlazadas
                        .push(pindesk_sistema::union::sin_prefijo_largo(&d));
                }
            } else if meta.is_dir() {
                una(&ruta, m);
            } else {
                m.archivos += 1;
                m.bytes += meta.len();
            }
        }
    }
    let mut m = Medida::default();
    for c in carpetas {
        una(c, &mut m);
    }
    m
}

/// Lo que paso al borrar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Informe {
    pub borrados: u64,
    /// Lo que no se dejo borrar (abierto por otro programa, sin permiso).
    pub quedan: Vec<PathBuf>,
}

/// **Borra `carpetas`** ([`carpetas()`]) y lo de dentro. Ver las reglas de la
/// cabecera.
pub fn borrar(carpetas: &[PathBuf]) -> Result<Informe, Fallo> {
    comprobar(carpetas)?;
    // Primero, lo que sabe de los demas aparatos, y todo a la vez.
    for c in carpetas {
        let (de, a) = (c.join(SINCRO), c.join(SINCRO_APARTADA));
        if fs::symlink_metadata(&de).is_err() {
            continue;
        }
        if fs::symlink_metadata(&a).is_ok() {
            quitar_una(&a, &mut Informe::default());
        }
        fs::rename(&de, &a).map_err(Fallo::Sincro)?;
    }
    let mut i = Informe::default();
    for c in carpetas {
        quitar_una(&c.join(SINCRO_APARTADA), &mut i);
    }
    for c in carpetas {
        quitar_una(c, &mut i);
    }
    Ok(i)
}

/// Quita `ruta`: un archivo, un enlace (solo el enlace) o una carpeta con lo
/// de dentro. Lo que no se pueda se apunta y se sigue.
fn quitar_una(ruta: &Path, i: &mut Informe) {
    let Ok(m) = fs::symlink_metadata(ruta) else {
        return;
    };
    if es_enlace(&m) {
        // Uno de carpeta se quita con `remove_dir` y uno de archivo con
        // `remove_file`; ninguno de los dos toca el destino.
        if fs::remove_dir(ruta).is_err()
            && fs::remove_file(ruta).is_err()
            && fs::symlink_metadata(ruta).is_ok()
        {
            i.quedan.push(ruta.to_path_buf());
        }
        return;
    }
    if m.is_dir() {
        let antes = i.quedan.len();
        match fs::read_dir(ruta) {
            Ok(l) => {
                for e in l.flatten() {
                    quitar_una(&e.path(), i);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => return,
            Err(_) => {}
        }
        // Si quedo algo dentro, ya esta apuntado: la carpeta no se repite.
        if fs::remove_dir(ruta).is_err()
            && i.quedan.len() == antes
            && fs::symlink_metadata(ruta).is_ok()
        {
            i.quedan.push(ruta.to_path_buf());
        }
        return;
    }
    match quitar_archivo(ruta, &m) {
        Ok(()) => i.borrados += 1,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(_) => i.quedan.push(ruta.to_path_buf()),
    }
}

/// Un archivo, tambien si es de solo lectura (en Windows no se deja borrar).
fn quitar_archivo(ruta: &Path, m: &fs::Metadata) -> io::Result<()> {
    let r = fs::remove_file(ruta);
    #[cfg(windows)]
    if r.is_err() && m.permissions().readonly() {
        let mut p = m.permissions();
        #[allow(clippy::permissions_set_readonly_false)] // Windows: solo el atributo
        p.set_readonly(false);
        fs::set_permissions(ruta, p)?;
        return fs::remove_file(ruta);
    }
    let _ = m;
    r
}

/// Lo que se copio.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Copia {
    pub archivos: u64,
    pub bytes: u64,
}

/// **Si la copia puede ir ahi**: no dentro de lo que se va a borrar.
pub fn sitio_valido(destino: &Path, carpetas: &[PathBuf]) -> bool {
    let Some(padre) = destino.parent().and_then(|p| fs::canonicalize(p).ok()) else {
        return false;
    };
    !carpetas
        .iter()
        .filter_map(|c| fs::canonicalize(c).ok())
        .any(|c| padre.starts_with(&c))
}

/// **La copia de antes de borrar**: los datos de `raiz` en un ZIP en
/// `destino` (sin lo de [`SIN_COPIAR`] que no sea del usuario y sin seguir
/// enlaces), con la ruta y la fecha de cada archivo: descomprimido en `raiz`,
/// cada cosa vuelve a su sitio. Se escribe al
/// lado, se vuelve a leer entera (tamano y suma de cada archivo) y solo
/// entonces toma su nombre: si esto da `Ok`, la copia vale.
pub fn copiar(raiz: &Path, destino: &Path) -> io::Result<Copia> {
    let mut parcial = destino.as_os_str().to_os_string();
    parcial.push(".parcial");
    let parcial = PathBuf::from(parcial);
    let hecho = escribir_zip(raiz, &parcial).and_then(|c| {
        comprobar_zip(&parcial, &c)?;
        fs::rename(&parcial, destino)?;
        Ok(c)
    });
    if hecho.is_err() {
        let _ = fs::remove_file(&parcial);
    }
    hecho
}

/// La fecha de un archivo como la lleva un ZIP: en hora local. Con la de
/// fabrica (1980), lo anotado de paso se borraria por viejo al abrir PinDesk.
fn fecha_en_zip(m: &fs::Metadata, desfase_ms: i64) -> Option<zip::DateTime> {
    let ms = m
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis() as i64
        + desfase_ms;
    let s = ms.div_euclid(1000);
    let (ano, mes, dia) = crate::almacen::civil_desde_dias(s.div_euclid(86_400));
    let s = s.rem_euclid(86_400) as u32;
    zip::DateTime::from_date_and_time(
        u16::try_from(ano).ok()?,
        mes as u8,
        dia as u8,
        (s / 3600) as u8,
        (s / 60 % 60) as u8,
        (s % 60) as u8,
    )
    .ok()
}

fn escribir_zip(raiz: &Path, destino: &Path) -> io::Result<Copia> {
    /// `solo_suyo`: dentro de algo de [`SIN_COPIAR`], donde solo cuenta lo de
    /// [`es_del_usuario`].
    fn una<W: Write + Seek>(
        raiz: &Path,
        dir: &Path,
        solo_suyo: bool,
        desfase: i64,
        z: &mut zip::ZipWriter<W>,
        c: &mut Copia,
    ) -> io::Result<()> {
        let mut dentro: Vec<PathBuf> = fs::read_dir(dir)?
            .map(|e| e.map(|e| e.path()))
            .collect::<io::Result<_>>()?;
        dentro.sort();
        for ruta in dentro {
            let rel = ruta.strip_prefix(raiz).map_err(io::Error::other)?;
            let solo_suyo = solo_suyo
                || dir == raiz
                    && rel
                        .to_str()
                        .is_some_and(|n| SIN_COPIAR.iter().any(|s| s.eq_ignore_ascii_case(n)));
            let m = fs::symlink_metadata(&ruta)?;
            if es_enlace(&m) {
                continue;
            }
            if m.is_dir() {
                una(raiz, &ruta, solo_suyo, desfase, z, c)?;
                continue;
            }
            if solo_suyo && !es_del_usuario(rel) {
                continue;
            }
            let nombre = rel
                .components()
                .map(|p| p.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/");
            let o = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated)
                .large_file(m.len() >= 0xFFFF_0000)
                .last_modified_time(fecha_en_zip(&m, desfase).unwrap_or_default());
            z.start_file(nombre, o).map_err(io::Error::other)?;
            c.bytes += io::copy(&mut File::open(&ruta)?, z)?;
            c.archivos += 1;
        }
        Ok(())
    }
    let mut z = zip::ZipWriter::new(io::BufWriter::new(File::create(destino)?));
    let mut c = Copia::default();
    let desfase = pindesk_sistema::entorno::desfase_local_ms();
    una(raiz, raiz, false, desfase, &mut z, &mut c)?;
    let f = z
        .finish()
        .map_err(io::Error::other)?
        .into_inner()
        .map_err(|e| e.into_error())?;
    // A disco de verdad: detras de esto se borra el original.
    f.sync_all()?;
    Ok(c)
}

fn comprobar_zip(zip: &Path, dicho: &Copia) -> io::Result<()> {
    let mut z =
        zip::ZipArchive::new(io::BufReader::new(File::open(zip)?)).map_err(io::Error::other)?;
    let mut leido = Copia::default();
    for i in 0..z.len() {
        // Leerlo entero comprueba su suma.
        let mut f = z.by_index(i).map_err(io::Error::other)?;
        leido.bytes += io::copy(&mut f.by_ref(), &mut io::sink())?;
        leido.archivos += 1;
    }
    if leido == *dicho {
        Ok(())
    } else {
        Err(io::Error::other("copia incompleta"))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct Carpeta(PathBuf);

    impl Carpeta {
        fn nueva(n: &str) -> Carpeta {
            let d = std::env::temp_dir()
                .join(format!("pindesk-borrar-datos-{n}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            Carpeta(d)
        }
        fn escribir(&self, rel: &str, b: &[u8]) -> PathBuf {
            let r = self.0.join(rel);
            fs::create_dir_all(r.parent().unwrap()).unwrap();
            fs::write(&r, b).unwrap();
            r
        }
    }

    impl Drop for Carpeta {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn todas(c: &Carpeta) -> Vec<PathBuf> {
        carpetas(
            &c.0.join("roaming"),
            Some(&c.0.join("local")),
            Some(&c.0.join("temp")),
        )
    }

    /// Una union de NTFS (un enlace fuera de Windows). `false`: este disco no
    /// las tiene (FAT, Wine) y no hay nada que probar.
    fn unir(enlace: &Path, destino: &Path) -> bool {
        match pindesk_sistema::union::crear(enlace, destino) {
            Ok(()) => true,
            // ERROR_NOT_SUPPORTED.
            Err(e) if cfg!(windows) && e.raw_os_error() == Some(50) => {
                eprintln!("este disco no tiene uniones: {e}");
                false
            }
            Err(e) => panic!("{e}"),
        }
    }

    /// Una casa con lo de PinDesk y lo de otros al lado.
    fn casa(n: &str) -> Carpeta {
        let c = Carpeta::nueva(n);
        c.escribir("roaming/PinDesk/pindesk.toml", b"idioma");
        c.escribir("roaming/PinDesk/proyectos/a/guardados.jsonl", b"{}");
        c.escribir("roaming/PinDesk/sincro/identidad.json", b"yo");
        c.escribir("roaming/PinDesk/sincro/base/movil.json", b"acordado");
        c.escribir("roaming/PixPinMax/MOVIDO-A-PINDESK.txt", b"nota");
        c.escribir("roaming/PinDesk Otra Cosa/suyo.txt", b"no es nuestro");
        c.escribir("roaming/Otro/suyo.txt", b"no es nuestro");
        c.escribir("local/PinDesk/claves/claude.clave", b"cifrado");
        c.escribir("local/Programs/PinDesk/pindesk.exe", b"programa");
        c.escribir("temp/pixpin-asistente/web/p.html", b"x");
        c.escribir("temp/pixpin-asistente-de-otro/p.html", b"no");
        c.escribir("temp/suelto.txt", b"no");
        c
    }

    #[test]
    fn se_va_lo_de_pindesk_y_nada_de_al_lado() {
        let c = casa("todo");
        let v = todas(&c);
        assert_eq!(v.len(), 4, "{v:?}");
        let m = medir(&v);
        assert_eq!(m.archivos, 7);
        let i = borrar(&v).unwrap();
        assert_eq!((i.borrados, i.quedan.len()), (7, 0));
        assert!(todas(&c).is_empty());
        for queda in [
            "roaming/PinDesk Otra Cosa/suyo.txt",
            "roaming/Otro/suyo.txt",
            "local/Programs/PinDesk/pindesk.exe",
            "temp/pixpin-asistente-de-otro/p.html",
            "temp/suelto.txt",
        ] {
            assert!(c.0.join(queda).is_file(), "se borro {queda}");
        }
        // Otra vez, sin nada: nada que hacer.
        assert_eq!(borrar(&todas(&c)).unwrap(), Informe::default());
    }

    #[test]
    fn sin_bases_de_verdad_no_hay_nada_que_borrar() {
        assert!(carpetas(Path::new(""), None, None).is_empty());
        assert!(carpetas(Path::new("."), Some(Path::new("..")), None).is_empty());
    }

    #[test]
    fn los_enlaces_se_quitan_sin_tocar_su_destino() {
        let c = casa("enlaces");
        let tesis = c.escribir("Documentos/Tesis/capitulo.docx", b"dos anos");
        let fuera = c.0.join("Documentos/Tesis");
        // La union de un proyecto puesto en otra carpeta, y una dentro de
        // `sincro`, y otra que apunta arriba (daria vueltas).
        let raiz = c.0.join("roaming/PinDesk");
        if !unir(&raiz.join("proyectos/tesis"), &fuera) {
            return;
        }
        if !unir(&raiz.join("sincro/otra"), &fuera) {
            return;
        }
        if !unir(&raiz.join("vuelta"), &c.0) {
            return;
        }
        // Y una rota.
        if !unir(&raiz.join("rota"), &c.0.join("no-esta")) {
            return;
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&tesis, raiz.join("proyectos/atajo.docx")).unwrap();
        let v = todas(&c);
        let m = medir(&v);
        assert_eq!(m.archivos, 7, "no se cuenta lo de fuera");
        assert!(m.enlazadas.iter().any(|d| d.ends_with("Tesis")), "{m:?}");
        let i = borrar(&v).unwrap();
        assert!(i.quedan.is_empty(), "{i:?}");
        assert!(!raiz.exists());
        assert_eq!(fs::read(&tesis).unwrap(), b"dos anos");
        assert!(c.0.join("temp/suelto.txt").is_file());
    }

    #[test]
    fn si_la_carpeta_de_datos_es_un_enlace_no_se_borra_nada() {
        let c = casa("raiz");
        let otro = c.escribir("Disco/MisDatos/guardados.jsonl", b"{}");
        let raiz = c.0.join("roaming/PinDesk");
        fs::remove_dir_all(&raiz).unwrap();
        if !unir(&raiz, &c.0.join("Disco/MisDatos")) {
            return;
        }
        let v = todas(&c);
        assert!(matches!(borrar(&v), Err(Fallo::EsEnlace(r)) if r == raiz));
        assert!(otro.is_file());
        assert!(c.0.join("local/PinDesk/claves/claude.clave").is_file());
        pindesk_sistema::union::quitar(&raiz).unwrap();
    }

    /// Con lo acordado con los demas en su sitio y los archivos borrados, la
    /// vuelta siguiente los borraria tambien alli.
    #[cfg(unix)]
    #[test]
    fn si_la_sincronizacion_no_se_puede_apartar_no_se_borra_nada() {
        use std::os::unix::fs::PermissionsExt;
        let c = casa("sincro");
        let raiz = c.0.join("roaming/PinDesk");
        // Que `sincro` no se deje renombrar: una carpeta con cosas en su sitio
        // que tampoco se deja vaciar.
        c.escribir("roaming/PinDesk/sincro.borrandose/x", b"");
        let apartada = raiz.join("sincro.borrandose");
        fs::set_permissions(&apartada, fs::Permissions::from_mode(0o500)).unwrap();
        if fs::remove_file(apartada.join("x")).is_ok() {
            // Corriendo como root los permisos no paran nada.
            fs::set_permissions(&apartada, fs::Permissions::from_mode(0o700)).unwrap();
            return;
        }
        let antes = medir(&todas(&c));
        assert!(matches!(borrar(&todas(&c)), Err(Fallo::Sincro(_))));
        assert_eq!(medir(&todas(&c)), antes, "se borro algo");
        fs::set_permissions(&apartada, fs::Permissions::from_mode(0o700)).unwrap();
    }

    /// En Windows, un archivo abierto sin compartir no se borra ni deja mover
    /// su carpeta.
    #[cfg(windows)]
    #[test]
    fn abierto_por_otro_programa() {
        use std::os::windows::fs::OpenOptionsExt;
        let c = casa("abierto");
        let abrir = |rel: &str| {
            fs::OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(c.0.join(rel))
                .unwrap()
        };
        let antes = medir(&todas(&c));
        let f = abrir("roaming/PinDesk/sincro/identidad.json");
        // Windows no deja mover la carpeta; Wine si, y entonces no hay nada
        // que comprobar aqui.
        let (sincro, otra) = (
            c.0.join("roaming/PinDesk/sincro"),
            c.0.join("roaming/PinDesk/sincro-probar"),
        );
        if fs::rename(&sincro, &otra).is_ok() {
            fs::rename(&otra, &sincro).unwrap();
        } else {
            assert!(matches!(borrar(&todas(&c)), Err(Fallo::Sincro(_))));
            assert_eq!(medir(&todas(&c)), antes, "se borro algo");
        }
        drop(f);
        // Uno cualquiera: se dice cual queda y se borra lo demas.
        let f = abrir("roaming/PinDesk/proyectos/a/guardados.jsonl");
        let i = borrar(&todas(&c)).unwrap();
        assert_eq!(i.quedan.len(), 1, "{i:?}");
        assert!(i.quedan[0].ends_with("guardados.jsonl"));
        drop(f);
        assert!(!c.0.join("roaming/PinDesk/sincro").exists());
        assert!(borrar(&todas(&c)).unwrap().quedan.is_empty());
        // De solo lectura, se borra igual.
        let r = c.escribir("local/PinDesk/solo.txt", b"x");
        let mut p = fs::metadata(&r).unwrap().permissions();
        p.set_readonly(true);
        fs::set_permissions(&r, p).unwrap();
        assert!(borrar(&todas(&c)).unwrap().quedan.is_empty());
        assert!(!r.exists());
    }

    #[test]
    fn la_copia_lleva_los_datos_y_no_la_sincronizacion() {
        let c = casa("copia");
        let raiz = c.0.join("roaming/PinDesk");
        c.escribir("roaming/PinDesk/cache/previas/a.png", b"cache");
        c.escribir("roaming/PinDesk/vosk/es/modelo.bin", b"modelo");
        c.escribir(
            "roaming/PinDesk/proyectos/ñandú/cache/nota.md",
            "tilde".as_bytes(),
        );
        c.escribir("Documentos/Tesis/capitulo.docx", b"fuera");
        if !unir(&raiz.join("proyectos/tesis"), &c.0.join("Documentos/Tesis")) {
            return;
        }
        let destino = c.0.join("Documentos/copia.zip");
        assert!(sitio_valido(&destino, &todas(&c)));
        let hecha = copiar(&raiz, &destino).unwrap();
        assert_eq!(hecha.archivos, 3);
        let mut z = zip::ZipArchive::new(File::open(&destino).unwrap()).unwrap();
        let nombres: Vec<String> = (0..z.len())
            .map(|i| z.by_index(i).unwrap().name().to_string())
            .collect();
        assert_eq!(
            nombres,
            [
                "pindesk.toml",
                "proyectos/a/guardados.jsonl",
                // Solo la cache de arriba se salta.
                "proyectos/ñandú/cache/nota.md"
            ]
        );
        let mut s = String::new();
        z.by_name("proyectos/ñandú/cache/nota.md")
            .unwrap()
            .read_to_string(&mut s)
            .unwrap();
        assert_eq!(s, "tilde");
        // El original sigue entero.
        assert!(raiz.join("sincro/identidad.json").is_file());
        pindesk_sistema::union::quitar(&raiz.join("proyectos/tesis")).unwrap();
    }

    /// Lo que se excluye por donde esta pero no se puede volver a hacer va en
    /// la copia, y descomprimida en la carpeta de datos vuelve a su sitio con
    /// su fecha.
    #[test]
    fn la_copia_devuelve_a_su_sitio_el_trabajo_que_hay_en_la_cache() {
        let c = casa("ida-y-vuelta");
        let suyo = [
            "cache/cad/12-34.anot.excalidraw",
            "cache/cad/12-34.anot.hoja",
            "cache/cad/12-34-pres-9f.anot.excalidraw",
            "cache/de-paso/00ab/informe.pdf.pixpin-marcos",
            "cache/de-paso/00ab/informe.pdf.pixpin-anotado/p1.excalidraw",
            "cache/office/77/acta.docx.pixpin-comentarios",
            "cache/zip/88/planos/a.dwg.pixpin-vistas",
            "cache/riel-notas/f-c.md",
            "cache/replanteo/1a-puntos.csv.replanteo.json",
            "cache/camara/foto.jpg",
            "cache/tarea-voz-1.m4a",
            "cache/impresora/PinDesk.pdf",
            "sincro/versiones-en-curso.json",
            "proyectos/a/lienzos/sin-juntar/plano-1.excalidraw",
            "proyectos/a/voz/clase.m4a.parcial",
            "proyectos/a/voz/clase.m4a.respaldo.wav",
        ];
        let no = [
            "cache/cad/12-34.pxcad",
            "cache/office/77/acta.docx",
            "cache/paginas-pdf/1.png",
            "cache/notificacion.png",
            "sincro/borrados.jsonl",
            "sincro/base/versiones-en-curso.json",
            "whisper/m.m4a",
        ];
        let antes = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_001);
        for r in suyo.iter().chain(&no) {
            let f = c.escribir(&format!("roaming/PinDesk/{r}"), r.as_bytes());
            File::options()
                .append(true)
                .open(f)
                .unwrap()
                .set_modified(antes)
                .unwrap();
        }
        let raiz = c.0.join("roaming/PinDesk");
        let destino = c.0.join("copia.zip");
        let hecha = copiar(&raiz, &destino).unwrap();
        // Lo de siempre de `casa`: los ajustes y un chat.
        assert_eq!(hecha.archivos as usize, suyo.len() + 2);
        borrar(&todas(&c)).unwrap();
        assert!(!raiz.exists());
        let mut z = zip::ZipArchive::new(File::open(&destino).unwrap()).unwrap();
        z.extract(&raiz).unwrap();
        for r in suyo {
            assert_eq!(fs::read(raiz.join(r)).unwrap(), r.as_bytes(), "{r}");
        }
        for r in no {
            assert!(!raiz.join(r).exists(), "{r}");
        }
        // La fecha (en hora local, de dos en dos segundos).
        let local = 1_700_000_001 + pindesk_sistema::entorno::desfase_local_ms() / 1000;
        let f = z.by_name(suyo[0]).unwrap().last_modified().unwrap();
        assert_eq!((f.year(), f.month()), (2023, 11));
        let hora = local.rem_euclid(86_400);
        assert_eq!(i64::from(f.hour()), hora / 3600);
        assert_eq!(i64::from(f.minute()), hora / 60 % 60);
    }

    #[test]
    fn la_copia_no_va_dentro_de_lo_que_se_borra_ni_se_queda_a_medias() {
        let c = casa("sitio");
        let v = todas(&c);
        assert!(!sitio_valido(&c.0.join("roaming/PinDesk/c.zip"), &v));
        assert!(!sitio_valido(
            &c.0.join("roaming/PinDesk/proyectos/c.zip"),
            &v
        ));
        assert!(!sitio_valido(&c.0.join("no-existe/c.zip"), &v));
        assert!(sitio_valido(
            &c.0.join("roaming/PinDesk Otra Cosa/c.zip"),
            &v
        ));
        // Sin sitio donde escribir, falla y no deja nada.
        let raiz = c.0.join("roaming/PinDesk");
        assert!(copiar(&raiz, &c.0.join("no-existe/c.zip")).is_err());
        assert!(copiar(&c.0.join("no-hay"), &c.0.join("c.zip")).is_err());
        assert!(!c.0.join("c.zip").exists() && !c.0.join("c.zip.parcial").exists());
        // Una copia rota no pasa la comprobacion.
        let destino = c.0.join("c.zip");
        let hecha = copiar(&raiz, &destino).unwrap();
        let otra = Copia {
            archivos: hecha.archivos + 1,
            ..hecha
        };
        assert!(comprobar_zip(&destino, &otra).is_err());
    }
}
