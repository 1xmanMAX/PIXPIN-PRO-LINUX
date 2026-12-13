//! **Deslizar con dos dedos, en el chat** (21-nov-2026, el dueño: los gestos
//! de dos dedos del panel tactil de Telegram Desktop, «como Telegram»).
//!
//! Las cuentas (el eje, el umbral, el salto, la vuelta) son de
//! `pindesk_ui::deslizar`; aqui solo lo que es de esta ventana:
//!
//! - **Que hay debajo** al decidirse el gesto ([`destinos`]): un mensaje
//!   que responder (dedos a la izquierda sobre una burbuja) y adonde lleva
//!   volver o ir adelante segun lo que este abierto:
//!   - con un menu delante, volver lo cierra;
//!   - sobre la columna de la lista, el interruptor **Chat · Funciones**:
//!     adelante pone Funciones y volver, Chat;
//!   - con la ficha del chat abierta, **sus pestanas** (Fotos, Videos,
//!     Archivos, Enlaces...): volver es la de la izquierda y, desde la
//!     primera, cerrar la ficha; adelante, la de la derecha. Con una cosa
//!     en grande, **la anterior y la siguiente**, como el visor de Telegram;
//!     volver desde la primera vuelve a la rejilla;
//!   - con la letra, la biblioteca o una mini-app en el sitio del
//!     historial, volver las cierra; con la lupa encendida, la apaga;
//!   - sobre la fila de las asignaturas, **sus chips** como pestanas
//!     («Todas», y una por asignatura);
//!   - y si no, volver es **salir del chat a la lista**, como el circulo de
//!     la flecha de la cabecera.
//! - **Hacerlo** al levantar los dedos pasado el umbral ([`ir`]); con los
//!   dedos puestos no se hace nada (`pindesk_shell::panel_tactil`).
//! - **Pintarlo**: la flecha de responder a la derecha de la burbuja
//!   ([`pintar_flecha`]) y el circulo con el chevron que entra por el borde
//!   ([`pintar_disco`]), con los colores del tema (los de Aurora, de dia y
//!   de noche, si esta puesto).

use pindesk_geom::{Punto, Rect};
use pindesk_proyecto::cuaderno::Seccion;
use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Pintor, RectF};
use pindesk_store::Ubicacion;
use pindesk_ui::chat::Disposicion;
use pindesk_ui::deslizar::{self as ui, Pintado, Sentido, Tipo};
use pindesk_ui::info::Cosa;

use super::funciones::Funciones;
use super::interruptor::Parte;
use super::{Abierto, Tema, area_del_historial, asignaturas, cerrar_mini, ficha_del_chat};

/// Lo que mide el circulo de volver, en pixeles logicos: entra hasta la
/// mitad (`ui::disco`), asi que se ven 36.
const DISCO: f32 = 72.0;
/// El chevron de dentro.
const CHEVRON: f32 = 26.0;
/// El circulo de la flecha de responder.
const FLECHA: f32 = 30.0;

/// Adonde lleva volver o ir adelante.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Ir {
    CerrarMenu,
    /// El interruptor de la barra: `true` pone Funciones; `false`, Chat.
    Funciones(bool),
    /// Otra pestana de la ficha del chat.
    Pestana(Seccion),
    CerrarFicha,
    /// Otra cosa en grande en la ficha.
    Cosa(Cosa),
    /// De la cosa en grande a la rejilla.
    CerrarPrevia,
    /// La letra, la biblioteca o la mini-app.
    CerrarVista,
    CerrarLupa,
    /// Otro chip de la fila de las asignaturas (`None`: «Todas»).
    Asignatura(Option<String>),
    /// Salir del chat a la lista.
    SalirDelChat,
}

/// Lo que puede hacer el gesto que empieza, y en que columna (el circulo
/// entra por su borde).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Destinos {
    /// El id del mensaje de debajo, si se le puede responder.
    pub responder: Option<String>,
    pub atras: Option<Ir>,
    pub adelante: Option<Ir>,
    pub zona: Rect,
}

impl Default for Destinos {
    fn default() -> Self {
        Self {
            responder: None,
            atras: None,
            adelante: None,
            zona: Rect {
                x: 0,
                y: 0,
                ancho: 0,
                alto: 0,
            },
        }
    }
}

impl Destinos {
    /// Lo que hara un gesto con los dedos hacia `sentido`: a la izquierda
    /// sobre un mensaje, responder; si no, ir adelante; a la derecha, volver.
    pub(super) fn tipo(&self, sentido: Sentido) -> Option<Tipo> {
        match sentido {
            Sentido::Izquierda if self.responder.is_some() => Some(Tipo::Responder),
            Sentido::Izquierda => self.adelante.is_some().then_some(Tipo::Adelante),
            Sentido::Derecha => self.atras.is_some().then_some(Tipo::Atras),
        }
    }

    /// Lo que se hace al soltar pasado el umbral.
    pub(super) fn ir(&self, tipo: Tipo) -> Option<Ir> {
        match tipo {
            Tipo::Responder => None,
            Tipo::Atras => self.atras.clone(),
            Tipo::Adelante => self.adelante.clone(),
        }
    }
}

/// La anterior (`paso` -1) o la siguiente (+1) de una lista de pestanas.
fn vecina<T: Clone>(lista: &[T], k: usize, paso: i32) -> Option<T> {
    let j = usize::try_from(k as i64 + paso as i64).ok()?;
    lista.get(j).cloned()
}

/// **Que hay bajo el raton** (`l`, en coordenadas de la ventana) cuando el
/// gesto se decide de lado. `ocupado`: hay algo esperando delante (un envio
/// por confirmar, la hora a mano, quien llama) y el gesto no toca nada.
pub(super) fn destinos(
    a: Option<&Abierto>,
    d: &Disposicion,
    escala: u32,
    l: Punto,
    menu_abierto: bool,
    funciones: &Funciones,
    ocupado: bool,
) -> Destinos {
    let mut x = Destinos {
        zona: d.chat,
        ..Default::default()
    };
    if ocupado {
        return x;
    }
    if menu_abierto {
        x.atras = Some(Ir::CerrarMenu);
        return x;
    }
    if d.lista.contiene(l) || funciones.contiene(l) {
        x.zona = d.lista;
        match funciones.parte() {
            Parte::Funciones => x.atras = Some(Ir::Funciones(false)),
            Parte::Chat => x.adelante = Some(Ir::Funciones(true)),
            // Mesa tapa la lista: sus dos dedos son suyos.
            Parte::Mesa => {}
        }
        return x;
    }
    let Some(a) = a.filter(|_| d.chat.contiene(l)) else {
        return x;
    };
    // Lo que se arrastra o se dibuja en vivo es de su gesto.
    if a.vivo.is_some() || a.comentando.is_some() || a.llevar.is_some() {
        return x;
    }
    if let Some(seccion) = a.info {
        if a.info_abierta.is_some() {
            x.atras = Some(
                ficha_del_chat::vecina(a, -1)
                    .map(Ir::Cosa)
                    .unwrap_or(Ir::CerrarPrevia),
            );
            x.adelante = ficha_del_chat::vecina(a, 1).map(Ir::Cosa);
        } else {
            let lista: Vec<Seccion> = ficha_del_chat::pestanas(a)
                .into_iter()
                .map(|(s, _)| s)
                .collect();
            let k = lista.iter().position(|s| *s == seccion).unwrap_or(0);
            x.atras = Some(vecina(&lista, k, -1).map_or(Ir::CerrarFicha, Ir::Pestana));
            x.adelante = vecina(&lista, k, 1).map(Ir::Pestana);
        }
        return x;
    }
    if a.letra.is_some() || a.biblioteca.is_some() || a.mini.is_some() {
        x.atras = Some(Ir::CerrarVista);
        return x;
    }
    if a.busqueda.is_some() {
        x.atras = Some(Ir::CerrarLupa);
        return x;
    }
    if let Some(fila) = asignaturas::fila(d, a, escala)
        && fila.contiene(l)
    {
        let mut lista: Vec<Option<String>> = vec![None];
        lista.extend(asignaturas::chips(a).into_iter().map(|c| Some(c.nombre)));
        let k = match a.asignaturas.filtro.as_deref() {
            None => 0,
            Some(f) => lista
                .iter()
                .position(|c| {
                    c.as_deref()
                        .is_some_and(|n| pindesk_proyecto::asignatura::mismo(f, n))
                })
                .unwrap_or(0),
        };
        x.atras = vecina(&lista, k, -1).map(Ir::Asignatura);
        x.adelante = vecina(&lista, k, 1).map(Ir::Asignatura);
        return x;
    }
    // La burbuja de debajo, como la busca un clic.
    let area = area_del_historial(d, a, escala);
    if area.contiene(l) {
        let c = a.colocado.borrow();
        let scroll = a
            .scroll
            .unwrap_or_else(|| pindesk_ui::historial::scroll_maximo(area, a.alto.get()));
        x.responder = pindesk_ui::historial::mensaje_en(area, &c.puestos, scroll, l)
            .and_then(|cual| c.mensaje(cual))
            .and_then(|i| a.mensajes.get(i))
            .map(|m| m.id.clone());
    }
    x.atras = Some(Ir::SalirDelChat);
    x
}

/// **Volver o ir adelante.** Lo que es del bucle (cerrar el menu, salir del
/// chat, que guarda los borradores y la lista) lo devuelve para que lo haga
/// el.
pub(super) fn ir(
    ir: Ir,
    a: Option<&mut Abierto>,
    funciones: &mut Funciones,
    ubicacion: &Ubicacion,
    yo: &str,
) -> Option<Ir> {
    match ir {
        Ir::CerrarMenu | Ir::SalirDelChat => return Some(ir),
        Ir::Funciones(si) => funciones.elegir(if si { Parte::Funciones } else { Parte::Chat }),
        otra => {
            let a = a?;
            match otra {
                Ir::Pestana(s) => {
                    a.info = Some(s);
                    a.scroll_info = 0;
                    a.nav_info.foco.set(None);
                }
                Ir::CerrarFicha => {
                    a.info = None;
                    a.info_abierta = None;
                    a.buscando_info = false;
                    a.busqueda_info.vaciar();
                }
                Ir::Cosa(c) => a.info_abierta = Some(c),
                Ir::CerrarPrevia => a.info_abierta = None,
                Ir::CerrarVista => {
                    if a.mini.is_some() {
                        cerrar_mini(ubicacion, a);
                    } else if a.biblioteca.is_some() {
                        a.biblioteca = None;
                    } else {
                        a.letra = None;
                    }
                }
                Ir::CerrarLupa => {
                    a.busqueda = None;
                    a.por_etiqueta = None;
                    a.scroll = None;
                }
                Ir::Asignatura(cual) => asignaturas::elegir(a, cual, yo),
                Ir::CerrarMenu | Ir::Funciones(_) | Ir::SalirDelChat => {}
            }
        }
    }
    None
}

fn con_alfa(c: Color, alfa: f32) -> Color {
    Color { a: c.a * alfa, ..c }
}

/// La onda que se abre alrededor de un circulo al pasar el umbral.
fn pintar_onda(p: &Pintor, centro: (f32, f32), radio: f32, d: &Pintado, color: Color, e: f32) {
    if let Some(o) = d.onda {
        p.anillo(
            centro,
            radio + o.crece * e,
            (1.5 * e).max(1.0),
            con_alfa(color, o.opacidad * 0.8),
        );
    }
}

/// **La flecha de responder**, a la derecha de la burbuja ya corrida (en el
/// hueco que deja): sale de la nada y crece con los dedos; pasado el umbral
/// se infla (`ui::inflar`), llena del color de enviar, con su onda.
pub(super) fn pintar_flecha(p: &Pintor, tema: &Tema, burbuja: Rect, d: &Pintado, e: f32) {
    let opacidad = d.opacidad();
    if opacidad <= 0.01 || d.escala_icono <= 0.01 {
        return;
    }
    let lado = FLECHA * e * d.escala_icono;
    let hueco = d.traslacion * e;
    let cx = burbuja.derecha() as f32 + (hueco / 2.0).max(FLECHA * e / 2.0 + 4.0 * e);
    let cy = burbuja.y as f32 + burbuja.alto as f32 / 2.0;
    let (fondo, tinta) = if d.alcanzado {
        (tema.enviar, tema.texto_elegido)
    } else {
        (tema.circulo, tema.circulo_icono)
    };
    pintar_onda(p, (cx, cy), lado / 2.0, d, tema.enviar, e);
    p.circulo((cx, cy), lado / 2.0, con_alfa(fondo, opacidad));
    let icono = lado * 0.6;
    p.icono(
        &mi::REPLY,
        RectF {
            x: cx - icono / 2.0,
            y: cy - icono / 2.0,
            ancho: icono,
            alto: icono,
        },
        con_alfa(tinta, opacidad),
    );
}

/// Los colores del circulo de volver: su papel y su filete, el chevron, y
/// lleno (con su tinta) pasado el umbral.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ColoresDelDisco {
    pub fondo: Color,
    pub borde: Color,
    pub tinta: Color,
    pub lleno: Color,
    pub tinta_llena: Color,
}

impl ColoresDelDisco {
    /// Los de Aurora, de dia o de noche, para las ventanas sin tema propio
    /// (el pase de diapositivas): los de sus barras flotantes.
    pub(crate) fn aurora(noche: bool) -> Self {
        let b = pindesk_ui::aurora::barra(pindesk_ui::aurora::juego(noche));
        let hex = crate::caja_dibujo::hex;
        Self {
            fondo: hex(b.fondo),
            borde: hex(b.borde),
            tinta: hex(b.tinta),
            lleno: hex(b.acento),
            tinta_llena: hex(0xFFFFFF),
        }
    }

    fn del_tema(tema: &Tema) -> Self {
        Self {
            fondo: tema.pildora,
            borde: tema.pildora_borde,
            tinta: tema.pildora_texto,
            lleno: tema.enviar,
            tinta_llena: tema.texto_elegido,
        }
    }
}

/// **El circulo de volver** (o de ir adelante) con los colores del chat.
pub(super) fn pintar_disco(p: &Pintor, tema: &Tema, zona: Rect, d: &Pintado, e: f32) {
    pintar_disco_con(p, &ColoresDelDisco::del_tema(tema), zona, d, e);
}

/// **El circulo de volver** (o de ir adelante), entrando por el borde
/// izquierdo (o derecho) de `zona`, a media altura, tras los dedos. Sale de
/// la nada y crece con ellos; pasado el umbral se infla entero (el circulo
/// y su chevron, `ui::inflar`) y se queda lleno mientras siguen puestos. No
/// se pulsa: solo dice que soltar ya vuelve.
pub(crate) fn pintar_disco_con(p: &Pintor, c: &ColoresDelDisco, zona: Rect, d: &Pintado, e: f32) {
    let opacidad = d.opacidad();
    let k = d.escala_icono;
    if opacidad <= 0.01 || k <= 0.01 || zona.ancho == 0 || zona.alto == 0 {
        return;
    }
    let lado = DISCO * e;
    let desde_el_borde = ui::disco(d.ratio, lado);
    let adelante = d.tipo == Tipo::Adelante;
    let izquierda = if adelante {
        zona.derecha() as f32 - desde_el_borde - lado
    } else {
        zona.x as f32 + desde_el_borde
    };
    let centro = (
        izquierda + lado / 2.0,
        zona.y as f32 + zona.alto as f32 / 2.0,
    );
    // El chevron, en la mitad que asoma (inflandose con el circulo, desde
    // su centro).
    let chevron_x = if adelante {
        centro.0 - lado * 0.25 * k
    } else {
        centro.0 + lado * 0.25 * k
    };
    let radio = lado / 2.0 * k;
    let (fondo, tinta) = if d.alcanzado {
        (c.lleno, c.tinta_llena)
    } else {
        (c.fondo, c.tinta)
    };
    p.empujar_recorte(RectF {
        x: zona.x as f32,
        y: zona.y as f32,
        ancho: zona.ancho as f32,
        alto: zona.alto as f32,
    });
    pintar_onda(p, centro, radio, d, c.lleno, e);
    p.circulo(centro, radio, con_alfa(c.borde, opacidad));
    p.circulo(
        centro,
        (radio - (0.55 * e).max(1.0)).max(0.0),
        con_alfa(fondo, opacidad),
    );
    let icono = CHEVRON * e * k;
    p.icono(
        if adelante {
            &mi::CHEVRON_RIGHT
        } else {
            &mi::CHEVRON_LEFT
        },
        RectF {
            x: chevron_x - icono / 2.0,
            y: centro.1 - icono / 2.0,
            ancho: icono,
            alto: icono,
        },
        con_alfa(tinta, opacidad),
    );
    p.soltar_recorte();
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_vecina_de_una_lista_de_pestanas() {
        let l = ["a", "b", "c"];
        assert_eq!(vecina(&l, 0, -1), None);
        assert_eq!(vecina(&l, 0, 1), Some("b"));
        assert_eq!(vecina(&l, 2, 1), None);
        assert_eq!(vecina(&l, 2, -1), Some("b"));
    }

    #[test]
    fn el_sentido_decide_que_hace_el_gesto() {
        let mut x = Destinos {
            responder: Some("m1".into()),
            atras: Some(Ir::SalirDelChat),
            ..Default::default()
        };
        assert_eq!(x.tipo(Sentido::Izquierda), Some(Tipo::Responder));
        assert_eq!(x.tipo(Sentido::Derecha), Some(Tipo::Atras));
        assert_eq!(x.ir(Tipo::Atras), Some(Ir::SalirDelChat));
        assert_eq!(x.ir(Tipo::Responder), None);
        // Sin mensaje debajo, a la izquierda es ir adelante, si lo hay.
        x.responder = None;
        assert_eq!(x.tipo(Sentido::Izquierda), None);
        x.adelante = Some(Ir::Funciones(true));
        assert_eq!(x.tipo(Sentido::Izquierda), Some(Tipo::Adelante));
        assert_eq!(x.ir(Tipo::Adelante), Some(Ir::Funciones(true)));
    }
}
