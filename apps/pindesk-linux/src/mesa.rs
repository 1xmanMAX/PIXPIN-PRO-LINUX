//! **Mesa** (13-dic-2026, Android PT5 «Colecciones: armazon de interfaz»).
//!
//! La tercera parte del interruptor de la barra (`interruptor.rs`), entre
//! el chat y Funciones. Elegida, tapa la lista y el chat (no la barra de
//! titulo ni la barra inferior) con:
//!
//! - **El inicio**: el buscador, el aviso de vista previa, «Seguir donde lo
//!   dejaste», las colecciones y las paginas (los chats). En una ventana
//!   ancha, a la izquierda, el arbol de paginas con las colecciones de cada
//!   chat dentro.
//! - **La pantalla de una coleccion**: la cabecera, las pestanas de vista,
//!   la barra (buscar, «Ver (n)», deshacer, rehacer, «+ Nueva»,
//!   seleccionar), la barra de seleccion y la vista, que pinta un pintor
//!   del registro (`mesa/pintores.rs`; hoy la lista minima para todas).
//! - **Las hojas** (`mesa/hojas.rs`): «Ver» (filtro, orden, agrupar,
//!   propiedades visibles, calculos, diseno, renombrar y reordenar vistas),
//!   el constructor de filtros (grupos Y/O hasta tres niveles, recuento en
//!   directo), el editor de propiedad (tipo, opciones, aviso de conversion)
//!   y «Vista nueva».
//!
//! Toda la logica es de `pindesk_bases::interfaz` (el porte de
//! `EstadoDeBase`, `ArbolDeFiltro` y las funciones puras de `HojaVer`);
//! aqui se pinta y se apunta donde quedo cada cosa para el raton, como en
//! `funciones.rs`.
//!
//! **Los datos se guardan de verdad** (PT2): `Mesa::en` usa el repositorio
//! de colecciones del almacen (`pindesk_almacen::colecciones`): cada
//! coleccion es un chat `col<codigo>` con un mensaje por fila, como en
//! Android, que viaja con la sincronizacion de siempre. Solo si no se puede
//! saber quien es este equipo (o en las pruebas, `Mesa::default`) vive en
//! memoria, y entonces Mesa lo dice con un aviso discreto. Abrir una fila
//! como pagina es PT7: el doble clic solo lo avisa.
//!
//! Teclado: Ctrl+Z / Ctrl+Y deshacen y rehacen, Ctrl+F busca, Supr borra lo
//! elegido, Ctrl+A elige todas (en modo seleccion), Escape cierra lo de
//! encima (menu, hoja, busqueda, seleccion) o vuelve al inicio.

mod calendario;
mod celdas;
mod cronograma;
mod fila;
mod galeria;
mod hojas;
mod pintores;
mod tabla;
mod tablero;
mod textos;
mod vistas;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::time::Instant;

use pindesk_bases::consultas::MotorDeConsultasColumnar;
use pindesk_bases::fecha::{Dia, Hora};
use pindesk_bases::formulas::Ahora;
use pindesk_bases::interfaz::{Accion as Hecha, EstadoDeBase, RepoCompartido};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::RepositorioDeBasesFalso;
use pindesk_bases::servicios::{CambioEsquema, Operacion, ResumenBase};
use pindesk_geom::{Punto, Rect};
use pindesk_render::icono::Icono;
use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Pintor, RectF};
use pindesk_store::Catalogo;

use crate::caja_texto as redaccion;

/// Los colores de la ventana principal.
pub(crate) type Tema = crate::principal::Colores;

/// Donde va Mesa en la ventana: todo lo de debajo de la barra de titulo,
/// y lo que tapa la barra inferior flotante de la lista.
pub(crate) struct Disposicion {
    pub zona: Rect,
    pub pie_lista: i32,
}

const fn con_alfa(c: Color, a: f32) -> Color {
    Color {
        r: c.r,
        g: c.g,
        b: c.b,
        a,
    }
}

fn rf(r: Rect) -> RectF {
    RectF {
        x: r.x as f32,
        y: r.y as f32,
        ancho: r.ancho as f32,
        alto: r.alto as f32,
    }
}

thread_local! {
    /// Las teclas Mayus y Ctrl de ahora (las pone la ventana).
    static MODIFICADORES: Cell<(bool, bool)> = const { Cell::new((false, false)) };
}

/// La ventana dice como van Mayus y Ctrl.
pub(crate) fn poner_modificadores(shift: bool, ctrl: bool) {
    MODIFICADORES.with(|m| m.set((shift, ctrl)));
}

/// Si Mayus va pulsada ahora.
pub(crate) fn mayus_ahora() -> bool {
    MODIFICADORES.with(|m| m.get().0)
}

fn tecla_pulsada_ahora(vk: u32) -> bool {
    let (shift, ctrl) = MODIFICADORES.with(|m| m.get());
    match vk {
        0x10 => shift,
        VK_CONTROL => ctrl,
        _ => false,
    }
}

pub(super) use hojas::{AccionDeHoja, Desplegable, Hoja};
use pintores::{Arrastre, PedidoDeVista, RegistroDePintores};
use textos::{con, n, t};

const VK_RETROCESO: u32 = 0x08;
const VK_ENTRAR: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_SUPR: u32 = 0x2E;
const VK_A: u32 = 0x41;
const VK_F: u32 = 0x46;
const VK_Y: u32 = 0x59;
const VK_Z: u32 = 0x5A;
const VK_CONTROL: u32 = 0x11;

/// Lo que dura un aviso de abajo («Hecho · Deshacer», un error).
const AVISO_MS: u128 = 6_000;
/// El doble clic de Windows (por defecto).
const DOBLE_CLIC_MS: u128 = 500;
/// Las recientes que se recuerdan (`RecientesDeMesa`).
const RECIENTES: usize = 8;

/// Los campos de texto de Mesa: solo uno tiene el teclado a la vez.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) enum Campo {
    BuscarMesa,
    BuscarColeccion,
    NombreVista,
    NombreVistaNueva,
    NombrePropiedad,
    OpcionNueva,
    /// El valor de la condicion del filtro en esa ruta.
    Valor(Vec<usize>),
    /// El «hasta» de un rango.
    Hasta(Vec<usize>),
    /// El editor de una linea de la celda que se edita (PT6a).
    Celda,
    /// Lo que se escribe en un bloque del documento de una fila (PT7).
    Bloque,
}

/// **Lo que hace cada zona pulsable.** Se apunta al pintar y se hace al
/// pulsar: lo que no se pinto no se puede pulsar.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Accion {
    /// Una zona que tapa lo de debajo y no hace nada (el fondo de una hoja).
    Nada,
    EnfocarCampo(Campo),
    CerrarBusquedaMesa,
    Inicio,
    AbrirColeccion(IdBase),
    /// Crear una coleccion; con chat, dentro de esa pagina.
    CrearColeccion(Option<String>),
    AbrirPagina(String),
    Plegar(String),
    Volver,
    ElegirVista(IdVista),
    AbrirBusqueda,
    CerrarBusqueda,
    Deshacer,
    Rehacer,
    NuevaFila,
    EmpezarSeleccion,
    ElegirTodas,
    CancelarSeleccion,
    BorrarSeleccion,
    DuplicarSeleccion,
    Vista(PedidoDeVista),
    AbrirHoja(Box<Hoja>),
    CerrarHoja,
    Hoja(Box<AccionDeHoja>),
    Desplegar(Box<Desplegable>),
    /// Un menu ya hecho por un pintor (el de una columna, una tarjeta…).
    Menu(Vec<OpcionDeMenu>),
}

/// Lo que pide Mesa a la ventana.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Respuesta {
    /// No era suyo: que siga su camino.
    NoEsMio,
    /// Atendido (hay que repintar).
    Hecho,
    /// Abrir ese chat (una pagina del arbol): la ventana vuelve al chat.
    AbrirChat(String),
}

/// Un evento de la ventana, ya en coordenadas de la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Entrada {
    Mover(Punto),
    Pulsar(Punto),
    /// El boton derecho: el menu de lo que hay debajo (la pulsacion larga
    /// de Android).
    PulsarDerecho(Punto),
    Soltar(Punto),
    Rueda(i32, Punto),
    /// La rueda horizontal: de lado (la tabla, el tablero).
    RuedaLado(i32, Punto),
    Tecla {
        vk: u32,
        shift: bool,
        ctrl: bool,
    },
    Caracter(char),
}

struct Zona {
    r: Rect,
    capa: u8,
    accion: Accion,
    /// Del boton derecho (un menu contextual).
    derecho: bool,
}

/// Las capas, de abajo arriba: lo de la pantalla, la hoja y el menu.
const CAPA_PANTALLA: u8 = 0;
const CAPA_HOJA: u8 = 1;
const CAPA_MENU: u8 = 2;

/// Un menu desplegable abierto: sus opciones, colgando de `ancla`.
pub(super) struct Menu {
    ancla: RectF,
    opciones: Vec<OpcionDeMenu>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct OpcionDeMenu {
    pub texto: String,
    pub marcada: bool,
    pub accion: Accion,
}

/// El aviso de abajo: un texto y, si se puede, «Deshacer».
struct Aviso {
    texto: String,
    deshacer: bool,
    desde: Instant,
}

/// La pantalla de una coleccion abierta.
pub(super) struct Coleccion {
    pub estado: EstadoDeBase,
    buscando: bool,
    scroll: f32,
    /// La fila del ultimo clic (resaltada) y cuando fue, para el doble clic.
    enfocada: Option<IdFila>,
    ultimo_clic: Option<(IdFila, Instant)>,
    pub hoja: Option<Hoja>,
    hoja_scroll: f32,
    /// Lo desplazado de lado (tabla, tablero, cronograma).
    scroll_x: f32,
    /// Un arrastre con el raton en marcha.
    arrastre: Option<Arrastre>,
    /// La celda activa de la tabla y la que se edita.
    celda: Option<(IdFila, IdProp)>,
    editando: Option<(IdFila, IdProp)>,
    /// Las formulas de las celdas (PT4).
    formulas: std::sync::Arc<pindesk_bases::formulas::MotorDeFormulas>,
    /// La fila abierta como documento (PT7), encima de la vista.
    documento: Option<fila::Documento>,
}

/// **Mesa**: si se ve, quien tiene el teclado, lo abierto y donde quedo
/// cada cosa pintada.
pub(super) struct Mesa {
    abierta: bool,
    foco: bool,
    repo: RepoCompartido,
    /// Quien escribe (`ap:<aparato>`).
    yo: BTreeSet<String>,
    /// Si lo hecho se guarda (el repositorio del almacen) o vive en memoria.
    guarda: bool,
    pintores: RegistroDePintores,
    pub coleccion: Option<Coleccion>,
    recientes: Vec<IdBase>,
    desplegadas: BTreeSet<String>,
    pub campos: HashMap<Campo, redaccion::CajaLinea>,
    pub foco_campo: Option<Campo>,
    menu: Option<Menu>,
    aviso: Option<Aviso>,
    scroll: f32,
    raton: Option<Punto>,
    zonas: RefCell<Vec<Zona>>,
    /// La zona entera y el tope del scroll del ultimo fotograma.
    pintada: Cell<Option<Rect>>,
    tope: Cell<f32>,
    tope_hoja: Cell<f32>,
    /// La caja de la hoja abierta (para la rueda y el clic fuera).
    caja_hoja: Cell<Option<RectF>>,
    /// La pagina (chat) pedida al pulsar en el arbol; la contesta `evento`.
    pagina_pedida: Option<String>,
}

impl Default for Mesa {
    fn default() -> Self {
        // Quien escribe: hasta PT2, el aparato de pruebas de Android.
        let repo = RepositorioDeBasesFalso::new(
            ["ap:PRUEBA".to_string()].into(),
            "PRUEBA",
            Box::new(reloj_ms),
            reloj_ms() as u64,
        );
        let yo = repo.yo.clone();
        Mesa::con_repo(Rc::new(RefCell::new(repo)), yo, false)
    }
}

impl Mesa {
    /// **Mesa sobre el almacen de verdad** de la raiz de datos: lo hecho se
    /// guarda en los chats de coleccion. Sin identidad de este equipo, en
    /// memoria (con su aviso).
    pub fn en(raiz: &std::path::Path) -> Mesa {
        let aparato = pindesk_proyecto::identidad::Identidad::leer_o_crear(raiz, "PC")
            .map(|i| i.yo.codigo())
            .unwrap_or_default();
        if aparato.is_empty() {
            return Mesa::default();
        }
        let almacen: std::sync::Arc<dyn pindesk_almacen::AlmacenDeMensajes> =
            pindesk_almacen::del_proceso(raiz);
        let repo = pindesk_almacen::colecciones::RepositorioDeBasesAlmacen::new(
            raiz,
            almacen,
            &aparato,
            Box::new(reloj_ms),
            reloj_ms() as u64,
        );
        let yo = repo.yo.clone();
        Mesa::con_repo(Rc::new(RefCell::new(repo)), yo, true)
    }

    fn con_repo(repo: RepoCompartido, yo: BTreeSet<String>, guarda: bool) -> Mesa {
        Mesa {
            abierta: false,
            foco: false,
            repo,
            yo,
            guarda,
            pintores: vistas::registro(),
            coleccion: None,
            recientes: Vec::new(),
            desplegadas: BTreeSet::new(),
            campos: HashMap::new(),
            foco_campo: None,
            menu: None,
            aviso: None,
            scroll: 0.0,
            raton: None,
            zonas: RefCell::new(Vec::new()),
            pintada: Cell::new(None),
            tope: Cell::new(0.0),
            tope_hoja: Cell::new(0.0),
            caja_hoja: Cell::new(None),
            pagina_pedida: None,
        }
    }
}

/// Copia texto al portapapeles del sistema (arboard).
fn copiar_texto(t: &str) -> Option<()> {
    arboard::Clipboard::new().ok()?.set_text(t.to_owned()).ok()
}

/// El texto del portapapeles del sistema, si lo hay.
fn leer_texto() -> Option<String> {
    arboard::Clipboard::new().ok()?.get_text().ok()
}

fn reloj_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// **«Ahora»** para las fechas relativas: el dia y la hora locales y el
/// desfase con UTC como zona (`+01:00`).
fn ahora_local() -> Ahora {
    let desfase_ms = pindesk_sistema::entorno::desfase_local_ms();
    let local = reloj_ms() + desfase_ms;
    let desfase = desfase_ms / 60_000;
    let dia = Dia::de_ordinal(local.div_euclid(86_400_000));
    let ms = local.rem_euclid(86_400_000);
    let hora = Hora::nueva(
        (ms / 3_600_000) as u32,
        (ms / 60_000 % 60) as u32,
        (ms / 1000 % 60) as u32,
    )
    .unwrap_or(Hora::hm(0, 0));
    let signo = if desfase < 0 { '-' } else { '+' };
    Ahora {
        fecha: dia,
        hora,
        zona: format!("{signo}{:02}:{:02}", desfase.abs() / 60, desfase.abs() % 60),
    }
}

impl Mesa {
    /// La parte del interruptor que va puesta, si es Mesa.
    #[allow(dead_code)]
    pub(super) fn abierta(&self) -> bool {
        self.abierta
    }

    /// Lo que hace pulsar `parte` en el interruptor.
    pub(super) fn elegir(&mut self, mesa: bool) {
        self.abierta = mesa;
        self.foco = self.abierta;
        self.menu = None;
        if !self.abierta {
            self.foco_campo = None;
            self.pintada.set(None);
            self.zonas.borrow_mut().clear();
        }
    }

    pub(super) fn tiene_el_teclado(&self) -> bool {
        self.abierta && self.foco
    }

    /// Si el punto cae en lo que tapa Mesa.
    pub(super) fn contiene(&self, l: Punto) -> bool {
        self.abierta && self.pintada.get().is_some_and(|z| z.contiene(l))
    }

    /// Para dormir el bucle: la rayita de un campo parpadea.
    pub(super) fn ms_hasta_parpadeo(&self, ahora: Instant) -> Option<u32> {
        let c = self.foco_campo.as_ref()?;
        self.campos.get(c)?.ms_hasta_parpadeo(ahora)
    }

    fn caja(&mut self, c: &Campo) -> &mut redaccion::CajaLinea {
        self.campos
            .entry(c.clone())
            .or_insert_with(redaccion::CajaLinea::nueva)
    }

    fn texto_de(&self, c: &Campo) -> String {
        self.campos
            .get(c)
            .map(|x| x.texto().to_string())
            .unwrap_or_default()
    }

    // ─────────────────────────────── Eventos ───────────────────────────────

    /// **Un evento de la ventana.** Con Mesa puesta, todo lo que cae en su
    /// zona es suyo; el teclado, si lo tiene.
    pub(super) fn evento(
        &mut self,
        ev: Entrada,
        fichas: &[pindesk_proyecto::almacen::Ficha],
        textos: &Catalogo,
    ) -> Respuesta {
        if !self.abierta {
            return Respuesta::NoEsMio;
        }
        match ev {
            Entrada::Mover(l) => {
                if !self.contiene(l) {
                    let habia = self.raton.take().is_some();
                    return if habia {
                        Respuesta::Hecho
                    } else {
                        Respuesta::NoEsMio
                    };
                }
                if let Some(c) = self.foco_campo.clone()
                    && self.campos.get(&c).is_some_and(|x| x.eligiendo())
                {
                    self.caja(&c).arrastrar(l);
                }
                self.raton = Some(l);
                self.arrastrar(l);
                Respuesta::Hecho
            }
            Entrada::Soltar(l) => {
                if let Some(c) = self.foco_campo.clone() {
                    self.caja(&c).soltar_raton();
                }
                self.soltar_arrastre(l, textos);
                if self.contiene(l) {
                    Respuesta::Hecho
                } else {
                    Respuesta::NoEsMio
                }
            }
            Entrada::Pulsar(l) => {
                if !self.contiene(l) {
                    self.foco = false;
                    return Respuesta::NoEsMio;
                }
                self.foco = true;
                self.pulsar(l, fichas, textos)
            }
            Entrada::PulsarDerecho(l) => {
                if !self.contiene(l) {
                    return Respuesta::NoEsMio;
                }
                self.foco = true;
                self.pulsar_derecho(l);
                Respuesta::Hecho
            }
            Entrada::Rueda(delta, l) => {
                if !self.contiene(l) {
                    return Respuesta::NoEsMio;
                }
                let paso = delta as f32 / 120.0 * 48.0;
                let en_hoja = self.caja_hoja.get().is_some_and(|c| {
                    let (x, y) = (l.x as f32, l.y as f32);
                    x >= c.x && x <= c.x + c.ancho && y >= c.y && y <= c.y + c.alto
                });
                if self.menu.is_some() {
                    self.menu = None;
                } else if !en_hoja && self.rueda_de_vista(delta, textos) {
                    // De lado (Mayus o la rueda horizontal) o zoom (Ctrl).
                } else if en_hoja && let Some(c) = self.coleccion.as_mut() {
                    c.hoja_scroll = (c.hoja_scroll - paso).clamp(0.0, self.tope_hoja.get());
                } else if let Some(c) = self.coleccion.as_mut() {
                    if c.hoja.is_none() {
                        c.scroll = (c.scroll - paso).clamp(0.0, self.tope.get());
                    }
                } else {
                    self.scroll = (self.scroll - paso).clamp(0.0, self.tope.get());
                }
                Respuesta::Hecho
            }
            Entrada::RuedaLado(delta, l) => {
                if !self.contiene(l) {
                    return Respuesta::NoEsMio;
                }
                // A la derecha es positivo; la rueda de siempre, al reves.
                self.rueda_con(-delta, true, false, textos);
                Respuesta::Hecho
            }
            Entrada::Tecla { vk, shift, ctrl } => {
                if !self.tiene_el_teclado() {
                    return Respuesta::NoEsMio;
                }
                if self.tecla_de_vista(vk, shift, ctrl, textos) {
                    return Respuesta::Hecho;
                }
                self.tecla(vk, shift, ctrl, textos)
            }
            Entrada::Caracter(c) => {
                if !self.tiene_el_teclado() {
                    return Respuesta::NoEsMio;
                }
                if let Some(campo) = self.foco_campo.clone() {
                    if c >= ' ' && self.caja(&campo).caracter(c) {
                        self.campo_cambiado(&campo);
                    }
                }
                Respuesta::Hecho
            }
        }
    }

    fn pulsar(
        &mut self,
        l: Punto,
        fichas: &[pindesk_proyecto::almacen::Ficha],
        textos: &Catalogo,
    ) -> Respuesta {
        let capa_arriba = self.zonas.borrow().iter().map(|z| z.capa).max();
        let pulsada = {
            let zonas = self.zonas.borrow();
            zonas
                .iter()
                .rev()
                .filter(|z| Some(z.capa) == capa_arriba && !z.derecho)
                .find(|z| z.r.contiene(l))
                .map(|z| (z.accion.clone(), z.r))
        };
        // Con un menu abierto, pulsar fuera lo cierra y nada mas.
        if self.menu.is_some() {
            self.menu = None;
            if let Some((a, _)) = pulsada {
                self.hacer(a, l, None, fichas, textos);
                return self.respuesta_pendiente();
            }
            return Respuesta::Hecho;
        }
        let Some((accion, r)) = pulsada else {
            // Fuera de la hoja: se cierra, como un dialogo ligero.
            if capa_arriba == Some(CAPA_HOJA) {
                self.cerrar_hoja();
            }
            self.foco_campo = None;
            return Respuesta::Hecho;
        };
        if !matches!(accion, Accion::EnfocarCampo(_)) {
            // Pulsar fuera del editor de una celda lo guarda (si vale).
            if self.foco_campo == Some(Campo::Celda) {
                self.guardar_celda(textos);
            }
            if self.foco_campo == Some(Campo::Bloque) {
                self.guardar_bloque(false, textos);
            }
            self.foco_campo = None;
            if let Some(c) = self.coleccion.as_mut() {
                c.editando = None;
            }
        }
        self.raton = Some(l);
        self.hacer(accion, l, Some(r), fichas, textos);
        self.respuesta_pendiente()
    }

    fn respuesta_pendiente(&mut self) -> Respuesta {
        match self.pagina_pedida.take() {
            Some(id) => Respuesta::AbrirChat(id),
            None => Respuesta::Hecho,
        }
    }

    fn tecla(&mut self, vk: u32, shift: bool, ctrl: bool, textos: &Catalogo) -> Respuesta {
        // Primero el campo con el teclado.
        if let Some(campo) = self.foco_campo.clone() {
            match vk {
                VK_ESCAPE => {
                    if campo == Campo::Bloque {
                        self.guardar_bloque(false, textos);
                    }
                    self.foco_campo = None;
                    if campo == Campo::Celda
                        && let Some(c) = self.coleccion.as_mut()
                    {
                        c.editando = None;
                    }
                    if campo == Campo::BuscarColeccion
                        && let Some(c) = self.coleccion.as_mut()
                        && c.estado.busqueda().is_none_or(str::is_empty)
                    {
                        c.buscando = false;
                    }
                    return Respuesta::Hecho;
                }
                VK_ENTRAR => {
                    self.foco_campo = None;
                    self.entrar_en(&campo, textos);
                    return Respuesta::Hecho;
                }
                _ => {}
            }
            if campo == Campo::Bloque && self.tecla_de_bloque(vk, shift, textos) {
                return Respuesta::Hecho;
            }
            let r = self
                .caja(&campo)
                .tecla(vk, shift, ctrl, &mut redaccion::PortapapelesSistema);
            if r.cambio() {
                self.campo_cambiado(&campo);
            }
            if r.atendida() {
                return Respuesta::Hecho;
            }
        }
        if self.menu.is_some() {
            if vk == VK_ESCAPE {
                self.menu = None;
            }
            return Respuesta::Hecho;
        }
        match (vk, ctrl) {
            (VK_ESCAPE, _) => {
                self.escape();
                Respuesta::Hecho
            }
            (VK_Z, true) => {
                self.paso(true, textos);
                Respuesta::Hecho
            }
            (VK_Y, true) => {
                self.paso(false, textos);
                Respuesta::Hecho
            }
            (VK_F, true) => {
                match self.coleccion.as_mut() {
                    Some(c) if c.hoja.is_none() => {
                        c.buscando = true;
                        self.foco_campo = Some(Campo::BuscarColeccion);
                    }
                    Some(_) => {}
                    None => self.foco_campo = Some(Campo::BuscarMesa),
                }
                Respuesta::Hecho
            }
            (VK_A, true) => {
                if let Some(c) = self.coleccion.as_mut()
                    && c.hoja.is_none()
                {
                    c.estado.elegir_todas();
                }
                Respuesta::Hecho
            }
            (VK_SUPR | VK_RETROCESO, false) => {
                if let Some(c) = self.coleccion.as_mut()
                    && c.hoja.is_none()
                    && !c.estado.seleccion().is_empty()
                {
                    c.estado.borrar_seleccion();
                    self.despues(textos);
                }
                Respuesta::Hecho
            }
            // Lo demas no es de Mesa (Ctrl+, los ajustes, Alt+F4…).
            _ => Respuesta::NoEsMio,
        }
    }

    /// Escape: cierra lo de mas arriba.
    fn escape(&mut self) {
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        if let Some(h) = c.hoja.as_mut() {
            if !h.atras() {
                self.cerrar_hoja();
            }
        } else if c.arrastre.is_some() || c.celda.is_some() {
            c.arrastre = None;
            c.celda = None;
        } else if let Some(d) = c.documento.take() {
            c.scroll = d.scroll_vista();
        } else if c.buscando {
            c.buscando = false;
            c.estado.buscar(None);
            self.caja(&Campo::BuscarColeccion).vaciar();
        } else if c.estado.seleccionando() {
            c.estado.cancelar_seleccion();
        } else {
            self.coleccion = None;
        }
    }

    fn cerrar_hoja(&mut self) {
        if let Some(c) = self.coleccion.as_mut() {
            c.hoja = None;
            c.hoja_scroll = 0.0;
        }
        self.foco_campo = None;
        self.caja_hoja.set(None);
    }

    fn paso(&mut self, deshacer: bool, textos: &Catalogo) {
        if let Some(c) = self.coleccion.as_mut() {
            if deshacer {
                c.estado.deshacer();
            } else {
                c.estado.rehacer();
            }
            self.aviso = None;
            self.despues(textos);
        }
    }

    /// Tras escribir: el error o lo hecho, al aviso de abajo.
    fn despues(&mut self, textos: &Catalogo) {
        // Lo que cambio en el repositorio ya lo recargo el estado.
        let _ = self.repo.borrow_mut().tomar_cambios();
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        if let Some(e) = c.estado.error().cloned() {
            c.estado.olvidar_error();
            self.aviso = Some(Aviso {
                texto: textos.t(textos::error(&e)),
                deshacer: false,
                desde: Instant::now(),
            });
        } else if let Some(h) = c.estado.hecho() {
            c.estado.olvidar_hecho();
            let texto = match h.accion {
                Hecha::Borradas => con(textos, "col-hecho-borradas", &[n(h.n)]),
                Hecha::Duplicadas => con(textos, "col-hecho-duplicadas", &[n(h.n)]),
                Hecha::Editadas => con(textos, "col-hecho-editadas", &[n(h.n)]),
                Hecha::VistaBorrada => textos.t("col-hecho-vista-borrada"),
                Hecha::Convertida => textos.t("col-hecho-convertida"),
            };
            self.aviso = Some(Aviso {
                texto,
                deshacer: true,
                desde: Instant::now(),
            });
        }
    }

    /// Entrar en un campo: lo que haria su boton.
    fn entrar_en(&mut self, campo: &Campo, textos: &Catalogo) {
        match campo {
            Campo::BuscarMesa => {
                let aguja = self.texto_de(campo);
                if let Some(b) = self.colecciones_filtradas(&aguja).first() {
                    let id = b.id.clone();
                    self.abrir_coleccion(&id, textos);
                }
            }
            Campo::NombreVista => self.hacer_hoja(AccionDeHoja::GuardarNombreVista, textos),
            Campo::NombreVistaNueva => self.hacer_hoja(AccionDeHoja::CrearVista, textos),
            Campo::OpcionNueva => self.hacer_hoja(AccionDeHoja::AnadirOpcion, textos),
            Campo::NombrePropiedad => self.hacer_hoja(AccionDeHoja::GuardarPropiedad, textos),
            Campo::Celda => self.guardar_celda(textos),
            Campo::Bloque => self.guardar_bloque(true, textos),
            _ => {}
        }
    }

    /// Lo escrito cambio: la busqueda filtra en directo, y el valor de una
    /// condicion va al borrador del filtro.
    fn campo_cambiado(&mut self, campo: &Campo) {
        let texto = self.texto_de(campo);
        match campo {
            Campo::BuscarMesa => self.scroll = 0.0,
            Campo::BuscarColeccion => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.estado.buscar(Some(&texto));
                    c.scroll = 0.0;
                }
            }
            Campo::Valor(ruta) | Campo::Hasta(ruta) => {
                let hasta = matches!(campo, Campo::Hasta(_));
                if let Some(Hoja::Filtros(b)) =
                    self.coleccion.as_mut().and_then(|c| c.hoja.as_mut())
                {
                    b.valor_escrito(ruta, &texto, hasta);
                }
            }
            _ => {}
        }
    }

    // ─────────────────────────────── Acciones ───────────────────────────────

    fn hacer(
        &mut self,
        a: Accion,
        l: Punto,
        r: Option<Rect>,
        fichas: &[pindesk_proyecto::almacen::Ficha],
        textos: &Catalogo,
    ) {
        let _ = fichas;
        match a {
            Accion::Nada => {}
            Accion::EnfocarCampo(c) => {
                let shift = tecla_pulsada_ahora(0x10);
                self.caja(&c).pulsar(l, shift, Instant::now());
                self.foco_campo = Some(c);
            }
            Accion::CerrarBusquedaMesa => {
                self.caja(&Campo::BuscarMesa).vaciar();
                self.foco_campo = None;
            }
            Accion::Inicio => {
                self.coleccion = None;
                self.scroll = 0.0;
            }
            Accion::AbrirColeccion(id) => self.abrir_coleccion(&id, textos),
            Accion::CrearColeccion(chat) => self.crear_coleccion(chat, textos),
            Accion::AbrirPagina(id) => self.pagina_pedida = Some(id),
            Accion::Plegar(id) => {
                if !self.desplegadas.remove(&id) {
                    self.desplegadas.insert(id);
                }
            }
            Accion::Volver => {
                if self
                    .coleccion
                    .as_ref()
                    .is_some_and(|c| c.documento.is_some())
                {
                    self.cerrar_fila(textos);
                } else {
                    self.coleccion = None;
                }
            }
            Accion::ElegirVista(v) => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.estado.elegir_vista(&v);
                    c.scroll = 0.0;
                }
            }
            Accion::AbrirBusqueda => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.buscando = true;
                }
                self.foco_campo = Some(Campo::BuscarColeccion);
            }
            Accion::CerrarBusqueda => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.buscando = false;
                    c.estado.buscar(None);
                }
                self.caja(&Campo::BuscarColeccion).vaciar();
            }
            Accion::Deshacer => self.paso(true, textos),
            Accion::Rehacer => self.paso(false, textos),
            Accion::NuevaFila => {
                if let Some(c) = self.coleccion.as_mut() {
                    let f = c.estado.crear_fila(BTreeMap::new());
                    c.enfocada = f;
                }
                self.despues(textos);
            }
            Accion::EmpezarSeleccion => {
                if let Some(c) = self.coleccion.as_mut() {
                    let f = c.enfocada.clone();
                    c.estado.empezar_seleccion(f.as_ref());
                }
            }
            Accion::ElegirTodas => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.estado.elegir_todas();
                }
            }
            Accion::CancelarSeleccion => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.estado.cancelar_seleccion();
                }
            }
            Accion::BorrarSeleccion => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.estado.borrar_seleccion();
                }
                self.despues(textos);
            }
            Accion::DuplicarSeleccion => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.estado.duplicar_seleccion();
                }
                self.despues(textos);
            }
            Accion::Vista(p) => self.pedido_de_vista(p, textos),
            Accion::AbrirHoja(h) => {
                if let Some(c) = self.coleccion.as_mut() {
                    let h = *h;
                    self.foco_campo = h.campo_inicial();
                    if let Some(campo) = &self.foco_campo {
                        let texto = h.texto_inicial(&c.estado);
                        let caja = self
                            .campos
                            .entry(campo.clone())
                            .or_insert_with(redaccion::CajaLinea::nueva);
                        caja.poner_texto(&texto);
                        caja.elegir_todo();
                    }
                    c.hoja = Some(h);
                    c.hoja_scroll = 0.0;
                }
            }
            Accion::CerrarHoja => self.cerrar_hoja(),
            Accion::Hoja(h) => self.hacer_hoja(*h, textos),
            Accion::Menu(opciones) => {
                if !opciones.is_empty()
                    && let Some(r) = r
                {
                    self.menu = Some(Menu {
                        ancla: rf(r),
                        opciones,
                    });
                }
            }
            Accion::Desplegar(d) => {
                let opciones = self.opciones_de(&d, textos);
                if !opciones.is_empty()
                    && let Some(r) = r
                {
                    self.menu = Some(Menu {
                        ancla: rf(r),
                        opciones,
                    });
                }
            }
        }
    }

    fn pedido_de_vista(&mut self, p: PedidoDeVista, textos: &Catalogo) {
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        match p {
            PedidoDeVista::Fila(f) => {
                let ctrl = tecla_pulsada_ahora(VK_CONTROL);
                if c.estado.seleccionando() || ctrl {
                    c.estado.alternar(&f);
                    c.enfocada = Some(f);
                    return;
                }
                let ahora = Instant::now();
                let doble = c.ultimo_clic.as_ref().is_some_and(|(g, cuando)| {
                    *g == f && ahora.duration_since(*cuando).as_millis() < DOBLE_CLIC_MS
                });
                c.ultimo_clic = Some((f.clone(), ahora));
                c.enfocada = Some(f.clone());
                if doble {
                    c.ultimo_clic = None;
                    self.abrir_fila(&f, textos);
                }
            }
            PedidoDeVista::Alternar(f) => c.estado.alternar(&f),
            PedidoDeVista::PonerValor(f, prop, v) => {
                c.estado.poner_valor(&f, &prop, v);
                self.despues(textos);
            }
            PedidoDeVista::CrearFila(valores) => {
                c.estado.crear_fila(valores);
                self.despues(textos);
            }
            PedidoDeVista::EditarPropiedad(prop) => {
                let h = Hoja::propiedad(&mut c.estado, prop.as_ref(), textos);
                self.hacer(
                    Accion::AbrirHoja(Box::new(h)),
                    Punto { x: 0, y: 0 },
                    None,
                    &[],
                    textos,
                );
            }
            nuevo @ (PedidoDeVista::Abrir(_)
            | PedidoDeVista::Agarrar(..)
            | PedidoDeVista::MoverFila { .. }
            | PedidoDeVista::PonerValores(_)
            | PedidoDeVista::CambiarVista(_)
            | PedidoDeVista::Celda(..)
            | PedidoDeVista::EditarCelda(..)
            | PedidoDeVista::Pegar(..)) => self.pedido_nuevo(nuevo, textos),
            doc @ (PedidoDeVista::CerrarFila
            | PedidoDeVista::IrAFila(_)
            | PedidoDeVista::Bloque(_)
            | PedidoDeVista::CopiarFila) => self.pedido_documento(doc, textos),
            PedidoDeVista::MoverBarra(id, parte, dias) => {
                let pedido = self.coleccion.as_ref().and_then(|c| {
                    self.con_datos(c, |datos| {
                        cronograma::pedido_mover(textos, datos, &id, parte, dias)
                    })
                    .flatten()
                });
                if let Some(p) = pedido {
                    self.pedido_de_vista(p, textos);
                }
            }
            PedidoDeVista::Menu(opciones) => {
                if let Some(l) = self.raton
                    && !opciones.is_empty()
                {
                    self.menu = Some(Menu {
                        ancla: RectF {
                            x: l.x as f32,
                            y: l.y as f32,
                            ancho: 1.0,
                            alto: 1.0,
                        },
                        opciones,
                    });
                }
            }
            PedidoDeVista::Interno(v) => {
                if let Some(c) = self.coleccion.as_ref() {
                    self.con_datos(c, |datos| {
                        self.pintores.de(datos.vista.tipo).interno(v, datos)
                    });
                }
            }
        }
    }

    fn colecciones(&self) -> Vec<ResumenBase> {
        self.repo.borrow().bases()
    }

    fn colecciones_filtradas(&self, aguja: &str) -> Vec<ResumenBase> {
        let aguja = pindesk_bases::conversion::sin_acentos(aguja.trim()).to_lowercase();
        self.colecciones()
            .into_iter()
            .filter(|b| {
                aguja.is_empty()
                    || pindesk_bases::conversion::sin_acentos(&b.nombre)
                        .to_lowercase()
                        .contains(&aguja)
            })
            .collect()
    }

    fn abrir_coleccion(&mut self, id: &IdBase, textos: &Catalogo) {
        let repo: RepoCompartido = self.repo.clone();
        let formateador = pindesk_store::textos_formato::formateador_para(textos.idioma());
        let mut estado = EstadoDeBase::new(id.clone(), repo, Box::new(ahora_local))
            .con_yo(self.yo.clone())
            .con_formateador(formateador.clone())
            .con_motor(Box::new(MotorDeConsultasColumnar::new(formateador.clone())));
        estado.recargar();
        self.recientes.retain(|r| r != id);
        self.recientes.insert(0, id.clone());
        self.recientes.truncate(RECIENTES);
        self.caja(&Campo::BuscarColeccion).vaciar();
        self.coleccion = Some(Coleccion {
            estado,
            buscando: false,
            scroll: 0.0,
            enfocada: None,
            ultimo_clic: None,
            hoja: None,
            hoja_scroll: 0.0,
            scroll_x: 0.0,
            arrastre: None,
            celda: None,
            editando: None,
            documento: None,
            formulas: std::sync::Arc::new(pindesk_bases::formulas::MotorDeFormulas::new(
                formateador.clone(),
                std::sync::Arc::new(
                    pindesk_store::textos_formulas::TextosDeFormulasFluent::nuevo(textos.idioma()),
                ),
            )),
        });
        self.menu = None;
        self.foco_campo = None;
    }

    /// **Una coleccion nueva** con su titulo y su primera vista con el
    /// nombre de serie, traducido (`ponerNombresDeSerie`), y abierta.
    fn crear_coleccion(&mut self, chat: Option<String>, textos: &Catalogo) {
        let dentro = chat.map(|c| IdFila::new(format!("chat:{c}")));
        let id = self.repo.borrow_mut().crear_base(
            &textos.t("col-coleccion-nueva-nombre"),
            dentro,
            None,
        );
        {
            let mut r = self.repo.borrow_mut();
            if let Some(b) = r.base(&id) {
                if let Some(mut p) = b.titulo().cloned().filter(|p| p.nombre.trim().is_empty()) {
                    p.nombre = textos.t("col-prop-nombre");
                    let _ = r.aplicar(&Operacion::EditarEsquema {
                        base: id.clone(),
                        cambio: CambioEsquema::PonerPropiedad(Box::new(p)),
                    });
                }
                if let Some(mut v) = b
                    .vistas_vivas()
                    .first()
                    .map(|v| (*v).clone())
                    .filter(|v| v.nombre.trim().is_empty())
                {
                    v.nombre = textos.t("col-vista-todos");
                    let _ = r.aplicar(&Operacion::EditarVista {
                        base: id.clone(),
                        id: v.id.clone(),
                        vista: Some(Box::new(v)),
                    });
                }
            }
            let _ = r.tomar_cambios();
        }
        self.abrir_coleccion(&id, textos);
    }

    // ─────────────────────────────── Pintar ───────────────────────────────

    /// Pinta Mesa encima de la lista y el chat. Sin Mesa puesta no pinta
    /// nada y olvida donde estaba.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pintar(
        &self,
        p: &Pintor,
        d: &Disposicion,
        tema: &Tema,
        escala: u32,
        textos: &Catalogo,
        fichas: &[pindesk_proyecto::almacen::Ficha],
        ahora: Instant,
    ) {
        let zona = zona_de(d);
        if !self.abierta || zona.ancho == 0 || zona.alto == 0 {
            self.pintada.set(None);
            self.zonas.borrow_mut().clear();
            return;
        }
        self.pintada.set(Some(zona));
        self.zonas.borrow_mut().clear();
        let caja_hoja = self
            .coleccion
            .as_ref()
            .and_then(|c| c.hoja.as_ref())
            .map(|_| hojas::caja_de_hoja(rf(zona), escala as f32 / 100.0, d.pie_lista as f32));
        self.caja_hoja.set(caja_hoja);
        let capa_raton = match self.raton {
            Some(l) if self.menu.as_ref().is_some_and(|m| m.contiene(l, escala)) => CAPA_MENU,
            Some(l) if caja_hoja.is_some_and(|c| dentro(c, l)) => CAPA_HOJA,
            _ if caja_hoja.is_some() => CAPA_HOJA,
            _ => CAPA_PANTALLA,
        };
        let pz = Pz {
            p,
            t: tema,
            e: escala as f32 / 100.0,
            tx: textos,
            zonas: &self.zonas,
            raton: self.raton,
            capa: Cell::new(CAPA_PANTALLA),
            capa_raton,
            noche: es_noche(tema),
            ahora,
        };
        let z = rf(zona);
        p.con_recorte(z, |p| {
            p.rellenar(z, tema.lista);
            // Lo que tapa la barra inferior (abajo a la izquierda) queda
            // fuera del contenido.
            let contenido = RectF {
                alto: (z.alto - d.pie_lista as f32).max(0.0),
                ..z
            };
            let (arbol, resto) = if contenido.ancho >= 760.0 * pz.e {
                let w = 248.0 * pz.e;
                (
                    Some(RectF {
                        ancho: w,
                        ..contenido
                    }),
                    RectF {
                        x: contenido.x + w + 1.0,
                        ancho: contenido.ancho - w - 1.0,
                        ..contenido
                    },
                )
            } else {
                (None, contenido)
            };
            if let Some(a) = arbol {
                self.pintar_arbol(&pz, a, fichas);
                p.linea(
                    (a.x + a.ancho + 0.5, a.y),
                    (a.x + a.ancho + 0.5, a.y + a.alto),
                    1.0,
                    tema.separador,
                );
            }
            match &self.coleccion {
                Some(c) => self.pintar_coleccion(&pz, resto, c),
                None => self.pintar_inicio(&pz, resto, fichas),
            }
            self.pintar_aviso(&pz, contenido);
            if let (Some(c), Some(caja)) = (&self.coleccion, caja_hoja)
                && let Some(h) = &c.hoja
            {
                pz.capa.set(CAPA_HOJA);
                p.rellenar(
                    z,
                    con_alfa(
                        Color {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 1.0,
                        },
                        if es_noche(tema) { 0.55 } else { 0.32 },
                    ),
                );
                pz.zona(z, Accion::Nada);
                let tope = hojas::pintar(self, &pz, caja, c, h);
                self.tope_hoja.set(tope);
            }
            if let Some(m) = &self.menu {
                pz.capa.set(CAPA_MENU);
                m.pintar(&pz, z);
            }
        });
    }

    fn pintar_arbol(&self, pz: &Pz, r: RectF, fichas: &[pindesk_proyecto::almacen::Ficha]) {
        let e = pz.e;
        let todas = self.colecciones();
        let mut y = r.y + 12.0 * e;
        let x = r.x + 12.0 * e;
        let ancho = r.ancho - 24.0 * e;
        let alto = 36.0 * e;
        pz.p.texto_linea(
            &pz.tx.t("col-mesa-arbol"),
            x + 4.0 * e,
            y,
            13.0 * e,
            ancho,
            pz.t.apagado,
        );
        y += 26.0 * e;
        let fila =
            |y: f32, nivel: f32, icono: &Icono, texto: &str, accion: Accion, elegida: bool| {
                let f = RectF {
                    x: x + nivel * 18.0 * e,
                    y,
                    ancho: ancho - nivel * 18.0 * e,
                    alto,
                };
                if elegida {
                    pz.p.rellenar_redondeado(f, 8.0 * e, pz.t.fila_elegida);
                } else if pz.sobre(f) {
                    pz.p.rellenar_redondeado(f, 8.0 * e, pz.t.fila_sobre);
                }
                let c = if elegida {
                    pz.t.texto_elegido
                } else {
                    pz.t.texto
                };
                let lado = 18.0 * e;
                pz.p.icono(
                    icono,
                    RectF {
                        x: f.x + 8.0 * e,
                        y: f.y + (alto - lado) / 2.0,
                        ancho: lado,
                        alto: lado,
                    },
                    if elegida { c } else { pz.t.apagado },
                );
                pz.texto_centrado(texto, f.x + 34.0 * e, f, 13.0 * e, f.ancho - 40.0 * e, c);
                pz.zona(f, accion);
            };
        let abierta = self.coleccion.as_ref().map(|c| c.estado.id.clone());
        fila(
            y,
            0.0,
            &mi::GRID_VIEW,
            &pz.tx.t("col-mesa-inicio"),
            Accion::Inicio,
            abierta.is_none(),
        );
        y += alto + 8.0 * e;
        pz.seccion(&pz.tx.t("col-colecciones"), x + 4.0 * e, y, ancho);
        y += 24.0 * e;
        let nombre = |b: &ResumenBase| {
            if b.nombre.trim().is_empty() {
                pz.tx.t("col-sin-nombre")
            } else {
                b.nombre.clone()
            }
        };
        for b in todas.iter().filter(|b| pagina_de(b).is_none()) {
            if y > r.y + r.alto {
                break;
            }
            fila(
                y,
                0.0,
                &mi::TABLE_CHART,
                &nombre(b),
                Accion::AbrirColeccion(b.id.clone()),
                abierta.as_ref() == Some(&b.id),
            );
            y += alto;
        }
        y += 8.0 * e;
        pz.seccion(&pz.tx.t("col-mesa-paginas"), x + 4.0 * e, y, ancho);
        y += 24.0 * e;
        for f in fichas {
            if y > r.y + r.alto {
                break;
            }
            let hijas: Vec<&ResumenBase> = todas
                .iter()
                .filter(|b| pagina_de(b) == Some(f.id.as_str()))
                .collect();
            let desplegada = self.desplegadas.contains(&f.id);
            // El triangulo de plegar, si hay colecciones dentro.
            let tri = RectF {
                x,
                y,
                ancho: 22.0 * e,
                alto,
            };
            let pagina = RectF {
                x: x + 22.0 * e,
                ancho: ancho - 22.0 * e - 28.0 * e,
                alto,
                y,
            };
            if !hijas.is_empty() {
                let lado = 16.0 * e;
                pz.p.icono(
                    if desplegada {
                        &mi::KEYBOARD_ARROW_DOWN
                    } else {
                        &mi::CHEVRON_RIGHT
                    },
                    RectF {
                        x: tri.x + 3.0 * e,
                        y: tri.y + (alto - lado) / 2.0,
                        ancho: lado,
                        alto: lado,
                    },
                    pz.t.apagado,
                );
                pz.zona(tri, Accion::Plegar(f.id.clone()));
            }
            if pz.sobre(pagina) {
                pz.p.rellenar_redondeado(pagina, 8.0 * e, pz.t.fila_sobre);
            }
            let lado = 18.0 * e;
            pz.p.icono(
                &mi::FORUM,
                RectF {
                    x: pagina.x + 6.0 * e,
                    y: y + (alto - lado) / 2.0,
                    ancho: lado,
                    alto: lado,
                },
                pz.t.apagado,
            );
            pz.texto_centrado(
                &f.nombre,
                pagina.x + 30.0 * e,
                pagina,
                13.0 * e,
                pagina.ancho - 34.0 * e,
                pz.t.texto,
            );
            pz.zona(pagina, Accion::AbrirPagina(f.id.clone()));
            // «+»: una coleccion nueva dentro de esta pagina.
            let mas = RectF {
                x: pagina.x + pagina.ancho + 2.0 * e,
                y: y + 4.0 * e,
                ancho: 26.0 * e,
                alto: alto - 8.0 * e,
            };
            if pz.sobre(mas) || pz.sobre(pagina) {
                pz.boton_icono(
                    mas,
                    &mi::ADD,
                    Accion::CrearColeccion(Some(f.id.clone())),
                    true,
                );
            }
            y += alto;
            if desplegada {
                for b in hijas {
                    fila(
                        y,
                        1.5,
                        &mi::TABLE_CHART,
                        &nombre(b),
                        Accion::AbrirColeccion(b.id.clone()),
                        abierta.as_ref() == Some(&b.id),
                    );
                    y += alto;
                }
            }
        }
    }

    fn pintar_inicio(&self, pz: &Pz, r: RectF, fichas: &[pindesk_proyecto::almacen::Ficha]) {
        let e = pz.e;
        let margen = 24.0 * e;
        let x = r.x + margen;
        let ancho = (r.ancho - 2.0 * margen).max(0.0);
        let mut y = r.y + 16.0 * e - self.scroll;
        // La barra: el titulo, el buscador y «+ Coleccion nueva».
        pz.p.texto_linea(
            &pz.tx.t("col-mesa"),
            x,
            y + 6.0 * e,
            22.0 * e,
            160.0 * e,
            pz.t.texto,
        );
        let nueva = pz.tx.t("col-coleccion-nueva");
        let w_nueva = pz.p.medir_texto(&nueva, 13.0 * e).0 + 48.0 * e;
        let boton = RectF {
            x: x + ancho - w_nueva,
            y,
            ancho: w_nueva,
            alto: 36.0 * e,
        };
        pz.boton(
            boton,
            Some(&mi::ADD),
            &nueva,
            Accion::CrearColeccion(None),
            Estilo::Primario,
        );
        let buscar = RectF {
            x: x + 120.0 * e,
            y,
            ancho: (boton.x - x - 132.0 * e).max(0.0),
            alto: 36.0 * e,
        };
        self.campo_buscar(
            pz,
            buscar,
            Campo::BuscarMesa,
            "col-mesa-buscar",
            Accion::CerrarBusquedaMesa,
        );
        y += 48.0 * e;
        // El aviso de vista previa: solo si lo hecho vive en memoria (sin
        // el almacen de verdad, `Mesa::en`).
        if !self.guarda {
            let aviso = pz.tx.t("col-win-aviso-prueba");
            let lado = 16.0 * e;
            pz.p.icono(
                &mi::INFO,
                RectF {
                    x,
                    y: y + 1.0 * e,
                    ancho: lado,
                    alto: lado,
                },
                pz.t.apagado,
            );
            pz.p.texto_ajustado(
                &aviso,
                x + lado + 8.0 * e,
                y,
                12.0 * e,
                ancho - lado - 8.0 * e,
                pz.t.apagado,
            );
            let (_, h) =
                pz.p.medir_texto_ajustado(&aviso, 12.0 * e, ancho - lado - 8.0 * e);
            y += h.max(lado) + 14.0 * e;
        }
        let aguja = self.texto_de(&Campo::BuscarMesa);
        let todas = self.colecciones();
        let filtradas = self.colecciones_filtradas(&aguja);
        // «Seguir donde lo dejaste»: las ultimas abiertas.
        let recientes: Vec<&ResumenBase> = self
            .recientes
            .iter()
            .filter_map(|id| todas.iter().find(|b| &b.id == id))
            .take(4)
            .collect();
        if !recientes.is_empty() && aguja.trim().is_empty() {
            pz.seccion(&pz.tx.t("col-mesa-seguir"), x, y, ancho);
            y += 26.0 * e;
            let por_fila = ((ancho / (200.0 * e)) as usize).clamp(1, 4);
            let w = (ancho - (por_fila as f32 - 1.0) * 10.0 * e) / por_fila as f32;
            for (i, b) in recientes.iter().take(por_fila).enumerate() {
                let tarjeta = RectF {
                    x: x + i as f32 * (w + 10.0 * e),
                    y,
                    ancho: w,
                    alto: 84.0 * e,
                };
                let fondo = if pz.sobre(tarjeta) {
                    pz.t.fila_sobre
                } else {
                    pz.t.buscador
                };
                pz.p.rellenar_redondeado(tarjeta, 14.0 * e, fondo);
                pz.p.icono(
                    &mi::TABLE_CHART,
                    RectF {
                        x: tarjeta.x + 14.0 * e,
                        y: tarjeta.y + 12.0 * e,
                        ancho: 20.0 * e,
                        alto: 20.0 * e,
                    },
                    pz.t.enviar,
                );
                pz.p.texto_linea(
                    &nombre_de(pz.tx, b),
                    tarjeta.x + 14.0 * e,
                    tarjeta.y + 38.0 * e,
                    14.0 * e,
                    tarjeta.ancho - 28.0 * e,
                    pz.t.texto,
                );
                pz.p.texto_linea(
                    &con(pz.tx, "col-n-filas", &[n(b.filas)]),
                    tarjeta.x + 14.0 * e,
                    tarjeta.y + 58.0 * e,
                    12.0 * e,
                    tarjeta.ancho - 28.0 * e,
                    pz.t.apagado,
                );
                pz.zona(tarjeta, Accion::AbrirColeccion(b.id.clone()));
            }
            y += 84.0 * e + 18.0 * e;
        }
        pz.seccion(&pz.tx.t("col-colecciones"), x, y, ancho);
        y += 26.0 * e;
        if filtradas.is_empty() {
            let vacia = pz.tx.t(if aguja.trim().is_empty() {
                "col-mesa-vacia"
            } else {
                "col-mesa-nada"
            });
            pz.p.texto_ajustado(&vacia, x, y, 13.0 * e, ancho, pz.t.apagado);
            y += pz.p.medir_texto_ajustado(&vacia, 13.0 * e, ancho).1 + 12.0 * e;
        }
        for b in &filtradas {
            let detalle = con(pz.tx, "col-n-filas", &[n(b.filas)]);
            pz.fila_grande(
                RectF {
                    x,
                    y,
                    ancho,
                    alto: 56.0 * e,
                },
                &mi::TABLE_CHART,
                &nombre_de(pz.tx, b),
                Some(&detalle),
                Accion::AbrirColeccion(b.id.clone()),
            );
            y += 56.0 * e;
        }
        let aguja_min = pindesk_bases::conversion::sin_acentos(aguja.trim()).to_lowercase();
        let paginas: Vec<_> = fichas
            .iter()
            .filter(|f| {
                aguja_min.is_empty()
                    || pindesk_bases::conversion::sin_acentos(&f.nombre)
                        .to_lowercase()
                        .contains(&aguja_min)
            })
            .collect();
        if !paginas.is_empty() {
            y += 12.0 * e;
            pz.seccion(&pz.tx.t("col-mesa-paginas"), x, y, ancho);
            y += 26.0 * e;
            for f in paginas {
                pz.fila_grande(
                    RectF {
                        x,
                        y,
                        ancho,
                        alto: 52.0 * e,
                    },
                    &mi::FORUM,
                    &f.nombre,
                    None,
                    Accion::AbrirPagina(f.id.clone()),
                );
                y += 52.0 * e;
            }
        }
        let alto_todo = y + self.scroll - r.y + 24.0 * e;
        self.tope.set((alto_todo - r.alto).max(0.0));
    }

    /// Un buscador: la lupa, la caja y la «x» si hay algo escrito.
    fn campo_buscar(&self, pz: &Pz, r: RectF, campo: Campo, invitacion: &str, cerrar: Accion) {
        let e = pz.e;
        let enfocado = self.foco_campo.as_ref() == Some(&campo);
        pz.p.rellenar_redondeado(r, r.alto / 2.0, pz.t.buscador);
        if enfocado {
            pz.p.trazar_redondeado(r, r.alto / 2.0, 1.5 * e, pz.t.enviar);
        }
        let lado = 18.0 * e;
        pz.p.icono(
            &mi::SEARCH,
            RectF {
                x: r.x + 12.0 * e,
                y: r.y + (r.alto - lado) / 2.0,
                ancho: lado,
                alto: lado,
            },
            pz.t.apagado,
        );
        let hay = self
            .campos
            .get(&campo)
            .is_some_and(|c| !c.texto().is_empty());
        let hueco = RectF {
            x: r.x + 38.0 * e,
            ancho: (r.ancho - 38.0 * e - if hay { 34.0 * e } else { 12.0 * e }).max(0.0),
            ..r
        };
        self.pintar_caja(pz, &campo, r, hueco, &pz.tx.t(invitacion));
        pz.zona(r, Accion::EnfocarCampo(campo));
        if hay {
            let x = RectF {
                x: r.x + r.ancho - 32.0 * e,
                y: r.y + (r.alto - 24.0 * e) / 2.0,
                ancho: 24.0 * e,
                alto: 24.0 * e,
            };
            pz.boton_icono(x, &mi::CLOSE, cerrar, true);
        }
    }

    /// Pinta la caja de un campo (sin su fondo).
    fn pintar_caja(&self, pz: &Pz, campo: &Campo, zona: RectF, hueco: RectF, invitacion: &str) {
        let colores = colores_de_caja(pz.t, pz.t.texto, pz.t.apagado);
        let enfocado = self.foco_campo.as_ref() == Some(campo) && self.foco;
        match self.campos.get(campo) {
            Some(c) => c.pintar(
                pz.p,
                zona,
                hueco,
                13.0 * pz.e,
                invitacion,
                &colores,
                enfocado,
                pz.ahora,
            ),
            None => redaccion::CajaLinea::nueva().pintar(
                pz.p,
                zona,
                hueco,
                13.0 * pz.e,
                invitacion,
                &colores,
                false,
                pz.ahora,
            ),
        }
    }

    /// Un campo de texto con su marco (en las hojas).
    pub(super) fn campo(&self, pz: &Pz, r: RectF, campo: Campo, invitacion: &str) {
        let e = pz.e;
        let enfocado = self.foco_campo.as_ref() == Some(&campo);
        pz.p.rellenar_redondeado(r, 8.0 * e, pz.t.buscador);
        pz.p.trazar_redondeado(
            r,
            8.0 * e,
            if enfocado { 1.5 * e } else { 1.0 },
            if enfocado {
                pz.t.enviar
            } else {
                pz.t.separador
            },
        );
        let hueco = RectF {
            x: r.x + 10.0 * e,
            ancho: (r.ancho - 20.0 * e).max(0.0),
            ..r
        };
        self.pintar_caja(pz, &campo, r, hueco, invitacion);
        pz.zona(r, Accion::EnfocarCampo(campo));
    }

    fn pintar_coleccion(&self, pz: &Pz, r: RectF, c: &Coleccion) {
        let e = pz.e;
        let est = &c.estado;
        let (Some(base), Some(vista)) = (est.base(), est.vista()) else {
            pz.p.texto_ajustado(
                &pz.tx.t("col-no-disponible"),
                r.x + 24.0 * e,
                r.y + 24.0 * e,
                14.0 * e,
                r.ancho - 48.0 * e,
                pz.t.apagado,
            );
            let volver = RectF {
                x: r.x + 24.0 * e,
                y: r.y + 64.0 * e,
                ancho: 120.0 * e,
                alto: 34.0 * e,
            };
            pz.boton(
                volver,
                Some(&mi::ARROW_BACK),
                &pz.tx.t("col-win-volver"),
                Accion::Volver,
                Estilo::Normal,
            );
            return;
        };
        if let Some(d) = &c.documento {
            self.pintar_documento(pz, r, c, d);
            return;
        }
        let margen = 16.0 * e;
        let x = r.x + margen;
        let ancho = (r.ancho - 2.0 * margen).max(0.0);
        let mut y = r.y + 10.0 * e;
        // La cabecera: volver, el nombre y el recuento.
        let volver = RectF {
            x: r.x + 8.0 * e,
            y,
            ancho: 36.0 * e,
            alto: 36.0 * e,
        };
        pz.boton_icono(volver, &mi::ARROW_BACK, Accion::Volver, true);
        let nombre = if base.nombre.trim().is_empty() {
            pz.tx.t("col-sin-nombre")
        } else {
            base.nombre.clone()
        };
        let res = est.resultado();
        let recuento = con(pz.tx, "col-recuento", &[n(res.coinciden), n(res.total)]);
        let w_rec = pz.p.medir_texto(&recuento, 12.0 * e).0;
        pz.p.texto_linea(
            &nombre,
            volver.x + volver.ancho + 8.0 * e,
            y + 4.0 * e,
            20.0 * e,
            (ancho - w_rec - 70.0 * e).max(0.0),
            pz.t.texto,
        );
        pz.p.texto(
            &recuento,
            x + ancho - w_rec,
            y + 11.0 * e,
            12.0 * e,
            pz.t.apagado,
        );
        y += 44.0 * e;
        if est.solo_lectura() {
            let t = pz.tx.t("col-solo-lectura");
            pz.p.texto_ajustado(&t, x, y, 12.0 * e, ancho, pz.t.apagado);
            y += pz.p.medir_texto_ajustado(&t, 12.0 * e, ancho).1 + 6.0 * e;
        }
        // Las pestanas de vista y «+».
        let alto_pestana = 34.0 * e;
        let mut px = x;
        for v in base.vistas_vivas() {
            let nombre = if v.nombre.trim().is_empty() {
                pz.tx.t(textos::tipo_vista(v.tipo))
            } else {
                v.nombre.clone()
            };
            let w = (pz.p.medir_texto(&nombre, 13.0 * e).0 + 24.0 * e).min(220.0 * e);
            if px + w > x + ancho - 40.0 * e {
                break;
            }
            let pest = RectF {
                x: px,
                y,
                ancho: w,
                alto: alto_pestana,
            };
            let puesta = v.id == vista.id;
            if pz.sobre(pest) && !puesta {
                pz.p.rellenar_redondeado(pest, 8.0 * e, pz.t.fila_sobre);
            }
            pz.p.texto_linea(
                &nombre,
                pest.x + 12.0 * e,
                pest.y + (alto_pestana - pz.p.medir_texto(&nombre, 13.0 * e).1) / 2.0,
                13.0 * e,
                w - 24.0 * e,
                if puesta { pz.t.texto } else { pz.t.apagado },
            );
            if puesta {
                pz.p.rellenar_redondeado(
                    RectF {
                        x: pest.x + 8.0 * e,
                        y: pest.y + alto_pestana - 3.0 * e,
                        ancho: w - 16.0 * e,
                        alto: 3.0 * e,
                    },
                    1.5 * e,
                    pz.t.enviar,
                );
            }
            pz.zona(pest, Accion::ElegirVista(v.id.clone()));
            px += w + 2.0 * e;
        }
        if !est.solo_lectura() {
            let mas = RectF {
                x: px + 4.0 * e,
                y: y + 3.0 * e,
                ancho: 28.0 * e,
                alto: 28.0 * e,
            };
            pz.boton_icono(
                mas,
                &mi::ADD,
                Accion::AbrirHoja(Box::new(Hoja::vista_nueva(est))),
                true,
            );
        }
        y += alto_pestana;
        pz.p.linea(
            (r.x, y + 0.5),
            (r.x + r.ancho, y + 0.5),
            1.0,
            pz.t.separador,
        );
        y += 8.0 * e;
        // La barra: buscar, «Ver (n)», deshacer, rehacer, seleccionar, «+ Nueva».
        let alto_barra = 34.0 * e;
        let nueva = pz.tx.t("col-nueva");
        let w_nueva = pz.p.medir_texto(&nueva, 13.0 * e).0 + 44.0 * e;
        let mut bx = x + ancho;
        if !est.solo_lectura() {
            bx -= w_nueva;
            pz.boton(
                RectF {
                    x: bx,
                    y,
                    ancho: w_nueva,
                    alto: alto_barra,
                },
                Some(&mi::ADD),
                &nueva,
                Accion::NuevaFila,
                Estilo::Primario,
            );
            bx -= 8.0 * e;
        }
        for (icono, accion, activo) in [
            (
                &mi::CHECK_BOX,
                Accion::EmpezarSeleccion,
                !est.seleccionando(),
            ),
            (&mi::REDO, Accion::Rehacer, est.puede_rehacer()),
            (&mi::UNDO, Accion::Deshacer, est.puede_deshacer()),
        ] {
            bx -= alto_barra;
            pz.boton_icono(
                RectF {
                    x: bx,
                    y,
                    ancho: alto_barra,
                    alto: alto_barra,
                },
                icono,
                if activo { accion } else { Accion::Nada },
                activo,
            );
            bx -= 2.0 * e;
        }
        let n_ver = Filtro::condiciones(vista.filtro.as_ref())
            + vista.ordenes.len()
            + usize::from(vista.agrupar.is_some());
        let ver = if n_ver > 0 {
            con(pz.tx, "col-win-ver-n", &[n(n_ver)])
        } else {
            pz.tx.t("col-ver")
        };
        let w_ver = pz.p.medir_texto(&ver, 13.0 * e).0 + 44.0 * e;
        bx -= w_ver + 6.0 * e;
        pz.boton(
            RectF {
                x: bx,
                y,
                ancho: w_ver,
                alto: alto_barra,
            },
            Some(&mi::VIEW_SIDEBAR),
            &ver,
            Accion::AbrirHoja(Box::new(Hoja::Ver(hojas::SubVer::Principal))),
            if n_ver > 0 {
                Estilo::Marcado
            } else {
                Estilo::Normal
            },
        );
        let buscar = RectF {
            x,
            y,
            ancho: (bx - x - 8.0 * e).max(0.0),
            alto: alto_barra,
        };
        if c.buscando {
            self.campo_buscar(
                pz,
                buscar,
                Campo::BuscarColeccion,
                "col-buscar",
                Accion::CerrarBusqueda,
            );
        } else {
            let lupa = RectF {
                ancho: alto_barra,
                ..buscar
            };
            pz.boton_icono(lupa, &mi::SEARCH, Accion::AbrirBusqueda, true);
        }
        y += alto_barra + 8.0 * e;
        // La barra de seleccion.
        if est.seleccionando() {
            let barra = RectF {
                x,
                y,
                ancho,
                alto: 40.0 * e,
            };
            pz.p.rellenar_redondeado(barra, 10.0 * e, pz.t.fila_elegida);
            let texto = con(pz.tx, "col-n-seleccionadas", &[n(est.seleccion().len())]);
            pz.texto_centrado(
                &texto,
                barra.x + 14.0 * e,
                barra,
                13.0 * e,
                200.0 * e,
                pz.t.texto_elegido,
            );
            let mut sx = barra.x + barra.ancho - 6.0 * e;
            let botones: Vec<(String, Accion)> = vec![
                (pz.tx.t("col-cancelar-seleccion"), Accion::CancelarSeleccion),
                (pz.tx.t("col-win-borrar"), Accion::BorrarSeleccion),
                (pz.tx.t("col-win-duplicar"), Accion::DuplicarSeleccion),
                (pz.tx.t("col-elegir-todas"), Accion::ElegirTodas),
            ];
            for (texto, accion) in botones {
                let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 20.0 * e;
                sx -= w;
                if sx < barra.x + 150.0 * e {
                    break;
                }
                let b = RectF {
                    x: sx,
                    y: barra.y + 4.0 * e,
                    ancho: w,
                    alto: barra.alto - 8.0 * e,
                };
                let vacia = est.seleccion().is_empty()
                    && matches!(accion, Accion::BorrarSeleccion | Accion::DuplicarSeleccion);
                if pz.sobre(b) && !vacia {
                    pz.p.rellenar_redondeado(b, 8.0 * e, con_alfa(pz.t.texto_elegido, 0.15));
                }
                pz.texto_centrado(
                    &texto,
                    b.x + 10.0 * e,
                    b,
                    13.0 * e,
                    w,
                    if vacia {
                        con_alfa(pz.t.texto_elegido, 0.5)
                    } else {
                        pz.t.texto_elegido
                    },
                );
                pz.zona(b, if vacia { Accion::Nada } else { accion });
                sx -= 4.0 * e;
            }
            y += 48.0 * e;
        }
        // La vista.
        let cuerpo = RectF {
            x: r.x,
            y,
            ancho: r.ancho,
            alto: (r.y + r.alto - y).max(0.0),
        };
        let res = est.resultado();
        // La tabla, el tablero, la galeria y el calendario se pintan aunque
        // no haya filas (cabecera, columnas, «+ Nueva», el mes).
        let siempre = matches!(
            vista.tipo,
            TipoVista::Tabla
                | TipoVista::Tablero
                | TipoVista::Galeria
                | TipoVista::Calendario
                | TipoVista::Cronograma
        );
        if res.filas().is_empty() && !siempre {
            let texto = if res.total == 0 {
                pz.tx.t("col-vacia")
            } else if let Some(b) = est.busqueda().filter(|b| !b.trim().is_empty()) {
                con(pz.tx, "col-nada-buscado", &[t(b)])
            } else {
                pz.tx.t("col-ninguna-cumple")
            };
            pz.p.texto_ajustado(&texto, x, y + 16.0 * e, 14.0 * e, ancho, pz.t.apagado);
            self.tope.set(0.0);
            return;
        }
        self.pintar_vista(pz, cuerpo, c);
    }

    fn pintar_aviso(&self, pz: &Pz, r: RectF) {
        let Some(a) = &self.aviso else {
            return;
        };
        if a.desde.elapsed().as_millis() > AVISO_MS {
            return;
        }
        let e = pz.e;
        let deshacer = pz.tx.t("borr-cont-deshacer");
        let w_texto = pz.p.medir_texto(&a.texto, 13.0 * e).0;
        let w_boton = if a.deshacer {
            pz.p.medir_texto(&deshacer, 13.0 * e).0 + 24.0 * e
        } else {
            0.0
        };
        let ancho = (w_texto + w_boton + 32.0 * e).min(r.ancho - 32.0 * e);
        let caja = RectF {
            x: r.x + (r.ancho - ancho) / 2.0,
            y: r.y + r.alto - 56.0 * e,
            ancho,
            alto: 40.0 * e,
        };
        pz.p.rellenar_redondeado(caja, 10.0 * e, pz.t.texto);
        pz.texto_centrado(
            &a.texto,
            caja.x + 16.0 * e,
            caja,
            13.0 * e,
            ancho - w_boton - 24.0 * e,
            pz.t.lista,
        );
        if a.deshacer {
            let b = RectF {
                x: caja.x + caja.ancho - w_boton - 6.0 * e,
                y: caja.y + 4.0 * e,
                ancho: w_boton,
                alto: caja.alto - 8.0 * e,
            };
            pz.texto_centrado(&deshacer, b.x + 12.0 * e, b, 13.0 * e, w_boton, pz.t.enviar);
            pz.zona(b, Accion::Deshacer);
        }
    }
}

/// Donde va Mesa: todo lo de debajo de la barra de titulo (la lista y el
/// chat); la barra inferior de la lista se pinta encima.
fn colores_de_caja(tema: &Tema, texto: Color, invitacion: Color) -> redaccion::Colores {
    redaccion::Colores {
        texto,
        invitacion,
        seleccion: con_alfa(tema.enviar, 0.35),
        rayita: texto,
    }
}

fn zona_de(d: &Disposicion) -> Rect {
    d.zona
}

/// El id del chat que contiene una coleccion (`paginaDe`).
fn pagina_de(b: &ResumenBase) -> Option<&str> {
    b.dentro_de.as_ref()?.as_str().strip_prefix("chat:")
}

fn nombre_de(textos: &Catalogo, b: &ResumenBase) -> String {
    if b.nombre.trim().is_empty() {
        textos.t("col-sin-nombre")
    } else {
        b.nombre.clone()
    }
}

/// De noche si el fondo es oscuro.
fn es_noche(t: &Tema) -> bool {
    let c = t.lista;
    0.299 * c.r + 0.587 * c.g + 0.114 * c.b < 0.5
}

fn dentro(r: RectF, l: Punto) -> bool {
    let (x, y) = (l.x as f32, l.y as f32);
    x >= r.x && x <= r.x + r.ancho && y >= r.y && y <= r.y + r.alto
}

fn a_rect(r: RectF) -> Rect {
    Rect {
        x: r.x.round() as i32,
        y: r.y.round() as i32,
        ancho: r.ancho.max(0.0).round() as u32,
        alto: r.alto.max(0.0).round() as u32,
    }
}

/// Como se pinta un boton.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Estilo {
    Primario,
    Normal,
    /// Con algo puesto (el «Ver» con filtros).
    Marcado,
    Plano,
}

/// **El pincel de Mesa**: el pintor, el tema, la escala, los textos y donde
/// se apunta cada zona pulsable.
pub(super) struct Pz<'a, 'b> {
    pub p: &'a Pintor<'b>,
    pub t: &'a Tema,
    pub e: f32,
    pub tx: &'a Catalogo,
    zonas: &'a RefCell<Vec<Zona>>,
    raton: Option<Punto>,
    capa: Cell<u8>,
    capa_raton: u8,
    pub noche: bool,
    pub ahora: Instant,
}

impl Pz<'_, '_> {
    /// Apunta una zona pulsable en la capa de ahora.
    pub fn zona(&self, r: RectF, accion: Accion) {
        self.zonas.borrow_mut().push(Zona {
            r: a_rect(r),
            capa: self.capa.get(),
            accion,
            derecho: false,
        });
    }

    /// Apunta lo que hace el boton derecho en `r` (un menu). Solo se apunta
    /// si el raton esta encima: el menu se hace donde se pulsa.
    pub fn zona_derecha(&self, r: RectF, accion: impl FnOnce() -> Accion) {
        if !self.sobre(r) {
            return;
        }
        self.zonas.borrow_mut().push(Zona {
            r: a_rect(r),
            capa: self.capa.get(),
            accion: accion(),
            derecho: true,
        });
    }

    /// Si el raton esta encima (y en la capa de arriba).
    pub fn sobre(&self, r: RectF) -> bool {
        self.capa.get() == self.capa_raton && self.raton.is_some_and(|l| dentro(r, l))
    }

    /// Un texto en una linea, centrado en alto dentro de `r`.
    pub fn texto_centrado(
        &self,
        texto: &str,
        x: f32,
        r: RectF,
        tam: f32,
        ancho: f32,
        color: Color,
    ) {
        let (_, h) = self.p.medir_texto(texto, tam);
        self.p.texto_linea(
            texto,
            x,
            r.y + (r.alto - h) / 2.0,
            tam,
            ancho.max(0.0),
            color,
        );
    }

    /// El titulo de una seccion.
    pub fn seccion(&self, texto: &str, x: f32, y: f32, ancho: f32) {
        self.p
            .texto_linea(texto, x, y, 13.0 * self.e, ancho, self.t.enviar);
    }

    /// La ficha de color de una opcion. Devuelve donde acaba.
    pub fn ficha(
        &self,
        nombre: &str,
        color: pindesk_bases::modelo::Color,
        x: f32,
        y: f32,
        ancho_max: f32,
    ) -> f32 {
        let e = self.e;
        let tam = 12.0 * e;
        let (w, h) = self.p.medir_texto(nombre, tam);
        let w = w.min((ancho_max - 16.0 * e).max(0.0));
        let (fondo, letra) = textos::colores_de_opcion(color, self.noche);
        let r = RectF {
            x,
            y: y - 2.0 * e,
            ancho: w + 16.0 * e,
            alto: h + 4.0 * e,
        };
        self.p.rellenar_redondeado(r, r.alto / 2.0, fondo);
        self.p.texto_linea(nombre, x + 8.0 * e, y, tam, w, letra);
        r.x + r.ancho
    }

    /// Un boton con texto (y su icono delante).
    pub fn boton(
        &self,
        r: RectF,
        icono: Option<&Icono>,
        texto: &str,
        accion: Accion,
        estilo: Estilo,
    ) {
        let e = self.e;
        let sobre = self.sobre(r);
        let (fondo, letra) = match estilo {
            Estilo::Primario => (
                if sobre {
                    con_alfa(self.t.enviar, 0.85)
                } else {
                    self.t.enviar
                },
                Color::BLANCO,
            ),
            Estilo::Marcado => (self.t.fila_elegida, self.t.texto_elegido),
            Estilo::Normal => (
                if sobre {
                    self.t.fila_sobre
                } else {
                    self.t.buscador
                },
                self.t.texto,
            ),
            Estilo::Plano => (
                if sobre {
                    self.t.fila_sobre
                } else {
                    Color {
                        a: 0.0,
                        ..Color::NEGRO
                    }
                },
                self.t.enviar,
            ),
        };
        self.p
            .rellenar_redondeado(r, (r.alto / 2.0).min(10.0 * e), fondo);
        let tam = 13.0 * e;
        let (w, _) = self.p.medir_texto(texto, tam);
        let lado = 16.0 * e;
        let con_icono = icono.is_some();
        let total = w + if con_icono { lado + 6.0 * e } else { 0.0 };
        let mut x = r.x + ((r.ancho - total) / 2.0).max(8.0 * e);
        if let Some(i) = icono {
            self.p.icono(
                i,
                RectF {
                    x,
                    y: r.y + (r.alto - lado) / 2.0,
                    ancho: lado,
                    alto: lado,
                },
                letra,
            );
            x += lado + 6.0 * e;
        }
        self.texto_centrado(texto, x, r, tam, r.x + r.ancho - x - 6.0 * e, letra);
        self.zona(r, accion);
    }

    /// Un boton redondo con un icono. Apagado, se pinta tenue y no hace nada.
    pub fn boton_icono(&self, r: RectF, icono: &Icono, accion: Accion, activo: bool) {
        let e = self.e;
        if activo && self.sobre(r) {
            self.p
                .rellenar_redondeado(r, r.alto.min(r.ancho) / 2.0, self.t.fila_sobre);
        }
        let lado = (r.alto.min(r.ancho) * 0.6).min(20.0 * e);
        self.p.icono(
            icono,
            RectF {
                x: r.x + (r.ancho - lado) / 2.0,
                y: r.y + (r.alto - lado) / 2.0,
                ancho: lado,
                alto: lado,
            },
            if activo {
                self.t.texto
            } else {
                con_alfa(self.t.apagado, 0.5)
            },
        );
        self.zona(r, if activo { accion } else { Accion::Nada });
    }

    /// Una fila del inicio: el icono en su cuadro, el titulo y su detalle.
    pub fn fila_grande(
        &self,
        r: RectF,
        icono: &Icono,
        titulo: &str,
        detalle: Option<&str>,
        accion: Accion,
    ) {
        let e = self.e;
        if self.sobre(r) {
            self.p.rellenar_redondeado(r, 10.0 * e, self.t.fila_sobre);
        }
        let cuadro = RectF {
            x: r.x + 8.0 * e,
            y: r.y + (r.alto - 36.0 * e) / 2.0,
            ancho: 36.0 * e,
            alto: 36.0 * e,
        };
        self.p.rellenar_redondeado(cuadro, 10.0 * e, self.t.circulo);
        let lado = 20.0 * e;
        self.p.icono(
            icono,
            RectF {
                x: cuadro.x + 8.0 * e,
                y: cuadro.y + 8.0 * e,
                ancho: lado,
                alto: lado,
            },
            self.t.circulo_icono,
        );
        let x = cuadro.x + cuadro.ancho + 12.0 * e;
        let ancho = r.x + r.ancho - x - 8.0 * e;
        match detalle {
            Some(d) => {
                self.p
                    .texto_linea(titulo, x, r.y + 9.0 * e, 14.0 * e, ancho, self.t.texto);
                self.p
                    .texto_linea(d, x, r.y + 30.0 * e, 12.0 * e, ancho, self.t.apagado);
            }
            None => self.texto_centrado(titulo, x, r, 14.0 * e, ancho, self.t.texto),
        }
        self.zona(r, accion);
    }

    /// Una fila de hoja o menu: un texto (y una marca) que hace algo.
    pub fn fila(
        &self,
        r: RectF,
        texto: &str,
        detalle: Option<&str>,
        marcada: bool,
        accion: Accion,
    ) {
        let e = self.e;
        if self.sobre(r) {
            self.p.rellenar_redondeado(r, 8.0 * e, self.t.fila_sobre);
        }
        let mut x = r.x + 12.0 * e;
        if marcada {
            let lado = 16.0 * e;
            self.p.icono(
                &mi::CHECK,
                RectF {
                    x,
                    y: r.y + (r.alto - lado) / 2.0,
                    ancho: lado,
                    alto: lado,
                },
                self.t.enviar,
            );
        }
        x += 24.0 * e;
        let ancho_det = detalle.map_or(0.0, |d| {
            self.p.medir_texto(d, 12.0 * e).0.min(r.ancho * 0.5)
        });
        self.texto_centrado(
            texto,
            x,
            r,
            13.0 * e,
            r.x + r.ancho - x - ancho_det - 16.0 * e,
            self.t.texto,
        );
        if let Some(d) = detalle {
            self.texto_centrado(
                d,
                r.x + r.ancho - ancho_det - 12.0 * e,
                r,
                12.0 * e,
                ancho_det,
                self.t.apagado,
            );
        }
        self.zona(r, accion);
    }
}

impl Menu {
    const ALTO: f32 = 32.0;
    const ANCHO: f32 = 240.0;

    fn caja(&self, e: f32, limite: Option<RectF>) -> RectF {
        let alto = (self.opciones.len() as f32 * Self::ALTO + 8.0) * e;
        let ancho = (Self::ANCHO * e).max(self.ancla.ancho);
        let mut r = RectF {
            x: self.ancla.x,
            y: self.ancla.y + self.ancla.alto + 2.0 * e,
            ancho,
            alto,
        };
        if let Some(l) = limite {
            if r.x + r.ancho > l.x + l.ancho {
                r.x = (l.x + l.ancho - r.ancho).max(l.x);
            }
            if r.y + r.alto > l.y + l.alto {
                // Hacia arriba si no cabe abajo; si tampoco, pegado arriba.
                r.y = (self.ancla.y - r.alto - 2.0 * e).max(l.y);
                r.alto = r.alto.min(l.alto);
            }
        }
        r
    }

    fn contiene(&self, l: Punto, escala: u32) -> bool {
        dentro(self.caja(escala as f32 / 100.0, None), l)
    }

    fn pintar(&self, pz: &Pz, limite: RectF) {
        let e = pz.e;
        let caja = self.caja(e, Some(limite));
        pz.p.rellenar_redondeado(caja, 10.0 * e, pz.t.lista);
        pz.p.trazar_redondeado(caja, 10.0 * e, 1.0, pz.t.separador);
        pz.zona(caja, Accion::Nada);
        let mut y = caja.y + 4.0 * e;
        for o in &self.opciones {
            let r = RectF {
                x: caja.x + 4.0 * e,
                y,
                ancho: caja.ancho - 8.0 * e,
                alto: Self::ALTO * e,
            };
            if r.y + r.alto > caja.y + caja.alto {
                break;
            }
            pz.fila(r, &o.texto, None, o.marcada, o.accion.clone());
            y += Self::ALTO * e;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn mesa_con_una() -> Mesa {
        let mut m = Mesa::default();
        m.elegir(true);
        m
    }

    #[test]
    fn el_interruptor_abre_y_cierra_mesa() {
        let mut m = Mesa::default();
        assert!(!m.abierta());
        m.elegir(true);
        assert!(m.abierta());
        assert!(m.tiene_el_teclado());
        m.elegir(false);
        assert!(!m.abierta());
        assert!(!m.contiene(Punto { x: 1, y: 1 }), "sin pintar no tapa nada");
    }

    #[test]
    fn una_coleccion_nueva_trae_sus_nombres_de_serie_y_se_abre() {
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut m = mesa_con_una();
        m.crear_coleccion(None, &textos);
        let c = m.coleccion.as_ref().expect("abierta");
        let b = c.estado.base().unwrap();
        assert_eq!(b.nombre, textos.t("col-coleccion-nueva-nombre"));
        assert_eq!(b.titulo().unwrap().nombre, textos.t("col-prop-nombre"));
        assert_eq!(
            c.estado.vista().unwrap().nombre,
            textos.t("col-vista-todos")
        );
        assert_eq!(m.recientes.len(), 1);
        // Una fila nueva y deshacer: entra en la pila de la coleccion.
        m.hacer(Accion::NuevaFila, Punto { x: 0, y: 0 }, None, &[], &textos);
        assert_eq!(m.coleccion.as_ref().unwrap().estado.filas().tamano(), 1);
        assert_eq!(
            m.tecla(VK_Z, false, true, &textos),
            Respuesta::Hecho,
            "Ctrl+Z es de Mesa"
        );
        assert_eq!(m.coleccion.as_ref().unwrap().estado.filas().tamano(), 0);
        m.tecla(VK_Y, false, true, &textos);
        assert_eq!(m.coleccion.as_ref().unwrap().estado.filas().tamano(), 1);
        // Escape vuelve al inicio.
        m.tecla(VK_ESCAPE, false, false, &textos);
        assert!(m.coleccion.is_none());
    }

    #[test]
    fn la_busqueda_de_la_coleccion_filtra_en_directo_y_escape_la_cierra() {
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut m = mesa_con_una();
        m.crear_coleccion(None, &textos);
        m.hacer(
            Accion::AbrirBusqueda,
            Punto { x: 0, y: 0 },
            None,
            &[],
            &textos,
        );
        assert_eq!(m.foco_campo, Some(Campo::BuscarColeccion));
        for c in "zz".chars() {
            m.evento(Entrada::Caracter(c), &[], &textos);
        }
        assert_eq!(m.coleccion.as_ref().unwrap().estado.busqueda(), Some("zz"));
        m.tecla(VK_ESCAPE, false, false, &textos);
        assert!(m.foco_campo.is_none());
        m.tecla(VK_ESCAPE, false, false, &textos);
        let c = m.coleccion.as_ref().unwrap();
        assert!(!c.buscando);
        assert_eq!(c.estado.busqueda(), None);
    }

    #[test]
    fn una_letra_sin_campo_no_es_de_mesa_ni_ctrl_coma() {
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut m = mesa_con_una();
        assert_eq!(m.tecla(0xBC, false, true, &textos), Respuesta::NoEsMio);
    }
}
