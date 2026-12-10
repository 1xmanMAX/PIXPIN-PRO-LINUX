//! **La tinta ya pintada en una imagen** (Android `41002daa` y `daafe173`;
//! el usuario: «una raya hace ir a tirones al desplazar»). Mientras el
//! documento se mueve (desplazar con la rueda o la barra, arrastrar, el
//! impulso, acercar o alejar), lo anotado de cada hoja va en **una imagen
//! del tamano de su tinta**, hecha una vez a la escala de la pantalla, en
//! vez de volver a trazar cada raya en cada fotograma. Quieto, y siempre
//! anotando, se pinta en vectores, nitido.
//!
//! - **Cuando se hace**: quieto, la de cada hoja que se ve y no la tiene (o
//!   la tiene de otra escala: tras acercar se pide la nueva al parar, no al
//!   moverse otra vez); moviendose, solo la de una hoja que entra sin imagen
//!   (una por fotograma: cuesta lo que pintarla en vectores una vez).
//! - **Lo que cambia lo anotado** (otra huella: un trazo, deshacer, el
//!   asistente, el negativo) la invalida; hasta tener la nueva, vectores.
//! - **La cache**: un tope segun la memoria del equipo que suelta lo menos
//!   usado (`pindesk_ui::tinta_en_imagen`, donde va la logica y sus
//!   pruebas), a la mitad o vacia con los avisos de poca memoria.
//!
//! Lo de Android que no se porta: el primer dedo que no se ensena hasta
//! moverse (en el PC desplazar no empieza con un dedo sobre la hoja) y la
//! lectura de las fotos a la medida (la capa del lector no lleva fotos).

use std::collections::HashMap;

use pindesk_render::FotoDeCapa;
use pindesk_ui::tinta_en_imagen::{self as t, TintaEnImagen};

use super::{Estado, Marco, huella_de_capas, papel_de_la_tinta, px, visibles, vista};

/// Las imagenes de la tinta de un lector abierto.
pub(super) struct TintaDelLector {
    imagenes: TintaEnImagen<FotoDeCapa>,
    /// La huella de lo anotado de cada hoja que se ve, en este fotograma.
    huellas: HashMap<usize, u64>,
}

impl TintaDelLector {
    pub(super) fn nueva() -> Self {
        let total = pindesk_shell::prioridad::memoria_del_sistema().map_or(0, |(t, _)| t);
        Self::con_tope(t::tope_de_memoria(
            total,
            pindesk_render::memoria::cuidadoso(),
        ))
    }

    pub(super) fn con_tope(tope: usize) -> Self {
        Self {
            imagenes: TintaEnImagen::nueva(tope),
            huellas: HashMap::new(),
        }
    }

    /// **Con poca memoria** (`pindesk_nivel::presion`): a la mitad o todo.
    pub(super) fn recortar(&mut self, recorte: pindesk_nivel::presion::Recorte) {
        use pindesk_nivel::presion::Recorte;
        match recorte {
            Recorte::Nada => {}
            Recorte::Mitad => self.imagenes.a_la_mitad(),
            Recorte::Todo => self.imagenes.vaciar(),
        }
    }
}

/// Si lo anotado va en su imagen ahora: el documento se mueve (o cambia el
/// aumento) y no se anota ni se fotografia un marco.
pub(super) fn moviendo(e: &Estado) -> bool {
    (e.niveles.ritmo.en_marcha() || e.zoom_cambiado != 0) && !e.anotando && !e.fotografiando
}

/// **Hace las imagenes que faltan** de las hojas que se ven (fuera del
/// fotograma: se pintan con el mismo contexto). Ver el modulo.
pub(super) fn preparar(e: &mut Estado, motor: &pindesk_render::MotorRender, m: Marco) {
    e.tinta_imagen.imagenes.nuevo_fotograma();
    e.tinta_imagen.huellas.clear();
    if e.anotando || e.fotografiando {
        return;
    }
    let moviendo = moviendo(e);
    let s = px(e, m);
    let (izq, der) = vista::espacios_del_pdf(e.ajustes.espacios);
    let papel = papel_de_la_tinta(e);
    let tope_de_pixeles = e.tinta_imagen.imagenes.tope_de_pixeles();
    let mut quedan = if moviendo { 1 } else { 3 };
    for i in visibles(e, m) {
        let Some(capa) = e.capas.get(&i) else {
            continue;
        };
        if capa.escena.cuantos_visibles() == 0 {
            continue;
        }
        let huella = huella_de_capas(e, &[i]);
        e.tinta_imagen.huellas.insert(i, huella);
        if quedan == 0 {
            continue;
        }
        let Some(alto) = e.hojas.altos.get(i).copied() else {
            continue;
        };
        let hoja = (-izq, 0.0, vista::ANCHO_HOJA + der, alto);
        let Some(caja) = t::caja_de_la_imagen(capa.escena.caja(), hoja, t::MARGEN) else {
            continue;
        };
        let (w, h) = (caja.2 - caja.0, caja.3 - caja.1);
        let Some(z) = t::escala(w, h, s, tope_de_pixeles) else {
            continue;
        };
        let falta = if moviendo {
            !e.tinta_imagen.imagenes.tiene(i, huella)
        } else {
            e.tinta_imagen.imagenes.falta(i, huella, z)
        };
        if !falta {
            continue;
        }
        quedan -= 1;
        let mut foto = FotoDeCapa::nueva();
        let (tinta, capas) = (&mut e.tinta, &e.capas);
        let Some(capa) = capas.get(&i) else { continue };
        let hecha = foto.hacer(
            motor,
            t::tamano(w, h, z),
            (caja.0, caja.1, z),
            huella,
            |p| {
                p.poner_vista((0.0, 0.0), z, (-caja.0 * z, -caja.1 * z));
                tinta.pintar_capa(p, i, capa, caja, z, papel, false);
            },
        );
        match hecha {
            Ok(()) => {
                let bytes = foto.bytes();
                e.tinta_imagen
                    .imagenes
                    .guardar(i, huella, z, caja, foto, bytes);
            }
            Err(err) => {
                tracing::warn!(?err, hoja = i, "no se pudo pintar la tinta en su imagen");
                e.tinta_imagen.imagenes.quitar(i);
            }
        }
    }
}

/// **Pone la imagen de la tinta de la hoja `i`** (arriba en `arriba`) si se
/// mueve y la tiene de lo que hay. Deja la transformada en la identidad.
/// Devuelve si la puso; si no, quien llama pinta la capa en vectores.
pub(super) fn poner(
    e: &mut Estado,
    p: &pindesk_render::Pintor,
    i: usize,
    arriba: f32,
    s: f32,
) -> bool {
    if !moviendo(e) {
        return false;
    }
    let Some(huella) = e.tinta_imagen.huellas.get(&i).copied() else {
        return false;
    };
    let (x, y) = (e.x, e.y);
    let Some((foto, _, _)) = e.tinta_imagen.imagenes.para_poner(i, huella) else {
        return false;
    };
    p.desplazar(0.0, 0.0);
    foto.poner(p, (x, y - arriba, s));
    true
}
