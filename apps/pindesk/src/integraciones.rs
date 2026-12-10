//! **Las otras apps del usuario** (8-nov-2026, docs/integraciones.md):
//! PixAgent, Lectura Veloz y LetraSync Pro. Aqui, si cada una se ofrece
//! (su interruptor de Ajustes → Integraciones y la funcion del catalogo de
//! la que cuelga en la edicion restringida) y si esta en este equipo.
//!
//! | App | Cuelga de | Esta si |
//! |---|---|---|
//! | PixAgent | `asistente` | Su `config.json` o su carpeta de trabajo; abierto si contesta `/api/status` ([`crate::pixagent`]) |
//! | Lectura Veloz | `visores` | `HKCR\lecturaveloz\shell\open\command` (el enlace `lecturaveloz://`) |
//! | LetraSync Pro | — | Solo Android: en el PC no hay nada que instalar (sus letras llegan sincronizando) |

use std::sync::Mutex;
use std::time::{Duration, Instant};

use pindesk_store::ajustes::Integraciones;

/// Donde se baja Lectura Veloz (sus versiones de escritorio).
pub const ENLACE_LECTURA_VELOZ: &str = "https://github.com/1xmanMAX/Speed-Reading-Tool/releases";

/// Donde se baja LetraSync Pro (Android; el mismo enlace que da el movil,
/// `LetraSyncPro.ENLACE`).
pub const ENLACE_LETRASYNC: &str = "https://github.com/1xmanMAX/LetraSync-Pro/releases";

/// Lo leido del fichero de ajustes y cuando: los menus lo miran al abrirse
/// y no se relee mas de una vez cada dos segundos.
static LEIDO: Mutex<Option<(Instant, Integraciones)>> = Mutex::new(None);

/// **Los interruptores** de `[integraciones]`, tal como estan guardados.
pub fn ajustes() -> Integraciones {
    let mut g = LEIDO.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((cuando, i)) = *g
        && cuando.elapsed() < Duration::from_secs(2)
    {
        return i;
    }
    let i = crate::oscuro::ubicacion()
        .and_then(|u| pindesk_store::cargar(&u).ok())
        .map(|a| a.integraciones)
        .unwrap_or_default();
    *g = Some((Instant::now(), i));
    i
}

/// Lo que acaba de cambiar Ajustes vale ya, sin esperar a releer.
pub fn poner(i: Integraciones) {
    *LEIDO.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), i));
}

/// **Si se ofrece «Enviar a PixAgent»**: su interruptor y el asistente en
/// el catalogo (la edicion restringida lo cuelga de `asistente`).
pub fn pixagent() -> bool {
    pindesk_cuenta::ve(pindesk_cuenta::ids::ASISTENTE) && ajustes().pixagent
}

/// **Si se ofrece «⚡ Lectura veloz»**: su interruptor y los visores en el
/// catalogo.
pub fn lectura_veloz() -> bool {
    pindesk_cuenta::ve(pindesk_cuenta::ids::VISORES) && ajustes().lectura_veloz
}

/// Si Lectura Veloz esta instalada: su enlace en el registro.
pub fn lectura_veloz_instalada() -> bool {
    pindesk_shell::orden::orden_del_protocolo(pindesk_docs::lectura_veloz::ESQUEMA).is_some()
}

/// Abre una pagina (la de una app que falta) en el navegador.
pub fn abrir_pagina(url: &str) {
    if let Err(e) = pindesk_shell::abrir::abrir(std::path::Path::new(url)) {
        tracing::warn!(?e, url, "no se pudo abrir la pagina");
    }
}
