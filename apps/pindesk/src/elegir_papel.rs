//! **El selector del papel del cuaderno** (11-dic-2026, Android 0.214,
//! `motor/ElegirPapel.kt`). El usuario: «en Android me deja elegir el tipo de
//! hoja (A4, cuadriculada, rayada, etc.); aca no me deja elegir».
//!
//! Sale al crear un «Cuaderno de hojas» desde Funciones (boton «Crear») y
//! desde el papel de una hoja en el lienzo (boton «Aplicar», con «Solo esta
//! hoja» o «Todas las hojas»). A la izquierda las muestras de las 28 pautas,
//! cada una **la pauta de verdad** de un trozo de 60 × 80 mm
//! (`pautas_de_hoja::pauta_completa`), por apartados y con la rueda si no
//! caben; a la derecha el tamano, de pie o tumbada, el color del papel, a
//! quien se aplica, la hoja tal como va a salir y los botones. Pintado con
//! Direct2D como la hoja de fecha (`hoja_fecha`), con los colores del tema
//! (`pindesk_ui::dialogo::Paleta`). Las cuentas y el teclado son de
//! `pindesk_ui::elegir_papel`, con pruebas.
//!
//! Corre en el hilo que lo llama, con su propio bucle, y vuelve con lo
//! elegido o `None`. Lo que llega mientras a otras ventanas del mismo hilo
//! (pintar, el DPI) se les devuelve al salir.

#![forbid(unsafe_code)]

use anyhow::{Context, Result};
use pindesk_geom::Punto;
use pindesk_motor2d::cuaderno::{
    COLORES_DEL_PAPEL, PapelDelCuaderno, color_rgb, proporcion_de_la_hoja,
};
use pindesk_motor2d::elemento::TamanoPapel;
use pindesk_motor2d::pautas_de_hoja::{self, ClaseRaya, Raya, TipoPauta};
use pindesk_render::{Pintor, Superficie};
use pindesk_shell::overlay::{EventoOverlay, FormaCursorWin, VentanaOverlay};
use pindesk_store::Catalogo;
use pindesk_ui::dialogo::{self, Caja, Estado, Paleta};
use pindesk_ui::elegir_papel::{self as ui, Disposicion, Fin, Respuesta, Selector, Zona};

use crate::dialogo_pintado::{self as pieza, color, rect};
use crate::overlay::Recursos;

/// Lo que pide quien abre el selector.
pub struct Pedido<'a> {
    pub textos: &'a Catalogo,
    /// El papel con el que abre (el de la hoja, o el de fabrica al crear).
    pub inicial: PapelDelCuaderno,
    /// Si salen «Solo esta hoja» y «Todas las hojas».
    pub con_alcance: bool,
    /// Al crear un cuaderno: el titulo y el boton lo dicen.
    pub crear: bool,
}

/// **Abre el selector y espera**: el papel elegido y si es solo para esta
/// hoja, o `None` si se cancelo.
pub fn elegir(p: &Pedido) -> Option<(PapelDelCuaderno, bool)> {
    let textos = Textos::de(p.textos, p.crear);
    let mut st = Abierto {
        sel: Selector::nuevo(p.inicial, p.con_alcance, p.crear),
        raton: (-1.0, -1.0),
        pulsado: None,
        resto_rueda: 0,
        fin: None,
        paleta: Paleta::actual(),
    };
    let hecho = crate::dispositivo_perdido::con_recursos("papel del cuaderno", |r| {
        if st.fin.is_some() {
            return Ok(());
        }
        abrir_ventana(r, &textos, &mut st)
    });
    if let Err(e) = hecho {
        tracing::warn!(?e, "el selector del papel no se pudo abrir");
    }
    match st.fin.flatten()? {
        Fin::Elegido(papel, solo) => Some((papel, solo)),
        Fin::Cancelado => None,
    }
}

/// Los textos, leidos una vez.
struct Textos {
    titulo: String,
    tamano: String,
    color: String,
    vertical: String,
    horizontal: String,
    carta: String,
    solo_esta: String,
    todas: String,
    cancelar: String,
    aceptar: String,
    grupos: Vec<String>,
    pautas: Vec<String>,
    colores: Vec<String>,
}

impl Textos {
    fn de(t: &Catalogo, crear: bool) -> Textos {
        Textos {
            titulo: t.t(if crear {
                "cuaderno-papel-nuevo"
            } else {
                "cuaderno-papel-titulo"
            }),
            tamano: t.t("cuaderno-papel-tamano"),
            color: t.t("cuaderno-papel-color"),
            vertical: t.t("cuaderno-papel-vertical"),
            horizontal: t.t("cuaderno-papel-horizontal"),
            carta: t.t("cuaderno-papel-carta"),
            solo_esta: t.t("cuaderno-papel-solo-esta-hoja"),
            todas: t.t("cuaderno-papel-todas-las-hojas"),
            cancelar: t.t("confirmar-cancelar"),
            aceptar: t.t(if crear {
                "cuaderno-papel-crear"
            } else {
                "cuaderno-papel-aplicar"
            }),
            grupos: ui::GRUPOS
                .iter()
                .map(|g| t.t(ui::clave_del_grupo(*g)))
                .collect(),
            pautas: TipoPauta::TODAS
                .iter()
                .map(|p| t.t(&ui::clave_de_la_pauta(*p)))
                .collect(),
            colores: (0..COLORES_DEL_PAPEL.len())
                .map(|i| t.t(&ui::clave_del_color(i)))
                .collect(),
        }
    }

    fn tamano(&self, t: TamanoPapel) -> &str {
        match t {
            TamanoPapel::A4 => "A4",
            TamanoPapel::A5 => "A5",
            _ => &self.carta,
        }
    }
}

/// El selector abierto en la ventana.
struct Abierto {
    sel: Selector,
    /// El raton, en pixeles de la ventana.
    raton: (f32, f32),
    pulsado: Option<Zona>,
    resto_rueda: i32,
    /// `Some` al terminar: lo elegido (`Some`) o la ventana cerrada (`None`).
    fin: Option<Option<Fin>>,
    paleta: Paleta,
}

fn monitor_en(
    monitores: &pindesk_geom::monitores::DisposicionMonitores,
    p: Punto,
) -> Option<pindesk_geom::monitores::Monitor> {
    monitores
        .monitor_en(p)
        .or_else(|| monitores.principal())
        .cloned()
}

/// La ventana entera: la tarjeta y su sombra alrededor.
fn tamano(escala: f32) -> (u32, u32) {
    let s = dialogo::SOMBRA;
    (
        ((ui::ANCHO + 2.0 * s) * escala).ceil() as u32,
        ((ui::ALTO + 2.0 * s) * escala).ceil() as u32,
    )
}

/// Si un evento es de los que la ventana de debajo tiene que ver al volver.
fn es_para_luego(ev: &EventoOverlay) -> bool {
    matches!(
        ev,
        EventoOverlay::Pintar
            | EventoOverlay::CambioDpi
            | EventoOverlay::Despierta
            | EventoOverlay::Atajo(_)
    )
}

/// El raton en pixeles de la tarjeta (sin la sombra).
fn en_tarjeta(p: (f32, f32), escala: f32) -> (f32, f32) {
    let s = dialogo::SOMBRA * escala;
    (p.0 - s, p.1 - s)
}

fn abrir_ventana(recursos: &Recursos, t: &Textos, st: &mut Abierto) -> Result<()> {
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let padre = pindesk_shell::overlay::rect_si_se_ve(pindesk_shell::overlay::ventana_delante());
    let centro = padre
        .map(|r| Punto {
            x: r.x + r.ancho as i32 / 2,
            y: r.y + r.alto as i32 / 2,
        })
        .unwrap_or_else(pindesk_shell::overlay::raton_en_pantalla);
    let monitor = monitor_en(&monitores, centro).context("sin monitor")?;
    let mut escala = monitor.escala_por_cien as f32 / 100.0;
    let (w, h) = tamano(escala);
    let (x, y) = pindesk_ui::pedir_clave::colocar(padre, monitor.area_trabajo, w, h);
    let mut marco = pindesk_geom::Rect {
        x,
        y,
        ancho: w,
        alto: h,
    };
    let mut ventana = VentanaOverlay::nueva_normal(marco, &t.titulo).context("sin ventana")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(&motor, &recursos.d3d(), ventana.handle(), w, h)
        .context("sin superficie")?;
    ventana.poner_siempre_encima(true);
    ventana.mostrar();
    ventana.enfocar();
    poner_arrastre(&ventana, escala);
    let mut d = ui::disponer(st.sel.con_alcance, escala);
    st.sel.asegurar_visible(&d);

    let mut luego: Vec<(_, EventoOverlay)> = Vec::new();
    let resultado = loop {
        pindesk_shell::overlay::bombear_pendientes();
        ventana.seguir_sitio(&mut marco);
        for (hv, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if hv != ventana.handle() {
                if es_para_luego(&ev) {
                    luego.push((hv, ev));
                }
                continue;
            }
            match ev {
                EventoOverlay::Cerrar => {
                    if recursos.perdido().is_some() {
                        pindesk_shell::overlay::devolver_eventos_pendientes(luego);
                        return Ok(());
                    }
                    st.fin = Some(Some(Fin::Cancelado));
                }
                EventoOverlay::CambioDpi => {
                    let c = Punto {
                        x: marco.x + marco.ancho as i32 / 2,
                        y: marco.y + marco.alto as i32 / 2,
                    };
                    if let Some(m) = monitor_en(&monitores, c) {
                        escala = m.escala_por_cien as f32 / 100.0;
                        let (w, h) = tamano(escala);
                        marco.ancho = w;
                        marco.alto = h;
                        ventana.mover(marco);
                        let _ = superficie.redimensionar(w, h);
                        poner_arrastre(&ventana, escala);
                        d = ui::disponer(st.sel.con_alcance, escala);
                        st.sel.rodar(&d, 0.0);
                    }
                }
                EventoOverlay::RatonMovido(q) => {
                    st.raton = ((q.x - marco.x) as f32, (q.y - marco.y) as f32);
                    let sobre = st.sel.zona_en(&d, en_tarjeta(st.raton, escala)).is_some();
                    ventana.poner_cursor(if sobre {
                        FormaCursorWin::Giro
                    } else {
                        FormaCursorWin::Flecha
                    });
                }
                EventoOverlay::BotonPulsado(q) => {
                    st.raton = ((q.x - marco.x) as f32, (q.y - marco.y) as f32);
                    st.pulsado = st.sel.zona_en(&d, en_tarjeta(st.raton, escala));
                }
                EventoOverlay::BotonSoltado(q) => {
                    st.raton = ((q.x - marco.x) as f32, (q.y - marco.y) as f32);
                    let soltado = st.sel.zona_en(&d, en_tarjeta(st.raton, escala));
                    if let Some(z) = st.pulsado.take().filter(|z| Some(*z) == soltado)
                        && let Some(fin) = st.sel.pulsar(z)
                    {
                        st.fin = Some(Some(fin));
                    }
                }
                EventoOverlay::Rueda(delta) => {
                    // Una muesca (120) baja tres filas de muestras, como una
                    // lista de Windows.
                    st.resto_rueda += delta;
                    let muescas = st.resto_rueda / 40;
                    if muescas != 0 {
                        st.resto_rueda -= muescas * 40;
                        let fila = (ui::MUESTRA_ALTO + ui::ROTULO + ui::HUECO) * escala;
                        st.sel.rodar(&d, -(muescas as f32) * fila / 3.0);
                    }
                }
                EventoOverlay::Tecla {
                    vk,
                    ctrl: false,
                    alt: false,
                    ..
                } => {
                    if let Respuesta::Fin(fin) = st.sel.tecla(&d, vk) {
                        st.fin = Some(Some(fin));
                    }
                }
                _ => {}
            }
        }
        if let Some(fin) = st.fin {
            break fin;
        }
        pintar_fotograma(&superficie, recursos, &d, t, st);
        pindesk_shell::overlay::esperar_eventos(Some(5_000));
        st.paleta = Paleta::actual();
    };
    st.fin = Some(resultado);
    drop(ventana);
    pindesk_shell::overlay::devolver_eventos_pendientes(luego);
    Ok(())
}

/// Le dice a Windows que la franja del titulo arrastra la ventana.
fn poner_arrastre(ventana: &VentanaOverlay, escala: f32) {
    let s = dialogo::SOMBRA * escala;
    ventana.poner_arrastre(
        vec![pindesk_geom::marco_vivo::cubrir(
            s,
            s,
            ui::ANCHO * escala,
            ui::TITULO * escala * 0.8,
        )],
        Vec::new(),
    );
}

fn pintar_fotograma(
    superficie: &Superficie,
    recursos: &Recursos,
    d: &Disposicion,
    t: &Textos,
    st: &Abierto,
) {
    let motor = recursos.motor();
    if let Ok(destino) = superficie.empezar(&motor) {
        let _ = motor.dibujar(&destino, |g: &Pintor| pintar(g, d, t, st));
        let _ = superficie.presentar();
    }
}

/// Un color de la paleta mezclado con la tarjeta.
fn tonal(pal: &Paleta, c: u32, cuanto: f32) -> u32 {
    pindesk_ui::aurora::mezclar(c, cuanto, pal.tarjeta)
}

/// Un chip redondeado (tamano y orientacion).
fn chip(g: &Pintor, pal: &Paleta, c: Caja, rotulo: &str, puesto: bool, encima: bool, e: f32) {
    let fondo = if puesto {
        pal.acento
    } else if encima {
        tonal(pal, pal.texto, 0.12)
    } else {
        pal.chip
    };
    g.rellenar_redondeado(rect(c), c.alto / 2.0, color(fondo, 1.0));
    let tam = 13.0 * e;
    let (w, h) = g.medir_texto(rotulo, tam);
    g.texto(
        rotulo,
        c.x + (c.ancho - w) / 2.0,
        c.y + (c.alto - h) / 2.0,
        tam,
        color(if puesto { pal.sobre_acento } else { pal.texto }, 1.0),
    );
}

/// Si un papel es de noche (su tinta clara).
fn es_de_noche(c: pindesk_motor2d::elemento::ColorRgba) -> bool {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b < 0.5
}

/// **Las rayas de una pauta** dentro de `caja` (pixeles), que es un trozo de
/// `mm_ancho` milimetros de ancho: la tinta de cada clase de raya, finas mas
/// tenues, el margen rojo y los puntos redondos (`MuestraDePauta`).
fn pintar_rayas(g: &Pintor, rayas: &[Raya], caja: Caja, mm: f32, noche: bool, e: f32) {
    let k = |p: (f64, f64)| (caja.x + p.0 as f32 * mm, caja.y + p.1 as f32 * mm);
    let (tinta, margen) = if noche {
        (0x7F93B5, 0xB0606E)
    } else {
        (0x8DA2C4, 0xE58C8C)
    };
    g.con_recorte(rect(caja), |g| {
        for r in rayas {
            let (c, grosor) = match r.clase {
                ClaseRaya::Margen => (color(margen, 1.0), 1.1),
                ClaseRaya::Fuerte | ClaseRaya::Eje => (color(tinta, 1.0), 1.1),
                _ => (color(tinta, 0.6), 0.6),
            };
            let grosor = grosor * e;
            let a = k(r.a);
            if r.radio > 0.0 {
                g.anillo(a, r.radio as f32 * mm, grosor, c);
            } else if r.clase == ClaseRaya::Punto {
                g.circulo(a, 0.9 * e, c);
            } else if r.clase == ClaseRaya::Guia {
                g.polilinea_discontinua(&[a, k(r.b)], grosor, c);
            } else {
                g.linea(a, k(r.b), grosor, c);
            }
        }
    });
}

/// **El selector entero**, en su estado.
fn pintar(g: &Pintor, d: &Disposicion, t: &Textos, st: &Abierto) {
    let e = d.escala;
    let s = dialogo::SOMBRA * e;
    let pal = &st.paleta;
    let sel = &st.sel;
    // Todo en pixeles de la tarjeta corridos la sombra.
    let en = |c: Caja| c.mover(s, s);
    let raton = en_tarjeta(st.raton, e);
    let sobre = sel.zona_en(d, raton);
    g.limpiar_transparente();
    pieza::tarjeta(g, pal, en(d.tarjeta), e);
    let titulo = en(d.titulo);
    let tam_titulo = dialogo::LETRA_TITULO * e;
    let (_, alto_titulo) = g.medir_texto(&t.titulo, tam_titulo);
    g.texto_con_letra(
        &t.titulo,
        titulo.x,
        titulo.y + (titulo.alto - alto_titulo) / 2.0,
        tam_titulo,
        titulo.ancho,
        &pieza::negrita(),
        color(pal.texto, 1.0),
    );

    // Las muestras, recortadas a su ventana y corridas lo desplazado.
    let papel = sel.papel.color.unwrap_or(color_rgb(0xFFFFFF));
    let noche = es_de_noche(papel);
    let papel_muestra = if noche { 0x1E2024 } else { 0xFFFFFF };
    let rejilla = en(d.rejilla);
    let corre = |c: Caja| en(c).mover(0.0, d.rejilla.y - sel.corrido);
    g.con_recorte(rect(rejilla), |g| {
        let tam = dialogo::LETRA_NOTA * e;
        for ((_, c), nombre) in d.grupos.iter().zip(&t.grupos) {
            let c = corre(*c);
            if c.abajo() < rejilla.y || c.y > rejilla.abajo() {
                continue;
            }
            g.texto_con_letra(
                nombre,
                c.x,
                c.y + 6.0 * e,
                tam,
                c.ancho,
                &pieza::negrita(),
                color(pal.acento, 1.0),
            );
        }
        for (tipo, hoja, rotulo) in &d.muestras {
            let (hoja, rotulo) = (corre(*hoja), corre(*rotulo));
            if rotulo.abajo() < rejilla.y || hoja.y > rejilla.abajo() {
                continue;
            }
            let puesto = sel.papel.tipo == *tipo;
            let encima = sobre == Some(Zona::Pauta(*tipo));
            let radio = 4.0 * e;
            if puesto {
                g.rellenar_redondeado(
                    rect(hoja.crecer(3.0 * e)),
                    radio + 3.0 * e,
                    color(pal.acento, 1.0),
                );
            } else {
                g.rellenar_redondeado(
                    rect(hoja.crecer(1.0 * e)),
                    radio + e,
                    color(if encima { pal.texto } else { pal.campo_borde }, 1.0),
                );
            }
            g.rellenar_redondeado(rect(hoja), radio, color(papel_muestra, 1.0));
            let rayas = pautas_de_hoja::pauta_completa(*tipo, (0.0, 0.0, 60.0, 80.0), 1.0);
            pintar_rayas(g, &rayas, hoja, hoja.ancho / 60.0, noche, e);
            let i = TipoPauta::TODAS.iter().position(|x| x == tipo).unwrap_or(0);
            let nombre = t.pautas.get(i).map_or("", String::as_str);
            let (w, _) = g.medir_texto_ajustado(nombre, 11.0 * e, rotulo.ancho);
            g.texto_ajustado(
                nombre,
                rotulo.x + (rotulo.ancho - w).max(0.0) / 2.0,
                rotulo.y + 3.0 * e,
                11.0 * e,
                rotulo.ancho,
                color(if puesto { pal.acento } else { pal.texto }, 1.0),
            );
        }
    });
    // La barrita de desplazamiento, si no cabe todo.
    let maximo = Selector::corrido_maximo(d);
    if maximo > 0.0 {
        let alto = rejilla.alto * rejilla.alto / d.contenido;
        let y = rejilla.y + (rejilla.alto - alto) * sel.corrido / maximo;
        let barra = Caja::nueva(rejilla.derecha() + 6.0 * e, y, 4.0 * e, alto);
        g.rellenar_redondeado(rect(barra), 2.0 * e, color(pal.tenue, 0.5));
    }

    // La columna de la derecha.
    let rotulo = |c: Caja, texto: &str| {
        let c = en(c);
        g.texto_con_letra(
            texto,
            c.x,
            c.y,
            dialogo::LETRA_NOTA * e,
            c.ancho,
            &pieza::negrita(),
            color(pal.acento, 1.0),
        );
    };
    rotulo(d.rotulo_tamano, &t.tamano);
    rotulo(d.rotulo_color, &t.color);
    for (z, c) in &d.fijas {
        let c = en(*c);
        let encima = sobre == Some(*z);
        let puesto = sel.esta_puesto(*z);
        match *z {
            Zona::Tamano(tm) => chip(g, pal, c, t.tamano(tm), puesto, encima, e),
            Zona::Orientacion(tumbada) => {
                let texto = if tumbada { &t.horizontal } else { &t.vertical };
                chip(g, pal, c, texto, puesto, encima, e);
            }
            Zona::Color(i) => {
                let r = ui::CIRCULO * e / 2.0;
                let centro = (c.x + c.ancho / 2.0, c.y + r);
                let borde = if puesto { pal.acento } else { pal.campo_borde };
                g.circulo(centro, r, color(borde, 1.0));
                let dentro = r - if puesto { 3.0 } else { 1.0 } * e;
                g.circulo(centro, dentro, color(COLORES_DEL_PAPEL[i].1, 1.0));
                let nombre = t.colores.get(i).map_or("", String::as_str);
                let tam = 11.0 * e;
                let (w, _) = g.medir_texto(nombre, tam);
                g.texto(
                    nombre,
                    c.x + (c.ancho - w) / 2.0,
                    c.y + 2.0 * r + 3.0 * e,
                    tam,
                    color(if encima { pal.texto } else { pal.tenue }, 1.0),
                );
            }
            Zona::Alcance(solo) if sel.con_alcance => {
                // Un boton de radio y su texto.
                let r = 8.0 * e;
                let centro = (c.x + r + 2.0 * e, c.y + c.alto / 2.0);
                g.anillo(
                    centro,
                    r,
                    2.0 * e,
                    color(if puesto { pal.acento } else { pal.tenue }, 1.0),
                );
                if puesto {
                    g.circulo(centro, r / 2.0, color(pal.acento, 1.0));
                }
                let texto = if solo { &t.solo_esta } else { &t.todas };
                let tam = dialogo::LETRA_CUERPO * e;
                let (_, h) = g.medir_texto(texto, tam);
                g.texto(
                    texto,
                    centro.0 + r + 8.0 * e,
                    c.y + (c.alto - h) / 2.0,
                    tam,
                    color(pal.texto, 1.0),
                );
            }
            Zona::Alcance(_) => {}
            Zona::Cancelar | Zona::Aceptar => {
                let primario = *z == Zona::Aceptar;
                let estado = if encima {
                    Estado::Encima
                } else {
                    Estado::Normal
                };
                let texto = if primario { &t.aceptar } else { &t.cancelar };
                pieza::boton(g, pal, c, texto, primario, estado, false, e, None);
            }
            Zona::Pauta(_) => {}
        }
    }

    // La hoja tal como va a salir: su tamano, de pie o tumbada, su color y
    // su pauta entera, a escala.
    let vista = en(d.vista_previa);
    if vista.alto > 20.0 * e {
        let p = sel.papel;
        let tumbada = p.horizontal;
        let (w_mm, h_mm) =
            pautas_de_hoja::milimetros_del_papel(Some(p.tamano)).unwrap_or((210.0, 297.0));
        let (w_mm, h_mm) = if tumbada { (h_mm, w_mm) } else { (w_mm, h_mm) };
        let proporcion = proporcion_de_la_hoja(p.tamano, tumbada);
        let (mut ancho, mut alto) = (vista.ancho, vista.ancho * proporcion);
        if alto > vista.alto {
            alto = vista.alto;
            ancho = alto / proporcion;
        }
        let hoja = Caja::nueva(
            vista.x + (vista.ancho - ancho) / 2.0,
            vista.y + (vista.alto - alto) / 2.0,
            ancho,
            alto,
        );
        g.rellenar_redondeado(rect(hoja.crecer(e)), 3.0 * e, color(pal.campo_borde, 1.0));
        g.rellenar_redondeado(
            rect(hoja),
            2.0 * e,
            pindesk_render::Color {
                r: papel.r,
                g: papel.g,
                b: papel.b,
                a: 1.0,
            },
        );
        let rayas = pautas_de_hoja::pauta_completa(p.tipo, (0.0, 0.0, w_mm, h_mm), 1.0);
        pintar_rayas(g, &rayas, hoja, hoja.ancho / w_mm as f32, noche, e * 0.8);
    }
}
