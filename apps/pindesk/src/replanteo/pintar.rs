//! **Lo que se ve de la ventana de replanteo**, pintado con Direct2D: el
//! plano a escala (malla, escala, norte, puntos, uniones y lineas), la
//! ficha del punto elegido, la lista, y encima el menu del ⋮, la ventanita
//! de elegir y el formulario de «Añadir punto». Las acciones van en la barra
//! del pin, junto al nombre (como la pastilla de Android). Cada cosa que se
//! puede pulsar deja su caja en `Ventana::zonas`, que es lo que mira el
//! raton.

use pindesk_render::letras::{Letra, SIN_PARTIR};
use pindesk_render::{Color, Pintor, RectF};
use pindesk_replanteo::cuentas;
use pindesk_replanteo::estado::{Filtro, Rotulo, Vista};
use pindesk_replanteo::etiquetas;
use pindesk_replanteo::filtro::ATENUADO;
use pindesk_replanteo::levantamiento::{self as lev, Trazada};
use pindesk_replanteo::papel::{self, Papel};
use pindesk_replanteo::puntos::Punto;
use pindesk_replanteo::reglas::Simbolo;
use pindesk_ui::dialogo::{Caja, Estado as EstadoBoton, Paleta};

use super::visor::{
    ATRAS, BLANCO, CODIGOS, CODIGOS_NOCHE, ESTACION, LEVANTAMIENTO, LEVANTAMIENTO_NOCHE, VERDE,
    VERDE_NOCHE,
};
use super::{EnFicha, EnForm, EnLinea, QueSeElige, Ventana, Zona, filtradas};
use crate::dialogo_pintado::{self as pieza, color, rect};
use pindesk_replanteo::formulario::Campo as CampoForm;

/// Las medidas, logicas (por la escala). Sin cabecera ni barra propias: el
/// nombre, las acciones, cerrar y pantalla completa van en la barra de fuera
/// de todos los visores (`lector_pin`).
const PIE: f32 = 26.0;
const PANEL: f32 = 380.0;
const FILA: f32 = 50.0;
const FILA_LINEA: f32 = 40.0;
const MONO: &str = "Consolas";

fn c(rgb: u32) -> Color {
    color(rgb, 1.0)
}

fn mono() -> Letra<'static> {
    Letra::de(MONO)
}

pub(super) fn escala_de(st: &Ventana) -> f32 {
    st.escala
}

/// Un sitio de la ventana en el plano (lo que espera `Encuadre`).
pub(super) fn en_el_plano(st: &Ventana, p: (f32, f32)) -> (f32, f32) {
    (p.0 - st.plano.x, p.1 - st.plano.y)
}

/// Lleva la lista para que la fila `i` se vea.
pub(super) fn traer_a_la_vista(st: &mut Ventana, i: usize) {
    let e = st.escala;
    let y = i as f32 * FILA * e;
    let alto = st.lista.alto;
    if y < st.desplazado {
        st.desplazado = y;
    } else if y + FILA * e > st.desplazado + alto {
        st.desplazado = y + FILA * e - alto;
    }
}

fn estado_de(st: &Ventana, z: Zona) -> EstadoBoton {
    EstadoBoton::de(false, st.pulsado == Some(z), st.encima == Some(z))
}

pub(super) fn recortar(g: &Pintor, t: &str, tam: f32, ancho: f32) -> String {
    if g.medir_texto(t, tam).0 <= ancho {
        return t.to_string();
    }
    let v: Vec<char> = t.chars().collect();
    let (mut lo, mut hi) = (0usize, v.len());
    while lo < hi {
        let m = (lo + hi).div_ceil(2);
        let s: String = v[..m].iter().collect::<String>() + "…";
        if g.medir_texto(&s, tam).0 <= ancho {
            lo = m;
        } else {
            hi = m - 1;
        }
    }
    v[..lo].iter().collect::<String>() + "…"
}

/// **Todo**, en el estado de ahora. `tam`: la ventana en pixeles.
pub(super) fn todo(g: &Pintor, st: &mut Ventana, tam: (f32, f32), e: f32) {
    st.zonas.clear();
    st.escala = e;
    let pal = st.paleta;
    g.limpiar(c(pal.tarjeta));
    let (w, h) = tam;
    let arriba = 0.0;
    let panel = (PANEL * e).min(w * 0.45);
    let izquierda = Caja::nueva(
        0.0,
        arriba,
        (w - panel).max(1.0),
        (h - arriba - PIE * e).max(1.0),
    );
    // Con un perfil abierto: el plano arriba (para ver donde esta lo tocado)
    // y el perfil debajo.
    if st.e.perfil.is_some() {
        let alto_plano = (izquierda.alto * 0.42).max(120.0 * e).min(izquierda.alto);
        st.plano = Caja::nueva(izquierda.x, izquierda.y, izquierda.ancho, alto_plano);
        st.perfil_caja = Caja::nueva(
            izquierda.x,
            izquierda.y + alto_plano,
            izquierda.ancho,
            (izquierda.alto - alto_plano).max(1.0),
        );
    } else {
        st.plano = izquierda;
        st.perfil_caja = Caja::nueva(0.0, 0.0, 0.0, 0.0);
    }
    // El encuadre del plano, con todos a la vista la primera vez.
    let en = &mut st.e.encuadre;
    if en.ancho != st.plano.ancho || en.alto != st.plano.alto {
        en.ancho = st.plano.ancho;
        en.alto = st.plano.alto;
    }
    if !st.e.encuadre.listo {
        st.e.encuadrar(80.0 * e);
    }
    match st.e.vista {
        Vista::Plano => plano(g, st, &pal, e),
        Vista::TresD => super::visor::tres_d(g, st, &pal, e),
        Vista::Perfil => {
            let arriba = st.plano.y + 50.0 * e;
            super::visor::corte(g, st, &pal, e, arriba)
        }
    }
    st.zonas.push((Zona::Plano, st.plano));
    // Encima del plano: las fichas, la leyenda, el pie del satelite y lo
    // medido; sus cajas, para que las etiquetas no las pisen.
    let abajo = super::visor::fichas(g, st, &pal, e);
    let mut encima = vec![abajo];
    encima.extend(super::visor::leyenda(g, st, &pal, e, abajo[1]));
    encima.extend(super::visor::satelite_pie(g, st, &pal, e));
    st.cajas_encima = encima;
    super::visor::tarjeta_de_medidas(g, st, &pal, e, abajo[1]);
    // Las barras de encima del plano, despues de su zona (se pulsan antes).
    if st.e.trazando.is_some() {
        barra_de_linea(g, st, &pal, e);
    } else if st.e.eligiendo.is_some() {
        super::perfil::barra_de_elegir(g, st, &pal, e);
    }
    if st.e.perfil.is_some() {
        super::perfil::panel(g, st, &pal, e);
    }
    lado(
        g,
        st,
        &pal,
        Caja::nueva(w - panel, arriba, panel, h - arriba - PIE * e),
        e,
    );
    pie(g, st, &pal, w, h, e);
    if st.menu.is_some() {
        menu(g, st, &pal, w, h, e);
    }
    if st.eleccion.is_some() {
        eleccion(g, st, &pal, w, h, e);
    }
    if st.form.is_some() {
        formulario(g, st, &pal, w, h, e);
    }
}

// ------------------------------------------------------------ el pie

fn pie(g: &Pintor, st: &mut Ventana, pal: &Paleta, w: f32, h: f32, e: f32) {
    let y = h - PIE * e;
    g.rellenar(
        RectF {
            x: 0.0,
            y,
            ancho: w,
            alto: e.max(1.0),
        },
        c(pal.filete),
    );
    let (t, tinta) = match &st.aviso {
        Some(a) => (a.texto.clone(), c(pal.texto)),
        None if st.e.trazando_seccion => (st.t.t("puntos-trazar-ayuda"), c(pal.tenue)),
        None if st.e.etiquetas_ocultas > 0 && st.e.vista == Vista::Plano => (
            st.con(
                "puntos-etiquetas-ocultas",
                &[("n", st.e.etiquetas_ocultas.to_string())],
            ),
            c(pal.tenue),
        ),
        None if st.e.perfil.is_some() || st.e.linea_elegida.is_some() => {
            (st.t.t("perfil-pista"), c(pal.tenue))
        }
        None => (st.t.t("replanteo-pista"), c(pal.tenue)),
    };
    // A la derecha, lo que antes decia la cabecera: hechos de cuantos, el
    // formato, lo omitido, los repetidos y el sistema.
    let sub = resumen(st);
    let sw = g.medir_texto(&sub, 12.0 * e).0.min(w * 0.5);
    let sub = recortar(g, &sub, 12.0 * e, sw);
    g.texto(&sub, w - sw - 12.0 * e, y + 6.0 * e, 12.0 * e, c(pal.tenue));
    g.texto(
        &recortar(g, &t, 12.0 * e, (w - sw - 36.0 * e).max(40.0 * e)),
        12.0 * e,
        y + 6.0 * e,
        12.0 * e,
        tinta,
    );
}

/// El resumen del archivo: hechos de cuantos, el formato, lo omitido, los
/// repetidos y el sistema.
fn resumen(st: &Ventana) -> String {
    let mut sub = st.con(
        "replanteo-contador",
        &[
            ("hechos", st.e.hechos().to_string()),
            ("total", st.e.total().to_string()),
        ],
    );
    sub.push_str(" · ");
    sub.push_str(&st.e.leido.formato.nombre());
    if !st.e.leido.omitidas.is_empty() {
        sub.push_str(" · ");
        sub.push_str(&st.con(
            "replanteo-omitidas",
            &[("n", st.e.leido.omitidas.len().to_string())],
        ));
    }
    let repetidos = st.e.repetidos();
    if repetidos > 0 {
        sub.push_str(" · ");
        sub.push_str(&st.con("puntos-formato-repetidos", &[("n", repetidos.to_string())]));
    }
    if let Some(s) = st.e.sistema() {
        sub.push_str(" · ");
        sub.push_str(&s.nombre(&st.t.t("civil-zona")));
    }
    sub
}

// ------------------------------------------------------------ el plano

fn color_de_codigo(pal: &Paleta, desc: &str) -> u32 {
    let i = papel::color(desc, CODIGOS.len() as i32) as usize;
    if pal.noche {
        CODIGOS_NOCHE[i]
    } else {
        CODIGOS[i]
    }
}

fn plano(g: &Pintor, st: &mut Ventana, pal: &Paleta, e: f32) {
    let p0 = st.plano;
    let fondo = pindesk_ui::aurora::mezclar(pal.texto, 0.035, pal.tarjeta);
    g.rellenar(rect(p0), c(fondo));
    g.empujar_recorte(rect(p0));
    // El fondo de satelite, debajo de todo (Android 0.256+).
    super::visor::satelite_debajo(g, st, p0);
    let en = st.e.encuadre;
    let a = |x: f64, y: f64| {
        let (px, py) = en.a_pantalla(x, y);
        (px + p0.x, py + p0.y)
    };
    let tenue = c(pal.tenue);
    let tinta = c(pal.texto);
    let halo = c(fondo);
    let verde = c(if pal.noche { VERDE_NOCHE } else { VERDE });
    let lev_c = if pal.noche {
        LEVANTAMIENTO_NOCHE
    } else {
        LEVANTAMIENTO
    };
    // La malla.
    if let Some(m) = st.e.malla {
        let paso = if m > 0.0 {
            m
        } else {
            cuentas::paso_de_malla(f64::from(90.0 * e) / en.escala)
        };
        if paso * en.escala >= f64::from(8.0 * e) {
            let (e0, n1) = en.a_terreno(0.0, 0.0);
            let (e1, n0) = en.a_terreno(p0.ancho, p0.alto);
            let linea = color(pal.texto, 0.10);
            let letra = 10.0 * e;
            let decimales = if paso < 1.0 { 1 } else { 0 };
            let mut x = (e0 / paso).floor() * paso;
            let mut n = 0;
            while x <= e1 && n < 400 {
                let (px, _) = a(x, 0.0);
                g.linea((px, p0.y), (px, p0.abajo()), e.max(1.0), linea);
                g.texto(
                    &cuentas::metros(x, decimales),
                    px + 3.0 * e,
                    p0.y + 3.0 * e,
                    letra,
                    tenue,
                );
                x += paso;
                n += 1;
            }
            let mut y = (n0 / paso).floor() * paso;
            n = 0;
            while y <= n1 && n < 400 {
                let (_, py) = a(0.0, y);
                g.linea((p0.x, py), (p0.derecha(), py), e.max(1.0), linea);
                g.texto(
                    &cuentas::metros(y, decimales),
                    p0.x + 3.0 * e,
                    py + 2.0 * e,
                    letra,
                    tenue,
                );
                y += paso;
                n += 1;
            }
        }
    }
    let est = st.e.estacion().cloned();
    let atras = st.e.atras().cloned();
    let elegido = st.e.punto_elegido().cloned();
    // Lo unido (archivo o toques), con la distancia de cada tramo.
    let unidos = st.e.unidos();
    if unidos.len() > 1 {
        let v: Vec<(f32, f32)> = unidos.iter().map(|p| a(p.este, p.norte)).collect();
        g.polilinea(&v, 1.6 * e, color(pal.acento, 0.8));
        if unidos.len() < 200 {
            for w2 in unidos.windows(2) {
                let d = cuentas::distancia(&w2[0], &w2[1]);
                let (x1, y1) = a(w2[0].este, w2[0].norte);
                let (x2, y2) = a(w2[1].este, w2[1].norte);
                if (x2 - x1).hypot(y2 - y1) > 70.0 * e {
                    // Con la pendiente del tramo, si tiene (Android 0.239).
                    let pendiente = pindesk_replanteo::perfil::de(&w2[..2], false)
                        .tramos
                        .first()
                        .and_then(|t| pindesk_replanteo::perfil::texto_del_tramo(t, 2));
                    let t = match pendiente {
                        Some(pd) => format!("{} m · {pd}", cuentas::metros(d, 2)),
                        None => format!("{} m", cuentas::metros(d, 2)),
                    };
                    g.texto_con_halo(
                        &t,
                        (x1 + x2) / 2.0,
                        (y1 + y2) / 2.0,
                        10.5 * e,
                        &Letra::de(pieza::FAMILIA),
                        c(pal.acento),
                        halo,
                        3.0 * e,
                    );
                }
            }
        }
    }
    // Las lineas del levantamiento, con su largo (y el area de las cerradas).
    let en_curso = st.e.trazando.clone();
    // Lo que el filtro por categoria deja fuera, primero, fino y gris, sin
    // rotulo; lo de dentro, encima (Android 0.260).
    let apagado = color(pal.texto, ATENUADO);
    let lineas = st.e.lineas();
    let (fuera_l, dentro_l): (Vec<&Trazada>, Vec<&Trazada>) =
        lineas.iter().partition(|l| !st.e.se_ve_linea(l));
    for l in fuera_l.into_iter().chain(dentro_l) {
        if l.puntos.is_empty() {
            continue;
        }
        if !st.e.se_ve_linea(l) {
            let mut v: Vec<(f32, f32)> = l.puntos.iter().map(|p| a(p.este, p.norte)).collect();
            if l.cerrada && v.len() > 2 {
                v.push(v[0]);
            }
            g.polilinea(&v, 1.1 * e, apagado);
            continue;
        }
        let mut v: Vec<(f32, f32)> = l.puntos.iter().map(|p| a(p.este, p.norte)).collect();
        if l.cerrada && v.len() > 2 {
            v.push(v[0]);
        }
        let es_la = en_curso.as_deref() == Some(l.id.as_str())
            || st.e.linea_elegida.as_deref() == Some(l.id.as_str());
        let col = if l.codigo.is_some() {
            color(lev_c, 0.6)
        } else {
            c(lev_c)
        };
        g.polilinea(&v, if es_la { 3.0 } else { 2.0 } * e, col);
        if l.puntos.len() > 1 {
            let (ce, cn) = lev::centro(&l.puntos);
            let (x, y) = a(ce, cn);
            g.texto_con_halo(
                &texto_de_linea(st, l),
                x,
                y,
                10.5 * e,
                &Letra::de(pieza::FAMILIA),
                c(lev_c),
                halo,
                3.0 * e,
            );
        }
    }
    // El perfil abierto y los puntos que se eligen para uno.
    super::perfil::en_el_plano(g, st, pal, e);
    // De la estacion al elegido, a rayas.
    if let (Some(s), Some(p)) = (&est, &elegido)
        && s != p
    {
        g.polilinea_discontinua(
            &[a(s.este, s.norte), a(p.este, p.norte)],
            1.4 * e,
            c(ESTACION),
        );
    }
    // Lo medido y la seccion (Android 0.256).
    super::visor::medidas_en_el_plano(g, st, pal, &a, e);
    let raton_t = en.a_terreno(st.raton.0 - p0.x, st.raton.1 - p0.y);
    super::visor::seccion_en_el_plano(g, st, pal, &a, raton_t, e);
    // Los puntos, con el simbolo y el color de sus reglas (Android 0.256).
    // Los puntos sin copiarlos (cada fotograma se copiaban todos), con su
    // estilo recordado y los triangulos y rombos juntos por color.
    let puntos = st.e.puntos();
    let mut lote = super::visor::Lote::default();
    let r = 4.5 * e;
    let fuera = p0.crecer(20.0 * e);
    let mut candidatas = Vec::new();
    let mut de_quien = Vec::new();
    let visibles = puntos
        .iter()
        .filter(|p| fuera.contiene(a(p.este, p.norte)))
        .count();
    // Medir cada etiqueta cuesta: con muchisimos a la vista, solo el nombre
    // del elegido (acercando salen).
    let medir = visibles <= 3000 && st.e.rotulo != Rotulo::Ninguna;
    let tam_et = 11.0 * e;
    // Lo que el filtro deja fuera: atenuado, gris, debajo y sin etiqueta.
    let halo_apagado = color(fondo, ATENUADO);
    if st.e.filtro_activo() {
        for p in puntos.iter().filter(|p| !st.e.se_ve(p)) {
            let (x, y) = a(p.este, p.norte);
            if fuera.contiene((x, y)) {
                let estilo = st.e.estilo(p);
                super::visor::simbolo(
                    g,
                    &mut lote,
                    estilo.simbolo,
                    (x, y),
                    r,
                    apagado,
                    halo_apagado,
                    None,
                    e,
                );
            }
        }
        lote.pintar(g);
    }
    for p in puntos.iter().filter(|p| st.e.se_ve(p)) {
        let (x, y) = a(p.este, p.norte);
        if !fuera.contiene((x, y)) {
            continue;
        }
        let es_est = est.as_ref() == Some(p);
        let es_atras = atras.as_ref() == Some(p);
        let hecho = st.e.avance.hecho(&p.nombre);
        let estilo = st.e.estilo(p);
        if es_est && estilo.simbolo == Simbolo::Triangulo || es_est && estilo.tipo.is_none() {
            let s = 8.0 * e;
            g.poligono(
                &[
                    (x, y - s),
                    (x + s * 0.87, y + s * 0.5),
                    (x - s * 0.87, y + s * 0.5),
                ],
                c(ESTACION),
            );
        } else if es_atras && estilo.tipo.is_none() {
            let s = 7.0 * e;
            g.poligono(&[(x, y - s), (x + s, y), (x, y + s), (x - s, y)], c(ATRAS));
        } else if p.tomado {
            let s = 4.0 * e;
            g.rellenar(
                RectF {
                    x: x - s,
                    y: y - s,
                    ancho: 2.0 * s,
                    alto: 2.0 * s,
                },
                c(lev_c),
            );
        } else if hecho {
            g.circulo((x, y), r, verde);
            g.linea(
                (x - r * 0.5, y),
                (x - r * 0.1, y + r * 0.45),
                1.4 * e,
                c(BLANCO),
            );
            g.linea(
                (x - r * 0.1, y + r * 0.45),
                (x + r * 0.55, y - r * 0.45),
                1.4 * e,
                c(BLANCO),
            );
        } else {
            let col = c(super::visor::color_de(st, pal, p, &estilo));
            super::visor::simbolo(
                g,
                &mut lote,
                estilo.simbolo,
                (x, y),
                r,
                col,
                c(fondo),
                estilo.letra(),
                e,
            );
        }
        // La etiqueta: el nombre y, si se pide, el codigo y la cota.
        let es_el = elegido.as_ref() == Some(p);
        if st.e.rotulo == Rotulo::Ninguna && !es_el {
            continue;
        }
        let mut t = p.nombre.clone();
        if matches!(st.e.rotulo, Rotulo::Codigo | Rotulo::Todo) && !p.descripcion.is_empty() {
            t.push_str(" · ");
            t.push_str(&p.descripcion);
        }
        if st.e.rotulo == Rotulo::Todo
            && let Some(z) = &p.texto_cota
        {
            t.push_str(" · ");
            t.push_str(z);
        }
        let (w, h) = if medir || es_el {
            let m = g.medir_texto(&t, tam_et);
            (m.0, m.1)
        } else {
            (0.0, 0.0)
        };
        candidatas.push(etiquetas::Candidata {
            x,
            y,
            ancho: w,
            alto: h,
            prioridad: if es_el {
                3
            } else if es_est || es_atras {
                2
            } else {
                0
            },
        });
        de_quien.push((t, p.tomado));
    }
    lote.pintar(g);
    // Donde no puede ir ninguna: el norte, la escala y lo de encima del
    // plano; y las rayas del dibujo, que se prefiere no cruzar.
    let mut obstaculos = st.cajas_encima.clone();
    obstaculos.push([
        p0.derecha() - 40.0 * e,
        p0.y + 10.0 * e,
        p0.derecha(),
        p0.y + 50.0 * e,
    ]);
    obstaculos.push([p0.x, p0.abajo() - 44.0 * e, p0.x + 180.0 * e, p0.abajo()]);
    let mut rayas = Vec::new();
    for l in st.e.lineas().iter().filter(|l| st.e.se_ve_linea(l)) {
        for w in l.puntos.windows(2) {
            let (x0, y0) = a(w[0].este, w[0].norte);
            let (x1, y1) = a(w[1].este, w[1].norte);
            if rayas.len() < 20_000 {
                rayas.push([x0, y0, x1, y1]);
            }
        }
    }
    let puestas = etiquetas::colocar(&candidatas, r + 2.0 * e, 3.0 * e, &obstaculos, &rayas);
    let mut ocultas = 0;
    for ((pu, cand), (t, tomado)) in puestas.iter().zip(&candidatas).zip(&de_quien) {
        let Some(pu) = pu else {
            if cand.ancho > 0.0 || !medir {
                ocultas += 1;
            }
            continue;
        };
        let col = if *tomado { c(lev_c) } else { tinta };
        g.texto_con_halo(
            t,
            pu.izquierda,
            pu.arriba,
            tam_et,
            &Letra::de(pieza::FAMILIA),
            col,
            halo,
            3.0 * e,
        );
    }
    st.e.etiquetas_ocultas = ocultas;
    if let Some(p) = &elegido {
        let (x, y) = a(p.este, p.norte);
        g.anillo((x, y), 11.0 * e, 2.5 * e, c(pal.foco));
    }
    // La escala abajo a la izquierda y el norte arriba a la derecha.
    let objetivo = f64::from(120.0 * e) / en.escala;
    let paso = cuentas::paso_de_malla(objetivo);
    let largo = (paso * en.escala) as f32;
    let (bx, by) = (p0.x + 16.0 * e, p0.abajo() - 18.0 * e);
    if largo.is_finite() && largo > 1.0 && largo < p0.ancho {
        g.rellenar(
            RectF {
                x: bx - 4.0 * e,
                y: by - 18.0 * e,
                ancho: largo + 8.0 * e,
                alto: 26.0 * e,
            },
            color(fondo, 0.8),
        );
        g.linea((bx, by), (bx + largo, by), 2.0 * e, tinta);
        g.linea((bx, by - 5.0 * e), (bx, by + 1.0 * e), 2.0 * e, tinta);
        g.linea(
            (bx + largo, by - 5.0 * e),
            (bx + largo, by + 1.0 * e),
            2.0 * e,
            tinta,
        );
        g.texto(
            &cuentas::texto_de_paso(paso),
            bx,
            by - 17.0 * e,
            11.0 * e,
            tinta,
        );
    }
    let (nx, ny) = (p0.derecha() - 26.0 * e, p0.y + 16.0 * e);
    g.poligono(
        &[
            (nx, ny),
            (nx + 7.0 * e, ny + 20.0 * e),
            (nx, ny + 15.0 * e),
            (nx - 7.0 * e, ny + 20.0 * e),
        ],
        tinta,
    );
    g.texto("N", nx - 4.0 * e, ny + 21.0 * e, 11.0 * e, tinta);
    // Un levantamiento nuevo, aun sin puntos: lo que hay que hacer.
    if st.e.puntos().is_empty() {
        let t = st.t.t("levantamiento-vacio");
        let ancho = (p0.ancho - 80.0 * e).max(100.0);
        let (tw, th) = g.medir_texto_ajustado(&t, 16.0 * e, ancho);
        g.texto_ajustado(
            &t,
            p0.x + (p0.ancho - tw) / 2.0,
            p0.y + (p0.alto - th) / 2.0,
            16.0 * e,
            ancho,
            tenue,
        );
    }
    g.soltar_recorte();
}

pub(super) fn texto_de_linea(st: &Ventana, l: &Trazada) -> String {
    let largo = cuentas::metros(l.largo(), 2);
    if l.cerrada {
        st.con(
            "levantamiento-largo-area",
            &[("largo", largo), ("area", cuentas::metros(l.area(), 2))],
        )
    } else {
        st.con("levantamiento-largo", &[("largo", largo)])
    }
}

fn barra_de_linea(g: &Pintor, st: &mut Ventana, pal: &Paleta, e: f32) {
    let p0 = st.plano;
    let ps: Vec<Punto> =
        st.e.linea_en_curso()
            .map(|l| l.puntos.clone())
            .unwrap_or_default()
            .iter()
            .filter_map(|n| st.e.punto(n).cloned())
            .collect();
    let t = if ps.is_empty() {
        st.t.t("levantamiento-toca-puntos")
    } else {
        st.con(
            "levantamiento-linea-en-curso",
            &[
                ("n", ps.len().to_string()),
                ("largo", cuentas::metros(lev::largo(&ps, false), 2)),
            ],
        )
    };
    // Arriba: abajo van las vistas y lo de cada vista.
    let ancho = (p0.ancho - 40.0 * e).min(620.0 * e);
    let caja = Caja::nueva(
        p0.x + (p0.ancho - ancho) / 2.0,
        p0.y + 12.0 * e,
        ancho,
        60.0 * e,
    );
    pieza::tarjeta(g, pal, caja, e);
    st.zonas.push((Zona::Nada, caja));
    g.texto_con_letra(
        &recortar(g, &t, 14.0 * e, ancho * 0.45),
        caja.x + 16.0 * e,
        caja.y + 20.0 * e,
        14.0 * e,
        SIN_PARTIR,
        &pieza::negrita(),
        c(pal.texto),
    );
    let mut x = caja.derecha() - 12.0 * e;
    for (l, clave, primario, vale) in [
        (EnLinea::Terminar, "levantamiento-terminar", true, true),
        (EnLinea::Cerrar, "levantamiento-cerrar", false, ps.len() > 2),
        (
            EnLinea::Deshacer,
            "levantamiento-deshacer",
            false,
            !ps.is_empty(),
        ),
    ] {
        let r = st.t.t(clave);
        let a = g.medir_texto(&r, pindesk_ui::dialogo::LETRA_BOTON * e).0 + 26.0 * e;
        x -= a;
        let b = Caja::nueva(x, caja.y + 14.0 * e, a, 32.0 * e);
        let z = Zona::Linea(l);
        let est = if vale {
            estado_de(st, z)
        } else {
            EstadoBoton::Apagado
        };
        pieza::boton(g, pal, b, &r, primario, est, false, e, None);
        if vale {
            st.zonas.push((z, b));
        }
        x -= 8.0 * e;
    }
}

// ------------------------------------------------------------ la ficha y la lista

fn lado(g: &Pintor, st: &mut Ventana, pal: &Paleta, caja: Caja, e: f32) {
    g.rellenar(
        RectF {
            x: caja.x,
            y: caja.y,
            ancho: e.max(1.0),
            alto: caja.alto,
        },
        c(pal.filete),
    );
    let x = caja.x + 14.0 * e;
    let ancho = caja.ancho - 28.0 * e;
    let mut y = caja.y + 12.0 * e;
    let linea = st.e.linea_elegida.clone().and_then(|id| st.e.linea(&id));
    if let Some(l) = linea.filter(|_| st.e.elegido.is_none()) {
        y = super::perfil::ficha_de_linea(g, st, pal, &l, x, y, ancho, e) + 10.0 * e;
        g.rellenar(
            RectF {
                x: caja.x,
                y,
                ancho: caja.ancho,
                alto: e.max(1.0),
            },
            c(pal.filete),
        );
        y += 10.0 * e;
    } else if let Some(p) = st.e.punto_elegido().cloned() {
        y = ficha(g, st, pal, &p, x, y, ancho, e) + 10.0 * e;
        g.rellenar(
            RectF {
                x: caja.x,
                y,
                ancho: caja.ancho,
                alto: e.max(1.0),
            },
            c(pal.filete),
        );
        y += 10.0 * e;
    }
    // Los filtros.
    let alto_chip = 30.0 * e;
    let n = Filtro::TODOS.len() as f32;
    let hueco = 6.0 * e;
    let aw = (ancho - hueco * (n - 1.0)) / n;
    for (i, f) in Filtro::TODOS.into_iter().enumerate() {
        let b = Caja::nueva(x + i as f32 * (aw + hueco), y, aw, alto_chip);
        let clave = match f {
            Filtro::Todos => "replanteo-todos",
            Filtro::Faltan => "replanteo-faltan",
            Filtro::Hechos => "replanteo-hechos",
            Filtro::Tomados => "levantamiento-tomados",
        };
        let t = st.con(clave, &[("n", st.e.cuantos(f).to_string())]);
        let activo = st.e.filtro == f;
        let fondo = if activo { pal.acento } else { pal.chip };
        g.rellenar_redondeado(rect(b), alto_chip / 2.0, c(fondo));
        if st.encima == Some(Zona::Filtro(f)) && !activo {
            g.rellenar_redondeado(rect(b), alto_chip / 2.0, color(pal.texto, 0.06));
        }
        let tinta = if activo { pal.sobre_acento } else { pal.texto };
        let t = recortar(g, &t, 12.0 * e, aw - 8.0 * e);
        pieza::centrado(g, &t, b, b.y + 7.0 * e, 12.0 * e, None, c(tinta));
        st.zonas.push((Zona::Filtro(f), b));
    }
    y += alto_chip + 8.0 * e;
    // El buscador.
    let buscar = Caja::nueva(x, y, ancho, 32.0 * e);
    let invitacion = st.t.t("replanteo-buscar");
    let texto = st.e.buscar.clone();
    campo(
        g,
        pal,
        buscar,
        &texto,
        &invitacion,
        st.buscando.as_ref(),
        false,
        e,
    );
    st.zonas.push((Zona::Buscar, buscar));
    y += 32.0 * e + 8.0 * e;
    // La lista (puntos y, debajo, las lineas).
    let lista = Caja::nueva(caja.x + e, y, caja.ancho - e, caja.abajo() - y);
    st.lista = lista;
    g.empujar_recorte(rect(lista));
    // Sin copiar los puntos ni las lineas en cada fotograma (con miles era
    // lo que mas pesaba del panel): se pintan solo las filas que se ven.
    let filas: Vec<&Punto> = st.e.de_la_lista();
    let lineas: &[Trazada] = if matches!(st.e.filtro, Filtro::Todos | Filtro::Tomados) {
        st.e.lineas()
    } else {
        &[]
    };
    let total = filas.len() as f32 * FILA * e
        + if lineas.is_empty() {
            0.0
        } else {
            30.0 * e + lineas.len() as f32 * FILA_LINEA * e
        };
    st.alto_lista = (total - lista.alto + 10.0 * e).max(0.0);
    st.desplazado = st.desplazado.clamp(0.0, st.alto_lista);
    let y0 = lista.y - st.desplazado;
    let primera = (st.desplazado / (FILA * e)).floor().max(0.0) as usize;
    let ultima = (((st.desplazado + lista.alto) / (FILA * e)).ceil() as usize + 1).min(filas.len());
    let verde = if pal.noche { VERDE_NOCHE } else { VERDE };
    let lev_c = if pal.noche {
        LEVANTAMIENTO_NOCHE
    } else {
        LEVANTAMIENTO
    };
    for (i, p) in filas.iter().enumerate().take(ultima).skip(primera) {
        let fila = Caja::nueva(lista.x, y0 + i as f32 * FILA * e, lista.ancho, FILA * e);
        let elegida = st.e.elegido.as_deref() == Some(p.nombre.as_str());
        if elegida {
            g.rellenar(rect(fila), color(pal.acento, 0.14));
        } else if matches!(st.encima, Some(Zona::Fila(k) | Zona::Circulo(k)) if k == i) {
            g.rellenar(rect(fila), color(pal.texto, 0.05));
        }
        st.zonas.push((Zona::Fila(i), fila));
        // El circulo de hecho (solo lo que se replantea).
        let cx = fila.x + 26.0 * e;
        let cy = fila.y + fila.alto / 2.0;
        if st.e.cuenta(p) {
            let hecho = st.e.avance.hecho(&p.nombre);
            let r = 11.0 * e;
            if hecho {
                g.circulo((cx, cy), r, c(verde));
                g.linea(
                    (cx - 5.0 * e, cy),
                    (cx - 1.0 * e, cy + 4.0 * e),
                    2.0 * e,
                    c(BLANCO),
                );
                g.linea(
                    (cx - 1.0 * e, cy + 4.0 * e),
                    (cx + 5.0 * e, cy - 4.0 * e),
                    2.0 * e,
                    c(BLANCO),
                );
            } else {
                g.anillo((cx, cy), r, 2.2 * e, c(pal.campo_borde));
            }
            st.zonas.push((
                Zona::Circulo(i),
                Caja::nueva(cx - 16.0 * e, cy - 16.0 * e, 32.0 * e, 32.0 * e),
            ));
        } else {
            let (col, papel_t) = match papel::de(p) {
                _ if p.tomado => (lev_c, "L"),
                Papel::Estacion => (ESTACION, "E"),
                Papel::Atras => (ATRAS, "A"),
                _ => (pal.tenue, "·"),
            };
            let col = if Some(*p) == st.e.estacion() {
                ESTACION
            } else if Some(*p) == st.e.atras() {
                ATRAS
            } else {
                col
            };
            g.circulo((cx, cy), 11.0 * e, color(col, 0.18));
            pieza::centrado(
                g,
                papel_t,
                Caja::nueva(cx - 11.0 * e, cy - 9.0 * e, 22.0 * e, 18.0 * e),
                cy - 8.0 * e,
                12.0 * e,
                Some(&pieza::negrita()),
                c(col),
            );
        }
        let xn = fila.x + 50.0 * e;
        let an = fila.derecha() - xn - 10.0 * e;
        let titulo = if p.descripcion.is_empty() {
            p.nombre.clone()
        } else {
            format!("{} · {}", p.nombre, p.descripcion)
        };
        // Lo que el filtro por categoria deja fuera, atenuado.
        let alfa = if st.e.se_ve(p) { 1.0 } else { 0.35 };
        g.texto_con_letra(
            &recortar(g, &titulo, 13.5 * e, an),
            xn,
            fila.y + 6.0 * e,
            13.5 * e,
            SIN_PARTIR,
            &pieza::negrita(),
            color(if p.tomado { lev_c } else { pal.texto }, alfa),
        );
        let mut coords = format!("N {}  E {}", p.texto_norte, p.texto_este);
        if let Some(z) = &p.texto_cota {
            coords.push_str(&format!("  Z {z}"));
        }
        g.texto_con_letra(
            &recortar(g, &coords, 12.0 * e, an),
            xn,
            fila.y + 27.0 * e,
            12.0 * e,
            SIN_PARTIR,
            &mono(),
            color(pal.tenue, alfa),
        );
    }
    if !lineas.is_empty() {
        let mut yl = y0 + filas.len() as f32 * FILA * e + 8.0 * e;
        g.texto_con_letra(
            &st.t.t("levantamiento-lineas"),
            lista.x + 14.0 * e,
            yl,
            13.0 * e,
            SIN_PARTIR,
            &pieza::negrita(),
            c(pal.tenue),
        );
        yl += 22.0 * e;
        for (i, l) in lineas.iter().enumerate() {
            let fila = Caja::nueva(lista.x, yl, lista.ancho, FILA_LINEA * e);
            yl += FILA_LINEA * e;
            if fila.abajo() < lista.y || fila.y > lista.abajo() {
                continue;
            }
            let nombre = match &l.codigo {
                Some(cod) => format!("{} · {cod}", st.t.t("levantamiento-por-codigo")),
                None => l
                    .puntos
                    .iter()
                    .map(|p| p.nombre.as_str())
                    .collect::<Vec<_>>()
                    .join(" – "),
            };
            g.circulo(
                (fila.x + 26.0 * e, fila.y + fila.alto / 2.0),
                5.0 * e,
                c(lev_c),
            );
            let xn = fila.x + 50.0 * e;
            let borrar = Caja::nueva(
                fila.derecha() - 40.0 * e,
                fila.y + 6.0 * e,
                28.0 * e,
                28.0 * e,
            );
            // El perfil de la linea, al lado de borrarla.
            let de_perfil = Caja::nueva(borrar.x - 32.0 * e, borrar.y, 28.0 * e, 28.0 * e);
            if st.encima == Some(Zona::PerfilLinea(i)) {
                g.rellenar_redondeado(rect(de_perfil), 14.0 * e, color(pal.texto, 0.08));
            }
            g.icono(
                &pindesk_render::icono::material::TERRAIN,
                rect(de_perfil.crecer(-5.0 * e)),
                c(pal.tenue),
            );
            st.zonas.push((Zona::PerfilLinea(i), de_perfil));
            let an = de_perfil.x - xn - 8.0 * e;
            g.texto(
                &recortar(g, &nombre, 12.5 * e, an),
                xn,
                fila.y + 3.0 * e,
                12.5 * e,
                c(pal.texto),
            );
            g.texto(
                &texto_de_linea(st, l),
                xn,
                fila.y + 21.0 * e,
                11.5 * e,
                c(pal.tenue),
            );
            if st.encima == Some(Zona::BorrarLinea(i)) {
                g.rellenar_redondeado(rect(borrar), 14.0 * e, color(pal.texto, 0.08));
            }
            g.icono(
                &pindesk_render::icono::material::DELETE,
                rect(borrar.crecer(-5.0 * e)),
                c(pal.tenue),
            );
            st.zonas.push((Zona::BorrarLinea(i), borrar));
        }
    }
    if filas.is_empty() && lineas.is_empty() && !st.e.puntos().is_empty() {
        g.texto(
            &st.t.t("replanteo-todos-hechos"),
            lista.x + 16.0 * e,
            lista.y + 16.0 * e,
            13.0 * e,
            c(pal.tenue),
        );
    }
    g.soltar_recorte();
}

/// La ficha del punto elegido. Devuelve hasta donde llega.
#[allow(clippy::too_many_arguments)] // el pintor, la ventana, el punto y su caja
fn ficha(
    g: &Pintor,
    st: &mut Ventana,
    pal: &Paleta,
    p: &Punto,
    x: f32,
    mut y: f32,
    ancho: f32,
    e: f32,
) -> f32 {
    let tinta = c(pal.texto);
    let tenue = c(pal.tenue);
    let lev_c = if pal.noche {
        LEVANTAMIENTO_NOCHE
    } else {
        LEVANTAMIENTO
    };
    g.texto_con_letra(
        &recortar(g, &p.nombre, 18.0 * e, ancho),
        x,
        y,
        18.0 * e,
        SIN_PARTIR,
        &pieza::negrita(),
        if p.tomado { c(lev_c) } else { tinta },
    );
    y += 26.0 * e;
    let mut sub = p.descripcion.clone();
    if p.tomado {
        if !sub.is_empty() {
            sub.push_str(" · ");
        }
        sub.push_str(&st.t.t("levantamiento-capa"));
    }
    if !sub.is_empty() {
        g.texto(&recortar(g, &sub, 12.5 * e, ancho), x, y, 12.5 * e, tenue);
        y += 20.0 * e;
    }
    // Las coordenadas enteras, como vienen.
    let mut filas = vec![("N", p.texto_norte.clone()), ("E", p.texto_este.clone())];
    if let Some(z) = &p.texto_cota {
        filas.push(("Z", z.clone()));
    }
    for (k, v) in filas {
        g.texto_con_letra(k, x, y, 15.0 * e, SIN_PARTIR, &pieza::negrita(), tenue);
        g.texto_con_letra(&v, x + 24.0 * e, y, 15.0 * e, SIN_PARTIR, &mono(), tinta);
        y += 21.0 * e;
    }
    // La latitud y la longitud WGS84 con el sistema del archivo, si son UTM
    // (Android 0.256+, con el satelite).
    if let Some(g84) = super::lat_lon(st, p) {
        let t = format!("{:.7}, {:.7}", g84[0], g84[1]);
        g.texto_con_letra(&t, x, y, 12.5 * e, SIN_PARTIR, &mono(), tenue);
        y += 19.0 * e;
    }
    y += 4.0 * e;
    // Desde la estacion.
    let dec = st.e.decimales();
    if let Some(est) = st.e.estacion().cloned()
        && est != *p
    {
        let atras = st.e.atras().cloned();
        let d = cuentas::desde_la_estacion(&est, atras.as_ref(), p);
        let mut titulo = st.con("replanteo-desde", &[("punto", est.nombre.clone())]);
        if let Some(a) = &atras {
            titulo.push_str(&format!(
                " · {} {} = 0°",
                st.t.t("replanteo-atras"),
                a.nombre
            ));
        }
        g.texto(
            &recortar(g, &titulo, 12.5 * e, ancho),
            x,
            y,
            12.5 * e,
            c(ESTACION),
        );
        y += 20.0 * e;
        let mut v = vec![(st.t.t("replanteo-azimut"), cuentas::dms(d.azimut, 0))];
        if let Some(a) = d.angulo {
            v.push((st.t.t("replanteo-angulo"), cuentas::dms(a, 0)));
        }
        v.push((
            st.t.t("replanteo-distancia"),
            format!("{} m", cuentas::metros(d.distancia, dec)),
        ));
        if let Some(z) = d.desnivel {
            v.push((
                st.t.t("replanteo-desnivel"),
                format!("{} m", cuentas::con_signo(z, dec)),
            ));
        }
        for (k, val) in v {
            g.texto(
                &recortar(g, &k, 12.5 * e, ancho * 0.5),
                x,
                y + 1.0 * e,
                12.5 * e,
                tenue,
            );
            let (vw, _) = g.medir_con_letra(&val, 14.0 * e, SIN_PARTIR, &mono());
            g.texto_con_letra(
                &val,
                x + ancho - vw,
                y,
                14.0 * e,
                SIN_PARTIR,
                &mono(),
                tinta,
            );
            y += 20.0 * e;
        }
        y += 4.0 * e;
    }
    // Lo que se separo lo tomado del diseño.
    let comparar: Option<(Punto, Punto)> = if p.tomado {
        st.e.tomado(&p.nombre)
            .and_then(|t| t.de.clone())
            .and_then(|d| st.e.diseno().iter().find(|x| x.nombre == d).cloned())
            .map(|d| (d, p.clone()))
    } else {
        st.e.replanteos_de(p)
            .last()
            .cloned()
            .map(|t| (p.clone(), t))
    };
    if let Some((d, t)) = comparar {
        let dif = lev::diferencia(&d, &t);
        let caja = Caja::nueva(x - 6.0 * e, y, ancho + 12.0 * e, 48.0 * e);
        g.rellenar_redondeado(rect(caja), 8.0 * e, color(lev_c, 0.14));
        let titulo = st.con(
            "levantamiento-tomado-de",
            &[("tomado", t.nombre.clone()), ("diseno", d.nombre.clone())],
        );
        g.texto(
            &recortar(g, &titulo, 11.5 * e, ancho),
            x,
            y + 4.0 * e,
            11.5 * e,
            c(lev_c),
        );
        let mut v = format!(
            "ΔN {}  ΔE {}",
            cuentas::con_signo(dif.d_norte, 3),
            cuentas::con_signo(dif.d_este, 3)
        );
        if let Some(z) = dif.d_cota {
            v.push_str(&format!("  ΔZ {}", cuentas::con_signo(z, 3)));
        }
        v.push_str(&format!("  Δ {}", cuentas::metros(dif.distancia, 3)));
        g.texto_con_letra(
            &recortar(g, &v, 13.0 * e, ancho),
            x,
            y + 23.0 * e,
            13.0 * e,
            SIN_PARTIR,
            &mono(),
            tinta,
        );
        y += 56.0 * e;
    }
    // Los botones.
    let alto = 32.0 * e;
    let mut bx = x;
    let mut botones: Vec<(EnFicha, String, bool)> = Vec::new();
    if st.e.cuenta(p) {
        let hecho = st.e.avance.hecho(&p.nombre);
        botones.push((
            EnFicha::Marcar,
            if hecho {
                format!("✓ {}", st.t.t("replanteo-estado-hecho"))
            } else {
                st.t.t("replanteo-marcar-hecho")
            },
            !hecho,
        ));
    }
    botones.push((EnFicha::Copiar, st.t.t("replanteo-copiar"), false));
    if super::lat_lon(st, p).is_some() {
        botones.push((EnFicha::Mapa, st.t.t("civil-abrir-mapa"), false));
    }
    if p.tomado {
        botones.push((EnFicha::Editar, st.t.t("levantamiento-editar-corto"), false));
        botones.push((EnFicha::Borrar, st.t.t("levantamiento-borrar"), false));
    }
    for (f, t, primario) in botones {
        let a = g.medir_texto(&t, pindesk_ui::dialogo::LETRA_BOTON * e).0 + 24.0 * e;
        if bx + a > x + ancho + 1.0 {
            bx = x;
            y += alto + 6.0 * e;
        }
        let b = Caja::nueva(bx, y, a, alto);
        pieza::boton(
            g,
            pal,
            b,
            &t,
            primario,
            estado_de(st, Zona::Ficha(f)),
            false,
            e,
            None,
        );
        st.zonas.push((Zona::Ficha(f), b));
        bx += a + 6.0 * e;
    }
    y + alto
}

/// Un campo de texto: su caja, lo escrito (o la invitacion) y, si tiene el
/// foco (`edicion`), lo elegido y la rayita.
#[allow(clippy::too_many_arguments)] // la caja, el texto, la invitacion, la edicion y el estado
fn campo(
    g: &Pintor,
    pal: &Paleta,
    caja: Caja,
    texto: &str,
    invitacion: &str,
    edicion: Option<&pindesk_replanteo::campo::Campo>,
    mal: bool,
    e: f32,
) {
    let radio = pindesk_ui::dialogo::RADIO_CONTROL * e;
    let borde = if mal {
        pal.error
    } else if edicion.is_some() {
        pal.foco
    } else {
        pal.campo_borde
    };
    pieza::con_filete(
        g,
        caja,
        radio,
        c(pal.campo),
        c(borde),
        if edicion.is_some() {
            2.0 * e
        } else {
            e.max(1.0)
        },
    );
    let tam = 13.5 * e;
    let x = caja.x + 10.0 * e;
    let y = caja.y + (caja.alto - tam * 1.3) / 2.0;
    let letra = mono();
    let actual = edicion
        .map(|c| c.texto())
        .unwrap_or_else(|| texto.to_string());
    g.empujar_recorte(rect(caja.crecer(-3.0 * e)));
    if let Some(ed) = edicion {
        let ancho_de = |n: usize| {
            let s: String = actual.chars().take(n).collect();
            g.medir_con_letra(&s, tam, SIN_PARTIR, &letra).0
        };
        let (a, b) = ed.eleccion();
        if a != b {
            g.rellenar(
                RectF {
                    x: x + ancho_de(a),
                    y,
                    ancho: ancho_de(b) - ancho_de(a),
                    alto: tam * 1.3,
                },
                c(pal.seleccion),
            );
        }
        let rx = x + ancho_de(ed.rayita);
        g.rellenar(
            RectF {
                x: rx,
                y,
                ancho: (1.5 * e).max(1.0),
                alto: tam * 1.3,
            },
            c(pal.texto),
        );
    }
    if actual.is_empty() {
        g.texto(invitacion, x, y, tam, c(pal.invitacion));
    } else {
        g.texto_con_letra(&actual, x, y, tam, SIN_PARTIR, &letra, c(pal.texto));
    }
    g.soltar_recorte();
}

// ------------------------------------------------------------ menus y ventanitas

fn velo(g: &Pintor, st: &mut Ventana, w: f32, h: f32, oscuro: bool) {
    let todo = Caja::nueva(0.0, 0.0, w, h);
    if oscuro {
        g.rellenar(rect(todo), color(0x000000, 0.28));
    }
    st.zonas.push((Zona::Fondo, todo));
}

fn menu(g: &Pintor, st: &mut Ventana, pal: &Paleta, w: f32, h: f32, e: f32) {
    velo(g, st, w, h, false);
    let Some(m) = st.menu.as_ref() else {
        return;
    };
    let tam = 13.5 * e;
    let ancho = m
        .opciones
        .iter()
        .map(|(t, _)| g.medir_texto(t, tam).0)
        .fold(160.0 * e, f32::max)
        + 32.0 * e;
    let alto_fila = 34.0 * e;
    let alto = m.opciones.len() as f32 * alto_fila + 12.0 * e;
    let x = (m.ancla.derecha() - ancho).clamp(8.0 * e, w - ancho - 8.0 * e);
    let caja = Caja::nueva(x, m.ancla.abajo() + 4.0 * e, ancho, alto);
    pieza::tarjeta(g, pal, caja, e);
    let opciones: Vec<String> = m.opciones.iter().map(|(t, _)| t.clone()).collect();
    st.zonas.push((Zona::Nada, caja));
    for (i, t) in opciones.iter().enumerate() {
        let f = Caja::nueva(
            caja.x + 6.0 * e,
            caja.y + 6.0 * e + i as f32 * alto_fila,
            ancho - 12.0 * e,
            alto_fila,
        );
        if st.encima == Some(Zona::Opcion(i)) {
            g.rellenar_redondeado(rect(f), 6.0 * e, color(pal.texto, 0.07));
        }
        g.texto(t, f.x + 10.0 * e, f.y + 8.0 * e, tam, c(pal.texto));
        st.zonas.push((Zona::Opcion(i), f));
    }
}

fn eleccion(g: &Pintor, st: &mut Ventana, pal: &Paleta, w: f32, h: f32, e: f32) {
    velo(g, st, w, h, true);
    let ancho = (440.0 * e).min(w - 40.0 * e);
    let alto = (560.0 * e).min(h - 40.0 * e);
    let caja = Caja::nueva((w - ancho) / 2.0, (h - alto) / 2.0, ancho, alto);
    pieza::tarjeta(g, pal, caja, e);
    st.zonas.push((Zona::Nada, caja));
    let Some(el) = st.eleccion.as_ref() else {
        return;
    };
    let x = caja.x + 18.0 * e;
    let an = ancho - 36.0 * e;
    g.texto_con_letra(
        &el.titulo,
        x,
        caja.y + 16.0 * e,
        17.0 * e,
        SIN_PARTIR,
        &pieza::negrita(),
        c(pal.texto),
    );
    let mut y = caja.y + 50.0 * e;
    let que = el.que;
    let con_buscador = que != QueSeElige::Unir && el.opciones.len() > 8;
    if con_buscador {
        let b = Caja::nueva(x, y, an, 32.0 * e);
        let inv = if que == QueSeElige::Sistema {
            st.t.t("replanteo-buscar-sistema")
        } else {
            st.t.t("replanteo-buscar")
        };
        campo(g, pal, b, "", &inv, Some(&el.buscar), false, e);
        st.zonas.push((Zona::ElegirBuscar, b));
        y += 40.0 * e;
    }
    let cerrar = Caja::nueva(
        caja.derecha() - 18.0 * e - 110.0 * e,
        caja.abajo() - 50.0 * e,
        110.0 * e,
        34.0 * e,
    );
    let lista = Caja::nueva(caja.x, y, ancho, cerrar.y - 8.0 * e - y);
    let alto_fila = 36.0 * e;
    g.empujar_recorte(rect(lista));
    let opciones: Vec<(String, bool)> = filtradas(el).iter().map(|o| (o.0.clone(), o.2)).collect();
    // «Unir puntos» lleva debajo, en la misma ventanita, la union por
    // codigo (antes era otro boton).
    let codigos = if que == QueSeElige::Unir {
        st.e.codigos()
    } else {
        Vec::new()
    };
    let cabeza_codigos = if que == QueSeElige::Unir {
        34.0 * e
    } else {
        0.0
    };
    let total = (opciones.len() + codigos.len()) as f32 * alto_fila + cabeza_codigos;
    let des = el.desplazado.min((total - lista.alto).max(0.0));
    let primera = (des / alto_fila).floor() as usize;
    let ultima = ((des + lista.alto) / alto_fila).ceil() as usize + 1;
    for (i, (t, actual)) in opciones
        .iter()
        .enumerate()
        .take(ultima.min(opciones.len()))
        .skip(primera)
    {
        let f = Caja::nueva(
            caja.x + 8.0 * e,
            y + i as f32 * alto_fila - des,
            ancho - 16.0 * e,
            alto_fila,
        );
        if st.encima == Some(Zona::Eleccion(i)) {
            g.rellenar_redondeado(rect(f), 6.0 * e, color(pal.texto, 0.07));
        }
        let tam = 14.0 * e;
        let t = recortar(g, t, tam, f.ancho - 20.0 * e);
        if *actual {
            g.texto_con_letra(
                &t,
                f.x + 10.0 * e,
                f.y + 8.0 * e,
                tam,
                SIN_PARTIR,
                &pieza::negrita(),
                c(pal.acento),
            );
        } else {
            g.texto(&t, f.x + 10.0 * e, f.y + 8.0 * e, tam, c(pal.texto));
        }
        st.zonas.push((Zona::Eleccion(i), f));
    }
    if que == QueSeElige::Unir {
        let y0 = y + opciones.len() as f32 * alto_fila - des;
        g.texto_con_letra(
            &st.t.t("levantamiento-por-codigo"),
            x,
            y0 + 10.0 * e,
            13.0 * e,
            SIN_PARTIR,
            &pieza::negrita(),
            c(pal.tenue),
        );
        let y0 = y0 + cabeza_codigos;
        if codigos.is_empty() {
            g.texto(
                &st.t.t("levantamiento-sin-codigos"),
                x,
                y0 + 6.0 * e,
                13.5 * e,
                c(pal.tenue),
            );
        }
        let cerrada_t = st.t.t("levantamiento-cerrada");
        for (i, cod) in codigos.iter().enumerate() {
            let fy = y0 + i as f32 * alto_fila;
            if fy + alto_fila < lista.y || fy > lista.abajo() {
                continue;
            }
            let puesto =
                st.e.avance
                    .ajustes
                    .as_ref()
                    .and_then(|a| a.por_codigo.get(cod).copied());
            let unir = Caja::nueva(x, fy + 6.0 * e, 24.0 * e, 24.0 * e);
            casilla(g, pal, unir, puesto.is_some(), e);
            st.zonas
                .push((Zona::CodigoUnir(i), Caja::nueva(x, fy, an * 0.6, alto_fila)));
            let col = color_de_codigo(pal, cod);
            g.texto_con_letra(
                cod,
                x + 34.0 * e,
                fy + 8.0 * e,
                14.0 * e,
                SIN_PARTIR,
                &pieza::negrita(),
                c(col),
            );
            let (tw, _) = g.medir_texto(&cerrada_t, 13.0 * e);
            let cc = Caja::nueva(x + an - 24.0 * e, fy + 6.0 * e, 24.0 * e, 24.0 * e);
            g.texto(
                &cerrada_t,
                cc.x - tw - 8.0 * e,
                fy + 9.0 * e,
                13.0 * e,
                c(pal.tenue),
            );
            casilla(g, pal, cc, puesto == Some(true), e);
            st.zonas.push((
                Zona::CodigoCerrar(i),
                Caja::nueva(cc.x - tw - 12.0 * e, fy, tw + 40.0 * e, alto_fila),
            ));
        }
    }
    g.soltar_recorte();
    if let Some(el) = st.eleccion.as_mut() {
        el.desplazado = el.desplazado.min((total - lista.alto).max(0.0));
    }
    pieza::boton(
        g,
        pal,
        cerrar,
        &st.t.t("replanteo-cerrar"),
        false,
        estado_de(st, Zona::Fondo),
        false,
        e,
        None,
    );
    st.zonas.push((Zona::Fondo, cerrar));
}

pub(super) fn casilla(g: &Pintor, pal: &Paleta, caja: Caja, puesta: bool, e: f32) {
    let icono = if puesta {
        &pindesk_render::icono::material::CHECK_BOX
    } else {
        &pindesk_render::icono::material::CHECK_BOX_OUTLINE_BLANK
    };
    g.icono(
        icono,
        rect(caja),
        c(if puesta { pal.acento } else { pal.tenue }),
    );
    let _ = e;
}

// ------------------------------------------------------------ «Añadir punto»

/// **Añadir un punto** (Android `MeterPunto.kt`): el nombre, el este, el
/// norte, la cota y la categoria, nada mas; el campo que esta mal, en rojo.
fn formulario(g: &Pintor, st: &mut Ventana, pal: &Paleta, w: f32, h: f32, e: f32) {
    velo(g, st, w, h, true);
    let Some(form) = st.form.as_ref() else {
        return;
    };
    let f = form.f.clone();
    let foco = CampoForm::TODOS.get(form.foco).copied();
    let mal = form.mal.map(|m| m.campo());
    let edicion = form.campo.clone();
    let ancho = (460.0 * e).min(w - 40.0 * e);
    let fila = 56.0 * e;
    let alto = (60.0 * e + fila * 4.0 + 40.0 * e + 96.0 * e).min(h - 20.0 * e);
    let caja = Caja::nueva(
        (w - ancho) / 2.0,
        ((h - alto) / 2.0).max(10.0 * e),
        ancho,
        alto,
    );
    pieza::tarjeta(g, pal, caja, e);
    st.zonas.push((Zona::Nada, caja));
    let x = caja.x + 20.0 * e;
    let an = ancho - 40.0 * e;
    let titulo = if f.es_nuevo() {
        st.t.t("replanteo-anadir-punto")
    } else {
        st.t.t("levantamiento-editar")
    };
    g.texto_con_letra(
        &titulo,
        x,
        caja.y + 18.0 * e,
        18.0 * e,
        SIN_PARTIR,
        &pieza::negrita(),
        c(pal.texto),
    );
    let mut y = caja.y + 56.0 * e;
    // Un campo de texto con su etiqueta encima.
    let un_campo = |g: &Pintor, st: &mut Ventana, c0: CampoForm, etiqueta: &str, caja: Caja| {
        g.texto(
            &recortar(g, etiqueta, 11.5 * e, caja.ancho),
            caja.x,
            caja.y,
            11.5 * e,
            c(pal.tenue),
        );
        let b = Caja::nueva(caja.x, caja.y + 17.0 * e, caja.ancho, 32.0 * e);
        let enfocado = foco == Some(c0);
        campo(
            g,
            pal,
            b,
            f.texto(c0),
            "",
            enfocado.then_some(&edicion),
            mal == Some(c0),
            e,
        );
        if let Some(i) = CampoForm::TODOS.iter().position(|x| *x == c0) {
            st.zonas.push((Zona::Form(EnForm::Foco(i)), b));
        }
    };
    let l_nombre = st.t.t("levantamiento-nombre");
    un_campo(
        g,
        st,
        CampoForm::Nombre,
        &l_nombre,
        Caja::nueva(x, y, an, fila),
    );
    y += fila;
    // Este, norte y cota en una fila (como se leen en la lista: E, N, Z).
    let tercio = (an - 16.0 * e) / 3.0;
    for (i, (c0, t)) in [
        (CampoForm::Este, "E"),
        (CampoForm::Norte, "N"),
        (CampoForm::Cota, "Z"),
    ]
    .into_iter()
    .enumerate()
    {
        un_campo(
            g,
            st,
            c0,
            t,
            Caja::nueva(x + i as f32 * (tercio + 8.0 * e), y, tercio, fila),
        );
    }
    y += fila;
    let l_codigo = st.t.t("levantamiento-codigo");
    un_campo(
        g,
        st,
        CampoForm::Codigo,
        &l_codigo,
        Caja::nueva(x, y, an, fila),
    );
    y += fila;
    // Los codigos de hace poco y los de las reglas, a un clic.
    let mut cx = x;
    for (i, cod) in f.codigos_sugeridos(&st.e).iter().enumerate() {
        let tam = 12.0 * e;
        let a = g.medir_texto(cod, tam).0 + 20.0 * e;
        if cx + a > x + an {
            break;
        }
        let b = Caja::nueva(cx, y, a, 28.0 * e);
        let puesto = lev::clave_de_codigo(cod) == lev::clave_de_codigo(&f.codigo);
        g.rellenar_redondeado(
            rect(b),
            14.0 * e,
            c(if puesto { pal.acento } else { pal.chip }),
        );
        pieza::centrado(
            g,
            cod,
            b,
            b.y + 6.0 * e,
            tam,
            None,
            c(if puesto { pal.sobre_acento } else { pal.texto }),
        );
        st.zonas.push((Zona::Form(EnForm::Codigo(i)), b));
        cx += a + 6.0 * e;
    }
    y += 40.0 * e;
    // Lo que esta mal, dicho.
    if let Some(m) = form_mal(st) {
        g.texto(
            &recortar(g, &m, 12.0 * e, an),
            x,
            y - 4.0 * e,
            12.0 * e,
            c(pal.error),
        );
    }
    // Los botones y la pista del teclado.
    let alto_b = 34.0 * e;
    let yb = (caja.abajo() - 76.0 * e).max(y + 16.0 * e);
    let mut bx = caja.derecha() - 20.0 * e;
    let mut botones = vec![(EnForm::Guardar, st.t.t("levantamiento-guardar"), true)];
    if f.es_nuevo() {
        botones.push((
            EnForm::GuardarYOtro,
            st.t.t("levantamiento-guardar-y-otro"),
            false,
        ));
    }
    botones.push((EnForm::Cancelar, st.t.t("levantamiento-cancelar"), false));
    for (z, t, primario) in botones {
        let a = g.medir_texto(&t, pindesk_ui::dialogo::LETRA_BOTON * e).0 + 28.0 * e;
        bx -= a;
        let b = Caja::nueva(bx, yb, a, alto_b);
        pieza::boton(
            g,
            pal,
            b,
            &t,
            primario,
            estado_de(st, Zona::Form(z)),
            false,
            e,
            None,
        );
        st.zonas.push((Zona::Form(z), b));
        bx -= 8.0 * e;
    }
    if !f.es_nuevo() {
        let t = st.t.t("levantamiento-borrar");
        let a = g.medir_texto(&t, pindesk_ui::dialogo::LETRA_BOTON * e).0 + 24.0 * e;
        let b = Caja::nueva(x, yb, a, alto_b);
        let encima = st.encima == Some(Zona::Form(EnForm::Borrar));
        g.rellenar_redondeado(
            rect(b),
            8.0 * e,
            color(pal.error, if encima { 0.2 } else { 0.1 }),
        );
        pieza::centrado(
            g,
            &t,
            b,
            b.y + 8.0 * e,
            pindesk_ui::dialogo::LETRA_BOTON * e,
            None,
            c(pal.error),
        );
        st.zonas.push((Zona::Form(EnForm::Borrar), b));
    }
    let pista = st.t.t("levantamiento-pista");
    g.texto(
        &recortar(g, &pista, 11.5 * e, an),
        x,
        yb + alto_b + 12.0 * e,
        11.5 * e,
        c(pal.tenue),
    );
}

/// Lo que dice el formulario cuando algo esta mal.
fn form_mal(st: &Ventana) -> Option<String> {
    use pindesk_replanteo::formulario::Falta;
    let m = st.form.as_ref()?.mal?;
    Some(match m {
        Falta::Nombre => st.t.t("levantamiento-falta-nombre"),
        Falta::NombreUsado => st.t.t("levantamiento-nombre-repetido"),
        Falta::Este => st.con("levantamiento-falta-numero", &[("campo", "E".into())]),
        Falta::Norte => st.con("levantamiento-falta-numero", &[("campo", "N".into())]),
        Falta::Cota => st.con("levantamiento-falta-numero", &[("campo", "Z".into())]),
    })
}
