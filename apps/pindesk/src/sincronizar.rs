//! Sincronizar: tus aparatos, y pasar algo a otra persona.
//!
//! Copia de la pantalla del movil (`sincro/SincronizarActivity.kt` de PinDesk
//! Android, v0.51.0): las mismas cajas en el mismo orden —«Este aparato»,
//! «Tus aparatos», «Anadir otro aparato», «Pasar algo a otra persona»—, los
//! mismos textos, los mismos iconos de Material y los colores de su tema de
//! noche. El usuario compara las dos pantallas una al lado de la otra: lo que
//! aqui se aparte de alli lo va a ver.
//!
//! Habla con el movil por el protocolo de verdad (`pindesk-sincro`): crear un
//! grupo, unirse con un codigo, aceptar a quien se une, la sonda `PING`/`PONG`
//! que dice quien esta disponible, encontrarse por la red con el mismo
//! anuncio mDNS que el movil (`_pixpin._tcp` con `g`, `id`, `l`, `n`) y
//! **juntar los chats y sus archivos en los dos sentidos**: cuando el movil
//! llama, este equipo responde con el `Respondedor`; cuando se pulsa
//! «Sincronizar» aqui, se elige que en «¿Que sincronizar?» (`elegir`) y la
//! `Sesion` lleva la vuelta. Lo de este equipo lo ve el protocolo a traves
//! de `pindesk_proyecto::vista::DiscoPc`, sin cambiar como se guarda.
//!
//! «Recibir» y «Enviar» de «Pasar algo a otra persona» abren sus pantallas
//! aqui mismo (`recibir_wifi`, `enviar_wifi`), con la flecha de volver
//! arriba: en el movil todo eso cuelga de Sincronizar, y aqui tambien.

use crate::v2::pal;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use anyhow::{Context, Result};
use pindesk_geom::{Punto, Rect};
use pindesk_proyecto::identidad::{Aparato, Identidad};
use pindesk_proyecto::vista::DiscoPc;
use pindesk_render::icono::{Icono, Pintura, TrazoIcono};
use pindesk_render::{Color, Pintor, RectF};
use pindesk_shell::overlay::EventoOverlay;
use pindesk_sincro::canal::{Canal, Tipo};
use pindesk_sincro::disco::Disco;
use pindesk_sincro::mensajes::{self as m, Peticion, Respuesta};
use pindesk_sincro::protocolo::{ErrorSincro, Hecho, Respondedor, Sesion};
use pindesk_sincro::quitar_aparatos as qa;
use pindesk_sincro::vuelta;
use pindesk_store::{Catalogo, Ubicacion};

use crate::caja_texto::CajaLinea;

mod al_dia;
pub(crate) mod al_movil;
mod aparatos_ui;
pub(crate) mod aporte;
pub(crate) mod automatica;
mod baliza;
pub(crate) mod camara;
pub(crate) mod compartidos_ui;
mod copias_ui;
mod elegir;
pub(crate) mod en_fondo;
mod enviar_wifi;
mod galeria;
pub(crate) mod nube;
mod nube_ui;
mod permiso_red;
pub(crate) mod por_su_hora;
pub(crate) mod presencia;
mod recibir_wifi;

use permiso_red::permiso_de_red;

/// La barra de arriba: por donde se arrastra la ventana, como la del chat.
const BARRA: f32 = 56.0;

// Los colores: los de las ventanas de las funciones (`crate::v2::pal`), con
// el dia o la noche y el color del tema del chat (antes, el tema de noche del
// movil fijo). Los papeles de Material del movil van a los mismos de alli:
// el primario es el acento y, lleno, lleva el papel encima.
/// Lo que se pone sobre la pantalla cuando hay un dialogo: se sigue viendo lo
/// de debajo, pero deja de tocarse.
const VELO: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 0.55,
};

/// Lo que se le pide a la ventana de Sincronizar desde fuera (hoy, mandar
/// unos ficheros por Wi-Fi desde el menu de un mensaje del chat).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pedido {
    /// Entrar directo en «Enviar por Wi-Fi» con estos ficheros ya puestos,
    /// sin pasar por «¿Que mandar?».
    Enviar(Vec<PathBuf>),
    /// Entrar directo en «Copias de seguridad», que arriba tiene «Proyectos
    /// borrados»: la papelera que los recupera enteros.
    // La pide `abrir_papelera` (menu del clic derecho de un proyecto).
    Copias,
    /// «Compartir con personas» desde un proyecto: sus personas, invitar,
    /// quitar y salir (Android 13-oct-2026).
    Compartir { chat: String, nombre: String },
    /// «Entrar en un chat compartido» con el codigo de quien invita.
    EntrarEnChat,
}

/// El pedido que espera a que la ventana lo recoja. Solo cabe uno: si se
/// piden dos seguidos gana el ultimo, que es el que el usuario acaba de
/// pulsar (mismo trato que `universo::PEDIDO`).
static PEDIDO: std::sync::Mutex<Option<Pedido>> = std::sync::Mutex::new(None);

fn dejar_pedido(p: Pedido) {
    if let Ok(mut g) = PEDIDO.lock() {
        *g = Some(p);
    }
}

fn tomar_pedido() -> Option<Pedido> {
    PEDIDO.lock().ok().and_then(|mut g| g.take())
}

/// Abre la ventana en su propio hilo, como el chat y recibir: el hilo
/// principal sigue atendiendo atajos y gestos.
pub fn lanzar(idioma: pindesk_store::Idioma, ubicacion: Ubicacion) {
    con_pedido(idioma, ubicacion, None)
}

/// Manda estos ficheros por Wi-Fi: abre Sincronizar YA en la pantalla de
/// enviar con ellos puestos, o se lo pide a la que ya esta abierta.
pub fn enviar_por_wifi(idioma: pindesk_store::Idioma, ubicacion: Ubicacion, rutas: Vec<PathBuf>) {
    if rutas.is_empty() {
        return;
    }
    con_pedido(idioma, ubicacion, Some(Pedido::Enviar(rutas)))
}

/// **La papelera de proyectos**: abre Sincronizar YA en «Copias de
/// seguridad», con «Proyectos borrados» arriba (H6, v0.79 del movil). No
/// hace falta tener ningun proyecto abierto: es para llamarla desde la lista
/// de proyectos del chat o desde la bandeja.
// Sin llamar todavia: el boton va en la lista de proyectos del chat
// (`ventana_chat.rs`), que es de otro frente. Hasta entonces se llega por
// Sincronizar → Copias de seguridad.
pub fn abrir_papelera(idioma: pindesk_store::Idioma, ubicacion: Ubicacion) {
    con_pedido(idioma, ubicacion, Some(Pedido::Copias))
}

/// **«Compartir con personas»** desde un proyecto (Android 13-oct-2026):
/// abre Sincronizar YA en las personas de ese chat.
pub fn compartir_con_personas(
    idioma: pindesk_store::Idioma,
    ubicacion: Ubicacion,
    chat: String,
    nombre: String,
) {
    con_pedido(idioma, ubicacion, Some(Pedido::Compartir { chat, nombre }))
}

/// **«Entrar en un chat compartido»** con el codigo de quien invita.
pub fn entrar_en_chat_compartido(idioma: pindesk_store::Idioma, ubicacion: Ubicacion) {
    con_pedido(idioma, ubicacion, Some(Pedido::EntrarEnChat))
}

/// El idioma y la ubicacion con que se abrio la ventana: los que necesita
/// el chat para abrirse desde aqui («Abrir chat» al entrar en uno
/// compartido).
static LANZADA_CON: std::sync::Mutex<Option<(pindesk_store::Idioma, Ubicacion)>> =
    std::sync::Mutex::new(None);

/// **Los textos de lo que cuenta la sincronizacion desde sus hilos**
/// (Android 0.249, auditoria de textos: Sincronizar entera, con sus avisos
/// de progreso, sus fallos y lo que cuenta al terminar). Los hilos de la
/// vuelta, la automatica y el de unirse no reciben el catalogo de la
/// ventana: el idioma es el de la ventana si ya se abrio y, si no, el de
/// los ajustes. En las pruebas, siempre el espanol.
pub(crate) fn textos() -> &'static Catalogo {
    static TEXTOS: std::sync::OnceLock<Catalogo> = std::sync::OnceLock::new();
    TEXTOS.get_or_init(|| {
        #[cfg(test)]
        let idioma = pindesk_store::Idioma::Espanol;
        #[cfg(not(test))]
        let idioma = LANZADA_CON
            .lock()
            .ok()
            .and_then(|g| g.as_ref().map(|(i, _)| *i))
            .unwrap_or_else(crate::salida::idioma_actual);
        Catalogo::nuevo(idioma)
    })
}

/// Un texto de [`textos`] con sus argumentos (`{ $nombre }`).
pub(crate) fn texto(clave: &str, pares: &[(&str, &str)]) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    for (k, v) in pares {
        args.set(*k, v.to_string());
    }
    textos().t_args(clave, &args)
}

/// La ficha (`almacen::Ficha::id`) del chat `chat` tal como viaja, o nada si
/// aqui no hay ese chat.
fn ficha_del_chat(raiz: &Path, chat: &str) -> Option<String> {
    DiscoPc::nuevo(raiz).ficha_de(chat).map(|f| f.id)
}

/// **Lleva el chat de PinDesk al chat `chat`** (`MensajesActivity.abrirChatDe`
/// del movil). Devuelve si se pudo.
fn abrir_chat(raiz: &Path, chat: &str) -> bool {
    let Some(ficha) = ficha_del_chat(raiz, chat) else {
        return false;
    };
    let Some((idioma, ubicacion)) = LANZADA_CON.lock().ok().and_then(|g| g.clone()) else {
        return false;
    };
    crate::ventana_chat::ir_a(
        idioma,
        ubicacion,
        crate::notas_md::paginas_vivas::opciones_del_lienzo(),
        ficha,
        None,
    );
    true
}
/// **Sincronizar se abre dentro del chat** (9-dic-2026, el dueno: «tiene
/// que aparecerme todo dentro de la misma ventana, como en Telegram»): ya
/// no tiene ventana propia. Se deja el pedido y se le pide al chat que la
/// ponga (lo abre si estaba cerrado); el chat la recoge en su siguiente
/// vuelta (`ventana_chat::ajustes_en_el_chat`). Como el chat es uno, la
/// pantalla tambien: dos escuchando y escribiendo la misma identidad se
/// pisarian.
fn con_pedido(idioma: pindesk_store::Idioma, ubicacion: Ubicacion, pedido: Option<Pedido>) {
    if let Some(p) = pedido {
        dejar_pedido(p);
    }
    // Con que se abrio: «Abrir chat» al entrar en uno compartido lleva el
    // chat a el con lo mismo, y los hilos hablan en su idioma.
    if let Ok(mut g) = LANZADA_CON.lock() {
        *g = Some((idioma, ubicacion.clone()));
    }
    crate::ventana_chat::abrir_dentro(crate::ventana_chat::Dentro::Sincronizar, idioma, ubicacion);
}

// ------------------------------------------------------------------ estado

/// Lo que se ensena encima de la pantalla, como los dialogos del movil.
#[derive(Debug, Clone, PartialEq)]
enum Fase {
    Nada,
    Trabajando(String),
    /// Sincronizando: lo que hace, y la barra si se pasan archivos.
    Progreso(pindesk_sincro::vuelta::Trabajo),
    Terminado {
        titulo: String,
        texto: String,
        /// Lo que merece leerse aparte, en el color de los avisos.
        aviso: Option<String>,
        /// Si llego algo del otro lado (traido o juntado): la automatica
        /// solo avisa entonces.
        trajo: bool,
    },
    Fallo(String),
}

/// Cuantas vueltas de sincronizar hay en marcha ahora, en los dos sentidos
/// (las que pide este equipo y las que pide el movil al llamar). La
/// sincronizacion automatica no arranca mientras haya alguna: dos vueltas a
/// la vez sobre los mismos chats se pisarian.
static EN_CURSO: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Como acabo la ultima vuelta que dijo como acababa: 0 sin saberlo (o ya
/// visto), 1 bien, 2 mal. Lo lee el boton de sincronizar del chat para
/// ensenar que fallo (`ventana_chat`, 25-oct-2026).
static ULTIMA_VUELTA: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Una vuelta en marcha mientras vive. Al nacer y al morir despierta al chat:
/// su boton de sincronizar gira mientras haya alguna, venga de donde venga
/// (pulsada aqui, la automatica o la que pide el movil al llamar).
struct EnCurso {
    /// Como acabo, si quien la lleva lo sabe (`acabo`).
    bien: Option<bool>,
}

impl EnCurso {
    fn nueva() -> EnCurso {
        if EN_CURSO.fetch_add(1, Ordering::SeqCst) == 0 {
            // Una vuelta nueva tapa el fallo de la anterior: si vuelve a
            // fallar, se dira otra vez al acabar.
            ULTIMA_VUELTA.store(0, Ordering::SeqCst);
        }
        crate::ventana_chat::avisar_de_la_sincronizacion();
        EnCurso { bien: None }
    }

    /// Apunta como acabo: lo vera el boton del chat cuando se suelte.
    fn acabo(&mut self, bien: bool) {
        self.bien = Some(bien);
    }
}

impl Drop for EnCurso {
    fn drop(&mut self) {
        if let Some(bien) = self.bien {
            ULTIMA_VUELTA.store(if bien { 1 } else { 2 }, Ordering::SeqCst);
        }
        EN_CURSO.fetch_sub(1, Ordering::SeqCst);
        crate::ventana_chat::avisar_de_la_sincronizacion();
    }
}

/// Si hay alguna vuelta en marcha.
pub(crate) fn hay_vueltas() -> bool {
    EN_CURSO.load(Ordering::SeqCst) > 0
}

/// Si la ultima vuelta fallo y nadie lo ha visto aun (el boton del chat lo
/// ensena hasta que se pulsa o empieza otra).
pub(crate) fn ultima_fallo() -> bool {
    ULTIMA_VUELTA.load(Ordering::SeqCst) == 2
}

/// Ya se vio el fallo: el boton vuelve a ser el de siempre.
pub(crate) fn olvidar_fallo() {
    let _ = ULTIMA_VUELTA.compare_exchange(2, 0, Ordering::SeqCst, Ordering::SeqCst);
}

/// Lo que mandan los hilos de red a la ventana.
enum Aviso {
    Fase(Fase),
    /// Si un aparato recordado contesto a la sonda.
    Responde(String, bool),
    /// Alguien cambio `identidad.json`: se vuelve a leer.
    Identidad,
    /// Una linea para «Actividad».
    Registro(String),
    /// Si los demas pueden llegar a PinDesk (el cortafuegos, `permiso_red`).
    PermisoRed(Option<bool>),
    /// Como acabo «Dar permiso de red».
    PermisoDado(permiso_red::Resultado),
    /// Lo que cuentan los hilos de «Recibir por Wi-Fi», con el turno de la
    /// pantalla que los lanzo: lo de una pantalla ya cerrada no pisa la nueva.
    Recibir(u64, recibir_wifi::Estado),
    Enviar(u64, enviar_wifi::Novedad),
    Compartidos(u64, compartidos_ui::Novedad),
    /// La vuelta pregunta que chats: se abre «¿Que sincronizar?» y el hilo
    /// espera la respuesta por `responde`.
    Elegir {
        otro: String,
        pregunta: pindesk_sincro::vuelta::Pregunta,
        responde: mpsc::Sender<Option<pindesk_sincro::vuelta::Eleccion>>,
    },
}

/// Lo que necesitan los hilos de recibir y enviar: donde vive todo, quien
/// soy y por donde avisar a la ventana.
#[derive(Clone)]
struct Contexto {
    raiz: PathBuf,
    nombre: String,
    id: String,
    tx: mpsc::Sender<Aviso>,
}

/// Una tecla para el campo de una sub-pantalla.
enum Tecla {
    /// Una tecla de caja de texto (flechas, Inicio/Fin, Retroceso y Supr con
    /// o sin Ctrl, Ctrl+A/C/X/Z...): para los campos que son la caja comun
    /// de la app (`caja_texto::CajaLinea`).
    Caja {
        vk: u32,
        shift: bool,
        ctrl: bool,
    },
    Letra(char),
    Borrar,
    Intro,
    Pegar(String),
}

/// Que se ve: la portada o una de las pantallas que cuelgan de ella, como en
/// el movil cuelgan de Sincronizar «Recibir» y «Enviar».
enum Sub {
    Portada,
    Recibir(Box<recibir_wifi::Recibir>),
    Enviar(Box<enviar_wifi::Enviar>),
    Elegir(Box<elegir::Eligiendo>),
    /// «Copias de seguridad»: volver a como estaba antes de un envio o de
    /// una sincronizacion (`sincro/CopiasActivity.kt`).
    Copias(Box<copias_ui::Copias>),
    /// Las personas de un chat compartido, o entrar en uno con un codigo
    /// (`sincro/ChatCompartidoActivity.kt`).
    Compartidos(Box<compartidos_ui::Personas>),
    /// «Nube»: la direccion y la llave de la nube de los chats compartidos.
    Nube(Box<nube_ui::Ajustes>),
    /// «Aparatos del grupo»: quitar los que ya no se usan (Android 0.284,
    /// `sincro/AparatosDelGrupoUi.kt`).
    Aparatos(Box<aparatos_ui::Aparatos>),
}

/// Que se esta escribiendo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QueCampo {
    Nombre,
    /// Unirse: el codigo y, debajo, la direccion.
    Codigo,
    Direccion,
}

/// Un campo del dialogo. Cada caja es la caja comun de la app
/// (`caja_texto::CajaLinea`, 14-oct-2026): su rayita donde se escribe,
/// Ctrl+Retroceso, Mayus+flechas, el raton, Ctrl+A/C/X/V/Z...
#[derive(Debug, Clone)]
struct Campo {
    que: QueCampo,
    texto: CajaLinea,
    /// Solo al unirse: el segundo campo, la direccion.
    extra: CajaLinea,
    /// En cual de los dos se escribe.
    en_extra: bool,
}

impl Campo {
    fn nuevo(que: QueCampo, texto: String) -> Campo {
        // Los topes son los del movil: 40 para nombre y direccion, 14 para
        // el codigo (diez signos con guion y algun espacio de mas).
        let tope = if que == QueCampo::Codigo { 14 } else { 40 };
        let mut caja = CajaLinea::con_texto(&texto).con_maximo(tope).sin_parpadeo();
        // Lo que ya estaba (el nombre) va elegido: escribir lo sustituye,
        // como al renombrar en Windows.
        if !caja.is_empty() {
            caja.elegir_todo();
        }
        Campo {
            que,
            texto: caja,
            extra: CajaLinea::nueva().con_maximo(40).sin_parpadeo(),
            en_extra: false,
        }
    }

    /// La caja donde se escribe.
    fn activa(&mut self) -> &mut CajaLinea {
        if self.en_extra {
            &mut self.extra
        } else {
            &mut self.texto
        }
    }
}

/// Lo que hace un clic en cada sitio. Se apunta al pintar, asi el sitio y
/// lo que hace no pueden desacompasarse.
#[derive(Debug, Clone, PartialEq)]
enum Accion {
    Cerrar,
    Renombrar,
    CrearGrupo,
    Unirme,
    /// Nombre, host y puerto del otro.
    SincronizarCon(String, String, u16),
    /// «Sincronizar con todos»: nombre, host y puerto de cada uno.
    SincronizarConTodos(Vec<(String, String, u16)>),
    Elegir(elegir::Toque),
    ConectarDireccion,
    VerCodigo,
    /// «Dar permiso de red»: las reglas del cortafuegos, como administrador.
    DarPermisoRed,
    SalirDelGrupo,
    ConfirmarSalir,
    /// Los dos botones de «Pasar algo a otra persona».
    AbrirRecibir,
    AbrirEnviar,
    /// «Copias de seguridad», desde la portada.
    AbrirCopias,
    Copias(copias_ui::Toque),
    /// «Aparatos del grupo», desde la portada, y lo que se pulsa dentro.
    AbrirAparatos,
    Aparatos(aparatos_ui::Toque),
    /// La ✕ de un aparato en «Tus aparatos» (por su id): quitarlo del grupo,
    /// tras confirmar, sin tener que entrar en «Aparatos del grupo».
    QuitarAparato(String),
    /// «Quitar duplicados» de la portada: los viejos de los duplicados, tras
    /// confirmar.
    QuitarDuplicados,
    /// Las personas de un chat compartido, o entrar en uno.
    Compartidos(compartidos_ui::Toque),
    /// «Entrar en un chat compartido», desde la portada.
    AbrirEntrarChat,
    /// «Nube», desde la portada.
    AbrirNube,
    Nube(nube_ui::Toque),
    Enviar(enviar_wifi::Toque),
    /// La flecha de una sub-pantalla: a la portada.
    Volver,
    Recibir(recibir_wifi::Toque),
    Aceptar,
    Cancelar,
    CampoPrincipal,
    CampoExtra,
    CerrarFase,
    /// **«Detener»** (Android 0.236, `pindesk_sincro::turno::detener`): la
    /// vuelta para en su siguiente punto seguro y la automatica se calla
    /// diez minutos o hasta la proxima manual.
    Detener,
}

struct Pantalla {
    raiz: PathBuf,
    identidad: Identidad,
    direcciones: Vec<(String, String, u16)>,
    responden: std::collections::HashMap<String, bool>,
    fase: Fase,
    campo: Option<Campo>,
    ver_codigo: bool,
    /// Desde cuando se ensena el codigo, y su QR (`pindesk://emparejar`):
    /// se ocultan solos a los `emparejar::VIGENCIA_QR_MS`, que el codigo es
    /// la llave del grupo.
    ver_codigo_desde: Option<std::time::Instant>,
    qr_emparejar: Option<qrcodegen::QrCode>,
    /// Lo que dice el cortafuegos (`None`: aun no se sabe, o no se puede).
    permiso_red: Option<bool>,
    /// «Dar permiso de red» en marcha (el aviso de Windows esta delante).
    pidiendo_permiso: bool,
    saliendo: bool,
    registro: Vec<String>,
    mi_direccion: String,
    desplazamiento: f32,
    alto_contenido: f32,
    sub: Sub,
    /// Cuantas sub-pantallas se han abierto: el turno de la siguiente.
    turnos: u64,
    /// Donde estaba la portada al entrar en una sub-pantalla, para volver
    /// al mismo sitio.
    desplazamiento_portada: f32,
    tx: mpsc::Sender<Aviso>,
}

impl Pantalla {
    fn contexto(&self) -> Contexto {
        Contexto {
            raiz: self.raiz.clone(),
            nombre: self.identidad.yo.nombre.clone(),
            id: self.identidad.yo.id.clone(),
            tx: self.tx.clone(),
        }
    }

    fn entrar(&mut self, sub: impl FnOnce(u64) -> Sub) {
        self.turnos += 1;
        self.desplazamiento_portada = self.desplazamiento;
        self.desplazamiento = 0.0;
        self.sub = sub(self.turnos);
    }

    fn volver(&mut self) {
        // Soltar la sub-pantalla cierra su puerta (su `Drop`).
        self.sub = Sub::Portada;
        self.desplazamiento = self.desplazamiento_portada;
    }

    fn animando(&self) -> bool {
        // **Sin animaciones, todo «en marcha» quieto** (Android 0.236): el
        // circulito y la barra sin total se pintan fijos y no piden repintar.
        if pindesk_ui::giro::quieto() {
            return false;
        }
        // La barra sin total de «Sincronizando» se mueve sola.
        if matches!(&self.fase, Fase::Progreso(t) if t.total == 0) {
            return true;
        }
        match &self.sub {
            Sub::Portada | Sub::Elegir(_) | Sub::Copias(_) | Sub::Aparatos(_) => false,
            Sub::Nube(n) => n.animando(),
            Sub::Compartidos(c) => c.animando(),
            Sub::Recibir(r) => r.animando(),
            Sub::Enviar(e) => e.animando(),
        }
    }

    /// Una tecla de caja de texto: al campo del dialogo si lo hay, si no a
    /// la pantalla de debajo. Devuelve si era de alguna caja.
    fn tecla_de_caja(&mut self, vk: u32, shift: bool, ctrl: bool) -> bool {
        match self.campo.as_mut() {
            Some(c) => c
                .activa()
                .tecla(vk, shift, ctrl, &mut crate::caja_texto::PortapapelesWindows)
                .atendida(),
            None => self.tecla(Tecla::Caja { vk, shift, ctrl }),
        }
    }

    /// Las cajas de texto que se ven y se pueden tocar con el raton: las del
    /// dialogo si esta abierto (tapa lo de debajo), si no la de la pantalla.
    fn cajas_visibles(&mut self) -> Vec<&mut CajaLinea> {
        if let Some(c) = self.campo.as_mut() {
            let Campo {
                que, texto, extra, ..
            } = c;
            let mut v = vec![texto];
            if *que == QueCampo::Codigo {
                v.push(extra);
            }
            return v;
        }
        if self.saliendo || self.fase != Fase::Nada {
            return Vec::new();
        }
        let caja = match &mut self.sub {
            Sub::Recibir(r) => recibir_wifi::caja_visible(r),
            Sub::Enviar(e) => enviar_wifi::caja_visible(e),
            Sub::Compartidos(c) => compartidos_ui::caja_visible(c),
            Sub::Nube(n) => nube_ui::caja_visible(n),
            Sub::Portada | Sub::Elegir(_) | Sub::Copias(_) | Sub::Aparatos(_) => None,
        };
        caja.into_iter().collect()
    }

    /// Boton pulsado en `l`: si cae en una caja, la rayita alli (dos clics
    /// la palabra, tres todo) y empieza a elegir. Devuelve si era de una.
    fn pulsar_en_caja(&mut self, l: Punto, shift: bool) -> bool {
        let ahora = std::time::Instant::now();
        if let Some(c) = self.campo.as_mut() {
            if c.texto.pulsar(l, shift, ahora) {
                c.en_extra = false;
                return true;
            }
            if c.que == QueCampo::Codigo && c.extra.pulsar(l, shift, ahora) {
                c.en_extra = true;
                return true;
            }
            return false;
        }
        self.cajas_visibles()
            .into_iter()
            .any(|c| c.pulsar(l, shift, ahora))
    }

    /// El raton se mueve: si se elegia en una caja, hasta alli.
    fn arrastrar_en_caja(&mut self, l: Punto) -> bool {
        self.cajas_visibles().into_iter().any(|c| c.arrastrar(l))
    }

    /// Boton soltado: si se elegia en una caja, se acaba.
    fn soltar_caja(&mut self) -> bool {
        self.cajas_visibles()
            .into_iter()
            .fold(false, |hubo, c| c.soltar_raton() | hubo)
    }

    fn tecla(&mut self, t: Tecla) -> bool {
        let cx = self.contexto();
        match &mut self.sub {
            Sub::Portada | Sub::Elegir(_) | Sub::Copias(_) | Sub::Aparatos(_) => false,
            Sub::Recibir(r) => recibir_wifi::tecla(r, t, &cx),
            Sub::Enviar(e) => enviar_wifi::tecla(e, t, &cx),
            Sub::Compartidos(c) => compartidos_ui::tecla(c, t, &cx),
            Sub::Nube(n) => nube_ui::tecla(n, t),
        }
    }
}

// ------------------------------------------------------------------ dentro del chat

/// Lo que pide Sincronizar a quien la hospeda tras un evento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Salida {
    /// Sigue a la vista.
    Sigue,
    /// La «×» de la barra, la flecha de la portada o Esc en la portada: de
    /// vuelta a la lista de los ajustes.
    Cerrar,
}

/// **Sincronizar dentro de la ventana del chat** (9-dic-2026, el dueno: «le
/// doy a Sincronización y me aparece la otra ventana antigua [...] tiene que
/// aparecerme todo dentro de la misma ventana, como en Telegram»).
///
/// Es la pantalla de siempre (`Pantalla`, sus sub-pantallas, sus dialogos y
/// sus hilos) sin ventana propia: quien la hospeda (los ajustes del chat,
/// `ventana_chat::ajustes_en_el_chat`) le pasa los eventos con los puntos
/// ya en su rectangulo (fisicos, desde su esquina) y la pinta dentro con el
/// origen corrido. Solo puede haber una a la vez: el chat es uno.
pub(crate) struct EnElChat {
    pantalla: Pantalla,
    tx: mpsc::Sender<Aviso>,
    rx: mpsc::Receiver<Aviso>,
    rx_novedad: mpsc::Receiver<presencia::Novedad>,
    /// Mientras se mira, la presencia cuenta lo que pasa (`presencia`).
    _mirando: presencia::Suscripcion,
    puerto: Option<u16>,
    /// Lo pulsable del ultimo pintado, en fisicos desde la esquina.
    zonas: Vec<(RectF, Accion)>,
    sucio: bool,
}

impl EnElChat {
    /// La abre con lo que haya pedido quien llamo (`Pedido`), que se recoge
    /// en la primera [`EnElChat::vuelta`].
    pub(crate) fn nueva(ubicacion: &Ubicacion) -> Result<EnElChat> {
        let raiz = ubicacion.raiz().to_path_buf();
        let identidad = leer_identidad(&raiz).context("sin identidad de este equipo")?;
        // Dejarse encontrar y atender a quien llama **no es de esta
        // pantalla**: vive con la aplicacion (`presencia`, puerto de
        // `Presencia.kt` del movil). Aqui solo se pregunta por donde se
        // escucha y se pide que cuenten lo que pase mientras este a la vista.
        let (tx, rx) = mpsc::channel::<Aviso>();
        let (tx_novedad, rx_novedad) = mpsc::channel::<presencia::Novedad>();
        let mirando = presencia::suscribir(tx_novedad);
        let puerto = presencia::puerto();
        let pantalla = Pantalla {
            raiz: raiz.clone(),
            identidad,
            direcciones: leer_direcciones(&raiz),
            responden: Default::default(),
            fase: Fase::Nada,
            campo: None,
            ver_codigo: false,
            ver_codigo_desde: None,
            qr_emparejar: None,
            permiso_red: None,
            pidiendo_permiso: false,
            saliendo: false,
            registro: Vec::new(),
            mi_direccion: match (ip_local(), puerto) {
                (Some(ip), Some(p)) => format!("{ip}:{p}"),
                _ => String::new(),
            },
            desplazamiento: 0.0,
            alto_contenido: 0.0,
            sub: Sub::Portada,
            turnos: 0,
            desplazamiento_portada: 0.0,
            tx: tx.clone(),
        };
        // El cortafuegos, en un hilo (COM tarda un poco): si bloquea, la
        // portada lo dice con su boton.
        {
            let tx = tx.clone();
            let _ = std::thread::Builder::new()
                .name("sincro-permiso-red".into())
                .spawn(move || {
                    let _ = tx.send(Aviso::PermisoRed(permiso_de_red()));
                });
        }
        Ok(EnElChat {
            pantalla,
            tx,
            rx,
            rx_novedad,
            _mirando: mirando,
            puerto,
            zonas: Vec::new(),
            sucio: true,
        })
    }

    /// Si algo de dentro se mueve solo (la barra sin total, un circulito):
    /// quien la hospeda vuelve pronto a pintar.
    pub(crate) fn animando(&self) -> bool {
        self.pantalla.animando()
    }

    /// **Una vuelta del bucle de quien la hospeda**: lo pedido desde fuera,
    /// el QR que caduca y lo que cuentan los hilos. Devuelve si hay que
    /// repintar.
    pub(crate) fn vuelta(&mut self, textos: &Catalogo) -> bool {
        let pantalla = &mut self.pantalla;
        // El QR de emparejar no se queda a la vista: pasado su rato, se
        // ocultan el y el codigo.
        if pantalla.ver_codigo_desde.is_some_and(|d| {
            d.elapsed().as_millis() as i64 > pindesk_sincro::emparejar::VIGENCIA_QR_MS
        }) {
            ocultar_codigo(pantalla);
            self.sucio = true;
        }
        // Lo que pidieron desde fuera («Enviar por Wi-Fi» desde el menu de
        // un mensaje, la papelera, compartir un chat...). Se mira en CADA
        // vuelta y no solo al nacer: quien lo deja despierta al chat y el
        // pedido se recoge aqui sin que el usuario tenga que tocar nada.
        if let Some(pedido) = tomar_pedido() {
            // Lo de encima estorba a lo que se acaba de pedir.
            pantalla.fase = Fase::Nada;
            pantalla.campo = None;
            pantalla.saliendo = false;
            let cx = pantalla.contexto();
            match pedido {
                Pedido::Enviar(rutas) => pantalla.entrar(|t| {
                    Sub::Enviar(Box::new(enviar_wifi::Enviar::con_archivos(t, rutas, &cx)))
                }),
                Pedido::Compartir { chat, nombre } => pantalla.entrar(|t| {
                    Sub::Compartidos(Box::new(compartidos_ui::Personas::de_chat(
                        t, &cx, chat, nombre,
                    )))
                }),
                Pedido::EntrarEnChat => pantalla.entrar(|t| {
                    Sub::Compartidos(Box::new(compartidos_ui::Personas::entrar(t, &cx)))
                }),
                Pedido::Copias => {
                    // Si ya estaba en copias se vuelve a leer: puede que se
                    // acabe de borrar algo desde el chat.
                    let raiz = pantalla.raiz.clone();
                    pantalla.entrar(|_| Sub::Copias(Box::new(copias_ui::Copias::nuevo(raiz))));
                }
            }
            self.sucio = true;
        }
        // Lo que cuenta el servicio de presencia, traducido a lo de aqui.
        while let Ok(n) = self.rx_novedad.try_recv() {
            let _ = self.tx.send(match n {
                presencia::Novedad::Identidad => Aviso::Identidad,
                presencia::Novedad::Responde(id, si) => Aviso::Responde(id, si),
                presencia::Novedad::Registro(t) => Aviso::Registro(t),
            });
        }
        while let Ok(aviso) = self.rx.try_recv() {
            atender_aviso(pantalla, aviso, textos);
            self.sucio = true;
        }
        if pantalla.animando() {
            self.sucio = true;
        }
        std::mem::take(&mut self.sucio)
    }

    /// **Un evento**, con `local` que lleva un punto de la pantalla a esta
    /// pantalla (fisicos, desde su esquina); `alto`, lo que mide a la vista
    /// (fisicos). `dueno` es la ventana de los dialogos del sistema (elegir
    /// ficheros).
    pub(crate) fn evento(
        &mut self,
        evento: &EventoOverlay,
        local: impl Fn(Punto) -> Punto,
        alto: f32,
        escala: u32,
        dueno: windows::Win32::Foundation::HWND,
    ) -> Salida {
        let pantalla = &mut self.pantalla;
        let tx = &self.tx;
        let puerto = self.puerto;
        self.sucio = true;
        match *evento {
            EventoOverlay::Tecla { vk: 0x1B, .. } => {
                // Escape cierra lo de encima antes que la pantalla, como el
                // «atras» del movil.
                if pantalla.campo.is_some() || pantalla.saliendo {
                    pantalla.campo = None;
                    pantalla.saliendo = false;
                } else if pantalla.fase != Fase::Nada {
                    pantalla.fase = Fase::Nada;
                } else if let Sub::Aparatos(a) = &mut pantalla.sub {
                    // De la confirmacion o de las casillas, a la lista.
                    if aparatos_ui::tocar(a, aparatos_ui::Toque::Atras)
                        == aparatos_ui::Salida::Fuera
                    {
                        pantalla.volver();
                    }
                } else if !matches!(pantalla.sub, Sub::Portada) {
                    pantalla.volver();
                } else {
                    return Salida::Cerrar;
                }
            }
            EventoOverlay::Tecla { vk: 0x0D, .. } => {
                if pantalla.campo.is_some() {
                    aceptar_campo(pantalla, tx, puerto);
                } else {
                    pantalla.tecla(Tecla::Intro);
                }
            }
            // Ctrl+V: en el ordenador no hay camara, y pegar el texto del QR
            // que alguien mando es lo que la sustituye.
            EventoOverlay::Tecla {
                vk: 0x56,
                ctrl: true,
                ..
            } => {
                if let Some(pindesk_codec::ContenidoPortapapeles::Texto(t)) = pindesk_codec::leer()
                {
                    if let Some(c) = pantalla.campo.as_mut() {
                        // Donde esta la rayita (sobre lo elegido), en una
                        // linea y hasta el tope de la caja.
                        c.activa().pegar_texto(t.trim());
                    } else {
                        pantalla.tecla(Tecla::Pegar(t));
                    }
                }
            }
            EventoOverlay::Tecla { vk: 0x09, .. } => {
                if let Some(c) = pantalla.campo.as_mut()
                    && c.que == QueCampo::Codigo
                {
                    c.en_extra = !c.en_extra;
                }
            }
            // Las teclas de caja de texto: todos los campos son la caja
            // comun (el dialogo, Recibir, Enviar, los chats compartidos); si
            // nadie la quiere, Retroceso sigue como `Borrar`.
            EventoOverlay::Tecla {
                vk, shift, ctrl, ..
            } if CajaLinea::es_suya(vk, shift, ctrl) && pantalla.tecla_de_caja(vk, shift, ctrl) => {
            }
            EventoOverlay::Tecla { vk: 0x08, .. } => {
                if pantalla.campo.is_none() {
                    pantalla.tecla(Tecla::Borrar);
                }
            }
            EventoOverlay::Caracter(ch) if !ch.is_control() => {
                if let Some(c) = pantalla.campo.as_mut() {
                    c.activa().caracter(ch);
                } else {
                    pantalla.tecla(Tecla::Letra(ch));
                }
            }
            EventoOverlay::Rueda(d) => {
                let visible = alto - BARRA * escala as f32 / 100.0;
                let tope = (pantalla.alto_contenido - visible).max(0.0);
                pantalla.desplazamiento =
                    (pantalla.desplazamiento - d as f32 * 0.5).clamp(0.0, tope);
            }
            EventoOverlay::BotonPulsado(p) => {
                let l = local(p);
                // En una caja de texto: la rayita donde cae el clic, y
                // arrastrando se elige, como en cualquier caja.
                let shift = pindesk_shell::entrada::modificadores_pulsados().shift;
                if pantalla.pulsar_en_caja(l, shift) {
                    return Salida::Sigue;
                }
                let (x, y) = (l.x as f32, l.y as f32);
                let accion = self
                    .zonas
                    .iter()
                    .rev()
                    .find(|(r, _)| x >= r.x && x < r.x + r.ancho && y >= r.y && y < r.y + r.alto)
                    .map(|(_, a)| a.clone());
                match accion {
                    Some(Accion::Cerrar) => return Salida::Cerrar,
                    Some(a) => atender(a, pantalla, tx, puerto, &|| {
                        pindesk_shell::elegir::pedir_ficheros(dueno)
                    }),
                    None => {}
                }
            }
            EventoOverlay::RatonMovido(p) => {
                self.sucio = pantalla.arrastrar_en_caja(local(p));
            }
            EventoOverlay::BotonSoltado(_) => {
                self.sucio = pantalla.soltar_caja();
            }
            _ => self.sucio = false,
        }
        Salida::Sigue
    }

    /// **La pinta** en `ancho` x `alto` (fisicos) desde la esquina de
    /// arriba a la izquierda de lo que haya puesto quien llama (su origen,
    /// ya corrido). Apunta lo pulsable.
    pub(crate) fn pintar(
        &mut self,
        p: &Pintor,
        ancho: u32,
        alto: u32,
        escala: u32,
        textos: &Catalogo,
    ) {
        self.zonas.clear();
        let marco = Rect {
            x: 0,
            y: 0,
            ancho,
            alto,
        };
        pintar(
            p,
            marco,
            escala,
            textos,
            &mut self.pantalla,
            &mut self.zonas,
        );
    }
}

/// Lo que cuenta un hilo, en la pantalla.
fn atender_aviso(pantalla: &mut Pantalla, aviso: Aviso, textos: &Catalogo) {
    match aviso {
        Aviso::Fase(f) => pantalla.fase = f,
        Aviso::Responde(id, si) => {
            pantalla.responden.insert(id, si);
        }
        Aviso::Compartidos(turno, n) => {
            let cx = pantalla.contexto();
            if let Sub::Compartidos(c) = &mut pantalla.sub
                && c.turno == turno
            {
                compartidos_ui::novedad(c, n, &cx);
            }
        }
        Aviso::Identidad => {
            if let Ok(i) = leer_identidad(&pantalla.raiz) {
                pantalla.identidad = i;
            }
            pantalla.direcciones = leer_direcciones(&pantalla.raiz);
            // La lista de un chat compartido pudo cambiar (alguien entro,
            // salio o llego por la red).
            let cx = pantalla.contexto();
            if let Sub::Compartidos(c) = &mut pantalla.sub {
                c.releer(&cx);
            }
            // Y la de los aparatos del grupo (llego un saludo, una baja).
            if let Sub::Aparatos(a) = &mut pantalla.sub {
                a.releer();
            }
        }
        Aviso::Registro(linea) => {
            pantalla.registro.insert(0, linea);
            pantalla.registro.truncate(5);
        }
        Aviso::PermisoRed(v) => pantalla.permiso_red = v,
        Aviso::PermisoDado(r) => {
            pantalla.pidiendo_permiso = false;
            let texto = textos.t(permiso_red::clave_del_texto(r));
            pantalla.fase = if r == permiso_red::Resultado::Hecho {
                Fase::Terminado {
                    titulo: textos.t("sinc-red-listo"),
                    texto,
                    aviso: None,
                    trajo: false,
                }
            } else {
                Fase::Fallo(texto)
            };
        }
        Aviso::Recibir(turno, estado) => {
            if let Sub::Recibir(r) = &mut pantalla.sub
                && r.turno == turno
            {
                r.estado = estado;
            }
        }
        Aviso::Enviar(turno, n) => {
            let cx = pantalla.contexto();
            if let Sub::Enviar(s) = &mut pantalla.sub
                && s.turno == turno
            {
                enviar_wifi::novedad(s, n, &cx);
            }
        }
        Aviso::Elegir {
            otro,
            pregunta,
            responde,
        } => {
            // Mientras se elige no hay dialogo encima: la lista es la
            // pantalla, como en el movil.
            pantalla.fase = Fase::Nada;
            pantalla.campo = None;
            pantalla.entrar(|_| {
                Sub::Elegir(Box::new(elegir::Eligiendo::nuevo(otro, pregunta, responde)))
            });
        }
    }
}

fn atender(
    accion: Accion,
    s: &mut Pantalla,
    tx: &mpsc::Sender<Aviso>,
    puerto: Option<u16>,
    elegir: &dyn Fn() -> Vec<PathBuf>,
) {
    match accion {
        Accion::Cerrar => {}
        Accion::Renombrar => {
            s.campo = Some(Campo::nuevo(
                QueCampo::Nombre,
                s.identidad.yo.nombre.clone(),
            ))
        }
        Accion::Unirme => s.campo = Some(Campo::nuevo(QueCampo::Codigo, String::new())),
        Accion::ConectarDireccion => {
            s.campo = Some(Campo::nuevo(QueCampo::Direccion, String::new()))
        }
        Accion::CampoPrincipal => {
            if let Some(c) = s.campo.as_mut() {
                c.en_extra = false;
            }
        }
        Accion::CampoExtra => {
            if let Some(c) = s.campo.as_mut() {
                c.en_extra = true;
            }
        }
        Accion::Aceptar => aceptar_campo(s, tx, puerto),
        Accion::Cancelar => {
            s.campo = None;
            s.saliendo = false;
        }
        Accion::CrearGrupo => match crear_grupo(&s.raiz) {
            Ok(i) => s.identidad = i,
            Err(e) => s.fase = Fase::Fallo(e.to_string()),
        },
        Accion::VerCodigo => {
            if s.ver_codigo {
                ocultar_codigo(s);
            } else {
                s.ver_codigo = true;
                s.ver_codigo_desde = Some(std::time::Instant::now());
                s.qr_emparejar = enlace_de_emparejar(s).and_then(|t| crate::recibir::qr_de(&t));
            }
        }
        Accion::DarPermisoRed => {
            if !s.pidiendo_permiso {
                s.pidiendo_permiso = true;
                let tx = tx.clone();
                let _ = std::thread::Builder::new()
                    .name("sincro-dar-permiso".into())
                    .spawn(move || {
                        let r = permiso_red::dar_permiso();
                        let _ = tx.send(Aviso::PermisoRed(permiso_de_red()));
                        let _ = tx.send(Aviso::PermisoDado(r));
                    });
            }
        }
        Accion::SalirDelGrupo => s.saliendo = true,
        Accion::ConfirmarSalir => {
            s.saliendo = false;
            ocultar_codigo(s);
            match salir_del_grupo(&s.raiz) {
                Ok(i) => {
                    s.identidad = i;
                    s.responden.clear();
                }
                Err(e) => s.fase = Fase::Fallo(e.to_string()),
            }
        }
        Accion::SincronizarCon(nombre, host, p) => {
            lanzar_vuelta(&s.raiz, tx, host, p, nombre, puerto)
        }
        Accion::SincronizarConTodos(lista) => {
            lanzar_con_todos(&s.raiz, tx, lista, puerto, None, true)
        }
        Accion::Elegir(toque) => {
            if let Sub::Elegir(el) = &mut s.sub
                && elegir::tocar(el, toque)
            {
                s.volver();
            }
        }
        Accion::AbrirEntrarChat => {
            let cx = s.contexto();
            s.entrar(|t| Sub::Compartidos(Box::new(compartidos_ui::Personas::entrar(t, &cx))))
        }
        Accion::Compartidos(toque) => {
            let cx = s.contexto();
            if let Sub::Compartidos(c) = &mut s.sub
                && compartidos_ui::tocar(c, toque, &cx)
            {
                s.volver();
            }
        }
        Accion::AbrirRecibir => {
            s.entrar(|t| Sub::Recibir(Box::new(recibir_wifi::Recibir::nuevo(t))))
        }
        Accion::Volver => s.volver(),
        Accion::Recibir(toque) => {
            let cx = s.contexto();
            if let Sub::Recibir(r) = &mut s.sub
                && recibir_wifi::tocar(r, toque, &cx)
            {
                s.volver();
            }
        }
        Accion::AbrirEnviar => s.entrar(|t| Sub::Enviar(Box::new(enviar_wifi::Enviar::nuevo(t)))),
        Accion::AbrirNube => {
            let raiz = s.raiz.clone();
            s.entrar(|_| Sub::Nube(Box::new(nube_ui::Ajustes::nuevo(raiz))));
        }
        Accion::Nube(toque) => {
            if let Sub::Nube(n) = &mut s.sub {
                nube_ui::tocar(n, toque);
            }
        }
        Accion::AbrirCopias => {
            let raiz = s.raiz.clone();
            s.entrar(|_| Sub::Copias(Box::new(copias_ui::Copias::nuevo(raiz))));
        }
        Accion::Copias(toque) => {
            if let Sub::Copias(c) = &mut s.sub
                && copias_ui::tocar(c, toque)
            {
                s.volver();
            }
        }
        Accion::AbrirAparatos => {
            let raiz = s.raiz.clone();
            s.entrar(|_| Sub::Aparatos(Box::new(aparatos_ui::Aparatos::nuevo(raiz))));
        }
        // Desde la portada, directo a la confirmacion (y de vuelta al decidir).
        Accion::QuitarAparato(id) => {
            let raiz = s.raiz.clone();
            s.entrar(|_| Sub::Aparatos(Box::new(aparatos_ui::Aparatos::preguntar(raiz, &id))));
        }
        Accion::QuitarDuplicados => {
            let raiz = s.raiz.clone();
            s.entrar(|_| {
                Sub::Aparatos(Box::new(aparatos_ui::Aparatos::preguntar_duplicados(raiz)))
            });
        }
        Accion::Aparatos(toque) => {
            let Sub::Aparatos(a) = &mut s.sub else {
                return;
            };
            let salida = aparatos_ui::tocar(a, toque);
            let acabado = a.acabado();
            match salida {
                aparatos_ui::Salida::Sigue => {}
                aparatos_ui::Salida::Fuera => s.volver(),
                aparatos_ui::Salida::Quitados(ids) => {
                    // Fuera de la lista y de lo que se busca; la baja viaja
                    // al resto en el proximo saludo.
                    if let Ok(i) = leer_identidad(&s.raiz) {
                        s.identidad = i;
                    }
                    s.direcciones = leer_direcciones(&s.raiz);
                    for id in &ids {
                        s.responden.remove(id);
                    }
                    presencia::difundir(presencia::Novedad::Identidad);
                }
            }
            if acabado && matches!(s.sub, Sub::Aparatos(_)) {
                s.volver();
            }
        }
        Accion::Enviar(toque) => {
            let cx = s.contexto();
            if let Sub::Enviar(e) = &mut s.sub
                && enviar_wifi::tocar(e, toque, &cx, elegir, &s.responden)
            {
                s.volver();
            }
        }
        Accion::CerrarFase => s.fase = Fase::Nada,
        Accion::Detener => {
            pindesk_sincro::turno::detener(ahora_ms());
            s.fase = Fase::Trabajando(textos().t("sinc-deteniendo"));
        }
    }
}

/// Lo que se dice al pararla (`SincronizarActivity` de Android).
pub(crate) fn detenida() -> String {
    textos().t("sinc-detenida")
}

fn aceptar_campo(s: &mut Pantalla, tx: &mpsc::Sender<Aviso>, puerto: Option<u16>) {
    let Some(c) = s.campo.take() else {
        return;
    };
    match c.que {
        QueCampo::Nombre => {
            let nombre = c.texto.trim().to_string();
            if nombre.is_empty() {
                s.campo = Some(c);
                return;
            }
            match renombrar(&s.raiz, &nombre) {
                Ok(i) => s.identidad = i,
                Err(e) => s.fase = Fase::Fallo(e.to_string()),
            }
        }
        QueCampo::Codigo => {
            let codigo = pindesk_sincro::codigo::limpiar(&c.texto);
            if !codigo_valido(&codigo) {
                s.campo = Some(Campo {
                    en_extra: false,
                    ..c
                });
                return;
            }
            // La direccion es solo para cuando no lo encuentra: vacia, se
            // busca por la red; escrita y mal, se vuelve a ella.
            let direccion = partir_direccion(&c.extra);
            if direccion.is_none() && !c.extra.trim().is_empty() {
                s.campo = Some(Campo {
                    en_extra: true,
                    ..c
                });
                return;
            }
            lanzar_union(&s.raiz, tx, codigo, direccion, puerto);
        }
        QueCampo::Direccion => {
            let Some((host, p)) = partir_direccion(&c.texto) else {
                s.campo = Some(c);
                return;
            };
            lanzar_vuelta(&s.raiz, tx, host.clone(), p, host, puerto);
        }
    }
}

/// Oculta el codigo y su QR.
fn ocultar_codigo(s: &mut Pantalla) {
    s.ver_codigo = false;
    s.ver_codigo_desde = None;
    s.qr_emparejar = None;
}

/// **El enlace del QR de emparejar** (`pindesk_sincro::emparejar::Enlace`):
/// el codigo del grupo, las direcciones de este equipo en la red local, su
/// puerto y su nombre, y hasta cuando vale. Quien lo escanea con la camara
/// abre PinDesk, que se une llamando aqui sin buscar nada (docs/emparejar.md).
fn enlace_de_emparejar(s: &Pantalla) -> Option<String> {
    use pindesk_sincro::emparejar::{Enlace, VIGENCIA_QR_MS, direcciones_para_el_enlace};
    let codigo = s.identidad.codigo.clone()?;
    let ips: Vec<std::net::Ipv4Addr> = pindesk_shell::red::interfaces_ipv4()
        .into_iter()
        .map(|(ip, _)| ip)
        .collect();
    Some(
        Enlace {
            codigo,
            hosts: direcciones_para_el_enlace(&ips),
            puerto: presencia::puerto().unwrap_or(pindesk_sincro::PUERTO),
            nombre: s.identidad.yo.nombre.clone(),
            expira: Some(ahora_ms() + VIGENCIA_QR_MS),
        }
        .texto(),
    )
}

// ------------------------------------------------------------ identidad

fn nombre_del_equipo() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PinDesk".into())
}

fn leer_identidad(raiz: &Path) -> std::io::Result<Identidad> {
    Identidad::leer_o_crear(raiz, &nombre_del_equipo())
}

/// La hora de los relojes de los dos aparatos: milisegundos desde 1970 en
/// UTC, como `System.currentTimeMillis()`. No la local: con ella el desfase
/// saldria de horas en cuanto el movil estuviera en otra zona.
/// La hora para nombres y sellos de fuera de este modulo (`al_frente`).
pub(crate) fn ahora_para_nombres() -> i64 {
    ahora_ms()
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

/// Un codigo de grupo nuevo con el azar del sistema. Se descartan los bytes
/// que sesgarian el reparto: 248 es el mayor multiplo de 31 que cabe en un
/// byte, y sin esto los primeros ocho signos saldrian mas que los demas.
fn codigo_nuevo() -> Option<String> {
    let signos: Vec<char> = pindesk_sincro::codigo::SIGNOS.chars().collect();
    let tope = 256 / signos.len() * signos.len();
    let mut salida = String::new();
    while salida.len() < pindesk_sincro::codigo::LARGO {
        let mut b = [0u8; 16];
        if !pindesk_shell::azar(&mut b) {
            return None;
        }
        for x in b {
            if (x as usize) < tope && salida.len() < pindesk_sincro::codigo::LARGO {
                salida.push(signos[x as usize % signos.len()]);
            }
        }
    }
    Some(salida)
}

/// `Disco.crearGrupo`: este aparato dentro, con la letra `a`.
fn crear_grupo(raiz: &Path) -> Result<Identidad> {
    let actual = leer_identidad(raiz)?;
    let codigo = codigo_nuevo().context("el sistema no dio azar para el codigo")?;
    let mut yo = actual.yo.clone();
    yo.letra = Some("a".into());
    yo.desde = ahora_ms();
    let nueva = Identidad {
        yo: yo.clone(),
        codigo: Some(codigo),
        miembros: vec![yo],
        bajas: Vec::new(),
        resto: actual.resto,
    };
    nueva.guardar(raiz)?;
    Ok(nueva)
}

/// `Disco.salirDelGrupo`: lo acordado con los demas se olvida, y si vuelve
/// a entrar la primera vuelta se hace como la primera vez.
fn salir_del_grupo(raiz: &Path) -> Result<Identidad> {
    let actual = leer_identidad(raiz)?;
    let mut yo = actual.yo.clone();
    yo.letra = None;
    yo.desde = 0;
    let nueva = Identidad {
        yo,
        codigo: None,
        miembros: Vec::new(),
        bajas: Vec::new(),
        resto: actual.resto,
    };
    nueva.guardar(raiz)?;
    let _ = std::fs::remove_dir_all(carpeta_sincro(raiz).join("base"));
    Ok(nueva)
}

/// `Disco.renombrar`: el nombre cambia tambien en su ficha de miembro.
fn renombrar(raiz: &Path, nombre: &str) -> Result<Identidad> {
    let mut actual = leer_identidad(raiz)?;
    actual.yo.nombre = nombre.to_string();
    let yo = actual.yo.clone();
    for m in actual.miembros.iter_mut().filter(|m| m.id == yo.id) {
        *m = yo.clone();
    }
    actual.guardar(raiz)?;
    Ok(actual)
}

/// La ficha guardada al cable y de vuelta, sin perder nada: su tipo y lo que
/// no se conoce (el `resto`) viajan tal cual.
fn al_cable(a: &Aparato) -> m::Aparato {
    m::Aparato {
        id: a.id.clone(),
        nombre: a.nombre.clone(),
        letra: a.letra.clone(),
        desde: a.desde,
        tipo: a.tipo.clone(),
        resto: a.resto.clone(),
    }
}

fn del_cable(a: &m::Aparato) -> Aparato {
    Aparato {
        id: a.id.clone(),
        nombre: a.nombre.clone(),
        letra: a.letra.clone(),
        desde: a.desde,
        tipo: a.tipo.clone(),
        resto: a.resto.clone(),
    }
}

#[cfg(test)]
/// `Grupo.juntar`: por id; de uno repetido gana el que habla por si mismo.
fn juntar(
    mios: &[Aparato],
    suyos: &[m::Aparato],
    quien_habla: Option<&m::Aparato>,
) -> Vec<Aparato> {
    let mut salida: Vec<Aparato> = mios.to_vec();
    for a in suyos {
        if !salida.iter().any(|x| x.id == a.id) {
            salida.push(del_cable(a));
        }
    }
    if let Some(q) = quien_habla {
        match salida.iter_mut().find(|x| x.id == q.id) {
            Some(x) => *x = del_cable(q),
            None => salida.push(del_cable(q)),
        }
    }
    salida
}

/// **Una letra repetida se arregla sola** (`grupo::sin_letra_repetida`): si
/// otro del grupo que entro antes tiene mi letra, me pongo la primera libre,
/// en mi ficha y en la mia de los miembros. Lo demas (y lo que no viaja, el
/// `resto`) se queda como estaba.
fn con_letra_propia(mut i: Identidad) -> Identidad {
    let cable = pindesk_sincro::disco::Identidad {
        yo: al_cable(&i.yo),
        codigo: i.codigo.clone(),
        miembros: i.miembros.iter().map(al_cable).collect(),
        bajas: i.bajas.clone(),
    };
    let Some(nueva) = pindesk_sincro::grupo::sin_letra_repetida(&cable) else {
        return i;
    };
    i.yo.letra = nueva.yo.letra;
    let yo = i.yo.clone();
    match i.miembros.iter_mut().find(|m| m.id == yo.id) {
        Some(m) => m.letra = yo.letra.clone(),
        None => i.miembros.push(yo),
    }
    i
}

/// Los miembros tal como se guardan, o yo solo si la lista esta vacia: asi
/// lo hace el movil (`miembros.ifEmpty { listOf(yo) }`).
fn miembros_o_yo(id: &Identidad) -> Vec<Aparato> {
    if id.miembros.is_empty() {
        vec![id.yo.clone()]
    } else {
        id.miembros.clone()
    }
}

#[cfg(test)]
use pindesk_sincro::grupo::sena::libre as letra_libre;
use pindesk_sincro::grupo::{legible, valido as codigo_valido};

/// `partirDireccion` del movil: `192.168.1.20:47474`, o sin puerto y va el
/// de siempre.
fn partir_direccion(texto: &str) -> Option<(String, u16)> {
    let t = texto.trim();
    if t.is_empty() {
        return None;
    }
    match t.split_once(':') {
        Some((h, p)) => Some((h.to_string(), p.trim().parse().ok()?)),
        None => Some((t.to_string(), pindesk_sincro::PUERTO)),
    }
}

/// `haceCuanto`: sin horas exactas, que no hacen falta para decidir.
fn hace_cuanto(textos: &Catalogo, cuando: i64, ahora: i64) -> String {
    let min = (ahora - cuando).max(0) / 60_000;
    let con = |clave: &str, n: i64| {
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("n", n);
        textos.t_args(clave, &args)
    };
    match min {
        0 => textos.t("bandeja2-hace-nada"),
        1..=59 => con("bandeja2-hace-min", min),
        60..=1439 => con("bandeja2-hace-h", min / 60),
        1440..=2879 => textos.t("bandeja2-ayer"),
        _ => con("bandeja2-hace-dias", min / 1440),
    }
}

// ----------------------------------------------------- direcciones y fechas

fn carpeta_sincro(raiz: &Path) -> PathBuf {
    raiz.join("sincro")
}

/// `sincro/direcciones.txt`, el mismo formato que el movil: id, host y
/// puerto separados por tabuladores.
fn leer_direcciones(raiz: &Path) -> Vec<(String, String, u16)> {
    std::fs::read_to_string(carpeta_sincro(raiz).join("direcciones.txt"))
        .map(|t| leer_direcciones_de(&t))
        .unwrap_or_default()
}

fn leer_direcciones_de(texto: &str) -> Vec<(String, String, u16)> {
    texto
        .lines()
        .filter_map(|l| {
            let mut p = l.split('\t');
            let (id, host) = (p.next()?, p.next()?);
            let puerto = p.next()?.trim().parse().ok()?;
            Some((id.to_string(), host.to_string(), puerto))
        })
        .collect()
}

fn apuntar_direccion(raiz: &Path, id: &str, host: &str, puerto: u16) {
    if puerto == 0 || host.is_empty() {
        return;
    }
    let mut todas = leer_direcciones(raiz);
    todas.retain(|(i, _, _)| i != id);
    todas.push((id.to_string(), host.to_string(), puerto));
    let texto: String = todas
        .iter()
        .map(|(i, h, p)| format!("{i}\t{h}\t{p}\n"))
        .collect();
    let carpeta = carpeta_sincro(raiz);
    let _ = std::fs::create_dir_all(&carpeta);
    let _ = std::fs::write(carpeta.join("direcciones.txt"), texto);
}

/// `Disco.ultimaVez`: `sincro/elegidos/<id>.cuando`.
fn ultima_vez(raiz: &Path, otro: &str) -> i64 {
    // La misma que apunta la sincronizacion al acabar cada chat.
    DiscoPc::nuevo(raiz).ultima_vez(otro)
}

/// `Disco.apuntarVisto`: `sincro/elegidos/<id>.visto`, para «Aparatos del
/// grupo» (cuando se vio por ultima vez).
fn apuntar_visto(raiz: &Path, otro: &str) {
    let _ = DiscoPc::nuevo(raiz).apuntar_visto(otro, ahora_ms());
}

fn ip_local() -> Option<String> {
    let s = std::net::UdpSocket::bind(("0.0.0.0", 0)).ok()?;
    s.connect(("8.8.8.8", 53)).ok()?;
    Some(s.local_addr().ok()?.ip().to_string())
}

// ------------------------------------------------------------------ la red

fn nonce() -> Option<[u8; pindesk_sincro::canal::NONCE]> {
    let mut n = [0u8; pindesk_sincro::canal::NONCE];
    pindesk_shell::azar(&mut n).then_some(n)
}

fn mandar<F: Read + Write, T: serde::Serialize>(c: &mut Canal<F>, cosa: &T) -> Result<()> {
    let json = serde_json::to_vec(cosa)?;
    c.mandar(Tipo::Json, &json)?;
    Ok(())
}

fn leer_respuesta<F: Read + Write>(c: &mut Canal<F>) -> Result<Respuesta> {
    let (tipo, datos) = c.recibir()?;
    anyhow::ensure!(tipo == Tipo::Json, "se esperaba una respuesta");
    let r: Respuesta = serde_json::from_slice(&datos)?;
    if let Some(e) = r.error {
        anyhow::bail!(e);
    }
    Ok(r)
}

/// `Red.conectar`: 8 s para llegar y 2 min de espera, que mientras el otro
/// decide no llega nada.
fn conectar(host: &str, puerto: u16) -> Result<TcpStream> {
    let dir = (host, puerto)
        .to_socket_addrs()?
        .next()
        .context("direccion sin resolver")?;
    let s = TcpStream::connect_timeout(&dir, Duration::from_secs(8))?;
    s.set_read_timeout(Some(Duration::from_secs(120)))?;
    s.set_nodelay(true)?;
    Ok(s)
}

/// `Red.sondear`: un «PING» y esperar el «PONG».
fn sondear_uno(host: &str, puerto: u16) -> bool {
    let Some(dir) = (host, puerto)
        .to_socket_addrs()
        .ok()
        .and_then(|mut d| d.next())
    else {
        return false;
    };
    let Ok(mut s) = TcpStream::connect_timeout(&dir, Duration::from_millis(1200)) else {
        return false;
    };
    let _ = s.set_read_timeout(Some(Duration::from_millis(1500)));
    if s.write_all(pindesk_sincro::SONDA).is_err() {
        return false;
    }
    let mut b = [0u8; 4];
    s.read_exact(&mut b).is_ok() && &b == pindesk_sincro::SONDA_RESPUESTA
}

/// K6: la direccion buena para llamar a `nombre`, sabiendo la que habia al
/// pintar. Si no contesta, se busca por la red y lo encontrado se apunta
/// (`AlDia.aparatos`, ver `al_dia`). Sin rastro de el, el mismo error que
/// daria la conexion, pero sin esperar los 8 s de agotarla.
/// Los del grupo que se anuncian ahora en la red (3 s de mDNS), menos este
/// equipo. Sin grupo, nadie: sin etiqueta no se sabe a quien buscar.
fn vistos_del_grupo(x: &Identidad) -> Vec<al_dia::Visto> {
    let Some(codigo) = x.codigo.as_deref() else {
        return Vec::new();
    };
    let etiqueta = etiqueta_de(codigo);
    pindesk_shell::mdns::buscar(TIPO_MDNS, Duration::from_secs(3))
        .unwrap_or_default()
        .iter()
        .filter(|v| es_del_grupo(v, &etiqueta, &x.yo.id))
        .map(|v| al_dia::Visto {
            id: v.datos.get("id").cloned().unwrap_or_default(),
            nombre: v.datos.get("n").cloned().unwrap_or_default(),
            host: v.host.to_string(),
            puerto: v.puerto,
        })
        .collect()
}

fn llegar(raiz: &Path, host: &str, puerto: u16, nombre: &str) -> Result<(String, u16)> {
    let identidad = leer_identidad(raiz).ok();
    // El id sale de la direccion apuntada; si no, del nombre en el grupo.
    let id = leer_direcciones(raiz)
        .into_iter()
        .find(|(_, h, p)| h == host && *p == puerto)
        .map(|(i, _, _)| i)
        .or_else(|| {
            identidad.as_ref().and_then(|x| {
                x.miembros
                    .iter()
                    .find(|m| m.nombre == nombre && m.id != x.yo.id)
                    .map(|m| m.id.clone())
            })
        });
    let buscar = || identidad.as_ref().map(vistos_del_grupo).unwrap_or_default();
    match al_dia::donde_esta(id.as_deref(), nombre, host, puerto, sondear_uno, buscar) {
        al_dia::Donde::LaDeSiempre => Ok((host.to_string(), puerto)),
        al_dia::Donde::Nueva { host, puerto } => {
            tracing::info!(%nombre, %host, puerto, "sincro: el otro cambio de direccion");
            if let Some(i) = &id {
                apuntar_direccion(raiz, i, &host, puerto);
            }
            Ok((host, puerto))
        }
        // Lo mismo que diria agotar la conexion («No se pudo llegar a…»),
        // sin los 8 s de esperarla.
        al_dia::Donde::NoEsta => {
            Err(std::io::Error::from(std::io::ErrorKind::HostUnreachable).into())
        }
    }
}

/// Los recordados, comprobados cada cuatro segundos mientras alguien mira la
/// ventana, como en el movil: asi un aparato conocido aparece al momento. Sin
/// nadie delante se espacia (ver `presencia::espera_de_la_sonda`): buscar por
/// la red cuesta, y el movil tampoco busca con la pantalla cerrada.
fn sondear(raiz: PathBuf, vivo: Arc<AtomicBool>) {
    let _ = std::thread::Builder::new()
        .name("sincro-sonda".into())
        .spawn(move || {
            // En los nucleos eficientes (EcoQoS): no tiene prisa.
            pindesk_sistema::hilo_de_fondo();
            let mut etiqueta = (String::new(), String::new());
            // La identidad, releida solo cuando cambia (version del proceso o
            // fecha del fichero), no a cada vuelta.
            let mut leida = pindesk_proyecto::identidad::Leida::nueva(&raiz, &nombre_del_equipo());
            while vivo.load(Ordering::SeqCst) {
                if let Some(id) = leida.al_dia().0.cloned()
                    && let Some(codigo) = id.codigo.clone()
                {
                    // Primero la red: lo que anuncia la etiqueta del grupo
                    // se apunta con su direccion, que es lo que hace que
                    // aparezca sin haberla tecleado nunca.
                    if etiqueta.0 != codigo {
                        etiqueta = (codigo.clone(), etiqueta_de(&codigo));
                    }
                    if let Ok(vistos) =
                        pindesk_shell::mdns::buscar(TIPO_MDNS, Duration::from_secs(3))
                    {
                        for v in vistos
                            .iter()
                            .filter(|v| es_del_grupo(v, &etiqueta.1, &id.yo.id))
                        {
                            let Some(otro) = v.datos.get("id") else {
                                continue;
                            };
                            // Un quitado del grupo (`quitar_aparatos`) se
                            // sigue anunciando con la etiqueta: ni se apunta.
                            let es_miembro = id.miembros.iter().any(|x| x.id == *otro);
                            if !es_miembro && id.bajas.iter().any(|b| b.id == *otro) {
                                continue;
                            }
                            apuntar_direccion(&raiz, otro, &v.host.to_string(), v.puerto);
                            if es_miembro {
                                apuntar_visto(&raiz, otro);
                            }
                        }
                        presencia::difundir(presencia::Novedad::Identidad);
                    }
                    let dirs = leer_direcciones(&raiz);
                    let mut responden = std::collections::BTreeMap::new();
                    for miembro in id.miembros.iter().filter(|x| x.id != id.yo.id) {
                        if let Some((_, h, p)) = dirs.iter().find(|(i, _, _)| *i == miembro.id) {
                            let si = sondear_uno(h, *p);
                            // Visto por ultima vez: contestar tambien cuenta.
                            if si {
                                apuntar_visto(&raiz, &miembro.id);
                            }
                            responden.insert(miembro.id.clone(), si);
                            presencia::difundir(presencia::Novedad::Responde(
                                miembro.id.clone(),
                                si,
                            ));
                        }
                    }
                    // Para el plugin (`p s`), que no puede salir a preguntar.
                    en_fondo::apuntar_estado(&raiz, responden);
                }
                // De una vez (antes, a trozos de 100 ms: diez despertares
                // por segundo para nada). `vivo` no lo baja nadie: el hilo
                // muere con el proceso. Y sin esperar, si volvio la red
                // (`presencia::sondear_ya`).
                presencia::esperar_a_sondear(presencia::espera_de_la_sonda());
            }
        });
}

/// Escucha en el puerto de siempre, o en cualquiera si esta tomado. Devuelve
/// el puerto, que es lo que se ensena en «La de este aparato».
fn escuchar(raiz: PathBuf, vivo: Arc<AtomicBool>) -> Option<u16> {
    let escucha = TcpListener::bind(("0.0.0.0", pindesk_sincro::PUERTO))
        .or_else(|_| TcpListener::bind(("0.0.0.0", 0)))
        .ok()?;
    let puerto = escucha.local_addr().ok()?.port();
    let _ = std::thread::Builder::new()
        .name("sincro-escucha".into())
        .spawn(move || {
            // En los nucleos eficientes (EcoQoS): no tiene prisa.
            pindesk_sistema::hilo_de_fondo();
            // **`accept` que espera** (antes, sin esperar y mirando cada
            // 150 ms, o 20 ms grabando): Windows despierta el hilo en cuanto
            // llama alguien, asi que la foto del movil empieza a subir
            // igual de rapido y en reposo no se gasta nada. `vivo` no lo
            // baja nadie: el hilo muere con el proceso.
            let mut fallos_seguidos = 0u32;
            while vivo.load(Ordering::SeqCst) {
                match escucha.accept() {
                    Ok((flujo, de)) => {
                        fallos_seguidos = 0;
                        let _ = flujo.set_nonblocking(false);
                        // Diez segundos para la sonda; `responder` lo alarga si es
                        // una sincronizacion.
                        let _ = flujo.set_read_timeout(Some(Duration::from_secs(10)));
                        // Cada conexion en su hilo: mientras se junta un chat
                        // largo, la sonda del movil tiene que seguir teniendo
                        // respuesta, y un segundo que llame, oir «ocupado».
                        let raiz = raiz.clone();
                        let _ = std::thread::Builder::new()
                            .name("sincro-atiende".into())
                            .spawn(move || {
                                if let Err(e) = responder(flujo, &raiz, puerto) {
                                    tracing::info!(%de, ?e, "una conexion de sincronizar termino mal");
                                    presencia::difundir(presencia::Novedad::Registro(format!(
                                        "{de}: {e}"
                                    )));
                                }
                            });
                    }
                    // Quien llamo y colgo antes de que se le atendiera: no
                    // es de la escucha.
                    Err(e)
                        if matches!(
                            e.kind(),
                            std::io::ErrorKind::ConnectionAborted
                                | std::io::ErrorKind::ConnectionReset
                                | std::io::ErrorKind::Interrupted
                                | std::io::ErrorKind::WouldBlock
                        ) => {}
                    // Otro fallo (sin descriptores, sin memoria): se respira
                    // y se vuelve a intentar; si no para, se deja.
                    Err(e) => {
                        fallos_seguidos += 1;
                        if fallos_seguidos >= 10 {
                            tracing::warn!(?e, "la escucha de sincronizar fallo");
                            return;
                        }
                        tracing::info!(?e, "la escucha de sincronizar fallo, se reintenta");
                        std::thread::sleep(Duration::from_secs(1));
                    }
                }
            }
        });
    Some(puerto)
}

/// `Respondedor.atender` del movil, entero: la sonda, el saludo (dar letra a
/// quien se une) y despues todo lo que pida quien dirige —inventario,
/// mensajes, proyecto, archivos, parches, lo acordado, lapidas— sobre el
/// almacen de este equipo visto como el del movil (`vista::DiscoPc`).
fn responder(mut flujo: TcpStream, raiz: &Path, mi_puerto: u16) -> Result<()> {
    let mut cuatro = [0u8; 4];
    let mut n = flujo.peek(&mut cuatro)?;
    // Los cuatro primeros pueden no llegar juntos: se espera un poco a que
    // esten, que de ellos sale a quien se atiende.
    for _ in 0..40 {
        if n >= 4 || n == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
        n = flujo.peek(&mut cuatro)?;
    }
    if n == 4 && &cuatro == pindesk_sincro::SONDA {
        flujo.read_exact(&mut cuatro)?;
        flujo.write_all(pindesk_sincro::SONDA_RESPUESTA)?;
        return Ok(());
    }
    // Mientras dura, la sincronizacion automatica no arranca otra.
    let mut en_curso = EnCurso::nueva();
    // Largo, como `Red.escuchar` del movil: mientras el otro decide que
    // sincronizar, aqui no llega nada, y cortarle a los dos minutos le
    // tiraria la vuelta. **5 minutos, no 30** (Android 0.236,
    // `turno::ESPERA_DE_QUIEN_ATIENDE`): un aparato que se iba de la Wi-Fi a
    // mitad dejaba el cerrojo puesto media hora y el boton girando.
    flujo.set_read_timeout(Some(Duration::from_millis(
        pindesk_sincro::turno::ESPERA_DE_QUIEN_ATIENDE as u64,
    )))?;
    let de = flujo.peer_addr().ok();
    let raiz_suya = raiz.to_path_buf();
    let disco = DiscoPc::nuevo(raiz).con_avisos(move |c| {
        if c == pindesk_sincro::disco::Cambio::Identidad {
            presencia::difundir(presencia::Novedad::Identidad);
        } else {
            // Mensajes, proyectos o archivos: lo que el movil acaba de
            // escribir DEBAJO de una ventana de chat abierta. Sin avisarla,
            // lo recien llegado no sale hasta cerrarla y volver a abrirla.
            crate::ventana_chat::refrescar();
            // Y la ventana de Tareas, al momento: una tarea tachada en el
            // movil se ve tachada aqui en cuanto llega.
            crate::tareas::refrescar();
            // Y los lectores de PDF y Office abiertos: las capas y los
            // comentarios que acaban de llegar se ven sin esperar.
            crate::lector_pdf::despertar_todos();
            // Y una hora puesta en el movil llega como un campo mas del
            // mensaje: sin releer la agenda no sonaria aqui hasta el
            // siguiente arranque. Solo con los mensajes, que es donde vive
            // la hora, y no con cada archivo que entra.
            if c == pindesk_sincro::disco::Cambio::Mensajes {
                crate::recordatorios::releer(&raiz_suya);
            }
        }
    });
    previas_de_la_sincro();
    let r = Respondedor {
        disco: &disco,
        estado: &|t: &str| {
            presencia::difundir(presencia::Novedad::Registro(t.to_string()));
        },
        ahora: &ahora_ms,
        mi_puerto: u32::from(mi_puerto),
        al_saludar: &|otro: &m::Aparato, puerto: u32| {
            if let Some(d) = de {
                apuntar_direccion(raiz, &otro.id, &d.ip().to_string(), puerto as u16);
            }
        },
        // Un archivo suelto de otro aparato: al lienzo abierto (una foto) o
        // a «Enviados».
        suelto: Some(&|otro: &m::Aparato| {
            presencia::difundir(presencia::Novedad::Registro(texto(
                "sinc-archivo-recibido",
                &[("nombre", &otro.nombre)],
            )));
            Box::new(crate::al_frente::AlFrente {
                raiz: raiz.to_path_buf(),
                de: otro.id.clone(),
                de_nombre: otro.nombre.clone(),
                carpeta_lienzo: carpeta_sincro(raiz).join("al-lienzo"),
                camara: Some(camara::RecepcionPc::nueva(raiz, &otro.id, &otro.nombre)),
            })
        }),
    };
    // Con la galeria de capturas: si el otro la pide, la tiene (Android
    // v0.107.0); uno de antes no la pide y no pasa nada.
    // **Quien llama dice con los cuatro primeros bytes** si es del grupo
    // (`PXS1`) o una persona de un chat compartido (`PXC1`, Android
    // 13-oct-2026): a esa solo se le deja tocar los chats que compartimos.
    // **Se le puede cerrar si se queda quieto** (Android 0.236,
    // `turno::cortar_las_quietas`): la automatica del otro que lleva 20 s
    // sin pedir nada con una manual esperando aqui. Cerrar el socket
    // despierta la lectura que la espera.
    let para_cerrar = flujo.try_clone().ok();
    let cerrar = move || {
        if let Some(f) = &para_cerrar {
            let _ = f.shutdown(std::net::Shutdown::Both);
        }
    };
    let hecho = if n == 4 && &cuatro == pindesk_sincro::canal::MAGIA_DE_PERSONA {
        let nonce = nonce().context("sin azar")?;
        pindesk_sincro::turno::con_cierre(cerrar, || r.atender_persona(flujo, nonce))
    } else {
        let capturas = galeria::CapturasDelPc::nuevas(raiz);
        let nonce = nonce().context("sin azar")?;
        // Y con la camara del movil (`camara1`): este PC recibe sus fotos y
        // clips en lo que este grabando.
        pindesk_sincro::turno::con_cierre(cerrar, || {
            r.atender_con(
                flujo,
                nonce,
                Some(&capturas),
                &pindesk_sincro::CAPACIDADES_CON_CAMARA,
            )
        })
    };
    // Lo que llego sin marco de la tinta (el movil de hoy no lo escribe)
    // recibe el suyo, en otro hilo; viaja en la vuelta siguiente (K21).
    crate::marco_de_la_tinta::tras_sincronizar(raiz);
    // Y las fotos con hora que trajo, a su grabacion (por su hora).
    por_su_hora::repasar(raiz);
    // Lo que se escribio (la lista de proyectos, «sincronizado hace…»).
    presencia::difundir(presencia::Novedad::Identidad);
    en_curso.acabo(hecho.is_ok());
    hecho?;
    Ok(())
}

/// Lo que queda de un saludo como quien llama.
struct Saludo {
    canal: Canal<TcpStream>,
    otro: m::Aparato,
}

/// El saludo de quien llama (`Sesion.abrir`).
fn saludar_como_cliente(
    raiz: &Path,
    host: &str,
    puerto: u16,
    codigo: &str,
    unirme: bool,
    mi_puerto: Option<u16>,
) -> Result<Saludo> {
    let id = leer_identidad(raiz)?;
    let flujo = conectar(host, puerto)?;
    let clave = pindesk_sincro::codigo::clave_de_grupo(codigo);
    let mut canal = Canal::saludar(flujo, &clave, nonce().context("sin azar")?, true)?;
    let antes = ahora_ms();
    mandar(
        &mut canal,
        &Peticion {
            t: "hola".into(),
            hola: Some(m::Hola {
                yo: al_cable(&id.yo),
                miembros: id.miembros.iter().map(al_cable).collect(),
                reloj: antes,
                unirme,
                puerto: mi_puerto.unwrap_or(0) as u32,
                bajas: id.bajas.clone(),
                ..Default::default()
            }),
            ..Default::default()
        },
    )?;
    let r = leer_respuesta(&mut canal)?;
    let hola = r.hola.with_context(|| textos().t("sinc-err-no-saludo"))?;
    anyhow::ensure!(
        hola.version == pindesk_sincro::VERSION,
        textos().t("sinc-err-otra-version")
    );
    // Mi letra, si ya la tenia otro del grupo que entro antes, cambia sola
    // (Android 29-nov-2026); el otro lo sabra en el proximo saludo.
    if unirme {
        let yo = hola
            .miembros
            .iter()
            .find(|x| x.id == id.yo.id)
            .with_context(|| textos().t("sinc-err-sin-letra"))?;
        // Las bajas del grupo al que se entra (`quitar_aparatos`): no se
        // trae de vuelta a nadie.
        let yo = Aparato {
            tipo: yo.tipo.clone().or(id.yo.tipo.clone()),
            resto: id.yo.resto.clone(),
            ..del_cable(yo)
        };
        let miembros = qa::sin_los_quitados(&hola.miembros, &hola.bajas, Some(&yo.id))
            .iter()
            .map(|x| {
                if x.id == yo.id {
                    yo.clone()
                } else {
                    del_cable(x)
                }
            })
            .collect();
        con_letra_propia(Identidad {
            yo,
            codigo: Some(codigo.to_string()),
            miembros,
            bajas: hola.bajas.clone(),
            resto: id.resto.clone(),
        })
        .guardar(raiz)?;
    } else {
        let bajas = qa::juntar_bajas(&id.bajas, &hola.bajas);
        let mios: Vec<m::Aparato> = id.miembros.iter().map(al_cable).collect();
        anyhow::ensure!(
            !qa::saluda_un_quitado(&hola.yo, &mios, &bajas),
            ErrorSincro::Protocolo(m::QUITADO_ALLI.into())
        );
        let base: Vec<m::Aparato> = miembros_o_yo(&id).iter().map(al_cable).collect();
        let juntos = qa::juntar_miembros(
            &base,
            &hola.miembros,
            Some(&hola.yo),
            &bajas,
            Some(&id.yo.id),
        );
        con_letra_propia(Identidad {
            miembros: juntos.iter().map(del_cable).collect(),
            bajas,
            ..id
        })
        .guardar(raiz)?;
    }
    let puerto_otro = if hola.puerto > 0 {
        hola.puerto as u16
    } else {
        puerto
    };
    apuntar_direccion(raiz, &hola.yo.id, host, puerto_otro);
    Ok(Saludo {
        canal,
        otro: hola.yo,
    })
}

fn despedirse(canal: &mut Canal<TcpStream>) {
    if mandar(canal, &Peticion::de("adios")).is_ok() {
        let _ = leer_respuesta(canal);
    }
}

/// `explicar` del movil: el fallo en palabras de quien lo sufre.
fn explicar(e: &anyhow::Error, nombre: &str) -> String {
    // Lo del protocolo, como lo cuenta el movil: «ocupado» con sus palabras;
    // lo que dijo el otro, como un corte con su motivo; lo de la red, abajo.
    let io = match e.downcast_ref::<ErrorSincro>() {
        Some(ErrorSincro::Remoto(t)) if t == m::OCUPADO => {
            return texto("sinc-err-ocupado", &[("nombre", nombre)]);
        }
        // Quitado del grupo (`quitar_aparatos`): este equipo alli, o el otro
        // aqui. Con sus palabras, como el movil.
        Some(ErrorSincro::Remoto(t)) if t == m::QUITADO => {
            return texto("qa-error-quitado", &[("nombre", nombre)]);
        }
        Some(ErrorSincro::Protocolo(t)) | Some(ErrorSincro::Remoto(t)) if t == m::QUITADO_ALLI => {
            return texto("qa-error-quitado-alli", &[("nombre", nombre)]);
        }
        Some(ErrorSincro::Remoto(t)) => {
            return texto("sinc-err-cortada", &[("nombre", nombre), ("motivo", t)]);
        }
        Some(e) if e.detenida() => return detenida(),
        Some(ErrorSincro::Protocolo(t)) => return t.clone(),
        Some(ErrorSincro::Canal(pindesk_sincro::canal::ErrorCanal::Io(io)))
        | Some(ErrorSincro::Io(io)) => Some(io),
        Some(ErrorSincro::Canal(_)) => {
            return texto("sinc-err-otro-codigo", &[("nombre", nombre)]);
        }
        _ => e.downcast_ref::<std::io::Error>(),
    };
    if let Some(io) = io {
        use std::io::ErrorKind as K;
        return match io.kind() {
            K::ConnectionRefused | K::TimedOut | K::HostUnreachable | K::NetworkUnreachable => {
                texto("sinc-err-no-llega", &[("nombre", nombre)])
            }
            K::UnexpectedEof => texto("sinc-err-a-medias", &[("nombre", nombre)]),
            _ => texto(
                "sinc-err-cortada",
                &[("nombre", nombre), ("motivo", &io.to_string())],
            ),
        };
    }
    // El codigo del grupo no viaja: si el otro tiene otro, su primer tramo no
    // descifra, y eso hay que contarlo asi y no como un fallo de red.
    if e.downcast_ref::<pindesk_sincro::canal::ErrorCanal>()
        .is_some()
    {
        return texto("sinc-err-otro-codigo", &[("nombre", nombre)]);
    }
    e.to_string()
}

/// **Busca un aparato del grupo de `codigo` que no sea este**, hasta 25 s
/// (`red.buscar(...) { it["g"] == etiqueta }` del movil), por dos caminos a
/// la vez y gana el primero:
///
/// - **mDNS**, la etiqueta `g` del anuncio. Ya no se rinde al primer error
///   (`emparejar::buscar_mientras`): antes, `buscar(...).ok()?` tiraba la
///   busqueda entera si Windows fallaba una vez.
/// - **La baliza** (`baliza::buscar_para_unirse`): una pregunta firmada con
///   la clave del codigo por difusion y multidifusion, que el grupo contesta
///   directa. No depende del mDNS de nadie (docs/emparejar.md).
///
/// Devuelve donde llamar y por que camino se encontro.
fn buscar_para_unirse(
    codigo: &str,
    yo: &str,
    mi_puerto: Option<u16>,
) -> Option<(pindesk_sincro::emparejar::Encontrado, &'static str)> {
    use pindesk_sincro::emparejar::{self, Encontrado};
    let tope =
        std::time::Instant::now() + Duration::from_millis(emparejar::TOPE_BUSQUEDA_MS as u64);
    let parar = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel::<(Encontrado, &'static str)>();
    // La baliza: lo que conteste el grupo, al canal comun.
    let clave = pindesk_sincro::codigo::clave_de_grupo(codigo);
    if let Some(rx_baliza) =
        baliza::buscar_para_unirse(clave, yo.to_string(), mi_puerto.unwrap_or(0))
    {
        let (tx, parar) = (tx.clone(), parar.clone());
        let _ = std::thread::Builder::new()
            .name("sincro-unirse-baliza".into())
            .spawn(move || {
                while !parar.load(Ordering::SeqCst) {
                    match rx_baliza.recv_timeout(Duration::from_millis(200)) {
                        Ok(e) => {
                            let _ = tx.send((e, "baliza"));
                            return;
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {}
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                    }
                }
            });
    } else {
        tracing::info!("unirse: la baliza no esta oyendo, solo mDNS");
    }
    // mDNS.
    {
        let (tx, parar) = (tx.clone(), parar.clone());
        let etiqueta = etiqueta_de(codigo);
        let yo = yo.to_string();
        let _ = std::thread::Builder::new()
            .name("sincro-unirse-mdns".into())
            .spawn(move || {
                let hallado = emparejar::buscar_mientras(
                    || !parar.load(Ordering::SeqCst) && std::time::Instant::now() < tope,
                    || {
                        pindesk_shell::mdns::buscar(TIPO_MDNS, Duration::from_secs(3)).map_err(
                            |e| {
                                tracing::info!(?e, "unirse: mDNS fallo, se sigue buscando");
                                std::thread::sleep(Duration::from_secs(1));
                                e
                            },
                        )
                    },
                    |v| es_del_grupo(v, &etiqueta, &yo),
                );
                if let Some(v) = hallado {
                    let e = Encontrado {
                        id: v.datos.get("id").cloned().unwrap_or_default(),
                        host: v.host,
                        puerto: v.puerto,
                    };
                    let _ = tx.send((e, "mDNS"));
                }
            });
    }
    drop(tx);
    let queda = tope.saturating_duration_since(std::time::Instant::now());
    let hallado = rx.recv_timeout(queda).ok();
    parar.store(true, Ordering::SeqCst);
    baliza::dejar_de_buscar();
    hallado
}

fn es_del_grupo(v: &pindesk_shell::mdns::Vecino, etiqueta: &str, yo: &str) -> bool {
    v.datos.get("g").map(String::as_str) == Some(etiqueta)
        && v.datos.get("id").map(String::as_str) != Some(yo)
}

/// El tipo que anuncia y busca el movil (`Red.TIPO`).
const TIPO_MDNS: &str = "_pindesk._tcp";

/// Cada cuanto mira el anuncio si otro programa cambio `identidad.json`
/// (lo de este proceso le avisa al momento).
const RESPALDO_ANUNCIO: Duration = Duration::from_secs(30);

fn etiqueta_de(codigo: &str) -> String {
    pindesk_sincro::codigo::etiqueta(&pindesk_sincro::codigo::clave_de_grupo(codigo))
}

/// Mientras la ventana viva, este equipo se anuncia como lo hace el movil en
/// `Presencia`: `PinDesk <nombre>` con `g`, `id`, `l` y `n`. Se rehace cuando
/// cambia algo de eso (crear grupo, salir, renombrar, recibir letra). En un
/// hilo aparte porque anunciar bloquea casi un segundo esperando a Windows.
fn anunciarse(raiz: PathBuf, puerto: u16, vivo: Arc<AtomicBool>) {
    let _ = std::thread::Builder::new()
        .name("sincro-anuncio".into())
        .spawn(move || {
            // En los nucleos eficientes (EcoQoS): no tiene prisa.
            pindesk_sistema::hilo_de_fondo();
            let mut anuncio: Option<pindesk_shell::mdns::Anuncio> = None;
            let mut con: Option<(Option<String>, String, String)> = None;
            let mut etiqueta = (String::new(), String::new());
            // Si estoy en algun chat compartido, mirado solo cuando la lista
            // cambia (`compartidos::version`), no cada medio segundo.
            let mut compartidos: Option<(u64, bool)> = None;
            // **Despierta solo cuando cambia algo de lo que anuncia** (la
            // identidad o la lista de compartidos, que avisan al guardarse),
            // y cada [`RESPALDO_ANUNCIO`] por lo que escriba otro programa:
            // antes leia y entendia `identidad.json` cada medio segundo.
            let (tx, rx) = mpsc::channel::<()>();
            let t = tx.clone();
            pindesk_proyecto::identidad::al_cambiar(move || {
                let _ = t.send(());
            });
            pindesk_sincro::compartidos::al_cambiar(move || {
                let _ = tx.send(());
            });
            let mut leida = pindesk_proyecto::identidad::Leida::nueva(&raiz, &nombre_del_equipo());
            let mut primera = true;
            while vivo.load(Ordering::SeqCst) {
                if !primera {
                    let _ = rx.recv_timeout(RESPALDO_ANUNCIO);
                    while rx.try_recv().is_ok() {}
                }
                primera = false;
                let v = pindesk_sincro::compartidos::version();
                let (id, releida) = leida.al_dia();
                if !releida && compartidos.is_some_and(|(x, _)| x == v) {
                    continue;
                }
                if let Some(id) = id.cloned() {
                    let v = pindesk_sincro::compartidos::version();
                    if compartidos.is_none_or(|(x, _)| x != v) {
                        let hay = pindesk_sincro::compartidos::CompartidosEnDisco::nuevo(&raiz)
                            .hay_alguno(&id.yo.id);
                        compartidos = Some((v, hay));
                    }
                    let en_compartidos = compartidos.is_some_and(|(_, h)| h);
                    // **Tambien con chats compartidos** (Android 13-oct-2026):
                    // las personas de esos chats llaman aqui aunque este
                    // equipo no este en ningun grupo. Sin grupo, sin «g»: no
                    // sale como aparato propio de nadie.
                    let clave = (id.codigo.is_some() || en_compartidos).then(|| {
                        (
                            id.codigo.clone(),
                            id.yo.letra.clone().unwrap_or_default(),
                            id.yo.nombre.clone(),
                        )
                    });
                    if clave != con {
                        anuncio = None;
                        if let Some((codigo, letra, nombre)) = &clave {
                            // La etiqueta cuesta 60 000 vueltas de PBKDF2:
                            // se calcula una vez por codigo.
                            if let Some(codigo) = codigo
                                && etiqueta.0 != *codigo
                            {
                                etiqueta = (codigo.clone(), etiqueta_de(codigo));
                            }
                            let corto: String = nombre.chars().take(40).collect();
                            let mut datos: Vec<(&str, &str)> = Vec::new();
                            if codigo.is_some() {
                                datos.push(("g", &etiqueta.1));
                            }
                            datos.extend([("id", id.yo.id.as_str()), ("l", letra), ("n", &corto)]);
                            match pindesk_shell::mdns::anunciar(
                                TIPO_MDNS,
                                &format!("PinDesk {nombre}"),
                                puerto,
                                &datos,
                            ) {
                                Ok(a) => anuncio = Some(a),
                                Err(e) => tracing::warn!(?e, "no se pudo anunciar en la red"),
                            }
                        }
                        con = clave;
                    }
                }
            }
            drop(anuncio);
        });
}

fn lanzar_union(
    raiz: &Path,
    tx: &mpsc::Sender<Aviso>,
    codigo: String,
    direccion: Option<(String, u16)>,
    mi_puerto: Option<u16>,
) {
    let raiz = raiz.to_path_buf();
    let tx = tx.clone();
    let _ = tx.send(Aviso::Fase(Fase::Trabajando(format!(
        "{}\n{}",
        textos().t("sinc-buscando-grupo"),
        textos().t("sinc-buscando-grupo-abierto")
    ))));
    let _ = std::thread::Builder::new()
        .name("sincro-unirse".into())
        .spawn(move || {
            let yo = leer_identidad(&raiz).map(|i| i.yo.id).unwrap_or_default();
            let hallado = match direccion {
                Some(d) => Some(d),
                None => buscar_para_unirse(&codigo, &yo, mi_puerto).map(|(e, por)| {
                    tracing::info!(host = %e.host, puerto = e.puerto, por, "unirse: encontrado");
                    (e.host.to_string(), e.puerto)
                }),
            };
            let Some((host, puerto)) = hallado else {
                let mut texto = textos().t("sinc-no-aparecio");
                // Si es el cortafuegos, decirlo: es lo que el usuario no ve.
                if permiso_de_red() == Some(false) {
                    texto.push_str("\n\n");
                    texto.push_str(&textos().t("sinc-no-aparecio-cortafuegos"));
                }
                let _ = tx.send(Aviso::Fase(Fase::Fallo(texto)));
                return;
            };
            let _ = tx.send(Aviso::Fase(Fase::Trabajando(texto(
                "sinc-uniendome",
                &[("host", &host)],
            ))));
            let fase = match saludar_como_cliente(&raiz, &host, puerto, &codigo, true, mi_puerto) {
                Ok(mut s) => {
                    despedirse(&mut s.canal);
                    let letra = leer_identidad(&raiz)
                        .ok()
                        .and_then(|i| i.yo.letra)
                        .unwrap_or_default();
                    Fase::Terminado {
                        aviso: None,
                        titulo: textos().t("sinc-dentro-titulo"),
                        trajo: false,
                        texto: format!(
                            "{}\n\n{}",
                            texto("sinc-dentro-letra", &[("letra", &letra)]),
                            texto("sinc-dentro-ya", &[("nombre", &s.otro.nombre)])
                        ),
                    }
                }
                Err(e) => Fase::Fallo(explicar(&e, &textos().t("sinc-el-otro-aparato"))),
            };
            let _ = tx.send(Aviso::Identidad);
            let _ = tx.send(Aviso::Fase(fase));
        });
}

/// Una vuelta con un aparato, preguntando que chats (`sincronizarCon`):
/// «¿Que sincronizar?», juntar cada chat elegido con su barra y, al acabar,
/// «Al dia con X» con lo hecho y los avisos.
fn lanzar_vuelta(
    raiz: &Path,
    tx: &mpsc::Sender<Aviso>,
    host: String,
    puerto: u16,
    nombre: String,
    mi_puerto: Option<u16>,
) {
    let raiz = raiz.to_path_buf();
    let tx = tx.clone();
    let _ = tx.send(Aviso::Fase(Fase::Trabajando(texto(
        "sinc-conectando",
        &[("nombre", &nombre)],
    ))));
    let _ = std::thread::Builder::new()
        .name("sincro-vuelta".into())
        .spawn(move || {
            // **Pulsada a mano** (Android 0.236, `pindesk_sincro::turno`):
            // la automatica cede y esta espera su turno en vez de negarse.
            let _manual = pindesk_sincro::turno::Manual::empezar();
            let mut hecho = Hecho::default();
            let r = una_vuelta(
                &raiz,
                &tx,
                &host,
                puerto,
                &nombre,
                mi_puerto,
                Alcance::Preguntar,
                &mut hecho,
                "",
                true,
            );
            let fase = match r {
                Ok(v) if v.cancelada => Fase::Nada,
                Ok(v) => {
                    let mut avisos = vuelta::avisos_de_lo_hecho(&hecho);
                    avisos.extend(v.avisos);
                    Fase::Terminado {
                        titulo: texto("sinc-al-dia-con", &[("nombre", &v.nombre)]),
                        trajo: hecho.traidos > 0 || hecho.fusionados > 0,
                        texto: vuelta::contar_lo_hecho(&hecho, v.bytes, v.segundos),
                        aviso: (!avisos.is_empty()).then(|| avisos.join("\n\n")),
                    }
                }
                Err(e) => Fase::Fallo(explicar(&e, &nombre)),
            };
            let _ = tx.send(Aviso::Identidad);
            let _ = tx.send(Aviso::Fase(fase));
        });
}

/// Que chats entran en una vuelta.
#[derive(Debug, Clone, Copy)]
enum Alcance<'a> {
    /// Se pregunta en «¿Que sincronizar?».
    Preguntar,
    /// Lo elegido la ultima vez con ese aparato («con todos», la automatica).
    ComoSiempre,
    /// Solo estos chats (ids como viajan), de lo elegido la ultima vez: las
    /// tareas al instante (`automatica::avisar_tareas`).
    Solo(&'a std::collections::BTreeSet<String>),
}

/// `unaVuelta`: conecta, saluda, resuelve lo borrado y junta lo elegido
/// (`alcance`) o lo de la ultima vez con ese aparato. `rotulo` va delante
/// de lo que se ensena, para saber por donde va una ronda.
///
/// Cuenta como vuelta en marcha mientras dura y apunta como acabo (el boton
/// del chat), tambien si no llega ni a conectar.
///
/// `manual`: la pulso el usuario (`pindesk_sincro::turno`, Android 0.236).
/// Espera el cerrojo si la automatica lo tiene, lo dice en el `hola` y, si el
/// otro contesta «ocupado», lo reintenta cada segundo y medio hasta dos
/// minutos en vez de rendirse. La automatica, en cambio, cede el paso en sus
/// puntos seguros a un envio o a una manual.
#[allow(clippy::too_many_arguments)]
fn una_vuelta(
    raiz: &Path,
    tx: &mpsc::Sender<Aviso>,
    host: &str,
    puerto: u16,
    nombre: &str,
    mi_puerto: Option<u16>,
    alcance: Alcance<'_>,
    hecho: &mut Hecho,
    rotulo: &str,
    manual: bool,
) -> Result<vuelta::Vuelta> {
    let mut en_curso = EnCurso::nueva();
    let mut espera = pindesk_sincro::turno::EsperaManual::nueva(ahora_ms());
    let r = loop {
        let r = hacer_una_vuelta(
            raiz, tx, host, puerto, nombre, mi_puerto, alcance, hecho, rotulo, manual,
        );
        // Detenida por el usuario no se reintenta, aunque no sea un fallo.
        let ocupado = r.as_ref().err().is_some_and(|e| {
            !e.downcast_ref::<ErrorSincro>()
                .is_some_and(ErrorSincro::detenida)
                && automatica::fue_ocupado(&explicar(e, nombre))
        });
        if manual && ocupado && espera.otra_vez(ahora_ms()) {
            let _ = tx.send(Aviso::Fase(Fase::Trabajando(format!(
                "{rotulo}{}",
                texto("sinc-ocupado-reintento", &[("nombre", nombre)])
            ))));
            std::thread::sleep(std::time::Duration::from_millis(
                pindesk_sincro::turno::CADA_MANUAL as u64,
            ));
            continue;
        }
        break r;
    };
    match &r {
        Ok(v) if v.cancelada => {}
        Ok(_) => en_curso.acabo(true),
        Err(_) => en_curso.acabo(false),
    }
    r
}

/// Como quedo un intento de [`hacer_una_vuelta`].
enum Intento {
    Hecha(vuelta::Vuelta),
    /// El otro corto la conexion mientras se le pedia esto.
    Cortada(pindesk_sincro::tras_corte::EnCurso, String),
}

/// Lo de `una_vuelta`, sin la cuenta.
#[allow(clippy::too_many_arguments)]
fn hacer_una_vuelta(
    raiz: &Path,
    tx: &mpsc::Sender<Aviso>,
    host: &str,
    puerto: u16,
    nombre: &str,
    mi_puerto: Option<u16>,
    alcance: Alcance<'_>,
    hecho: &mut Hecho,
    rotulo: &str,
    manual: bool,
) -> Result<vuelta::Vuelta> {
    // **Un corte no tumba la vuelta** (27-dic-2026,
    // [`pindesk_sincro::tras_corte`]): se conecta otra vez y se sigue; lo que
    // corta dos veces se aparta y se pasa lo demas.
    let mut cortes = pindesk_sincro::tras_corte::Cortes::default();
    let mut elegido = None;
    let nombre_del_chat = |c: &str| {
        DiscoPc::nuevo(raiz)
            .chats()
            .ok()
            .and_then(|l| l.into_iter().find(|x| x.id == c).map(|x| x.nombre))
            .unwrap_or_else(|| "…".into())
    };
    loop {
        match un_intento(
            raiz,
            tx,
            host,
            puerto,
            nombre,
            mi_puerto,
            alcance,
            &mut *hecho,
            rotulo,
            manual,
            &cortes,
            &mut elegido,
        )? {
            Intento::Hecha(mut v) => {
                v.avisos.extend(cortes.aviso(&v.nombre, &nombre_del_chat));
                return Ok(v);
            }
            Intento::Cortada(e, otro) => {
                if !cortes.apuntar(&e) {
                    anyhow::bail!(pindesk_sincro::tras_corte::en_palabras(
                        &e,
                        &otro,
                        &nombre_del_chat
                    ));
                }
                tracing::warn!(peticion = %e.t, "se corto la vuelta: se conecta otra vez");
                // Soltar la suya le lleva un momento.
                std::thread::sleep(std::time::Duration::from_millis(1_500));
            }
        }
    }
}

/// Un intento de [`hacer_una_vuelta`]: una conexion.
#[allow(clippy::too_many_arguments)]
fn un_intento(
    raiz: &Path,
    tx: &mpsc::Sender<Aviso>,
    host: &str,
    puerto: u16,
    nombre: &str,
    mi_puerto: Option<u16>,
    alcance: Alcance<'_>,
    hecho: &mut Hecho,
    rotulo: &str,
    manual: bool,
    cortes: &pindesk_sincro::tras_corte::Cortes,
    elegido: &mut Option<vuelta::Eleccion>,
) -> Result<Intento> {
    let _ = tx.send(Aviso::Fase(Fase::Trabajando(format!(
        "{rotulo}{}",
        texto("sinc-conectando", &[("nombre", nombre)])
    ))));
    // K6: si la direccion de cuando se pinto ya no contesta, se busca por la
    // red antes de estrellarse contra ella.
    let (bueno, puerto) = llegar(raiz, host, puerto, nombre)?;
    let host = bueno.as_str();
    let flujo = conectar(host, puerto)?;
    // La vuelta que se pide desde aqui tambien escribe lo del otro aparato,
    // asi que el chat abierto tiene que enterarse igual que en `responder`.
    let raiz_suya = raiz.to_path_buf();
    let disco = DiscoPc::nuevo(raiz).con_avisos(move |c| {
        crate::ventana_chat::refrescar();
        crate::tareas::refrescar();
        crate::lector_pdf::despertar_todos();
        if c == pindesk_sincro::disco::Cambio::Mensajes {
            crate::recordatorios::releer(&raiz_suya);
        }
    });
    // Las capturas de este equipo, para la galeria que viaja (antes que la
    // sesion: tienen que vivir mas que ella).
    let capturas = galeria::CapturasDelPc::nuevas(raiz);
    let nonce = nonce().context("sin azar")?;
    let mi_puerto = u32::from(mi_puerto.unwrap_or(0));
    previas_de_la_sincro();
    let abierta = if manual {
        // La pulsada a mano espera a que la automatica de aqui suelte el
        // cerrojo en su punto seguro, diciendolo.
        let mut al_esperar = |t: &str| {
            let _ = tx.send(Aviso::Fase(Fase::Trabajando(format!("{rotulo}{t}"))));
        };
        Sesion::conectar_a_mano(
            flujo,
            &disco,
            false,
            None,
            ahora_ms,
            mi_puerto,
            nonce,
            &mut al_esperar,
        )
    } else {
        Sesion::conectar(flujo, &disco, false, None, ahora_ms, mi_puerto, nonce)
    };
    let mut s = abierta.map_err(|e| {
        // Cortar en el saludo es lo que hace quien no descifra: otro codigo.
        if e.es_corte() {
            anyhow::anyhow!(texto("sinc-err-otro-codigo", &[("nombre", nombre)]))
        } else {
            anyhow::Error::from(e)
        }
    })?;
    // **La galeria de capturas** viaja detras de los chats (Android
    // v0.107.0): las capturas de cada uno pasan al otro con su fecha y se
    // van el mismo dia en los dos. Ver `galeria`.
    s.con_galeria(&capturas);
    // Si ya se corto en esta vuelta: sin lo que lo corta, y sin adelantarse.
    s.apartado = cortes.apartado.clone();
    s.de_uno_en_uno = cortes.hubo();
    // **La automatica cede el paso** a un envio o a una manual en sus puntos
    // seguros (entre chat y chat, entre archivo y archivo); la pulsada a
    // mano, no.
    s.ceder_el_paso(!manual);
    // «Lo mio manda» (v0.79 del movil): con el encendido, lo de este equipo
    // se impone y del otro lado solo llega lo que aqui no existe. Se lee del
    // TOML en cada vuelta y no se guarda en la sesion: asi cambiarlo tiene
    // efecto en la siguiente sincronizacion sin reiniciar nada.
    // Preguntando, es solo como empieza el interruptor «Juntar / Lo mio
    // manda» de «¿Que sincronizar?», y lo que se elija ahi es lo que vale;
    // sin preguntar («con todos») es lo que manda.
    // `Instalado` o `Portable` da igual para esto: el fichero de ajustes es
    // `raiz/pindesk.toml` en los dos casos (`Ubicacion::fichero_ajustes`).
    let donde = Ubicacion::Instalado {
        raiz: raiz.to_path_buf(),
    };
    if pindesk_store::ajustes::cargar(&donde)
        .map(|a| a.sincro.lo_mio_manda)
        .unwrap_or(false)
    {
        s.quien_manda(pindesk_sincro::mezcla::Mando::LoMioManda);
        tracing::info!("sincronizando con «lo mio manda»: este equipo se impone");
    }
    let suyo = if s.puerto_del_otro > 0 {
        s.puerto_del_otro as u16
    } else {
        puerto
    };
    apuntar_direccion(raiz, &s.otro.id, host, suyo);
    // Lo que va adelantado su reloj, para poner sus fotos por su hora.
    por_su_hora::medido(raiz, &s.otro.id, s.desfase);
    let _ = tx.send(Aviso::Identidad);
    let mut elegir = |otro: &m::Aparato, pregunta: vuelta::Pregunta| {
        // Conectar otra vez no es volver a preguntar.
        if elegido.is_some() {
            return elegido.clone();
        }
        let (responde, espera) = mpsc::channel();
        tx.send(Aviso::Elegir {
            otro: otro.nombre.clone(),
            pregunta,
            responde,
        })
        .ok()?;
        *elegido = espera.recv().ok().flatten();
        elegido.clone()
    };
    let mut progreso = |t: vuelta::Trabajo| {
        let _ = tx.send(Aviso::Fase(Fase::Progreso(t)));
    };
    let r = match alcance {
        Alcance::Preguntar => vuelta::una(
            &mut s,
            Some(&mut elegir),
            hecho,
            rotulo,
            &ahora_ms,
            &mut progreso,
        ),
        Alcance::ComoSiempre => vuelta::una(&mut s, None, hecho, rotulo, &ahora_ms, &mut progreso),
        Alcance::Solo(chats) => {
            vuelta::solo_estos(&mut s, chats, hecho, rotulo, &ahora_ms, &mut progreso)
        }
    };
    if r.is_err() {
        s.soltar();
    }
    // Lo que llego sin marco de la tinta recibe el suyo, en otro hilo (K21).
    crate::marco_de_la_tinta::tras_sincronizar(raiz);
    por_su_hora::repasar(raiz);
    match r {
        Err(e) if e.es_corte() => Ok(Intento::Cortada(s.en_curso.clone(), s.otro.nombre.clone())),
        r => Ok(Intento::Hecha(r?)),
    }
}

/// **Todos mis aparatos de una vez** (`sincronizarConTodos`): uno detras de
/// otro y sin preguntar, con lo elegido la ultima vez con cada uno. Con dos
/// o mas, dos rondas: en la primera este equipo queda con todo, pero los
/// primeros se quedaron con lo de antes de hablar con los ultimos; la
/// segunda lo reparte, y cuesta poco porque solo viajan los cambios. Si uno
/// falla se sigue con los demas y se dice al final cual quedo pendiente.
///
/// Con `solo`, la de las tareas al instante: solo esos chats (ids como
/// viajan) y **una ronda**, que lo que corre es que lo cambiado aqui llegue
/// a cada uno; lo que traiga uno para otro lo reparte la vuelta entera.
///
/// `manual`: la pulso el usuario («Sincronizar con todos», lo que pide Flow
/// o la bandeja); ver [`una_vuelta`]. Sin ella es la automatica, que se
/// corta entera si cede el paso.
fn lanzar_con_todos(
    raiz: &Path,
    tx: &mpsc::Sender<Aviso>,
    lista: Vec<(String, String, u16)>,
    mi_puerto: Option<u16>,
    solo: Option<std::collections::BTreeSet<String>>,
    manual: bool,
) {
    if lista.is_empty() {
        return;
    }
    let raiz = raiz.to_path_buf();
    let tx = tx.clone();
    let _ = std::thread::Builder::new()
        .name("sincro-todos".into())
        .spawn(move || {
            // Toda la ronda cuenta como una: entre aparato y aparato la
            // automatica no puede colarse.
            let mut en_curso = EnCurso::nueva();
            let _manual = manual.then(pindesk_sincro::turno::Manual::empezar);
            let mut cedida = false;
            let mut hecho = Hecho::default();
            let mut avisos: Vec<String> = Vec::new();
            let mut fallaron: Vec<(String, String)> = Vec::new();
            let mut al_dia: Vec<String> = Vec::new();
            let mut bytes = 0u64;
            let empezo = std::time::Instant::now();
            let rondas = if lista.len() >= 2 && solo.is_none() {
                2
            } else {
                1
            };
            let alcance = match &solo {
                Some(chats) => Alcance::Solo(chats),
                None => Alcance::ComoSiempre,
            };
            'rondas: for ronda in 1..=rondas {
                for (nombre, host, puerto) in &lista {
                    // Uno que ya fallo no se reintenta: si estaba apagado lo
                    // sigue estando, y cada intento cuesta agotar la conexion.
                    if fallaron.iter().any(|(n, _)| n == nombre) {
                        continue;
                    }
                    let rotulo = if rondas > 1 {
                        format!(
                            "{} · ",
                            texto(
                                "sinc-ronda",
                                &[
                                    ("ronda", &ronda.to_string()),
                                    ("rondas", &rondas.to_string())
                                ]
                            )
                        )
                    } else {
                        String::new()
                    };
                    match una_vuelta(
                        &raiz, &tx, host, *puerto, nombre, mi_puerto, alcance, &mut hecho, &rotulo,
                        manual,
                    ) {
                        Ok(v) if v.cancelada => {
                            let _ = tx.send(Aviso::Fase(Fase::Nada));
                            return;
                        }
                        Ok(v) => {
                            bytes += v.bytes;
                            for a in v.avisos {
                                if !avisos.contains(&a) {
                                    avisos.push(a);
                                }
                            }
                            if !al_dia.contains(&v.nombre) {
                                al_dia.push(v.nombre);
                            }
                        }
                        // Cedio el paso a un envio o a una manual: la ronda
                        // entera para aqui y sigue sola al acabar aquello.
                        Err(e)
                            if e.downcast_ref::<ErrorSincro>()
                                .is_some_and(ErrorSincro::cedio) =>
                        {
                            cedida = true;
                            break 'rondas;
                        }
                        // «Detener»: la ronda entera para aqui, sin fallo.
                        Err(e)
                            if e.downcast_ref::<ErrorSincro>()
                                .is_some_and(ErrorSincro::detenida) =>
                        {
                            let _ = tx.send(Aviso::Fase(Fase::Fallo(detenida())));
                            return;
                        }
                        Err(e) => fallaron.push((nombre.clone(), explicar(&e, nombre))),
                    }
                }
            }
            let segundos = empezo.elapsed().as_secs_f64();
            // La ronda salio si quedo al dia con alguno: que uno estuviera
            // apagado no pone el boton del chat en rojo.
            en_curso.acabo(!al_dia.is_empty());
            let fase = if al_dia.is_empty() && cedida {
                Fase::Fallo(pindesk_sincro::turno::CEDIDO.into())
            } else if al_dia.is_empty() {
                let t: Vec<String> = fallaron.iter().map(|(_, t)| t.clone()).collect();
                Fase::Fallo(if t.is_empty() {
                    textos().t("sinc-ninguno")
                } else {
                    t.join("\n\n")
                })
            } else {
                let titulo = if al_dia.len() == 1 {
                    texto("sinc-al-dia-con", &[("nombre", &al_dia[0])])
                } else {
                    texto("sinc-al-dia-con-n", &[("n", &al_dia.len().to_string())])
                };
                let mut texto = vuelta::contar_lo_hecho(&hecho, bytes, segundos);
                if al_dia.len() > 1 {
                    texto.push('\n');
                    texto.push_str(&al_dia.join(" · "));
                }
                let mut todos = vuelta::avisos_de_lo_hecho(&hecho);
                todos.extend(avisos);
                if let Some((_, primero)) = fallaron.first() {
                    let pendientes: Vec<String> =
                        fallaron.iter().map(|(n, _)| format!("«{n}»")).collect();
                    todos.push(self::texto(
                        "sinc-quedo-pendiente",
                        &[("quien", &pendientes.join(", ")), ("motivo", primero)],
                    ));
                }
                Fase::Terminado {
                    titulo,
                    texto,
                    aviso: (!todos.is_empty()).then(|| todos.join("\n\n")),
                    trajo: hecho.traidos > 0 || hecho.fusionados > 0,
                }
            };
            let _ = tx.send(Aviso::Identidad);
            let _ = tx.send(Aviso::Fase(fase));
        });
}

// ------------------------------------------------------------------ iconos

/// Un icono de Material Icons: un solo trazado relleno de 24 x 24.
macro_rules! material {
    ($d:expr) => {
        Icono {
            vista: (0.0, 0.0, 24.0, 24.0),
            trazos: &[TrazoIcono {
                d: $d,
                relleno: Pintura::Actual,
                trazo: Pintura::Nada,
                grosor: 0.0,
                extremo_redondo: false,
                union_redonda: false,
                opacidad: 1.0,
                par_impar: false,
                matriz: None,
                mascara: None,
            }],
        }
    };
}

// Los iconos de la pantalla del movil: los mismos `Icons.Filled.*` que usa
// `SincronizarActivity.kt`, sacados de Material Icons (Apache-2.0,
// `google/material-design-icons`, `src/<grupo>/<nombre>/materialicons/24px.svg`).
/// `ArrowBack`.
const VOLVER: Icono = material!("M20 11H7.83l5.59-5.59L12 4l-8 8 8 8 1.41-1.41L7.83 13H20v-2z");
/// `Edit`.
const EDITAR: Icono = material!(
    "M3 17.25V21h3.75L17.81 9.94l-3.75-3.75L3 17.25zM20.71 7.04c.39-.39.39-1.02 0-1.41l-2.34-2.34c-.39-.39-1.02-.39-1.41 0l-1.83 1.83 3.75 3.75 1.83-1.83z"
);
/// `Sync`.
const SINCRO: Icono = material!(
    "M12 4V1L8 5l4 4V6c3.31 0 6 2.69 6 6 0 1.01-.25 1.97-.7 2.8l1.46 1.46C19.54 15.03 20 13.57 20 12c0-4.42-3.58-8-8-8zm0 14c-3.31 0-6-2.69-6-6 0-1.01.25-1.97.7-2.8L5.24 7.74C4.46 8.97 4 10.43 4 12c0 4.42 3.58 8 8 8v3l4-4-4-4v3z"
);
/// `PersonRemove`: quitar un aparato del grupo (el de `AparatosDelGrupoUi.kt`).
const QUITAR_APARATO: Icono = material!(
    "M14 8c0-2.21-1.79-4-4-4S6 5.79 6 8s1.79 4 4 4 4-1.79 4-4zm3 2v2h6v-2h-6zM2 18v2h16v-2c0-2.66-5.33-4-8-4s-8 1.34-8 4z"
);
/// `Download`.
const BAJAR: Icono = material!("M5,20h14v-2H5V20z M19,9h-4V3H9v6H5l7,7L19,9z");
/// `Send` (el `AutoMirrored`, que en izquierda a derecha es el mismo).
const ENVIAR: Icono = material!("M2.01 21L23 12 2.01 3 2 10l15 2-15 2z");
/// `History`: el de «Copias de seguridad», volver a como estaba.
const HISTORIAL: Icono = material!(
    "M13 3c-4.97 0-9 4.03-9 9H1l3.89 3.89.07.14L9 12H6c0-3.87 3.13-7 7-7s7 3.13 7 7-3.13 7-7 7c-1.93 0-3.68-.79-4.94-2.06l-1.42 1.42C8.27 19.99 10.51 21 13 21c4.97 0 9-4.03 9-9s-4.03-9-9-9zm-1 5v5l4.28 2.54.72-1.21-3.5-2.08V8H12z"
);
/// `Close`.
const CERRAR: Icono = material!(
    "M19 6.41L17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z"
);

// ------------------------------------------------------------------ pintar

/// Un aparato del grupo en la lista.
struct Miembro {
    id: String,
    nombre: String,
    letra: Option<String>,
    host: Option<(String, u16)>,
    cerca: bool,
    /// Es la conexion vieja de un aparato que se volvio a emparejar
    /// (`qa::duplicados`): con su ficha, para decir cuando se vio.
    duplicado: Option<qa::Ficha>,
}

/// **El rotulo de cada aparato del grupo** (`Grupo.rotulos`): su letra y, si
/// dos la comparten (uno que aun no la ha cambiado), los signos de su codigo
/// que los distinguen («A·K», «A·7»). Sin aviso de «letra repetida»
/// (Android 29-nov-2026): la letra es un rotulo y se arregla sola.
fn rotulos_del_grupo(id: &Identidad) -> Vec<(String, String)> {
    let mut todos: Vec<m::Aparato> = id
        .miembros
        .iter()
        .filter(|x| x.id != id.yo.id)
        .map(al_cable)
        .collect();
    todos.push(al_cable(&id.yo));
    pindesk_sincro::grupo::rotulos(&todos)
}

fn miembros(s: &Pantalla) -> Vec<Miembro> {
    let rotulos = rotulos_del_grupo(&s.identidad);
    // Los duplicados, con cuando se vio cada uno (lo de «Aparatos del grupo»).
    let disco = DiscoPc::nuevo(&s.raiz);
    let fichas: Vec<qa::Ficha> = s
        .identidad
        .miembros
        .iter()
        .filter(|x| x.id != s.identidad.yo.id)
        .map(|x| qa::Ficha {
            aparato: al_cable(x),
            visto: disco.visto_por_ultima_vez(&x.id),
        })
        .collect();
    let viejos = qa::duplicados(&fichas, Some(&al_cable(&s.identidad.yo)));
    let duplicado = |id: &str| {
        viejos
            .iter()
            .any(|v| v == id)
            .then(|| fichas.iter().find(|f| f.aparato.id == id).cloned())
            .flatten()
    };
    let mut v: Vec<Miembro> = s
        .identidad
        .miembros
        .iter()
        .filter(|x| x.id != s.identidad.yo.id)
        .map(|x| Miembro {
            id: x.id.clone(),
            nombre: x.nombre.clone(),
            letra: pindesk_sincro::grupo::rotulo_de(&rotulos, &x.id).or_else(|| x.letra.clone()),
            host: s
                .direcciones
                .iter()
                .find(|(i, _, _)| *i == x.id)
                .map(|(_, h, pu)| (h.clone(), *pu)),
            cerca: s.responden.get(&x.id).copied().unwrap_or(false),
            duplicado: duplicado(&x.id),
        })
        .collect();
    // Los disponibles primero, como en el movil.
    v.sort_by(|a, b| b.cerca.cmp(&a.cerca).then_with(|| a.nombre.cmp(&b.nombre)));
    v
}

fn rect(x: f32, y: f32, ancho: f32, alto: f32) -> RectF {
    RectF { x, y, ancho, alto }
}

fn menos(r: RectF, d: f32) -> RectF {
    rect(r.x + d, r.y + d, r.ancho - 2.0 * d, r.alto - 2.0 * d)
}

/// La `Caja` del movil: borde, fondo propio y esquinas de 18.
fn caja(p: &Pintor, r: RectF, e: f32) {
    p.rellenar_redondeado(r, 18.0 * e, pal().borde);
    p.rellenar_redondeado(menos(r, e), 17.0 * e, pal().tarjeta);
}

fn circulo(p: &Pintor, cx: f32, cy: f32, lado: f32, color: Color) {
    p.rellenar_redondeado(
        rect(cx - lado / 2.0, cy - lado / 2.0, lado, lado),
        lado / 2.0,
        color,
    );
}

/// `Letra` del movil: la letra del aparato en un circulo.
fn letra(p: &Pintor, letra: Option<&str>, cx: f32, cy: f32, lado: f32) {
    circulo(p, cx, cy, lado, pal().contenedor);
    let t = letra
        .map(|l| l.to_uppercase())
        .unwrap_or_else(|| "·".into());
    // Un rotulo de letra repetida («A·K7») es mas largo: mas pequeño, para
    // que quepa en el circulo.
    let tam = match t.chars().count() {
        0 | 1 => lado * 0.46,
        2 | 3 => lado * 0.31,
        _ => lado * 0.25,
    };
    let (w, h) = p.medir_texto(&t, tam);
    p.texto(&t, cx - w / 2.0, cy - h / 2.0, tam, pal().sobre_contenedor);
}

/// Lo que se pinta y se puede pulsar: se apunta junto con su accion.
struct Lienzo<'a> {
    p: &'a Pintor<'a>,
    e: f32,
    zonas: Vec<(RectF, Accion)>,
}

impl Lienzo<'_> {
    /// Un boton de Material: lleno (`Button`) o con borde (`OutlinedButton`).
    fn boton(&mut self, r: RectF, texto: &str, icono: Option<&Icono>, lleno: bool, a: Accion) {
        let (p, e) = (self.p, self.e);
        let radio = r.alto / 2.0;
        if lleno {
            p.rellenar_redondeado(r, radio, pal().acento);
        } else {
            p.rellenar_redondeado(r, radio, pal().contorno);
            p.rellenar_redondeado(menos(r, e), radio - e, pal().tarjeta);
        }
        let color = if lleno { pal().fondo } else { pal().acento };
        let tam = 14.0 * e;
        let (w, h) = p.medir_texto(texto, tam);
        let lado = 18.0 * e;
        let total = w + icono.map_or(0.0, |_| lado + 8.0 * e);
        let mut x = r.x + (r.ancho - total) / 2.0;
        if let Some(i) = icono {
            p.icono(i, rect(x, r.y + (r.alto - lado) / 2.0, lado, lado), color);
            x += lado + 8.0 * e;
        }
        p.texto(texto, x, r.y + (r.alto - h) / 2.0, tam, color);
        self.zonas.push((r, a));
    }

    /// Un `TextButton`: solo el texto. Devuelve lo que ocupa de ancho.
    fn boton_texto(&mut self, x: f32, y: f32, texto: &str, color: Color, a: Accion) -> f32 {
        let (p, e) = (self.p, self.e);
        let tam = 14.0 * e;
        let (w, h) = p.medir_texto(texto, tam);
        let r = rect(x, y, w + 24.0 * e, 40.0 * e);
        p.texto(texto, x + 12.0 * e, y + (r.alto - h) / 2.0, tam, color);
        self.zonas.push((r, a));
        r.ancho
    }

    /// Un `IconButton`: el icono de 24 y una zona de toque de 48.
    fn icono(&mut self, i: &Icono, cx: f32, cy: f32, color: Color, a: Accion) {
        let e = self.e;
        let lado = 24.0 * e;
        self.p
            .icono(i, rect(cx - lado / 2.0, cy - lado / 2.0, lado, lado), color);
        let toque = 48.0 * e;
        self.zonas
            .push((rect(cx - toque / 2.0, cy - toque / 2.0, toque, toque), a));
    }

    /// Un parrafo partido en lineas; devuelve el alto que ocupo.
    fn parrafo(&self, texto: &str, x: f32, y: f32, ancho: f32, tam: f32, color: Color) -> f32 {
        let (_, h) = self.p.medir_texto_ajustado(texto, tam, ancho);
        self.p.texto_ajustado(texto, x, y, tam, ancho, color);
        h
    }

    fn alto_de(&self, texto: &str, tam: f32, ancho: f32) -> f32 {
        self.p.medir_texto_ajustado(texto, tam, ancho).1
    }

    /// Una linea centrada en `[x, x + ancho]`.
    fn centrado(&self, texto: &str, x: f32, ancho: f32, y: f32, tam: f32, color: Color) {
        let (w, _) = self.p.medir_texto(texto, tam);
        if w <= ancho {
            self.p.texto(texto, x + (ancho - w) / 2.0, y, tam, color);
        } else {
            self.p.texto_linea(texto, x, y, tam, ancho, color);
        }
    }

    /// Un parrafo con cada linea centrada, como `TextAlign.Center`. DirectWrite
    /// lo haria solo, pero el pintor solo sabe alinear a la izquierda: se
    /// parte a mano por palabras. Devuelve el alto que ocupo.
    #[allow(clippy::too_many_arguments)]
    fn parrafo_centrado(
        &self,
        texto: &str,
        x: f32,
        y: f32,
        ancho: f32,
        tam: f32,
        color: Color,
    ) -> f32 {
        let (_, alto_linea) = self.p.medir_texto("Ag", tam);
        let mut yy = y;
        for renglon in texto.lines() {
            let mut linea = String::new();
            for palabra in renglon.split_whitespace() {
                let prueba = if linea.is_empty() {
                    palabra.to_string()
                } else {
                    format!("{linea} {palabra}")
                };
                if !linea.is_empty() && self.p.medir_texto(&prueba, tam).0 > ancho {
                    self.centrado(&linea, x, ancho, yy, tam, color);
                    yy += alto_linea;
                    linea = palabra.to_string();
                } else {
                    linea = prueba;
                }
            }
            self.centrado(&linea, x, ancho, yy, tam, color);
            yy += alto_linea;
        }
        yy - y
    }

    /// `CircularProgressIndicator`: tres cuartos de anillo que giran con el
    /// reloj. La ventana se repinta mientras hay uno (ver `animando`). **Sin
    /// animaciones** ([`pindesk_ui::giro::quieto`]), quieto desde arriba,
    /// como el `progress = 0.75` del movil.
    fn girando(&self, cx: f32, cy: f32, radio: f32, grosor: f32) {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let t = pindesk_ui::giro::fase(ms, 1200, pindesk_ui::giro::quieto());
        let inicio = t * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2;
        let puntos: Vec<(f32, f32)> = (0..=36)
            .map(|i| {
                let a = inicio + i as f32 / 36.0 * std::f32::consts::TAU * 0.75;
                (cx + radio * a.cos(), cy + radio * a.sin())
            })
            .collect();
        self.p.polilinea(&puntos, grosor, pal().acento);
    }

    /// `LinearProgressIndicator`: la pista y lo hecho encima.
    fn barra(&self, r: RectF, parte: f32) {
        self.p.rellenar_redondeado(r, r.alto / 2.0, pal().caja);
        let lleno = rect(r.x, r.y, r.ancho * parte.clamp(0.0, 1.0), r.alto);
        if lleno.ancho > 0.0 {
            self.p
                .rellenar_redondeado(lleno, r.alto / 2.0, pal().acento);
        }
    }

    /// `Titulo` del movil: el rotulo de cada seccion, en el color primario.
    fn titulo(&self, texto: &str, x: f32, y: &mut f32) {
        let e = self.e;
        *y += 22.0 * e;
        self.p.texto(texto, x + 4.0 * e, *y, 14.0 * e, pal().acento);
        *y += 28.0 * e;
    }
}

fn pintar(
    p: &Pintor,
    marco: Rect,
    escala: u32,
    textos: &Catalogo,
    s: &mut Pantalla,
    zonas: &mut Vec<(RectF, Accion)>,
) {
    let e = escala as f32 / 100.0;
    let ancho = marco.ancho as f32;
    let alto = marco.alto as f32;
    p.rellenar(rect(0.0, 0.0, ancho, alto), pal().fondo);

    let barra = BARRA * e;
    let mut l = Lienzo {
        p,
        e,
        zonas: Vec::new(),
    };

    // «¿Que sincronizar?» lleva abajo una barra fija con sus botones.
    let pie = if matches!(s.sub, Sub::Elegir(_)) {
        72.0 * e
    } else {
        0.0
    };

    // ---- el contenido, desplazable, por debajo de la barra
    p.empujar_recorte(rect(0.0, barra, ancho, alto - barra - pie));
    let mut y = barra - s.desplazamiento;
    match &s.sub {
        Sub::Recibir(r) => {
            // El movil deja 20 dp a los lados en estas pantallas.
            y = recibir_wifi::pintar(&mut l, textos, r, 20.0 * e, ancho - 40.0 * e, y);
        }
        Sub::Enviar(en) => {
            y = enviar_wifi::pintar(
                &mut l,
                textos,
                en,
                &s.responden,
                20.0 * e,
                ancho - 40.0 * e,
                y,
            );
        }
        Sub::Elegir(el) => {
            y = elegir::pintar(&mut l, textos, el, &s.identidad.yo.nombre, ancho, y);
        }
        Sub::Compartidos(c) => {
            y = compartidos_ui::pintar(&mut l, textos, c, 20.0 * e, ancho - 40.0 * e, y);
        }
        Sub::Copias(c) => {
            y = copias_ui::pintar(&mut l, textos, c, 20.0 * e, ancho - 40.0 * e, y);
        }
        Sub::Aparatos(a) => {
            y = aparatos_ui::pintar(&mut l, textos, a, 16.0 * e, ancho - 32.0 * e, y);
        }
        Sub::Nube(n) => {
            y = nube_ui::pintar(&mut l, textos, n, 20.0 * e, ancho - 40.0 * e, y);
        }
        Sub::Portada => y = pintar_portada(&mut l, textos, s, ancho, y),
    }
    y += 40.0 * e + pie;
    s.alto_contenido = y + s.desplazamiento - barra;
    p.soltar_recorte();

    // Lo de dentro solo es pulsable donde se ve: bajo la barra no.
    zonas.extend(
        std::mem::take(&mut l.zonas)
            .into_iter()
            .filter(|(r, _)| r.y + r.alto > barra && r.y < alto - pie),
    );
    if let Sub::Elegir(el) = &s.sub {
        elegir::pintar_pie(&mut l, textos, el, ancho, alto - pie, pie);
    }

    // ---- la barra: volver, el titulo y cerrar
    p.rellenar(rect(0.0, 0.0, ancho, barra), pal().fondo);
    let (titulo, vuelta) = match &s.sub {
        Sub::Portada => (textos.t("sinc-titulo"), Accion::Cerrar),
        Sub::Recibir(_) => (textos.t("rw-titulo"), Accion::Volver),
        Sub::Enviar(_) => (textos.t("ew-titulo"), Accion::Volver),
        Sub::Elegir(_) => (
            textos.t("sinc-elegir-titulo"),
            Accion::Elegir(elegir::Toque::Cancelar),
        ),
        Sub::Copias(_) => (textos.t("cop-titulo"), Accion::Volver),
        Sub::Aparatos(a) => (
            a.titulo(textos),
            Accion::Aparatos(aparatos_ui::Toque::Atras),
        ),
        Sub::Nube(_) => (textos.t("nube-titulo"), Accion::Volver),
        Sub::Compartidos(c) => (c.titulo(textos), Accion::Volver),
    };
    l.icono(&VOLVER, 28.0 * e, barra / 2.0, pal().texto, vuelta);
    let tam = 24.0 * e;
    let (_, h) = p.medir_texto(&titulo, tam);
    p.texto_linea(
        &titulo,
        56.0 * e,
        (barra - h) / 2.0,
        tam,
        ancho - 112.0 * e,
        pal().texto,
    );
    l.icono(
        &CERRAR,
        ancho - 28.0 * e,
        barra / 2.0,
        pal().suave,
        Accion::Cerrar,
    );

    // ---- los dialogos, encima de todo
    if let Sub::Copias(c) = &s.sub {
        // El de «¿Volver a esta copia?» es suyo y se pinta solo; si esta,
        // nada de debajo se toca.
        let mut suyo = Lienzo {
            p,
            e,
            zonas: Vec::new(),
        };
        if copias_ui::dialogo(&mut suyo, textos, c, ancho, alto) {
            l.zonas.clear();
            zonas.clear();
            zonas.append(&mut suyo.zonas);
            return;
        }
    }
    if let Sub::Aparatos(a) = &s.sub {
        // La confirmacion de «Quitar del grupo» es suya, como la de copias.
        let mut suyo = Lienzo {
            p,
            e,
            zonas: Vec::new(),
        };
        if aparatos_ui::dialogo(&mut suyo, textos, a, ancho, alto) {
            l.zonas.clear();
            zonas.clear();
            zonas.append(&mut suyo.zonas);
            return;
        }
    }
    if s.campo.is_some() || s.saliendo || s.fase != Fase::Nada {
        // Lo de debajo deja de ser pulsable mientras hay un dialogo, como
        // en Android.
        l.zonas.clear();
        zonas.clear();
        p.rellenar(rect(0.0, 0.0, ancho, alto), VELO);
        dialogo(&mut l, ancho, alto, textos, s);
    }
    zonas.append(&mut l.zonas);
}

/// La portada: las cajas de la pantalla del movil. Devuelve donde acaba.
fn pintar_portada(
    l: &mut Lienzo<'_>,
    textos: &Catalogo,
    s: &Pantalla,
    ancho: f32,
    mut y: f32,
) -> f32 {
    let (p, e) = (l.p, l.e);
    let x0 = 16.0 * e;
    let w = ancho - 32.0 * e;
    let xi = x0 + 16.0 * e;
    let wi = w - 32.0 * e;
    // Partida a lo ancho: en un panel estrecho no cabe en un renglon.
    y += l.parrafo(
        &textos.t("sinc-subtitulo"),
        xi,
        y,
        wi,
        14.0 * e,
        pal().suave,
    ) + 17.0 * e;

    // Este aparato
    let r = rect(x0, y, w, 80.0 * e);
    caja(p, r, e);
    let mi_rotulo =
        pindesk_sincro::grupo::rotulo_de(&rotulos_del_grupo(&s.identidad), &s.identidad.yo.id)
            .or_else(|| s.identidad.yo.letra.clone());
    letra(
        p,
        mi_rotulo.as_deref(),
        xi + 24.0 * e,
        r.y + r.alto / 2.0,
        48.0 * e,
    );
    p.texto(
        &textos.t("sinc-este-aparato"),
        xi + 62.0 * e,
        r.y + 16.0 * e,
        12.0 * e,
        pal().suave,
    );
    p.texto_linea(
        &s.identidad.yo.nombre,
        xi + 62.0 * e,
        r.y + 34.0 * e,
        22.0 * e,
        r.ancho - 140.0 * e,
        pal().texto,
    );
    l.icono(
        &EDITAR,
        r.x + r.ancho - 36.0 * e,
        r.y + r.alto / 2.0,
        pal().suave,
        Accion::Renombrar,
    );
    y += r.alto;

    // **Sin permiso de red** (3-nov-2026): el cortafuegos no deja entrar a
    // PinDesk y nadie lo veria. Se dice aqui, arriba, con su boton.
    if s.permiso_red == Some(false) {
        y += 12.0 * e;
        let titulo = textos.t("sinc-red-titulo");
        let txt = textos.t("sinc-red-texto");
        let h = l.alto_de(&txt, 13.0 * e, wi);
        let alto_caja = 16.0 * e + 22.0 * e + h + 12.0 * e + 44.0 * e + 16.0 * e;
        let r = rect(x0, y, w, alto_caja);
        caja(p, r, e);
        p.texto(&titulo, xi, y + 16.0 * e, 15.0 * e, pal().rojo_texto);
        l.parrafo(&txt, xi, y + 40.0 * e, wi, 13.0 * e, pal().texto);
        let rotulo = if s.pidiendo_permiso {
            textos.t("sinc-red-pidiendo")
        } else {
            textos.t("sinc-red-boton")
        };
        l.boton(
            rect(xi, y + 52.0 * e + h, wi, 44.0 * e),
            &rotulo,
            None,
            true,
            Accion::DarPermisoRed,
        );
        y += alto_caja;
    }

    // Tus aparatos
    let y_titulo = y;
    l.titulo(&textos.t("sinc-tus-aparatos"), x0, &mut y);
    if s.identidad.codigo.is_some() {
        // **«Aparatos del grupo ›» a la vista** (12-dic-2026): en la linea del
        // titulo, a la derecha, ademas de su fila debajo de la lista.
        let enlace = format!("{} ›", textos.t("qa-gestionar"));
        let (wt, _) = p.medir_texto(&enlace, 14.0 * e);
        l.boton_texto(
            x0 + w - wt - 24.0 * e,
            y_titulo + 11.0 * e,
            &enlace,
            pal().acento,
            Accion::AbrirAparatos,
        );
    }
    if s.identidad.codigo.is_none() {
        let txt = textos.t("sinc-sin-grupo");
        let h = l.alto_de(&txt, 14.0 * e, wi);
        let alto_caja = 16.0 * e + h + 14.0 * e + 56.0 * e + 48.0 * e + 16.0 * e;
        caja(p, rect(x0, y, w, alto_caja), e);
        l.parrafo(&txt, xi, y + 16.0 * e, wi, 14.0 * e, pal().texto);
        let yb = y + 30.0 * e + h;
        l.boton(
            rect(xi, yb, wi, 48.0 * e),
            &textos.t("sinc-crear-grupo"),
            None,
            true,
            Accion::CrearGrupo,
        );
        l.boton(
            rect(xi, yb + 56.0 * e, wi, 48.0 * e),
            &textos.t("sinc-unirme"),
            None,
            false,
            Accion::Unirme,
        );
        y += alto_caja;
    } else {
        y = pintar_grupo(l, textos, s, x0, w, y);
    }

    // Pasar algo a otra persona
    l.titulo(&textos.t("sinc-pasar"), x0, &mut y);
    let txt = textos.t("sinc-pasar-como");
    let tambien = textos.t("sinc-pasar-tambien");
    let h1 = l.alto_de(&txt, 14.0 * e, wi);
    let h2 = l.alto_de(&tambien, 12.0 * e, wi);
    let hp = 16.0 * e + h1 + 12.0 * e + 48.0 * e + 8.0 * e + h2 + 16.0 * e;
    caja(p, rect(x0, y, w, hp), e);
    l.parrafo(&txt, xi, y + 16.0 * e, wi, 14.0 * e, pal().texto);
    let yb = y + 28.0 * e + h1;
    let medio = (wi - 10.0 * e) / 2.0;
    l.boton(
        rect(xi, yb, medio, 48.0 * e),
        &textos.t("sinc-recibir"),
        Some(&BAJAR),
        true,
        Accion::AbrirRecibir,
    );
    l.boton(
        rect(xi + medio + 10.0 * e, yb, medio, 48.0 * e),
        &textos.t("sinc-enviar"),
        Some(&ENVIAR),
        false,
        Accion::AbrirEnviar,
    );
    l.parrafo(&tambien, xi, yb + 56.0 * e, wi, 12.0 * e, pal().suave);
    y += hp;

    // **Chats compartidos** (Android 13-oct-2026): entrar en uno con el
    // codigo de quien invita. Compartir uno se hace desde su proyecto.
    l.titulo(&textos.t("cc-portada-titulo"), x0, &mut y);
    let ccc = textos.t("cc-portada-como");
    let hccc = l.alto_de(&ccc, 14.0 * e, wi);
    let hbc = 16.0 * e + hccc + 12.0 * e + 48.0 * e + 16.0 * e;
    caja(p, rect(x0, y, w, hbc), e);
    l.parrafo(&ccc, xi, y + 16.0 * e, wi, 14.0 * e, pal().texto);
    l.boton(
        rect(xi, y + 28.0 * e + hccc, wi, 48.0 * e),
        &textos.t("cc-portada-entrar"),
        None,
        false,
        Accion::AbrirEntrarChat,
    );
    y += hbc;

    // La nube de los chats compartidos (1-nov-2026): la direccion y la llave.
    l.titulo(&textos.t("nube-titulo"), x0, &mut y);
    let nc = textos.t("nube-portada-como");
    let hnc = l.alto_de(&nc, 14.0 * e, wi);
    let hbn = 16.0 * e + hnc + 12.0 * e + 48.0 * e + 16.0 * e;
    caja(p, rect(x0, y, w, hbn), e);
    l.parrafo(&nc, xi, y + 16.0 * e, wi, 14.0 * e, pal().texto);
    l.boton(
        rect(xi, y + 28.0 * e + hnc, wi, 48.0 * e),
        &textos.t("nube-ajustes"),
        Some(&pindesk_render::icono::material::CLOUD),
        false,
        Accion::AbrirNube,
    );
    y += hbn;

    // Copias de seguridad (`CopiasActivity` del movil): el sitio al que ir
    // cuando un envio o una vuelta ha pisado algo.
    l.titulo(&textos.t("cop-titulo"), x0, &mut y);
    let cc = textos.t("cop-portada-como");
    let hcc = l.alto_de(&cc, 14.0 * e, wi);
    let hb = 16.0 * e + hcc + 12.0 * e + 48.0 * e + 16.0 * e;
    caja(p, rect(x0, y, w, hb), e);
    l.parrafo(&cc, xi, y + 16.0 * e, wi, 14.0 * e, pal().texto);
    l.boton(
        rect(xi, y + 28.0 * e + hcc, wi, 48.0 * e),
        &textos.t("cop-ver"),
        Some(&HISTORIAL),
        false,
        Accion::AbrirCopias,
    );
    y += hb;

    // Actividad
    let apagada = !presencia::encendida();
    if !s.registro.is_empty() || !s.mi_direccion.is_empty() || apagada {
        l.titulo(&textos.t("sinc-actividad"), x0, &mut y);
        let lineas = s.registro.len() + usize::from(!s.mi_direccion.is_empty());
        // Sin presencia, el movil no puede llamar a este equipo, y eso hay
        // que decirlo donde se dice por donde se escucha.
        let aviso = apagada.then(|| textos.t("sinc-presencia-apagada"));
        let ha = 16.0 * e
            + 20.0 * e * lineas as f32
            + aviso
                .as_ref()
                .map_or(0.0, |t| l.alto_de(t, 12.0 * e, wi) + 4.0 * e)
            + 12.0 * e;
        caja(p, rect(x0, y, w, ha), e);
        let mut yl = y + 16.0 * e;
        if let Some(t) = &aviso {
            yl += l.parrafo(t, xi, yl, wi, 12.0 * e, pal().rojo_texto) + 4.0 * e;
        }
        if !s.mi_direccion.is_empty() {
            let mut args = fluent_bundle::FluentArgs::new();
            args.set("dir", s.mi_direccion.clone());
            p.texto_linea(
                &textos.t_args("sinc-escuchando", &args),
                xi,
                yl,
                12.0 * e,
                wi,
                pal().suave,
            );
            yl += 20.0 * e;
        }
        for linea in &s.registro {
            p.texto_linea(linea, xi, yl, 12.0 * e, wi, pal().suave);
            yl += 20.0 * e;
        }
        y += ha;
    }
    y
}

/// «Tus aparatos» con grupo, y la caja de «Anadir otro aparato». Devuelve
/// donde acaba.
fn pintar_grupo(
    l: &mut Lienzo<'_>,
    textos: &Catalogo,
    s: &Pantalla,
    x0: f32,
    w: f32,
    mut y: f32,
) -> f32 {
    let (p, e) = (l.p, l.e);
    let xi = x0 + 16.0 * e;
    let wi = w - 32.0 * e;
    let lista = miembros(s);
    let ahora = ahora_ms();
    let fila = 64.0 * e;
    let disponibles: Vec<&Miembro> = lista
        .iter()
        .filter(|m| m.cerca && m.host.is_some())
        .collect();
    let vacio = textos.t("sinc-grupo-vacio");
    let mut alto_caja = 12.0 * e + 40.0 * e + fila * lista.len() as f32;
    if lista.is_empty() {
        alto_caja += l.alto_de(&vacio, 14.0 * e, wi) + 24.0 * e;
    }
    if disponibles.len() > 1 {
        alto_caja += 88.0 * e;
    }
    if lista.iter().any(|m| !m.cerca) {
        alto_caja += 28.0 * e;
    }
    caja(p, rect(x0, y, w, alto_caja), e);
    let y0 = y;
    y += 6.0 * e;
    if lista.is_empty() {
        y += l.parrafo(&vacio, xi, y + 12.0 * e, wi, 14.0 * e, pal().texto) + 24.0 * e;
    }
    for (n, mi) in lista.iter().enumerate() {
        if n > 0 {
            p.rellenar(rect(xi, y, wi, e.max(1.0)), pal().borde);
        }
        let cy = y + fila / 2.0;
        letra(p, mi.letra.as_deref(), xi + 18.0 * e, cy, 36.0 * e);
        let xt = xi + 48.0 * e;
        // A la derecha del todo, quitarlo del grupo (tras confirmar).
        let quitar = 40.0 * e;
        let ancho_boton = if mi.host.is_some() { 150.0 * e } else { 0.0 } + quitar;
        p.texto_linea(
            &mi.nombre,
            xt,
            cy - 18.0 * e,
            15.0 * e,
            wi - 48.0 * e - ancho_boton,
            pal().texto,
        );
        l.icono(
            &QUITAR_APARATO,
            xi + wi - quitar / 2.0,
            cy,
            pal().suave,
            Accion::QuitarAparato(mi.id.clone()),
        );
        circulo(
            p,
            xt + 4.0 * e,
            cy + 11.0 * e,
            8.0 * e,
            if mi.cerca {
                pal().verde
            } else {
                pal().contorno
            },
        );
        let cuando = ultima_vez(&s.raiz, &mi.id);
        let mut estado = if let Some(f) = &mi.duplicado {
            aparatos_ui::detalle_de_duplicado(textos, f, ahora)
        } else if mi.cerca {
            textos.t("sinc-disponible")
        } else {
            textos.t("sinc-no-encontrado")
        };
        if cuando > 0 && mi.duplicado.is_none() {
            let hace = hace_cuanto(textos, cuando, ahora);
            let mut args = fluent_bundle::FluentArgs::new();
            args.set("cuando", hace);
            estado.push_str(" · ");
            estado.push_str(&textos.t_args("sinc-sincronizado-hace", &args));
        }
        p.texto_linea(
            &estado,
            xt + 14.0 * e,
            cy + 3.0 * e,
            12.0 * e,
            wi - 62.0 * e - ancho_boton,
            if mi.duplicado.is_some() {
                pal().naranja_texto
            } else {
                pal().suave
            },
        );
        if let Some((h, pu)) = &mi.host {
            let a = Accion::SincronizarCon(mi.nombre.clone(), h.clone(), *pu);
            let r = rect(
                xi + wi - ancho_boton + 10.0 * e,
                cy - 20.0 * e,
                ancho_boton - quitar - 10.0 * e,
                40.0 * e,
            );
            if mi.cerca {
                l.boton(r, &textos.t("sinc-sincronizar"), Some(&SINCRO), true, a);
            } else {
                l.boton(r, &textos.t("sinc-probar"), None, false, a);
            }
        }
        y += fila;
    }
    if disponibles.len() > 1 {
        // «Sincronizar con todos (n)»: uno detras de otro y sin preguntar
        // (`sincronizarConTodos`).
        let todos: Vec<(String, String, u16)> = disponibles
            .iter()
            .filter_map(|m| {
                let (h, pu) = m.host.as_ref()?;
                Some((m.nombre.clone(), h.clone(), *pu))
            })
            .collect();
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("n", disponibles.len().to_string());
        l.boton(
            rect(xi, y + 8.0 * e, wi, 48.0 * e),
            &textos.t_args("sinc-con-todos", &args),
            Some(&SINCRO),
            true,
            Accion::SincronizarConTodos(todos),
        );
        y += 64.0 * e;
        // Con tres o mas se dice que van en dos rondas, como en el movil.
        let como = if disponibles.len() > 2 {
            textos.t("sinc-con-todos-rondas")
        } else {
            textos.t("sinc-con-todos-como")
        };
        p.texto_linea(&como, xi, y, 12.0 * e, wi, pal().suave);
        y += 24.0 * e;
    }
    if lista.iter().any(|m| !m.cerca) {
        p.texto_linea(
            &textos.t("sinc-si-no-aparece"),
            xi,
            y + 6.0 * e,
            12.0 * e,
            wi,
            pal().suave,
        );
        y += 28.0 * e;
    }
    l.boton_texto(
        x0 + 6.0 * e,
        y,
        &textos.t("sinc-con-direccion"),
        pal().acento,
        Accion::ConectarDireccion,
    );
    y = y0 + alto_caja + 12.0 * e;

    // **Los duplicados, a la vista** (12-dic-2026): las conexiones viejas de
    // los aparatos que se volvieron a emparejar, y quitarlas de una vez.
    let n_dup = lista.iter().filter(|m| m.duplicado.is_some()).count();
    if n_dup > 0 {
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("n", n_dup as i64);
        let txt = textos.t_args("qa-duplicados-texto", &args);
        let boton = textos.t_args("qa-quitar-duplicados", &args);
        let h = l.alto_de(&txt, 13.0 * e, wi);
        let hc = 16.0 * e + h + 12.0 * e + 48.0 * e + 16.0 * e;
        caja(p, rect(x0, y, w, hc), e);
        l.parrafo(&txt, xi, y + 16.0 * e, wi, 13.0 * e, pal().naranja_texto);
        l.boton(
            rect(xi, y + 28.0 * e + h, wi, 48.0 * e),
            &boton,
            None,
            true,
            Accion::QuitarDuplicados,
        );
        y += hc + 12.0 * e;
    }

    // **Aparatos del grupo** (Android 0.284): cuando se vio cada uno, y
    // quitar los que ya no se usan. Una fila que se toca, con su detalle.
    let titulo = textos.t("qa-gestionar");
    let det = textos.t("qa-gestionar-detalle");
    let wt = wi - 40.0 * e - 32.0 * e;
    let hd = l.alto_de(&det, 12.0 * e, wt);
    let r = rect(
        x0,
        y,
        w,
        (14.0 * e + 20.0 * e + hd + 14.0 * e).max(64.0 * e),
    );
    caja(p, r, e);
    let lado = 24.0 * e;
    p.icono(
        &pindesk_render::icono::material::GROUP,
        rect(xi, r.y + (r.alto - lado) / 2.0, lado, lado),
        pal().suave,
    );
    p.texto_linea(
        &titulo,
        xi + 40.0 * e,
        r.y + 14.0 * e,
        15.0 * e,
        wt,
        pal().texto,
    );
    l.parrafo(
        &det,
        xi + 40.0 * e,
        r.y + 36.0 * e,
        wt,
        12.0 * e,
        pal().suave,
    );
    p.icono(
        &pindesk_render::icono::material::CHEVRON_RIGHT,
        rect(
            r.x + r.ancho - 16.0 * e - lado,
            r.y + (r.alto - lado) / 2.0,
            lado,
            lado,
        ),
        pal().suave,
    );
    l.zonas.push((r, Accion::AbrirAparatos));
    y += r.alto + 12.0 * e;

    // Anadir otro aparato
    let como = textos.t("sinc-anadir-como");
    let hc_como = l.alto_de(&como, 14.0 * e, wi);
    // Con el codigo a la vista, su QR debajo (`pindesk://emparejar`).
    let lado_qr = 200.0 * e;
    let qr_como = textos.t("sinc-qr-como");
    let alto_qr = match &s.qr_emparejar {
        Some(_) => 12.0 * e + lado_qr + 8.0 * e + l.alto_de(&qr_como, 12.0 * e, wi),
        None => 0.0,
    };
    let hc = 16.0 * e
        + 26.0 * e
        + hc_como
        + 10.0 * e
        + 60.0 * e
        + alto_qr
        + 4.0 * e
        + 40.0 * e
        + 12.0 * e;
    caja(p, rect(x0, y, w, hc), e);
    p.texto(
        &textos.t("sinc-anadir"),
        xi,
        y + 16.0 * e,
        16.0 * e,
        pal().texto,
    );
    l.parrafo(&como, xi, y + 42.0 * e, wi, 14.0 * e, pal().texto);
    let rc = rect(xi, y + 52.0 * e + hc_como, wi, 60.0 * e);
    p.rellenar_redondeado(rc, 12.0 * e, pal().caja);
    let (t, tam) = if s.ver_codigo {
        (
            legible(s.identidad.codigo.as_deref().unwrap_or_default()),
            26.0 * e,
        )
    } else {
        (textos.t("sinc-toca-codigo"), 15.0 * e)
    };
    let (wt, ht) = p.medir_texto(&t, tam);
    p.texto(
        &t,
        rc.x + (rc.ancho - wt) / 2.0,
        rc.y + (rc.alto - ht) / 2.0,
        tam,
        pal().texto,
    );
    l.zonas.push((rc, Accion::VerCodigo));
    if let Some(qr) = &s.qr_emparejar {
        let rq = rect(
            xi + (wi - lado_qr) / 2.0,
            rc.y + rc.alto + 12.0 * e,
            lado_qr,
            lado_qr,
        );
        crate::recibir::pintar_qr(p, rq, qr);
        l.parrafo_centrado(
            &qr_como,
            xi,
            rq.y + lado_qr + 8.0 * e,
            wi,
            12.0 * e,
            pal().suave,
        );
    }
    l.boton_texto(
        xi - 12.0 * e,
        rc.y + rc.alto + alto_qr + 4.0 * e,
        &textos.t("sinc-salir"),
        pal().rojo_texto,
        Accion::SalirDelGrupo,
    );
    y + hc
}

/// Un `OutlinedTextField`: el rotulo sobre el borde, la pista en gris y el
/// cursor al final.
#[allow(clippy::too_many_arguments)]
fn campo(
    l: &mut Lienzo<'_>,
    r: RectF,
    rotulo: &str,
    texto: &CajaLinea,
    pista: &str,
    activo: bool,
    a: Accion,
) {
    let (p, e) = (l.p, l.e);
    let borde = if activo { 2.0 * e } else { e };
    p.rellenar_redondeado(
        r,
        6.0 * e,
        if activo { pal().acento } else { pal().contorno },
    );
    p.rellenar_redondeado(menos(r, borde), 5.0 * e, pal().dialogo);
    if !rotulo.is_empty() {
        let (wr, _) = p.medir_texto(rotulo, 11.0 * e);
        p.rellenar(
            rect(r.x + 10.0 * e, r.y - 7.0 * e, wr + 8.0 * e, 14.0 * e),
            pal().dialogo,
        );
        p.texto(
            rotulo,
            r.x + 14.0 * e,
            r.y - 8.0 * e,
            11.0 * e,
            if activo { pal().acento } else { pal().suave },
        );
    }
    // Lo escrito, con la caja comun: la rayita donde se escribe, lo elegido
    // y el texto corrido si no cabe.
    let hueco = RectF {
        x: r.x + 16.0 * e,
        ancho: (r.ancho - 32.0 * e).max(1.0),
        ..r
    };
    texto.pintar(
        p,
        r,
        hueco,
        16.0 * e,
        pista,
        &crate::caja_texto::Colores {
            texto: pal().texto,
            invitacion: pal().suave,
            seleccion: Color {
                a: 0.35,
                ..pal().acento
            },
            rayita: pal().acento,
        },
        activo,
        std::time::Instant::now(),
    );
    l.zonas.push((r, a));
}

/// Los `AlertDialog` del movil: titulo, texto, campos y los botones de texto
/// abajo a la derecha.
/// La barra de «Sincronizando»: con total, lo hecho y «x de y · velocidad»
/// debajo (`LinearProgressIndicator(progress = …)`); sin total, un trozo que
/// va y viene, como el indeterminado del movil.
fn barra_de_progreso(l: &Lienzo<'_>, t: &vuelta::Trabajo, r: RectF) {
    let (p, e) = (l.p, l.e);
    if t.total > 0 {
        l.barra(r, t.hechos as f32 / t.total as f32);
        let hecho = vuelta::tamano_legible(t.hechos as i64);
        let texto = format!(
            "{} de {} · {}",
            if hecho.is_empty() {
                "0 B".into()
            } else {
                hecho
            },
            vuelta::tamano_legible(t.total as i64),
            t.velocidad
        );
        p.texto_linea(&texto, r.x, r.y + 12.0 * e, 12.0 * e, r.ancho, pal().suave);
    } else if pindesk_ui::giro::quieto() {
        // Sin animaciones, la barra sin total se queda a medias, quieta
        // (`LinearProgressIndicator(progress = 0.5)` del movil).
        l.barra(r, 0.5);
    } else {
        p.rellenar_redondeado(r, r.alto / 2.0, pal().caja);
        let fase = pindesk_ui::giro::fase(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0),
            1600,
            false,
        );
        let largo = r.ancho * 0.3;
        let x = r.x - largo + (r.ancho + largo) * fase;
        let desde = x.max(r.x);
        let hasta = (x + largo).min(r.x + r.ancho);
        if hasta > desde {
            p.rellenar_redondeado(
                rect(desde, r.y, hasta - desde, r.alto),
                r.alto / 2.0,
                pal().acento,
            );
        }
    }
}

fn dialogo(l: &mut Lienzo<'_>, ancho: f32, alto: f32, textos: &Catalogo, s: &Pantalla) {
    let (p, e) = (l.p, l.e);
    let w = (ancho - 48.0 * e).min(380.0 * e);
    let x = (ancho - w) / 2.0;
    let dentro = w - 48.0 * e;
    let (titulo, cuerpo): (String, String) = if let Some(c) = &s.campo {
        match c.que {
            QueCampo::Nombre => (textos.t("sinc-nombre-titulo"), textos.t("sinc-nombre-como")),
            QueCampo::Codigo => (textos.t("sinc-unirme-titulo"), textos.t("sinc-unirme-como")),
            QueCampo::Direccion => (
                textos.t("sinc-direccion-titulo"),
                textos.t("sinc-direccion-como"),
            ),
        }
    } else if s.saliendo {
        (textos.t("sinc-salir-titulo"), textos.t("sinc-salir-como"))
    } else {
        match &s.fase {
            Fase::Trabajando(t) => (textos.t("sinc-un-momento"), t.clone()),
            Fase::Progreso(t) => (textos.t("sinc-sincronizando"), t.texto.clone()),
            Fase::Terminado { titulo, texto, .. } => (titulo.clone(), texto.clone()),
            Fase::Fallo(t) => (textos.t("sinc-no-se-pudo"), t.clone()),
            Fase::Nada => return,
        }
    };
    // Primero se mide, luego se pinta: el alto depende del texto.
    let h_cuerpo = l.alto_de(&cuerpo, 14.0 * e, dentro);
    let campos = match &s.campo {
        Some(c) if c.que == QueCampo::Codigo => 2.0,
        Some(_) => 1.0,
        None => 0.0,
    };
    let con_la_mia =
        matches!(&s.campo, Some(c) if c.que == QueCampo::Direccion) && !s.mi_direccion.is_empty();
    // Lo de debajo del texto en una vuelta: el aviso del final, en el color
    // de los errores, o la barra mientras pasan archivos.
    let sin_campo = s.campo.is_none() && !s.saliendo;
    let aviso = match &s.fase {
        Fase::Terminado { aviso: Some(a), .. } if sin_campo => Some(a.as_str()),
        _ => None,
    };
    let progreso = match &s.fase {
        Fase::Progreso(t) if sin_campo => Some(t),
        _ => None,
    };
    let h_aviso = aviso.map_or(0.0, |a| l.alto_de(a, 14.0 * e, dentro) + 10.0 * e);
    let h_barra = if progreso.is_some() { 36.0 * e } else { 0.0 };
    let h = 24.0 * e
        + 36.0 * e
        + h_cuerpo
        + 12.0 * e
        + h_aviso
        + h_barra
        + campos * 70.0 * e
        + if con_la_mia { 48.0 * e } else { 0.0 }
        + 56.0 * e;
    let y = ((alto - h) / 2.0).max(8.0 * e);
    p.rellenar_redondeado(rect(x, y, w, h), 28.0 * e, pal().dialogo);
    let xi = x + 24.0 * e;
    let mut yy = y + 24.0 * e;
    p.texto_linea(&titulo, xi, yy, 22.0 * e, dentro, pal().texto);
    yy += 36.0 * e;
    yy += l.parrafo(&cuerpo, xi, yy, dentro, 14.0 * e, pal().texto) + 12.0 * e;
    if let Some(a) = aviso {
        yy += l.parrafo(a, xi, yy, dentro, 14.0 * e, pal().rojo_texto) + 10.0 * e;
    }
    if let Some(t) = progreso {
        barra_de_progreso(l, t, rect(xi, yy, dentro, 4.0 * e));
        yy += h_barra;
    }

    if let Some(c) = &s.campo {
        let r = |yy: f32| rect(xi, yy + 8.0 * e, dentro, 52.0 * e);
        match c.que {
            QueCampo::Nombre => {
                campo(l, r(yy), "", &c.texto, "", true, Accion::CampoPrincipal);
                yy += 70.0 * e;
            }
            QueCampo::Codigo => {
                campo(
                    l,
                    r(yy),
                    &textos.t("sinc-codigo"),
                    &c.texto,
                    "ABCDE-23456",
                    !c.en_extra,
                    Accion::CampoPrincipal,
                );
                yy += 70.0 * e;
                campo(
                    l,
                    r(yy),
                    &textos.t("sinc-direccion"),
                    &c.extra,
                    "192.168.1.20:47474",
                    c.en_extra,
                    Accion::CampoExtra,
                );
                yy += 70.0 * e;
            }
            QueCampo::Direccion => {
                campo(
                    l,
                    r(yy),
                    "",
                    &c.texto,
                    "192.168.1.20:47474",
                    true,
                    Accion::CampoPrincipal,
                );
                yy += 70.0 * e;
                if con_la_mia {
                    p.texto(&textos.t("sinc-la-de-este"), xi, yy, 12.0 * e, pal().suave);
                    p.texto(&s.mi_direccion, xi, yy + 18.0 * e, 18.0 * e, pal().texto);
                    yy += 48.0 * e;
                }
            }
        }
    }

    // Los botones de texto, a la derecha, como los de `AlertDialog`. El de
    // aceptar se apaga mientras lo escrito no vale, como `enabled = ...`.
    let (principal, listo, accion, cancelar) = if let Some(c) = &s.campo {
        let (t, listo) = match c.que {
            QueCampo::Nombre => (textos.t("sinc-guardar"), !c.texto.trim().is_empty()),
            QueCampo::Codigo => (
                textos.t("sinc-unirme-boton"),
                codigo_valido(&pindesk_sincro::codigo::limpiar(&c.texto)),
            ),
            QueCampo::Direccion => (
                textos.t("sinc-conectar"),
                partir_direccion(&c.texto).is_some(),
            ),
        };
        (t, listo, Accion::Aceptar, true)
    } else if s.saliendo {
        (
            textos.t("sinc-salir-boton"),
            true,
            Accion::ConfirmarSalir,
            true,
        )
    } else if matches!(s.fase, Fase::Trabajando(_) | Fase::Progreso(_)) {
        // Ocultar, y al lado «Detener» (Android 0.236).
        (textos.t("sinc-ocultar"), true, Accion::CerrarFase, true)
    } else {
        (textos.t("sinc-vale"), true, Accion::CerrarFase, false)
    };
    let (wp, _) = p.medir_texto(&principal, 14.0 * e);
    let xp = x + w - 24.0 * e - wp - 24.0 * e;
    let yb = yy + 4.0 * e;
    l.boton_texto(
        xp,
        yb,
        &principal,
        if listo { pal().acento } else { pal().contorno },
        accion,
    );
    if cancelar {
        let trabajando = s.campo.is_none()
            && !s.saliendo
            && matches!(s.fase, Fase::Trabajando(_) | Fase::Progreso(_));
        let (t, a) = if trabajando {
            (textos.t("sinc-detener"), Accion::Detener)
        } else {
            (textos.t("sinc-cancelar"), Accion::Cancelar)
        };
        let (ws, _) = p.medir_texto(&t, 14.0 * e);
        l.boton_texto(xp - ws - 32.0 * e, yb, &t, pal().acento, a);
    }
}

/// El lado largo de la previa que viaja en el manifiesto de una foto.
const LADO_DE_LA_PREVIA: u32 = 160;

/// **Las previas de las fotos en la sincronizacion por trozos** (`trozos1`,
/// Android 0.282, `ImagenesEnLaSincro`): el manifiesto de cada foto que sale
/// de aqui lleva una miniatura JPEG de [LADO_DE_LA_PREVIA] px, que el otro
/// pinta mientras llega el original. Una vez por proceso.
fn previas_de_la_sincro() {
    static UNA: std::sync::Once = std::sync::Once::new();
    UNA.call_once(|| {
        pindesk_sincro::trozos::previas::poner_hacedor(Some(Box::new(|f, _| previa_de_foto(f))));
    });
}

/// La previa de `f` si es una foto; nada si no lo es o no cabe.
fn previa_de_foto(f: &Path) -> Option<Vec<u8>> {
    let ext = f.extension()?.to_str()?.to_ascii_lowercase();
    if !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "bmp") {
        return None;
    }
    let img = pindesk_codec::cargar(f)
        .ok()
        .filter(|i| i.ancho > 0 && i.alto > 0)?;
    let lado = img.ancho.max(img.alto);
    let img = if lado > LADO_DE_LA_PREVIA {
        let k = LADO_DE_LA_PREVIA as f32 / lado as f32;
        let w = ((img.ancho as f32 * k).round() as u32).max(1);
        let h = ((img.alto as f32 * k).round() as u32).max(1);
        pindesk_codec::redimensionar(img, w, h).ok()?
    } else {
        img
    };
    let b = pindesk_codec::imagen::codificar_jpg(&img, 60).ok()?;
    (b.len() <= pindesk_sincro::trozos::PREVIA_MAXIMA).then_some(b)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Los tres casos de la cola de pedidos, en una sola prueba porque
    /// comparten el estatico y correr a la vez se pisarian.
    #[test]
    fn el_pedido_se_recoge_una_sola_vez_y_gana_el_ultimo() {
        PEDIDO.lock().unwrap().take();
        // Caso negativo: sin nadie que pida nada, no hay que entrar en nada.
        assert_eq!(tomar_pedido(), None);
        dejar_pedido(Pedido::Enviar(vec![PathBuf::from("uno.png")]));
        dejar_pedido(Pedido::Enviar(vec![PathBuf::from("dos.png")]));
        assert_eq!(
            tomar_pedido(),
            Some(Pedido::Enviar(vec![PathBuf::from("dos.png")]))
        );
        // Y recogido no vuelve: si no, cada vuelta del bucle volveria a
        // entrar en «Enviar» y no se podria salir de esa pantalla.
        assert_eq!(tomar_pedido(), None);
    }

    /// Sin ficheros no se abre nada: un mensaje sin adjunto no tiene que
    /// sacar la ventana de Sincronizar a la cara.
    #[test]
    fn enviar_por_wifi_sin_rutas_no_deja_pedido() {
        PEDIDO.lock().unwrap().take();
        enviar_por_wifi(
            pindesk_store::Idioma::Espanol,
            Ubicacion::Portable {
                raiz: PathBuf::from("."),
            },
            Vec::new(),
        );
        assert_eq!(tomar_pedido(), None);
    }

    #[test]
    fn una_direccion_con_puerto_se_parte_y_sin_puerto_va_el_de_siempre() {
        assert_eq!(
            partir_direccion(" 192.168.1.20:5000 "),
            Some(("192.168.1.20".into(), 5000))
        );
        assert_eq!(
            partir_direccion("192.168.1.20"),
            Some(("192.168.1.20".into(), pindesk_sincro::PUERTO))
        );
        assert_eq!(partir_direccion(""), None);
        assert_eq!(partir_direccion("1.2.3.4:abc"), None);
    }

    #[test]
    fn el_codigo_se_lee_en_dos_mitades_como_en_el_movil() {
        assert_eq!(legible("K7Q2M9XMPA"), "K7Q2M-9XMPA");
        assert_eq!(legible("K7Q2"), "K7Q2");
    }

    #[test]
    fn los_campos_del_dialogo_son_la_caja_comun_con_sus_topes() {
        let pp = &mut crate::caja_texto::PortapapelesWindows;
        // El nombre ya puesto va elegido: escribir lo sustituye.
        let mut c = Campo::nuevo(QueCampo::Nombre, "Portatil de obra".into());
        assert_eq!(c.texto.seleccionado(), Some("Portatil de obra"));
        c.activa().caracter('X');
        assert_eq!(c.texto.texto(), "X");
        // Ctrl+Z lo devuelve.
        assert!(c.activa().tecla(0x5A, false, true, pp).cambio());
        assert_eq!(c.texto.texto(), "Portatil de obra");
        // Fin y Ctrl+Retroceso: la palabra entera.
        c.activa().tecla(0x23, false, false, pp);
        c.activa().tecla(0x08, false, true, pp);
        assert_eq!(c.texto.texto(), "Portatil de ");
        // Unirse: el codigo no pasa de 14 y la direccion va aparte.
        let mut u = Campo::nuevo(QueCampo::Codigo, String::new());
        for ch in "ABCDE-23456-XYZW".chars() {
            u.activa().caracter(ch);
        }
        assert_eq!(
            u.texto.texto(),
            "ABCDE-23456-XY",
            "caso negativo: tope de 14"
        );
        u.en_extra = true;
        u.activa().pegar_texto("192.168.1.20:47474\r\n");
        assert_eq!(u.extra.texto(), "192.168.1.20:47474");
        assert_eq!(u.texto.texto(), "ABCDE-23456-XY", "el codigo no se toca");
    }

    #[test]
    fn un_codigo_tecleado_con_guion_y_minusculas_vale_y_uno_corto_no() {
        assert!(codigo_valido(&pindesk_sincro::codigo::limpiar(
            "k7q2m-9xmpa"
        )));
        assert!(!codigo_valido(&pindesk_sincro::codigo::limpiar("k7q2m")));
    }

    #[test]
    fn hace_cuanto_habla_como_el_movil() {
        let h = 60_000;
        let t = textos();
        assert_eq!(hace_cuanto(t, 0, 30_000), "ahora mismo");
        assert_eq!(hace_cuanto(t, 0, 5 * h), "hace 5 min");
        assert_eq!(hace_cuanto(t, 0, 120 * h), "hace 2 h");
        assert_eq!(hace_cuanto(t, 0, 30 * 60 * h), "ayer");
        assert_eq!(hace_cuanto(t, 0, 3 * 24 * 60 * h), "hace 3 días");
        assert_eq!(
            hace_cuanto(t, 10, 0),
            "ahora mismo",
            "un reloj que va atras no da negativos"
        );
    }

    #[test]
    fn las_direcciones_se_leen_con_el_formato_del_movil_y_lo_roto_se_salta() {
        let v = leer_direcciones_de("abc\t192.168.1.5\t47474\nroto\nx\t1.2.3.4\tnope\n");
        assert_eq!(v, vec![("abc".into(), "192.168.1.5".into(), 47474)]);
    }

    #[test]
    fn la_letra_libre_es_la_primera_que_nadie_tiene() {
        assert_eq!(letra_libre(&[]), Some('a'));
        assert_eq!(letra_libre(&['a', 'b', 'd']), Some('c'));
        let todas: Vec<char> = ('a'..='z').collect();
        assert_eq!(letra_libre(&todas), None);
    }

    #[test]
    fn al_juntar_gana_lo_que_dice_de_si_mismo_quien_habla() {
        let mio = Aparato {
            id: "t".into(),
            nombre: "Tableta vieja".into(),
            ..Default::default()
        };
        let suyo = m::Aparato {
            id: "t".into(),
            nombre: "Tableta".into(),
            ..Default::default()
        };
        let otro = m::Aparato {
            id: "p".into(),
            nombre: "Portatil".into(),
            ..Default::default()
        };
        let sin = juntar(
            std::slice::from_ref(&mio),
            &[suyo.clone(), otro.clone()],
            None,
        );
        assert_eq!(sin.len(), 2);
        assert_eq!(
            sin[0].nombre, "Tableta vieja",
            "sin quien hable, lo mio se queda"
        );
        let con = juntar(&[mio], &[otro], Some(&suyo));
        assert_eq!(
            con.iter().find(|a| a.id == "t").map(|a| a.nombre.as_str()),
            Some("Tableta")
        );
    }

    #[test]
    fn un_codigo_nuevo_tiene_diez_signos_del_alfabeto_del_grupo() {
        let c = codigo_nuevo().expect("el sistema da azar");
        assert!(codigo_valido(&c), "{c}");
    }
}
