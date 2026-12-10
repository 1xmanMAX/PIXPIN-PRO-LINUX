//! **«¿Abrir todos tus archivos con PinDesk?»** (el dueño, 7-dic-2026: «como
//! cuando abres el navegador y te dice “ponga este navegador como
//! predeterminado”, que PinDesk diga “ponga esta aplicacion como
//! predeterminada para abrir todos estos formatos”»).
//!
//! Al arrancar, mientras PinDesk no sea la de abrir sus formatos principales
//! (`pindesk_sistema::predeterminada::EXTENSIONES_PRINCIPALES`, leido de
//! Windows sin tocarlo: `asociaciones::predeterminada_de`), sale como mucho
//! cada dos semanas una notificacion de Windows con «Hacer predeterminada»,
//! «Ahora no» y «No volver a preguntar» (los botones con nombre de toda la
//! app: `pindesk_shell::notificacion`; sus pedidos, firmados, vuelven por
//! `pedidos::Pedido::Predeterminada`).
//!
//! «Hacer predeterminada» **no** escribe la eleccion del usuario (Windows la
//! firma y deshace la que escriba un programa; ver `asociaciones`): vuelve a
//! registrar los formatos por si acaso y abre Configuracion en la pagina de
//! PinDesk (Windows 11) o en Aplicaciones predeterminadas (Windows 10), con
//! una linea que dice que pulsar. Cuando el usuario lo hace, el siguiente
//! arranque ve que ya es la de abrir y no pregunta mas.

use pindesk_shell::notificacion::{Boton, Toast};
use pindesk_sistema::predeterminada as pred;
use pindesk_store::{Catalogo, Ubicacion};

/// Los formatos principales que se ven en esta edicion (la restringida
/// esconde familias: no se pregunta por lo que no abre).
fn principales() -> Vec<&'static str> {
    pred::EXTENSIONES_PRINCIPALES
        .into_iter()
        .filter(|e| pindesk_docs::formatos::familia_de(e).is_some_and(crate::formato_a_la_vista))
        .collect()
}

/// **Al arrancar** (tras el primer fotograma, y solo con «Ofrecer PinDesk»
/// encendido y fuera del modo portable: sin registro, Configuracion no
/// tiene su pagina): pregunta si toca y apunta cuando.
pub fn al_arrancar(ubicacion: &Ubicacion) {
    let _com = pindesk_shell::ComDelHilo::iniciar();
    let de_quien: Vec<Option<String>> = principales()
        .into_iter()
        .map(pindesk_shell::asociaciones::predeterminada_de)
        .collect();
    let mut estado = pindesk_store::estado::cargar(ubicacion);
    let ahora = pindesk_shell::entorno::ahora_utc_ms().max(0) as u64 / 1000;
    if !pred::toca_preguntar(
        ahora,
        estado.predeterminada_preguntada,
        estado.predeterminada_nunca,
        &de_quien,
    ) {
        tracing::debug!(?de_quien, "app predeterminada: no toca preguntar");
        return;
    }
    tracing::info!(?de_quien, "app predeterminada: se pregunta");
    estado.predeterminada_preguntada = Some(ahora);
    if let Err(e) = pindesk_store::estado::guardar(ubicacion, &estado) {
        tracing::warn!(
            ?e,
            "no se pudo apuntar cuando se pregunto por la app predeterminada"
        );
    }
    let t = Catalogo::nuevo(crate::salida::idioma_actual());
    let pedido =
        |que: &str| serde_json::json!({ "pindesk": 1, "accion": "predeterminada", "que": que });
    let toast = Toast {
        titulo: t.t("predet-titulo"),
        texto: t.t("predet-texto"),
        imagen: None,
        al_pulsar: Some(pedido("hacer")),
        botones: vec![
            Boton::nuevo(t.t("predet-hacer"), pedido("hacer")),
            Boton::cerrar(t.t("predet-ahora-no")),
            Boton::nuevo(t.t("predet-nunca"), pedido("nunca")),
        ],
    };
    // Con las notificaciones apagadas no se insiste por otro lado: dentro
    // de dos semanas, otra vez (y el boton de Ajustes sigue ahi).
    pindesk_shell::notificacion::mostrar_o(toast, |_| {});
}

/// **«Hacer predeterminada»** desde la notificacion: registra otra vez los
/// formatos (si «Ofrecer PinDesk» sigue encendido) y abre Configuracion.
/// En su hilo: el registro y Configuracion no esperan al bucle principal.
pub fn hacer(ubicacion: &Ubicacion) {
    let ubicacion = ubicacion.clone();
    let _ = std::thread::Builder::new()
        .name("predeterminada".into())
        .spawn(move || {
            let ofrece = !ubicacion.es_portable()
                && pindesk_store::ajustes::cargar(&ubicacion).is_ok_and(|a| a.abrir_con);
            if ofrece
                && let Ok(d) = pindesk_shell::entorno::directorio_del_ejecutable()
                && let Err(e) = pindesk_shell::asociaciones::registrar(
                    &d.join(pindesk_shell::entorno::EXE),
                    &crate::formato_a_la_vista,
                )
            {
                tracing::warn!(?e, "no se pudo registrar PinDesk para sus formatos");
            }
            abrir_y_explicar();
        });
}

/// Abre la pagina de Configuracion (`asociaciones::abrir_configuracion`) y
/// dice en una notificacion que pulsar alli: en Windows 11, «Establecer
/// predeterminado» arriba; en Windows 10, PinDesk en «Establecer valores
/// predeterminados por aplicacion». Tambien el boton de Ajustes.
pub fn abrir_y_explicar() {
    let once = pindesk_shell::asociaciones::abrir_configuracion();
    let t = Catalogo::nuevo(crate::salida::idioma_actual());
    let toast = Toast {
        titulo: t.t("predet-ayuda-titulo"),
        texto: t.t(if once {
            "predet-ayuda-11"
        } else {
            "predet-ayuda-10"
        }),
        ..Default::default()
    };
    pindesk_shell::notificacion::mostrar_o(toast, |_| {});
}

/// **«No volver a preguntar»**: se apunta y no sale mas (el boton de
/// Ajustes sigue ahi).
pub fn no_volver_a_preguntar(ubicacion: &Ubicacion) {
    let mut estado = pindesk_store::estado::cargar(ubicacion);
    estado.predeterminada_nunca = true;
    if let Err(e) = pindesk_store::estado::guardar(ubicacion, &estado) {
        tracing::warn!(?e, "no se pudo apuntar «No volver a preguntar»");
    }
}
