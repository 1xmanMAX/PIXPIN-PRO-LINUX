//! **Lo que espera en la caja de escribir**, como en Windows 0.25.38 (el
//! `PendientesDelChat.kt` de Android, «como en el iPhone»): lo que se elige
//! con el clip, se suelta en el chat o se pega no se envia solo; se queda
//! encima de la caja hasta pulsar «Enviar», y se puede quitar. No se pierde
//! si la app se cierra: es `pindesk_proyecto::por_enviar`, los mismos
//! ficheros que alli (`por-enviar/`), y no viaja.
//!
//! Al enviar, lo escrito va de pie en la primera foto o archivo, o en su
//! propia nota delante (`por_enviar::plan`).

use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

use pindesk_proyecto::almacen;
use pindesk_proyecto::cuaderno;
use pindesk_proyecto::por_enviar::{self, Clase, Origen, Pendiente};
use pindesk_sistema::entorno;

/// Lo que espera en `chat`, en su orden.
pub fn de(raiz: &Path, chat: &str) -> Vec<Pendiente> {
    por_enviar::de(raiz, chat)
}

fn id_nuevo() -> String {
    static N: AtomicU32 = AtomicU32::new(0);
    format!(
        "linux-{}-{}-{}",
        entorno::ahora_utc_ms(),
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    )
}

fn nombre_de(ruta: &Path) -> String {
    ruta.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "archivo".into())
}

/// **Deja esperando** una copia de `ruta` (el original sigue siendo suyo).
/// `Ok(false)` si ya no cabe nada mas (`por_enviar::TOPE`).
pub fn dejar(raiz: &Path, chat: &str, ruta: &Path) -> std::io::Result<bool> {
    let p = por_enviar::poner(
        raiz,
        chat,
        &id_nuevo(),
        &nombre_de(ruta),
        Clase::Archivo,
        Origen::Copiar(ruta),
    )?;
    Ok(p.is_some())
}

/// Lo mismo moviendo el fichero (un temporal propio, lo pegado).
pub fn dejar_moviendo(raiz: &Path, chat: &str, ruta: &Path) -> std::io::Result<bool> {
    let p = por_enviar::poner(
        raiz,
        chat,
        &id_nuevo(),
        &nombre_de(ruta),
        Clase::Archivo,
        Origen::Mover(ruta),
    )?;
    Ok(p.is_some())
}

/// Se quita sin enviarlo.
pub fn quitar(raiz: &Path, chat: &str, id: &str) -> std::io::Result<()> {
    por_enviar::borrar(raiz, chat, id)
}

/// **Envia lo escrito y lo que esperaba**, en su orden. Lo que ya se envio
/// sale de la caja aunque algo de detras falle; lo que falta se queda.
/// `Ok(false)` si no habia nada que enviar.
pub fn enviar(raiz: &Path, chat: &str, texto: &str) -> std::io::Result<bool> {
    let texto = texto.trim();
    let van = de(raiz, chat);
    if texto.is_empty() && van.is_empty() {
        return Ok(false);
    }
    let clases: Vec<Clase> = van.iter().map(|p| p.clase).collect();
    let plan = por_enviar::plan(texto, &clases);
    if plan.nota_aparte {
        crate::chat::escribir(raiz, chat, texto)?;
    }
    for (k, p) in van.iter().enumerate() {
        let m = crate::chat::adjuntar_como(raiz, chat, &p.fichero(raiz), &p.nombre)?;
        if plan.con_pie == Some(k) {
            cuaderno::cambiar(&almacen::carpeta(raiz, chat), &m.id, |m| {
                m.texto = texto.to_string();
                true
            })?;
            crate::chat::subir(raiz, chat, m.cuando, texto)?;
        }
        quitar(raiz, chat, &p.id)?;
    }
    Ok(true)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_soltado_espera_y_sale_con_lo_escrito_de_pie() {
        let raiz = std::env::temp_dir().join(format!("pindesk-espera-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let chat = crate::chat::guardados(&raiz).unwrap();
        let fuera = raiz.join("plano.pdf");
        std::fs::write(&fuera, b"%PDF-1.4").unwrap();
        assert!(dejar(&raiz, &chat, &fuera).unwrap());
        // Espera, y el original sigue en su sitio.
        assert_eq!(de(&raiz, &chat).len(), 1);
        assert!(fuera.is_file());
        assert!(crate::chat::mensajes(&raiz, &chat).is_empty());
        assert!(enviar(&raiz, &chat, "  el de la obra ").unwrap());
        let v = crate::chat::mensajes(&raiz, &chat);
        assert_eq!(v.len(), 1, "lo escrito va de pie, sin nota aparte");
        assert_eq!(v[0].nombre, "plano.pdf");
        assert_eq!(v[0].texto, "el de la obra");
        assert!(de(&raiz, &chat).is_empty());
        // Quitado, no se envia.
        assert!(dejar(&raiz, &chat, &fuera).unwrap());
        let p = de(&raiz, &chat).remove(0);
        quitar(&raiz, &chat, &p.id).unwrap();
        assert!(!enviar(&raiz, &chat, "").unwrap());
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
