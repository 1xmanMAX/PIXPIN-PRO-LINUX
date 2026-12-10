//! **Lo de dentro del panel lateral del chat**, pintado: la cabecera con su
//! boton de cerrar, el buscador, las acciones del chat y, por secciones, los
//! cuadernos (su sello, su nombre con su camino, lo que llevan y el logo del
//! formato de sus primeras piezas), las clases grabadas y las reuniones. Lo
//! pinta el cajon de dentro de la ventana del chat (`cajon_lateral`) sobre
//! su fondo; donde cae cada cosa es puro (`pindesk_ui::lista_lateral`, con
//! sus pruebas).
//!
//! Nacio para la barra de soltar que salia del borde de la pantalla al
//! arrastrar algo del chat (22-nov-2026). **Esa barra ya no existe**
//! (29-nov-2026, el dueno: «cuando arrastro un archivo no debe aparecer;
//! arrastro para mandarlo a otra aplicacion, no para ordenarlo dentro de
//! PinDesk»): sacar una burbuja de la ventana es el arrastre de siempre a
//! otro programa (`pindesk_pin::arrastrar`).

use std::time::Instant;

use pindesk_render::icono::Icono;
use pindesk_render::{Color, Pintor, RectF};
use pindesk_store::Catalogo;
use pindesk_ui::lista_lateral::{Disposicion, Lado, Puesto};
use pindesk_ui::panel_del_chat::Tipo;

use super::carpetas::{Paleta, con_borde, encoger, fuerte};
use super::panel_del_chat::{Cara, Fila, Seccion};
use super::{con_alfa, hex, mi, redaccion, rf};

/// El rojo de una grabacion, el del movil (`0xFFE53935`), como en
/// «Cuadernos» de Funciones.
const ROJO_GRABACION: u32 = 0xE53935;

/// Lo que se pinta: las filas, sus secciones y lo del panel.
pub(super) struct Contenido<'a> {
    pub filas: &'a [Fila],
    pub secciones: &'a [(Tipo, usize)],
    /// Su buscador, su boton y sus acciones.
    pub panel: DelPanel<'a>,
}

/// **Lo del panel lateral** que pinta la cabecera y la lista.
pub(super) struct DelPanel<'a> {
    pub consulta: &'a redaccion::CajaLinea,
    /// El buscador tiene el teclado.
    pub teclado: bool,
    /// El raton esta sobre el boton de cerrar.
    pub sobre_cerrar: bool,
    /// Las acciones del chat a la vista: su icono, su rotulo y si es de
    /// peligro (en rojo).
    pub acciones: Vec<(Option<&'static Icono>, &'a str, bool)>,
    /// La accion bajo el raton.
    pub sobre_accion: Option<usize>,
}

// --- Pintar -----------------------------------------------------------------

pub(super) struct Estado<'a> {
    pub disp: &'a Disposicion,
    pub scroll: i32,
    pub sobre: Option<usize>,
    pub e: f32,
    pub pal: Paleta,
}

/// **Lo de dentro del panel**, sin su fondo: la cabecera y la lista con su
/// guia. Lo pinta el cajon del chat (`cajon_lateral`) sobre el suyo.
pub(super) fn pintar_cuerpo(p: &Pintor, s: &Estado, c: &Contenido, textos: &Catalogo) {
    let (d, e, pal) = (s.disp, s.e, &s.pal);
    let panel = rf(d.panel);
    pintar_cabeza(p, s, c, textos);

    // La lista, recortada a su sitio.
    let lista = rf(d.lista);
    let destinos = c.filas.len();
    let hay_vacias = d
        .contenido
        .iter()
        .any(|(_, q)| matches!(q, Puesto::Vacia(_) | Puesto::Accion(_) | Puesto::Nada));
    if destinos == 0 && !hay_vacias {
        // Nada que ensenar: lo buscado no esta, o la edicion no ensena nada.
        let vacio = textos.t("panel-lateral-nada-que-ver");
        let ancho = lista.ancho - 24.0 * e;
        let (w, _) = p.medir_texto_ajustado(&vacio, 13.0 * e, ancho);
        p.texto_ajustado(
            &vacio,
            lista.x + (lista.ancho - w) / 2.0,
            lista.y + 24.0 * e,
            13.0 * e,
            ancho,
            pal.apagado,
        );
        return;
    }
    p.empujar_recorte(lista);
    // Lo de debajo, al final: su sombra por encima de las de al lado.
    let mut encima = None;
    for (r, que) in d.a_la_vista(s.scroll) {
        match que {
            Puesto::Seccion(n) => {
                let rotulo = textos.t(match c.secciones.get(n).map(|(t, _)| *t) {
                    // Los chats no salen en el panel.
                    Some(Tipo::Chat | Tipo::Cuaderno) | None => "soltar-barra-cuadernos",
                    Some(Tipo::Clase) => "soltar-barra-clases",
                    Some(Tipo::Reunion) => "soltar-barra-reuniones",
                });
                let caja = rf(r);
                p.texto_linea(
                    &rotulo.to_uppercase(),
                    caja.x + 6.0 * e,
                    caja.y + 10.0 * e,
                    11.0 * e,
                    caja.ancho - 12.0 * e,
                    pal.primario,
                );
            }
            // Dentro de un chat que aun no tiene nada (Android afb3ef4d).
            Puesto::Nada => {
                let rotulo = textos.t("panel-lateral-chat-vacio");
                let caja = rf(r);
                let (_, th) = p.medir_texto(&rotulo, 12.5 * e);
                p.texto_linea(
                    &rotulo,
                    caja.x + 10.0 * e,
                    caja.y + (caja.alto - th) / 2.0,
                    12.5 * e,
                    caja.ancho - 20.0 * e,
                    pal.apagado,
                );
            }
            Puesto::Vacia(n) => {
                let rotulo = textos.t(match c.secciones.get(n).map(|(t, _)| *t) {
                    Some(Tipo::Chat | Tipo::Cuaderno) | None => "panel-lateral-sin-cuadernos",
                    Some(Tipo::Clase) => "panel-lateral-sin-clases",
                    Some(Tipo::Reunion) => "panel-lateral-sin-reuniones",
                });
                let caja = rf(r);
                let (_, th) = p.medir_texto(&rotulo, 12.5 * e);
                p.texto_linea(
                    &rotulo,
                    caja.x + 10.0 * e,
                    caja.y + (caja.alto - th) / 2.0,
                    12.5 * e,
                    caja.ancho - 20.0 * e,
                    pal.apagado,
                );
            }
            Puesto::Acciones => {
                let caja = rf(r);
                p.texto_linea(
                    &textos.t("panel-lateral-acciones").to_uppercase(),
                    caja.x + 6.0 * e,
                    caja.y + 10.0 * e,
                    11.0 * e,
                    caja.ancho - 12.0 * e,
                    pal.primario,
                );
            }
            Puesto::Accion(n) => {
                let panel = &c.panel;
                if let Some(&(icono, rotulo, peligro)) = panel.acciones.get(n) {
                    pintar_accion(
                        p,
                        s,
                        rf(r),
                        (icono, rotulo, peligro),
                        panel.sobre_accion == Some(n),
                    );
                }
            }
            Puesto::Destino(k) if s.sobre == Some(k) => encima = Some((r, k)),
            Puesto::Destino(k) => {
                if let Some(f) = c.filas.get(k) {
                    pintar_fila(p, s, rf(r), f, false);
                }
            }
        }
    }
    if let Some((r, k)) = encima
        && let Some(f) = c.filas.get(k)
    {
        pintar_fila(p, s, rf(r), f, true);
    }
    p.soltar_recorte();
    // La guia de por donde va la lista, fina, junto al filo de fuera.
    let maximo = d.scroll_maximo();
    if maximo > 0 {
        let alto = (lista.alto * lista.alto / d.alto_contenido as f32).max(28.0 * e);
        let y = lista.y + (lista.alto - alto) * s.scroll as f32 / maximo as f32;
        let x = match d.lado {
            Lado::Derecha => panel.x + panel.ancho - 5.0 * e,
            Lado::Izquierda => panel.x + 2.0 * e,
        };
        p.rellenar_redondeado(
            RectF {
                x,
                y,
                ancho: 3.0 * e,
                alto,
            },
            1.5 * e,
            con_alfa(pal.apagado, 0.35),
        );
    }
}

/// **Una accion del chat** (lo del menu de los tres puntos de antes): una
/// fila como las de un menu, con su icono y su rotulo; las de peligro
/// («Borrar chat»), en rojo.
fn pintar_accion(
    p: &Pintor,
    s: &Estado,
    caja: RectF,
    (icono, rotulo, peligro): (Option<&'static Icono>, &str, bool),
    encima: bool,
) {
    let (e, pal) = (s.e, &s.pal);
    let reposo = if encima {
        con_alfa(pal.tonal, 0.9)
    } else {
        con_alfa(pal.tarjeta, 0.9)
    };
    p.rellenar_redondeado(caja, 12.0 * e, reposo);
    let tinta = if peligro {
        super::ROJO_MENU
    } else if encima {
        pal.sobre_tonal
    } else {
        pal.texto
    };
    let l = 20.0 * e;
    if let Some(icono) = icono {
        p.icono(
            icono,
            RectF {
                x: caja.x + 12.0 * e,
                y: caja.y + (caja.alto - l) / 2.0,
                ancho: l,
                alto: l,
            },
            if peligro {
                super::ROJO_MENU
            } else {
                pal.primario
            },
        );
    }
    let (_, th) = p.medir_texto(rotulo, 13.5 * e);
    p.texto_linea(
        rotulo,
        caja.x + 44.0 * e,
        caja.y + (caja.alto - th) / 2.0,
        13.5 * e,
        caja.ancho - 54.0 * e,
        tinta,
    );
}

/// **La cabecera**: el nombre del panel (o lo que hace el boton de debajo
/// del raton), su boton de cerrar y, debajo, el buscador.
fn pintar_cabeza(p: &Pintor, s: &Estado, c: &Contenido, textos: &Catalogo) {
    let (d, e, pal) = (s.disp, s.e, &s.pal);
    let cabeza = rf(d.cabeza);
    let lado_icono = 20.0 * e;
    let panel = &c.panel;
    p.icono(
        &mi::VIEW_SIDEBAR,
        RectF {
            x: cabeza.x + 6.0 * e,
            y: cabeza.y + (cabeza.alto - lado_icono) / 2.0,
            ancho: lado_icono,
            alto: lado_icono,
        },
        pal.primario,
    );
    // El nombre del panel, como un titulo; lo que hace el boton de debajo
    // del raton, como una pista.
    let (titulo, tam, tinta) = if panel.sobre_cerrar {
        (textos.t("panel-lateral-cerrar"), 13.0 * e, pal.apagado)
    } else {
        (textos.t("panel-lateral-titulo"), 14.0 * e, pal.texto)
    };
    let (_, th) = p.medir_texto(&titulo, tam);
    p.texto_linea(
        &titulo,
        cabeza.x + 34.0 * e,
        cabeza.y + (cabeza.alto - th) / 2.0,
        tam,
        cabeza.ancho - 40.0 * e,
        tinta,
    );
    // El boton de cerrar.
    if let Some(r) = d.botones.first() {
        let caja = rf(*r);
        if panel.sobre_cerrar {
            p.rellenar_redondeado(caja, caja.alto / 2.0, con_alfa(pal.tonal, 0.8));
        }
        p.icono(&mi::CLOSE, encoger(caja, 8.0 * e), pal.texto);
    }
    // El buscador: la caja de una linea comun, en su pastilla.
    if let Some(b) = d.buscador {
        let caja = rf(b);
        let radio = caja.alto / 2.0;
        // Con el teclado, el filo del acento.
        let filo = if panel.teclado {
            con_alfa(pal.primario, 0.8)
        } else {
            con_alfa(pal.borde, 0.6)
        };
        con_borde(p, caja, radio, 1.5 * e, filo, con_alfa(pal.campo, 0.95));
        let lupa = 18.0 * e;
        p.icono(
            &mi::SEARCH,
            RectF {
                x: caja.x + 12.0 * e,
                y: caja.y + (caja.alto - lupa) / 2.0,
                ancho: lupa,
                alto: lupa,
            },
            pal.apagado,
        );
        let hueco = RectF {
            x: caja.x + 38.0 * e,
            ancho: (caja.ancho - 50.0 * e).max(0.0),
            ..caja
        };
        let colores = redaccion::Colores {
            texto: pal.texto,
            invitacion: pal.apagado,
            seleccion: con_alfa(pal.primario, 0.3),
            rayita: pal.primario,
        };
        panel.consulta.pintar(
            p,
            caja,
            hueco,
            13.5 * e,
            &textos.t("panel-lateral-buscar"),
            &colores,
            panel.teclado,
            Instant::now(),
        );
    }
}

/// El fondo de una fila: la tarjeta, o resaltada (con su sombra y el borde
/// del primario) si es la de debajo.
fn fondo_de_fila(p: &Pintor, s: &Estado, caja: RectF, radio: f32, encima: bool, reposo: Color) {
    let (e, pal) = (s.e, &s.pal);
    if encima {
        super::carpetas::sombra(p, caja, radio, pal, e);
        p.rellenar_redondeado(caja, radio, pal.primario);
        p.rellenar_redondeado(encoger(caja, 2.0 * e), radio - 2.0 * e, pal.elegida);
    } else {
        p.rellenar_redondeado(caja, radio, reposo);
    }
}

/// **Un cuaderno, una clase o una reunion**: el sello (el libro en el
/// acento, el microfono en rojo), el nombre con su camino, lo que lleva y,
/// a la derecha, el logo del formato de sus primeras piezas.
fn pintar_fila(p: &Pintor, s: &Estado, caja: RectF, f: &Fila, encima: bool) {
    let (e, pal) = (s.e, &s.pal);
    fondo_de_fila(p, s, caja, 14.0 * e, encima, con_alfa(pal.tarjeta, 0.9));
    let lado = 38.0 * e;
    let sello = RectF {
        x: caja.x + 10.0 * e,
        y: caja.y + (caja.alto - lado) / 2.0,
        ancho: lado,
        alto: lado,
    };
    let grabacion = matches!(f.seccion, Seccion::Clases | Seccion::Reuniones);
    let tinta = if grabacion {
        hex(ROJO_GRABACION)
    } else {
        pal.primario
    };
    p.rellenar_redondeado(sello, 11.0 * e, con_alfa(tinta, 0.15));
    p.icono(f.icono, encoger(sello, 9.0 * e), tinta);
    // Las caras, de derecha a izquierda; si no caben, el nombre manda.
    let chica = 24.0 * e;
    let hueco = 4.0 * e;
    let x_texto = sello.x + lado + 10.0 * e;
    let derecha = caja.x + caja.ancho - 10.0 * e;
    let con_caras = !f.caras.is_empty()
        && derecha - (chica + hueco) * f.caras.len() as f32 - x_texto >= 110.0 * e;
    let mut tope = derecha;
    if con_caras {
        for cara in f.caras.iter().rev() {
            tope -= chica;
            let c = RectF {
                x: tope,
                y: caja.y + (caja.alto - chica) / 2.0,
                ancho: chica,
                alto: chica,
            };
            match cara {
                Cara::Logo(nombre) => {
                    let (color, _) = super::icono_de_tipo::colores(nombre);
                    p.rellenar_redondeado(c, 7.0 * e, con_alfa(color, 0.14));
                    super::icono_de_tipo::pintar_en_el_centro(p, nombre, c, 0.78);
                }
                Cara::Icono(icono) => {
                    p.rellenar_redondeado(c, 7.0 * e, con_alfa(pal.tonal, 0.7));
                    p.icono(icono, encoger(c, 5.0 * e), pal.sobre_tonal);
                }
            }
            tope -= hueco;
        }
        tope -= 4.0 * e;
    }
    let ancho_texto = (tope - x_texto).max(0.0);
    let texto = if encima { pal.sobre_elegida } else { pal.texto };
    let (tam, tam_detalle) = (13.5 * e, 11.5 * e);
    if f.detalle.is_empty() {
        let (_, th) = p.medir_texto(&f.nombre, tam);
        fuerte(
            p,
            &f.nombre,
            x_texto,
            caja.y + (caja.alto - th) / 2.0,
            tam,
            ancho_texto,
            texto,
        );
    } else {
        let (_, th) = p.medir_texto(&f.nombre, tam);
        let (_, dh) = p.medir_texto(&f.detalle, tam_detalle);
        let y = caja.y + (caja.alto - th - dh - 2.0 * e) / 2.0;
        fuerte(p, &f.nombre, x_texto, y, tam, ancho_texto, texto);
        p.texto_linea(
            &f.detalle,
            x_texto,
            y + th + 2.0 * e,
            tam_detalle,
            ancho_texto,
            if encima {
                pal.sobre_elegida
            } else {
                pal.apagado
            },
        );
    }
}
