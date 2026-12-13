//! Donde guarda PinDesk y con que nombres: lo mismo que la version de
//! Windows, para que la carpeta de datos se pueda copiar entre los dos y la
//! galeria viaje con la sincronizacion sin cambiar nada.
//!
//! - Datos: `$XDG_DATA_HOME/PinDesk` (o `~/.local/share/PinDesk`), o junto
//!   al ejecutable si alli hay un `pindesk.toml` (modo portable, como en
//!   Windows: `pindesk_sistema::nombre::es_portable`).
//! - Galeria: `<datos>/capturas/captura-AAAAMMDD-HHMMSS.png`, el nombre de
//!   `apps/pindesk/src/galeria_capturas.rs` (`ruta_nueva_en`), que es la
//!   clave de cada captura en todos los aparatos.

use std::path::{Path, PathBuf};

use pindesk_sistema::{Atajo, entorno, nombre};

use crate::pixeles::Imagen;

/// La raiz de los datos de PinDesk.
pub fn raiz() -> PathBuf {
    if let Ok(dir) = entorno::directorio_del_ejecutable()
        && nombre::es_portable(&dir)
    {
        return dir;
    }
    let base = entorno::appdata().unwrap_or_else(|_| PathBuf::from("."));
    nombre::carpeta_de_datos(&base)
}

/// La carpeta de la galeria de capturas.
pub fn carpeta_galeria(raiz: &Path) -> PathBuf {
    raiz.join("capturas")
}

/// Las extensiones que lista la galeria de Windows: un nombre ocupado con
/// cualquiera de ellas no se reutiliza.
const EXTENSIONES: [&str; 7] = ["png", "jpg", "jpeg", "bmp", "gif", "webp", "mp4"];

/// `captura-AAAAMMDD-HHMMSS.png` con la hora local, y `-2`, `-3`... si ese
/// segundo ya tiene captura. Copia fiel de `galeria_capturas::ruta_nueva_en`
/// de la app de Windows (la prueba de abajo fija el formato).
pub fn ruta_nueva_en(carpeta: &Path, local_ms: i64) -> PathBuf {
    let base = nombre_por_hora(local_ms);
    let ocupado = |stem: &str| {
        EXTENSIONES
            .iter()
            .any(|e| carpeta.join(format!("{stem}.{e}")).exists())
    };
    let mut stem = base.clone();
    let mut n = 2;
    while ocupado(&stem) {
        stem = format!("{base}-{n}");
        n += 1;
    }
    carpeta.join(format!("{stem}.png"))
}

fn nombre_por_hora(local_ms: i64) -> String {
    let s = local_ms.div_euclid(1000);
    let (dias, resto) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    // Dias desde 1970 a fecha civil (Howard Hinnant, `civil_from_days`).
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let a = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "captura-{a:04}{m:02}{d:02}-{:02}{:02}{:02}",
        resto / 3600,
        (resto % 3600) / 60,
        resto % 60
    )
}

/// Guarda `imagen` en la galeria y devuelve la ruta.
pub fn guardar_en_galeria(raiz: &Path, imagen: &Imagen) -> Result<PathBuf, String> {
    let carpeta = carpeta_galeria(raiz);
    std::fs::create_dir_all(&carpeta).map_err(|e| format!("{}: {e}", carpeta.display()))?;
    let ruta = ruta_nueva_en(&carpeta, entorno::ahora_local_ms());
    guardar_png(&ruta, imagen)?;
    Ok(ruta)
}

/// Escribe un PNG (primero a un temporal y luego renombrado: una
/// sincronizacion que mire la carpeta nunca ve medio fichero).
pub fn guardar_png(ruta: &Path, imagen: &Imagen) -> Result<(), String> {
    let tmp = ruta.with_extension("png.tmp");
    image::save_buffer_with_format(
        &tmp,
        &imagen.rgba(),
        imagen.ancho,
        imagen.alto,
        image::ExtendedColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, ruta).map_err(|e| format!("{}: {e}", ruta.display()))
}

/// Lee una imagen del disco (PNG, JPEG, WebP, GIF, BMP).
pub fn leer_imagen(ruta: &Path) -> Result<Imagen, String> {
    let rgba = image::open(ruta)
        .map_err(|e| format!("{}: {e}", ruta.display()))?
        .into_rgba8();
    Ok(Imagen::de_rgba(rgba.width(), rgba.height(), rgba.as_raw()))
}

/// Las capturas de la galeria, de la mas nueva a la mas vieja, con su
/// fecha (ms UTC, la del fichero).
pub fn capturas(raiz: &Path) -> Vec<(PathBuf, i64)> {
    let Ok(dir) = std::fs::read_dir(carpeta_galeria(raiz)) else {
        return Vec::new();
    };
    let mut v: Vec<(PathBuf, i64)> = dir
        .flatten()
        .filter_map(|e| {
            let ruta = e.path();
            let ext = ruta.extension()?.to_str()?.to_ascii_lowercase();
            if !matches!(
                ext.as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"
            ) {
                return None;
            }
            let cuando = e
                .metadata()
                .ok()?
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_millis() as i64;
            Some((ruta, cuando))
        })
        .collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
    v
}

/// **Manda `ruta` a la papelera del escritorio** (la de freedesktop, la
/// que ven Nautilus, Dolphin o Thunar), no la borra: como en Windows, lo
/// que se fue por error se restaura desde ahi.
pub fn a_la_papelera(ruta: &Path) -> Result<(), String> {
    let datos = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .ok_or("sin carpeta personal")?;
    let papelera = datos.join("Trash");
    let (ficheros, info) = (papelera.join("files"), papelera.join("info"));
    std::fs::create_dir_all(&ficheros).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&info).map_err(|e| e.to_string())?;
    let nombre = ruta
        .file_name()
        .ok_or("sin nombre")?
        .to_string_lossy()
        .to_string();
    let mut libre = nombre.clone();
    let mut n = 2;
    while ficheros.join(&libre).exists() || info.join(format!("{libre}.trashinfo")).exists() {
        libre = format!("{n}.{nombre}");
        n += 1;
    }
    let absoluta = std::fs::canonicalize(ruta).map_err(|e| e.to_string())?;
    let s = entorno::ahora_local_ms().div_euclid(1000);
    let dia = s.div_euclid(86_400);
    let (a, m, d) = crate::ui::fecha_de_dia(dia);
    let resto = s.rem_euclid(86_400);
    let fecha = format!(
        "{a:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}",
        resto / 3600,
        resto / 60 % 60,
        resto % 60
    );
    let ruta_codificada: String = absoluta
        .to_string_lossy()
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    std::fs::write(
        info.join(format!("{libre}.trashinfo")),
        format!("[Trash Info]\nPath={ruta_codificada}\nDeletionDate={fecha}\n"),
    )
    .map_err(|e| e.to_string())?;
    if std::fs::rename(&absoluta, ficheros.join(&libre)).is_err() {
        std::fs::copy(&absoluta, ficheros.join(&libre)).map_err(|e| e.to_string())?;
        std::fs::remove_file(&absoluta).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// El atajo de capturar: el de `pindesk.toml` (la tabla nueva `[comandos]`
/// con `capturar-region`, o la vieja `[atajos] region`), y si no hay,
/// Ctrl+Alt+X como en Windows. `None` si el usuario lo dejo vacio.
pub fn atajo_de_capturar(raiz: &Path) -> Option<Atajo> {
    let texto = std::fs::read_to_string(nombre::ajustes_en(raiz)).unwrap_or_default();
    atajo_de_capturar_en(&texto)
}

fn atajo_de_capturar_en(toml_texto: &str) -> Option<Atajo> {
    atajo_en(toml_texto, "capturar-region", Some("region"), "Ctrl+Alt+X")
}

/// El atajo de la bandeja temporal (`[comandos] bandeja-temporal`, como en
/// Windows; `Ctrl+Alt+B` si no se dice; vacio, sin atajo).
pub fn atajo_de_la_bandeja(raiz: &Path) -> Option<Atajo> {
    let texto = std::fs::read_to_string(nombre::ajustes_en(raiz)).unwrap_or_default();
    atajo_en(&texto, "bandeja-temporal", None, "Ctrl+Alt+B")
}

/// El atajo del comando `comando` de `[comandos]` (o del nombre viejo de
/// `[atajos]`), o `defecto`.
/// **El color del tema** (`color_tema` de `pindesk.toml`, el mismo ajuste
/// que en Windows): su semilla `0xRRGGBB`, o `None` con el de siempre.
pub fn color_del_tema(raiz: &Path) -> Option<u32> {
    let texto = std::fs::read_to_string(pindesk_sistema::nombre::ajustes_en(raiz)).ok()?;
    let tabla = texto.parse::<toml::Table>().ok()?;
    let nombre = tabla.get("color_tema")?.as_str()?;
    pindesk_store::ajustes::ColorTema::TODOS
        .into_iter()
        .find(|c| c.nombre() == nombre)?
        .semilla()
}

/// Lo que dice `color_tema` (`de-siempre` si nada).
pub fn nombre_del_color_del_tema(raiz: &Path) -> String {
    std::fs::read_to_string(pindesk_sistema::nombre::ajustes_en(raiz))
        .ok()
        .and_then(|t| t.parse::<toml::Table>().ok())
        .and_then(|t| t.get("color_tema")?.as_str().map(str::to_string))
        .unwrap_or_else(|| "de-siempre".into())
}

/// Pone `color_tema = "<nombre>"` en `pindesk.toml` sin tocar lo demas: la
/// linea que habia o una nueva arriba, antes de la primera tabla.
pub fn poner_color_del_tema(raiz: &Path, nombre: &str) -> std::io::Result<()> {
    let ruta = pindesk_sistema::nombre::ajustes_en(raiz);
    let texto = std::fs::read_to_string(&ruta).unwrap_or_default();
    std::fs::create_dir_all(raiz)?;
    std::fs::write(&ruta, con_color_del_tema(&texto, nombre))
}

fn con_color_del_tema(texto: &str, nombre: &str) -> String {
    let linea = format!("color_tema = \"{nombre}\"");
    let mut fuera = Vec::new();
    let (mut puesta, mut en_tabla) = (false, false);
    for l in texto.lines() {
        let t = l.trim_start();
        if t.starts_with('[') {
            if !puesta {
                fuera.push(linea.clone());
                fuera.push(String::new());
                puesta = true;
            }
            en_tabla = true;
        }
        if !en_tabla && t.starts_with("color_tema") && t[10..].trim_start().starts_with('=') {
            if !puesta {
                fuera.push(linea.clone());
                puesta = true;
            }
            continue;
        }
        fuera.push(l.to_string());
    }
    if !puesta {
        fuera.push(linea);
    }
    let mut s = fuera.join("\n");
    s.push('\n');
    s
}

fn atajo_en(toml_texto: &str, comando: &str, viejo: Option<&str>, defecto: &str) -> Option<Atajo> {
    let por_defecto = || defecto.parse().ok();
    let Ok(tabla) = toml_texto.parse::<toml::Table>() else {
        return por_defecto();
    };
    let de = |v: Option<&toml::Value>| v.and_then(|v| v.as_str()).map(str::to_string);
    let elegido = de(tabla.get("comandos").and_then(|c| c.get(comando)))
        .or_else(|| viejo.and_then(|v| de(tabla.get("atajos").and_then(|a| a.get(v)))));
    match elegido {
        Some(t) if t.trim().is_empty() => None,
        Some(t) => t.parse().ok().or_else(por_defecto),
        None => por_defecto(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_sistema::atajo::Tecla;

    #[test]
    fn el_nombre_es_el_de_la_galeria_de_windows() {
        // 2025-12-10 14:15:09 hora local.
        let ms = 1_765_376_109_000;
        let dir = std::env::temp_dir().join("pindesk-linux-galeria-nombre");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let r = ruta_nueva_en(&dir, ms);
        assert_eq!(r.file_name().unwrap(), "captura-20251210-141509.png");
        // Caso negativo: ocupado (aunque sea un GIF) pasa a -2.
        std::fs::write(dir.join("captura-20251210-141509.gif"), b"").unwrap();
        assert_eq!(
            ruta_nueva_en(&dir, ms).file_name().unwrap(),
            "captura-20251210-141509-2.png"
        );
    }

    #[test]
    fn el_color_del_tema_va_arriba_sin_tocar_lo_demas() {
        let t = "# Ajustes\n\n[atajos]\nregion = \"Ctrl+Alt+X\"\n";
        let a = con_color_del_tema(t, "verde");
        assert!(
            a.starts_with("# Ajustes\n\ncolor_tema = \"verde\"\n\n[atajos]"),
            "{a}"
        );
        let b = con_color_del_tema(&a, "azul");
        assert_eq!(b.matches("color_tema").count(), 1, "{b}");
        assert!(b.contains("color_tema = \"azul\""));
        assert!(b.contains("region = \"Ctrl+Alt+X\""));
        assert_eq!(con_color_del_tema("", "rosa"), "color_tema = \"rosa\"\n");
    }

    #[test]
    fn el_atajo_sale_del_toml_o_es_el_de_fabrica() {
        let x = atajo_de_capturar_en("").unwrap();
        assert!(x.modificadores.ctrl && x.modificadores.alt);
        assert_eq!(x.tecla, Tecla::Letra('X'));

        let a = atajo_de_capturar_en("[atajos]\nregion = \"Ctrl+Shift+A\"\n").unwrap();
        assert_eq!(a.tecla, Tecla::Letra('A'));

        // La tabla nueva gana a la vieja.
        let c = atajo_de_capturar_en(
            "[atajos]\nregion = \"Ctrl+Shift+A\"\n[comandos]\n\"capturar-region\" = \"Alt+F2\"\n",
        )
        .unwrap();
        assert_eq!(c.tecla, Tecla::Funcion(2));

        // Vacio: sin atajo.
        assert!(atajo_de_capturar_en("[comandos]\n\"capturar-region\" = \"\"\n").is_none());
    }
}
