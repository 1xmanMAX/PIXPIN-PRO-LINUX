//! **La clave de Soniox del usuario** (Android `b975f747`, el dueno: «primero
//! quiero probarlo con mi propia clave»): la de la voz en la nube de alta
//! precision (`pindesk_voz::soniox`). Como las de Claude y DeepSeek
//! (`pindesk_ia::nube::claves`):
//!
//! - cifrada con DPAPI del usuario (la misma entropia que las de la nube) en
//!   `%LOCALAPPDATA%\PinDesk\claves\soniox.clave`: **nunca** en el TOML de
//!   ajustes ni en la carpeta de datos que se sincroniza o se exporta; no
//!   viaja, se pega en cada equipo;
//! - ni la clave ni un trozo pasan por `tracing`: se ensena con
//!   `claves::enmascarar`;
//! - en Ajustes › Agente se escribe tapada, se guarda y se prueba (una
//!   conexion corta con Soniox, `pindesk_voz::soniox::probar`) y se borra.
//!
//! Con ella, la voz conecta **directo** con Soniox (sin el servidor de
//! PinDesk, cuya via queda apagada como en Android).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use pindesk_ia::nube::claves;

/// El nombre del fichero de la clave.
const FICHERO: &str = "soniox.clave";

/// Lo que dijo la ultima prueba.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prueba {
    Probando,
    Vale,
    NoVale,
    SinRed,
    Falta,
    NoSeGuardo,
}

#[derive(Default)]
struct Ficha {
    /// La clave descifrada (una vez por proceso); `None` dentro: no hay.
    clave: Option<Option<String>>,
    prueba: Option<Prueba>,
}

static FICHA: Mutex<Ficha> = Mutex::new(Ficha {
    clave: None,
    prueba: None,
});
static NOVEDADES: AtomicU64 = AtomicU64::new(0);

fn con_ficha<R>(f: impl FnOnce(&mut Ficha) -> R) -> R {
    let mut g = FICHA.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut g)
}

fn leer_del_disco() -> Option<String> {
    if cfg!(test) {
        return None;
    }
    let cifrado = std::fs::read(claves::carpeta()?.join(FICHERO)).ok()?;
    let claro = claves::descifrar(&cifrado).ok()?;
    String::from_utf8(claro)
        .ok()
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
}

/// **La clave** (descifrada una vez por proceso), o `None`.
pub fn leer() -> Option<String> {
    con_ficha(|f| f.clave.get_or_insert_with(leer_del_disco).clone())
}

/// Si hay clave.
pub fn hay() -> bool {
    leer().is_some()
}

/// Sube cuando cambia algo (una prueba acabada): Ajustes repinta.
pub fn novedades() -> u64 {
    NOVEDADES.load(Ordering::SeqCst)
}

fn avisar(despertar: &(dyn Fn() + Send + Sync)) {
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
    despertar();
}

fn guardar(clave: &str) -> Result<(), String> {
    let carpeta = claves::carpeta().ok_or("no se encuentra LOCALAPPDATA")?;
    let cifrado = claves::cifrar(clave.as_bytes())?;
    std::fs::create_dir_all(&carpeta).map_err(|e| e.to_string())?;
    let ruta = carpeta.join(FICHERO);
    // A un fichero aparte y luego se cambia el nombre: un corte a medias no
    // deja una clave rota en lugar de la buena.
    let tmp = ruta.with_extension("clave.parte");
    std::fs::write(&tmp, &cifrado).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &ruta).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// **Borra** la clave guardada.
pub fn borrar() {
    if let Some(c) = claves::carpeta() {
        let _ = std::fs::remove_file(c.join(FICHERO));
    }
    con_ficha(|f| {
        f.clave = Some(None);
        f.prueba = None;
    });
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
}

/// **Guardar y probar**: lo escrito (o, vacio, la guardada) se cifra y se
/// guarda ya; la prueba (una conexion corta con Soniox: medio segundo de
/// silencio) va en su hilo.
pub fn guardar_y_probar(escrito: &str, despertar: Arc<dyn Fn() + Send + Sync>) {
    let clave = match escrito.trim() {
        "" => match leer() {
            Some(c) => c,
            None => {
                con_ficha(|f| f.prueba = Some(Prueba::Falta));
                avisar(despertar.as_ref());
                return;
            }
        },
        c => c.to_string(),
    };
    if !claves::parece_clave(&clave) {
        con_ficha(|f| f.prueba = Some(Prueba::NoVale));
        avisar(despertar.as_ref());
        return;
    }
    if let Err(e) = guardar(&clave) {
        // El motivo es del disco, no lleva la clave.
        tracing::warn!("soniox: la clave no se guardo: {e}");
        con_ficha(|f| f.prueba = Some(Prueba::NoSeGuardo));
        avisar(despertar.as_ref());
        return;
    }
    con_ficha(|f| {
        f.clave = Some(Some(clave.clone()));
        f.prueba = Some(Prueba::Probando);
    });
    avisar(despertar.as_ref());
    let lanzado = std::thread::Builder::new()
        .name("soniox-probar-clave".into())
        .spawn(move || {
            let r = match pindesk_voz::soniox::probar(&clave) {
                pindesk_voz::soniox::Prueba::Vale => Prueba::Vale,
                pindesk_voz::soniox::Prueba::NoVale => Prueba::NoVale,
                pindesk_voz::soniox::Prueba::SinRed => Prueba::SinRed,
            };
            tracing::info!(?r, "soniox: la prueba de la clave");
            con_ficha(|f| f.prueba = Some(r));
            avisar(despertar.as_ref());
        });
    if lanzado.is_err() {
        con_ficha(|f| f.prueba = Some(Prueba::SinRed));
    }
}

/// La linea de estado de la clave, para la ayuda de su fila.
pub fn estado(t: &pindesk_store::Catalogo) -> String {
    let clave = leer();
    let base = match &clave {
        Some(c) => format!(
            "{} {}",
            t.t("ajustes2-clave-guardada"),
            claves::enmascarar(c)
        ),
        None => format!(
            "{} {}",
            t.t("agente-soniox-sin"),
            pindesk_voz::soniox::protocolo::PAGINA_DE_CLAVES
        ),
    };
    let prueba = con_ficha(|f| f.prueba);
    let dicho = match prueba {
        None => return base,
        Some(Prueba::Probando) => format!("… {}", t.t("ajustes2-clave-probando")),
        Some(Prueba::Vale) => format!("✓ {}", t.t("agente-soniox-vale")),
        Some(Prueba::NoVale) => format!("⚠️ {}", t.t("agente-soniox-no-vale")),
        Some(Prueba::SinRed) => format!("⚠️ {}", t.t("agente-soniox-sin-red")),
        Some(Prueba::Falta) => format!("⚠️ {}", t.t("agente-soniox-falta")),
        Some(Prueba::NoSeGuardo) => format!("⚠️ {}", t.t("agente-soniox-no-se-guardo")),
    };
    format!("{base} · {dicho}")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn en_las_pruebas_no_hay_clave_ni_se_prueba_sin_ella() {
        assert!(!hay());
        guardar_y_probar("", Arc::new(|| {}));
        assert_eq!(con_ficha(|f| f.prueba), Some(Prueba::Falta));
        // Lo que no parece una clave no se guarda.
        guardar_y_probar("con espacios dentro", Arc::new(|| {}));
        assert_eq!(con_ficha(|f| f.prueba), Some(Prueba::NoVale));
        assert!(!hay());
    }
}
