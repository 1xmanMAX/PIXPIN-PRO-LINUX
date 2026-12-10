//! **Lo que va dentro del ejecutable**, puesto al compilar (no son secretos;
//! los mismos nombres que en Android, ver docs/licencias.md):
//!
//! | Variable de compilacion | Que es |
//! |---|---|
//! | `SERVIDOR_PINDESK` | La direccion del servidor (`https://api.tudominio.com`), la misma de Android. |
//! | `FIRMA_PUBLICA` | La clave publica del servidor (SPKI en base64, la que imprime `node src/claves.mjs`). |
//! | `GOOGLE_CLIENTE_ESCRITORIO` | El ID de cliente OAuth de tipo «App de escritorio» (anadido a `GOOGLE_CLIENT_IDS` del servidor). |
//! | `GOOGLE_SECRETO_ESCRITORIO` | Su «secreto» (en una app de escritorio Google no lo trata como secreto). |
//! | `PAGINA_PRO` | Opcional: la pagina de «Como tener Pro» (precios y como pagar). |
//!
//! Sin `SERVIDOR_PINDESK` y `FIRMA_PUBLICA` la app va sola con el catalogo
//! de fabrica, como Android: nada se rompe (y en la edicion completa todo
//! esta abierto igual).

use std::sync::OnceLock;

use pindesk_licencia::{Edicion, Publica};

/// **El interruptor de los pagos** (7-dic-2026, como `BuildConfig.TODO_GRATIS`
/// de Android, el usuario: «el servidor esta caido; que se entre sin iniciar
/// sesion y todo habilitado para todos»): con `true`, ninguna funcion se
/// cierra por plan, licencia, Pro ni prueba de 30 dias, en **las dos
/// ediciones** (`pindesk_licencia::abierto_por_edicion`). Para volver a
/// cobrar en la restringida: `false` (el codigo de Pro sigue entero). Lo que
/// de verdad hace el servidor (el asistente con su cupo, la voz en la nube)
/// sigue pidiendo servidor y sesion.
///
/// **Solo durante la beta** (el dueno, 7-dic-2026): al salir de beta, con el
/// servidor arreglado, la restringida vuelve a ser de pago (`false`).
pub const TODO_GRATIS: bool = true;

/// **Pedir entrar al abrir PinDesk** (7-dic-2026, como
/// `BuildConfig.CUENTA_OBLIGATORIA` de Android): de fabrica `false`, entrar es
/// opcional (Ajustes › Cuenta › «Iniciar sesión»). Con `true` vuelve lo de
/// antes, sin tocar codigo: la ventana de entrar antes de nada si la
/// compilacion trae cuentas.
pub const CUENTA_OBLIGATORIA: bool = false;

/// **Entrar es obligatorio** (9-nov-2026, como `Cuenta.obligatoria` de
/// Android 0.184.0): con [`CUENTA_OBLIGATORIA`] y si esta compilacion trae
/// cuentas ([`configurado`]: `SERVIDOR_PINDESK` y `FIRMA_PUBLICA`), en **las
/// dos ediciones**, como Android (no mira la edicion). Se entra con Google si
/// la compilacion trae el cliente de escritorio ([`con_google`]) y siempre
/// con correo (11-nov-2026: el codigo de 6 cifras basta para no dejar a
/// nadie fuera). Sin cuentas en la compilacion no se pide nada.
///
/// Para desarrollar: en una compilacion de depuracion (`cargo run`, sin
/// `--release`), `PINDESK_SIN_CUENTA=1` al arrancar lo quita. En una de
/// `--release` no vale.
pub fn cuenta_obligatoria() -> bool {
    obligatoria_segun(CUENTA_OBLIGATORIA, configurado()) && !sin_cuenta_para_desarrollar()
}

/// La regla, pura: solo con el interruptor encendido y con cuentas en la
/// compilacion.
pub(crate) fn obligatoria_segun(interruptor: bool, configurado: bool) -> bool {
    interruptor && configurado
}

/// Lo de desarrollar de [`cuenta_obligatoria`].
fn sin_cuenta_para_desarrollar() -> bool {
    cfg!(debug_assertions) && std::env::var_os("PINDESK_SIN_CUENTA").is_some_and(|v| v == "1")
}

/// **Actualizarse sola** con `/v1/version` (como `Actualizar.kt`). La rama
/// `microsoft-store` lo pone a `false`: la tienda actualiza ella, y una app
/// de la Store no puede instalarse por fuera.
pub const ACTUALIZARSE_SOLA: bool = true;

/// La edicion de `edicion.txt` (build.rs).
pub fn edicion() -> Edicion {
    Edicion::de_texto(env!("PINDESK_EDICION")).unwrap_or_default()
}

fn no_vacio(v: Option<&'static str>) -> Option<&'static str> {
    v.map(str::trim).filter(|s| !s.is_empty())
}

/// La direccion del servidor, sin la `/` final. Solo `https://`.
pub fn servidor() -> Option<&'static str> {
    no_vacio(option_env!("SERVIDOR_PINDESK"))
        .map(|u| u.trim_end_matches('/'))
        .filter(|u| u.starts_with("https://"))
}

pub(crate) fn cliente_google() -> Option<(&'static str, &'static str)> {
    Some((
        no_vacio(option_env!("GOOGLE_CLIENTE_ESCRITORIO"))?,
        no_vacio(option_env!("GOOGLE_SECRETO_ESCRITORIO")).unwrap_or(""),
    ))
}

/// La clave publica del servidor, leida una vez.
pub(crate) fn publica() -> Option<&'static Publica> {
    static K: OnceLock<Option<Publica>> = OnceLock::new();
    K.get_or_init(|| no_vacio(option_env!("FIRMA_PUBLICA")).and_then(Publica::de_base64))
        .as_ref()
}

/// La pagina de «Como tener Pro», si la compilacion la trae.
pub fn pagina_pro() -> Option<&'static str> {
    no_vacio(option_env!("PAGINA_PRO")).filter(|u| u.starts_with("https://"))
}

/// Si esta compilacion habla con el servidor (direccion y clave publica).
pub fn configurado() -> bool {
    servidor().is_some() && publica().is_some()
}

/// Si ademas se puede entrar con Google.
pub fn con_google() -> bool {
    configurado() && cliente_google().is_some()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn entrar_solo_es_obligatorio_con_el_interruptor_y_con_cuentas() {
        assert!(obligatoria_segun(true, true));
        assert!(!obligatoria_segun(false, true));
        assert!(!obligatoria_segun(true, false));
        // De fabrica, como Android: opcional y todo gratis.
        const { assert!(!CUENTA_OBLIGATORIA) };
        const { assert!(TODO_GRATIS) };
    }
}
