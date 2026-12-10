//! **El dibujo de «Tomar», uno para toda la app** (Android `IconoDeTomar`,
//! 18c99979 y 53ed8666): el ladron, el cirujano o el estudiante
//! (`pindesk_ui::dibujos_de_tomar`), en el boton del riel del lector de PDF
//! y de Office y en la tarjeta de Ajustes › PDF.
//!
//! Lo elegido vive aqui para toda la app y **se ve al momento en todos los
//! visores abiertos**: miran [`version`] en cada vuelta de su bucle y se
//! repintan si cambio, como el modo oscuro (`crate::oscuro`). Se guarda en
//! `ajustes.toml` (`[pdf] icono_de_tomar`): elegirlo con el clic derecho
//! sobre el boton lo guarda ya; en Ajustes, al cerrar la ventana.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use pindesk_render::{Pintor, RectF};
use pindesk_store::Catalogo;
use pindesk_store::ajustes::IconoDeTomar;
use pindesk_ui::dibujos_de_tomar;

/// El elegido, por su sitio en `IconoDeTomar::TODOS`.
static ELEGIDO: AtomicUsize = AtomicUsize::new(0);
/// Sube cada vez que cambia: los visores abiertos la comparan con la suya.
static VERSION: AtomicU32 = AtomicU32::new(0);

/// El que esta puesto.
pub fn elegido() -> IconoDeTomar {
    IconoDeTomar::TODOS
        .get(ELEGIDO.load(Ordering::Relaxed))
        .copied()
        .unwrap_or(IconoDeTomar::DE_FABRICA)
}

/// Cuantas veces ha cambiado.
pub fn version() -> u32 {
    VERSION.load(Ordering::Relaxed)
}

/// Lo pone `main` al arrancar y al cerrar los ajustes (sin guardar: ya
/// viene del fichero).
pub fn poner(i: IconoDeTomar) {
    if ELEGIDO.swap(i.indice(), Ordering::Relaxed) != i.indice() {
        VERSION.fetch_add(1, Ordering::Relaxed);
    }
}

/// **Elegido desde un visor** (el clic derecho del boton): para todos ya, y
/// guardado en `ajustes.toml` sin tocar lo demas.
pub fn elegir(i: IconoDeTomar) {
    poner(i);
    let Some(ubicacion) = crate::oscuro::ubicacion() else {
        return;
    };
    match pindesk_store::ajustes::cargar(&ubicacion) {
        Ok(mut a) if a.pdf.icono_de_tomar != i => {
            a.pdf.icono_de_tomar = i;
            if let Err(e) = pindesk_store::ajustes::guardar_conservando(&ubicacion, &a) {
                tracing::warn!(error = %e, "no se pudo guardar el dibujo de Tomar");
            }
        }
        Ok(_) => {}
        Err(e) => tracing::warn!(error = %e, "no se pudieron leer los ajustes"),
    }
}

/// **El dibujo, en `destino`** (cuadrado, en pixeles de la ventana): con
/// sus colores y sin tenir. Se pasa a pixeles una vez por tamano.
pub fn pintar(p: &Pintor, i: IconoDeTomar, destino: RectF) {
    let lado = destino.ancho.min(destino.alto).round().max(1.0) as u32;
    let clave = 0x746F_6D61_7200_0000u64 | ((i.indice() as u64) << 16) | lado as u64;
    p.dibujo_cacheado(clave, destino, || {
        Some((lado, dibujos_de_tomar::pixeles(i.id(), lado)?))
    });
}

/// **El menu de los tres dibujos** (el clic derecho sobre el boton del
/// riel; en el movil, mantenerlo): cada uno con su dibujo y el puesto
/// marcado. Elegir uno lo pone en todos los visores y lo guarda. Devuelve
/// si se eligio otro.
pub fn menu(hwnd: isize, textos: &Catalogo) -> bool {
    use pindesk_shell::menu_rico::{EntradaRica, Miniatura, menu_rico_en_el_raton};
    use windows::Win32::Foundation::HWND;

    let ahora = elegido();
    let lado = dibujos_de_tomar::LADO_EN_EL_MENU;
    let entradas: Vec<EntradaRica> = IconoDeTomar::TODOS
        .iter()
        .map(|i| EntradaRica {
            id: i.indice() as u32 + 1,
            texto: textos.t(i.clave_del_nombre()),
            imagen: dibujos_de_tomar::pixeles(i.id(), lado).map(|rgba| Miniatura {
                ancho: lado,
                alto: lado,
                rgba,
            }),
            marcada: *i == ahora,
            ..EntradaRica::default()
        })
        .collect();
    let Some(id) = menu_rico_en_el_raton(HWND(hwnd as *mut core::ffi::c_void), &entradas) else {
        return false;
    };
    let Some(i) = (id as usize)
        .checked_sub(1)
        .and_then(|k| IconoDeTomar::TODOS.get(k).copied())
    else {
        return false;
    };
    if i == ahora {
        return false;
    }
    elegir(i);
    true
}
