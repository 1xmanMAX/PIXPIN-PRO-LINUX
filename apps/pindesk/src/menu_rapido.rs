//! **El menu rapido** (Android `a5de7b91`): en el movil sale con los botones
//! de volumen; en el PC, con un atajo global (`Ctrl+Alt+Q` de fabrica, el
//! comando `menu-rapido` de Ajustes › Atajos). Es el menu de Windows donde
//! este el raton, con lo que se quiere hacer deprisa y sin abrir nada:
//!
//! - **Nota de voz de fondo**: el microfono flotante, a «Mensajes guardados»
//!   (siempre a la vista, con el tiempo; un clic la para y la guarda, Esc la
//!   tira).
//! - **Tarea al Inbox**: una ventanita con la caja, dictar y **como avisa**
//!   (nivel 1, 2 o 3) y, si llama, **el dia y la hora con ruedas que giran**
//!   ([`ventanita`], «Menú rápido 2» de Android, `28ca0568` y `bd3da91b`).
//!   Lo escrito se entiende como en Tareas (la hora, la urgencia, las
//!   #etiquetas).
//! - **Orden a la IA sin preguntas** («crea una tarea para mañana a las 9 y
//!   llámame»): una ventanita sin cabecera con la caja, dictar y «Enviar»;
//!   el agente la hace de fondo sin preguntar nada
//!   (`pindesk_agente::sin_preguntas`) y lo que hizo va a «Mensajes
//!   guardados», con un aviso.
//! - **Grabar reunion**: la grabacion de clases y reuniones de siempre.
//! - **Leccion aprendida** (29-nov-2026): la ficha de «Nueva lección» de
//!   siempre, con su dictado y su proyecto.
//! - **Pinear lo copiado** (6-dic-2026, la primera): el comando
//!   `pinear-portapapeles` de siempre, para todo lo copiado (imagen,
//!   archivos, texto, una palabra magica como «timer 5m»;
//!   `pindesk_store::lo_copiado`). Sin nada copiado abre una cajita donde se
//!   escribe lo que se quiere dejar flotando ([`pin_de_texto`]): ensena las
//!   palabras magicas y dice que va a salir.
//!
//! La foto rapida del movil no tiene sentido en el PC: para eso esta la
//! captura de siempre (`Ctrl+Alt+X`). Lo del telefono bloqueado tampoco.

mod ventanita;

use pindesk_store::{Catalogo, Idioma, Ubicacion};
use serde_json::json;

const VOZ: u32 = 1;
const TAREA: u32 = 2;
const IA: u32 = 3;
const REUNION: u32 = 4;
const LECCION: u32 = 5;
const PIN: u32 = 6;

/// La funcion de cada entrada (la de `AccionRapida` de Android).
fn funcion_de(id: u32) -> Option<&'static str> {
    use pindesk_cuenta::ids;
    match id {
        VOZ | REUNION => Some(ids::GRABAR),
        TAREA => Some(ids::TAREAS),
        IA => Some(ids::ASISTENTE),
        LECCION => Some(ids::LECCIONES),
        PIN => Some(ids::PINES),
        _ => None,
    }
}

/// Las entradas del menu, en su orden.
fn entradas(t: &Catalogo) -> Vec<pindesk_shell::exportar::EntradaMenu> {
    [
        (PIN, "mr-pin-copiado"),
        (VOZ, "mr-voz"),
        (TAREA, "mr-tarea"),
        (IA, "mr-ia"),
        (REUNION, "mr-reunion"),
        (LECCION, "mr-leccion"),
    ]
    .into_iter()
    // Cada una con su funcion, como en Android: lo oculto en el catalogo y,
    // desde Android 0.278, lo apagado en «Funciones que uso».
    .filter(|(id, _)| crate::funciones_que_uso::se_ensena(funcion_de(*id)))
    .map(|(id, clave)| pindesk_shell::exportar::EntradaMenu {
        id,
        texto: t.t(clave),
    })
    .collect()
}

/// **Saca el menu** donde este el raton y hace lo elegido. Vuelve en
/// seguida: lo que tarda (la caja, la IA) va en su hilo.
pub fn abrir(
    hwnd: windows::Win32::Foundation::HWND,
    textos: &Catalogo,
    idioma: Idioma,
    ubicacion: &Ubicacion,
    aparato: &str,
) {
    let p = pindesk_shell::posicion_del_cursor();
    let Some(elegida) = pindesk_shell::exportar::menu_emergente(hwnd, p.x, p.y, &entradas(textos))
    else {
        return;
    };
    let raiz = ubicacion.raiz().to_path_buf();
    match elegida {
        VOZ => {
            let ahora = pindesk_shell::entorno::ahora_utc_ms();
            match crate::pedidos::ficha_de(&raiz, None, aparato, ahora) {
                Ok(f) => crate::ventana_chat::grabar_flotante(
                    textos,
                    raiz,
                    f.id,
                    aparato.to_string(),
                    textos.t("mr-voz-nombre"),
                ),
                Err(e) => tracing::warn!(?e, "menu rapido: sin «Mensajes guardados»"),
            }
        }
        TAREA => tarea(idioma, ubicacion.clone(), aparato.to_string()),
        IA => orden(idioma, ubicacion.clone()),
        REUNION => crate::ventana_chat::grabar_clase(textos, ubicacion, idioma, aparato, None),
        LECCION => crate::lecciones::nueva(ubicacion.clone(), idioma, aparato, None, None, None),
        // Lo hace la ventana principal, como el atajo y la bandeja: alli
        // viven los pines.
        PIN => {
            let id = pindesk_store::comandos::Comando::PinearPortapapeles.id();
            if !pindesk_shell::mensajero::pedir_ventana_principal(id) {
                tracing::warn!("menu rapido: la ventana principal no recogio «Pinear lo copiado»");
            }
        }
        _ => {}
    }
}

/// Lo escrito en la cajita del pin de texto, esperando a que la ventana
/// principal (la que tiene los pines) lo recoja.
static PINES_DE_TEXTO: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// **La cajita de «Pinear lo copiado»**, cuando no hay nada copiado: en su
/// hilo y, al aceptar, lo escrito a la ventana principal `hwnd_app`, que lo
/// saca con `Pines::pinear_texto` (nota, o la herramienta de su palabra
/// magica).
pub fn pin_de_texto(hwnd_app: isize, idioma: Idioma, ubicacion: Ubicacion) {
    let lanzado = std::thread::Builder::new()
        .name("pin-de-texto".into())
        .spawn(move || {
            let rx = ventanita::abrir(ventanita::Modo::Pin, ubicacion, idioma);
            let Ok(Some(hecho)) = rx.recv() else { return };
            if let Ok(mut v) = PINES_DE_TEXTO.lock() {
                v.push(hecho.texto);
            }
            pindesk_shell::ventana::despertar(windows::Win32::Foundation::HWND(hwnd_app as *mut _));
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar la caja del pin de texto");
    }
}

/// **Apunta un texto para salir como pin** (desde el hilo principal: la
/// bandeja temporal, al abrir un texto copiado con doble clic). Sale en la
/// misma vuelta, por [`tomar_pines_de_texto`].
pub fn encolar_pin_de_texto(texto: String) {
    if let Ok(mut v) = PINES_DE_TEXTO.lock() {
        v.push(texto);
    }
}

/// Lo que espera a salir como pin (lo vacia).
pub fn tomar_pines_de_texto() -> Vec<String> {
    PINES_DE_TEXTO
        .lock()
        .map(|mut v| std::mem::take(&mut *v))
        .unwrap_or_default()
}

/// Un aviso de Windows (sin el, nada: lo importante ya esta guardado).
fn avisar(titulo: String, texto: String) {
    let toast = pindesk_shell::notificacion::Toast {
        titulo,
        texto,
        al_pulsar: Some(json!({"pindesk": 1, "accion": "ventana_principal"})),
        ..Default::default()
    };
    pindesk_shell::notificacion::mostrar_o(toast, |_| {});
}

fn con(t: &Catalogo, clave: &str, k: &str, v: &str) -> String {
    let mut a = fluent_bundle::FluentArgs::new();
    a.set(k, v.to_string());
    t.t_args(clave, &a)
}

/// **Una tarea al Inbox**, con su nivel y, si llama, su dia y su hora (la
/// [`ventanita`]).
fn tarea(idioma: Idioma, ubicacion: Ubicacion, aparato: String) {
    let lanzado = std::thread::Builder::new()
        .name("menu-rapido-tarea".into())
        .spawn(move || {
            let t = Catalogo::nuevo(idioma);
            let nivel = crate::avisos_de_tareas::ajustes().nivel().numero();
            let rx = ventanita::abrir(ventanita::Modo::Tarea { nivel }, ubicacion.clone(), idioma);
            let Ok(Some(hecho)) = rx.recv() else { return };
            let raiz = ubicacion.raiz().to_path_buf();
            let ahora = crate::tareas::frase::ahora();
            let mut texto = crate::tareas::frase::a_guardar(&hecho.texto, false, ahora);
            // La hora de la llamada manda sobre la que se entendiera al escribir.
            if let Some(m) = hecho.hora {
                texto = crate::tareas::con_hora(&texto, m);
            }
            let con_hora = hecho.hora.is_some()
                || crate::tareas::frase::leer(&hecho.texto, ahora)
                    .hora
                    .is_some();
            match crate::tareas::apuntar_con(&raiz, &aparato, &texto, &[]) {
                Ok(lista) => {
                    // Su nivel: el de la tarea recien anadida (la ultima).
                    if let Some(n) = pindesk_frase::avisos::Nivel::de_numero(hecho.nivel)
                        && let Some(tt) = pindesk_proyecto::mini::leer_tareas(&lista.texto).last()
                        && let Err(e) =
                            crate::avisos_de_tareas::poner_nivel(&raiz, &lista.id, &tt.texto, n)
                    {
                        tracing::warn!(?e, "menu rapido: no se guardo el nivel de la tarea");
                    }
                    if con_hora {
                        crate::recordatorios::releer(&raiz);
                    }
                    crate::tareas::refrescar();
                    crate::ventana_chat::refrescar();
                    let titulo = crate::tareas::frase::marcas(&texto).titulo;
                    avisar(
                        t.t("mr-tarea"),
                        con(&t, "mr-tarea-apuntada", "tarea", &titulo),
                    );
                }
                Err(e) => {
                    tracing::warn!(?e, "menu rapido: la tarea no se apunto");
                    avisar(t.t("mr-tarea"), e.aviso(&t));
                }
            }
        });
    if let Err(e) = lanzado {
        tracing::warn!(
            ?e,
            "menu rapido: no se pudo lanzar la ventanita de la tarea"
        );
    }
}

/// **Una orden a la IA sin preguntas**: la ventanita, la IA de fondo y el
/// resultado en «Mensajes guardados».
fn orden(idioma: Idioma, ubicacion: Ubicacion) {
    let lanzado = std::thread::Builder::new()
        .name("menu-rapido-ia".into())
        .spawn(move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let t = Catalogo::nuevo(idioma);
            let rx = ventanita::abrir(ventanita::Modo::Orden, ubicacion.clone(), idioma);
            let Ok(Some(hecho)) = rx.recv() else { return };
            let orden = hecho.texto.trim().to_string();
            if orden.is_empty() {
                return;
            }
            let corta: String = orden.chars().take(80).collect();
            avisar(t.t("mr-ia"), con(&t, "mr-ia-trabajando", "orden", &corta));
            let resultado =
                match crate::agente_global::orden_sin_preguntas(&ubicacion, idioma, &orden) {
                    Ok(r) => r,
                    Err(motivo) => con(&t, "mr-ia-fallo", "motivo", &motivo),
                };
            let texto = format!(
                "{}\n\n{}",
                con(&t, "mr-ia-nota", "orden", &orden),
                resultado
            );
            // A «Mensajes guardados», por el mismo camino que lo de PixAgent.
            let pedido = json!({"pindesk": 1, "accion": "chat", "texto": texto});
            let r = pindesk_shell::mensajero::enviar_pedido(&pedido.to_string());
            if r != pindesk_shell::mensajero::respuesta::ACEPTADO {
                tracing::warn!(r, "menu rapido: el chat no acepto el resultado");
            }
            let corto: String = resultado.chars().take(160).collect();
            avisar(t.t("mr-ia-listo"), corto);
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "menu rapido: no se pudo lanzar la orden");
    }
}
