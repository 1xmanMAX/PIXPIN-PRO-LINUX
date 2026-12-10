//! **Comentar en el chat algo de un cuaderno** (18-nov-2026, Android 0.236,
//! commit `5abdca51`: `TarjetaDeReferencia.kt` y lo de `MensajesActivity`).
//!
//! Lo que se comenta de un cuaderno es una respuesta a ese mensaje
//! (`respondeA`), sin claves nuevas: el formato y lo que se deduce de el
//! estan en `pindesk_proyecto::referencia_de_cuaderno`. Aqui se pinta:
//!
//! - **La tarjeta** dentro de la burbuja, en el sitio de la cita: el logo del
//!   tipo de archivo (`pindesk_ui::logo_de_tipo`) o el icono de lo que es, su
//!   nombre en el cuaderno y el camino «📒 Obra › Planos». Tocarla lo abre
//!   como si se tocara su burbuja (`Zona::Referencia`).
//! - **«Esto ya no esta»**: contesta a un mensaje que se borro.
//! - **Encima de la caja**, mientras se escribe el comentario, lo mismo en
//!   una linea.
//!
//! Desde el cuaderno, «Comentar en el chat» del menu de cada pieza
//! (`carpetas.rs`) trae el chat a su proyecto con la pieza encima de la caja
//! ([`super::comentar_en_el_chat`]).

use pindesk_proyecto::cuaderno::Mensaje;
use pindesk_proyecto::referencia_de_cuaderno::{self as referencia, EnCuaderno};
use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Pintor, RectF};
use pindesk_store::Catalogo;

use super::{Abierto, Tema, con_alfa};

/// El nombre de la pieza en su cuaderno: su titulo alli o, sin el, el de su
/// fila.
fn nombre(a: &Abierto, r: &EnCuaderno, textos: &Catalogo) -> String {
    let titulo = r.titulo.trim();
    if titulo.is_empty() {
        super::nombre_de_la_fila(&a.mensajes[r.indice], textos)
    } else {
        titulo.to_string()
    }
}

/// «📒 Obra › Planos»: los cuadernos de fuera a dentro.
pub(super) fn camino(a: &Abierto, r: &EnCuaderno, textos: &Catalogo) -> String {
    let nombres: Vec<String> = r
        .camino
        .iter()
        .filter_map(|j| a.mensajes.get(*j))
        .map(|m| super::nombre_de_la_fila(m, textos))
        .collect();
    format!("📒 {}", nombres.join(" › "))
}

/// La cara de la pieza: el logo de su tipo si es un documento con extension;
/// si no, el icono de lo que es (lienzo, foto, nota, subcuaderno…) sobre un
/// cuadrito del color de la cita, como la pieza en su cuaderno.
fn pintar_cara(p: &Pintor, m: &Mensaje, caja: RectF, acento: Color) {
    match referencia::archivo_de(m) {
        Some(nombre) => super::icono_de_tipo::pintar(p, &nombre, caja),
        None => {
            p.rellenar_redondeado(caja, caja.alto * 0.2, con_alfa(acento, 0.14));
            let lado = caja.alto * 0.62;
            p.icono(
                super::carpetas::icono_de(m),
                RectF {
                    x: caja.x + (caja.ancho - lado) / 2.0,
                    y: caja.y + (caja.alto - lado) / 2.0,
                    ancho: lado,
                    alto: lado,
                },
                acento,
            );
        }
    }
}

/// **La tarjeta de referencia** dentro de la burbuja, en `banda` (el sitio de
/// la cita): con la barra de color de la cita de siempre, para que se lea
/// como «esto contesta a aquello».
pub(super) fn pintar_tarjeta(
    p: &Pintor,
    tema: &Tema,
    a: &Abierto,
    r: &EnCuaderno,
    banda: RectF,
    textos: &Catalogo,
    e: f32,
) {
    let Some(m) = a.mensajes.get(r.indice) else {
        return;
    };
    p.rellenar_redondeado(banda, 4.0 * e, con_alfa(tema.enviar, 0.10));
    p.rellenar(
        RectF {
            ancho: 3.0 * e,
            ..banda
        },
        tema.enviar,
    );
    let lado = (banda.alto - 10.0 * e).max(1.0);
    let cara = RectF {
        x: banda.x + 11.0 * e,
        y: banda.y + (banda.alto - lado) / 2.0,
        ancho: lado,
        alto: lado,
    };
    pintar_cara(p, m, cara, tema.enviar);
    let x = cara.x + lado + 8.0 * e;
    let ancho = (banda.x + banda.ancho - x - 8.0 * e).max(0.0);
    let arriba = nombre(a, r, textos);
    let (_, alto_arriba) = p.medir_texto(&arriba, 13.0 * e);
    p.texto_linea(&arriba, x, banda.y + 5.0 * e, 13.0 * e, ancho, tema.enviar);
    p.texto_linea(
        &camino(a, r, textos),
        x,
        banda.y + 5.0 * e + alto_arriba,
        12.0 * e,
        ancho,
        tema.apagado,
    );
}

/// **Contesta a algo que ya no esta**: una linea apagada, y nada mas.
pub(super) fn pintar_perdida(
    p: &Pintor,
    tema: &Tema,
    banda: RectF,
    color_texto: Color,
    textos: &Catalogo,
    e: f32,
) {
    p.rellenar_redondeado(banda, 6.0 * e, con_alfa(color_texto, 0.06));
    let lado = 16.0 * e;
    p.icono(
        &mi::LINK,
        RectF {
            x: banda.x + 8.0 * e,
            y: banda.y + (banda.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        tema.apagado,
    );
    let t = textos.t("chat-referencia-ya-no-esta");
    let (_, alto) = p.medir_texto(&t, 12.0 * e);
    let x = banda.x + 8.0 * e + lado + 6.0 * e;
    p.texto_linea(
        &t,
        x,
        banda.y + (banda.alto - alto) / 2.0,
        12.0 * e,
        (banda.x + banda.ancho - x - 6.0 * e).max(0.0),
        tema.apagado,
    );
}

/// **Lo que dice la barra de encima de la caja** al comentar algo de un
/// cuaderno: «Planta baja · 📒 Obra › Planos». `None` si `id` no esta en
/// ningun cuaderno (se contesta a un mensaje del hilo, como siempre).
pub(super) fn resumen_al_responder(a: &Abierto, id: &str, textos: &Catalogo) -> Option<String> {
    let r = a.cuadernos().en_cuaderno(id)?;
    Some(format!(
        "{}  ·  {}",
        nombre(a, &r, textos),
        camino(a, &r, textos)
    ))
}
