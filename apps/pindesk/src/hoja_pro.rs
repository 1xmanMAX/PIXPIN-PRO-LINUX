//! **La hoja «Función Pro» y la de entrar con la cuenta** (7-nov-2026,
//! docs/licencias.md), como `CuentaActivity.abrirParaPro` de Android.
//!
//! - [`exigir`]: lo que llama cada puerta de una funcion, por su id del
//!   catalogo (`pindesk_cuenta::ids`). Se puede usar: `true` y nada mas.
//!   Oculta: `false` y nada (ni se ve ni se ofrece). De Pro sin Pro: `false`
//!   y se abre la hoja: que es, «Como tener Pro» (si la compilacion trae la
//!   pagina), «Ya pague: actualizar» o «Entrar con Google» (las cuentas
//!   nuevas tienen 30 dias de Pro). En la edicion completa siempre `true`.
//!   Nunca se borra ni se esconde nada del usuario.
//! - [`entrar_al_arrancar`]: **entrar con Google es obligatorio** si la
//!   compilacion trae cuentas (`pindesk_cuenta::falta_entrar`, como Android
//!   0.184.0): antes de la bandeja, los atajos y el chat, la ventana de
//!   entrar, con «Entrar con Google» o «Salir de PinDesk». Hasta entrar no se
//!   abre nada.
//! - [`pedir_cuenta`]: lo mismo despues de salir de la cuenta (sin parar a
//!   nadie: el bucle de `main` no hace nada mas mientras falte entrar), y lo
//!   que pone al dia la cuenta y mira si hay version nueva.
//!
//! - **«Entrar con correo»** (Android v0.199.0, `PantallaDeEntrada`): sin
//!   Google, un codigo de 6 cifras al correo (`pindesk_cuenta::pedir_codigo`)
//!   y con el, dentro (`pindesk_cuenta::entrar_con_codigo`); la misma cuenta
//!   que con Google si el correo es el mismo. «Reenviar» con su cuenta atras
//!   y «Otro correo».
//!
//! **Como se ve** (15-nov-2026, el dueno: «luce pesimo»): una pantalla de
//! entrar de las de hoy, como la del movil. El logo, un titulo y una linea
//! amable; «Continuar con Google» (con su «G») como la accion principal y
//! «Continuar con correo» debajo, a lo ancho; el correo y los seis cuadros
//! del codigo **dentro de la misma ventana** (sin cajas de Windows aparte:
//! las cifras saltan solas, se pega el codigo o el correo entero, Intro
//! manda y Escape vuelve); un circulo que gira mientras se espera; y abajo
//! la politica de privacidad y «Salir de PinDesk». Tabulador con anillo de
//! foco, raton con encima/pulsado, y el estilo de la app (el de siempre o
//! Aurora de dia y de noche). Lo puro (medidas, colores, cuadros, foco) esta
//! en `pindesk_ui::entrar`; el pintado, en [`pintar`].
//!
//! Son ventanitas en su hilo; solo la del arranque espera a que se cierre.

#![forbid(unsafe_code)]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use fluent_bundle::FluentArgs;
use pindesk_cuenta::correo::{self, Envio, Espera, FalloCodigo, FalloEnvio};
use pindesk_cuenta::{Aviso, Plan};
use pindesk_geom::Punto;
use pindesk_render::{Pintor, Superficie};
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_store::Catalogo;
use pindesk_ui::entrar::{self as en, Paso};

use crate::caja_texto::{CajaLinea, PortapapelesWindows};
use crate::overlay::Recursos;
use crate::ventanita;

mod pintar;

/// Solo una hoja a la vez (pulsar dos puertas seguidas no abre dos).
static ABIERTA: AtomicBool = AtomicBool::new(false);

/// **La puerta de una funcion.** `true`: adelante. `false`: no se hace; si
/// es de Pro, la hoja «Función Pro» ya esta abierta explicando por que.
pub fn exigir(id: &'static str) -> bool {
    if pindesk_cuenta::puede(id) {
        return true;
    }
    if !pindesk_cuenta::ve(id) {
        // Oculta en el catalogo: no se ofrece nada (no deberia ni verse).
        tracing::info!(funcion = id, "funcion oculta en el catalogo: no se hace");
        return false;
    }
    tracing::info!(funcion = id, "funcion Pro sin licencia: se ofrece");
    ofrecer(id);
    false
}

/// Abre la hoja «Función Pro» de `id`, en su hilo.
pub fn ofrecer(id: &'static str) {
    abrir(Que::Pro(id));
}

/// **Al arrancar**: si hay que entrar con la cuenta, la ventana para hacerlo;
/// y, en su hilo, lo de ahora del servidor y si hay version nueva (al
/// arrancar y cada 6 horas; sin servidor, nada).
pub fn pedir_cuenta() {
    if pindesk_cuenta::falta_entrar() {
        abrir(Que::Entrar);
    }
    pindesk_cuenta::vigilar(Arc::new(avisar_version));
    // Los avisos del servidor (Android 0.278): de fondo, nunca antes de abrir.
    pindesk_cuenta::avisos::vigilar(
        crate::salida::idioma_actual().etiqueta().to_string(),
        Arc::new(ensenar_aviso),
    );
}

/// **Un aviso del servidor** (Android `Avisos.kt`), como notificacion de
/// Windows: pulsarla (o su boton) abre su enlace (`https://`) o, si es de
/// actualizar, de los ajustes o de la cuenta, Ajustes. Sale una vez.
///
/// **Los tres formatos de Android 0.278** (tarjeta arriba, panel grande una
/// vez, aviso abajo) son en el PC la misma notificacion: ya sale una vez y
/// se queda en el Centro de actividades; una ventana grande encima del
/// escritorio por un aviso molestaria mas que en el movil. La imagen va
/// dentro, grande (bajada de fondo a su cache; sin red, sin ella), y el
/// boton, con su texto del panel.
fn ensenar_aviso(a: &pindesk_cuenta::avisos::Aviso) {
    let pedido = pedido_de_aviso(a.accion.as_deref(), a.enlace.as_deref());
    let (titulo, texto) = if a.titulo.trim().is_empty() {
        (a.texto.clone(), String::new())
    } else {
        (a.titulo.clone(), a.texto.clone())
    };
    let botones = match (&a.boton, &pedido) {
        (Some(b), Some(p)) => vec![pindesk_shell::notificacion::Boton::nuevo(
            b.clone(),
            p.clone(),
        )],
        _ => Vec::new(),
    };
    let toast = pindesk_shell::notificacion::Toast {
        titulo,
        texto,
        imagen: pindesk_cuenta::avisos::imagen(a),
        al_pulsar: pedido,
        botones,
    };
    pindesk_shell::notificacion::mostrar_o(toast, |_| {});
}

/// **Lo que hace un aviso al pulsarlo** (su `accion`): un enlace `https://`
/// se abre; actualizar, los ajustes y la cuenta abren Ajustes; «novedades»
/// (abrir el aviso en grande) no hace falta: la notificacion ya lo dice
/// entero.
fn pedido_de_aviso(accion: Option<&str>, enlace: Option<&str>) -> Option<serde_json::Value> {
    match accion? {
        "enlace" => enlace
            .filter(|e| es_https(e))
            .map(|e| serde_json::Value::String(e.to_string())),
        "actualizar" | "ajustes" | "cuenta" => {
            Some(serde_json::json!({ "pindesk": 1, "accion": "ventana", "cual": "ajustes" }))
        }
        _ => None,
    }
}

/// Solo `https://` (lo mismo que mira el filtro de los avisos).
fn es_https(u: &str) -> bool {
    u.starts_with("https://") && u.len() > 8 && !u.chars().any(char::is_whitespace)
}

/// **La cuenta obligatoria al arrancar** (como `PantallaDeEntrada` de
/// Android): si falta entrar, la ventana de entrar y se ESPERA a que se
/// cierre. `true`: ya se entro (o no hacia falta) y PinDesk sigue
/// arrancando. `false`: se pulso «Salir de PinDesk» o se cerro la ventana
/// sin entrar; quien llama se va sin abrir nada mas.
pub fn entrar_al_arrancar() -> bool {
    if !pindesk_cuenta::falta_entrar() {
        return true;
    }
    tracing::info!("cuenta obligatoria: se pide entrar con Google antes de abrir nada");
    ABIERTA.store(true, Ordering::SeqCst);
    let hilo = std::thread::Builder::new()
        .name("hoja-entrar".into())
        .spawn(|| {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            if let Err(e) = crate::dispositivo_perdido::con_recursos("hoja entrar", |r| {
                hoja(r, Que::Entrar, true)
            }) {
                tracing::warn!(?e, "no se pudo abrir la ventana de entrar");
            }
        });
    match hilo {
        Ok(h) => {
            let _ = h.join();
        }
        Err(e) => tracing::warn!(?e, "no se pudo lanzar la ventana de entrar"),
    }
    ABIERTA.store(false, Ordering::SeqCst);
    let dentro = pindesk_cuenta::con_cuenta();
    tracing::info!(dentro, "cuenta obligatoria: ventana de entrar cerrada");
    dentro
}

/// **«Iniciar sesión»** (Ajustes › Cuenta y la barra del chat, Android
/// 0.278): la ventana de entrar de siempre, con Google y con el codigo por
/// correo, y «Ahora no». Entrar es opcional: cerrarla no cierra nada. Sin
/// servidor en la compilacion no hay a donde entrar y no se abre (quien
/// llama ya no ensena el boton): nunca una ventana de «no disponible».
pub fn iniciar_sesion() {
    if !pindesk_cuenta::configurado() {
        tracing::info!("iniciar sesion: esta compilacion no trae servidor; no se abre nada");
        return;
    }
    abrir(Que::Entrar);
}

/// Mientras falta entrar (salio de la cuenta con PinDesk abierta): lo que
/// se pida se queda sin hacer y sale otra vez la ventana de entrar.
pub fn pedir_entrar_otra_vez() {
    if pindesk_cuenta::falta_entrar() {
        abrir(Que::Entrar);
    }
}

/// Una version nueva: la notificacion de Windows (pulsarla abre Ajustes).
fn avisar_version(n: &pindesk_cuenta::actualizacion::Nueva) {
    let t = Catalogo::nuevo(crate::salida::idioma_actual());
    let mut a = FluentArgs::new();
    a.set("version", n.version.clone());
    let toast = pindesk_shell::notificacion::Toast {
        titulo: t.t_args("notif-version-titulo", &a),
        texto: t.t("notif-version-texto"),
        imagen: None,
        al_pulsar: Some(
            serde_json::json!({ "pindesk": 1, "accion": "ventana", "cual": "ajustes" }),
        ),
        botones: Vec::new(),
    };
    pindesk_shell::notificacion::mostrar_o(toast, |_| {});
}

/// La clave del nombre de una funcion en el catalogo de idiomas (`.` no
/// vale en una clave de Fluent: va como `-`).
pub fn clave_de(id: &str) -> String {
    format!("pro-f-{}", id.replace('.', "-"))
}

/// **El nombre de una funcion** para ensenarlo: el traducido si lo hay; si
/// no, el que le puso el panel; si no, su id.
pub fn nombre_de(id: &str, t: &Catalogo) -> String {
    let clave = clave_de(id);
    if t.traducida(&clave) {
        return t.t(&clave);
    }
    pindesk_cuenta::nombre(id).unwrap_or_else(|| id.to_string())
}

/// El aviso corto de una funcion Pro (para un chat o una barra).
pub fn aviso_corto(id: &str, t: &Catalogo) -> String {
    let mut a = FluentArgs::new();
    a.set("funcion", nombre_de(id, t));
    t.t_args("pro-aviso-corto", &a)
}

/// El nombre de un plan para ensenarlo.
pub fn nombre_del_plan(plan: Plan, t: &Catalogo) -> String {
    match plan {
        Plan::Gratis => t.t("pro-plan-gratis"),
        Plan::Prueba => t.t("pro-plan-prueba"),
        Plan::Pro => t.t("pro-plan-pro"),
    }
}

/// «Como tener Pro»: la pagina en el idioma de la app.
pub fn abrir_pagina_pro() {
    let idioma = crate::salida::idioma_actual();
    if let Err(e) = pindesk_cuenta::abrir_pagina_pro(idioma.codigo()) {
        tracing::warn!("cuenta: {e}");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Que {
    Pro(&'static str),
    Entrar,
}

/// Lo que se pulsa (o se enfoca con el tabulador).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Accion {
    ComoTener,
    YaPague,
    /// «Continuar con Google».
    Entrar,
    /// Dejar de esperar al navegador.
    CancelarGoogle,
    Cerrar,
    SalirDePinDesk,
    /// «Continuar con correo»: el paso de escribir el correo.
    Correo,
    /// La caja del correo (enfocarla).
    Campo,
    /// «Enviar código».
    EnviarCorreo,
    /// Los seis cuadros, como un solo sitio del tabulador.
    Codigo,
    /// Un clic en el cuadro `n` del codigo.
    Cuadro(u8),
    /// «Entrar» con el codigo escrito.
    EntrarCodigo,
    Reenviar,
    OtroCorreo,
    /// «← Volver» (y Escape).
    Volver,
    /// La politica de privacidad.
    Politica,
}

/// Lo que se esta haciendo con el servidor en «Entrar con correo».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ocupa {
    /// Mandando el codigo (o otro).
    Mandando,
    /// Comprobando el codigo escrito.
    Comprobando,
}

/// **Por donde va «Entrar con correo»** (Android `EntradaPorCorreo.Formulario`).
#[derive(Debug, Clone, PartialEq)]
struct FormCorreo {
    direccion: String,
    /// Ya se mando el codigo: toca escribirlo.
    con_codigo: bool,
    /// Desde cuando se puede pedir otro.
    reenviar_desde: Instant,
}

impl FormCorreo {
    fn segundos_para_reenviar(&self, ahora: Instant) -> u32 {
        self.reenviar_desde
            .saturating_duration_since(ahora)
            .as_millis()
            .div_ceil(1000) as u32
    }
}

/// Lo que llega de otro hilo: lo que contesto el servidor.
enum Llegado {
    Envio(Envio),
    Entrada(Result<(), FalloCodigo>),
}

/// «42 s», «12 min», «3 h».
fn texto_de_espera(segundos: u32, t: &Catalogo) -> String {
    let (clave, n) = match correo::espera(segundos) {
        Espera::Segundos(n) => ("cuenta-correo-s", n),
        Espera::Minutos(n) => ("cuenta-correo-min", n),
        Espera::Horas(n) => ("cuenta-correo-h", n),
    };
    let mut a = FluentArgs::new();
    a.set("n", n);
    t.t_args(clave, &a)
}

/// Lo que se dice de un codigo que no se mando.
fn texto_de_envio(f: &FalloEnvio, reenviar_en: Option<u32>, t: &Catalogo) -> String {
    match f {
        FalloEnvio::SinCorreoEnElServidor => t.t("cuenta-correo-sin-servidor"),
        FalloEnvio::NoValido => t.t("cuenta-correo-mal-correo"),
        FalloEnvio::Espera => {
            let mut a = FluentArgs::new();
            a.set("espera", texto_de_espera(reenviar_en.unwrap_or(60), t));
            t.t_args("cuenta-correo-ya-mandado", &a)
        }
        FalloEnvio::Demasiados => t.t("cuenta-correo-demasiados"),
        FalloEnvio::NoSalio => t.t("cuenta-correo-no-salio"),
        FalloEnvio::SinRed => t.t("cuenta-correo-sin-red"),
        FalloEnvio::Otro(c) => {
            let mut a = FluentArgs::new();
            a.set("codigo", *c);
            t.t_args("cuenta-correo-otro-http", &a)
        }
    }
}

/// Lo que se dice de un codigo que no entro.
fn texto_de_fallo(f: &FalloCodigo, t: &Catalogo) -> String {
    match f {
        FalloCodigo::SinCorreoEnElServidor => t.t("cuenta-correo-sin-servidor"),
        FalloCodigo::Incorrecto { quedan: Some(1) } => t.t("cuenta-correo-queda-uno"),
        FalloCodigo::Incorrecto { quedan: Some(n) } => {
            let mut a = FluentArgs::new();
            a.set("n", *n);
            t.t_args("cuenta-correo-quedan", &a)
        }
        FalloCodigo::Incorrecto { quedan: None } => t.t("cuenta-correo-incorrecto"),
        FalloCodigo::Caducado => t.t("cuenta-correo-caducado"),
        FalloCodigo::DemasiadosFallos => t.t("cuenta-correo-muchos-fallos"),
        FalloCodigo::Demasiados => t.t("cuenta-correo-demasiados"),
        FalloCodigo::SeisCifras => t.t("cuenta-correo-seis"),
        FalloCodigo::Bloqueada => t.t("cuenta-bloqueada"),
        FalloCodigo::SinRed => t.t("cuenta-correo-sin-red"),
        FalloCodigo::Otro(c) => {
            let mut a = FluentArgs::new();
            a.set("codigo", *c);
            t.t_args("cuenta-correo-otro-http", &a)
        }
    }
}

/// Pide el codigo para `direccion`; lo que conteste llega por `buzon`.
fn mandar_codigo(
    direccion: &str,
    buzon: &Arc<Mutex<Vec<Llegado>>>,
    despertar: &Arc<dyn Fn() + Send + Sync>,
) {
    let (b, d) = (buzon.clone(), despertar.clone());
    pindesk_cuenta::pedir_codigo(direccion, move |r| {
        b.lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(Llegado::Envio(r));
        d();
    });
}

fn abrir(que: Que) {
    if ABIERTA.swap(true, Ordering::SeqCst) {
        return;
    }
    let lanzado = std::thread::Builder::new()
        .name("hoja-pro".into())
        .spawn(move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            if let Err(e) =
                crate::dispositivo_perdido::con_recursos("hoja pro", |r| hoja(r, que, false))
            {
                tracing::warn!(?e, "no se pudo abrir la hoja Pro");
            }
            ABIERTA.store(false, Ordering::SeqCst);
            // Si se entro, el chat cambia «Iniciar sesión» por la cuenta.
            crate::ventana_chat::avisar_de_la_sincronizacion();
        });
    if lanzado.is_err() {
        ABIERTA.store(false, Ordering::SeqCst);
    }
}

/// Lo que dice la linea de lo que paso con Google o con «Ya pagué».
#[derive(Debug, Clone, PartialEq, Eq)]
enum Linea {
    Nada,
    Comprobando,
    Listo,
    SigueSin,
    SinRed,
    /// El servidor no contesta: PinDesk sigue sin cuenta (Android 0.278).
    ServidorCaido,
    Esperando,
    Bloqueada,
    Fallo(String),
}

const VK_TAB: u32 = 0x09;
const VK_RETROCESO: u32 = 0x08;
const VK_ENTRAR: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_ESPACIO: u32 = 0x20;
const VK_FIN: u32 = 0x23;
const VK_INICIO: u32 = 0x24;
const VK_IZQUIERDA: u32 = 0x25;
const VK_DERECHA: u32 = 0x27;
const VK_SUPR: u32 = 0x2E;
const VK_V: u32 = 0x56;

/// **La hoja entre vuelta y vuelta**: por donde va, lo escrito, el foco y lo
/// que se espera del servidor o del navegador.
struct Hoja<'a> {
    que: Que,
    t: &'a Catalogo,
    al_arrancar: bool,
    /// Cerrar sin entrar es salir de PinDesk.
    obligatoria: bool,
    buzon: Arc<Mutex<Vec<Llegado>>>,
    despertar: Arc<dyn Fn() + Send + Sync>,
    paso: Paso,
    linea: Linea,
    form: Option<FormCorreo>,
    caja: CajaLinea,
    codigo: en::Codigo,
    error: Option<String>,
    foco: Option<Accion>,
    foco_visible: bool,
    pulsado: Option<Accion>,
    ocupado: Option<Ocupa>,
    /// Esperando a Google o a «Ya pagué».
    esperando: bool,
    cerrar_en: Option<Instant>,
    vivo: bool,
}

impl Hoja<'_> {
    fn vista(&self, ahora: Instant, ms: u64) -> pintar::Vista<'_> {
        pintar::Vista {
            que: self.que,
            paso: self.paso,
            linea: &self.linea,
            form: self.form.as_ref(),
            caja: &self.caja,
            codigo: &self.codigo,
            error: self.error.as_deref(),
            foco: self.foco,
            foco_visible: self.foco_visible,
            pulsado: self.pulsado,
            ocupado: self.ocupado,
            esperando: self.esperando,
            t: self.t,
            ahora,
            ms,
        }
    }

    /// Al paso del correo, con la rayita en la caja (y lo escrito elegido si
    /// se vuelve para cambiarlo).
    fn al_correo(&mut self, elegir: bool) {
        self.paso = Paso::Correo;
        self.error = None;
        self.codigo.vaciar();
        self.foco = Some(Accion::Campo);
        if elegir {
            self.caja.elegir_todo();
        } else {
            self.caja.al_final();
        }
    }

    /// **Hace lo pulsado.**
    fn hacer(&mut self, a: Accion) {
        let libre = self.ocupado.is_none();
        match a {
            Accion::Cerrar => self.vivo = false,
            Accion::SalirDePinDesk => {
                pindesk_cuenta::cancelar_entrar();
                if !self.al_arrancar {
                    pindesk_shell::mensajero::pedir_ventana_principal(
                        pindesk_store::comandos::Comando::Salir.id(),
                    );
                }
                self.vivo = false;
            }
            Accion::ComoTener => abrir_pagina_pro(),
            Accion::YaPague if !self.esperando => {
                self.linea = Linea::Comprobando;
                self.esperando = true;
                pindesk_cuenta::actualizar(self.despertar.clone());
            }
            Accion::Entrar if !self.esperando => {
                self.linea = Linea::Esperando;
                self.esperando = true;
                pindesk_cuenta::entrar(self.despertar.clone());
            }
            Accion::CancelarGoogle => {
                pindesk_cuenta::cancelar_entrar();
                self.esperando = false;
                self.linea = Linea::Nada;
            }
            Accion::Correo if libre => {
                // Lo de Google, si se esperaba, se corta (como antes).
                pindesk_cuenta::cancelar_entrar();
                if self.esperando {
                    self.esperando = false;
                    self.linea = Linea::Nada;
                }
                self.al_correo(false);
            }
            Accion::OtroCorreo if libre => {
                self.form = None;
                self.al_correo(true);
            }
            Accion::Volver => match en::atras(self.paso) {
                Some(Paso::Correo) if libre => {
                    self.form = None;
                    self.al_correo(true);
                }
                Some(Paso::Inicio) => {
                    // Si el codigo se estaba mandando, lo que conteste ya no
                    // es de nadie (sin `form` no se mira).
                    self.paso = Paso::Inicio;
                    self.form = None;
                    self.error = None;
                    self.codigo.vaciar();
                    self.foco = None;
                }
                _ => {}
            },
            Accion::Campo => self.foco = Some(Accion::Campo),
            Accion::Codigo => self.foco = Some(Accion::Codigo),
            Accion::Cuadro(i) => {
                self.codigo.ir_a(i as usize);
                self.foco = Some(Accion::Codigo);
            }
            Accion::EnviarCorreo if libre => {
                let d = correo::normalizar(&self.caja);
                if correo::valido(&d) {
                    self.ocupado = Some(Ocupa::Mandando);
                    self.error = None;
                    mandar_codigo(&d, &self.buzon, &self.despertar);
                    self.form = Some(FormCorreo {
                        direccion: d,
                        con_codigo: false,
                        reenviar_desde: Instant::now(),
                    });
                } else {
                    self.error = Some(self.t.t("cuenta-correo-no-valido"));
                    self.foco = Some(Accion::Campo);
                }
            }
            Accion::Reenviar if libre => {
                if let Some(f) = self
                    .form
                    .as_ref()
                    .filter(|f| f.segundos_para_reenviar(Instant::now()) == 0)
                {
                    self.ocupado = Some(Ocupa::Mandando);
                    self.error = None;
                    mandar_codigo(&f.direccion, &self.buzon, &self.despertar);
                }
            }
            Accion::EntrarCodigo if libre => match (self.codigo.completo(), &self.form) {
                (Some(codigo), Some(f)) => {
                    self.ocupado = Some(Ocupa::Comprobando);
                    self.error = None;
                    let (b, d) = (self.buzon.clone(), self.despertar.clone());
                    pindesk_cuenta::entrar_con_codigo(&f.direccion, codigo, move |r| {
                        b.lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .push(Llegado::Entrada(r));
                        d();
                    });
                }
                _ => {
                    self.error = Some(self.t.t("cuenta-correo-seis"));
                    self.foco = Some(Accion::Codigo);
                }
            },
            Accion::Politica => {
                if let Err(e) = crate::privacidad::abrir_politica() {
                    tracing::warn!(?e, "no se pudo abrir la politica de privacidad");
                }
            }
            _ => {}
        }
    }

    /// **Lo que contesto el servidor** en «Entrar con correo».
    fn llegado(&mut self, l: Llegado) {
        match l {
            Llegado::Envio(r) => {
                self.ocupado = None;
                // Sin `form`, se volvio atras mientras se mandaba.
                let Some(f) = self.form.as_mut() else {
                    return;
                };
                if let Some(s) = r.reenviar_en() {
                    f.reenviar_desde = Instant::now() + Duration::from_secs(s as u64);
                }
                f.con_codigo |= r.a_escribir_el_codigo();
                let al_codigo = f.con_codigo;
                self.error = match &r {
                    Envio::Enviado { .. } => None,
                    Envio::Fallo { que, reenviar_en } => {
                        Some(texto_de_envio(que, *reenviar_en, self.t))
                    }
                };
                if al_codigo && self.paso != Paso::Codigo {
                    self.paso = Paso::Codigo;
                    self.codigo.vaciar();
                    self.foco = Some(Accion::Codigo);
                }
            }
            Llegado::Entrada(Ok(())) => {
                self.ocupado = None;
                self.linea = Linea::Listo;
                self.cerrar_en = Some(Instant::now() + Duration::from_millis(1200));
            }
            Llegado::Entrada(Err(e)) => {
                self.ocupado = None;
                if e.pedir_otro()
                    && let Some(f) = self.form.as_mut()
                {
                    f.reenviar_desde = Instant::now();
                }
                self.error = Some(texto_de_fallo(&e, self.t));
                self.codigo.vaciar();
                self.foco = Some(Accion::Codigo);
            }
        }
    }

    /// Las seis cifras ya estan: se manda solo.
    fn codigo_lleno(&self) -> Option<Accion> {
        (self.codigo.completo().is_some() && self.ocupado.is_none()).then_some(Accion::EntrarCodigo)
    }

    /// **Una tecla.** Devuelve lo que haya que hacer.
    fn tecla(&mut self, vk: u32, shift: bool, ctrl: bool, z: &pintar::Zonas) -> Option<Accion> {
        match vk {
            VK_TAB => {
                let i = self.foco.and_then(|f| z.orden.iter().position(|a| *a == f));
                self.foco = en::foco_siguiente(z.orden.len(), i, shift).map(|i| z.orden[i]);
                self.foco_visible = true;
                return None;
            }
            VK_ESCAPE => {
                return if en::atras(self.paso).is_some() {
                    Some(Accion::Volver)
                } else if self.esperando && self.linea == Linea::Esperando {
                    Some(Accion::CancelarGoogle)
                } else if matches!(self.que, Que::Pro(_)) || !self.obligatoria {
                    Some(Accion::Cerrar)
                } else {
                    None
                };
            }
            VK_ENTRAR => {
                return match (self.foco, self.paso) {
                    (Some(Accion::Campo), _) | (None, Paso::Correo) => Some(Accion::EnviarCorreo),
                    (Some(Accion::Codigo), _) | (None, Paso::Codigo) => Some(Accion::EntrarCodigo),
                    (Some(a), _) => Some(a),
                    (None, Paso::Inicio) => z.principal,
                };
            }
            VK_ESPACIO if !matches!(self.foco, None | Some(Accion::Campo | Accion::Codigo)) => {
                return self.foco;
            }
            _ => {}
        }
        match self.paso {
            Paso::Correo
                if matches!(self.foco, None | Some(Accion::Campo))
                    && CajaLinea::es_suya(vk, shift, ctrl) =>
            {
                self.foco = Some(Accion::Campo);
                if self
                    .caja
                    .tecla(vk, shift, ctrl, &mut PortapapelesWindows)
                    .cambio()
                {
                    self.error = None;
                }
                None
            }
            Paso::Codigo if matches!(self.foco, None | Some(Accion::Codigo)) => {
                self.foco = Some(Accion::Codigo);
                let cambio = match vk {
                    VK_RETROCESO => self.codigo.borrar_atras(),
                    VK_SUPR => self.codigo.borrar_delante(),
                    VK_IZQUIERDA => self.codigo.izquierda(),
                    VK_DERECHA => self.codigo.derecha(),
                    VK_INICIO => {
                        self.codigo.inicio();
                        true
                    }
                    VK_FIN => {
                        self.codigo.fin();
                        true
                    }
                    VK_V if ctrl => {
                        // Pegar: el codigo, o el correo entero con el dentro.
                        match pindesk_codec::leer() {
                            Some(pindesk_codec::ContenidoPortapapeles::Texto(t)) => {
                                let limpio = correo::limpiar_codigo(&t);
                                let hecho = self.codigo.pegar(&t, &limpio);
                                if hecho {
                                    self.error = None;
                                    return self.codigo_lleno();
                                }
                                false
                            }
                            _ => false,
                        }
                    }
                    _ => false,
                };
                if cambio && matches!(vk, VK_RETROCESO | VK_SUPR) {
                    self.error = None;
                }
                None
            }
            _ => None,
        }
    }

    /// **Una letra escrita** (`WM_CHAR`).
    fn caracter(&mut self, ch: char) -> Option<Accion> {
        if ch.is_control() {
            return None;
        }
        match self.paso {
            Paso::Correo if matches!(self.foco, None | Some(Accion::Campo)) => {
                self.foco = Some(Accion::Campo);
                if self.caja.caracter(ch) {
                    self.error = None;
                }
                None
            }
            // Una cifra va a los cuadros este donde este el foco.
            Paso::Codigo if ch.is_ascii_digit() && self.ocupado.is_none() => {
                self.foco = Some(Accion::Codigo);
                if self.codigo.escribir(ch) {
                    self.error = None;
                    return self.codigo_lleno();
                }
                None
            }
            _ => None,
        }
    }
}

/// `al_arrancar`: la ventana de entrar de [`entrar_al_arrancar`] (todavia no
/// hay ventana principal: «Salir de PinDesk» solo la cierra y quien espera
/// se va).
fn hoja(recursos: &Recursos, que: Que, al_arrancar: bool) -> Result<()> {
    let idioma = crate::salida::idioma_actual();
    let t = Catalogo::nuevo(idioma);
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let monitor = pindesk_shell::pantalla_de::monitor_de_la_ventana_activa()
        .and_then(|r| monitores.monitores().iter().find(|m| m.area == r))
        .or_else(|| monitores.principal())
        .context("sin monitor")?
        .to_owned();
    let escala = monitor.escala_por_cien as f32 / 100.0;
    let mut marco = ventanita::centrado(
        monitor.area_trabajo,
        en::ANCHO,
        en::ALTO,
        monitor.escala_por_cien,
    );
    let titulo = match que {
        Que::Pro(_) => t.t("pro-titulo"),
        Que::Entrar => t.t("entrar-titulo"),
    };
    let ventana = VentanaOverlay::nueva_normal(marco, &titulo).context("sin ventana")?;
    ventana.redondear_esquinas();
    let motor = recursos.motor();
    let superficie = Superficie::nueva(
        &motor,
        &recursos.d3d(),
        ventana.handle(),
        marco.ancho,
        marco.alto,
    )
    .context("sin superficie")?;
    ventana.mostrar();
    ventana.enfocar();

    let novedades = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let hwnd = ventana.handle().0 as isize;
    let n2 = novedades.clone();
    let despertar: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        n2.fetch_add(1, Ordering::SeqCst);
        pindesk_shell::overlay::despertar(hwnd);
    });
    let mut h = Hoja {
        que,
        t: &t,
        al_arrancar,
        obligatoria: al_arrancar || pindesk_cuenta::falta_entrar(),
        buzon: Arc::new(Mutex::new(Vec::new())),
        despertar,
        paso: Paso::Inicio,
        linea: Linea::Nada,
        form: None,
        caja: CajaLinea::nueva().con_maximo(254),
        codigo: en::Codigo::nuevo(),
        error: None,
        foco: None,
        foco_visible: false,
        pulsado: None,
        ocupado: None,
        esperando: false,
        cerrar_en: None,
        vivo: true,
    };
    let mut zonas = pintar::Zonas::default();
    let origen = Instant::now();
    let mut reloj = Instant::now();
    let mut repintar = true;
    while h.vivo {
        pindesk_shell::overlay::bombear_pendientes();
        ventana.seguir_sitio(&mut marco);
        let local = |p: Punto| Punto {
            x: p.x - marco.x,
            y: p.y - marco.y,
        };
        for (w, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if w != ventana.handle() {
                continue;
            }
            repintar = true;
            let accion = match ev {
                EventoOverlay::Cerrar => Some(match que {
                    // Con la cuenta obligatoria, cerrar sin entrar es salir
                    // (abierta desde Ajustes para entrar con el correo, no).
                    Que::Entrar if h.obligatoria => Accion::SalirDePinDesk,
                    _ => Accion::Cerrar,
                }),
                EventoOverlay::Tecla {
                    vk, shift, ctrl, ..
                } => h.tecla(vk, shift, ctrl, &zonas),
                EventoOverlay::Caracter(ch) => h.caracter(ch),
                EventoOverlay::RatonMovido(p) => {
                    let l = local(p);
                    zonas.botones.raton = (l.x as f32, l.y as f32);
                    h.caja.arrastrar(l);
                    None
                }
                EventoOverlay::BotonPulsado(p) => {
                    let l = local(p);
                    zonas.botones.raton = (l.x as f32, l.y as f32);
                    h.foco_visible = false;
                    h.pulsado = None;
                    let shift = pindesk_shell::entrada::modificadores_pulsados().shift;
                    if h.paso == Paso::Correo && h.caja.pulsar(l, shift, Instant::now()) {
                        h.foco = Some(Accion::Campo);
                        ventana.capturar_raton();
                        None
                    } else {
                        match zonas.botones.bajo_el_raton() {
                            // La caja y los cuadros se toman al pulsar.
                            Some(a @ (Accion::Campo | Accion::Cuadro(_))) => Some(a),
                            Some(a) => {
                                // Los botones, al soltar encima (y se ven
                                // hundidos mientras).
                                h.pulsado = Some(a);
                                h.foco = Some(a);
                                ventana.capturar_raton();
                                None
                            }
                            None => None,
                        }
                    }
                }
                EventoOverlay::BotonSoltado(p) => {
                    let l = local(p);
                    zonas.botones.raton = (l.x as f32, l.y as f32);
                    if h.caja.soltar_raton() | h.pulsado.is_some() {
                        ventana.soltar_raton();
                    }
                    h.pulsado
                        .take()
                        .filter(|a| zonas.botones.bajo_el_raton() == Some(*a))
                }
                _ => None,
            };
            if let Some(a) = accion {
                h.hacer(a);
            }
        }
        // Lo que llego del servidor.
        let llegados: Vec<Llegado> =
            std::mem::take(&mut *h.buzon.lock().unwrap_or_else(|e| e.into_inner()));
        for l in llegados {
            repintar = true;
            h.llegado(l);
        }
        // La cuenta atras de «Reenviar», una vez por segundo.
        if h.paso == Paso::Codigo && reloj.elapsed() >= Duration::from_secs(1) {
            reloj = Instant::now();
            repintar = true;
        }
        if !h.vivo {
            break;
        }
        // Lo que contesto el servidor (o el navegador).
        if h.esperando && novedades.swap(0, Ordering::SeqCst) > 0 {
            let f = pindesk_cuenta::ficha();
            if !f.entrando && !f.actualizando {
                h.esperando = false;
                repintar = true;
                h.linea = match (que, &f.aviso) {
                    (_, Some(Aviso::Bloqueada)) => Linea::Bloqueada,
                    (Que::Entrar, _) if pindesk_cuenta::con_cuenta() => {
                        h.cerrar_en = Some(Instant::now() + Duration::from_millis(1200));
                        Linea::Listo
                    }
                    (Que::Pro(id), _) if pindesk_cuenta::puede(id) => {
                        h.cerrar_en = Some(Instant::now() + Duration::from_millis(1500));
                        Linea::Listo
                    }
                    (_, Some(Aviso::SinRed)) => Linea::SinRed,
                    (_, Some(Aviso::ServidorNoDisponible)) => Linea::ServidorCaido,
                    (_, Some(Aviso::Fallo(e))) => Linea::Fallo(e.clone()),
                    (_, Some(Aviso::SesionCaducada)) => {
                        Linea::Fallo(t.t("ajustes2-cuenta-sesion-caducada"))
                    }
                    (Que::Entrar, _) => Linea::Nada,
                    (Que::Pro(_), _) if pindesk_cuenta::con_cuenta() => Linea::SigueSin,
                    (Que::Pro(_), _) => Linea::Nada,
                };
            }
        }
        if h.cerrar_en.is_some_and(|c| Instant::now() >= c) {
            break;
        }
        // El circulo que gira y la rayita que parpadea se repintan solos.
        let rayita = h.paso != Paso::Inicio;
        if zonas.anima || rayita {
            repintar = true;
        }
        if repintar {
            let ahora = Instant::now();
            let ms = origen.elapsed().as_millis() as u64;
            if let Ok(d) = superficie.empezar(&motor) {
                let vista = h.vista(ahora, ms);
                let _ = motor.dibujar(&d, |p: &Pintor| {
                    pintar::pintar(
                        p,
                        &vista,
                        &mut zonas,
                        marco.ancho as f32,
                        marco.alto as f32,
                        escala,
                    )
                });
                let _ = superficie.presentar();
            }
            // El foco que ya no esta en la pantalla (otro paso) se suelta.
            if let Some(f) = h.foco
                && !zonas.orden.contains(&f)
                && !matches!(f, Accion::Cuadro(_))
            {
                h.foco = None;
            }
            if h.paso == Paso::Correo
                && let Some(sitio) = h.caja.sitio_ime()
            {
                ventana.poner_posicion_ime(sitio);
            }
            ventanita::arrastre_por_arriba(
                &ventana,
                marco.ancho,
                en::FRANJA_ARRASTRE * escala,
                &zonas.botones,
            );
            repintar = false;
        }
        pindesk_shell::overlay::esperar_eventos(Some(if zonas.anima {
            33
        } else if rayita || h.esperando || h.ocupado.is_some() || h.cerrar_en.is_some() {
            150
        } else {
            500
        }));
    }
    if que == Que::Entrar && !pindesk_cuenta::con_cuenta() {
        pindesk_cuenta::cancelar_entrar();
    }
    Ok(())
}

/// Lo que se explica en la hoja de una funcion de Pro, como Android: sin
/// cuenta, los 30 dias de prueba; con ella, que la prueba termino (lo suyo
/// sigue siendo suyo) o que es de Pro.
fn explicacion(id: &str, t: &Catalogo) -> String {
    let f = pindesk_cuenta::ficha();
    let mut s = if !pindesk_cuenta::con_cuenta() {
        t.t("pro-explica-entrar")
    } else if f.licencia.is_none() {
        // Una semana sin hablar con el servidor: la licencia ya no vale.
        t.t("pro-sin-comprobar")
    } else {
        t.t("pro-prueba-terminada")
    };
    if let Some(aviso) = pindesk_cuenta::aviso_de(id) {
        s = format!("{aviso}\n\n{s}");
    }
    format!("{s}\n\n{}", t.t("pro-explica"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_id_de_windows_tiene_su_nombre_en_los_14_idiomas() {
        for idioma in pindesk_store::Idioma::TODOS {
            let t = Catalogo::nuevo(idioma);
            for id in crate::funciones_del_catalogo::CON_PUERTA {
                assert!(
                    t.traducida(&clave_de(id)),
                    "falta {} en {idioma:?}",
                    clave_de(id)
                );
            }
        }
    }

    #[test]
    fn lo_de_entrar_con_correo_se_dice_en_cada_idioma() {
        for idioma in pindesk_store::Idioma::TODOS {
            let t = Catalogo::nuevo(idioma);
            for s in [
                texto_de_espera(42, &t),
                texto_de_espera(12 * 60, &t),
                texto_de_envio(&FalloEnvio::Espera, Some(30), &t),
                texto_de_envio(&FalloEnvio::Otro(500), None, &t),
                texto_de_fallo(&FalloCodigo::Incorrecto { quedan: Some(3) }, &t),
                texto_de_fallo(&FalloCodigo::Caducado, &t),
            ] {
                assert!(
                    !s.is_empty() && !s.contains("cuenta-correo"),
                    "{idioma:?}: {s}"
                );
            }
        }
        let t = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        assert!(texto_de_espera(42, &t).contains("42"));
        assert!(texto_de_fallo(&FalloCodigo::Incorrecto { quedan: Some(3) }, &t).contains('3'));
        // La cuenta atras de «Reenviar», hacia arriba y nunca negativa.
        let f = FormCorreo {
            direccion: "ana@correo.com".into(),
            con_codigo: true,
            reenviar_desde: Instant::now() + Duration::from_millis(1500),
        };
        assert_eq!(f.segundos_para_reenviar(Instant::now()), 2);
        assert_eq!(
            f.segundos_para_reenviar(Instant::now() + Duration::from_secs(5)),
            0
        );
    }

    #[test]
    fn lo_que_hace_cada_aviso_al_pulsarlo() {
        assert_eq!(
            pedido_de_aviso(Some("enlace"), Some("https://example.com")),
            Some(serde_json::Value::String("https://example.com".into()))
        );
        assert_eq!(pedido_de_aviso(Some("enlace"), Some("http://x")), None);
        assert_eq!(pedido_de_aviso(Some("novedades"), None), None);
        assert_eq!(pedido_de_aviso(None, Some("https://example.com")), None);
        for a in ["actualizar", "ajustes", "cuenta"] {
            assert!(pedido_de_aviso(Some(a), None).is_some(), "{a}");
        }
    }

    #[test]
    fn la_clave_cambia_los_puntos() {
        assert_eq!(clave_de("planos.cad"), "pro-f-planos-cad");
        assert_eq!(clave_de("asistente"), "pro-f-asistente");
    }
}
