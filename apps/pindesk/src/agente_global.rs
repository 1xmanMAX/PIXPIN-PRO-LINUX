//! **El agente en todas las pantallas** (Android `f0629e03` y `a27c0c5a`,
//! 13/14-nov-2026; el dueno: «como el navegador Comet, que tiene un agente
//! abajo que se puede ejecutar en cualquier parte: le digo "abre las tareas" y
//! abre Tareas; estoy en un lienzo, le digo "inserta una tabla" y la
//! inserta»).
//!
//! **La pildora** (Android `283391f6`, `e09d3635`, `d88a4744` y
//! `d7efdc36`, 14-nov-2026): en el PC las «pantallas» son ventanas sueltas y
//! lo de delante puede no ser PinDesk, asi que es **una pildora vertical,
//! estrecha y alargada, siempre encima, fija abajo a la izquierda del monitor
//! del raton** (como el agente de Comet en vertical, [`pildora`]). Se abre con
//! su atajo (el comando «Agente en todas las pantallas», sin atajo de
//! fabrica, como casi todo) o desde la bandeja.
//!
//! - **Arriba, encender o apagar el agente** (Android 0.241): apagado, un aro
//!   tenue; encendido, un disco del color de la app. Apagarlo deja de oir y
//!   de hablar y cancela lo que estuviera pidiendo (el modelo deja de
//!   escribir y lo que quedaba no se hace). **Mantenerlo** para solo la
//!   respuesta de ahora (lo que hacia antes al tocarlo). La pildora se
//!   cierra con Esc.
//! - **En medio, «…»**: la hoja, a su derecha, con lo ultimo que dijo, lo que
//!   hace, el «Sí / No» de lo que borra o envia y la caja de escribir con el
//!   microfono de una frase (mantener para hablar) y enviar. Escribir con la
//!   pildora delante tambien la abre.
//! - **Abajo, solo el microfono** (Android 0.241): abierto (con el agente
//!   encendido, **la conversacion seguida**: cada frase acabada va sola) o
//!   silenciado (rojo, tachado); silenciarlo no corta su voz. Con el agente
//!   apagado se ve tenue, como quedara al encenderlo. Ondas mientras
//!   escucha, un anillo mientras piensa y ondas de habla mientras habla.
//!   **Ctrl+Espacio** sigue siendo pulsar para hablar (empezar y acabar).
//! - **No se contesta a si mismo** (Android 0.241,
//!   `pindesk_voz::llamada::eco_del_agente`): lo oido que es lo que acaba de
//!   decir se tira; dos ecos seguidos, o ir a repetir casi la misma
//!   respuesta, lo ponen **en guardia** (Android `63e74e77`): el microfono
//!   **sigue abierto**, sus ecos se tiran sin mas y en cuanto vuelve la voz
//!   del usuario (una frase que no es su eco) o pasan [`GUARDIA`], sigue
//!   como siempre (antes se silenciaba hasta que lo tocaran y se quedaba
//!   mudo). Y el oido no le da la palabra al usuario hasta que su voz callo
//!   de verdad mas el margen del eco de la sala (`espera_del_micro`).
//! - **Nunca se queda atascado** (Android `63e74e77`,
//!   `pindesk_voz::llamada::maquina_de_voz`): pensando, hablando o
//!   interrumpido, con un tiempo maximo en cada uno; cada segundo se vigila
//!   y, si se pasa, se sale solo (calla, cancela lo que pensaba y vuelve a
//!   escuchar).
//! - **Semitransparente mientras no se usa**: en reposo y sin el raton
//!   encima baja a medias a los 3,5 s; el raton encima o que se ponga a lo
//!   suyo la devuelven entera.
//! - **Encima de la caja de escribir del chat** si la pisaria
//!   (`ventana_chat::isla_en_pantalla`), como en Android.
//!
//! **Lo que hace** (16-nov-2026, reconstruido como el de Android: «no puede
//! hacer nada… reconstruye el agente con las mismas funciones»): el nucleo
//! `pindesk_agente`, portable y probado en Linux de punta a punta
//! (`crates/pindesk-agente/tests/arnes.rs`):
//!
//! 1. **lo comun, al instante y sin modelo** (`intenciones`, Android
//!    `IntencionesRapidas`): «abre el PDF Presupuesto», «abre el chat Obra
//!    Lima», «busca…», «el segundo», «ve a Ajustes de voz», «cierra», «crea
//!    una tarea mañana a las 9…»;
//! 2. si no, **el modelo** ([`motor`]: DeepSeek rapido o Claude) con **el
//!    registro de acciones del agente** (`registro`: pocas por vuelta y
//!    `mas_acciones`), como mucho 6 vueltas, paciente tras un fallo o un
//!    «no»;
//! 3. cada accion con **sus nombres resueltos** (sin tildes, sin extension,
//!    con erratas, «el segundo») y hecha por [`app`], que lo manda todo por
//!    el canal de pedidos al hilo principal (un archivo de un chat, con la
//!    misma funcion que el chat al tocar su burbuja);
//! 4. lo que borra, manda o comparte **pregunta en la hoja** («Sí / No»,
//!    pulsado o hablado), y lo que esta apagado dice que encender.
//!
//! [`nucleo`] une las dos partes. Lo largo va al chat «Asistente»
//! ([`delegar_al_chat`]); «tradúceme esta página», a [`traducir`].
//!
//! **Contesta en voz alta** (si se quiere, `[agente] voz`) con la sesion de
//! voz de la llamada (`llamada_con_ia::SesionDeVoz`): su reconocedor, su voz
//! frase a frase y **la interrupcion**: si se le habla encima, se calla y
//! escucha lo que se le dice, que va como un pedido nuevo.
//!
//! **Nada en segundo plano**: el microfono solo mientras se pulsa, con la
//! conversacion seguida encendida, mientras habla y un momento tras cortarla;
//! al terminar se suelta todo.
//!
//! Lo pide la funcion «Asistente» del catalogo (`ids::ASISTENTE`), como en
//! Android, y que este encendido en Ajustes › Asistente.
//!
//! **La barra lateral del asistente** (Android `900e7d60` y `70c9ac4c`,
//! 7/8-dic-2026): la pildora a la vista desde que arranca PinDesk, **oculta
//! de serie** y encendida o apagada **solo desde los tres puntos del chat
//! «Asistente»** (`[agente] barra_lateral`). Lo guardado solo manda al
//! cambiar ([`aplicar_barra_lateral`]): cerrarla con Esc o abrirla con su
//! atajo se respeta hasta que se cambie alli.

mod app;
mod motor;
mod nucleo;
mod pdf_de_una_vez;
mod pildora;
mod pista;
mod traducir;
mod ver;
pub(crate) mod zona;

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use anyhow::{Context, Result};
use pindesk_geom::Punto;
use pindesk_render::{Color, Pintor, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_store::Catalogo;

use crate::asistente::permiso::{self, Pregunta};
use crate::asistente::propuestas::{self, Propuesta};
use crate::automatizaciones::encargo::{self, DeLaApp, Encargo};
use crate::caja_dibujo::hex;
use crate::caja_texto::{CajaLinea, Colores, PortapapelesWindows};
use crate::llamada_con_ia::sesion::{SesionDeVoz, Suceso};
use crate::overlay::Recursos;
use pildora::{Zona, Zonas};
use pindesk_ui::lo_que_hay_debajo as debajo;
use pindesk_voz::llamada::lo_que_dice;

/// La pildora abierta (su HWND), -1 mientras nace, 0 sin pildora.
static ABIERTA: AtomicIsize = AtomicIsize::new(0);

/// Se pidio abrirla ya abierta: que abra la hoja para escribir.
static PEDIR_HOJA: AtomicBool = AtomicBool::new(false);

/// Se pidio cerrarla (la barra lateral apagada en el chat «Asistente»).
static PEDIR_CERRAR: AtomicBool = AtomicBool::new(false);

/// Abrirla sin quitarle el teclado a lo que haya delante (la barra lateral
/// al arrancar).
static SIN_FOCO: AtomicBool = AtomicBool::new(false);

/// Lo guardado de la barra lateral que ya se aplico (`None`: aun nada).
static BARRA_GUARDADA: Mutex<Option<bool>> = Mutex::new(None);

/// **Aplica lo guardado de la barra lateral** (al arrancar y al cambiarlo
/// en el chat «Asistente»): solo si cambio abre o cierra la pildora
/// (`pindesk_store::ajustes::barra_lateral_tras_lo_guardado`).
pub fn aplicar_barra_lateral(a: &pindesk_store::Ajustes) {
    use pindesk_store::ajustes::{BarraLateral, barra_lateral_tras_lo_guardado};
    let ahora = a.agente.barra_lateral && disponible(a);
    let antes = {
        let mut g = BARRA_GUARDADA.lock().unwrap_or_else(|e| e.into_inner());
        g.replace(ahora)
    };
    match barra_lateral_tras_lo_guardado(antes, ahora) {
        BarraLateral::Abrir if !abierta() => {
            SIN_FOCO.store(true, Ordering::SeqCst);
            abrir();
        }
        BarraLateral::Cerrar => cerrar(),
        _ => {}
    }
}

/// **Si la barra lateral del asistente esta encendida** (para la marca de
/// su entrada en el chat «Asistente»). Sin preparar, apagada.
pub fn barra_lateral() -> bool {
    contexto()
        .map(|c| {
            pindesk_store::cargar(&c.entorno.ubicacion)
                .unwrap_or_default()
                .agente
                .barra_lateral
        })
        .unwrap_or(false)
}

/// **Enciende o apaga la barra lateral del asistente** (la entrada de los
/// tres puntos del chat «Asistente», el unico sitio donde se cambia): lo
/// guarda y la abre o la cierra al momento. Devuelve como queda.
pub fn alternar_barra_lateral(u: &pindesk_store::Ubicacion) -> Result<bool, String> {
    let mut a = pindesk_store::cargar(u).map_err(|e| e.to_string())?;
    a.agente.barra_lateral = !a.agente.barra_lateral;
    pindesk_store::guardar(u, &a).map_err(|e| e.to_string())?;
    aplicar_barra_lateral(&a);
    Ok(a.agente.barra_lateral)
}

/// **Cierra la pildora**, si esta abierta (como Esc).
pub fn cerrar() {
    let h = ABIERTA.load(Ordering::SeqCst);
    if h > 0 {
        PEDIR_CERRAR.store(true, Ordering::SeqCst);
        pindesk_shell::overlay::despertar(h);
    }
}

static CONTEXTO: OnceLock<Mutex<Option<DeLaApp>>> = OnceLock::new();

/// La «tarjeta» con la que la hoja se queda las preguntas de permiso
/// (`asistente::permiso::para_la_tarjeta`), aparte de las del aviso.
const TARJETA: u64 = u64::MAX - 0x6167;

/// **Al arrancar**, con el asistente visible: desde aqui, la pildora se puede
/// abrir.
pub fn preparar(app: DeLaApp) {
    let c = CONTEXTO.get_or_init(|| Mutex::new(None));
    if let Ok(mut g) = c.lock() {
        *g = Some(app);
    }
}

pub(crate) fn contexto() -> Option<DeLaApp> {
    let g = CONTEXTO.get()?.lock().ok()?;
    g.as_ref().map(|c| DeLaApp {
        entorno: c.entorno.clone(),
        idioma: c.idioma,
        opciones: c.opciones,
    })
}

/// Si la pildora esta abierta ahora (delegar al chat solo tiene sentido
/// desde ella).
pub(crate) fn abierta() -> bool {
    ABIERTA.load(Ordering::SeqCst) != 0
}

/// **Donde se ve la pildora** en la pantalla (su ventana, con la hoja si esta
/// abierta), si se ve (Android 0.247.1, `SitioDeLaPildora.seVeEn`): el chat
/// deja libre el ultimo mensaje (`pindesk_ui::reproductor::techo_de_la_pildora`);
/// la barra de lo que suena va a todo el ancho y la pildora, encima
/// (`pildora::marco`).
pub(crate) fn pildora_en_pantalla() -> Option<pindesk_geom::Rect> {
    let h = ABIERTA.load(Ordering::SeqCst);
    if h <= 0 {
        return None;
    }
    pindesk_shell::overlay::rect_si_se_ve(h)
}

/// Si la pildora esta encendida en Ajustes (para la bandeja). Sin preparar,
/// como de fabrica.
pub fn encendido() -> bool {
    contexto()
        .map(|c| {
            pindesk_store::cargar(&c.entorno.ubicacion)
                .unwrap_or_default()
                .agente
                .encendido
        })
        .unwrap_or(true)
}

/// Si se puede abrir: el asistente en esta edicion y encendida en Ajustes.
pub fn disponible(a: &pindesk_store::Ajustes) -> bool {
    a.agente.encendido && pindesk_cuenta::puede(pindesk_cuenta::ids::ASISTENTE)
}

/// **Una orden a la IA de fondo, sin preguntas** (Android `a5de7b91`, el
/// menu rapido): el agente con su modelo y sus acciones, sin pildora ni nadie
/// que conteste (`pindesk_agente::sin_preguntas`). Bloquea (la nube): va en
/// su hilo. Da lo que se guarda en «Mensajes guardados», ya en el idioma de
/// la app; `Err` si no hay modelo (con el motivo).
pub(crate) fn orden_sin_preguntas(
    ubicacion: &pindesk_store::Ubicacion,
    idioma: pindesk_store::Idioma,
    orden: &str,
) -> Result<String, String> {
    let textos = Catalogo::nuevo(idioma);
    let d = motor::del_agente(ubicacion, orden)?;
    let parar = Arc::new(AtomicBool::new(false));
    let nadie: Arc<dyn Fn(&str) -> bool + Send + Sync> = Arc::new(|_: &str| false);
    let mut la_app = app::AppDeWindows::nueva(ubicacion.clone(), idioma, nadie, parar.clone(), 0);
    let modelo = nucleo::ModeloDeAjustes {
        motor: d.motor,
        parar,
        tope: Default::default(),
    };
    let nota = pindesk_ia::fechas::ahora_con_contexto(
        pindesk_shell::entorno::ahora_utc_ms(),
        crate::asistente::desfase_local_ms(),
    )
    // La misma nota de la hora que la pildora (`sin_preguntas` la recorta).
    .map(|h| format!("\n\n(Ahora: {h}, hora local del usuario.)"));
    let o = pindesk_agente::Opciones {
        nota,
        ..pindesk_agente::Opciones::default()
    };
    let sin_conclusion = |p: &str| {
        let mut a = fluent_bundle::FluentArgs::new();
        a.set(
            "pregunta",
            p.trim()
                .trim_start_matches('¿')
                .trim_end_matches(['?', '？', '؟'])
                .to_string(),
        );
        textos.t_args("mr-ia-sin-conclusion", &a)
    };
    let r = pindesk_agente::sin_preguntas::hacer(
        &mut pindesk_agente::Agente::nuevo(),
        &mut la_app,
        Some(&modelo as &dyn pindesk_agente::Modelo),
        orden,
        &o,
        2,
        &sin_conclusion,
    );
    tracing::info!(hechas = ?r.hechas, pasadas = r.pasadas, forzada = r.forzada, "orden rapida hecha");
    let mut partes: Vec<String> = Vec::new();
    if !r.texto.trim().is_empty() {
        partes.push(r.texto.trim().to_string());
    }
    partes.extend(r.avisos.iter().map(|d| nucleo::decir(&textos, d)));
    Ok(partes.join("\n"))
}

/// **Abre la pildora**, o, si ya estaba, la trae delante con la hoja abierta
/// para escribir. Vuelve enseguida: la pildora vive en su hilo.
pub fn abrir() {
    let ya = ABIERTA.load(Ordering::SeqCst);
    if ya > 0 {
        PEDIR_HOJA.store(true, Ordering::SeqCst);
        VentanaOverlay::restaurar_de_hwnd(windows::Win32::Foundation::HWND(ya as *mut _));
        pindesk_shell::overlay::despertar(ya);
        return;
    }
    if ya < 0 {
        return;
    }
    let Some(app) = contexto() else {
        tracing::info!("agente: aun no esta preparado");
        return;
    };
    let aj = pindesk_store::cargar(&app.entorno.ubicacion).unwrap_or_default();
    if !disponible(&aj) {
        // Nunca callado: de Pro sin Pro, la hoja «Función Pro»; apagada en
        // Ajustes, Ajustes en su seccion, donde se enciende.
        if !pindesk_cuenta::puede(pindesk_cuenta::ids::ASISTENTE) {
            tracing::info!("agente: sin asistente en esta edicion o plan");
            crate::hoja_pro::exigir(pindesk_cuenta::ids::ASISTENTE);
        } else {
            tracing::info!("agente: apagado en Ajustes; se abren alli");
            if crate::ventana_ajustes::ir_a_seccion("asistente") {
                let _ = (crate::asistente::acciones::mandar_a_pindesk())(
                    r#"{"pindesk":1,"accion":"ventana","cual":"ajustes"}"#,
                );
            }
        }
        return;
    }
    ABIERTA.store(-1, Ordering::SeqCst);
    let con_voz = aj.agente.voz;
    let lanzado = std::thread::Builder::new()
        .name("agente-global".into())
        .spawn(move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let textos = Catalogo::nuevo(app.idioma);
            let hecho = crate::dispositivo_perdido::con_recursos("agente", |r| {
                bucle(r, &textos, &app, con_voz)
            });
            if let Err(e) = hecho {
                tracing::warn!(?e, "no se pudo abrir la pildora del agente");
            }
            ABIERTA.store(0, Ordering::SeqCst);
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el hilo de la pildora del agente");
        ABIERTA.store(0, Ordering::SeqCst);
    }
}

/// **Delegar al chat «Asistente»** (Android `d4e17f85`, `delegar_al_chat`):
/// la pildora es el compañero rapido; lo largo o complejo lo hace el
/// asistente del chat en segundo plano, con el modelo de Ajustes, y su aviso
/// flotante dice cuando acaba (con «Abrir» en el chat). La ventana de
/// delante va como contexto.
pub(crate) fn delegar_al_chat(tarea: &str) -> Result<String, String> {
    let app = contexto().ok_or("el agente aún no está preparado")?;
    let textos = Catalogo::nuevo(app.idioma);
    let texto = match ver::titulo_de_delante().filter(|t| !t.trim().is_empty()) {
        Some(d) => format!("{}\n\n(Delante tenía la ventana «{d}».)", tarea.trim()),
        None => tarea.trim().to_string(),
    };
    encargo::lanzar(
        app,
        Encargo {
            texto,
            origen: Some(textos.t("agente-titulo")),
            ..Encargo::default()
        },
    );
    Ok(textos.t("agente-chat-trabajando"))
}

/// **Traduce lo que se ve** (la herramienta `traducir_pagina` del modelo).
pub(crate) fn traducir_lo_que_se_ve(
    ubicacion: &pindesk_store::Ubicacion,
    idioma_app: pindesk_store::Idioma,
    idioma: &str,
    parar: &AtomicBool,
    avisar: &dyn Fn(&str),
) -> Result<String, String> {
    traducir::traducir(ubicacion, idioma_app, idioma, parar, avisar)
}

// ------------------------------------------------------------ lo puro

/// Lo que se dice en voz alta de una respuesta: sin marcas ni fichas, y no
/// mas de [`DECIR_MAXIMO`] letras (lo largo se lee en la hoja).
pub fn para_decir(respuesta: &str) -> String {
    let t = encargo::sin_fichas(respuesta);
    // Sin un solo `*` ni `#` (Android `d4e17f85`, `TextoDelAgente`).
    let t = pindesk_frase::agente::para_decir(&t);
    let t = pindesk_ia::llamada::limpiar(&t).0;
    if t.chars().count() <= DECIR_MAXIMO {
        return t;
    }
    // Hasta la ultima frase que quepa.
    let corto: String = t.chars().take(DECIR_MAXIMO).collect();
    match corto.rfind(['.', '!', '?', '…']) {
        Some(i) if i > DECIR_MAXIMO / 3 => corto[..=i].to_string(),
        _ => format!("{}…", corto.trim_end()),
    }
}

pub const DECIR_MAXIMO: usize = 400;

/// **Que hace el agente**, para la animacion del microfono (Android
/// `Animo`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Animo {
    Reposo,
    Escuchando,
    Pensando,
    Hablando,
}

/// **Lo que hace el boton de arriba** (Android 0.241,
/// `ConversacionDelAgente.Arriba`; el dueno: «el de abajo solo para el
/// microfono y el de arriba para iniciar o apagar el agente»).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arriba {
    /// Encender el agente: dice lo que contesta y, con el microfono abierto,
    /// oye entre turnos.
    Encender,
    /// Apagarlo entero: deja de oir y de hablar y cancela lo que haga.
    Apagar,
}

/// El de arriba: encendido (o trabajando en algo, aunque sea escrito, o
/// diciendo algo), apagar; si no, encender.
fn arriba_de(encendido: bool, ocupada: bool, hablando: bool) -> Arriba {
    if encendido || ocupada || hablando {
        Arriba::Apagar
    } else {
        Arriba::Encender
    }
}

/// **Como se ve el microfono de abajo** (Android `Micro`): abierto (el agente
/// encendido y oyendo), silenciado, o en espera (el agente apagado: como
/// quedara al encenderlo).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Micro {
    Abierto,
    Silenciado,
    EnEspera,
}

fn micro_de(encendido: bool, silenciado: bool) -> Micro {
    match (encendido, silenciado) {
        (true, false) => Micro::Abierto,
        (true, true) => Micro::Silenciado,
        _ => Micro::EnEspera,
    }
}

/// Lo que hay que mantener el de arriba para parar solo la respuesta.
const MANTENER_ARRIBA: std::time::Duration = std::time::Duration::from_millis(550);

/// Lo que dura la guardia del cortafuegos del eco si el usuario no vuelve a
/// hablar antes (Android `ConversacionDelAgente.GUARDIA_MS`).
const GUARDIA: std::time::Duration = std::time::Duration::from_secs(8);

/// El reloj de la maquina de la voz (ms desde que arranco la app): el mismo
/// con sesion de voz o sin ella.
fn reloj_de_la_maquina() -> i64 {
    static ARRANQUE: OnceLock<Instant> = OnceLock::new();
    ARRANQUE.get_or_init(Instant::now).elapsed().as_millis() as i64
}

// ------------------------------------------------------------ los colores

/// **Los colores de la pildora**: los de siempre (el cristal de Comet,
/// oscuro con un tinte calido) o, con el estilo «Aurora» (Android 0.220),
/// los de su pildora (`pindesk_ui::aurora::agente`).
#[derive(Clone, Copy)]
struct Tinta {
    cristal: Color,
    cristal_borde: Color,
    fondo_hoja: Color,
    borde: Color,
    texto: Color,
    tenue: Color,
    campo: Color,
    azul: Color,
    violeta: Color,
    rojo: Color,
    seleccion: Color,
}

const DE_SIEMPRE: Tinta = Tinta {
    cristal: hex(0x23221f),
    cristal_borde: hex(0x45433d),
    fondo_hoja: hex(0x17181c),
    borde: hex(0x34353c),
    texto: hex(0xe8e8ec),
    tenue: hex(0x9a9aa2),
    campo: hex(0x24252b),
    azul: hex(0x0a84ff),
    violeta: hex(0x6e5bff),
    rojo: hex(0xe05a4f),
    seleccion: hex(0x2f4f7f),
};

/// La de ahora: con Aurora, la de su dia o su noche.
fn tinta() -> Tinta {
    match pindesk_ui::aurora::actual() {
        None => DE_SIEMPRE,
        Some(a) => {
            let k = pindesk_ui::aurora::agente(a);
            Tinta {
                cristal: hex(k.fondo),
                cristal_borde: hex(k.borde),
                fondo_hoja: hex(k.fondo),
                borde: hex(k.borde),
                texto: hex(k.texto),
                tenue: hex(k.tenue),
                campo: hex(k.campo),
                azul: hex(k.acento),
                violeta: DE_SIEMPRE.violeta,
                rojo: hex(k.grabando),
                seleccion: hex(k.seleccion),
            }
        }
    }
}

const VK_ENTRAR: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_ESPACIO: u32 = 0x20;

/// `c` con su alfa por `k` (la pildora tenue).
fn con_alfa(c: Color, k: f32) -> Color {
    Color { a: c.a * k, ..c }
}

/// Blanco con alfa `a`.
fn blanco(a: f32) -> Color {
    Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a,
    }
}

fn colores() -> Colores {
    Colores {
        texto: tinta().texto,
        invitacion: tinta().tenue,
        seleccion: tinta().seleccion,
        rayita: tinta().texto,
    }
}

// ------------------------------------------------------------ la pildora

/// Lo que llega del pedido en curso.
enum DelPedido {
    /// Texto nuevo de la respuesta, segun se escribe.
    Texto(String),
    /// El modelo pidio una herramienta: lo de antes no era la respuesta.
    Herramienta,
    /// **Lo oido, ya corregido** (Android 0.248, como el dictado): la
    /// version con que se pide al modelo, la que ve la hoja, y lo que se
    /// espero a la correccion final.
    Corregido(motor::LoOido),
    /// Acabo.
    Fin(Result<String, String>),
}

/// **Decir la respuesta mientras se escribe** (Android `4ce6cbcb` y
/// `5b9e1c6f`): solo la respuesta final suena. La primera vuelta se
/// retiene unas seis palabras (`pindesk_frase::troceo::retener_hasta`,
/// Android `1bd0915e`: 36 letras; 100 si suena a lo de antes de una
/// herramienta): si luego pide una herramienta, no era la respuesta y no se
/// dice. A partir de ahi, cada trozo segun llega, corto (`HablaEnStreaming`,
/// el primero de 5 a 8 palabras). Si hubo herramientas, se dice al acabar.
struct Voz {
    h: pindesk_ia::llamada::HablaEnStreaming,
    retenido: String,
    con_herramientas: bool,
    pedido: String,
}

impl Voz {
    fn nueva(pedido: &str) -> Voz {
        Voz {
            h: pindesk_ia::llamada::HablaEnStreaming::para(pedido),
            retenido: String::new(),
            con_herramientas: false,
            pedido: pedido.to_string(),
        }
    }

    /// Llega texto: lo que ya se puede decir (y si es lo primero).
    fn texto(&mut self, t: &str) -> (Vec<String>, bool) {
        if self.con_herramientas {
            return (Vec::new(), false);
        }
        // Lo que suena, sin las marcas del Markdown (Android `d4e17f85`).
        let t = &pindesk_frase::agente::trozo_sin_marcas(t);
        let primero = !self.h.empezo();
        if primero {
            self.retenido.push_str(t);
            if self.retenido.chars().count() < pindesk_frase::troceo::retener_hasta(&self.retenido)
            {
                return (Vec::new(), false);
            }
            let r = std::mem::take(&mut self.retenido);
            let f = self.h.meter(&r);
            let empieza = !f.is_empty();
            return (f, empieza);
        }
        (self.h.meter(t), false)
    }

    fn herramienta(&mut self) {
        self.con_herramientas = true;
        self.retenido.clear();
    }

    /// Acabo con `respuesta`: lo que falta por decir y si hay que empezar de
    /// cero (callar lo de antes).
    fn fin(&mut self, respuesta: &str) -> (Vec<String>, bool) {
        if !self.con_herramientas && self.h.empezo() {
            let r = std::mem::take(&mut self.retenido);
            let mut f = self.h.meter(&r);
            f.extend(self.h.acabar());
            return (f, false);
        }
        let mut h = pindesk_ia::llamada::HablaEnStreaming::para(&self.pedido);
        let mut f = h.meter(&para_decir(respuesta));
        f.extend(h.acabar());
        (f, true)
    }
}

struct Barra<'a> {
    textos: &'a Catalogo,
    app: &'a DeLaApp,
    con_voz: bool,
    caja: CajaLinea,
    /// Lo ultimo que contesto.
    respuesta: Option<String>,
    /// Un aviso (no se oyo nada, sin oido, un error).
    aviso: Option<String>,
    /// Lo que se pidio y aun se esta haciendo.
    pedido: Option<String>,
    /// La hoja abierta.
    hoja: bool,
    sesion: Option<SesionDeVoz>,
    respuestas: (Sender<(u64, DelPedido)>, Receiver<(u64, DelPedido)>),
    /// Lo que se va diciendo del pedido en curso.
    voz: Option<Voz>,
    despertar: Arc<dyn Fn() + Send + Sync>,
    /// El numero del pedido en curso: lo que llegue de otro (cancelado) no
    /// cuenta.
    turno: u64,
    /// Con que se corta el pedido en curso; `None` sin pedido.
    en_curso: Option<Arc<AtomicBool>>,
    /// La pregunta de permiso que espera en la hoja.
    pregunta: Option<Pregunta>,
    /// **Una propuesta de cambios** que espera Aceptar o Rechazar
    /// (`asistente::propuestas`, Android `PropuestaDeCambios`).
    propuesta: Option<Propuesta>,
    /// El microfono de la hoja, mantenido.
    hablar_pulsado: bool,
    /// **Lo que va oyendo** mientras se le habla (la pista de la hoja), y lo
    /// dicho a medias que espera a que siga.
    oido: Option<String>,
    /// Lo dicho a medias («y luego…»), desde cuando espera.
    a_medias: Option<(String, Instant)>,
    /// Cuando se dio por bueno el pedido en curso (la gracia).
    enviado_en: Option<Instant>,
    /// Lo que recuerda el agente entre pedidos (lo encontrado, lo hablado).
    memoria: nucleo::MemoriaCompartida,
    /// **El agente encendido** (el boton de arriba, Android 0.241): dice lo
    /// que contesta y, con el microfono abierto, oye entre turnos.
    encendido: bool,
    /// **El microfono silenciado** (el de abajo): aparte de encender el
    /// agente; silenciado, el agente sigue diciendo y haciendo, pero no oye.
    micro_silenciado: bool,
    /// **Lo que el agente dijo en voz alta** hace poco, para no tomar su eco
    /// por el usuario (Android `EcoDelAgente`).
    eco: pindesk_voz::llamada::eco_del_agente::EcoDelAgente,
    /// Los ecos tirados seguidos, sin una frase del usuario entre medias.
    ecos_seguidos: u32,
    /// **En guardia tras el cortafuegos del eco** (Android `63e74e77`):
    /// hasta cuando. El microfono sigue abierto; se sale con una frase del
    /// usuario que no es su eco, o al pasar [`GUARDIA`].
    en_guardia_hasta: Option<Instant>,
    /// **Para que no se atasque** (`maquina_de_voz`), en el reloj de
    /// [`Barra::ms`], y cuando se vigilo por ultima vez.
    maquina: pindesk_voz::llamada::maquina_de_voz::MaquinaDeVoz,
    vigilado_en: i64,
    /// Cuando se pulso el de arriba (mantenerlo para solo la respuesta), y si
    /// ya se hizo lo de mantener.
    arriba_pulsado: Option<(Instant, bool)>,
    /// **Lo que tarda el turno de voz**, etapa a etapa (Android `1bd0915e`),
    /// en el reloj de la sesion de voz: al registro (`PinDeskLatencia`) al
    /// empezar a sonar.
    latencia: Option<pindesk_voz::llamada::latencia::LatenciaDeVoz>,
}

impl Barra<'_> {
    fn sesion(&mut self) -> &mut SesionDeVoz {
        let (u, i, d) = (
            &self.app.entorno.ubicacion,
            self.app.idioma,
            self.despertar.clone(),
        );
        self.sesion.get_or_insert_with(|| {
            let mut s = SesionDeVoz::nueva(u, i, d);
            // La pista de vocabulario: lo que puede nombrar.
            s.poner_pista(pista::ahora(u.raiz()));
            s
        })
    }

    fn pensando(&self) -> bool {
        self.en_curso.is_some()
    }

    /// El reloj del eco (ms de la sesion de voz, o del arranque sin ella).
    fn ms(&self) -> i64 {
        self.sesion.as_ref().map_or_else(
            || {
                static ARRANQUE: OnceLock<Instant> = OnceLock::new();
                ARRANQUE.get_or_init(Instant::now).elapsed().as_millis() as i64
            },
            SesionDeVoz::ms,
        )
    }

    /// **Dice** estas frases detras de lo que ya dice, apuntandolas para su
    /// eco.
    fn decir(&mut self, frases: Vec<String>) {
        let ms = self.ms();
        for f in &frases {
            self.eco.dijo(f, ms);
        }
        self.sesion().decir_frases(frases);
    }

    /// Si dice lo que contesta en voz alta: la voz en Ajustes y el agente
    /// encendido (Android: apagado, lo escrito se lee).
    fn con_voz_ahora(&self) -> bool {
        self.con_voz && self.encendido
    }

    fn arriba(&self) -> Arriba {
        arriba_de(
            self.encendido,
            self.pensando(),
            self.sesion.as_ref().is_some_and(SesionDeVoz::hablando),
        )
    }

    fn micro(&self) -> Micro {
        micro_de(self.encendido, self.micro_silenciado)
    }

    /// La conversacion seguida de la sesion: el agente encendido y el
    /// microfono abierto.
    fn poner_seguida(&mut self) {
        let (si, sordo) = (
            self.encendido && !self.micro_silenciado,
            self.micro_silenciado,
        );
        if si || self.sesion.is_some() {
            let s = self.sesion();
            s.silenciar(sordo);
            s.seguir(si);
        }
    }

    /// **Toca el de arriba**: encender el agente o apagarlo.
    fn tocar_arriba(&mut self) {
        match self.arriba() {
            Arriba::Apagar => self.apagar(),
            Arriba::Encender => self.encender(),
        }
    }

    /// **Enciende el agente**: dice lo que conteste y, si el microfono no
    /// esta silenciado, se pone a oir.
    fn encender(&mut self) {
        self.encendido = true;
        self.aviso = None;
        self.ecos_seguidos = 0;
        self.poner_seguida();
    }

    /// **Apaga el agente** (la sesion entera): deja de oir y de hablar y
    /// cancela lo que este pidiendo o haciendo (lo hecho, hecho queda). El
    /// microfono queda como estaba (silenciado o no) para la proxima vez.
    fn apagar(&mut self) {
        // Apagado antes de parar: que parar no vuelva a abrir el microfono.
        self.encendido = false;
        self.parar_ia();
        self.a_medias = None;
        self.oido = None;
        self.aviso = None;
        self.en_guardia_hasta = None;
        self.eco.olvidar_todo();
        self.ecos_seguidos = 0;
        // Se suelta todo: el microfono y la voz.
        self.sesion = None;
    }

    /// **Toca el de abajo**: el microfono, abierto o silenciado, y nada mas:
    /// no enciende ni apaga el agente, y si esta hablando, su voz sigue.
    /// Con el agente apagado, queda apuntado para cuando se encienda.
    fn tocar_abajo(&mut self) {
        if self.micro_silenciado {
            self.micro_silenciado = false;
            self.ecos_seguidos = 0;
            if self.en_guardia_hasta.take().is_some() {
                self.aviso = None;
            }
        } else {
            self.micro_silenciado = true;
            self.oido = None;
        }
        self.poner_seguida();
    }

    /// **Se tiro su eco**: si es el segundo seguido, se pausa el microfono.
    fn descartar_eco(&mut self) {
        tracing::info!(
            descarte = self.eco.ultimo_descarte.as_deref().unwrap_or(""),
            "agente: su eco, descartado"
        );
        self.oido = None;
        self.ecos_seguidos += 1;
        if self.ecos_seguidos >= pindesk_voz::llamada::eco_del_agente::ECOS_PARA_PAUSAR
            && self.en_guardia_hasta.is_none()
        {
            self.pausar_por_bucle();
        }
    }

    /// **El cortafuegos del bucle**: se oia a si mismo. Se pone **en
    /// guardia** (Android `63e74e77`) y lo dice el aviso, pero el microfono
    /// **no** se silencia: sus ecos se siguen tirando y en cuanto vuelve la
    /// voz del usuario (o pasa [`GUARDIA`]) sigue como siempre. Antes se
    /// silenciaba hasta que lo tocaran, y el agente se quedaba mudo.
    fn pausar_por_bucle(&mut self) {
        self.ecos_seguidos = 0;
        self.en_guardia_hasta = Some(Instant::now() + GUARDIA);
        self.oido = None;
        self.a_medias = None;
        self.aviso = Some(self.textos.t("agente-aviso-eco-guardia"));
        tracing::info!(
            segundos = GUARDIA.as_secs(),
            "agente: cortafuegos del eco, en guardia; el microfono sigue abierto"
        );
    }

    /// Fuera la guardia del cortafuegos (`porque`, al registro).
    fn salir_de_la_guardia(&mut self, porque: &str) {
        if self.en_guardia_hasta.take().is_some() {
            self.aviso = None;
            tracing::info!(porque, "agente: fuera la guardia");
        }
    }

    /// **Vigila que no se atasque** (Android `63e74e77`, cada
    /// [`pindesk_voz::llamada::maquina_de_voz::VIGILAR_CADA_MS`]): la
    /// guardia que caduca y los atascos de la maquina, de los que se sale
    /// solo (calla, cancela lo que pensaba y vuelve a escuchar).
    fn vigilar(&mut self) {
        use pindesk_voz::llamada::maquina_de_voz::{Atasco, Fase, VIGILAR_CADA_MS};
        if self.en_guardia_hasta.is_some_and(|h| Instant::now() >= h) {
            self.salir_de_la_guardia("pasaron 8 s");
        }
        let ms = reloj_de_la_maquina();
        let hablando = self.sesion.as_ref().is_some_and(SesionDeVoz::hablando);
        let fase = if hablando {
            Fase::Hablando
        } else if self.pensando() {
            Fase::Pensando
        } else if self.maquina.fase() == Fase::Interrumpido {
            Fase::Interrumpido
        } else if self.encendido && !self.micro_silenciado {
            Fase::Escuchando
        } else {
            Fase::Apagada
        };
        if self.maquina.ir(fase, ms) {
            tracing::debug!(fase = fase.nombre(), "agente: fase de la voz");
        }
        if ms - self.vigilado_en < VIGILAR_CADA_MS {
            return;
        }
        self.vigilado_en = ms;
        // Con el turno aun en marcha (el modelo sigue mandando texto), que
        // no suene nada un rato no es un atasco.
        let suena = self.pensando() || self.sesion.as_ref().is_some_and(SesionDeVoz::suena);
        let Some(a) = self.maquina.vigilar(suena, ms) else {
            return;
        };
        tracing::warn!(
            atasco = a.texto(),
            segundos = self.maquina.en_esta_fase(ms) / 1000,
            "agente: atascado, se vuelve a escuchar"
        );
        match a {
            Atasco::HablandoSinVoz | Atasco::HablandoDemasiado => {
                if let Some(s) = &mut self.sesion {
                    s.callar();
                }
            }
            Atasco::PensandoDemasiado => self.parar_ia(),
            Atasco::InterrumpidoDemasiado => {}
        }
        let siguiente =
            pindesk_voz::llamada::maquina_de_voz::tras_parar(self.encendido, self.micro_silenciado);
        self.maquina.ir(siguiente, ms);
        self.poner_seguida();
    }

    /// Apunta un hito del turno de voz de ahora, si se mide uno.
    fn medir(&mut self, h: pindesk_voz::llamada::latencia::Hito) {
        let Some(ms) = self.sesion.as_ref().map(SesionDeVoz::ms) else {
            return;
        };
        if let Some(l) = &mut self.latencia {
            l.marcar(h, ms);
        }
    }

    /// Lo que suena de la respuesta (lo apunta la sesion de voz): el audio y
    /// cuando empieza a sonar; al sonar, la linea al registro.
    fn medir_lo_que_suena(&mut self) {
        use pindesk_voz::llamada::latencia::{ETIQUETA, Hito};
        let Some(s) = &mut self.sesion else {
            return;
        };
        let (audio, suena) = s.tomar_sonidos();
        let Some(l) = &mut self.latencia else {
            return;
        };
        if let Some(a) = audio {
            l.marcar(Hito::Audio, a);
        }
        if let Some(x) = suena {
            l.marcar(Hito::Suena, x);
            tracing::info!(target: ETIQUETA, "agente: {}", l.linea());
            self.latencia = None;
        }
    }

    fn animo(&self) -> Animo {
        let s = self.sesion.as_ref();
        if s.is_some_and(SesionDeVoz::hablando) {
            Animo::Hablando
        } else if s.is_some_and(SesionDeVoz::escuchando) {
            Animo::Escuchando
        } else if self.pensando() {
            Animo::Pensando
        } else if s.is_some_and(SesionDeVoz::seguida) {
            Animo::Escuchando
        } else {
            Animo::Reposo
        }
    }

    /// **Corta el pedido en curso** sin tocar la voz ni el microfono: lo que
    /// llegue de el ya no cuenta.
    fn cancelar_pedido(&mut self) {
        if let Some(p) = self.en_curso.take() {
            p.store(true, Ordering::SeqCst);
            self.turno += 1;
        }
        if let Some(q) = self.pregunta.take() {
            permiso::contestar(&q.proyecto, &q.nota, false);
        }
        self.voz = None;
        self.pedido = None;
    }

    /// **Lo que dijo el usuario** (Android `d7efdc36` y `5b9e1c6f`):
    ///
    /// - lo que habia quedado a medias se le une;
    /// - si estaba pensando o haciendo algo, eso se cancela; si lo nuevo
    ///   llega en la gracia tras darlo por bueno, o es un retoque («en
    ///   Google», «para mañana»), se une al pedido, que se rehace con el
    ///   cambio; si no, se atiende lo nuevo;
    /// - si lo nuevo queda a medias («y luego…»), no se pide: se espera.
    fn al_oir(&mut self, texto: &str) {
        // **«Sí» o «no» a la pregunta que espera** (lo que borra o envia),
        // tambien hablado (Android: «por voz o tocando»).
        if self.pregunta.is_some()
            && let Some(si) = nucleo::contesta(texto)
        {
            self.oido = None;
            self.contestar(si);
            return;
        }
        let mut t = texto.trim().to_string();
        if let Some((antes, _)) = self.a_medias.take() {
            t = lo_que_dice::unir(&antes, &t);
        }
        if self.pensando() {
            if let Some(p) = self.pedido.clone() {
                let en_gracia = self
                    .enviado_en
                    .is_some_and(|i| i.elapsed().as_millis() < u128::from(lo_que_dice::GRACIA_MS));
                if en_gracia || lo_que_dice::es_enmienda(&t) {
                    t = lo_que_dice::unir(&p, &t);
                }
            }
            self.cancelar_pedido();
        }
        if lo_que_dice::a_medias(&t) {
            self.oido = Some(t.clone());
            self.a_medias = Some((t, Instant::now()));
            return;
        }
        self.enviar(&t, true);
    }

    /// Lo dicho a medias que ya espero bastante (y no le siguen hablando):
    /// se pide asi.
    fn mirar_a_medias(&mut self) {
        let le_hablan = self
            .sesion
            .as_ref()
            .is_some_and(SesionDeVoz::le_estan_hablando);
        let vencido = self.a_medias.as_ref().is_some_and(|(_, i)| {
            i.elapsed().as_millis() >= u128::from(lo_que_dice::ESPERA_A_MEDIAS_MS)
        });
        if vencido
            && !le_hablan
            && let Some((t, _)) = self.a_medias.take()
        {
            self.oido = None;
            self.enviar(&t, true);
        }
    }

    /// **Manda el pedido** al asistente, en su hilo. `hablado`: si se dijo
    /// (el modelo puede contestar que esta a medias).
    fn enviar(&mut self, texto: &str, hablado: bool) {
        let t = texto.trim().to_string();
        if t.is_empty() || self.pensando() {
            return;
        }
        // **Sin entrar en la cuenta no se hace nada** (la cuenta obligatoria,
        // docs/licencias.md): el bucle principal no atenderia los pedidos y
        // lo hecho no pasaria. Se dice y se abre la ventana de entrar.
        if pindesk_cuenta::falta_entrar() {
            crate::hoja_pro::pedir_entrar_otra_vez();
            self.aviso = Some(format!("⚠ {}", self.textos.t("cuenta-obligatoria-nota")));
            self.hoja = true;
            return;
        }
        self.a_medias = None;
        self.enviado_en = Some(Instant::now());
        if let Some(s) = &mut self.sesion {
            s.callar();
        }
        // Lo escrito se va con el pedido; lo hablado no borra lo que este
        // escribiendo.
        if !hablado {
            self.caja.vaciar();
        }
        self.aviso = None;
        // **Ensenar una palabra a la voz**, al instante (Android `24ca7223`):
        // «aprendete la palabra DeepSeek», «cuando oigas dipsik es
        // DeepSeek», «olvida la palabra Revit». Viajan como la memoria.
        if let Some(o) = pindesk_agente::palabras_del_usuario::orden_de_voz(&t) {
            let raiz = self.app.entorno.ubicacion.raiz().to_path_buf();
            let r = crate::asistente::palabras_de_voz::hacer(&raiz, &o, self.textos);
            if self.con_voz_ahora() {
                self.decir(vec![r.clone()]);
            }
            self.respuesta = Some(r);
            self.hoja = true;
            return;
        }
        // **«Marca una zona»** (Android 0.280): el recorte de la captura,
        // como el boton de la hoja.
        if pindesk_agente::estudio::pide_marcar_zona(&t) {
            self.marcar_zona();
            return;
        }
        // **Lo largo, al chat** (Android `d4e17f85`, `DelegacionAlChat`): un
        // informe, comparar varios documentos, investigar. Va al chat
        // «Asistente» en segundo plano; su aviso dice cuando acaba.
        // (Solo con el asistente en esta edicion: si no, lo dice el agente.)
        let con_asistente = pindesk_cuenta::puede(pindesk_cuenta::ids::ASISTENTE);
        if con_asistente && pindesk_frase::agente::es_para_el_chat(&t) {
            match delegar_al_chat(&t) {
                Ok(r) => {
                    if self.con_voz_ahora() {
                        self.decir(vec![para_decir(&r)]);
                    }
                    self.respuesta = Some(r);
                }
                Err(e) => self.aviso = Some(format!("⚠ {e}")),
            }
            self.hoja = true;
            return;
        }
        self.pedido = Some(t.clone());
        if hablado {
            self.medir(pindesk_voz::llamada::latencia::Hito::Pedido);
        } else {
            self.latencia = None;
        }
        self.turno += 1;
        let turno = self.turno;
        let parar = Arc::new(AtomicBool::new(false));
        self.en_curso = Some(parar.clone());
        self.voz = self.con_voz_ahora().then(|| Voz::nueva(&t));
        // **«Tradúceme esta página»**, al instante (Android `d4e17f85`): lo
        // que se ve, al rapido, en una peticion; la traduccion es la
        // respuesta.
        if con_asistente && pindesk_frase::agente::es_traducir_pagina(&t) {
            let tx = self.respuestas.0.clone();
            let despertar = self.despertar.clone();
            let ubicacion = self.app.entorno.ubicacion.clone();
            let idioma_app = self.app.idioma;
            let idioma = pindesk_frase::agente::idioma_de(&t);
            let lanzado = std::thread::Builder::new()
                .name("agente-traducir".into())
                .spawn(move || {
                    let _com = pindesk_shell::ComDelHilo::iniciar();
                    let r = traducir::traducir(&ubicacion, idioma_app, idioma, &parar, &|_| {});
                    let _ = tx.send((turno, DelPedido::Fin(r)));
                    despertar();
                });
            if lanzado.is_err() {
                self.en_curso = None;
                self.pedido = None;
                self.aviso = Some(self.textos.t("agente-sin-asistente"));
            }
            return;
        }
        let tx = self.respuestas.0.clone();
        let tx_pasos = self.respuestas.0.clone();
        let entorno = self.app.entorno.clone();
        let idioma = self.app.idioma;
        let despertar = self.despertar.clone();
        let memoria = self.memoria.clone();
        let la_pildora = ABIERTA.load(Ordering::SeqCst);
        // **La zona marcada** va con este pedido (y ya no queda marcada).
        let zona_marcada = zona::tomar();
        let hecho = std::thread::Builder::new()
            .name("agente-pedido".into())
            .spawn(move || {
                let _com = pindesk_shell::ComDelHilo::iniciar();
                let textos = Catalogo::nuevo(idioma);
                // **Lo oido, con los nombres bien escritos** (Android 0.241,
                // `VocabularioDeVoz`): «el paper de dipsik» → «el paper de
                // DeepSeek», con los nombres de sus archivos y chats y una
                // base de terminos tecnicos. Al modelo se le dice que se
                // corrigio.
                let (t, oido_corregido) = if hablado {
                    let c = pindesk_agente::vocabulario::corregir(
                        &t,
                        &pista::terminos(entorno.ubicacion.raiz()),
                    );
                    if !c.cambios.is_empty() {
                        tracing::info!(cambios = ?c.cambios, "agente: lo oido, corregido");
                    }
                    let nota = pindesk_agente::vocabulario::nota_para_el_modelo(&c.cambios);
                    // **La correccion final con el modelo** (Android
                    // `24ca7223`), solo con palabras dudosas y con plazo.
                    let oido = motor::corregir_lo_oido(&entorno.ubicacion, &c.texto);
                    let texto = oido.texto.clone();
                    // **Como el dictado** (Android 0.248): lo que se ve en la
                    // hoja es la version corregida, la misma que lee el
                    // modelo (y la que recuerda para el pedido siguiente).
                    if texto != t || oido.esperado_ms.is_some() {
                        let _ = tx.send((turno, DelPedido::Corregido(oido)));
                        despertar();
                    }
                    (texto, nota)
                } else {
                    (t, None)
                };
                // El modelo de la pildora (DeepSeek rapido o Claude); sin
                // el (sin clave ni cuenta), solo lo de al instante, y si hace
                // falta el modelo se dice por que no hay.
                let (motor, ve, lee_documentos, presupuesto, sin_modelo) =
                    match motor::del_agente(&entorno.ubicacion, &t) {
                        Ok(d) => (
                            Some(d.motor),
                            d.ve_imagenes,
                            d.lee_documentos,
                            d.presupuesto,
                            None,
                        ),
                        Err(x) => (
                            None,
                            false,
                            false,
                            pindesk_agente::vista_precisa::CLAUDE,
                            Some(x),
                        ),
                    };
                let preguntar: Arc<dyn Fn(&str) -> bool + Send + Sync> = {
                    let d = despertar.clone();
                    let p = parar.clone();
                    Arc::new(move |q: &str| nucleo::preguntar_en_la_pildora(turno, q, d.as_ref(), &p))
                };
                let mut la_app = app::AppDeWindows::nueva(
                    entorno.ubicacion.clone(),
                    idioma,
                    preguntar,
                    parar.clone(),
                    la_pildora,
                );
                // **Ver lo de delante**, solo si se pide: con vision la foto a
                // la medida del modelo, apuntada para acercar y marcar sobre
                // ella (Android `f581008e`); si no se pudo, la ligera; sin
                // vision, lo que se lee.
                // **La zona marcada** (Android `ZonaDeEstudio`): solo ese
                // recorte; al modelo que no ve, lo que se lee en ella. Se
                // recuerda para guardarla con lo que se guarde.
                let con_zona = zona_marcada.is_some();
                let mut zona_sin_ver = None;
                let de_la_zona = zona_marcada.and_then(|img| {
                    let leido = (!ve).then(|| crate::texto_de_imagen(&img).unwrap_or_default());
                    let (jpeg, ancho, alto) = ver::ligera(img)
                        .map_err(|x| tracing::info!(?x, "agente: la zona no se pudo preparar"))
                        .ok()?;
                    match leido {
                        Some(texto) => {
                            zona_sin_ver = Some((jpeg, "image/jpeg".to_string()));
                            Some((None, Some(pindesk_agente::estudio::nota_de_la_zona_leida(&texto)), None))
                        }
                        None => Some((
                            Some((jpeg, "image/jpeg".to_string())),
                            Some(pindesk_agente::estudio::nota_de_la_zona(ancho, alto)),
                            None,
                        )),
                    }
                });
                let pide = motor.is_some() && !con_zona && ver::pide_ver(&t);
                let precisa = (pide && ve)
                    .then(|| {
                        pindesk_agente::vista_precisa::preparar(&mut la_app, presupuesto, false)
                    })
                    .and_then(|r| {
                        r.map_err(|x| tracing::info!(%x, "agente: sin la captura precisa"))
                            .ok()
                    });
                let (mut adjunto, vista, captura) = match de_la_zona {
                    Some(z) => z,
                    None => match precisa {
                    // El sistema de coordenadas se lo dice el nucleo al apuntarla.
                    Some((bytes, mime, nueva)) => (Some((bytes, mime)), None, Some(nueva)),
                    None => match pide.then(|| ver::mirar(ve)) {
                        Some(Ok(ver::Mirada::Foto {
                            jpeg,
                            ancho,
                            alto,
                            titulo,
                        })) => (
                            Some((jpeg, "image/jpeg".to_string())),
                            Some(ver::nota_de_la_foto(&titulo, ancho, alto)),
                            None,
                        ),
                        Some(Ok(ver::Mirada::Texto(nota))) => (None, Some(nota), None),
                        Some(Err(x)) => {
                            tracing::info!(?x, "agente: no se pudo ver la ventana de delante");
                            (None, None, None)
                        }
                        None => (None, None, None),
                    },
                    },
                };
                // **Un PDF entero de una vez**, si lo pide y cabe (solo con
                // un modelo que lee documentos: Claude).
                if adjunto.is_none() && lee_documentos && pdf_de_una_vez::pide_entero(&t) {
                    let todos = pdf_de_una_vez::de_los_chats(entorno.ubicacion.raiz());
                    let delante = ver::titulo_de_delante();
                    adjunto = pdf_de_una_vez::elegir(&todos, &t, delante.as_deref())
                        .and_then(pdf_de_una_vez::leer_si_cabe)
                        .map(|b| (b, "application/pdf".to_string()));
                }
                // Y siempre, que ventana tiene delante y la hora (con mañana y
                // el lunes ya resueltos).
                let hora = pindesk_ia::fechas::ahora_con_contexto(
                    pindesk_shell::entorno::ahora_utc_ms(),
                    crate::asistente::desfase_local_ms(),
                )
                .map(|h| format!("\n\n(Ahora: {h}, hora local del usuario.)"));
                // Hablado: si lo ve cortado, que conteste solo «◐» y se
                // espera a que siga (Android `5b9e1c6f`).
                let a_medias = hablado.then(|| {
                    format!(
                        "\n\n(Te lo dijo hablando: si ves que se cortó a medias y falta lo importante, contesta solo «{}» y nada más.)",
                        lo_que_dice::MARCA_A_MEDIAS
                    )
                });
                let oido_corregido = oido_corregido.map(|n| format!("\n\n({n})"));
                let nota: String = [ver::nota_de_delante(), vista, hora, a_medias, oido_corregido]
                    .into_iter()
                    .flatten()
                    .collect();
                let modelo = motor.map(|m| nucleo::ModeloDeAjustes {
                    motor: m,
                    parar: parar.clone(),
                    tope: Default::default(),
                });
                let mut pildora = nucleo::PildoraDeWindows {
                    textos: Catalogo::nuevo(idioma),
                    turno,
                    tx: tx_pasos,
                    despertar: despertar.clone(),
                    parar: parar.clone(),
                };
                let f = nucleo::hacer(
                    &mut la_app,
                    modelo.as_ref().map(|m| m as &dyn pindesk_agente::Modelo),
                    &mut pildora,
                    &memoria,
                    &t,
                    &pindesk_agente::planificador::Opciones {
                        // En modo Estudio, hablado se contesta para oirlo.
                        de_voz: hablado,
                        zona: con_zona,
                        imagen_sin_ver: zona_sin_ver,
                        ..nucleo::opciones(
                            (!nota.is_empty()).then_some(nota),
                            adjunto,
                            ve,
                            presupuesto,
                            captura,
                        )
                    },
                );
                tracing::info!(
                    motivo = ?f.motivo,
                    hechas = ?f.hechas,
                    vueltas = f.vueltas,
                    "agente: turno acabado"
                );
                let r = nucleo::para_la_hoja(&textos, &f, sin_modelo.as_deref());
                let _ = tx.send((turno, DelPedido::Fin(r)));
                despertar();
            });
        if hecho.is_err() {
            self.en_curso = None;
            self.pedido = None;
            self.aviso = Some(self.textos.t("agente-sin-asistente"));
        }
    }

    /// **Parar a la IA** (mantener el de arriba, Esc, la vigilancia): calla
    /// y cancela lo que este pidiendo o haciendo; lo hecho, hecho queda. El
    /// agente sigue encendido y el microfono como estaba: **con el agente
    /// encendido, se vuelve a escuchar** (Android 0.252, `f3d5331b`: antes de
    /// eso, alli quedaba quieto al volver el turno parado).
    fn parar_ia(&mut self) {
        use pindesk_voz::llamada::maquina_de_voz::{Fase, tras_parar};
        if let Some(s) = &mut self.sesion {
            s.callar();
        }
        self.cancelar_pedido();
        let siguiente = tras_parar(self.encendido, self.micro_silenciado);
        if siguiente == Fase::Escuchando {
            self.maquina.ir(siguiente, reloj_de_la_maquina());
            self.poner_seguida();
        }
    }

    /// **El boton «Marcar zona»** de la hoja: sin zona, la pide; con ella,
    /// la quita.
    fn tocar_zona(&mut self) {
        if zona::hay() {
            zona::quitar();
        } else {
            self.marcar_zona();
        }
    }

    /// **Pide la zona** con el recorte de la captura (la pildora vuelve con
    /// la hoja abierta al elegirla).
    fn marcar_zona(&mut self) {
        self.aviso = None;
        if !zona::pedir() {
            self.aviso = Some(format!("⚠ {}", self.textos.t("agente-zona-no-se-pudo")));
            self.hoja = true;
        }
    }

    fn contestar(&mut self, si: bool) {
        if let Some(q) = self.pregunta.take() {
            permiso::contestar(&q.proyecto, &q.nota, si);
            permiso::soltar_la_tarjeta(TARJETA);
        }
    }

    fn atender_sesion(&mut self) {
        let Some(s) = &mut self.sesion else {
            return;
        };
        for suceso in s.vuelta() {
            match suceso {
                // **Su propio eco a medias** no es el usuario: ni se ensena
                // ni para lo empezado.
                Suceso::Parcial(t) => {
                    let ms = self.ms();
                    if self.eco.es_eco(&t, true, ms) {
                        self.oido = None;
                    } else {
                        self.oido = Some(t);
                    }
                }
                Suceso::Oido(t) => {
                    self.oido = None;
                    // **¿Es su propio eco?** (Android 0.241): lo que acaba de
                    // decir el no es un pedido. Se tira y se sigue oyendo; dos
                    // seguidos, el cortafuegos pausa el microfono.
                    let ms = self.ms();
                    if self.eco.es_eco(&t, false, ms) {
                        self.descartar_eco();
                        continue;
                    }
                    self.ecos_seguidos = 0;
                    // **Volvio la voz del usuario** (lo oido tras el
                    // cancelador de eco que no es su eco): fuera la guardia.
                    self.salir_de_la_guardia("volvio la voz del usuario");
                    // Desde aqui se mide el turno: cuando callo, cuando se
                    // cerro su frase y el texto.
                    use pindesk_voz::llamada::latencia::{Hito, LatenciaDeVoz};
                    let mut l = LatenciaDeVoz::nueva();
                    let (callo, cerrada) = self
                        .sesion
                        .as_ref()
                        .map_or((None, None), SesionDeVoz::cierre);
                    if let Some(c) = callo {
                        l.marcar(Hito::Callo, c);
                    }
                    if let Some(c) = cerrada {
                        l.marcar(Hito::Turno, c);
                    }
                    if let Some(ms) = self.sesion.as_ref().map(SesionDeVoz::ms) {
                        l.marcar(Hito::Texto, ms);
                    }
                    self.latencia = Some(l);
                    self.al_oir(&t)
                }
                // Le hablaron encima: ya se callo; lo que quedara de esa
                // respuesta (y sus acciones) se cancela, y escucha.
                Suceso::Interrumpida => {
                    self.maquina.ir(
                        pindesk_voz::llamada::maquina_de_voz::Fase::Interrumpido,
                        reloj_de_la_maquina(),
                    );
                    self.aviso = None;
                    self.cancelar_pedido();
                }
                Suceso::NadaEntendido => {
                    self.oido = None;
                    self.aviso = Some(self.textos.t("agente-no-entendi"))
                }
                Suceso::SinOido => {
                    self.aviso = Some(self.textos.t("agente-sin-oido"));
                    self.hoja = true;
                }
                // Su plan no trae la voz en la nube (o se acabo la de hoy):
                // se dice una vez, y se oye con lo del PC.
                Suceso::SinNube(m) => {
                    self.aviso = Some(self.textos.t(m.clave_del_aviso()));
                }
            }
        }
    }

    fn atender_respuestas(&mut self) {
        while let Ok((turno, d)) = self.respuestas.1.try_recv() {
            if turno != self.turno {
                continue;
            }
            let r = match d {
                DelPedido::Texto(t) => {
                    self.medir(pindesk_voz::llamada::latencia::Hito::Token);
                    // Si el usuario esta hablando, no se le pisa.
                    if self
                        .sesion
                        .as_ref()
                        .is_some_and(SesionDeVoz::le_estan_hablando)
                    {
                        continue;
                    }
                    let (f, empieza) = match &mut self.voz {
                        Some(v) => v.texto(&t),
                        None => continue,
                    };
                    if empieza {
                        self.sesion().callar();
                    }
                    if !f.is_empty() {
                        self.medir(pindesk_voz::llamada::latencia::Hito::Trozo);
                        self.decir(f);
                    }
                    continue;
                }
                DelPedido::Herramienta => {
                    if let Some(v) = &mut self.voz {
                        v.herramienta();
                    }
                    continue;
                }
                DelPedido::Corregido(o) => {
                    self.al_corregir(o);
                    continue;
                }
                DelPedido::Fin(r) => r,
            };
            self.en_curso = None;
            let pedido = self.pedido.take();
            if let Some(q) = self.pregunta.take() {
                permiso::quitar(&q.proyecto, &q.nota);
            }
            // El modelo lo vio cortado: callado, se espera a que siga.
            if let (Ok(t), Some(p)) = (&r, &pedido)
                && lo_que_dice::es_marca_a_medias(t)
            {
                self.voz = None;
                self.oido = Some(p.clone());
                self.a_medias = Some((p.clone(), Instant::now()));
                continue;
            }
            match r {
                Ok(t) => {
                    // **El cortafuegos del bucle** (Android 0.241): casi la
                    // misma respuesta que la de hace poco es que se esta
                    // contestando a su propio eco. Queda escrita, no se dice,
                    // y el microfono se pausa hasta que lo toquen.
                    let ms = self.ms();
                    let repite = self.encendido && self.eco.repetiria(&t, ms);
                    self.eco.respondio(&t, ms);
                    if repite {
                        self.voz = None;
                        if let Some(s) = &mut self.sesion {
                            s.callar();
                        }
                        self.respuesta = Some(t);
                        self.hoja = true;
                        self.pausar_por_bucle();
                        continue;
                    }
                    let le_hablan = self
                        .sesion
                        .as_ref()
                        .is_some_and(SesionDeVoz::le_estan_hablando);
                    if le_hablan {
                        // Contesta mientras el usuario ya habla: no le pisa;
                        // lo deja escrito y le sigue oyendo.
                        self.voz = None;
                        self.hoja = true;
                    } else if let Some(mut v) = self.voz.take() {
                        let (f, de_cero) = v.fin(&t);
                        if de_cero {
                            self.sesion().callar();
                        }
                        if !f.is_empty() {
                            self.medir(pindesk_voz::llamada::latencia::Hito::Trozo);
                        }
                        self.decir(f);
                    } else {
                        // Sin voz, que se lea.
                        self.hoja = true;
                    }
                    self.respuesta = Some(t);
                }
                Err(e) => {
                    self.aviso = Some(format!("⚠ {e}"));
                    self.hoja = true;
                }
            }
        }
    }

    /// **Llego la version corregida** de lo pedido (Android 0.248, como el
    /// dictado): la hoja la ensena en lugar del texto rapido, lo que se una
    /// a este pedido parte de ella y su espera va a la latencia del turno.
    fn al_corregir(&mut self, o: motor::LoOido) {
        if let Some(p) = &mut self.pedido
            && *p != o.texto
        {
            tracing::debug!("agente: la hoja, con la version corregida");
            *p = o.texto;
        }
        if let (Some(v), Some(p)) = (&mut self.voz, &self.pedido) {
            v.pedido.clone_from(p);
        }
        if let (Some(l), Some(ms)) = (&mut self.latencia, o.esperado_ms) {
            l.correccion = Some(l.correccion.unwrap_or(0).max(ms));
            l.por_plazo |= o.por_plazo;
        }
    }

    /// Si hay que decidir algo en la hoja (un «Sí / No» o una propuesta).
    fn por_decidir(&self) -> bool {
        self.pregunta.is_some() || self.propuesta.is_some()
    }

    /// La propuesta de cambios que espera, si hay: abre la hoja sola.
    fn mirar_propuesta(&mut self) {
        let p = propuestas::primera();
        if p.as_ref().map(|p| p.id) != self.propuesta.as_ref().map(|p| p.id) && p.is_some() {
            self.hoja = true;
        }
        self.propuesta = p;
    }

    /// **Aceptar o rechazar** la propuesta que se ve.
    fn decidir_propuesta(&mut self, aceptar: bool) {
        let Some(p) = self.propuesta.take() else {
            return;
        };
        let mut args = fluent_bundle::FluentArgs::new();
        if aceptar {
            match propuestas::aceptar(p.id, &crate::asistente::acciones::mandar_a_pindesk()) {
                Ok(nombre) => {
                    args.set("nombre", nombre);
                    self.respuesta = Some(self.textos.t_args("agente-propuesta-aceptada", &args));
                }
                Err(e) => self.aviso = Some(format!("⚠ {e}")),
            }
        } else {
            propuestas::rechazar(p.id);
            args.set("nombre", p.nombre);
            self.respuesta = Some(self.textos.t_args("agente-propuesta-rechazada", &args));
        }
    }

    /// La pregunta de permiso del pedido en curso, si espera una: abre la
    /// hoja sola (Android: «una pregunta de confirmar la abre sola»).
    fn mirar_pregunta(&mut self) {
        if !self.pensando() {
            return;
        }
        let q = permiso::para_la_tarjeta(TARJETA);
        if q.is_some() && self.pregunta.is_none() {
            self.hoja = true;
        }
        self.pregunta = q;
    }
}

/// **Lo que contesta, con su Markdown**, renglon a renglon
/// (`pindesk_frase::agente::lineas`): los titulos en negrita y algo mas
/// grandes, las viñetas con su punto, lo numerado con su numero, el codigo
/// en la letra de ancho fijo.
fn pintar_markdown(p: &Pintor, md: &str, tz: RectF, e: f32, color: Color) {
    use pindesk_frase::agente::Tipo;
    let mut y = tz.y;
    for l in pindesk_frase::agente::lineas(md) {
        if y > tz.y + tz.alto {
            break;
        }
        let (tam, negrita, sangria, delante, familia) = match l.tipo {
            Tipo::Titulo(n) => (
                if n <= 2 { 16.0 } else { 15.0 },
                true,
                0.0,
                String::new(),
                "Segoe UI",
            ),
            Tipo::Vineta => (14.0, l.negrita, 16.0, "•".to_string(), "Segoe UI"),
            Tipo::Numero(k) => (14.0, l.negrita, 20.0, format!("{k}."), "Segoe UI"),
            Tipo::Cita => (14.0, false, 12.0, "│".to_string(), "Segoe UI"),
            Tipo::Codigo => (13.0, false, 0.0, String::new(), "Consolas"),
            Tipo::Normal => (14.0, l.negrita, 0.0, String::new(), "Segoe UI"),
        };
        let letra = pindesk_render::letras::Letra {
            familia,
            negrita,
            cursiva: l.tipo == Tipo::Cita,
            interlineado: None,
        };
        let tam = tam * e;
        if !delante.is_empty() {
            p.texto(&delante, tz.x, y, tam, color);
        }
        let x = tz.x + sangria * e;
        let ancho = (tz.ancho - sangria * e).max(1.0);
        p.texto_con_letra(&l.texto, x, y, tam, ancho, &letra, color);
        let (_, alto) = p.medir_con_letra(&l.texto, tam, ancho, &letra);
        y += alto.max(tam) + 4.0 * e;
    }
}

#[allow(clippy::too_many_arguments)] // lo que se pinta de la pildora
fn pintar(
    p: &Pintor,
    e: f32,
    t: &Catalogo,
    b: &Barra,
    z: &Zonas,
    alfa: f32,
    segundos: f32,
    reposo_s: f32,
    nivel: f32,
) {
    p.limpiar_transparente();
    let r = |z: &Zona| RectF {
        x: z.x * e,
        y: z.y * e,
        ancho: z.ancho * e,
        alto: z.alto * e,
    };
    let k = |c: Color| con_alfa(c, alfa);
    let animo = b.animo();
    use pindesk_render::icono::material as mi;

    // La pildora: el cristal con su borde claro.
    let pz = r(&z.pildora);
    let radio = pz.ancho / 2.0;
    p.rellenar_redondeado(pz, radio, k(tinta().cristal_borde));
    let dentro = RectF {
        x: pz.x + e,
        y: pz.y + e,
        ancho: pz.ancho - 2.0 * e,
        alto: pz.alto - 2.0 * e,
    };
    p.rellenar_redondeado(dentro, radio - e, k(tinta().cristal));

    // Arriba: encender o apagar el agente. Apagado, un aro tenue; encendido,
    // un disco del color de la app (mantenerlo: parar solo la respuesta).
    let az = r(&z.arriba);
    let c = (az.x + az.ancho / 2.0, az.y + az.alto / 2.0);
    let encendido = b.arriba() == Arriba::Apagar;
    if encendido {
        p.circulo(c, az.ancho / 2.0, k(tinta().azul));
    } else {
        p.circulo(c, az.ancho / 2.0, k(blanco(0.08)));
        p.anillo(c, az.ancho / 2.0 - 0.5 * e, e, k(blanco(0.22)));
    }
    let lado = 15.0 * e;
    let icono = RectF {
        x: c.0 - lado / 2.0,
        y: c.1 - lado / 2.0,
        ancho: lado,
        alto: lado,
    };
    let tono = if encendido {
        tinta().texto
    } else {
        blanco(0.62)
    };
    p.icono(&mi::POWER_SETTINGS_NEW, icono, k(tono));

    // En medio: «…», con el puntito si hay una pregunta esperando.
    let mz = r(&z.menu);
    let (cx, cy) = (mz.x + mz.ancho / 2.0, mz.y + mz.alto / 2.0);
    let l = 16.0 * e;
    p.icono(
        &mi::MORE_VERT,
        RectF {
            x: cx - l / 2.0,
            y: cy - l / 2.0,
            ancho: l,
            alto: l,
        },
        k(blanco(0.6)),
    );
    if b.por_decidir() {
        p.circulo((cx + 7.0 * e, cy - 9.0 * e), 3.0 * e, k(tinta().rojo));
    }

    // Abajo: el microfono.
    let iz = r(&z.micro);
    let radio = iz.ancho / 2.0;
    let centro = (iz.x + iz.ancho / 2.0, iz.y + iz.alto / 2.0);
    let micro = b.micro();
    if animo == Animo::Reposo && micro != Micro::EnEspera {
        // Solo el microfono: abierto, del color de la app; silenciado,
        // rojo con el microfono tachado.
        let l = 15.0 * e;
        let caja = RectF {
            x: centro.0 - l / 2.0,
            y: centro.1 - l / 2.0,
            ancho: l,
            alto: l,
        };
        if micro == Micro::Abierto {
            p.rellenar_redondeado(iz, radio, k(tinta().azul));
            p.icono(&mi::MIC, caja, k(tinta().texto));
        } else {
            p.rellenar_redondeado(iz, radio, k(con_alfa(tinta().rojo, 0.30)));
            p.anillo(centro, radio - 0.5 * e, e, k(con_alfa(tinta().rojo, 0.8)));
            p.icono(&mi::MIC_OFF, caja, k(blanco(1.0)));
        }
    } else if animo == Animo::Reposo {
        p.rellenar_redondeado(iz, radio, k(blanco(0.08)));
        // Respira unos segundos y se queda quieto.
        if reposo_s < 7.0 {
            let fase = 0.5 - 0.5 * (reposo_s * std::f32::consts::TAU / 2.4).cos();
            if fase > 0.01 {
                p.circulo_degradado(
                    centro,
                    radio * (1.1 + 0.4 * fase),
                    k(Color {
                        a: 0.45 * fase,
                        ..tinta().azul
                    }),
                    Color {
                        a: 0.0,
                        ..tinta().azul
                    },
                );
            }
        }
        p.anillo(centro, radio - 0.5 * e, e, k(blanco(0.22)));
        // Con el agente apagado, tenue: como quedara al encenderlo.
        let l = 15.0 * e;
        p.icono(
            if b.micro_silenciado {
                &mi::MIC_OFF
            } else {
                &mi::MIC
            },
            RectF {
                x: centro.0 - l / 2.0,
                y: centro.1 - l / 2.0,
                ancho: l,
                alto: l,
            },
            k(blanco(0.55)),
        );
    } else {
        // Alargado y del color de la app, con un brillo violeta arriba (o
        // rojo tenue, con el microfono silenciado: su voz sigue).
        let fondo = if micro == Micro::Silenciado {
            con_alfa(tinta().rojo, 0.30)
        } else {
            tinta().azul
        };
        p.rellenar_redondeado(iz, radio, k(fondo));
        p.circulo_degradado(
            (centro.0, iz.y + radio),
            radio * 1.2,
            k(Color {
                a: 0.8,
                ..tinta().violeta
            }),
            Color {
                a: 0.0,
                ..tinta().violeta
            },
        );
        match animo {
            Animo::Escuchando | Animo::Hablando => {
                let nivel = if animo == Animo::Hablando {
                    0.55 + 0.35 * (segundos * 7.0).sin().abs()
                } else {
                    nivel
                };
                ondas(p, iz, e, nivel, segundos, k(tinta().texto));
            }
            Animo::Pensando => anillo_pensando(p, centro, iz.ancho * 0.34, e, segundos, alfa),
            Animo::Reposo => {}
        }
    }

    // La hoja.
    let Some(h) = &z.hoja else {
        return;
    };
    let m = r(&h.marco);
    p.rellenar_redondeado(m, 16.0 * e, tinta().borde);
    p.rellenar_redondeado(
        RectF {
            x: m.x + e,
            y: m.y + e,
            ancho: m.ancho - 2.0 * e,
            alto: m.alto - 2.0 * e,
        },
        15.0 * e,
        tinta().fondo_hoja,
    );
    // La cabecera: lo que hace.
    let seguida = b.sesion.as_ref().is_some_and(SesionDeVoz::seguida);
    let titulo = match animo {
        Animo::Escuchando if b.hablar_pulsado => t.t("agente-escucho"),
        Animo::Escuchando if seguida => t.t("agente-escucho-seguido"),
        Animo::Escuchando => t.t("agente-escucho"),
        // Leyendo un escaneado: por que hoja va (`hojas_leidas`).
        Animo::Pensando => match crate::asistente::hojas_leidas::progreso() {
            Some((nombre, hoja, total)) => {
                let mut args = fluent_bundle::FluentArgs::new();
                args.set("nombre", nombre);
                args.set("hoja", hoja);
                args.set("total", total);
                t.t_args("agente-leyendo-pagina", &args)
            }
            None => t.t("agente-pensando"),
        },
        Animo::Hablando => t.t("agente-hablando"),
        Animo::Reposo if b.micro() == Micro::Silenciado => t.t("agente-estado-micro-silenciado"),
        // La zona marcada espera la pregunta.
        Animo::Reposo if zona::hay() => t.t("agente-zona-marcada"),
        Animo::Reposo => t.t("agente-titulo"),
    };
    p.texto(
        &titulo,
        m.x + 12.0 * e,
        m.y + 10.0 * e,
        12.5 * e,
        tinta().tenue,
    );
    let cz = r(&h.cerrar);
    let l = 16.0 * e;
    p.icono(
        &mi::CLOSE,
        RectF {
            x: cz.x + (cz.ancho - l) / 2.0,
            y: cz.y + (cz.alto - l) / 2.0,
            ancho: l,
            alto: l,
        },
        tinta().tenue,
    );
    // «Marcar zona»: marcada, en el color de la app (tocarla la quita).
    let zz = r(&h.zona);
    let marcada = zona::hay();
    if marcada {
        p.rellenar_redondeado(zz, 7.0 * e, tinta().azul);
    }
    p.icono(
        &mi::CROP_FREE,
        RectF {
            x: zz.x + (zz.ancho - l) / 2.0,
            y: zz.y + (zz.alto - l) / 2.0,
            ancho: l,
            alto: l,
        },
        if marcada {
            tinta().texto
        } else {
            tinta().tenue
        },
    );
    // Lo que dice.
    let (cuerpo, color) = if let Some(o) = b
        .oido
        .as_ref()
        .filter(|_| animo == Animo::Escuchando || b.a_medias.is_some())
    {
        // Lo que va oyendo, mientras se le habla.
        (format!("{o}…"), tinta().texto)
    } else if let Some(q) = &b.pregunta {
        (q.texto.clone(), tinta().texto)
    } else if let Some(pr) = &b.propuesta {
        // Lo que cambia, uno por renglon.
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("nombre", pr.nombre.clone());
        let mut c = t.t_args("agente-propuesta-titulo", &args);
        if let Some(m) = pr.motivo.as_deref().filter(|m| !m.trim().is_empty()) {
            c.push_str(&format!(" {}", m.trim()));
        }
        for x in &pr.cambios {
            c.push_str(&format!("\n• {x}"));
        }
        (c, tinta().texto)
    } else if let Some(a) = &b.aviso {
        (a.clone(), tinta().texto)
    } else if let Some(q) = &b.pedido {
        (format!("«{q}»"), tinta().tenue)
    } else if let Some(r) = &b.respuesta {
        (r.clone(), tinta().texto)
    } else {
        (t.t("agente-ayuda-botones"), tinta().tenue)
    };
    let tz = r(&h.texto);
    // La respuesta con su Markdown (Android `d4e17f85`): titulos, viñetas y
    // negritas; lo demas, tal cual.
    let con_marcas = b.respuesta.as_deref() == Some(cuerpo.as_str())
        && pindesk_frase::agente::tiene_marcas(&cuerpo);
    p.con_recorte(tz, |p| {
        if con_marcas {
            pintar_markdown(p, &cuerpo, tz, e, color);
        } else {
            p.texto_ajustado(&cuerpo, tz.x, tz.y, 14.0 * e, tz.ancho, color)
        }
    });
    // El «Sí / No» de una pregunta, o «Aceptar / Rechazar» de una propuesta.
    let botones = if b.pregunta.is_some() {
        Some(("aviso-ia-si", "aviso-ia-no"))
    } else if b.propuesta.is_some() {
        Some(("agente-aceptar", "agente-rechazar"))
    } else {
        None
    };
    if let Some((si, no)) = botones {
        for (zona, clave, fondo) in [(&h.si, si, tinta().azul), (&h.no, no, tinta().campo)] {
            let rz = r(zona);
            p.rellenar_redondeado(rz, 8.0 * e, fondo);
            let texto = t.t(clave);
            let (w, hh) = p.medir_texto(&texto, 13.0 * e);
            p.texto(
                &texto,
                rz.x + (rz.ancho - w) / 2.0,
                rz.y + (rz.alto - hh) / 2.0,
                13.0 * e,
                tinta().texto,
            );
        }
    }
    // Abajo: la caja, el microfono de una frase y enviar.
    let caja = r(&h.caja);
    p.rellenar_redondeado(caja, 10.0 * e, tinta().campo);
    let hueco = RectF {
        x: caja.x + 12.0 * e,
        y: caja.y,
        ancho: caja.ancho - 24.0 * e,
        alto: caja.alto,
    };
    b.caja.pintar(
        p,
        caja,
        hueco,
        14.0 * e,
        &t.t("agente-invitacion"),
        &colores(),
        true,
        Instant::now(),
    );
    let lado = 22.0 * e;
    let centrado = |r: RectF| RectF {
        x: r.x + (r.ancho - lado) / 2.0,
        y: r.y + (r.alto - lado) / 2.0,
        ancho: lado,
        alto: lado,
    };
    let hz = r(&h.hablar);
    p.rellenar_redondeado(
        hz,
        10.0 * e,
        if b.hablar_pulsado {
            tinta().rojo
        } else {
            tinta().campo
        },
    );
    p.icono(&mi::MIC, centrado(hz), tinta().texto);
    let ez = r(&h.enviar);
    p.rellenar_redondeado(ez, 10.0 * e, tinta().azul);
    p.icono(&mi::SEND, centrado(ez), tinta().texto);
}

/// **El asa de la pildora recogida** (Android `LoQueHayDebajo.ASA_ANCHO`):
/// una barrita del cristal de la pildora, con su borde, que ocupa la ventana.
fn pintar_asa(p: &Pintor, ancho: f32, alto: f32) {
    p.limpiar_transparente();
    let r = RectF {
        x: 0.0,
        y: 0.0,
        ancho,
        alto,
    };
    p.rellenar_redondeado(r, ancho / 2.0, tinta().cristal_borde);
    let dentro = RectF {
        x: 1.0,
        y: 1.0,
        ancho: (ancho - 2.0).max(0.0),
        alto: (alto - 2.0).max(0.0),
    };
    p.rellenar_redondeado(dentro, dentro.ancho / 2.0, tinta().cristal);
}

/// Cuatro barras, mas altas cuanto mas suena (`nivel` de 0 a 1), con un
/// vaiven propio cada una (Android `ondas`).
fn ondas(p: &Pintor, r: RectF, e: f32, nivel: f32, t: f32, color: Color) {
    let perfil = [0.55, 1.0, 0.8, 0.5];
    let (ancho, hueco) = (3.0 * e, 3.0 * e);
    let total = perfil.len() as f32 * ancho + (perfil.len() as f32 - 1.0) * hueco;
    let x0 = r.x + (r.ancho - total) / 2.0;
    let tope = r.alto * 0.62;
    for (i, f) in perfil.iter().enumerate() {
        let vaiven = 0.75 + 0.25 * (t * 9.0 + i as f32 * 1.3).sin();
        let h = (tope * (0.16 + 0.84 * nivel.clamp(0.0, 1.0) * f * vaiven)).max(ancho);
        p.rellenar_redondeado(
            RectF {
                x: x0 + i as f32 * (ancho + hueco),
                y: r.y + (r.alto - h) / 2.0,
                ancho,
                alto: h,
            },
            ancho / 2.0,
            color,
        );
    }
}

/// Un anillo de puntos que gira, cada uno mas tenue que el anterior
/// (pensando).
fn anillo_pensando(p: &Pintor, c: (f32, f32), radio: f32, e: f32, t: f32, alfa: f32) {
    let n = 10;
    let giro = t * 5.2;
    for i in 0..n {
        let a = giro - i as f32 * std::f32::consts::TAU / n as f32;
        let x = c.0 + radio * a.cos();
        let y = c.1 + radio * a.sin();
        let fuerza = 1.0 - i as f32 / n as f32;
        p.circulo((x, y), 1.6 * e, blanco(0.95 * fuerza * alfa));
    }
}

/// El monitor donde nace la pildora: el del raton.
fn monitor_de_ahora() -> Result<pindesk_geom::monitores::Monitor> {
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    Ok(monitores
        .monitor_en(pindesk_shell::posicion_del_cursor())
        .or_else(|| monitores.principal())
        .context("sin monitor")?
        .to_owned())
}

fn bucle(recursos: &Recursos, textos: &Catalogo, app: &DeLaApp, con_voz: bool) -> Result<()> {
    let monitor = monitor_de_ahora()?;
    let e = monitor.escala_por_cien as f32 / 100.0;
    let trabajo = monitor.area_trabajo;
    let hoja = true;
    let mut marco = pildora::marco(
        trabajo,
        e,
        hoja,
        crate::ventana_chat::isla_en_pantalla(),
        crate::ventana_chat::barra_de_sonido_en_pantalla(),
    );
    let mut ventana = VentanaOverlay::nueva(marco).context("no se pudo abrir la pildora")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(
        &motor,
        &recursos.d3d(),
        ventana.handle(),
        marco.ancho,
        marco.alto,
    )
    .context("sin superficie para la pildora")?;
    ventana.mostrar();
    // Que no salga en lo que fotografia (`ver`) ni en las capturas.
    ventana.excluir_de_capturas();
    ventana.poner_siempre_encima(true);
    ventana.traer_encima();
    if !SIN_FOCO.swap(false, Ordering::SeqCst) {
        ventana.enfocar();
    }
    let hwnd = ventana.handle().0 as isize;
    ABIERTA.store(hwnd, Ordering::SeqCst);
    PEDIR_HOJA.store(false, Ordering::SeqCst);
    PEDIR_CERRAR.store(false, Ordering::SeqCst);
    let despertar: Arc<dyn Fn() + Send + Sync> =
        Arc::new(move || pindesk_shell::overlay::despertar(hwnd));
    let mut b = Barra {
        textos,
        app,
        con_voz,
        caja: CajaLinea::nueva().con_maximo(2_000),
        respuesta: None,
        aviso: None,
        pedido: None,
        hoja,
        sesion: None,
        respuestas: channel(),
        voz: None,
        despertar,
        turno: 0,
        en_curso: None,
        pregunta: None,
        propuesta: None,
        hablar_pulsado: false,
        oido: None,
        a_medias: None,
        enviado_en: None,
        latencia: None,
        memoria: Default::default(),
        encendido: false,
        micro_silenciado: false,
        eco: Default::default(),
        ecos_seguidos: 0,
        en_guardia_hasta: None,
        maquina: pindesk_voz::llamada::maquina_de_voz::MaquinaDeVoz::nueva(
            reloj_de_la_maquina(),
            Default::default(),
        ),
        vigilado_en: 0,
        arriba_pulsado: None,
    };
    let inicio = Instant::now();
    let mut tenue = pildora::Tenue::default();
    let mut reposo_desde = Instant::now();
    let mut animo_antes = Animo::Reposo;
    let mut nivel = 0.0f32;
    let mut vivo = true;
    let mut ritmo = pildora::Ritmo::default();
    // Con las animaciones de Windows quitadas, todo quieto (Android
    // `PildoraDelAgente.quieta()`).
    let quieta = pindesk_shell::entorno::animaciones_quitadas();
    // **Se aparta de lo que se toca** (Android 0.249, `LoQueHayDebajo`): con
    // el raton cerca de algo que se toca debajo de su sitio, se recoge en un
    // asa pegada al canto; pasar por el asa la saca un rato.
    let mirador = pindesk_shell::lo_que_hay_debajo::LoQueHayDebajo::nuevo(ventana.handle());
    let mut apartar = debajo::Apartar::default();
    let mut pedido_debajo: Option<Instant> = None;
    let mut recogida = false;
    tracing::info!("pildora del agente abierta");
    while vivo {
        pindesk_shell::overlay::bombear_pendientes();
        if PEDIR_HOJA.swap(false, Ordering::SeqCst) {
            b.hoja = true;
            ventana.enfocar();
        }
        if PEDIR_CERRAR.swap(false, Ordering::SeqCst) {
            break;
        }
        let activa = b.animo() != Animo::Reposo;
        let z = pildora::zonas(b.hoja, activa);
        // Lo que llega y cambia lo que se ve (no el raton moviendose encima,
        // que espera al paso del reloj).
        let mut cambio = false;
        let mut movido = false;
        for (h, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if h != ventana.handle() {
                continue;
            }
            if matches!(ev, EventoOverlay::RatonMovido(_)) {
                movido = true;
            } else {
                cambio = true;
            }
            let fisico = |p: Punto| Punto {
                x: p.x - marco.x,
                y: p.y - marco.y,
            };
            let logico = |p: Punto| ((p.x - marco.x) as f32 / e, (p.y - marco.y) as f32 / e);
            match ev {
                EventoOverlay::Cerrar => vivo = false,
                EventoOverlay::RatonMovido(p) => {
                    b.caja.arrastrar(fisico(p));
                }
                // Recogida, la ventana es el asa: pulsarla la saca.
                EventoOverlay::BotonPulsado(_) if recogida => {
                    apartar.a_mano(inicio.elapsed().as_millis() as u64);
                }
                EventoOverlay::BotonPulsado(p) => {
                    let l = logico(p);
                    if z.arriba.dentro(l) {
                        // Al soltar: tocarlo enciende o apaga; mantenerlo
                        // (mas abajo, en la vuelta) para solo la respuesta.
                        b.arriba_pulsado = Some((Instant::now(), false));
                        ventana.capturar_raton();
                    } else if z.micro.dentro(l) {
                        b.tocar_abajo();
                    } else if z.menu.dentro(l) || z.pildora.dentro(l) {
                        b.hoja = !b.hoja;
                        if b.hoja {
                            ventana.enfocar();
                        }
                    } else if let Some(o) = &z.hoja {
                        if o.cerrar.dentro(l) {
                            b.hoja = false;
                        } else if o.zona.dentro(l) {
                            b.tocar_zona();
                        } else if b.pregunta.is_some() && o.si.dentro(l) {
                            b.contestar(true);
                        } else if b.pregunta.is_some() && o.no.dentro(l) {
                            b.contestar(false);
                        } else if b.propuesta.is_some() && o.si.dentro(l) {
                            b.decidir_propuesta(true);
                        } else if b.propuesta.is_some() && o.no.dentro(l) {
                            b.decidir_propuesta(false);
                        } else if o.hablar.dentro(l) {
                            b.hablar_pulsado = true;
                            b.aviso = None;
                            b.sesion().pulsar();
                        } else if o.enviar.dentro(l) {
                            let t = b.caja.texto().to_string();
                            b.enviar(&t, false);
                        } else {
                            let shift = pindesk_shell::entrada::modificadores_pulsados().shift;
                            if b.caja.pulsar(fisico(p), shift, Instant::now()) {
                                ventana.capturar_raton();
                            }
                        }
                    }
                }
                EventoOverlay::BotonSoltado(p) => {
                    if let Some((_, mantenido)) = b.arriba_pulsado.take() {
                        ventana.soltar_raton();
                        if !mantenido && z.arriba.dentro(logico(p)) {
                            b.tocar_arriba();
                        }
                    }
                    if std::mem::take(&mut b.hablar_pulsado) {
                        b.sesion().soltar();
                    }
                    if b.caja.soltar_raton() {
                        ventana.soltar_raton();
                    }
                }
                EventoOverlay::Caracter(c) => {
                    if !c.is_control() {
                        b.hoja = true;
                        b.caja.caracter(c);
                    }
                }
                EventoOverlay::Tecla {
                    vk, shift, ctrl, ..
                } => match vk {
                    VK_ENTRAR => {
                        let t = b.caja.texto().to_string();
                        b.enviar(&t, false);
                    }
                    VK_ESCAPE => {
                        // Primero para la respuesta (como mantener el de
                        // arriba: calla y cancela lo que hacia); si no hacia
                        // nada, se cierra la hoja; sin hoja, la pildora.
                        let hablando = b.sesion.as_ref().is_some_and(SesionDeVoz::hablando);
                        if hablando || b.pensando() {
                            b.parar_ia();
                        } else if b.hoja {
                            b.hoja = false;
                        } else {
                            vivo = false;
                        }
                    }
                    // Ctrl+Espacio: empezar y acabar de hablar.
                    VK_ESPACIO if ctrl => {
                        if b.sesion.as_ref().is_some_and(SesionDeVoz::escuchando) {
                            b.sesion().soltar();
                        } else {
                            b.aviso = None;
                            b.sesion().pulsar();
                        }
                    }
                    _ => {
                        let mut pp = PortapapelesWindows;
                        let _ = b.caja.tecla(vk, shift, ctrl, &mut pp);
                    }
                },
                _ => {}
            }
        }
        // **Mantener el de arriba**: parar solo la respuesta de ahora, sin
        // apagar el agente.
        if let Some((desde, mantenido)) = &mut b.arriba_pulsado
            && !*mantenido
            && desde.elapsed() >= MANTENER_ARRIBA
        {
            *mantenido = true;
            b.parar_ia();
        }
        b.atender_respuestas();
        b.atender_sesion();
        b.vigilar();
        b.medir_lo_que_suena();
        b.mirar_pregunta();
        b.mirar_a_medias();
        b.mirar_propuesta();

        // Donde va: abajo a la izquierda, sobre la caja del chat si la pisa,
        // con la hoja o sin ella.
        let sitio = pildora::marco(
            trabajo,
            e,
            b.hoja,
            crate::ventana_chat::isla_en_pantalla(),
            crate::ventana_chat::barra_de_sonido_en_pantalla(),
        );
        // Recogida en su asa si hay algo que se toca debajo con el raton
        // cerca (y el agente no esta a lo suyo).
        let ms_ahora = inicio.elapsed().as_millis() as u64;
        let raton = pindesk_shell::posicion_del_cursor();
        let a_lo_suyo =
            b.animo() != Animo::Reposo || b.por_decidir() || b.hoja || b.arriba_pulsado.is_some();
        let asa = debajo::asa(sitio, trabajo, e);
        if (recogida && asa.contiene(raton))
            || (!recogida && apartar.fuera_a_mano(ms_ahora) && sitio.contiene(raton))
        {
            apartar.a_mano(ms_ahora);
        }
        let cerca = !a_lo_suyo && debajo::cerca(sitio, raton, e);
        if cerca
            && let Some(m) = &mirador
            && pedido_debajo.is_none_or(|t| t.elapsed().as_millis() as u64 >= debajo::CADA_MS)
        {
            m.pedir(sitio, ventana.handle());
            pedido_debajo = Some(Instant::now());
        }
        let hay = cerca
            && mirador.as_ref().and_then(|m| m.visto()).is_some_and(|v| {
                v.sitio == sitio
                    && (v.cuando.elapsed().as_millis() as u64) < debajo::VALE_MS
                    && debajo::hay_algo_que_se_toca(
                        sitio,
                        v.ventana,
                        &v.elementos
                            .iter()
                            .map(|&(rect, se_toca)| debajo::Elemento { rect, se_toca })
                            .collect::<Vec<_>>(),
                    )
            });
        apartar.mirar(hay, ms_ahora);
        let antes = recogida;
        recogida = apartar.recogida(a_lo_suyo, ms_ahora);
        if recogida != antes {
            cambio = true;
        }
        let nuevo = if recogida { asa } else { sitio };
        if nuevo != marco {
            if (nuevo.ancho, nuevo.alto) != (marco.ancho, marco.alto)
                && let Err(x) = superficie.redimensionar(nuevo.ancho, nuevo.alto)
            {
                tracing::debug!(?x, "pildora: no cambio de tamano");
            }
            ventana.mover(nuevo);
            marco = nuevo;
        }

        // Lo que se ve: tenue en reposo y sin el raton encima.
        let animo = b.animo();
        if animo != animo_antes {
            animo_antes = animo;
            if animo == Animo::Reposo {
                reposo_desde = Instant::now();
            }
        }
        let encima = marco.contiene(pindesk_shell::posicion_del_cursor());
        let reposo = animo == Animo::Reposo && !encima && !b.por_decidir() && !b.hoja;
        let ms = inicio.elapsed().as_millis() as u64;
        let alfa = tenue.alfa(reposo, ms);
        let medido = b.sesion.as_ref().map_or(0.0, SesionDeVoz::nivel);
        nivel += (medido - nivel) * 0.35;
        // Quieta: sin movimiento (ni la respiracion ni las ondas que van
        // solas), lo que cambia se pinta igual.
        let (segundos, reposo_s) = if quieta {
            (0.0, 60.0)
        } else {
            (
                inicio.elapsed().as_secs_f32(),
                reposo_desde.elapsed().as_secs_f32(),
            )
        };
        // Recogida no se mueve nada: el asa es quieta.
        let rapido = !recogida
            && (animo != Animo::Reposo
                || b.arriba_pulsado.is_some()
                || b.sesion.as_ref().is_some_and(SesionDeVoz::activa)
                || tenue.moviendose()
                || b.a_medias.is_some()
                || reposo_s < 7.0
                || movido);
        let z = pildora::zonas(b.hoja, animo != Animo::Reposo);
        // Los pasos, en la rejilla del reloj comun (`reloj_decorativo`).
        let comun = pindesk_sistema::reloj_decorativo::ahora_ms();
        if ritmo.pintar(comun, cambio, rapido)
            && let Ok(d) = superficie.empezar(&motor)
        {
            let _ = motor.dibujar(&d, |p: &Pintor| {
                if recogida {
                    pintar_asa(p, marco.ancho as f32, marco.alto as f32);
                } else {
                    pintar(p, e, textos, &b, &z, alfa, segundos, reposo_s, nivel)
                }
            });
            let _ = superficie.presentar();
        }
        // **Al paso del reloj** (Android 0.241): lo que falta hasta el
        // proximo paso, no un repintado por vuelta.
        let mut dormir = ritmo.dormir_ms(pindesk_sistema::reloj_decorativo::ahora_ms(), rapido);
        // Con el raton cerca o recogida, se mira a menudo (para apartarse y
        // volver a tiempo).
        if cerca || recogida {
            dormir = dormir.min(debajo::CADA_MS);
        }
        pindesk_shell::overlay::esperar_eventos(Some(
            dormir.max(u64::from(pindesk_sistema::ritmo::TOPE_DE_FOTOGRAMA_MS) + 1) as u32,
        ));
    }
    b.parar_ia();
    drop(b);
    ventana.ocultar();
    tracing::info!("pildora del agente cerrada");
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_se_dice_en_voz_alta_es_corto_y_sin_marcas() {
        assert_eq!(
            para_decir("**Hecho.** Abro las tareas."),
            "Hecho. Abro las tareas."
        );
        let largo = format!(
            "{} Fin.",
            "Una frase bastante larga para la prueba. ".repeat(20)
        );
        let d = para_decir(&largo);
        assert!(d.chars().count() <= DECIR_MAXIMO);
        assert!(d.ends_with('.'));
    }

    #[test]
    fn el_boton_de_arriba_enciende_o_apaga() {
        // Apagado y quieto: encender.
        assert_eq!(arriba_de(false, false, false), Arriba::Encender);
        // Encendido, o trabajando en algo escrito, o diciendo algo: apagar.
        assert_eq!(arriba_de(true, false, false), Arriba::Apagar);
        assert_eq!(arriba_de(false, true, false), Arriba::Apagar);
        assert_eq!(arriba_de(false, false, true), Arriba::Apagar);
    }

    #[test]
    fn el_microfono_de_abajo_se_ve_abierto_silenciado_o_en_espera() {
        assert_eq!(micro_de(true, false), Micro::Abierto);
        assert_eq!(micro_de(true, true), Micro::Silenciado);
        // Con el agente apagado, como quedara al encenderlo.
        assert_eq!(micro_de(false, false), Micro::EnEspera);
        assert_eq!(micro_de(false, true), Micro::EnEspera);
    }
}
