//! **Las funciones que uso** en el PC (Android 0.278, `FuncionesElegidas`):
//! Ajustes › General › «Funciones que uso» elige que funciones se ven y con
//! que pantalla se abre PinDesk. Lo puro (lo elegido, los atajos de un
//! toque, la pantalla de verdad) es `pindesk_store::funciones_que_uso`; aqui
//! lo de ahora, para todos los hilos, y el abrir.
//!
//! **Solo interfaz**: lo oculto no sale en el menu del clic derecho del
//! icono, en el panel de la bandeja (buscador, favoritos y sus botones), en
//! el menu rapido (`Ctrl+Alt+Q`) ni en la rejilla de Funciones; sin chats,
//! la ventana de PinDesk se queda en Funciones. **Nunca borra nada** y lo de
//! fondo (recordatorios, horario, sincronizar, los atajos de teclado) sigue
//! mirando solo el catalogo (`pindesk_cuenta::ve`).
//!
//! **La pantalla al abrir** ([`abrir_pindesk`]): al arrancar PinDesk y al
//! abrirlo otra vez desde su icono (otra copia), lo elegido: la ventana de
//! PinDesk en los chats o en Funciones, Tareas, el Horario, el Timeline, las
//! Lecciones o lo guardado (el buscador en «Archivos»). «Abrir PinDesk» del
//! menu del icono y del panel siempre abre la ventana de PinDesk.

use std::sync::RwLock;

use pindesk_store::funciones_que_uso::{Eleccion, Funcion, Inicio, de_la_del_catalogo};
use pindesk_store::{Idioma, Ubicacion};

/// Lo elegido ahora (lo pone `main` al arrancar y al cerrar Ajustes, y
/// Ajustes al tocarlo).
static ELECCION: RwLock<Option<Eleccion>> = RwLock::new(None);

/// Pone lo elegido de estos ajustes.
pub fn poner_de(a: &pindesk_store::Ajustes) {
    poner(a.funciones_que_uso.eleccion());
}

/// Pone lo elegido (vale ya en todas las ventanas).
pub fn poner(e: Eleccion) {
    *ELECCION.write().unwrap_or_else(|e| e.into_inner()) = Some(e);
}

/// Lo elegido ahora (sin poner, la de fabrica).
pub fn eleccion() -> Eleccion {
    ELECCION
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

/// Si `f` esta encendida.
pub fn usa(f: Funcion) -> bool {
    eleccion().usa(f)
}

/// **Si se ensena** lo que depende de `id` (del catalogo): que el catalogo
/// lo deje ver y que no este apagado aqui. Sin id, siempre.
pub fn se_ensena(id: Option<&str>) -> bool {
    crate::funciones_del_catalogo::ve(id) && id.and_then(de_la_del_catalogo).is_none_or(usa)
}

/// Lo que hace falta para abrir cada pantalla.
pub struct Para<'a> {
    pub idioma: Idioma,
    pub ubicacion: &'a Ubicacion,
    pub lienzo: crate::ventana_chat::OpcionesLienzo,
    pub aparato: &'a str,
    /// Las del buscador (para «Archivos»).
    pub buscador: crate::buscar_todo::Opciones,
}

/// **Abre PinDesk con la pantalla elegida** (la de verdad: si su funcion se
/// apago, los chats o Funciones).
pub fn abrir_pindesk(cx: Para<'_>) {
    let inicio = eleccion().inicio_efectivo();
    tracing::info!(
        inicio = inicio.id(),
        "abrir PinDesk con la pantalla elegida"
    );
    let ubicacion = cx.ubicacion.clone();
    match inicio {
        Inicio::Chats => crate::ventana_chat::lanzar(cx.idioma, ubicacion, cx.lienzo),
        Inicio::Funciones => {
            crate::ventana_chat::lanzar_en_funciones(cx.idioma, ubicacion, cx.lienzo)
        }
        Inicio::Archivos => crate::buscar_todo::abrir(
            cx.idioma,
            ubicacion,
            crate::buscar_todo::Opciones {
                pestana: Some(crate::buscar_todo::Pestana::Archivos),
                ..cx.buscador
            },
        ),
        Inicio::Tareas => crate::tareas::abrir(cx.idioma, ubicacion, cx.aparato),
        Inicio::Horario => crate::horario::abrir(cx.idioma, ubicacion, cx.aparato),
        Inicio::Timeline => crate::timeline::abrir(cx.idioma, ubicacion),
        Inicio::Lecciones => crate::timeline::abrir_lecciones(cx.idioma, ubicacion),
    }
}
