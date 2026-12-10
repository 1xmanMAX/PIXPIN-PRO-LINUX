//! **Una lista de tareas en su burbuja**, como en el movil
//! (`MensajesActivity.FilaDeMiniApp`, 11-nov-2026, el usuario: «que las
//! listas de tareas se vean como en android en el chat también»).
//!
//! Antes era una fila de archivo: la casilla redonda, el titulo y «3 de 7».
//! Ahora es la del movil: el icono de la lista y su titulo en negrita, y
//! debajo **sus tareas**, hasta ocho, cada una con su casilla; lo hecho,
//! tachado y apagado, y de las que no caben, «y N más». Las cuentas (que se
//! ensena y donde cae) son de `pindesk_ui::tarjeta_de_tareas`.
//!
//! - **Se marca aqui mismo**: pulsar una tarea la tacha o la destacha, por
//!   el mismo camino que la ventana de Tareas (`tareas::marcar`, que antes
//!   comprueba que el numero sigue siendo esa tarea) y sale ya a los demas
//!   aparatos (`pedidos::reescribir` → `avisar_tareas`). Con el raton
//!   encima, la fila se resalta y el cursor es la mano: en el movil es la
//!   onda del dedo.
//! - **Lo demas abre la lista**: el titulo, «y N más» o el borde de la
//!   burbuja siguen siendo la burbuja, que abre la ventana de Tareas en esa
//!   lista (`abrir_mensaje`, como antes).
//! - Eligiendo burbujas (la seleccion), las tareas no se marcan: pulsar
//!   elige la burbuja, como en cualquier otra.

use pindesk_geom::{Punto, Rect};
use pindesk_proyecto::cuaderno::Mensaje;
use pindesk_proyecto::mini;
use pindesk_render::icono::material as mi;
use pindesk_render::{Color, EstiloTexto, Pintor, RectF, Tramo};
use pindesk_store::Catalogo;
use pindesk_ui::tarjeta_de_tareas as tt;

use super::{Abierto, Efecto, Zona, con_alfa};

/// Lo que se ensena de una tarea: sin su fecha de creacion (`➕`), su hora
/// de recordar (`⏰`) ni sus imagenes, en un renglon (`Tareas.legible` del
/// movil). Una tarea que solo era una foto se ensena con el icono de foto:
/// una casilla sin nada al lado no diria que hay que hacer.
pub(crate) fn legible(crudo: &str) -> String {
    let sin_hora = crate::tareas::sin_hora(crudo);
    let (visible, _) = mini::partir(&sin_hora);
    let (texto, imagenes) = mini::imagenes_de(visible);
    let texto = pindesk_render::lienzo::en_una_linea(texto.trim()).into_owned();
    if texto.is_empty() && !imagenes.is_empty() {
        "\u{1f5bc}".to_string()
    } else {
        texto
    }
}

/// El texto de una subtarea de nivel `nivel` con su flecha delante, para que
/// se lea dentro de la de encima. Una cabecera (nivel 0) sale tal cual.
pub(crate) fn con_sangria(nivel: u8, texto: String) -> String {
    if nivel == 0 {
        texto
    } else {
        format!("{}↳ {texto}", "   ".repeat(usize::from(nivel - 1)))
    }
}

/// La tarjeta de un mensaje, si es una lista de tareas. `de_serie`: el
/// titulo cuando la lista no tiene ni titulo ni nombre («Lista de tareas»).
pub(super) fn tarjeta_de(m: &Mensaje, de_serie: &str) -> Option<tt::Tarjeta> {
    if !crate::pedidos::es_lista(m) {
        return None;
    }
    let titulo = match crate::pedidos::nombre_de_lista(m) {
        t if t.trim().is_empty() => de_serie.to_string(),
        t => pindesk_render::lienzo::en_una_linea(t.trim()).into_owned(),
    };
    Some(tt::Tarjeta::de(
        titulo,
        mini::leer_tareas(&m.texto)
            .into_iter()
            // Una subtarea (6-dic-2026) se ve dentro de la de encima.
            .map(|t| (con_sangria(t.nivel, legible(&t.texto)), t.hecha)),
    ))
}

/// La tarjeta ya medida: lo que va en las piezas de la burbuja.
pub(super) struct Medida {
    pub(super) tarjeta: tt::Tarjeta,
    /// El titulo como cabe, con «…» si no cabia.
    titulo: String,
    /// «y 3 más», si hay sobrantes.
    sobrantes: String,
    pub(super) ancho: f32,
    pub(super) alto: f32,
}

fn negrita(texto: &str) -> [Tramo; 1] {
    [Tramo {
        inicio: 0,
        longitud: texto.encode_utf16().count() as u32,
        estilo: EstiloTexto {
            negrita: true,
            ..Default::default()
        },
    }]
}

/// Sin partir: el titulo va en un renglon.
const SIN_PARTIR: f32 = 100_000.0;

fn ancho_negrita(p: &Pintor, texto: &str, tam: f32) -> f32 {
    p.medir_parrafo(texto, tam, SIN_PARTIR, &negrita(texto)).0
}

/// El titulo recortado con «…» para que quepa en `ancho` (la negrita no
/// tiene renglon con puntos suspensivos en el pintor). Lo que ya cabe sale
/// tal cual, con una sola medida.
fn titulo_que_cabe(p: &Pintor, titulo: &str, tam: f32, ancho: f32) -> String {
    if ancho_negrita(p, titulo, tam) <= ancho {
        return titulo.to_string();
    }
    let letras: Vec<char> = titulo.chars().collect();
    let con = |n: usize| {
        let mut s: String = letras[..n].iter().collect();
        s = s.trim_end().to_string();
        s.push('…');
        s
    };
    // La mayor cantidad de letras que cabe, por busqueda binaria.
    let (mut bajo, mut alto) = (0usize, letras.len());
    while bajo < alto {
        let medio = (bajo + alto).div_ceil(2);
        if ancho_negrita(p, &con(medio), tam) <= ancho {
            bajo = medio;
        } else {
            alto = medio - 1;
        }
    }
    con(bajo)
}

/// **Mide la tarjeta** de un mensaje; `None` si no es una lista de tareas.
pub(super) fn medir(
    p: &Pintor,
    m: &Mensaje,
    textos: &Catalogo,
    e: f32,
    ancho_max: f32,
) -> Option<Medida> {
    let tarjeta = tarjeta_de(m, &textos.t("mini-tareas"))?;
    let escala = (e * 100.0).round() as u32;
    let tam_titulo = tt::TITULO_TAM as f32 * e;
    let tam_tarea = tt::TAREA_TAM as f32 * e;
    let hueco_titulo =
        (ancho_max - (tt::ICONO + tt::AIRE_ICONO + tt::AIRE_DERECHA) as f32 * e).max(0.0);
    let titulo = titulo_que_cabe(p, &tarjeta.titulo, tam_titulo, hueco_titulo);
    let ancho_titulo = ancho_negrita(p, &titulo, tam_titulo);
    let ancho_tarea = tarjeta
        .filas
        .iter()
        .map(|f| p.medir_texto(&f.texto, tam_tarea).0)
        .fold(0.0f32, f32::max);
    let sobrantes = if tarjeta.sobrantes > 0 {
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("n", tarjeta.sobrantes as i64);
        textos.t_args("chat-tareas-y-mas", &args)
    } else {
        String::new()
    };
    let ancho_sobrantes = p.medir_texto(&sobrantes, tt::SOBRANTES_TAM as f32 * e).0;
    let ancho = tt::ancho(
        ancho_titulo.ceil() as u32,
        ancho_tarea.max(ancho_sobrantes).ceil() as u32,
        ancho_max.max(0.0) as u32,
        escala,
    ) as f32;
    let alto = tt::alto(tarjeta.filas.len(), tarjeta.sobrantes > 0, escala) as f32;
    Some(Medida {
        tarjeta,
        titulo,
        sobrantes,
        ancho,
        alto,
    })
}

/// Los colores de la burbuja en la que va: su texto, su tinta apagada (la
/// de la hora) y el acento (el de sus enlaces, que se lee sobre ella).
pub(super) struct Colores {
    pub(super) texto: Color,
    pub(super) apagado: Color,
    pub(super) acento: Color,
}

/// **Pinta la tarjeta** en `x, y` con `ancho` de sitio. `sobre`: la tarea
/// (su numero en el documento) que tiene el raton encima. Devuelve donde
/// cayo cada tarea, con su numero, para el raton.
#[allow(clippy::too_many_arguments)] // pintor, medida, sitio, colores, raton y escala
pub(super) fn pintar(
    p: &Pintor,
    md: &Medida,
    x: i32,
    y: f32,
    ancho: u32,
    c: &Colores,
    sobre: Option<usize>,
    e: f32,
) -> Vec<(Rect, usize)> {
    let escala = (e * 100.0).round() as u32;
    let t = &md.tarjeta;
    let d = tt::disponer(
        x,
        y.round() as i32,
        ancho,
        t.filas.len(),
        t.sobrantes > 0,
        escala,
    );
    let rf = |r: Rect| RectF {
        x: r.x as f32,
        y: r.y as f32,
        ancho: r.ancho as f32,
        alto: r.alto as f32,
    };
    // La cabecera: el icono de la lista en el acento y el titulo en negrita.
    p.icono(&mi::CHECKLIST, rf(d.icono), c.acento);
    let tam_titulo = tt::TITULO_TAM as f32 * e;
    let (_, alto_titulo) =
        p.medir_parrafo(&md.titulo, tam_titulo, SIN_PARTIR, &negrita(&md.titulo));
    let caja_titulo = rf(d.titulo);
    p.empujar_recorte(caja_titulo);
    p.parrafo(
        &md.titulo,
        caja_titulo.x,
        caja_titulo.y + (caja_titulo.alto - alto_titulo) / 2.0,
        tam_titulo,
        SIN_PARTIR,
        &negrita(&md.titulo),
        c.texto,
    );
    p.soltar_recorte();

    let tam = tt::TAREA_TAM as f32 * e;
    let mut puestas = Vec::with_capacity(t.filas.len());
    for (fila, sitio) in t.filas.iter().zip(&d.filas) {
        if sobre == Some(fila.indice) {
            let caja = rf(sitio.caja);
            p.rellenar_redondeado(
                RectF {
                    x: caja.x - 4.0 * e,
                    ancho: caja.ancho + 8.0 * e,
                    ..caja
                },
                4.0 * e,
                con_alfa(c.texto, 0.08),
            );
        }
        // La casilla: marcada en el acento; vacia, en la tinta apagada.
        let (icono, tinta) = if fila.hecha {
            (&mi::CHECK_BOX, c.acento)
        } else {
            (&mi::CHECK_BOX_OUTLINE_BLANK, c.apagado)
        };
        p.icono(icono, rf(sitio.casilla), tinta);
        let color = if fila.hecha { c.apagado } else { c.texto };
        let (w, h) = p.medir_texto(&fila.texto, tam);
        let caja = rf(sitio.texto);
        let ty = caja.y + (caja.alto - h) / 2.0;
        p.texto_linea(&fila.texto, caja.x, ty, tam, caja.ancho + 1.0, color);
        // Lo hecho, tachado de punta a punta de lo que se ve.
        if fila.hecha {
            let largo = w.min(caja.ancho);
            let ly = ty + h * 0.55;
            p.linea((caja.x, ly), (caja.x + largo, ly), 1.2 * e, color);
        }
        puestas.push((sitio.caja, fila.indice));
    }
    if let Some(r) = d.sobrantes {
        let r = rf(r);
        p.texto_linea(
            &md.sobrantes,
            r.x,
            r.y + 2.0 * e,
            tt::SOBRANTES_TAM as f32 * e,
            r.ancho + 1.0,
            c.apagado,
        );
    }
    puestas
}

/// La tarea (mensaje, numero en el documento) que hay bajo el raton, segun
/// lo pintado en el ultimo fotograma.
pub(super) fn bajo(a: &Abierto, l: Punto) -> Option<(usize, usize)> {
    a.zonas
        .borrow()
        .iter()
        .rev()
        .find(|(r, _)| r.contiene(l))
        .and_then(|(_, z)| match z {
            Zona::Tarea(i, k) => Some((*i, *k)),
            _ => None,
        })
}

/// **Tacha o destacha** la tarea `k` (su numero en el documento) de la
/// lista del mensaje `i`, como la casilla de la ventana de Tareas: si la
/// lista cambio mientras tanto (en otra ventana o llegada del movil), no se
/// toca nada y se dice. Despues se relee el mensaje, para ensenar lo que
/// quedo de verdad.
pub(super) fn alternar(a: &mut Abierto, i: usize, k: usize, textos: &Catalogo) -> Efecto {
    let Some(lista) = a
        .mensajes
        .get(i)
        .and_then(|m| crate::tareas::lista_de(&a.ficha, m))
    else {
        return Efecto::Nada;
    };
    let Some(fila) = lista.filas.get(k).cloned() else {
        return Efecto::Nada;
    };
    let aviso = match crate::tareas::marcar(&a.raiz, &lista, &fila, !fila.hecha) {
        Ok(true) => None,
        Ok(false) => Some(textos.t("tareas-cambio")),
        Err(err) => {
            tracing::warn!(?err, "chat: no se pudo marcar la tarea");
            Some(err.aviso(textos))
        }
    };
    match crate::pedidos::mensaje_de(&a.raiz, &lista.proyecto, &lista.codigo) {
        Ok(nuevo) if a.mensajes.get(i).is_some_and(|m| m.id == nuevo.id) => {
            a.remedir(&nuevo.id);
            a.mensajes[i] = nuevo;
        }
        // Se borro o se movio: que el cuaderno se vuelva a leer entero.
        _ => crate::ventana_chat::refrescar(),
    }
    // La ventana de Tareas, la sincronizacion y Jev, como al marcar alli.
    crate::tareas::refrescar();
    aviso.map_or(Efecto::Cambio, Efecto::Aviso)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_proyecto::cuaderno::Clase;

    fn lista(texto: &str, nombre: &str) -> Mensaje {
        Mensaje {
            id: "l1".into(),
            clase: Some(Clase::MiniApp),
            miniapp: Some(mini::TAREAS.into()),
            nombre: nombre.into(),
            texto: texto.into(),
            ..Default::default()
        }
    }

    #[test]
    fn lo_legible_quita_la_fecha_la_hora_y_las_imagenes() {
        assert_eq!(legible("pan ➕ 2026-10-02"), "pan");
        assert_eq!(
            legible("Llamar al banco ➕ 2026-10-08 ⏰ 2026-10-09 10:00"),
            "Llamar al banco"
        );
        assert_eq!(
            legible("yeso ![img 1](pixpin:files/a.png) ➕ 2026-10-02"),
            "yeso"
        );
        // Solo una foto: el icono de foto, no una casilla muda.
        assert_eq!(legible("![img 1](pixpin:files/a.png)"), "\u{1f5bc}");
        // Caso negativo: una fecha que no existe se queda como texto.
        assert_eq!(legible("pan ➕ 2026-02-30"), "pan ➕ 2026-02-30");
    }

    #[test]
    fn una_lista_del_movil_se_lee_como_su_tarjeta() {
        let m = lista(
            "# La compra\n\n- [x] pan ➕ 2026-10-02\n- [ ] leche\n* [X] huevos",
            "",
        );
        let t = tarjeta_de(&m, "Lista de tareas").unwrap();
        assert_eq!(t.titulo, "La compra");
        let filas: Vec<(&str, bool)> = t
            .filas
            .iter()
            .map(|f| (f.texto.as_str(), f.hecha))
            .collect();
        assert_eq!(filas, [("pan", true), ("leche", false), ("huevos", true)]);
        assert_eq!((t.total, t.hechas, t.sobrantes), (3, 2, 0));
        // El numero de cada una es el del documento: el que se marca.
        assert_eq!(t.filas[2].indice, 2);
    }

    #[test]
    fn sin_titulo_vale_el_nombre_y_sin_nombre_el_de_serie() {
        let m = lista("- [ ] a", "Obra");
        assert_eq!(tarjeta_de(&m, "Lista de tareas").unwrap().titulo, "Obra");
        let m = lista("- [ ] a", "");
        assert_eq!(
            tarjeta_de(&m, "Lista de tareas").unwrap().titulo,
            "Lista de tareas"
        );
    }

    #[test]
    fn lo_que_no_es_una_lista_no_tiene_tarjeta() {
        let mut m = lista("- [ ] a", "");
        m.miniapp = Some(mini::GASTOS.into());
        assert!(tarjeta_de(&m, "x").is_none());
        let nota = Mensaje {
            clase: Some(Clase::Nota),
            texto: "- [ ] parece una lista".into(),
            ..Default::default()
        };
        assert!(tarjeta_de(&nota, "x").is_none());
    }

    #[test]
    fn una_lista_larga_ensena_ocho_y_cuenta_el_resto() {
        let texto: String = (0..12).map(|n| format!("- [ ] t{n}\n")).collect();
        let t = tarjeta_de(&lista(&texto, "L"), "x").unwrap();
        assert_eq!(t.filas.len(), tt::FILAS);
        assert_eq!(t.sobrantes, 4);
        assert_eq!(t.filas.last().map(|f| f.texto.as_str()), Some("t7"));
    }
}
