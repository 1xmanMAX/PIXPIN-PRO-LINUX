//! **El panel lateral del chat** (25-nov-2026, como PinDesk Android 0.256:
//! «los tres puntos pasan a ser el boton de un panel con los chats, los
//! cuadernos, las clases grabadas y las reuniones, y se puede soltar ahi lo
//! que se arrastra»).
//!
//! En Windows el panel es **el cajon de dentro de la ventana del chat**
//! (`cajon_lateral`, 29-nov-2026; antes salia del borde de la pantalla como
//! la barra de soltar), que abre su boton de la cabecera (junto a la lupa;
//! los tres puntos se fueron y su menu esta dentro del panel). Lleva un
//! buscador, las acciones del chat y, por este orden, **Cuadernos**,
//! **Clases grabadas** y **Reuniones**, lo mas reciente arriba: en «Mensajes
//! guardados» (la universal) los de todos los chats; dentro de otro chat
//! solo los suyos, sin su nombre debajo (Android afb3ef4d, 29-nov-2026).
//! **Los chats no** (el dueno: «todo menos la lista de chats»).
//! Pulsar un cuaderno abre su ventana.
//!
//! **Ya no se suelta nada aqui** (29-nov-2026): la barra de soltar del borde
//! de la pantalla, que salia al arrastrar una burbuja o ficheros del
//! Explorador con estas secciones y los chats como destinos, se fue (el
//! dueno: «arrastro para mandarlo a otra aplicacion, no para ordenarlo
//! dentro de PinDesk»). Lo de un chat se mete en un cuaderno con «Añadir a
//! cuaderno…» o soltandolo en su tarjeta del hilo (`llevar_al_cuaderno`).
//!
//! Lo que se decide sin ventana (las secciones, el orden, el buscador) esta
//! en `pindesk_ui::panel_del_chat`, con sus pruebas. Aqui, **el indice** de
//! los cuadernos de los otros chats, leido en su hilo (son todos los
//! cuadernos del disco: no puede congelar el chat) y **las filas** que
//! ensena el panel.
//!
//! Los cuadernos del chat abierto salen de lo que ya esta en memoria (con su
//! camino, «Obra › Planos»); los de los demas, del indice (solo los que no cuelgan de otro,
//! como «Cuadernos» de Funciones). Respeta el catalogo de la edicion: los
//! chats y los cuadernos van con `chats`; las clases y las reuniones, con
//! `grabar`.

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use pindesk_proyecto::carpeta_de_paginas::{self as cp, Carpeta};
use pindesk_proyecto::cuaderno::{self, Mensaje};
use pindesk_proyecto::{almacen, pieza_de_cuaderno};
use pindesk_render::icono::Icono;
use pindesk_store::{Catalogo, Ubicacion};
use pindesk_ui::panel_del_chat::{self as puro, Elemento, Tipo};

use super::{Abierto, carpetas, mi};

/// Cuantas piezas lleva cada cuaderno a su derecha, con el logo de su
/// formato.
const CARAS: usize = 3;
/// Lo que vale el indice antes de volver a leerlo al abrir el panel.
const FRESCO: Duration = Duration::from_secs(10);

// --- El indice de los otros chats --------------------------------------------

/// Un cuaderno de otro chat, como se leyo en el hilo del indice.
#[derive(Debug, Clone)]
pub(super) struct DeOtro {
    pub proyecto: String,
    /// El mensaje del cuaderno.
    pub mensaje: Mensaje,
    pub carpeta: Carpeta,
    /// Lo que lleva (lo que aun esta en el chat).
    pub piezas: usize,
    /// Si es una grabacion que lleva lo de una reunion (`cp::es_reunion`).
    pub reunion: bool,
    pub caras: Vec<Cara>,
}

/// **Los cuadernos de todos los chats**, leidos en su hilo. Se piden la
/// primera vez que hace falta y otra vez si ya tienen sus segundos.
#[derive(Default)]
pub(super) struct Indice {
    pub cuadernos: Vec<DeOtro>,
    /// Sube cada vez que llega uno nuevo: el panel sabe que rehacer.
    pub version: u64,
    leido: Option<Instant>,
    llegando: Option<Receiver<Vec<DeOtro>>>,
}

impl Indice {
    /// Lo pide si no lo tiene o tiene ya sus segundos (`siempre`: aunque
    /// sea fresco, tras cambiar algo de otro chat). Despierta a la ventana
    /// `hwnd` al acabar.
    pub(super) fn pedir(&mut self, raiz: &std::path::Path, hwnd: isize, siempre: bool) {
        if self.llegando.is_some() {
            return;
        }
        if !siempre && self.leido.is_some_and(|t| t.elapsed() < FRESCO) {
            return;
        }
        let (tx, rx) = channel();
        let raiz = raiz.to_path_buf();
        let lanzado = std::thread::Builder::new()
            .name("panel-del-chat".into())
            .spawn(move || {
                let _ = tx.send(leer_todo(&raiz));
                pindesk_shell::overlay::despertar(hwnd);
            });
        match lanzado {
            Ok(_) => {
                self.llegando = Some(rx);
                self.leido = Some(Instant::now());
            }
            Err(e) => tracing::warn!(?e, "no se pudo lanzar el hilo del panel"),
        }
    }

    /// Recoge lo leido, si ya llego. Devuelve si cambio.
    pub(super) fn recoger(&mut self) -> bool {
        let Some(rx) = &self.llegando else {
            return false;
        };
        match rx.try_recv() {
            Ok(v) => {
                self.cuadernos = v;
                self.version += 1;
                self.llegando = None;
                true
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.llegando = None;
                false
            }
        }
    }
}

/// Lee los cuadernos de todos los chats del indice (los que no cuelgan de
/// otro), con lo que hace falta para pintarlos.
fn leer_todo(raiz: &std::path::Path) -> Vec<DeOtro> {
    let indice = almacen::Indice::leer(raiz);
    let mut v = Vec::new();
    for f in indice.ordenadas() {
        let dir = almacen::carpeta(raiz, &f.id);
        let Ok(c) = cuaderno::Cuaderno::leer_de(&dir) else {
            continue;
        };
        let mensajes = c.mensajes;
        for d in pieza_de_cuaderno::cuadernos_de(&f.id, &mensajes) {
            let m = &mensajes[d.indice];
            let Some(carpeta) = Carpeta::de_mensaje(m) else {
                continue;
            };
            let caras = caras_de(m, &mensajes);
            v.push(DeOtro {
                proyecto: f.id.clone(),
                reunion: d.grabacion && cp::es_reunion(m, &mensajes),
                mensaje: m.clone(),
                carpeta,
                piezas: d.piezas,
                caras,
            });
        }
    }
    v
}

/// Las primeras piezas de un cuaderno, con el logo de su formato.
pub(super) fn caras_de(m: &Mensaje, mensajes: &[Mensaje]) -> Vec<Cara> {
    pieza_de_cuaderno::primeras_caras(m, mensajes, CARAS)
        .into_iter()
        .map(|(i, cara)| match cara {
            pieza_de_cuaderno::Cara::Logo(n) => Cara::Logo(n),
            _ => Cara::Icono(carpetas::icono_de(&mensajes[i])),
        })
        .collect()
}

// --- Las filas ---------------------------------------------------------------

/// En que seccion del panel va una fila.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Seccion {
    Cuadernos,
    Clases,
    Reuniones,
}

/// Una pieza en pequeno a la derecha de su cuaderno.
#[derive(Debug, Clone)]
pub(super) enum Cara {
    /// El logo de su formato, por este nombre (`plano.dwg`).
    Logo(String),
    /// Su icono (un lienzo, una nota, un subcuaderno).
    Icono(&'static Icono),
}

/// Una fila del panel: un cuaderno, una clase o una reunion.
#[derive(Debug, Clone)]
pub(super) struct Fila {
    /// Su elemento, por su sitio en `Lista::elementos`.
    pub elemento: usize,
    /// Su nombre con su camino («Obra › Planos»).
    pub nombre: String,
    /// Lo que lleva («5 elementos», «45 min · 3 capturas»).
    pub detalle: String,
    pub icono: &'static Icono,
    pub seccion: Seccion,
    /// Sus primeras piezas, con el logo de su formato.
    pub caras: Vec<Cara>,
}

/// **Lo que ensena el panel**: las filas en su orden (cada seccion), sus
/// elementos y, en orden, cada seccion con cuantas filas lleva.
#[derive(Debug, Clone, Default)]
pub(super) struct Lista {
    pub filas: Vec<Fila>,
    pub elementos: Vec<Elemento>,
    pub secciones: Vec<(Tipo, usize)>,
    /// El panel dentro de un chat concreto: solo lo suyo
    /// (`puro::secciones_de_un_chat`).
    pub en_un_chat: bool,
}

impl Lista {
    /// El elemento de la fila `k`.
    pub(super) fn elemento(&self, k: usize) -> Option<&Elemento> {
        self.filas
            .get(k)
            .and_then(|f| self.elementos.get(f.elemento))
    }
}

/// Lo que se ve segun la edicion.
fn ve(t: Tipo) -> bool {
    use pindesk_cuenta::ids;
    pindesk_cuenta::ve(match t {
        Tipo::Chat | Tipo::Cuaderno => ids::CHATS,
        Tipo::Clase | Tipo::Reunion => ids::GRABAR,
    })
}

/// La seccion del panel de cada tipo (los chats no salen).
fn seccion_de(t: Tipo) -> Seccion {
    match t {
        Tipo::Chat | Tipo::Cuaderno => Seccion::Cuadernos,
        Tipo::Clase => Seccion::Clases,
        Tipo::Reunion => Seccion::Reuniones,
    }
}

/// «Obra» · «5 elementos»: el chat y lo que lleva.
fn con_el_chat(chat: &str, lleva: &str) -> String {
    match (chat.is_empty(), lleva.is_empty()) {
        (true, _) => lleva.to_string(),
        (_, true) => chat.to_string(),
        _ => format!("{chat} · {lleva}"),
    }
}

/// Lo que lleva un cuaderno o una grabacion.
fn lo_que_lleva(c: &Carpeta, piezas: usize, textos: &Catalogo) -> String {
    if c.es_grabacion() {
        carpetas::detalle_de_grabacion(c, textos)
    } else {
        carpetas::elementos(piezas, textos)
    }
}

/// El tipo de una grabacion: reunion por lo que lleva o por su nombre.
fn tipo_de(c: &Carpeta, reunion: bool, nombre: &str, textos: &Catalogo) -> Tipo {
    if !c.es_grabacion() {
        return Tipo::Cuaderno;
    }
    let prefijo = textos.t("panel-lateral-reunion-prefijo");
    puro::tipo_de_grabacion(reunion, nombre, Some(&prefijo))
}

/// **Arma las filas del panel** con los cuadernos del chat abierto (`a`) y
/// los de los demas (`indice`; los chats de la lista, `fichas`, dan sus
/// nombres), filtrados por `consulta`.
pub(super) fn armar(
    a: Option<&Abierto>,
    fichas: &[almacen::Ficha],
    indice: &[DeOtro],
    consulta: &str,
    textos: &Catalogo,
) -> Lista {
    let actual = a.map(|a| a.ficha.id.as_str());
    // **Dentro de un chat concreto, solo lo suyo** (Android afb3ef4d,
    // 29-nov-2026): el panel de un proyecto o del asistente lleva solo sus
    // cuadernos, clases y reuniones, sin el nombre del chat debajo; el de
    // «Mensajes guardados», la universal, todo.
    let dentro = a
        .filter(|a| !a.ficha.es_guardados())
        .map(|a| a.ficha.id.as_str());
    let nombre_del_chat = |id: &str| -> String {
        if let Some(a) = a.filter(|a| a.ficha.id == id) {
            return a.ficha.nombre.clone();
        }
        fichas
            .iter()
            .find(|f| f.id == id)
            .map(|f| f.nombre.clone())
            .unwrap_or_default()
    };
    // Lo de cada elemento que no es del modulo puro: su icono y sus caras.
    let mut extra: HashMap<String, (&'static Icono, Vec<Cara>)> = HashMap::new();
    let mut cuadernos = Vec::new();
    // Los del chat abierto, de memoria, como los de los demas: los de
    // dentro de otro se abren desde el suyo.
    if let Some(a) = a {
        let chat = if dentro.is_some() {
            String::new()
        } else {
            a.ficha.nombre.clone()
        };
        let escondidos = cp::escondidos_del_chat(&a.mensajes);
        for j in cp::carpetas_de(&a.mensajes) {
            let m = &a.mensajes[j];
            if escondidos.contains(&m.id) {
                continue;
            }
            let Some(c) = Carpeta::de_mensaje(m) else {
                continue;
            };
            let nombre = carpetas::con_su_camino(&a.mensajes, j, textos);
            let lleva = lo_que_lleva(&c, c.vivas(&a.mensajes).len(), textos);
            let reunion = c.es_grabacion() && cp::es_reunion(m, &a.mensajes);
            let e = Elemento::carpeta(
                tipo_de(&c, reunion, &m.nombre, textos),
                &a.ficha.id,
                &m.id,
                &nombre,
                &con_el_chat(&chat, &lleva),
                m.cuando,
            );
            let icono = if c.es_grabacion() {
                &mi::MIC
            } else {
                &mi::MENU_BOOK
            };
            extra.insert(e.clave.clone(), (icono, caras_de(m, &a.mensajes)));
            cuadernos.push(e);
        }
    }
    // Los de los demas, del indice.
    if dentro.is_none() {
        for d in indice
            .iter()
            .filter(|d| Some(d.proyecto.as_str()) != actual)
        {
            let m = &d.mensaje;
            let nombre = super::nombre_de_la_fila(m, textos);
            let lleva = lo_que_lleva(&d.carpeta, d.piezas, textos);
            let e = Elemento::carpeta(
                tipo_de(&d.carpeta, d.reunion, &m.nombre, textos),
                &d.proyecto,
                &m.id,
                &nombre,
                &con_el_chat(&nombre_del_chat(&d.proyecto), &lleva),
                m.cuando,
            );
            let icono = if d.carpeta.es_grabacion() {
                &mi::MIC
            } else {
                &mi::MENU_BOOK
            };
            extra.insert(e.clave.clone(), (icono, d.caras.clone()));
            cuadernos.push(e);
        }
    }
    // Sin los chats (estan en la lista de la izquierda).
    let ve_aqui = |t: Tipo| ve(t) && puro::en_el_panel(t);
    let secciones = match dentro {
        Some(chat) => puro::secciones_de_un_chat(cuadernos, chat, ve_aqui),
        None => puro::secciones(Vec::new(), cuadernos, ve_aqui),
    };
    let secciones = puro::filtrar(&secciones, consulta);

    let mut lista = Lista {
        en_un_chat: dentro.is_some(),
        ..Lista::default()
    };
    for s in secciones {
        lista.secciones.push((s.tipo, s.elementos.len()));
        for e in s.elementos {
            let (icono, caras) = extra
                .remove(&e.clave)
                .unwrap_or((&mi::MENU_BOOK, Vec::new()));
            lista.elementos.push(e.clone());
            lista.filas.push(Fila {
                elemento: lista.elementos.len() - 1,
                nombre: e.nombre,
                detalle: e.detalle,
                icono,
                seccion: seccion_de(e.tipo),
                caras,
            });
        }
    }
    lista
}

// --- Abrir -------------------------------------------------------------------

/// Lo pulsado en el panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Abrir {
    Chat(String),
    Cuaderno { proyecto: String, id: String },
}

/// Que abre el elemento `e`.
pub(super) fn que_abre(e: &Elemento) -> Option<Abrir> {
    match (e.tipo, &e.carpeta) {
        (Tipo::Chat, _) => Some(Abrir::Chat(e.proyecto.clone())),
        (_, Some(id)) => Some(Abrir::Cuaderno {
            proyecto: e.proyecto.clone(),
            id: id.clone(),
        }),
        _ => None,
    }
}

/// **Abre lo pulsado en el panel**: un chat, aqui mismo (como un salto
/// desde fuera, `IR_A`: el bucle lo abre en esta vuelta); un cuaderno, una
/// clase o una reunion, en su ventana.
pub(super) fn abrir(
    que: Abrir,
    ubicacion: &Ubicacion,
    identidad: &str,
    lienzo: super::OpcionesLienzo,
    idioma: pindesk_store::Idioma,
) {
    match que {
        Abrir::Chat(proyecto) => {
            if let Ok(mut g) = super::IR_A.lock() {
                *g = Some((proyecto, None));
            }
        }
        Abrir::Cuaderno { proyecto, id } => carpetas::abrir(carpetas::Abrir {
            idioma,
            ubicacion: ubicacion.clone(),
            proyecto,
            id,
            identidad: identidad.to_string(),
            lienzo,
        }),
    }
}
