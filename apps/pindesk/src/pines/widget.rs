//! **Los widgets del movil, como pines** (Android 0.242, 21-nov-2026):
//! «Hoy» y «Próxima clase», y la eleccion de la lista de «Lista de un grupo».
//!
//! Windows no tiene widgets en el escritorio. Lo que mas se les parece en
//! PinDesk son los pines: una ventanita encima de todo, que se pone, se mueve,
//! se estira y se quita, y que vuelve al abrir PinDesk. Asi que:
//!
//! - **Lista de un grupo** es el pin de una lista de tareas sacada del chat
//!   (el de siempre: se marca y se apunta ahi mismo). Lo nuevo es elegirla
//!   desde la bandeja ([`elegir_lista`], las que tienen algo pendiente
//!   delante) y que, si la lista se borra, el pin lo diga con su nombre y un
//!   clic deje elegir otra.
//! - **Hoy** y **Próxima clase** son dos herramientas pineadas nuevas, de
//!   solo mirar: lo que suena hoy y lo atrasado, con el proximo recordatorio;
//!   y la clase en marcha o la siguiente del horario. Se rehacen cada minuto
//!   (el latido) desde el disco; un clic abre Tareas o el Horario.
//!
//! Lo que deciden esta en `pindesk_ui::widgets`, con sus pruebas; aqui solo
//! se traduce lo de la app a esas piezas y se pinta.

use std::path::Path;

use pindesk_render::{Color, Pintor, RectF};
use pindesk_store::Catalogo;
use pindesk_ui::widgets as w;

use super::herramienta::{Herramienta, Tema, Vinculo};

/// El `cual` de cada herramienta (y su origen en el almacen: `mini:hoy`).
pub const HOY: &str = "hoy";
pub const CLASE: &str = "clase";

/// Cada cuanto se rehacen: el «En 25 min» baja de minuto en minuto.
pub const LATIDO_MS: u32 = 60_000;

/// Si `cual` es uno de los widgets de solo mirar.
pub fn es(cual: &str) -> bool {
    cual == HOY || cual == CLASE
}

/// La clave de su nombre.
pub fn clave_del_nombre(cual: &str) -> &'static str {
    if cual == CLASE {
        "widget-clase-nombre"
    } else {
        "widget-hoy-nombre"
    }
}

/// La ventana que abre un clic: Tareas o el Horario (el `WM_COMMAND` de la
/// bandeja, `crate::ID_TAREAS` y `crate::ID_HORARIO`).
pub fn comando_del_clic(cual: &str) -> u32 {
    if cual == CLASE {
        crate::ID_HORARIO
    } else {
        crate::ID_TAREAS
    }
}

/// El tamano con que nace, en pixeles fisicos.
pub fn tamano_natural(cual: &str, escala: u32) -> (u32, u32) {
    let e = |v: u32| v * escala / 100;
    if cual == CLASE {
        (e(280), e(132))
    } else {
        (e(300), e(250))
    }
}

/// **Lo que ensena el widget ahora**, ya en texto.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Contenido {
    pub titulo: String,
    /// La linea de debajo del titulo: el proximo recordatorio, o cuando es
    /// la clase.
    pub sub: String,
    /// Las filas: texto y detalle.
    pub filas: Vec<(String, String)>,
    /// Lo que se dice si no hay nada.
    pub vacio: String,
    /// El nombre grande de la clase, su detalle y el color de su asignatura.
    pub clase: Option<(String, String, u32)>,
}

/// La raiz de los datos, la de la app.
fn raiz() -> Option<std::path::PathBuf> {
    crate::oscuro::ubicacion().map(|u| u.raiz().to_path_buf())
}

/// Las listas de Tareas como las piezas de `pindesk_ui::widgets`.
fn listas(raiz: &Path) -> Vec<(w::Lista, String)> {
    crate::tareas::reunir(raiz)
        .0
        .into_iter()
        .map(|l| {
            let tareas = l
                .filas
                .iter()
                .map(|f| w::Tarea {
                    indice: f.indice,
                    texto: crate::tareas::frase::marcas(&f.texto).titulo,
                    hecha: f.hecha,
                    hora: crate::tareas::hora_de_tarea(&f.crudo),
                    llama: false,
                })
                .collect();
            (
                w::Lista {
                    codigo: l.codigo.clone(),
                    titulo: l.titulo.clone(),
                    chat: l.chat.clone(),
                    guardados: l.guardados,
                    tareas,
                },
                l.proyecto,
            )
        })
        .collect()
}

/// **Lee lo de ahora** del disco: las tareas o el horario.
pub fn leer(cual: &str, textos: &Catalogo) -> Contenido {
    let ahora = pindesk_shell::entorno::ahora_local_ms();
    let Some(raiz) = raiz() else {
        return Contenido {
            titulo: textos.t(clave_del_nombre(cual)),
            ..Default::default()
        };
    };
    if cual == CLASE {
        clase(&raiz, ahora, textos)
    } else {
        hoy(&raiz, ahora, textos)
    }
}

fn hoy(raiz: &Path, ahora: i64, textos: &Catalogo) -> Contenido {
    let listas: Vec<w::Lista> = listas(raiz).into_iter().map(|(l, _)| l).collect();
    let corta = |ms: i64| crate::recordatorios::cuando_legible(ms, ahora);
    let h = w::de_hoy(
        &listas,
        ahora,
        &corta,
        &textos.t("mini-tareas"),
        w::MAX_FILAS,
    );
    let sub = h
        .proximo
        .map(|p| {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("hora", corta(p.cuando));
            a.set("texto", p.texto);
            textos.t_args("widget-hoy-proximo", &a)
        })
        .unwrap_or_default();
    Contenido {
        titulo: textos.t("widget-hoy-nombre"),
        sub,
        filas: h.filas.into_iter().map(|f| (f.texto, f.detalle)).collect(),
        vacio: textos.t("widget-hoy-nada"),
        clase: None,
    }
}

fn clase(raiz: &Path, ahora: i64, textos: &Catalogo) -> Contenido {
    let h = crate::horario::de_disco(raiz, pindesk_ia::fechas::Momento::de_ms_locales(ahora));
    let clases: Vec<w::Clase> = h
        .clases
        .iter()
        .map(|c| w::Clase {
            dias: c.dias.clone(),
            inicio: c.inicio,
            fin: c.fin,
        })
        .collect();
    let Some(v) = w::proxima_clase(&clases, ahora, 7) else {
        return Contenido {
            titulo: textos.t("widget-clase-nombre"),
            vacio: textos.t("widget-clase-nada"),
            ..Default::default()
        };
    };
    let c = &h.clases[v.indice];
    let cuando = match w::cuando_de_clase(&v, c.fin, ahora) {
        w::Cuando::Hasta(fin) => {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("hora", format!("{}:{:02}", fin / 60, fin % 60));
            textos.t_args("widget-clase-hasta", &a)
        }
        w::Cuando::EnMinutos(n) => {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("n", n);
            textos.t_args("widget-clase-en-min", &a)
        }
        w::Cuando::Hoy => textos.t("fecha-hoy"),
        w::Cuando::Manana => textos.t("fecha-manana"),
        w::Cuando::Dia(d) => {
            let n = textos.t(&format!("galeria-dia-{d}"));
            let mut l = n.chars();
            l.next()
                .map(|p| p.to_uppercase().chain(l).collect())
                .unwrap_or(n)
        }
    };
    let detalle = std::iter::once(w::tramo(c.inicio, c.fin))
        .chain(c.aula.clone())
        .collect::<Vec<_>>()
        .join(" · ");
    // El color de su asignatura si la lista lo dice; si no, el de su nombre.
    let norma = |s: &str| s.trim().to_lowercase();
    let color = h
        .asignaturas
        .iter()
        .find(|a| norma(&a.nombre) == norma(&c.nombre))
        .and_then(|a| a.color)
        .unwrap_or_else(|| crate::horario::semana::color_por_nombre(&c.nombre));
    Contenido {
        titulo: textos.t(if v.en_curso {
            "widget-clase-ahora"
        } else {
            "widget-clase-nombre"
        }),
        sub: cuando,
        filas: Vec::new(),
        vacio: String::new(),
        clase: Some((c.nombre.clone(), detalle, color)),
    }
}

// ------------------------------------------------------------ pintarlos

fn rgb(c: u32) -> Color {
    crate::caja_dibujo::hex(c)
}

/// **Pinta el widget** en `caja` (la tarjeta del pin).
pub(super) fn pintar(
    p: &Pintor,
    caja: RectF,
    h: &Herramienta,
    escala: u32,
    t: &Tema,
    textos: &Catalogo,
) {
    let e = escala as f32 / 100.0;
    let m = 12.0 * e;
    let vacio = Contenido::default();
    let c = h.widget.as_ref().unwrap_or(&vacio);
    let titulo = if c.titulo.is_empty() {
        textos.t(clave_del_nombre(&h.cual))
    } else {
        c.titulo.clone()
    };
    let ancho = (caja.ancho - 2.0 * m).max(0.0);
    let mut y = caja.y + m;
    let tam_titulo = 15.0 * e;
    p.texto_linea(&titulo, caja.x + m, y, tam_titulo, ancho, t.texto);
    y += p.medir_texto("Ag", tam_titulo).1 + 2.0 * e;
    if !c.sub.is_empty() {
        let tam = 12.0 * e;
        p.texto_linea(&c.sub, caja.x + m, y, tam, ancho, t.acento);
        y += p.medir_texto("Ag", tam).1 + 4.0 * e;
    }
    p.rellenar(
        RectF {
            x: caja.x,
            y,
            ancho: caja.ancho,
            alto: e.max(1.0),
        },
        t.separador,
    );
    y += 8.0 * e;

    if let Some((nombre, detalle, color)) = &c.clase {
        // La clase: el punto de su color, el nombre grande y su tramo y aula.
        let r = 6.0 * e;
        let tam = 18.0 * e;
        let alto = p.medir_texto("Ag", tam).1;
        p.circulo((caja.x + m + r, y + alto / 2.0), r, rgb(*color));
        p.texto_linea(
            nombre,
            caja.x + m + 2.0 * r + 8.0 * e,
            y,
            tam,
            (ancho - 2.0 * r - 8.0 * e).max(0.0),
            t.texto,
        );
        y += alto + 4.0 * e;
        p.texto_linea(detalle, caja.x + m, y, 12.5 * e, ancho, t.apagado);
        return;
    }
    if c.filas.is_empty() {
        let tam = 13.0 * e;
        p.texto_linea(&c.vacio, caja.x + m, y + 4.0 * e, tam, ancho, t.apagado);
        return;
    }
    // Las filas, mientras quepan.
    let (tam, tam_detalle) = (13.5 * e, 11.5 * e);
    let alto_fila = p.medir_texto("Ag", tam).1 + p.medir_texto("Ag", tam_detalle).1 + 8.0 * e;
    for (texto, detalle) in &c.filas {
        if y + alto_fila > caja.y + caja.alto - 4.0 * e {
            break;
        }
        let lado = 12.0 * e;
        p.trazar(
            RectF {
                x: caja.x + m,
                y: y + 2.0 * e,
                ancho: lado,
                alto: lado,
            },
            1.5 * e,
            t.apagado,
        );
        let x = caja.x + m + lado + 8.0 * e;
        let w = (ancho - lado - 8.0 * e).max(0.0);
        p.texto_linea(texto, x, y, tam, w, t.texto);
        let yd = y + p.medir_texto("Ag", tam).1;
        p.texto_linea(detalle, x, yd, tam_detalle, w, t.apagado);
        y += alto_fila;
    }
}

// ----------------------------------------------------- lista de un grupo

/// **Elegir la lista** del pin «Lista de un grupo»: un menu con las listas de
/// Tareas, las que tienen algo pendiente delante, cada una con su chat y lo
/// que le queda. `None` si se cancela o no hay ninguna (`sin_listas`: no habia
/// ninguna lista que elegir).
pub fn elegir_lista(raiz: &Path, textos: &Catalogo) -> Result<Option<Vinculo>, SinListas> {
    let todas = listas(raiz);
    let solo: Vec<w::Lista> = todas.iter().map(|(l, _)| l.clone()).collect();
    let elegibles = w::listas_para_elegir(&solo);
    if elegibles.is_empty() {
        return Err(SinListas);
    }
    let entradas: Vec<(u32, String)> =
        std::iter::once((0, textos.t("widget-lista-configurar-titulo")))
            .chain(elegibles.iter().enumerate().map(|(i, l)| {
                let mut a = fluent_bundle::FluentArgs::new();
                a.set("n", l.pendientes as i64);
                let cuenta = if l.pendientes > 0 {
                    textos.t_args("widget-lista-pendientes", &a)
                } else {
                    textos.t("widget-lista-nada")
                };
                let chat = if l.chat == l.titulo {
                    String::new()
                } else {
                    format!(" · {}", l.chat)
                };
                (i as u32 + 1, format!("{}{chat}\t{cuenta}", l.titulo))
            }))
            .collect();
    let Some(n) = pindesk_shell::colocacion::menu_sin_duena(&entradas).filter(|n| *n > 0) else {
        return Ok(None);
    };
    let elegida = &elegibles[(n - 1) as usize];
    let proyecto = todas
        .iter()
        .find(|(l, _)| l.codigo == elegida.codigo)
        .map(|(_, p)| p.clone())
        .unwrap_or_default();
    Ok(Some(Vinculo {
        carpeta: pindesk_proyecto::almacen::carpeta(raiz, &proyecto),
        mensaje: elegida.codigo.clone(),
    }))
}

/// No hay ninguna lista de tareas que elegir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SinListas;

/// **El aviso de la lista borrada** (`EstadoDeLista::Borrada`): «"X" ya no
/// existe. Toca para elegir otra lista.», con su nombre si lo tiene.
pub fn aviso_de_borrada(titulo: &str, textos: &Catalogo) -> String {
    match w::estado_de_lista(
        &[],
        Some("borrada"),
        Some(titulo).filter(|t| !t.trim().is_empty()),
        &|_| String::new(),
        0,
    ) {
        w::EstadoDeLista::Borrada(Some(t)) => {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("titulo", t);
            textos.t_args("widget-lista-borrada", &a)
        }
        _ => textos.t("widget-lista-borrada-sin-nombre"),
    }
}

/// Pinta el pin de una lista cuyo mensaje ya no esta: su nombre tachado y el
/// aviso, que al pulsarlo deja elegir otra.
pub(super) fn pintar_borrada(
    p: &Pintor,
    caja: RectF,
    h: &Herramienta,
    escala: u32,
    t: &Tema,
    textos: &Catalogo,
) {
    let e = escala as f32 / 100.0;
    let m = 12.0 * e;
    let titulo = pindesk_proyecto::mini::titulo(&h.documento);
    let ancho = (caja.ancho - 2.0 * m).max(0.0);
    let tam = 15.0 * e;
    p.texto_linea(&titulo, caja.x + m, caja.y + m, tam, ancho, t.apagado);
    let y = caja.y + m + p.medir_texto("Ag", tam).1 + 10.0 * e;
    let aviso = aviso_de_borrada(&titulo, textos);
    p.parrafo(&aviso, caja.x + m, y, 13.0 * e, ancho, &[], t.texto);
}
