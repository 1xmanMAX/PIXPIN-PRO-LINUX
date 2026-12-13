//! **La barra de modos de abajo** (Android `8ca28c4c`, «Timeline del dia»):
//! debajo de la caja, cuatro modos que se recuerdan
//! (`pindesk_timeline::entrada::Modo`):
//!
//! - **Teclado**: la caja de siempre (con su microfono de un clic).
//! - **Microfono**: un boton grande que **se mantiene pulsado** para hablar
//!   (o la barra espaciadora mantenida); al soltar se pasa a texto y se
//!   apunta. Soltar fuera del boton, Esc o un toque de menos de 400 ms
//!   cancela (`entrada::al_soltar`).
//! - **Camara**: la webcam (`super::super::camara`). Un clic hace una foto;
//!   mantener graba un video ligero hasta soltar. Cada uno, su momento.
//! - **Animo**: los 16 estados de animo, los usados hace poco delante; uno
//!   es un momento con su emoticono y su nombre.

use super::*;
use crate::timeline::camara::{Camarografo, Vuelta};
use pindesk_proyecto::presencial::FalloDeCamara;
use pindesk_timeline::entrada::{self, Modo as ModoDeEntrada};

/// Lo alto de la fila de modos.
const FILA: f32 = 40.0;
/// Lo alto del boton grande (microfono y camara).
const GRANDE: f32 = 56.0;
/// El lado de un estado de animo.
const ANIMO: f32 = 44.0;
/// Estados de animo por fila.
const POR_FILA: usize = 8;

const VK_ESPACIO: u32 = 0x20;

/// Mantener pulsado el boton grande (o la barra espaciadora).
pub(super) struct Mantener {
    desde: Instant,
    por_tecla: bool,
    /// En la camara: ya se pidio el video (se mantuvo lo bastante).
    video: bool,
}

#[derive(Default)]
pub(in crate::timeline) struct Barra {
    pub(super) modo: ModoDeEntrada,
    pub(super) mantener: Option<Mantener>,
    camara: Option<Camarografo>,
    /// La camara ya dijo que esta abierta.
    camara_lista: bool,
    /// Los estados de animo en su orden (los usados hace poco delante).
    animos: Vec<entrada::Animo>,
}

impl Barra {
    pub(super) fn nueva(raiz: &std::path::Path) -> Barra {
        let mut b = Barra {
            modo: ModoDeEntrada::recordado(raiz),
            animos: entrada::ordenados(&entrada::recientes(raiz)),
            ..Barra::default()
        };
        if b.modo == ModoDeEntrada::Camara {
            // La camara no se enciende sola al abrir el timeline.
            b.modo = ModoDeEntrada::Teclado;
        }
        b
    }

    /// Mientras se mantiene o la camara trabaja, el bucle mira a menudo.
    pub(super) fn activa(&self) -> bool {
        self.mantener.is_some() || (self.camara.is_some() && !self.camara_lista)
    }

    /// Si lo de abajo es la caja de escribir.
    pub(super) fn escribiendo(&self) -> bool {
        self.modo == ModoDeEntrada::Teclado
    }
}

/// Lo que ocupa lo de encima de la fila cuando no es la caja.
pub(super) fn alto_del_panel(e: &Estado, s: f32) -> f32 {
    match e.barra.modo {
        ModoDeEntrada::Teclado => 0.0,
        ModoDeEntrada::Microfono | ModoDeEntrada::Camara => GRANDE * s,
        ModoDeEntrada::Animo => {
            let filas = entrada::ANIMOS.len().div_ceil(POR_FILA);
            filas as f32 * (ANIMO + 6.0) * s - 6.0 * s
        }
    }
}

pub(super) fn alto_de_la_fila(s: f32) -> f32 {
    FILA * s
}

/// Cambiar de modo (y recordarlo). La camara se enciende al entrar en su
/// modo y se apaga al salir.
pub(super) fn cambiar(e: &mut Estado, m: ModoDeEntrada, textos: &Catalogo) {
    cancelar(e);
    e.barra.modo = m;
    m.recordar(&e.raiz);
    if m == ModoDeEntrada::Camara {
        if e.barra.camara.is_none() {
            e.barra.camara = Camarografo::abrir();
            e.barra.camara_lista = false;
            e.decir(textos.t("clase-camara-abriendo"));
        }
    } else {
        e.barra.camara = None;
        e.barra.camara_lista = false;
    }
    if m == ModoDeEntrada::Animo {
        e.barra.animos = entrada::ordenados(&entrada::recientes(&e.raiz));
    }
    if m != ModoDeEntrada::Teclado {
        e.corrigiendo = None;
    }
    e.ir_a_hoy();
}

/// Pulsar el boton grande (o la barra espaciadora).
pub(super) fn pulsar(
    e: &mut Estado,
    por_tecla: bool,
    ubicacion: &Ubicacion,
    idioma: Idioma,
    textos: &Catalogo,
) {
    if e.barra.mantener.is_some() {
        return;
    }
    e.ir_a_hoy();
    match e.barra.modo {
        ModoDeEntrada::Microfono => {
            if e.dictado.activo() {
                return;
            }
            if let Some(t) = e.dictado.pulsar(ubicacion, idioma, textos) {
                e.decir(t);
                return;
            }
        }
        ModoDeEntrada::Camara => {
            if e.barra.camara.is_none() {
                cambiar(e, ModoDeEntrada::Camara, textos);
                return;
            }
        }
        _ => return,
    }
    e.barra.mantener = Some(Mantener {
        desde: Instant::now(),
        por_tecla,
        video: false,
    });
}

/// Si se mantiene con la tecla (la suelta la tecla, no el raton).
pub(super) fn por_tecla(e: &Estado) -> Option<bool> {
    e.barra.mantener.as_ref().map(|m| m.por_tecla)
}

pub(super) fn es_la_tecla(vk: u32) -> bool {
    vk == VK_ESPACIO
}

/// Si la barra espaciadora es del boton grande ahora.
pub(super) fn tecla_de_mantener(e: &Estado, vk: u32) -> bool {
    es_la_tecla(vk)
        && matches!(
            e.barra.modo,
            ModoDeEntrada::Microfono | ModoDeEntrada::Camara
        )
        && e.detalle.is_none()
        && e.modo() == Modo::Hoy
}

/// Soltar el boton grande: `dentro` si se solto encima.
pub(super) fn soltar(e: &mut Estado, dentro: bool, textos: &Catalogo) {
    let Some(m) = e.barra.mantener.take() else {
        return;
    };
    let ms = m.desde.elapsed().as_millis() as u64;
    match e.barra.modo {
        ModoDeEntrada::Microfono => {
            if entrada::al_soltar(ms, dentro) {
                e.dictado.soltar();
            } else {
                e.dictado.cancelar();
                e.decir(textos.t(if dentro {
                    "timeline-modo-mantener"
                } else {
                    "timeline-modo-cancelado"
                }));
            }
        }
        ModoDeEntrada::Camara => {
            let Some(c) = e.barra.camara.as_mut() else {
                return;
            };
            if m.video {
                c.parar_clip(dentro);
                if !dentro {
                    e.decir(textos.t("timeline-modo-cancelado"));
                }
            } else if dentro {
                c.foto();
            }
        }
        _ => {}
    }
}

/// Esc, cambiar de modo o cerrar: lo que se mantenia no apunta nada.
pub(super) fn cancelar(e: &mut Estado) {
    let Some(m) = e.barra.mantener.take() else {
        return;
    };
    match e.barra.modo {
        ModoDeEntrada::Microfono => e.dictado.cancelar(),
        ModoDeEntrada::Camara if m.video => {
            if let Some(c) = e.barra.camara.as_mut() {
                c.parar_clip(false);
            }
        }
        _ => {}
    }
}

/// Elegir el estado de animo `k` (de los ordenados): su momento, ya.
pub(super) fn animo(e: &mut Estado, k: usize, textos: &Catalogo) {
    let Some(a) = e.barra.animos.get(k).copied() else {
        return;
    };
    let titulo = format!("{} {}", a.emoji, textos.t(a.texto));
    let cuando = Estado::ahora();
    e.cuenta += 1;
    let id = pindesk_timeline::momento::id_nuevo(cuando, e.cuenta);
    let mut m = Momento::nuevo(id, cuando, titulo, String::new());
    m.animo = Some(a.clave.to_string());
    if guardar(e, m, textos) {
        entrada::apuntar_usado(&e.raiz, a.clave);
        e.barra.animos = entrada::ordenados(&entrada::recientes(&e.raiz));
        e.decir(textos.t("timeline-apuntado"));
    }
}

fn guardar(e: &mut Estado, m: Momento, textos: &Catalogo) -> bool {
    if let Err(err) = e.almacen.anadir(&m) {
        tracing::warn!(?err, "timeline: no se pudo apuntar");
        e.decir(textos.t("timeline-no-guardado"));
        return false;
    }
    e.huella = e.almacen.huella();
    e.momentos.push(m);
    e.momentos.sort_by_key(|m| m.cuando);
    e.ir_a_hoy();
    e.abajo = true;
    true
}

fn temporal(e: &Estado, nombre: &str) -> PathBuf {
    let dir = e.raiz.join("cache");
    let _ = std::fs::create_dir_all(&dir);
    dir.join(nombre)
}

fn de_la_camara(f: FalloDeCamara, textos: &Catalogo) -> String {
    textos.t(match f {
        FalloDeCamara::SinCamara => "clase-camara-sin",
        FalloDeCamara::EnUso => "clase-camara-en-uso",
        FalloDeCamara::SinPermiso => "clase-camara-sin-permiso",
        FalloDeCamara::Otro => "clase-camara-fallo",
    })
}

/// **Cada vuelta del bucle**: el video empieza al mantener lo bastante y
/// lo que vuelve de la camara se apunta. Devuelve si hay que pintar.
pub(super) fn avanzar(e: &mut Estado, textos: &Catalogo) -> bool {
    let mut pintar = false;
    let pedir_video = e.barra.modo == ModoDeEntrada::Camara
        && e.barra
            .mantener
            .as_ref()
            .is_some_and(|m| !m.video && m.desde.elapsed().as_millis() as u64 >= entrada::TOQUE_MS);
    if pedir_video {
        let ruta = temporal(e, "timeline-video.mp4");
        if let Some(c) = e.barra.camara.as_mut() {
            c.empezar_clip(ruta);
        }
        if let Some(m) = e.barra.mantener.as_mut() {
            m.video = true;
        }
        pintar = true;
    }
    let vueltas = match e.barra.camara.as_mut() {
        Some(c) => {
            if c.grabando().is_some() {
                // El contador del video.
                pintar = true;
            }
            c.recoger()
        }
        None => return pintar,
    };
    for v in vueltas {
        pintar = true;
        match v {
            Vuelta::Abierta(Ok(())) => {
                e.barra.camara_lista = true;
                e.aviso = None;
            }
            Vuelta::Abierta(Err(f)) => {
                e.barra.camara = None;
                e.barra.mantener = None;
                e.decir(de_la_camara(f, textos));
                return true;
            }
            Vuelta::Foto(Ok(jpg)) => {
                let ruta = temporal(e, "timeline-foto.jpg");
                if let Err(err) = std::fs::write(&ruta, &jpg) {
                    tracing::warn!(?err, "timeline: la foto no se pudo escribir");
                    e.decir(textos.t("timeline-no-guardado"));
                    continue;
                }
                apuntar_medio(e, &ruta, false, 0, textos);
            }
            Vuelta::ClipParado(Some((ruta, ms))) => apuntar_medio(e, &ruta, true, ms, textos),
            Vuelta::ClipParado(None) => {}
            Vuelta::Foto(Err(f)) | Vuelta::ClipEmpezado(Err(f)) => {
                if let Some(m) = e.barra.mantener.as_mut() {
                    m.video = false;
                }
                e.decir(de_la_camara(f, textos));
            }
            Vuelta::ClipEmpezado(Ok(())) => {}
        }
    }
    pintar
}

/// Una foto o un video de la camara: su momento, ya.
fn apuntar_medio(
    e: &mut Estado,
    ruta: &std::path::Path,
    video: bool,
    duracion_ms: i64,
    textos: &Catalogo,
) {
    let cuando = Estado::ahora();
    e.cuenta += 1;
    let id = pindesk_timeline::momento::id_nuevo(cuando, e.cuenta);
    let titulo = textos.t(if video {
        "timeline-sin-titulo-video"
    } else {
        "timeline-sin-titulo-foto"
    });
    let mut m = Momento::nuevo(id.clone(), cuando, titulo, String::new());
    let base = if video { id } else { format!("{id}-1") };
    match e.almacen.mover_medio(ruta, &base) {
        Ok(n) if video => {
            m.video = Some(n);
            m.duracion_ms = duracion_ms;
        }
        Ok(n) => m.fotos.push(n),
        Err(err) => {
            tracing::warn!(?err, "timeline: lo de la camara no se pudo guardar");
            e.decir(textos.t("timeline-no-guardado"));
            return;
        }
    }
    if guardar(e, m, textos) {
        e.decir(textos.t("timeline-apuntado"));
    }
}

/// La fila de modos, abajo del todo.
pub(super) fn pintar_fila(e: &mut Estado, p: &Pintor, zona: RectF, s: f32, textos: &Catalogo) {
    let modos: [(ModoDeEntrada, &pindesk_render::icono::Icono, &str); 4] = [
        (
            ModoDeEntrada::Teclado,
            &mi::TEXT_FIELDS,
            "timeline-modo-teclado",
        ),
        (
            ModoDeEntrada::Microfono,
            &mi::MIC,
            "timeline-modo-microfono",
        ),
        (
            ModoDeEntrada::Camara,
            &mi::PHOTO_CAMERA,
            "timeline-modo-camara",
        ),
        (
            ModoDeEntrada::Animo,
            &mi::EMOJI_EMOTIONS,
            "timeline-modo-animo",
        ),
    ];
    let ancho = zona.ancho / modos.len() as f32;
    for (k, (m, icono, clave)) in modos.into_iter().enumerate() {
        let r = RectF {
            x: zona.x + k as f32 * ancho,
            y: zona.y,
            ancho,
            alto: zona.alto,
        };
        let elegido = e.barra.modo == m;
        let encima = dentro(r, e.botones.raton);
        let tinta = if elegido { ui::v2::cian() } else { pal().gris };
        if encima && !elegido {
            p.rellenar_redondeado(encoger(r, 3.0 * s), 8.0 * s, velo(0.06));
        }
        let rot = textos.t(clave);
        let (tw, th) = p.medir_texto(&rot, 12.5 * s);
        let icono_lado = 20.0 * s;
        let total = icono_lado + 6.0 * s + tw;
        let x = r.x + (r.ancho - total).max(0.0) / 2.0;
        p.icono(
            icono,
            RectF {
                x,
                y: r.y + (r.alto - icono_lado) / 2.0,
                ancho: icono_lado,
                alto: icono_lado,
            },
            tinta,
        );
        p.texto_linea(
            &rot,
            x + icono_lado + 6.0 * s,
            r.y + (r.alto - th) / 2.0,
            12.5 * s,
            r.ancho - icono_lado - 6.0 * s,
            tinta,
        );
        if elegido {
            p.rellenar_redondeado(
                RectF {
                    x: r.x + r.ancho * 0.3,
                    y: r.y + r.alto - 3.0 * s,
                    ancho: r.ancho * 0.4,
                    alto: 2.5 * s,
                },
                1.25 * s,
                ui::v2::cian(),
            );
        }
        e.botones.zona(r, Accion::ModoEntrada(m));
    }
}

/// Lo de encima de la fila cuando no es la caja: el boton grande o los
/// estados de animo.
pub(super) fn pintar_panel(e: &mut Estado, p: &Pintor, zona: RectF, s: f32, textos: &Catalogo) {
    match e.barra.modo {
        ModoDeEntrada::Teclado => {}
        ModoDeEntrada::Animo => {
            let lado = ANIMO * s;
            let hueco = ((zona.ancho - POR_FILA as f32 * lado) / (POR_FILA - 1) as f32).max(2.0);
            let animos = e.barra.animos.clone();
            for (k, a) in animos.iter().enumerate() {
                let r = RectF {
                    x: zona.x + (k % POR_FILA) as f32 * (lado + hueco),
                    y: zona.y + (k / POR_FILA) as f32 * (lado + 6.0 * s),
                    ancho: lado,
                    alto: lado,
                };
                let encima = dentro(r, e.botones.raton);
                p.rellenar_redondeado(
                    r,
                    10.0 * s,
                    if encima {
                        pal().caja_encima
                    } else {
                        pal().tarjeta
                    },
                );
                let (tw, th) = p.medir_texto(a.emoji, 22.0 * s);
                p.texto(
                    a.emoji,
                    r.x + (r.ancho - tw) / 2.0,
                    r.y + (r.alto - th) / 2.0,
                    22.0 * s,
                    pal().texto,
                );
                e.botones.zona(r, Accion::Animo(k));
                if encima {
                    let ventana = RectF {
                        x: 0.0,
                        y: 0.0,
                        ancho: 2.0 * zona.x + zona.ancho,
                        alto: zona.y + zona.alto,
                    };
                    crate::v2::pista::pintar(p, r, &textos.t(a.texto), ventana, s);
                }
            }
        }
        ModoDeEntrada::Microfono | ModoDeEntrada::Camara => {
            let r = RectF {
                alto: GRANDE * s,
                ..zona
            };
            let camara = e.barra.modo == ModoDeEntrada::Camara;
            let video = e.barra.camara.as_ref().and_then(|c| c.grabando());
            let activo = e.barra.mantener.is_some() || e.dictado.grabando() || video.is_some();
            let encima = dentro(r, e.botones.raton);
            let fondo = if activo {
                pal().rojo
            } else if encima {
                ui::aclarar(pal().acento, 0.08)
            } else {
                pal().acento
            };
            p.rellenar_redondeado(r, r.alto / 2.0, fondo);
            let rot = if let Some(d) = video {
                let seg = d.as_secs();
                let mut a = fluent_bundle::FluentArgs::new();
                a.set("tiempo", format!("{}:{:02}", seg / 60, seg % 60));
                textos.t_args("timeline-modo-grabando-video", &a)
            } else if camara && !e.barra.camara_lista {
                textos.t("clase-camara-abriendo")
            } else if activo {
                textos.t("timeline-modo-suelta")
            } else if camara {
                textos.t("timeline-modo-camara-pista")
            } else {
                textos.t("timeline-modo-microfono-pista")
            };
            let icono = if camara {
                if video.is_some() {
                    &mi::VIDEOCAM
                } else {
                    &mi::PHOTO_CAMERA
                }
            } else {
                &mi::MIC
            };
            let (tw, th) = p.medir_texto(&rot, 14.5 * s);
            let icono_lado = 26.0 * s;
            let total = icono_lado + 10.0 * s + tw;
            let x = r.x + (r.ancho - total).max(16.0 * s) / 2.0;
            p.icono(
                icono,
                RectF {
                    x,
                    y: r.y + (r.alto - icono_lado) / 2.0,
                    ancho: icono_lado,
                    alto: icono_lado,
                },
                ui::v2::BLANCO,
            );
            p.texto_linea(
                &rot,
                x + icono_lado + 10.0 * s,
                r.y + (r.alto - th) / 2.0,
                14.5 * s,
                r.ancho - icono_lado - 42.0 * s,
                ui::v2::BLANCO,
            );
            e.botones.zona(r, Accion::Mantener);
        }
    }
}
