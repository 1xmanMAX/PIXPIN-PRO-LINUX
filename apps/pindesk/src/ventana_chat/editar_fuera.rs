//! **«Editar en Word / Excel / …»: lo guardado alli vuelve al chat con la
//! chapa «Editado»** (Android 0.223, e62cbbcb, «Editar en Universal
//! Editor»). Alli «Universal Editor» es otra aplicacion del telefono; en el
//! PC no hay version de escritorio con su contrato, asi que es lo mismo con
//! la aplicacion que Windows tiene para editar el archivo
//! (`pindesk_shell::abrir::editar`, el verbo «edit» o, si no lo hay,
//! «open»). La regla, la marca y la vuelta son de
//! `pindesk_proyecto::editado_fuera`; aqui, el menu, el aviso y la vigia.
//!
//! - **Ida**: el archivo del mensaje, el de verdad (nunca la copia de
//!   `recibir::ruta_para_abrir`: lo que se guarde alli tiene que caer en el
//!   del mensaje). Se apunta como estaba.
//! - **Vuelta**: un hilo mira lo apuntado cuando Windows avisa de un cambio
//!   bajo `proyectos\` (`vigia_carpeta`) y, por si el archivo vive fuera (una
//!   carpeta elegida por el usuario), cada [`CADA`]. Lo cambiado lleva la
//!   marca y su peso nuevo en su cuaderno; el chat lo relee
//!   (`ventana_chat::refrescar`) y dice «Actualizado desde Word». Con nada
//!   apuntado, el hilo se acaba.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use pindesk_proyecto::cuaderno::Mensaje;
use pindesk_proyecto::editado_fuera as ef;
use pindesk_store::Catalogo;

/// Cada cuanto se mira lo apuntado aunque Windows no avise.
const CADA: Duration = Duration::from_secs(2);

/// Lo que volvio, para el aviso del chat: con que aplicacion.
static AVISO: Mutex<Option<String>> = Mutex::new(None);
static EN_MARCHA: AtomicBool = AtomicBool::new(false);
static MIRADO_AL_ABRIR: AtomicBool = AtomicBool::new(false);

/// El nombre que se apunta si Windows no dice el de la aplicacion.
const APP_SIN_NOMBRE: &str = "Windows";

/// **El rotulo del menu**: «Editar en Microsoft Word» con la aplicacion
/// que Windows tiene para `ruta`; sin saberla, «Editar en otra aplicacion».
pub(super) fn rotulo(textos: &Catalogo, ruta: Option<&Path>) -> String {
    match ruta
        .filter(|r| ef::se_edita(r))
        .and_then(pindesk_shell::abrir::app_para_editar)
    {
        Some(app) => {
            let mut args = fluent_bundle::FluentArgs::new();
            args.set("app", app);
            textos.t_args("chat-editar-en", &args)
        }
        None => textos.t("chat-editar-fuera"),
    }
}

/// **La chapa «Editado · 10:32»** de un mensaje que la lleva (la hora del
/// ultimo cambio; la fecha si no es de hoy).
pub(super) fn chapa(textos: &Catalogo, m: &Mensaje) -> Option<String> {
    let e = ef::de(m)?;
    let cuando = pindesk_ui::chat::etiqueta_hora(
        pindesk_shell::entorno::a_local(e.fecha),
        pindesk_shell::entorno::ahora_local_ms(),
    );
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("cuando", cuando);
    Some(textos.t_args("chat-editado", &args))
}

/// **«Editar en…» de un mensaje** (el menu o su chapa): su archivo en la
/// aplicacion de Windows, y se apunta para traer lo que se guarde. `None`
/// si se abrio; si no, el aviso con el motivo.
pub(super) fn editar(
    raiz: &Path,
    ficha: &str,
    m: &Mensaje,
    ruta: Option<PathBuf>,
    textos: &Catalogo,
) -> Option<String> {
    let Some(ruta) = ruta.filter(|r| r.is_file() && ef::se_edita(r)) else {
        return Some(textos.t("chat-editar-fuera-no-se-puede"));
    };
    let app = pindesk_shell::abrir::app_para_editar(&ruta);
    if let Err(e) = pindesk_shell::abrir::editar(&ruta) {
        tracing::warn!(%e, "editar fuera: Windows no lo abrio");
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("nombre", pindesk_docs::nombre(&ruta));
        return Some(textos.t_args("chat-editar-fuera-sin-app", &args));
    }
    let app = app.unwrap_or_else(|| APP_SIN_NOMBRE.into());
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    if let Err(e) = ef::abierto(raiz, ficha, &m.id, &ruta, &app, ahora) {
        tracing::warn!(%e, "editar fuera: no se pudo apuntar");
    }
    tracing::info!(%app, "editar fuera: abierto");
    lanzar(raiz);
    None
}

/// Al abrir el chat: si quedo algo apuntado (PinDesk se cerro con Word
/// abierto), se vuelve a vigilar. Una vez por proceso; barato.
pub(super) fn vigilar(raiz: &Path) {
    if EN_MARCHA.load(Ordering::SeqCst) || MIRADO_AL_ABRIR.swap(true, Ordering::SeqCst) {
        return;
    }
    if ef::archivo(raiz).is_file() {
        lanzar(raiz);
    }
}

/// El aviso «Actualizado desde Word», si volvio algo (una vez).
pub(super) fn tomar_aviso(textos: &Catalogo) -> Option<String> {
    let app = AVISO.lock().ok().and_then(|mut g| g.take())?;
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("app", app);
    Some(textos.t_args("chat-editado-actualizado", &args))
}

fn lanzar(raiz: &Path) {
    if EN_MARCHA.swap(true, Ordering::SeqCst) {
        return;
    }
    let raiz = raiz.to_path_buf();
    let lanzado = std::thread::Builder::new()
        .name("editar-fuera".into())
        .spawn(move || {
            pindesk_sistema::hilo_de_fondo();
            mirar(&raiz);
        });
    if let Err(e) = lanzado {
        EN_MARCHA.store(false, Ordering::SeqCst);
        tracing::warn!(?e, "editar fuera: no se pudo lanzar la vigia");
    }
}

/// El hilo: mira cada vez que Windows avisa (o cada [`CADA`]) hasta que no
/// quede nada apuntado.
fn mirar(raiz: &Path) {
    let campana = std::sync::Arc::new(pindesk_sistema::campana::Campana::nueva());
    let suya = campana.clone();
    let _oido = pindesk_shell::vigia_carpeta::oir(&raiz.join("proyectos"), move || suya.tocar());
    let mut visto = campana.version();
    loop {
        let vueltas = ef::revisar(raiz, pindesk_shell::entorno::ahora_utc_ms());
        if let Some(v) = vueltas.last() {
            tracing::info!(cuantos = vueltas.len(), app = %v.app, "editar fuera: volvio un cambio");
            if let Ok(mut g) = AVISO.lock() {
                *g = Some(v.app.clone());
            }
            super::refrescar();
        }
        if ef::leer(raiz).is_empty() {
            EN_MARCHA.store(false, Ordering::SeqCst);
            // Lo que se apunto justo ahora, mientras se dejaba de mirar.
            if ef::leer(raiz).is_empty() || EN_MARCHA.swap(true, Ordering::SeqCst) {
                return;
            }
        }
        visto = campana.esperar(visto, CADA);
    }
}
