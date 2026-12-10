//! **Las palabras que el usuario le ensena a la voz, en el PC** (Android
//! `24ca7223`, `PalabrasDelUsuario.kt`; lo puro en
//! `pindesk_agente::palabras_del_usuario`).
//!
//! **Donde vive**: en la carpeta del chat «Asistente»,
//! `android/guardados/asistente/palabras-de-voz.json`, que para el movil es
//! `pixpin:files/guardados/asistente/palabras-de-voz.json` (como la memoria,
//! `super::memoria`). **Como viaja**: un mensaje ARCHIVO con id fijo
//! `auto-palabras-de-voz` (de sistema: va en la franja), que se pone una vez;
//! despues solo cambia el archivo y la sincronizacion lo manda por su
//! resumen. El formato es el de Android (`docs/palabras-de-voz.md`): lo que
//! llegue de otro aparato se lee tal cual.
//!
//! **Quien las usa**: la correccion de lo oido por la pildora del agente
//! (`agente_global::pista::terminos`) y los `terms` de Soniox
//! (`llamada_con_ia::oir`).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use pindesk_agente::palabras_del_usuario::{self as pdu, Orden, Palabra};
use pindesk_proyecto::cuaderno::{self, Clase, Cuaderno, Mensaje, Sello};

/// Dentro de la carpeta del chat «Asistente».
pub const EN_EL_CHAT: &str = "android/guardados/asistente/palabras-de-voz.json";
/// Lo mismo para el movil.
pub const PORTATIL: &str = "pixpin:files/guardados/asistente/palabras-de-voz.json";

/// Lo leido, con la marca del archivo (lo que llega de otro aparato cambia
/// la marca y se vuelve a leer).
struct Leido {
    archivo: PathBuf,
    marca: Option<(std::time::SystemTime, u64)>,
    palabras: Vec<Palabra>,
}

static LEIDO: Mutex<Option<Leido>> = Mutex::new(None);

/// El archivo y lo que hace falta para senalarlo: (archivo, chat, carpeta
/// del chat, aparato). Crea el chat «Asistente» si no esta.
fn donde(raiz: &Path) -> Option<(PathBuf, String, PathBuf, String)> {
    let aparato = pindesk_proyecto::identidad::Identidad::leer_o_crear(raiz, "PC")
        .map(|i| i.yo.codigo())
        .unwrap_or_default();
    let (proyecto, carpeta) = crate::automatizaciones::chat_del_asistente(
        raiz,
        &aparato,
        pindesk_shell::entorno::ahora_utc_ms(),
    )
    .map_err(|e| tracing::warn!(%e, "palabras de voz: sin chat del asistente"))
    .ok()?;
    let archivo = EN_EL_CHAT
        .split('/')
        .fold(carpeta.clone(), |p, s| p.join(s));
    Some((archivo, proyecto, carpeta, aparato))
}

fn marca_de(archivo: &Path) -> Option<(std::time::SystemTime, u64)> {
    let m = std::fs::metadata(archivo).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// **Todas** (con las borradas). Nunca falla: sin archivo, ninguna.
pub fn todas(raiz: &Path) -> Vec<Palabra> {
    let mut g = LEIDO.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = g.as_ref()
        && l.marca == marca_de(&l.archivo)
    {
        return l.palabras.clone();
    }
    let archivo = match g.as_ref() {
        Some(l) => l.archivo.clone(),
        None => match donde(raiz) {
            Some((a, ..)) => a,
            None => return Vec::new(),
        },
    };
    let marca = marca_de(&archivo);
    let palabras = std::fs::read_to_string(&archivo)
        .map(|t| pdu::de_json(&t))
        .unwrap_or_default();
    *g = Some(Leido {
        archivo,
        marca,
        palabras: palabras.clone(),
    });
    palabras
}

/// Las vigentes, como terminos para corregir lo oido.
pub fn terminos(raiz: &Path) -> Vec<pindesk_agente::vocabulario::Termino> {
    pdu::terminos(&todas(raiz))
}

/// Las vigentes, como se escriben (los `terms` de Soniox).
pub fn textos(raiz: &Path) -> Vec<String> {
    pdu::vigentes(&todas(raiz))
        .into_iter()
        .map(|p| p.texto)
        .collect()
}

/// Guarda la lista y pone el mensaje que la hace viajar (si no estaba).
fn guardar(raiz: &Path, l: &[Palabra]) -> std::io::Result<()> {
    let (archivo, proyecto, carpeta, aparato) =
        donde(raiz).ok_or_else(|| std::io::Error::other("sin chat del asistente"))?;
    if let Some(d) = archivo.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = archivo.with_extension("json.parte");
    std::fs::write(&tmp, pdu::a_json(l))?;
    std::fs::rename(&tmp, &archivo)?;
    *LEIDO.lock().unwrap_or_else(|e| e.into_inner()) = Some(Leido {
        marca: marca_de(&archivo),
        archivo: archivo.clone(),
        palabras: l.to_vec(),
    });
    if let Err(e) = senalar(&carpeta, &proyecto, &aparato, &archivo) {
        tracing::warn!(%e, "palabras de voz: no se pudo senalar para la sincronizacion");
    }
    Ok(())
}

/// El mensaje que hace que el archivo viaje (una vez: despues el archivo
/// cambia y el mensaje es el mismo).
fn senalar(carpeta: &Path, proyecto: &str, aparato: &str, archivo: &Path) -> std::io::Result<()> {
    let c = match Cuaderno::leer_de(carpeta) {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Default::default(),
        Err(e) => return Err(e),
    };
    if c.mensajes.iter().any(|m| m.id == pdu::ID_DEL_MENSAJE) {
        return Ok(());
    }
    let numero = c.mensajes.iter().map(|m| m.numero).max().unwrap_or(0) + 1;
    let bytes = std::fs::metadata(archivo)
        .map(|m| m.len() as i64)
        .unwrap_or(0);
    let mut m = Mensaje::adjunto(
        Clase::Archivo,
        "palabras-de-voz.json",
        PORTATIL,
        bytes,
        &Sello {
            cuando: pindesk_shell::entorno::ahora_utc_ms(),
            numero,
            aparato: aparato.to_string(),
            proyecto: proyecto.to_string(),
        },
    );
    m.id = pdu::ID_DEL_MENSAJE.into();
    m.texto = pdu::TEXTO_DEL_MENSAJE.into();
    cuaderno::anadir(carpeta, &m)
}

/// **Hace una orden hablada** («aprendete la palabra DeepSeek», «olvida la
/// palabra Revit») y da lo que se le contesta al usuario.
pub fn hacer(raiz: &Path, o: &Orden, t: &pindesk_store::Catalogo) -> String {
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    let antes = todas(raiz);
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("palabra", o.palabra.clone());
    if o.olvidar {
        return match pdu::quitar(&antes, &o.palabra, ahora) {
            Some(l) if guardar(raiz, &l).is_ok() => t.t_args("agente-palabra-olvidada", &args),
            Some(_) => t.t("agente-palabra-no-se-guardo"),
            None => t.t_args("agente-palabra-no-estaba", &args),
        };
    }
    let l = pdu::poner(&antes, &o.palabra, &o.suena_como, &o.para_que, ahora);
    if guardar(raiz, &l).is_err() {
        return t.t("agente-palabra-no-se-guardo");
    }
    let k = pdu::clave_de(&pdu::limpiar(&o.palabra));
    let p = pdu::vigentes(&l).into_iter().find(|p| p.clave() == k);
    match p {
        Some(p) if !p.suena_como.is_empty() => {
            args.set("palabra", p.texto.clone());
            args.set("oido", p.suena_como.join("», «"));
            t.t_args("agente-palabra-aprendida-oido", &args)
        }
        Some(p) => {
            args.set("palabra", p.texto.clone());
            t.t_args("agente-palabra-aprendida", &args)
        }
        None => t.t("agente-palabra-no-se-guardo"),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_guarda_en_la_carpeta_que_viaja_con_su_mensaje_de_sistema() {
        let raiz = std::env::temp_dir().join(format!("pixpin-palabras-voz-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let t = pindesk_store::Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let o = pdu::orden_de_voz("cuando oigas dipsik es DeepSeek").unwrap();
        let dicho = hacer(&raiz, &o, &t);
        assert!(dicho.contains("DeepSeek"), "{dicho}");
        let (archivo, _, carpeta, _) = donde(&raiz).unwrap();
        assert!(archivo.ends_with("android/guardados/asistente/palabras-de-voz.json"));
        assert!(
            std::fs::read_to_string(&archivo)
                .unwrap()
                .contains("\"suena_como\"")
        );
        let c = Cuaderno::leer_de(&carpeta).unwrap();
        let m = c
            .mensajes
            .iter()
            .find(|m| m.id == pdu::ID_DEL_MENSAJE)
            .unwrap();
        assert_eq!(m.ruta.as_deref(), Some(PORTATIL));
        assert_eq!(textos(&raiz), ["DeepSeek"]);
        let olvidar = pdu::orden_de_voz("olvida la palabra DeepSeek").unwrap();
        hacer(&raiz, &olvidar, &t);
        assert!(textos(&raiz).is_empty());
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
