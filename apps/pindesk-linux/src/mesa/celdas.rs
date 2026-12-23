//! **Lo que se ve dentro de una celda** (`CeldasDeTabla.kt`, PT6a, maqueta
//! 01), segun el tipo: el titulo con su codigo arriba en el color de acento,
//! las opciones como fichas, las personas con sus iniciales, la casilla, las
//! relaciones como fichas con el titulo de la fila destino, los archivos con
//! su numero y los calculados en texto. Lo usan la tabla, las tarjetas del
//! tablero y las propiedades de la fila.

use pindesk_bases::interfaz::tabla::partir_codigo;
use pindesk_bases::modelo::*;
use pindesk_bases::servicios::Dato;
use pindesk_render::{Color, RectF};

use super::Pz;
use super::pintores::DatosDeVista;

/// Los tipos que se alinean a la derecha (cifras).
pub(super) fn al_derecha(p: &Propiedad, v: Option<&Valor>) -> bool {
    matches!(p.tipo, TipoProp::Numero | TipoProp::Id)
        || (matches!(p.tipo, TipoProp::Formula | TipoProp::Resumen)
            && matches!(v, Some(Valor::Numero(_))))
}

/// Las iniciales de un nombre («Lucia R.» → «LR»).
pub(super) fn iniciales(nombre: &str) -> String {
    nombre
        .split([' ', '.', '-'])
        .filter(|w| !w.trim().is_empty())
        .take(2)
        .map(|w| {
            if w.chars().any(|c| c.is_ascii_digit()) {
                w.chars()
                    .filter(|c| c.is_alphanumeric())
                    .take(2)
                    .collect::<String>()
            } else {
                w.chars().take(1).collect()
            }
        })
        .collect::<String>()
        .to_uppercase()
        .chars()
        .take(2)
        .collect()
}

/// Un cuadrito con las iniciales y el texto detras. Devuelve donde acaba.
fn ficha_con_iniciales(pz: &Pz, texto: &str, x: f32, r: RectF, color: Color, redondo: bool) -> f32 {
    let e = pz.e;
    let lado = 20.0 * e;
    let caja = RectF {
        x,
        y: r.y + (r.alto - lado) / 2.0,
        ancho: lado,
        alto: lado,
    };
    pz.p.rellenar_redondeado(
        caja,
        if redondo { lado / 2.0 } else { 6.0 * e },
        pz.t.enviar,
    );
    let ini = iniciales(texto);
    let tam = 10.0 * e;
    let (w, h) = pz.p.medir_texto(&ini, tam);
    pz.p.texto(
        &ini,
        caja.x + (lado - w) / 2.0,
        caja.y + (lado - h) / 2.0,
        tam,
        Color::BLANCO,
    );
    let tx = caja.x + lado + 6.0 * e;
    let ancho = (r.x + r.ancho - tx).max(0.0);
    pz.texto_centrado(texto, tx, r, 13.0 * e, ancho, color);
    tx + pz.p.medir_texto(texto, 13.0 * e).0.min(ancho)
}

/// **Pinta el valor de `p` en la fila `f`** dentro de `r` (ya con su
/// margen). `elegida`: la fila va sobre el fondo de la seleccion.
pub(super) fn pintar(
    pz: &Pz,
    r: RectF,
    p: &Propiedad,
    f: &Fila,
    datos: &DatosDeVista,
    elegida: bool,
) {
    let e = pz.e;
    let (texto_c, apagado) = if elegida {
        (pz.t.texto_elegido, pz.t.texto_elegido)
    } else {
        (pz.t.texto, pz.t.apagado)
    };
    let valores = datos.valores;
    let v = valores.valor(f, p);
    let tam = 13.0 * e;
    match p.tipo {
        TipoProp::Titulo => {
            let texto = datos
                .formateador
                .valor(p, v.as_ref(), &datos.hoy, &|_| None);
            let (codigo, resto) = if v.is_none() {
                (None, texto)
            } else {
                partir_codigo(&texto)
            };
            let color = if v.is_none() { apagado } else { texto_c };
            match codigo {
                Some(c) if r.alto >= 36.0 * e => {
                    let y0 = r.y + (r.alto - 34.0 * e) / 2.0;
                    pz.p.texto_linea(&c, r.x, y0, 11.0 * e, r.ancho, pz.t.enviar);
                    pz.p.texto_linea(&resto, r.x, y0 + 15.0 * e, 14.0 * e, r.ancho, color);
                }
                Some(c) => {
                    let w = pz.p.medir_texto(&c, 12.0 * e).0;
                    pz.texto_centrado(&c, r.x, r, 12.0 * e, r.ancho, pz.t.enviar);
                    let x = r.x + w + 6.0 * e;
                    pz.texto_centrado(&resto, x, r, 14.0 * e, (r.x + r.ancho - x).max(0.0), color);
                }
                None => pz.texto_centrado(&resto, r.x, r, 14.0 * e, r.ancho, color),
            }
        }
        TipoProp::Seleccion | TipoProp::Estado => {
            if let Some(Valor::Opcion(id)) = &v
                && let Some(o) = p.opciones().and_then(|x| x.opcion(id))
            {
                let y = r.y + (r.alto - 16.0 * e) / 2.0;
                pz.ficha(&o.nombre, o.color, r.x, y, r.ancho);
            }
        }
        TipoProp::Multi => {
            if let Some(Valor::Opciones(ids)) = &v {
                let vivas: Vec<&Opcion> = p
                    .opciones()
                    .map(|o| {
                        o.vivas()
                            .into_iter()
                            .filter(|x| ids.contains(&x.id))
                            .collect()
                    })
                    .unwrap_or_default();
                let y = r.y + (r.alto - 16.0 * e) / 2.0;
                let mut x = r.x;
                for o in vivas.iter().take(2) {
                    let resto = (r.x + r.ancho - x).min(120.0 * e);
                    if resto < 24.0 * e {
                        break;
                    }
                    x = pz.ficha(&o.nombre, o.color, x, y, resto) + 4.0 * e;
                }
                if vivas.len() > 2 {
                    pz.texto_centrado(
                        &format!("+{}", vivas.len() - 2),
                        x,
                        r,
                        12.0 * e,
                        (r.x + r.ancho - x).max(0.0),
                        apagado,
                    );
                }
            }
        }
        TipoProp::Persona | TipoProp::CreadoPor | TipoProp::EditadoPor => {
            if let Some(Valor::Personas(l)) = &v
                && let Some(a) = l.first()
            {
                let texto = if l.len() > 1 {
                    format!("{} +{}", a.nombre, l.len() - 1)
                } else {
                    a.nombre.clone()
                };
                ficha_con_iniciales(pz, &texto, r.x, r, texto_c, true);
            }
        }
        TipoProp::Casilla => {
            let lado = 20.0 * e;
            let caja = RectF {
                x: r.x,
                y: r.y + (r.alto - lado) / 2.0,
                ancho: lado,
                alto: lado,
            };
            let icono = if matches!(v, Some(Valor::Casilla(true))) {
                &super::mi::CHECK_BOX
            } else {
                &super::mi::CHECK_BOX_OUTLINE_BLANK
            };
            pz.p.icono(icono, caja, if elegida { texto_c } else { pz.t.enviar });
        }
        TipoProp::Relacion => {
            if let Some(Valor::Relacion(ids)) = &v
                && let Some(id) = ids.iter().next()
            {
                let titulo = valores
                    .titulo_de(id)
                    .unwrap_or_else(|| pz.tx.t("col-fmt-fila-no-disponible"));
                let x = ficha_con_iniciales(pz, &titulo, r.x, r, texto_c, false);
                if ids.len() > 1 {
                    pz.texto_centrado(
                        &format!(" +{}", ids.len() - 1),
                        x,
                        r,
                        12.0 * e,
                        (r.x + r.ancho - x).max(0.0),
                        apagado,
                    );
                }
            }
        }
        TipoProp::Archivos => {
            let l: &[RefArchivo] = match &v {
                Some(Valor::Archivos(l)) => l,
                _ => &[],
            };
            // En las tarjetas (una linea) sigue el clip con el numero; en la
            // tabla y en la pagina de la fila, las fichas.
            if r.alto >= ALTO_FICHA * e * 1.2 {
                pintar_archivos(pz, r, l, datos);
            } else if !l.is_empty() {
                let lado = 18.0 * e;
                pz.p.icono(
                    &super::mi::ATTACH_FILE,
                    RectF {
                        x: r.x,
                        y: r.y + (r.alto - lado) / 2.0,
                        ancho: lado,
                        alto: lado,
                    },
                    apagado,
                );
                let texto = datos
                    .formateador
                    .valor(p, v.as_ref(), &datos.hoy, &|_| None);
                pz.texto_centrado(
                    &texto,
                    r.x + lado + 4.0 * e,
                    r,
                    tam,
                    r.ancho - lado,
                    texto_c,
                );
            }
        }
        TipoProp::Fecha if v.is_none() => {
            pz.texto_centrado("—", r.x, r, tam, r.ancho, apagado);
        }
        TipoProp::Fecha
            if r.alto >= 34.0 * e
                && !pindesk_bases::interfaz::tabla::fecha_larga(p)
                && matches!(&v, Some(Valor::Fecha { fin: None, .. })) =>
        {
            let texto = valores.texto(f, p);
            let anio = match &v {
                Some(Valor::Fecha { inicio, .. }) => inicio.fecha.anio,
                _ => datos.hoy.anio,
            };
            match pindesk_bases::interfaz::tabla::fecha_en_dos(&texto, anio, datos.hoy.anio) {
                (dia, Some(anio)) => {
                    let y = r.y + (r.alto - 32.0 * e) / 2.0;
                    pz.p.texto_linea(&dia, r.x, y, tam, r.ancho, texto_c);
                    pz.p.texto_linea(&anio, r.x, y + 17.0 * e, 11.0 * e, r.ancho, apagado);
                }
                (dia, None) => pz.texto_centrado(&dia, r.x, r, tam, r.ancho, texto_c),
            }
        }
        TipoProp::Formula | TipoProp::Resumen => {
            let d = valores.calculado(f, p);
            let error = matches!(d, Dato::Error(_));
            let texto = datos.formateador.dato(&d, None, &datos.hoy);
            let color = if error { ROJO } else { texto_c };
            texto_alineado(pz, &texto, r, tam, color, matches!(d, Dato::Num(_)));
        }
        TipoProp::Boton => super::boton::pintar(pz, r, p),
        TipoProp::Lugar => {
            let texto = valores.texto(f, p);
            if texto.is_empty() {
                return;
            }
            let color = if elegida { texto_c } else { pz.t.enviar };
            let i = icono_de_lugar(pz, r);
            if pz.sobre(i) {
                pz.p.rellenar_redondeado(i, 6.0 * e, pz.t.fila_sobre);
            }
            let lado = 16.0 * e;
            pz.p.icono(
                &super::mi::MAP,
                RectF {
                    x: i.x + (i.ancho - lado) / 2.0,
                    y: i.y + (i.alto - lado) / 2.0,
                    ancho: lado,
                    alto: lado,
                },
                color,
            );
            let x = i.x + i.ancho + 4.0 * e;
            pz.texto_centrado(&texto, x, r, tam, (r.x + r.ancho - x).max(0.0), color);
        }
        _ => {
            let texto = valores.texto(f, p);
            let texto = if p.tipo == TipoProp::Texto {
                texto.split('\n').next().unwrap_or("").to_string()
            } else {
                texto
            };
            let enlace = matches!(
                p.tipo,
                TipoProp::Url | TipoProp::Correo | TipoProp::Telefono
            );
            let color = if enlace && !elegida {
                pz.t.enviar
            } else {
                texto_c
            };
            texto_alineado(pz, &texto, r, tam, color, al_derecha(p, v.as_ref()));
        }
    }
}

/// Lo que dice el campo vacio de una celda que se edita.
pub(super) fn invitacion(pz: &Pz, b: &Base, p: &IdProp) -> String {
    match b.propiedad(p) {
        Some(p) if p.tipo == TipoProp::Lugar => pz.tx.t("col-lugar-pista"),
        _ => String::new(),
    }
}

/// El icono del mapa delante de un lugar: pulsarlo lo abre.
fn icono_de_lugar(pz: &Pz, r: RectF) -> RectF {
    let lado = (24.0 * pz.e).min(r.alto);
    RectF {
        x: r.x,
        y: r.y + (r.alto - lado) / 2.0,
        ancho: lado,
        alto: lado,
    }
}

/// Lo que se pulsa dentro de la celda de un boton o de un lugar; va despues
/// de la zona de la celda, que la tapa.
pub(super) fn zonas_propias(pz: &Pz, r: RectF, p: &Propiedad, f: &Fila) {
    use super::Accion;
    use super::pintores::PedidoDeVista as Pd;
    match p.tipo {
        TipoProp::Boton => super::boton::zona(pz, r, p, &f.id),
        TipoProp::Lugar if f.valores.contains_key(&p.id) => pz.zona(
            icono_de_lugar(pz, r),
            Accion::Vista(Pd::AbrirLugar(f.id.clone(), p.id.clone())),
        ),
        _ => {}
    }
}

/// El alto de una ficha de archivo y el hueco entre dos (escala 100).
pub(super) const ALTO_FICHA: f32 = 28.0;
const HUECO_FICHA: f32 = 4.0;

/// Donde va cada ficha de `cuantos` archivos dentro de `r`, y lo que queda
/// para «+N mas» (a la derecha de la ultima).
fn cajas_de_fichas(pz: &Pz, r: RectF, cuantos: usize) -> (Vec<RectF>, Option<(RectF, String)>) {
    let e = pz.e;
    let (ver, mas) = pindesk_bases::interfaz::tabla::fichas_que_caben(
        cuantos,
        r.alto / e,
        ALTO_FICHA,
        HUECO_FICHA,
    );
    let alto = ALTO_FICHA * e;
    let paso = alto + HUECO_FICHA * e;
    let y0 = r.y + (r.alto - (ver as f32 * paso - HUECO_FICHA * e)).max(0.0) / 2.0;
    let mut l: Vec<RectF> = (0..ver)
        .map(|i| RectF {
            x: r.x,
            y: y0 + i as f32 * paso,
            ancho: r.ancho,
            alto,
        })
        .collect();
    let resto = (mas > 0).then(|| {
        let texto = super::textos::con(pz.tx, "col-tabla-mas-archivos", &[super::textos::n(mas)]);
        let w = pz.p.medir_texto(&texto, 11.0 * e).0 + 6.0 * e;
        let u = l.last_mut().expect("al menos una");
        u.ancho = (u.ancho - w).max(30.0 * e);
        (
            RectF {
                x: u.x + u.ancho + 4.0 * e,
                ancho: w,
                ..*u
            },
            texto,
        )
    });
    (l, resto)
}

/// Las fichas de los archivos de una celda; vacia, «+ Adjuntar».
fn pintar_archivos(pz: &Pz, r: RectF, l: &[RefArchivo], datos: &DatosDeVista) {
    let e = pz.e;
    if l.is_empty() {
        if !datos.solo_lectura {
            pz.texto_centrado(
                &format!("+ {}", pz.tx.t("col-tabla-adjuntar")),
                r.x,
                r,
                12.0 * e,
                r.ancho,
                pz.t.apagado,
            );
        }
        return;
    }
    let (cajas, mas) = cajas_de_fichas(pz, r, l.len());
    for (caja, a) in cajas.iter().zip(l) {
        super::archivos::ficha(pz, *caja, &(datos.archivo)(a));
    }
    if let Some((caja, texto)) = mas {
        pz.texto_centrado(&texto, caja.x, caja, 11.0 * e, caja.ancho, pz.t.apagado);
    }
}

/// Lo que se pulsa en una celda de archivos: cada ficha se abre (con el
/// boton derecho, sus opciones), «+N mas» abre la fila y la celda vacia,
/// adjuntar. Va despues de la zona de la celda, que la tapa.
pub(super) fn zonas_de_archivos(pz: &Pz, r: RectF, p: &Propiedad, f: &Fila, datos: &DatosDeVista) {
    use super::Accion;
    use super::pintores::PedidoDeVista as Pd;
    let l: &[RefArchivo] = match f.valores.get(&p.id) {
        Some(Valor::Archivos(l)) => l,
        _ => &[],
    };
    if l.is_empty() {
        if !datos.solo_lectura {
            pz.zona(r, Accion::Vista(Pd::Adjuntar(f.id.clone(), p.id.clone())));
        }
        return;
    }
    let (cajas, mas) = cajas_de_fichas(pz, r, l.len());
    for (caja, a) in cajas.iter().zip(l) {
        pz.zona(
            *caja,
            Accion::Vista(Pd::AbrirArchivo(f.id.clone(), p.id.clone(), a.clone())),
        );
        pz.zona_derecha(*caja, || {
            Accion::Vista(Pd::OpcionesDeArchivo(f.id.clone(), p.id.clone(), a.clone()))
        });
    }
    if let Some((caja, _)) = mas {
        pz.zona(caja, Accion::Vista(Pd::Abrir(f.id.clone())));
    }
}

/// Un texto en una linea, a la izquierda o a la derecha de `r`.
pub(super) fn texto_alineado(
    pz: &Pz,
    texto: &str,
    r: RectF,
    tam: f32,
    color: Color,
    derecha: bool,
) {
    if derecha {
        let w = pz.p.medir_texto(texto, tam).0.min(r.ancho);
        pz.texto_centrado(texto, r.x + r.ancho - w, r, tam, w, color);
    } else {
        pz.texto_centrado(texto, r.x, r, tam, r.ancho, color);
    }
}

/// El rojo de un error de formula.
pub(super) const ROJO: Color = Color {
    r: 0.80,
    g: 0.20,
    b: 0.20,
    a: 1.0,
};

/// El icono de cada tipo de propiedad (cabeceras, propiedades de la fila).
pub(super) fn icono_de_tipo(t: TipoProp) -> &'static pindesk_render::icono::Icono {
    use super::mi;
    match t {
        TipoProp::Titulo => &mi::TEXT_FIELDS,
        TipoProp::Texto => &mi::DESCRIPTION,
        TipoProp::Numero | TipoProp::Resumen | TipoProp::Id => &mi::NUMBERS,
        TipoProp::Seleccion => &mi::KEYBOARD_ARROW_DOWN,
        TipoProp::Multi => &mi::LIST,
        TipoProp::Estado => &mi::CHECK_CIRCLE,
        TipoProp::Fecha => &mi::CALENDAR_MONTH,
        TipoProp::Persona | TipoProp::CreadoPor | TipoProp::EditadoPor => &mi::PERSON,
        TipoProp::Casilla => &mi::CHECK_BOX,
        TipoProp::Url => &mi::LINK,
        TipoProp::Correo => &mi::SEND,
        TipoProp::Telefono => &mi::CALL,
        TipoProp::Archivos => &mi::ATTACH_FILE,
        TipoProp::Relacion => &mi::OPEN_IN_NEW,
        TipoProp::Formula => &mi::AUTO_AWESOME,
        TipoProp::Boton => &mi::PLAY_ARROW,
        TipoProp::Lugar => &mi::MAP,
        TipoProp::Creado | TipoProp::Editado => &mi::TIMER,
    }
}
