//! **Las piezas pintadas de los dialogos** (15-nov-2026): la tarjeta con su
//! sombra, los botones principal y secundario con sus estados, el anillo
//! del foco, el interruptor y el circulito de espera. Son el lenguaje de
//! `pindesk_ui::dialogo` (medidas y colores) llevado a `pindesk_render`.
//!
//! Las estreno el dialogo de la contrasena de un archivo (`pedir_clave`);
//! estan aparte para que cualquier otro cuadro de la app (la ventana de
//! entrar, la hoja «Funcion Pro») pinte igual sin copiarlas.

#![forbid(unsafe_code)]

use pindesk_render::letras::{Letra, SIN_PARTIR};
use pindesk_render::{Color, Pintor, RectF};
use pindesk_ui::dialogo::{self, Caja, Estado, Paleta};

/// La letra de la interfaz.
pub const FAMILIA: &str = "Segoe UI";

/// La negrita de la interfaz (titulos).
pub fn negrita() -> Letra<'static> {
    Letra {
        negrita: true,
        ..Letra::de(FAMILIA)
    }
}

/// `0xRRGGBB` con su alfa.
pub fn color(rgb: u32, alfa: f32) -> Color {
    let c = |s: u32| ((rgb >> s) & 0xff) as f32 / 255.0;
    Color {
        r: c(16),
        g: c(8),
        b: c(0),
        a: alfa.clamp(0.0, 1.0),
    }
}

pub fn rect(c: Caja) -> RectF {
    RectF {
        x: c.x,
        y: c.y,
        ancho: c.ancho,
        alto: c.alto,
    }
}

/// Un redondeado con su filete de `grosor` por dentro (el filete es el
/// redondeado de fuera y el relleno el de dentro, que asi sale nitido).
pub fn con_filete(p: &Pintor, c: Caja, radio: f32, fondo: Color, filete: Color, grosor: f32) {
    p.rellenar_redondeado(rect(c), radio, filete);
    p.rellenar_redondeado(rect(c.crecer(-grosor)), (radio - grosor).max(0.0), fondo);
}

/// **La tarjeta del dialogo**: su sombra suave en el hueco de alrededor,
/// el papel y su filete.
pub fn tarjeta(p: &Pintor, pal: &Paleta, c: Caja, escala: f32) {
    let radio = dialogo::RADIO_TARJETA * escala;
    for (crece, baja, alfa) in dialogo::capas_de_sombra(dialogo::SOMBRA * escala, pal.sombra()) {
        p.rellenar_redondeado(
            rect(c.crecer(crece).mover(0.0, baja)),
            radio + crece,
            color(0x000000, alfa),
        );
    }
    con_filete(
        p,
        c,
        radio,
        color(pal.tarjeta, 1.0),
        color(pal.filete, 1.0),
        escala.max(1.0),
    );
}

/// **El anillo del foco de teclado** alrededor de `c` (de radio `radio`).
pub fn anillo_de_foco(p: &Pintor, pal: &Paleta, c: Caja, radio: f32, escala: f32) {
    let grosor = dialogo::FOCO_GROSOR * escala;
    let fuera = (dialogo::FOCO_SEPARACION + dialogo::FOCO_GROSOR / 2.0) * escala;
    let v = dialogo::contorno_redondeado(c.crecer(fuera), radio + fuera, 8);
    p.polilinea(&v, grosor, color(pal.foco, 1.0));
}

/// **Un boton** con su rotulo centrado: el principal (lleno del acento) o
/// el secundario (tonal con filete), en su estado; con el anillo si tiene el
/// foco de teclado, y con el circulito de espera delante del rotulo si
/// `espera` trae los milisegundos que lleva esperando.
#[allow(clippy::too_many_arguments)] // la caja, el rotulo, la clase, el estado, el foco, la escala y la espera
pub fn boton(
    p: &Pintor,
    pal: &Paleta,
    c: Caja,
    rotulo: &str,
    primario: bool,
    estado: Estado,
    enfocado: bool,
    escala: f32,
    espera: Option<u128>,
) {
    let radio = dialogo::RADIO_CONTROL * escala;
    let pin = dialogo::boton(pal, primario, estado);
    let fondo = color(pin.fondo, pin.opacidad);
    match pin.borde {
        Some(b) => {
            // El filete encima del fondo, sin que el fondo translucido se
            // vea doble por debajo: primero el filete, luego el fondo dentro.
            let tarjeta = color(pal.tarjeta, 1.0);
            con_filete(
                p,
                c,
                radio,
                tarjeta,
                color(b, pin.opacidad),
                escala.max(1.0),
            );
            p.rellenar_redondeado(rect(c.crecer(-escala.max(1.0))), radio - escala, fondo);
        }
        None => p.rellenar_redondeado(rect(c), radio, fondo),
    }
    let tinta = color(pin.tinta, pin.opacidad);
    let tam = dialogo::LETRA_BOTON * escala;
    let (w, h) = p.medir_texto(rotulo, tam);
    let circulo = 16.0 * escala;
    let hueco = 8.0 * escala;
    let todo = w + if espera.is_some() {
        circulo + hueco
    } else {
        0.0
    };
    let mut x = c.x + (c.ancho - todo) / 2.0;
    if let Some(ms) = espera {
        circulito(
            p,
            (x + circulo / 2.0, c.y + c.alto / 2.0),
            circulo / 2.0,
            escala,
            tinta,
            ms,
        );
        x += circulo + hueco;
    }
    p.texto(rotulo, x, c.y + (c.alto - h) / 2.0, tam, tinta);
    if enfocado {
        anillo_de_foco(p, pal, c, radio, escala);
    }
}

/// **El circulito de espera** («Abriendo…»): un arco que gira, crece y
/// mengua, a los `ms` de empezar.
pub fn circulito(p: &Pintor, centro: (f32, f32), radio: f32, escala: f32, tinta: Color, ms: u128) {
    let grosor = 2.0 * escala;
    let r = radio - grosor / 2.0;
    // La pista, muy suave, y el arco encima.
    p.anillo(
        centro,
        r,
        grosor,
        Color {
            a: tinta.a * 0.25,
            ..tinta
        },
    );
    // Sin animaciones (o con el ahorro de bateria), quieto.
    let (desde, barrido) = dialogo::giro_de_espera_con(ms, pindesk_ui::giro::quieto());
    let v = dialogo::arco(centro, r, desde, barrido, 24);
    p.polilinea(&v, grosor, tinta);
}

/// **Un interruptor** (encendido/apagado) en su pista: `t` de 0 (apagado) a
/// 1 (puesto), para animarlo; con el raton encima la pista se aclara.
pub fn interruptor(
    p: &Pintor,
    pal: &Paleta,
    pista: Caja,
    t: f32,
    estado: Estado,
    enfocado: bool,
    escala: f32,
) {
    let opacidad = if estado == Estado::Apagado {
        dialogo::OPACIDAD_APAGADO
    } else {
        1.0
    };
    let radio = pista.alto / 2.0;
    let t = t.clamp(0.0, 1.0);
    let encima = matches!(estado, Estado::Encima | Estado::Pulsado);
    // Apagado: pista con filete y perilla del color del filete. Puesto:
    // pista llena del foco y perilla del color de la tarjeta. Entre medias,
    // mezclados.
    let fondo_apagado = if encima {
        pindesk_ui::aurora::mezclar(pal.texto, 0.08, pal.tarjeta)
    } else {
        pal.tarjeta
    };
    let foco = if encima {
        pindesk_ui::aurora::mezclar(0xFFFFFF, 0.12, pal.foco)
    } else {
        pal.foco
    };
    let fondo = pindesk_ui::aurora::mezclar(foco, t, fondo_apagado);
    let filete = pindesk_ui::aurora::mezclar(foco, t, pal.interruptor_apagado);
    con_filete(
        p,
        pista,
        radio,
        color(fondo, opacidad),
        color(filete, opacidad),
        1.5 * escala,
    );
    let (centro, r) = dialogo::perilla(pista, t);
    let perilla = pindesk_ui::aurora::mezclar(pal.tarjeta, t, pal.interruptor_apagado);
    p.circulo(centro, r, color(perilla, opacidad));
    if enfocado {
        anillo_de_foco(p, pal, pista, radio, escala);
    }
}

/// Un texto centrado a lo ancho de `c`, con la y dada; con `letra`, en esa.
pub fn centrado(
    p: &Pintor,
    texto: &str,
    c: Caja,
    y: f32,
    tam: f32,
    letra: Option<&Letra>,
    tinta: Color,
) {
    match letra {
        Some(l) => {
            let (w, _) = p.medir_con_letra(texto, tam, SIN_PARTIR, l);
            p.texto_con_letra(
                texto,
                c.x + (c.ancho - w) / 2.0,
                y,
                tam,
                SIN_PARTIR,
                l,
                tinta,
            );
        }
        None => {
            let (w, _) = p.medir_texto(texto, tam);
            p.texto(texto, c.x + (c.ancho - w) / 2.0, y, tam, tinta);
        }
    }
}

/// **Una rueda que gira** (Android `bd3da91b`, `RuedaGiratoria.kt`): los
/// valores sobre un tambor, el elegido de frente en el centro y los demas
/// tumbados, mas pequenos y mas apagados segun se alejan
/// (`pindesk_ui::rueda_giratoria::fila`); corrida lo que diga `giro`, que
/// la hace rodar hasta su sitio. `texto(k)` es el valor `k` filas despues
/// del elegido (el 0, en negrita). Solo pinta dentro de `caja`, de
/// `2 * mitad + 1` filas de `fila` de alto.
///
/// Devuelve donde queda cada fila que se ve quieta (menos la del centro),
/// para los clics.
#[allow(clippy::too_many_arguments)] // pintor, caja, filas, giro, valores, letra y color
pub fn tambor(
    p: &Pintor,
    caja: Caja,
    fila: f32,
    mitad: i32,
    giro: &pindesk_ui::rueda_giratoria::Giro,
    texto: &dyn Fn(i32) -> String,
    tam: f32,
    tinta: Color,
) -> Vec<(i32, Caja)> {
    use pindesk_ui::rueda_giratoria as rg;
    let centro_y = caja.y + caja.alto / 2.0;
    let cx = caja.x + caja.ancho / 2.0;
    let negrita = negrita();
    let normal = Letra::de(FAMILIA);
    p.con_recorte(rect(caja), |p| {
        let tope = fila * (mitad as f32 + 1.0);
        for k in -(mitad + 7)..=(mitad + 7) {
            let px = k as f32 * fila - giro.px(fila);
            if px.abs() > tope {
                continue;
            }
            let f = rg::fila(px, fila, mitad);
            let valor = texto(k);
            let letra = if k == 0 { &negrita } else { &normal };
            let (w, h) = p.medir_con_letra(&valor, tam, SIN_PARTIR, letra);
            let cy = centro_y + f.dy;
            let c = Color {
                a: tinta.a * f.alfa,
                ..tinta
            };
            p.con_escala((cx, cy), f.escala, f.escala * f.aplastado, |p| {
                p.texto_con_letra(
                    &valor,
                    cx - w / 2.0,
                    cy - h / 2.0,
                    tam,
                    SIN_PARTIR,
                    letra,
                    c,
                );
            });
        }
    });
    (-mitad..=mitad)
        .filter(|&k| k != 0)
        .map(|k| {
            let f = rg::fila(k as f32 * fila, fila, mitad);
            let alto = fila * f.aplastado;
            (
                k,
                Caja::nueva(caja.x, centro_y + f.dy - alto / 2.0, caja.ancho, alto),
            )
        })
        .collect()
}

/// Lo que se movio una rueda de `antes` a `ahora` en una de `n` valores que
/// da la vuelta: el camino corto (de 23 a 0, uno hacia adelante).
pub fn pasos_en_vuelta(antes: i32, ahora: i32, n: i32) -> i32 {
    let d = (ahora - antes).rem_euclid(n.max(1));
    if d > n / 2 { d - n } else { d }
}
