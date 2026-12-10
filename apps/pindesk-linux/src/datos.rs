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

/// El atajo de capturar: el de `pindesk.toml` (la tabla nueva `[comandos]`
/// con `capturar-region`, o la vieja `[atajos] region`), y si no hay,
/// Ctrl+Alt+X como en Windows. `None` si el usuario lo dejo vacio.
pub fn atajo_de_capturar(raiz: &Path) -> Option<Atajo> {
    let texto = std::fs::read_to_string(nombre::ajustes_en(raiz)).unwrap_or_default();
    atajo_de_capturar_en(&texto)
}

fn atajo_de_capturar_en(toml_texto: &str) -> Option<Atajo> {
    let por_defecto = || "Ctrl+Alt+X".parse().ok();
    let Ok(tabla) = toml_texto.parse::<toml::Table>() else {
        return por_defecto();
    };
    let de = |v: Option<&toml::Value>| v.and_then(|v| v.as_str()).map(str::to_string);
    let elegido = de(tabla.get("comandos").and_then(|c| c.get("capturar-region")))
        .or_else(|| de(tabla.get("atajos").and_then(|a| a.get("region"))));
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
