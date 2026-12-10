//! **La barra de lo que suena, pintada** (Android 0.248,
//! `BarraDeLoQueSuena.kt`; el usuario: «que todo audio, en cualquier parte,
//! se reproduzca con la misma interfaz y el mismo aspecto»). La misma en el
//! chat, la letra, el karaoke y Estudiar la clase: aqui solo se pinta; donde
//! cae cada cosa y las cuentas son de `pindesk_ui::reproductor`, y cada
//! pantalla apunta sus zonas y lleva su gesto.
//!
//! Con el raton encima de la raya (`pindesk_ui::raya_de_audio`), la raya
//! engorda un poco, sale la bolita y una burbuja dice el minuto bajo el
//! puntero: pinchar ahi va a ese minuto. La misma burbuja sale encima de la
//! onda de la nota de voz que suena ([`pintar_minuto_en`]).

use pindesk_render::{Color, Pintor, RectF};
use pindesk_ui::raya_de_audio as raya_ui;
use pindesk_ui::reproductor::{self as ui, Compacta};

use super::{Tema, con_alfa, icono_centrado, mi, rf};

/// Lo que se ensena en la barra.
pub(super) struct LoQueSuena<'a> {
    pub titulo: &'a str,
    pub sonando: bool,
    pub posicion_ms: i64,
    pub duracion_ms: i64,
    pub velocidad: f32,
    /// Arrastrando la raya: a donde se iria al soltar (la raya va ancha y
    /// sale la burbuja del tiempo).
    pub destino: Option<i64>,
    /// Las marcas, de 0 a 1: rayitas sobre la raya (las capturas y los
    /// marcadores de una clase).
    pub marcas: &'a [f32],
    /// El raton encima de la raya, en `x` (`raya_de_audio::Mando::sobre`):
    /// la raya engorda, sale la bolita y la burbuja del minuto bajo el raton.
    pub sobre: Option<i32>,
    /// La raya elegida para las flechas: se ve la bolita.
    pub foco: bool,
}

/// Pinta la barra repartida en `t`, con el fondo `fondo` para la tarjeta.
pub(super) fn pintar(p: &Pintor, t: &Compacta, s: &LoQueSuena, tema: &Tema, fondo: Color, e: f32) {
    let tarjeta = rf(t.tarjeta);
    crate::caja_dibujo::sombra_isla(p, tarjeta, ui::RADIO as f32 * e, e);
    p.rellenar_redondeado(tarjeta, ui::RADIO as f32 * e, fondo);

    let tocar = if s.sonando {
        &mi::PAUSE
    } else {
        &mi::PLAY_ARROW
    };
    icono_centrado(p, tocar, t.tocar, 24.0 * e, tema.enviar);
    for (r, icono) in [
        (t.anterior, &mi::SKIP_PREVIOUS),
        (t.siguiente, &mi::SKIP_NEXT),
    ] {
        if let Some(r) = r {
            icono_centrado(p, icono, r, 18.0 * e, tema.texto);
        }
    }
    icono_centrado(p, &mi::MORE_VERT, t.mas, 20.0 * e, tema.texto);
    if let Some(r) = t.cerrar {
        icono_centrado(p, &mi::CLOSE, r, 18.0 * e, tema.campo_apagado);
    }

    // La velocidad se escribe: «1,5×» dice mas que cualquier icono. En el
    // color de los botones si no es la normal, para que se vea que no lo es.
    let vel = pindesk_audio::velocidad_legible(s.velocidad);
    let tam_vel = 12.0 * e;
    let (ancho_vel, alto_vel) = p.medir_texto(&vel, tam_vel);
    p.texto(
        &vel,
        t.velocidad.x as f32 + (t.velocidad.ancho as f32 - ancho_vel) / 2.0,
        t.velocidad.y as f32 + (t.velocidad.alto as f32 - alto_vel) / 2.0,
        tam_vel,
        if (s.velocidad - 1.0).abs() > 0.01 {
            tema.enviar
        } else {
            tema.texto
        },
    );

    // Arrastrando, el tiempo y la raya dicen a donde se ira al soltar.
    let posicion = s.destino.unwrap_or(s.posicion_ms);
    let tiempo = format!(
        "{} / {}",
        pindesk_audio::duracion_legible(posicion),
        pindesk_audio::duracion_legible(s.duracion_ms)
    );
    // El titulo arriba y el tiempo debajo, juntos en el medio de la fila.
    if t.texto.ancho > 0 {
        let (tam_t, tam_d) = (ui::TITULO_TAM * e, ui::TIEMPO_TAM * e);
        let (_, alto_t) = p.medir_texto(s.titulo, tam_t);
        let (_, alto_d) = p.medir_texto(&tiempo, tam_d);
        let y = t.texto.y as f32 + (t.texto.alto as f32 - alto_t - alto_d) / 2.0;
        p.texto_linea(
            s.titulo,
            t.texto.x as f32,
            y,
            tam_t,
            t.texto.ancho as f32,
            tema.texto,
        );
        p.texto_linea(
            &tiempo,
            t.texto.x as f32,
            y + alto_t,
            tam_d,
            t.texto.ancho as f32,
            tema.campo_apagado,
        );
    }

    // La raya: fina en reposo, ancha arrastrando (crece hacia arriba). Sin
    // duracion todavia, solo la pista: una raya llena al empezar mentiria
    // mientras Media Foundation la averigua.
    let raya = match (s.destino, s.sobre) {
        (Some(_), _) => t.raya_con(true),
        (None, Some(_)) => t.raya_sobre(),
        (None, None) => t.raya,
    };
    let radio = raya.alto as f32 / 2.0;
    // La pista entera, que se vea de punta a punta (Android 5d896e2f): a 0,18
    // de noche no se veia y quedaba solo el trozo de lo oido.
    p.rellenar_redondeado(rf(raya), radio, con_alfa(tema.texto, 0.3));
    if s.duracion_ms <= 0 {
        return;
    }
    let f = ui::fraccion(posicion, s.duracion_ms);
    p.rellenar_redondeado(rf(Compacta::lleno(raya, f)), radio, tema.enviar);
    let escala = (e * 100.0).round() as u32;
    for m in s.marcas {
        p.rellenar(rf(Compacta::marca(raya, *m, escala)), tema.campo_apagado);
    }
    // La bolita por donde va (o iria), con el raton encima, arrastrando o
    // con la raya elegida para las flechas.
    if s.destino.is_some() || s.sobre.is_some() || s.foco {
        let r = if s.destino.is_some() {
            raya_ui::BOLITA_ARRASTRANDO
        } else {
            raya_ui::BOLITA_SOBRE
        } * e;
        let x = raya.x as f32 + raya.ancho as f32 * f;
        p.circulo((x, raya.y as f32 + radio), r, tema.enviar);
    }
    // La burbuja del tiempo, encima: arrastrando, por donde iria; con el
    // raton encima, el minuto que hay bajo el.
    if s.destino.is_some() {
        pintar_burbuja(p, t.burbuja(f, raya), &tiempo, tema, e);
    } else if let Some(x) = s.sobre {
        let ms = raya_ui::ms_en_la_raya(x, t.raya, s.duracion_ms);
        let b = t.burbuja(ui::fraccion(ms, s.duracion_ms), raya);
        pintar_burbuja(p, b, &pindesk_audio::duracion_legible(ms), tema, e);
    }
}

/// La burbuja del tiempo en la caja `b` (centrada en ella y no mas ancha).
fn pintar_burbuja(p: &Pintor, b: pindesk_geom::Rect, texto: &str, tema: &Tema, e: f32) {
    let tam = 12.0 * e;
    let (w, h) = p.medir_texto(texto, tam);
    let ancho = (w + 16.0 * e).min(b.ancho as f32);
    let caja = RectF {
        x: b.x as f32 + (b.ancho as f32 - ancho) / 2.0,
        y: b.y as f32,
        ancho,
        alto: h + 6.0 * e,
    };
    p.rellenar_redondeado(caja, 10.0 * e, tema.texto);
    p.texto(texto, caja.x + 8.0 * e, caja.y + 3.0 * e, tam, tema.campo);
}

/// **El minuto bajo el raton** encima de una raya que no es la de la barra
/// (la onda de la nota de voz que suena, que ya dice por donde va): la misma
/// burbuja que la barra, encima de `raya` y en la `x` del raton.
pub(super) fn pintar_minuto_en(
    p: &Pintor,
    raya: pindesk_geom::Rect,
    x: i32,
    duracion_ms: i64,
    tema: &Tema,
    e: f32,
) {
    if duracion_ms <= 0 || raya.ancho == 0 {
        return;
    }
    let ms = raya_ui::ms_en_la_raya(x, raya, duracion_ms);
    let ancho = (ui::BURBUJA_ANCHO as f32 * e) as u32;
    let centro = raya_ui::x_de(ms, raya.x as f32, raya.ancho as f32, duracion_ms);
    let b = pindesk_geom::Rect {
        x: (centro - ancho as f32 / 2.0).round() as i32,
        y: raya.y - (24.0 * e) as i32,
        ancho,
        alto: (22.0 * e) as u32,
    };
    pintar_burbuja(p, b, &pindesk_audio::duracion_legible(ms), tema, e);
}

/// **La rueda de lado y las flechas en la barra del chat**
/// (`pindesk_ui::raya_de_audio`). Dice si el evento era de la raya (y no
/// tiene que llegar a nadie mas).
///
/// - La rueda de lado (dos dedos en el panel tactil) o Mayusculas con la de
///   siempre, con el raton encima de la barra o de la onda que suena, avanza
///   o atrasa. La de siempre sin Mayusculas sigue moviendo el chat.
/// - ← y → con la raya elegida (se elige pinchando en ella) saltan 5 s.
///   Cualquier otra tecla o clic la suelta: las flechas vuelven a la caja de
///   escribir.
pub(super) fn rueda_y_flechas(
    a: &mut super::Abierto,
    evento: &pindesk_shell::overlay::EventoOverlay,
    local: impl Fn(pindesk_geom::Punto) -> pindesk_geom::Punto,
    ahora_ms: u64,
) -> bool {
    use pindesk_shell::overlay::EventoOverlay as Ev;
    let mut mando = a.raya_voz.get();
    match *evento {
        Ev::Rueda(delta) | Ev::RuedaHorizontal(delta) => {
            let raton = local(pindesk_shell::entorno::posicion_del_cursor());
            let encima = a
                .barra_voz
                .get()
                .is_some_and(|b| b.sitio.contiene(raton) || b.agarre().contiene(raton))
                || mando.onda.is_some_and(|o| o.contiene(raton));
            if !encima {
                return false;
            }
            let horizontal = matches!(evento, Ev::RuedaHorizontal(_));
            let mayusculas = pindesk_shell::entrada::modificadores_pulsados().shift;
            let Some(giro) = raya_ui::giro_de_lado(delta, horizontal, mayusculas) else {
                return false;
            };
            let estado = crate::audio::estado();
            if let Some(ms) =
                mando
                    .rueda
                    .girar(giro, ahora_ms, estado.posicion_ms, estado.duracion_ms)
            {
                crate::audio::ir_a_ms(ms);
            }
            a.raya_voz.set(mando);
            true
        }
        Ev::Tecla {
            vk,
            shift,
            ctrl,
            alt,
        } if mando.foco => match raya_ui::salto_de_tecla(vk, shift, ctrl, alt) {
            Some(salto) if a.barra_voz.get().is_some() => {
                let estado = crate::audio::estado();
                crate::audio::ir_a_ms(raya_ui::saltar(
                    estado.posicion_ms,
                    salto,
                    estado.duracion_ms,
                ));
                true
            }
            _ => {
                mando.foco = false;
                a.raya_voz.set(mando);
                false
            }
        },
        Ev::Caracter(_)
        | Ev::BotonPulsado(_)
        | Ev::BotonDerechoPulsado(_)
        | Ev::BotonCentralPulsado(_)
            if mando.foco =>
        {
            // Pulsar en la raya la vuelve a elegir (en el bucle, despues).
            mando.foco = false;
            a.raya_voz.set(mando);
            false
        }
        _ => false,
    }
}
