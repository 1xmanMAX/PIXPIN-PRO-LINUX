//! **La ficha de un Revit** (9-nov-2026): su version, si es un proyecto o
//! una familia, la categoria de la familia y el nombre del proyecto, sin
//! abrir el modelo (`pindesk_bim::revit::ficha`, el nivel 1 de lector-rvt:
//! milisegundos y pocos megas aun con un proyecto de cientos).
//!
//! La usan:
//! - la fila del archivo en la burbuja, que dice «Revit 2024 · Obra» detras
//!   del peso, y su previa en la ficha del chat;
//! - el visor 3D (`modelo_bim`), que lo dice mientras abre y avisa antes de
//!   convertir si la version no es de las que se leen.
//!
//! **Sin la miniatura que guarda Revit** (15-nov-2026, el usuario: «los
//! logos de todos los archivos tienen que ser el de su extension, como el de
//! Revit el .rvt, no un plano que lleva dentro»): un Revit se ensena con su
//! logo (`pindesk_ui::logo_de_tipo`), asi que ya no se saca su PNG a la
//! carpeta temporal.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pindesk_bim::revit::Ficha;
use pindesk_store::Catalogo;

/// Lo que se sabe de un Revit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Datos {
    pub ficha: Ficha,
}

/// La version de un archivo: si cambia, se vuelve a leer.
type Firma = (u64, Option<std::time::SystemTime>);

/// Lo leido, por ruta. Lo piden el hilo de la ventana y el de las
/// miniaturas.
static LEIDAS: Mutex<Option<HashMap<PathBuf, (Firma, Option<Arc<Datos>>)>>> = Mutex::new(None);

/// Cuantas fichas se recuerdan: de sobra para los chats que se miran.
const RECORDADAS: usize = 512;

/// Si es un Revit que PinDesk abre: un proyecto (`.rvt`) o una familia
/// (`.rfa`).
pub fn es_revit(ruta: &Path) -> bool {
    pindesk_bim::revit::es_revit(ruta)
}

/// La ficha de un Revit (`None` si no es un Revit, no esta o no se pudo
/// leer). La primera vez lee el archivo; luego, de memoria, mientras no
/// cambie.
pub fn de(ruta: &Path) -> Option<Arc<Datos>> {
    if !es_revit(ruta) {
        return None;
    }
    let meta = std::fs::metadata(ruta).ok()?;
    let firma: Firma = (meta.len(), meta.modified().ok());
    if let Ok(g) = LEIDAS.lock()
        && let Some((f, d)) = g.as_ref().and_then(|m| m.get(ruta))
        && *f == firma
    {
        return d.clone();
    }
    let datos = match pindesk_bim::revit::ficha(ruta) {
        Ok(ficha) => Some(Arc::new(Datos { ficha })),
        Err(e) => {
            tracing::info!(%e, ruta = %ruta.display(), "revit: sin ficha");
            None
        }
    };
    if let Ok(mut g) = LEIDAS.lock() {
        let m = g.get_or_insert_with(HashMap::new);
        if m.len() >= RECORDADAS {
            m.clear();
        }
        m.insert(ruta.to_path_buf(), (firma, datos.clone()));
    }
    datos
}

/// **Olvida lo leido** (falta memoria, `pindesk_nivel::presion`): se vuelve
/// a leer de cada archivo al pedirlo.
pub fn vaciar() {
    if let Ok(mut g) = LEIDAS.lock() {
        *g = None;
    }
}

/// «Revit 2024» o «Familia de Revit 2024» (sin la version si no se supo).
pub fn version(f: &Ficha, t: &Catalogo) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    // Como texto: un año no lleva separador de miles.
    args.set("version", f.version.to_string());
    match (f.familia, f.version) {
        (false, 0) => t.t("revit-sin-version"),
        (true, 0) => t.t("revit-familia-sin-version"),
        (false, _) => t.t_args("revit-version", &args),
        (true, _) => t.t_args("revit-familia", &args),
    }
}

/// El renglon de la ficha: la version y la categoria (una familia) o el
/// proyecto, separados por «·». «Revit 2024 · Obra» o «Familia de Revit
/// 2023 · Furniture».
pub fn detalle(f: &Ficha, t: &Catalogo) -> String {
    let mut partes = vec![version(f, t)];
    let extra = if f.familia {
        f.categoria.as_deref()
    } else {
        f.proyecto.as_deref()
    };
    if let Some(x) = extra.map(str::trim).filter(|x| !x.is_empty()) {
        partes.push(x.to_string());
    }
    partes.join(" · ")
}

/// El aviso de antes de convertir, si lector-rvt no lee el modelo de esa
/// version (o no se supo cual es).
pub fn aviso_de_version(f: &Ficha, t: &Catalogo) -> Option<String> {
    if f.soportada() {
        return None;
    }
    let (desde, hasta) = pindesk_bim::revit::versiones_soportadas();
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("version", version(f, t));
    args.set("desde", desde.to_string());
    args.set("hasta", hasta.to_string());
    Some(t.t_args("revit-no-soportada", &args))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_store::Idioma;

    fn ficha(version: u32, familia: bool) -> Ficha {
        Ficha {
            version,
            familia,
            categoria: Some("Furniture".into()),
            proyecto: Some("Casa Lopez".into()),
            ..Default::default()
        }
    }

    #[test]
    fn el_renglon_dice_la_version_y_el_proyecto_o_la_categoria() {
        let t = Catalogo::nuevo(Idioma::Espanol);
        assert_eq!(detalle(&ficha(2024, false), &t), "Revit 2024 · Casa Lopez");
        assert_eq!(
            detalle(&ficha(2023, true), &t),
            "Familia de Revit 2023 · Furniture"
        );
        // Sin version conocida, sin numero; sin proyecto, solo la version.
        let mut f = ficha(0, false);
        f.proyecto = None;
        assert_eq!(detalle(&f, &t), t.t("revit-sin-version"));
        assert!(!detalle(&f, &t).contains('0'));
    }

    #[test]
    fn avisa_solo_si_la_version_no_se_lee() {
        let t = Catalogo::nuevo(Idioma::Espanol);
        assert_eq!(aviso_de_version(&ficha(2024, false), &t), None);
        assert_eq!(aviso_de_version(&ficha(2016, true), &t), None);
        let a = aviso_de_version(&ficha(2013, true), &t).unwrap();
        assert!(
            a.contains("2013") && a.contains("2016") && a.contains("2027"),
            "{a}"
        );
        // Una version desconocida tambien avisa.
        assert!(aviso_de_version(&ficha(0, false), &t).is_some());
    }

    #[test]
    fn un_revit_da_su_ficha_sin_sacar_su_miniatura() {
        let dir =
            std::env::temp_dir().join(format!("pixpin-ficha-revit-mesa-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let ruta = dir.join("mesa.rfa");
        // La familia sintetica de lector-rvt: Revit 2024, «mesa», muebles,
        // con miniatura.
        std::fs::write(&ruta, lector_rvt::sintetico::revit_sintetico()).unwrap();
        let d = de(&ruta).expect("un Revit");
        assert_eq!(d.ficha.version, 2024);
        assert!(d.ficha.familia && d.ficha.compartido);
        assert_eq!(d.ficha.categoria.as_deref(), Some("Furniture"));
        assert!(d.ficha.soportada());
        // La segunda vez, de memoria: lo mismo.
        assert_eq!(de(&ruta), Some(d.clone()));
        let t = Catalogo::nuevo(Idioma::Espanol);
        assert_eq!(detalle(&d.ficha, &t), "Familia de Revit 2024 · Furniture");
        // Caso negativo: si el archivo cambia, se lee otra vez (y ya no es
        // un Revit).
        std::fs::write(&ruta, b"ya no").unwrap();
        assert_eq!(de(&ruta), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lo_que_no_es_un_revit_no_tiene_ficha() {
        assert!(es_revit(Path::new("a.RVT")) && es_revit(Path::new("b.rfa")));
        assert!(!es_revit(Path::new("c.ifc")) && !es_revit(Path::new("d.rte")));
        assert_eq!(de(Path::new("no-existe.rvt")), None);
        // Un .rvt que no es un Revit: sin ficha, y se recuerda sin romper.
        let dir = std::env::temp_dir().join(format!("pixpin-ficha-revit-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let falso = dir.join("falso.rvt");
        std::fs::write(&falso, b"no soy un revit").unwrap();
        assert_eq!(de(&falso), None);
        assert_eq!(de(&falso), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
