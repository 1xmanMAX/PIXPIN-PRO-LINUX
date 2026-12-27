//! **Sincronizar en Linux** con el iPhone, Android, Windows, el Mac y otro
//! Linux: el mismo protocolo, el mismo grupo y los mismos ficheros
//! (`crates/pindesk-sincro`). Aqui esta lo que en Windows es
//! `sincronizar.rs` con su `presencia` y su `automatica`:
//!
//! - [`red`]: conectar, escuchar y la sonda;
//! - [`cerca`]: encontrarse (mDNS y la baliza);
//! - [`grupo`]: el codigo, los miembros y donde esta cada uno;
//! - [`hablar`]: la vuelta, llamando o atendiendo;
//! - [`reloj`]: cuando toca sola; [`galeria`]: las capturas que viajan.
//!
//! El [`Servicio`] vive lo que la app, tambien con todas las ventanas
//! cerradas (PinDesk sigue en la bandeja). Sin grupo no abre ningun puerto ni
//! se despierta: duerme hasta que se cree uno o se una a otro.

use std::collections::{BTreeMap, BTreeSet};
use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};

use pindesk_sincro::{codigo, emparejar, turno};
use pindesk_sistema::entorno::ahora_utc_ms;

pub mod cerca;
mod galeria;
pub mod grupo;
pub mod hablar;
pub mod red;
mod reloj;
pub mod ventana;

use cerca::{Mdns, Visto, Yo};
use hablar::{Alcance, Atendido, Fallo};
use reloj::{PasoAuto, Reloj, firma_de};

/// Lo que cambia y hay que ensenar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Novedad {
    /// Solo el estado (el progreso, quien contesta): repintar.
    Estado,
    /// Llegaron datos: las ventanas vuelven a leer.
    Datos,
    /// Un aviso del escritorio (titulo y texto).
    Aviso(String, String),
}

type AlCambiar = Box<dyn Fn(Novedad) + Send + Sync>;

/// Cada cuanto se pregunta a los que no contestan si ya estan.
const SONDA_CADA: i64 = 60_000;
/// Y cada cuanto se mira si cambio algo en los chats, con alguien al lado.
const HUELLA_CADA: i64 = 15_000;
/// Lo que se espera a un aparato ocupado antes de volver a llamarle, y lo
/// mas que se llega a esperar.
const AL_INSISTIR: i64 = 2_000;
const TOPE_AL_INSISTIR: i64 = 30_000;
/// Lo que se busca al grupo al unirse.
const TOPE_AL_UNIRSE: Duration = Duration::from_millis(emparejar::TOPE_BUSQUEDA_MS as u64);

/// El grupo en que esta este equipo.
#[derive(Clone)]
struct Grupo {
    codigo: String,
    clave: [u8; 32],
    yo: Yo,
    /// Los ids de los demas.
    miembros: Vec<String>,
}

#[derive(Default)]
struct Estado {
    reloj: Reloj,
    grupo: Option<Arc<Grupo>>,
    /// Hay que releer la identidad (cambio de grupo, de nombre o de miembros).
    releer: bool,
    mdns: Option<Mdns>,
    /// Todos los vistos en la red, por id (tambien de otros grupos: al unirse
    /// con un codigo se busca aqui el suyo).
    vistos: BTreeMap<String, Visto>,
    /// Sube al cambiar de grupo: los hilos del de antes se van.
    epoca: u64,
    /// Lo que se esta haciendo ahora, para ensenarlo.
    trabajo: Option<Trabajo>,
    /// Cuantos nos estan llamando.
    entrantes: usize,
    /// Como acabo lo ultimo: el texto y si salio bien.
    ultimo: Option<(String, bool)>,
    sondeado: Option<i64>,
    huella: i64,
    /// El otro estaba con otra vuelta: hasta entonces no se le insiste, y lo
    /// que se espero (cada vez el doble, hasta [`TOPE_AL_INSISTIR`]).
    insistir: i64,
    insistido: i64,
}

/// Lo que se esta haciendo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Trabajo {
    pub texto: String,
    /// De 0 a 1, si se sabe.
    pub parte: Option<f32>,
    /// Pulsada por el usuario.
    pub manual: bool,
}

/// Un aparato del grupo como se ensena.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fila {
    pub miembro: grupo::Miembro,
    pub contesta: bool,
}

/// Lo que ensena la ventana.
#[derive(Debug, Clone, Default)]
pub struct Foto {
    /// `K7Q2M-9XMPA`, o nada sin grupo.
    pub codigo: Option<String>,
    pub nombre: String,
    pub filas: Vec<Fila>,
}

/// Lo que cambia mientras se trabaja: barato, para cada pintado.
#[derive(Debug, Clone, Default)]
pub struct Marcha {
    pub trabajo: Option<Trabajo>,
    pub ultimo: Option<(String, bool)>,
    pub contestan: BTreeSet<String>,
}

pub struct Servicio {
    raiz: PathBuf,
    /// El puerto donde se escucha, 0 si aun no.
    puerto: AtomicU16,
    /// Con mDNS y baliza (las pruebas, sin ellos: por su direccion).
    con_red: bool,
    estado: Mutex<Estado>,
    campana: Condvar,
    al_cambiar: AlCambiar,
}

static SERVICIO: OnceLock<Arc<Servicio>> = OnceLock::new();

/// Arranca el servicio de la app (una vez).
pub fn arrancar(raiz: &Path, al_cambiar: impl Fn(Novedad) + Send + Sync + 'static) {
    SERVICIO.get_or_init(|| Servicio::nuevo(raiz, true, Box::new(al_cambiar)));
}

/// El de la app, si arranco.
pub fn servicio() -> Option<Arc<Servicio>> {
    SERVICIO.get().cloned()
}

/// **Cambiaron las tareas del chat `ficha`**: viajan solas en un segundo a
/// los que contesten.
pub fn tareas_cambiadas(ficha: &str) {
    if let Some(s) = SERVICIO.get() {
        s.tareas_cambiadas(ficha);
    }
}

impl Servicio {
    pub fn nuevo(raiz: &Path, con_red: bool, al_cambiar: AlCambiar) -> Arc<Servicio> {
        let s = Arc::new(Servicio {
            raiz: raiz.to_path_buf(),
            puerto: AtomicU16::new(0),
            con_red,
            estado: Mutex::new(Estado {
                releer: true,
                ..Default::default()
            }),
            campana: Condvar::new(),
            al_cambiar,
        });
        let debil = Arc::downgrade(&s);
        pindesk_proyecto::identidad::al_cambiar(move || {
            if let Some(s) = debil.upgrade() {
                s.tomar().releer = true;
                s.campana.notify_all();
            }
        });
        let suyo = s.clone();
        let _ = std::thread::Builder::new()
            .name("sincro".into())
            .spawn(move || suyo.bucle());
        s
    }

    fn tomar(&self) -> MutexGuard<'_, Estado> {
        self.estado.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn avisar(&self, n: Novedad) {
        (self.al_cambiar)(n);
    }

    // ---------------------------------------------------------- lo que pide la ventana

    pub fn foto(&self) -> Foto {
        let Ok(i) = grupo::identidad(&self.raiz) else {
            return Foto::default();
        };
        let contestan = self.tomar().reloj.con_quien();
        Foto {
            filas: grupo::miembros(&self.raiz, &i)
                .into_iter()
                .map(|miembro| Fila {
                    contesta: contestan.contains(&miembro.id),
                    miembro,
                })
                .collect(),
            codigo: i.codigo.as_deref().map(pindesk_sincro::grupo::legible),
            nombre: i.yo.nombre,
        }
    }

    pub fn marcha(&self) -> Marcha {
        let e = self.tomar();
        Marcha {
            trabajo: e.trabajo.clone().or_else(|| {
                (e.entrantes > 0).then(|| Trabajo {
                    texto: "Otro aparato se está sincronizando con este…".into(),
                    ..Default::default()
                })
            }),
            ultimo: e.ultimo.clone(),
            contestan: e.reloj.con_quien().into_iter().collect(),
        }
    }

    /// El enlace del QR (`pindesk://emparejar?…`): el codigo y donde esta
    /// este equipo. Vale diez minutos.
    pub fn enlace(&self) -> Option<String> {
        let i = grupo::identidad(&self.raiz).ok()?;
        let ips: Vec<Ipv4Addr> = red::redes().iter().map(|r| r.ip).collect();
        let puerto = match self.puerto.load(Ordering::SeqCst) {
            0 => pindesk_sincro::PUERTO,
            p => p,
        };
        Some(
            emparejar::Enlace {
                codigo: codigo::limpiar(&i.codigo?),
                hosts: emparejar::direcciones_para_el_enlace(&ips),
                puerto,
                nombre: i.yo.nombre,
                expira: Some(ahora_utc_ms() + emparejar::VIGENCIA_QR_MS),
            }
            .texto(),
        )
    }

    pub fn crear_grupo(&self) {
        if let Err(e) = grupo::crear(&self.raiz) {
            self.acabar_con(e, false);
        }
        self.avisar(Novedad::Datos);
    }

    pub fn salir_del_grupo(&self) {
        match grupo::salir(&self.raiz) {
            Ok(()) => self.acabar_con("Este equipo ya no está en el grupo.".into(), true),
            Err(e) => self.acabar_con(format!("No se pudo salir del grupo: {e}"), false),
        }
        self.avisar(Novedad::Datos);
    }

    pub fn detener(&self) {
        turno::detener(ahora_utc_ms());
    }

    /// **Se une con el codigo** (o el enlace del QR pegado) y se trae lo que
    /// haya. `direccion`, si el otro no aparece solo: su IP, con puerto o sin
    /// el. En su hilo.
    pub fn unirse(self: &Arc<Self>, escrito: &str, direccion: &str) {
        let (cod, mut hosts, puerto) = match emparejar::Enlace::leer(escrito) {
            Some(e) if !e.vigente(ahora_utc_ms()) => {
                return self.acabar_con(
                    "Ese enlace ya caducó: pide uno nuevo en el otro aparato.".into(),
                    false,
                );
            }
            Some(e) => (
                e.codigo,
                e.hosts.iter().map(|h| (h.to_string(), e.puerto)).collect(),
                e.puerto,
            ),
            None => (codigo::limpiar(escrito), Vec::new(), pindesk_sincro::PUERTO),
        };
        if !pindesk_sincro::grupo::valido(&cod) {
            return self.acabar_con(
                "El código son diez letras y números, como K7Q2M-9XMPA.".into(),
                false,
            );
        }
        if let Some(d) = direccion_escrita(direccion, puerto) {
            hosts.insert(0, d);
        }
        if !self.empezar("Buscando al otro aparato…", true) {
            return;
        }
        let s = self.clone();
        self.en_un_hilo("sincro-unirse", move || {
            let r = s.buscar_y_unirse(&cod, hosts);
            let bien = r.is_ok();
            match r {
                Ok(()) => s.terminar("Este equipo ya está en el grupo.".into(), true),
                Err(e) => s.terminar(e, false),
            }
            s.avisar(Novedad::Datos);
            if bien {
                s.sincronizar_ya();
            }
        });
    }

    fn buscar_y_unirse(
        self: &Arc<Self>,
        cod: &str,
        hosts: Vec<(String, u16)>,
    ) -> Result<(), String> {
        let mio = self.puerto.load(Ordering::SeqCst);
        // Primero donde dicen que esta.
        for (h, p) in &hosts {
            if red::sondear(h, *p) {
                return hablar::unirse(&self.raiz, h, *p, cod, mio);
            }
        }
        let clave = codigo::clave_de_grupo(cod);
        let etiqueta = codigo::etiqueta(&clave);
        let yo = grupo::identidad(&self.raiz).map_err(|e| e.to_string())?.yo;
        // Las dos busquedas a la vez; la primera que lo encuentre vale.
        if self.con_red && self.tomar().mdns.is_none() {
            let m = Mdns::encender(None, self.al_ver());
            self.tomar().mdns = m.ok();
        }
        let por_mdns = || {
            self.tomar()
                .vistos
                .values()
                .find(|v| v.grupo == etiqueta && v.id != yo.id)
                .map(|v| (v.host.clone(), v.puerto))
        };
        let fin = Instant::now() + TOPE_AL_UNIRSE;
        let mut fallo = None;
        while Instant::now() < fin {
            let por_baliza = cerca::preguntar(&clave, &yo.id, mio, fin, &|| por_mdns().is_some())
                .map(|e| (e.host.to_string(), e.puerto));
            for (h, p) in por_baliza.into_iter().chain(por_mdns()) {
                if red::sondear(&h, p) {
                    return hablar::unirse(&self.raiz, &h, p, cod, mio);
                }
                fallo = Some(h);
                self.tomar().vistos.retain(|_, v| v.grupo != etiqueta);
            }
            std::thread::sleep(Duration::from_millis(300));
        }
        Err(match fallo {
            Some(h) => format!(
                "El otro aparato está en {h} pero no contesta: su cortafuegos o la Wi-Fi \
                 pueden estar cortando la conexión."
            ),
            None => "No apareció ningún aparato con ese código. Deja PinDesk abierto en el otro, \
                     en la misma Wi-Fi, o escribe su dirección."
                .into(),
        })
    }

    /// **Sincroniza ahora** con todos los del grupo que contesten.
    pub fn sincronizar_ya(self: &Arc<Self>) {
        let s = self.clone();
        self.en_un_hilo("sincro-manual", move || {
            // Desde ya: la automatica de aqui y la del otro ceden el paso.
            let _manual = turno::Manual::empezar();
            let espera = Instant::now();
            while !s.empezar("Buscando tus aparatos…", true) {
                if espera.elapsed() > Duration::from_secs(120) {
                    return;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
            s.poner_al_dia();
            s.sondear_a_todos();
            let ids = s.tomar().reloj.con_quien();
            if ids.is_empty() {
                return s.terminar(
                    "Ninguno de tus aparatos contesta. Abre PinDesk en el otro, en la misma \
                     Wi-Fi."
                        .into(),
                    false,
                );
            }
            s.tomar().reloj.empezo(ahora_utc_ms());
            s.con_todos(&ids, &Alcance::Todo, true);
        });
    }

    fn en_un_hilo(&self, nombre: &str, f: impl FnOnce() + Send + 'static) {
        if let Err(e) = std::thread::Builder::new().name(nombre.into()).spawn(f) {
            self.terminar(format!("No se pudo empezar: {e}"), false);
        }
    }

    fn tareas_cambiadas(&self, ficha: &str) {
        let mut e = self.tomar();
        if e.grupo.is_some() {
            e.reloj.avisan_tareas(ficha, ahora_utc_ms());
            drop(e);
            self.campana.notify_all();
        }
    }

    // --------------------------------------------------------------- el trabajo

    /// Se queda con el turno de este equipo. `false` si ya hay otra cosa.
    fn empezar(&self, texto: &str, manual: bool) -> bool {
        let mut e = self.tomar();
        if e.trabajo.is_some() {
            return false;
        }
        e.trabajo = Some(Trabajo {
            texto: texto.into(),
            parte: None,
            manual,
        });
        drop(e);
        self.avisar(Novedad::Estado);
        true
    }

    fn terminar(&self, texto: String, bien: bool) {
        self.tomar().trabajo = None;
        self.acabar_con(texto, bien);
    }

    fn acabar_con(&self, texto: String, bien: bool) {
        self.tomar().ultimo = Some((texto, bien));
        self.campana.notify_all();
        self.avisar(Novedad::Estado);
    }

    /// Con cada uno de `ids`, uno detras de otro. Con dos o mas, una segunda
    /// ronda si la primera trajo algo: lo de uno llega tambien a los demas.
    /// `false` si alguno estaba ocupado y hay que volver a llamarle.
    fn con_todos(&self, ids: &[String], alcance: &Alcance, manual: bool) -> bool {
        let mut trajo = false;
        let mut ocupados = Vec::new();
        let mut fallos = Vec::new();
        let mut hechos = Vec::new();
        let rondas = match alcance {
            Alcance::Todo if ids.len() >= 2 => 2,
            _ => 1,
        };
        'rondas: for ronda in 0..rondas {
            if ronda > 0 && !trajo {
                break;
            }
            for id in ids {
                let r = self.con_uno(id, alcance, manual);
                match r {
                    Ok(r) => {
                        trajo |= r.trajo;
                        if ronda == 0 {
                            hechos.push(format!("{}: {}", r.otro.nombre, r.texto));
                            hechos.extend(r.avisos);
                        }
                    }
                    Err(Fallo::Detenida) => {
                        fallos.push("Sincronización detenida.".to_string());
                        break 'rondas;
                    }
                    // No es un fallo: la automatica vuelve sola.
                    Err(Fallo::Ocupado) if !manual => {
                        if ronda == 0 {
                            ocupados.push(id.clone());
                        }
                    }
                    Err(e) if ronda == 0 => {
                        fallos.push(format!("{}: {e}", self.nombre_de(id)));
                        self.tomar().reloj.responde(id, false);
                    }
                    Err(_) => {}
                }
            }
        }
        let huella = firma_de(&self.raiz.join("proyectos"));
        let bien = fallos.is_empty();
        let avisar = {
            let mut e = self.tomar();
            // Lo que espero detras de esto sale enseguida.
            e.sondeado = if bien { e.sondeado } else { None };
            let ahora = ahora_utc_ms();
            if ocupados.is_empty() {
                e.insistido = 0;
                e.insistir = 0;
            } else {
                e.insistido = (e.insistido * 2).clamp(AL_INSISTIR, TOPE_AL_INSISTIR);
                e.insistir = ahora + e.insistido;
            }
            if matches!(alcance, Alcance::Todo) {
                e.reloj.aparecidos.extend(ocupados.iter().cloned());
            }
            e.reloj.acabo(bien, huella, ahora)
        };
        fallos.extend(hechos);
        let texto = fallos.join("\n");
        if avisar && !manual {
            self.avisar(Novedad::Aviso(
                "No se puede sincronizar".into(),
                texto.clone(),
            ));
        }
        if texto.is_empty() {
            self.tomar().trabajo = None;
            self.campana.notify_all();
        } else {
            self.terminar(texto, bien);
        }
        // Tambien si no trajo nada: «sincronizado hace…» cambio.
        self.avisar(Novedad::Datos);
        ocupados.is_empty()
    }

    fn con_uno(
        &self,
        id: &str,
        alcance: &Alcance,
        manual: bool,
    ) -> Result<hablar::Resultado, Fallo> {
        let nombre = self.nombre_de(id);
        let (host, puerto) = self
            .donde(id)
            .into_iter()
            .next()
            .ok_or_else(|| Fallo::De("no se sabe dónde está".into()))?;
        let mut ultimo: Option<Instant> = None;
        let mut progreso = |t: pindesk_sincro::vuelta::Trabajo| {
            // Cinco veces por segundo de sobra: cada una repinta.
            if ultimo.is_some_and(|u| u.elapsed() < Duration::from_millis(200)) {
                return;
            }
            ultimo = Some(Instant::now());
            let velocidad = if t.velocidad.is_empty() {
                String::new()
            } else {
                format!(" · {}", t.velocidad)
            };
            self.tomar().trabajo = Some(Trabajo {
                texto: format!("{nombre}: {}{velocidad}", t.texto),
                parte: (t.total > 0).then(|| (t.hechos as f32 / t.total as f32).min(1.0)),
                manual,
            });
            self.avisar(Novedad::Estado);
        };
        progreso(pindesk_sincro::vuelta::Trabajo::solo("conectando…".into()));
        let r = hablar::vuelta_con(
            &self.raiz,
            &host,
            puerto,
            self.puerto.load(Ordering::SeqCst),
            alcance,
            manual,
            &mut progreso,
            &|| self.avisar(Novedad::Datos),
        )?;
        grupo::apuntar(&self.raiz, &r.otro.id, &host, r.puerto);
        self.tomar().reloj.responde(id, true);
        Ok(r)
    }

    fn nombre_de(&self, id: &str) -> String {
        grupo::identidad(&self.raiz)
            .ok()
            .and_then(|i| {
                i.miembros
                    .iter()
                    .find(|m| m.id == id)
                    .map(|m| m.nombre.clone())
            })
            .filter(|n| !n.is_empty())
            .or_else(|| self.tomar().vistos.get(id).map(|v| v.nombre.clone()))
            .unwrap_or_else(|| "El otro aparato".into())
    }

    /// Donde puede estar `id`: donde se vio ahora y donde contesto antes.
    fn donde(&self, id: &str) -> Vec<(String, u16)> {
        let visto = self
            .tomar()
            .vistos
            .get(id)
            .map(|v| (v.host.clone(), v.puerto));
        let mut v: Vec<_> = grupo::direccion(&self.raiz, id).into_iter().collect();
        if let Some(d) = visto
            && !v.contains(&d)
        {
            v.push(d);
        }
        v
    }

    // ------------------------------------------------------------- quien contesta

    /// Pregunta a todos a la vez; el que contesta queda apuntado donde esta.
    fn sondear_a_todos(&self) {
        let Some(g) = self.tomar().grupo.clone() else {
            return;
        };
        self.tomar().sondeado = Some(ahora_utc_ms());
        let cambio = std::thread::scope(|h| {
            let hilos: Vec<_> = g
                .miembros
                .iter()
                .map(|id| {
                    h.spawn(move || {
                        let en = self
                            .donde(id)
                            .into_iter()
                            .find(|(host, p)| red::sondear(host, *p));
                        if let Some((host, p)) = &en {
                            grupo::apuntar(&self.raiz, id, host, *p);
                        }
                        let mut e = self.tomar();
                        let antes = e.reloj.responden.get(id).copied().unwrap_or(false);
                        e.reloj.responde(id, en.is_some());
                        antes != en.is_some()
                    })
                })
                .collect();
            // A todos, tambien tras el primero que cambio.
            let cambios = hilos
                .into_iter()
                .map(|h| h.join().unwrap_or(false))
                .filter(|c| *c)
                .count();
            cambios > 0
        });
        if cambio {
            self.avisar(Novedad::Estado);
        }
    }

    /// Lo que se llama al ver un aparato en la red.
    fn al_ver(self: &Arc<Self>) -> Arc<dyn Fn(Visto) + Send + Sync> {
        let debil: Weak<Servicio> = Arc::downgrade(self);
        Arc::new(move |v| {
            if let Some(s) = debil.upgrade() {
                s.visto(v);
            }
        })
    }

    fn visto(&self, mut v: Visto) {
        let mut e = self.tomar();
        let antes = e.vistos.get(&v.id);
        if v.nombre.is_empty()
            && let Some(a) = antes
        {
            v.nombre.clone_from(&a.nombre);
        }
        let nuevo = antes.is_none_or(|a| (&a.host, a.puerto) != (&v.host, v.puerto));
        let id = v.id.clone();
        e.vistos.insert(id.clone(), v);
        let es_mio = e.grupo.as_ref().is_some_and(|g| g.miembros.contains(&id));
        // Uno de los nuestros que no contestaba, o que cambio de sitio: se
        // le pregunta ya, sin esperar a la sonda siguiente.
        if es_mio && (nuevo || !e.reloj.con_quien().contains(&id)) {
            e.sondeado = None;
            self.campana.notify_all();
        }
    }

    // ------------------------------------------------------------------ el bucle

    /// Relee la identidad si cambio, y con ella lo que se anuncia.
    fn poner_al_dia(self: &Arc<Self>) {
        if !std::mem::take(&mut self.tomar().releer) {
            return;
        }
        let Ok(i) = grupo::identidad(&self.raiz) else {
            return;
        };
        let nuevo = i.codigo.as_deref().map(codigo::limpiar).map(|cod| {
            let clave = codigo::clave_de_grupo(&cod);
            Grupo {
                yo: Yo {
                    id: i.yo.id.clone(),
                    nombre: i.yo.nombre.clone(),
                    letra: i.yo.letra.clone().unwrap_or_default(),
                    grupo: codigo::etiqueta(&clave),
                    puerto: 0,
                },
                clave,
                codigo: cod,
                miembros: i
                    .miembros
                    .iter()
                    .filter(|m| m.id != i.yo.id && !m.id.is_empty())
                    .map(|m| m.id.clone())
                    .collect(),
            }
        });
        let Some(mut g) = nuevo else {
            let habia = {
                let mut e = self.tomar();
                e.reloj = Reloj::default();
                e.epoca += 1;
                e.mdns = None;
                e.grupo.take().is_some()
            };
            if habia && self.con_red {
                cerca::despertar();
            }
            return;
        };
        self.escuchar();
        g.yo.puerto = self.puerto.load(Ordering::SeqCst);
        let g = Arc::new(g);
        let (otro_grupo, otro_anuncio) = {
            let mut e = self.tomar();
            let antes = e.grupo.replace(g.clone());
            // Quien ya no esta no cuenta.
            e.reloj.responden.retain(|id, _| g.miembros.contains(id));
            e.reloj.aparecidos.retain(|id| g.miembros.contains(id));
            e.sondeado = None;
            (
                antes.as_ref().is_none_or(|a| a.codigo != g.codigo),
                antes.as_ref().is_none_or(|a| a.yo != g.yo),
            )
        };
        if !self.con_red {
            return;
        }
        if otro_anuncio {
            let m = Mdns::encender(Some(&g.yo), self.al_ver());
            if let Err(e) = &m {
                eprintln!("pindesk: sin mDNS para sincronizar: {e}");
            }
            // El de antes se va con su despedida.
            self.tomar().mdns = m.ok();
        }
        if otro_grupo || otro_anuncio {
            let epoca = {
                let mut e = self.tomar();
                e.epoca += 1;
                e.epoca
            };
            cerca::despertar();
            let s = self.clone();
            self.en_un_hilo("sincro-baliza", move || {
                let sigue = || s.tomar().epoca == epoca;
                let conocidas = || {
                    grupo::direcciones(&s.raiz)
                        .iter()
                        .filter_map(|(_, h, _)| h.parse().ok())
                        .collect()
                };
                cerca::baliza(g.clave, &g.yo, &conocidas, &sigue, &|v| s.visto(v));
            });
        }
    }

    /// Abre el puerto (una vez; vive lo que la app).
    fn escuchar(self: &Arc<Self>) {
        if self.puerto.load(Ordering::SeqCst) != 0 {
            return;
        }
        let querido = if self.con_red {
            pindesk_sincro::PUERTO
        } else {
            0
        };
        let escucha = match red::escuchar(querido) {
            Ok(e) => e,
            Err(e) => {
                return self.acabar_con(format!("No se puede escuchar en la red: {e}"), false);
            }
        };
        let puerto = escucha.local_addr().map(|d| d.port()).unwrap_or(0);
        self.puerto.store(puerto, Ordering::SeqCst);
        let s = self.clone();
        self.en_un_hilo("sincro-escucha", move || {
            for flujo in escucha.incoming() {
                let Ok(flujo) = flujo else {
                    // Sin descriptores libres: que no se quede girando.
                    std::thread::sleep(Duration::from_millis(200));
                    continue;
                };
                let s2 = s.clone();
                s.en_un_hilo("sincro-atiende", move || s2.atender(flujo, puerto));
            }
        });
    }

    fn atender(self: &Arc<Self>, flujo: std::net::TcpStream, puerto: u16) {
        // Salio del grupo: nadie tiene nada que pedir aqui.
        if self.tomar().grupo.is_none() {
            return;
        }
        let cuenta = std::cell::Cell::new(false);
        let empieza = || {
            cuenta.set(true);
            self.tomar().entrantes += 1;
            self.avisar(Novedad::Estado);
        };
        let al_saludar = |otro: &pindesk_sincro::mensajes::Aparato, host: &str, p: u16| {
            grupo::apuntar(&self.raiz, &otro.id, host, p);
        };
        // Lo que va dejando se ve sin esperar al final, y como mucho cada
        // segundo y medio.
        let debil = Arc::downgrade(self);
        let ultimo = Mutex::new(None::<Instant>);
        let escribe = move |c: pindesk_sincro::disco::Cambio| {
            use pindesk_sincro::disco::Cambio;
            if !matches!(c, Cambio::Mensajes | Cambio::Proyectos) {
                return;
            }
            let mut u = ultimo.lock().unwrap_or_else(|e| e.into_inner());
            if u.is_none_or(|t| t.elapsed() > Duration::from_millis(1_500))
                && let Some(s) = debil.upgrade()
            {
                *u = Some(Instant::now());
                s.avisar(Novedad::Datos);
            }
        };
        let r = hablar::atender(flujo, &self.raiz, puerto, &empieza, &al_saludar, escribe);
        if !cuenta.get() {
            return;
        }
        self.tomar().entrantes -= 1;
        match r {
            Ok(Atendido::Aparato { nombre, sueltos }) => {
                if !sueltos.is_empty() {
                    self.avisar(Novedad::Aviso(
                        format!("{nombre} te envió {}", cuantos(sueltos.len())),
                        format!("En «Enviados»: {}", sueltos.join(", ")),
                    ));
                }
                self.tomar().ultimo = Some((format!("Sincronizado con {nombre}."), true));
            }
            Ok(Atendido::Sonda) => {}
            // Lo que el otro dejo a medias lo cuenta el, y vuelve.
            Err(e) => eprintln!("pindesk: una sincronización entrante no acabó: {e}"),
        }
        self.campana.notify_all();
        self.avisar(Novedad::Datos);
    }

    /// El hilo de la automatica: duerme hasta lo primero que pueda tocar.
    fn bucle(self: Arc<Self>) {
        loop {
            self.poner_al_dia();
            let ahora = ahora_utc_ms();
            let (hay_grupo, sondear, huella) = {
                let e = self.tomar();
                let hay = e.grupo.as_ref().is_some_and(|g| !g.miembros.is_empty());
                let libre = e.trabajo.is_none() && e.entrantes == 0;
                (
                    hay,
                    hay && libre && e.sondeado.is_none_or(|t| ahora - t >= SONDA_CADA),
                    hay && libre
                        && !e.reloj.con_quien().is_empty()
                        && ahora - e.huella >= HUELLA_CADA,
                )
            };
            if sondear {
                self.sondear_a_todos();
            }
            if huella {
                let f = firma_de(&self.raiz.join("proyectos"));
                let mut e = self.tomar();
                e.huella = ahora;
                e.reloj.ver(f, ahora);
            }
            let paso = {
                let e = self.tomar();
                let ocupado = !hay_grupo
                    || e.trabajo.is_some()
                    || e.entrantes > 0
                    || ahora < e.insistir
                    || turno::automatica_en_pausa(ahora)
                    || turno::ahora().hay_manual(ahora);
                e.reloj.siguiente(ahora, ocupado)
            };
            match paso {
                PasoAuto::Nada => {}
                PasoAuto::Olvidar => {
                    self.tomar().reloj.tomar_tareas();
                }
                PasoAuto::Tareas { fichas } => {
                    let chats: BTreeSet<String> = fichas
                        .iter()
                        .filter_map(|f| pindesk_proyecto::vista::chat_de_ficha(&self.raiz, f))
                        .collect();
                    let ids = {
                        let mut e = self.tomar();
                        e.reloj.tomar_tareas();
                        e.reloj.con_quien()
                    };
                    if !chats.is_empty()
                        && self.empezar("Mandando las tareas…", false)
                        && !self.con_todos(&ids, &Alcance::Solo(chats), false)
                    {
                        let mut e = self.tomar();
                        let ahora = ahora_utc_ms();
                        for f in &fichas {
                            e.reloj.avisan_tareas(f, ahora);
                        }
                    }
                    continue;
                }
                PasoAuto::Entera { .. } => {
                    let ids = self.tomar().reloj.con_quien();
                    if self.empezar("Sincronizando…", false) {
                        self.tomar().reloj.empezo(ahora);
                        self.con_todos(&ids, &Alcance::Todo, false);
                    }
                    continue;
                }
            }
            let e = self.tomar();
            if e.releer {
                continue;
            }
            // Sin nadie en el grupo: hasta que algo cambie.
            if !hay_grupo {
                drop(self.campana.wait(e).unwrap_or_else(|e| e.into_inner()));
                continue;
            }
            let ahora = ahora_utc_ms();
            // Con algo en marcha, `sondeado` puede esperar vencido: sin este
            // suelo giraria sin parar. Lo que acabe da a la campana.
            let ocupado = e.trabajo.is_some() || e.entrantes > 0;
            let mut ms = if ocupado {
                SONDA_CADA
            } else {
                e.sondeado.map_or(0, |t| t + SONDA_CADA - ahora)
            };
            if !ocupado && !e.reloj.con_quien().is_empty() {
                ms = ms.min(e.huella + HUELLA_CADA - ahora);
            }
            if let Some(p) = e.reloj.proximo(ahora, ocupado) {
                ms = ms.min(p);
            }
            // Lo que toca espera a que el otro se desocupe.
            if ahora < e.insistir {
                ms = e.insistir - ahora;
            }
            let ms = ms.clamp(100, SONDA_CADA) as u64;
            drop(
                self.campana
                    .wait_timeout(e, Duration::from_millis(ms))
                    .unwrap_or_else(|e| e.into_inner()),
            );
        }
    }
}

fn cuantos(n: usize) -> String {
    if n == 1 {
        "un archivo".into()
    } else {
        format!("{n} archivos")
    }
}

/// `192.168.1.20` o `192.168.1.20:47474`; nada si esta vacia.
fn direccion_escrita(t: &str, puerto: u16) -> Option<(String, u16)> {
    let t = t.trim();
    if t.is_empty() {
        return None;
    }
    if let Some((h, p)) = t.rsplit_once(':')
        && !h.contains(':')
        && let Ok(p) = p.parse()
    {
        return Some((h.to_string(), p));
    }
    Some((t.to_string(), puerto))
}

#[cfg(test)]
mod pruebas;
