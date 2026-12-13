//! **Programadas, la pantalla de la campana** (Android
//! `RecordatoriosActivity`, `46c5bec7`, `9605801d`, `5b65b586`).
//!
//! 12-dic-2026, el dueño: en Windows la campana sacaba un menu pequeño; en
//! Android es una pantalla entera, «como si fuera un chat», con todo lo que
//! va a sonar. Ahora tambien aqui: la campana cambia la ventana de Tareas a
//! esta pantalla, con su flecha ← (o Esc) para volver al tablero.
//!
//! Lo mismo que Android, en el mismo orden:
//! - **Lo programado** de todas las listas (`pindesk_proyecto::programadas`):
//!   tareas y subtareas pendientes con hora, por dias («Vencidas» arriba y en
//!   rojo, «Hoy», «Mañana», cada fecha). Cada fila: la hora (en una vencida,
//!   con su dia encima), como avisa (🔔, 📞 o con tu voz), la tarea y su
//!   lista. Pulsarla la abre en su tarjeta; a la derecha, cambiar la hora y
//!   como avisa (la hoja unificada) y quitar el aviso. Con el boton derecho,
//!   las tres cosas en un menu.
//! - **Las notas de voz y los mensajes con aviso**, que no son tareas, con su
//!   chat y su ✕ («Quitar el recordatorio»).
//!
//! Sin «Lo que falta para que llame» de Android: son permisos del telefono
//! (alarmas exactas, pantalla completa, bateria) que el PC no tiene.

use std::collections::HashMap;
use std::path::Path;

use pindesk_geom::Rect;
use pindesk_proyecto::almacen;
use pindesk_proyecto::programadas::{self, Programada};
use pindesk_proyecto::proximos_recordatorios::{Proximo, Tipo as TipoOtro};
use pindesk_render::icono::Icono;
use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Pintor, RectF};
use pindesk_store::Catalogo;

use super::{Accion, Estado, rotulo_de_grupo, rotulo_de_programada};
use crate::lecciones::ui;
use crate::v2::color::con_alfa;
use crate::v2::{pal, velo};

/// Lo ancho que llega la lista en una ventana ancha (la del horario): como
/// una conversacion, centrada.
const ANCHO_MAX: f32 = 760.0;
const ALTO_FILA: f32 = 62.0;
const ALTO_OTRO: f32 = 54.0;
const ALTO_TITULO: f32 = 36.0;
const ENTRE_FILAS: f32 = 8.0;
const COLUMNA_HORA: f32 = 72.0;
const BOTON: f32 = 36.0;

/// Un aviso que no es una tarea (una nota de voz o un mensaje con hora), con
/// su chat.
#[derive(Debug, Clone)]
pub(super) struct Otro {
    pub(super) proyecto: String,
    chat: String,
    pub(super) p: Proximo,
}

/// La pantalla abierta: lo leido al abrirla (y al releer) y lo desplazado.
#[derive(Debug, Clone, Default)]
pub(super) struct Pantalla {
    pub(super) scroll: f32,
    alto: f32,
    secciones: Vec<programadas::Seccion>,
    pub(super) otros: Vec<Otro>,
}

impl Pantalla {
    /// La programada `k`, contando de arriba abajo por todas las secciones.
    pub(super) fn programada(&self, k: usize) -> Option<&Programada> {
        self.secciones.iter().flat_map(|s| &s.filas).nth(k)
    }

    fn cuantas(&self) -> usize {
        programadas::cuantas(&self.secciones)
    }
}

/// Lee lo programado de las listas de `e` y lo que suena en los chats. Se
/// llama al abrir la pantalla y cada vez que las listas se releen (los
/// sitios de las listas cambian), conservando lo desplazado.
pub(super) fn leer(e: &Estado, raiz: &Path, scroll: f32) -> Pantalla {
    let ahora = pindesk_shell::entorno::ahora_local_ms();
    let secciones = programadas::secciones(super::programadas(e, raiz), ahora);
    let nombres: HashMap<String, String> = almacen::Indice::leer(raiz)
        .proyectos
        .into_iter()
        .map(|f| (f.id, f.nombre))
        .collect();
    let otros = crate::tareas::llamada_directa::proximos(raiz)
        .into_iter()
        .filter(|(_, p)| p.tipo != TipoOtro::Tarea)
        .map(|(proyecto, p)| Otro {
            chat: nombres.get(&proyecto).cloned().unwrap_or_default(),
            proyecto,
            p,
        })
        .collect();
    Pantalla {
        scroll,
        alto: 0.0,
        secciones,
        otros,
    }
}

/// «7 dic» y «18:00» en una vencida (dos renglones cortos, como Android);
/// solo la hora en las demas.
pub(super) fn renglones_de_hora(
    p: &Programada,
    vencida: bool,
    textos: &Catalogo,
) -> (Option<String>, String) {
    let t = rotulo_de_programada(p, vencida, textos);
    match t.rsplit_once(" · ") {
        Some((dia, hora)) if vencida => (Some(dia.to_string()), hora.to_string()),
        _ => (None, t),
    }
}

fn tipo(p: &Programada, textos: &Catalogo) -> (&'static Icono, String) {
    match p.tipo {
        programadas::Tipo::Llamada => (&mi::CALL, textos.t("prog-tipo-llamada")),
        programadas::Tipo::Voz => (&mi::RECORD_VOICE_OVER, textos.t("prog-tipo-voz")),
        programadas::Tipo::Recordatorio => (
            &mi::NOTIFICATIONS_ACTIVE,
            textos.t("prog-tipo-recordatorio"),
        ),
    }
}

/// Un boton redondo sin fondo (un `IconButton` de Android), con un circulo
/// tenue y su pista con el raton encima. `tachado`: el icono con una raya
/// encima (`AlarmOff`).
#[allow(clippy::too_many_arguments)] // el boton, su icono, su accion y su pista
fn boton_redondo(
    e: &mut Estado,
    p: &Pintor,
    r: RectF,
    icono: &Icono,
    tachado: bool,
    accion: Accion,
    pista: String,
    pistas: &mut Option<(RectF, String)>,
    s: f32,
) {
    let tinta = con_alfa(pal().texto, 0.8);
    if e.botones.encima(r) {
        p.rellenar_redondeado(r, r.ancho / 2.0, velo(0.10));
        *pistas = Some((r, pista));
    }
    let i = crate::v2::geom::encoger(r, 8.0 * s);
    p.icono(icono, i, tinta);
    if tachado {
        p.linea(
            (i.x + 2.0 * s, i.y + 2.0 * s),
            (i.x + i.ancho - 2.0 * s, i.y + i.alto - 2.0 * s),
            2.0 * s,
            tinta,
        );
    }
    e.botones.zona(r, accion);
}

/// Pinta la pantalla entera y apunta sus zonas.
pub(super) fn pintar(e: &mut Estado, p: &Pintor, marco: Rect, s: f32, textos: &Catalogo) {
    let Some(mut pan) = e.prog.take() else {
        return;
    };
    let (w, h) = (marco.ancho as f32, marco.alto as f32);
    p.limpiar(pal().fondo);
    e.botones.vaciar();
    let todo = RectF {
        x: 0.0,
        y: 0.0,
        ancho: w,
        alto: h,
    };
    e.botones.zona(todo, Accion::Fondo);
    let arriba = crate::cabecera::ALTO * s;
    let area = RectF {
        x: 0.0,
        y: arriba,
        ancho: w,
        alto: (h - arriba).max(0.0),
    };
    let ancho = (w - 2.0 * super::MARGEN * s).min(ANCHO_MAX * s).max(0.0);
    let x = (w - ancho) / 2.0;
    pan.scroll = pan.scroll.clamp(0.0, (pan.alto - area.alto).max(0.0));
    let mut pista: Option<(RectF, String)> = None;
    let ahora = pindesk_shell::entorno::ahora_local_ms();
    let ninguna = pan.secciones.is_empty();

    p.con_recorte(area, |p| {
        let y0 = arriba + 8.0 * s - pan.scroll;
        let mut y = y0;
        let visible = |y: f32, alto: f32| y + alto >= area.y && y <= area.y + area.alto;
        if ninguna {
            let zona = RectF {
                x,
                y,
                ancho,
                alto: 260.0 * s,
            };
            crate::v2::vacio(
                p,
                zona,
                &mi::NOTIFICATIONS_ACTIVE,
                &textos.t("prog-ninguna"),
                s,
            );
            y += zona.alto;
        }
        let mut k = 0;
        for sec in &pan.secciones {
            let vencidas = sec.grupo == programadas::Grupo::Vencidas;
            if visible(y, ALTO_TITULO * s) {
                ui::negrita(
                    p,
                    &rotulo_de_grupo(sec.grupo, textos),
                    x + 4.0 * s,
                    y + 12.0 * s,
                    14.0 * s,
                    ancho,
                    if vencidas { pal().rojo } else { pal().texto },
                );
            }
            y += ALTO_TITULO * s;
            for prog in &sec.filas {
                let r = RectF {
                    x,
                    y,
                    ancho,
                    alto: ALTO_FILA * s,
                };
                if visible(r.y, r.alto) {
                    pintar_fila(
                        e,
                        p,
                        r,
                        prog,
                        k,
                        programadas::vencida(prog, ahora),
                        textos,
                        &mut pista,
                        s,
                    );
                }
                y += (ALTO_FILA + ENTRE_FILAS) * s;
                k += 1;
            }
        }
        if !pan.otros.is_empty() {
            y += 12.0 * s;
            if visible(y, ALTO_TITULO * s) {
                ui::negrita(
                    p,
                    &textos.t("prog-otros"),
                    x + 4.0 * s,
                    y + 12.0 * s,
                    14.0 * s,
                    ancho,
                    pal().texto,
                );
            }
            y += ALTO_TITULO * s;
            for (i, o) in pan.otros.iter().enumerate() {
                let r = RectF {
                    x,
                    y,
                    ancho,
                    alto: ALTO_OTRO * s,
                };
                if visible(r.y, r.alto) {
                    pintar_otro(e, p, r, o, i, ahora, textos, &mut pista, s);
                }
                y += (ALTO_OTRO + ENTRE_FILAS) * s;
            }
        }
        pan.alto = y - y0 + 24.0 * s;
    });

    // La cabecera de Android: ← Programadas, con lo pendiente debajo.
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("n", pan.cuantas() as i64);
    let subtitulo = super::mayuscula_inicial(&textos.t_args("tareas3-pendientes", &args));
    let titulo = textos.t("prog-pantalla");
    let cab = crate::cabecera::Cabecera {
        titulo: &titulo,
        subtitulo: &subtitulo,
        buscador: None,
        botones: Vec::new(),
        dia_noche: None,
        mover: Accion::Mover,
        cerrar: Accion::Cerrar,
    };
    crate::cabecera::pintar_con_volver(p, &mut e.botones, w, s, &cab, Accion::VolverDeProgramadas);
    if let Some(r) = e.botones.zona_de(Accion::VolverDeProgramadas)
        && e.botones.encima(r)
    {
        pista = Some((r, textos.t("prog-volver")));
    }
    if let Some((r, t)) = pista {
        crate::v2::pista::pintar(p, r, &t, todo, s);
    }
    if let Some(a) = &e.aviso {
        crate::v2::aviso::pintar(a, p, &mut e.botones, todo, s);
    }
    e.prog = Some(pan);
}

/// Una tarea programada: la hora y como avisa a la izquierda, la tarea y su
/// lista en medio, cambiar la hora y quitar el aviso a la derecha.
#[allow(clippy::too_many_arguments)] // la fila, su sitio, si vencio y la pista
fn pintar_fila(
    e: &mut Estado,
    p: &Pintor,
    r: RectF,
    prog: &Programada,
    k: usize,
    vencida: bool,
    textos: &Catalogo,
    pista: &mut Option<(RectF, String)>,
    s: f32,
) {
    let radio = crate::v2::RADIO_FLOTANTE * s;
    let fondo = if e.botones.encima(r) {
        pal().tarjeta_encima
    } else {
        pal().tarjeta
    };
    p.rellenar_redondeado(r, radio, fondo);
    e.botones.zona(r, Accion::ProgAbrir(k));
    let color: Color = if vencida { pal().rojo } else { pal().acento };
    // La columna de la hora.
    let (dia, hora) = renglones_de_hora(prog, vencida, textos);
    let col = COLUMNA_HORA * s;
    let tam = 13.5 * s;
    let centro = |t: &str, y: f32, tam: f32| {
        let (tw, _) = ui::medir_negrita(p, t, tam, col);
        ui::negrita(p, t, r.x + (col - tw) / 2.0 + 4.0 * s, y, tam, col, color);
    };
    let (icono, nombre_tipo) = tipo(prog, textos);
    let lado_i = 16.0 * s;
    match &dia {
        Some(d) => {
            centro(d, r.y + 6.0 * s, 11.5 * s);
            centro(&hora, r.y + 21.0 * s, tam);
        }
        None => centro(&hora, r.y + 12.0 * s, tam),
    }
    p.icono(
        icono,
        RectF {
            x: r.x + 4.0 * s + (col - lado_i) / 2.0,
            y: r.y + r.alto - lado_i - 7.0 * s,
            ancho: lado_i,
            alto: lado_i,
        },
        color,
    );
    // Los dos botones de la derecha.
    let b2 = RectF {
        x: r.x + r.ancho - 8.0 * s - BOTON * s,
        y: r.y + (r.alto - BOTON * s) / 2.0,
        ancho: BOTON * s,
        alto: BOTON * s,
    };
    let b1 = RectF {
        x: b2.x - 4.0 * s - BOTON * s,
        ..b2
    };
    boton_redondo(
        e,
        p,
        b1,
        &mi::ALARM,
        false,
        Accion::ProgHora(k),
        textos.t("prog-cambiar-hora"),
        pista,
        s,
    );
    boton_redondo(
        e,
        p,
        b2,
        &mi::ALARM,
        true,
        Accion::ProgQuitarAviso(k),
        textos.t("prog-quitar-aviso"),
        pista,
        s,
    );
    // En medio: la tarea (con ↳ si es una subtarea) y su lista · como avisa.
    let tx = r.x + 4.0 * s + col + 8.0 * s;
    let tw = (b1.x - 8.0 * s - tx).max(0.0);
    let texto = if prog.subtarea {
        format!("↳ {}", prog.texto)
    } else {
        prog.texto.clone()
    };
    p.texto_linea(&texto, tx, r.y + 11.0 * s, 14.5 * s, tw, pal().texto);
    let lista = e
        .listas
        .get(prog.lista)
        .map_or(String::new(), |l| l.titulo.clone());
    let debajo = if lista.is_empty() {
        nombre_tipo
    } else {
        format!("{lista} · {nombre_tipo}")
    };
    p.texto_linea(&debajo, tx, r.y + 35.0 * s, 12.0 * s, tw, pal().gris);
}

/// Una nota de voz o un mensaje con aviso: su icono, lo que dice, cuando
/// suena y de que chat es, y su ✕.
#[allow(clippy::too_many_arguments)] // la fila, su sitio, la hora y la pista
fn pintar_otro(
    e: &mut Estado,
    p: &Pintor,
    r: RectF,
    o: &Otro,
    i: usize,
    ahora: i64,
    textos: &Catalogo,
    pista: &mut Option<(RectF, String)>,
    s: f32,
) {
    p.rellenar_redondeado(r, crate::v2::RADIO_FLOTANTE * s, pal().tarjeta);
    let icono: &Icono = match o.p.tipo {
        TipoOtro::Llamada => &mi::CALL,
        _ => &mi::NOTIFICATIONS_ACTIVE,
    };
    let lado = 20.0 * s;
    p.icono(
        icono,
        RectF {
            x: r.x + 14.0 * s,
            y: r.y + (r.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        con_alfa(pal().texto, 0.8),
    );
    let x = RectF {
        x: r.x + r.ancho - 8.0 * s - BOTON * s,
        y: r.y + (r.alto - BOTON * s) / 2.0,
        ancho: BOTON * s,
        alto: BOTON * s,
    };
    boton_redondo(
        e,
        p,
        x,
        &mi::CLOSE,
        false,
        Accion::ProgQuitarOtro(i),
        textos.t("rec-quitar"),
        pista,
        s,
    );
    let tx = r.x + 14.0 * s + lado + 12.0 * s;
    let tw = (x.x - 8.0 * s - tx).max(0.0);
    let titulo = if o.p.titulo.trim().is_empty() {
        textos.t("rec-llamada")
    } else {
        o.p.titulo.clone()
    };
    p.texto_linea(&titulo, tx, r.y + 9.0 * s, 14.5 * s, tw, pal().texto);
    let local = pindesk_shell::entorno::a_local(o.p.cuando);
    let cuando = crate::tareas::llamada_directa::rotulo_de_hora(local, ahora, textos);
    let debajo = if o.chat.is_empty() {
        cuando
    } else {
        format!("{cuando} · {}", o.chat)
    };
    p.texto_linea(&debajo, tx, r.y + 31.0 * s, 12.0 * s, tw, pal().acento);
}
