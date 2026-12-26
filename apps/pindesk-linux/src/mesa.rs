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

mod a_una_base;
mod adjuntar;
mod archivos;
mod base;
mod boton;
mod calendario;
mod celdas;
mod comentarios;
mod conectores;
mod cronograma;
mod desde_chat;
mod elegir_filas;
mod en_fondo;
mod enlazadas;
mod fila;
mod galeria;
mod grafico;
mod historial;
mod hoja_archivo;
mod hojas;
mod ia;
mod inbox;
mod lista;
mod lugar;
mod pintores;
mod plantillas;
mod portada;
mod procedencia;
#[cfg(test)]
mod pruebas_de_huecos;
mod relaciones;
mod seguir;
mod semana;
mod tabla;
mod tablero;
mod tarea;
mod textos;
mod ventana;
mod vincular;
mod vistas;
use ventana::*;
pub(crate) use ventana::{fichero_del_mensaje as fichero_de_mensaje, tomar_refrescar};

/// Las fotos ya subidas para pintar (las portadas de la galeria, los
/// archivos): `ruta -> (mapa, ancho, alto)`. La ventana las sube.
pub(crate) type Fotos = HashMap<std::path::PathBuf, (pindesk_render::Mapa, u32, u32)>;

use pindesk_accesible::{Papel, Zona as Dicha};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::time::Instant;

use pindesk_bases::consultas::MotorDeConsultasColumnar;
use pindesk_bases::fecha::{Dia, Hora};
use pindesk_bases::formulas::Ahora;
use pindesk_bases::interfaz::{Accion as Hecha, EstadoDeBase, PasoPerdido, RepoCompartido};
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

pub(super) use conectores::PedidoAVentana;
use conectores::{AccionEncima, Encima};
pub(super) use desde_chat::{DesdeMensaje, se_convierte};
pub(super) use hojas::{AccionDeHoja, Desplegable, Hoja};
use pintores::{Arrastre, PedidoDeVista, RegistroDePintores};
pub(super) use procedencia::es_de_la_mesa;
use textos::{con, n, t};

const VK_RETROCESO: u32 = 0x08;
const VK_ENTRAR: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_SUPR: u32 = 0x2E;
const VK_TAB: u32 = 0x09;
const VK_FIN: u32 = 0x23;
const VK_INICIO: u32 = 0x24;
const VK_IZQUIERDA: u32 = 0x25;
const VK_ARRIBA: u32 = 0x26;
const VK_ABAJO: u32 = 0x28;
const VK_DERECHA: u32 = 0x27;
const VK_A: u32 = 0x41;
const VK_V: u32 = 0x56;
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
    BuscarInbox,
    /// El nombre de una base nueva y la fila que se busca al anadir algo.
    NombreBase,
    /// El nombre de la plantilla que se edita.
    NombrePlantilla,
    DescripcionBase,
    BuscarFila,
    NombreVista,
    NombreVistaNueva,
    NombrePropiedad,
    OpcionNueva,
    /// El selector de tipo de una propiedad.
    BuscarTipo,
    /// El editor de un boton: su texto y el valor de una de sus acciones.
    TextoBoton,
    ValorBoton(pindesk_bases::interfaz::editor_de_boton::Ruta),
    /// La fuente de una formula.
    Formula,
    /// El valor de la condicion del filtro en esa ruta.
    Valor(Vec<usize>),
    /// El «hasta» de un rango.
    Hasta(Vec<usize>),
    /// El editor de una linea de la celda que se edita (PT6a).
    Celda,
    /// Lo que se escribe en un bloque del documento de una fila (PT7).
    Bloque,
    /// El nombre de la coleccion nueva al importar (PT9).
    NombreImportacion,
    /// El texto pegado para la IA y un valor de su vista previa (PT10).
    TextoIa,
    ValorIa,
    /// Un comentario nuevo o una respuesta, sobre un bloque (PT7).
    Comentario,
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
    /// Desde una vista enlazada: abrir su coleccion (y esa fila).
    AbrirEnlazada(IdBase, Option<IdFila>),
    /// «Ver todas» de una vista enlazada: la coleccion entera con la vista
    /// del bloque prestada (su filtro y el extra unidos con Y).
    VerTodas(IdBase, Box<pindesk_bases::modelo::Vista>),
    /// El Inbox, buscar algo en el, y las vistas que se hacen solas.
    IrAlInbox,
    BuscarEnInbox(String),
    MasVistas,
    Inbox(inbox::AccionDeInbox),
    /// Elegir del Inbox lo que entra como filas nuevas en la base abierta.
    FilasDelInbox,
    Adjuntar(adjuntar::AccionDeAdjuntar),
    /// El constructor de filtros de la vista.
    Filtrar,
    /// Solo decir algo (la clave de su texto).
    Avisar(&'static str),
    /// «Deshacer» del aviso de abajo.
    DeshacerAviso,
    Base(Box<base::AccionDeBase>),
    Archivo(hoja_archivo::AccionDeArchivo),
    /// Las filas con que vincular la abierta, y la elegida.
    Vincular(Option<(IdBase, IdFila)>),
    /// Una fila de la lista de «elegir filas relacionadas».
    ElegirFila(IdFila),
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
    /// Lo de los conectores (importar, exportar, pegar).
    Encima(Box<AccionEncima>),
    /// Abrir el asistente de importacion (a la coleccion abierta o nueva).
    Importar(bool),
    Exportar,
    PegarFilas,
    /// La IA de la coleccion: crear filas (false) o rellenar (true).
    Ia(bool),
    /// Las plantillas de fila y las propias de coleccion (PT8).
    Plantilla(plantillas::AccionDePlantilla),
}

/// Lo que pide Mesa a la ventana.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Respuesta {
    /// No era suyo: que siga su camino.
    NoEsMio,
    /// Atendido (hay que repintar).
    Hecho,
    /// Atendido, y se ve igual que estaba.
    Igual,
    /// Un dialogo del sistema (abrir o guardar un archivo).
    Pedir(PedidoAVentana),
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
/// Con mas opciones de las que caben, se desplaza con la rueda.
pub(super) struct Menu {
    ancla: RectF,
    opciones: Vec<OpcionDeMenu>,
    /// La primera que se ve, y donde quedo pintado con cuantas cabian.
    primera: usize,
    pintado: Cell<Option<(RectF, usize)>>,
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
    /// Lo que lo deshace si la base no es la abierta.
    inversa: Option<(IdBase, Operacion)>,
    desde: Instant,
}

/// Lo que se ve sin ninguna base abierta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Pantalla {
    #[default]
    Inicio,
    Inbox,
    MasVistas,
}

/// Lee el indice del Inbox (con el nombre de la base de cada chat de base).
type LeerIndice = Box<dyn Fn(&HashMap<String, String>) -> pindesk_bases::interfaz::inbox::Indice>;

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
    /// En modo plantilla (§10.3): la plantilla de fila que se edita como
    /// una fila, sobre `plantillas::modo::RepositorioDePlantilla`.
    pub plantilla: Option<String>,
    /// Abierta desde el documento de una fila (una vista enlazada): a donde
    /// vuelve «Volver».
    vuelta: Option<(IdBase, IdFila)>,
    /// Sobre una vista prestada (`RepositorioDeVistaPrestada`).
    prestada: bool,
    /// Editando el filtro extra de ese bloque enlazado del documento de
    /// `vuelta`: al volver, lo de la vista prestada se guarda en el bloque.
    pub filtro_de: Option<(IdBloque, enlazadas::Prestado)>,
    /// La fila recien creada que falta por nombrar: su sitio en la tabla lo
    /// dice la consulta que esta en marcha.
    por_nombrar: Option<IdFila>,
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
    pantalla: Pantalla,
    inbox: inbox::EstadoInbox,
    leer_indice: Option<LeerIndice>,
    /// A donde van los archivos del equipo que se estan eligiendo.
    adjuntar_a: Option<inbox::ParaElegir>,
    pub campos: HashMap<Campo, redaccion::CajaLinea>,
    pub foco_campo: Option<Campo>,
    menu: Option<Menu>,
    aviso: Option<Aviso>,
    scroll: f32,
    raton: Option<Punto>,
    mirado: RefCell<Mirado>,
    zonas: RefCell<Vec<Zona>>,
    /// La zona entera y el tope del scroll del ultimo fotograma.
    pintada: Cell<Option<Rect>>,
    tope: Cell<f32>,
    /// Lo que una vista pidio desplazarse ella sola (la Semana, a las
    /// 8:00): se suma a `Coleccion::scroll` al pintar y se le pasa en
    /// cuanto se toca el desplazamiento.
    desfase: Cell<f32>,
    tope_hoja: Cell<f32>,
    /// La caja de la hoja abierta (para la rueda y el clic fuera).
    caja_hoja: Cell<Option<RectF>>,
    /// Donde se pinto el tipo que tienen las flechas del selector (su `y` y
    /// la escala).
    tipo_enfocado: Cell<Option<(f32, f32)>>,
    /// Vuelve a leer las colecciones del sistema (chats, mensajes, tareas).
    refrescar_sistema: Option<Box<dyn Fn()>>,
    /// Lo de encima de todo: importar, exportar, confirmar un pegado.
    encima: Option<Encima>,
    encima_scroll: f32,
    /// Un dialogo del sistema pedido al pulsar; lo contesta `evento`.
    pedido: Option<PedidoAVentana>,
    /// La raiz de datos, el aparato y el almacen (guardar el origen de la
    /// IA en el chat de la coleccion); nada en la Mesa de memoria.
    raiz: Option<std::path::PathBuf>,
    aparato: String,
    almacen: Option<std::sync::Arc<dyn pindesk_almacen::AlmacenDeMensajes>>,
    idioma: pindesk_store::Idioma,
    /// Las fotos que pidio el ultimo fotograma (portadas) y los ficheros de
    /// los mensajes del chat de la coleccion abierta, por uid.
    fotos_pedidas: RefCell<Vec<std::path::PathBuf>>,
    adjuntos: RefCell<HashMap<String, archivos::AdjuntosDelChat>>,
    /// Los hilos abiertos por bloque de la fila abierta (PT7).
    contadores: RefCell<comentarios::Contadores>,
    /// Las consultas de las vistas enlazadas a la vista (PT8).
    enlazadas: RefCell<enlazadas::CacheDeEnlazadas>,
    /// Cuantas filas cumplen el filtro que se esta montando.
    recuento: RefCell<seguir::Recuento>,
    /// Lo que se esta haciendo en otro hilo (copiar, sacar huellas).
    trabajos: Vec<en_fondo::EnFondo>,
    /// Las bases que se estan borrando para siempre: ya no se ensenan.
    borrando: std::collections::HashSet<IdBase>,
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
    pub fn en(raiz: &std::path::Path, idioma: pindesk_store::Idioma) -> Mesa {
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
            almacen.clone(),
            &aparato,
            Box::new(reloj_ms),
            reloj_ms() as u64,
        );
        let yo = repo.yo.clone();
        // **Las colecciones del sistema** (PT9): los chats, mensajes y
        // tareas de siempre, vistos como colecciones, junto a las propias.
        let textos =
            pindesk_bases::sistema::TextosDelSistemaPorClaves::new(Box::new(move |clave| {
                texto_en(idioma, clave)
            }));
        let sistema = pindesk_bases::sistema::RepositorioDelSistema::new(
            Box::new(pindesk_proyecto::colecciones::FuenteDelAlmacen::new(raiz)),
            // Lo propio (esquema y valores que el usuario anade) vive en el
            // almacen y viaja (`LoPropioQueViaja`); lo de los archivos
            // locales de antes se migra una vez.
            Box::new(pindesk_almacen::lo_propio_que_viaja::LoPropioQueViaja::new(
                pindesk_almacen::lo_propio_que_viaja::SitioEnElAlmacen::new(raiz),
                [
                    raiz.join("colecciones").join("sistema"),
                    // Donde lo guardaba Android: por si la carpeta de datos
                    // viene de una copia del movil.
                    pindesk_almacen::lo_propio_que_viaja::carpeta_de_antes(raiz),
                ],
            )),
            Some(Box::new(
                pindesk_proyecto::colecciones::EscritorDelAlmacen::new(raiz),
            )),
            Box::new(textos),
            &zona_id(),
            Box::new(reloj_ms),
        )
        .con_identidad(yo.clone(), &aparato);
        let combinado = Rc::new(RefCell::new(
            pindesk_bases::sistema::RepositorioConSistema::new(repo, sistema),
        ));
        let para_refrescar = combinado.clone();
        let para_el_inbox = combinado.clone();
        let mut m = Mesa::con_repo(combinado, yo, true);
        m.refrescar_sistema = Some(Box::new(move || {
            para_refrescar.borrow().sistema.refrescar()
        }));
        m.leer_indice = Some(Box::new(move |bases| {
            para_el_inbox
                .borrow()
                .sistema
                .con_foto(|foto| pindesk_bases::interfaz::inbox::Indice::de(foto, bases))
        }));
        m.raiz = Some(raiz.to_path_buf());
        m.aparato = aparato;
        m.almacen = Some(almacen);
        m.idioma = idioma;
        m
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
            pantalla: Pantalla::Inicio,
            inbox: inbox::EstadoInbox::default(),
            leer_indice: None,
            adjuntar_a: None,
            campos: HashMap::new(),
            foco_campo: None,
            menu: None,
            aviso: None,
            scroll: 0.0,
            raton: None,
            mirado: Default::default(),
            zonas: RefCell::new(Vec::new()),
            pintada: Cell::new(None),
            tope: Cell::new(0.0),
            desfase: Cell::new(0.0),
            tope_hoja: Cell::new(0.0),
            caja_hoja: Cell::new(None),
            tipo_enfocado: Cell::new(None),
            refrescar_sistema: None,
            encima: None,
            encima_scroll: 0.0,
            pedido: None,
            raiz: None,
            aparato: String::new(),
            almacen: None,
            idioma: pindesk_store::Idioma::Espanol,
            fotos_pedidas: RefCell::new(Vec::new()),
            adjuntos: RefCell::new(HashMap::new()),
            contadores: RefCell::new(comentarios::Contadores::default()),
            enlazadas: RefCell::new(enlazadas::CacheDeEnlazadas::default()),
            recuento: RefCell::default(),
            trabajos: Vec::new(),
            borrando: Default::default(),
        }
    }
}

thread_local! {
    /// Los textos de las colecciones del sistema (nombres de colecciones y
    /// propiedades): un catalogo propio, en el idioma de la ventana.
    static CATALOGO_DEL_SISTEMA: RefCell<Option<Catalogo>> = const { RefCell::new(None) };
}

/// Un texto del catalogo sin tenerlo a mano (lo que se pide al pintar una
/// celda, el nombre de una nota de voz).
fn texto_en(idioma: pindesk_store::Idioma, clave: &str) -> String {
    CATALOGO_DEL_SISTEMA.with(|c| {
        c.borrow_mut()
            .get_or_insert_with(|| Catalogo::nuevo(idioma))
            .t(clave)
    })
}

/// La zona del aparato como desfase fijo (`+01:00`), la de las fechas que
/// se escriben y se muestran.
pub(super) fn zona_id() -> String {
    let m = pindesk_sistema::entorno::desfase_local_ms() / 60_000;
    let s = if m < 0 { '-' } else { '+' };
    format!("{s}{:02}:{:02}", m.abs() / 60, m.abs() % 60)
}

pub(super) fn zona_del_aparato() -> pindesk_bases::formulas::zonas::Zona {
    pindesk_bases::formulas::zonas::Zona::de(&zona_id())
        .unwrap_or_else(pindesk_bases::formulas::zonas::Zona::utc)
}

fn reloj_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// **«Ahora»** para las fechas relativas: el dia y la hora locales y el
/// desfase con UTC como zona (`+01:00`).
fn ahora_local() -> Ahora {
    let local = reloj_ms() + pindesk_sistema::entorno::desfase_local_ms();
    let dia = Dia::de_ordinal(local.div_euclid(86_400_000));
    let ms = local.rem_euclid(86_400_000);
    let hora = Hora::nueva(
        (ms / 3_600_000) as u32,
        (ms / 60_000 % 60) as u32,
        (ms / 1000 % 60) as u32,
    )
    .unwrap_or(Hora::hm(0, 0));
    Ahora {
        fecha: dia,
        hora,
        zona: zona_id(),
    }
}

impl Mesa {
    /// La parte del interruptor que va puesta, si es Mesa.
    /// Si hay algo en marcha en otro hilo (un trabajo, la IA): la ventana
    /// sigue latiendo para recogerlo.
    pub(super) fn ocupada(&self) -> bool {
        !self.trabajos.is_empty() || matches!(&self.encima, Some(Encima::Ia(ia)) if ia.pensando())
    }

    /// Las fotos que pidio el ultimo fotograma, para subirlas antes del
    /// siguiente.
    pub(super) fn fotos_a_cargar(&self) -> Vec<std::path::PathBuf> {
        if !self.abierta {
            return Vec::new();
        }
        self.fotos_pedidas.borrow().clone()
    }

    #[allow(dead_code)]
    pub(super) fn abierta(&self) -> bool {
        self.abierta
    }

    /// Lo que hace pulsar `parte` en el interruptor.
    pub(super) fn elegir(&mut self, mesa: bool) {
        self.abierta = mesa;
        self.foco = self.abierta;
        self.menu = None;
        if self.abierta {
            self.refrescar();
        } else {
            self.foco_campo = None;
            self.pintada.set(None);
            self.zonas.borrow_mut().clear();
        }
    }

    /// **Lo que cambio en las bases sin pasar por la abierta** (la
    /// sincronizacion, otra ventana, una fila hecha en otra base): si es de
    /// la abierta o de una de la que lee, se vuelve a consultar. Devuelve si
    /// habia algo.
    pub(super) fn atender_cambios(&mut self) -> bool {
        let cambios = self.repo.borrow_mut().tomar_cambios();
        if cambios.is_empty() {
            return false;
        }
        self.enlazadas.borrow_mut().olvidar();
        self.olvidar_recuento();
        if let Some(c) = self.coleccion.as_mut() {
            c.estado.escuchar(&cambios);
        }
        self.seguir_las_filas();
        true
    }

    /// Vuelve a leer lo que hay en PinDesk (las colecciones del sistema).
    fn refrescar(&mut self) {
        if let Some(f) = &self.refrescar_sistema {
            f();
            let _ = self.repo.borrow_mut().tomar_cambios();
            if let Some(c) = self.coleccion.as_mut() {
                c.estado.recargar();
            }
            self.seguir_las_filas();
        }
        self.adjuntos.borrow_mut().clear();
        self.recalcular_inbox();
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
        // Mientras la IA piensa, se mira cada poco si llego la respuesta.
        if matches!(&self.encima, Some(Encima::Ia(ia)) if ia.pensando()) {
            return Some(100);
        }
        if self.calculando() {
            return Some(30);
        }
        if !self.trabajos.is_empty() {
            return Some(en_fondo::CADA_MS);
        }
        let c = self.foco_campo.as_ref()?;
        self.campos.get(c)?.ms_hasta_parpadeo(ahora)
    }

    /// En que capa cae el raton: la del menu, la de la hoja o la de debajo.
    fn capa_en(&self, l: Option<Punto>, escala: u32) -> u8 {
        let hoja = self.caja_hoja.get();
        match l {
            Some(l) if self.menu.as_ref().is_some_and(|m| m.contiene(l, escala)) => CAPA_MENU,
            _ if hoja.is_some() => CAPA_HOJA,
            _ => CAPA_PANTALLA,
        }
    }

    /// Si con el raton en `l` lo ultimo pintado saldria distinto: entra o
    /// sale de algo por lo que el pintado pregunto ([`Pz::sobre`]).
    fn cambia_con_el_raton(&self, l: Punto) -> bool {
        let m = self.mirado.borrow();
        m.lo_sigue
            || self.capa_en(Some(l), m.escala) != m.capa
            || m.cajas
                .iter()
                .any(|r| m.raton.is_some_and(|a| dentro(*r, a)) != dentro(*r, l))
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
        let r = self.atender(ev, fichas, textos);
        self.volver_del_filtro(textos);
        r
    }

    fn atender(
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
                let mut pintar = self.cambia_con_el_raton(l);
                if let Some(c) = self.foco_campo.clone()
                    && self.campos.get(&c).is_some_and(|x| x.eligiendo())
                {
                    self.caja(&c).arrastrar(l);
                    pintar = true;
                }
                self.raton = Some(l);
                self.arrastrar(l);
                pintar |= self
                    .coleccion
                    .as_ref()
                    .is_some_and(|c| c.arrastre.is_some());
                // Mover el raton solo repinta si cambia algo de lo pintado.
                if pintar {
                    Respuesta::Hecho
                } else {
                    Respuesta::Igual
                }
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
                self.pulsar_derecho(l, textos);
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
                if let Some(m) = self.menu.as_mut() {
                    if !m.rueda(delta) {
                        self.menu = None;
                    }
                } else if self.en_inbox() && self.encima.is_none() {
                    let tope = self.tope.get();
                    self.inbox.scroll = (self.inbox.scroll - paso).clamp(0.0, tope);
                } else if !en_hoja && self.rueda_de_vista(delta, textos) {
                    // De lado (Mayus o la rueda horizontal) o zoom (Ctrl).
                } else if en_hoja && self.encima.is_some() {
                    self.encima_scroll =
                        (self.encima_scroll - paso).clamp(0.0, self.tope_hoja.get());
                } else if en_hoja && let Some(c) = self.coleccion.as_mut() {
                    c.hoja_scroll = (c.hoja_scroll - paso).clamp(0.0, self.tope_hoja.get());
                } else if let Some(c) = self.coleccion.as_mut() {
                    if c.hoja.is_none() {
                        c.scroll =
                            (c.scroll + self.desfase.take() - paso).clamp(0.0, self.tope.get());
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
                if !self.en_inbox()
                    && self.encima.is_none()
                    && self.tecla_de_vista(vk, shift, ctrl, textos)
                {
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
                if self.encima.is_some() {
                    self.encima = None;
                } else {
                    self.cerrar_hoja();
                }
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
            if self.foco_campo == Some(Campo::NombrePlantilla) {
                self.guardar_nombre_de_plantilla(textos);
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
        if let Some(p) = self.pedido.take() {
            return Respuesta::Pedir(p);
        }
        Respuesta::Hecho
    }

    fn tecla(&mut self, vk: u32, shift: bool, ctrl: bool, textos: &Catalogo) -> Respuesta {
        if !ctrl && self.tecla_del_selector(vk, shift, textos) {
            return Respuesta::Hecho;
        }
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
            // Ctrl+Z en una celda recien abierta, sin nada que deshacer en
            // ella: es el de la Mesa (deshace la fila), no el de la caja.
            let de_la_mesa = ctrl
                && !shift
                && vk == VK_Z
                && campo == Campo::Celda
                && !self.caja(&campo).hay_deshacer();
            if de_la_mesa {
                // La fila que se nombraba se va: ni su editor ni su celda.
                self.foco_campo = None;
                if let Some(c) = self.coleccion.as_mut() {
                    c.editando = None;
                    c.celda = None;
                }
                self.paso(true, textos);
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
                self.escape(textos);
                Respuesta::Hecho
            }
            (VK_IZQUIERDA | VK_DERECHA, _) if matches!(self.encima, Some(Encima::Archivo(_))) => {
                let pasos = if vk == VK_IZQUIERDA { -1 } else { 1 };
                self.hacer_archivo(hoja_archivo::AccionDeArchivo::Pasar(pasos), textos);
                Respuesta::Hecho
            }
            (VK_ENTRAR, _) if matches!(self.encima, Some(Encima::Archivo(_))) => {
                self.hacer_archivo(hoja_archivo::AccionDeArchivo::Abrir, textos);
                Respuesta::Hecho
            }
            // Con una hoja encima, lo de debajo no se toca.
            _ if self.encima.is_some() => Respuesta::Hecho,
            (VK_F, true) if self.en_inbox() => {
                self.foco_campo = Some(Campo::BuscarInbox);
                Respuesta::Hecho
            }
            (VK_A, true) if self.en_inbox() => {
                self.elegir_todo_el_inbox();
                Respuesta::Hecho
            }
            (VK_Z, true) if self.aviso.as_ref().is_some_and(|a| a.inversa.is_some()) => {
                self.deshacer_aviso(textos);
                Respuesta::Hecho
            }
            (VK_Z | VK_Y | VK_V | VK_SUPR | VK_RETROCESO, _) if self.en_inbox() => Respuesta::Hecho,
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
            (VK_V, true) => {
                // Ctrl+V en una celda de archivos o en la pagina de una fila:
                // adjuntar lo copiado; en una coleccion: pegar filas.
                if self.pegar_archivos(textos) {
                    return Respuesta::Hecho;
                }
                if self.coleccion.as_ref().is_some_and(|c| {
                    c.hoja.is_none()
                        && c.documento.is_none()
                        && !c.estado.solo_lectura()
                        && !c.estado.id.es_del_sistema()
                }) && self.encima.is_none()
                {
                    self.pegar_filas(textos);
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
    fn escape(&mut self, textos: &Catalogo) {
        if self.encima.take().is_some() {
            self.foco_campo = None;
            return;
        }
        if self.en_inbox() {
            self.atras_del_inbox();
            return;
        }
        let Some(c) = self.coleccion.as_mut() else {
            self.pantalla = Pantalla::Inicio;
            self.scroll = 0.0;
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
            self.volver(textos);
        }
    }

    /// Atras: de la fila a su base, de «Ver todas» a la pagina desde la que
    /// se abrio, y de una base al inicio.
    fn volver(&mut self, textos: &Catalogo) {
        if self
            .coleccion
            .as_ref()
            .is_some_and(|c| c.documento.is_some())
        {
            self.cerrar_fila(textos);
        } else if let Some((base, fila)) = self.coleccion.as_mut().and_then(|c| c.vuelta.take()) {
            let filtro = self.coleccion.as_mut().and_then(|c| c.filtro_de.take());
            self.abrir_coleccion(&base, textos);
            self.abrir_fila(&fila, textos);
            if let Some((bloque, prestado)) = filtro {
                self.guardar_filtro_enlazado(&fila, &bloque, &prestado, textos);
            }
        } else {
            self.coleccion = None;
        }
    }

    /// Cerrado el constructor del filtro de una vista enlazada (aplicado o
    /// no), se vuelve a su pagina: a eso se habia ido.
    fn volver_del_filtro(&mut self, textos: &Catalogo) {
        let cerrado = self
            .coleccion
            .as_ref()
            .is_some_and(|c| c.filtro_de.is_some() && !matches!(c.hoja, Some(Hoja::Filtros(_))));
        if cerrado {
            self.cerrar_hoja();
            self.volver(textos);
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
        // Lo suyo ya lo recargo el estado; lo de otras bases de las que lee
        // (o que llego mientras tanto), aqui.
        let cambios = self.repo.borrow_mut().tomar_cambios();
        if let Some(c) = self.coleccion.as_mut()
            && cambios.iter().any(|x| x.base != c.estado.id)
        {
            c.estado.escuchar(&cambios);
        }
        self.seguir_las_filas();
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        if let Some(p) = c.estado.tomar_perdido() {
            // Un deshacer que no se podia dar tal cual: que ha pasado y como
            // seguir, en vez del error a secas.
            c.estado.olvidar_error();
            let texto = match p {
                PasoPerdido::Avisado => textos.t("mesa-b-paso-imposible"),
                PasoPerdido::EnParte => textos.t("mesa-b-paso-en-parte"),
                PasoPerdido::Saltados(k) => con(textos, "mesa-b-pasos-saltados", &[n(k)]),
            };
            self.aviso = Some(Aviso {
                texto,
                deshacer: false,
                inversa: None,
                desde: Instant::now(),
            });
        } else if let Some(e) = c.estado.error().cloned() {
            c.estado.olvidar_error();
            self.aviso = Some(Aviso {
                texto: textos.t(textos::error(&e)),
                deshacer: false,
                inversa: None,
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
                Hecha::Boton => textos.t("col-boton-hecho"),
            };
            self.aviso = Some(Aviso {
                texto,
                deshacer: true,
                inversa: None,
                desde: Instant::now(),
            });
        }
    }

    /// Entrar en un campo: lo que haria su boton.
    fn entrar_en(&mut self, campo: &Campo, textos: &Catalogo) {
        match campo {
            Campo::BuscarMesa => {
                let aguja = self.texto_de(campo);
                if let Some(b) = self.bases_filtradas(&aguja).first() {
                    let id = b.id.clone();
                    self.abrir_coleccion(&id, textos);
                }
            }
            Campo::NombreBase | Campo::DescripcionBase
                if matches!(self.encima, Some(Encima::Base(_))) =>
            {
                let a = match self.encima {
                    Some(Encima::Base(base::HojaDeBase::Nueva { .. })) => base::AccionDeBase::Crear,
                    _ => base::AccionDeBase::Guardar,
                };
                self.hacer_base(a, textos);
            }
            Campo::NombreBase => self.hacer_encima(
                AccionEncima::AUnaBase(a_una_base::AccionDeAnadir::Crear),
                textos,
            ),
            Campo::NombrePlantilla => self.guardar_nombre_de_plantilla(textos),
            Campo::NombreVista => self.hacer_hoja(AccionDeHoja::GuardarNombreVista, textos),
            Campo::NombreVistaNueva => self.hacer_hoja(AccionDeHoja::CrearVista, textos),
            Campo::OpcionNueva => self.hacer_hoja(AccionDeHoja::AnadirOpcion, textos),
            Campo::NombrePropiedad => self.hacer_hoja(AccionDeHoja::GuardarPropiedad, textos),
            Campo::Celda => self.guardar_celda(textos),
            Campo::Bloque => self.guardar_bloque(true, textos),
            Campo::NombreImportacion => self.hacer_encima(AccionEncima::Importar, textos),
            Campo::ValorIa => self.escribir_valor_ia(textos),
            Campo::Comentario => self.enviar_comentario(),
            _ => {}
        }
    }

    /// Lo escrito cambio: la busqueda filtra en directo, y el valor de una
    /// condicion va al borrador del filtro.
    fn campo_cambiado(&mut self, campo: &Campo) {
        let texto = self.texto_de(campo);
        match campo {
            Campo::BuscarMesa => self.scroll = 0.0,
            Campo::BuscarInbox => self.buscar_en_inbox(&texto),
            Campo::BuscarColeccion => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.estado.buscar(Some(&texto));
                    c.scroll = 0.0;
                    self.desfase.set(0.0);
                }
            }
            Campo::Formula => self.formula_escrita(&texto),
            Campo::TextoBoton => self.texto_de_boton_escrito(&texto),
            Campo::ValorBoton(ruta) => self.valor_de_boton_escrito(ruta, &texto),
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
                self.pantalla = Pantalla::Inicio;
                self.inbox.para = None;
                self.scroll = 0.0;
                self.refrescar();
            }
            Accion::IrAlInbox => {
                self.coleccion = None;
                self.pantalla = Pantalla::Inbox;
                self.abrir_inbox(None);
            }
            Accion::BuscarEnInbox(texto) => {
                self.coleccion = None;
                self.pantalla = Pantalla::Inbox;
                self.abrir_inbox(None);
                self.caja(&Campo::BuscarInbox).poner_texto(&texto);
                self.buscar_en_inbox(&texto);
            }
            Accion::MasVistas => {
                self.coleccion = None;
                self.inbox.para = None;
                self.pantalla = Pantalla::MasVistas;
                self.scroll = 0.0;
            }
            Accion::Inbox(a) => self.hacer_inbox(a, textos),
            Accion::FilasDelInbox => {
                if let Some(base) = self.coleccion.as_ref().map(|c| c.estado.id.clone()) {
                    self.abrir_inbox(Some(inbox::ParaElegir { base, fila: None }));
                }
            }
            Accion::Adjuntar(a) => self.hacer_adjuntar(a, textos),
            Accion::Filtrar => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.hoja = Some(Hoja::Ver(hojas::SubVer::Principal));
                    c.hoja_scroll = 0.0;
                }
                self.hacer_hoja(AccionDeHoja::AbrirFiltros, textos);
            }
            Accion::Avisar(clave) => self.avisar(textos.t(clave)),
            Accion::Base(a) => self.hacer_base(*a, textos),
            Accion::Archivo(a) => self.hacer_archivo(a, textos),
            Accion::Vincular(None) => self.abrir_vincular(),
            Accion::ElegirFila(f) => self.elegir_fila(&f, textos),
            Accion::Vincular(Some((b, f))) => self.vincular_con(&b, &f, textos),
            Accion::DeshacerAviso => self.deshacer_aviso(textos),
            Accion::AbrirColeccion(id) => self.abrir_coleccion(&id, textos),
            Accion::AbrirEnlazada(id, fila) => {
                let vuelta = self.de_donde();
                self.abrir_coleccion(&id, textos);
                if let Some(c) = self.coleccion.as_mut() {
                    c.vuelta = vuelta;
                }
                if let Some(f) = fila {
                    self.abrir_fila(&f, textos);
                }
            }
            Accion::VerTodas(id, vista) => {
                let vuelta = self.de_donde();
                let prestado = pindesk_bases::interfaz::enlazada::RepositorioDeVistaPrestada::new(
                    self.repo.clone(),
                    id.clone(),
                    *vista,
                );
                let repo: RepoCompartido = std::rc::Rc::new(std::cell::RefCell::new(prestado));
                let desde = vuelta.as_ref().map(|v| v.1.clone());
                self.abrir_coleccion_desde(&id, repo, desde, textos);
                if let Some(c) = self.coleccion.as_mut() {
                    c.vuelta = vuelta;
                    c.prestada = true;
                }
            }
            Accion::Volver if self.en_inbox() => {
                // Al elegir varios, «Cancelar la seleccion»; si no, atras.
                if !self.inbox.eligiendo {
                    self.buscar_en_inbox("");
                }
                self.atras_del_inbox();
            }
            Accion::Volver if self.coleccion.is_none() => {
                self.pantalla = Pantalla::Inicio;
                self.scroll = 0.0;
            }
            Accion::Volver => self.volver(textos),
            Accion::ElegirVista(v) => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.estado.elegir_vista(&v);
                    c.scroll = 0.0;
                    self.desfase.set(0.0);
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
                // Con la plantilla de por defecto de la vista (PT8).
                let defecto = self.plantilla_por_defecto().map(|p| p.id);
                let f = self.crear_fila_con(defecto.as_deref(), BTreeMap::new());
                self.despues(textos);
                self.nombrar_en_la_tabla(f, textos);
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
            Accion::AbrirHoja(h) if matches!(*h, Hoja::Propiedad(_)) => self.abrir_propiedad(*h),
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
                    self.menu = Some(Menu::en(rf(r), opciones));
                }
            }
            Accion::Encima(a) => self.hacer_encima(*a, textos),
            Accion::Importar(a_la_abierta) => self.abrir_importar(a_la_abierta),
            Accion::Exportar => {
                self.encima = Some(Encima::Exportar { entera: false });
                self.encima_scroll = 0.0;
            }
            Accion::PegarFilas => self.pegar_filas(textos),
            Accion::Ia(rellenar) => self.abrir_ia(rellenar),
            Accion::Plantilla(a) => self.hacer_plantilla(a, textos),
            Accion::Desplegar(d) => {
                let opciones = self.opciones_de(&d, textos);
                if !opciones.is_empty()
                    && let Some(r) = r
                {
                    self.menu = Some(Menu::en(rf(r), opciones));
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
                let defecto = self.plantilla_por_defecto().map(|p| p.id);
                let f = self.crear_fila_con(defecto.as_deref(), valores);
                self.despues(textos);
                self.nombrar_en_la_tabla(f, textos);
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
            PedidoDeVista::CambiarTipo(prop) => {
                let h = Hoja::cambiar_tipo(&mut c.estado, &prop, textos);
                self.hacer(
                    Accion::AbrirHoja(Box::new(h)),
                    Punto { x: 0, y: 0 },
                    None,
                    &[],
                    textos,
                );
            }
            PedidoDeVista::PulsarBoton(f, p, si) => self.pulsar_boton(&f, &p, si, textos),
            PedidoDeVista::AbrirLugar(f, p) => self.abrir_lugar(&f, &p, textos),
            PedidoDeVista::UsarMiUbicacion(f, p, si) => {
                self.usar_mi_ubicacion(f, p, si, textos);
            }
            nuevo @ (PedidoDeVista::Abrir(_)
            | PedidoDeVista::Agarrar(..)
            | PedidoDeVista::MoverFila { .. }
            | PedidoDeVista::PonerValores(_)
            | PedidoDeVista::CambiarVista(_)
            | PedidoDeVista::Celda(..)
            | PedidoDeVista::EditarCelda(..)
            | PedidoDeVista::Pegar(..)
            | PedidoDeVista::DuplicarFila(_)
            | PedidoDeVista::BorrarFila(_)
            | PedidoDeVista::BorrarPropiedad(_)
            | PedidoDeVista::Adjuntar(..)
            | PedidoDeVista::AbrirArchivo(..)
            | PedidoDeVista::OpcionesDeArchivo(..)
            | PedidoDeVista::QuitarArchivo(..)) => self.pedido_nuevo(nuevo, textos),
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
                    self.menu = Some(Menu::en(
                        RectF {
                            x: l.x as f32,
                            y: l.y as f32,
                            ancho: 1.0,
                            alto: 1.0,
                        },
                        opciones,
                    ));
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

    fn abrir_coleccion(&mut self, id: &IdBase, textos: &Catalogo) {
        let repo: RepoCompartido = self.repo.clone();
        self.abrir_coleccion_con(id, repo, textos);
    }

    /// El documento abierto ahora (coleccion y fila), para volver a el.
    fn de_donde(&self) -> Option<(IdBase, IdFila)> {
        let c = self.coleccion.as_ref()?;
        Some((c.estado.id.clone(), c.documento.as_ref()?.fila.clone()))
    }

    /// Igual, sobre otro repositorio (el del modo plantilla, el de una
    /// vista prestada).
    fn abrir_coleccion_con(&mut self, id: &IdBase, repo: RepoCompartido, textos: &Catalogo) {
        self.abrir_coleccion_desde(id, repo, None, textos);
    }

    /// Igual, mirada desde la pagina de la fila `desde` (la `EstaFila` de
    /// sus filtros).
    fn abrir_coleccion_desde(
        &mut self,
        id: &IdBase,
        repo: RepoCompartido,
        desde: Option<IdFila>,
        textos: &Catalogo,
    ) {
        let formateador = pindesk_store::textos_formato::formateador_para(textos.idioma());
        // El mismo motor para las celdas y para los filtros y el orden.
        let formulas = std::sync::Arc::new(pindesk_bases::formulas::MotorDeFormulas::new(
            formateador.clone(),
            std::sync::Arc::new(
                pindesk_store::textos_formulas::TextosDeFormulasFluent::nuevo(textos.idioma()),
            ),
        ));
        let motor =
            MotorDeConsultasColumnar::new(formateador.clone()).con_formulas(formulas.clone());
        let mut estado = EstadoDeBase::new(id.clone(), repo, Box::new(ahora_local))
            .con_yo(self.yo.clone())
            .con_formateador(formateador)
            .con_motor(Box::new(motor))
            .con_esta_fila(desde)
            .con_hilos();
        estado.recargar();
        self.desfase.set(0.0);
        self.inbox.para = None;
        if !id.es_del_sistema() {
            self.recientes.retain(|r| r != id);
            self.recientes.insert(0, id.clone());
            self.recientes.truncate(RECIENTES);
        }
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
            plantilla: None,
            vuelta: None,
            prestada: false,
            filtro_de: None,
            por_nombrar: None,
            formulas,
        });
        self.menu = None;
        self.foco_campo = None;
    }

    /// **Una base de datos nueva** con su titulo y su primera vista con el
    /// nombre de serie, traducido (`ponerNombresDeSerie`), y abierta. Desde
    /// una plantilla propia (PT8) si la hay.
    fn crear_coleccion_desde(
        &mut self,
        chat: Option<String>,
        desde: Option<&pindesk_bases::servicios::PlantillaDeBase>,
        textos: &Catalogo,
    ) {
        let dentro = chat.map(|c| IdFila::new(format!("chat:{c}")));
        let nombre = desde.map_or_else(
            || textos.t("col-coleccion-nueva-nombre"),
            |p| p.nombre.clone(),
        );
        let id = self.repo.borrow_mut().crear_base(&nombre, dentro, desde);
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
        fotos: Option<&Fotos>,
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
            .map(|_| ())
            .or(self.encima.as_ref().map(|_| ()))
            .map(|_| hojas::caja_de_hoja(rf(zona), escala as f32 / 100.0, d.pie_lista as f32))
            .map(|c| match &self.encima {
                Some(Encima::Confirmar(_)) => mas_baja(c, 230.0 * escala as f32 / 100.0),
                _ => c,
            });
        self.caja_hoja.set(caja_hoja);
        let capa_raton = self.capa_en(self.raton, escala);
        {
            let mut m = self.mirado.borrow_mut();
            m.raton = self.raton;
            m.capa = capa_raton;
            m.escala = escala;
            m.lo_sigue = false;
            m.cajas.clear();
        }
        let pz = Pz {
            p,
            t: tema,
            e: escala as f32 / 100.0,
            tx: textos,
            zonas: &self.zonas,
            raton: self.raton,
            mirado: &self.mirado,
            capa: Cell::new(CAPA_PANTALLA),
            capa_raton,
            noche: es_noche(tema),
            ahora,
            fotos,
            pedidas: &self.fotos_pedidas,
            desfase: &self.desfase,
        };
        self.fotos_pedidas.borrow_mut().clear();
        let z = rf(zona);
        p.con_recorte(z, |p| {
            p.rellenar(z, tema.lista);
            let _grupo = p.abrir_grupo(|| {
                Dicha::nueva(Papel::Grupo, z)
                    .clave("mesa")
                    .nombre(textos.t("col-mesa"))
            });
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
                self.pintar_arbol(&pz, a);
                p.linea(
                    (a.x + a.ancho + 0.5, a.y),
                    (a.x + a.ancho + 0.5, a.y + a.alto),
                    1.0,
                    tema.separador,
                );
            }
            match &self.coleccion {
                _ if self.en_inbox() => self.pintar_inbox(&pz, resto),
                Some(c) => self.pintar_coleccion(&pz, resto, c),
                None if self.pantalla == Pantalla::MasVistas => self.pintar_mas_vistas(&pz, resto),
                None => self.pintar_portada(&pz, resto, fichas),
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
                pindesk_accesible::apunte::modal();
                let _hoja = p.abrir_grupo(|| {
                    Dicha::nueva(Papel::Dialogo, caja)
                        .clave("hoja-de-mesa")
                        .nombre("")
                        .foco(true)
                });
                let tope = hojas::pintar(self, &pz, caja, c, h);
                self.tope_hoja.set(tope);
            }
            if let (Some(en), Some(caja)) = (&self.encima, caja_hoja) {
                pz.capa.set(CAPA_HOJA);
                p.rellenar(
                    z,
                    con_alfa(Color::NEGRO, if es_noche(tema) { 0.55 } else { 0.32 }),
                );
                pz.zona(z, Accion::Nada);
                pindesk_accesible::apunte::modal();
                let _hoja = p.abrir_grupo(|| {
                    Dicha::nueva(Papel::Dialogo, caja)
                        .clave("encima-de-mesa")
                        .nombre("")
                        .foco(true)
                });
                let tope = self.pintar_encima(&pz, caja, en);
                self.tope_hoja.set(tope);
            }
            if let Some(m) = &self.menu {
                pz.capa.set(CAPA_MENU);
                pindesk_accesible::apunte::modal();
                let _menu = p.abrir_grupo(|| {
                    Dicha::nueva(Papel::Menu, z)
                        .clave("menu-de-mesa")
                        .nombre("")
                        .foco(true)
                });
                m.pintar(&pz, z);
            }
        });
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
        // Sobre una vista prestada, el aviso arriba.
        let r = if c.prestada && c.documento.is_none() {
            let alto = 28.0 * e;
            pz.p.rellenar(RectF { alto, ..r }, con_alfa(pz.t.enviar, 0.12));
            pz.p.texto_linea(
                &pz.tx.t("col-enl-aviso-prestada"),
                r.x + 16.0 * e,
                r.y + 7.0 * e,
                12.0 * e,
                r.ancho - 32.0 * e,
                pz.t.texto,
            );
            RectF {
                y: r.y + alto,
                alto: (r.alto - alto).max(0.0),
                ..r
            }
        } else {
            r
        };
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
            let r = match &c.plantilla {
                Some(id) => self.pintar_modo_plantilla(pz, r, c, id),
                None => r,
            };
            self.pintar_documento(pz, r, c, d);
            return;
        }
        let margen = 16.0 * e;
        let x = r.x + margen;
        let ancho = (r.ancho - 2.0 * margen).max(0.0);
        let mut y = r.y + 10.0 * e;
        // La cabecera: volver, el icono, el nombre y la descripcion.
        y = self.pintar_cabecera_de_base(pz, r, base).max(y);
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
        // La barra: Ordenar, Filtrar, Ver, deshacer y rehacer si se puede,
        // buscar, «⋮» y «+ Nueva ▾».
        self.pintar_barra_de_la_vista(
            pz,
            RectF {
                x,
                y,
                ancho,
                alto: ALTO_BARRA * e,
            },
            c,
            vista,
        );
        y += (ALTO_BARRA + 8.0) * e;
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
        if est.calculando() && res.total == 0 && !siempre {
            let t = pz.tx.t("mesa-b-calculando");
            pz.p.texto_ajustado(&t, x, y + 16.0 * e, 14.0 * e, ancho, pz.t.apagado);
            self.tope.set(0.0);
            return;
        }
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
        if est.calculando() && res.filas().is_empty() {
            let t = pz.tx.t("mesa-b-calculando");
            let w = pz.p.medir_texto(&t, 14.0 * e).0;
            let x = cuerpo.x + (cuerpo.ancho - w) / 2.0;
            let y = cuerpo.y + cuerpo.alto / 2.0;
            pz.p.texto_linea(&t, x, y, 14.0 * e, ancho, pz.t.apagado);
        }
    }

    fn pintar_barra_de_la_vista(&self, pz: &Pz, r: RectF, c: &Coleccion, vista: &Vista) {
        let e = pz.e;
        let est = &c.estado;
        let lado = r.alto;
        let ancho_de = |texto: &str| pz.p.medir_texto(texto, 13.0 * e).0 + 44.0 * e;
        // Por la derecha.
        let mut bx = r.x + r.ancho;
        let crea = !est.solo_lectura() && !est.id.es_del_sistema();
        if crea {
            // «▾»: con que plantilla; «+ Nueva», la de por defecto.
            bx -= 28.0 * e;
            let flecha = RectF {
                x: bx,
                ancho: 28.0 * e,
                ..r
            };
            pz.boton(
                flecha,
                None,
                "▾",
                Accion::Menu(self.menu_de_nueva_fila(pz.tx)),
                Estilo::Marcado,
            );
            let nueva = pz.tx.t("col-nueva");
            let w = ancho_de(&nueva);
            bx -= w + 2.0 * e;
            pz.boton(
                RectF {
                    x: bx,
                    ancho: w,
                    ..r
                },
                Some(&mi::ADD),
                &nueva,
                Accion::NuevaFila,
                Estilo::Primario,
            );
            bx -= 6.0 * e;
        }
        let mut iconos = vec![(
            &mi::MORE_VERT,
            Accion::Menu(self.menu_de_coleccion(pz.tx, est)),
        )];
        if est.puede_rehacer() {
            iconos.push((&mi::REDO, Accion::Rehacer));
        }
        if est.puede_deshacer() {
            iconos.push((&mi::UNDO, Accion::Deshacer));
        }
        for (icono, accion) in iconos {
            bx -= lado;
            pz.boton_icono(
                RectF {
                    x: bx,
                    ancho: lado,
                    ..r
                },
                icono,
                accion,
                true,
            );
            bx -= 2.0 * e;
        }
        // Por la izquierda.
        let primero = vista.ordenes.first().and_then(|o| {
            let p = est.base()?.propiedad(&o.ruta.prop)?;
            Some((p.nombre.clone(), o.asc))
        });
        let n_filtro = Filtro::condiciones(vista.filtro.as_ref());
        let filtrar = pz.tx.t("col-tabla-filtrar");
        let botones = [
            (
                texto_de_orden(&pz.tx.t("col-tabla-ordenar"), primero.as_ref()),
                Accion::Menu(self.menu_de_orden(pz.tx, vista, est.solo_lectura())),
                &mi::SORT,
                primero.is_some(),
            ),
            (
                if n_filtro > 0 {
                    format!("{filtrar} {n_filtro}")
                } else {
                    filtrar
                },
                Accion::Filtrar,
                &mi::FILTER_LIST,
                n_filtro > 0,
            ),
            (
                pz.tx.t("col-ver"),
                Accion::AbrirHoja(Box::new(Hoja::Ver(hojas::SubVer::Principal))),
                &mi::TUNE,
                vista.agrupar.is_some(),
            ),
        ];
        let mut x = r.x;
        for (i, (texto, accion, icono, puesto)) in botones.into_iter().enumerate() {
            // Sin sitio para el nombre, solo el icono.
            let entero = ancho_de(&texto).min(220.0 * e);
            let w = if x + entero + (2 - i) as f32 * 40.0 * e > bx - lado {
                lado + 6.0 * e
            } else {
                entero
            };
            let texto = if w < entero { String::new() } else { texto };
            pz.boton(
                RectF { x, ancho: w, ..r },
                Some(icono),
                &texto,
                accion,
                if puesto {
                    Estilo::Marcado
                } else {
                    Estilo::Normal
                },
            );
            x += w + 6.0 * e;
        }
        let buscar = RectF {
            x,
            ancho: (bx - x - 6.0 * e).max(0.0),
            ..r
        };
        if c.buscando {
            self.campo_buscar(
                pz,
                buscar,
                Campo::BuscarColeccion,
                "col-buscar",
                Accion::CerrarBusqueda,
            );
        } else if buscar.ancho >= lado {
            let lupa = RectF {
                x: buscar.x + buscar.ancho - lado,
                ancho: lado,
                ..r
            };
            pz.boton_icono(lupa, &mi::SEARCH, Accion::AbrirBusqueda, true);
        }
    }

    /// El menu de «Ordenar»: orden manual (en la tabla), quitar el orden y
    /// la hoja de siempre.
    fn menu_de_orden(&self, tx: &Catalogo, v: &Vista, solo_lectura: bool) -> Vec<OpcionDeMenu> {
        let mut l = Vec::new();
        if !solo_lectura {
            let mut sin = v.clone();
            sin.ordenes.clear();
            let quitar = Accion::Vista(PedidoDeVista::CambiarVista(Box::new(sin)));
            if v.tipo == TipoVista::Tabla {
                l.push(OpcionDeMenu {
                    texto: tx.t("col-tabla-orden-manual"),
                    marcada: v.ordenes.is_empty(),
                    accion: if v.ordenes.is_empty() {
                        Accion::Avisar("col-tabla-orden-manual-desc")
                    } else {
                        quitar.clone()
                    },
                });
            }
            if !v.ordenes.is_empty() {
                l.push(OpcionDeMenu {
                    texto: tx.t("col-tabla-quitar-orden"),
                    marcada: false,
                    accion: quitar,
                });
            }
        }
        l.push(OpcionDeMenu {
            texto: tx.t("col-tabla-mas-orden"),
            marcada: false,
            accion: Accion::AbrirHoja(Box::new(Hoja::Ver(hojas::SubVer::Ordenar))),
        });
        l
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
            pz.zona(b, Accion::DeshacerAviso);
        }
    }
}

/// La misma caja, centrada y de `alto` como mucho.
fn mas_baja(c: RectF, alto: f32) -> RectF {
    let alto = alto.min(c.alto);
    RectF {
        y: c.y + (c.alto - alto) / 2.0,
        alto,
        ..c
    }
}

/// El alto de la barra de la vista (escala 100).
const ALTO_BARRA: f32 = 34.0;

/// «Ordenar», o el orden puesto: «Fecha ↑».
fn texto_de_orden(ordenar: &str, primero: Option<&(String, bool)>) -> String {
    match primero {
        Some((nombre, asc)) => format!("{nombre} {}", if *asc { "↑" } else { "↓" }),
        None => ordenar.to_string(),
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

/// Lo que el ultimo pintado pregunto del raton: con esto se sabe, sin
/// pintar, si moverlo cambia algo (`Mesa::cambia_con_el_raton`).
#[derive(Default)]
struct Mirado {
    raton: Option<Punto>,
    capa: u8,
    escala: u32,
    lo_sigue: bool,
    cajas: Vec<RectF>,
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
    mirado: &'a RefCell<Mirado>,
    capa: Cell<u8>,
    capa_raton: u8,
    pub noche: bool,
    pub ahora: Instant,
    /// Las fotos ya subidas (las portadas de la galeria) y las que se
    /// piden para el fotograma siguiente.
    fotos: Option<&'a Fotos>,
    pedidas: &'a RefCell<Vec<std::path::PathBuf>>,
    desfase: &'a Cell<f32>,
}

impl<'a> Pz<'a, '_> {
    /// Una vista pide quedar desplazada en `y` (estando en `actual`).
    pub fn pedir_scroll(&self, actual: f32, y: f32) {
        self.desfase.set(self.desfase.get() + y - actual);
    }

    /// La foto de `ruta` si ya esta subida; si no, se pide para el
    /// fotograma siguiente.
    pub fn foto(&self, ruta: &std::path::Path) -> Option<(&'a pindesk_render::Mapa, u32, u32)> {
        let mut l = self.pedidas.borrow_mut();
        if l.len() < 96 && !l.iter().any(|r| r == ruta) {
            l.push(ruta.to_path_buf());
        }
        self.fotos?.get(ruta).map(|(m, w, h)| (m, *w, *h))
    }
}

/// Como se dice un boton que solo lleva un icono.
fn nombre_del_icono(icono: &Icono, tx: &Catalogo) -> Option<String> {
    let clave = [
        (&mi::ARROW_BACK, "cop-volver"),
        (&mi::CLOSE, "aviso-cerrar"),
        (&mi::SEARCH, "chat-buscar"),
        (&mi::DELETE, "chat-borrar"),
        (&mi::MORE_VERT, "v2menus-mas"),
        (&mi::ADD, "narrador-anadir"),
        (&mi::CHEVRON_LEFT, "editor-anterior"),
        (&mi::CHEVRON_RIGHT, "editor-siguiente"),
        (&mi::KEYBOARD_ARROW_UP, "tareas-sub-subir"),
        (&mi::KEYBOARD_ARROW_DOWN, "tareas-sub-bajar"),
        // El ojo dice como esta; el boton, lo que hara.
        (&mi::VISIBILITY, "croquis-ocultar"),
        (&mi::VISIBILITY_OFF, "narrador-mostrar"),
        (&mi::UNDO, "croquis-deshacer"),
        (&mi::REDO, "croquis-rehacer"),
        (&mi::CHECK_BOX, "col-elegir"),
        (&mi::TABLE_CHART, "col-vista-tabla"),
        (&mi::LIST, "col-vista-lista"),
        (&mi::GRID_VIEW, "col-vista-galeria"),
        (&mi::PALETTE, "col-color"),
    ]
    .into_iter()
    .find(|(i, _)| std::ptr::eq(i.trazos, icono.trazos))?
    .1;
    Some(tx.t(clave))
}

impl Pz<'_, '_> {
    /// Apunta una zona pulsable en la capa de ahora. Para un lector de
    /// pantalla es un boton que se llama como lo que lleva escrito encima.
    pub fn zona(&self, r: RectF, accion: Accion) {
        let se_dice = !matches!(
            accion,
            // El fondo, las cajas de escribir (se dicen ellas) y los bordes
            // que se arrastran.
            Accion::Nada | Accion::EnfocarCampo(_)
        ) && !matches!(&accion, Accion::Vista(PedidoDeVista::Agarrar(_, y)) if y.is_none());
        if se_dice {
            self.p.accesible(|| Dicha::nueva(Papel::Boton, r));
        }
        self.zona_callada(r, accion);
    }

    /// Como [`Self::zona`], con el nombre de lo que solo lleva un dibujo.
    pub fn zona_llamada(&self, r: RectF, clave: &str, accion: Accion) {
        self.p
            .accesible(|| Dicha::nueva(Papel::Boton, r).nombre(self.tx.t(clave)));
        self.zona_callada(r, accion);
    }

    /// La casilla de elegir `nombre`.
    pub fn casilla(&self, r: RectF, nombre: &str, marcada: bool, accion: Accion) {
        self.p.accesible(|| {
            Dicha::nueva(Papel::Casilla, r)
                .nombre(nombre)
                .marcado(marcada)
        });
        self.zona_callada(r, accion);
    }

    /// Como [`Self::zona`], sin decirla: la dice quien la pinta.
    pub fn zona_callada(&self, r: RectF, accion: Accion) {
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
        if self.capa.get() != self.capa_raton {
            return false;
        }
        self.mirado.borrow_mut().cajas.push(r);
        self.raton.is_some_and(|l| dentro(r, l))
    }

    /// **Donde esta el raton exactamente**, para lo que depende del punto y
    /// no de una caja: mientras se pregunte, cada movimiento repinta.
    pub fn punto_del_raton(&self) -> Option<Punto> {
        self.mirado.borrow_mut().lo_sigue = true;
        self.raton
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
        self.p.accesible(|| {
            Dicha::nueva(Papel::Boton, r)
                .nombre(nombre_del_icono(icono, self.tx).unwrap_or_default())
                .desactivado(!activo)
        });
        self.zona_callada(r, if activo { accion } else { Accion::Nada });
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

    pub(super) fn en(ancla: RectF, opciones: Vec<OpcionDeMenu>) -> Menu {
        Menu {
            ancla,
            opciones,
            primera: 0,
            pintado: Cell::new(None),
        }
    }

    /// La rueda sobre el menu: devuelve si se desplazo (o ya estaba al
    /// final); si cabe entero, no es suya.
    fn rueda(&mut self, delta: i32) -> bool {
        let Some((_, caben)) = self.pintado.get() else {
            return false;
        };
        let tope = self.opciones.len().saturating_sub(caben);
        if tope == 0 {
            return false;
        }
        self.primera = primera_tras_la_rueda(self.primera, tope, delta);
        true
    }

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
        let caja = self
            .pintado
            .get()
            .map_or_else(|| self.caja(escala as f32 / 100.0, None), |(r, _)| r);
        dentro(caja, l)
    }

    fn pintar(&self, pz: &Pz, limite: RectF) {
        let e = pz.e;
        let caja = self.caja(e, Some(limite));
        pz.p.rellenar_redondeado(caja, 10.0 * e, pz.t.lista);
        pz.p.trazar_redondeado(caja, 10.0 * e, 1.0, pz.t.separador);
        pz.zona(caja, Accion::Nada);
        let caben = ((caja.alto - 8.0 * e) / (Self::ALTO * e) + 0.01).floor() as usize;
        self.pintado.set(Some((caja, caben)));
        let mut y = caja.y + 4.0 * e;
        for o in self.opciones.iter().skip(self.primera) {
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
        // La raya de por donde va, si no cabe entero.
        let todas = self.opciones.len();
        if caben < todas {
            let hueco = caja.alto - 8.0 * e;
            pz.p.rellenar_redondeado(
                RectF {
                    x: caja.x + caja.ancho - 5.0 * e,
                    y: caja.y + 4.0 * e + hueco * self.primera as f32 / todas as f32,
                    ancho: 3.0 * e,
                    alto: hueco * caben as f32 / todas as f32,
                },
                1.5 * e,
                con_alfa(pz.t.apagado, 0.6),
            );
        }
    }
}

/// La primera opcion que se ve tras una muesca de la rueda (tres opciones).
fn primera_tras_la_rueda(primera: usize, tope: usize, delta: i32) -> usize {
    let paso = 3 * (delta.unsigned_abs() as usize).div_ceil(120);
    if delta > 0 {
        primera.saturating_sub(paso)
    } else {
        (primera + paso).min(tope)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Mover el raton solo pide repintar si entra o sale de algo por lo que
    /// el pintado pregunto, o si algo pintado lo sigue.
    #[test]
    fn mover_el_raton_por_lo_mismo_no_repinta() {
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut m = Mesa {
            abierta: true,
            ..Mesa::default()
        };
        m.pintada.set(Some(Rect {
            x: 0,
            y: 0,
            ancho: 500,
            alto: 500,
        }));
        let poner = |m: &Mesa, lo_sigue: bool| {
            *m.mirado.borrow_mut() = Mirado {
                raton: m.raton,
                capa: CAPA_PANTALLA,
                escala: 100,
                lo_sigue,
                cajas: vec![RectF {
                    x: 10.0,
                    y: 10.0,
                    ancho: 50.0,
                    alto: 50.0,
                }],
            };
        };
        let mover =
            |m: &mut Mesa, x: i32| m.evento(Entrada::Mover(Punto { x, y: 20 }), &[], &textos);
        poner(&m, false);
        assert_eq!(mover(&mut m, 200), Respuesta::Igual);
        assert_eq!(mover(&mut m, 30), Respuesta::Hecho, "entra en la caja");
        poner(&m, false);
        assert_eq!(mover(&mut m, 40), Respuesta::Igual);
        assert_eq!(mover(&mut m, 300), Respuesta::Hecho, "sale de la caja");
        poner(&m, true);
        assert_eq!(mover(&mut m, 301), Respuesta::Hecho, "algo lo sigue");
    }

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
        m.crear_coleccion_desde(None, None, &textos);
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
        // En la tabla queda escribiendose su nombre: Escape lo deja.
        assert_eq!(m.foco_campo, Some(Campo::Celda));
        m.tecla(VK_ESCAPE, false, false, &textos);
        m.tecla(VK_ESCAPE, false, false, &textos);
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
        m.crear_coleccion_desde(None, None, &textos);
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
    fn el_menu_largo_se_desplaza_de_tres_en_tres_sin_pasarse() {
        assert_eq!(primera_tras_la_rueda(0, 10, -120), 3);
        assert_eq!(primera_tras_la_rueda(9, 10, -120), 10);
        assert_eq!(primera_tras_la_rueda(2, 10, 120), 0);
        assert_eq!(primera_tras_la_rueda(8, 10, 240), 2);
    }

    #[test]
    fn el_boton_de_ordenar_dice_por_que_se_ordena() {
        assert_eq!(texto_de_orden("Ordenar", None), "Ordenar");
        assert_eq!(
            texto_de_orden("Ordenar", Some(&("Fecha".into(), true))),
            "Fecha ↑"
        );
        assert_eq!(
            texto_de_orden("Ordenar", Some(&("Fecha".into(), false))),
            "Fecha ↓"
        );
    }

    #[test]
    fn del_inbox_se_vuelve_a_la_portada_con_escape() {
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut m = mesa_con_una();
        m.hacer(Accion::IrAlInbox, Punto { x: 0, y: 0 }, None, &[], &textos);
        assert!(m.en_inbox());
        // Suprimir y Ctrl+V no hacen nada ahi.
        assert_eq!(m.tecla(VK_SUPR, false, false, &textos), Respuesta::Hecho);
        m.tecla(VK_ESCAPE, false, false, &textos);
        assert!(!m.en_inbox());
        assert_eq!(m.pantalla, Pantalla::Inicio);
    }

    #[test]
    fn deshacer_el_aviso_de_una_base_que_no_esta_abierta() {
        use pindesk_bases::interfaz::enlaces::AEnlazar;
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut m = mesa_con_una();
        m.crear_coleccion_desde(None, None, &textos);
        let id = m.coleccion.as_ref().unwrap().estado.id.clone();
        m.tecla(VK_ESCAPE, false, false, &textos);
        let l = [AEnlazar {
            nombre: "Contrato.pdf".into(),
            archivo: RefArchivo::mensaje("u1"),
        }];
        assert!(m.enlazar_en(&id, None, &l, &textos));
        assert_eq!(m.repo.borrow().filas(&id).tamano(), 1);
        m.hacer(
            Accion::DeshacerAviso,
            Punto { x: 0, y: 0 },
            None,
            &[],
            &textos,
        );
        assert_eq!(m.repo.borrow().filas(&id).tamano(), 0);
    }

    #[test]
    fn una_letra_sin_campo_no_es_de_mesa_ni_ctrl_coma() {
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut m = mesa_con_una();
        assert_eq!(m.tecla(0xBC, false, true, &textos), Respuesta::NoEsMio);
    }
}
