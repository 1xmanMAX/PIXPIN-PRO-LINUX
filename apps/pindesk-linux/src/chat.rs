//! **Los proyectos y su chat, en el disco**: los mismos ficheros que
//! PinDesk para Windows y Android (`pindesk-proyecto`). La lista sale de
//! `proyectos/indice.json` y cada chat de su `guardados.jsonl`; lo que se
//! escribe aqui lleva los tres codigos (numero, aparato y codigo unico) con
//! el codigo de este equipo, asi que al sincronizar es un mensaje mas.

use std::path::{Path, PathBuf};

use pindesk_proyecto::almacen::{self, Ficha, Indice};
use pindesk_proyecto::cuaderno::{self, Clase, Cuaderno, Mensaje, Sello};
use pindesk_proyecto::identidad::Identidad;
use pindesk_sistema::entorno;

/// El codigo de este equipo, el sello de lo que se escribe aqui.
pub fn aparato(raiz: &Path) -> String {
    let nombre = std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Linux".into());
    Identidad::leer_o_crear(raiz, &nombre)
        .map(|i| i.yo.codigo())
        .unwrap_or_default()
}

/// La lista de proyectos, en su orden («Mensajes guardados» arriba).
/// Se asegura de que «Mensajes guardados» exista.
pub fn proyectos(raiz: &Path) -> Vec<Ficha> {
    let _ = almacen::asegurar_guardados(raiz, entorno::ahora_utc_ms(), &aparato(raiz));
    Indice::leer(raiz).visibles().into_iter().cloned().collect()
}

/// El id de «Mensajes guardados» (creandolo si no esta).
pub fn guardados(raiz: &Path) -> std::io::Result<String> {
    almacen::asegurar_guardados(raiz, entorno::ahora_utc_ms(), &aparato(raiz)).map(|f| f.id)
}

/// Los mensajes que se ven en el chat de un proyecto, en orden.
pub fn mensajes(raiz: &Path, id: &str) -> Vec<Mensaje> {
    let mut v: Vec<Mensaje> = Cuaderno::leer_de(&almacen::carpeta(raiz, id))
        .map(|c| c.mensajes)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| !cuaderno::es_de_sistema(m))
        .collect();
    v.sort_by_key(|m| m.cuando);
    v
}

/// El fichero de un mensaje con adjunto, si esta en este equipo.
pub fn fichero(raiz: &Path, id: &str, m: &Mensaje) -> Option<PathBuf> {
    let carpeta = almacen::carpeta(raiz, id);
    let mut candidatos = Vec::new();
    if let Some(r) = m.ruta.as_deref().filter(|r| !r.is_empty()) {
        let r = Path::new(r);
        if r.is_absolute() {
            candidatos.push(r.to_path_buf());
        } else {
            candidatos.push(carpeta.join(r));
        }
    }
    if !m.nombre.is_empty() {
        candidatos.push(carpeta.join("archivos").join(&m.nombre));
        candidatos.push(carpeta.join("imagenes").join(&m.nombre));
    }
    candidatos.into_iter().find(|c| c.is_file())
}

/// Si el mensaje es un lienzo del formato unico (`.excalidraw`): se pinta
/// su miniatura y se abre para dibujar, no es una foto.
pub fn es_lienzo(m: &Mensaje) -> bool {
    m.clase == Some(Clase::Dibujo)
        && m.referencia.is_some()
        && m.ruta.as_deref().is_none_or(|r| r.ends_with(".excalidraw"))
}

/// Si el mensaje es una lista de tareas (la mini-app `tareas`).
pub fn es_lista_de_tareas(m: &Mensaje) -> bool {
    m.miniapp.as_deref() == Some("tareas")
}

/// Si el mensaje es una foto que se puede ensenar.
pub fn es_imagen(m: &Mensaje) -> bool {
    if es_lienzo(m) {
        return false;
    }
    matches!(m.clase, Some(Clase::Imagen | Clase::Dibujo))
        || matches!(
            m.nombre
                .rsplit_once('.')
                .map(|(_, e)| e.to_ascii_lowercase())
                .as_deref(),
            Some("png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp")
        )
}

pub(crate) fn sello(raiz: &Path, id: &str) -> std::io::Result<Sello> {
    let numero = match Cuaderno::leer_de(&almacen::carpeta(raiz, id)) {
        Ok(c) => c.mensajes.iter().map(|m| m.numero).max().unwrap_or(0) + 1,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => 1,
        Err(e) => return Err(e),
    };
    Ok(Sello {
        cuando: entorno::ahora_utc_ms(),
        numero,
        aparato: aparato(raiz),
        proyecto: id.to_string(),
    })
}

/// Sube el proyecto en la lista, con su ultima linea.
pub(crate) fn subir(raiz: &Path, id: &str, cuando: i64, resumen: &str) -> std::io::Result<()> {
    // De uno en uno (`Indice::cambiar_ficha`): lo que otro hilo escribio
    // entre medias (un chat nuevo, lo que llega del movil) no se pierde.
    let resumen: String = resumen.chars().take(200).collect();
    Indice::cambiar_ficha(raiz, id, |f| {
        f.tocado = cuando;
        f.resumen = resumen;
    })?;
    Ok(())
}

/// Escribe una nota en el chat de `id`.
pub fn escribir(raiz: &Path, id: &str, texto: &str) -> std::io::Result<Mensaje> {
    let texto = texto.trim();
    let m = Mensaje::nota(texto, &sello(raiz, id)?);
    cuaderno::anadir(&almacen::carpeta(raiz, id), &m)?;
    subir(raiz, id, m.cuando, texto)?;
    Ok(m)
}

/// Copia `origen` dentro del proyecto `id` y lo manda al chat (foto o
/// archivo, segun su extension).
pub fn adjuntar(raiz: &Path, id: &str, origen: &Path) -> std::io::Result<Mensaje> {
    let nombre = origen
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "archivo".into());
    adjuntar_como(raiz, id, origen, &nombre)
}

/// Lo mismo con otro nombre (lo que llega de otro aparato esta en un
/// temporal). Se copia por trozos: un video no cabe en memoria.
pub fn adjuntar_como(
    raiz: &Path,
    id: &str,
    origen: &Path,
    nombre: &str,
) -> std::io::Result<Mensaje> {
    let (ruta, bytes) = almacen::copiar_adjunto(raiz, id, nombre, origen)?;
    let clase = cuaderno::clase_de_nombre(nombre);
    let m = Mensaje::adjunto(clase, nombre, &ruta, bytes, &sello(raiz, id)?);
    cuaderno::anadir(&almacen::carpeta(raiz, id), &m)?;
    subir(raiz, id, m.cuando, nombre)?;
    Ok(m)
}

/// Un proyecto nuevo y vacio; devuelve su id.
pub fn crear(raiz: &Path, nombre: &str) -> std::io::Result<String> {
    let f = Ficha::nueva(nombre.trim(), entorno::ahora_utc_ms(), &aparato(raiz));
    let id = f.id.clone();
    Indice::anadir(raiz, f)?;
    Ok(id)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn raiz() -> PathBuf {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!("pindesk-chat-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn escribir_y_leer_como_windows() {
        let r = raiz();
        let lista = proyectos(&r);
        assert_eq!(lista.len(), 1);
        assert!(lista[0].es_guardados());
        let id = crear(&r, "Casa Lima").unwrap();
        escribir(&r, &id, "  hola  ").unwrap();
        let m = escribir(&r, &id, "adios").unwrap();
        assert_eq!(m.numero, 2);
        let v = mensajes(&r, &id);
        assert_eq!(
            v.iter().map(|m| m.texto.as_str()).collect::<Vec<_>>(),
            ["hola", "adios"]
        );
        assert!(v.iter().all(|m| m.aparato.is_some() && m.uid.is_some()));
        // El ultimo tocado va justo detras de «Mensajes guardados».
        let lista = proyectos(&r);
        assert_eq!(lista[1].nombre, "Casa Lima");
        assert_eq!(lista[1].resumen, "adios");
        std::fs::remove_dir_all(&r).ok();
    }

    #[test]
    fn adjuntar_una_foto() {
        let r = raiz();
        let id = guardados(&r).unwrap();
        let foto = r.join("captura.png");
        std::fs::write(&foto, b"no es un png de verdad").unwrap();
        let m = adjuntar(&r, &id, &foto).unwrap();
        assert!(es_imagen(&m));
        let f = fichero(&r, &id, &m).unwrap();
        assert!(f.starts_with(almacen::carpeta(&r, &id)));
        assert_eq!(std::fs::read(f).unwrap(), b"no es un png de verdad");
        std::fs::remove_dir_all(&r).ok();
    }
}
