//! **El instalador de PinDesk para Windows** (`PinDesk-Setup.exe`).
//!
//! Lo puro (el formato de la carga, las carpetas, las claves del registro,
//! la linea de ordenes, los textos, la version) vive en modulos sin Windows
//! y se prueba en cualquier sistema. Lo que toca Windows esta en
//! [`sistema`] (procesos, ficheros, registro, accesos directos) y
//! [`ventana`] (la ventana, pintada con Direct2D y DirectWrite como el resto
//! de PinDesk).

pub mod argumentos;
pub mod carga;
pub mod registro;
pub mod rutas;
pub mod textos;
pub mod version;

#[cfg(windows)]
pub mod sistema;
#[cfg(windows)]
pub mod ventana;

/// Los programas de PinDesk, comprimidos (build.rs, `PINDESK_CARGA`). Vacia
/// si se compilo sin carga: [`carga::Fallo::Vacia`].
pub static CARGA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/carga.pdc"));

/// La version que instala: la del workspace, la misma de todos los `.exe`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// El comando «Salir» de la bandeja de PinDesk
/// (`pindesk_store::comandos::Comando::Salir.id()`, lo vigila una prueba):
/// mandado como `WM_COMMAND` a su ventana de mensajes, la app guarda lo suyo
/// y se cierra, como al pulsar «Salir». Es su posicion en el catalogo de
/// comandos, que no se reordena.
pub const ID_SALIR: u32 = 25;

/// La clase de la ventana de mensajes de PinDesk
/// (`pindesk_shell::mensajero::CLASE_MENSAJES`).
pub const CLASE_MENSAJES: &str = "PinDeskVentanaMensajes";

/// Apunta una linea en `%TEMP%\PinDesk-instalador.log` (sobre todo para el
/// modo `/S`, que no tiene ventana). Lo que falle al apuntar no importa.
pub fn apuntar(linea: &str) {
    use std::io::Write as _;
    let ruta = std::env::temp_dir().join("PinDesk-instalador.log");
    // Que no crezca sin fin: pasado un mega, se empieza de nuevo.
    if std::fs::metadata(&ruta).is_ok_and(|m| m.len() > 1_000_000) {
        let _ = std::fs::remove_file(&ruta);
    }
    let segundos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&ruta)
    {
        let _ = writeln!(f, "[{segundos}] {VERSION} {linea}");
    }
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn salir_es_el_de_la_bandeja() {
        assert_eq!(
            super::ID_SALIR,
            pindesk_store::comandos::Comando::Salir.id(),
            "el comando Salir de la bandeja cambio de numero: cambialo en ID_SALIR"
        );
    }

    #[test]
    fn sin_pindesk_carga_la_carga_esta_vacia() {
        // Las pruebas se compilan sin PINDESK_CARGA (la CI): abrir el
        // instalador dice que no trae nada, no instala a medias.
        if std::env::var_os("PINDESK_CARGA").is_none() {
            assert!(matches!(
                super::carga::indice(super::CARGA),
                Err(super::carga::Fallo::Vacia)
            ));
            return;
        }
        // Con carga (`PINDESK_CARGA=<carpeta> cargo test`): trae pindesk.exe,
        // no trae Instalar.cmd y se saca entera.
        let (idx, _) = super::carga::indice(super::CARGA).unwrap();
        assert!(idx.iter().any(|e| e.nombre == "pindesk.exe"));
        assert!(idx.iter().all(|e| super::carga::se_empaqueta(&e.nombre)));
        let mut n = 0u64;
        super::carga::recorrer(super::CARGA, |_, r| {
            n += std::io::copy(r, &mut std::io::sink())?;
            Ok(())
        })
        .unwrap();
        assert_eq!(n, super::carga::total(&idx));
    }
}
