//! **Cronogramas y presupuestos de obra en el visor** (puerto de Android
//! v0.181.0, `motor/ObraAPagina.kt`): un Primavera P6 (`.xer`), un MS
//! Project en XML (MSPDI, mirando dentro del `.xml`) o un presupuesto BC3
//! (FIEBDC-3) se leen con `pindesk-cronogramas` y se pasan a una pagina —la
//! Gantt con la EDT; el arbol de capitulos y partidas con sus totales— que
//! se abre en el visor de paginas (`visor_html`), como en Android en el
//! `VisorHtmlActivity`: con el riel (marcador, lapiz, marcos), la luna/sol,
//! exportar (HTML, PDF) y «Abrir con…».
//!
//! **Por que una pagina y no Direct2D**: es lo que hace Android, y el visor
//! de paginas ya trae lo de todos los visores (riel, marcas de texto, tinta,
//! marcos, oscuro, exportar a PDF, pantalla completa). Una Gantt de cientos
//! de filas con sangria, desplazamiento y `<details>` desplegables es una
//! tabla HTML; pintarla a mano en Direct2D seria rehacer un navegador.
//!
//! La pagina vive en la cache (`<raiz>/cache/obra/<huella>/<nombre>.html`),
//! por la ruta, el tamano y la fecha del original, y se lee **en nombre del
//! original** (`pindesk_proyecto::anotado::suplir`): lo anotado va al
//! adjunto del chat y viaja como lo de cualquier documento, y la barra
//! ensena el nombre y el tipo del original.
//!
//! **Los originales de MS Project** (`.mpp` de Project 98 a 2024, `.mpt`,
//! `.mpx`) se leen con la libreria propia `lector-project`
//! (`librerias/lector-project`, enlazada en `pindesk.exe`;
//! `pindesk_cronogramas::lector_project`, ver `docs/lector-project.md`). Si
//! no lo
//! lee (contrasena, version que no conoce, danado), una pagina lo explica y
//! la barra del visor lo abre con su programa (el nombre, «Abrir con…»).
//! El `.xer` y el `.xml` siguen con los lectores propios; solo si estos no
//! pueden, se prueba la libreria.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use pindesk_cronogramas::lector_project::{self, Fallo};
use pindesk_cronogramas::{NoSeLee, Obra};
use pindesk_store::{Catalogo, Idioma, Ubicacion};

/// Cuantas paginas se guardan en la cache (las de los ultimos abiertos).
const EN_CACHE: usize = 8;

/// Si el nombre es de un cronograma o un presupuesto que se lee aqui
/// (tambien los originales de Project: sin la DLL se ofrece «Abrir con…»).
pub fn se_abre(nombre: &str) -> bool {
    pindesk_cronogramas::se_lee(nombre) || lector_project::es_original(nombre)
}

/// Como [`se_abre`], mirando tambien dentro: un `.xml` de MS Project.
pub fn se_abre_fichero(ruta: &Path) -> bool {
    let nombre = pindesk_docs::nombre(ruta);
    se_abre(&nombre) || (pindesk_docs::extension(&nombre) == "xml" && es_xml_de_project(ruta))
}

fn es_xml_de_project(ruta: &Path) -> bool {
    use std::io::Read;
    let Ok(f) = std::fs::File::open(ruta) else {
        return false;
    };
    let mut cabeza = Vec::with_capacity(4096);
    if f.take(4096).read_to_end(&mut cabeza).is_err() {
        return false;
    }
    pindesk_cronogramas::es_xml_de_project(&cabeza)
}

/// Los rotulos de la pagina, del catalogo del usuario.
struct Rotulos<'a>(&'a Catalogo);

impl pindesk_cronogramas::Textos for Rotulos<'_> {
    fn t(&self, clave: &str) -> String {
        self.0.t(clave)
    }

    fn con(&self, clave: &str, variable: &str, valor: &str) -> String {
        let mut args = fluent_bundle::FluentArgs::new();
        args.set(variable, valor.to_string());
        self.0.t_args(clave, &args)
    }

    fn etiqueta(&self) -> String {
        self.0.idioma().etiqueta().to_string()
    }

    fn con_varios(&self, clave: &str, variables: &[(&str, &str)]) -> String {
        let mut args = fluent_bundle::FluentArgs::new();
        for (k, v) in variables {
            args.set(*k, v.to_string());
        }
        self.0.t_args(clave, &args)
    }
}

/// **Abre `ruta`** en el visor de paginas, en su propio hilo. Si no se deja
/// leer, lo dice (sin mandarlo a otro programa: si PinDesk es el que abre los
/// `.xer`, volveria aqui).
pub fn lanzar(idioma: Idioma, ubicacion: &Ubicacion, ruta: &Path) {
    let ruta = ruta.to_path_buf();
    let raiz = ubicacion.raiz().to_path_buf();
    let lanzado = std::thread::Builder::new()
        .name("visor-obra".into())
        .spawn(move || {
            // Cada paso al registro (8-dic-2026): un cuelgue al abrir el
            // cronograma de ejemplo dira donde se paro.
            let t = std::time::Instant::now();
            tracing::info!(ruta = %ruta.display(), "visor de obra: leyendo");
            let textos = Catalogo::nuevo(idioma);
            match pagina(&raiz, &ruta, &textos) {
                Ok(Leido::Pagina(p)) => {
                    tracing::info!(
                        ms = t.elapsed().as_millis() as u64,
                        pagina = %p.display(),
                        "visor de obra: pagina escrita"
                    );
                    pindesk_proyecto::anotado::suplir(&p, &ruta);
                    crate::visor_html::lanzar(idioma, &p);
                    tracing::info!(
                        ms = t.elapsed().as_millis() as u64,
                        "visor de obra: pasada al visor de paginas"
                    );
                }
                Ok(Leido::NoSeLee(e)) => {
                    tracing::info!(?e, ruta = %ruta.display(), "no es un cronograma o presupuesto que se lea");
                    pindesk_shell::dialogo::avisar_al_frente(
                        &textos.t("obra-error-titulo"),
                        &textos.t(e.clave()),
                    );
                }
                Err(e) => {
                    tracing::warn!(?e, ruta = %ruta.display(), "no se pudo preparar la pagina de obra");
                    pindesk_shell::dialogo::avisar_al_frente(
                        &textos.t("obra-error-titulo"),
                        &textos.t("obra-error-leer"),
                    );
                }
            }
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el hilo del visor de obra");
    }
}

/// Donde va la pagina de `original` en la cache.
fn pagina_de(raiz: &Path, original: &Path) -> Option<PathBuf> {
    let clave = crate::plano_cad::clave(original)?;
    let tronco = pindesk_docs::sin_extension(&pindesk_docs::nombre(original));
    Some(
        raiz.join("cache")
            .join("obra")
            .join(clave)
            .join(format!("{tronco}.html")),
    )
}

/// Lo que salio de leer un fichero de obra.
#[derive(Debug)]
enum Leido {
    /// La pagina, en la cache: la Gantt, el presupuesto o, de un original de
    /// Project que la libreria no lee, la que explica por que.
    Pagina(PathBuf),
    /// Un `.xer`, `.xml` o `.bc3` que no se lee (un aviso).
    NoSeLee(NoSeLee),
}

/// **Lee la obra**: el `.xer`, el `.xml` y el `.bc3` con los lectores
/// propios (si el `.xer` o el `.xml` no se dejan, se prueba la libreria);
/// los originales de Project con la libreria. Dentro, por que no.
fn leer_obra(
    bytes: &[u8],
    nombre: &str,
    leer_project: impl Fn(&[u8], &str) -> std::result::Result<pindesk_cronogramas::Proyecto, Fallo>,
) -> std::result::Result<Obra, NoSale> {
    if lector_project::es_original(nombre) {
        return leer_project(bytes, nombre)
            .map(Obra::Cronograma)
            .map_err(NoSale::Project);
    }
    match pindesk_cronogramas::leer(bytes, nombre) {
        Ok(o) => Ok(o),
        Err(e) => {
            let ext = pindesk_docs::extension(nombre);
            if matches!(ext.as_str(), "xer" | "xml")
                && let Ok(p) = leer_project(bytes, nombre)
            {
                tracing::info!(?e, "el lector propio no pudo; lo leyo lector_project");
                return Ok(Obra::Cronograma(p));
            }
            Err(NoSale::Propio(e))
        }
    }
}

/// Por que no se leyo, segun quien lo intento.
#[derive(Debug)]
enum NoSale {
    Propio(NoSeLee),
    Project(Fallo),
}

/// **Lee `original` y escribe su pagina** (fuera, un fallo de disco; dentro,
/// lo leido). Se rehace cada vez —leer es cosa de milisegundos— para que
/// salga en el idioma de ahora, y solo se escribe si cambio.
fn pagina(raiz: &Path, original: &Path, textos: &Catalogo) -> Result<Leido> {
    let bytes = std::fs::read(original).context("no se pudo leer el fichero")?;
    let nombre = pindesk_docs::nombre(original);
    let html = match leer_obra(&bytes, &nombre, lector_project::leer) {
        Ok(obra) => pindesk_cronogramas::pagina(&obra, &Rotulos(textos)),
        Err(NoSale::Propio(e)) => return Ok(Leido::NoSeLee(e)),
        Err(NoSale::Project(Fallo::NoSeLee { codigo, mensaje })) => {
            tracing::info!(codigo, %mensaje, "lector_project no lo lee");
            pindesk_cronogramas::pagina::no_se_lee(&nombre, codigo, &mensaje, &Rotulos(textos))
        }
    };
    let destino = pagina_de(raiz, original).context("sin huella del fichero")?;
    let carpeta = destino.parent().context("sin carpeta")?;
    std::fs::create_dir_all(carpeta)?;
    if std::fs::read_to_string(&destino).ok().as_deref() != Some(html.as_str()) {
        std::fs::write(&destino, html)?;
    }
    if let Some(cache) = carpeta.parent() {
        podar(cache, carpeta);
    }
    Ok(Leido::Pagina(destino))
}

/// Deja en la cache las [`EN_CACHE`] paginas mas nuevas (y siempre la de
/// ahora).
fn podar(cache: &Path, actual: &Path) {
    let Ok(entradas) = std::fs::read_dir(cache) else {
        return;
    };
    let mut carpetas: Vec<(std::time::SystemTime, PathBuf)> = entradas
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p != actual)
        .map(|p| {
            let t = std::fs::metadata(&p)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            (t, p)
        })
        .collect();
    carpetas.sort_by_key(|c| std::cmp::Reverse(c.0));
    for (_, p) in carpetas.into_iter().skip(EN_CACHE.saturating_sub(1)) {
        let _ = std::fs::remove_dir_all(p);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_abren_el_xer_el_bc3_y_el_xml_de_project() {
        assert!(se_abre("Obra Las Palmas.xer"));
        assert!(se_abre("PRESUPUESTO.BC3"));
        // Los originales de Project tambien (con lector_project.dll).
        assert!(se_abre("plan.mpp") && se_abre("PLANTILLA.MPT") && se_abre("viejo.mpx"));
        // Caso negativo: un .xml cualquiera va a lo suyo; un .mpd (la base
        // de datos de Project) no se lee.
        assert!(!se_abre("casa.xml") && !se_abre("plan.mpd"));
        let dir = std::env::temp_dir().join(format!("pindesk-obra-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let project = dir.join("casa.xml");
        std::fs::write(
            &project,
            r#"<?xml version="1.0"?><Project xmlns="http://schemas.microsoft.com/project"><Tasks/></Project>"#,
        )
        .unwrap();
        let otro = dir.join("puntos.xml");
        std::fs::write(&otro, r#"<?xml version="1.0"?><LandXML/>"#).unwrap();
        assert!(se_abre_fichero(&project));
        assert!(!se_abre_fichero(&otro));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn la_pagina_va_a_la_cache_y_se_poda() {
        let raiz = std::env::temp_dir().join(format!("pindesk-obra-cache-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        let bc3 = raiz.join("vivienda.bc3");
        std::fs::write(
            &bc3,
            "~V|X|FIEBDC-3/2016|X||ANSI|\r\n~C|O##||Obra|||0|\r\n~C|01#||Cap|||0|\r\n~C|P1|m|Partida|10||0|\r\n~D|O##|01#\\1\\1\\|\r\n~D|01#|P1\\1\\3\\|\r\n",
        )
        .unwrap();
        let textos = Catalogo::nuevo(Idioma::Espanol);
        let Leido::Pagina(p) = pagina(&raiz, &bc3, &textos).unwrap() else {
            panic!("no salio la pagina");
        };
        assert!(p.starts_with(raiz.join("cache").join("obra")));
        assert_eq!(pindesk_docs::nombre(&p), "vivienda.html");
        let html = std::fs::read_to_string(&p).unwrap();
        assert!(html.contains("Partida") && html.contains("30.00"), "{html}");
        // La pagina rehecha, con su dia y su noche, y las claves de varias
        // variables con Fluent (ni una clave a la vista).
        assert!(pindesk_cronogramas::pagina::tiene_tema(&html));
        assert!(!html.contains("obra-k-"), "{html}");
        // Caso negativo: lo que no se lee no deja pagina.
        let roto = raiz.join("roto.bc3");
        std::fs::write(&roto, "~V|X||||ANSI|\r\n").unwrap();
        assert!(matches!(
            pagina(&raiz, &roto, &textos),
            Ok(Leido::NoSeLee(NoSeLee::Bc3SinRaiz))
        ));
        // Un .mpp que no es de Project: la pagina que explica por que no se
        // lee.
        let mpp = raiz.join("plan.mpp");
        std::fs::write(&mpp, b"no es un plan").unwrap();
        match pagina(&raiz, &mpp, &textos).unwrap() {
            Leido::Pagina(p) => {
                let html = std::fs::read_to_string(p).unwrap();
                assert!(html.contains(&textos.t("obra-mpp-no-se-lee")), "{html}");
            }
            otro => panic!("{otro:?}"),
        }
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn los_originales_van_a_la_libreria_y_el_xer_roto_la_prueba() {
        let gantt = |_: &[u8], n: &str| {
            Ok(pindesk_cronogramas::Proyecto {
                nombre: n.to_string(),
                tareas: Vec::new(),
                origen: pindesk_cronogramas::cronograma::Origen::MsProjectMpp,
                libres: None,
            })
        };
        let sin = |_: &[u8], _: &str| {
            Err(Fallo::NoSeLee {
                codigo: lector_project::codigo::ES,
                mensaje: String::new(),
            })
        };
        assert!(matches!(
            leer_obra(b"", "plan.mpp", gantt),
            Ok(Obra::Cronograma(p)) if p.nombre == "plan.mpp"
        ));
        assert!(matches!(
            leer_obra(b"", "plan.mpp", sin),
            Err(NoSale::Project(Fallo::NoSeLee { .. }))
        ));
        // Un .xer que el lector propio no lee: la libreria, si puede.
        assert!(matches!(
            leer_obra(b"ERMHDR\n", "x.xer", gantt),
            Ok(Obra::Cronograma(_))
        ));
        // Caso negativo: si tampoco, el error del propio; un .bc3 nunca va a
        // la libreria.
        assert!(matches!(
            leer_obra(b"ERMHDR\n", "x.xer", sin),
            Err(NoSale::Propio(NoSeLee::XerSinTareas))
        ));
        assert!(matches!(
            leer_obra(b"~V|X||||ANSI|\n", "x.bc3", gantt),
            Err(NoSale::Propio(NoSeLee::Bc3SinRaiz))
        ));
    }
}
