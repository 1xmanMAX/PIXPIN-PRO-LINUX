//! **La tarjeta de una tarea en el tablero, como la de Android** (0.279,
//! `TodasLasTareasActivity.Tarjeta`, 9-dic-2026). El usuario: «no trajiste
//! las funciones de tareas, traelas como son en Android». Antes cada tarea
//! era un cuadrado con su primera foto de fondo o el degradado de su lista;
//! ahora es la tarjeta del telefono:
//!
//! - la **raya del color de su lista** a la izquierda;
//! - la **casilla** arriba a la izquierda (lo unico que la tacha);
//! - a su lado el **titulo**, con el punto de la urgencia delante y lo
//!   buscado resaltado; debajo las **chapitas** (urgencia, #etiquetas, la
//!   prioridad de Jev con su porque), la **nota**, las **miniaturas** de sus
//!   imagenes (un clic pinea la imagen), la **hora** a la que avisa (en rojo
//!   si ya paso), la **chapa de como avisa** (un clic deja elegir otro
//!   nivel) y la **edad**;
//! - arriba a la derecha el **«⋮»**, su menu (el del boton derecho);
//! - debajo, a todo lo ancho, sus **subtareas**: la fila de progreso
//!   «▸ ▬▬▬ 2/5» (un clic las despliega; desplegadas solas si la tarea o una
//!   subtarea suya es la elegida como padre) y un renglon por subtarea con su
//!   casilla, su texto (hasta tres renglones) y su «⋮».
//!
//! Lo hecho es la misma tarjeta, atenuada y tachada. Donde va cada pieza lo
//! dice `pindesk_ui::tarjeta_kanban`, que tiene sus pruebas; aqui se lee la
//! tarea, se mide y se pinta.

use super::*;
use crate::tareas::frase::{self, Chapa, NOTA, Urgencia};
use pindesk_ui::tarjeta_kanban as tk;

/// La letra del titulo (`bodyLarge`), la de la nota (`bodySmall`), la de la
/// hora y la chapa (`labelMedium`), la del pie (`labelSmall`) y la de una
/// subtarea (`bodyMedium`), en pixeles logicos.
const LETRA_TITULO: f32 = 15.5;
const LETRA_NOTA: f32 = 12.5;
const LETRA_HORA: f32 = 12.5;
const LETRA_PIE: f32 = 11.5;
const LETRA_SUB: f32 = 13.5;
/// El alto de la chapa de como avisa.
const ALTO_CHAPA_NIVEL: f32 = 22.0;
/// El rojo de la hora que ya paso sin sonar (`0xFFFF6B6B` del movil).
fn rojo_pasada() -> Color {
    pal().rojo_texto
}

/// Lo que se ensena de una tarea, ya leido de su texto.
struct Piezas {
    titulo: String,
    urgencia: Option<Color>,
    chapas: Vec<Chapa>,
    nota: Option<String>,
    /// «⏰ hoy 10:00» y si ya paso.
    hora: Option<(String, bool)>,
    /// «🔔 Tarjeta · hoy 10:00» y si llama (lo que no es la tarjeta).
    nivel: Option<(String, bool)>,
    pie: Option<String>,
}

/// «hoy 10:00», «mañana 10:00», «12 dic 10:00»: cuando avisa, como lo dice
/// Android, en el idioma de la app.
pub(super) fn texto_de_cuando(hora: i64, ahora: i64, textos: &Catalogo) -> String {
    let mut a = fluent_bundle::FluentArgs::new();
    match tk::cuando(hora, ahora) {
        tk::Cuando::Hoy(h) => {
            a.set("hora", h);
            textos.t_args("tareas6-hora-hoy", &a)
        }
        tk::Cuando::Manana(h) => {
            a.set("hora", h);
            textos.t_args("rec-manana-a-las", &a)
        }
        tk::Cuando::Ayer(h) => {
            a.set("hora", h);
            textos.t_args("tareas6-hora-ayer", &a)
        }
        tk::Cuando::Dia {
            dia,
            mes,
            anio,
            hora,
        } => {
            a.set("numero", dia.to_string());
            a.set("mes", textos.t(&format!("fecha-mes-{mes}")));
            a.set("hora", hora);
            match anio {
                Some(y) => {
                    a.set("anio", y.to_string());
                    textos.t_args("tareas6-hora-dia-anio", &a)
                }
                None => textos.t_args("tareas6-hora-dia", &a),
            }
        }
    }
}

/// El nivel con que avisa la tarea `f` de la lista `l` (el elegido a mano o
/// el de Ajustes).
pub(super) fn nivel_de(e: &Estado, l: &Lista, f: &Fila) -> pindesk_frase::avisos::Nivel {
    pindesk_frase::avisos::nivel(
        &e.niveles,
        &l.codigo,
        &crate::tareas::sin_hora(&f.crudo),
        crate::avisos_de_tareas::ajustes().nivel(),
    )
}

fn piezas(e: &Estado, l: &Lista, f: &Fila, textos: Option<&Catalogo>) -> Piezas {
    let m = frase::marcas(&f.texto);
    let urgencia = match m.urgencia {
        Urgencia::MuyUrgente => Some(crate::tareas::chapitas::ROJO),
        Urgencia::Normal => None,
        _ => Some(crate::tareas::chapitas::AMBAR),
    };
    let prioridad = f.prioridad.filter(|_| !f.hecha);
    let chapas = frase::a_la_vista_con(&f.texto, None, prioridad).chapas;
    let nota = m
        .nota
        .as_deref()
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(|n| format!("{NOTA} {n}"));
    let ahora = pindesk_shell::entorno::ahora_local_ms();
    let con_hora = crate::tareas::hora_de_tarea(&f.texto).filter(|_| !f.hecha);
    // Sin catalogo (al medir) los textos no hacen falta: solo si van.
    let hora = con_hora.map(|h| {
        let t = textos.map_or_else(String::new, |t| {
            format!("{} {}", crate::tareas::RELOJ, texto_de_cuando(h, ahora, t))
        });
        (t, tk::hora_pasada(h, ahora))
    });
    let nivel = con_hora.map(|h| {
        let n = nivel_de(e, l, f);
        let t = textos.map_or_else(String::new, |t| {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("cuando", texto_de_cuando(h, ahora, t));
            t.t_args(&format!("tareas6-chapa-{}", n.numero()), &a)
        });
        (t, n.llama())
    });
    let pie = match textos {
        Some(t) => edad(f, e.hoy, t),
        None => f.creada.map(|_| String::new()),
    };
    Piezas {
        titulo: m.titulo.trim().to_string(),
        urgencia,
        chapas,
        nota,
        hora,
        nivel,
        pie,
    }
}

/// El alto de un renglon de la letra `tam`.
fn renglon(p: &Pintor, tam: f32) -> f32 {
    p.medir_texto("Ag", tam).1
}

/// `texto` cortado a `n` renglones de `ancho` con la letra `tam`.
fn a_renglones(p: &Pintor, texto: &str, tam: f32, ancho: f32, n: usize) -> String {
    let max = renglon(p, tam) * n as f32 + 1.0;
    rejilla::recortar_a_renglones(texto, max, &mut |t| p.medir_texto_ajustado(t, tam, ancho).1)
}

/// La clave de las subtareas abiertas de una tarea: su lista y lo que dice.
pub(super) fn clave_de_subs(l: &Lista, f: &Fila) -> (String, String) {
    (l.clave(), f.crudo.clone())
}

/// Si la tarea elegida como padre es `f` o una de sus subtareas.
fn padre_dentro(e: &Estado, l: &Lista, f: &Fila) -> bool {
    let Some(p) = e.sub_de.as_ref().map(SubDe::padre) else {
        return false;
    };
    let clave = l.clave();
    p.es(&clave, f.indice, &f.crudo) || f.subtareas.iter().any(|s| p.es(&clave, s.indice, &s.crudo))
}

/// Lo que lleva la tarjeta de `f` de `ancho` (en pixeles logicos al 100 %,
/// sin escala): lo que mide cada pieza.
fn contenido(
    e: &Estado,
    p: &Pintor,
    l: &Lista,
    f: &Fila,
    pz: &Piezas,
    ancho: f32,
    s: f32,
) -> tk::Contenido {
    let texto_ancho = tk::ancho_del_texto(ancho) * s;
    let titulo = if pz.titulo.is_empty() {
        0.0
    } else {
        let menos = if pz.urgencia.is_some() {
            (tk::PUNTO + tk::AIRE_PUNTO) * s
        } else {
            0.0
        };
        p.medir_texto_ajustado(&pz.titulo, LETRA_TITULO * s, (texto_ancho - menos).max(1.0))
            .1
            / s
    };
    let nota = pz.nota.as_ref().map_or(0.0, |n| {
        let t = a_renglones(p, n, LETRA_NOTA * s, texto_ancho, tk::RENGLONES_NOTA);
        p.medir_texto_ajustado(&t, LETRA_NOTA * s, texto_ancho).1 / s
    });
    let subtareas = (!f.subtareas.is_empty()).then(|| {
        let abierta = e.subs_abiertas.contains(&clave_de_subs(l, f));
        let desplegada = tk::desplegada(abierta, padre_dentro(e, l, f));
        let renglones = if desplegada {
            f.subtareas
                .iter()
                .map(|sub| {
                    let w = tk::ancho_del_texto_de_sub(ancho, sub.nivel) * s;
                    let t = a_renglones(p, &sub.texto, LETRA_SUB * s, w, tk::RENGLONES_SUB);
                    tk::alto_de_renglon(p.medir_texto_ajustado(&t, LETRA_SUB * s, w).1 / s)
                })
                .collect()
        } else {
            Vec::new()
        };
        tk::Subtareas {
            desplegada,
            renglones,
        }
    });
    tk::Contenido {
        titulo,
        chapas: if pz.chapas.is_empty() {
            0.0
        } else {
            crate::tareas::chapitas::ALTO
        },
        nota,
        imagenes: f.imagenes.len(),
        hora: if pz.hora.is_some() {
            renglon(p, LETRA_HORA * s) / s
        } else {
            0.0
        },
        nivel: if pz.nivel.is_some() {
            ALTO_CHAPA_NIVEL
        } else {
            0.0
        },
        pie: if pz.pie.is_some() {
            renglon(p, LETRA_PIE * s) / s
        } else {
            0.0
        },
        subtareas,
    }
}

/// **Lo que mide la tarjeta** de la tarea `(li, fi)` a `ancho` (ya con la
/// escala `s`).
pub(super) fn alto(e: &Estado, p: &Pintor, li: usize, fi: usize, ancho: f32, s: f32) -> f32 {
    let Some((l, f)) = e.fila(li, fi) else {
        return tk::CASILLA * s;
    };
    let pz = piezas(e, l, f, None);
    let c = contenido(e, p, l, f, &pz, ancho / s, s);
    tk::disponer(ancho / s, &c).alto * s
}

/// Una caja de la tarjeta (sin escala, desde su esquina) en la ventana.
fn en(c: tk::Caja, r: RectF, s: f32) -> RectF {
    RectF {
        x: r.x + c.x * s,
        y: r.y + c.y * s,
        ancho: c.ancho * s,
        alto: c.alto * s,
    }
}

/// **Pinta la tarjeta** de la tarea `(li, fi)` en `r`.
#[allow(clippy::too_many_arguments)] // estado, pintor, tarea, sitio, escala, palabras y textos
pub(super) fn pintar(
    e: &mut Estado,
    p: &Pintor,
    li: usize,
    fi: usize,
    r: RectF,
    s: f32,
    palabras: &[String],
    textos: &Catalogo,
) {
    let Some((l, f)) = e.fila(li, fi).map(|(l, f)| (l.clone(), f.clone())) else {
        return;
    };
    let pz = piezas(e, &l, &f, Some(textos));
    let c = contenido(e, p, &l, &f, &pz, r.ancho / s, s);
    let d = tk::disponer(r.ancho / s, &c);
    let encima = e.encima == Some(tarjetas::Pieza::Tarjeta(li, fi));
    let foco = e.foco == Foco::Tarjeta(li, fi);
    let (color, _) = degradado_de_lista(e, li);
    let atenuar = if f.hecha { 0.55 } else { 1.0 };
    let tinta = con_alfa(pal().texto, atenuar);
    let suave = con_alfa(pal().texto, 0.62 * atenuar);
    let radio = crate::v2::RADIO_TARJETA * s;

    // La tarjeta de cristal: la de todas las ventanas v2.
    crate::v2::tarjeta::fondo(p, r, encima, foco, s);
    // **Elegida como padre** (Android `9605801d`): un velo suave y un filo
    // del acento; lo que se escriba arriba ira dentro.
    if e.sub_de
        .as_ref()
        .is_some_and(|d| d.padre().es(&l.clave(), f.indice, &f.crudo))
    {
        let t = en(d.tarea, r, s);
        p.rellenar_redondeado(t, radio, con_alfa(pal().acento, 0.14));
        p.trazar_redondeado(
            encoger(t, 1.0 * s),
            radio - 1.0 * s,
            2.0 * s,
            con_alfa(pal().acento, 0.9),
        );
    }
    // **Resaltada** un momento, la tarea a la que se fue desde Programadas o
    // el Horario: un filo de su color.
    if e.resaltada
        .as_ref()
        .is_some_and(|(k, c, _)| *k == l.clave() && *c == f.crudo)
    {
        p.trazar_redondeado(encoger(r, 1.0 * s), radio, 2.0 * s, color);
    }
    // La tarjeta entera da el foco (y, sin arrastrar, la elige como padre);
    // lo de dentro se apunta despues y gana.
    e.botones.zona(r, Accion::Enfocar(li, fi));

    // La raya de su lista, a la izquierda: las tareas de una lista se
    // reconocen de lejos.
    p.rellenar_redondeado(
        en(d.raya, r, s),
        2.0 * s,
        con_alfa(color, if f.hecha { 0.4 } else { 1.0 }),
    );

    pintar_casilla(
        e,
        p,
        en(d.casilla, r, s),
        (li, fi),
        f.hecha,
        false,
        f.hecha,
        s,
    );

    let tx = r.x + d.texto_x * s;
    let ancho_t = d.texto_ancho * s;
    // El titulo, con el punto de su urgencia delante.
    if let Some(y) = d.titulo {
        let y = r.y + y * s;
        let mut x = tx;
        if let Some(u) = pz.urgencia {
            let alto_l = renglon(p, LETRA_TITULO * s);
            p.circulo(
                (x + tk::PUNTO / 2.0 * s, y + alto_l / 2.0),
                tk::PUNTO / 2.0 * s,
                con_alfa(u, atenuar),
            );
            x += (tk::PUNTO + tk::AIRE_PUNTO) * s;
        }
        pintar_texto_tarea(
            p,
            &pz.titulo,
            x,
            y,
            (tx + ancho_t - x).max(1.0),
            Letra {
                tam: LETRA_TITULO * s,
                negrita: false,
            },
            palabras,
            tinta,
            f.hecha,
            false,
            s,
        );
    }
    // Las chapitas; pulsada una, se buscan las que la llevan.
    if let Some(y) = d.chapas {
        let cajas = crate::tareas::chapitas::pintar(
            p,
            &pz.chapas,
            tx,
            r.y + y * s,
            ancho_t,
            crate::tareas::chapitas::Sobre::del_tema(),
            s,
            textos,
        );
        let (_, arriba) = e.alturas(s);
        for (c, k) in cajas {
            e.botones.zona(c, Accion::BuscarChapa(li, fi, k));
            // La de Jev dice su porque al pasar el raton (no la tapa la
            // barra de arriba).
            if let (Some(Chapa::Prioridad(_)), Some(m)) = (pz.chapas.get(k), &f.motivo)
                && e.botones.encima(RectF {
                    y: c.y.max(arriba),
                    alto: c.y + c.alto - c.y.max(arriba),
                    ..c
                })
            {
                e.pista_de_jev = Some((c, crate::tareas::chapitas::pista_de_jev(m, textos)));
            }
        }
    }
    if let (Some(y), Some(nota)) = (d.nota, &pz.nota) {
        let t = a_renglones(p, nota, LETRA_NOTA * s, ancho_t, tk::RENGLONES_NOTA);
        p.texto_ajustado(&t, tx, r.y + y * s, LETRA_NOTA * s, ancho_t, suave);
    }
    // Las miniaturas, de 48, en una fila; un clic pinea la imagen.
    if let Some(y) = d.imagenes {
        let lado = tk::MINIATURA * s;
        let y = r.y + y * s;
        for k in 0..f.imagenes.len() {
            let x = tx + k as f32 * (lado + tk::ENTRE_MINIATURAS * s);
            if x + lado > tx + ancho_t + 0.5 {
                break;
            }
            let c = RectF {
                x,
                y,
                ancho: lado,
                alto: lado,
            };
            let foto = e
                .ruta_de(&l, &f, k)
                .and_then(|ruta| e.minis.ya(&ruta).map(|(b, iw, ih)| (b.clone(), iw, ih)));
            p.rellenar_redondeado(c, 6.0 * s, velo(0.08));
            // Una grabacion o un archivo (Android 0.280): su chapa con el
            // icono; un clic la abre con su programa.
            let tipo = pindesk_proyecto::adjuntos_de_tarea::tipo(&f.imagenes[k]);
            let icono_adjunto = match tipo {
                pindesk_proyecto::adjuntos_de_tarea::Tipo::Audio => Some(&mi::RECORD_VOICE_OVER),
                pindesk_proyecto::adjuntos_de_tarea::Tipo::Archivo => Some(&mi::DESCRIPTION),
                pindesk_proyecto::adjuntos_de_tarea::Tipo::Imagen => None,
            };
            if let Some(icono) = icono_adjunto {
                p.rellenar_redondeado(c, 6.0 * s, con_alfa(pal().acento, 0.16));
                p.icono(icono, encoger(c, 12.0 * s), pal().acento);
                if e.botones.encima(c) {
                    p.trazar_redondeado(c, 6.0 * s, 1.0 * s, velo(0.4));
                }
                e.botones.zona(c, Accion::Imagen(li, fi, k));
                continue;
            }
            match foto {
                Some((b, iw, ih)) => {
                    if p.empujar_recorte_redondeado(c, 6.0 * s) {
                        crate::miniaturas::pintar_recortado(p, &b, c, iw, ih);
                        if f.hecha {
                            p.rellenar(c, con_alfa(pal().fondo, 0.45));
                        }
                        p.soltar_recorte_redondeado();
                    }
                }
                // Aun no llego a este equipo: su hueco con el icono.
                None => p.icono(&mi::IMAGE, encoger(c, 12.0 * s), velo(0.35)),
            }
            if e.botones.encima(c) {
                p.trazar_redondeado(c, 6.0 * s, 1.0 * s, velo(0.4));
            }
            e.botones.zona(c, Accion::Imagen(li, fi, k));
        }
    }
    // La hora a la que suena; en rojo si ya paso sin sonar.
    if let (Some(y), Some((t, pasada))) = (d.hora, &pz.hora) {
        let color = if *pasada { rojo_pasada() } else { pal().acento };
        p.texto_linea(t, tx, r.y + y * s, LETRA_HORA * s, ancho_t, color);
    }
    // Como avisa a esa hora; un clic deja elegir otro nivel.
    if let (Some(y), Some((t, llama))) = (d.nivel, &pz.nivel) {
        let tam = LETRA_HORA * s;
        let (tw, th) = p.medir_texto(t, tam);
        let alto_c = ALTO_CHAPA_NIVEL * s;
        let chapa = RectF {
            x: tx,
            y: r.y + y * s,
            ancho: (tw + 16.0 * s).min(ancho_t),
            alto: alto_c,
        };
        let tinta_c = if *llama {
            pal().acento
        } else {
            con_alfa(pal().texto, 0.7)
        };
        if *llama {
            p.rellenar_redondeado(chapa, alto_c / 2.0, con_alfa(pal().acento, 0.16));
        }
        if e.botones.encima(chapa) {
            p.rellenar_redondeado(chapa, alto_c / 2.0, velo(0.06));
        }
        p.trazar_redondeado(
            chapa,
            alto_c / 2.0,
            1.0 * s,
            con_alfa(tinta_c, if *llama { 0.5 } else { 0.35 }),
        );
        p.texto_linea(
            t,
            chapa.x + 8.0 * s,
            chapa.y + (alto_c - th) / 2.0,
            tam,
            chapa.ancho - 16.0 * s,
            tinta_c,
        );
        e.botones.zona(chapa, Accion::NivelDe(li, fi));
    }
    if let (Some(y), Some(t)) = (d.pie, &pz.pie) {
        p.texto_linea(t, tx, r.y + y * s, LETRA_PIE * s, ancho_t, suave);
    }

    // El «⋮»: su menu, el mismo del boton derecho.
    let mas = en(d.mas, r, s);
    pintar_mas(e, p, mas, Accion::Mas(li, fi), 20.0 * s);

    // Las subtareas, debajo de la tarea y a todo lo ancho.
    if let Some(pr) = d.progreso {
        pintar_progreso(
            e,
            p,
            (li, fi),
            &f,
            en(pr, r, s),
            c.subtareas.as_ref(),
            atenuar,
            s,
        );
        for (k, caja) in d.subtareas.iter().enumerate() {
            if let Some(sub) = f.subtareas.get(k) {
                pintar_subtarea(e, p, (li, fi, k), &l, sub, en(*caja, r, s), atenuar, s);
            }
        }
    }
}

/// El «⋮» de `caja`: su icono en medio, mas claro con el raton encima.
fn pintar_mas(e: &mut Estado, p: &Pintor, caja: RectF, a: Accion, icono: f32) {
    let sobre = e.botones.encima(caja);
    if sobre {
        p.rellenar_redondeado(caja, caja.ancho / 2.0, velo(0.1));
    }
    p.icono(
        &mi::MORE_VERT,
        crate::v2::geom::centrado((caja.x + caja.ancho / 2.0, caja.y + caja.alto / 2.0), icono),
        if sobre {
            pal().texto
        } else {
            con_alfa(pal().texto, 0.7)
        },
    );
    e.botones.zona(caja, a);
}

/// **La fila de progreso** de las subtareas: la flecha (plegadas o no), la
/// barra y «2/5». Un clic las despliega o las pliega.
#[allow(clippy::too_many_arguments)] // estado, pintor, tarea, fila, sitio, subtareas, atenuado y escala
fn pintar_progreso(
    e: &mut Estado,
    p: &Pintor,
    (li, fi): (usize, usize),
    f: &Fila,
    r: RectF,
    subs: Option<&tk::Subtareas>,
    atenuar: f32,
    s: f32,
) {
    let desplegada = subs.is_some_and(|x| x.desplegada);
    if e.botones.encima(r) {
        p.rellenar_redondeado(r, 8.0 * s, velo(0.05));
    }
    let flecha = 18.0 * s;
    p.icono(
        if desplegada {
            &mi::KEYBOARD_ARROW_DOWN
        } else {
            &mi::CHEVRON_RIGHT
        },
        RectF {
            x: r.x,
            y: r.y + (r.alto - flecha) / 2.0,
            ancho: flecha,
            alto: flecha,
        },
        con_alfa(pal().texto, 0.7 * atenuar),
    );
    let (hechas, total) = f.progreso();
    let t = mini::subtareas::texto_de_progreso((hechas, total)).unwrap_or_default();
    let tam = LETRA_HORA * s;
    let (tw, th) = p.medir_texto(&t, tam);
    p.texto(
        &t,
        r.x + r.ancho - tw - 4.0 * s,
        r.y + (r.alto - th) / 2.0,
        tam,
        con_alfa(pal().texto, 0.8 * atenuar),
    );
    let bx = r.x + flecha + 4.0 * s;
    let barra = RectF {
        x: bx,
        y: r.y + (r.alto - tk::BARRA * s) / 2.0,
        ancho: (r.x + r.ancho - tw - 12.0 * s - bx).max(0.0),
        alto: tk::BARRA * s,
    };
    p.rellenar_redondeado(barra, barra.alto / 2.0, con_alfa(pal().texto, 0.15));
    let lleno = tk::lleno(hechas, total);
    if lleno > 0.0 {
        p.rellenar_redondeado(
            RectF {
                ancho: barra.ancho * lleno,
                ..barra
            },
            barra.alto / 2.0,
            con_alfa(pal().acento, atenuar),
        );
    }
    e.botones.zona(r, Accion::PlegarSubs(li, fi));
}

/// **El renglon de una subtarea**: su sangria con las guias (una raya fina
/// por escalon, que dice de quien cuelga), su casilla, su texto (hasta tres
/// renglones) y su «⋮». Un clic en el renglon la elige como padre
/// (resaltada); el boton derecho o el «⋮», su menu.
#[allow(clippy::too_many_arguments)] // estado, pintor, sitio, lista, subtarea, caja, atenuado y escala
fn pintar_subtarea(
    e: &mut Estado,
    p: &Pintor,
    (li, fi, k): (usize, usize, usize),
    l: &Lista,
    sub: &crate::tareas::Sub,
    r: RectF,
    atenuar: f32,
    s: f32,
) {
    let elegida = e
        .sub_de
        .as_ref()
        .is_some_and(|d| d.padre().es(&l.clave(), sub.indice, &sub.crudo));
    let sx = r.x + tareas_padre::sangria(sub.nivel, tk::SANGRIA * s);
    if elegida {
        let c = RectF {
            x: sx - 4.0 * s,
            ancho: r.x + r.ancho - sx + 4.0 * s,
            ..r
        };
        p.rellenar_redondeado(c, 8.0 * s, con_alfa(pal().acento, 0.18));
        p.trazar_redondeado(c, 8.0 * s, 1.5 * s, con_alfa(pal().acento, 0.8));
    } else if e.botones.encima(r) {
        p.rellenar_redondeado(r, 8.0 * s, velo(0.05));
    }
    e.botones.zona(r, Accion::Sub(li, fi, k));
    for gx in tareas_padre::guias(sub.nivel, r.x, tk::SANGRIA * s) {
        p.linea((gx, r.y), (gx, r.y + r.alto), 1.5 * s, velo(0.18));
    }
    let casilla = RectF {
        x: sx,
        y: r.y + (r.alto - tk::SUB_CASILLA * s) / 2.0,
        ancho: tk::SUB_CASILLA * s,
        alto: tk::SUB_CASILLA * s,
    };
    if e.botones.encima(casilla) {
        p.circulo(
            (
                casilla.x + casilla.ancho / 2.0,
                casilla.y + casilla.alto / 2.0,
            ),
            14.0 * s,
            velo(0.1),
        );
    }
    p.icono(
        if sub.hecha {
            &mi::CHECK_BOX
        } else {
            &mi::CHECK_BOX_OUTLINE_BLANK
        },
        encoger(casilla, 6.0 * s),
        con_alfa(if sub.hecha { pal().acento } else { pal().gris }, atenuar),
    );
    e.botones.zona(casilla, Accion::MarcarSub(li, fi, k));
    let mas = RectF {
        x: r.x + r.ancho - tk::SUB_MAS * s,
        y: r.y + (r.alto - tk::SUB_MAS * s) / 2.0,
        ancho: tk::SUB_MAS * s,
        alto: tk::SUB_MAS * s,
    };
    let tx = casilla.x + casilla.ancho + 4.0 * s;
    let ancho = (mas.x - tx).max(1.0);
    let tam = LETRA_SUB * s;
    let t = a_renglones(p, &sub.texto, tam, ancho, tk::RENGLONES_SUB);
    let (_, th) = p.medir_texto_ajustado(&t, tam, ancho);
    let ty = r.y + (r.alto - th) / 2.0;
    let color = con_alfa(pal().texto, if sub.hecha { 0.55 } else { 1.0 } * atenuar);
    p.texto_ajustado(&t, tx, ty, tam, ancho, color);
    if sub.hecha {
        for b in p.cajas_de_trozo(&t, tam, ancho, &[], 0, t.encode_utf16().count() as u32) {
            let ly = ty + b.y + b.alto * 0.55;
            p.linea((tx + b.x, ly), (tx + b.x + b.ancho, ly), 1.2 * s, color);
        }
    }
    pintar_mas(e, p, mas, Accion::MasSub(li, fi, k), 16.0 * s);
}
