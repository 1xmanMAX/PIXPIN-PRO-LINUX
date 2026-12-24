//! **La cuenta de PinDesk en Windows** (7-nov-2026, docs/licencias.md), con
//! el servidor de todas las apps (`servidor/pindesk`) y las reglas de
//! Android (`cuenta/Cuenta.kt` y `Disponible.kt`).
//!
//! - [`ve`] / [`puede`]: si una funcion (por su id del catalogo, ver
//!   [`ids`]) se ve y si se puede usar AHORA, sin red. En la edicion
//!   completa, todo; en la restringida, lo que diga el catalogo firmado (o
//!   el de fabrica) y la licencia.
//! - [`entrar`]: «Entrar con Google» (OAuth para apps instaladas: el
//!   navegador del sistema, PKCE y la vuelta a `127.0.0.1:<puerto al
//!   azar>`) y despues `POST /v1/entrar`.
//! - [`pedir_codigo`] / [`entrar_con_codigo`]: «Entrar con correo» (Android
//!   v0.199.0): un codigo de 6 cifras al correo (`POST /v1/correo/codigo`) y
//!   con el, `POST /v1/correo/entrar`. La misma cuenta que con Google si el
//!   correo es el mismo. Las reglas, en `pindesk_licencia::correo`.
//! - [`actualizar`] / [`vigilar`]: `GET /v1/estado` (o `/v1/catalogo` sin
//!   cuenta) al arrancar y cada 6 horas, como Android.
//! - [`asistente_por_el_servidor`]: la sesion para preguntar al asistente
//!   por `POST /v1/messages` sin clave propia.
//! - [`actualizacion`]: actualizarse sola con `/v1/version`.
//! - [`figuras`]: las figuras de serie por paquetes (`/v1/figuras`).
//!
//! Lo guardado (la sesion, la cuenta, el catalogo y la licencia firmados)
//! va cifrado con DPAPI en `%LOCALAPPDATA%\PinDesk\claves\cuenta.cifrado`,
//! como las claves de la IA. Salir solo quita eso: nunca un dato del
//! usuario.

pub mod actualizacion;
/// Los avisos del servidor (`/v1/avisos`, Android 0.278).
pub mod avisos;
/// La galeria de la comunidad: explorar, publicar y «Mis aportes».
pub mod comunidad;
mod config;
/// Las figuras de serie del servidor (`/v1/figuras`, Android v0.207.0).
pub mod figuras;
mod red;
/// Voz a texto por el servidor (`/v1/voz-a-texto`), para la llamada con IA.
pub mod voz_a_texto;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub use config::{
    ACTUALIZARSE_SOLA, CUENTA_OBLIGATORIA, TODO_GRATIS, con_google, configurado,
    cuenta_obligatoria, edicion, pagina_pro, servidor,
};
pub use pindesk_licencia::correo;
/// Los ids de las funciones (los de Android y los de Windows).
pub use pindesk_licencia::funciones as ids;
/// Lo que se quita de una foto antes de publicarla.
pub use pindesk_licencia::metadatos;
pub use pindesk_licencia::{Cuenta, Cupo, Edicion, Estado, Licencia, Plan};
use pindesk_licencia::{Disponible, Guardado, Respuesta, guardado};
pub use pindesk_licencia::{borrar_cuenta as borrar, fallo_de_google};

/// Un aviso de la ultima vez que se hablo con el servidor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aviso {
    /// Sin red: se sigue con lo guardado.
    SinRed,
    /// La sesion caduco o se cerro desde el panel: hay que volver a entrar.
    SesionCaducada,
    /// La cuenta esta bloqueada.
    Bloqueada,
    /// Otro fallo, para ensenarlo tal cual.
    Fallo(String),
    /// El servidor no contesta (`/salud`): no se abre el navegador de
    /// Google y se dice con calma que PinDesk sigue sin cuenta (Android
    /// 0.278, `srv_no_disponible`).
    ServidorNoDisponible,
}

/// **Lo que ensena Ajustes → Cuenta.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ficha {
    pub cuenta: Option<Cuenta>,
    /// La licencia si sigue al dia.
    pub licencia: Option<Licencia>,
    pub cupo: Option<Cupo>,
    pub entrando: bool,
    pub actualizando: bool,
    pub aviso: Option<Aviso>,
    /// Si la cuenta se acaba de crear (sus 30 dias de prueba empiezan).
    pub nueva: bool,
    /// Las funciones que ahora son de Pro (id y nombre del panel).
    pub de_pro: Vec<(String, Option<String>)>,
    /// La ultima vez que contesto el servidor (ms; 0: nunca).
    pub comprobado: i64,
}

struct Global {
    carpeta: Option<PathBuf>,
    g: Guardado,
    d: Disponible,
    entrando: bool,
    actualizando: bool,
    nueva: bool,
    aviso: Option<Aviso>,
}

static GLOBAL: Mutex<Option<Global>> = Mutex::new(None);
static NOVEDADES: AtomicU64 = AtomicU64::new(0);
/// Para cortar la espera al navegador.
static PARAR: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);
/// El intento vigente de entrar con Google (Android 0.254): lo que conteste
/// uno cortado no toca la cuenta.
static INTENTO: Mutex<pindesk_licencia::intento_de_google::Intento> =
    Mutex::new(pindesk_licencia::intento_de_google::Intento::nuevo());

/// Para despertar a la ventana que espera.
pub type Despertar = Arc<dyn Fn() + Send + Sync>;

/// Ahora, en milisegundos desde 1970 (como el servidor).
pub fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// `%LOCALAPPDATA%\PinDesk\claves`: la de las claves de la IA.
fn carpeta() -> Option<PathBuf> {
    pindesk_ia::nube::claves::carpeta()
}

struct Dpapi;

impl pindesk_licencia::Boveda for Dpapi {
    fn cifrar(&self, claro: &[u8]) -> Result<Vec<u8>, String> {
        pindesk_ia::nube::claves::cifrar(claro)
    }
    fn descifrar(&self, cifrado: &[u8]) -> Result<Vec<u8>, String> {
        pindesk_ia::nube::claves::descifrar(cifrado)
    }
}

fn disponible_de(g: &Guardado) -> Disponible {
    pindesk_licencia::disponible_de(edicion(), g, config::publica())
}

fn con<R>(f: impl FnOnce(&mut Global) -> R) -> R {
    let mut l = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
    let x = l.get_or_insert_with(|| {
        let carpeta = carpeta();
        let g = carpeta
            .as_deref()
            .map(|c| guardado::leer(c, &Dpapi))
            .unwrap_or_default();
        tracing::info!(
            edicion = edicion().texto(),
            servidor = configurado(),
            "cuenta: lo guardado, leido"
        );
        Global {
            d: disponible_de(&g),
            carpeta,
            g,
            entrando: false,
            actualizando: false,
            nueva: false,
            aviso: None,
        }
    });
    f(x)
}

/// **Una cuenta inventada, solo en memoria**, para las muestras que pintan
/// Ajustes (las capturas de la Store): `nombre · email`, sin leer ni escribir
/// lo guardado en este equipo y sin hablar con el servidor mientras dure el
/// proceso. Asi una muestra nunca ensena la cuenta de quien la pinta.
#[doc(hidden)]
pub fn ficticia_para_muestras(nombre: &str, email: &str) {
    FICTICIA.store(true, Ordering::SeqCst);
    let g = Guardado {
        sesion: Some("muestra".into()),
        cuenta: Some(Cuenta {
            email: email.into(),
            nombre: Some(nombre.into()),
            foto: None,
        }),
        comprobado: ahora_ms(),
        ..Guardado::default()
    };
    let mut l = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
    *l = Some(Global {
        d: disponible_de(&g),
        carpeta: None,
        g,
        entrando: false,
        actualizando: false,
        nueva: false,
        aviso: None,
    });
}

/// Con [`ficticia_para_muestras`]: nada va al servidor.
static FICTICIA: AtomicBool = AtomicBool::new(false);

/// Guarda lo de la cuenta y rehace lo disponible.
fn guardar(x: &mut Global) {
    x.d = disponible_de(&x.g);
    if let Some(c) = &x.carpeta
        && let Err(e) = guardado::guardar(c, &x.g, &Dpapi)
    {
        tracing::warn!("cuenta: no se pudo guardar: {e}");
    }
}

fn avisar(despertar: &(dyn Fn() + Send + Sync)) {
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
    despertar();
}

/// Sube cuando cambia algo de la cuenta: la ventana que la ensena repinta.
pub fn novedades() -> u64 {
    NOVEDADES.load(Ordering::SeqCst) + actualizacion::novedades()
}

// ---------------------------------------------------------------------------
// Lo que se pregunta sin red

/// Si es la edicion completa (`main`): todo abierto y sin avisos de Pro.
pub fn completa() -> bool {
    edicion() == Edicion::Completa
}

/// **Todo abierto** para todos: la completa, o cualquiera con
/// [`TODO_GRATIS`] (Android 0.278). Sin catalogo ni Pro.
pub fn todo_abierto() -> bool {
    pindesk_licencia::abierto_por_edicion(edicion(), TODO_GRATIS)
}

/// **Si `id` se ve** (bandeja, menus, atajos, ventanas) y puede arrancar de
/// fondo. Oculta: ni se ve ni arranca.
pub fn ve(id: &str) -> bool {
    // Con todo abierto no se mira el disco.
    todo_abierto() || con(|x| x.d.ve(id, ahora_ms()))
}

/// **Si `id` se puede usar ya.** Una de Pro sin Pro se ve, pero al tocarla
/// se ofrece Pro.
pub fn puede(id: &str) -> bool {
    todo_abierto() || con(|x| x.d.puede(id, ahora_ms()))
}

/// El estado de `id` en el catalogo (o el de fabrica). Con todo abierto,
/// gratis.
pub fn estado(id: &str) -> Estado {
    if todo_abierto() {
        return Estado::Gratis;
    }
    con(|x| x.d.estado(id))
}

/// El nombre que le puso el panel a `id`, si tiene.
pub fn nombre(id: &str) -> Option<String> {
    con(|x| x.d.nombre(id))
}

/// El aviso del panel para `id` («Desde el 14 sera parte de Pro»).
pub fn aviso_de(id: &str) -> Option<String> {
    con(|x| x.d.aviso(id))
}

/// Si se entro con la cuenta en este PC.
pub fn con_cuenta() -> bool {
    con(|x| x.g.con_cuenta())
}

/// Si tiene Pro (pagado o la prueba) con la licencia al dia.
pub fn con_pro() -> bool {
    con(|x| x.d.con_pro(ahora_ms()))
}

/// **Si hay que pedir que entre** antes de usar PinDesk: con
/// [`cuenta_obligatoria`] y sin sesion en este PC. Con la sesion guardada
/// no hace falta red: sin ella se sigue con la licencia firmada hasta su
/// `vence` (7 dias) y despues con lo gratis, como Android. Salir de la
/// cuenta, o que el servidor diga que la sesion ya no vale, lo vuelve a
/// pedir.
pub fn falta_entrar() -> bool {
    cuenta_obligatoria() && !con_cuenta()
}

pub fn ficha() -> Ficha {
    let t = ahora_ms();
    con(|x| Ficha {
        cuenta: x.g.cuenta.clone().filter(|_| x.g.con_cuenta()),
        licencia: x.d.licencia_vigente(t).cloned(),
        cupo: x.g.cupo.filter(|_| x.g.con_cuenta()),
        entrando: x.entrando,
        actualizando: x.actualizando,
        aviso: x.aviso.clone(),
        nueva: x.nueva,
        // Con todo abierto no hay nada «de Pro» que contar.
        de_pro: if todo_abierto() {
            Vec::new()
        } else {
            x.d.de_pro()
        },
        comprobado: x.g.comprobado,
    })
}

/// **La sesion para el asistente** (`servidor`, `sesion`): con servidor,
/// con la cuenta y con el asistente abierto. El servidor vuelve a mirar el
/// plan, el catalogo y el cupo en cada pregunta.
pub fn asistente_por_el_servidor() -> Option<(&'static str, String)> {
    let s = config::servidor().filter(|_| configurado())?;
    if !puede(ids::ASISTENTE) {
        return None;
    }
    let sesion = con(|x| x.g.sesion.clone()).filter(|s| !s.is_empty())?;
    Some((s, sesion))
}

/// **«Como tener Pro»**: la pagina en el navegador, con el idioma (`es`,
/// `en`…) como `?lang=`.
pub fn abrir_pagina_pro(idioma: &str) -> Result<(), String> {
    let base = pagina_pro().ok_or("esta version no trae la pagina de Pro")?;
    let lang: String = idioma
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    let sep = if base.contains('?') { '&' } else { '?' };
    red::abrir_navegador(&format!("{base}{sep}lang={}", lang.to_ascii_lowercase()))
}

// ---------------------------------------------------------------------------
// Lo que habla con el servidor (en su hilo)

fn en_su_hilo(nombre: &str, f: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(nombre.into()).spawn(f) {
        tracing::warn!(?e, "cuenta: no se pudo lanzar el hilo {nombre}");
    }
}

/// Mete lo que contesto el servidor: solo lo que trae una firma buena.
fn recibir(x: &mut Global, r: Respuesta) {
    let k = config::publica();
    let bueno = |doc: &Option<serde_json::Value>| {
        doc.as_ref()
            .filter(|d| k.is_some_and(|k| k.comprobar(d).is_some()))
            .cloned()
    };
    if let Some(c) = bueno(&r.catalogo) {
        x.g.catalogo = Some(c);
    }
    if let Some(l) = bueno(&r.licencia) {
        x.g.licencia = Some(l);
    }
    if let Some(s) = r.sesion {
        x.g.sesion = Some(s);
    }
    if let Some(c) = r.cuenta {
        x.g.cuenta = Some(c);
    }
    if let Some(c) = r.cupo {
        x.g.cupo = Some(c);
    }
    x.g.comprobado = ahora_ms();
    guardar(x);
}

/// **Entrar con Google**: abre el navegador y espera la vuelta en su hilo.
/// Pulsarlo otra vez mientras espera corta la espera anterior.
pub fn entrar(despertar: Despertar) {
    if !con_google() {
        con(|x| x.aviso = Some(Aviso::Fallo("esta version no trae cuentas".into())));
        avisar(despertar.as_ref());
        return;
    }
    let parar = Arc::new(AtomicBool::new(false));
    if let Some(antes) = PARAR
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .replace(parar.clone())
    {
        antes.store(true, Ordering::SeqCst);
    }
    let turno = INTENTO.lock().unwrap_or_else(|e| e.into_inner()).empezar();
    con(|x| {
        x.entrando = true;
        x.aviso = None;
    });
    avisar(despertar.as_ref());
    en_su_hilo("cuenta-entrar", move || {
        // **Si el servidor no contesta, el navegador no se abre** (Android
        // 0.278): elegir una cuenta de Google para luego fallar no sirve de
        // nada. Una vez por toque, nunca en bucle.
        if !red::salud() {
            if INTENTO
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .terminar(turno)
            {
                tracing::info!("cuenta: el servidor no contesta; no se abre Google");
                con(|x| {
                    x.entrando = false;
                    x.aviso = Some(Aviso::ServidorNoDisponible);
                });
                avisar(despertar.as_ref());
            }
            return;
        }
        let r = red::entrar_con_google(&parar);
        // Un intento cortado por otro (se pulso «Entrar» otra vez): lo suyo
        // no cuenta, y el nuevo sigue esperando.
        if !INTENTO
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .terminar(turno)
        {
            tracing::debug!("cuenta: un intento de entrar cortado por otro");
            return;
        }
        con(|x| {
            x.entrando = false;
            match r {
                Ok(r) if r.sesion.is_some() => {
                    x.nueva = r.nueva;
                    recibir(x, r);
                    tracing::info!("cuenta: dentro");
                }
                Ok(_) => x.aviso = Some(Aviso::Fallo("el servidor no dio la sesion".into())),
                Err(red::Fallo::Bloqueada) => x.aviso = Some(Aviso::Bloqueada),
                // Sin red al entrar, con su codigo como los demas fallos
                // (Android 0.254: ningun fallo se calla).
                Err(red::Fallo::SinRed(e)) => {
                    let motivo = format!("{}: {e}", pindesk_licencia::fallo_de_google::SIN_RED);
                    tracing::info!("cuenta: sin red al entrar ({e})");
                    x.aviso = Some(Aviso::Fallo(motivo));
                }
                // Solo lo corta «Cancelar» (el `parar` de este intento):
                // lo acaba de pedir el usuario.
                Err(red::Fallo::Otro(e)) if e == "cancelado" => {}
                Err(e) => {
                    let motivo = e.mensaje();
                    tracing::warn!(
                        "cuenta: no se pudo entrar: {}",
                        pindesk_licencia::fallo_de_google::diagnostico(
                            &motivo,
                            env!("CARGO_PKG_VERSION")
                        )
                    );
                    x.aviso = Some(Aviso::Fallo(motivo));
                }
            }
        });
        avisar(despertar.as_ref());
    });
}

/// **Pide el codigo para entrar con `correo`**, en su hilo; `al_acabar`
/// recibe como fue (y despierta a quien espera). Sin servidor, no se pide.
pub fn pedir_codigo(direccion: &str, al_acabar: impl FnOnce(correo::Envio) + Send + 'static) {
    let direccion = correo::normalizar(direccion);
    if !configurado() {
        al_acabar(correo::Envio::Fallo {
            que: correo::FalloEnvio::SinCorreoEnElServidor,
            reenviar_en: None,
        });
        return;
    }
    en_su_hilo("cuenta-codigo", move || {
        al_acabar(red::pedir_codigo(&direccion))
    });
}

/// **Entra con el codigo del correo**, en su hilo: dentro, la sesion se
/// guarda igual que con Google; `al_acabar` recibe `Ok` o por que no.
pub fn entrar_con_codigo(
    direccion: &str,
    codigo: &str,
    al_acabar: impl FnOnce(Result<(), correo::FalloCodigo>) + Send + 'static,
) {
    let direccion = correo::normalizar(direccion);
    let codigo = correo::limpiar_codigo(codigo);
    if codigo.len() != 6 {
        al_acabar(Err(correo::FalloCodigo::SeisCifras));
        return;
    }
    if !configurado() {
        al_acabar(Err(correo::FalloCodigo::SinCorreoEnElServidor));
        return;
    }
    con(|x| {
        x.entrando = true;
        x.aviso = None;
    });
    en_su_hilo("cuenta-correo", move || {
        let r = red::entrar_con_codigo(&direccion, &codigo);
        let r = con(|x| {
            x.entrando = false;
            match r {
                Ok(r) if r.sesion.is_some() => {
                    x.nueva = r.nueva;
                    recibir(x, r);
                    tracing::info!("cuenta: dentro con el correo");
                    Ok(())
                }
                Ok(_) => Err(correo::FalloCodigo::Otro(200)),
                Err(correo::FalloCodigo::Bloqueada) => {
                    x.aviso = Some(Aviso::Bloqueada);
                    Err(correo::FalloCodigo::Bloqueada)
                }
                Err(e) => Err(e),
            }
        });
        NOVEDADES.fetch_add(1, Ordering::SeqCst);
        al_acabar(r);
    });
}

/// Corta una espera al navegador en curso.
pub fn cancelar_entrar() {
    if let Some(p) = PARAR.lock().unwrap_or_else(|e| e.into_inner()).take() {
        p.store(true, Ordering::SeqCst);
    }
}

/// **Pregunta al servidor** lo de ahora: con sesion, licencia, catalogo y
/// cupo; sin ella, solo el catalogo. Vuelve en seguida.
pub fn actualizar(despertar: Despertar) {
    if !configurado() || FICTICIA.load(Ordering::SeqCst) {
        return;
    }
    if con(|x| std::mem::replace(&mut x.actualizando, true)) {
        return;
    }
    avisar(despertar.as_ref());
    en_su_hilo("cuenta-actualizar", move || {
        preguntar();
        avisar(despertar.as_ref());
    });
}

/// Si la ultima respuesta es de hace mas de `segundos`, [`actualizar`].
pub fn actualizar_si_toca(segundos: i64, despertar: Despertar) {
    if con(|x| ahora_ms() - x.g.comprobado > segundos * 1000) {
        actualizar(despertar);
    }
}

/// **Al arrancar y cada 6 horas** (como `Cuenta.arrancar` de Android): lo
/// nuevo del servidor y si hay version nueva. Una sola vez por proceso. Sin
/// servidor, solo la version nueva (de las releases de GitHub, como Android
/// v0.179.0); sin servidor y sin actualizarse sola, nada.
pub fn vigilar(al_haber_version: Arc<dyn Fn(&pindesk_licencia::version::Nueva) + Send + Sync>) {
    static UNA: std::sync::Once = std::sync::Once::new();
    if !configurado() && !actualizacion::activa() {
        return;
    }
    UNA.call_once(|| {
        en_su_hilo("cuenta-vigilar", move || {
            // Que la app abra primero.
            std::thread::sleep(std::time::Duration::from_secs(3));
            loop {
                if configurado() && !con(|x| std::mem::replace(&mut x.actualizando, true)) {
                    preguntar();
                    NOVEDADES.fetch_add(1, Ordering::SeqCst);
                }
                if let Some(n) = actualizacion::mirar() {
                    al_haber_version(&n);
                }
                std::thread::sleep(std::time::Duration::from_secs(6 * 3600));
            }
        })
    });
}

/// Lo de [`actualizar`], ya en su hilo (con `actualizando` puesto).
fn preguntar() {
    let sesion = con(|x| x.g.sesion.clone()).filter(|s| !s.is_empty());
    let r = match &sesion {
        Some(s) => red::estado(s),
        None => red::catalogo().map(|c| Respuesta {
            catalogo: Some(c),
            ..Default::default()
        }),
    };
    let otra_vez = con(|x| {
        x.actualizando = false;
        match r {
            Ok(r) => {
                x.aviso = None;
                recibir(x, r);
                false
            }
            Err(red::Fallo::SinSesion) if sesion.is_some() => {
                // La sesion ya no vale (caduco o se cerro desde el panel):
                // fuera la sesion y la licencia, a gratis. Ningun dato del
                // usuario se toca.
                x.g = x.g.sin_cuenta();
                guardar(x);
                x.aviso = Some(Aviso::SesionCaducada);
                true
            }
            Err(red::Fallo::Bloqueada) => {
                x.aviso = Some(Aviso::Bloqueada);
                false
            }
            Err(red::Fallo::SinRed(e)) => {
                tracing::info!("cuenta: sin red ({e}); se sigue con lo guardado");
                x.aviso = Some(Aviso::SinRed);
                false
            }
            Err(e) => {
                tracing::warn!("cuenta: el servidor no contesto bien: {}", e.mensaje());
                x.aviso = Some(Aviso::Fallo(e.mensaje()));
                false
            }
        }
    });
    // Sin sesion, al menos el catalogo de ahora.
    if otra_vez && let Ok(c) = red::catalogo() {
        con(|x| {
            recibir(
                x,
                Respuesta {
                    catalogo: Some(c),
                    ..Default::default()
                },
            )
        });
    }
}

/// **Borrar la cuenta** (Android `c78f78af`, lo exigen las tiendas): en su
/// hilo, `DELETE /v1/cuenta` y, si se borro (o la sesion ya no valia), la
/// sesion fuera de este PC ([`salir`]). Lo guardado en el PC no se toca.
/// Sin sesion, ya no hay cuenta aqui: se sale y cuenta como borrada.
pub fn borrar_cuenta(al_acabar: impl FnOnce(borrar::Resultado) + Send + 'static) {
    let sesion = con(|x| x.g.sesion.clone()).filter(|s| !s.is_empty());
    en_su_hilo("cuenta-borrar", move || {
        let r = match sesion {
            None => borrar::Resultado::Borrada,
            Some(_) if !configurado() => borrar::Resultado::Error,
            Some(s) => red::borrar_cuenta(&s),
        };
        if r == borrar::Resultado::Borrada {
            salir();
            tracing::info!("cuenta: borrada en el servidor");
        } else {
            tracing::warn!(?r, "cuenta: no se pudo borrar");
        }
        al_acabar(r);
    });
}

/// La pagina publica para borrar la cuenta sin la app (`/borrar-cuenta`).
pub fn pagina_de_borrar() -> Option<String> {
    config::servidor().map(|s| format!("{s}{}", borrar::PAGINA))
}

/// **Salir de la cuenta** en este PC: se quitan la sesion, la cuenta y la
/// licencia (vuelve a lo gratis). No se toca ningun dato del usuario.
pub fn salir() {
    cancelar_entrar();
    con(|x| {
        x.g = x.g.sin_cuenta();
        x.nueva = false;
        x.aviso = None;
        guardar(x);
    });
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
}
