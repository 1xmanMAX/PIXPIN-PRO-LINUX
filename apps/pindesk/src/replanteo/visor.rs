//! **El visor de puntos v2** en la ventana de replanteo (Android 0.255,
//! 0.256 y el satelite), como `ReplanteoActivity`: abajo en el centro, las
//! vistas (2D, 3D y Perfil) con el orden de los ejes y, encima, lo de cada
//! vista (el color por cota, la exageracion, la banda y trazar la seccion);
//! arriba a la izquierda, la leyenda de los codigos (plegada de partida),
//! que es tambien el filtro; arriba a la derecha, el pie del satelite. Medir,
//! las etiquetas, el satelite y la leyenda se encienden desde la barra del
//! pin. La vista 3D (orbita con el raton) y el perfil por una seccion
//! (trazada en la planta o girada con la rueda del azimut) se pintan en el
//! sitio del plano.
//!
//! Las cuentas son de `pindesk_replanteo` (`tres_d`, `seccion`, `medida`,
//! `leyenda`, `reglas`, `etiquetas`); aqui solo se pintan y se atienden los
//! clics.

use pindesk_render::letras::{Letra, SIN_PARTIR};
use pindesk_render::{Color, Pintor, RectF};
use pindesk_replanteo::cuentas;
use pindesk_replanteo::estado::Vista;
use pindesk_replanteo::filtro::ATENUADO;
use pindesk_replanteo::puntos::Punto;
use pindesk_replanteo::reglas::{Estilo, Simbolo};
use pindesk_replanteo::{medida, seccion, tres_d};
use pindesk_ui::dialogo::{Caja, Paleta};

use super::{Ventana, Zona};
use crate::dialogo_pintado::{self as pieza, color, rect};

/// Lo que se pulsa del visor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EnVisor {
    Vista(Vista),
    BorrarMedidas,
    ColorCota,
    Leyenda,
    Velo,
    /// El sistema del satelite (para cambiar la zona).
    Sistema,
    Exag3d,
    ExagPerfil,
    Banda,
    Trazar,
    /// La rueda del azimut del perfil.
    Rueda,
    /// La casilla de la categoria `i` de la leyenda (el filtro).
    Categoria(usize),
    FiltroTodos,
    FiltroNinguno,
    /// El chip del filtro: abre la leyenda.
    FiltroChip,
    FiltroQuitar,
}

/// **Los colores del levantamiento**, uno solo para la planta, la lista, la
/// leyenda y el 3D (antes `pintar` tenia su copia): son los del movil y
/// dicen que es cada cosa (hecho, tomado, estacion, punto atras y el color
/// de cada codigo), asi que no cambian con el tema; de noche, aclarados.
pub(super) const VERDE: u32 = 0x2E7D32;
pub(super) const VERDE_NOCHE: u32 = 0x66BB6A;
pub(super) const LEVANTAMIENTO: u32 = 0x00838F;
pub(super) const LEVANTAMIENTO_NOCHE: u32 = 0x4DD0E1;
pub(super) const ESTACION: u32 = 0xEF6C00;
pub(super) const ATRAS: u32 = 0x8E24AA;
/// La tinta sobre un color lleno (la marca de hecho, la letra de una caja).
pub(super) const BLANCO: u32 = 0xFFFFFF;
/// Los colores de los codigos (`leyenda::COLORES`, `papel::color`).
pub(super) const CODIGOS: [u32; 8] = [
    0x1565C0, 0xC62828, 0x6A1B9A, 0x00897B, 0xEF6C00, 0x5D4037, 0xAD1457, 0x283593,
];
pub(super) const CODIGOS_NOCHE: [u32; 8] = [
    0x64B5F6, 0xEF9A9A, 0xCE93D8, 0x80CBC4, 0xFFB74D, 0xBCAAA4, 0xF48FB1, 0x9FA8DA,
];

fn c(rgb: u32) -> Color {
    color(rgb, 1.0)
}

fn letra() -> Letra<'static> {
    Letra::de(pieza::FAMILIA)
}

/// El color de un punto: el fijo de su regla, el de su cota o el de su
/// codigo en la paleta.
pub(super) fn color_de(st: &Ventana, pal: &Paleta, p: &Punto, estilo: &Estilo) -> u32 {
    if st.e.color_por_cota
        && let (Some(z), Some((z0, z1))) = (p.cota, st.e.rango_de_cotas())
    {
        return tres_d::color_de_cota(z, z0, z1);
    }
    if let Some(col) = estilo.color {
        return col;
    }
    let i = st.e.color_de_paleta(p) % CODIGOS.len();
    if pal.noche {
        CODIGOS_NOCHE[i]
    } else {
        CODIGOS[i]
    }
}

/// **Las figuras rellenas de muchos simbolos, de una vez** (nov-2026,
/// rendimiento): un triangulo o un rombo pintado con `Pintor::poligono` es
/// una geometria nueva de Direct2D por punto y fotograma; aqui se juntan por
/// color y cada color va en una sola (`Pintor::figuras`).
#[derive(Default)]
pub(super) struct Lote {
    figuras: Vec<(Color, Vec<Vec<(f32, f32)>>)>,
}

impl Lote {
    fn poligono(&mut self, v: &[(f32, f32)], col: Color) {
        match self.figuras.iter_mut().find(|(c, _)| *c == col) {
            Some((_, f)) => f.push(v.to_vec()),
            None => self.figuras.push((col, vec![v.to_vec()])),
        }
    }

    /// Pinta lo juntado (encima de lo pintado hasta ahora) y se vacia.
    pub(super) fn pintar(&mut self, g: &Pintor) {
        for (col, f) in self.figuras.drain(..) {
            g.figuras(&f, true, 0.0, col);
        }
    }
}

/// **Un simbolo** de las reglas en (`x`, `y`) con medio lado `r`. Sus
/// triangulos y rombos van a `lote` (los pinta [`Lote::pintar`]).
#[allow(clippy::too_many_arguments)] // el pintor, el lote, el sitio y como se ve
pub(super) fn simbolo(
    g: &Pintor,
    lote: &mut Lote,
    s: Simbolo,
    (x, y): (f32, f32),
    r: f32,
    col: Color,
    fondo: Color,
    letra_caja: Option<char>,
    e: f32,
) {
    let fino = 1.6 * e;
    match s {
        Simbolo::Triangulo => {
            let s = r * 1.7;
            lote.poligono(
                &[
                    (x, y - s),
                    (x + s * 0.87, y + s * 0.5),
                    (x - s * 0.87, y + s * 0.5),
                ],
                col,
            );
        }
        Simbolo::Rombo => {
            let s = r * 1.5;
            lote.poligono(&[(x, y - s), (x + s, y), (x, y + s), (x - s, y)], col);
        }
        Simbolo::CirculoCruz => {
            g.circulo((x, y), r * 1.2, fondo);
            g.anillo((x, y), r * 1.2, fino, col);
            g.linea((x - r * 1.2, y), (x + r * 1.2, y), fino, col);
            g.linea((x, y - r * 1.2), (x, y + r * 1.2), fino, col);
        }
        Simbolo::Cuadrado => {
            g.circulo((x, y), r, fondo);
            g.anillo((x, y), r, 2.0 * e, col);
        }
        Simbolo::Circulo => g.circulo((x, y), r, col),
        Simbolo::Punto => g.circulo((x, y), r * 0.55, col),
        Simbolo::Vertice => {
            let s = r * 0.7;
            g.rellenar(
                RectF {
                    x: x - s,
                    y: y - s,
                    ancho: 2.0 * s,
                    alto: 2.0 * s,
                },
                col,
            );
        }
        Simbolo::Arbol => {
            g.circulo((x, y), r * 1.5, color_alfa(col, 0.35));
            g.anillo((x, y), r * 1.5, fino, col);
            g.circulo((x, y), r * 0.4, col);
        }
        Simbolo::Poste => {
            g.anillo((x, y), r * 1.2, fino, col);
            g.circulo((x, y), r * 0.45, col);
        }
        Simbolo::Caja => {
            let s = r * 1.3;
            let caja = RectF {
                x: x - s,
                y: y - s,
                ancho: 2.0 * s,
                alto: 2.0 * s,
            };
            g.rellenar(caja, col);
            if let Some(l) = letra_caja {
                g.texto(
                    &l.to_string(),
                    x - s * 0.55,
                    y - s * 0.95,
                    s * 1.4,
                    c(BLANCO),
                );
            }
        }
        Simbolo::Grifo => {
            g.circulo((x, y), r, col);
            g.linea((x - r * 1.6, y), (x + r * 1.6, y), 2.0 * e, col);
        }
        Simbolo::Senal => {
            g.linea((x, y + r), (x, y - r), 2.0 * e, col);
            g.linea((x - r, y - r), (x + r, y - r), 2.0 * e, col);
        }
        Simbolo::Bm => {
            g.anillo((x, y), r * 1.5, fino, col);
            let s = r;
            lote.poligono(
                &[
                    (x, y - s),
                    (x + s * 0.87, y + s * 0.5),
                    (x - s * 0.87, y + s * 0.5),
                ],
                col,
            );
        }
        Simbolo::Puerta => {
            let s = r * 1.3;
            g.linea((x - s, y), (x + s, y), 2.4 * e, col);
            g.anillo((x - s, y), s * 2.0, 0.8 * e, color_alfa(col, 0.5));
        }
        Simbolo::Cochera => {
            let s = r * 1.3;
            g.rellenar(
                RectF {
                    x: x - s,
                    y: y - s * 0.5,
                    ancho: 2.0 * s,
                    alto: s,
                },
                col,
            );
        }
        Simbolo::Desconocido => {
            let s = r;
            g.linea((x - s, y - s), (x + s, y + s), 2.2 * e, col);
            g.linea((x - s, y + s), (x + s, y - s), 2.2 * e, col);
        }
    }
}

fn color_alfa(col: Color, a: f32) -> Color {
    Color {
        a: col.a * a,
        ..col
    }
}

/// Una ficha (como las de los otros visores): su texto, si esta puesta.
#[allow(clippy::too_many_arguments)] // el pintor, la ventana, el sitio y lo que es
fn ficha(
    g: &Pintor,
    st: &mut Ventana,
    pal: &Paleta,
    x: f32,
    y: f32,
    t: &str,
    puesta: bool,
    z: EnVisor,
    e: f32,
) -> f32 {
    ficha_en(g, st, pal, x, y, t, puesta, Zona::Visor(z), e)
}

/// [`ficha`] con cualquier zona (el orden de los ejes no es del visor).
#[allow(clippy::too_many_arguments)] // el pintor, la ventana, el sitio y lo que es
fn ficha_en(
    g: &Pintor,
    st: &mut Ventana,
    pal: &Paleta,
    x: f32,
    y: f32,
    t: &str,
    puesta: bool,
    z: Zona,
    e: f32,
) -> f32 {
    let tam = 12.0 * e;
    let w = g.medir_texto(t, tam).0 + 22.0 * e;
    let b = Caja::nueva(x, y, w, 28.0 * e);
    // El cristal de los mandos que flotan en todos los visores
    // (`lector::cristal`, oscuro de dia y de noche: debajo puede haber un
    // satelite o papel blanco) y, puesta, lo encendido de sus barras.
    let _ = pal;
    let fondo = if puesta {
        crate::lector::encendido()
    } else {
        crate::lector::cristal()
    };
    g.rellenar_redondeado(rect(b), b.alto / 2.0, Color { a: 0.94, ..fondo });
    if st.encima == Some(z) {
        g.rellenar_redondeado(
            rect(b),
            b.alto / 2.0,
            crate::lector::con_alfa(crate::lector::TEXTO, 0.12),
        );
    }
    g.texto(t, b.x + 11.0 * e, b.y + 6.0 * e, tam, crate::lector::TEXTO);
    st.zonas.push((z, b));
    w
}

/// El texto de una exageracion: «×5».
fn por(v: f64) -> String {
    let t = cuentas::metros(v, 1);
    format!("×{}", t.trim_end_matches('0').trim_end_matches('.'))
}

/// **Las fichas de abajo del plano** (las de `Abajo` de Android): en una
/// fila, lo de cada vista; debajo, las vistas 2D, 3D y Perfil y el orden de
/// los ejes. Devuelve la caja que ocupan (para que las etiquetas no la
/// pisen; `[1]` es donde empiezan por arriba).
pub(super) fn fichas(g: &Pintor, st: &mut Ventana, pal: &Paleta, e: f32) -> [f32; 4] {
    let p0 = st.plano;
    let alto = 28.0 * e;
    let hueco = 6.0 * e;
    let ancho_de = |g: &Pintor, t: &str| g.medir_texto(t, 12.0 * e).0 + 22.0 * e;
    // Abajo: las vistas y, a su lado, el orden de los ejes.
    let vistas: Vec<(String, bool, Zona)> = [
        ("puntos-vista-plano", Vista::Plano),
        ("puntos-vista-3d", Vista::TresD),
        ("puntos-vista-perfil", Vista::Perfil),
    ]
    .into_iter()
    .map(|(k, v)| (st.t.t(k), st.e.vista == v, Zona::Visor(EnVisor::Vista(v))))
    .chain(std::iter::once((
        st.e.leido.formato.boton().to_string(),
        false,
        Zona::Ejes,
    )))
    .collect();
    // Encima: lo de la vista de ahora.
    let mut de_la_vista: Vec<(String, bool, EnVisor)> = Vec::new();
    match st.e.vista {
        Vista::Plano => {
            if st.e.rango_de_cotas().is_some() {
                de_la_vista.push((
                    st.t.t("puntos-color-por-cota"),
                    st.e.color_por_cota,
                    EnVisor::ColorCota,
                ));
            }
        }
        Vista::TresD => {
            de_la_vista.push((por(st.e.exageracion_3d), false, EnVisor::Exag3d));
        }
        Vista::Perfil => {
            let banda = match st.e.banda {
                None => st.t.t("puntos-banda-todos"),
                Some(b) => format!("{} m", cuentas::metros(b, 0)),
            };
            let t = st.con("puntos-banda-valor", &[("banda", banda)]);
            de_la_vista.push((t, false, EnVisor::Banda));
            de_la_vista.push((por(st.e.exageracion_perfil), false, EnVisor::ExagPerfil));
            de_la_vista.push((
                st.t.t("puntos-trazar-seccion"),
                st.e.trazando_seccion,
                EnVisor::Trazar,
            ));
        }
    }
    let fila = |g: &Pintor, v: &[String]| {
        v.iter().map(|t| ancho_de(g, t)).sum::<f32>() + hueco * v.len().saturating_sub(1) as f32
    };
    let y_vistas = p0.abajo() - alto - 12.0 * e;
    let textos: Vec<String> = vistas.iter().map(|v| v.0.clone()).collect();
    let mut x = p0.x + (p0.ancho - fila(g, &textos)) / 2.0;
    let mut izquierda = x;
    for (t, puesta, z) in vistas {
        x += ficha_en(g, st, pal, x, y_vistas, &t, puesta, z, e) + hueco;
    }
    let mut derecha = x - hueco;
    let mut arriba = y_vistas;
    if !de_la_vista.is_empty() {
        let y = y_vistas - alto - 8.0 * e;
        let textos: Vec<String> = de_la_vista.iter().map(|v| v.0.clone()).collect();
        let mut x = p0.x + (p0.ancho - fila(g, &textos)) / 2.0;
        izquierda = izquierda.min(x);
        for (t, puesta, z) in de_la_vista {
            x += ficha(g, st, pal, x, y, &t, puesta, z, e) + hueco;
        }
        derecha = derecha.max(x - hueco);
        arriba = y;
    }
    [izquierda, arriba - 4.0 * e, derecha, p0.abajo()]
}

/// **La leyenda** arriba a la izquierda del plano (como en Android): plegada,
/// una ficha; abierta, cada codigo con su simbolo, su color y cuantos, hasta
/// `abajo` (donde empiezan las fichas de las vistas).
///
/// **Es tambien el filtro por categoria** (Android 0.260,
/// `pindesk_replanteo::filtro`): cada fila lleva su casilla; un clic deja de
/// ver (o vuelve a ver) esa categoria y el derecho deja solo esa; arriba,
/// «Todos» y «Ninguno». Con filtro, al lado, el chip «Filtro: 2 de 9 ·
/// Quitar». Se ve en las tres vistas. Devuelve sus cajas.
pub(super) fn leyenda(
    g: &Pintor,
    st: &mut Ventana,
    pal: &Paleta,
    e: f32,
    abajo: f32,
) -> Vec<[f32; 4]> {
    let entradas = st.e.leyenda.entradas.clone();
    if entradas.is_empty() {
        return Vec::new();
    }
    let p0 = st.plano;
    let abierta = st.e.leyenda_visible == Some(true);
    let x = p0.x + 12.0 * e;
    let mut cajas = Vec::new();
    let y0 = p0.y + 12.0 * e;
    if !abierta {
        let y = y0;
        let t = st.t.t("puntos-leyenda");
        let w = ficha(g, st, pal, x, y, &t, false, EnVisor::Leyenda, e);
        cajas.push([x, y, x + w, y + 28.0 * e]);
        cajas.extend(chip_del_filtro(g, st, pal, x + w + 8.0 * e, y, e));
        return cajas;
    }
    let fila = 20.0 * e;
    let cabeza = 30.0 * e;
    let pie = 22.0 * e;
    // Las filas que caben (lo demas, con la rueda).
    let sitio = (abajo - y0 - 12.0 * e - cabeza - pie - 8.0 * e).max(fila * 3.0);
    let caben = ((sitio / fila).floor() as usize).clamp(3, 14);
    let visibles = entradas.len().min(caben);
    st.alto_leyenda = (entradas.len() - visibles) as f32 * fila;
    st.desplazado_leyenda = st.desplazado_leyenda.clamp(0.0, st.alto_leyenda);
    let alto = cabeza + visibles as f32 * fila + pie + 4.0 * e;
    let ancho = 230.0 * e;
    let caja = Caja::nueva(x, y0, ancho, alto);
    g.rellenar_redondeado(rect(caja), 10.0 * e, color(pal.tarjeta, 0.94));
    g.texto_con_letra(
        &st.t.t("puntos-leyenda"),
        caja.x + 10.0 * e,
        caja.y + 7.0 * e,
        12.0 * e,
        SIN_PARTIR,
        &pieza::negrita(),
        c(pal.texto),
    );
    st.zonas.push((Zona::Visor(EnVisor::Leyenda), caja));
    // «Todos» y «Ninguno», pequeños, a la derecha del titulo.
    let filtro = st.e.filtro_categorias.clone();
    let mut xd = caja.derecha() - 8.0 * e;
    for (clave, puesta, z) in [
        (
            "puntos-filtro-ninguno",
            filtro.as_ref().is_some_and(|f| f.is_empty()),
            EnVisor::FiltroNinguno,
        ),
        (
            "puntos-filtro-todos",
            filtro.is_none(),
            EnVisor::FiltroTodos,
        ),
    ] {
        let t = st.t.t(clave);
        let tam = 10.5 * e;
        let w = g.medir_texto(&t, tam).0 + 14.0 * e;
        xd -= w;
        let b = Caja::nueva(xd, caja.y + 5.0 * e, w, 20.0 * e);
        g.rellenar_redondeado(
            rect(b),
            b.alto / 2.0,
            if puesta {
                c(pal.acento)
            } else {
                color(pal.texto, 0.08)
            },
        );
        if st.encima == Some(Zona::Visor(z)) {
            g.rellenar_redondeado(rect(b), b.alto / 2.0, color(pal.texto, 0.08));
        }
        g.texto(
            &t,
            b.x + 7.0 * e,
            b.y + 3.0 * e,
            tam,
            c(if puesta { pal.sobre_acento } else { pal.texto }),
        );
        st.zonas.push((Zona::Visor(z), b));
        xd -= 4.0 * e;
    }
    let fondo = c(pal.tarjeta);
    let filas = Caja::nueva(caja.x, caja.y + cabeza, ancho, visibles as f32 * fila);
    g.empujar_recorte(rect(filas));
    for (i, en) in entradas.iter().enumerate() {
        let yf = filas.y + i as f32 * fila - st.desplazado_leyenda;
        if yf + fila < filas.y || yf > filas.abajo() {
            continue;
        }
        let se_ve = filtro.as_ref().is_none_or(|f| f.contains(&en.clave));
        let zf = Caja::nueva(caja.x + 4.0 * e, yf, ancho - 8.0 * e, fila);
        if st.encima == Some(Zona::Visor(EnVisor::Categoria(i))) {
            g.rellenar_redondeado(rect(zf), 6.0 * e, color(pal.texto, 0.06));
        }
        super::pintar::casilla(
            g,
            pal,
            Caja::nueva(caja.x + 8.0 * e, yf + 2.0 * e, 16.0 * e, 16.0 * e),
            se_ve,
            e,
        );
        let col = match en.estilo.color {
            Some(col) => col,
            None if pal.noche => CODIGOS_NOCHE[en.color % 8],
            None => CODIGOS[en.color % 8],
        };
        let alfa = if se_ve { 1.0 } else { ATENUADO };
        let mut lote = Lote::default();
        simbolo(
            g,
            &mut lote,
            en.estilo.simbolo,
            (caja.x + 36.0 * e, yf + 10.0 * e),
            4.5 * e,
            color(col, alfa),
            color_alfa(fondo, alfa),
            en.estilo.letra(),
            e,
        );
        lote.pintar(g);
        let nombre = if en.clave.is_empty() {
            st.t.t("puntos-sin-codigo")
        } else {
            en.clave.clone()
        };
        let tinta = if se_ve { 1.0 } else { 0.45 };
        let t = super::pintar::recortar(g, &nombre, 11.5 * e, ancho - 96.0 * e);
        g.texto(
            &t,
            caja.x + 50.0 * e,
            yf + 2.0 * e,
            11.5 * e,
            color(pal.texto, tinta),
        );
        let n = en.cuantos.to_string();
        let nw = g.medir_texto(&n, 11.0 * e).0;
        g.texto(
            &n,
            caja.derecha() - nw - 10.0 * e,
            yf + 3.0 * e,
            11.0 * e,
            color(pal.tenue, tinta),
        );
        let zv = Caja::nueva(
            zf.x,
            zf.y.max(filas.y),
            zf.ancho,
            fila.min(filas.abajo() - zf.y.max(filas.y)),
        );
        if zv.alto > 0.0 {
            st.zonas.push((Zona::Visor(EnVisor::Categoria(i)), zv));
        }
    }
    g.soltar_recorte();
    // Como se deja solo una (el derecho), y si hay mas con la rueda.
    let mut ayuda = st.t.t("puntos-filtro-solo-esta");
    if entradas.len() > visibles {
        let ocultas = ((st.alto_leyenda - st.desplazado_leyenda) / fila).round() as usize;
        if ocultas > 0 {
            ayuda = format!(
                "{ayuda} · {}",
                st.con("puntos-leyenda-mas", &[("n", ocultas.to_string())])
            );
        }
    }
    let ayuda = super::pintar::recortar(g, &ayuda, 10.0 * e, ancho - 20.0 * e);
    g.texto(
        &ayuda,
        caja.x + 10.0 * e,
        filas.abajo() + 5.0 * e,
        10.0 * e,
        c(pal.tenue),
    );
    cajas.push([caja.x, caja.y, caja.derecha(), caja.abajo()]);
    cajas.extend(chip_del_filtro(
        g,
        st,
        pal,
        caja.derecha() + 8.0 * e,
        caja.y,
        e,
    ));
    cajas
}

/// **El chip del filtro**, solo con filtro: «Filtro: 2 de 9 · Quitar». Un
/// clic en «Filtro» abre la leyenda; en «Quitar», lo quita.
fn chip_del_filtro(
    g: &Pintor,
    st: &mut Ventana,
    pal: &Paleta,
    x: f32,
    y: f32,
    e: f32,
) -> Option<[f32; 4]> {
    let f = st.e.filtro_categorias.clone()?;
    let todas = st.e.categorias();
    let n = pindesk_replanteo::filtro::cuantas(&Some(f), &todas);
    let t = st.con(
        "puntos-filtro-chip",
        &[("n", n.to_string()), ("total", todas.len().to_string())],
    );
    let quitar = st.t.t("puntos-filtro-quitar");
    let tam = 12.0 * e;
    let w1 = g.medir_texto(&t, tam).0 + 18.0 * e;
    let wp = g.medir_texto("·", tam).0;
    let w2 = g.medir_texto(&quitar, tam).0 + 18.0 * e;
    let b = Caja::nueva(x, y, w1 + wp + w2, 28.0 * e);
    g.rellenar_redondeado(rect(b), b.alto / 2.0, c(pal.acento));
    let z1 = Caja::nueva(x, y, w1, b.alto);
    let z2 = Caja::nueva(x + w1 + wp, y, w2, b.alto);
    for (z, caja) in [(EnVisor::FiltroChip, z1), (EnVisor::FiltroQuitar, z2)] {
        if st.encima == Some(Zona::Visor(z)) {
            g.rellenar_redondeado(rect(caja), b.alto / 2.0, color(pal.sobre_acento, 0.14));
        }
        st.zonas.push((Zona::Visor(z), caja));
    }
    let tinta = c(pal.sobre_acento);
    g.texto(&t, x + 11.0 * e, y + 6.0 * e, tam, tinta);
    g.texto("·", x + w1, y + 6.0 * e, tam, color(pal.sobre_acento, 0.7));
    g.texto_con_letra(
        &quitar,
        z2.x + 7.0 * e,
        y + 6.0 * e,
        tam,
        SIN_PARTIR,
        &pieza::negrita(),
        tinta,
    );
    Some([b.x, b.y, b.derecha(), b.abajo()])
}

/// **Lo medido** en el plano (las rayas de la cadena) y su tarjeta abajo.
pub(super) fn medidas_en_el_plano(
    g: &Pintor,
    st: &Ventana,
    pal: &Paleta,
    a: &dyn Fn(f64, f64) -> (f32, f32),
    e: f32,
) {
    if st.e.medidos.len() < 2 {
        return;
    }
    let v: Vec<(f32, f32)> = st.e.medidos.iter().map(|p| a(p.este, p.norte)).collect();
    g.polilinea(&v, 2.4 * e, c(pal.foco));
    for p in &v {
        g.anillo(*p, 7.0 * e, 2.0 * e, c(pal.foco));
    }
}

/// La tarjeta de lo medido (o lo que hay que hacer), abajo en el centro,
/// encima de las fichas (`abajo`: donde empiezan).
pub(super) fn tarjeta_de_medidas(g: &Pintor, st: &mut Ventana, pal: &Paleta, e: f32, abajo: f32) {
    if !st.e.midiendo && st.e.medidos.len() < 2 {
        return;
    }
    let p0 = st.plano;
    let ms = st.e.medidas();
    let mut lineas: Vec<String> = Vec::new();
    match ms.last() {
        None => {
            let mut t = st.t.t("puntos-medir-toca-a");
            if st.e.medidos.len() == 1 {
                t = format!(
                    "{} · {}",
                    st.e.medidos[0].nombre,
                    st.t.t("puntos-medir-toca-b")
                );
            }
            lineas.push(t);
        }
        Some(m) => {
            lineas.push(format!("{} → {}", m.desde.nombre, m.hasta.nombre));
            let mut l = format!(
                "{} {} m · {} {}",
                st.t.t("puntos-medir-horizontal"),
                cuentas::metros(m.horizontal, 3),
                st.t.t("replanteo-azimut"),
                cuentas::dms(m.azimut, 0)
            );
            if let Some(i) = m.inclinada {
                l.push_str(&format!(
                    " · {} {} m",
                    st.t.t("puntos-medir-inclinada"),
                    cuentas::metros(i, 3)
                ));
            }
            lineas.push(l);
            if let (Some(dz), Some(pd)) = (m.desnivel, m.pendiente) {
                lineas.push(format!(
                    "{} {} m · {} {}",
                    st.t.t("puntos-medir-desnivel"),
                    cuentas::con_signo(dz, 3),
                    st.t.t("puntos-medir-pendiente"),
                    pindesk_replanteo::perfil::texto_de_pendiente(pd, 2)
                ));
            } else if let Some(dz) = m.desnivel {
                lineas.push(format!(
                    "{} {} m",
                    st.t.t("puntos-medir-desnivel"),
                    cuentas::con_signo(dz, 3)
                ));
            }
            if ms.len() > 1 {
                lineas.push(st.con(
                    "puntos-medir-cadena",
                    &[
                        ("n", ms.len().to_string()),
                        ("total", cuentas::metros(medida::total(&ms), 3)),
                    ],
                ));
            }
        }
    }
    let tam = 12.0 * e;
    let ancho = lineas
        .iter()
        .map(|l| g.medir_texto(l, tam).0)
        .fold(0.0, f32::max)
        .max(140.0 * e)
        + 28.0 * e;
    let ancho = ancho.min(p0.ancho - 20.0 * e);
    let con_borrar = !st.e.medidos.is_empty();
    let alto = 14.0 * e + lineas.len() as f32 * 18.0 * e + if con_borrar { 34.0 * e } else { 0.0 };
    let caja = Caja::nueva(
        p0.x + (p0.ancho - ancho) / 2.0,
        abajo - alto - 8.0 * e,
        ancho,
        alto,
    );
    g.rellenar_redondeado(rect(caja), 12.0 * e, color(pal.tarjeta, 0.96));
    st.zonas.push((Zona::Nada, caja));
    for (i, l) in lineas.iter().enumerate() {
        let t = super::pintar::recortar(g, l, tam, ancho - 24.0 * e);
        g.texto(
            &t,
            caja.x + 14.0 * e,
            caja.y + 8.0 * e + i as f32 * 18.0 * e,
            tam,
            c(pal.texto),
        );
    }
    if con_borrar {
        let yb = caja.abajo() - 32.0 * e;
        let t = st.t.t("puntos-medir-borrar");
        ficha(
            g,
            st,
            pal,
            caja.x + 12.0 * e,
            yb,
            &t,
            false,
            EnVisor::BorrarMedidas,
            e,
        );
    }
}

// ------------------------------------------------------------ el 3D

/// **Los puntos en 3D**: la malla del suelo, la superficie del terreno
/// (TIN) y los puntos por cota, de lo mas lejano a lo mas cercano.
pub(super) fn tres_d(g: &Pintor, st: &mut Ventana, pal: &Paleta, e: f32) {
    let p0 = st.plano;
    let fondo = pindesk_ui::aurora::mezclar(pal.texto, 0.035, pal.tarjeta);
    g.rellenar(rect(p0), c(fondo));
    g.empujar_recorte(rect(p0));
    let puntos = st.e.puntos();
    let esc = tres_d::Escena::de(puntos);
    let ex = st.e.exageracion_3d;
    let radio = esc.radio(ex);
    let cam = st.e.camara;
    let (w, h) = (p0.ancho, p0.alto);
    let pr = |v: [f64; 3]| {
        let q = tres_d::proyectar(v, &cam, w, h, radio);
        (q.x + p0.x, q.y + p0.y, q.hondo, q.escala)
    };
    // La malla del suelo, a la cota mas baja.
    let (_, lineas) = tres_d::malla_del_suelo(&esc, 8);
    let suelo = (esc.z_min - (esc.z_min + esc.z_max) / 2.0) * ex;
    for l in &lineas {
        let (a, b) = (pr([l[0], l[1], suelo]), pr([l[2], l[3], suelo]));
        g.linea((a.0, a.1), (b.0, b.1), e.max(1.0), color(pal.texto, 0.12));
    }
    let (z0, z1) = (esc.z_min, esc.z_max);
    // La superficie del terreno, de atras adelante.
    if let Some(tin) = &st.e.analisis.tin {
        let mut tris: Vec<(f64, [(f32, f32); 3], u32)> = tin
            .triangulos
            .iter()
            .map(|t| {
                let v: Vec<(f32, f32, f64, f64)> = t
                    .iter()
                    .map(|&i| pr(esc.relativo_de(&tin.puntos[i], ex)))
                    .collect();
                let zm = t.iter().filter_map(|&i| tin.puntos[i].cota).sum::<f64>() / 3.0;
                (
                    v.iter().map(|q| q.2).sum::<f64>() / 3.0,
                    [(v[0].0, v[0].1), (v[1].0, v[1].1), (v[2].0, v[2].1)],
                    tres_d::color_de_cota(zm, z0, z1),
                )
            })
            .collect();
        tris.sort_by(|a, b| b.0.total_cmp(&a.0));
        // Una geometria por color (en el orden en que sale cada uno, de
        // atras adelante), no una por triangulo y fotograma: con miles de
        // triangulos girar el 3D creaba miles de geometrias.
        let mut por_color: Vec<(u32, Vec<Vec<(f32, f32)>>)> = Vec::new();
        let mut donde: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
        for (_, v, col) in &tris {
            let k = *donde.entry(*col).or_insert_with(|| {
                por_color.push((*col, Vec::new()));
                por_color.len() - 1
            });
            por_color[k].1.push(v.to_vec());
        }
        for (col, f) in &por_color {
            g.figuras(f, true, 0.0, color(*col, 0.35));
        }
    }
    // Los puntos, con su palito hasta el suelo.
    let mut orden: Vec<(f64, usize, (f32, f32), f64)> = puntos
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let q = pr(esc.relativo_de(p, ex));
            (q.2, i, (q.0, q.1), q.3)
        })
        .collect();
    orden.sort_by(|a, b| b.0.total_cmp(&a.0));
    st.en_pantalla_3d.clear();
    let elegido = st.e.punto_elegido().cloned();
    for (_, i, (x, y), f) in &orden {
        let p = &puntos[*i];
        let r = (4.5 * e * *f as f32).clamp(2.0 * e, 9.0 * e);
        // Fuera del filtro: una bolita gris y tenue, sin palito; no se toca.
        if !st.e.se_ve(p) {
            g.circulo((*x, *y), r * 0.8, color(pal.texto, ATENUADO));
            continue;
        }
        let pie = pr([
            p.este - (esc.e0 + esc.e1) / 2.0,
            p.norte - (esc.n0 + esc.n1) / 2.0,
            suelo,
        ]);
        g.linea((*x, *y), (pie.0, pie.1), e.max(1.0), color(pal.texto, 0.15));
        let col = match p.cota {
            Some(z) => tres_d::color_de_cota(z, z0, z1),
            None => pal.tenue,
        };
        g.circulo((*x, *y), r, c(col));
        g.anillo((*x, *y), r, e.max(1.0), color(0x000000, 0.35));
        if elegido.as_ref() == Some(p) {
            g.anillo((*x, *y), r + 5.0 * e, 2.4 * e, c(pal.foco));
        }
        st.en_pantalla_3d.push((*i, (*x, *y)));
    }
    // Lo medido.
    if st.e.medidos.len() >= 2 {
        let v: Vec<(f32, f32)> =
            st.e.medidos
                .iter()
                .map(|p| {
                    let q = pr(esc.relativo_de(p, ex));
                    (q.0, q.1)
                })
                .collect();
        g.polilinea(&v, 2.4 * e, c(pal.foco));
    }
    // Los nombres de lo mas cercano (los primeros 80).
    let halo = c(fondo);
    for (_, i, (x, y), _) in orden
        .iter()
        .rev()
        .filter(|o| st.e.se_ve(&puntos[o.1]))
        .take(80)
    {
        g.texto_con_halo(
            &puntos[*i].nombre,
            x + 7.0 * e,
            y - 16.0 * e,
            10.5 * e,
            &letra(),
            c(pal.texto),
            halo,
            3.0 * e,
        );
    }
    if puntos.iter().all(|p| p.cota.is_none()) && !puntos.is_empty() {
        let t = st.t.t("puntos-sin-cotas");
        g.texto(
            &t,
            p0.x + 16.0 * e,
            p0.abajo() - 30.0 * e,
            13.0 * e,
            c(pal.tenue),
        );
    }
    g.soltar_recorte();
}

// ------------------------------------------------------------ el perfil por una seccion

/// **El perfil por la seccion**: el eje de cotas, el de distancias, los
/// puntos (por cota) unidos en orden, sus nombres, la rueda del azimut y un
/// plano pequeño con la seccion.
pub(super) fn corte(g: &Pintor, st: &mut Ventana, pal: &Paleta, e: f32, arriba: f32) {
    let p0 = st.plano;
    let fondo = pindesk_ui::aurora::mezclar(pal.texto, 0.035, pal.tarjeta);
    g.rellenar(rect(p0), c(fondo));
    g.empujar_recorte(rect(p0));
    let ps = st.e.proyectados();
    let enc = &mut st.e.encuadre_corte;
    enc.ancho = p0.ancho;
    enc.alto = p0.alto;
    enc.arriba = arriba - p0.y + 10.0 * e;
    enc.izquierda = 64.0 * e;
    enc.derecha = 150.0 * e;
    enc.abajo = 40.0 * e;
    if !st.e.corte_listo {
        let ex = st.e.exageracion_perfil;
        st.e.encuadre_corte.encuadrar(&ps, ex);
        st.e.corte_listo = true;
    }
    let enc = st.e.encuadre_corte;
    let tinta = c(pal.texto);
    let tenue = c(pal.tenue);
    let a = |d: f64, z: f64| (p0.x + enc.x(d), p0.y + enc.y(z));
    if ps.is_empty() {
        let t = st.t.t("puntos-perfil-vacio");
        g.texto(&t, p0.x + 24.0 * e, p0.y + p0.alto / 2.0, 14.0 * e, tenue);
    } else {
        // Los ejes, con la malla.
        let z_paso = cuentas::paso_de_malla(f64::from(50.0 * e) / (enc.escala * enc.exageracion));
        let d_paso = cuentas::paso_de_malla(f64::from(90.0 * e) / enc.escala);
        let (zb, zt) = (enc.cota_de(p0.alto - enc.abajo), enc.cota_de(enc.arriba));
        let (dl, dr) = (
            enc.distancia_de(enc.izquierda),
            enc.distancia_de(p0.ancho - enc.derecha),
        );
        let mut z = (zb / z_paso).ceil() * z_paso;
        let mut n = 0;
        while z <= zt && n < 200 {
            let (_, y) = a(0.0, z);
            g.linea(
                (p0.x + enc.izquierda, y),
                (p0.derecha() - enc.derecha, y),
                e.max(1.0),
                color(pal.texto, 0.08),
            );
            g.texto(
                &cuentas::metros(z, if z_paso < 1.0 { 2 } else { 1 }),
                p0.x + 6.0 * e,
                y - 7.0 * e,
                10.0 * e,
                tenue,
            );
            z += z_paso;
            n += 1;
        }
        let mut d = (dl / d_paso).ceil() * d_paso;
        n = 0;
        while d <= dr && n < 200 {
            let (x, _) = a(d, 0.0);
            g.linea(
                (x, p0.y + enc.arriba),
                (x, p0.abajo() - enc.abajo),
                e.max(1.0),
                color(pal.texto, 0.06),
            );
            g.texto(
                &cuentas::metros(d, if d_paso < 1.0 { 1 } else { 0 }),
                x + 2.0 * e,
                p0.abajo() - enc.abajo + 4.0 * e,
                10.0 * e,
                tenue,
            );
            d += d_paso;
            n += 1;
        }
        let (z0, z1) = ps
            .iter()
            .map(|q| q.cota())
            .fold((f64::MAX, f64::MIN), |(a, b), z| (a.min(z), b.max(z)));
        let v: Vec<(f32, f32)> = ps.iter().map(|q| a(q.distancia, q.cota())).collect();
        g.polilinea(&v, 1.6 * e, color(pal.acento, 0.7));
        let elegido = st.e.punto_elegido().cloned();
        let halo = c(fondo);
        let muchos = ps.len() > 150;
        for (q, &(x, y)) in ps.iter().zip(&v) {
            // Fuera del filtro: gris y tenue, sin etiqueta.
            if !st.e.se_ve(&q.punto) {
                g.circulo((x, y), 3.2 * e, color(pal.texto, ATENUADO));
                continue;
            }
            g.circulo((x, y), 4.5 * e, c(tres_d::color_de_cota(q.cota(), z0, z1)));
            if elegido.as_ref() == Some(&q.punto) {
                g.anillo((x, y), 10.0 * e, 2.4 * e, c(pal.foco));
            }
            if !muchos {
                g.texto_con_halo(
                    &q.punto.nombre,
                    x + 6.0 * e,
                    y - 18.0 * e,
                    10.5 * e,
                    &letra(),
                    tinta,
                    halo,
                    3.0 * e,
                );
            }
        }
        if st.e.medidos.len() >= 2 {
            let v: Vec<(f32, f32)> =
                st.e.medidos
                    .iter()
                    .filter_map(|p| ps.iter().find(|q| &q.punto == p))
                    .map(|q| a(q.distancia, q.cota()))
                    .collect();
            g.polilinea(&v, 2.4 * e, c(pal.foco));
        }
    }
    // La rueda del azimut y el plano pequeño con la seccion.
    let s = st.e.seccion_actual();
    let rr = 34.0 * e;
    let rc = (p0.derecha() - rr - 24.0 * e, p0.abajo() - rr - 24.0 * e);
    g.circulo(rc, rr, color(pal.tarjeta, 0.95));
    g.anillo(rc, rr, 1.4 * e, color(pal.texto, 0.3));
    let (de, dn) = s.dir();
    let fin = (rc.0 + de as f32 * rr * 0.85, rc.1 - dn as f32 * rr * 0.85);
    g.linea(rc, fin, 2.4 * e, c(pal.acento));
    g.circulo(fin, 4.0 * e, c(pal.acento));
    g.texto("N", rc.0 - 4.0 * e, rc.1 - rr + 2.0 * e, 10.0 * e, tenue);
    let az = format!("{}°", cuentas::metros(s.azimut, 0));
    let aw = g.medir_texto(&az, 11.0 * e).0;
    g.texto(&az, rc.0 - aw / 2.0, rc.1 + rr + 2.0 * e, 11.0 * e, tinta);
    st.zonas.push((
        Zona::Visor(EnVisor::Rueda),
        Caja::nueva(rc.0 - rr, rc.1 - rr, 2.0 * rr, 2.0 * rr),
    ));
    st.rueda = (rc.0, rc.1);
    let mini = Caja::nueva(
        p0.derecha() - 140.0 * e,
        p0.y + arriba - p0.y + 10.0 * e,
        128.0 * e,
        128.0 * e,
    );
    plano_pequeno(g, st, pal, mini, e);
    g.soltar_recorte();
}

/// El plano pequeño del perfil, con la seccion.
fn plano_pequeno(g: &Pintor, st: &mut Ventana, pal: &Paleta, caja: Caja, e: f32) {
    let puntos = st.e.puntos();
    let Some(b) = st.e.caja_de_los_puntos() else {
        return;
    };
    g.rellenar_redondeado(rect(caja), 10.0 * e, color(pal.tarjeta, 0.95));
    let lado = (b[2] - b[0]).max(b[3] - b[1]).max(1e-3);
    let esc = f64::from(caja.ancho - 16.0 * e) / lado;
    let (ce, cn) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
    let a = |x: f64, y: f64| {
        (
            caja.x + caja.ancho / 2.0 + ((x - ce) * esc) as f32,
            caja.y + caja.alto / 2.0 - ((y - cn) * esc) as f32,
        )
    };
    for p in puntos.iter().take(4000) {
        let alfa = if st.e.se_ve(p) { 0.5 } else { 0.15 };
        g.circulo(a(p.este, p.norte), 1.4 * e, color(pal.texto, alfa));
    }
    let s = st.e.seccion_actual();
    let x = s.extremos(lado);
    g.empujar_recorte(rect(caja));
    g.linea(a(x[0], x[1]), a(x[2], x[3]), 2.0 * e, c(pal.acento));
    g.soltar_recorte();
    st.zonas.push((Zona::Visor(EnVisor::Trazar), caja));
}

/// La seccion en la planta (la de ahora o la que se traza).
pub(super) fn seccion_en_el_plano(
    g: &Pintor,
    st: &Ventana,
    pal: &Paleta,
    a: &dyn Fn(f64, f64) -> (f32, f32),
    raton: (f64, f64),
    e: f32,
) {
    if st.e.trazando_seccion {
        if let Some((e0, n0)) = st.e.inicio_de_seccion {
            g.polilinea_discontinua(&[a(e0, n0), a(raton.0, raton.1)], 2.0 * e, c(pal.acento));
            g.circulo(a(e0, n0), 4.0 * e, c(pal.acento));
        }
        return;
    }
    if let Some(s) = st.e.seccion.filter(|s| s.largo.is_some()) {
        let x = s.extremos(0.0);
        g.polilinea_discontinua(
            &[a(x[0], x[1]), a(x[2], x[3])],
            1.6 * e,
            color(pal.acento, 0.7),
        );
    }
}

// ------------------------------------------------------------ el satelite

/// **El fondo de satelite** debajo de la planta (si esta puesto y hay un
/// sistema), con el velo encima.
pub(super) fn satelite_debajo(g: &Pintor, st: &mut Ventana, p0: Caja) {
    if !st.satelite {
        return;
    }
    let Some(s) = super::sistema(st) else { return };
    let en = st.e.encuadre;
    let capa = st
        .capa
        .get_or_insert_with(|| crate::satelite::Capa::nueva(st.hwnd));
    let a_geo = |x: f64, y: f64| {
        let (e0, n0) = en.a_terreno(x as f32, y as f32);
        Some(s.a_geograficas(e0, n0))
    };
    let a_plano = |la: f64, lo: f64| Some(s.de_geograficas(la, lo));
    let v = crate::satelite::Vista {
        ancho: p0.ancho as u32,
        alto: p0.alto as u32,
        metros_por_pixel: 1.0 / en.escala,
        clave: s.id(),
        a_geo: &a_geo,
        a_plano: &a_plano,
    };
    let a = |x: f64, y: f64| {
        let (px, py) = en.a_pantalla(x, y);
        (px + p0.x, py + p0.y)
    };
    capa.pintar(g, &v, &a);
    if st.velo {
        g.rellenar(rect(p0), color(0x000000, crate::satelite::VELO));
    }
}

/// **El pie del satelite**, arriba a la derecha (como `PieDelSatelite` de
/// Android): el sistema (un clic lo cambia; «supuesta» si se dedujo), el
/// velo, la atribucion de la fuente (siempre que el fondo este puesto) y el
/// aviso sin red.
pub(super) fn satelite_pie(g: &Pintor, st: &mut Ventana, pal: &Paleta, e: f32) -> Option<[f32; 4]> {
    if !st.satelite || st.e.vista != Vista::Plano {
        return None;
    }
    let p0 = st.plano;
    let derecha = p0.derecha() - 10.0 * e;
    let mut y = p0.y + 12.0 * e;
    let mut izquierda = derecha;
    // El sistema y el velo, en una fila.
    let zona = st.t.t("civil-zona");
    let sistema = super::sistema(st)
        .map(|s| s.nombre(&zona))
        .unwrap_or_default();
    let sistema = match st.zona_auto {
        Some(_) if st.e.sistema_elegido().is_none() && st.e.leido.sistema.is_none() => {
            st.con("satelite-zona-supuesta", &[("sistema", sistema)])
        }
        _ => sistema,
    };
    let velo = st.t.t("satelite-velo");
    let wv = g.medir_texto(&velo, 12.0 * e).0 + 22.0 * e;
    let ws = g.medir_texto(&sistema, 12.0 * e).0 + 22.0 * e;
    let xv = derecha - wv;
    let puesto = st.velo;
    ficha(g, st, pal, xv, y, &velo, puesto, EnVisor::Velo, e);
    let xs = xv - 6.0 * e - ws;
    ficha(g, st, pal, xs, y, &sistema, false, EnVisor::Sistema, e);
    izquierda = izquierda.min(xs);
    y += 34.0 * e;
    let cristal = Color {
        a: 0.75,
        ..crate::lector::cristal()
    };
    let tam = 9.5 * e;
    let t = super::pintar::recortar(g, crate::satelite::ATRIBUCION, tam, p0.ancho * 0.6);
    let w = g.medir_texto(&t, tam).0 + 12.0 * e;
    let b = Caja::nueva(derecha - w, y, w, 16.0 * e);
    g.rellenar_redondeado(rect(b), 5.0 * e, cristal);
    g.texto(&t, b.x + 6.0 * e, b.y + 2.0 * e, tam, crate::lector::TEXTO);
    izquierda = izquierda.min(b.x);
    y = b.abajo() + 4.0 * e;
    let sin_red = st.capa.as_ref().is_some_and(crate::satelite::Capa::sin_red);
    if sin_red {
        let t = st.t.t("satelite-sin-red");
        let w = g.medir_texto(&t, 10.0 * e).0 + 12.0 * e;
        let r = Caja::nueva(derecha - w, y, w, 17.0 * e);
        g.rellenar_redondeado(rect(r), 5.0 * e, cristal);
        g.texto(&t, r.x + 6.0 * e, r.y + 2.0 * e, 10.0 * e, c(pal.aviso));
        izquierda = izquierda.min(r.x);
        y = r.abajo();
    }
    Some([izquierda - 4.0 * e, p0.y, p0.derecha(), y + 4.0 * e])
}

// ------------------------------------------------------------ los clics

/// Lo pulsado del visor.
pub(super) fn pulsar(st: &mut Ventana, z: EnVisor) {
    match z {
        EnVisor::Vista(v) => st.e.poner_vista(v),
        EnVisor::BorrarMedidas => st.e.borrar_medidas(),
        EnVisor::ColorCota => {
            st.e.color_por_cota = !st.e.color_por_cota;
            st.e.version += 1;
        }
        EnVisor::Leyenda => {
            st.e.leyenda_visible = Some(st.e.leyenda_visible != Some(true));
            st.e.version += 1;
        }
        EnVisor::Categoria(i) => {
            if let Some(k) = st.e.categorias().get(i).cloned() {
                st.e.alternar_categoria(&k);
            }
        }
        EnVisor::FiltroTodos | EnVisor::FiltroQuitar => st.e.quitar_filtro(),
        EnVisor::FiltroNinguno => st.e.ninguna_categoria(),
        EnVisor::FiltroChip => {
            st.e.leyenda_visible = Some(true);
            st.e.version += 1;
        }
        EnVisor::Velo => st.velo = !st.velo,
        EnVisor::Sistema => super::abrir_eleccion(st, super::QueSeElige::Sistema),
        EnVisor::Exag3d => {
            st.e.exageracion_3d = seccion::siguiente_exageracion(st.e.exageracion_3d)
        }
        EnVisor::ExagPerfil => {
            let v = seccion::siguiente_exageracion(st.e.exageracion_perfil);
            st.e.poner_exageracion_perfil(v);
        }
        EnVisor::Banda => {
            let i = seccion::BANDAS
                .iter()
                .position(|b| *b == st.e.banda)
                .unwrap_or(0);
            let b = seccion::BANDAS[(i + 1) % seccion::BANDAS.len()];
            st.e.poner_banda(b);
        }
        EnVisor::Trazar => {
            st.e.empezar_seccion();
            let t = st.t.t("puntos-trazar-ayuda");
            st.avisar(t);
        }
        EnVisor::Rueda => {
            let (dx, dy) = (st.raton.0 - st.rueda.0, st.raton.1 - st.rueda.1);
            if dx.abs() + dy.abs() > 2.0 {
                st.e.girar_seccion(seccion::azimut_de_la_rueda(dx, dy));
            }
        }
    }
}

/// **El boton del satelite**: apaga si estaba puesto; si no, lo pone con la
/// zona del archivo o la deducida (`pindesk_replanteo::zona`): sin la del
/// archivo, mira antes donde esta el PC (una vez, en un hilo: la ubicacion
/// de Windows puede tardar) y despues el pais y la zona horaria; si nada
/// vale, pregunta (y se recuerda en el archivo). Con coordenadas locales, lo
/// dice.
pub(super) fn alternar_satelite(st: &mut Ventana) {
    use pindesk_geom::civil::teselas::{Motivo, motivo};
    if st.satelite {
        st.satelite = false;
        if let Some(c) = st.capa.as_mut() {
            c.cancelar();
        }
        return;
    }
    let centro = super::centro_de_los_puntos(st);
    // Sin zona del archivo y sin haber mirado donde esta el PC: se mira
    // (va antes que el pais y la zona horaria), y se vuelve aqui al saberlo.
    if st.e.sistema_elegido().is_none()
        && st.e.leido.sistema.is_none()
        && super::pedir_ubicacion(st)
    {
        let t = st.t.t("satelite-buscando-zona");
        st.avisar(t);
        return;
    }
    match motivo(centro.0, centro.1, super::sistema(st).as_ref()) {
        None => st.satelite = true,
        Some(Motivo::Locales) => {
            let t = st.t.t("satelite-locales");
            st.avisar(t);
        }
        Some(Motivo::SinSistema) => {
            let t = st.t.t("satelite-sin-sistema");
            st.avisar(t);
            st.satelite_al_elegir = true;
            super::abrir_eleccion(st, super::QueSeElige::Sistema);
        }
    }
}

/// Un clic en la vista 3D: el punto mas cercano (para medir o elegir).
pub(super) fn clic_en_3d(st: &mut Ventana) {
    let r = 16.0 * st.escala;
    let cerca = st
        .en_pantalla_3d
        .iter()
        .map(|(i, q)| (*i, (q.0 - st.raton.0).hypot(q.1 - st.raton.1)))
        .filter(|(_, d)| *d <= r)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .and_then(|(i, _)| st.e.puntos().get(i).cloned());
    elegir_o_medir(st, cerca);
}

/// Un clic en el perfil: el punto mas cercano.
pub(super) fn clic_en_corte(st: &mut Ventana) {
    let (x, y) = (st.raton.0 - st.plano.x, st.raton.1 - st.plano.y);
    // Lo atenuado por el filtro no se toca.
    let ps: Vec<_> =
        st.e.proyectados()
            .into_iter()
            .filter(|q| st.e.se_ve(&q.punto))
            .collect();
    let cerca =
        st.e.encuadre_corte
            .cercano(&ps, x, y, 18.0 * st.escala)
            .map(|q| q.punto.clone());
    elegir_o_medir(st, cerca);
}

/// Elige `p` o, midiendo, lo añade a la cadena.
pub(super) fn elegir_o_medir(st: &mut Ventana, p: Option<Punto>) {
    match p {
        Some(p) if st.e.midiendo => st.e.medir_en(&p),
        Some(p) => st.e.tocar_punto(Some(&p)),
        None => {
            st.e.elegido = None;
            st.e.version += 1;
        }
    }
}
