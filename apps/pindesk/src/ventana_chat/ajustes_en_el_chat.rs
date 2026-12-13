//! **Los ajustes dentro de la ventana del chat** (8-dic-2026, el dueno:
//! «le doy clic a Configuración y rápidamente está ahí, dentro de la misma
//! ventana del chat, como en Telegram: muy detallada, con letras grandes y
//! buena separación; tu usuario arriba, luego todos los puntos de
//! configuración con iconos grandes, claros, alusivos al tema»).
//!
//! - **El engranaje** va en la barra inferior de la lista (o, sin ella, en
//!   la fila del buscador), y abre y cierra el panel.
//! - **La cuenta solo esta aqui** (Android 0.286, 12-dic-2026, el usuario:
//!   «el usuario tiene que estar dentro de Ajustes»): la cabecera de arriba
//!   es lo primero; sin sesion, «Iniciar sesión» abre la ventana de entrar;
//!   con ella, Ajustes › Cuenta (con «Cerrar sesión»).
//! - **El panel** tapa todo lo de debajo de la barra, con una columna
//!   centrada: «←» y «Ajustes»; el buscador (lo que se teclee va siempre a
//!   el); la cabecera con el usuario (circulo con la inicial, nombre y
//!   correo; sin sesion, «Iniciar sesión»; sin servidor en la compilacion,
//!   nada); las secciones en tarjetas, cada una con su icono en blanco sobre
//!   un cuadrito de color; y la version abajo.
//! - **Pulsar una seccion la abre aqui mismo** (9-dic-2026, el dueno:
//!   «quiero que TODAS las configuraciones se abran dentro de la misma
//!   ventana [...] como en Telegram»): su contenido de siempre (las filas,
//!   los interruptores, los atajos, las cajas) es una
//!   `ventana_ajustes::Sesion` que se pinta en una columna centrada del
//!   panel, con «←» y Esc para volver a la lista; lo cambiado se guarda al
//!   volver. Nada de la logica de los ajustes se duplica aqui. Buscando,
//!   ademas de las secciones que casan, «Buscar en todos los ajustes»
//!   ensena lo que encuentra en todas, y cada resultado lleva a su ajuste.
//! - **Sincronizar** (el boton de la fila del buscador, o cualquier pedido
//!   de su pantalla) tambien va aqui: `sincronizar::EnElChat`, la pantalla
//!   del movil en su columna.
//! - **Teclado**: flechas arriba y abajo recorren, Intro abre (sin nada
//!   elegido, lo primero que se ve), Esc vacia lo escrito y, vacio, vuelve
//!   al chat; «←» tambien.
//! - **Atras por el mismo camino** (11-dic-2026, `ui::Camino`): lo abierto
//!   directamente desde el chat (Sincronizar, la cuenta) vuelve al chat;
//!   lo abierto desde la lista, a la lista; y lo de en medio, en orden. Con
//!   «←», Esc, el boton de atras del raton y Alt+←.
//!
//! Las cuentas (las entradas, sus grupos, colores, el buscador, donde cae
//! cada cosa y la rueda) son de `pindesk_ui::ajustes_en_el_chat`, con sus
//! pruebas; aqui se pinta y se hace lo pulsado.

use std::cell::{Cell, RefCell};
use std::time::Instant;

use pindesk_geom::{Punto, Rect};
use pindesk_render::icono::Icono;
use pindesk_render::{Color, Pintor, RectF};
use pindesk_shell::overlay::EventoOverlay;
use pindesk_store::{Catalogo, Ubicacion};
use pindesk_ui::ajustes_en_el_chat::{
    self as ui, Camino, Contenido, Entrada, Hueco, Lugar, Panel, Que,
};
use pindesk_ui::chat::Disposicion;
use pindesk_ui::cuenta_en_la_barra::{self as cuenta_ui, Boton};
use windows::Win32::Foundation::HWND;

use crate::sincronizar;
use crate::ventana_ajustes;

use super::{Tema, colores_de_caja, con_alfa, encoger, hex, mezclar_color, mi, redaccion, rf};

const VK_ENTRAR: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_REPAG: u32 = 0x21;
const VK_AVPAG: u32 = 0x22;
const VK_ARRIBA: u32 = 0x26;
const VK_ABAJO: u32 = 0x28;

/// **Si una entrada se ve** en esta edicion: la restringida esconde lo que
/// el catalogo oculta (como la bandeja).
fn se_ve(e: Entrada) -> bool {
    use pindesk_cuenta::ids;
    match e {
        Entrada::Sincro => pindesk_cuenta::ve(ids::SINCRONIZAR),
        Entrada::Asistente => pindesk_cuenta::ve(ids::ASISTENTE),
        Entrada::Captura => pindesk_cuenta::ve(ids::CAPTURAS),
        Entrada::Pinear => pindesk_cuenta::ve(ids::PINES),
        Entrada::Tareas => pindesk_cuenta::ve(ids::TAREAS),
        _ => true,
    }
}

/// **El icono de cada entrada**: el mismo de su seccion; el idioma, la bola
/// del mundo.
fn icono(e: Entrada) -> &'static Icono {
    match e {
        Entrada::Idioma => &mi::PUBLIC,
        otra => ventana_ajustes::icono_de_seccion(otra.seccion()).unwrap_or(&mi::SETTINGS),
    }
}

/// Lo de la cuenta que ensena la cabecera.
struct DeLaCuenta {
    boton: Boton,
    nombre: String,
    correo: String,
}

/// **La cabecera del usuario**, sin red (lo guardado de la cuenta). Sin
/// servidor en la compilacion, ninguna (como el boton de la cuenta).
fn de_la_cuenta() -> Option<DeLaCuenta> {
    let f = pindesk_cuenta::ficha();
    let boton = cuenta_ui::boton(
        pindesk_cuenta::configurado(),
        pindesk_cuenta::con_cuenta(),
        f.entrando,
    )?;
    let (nombre, correo) = match f.cuenta {
        Some(c) => (
            c.nombre
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| c.email.clone()),
            c.email,
        ),
        None => (String::new(), String::new()),
    };
    Some(DeLaCuenta {
        boton,
        nombre,
        correo,
    })
}

/// Lo que fue un evento para el panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Respuesta {
    /// No es suyo: que lo atienda el chat (la barra de titulo, los bordes).
    NoEsMio,
    /// Era suyo y ya esta.
    Tragado,
}

/// Lo que hay bajo el raton.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sobre {
    Atras,
    Buscador,
    Cuenta,
    Fila(usize),
}

/// **Lo abierto dentro del panel**, en vez de su ventana de antes.
enum Hospedado<'a> {
    /// Una seccion de los ajustes (o lo hallado en todas).
    Seccion(Box<ventana_ajustes::Sesion<'a>>),
    /// La pantalla de Sincronizar.
    Sincro(Box<sincronizar::EnElChat>),
}

/// Lo que hay que abrir dentro en la siguiente vuelta (hace falta saber
/// donde, y eso lo sabe la vuelta).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PorAbrir {
    /// La seccion (o la busqueda) pedida en `ventana_ajustes`.
    Seccion,
    Sincro,
}

/// **Lo que el panel necesita del chat** para abrir y atender lo de
/// dentro: donde esta todo, la escala, los textos, donde vive todo, la
/// ventana (duena de los dialogos) y lo que mide un texto como el pintor
/// (el motor: `(texto, tam, ancho) -> (ancho, alto)`, en fisicos).
pub(super) struct Anfitrion<'a, 'b> {
    pub d: &'b Disposicion,
    pub escala: u32,
    pub textos: &'a Catalogo,
    pub ubicacion: &'b Ubicacion,
    pub hwnd: HWND,
    pub medir: &'b dyn Fn(&str, f32, f32) -> (f32, f32),
}

impl Anfitrion<'_, '_> {
    fn medir(&self) -> impl Fn(&str, f32, f32) -> (f32, f32) + '_ {
        |texto: &str, tam: f32, ancho: f32| (self.medir)(texto, tam, ancho)
    }
}

/// **El panel de los ajustes**, uno por ventana de chat, y el engranaje de
/// la fila del buscador.
pub(super) struct AjustesEnElChat<'a> {
    abierto: bool,
    consulta: redaccion::CajaLinea,
    scroll: i32,
    /// La fila elegida con las flechas.
    elegida: Option<usize>,
    sobre: Option<Sobre>,
    sucio: bool,
    /// Si la rayita estaba encendida en el ultimo pintado.
    rayita: Cell<bool>,
    /// El raton sobre el engranaje.
    sobre_engranaje: bool,
    /// Lo abierto dentro (pintar lo necesita mutable: Sincronizar apunta
    /// lo pulsable al pintarse).
    dentro: RefCell<Option<Hospedado<'a>>>,
    por_abrir: Option<PorAbrir>,
    /// **Entrada directa** (11-dic-2026, el titulo del chat «Asistente»):
    /// la seccion se abrio sin pasar por la lista, y «atras» vuelve al chat.
    directo: bool,
    /// Los decimales que va dejando la rueda de un panel tactil.
    rueda: pindesk_ui::paso_de_rueda::PasoDeRueda,
    /// **Por donde se llego** a lo de ahora: atras vuelve por el (y con
    /// nada detras, al chat).
    camino: Camino,
    /// Donde estaba la seccion abierta la ultima vez que se miro: si ella
    /// misma pasa a otra (un «ir a» de dentro), la de antes va al camino.
    visto: Option<(usize, String)>,
}

impl Default for AjustesEnElChat<'_> {
    fn default() -> Self {
        AjustesEnElChat {
            abierto: false,
            consulta: redaccion::CajaLinea::nueva(),
            scroll: 0,
            elegida: None,
            sobre: None,
            sucio: false,
            rayita: Cell::new(false),
            sobre_engranaje: false,
            dentro: RefCell::new(None),
            por_abrir: None,
            directo: false,
            rueda: Default::default(),
            camino: Camino::default(),
            visto: None,
        }
    }
}

/// Lo de debajo de la barra de titulo: la lista y el chat, juntos.
fn zona_de(d: &Disposicion) -> Rect {
    let y = d.barra.abajo();
    let abajo = d.lista.abajo().max(d.chat.abajo());
    Rect {
        x: d.barra.x,
        y,
        ancho: d.barra.ancho,
        alto: (abajo - y).max(0) as u32,
    }
}

/// **Donde va una seccion** dentro del panel: su columna y su «ventana».
fn hueco_de_seccion(d: &Disposicion, escala: u32) -> Hueco {
    ui::hueco(
        zona_de(d),
        escala,
        ui::SECCION_MAXIMA,
        ventana_ajustes::OCULTO,
    )
}

/// **Donde va Sincronizar**: la pantalla del movil, centrada.
fn hueco_de_sincro(d: &Disposicion, escala: u32) -> Hueco {
    ui::hueco(zona_de(d), escala, ui::SINCRONIZAR_MAXIMA, 0.0)
}

fn medidas(h: &Hueco, escala: u32) -> ventana_ajustes::Medidas {
    ventana_ajustes::Medidas {
        ancho: h.ancho,
        alto: h.alto,
        e: escala as f32 / 100.0,
    }
}

impl<'a> AjustesEnElChat<'a> {
    /// Si el panel esta puesto.
    pub(super) fn abierto(&self) -> bool {
        self.abierto
    }

    /// Si hay algo abierto dentro (una seccion o Sincronizar).
    fn con_algo_dentro(&self) -> bool {
        self.dentro.borrow().is_some() || self.por_abrir.is_some()
    }

    /// **El engranaje**: pone o quita el panel.
    pub(super) fn alternar(&mut self) {
        if self.abierto {
            self.cerrar();
        } else {
            self.poner();
        }
    }

    /// Pone el panel en la lista, si no estaba.
    fn poner(&mut self) {
        if !self.abierto {
            self.abierto = true;
            self.camino.vaciar();
            self.consulta.vaciar();
            self.consulta.despertar();
            self.scroll = 0;
            self.elegida = None;
            self.sobre = None;
        }
        self.sucio = true;
    }

    /// **Solo los ajustes del asistente** (11-dic-2026, el dueno: «en
    /// Android, cuando entras al asistente y le das clic al titulo, te
    /// aparece la configuracion del asistente, aparte de la del resto del
    /// sistema»). Pulsar el titulo del chat «Asistente» abre aqui mismo la
    /// seccion «Asistente» de siempre (las mismas filas de
    /// `ventana_ajustes`), sin la portada ni las demas secciones; «←» y Esc
    /// vuelven al chat, no a la lista.
    pub(super) fn abrir_solo_asistente(&mut self) {
        self.poner();
        self.soltar_dentro();
        ventana_ajustes::ir_a_las_claves();
        self.por_abrir = Some(PorAbrir::Seccion);
        // Sin nada detras: atras vuelve al chat del asistente.
        self.camino.vaciar();
        self.directo = true;
    }

    /// **Lo pedido desde fuera** (la bandeja, «Ajustes…» de cualquier
    /// sitio, Sincronizar): el panel, y dentro lo pedido si lo hay.
    ///
    /// **Atras por el mismo camino**: con el panel cerrado (el boton de
    /// Sincronizar o el de la cuenta del chat), lo pedido no tiene nada
    /// detras y atras sale al chat; con algo ya abierto (una seccion que
    /// pide Sincronizar), atras vuelve a ello.
    pub(super) fn pedido(&mut self, que: super::Dentro) {
        let antes = self.abierto.then(|| self.lugar_de_ahora());
        self.poner();
        self.directo = false;
        match que {
            super::Dentro::Ajustes if ventana_ajustes::hay_algo_pedido() => {
                // Con una seccion ya abierta, ella misma se cambia a la
                // pedida en su vuelta (y el cambio se apunta al verlo).
                if !matches!(*self.dentro.borrow(), Some(Hospedado::Seccion(_))) {
                    if let Some(l) = antes {
                        self.camino.ir(l);
                    }
                    self.soltar_dentro();
                    self.por_abrir = Some(PorAbrir::Seccion);
                }
            }
            super::Dentro::Ajustes => {
                // La portada: nada detras.
                self.soltar_dentro();
                self.camino.vaciar();
            }
            super::Dentro::Sincronizar => {
                if !matches!(*self.dentro.borrow(), Some(Hospedado::Sincro(_))) {
                    if let Some(l) = antes {
                        self.camino.ir(l);
                    }
                    self.soltar_dentro();
                    self.por_abrir = Some(PorAbrir::Sincro);
                }
            }
        }
    }

    /// Lo que se ve ahora en el panel, como sitio al que volver.
    fn lugar_de_ahora(&self) -> Lugar {
        match &*self.dentro.borrow() {
            Some(Hospedado::Seccion(s)) => {
                let (seccion, busqueda) = s.lugar();
                Lugar::Seccion { seccion, busqueda }
            }
            Some(Hospedado::Sincro(_)) => Lugar::Sincro,
            None => match self.por_abrir {
                Some(PorAbrir::Sincro) => Lugar::Sincro,
                _ => Lugar::Lista,
            },
        }
    }

    /// **Si la seccion abierta paso por su cuenta a otra** (un «ir a» de
    /// dentro, un resultado del buscador en otra seccion): la de antes va al
    /// camino, para volver a ella con atras.
    fn notar_el_lugar(&mut self) {
        let ahora = match &*self.dentro.borrow() {
            Some(Hospedado::Seccion(s)) => Some(s.lugar()),
            _ => None,
        };
        if let (Some((antes, busqueda)), Some((seccion, _))) = (self.visto.as_ref(), ahora.as_ref())
            && antes != seccion
        {
            self.camino.ir(Lugar::Seccion {
                seccion: *antes,
                busqueda: busqueda.clone(),
            });
        }
        self.visto = ahora;
    }

    /// **Atras**: a lo de antes por el mismo camino; sin nada detras, al
    /// chat.
    fn atras(&mut self) {
        self.sucio = true;
        match self.camino.atras() {
            None => self.cerrar(),
            Some(Lugar::Lista) => {
                self.soltar_dentro();
                self.consulta.despertar();
            }
            Some(Lugar::Sincro) => {
                self.soltar_dentro();
                self.por_abrir = Some(PorAbrir::Sincro);
            }
            Some(Lugar::Seccion { seccion, busqueda }) => {
                let mut dentro = self.dentro.borrow_mut();
                if let Some(Hospedado::Seccion(s)) = dentro.as_mut() {
                    // La misma sesion, en la seccion de antes (sin apuntar
                    // el cambio: es volver, no ir).
                    s.ir_a(seccion, &busqueda);
                    self.visto = Some(s.lugar());
                } else {
                    drop(dentro);
                    self.soltar_dentro();
                    ventana_ajustes::pedir_lugar(seccion, &busqueda);
                    self.por_abrir = Some(PorAbrir::Seccion);
                }
            }
        }
    }

    /// De vuelta a la lista: lo de dentro se suelta (y una seccion guarda
    /// lo cambiado al soltarse).
    fn soltar_dentro(&mut self) {
        self.por_abrir = None;
        self.visto = None;
        if self.dentro.borrow_mut().take().is_some() {
            self.sucio = true;
        }
    }

    /// De vuelta al chat («←», Esc, el engranaje otra vez).
    pub(super) fn cerrar(&mut self) {
        self.soltar_dentro();
        self.directo = false;
        self.camino.vaciar();
        if self.abierto {
            self.abierto = false;
            self.consulta.vaciar();
            self.sobre = None;
            self.elegida = None;
            self.sucio = true;
        }
    }

    /// Lo que va en el panel ahora: sin buscar, la cabecera, las secciones
    /// en sus grupos y el pie; buscando, lo hallado y «Buscar en todos».
    fn grupos(&self, textos: &Catalogo) -> (Vec<Vec<Que>>, bool) {
        let entradas = ui::visibles(se_ve);
        let consulta = self.consulta.trim();
        if consulta.is_empty() {
            return (ui::agrupar(&entradas), false);
        }
        let dichas: Vec<(Entrada, String, String)> = entradas
            .iter()
            .map(|e| {
                (
                    *e,
                    textos.t(&e.clave_titulo()),
                    textos.t(&e.clave_detalle()),
                )
            })
            .collect();
        (ui::grupos_buscando(&ui::buscar(consulta, &dichas)), true)
    }

    /// **Donde cae todo** en el chat de ahora (nada si no se ve o no cabe).
    fn colocar(&self, d: &Disposicion, escala: u32, textos: &Catalogo) -> Option<Panel> {
        if !self.abierto {
            return None;
        }
        let zona = zona_de(d);
        if zona.ancho == 0 || zona.alto == 0 {
            return None;
        }
        let (grupos, buscando) = self.grupos(textos);
        let c = Contenido {
            cuenta: !buscando && de_la_cuenta().is_some(),
            grupos: &grupos,
            con_detalle: buscando,
            pie: !buscando,
        };
        Some(ui::disponer(zona, escala, c, self.scroll))
    }

    fn lo_de_debajo(&self, panel: &Panel, l: Punto) -> Option<Sobre> {
        if panel.atras.contiene(l) {
            Some(Sobre::Atras)
        } else if panel.buscador.contiene(l) {
            Some(Sobre::Buscador)
        } else if let Some(i) = panel.indice_en(l) {
            Some(Sobre::Fila(i))
        } else if panel.en(l) == Some(Que::Cuenta) {
            Some(Sobre::Cuenta)
        } else {
            None
        }
    }

    /// Si el raton esta sobre el buscador (el cursor de texto).
    pub(super) fn sobre_el_buscador(&self) -> bool {
        self.abierto && !self.con_algo_dentro() && self.sobre == Some(Sobre::Buscador)
    }

    /// **Hace lo pulsado**: la cuenta, una seccion o buscar en todo. Todo
    /// se abre aqui dentro en la siguiente vuelta.
    fn hacer(&mut self, q: Que) {
        match q {
            Que::Cuenta => match de_la_cuenta().map(|c| c.boton) {
                // Con sesion, su seccion; sin ella, entrar (la hoja de
                // entrar con Google o con el codigo por correo).
                Some(Boton::Cuenta) => {
                    ventana_ajustes::ir_a_seccion("cuenta");
                    self.camino.ir(Lugar::Lista);
                    self.por_abrir = Some(PorAbrir::Seccion);
                }
                // Sin sesion, la ventana de entrar de siempre (Google o el
                // codigo por correo).
                Some(Boton::IniciarSesion | Boton::Entrando) => crate::hoja_pro::iniciar_sesion(),
                None => {}
            },
            Que::Entrada(e) => {
                ventana_ajustes::ir_a_seccion(e.seccion());
                self.camino.ir(Lugar::Lista);
                self.por_abrir = Some(PorAbrir::Seccion);
            }
            Que::BuscarEnTodo => {
                ventana_ajustes::buscar(self.consulta.trim());
                self.camino.ir(Lugar::Lista);
                self.por_abrir = Some(PorAbrir::Seccion);
            }
        }
        self.sucio = true;
    }

    /// **Abre lo pedido** ya que se sabe donde (en la vuelta o en el primer
    /// evento).
    fn abrir_lo_pedido(&mut self, an: &Anfitrion<'a, '_>) {
        let Some(que) = self.por_abrir.take() else {
            return;
        };
        self.sucio = true;
        let nuevo = match que {
            PorAbrir::Seccion => {
                let h = hueco_de_seccion(an.d, an.escala);
                Hospedado::Seccion(Box::new(ventana_ajustes::Sesion::nueva(
                    an.textos,
                    an.ubicacion,
                    an.hwnd,
                    medidas(&h, an.escala),
                    &an.medir(),
                )))
            }
            PorAbrir::Sincro => match sincronizar::EnElChat::nueva(an.ubicacion) {
                Ok(s) => Hospedado::Sincro(Box::new(s)),
                Err(e) => {
                    tracing::warn!(?e, "no se pudo abrir Sincronizar en el chat");
                    return;
                }
            },
        };
        self.dentro.replace(Some(nuevo));
        self.visto = None;
        self.notar_el_lugar();
    }

    /// **Un evento con el panel puesto** (`l`, sus puntos ya en la ventana;
    /// `cursor`, donde esta el raton ahora). Lo de la barra de titulo y los
    /// bordes de la ventana no es suyo (`en_el_borde`); el teclado entero,
    /// si.
    pub(super) fn evento(
        &mut self,
        ev: &EventoOverlay,
        l: impl Fn(Punto) -> Punto,
        cursor: Punto,
        an: &Anfitrion<'a, '_>,
        en_el_borde: bool,
    ) -> Respuesta {
        let (d, escala, textos) = (an.d, an.escala, an.textos);
        let Some(panel) = self.colocar(d, escala, textos) else {
            return Respuesta::NoEsMio;
        };
        // Lo del raton fuera del panel (la barra de titulo) o en el borde de
        // la ventana no es de nadie de aqui.
        let punto = match *ev {
            EventoOverlay::BotonPulsado(p)
            | EventoOverlay::BotonDerechoPulsado(p)
            | EventoOverlay::BotonCentralPulsado(p)
            | EventoOverlay::RatonMovido(p) => Some(l(p)),
            _ => None,
        };
        if let Some(lp) = punto
            && (en_el_borde || !panel.zona.contiene(lp))
        {
            if matches!(ev, EventoOverlay::RatonMovido(_)) && self.sobre.take().is_some() {
                self.sucio = true;
            }
            return Respuesta::NoEsMio;
        }
        self.abrir_lo_pedido(an);
        if self.dentro.borrow().is_some() {
            self.evento_dentro(ev, &l, cursor, an);
            return Respuesta::Tragado;
        }
        match *ev {
            EventoOverlay::BotonPulsado(p) => {
                let l = l(p);
                self.sucio = true;
                if panel.atras.contiene(l) {
                    self.cerrar();
                } else if panel.buscador.contiene(l) {
                    let shift = pindesk_shell::entrada::modificadores_pulsados().shift;
                    self.consulta.pulsar(l, shift, Instant::now());
                } else if let Some(q) = panel.en(l) {
                    self.elegida = panel.indice_en(l);
                    self.hacer(q);
                    self.abrir_lo_pedido(an);
                }
                Respuesta::Tragado
            }
            EventoOverlay::BotonDerechoPulsado(_) | EventoOverlay::BotonCentralPulsado(_) => {
                Respuesta::Tragado
            }
            EventoOverlay::RatonMovido(p) => {
                let l = l(p);
                if self.consulta.eligiendo() {
                    if self.consulta.arrastrar(l) {
                        self.sucio = true;
                    }
                    return Respuesta::Tragado;
                }
                let sobre = self.lo_de_debajo(&panel, l);
                if sobre != self.sobre {
                    self.sobre = sobre;
                    self.sucio = true;
                }
                Respuesta::Tragado
            }
            EventoOverlay::BotonSoltado(_) if self.consulta.eligiendo() => {
                self.consulta.soltar_raton();
                self.sucio = true;
                Respuesta::Tragado
            }
            EventoOverlay::RuedaHorizontal(_) if panel.zona.contiene(cursor) => Respuesta::Tragado,
            EventoOverlay::Rueda(delta) if panel.zona.contiene(cursor) => {
                let nuevo = panel.con_rueda(&mut self.rueda, delta, escala);
                if nuevo != self.scroll {
                    self.scroll = nuevo;
                    self.sucio = true;
                }
                Respuesta::Tragado
            }
            // Atras desde la portada: al chat.
            EventoOverlay::Tecla { vk, alt, .. } if ui::es_atras(vk, alt) => {
                self.cerrar();
                Respuesta::Tragado
            }
            EventoOverlay::Tecla {
                vk, shift, ctrl, ..
            } => {
                self.tecla(&panel, vk, shift, ctrl);
                self.abrir_lo_pedido(an);
                Respuesta::Tragado
            }
            EventoOverlay::Caracter(c) => {
                if redaccion::se_escribe(c) && self.consulta.caracter(c) {
                    self.al_buscar();
                }
                Respuesta::Tragado
            }
            _ => Respuesta::NoEsMio,
        }
    }

    /// **Un evento para lo de dentro** (una seccion o Sincronizar). Lo del
    /// raton solo dentro de su columna (a los lados no hay nada); el
    /// teclado y la rueda, siempre. Si pide volver, a la lista.
    fn evento_dentro(
        &mut self,
        ev: &EventoOverlay,
        l: &impl Fn(Punto) -> Punto,
        cursor: Punto,
        an: &Anfitrion<'a, '_>,
    ) {
        self.sucio = true;
        let mut dentro = self.dentro.borrow_mut();
        let Some(h) = dentro.as_mut() else {
            return;
        };
        let columna = match h {
            Hospedado::Seccion(_) => hueco_de_seccion(an.d, an.escala),
            Hospedado::Sincro(_) => hueco_de_sincro(an.d, an.escala),
        };
        let del_raton = match *ev {
            EventoOverlay::BotonPulsado(p)
            | EventoOverlay::BotonDerechoPulsado(p)
            | EventoOverlay::BotonCentralPulsado(p) => Some(l(p)),
            EventoOverlay::Rueda(_) | EventoOverlay::RuedaHorizontal(_) => Some(cursor),
            _ => None,
        };
        if del_raton.is_some_and(|p| !columna.columna.contiene(p)) {
            return;
        }
        let local = |p: Punto| columna.local(l(p));
        // «Atras» de navegador: la tecla de atras, el boton de atras del
        // raton (llega como ella) o Alt+←.
        let atras = matches!(*ev, EventoOverlay::Tecla { vk, alt, .. } if ui::es_atras(vk, alt));
        // Ctrl+F en una seccion lleva al buscador de la lista, no atras.
        let al_buscador =
            matches!(*ev, EventoOverlay::Tecla { vk, ctrl: true, .. } if vk == u32::from(b'F'));
        let volver = match h {
            // Grabando un atajo, Alt+← es el atajo que se graba.
            Hospedado::Seccion(s) if atras && !s.grabando() => true,
            Hospedado::Seccion(s) => {
                s.poner_medidas(medidas(&columna, an.escala), &an.medir());
                s.evento(ev, local, &an.medir()) == ventana_ajustes::Salida::Cerrar
            }
            Hospedado::Sincro(s) => {
                // Sincronizar tiene sus propias pantallas: atras es su Esc,
                // que cierra antes lo de encima (una caja, un paso).
                let esc = EventoOverlay::Tecla {
                    vk: VK_ESCAPE,
                    shift: false,
                    ctrl: false,
                    alt: false,
                };
                let ev = if atras { &esc } else { ev };
                s.evento(ev, local, columna.columna.alto as f32, an.escala, an.hwnd)
                    == sincronizar::Salida::Cerrar
            }
        };
        drop(dentro);
        self.notar_el_lugar();
        if volver && al_buscador {
            // Soltarla guarda lo cambiado (`Drop` de la sesion).
            self.soltar_dentro();
            self.camino.vaciar();
            self.consulta.despertar();
        } else if volver {
            self.atras();
        }
    }

    /// Lo buscado cambio: la lista vuelve arriba, sin nada elegido.
    fn al_buscar(&mut self) {
        self.scroll = 0;
        self.elegida = None;
        self.sobre = None;
        self.sucio = true;
    }

    /// Una tecla: Esc, las flechas, las paginas, Intro y las de la caja.
    fn tecla(&mut self, panel: &Panel, vk: u32, shift: bool, ctrl: bool) {
        self.sucio = true;
        match vk {
            VK_ESCAPE => {
                if self.consulta.trim().is_empty() {
                    self.cerrar();
                } else {
                    self.consulta.vaciar();
                    self.al_buscar();
                }
            }
            VK_ARRIBA | VK_ABAJO if !ctrl => {
                self.elegida = ui::mover(self.elegida, vk == VK_ABAJO, panel.filas.len());
                if let Some(i) = self.elegida {
                    self.scroll = panel.para_ver(i);
                }
            }
            VK_REPAG | VK_AVPAG => {
                let paso = panel.lista.alto as i32 * 9 / 10;
                let s = if vk == VK_AVPAG { paso } else { -paso };
                self.scroll = (panel.scroll + s).clamp(0, panel.scroll_maximo);
            }
            VK_ENTRAR if !ctrl => {
                let i = self.elegida.unwrap_or(0);
                if let Some((q, _)) = panel.filas.get(i) {
                    self.hacer(*q);
                }
            }
            _ if redaccion::CajaLinea::es_suya(vk, shift, ctrl) => {
                let antes = self.consulta.texto().to_string();
                super::tecla_en_caja(&mut self.consulta, vk, shift, ctrl);
                if self.consulta.texto() != antes {
                    self.al_buscar();
                }
            }
            _ => {}
        }
    }

    /// **Una vuelta del bucle del chat**: abre lo pedido, deja a lo de
    /// dentro hacer la suya, y dice cuando volver (la rayita del buscador,
    /// lo que se mueve solo) y si hay que repintar.
    pub(super) fn latido(&mut self, an: &Anfitrion<'a, '_>) -> (Option<u32>, bool) {
        if !self.abierto {
            return (None, std::mem::take(&mut self.sucio));
        }
        self.abrir_lo_pedido(an);
        let mut dentro = self.dentro.borrow_mut();
        if let Some(h) = dentro.as_mut() {
            let volver_en = match h {
                Hospedado::Seccion(s) => {
                    let medir = an.medir();
                    s.poner_medidas(
                        medidas(&hueco_de_seccion(an.d, an.escala), an.escala),
                        &medir,
                    );
                    if s.vuelta(&medir) {
                        self.sucio = true;
                    }
                    s.ms_hasta()
                }
                Hospedado::Sincro(s) => {
                    if s.vuelta(an.textos) {
                        self.sucio = true;
                    }
                    // La red no tiene evento de ventana: lo que mandan sus
                    // hilos se mira diez veces por segundo (y mas deprisa si
                    // algo se mueve solo).
                    Some(if s.animando() { 33 } else { 100 })
                }
            };
            drop(dentro);
            // Una seccion pedida desde fuera con otra abierta cambia en su
            // vuelta: la de antes, al camino.
            self.notar_el_lugar();
            return (volver_en, std::mem::take(&mut self.sucio));
        }
        drop(dentro);
        let t = Instant::now();
        if self.consulta.rayita_visible(t) != self.rayita.get() {
            self.sucio = true;
        }
        (
            self.consulta.ms_hasta_parpadeo(t),
            std::mem::take(&mut self.sucio),
        )
    }

    // --- El engranaje de la fila del buscador ------------------------------

    /// Si `l` cae en el engranaje.
    pub(super) fn en_el_engranaje(&self, l: Punto, d: &Disposicion, escala: u32) -> bool {
        d.boton_ajustes(escala).contiene(l)
    }

    /// El raton se movio por la ventana: dice si cambio lo de encima del
    /// engranaje.
    pub(super) fn mover_por_la_cabecera(&mut self, l: Punto, d: &Disposicion, escala: u32) -> bool {
        let ahora = self.en_el_engranaje(l, d, escala);
        let cambia = ahora != self.sobre_engranaje;
        self.sobre_engranaje = ahora;
        cambia
    }

    /// **Pinta el engranaje** en la fila del buscador, redondo y con los
    /// colores del de sincronizar, a su lado.
    pub(super) fn pintar_engranaje(&self, p: &Pintor, d: &Disposicion, tema: &Tema, escala: u32) {
        let r = d.boton_ajustes(escala);
        if r.ancho == 0 {
            return;
        }
        super::pintar_boton_de_la_cabecera(p, r, &mi::SETTINGS, self.sobre_engranaje, tema);
    }

    // --- El panel ---------------------------------------------------------

    /// **Lo pinta** encima de todo lo de debajo de la barra (quien llama,
    /// despues del chat y antes de los menus).
    pub(super) fn pintar(
        &self,
        p: &Pintor,
        d: &Disposicion,
        tema: &Tema,
        escala: u32,
        textos: &Catalogo,
    ) {
        // Con la entrada directa, nunca la portada (ni un instante, antes
        // de que se abra la seccion).
        if self.pintar_dentro(p, d, tema, escala, textos) || self.directo {
            return;
        }
        let Some(panel) = self.colocar(d, escala, textos) else {
            return;
        };
        let e = escala as f32 / 100.0;
        // El fondo entre tarjetas, un punto mas hundido que ellas (el de
        // Telegram), de dia y de noche.
        let fondo = mezclar_color(tema.lista, tema.separador, 0.55);
        p.rellenar(rf(panel.zona), fondo);
        self.pintar_arriba(p, &panel, tema, e, textos);
        p.con_recorte(rf(panel.lista), |p| {
            if let Some(r) = panel.cuenta {
                self.pintar_cuenta(p, r, tema, e, textos);
            }
            for t in &panel.tarjetas {
                p.rellenar_redondeado(rf(*t), ui::TARJETA_RADIO as f32 * e, tema.lista);
            }
            let buscando = !self.consulta.trim().is_empty();
            for (i, (q, r)) in panel.filas.iter().enumerate() {
                if r.abajo() < panel.lista.y || r.y > panel.lista.abajo() {
                    continue;
                }
                // La raya de debajo, si sigue otra fila en su tarjeta.
                let ultima_de_su_tarjeta =
                    panel.filas.get(i + 1).is_none_or(|(_, s)| s.y != r.abajo());
                let estado = Fila {
                    sobre: self.sobre == Some(Sobre::Fila(i)),
                    elegida: self.elegida == Some(i),
                    raya: !ultima_de_su_tarjeta,
                    detalle: buscando,
                };
                self.pintar_fila(p, *q, *r, estado, tema, e, textos);
            }
            if let Some(r) = panel.pie {
                let t = crate::ajustes_cuenta::version_y_edicion();
                let tam = ui::TAM_DETALLE * e;
                let (w, h) = p.medir_texto(&t, tam);
                p.texto(
                    &t,
                    r.x as f32 + (r.ancho as f32 - w).max(0.0) / 2.0,
                    r.y as f32 + (r.alto as f32 - h) / 2.0,
                    tam,
                    tema.apagado,
                );
            }
        });
        self.rayita
            .set(self.consulta.rayita_visible(Instant::now()));
    }

    /// **Lo de dentro**, si lo hay: la zona entera con su fondo y, en su
    /// columna, la seccion o Sincronizar con el origen de su «ventana».
    /// Devuelve si habia algo.
    fn pintar_dentro(
        &self,
        p: &Pintor,
        d: &Disposicion,
        tema: &Tema,
        escala: u32,
        textos: &Catalogo,
    ) -> bool {
        let mut dentro = self.dentro.borrow_mut();
        let Some(h) = dentro.as_mut() else {
            return false;
        };
        let zona = zona_de(d);
        match h {
            Hospedado::Seccion(s) => {
                // La paleta clasica, de dia si el chat va de dia.
                let claro = tema.lista.r + tema.lista.g + tema.lista.b > 1.5;
                p.rellenar(rf(zona), ventana_ajustes::fondo(claro));
                let hueco = hueco_de_seccion(d, escala);
                p.con_recorte(rf(hueco.columna), |p| {
                    p.con_vista_encima(1.0, (hueco.origen.x as f32, hueco.origen.y as f32), |p| {
                        s.pintar(p)
                    });
                });
            }
            Hospedado::Sincro(s) => {
                p.rellenar(rf(zona), crate::v2::pal().fondo);
                let hueco = hueco_de_sincro(d, escala);
                p.con_recorte(rf(hueco.columna), |p| {
                    p.con_vista_encima(1.0, (hueco.origen.x as f32, hueco.origen.y as f32), |p| {
                        s.pintar(p, hueco.columna.ancho, hueco.columna.alto, escala, textos)
                    });
                });
            }
        }
        true
    }

    /// «←», el titulo y el buscador.
    fn pintar_arriba(&self, p: &Pintor, panel: &Panel, tema: &Tema, e: f32, textos: &Catalogo) {
        let a = rf(panel.atras);
        let centro = (a.x + a.ancho / 2.0, a.y + a.alto / 2.0);
        if self.sobre == Some(Sobre::Atras) {
            p.circulo(centro, a.alto / 2.0, tema.fila_sobre);
        }
        let lado = 24.0 * e;
        p.icono(
            &mi::ARROW_BACK,
            RectF {
                x: centro.0 - lado / 2.0,
                y: centro.1 - lado / 2.0,
                ancho: lado,
                alto: lado,
            },
            tema.texto,
        );
        let t = rf(panel.titulo);
        let titulo = textos.t("ajustes2-titulo");
        let tam = ui::TAM_TITULO * e;
        let (_, h) = p.medir_texto(&titulo, tam);
        p.texto_linea(
            &titulo,
            t.x,
            t.y + (t.alto - h) / 2.0,
            tam,
            t.ancho,
            tema.texto,
        );
        // El buscador: tiene siempre el teclado, con el filo del azul.
        let caja = rf(panel.buscador);
        if caja.alto <= 0.0 {
            return;
        }
        let radio = caja.alto / 2.0;
        p.rellenar_redondeado(caja, radio, con_alfa(tema.enviar, 0.85));
        p.rellenar_redondeado(encoger(caja, 1.5 * e), radio - 1.5 * e, tema.lista);
        let lupa = 20.0 * e;
        p.icono(
            &mi::SEARCH,
            RectF {
                x: caja.x + 14.0 * e,
                y: caja.y + (caja.alto - lupa) / 2.0,
                ancho: lupa,
                alto: lupa,
            },
            tema.apagado,
        );
        let hueco = RectF {
            x: caja.x + 44.0 * e,
            ancho: (caja.ancho - 58.0 * e).max(0.0),
            ..caja
        };
        self.consulta.pintar(
            p,
            caja,
            hueco,
            ui::TAM_BUSCADOR * e,
            &textos.t("ajustes2-buscar"),
            &colores_de_caja(tema, tema.texto, tema.apagado),
            true,
            Instant::now(),
        );
    }

    /// La cabecera con el usuario: el circulo, el nombre y el correo.
    fn pintar_cuenta(&self, p: &Pintor, r: Rect, tema: &Tema, e: f32, textos: &Catalogo) {
        let Some(c) = de_la_cuenta() else {
            return;
        };
        let caja = rf(r);
        let fondo = if self.sobre == Some(Sobre::Cuenta) {
            tema.fila_sobre
        } else {
            tema.lista
        };
        p.rellenar_redondeado(caja, ui::TARJETA_RADIO as f32 * e, fondo);
        let lado = ui::CUENTA_CIRCULO as f32 * e;
        let relleno = 16.0 * e;
        let centro = (caja.x + relleno + lado / 2.0, caja.y + caja.alto / 2.0);
        p.circulo(centro, lado / 2.0, tema.enviar);
        match (c.boton, cuenta_ui::inicial(&c.nombre)) {
            (Boton::Cuenta, Some(letra)) => {
                let tam = lado * 0.42;
                let (w, h) = p.medir_texto(&letra, tam);
                p.texto(
                    &letra,
                    centro.0 - w / 2.0,
                    centro.1 - h / 2.0,
                    tam,
                    Color::BLANCO,
                );
            }
            _ => {
                let l = lado * 0.6;
                p.icono(
                    &mi::PERSON,
                    RectF {
                        x: centro.0 - l / 2.0,
                        y: centro.1 - l / 2.0,
                        ancho: l,
                        alto: l,
                    },
                    Color::BLANCO,
                );
            }
        }
        let (titulo, detalle) = match c.boton {
            Boton::Cuenta => (c.nombre.clone(), c.correo.clone()),
            Boton::IniciarSesion => (
                textos.t("cta-iniciar-sesion"),
                textos.t("ajchat-sin-sesion"),
            ),
            Boton::Entrando => (textos.t("entrar-esperando"), textos.t("ajchat-sin-sesion")),
        };
        let x = centro.0 + lado / 2.0 + 16.0 * e;
        let flecha = 20.0 * e;
        let ancho = (caja.x + caja.ancho - relleno - flecha - 8.0 * e - x).max(0.0);
        let tam = ui::TAM_NOMBRE * e;
        let tam2 = ui::TAM_CORREO * e;
        let (_, h1) = p.medir_texto(&titulo, tam);
        let (_, h2) = p.medir_texto(&detalle, tam2);
        let y = caja.y + (caja.alto - h1 - 4.0 * e - h2) / 2.0;
        p.texto_linea(&titulo, x, y, tam, ancho, tema.texto);
        if c.boton == Boton::Cuenta && c.correo == c.nombre {
            // Sin nombre: el correo ya va arriba.
        } else {
            p.texto_linea(&detalle, x, y + h1 + 4.0 * e, tam2, ancho, tema.apagado);
        }
        chevron(p, caja, relleno, flecha, tema.apagado);
    }

    /// Una fila: el cuadrito de color con su icono, el nombre (y, buscando,
    /// su explicacion) y, a la derecha, el valor (el idioma) y la flecha.
    #[allow(clippy::too_many_arguments)] // la fila, como esta y el tema
    fn pintar_fila(
        &self,
        p: &Pintor,
        q: Que,
        r: Rect,
        f: Fila,
        tema: &Tema,
        e: f32,
        textos: &Catalogo,
    ) {
        let caja = rf(r);
        let dentro = encoger(caja, 4.0 * e);
        let radio = (ui::TARJETA_RADIO as f32 - 4.0) * e;
        if f.elegida {
            // Con las flechas: el filo del azul, como el foco de Windows.
            p.rellenar_redondeado(dentro, radio, con_alfa(tema.enviar, 0.9));
            p.rellenar_redondeado(encoger(dentro, 2.0 * e), radio - 2.0 * e, tema.fila_sobre);
        } else if f.sobre {
            p.rellenar_redondeado(dentro, radio, tema.fila_sobre);
        }
        let relleno = ui::RELLENO as f32 * e;
        let lado = ui::ICONO_CAJA as f32 * e;
        let cuadro = RectF {
            x: caja.x + relleno,
            y: caja.y + (caja.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        };
        let (color, dibujo, titulo, detalle, valor) = match q {
            Que::Entrada(en) => (
                hex(en.color()),
                icono(en),
                textos.t(&en.clave_titulo()),
                textos.t(&en.clave_detalle()),
                (en == Entrada::Idioma).then(|| textos.idioma().nombre_propio().to_string()),
            ),
            Que::BuscarEnTodo => {
                let mut a = fluent_bundle::FluentArgs::new();
                a.set("texto", self.consulta.trim().to_string());
                (
                    tema.enviar,
                    &mi::SEARCH,
                    textos.t_args("ajchat-buscar-en-todo", &a),
                    String::new(),
                    None,
                )
            }
            Que::Cuenta => return,
        };
        p.rellenar_redondeado(cuadro, ui::ICONO_RADIO as f32 * e, color);
        let l = ui::ICONO_LADO as f32 * e;
        p.icono(
            dibujo,
            RectF {
                x: cuadro.x + (lado - l) / 2.0,
                y: cuadro.y + (lado - l) / 2.0,
                ancho: l,
                alto: l,
            },
            Color::BLANCO,
        );
        let x = cuadro.x + lado + 16.0 * e;
        let flecha = 20.0 * e;
        let mut derecha = caja.x + caja.ancho - relleno - flecha - 8.0 * e;
        if let Some(v) = &valor {
            let tam = ui::TAM_FILA * 0.9 * e;
            let (w, h) = p.medir_texto(v, tam);
            let w = w.min((derecha - x) / 2.0).max(0.0);
            p.texto_linea(
                v,
                derecha - w,
                caja.y + (caja.alto - h) / 2.0,
                tam,
                w,
                tema.enviar,
            );
            derecha -= w + 12.0 * e;
        }
        let ancho = (derecha - x).max(0.0);
        let tam = ui::TAM_FILA * e;
        let (_, h1) = p.medir_texto(&titulo, tam);
        if f.detalle && !detalle.is_empty() {
            let tam2 = ui::TAM_DETALLE * e;
            let (_, h2) = p.medir_texto(&detalle, tam2);
            let y = caja.y + (caja.alto - h1 - 3.0 * e - h2) / 2.0;
            p.texto_linea(&titulo, x, y, tam, ancho, tema.texto);
            p.texto_linea(&detalle, x, y + h1 + 3.0 * e, tam2, ancho, tema.apagado);
        } else {
            p.texto_linea(
                &titulo,
                x,
                caja.y + (caja.alto - h1) / 2.0,
                tam,
                ancho,
                tema.texto,
            );
        }
        chevron(p, caja, relleno, flecha, tema.apagado);
        if f.raya {
            let y = caja.y + caja.alto - 0.5 * e;
            p.linea(
                (x, y),
                (caja.x + caja.ancho - relleno, y),
                (1.0 * e).max(1.0),
                con_alfa(tema.separador, 0.9),
            );
        }
    }
}

/// Como esta una fila.
#[derive(Clone, Copy)]
struct Fila {
    sobre: bool,
    elegida: bool,
    /// Con la raya de debajo (sigue otra en su tarjeta).
    raya: bool,
    /// Con su explicacion (buscando).
    detalle: bool,
}

/// La flecha «›» de la derecha: abre algo.
fn chevron(p: &Pintor, caja: RectF, relleno: f32, lado: f32, color: Color) {
    p.icono(
        &mi::CHEVRON_RIGHT,
        RectF {
            x: caja.x + caja.ancho - relleno - lado,
            y: caja.y + (caja.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        color,
    );
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn disposicion() -> Disposicion {
        Disposicion::calcular(1000, 700, 100, 320, pindesk_ui::chat::Vista::Ambas)
    }

    fn medir_sin_gpu(texto: &str, tam: f32, _ancho: f32) -> (f32, f32) {
        (texto.chars().count() as f32 * tam * 0.5, tam * 1.3)
    }

    fn ubicacion() -> Ubicacion {
        let dir = std::env::temp_dir().join("pindesk-ajustes-en-el-chat");
        pindesk_store::rutas::resolver(&dir, &dir.join("appdata"))
    }

    fn anfitrion<'a, 'b>(
        d: &'b Disposicion,
        textos: &'a Catalogo,
        ubicacion: &'b Ubicacion,
    ) -> Anfitrion<'a, 'b> {
        Anfitrion {
            d,
            escala: 100,
            textos,
            ubicacion,
            hwnd: HWND(std::ptr::null_mut()),
            medir: &medir_sin_gpu,
        }
    }

    #[test]
    fn el_engranaje_lo_pone_y_lo_quita_y_esc_vacia_antes_de_volver() {
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut a = AjustesEnElChat::default();
        assert!(!a.abierto());
        a.alternar();
        assert!(a.abierto());
        let u = ubicacion();
        let d = disposicion();
        let local = |p: Punto| p;
        // Lo tecleado va al buscador.
        for c in "voz".chars() {
            assert_eq!(
                a.evento(
                    &EventoOverlay::Caracter(c),
                    local,
                    Punto { x: 0, y: 0 },
                    &anfitrion(&d, &textos, &u),
                    false
                ),
                Respuesta::Tragado
            );
        }
        assert_eq!(a.consulta.texto(), "voz");
        let esc = EventoOverlay::Tecla {
            vk: VK_ESCAPE,
            shift: false,
            ctrl: false,
            alt: false,
        };
        a.evento(
            &esc,
            local,
            Punto { x: 0, y: 0 },
            &anfitrion(&d, &textos, &u),
            false,
        );
        assert!(a.abierto(), "el primer Esc vacia lo escrito");
        assert_eq!(a.consulta.texto(), "");
        a.evento(
            &esc,
            local,
            Punto { x: 0, y: 0 },
            &anfitrion(&d, &textos, &u),
            false,
        );
        assert!(!a.abierto(), "el segundo vuelve al chat");
        a.alternar();
        a.alternar();
        assert!(!a.abierto());
    }

    /// El titulo del chat «Asistente» (11-dic-2026): su seccion, sin la
    /// portada, y Esc (o «←») de vuelta al chat, no a la lista.
    #[test]
    fn el_titulo_del_asistente_abre_su_seccion_y_atras_vuelve_al_chat() {
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut a = AjustesEnElChat::default();
        a.abrir_solo_asistente();
        assert!(a.abierto() && a.directo);
        assert_eq!(a.por_abrir, Some(PorAbrir::Seccion));
        let u = ubicacion();
        let d = disposicion();
        let local = |p: Punto| p;
        let esc = EventoOverlay::Tecla {
            vk: VK_ESCAPE,
            shift: false,
            ctrl: false,
            alt: false,
        };
        a.evento(
            &esc,
            local,
            Punto { x: 0, y: 0 },
            &anfitrion(&d, &textos, &u),
            false,
        );
        assert!(!a.abierto(), "atras vuelve al chat");
        assert!(!a.directo && !a.con_algo_dentro());
        // Por el engranaje, como siempre: la portada, sin entrada directa.
        a.alternar();
        assert!(a.abierto() && !a.directo && !a.con_algo_dentro());
    }

    #[test]
    fn la_barra_de_titulo_sigue_siendo_de_la_ventana() {
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut a = AjustesEnElChat::default();
        a.alternar();
        let u = ubicacion();
        let d = disposicion();
        let local = |p: Punto| p;
        let en_la_barra = EventoOverlay::BotonPulsado(Punto { x: 500, y: 5 });
        assert_eq!(
            a.evento(
                &en_la_barra,
                local,
                Punto { x: 500, y: 5 },
                &anfitrion(&d, &textos, &u),
                false
            ),
            Respuesta::NoEsMio
        );
        // Debajo, todo es suyo (lo de detras esta tapado), menos el borde.
        let debajo = EventoOverlay::BotonPulsado(Punto { x: 5, y: 650 });
        assert_eq!(
            a.evento(
                &debajo,
                local,
                Punto { x: 5, y: 650 },
                &anfitrion(&d, &textos, &u),
                false
            ),
            Respuesta::Tragado
        );
        assert_eq!(
            a.evento(
                &debajo,
                local,
                Punto { x: 5, y: 650 },
                &anfitrion(&d, &textos, &u),
                true
            ),
            Respuesta::NoEsMio
        );
        // Cerrado, nada es suyo.
        a.cerrar();
        assert_eq!(
            a.evento(
                &debajo,
                local,
                Punto { x: 5, y: 650 },
                &anfitrion(&d, &textos, &u),
                false
            ),
            Respuesta::NoEsMio
        );
    }

    #[test]
    fn las_flechas_eligen_y_la_rueda_corre() {
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut a = AjustesEnElChat::default();
        a.alternar();
        let u = ubicacion();
        let d = Disposicion::calcular(1000, 400, 100, 320, pindesk_ui::chat::Vista::Ambas);
        let local = |p: Punto| p;
        let abajo = EventoOverlay::Tecla {
            vk: VK_ABAJO,
            shift: false,
            ctrl: false,
            alt: false,
        };
        for _ in 0..30 {
            a.evento(
                &abajo,
                local,
                Punto { x: 0, y: 0 },
                &anfitrion(&d, &textos, &u),
                false,
            );
        }
        let panel = a.colocar(&d, 100, &textos).unwrap();
        assert_eq!(a.elegida, Some(panel.filas.len() - 1));
        assert!(a.scroll > 0, "la ultima, a la vista");
        let (_, r) = panel.filas[panel.filas.len() - 1];
        assert!(r.abajo() <= panel.lista.abajo());
        let centro = Punto { x: 500, y: 300 };
        a.evento(
            &EventoOverlay::Rueda(120 * 50),
            local,
            centro,
            &anfitrion(&d, &textos, &u),
            false,
        );
        assert_eq!(a.scroll, 0);
    }

    /// **Atras por el mismo camino** (11-dic-2026): una seccion abierta
    /// directamente desde el chat vuelve al chat con atras (la tecla, el
    /// boton del raton, Alt+←); abierta desde la lista, vuelve a la lista.
    #[test]
    fn atras_vuelve_al_chat_si_se_entro_directo_y_a_la_lista_si_por_ella() {
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let u = ubicacion();
        let d = disposicion();
        let local = |p: Punto| p;
        let alt_izquierda = EventoOverlay::Tecla {
            vk: 0x25,
            shift: false,
            ctrl: false,
            alt: true,
        };
        let raton_atras = EventoOverlay::Tecla {
            vk: ui::VK_ATRAS,
            shift: false,
            ctrl: false,
            alt: false,
        };
        // Directo: el panel cerrado, se pide una seccion (el boton de la
        // cuenta del chat hace esto mismo).
        let mut a = AjustesEnElChat::default();
        ventana_ajustes::ir_a_seccion("general");
        a.pedido(super::super::Dentro::Ajustes);
        a.abrir_lo_pedido(&anfitrion(&d, &textos, &u));
        assert!(a.con_algo_dentro());
        a.evento(
            &raton_atras,
            local,
            Punto { x: 0, y: 0 },
            &anfitrion(&d, &textos, &u),
            false,
        );
        assert!(!a.abierto(), "directo: atras sale al chat");
        // Por la lista: Intro abre la primera; atras vuelve a la lista, y
        // otra vez atras, al chat.
        let mut a = AjustesEnElChat::default();
        a.alternar();
        let intro = EventoOverlay::Tecla {
            vk: VK_ENTRAR,
            shift: false,
            ctrl: false,
            alt: false,
        };
        for ev in [&intro, &alt_izquierda] {
            a.evento(
                ev,
                local,
                Punto { x: 0, y: 0 },
                &anfitrion(&d, &textos, &u),
                false,
            );
        }
        assert!(a.abierto() && !a.con_algo_dentro(), "por la lista: a ella");
        a.evento(
            &alt_izquierda,
            local,
            Punto { x: 0, y: 0 },
            &anfitrion(&d, &textos, &u),
            false,
        );
        assert!(!a.abierto(), "y desde ella, al chat");
    }
}
