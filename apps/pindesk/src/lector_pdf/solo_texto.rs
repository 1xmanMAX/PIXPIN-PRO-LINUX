//! **Solo texto** (12-dic-2026, el dueño: «"Ver como texto" no está bien
//! así; debería ser un modo de solo texto como un EPUB»): el texto del PDF
//! refluido en una columna que se adapta al ancho de la ventana, con letra
//! de leer y los colores del modo dia/noche de los visores. Es un modo del
//! propio lector, no otra ventana: el libro abierto de la barra (el sitio
//! del «⋮» de antes) entra y sale, y Esc tambien sale. Se entra por la hoja
//! que se miraba y se sale a la hoja del parrafo que se leia.
//!
//! El texto lo saca `visor::como_texto::parrafos` en un hilo, la primera
//! vez; luego se guarda mientras el lector siga abierto. Se coloca por
//! **ancla** (el parrafo de arriba y cuanto se ha pasado de el): asi solo se
//! mide lo que se ve, y cambiar el ancho de la ventana no hace saltar la
//! lectura.

use std::sync::mpsc;

use pindesk_docs::pdf_a_texto::Parrafo;
use pindesk_render::letras::Letra;

use super::*;
use crate::visor::como_texto::NoSale;

/// La letra de leer: la serif que trae la aplicacion («Noto Serif», la de
/// los libros del lector de Word).
const FAMILIA: &str = pindesk_render::letras::FAMILIAS_PROPIAS[7];
/// La columna mas ancha, en pixeles logicos: unas 70 letras por renglon.
const COLUMNA: f32 = 680.0;
/// El aire a cada lado en una ventana estrecha, y arriba y abajo.
const MARGEN: f32 = 28.0;
const ARRIBA: f32 = 72.0;
/// El tamano del cuerpo al entrar, y sus topes (+ y -).
const TAM: f32 = 19.0;
const TAM_MIN: f32 = 13.0;
const TAM_MAX: f32 = 34.0;
const INTERLINEADO: f32 = 1.6;
/// Lo que se desplaza con una flecha, en pixeles logicos.
const RENGLON: f32 = 40.0;

type Llega = mpsc::Receiver<Result<Vec<Parrafo>, NoSale>>;

#[derive(Default)]
pub(super) struct SoloTexto {
    /// Puesto: se ve el texto en vez de las hojas.
    pub(super) activo: bool,
    llega: Option<Llega>,
    parrafos: Vec<Parrafo>,
    /// El parrafo de arriba y lo que se ha pasado de el (pixeles logicos).
    ancla: usize,
    dentro: f32,
    /// Lo que falta por desplazar: se aplica al pintar, que es quien mide.
    pendiente: f32,
    /// Ir a la hoja `n` en cuanto lleguen los parrafos.
    desde_hoja: Option<usize>,
    tam: f32,
}

/// **El libro abierto de la barra**: entrar o salir. Al entrar se piden los
/// parrafos (la primera vez) y se empieza por la hoja que se miraba; al
/// salir, el PDF a la hoja de lo que se leia.
pub(super) fn alternar(e: &mut Estado, textos: &Catalogo, ruta: &Path, m: Marco) {
    if e.solo_texto.activo {
        salir(e, m);
        return;
    }
    let st = &mut e.solo_texto;
    st.activo = true;
    st.pendiente = 0.0;
    if st.tam == 0.0 {
        st.tam = TAM;
    }
    let hoja = e.hojas.en(e.y.max(0.0));
    if st.parrafos.is_empty() {
        st.desde_hoja = Some(hoja);
        if st.llega.is_none() {
            pedir(e, textos, ruta);
        }
    } else {
        ir_a_la_hoja(st, hoja);
    }
}

/// Fuera del modo: las hojas, por la del parrafo que se leia.
fn salir(e: &mut Estado, m: Marco) {
    e.solo_texto.activo = false;
    if let Some(p) = e.solo_texto.parrafos.get(e.solo_texto.ancla)
        && let Some(&arriba) = e.hojas.arriba.get(p.pagina)
    {
        e.y = arriba;
        acotar(e, m);
    }
}

fn ir_a_la_hoja(st: &mut SoloTexto, hoja: usize) {
    st.ancla = st
        .parrafos
        .iter()
        .position(|p| p.pagina >= hoja)
        .unwrap_or(0);
    st.dentro = 0.0;
    st.pendiente = 0.0;
}

/// El PDF a parrafos, en un hilo (el aviso «Pasando a texto…» mientras).
fn pedir(e: &mut Estado, textos: &Catalogo, ruta: &Path) {
    let (tx, rx) = mpsc::channel();
    let pdf = ruta.to_path_buf();
    let hwnd = e.hwnd;
    let lanzado = std::thread::Builder::new()
        .name("pdf-solo-texto".into())
        .spawn(move || {
            let hecho = std::fs::read(&pdf)
                .map_err(|_| NoSale::NoSeLee)
                .and_then(|b| crate::visor::como_texto::parrafos(&b));
            let _ = tx.send(hecho);
            // El bucle duerme sin plazo: que lo recoja ya.
            pindesk_shell::overlay::despertar(hwnd);
        });
    match lanzado {
        Ok(_) => {
            e.solo_texto.llega = Some(rx);
            e.aviso = Some((textos.t("lector-pasando-a-texto"), ahora_ms() + 3000));
        }
        Err(err) => {
            tracing::warn!(?err, "sin hilo para pasar el PDF a texto");
            e.solo_texto.activo = false;
        }
    }
}

/// Lo que dice el hilo: los parrafos, o el aviso (un escaneo, un cifrado)
/// y vuelta a las hojas. Devuelve si hay que pintar.
pub(super) fn recoger(e: &mut Estado, textos: &Catalogo) -> bool {
    let Some(rx) = &e.solo_texto.llega else {
        return false;
    };
    let hecho = match rx.try_recv() {
        Ok(h) => h,
        Err(mpsc::TryRecvError::Empty) => return false,
        Err(mpsc::TryRecvError::Disconnected) => Err(NoSale::NoSeLee),
    };
    let st = &mut e.solo_texto;
    st.llega = None;
    match hecho {
        Ok(p) => {
            st.parrafos = p;
            if let Some(h) = st.desde_hoja.take() {
                ir_a_la_hoja(st, h);
            }
            e.aviso = None;
        }
        Err(n) => {
            st.activo = false;
            st.desde_hoja = None;
            e.aviso = Some((textos.t(n.clave()), ahora_ms() + 5000));
        }
    }
    true
}

/// Lo que hace el modo con un evento de la ventana.
pub(super) enum Hecho {
    /// Suyo (o de nadie mientras se lee asi).
    Suyo,
    /// Un boton de la pastilla, o una tecla que es una accion del lector.
    Accion(Accion),
    /// Para el bucle de siempre (cerrar la ventana).
    NoEsSuyo,
}

/// **Los eventos mientras se lee asi**: la rueda y las teclas mueven el
/// texto, + y - la letra, Esc sale; lo demas del lector (anotar, marcos,
/// elegir) no se mira, que no se ve.
pub(super) fn evento(e: &mut Estado, ev: &EventoOverlay, m: Marco) -> Hecho {
    let st = &mut e.solo_texto;
    let pantalla = (m.alto / m.e - ARRIBA).max(RENGLON);
    match *ev {
        EventoOverlay::Cerrar => return Hecho::NoEsSuyo,
        EventoOverlay::Rueda(delta) => {
            if pindesk_shell::entrada::modificadores_pulsados().ctrl {
                letra(st, lector::muescas(delta));
            } else {
                st.pendiente += lector::desplazamiento_de_rueda(delta, RENGLON);
            }
        }
        EventoOverlay::RatonMovido(p) => {
            e.raton = ((p.x - m.area.x) as f32, (p.y - m.area.y) as f32);
            // Arriba del todo, la pastilla (a pantalla completa).
            if e.raton.1 < 70.0 * m.e {
                e.pastilla_hasta = ahora_ms() + MS_DE_LA_PASTILLA;
            }
        }
        EventoOverlay::BotonPulsado(p) => {
            e.raton = ((p.x - m.area.x) as f32, (p.y - m.area.y) as f32);
            match que_hay_debajo(e) {
                Some(a) => return Hecho::Accion(a),
                None => e.pastilla_hasta = ahora_ms() + MS_DE_LA_PASTILLA,
            }
        }
        EventoOverlay::Tecla {
            vk, ctrl, shift, ..
        } => match (vk, ctrl) {
            (VK_ESCAPE, _) => return Hecho::Accion(Accion::SoloTexto),
            (VK_P, true) => return Hecho::Accion(Accion::Imprimir),
            (0x7A, _) => e.pedir_pantalla_completa = true,
            (VK_DOWN, false) => st.pendiente += RENGLON,
            (VK_UP, false) => st.pendiente -= RENGLON,
            (VK_NEXT, _) => st.pendiente += pantalla,
            (VK_PRIOR, _) => st.pendiente -= pantalla,
            (VK_ESPACIO, false) => st.pendiente += if shift { -pantalla } else { pantalla },
            (VK_HOME, _) => {
                st.ancla = 0;
                st.dentro = 0.0;
                st.pendiente = 0.0;
            }
            (VK_END, _) => {
                st.ancla = st.parrafos.len().saturating_sub(1);
                st.dentro = 0.0;
                st.pendiente = 0.0;
            }
            (VK_MAS | VK_MAS_NUM, _) => letra(st, 1.0),
            (VK_MENOS | VK_MENOS_NUM, _) => letra(st, -1.0),
            (VK_0, true) => st.tam = TAM,
            _ => {}
        },
        _ => {}
    }
    Hecho::Suyo
}

fn letra(st: &mut SoloTexto, pasos: f32) {
    st.tam = (st.tam + pasos).clamp(TAM_MIN, TAM_MAX);
}

/// El tamano (pixeles logicos) y si va en negrita, segun su nivel.
fn medida(st: &SoloTexto, nivel: u8) -> (f32, bool) {
    match nivel {
        1 => (st.tam * 1.5, true),
        2 => (st.tam * 1.3, true),
        3 => (st.tam * 1.12, true),
        _ => (st.tam, false),
    }
}

/// Los colores de leer: papel calido de dia, gris casi negro de noche.
fn colores(oscuro: bool) -> (Color, Color) {
    if oscuro {
        (
            Color {
                r: 0.098,
                g: 0.098,
                b: 0.106,
                a: 1.0,
            },
            Color {
                r: 0.86,
                g: 0.85,
                b: 0.82,
                a: 1.0,
            },
        )
    } else {
        (
            Color {
                r: 0.984,
                g: 0.973,
                b: 0.945,
                a: 1.0,
            },
            Color {
                r: 0.13,
                g: 0.13,
                b: 0.14,
                a: 1.0,
            },
        )
    }
}

/// **Pinta el texto** (y la pastilla a pantalla completa y el aviso). Mide
/// desde el ancla hacia abajo lo que cabe; lo pendiente de desplazar se
/// aplica aqui, parrafo a parrafo.
pub(super) fn pintar(
    e: &mut Estado,
    p: &Pintor,
    m: Marco,
    botones: &mut Vec<(RectF, Accion)>,
    textos: &Catalogo,
) {
    let (fondo, tinta) = colores(e.oscuro);
    p.rellenar(
        RectF {
            x: 0.0,
            y: 0.0,
            ancho: m.ancho,
            alto: m.alto,
        },
        fondo,
    );
    let columna = (m.ancho / m.e - 2.0 * MARGEN).clamp(160.0, COLUMNA) * m.e;
    let x = (m.ancho - columna) / 2.0;
    let st = &mut e.solo_texto;
    if st.parrafos.is_empty() {
        let t = textos.t("lector-pasando-a-texto");
        let (w, _) = p.medir_texto(&t, 15.0 * m.e);
        p.texto(&t, (m.ancho - w) / 2.0, m.alto / 2.0, 15.0 * m.e, tinta);
    } else {
        let alto_de = |st: &SoloTexto, i: usize| -> f32 {
            let par = &st.parrafos[i];
            let (tam, negrita) = medida(st, par.nivel);
            let l = Letra {
                negrita,
                interlineado: Some(INTERLINEADO),
                ..Letra::de(FAMILIA)
            };
            let (_, h) = p.medir_con_letra(&par.texto, tam * m.e, columna, &l);
            // El aire de despues: un renglon corto, algo mas tras un titulo.
            h / m.e + tam * if par.nivel == 0 { 0.9 } else { 0.6 }
        };
        // Lo pendiente, parrafo a parrafo.
        st.dentro += std::mem::take(&mut st.pendiente);
        while st.dentro < 0.0 && st.ancla > 0 {
            st.ancla -= 1;
            let h = alto_de(st, st.ancla);
            st.dentro += h;
        }
        st.dentro = st.dentro.max(0.0);
        loop {
            let h = alto_de(st, st.ancla);
            if st.ancla + 1 < st.parrafos.len() && st.dentro >= h {
                st.dentro -= h;
                st.ancla += 1;
            } else {
                st.dentro = st.dentro.min((h - st.tam).max(0.0));
                break;
            }
        }
        let mut y = (ARRIBA - st.dentro) * m.e;
        let mut i = st.ancla;
        while i < st.parrafos.len() && y < m.alto {
            let par = &st.parrafos[i];
            let (tam, negrita) = medida(st, par.nivel);
            let l = Letra {
                negrita,
                interlineado: Some(INTERLINEADO),
                ..Letra::de(FAMILIA)
            };
            p.texto_con_letra(&par.texto, x, y, tam * m.e, columna, &l, tinta);
            let h = alto_de(st, i);
            y += h * m.e;
            i += 1;
        }
        // Por donde se va, abajo a la derecha, apenas.
        let n = st.parrafos.len();
        let por_cien = format!("{} %", ((st.ancla + 1) * 100 / n.max(1)).min(100));
        let (w, h) = p.medir_texto(&por_cien, 11.0 * m.e);
        p.texto(
            &por_cien,
            m.ancho - w - 14.0 * m.e,
            m.alto - h - 10.0 * m.e,
            11.0 * m.e,
            con_alfa(tinta, 0.45),
        );
    }
    if !e.en_pin && e.pastilla_hasta > ahora_ms() {
        pastilla(e, p, m, botones, textos);
    }
    if let Some((texto, _)) = &e.aviso {
        lector::aviso_abajo(p, texto, m.ancho, m.alto, m.e);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn con(n: usize) -> SoloTexto {
        SoloTexto {
            parrafos: (0..n)
                .map(|i| Parrafo {
                    texto: format!("p{i}"),
                    nivel: 0,
                    pagina: i / 3,
                })
                .collect(),
            tam: TAM,
            ..Default::default()
        }
    }

    #[test]
    fn se_entra_por_la_hoja_que_se_miraba_y_la_letra_tiene_topes() {
        let mut st = con(9);
        ir_a_la_hoja(&mut st, 2);
        assert_eq!(st.ancla, 6);
        // Caso negativo: una hoja sin texto lleva al siguiente que lo tenga.
        ir_a_la_hoja(&mut st, 7);
        assert_eq!(st.ancla, 0, "mas alla del final, al principio");
        for _ in 0..50 {
            letra(&mut st, 1.0);
        }
        assert_eq!(st.tam, TAM_MAX);
        for _ in 0..50 {
            letra(&mut st, -1.0);
        }
        assert_eq!(st.tam, TAM_MIN);
        assert!(
            colores(true).0.r < colores(false).0.r,
            "de noche, el fondo oscuro"
        );
    }
}
