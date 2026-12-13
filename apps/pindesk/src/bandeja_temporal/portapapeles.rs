//! **Lo que se copia en cualquier aplicacion entra en la bandeja**
//! (13-dic-2026, el dueno: «toda captura de pantalla y cosas que copie al
//! clipboard se muestre ahi»).
//!
//! - El vigia (`pindesk_shell::vigia_portapapeles`, su hilo) avisa de cada
//!   cambio; alli mismo se lee lo copiado
//!   (`pindesk_codec::portapapeles::leer_para_la_bandeja`), que ya descarta
//!   lo privado (los formatos de los gestores de contrasenas) y lo que lleva
//!   la marca de PinDesk (lo que la bandeja copio, o una captura, que entra
//!   por `pila_capturas`).
//! - Codificar el PNG, la miniatura y escribir van al hilo de la bandeja
//!   ([`super::Trabajo::Copiado`]), nunca al principal.
//! - **Sin duplicados**: un fichero con el mismo nombre y peso, o un texto o
//!   una imagen con la misma huella, solo sube arriba
//!   (`pindesk_bandeja::Almacen::ya_esta` y `anadir_unico`).
//! - Con «Guardar lo que copio» apagado en Ajustes no se escucha.

use pindesk_bandeja::Origen;
use pindesk_codec::portapapeles::{CopiadoParaLaBandeja, NoSeGuarda, leer_para_la_bandeja};

/// Empieza (o sigue) escuchando el portapapeles.
pub(crate) fn escuchar() {
    let ok = pindesk_shell::vigia_portapapeles::escuchar(|_secuencia| {
        if !super::guardar_copiado() {
            return;
        }
        match leer_para_la_bandeja() {
            Ok(c) => super::guardar_lo_copiado(c),
            Err(NoSeGuarda::Privado) => tracing::debug!("bandeja: lo copiado es privado"),
            Err(NoSeGuarda::DePinDesk | NoSeGuarda::Nada) => {}
        }
    });
    if !ok {
        tracing::warn!("bandeja: sin vigia del portapapeles");
    }
}

/// **Guarda lo copiado** (en el hilo de la bandeja).
pub(super) fn guardar(c: CopiadoParaLaBandeja) {
    let ahora = super::ahora();
    match c {
        CopiadoParaLaBandeja::Rutas(rutas) => {
            for r in rutas.into_iter().filter(|r| r.is_absolute()) {
                super::guardar_fichero(&r, Origen::Copiado);
            }
        }
        CopiadoParaLaBandeja::Png(bytes) => {
            let Ok(img) = pindesk_codec::imagen::cargar_bytes(&bytes) else {
                return;
            };
            let huella = pindesk_bandeja::modelo::huella(&bytes);
            imagen(&bytes, huella, &img, ahora);
        }
        CopiadoParaLaBandeja::Imagen(img) => {
            let Ok(png) = pindesk_codec::codificar_png(&img) else {
                return;
            };
            let mut datos = Vec::with_capacity(img.pixeles.len() + 8);
            datos.extend_from_slice(&img.ancho.to_le_bytes());
            datos.extend_from_slice(&img.alto.to_le_bytes());
            datos.extend_from_slice(&img.pixeles);
            let huella = pindesk_bandeja::modelo::huella(&datos);
            imagen(&png, huella, &img, ahora);
        }
        CopiadoParaLaBandeja::Texto(t) => {
            let nombre = super::nombre_con_sello("btemp-nombre-texto", "txt");
            let r = super::con(|a| a.anadir_texto(&nombre, &t, Origen::Copiado, ahora));
            super::despues_de_meter(r.map(|(id, _)| id), None);
        }
    }
}

fn imagen(png: &[u8], huella: u64, img: &pindesk_codec::ImagenRgba, ahora: u64) {
    let nombre = super::nombre_con_sello("btemp-nombre-imagen", "png");
    let r = super::con(|a| a.anadir_unico(&nombre, png, huella, Origen::Copiado, ahora));
    let nuevo = matches!(r, Ok((_, true)));
    super::despues_de_meter(
        r.map(|(id, _)| id),
        nuevo.then(|| super::miniatura_de_imagen(img)).flatten(),
    );
}
