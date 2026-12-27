//! **La galeria de capturas que viaja**, del lado de Linux: la misma copia
//! que el Mac de `sincronizar/galeria.rs` de Windows, sobre los mismos
//! ficheros (`<datos>/capturas/`, `capturas-caducidad.json` y la papelera de
//! PinDesk). Las reglas son las de Android y viven en
//! `pindesk_sincro::galeria`; aqui solo se lee y se escribe.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use pindesk_sincro::galeria::{Caducidad, CapturasDelAparato, Entrada, Local};
use pindesk_sincro::protocolo::Resultado;
use pindesk_store::{Ubicacion, ajustes};

/// Lo que cuenta como captura en la carpeta (las de Windows).
const EXTENSIONES: [&str; 7] = ["png", "jpg", "jpeg", "bmp", "gif", "webp", "mp4"];
const FICHERO_CADUCIDAD: &str = "capturas-caducidad.json";
const DIAS_POR_OMISION: i64 = 7;
/// Leer, cambiar y escribir el registro de uno en uno.
static CERROJO: Mutex<()> = Mutex::new(());

/// Una captura de la carpeta.
struct Fichero {
    nombre: String,
    cuando: i64,
    bytes: u64,
}

/// Las capturas de este aparato, sobre la raiz de sus datos.
pub(crate) struct CapturasDeLinux {
    raiz: PathBuf,
}

impl CapturasDeLinux {
    pub(crate) fn nuevas(raiz: &Path) -> CapturasDeLinux {
        CapturasDeLinux {
            raiz: raiz.to_path_buf(),
        }
    }

    fn carpeta(&self) -> PathBuf {
        self.raiz.join("capturas")
    }
}

/// Donde se escribe una captura mientras llega: fuera de lo que lista la
/// galeria (su extension no es de captura), para que no se vea a medias.
fn ruta_llegando(carpeta: &Path, nombre: &str) -> PathBuf {
    carpeta.join(format!(".{nombre}.llegando"))
}

impl CapturasDelAparato for CapturasDeLinux {
    fn raiz(&self) -> PathBuf {
        self.raiz.clone()
    }

    fn listar(&self) -> Option<Vec<Local>> {
        let carpeta = self.carpeta();
        // Sin carpeta aun no se capturo nada: «ninguna». Pero si esta y no se
        // puede leer, NO es «ninguna»: dar la lista vacia marcaria como
        // quitadas a mano todas las que habia y se irian de los demas.
        if carpeta.exists() && std::fs::read_dir(&carpeta).is_err() {
            return None;
        }
        Some(
            listar(&carpeta)
                .into_iter()
                .map(|e| Local {
                    texto: texto_guardado(&self.raiz, &carpeta.join(&e.nombre)),
                    cuando: e.cuando,
                    bytes: e.bytes as i64,
                    mime: pindesk_sincro::al_lienzo::mime_de(&e.nombre).to_string(),
                    nombre: e.nombre,
                })
                .collect(),
        )
    }

    fn abrir(&self, nombre: &str) -> Option<PathBuf> {
        Some(self.carpeta().join(nombre)).filter(|r| r.is_file())
    }

    fn guardar(
        &self,
        e: &Entrada,
        escribir: &mut dyn FnMut(&mut dyn Write) -> Resultado<bool>,
    ) -> Resultado<bool> {
        let carpeta = self.carpeta();
        std::fs::create_dir_all(&carpeta)?;
        let tmp = ruta_llegando(&carpeta, &e.nombre);
        let hecho = (|| -> Resultado<bool> {
            let mut f = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
            if !escribir(&mut f)? {
                return Ok(false);
            }
            let f = f.into_inner().map_err(|e| e.into_error())?;
            // **Con la hora de cuando se hizo**, no la de ahora: la galeria
            // agrupa por dia con la fecha del fichero.
            if e.cuando > 0 {
                f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_millis(e.cuando as u64))?;
            }
            drop(f);
            let ruta = carpeta.join(&e.nombre);
            std::fs::rename(&tmp, &ruta)?;
            // Su texto, si lo trae (Windows lo lee con su OCR): asi se
            // encuentra al buscar sin volver a leerla.
            if !e.texto.is_empty() {
                let _ = guardar_texto(&self.raiz, &ruta, &e.texto);
            }
            Ok(true)
        })();
        if !matches!(hecho, Ok(true)) {
            let _ = std::fs::remove_file(&tmp);
        }
        hecho
    }

    fn apuntar_texto(&self, nombre: &str, texto: &str) {
        let ruta = self.carpeta().join(nombre);
        if ruta.is_file() {
            let _ = guardar_texto(&self.raiz, &ruta, texto);
        }
    }

    fn tirar(&self, nombres: &[String]) {
        let ahora = pindesk_sistema::entorno::ahora_utc_ms();
        for n in nombres {
            let ruta = self.carpeta().join(n);
            if ruta.is_file() {
                // Como el «Borrar» de la galeria: a la papelera de PixPin.
                let _ = a_la_papelera(&self.raiz, &ruta, ahora);
            }
        }
    }

    fn dias(&self) -> i64 {
        ajustes::cargar(&Ubicacion::Instalado {
            raiz: self.raiz.clone(),
        })
        .map(|a| i64::from(a.capturas.dias_caducidad))
        .unwrap_or(DIAS_POR_OMISION)
    }

    fn caducidad(&self, ahora: i64) -> Caducidad {
        leer_registro(&self.raiz, ahora)
    }

    fn cambiar_caducidad(
        &self,
        ahora: i64,
        f: &mut dyn FnMut(&mut Caducidad),
    ) -> std::io::Result<()> {
        cambiar_registro(&self.raiz, ahora, |r| f(r)).map(|_| ())
    }
}

/// Si un nombre es de los que lista la galeria (por su extension).
fn es_captura(nombre: &str) -> bool {
    Path::new(nombre)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONES.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

fn ms_de(t: SystemTime) -> i64 {
    t.duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Las capturas de `carpeta`, la mas nueva primero (a igual hora, por
/// nombre al reves), como `galeria_capturas::listar`. Una carpeta que no
/// existe es una lista vacia. Un fichero vacio es una captura escribiendose:
/// no sale.
fn listar(carpeta: &Path) -> Vec<Fichero> {
    let Ok(lista) = std::fs::read_dir(carpeta) else {
        return Vec::new();
    };
    let mut v: Vec<Fichero> = lista
        .flatten()
        .filter_map(|e| {
            let nombre = e.file_name().to_string_lossy().into_owned();
            let meta = e.metadata().ok()?;
            (meta.is_file() && meta.len() > 0 && es_captura(&nombre)).then(|| Fichero {
                cuando: meta.modified().map(ms_de).unwrap_or(0),
                bytes: meta.len(),
                nombre,
            })
        })
        .collect();
    v.sort_by(|a, b| {
        b.cuando
            .cmp(&a.cuando)
            .then_with(|| b.nombre.cmp(&a.nombre))
    });
    v
}

fn ruta_del_registro(raiz: &Path) -> PathBuf {
    raiz.join(FICHERO_CADUCIDAD)
}

/// Lee el registro; si no esta (la primera vez) lo crea con `desde = ahora`
/// y lo escribe en el acto. Quien llama tiene el cerrojo.
fn leer_sin_cerrojo(raiz: &Path, ahora: i64) -> Caducidad {
    let ruta = ruta_del_registro(raiz);
    if let Ok(texto) = std::fs::read_to_string(&ruta)
        && let Ok(r) = serde_json::from_str::<Caducidad>(&texto)
    {
        return r;
    }
    let nuevo = Caducidad {
        desde: ahora,
        ..Default::default()
    };
    if ruta.exists() {
        // Estaba pero no se entiende: se aparta, no se pisa a ciegas.
        let _ = std::fs::rename(
            &ruta,
            raiz.join(format!("{FICHERO_CADUCIDAD}.roto-{ahora}")),
        );
    }
    let _ = escribir(raiz, &nuevo);
    nuevo
}

fn escribir(raiz: &Path, r: &Caducidad) -> std::io::Result<()> {
    let ruta = ruta_del_registro(raiz);
    let tmp = ruta.with_extension("json.tmp");
    std::fs::write(
        &tmp,
        serde_json::to_vec_pretty(r).map_err(std::io::Error::other)?,
    )?;
    std::fs::rename(&tmp, &ruta)
}

/// El registro de caducidad (creandolo si no esta).
fn leer_registro(raiz: &Path, ahora: i64) -> Caducidad {
    let _c = CERROJO.lock().unwrap_or_else(|e| e.into_inner());
    leer_sin_cerrojo(raiz, ahora)
}

/// Cambia el registro con el cerrojo cogido y lo escribe.
fn cambiar_registro(
    raiz: &Path,
    ahora: i64,
    f: impl FnOnce(&mut Caducidad),
) -> std::io::Result<Caducidad> {
    let _c = CERROJO.lock().unwrap_or_else(|e| e.into_inner());
    let mut r = leer_sin_cerrojo(raiz, ahora);
    f(&mut r);
    escribir(raiz, &r)?;
    Ok(r)
}

/// Lleva `ruta` a `papelera/capturas/`; si ya hay una con ese nombre, la
/// nueva lleva la hora delante (`galeria_capturas::a_la_papelera`).
fn a_la_papelera(raiz: &Path, ruta: &Path, ahora: i64) -> std::io::Result<PathBuf> {
    let dir = raiz.join("papelera").join("capturas");
    std::fs::create_dir_all(&dir)?;
    let nombre = ruta
        .file_name()
        .ok_or_else(|| std::io::Error::other("sin nombre"))?;
    let mut destino = dir.join(nombre);
    if destino.exists() {
        destino = dir.join(format!("{ahora}-{}", nombre.to_string_lossy()));
    }
    std::fs::rename(ruta, &destino)?;
    Ok(destino)
}

/// Donde se guarda el texto ya leido de una captura (el OCR de Vision):
/// `<datos>/cache/galeria/<nombre>-<segundos>-<bytes>.txt`, el mismo nombre
/// que la miniatura de Windows (`ruta_en_cache`): si la captura cambia,
/// cambia el nombre y se vuelve a leer.
fn ruta_del_texto(raiz: &Path, e: &Fichero) -> PathBuf {
    let base = Path::new(&e.nombre)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    raiz.join("cache").join("galeria").join(format!(
        "{base}-{}-{}.txt",
        e.cuando.div_euclid(1000),
        e.bytes
    ))
}

/// El texto ya leido de la captura `ruta` (vacio si no se leyo): lo que
/// viaja en su entrada de la galeria (`Entrada::texto` de la sincro).
fn texto_guardado(raiz: &Path, ruta: &Path) -> String {
    entrada_de_fichero(ruta)
        .and_then(|e| std::fs::read_to_string(ruta_del_texto(raiz, &e)).ok())
        .unwrap_or_default()
}

/// Apunta el texto de la captura `ruta`, llegado de otro aparato, donde lo
/// busca la galeria (como si lo hubiera leido Vision aqui).
fn guardar_texto(raiz: &Path, ruta: &Path, texto: &str) -> std::io::Result<PathBuf> {
    let Some(e) = entrada_de_fichero(ruta) else {
        return Err(std::io::Error::other("sin la captura"));
    };
    let destino = ruta_del_texto(raiz, &e);
    if let Some(p) = destino.parent() {
        std::fs::create_dir_all(p)?;
    }
    std::fs::write(&destino, texto)?;
    Ok(destino)
}

fn entrada_de_fichero(ruta: &Path) -> Option<Fichero> {
    let meta = std::fs::metadata(ruta).ok()?;
    Some(Fichero {
        cuando: meta.modified().map(ms_de).unwrap_or(0),
        bytes: meta.len(),
        nombre: ruta.file_name()?.to_string_lossy().into_owned(),
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn temporal(etiqueta: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "pindesk-galeria-linux-{etiqueta}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn una_captura_que_llega_se_guarda_con_la_fecha_de_cuando_se_hizo() {
        let raiz = temporal("llega");
        let c = CapturasDeLinux::nuevas(&raiz);
        assert_eq!(c.listar(), Some(Vec::new()), "sin carpeta: ninguna");
        let mut e = Entrada::nueva("PixPin_20261005_101500.png", 1_791_000_000_000);
        e.mime = "image/png".into();
        let entera = c
            .guardar(&e, &mut |w| {
                w.write_all(b"\x89PNG datos").unwrap();
                Ok(true)
            })
            .unwrap();
        assert!(entera);
        let l = c.listar().unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].nombre, "PixPin_20261005_101500.png");
        assert_eq!(l[0].cuando, 1_791_000_000_000);
        assert_eq!(l[0].mime, "image/png");
        assert!(c.abrir("PixPin_20261005_101500.png").is_some());
        assert_eq!(c.dias(), DIAS_POR_OMISION);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn caso_negativo_una_que_no_llego_entera_no_deja_nada() {
        let raiz = temporal("rota");
        let c = CapturasDeLinux::nuevas(&raiz);
        let e = Entrada::nueva("a.png", 5);
        let entera = c
            .guardar(&e, &mut |w| {
                w.write_all(b"medio").unwrap();
                Ok(false)
            })
            .unwrap();
        assert!(!entera);
        assert!(c.listar().unwrap().is_empty());
        let carpeta = raiz.join("capturas");
        assert_eq!(std::fs::read_dir(&carpeta).unwrap().count(), 0);
        assert!(
            c.guardar(&e, &mut |_| Err(
                pindesk_sincro::protocolo::ErrorSincro::Protocolo("cortado".into())
            ))
            .is_err()
        );
        assert_eq!(std::fs::read_dir(&carpeta).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn lo_quitado_en_otro_va_a_la_papelera_de_pixpin_y_lo_acordado_al_registro() {
        let raiz = temporal("tirar");
        let c = CapturasDeLinux::nuevas(&raiz);
        let carpeta = raiz.join("capturas");
        std::fs::create_dir_all(&carpeta).unwrap();
        std::fs::write(carpeta.join("a.png"), b"x").unwrap();
        c.tirar(&["a.png".to_string()]);
        assert!(!carpeta.join("a.png").exists());
        assert!(
            raiz.join("papelera")
                .join("capturas")
                .join("a.png")
                .exists()
        );
        c.cambiar_caducidad(7, &mut |r| {
            r.fijadas.insert("b.png".into(), 99);
        })
        .unwrap();
        assert_eq!(c.caducidad(7).fijadas.get("b.png"), Some(&99));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn el_texto_de_una_captura_viaja_al_llegar_y_al_listar() {
        let raiz = temporal("texto");
        let c = CapturasDeLinux::nuevas(&raiz);
        let mut e = Entrada::nueva("PixPin_20261017_090000.png", 1_791_000_000_000);
        e.texto = "Factura 123".into();
        c.guardar(&e, &mut |w| {
            w.write_all(b"\x89PNG").unwrap();
            Ok(true)
        })
        .unwrap();
        // Llego con su texto (el OCR de Windows): ya se sabe aqui.
        assert_eq!(c.listar().unwrap()[0].texto, "Factura 123");
        // Y el que llega despues para una que ya estaba, se apunta.
        let mut b = Entrada::nueva("b.png", 1_791_000_000_000);
        b.mime = "image/png".into();
        c.guardar(&b, &mut |w| {
            w.write_all(b"\x89PNG b").unwrap();
            Ok(true)
        })
        .unwrap();
        let sin = c.listar().unwrap();
        assert!(
            sin.iter()
                .find(|l| l.nombre == "b.png")
                .unwrap()
                .texto
                .is_empty()
        );
        c.apuntar_texto("b.png", "hola");
        let con = c.listar().unwrap();
        assert_eq!(
            con.iter().find(|l| l.nombre == "b.png").unwrap().texto,
            "hola"
        );
        // Caso negativo: una que no esta no deja texto suelto.
        c.apuntar_texto("no-esta.png", "x");
        assert!(!raiz.join("cache/galeria").join("no-esta").exists());
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
