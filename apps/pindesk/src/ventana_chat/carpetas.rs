//! **La ventana de una carpeta de paginas** (26-oct-2026, el usuario:
//! «dentro del chat se puede crear una carpeta con nombre, como si fuera un
//! PDF; al abrirla se ven todas sus paginas en orden: Dia 1, Dia 2, Dia 3…»).
//!
//! Se abre al pulsar la tarjeta de la carpeta en el chat. Una por carpeta,
//! cada una en su hilo, como la de las figuras:
//!
//! - **Arriba**, el nombre y cuantas paginas lleva, y los dos botones:
//!   «Nueva pagina» (la plantilla de la ultima otra vez, vacia, con el
//!   titulo siguiente) y «Exportar PDF» (una pagina por cada una, con el
//!   dialogo de guardar de siempre).
//! - **Debajo, las paginas en orden**, cada una con su miniatura, su numero y
//!   su titulo. Se abren con un clic, se cambian de sitio arrastrandolas (o
//!   con sus flechas, o Ctrl+flechas), se renombran (menu o F2) y se quitan
//!   de la carpeta (aspa o Supr): el lienzo sigue en el chat.
//!
//! **La carpeta de una grabacion** (25-oct-2026) se ve igual, adaptada: la
//! nota y el video con su icono y lo que duran, las capturas con su foto y
//! su minuto en la esquina, en el orden de la grabacion (no se arrastran:
//! el orden es el del tiempo). Detras, **lo adjuntado a la clase**, con otro
//! color y la chapa «Adjunto · no es de la grabacion». Arriba, «Estudiar»
//! (la clase en su ventana), «Adjuntar a la clase» y «Exportar PDF» (las
//! capturas y el texto de la nota). Pulsar una pieza de la grabacion abre
//! la clase en su minuto.
//!
//! **El cuaderno como carpeta de un proyecto** (17-nov-2026, portado de
//! Android `CarpetaActivity`, y con arrastrar y soltar, que pidio el dueno:
//! «que se pueda jalar y soltar al cuaderno directamente cualquier documento,
//! de forma que los pueda ordenar tambien todo»):
//!
//! - **De todo dentro**: documentos, fotos, videos, audios, notas, enlaces y
//!   **subcuadernos**, cada uno con su icono o su miniatura y, debajo, su
//!   fecha (o lo que lleva un subcuaderno). Un subcuaderno se abre en su
//!   ventana; arriba, el camino («Obra › Planos ›»), que abre el de fuera.
//! - **«Añadir»**: lienzo nuevo (la «Nueva pagina» de antes), nota nueva,
//!   documento o archivo, o un cuaderno dentro de este. Lo creado queda
//!   dentro (en el hilo solo se ve la tarjeta).
//! - **Filtrar por tipo** (los chips con cuantas hay de cada uno) y **lista
//!   o cuadricula**. Filtrando no se reordena: el puesto que se ve no seria
//!   el del cuaderno. La caja de buscar se quito (21-nov-2026, el dueno: «no
//!   sirve para nada»).
//!
//! **Con el estilo Aurora** (21-nov-2026, el dueno: «la ventana de los
//! cuadernos se ve muy mal»): la cabecera con su sello, el nombre y el
//! camino; las piezas en tarjetas (o filas) con **el logo de su formato**
//! o, un lienzo, **su miniatura**; el «⋮» solo al pasar por encima; los
//! avisos abajo, como en el movil, y un vacio que dice que hacer. Pulsar
//! una pieza la abre **en su visor** (`pieza_de_cuaderno::apertura`): un
//! PDF en el lector, un plano en el suyo, un subcuaderno en su ventana.
//! - **Arrastrar y soltar**: una pieza entre dos la reordena (la raya dice
//!   donde caera y el fantasma sigue al cursor), sobre un subcuaderno la mete
//!   en el y sobre el camino de arriba la saca al de fuera. **Ficheros del
//!   Explorador** soltados encima entran en el chat y aqui, en su sitio (con
//!   OLE se ve donde caeran antes de soltar). Esc cancela.
//! - **Sin raton**: el «⋮» o el clic derecho (o la tecla de menu, Mayus+F10)
//!   dan «Abrir», «Cambiar nombre», «Subir», «Bajar», «Mover a…» (con
//!   Ctrl+M) y «Sacar del cuaderno»; Ctrl+flechas suben y bajan, Ctrl+N es
//!   un lienzo nuevo.
//!
//! **Sin lapices** (21-nov-2026, el dueno: «no quiero el lapiz dentro de las
//! burbujas; para editar el nombre, clic derecho, "Cambiar nombre", lo edito
//! ahi mismo y le doy Enter; el lapiz llena la interfaz de demasiados
//! elementos»): el nombre de una pieza y el del propio cuaderno (clic
//! derecho en el, arriba) se escriben en su sitio; Enter lo guarda y Esc lo
//! deja como estaba. Y la tarjeta del cuaderno en el chat ensena **el logo
//! del formato** de lo que lleva, no hojas blancas
//! ([`pintar_cara_en_la_tarjeta`]).
//!
//! El orden es el de la lista `paginas` del documento, sin campos nuevos
//! (`docs/manual-sincronizar-lo-nuevo.md` §5.2).
//!
//! La carpeta vive en el cuaderno (`pindesk_proyecto::carpeta_de_paginas`):
//! todo lo que se hace aqui se escribe alli en el momento, con el cerrojo
//! del cuaderno, y se avisa al chat para que relea. Lo que cambie por fuera
//! (un lienzo que se guardo, una pagina anadida desde el chat) se ve aqui
//! al mirar el disco cada dos segundos.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result};
use pindesk_geom::{Punto, Rect};
use pindesk_proyecto::carpeta_de_paginas::{self as carpetas, Carpeta};
use pindesk_proyecto::cuaderno::{self, Clase, Mensaje};
use pindesk_proyecto::pieza_de_cuaderno::{self as pieza, Cara};
use pindesk_render::icono::Icono;
use pindesk_render::{Color, Pintor, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_store::{Catalogo, Idioma, Ubicacion};

use super::{
    AURORA_DIA, AURORA_NOCHE, LienzoVisto, Ojeada, OpcionesLienzo, Tema, con_alfa, hex, mi,
    pintar_lienzo, rf,
};
use crate::overlay::Recursos;

/// El color de lo adjuntado a una clase (no es de lo grabado): un ambar
/// que se lee igual en claro y en oscuro.
const COLOR_ADJUNTO: Color = Color {
    r: 0.80,
    g: 0.45,
    b: 0.05,
    a: 1.0,
};

/// Lo que mide cada tarjeta de la rejilla (logicos): su cara arriba y, debajo,
/// el titulo y el detalle.
const CELDA_ANCHO: u32 = 208;
const CELDA_CARA: u32 = 158;
const CELDA_PIE: u32 = 58;
const HUECO: u32 = 16;
const MARGEN: u32 = 24;
/// La cabecera, la caja de la nota nueva y la fila de los chips del filtro.
const BARRA: u32 = 76;
const NOTA_ALTO: u32 = 60;
const CHIPS: u32 = 52;
/// Lo que mide una pieza en la lista.
const FILA_ALTO: u32 = 64;
/// Lo que hay que mover el raton con el boton pulsado para que sea
/// arrastrar y no un clic.
const ARRASTRE_MINIMO: i32 = 6;
/// Cada cuanto se mira si lo guardado cambio por fuera.
const MIRAR_CADA: std::time::Duration = std::time::Duration::from_secs(2);
const AVISO: std::time::Duration = std::time::Duration::from_millis(3000);

const VK_RETROCESO: u32 = 0x08;
const VK_ENTRAR: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_IZQUIERDA: u32 = 0x25;
const VK_ARRIBA: u32 = 0x26;
const VK_DERECHA: u32 = 0x27;
const VK_ABAJO: u32 = 0x28;
const VK_SUPR: u32 = 0x2E;
const VK_F2: u32 = 0x71;
const VK_F10: u32 = 0x79;
const VK_M: u32 = 0x4D;
const VK_N: u32 = 0x4E;
/// La tecla del menu contextual (al lado del Ctrl derecho).
const VK_MENU_CONTEXTUAL: u32 = 0x5D;

/// Las ventanas abiertas, por carpeta (`proyecto/id`): su HWND, o -1
/// mientras nace.
static ABIERTAS: Mutex<Vec<(String, isize)>> = Mutex::new(Vec::new());

/// Lo que hace falta para abrir una carpeta desde el chat.
#[derive(Clone)]
pub(crate) struct Abrir {
    pub idioma: Idioma,
    pub ubicacion: Ubicacion,
    pub proyecto: String,
    /// El `id` del mensaje de la carpeta.
    pub id: String,
    /// El codigo de este equipo, para sellar las paginas nuevas.
    pub identidad: String,
    pub lienzo: OpcionesLienzo,
}

/// **Abre la ventana de una carpeta**, o trae delante la que ya estaba.
pub(crate) fn abrir(que: Abrir) {
    let clave = format!("{}/{}", que.proyecto, que.id);
    {
        let Ok(mut v) = ABIERTAS.lock() else { return };
        match v.iter().find(|(k, _)| *k == clave).map(|(_, h)| *h) {
            Some(h) if h > 0 => {
                VentanaOverlay::restaurar_de_hwnd(windows::Win32::Foundation::HWND(h as *mut _));
                return;
            }
            Some(_) => return,
            None => v.push((clave.clone(), -1)),
        }
    }
    let soltar = {
        let clave = clave.clone();
        move || {
            if let Ok(mut v) = ABIERTAS.lock() {
                v.retain(|(k, _)| *k != clave);
            }
        }
    };
    let lanzado = std::thread::Builder::new().name("carpeta".into()).spawn({
        let soltar = soltar.clone();
        move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let textos = Catalogo::nuevo(que.idioma);
            let mut v = Vista::nueva(que, &textos);
            v.recargar();
            let hecho = crate::dispositivo_perdido::con_recursos("carpeta", |r| {
                bucle(r, &textos, &mut v, &clave)
            });
            if let Err(e) = hecho {
                tracing::warn!(?e, "no se pudo abrir la ventana de la carpeta");
            }
            soltar();
        }
    });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el hilo de la carpeta");
        soltar();
    }
}

// --- Lo de cada pagina ---------------------------------------------------------

/// Una pagina a la vista, ya leida.
struct PaginaVista {
    /// El mensaje que es la pagina.
    mensaje: Mensaje,
    /// Su titulo en la carpeta, o el nombre del mensaje si no lleva.
    titulo: String,
    dibujo: Option<LienzoVisto>,
    /// Lo que se ensena si no hay dibujo.
    icono: &'static Icono,
    /// En una grabacion: que se adjunto a la clase y no es de lo grabado.
    adjunto: bool,
    /// Lo que va en su esquina: el numero de la pagina o, en una grabacion,
    /// su minuto («⏱ 1:05») o lo que dura la nota.
    esquina: String,
    /// En una grabacion, la persona que la aporto (un colaborador; lo mio
    /// no) y, si su hora no se pudo comprobar, el aviso.
    autor: Option<String>,
    hora_sin_comprobar: Option<String>,
    /// De que grupo es, para el filtro (17-nov-2026).
    grupo: carpetas::Grupo,
    /// Como se ve: su miniatura, el logo de su formato o su icono.
    cara: Cara,
    /// Lo que dice debajo del titulo: lo que lleva un subcuaderno («3
    /// elementos») o, lo demas, su fecha.
    detalle: String,
}

/// La miniatura de una pagina: un lienzo con lo dibujado, una foto con lo
/// anotado encima, una pagina de PDF. Lo demas (una nota, un archivo), sin
/// miniatura: su icono.
fn dibujo_de(ubicacion: &Ubicacion, proyecto: &str, m: &Mensaje) -> Option<LienzoVisto> {
    if carpetas::es_carpeta(m) {
        return None;
    }
    match super::leer_vista(ubicacion, proyecto, m)? {
        Ojeada::Lienzo(l) => Some(l),
        Ojeada::Foto { doc, dibujo, .. } => {
            let ruta = super::ruta_del_mensaje(ubicacion.raiz(), proyecto, m)?;
            Some(LienzoVisto {
                ordenes: dibujo,
                grafitos: Vec::new(),
                caja: (0.0, 0.0, doc.0, doc.1),
                fondo: Some((ruta, (0.0, 0.0, doc.0, doc.1))),
                giro_del_fondo: 0.0,
                falta: None,
                papel: None,
            })
        }
        _ => None,
    }
}

pub(super) fn icono_de(m: &Mensaje) -> &'static Icono {
    // Un subcuaderno (17-nov-2026), con la carpeta; una grabacion metida
    // en un cuaderno, con el microfono.
    if carpetas::es_grabacion(m) {
        return &mi::MIC;
    }
    if carpetas::es_carpeta(m) {
        return &mi::FOLDER;
    }
    if cuaderno::es_video(m) {
        return &mi::VIDEOCAM;
    }
    match m.clase {
        Some(Clase::Dibujo) => &mi::DRAW,
        Some(Clase::Pagina) => &mi::MENU_BOOK,
        Some(Clase::Imagen) => &mi::IMAGE,
        Some(Clase::Voz) => &mi::MIC,
        Some(Clase::Nota) | None => &mi::EDIT_NOTE,
        _ => &mi::DESCRIPTION,
    }
}

/// El nombre de un grupo en el filtro («Documentos»).
pub(super) fn nombre_del_grupo(g: carpetas::Grupo, textos: &Catalogo) -> String {
    use carpetas::Grupo;
    textos.t(match g {
        Grupo::Lienzo => "carpeta-tipo-lienzos",
        Grupo::Documento => "carpeta-tipo-documentos",
        Grupo::Imagen => "carpeta-tipo-fotos",
        Grupo::Video => "carpeta-tipo-videos",
        Grupo::Audio => "carpeta-tipo-audio",
        Grupo::Nota => "carpeta-tipo-notas",
        Grupo::Cuaderno => "carpeta-tipo-cuadernos",
        Grupo::Otro => "carpeta-tipo-otros",
    })
}

/// «5 elementos».
pub(super) fn elementos(n: usize, textos: &Catalogo) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("n", n as i64);
    textos.t_args("carpeta-elementos", &args)
}

// --- El estado -------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zona {
    Barra,
    /// El nombre del cuaderno, en la cabecera: con el clic derecho,
    /// «Cambiar nombre».
    Nombre,
    Cerrar,
    /// «Añadir»: lienzo, nota, documento o un cuaderno dentro.
    Anadir,
    /// En el cuaderno vacio: «Documento o archivo…» directamente.
    ArchivoVacio,
    /// Lista (`true`) o cuadricula.
    Vista(bool),
    Compartir,
    Exportar,
    Estudiar,
    Adjuntar,
    /// Un cuaderno del camino («Obra ›»): abrirlo, o soltar ahi para sacar.
    Camino(usize),
    /// Un chip del filtro; `None` es «Todo».
    Filtro(Option<carpetas::Grupo>),
    /// Las piezas van por su sitio en `Vista::paginas`.
    Pagina(usize),
    /// El «⋮» de la pieza: su menu.
    Mas(usize),
    /// Una entrada del menu abierto, y el menu entero (se traga el clic).
    Entrada(usize),
    Menu,
}

/// Lo que va por otro hilo y vuelve: el PDF que se esta escribiendo.
type Resultado = Arc<Mutex<Option<String>>>;

/// **Donde caeria lo que se arrastra** (una pieza de aqui o ficheros del
/// Explorador), mirado una vez por fotograma.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Caida {
    /// Entre dos (en el orden de `Vista::paginas`; `n`, al final), con su
    /// raya.
    Hueco {
        hueco: usize,
        linea: Option<pindesk_ui::soltar_en_cuaderno::Linea>,
    },
    /// Dentro del subcuaderno de esa pieza.
    Dentro(usize),
    /// Fuera, al cuaderno de ese puesto del camino.
    Camino(usize),
}

/// Una pieza agarrada: cual, el gesto y por donde se cogio (para que el
/// fantasma no salte bajo el cursor).
#[derive(Debug, Clone, Copy)]
struct Agarrada {
    k: usize,
    gesto: pindesk_ui::soltar_en_cuaderno::Arrastre,
    agarre: Punto,
}

/// Lo que hace una entrada del menu.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Haz {
    Abrir(usize),
    /// «Comentar en el chat» (Android 0.236): el chat, con la pieza encima de
    /// la caja.
    Comentar(usize),
    Renombrar(usize),
    /// «Cambiar nombre» del propio cuaderno, escrito en la cabecera.
    RenombrarCuaderno,
    Subir(usize),
    Bajar(usize),
    MoverA(usize),
    Sacar(usize),
    /// Mover la pieza a ese cuaderno (su `id`).
    Hacia(usize, String),
    HaciaNuevo(usize),
    LienzoNuevo,
    NotaNueva,
    Archivo,
    CuadernoDentro,
    /// «Algo de este chat…» y «Un cuaderno que ya existe…»: su lista.
    MenuDelChat,
    MenuDeCuadernos,
    /// Traer a este cuaderno ese mensaje del chat (su `id`).
    Traer(String),
}

/// Una entrada de un menu: su icono (o el logo de su formato), lo que dice,
/// una segunda linea si hace falta y, encima, el titulo de su apartado.
struct Entrada {
    icono: &'static Icono,
    logo: Option<String>,
    texto: String,
    detalle: String,
    haz: Haz,
    apartado: Option<String>,
}

fn entrada(icono: &'static Icono, texto: String, haz: Haz) -> Entrada {
    Entrada {
        icono,
        logo: None,
        texto,
        detalle: String::new(),
        haz,
        apartado: None,
    }
}

impl Entrada {
    fn con_apartado(mut self, apartado: String) -> Entrada {
        self.apartado = Some(apartado);
        self
    }

    fn con_detalle(mut self, detalle: String) -> Entrada {
        self.detalle = detalle;
        self
    }
}

/// Un menu pequeno, pintado por la ventana: el de una pieza, el de «Mover
/// a…» y el de «Añadir» (con sus listas de lo que se puede traer).
struct Menu {
    en: Punto,
    titulo: Option<String>,
    entradas: Vec<Entrada>,
}

/// Cuantas cosas del chat (y cuantos cuadernos) ofrece «Añadir» de una vez:
/// las mas nuevas, para que el menu quepa en la ventana.
const TOPE_PARA_TRAER: usize = 9;

struct Vista {
    que: Abrir,
    raiz: PathBuf,
    dir: PathBuf,
    nombre: String,
    carpeta: Carpeta,
    /// Si es la carpeta de una grabacion (ver la cabecera).
    grabacion: bool,
    /// El chat entero, como se leyo (las paginas apuntan aqui).
    mensajes: Vec<Mensaje>,
    paginas: Vec<PaginaVista>,
    /// Las que se ven con el filtro, por su sitio en `paginas`.
    visibles: Vec<usize>,
    /// Si el mensaje de la carpeta ya no esta (se borro en el chat).
    perdida: bool,
    elegida: Option<usize>,
    /// La pagina cuyo titulo se esta escribiendo, y lo escrito.
    renombrando: Option<(usize, String)>,
    /// El nombre del cuaderno mientras se escribe en la cabecera
    /// (21-nov-2026, el dueno: «clic derecho, "Cambiar nombre", lo edito
    /// ahi mismo y le doy Enter»).
    nombrando: Option<String>,
    /// La pieza que se agarro (y si ya se arrastra).
    agarrada: Option<Agarrada>,
    /// Ficheros del Explorador pasando por encima, donde va el raton.
    de_fuera: Option<Punto>,
    /// Donde caeria lo que se arrastra ahora.
    caida: Option<Caida>,
    /// Los cuadernos de los que cuelga este, del de mas fuera al de al lado:
    /// `(id, nombre)`.
    camino: Vec<(String, String)>,
    filtro: Option<carpetas::Grupo>,
    en_lista: bool,
    /// La nota nueva que se esta escribiendo.
    nota: Option<String>,
    menu: Option<Menu>,
    scroll: i32,
    raton: Punto,
    aviso: Option<(String, std::time::Instant)>,
    exportando: Option<Resultado>,
    zonas: RefCell<Vec<(Rect, Zona)>>,
    /// Las cajas de las piezas a la vista, en el orden de `visibles`, y la
    /// zona de la rejilla: de ellas sale donde cae lo que se suelta.
    celdas: RefCell<Vec<Rect>>,
    rejilla: Cell<Rect>,
    /// El hueco entre dos piezas, en pixeles, para poner la raya en medio.
    separacion: Cell<u32>,
    alto_total: Cell<i32>,
    columnas: Cell<usize>,
    /// Lo que se miro del disco la ultima vez: si cambia, se relee.
    huella: Vec<Option<std::time::SystemTime>>,
    textos_pagina: String,
    /// Los textos, para el nombre de lo que no lleva titulo.
    catalogo: Catalogo,
}

const SIN_CAJA: Rect = Rect {
    x: 0,
    y: 0,
    ancho: 0,
    alto: 0,
};

/// Lista o cuadricula, de quien mira y mientras dure la aplicacion (como
/// la preferencia de este aparato en Android).
static EN_LISTA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl Vista {
    fn nueva(que: Abrir, textos: &Catalogo) -> Vista {
        let que_idioma = que.idioma;
        let raiz = que.ubicacion.raiz().to_path_buf();
        let dir = pindesk_proyecto::almacen::carpeta(&raiz, &que.proyecto);
        Vista {
            que,
            raiz,
            dir,
            nombre: String::new(),
            carpeta: Carpeta::default(),
            grabacion: false,
            mensajes: Vec::new(),
            paginas: Vec::new(),
            visibles: Vec::new(),
            perdida: false,
            elegida: None,
            renombrando: None,
            nombrando: None,
            agarrada: None,
            de_fuera: None,
            caida: None,
            camino: Vec::new(),
            filtro: None,
            en_lista: EN_LISTA.load(std::sync::atomic::Ordering::Relaxed),
            nota: None,
            menu: None,
            scroll: 0,
            raton: Punto { x: -1, y: -1 },
            aviso: None,
            exportando: None,
            zonas: RefCell::new(Vec::new()),
            celdas: RefCell::new(Vec::new()),
            rejilla: Cell::new(SIN_CAJA),
            separacion: Cell::new(HUECO),
            alto_total: Cell::new(0),
            columnas: Cell::new(1),
            huella: Vec::new(),
            textos_pagina: textos.t("carpeta-pagina"),
            catalogo: Catalogo::nuevo(que_idioma),
        }
    }

    /// Lo que se mira para saber si hay que releer: el cuaderno y el lienzo
    /// de cada pagina (un lienzo guardado cambia su miniatura, no el chat).
    fn huella_actual(&self) -> Vec<Option<std::time::SystemTime>> {
        let fecha = |r: &std::path::Path| std::fs::metadata(r).and_then(|m| m.modified()).ok();
        let mut v = vec![fecha(&self.dir.join("guardados.jsonl"))];
        for p in &self.paginas {
            if let Some(r) = p.mensaje.referencia.as_deref().filter(|r| !r.is_empty()) {
                v.push(fecha(&pindesk_proyecto::almacen::lienzo(
                    &self.raiz,
                    &self.que.proyecto,
                    r,
                )));
            }
        }
        v
    }

    /// Si se filtra: entonces no se reordena (el puesto que se ve no seria
    /// el del cuaderno), como en Android.
    fn filtrando(&self) -> bool {
        self.filtro.is_some()
    }

    /// Las que se ven con el filtro.
    fn rehacer_visibles(&mut self) {
        self.visibles = self
            .paginas
            .iter()
            .enumerate()
            .filter(|(_, p)| self.filtro.is_none_or(|g| p.grupo == g))
            .map(|(k, _)| k)
            .collect();
    }

    /// **Lee la carpeta y sus paginas del disco.** Lo que se borro en el
    /// chat se poda de la carpeta en el momento.
    fn recargar(&mut self) {
        let elegida = self
            .elegida
            .and_then(|i| self.paginas.get(i))
            .map(|p| p.mensaje.id.clone());
        let mut mensajes = match cuaderno::Cuaderno::leer_de(&self.dir) {
            Ok(c) => c.mensajes,
            Err(e) => {
                tracing::warn!(?e, "no se pudo leer el cuaderno de la carpeta");
                return;
            }
        };
        mensajes.sort_by_key(|m| m.cuando);
        let Some(m) = mensajes.iter().find(|m| m.id == self.que.id) else {
            self.perdida = true;
            self.paginas.clear();
            self.visibles.clear();
            self.mensajes = mensajes;
            self.huella = self.huella_actual();
            return;
        };
        self.perdida = false;
        self.nombre = super::nombre_de_la_fila(m, &self.catalogo);
        let Some(carpeta) = Carpeta::de_mensaje(m) else {
            tracing::warn!(id = %self.que.id, "carpeta que no se entiende; no se toca");
            self.paginas.clear();
            self.visibles.clear();
            self.mensajes = mensajes;
            return;
        };
        // Lo borrado se quita ya: asi las posiciones de aqui y las de la
        // carpeta guardada son las mismas.
        if carpeta.vivas(&mensajes).len() != carpeta.len() {
            match carpetas::cambiar_en_disco(&self.dir, &self.que.id, |_| false) {
                Ok(Some(c)) => self.carpeta = c,
                _ => self.carpeta = carpeta,
            }
        } else {
            self.carpeta = carpeta;
        }
        // De donde cuelga (un subcuaderno): «Obra › Planos ›».
        let mut camino = carpetas::ruta_de(&self.que.id, &mensajes);
        camino.pop();
        self.camino = camino
            .into_iter()
            .map(|i| {
                (
                    mensajes[i].id.clone(),
                    super::nombre_de_la_fila(&mensajes[i], &self.catalogo),
                )
            })
            .collect();
        let ubicacion = self.que.ubicacion.clone();
        self.grabacion = self.carpeta.es_grabacion();
        let grabacion = self.grabacion;
        let voz = mensajes
            .iter()
            .find(|m| grabacion && m.id == self.carpeta.voz)
            .cloned();
        let sin_comprobar = self.catalogo.t("clase-hora-sin-comprobar");
        // **Cuantos comentarios tiene cada pieza** en el chat (lo que le
        // contesta, Android 0.236): «💬 N» al lado de su detalle. Se deduce
        // de los mensajes, asi que es el mismo numero en todos los aparatos.
        let comentarios = pindesk_proyecto::referencia_de_cuaderno::comentarios(&mensajes);
        let mut vivas = self.carpeta.vivas(&mensajes);
        // En una grabacion, lo grabado delante y lo adjuntado detras.
        if grabacion {
            vivas.sort_by_key(|(_, p)| p.adjunto);
        }
        self.paginas = vivas
            .into_iter()
            .enumerate()
            .map(|(k, (i, p))| {
                let m = mensajes[i].clone();
                let titulo = if p.titulo.trim().is_empty() {
                    super::nombre_de_la_fila(&m, &self.catalogo)
                } else {
                    p.titulo.clone()
                };
                let esquina = match (grabacion, p.adjunto, &m.clase) {
                    (true, false, Some(Clase::Voz)) => {
                        super::grabar_clase::minuto(m.duracion_ms.max(0))
                    }
                    (true, false, _) if !cuaderno::es_video(&m) => {
                        format!("⏱ {}", super::grabar_clase::minuto(p.ms.unwrap_or(0)))
                    }
                    (true, _, _) => String::new(),
                    (false, _, _) => (k + 1).to_string(),
                };
                let autor = if grabacion {
                    m.aparato
                        .as_deref()
                        .and_then(crate::sincronizar::compartidos_ui::autor_aqui)
                } else {
                    None
                };
                let hora_sin_comprobar = voz
                    .as_ref()
                    .filter(|v| pindesk_proyecto::por_su_hora::sin_comprobar(v, &m.id))
                    .map(|_| sin_comprobar.clone());
                let detalle = match Carpeta::de_mensaje(&m) {
                    Some(c) if c.es_grabacion() => detalle_de_grabacion(&c, &self.catalogo),
                    Some(c) => elementos(c.vivas(&mensajes).len(), &self.catalogo),
                    None if m.cuando > 0 => super::fecha_corta(&self.catalogo, m.cuando),
                    None => String::new(),
                };
                let detalle = match (comentarios.get(&m.id).copied().unwrap_or(0), detalle) {
                    (0, d) => d,
                    (n, d) if d.is_empty() => format!("💬 {n}"),
                    (n, d) => format!("{d} · 💬 {n}"),
                };
                let dibujo = dibujo_de(&ubicacion, &self.que.proyecto, &m);
                PaginaVista {
                    cara: pieza::cara(&m, dibujo.is_some()),
                    dibujo,
                    icono: icono_de(&m),
                    grupo: carpetas::grupo_de(&m),
                    detalle,
                    titulo,
                    adjunto: grabacion && p.adjunto,
                    esquina,
                    autor,
                    hora_sin_comprobar,
                    mensaje: m,
                }
            })
            .collect();
        self.mensajes = mensajes;
        // Un filtro de un grupo que ya no esta se quita: si no, no se veria
        // nada y no habria chip para quitarlo.
        if let Some(g) = self.filtro
            && !self.paginas.iter().any(|p| p.grupo == g)
        {
            self.filtro = None;
        }
        self.rehacer_visibles();
        self.elegida = elegida
            .and_then(|id| self.paginas.iter().position(|p| p.mensaje.id == id))
            .or(if self.paginas.is_empty() {
                None
            } else {
                Some(0)
            });
        self.huella = self.huella_actual();
    }

    fn avisar(&mut self, texto: String) {
        self.aviso = Some((texto, std::time::Instant::now()));
    }

    /// **Cambia la carpeta en el disco** y relee. `cambio` recibe la carpeta
    /// ya podada (las mismas posiciones que se ven aqui).
    fn cambiar(&mut self, cambio: impl FnOnce(&mut Carpeta) -> bool) -> bool {
        let hecho = match carpetas::cambiar_en_disco(&self.dir, &self.que.id, cambio) {
            Ok(Some(_)) => true,
            Ok(None) => false,
            Err(e) => {
                tracing::warn!(?e, "no se pudo guardar la carpeta");
                false
            }
        };
        self.recargar();
        super::refrescar();
        hecho
    }

    fn id_de(&self, k: usize) -> Option<String> {
        self.paginas.get(k).map(|p| p.mensaje.id.clone())
    }

    /// Lleva la pagina `desde` al sitio de `hasta`.
    fn mover(&mut self, desde: usize, hasta: usize) {
        let (Some(a), Some(b)) = (self.id_de(desde), self.id_de(hasta)) else {
            return;
        };
        let movida = self.cambiar(|c| match (c.posicion(&a), c.posicion(&b)) {
            (Some(i), Some(j)) => c.mover(i, j),
            _ => false,
        });
        if movida {
            self.elegida = self.paginas.iter().position(|p| p.mensaje.id == a);
        }
    }

    /// **Saca la pieza `k` de este cuaderno**: el mensaje sigue en el chat y,
    /// si no esta en otro, vuelve a verse en el hilo.
    fn quitar(&mut self, k: usize, textos: &Catalogo) {
        if let Some(id) = self.id_de(k)
            && self.cambiar(|c| c.quitar(&id))
            && carpetas::donde_esta(&id, &self.mensajes).is_empty()
        {
            self.avisar(textos.t("carpeta-sacado"));
        }
    }

    fn renombrar(&mut self, k: usize, titulo: &str) {
        if let Some(id) = self.id_de(k) {
            let titulo = titulo.to_string();
            self.cambiar(|c| c.posicion(&id).is_some_and(|i| c.renombrar(i, &titulo)));
        }
    }

    /// Lo que dice el aviso de una pieza que entro (o no) en `destino`.
    fn avisar_movida(&mut self, r: &carpetas::Movida, destino: &str, textos: &Catalogo) {
        let nombre = self
            .mensajes
            .iter()
            .find(|m| m.id == destino)
            .map(|m| super::nombre_de_la_fila(m, &self.catalogo))
            .unwrap_or_default();
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("carpeta", nombre);
        let aviso = match r {
            carpetas::Movida::Puesta(_) => textos.t_args("carpeta-metido", &args),
            carpetas::Movida::YaEstaba => textos.t_args("carpeta-ya-estaba", &args),
            carpetas::Movida::NoPuede => textos.t("carpeta-no-puede"),
        };
        self.avisar(aviso);
    }

    /// **Mueve la pieza `k` de este cuaderno a `hacia`** (otro cuaderno del
    /// chat, uno de dentro o uno del camino), delante de `antes_de`.
    fn mover_a(&mut self, k: usize, hacia: &str, antes_de: Option<&str>, textos: &Catalogo) {
        let Some(m) = self.paginas.get(k).map(|p| p.mensaje.clone()) else {
            return;
        };
        let r = carpetas::mover_en_disco(
            &self.dir,
            &m.id,
            Some(&self.que.id),
            carpetas::Destino {
                carpeta: hacia,
                antes_de,
            },
            &nombre_de_hoja(&m, &self.catalogo),
            &self.textos_pagina,
        );
        match r {
            Ok(r) => self.avisar_movida(&r, hacia, textos),
            Err(e) => {
                tracing::warn!(?e, "no se pudo mover la pieza");
                self.avisar(textos.t("chat-no-se-pudo"));
            }
        }
        self.recargar();
        super::refrescar();
    }

    /// **Abre una pieza con lo que le toca** (21-nov-2026, el dueno: «al
    /// pulsar un documento dentro del cuaderno no se abre el documento, se
    /// abre el cuaderno dentro del chat»). Antes todo lo que no era un
    /// lienzo o una foto iba al chat, llevado a su mensaje; y como lo de
    /// dentro de un cuaderno no sale suelto en el hilo, el chat ensenaba la
    /// tarjeta del cuaderno. Ahora cada pieza va a su sitio
    /// (`pindesk_proyecto::pieza_de_cuaderno::apertura`), el mismo que al
    /// tocar su burbuja en el chat: un PDF al lector, un plano a su visor, un
    /// Excel a su hoja, un audio al reproductor, un subcuaderno a su ventana.
    fn abrir_pagina(&mut self, k: usize) {
        use pindesk_proyecto::pieza_de_cuaderno::{Apertura, apertura};
        let Some(m) = self.paginas.get(k).map(|p| p.mensaje.clone()) else {
            return;
        };
        let Some(j) = self.mensajes.iter().position(|x| x.id == m.id) else {
            return;
        };
        let (raiz, proyecto, opciones, idioma) = (
            self.raiz.clone(),
            self.que.proyecto.clone(),
            self.que.lienzo,
            self.que.idioma,
        );
        // Lo de una grabacion se estudia en su minuto, con el texto al lado.
        if self.grabacion
            && !self.paginas[k].adjunto
            && let Some((id, ms)) = super::estudiar_clase::de_una_clase(&m)
        {
            super::estudiar_clase::abrir(idioma, self.que.ubicacion.clone(), proyecto, id, ms);
            return;
        }
        let como = apertura(&m);
        tracing::info!(clase = ?m.clase, ?como, "cuaderno: se abre una pieza");
        match como {
            Apertura::Subcuaderno => abrir(Abrir {
                id: m.id.clone(),
                ..self.que.clone()
            }),
            Apertura::Clase => {
                if let Some((id, ms)) = clase_de_la_grabacion(&m) {
                    super::estudiar_clase::abrir(
                        idioma,
                        self.que.ubicacion.clone(),
                        proyecto,
                        id,
                        ms,
                    );
                } else {
                    // Sin su nota todavia: lo que lleva, en su ventana.
                    abrir(Abrir {
                        id: m.id.clone(),
                        ..self.que.clone()
                    });
                }
            }
            Apertura::Tareas => crate::tareas::abrir_en(
                idioma,
                self.que.ubicacion.clone(),
                &self.que.identidad,
                format!("{proyecto}/{}", m.id),
            ),
            Apertura::OtroChat(otro) => {
                super::ir_a(idioma, self.que.ubicacion.clone(), opciones, otro, None)
            }
            Apertura::Lienzo => {
                let mensajes = self.mensajes.clone();
                super::lienzo_aparte(super::clave_de_hoja(&proyecto, &mensajes, j), move || {
                    super::abrir_hojas(&raiz, &proyecto, &mensajes, j, opciones);
                });
            }
            Apertura::Foto => {
                let mut mensajes = self.mensajes.clone();
                crate::foto_anotada::asegurar_lienzo(&raiz, &proyecto, &mut mensajes, j);
                let plana = super::ruta_del_mensaje(&raiz, &proyecto, &m);
                super::lienzo_aparte(super::clave_de_hoja(&proyecto, &mensajes, j), move || {
                    if !crate::foto_anotada::abrir_si_tiene_lienzo(
                        &raiz, &proyecto, &mensajes, j, opciones,
                    ) && let Some(ruta) = plana
                    {
                        super::abrir_foto_en_lienzo(&ruta, opciones);
                    }
                });
            }
            Apertura::Nota => crate::notas_md::abrir(
                idioma,
                self.que.ubicacion.clone(),
                crate::notas_md::Destino::Mensaje {
                    proyecto,
                    codigo: m.codigo_unico(),
                },
            ),
            Apertura::Visor => {
                let ubicacion = self.que.ubicacion.clone();
                // Lo mismo que el chat (`tocar_la_burbuja`): el croquis 3D a
                // su visor, la hoja de calculo a su pin y lo demas a
                // `abrir_el_mensaje` (lector, planos, Office, ZIP, audio...).
                if crate::croquis3d::abrir_desde_chat(idioma, &raiz, &proyecto, &m)
                    || crate::hoja_pin::abrir_desde_chat(
                        idioma,
                        &ubicacion,
                        &proyecto,
                        &self.mensajes,
                        j,
                    )
                {
                    return;
                }
                if !self.fichero_aqui(&m) {
                    self.avisar(self.catalogo.t("carpeta-aun-no-llego"));
                    return;
                }
                super::abrir_el_mensaje(&ubicacion, &proyecto, &m, idioma);
            }
            Apertura::EnElChat => super::ir_a(
                idioma,
                self.que.ubicacion.clone(),
                opciones,
                proyecto,
                Some(m.codigo_unico()),
            ),
        }
    }

    /// Si el fichero de la pieza esta en este equipo (lo del movil puede no
    /// haber llegado todavia: entonces se dice, en vez de no hacer nada).
    fn fichero_aqui(&self, m: &Mensaje) -> bool {
        m.ruta
            .as_deref()
            .filter(|r| !r.is_empty())
            .and_then(|r| pindesk_proyecto::vista::ruta_real(&self.raiz, &self.que.proyecto, r))
            .is_some_and(|r| r.is_file())
    }

    /// **«Comentar en el chat»** (18-nov-2026, Android 0.236): el chat de
    /// este cuaderno, con la pieza encima de la caja. Lo que se mande le
    /// contesta (`respondeA`, sin formato nuevo) y sale con su tarjeta, en
    /// todos los aparatos (`pindesk_proyecto::referencia_de_cuaderno`).
    fn comentar(&mut self, k: usize) {
        let Some(id) = self.paginas.get(k).map(|p| p.mensaje.id.clone()) else {
            return;
        };
        super::comentar_en_el_chat(
            self.que.idioma,
            self.que.ubicacion.clone(),
            self.que.lienzo,
            self.que.proyecto.clone(),
            id,
        );
    }

    /// **«Lienzo nuevo»** (la «Nueva pagina» de siempre): un lienzo nuevo en
    /// el chat con la plantilla de la ultima pagina, vacia, y el titulo
    /// siguiente; sin plantilla, en blanco. Se abre enseguida, que es lo que
    /// se quiere: llenarla.
    fn nueva_pagina(&mut self, textos: &Catalogo) {
        let hecha = pagina_siguiente(
            &self.raiz,
            &self.que.proyecto,
            &self.que.identidad,
            &self.que.id,
            &self.textos_pagina,
        );
        let id = match hecha {
            Ok(n) => n.mensaje.id,
            Err(e) => {
                tracing::warn!(?e, "no se pudo crear la pagina nueva");
                self.avisar(textos.t("chat-no-se-pudo"));
                return;
            }
        };
        self.recargar();
        super::refrescar();
        if let Some(k) = self.paginas.iter().position(|p| p.mensaje.id == id) {
            self.elegida = Some(k);
            // A la vista: la nueva es la ultima.
            self.scroll = self.alto_total.get().max(0) + 10_000;
            self.abrir_pagina(k);
        }
    }

    /// **«Nota nueva»**: una nota en el chat, dentro de este cuaderno (no
    /// sale suelta en el hilo).
    fn guardar_nota(&mut self, texto: &str, textos: &Catalogo) {
        let texto: String = texto.trim().chars().take(100_000).collect();
        if texto.is_empty() {
            return;
        }
        let hecho = (|| -> std::io::Result<String> {
            let numero = super::siguiente_numero_en(&self.raiz, &self.que.proyecto)?;
            let m = Mensaje::nota(
                &texto,
                &cuaderno::Sello {
                    cuando: pindesk_shell::entorno::ahora_utc_ms(),
                    numero,
                    aparato: self.que.identidad.clone(),
                    proyecto: self.que.proyecto.clone(),
                },
            );
            cuaderno::anadir(&self.dir, &m)?;
            let _ = super::subir_en_la_lista(&self.raiz, &self.que.proyecto, m.cuando, &texto);
            carpetas::cambiar_en_disco(&self.dir, &self.que.id, |c| c.anadir(&m.id, ""))?;
            Ok(m.id)
        })();
        match hecho {
            Ok(id) => {
                self.recargar();
                super::refrescar();
                self.elegida = self.paginas.iter().position(|p| p.mensaje.id == id);
            }
            Err(e) => {
                tracing::warn!(?e, "no se pudo guardar la nota del cuaderno");
                self.avisar(textos.t("carpeta-no-entro"));
            }
        }
    }

    /// **«Cuaderno dentro de este»**: un subcuaderno nuevo, que se abre.
    fn cuaderno_dentro(&mut self, textos: &Catalogo) {
        if self.grabacion {
            return;
        }
        let nombre = nombre_libre(&textos.t("carpeta-nombre-de-serie"), &self.mensajes);
        let hecho = crear_en_disco(
            &self.raiz,
            &self.que.proyecto,
            &self.que.identidad,
            &nombre,
            &self.mensajes,
        )
        .and_then(|id| {
            carpetas::cambiar_en_disco(&self.dir, &self.que.id, |c| c.anadir(&id, ""))?;
            Ok(id)
        });
        match hecho {
            Ok(id) => {
                self.recargar();
                super::refrescar();
                abrir(Abrir {
                    id,
                    ..self.que.clone()
                });
            }
            Err(e) => {
                tracing::warn!(?e, "no se pudo crear el subcuaderno");
                self.avisar(textos.t("carpeta-no-entro"));
            }
        }
    }

    /// **Lo que entra de fuera** (los elegidos con «Documento o archivo…» o
    /// lo soltado desde el Explorador): al chat, como si se soltara en el, y
    /// dentro del cuaderno donde cae (`caida`; sin ella, al final de este).
    /// En una grabacion, como adjunto a la clase.
    fn meter_ficheros(&mut self, rutas: &[PathBuf], caida: Option<Caida>, textos: &Catalogo) {
        if rutas.is_empty() || self.perdida {
            return;
        }
        if self.grabacion {
            let mut puestos = Vec::new();
            for ruta in rutas {
                match adjuntar_a_la_clase(
                    &self.raiz,
                    &self.que.proyecto,
                    &self.que.identidad,
                    &self.que.id,
                    ruta,
                ) {
                    Ok(nombre) => puestos.push(nombre),
                    Err(e) => {
                        tracing::warn!(?e, ruta = %ruta.display(), "no se pudo adjuntar a la clase")
                    }
                }
            }
            self.recargar();
            super::refrescar();
            if puestos.is_empty() {
                self.avisar(textos.t("chat-no-se-pudo"));
            } else {
                let mut args = fluent_bundle::FluentArgs::new();
                args.set("nombre", puestos.join(", "));
                self.avisar(textos.t_args("carpeta-adjuntado", &args));
            }
            return;
        }
        // Adonde: este, uno de dentro o uno del camino.
        let (hacia, antes_de) = match caida {
            Some(Caida::Dentro(k)) => (self.id_de(k), None),
            Some(Caida::Camino(i)) => (
                self.camino.get(i).map(|(id, _)| id.clone()),
                Some(self.que.id.clone()),
            ),
            Some(Caida::Hueco { hueco, .. }) => (Some(self.que.id.clone()), self.id_de(hueco)),
            None => (Some(self.que.id.clone()), None),
        };
        let Some(hacia) = hacia else {
            return;
        };
        let mut entraron = 0;
        for ruta in rutas {
            match meter_archivo(
                &self.raiz,
                &self.que.proyecto,
                &self.que.identidad,
                ruta,
                carpetas::Destino {
                    carpeta: &hacia,
                    antes_de: antes_de.as_deref(),
                },
                &self.catalogo,
            ) {
                Ok(_) => entraron += 1,
                Err(e) => tracing::warn!(?e, ruta = %ruta.display(), "no entro en el cuaderno"),
            }
        }
        self.recargar();
        super::refrescar();
        if entraron == 0 {
            self.avisar(textos.t("carpeta-no-entro"));
        } else {
            self.avisar_movida(&carpetas::Movida::Puesta(String::new()), &hacia, textos);
        }
    }

    /// **Suelta la pieza `k`** donde dice `caida`: entre dos (reordenar), en
    /// un subcuaderno o fuera, en uno del camino.
    fn soltar_pieza(&mut self, k: usize, caida: Caida, textos: &Catalogo) {
        let Some(id) = self.id_de(k) else {
            return;
        };
        match caida {
            Caida::Hueco { hueco, .. } => {
                let antes_de = self.id_de(hueco);
                if self.cambiar(|c| c.colocar(&id, antes_de.as_deref())) {
                    self.elegida = self.paginas.iter().position(|p| p.mensaje.id == id);
                }
            }
            Caida::Dentro(j) => {
                if let Some(sub) = self.id_de(j).filter(|s| *s != id) {
                    self.mover_a(k, &sub, None, textos);
                }
            }
            Caida::Camino(i) => {
                if let Some((padre, _)) = self.camino.get(i).cloned() {
                    let aqui = self.que.id.clone();
                    self.mover_a(k, &padre, Some(&aqui), textos);
                }
            }
        }
    }

    /// **Donde caeria** lo que se arrastra en `l`: la pieza `k` de aqui, o
    /// (con `None`) ficheros de fuera.
    fn caida_en(&self, l: Punto, k: Option<usize>) -> Option<Caida> {
        if self.perdida {
            return None;
        }
        // En el camino: sacarlo a ese cuaderno.
        if let Some(i) = self.zonas.borrow().iter().find_map(|(r, z)| match z {
            Zona::Camino(i) if r.contiene(l) => Some(*i),
            _ => None,
        }) {
            return Some(Caida::Camino(i));
        }
        let rejilla = self.rejilla.get();
        if !rejilla.contiene(l) {
            return None;
        }
        if self.grabacion {
            // A una grabacion solo entra de fuera, como adjunto, y al final.
            return k.is_none().then_some(Caida::Hueco {
                hueco: self.paginas.len(),
                linea: None,
            });
        }
        let cogida = k.and_then(|k| self.paginas.get(k)).map(|p| &p.mensaje);
        let acoge = |v: usize| {
            self.visibles
                .get(v)
                .and_then(|&j| self.paginas.get(j))
                .is_some_and(|p| {
                    carpetas::es_carpeta(&p.mensaje)
                        && match cogida {
                            Some(m) => carpetas::puede_ir_en(m, &p.mensaje, &self.mensajes),
                            None => !carpetas::es_grabacion(&p.mensaje),
                        }
                })
        };
        let celdas = self.celdas.borrow();
        let s = pindesk_ui::soltar_en_cuaderno::donde_soltar(
            &celdas,
            acoge,
            l,
            self.en_lista,
            self.separacion.get(),
            !self.filtrando(),
        )?;
        Some(match s {
            pindesk_ui::soltar_en_cuaderno::Soltar::Dentro(v) => Caida::Dentro(self.visibles[v]),
            // Sin filtrar, `visibles` es todo: el hueco es el de `paginas`.
            pindesk_ui::soltar_en_cuaderno::Soltar::Hueco { hueco, linea } => {
                Caida::Hueco { hueco, linea }
            }
        })
    }

    /// Lo que se arrastra ahora (de aqui o de fuera), y si ya cuenta.
    fn arrastrando(&self) -> bool {
        self.agarrada.is_some_and(|a| a.gesto.activo) || self.de_fuera.is_some()
    }

    /// Mira donde caeria lo que se arrastra (una vez por fotograma, con la
    /// ultima posicion). Devuelve si cambio.
    fn mirar_caida(&mut self) -> bool {
        let nueva = if let Some(a) = self.agarrada.filter(|a| a.gesto.activo) {
            self.caida_en(a.gesto.ahora, Some(a.k))
        } else if let Some(p) = self.de_fuera {
            self.caida_en(p, None)
        } else {
            None
        };
        let cambio = nueva != self.caida;
        self.caida = nueva;
        cambio
    }

    /// **«Estudiar»**: la clase de esta grabacion en su ventana.
    fn estudiar(&self) {
        if self.carpeta.voz.is_empty() {
            return;
        }
        super::estudiar_clase::abrir(
            self.que.idioma,
            self.que.ubicacion.clone(),
            self.que.proyecto.clone(),
            self.carpeta.voz.clone(),
            0,
        );
    }

    /// **«Compartir»**: la hoja de compartir de toda la aplicacion con el
    /// cuaderno entero (PDF, pagina web, imagenes, Word, Markdown, Texto, el
    /// original y el `.pindesk`), o la grabacion entera si es la de una clase.
    fn compartir(&self) {
        let Some(m) = self.mensajes.iter().find(|m| m.id == self.que.id).cloned() else {
            return;
        };
        crate::compartir::ventana::abrir(
            self.que.idioma,
            self.que.ubicacion.clone(),
            crate::compartir::Cosa::Mensajes {
                raiz: self.raiz.clone(),
                proyecto: self.que.proyecto.clone(),
                titulo: self.nombre.clone(),
                mensajes: vec![m],
            },
        );
    }

    /// **«Exportar PDF»**: pregunta donde con el dialogo de guardar y lo
    /// escribe en otro hilo (un cuaderno de treinta paginas tarda). Lo que
    /// no se sabe pintar (un Word, un audio, un subcuaderno) se salta.
    fn exportar(&mut self, ventana: &VentanaOverlay, textos: &Catalogo) {
        if self.exportando.is_some() {
            return;
        }
        let paginas: Vec<(Mensaje, String)> = self
            .paginas
            .iter()
            .filter(|p| !carpetas::es_carpeta(&p.mensaje))
            .map(|p| (p.mensaje.clone(), p.titulo.clone()))
            .collect();
        if paginas.is_empty() {
            self.avisar(textos.t("carpeta-no-se-exporto"));
            return;
        }
        let nombre = crate::compartir::carpeta::nombre_de_fichero(&self.nombre);
        let Some(destino) =
            pindesk_shell::guardar::pedir_ruta_para(ventana.handle(), &nombre, "PDF", "pdf")
        else {
            return;
        };
        self.avisar(textos.t("carpeta-exportando"));
        let resultado: Resultado = Arc::new(Mutex::new(None));
        self.exportando = Some(resultado.clone());
        let (raiz, proyecto, titulo, idioma) = (
            self.raiz.clone(),
            self.que.proyecto.clone(),
            self.nombre.clone(),
            self.que.idioma,
        );
        let hwnd = ventana.handle().0 as isize;
        let lanzado = std::thread::Builder::new()
            .name("carpeta-pdf".into())
            .spawn(move || {
                let _com = pindesk_shell::ComDelHilo::iniciar();
                let t = Catalogo::nuevo(idioma);
                let hecho = crate::compartir::carpeta::pdf(&raiz, &proyecto, &titulo, &paginas, &t)
                    .and_then(|bytes| {
                        // Puede ser un PDF abierto en el lector: nunca encima.
                        pindesk_pdf::rapido::escribir_encima(&destino, &bytes)
                            .with_context(|| format!("no se pudo escribir {}", destino.display()))
                    });
                let aviso = match hecho {
                    Ok(()) => {
                        tracing::info!(ruta = %destino.display(), "carpeta exportada a PDF");
                        let mut args = fluent_bundle::FluentArgs::new();
                        args.set(
                            "nombre",
                            destino
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default(),
                        );
                        t.t_args("carpeta-exportado", &args)
                    }
                    Err(e) => {
                        tracing::warn!(?e, "no se pudo exportar la carpeta");
                        t.t("carpeta-no-se-exporto")
                    }
                };
                if let Ok(mut r) = resultado.lock() {
                    *r = Some(aviso);
                }
                pindesk_shell::overlay::despertar(hwnd);
            });
        if let Err(e) = lanzado {
            tracing::warn!(?e, "no se pudo lanzar el hilo del PDF");
            self.exportando = None;
        }
    }

    /// Lo que volvio del hilo del PDF, si ya volvio.
    fn recoger_exportado(&mut self) -> bool {
        let Some(r) = &self.exportando else {
            return false;
        };
        let listo = r.lock().ok().and_then(|mut g| g.take());
        match listo {
            Some(aviso) => {
                self.exportando = None;
                self.avisar(aviso);
                true
            }
            None => false,
        }
    }

    fn zona_en(&self, l: Punto) -> Option<Zona> {
        self.zonas
            .borrow()
            .iter()
            .rev()
            .find(|(r, _)| r.contiene(l))
            .map(|(_, z)| *z)
    }

    /// Justo debajo del boton `zona` que hay en `l`: donde se abre su menu.
    fn debajo_de(&self, l: Punto, zona: Zona) -> Option<Punto> {
        self.zonas
            .borrow()
            .iter()
            .rev()
            .find(|(r, z)| *z == zona && r.contiene(l))
            .map(|(r, _)| Punto {
                x: r.x,
                y: r.abajo() + 6,
            })
    }

    fn empezar_a_renombrar(&mut self, k: usize) {
        if let Some(p) = self.paginas.get(k) {
            self.renombrando = Some((k, p.titulo.clone()));
            self.elegida = Some(k);
        }
    }

    fn empezar_a_nombrar(&mut self) {
        if !self.perdida {
            self.renombrando = None;
            self.nota = None;
            self.nombrando = Some(self.nombre.clone());
        }
    }

    /// Enter (o un clic fuera) guarda el nombre escrito; Esc lo deja.
    fn terminar_de_nombrar(&mut self, guardar: bool) {
        let Some(escrito) = self.nombrando.take() else {
            return;
        };
        if guardar && cambiar_nombre(&self.dir, &self.que.id, &self.nombre, &escrito) {
            self.recargar();
        }
    }

    fn terminar_de_renombrar(&mut self, guardar: bool) {
        if let Some((k, escrito)) = self.renombrando.take()
            && guardar
            && !escrito.trim().is_empty()
        {
            self.renombrar(k, &escrito);
        }
    }

    /// Mueve lo elegido con las flechas, por lo que se ve.
    fn mover_eleccion(&mut self, paso: i32) {
        if self.visibles.is_empty() {
            return;
        }
        let actual = self
            .elegida
            .and_then(|k| self.visibles.iter().position(|&v| v == k))
            .unwrap_or(0) as i32;
        let nueva = (actual + paso).clamp(0, self.visibles.len() as i32 - 1);
        self.elegida = Some(self.visibles[nueva as usize]);
    }

    // --- Los menus -----------------------------------------------------------

    /// **El menu de una pieza**: abrir, cambiar el titulo, subir, bajar,
    /// mover a otro cuaderno y sacarla de este (como el de Android, con
    /// «Subir» y «Bajar» para quien no arrastra).
    fn menu_de_pieza(&self, k: usize, en: Punto, textos: &Catalogo) -> Menu {
        let mut entradas = vec![
            entrada(
                &mi::OPEN_IN_NEW,
                textos.t("carpeta-abrir-pieza"),
                Haz::Abrir(k),
            ),
            entrada(&mi::FORUM, textos.t("carpeta-comentar"), Haz::Comentar(k)),
            // «Cambiar nombre» (21-nov-2026, el dueno), escrito en su sitio.
            entrada(
                &mi::EDIT,
                textos.t("carpeta-cambiar-nombre"),
                Haz::Renombrar(k),
            ),
        ];
        if !self.grabacion {
            if k > 0 {
                entradas.push(entrada(
                    &mi::KEYBOARD_ARROW_UP,
                    textos.t("carpeta-subir"),
                    Haz::Subir(k),
                ));
            }
            if k + 1 < self.paginas.len() {
                entradas.push(entrada(
                    &mi::KEYBOARD_ARROW_DOWN,
                    textos.t("carpeta-bajar"),
                    Haz::Bajar(k),
                ));
            }
            entradas.push(entrada(
                &mi::FOLDER,
                textos.t("carpeta-mover-a"),
                Haz::MoverA(k),
            ));
        }
        entradas.push(entrada(
            &mi::CLOSE,
            textos.t("carpeta-sacar"),
            Haz::Sacar(k),
        ));
        Menu {
            en,
            titulo: self.paginas.get(k).map(|p| p.titulo.clone()),
            entradas,
        }
    }

    /// **El menu del propio cuaderno** (clic derecho en su nombre, arriba):
    /// «Cambiar nombre», que se escribe ahi mismo.
    fn menu_del_cuaderno(&self, en: Punto, textos: &Catalogo) -> Menu {
        Menu {
            en,
            titulo: Some(self.nombre.clone()),
            entradas: vec![entrada(
                &mi::EDIT,
                textos.t("carpeta-cambiar-nombre"),
                Haz::RenombrarCuaderno,
            )],
        }
    }

    /// **«Mover a…»**: los cuadernos del chat donde puede ir la pieza, con
    /// su camino («Obra › Planos»), y «＋ Cuaderno nuevo».
    fn menu_de_mover(&self, k: usize, en: Punto, textos: &Catalogo) -> Option<Menu> {
        let m = &self.paginas.get(k)?.mensaje;
        let mut entradas: Vec<Entrada> = carpetas::carpetas_de(&self.mensajes)
            .into_iter()
            .filter(|&i| {
                let c = &self.mensajes[i];
                c.id != self.que.id && carpetas::puede_ir_en(m, c, &self.mensajes)
            })
            .map(|i| {
                let c = &self.mensajes[i];
                entrada(
                    icono_de(c),
                    con_su_camino(&self.mensajes, i, &self.catalogo),
                    Haz::Hacia(k, c.id.clone()),
                )
            })
            .collect();
        entradas.push(entrada(
            &mi::ADD,
            textos.t("carpeta-nuevo-con-esto"),
            Haz::HaciaNuevo(k),
        ));
        Some(Menu {
            en,
            titulo: Some(textos.t("carpeta-mover-titulo")),
            entradas,
        })
    }

    /// Lo que «Añadir» puede traer del chat a este cuaderno.
    fn para_traer(&self) -> pieza::ParaTraer {
        if self.grabacion || self.perdida {
            return pieza::ParaTraer::default();
        }
        let mut t = pieza::para_traer(&self.que.id, &self.mensajes, TOPE_PARA_TRAER);
        // Ni lo de sistema ni las paginas del PDF que solo salen en la
        // galeria: lo mismo que ofrece «Añadir a cuaderno…» en el chat.
        t.del_chat.retain(|&i| se_ofrece(&self.mensajes[i]));
        t
    }

    /// **«Añadir»** (21-nov-2026, el dueno: «que sea una forma clara de
    /// anadir cualquier documento o archivo, o un cuaderno nuevo o uno que
    /// ya existe, como un organizador de mi trabajo»): en dos apartados,
    /// **Crear** (lienzo, nota, cuaderno dentro) y **Traer** (un documento o
    /// archivo del equipo, algo que ya esta en este chat o uno de sus
    /// cuadernos). Lo que entra queda dentro (en el hilo solo se ve la
    /// tarjeta del cuaderno).
    fn menu_de_anadir(&self, en: Punto, textos: &Catalogo) -> Menu {
        let t = self.para_traer();
        let mut entradas = vec![
            entrada(
                &mi::DRAW,
                textos.t("carpeta-lienzo-nuevo"),
                Haz::LienzoNuevo,
            )
            .con_apartado(textos.t("carpeta-anadir-crear")),
            entrada(
                &mi::EDIT_NOTE,
                textos.t("carpeta-nota-nueva"),
                Haz::NotaNueva,
            ),
            entrada(&mi::FOLDER, textos.t("carpeta-dentro"), Haz::CuadernoDentro),
            entrada(&mi::ATTACH_FILE, textos.t("carpeta-archivo"), Haz::Archivo)
                .con_detalle(textos.t("carpeta-archivo-detalle"))
                .con_apartado(textos.t("carpeta-anadir-traer")),
        ];
        if !t.del_chat.is_empty() {
            entradas.push(
                entrada(&mi::FORUM, textos.t("carpeta-del-chat"), Haz::MenuDelChat)
                    .con_detalle(textos.t("carpeta-del-chat-detalle")),
            );
        }
        if !t.cuadernos.is_empty() {
            entradas.push(
                entrada(
                    &mi::MENU_BOOK,
                    textos.t("carpeta-cuaderno-existente"),
                    Haz::MenuDeCuadernos,
                )
                .con_detalle(textos.t("carpeta-cuaderno-existente-detalle")),
            );
        }
        Menu {
            en,
            titulo: None,
            entradas,
        }
    }

    /// **«Algo de este chat…»** o **«Un cuaderno que ya existe…»**: la
    /// lista de lo que puede entrar, lo mas nuevo primero, cada uno con el
    /// logo de su formato o su icono y su fecha (o su camino).
    fn menu_de_traer(&self, cuadernos: bool, en: Punto, textos: &Catalogo) -> Option<Menu> {
        let t = self.para_traer();
        let lista = if cuadernos { t.cuadernos } else { t.del_chat };
        if lista.is_empty() {
            return None;
        }
        let entradas = lista
            .into_iter()
            .map(|i| {
                let m = &self.mensajes[i];
                let (texto, detalle) = if cuadernos {
                    let dentro =
                        Carpeta::de_mensaje(m).map_or(0, |c| c.vivas(&self.mensajes).len());
                    (
                        con_su_camino(&self.mensajes, i, &self.catalogo),
                        elementos(dentro, textos),
                    )
                } else {
                    (
                        super::nombre_de_la_fila(m, &self.catalogo),
                        if m.cuando > 0 {
                            super::fecha_corta(&self.catalogo, m.cuando)
                        } else {
                            String::new()
                        },
                    )
                };
                let mut e =
                    entrada(icono_de(m), texto, Haz::Traer(m.id.clone())).con_detalle(detalle);
                if let Cara::Logo(n) = pieza::cara(m, false) {
                    e.logo = Some(n);
                }
                e
            })
            .collect();
        Some(Menu {
            en,
            titulo: Some(textos.t(if cuadernos {
                "carpeta-cuaderno-existente"
            } else {
                "carpeta-del-chat"
            })),
            entradas,
        })
    }

    /// **Trae a este cuaderno** el mensaje `id` del chat, al final. Un
    /// cuaderno se muda (sale del de fuera donde estaba); lo demas puede
    /// estar en varios a la vez, como al «Añadir a cuaderno…» del chat.
    fn traer(&mut self, id: &str, textos: &Catalogo) {
        let Some(m) = self.mensajes.iter().find(|m| m.id == id).cloned() else {
            return;
        };
        let desde = if carpetas::es_carpeta(&m) {
            carpetas::donde_esta(id, &self.mensajes)
                .first()
                .map(|&i| self.mensajes[i].id.clone())
        } else {
            None
        };
        let r = carpetas::mover_en_disco(
            &self.dir,
            id,
            desde.as_deref(),
            carpetas::Destino {
                carpeta: &self.que.id,
                antes_de: None,
            },
            &nombre_de_hoja(&m, &self.catalogo),
            &self.textos_pagina,
        );
        let aqui = self.que.id.clone();
        match r {
            Ok(r) => self.avisar_movida(&r, &aqui, textos),
            Err(e) => {
                tracing::warn!(?e, "no se pudo traer al cuaderno");
                self.avisar(textos.t("chat-no-se-pudo"));
            }
        }
        self.recargar();
        super::refrescar();
        if let Some(k) = self.paginas.iter().position(|p| p.mensaje.id == id) {
            self.elegida = Some(k);
            self.scroll = self.alto_total.get().max(0) + 10_000;
        }
    }

    /// Hace lo de una entrada del menu.
    fn hacer(&mut self, haz: Haz, ventana: &VentanaOverlay, textos: &Catalogo) {
        let en = self.menu.as_ref().map_or(self.raton, |m| m.en);
        self.menu = None;
        match haz {
            Haz::MenuDelChat => self.menu = self.menu_de_traer(false, en, textos),
            Haz::MenuDeCuadernos => self.menu = self.menu_de_traer(true, en, textos),
            Haz::Traer(id) => self.traer(&id, textos),
            Haz::Abrir(k) => self.abrir_pagina(k),
            Haz::Comentar(k) => self.comentar(k),
            Haz::Renombrar(k) => self.empezar_a_renombrar(k),
            Haz::RenombrarCuaderno => self.empezar_a_nombrar(),
            Haz::Subir(k) if k > 0 => self.mover(k, k - 1),
            Haz::Subir(_) => {}
            Haz::Bajar(k) => self.mover(k, k + 1),
            Haz::MoverA(k) => self.menu = self.menu_de_mover(k, en, textos),
            Haz::Sacar(k) => self.quitar(k, textos),
            Haz::Hacia(k, id) => self.mover_a(k, &id, None, textos),
            Haz::HaciaNuevo(k) => {
                let nombre = nombre_libre(&textos.t("carpeta-nombre-de-serie"), &self.mensajes);
                match crear_en_disco(
                    &self.raiz,
                    &self.que.proyecto,
                    &self.que.identidad,
                    &nombre,
                    &self.mensajes,
                ) {
                    Ok(id) => {
                        self.recargar();
                        self.mover_a(k, &id, None, textos);
                    }
                    Err(e) => {
                        tracing::warn!(?e, "no se pudo crear el cuaderno");
                        self.avisar(textos.t("carpeta-no-entro"));
                    }
                }
            }
            Haz::LienzoNuevo => self.nueva_pagina(textos),
            Haz::NotaNueva => {
                self.renombrando = None;
                self.nota = Some(String::new());
            }
            Haz::Archivo => {
                let elegidos = pindesk_shell::elegir::pedir_ficheros(ventana.handle());
                self.meter_ficheros(&elegidos, None, textos);
            }
            Haz::CuadernoDentro => self.cuaderno_dentro(textos),
        }
    }
}

// --- La ventana ----------------------------------------------------------------

fn bucle(recursos: &Recursos, textos: &Catalogo, v: &mut Vista, clave: &str) -> Result<()> {
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let monitor = monitores
        .monitor_en(pindesk_shell::posicion_del_cursor())
        .or_else(|| monitores.principal())
        .context("sin monitor")?
        .to_owned();
    let escala = monitor.escala_por_cien;
    let mut marco =
        crate::ventanita::centrado(monitor.area_trabajo, 1120, 820, monitor.escala_por_cien);
    let titulo = if v.nombre.is_empty() {
        textos.t("carpeta-nueva")
    } else {
        v.nombre.clone()
    };
    let mut ventana = VentanaOverlay::nueva_normal(marco, &titulo)
        .context("no se pudo abrir la ventana de la carpeta")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(
        &motor,
        &recursos.d3d(),
        ventana.handle(),
        marco.ancho,
        marco.alto,
    )
    .context("sin superficie para la carpeta")?;
    ventana.mostrar();
    ventana.enfocar();
    // **Soltar desde el Explorador** (17-nov-2026): con OLE se ve donde
    // caeria antes de soltar; si OLE no se deja, `WM_DROPFILES` sigue
    // valiendo (sin resaltar hasta soltar).
    ventana.aceptar_ficheros(true);
    let con_ole = pindesk_shell::soltar_encima::aceptar_arrastre_de_fuera(ventana.handle());
    if let Ok(mut a) = ABIERTAS.lock() {
        for (k, h) in a.iter_mut() {
            if k == clave {
                *h = ventana.handle().0 as isize;
            }
        }
    }
    tracing::info!(
        paginas = v.paginas.len(),
        con_ole,
        "ventana de la carpeta abierta"
    );

    // Leidas en su hilo: leerlas aqui eran tirones al abrir una carpeta con
    // muchos dibujos. Cada una que llega despierta a la ventana.
    let mut previas = crate::miniaturas::Miniaturas::con_lado(2 * CELDA_CARA)
        .en_segundo_plano(ventana.handle().0 as isize);
    let mut moviendo: Option<(Punto, Rect)> = None;
    let mut vivo = true;
    let mut pintar = true;
    let mut mirado = std::time::Instant::now();
    while vivo {
        pindesk_shell::overlay::bombear_pendientes();
        // Donde esta la ventana AHORA: si otro la movio (AltSnap, Win+flecha),
        // los clics se reparten desde ahi y no desde donde se abrio
        // (docs/ventanas.md).
        ventana.seguir_sitio(&mut marco);
        // Los movimientos se funden: de cada racha solo cuenta el ultimo
        // (donde caeria se mira una vez, abajo, con la ultima posicion).
        let mut movido = false;
        for (hw, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if hw != ventana.handle() {
                continue;
            }
            let local = |p: Punto, m: Rect| Punto {
                x: p.x - m.x,
                y: p.y - m.y,
            };
            let pintar_antes = pintar;
            // Casi todo cambia lo que se ve; mover el raton, solo si pasa a
            // otra cosa (pintar las miniaturas en cada pixel seria tirarlo).
            pintar = true;
            match ev {
                EventoOverlay::Cerrar => vivo = false,
                EventoOverlay::RatonMovido(p) => {
                    if let Some((desde, origen)) = moviendo {
                        marco = Rect {
                            x: origen.x + (p.x - desde.x),
                            y: origen.y + (p.y - desde.y),
                            ..origen
                        };
                        ventana.mover(marco);
                    }
                    let l = local(p, marco);
                    if let Some(a) = v.agarrada.as_mut()
                        && !v.grabacion
                    {
                        a.gesto.mover(l, ARRASTRE_MINIMO);
                    }
                    movido = true;
                    let otra_cosa =
                        moviendo.is_some() || v.arrastrando() || v.zona_en(l) != v.zona_en(v.raton);
                    v.raton = l;
                    if !otra_cosa {
                        pintar = pintar_antes;
                    }
                }
                EventoOverlay::FicherosEncima(p) => {
                    v.de_fuera = Some(local(p, marco));
                    movido = true;
                }
                EventoOverlay::FicherosFuera => {
                    v.de_fuera = None;
                    v.caida = None;
                }
                EventoOverlay::FicherosSoltados => {
                    let rutas = pindesk_shell::overlay::ficheros_soltados();
                    let donde = pindesk_shell::overlay::donde_se_soltaron()
                        .map(|p| local(p, marco))
                        .or(v.de_fuera);
                    let caida = donde.and_then(|l| v.caida_en(l, None));
                    v.de_fuera = None;
                    v.caida = None;
                    v.meter_ficheros(&rutas, caida, textos);
                }
                EventoOverlay::BotonPulsado(p) => {
                    let l = local(p, marco);
                    v.raton = l;
                    let zona = v.zona_en(l);
                    // Con un menu abierto, el clic es suyo: una entrada lo
                    // hace y fuera lo cierra.
                    if v.menu.is_some() {
                        match zona {
                            Some(Zona::Entrada(i)) => {
                                let haz = v
                                    .menu
                                    .as_ref()
                                    .and_then(|m| m.entradas.get(i))
                                    .map(|e| e.haz.clone());
                                if let Some(h) = haz {
                                    v.hacer(h, &ventana, textos);
                                }
                            }
                            Some(Zona::Menu) => {}
                            _ => v.menu = None,
                        }
                        continue;
                    }
                    // Pulsar fuera del titulo que se escribe lo guarda.
                    let en_la_misma = matches!(
                        (zona, &v.renombrando),
                        (Some(Zona::Pagina(k)), Some((r, _))) if k == *r
                    );
                    if !en_la_misma {
                        v.terminar_de_renombrar(true);
                    }
                    if zona != Some(Zona::Nombre) {
                        v.terminar_de_nombrar(true);
                    }
                    match zona {
                        Some(Zona::Barra | Zona::Nombre) => {
                            moviendo = Some((p, marco));
                            ventana.capturar_raton();
                        }
                        Some(Zona::Cerrar) => vivo = false,
                        Some(Zona::Anadir) => {
                            // Debajo del boton, alineado con el, como un
                            // desplegable (y no donde cayo el clic).
                            let en = v.debajo_de(l, Zona::Anadir).unwrap_or(l);
                            v.menu = Some(v.menu_de_anadir(en, textos));
                        }
                        Some(Zona::ArchivoVacio) => v.hacer(Haz::Archivo, &ventana, textos),
                        Some(Zona::Vista(lista)) => {
                            if v.en_lista != lista {
                                v.en_lista = lista;
                                EN_LISTA.store(lista, std::sync::atomic::Ordering::Relaxed);
                                v.scroll = 0;
                            }
                        }
                        Some(Zona::Compartir) => v.compartir(),
                        Some(Zona::Exportar) => v.exportar(&ventana, textos),
                        Some(Zona::Estudiar) => v.estudiar(),
                        Some(Zona::Adjuntar) => {
                            let elegidos = pindesk_shell::elegir::pedir_ficheros(ventana.handle());
                            v.meter_ficheros(&elegidos, None, textos);
                        }
                        Some(Zona::Camino(i)) => {
                            if let Some((id, _)) = v.camino.get(i).cloned() {
                                abrir(Abrir {
                                    id,
                                    ..v.que.clone()
                                });
                            }
                        }
                        Some(Zona::Filtro(g)) => {
                            v.filtro = if v.filtro == g { None } else { g };
                            v.rehacer_visibles();
                            v.scroll = 0;
                        }
                        Some(Zona::Pagina(k)) => {
                            v.elegida = Some(k);
                            let celda = v
                                .visibles
                                .iter()
                                .position(|&j| j == k)
                                .and_then(|i| v.celdas.borrow().get(i).copied())
                                .unwrap_or(SIN_CAJA);
                            v.agarrada = Some(Agarrada {
                                k,
                                gesto: pindesk_ui::soltar_en_cuaderno::Arrastre::nuevo(l),
                                agarre: Punto {
                                    x: l.x - celda.x,
                                    y: l.y - celda.y,
                                },
                            });
                            ventana.capturar_raton();
                        }
                        Some(Zona::Mas(k)) => {
                            v.elegida = Some(k);
                            v.menu = Some(v.menu_de_pieza(k, l, textos));
                        }
                        _ => {}
                    }
                }
                EventoOverlay::BotonDerechoPulsado(p) => {
                    let l = local(p, marco);
                    v.raton = l;
                    v.terminar_de_renombrar(true);
                    v.terminar_de_nombrar(true);
                    v.menu = match v.zona_en(l) {
                        Some(Zona::Nombre) if !v.perdida => Some(v.menu_del_cuaderno(l, textos)),
                        Some(Zona::Pagina(k) | Zona::Mas(k)) => {
                            v.elegida = Some(k);
                            Some(v.menu_de_pieza(k, l, textos))
                        }
                        _ if v.rejilla.get().contiene(l) && !v.grabacion && !v.perdida => {
                            Some(v.menu_de_anadir(l, textos))
                        }
                        _ => None,
                    };
                }
                EventoOverlay::BotonSoltado(p) => {
                    if moviendo.take().is_some() {
                        ventana.soltar_raton();
                    }
                    if let Some(a) = v.agarrada.take() {
                        ventana.soltar_raton();
                        let l = local(p, marco);
                        if a.gesto.activo {
                            if let Some(caida) = v.caida_en(l, Some(a.k)) {
                                v.soltar_pieza(a.k, caida, textos);
                            }
                        } else if v.zona_en(l) == Some(Zona::Pagina(a.k)) && v.renombrando.is_none()
                        {
                            v.abrir_pagina(a.k);
                        }
                        v.caida = None;
                    }
                }
                EventoOverlay::Rueda(delta) => {
                    let paso = ((CELDA_CARA + CELDA_PIE) * escala / 100) as i32;
                    v.scroll =
                        (v.scroll - delta * paso / 120 / 2).clamp(0, v.alto_total.get().max(0));
                    movido = true;
                }
                EventoOverlay::Tecla {
                    vk, ctrl, shift, ..
                } => {
                    if vk == VK_ESCAPE && v.menu.take().is_some() {
                        continue;
                    }
                    // **Esc suelta lo que se arrastra** sin moverlo.
                    if vk == VK_ESCAPE && v.agarrada.is_some_and(|a| a.gesto.activo) {
                        v.agarrada = None;
                        v.caida = None;
                        ventana.soltar_raton();
                        continue;
                    }
                    if let Some(escrito) = v.nota.as_mut() {
                        match vk {
                            VK_ENTRAR if shift => escrito.push('\n'),
                            VK_ENTRAR => {
                                let texto = v.nota.take().unwrap_or_default();
                                v.guardar_nota(&texto, textos);
                            }
                            VK_ESCAPE => v.nota = None,
                            VK_RETROCESO => {
                                escrito.pop();
                            }
                            _ => {}
                        }
                        continue;
                    }
                    if let Some(escrito) = v.nombrando.as_mut() {
                        match vk {
                            VK_ENTRAR => v.terminar_de_nombrar(true),
                            VK_ESCAPE => v.terminar_de_nombrar(false),
                            VK_RETROCESO => {
                                escrito.pop();
                            }
                            _ => {}
                        }
                        continue;
                    }
                    if let Some((_, escrito)) = v.renombrando.as_mut() {
                        match vk {
                            VK_ENTRAR => v.terminar_de_renombrar(true),
                            VK_ESCAPE => v.terminar_de_renombrar(false),
                            VK_RETROCESO => {
                                escrito.pop();
                            }
                            _ => {}
                        }
                        continue;
                    }
                    let elegida = v.elegida;
                    let reordenar = !v.grabacion && !v.filtrando();
                    match (vk, elegida) {
                        (VK_ESCAPE, _) => vivo = false,
                        (VK_N, _) if ctrl && !v.grabacion => v.nueva_pagina(textos),
                        (VK_M, Some(k)) if ctrl && !v.grabacion => {
                            let en = v.raton;
                            v.menu = v.menu_de_mover(k, en, textos);
                        }
                        (VK_MENU_CONTEXTUAL, Some(k)) | (VK_F10, Some(k))
                            if vk == VK_MENU_CONTEXTUAL || shift =>
                        {
                            let en = v.raton;
                            v.menu = Some(v.menu_de_pieza(k, en, textos));
                        }
                        (VK_IZQUIERDA | VK_ARRIBA, Some(k)) if ctrl && k > 0 && reordenar => {
                            v.mover(k, k - 1)
                        }
                        (VK_DERECHA | VK_ABAJO, Some(k)) if ctrl && reordenar => v.mover(k, k + 1),
                        (VK_IZQUIERDA, _) if !v.en_lista => v.mover_eleccion(-1),
                        (VK_DERECHA, _) if !v.en_lista => v.mover_eleccion(1),
                        (VK_ARRIBA, _) if v.en_lista => v.mover_eleccion(-1),
                        (VK_ABAJO, _) if v.en_lista => v.mover_eleccion(1),
                        (VK_ARRIBA, _) => v.mover_eleccion(-(v.columnas.get() as i32)),
                        (VK_ABAJO, _) => v.mover_eleccion(v.columnas.get() as i32),
                        (VK_ENTRAR, Some(k)) => v.abrir_pagina(k),
                        (VK_F2, Some(k)) => v.empezar_a_renombrar(k),
                        (VK_SUPR, Some(k)) => v.quitar(k, textos),
                        _ => {}
                    }
                }
                EventoOverlay::Caracter(c) if !c.is_control() => {
                    if let Some(escrito) = v.nota.as_mut() {
                        escrito.push(c);
                    } else if let Some(escrito) = v.nombrando.as_mut() {
                        if escrito.chars().count() < carpetas::TOPE_TITULO {
                            escrito.push(c);
                        }
                    } else if let Some((_, escrito)) = v.renombrando.as_mut() {
                        if escrito.chars().count() < carpetas::TOPE_TITULO {
                            escrito.push(c);
                        }
                    }
                }
                // Pintar, despertar, cambiar de pantalla: se repinta y ya.
                _ => {}
            }
        }
        if !vivo {
            break;
        }
        // Una vez por fotograma, con la ultima posicion: donde caeria lo
        // que se arrastra. El fantasma sigue al raton: se repinta.
        if movido && v.arrastrando() {
            v.mirar_caida();
            pintar = true;
        }
        if v.recoger_exportado() {
            pintar = true;
        }
        // Lo guardado cambio por fuera (un lienzo cerrado, una pagina anadida
        // desde el chat): se relee. No mientras se escribe o se arrastra.
        if mirado.elapsed() >= MIRAR_CADA
            && v.renombrando.is_none()
            && v.nombrando.is_none()
            && v.nota.is_none()
            && v.agarrada.is_none()
            && v.de_fuera.is_none()
        {
            mirado = std::time::Instant::now();
            if v.huella_actual() != v.huella {
                v.recargar();
                pintar = true;
            }
        }
        if let Some((_, desde)) = &v.aviso
            && desde.elapsed() >= AVISO
        {
            v.aviso = None;
            pintar = true;
        }
        if previas.recoger() {
            pintar = true;
        }
        if pintar {
            pintar = false;
            let pal = Paleta::de_ahora();
            let fondos: Vec<PathBuf> = v
                .paginas
                .iter()
                .filter_map(|p| p.dibujo.as_ref()?.fondo.as_ref().map(|(r, _)| r.clone()))
                .collect();
            if previas.asegurar(&fondos, &motor) {
                // Quedan miniaturas por leer: otra vuelta enseguida.
                pintar = true;
            }
            if let Ok(d) = superficie.empezar(&motor) {
                let _ = motor.dibujar(&d, |p: &Pintor| {
                    pintar_todo(
                        p,
                        v,
                        marco.ancho,
                        marco.alto,
                        &pal,
                        escala,
                        textos,
                        &previas,
                    )
                });
                let _ = superficie.presentar();
            }
        }
        let espera = if pintar || v.exportando.is_some() || v.aviso.is_some() {
            100
        } else if v.arrastrando() {
            16
        } else {
            1_000
        };
        pindesk_shell::overlay::esperar_eventos(Some(espera));
    }
    if con_ole {
        pindesk_shell::soltar_encima::dejar_arrastre_de_fuera(ventana.handle());
    }
    ventana.ocultar();
    tracing::info!("ventana de la carpeta cerrada");
    Ok(())
}

// --- Pintar ----------------------------------------------------------------------

/// **Los colores de la ventana** (21-nov-2026): los de Aurora, el esquema
/// del movil, de dia o de noche segun Windows (Cosmos, de noche). Las
/// tarjetas se despegan del papel, lo elegido va en el contenedor
/// secundario y lo que se pulsa con fuerza en el primario.
pub(super) struct Paleta {
    /// El tema del chat de Aurora, para lo que se pinta como en el chat (el
    /// papel de un lienzo, la chapa del autor).
    pub tema: &'static Tema,
    pub fondo: Color,
    pub cabecera: Color,
    pub tarjeta: Color,
    pub tarjeta_sobre: Color,
    pub elegida: Color,
    pub sobre_elegida: Color,
    pub borde: Color,
    pub texto: Color,
    pub apagado: Color,
    pub primario: Color,
    pub sobre_primario: Color,
    pub tonal: Color,
    pub sobre_tonal: Color,
    pub sello: Color,
    pub sobre_sello: Color,
    pub menu: Color,
    pub aviso: Color,
    pub sobre_aviso: Color,
    pub campo: Color,
    pub sombra: Color,
    pub cerrar_sobre: Color,
}

impl Paleta {
    pub(super) fn de_ahora() -> Paleta {
        Paleta::de(!pindesk_shell::entorno::tema_claro() || crate::tema_cosmos::activo())
    }

    pub(super) fn de(noche: bool) -> Paleta {
        // El juego de Aurora o el del color del tema (Android 0.242).
        let juego = pindesk_ui::aurora::juego(noche);
        let e = &juego.esquema;
        // De noche el primario es claro y el blanco no se leeria encima: lo
        // lleno va con el acento de noche, como en el chat.
        let (primario, sobre_primario) = if noche {
            (hex(juego.acento_noche), Color::BLANCO)
        } else {
            (hex(e.primary), hex(e.on_primary))
        };
        Paleta {
            tema: match (pindesk_ui::aurora::semilla(), noche) {
                (Some(_), true) => pindesk_ui::aurora::derivado(juego, super::tema_aurora_noche),
                (Some(_), false) => pindesk_ui::aurora::derivado(juego, super::tema_aurora_dia),
                (None, true) => &AURORA_NOCHE,
                (None, false) => &AURORA_DIA,
            },
            fondo: hex(e.surface),
            cabecera: hex(e.surface_container_low),
            tarjeta: hex(if noche {
                e.surface_container_low
            } else {
                e.surface_container_lowest
            }),
            tarjeta_sobre: hex(e.surface_container_high),
            elegida: hex(e.secondary_container),
            sobre_elegida: hex(e.on_secondary_container),
            borde: hex(e.outline_variant),
            texto: hex(e.on_surface),
            apagado: hex(e.on_surface_variant),
            primario,
            sobre_primario,
            tonal: hex(e.secondary_container),
            sobre_tonal: hex(e.on_secondary_container),
            sello: hex(e.primary_container),
            sobre_sello: hex(e.on_primary_container),
            menu: hex(e.surface_container),
            aviso: hex(e.inverse_surface),
            sobre_aviso: hex(e.inverse_on_surface),
            campo: hex(e.surface_container_highest),
            sombra: con_alfa(hex(e.scrim), if noche { 0.40 } else { 0.10 }),
            cerrar_sobre: hex(0xe81123),
        }
    }
}

pub(super) fn a_rect(r: RectF) -> Rect {
    Rect {
        x: r.x.round() as i32,
        y: r.y.round() as i32,
        ancho: r.ancho.max(0.0).round() as u32,
        alto: r.alto.max(0.0).round() as u32,
    }
}

pub(super) fn encoger(r: RectF, d: f32) -> RectF {
    RectF {
        x: r.x + d,
        y: r.y + d,
        ancho: (r.ancho - 2.0 * d).max(0.0),
        alto: (r.alto - 2.0 * d).max(0.0),
    }
}

/// Un rectangulo redondeado con su borde (Direct2D no lo trae aqui: el
/// borde lleno y, encima, el relleno un poco mas pequeno).
pub(super) fn con_borde(
    p: &Pintor,
    r: RectF,
    radio: f32,
    grosor: f32,
    borde: Color,
    relleno: Color,
) {
    p.rellenar_redondeado(r, radio, borde);
    p.rellenar_redondeado(encoger(r, grosor), (radio - grosor).max(0.0), relleno);
}

/// La sombra suave de lo que flota (una tarjeta bajo el raton, un menu).
pub(super) fn sombra(p: &Pintor, r: RectF, radio: f32, pal: &Paleta, e: f32) {
    for (dy, extra, alfa) in [(1.0, 0.0, 0.9), (3.0, 2.0, 0.45), (6.0, 4.0, 0.2)] {
        p.rellenar_redondeado(
            RectF {
                x: r.x - extra * e / 2.0,
                y: r.y + dy * e,
                ancho: r.ancho + extra * e,
                alto: r.alto + extra * e / 2.0,
            },
            radio + extra * e / 2.0,
            Color {
                a: pal.sombra.a * alfa,
                ..pal.sombra
            },
        );
    }
}

/// Un texto en negrita si cabe; si no, normal y con «…».
#[allow(clippy::too_many_arguments)]
pub(super) fn fuerte(p: &Pintor, texto: &str, x: f32, y: f32, tam: f32, ancho: f32, color: Color) {
    let letra = pindesk_render::letras::Letra {
        negrita: true,
        ..pindesk_render::letras::Letra::de(pindesk_render::letras::LETRA_DEL_SISTEMA)
    };
    let (w, _) = p.medir_con_letra(texto, tam, pindesk_render::letras::SIN_PARTIR, &letra);
    if w <= ancho {
        p.texto_con_letra(
            texto,
            x,
            y,
            tam,
            pindesk_render::letras::SIN_PARTIR,
            &letra,
            color,
        );
    } else {
        p.texto_linea(texto, x, y, tam, ancho, color);
    }
}

/// Como se ve un boton de la cabecera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Estilo {
    /// Lleno, del primario: lo que mas se hace («Añadir», «Estudiar»).
    Lleno,
    /// Del contenedor secundario: lo demas con rotulo.
    Tonal,
    /// Solo el icono, sin fondo hasta pasar por encima.
    Icono,
}

/// Lo que mide de ancho un boton con `rotulo` (vacio: solo el icono).
pub(super) fn ancho_de_boton(p: &Pintor, rotulo: &str, e: f32) -> f32 {
    if rotulo.is_empty() {
        return 40.0 * e;
    }
    let (w, _) = p.medir_texto(rotulo, 13.5 * e);
    16.0 * e + 18.0 * e + 8.0 * e + w + 18.0 * e
}

/// Un boton de la cabecera: su pildora, su icono y su rotulo.
#[allow(clippy::too_many_arguments)]
pub(super) fn boton(
    p: &Pintor,
    caja: RectF,
    icono: &Icono,
    rotulo: &str,
    estilo: Estilo,
    encima: bool,
    pal: &Paleta,
    e: f32,
) {
    let radio = caja.alto / 2.0;
    let (fondo, tinta) = match estilo {
        Estilo::Lleno => (Some(pal.primario), pal.sobre_primario),
        Estilo::Tonal => (Some(pal.tonal), pal.sobre_tonal),
        Estilo::Icono => (None, pal.apagado),
    };
    if let Some(f) = fondo {
        p.rellenar_redondeado(caja, radio, f);
    }
    if encima {
        // La capa de «encima» de Material: la tinta al 8 %, o el fondo de
        // lo que se pasa por encima si no tiene.
        p.rellenar_redondeado(
            caja,
            radio,
            if fondo.is_some() {
                con_alfa(tinta, 0.10)
            } else {
                pal.tarjeta_sobre
            },
        );
    }
    let lado = 18.0 * e;
    let x_icono = if rotulo.is_empty() {
        caja.x + (caja.ancho - lado) / 2.0
    } else {
        caja.x + 16.0 * e
    };
    p.icono(
        icono,
        RectF {
            x: x_icono,
            y: caja.y + (caja.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        if estilo == Estilo::Icono && encima {
            pal.texto
        } else {
            tinta
        },
    );
    if rotulo.is_empty() {
        return;
    }
    let (_, th) = p.medir_texto(rotulo, 13.5 * e);
    p.texto_linea(
        rotulo,
        x_icono + lado + 8.0 * e,
        caja.y + (caja.alto - th) / 2.0,
        13.5 * e,
        caja.ancho - (x_icono - caja.x) - lado - 12.0 * e,
        tinta,
    );
}

/// **La cara de una pieza** en `caja`: su miniatura sobre su papel, el logo
/// de su formato sobre un fondo suave de su color, o su icono en un circulo.
#[allow(clippy::too_many_arguments)]
fn pintar_cara(
    p: &Pintor,
    pg: &PaginaVista,
    caja: RectF,
    radio: f32,
    apagada: bool,
    pal: &Paleta,
    e: f32,
    previas: &crate::miniaturas::Miniaturas,
) {
    match &pg.cara {
        Cara::Miniatura => {
            let papel = pg
                .dibujo
                .as_ref()
                .map_or(pal.tema.papel, |d| super::papel_de_vista(d, pal.tema.papel));
            p.rellenar_redondeado(
                caja,
                radio,
                if apagada {
                    con_alfa(papel, 0.45)
                } else {
                    papel
                },
            );
            if let Some(d) = pg.dibujo.as_ref().filter(|_| !apagada) {
                let dentro = encoger(caja, (caja.ancho.min(caja.alto) * 0.05).max(2.0 * e));
                p.con_recorte(caja, |p| pintar_lienzo(p, d, dentro, Some(previas)));
            }
        }
        Cara::Logo(nombre) => {
            let (color, _) = super::icono_de_tipo::colores(nombre);
            p.rellenar_redondeado(caja, radio, con_alfa(color, 0.13));
            if !apagada {
                super::icono_de_tipo::pintar_en_el_centro(p, nombre, caja, 0.62);
            }
        }
        Cara::Icono => {
            let de_cuaderno = carpetas::es_carpeta(&pg.mensaje);
            let (fondo, tinta) = if de_cuaderno {
                (pal.sello, pal.sobre_sello)
            } else {
                (pal.tonal, pal.sobre_tonal)
            };
            p.rellenar_redondeado(caja, radio, con_alfa(fondo, 0.45));
            if apagada {
                return;
            }
            let lado = (caja.ancho.min(caja.alto) * 0.52).min(72.0 * e);
            let centro = (caja.x + caja.ancho / 2.0, caja.y + caja.alto / 2.0);
            p.circulo(centro, lado / 2.0, fondo);
            let icono = lado * 0.52;
            p.icono(
                pg.icono,
                RectF {
                    x: centro.0 - icono / 2.0,
                    y: centro.1 - icono / 2.0,
                    ancho: icono,
                    alto: icono,
                },
                tinta,
            );
        }
    }
}

/// La linea de debajo del titulo: el formato de un archivo («PDF»), lo que
/// lleva o su fecha, y la chapa de un adjunto.
fn linea_de_detalle(pg: &PaginaVista, insignia: Option<&str>) -> String {
    let mut trozos: Vec<String> = Vec::new();
    if let Cara::Logo(n) = &pg.cara {
        let r = pindesk_ui::logo_de_tipo::de(n).rotulo.to_uppercase();
        if !r.is_empty() {
            trozos.push(r);
        }
    }
    if !pg.detalle.is_empty() {
        trozos.push(pg.detalle.clone());
    }
    if let Some(i) = insignia {
        trozos.push(i.to_string());
    }
    trozos.join(" · ")
}

/// El «⋮» redondo de una pieza (su menu), con su zona.
fn boton_mas(
    p: &Pintor,
    centro: (f32, f32),
    k: usize,
    pal: &Paleta,
    raton: Punto,
    e: f32,
    zonas: &mut Vec<(Rect, Zona)>,
) {
    let lado = 30.0 * e;
    let caja = RectF {
        x: centro.0 - lado / 2.0,
        y: centro.1 - lado / 2.0,
        ancho: lado,
        alto: lado,
    };
    let r = a_rect(caja);
    let sobre = r.contiene(raton);
    p.circulo(
        centro,
        lado / 2.0,
        if sobre {
            pal.tarjeta_sobre
        } else {
            con_alfa(pal.tarjeta, 0.94)
        },
    );
    p.icono(
        &mi::MORE_VERT,
        encoger(caja, 6.0 * e),
        if sobre { pal.texto } else { pal.apagado },
    );
    zonas.push((r, Zona::Mas(k)));
}

#[allow(clippy::too_many_arguments)]
fn pintar_todo(
    p: &Pintor,
    v: &Vista,
    ancho: u32,
    alto: u32,
    pal: &Paleta,
    escala: u32,
    textos: &Catalogo,
    previas: &crate::miniaturas::Miniaturas,
) {
    let e = escala as f32 / 100.0;
    let ei = |x: u32| x * escala / 100;
    let mut zonas = v.zonas.borrow_mut();
    zonas.clear();
    let todo = Rect {
        x: 0,
        y: 0,
        ancho,
        alto,
    };
    p.rellenar(rf(todo), pal.fondo);

    // **La cabecera**: el sello, el nombre, el camino y lo que lleva; a la
    // derecha los botones y cerrar.
    let barra = Rect {
        alto: ei(BARRA),
        ..todo
    };
    p.rellenar(rf(barra), pal.cabecera);
    zonas.push((barra, Zona::Barra));
    let margen = ei(MARGEN) as f32;
    let sello = RectF {
        x: margen,
        y: (barra.alto as f32 - 44.0 * e) / 2.0,
        ancho: 44.0 * e,
        alto: 44.0 * e,
    };
    p.rellenar_redondeado(sello, 12.0 * e, pal.sello);
    p.icono(
        if v.grabacion {
            &mi::MIC
        } else {
            &mi::MENU_BOOK
        },
        encoger(sello, 11.0 * e),
        pal.sobre_sello,
    );
    let cuenta = if v.grabacion {
        detalle_de_grabacion(&v.carpeta, textos)
    } else {
        elementos(v.paginas.len(), textos)
    };
    // Los botones, de derecha a izquierda: en una grabacion, estudiar (si
    // hay nota) y adjuntar; en un cuaderno, «Añadir» y lista o cuadricula.
    // Compartir y exportar, siempre.
    let rotulo_exportar = if v.exportando.is_some() {
        textos.t("carpeta-exportando")
    } else {
        textos.t("carpeta-exportar-pdf")
    };
    let mut botones: Vec<(&Icono, String, Estilo, Zona)> = Vec::new();
    if v.grabacion {
        if !v.carpeta.voz.is_empty() {
            botones.push((
                &mi::MENU_BOOK,
                textos.t("carpeta-estudiar"),
                Estilo::Lleno,
                Zona::Estudiar,
            ));
        }
        botones.push((
            &mi::ATTACH_FILE,
            textos.t("carpeta-adjuntar"),
            Estilo::Tonal,
            Zona::Adjuntar,
        ));
    } else {
        botones.push((
            &mi::ADD,
            textos.t("carpeta-anadir"),
            Estilo::Lleno,
            Zona::Anadir,
        ));
    }
    // **Compartir con todos los formatos** (29-oct-2026, como el movil): la
    // hoja de siempre, la misma que desde el chat (`compartir::carpeta`).
    botones.push((
        &mi::IOS_SHARE,
        textos.t("carpeta-compartir"),
        Estilo::Tonal,
        Zona::Compartir,
    ));
    botones.push((
        &mi::FILE_DOWNLOAD,
        rotulo_exportar,
        Estilo::Tonal,
        Zona::Exportar,
    ));
    let alto_boton = 38.0 * e;
    let hueco = 8.0 * e;
    let cerrar_lado = 40.0 * e;
    let conmutador = if v.grabacion {
        0.0
    } else {
        2.0 * 38.0 * e + hueco
    };
    let ancho_de = |b: &(&Icono, String, Estilo, Zona), sin_rotulo: bool| {
        if sin_rotulo && b.2 == Estilo::Tonal {
            40.0 * e
        } else {
            ancho_de_boton(p, &b.1, e)
        }
    };
    let total = |sin_rotulo: bool| -> f32 {
        botones
            .iter()
            .map(|b| ancho_de(b, sin_rotulo) + hueco)
            .sum::<f32>()
            + conmutador
            + cerrar_lado
            + 2.0 * hueco
    };
    let x_titulo = sello.x + sello.ancho + 14.0 * e;
    // Estrecha, compartir y exportar se quedan en su icono: el nombre manda.
    let sin_rotulo = ancho as f32 - total(false) - x_titulo < 220.0 * e;
    let botones_x = ancho as f32 - total(sin_rotulo);
    let ancho_titulo = (botones_x - x_titulo - 8.0 * e).max(0.0);
    let titulo = if v.perdida {
        textos.t("carpeta-no-esta")
    } else {
        v.nombre.clone()
    };
    let cy = barra.alto as f32 / 2.0;
    match &v.nombrando {
        // Escribiendo el nombre nuevo: su campo, con el cursor al final.
        Some(escrito) => {
            let campo = RectF {
                x: x_titulo - 6.0 * e,
                y: cy - 26.0 * e,
                ancho: ancho_titulo + 6.0 * e,
                alto: 30.0 * e,
            };
            con_borde(p, campo, 8.0 * e, 1.5 * e, pal.primario, pal.campo);
            p.texto_linea(
                &format!("{escrito}▏"),
                x_titulo,
                cy - 21.0 * e,
                16.0 * e,
                ancho_titulo - 8.0 * e,
                pal.texto,
            );
        }
        None => {
            fuerte(
                p,
                &titulo,
                x_titulo,
                cy - 22.0 * e,
                18.0 * e,
                ancho_titulo,
                pal.texto,
            );
            // Su zona: el clic derecho da «Cambiar nombre».
            let (w, h) = p.medir_texto(&titulo, 18.0 * e);
            zonas.push((
                a_rect(RectF {
                    x: x_titulo - 4.0 * e,
                    y: cy - 24.0 * e,
                    ancho: w.min(ancho_titulo) + 8.0 * e,
                    alto: h + 4.0 * e,
                }),
                Zona::Nombre,
            ));
        }
    }
    // Debajo, el camino de un subcuaderno («Obra › Planos ›»), cada trozo
    // un sitio donde pulsar (abrirlo) o soltar (sacar ahi), y lo que lleva.
    let y_sub = cy + 3.0 * e;
    let mut x = x_titulo;
    for (i, (_, nombre)) in v.camino.iter().enumerate() {
        let trozo = format!("{nombre} ›");
        let (w, h) = p.medir_texto(&trozo, 12.5 * e);
        let w = w.min((ancho_titulo - (x - x_titulo)).max(0.0) / 2.0);
        let caja = Rect {
            x: (x - 5.0 * e) as i32,
            y: (y_sub - 3.0 * e) as i32,
            ancho: (w + 10.0 * e) as u32,
            alto: (h + 6.0 * e) as u32,
        };
        let soltar_aqui = v.caida == Some(Caida::Camino(i));
        if soltar_aqui || (caja.contiene(v.raton) && !v.arrastrando()) {
            p.rellenar_redondeado(
                rf(caja),
                8.0 * e,
                if soltar_aqui {
                    con_alfa(pal.primario, 0.30)
                } else {
                    pal.tarjeta_sobre
                },
            );
        }
        p.texto_linea(&trozo, x, y_sub, 12.5 * e, w, pal.primario);
        zonas.push((caja, Zona::Camino(i)));
        x += w + 12.0 * e;
    }
    p.texto_linea(
        &cuenta,
        x,
        y_sub,
        12.5 * e,
        (x_titulo + ancho_titulo - x).max(0.0),
        pal.apagado,
    );
    let y_boton = cy - alto_boton / 2.0;
    let mut x = botones_x;
    if !v.perdida {
        for b in &botones {
            let w = ancho_de(b, sin_rotulo);
            let caja = RectF {
                x,
                y: y_boton,
                ancho: w,
                alto: alto_boton,
            };
            let r = a_rect(caja);
            let rotulo = if w <= 40.0 * e { "" } else { b.1.as_str() };
            boton(p, caja, b.0, rotulo, b.2, r.contiene(v.raton), pal, e);
            zonas.push((r, b.3));
            x += w + hueco;
        }
        // Lista o cuadricula: los dos en una pildora, el puesto marcado.
        if !v.grabacion {
            let pildora = RectF {
                x,
                y: y_boton,
                ancho: 2.0 * 38.0 * e,
                alto: alto_boton,
            };
            con_borde(
                p,
                pildora,
                alto_boton / 2.0,
                1.0 * e,
                pal.borde,
                pal.cabecera,
            );
            for (n, (lista, icono)) in [(false, &mi::GRID_VIEW), (true, &mi::LIST)]
                .into_iter()
                .enumerate()
            {
                let caja = RectF {
                    x: pildora.x + n as f32 * 38.0 * e,
                    ancho: 38.0 * e,
                    ..pildora
                };
                let r = a_rect(caja);
                let puesta = v.en_lista == lista;
                if puesta {
                    p.rellenar_redondeado(encoger(caja, 3.0 * e), alto_boton / 2.0, pal.tonal);
                } else if r.contiene(v.raton) {
                    p.rellenar_redondeado(
                        encoger(caja, 3.0 * e),
                        alto_boton / 2.0,
                        pal.tarjeta_sobre,
                    );
                }
                let lado = 18.0 * e;
                p.icono(
                    icono,
                    RectF {
                        x: caja.x + (caja.ancho - lado) / 2.0,
                        y: caja.y + (caja.alto - lado) / 2.0,
                        ancho: lado,
                        alto: lado,
                    },
                    if puesta { pal.sobre_tonal } else { pal.apagado },
                );
                zonas.push((r, Zona::Vista(lista)));
            }
        }
    }
    let cerrar = RectF {
        x: ancho as f32 - hueco - cerrar_lado,
        y: cy - cerrar_lado / 2.0,
        ancho: cerrar_lado,
        alto: cerrar_lado,
    };
    let cerrar_r = a_rect(cerrar);
    let sobre_cerrar = cerrar_r.contiene(v.raton);
    if sobre_cerrar {
        p.rellenar_redondeado(cerrar, cerrar_lado / 2.0, pal.cerrar_sobre);
    }
    p.icono(
        &mi::CLOSE,
        encoger(cerrar, 10.0 * e),
        if sobre_cerrar {
            Color::BLANCO
        } else {
            pal.apagado
        },
    );
    zonas.push((cerrar_r, Zona::Cerrar));
    p.rellenar(
        RectF {
            x: 0.0,
            y: barra.abajo() as f32 - 1.0 * e,
            ancho: ancho as f32,
            alto: 1.0 * e,
        },
        pal.borde,
    );

    let mut arriba = barra.abajo();
    // La nota nueva que se escribe: su caja, debajo de la cabecera.
    if let Some(nota) = &v.nota {
        let fila = Rect {
            x: 0,
            y: arriba,
            ancho,
            alto: ei(NOTA_ALTO),
        };
        let caja = RectF {
            x: margen,
            y: fila.y as f32 + 10.0 * e,
            ancho: ancho as f32 - 2.0 * margen,
            alto: fila.alto as f32 - 16.0 * e,
        };
        con_borde(p, caja, 12.0 * e, 2.0 * e, pal.primario, pal.campo);
        p.icono(
            &mi::EDIT_NOTE,
            RectF {
                x: caja.x + 12.0 * e,
                y: caja.y + (caja.alto - 20.0 * e) / 2.0,
                ancho: 20.0 * e,
                alto: 20.0 * e,
            },
            pal.primario,
        );
        // Una nota de varias lineas se ve por su ultima.
        let ultima = nota.rsplit('\n').next().unwrap_or_default();
        let (linea, color) = if nota.is_empty() {
            (textos.t("carpeta-escribe-nota"), pal.apagado)
        } else {
            (format!("{ultima}▏"), pal.texto)
        };
        let (_, lh) = p.medir_texto(&linea, 13.5 * e);
        p.texto_linea(
            &linea,
            caja.x + 42.0 * e,
            caja.y + (caja.alto - lh) / 2.0,
            13.5 * e,
            caja.ancho - 54.0 * e,
            color,
        );
        arriba = fila.abajo();
    }

    // Los tipos que lleva, para quedarse con uno: «Documentos · 2»…
    let grupos = if v.grabacion {
        Vec::new()
    } else {
        carpetas::resumen(v.paginas.iter().map(|p| &p.mensaje))
    };
    if grupos.len() > 1 {
        let fila = Rect {
            x: 0,
            y: arriba,
            ancho,
            alto: ei(CHIPS),
        };
        let mut x = margen;
        let chips = std::iter::once((None, textos.t("carpeta-tipo-todo"))).chain(
            grupos
                .iter()
                .map(|(g, n)| (Some(*g), format!("{} · {n}", nombre_del_grupo(*g, textos)))),
        );
        for (g, rotulo) in chips {
            let (w, h) = p.medir_texto(&rotulo, 12.5 * e);
            let caja = RectF {
                x,
                y: fila.y as f32 + (fila.alto as f32 - 32.0 * e) / 2.0 + 2.0 * e,
                ancho: w + 28.0 * e,
                alto: 32.0 * e,
            };
            if caja.x + caja.ancho > ancho as f32 - margen {
                break;
            }
            let activo = v.filtro == g;
            let r = a_rect(caja);
            let encima = r.contiene(v.raton);
            if activo {
                p.rellenar_redondeado(caja, 8.0 * e, pal.elegida);
            } else {
                con_borde(
                    p,
                    caja,
                    8.0 * e,
                    1.0 * e,
                    pal.borde,
                    if encima { pal.tarjeta_sobre } else { pal.fondo },
                );
            }
            p.texto(
                &rotulo,
                caja.x + 14.0 * e,
                caja.y + (caja.alto - h) / 2.0,
                12.5 * e,
                if activo {
                    pal.sobre_elegida
                } else {
                    pal.apagado
                },
            );
            zonas.push((r, Zona::Filtro(g)));
            x += caja.ancho + 8.0 * e;
        }
        arriba = fila.abajo();
    }

    // Las piezas, en orden: en tarjetas o en filas.
    let rejilla = Rect {
        x: 0,
        y: arriba,
        ancho,
        alto: (alto as i32 - arriba).max(0) as u32,
    };
    v.rejilla.set(rejilla);
    let mut celdas = v.celdas.borrow_mut();
    celdas.clear();
    // Ficheros de fuera que caerian en este cuaderno: su borde, resaltado.
    if v.de_fuera.is_some() && matches!(v.caida, Some(Caida::Hueco { .. })) {
        let caja = encoger(rf(rejilla), 8.0 * e);
        p.rellenar_redondeado(caja, 16.0 * e, con_alfa(pal.primario, 0.06));
        con_borde(
            p,
            caja,
            16.0 * e,
            2.0 * e,
            pal.primario,
            con_alfa(pal.fondo, 0.0),
        );
    }
    if v.visibles.is_empty() {
        drop(celdas);
        pintar_vacio(p, v, rejilla, pal, e, textos, &mut zonas);
        v.alto_total.set(0);
        pintar_aviso(p, v, ancho, alto, pal, e, textos);
        pintar_menu(p, v, &mut zonas, ancho, alto, pal, e);
        return;
    }
    let margen_i = ei(MARGEN);
    let (paso_x, alto_celda, columnas) = if v.en_lista {
        let ancho_fila = rejilla.ancho.saturating_sub(2 * margen_i);
        (ancho_fila, ei(FILA_ALTO), 1)
    } else {
        let paso_x = ei(CELDA_ANCHO + HUECO);
        let columnas =
            ((rejilla.ancho.saturating_sub(2 * margen_i) + ei(HUECO)) / paso_x.max(1)).max(1);
        (paso_x, ei(CELDA_CARA + CELDA_PIE), columnas)
    };
    v.columnas.set(columnas as usize);
    let hueco_y = if v.en_lista { ei(8) } else { ei(HUECO) };
    v.separacion.set(hueco_y);
    let paso_y = alto_celda + hueco_y;
    // Centrada: con pocas piezas no se quedan pegadas a la izquierda.
    let x0 = if v.en_lista {
        rejilla.x + margen_i as i32
    } else {
        let usado = columnas * paso_x - ei(HUECO);
        rejilla.x + ((rejilla.ancho.saturating_sub(usado)) / 2).max(margen_i) as i32
    };
    let arriba_rejilla = ei(18);
    let filas = (v.visibles.len() as u32).div_ceil(columnas);
    let total = filas * paso_y + arriba_rejilla + 2 * margen_i;
    v.alto_total.set(total as i32 - rejilla.alto as i32);
    let scroll = v.scroll.clamp(0, v.alto_total.get().max(0));
    let arrastrada = v.agarrada.filter(|a| a.gesto.activo).map(|a| a.k);
    p.empujar_recorte(rf(rejilla));
    for (n, &k) in v.visibles.iter().enumerate() {
        let pg = &v.paginas[k];
        let (col, fila) = (n as u32 % columnas, n as u32 / columnas);
        let celda = Rect {
            x: x0 + (col * paso_x) as i32,
            y: rejilla.y + arriba_rejilla as i32 + (fila * paso_y) as i32 - scroll,
            ancho: if v.en_lista { paso_x } else { ei(CELDA_ANCHO) },
            alto: alto_celda,
        };
        celdas.push(celda);
        if celda.abajo() < rejilla.y || celda.y > rejilla.abajo() {
            continue;
        }
        let renombrando = v
            .renombrando
            .as_ref()
            .filter(|(r, _)| *r == k)
            .map(|(_, t)| t);
        let c = Celda {
            elegida: v.elegida == Some(k),
            encima: celda.contiene(v.raton) && !v.arrastrando() && v.menu.is_none(),
            arrastrada: arrastrada == Some(k),
            destino: v.caida == Some(Caida::Dentro(k)),
            renombrando,
            raton: v.raton,
            sin_mover: v.grabacion || v.filtrando(),
            insignia: pg.adjunto.then(|| textos.t("carpeta-adjunto-insignia")),
            numero: !v.grabacion,
        };
        if v.en_lista {
            pintar_fila(p, pg, k, celda, c, pal, e, previas, &mut zonas);
        } else {
            pintar_tarjeta(p, pg, k, celda, c, pal, e, previas, &mut zonas);
        }
    }
    // La raya de donde caeria, entre dos.
    if let Some(Caida::Hueco { linea: Some(l), .. }) = v.caida {
        let grosor = 3.0 * e;
        let (desde, hasta) = if l.vertical {
            (
                (l.x as f32, l.y as f32),
                (l.x as f32, (l.y + l.largo as i32) as f32),
            )
        } else {
            (
                (l.x as f32, l.y as f32),
                ((l.x + l.largo as i32) as f32, l.y as f32),
            )
        };
        p.linea(desde, hasta, grosor, pal.primario);
        p.circulo(desde, 4.5 * e, pal.primario);
        p.circulo(hasta, 4.5 * e, pal.primario);
    }
    p.soltar_recorte();
    drop(celdas);
    // **El fantasma**: lo que se arrastra, pequeno, pegado al cursor por
    // donde se cogio.
    if let Some(a) = v.agarrada.filter(|a| a.gesto.activo)
        && let Some(pg) = v.paginas.get(a.k)
    {
        let w = 232.0 * e;
        let h = 52.0 * e;
        let caja = RectF {
            x: (a.gesto.ahora.x - a.agarre.x.min(w as i32 / 2)) as f32,
            y: (a.gesto.ahora.y - a.agarre.y.min(h as i32 / 2)) as f32,
            ancho: w,
            alto: h,
        };
        sombra(p, caja, 12.0 * e, pal, e);
        con_borde(p, caja, 12.0 * e, 1.5 * e, pal.primario, pal.menu);
        let cara = RectF {
            x: caja.x + 8.0 * e,
            y: caja.y + 8.0 * e,
            ancho: h - 16.0 * e,
            alto: h - 16.0 * e,
        };
        pintar_cara(p, pg, cara, 6.0 * e, false, pal, e, previas);
        let (_, th) = p.medir_texto(&pg.titulo, 13.0 * e);
        p.texto_linea(
            &pg.titulo,
            cara.x + cara.ancho + 10.0 * e,
            caja.y + (h - th) / 2.0,
            13.0 * e,
            w - h - 14.0 * e,
            pal.texto,
        );
    }
    pintar_aviso(p, v, ancho, alto, pal, e, textos);
    pintar_menu(p, v, &mut zonas, ancho, alto, pal, e);
}

/// **Un cuaderno vacio** (o que ya no esta): el sello grande, lo que pasa y,
/// si se puede, los dos caminos para llenarlo.
fn pintar_vacio(
    p: &Pintor,
    v: &Vista,
    rejilla: Rect,
    pal: &Paleta,
    e: f32,
    textos: &Catalogo,
    zonas: &mut Vec<(Rect, Zona)>,
) {
    let cx = rejilla.x as f32 + rejilla.ancho as f32 / 2.0;
    let mut y = rejilla.y as f32 + (rejilla.alto as f32 * 0.22).max(40.0 * e);
    let radio = 44.0 * e;
    p.circulo((cx, y + radio), radio, pal.sello);
    p.icono(
        if v.perdida {
            &mi::CLOSE
        } else if v.grabacion {
            &mi::MIC
        } else {
            &mi::MENU_BOOK
        },
        RectF {
            x: cx - 22.0 * e,
            y: y + radio - 22.0 * e,
            ancho: 44.0 * e,
            alto: 44.0 * e,
        },
        pal.sobre_sello,
    );
    y += 2.0 * radio + 22.0 * e;
    let (titulo, cuerpo) = if v.perdida {
        (textos.t("carpeta-no-esta"), String::new())
    } else if v.paginas.is_empty() {
        (textos.t("carpeta-vacia-titulo"), textos.t("carpeta-vacia"))
    } else {
        (textos.t("carpeta-sin-resultados"), String::new())
    };
    let (tw, th) = p.medir_texto(&titulo, 18.0 * e);
    let ancho_max = (rejilla.ancho as f32 - 80.0 * e).max(0.0);
    fuerte(
        p,
        &titulo,
        cx - tw.min(ancho_max) / 2.0,
        y,
        18.0 * e,
        ancho_max,
        pal.texto,
    );
    y += th + 10.0 * e;
    if !cuerpo.is_empty() {
        let ancho_texto = (rejilla.ancho as f32 - 120.0 * e).clamp(0.0, 520.0 * e);
        let (w, h) = p.medir_texto_ajustado(&cuerpo, 13.5 * e, ancho_texto);
        p.texto_ajustado(&cuerpo, cx - w / 2.0, y, 13.5 * e, ancho_texto, pal.apagado);
        y += h + 22.0 * e;
    }
    if v.perdida || v.grabacion || !v.paginas.is_empty() {
        return;
    }
    // «Añadir» (el menu entero) y «Documento o archivo…» de un golpe.
    let alto_boton = 40.0 * e;
    let a = (
        &mi::ADD,
        textos.t("carpeta-anadir"),
        Estilo::Lleno,
        Zona::Anadir,
    );
    let b = (
        &mi::ATTACH_FILE,
        textos.t("carpeta-archivo"),
        Estilo::Tonal,
        Zona::ArchivoVacio,
    );
    let (wa, wb) = (ancho_de_boton(p, &a.1, e), ancho_de_boton(p, &b.1, e));
    let mut x = cx - (wa + wb + 12.0 * e) / 2.0;
    for (icono, rotulo, estilo, zona) in [a, b] {
        let w = ancho_de_boton(p, &rotulo, e);
        let caja = RectF {
            x,
            y,
            ancho: w,
            alto: alto_boton,
        };
        let r = a_rect(caja);
        boton(p, caja, icono, &rotulo, estilo, r.contiene(v.raton), pal, e);
        zonas.push((r, zona));
        x += w + 12.0 * e;
    }
}

/// **El aviso de abajo**, como el del movil: lo que acaba de pasar, lo que
/// pasara al soltar lo que se arrastra o que se escriba el titulo.
#[allow(clippy::too_many_arguments)]
fn pintar_aviso(
    p: &Pintor,
    v: &Vista,
    ancho: u32,
    alto: u32,
    pal: &Paleta,
    e: f32,
    textos: &Catalogo,
) {
    let caida_texto = |c: &Caida| -> String {
        let nombre = |id: Option<&str>| {
            id.and_then(|id| v.mensajes.iter().find(|m| m.id == id))
                .map(|m| super::nombre_de_la_fila(m, &v.catalogo))
                .unwrap_or_default()
        };
        let destino = match c {
            Caida::Dentro(k) => nombre(v.paginas.get(*k).map(|p| p.mensaje.id.as_str())),
            Caida::Camino(i) => nombre(v.camino.get(*i).map(|(id, _)| id.as_str())),
            Caida::Hueco { .. } => v.nombre.clone(),
        };
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("carpeta", destino);
        textos.t_args("carpeta-soltar-aqui", &args)
    };
    let texto = if let Some((t, _)) = &v.aviso {
        t.clone()
    } else if v.arrastrando() {
        v.caida
            .as_ref()
            .map(caida_texto)
            .unwrap_or_else(|| textos.t("carpeta-arrastra-pista"))
    } else if v.renombrando.is_some() {
        textos.t("carpeta-escribe-titulo")
    } else if v.nombrando.is_some() {
        textos.t("carpeta-escribe-nombre")
    } else {
        return;
    };
    let tam = 13.0 * e;
    let ancho_max = (ancho as f32 - 48.0 * e).clamp(0.0, 680.0 * e);
    let (w, h) = p.medir_texto(&texto, tam);
    let w = (w + 32.0 * e).min(ancho_max);
    let caja = RectF {
        x: (ancho as f32 - w) / 2.0,
        y: alto as f32 - 24.0 * e - h - 22.0 * e,
        ancho: w,
        alto: h + 22.0 * e,
    };
    sombra(p, caja, 10.0 * e, pal, e);
    p.rellenar_redondeado(caja, 10.0 * e, pal.aviso);
    p.texto_linea(
        &texto,
        caja.x + 16.0 * e,
        caja.y + 11.0 * e,
        tam,
        caja.ancho - 32.0 * e,
        pal.sobre_aviso,
    );
}

/// **El menu abierto**, encima de todo y dentro de la ventana: su titulo,
/// sus apartados («Crear», «Traer») y cada entrada con su icono (o el logo
/// de su formato) y, si la lleva, su segunda linea.
#[allow(clippy::too_many_arguments)]
fn pintar_menu(
    p: &Pintor,
    v: &Vista,
    zonas: &mut Vec<(Rect, Zona)>,
    ancho: u32,
    alto: u32,
    pal: &Paleta,
    e: f32,
) {
    let Some(menu) = &v.menu else {
        return;
    };
    let alto_de = |en: &Entrada| {
        if en.detalle.is_empty() {
            38.0 * e
        } else {
            50.0 * e
        }
    };
    let apartado = 30.0 * e;
    let cabeza = if menu.titulo.is_some() {
        38.0 * e
    } else {
        6.0 * e
    };
    let h = cabeza
        + menu
            .entradas
            .iter()
            .map(|en| alto_de(en) + if en.apartado.is_some() { apartado } else { 0.0 })
            .sum::<f32>()
        + 8.0 * e;
    let w = 330.0 * e;
    let x = (menu.en.x as f32)
        .min(ancho as f32 - w - 8.0 * e)
        .max(8.0 * e);
    let y = (menu.en.y as f32)
        .min(alto as f32 - h - 8.0 * e)
        .max(8.0 * e);
    let caja = RectF {
        x,
        y,
        ancho: w,
        alto: h,
    };
    sombra(p, caja, 14.0 * e, pal, e);
    con_borde(p, caja, 14.0 * e, 1.0 * e, pal.borde, pal.menu);
    zonas.push((a_rect(caja), Zona::Menu));
    if let Some(t) = &menu.titulo {
        fuerte(
            p,
            t,
            x + 16.0 * e,
            y + 12.0 * e,
            13.0 * e,
            w - 32.0 * e,
            pal.texto,
        );
    }
    let mut yy = y + cabeza;
    for (i, en) in menu.entradas.iter().enumerate() {
        if let Some(a) = &en.apartado {
            if i > 0 {
                p.rellenar(
                    RectF {
                        x: x + 12.0 * e,
                        y: yy + 4.0 * e,
                        ancho: w - 24.0 * e,
                        alto: 1.0 * e,
                    },
                    pal.borde,
                );
            }
            p.texto_linea(
                &a.to_uppercase(),
                x + 16.0 * e,
                yy + 11.0 * e,
                11.0 * e,
                w - 32.0 * e,
                pal.primario,
            );
            yy += apartado;
        }
        let fila = alto_de(en);
        let r = RectF {
            x: x + 6.0 * e,
            y: yy,
            ancho: w - 12.0 * e,
            alto: fila,
        };
        let rr = a_rect(r);
        if rr.contiene(v.raton) {
            p.rellenar_redondeado(r, 8.0 * e, pal.tarjeta_sobre);
        }
        let lado = 20.0 * e;
        let icono = RectF {
            x: r.x + 10.0 * e,
            y: r.y + (fila - lado) / 2.0,
            ancho: lado,
            alto: lado,
        };
        match &en.logo {
            Some(n) => super::icono_de_tipo::pintar(p, n, encoger(icono, -2.0 * e)),
            None => p.icono(en.icono, icono, pal.apagado),
        }
        let x_texto = r.x + 42.0 * e;
        let ancho_texto = r.ancho - 50.0 * e;
        if en.detalle.is_empty() {
            let (_, th) = p.medir_texto(&en.texto, 13.5 * e);
            p.texto_linea(
                &en.texto,
                x_texto,
                r.y + (fila - th) / 2.0,
                13.5 * e,
                ancho_texto,
                pal.texto,
            );
        } else {
            p.texto_linea(
                &en.texto,
                x_texto,
                r.y + 7.0 * e,
                13.5 * e,
                ancho_texto,
                pal.texto,
            );
            p.texto_linea(
                &en.detalle,
                x_texto,
                r.y + 27.0 * e,
                11.5 * e,
                ancho_texto,
                pal.apagado,
            );
        }
        zonas.push((rr, Zona::Entrada(i)));
        yy += fila;
    }
}

/// Como esta una pieza al pintarla.
struct Celda<'a> {
    elegida: bool,
    encima: bool,
    arrastrada: bool,
    /// Un subcuaderno donde caeria lo que se arrastra.
    destino: bool,
    renombrando: Option<&'a String>,
    raton: Punto,
    /// En una grabacion no se cambia el orden: es el del tiempo. Filtrando,
    /// tampoco: el puesto que se ve no es el del cuaderno.
    sin_mover: bool,
    /// Lo adjuntado a una clase: la chapa que lo dice.
    insignia: Option<String>,
    /// Si lleva su numero (en un cuaderno; en una grabacion va su minuto).
    numero: bool,
}

/// El fondo y el borde de una pieza segun como esta.
fn fondo_de(c: &Celda<'_>, pal: &Paleta) -> (Color, Color, f32) {
    let (fondo, borde, grosor) = if c.destino {
        (con_alfa(pal.primario, 0.16), pal.primario, 2.0)
    } else if c.elegida {
        (
            if c.encima {
                pal.tarjeta_sobre
            } else {
                pal.tarjeta
            },
            pal.primario,
            2.0,
        )
    } else if c.encima {
        (pal.tarjeta_sobre, pal.borde, 1.0)
    } else {
        (pal.tarjeta, pal.borde, 1.0)
    };
    let borde = if c.insignia.is_some() && !c.destino {
        COLOR_ADJUNTO
    } else {
        borde
    };
    if c.arrastrada {
        (con_alfa(fondo, 0.4), con_alfa(borde, 0.5), grosor)
    } else {
        (fondo, borde, grosor)
    }
}

/// **Una pieza en la lista** (como la lista de Android): su numero, su cara
/// (miniatura, logo o icono), el titulo y debajo el formato y su fecha (o lo
/// que lleva un subcuaderno); al pasar por encima, el asa de arrastrar y su
/// «⋮».
#[allow(clippy::too_many_arguments)]
fn pintar_fila(
    p: &Pintor,
    pg: &PaginaVista,
    k: usize,
    fila: Rect,
    c: Celda<'_>,
    pal: &Paleta,
    e: f32,
    previas: &crate::miniaturas::Miniaturas,
    zonas: &mut Vec<(Rect, Zona)>,
) {
    let caja = rf(fila);
    if c.encima && !c.arrastrada {
        sombra(p, caja, 12.0 * e, pal, e);
    }
    let (fondo, borde, grosor) = fondo_de(&c, pal);
    con_borde(p, caja, 12.0 * e, grosor * e, borde, fondo);
    let mut x = caja.x + 12.0 * e;
    if c.numero {
        let numero = &pg.esquina;
        let (nw, nh) = p.medir_texto(numero, 12.5 * e);
        p.texto(
            numero,
            x + (22.0 * e - nw) / 2.0,
            caja.y + (caja.alto - nh) / 2.0,
            12.5 * e,
            pal.primario,
        );
        x += 28.0 * e;
    }
    let lado = caja.alto - 16.0 * e;
    let cara = RectF {
        x,
        y: caja.y + 8.0 * e,
        ancho: lado,
        alto: lado,
    };
    pintar_cara(p, pg, cara, 8.0 * e, c.arrastrada, pal, e, previas);
    let x_texto = cara.x + cara.ancho + 14.0 * e;
    let derecha = if c.encima || c.elegida {
        84.0 * e
    } else {
        16.0 * e
    };
    let ancho_texto = (caja.x + caja.ancho - x_texto - derecha).max(0.0);
    match c.renombrando {
        Some(escrito) => {
            let campo = RectF {
                x: x_texto - 6.0 * e,
                y: caja.y + 8.0 * e,
                ancho: ancho_texto,
                alto: 26.0 * e,
            };
            con_borde(p, campo, 6.0 * e, 1.5 * e, pal.primario, pal.campo);
            p.texto_linea(
                &format!("{escrito}▏"),
                x_texto,
                caja.y + 12.0 * e,
                13.5 * e,
                ancho_texto - 8.0 * e,
                pal.texto,
            );
        }
        None => fuerte(
            p,
            &pg.titulo,
            x_texto,
            caja.y + 12.0 * e,
            14.0 * e,
            ancho_texto,
            pal.texto,
        ),
    }
    let mut detalle = linea_de_detalle(pg, c.insignia.as_deref());
    if !c.numero && !pg.esquina.is_empty() {
        detalle = if detalle.is_empty() {
            pg.esquina.clone()
        } else {
            format!("{} · {detalle}", pg.esquina)
        };
    }
    p.texto_linea(
        &detalle,
        x_texto,
        caja.y + 34.0 * e,
        12.0 * e,
        ancho_texto,
        pal.apagado,
    );
    if pg.autor.is_some() || pg.hora_sin_comprobar.is_some() {
        super::chapa_de_autor(
            p,
            cara,
            pg.autor.as_deref(),
            pg.hora_sin_comprobar.as_deref(),
            e,
        );
    }
    zonas.push((fila, Zona::Pagina(k)));
    if (c.encima || c.elegida) && !c.arrastrada && c.renombrando.is_none() {
        let cy = caja.y + caja.alto / 2.0;
        let mut x = caja.x + caja.ancho - 26.0 * e;
        // El asa: se coge la fila entera, pero asi se ve que se puede.
        if !c.sin_mover {
            p.icono(
                &mi::DRAG_INDICATOR,
                RectF {
                    x: x - 10.0 * e,
                    y: cy - 10.0 * e,
                    ancho: 20.0 * e,
                    alto: 20.0 * e,
                },
                con_alfa(pal.apagado, 0.8),
            );
            x -= 34.0 * e;
        }
        boton_mas(p, (x, cy), k, pal, c.raton, e, zonas);
    }
}

/// **Una pieza en tarjeta**: arriba su cara (la miniatura de un lienzo, el
/// logo de un archivo o su icono) con su numero en la esquina; debajo el
/// titulo y el formato con su fecha; al pasar por encima, su «⋮».
#[allow(clippy::too_many_arguments)]
fn pintar_tarjeta(
    p: &Pintor,
    pg: &PaginaVista,
    k: usize,
    celda: Rect,
    c: Celda<'_>,
    pal: &Paleta,
    e: f32,
    previas: &crate::miniaturas::Miniaturas,
    zonas: &mut Vec<(Rect, Zona)>,
) {
    let caja = rf(celda);
    if c.encima && !c.arrastrada {
        sombra(p, caja, 14.0 * e, pal, e);
    }
    let (fondo, borde, grosor) = fondo_de(&c, pal);
    con_borde(p, caja, 14.0 * e, grosor * e, borde, fondo);
    let cara = RectF {
        x: caja.x + 8.0 * e,
        y: caja.y + 8.0 * e,
        ancho: caja.ancho - 16.0 * e,
        alto: CELDA_CARA as f32 * e - 8.0 * e,
    };
    pintar_cara(p, pg, cara, 10.0 * e, c.arrastrada, pal, e, previas);
    // En su esquina: el numero de la pagina, o su minuto en la grabacion.
    let numero = &pg.esquina;
    if !numero.is_empty() && !c.arrastrada {
        let (nw, nh) = p.medir_texto(numero, 11.5 * e);
        let chapa = RectF {
            x: cara.x + 8.0 * e,
            y: cara.y + 8.0 * e,
            ancho: (nw + 14.0 * e).max(24.0 * e),
            alto: nh + 6.0 * e,
        };
        p.rellenar_redondeado(chapa, chapa.alto / 2.0, con_alfa(Color::NEGRO, 0.55));
        p.texto(
            numero,
            chapa.x + (chapa.ancho - nw) / 2.0,
            chapa.y + 3.0 * e,
            11.5 * e,
            Color::BLANCO,
        );
    }
    // «Adjunto · no es de la grabacion», abajo, sobre su color.
    if let Some(insignia) = &c.insignia {
        let (iw, ih) = p.medir_texto(insignia, 11.0 * e);
        let ancho_max = cara.ancho - 16.0 * e;
        let chapa = RectF {
            x: cara.x + 8.0 * e,
            y: cara.y + cara.alto - ih - 14.0 * e,
            ancho: (iw + 14.0 * e).min(ancho_max),
            alto: ih + 6.0 * e,
        };
        p.rellenar_redondeado(chapa, chapa.alto / 2.0, COLOR_ADJUNTO);
        p.texto_linea(
            insignia,
            chapa.x + 7.0 * e,
            chapa.y + 3.0 * e,
            11.0 * e,
            chapa.ancho - 14.0 * e,
            Color::BLANCO,
        );
    }
    // De quien es (un colaborador) y si su hora no se comprobo.
    if pg.autor.is_some() || pg.hora_sin_comprobar.is_some() {
        super::chapa_de_autor(
            p,
            cara,
            pg.autor.as_deref(),
            pg.hora_sin_comprobar.as_deref(),
            e,
        );
    }
    zonas.push((celda, Zona::Pagina(k)));
    // El titulo, o lo que se esta escribiendo con su cursor; debajo, el
    // formato y la fecha (o lo que lleva).
    let x_texto = caja.x + 12.0 * e;
    let ancho_texto = caja.ancho - 24.0 * e;
    let y_titulo = cara.y + cara.alto + 10.0 * e;
    match c.renombrando {
        Some(escrito) => {
            let campo = RectF {
                x: caja.x + 6.0 * e,
                y: y_titulo - 4.0 * e,
                ancho: caja.ancho - 12.0 * e,
                alto: 26.0 * e,
            };
            con_borde(p, campo, 6.0 * e, 1.5 * e, pal.primario, pal.campo);
            p.texto_linea(
                &format!("{escrito}▏"),
                x_texto,
                y_titulo,
                13.5 * e,
                ancho_texto,
                pal.texto,
            );
        }
        None => fuerte(
            p,
            &pg.titulo,
            x_texto,
            y_titulo,
            13.5 * e,
            ancho_texto,
            pal.texto,
        ),
    }
    p.texto_linea(
        &linea_de_detalle(pg, None),
        x_texto,
        y_titulo + 22.0 * e,
        12.0 * e,
        ancho_texto,
        pal.apagado,
    );
    if (c.encima || c.elegida) && !c.arrastrada && c.renombrando.is_none() {
        boton_mas(
            p,
            (cara.x + cara.ancho - 21.0 * e, cara.y + 21.0 * e),
            k,
            pal,
            c.raton,
            e,
            zonas,
        );
    }
}

/// **Cambia el nombre del cuaderno `id`** del chat de `dir` por lo que se
/// escribio en su sitio (21-nov-2026, el dueno: «clic derecho, "Cambiar
/// nombre", lo edito ahi mismo y le doy Enter»), con el cerrojo del
/// cuaderno, y avisa al chat. `antes` es el que se ve: si no cambia, nada.
/// Devuelve si se guardo. Lo usan esta ventana y la de todos los cuadernos.
pub(super) fn cambiar_nombre(dir: &std::path::Path, id: &str, antes: &str, escrito: &str) -> bool {
    let Some(nuevo) = pieza::nombre_nuevo(antes, escrito) else {
        return false;
    };
    match cuaderno::cambiar(dir, id, |m| {
        m.nombre = nuevo;
        true
    }) {
        Ok(Some(_)) => {
            super::refrescar();
            true
        }
        Ok(None) => false,
        Err(e) => {
            tracing::warn!(?e, "no se pudo cambiar el nombre del cuaderno");
            false
        }
    }
}

/// **Una pieza en la tarjeta del cuaderno en el chat** que no tiene
/// miniatura (21-nov-2026, el dueno: «arriba salen unos paneles blancos como
/// iconos de archivo genericos; mejor que salgan los logos: si es un PDF, el
/// logo del PDF; JPG, etc.»): el logo de su formato sobre un fondo suave de
/// su color, como `CaraDePieza` del movil; un subcuaderno, su carpeta; lo
/// demas (una nota, un lienzo en blanco), su icono en un circulo de acento.
/// Nunca la hoja blanca con el documento generico.
pub(super) fn pintar_cara_en_la_tarjeta(
    p: &Pintor,
    m: &Mensaje,
    caja: RectF,
    tema: &super::Tema,
    e: f32,
) {
    let radio = 6.0 * e;
    match pieza::cara(m, false) {
        Cara::Logo(nombre) => {
            let (color, _) = super::icono_de_tipo::colores(&nombre);
            p.rellenar_redondeado(caja, radio, tema.papel);
            p.rellenar_redondeado(caja, radio, con_alfa(color, 0.14));
            super::icono_de_tipo::pintar_en_el_centro(p, &nombre, caja, 0.62);
        }
        Cara::Miniatura | Cara::Icono => {
            p.rellenar_redondeado(caja, radio, tema.papel);
            p.rellenar_redondeado(caja, radio, con_alfa(tema.enviar, 0.10));
            let lado = (caja.ancho.min(caja.alto) * 0.56).min(44.0 * e);
            let centro = (caja.x + caja.ancho / 2.0, caja.y + caja.alto / 2.0);
            p.circulo(centro, lado / 2.0, con_alfa(tema.enviar, 0.18));
            let icono = lado * 0.56;
            p.icono(
                icono_de(m),
                RectF {
                    x: centro.0 - icono / 2.0,
                    y: centro.1 - icono / 2.0,
                    ancho: icono,
                    alto: icono,
                },
                tema.enviar,
            );
        }
    }
}

/// **Mete un fichero en un cuaderno**: entra en el chat como si se soltara
/// en el (`adjuntar_con_pie`, el mismo camino de siempre) y en el cuaderno
/// `hacia`, en su sitio. No sale suelto en el chat: esta en el cuaderno.
/// Devuelve el mensaje.
pub(super) fn meter_archivo(
    raiz: &std::path::Path,
    proyecto: &str,
    aparato: &str,
    ruta: &std::path::Path,
    hacia: carpetas::Destino<'_>,
    textos: &Catalogo,
) -> Result<Mensaje> {
    let nombre = ruta
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .context("sin nombre")?;
    let bytes =
        std::fs::read(ruta).with_context(|| format!("no se pudo leer {}", ruta.display()))?;
    let numero = super::siguiente_numero_en(raiz, proyecto)?;
    let m = super::adjuntar_con_pie(raiz, proyecto, aparato, &nombre, &bytes, numero, "", None)?;
    let dir = pindesk_proyecto::almacen::carpeta(raiz, proyecto);
    let r = carpetas::mover_en_disco(
        &dir,
        &m.id,
        None,
        hacia,
        &nombre_de_hoja(&m, textos),
        &textos.t("carpeta-pagina"),
    )?;
    anyhow::ensure!(r != carpetas::Movida::NoPuede, "el cuaderno ya no esta");
    Ok(m)
}

/// **Adjunta un fichero a una clase grabada**: entra en el chat como si se
/// soltara (`adjuntar_con_pie`) y en la carpeta `carpeta` como adjunto, con
/// su nombre. Devuelve ese nombre.
fn adjuntar_a_la_clase(
    raiz: &std::path::Path,
    proyecto: &str,
    aparato: &str,
    carpeta: &str,
    ruta: &std::path::Path,
) -> Result<String> {
    let nombre = ruta
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .context("sin nombre")?;
    let bytes =
        std::fs::read(ruta).with_context(|| format!("no se pudo leer {}", ruta.display()))?;
    let numero = super::siguiente_numero_en(raiz, proyecto)?;
    let m = super::adjuntar_con_pie(raiz, proyecto, aparato, &nombre, &bytes, numero, "", None)?;
    let dir = pindesk_proyecto::almacen::carpeta(raiz, proyecto);
    let titulo = pindesk_docs::sin_extension(&nombre);
    carpetas::cambiar_en_disco(&dir, carpeta, |c| c.adjuntar(&m.id, &titulo))?
        .context("la carpeta ya no esta")?;
    Ok(nombre)
}

/// Las paginas que se ensenan en la tarjeta de la carpeta del chat: los
/// `id` de las primeras, en orden. De una grabacion, sus capturas (la
/// primera es la foto de su tarjeta).
pub(super) fn ids_de_la_tarjeta(m: &Mensaje) -> Option<Vec<String>> {
    let c = Carpeta::de_mensaje(m)?;
    if c.es_grabacion() {
        return Some(c.capturas().map(|p| p.id.clone()).collect());
    }
    Some(c.paginas.iter().map(|p| p.id.clone()).collect())
}

// --- Lo de dentro no sale suelto en el chat ----------------------------------------

/// La marca de lo que esta dentro de una carpeta (ver
/// [`marcar_lo_de_dentro`]). Con guion bajo, como `_soloGaleria`: no es del
/// formato, se rehace cada vez que se lee el chat.
pub(crate) const DENTRO: &str = "_enCarpeta";

/// **Marca lo que esta dentro de alguna carpeta** (de paginas o de una
/// grabacion), que el chat no ensena suelto: lo representa la tarjeta de
/// su carpeta (el usuario, 25-oct-2026: «las paginas de un cuaderno tienen
/// que estar solo dentro de la carpeta»). Se quita de lo que ya no esta en
/// ninguna, que asi vuelve a verse.
pub(crate) fn marcar_lo_de_dentro(mensajes: &mut [Mensaje]) {
    // Con subcuadernos (17-nov-2026), lo que cuelga de una tarjeta a la
    // vista a cualquier profundidad; lo de un circulo llegado de fuera, no
    // (`escondidos_del_chat`): nada desaparece sin su tarjeta.
    let dentro = carpetas::escondidos_del_chat(mensajes);
    for m in mensajes.iter_mut() {
        if dentro.contains(&m.id) {
            m.resto.insert(DENTRO.into(), serde_json::Value::Bool(true));
        } else {
            m.resto.remove(DENTRO);
        }
    }
}

/// Si el mensaje esta dentro de una carpeta (ver [`marcar_lo_de_dentro`]).
pub(crate) fn esta_dentro(m: &Mensaje) -> bool {
    m.resto.get(DENTRO).and_then(|v| v.as_bool()) == Some(true)
}

/// **La clase de la carpeta de una grabacion**: `(id de su nota, 0)`, lo
/// que pide «Estudiar la clase». `None` si no es una grabacion o no tiene
/// nota (solo entraron el video y las capturas).
pub(super) fn clase_de_la_grabacion(m: &Mensaje) -> Option<(String, i64)> {
    grabacion_de(m)
        .filter(|c| !c.voz.is_empty())
        .map(|c| (c.voz, 0))
}

/// La carpeta de un mensaje si es la de una grabacion.
pub(super) fn grabacion_de(m: &Mensaje) -> Option<Carpeta> {
    Carpeta::de_mensaje(m).filter(Carpeta::es_grabacion)
}

/// **Lo que lleva la carpeta de una grabacion**, para quien lo quiera
/// ensenar o compartir: lo grabado (la nota, el video y las capturas, en el
/// orden de la grabacion) y, aparte, lo adjuntado a la clase. Cada uno con
/// su sitio en `mensajes`; lo que ya no esta en el chat se salta.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PiezasDeGrabacion {
    pub voz: Option<usize>,
    pub video: Option<usize>,
    /// `(minuto en ms, posicion)`, por su minuto.
    pub capturas: Vec<(i64, usize)>,
    pub adjuntos: Vec<usize>,
    pub duracion_ms: i64,
}

/// [`PiezasDeGrabacion`] de la carpeta `carpeta` (su mensaje). `None` si no
/// es la de una grabacion.
// Es la puerta para compartir una clase entera (otro trabajo la usa).
#[allow(dead_code)]
pub(crate) fn piezas_de_grabacion(
    carpeta: &Mensaje,
    mensajes: &[Mensaje],
) -> Option<PiezasDeGrabacion> {
    let c = grabacion_de(carpeta)?;
    let donde = |id: &str| {
        (!id.is_empty())
            .then(|| mensajes.iter().position(|m| m.id == id))
            .flatten()
    };
    let mut capturas: Vec<(i64, usize)> = c
        .capturas()
        .filter_map(|p| Some((p.ms.unwrap_or(0), donde(&p.id)?)))
        .collect();
    capturas.sort_by_key(|(ms, _)| *ms);
    Some(PiezasDeGrabacion {
        voz: donde(&c.voz),
        video: donde(&c.video),
        capturas,
        adjuntos: c.adjuntos().filter_map(|p| donde(&p.id)).collect(),
        duracion_ms: c.duracion_ms,
    })
}

/// **El detalle de la fila de una grabacion**: «1:30:00 · 5 capturas».
pub(super) fn detalle_de_grabacion(c: &Carpeta, textos: &Catalogo) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("duracion", super::grabar_clase::minuto(c.duracion_ms));
    args.set("capturas", c.capturas().count() as i64);
    textos.t_args("carpeta-grabacion-detalle", &args)
}

/// Cuantas paginas lleva, para el detalle de su fila en el chat.
pub(super) fn cuantas(m: &Mensaje) -> usize {
    Carpeta::de_mensaje(m).map_or(0, |c| c.len())
}

/// Los nombres que ya estan en uso, para no repetir «Cuaderno» dos veces.
pub(super) fn nombre_libre(base: &str, mensajes: &[Mensaje]) -> String {
    let usados: Vec<&str> = carpetas::carpetas_de(mensajes)
        .into_iter()
        .map(|i| mensajes[i].nombre.trim())
        .collect();
    if !usados.contains(&base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|n| !usados.contains(&n.as_str()))
        .unwrap_or_else(|| base.to_string())
}

/// Lo que deja [`pagina_siguiente`].
pub(crate) struct PaginaNueva {
    /// El mensaje del lienzo nuevo, ya en el chat y en la carpeta.
    pub mensaje: Mensaje,
    pub titulo: String,
    /// Si lleva la plantilla de la ultima pagina (si no, en blanco).
    pub con_plantilla: bool,
}

/// **La pagina siguiente de una carpeta**, sin ventana (la usan la ventana
/// y el asistente): un lienzo nuevo en el chat con la plantilla de la ultima
/// pagina que sea un lienzo, vacia (`hoja_de_plantilla::lienzo_siguiente`),
/// o en blanco si no tiene; con el titulo siguiente («Dia 3» tras «Dia 2»;
/// sin serie, `por_defecto` y su puesto), y metido al final de la carpeta.
pub(crate) fn pagina_siguiente(
    raiz: &std::path::Path,
    proyecto: &str,
    aparato: &str,
    carpeta: &str,
    por_defecto: &str,
) -> std::io::Result<PaginaNueva> {
    let dir = pindesk_proyecto::almacen::carpeta(raiz, proyecto);
    let mensajes = cuaderno::Cuaderno::leer_de(&dir)?.mensajes;
    let mut c = mensajes
        .iter()
        .find(|m| m.id == carpeta)
        .and_then(Carpeta::de_mensaje)
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no hay esa carpeta"))?;
    c.podar(|id| mensajes.iter().any(|m| m.id == id));
    let plantilla = c
        .vivas(&mensajes)
        .into_iter()
        .rev()
        .map(|(i, _)| &mensajes[i])
        .find(|m| m.clase == Some(Clase::Dibujo))
        .and_then(|m| m.referencia.clone())
        .and_then(|r| {
            let texto =
                std::fs::read_to_string(pindesk_proyecto::almacen::lienzo(raiz, proyecto, &r))
                    .ok()?;
            let lienzo = pindesk_motor2d::excalidraw::leer(&texto).ok()?;
            pindesk_motor2d::hoja_de_plantilla::lienzo_siguiente(
                &pindesk_motor2d::excalidraw::a_escena(&lienzo),
            )
        });
    let titulo = c.titulo_siguiente(por_defecto);
    let numero = super::siguiente_numero_en(raiz, proyecto)?;
    let m = super::escribir_lienzo(raiz, proyecto, aparato, numero, Some(&titulo))?;
    if let (Some(escena), Some(r)) = (&plantilla, m.referencia.as_deref()) {
        let lienzo = pindesk_motor2d::excalidraw::con_escena(
            &pindesk_motor2d::excalidraw::Lienzo::vacio(),
            escena,
        );
        std::fs::write(
            pindesk_proyecto::almacen::lienzo(raiz, proyecto, r),
            pindesk_motor2d::excalidraw::escribir(&lienzo),
        )?;
    }
    let _ = super::subir_en_la_lista(raiz, proyecto, m.cuando, &titulo);
    carpetas::cambiar_en_disco(&dir, carpeta, |c| c.anadir(&m.id, &titulo))?;
    tracing::info!(con_plantilla = plantilla.is_some(), titulo = %titulo, "pagina nueva en la carpeta");
    Ok(PaginaNueva {
        mensaje: m,
        titulo,
        con_plantilla: plantilla.is_some(),
    })
}

// --- Lo del asistente: las carpetas por su nombre ---------------------------------

/// **La carpeta del chat que se llama `nombre`**: igual sin tildes ni
/// mayusculas, o si no la que lo lleva dentro. La mas reciente si hay dos.
pub(crate) fn carpeta_por_nombre(mensajes: &[Mensaje], nombre: &str) -> Option<usize> {
    let buscado = super::figuras::plegar(nombre.trim());
    if buscado.is_empty() {
        return None;
    }
    let todas: Vec<usize> = carpetas::carpetas_de(mensajes)
        .into_iter()
        .filter(|&i| !carpetas::es_grabacion(&mensajes[i]))
        .collect();
    let nombre_de = |i: &usize| super::figuras::plegar(mensajes[*i].nombre.trim());
    todas
        .iter()
        .rev()
        .find(|i| nombre_de(i) == buscado)
        .or_else(|| todas.iter().rev().find(|i| nombre_de(i).contains(&buscado)))
        .copied()
}

/// Lo que deja [`anadir_por_nombre`].
pub(crate) struct Anadida {
    pub carpeta: String,
    pub titulo: String,
    pub paginas: usize,
    /// Si la carpeta no existia y se creo.
    pub creada: bool,
    /// Si la pagina ya estaba (entonces no se toco nada).
    pub ya_estaba: bool,
}

/// **Para el asistente**: mete el mensaje `pagina` (su `id`) en la carpeta
/// `nombre` de este chat, al final y con el titulo que le toca; si no hay
/// ninguna carpeta con ese nombre, la crea. Sin ventana: escribe el cuaderno
/// y avisa al chat.
pub(crate) fn anadir_por_nombre(
    raiz: &std::path::Path,
    proyecto: &str,
    aparato: &str,
    nombre: &str,
    pagina: &str,
    por_defecto: &str,
) -> std::io::Result<Anadida> {
    let dir = pindesk_proyecto::almacen::carpeta(raiz, proyecto);
    let mensajes = cuaderno::Cuaderno::leer_de(&dir)?.mensajes;
    let Some(m) = mensajes.iter().find(|m| m.id == pagina) else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "esa pagina no esta en el chat",
        ));
    };
    let (id, creada) = match carpeta_por_nombre(&mensajes, nombre) {
        Some(i) => (mensajes[i].id.clone(), false),
        None => (
            crear_en_disco(raiz, proyecto, aparato, nombre, &mensajes)?,
            true,
        ),
    };
    // «Lienzo», el de serie de un lienzo nuevo (21-nov-2026), tampoco.
    let nombre_de_la_pagina = if m.nombre.ends_with(".excalidraw")
        || (m.clase == Some(Clase::Dibujo)
            && pindesk_proyecto::cuaderno::es_nombre_de_serie_del_lienzo(
                &m.nombre,
                m.referencia.as_deref(),
            )) {
        String::new()
    } else {
        pindesk_docs::sin_extension(m.nombre.trim())
    };
    let (mut titulo, mut ya_estaba) = (String::new(), false);
    let c = carpetas::cambiar_en_disco(&dir, &id, |c| {
        if let Some(i) = c.posicion(pagina) {
            ya_estaba = true;
            titulo = c.paginas[i].titulo.clone();
            return false;
        }
        titulo = c.titulo_al_anadir(&nombre_de_la_pagina, por_defecto);
        c.anadir(pagina, &titulo)
    })?
    .ok_or_else(|| std::io::Error::other("la carpeta no se entiende"))?;
    super::refrescar();
    let carpeta = cuaderno::Cuaderno::leer_de(&dir)?
        .mensajes
        .into_iter()
        .find(|m| m.id == id)
        .map_or_else(|| nombre.trim().to_string(), |m| m.nombre);
    Ok(Anadida {
        carpeta,
        titulo,
        paginas: c.len(),
        creada,
        ya_estaba,
    })
}

/// **Una carpeta vacia al final del chat**, sin ventana: escribe su mensaje
/// en el cuaderno y devuelve su `id`. `mensajes` son los del chat, para que
/// el `id` no repita el de otro.
fn crear_en_disco(
    raiz: &std::path::Path,
    proyecto: &str,
    aparato: &str,
    nombre: &str,
    mensajes: &[Mensaje],
) -> std::io::Result<String> {
    let numero = super::siguiente_numero_en(raiz, proyecto)?;
    // El id es el milisegundo: el lienzo recien hecho puede ser del mismo
    // (lo vio la CI) y entonces la carpeta seria el lienzo.
    let mut cuando = pindesk_shell::entorno::ahora_utc_ms();
    while mensajes.iter().any(|m| m.id == cuando.to_string()) {
        cuando += 1;
    }
    let nueva = carpetas::mensaje_nuevo(
        nombre,
        &cuaderno::Sello {
            cuando,
            numero,
            aparato: aparato.to_string(),
            proyecto: proyecto.to_string(),
        },
    );
    cuaderno::anadir(&pindesk_proyecto::almacen::carpeta(raiz, proyecto), &nueva)?;
    let _ = super::subir_en_la_lista(raiz, proyecto, nueva.cuando, &nueva.nombre);
    Ok(nueva.id)
}

/// **Para Flow** (`p carpeta`): una carpeta nueva llamada `nombre` (o
/// `de_serie`, «Cuaderno 2» si ya hay un «Cuaderno»), sin abrir el chat.
/// Devuelve su `id` y el nombre que se le puso.
pub(crate) fn crear_por_nombre(
    raiz: &std::path::Path,
    proyecto: &str,
    aparato: &str,
    nombre: &str,
    de_serie: &str,
) -> std::io::Result<(String, String)> {
    let dir = pindesk_proyecto::almacen::carpeta(raiz, proyecto);
    let mensajes = match cuaderno::Cuaderno::leer_de(&dir) {
        Ok(c) => c.mensajes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    let base = match nombre.trim() {
        "" => de_serie,
        n => n,
    };
    let nombre = nombre_libre(base, &mensajes);
    let id = crear_en_disco(raiz, proyecto, aparato, &nombre, &mensajes)?;
    super::refrescar();
    Ok((id, nombre))
}

// --- Lo del chat: crear una carpeta y anadirle paginas ----------------------------

/// Si el mensaje se ofrece para «Añadir a carpeta…»: lo que es una pagina
/// (`carpeta_de_paginas::puede_ir`) y se ve en el chat (no las paginas del
/// PDF que solo salen en la galeria).
pub(super) fn se_ofrece(m: &Mensaje) -> bool {
    // Cualquier cosa, tambien otro cuaderno (17-nov-2026, como Android).
    carpetas::puede_meterse(m) && !crate::pdf_en_chat::solo_galeria(m)
}

/// **Una carpeta nueva al final del chat**, con `primera` dentro si se da
/// («Nueva carpeta con esta pagina»), y con el nombre a medio escribir en la
/// barra de renombrar, como un lienzo recien hecho espera que se dibuje.
pub(super) fn crear(
    ubicacion: &Ubicacion,
    a: &mut super::Abierto,
    identidad: &str,
    textos: &Catalogo,
    primera: Option<usize>,
) -> super::Efecto {
    let nombre = nombre_libre(&textos.t("carpeta-nombre-de-serie"), &a.mensajes);
    let numero = a.mensajes.iter().map(|m| m.numero).max().unwrap_or(0) + 1;
    // El id es el milisegundo: que no sea el de otro mensaje.
    let mut cuando = pindesk_shell::entorno::ahora_utc_ms();
    while a.mensajes.iter().any(|m| m.id == cuando.to_string()) {
        cuando += 1;
    }
    let mut m = carpetas::mensaje_nuevo(
        &nombre,
        &cuaderno::Sello {
            cuando,
            numero,
            aparato: identidad.to_string(),
            proyecto: a.ficha.id.clone(),
        },
    );
    if let Some(pagina) = primera
        .and_then(|i| a.mensajes.get(i))
        .filter(|p| se_ofrece(p))
    {
        let mut c = Carpeta::default();
        // Una hoja, con la serie («Pagina 1»); lo demas, con su nombre.
        let titulo = if carpetas::es_hoja(pagina) {
            c.titulo_al_anadir(&nombre_de_hoja(pagina, textos), &textos.t("carpeta-pagina"))
        } else {
            String::new()
        };
        c.anadir(&pagina.id, &titulo);
        m.texto = c.escribir();
    }
    let dir = pindesk_proyecto::almacen::carpeta(ubicacion.raiz(), &a.ficha.id);
    if let Err(e) = cuaderno::anadir(&dir, &m) {
        tracing::warn!(?e, "no se pudo crear la carpeta");
        return super::Efecto::Aviso(textos.t("chat-no-se-pudo"));
    }
    a.vistas.push(super::leer_vista(ubicacion, &a.ficha.id, &m));
    a.ficha.tocado = m.cuando;
    a.ficha.resumen = nombre.clone();
    a.mensajes.push(m);
    marcar_lo_de_dentro(&mut a.mensajes);
    a.recolocar();
    let _ = super::subir_en_la_lista(
        ubicacion.raiz(),
        &a.ficha.id,
        a.ficha.tocado,
        &a.ficha.resumen,
    );
    // El nombre, ya escrito y listo para cambiarlo: «Cuaderno» no dice nada.
    a.renombrando_mensaje = Some((
        a.mensajes.len() - 1,
        super::redaccion::CajaLinea::con_texto(&nombre),
    ));
    a.describiendo = false;
    a.scroll = None;
    super::Efecto::Cambio
}

/// El nombre con el que entra una hoja: el suyo si se lo pusieron, y si no
/// nada (entonces cuenta la serie o «Pagina N»). «Lienzo» o
/// `<id>.excalidraw` no le dicen nada a nadie en un cuaderno.
pub(super) fn nombre_de_hoja(m: &Mensaje, textos: &Catalogo) -> String {
    let n = super::nombre_de_la_fila(m, textos);
    let de_serie = n == textos.t("chat-lienzo") || n.ends_with(".excalidraw");
    if de_serie {
        String::new()
    } else {
        pindesk_docs::sin_extension(&n)
    }
}

/// **El nombre de un cuaderno con su camino** («Obra › Planos»).
pub(super) fn con_su_camino(mensajes: &[Mensaje], i: usize, textos: &Catalogo) -> String {
    carpetas::ruta_de(&mensajes[i].id, mensajes)
        .into_iter()
        .map(|j| super::nombre_de_la_fila(&mensajes[j], textos))
        .collect::<Vec<_>>()
        .join(" › ")
}

/// **El menu de «Añadir a cuaderno…»** (17-nov-2026, como Android): los
/// cuadernos del chat donde puede ir el mensaje, con su camino («Obra ›
/// Planos») —en el que ya esta, marcado— y uno nuevo con esto.
pub(super) fn menu_de_anadir(
    a: &super::Abierto,
    i: usize,
    textos: &Catalogo,
) -> Vec<super::EntradaMenu> {
    let Some(m) = a.mensajes.get(i) else {
        return Vec::new();
    };
    let mut v: Vec<super::EntradaMenu> = carpetas::carpetas_de(&a.mensajes)
        .into_iter()
        .filter(|&j| carpetas::puede_ir_en(m, &a.mensajes[j], &a.mensajes))
        .map(|j| {
            let c = Carpeta::de_mensaje(&a.mensajes[j]);
            let ya = c.as_ref().is_some_and(|c| c.contiene(&m.id));
            let de_clase = c.as_ref().is_some_and(Carpeta::es_grabacion);
            super::entrada(
                Some(if ya {
                    &mi::CHECK_BOX
                } else if de_clase {
                    &mi::MIC
                } else {
                    &mi::MENU_BOOK
                }),
                con_su_camino(&a.mensajes, j, textos),
                super::Accion::AnadirACarpetaDe(i, a.mensajes[j].id.clone()),
            )
        })
        .collect();
    v.push(
        super::entrada(
            Some(&mi::ADD),
            textos.t("carpeta-nueva-con"),
            super::Accion::NuevaCarpetaCon(i),
        )
        .separada(),
    );
    v
}

/// **«Añadir a cuaderno…» de lo marcado en el chat** (varias cosas a la vez,
/// de cualquier tipo): los cuadernos donde puede ir todo, y uno nuevo.
pub(super) fn menu_de_marcados(a: &super::Abierto, textos: &Catalogo) -> Vec<super::EntradaMenu> {
    let marcados: Vec<&Mensaje> = a
        .mensajes
        .iter()
        .filter(|m| a.marcados.contains(&m.id) && se_ofrece(m))
        .collect();
    if marcados.is_empty() {
        return Vec::new();
    }
    let mut v: Vec<super::EntradaMenu> = carpetas::carpetas_de(&a.mensajes)
        .into_iter()
        .filter(|&j| {
            marcados
                .iter()
                .all(|m| carpetas::puede_ir_en(m, &a.mensajes[j], &a.mensajes))
        })
        .map(|j| {
            super::entrada(
                Some(&mi::MENU_BOOK),
                con_su_camino(&a.mensajes, j, textos),
                super::Accion::MeterMarcadosEn(a.mensajes[j].id.clone()),
            )
        })
        .collect();
    v.push(
        super::entrada(
            Some(&mi::ADD),
            textos.t("carpeta-nuevo-con-esto"),
            super::Accion::NuevaCarpetaConMarcados,
        )
        .separada(),
    );
    v
}

/// **Mete lo marcado en el cuaderno `carpeta`**, en su orden. Dice cuantos
/// entraron.
pub(super) fn meter_marcados(
    ubicacion: &Ubicacion,
    a: &mut super::Abierto,
    carpeta: &str,
    textos: &Catalogo,
) -> super::Efecto {
    let mut indices: Vec<usize> = (0..a.mensajes.len())
        .filter(|&i| a.marcados.contains(&a.mensajes[i].id) && se_ofrece(&a.mensajes[i]))
        .collect();
    indices.sort_by_key(|&i| a.mensajes[i].cuando);
    let mut ultimo = super::Efecto::Nada;
    for i in indices {
        ultimo = anadir(ubicacion, a, i, carpeta, textos);
    }
    a.marcados.clear();
    ultimo
}

/// **Un cuaderno nuevo con lo marcado dentro**: el primero lo crea y los
/// demas entran detras.
pub(super) fn nuevo_con_marcados(
    ubicacion: &Ubicacion,
    a: &mut super::Abierto,
    identidad: &str,
    textos: &Catalogo,
) -> super::Efecto {
    let mut indices: Vec<usize> = (0..a.mensajes.len())
        .filter(|&i| a.marcados.contains(&a.mensajes[i].id) && se_ofrece(&a.mensajes[i]))
        .collect();
    indices.sort_by_key(|&i| a.mensajes[i].cuando);
    let Some((&primero, resto)) = indices.split_first() else {
        return super::Efecto::Nada;
    };
    let ids: Vec<String> = resto.iter().map(|&i| a.mensajes[i].id.clone()).collect();
    let hecho = crear(ubicacion, a, identidad, textos, Some(primero));
    if let Some(nueva) = a.mensajes.last().map(|m| m.id.clone()) {
        for id in ids {
            if let Some(i) = a.mensajes.iter().position(|m| m.id == id) {
                let _ = anadir(ubicacion, a, i, &nueva, textos);
            }
        }
    }
    a.marcados.clear();
    hecho
}

/// **«Sacar del cuaderno»** de un mensaje que esta en alguno (se ve al
/// buscar o al ir a el desde su cuaderno): vuelve a verse suelto en el chat.
pub(super) fn sacar_de_todas(
    ubicacion: &Ubicacion,
    a: &mut super::Abierto,
    i: usize,
    textos: &Catalogo,
) -> super::Efecto {
    let Some(id) = a.mensajes.get(i).map(|m| m.id.clone()) else {
        return super::Efecto::Nada;
    };
    let dir = pindesk_proyecto::almacen::carpeta(ubicacion.raiz(), &a.ficha.id);
    match carpetas::sacar_de_todas(&dir, &id) {
        Ok(0) => super::Efecto::Nada,
        Ok(_) => {
            for k in carpetas::donde_esta(&id, &a.mensajes) {
                if let Some(mut c) = Carpeta::de_mensaje(&a.mensajes[k])
                    && c.quitar(&id)
                {
                    a.mensajes[k].texto = c.escribir();
                    if let Some(v) = a.vistas.get_mut(k) {
                        *v = super::leer_vista(ubicacion, &a.ficha.id, &a.mensajes[k]);
                    }
                }
            }
            marcar_lo_de_dentro(&mut a.mensajes);
            a.recolocar();
            super::Efecto::Aviso(textos.t("carpeta-sacado"))
        }
        Err(e) => {
            tracing::warn!(?e, "no se pudo sacar del cuaderno");
            super::Efecto::Aviso(textos.t("chat-no-se-pudo"))
        }
    }
}

/// **Mete el mensaje `i` en el cuaderno `carpeta`** (el `id` de su mensaje),
/// al final: una hoja con el titulo que le toca («Dia 3» si el cuaderno
/// lleva una serie), lo demas con su nombre; otro cuaderno, como
/// subcuaderno (sin circulos); en una grabacion, como adjunto a la clase.
/// Dice como entro, o que ya estaba.
pub(super) fn anadir(
    ubicacion: &Ubicacion,
    a: &mut super::Abierto,
    i: usize,
    carpeta: &str,
    textos: &Catalogo,
) -> super::Efecto {
    let Some(m) = a.mensajes.get(i).filter(|m| se_ofrece(m)).cloned() else {
        return super::Efecto::Nada;
    };
    let Some(k) = a.mensajes.iter().position(|x| x.id == carpeta) else {
        return super::Efecto::Aviso(textos.t("carpeta-no-esta"));
    };
    if !carpetas::puede_ir_en(&m, &a.mensajes[k], &a.mensajes) {
        return super::Efecto::Aviso(textos.t("carpeta-no-puede"));
    }
    let nombre_carpeta = super::nombre_de_la_fila(&a.mensajes[k], textos);
    let dir = pindesk_proyecto::almacen::carpeta(ubicacion.raiz(), &a.ficha.id);
    let nombre = nombre_de_hoja(&m, textos);
    let por_defecto = textos.t("carpeta-pagina");
    let destino = carpetas::Destino {
        carpeta,
        antes_de: None,
    };
    let hecho = carpetas::mover_en_disco(&dir, &m.id, None, destino, &nombre, &por_defecto);
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("carpeta", nombre_carpeta);
    match hecho {
        Ok(r) => {
            // La tarjeta del cuaderno, al dia sin releer todo el chat: lo
            // mismo en memoria que lo que se escribio.
            if matches!(r, carpetas::Movida::Puesta(_)) {
                carpetas::mover_entre(&mut a.mensajes, &m.id, None, destino, &nombre, &por_defecto);
                if let Some(v) = a.vistas.get_mut(k) {
                    *v = super::leer_vista(ubicacion, &a.ficha.id, &a.mensajes[k]);
                }
            }
            // Y la pieza se va del chat: ahora vive en el cuaderno.
            marcar_lo_de_dentro(&mut a.mensajes);
            a.recolocar();
            match r {
                carpetas::Movida::Puesta(t) if !t.is_empty() => {
                    args.set("titulo", t);
                    super::Efecto::Aviso(textos.t_args("carpeta-anadida", &args))
                }
                carpetas::Movida::Puesta(_) => {
                    super::Efecto::Aviso(textos.t_args("carpeta-metido", &args))
                }
                carpetas::Movida::YaEstaba => {
                    super::Efecto::Aviso(textos.t_args("carpeta-ya-estaba", &args))
                }
                carpetas::Movida::NoPuede => super::Efecto::Aviso(textos.t("carpeta-no-esta")),
            }
        }
        Err(e) => {
            tracing::warn!(?e, "no se pudo anadir a la carpeta");
            super::Efecto::Aviso(textos.t("chat-no-se-pudo"))
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_proyecto::cuaderno::Sello;

    fn sello(n: i64) -> Sello {
        Sello {
            cuando: 1_000 + n,
            numero: n,
            aparato: "K7Q2".into(),
            proyecto: "p".into(),
        }
    }

    #[test]
    fn el_nombre_de_una_carpeta_nueva_no_se_repite() {
        let mut mensajes = vec![carpetas::mensaje_nuevo("Cuaderno", &sello(1))];
        assert_eq!(nombre_libre("Cuaderno", &mensajes), "Cuaderno 2");
        mensajes.push(carpetas::mensaje_nuevo("Cuaderno 2", &sello(2)));
        assert_eq!(nombre_libre("Cuaderno", &mensajes), "Cuaderno 3");
        // Caso negativo: sin carpetas con ese nombre, el de siempre.
        assert_eq!(nombre_libre("Diario", &mensajes), "Diario");
    }

    /// «Nueva pagina»: el Dia 2 nace con la plantilla del Dia 1, vacia, y
    /// entra al final de la carpeta; sin plantilla, en blanco.
    #[test]
    fn la_pagina_siguiente_repite_la_plantilla_vacia_con_el_titulo_siguiente() {
        let raiz = std::env::temp_dir().join(format!("pixpin-carpeta-sig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let dir = pindesk_proyecto::almacen::carpeta(&raiz, "p");
        std::fs::create_dir_all(&dir).unwrap();
        // El Dia 1: un lienzo con el diario de serie y algo escrito encima.
        let dia1 = super::super::escribir_lienzo(&raiz, "p", "PC", 1, Some("Día 1")).unwrap();
        let f = pindesk_motor2d::figuras_de_serie::catalogo()
            .into_iter()
            .find(|f| f.id == "serie-diario")
            .unwrap();
        let mut escena = pindesk_motor2d::Escena::nueva();
        let (w, h) = f.tamano();
        pindesk_motor2d::biblioteca::estampar_en_escena(
            &mut escena,
            &f,
            pindesk_motor2d::vector::Punto2::nuevo(w / 2.0, h / 2.0),
        );
        escena.anadir(pindesk_motor2d::Elemento {
            x: 100.0,
            y: 300.0,
            ancho: 50.0,
            alto: 20.0,
            figura: pindesk_motor2d::Figura::Rectangulo,
            ..Default::default()
        });
        let ruta =
            pindesk_proyecto::almacen::lienzo(&raiz, "p", dia1.referencia.as_deref().unwrap());
        let l = pindesk_motor2d::excalidraw::con_escena(
            &pindesk_motor2d::excalidraw::Lienzo::vacio(),
            &escena,
        );
        std::fs::write(&ruta, pindesk_motor2d::excalidraw::escribir(&l)).unwrap();
        let mut carpeta = carpetas::mensaje_nuevo("Diario", &sello(2));
        carpeta.id = "carpeta".into();
        let mut c = Carpeta::default();
        c.anadir(&dia1.id, "Día 1");
        carpeta.texto = c.escribir();
        cuaderno::anadir(&dir, &carpeta).unwrap();
        // El id de un lienzo es su hora: que el nuevo no nazca en el mismo
        // milisegundo que el Dia 1.
        std::thread::sleep(std::time::Duration::from_millis(3));

        let n = pagina_siguiente(&raiz, "p", "PC", "carpeta", "Página").unwrap();
        assert_eq!(n.titulo, "Día 2");
        assert!(n.con_plantilla);
        assert_eq!(
            n.mensaje.nombre, "Día 2",
            "el lienzo se llama como su pagina"
        );
        // El lienzo nuevo: solo la plantilla, sin lo escrito.
        let texto = std::fs::read_to_string(pindesk_proyecto::almacen::lienzo(
            &raiz,
            "p",
            n.mensaje.referencia.as_deref().unwrap(),
        ))
        .unwrap();
        let nueva = pindesk_motor2d::excalidraw::a_escena(
            &pindesk_motor2d::excalidraw::leer(&texto).unwrap(),
        );
        assert_eq!(
            nueva.cuantos_visibles(),
            f.elementos.iter().filter(|e| !e.borrado).count()
        );
        // Y la carpeta, con las dos en orden.
        let leida = cuaderno::Cuaderno::leer_de(&dir).unwrap();
        let c = leida
            .mensajes
            .iter()
            .find(|m| m.id == "carpeta")
            .and_then(Carpeta::de_mensaje)
            .unwrap();
        let titulos: Vec<&str> = c.paginas.iter().map(|p| p.titulo.as_str()).collect();
        assert_eq!(titulos, ["Día 1", "Día 2"]);

        // Caso negativo: una carpeta que no esta es un error, y no crea nada.
        let antes = cuaderno::Cuaderno::leer_de(&dir).unwrap().mensajes.len();
        assert!(pagina_siguiente(&raiz, "p", "PC", "no-esta", "Página").is_err());
        assert_eq!(
            cuaderno::Cuaderno::leer_de(&dir).unwrap().mensajes.len(),
            antes
        );
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn la_tarjeta_y_el_detalle_salen_del_documento() {
        let mut m = carpetas::mensaje_nuevo("Diario", &sello(1));
        assert_eq!(cuantas(&m), 0);
        assert_eq!(ids_de_la_tarjeta(&m), Some(Vec::new()));
        let mut c = Carpeta::default();
        c.anadir("a", "Día 1");
        c.anadir("b", "Día 2");
        m.texto = c.escribir();
        assert_eq!(cuantas(&m), 2);
        assert_eq!(ids_de_la_tarjeta(&m), Some(vec!["a".into(), "b".into()]));
        // Caso negativo: una nota no es una carpeta.
        let nota = Mensaje::nota("x", &sello(2));
        assert_eq!(cuantas(&nota), 0);
        assert!(ids_de_la_tarjeta(&nota).is_none());
    }

    /// Un fichero soltado en un cuaderno (17-nov-2026): entra en el chat
    /// como adjunto y en el cuaderno en su sitio, sin titulo (no es una
    /// hoja); en un subcuaderno de dentro, tambien.
    #[test]
    fn un_fichero_soltado_entra_en_el_chat_y_en_su_sitio_del_cuaderno() {
        let raiz =
            std::env::temp_dir().join(format!("pixpin-carpeta-soltar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let dir = pindesk_proyecto::almacen::carpeta(&raiz, "p");
        std::fs::create_dir_all(&dir).unwrap();
        let mut obra = carpetas::mensaje_nuevo("Obra", &sello(1));
        obra.id = "obra".into();
        let mut c = Carpeta::default();
        c.anadir("a", "Día 1");
        obra.texto = c.escribir();
        let mut a = Mensaje::nota("a", &sello(2));
        a.id = "a".into();
        cuaderno::anadir(&dir, &a).unwrap();
        cuaderno::anadir(&dir, &obra).unwrap();
        let fichero = raiz.join("Memoria.pdf");
        std::fs::write(&fichero, b"%PDF-1.4\n").unwrap();
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let m = meter_archivo(
            &raiz,
            "p",
            "PC",
            &fichero,
            carpetas::Destino {
                carpeta: "obra",
                antes_de: Some("a"),
            },
            &textos,
        )
        .unwrap();
        let leidos = cuaderno::Cuaderno::leer_de(&dir).unwrap().mensajes;
        let c = leidos
            .iter()
            .find(|x| x.id == "obra")
            .and_then(Carpeta::de_mensaje)
            .unwrap();
        let ids: Vec<&str> = c.paginas.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, [m.id.as_str(), "a"], "delante de donde se solto");
        assert_eq!(c.paginas[0].titulo, "", "un documento entra con su nombre");
        // Caso negativo: un cuaderno que no esta no se lleva nada.
        let otro = raiz.join("Otro.pdf");
        std::fs::write(&otro, b"%PDF-1.4\n").unwrap();
        let destino = carpetas::Destino {
            carpeta: "no-esta",
            antes_de: None,
        };
        assert!(meter_archivo(&raiz, "p", "PC", &otro, destino, &textos).is_err());
        let _ = std::fs::remove_dir_all(raiz);
    }

    #[test]
    fn el_icono_de_una_pagina_sin_miniatura_dice_lo_que_es() {
        let m = |c: Clase| Mensaje {
            clase: Some(c),
            ..Default::default()
        };
        // Los iconos son `const`: se comparan por lo que dibujan, no por su
        // direccion (en Windows cada uso puede ser una copia).
        let igual = |a: &Icono, b: &Icono| {
            a.vista == b.vista
                && a.trazos.len() == b.trazos.len()
                && format!("{:?}", a.trazos) == format!("{:?}", b.trazos)
        };
        assert!(igual(icono_de(&m(Clase::Dibujo)), &mi::DRAW));
        assert!(igual(icono_de(&m(Clase::Imagen)), &mi::IMAGE));
        assert!(igual(icono_de(&m(Clase::Archivo)), &mi::DESCRIPTION));
        // Un subcuaderno, con la carpeta.
        assert!(igual(
            icono_de(&carpetas::mensaje_nuevo("Planos", &sello(3))),
            &mi::FOLDER
        ));
        assert!(!igual(icono_de(&m(Clase::Dibujo)), &mi::IMAGE));
    }
}
