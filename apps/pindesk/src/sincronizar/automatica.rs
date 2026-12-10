//! **Sincronizar solo, con la aplicacion abierta** (8-oct-2026).
//!
//! El usuario: «mejora la sincronizacion para que funcione aun cuando no
//! estamos en la pestana de sincronizar, para que se sincronice todo con solo
//! tener la app abierta». Android no lo hace (alli se sincroniza a mano o
//! cuando llama el otro), asi que la regla es nuestra y la aprobo el usuario:
//!
//! - **Con quien**: los aparatos del grupo que contestan a la sonda de
//!   [`super::presencia`] (que ya corre con la aplicacion). Con los demas no
//!   se intenta: cada intento con uno apagado cuesta agotar la conexion.
//! - **Cuando**: al aparecer uno en la red (el movil entra en el Wi-Fi o abre
//!   PinDesk); al cambiar algo en los chats de este equipo, tras
//!   [`QUIETO`] sin mas cambios; y cada [`PERIODO`] mientras haya alguno, que
//!   es como llega lo hecho en el movil (el movil no avisa de sus cambios).
//! - **Como**: igual que «Sincronizar con todos», con lo elegido la ultima vez
//!   con cada aparato ([`super::en_fondo::lanzar_callada`]). Si ya hay una
//!   vuelta en marcha —de la ventana, de Flow o del movil que llamo—, espera.
//! - **Sin ruido**: sin globos cuando sale bien y no trae nada. Avisa si llega
//!   algo del otro lado, o si falla [`FALLOS_PARA_AVISAR`] veces seguidas (una
//!   vez, no en cada intento). Lo hecho queda en «Actividad» de la ventana.
//! - Se apaga con `[sincro] automatica = false` en `ajustes.toml`.
//!
//! **Las tareas, al instante** (10-oct-2026, el usuario: «implementa una
//! funcion para sincronizar las tareas de forma rapida a todos los
//! dispositivos»). Esperar [`QUIETO`] esta bien para un mensaje que se
//! escribe, no para una casilla: quien tacha en el PC mira el movil y la
//! quiere tachada ya. Asi que lo que toca tareas lo dice ([`avisar_tareas`],
//! desde `pedidos`, el panel del chat, el pin de la lista y el recordatorio)
//! y, tras [`CALMA_TAREAS`] sin mas toques (o [`TOPE_TAREAS`] desde el
//! primero, si no paran), sale una vuelta **solo con esos chats** con todos
//! los que contestan (`vuelta::solo_estos`: el cable es el de siempre). Si
//! ya hay una vuelta en marcha, espera a que acabe y sale detras; nunca a la
//! par. Sin globos: lo hecho queda en «Actividad». Quien no contesta lo
//! recibe con la vuelta entera al aparecer, como todo. La de siempre sigue
//! detras ([`QUIETO`]): si la rapida no llego a alguno, esa lo arregla.
//!
//! **Reintentar sin esperar al periodo** (27-oct-2026, Android
//! `SincronizacionAutomatica.Reintentos`, guia para Windows §4–§5). Antes una
//! vuelta que fallaba, o que encontraba al otro ocupado, no se repetia hasta
//! el siguiente [`PERIODO`]: diez minutos. Y si los dos aparatos se llamaban
//! a la vez, cada uno encontraba al otro ocupado y los dos esperaban esos
//! diez minutos. Ahora:
//!
//! - **Un fallo de verdad** se reintenta a los cinco segundos, el doble,
//!   el doble… hasta cinco minutos, con ±25 % de azar
//!   ([`espera_tras_fallo`]). Salir bien lo borra.
//! - **«Ocupado»** (el otro, o aqui, con otra vuelta en marcha) no es un
//!   fallo: se reintenta entre uno y cuatro segundos, con azar para que
//!   dos que chocaron no vuelvan a chocar al mismo compas
//!   ([`espera_si_ocupado`]). Las cuentas son las de
//!   `pindesk_sincro::reintentos`, compartidas con el nucleo.
//! - **Al volver la red** (`pindesk_shell::red`, cuando Windows cambia una
//!   direccion) se sondea enseguida, al grupo y a las personas, y lo que
//!   esperaba para reintentar se intenta ya ([`Reloj::volvio_la_red`]).
//! - **Al volver de la suspension** (3-nov-2026, `pindesk_shell::red::
//!   al_despertar`, y por si no avisa, el reloj: [`se_durmio`]): se sondea
//!   ya y quien conteste cuenta como recien aparecido ([`Reloj::desperto`]),
//!   asi que se sincroniza enseguida y no al siguiente [`PERIODO`]. La
//!   politica entera, y lo que tiene que hacer Android, en
//!   `docs/emparejar.md` («En segundo plano»).
//!
//! **Encendida salvo que el usuario la apague**, para los aparatos y para las
//! personas de los chats compartidos: sin `automatica` en `ajustes.toml`
//! (instalacion nueva, o un fichero de antes) vale `true`
//! (`pindesk_store::ajustes::Sincro`).
//!
//! La decision es pura ([`Reloj::siguiente`]) y se prueba sin red.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, mpsc};
use std::time::Duration;

use pindesk_sincro::baliza::Trabajo;

use super::Fase;
use super::en_fondo::Arranque;
use super::presencia::{self, Novedad};

/// Lo que se espera sin mas toques en las tareas antes de mandarlas: lo
/// justo para que tres casillas seguidas viajen en una vuelta.
pub const CALMA_TAREAS: i64 = 600;
/// Y lo mas que se espera desde el primer toque, aunque no paren: quien
/// tacha una lista entera ve llegar las primeras mientras sigue.
pub const TOPE_TAREAS: i64 = 1_500;
/// Cada cuanto se vuelve a mirar si se puede, con tareas esperando a que
/// acabe otra vuelta (la del movil que llamo, la de la ventana).
const REINTENTO: Duration = Duration::from_millis(250);

/// Lo que se espera sin cambios en los chats antes de mandarlos: escribir un
/// mensaje o dibujar un trazo son muchos cambios seguidos.
pub const QUIETO: i64 = 30_000;
/// Cada cuanto se sincroniza aunque aqui no cambie nada.
pub const PERIODO: i64 = 10 * 60_000;
/// A los cuantos fallos seguidos se avisa.
pub const FALLOS_PARA_AVISAR: u32 = 3;
/// Cada cuanto se mira si hay que hacer algo mientras algo espera su turno
/// (otra vuelta en marcha, una grabacion).
const LATIDO: Duration = Duration::from_secs(5);
/// **Sin nada pendiente**, lo mas que duerme el hilo: lo despiertan la
/// sonda, los avisos de tareas, el final de cada vuelta y el aviso de
/// Windows de que algo cambio bajo `proyectos\` (8-nov-2026; antes miraba
/// cada cinco segundos y recorria la carpeta entera cada quince).
const REPOSO: Duration = Duration::from_secs(5 * 60);
/// Lo minimo entre dos recorridos de la carpeta de los chats (ms), aunque
/// lleguen avisos seguidos.
const CADA_FIRMA: i64 = 15_000;
/// Y lo maximo sin recorrerla, con alguien con quien sincronizar, por si el
/// aviso de Windows no llega (una unidad de red, un USB) (ms).
const RESPALDO_FIRMA: i64 = 5 * 60_000;

// Un fallo se reintenta a los cinco segundos, el doble, el doble… hasta
// cinco minutos, la mitad del [`PERIODO`]. Los numeros y las cuentas son los
// de `pindesk_sincro::reintentos` (puerto de `Reintentos` de Android), para
// que no puedan salir distintos en dos sitios.
#[cfg(test)]
use pindesk_sincro::reintentos::{
    BASE as REINTENTO_BASE, OCUPADO_AZAR, OCUPADO_MIN, TOPE as REINTENTO_TOPE,
};
pub use pindesk_sincro::reintentos::{espera_si_ocupado, espera_tras_fallo};

/// Lo que se deja asentar la red tras un cambio antes de sondear: la
/// direccion nueva llega antes que la ruta.
const ASENTAR_RED: Duration = Duration::from_millis(1_500);

/// Un numero al azar en `[0, 1)`, del sistema.
fn azar() -> f64 {
    pindesk_sincro::reintentos::azar_del_sistema()
}

/// Si un fallo de la vuelta es solo que el otro estaba ocupado: todos sus
/// parrafos son el «esta sincronizando con otro aparato» del protocolo
/// (`explicar` lo dice con el nombre delante).
///
/// **Ceder el paso** a un envio o a una manual (`pindesk_sincro::turno::
/// CEDIDO`, Android 0.236) cuenta igual: no es un fallo y se repite en
/// cuanto acabe aquello.
pub fn fue_ocupado(fallo: &str) -> bool {
    let ocupado = pindesk_sincro::mensajes::OCUPADO.to_lowercase();
    let cedido = pindesk_sincro::turno::CEDIDO.to_lowercase();
    // «Detener» tampoco es un fallo (`SincroManual.DETENIDA`).
    let detenida = pindesk_sincro::turno::DETENIDA.to_lowercase();
    // Y lo mismo en el idioma de la app (`explicar` y «Detener» ya hablan
    // con el catalogo): lo que sigue al nombre en «{ $nombre } esta
    // sincronizando...», si el idioma lo pone delante (y es largo, para que
    // un nombre al final no lo vuelva todo «ocupado»).
    let ocupado_aqui = super::texto("sinc-err-ocupado", &[("nombre", "\u{1}")])
        .split_once('\u{1}')
        .map(|(_, tras)| tras.trim().to_lowercase())
        .filter(|t| t.chars().count() >= 8);
    let detenida_aqui = super::detenida().to_lowercase();
    let mut parrafos = fallo
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .peekable();
    parrafos.peek().is_some()
        && parrafos.all(|p| {
            let p = p.to_lowercase();
            p.ends_with(&ocupado)
                || p.ends_with(&cedido)
                || p.ends_with(&detenida)
                || p.starts_with("detenida.")
                || p == detenida_aqui
                || ocupado_aqui
                    .as_ref()
                    .is_some_and(|o| p.ends_with(o.as_str()))
        })
}

/// Como acabo una vuelta, para saber cuando reintentar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Como {
    Bien,
    /// El otro (o este, con otra vuelta) estaba ocupado: no es un fallo.
    Ocupado,
    Fallo,
}

/// Por que se sincroniza ahora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    Aparecio,
    Cambio,
    Periodo,
    /// Fallo (u ocupado) la anterior y ya toca volver a intentarlo.
    Reintento,
}

/// Lo que toca hacer ahora ([`Reloj::siguiente`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Paso {
    Nada,
    /// La vuelta rapida, con las fichas de los chats cuyas tareas cambiaron.
    Tareas(BTreeSet<String>),
    /// La vuelta entera de siempre.
    Entera(Motivo),
    /// Habia tareas esperando y no contesta nadie: se olvidan, que la vuelta
    /// entera de cuando aparezca alguno ya las lleva.
    Olvidar,
}

/// Lo que le llega al hilo de la automatica.
enum Entrada {
    Presencia(Novedad),
    /// Cambiaron las tareas del chat de esta ficha (`almacen::Ficha::id`).
    Tareas(String),
    /// Acabo una vuelta lanzada por la automatica (`rapida`: la de tareas).
    Fin {
        fin: Option<Fase>,
        rapida: bool,
    },
    /// Si una persona de un chat compartido contesto en su ultima direccion.
    RespondePersona(String, bool),
    /// Se acabo de mirar quien de ellas contesta (el sondeo va en otro hilo).
    SondeoAcabado,
    /// Acabo la vuelta con las personas: si fue bien, lo que trajo (para
    /// avisar) y el fallo, si lo hubo.
    FinPersonas {
        bien: bool,
        trajo: Vec<String>,
        fallo: Option<String>,
        /// Alguna estaba ocupada (y ninguna fallo de verdad).
        ocupado: bool,
    },
    /// Windows cambio una direccion de red: puede que haya vuelto.
    Red,
    /// Acabo el ultimo envio o la ultima manual (`pindesk_sincro::turno`):
    /// lo que cedio el paso sigue ya.
    Libre,
    /// El equipo volvio de la suspension (o el reloj salto como si
    /// hubiera dormido): los que contestaban antes ya no se dan por vistos.
    Desperto,
    /// Se guardo una grabacion en el chat de esta ficha: sale primero.
    Grabada(String),
    /// Acabo la vuelta con los chats de las grabaciones recien guardadas.
    FinGrabadas {
        fin: Option<Fase>,
        chats: BTreeSet<String>,
    },
    /// Cambio algo bajo `proyectos\` (el aviso de Windows, o de este mismo
    /// proceso: [`algo_cambio`]): toca recorrer la carpeta.
    Disco,
    /// Se desbloqueo la sesion: lo que se estiro mientras tanto, ya.
    Volvio,
}

/// **Cada cuanto se mira si las personas de los chats compartidos estan en
/// la red** (Android 13-oct-2026, `SincronizacionAutomatica.conPersonas`).
/// Las del grupo las sondea la presencia; a estas, la automatica, y sin
/// prisa: un minuto, lo que tarda la sonda de la presencia sin nadie
/// mirando. Solo si hay alguna persona con direccion conocida.
pub const SONDEO_PERSONAS: i64 = 60_000;
/// Y con la sesion bloqueada (`pindesk_sistema::presencia`), como la sonda
/// del grupo: diez minutos, y al desbloquear se mira ya.
pub const SONDEO_PERSONAS_EN_REPOSO: i64 = 10 * 60_000;

/// **Lo que se estira mientras nadie mira** (la sesion bloqueada): el
/// sondeo de las personas y el recorrido de respaldo de la carpeta (lo que
/// avise Windows se recorre igual).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Ritmo {
    sondeo_personas: i64,
    respaldo_firma: Option<i64>,
}

impl Ritmo {
    fn de(reposo: bool) -> Ritmo {
        if reposo {
            Ritmo {
                sondeo_personas: SONDEO_PERSONAS_EN_REPOSO,
                respaldo_firma: None,
            }
        } else {
            Ritmo {
                sondeo_personas: SONDEO_PERSONAS,
                respaldo_firma: Some(RESPALDO_FIRMA),
            }
        }
    }

    fn ahora() -> Ritmo {
        Ritmo::de(pindesk_sistema::presencia::fondo_en_reposo())
    }

    /// Si toca recorrer la carpeta, `desde` ms despues del ultimo recorrido.
    fn toca_firma(&self, sucio: bool, desde: i64) -> bool {
        (sucio && desde >= CADA_FIRMA) || self.respaldo_firma.is_some_and(|r| desde >= r)
    }
}

/// **Con quien de los chats compartidos se sincroniza solo**: las personas
/// que estan dentro de un chat donde tambien estoy yo dentro, sin mis propios
/// aparatos (con esos ya va la vuelta del grupo). Una vez cada una.
pub fn personas_a_llamar(
    lista: &[pindesk_sincro::compartidos::ChatCompartido],
    yo: &str,
    mios: &BTreeSet<String>,
) -> Vec<(String, String)> {
    let mut salida: Vec<(String, String)> = Vec::new();
    for c in lista
        .iter()
        .filter(|c| pindesk_sincro::compartidos::dentro(c, yo))
    {
        for p in c.personas.iter().filter(|p| p.dentro()) {
            if p.id != yo && !mios.contains(&p.id) && !salida.iter().any(|(i, _)| *i == p.id) {
                salida.push((p.id.clone(), p.nombre.clone()));
            }
        }
    }
    salida
}

/// Las personas a llamar con su ultima direccion conocida (`id`, nombre,
/// host y puerto). Sin direccion no se busca por la red: como el movil, se
/// espera a que llame ella o a que se sincronice a mano.
fn personas_con_direccion(raiz: &Path) -> Vec<(String, String, String, u16)> {
    let Ok(id) = super::leer_identidad(raiz) else {
        return Vec::new();
    };
    let lista = pindesk_sincro::compartidos::CompartidosEnDisco::nuevo(raiz).leer();
    if lista.is_empty() {
        return Vec::new();
    }
    let mut mios: BTreeSet<String> = id.miembros.iter().map(|m| m.id.clone()).collect();
    mios.insert(id.yo.id.clone());
    let dirs = super::leer_direcciones(raiz);
    personas_a_llamar(&lista, &id.yo.id, &mios)
        .into_iter()
        .filter_map(|(pid, nombre)| {
            let (_, h, p) = dirs.iter().find(|(i, _, _)| *i == pid)?;
            Some((pid, nombre, h.clone(), *p))
        })
        .collect()
}

/// Lo hecho con una persona, en una linea (`resumen` del movil).
fn resumen(h: &pindesk_sincro::protocolo::Hecho) -> String {
    let mut v = Vec::new();
    let n = |clave: &str, n: usize| super::texto(clave, &[("n", &n.to_string())]);
    if h.traidos > 0 {
        v.push(n("sinc-auto-traidos", h.traidos));
    }
    if h.fusionados > 0 {
        v.push(n("sinc-auto-juntados", h.fusionados));
    }
    if h.borrados > 0 {
        v.push(n("sinc-auto-borrados", h.borrados));
    }
    v.join(" · ")
}

/// Por donde se avisa al hilo; sin automatica (apagada), no hay.
static AVISOS: OnceLock<mpsc::Sender<Entrada>> = OnceLock::new();

/// **Cambiaron las tareas del chat `ficha`** (`almacen::Ficha::id`, la
/// carpeta de `proyectos/`): que salgan ya hacia los aparatos que contestan.
/// Lo llama quien acaba de escribirlas, despues de escribir. Con la
/// automatica apagada no hace nada.
pub(crate) fn avisar_tareas(ficha: &str) {
    if let Some(tx) = AVISOS.get() {
        let _ = tx.send(Entrada::Tareas(ficha.to_string()));
    }
}

/// **Se guardo una grabacion** en el chat de `ficha` (lo dice la camara
/// del movil al guardarse la clase): en cuanto nadie del grupo grabe, ese
/// chat sale antes que nada —la voz, el video, la nota y sus fotos—, y la
/// vuelta entera detras (modo prioritario, `baliza`).
pub(crate) fn grabacion_guardada(ficha: &str) {
    if let Some(tx) = AVISOS.get() {
        let _ = tx.send(Entrada::Grabada(ficha.to_string()));
    }
}

/// **Algo cambio en los chats** desde este proceso (lo llama
/// `tareas::refrescar`, que es a quien avisa cada `DiscoPc::con_avisos`):
/// la huella se recorre en cuanto toque, sin esperar al aviso de Windows
/// (que en una unidad de red puede no llegar).
pub(crate) fn algo_cambio() {
    if let Some(tx) = AVISOS.get() {
        let _ = tx.send(Entrada::Disco);
    }
}

/// Como [`avisar_tareas`], con la carpeta del chat (`proyectos/<ficha>`).
pub(crate) fn avisar_tareas_en(carpeta: &Path) {
    if let Some(ficha) = carpeta.file_name().and_then(|n| n.to_str()) {
        avisar_tareas(ficha);
    }
}

/// **La huella de los chats**: cuantos ficheros, cuanto pesan y la suma de
/// cuando se tocaron. Cambia con cualquier cosa que se escriba.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Firma {
    pub ficheros: u64,
    pub bytes: u64,
    pub tocados: u128,
}

pub fn firma_de(carpeta: &Path) -> Firma {
    let mut f = Firma::default();
    let mut pendientes = vec![carpeta.to_path_buf()];
    while let Some(d) = pendientes.pop() {
        let Ok(leer) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in leer.flatten() {
            let Ok(meta) = e.metadata() else { continue };
            // **«Enviados» no cuenta** (`noEsCambioNuestro` de Android): lo
            // que entra ahi no es un cambio que haya que sincronizar.
            if meta.is_dir() && d == carpeta && e.file_name() == pindesk_sincro::turno::ENVIADOS {
                continue;
            }
            if meta.is_dir() {
                pendientes.push(e.path());
            } else {
                f.ficheros += 1;
                f.bytes += meta.len();
                f.tocados += meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_millis());
            }
        }
    }
    f
}

/// Lo que recuerda la automatica entre latido y latido.
#[derive(Debug, Default)]
pub struct Reloj {
    /// Quien contesto la ultima vez.
    pub responden: BTreeMap<String, bool>,
    /// Los que pasaron a contestar desde la ultima vuelta.
    pub aparecidos: BTreeSet<String>,
    /// La huella tras la ultima vuelta (o al empezar).
    pub base: Option<Firma>,
    /// La ultima huella vista y desde cuando esta asi.
    pub vista: Option<(Firma, i64)>,
    /// Cuando empezo la ultima vuelta automatica.
    pub ultima: Option<i64>,
    pub fallos_seguidos: u32,
    /// Las fichas con tareas cambiadas que aun no han salido.
    pub tareas: BTreeSet<String>,
    /// Cuando llego el primer aviso de tareas sin mandar, y el ultimo.
    pub tareas_desde: i64,
    pub tareas_ultimo: i64,
    /// Cuando volver a intentarlo tras un fallo o un «ocupado», sin esperar
    /// al [`PERIODO`].
    pub reintento: Option<i64>,
}

impl Reloj {
    /// Lo que dijo la sonda de un aparato.
    pub fn responde(&mut self, id: &str, si: bool) {
        let antes = self.responden.insert(id.to_string(), si).unwrap_or(false);
        if si && !antes {
            self.aparecidos.insert(id.to_string());
        }
        if !si {
            self.aparecidos.remove(id);
        }
    }

    /// Una huella nueva de los chats, vista `ahora`.
    pub fn ver(&mut self, firma: Firma, ahora: i64) {
        if self.base.is_none() {
            self.base = Some(firma);
        }
        if self.vista.is_none_or(|(f, _)| f != firma) {
            self.vista = Some((firma, ahora));
        }
    }

    /// Con quien se puede sincronizar ahora.
    pub fn con_quien(&self) -> Vec<String> {
        self.responden
            .iter()
            .filter(|(_, si)| **si)
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// **Pura**: si toca sincronizar `ahora`, y por que.
    pub fn toca(&self, ahora: i64) -> Option<Motivo> {
        if self.con_quien().is_empty() {
            return None;
        }
        if !self.aparecidos.is_empty() {
            return Some(Motivo::Aparecio);
        }
        if self.reintento.is_some_and(|t| ahora >= t) {
            return Some(Motivo::Reintento);
        }
        if let (Some(base), Some((vista, desde))) = (self.base, self.vista)
            && vista != base
            && ahora - desde >= QUIETO
        {
            return Some(Motivo::Cambio);
        }
        if self.ultima.is_none_or(|u| ahora - u >= PERIODO) {
            return Some(Motivo::Periodo);
        }
        None
    }

    /// Cambiaron las tareas del chat de `ficha`, `ahora`.
    pub fn avisan_tareas(&mut self, ficha: &str, ahora: i64) {
        if self.tareas.is_empty() {
            self.tareas_desde = ahora;
        }
        self.tareas.insert(ficha.to_string());
        self.tareas_ultimo = ahora;
    }

    /// Cuanto falta para mandar las tareas que esperan (0: ya), o `None` si
    /// no espera ninguna.
    pub fn espera_tareas(&self, ahora: i64) -> Option<i64> {
        if self.tareas.is_empty() {
            return None;
        }
        let calma = self.tareas_ultimo + CALMA_TAREAS;
        let tope = self.tareas_desde + TOPE_TAREAS;
        Some((calma.min(tope) - ahora).max(0))
    }

    /// **Pura**: lo que toca `ahora`. Con `ocupado` (una vuelta en marcha,
    /// nuestra o del movil que llamo) nada: lo que espera se queda y sale
    /// detras. Las tareas van antes que la vuelta entera, que tarda mas.
    pub fn siguiente(&self, ahora: i64, ocupado: bool) -> Paso {
        if ocupado {
            return Paso::Nada;
        }
        if self.espera_tareas(ahora) == Some(0) {
            return if self.con_quien().is_empty() {
                Paso::Olvidar
            } else {
                Paso::Tareas(self.tareas.clone())
            };
        }
        match self.toca(ahora) {
            Some(m) => Paso::Entera(m),
            None => Paso::Nada,
        }
    }

    /// Salieron (o se olvidan) las tareas que esperaban.
    pub fn tomar_tareas(&mut self) -> BTreeSet<String> {
        std::mem::take(&mut self.tareas)
    }

    /// Empezo una vuelta entera: lo que esperaba de tareas va dentro (se
    /// aviso despues de escribirlo, y la vuelta lee el disco de ahora).
    pub fn empezo(&mut self, ahora: i64) {
        self.tareas.clear();
        self.ultima = Some(ahora);
        self.aparecidos.clear();
        self.reintento = None;
    }

    /// Acabo una vuelta, con la huella de despues (lo que escribio la propia
    /// vuelta no cuenta como cambio). Con un fallo o un «ocupado» apunta
    /// cuando reintentar (`azar` en `[0, 1)`). Devuelve si hay que avisar del
    /// fallo.
    pub fn acabo(&mut self, como: Como, firma: Firma, ahora: i64, azar: f64) -> bool {
        self.base = Some(firma);
        self.vista = Some((firma, ahora));
        match como {
            Como::Bien => {
                self.fallos_seguidos = 0;
                self.reintento = None;
                false
            }
            Como::Ocupado => {
                self.reintento = Some(ahora + espera_si_ocupado(azar));
                false
            }
            Como::Fallo => {
                self.fallos_seguidos += 1;
                self.reintento = Some(ahora + espera_tras_fallo(self.fallos_seguidos, azar));
                self.fallos_seguidos == FALLOS_PARA_AVISAR
            }
        }
    }

    /// No se pudo ni empezar: aqui ya habia otra vuelta (la de Flow). Como
    /// un «ocupado», sin tocar la huella.
    pub fn no_empezo(&mut self, ahora: i64, azar: f64) {
        self.reintento = Some(ahora + espera_si_ocupado(azar));
    }

    /// **Volvio la red**: lo que esperaba para reintentar se intenta ya (lo
    /// mas probable es que fallara por eso). Sin reintento pendiente no hace
    /// nada: quien aparezca lo dira la sonda.
    pub fn volvio_la_red(&mut self, ahora: i64) {
        if let Some(t) = self.reintento.as_mut() {
            *t = (*t).min(ahora);
        }
    }

    /// **Volvio de dormir** (3-nov-2026): lo que se sabia de quien contesta
    /// es de antes de cerrar la tapa. Se olvida, para que el primero que
    /// conteste a la sonda cuente como recien aparecido y se sincronice ya
    /// (si no, seguia «visto» y esperaba al [`PERIODO`]); y lo que esperaba
    /// para reintentar se intenta ya, como al volver la red.
    pub fn desperto(&mut self, ahora: i64) {
        self.responden.clear();
        self.aparecidos.clear();
        self.volvio_la_red(ahora);
    }

    /// **Acabo una grabacion** (aqui o en otro del grupo): lo que se aplazo
    /// mientras tanto sale ya, sin esperar al [`PERIODO`].
    pub fn acabo_de_grabar(&mut self, ahora: i64) {
        self.reintento = Some(self.reintento.map_or(ahora, |t| t.min(ahora)));
    }

    /// Cuanto falta para reintentar (0: ya), o `None` si no hay que.
    pub fn espera_reintento(&self, ahora: i64) -> Option<i64> {
        self.reintento.map(|t| (t - ahora).max(0))
    }

    /// **Cuanto falta para que [`Reloj::toca`] diga que si** solo con pasar
    /// el tiempo (el [`QUIETO`] tras un cambio, el [`PERIODO`]): 0 si ya
    /// toca, `None` si sin nadie con quien no tocara nunca.
    pub fn espera_toca(&self, ahora: i64) -> Option<i64> {
        if self.con_quien().is_empty() {
            return None;
        }
        if self.toca(ahora).is_some() {
            return Some(0);
        }
        let periodo = self.ultima.map_or(0, |u| u + PERIODO - ahora);
        let cambio = match (self.base, self.vista) {
            (Some(base), Some((vista, desde))) if vista != base => Some(desde + QUIETO - ahora),
            _ => None,
        };
        Some(cambio.map_or(periodo, |c| c.min(periodo)).max(0))
    }
}

/// Arranca la automatica, si toca. Una vez, al abrir la aplicacion, despues
/// de la presencia (sin su sonda no se sabe quien contesta).
pub(crate) fn instalar(raiz: PathBuf, encendida: bool) {
    if !encendida || !presencia::encendida() {
        tracing::info!(encendida, "sincronizacion automatica apagada");
        return;
    }
    let (tx, rx) = mpsc::channel();
    if AVISOS.set(tx.clone()).is_err() {
        return;
    }
    // Lo de la presencia entra por el mismo canal que los avisos de tareas y
    // los finales de vuelta: asi el hilo duerme en un solo sitio y despierta
    // con cualquiera de los tres.
    let (tx_presencia, rx_presencia) = mpsc::channel();
    presencia::oir(tx_presencia);
    let puente = std::thread::Builder::new()
        .name("sincro-automatica-oye".into())
        .spawn(move || {
            // En los nucleos eficientes (EcoQoS): no tiene prisa.
            pindesk_sistema::hilo_de_fondo();
            while let Ok(n) = rx_presencia.recv() {
                if tx.send(Entrada::Presencia(n)).is_err() {
                    return;
                }
            }
        });
    if let Err(e) = puente {
        tracing::warn!(?e, "no se pudo lanzar la sincronizacion automatica");
        return;
    }
    // **Al volver la red**, sondear ya (y no al siguiente latido de la sonda,
    // que sin nadie mirando es un minuto). El aviso llega en el hilo que
    // vigila la red: ahi se espera a que se asiente.
    if let Some(tx) = AVISOS.get().cloned() {
        let vigila = pindesk_shell::red::al_cambiar(move || {
            std::thread::sleep(ASENTAR_RED);
            let _ = tx.send(Entrada::Red);
        });
        if !vigila {
            tracing::info!("sin aviso de cambios de red: se sondea a su ritmo");
        }
    }
    // **Al volver de la suspension**: sondear y sincronizar ya, aunque la
    // Wi-Fi vuelva con la misma direccion (entonces no hay aviso de red).
    if let Some(tx) = AVISOS.get().cloned() {
        let tx = std::sync::Mutex::new(tx);
        let vigila = pindesk_shell::red::al_despertar(move || {
            if let Ok(tx) = tx.lock() {
                let _ = tx.send(Entrada::Desperto);
            }
        });
        if !vigila {
            tracing::info!("sin aviso al despertar: se nota por el reloj");
        }
    }
    // **Al acabar un envio o una manual** (Android 0.236): lo que cedio el
    // paso, o no pudo empezar, sale ya y no al siguiente reintento.
    if let Some(tx) = AVISOS.get().cloned() {
        let tx = std::sync::Mutex::new(tx);
        pindesk_sincro::turno::al_quedar_libre(move || {
            if let Ok(tx) = tx.lock() {
                let _ = tx.send(Entrada::Libre);
            }
        });
    }
    // **Al desbloquear**: el sondeo de las personas y el recorrido de la
    // carpeta, que se estiraron mientras nadie miraba, ya.
    if let Some(tx) = AVISOS.get().cloned() {
        pindesk_sistema::presencia::al_volver(move || {
            let _ = tx.send(Entrada::Volvio);
        });
    }
    let lanzado = std::thread::Builder::new()
        .name("sincro-automatica".into())
        .spawn(move || {
            // En los nucleos eficientes (EcoQoS): no tiene prisa.
            pindesk_sistema::hilo_de_fondo();
            bucle(&raiz, rx)
        });
    match lanzado {
        Ok(_) => tracing::info!("sincronizacion automatica encendida"),
        Err(e) => tracing::warn!(?e, "no se pudo lanzar la sincronizacion automatica"),
    }
}

/// **Si el equipo durmio** entre dos miradas: el hilo pidio esperar como
/// mucho `espera_ms` y el reloj de pared avanzo mucho mas (un minuto de
/// margen por el trabajo de cada vuelta). Respaldo de
/// `pindesk_shell::red::al_despertar`, por si Windows no avisa; un cambio de
/// hora a mano tambien cuenta, y no pasa nada: solo se sondea antes.
pub fn se_durmio(pared_antes: i64, pared_ahora: i64, espera_ms: i64) -> bool {
    pared_ahora - pared_antes > espera_ms + 60_000
}

/// Cuanto dormir hasta la siguiente mirada: lo justo para mandar las tareas
/// a tiempo y para reintentar (con el grupo o con las personas) a su hora.
#[cfg(test)]
fn cuanto_dormir(
    reloj: &Reloj,
    personas: &Reloj,
    ahora: i64,
    corriendo: bool,
    grabadas: bool,
) -> Duration {
    dormir(reloj, personas, ahora, corriendo, grabadas, LATIDO, &[])
}

/// Lo de [`cuanto_dormir`] con un `tope` ([`LATIDO`] si algo espera su
/// turno, [`REPOSO`] si no) y otras horas a las que mirar (`otras`, en ms
/// desde `ahora`): el siguiente recorrido de la carpeta, el sondeo de las
/// personas. Tambien lo que [`Reloj::espera_toca`] dice que tocara solo.
fn dormir(
    reloj: &Reloj,
    personas: &Reloj,
    ahora: i64,
    corriendo: bool,
    grabadas: bool,
    tope: Duration,
    otras: &[Option<i64>],
) -> Duration {
    if corriendo {
        // El final de la vuelta despierta por el canal.
        return LATIDO;
    }
    if grabadas {
        // Una grabacion esperando a salir: en cuanto se pueda.
        return REINTENTO;
    }
    let horas = [
        reloj.espera_tareas(ahora),
        reloj.espera_reintento(ahora),
        personas.espera_reintento(ahora),
    ];
    let solas = [reloj.espera_toca(ahora), personas.espera_toca(ahora)];
    let mut d = horas
        .into_iter()
        .flatten()
        .map(|ms| match ms {
            // Toca ya y no se pudo (otra vuelta en marcha): se reintenta pronto.
            0 => REINTENTO,
            ms => Duration::from_millis(ms as u64),
        })
        .fold(tope, Duration::min);
    // Lo que tocara solo y lo demas: a su hora (si ya toca y no salio, es
    // que espera su turno: al latido).
    for ms in solas.into_iter().chain(otras.iter().copied()).flatten() {
        d = d.min(if ms <= 0 {
            LATIDO
        } else {
            Duration::from_millis(ms as u64)
        });
    }
    d
}

fn bucle(raiz: &Path, rx: mpsc::Receiver<Entrada>) {
    // La carpeta con todos los chats: lo que viaja.
    let carpeta = pindesk_proyecto::almacen::carpeta(raiz, "x")
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| raiz.to_path_buf());
    let mut reloj = Reloj::default();
    let mut corriendo = false;
    let mut firmado: Option<i64> = None;
    // Si cambio algo desde el ultimo recorrido (al empezar, si).
    let mut sucio = true;
    // **El aviso de Windows** de que algo cambio bajo `proyectos\` (una
    // vigia para todo el proceso, la misma que la de la nube).
    let _oido = AVISOS.get().cloned().map(|tx| {
        pindesk_shell::vigia_carpeta::oir(&carpeta, move || {
            let _ = tx.send(Entrada::Disco);
        })
    });
    // Si hay chats compartidos con personas (por la version de la lista):
    // sin ninguno no se mira a quien sondear.
    let mut compartidos: Option<(u64, bool, i64)> = None;
    // **Las personas de los chats compartidos llevan su propio reloj**:
    // aparecer, un cambio aqui o el periodo, por cada una (como el movil).
    let mut personas = Reloj::default();
    let mut sondeado: Option<i64> = None;
    let mut sondeando = false;
    // **El modo prioritario** (`baliza`): los chats de las grabaciones recien
    // guardadas, y si se estaba grabando en la ultima mirada.
    let mut grabadas: BTreeSet<String> = BTreeSet::new();
    let mut estaba_grabando = false;
    loop {
        let ahora = super::ahora_ms();
        let alguien = !reloj.con_quien().is_empty() || !personas.con_quien().is_empty();
        let v = pindesk_sincro::compartidos::version();
        if compartidos.is_none_or(|(x, _, cuando)| x != v || ahora - cuando >= PERIODO) {
            let hay = !pindesk_sincro::compartidos::CompartidosEnDisco::nuevo(raiz)
                .leer()
                .is_empty();
            compartidos = Some((v, hay, ahora));
        }
        let hay_personas = compartidos.is_some_and(|(_, h, _)| h);
        // Algo que ya toca y espera su turno (otra vuelta, una grabacion):
        // se mira al latido; si no, se duerme hasta lo siguiente.
        let atento = super::baliza::grabando_alguien()
            || super::hay_vueltas()
            || reloj.toca(ahora).is_some()
            || personas.toca(ahora).is_some();
        // Con la sesion bloqueada, sin recorrido de respaldo y con el
        // sondeo de las personas a diez minutos (`Ritmo`).
        let ritmo = Ritmo::ahora();
        let firma_en = alguien
            .then(|| {
                let f = firmado.unwrap_or(i64::MIN / 2);
                if sucio {
                    Some(f + CADA_FIRMA - ahora)
                } else {
                    ritmo.respaldo_firma.map(|r| f + r - ahora)
                }
            })
            .flatten();
        let sondeo_en = (hay_personas && !sondeando)
            .then(|| sondeado.map_or(0, |s| s + ritmo.sondeo_personas - ahora));
        let espera = dormir(
            &reloj,
            &personas,
            ahora,
            corriendo,
            !grabadas.is_empty(),
            if atento { LATIDO } else { REPOSO },
            &[firma_en.map(|ms| ms.max(1)), sondeo_en.map(|ms| ms.max(1))],
        );
        let pared_antes = super::ahora_ms();
        let primera = match rx.recv_timeout(espera) {
            Ok(e) => Some(e),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        // Si el equipo durmio mientras se esperaba, como si Windows lo dijera.
        let durmio = se_durmio(pared_antes, super::ahora_ms(), espera.as_millis() as i64)
            .then_some(Entrada::Desperto);
        // Y las demas que hayan llegado juntas.
        for e in primera
            .into_iter()
            .chain(durmio)
            .chain(std::iter::from_fn(|| rx.try_recv().ok()))
        {
            let ahora = super::ahora_ms();
            match e {
                Entrada::Presencia(Novedad::Responde(id, si)) => reloj.responde(&id, si),
                Entrada::Presencia(_) => {}
                Entrada::Tareas(ficha) => {
                    sucio = true;
                    reloj.avisan_tareas(&ficha, ahora);
                }
                Entrada::Disco => sucio = true,
                Entrada::Volvio => {
                    // Lo que no se recorrio por el respaldo se recorre ya, y
                    // las personas se sondean ya.
                    sucio = true;
                    firmado = None;
                    sondeado = None;
                }
                Entrada::RespondePersona(id, si) => personas.responde(&id, si),
                Entrada::SondeoAcabado => sondeando = false,
                Entrada::Desperto => {
                    tracing::info!("volvio de la suspension: se sondea y se sincroniza ya");
                    presencia::sondear_ya();
                    super::baliza::cambio_la_red();
                    sondeado = None;
                    reloj.desperto(ahora);
                    personas.desperto(ahora);
                }
                Entrada::Libre => {
                    tracing::info!("acabo el envio o la manual: sigue lo automatico");
                    reloj.volvio_la_red(ahora);
                    personas.volvio_la_red(ahora);
                }
                Entrada::Red => {
                    tracing::info!("cambio la red: se sondea ya");
                    presencia::sondear_ya();
                    super::baliza::cambio_la_red();
                    sondeado = None;
                    reloj.volvio_la_red(ahora);
                    personas.volvio_la_red(ahora);
                }
                Entrada::FinPersonas {
                    bien,
                    trajo,
                    fallo,
                    ocupado,
                } => {
                    corriendo = false;
                    let como = if !bien {
                        Como::Fallo
                    } else if ocupado {
                        Como::Ocupado
                    } else {
                        Como::Bien
                    };
                    let avisar = personas.acabo(como, firma_de(&carpeta), ahora, azar());
                    for t in trajo {
                        presencia::difundir(Novedad::Registro(t.clone()));
                        super::al_movil::avisar(t);
                    }
                    if let Some(e) = fallo {
                        presencia::difundir(Novedad::Registro(e.clone()));
                        if avisar {
                            super::al_movil::avisar(e);
                        }
                    }
                }
                Entrada::Grabada(ficha) => {
                    let chat =
                        pindesk_proyecto::vista::chat_de_ficha(raiz, &ficha).unwrap_or(ficha);
                    grabadas.insert(chat);
                }
                Entrada::FinGrabadas { fin, chats } => {
                    corriendo = false;
                    match &fin {
                        Some(Fase::Terminado { titulo, .. }) => {
                            presencia::difundir(Novedad::Registro(super::texto(
                                "sinc-auto-grabacion",
                                &[("titulo", titulo)],
                            )));
                        }
                        // No llego: se queda para la siguiente, que ya sale
                        // con la vuelta entera si hace falta. Perderla seria
                        // perder la reunion.
                        otro => {
                            tracing::info!(?otro, "la grabacion no salio aun: se reintenta");
                            grabadas.extend(chats);
                            reloj.no_empezo(ahora, azar());
                        }
                    }
                }
                Entrada::Fin { fin, rapida } => {
                    corriendo = false;
                    if rapida {
                        acabo_rapida(fin);
                    } else {
                        acabo(&mut reloj, fin, firma_de(&carpeta), ahora);
                    }
                }
            }
        }
        let ahora = super::ahora_ms();
        // **La huella, solo si sirve**: con alguien con quien sincronizar
        // (sin nadie, al aparecer ya sale la vuelta entera), y si algo cambio
        // (como mucho cada [`CADA_FIRMA`]) o por el [`RESPALDO_FIRMA`].
        let alguien = !reloj.con_quien().is_empty() || !personas.con_quien().is_empty();
        let desde = firmado.map_or(i64::MAX, |f| ahora - f);
        let ritmo = Ritmo::ahora();
        if alguien && ritmo.toca_firma(sucio, desde) {
            firmado = Some(ahora);
            sucio = false;
            let f = firma_de(&carpeta);
            reloj.ver(f, ahora);
            personas.ver(f, ahora);
        }
        // Quien de las personas contesta, sin prisa y en otro hilo (una que
        // no esta tarda segundos en no contestar). Sin chats compartidos, ni
        // se mira: ni red ni disco de mas.
        let hay_personas = compartidos.is_some_and(|(_, h, _)| h);
        if hay_personas && !sondeando && sondeado.is_none_or(|s| ahora - s >= ritmo.sondeo_personas)
        {
            sondeado = Some(ahora);
            let quienes = personas_con_direccion(raiz);
            personas
                .responden
                .retain(|id, _| quienes.iter().any(|(q, ..)| q == id));
            if !quienes.is_empty()
                && let Some(tx) = AVISOS.get().cloned()
            {
                sondeando = true;
                let lanzado = std::thread::Builder::new()
                    .name("sincro-personas-sonda".into())
                    .spawn(move || {
                        // En los nucleos eficientes (EcoQoS): no tiene prisa.
                        pindesk_sistema::hilo_de_fondo();
                        for (id, _, host, puerto) in quienes {
                            let si = super::sondear_uno(&host, puerto);
                            let _ = tx.send(Entrada::RespondePersona(id, si));
                        }
                        let _ = tx.send(Entrada::SondeoAcabado);
                    });
                if lanzado.is_err() {
                    sondeando = false;
                }
            }
        }
        // **Que va primero** (`pindesk_sincro::baliza::que_toca`): mientras
        // alguien del grupo graba, nada de esto (la camara va por su lado);
        // al acabar, los chats de la grabacion antes que nada.
        let grabando = super::baliza::grabando_alguien();
        if estaba_grabando && !grabando {
            tracing::info!("acabo la grabacion: sale lo aplazado");
            reloj.acabo_de_grabar(ahora);
            personas.acabo_de_grabar(ahora);
        }
        estaba_grabando = grabando;
        let mut espera = vec![Trabajo::Tareas, Trabajo::VueltaEntera, Trabajo::Personas];
        if !grabadas.is_empty() {
            espera.push(Trabajo::ArchivosDeLaGrabacion);
        }
        let toca = pindesk_sincro::baliza::que_toca(&espera, grabando);
        if toca.is_none() {
            continue;
        }
        if toca == Some(Trabajo::ArchivosDeLaGrabacion) {
            if !corriendo && !super::hay_vueltas() {
                let ids = reloj.con_quien();
                let chats = std::mem::take(&mut grabadas);
                let tx = AVISOS.get().cloned();
                let llevar = chats.clone();
                let lanzada =
                    super::en_fondo::lanzar_tareas(raiz, &ids, chats.clone(), move |fin| {
                        if let Some(tx) = tx {
                            let _ = tx.send(Entrada::FinGrabadas { fin, chats: llevar });
                        }
                    });
                match lanzada {
                    Arranque::Lanzada => {
                        corriendo = true;
                        tracing::info!(?chats, aparatos = ids.len(), "la grabacion, primero");
                    }
                    Arranque::Ocupada => grabadas = chats,
                    // Nadie contesta ahora: sale con la vuelta entera cuando
                    // aparezca, que la lleva igual.
                    Arranque::SinNadie => {}
                }
            }
            continue;
        }
        match reloj.siguiente(ahora, corriendo || super::hay_vueltas()) {
            Paso::Nada => {}
            Paso::Olvidar => {
                reloj.tomar_tareas();
            }
            Paso::Tareas(fichas) => {
                let chats: BTreeSet<String> = fichas
                    .iter()
                    .filter_map(|f| pindesk_proyecto::vista::chat_de_ficha(raiz, f))
                    .collect();
                if chats.is_empty() {
                    reloj.tomar_tareas();
                    continue;
                }
                let ids = reloj.con_quien();
                let tx = AVISOS.get().cloned();
                let lanzada =
                    super::en_fondo::lanzar_tareas(raiz, &ids, chats.clone(), move |fin| {
                        if let Some(tx) = tx {
                            let _ = tx.send(Entrada::Fin { fin, rapida: true });
                        }
                    });
                match lanzada {
                    Arranque::Lanzada => {
                        reloj.tomar_tareas();
                        corriendo = true;
                        tracing::info!(?chats, aparatos = ids.len(), "tareas al instante");
                    }
                    // La de Flow (u otra): se reintenta en cuanto acabe.
                    Arranque::Ocupada => {}
                    Arranque::SinNadie => {
                        reloj.tomar_tareas();
                    }
                }
            }
            Paso::Entera(motivo) => {
                let ids = reloj.con_quien();
                let tx = AVISOS.get().cloned();
                let lanzada = super::en_fondo::lanzar_callada(raiz, &ids, move |fin| {
                    if let Some(tx) = tx {
                        let _ = tx.send(Entrada::Fin { fin, rapida: false });
                    }
                });
                // Si no se pudo (ya habia una de fondo, la de Flow), como un
                // «ocupado»: se vuelve a intentar en unos segundos.
                reloj.empezo(ahora);
                if lanzada {
                    tracing::info!(?motivo, aparatos = ids.len(), "sincronizacion automatica");
                    corriendo = true;
                } else {
                    reloj.no_empezo(ahora, azar());
                }
            }
        }
        // **Con las personas de los chats compartidos** (`conPersonas` del
        // movil): las que contestan en su ultima direccion, por las mismas
        // tres razones que el grupo. Solo esos chats, una vuelta cada una, y
        // nunca a la par que otra vuelta.
        if !corriendo
            && !super::hay_vueltas()
            && super::en_fondo::puede_la_automatica()
            && personas.toca(ahora).is_some()
            && let Some(tx) = AVISOS.get().cloned()
        {
            let ids = personas.con_quien();
            personas.empezo(ahora);
            corriendo = true;
            let raiz = raiz.to_path_buf();
            let lanzado = std::thread::Builder::new()
                .name("sincro-personas".into())
                .spawn(move || {
                    // En los nucleos eficientes (EcoQoS): no tiene prisa.
                    pindesk_sistema::hilo_de_fondo();
                    let fin = con_personas(&raiz, &ids);
                    let _ = tx.send(fin);
                });
            if lanzado.is_err() {
                corriendo = false;
            }
        }
    }
}

/// Una vuelta con cada persona que contesto (`VueltaConPersona`), con la
/// direccion apuntada. Devuelve lo que contar al acabar.
fn con_personas(raiz: &Path, ids: &[String]) -> Entrada {
    // Mientras dura, ni la ventana ni el grupo arrancan otra.
    let mut en_curso = super::EnCurso::nueva();
    let disco = pindesk_proyecto::vista::DiscoPc::nuevo(raiz).con_avisos(|c| {
        if c == pindesk_sincro::disco::Cambio::Identidad {
            presencia::difundir(Novedad::Identidad);
        } else {
            crate::ventana_chat::refrescar();
            crate::tareas::refrescar();
            // Y los lectores de PDF y Office abiertos: las capas y los
            // comentarios que acaban de llegar se ven sin esperar.
            crate::lector_pdf::despertar_todos();
        }
    });
    let quienes = personas_con_direccion(raiz);
    let mi_puerto = presencia::puerto().map_or(0, u32::from);
    let (mut trajo, mut fallo, mut bien, mut ocupado) = (Vec::new(), None, true, false);
    for (id, nombre, host, puerto) in quienes.into_iter().filter(|(i, ..)| ids.contains(i)) {
        let Some(n) = super::nonce() else { continue };
        let r = super::conectar(&host, puerto)
            .map_err(|e| e.to_string())
            .and_then(|flujo| {
                pindesk_sincro::invitacion::vuelta_con_persona(
                    flujo,
                    &disco,
                    Some(&id),
                    None,
                    &super::ahora_ms,
                    mi_puerto,
                    n,
                    &mut |_| {},
                )
                .map_err(|e| e.to_string())
            });
        match r {
            Ok(r) => {
                if r.puerto > 0 {
                    super::apuntar_direccion(raiz, &id, &host, r.puerto as u16);
                }
                super::por_su_hora::medido(raiz, &r.quien.id, r.desfase);
                if r.trajo_algo() {
                    trajo.push(super::texto(
                        "sinc-auto-chat-compartido",
                        &[("nombre", &r.quien.nombre), ("resumen", &resumen(&r.hecho))],
                    ));
                }
            }
            // Ocupado (otra vuelta en marcha alli) no es un fallo: se
            // reintenta en unos segundos.
            Err(e) if e == pindesk_sincro::mensajes::OCUPADO => ocupado = true,
            Err(e) => {
                bien = false;
                fallo = Some(super::texto(
                    "sinc-auto-no-se-pudo-con",
                    &[("nombre", &nombre), ("error", &e)],
                ));
            }
        }
    }
    // Las fotos de los colaboradores, a su grabacion por su hora.
    super::por_su_hora::repasar(raiz);
    en_curso.acabo(bien);
    Entrada::FinPersonas {
        bien,
        trajo,
        fallo,
        ocupado,
    }
}

/// Lo que se hace al acabar una vuelta de tareas: solo apuntarlo. Ni globo
/// si sale bien (quien tacha ya lo ve) ni si falla: la vuelta entera de
/// detras ([`QUIETO`]) lo vuelve a intentar, y esa si avisa si falla seguido.
/// Tampoco se toca la huella: lo demas que cambiara en los chats sigue
/// pendiente para esa vuelta.
fn acabo_rapida(fin: Option<Fase>) {
    match &fin {
        Some(Fase::Terminado { titulo, .. }) => {
            presencia::difundir(Novedad::Registro(super::texto(
                "sinc-auto-tareas",
                &[("titulo", titulo)],
            )));
        }
        Some(Fase::Fallo(e)) => {
            tracing::info!(%e, "las tareas al instante no salieron");
            presencia::difundir(Novedad::Registro(super::texto(
                "sinc-auto-tareas-fallo",
                &[("error", e)],
            )));
        }
        _ => {}
    }
}

/// Lo que se hace al acabar una vuelta automatica.
fn acabo(reloj: &mut Reloj, fin: Option<Fase>, firma: Firma, ahora: i64) {
    let como = match &fin {
        Some(Fase::Terminado { .. }) => Como::Bien,
        Some(Fase::Fallo(e)) if fue_ocupado(e) => Como::Ocupado,
        _ => Como::Fallo,
    };
    let avisar_fallo = reloj.acabo(como, firma, ahora, azar());
    match &fin {
        Some(f @ Fase::Terminado { titulo, trajo, .. }) => {
            presencia::difundir(Novedad::Registro(super::texto(
                "sinc-auto-hecha",
                &[("titulo", titulo)],
            )));
            let textos = pindesk_store::Catalogo::nuevo(crate::salida::idioma_actual());
            if *trajo && let Some(t) = super::en_fondo::contar(f, &textos) {
                super::al_movil::avisar(t);
            }
        }
        Some(Fase::Fallo(e)) => {
            tracing::info!(%e, fallos = reloj.fallos_seguidos, "la sincronizacion automatica fallo");
            presencia::difundir(Novedad::Registro(super::texto(
                "sinc-auto-fallo",
                &[("error", e)],
            )));
            if avisar_fallo {
                super::al_movil::avisar(super::texto("sinc-auto-falla-seguido", &[("error", e)]));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn firma(n: u64) -> Firma {
        Firma {
            ficheros: n,
            bytes: n,
            tocados: n as u128,
        }
    }

    #[test]
    fn bloqueada_no_hay_recorrido_de_respaldo_pero_si_el_avisado() {
        let activo = Ritmo::de(false);
        let reposo = Ritmo::de(true);
        assert!(activo.toca_firma(false, RESPALDO_FIRMA));
        assert!(
            !reposo.toca_firma(false, RESPALDO_FIRMA * 10),
            "caso negativo: bloqueada, el respaldo no recorre"
        );
        // Lo que aviso Windows (sucio) se recorre igual.
        assert!(reposo.toca_firma(true, CADA_FIRMA));
        assert!(!reposo.toca_firma(true, CADA_FIRMA - 1));
        assert_eq!(activo.sondeo_personas, SONDEO_PERSONAS);
        assert_eq!(reposo.sondeo_personas, SONDEO_PERSONAS_EN_REPOSO);
    }

    #[test]
    fn sin_nadie_que_conteste_no_se_sincroniza_nunca() {
        let mut r = Reloj::default();
        r.ver(firma(1), 0);
        r.ver(firma(2), 0);
        assert_eq!(r.toca(PERIODO * 5), None);
        r.responde("tel", false);
        assert_eq!(r.toca(PERIODO * 5), None, "caso negativo: contesto que no");
    }

    #[test]
    fn al_aparecer_un_aparato_se_sincroniza_enseguida_y_solo_una_vez() {
        let mut r = Reloj::default();
        r.ver(firma(1), 0);
        r.empezo(0);
        r.responde("tel", true);
        assert_eq!(r.toca(1_000), Some(Motivo::Aparecio));
        r.empezo(1_000);
        r.acabo(Como::Bien, firma(1), 2_000, 0.5);
        // Sigue contestando: no vuelve a «aparecer».
        r.responde("tel", true);
        assert_eq!(r.toca(3_000), None);
        // Se va y vuelve: otra vez.
        r.responde("tel", false);
        r.responde("tel", true);
        assert_eq!(r.toca(4_000), Some(Motivo::Aparecio));
    }

    #[test]
    fn un_cambio_aqui_espera_treinta_segundos_quieto() {
        let mut r = Reloj::default();
        r.responde("tel", true);
        r.ver(firma(1), 0);
        r.empezo(0);
        r.acabo(Como::Bien, firma(1), 0, 0.5);
        r.ver(firma(2), 1_000);
        assert_eq!(r.toca(1_000 + QUIETO - 1), None, "aun escribiendo");
        // Sigue cambiando: el reloj vuelve a empezar.
        r.ver(firma(3), 20_000);
        assert_eq!(r.toca(1_000 + QUIETO + 1), None);
        assert_eq!(r.toca(20_000 + QUIETO), Some(Motivo::Cambio));
        // Lo que escribe la propia vuelta no es un cambio.
        r.empezo(50_000);
        r.acabo(Como::Bien, firma(9), 60_000, 0.5);
        assert_eq!(r.toca(60_000 + QUIETO * 2), None);
    }

    #[test]
    fn cada_diez_minutos_aunque_no_cambie_nada() {
        let mut r = Reloj::default();
        r.responde("tel", true);
        r.ver(firma(1), 0);
        assert_eq!(r.toca(0), Some(Motivo::Aparecio));
        r.empezo(0);
        r.acabo(Como::Bien, firma(1), 0, 0.5);
        assert_eq!(r.toca(PERIODO - 1), None);
        assert_eq!(r.toca(PERIODO), Some(Motivo::Periodo));
    }

    #[test]
    fn se_avisa_del_fallo_una_vez_al_tercero_seguido_y_un_acierto_lo_borra() {
        let mut r = Reloj::default();
        assert!(!r.acabo(Como::Fallo, firma(1), 0, 0.5));
        assert!(!r.acabo(Como::Fallo, firma(1), 0, 0.5));
        assert!(r.acabo(Como::Fallo, firma(1), 0, 0.5), "el tercero avisa");
        assert!(
            !r.acabo(Como::Fallo, firma(1), 0, 0.5),
            "caso negativo: el cuarto ya no"
        );
        assert!(!r.acabo(Como::Bien, firma(1), 0, 0.5));
        assert_eq!(r.fallos_seguidos, 0);
    }

    #[test]
    fn la_firma_cambia_al_escribir_un_fichero() {
        let d = std::env::temp_dir().join(format!("pp-firma-{}", std::process::id()));
        std::fs::create_dir_all(d.join("chat")).unwrap();
        let a = firma_de(&d);
        std::fs::write(d.join("chat").join("x.txt"), b"hola").unwrap();
        let b = firma_de(&d);
        assert_ne!(a, b);
        assert_eq!(b.ficheros, a.ficheros + 1);
        let _ = std::fs::remove_dir_all(&d);
    }

    fn con_tel() -> Reloj {
        let mut r = Reloj::default();
        r.responde("tel", true);
        r.ver(firma(1), 0);
        // Lo de aparecer ya se hizo: aqui se mira lo de las tareas.
        r.empezo(0);
        r.acabo(Como::Bien, firma(1), 0, 0.5);
        r
    }

    fn fichas(v: &[&str]) -> BTreeSet<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn una_tarea_tachada_sale_en_cuanto_se_calma_y_no_antes() {
        let mut r = con_tel();
        assert_eq!(r.siguiente(1_000, false), Paso::Nada);
        r.avisan_tareas("obra", 1_000);
        assert_eq!(r.espera_tareas(1_000), Some(CALMA_TAREAS));
        assert_eq!(
            r.siguiente(1_000 + CALMA_TAREAS - 1, false),
            Paso::Nada,
            "aun tachando"
        );
        assert_eq!(
            r.siguiente(1_000 + CALMA_TAREAS, false),
            Paso::Tareas(fichas(&["obra"]))
        );
        assert_eq!(r.tomar_tareas(), fichas(&["obra"]));
        assert_eq!(
            r.siguiente(1_000 + CALMA_TAREAS, false),
            Paso::Nada,
            "caso negativo: ya salio"
        );
        assert_eq!(r.espera_tareas(5_000), None);
    }

    #[test]
    fn varias_casillas_seguidas_van_en_una_vuelta_y_el_tope_no_deja_esperar_de_mas() {
        let mut r = con_tel();
        // Un clic cada 400 ms: la calma no llega nunca, el tope si.
        for (i, t) in [0, 400, 800, 1_200].into_iter().enumerate() {
            r.avisan_tareas(if i % 2 == 0 { "obra" } else { "guardados" }, 10_000 + t);
            if 10_000 + t < 10_000 + TOPE_TAREAS {
                assert_eq!(r.siguiente(10_000 + t, false), Paso::Nada);
            }
        }
        assert_eq!(r.siguiente(10_000 + TOPE_TAREAS - 1, false), Paso::Nada);
        assert_eq!(
            r.siguiente(10_000 + TOPE_TAREAS, false),
            Paso::Tareas(fichas(&["guardados", "obra"])),
            "dos chats en la misma vuelta"
        );
    }

    #[test]
    fn con_otra_vuelta_en_marcha_las_tareas_esperan_y_salen_detras() {
        let mut r = con_tel();
        r.avisan_tareas("obra", 0);
        assert_eq!(r.siguiente(5_000, true), Paso::Nada, "nunca a la par");
        // Mientras, otra tarea: se suma a la cola, no se pierde.
        r.avisan_tareas("guardados", 5_100);
        assert_eq!(r.siguiente(5_200, true), Paso::Nada);
        // Acabo la otra: salen las dos juntas, y van antes que la entera.
        assert_eq!(
            r.siguiente(PERIODO + 1, false),
            Paso::Tareas(fichas(&["guardados", "obra"]))
        );
        r.tomar_tareas();
        assert_eq!(
            r.siguiente(PERIODO + 1, false),
            Paso::Entera(Motivo::Periodo)
        );
    }

    #[test]
    fn caso_negativo_sin_nadie_que_conteste_las_tareas_se_olvidan_sin_salir() {
        let mut r = Reloj::default();
        r.avisan_tareas("obra", 0);
        assert_eq!(r.siguiente(CALMA_TAREAS, false), Paso::Olvidar);
        r.responde("tel", false);
        assert_eq!(r.siguiente(CALMA_TAREAS, false), Paso::Olvidar);
        r.tomar_tareas();
        assert_eq!(r.siguiente(CALMA_TAREAS, false), Paso::Nada);
    }

    #[test]
    fn la_vuelta_entera_se_lleva_lo_que_esperaba_de_tareas() {
        let mut r = con_tel();
        r.responde("tel", false);
        r.responde("tel", true);
        r.avisan_tareas("obra", 100);
        // Aun en calma: toca la entera (aparecio) y se lleva las tareas.
        assert_eq!(r.siguiente(200, false), Paso::Entera(Motivo::Aparecio));
        r.empezo(200);
        assert_eq!(r.espera_tareas(10_000), None);
    }

    #[test]
    fn el_hilo_duerme_lo_justo_para_mandar_las_tareas_a_tiempo() {
        let mut r = con_tel();
        assert_eq!(
            cuanto_dormir(&r, &Reloj::default(), 0, false, false),
            LATIDO
        );
        r.avisan_tareas("obra", 0);
        assert_eq!(
            cuanto_dormir(&r, &Reloj::default(), 100, false, false),
            Duration::from_millis((CALMA_TAREAS - 100) as u64)
        );
        assert_eq!(
            cuanto_dormir(&r, &Reloj::default(), CALMA_TAREAS, false, false),
            REINTENTO,
            "ocupado: reintentar pronto"
        );
        assert_eq!(
            cuanto_dormir(&r, &Reloj::default(), 0, true, false),
            LATIDO,
            "con una vuelta suya en marcha, la despierta su final"
        );
    }

    #[test]
    fn sin_automatica_avisar_tareas_no_hace_nada() {
        // Caso negativo: en las pruebas no hay hilo; avisar no puede romper.
        avisar_tareas("obra");
        avisar_tareas_en(Path::new("C:/x/proyectos/obra"));
    }

    fn persona(id: &str, nombre: &str) -> pindesk_sincro::compartidos::Yo {
        pindesk_sincro::compartidos::Yo {
            id: id.into(),
            nombre: nombre.into(),
            codigo: pindesk_sincro::grupo::codigo_de_aparato(id),
            llaves: pindesk_sincro::compartidos::Llaves::nuevas(),
        }
    }

    #[test]
    fn solo_se_llama_a_las_personas_de_chats_donde_estamos_dentro() {
        use pindesk_sincro::compartidos::{crear, invitar, quitar};
        let (yo, tab, ana, eva, luis) = (
            persona("id-pc", "Max"),
            persona("id-tab", "Max"),
            persona("id-ana", "Ana"),
            persona("id-eva", "Eva"),
            persona("id-luis", "Luis"),
        );
        let mut tesis = crear("p1", "Tesis", &yo, 1);
        tesis = invitar(&tesis, &yo, &tab.ficha(0), 2).unwrap();
        tesis = invitar(&tesis, &yo, &ana.ficha(0), 3).unwrap();
        tesis = invitar(&tesis, &yo, &eva.ficha(0), 4).unwrap();
        // Eva se fue: ya no se la llama.
        tesis = quitar(&tesis, &eva, "id-eva", 5).unwrap();
        // Un chat del que yo sali: Luis no se llama por el.
        let mut otro = crear("p2", "Otro", &yo, 1);
        otro = invitar(&otro, &yo, &luis.ficha(0), 2).unwrap();
        otro = invitar(&otro, &yo, &ana.ficha(0), 3).unwrap();
        otro = quitar(&otro, &yo, "id-pc", 4).unwrap();
        let mios: BTreeSet<String> = ["id-pc".to_string(), "id-tab".into()].into();
        let l = personas_a_llamar(&[tesis.clone(), otro.clone()], "id-pc", &mios);
        // Ana, una sola vez; ni yo, ni mi tableta (va por el grupo), ni Eva,
        // ni Luis.
        assert_eq!(l, [("id-ana".to_string(), "Ana".to_string())]);
        // Caso negativo: sin chats compartidos no hay a nadie que llamar, ni
        // red que gastar.
        assert!(personas_a_llamar(&[], "id-pc", &mios).is_empty());
        // Y quien no esta en ningun chat tampoco llama a nadie.
        assert!(personas_a_llamar(&[tesis, otro], "id-desconocido", &BTreeSet::new()).is_empty());
    }

    #[test]
    fn con_las_personas_el_reloj_es_el_del_grupo_y_sin_respuesta_no_se_llama() {
        // Las personas llevan su propio `Reloj`: aparecer dispara, y sin
        // ninguna que conteste no se intenta nunca (no se gasta red).
        let mut r = Reloj::default();
        assert_eq!(r.toca(0), None);
        r.responde("id-ana", false);
        assert_eq!(r.toca(10 * PERIODO), None);
        r.responde("id-ana", true);
        assert_eq!(r.toca(0), Some(Motivo::Aparecio));
        r.empezo(0);
        assert_eq!(r.toca(1_000), None);
        const { assert!(SONDEO_PERSONAS >= 60_000, "las personas se miran sin prisa") };
    }

    #[test]
    fn tras_un_fallo_se_espera_cinco_segundos_doblando_hasta_cinco_minutos() {
        // Con el azar en medio (0.5) no hay azar: 5, 10, 20, 40 s…
        assert_eq!(espera_tras_fallo(1, 0.5), 5_000);
        assert_eq!(espera_tras_fallo(2, 0.5), 10_000);
        assert_eq!(espera_tras_fallo(3, 0.5), 20_000);
        assert_eq!(espera_tras_fallo(4, 0.5), 40_000);
        // … hasta el tope, que no se pasa nunca (ni con muchisimos fallos).
        assert_eq!(espera_tras_fallo(7, 0.5), REINTENTO_TOPE);
        assert_eq!(espera_tras_fallo(u32::MAX, 0.5), REINTENTO_TOPE);
        // El cero (no deberia llegar) cuenta como el primero.
        assert_eq!(espera_tras_fallo(0, 0.5), REINTENTO_BASE);
    }

    #[test]
    fn el_azar_mueve_la_espera_un_cuarto_arriba_o_abajo_y_no_mas() {
        assert_eq!(espera_tras_fallo(1, 0.0), 3_750);
        assert!(espera_tras_fallo(1, 0.999_999) <= 6_250);
        assert!(espera_tras_fallo(1, 0.999_999) > 6_200);
        assert_eq!(espera_tras_fallo(20, 0.0), REINTENTO_TOPE * 3 / 4);
        // Caso negativo: un azar fuera de rango no se sale del ±25 %.
        assert_eq!(espera_tras_fallo(1, -3.0), 3_750);
        assert_eq!(espera_tras_fallo(1, 7.0), 6_250);
        // Y el de verdad cae siempre dentro.
        for _ in 0..200 {
            let a = azar();
            assert!((0.0..1.0).contains(&a), "{a}");
            let e = espera_tras_fallo(2, a);
            assert!((7_500..=12_500).contains(&e), "{e}");
        }
    }

    #[test]
    fn con_el_otro_ocupado_se_reintenta_entre_uno_y_cuatro_segundos() {
        assert_eq!(espera_si_ocupado(0.0), 1_000);
        assert_eq!(espera_si_ocupado(0.5), 2_500);
        assert!(espera_si_ocupado(0.999_999) < 4_000);
        assert_eq!(espera_si_ocupado(9.0), 4_000, "caso negativo: azar de mas");
    }

    #[test]
    fn un_fallo_se_reintenta_sin_esperar_al_periodo_y_salir_bien_lo_borra() {
        let mut r = con_tel();
        r.empezo(1_000);
        r.acabo(Como::Fallo, firma(1), 2_000, 0.5);
        assert_eq!(r.toca(2_000 + 4_999), None, "aun no");
        assert_eq!(r.toca(2_000 + 5_000), Some(Motivo::Reintento));
        assert_eq!(r.espera_reintento(3_000), Some(4_000));
        // Falla otra vez: el doble.
        r.empezo(7_000);
        assert_eq!(r.espera_reintento(7_000), None, "empezar lo gasta");
        r.acabo(Como::Fallo, firma(1), 8_000, 0.5);
        assert_eq!(r.toca(8_000 + 9_999), None);
        assert_eq!(r.toca(8_000 + 10_000), Some(Motivo::Reintento));
        // Sale bien: ni reintento ni fallos.
        r.empezo(18_000);
        r.acabo(Como::Bien, firma(1), 19_000, 0.5);
        assert_eq!(r.fallos_seguidos, 0);
        assert_eq!(r.reintento, None);
        assert_eq!(r.toca(19_000 + REINTENTO_TOPE), None);
        // Y vuelve a empezar por cinco segundos.
        r.acabo(Como::Fallo, firma(1), 30_000, 0.5);
        assert_eq!(r.espera_reintento(30_000), Some(REINTENTO_BASE));
    }

    #[test]
    fn ocupado_no_es_un_fallo_ni_dobla_la_espera() {
        let mut r = con_tel();
        r.acabo(Como::Fallo, firma(1), 0, 0.5);
        assert_eq!(r.fallos_seguidos, 1);
        for _ in 0..5 {
            assert!(!r.acabo(Como::Ocupado, firma(1), 10_000, 0.0));
        }
        assert_eq!(r.fallos_seguidos, 1, "ocupado no cuenta");
        assert_eq!(r.espera_reintento(10_000), Some(OCUPADO_MIN));
        assert_eq!(
            r.siguiente(10_000 + OCUPADO_MIN, false),
            Paso::Entera(Motivo::Reintento)
        );
        // Con otra vuelta en marcha, nunca a la par.
        assert_eq!(r.siguiente(10_000 + OCUPADO_MIN, true), Paso::Nada);
        // Aqui ya habia otra (la de Flow): igual que ocupado.
        let mut r = con_tel();
        r.no_empezo(0, 1.0);
        assert_eq!(r.espera_reintento(0), Some(OCUPADO_MIN + OCUPADO_AZAR));
    }

    #[test]
    fn sin_nadie_que_conteste_no_se_reintenta() {
        // Caso negativo: el reintento es con los que contestan; si se fue
        // el unico, no se gasta red.
        let mut r = con_tel();
        r.acabo(Como::Fallo, firma(1), 0, 0.5);
        r.responde("tel", false);
        assert_eq!(r.toca(REINTENTO_TOPE), None);
    }

    #[test]
    fn al_despertar_quien_ya_contestaba_cuenta_como_recien_aparecido() {
        let mut r = con_tel();
        r.empezo(0);
        r.acabo(Como::Bien, firma(1), 1_000, 0.5);
        // Visto antes de cerrar la tapa, y nada que hacer hasta el periodo.
        assert_eq!(r.toca(60_000), None);
        r.desperto(3_600_000);
        // Hasta que la sonda conteste, no hay con quien.
        assert_eq!(r.toca(3_600_000), None);
        r.responde("tel", true);
        assert_eq!(r.toca(3_600_100), Some(Motivo::Aparecio));
        // Caso negativo: sin despertar, contestar otra vez no es aparecer.
        let mut r = con_tel();
        r.empezo(0);
        r.acabo(Como::Bien, firma(1), 1_000, 0.5);
        r.responde("tel", true);
        assert_eq!(r.toca(60_000), None);
    }

    #[test]
    fn se_nota_que_durmio_por_el_reloj_de_pared() {
        // Pidio esperar 5 s y pasaron dos horas: durmio.
        assert!(se_durmio(0, 7_200_000, 5_000));
        // Caso negativo: lo que tarda una vuelta de trabajo no es dormir.
        assert!(!se_durmio(0, 5_000 + 30_000, 5_000));
        assert!(!se_durmio(0, 4_000, 5_000));
    }

    #[test]
    fn al_volver_la_red_lo_pendiente_se_intenta_ya() {
        let mut r = con_tel();
        for _ in 0..6 {
            r.acabo(Como::Fallo, firma(1), 0, 0.5);
        }
        assert_eq!(r.toca(1_000), None, "esperando minutos");
        r.volvio_la_red(1_000);
        assert_eq!(r.toca(1_000), Some(Motivo::Reintento));
        // Caso negativo: sin nada pendiente, volver la red no dispara nada
        // (quien aparezca lo dira la sonda), ni retrasa lo que ya tocaba.
        let mut r = con_tel();
        r.volvio_la_red(1_000);
        assert_eq!(r.reintento, None);
        assert_eq!(r.toca(1_000), None);
        r.acabo(Como::Ocupado, firma(1), 0, 0.0);
        r.volvio_la_red(5_000);
        assert_eq!(r.espera_reintento(5_000), Some(0));
    }

    #[test]
    fn el_hilo_despierta_a_la_hora_del_reintento() {
        let mut r = con_tel();
        let mut personas = Reloj::default();
        r.acabo(Como::Ocupado, firma(1), 0, 0.5);
        assert_eq!(
            cuanto_dormir(&r, &personas, 0, false, false),
            Duration::from_millis(2_500)
        );
        personas.acabo(Como::Ocupado, firma(1), 0, 0.0);
        assert_eq!(
            cuanto_dormir(&r, &personas, 0, false, false),
            Duration::from_millis(1_000),
            "la mas cercana de las dos"
        );
        assert_eq!(cuanto_dormir(&r, &personas, 9_000, false, false), REINTENTO);
        // Un reintento lejano no alarga el latido.
        let mut r = con_tel();
        r.acabo(Como::Fallo, firma(1), 0, 0.5);
        r.acabo(Como::Fallo, firma(1), 0, 0.5);
        assert_eq!(
            cuanto_dormir(&r, &Reloj::default(), 0, false, false),
            LATIDO
        );
    }

    #[test]
    fn se_reconoce_el_ocupado_de_la_vuelta_con_todos() {
        let uno = format!(
            "Tableta {}",
            pindesk_sincro::mensajes::OCUPADO.replacen('E', "e", 1)
        );
        assert!(fue_ocupado(&uno));
        assert!(fue_ocupado(&format!("{uno}\n\n{uno}")));
        // Ceder el paso a un envio o a una manual tampoco es un fallo.
        assert!(fue_ocupado(pindesk_sincro::turno::CEDIDO));
        assert!(fue_ocupado(&format!(
            "{uno}\n\n{}",
            pindesk_sincro::turno::CEDIDO
        )));
        assert!(fue_ocupado(pindesk_sincro::mensajes::OCUPADO));
        // Casos negativos: si alguno fallo de verdad, es un fallo.
        assert!(!fue_ocupado(&format!(
            "{uno}\n\nNo se pudo llegar a Movil. Comprueba que está en la misma Wi-Fi y con PinDesk abierto."
        )));
        assert!(!fue_ocupado("No se pudo con ninguno."));
        assert!(!fue_ocupado(""));
    }

    #[test]
    fn al_acabar_de_grabar_lo_aplazado_sale_ya_y_la_grabacion_no_espera() {
        // Modo prioritario: lo que se aplazo mientras se grababa sale sin
        // esperar al periodo, y una grabacion pendiente despierta enseguida.
        let mut r = Reloj::default();
        r.responde("tel", true);
        r.empezo(0);
        assert_eq!(r.toca(1_000), None);
        r.acabo_de_grabar(1_000);
        assert_eq!(r.toca(1_000), Some(Motivo::Reintento));
        assert_eq!(
            cuanto_dormir(&Reloj::default(), &Reloj::default(), 0, false, true),
            REINTENTO
        );
        // Caso negativo: sin nadie que conteste no hay nada que sacar.
        let mut solo = Reloj::default();
        solo.acabo_de_grabar(0);
        assert_eq!(solo.toca(0), None);
    }

    #[test]
    fn sin_nada_pendiente_duerme_el_reposo_y_no_el_latido() {
        // 8-nov-2026: sin nadie con quien sincronizar, nada pide mirar cada
        // cinco segundos: lo despiertan los avisos.
        let nadie = Reloj::default();
        assert_eq!(nadie.espera_toca(0), None);
        assert_eq!(
            dormir(&nadie, &Reloj::default(), 0, false, false, REPOSO, &[]),
            REPOSO
        );
        // Con el movil a la vista y todo al dia: hasta el periodo.
        let r = con_tel();
        assert_eq!(r.espera_toca(1_000), Some(PERIODO - 1_000));
        assert_eq!(
            dormir(&r, &Reloj::default(), 1_000, false, false, REPOSO, &[]),
            REPOSO.min(Duration::from_millis((PERIODO - 1_000) as u64))
        );
        // Un cambio visto: a los QUIETO de verlo, no antes.
        let mut r = con_tel();
        r.ver(firma(2), 2_000);
        assert_eq!(r.espera_toca(2_000), Some(QUIETO));
        assert_eq!(
            dormir(&r, &Reloj::default(), 2_000, false, false, REPOSO, &[]),
            Duration::from_millis(QUIETO as u64)
        );
        // Y otra hora que mirar (el siguiente recorrido) manda si es antes.
        assert_eq!(
            dormir(
                &r,
                &Reloj::default(),
                2_000,
                false,
                false,
                REPOSO,
                &[Some(700)]
            ),
            Duration::from_millis(700)
        );
        // Caso negativo: ya toca y no salio (otra vuelta): al latido, no ya.
        assert_eq!(r.espera_toca(2_000 + QUIETO), Some(0));
        assert_eq!(
            dormir(
                &r,
                &Reloj::default(),
                2_000 + QUIETO,
                false,
                false,
                LATIDO,
                &[]
            ),
            LATIDO
        );
    }
}
