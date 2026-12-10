//! **Cuanto tarda en abrirse un fichero** (el dueno, 7-dic-2026: «noto que
//! se abren mas lentos los PDF… como un delay de 1 segundo»): del doble clic
//! (el nacimiento de la copia que lanza el Explorador) al primer fotograma
//! del visor, al registro, por tramos. Asi se mide en el equipo de verdad y
//! no a ojo.
//!
//! - La copia que arranca apunta su nacimiento en el pedido de lo tocado.
//! - La que corre lo apunta aqui al recibirlo ([`apuntar`]) y dice cuanto
//!   tardo el arranque de la copia y el paso del pedido.
//! - El visor, al presentar su primer fotograma ([`primer_fotograma`]), dice
//!   el total.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Lo apuntado de cada ruta: el nacimiento de la copia y cuando llego aqui.
static PENDIENTES: Mutex<Option<HashMap<PathBuf, (i64, i64)>>> = Mutex::new(None);

/// Lo que tarda de mas un fichero para avisar en el registro como lento.
const LENTO_MS: i64 = 700;

/// Llego el pedido de lo tocado: `rutas`, de una copia nacida en
/// `nacio_ms` (si lo dijo).
pub fn apuntar(rutas: &[PathBuf], nacio_ms: Option<i64>) {
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    let desde = nacio_ms.filter(|n| *n > 0 && *n <= ahora).unwrap_or(ahora);
    tracing::info!(
        ficheros = rutas.len(),
        hasta_el_pedido_ms = ahora - desde,
        "apertura: el pedido de lo tocado llego a la copia que corre"
    );
    if let Ok(mut p) = PENDIENTES.lock() {
        let p = p.get_or_insert_with(HashMap::new);
        // Lo que nunca llego a pintarse no se acumula.
        p.retain(|_, (_, llego)| ahora - *llego < 60_000);
        for r in rutas {
            p.insert(r.clone(), (desde, ahora));
        }
    }
}

/// El visor `visor` presento su primer fotograma de `ruta`.
pub fn primer_fotograma(visor: &str, ruta: &Path) {
    let Some((nacio, llego)) = PENDIENTES
        .lock()
        .ok()
        .and_then(|mut p| p.as_mut()?.remove(ruta))
    else {
        return;
    };
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    let total = ahora - nacio;
    if total > LENTO_MS {
        tracing::warn!(
            visor,
            total_ms = total,
            arranque_y_pedido_ms = llego - nacio,
            visor_ms = ahora - llego,
            "apertura LENTA: del doble clic al primer fotograma"
        );
    } else {
        tracing::info!(
            visor,
            total_ms = total,
            arranque_y_pedido_ms = llego - nacio,
            visor_ms = ahora - llego,
            "apertura: del doble clic al primer fotograma"
        );
    }
}
