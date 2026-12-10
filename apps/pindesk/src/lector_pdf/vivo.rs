//! **Elegir el texto en vivo, en un PDF y en un Word o PowerPoint** (Android
//! `b12aebbb`, 17-nov-2026, el dueño: «la selección no me va siguiendo»).
//! Lo puro esta en `pindesk_docs::seleccion_texto` (lo prueba Linux); aqui va
//! lo del lector: el raton, las hojas en la ventana y lo que se pinta.
//!
//! - **Arrastrar** elige en vivo, letra a letra, con la hoja que haya debajo
//!   del raton aunque sea otra o se salga de ella (por encima, su principio;
//!   por debajo, su final).
//! - **Doble clic** la palabra, **triple** el renglon, **cuadruple** el
//!   parrafo; arrastrando despues, de palabra en palabra (o de renglon en
//!   renglon).
//! - **Mayus+clic** lleva el final de lo elegido alli, sin perder el
//!   principio.
//! - **En el borde** de arriba o de abajo (o fuera de la ventana) la hoja
//!   corre sola mientras se arrastra ([`auto_desplazar`]).
//! - **Las asas** (dos gotas al principio y al final de lo elegido) mueven
//!   cada extremo despues de elegir. La lupa del movil no hace falta con un
//!   raton: el cursor no tapa lo que se elige.
//! - **El clic derecho** sobre lo elegido: copiar, resaltar, buscarlo en el
//!   documento o preguntar al asistente ([`menu`]).
//!
//! Solo leyendo: anotando, arrastrar es dibujar, y los comentarios se llevan
//! sus clics antes (`lector_pdf`).

use pindesk_docs::seleccion_texto::{self as st, Asa, Caja, Por, Seleccion, Viva};

use super::*;

/// Dos clics seguidos cuentan como doble si van en este tiempo (el de
/// Windows de fabrica) y a menos de estos pixeles.
pub(super) const MS_DOBLE_CLIC: u64 = 500;
pub(super) const PX_DOBLE_CLIC: f32 = 5.0;
/// El radio de la gota de un asa, en pixeles a 100 %.
const RADIO_ASA: f32 = 6.0;
/// La franja del borde que desplaza y lo mas que corre por fotograma, en
/// pixeles a 100 %.
const BORDE: f32 = 56.0;
const PASO_MAXIMO: f32 = 28.0;
/// El azul de las asas (el de elegir de Windows, entero).
const AZUL: Color = Color {
    r: 0.0,
    g: 0.47,
    b: 0.84,
    a: 1.0,
};

/// Lo que dura un gesto de elegir.
#[derive(Debug, Default)]
pub(super) struct Vivo {
    /// Lo que se esta eligiendo (entre pulsar y soltar).
    viva: Option<Viva>,
    /// El ultimo clic: cuando, donde y cuantos seguidos lleva.
    pub(super) clics: (u64, (f32, f32), u8),
    /// Doble o triple clic, Mayus o un asa: lo elegido se queda al soltar
    /// aunque no se mueva el raton.
    fijo: bool,
    /// La Mayus estaba pulsada al pulsar (la pone el bucle).
    pub(super) mayus: bool,
    /// La hoja corre sola: el bucle va a 60 Hz.
    pub(super) desplazando: bool,
}

/// Lo elegido ahora (de un Word o de un PDF).
pub(super) fn seleccion(e: &Estado) -> Option<Seleccion> {
    match e.office.as_ref() {
        Some(o) => o.seleccion,
        None => e.elegir.seleccion,
    }
}

fn poner(e: &mut Estado, s: Option<Seleccion>) {
    match e.office.as_mut() {
        Some(o) => o.seleccion = s,
        None => e.elegir.seleccion = s,
    }
}

/// Las letras y sus cajas de la hoja `i`, si ya estan; en un PDF, si no, se
/// piden al hilo de las hojas.
fn capa(e: &mut Estado, i: usize) -> Option<(Vec<char>, Vec<Option<Caja>>)> {
    let r = super::marcar::con_texto(e, i, |t, _| (t.texto.chars().collect(), t.cajas.clone()));
    if r.is_none() && e.office.is_none() {
        e.elegir.falta = Some(i);
    }
    r
}

/// La hoja bajo el raton y el punto en fracciones de ella, aunque se salga.
fn bajo(e: &Estado, m: Marco) -> Option<(usize, f32, f32)> {
    let (i, p) = en_la_hoja(e, m)?;
    let alto = (*e.hojas.altos.get(i)?).max(1e-3);
    Some((i, p.x / vista::ANCHO_HOJA, p.y / alto))
}

/// Un punto de la hoja `i` (en fracciones) en la ventana.
fn a_pantalla(e: &Estado, m: Marco, i: usize, fx: f32, fy: f32) -> Option<(f32, f32)> {
    let s = px(e, m);
    let arriba = *e.hojas.arriba.get(i)?;
    let alto = *e.hojas.altos.get(i)?;
    Some((
        (fx * vista::ANCHO_HOJA - e.x) * s,
        (arriba + fy * alto - e.y) * s,
    ))
}

/// **Las asas en la ventana**: para el principio y el final de lo elegido,
/// la raya (x, y de arriba, y de abajo) donde va cada una.
fn asas_en_pantalla(e: &mut Estado, m: Marco) -> Vec<(Asa, (f32, f32, f32))> {
    let Some(sel) = seleccion(e).filter(|s| !s.vacia()) else {
        return Vec::new();
    };
    let (a, b) = sel.ordenada();
    let mut v = Vec::new();
    for (asa, i) in [(Asa::Principio, a.0), (Asa::Final, b.0)] {
        let Some(cajas) = super::marcar::con_texto(e, i, |t, _| t.cajas.clone()) else {
            continue;
        };
        let (primera, ultima) = st::asas(sel, i, &cajas);
        let (caja, x) = match asa {
            Asa::Principio => match primera {
                Some(c) => (c, c[0]),
                None => continue,
            },
            Asa::Final => match ultima {
                Some(c) => (c, c[2]),
                None => continue,
            },
        };
        let (Some((px0, py0)), Some((_, py1))) = (
            a_pantalla(e, m, i, x, caja[1]),
            a_pantalla(e, m, i, x, caja[3]),
        ) else {
            continue;
        };
        v.push((asa, (px0, py0, py1)));
    }
    v
}

/// El asa bajo el raton, si hay una.
fn asa_bajo(e: &mut Estado, m: Marco) -> Option<Asa> {
    let r = RADIO_ASA * m.e;
    let (x, y) = e.raton;
    asas_en_pantalla(e, m)
        .into_iter()
        .find(|(_, (ax, y0, y1))| {
            let gota = (x - ax).hypot(y - (y1 + r)) <= r * 1.6;
            let raya = (x - ax).abs() <= r && y >= *y0 && y <= *y1;
            gota || raya
        })
        .map(|(a, _)| a)
}

/// **Al pulsar leyendo**: un asa la coge, Mayus+clic extiende lo elegido y,
/// sobre una letra, empieza a elegir (por letras, palabras, renglones o
/// parrafos segun los clics seguidos). `false` si no es nada de eso.
pub(super) fn pulsar(e: &mut Estado, m: Marco, sobre_letra: bool) -> bool {
    if e.anotando || e.error.is_some() {
        return false;
    }
    let mayus = std::mem::take(&mut e.vivo.mayus);
    // Un asa: se arrastra ese extremo, por letras.
    if let Some(asa) = asa_bajo(e, m)
        && let Some(sel) = seleccion(e)
    {
        let s = st::coger(sel, asa);
        e.vivo.viva = Some(Viva {
            sel: s,
            por: Por::Letra,
            inicio: (s.ancla.0, s.ancla.1..s.ancla.1),
        });
        e.vivo.fijo = true;
        return true;
    }
    let Some((i, fx, fy)) = bajo(e, m) else {
        return false;
    };
    // Mayus+clic con algo elegido: el final va alli (en cualquier sitio de
    // la hoja, aunque no sea sobre una letra).
    if mayus && let Some(sel) = seleccion(e).filter(|s| !s.vacia()) {
        let Some((_, cajas)) = capa(e, i) else {
            return false;
        };
        let Some(k) = st::punto_en(&cajas, fx, fy) else {
            return false;
        };
        let s = Viva::extender(sel, (i, k));
        poner(e, Some(s));
        e.vivo.viva = Some(Viva {
            sel: s,
            por: Por::Letra,
            inicio: (s.ancla.0, s.ancla.1..s.ancla.1),
        });
        e.vivo.fijo = true;
        return true;
    }
    if !sobre_letra {
        return false;
    }
    let Some((letras, cajas)) = capa(e, i) else {
        return false;
    };
    // Doble, triple y cuadruple clic.
    let ahora = ahora_ms();
    let (antes, donde, cuantos) = e.vivo.clics;
    let seguido = ahora.saturating_sub(antes) <= MS_DOBLE_CLIC
        && (e.raton.0 - donde.0).abs().max((e.raton.1 - donde.1).abs()) <= PX_DOBLE_CLIC * m.e;
    let cuantos = if seguido { (cuantos % 4) + 1 } else { 1 };
    e.vivo.clics = (ahora, e.raton, cuantos);
    let por = Por::de_clics(cuantos);
    let k = match por {
        Por::Letra => st::letra_cercana(&cajas, fx, fy),
        // La letra de debajo, no el hueco entre dos.
        _ => st::letra_debajo(&cajas, fx, fy).or_else(|| st::letra_cercana(&cajas, fx, fy)),
    }
    .unwrap_or(0);
    let v = Viva::empezar(i, &letras, &cajas, k, por);
    poner(e, Some(v.sel));
    e.vivo.viva = Some(v);
    e.vivo.fijo = por != Por::Letra;
    true
}

/// **Arrastrando**: la punta de lo elegido va al raton, en vivo.
pub(super) fn mover(e: &mut Estado, m: Marco) {
    if e.vivo.viva.is_none() {
        return;
    }
    let Some((i, fx, fy)) = bajo(e, m) else {
        return;
    };
    let Some((letras, cajas)) = capa(e, i) else {
        return;
    };
    let Some(k) = st::punto_en(&cajas, fx, fy) else {
        // Una hoja sin texto (escaneada): lo elegido se queda como esta.
        return;
    };
    let Some(v) = e.vivo.viva.as_mut() else {
        return;
    };
    v.llevar(i, &letras, &cajas, k);
    let s = v.sel;
    poner(e, Some(s));
}

/// **Al soltar**: `true` si lo elegido se queda aunque no se moviera el
/// raton (doble clic, Mayus, un asa).
pub(super) fn soltar(e: &mut Estado) -> bool {
    e.vivo.viva = None;
    e.vivo.desplazando = false;
    std::mem::take(&mut e.vivo.fijo)
}

/// Si se esta eligiendo (entre pulsar y soltar).
pub(super) fn eligiendo(e: &Estado) -> bool {
    e.vivo.viva.is_some()
}

/// **La hoja corre sola en el borde** mientras se arrastra eligiendo: un
/// paso por vuelta del bucle (que va a 60 Hz mientras tanto). `true` si se
/// movio.
pub(super) fn auto_desplazar(e: &mut Estado, m: Marco) -> bool {
    if !eligiendo(e) {
        e.vivo.desplazando = false;
        return false;
    }
    let v = st::auto_desplazamiento(e.raton.1, m.alto, BORDE * m.e, PASO_MAXIMO * m.e);
    e.vivo.desplazando = v != 0.0;
    if v == 0.0 {
        return false;
    }
    let antes = e.y;
    e.y += v / px(e, m);
    acotar(e, m);
    if e.y == antes {
        // Ya en el principio o en el final: nada que correr.
        e.vivo.desplazando = false;
        return false;
    }
    mover(e, m);
    true
}

/// La forma del cursor sobre un asa (la flecha de mover a lo ancho).
pub(super) fn sobre_un_asa(e: &mut Estado, m: Marco) -> bool {
    !e.anotando && !eligiendo(e) && asa_bajo(e, m).is_some()
}

/// **Pinta las asas** de lo elegido (en la ventana, encima de las hojas).
pub(super) fn pintar_asas(e: &mut Estado, p: &Pintor, m: Marco) {
    if e.anotando || e.fotografiando || eligiendo(e) {
        return;
    }
    let r = RADIO_ASA * m.e;
    for (_, (x, y0, y1)) in asas_en_pantalla(e, m) {
        p.rellenar(
            RectF {
                x: x - 1.0 * m.e,
                y: y0,
                ancho: 2.0 * m.e,
                alto: (y1 - y0).max(1.0),
            },
            AZUL,
        );
        p.circulo((x, y1 + r), r, AZUL);
    }
}

/// Lo que se puede hacer con lo elegido desde el clic derecho.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DelMenu {
    Copiar,
    Resaltar,
    Buscar,
    Preguntar,
}

/// **El menu del clic derecho sobre lo elegido**: `None` si no hay nada
/// elegido o se cerro sin elegir.
pub(super) fn menu(e: &Estado, textos: &Catalogo) -> Option<DelMenu> {
    if e.anotando || seleccion(e).is_none_or(|s| s.vacia()) {
        return None;
    }
    let mut filas = vec![
        (textos.t("lector-elegido-copiar"), DelMenu::Copiar),
        (textos.t("lector-elegido-resaltar"), DelMenu::Resaltar),
        (textos.t("lector-elegido-buscar"), DelMenu::Buscar),
    ];
    if pindesk_cuenta::puede(pindesk_cuenta::ids::ASISTENTE) {
        filas.push((textos.t("lector-elegido-preguntar"), DelMenu::Preguntar));
    }
    let entradas: Vec<(u32, String)> = filas
        .iter()
        .enumerate()
        .map(|(i, (t, _))| (i as u32 + 1, t.clone()))
        .collect();
    let hwnd = windows::Win32::Foundation::HWND(e.hwnd as *mut core::ffi::c_void);
    let k = pindesk_shell::menu_llano(hwnd, &entradas)?;
    filas.get(k as usize - 1).map(|(_, a)| *a)
}

/// El texto elegido ahora, de un Word o de un PDF.
pub(super) fn texto(e: &mut Estado) -> String {
    match e.office.as_mut() {
        Some(o) => o.texto_elegido(),
        None => elegir::texto_elegido(e),
    }
}

/// Lo elegido en una linea y no muy largo: lo que se busca o se pregunta.
pub(super) fn corto(t: &str, max: usize) -> String {
    let llano = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if llano.chars().count() <= max {
        return llano;
    }
    let mut s: String = llano.chars().take(max).collect();
    s.push('…');
    s
}

/// **Preguntar al asistente por lo elegido**: el chat «Asistente» se abre con
/// la pregunta empezada (el texto elegido, de que documento y pagina), para
/// que el usuario la complete y la envie (como «Preguntar al asistente sobre
/// esta zona» de los planos).
pub(super) fn preguntar(e: &mut Estado, ruta: &Path) {
    let elegido = texto(e);
    if elegido.trim().is_empty() {
        return;
    }
    let pagina = seleccion(e).map_or(1, |s| s.ordenada().0.0 + 1);
    let idioma = crate::salida::idioma_actual();
    let raiz = e.ubicacion.raiz().to_path_buf();
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    let aparato = crate::letras_que_viajan::aparato(&raiz);
    let ficha = match pindesk_proyecto::almacen::asegurar_asistente(&raiz, ahora, &aparato) {
        Ok(f) => f,
        Err(err) => {
            tracing::warn!(%err, "lector: no se pudo abrir el chat del asistente");
            return;
        }
    };
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("archivo", pindesk_docs::nombre(ruta));
    args.set("pagina", pagina as i64);
    args.set("texto", corto(&elegido, 1500));
    let borrador = Catalogo::nuevo(idioma).t_args("lector-elegido-preguntar-borrador", &args);
    crate::ventana_chat::ir_a_con_borrador(
        idioma,
        e.ubicacion.clone(),
        crate::notas_md::paginas_vivas::opciones_del_lienzo(),
        ficha.id,
        borrador,
    );
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_se_busca_va_en_una_linea_y_corto() {
        assert_eq!(corto("  Hola\n  mundo  ", 40), "Hola mundo");
        assert_eq!(corto("abcdef", 3), "abc…");
        // Caso negativo: lo vacio sigue vacio.
        assert_eq!(corto(" \n ", 5), "");
    }
}
