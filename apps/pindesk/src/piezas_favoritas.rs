//! **Las piezas favoritas de anotar viajan con los aparatos propios**
//! (Android 0.250, 23-nov-2026), igual que la biblioteca de figuras
//! (`biblioteca_figuras`).
//!
//! `piezas-favoritas.json` (el formato es del motor,
//! `pindesk_motor2d::piezas::favoritos`) vive en la carpeta del chat
//! «Asistente», `proyectos/<asistente>/android/pins/draw/`, que para el
//! movil es `pixpin:files/pins/draw/piezas-favoritas.json`: justo donde
//! `AlmacenDeFavoritos` lo lee y lo escribe. Un mensaje ARCHIVO fijo de ese
//! chat ([`ID_MENSAJE`]) lo senala y la sincronizacion lo lleva solo a los
//! aparatos propios; si cambio en los dos, se junta favorito a favorito
//! (`pindesk_sincro::disco::es_lista_que_se_junta`).

use std::path::{Path, PathBuf};

use pindesk_motor2d::piezas::favoritos::{self, Favorito};

use crate::automatizaciones::{FicheroQueViaja, chat_del_asistente, senalar_fichero};

/// El id del mensaje que lo senala.
pub const ID_MENSAJE: &str = favoritos::ID_MENSAJE;
/// Donde lo deja el movil.
pub const RUTA_PORTATIL: &str = "pixpin:files/pins/draw/piezas-favoritas.json";
/// Dentro de la carpeta del chat «Asistente».
pub const RUTA_EN_EL_CHAT: &str = "android/pins/draw/piezas-favoritas.json";

const FICHERO: FicheroQueViaja = FicheroQueViaja {
    id_mensaje: ID_MENSAJE,
    nombre: "piezas-favoritas.json",
    ruta_portatil: RUTA_PORTATIL,
    en_el_chat: RUTA_EN_EL_CHAT,
    texto: favoritos::TEXTO_DEL_MENSAJE,
};

/// La raiz de los datos de este PC y el codigo del equipo.
fn raiz_y_aparato() -> (PathBuf, String) {
    let raiz = crate::biblioteca_figuras::raiz_de_datos();
    let aparato = pindesk_proyecto::identidad::Identidad::leer_o_crear(&raiz, "PC")
        .map(|i| i.yo.codigo())
        .unwrap_or_default();
    (raiz, aparato)
}

/// **La ruta de los favoritos** en esta raiz (creando el chat «Asistente»
/// si no estaba).
pub fn ruta_en(raiz: &Path, aparato: &str, ahora: i64) -> std::io::Result<PathBuf> {
    let (_, carpeta) = chat_del_asistente(raiz, aparato, ahora)?;
    Ok(carpeta.join(RUTA_EN_EL_CHAT))
}

/// La ruta de los favoritos de este PC. Si el chat «Asistente» no se puede
/// crear, una suelta en la raiz (sin sincronizar, pero sin perder nada).
pub fn ruta() -> PathBuf {
    let (raiz, aparato) = raiz_y_aparato();
    ruta_en(&raiz, &aparato, pindesk_shell::entorno::ahora_utc_ms()).unwrap_or_else(|e| {
        tracing::warn!(%e, "piezas: sin chat del asistente, los favoritos no se sincronizan");
        raiz.join("piezas-favoritas.json")
    })
}

/// La carpeta del chat y su id si `ruta` es la de los favoritos de un chat
/// (`proyectos/<id>/android/pins/draw/piezas-favoritas.json`).
fn del_chat(ruta: &Path) -> Option<(&Path, &str)> {
    let partes = Path::new(RUTA_EN_EL_CHAT).components().count();
    let carpeta = ruta.ancestors().nth(partes)?;
    if carpeta.join(RUTA_EN_EL_CHAT) != ruta {
        return None;
    }
    let proyecto = carpeta.file_name().and_then(|n| n.to_str())?;
    let padre = carpeta.parent()?.file_name().and_then(|n| n.to_str());
    (padre == Some("proyectos")).then_some((carpeta, proyecto))
}

/// **Tras escribir en `ruta`**: si es la del chat «Asistente», pone (una
/// vez) el mensaje que la hace viajar. Una ruta cualquiera no se toca.
pub fn senalar(ruta: &Path, aparato: &str, ahora: i64) -> std::io::Result<()> {
    match del_chat(ruta) {
        Some((carpeta, proyecto)) => senalar_fichero(carpeta, proyecto, aparato, ahora, &FICHERO),
        None => Ok(()),
    }
}

fn avisar(ruta: &Path, ok: bool) -> bool {
    // Antes de mirar quien es este PC: una ruta suelta no viaja.
    if ok && del_chat(ruta).is_some() {
        let (_, aparato) = raiz_y_aparato();
        if let Err(e) = senalar(ruta, &aparato, pindesk_shell::entorno::ahora_utc_ms()) {
            tracing::warn!(%e, "piezas: no se pudieron senalar los favoritos para la sincro");
        }
    }
    ok
}

/// Guarda un favorito nuevo delante y lo hace viajar.
pub fn guardar(ruta: &Path, f: Favorito) -> bool {
    avisar(ruta, favoritos::guardar(ruta, f))
}

pub fn renombrar(ruta: &Path, id: &str, nombre: &str) -> bool {
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    avisar(ruta, favoritos::renombrar(ruta, id, nombre, ahora))
}

/// Lo marca como borrado (la fila se queda para que no resucite al juntar).
pub fn borrar(ruta: &Path, id: &str) -> bool {
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    avisar(ruta, favoritos::borrar(ruta, id, ahora))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_motor2d::piezas::catalogo::Entrada;
    use pindesk_motor2d::piezas::{ColorDePieza, Receta, TipoDePieza};
    use pindesk_proyecto::{almacen, cuaderno};

    /// **Ida y vuelta con el movil**: el PC guarda, el fichero cae donde la
    /// sincro lo deja en el movil (`pixpin:files/pins/draw/
    /// piezas-favoritas.json`, la de `AlmacenDeFavoritos`) y lo senala un
    /// solo mensaje del chat «Asistente».
    #[test]
    fn los_favoritos_van_al_movil_por_el_chat_del_asistente() {
        let raiz = std::env::temp_dir().join(format!("pixpin-favoritos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        almacen::Indice::default().guardar(&raiz).unwrap();
        let ruta = ruta_en(&raiz, "PC01", 5).unwrap();
        assert!(
            ruta.ends_with(r"android\pins\draw\piezas-favoritas.json"),
            "{ruta:?}"
        );
        let nota = Receta::nueva(TipoDePieza::Nota, ColorDePieza::Menta).con("titulo", "Ojo");
        for nombre in ["Aviso", "Otro"] {
            assert!(favoritos::guardar(
                &ruta,
                favoritos::nuevo(Entrada::Nota, &nota, nombre, 6)
            ));
            senalar(&ruta, "PC01", 7).unwrap();
        }
        let (asistente, carpeta) = chat_del_asistente(&raiz, "PC01", 8).unwrap();
        let c = cuaderno::Cuaderno::leer_de(&carpeta).unwrap();
        let senal: Vec<_> = c.mensajes.iter().filter(|m| m.id == ID_MENSAJE).collect();
        assert_eq!(senal.len(), 1);
        assert_eq!(senal[0].ruta.as_deref(), Some(RUTA_PORTATIL));
        let real = pindesk_proyecto::vista::ruta_real(&raiz, &asistente, RUTA_PORTATIL).unwrap();
        assert_eq!(real, ruta);
        assert_eq!(favoritos::vivos(&favoritos::leer(&ruta)).len(), 2);
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
