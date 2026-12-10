//! **Un solo «Deshacer» para todo lo borrado** (Android 29-nov-2026, rama
//! `borrar-clase-entera`, `MensajesActivity.avisarDelBorrado`).
//!
//! Tras borrar en el chat sale abajo «Borrado «…» con N elementos ·
//! Deshacer»: una clase vuelve entera de la papelera (su nota, sus fotos, sus
//! clips, sus comentarios y sus archivos), agrupada en su carpeta, y las
//! fotos que se conservaron en el chat vuelven a su clase. Lo mismo con lo
//! que se recoge solo al abrir el chat (los restos de clases ya borradas,
//! `vista::recoger_restos_de_clases`). La logica de disco esta en
//! `pindesk_proyecto::vista::deshacer_borrado`.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::Mutex;

use pindesk_proyecto::cuaderno::Mensaje;
use pindesk_render::{Color, Pintor, RectF};
use pindesk_store::Catalogo;
use pindesk_ui::chat::Disposicion;

use super::con_alfa;
use crate::caja_dibujo::hex;

/// Lo que dura a la vista: algo mas que un aviso, que hay que llegar al boton.
pub(super) const DESHACER_MS: u64 = 6000;

/// Lo que se puede devolver.
#[derive(Debug, Clone)]
pub(super) struct Deshacer {
    pub raiz: PathBuf,
    pub ficha: String,
    /// Lo que se borro (lo que vuelve de la papelera).
    pub van: Vec<Mensaje>,
    /// Las fotos que se conservaron en el chat, tal como eran.
    pub sueltas: Vec<Mensaje>,
    /// Lo que dice el aviso. Vacio en lo recogido al abrir un chat (sin
    /// catalogo a mano): lo pone [tomar] con [texto_de_recogidos].
    pub texto: String,
}

/// Lo de abrir un chat (los restos recogidos): se ensena en la vuelta
/// siguiente del bucle, como los otros avisos «desde donde no hay aviso a
/// mano».
static PENDIENTE: Mutex<Option<Deshacer>> = Mutex::new(None);

thread_local! {
    /// El boton pintado en el ultimo fotograma (para el clic).
    static BOTON: Cell<Option<RectF>> = const { Cell::new(None) };
}

/// Deja `d` para que el bucle lo ensene.
pub(super) fn anunciar(d: Deshacer) {
    *PENDIENTE.lock().unwrap_or_else(|e| e.into_inner()) = Some(d);
}

/// Lo que haya que ensenar, si hay.
pub(super) fn tomar(textos: &Catalogo) -> Option<Deshacer> {
    let mut d = PENDIENTE.lock().unwrap_or_else(|e| e.into_inner()).take()?;
    if d.texto.is_empty() {
        d.texto = texto_de_recogidos(textos, d.van.len());
    }
    Some(d)
}

/// **Al abrir un chat**: recoge los restos de clases que se saben borradas
/// (`vista::recoger_restos_de_clases`) y, si se fue algo, lo dice con su
/// «Deshacer».
pub(super) fn recoger_al_abrir(raiz: &std::path::Path, ficha: &str) {
    match pindesk_proyecto::vista::recoger_restos_de_clases(
        raiz,
        ficha,
        pindesk_shell::entorno::ahora_utc_ms(),
    ) {
        Ok(van) if !van.is_empty() => {
            tracing::info!(n = van.len(), "restos de clases borradas recogidos");
            anunciar(Deshacer {
                raiz: raiz.to_path_buf(),
                ficha: ficha.to_string(),
                van,
                sueltas: Vec::new(),
                texto: String::new(),
            });
        }
        Ok(_) => {}
        Err(e) => tracing::warn!(?e, "no se pudieron recoger los restos de clases"),
    }
}

fn con(textos: &Catalogo, clave: &str, pares: &[(&str, String)]) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    for (k, v) in pares {
        args.set(*k, v.clone());
    }
    textos.t_args(clave, &args)
}

/// «Borrado «…» con N elementos» (lo de dentro, sin lo elegido) o «Borrado».
pub(super) fn texto_del_borrado(textos: &Catalogo, nombre: &str, dentro: usize) -> String {
    if dentro > 0 {
        let nombre = if nombre.trim().is_empty() {
            "…".to_string()
        } else {
            nombre.to_string()
        };
        con(
            textos,
            "borr-cont-borrado-con",
            &[("nombre", nombre), ("n", dentro.to_string())],
        )
    } else {
        textos.t("borr-cont-borrado")
    }
}

/// «Se recogieron N elementos sueltos de clases borradas…».
fn texto_de_recogidos(textos: &Catalogo, n: usize) -> String {
    con(textos, "borr-cont-recogidos", &[("n", n.to_string())])
}

/// **Devuelve lo borrado**. Devuelve si volvio algo.
pub(super) fn deshacer(d: &Deshacer) -> bool {
    match pindesk_proyecto::vista::deshacer_borrado(
        &d.raiz,
        &d.ficha,
        &d.van,
        &d.sueltas,
        pindesk_shell::entorno::ahora_utc_ms(),
    ) {
        Ok(algo) => algo,
        Err(e) => {
            tracing::warn!(?e, "no se pudo deshacer el borrado");
            false
        }
    }
}

/// Si `p` (en coordenadas de la ventana) cae en el boton pintado.
pub(super) fn en_el_boton(x: f32, y: f32) -> bool {
    BOTON.with(|b| {
        b.get()
            .is_some_and(|r| x >= r.x && x <= r.x + r.ancho && y >= r.y && y <= r.y + r.alto)
    })
}

/// Ya no se pinta: su boton no se puede pulsar.
pub(super) fn olvidar_boton() {
    BOTON.with(|b| b.set(None));
}

/// **El aviso con su boton**, donde va el aviso de siempre (encima de la
/// caja de escribir, centrado en la columna del chat).
pub(super) fn pintar(
    p: &Pintor,
    d: &Disposicion,
    escala: u32,
    alto_caja: u32,
    texto: &str,
    boton: &str,
) {
    let e = escala as f32 / 100.0;
    let columna = if d.chat.ancho > 0 { d.chat } else { d.lista };
    let tam = 13.0 * e;
    let (wb, hb) = p.medir_texto(boton, tam);
    let hueco = 18.0 * e;
    let tope = (columna.ancho as f32 - 48.0 * e - wb - hueco).max(1.0);
    let (w, alto) = p.medir_texto_ajustado(texto, tam, tope);
    let alto = alto.max(hb);
    let ancho = w + hueco + wb + 32.0 * e;
    let caja = RectF {
        x: columna.x as f32 + (columna.ancho as f32 - ancho) / 2.0,
        y: d.redaccion(alto_caja, escala).y as f32 - alto - 20.0 * e - 12.0 * e,
        ancho,
        alto: alto + 20.0 * e,
    };
    p.rellenar_redondeado(
        caja,
        caja.alto.min(40.0 * e) / 2.0,
        con_alfa(hex(0x2b2b2f), 0.95),
    );
    p.parrafo(
        texto,
        caja.x + 16.0 * e,
        caja.y + 10.0 * e,
        tam,
        w + 1.0,
        &[],
        Color::BLANCO,
    );
    // El boton, en el color de accion de un Snackbar de Material.
    let bx = caja.x + 16.0 * e + w + hueco;
    let by = caja.y + (caja.alto - hb) / 2.0;
    p.texto(boton, bx, by, tam, hex(0x9ecaff));
    // Lo que se puede pulsar, algo mas grande que las letras.
    BOTON.with(|b| {
        b.set(Some(RectF {
            x: bx - 8.0 * e,
            y: caja.y,
            ancho: wb + 16.0 * e,
            alto: caja.alto,
        }))
    });
}
