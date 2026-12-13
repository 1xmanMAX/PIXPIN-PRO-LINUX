//! **La barra de arriba comun** de Galeria, Lecciones, Tareas y Timeline
//! (5-oct-2026).
//!
//! El usuario: «en estos 4 apartados quiero que uniformices la UI de forma
//! que todos en la parte superior se mantenga la barra de busqueda y las
//! funciones unicas de cada parte». Las medidas son las de la galeria, que
//! ya estaba asi: 64 de alto, el titulo y su subtitulo a la izquierda, el
//! buscador justo despues, los botones propios de cada ventana a la derecha
//! y la ✕ del todo. Una sola funcion para las cuatro: si una cambia, cambian
//! todas, y no vuelven a separarse.
//!
//! Solo pinta y apunta las zonas: lo que se escribe en el buscador lo lleva
//! cada ventana (cada una ya tenia su caja), y aqui llega como texto.

use pindesk_render::icono::Icono;
use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Pintor, RectF};

use crate::ventanita::{Botones, dentro};

/// Alto de la barra, en pixeles logicos.
pub const ALTO: f32 = 64.0;

/// **Los colores de la barra** (Android 0.249, `CabeceraDePantalla`: los del
/// tema, no escritos a mano): los de las ventanas que la llevan
/// (`crate::v2::pal`), con el dia o la noche y el color del tema del chat.
#[derive(Debug, Clone, Copy)]
struct Paleta {
    fondo: Color,
    caja: Color,
    boton: Color,
    texto: Color,
    gris: Color,
    azul: Color,
    azul_lleno: Color,
    /// El segmento puesto, lleno y con blanco encima.
    segmento: Color,
    chapa_tinta: Color,
    chapa_fondo: Color,
    /// La tinta de los velos (pasar el raton, la raya de abajo).
    velo: Color,
}

/// La de ahora (se mira en cada pintada: es barato y sigue al tema al
/// momento).
fn paleta() -> Paleta {
    let t = crate::v2::pal();
    Paleta {
        fondo: t.panel,
        caja: t.caja,
        boton: t.caja,
        texto: t.texto,
        gris: t.gris,
        azul: t.acento,
        azul_lleno: t.relleno,
        segmento: t.relleno,
        chapa_tinta: t.suave,
        chapa_fondo: t.caja_encima,
        velo: t.tinta,
    }
}

/// El buscador de la barra.
pub struct Buscador<'a, A> {
    pub texto: &'a str,
    pub pista: &'a str,
    /// Con el foco: borde azul y cursor.
    pub foco: bool,
    /// Donde va el cursor, en bytes de `texto` (`None` = al final).
    pub cursor: Option<usize>,
    /// Pulsar la caja: el foco a ella.
    pub enfocar: A,
    /// La ✕, con algo escrito.
    pub vaciar: A,
}

/// Un boton propio de la ventana, a la derecha.
pub struct Boton<'a, A> {
    pub icono: Option<&'a Icono>,
    pub rotulo: &'a str,
    /// La chapita de su atajo («Esc», «Ctrl N»).
    pub chapa: Option<&'a str>,
    /// Encendido (el modo de elegir, la vista abierta): azul.
    pub activo: bool,
    pub accion: A,
}

/// Una pestana de un control segmentado (las del timeline).
pub struct Segmento<'a, A> {
    pub rotulo: &'a str,
    pub activo: bool,
    pub accion: A,
}

/// Una parte de un **conmutador de iconos** (la vista Kanban / Horario de
/// tareas): una sola pastilla gris con la elegida en el acento, como el
/// `Conmutador` de Android.
///
/// POR QUE no son botones propios: dos botones sueltos, con el elegido en
/// azul lleno, parecian dos acciones distintas y el azul gritaba mas que la
/// accion principal de la ventana (el revisor de tareas-v4).
pub struct SegmentoIcono<'a, A> {
    pub icono: &'a Icono,
    pub activo: bool,
    pub accion: A,
    /// Lo que dice al pasar el raton («Tarjetas · Ctrl+T»).
    pub pista: &'a str,
}

/// El ancho fijo de la columna del titulo: asi el buscador no salta de
/// sitio al cambiar de pestana o de subtitulo (lo vio un revisor). Lo que
/// no cabe del subtitulo se corta con puntos suspensivos.
pub const ANCHO_TITULO: f32 = 200.0;

/// **El ☀/☾ redondo** (2-nov-2026, como el del movil): va pegado a la
/// izquierda de la ✕, antes que los botones propios.
pub struct DiaNoche<A> {
    /// Los iconos en este momento (`pindesk_ui::dia_noche::DiaNoche::paso`).
    pub paso: pindesk_ui::dia_noche::Paso,
    pub accion: A,
}

pub struct Cabecera<'a, A> {
    pub titulo: &'a str,
    pub subtitulo: &'a str,
    pub buscador: Option<Buscador<'a, A>>,
    /// De izquierda a derecha, como se leen.
    pub botones: Vec<Boton<'a, A>>,
    /// El ☀/☾ redondo, si la ventana lo tiene.
    pub dia_noche: Option<DiaNoche<A>>,
    pub mover: A,
    pub cerrar: A,
}

/// Pinta la barra en lo alto de una ventana de ancho `w` y apunta sus zonas.
/// Devuelve su alto. Llamar DESPUES de pintar el contenido, para que tape lo
/// que se desplaza debajo y sus zonas ganen a las de el.
pub fn pintar<A: Copy>(
    p: &Pintor,
    botones: &mut Botones<A>,
    w: f32,
    s: f32,
    c: &Cabecera<'_, A>,
) -> f32 {
    pintar_con_segmentos(p, botones, w, s, c, &[])
}

/// Como [`pintar`], con un **control segmentado** a la izquierda de los
/// botones propios (las pestanas del timeline): un contenedor redondeado
/// con los segmentos dentro y el activo en una pildora azul.
pub fn pintar_con_segmentos<A: Copy>(
    p: &Pintor,
    botones: &mut Botones<A>,
    w: f32,
    s: f32,
    c: &Cabecera<'_, A>,
    segmentos: &[Segmento<'_, A>],
) -> f32 {
    pintar_todo(p, botones, w, s, c, segmentos, &[], None)
}

/// **La cabecera de Tareas, la de Android** (`CabeceraDePantalla` con las
/// acciones de `TodasLasTareasActivity`, 11-dic-2026; el dueño: «en Android
/// no tiene tantos botones como acá»). De derecha a izquierda: la ✕, el
/// **conmutador de iconos** pegado a ella (una pastilla gris con la mitad
/// elegida en el color de acento y su icono en blanco, como `Cristal.puesto`)
/// y, a su izquierda, los botones propios **solo icono y sin fondo**, como
/// los `IconButton` de Android (un circulo tenue con el raton encima). En
/// pantalla, por tanto: lupa, campana, Kanban · Horario. Con el raton encima
/// de una mitad del conmutador, su pista debajo.
pub fn pintar_con_iconos<A: Copy>(
    p: &Pintor,
    botones: &mut Botones<A>,
    w: f32,
    s: f32,
    c: &Cabecera<'_, A>,
    iconos: &[SegmentoIcono<'_, A>],
) -> f32 {
    pintar_todo(p, botones, w, s, c, &[], iconos, None)
}

/// **Una pantalla dentro de la ventana** (la `CabeceraDePantalla` de Android
/// con su flecha de volver, 12-dic-2026: Programadas dentro de Tareas): como
/// [`pintar`], con la flecha ← a la izquierda del titulo, que hace `volver`.
pub fn pintar_con_volver<A: Copy>(
    p: &Pintor,
    botones: &mut Botones<A>,
    w: f32,
    s: f32,
    c: &Cabecera<'_, A>,
    volver: A,
) -> f32 {
    pintar_todo(p, botones, w, s, c, &[], &[], Some(volver))
}

#[allow(clippy::too_many_arguments)] // pintor, botones, ancho, escala, barra, sus dos controles y la flecha
fn pintar_todo<A: Copy>(
    p: &Pintor,
    botones: &mut Botones<A>,
    w: f32,
    s: f32,
    c: &Cabecera<'_, A>,
    segmentos: &[Segmento<'_, A>],
    iconos: &[SegmentoIcono<'_, A>],
    volver: Option<A>,
) -> f32 {
    let pal = paleta();
    let alto = ALTO * s;
    let caja = RectF {
        x: 0.0,
        y: 0.0,
        ancho: w,
        alto,
    };
    p.rellenar(caja, pal.fondo);
    p.rellenar(
        RectF {
            x: 0.0,
            y: alto - 1.0 * s,
            ancho: w,
            alto: 1.0 * s,
        },
        Color {
            a: 0.07,
            ..pal.velo
        },
    );
    botones.zona(caja, c.mover);

    // La flecha de volver, redonda y sin fondo (un `IconButton` de Android),
    // y el titulo detras de ella.
    let x0 = match volver {
        Some(a) => {
            let lado = 40.0 * s;
            let r = RectF {
                x: 10.0 * s,
                y: (alto - lado) / 2.0,
                ancho: lado,
                alto: lado,
            };
            if botones.encima(r) {
                p.rellenar_redondeado(
                    r,
                    lado / 2.0,
                    Color {
                        a: 0.08,
                        ..pal.velo
                    },
                );
            }
            p.icono(&mi::ARROW_BACK, encoger(r, 9.0 * s), pal.texto);
            botones.zona(r, a);
            r.x + lado + 8.0 * s
        }
        None => 20.0 * s,
    };
    // Con el conmutador de iconos, la de Android (ver `pintar_con_iconos`).
    let android = !iconos.is_empty();

    // A la derecha, de fuera adentro: la ✕ y los botones propios.
    let lado = 40.0 * s;
    let yb = (alto - lado) / 2.0;
    let cerrar = RectF {
        x: w - 16.0 * s - lado,
        y: yb,
        ancho: lado,
        alto: lado,
    };
    if dentro(cerrar, botones.raton) {
        p.rellenar_redondeado(cerrar, 10.0 * s, pal.boton);
    }
    p.icono(&mi::CLOSE, encoger(cerrar, 10.0 * s), pal.gris);
    botones.zona(cerrar, c.cerrar);
    let mut x = cerrar.x;
    if let Some(d) = &c.dia_noche {
        let lado_dn = pindesk_ui::dia_noche::LADO as f32 * s;
        x -= 10.0 * s + lado_dn;
        let r = RectF {
            x,
            y: (alto - lado_dn) / 2.0,
            ancho: lado_dn,
            alto: lado_dn,
        };
        crate::boton_dia_noche::pintar(
            p,
            r,
            d.paso,
            dentro(r, botones.raton),
            &crate::boton_dia_noche::Colores::OSCURO,
        );
        botones.zona(r, d.accion);
    }
    // El conmutador de iconos de Tareas: pegado a la ✕, como en Android.
    let mut pista: Option<(RectF, &str)> = None;
    if android {
        let (izquierda, encima) =
            pintar_conmutador(p, botones, x - 8.0 * s, yb, lado, s, &pal, iconos);
        x = izquierda;
        pista = encima;
    }
    for b in c.botones.iter().rev() {
        let ancho =
            crate::lecciones::ui::ancho_de_boton(p, b.icono.is_some(), b.rotulo, b.chapa, s);
        // Un boton solo de icono es cuadrado.
        let ancho = if b.rotulo.is_empty() { lado } else { ancho };
        // Los de Android, sin fondo, van mas juntos (como sus `IconButton`).
        let hueco = if android && b.rotulo.is_empty() {
            4.0 * s
        } else {
            10.0 * s
        };
        x -= hueco + ancho;
        let r = RectF {
            x,
            y: yb,
            ancho,
            alto: lado,
        };
        if android && b.rotulo.is_empty() {
            // Sin fondo: solo un circulo tenue con el raton encima.
            if dentro(r, botones.raton) {
                p.rellenar_redondeado(
                    r,
                    lado / 2.0,
                    Color {
                        a: 0.08,
                        ..pal.velo
                    },
                );
            }
            if let Some(i) = b.icono {
                p.icono(i, encoger(r, 9.0 * s), pal.texto);
            }
            botones.zona(r, b.accion);
        } else if b.rotulo.is_empty() {
            let fondo = if b.activo { pal.azul_lleno } else { pal.boton };
            let fondo = if dentro(r, botones.raton) {
                crate::lecciones::ui::aclarar(fondo, 0.07)
            } else {
                fondo
            };
            p.rellenar_redondeado(r, 10.0 * s, fondo);
            if let Some(i) = b.icono {
                p.icono(
                    i,
                    encoger(r, 10.0 * s),
                    if b.activo { Color::BLANCO } else { pal.texto },
                );
            }
            botones.zona(r, b.accion);
        } else {
            crate::lecciones::ui::boton_v2(
                p,
                botones,
                r,
                b.accion,
                b.icono,
                b.rotulo,
                b.chapa,
                Some(if b.activo { pal.azul_lleno } else { pal.boton }),
                if b.activo { Color::BLANCO } else { pal.texto },
                s,
            );
        }
    }

    // El control segmentado, 12 px a la izquierda de los botones.
    if !segmentos.is_empty() {
        let tam = 13.5 * s;
        let anchos: Vec<f32> = segmentos
            .iter()
            .map(|g| p.medir_texto(g.rotulo, tam).0 + 28.0 * s)
            .collect();
        let pad = 3.0 * s;
        let total: f32 = anchos.iter().sum::<f32>() + 2.0 * pad;
        x -= 12.0 * s + total;
        let caja = RectF {
            x,
            y: yb,
            ancho: total,
            alto: lado,
        };
        p.rellenar_redondeado(caja, 12.0 * s, pal.boton);
        let mut sx = caja.x + pad;
        for (g, aw) in segmentos.iter().zip(anchos) {
            let r = RectF {
                x: sx,
                y: caja.y + pad,
                ancho: aw,
                alto: lado - 2.0 * pad,
            };
            if g.activo {
                p.rellenar_redondeado(r, r.alto / 2.0, pal.segmento);
            } else if dentro(r, botones.raton) {
                p.rellenar_redondeado(
                    r,
                    r.alto / 2.0,
                    Color {
                        a: 0.08,
                        ..pal.velo
                    },
                );
            }
            let (tw, th) = p.medir_texto(g.rotulo, tam);
            p.texto(
                g.rotulo,
                r.x + (r.ancho - tw) / 2.0,
                r.y + (r.alto - th) / 2.0,
                tam,
                if g.activo { Color::BLANCO } else { pal.texto },
            );
            botones.zona(r, g.accion);
            sx += aw;
        }
    }

    // **El titulo y su subtitulo**, con el sitio que dejan los botones: sin
    // pisarlos a ningun ancho (en una ventana estrecha el subtitulo acaba
    // en «…» y el titulo se recorta antes que montarse en la lupa).
    let col = (ANCHO_TITULO * s).min((x - 12.0 * s - x0).max(0.0));
    p.con_recorte(
        RectF {
            x: x0,
            y: 0.0,
            ancho: col,
            alto,
        },
        |p| {
            crate::lecciones::ui::negrita(p, c.titulo, x0, 12.0 * s, 17.0 * s, 10_000.0, pal.texto);
        },
    );
    p.texto_linea(c.subtitulo, x0, 36.0 * s, 12.0 * s, col, pal.gris);
    let fin_titulo = x0 + col;

    // La pista, lo ultimo de la barra: encima del buscador si se cruza.
    let pintar_pista = |p: &Pintor| {
        if let Some((r, t)) = pista {
            let limite = RectF {
                x: 0.0,
                y: 0.0,
                ancho: w,
                alto: 100_000.0,
            };
            crate::v2::pista::pintar(p, r, t, limite, s);
        }
    };

    // El buscador, entre el titulo y los botones.
    let Some(bus) = &c.buscador else {
        pintar_pista(p);
        return alto;
    };
    let xb = fin_titulo + 24.0 * s;
    let ancho_b = (x - 16.0 * s - xb).min(520.0 * s);
    if ancho_b < 120.0 * s {
        pintar_pista(p);
        return alto;
    }
    let caja_b = RectF {
        x: xb,
        y: yb,
        ancho: ancho_b,
        alto: lado,
    };
    let borde = if bus.foco {
        pal.azul
    } else if dentro(caja_b, botones.raton) {
        Color { a: 0.2, ..pal.velo }
    } else {
        Color { a: 0.1, ..pal.velo }
    };
    p.rellenar_redondeado(caja_b, 10.0 * s, borde);
    p.rellenar_redondeado(encoger(caja_b, 1.0 * s), 9.0 * s, pal.caja);
    botones.zona(caja_b, bus.enfocar);
    let li = 16.0 * s;
    p.icono(
        &mi::SEARCH,
        RectF {
            x: caja_b.x + 12.0 * s,
            y: caja_b.y + (lado - li) / 2.0,
            ancho: li,
            alto: li,
        },
        if bus.foco { pal.azul } else { pal.gris },
    );
    let tx = caja_b.x + 36.0 * s;
    let tam = 14.0 * s;
    let cw = crate::lecciones::ui::ancho_de_chapa(p, "Ctrl F", s);
    let (pw, _) = p.medir_texto(bus.pista, tam);
    let derecha = if bus.texto.is_empty() && cabe_la_chapa(caja_b.ancho, pw, cw, s) {
        crate::lecciones::ui::chapa(
            p,
            "Ctrl F",
            caja_b.x + caja_b.ancho - 12.0 * s - cw,
            caja_b.y + lado / 2.0,
            pal.chapa_tinta,
            pal.chapa_fondo,
            s,
        );
        cw + 20.0 * s
    } else if bus.texto.is_empty() {
        12.0 * s
    } else {
        let l = 32.0 * s;
        let xr = RectF {
            x: caja_b.x + caja_b.ancho - 4.0 * s - l,
            y: caja_b.y + (lado - l) / 2.0,
            ancho: l,
            alto: l,
        };
        if dentro(xr, botones.raton) {
            p.rellenar_redondeado(xr, 8.0 * s, pal.boton);
        }
        p.icono(&mi::CLOSE, encoger(xr, 8.0 * s), pal.gris);
        botones.zona(xr, bus.vaciar);
        l + 8.0 * s
    };
    let campo = RectF {
        x: tx,
        y: caja_b.y,
        ancho: (caja_b.x + caja_b.ancho - derecha - tx).max(0.0),
        alto: lado,
    };
    let (_, th) = p.medir_texto("Ag", tam);
    let ty = caja_b.y + (lado - th) / 2.0;
    p.con_recorte(campo, |p| {
        if bus.texto.is_empty() {
            // Si no cabe, en puntos suspensivos y no cortada a media letra.
            p.texto_linea(bus.pista, tx, ty, tam, campo.ancho, pal.gris);
        } else {
            p.texto(bus.texto, tx, ty, tam, pal.texto);
        }
        if bus.foco {
            // El cursor donde diga la ventana: una marca de ancho cero en su
            // sitio y la caja que le da DirectWrite.
            let cursor = bus.cursor.unwrap_or(bus.texto.len()).min(bus.texto.len());
            let cx = if bus.texto.is_empty() {
                0.0
            } else {
                let mut con_marca = bus.texto.to_string();
                con_marca.insert(cursor, '\u{200B}');
                let i = bus.texto[..cursor].encode_utf16().count() as u32;
                p.cajas_de_trozo(&con_marca, tam, 100_000.0, &[], i, 1)
                    .first()
                    .map_or(0.0, |b| b.x)
            };
            p.linea((tx + cx, ty), (tx + cx, ty + th), 1.5 * s, pal.azul);
        }
    });
    pintar_pista(p);
    alto
}

/// **El conmutador de iconos** con su borde derecho en `derecha`: una
/// pastilla gris con la mitad elegida en el acento y su icono en blanco
/// (`Cristal.puesto` / `tintaPuesta` de Android), la otra en gris. Devuelve
/// su borde izquierdo y, si el raton esta encima de una mitad, su pista.
#[allow(clippy::too_many_arguments)] // pintor, botones, sitio, escala, colores y los iconos
fn pintar_conmutador<'a, A: Copy>(
    p: &Pintor,
    botones: &mut Botones<A>,
    derecha: f32,
    yb: f32,
    lado: f32,
    s: f32,
    pal: &Paleta,
    iconos: &[SegmentoIcono<'a, A>],
) -> (f32, Option<(RectF, &'a str)>) {
    let pad = 3.0 * s;
    let mitad = 40.0 * s;
    let total = iconos.len() as f32 * mitad + 2.0 * pad;
    let caja = RectF {
        x: derecha - total,
        y: yb,
        ancho: total,
        alto: lado,
    };
    p.rellenar_redondeado(caja, lado / 2.0, pal.boton);
    let mut pista = None;
    for (k, g) in iconos.iter().enumerate() {
        let r = RectF {
            x: caja.x + pad + k as f32 * mitad,
            y: caja.y + pad,
            ancho: mitad,
            alto: lado - 2.0 * pad,
        };
        let encima = dentro(r, botones.raton);
        if g.activo {
            p.rellenar_redondeado(r, r.alto / 2.0, pal.azul_lleno);
        } else if encima {
            p.rellenar_redondeado(
                r,
                r.alto / 2.0,
                Color {
                    a: 0.06,
                    ..pal.velo
                },
            );
        }
        let li = 20.0 * s;
        let tinta = if g.activo {
            Color::BLANCO
        } else if encima {
            pal.texto
        } else {
            pal.gris
        };
        p.icono(
            g.icono,
            RectF {
                x: r.x + (r.ancho - li) / 2.0,
                y: r.y + (r.alto - li) / 2.0,
                ancho: li,
                alto: li,
            },
            tinta,
        );
        botones.zona(r, g.accion);
        if encima && !g.pista.is_empty() {
            pista = Some((r, g.pista));
        }
    }
    (caja.x, pista)
}

/// **Lo que necesita la barra a la derecha del titulo** con `botones`
/// propios solo de icono y un conmutador de `mitades` (la de Tareas, ver
/// [`pintar_con_iconos`]): la ✕ y su margen, el conmutador y los botones.
/// Lo usan las pruebas para ver que el titulo cabe a cualquier ancho.
#[cfg(test)]
pub fn ancho_de_la_derecha_android(botones: usize, mitades: usize, s: f32) -> f32 {
    let lado = 40.0 * s;
    let cerrar = 16.0 * s + lado;
    let conmutador = 8.0 * s + mitades as f32 * 40.0 * s + 6.0 * s;
    cerrar + conmutador + botones as f32 * (4.0 * s + lado)
}

fn encoger(r: RectF, m: f32) -> RectF {
    RectF {
        x: r.x + m,
        y: r.y + m,
        ancho: (r.ancho - 2.0 * m).max(0.0),
        alto: (r.alto - 2.0 * m).max(0.0),
    }
}

/// Si la chapa «Ctrl F» cabe en el buscador de `ancho` junto a la pista
/// entera (de `pista` de ancho, la chapa de `chapa`): a la izquierda la
/// lupa y su aire (36), a la derecha la chapa y su aire (20). Si no, la
/// chapa se quita y la pista se queda con el sitio.
pub fn cabe_la_chapa(ancho: f32, pista: f32, chapa: f32, s: f32) -> bool {
    36.0 * s + pista + chapa + 20.0 * s <= ancho
}

#[cfg(test)]
mod pruebas_buscador {
    use super::*;

    #[test]
    fn la_cabecera_de_tareas_deja_sitio_al_titulo_de_360_a_1600_y_a_cualquier_escala() {
        // Lupa y campana (Kanban) o solo la campana (Horario), con el
        // conmutador Kanban · Horario: a la izquierda tiene que quedar el
        // titulo «Tareas» (unos 60 de ancho) con su margen de 20 y 12.
        for escala in [1.0_f32, 1.25, 1.5, 1.75, 2.0, 2.5] {
            for logico in (360..=1600).step_by(20) {
                let w = logico as f32 * escala;
                for botones in [1, 2] {
                    let derecha = ancho_de_la_derecha_android(botones, 2, escala);
                    let sitio = w - derecha - 12.0 * escala - 20.0 * escala;
                    assert!(
                        sitio >= 60.0 * escala,
                        "a {logico} x{escala} con {botones} botones solo quedan {sitio}"
                    );
                }
            }
        }
        // Caso negativo: la cuenta si ve cuando no cabe (300, por debajo de
        // lo que se prueba, o tres botones mas como los de antes a 360).
        assert!(300.0 - ancho_de_la_derecha_android(2, 2, 1.0) - 32.0 < 60.0);
        assert!(360.0 - ancho_de_la_derecha_android(5, 2, 1.0) - 32.0 < 60.0);
    }

    #[test]
    fn con_la_barra_llena_la_chapa_del_atajo_deja_sitio_a_la_pista() {
        // «Buscar en el timeline…» mide unos 150 y la chapa unos 40.
        assert!(cabe_la_chapa(260.0, 150.0, 40.0, 1.0));
        // El timeline a 900 (cuatro pestanas): la caja de ~194 ya no da.
        assert!(!cabe_la_chapa(194.0, 150.0, 40.0, 1.0));
        // Con la escala, todo crece a la vez.
        assert!(cabe_la_chapa(520.0, 300.0, 80.0, 2.0));
        assert!(!cabe_la_chapa(400.0, 300.0, 80.0, 2.0));
    }
}
