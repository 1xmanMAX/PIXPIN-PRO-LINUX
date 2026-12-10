//! **La captura de siempre, a la clase que se graba** (8-dic-2026, el
//! usuario: «si tomo una captura normal de cualquier zona de cualquier
//! pantalla, esa captura, o todas las que tome dentro de ese intervalo, se
//! adjunten directamente a esa grabacion»).
//!
//! Al abrir la captura (Ctrl+Alt+X, la bandeja, los gestos, el boton del
//! aviso de la grabacion del movil) se mira si hay clase en marcha
//! ([`al_abrir`]): la de este PC («Grabar clase») y la del movil que graba y
//! lo dice (`sincronizar::aporte`), con el minuto de cada una en ese
//! instante (el de la pantalla congelada que se recorta). La barra de
//! acciones de la captura lo ensena con una chapa («● A la clase · 12:34»),
//! que con un clic se apaga para esa captura ([`alternar`]).
//!
//! Al terminar, si lo que salio es una imagen fija (copiada, pineada,
//! guardada, al chat, a PixAgent) se adjunta ademas ([`adjuntar`]): a la
//! clase de aqui entra en sus capturas, en su minuto; a la del movil se le
//! manda con su minuto por el canal de la camara. Lo de siempre de la
//! captura no cambia. Lo puro (si hay clase, el minuto, que se adjunta)
//! vive en `pindesk_sincro::captura_a_la_clase`, con sus pruebas.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use pindesk_codec::ImagenRgba;
use pindesk_proyecto::camara_del_movil::{Ajena, minuto};
use pindesk_sincro::captura_a_la_clase::{EnMarcha, Final, se_adjunta};
use pindesk_store::Catalogo;

use crate::overlay::{AccionFinal, ModoConfirmacion};

/// El interruptor de la chapa: apagado, esta captura no va a la clase.
/// Vuelve a encenderse al abrir cada captura ([`al_abrir`]).
static APAGADO: AtomicBool = AtomicBool::new(false);

/// **Las clases en marcha al abrir una captura**, con lo que hace falta
/// para adjuntarle lo que salga.
#[derive(Debug, Clone)]
pub struct Momento {
    pub en_marcha: EnMarcha,
    /// La grabacion del movil y la hora de aqui al abrir la captura.
    movil: Option<(Ajena, i64)>,
}

/// **Si hay clase en marcha** al abrir una captura en `modo`. `None` sin
/// ninguna, o si la captura es la zona de la propia clase (esa ya va por
/// su camino). Enciende el interruptor de la chapa.
pub fn al_abrir(modo: ModoConfirmacion) -> Option<Momento> {
    APAGADO.store(false, Ordering::SeqCst);
    if matches!(
        modo,
        ModoConfirmacion::ZonaGrabacion | ModoConfirmacion::Cuentagotas
    ) {
        return None;
    }
    let pc = crate::ventana_chat::minuto_de_la_clase();
    let movil = crate::sincronizar::camara::ajena_ahora();
    let en_marcha = EnMarcha {
        pc,
        movil: movil.as_ref().map(|(a, hora)| a.reloj.ms_en(*hora)),
    };
    en_marcha.hay().then_some(Momento { en_marcha, movil })
}

/// La chapa de la barra de acciones se pulso: esta captura va o no va.
pub fn alternar() {
    APAGADO.fetch_xor(true, Ordering::SeqCst);
}

/// Si esta captura va a la clase (la chapa encendida).
pub fn encendido() -> bool {
    !APAGADO.load(Ordering::SeqCst)
}

/// **Los dos rotulos de la chapa** (encendida, apagada) para el `Contexto`
/// de la captura.
pub fn rotulos(m: &Momento, t: &Catalogo) -> (String, String) {
    let mut args = fluent_bundle::FluentArgs::new();
    args.set(
        "minuto",
        minuto(m.en_marcha.minuto_del_aviso().unwrap_or(0)),
    );
    (
        t.t_args("captura2-clase-si", &args),
        t.t("captura2-clase-no"),
    )
}

/// **Que acabo haciendo la captura**, para lo puro.
pub fn final_de(a: &AccionFinal) -> Final {
    match a {
        AccionFinal::Copiar { .. }
        | AccionFinal::Pinear { .. }
        | AccionFinal::Guardar(_)
        | AccionFinal::GuardarComo(_)
        | AccionFinal::PixAgent(_)
        | AccionFinal::AlChat { .. } => Final::Imagen,
        AccionFinal::Texto(_) => Final::Texto,
        AccionFinal::ZonaGrabacion { .. } => Final::ZonaDeLaClase,
        AccionFinal::Gif { .. } | AccionFinal::Scroll { .. } | AccionFinal::PinEnVivo { .. } => {
            Final::EnMovimiento
        }
        AccionFinal::Nada => Final::Nada,
    }
}

/// La imagen fija de lo que acabo haciendo la captura, si la hay.
fn imagen_de(a: &AccionFinal) -> Option<&ImagenRgba> {
    match a {
        AccionFinal::Copiar { imagen, .. }
        | AccionFinal::Pinear { imagen, .. }
        | AccionFinal::AlChat { imagen, .. }
        | AccionFinal::Guardar(imagen)
        | AccionFinal::GuardarComo(imagen)
        | AccionFinal::PixAgent(imagen) => Some(imagen),
        _ => None,
    }
}

/// **Lo que se llevara la clase** de esta captura: una copia de la imagen,
/// si se adjunta. Se saca antes de que lo de siempre se quede con ella.
pub fn para_la_clase(m: Option<&Momento>, a: &AccionFinal) -> Option<ImagenRgba> {
    let m = m?;
    if !se_adjunta(final_de(a), &m.en_marcha, encendido()) {
        return None;
    }
    imagen_de(a).cloned()
}

/// **Adjunta la imagen a las clases en marcha** (en un hilo: el PNG de una
/// pantalla grande tarda) y devuelve el aviso para el globo: «Captura
/// añadida a la clase (min 12:34)».
pub fn adjuntar(raiz: &Path, m: Momento, imagen: ImagenRgba, t: &Catalogo) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    args.set(
        "minuto",
        minuto(m.en_marcha.minuto_del_aviso().unwrap_or(0)),
    );
    let aviso = match (&m.en_marcha.pc, &m.movil) {
        (None, Some((a, _))) => {
            args.set("movil", a.de_nombre.clone());
            t.t_args("captura2-a-la-clase-movil", &args)
        }
        _ => t.t_args("captura2-a-la-clase", &args),
    };
    let raiz = raiz.to_path_buf();
    let lanzado = std::thread::Builder::new()
        .name("captura-a-la-clase".into())
        .spawn(move || {
            let png = match pindesk_codec::codificar_png(&imagen) {
                Ok(png) => png,
                Err(e) => {
                    tracing::warn!(?e, "la captura para la clase no se pudo codificar");
                    return;
                }
            };
            if let Some(ms) = m.en_marcha.pc
                && !crate::ventana_chat::captura_a_la_clase(ms, png.clone())
            {
                tracing::info!("la clase de aqui ya no se grababa: la captura no entro");
            }
            if let Some((a, hora)) = m.movil {
                crate::sincronizar::aporte::mandar_captura(&raiz, a, hora, png);
            }
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar la captura a la clase");
    }
    aviso
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_geom::Rect;

    fn imagen() -> ImagenRgba {
        ImagenRgba {
            ancho: 1,
            alto: 1,
            pixeles: vec![0, 0, 0, 255],
        }
    }

    #[test]
    fn la_imagen_fija_va_y_lo_que_se_mueve_o_es_texto_no() {
        let r = Rect {
            x: 0,
            y: 0,
            ancho: 1,
            alto: 1,
        };
        let m = Momento {
            en_marcha: EnMarcha {
                pc: Some(754_000),
                movil: None,
            },
            movil: None,
        };
        APAGADO.store(false, Ordering::SeqCst);
        let copiar = AccionFinal::Copiar {
            imagen: imagen(),
            region: r,
        };
        assert_eq!(final_de(&copiar), Final::Imagen);
        assert!(para_la_clase(Some(&m), &copiar).is_some());
        // Casos negativos: sin clase, el GIF, el texto.
        assert!(para_la_clase(None, &copiar).is_none());
        assert!(para_la_clase(Some(&m), &AccionFinal::Gif { region: r }).is_none());
        assert!(para_la_clase(Some(&m), &AccionFinal::Texto(imagen())).is_none());
    }
}
