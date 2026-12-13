//! **La barra inferior de la lista de chats** (Android 0.284, 11-dic-2026,
//! el usuario: «parecerse mas a Telegram reciente»): una pastilla abajo de
//! la columna de la lista con **Chats**, **dos huecos** a elegir (de fabrica
//! Asistente y Tareas; tambien Canciones, el navegador, el timeline…),
//! **Sincronizar** y **Ajustes**. El «+» de chat nuevo queda a la derecha,
//! justo encima. La cuenta no va en ella (Android 0.286, 12-dic-2026, el
//! usuario: «el usuario tiene que estar dentro de Ajustes»): es la cabecera
//! de arriba de los ajustes (`ajustes_en_el_chat`), desde donde se entra y
//! se sale.
//!
//! - **Cada celda abre lo que ya hay en el PC**, sin duplicar nada: Chats
//!   vuelve a la lista (de Funciones o de los ajustes) y, ya en ella, sube
//!   arriba del todo; un hueco hace lo mismo que su mosaico de Funciones
//!   (`funciones::hacer`), o abre el chat «Asistente», el navegador del
//!   agente o «Canciones» (la biblioteca de audio solo con la musica, con
//!   su portada y «Cantar»); Sincronizar y Ajustes se abren **dentro del
//!   chat** (`ajustes_en_el_chat`) y atras vuelve al chat.
//! - **Clic derecho en un hueco** (mantener pulsado en el movil) lo cambia;
//!   en cualquier otra celda, o desde el «⋮» de los puntitos de las IA,
//!   «Personalizar la barra». Lo elegido se guarda en `estado.toml` de este
//!   equipo.
//! - **Con la barra, la fila del buscador se queda con el buscador y el
//!   «⋮»**: sincronizar y el engranaje bajaron a ella (como en Android), y
//!   no hay dos botones para lo mismo.
//! - Sigue el tema del chat (dia/noche y su color): la pastilla es del color
//!   del buscador, lo puesto va con el acento (`tema.enviar`).
//!
//! Lo puro (lo que va en cada hueco, como se guarda, donde cae cada celda)
//! es de `pindesk_store::barra_inferior` y `pindesk_ui::barra_inferior`.

use std::cell::RefCell;

use pindesk_geom::{Punto, Rect};
use pindesk_render::icono::Icono;
use pindesk_render::{Color, Pintor, RectF};
use pindesk_store::barra_inferior::{Acceso, Huecos};
use pindesk_store::{Catalogo, Ubicacion};
use pindesk_ui::barra_inferior::{self as ui, Sitio};
use pindesk_ui::chat::Disposicion;

use super::{Accion, EntradaMenu, Tema, con_alfa, entrada, mi, rf};

/// Cada celda de la barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Celda {
    /// Chats (o «Inicio», sin los chats en «Funciones que uso»).
    Chats,
    /// El hueco `0` o `1`, con lo que lleva.
    Hueco(usize, Acceso),
    Sincro,
    Ajustes,
}

/// **Si un acceso se ensena**: que el catalogo lo deje ver y que no este
/// apagado en «Funciones que uso».
fn se_ve(a: Acceso) -> bool {
    crate::funciones_del_catalogo::ve(Some(a.del_catalogo()))
        && a.del_usuario().is_none_or(crate::funciones_que_uso::usa)
}

/// Si Sincronizar se ensena (como su boton de antes en la fila).
fn con_sincro() -> bool {
    crate::funciones_que_uso::se_ensena(Some(pindesk_cuenta::ids::SINCRONIZAR))
}

/// Si la pantalla tiene los chats (sin ellos, la celda es «Inicio»).
fn con_chats() -> bool {
    crate::funciones_que_uso::usa(pindesk_store::funciones_que_uso::Funcion::Chats)
}

/// El icono de cada acceso: el de su mosaico de Funciones.
pub(super) fn icono(a: Acceso) -> &'static Icono {
    match a {
        Acceso::Asistente => &mi::AUTO_AWESOME,
        Acceso::Tareas => &mi::CHECKLIST,
        Acceso::Timeline => &mi::TIMELINE,
        Acceso::Horario => &mi::CALENDAR_MONTH,
        Acceso::Grabar => &mi::MIC,
        Acceso::Lienzo => &mi::DRAW,
        Acceso::Capturas => &mi::PHOTO_LIBRARY,
        Acceso::Figuras => &mi::LAYERS,
        Acceso::Cuadernos => &mi::MENU_BOOK,
        Acceso::Navegador => &mi::PUBLIC,
        Acceso::Canciones => &mi::MUSIC_NOTE,
    }
}

/// **El mosaico de Funciones** que hace lo mismo que el acceso (si es uno).
pub(super) fn mosaico(a: Acceso) -> Option<pindesk_ui::funciones::Funcion> {
    let nombre = a.mosaico()?;
    pindesk_ui::funciones::Funcion::TODAS
        .into_iter()
        .find(|f| f.nombre() == nombre)
}

/// La barra: lo elegido, lo que hay bajo el raton y donde quedo pintada.
pub(super) struct BarraInferior {
    huecos: Huecos,
    sobre: Option<Celda>,
    pintada: RefCell<Option<(ui::Barra, Vec<Celda>)>>,
}

impl BarraInferior {
    /// Con los huecos guardados en este equipo.
    pub(super) fn cargar(ubicacion: &Ubicacion) -> BarraInferior {
        BarraInferior {
            huecos: pindesk_store::estado::cargar(ubicacion).huecos_de_la_barra(),
            sobre: None,
            pintada: RefCell::new(None),
        }
    }

    pub(super) fn huecos(&self) -> Huecos {
        self.huecos
    }

    /// **Si el asistente esta a la vista en un hueco**: entonces su chat no
    /// sale en la lista (`pindesk_store::barra_inferior::chat_del_asistente_en_la_lista`).
    pub(super) fn lleva_el_asistente(&self) -> bool {
        self.huecos.lleva(Acceso::Asistente, se_ve)
    }

    /// **Pone y guarda** los huecos.
    pub(super) fn poner(&mut self, ubicacion: &Ubicacion, h: Huecos) {
        self.huecos = h;
        let mut e = pindesk_store::estado::cargar(ubicacion);
        e.poner_huecos_de_la_barra(&h);
        if let Err(e) = pindesk_store::estado::guardar(ubicacion, &e) {
            tracing::warn!(?e, "no se pudieron guardar los huecos de la barra");
        }
    }

    /// Las celdas que se ven ahora, en su orden.
    fn celdas(&self) -> Vec<Celda> {
        let mut v = vec![Celda::Chats];
        v.extend(
            self.huecos
                .puestos(se_ve)
                .into_iter()
                .map(|(i, a)| Celda::Hueco(i, a)),
        );
        if con_sincro() {
            v.push(Celda::Sincro);
        }
        v.push(Celda::Ajustes);
        v
    }

    /// Lo que hay bajo el punto, tal como se pinto.
    pub(super) fn en(&self, l: Punto) -> Option<Celda> {
        let g = self.pintada.borrow();
        let (barra, celdas) = g.as_ref()?;
        match barra.en(l)? {
            Sitio::Celda(i) => celdas.get(i).copied(),
            Sitio::Pastilla => None,
        }
    }

    /// Si el punto cae en la pastilla (sus clics son suyos).
    pub(super) fn contiene(&self, l: Punto) -> bool {
        self.pintada
            .borrow()
            .as_ref()
            .is_some_and(|(b, _)| b.pastilla.contiene(l))
    }

    /// El raton se movio: el resalte le sigue. Dice si hay que repintar.
    pub(super) fn mover_raton(&mut self, l: Option<Punto>) -> bool {
        let ahora = l.and_then(|l| self.en(l));
        let cambia = ahora != self.sobre;
        self.sobre = ahora;
        cambia
    }

    /// **La pinta** en su franja de la lista (sin franja, o con `tapada`,
    /// nada, y olvida donde estaba). `chats_puesta`: se ve la lista de chats
    /// (no Funciones), y Chats va resaltada.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pintar(
        &self,
        p: &Pintor,
        d: &Disposicion,
        tema: &Tema,
        escala: u32,
        textos: &Catalogo,
        sincro: (f32, bool),
        chats_puesta: bool,
        tapada: bool,
    ) {
        let franja = d.franja_barra_inferior();
        let celdas = self.celdas();
        let Some(barra) = (!tapada)
            .then(|| ui::disponer(franja, escala, celdas.len()))
            .flatten()
        else {
            self.pintada.replace(None);
            return;
        };
        let e = escala as f32 / 100.0;
        // **Flotante**: sin fondo detras, la lista se ve pasar por debajo.
        // Solo la pastilla, del color del buscador, con su filete y una
        // sombra suave que la separa de lo de detras.
        let pastilla = rf(barra.pastilla);
        let radio = pastilla.alto / 2.0;
        for (i, alfa) in [0.10_f32, 0.06, 0.03].iter().enumerate() {
            let d = (i as f32 + 1.0) * 2.0 * e;
            let r = RectF {
                x: pastilla.x - d,
                y: pastilla.y - d + 2.0 * e,
                ancho: pastilla.ancho + 2.0 * d,
                alto: pastilla.alto + 2.0 * d,
            };
            p.rellenar_redondeado(r, radio + d, con_alfa(Color::NEGRO, *alfa));
        }
        p.rellenar_redondeado(pastilla, radio, tema.buscador);
        p.trazar_redondeado(pastilla, radio, (1.0 * e).max(1.0), tema.separador);
        for (c, r) in celdas.iter().zip(&barra.celdas) {
            // Sin los chats, «Inicio» (Funciones) es siempre lo puesto.
            let puesta = *c == Celda::Chats && (chats_puesta || !con_chats());
            pintar_celda(
                p,
                *c,
                *r,
                Estilo {
                    puesta,
                    sobre: self.sobre == Some(*c),
                    con_etiqueta: barra.con_etiquetas,
                },
                tema,
                e,
                textos,
                sincro,
            );
        }
        self.pintada.replace(Some((barra, celdas)));
    }
}

#[derive(Clone, Copy)]
struct Estilo {
    puesta: bool,
    sobre: bool,
    con_etiqueta: bool,
}

/// Lo de cada celda: su icono y su etiqueta corta.
fn icono_y_etiqueta(c: Celda, textos: &Catalogo) -> (&'static Icono, String) {
    match c {
        Celda::Chats if con_chats() => (&mi::FORUM, textos.t("barra-chats")),
        Celda::Chats => (&mi::GRID_VIEW, textos.t("barra-inicio")),
        Celda::Hueco(_, a) => (icono(a), textos.t(a.clave_corta())),
        Celda::Sincro => (&super::SINCRO, textos.t("barra-sincro")),
        Celda::Ajustes => (&mi::SETTINGS, textos.t("barra-ajustes")),
    }
}

/// **Una celda**: el icono y, si cabe, su etiqueta corta debajo en una
/// linea; si no cabe, la letra se encoge (hasta `LETRA_MINIMA`) antes que
/// cortarse. La puesta (Chats), con el color del acento y su fondo.
#[allow(clippy::too_many_arguments)]
fn pintar_celda(
    p: &Pintor,
    c: Celda,
    r: Rect,
    estilo: Estilo,
    tema: &Tema,
    e: f32,
    textos: &Catalogo,
    sincro: (f32, bool),
) {
    let caja = rf(r);
    let radio = caja.alto.min(caja.ancho) / 2.0;
    if estilo.puesta {
        p.rellenar_redondeado(caja, radio, con_alfa(tema.enviar, 0.16));
    } else if estilo.sobre {
        p.rellenar_redondeado(caja, radio, con_alfa(tema.texto, 0.08));
    }
    let tinta = if estilo.puesta {
        tema.enviar
    } else {
        con_alfa(tema.texto, 0.82)
    };
    let (icono, etiqueta) = icono_y_etiqueta(c, textos);
    let lado = ui::ICONO as f32 * e;
    let tam_max = ui::LETRA * e;
    let ancho_texto = (caja.ancho - 4.0 * e).max(0.0);
    // La letra que cabe: de su tamano hacia abajo, a medios puntos.
    let (tam, alto_texto) = if estilo.con_etiqueta {
        let mut tam = tam_max;
        let mut medida = p.medir_texto(&etiqueta, tam);
        while medida.0 > ancho_texto && tam > ui::LETRA_MINIMA * e {
            tam = (tam - 0.5 * e).max(ui::LETRA_MINIMA * e);
            medida = p.medir_texto(&etiqueta, tam);
        }
        (tam, medida.1)
    } else {
        (0.0, 0.0)
    };
    let hueco = if estilo.con_etiqueta { 2.0 * e } else { 0.0 };
    let alto = lado + hueco + alto_texto;
    let y0 = caja.y + (caja.alto - alto) / 2.0;
    let icono_caja = RectF {
        x: caja.x + (caja.ancho - lado) / 2.0,
        y: y0,
        ancho: lado,
        alto: lado,
    };
    if c == Celda::Sincro {
        // Sincronizando gira; si la ultima vuelta fallo, su marca roja hasta
        // pulsarla (lo del boton de la fila de antes).
        let (giro, fallo) = sincro;
        let centro = (icono_caja.x + lado / 2.0, icono_caja.y + lado / 2.0);
        p.girado(centro, giro, |p| p.icono(icono, icono_caja, tinta));
        if fallo && giro == 0.0 {
            super::pintar_marca_de_fallo(p, icono_caja, tema.buscador);
        }
    } else {
        p.icono(icono, icono_caja, tinta);
    }
    if estilo.con_etiqueta {
        let (w, _) = p.medir_texto(&etiqueta, tam);
        let x = caja.x + ((caja.ancho - w.min(ancho_texto)) / 2.0).max(0.0);
        p.texto_linea(&etiqueta, x, y0 + lado + hueco, tam, ancho_texto, tinta);
    }
}

// --- Los menus ------------------------------------------------------------

/// **El menu de un hueco** (clic derecho): «Vacio» y cada acceso que se ve
/// ahora; el puesto, con la marca. Elegir en un hueco lo que ya esta en el
/// otro los cambia de sitio.
pub(super) fn menu_del_hueco(h: Huecos, cual: usize, textos: &Catalogo) -> Vec<EntradaMenu> {
    let puesto = h.de(cual);
    let mut v = vec![entrada(
        Some(if puesto.is_none() {
            &mi::CHECK
        } else {
            &mi::CLOSE
        }),
        textos.t("barra-vacio"),
        Accion::BarraPoner(cual, None),
    )];
    for a in Acceso::TODOS.into_iter().filter(|a| se_ve(*a)) {
        v.push(entrada(
            Some(if puesto == Some(a) {
                &mi::CHECK
            } else {
                icono(a)
            }),
            textos.t(&a.clave_nombre()),
            Accion::BarraPoner(cual, Some(a)),
        ));
    }
    if !h.es_la_de_fabrica() {
        v.push(
            entrada(
                Some(&mi::REPLAY),
                textos.t("barra-de-fabrica"),
                Accion::BarraDeFabrica,
            )
            .separada(),
        );
    }
    v
}

/// **«Personalizar la barra»**: los dos huecos con lo que llevan (cada uno
/// abre su menu) y «Como de fabrica».
pub(super) fn menu_personalizar(h: Huecos, textos: &Catalogo) -> Vec<EntradaMenu> {
    let mut v: Vec<EntradaMenu> = (0..2)
        .map(|i| {
            let mut args = fluent_bundle::FluentArgs::new();
            args.set("n", i + 1);
            let que = match h.de(i) {
                Some(a) => textos.t(&a.clave_nombre()),
                None => textos.t("barra-vacio"),
            };
            entrada(
                Some(h.de(i).map_or(&mi::CLOSE, icono)),
                format!("{} · {que}", textos.t_args("barra-hueco", &args)),
                Accion::BarraElegirHueco(i),
            )
        })
        .collect();
    if !h.es_la_de_fabrica() {
        v.push(
            entrada(
                Some(&mi::REPLAY),
                textos.t("barra-de-fabrica"),
                Accion::BarraDeFabrica,
            )
            .separada(),
        );
    }
    v
}

/// La entrada «Personalizar la barra» (para el menu del «⋮»).
pub(super) fn entrada_personalizar(textos: &Catalogo) -> EntradaMenu {
    entrada(
        Some(&mi::EDIT),
        textos.t("barra-personalizar"),
        Accion::BarraPersonalizar,
    )
    .separada()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_hueco_de_funciones_hace_lo_de_su_mosaico() {
        for a in Acceso::TODOS {
            match a.mosaico() {
                Some(n) => assert_eq!(mosaico(a).map(|f| f.nombre()), Some(n), "{a:?}"),
                None => assert!(mosaico(a).is_none()),
            }
        }
    }

    #[test]
    fn los_textos_de_la_barra_estan_en_espanol() {
        let t = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        for a in Acceso::TODOS {
            for clave in [a.clave_corta().to_string(), a.clave_nombre()] {
                let dicho = t.t(&clave);
                assert!(!dicho.is_empty() && dicho != clave, "{clave}");
            }
        }
        for clave in [
            "barra-chats",
            "barra-inicio",
            "barra-sincro",
            "barra-ajustes",
            "barra-vacio",
            "barra-de-fabrica",
            "barra-personalizar",
            "barra-canciones",
            "biblioteca-cantar",
        ] {
            assert_ne!(t.t(clave), clave, "{clave}");
        }
    }

    #[test]
    fn el_menu_de_un_hueco_marca_lo_puesto_y_ofrece_vaciarlo() {
        let t = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let v = menu_del_hueco(Huecos::default(), 0, &t);
        assert_eq!(v[0].accion, Accion::BarraPoner(0, None));
        assert!(
            v.iter()
                .any(|e| e.accion == Accion::BarraPoner(0, Some(Acceso::Tareas))),
            "lo del otro hueco tambien se ofrece (se cambian de sitio)"
        );
        assert!(
            !v.iter().any(|e| e.accion == Accion::BarraDeFabrica),
            "de fabrica, sin «Como de fabrica»"
        );
        let cambiada = Huecos::default().con(1, None);
        let v = menu_personalizar(cambiada, &t);
        assert_eq!(v.len(), 3);
        assert_eq!(v[2].accion, Accion::BarraDeFabrica);
    }
}
