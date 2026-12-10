//! **El perfil (la elevacion) en la ventana de replanteo** (Android 0.239,
//! `DibujoDelPerfil.kt` y el `PanelDelPerfil` de `ReplanteoActivity.kt`).
//!
//! - Debajo del plano, cuando hay uno abierto: el titulo y el sentido,
//!   invertir, la exageracion (1×, 2×, 5×, 10×, automatica) con la que se
//!   ve, el dibujo (la rueda acerca, arrastrar lo mueve, un clic en un punto
//!   lo elige tambien en el plano) y, a la derecha, el resumen y los tramos
//!   con el color de su pendiente. En «Más del perfil»: la imagen PNG, la
//!   tabla CSV y los colores por pendiente.
//! - En el plano: los tramos del perfil abierto con su color y la flecha del
//!   sentido, y los puntos que se van eligiendo, numerados.
//! - La ficha de una linea tocada en el plano (cada tramo con distancia,
//!   azimut, desnivel y pendiente, y «Ver perfil») y la barra de elegir
//!   puntos.
//!
//! Las cuentas estan en `pindesk_replanteo::perfil` y lo que viaja en el
//! avance (`lineas[].perfil`, `ajustes.perfil`).

use pindesk_render::letras::{Letra, SIN_PARTIR};
use pindesk_render::{Color, Pintor, RectF};
use pindesk_replanteo::cuentas;
use pindesk_replanteo::estado::Fuente;
use pindesk_replanteo::levantamiento::Trazada;
use pindesk_replanteo::perfil::{self as pf, Clase, Estado as EstadoTramo, Guardado, Perfil};
use pindesk_ui::dialogo::{Caja, Estado as EstadoBoton, Paleta};

use super::{EnElegir, EnFichaLinea, EnPerfil, Ventana, Zona};
use crate::dialogo_pintado::{self as pieza, color, rect};

fn c(rgb: u32) -> Color {
    color(rgb, 1.0)
}

fn mono() -> Letra<'static> {
    Letra::de("Consolas")
}

/// **Los colores del perfil** (RGB): el fondo y la tinta del tema, los de
/// cada pendiente y el del punto elegido (`DibujoDelPerfil.Colores`).
#[derive(Debug, Clone, Copy)]
pub(super) struct Colores {
    pub fondo: u32,
    pub tinta: u32,
    /// La opacidad de la malla sobre la tinta.
    pub malla: f32,
    pub suave: u32,
    pub moderada: u32,
    pub fuerte: u32,
    pub sin_z: u32,
    pub resaltado: u32,
}

impl Colores {
    pub(super) fn dia(fondo: u32, tinta: u32, resaltado: u32) -> Colores {
        Colores {
            fondo,
            tinta,
            malla: 0x2A as f32 / 255.0,
            suave: 0x2E7D32,
            moderada: 0xEF6C00,
            fuerte: 0xC62828,
            sin_z: 0x8A8A8A,
            resaltado,
        }
    }

    pub(super) fn noche(fondo: u32, tinta: u32, resaltado: u32) -> Colores {
        Colores {
            fondo,
            tinta,
            malla: 0x38 as f32 / 255.0,
            suave: 0x66BB6A,
            moderada: 0xFFB74D,
            fuerte: 0xEF5350,
            sin_z: 0x9E9E9E,
            resaltado,
        }
    }

    pub(super) fn de_paleta(pal: &Paleta) -> Colores {
        if pal.noche {
            Colores::noche(pal.tarjeta, pal.texto, pal.foco)
        } else {
            Colores::dia(pal.tarjeta, pal.texto, pal.foco)
        }
    }

    pub(super) fn de(&self, k: Clase) -> u32 {
        match k {
            Clase::Suave => self.suave,
            Clase::Moderada => self.moderada,
            Clase::Fuerte => self.fuerte,
            Clase::SinZ => self.sin_z,
        }
    }
}

/// Los margenes del dibujo (izquierda, arriba, derecha, abajo) para la escala
/// `d`: donde van las cotas y las progresivas.
pub(super) fn margenes(d: f32) -> [f32; 4] {
    [66.0 * d, 44.0 * d, 18.0 * d, 36.0 * d]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Alinear {
    Izquierda,
    Centro,
    Derecha,
}

/// Un rotulo con halo del fondo. `base`: su linea de base (como en Android).
#[allow(clippy::too_many_arguments)] // el pintor, el texto, el sitio y el estilo
fn rotulo(
    g: &Pintor,
    t: &str,
    x: f32,
    base: f32,
    tam: f32,
    tinta: u32,
    halo: u32,
    al: Alinear,
    d: f32,
) {
    let letra = pieza::negrita();
    let (w, _) = g.medir_con_letra(t, tam, SIN_PARTIR, &letra);
    let x0 = match al {
        Alinear::Izquierda => x,
        Alinear::Centro => x - w / 2.0,
        Alinear::Derecha => x - w,
    };
    g.texto_con_halo(
        t,
        x0,
        base - tam * 1.05,
        tam,
        &letra,
        c(tinta),
        c(halo),
        2.5 * d,
    );
}

/// **El dibujo del perfil** `p` en `caja` con el encuadre `enc` (ya con su
/// tamaño, en coordenadas de la caja): la malla de cotas (izquierda) y de
/// progresivas (abajo), el terreno relleno, cada tramo del color de su
/// pendiente con su % encima, cada punto con su nombre y cota, los sin Z con
/// una raya, el sentido arriba a la izquierda y la exageracion arriba a la
/// derecha. El mismo para la ventana y para la imagen PNG.
#[allow(clippy::too_many_arguments)] // lo mismo que `DibujoDelPerfil.pintar`
pub(super) fn lienzo(
    g: &Pintor,
    caja: Caja,
    p: &Perfil,
    enc: &pf::Encuadre,
    gu: &Guardado,
    k: &Colores,
    d: f32,
    resaltado: Option<&str>,
    sentido: &str,
    vertical: &str,
    sin_z: &str,
) {
    let (ox, oy) = (caja.x, caja.y);
    let m = margenes(d);
    let (izq, arr) = (ox + m[0], oy + m[1]);
    let (der, aba) = (ox + enc.ancho - m[2], oy + enc.alto - m[3]);
    let ex = |prog: f64| ox + enc.x(prog);
    let ey = |z: f64| oy + enc.y(z);
    g.rellenar(rect(caja), c(k.fondo));

    // La malla: cotas en horizontal, progresivas en vertical, con sus
    // valores fuera.
    let malla = color(k.tinta, k.malla);
    let paso_z = cuentas::paso_de_malla(f64::from(46.0 * d) / (enc.escala * enc.exageracion));
    let dec_z = if paso_z >= 1.0 {
        0
    } else if paso_z >= 0.1 {
        1
    } else {
        2
    };
    let mut z = (enc.cota(aba - oy) / paso_z).floor() * paso_z;
    let tope = enc.cota(arr - oy);
    let mut vueltas = 0;
    while z <= tope && vueltas < 400 {
        vueltas += 1;
        let y = ey(z);
        if (arr..=aba).contains(&y) {
            g.linea((izq, y), (der, y), d, malla);
            rotulo(
                g,
                &cuentas::metros(z, dec_z),
                izq - 5.0 * d,
                y + 4.0 * d,
                11.0 * d,
                k.tinta,
                k.fondo,
                Alinear::Derecha,
                d,
            );
        }
        z += paso_z;
    }
    let paso_x = cuentas::paso_de_malla(f64::from(92.0 * d) / enc.escala);
    let dec_x = if paso_x >= 1.0 { 0 } else { 2 };
    let mut x = (enc.progresiva(izq - ox) / paso_x).floor() * paso_x;
    let tope = enc.progresiva(der - ox);
    vueltas = 0;
    while x <= tope && vueltas < 400 {
        vueltas += 1;
        let sx = ex(x);
        if (izq..=der).contains(&sx) {
            g.linea((sx, arr), (sx, aba), d, malla);
            rotulo(
                g,
                &pf::progresiva(x, dec_x),
                sx,
                aba + 16.0 * d,
                11.0 * d,
                k.tinta,
                k.fondo,
                Alinear::Centro,
                d,
            );
        }
        x += paso_x;
    }
    g.linea((izq, aba), (der, aba), 1.5 * d, c(k.tinta));
    g.linea((izq, arr), (izq, aba), 1.5 * d, c(k.tinta));

    g.empujar_recorte(RectF {
        x: izq,
        y: arr - 30.0 * d,
        ancho: (der - izq).max(1.0),
        alto: (aba - arr + 30.0 * d).max(1.0),
    });
    // El terreno, relleno hasta abajo, por trozos seguidos con Z.
    for t in p.trozos_con_z() {
        if t.len() < 2 {
            continue;
        }
        let mut v = vec![(ex(t[0].progresiva), aba)];
        v.extend(
            t.iter()
                .map(|q| (ex(q.progresiva), ey(q.cota().unwrap_or(0.0)))),
        );
        v.push((ex(t[t.len() - 1].progresiva), aba));
        g.poligono(&v, color(k.tinta, 0x16 as f32 / 255.0));
    }
    // Los sin Z: una raya de arriba abajo.
    for v in p.vertices.iter().filter(|v| v.cota().is_none()) {
        let sx = ex(v.progresiva);
        g.polilinea_discontinua(&[(sx, arr), (sx, aba)], 1.5 * d, c(k.sin_z));
    }
    // Los tramos, del color de su pendiente.
    let extremos = |t: &pf::Tramo| {
        (
            (ex(t.desde.progresiva), ey(t.desde.cota().unwrap_or(0.0))),
            (ex(t.hasta.progresiva), ey(t.hasta.cota().unwrap_or(0.0))),
        )
    };
    for t in p.tramos.iter().filter(|t| t.estado != EstadoTramo::SinZ) {
        let (a, b) = extremos(t);
        g.linea(a, b, 7.5 * d, c(k.fondo));
        g.linea(a, b, 4.0 * d, c(k.de(pf::clase(t, gu))));
    }
    g.soltar_recorte();

    // Los rotulos de los tramos: la pendiente encima del medio (y la
    // distancia si cabe).
    for t in p.tramos.iter().filter(|t| t.estado != EstadoTramo::SinZ) {
        let (a, b) = extremos(t);
        let (mx, my) = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        if mx < izq || mx > der || my < arr - 20.0 * d || my > aba {
            continue;
        }
        let largo = (b.0 - a.0).hypot(b.1 - a.1);
        let Some(pt) = pf::texto_del_tramo(t, 2) else {
            continue;
        };
        if largo > 58.0 * d || t.estado == EstadoTramo::Vertical {
            rotulo(
                g,
                &pt,
                mx,
                my - 9.0 * d,
                12.5 * d,
                k.de(pf::clase(t, gu)),
                k.fondo,
                Alinear::Centro,
                d,
            );
        }
        if largo > 120.0 * d {
            rotulo(
                g,
                &format!("{} m", cuentas::metros(t.horizontal, 2)),
                mx,
                my + 17.0 * d,
                10.5 * d,
                k.tinta,
                k.fondo,
                Alinear::Centro,
                d,
            );
        }
    }
    // Los puntos.
    let ultimo = p.vertices.len().saturating_sub(1);
    for v in &p.vertices {
        let sx = ex(v.progresiva);
        if sx < izq - 8.0 * d || sx > der + 8.0 * d {
            continue;
        }
        let sy = v.cota().map(ey).unwrap_or(oy + enc.alto / 2.0);
        let elegido = resaltado == Some(v.punto.nombre.as_str());
        if elegido {
            g.circulo((sx, sy), 13.0 * d, color(k.resaltado, 0.25));
            g.anillo((sx, sy), 13.0 * d, 3.0 * d, c(k.resaltado));
        }
        if v.cota().is_none() {
            g.circulo((sx, sy), 6.0 * d, c(k.fondo));
            g.anillo((sx, sy), 5.0 * d, 2.0 * d, c(k.sin_z));
            rotulo(
                g,
                &format!("{} · {sin_z}", v.punto.nombre),
                sx + 8.0 * d,
                sy - 8.0 * d,
                12.0 * d,
                k.sin_z,
                k.fondo,
                Alinear::Izquierda,
                d,
            );
            continue;
        }
        if sy < arr - 20.0 * d || sy > aba + 8.0 * d {
            continue;
        }
        g.circulo((sx, sy), 7.0 * d, c(k.fondo));
        g.circulo(
            (sx, sy),
            5.0 * d,
            c(if elegido { k.resaltado } else { k.tinta }),
        );
        // Cerrada: el ultimo es el primero otra vez, sin repetir el rotulo.
        if p.cerrada && v.indice == ultimo {
            continue;
        }
        let cota = v
            .punto
            .texto_cota
            .clone()
            .unwrap_or_else(|| cuentas::metros(v.cota().unwrap_or(0.0), 3));
        rotulo(
            g,
            &v.punto.nombre,
            sx,
            sy - 24.0 * d,
            13.0 * d,
            if elegido { k.resaltado } else { k.tinta },
            k.fondo,
            Alinear::Centro,
            d,
        );
        rotulo(
            g,
            &cota,
            sx,
            sy - 11.0 * d,
            10.5 * d,
            k.tinta,
            k.fondo,
            Alinear::Centro,
            d,
        );
    }

    // El sentido (con su flecha) y la exageracion.
    let w = g
        .medir_con_letra(sentido, 13.0 * d, SIN_PARTIR, &pieza::negrita())
        .0;
    rotulo(
        g,
        sentido,
        izq,
        oy + 18.0 * d,
        13.0 * d,
        k.tinta,
        k.fondo,
        Alinear::Izquierda,
        d,
    );
    let (fx0, fy) = (izq + w + 8.0 * d, oy + 12.5 * d);
    let fx1 = fx0 + 34.0 * d;
    g.linea((fx0, fy), (fx1, fy), 2.5 * d, c(k.tinta));
    g.poligono(
        &[
            (fx1 + 2.0 * d, fy),
            (fx1 - 7.0 * d, fy - 6.0 * d),
            (fx1 - 7.0 * d, fy + 6.0 * d),
        ],
        c(k.tinta),
    );
    rotulo(
        g,
        vertical,
        ox + enc.ancho - m[2],
        oy + 18.0 * d,
        13.0 * d,
        k.tinta,
        k.fondo,
        Alinear::Derecha,
        d,
    );
}

// ------------------------------------------------------------ los textos

/// «V ×5» o «V ×10 (auto)».
pub(super) fn texto_vertical(st: &Ventana, v: f64, auto: bool) -> String {
    st.con(
        if auto {
            "perfil-vertical-auto"
        } else {
            "perfil-vertical"
        },
        &[("valor", pf::texto_de_exageracion(v))],
    )
}

/// **El resumen de un perfil**: longitudes, desnivel, pendientes media y
/// total, cotas maxima y minima, y la leyenda de los colores.
pub(super) fn resumen(st: &Ventana, p: &Perfil, gu: &Guardado) -> Vec<String> {
    let dec = st.e.decimales();
    let m = |v: f64| cuentas::metros(v, dec);
    let sin_z = p.planta_sin_z();
    let mut l1 = vec![st.con("perfil-planta", &[("largo", m(p.planta()))])];
    l1.push(if sin_z > 0.0 {
        st.con(
            "perfil-real-sin-z",
            &[("largo", m(p.real())), ("sinz", m(sin_z))],
        )
    } else {
        st.con("perfil-real", &[("largo", m(p.real()))])
    });
    if let Some(dz) = p.desnivel() {
        l1.push(st.con(
            "perfil-desnivel",
            &[("desnivel", cuentas::con_signo(dz, dec))],
        ));
    }
    let mut l2 = Vec::new();
    if let Some(x) = p.media() {
        l2.push(st.con(
            "perfil-media",
            &[("pendiente", pf::texto_de_pendiente(x, 2))],
        ));
    }
    if let Some(x) = p.total() {
        l2.push(st.con(
            "perfil-total",
            &[("pendiente", pf::texto_de_pendiente(x, 2))],
        ));
    }
    let cota = |v: &pf::Vertice| {
        v.punto
            .texto_cota
            .clone()
            .unwrap_or_else(|| m(v.cota().unwrap_or(0.0)))
    };
    let mut l3 = Vec::new();
    if let Some(v) = p.maxima() {
        l3.push(st.con(
            "perfil-maxima",
            &[("cota", cota(v)), ("punto", v.punto.nombre.clone())],
        ));
    }
    if let Some(v) = p.minima() {
        l3.push(st.con(
            "perfil-minima",
            &[("cota", cota(v)), ("punto", v.punto.nombre.clone())],
        ));
    }
    if p.con_cota().len() >= 2 {
        l3.push(st.con(
            "perfil-subida",
            &[("sube", m(p.subida())), ("baja", m(-p.bajada()))],
        ));
    }
    let l4 = leyenda(st, gu.suave, gu.fuerte);
    [l1.join(" · "), l2.join(" · "), l3.join(" · "), l4]
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect()
}

/// «Suave < 5 % · moderada · fuerte ≥ 10 %».
pub(super) fn leyenda(st: &Ventana, suave: f64, fuerte: f64) -> String {
    st.con(
        "perfil-leyenda",
        &[
            ("suave", pf::texto_de_umbral(suave)),
            ("fuerte", pf::texto_de_umbral(fuerte)),
        ],
    )
}

/// Un tramo en una linea, con los textos en el idioma de la app.
pub(super) fn texto_de_tramo(st: &Ventana, t: &pf::Tramo) -> String {
    pf::texto_de_tramo(
        t,
        st.e.decimales(),
        &st.t.t("perfil-sin-z"),
        &st.t.t("perfil-vertical-tramo"),
    )
}

/// El nombre de lo exportado: «<archivo>-perfil-<titulo>».
pub(super) fn nombre_del_perfil(st: &Ventana) -> String {
    let base = st
        .nombre
        .rsplit_once('.')
        .map(|(b, _)| b.to_string())
        .unwrap_or_else(|| st.nombre.clone());
    let titulo: String =
        st.e.titulo_de(st.e.perfil.as_ref())
            .chars()
            .filter(|c| c.is_alphanumeric() || "-_".contains(*c))
            .take(40)
            .collect();
    format!("{base}-perfil-{titulo}")
}

// ------------------------------------------------------------ el panel

fn estado_de(st: &Ventana, z: Zona) -> EstadoBoton {
    EstadoBoton::de(false, st.pulsado == Some(z), st.encima == Some(z))
}

/// Un boton cuadrado con un icono (`encima`: el velo de pasar el raton).
fn boton_icono(
    g: &Pintor,
    st: &mut Ventana,
    pal: &Paleta,
    caja: Caja,
    icono: &pindesk_render::icono::Icono,
    z: Zona,
    e: f32,
) {
    if st.encima == Some(z) {
        g.rellenar_redondeado(rect(caja), 8.0 * e, color(pal.texto, 0.08));
    }
    g.icono(icono, rect(caja.crecer(-6.0 * e)), c(pal.texto));
    st.zonas.push((z, caja));
}

/// **El panel del perfil abierto**, en `st.perfil_caja` (debajo del plano).
pub(super) fn panel(g: &Pintor, st: &mut Ventana, pal: &Paleta, e: f32) {
    let caja = st.perfil_caja;
    g.rellenar(rect(caja), c(pal.tarjeta));
    g.rellenar(
        RectF {
            x: caja.x,
            y: caja.y,
            ancho: caja.ancho,
            alto: e.max(1.0),
        },
        c(pal.filete),
    );
    st.zonas.push((Zona::Nada, caja));
    let fuente = st.e.perfil.clone();
    let p = st.e.perfil_actual();
    let gu = st.e.guardado_del_perfil();
    let x = caja.x + 14.0 * e;
    // Arriba a la derecha: cerrar, «Más del perfil» e invertir.
    let mut bx = caja.derecha() - 10.0 * e - 32.0 * e;
    let by = caja.y + 8.0 * e;
    boton_icono(
        g,
        st,
        pal,
        Caja::nueva(bx, by, 32.0 * e, 32.0 * e),
        &pindesk_render::icono::material::CLOSE,
        Zona::Perfil(EnPerfil::Cerrar),
        e,
    );
    if p.is_some() {
        let r = format!("{} ▾", st.t.t("perfil-mas"));
        let a = g.medir_texto(&r, pindesk_ui::dialogo::LETRA_BOTON * e).0 + 26.0 * e;
        bx -= a + 8.0 * e;
        let b = Caja::nueva(bx, by, a, 32.0 * e);
        let z = Zona::Perfil(EnPerfil::Mas);
        pieza::boton(g, pal, b, &r, false, estado_de(st, z), false, e, None);
        st.zonas.push((z, b));
        let r = st.t.t("perfil-invertir");
        let a = g.medir_texto(&r, pindesk_ui::dialogo::LETRA_BOTON * e).0 + 26.0 * e;
        bx -= a + 8.0 * e;
        let b = Caja::nueva(bx, by, a, 32.0 * e);
        let z = Zona::Perfil(EnPerfil::Invertir);
        pieza::boton(g, pal, b, &r, false, estado_de(st, z), false, e, None);
        st.zonas.push((z, b));
    }
    let titulo = format!(
        "{} · {}",
        st.t.t("perfil-titulo"),
        st.e.titulo_de(fuente.as_ref())
    );
    let an = (bx - x - 10.0 * e).max(40.0 * e);
    g.texto_con_letra(
        &super::pintar::recortar(g, &titulo, 15.0 * e, an),
        x,
        caja.y + 8.0 * e,
        15.0 * e,
        SIN_PARTIR,
        &pieza::negrita(),
        c(pal.texto),
    );
    let Some(p) = p else {
        let t = st.t.t("perfil-sin-puntos");
        let (tw, _) = g.medir_texto(&t, 15.0 * e);
        g.texto(
            &t,
            caja.x + (caja.ancho - tw) / 2.0,
            caja.y + caja.alto / 2.0,
            15.0 * e,
            c(pal.tenue),
        );
        return;
    };
    g.texto(
        &pf::sentido(&p),
        x,
        caja.y + 28.0 * e,
        12.5 * e,
        c(pal.tenue),
    );
    // La exageracion: un clic cada una, y la que se ve (la automatica,
    // calculada como la del dibujo).
    let fila = caja.y + 50.0 * e;
    let mut cx = x;
    for i in 0..=pf::EXAGERACIONES.len() {
        let v = pf::EXAGERACIONES.get(i).copied().unwrap_or(pf::AUTO);
        let t = if v == pf::AUTO {
            st.t.t("perfil-auto")
        } else {
            pf::texto_de_exageracion(v)
        };
        let w = g.medir_texto(&t, 13.0 * e).0 + 22.0 * e;
        let b = Caja::nueva(cx, fila, w, 26.0 * e);
        let activa = gu.exageracion == v;
        let z = Zona::Perfil(EnPerfil::Exag(i));
        if activa {
            g.rellenar_redondeado(rect(b), 13.0 * e, c(pal.acento));
        } else {
            // El borde: el redondeado del color del borde y, dentro, el fondo.
            g.rellenar_redondeado(rect(b), 13.0 * e, c(pal.campo_borde));
            g.rellenar_redondeado(rect(b.crecer(-e.max(1.0))), 12.0 * e, c(pal.tarjeta));
            if st.encima == Some(z) {
                g.rellenar_redondeado(rect(b), 13.0 * e, color(pal.texto, 0.06));
            }
        }
        pieza::centrado(
            g,
            &t,
            b,
            b.y + 5.0 * e,
            13.0 * e,
            Some(&pieza::negrita()),
            c(if activa { pal.sobre_acento } else { pal.texto }),
        );
        st.zonas.push((z, b));
        cx += w + 6.0 * e;
    }
    // El dibujo a la izquierda y el resumen con los tramos a la derecha.
    let arriba = fila + 34.0 * e;
    let alto = (caja.abajo() - arriba - 6.0 * e).max(60.0 * e);
    let lado = (caja.ancho * 0.34).clamp(220.0 * e, 380.0 * e);
    let lienzo_c = Caja::nueva(caja.x, arriba, (caja.ancho - lado).max(120.0 * e), alto);
    st.lienzo = lienzo_c;
    let m = margenes(e);
    {
        let en = &mut st.e.encuadre_perfil;
        if en.ancho != lienzo_c.ancho || en.alto != lienzo_c.alto {
            en.ancho = lienzo_c.ancho;
            en.alto = lienzo_c.alto;
            en.listo = false;
        }
        if !en.listo {
            en.encuadrar(&p, gu.exageracion, m);
        }
    }
    let enc = st.e.encuadre_perfil;
    let vertical = texto_vertical(st, enc.exageracion, gu.exageracion == pf::AUTO);
    let tv = g
        .medir_con_letra(&vertical, 13.0 * e, SIN_PARTIR, &mono())
        .0;
    g.texto_con_letra(
        &vertical,
        lienzo_c.derecha() - m[2] - tv,
        fila + 4.0 * e,
        13.0 * e,
        SIN_PARTIR,
        &mono(),
        c(pal.texto),
    );
    let k = Colores::de_paleta(pal);
    let sin_z = st.t.t("perfil-sin-z");
    g.empujar_recorte(rect(lienzo_c));
    lienzo(
        g,
        lienzo_c,
        &p,
        &enc,
        &gu,
        &k,
        e,
        st.e.elegido.as_deref(),
        &pf::sentido(&p),
        &vertical,
        &sin_z,
    );
    g.soltar_recorte();
    st.zonas.push((Zona::Lienzo, lienzo_c));

    // El resumen y los tramos (la rueda los recorre).
    let col = Caja::nueva(lienzo_c.derecha() + 12.0 * e, arriba, lado - 24.0 * e, alto);
    st.zonas.push((Zona::ResumenPerfil, col));
    g.empujar_recorte(rect(col));
    let lineas = resumen(st, &p, &gu);
    let fila_t = 18.0 * e;
    let total = (lineas.len() as f32 * 2.0 + 1.5 + p.tramos.len() as f32) * fila_t;
    st.alto_resumen = (total - col.alto).max(0.0);
    st.desplazado_resumen = st.desplazado_resumen.clamp(0.0, st.alto_resumen);
    let mut y = col.y - st.desplazado_resumen;
    for l in &lineas {
        let (_, h) = g.medir_texto_ajustado(l, 12.0 * e, col.ancho);
        g.texto_ajustado(l, col.x, y, 12.0 * e, col.ancho, c(pal.texto));
        y += h.max(fila_t) + 4.0 * e;
    }
    y += 4.0 * e;
    g.texto_con_letra(
        &st.t.t("perfil-tramos"),
        col.x,
        y,
        13.0 * e,
        SIN_PARTIR,
        &pieza::negrita(),
        c(pal.texto),
    );
    y += fila_t + 4.0 * e;
    for (i, t) in p.tramos.iter().enumerate() {
        let f = Caja::nueva(col.x, y, col.ancho, fila_t);
        y += fila_t;
        if f.abajo() < col.y || f.y > col.abajo() {
            continue;
        }
        let z = Zona::Perfil(EnPerfil::Tramo(i));
        if st.encima == Some(z) {
            g.rellenar(rect(f), color(pal.texto, 0.06));
        }
        let texto = texto_de_tramo(st, t);
        g.texto_con_letra(
            &super::pintar::recortar(g, &texto, 11.5 * e, col.ancho),
            f.x,
            f.y + 2.0 * e,
            11.5 * e,
            SIN_PARTIR,
            &mono(),
            c(k.de(pf::clase(t, &gu))),
        );
        st.zonas.push((z, f));
    }
    g.soltar_recorte();
}

// ------------------------------------------------------------ en el plano

/// El perfil abierto tambien en el plano: sus tramos del color de su
/// pendiente, con la flecha del sentido; y los puntos que se van eligiendo,
/// numerados. Dentro del recorte del plano.
pub(super) fn en_el_plano(g: &Pintor, st: &Ventana, pal: &Paleta, e: f32) {
    let p0 = st.plano;
    let en = st.e.encuadre;
    let a = |q: &pindesk_replanteo::puntos::Punto| {
        let (x, y) = en.de_punto(q);
        (x + p0.x, y + p0.y)
    };
    let fondo = pindesk_ui::aurora::mezclar(pal.texto, 0.035, pal.tarjeta);
    if let Some(nombres) = &st.e.eligiendo {
        let ps: Vec<(f32, f32)> = nombres
            .iter()
            .filter_map(|n| st.e.punto(n))
            .map(a)
            .collect();
        g.polilinea_discontinua(&ps, 3.0 * e, c(pal.foco));
        for (i, q) in ps.iter().enumerate() {
            g.texto_con_halo(
                &(i + 1).to_string(),
                q.0 - 16.0 * e,
                q.1 + 6.0 * e,
                14.0 * e,
                &pieza::negrita(),
                c(pal.foco),
                c(fondo),
                3.0 * e,
            );
        }
    }
    let Some(p) = st.e.perfil_actual() else {
        return;
    };
    let gu = st.e.guardado_del_perfil();
    let k = Colores::de_paleta(pal);
    for t in &p.tramos {
        let (pa, pb) = (a(&t.desde.punto), a(&t.hasta.punto));
        let col = c(k.de(pf::clase(t, &gu)));
        g.linea(pa, pb, 9.0 * e, c(fondo));
        if t.estado == EstadoTramo::SinZ {
            g.polilinea_discontinua(&[pa, pb], 5.0 * e, col);
        } else {
            g.linea(pa, pb, 5.0 * e, col);
        }
        let (dx, dy) = (pb.0 - pa.0, pb.1 - pa.1);
        let largo = dx.hypot(dy);
        if largo > 46.0 * e {
            // La flecha del sentido, en el medio del tramo.
            let (ux, uy) = (dx / largo, dy / largo);
            let (mx, my) = ((pa.0 + pb.0) / 2.0, (pa.1 + pb.1) / 2.0);
            let (nx, ny) = (-uy, ux);
            let s = 7.0 * e;
            g.poligono(
                &[
                    (mx + ux * 9.0 * e, my + uy * 9.0 * e),
                    (mx - ux * s + nx * s, my - uy * s + ny * s),
                    (mx - ux * s - nx * s, my - uy * s - ny * s),
                ],
                col,
            );
        }
        if largo > 120.0 * e
            && let Some(t) = pf::texto_del_tramo(t, 2)
        {
            let tam = 12.0 * e;
            let w = g.medir_texto(&t, tam).0;
            g.texto_con_halo(
                &t,
                (pa.0 + pb.0) / 2.0 - w / 2.0,
                (pa.1 + pb.1) / 2.0 + 8.0 * e,
                tam,
                &pieza::negrita(),
                col,
                c(fondo),
                3.0 * e,
            );
        }
    }
}

/// Mientras se eligen puntos para un perfil: cuantos, deshacer, cancelar y
/// «Perfil de estos puntos».
pub(super) fn barra_de_elegir(g: &Pintor, st: &mut Ventana, pal: &Paleta, e: f32) {
    let p0 = st.plano;
    let n = st.e.eligiendo.clone().unwrap_or_default();
    let t = if n.is_empty() {
        st.t.t("perfil-toca-puntos")
    } else {
        format!(
            "{} · {}",
            st.con("perfil-elegidos", &[("n", n.len().to_string())]),
            n.join(" – ")
        )
    };
    // Arriba: abajo van las vistas y lo de cada vista.
    let ancho = (p0.ancho - 40.0 * e).min(720.0 * e);
    let caja = Caja::nueva(
        p0.x + (p0.ancho - ancho) / 2.0,
        p0.y + 12.0 * e,
        ancho,
        60.0 * e,
    );
    pieza::tarjeta(g, pal, caja, e);
    st.zonas.push((Zona::Nada, caja));
    let mut x = caja.derecha() - 12.0 * e;
    for (l, clave, primario, vale) in [
        (EnElegir::DeEstos, "perfil-de-puntos", true, n.len() >= 2),
        (EnElegir::Cancelar, "levantamiento-cancelar", false, true),
        (
            EnElegir::Deshacer,
            "levantamiento-deshacer",
            false,
            !n.is_empty(),
        ),
    ] {
        let r = st.t.t(clave);
        let a = g.medir_texto(&r, pindesk_ui::dialogo::LETRA_BOTON * e).0 + 26.0 * e;
        x -= a;
        let b = Caja::nueva(x, caja.y + 14.0 * e, a, 32.0 * e);
        let z = Zona::Elegir(l);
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
    g.texto_con_letra(
        &super::pintar::recortar(g, &t, 14.0 * e, (x - caja.x - 24.0 * e).max(40.0 * e)),
        caja.x + 16.0 * e,
        caja.y + 20.0 * e,
        14.0 * e,
        SIN_PARTIR,
        &pieza::negrita(),
        c(pal.texto),
    );
}

/// **La ficha de una linea tocada en el plano**: su nombre, su largo, cada
/// tramo con distancia, azimut, desnivel y pendiente, y «Ver perfil».
/// Devuelve hasta donde llega.
#[allow(clippy::too_many_arguments)] // el pintor, la ventana, la linea y su caja
pub(super) fn ficha_de_linea(
    g: &Pintor,
    st: &mut Ventana,
    pal: &Paleta,
    l: &Trazada,
    x: f32,
    mut y: f32,
    ancho: f32,
    e: f32,
) -> f32 {
    let cerrar = Caja::nueva(x + ancho - 30.0 * e, y - 4.0 * e, 30.0 * e, 30.0 * e);
    boton_icono(
        g,
        st,
        pal,
        cerrar,
        &pindesk_render::icono::material::CLOSE,
        Zona::FichaLinea(EnFichaLinea::Cerrar),
        e,
    );
    let titulo = st.e.titulo_de(Some(&Fuente::DeLinea(l.id.clone())));
    g.texto_con_letra(
        &super::pintar::recortar(g, &titulo, 17.0 * e, ancho - 36.0 * e),
        x,
        y,
        17.0 * e,
        SIN_PARTIR,
        &pieza::negrita(),
        c(pal.texto),
    );
    y += 26.0 * e;
    g.texto_con_letra(
        &super::pintar::texto_de_linea(st, l),
        x,
        y,
        13.5 * e,
        SIN_PARTIR,
        &mono(),
        c(pal.tenue),
    );
    y += 22.0 * e;
    let perfil = l.perfil();
    let gu = st.e.guardado_de(Some(&Fuente::DeLinea(l.id.clone())));
    let k = Colores::de_paleta(pal);
    const MAX: usize = 8;
    for t in perfil.tramos.iter().take(MAX) {
        let texto = texto_de_tramo(st, t);
        g.texto_con_letra(
            &super::pintar::recortar(g, &texto, 11.5 * e, ancho),
            x,
            y,
            11.5 * e,
            SIN_PARTIR,
            &mono(),
            c(k.de(pf::clase(t, &gu))),
        );
        y += 17.0 * e;
    }
    if perfil.tramos.len() > MAX {
        g.texto("…", x, y, 11.5 * e, c(pal.tenue));
        y += 17.0 * e;
    }
    y += 6.0 * e;
    let b = Caja::nueva(x, y, ancho, 34.0 * e);
    let z = Zona::FichaLinea(EnFichaLinea::VerPerfil);
    pieza::boton(
        g,
        pal,
        b,
        &st.t.t("perfil-ver"),
        true,
        estado_de(st, z),
        false,
        e,
        None,
    );
    st.zonas.push((z, b));
    y + 34.0 * e
}

// ------------------------------------------------------------ la imagen

/// **La imagen para compartir**: el perfil abierto en 2400 × 1500 pixeles
/// (con los colores de dia, que se leen en cualquier pantalla) y debajo una
/// banda con el titulo y el resumen. `None` si no hay perfil o la GPU falla.
pub(super) fn png(recursos: &crate::overlay::Recursos, st: &Ventana) -> Option<Vec<u8>> {
    use pindesk_render::fuera_de_pantalla::FueraDePantalla;
    let p = st.e.perfil_actual()?;
    let gu = st.e.guardado_del_perfil();
    let (ancho, alto, d) = (2400u32, 1500u32, 3.0f32);
    let lineas = resumen(st, &p, &gu);
    let titulo = format!(
        "{} · {} · {}",
        st.t.t("perfil-titulo"),
        st.e.titulo_de(st.e.perfil.as_ref()),
        st.nombre
    );
    let banda = (lineas.len() + 1) as f32 * 20.0 * d + 24.0 * d;
    let arriba = alto as f32 - banda;
    let mut enc = pf::Encuadre {
        ancho: ancho as f32,
        alto: arriba,
        ..Default::default()
    };
    enc.encuadrar(&p, gu.exageracion, margenes(d));
    let vertical = texto_vertical(st, enc.exageracion, gu.exageracion == pf::AUTO);
    let sentido = pf::sentido(&p);
    let sin_z = st.t.t("perfil-sin-z");
    let k = Colores::dia(0xFFFFFF, 0x1B1B1F, 0x1565C0);
    let motor = recursos.motor();
    let destino = FueraDePantalla::nuevo(&motor, &recursos.d3d(), ancho, alto).ok()?;
    motor
        .dibujar(&destino.destino, |g: &Pintor| {
            g.limpiar(c(k.fondo));
            let caja = Caja::nueva(0.0, 0.0, ancho as f32, arriba);
            g.empujar_recorte(rect(caja));
            lienzo(
                g, caja, &p, &enc, &gu, &k, d, None, &sentido, &vertical, &sin_z,
            );
            g.soltar_recorte();
            let mut y = arriba + 10.0 * d;
            g.texto_con_letra(
                &titulo,
                18.0 * d,
                y,
                17.0 * d,
                SIN_PARTIR,
                &pieza::negrita(),
                c(k.tinta),
            );
            y += 6.0 * d;
            for l in &lineas {
                y += 20.0 * d;
                g.texto(l, 18.0 * d, y, 14.0 * d, c(k.tinta));
            }
        })
        .ok()?;
    destino.esperar_gpu().ok()?;
    let (w, h, pixeles) = destino.leer_rgba().ok()?;
    pindesk_codec::imagen::codificar_png(&pindesk_codec::imagen::ImagenRgba {
        ancho: w,
        alto: h,
        pixeles,
    })
    .ok()
}
