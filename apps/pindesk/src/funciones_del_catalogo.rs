//! **Que funcion del catalogo es cada cosa de PinDesk para Windows**
//! (7-nov-2026, docs/licencias.md, «Las funciones de Windows en el
//! catalogo»). Los ids son los de Android (`pindesk_cuenta::ids`); lo que
//! solo tiene Windows lleva el suyo.
//!
//! Con esto, en la edicion restringida:
//! - lo **oculto** no sale en la bandeja, no registra su atajo, no se hace si
//!   llega por otro camino (un pedido, la Jump List) y no arranca de fondo;
//! - lo de **Pro** sin Pro abre la hoja «Función Pro» al pulsarlo.
//!
//! Lo que no tiene id (Ajustes, Salir, Buscar, silenciar los atajos, el
//! editor) siempre esta.

use pindesk_cuenta::ids;
use pindesk_store::comandos::Comando;

/// **La funcion de un comando** (atajo o entrada de la bandeja).
pub fn de_comando(c: Comando) -> Option<&'static str> {
    Some(match c {
        // Las capturas de pantalla y lo que se hace con ellas.
        Comando::CapturarRegion
        | Comando::CapturarYCopiar
        | Comando::CapturarConScroll
        | Comando::CapturarYAnotar
        | Comando::CapturarUltimaRegion
        | Comando::CapturarConRetardo
        | Comando::GrabarGif
        | Comando::Cuentagotas
        | Comando::CopiarTexto
        | Comando::Anotar
        | Comando::AnotarCongelada
        // La galeria de capturas con su buscador.
        | Comando::BuscarCapturas => ids::CAPTURAS,
        // Los pines flotantes (recortar y fijar es como se hacen en Windows).
        Comando::Pinear
        | Comando::PinearEnVivo
        | Comando::PinearPortapapeles
        | Comando::PinearSeleccion
        | Comando::AlternarPines
        | Comando::AlternarPasoDeClics
        | Comando::RestaurarUltimoPin
        | Comando::VentanaEncima => ids::PINES,
        Comando::AbrirChat => ids::CHATS,
        Comando::Sincronizar | Comando::RecibirDelMovil => ids::SINCRONIZAR,
        Comando::GrabarClase => ids::GRABAR,
        // PixAgent cuelga del asistente (docs/integraciones.md).
        Comando::EnviarAPixAgent => ids::ASISTENTE,
        // El agente en todas las pantallas es el asistente (como en Android).
        Comando::AgenteGlobal => ids::ASISTENTE,
        // **Cerrar nunca es de pago ni se esconde** (15-nov-2026): lo que
        // esta en pantalla siempre se puede quitar, aunque el catalogo oculte
        // los pines o sean de Pro.
        Comando::CerrarTodosLosPines
        | Comando::AbrirAjustes
        | Comando::Salir
        | Comando::Buscar
        // El menu rapido: cada entrada mira lo suyo (`menu_rapido`).
        | Comando::MenuRapido
        // La bandeja temporal: lo de alli ya se hizo con otras funciones.
        | Comando::BandejaTemporal
        | Comando::SilenciarAtajos => {
            return None;
        }
    })
}

/// Si se ve lo que depende de `id` (sin id, siempre).
pub fn ve(id: Option<&str>) -> bool {
    id.is_none_or(pindesk_cuenta::ve)
}

/// **Todos los ids con alguna puerta en Windows** (para la tabla de
/// docs/licencias.md y para que cada uno tenga su nombre en los 14
/// idiomas; lo comprueban las pruebas).
#[cfg(test)]
pub const CON_PUERTA: [&str; 18] = [
    ids::VISORES,
    ids::ASISTENTE,
    ids::TAREAS,
    ids::PINES,
    ids::CAPTURAS,
    ids::CHATS,
    ids::LECCIONES,
    ids::LIENZO,
    ids::HORARIO,
    ids::SINCRONIZAR,
    ids::GRABAR,
    ids::JEV,
    ids::COMENTARIOS,
    ids::EXPORTAR,
    ids::FLOW,
    ids::PLANOS_CAD,
    ids::PLANTILLAS_IA,
    ids::GRUPOS_VENTANAS,
];

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_comando_tiene_su_funcion_o_siempre_esta() {
        for d in pindesk_store::comandos::CATALOGO {
            if let Some(id) = de_comando(d.comando) {
                assert!(CON_PUERTA.contains(&id), "{} -> {id}", d.nombre);
            }
        }
        assert_eq!(de_comando(Comando::Salir), None);
        assert_eq!(de_comando(Comando::AbrirAjustes), None);
        // Cerrar siempre esta, se oculte lo que se oculte.
        assert_eq!(de_comando(Comando::CerrarTodosLosPines), None);
        assert!(ve(de_comando(Comando::CerrarTodosLosPines)));
        // Caso negativo: pinear si es de los pines.
        assert_eq!(de_comando(Comando::Pinear), Some(ids::PINES));
    }

    #[test]
    fn en_la_completa_todo_se_ve() {
        if pindesk_cuenta::todo_abierto() {
            for d in pindesk_store::comandos::CATALOGO {
                assert!(ve(de_comando(d.comando)), "{}", d.nombre);
            }
        }
    }
}
