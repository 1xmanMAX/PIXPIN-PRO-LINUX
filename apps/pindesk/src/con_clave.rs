//! **Los archivos con contrasena en la aplicacion** (Android 0.210:
//! `PuertaConClave.kt`, `ArchivosConClave.kt`, `ClavesRecordadas.kt`).
//!
//! El descifrado y la vida de la copia en claro son de
//! `pindesk_conclave::archivos` (portable); aqui va lo de Windows:
//!
//! - la **carpeta de las copias** (`%LOCALAPPDATA%\PinDesk\con-clave`: privada
//!   del usuario, fuera de lo que se sincroniza, se empaqueta o se comparte),
//!   que se vacia al arrancar ([`limpiar_al_arrancar`]);
//! - **la puerta de un visor** ([`puerta`]): mira si el archivo tiene
//!   contrasena; si la tiene, la pide con el dialogo pintado de
//!   [`crate::pedir_clave`] (con «la contrasena no es correcta» para volver
//!   a probar) y devuelve una [`Guardia`] que, al soltarse cuando el
//!   visor se cierra, borra la copia en claro;
//! - **«Recordar en este equipo»** (apagado): la contrasena cifrada con
//!   DPAPI del usuario (`pindesk_ia::nube::claves`, como las claves de la
//!   nube), por la huella del archivo, en `%LOCALAPPDATA%\PinDesk\claves-de-archivos`.
//!   Solo si se marca, como en Android. Nunca va a un registro ni al asistente.

use std::path::{Path, PathBuf};

use pindesk_conclave::Porque;
use pindesk_conclave::archivos::{self, Examen, Resultado};
use pindesk_store::Catalogo;

/// La carpeta de las copias en claro.
pub fn carpeta() -> PathBuf {
    pindesk_sistema::nombre::carpeta_local()
        .unwrap_or_else(|| std::env::temp_dir().join("PinDesk"))
        .join("con-clave")
}

/// Al arrancar (solo la instancia principal): lo que quedo de un cierre a la
/// fuerza.
pub fn limpiar_al_arrancar() {
    archivos::limpiar(&carpeta());
}

/// **Si `ruta` va con contrasena**: abierta ahora en PinDesk (su copia en
/// claro existe) o cerrada y pidiendola. Para lo que no debe hacerse con un
/// archivo asi (pasarlo a proyecto, indexarlo).
pub fn con_clave(ruta: &Path) -> bool {
    archivos::esta(ruta) || archivos::tiene_clave(ruta)
}

/// **Lo que se le dice al asistente** si quiere leer un archivo con
/// contrasena que no esta abierto: que pida al usuario abrirlo en PinDesk.
pub fn para_el_asistente(ruta: &Path) -> Result<(), String> {
    if !archivos::esta(ruta) && archivos::tiene_clave(ruta) {
        return Err(archivos::PARA_EL_ASISTENTE.to_string());
    }
    Ok(())
}

/// **Por que no se abre un PDF** que el lector no pudo pintar: con
/// contrasena o danado, que son cosas distintas.
pub fn por_que_no_se_abre(ruta: &Path, textos: &Catalogo) -> String {
    tracing::debug!(esquema = %archivos::describir(ruta), "PDF que no se abre");
    match archivos::por_que_no_se_abre(ruta) {
        archivos::NoAbre::ConClave => textos.t("pdf-no-abre-con-clave"),
        archivos::NoAbre::Danado => textos.t("pdf-no-abre-danado"),
    }
}

/// Mientras vive, el visor tiene abierta la copia en claro de su archivo;
/// al soltarse (el visor se cierra) la copia se borra si ya no la usa nadie.
pub struct Guardia {
    ruta: PathBuf,
    /// `false` si el archivo no tenia contrasena: no hay nada que borrar.
    con_copia: bool,
}

impl Drop for Guardia {
    fn drop(&mut self) {
        if !self.con_copia {
            return;
        }
        let copia = archivos::legible(&self.ruta);
        if archivos::cerrar(&self.ruta) {
            // Las vistas previas que se pintaron de la copia, tambien fuera.
            borrar_previas(&self.ruta);
            // Windows no deja borrar un fichero abierto: si el hilo que
            // pintaba las hojas aun lo tiene, se reintenta un rato. Lo que
            // aun asi quede, se borra al arrancar.
            if copia.exists() {
                let _ = std::thread::Builder::new()
                    .name("con-clave-borrar".into())
                    .spawn(move || {
                        for _ in 0..40 {
                            std::thread::sleep(std::time::Duration::from_millis(250));
                            if std::fs::remove_file(&copia).is_ok() || !copia.exists() {
                                return;
                            }
                        }
                    });
            }
            tracing::debug!("con contrasena: copia en claro borrada al cerrar");
        }
    }
}

/// **Otro visor ya tiene abierto este archivo con su contrasena**: se usa la
/// misma copia sin volver a preguntar. Se llama en el hilo que lanza el
/// visor, antes de lanzarlo, para que la copia no se borre entre medias.
pub fn retener(ruta: &Path) -> Option<Guardia> {
    archivos::retener(ruta).then(|| Guardia {
        ruta: ruta.to_path_buf(),
        con_copia: true,
    })
}

/// **La puerta de un visor**: antes de ensenar `ruta`, mira si tiene
/// contrasena. Sin ella, pasa al momento. Con ella, la de «Recordar» si la
/// hay y sigue valiendo, o el dialogo. `None` si se cancelo o no se puede
/// abrir (y ya se dijo por que). Trabajo de disco: en el hilo del visor.
pub fn puerta(ruta: &Path, textos: &Catalogo) -> Option<Guardia> {
    if let Some(g) = retener(ruta) {
        return Some(g);
    }
    let abierta = || Guardia {
        ruta: ruta.to_path_buf(),
        con_copia: true,
    };
    match archivos::examinar(ruta) {
        Examen::Plano => Some(Guardia {
            ruta: ruta.to_path_buf(),
            con_copia: false,
        }),
        Examen::AbreSolo => match archivos::abrir(ruta, "", &carpeta()) {
            Resultado::Abierto => Some(abierta()),
            Resultado::ClaveMala => {
                avisar(ruta, textos, Porque::NoSePuede);
                None
            }
            Resultado::NoSePuede(p) => {
                avisar(ruta, textos, p);
                None
            }
        },
        Examen::PideClave => {
            if abrir_con_la_recordada(ruta) {
                return Some(abierta());
            }
            let pedido = crate::pedir_clave::Pedido {
                titulo: textos.t("clave-titulo"),
                subtitulo: textos.t("clave-subtitulo"),
                nombre: pindesk_docs::nombre(ruta),
                contrasena: textos.t("clave-contrasena"),
                mostrar: textos.t("clave-mostrar"),
                recordar: textos.t("clave-recordar"),
                abrir: textos.t("clave-abrir"),
                cancelar: textos.t("clave-cancelar"),
                mala: textos.t("clave-mala"),
                abriendo: textos.t("clave-abriendo"),
                mayusculas: textos.t("clave-mayusculas"),
            };
            let mut porque = None;
            let abierto =
                crate::pedir_clave::pedir(&pedido, &mut |clave, recordar| match archivos::abrir(
                    ruta,
                    clave,
                    &carpeta(),
                ) {
                    Resultado::Abierto => {
                        if recordar {
                            recordar_clave(ruta, clave);
                        }
                        crate::pedir_clave::Intento::Abierto
                    }
                    Resultado::ClaveMala => crate::pedir_clave::Intento::Mala,
                    Resultado::NoSePuede(p) => {
                        porque = Some(p);
                        crate::pedir_clave::Intento::Fin
                    }
                });
            if let Some(p) = porque {
                avisar(ruta, textos, p);
            }
            abierto.then(abierta)
        }
        Examen::NoSePuede(p) => {
            avisar(ruta, textos, p);
            None
        }
    }
}

fn avisar(ruta: &Path, textos: &Catalogo, p: Porque) {
    tracing::info!(?p, esquema = %archivos::describir(ruta), "con contrasena: no se abre");
    pindesk_shell::dialogo::avisar_al_frente(
        &pindesk_docs::nombre(ruta),
        &textos.t(p.clave_de_texto()),
    );
}

// ---------------------------------------------------------------------------
// Las vistas previas pintadas de una copia en claro

/// **Donde se guarda la vista previa** de una pagina de un archivo con
/// contrasena abierto: en la carpeta de las copias (que se vacia al cerrar y
/// al arrancar), nunca en la cache del proyecto, que se queda.
pub fn previa_en_claro(ruta: &Path, pagina: u32, ancho: u32) -> PathBuf {
    carpeta().join(format!(
        "{}-p{pagina}-w{ancho}.png",
        prefijo_de_previas(ruta)
    ))
}

fn prefijo_de_previas(ruta: &Path) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    ruta.to_string_lossy().to_lowercase().hash(&mut h);
    format!("previa-{:016x}", h.finish())
}

fn borrar_previas(ruta: &Path) {
    let prefijo = prefijo_de_previas(ruta);
    if let Ok(l) = std::fs::read_dir(carpeta()) {
        for e in l.flatten() {
            if e.file_name().to_string_lossy().starts_with(&prefijo) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// **La hoja con el candado** a `ancho`, en PNG, para la vista previa de un
/// PDF con contrasena que no esta abierto. No dice nada del archivo, asi que
/// se guarda una vez por ancho en la cache.
pub fn candado_png(cache: &Path, ancho: u32) -> Option<(PathBuf, u32, u32)> {
    let destino = cache.join(format!("candado-w{ancho}.png"));
    if let Ok((w, h)) = pindesk_codec::imagen::medidas(&destino)
        && w > 0
    {
        return Some((destino, w, h));
    }
    let (w, h, pixeles) = pindesk_conclave::candado::hoja(ancho);
    let png = pindesk_codec::codificar_png(&pindesk_codec::ImagenRgba {
        ancho: w,
        alto: h,
        pixeles,
    })
    .ok()?;
    std::fs::create_dir_all(cache).ok()?;
    let temporal = destino.with_extension("png.tmp");
    std::fs::write(&temporal, png).ok()?;
    std::fs::rename(&temporal, &destino).ok()?;
    Some((destino, w, h))
}

// ---------------------------------------------------------------------------
// «Recordar en este equipo»

fn carpeta_de_recordadas() -> Option<PathBuf> {
    Some(pindesk_sistema::nombre::carpeta_local()?.join("claves-de-archivos"))
}

fn recordar_clave(ruta: &Path, clave: &str) {
    if clave.is_empty() {
        return;
    }
    let (Some(c), Some(h)) = (carpeta_de_recordadas(), archivos::huella(ruta)) else {
        return;
    };
    let Ok(cifrada) = pindesk_ia::nube::claves::cifrar(clave.as_bytes()) else {
        return;
    };
    if std::fs::create_dir_all(&c).is_err() {
        return;
    }
    let f = c.join(format!("{h}.clave"));
    let tmp = f.with_extension("clave.parte");
    if std::fs::write(&tmp, cifrada).is_ok() && std::fs::rename(&tmp, &f).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// Con la contrasena recordada para este archivo, si la hay y sigue
/// valiendo; si ya no vale (cambio de contrasena), se olvida.
fn abrir_con_la_recordada(ruta: &Path) -> bool {
    let (Some(c), Some(h)) = (carpeta_de_recordadas(), archivos::huella(ruta)) else {
        return false;
    };
    let f = c.join(format!("{h}.clave"));
    let Ok(cifrada) = std::fs::read(&f) else {
        return false;
    };
    let Ok(claro) = pindesk_ia::nube::claves::descifrar(&cifrada) else {
        return false;
    };
    let Ok(clave) = String::from_utf8(claro) else {
        return false;
    };
    match archivos::abrir(ruta, &clave, &carpeta()) {
        Resultado::Abierto => true,
        Resultado::ClaveMala => {
            let _ = std::fs::remove_file(&f);
            false
        }
        Resultado::NoSePuede(_) => false,
    }
}
