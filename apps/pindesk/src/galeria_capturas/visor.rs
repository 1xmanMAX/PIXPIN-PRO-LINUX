//! **El visor de la galeria, a pantalla completa** (8-dic-2026, el porte de
//! `VisorDeFotos.kt` de Android del 7-dic). Antes, para ver una captura en
//! grande habia que pinearla o abrirla con el visor de Windows; ahora se ve
//! dentro de la galeria, como en la galeria del movil:
//!
//! - fondo negro y la captura entera, encajada (sin agrandar las pequenas);
//! - **←/→** (y RePag/AvPag, Inicio/Fin) pasan de una a otra en el orden de
//!   la rejilla, la busqueda incluida; las flechas de los lados, igual;
//! - **la rueda** amplia y reduce bajo el raton (hasta x8), `+`/`-`/`0`
//!   igual desde el centro, el **doble clic** amplia donde se hace o vuelve,
//!   y ampliada se **arrastra**;
//! - **Esc** vuelve a la rejilla y **F11** pone la ventana a pantalla
//!   completa (y la quita);
//! - arriba, la barra: volver, el nombre y la fecha, «3 de 40», pinear,
//!   copiar, pantalla completa y el «⋯» con el menu de siempre (que tambien
//!   sale con el clic derecho). Intro pinea, Ctrl+C copia, Supr a la
//!   papelera (y pasa a la siguiente), Ctrl+Mayus+C copia el texto leido.
//!
//! Se abre con el boton de ampliar de cada celda (al pasar el raton), con
//! «Ver a pantalla completa» del menu o con Ctrl+Espacio. El doble clic
//! sigue pineando (6-dic: «abrir un resultado lo pinea»).
//!
//! La captura se lee entera en su propio hilo ([`lanzar_lector`]), la que
//! se ve y sus dos vecinas, con la miniatura de mientras. Las cuentas de la
//! rueda, el arrastre y las flechas son puras, en
//! `pindesk_ui::visor_de_fotos`, con sus pruebas.

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use pindesk_codec::ImagenRgba;
use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Interpolacion, Pintor, RectF};
use pindesk_store::Catalogo;
use pindesk_ui::visor_de_fotos::{self as vf, Tecla, Vista};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

use super::{Accion, Estado, tiene_miniatura};
use crate::v2::color::{blanco, negro};
use crate::v2::{self as d};
use crate::ventanita::dentro;

/// Lo mas que se lee de una captura por lado: una captura de tres monitores
/// cabe entera; lo que pase se reduce (Direct2D no sube bitmaps mayores de
/// 16384).
const LADO_MAXIMO: u32 = 8_192;
/// El alto de la barra de arriba, en logicos.
pub(super) const BARRA: f32 = 56.0;

/// Una captura leida entera para el visor.
pub(super) enum Grande {
    Pedida,
    Lista {
        imagen: ImagenRgba,
        bitmap: Option<ID2D1Bitmap1>,
    },
    Imposible,
}

/// Lo que devuelve el hilo del visor.
pub(super) type Leida = (PathBuf, Option<ImagenRgba>);

/// **El hilo que lee las capturas enteras**, derechas (EXIF) y a la medida
/// de [`LADO_MAXIMO`]. Atiende primero lo ULTIMO pedido: al pasar deprisa
/// con la flecha, la que se ve ahora y no las de antes.
pub(super) fn lanzar_lector(aviso: isize) -> (Sender<PathBuf>, Receiver<Leida>) {
    let (pedir, pedidos) = channel::<PathBuf>();
    let (dar, leidas) = channel::<Leida>();
    let _ = std::thread::Builder::new()
        .name("galeria-visor".into())
        .spawn(move || {
            pindesk_shell::prioridad::hilo_por_debajo_de_lo_normal();
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let mut cola: Vec<PathBuf> = Vec::new();
            loop {
                if cola.is_empty() {
                    match pedidos.recv() {
                        Ok(p) => cola.push(p),
                        Err(_) => return,
                    }
                }
                while let Ok(p) = pedidos.try_recv() {
                    cola.push(p);
                }
                let Some(ruta) = cola.pop() else {
                    continue;
                };
                cola.retain(|r| *r != ruta);
                let imagen =
                    pindesk_codec::vista::cargar_para_ver(&ruta, (LADO_MAXIMO, LADO_MAXIMO))
                        .map(|v| v.imagen)
                        .ok()
                        .filter(|m| m.ancho > 0 && m.alto > 0);
                if dar.send((ruta, imagen)).is_err() {
                    return;
                }
                if aviso != 0 {
                    pindesk_shell::overlay::despertar(aviso);
                }
            }
        });
    (pedir, leidas)
}

impl Estado {
    /// La posicion en la vista de la captura que se ve (la del foco).
    pub(super) fn visor_pos(&self) -> Option<usize> {
        self.foco_en_vista()
    }

    /// **Abre el visor** con la captura `i` de la lista. Sale de elegir:
    /// con el visor, lo que se hace es con la que se ve.
    pub(super) fn abrir_visor(&mut self, i: usize) {
        let Some(r) = self.lista.get(i).map(|x| x.ruta.clone()) else {
            return;
        };
        self.foco = Some(r);
        self.eligiendo = false;
        self.elegidas.clear();
        self.escribiendo = false;
        self.visor = Some(Vista::default());
        self.arrastre = None;
    }

    pub(super) fn cerrar_visor(&mut self) {
        self.visor = None;
        self.arrastre = None;
        self.grandes.clear();
    }

    /// Las medidas de la captura que se ve: las de la leida entera o, de
    /// mientras, las de su miniatura (misma forma).
    fn medidas_de(&self, ruta: &PathBuf) -> Option<(f32, f32)> {
        match (self.grandes.get(ruta), self.minis.ya(ruta)) {
            (Some(Grande::Lista { imagen, .. }), _) => {
                Some((imagen.ancho as f32, imagen.alto as f32))
            }
            // La miniatura (o su borroso) tiene la misma forma.
            (_, Some((_, ancho, alto))) => Some((ancho as f32, alto as f32)),
            _ => None,
        }
    }

    /// Las medidas de la que se ve, para las cuentas de la rueda.
    fn img(&self) -> (f32, f32) {
        self.foco
            .as_ref()
            .and_then(|r| self.medidas_de(r))
            .unwrap_or(self.tam)
    }

    /// Pasa a otra (←/→, Inicio/Fin). Vuelve a encajada.
    pub(super) fn visor_pasar(&mut self, t: Tecla) {
        let Some(pos) = self.visor_pos() else {
            return;
        };
        if let Some(k) = vf::pasar(pos, self.vista.len(), t)
            && let Some(&i) = self.vista.get(k)
        {
            self.foco = Some(self.lista[i].ruta.clone());
            self.visor = Some(Vista::default());
            self.arrastre = None;
        }
    }

    /// La rueda sobre el visor: amplia bajo el raton.
    pub(super) fn visor_rueda(&mut self, muescas: f32) {
        let (cont, img, raton) = (self.tam, self.img(), self.botones.raton);
        if let Some(v) = self.visor {
            self.visor = Some(v.rueda(raton, muescas, cont, img));
        }
    }

    /// El doble clic sobre la captura.
    pub(super) fn visor_doble_clic(&mut self) {
        let (cont, img, raton) = (self.tam, self.img(), self.botones.raton);
        if let Some(v) = self.visor {
            self.visor = Some(v.doble_clic(raton, cont, img));
        }
    }

    /// El raton se movio con la captura cogida.
    pub(super) fn visor_arrastrar(&mut self, raton: (f32, f32)) {
        let (cont, img) = (self.tam, self.img());
        if let Some((desde, antes)) = self.arrastre {
            let delta = (raton.0 - desde.0, raton.1 - desde.1);
            self.visor = Some(antes.arrastrar(delta, cont, img));
        }
    }

    /// **Una tecla con el visor abierto.** `true` si era suya.
    pub(super) fn visor_tecla(&mut self, vk: u32) -> bool {
        let Some(t) = vf::tecla(vk) else {
            return false;
        };
        let (cont, img) = (self.tam, self.img());
        let centro = (cont.0 / 2.0, cont.1 / 2.0);
        let v = self.visor.unwrap_or_default();
        match t {
            Tecla::Cerrar => self.cerrar_visor(),
            Tecla::PantallaCompleta => self.alternar_completa = true,
            Tecla::Ampliar => self.visor = Some(v.ampliar_en(centro, vf::PASO, cont, img)),
            Tecla::Reducir => self.visor = Some(v.ampliar_en(centro, 1.0 / vf::PASO, cont, img)),
            Tecla::Encajar => self.visor = Some(Vista::default()),
            Tecla::Anterior | Tecla::Siguiente | Tecla::Primera | Tecla::Ultima => {
                self.visor_pasar(t)
            }
        }
        true
    }
}

/// **Pide las capturas enteras** que hacen falta (la que se ve y sus dos
/// vecinas, para pasar sin esperar), sube a la GPU las que llegaron y suelta
/// las demas. Antes de pintar, como las miniaturas.
pub(super) fn pedir_y_subir(
    e: &mut Estado,
    pedir: &Sender<PathBuf>,
    motor: &pindesk_render::MotorRender,
) {
    let Some(pos) = e.visor_pos() else {
        return;
    };
    let quiero: Vec<PathBuf> = [Some(pos), pos.checked_sub(1), Some(pos + 1)]
        .into_iter()
        .flatten()
        .filter_map(|k| e.vista.get(k).map(|&i| e.lista[i].ruta.clone()))
        .filter(|r| tiene_miniatura(r))
        .collect();
    e.grandes.retain(|r, _| quiero.contains(r));
    // La que se ve, si es un GIF: sus fotogramas (solo los anima si se
    // mueve; uno quieto se queda con la entera).
    if let Some(r) = quiero
        .first()
        .filter(|r| r.extension().is_some_and(|x| x.eq_ignore_ascii_case("gif")))
    {
        e.gif_del_visor.nuevo_fotograma();
        e.gif_del_visor.asegurar(std::slice::from_ref(r), motor);
    }
    // Las vecinas antes: el hilo atiende primero lo ultimo, la que se ve.
    for r in quiero.iter().rev() {
        match e.grandes.get_mut(r) {
            None => {
                if pedir.send(r.clone()).is_ok() {
                    e.grandes.insert(r.clone(), Grande::Pedida);
                }
            }
            Some(Grande::Lista { imagen, bitmap }) if bitmap.is_none() => {
                *bitmap = motor
                    .bitmap_desde_pixeles(imagen.ancho, imagen.alto, &imagen.pixeles)
                    .ok();
            }
            Some(_) => {}
        }
    }
}

/// Recoge lo que leyo el hilo. `true` si llego la que se ve.
pub(super) fn recoger(e: &mut Estado, leidas: &Receiver<Leida>) -> bool {
    let mut la_de_ahora = false;
    while let Ok((ruta, imagen)) = leidas.try_recv() {
        // Una que ya no hace falta (se paso de largo) no se guarda.
        if !e.grandes.contains_key(&ruta) {
            continue;
        }
        la_de_ahora |= e.foco.as_ref() == Some(&ruta);
        let g = match imagen {
            Some(imagen) => Grande::Lista {
                imagen,
                bitmap: None,
            },
            None => Grande::Imposible,
        };
        e.grandes.insert(ruta, g);
    }
    la_de_ahora
}

/// Una pista de una linea, bajo el raton, para los botones de solo icono.
fn pista(p: &Pintor, e: &Estado, caja: RectF, texto: &str, limite: RectF, s: f32) {
    if dentro(caja, e.botones.raton) {
        d::pista::pintar(p, caja, texto, limite, s);
    }
}

/// **Pinta el visor** sobre toda la ventana (`w` x `h`) y apunta sus zonas.
pub(super) fn pintar(e: &mut Estado, p: &Pintor, w: f32, h: f32, s: f32, textos: &Catalogo) {
    p.limpiar(Color::NEGRO);
    let todo = RectF {
        x: 0.0,
        y: 0.0,
        ancho: w,
        alto: h,
    };
    let Some(pos) = e.visor_pos() else {
        // La que se veia ya no esta (se borro a mano, cambio la busqueda).
        e.cerrar_visor();
        return;
    };
    let i = e.vista[pos];
    let entrada = e.lista[i].clone();
    let vista = e.visor.unwrap_or_default();
    let cont = (w, h);
    e.botones.zona(todo, Accion::VisorImagen);

    // La captura: la entera si llego; de mientras, su miniatura.
    let grande = match e.grandes.get(&entrada.ruta) {
        Some(Grande::Lista {
            imagen,
            bitmap: Some(b),
        }) => Some((b.clone(), imagen.ancho, imagen.alto, true)),
        _ => None,
    };
    let mini = e
        .minis
        .ya(&entrada.ruta)
        .map(|(b, ancho, alto)| (b.clone(), ancho, alto, false));
    // Un GIF que se mueve: su fotograma, antes que la entera (quieta).
    let grande = e
        .gif_del_visor
        .animada(&entrada.ruta)
        .then(|| e.gif_del_visor.ya(&entrada.ruta))
        .flatten()
        .map(|(b, ancho, alto)| (b.clone(), ancho, alto, true))
        .or(grande);
    let imposible = matches!(e.grandes.get(&entrada.ruta), Some(Grande::Imposible));
    let es_video = !tiene_miniatura(&entrada.ruta);
    if let Some((b, iw, ih, entera)) = grande.or(mini) {
        // La forma la da la entera si se sabe: la miniatura tiene la misma.
        let img = e
            .medidas_de(&entrada.ruta)
            .unwrap_or((iw as f32, ih as f32));
        let (x, y, dw, dh) = vista.destino(cont, img);
        let modo = if !entera {
            Interpolacion::Lineal
        } else if vista.aumento_real(cont, img) >= 2.0 {
            // Muy ampliada, los pixeles tal cual: es una captura de pantalla,
            // las letras se leen mejor nitidas que suavizadas.
            Interpolacion::Vecino
        } else if vista.aumento_real(cont, img) < 1.0 {
            Interpolacion::Cubica
        } else {
            Interpolacion::Lineal
        };
        p.bitmap_con(
            &b,
            RectF {
                x,
                y,
                ancho: dw,
                alto: dh,
            },
            None,
            modo,
        );
    } else if es_video {
        // Un video: sin miniatura, el boton de reproducir (con el de Windows).
        let lado = 96.0 * s;
        let c = d::geom::centrado((w / 2.0, h / 2.0), lado);
        let encima = dentro(c, e.botones.raton);
        p.circulo(
            (w / 2.0, h / 2.0),
            lado / 2.0,
            blanco(if encima { 0.22 } else { 0.14 }),
        );
        p.icono(
            &mi::PLAY_ARROW,
            d::geom::encoger(c, 22.0 * s),
            Color::BLANCO,
        );
        e.botones.zona(c, Accion::VisorVideo);
        let t = textos.t("galeria-visor-video");
        let tam = d::LETRA_CUERPO * s;
        let (tw, _) = p.medir_texto(&t, tam);
        p.texto(
            &t,
            (w - tw) / 2.0,
            c.y + c.alto + 12.0 * s,
            tam,
            d::pal().cuerpo,
        );
    } else if imposible {
        d::vacio(
            p,
            todo,
            &mi::IMAGE,
            &textos.t("galeria-visor-no-se-pudo"),
            s,
        );
    }

    // Las flechas de los lados, si hay a donde ir.
    let lado = 48.0 * s;
    let medio = h / 2.0;
    let mut pistas: Vec<(RectF, String)> = Vec::new();
    if pos > 0 {
        let c = RectF {
            x: 16.0 * s,
            y: medio - lado / 2.0,
            ancho: lado,
            alto: lado,
        };
        d::boton::boton_icono(
            p,
            &mut e.botones,
            c,
            Accion::VisorAnterior,
            &mi::CHEVRON_LEFT,
            false,
            true,
            s,
        );
        pistas.push((c, textos.t("galeria-visor-anterior")));
    }
    if pos + 1 < e.vista.len() {
        let c = RectF {
            x: w - 16.0 * s - lado,
            y: medio - lado / 2.0,
            ancho: lado,
            alto: lado,
        };
        d::boton::boton_icono(
            p,
            &mut e.botones,
            c,
            Accion::VisorSiguiente,
            &mi::CHEVRON_RIGHT,
            false,
            true,
            s,
        );
        pistas.push((c, textos.t("galeria-visor-siguiente")));
    }

    // La barra de arriba, sobre un velo para leerse encima de cualquier
    // captura. Lo que no es boton arrastra la ventana (si no esta a
    // pantalla completa), como la cabecera de la rejilla.
    let alto = BARRA * s;
    let barra = RectF {
        x: 0.0,
        y: 0.0,
        ancho: w,
        alto,
    };
    p.rellenar(barra, negro(0.55));
    if !e.pantalla_completa {
        e.botones.zona(barra, Accion::Mover);
    }
    let boton = d::OBJETIVO_MINIMO * s;
    let y_b = (alto - boton) / 2.0;
    let volver = RectF {
        x: 8.0 * s,
        y: y_b,
        ancho: boton,
        alto: boton,
    };
    d::boton::boton_icono(
        p,
        &mut e.botones,
        volver,
        Accion::VisorCerrar,
        &mi::ARROW_BACK,
        false,
        false,
        s,
    );
    pistas.push((volver, textos.t("galeria-visor-volver")));

    // A la derecha, de fuera adentro: «⋯», pantalla completa, copiar, pinear.
    let completa = if e.pantalla_completa {
        &mi::FULLSCREEN_EXIT
    } else {
        &mi::FULLSCREEN
    };
    let derecha: [(&pindesk_render::icono::Icono, Accion, String); 4] = [
        (&mi::MORE_VERT, Accion::Mas(i), String::new()),
        (
            completa,
            Accion::PantallaCompleta,
            textos.t("galeria-pantalla-completa"),
        ),
        (
            &mi::CONTENT_COPY,
            Accion::BarraCopiar,
            format!("{} (Ctrl+C)", textos.t("galeria-copiar")),
        ),
        (
            &mi::PUSH_PIN,
            Accion::BarraPinear,
            format!("{} (Enter)", textos.t("galeria-pinear")),
        ),
    ];
    let mut x = w - 8.0 * s;
    for (icono, accion, rotulo) in derecha {
        x -= boton;
        let c = RectF {
            x,
            y: y_b,
            ancho: boton,
            alto: boton,
        };
        d::boton::boton_icono(p, &mut e.botones, c, accion, icono, false, false, s);
        if !rotulo.is_empty() {
            pistas.push((c, rotulo));
        }
        x -= 4.0 * s;
    }

    // «3 de 40», y a la izquierda el nombre con su fecha.
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("n", (pos + 1) as i64);
    args.set("total", e.vista.len() as i64);
    let cuenta = textos.t_args("galeria-visor-posicion", &args);
    let tam = d::LETRA_CUERPO * s;
    let (cw, ch) = p.medir_texto(&cuenta, tam);
    let xc = x - 12.0 * s - cw;
    p.texto(&cuenta, xc, (alto - ch) / 2.0, tam, d::pal().cuerpo);
    let nombre = entrada
        .ruta
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let x_nombre = volver.x + volver.ancho + 12.0 * s;
    let hueco = (xc - 16.0 * s - x_nombre).max(0.0);
    if hueco > 40.0 * s {
        p.con_recorte(
            RectF {
                x: x_nombre,
                y: 0.0,
                ancho: hueco,
                alto,
            },
            |p| {
                let (_, nh) = p.medir_texto(&nombre, tam);
                crate::lecciones::ui::negrita(
                    p,
                    &nombre,
                    x_nombre,
                    (alto - nh) / 2.0,
                    tam,
                    hueco,
                    d::pal().texto,
                );
            },
        );
    }
    if let Some((c, t)) = pistas
        .into_iter()
        .find(|(c, _)| dentro(*c, e.botones.raton))
    {
        pista(p, e, c, &t, todo, s);
    }
    if let Some(a) = &e.aviso {
        d::aviso::pintar(a, p, &mut e.botones, todo, s);
    }
}
