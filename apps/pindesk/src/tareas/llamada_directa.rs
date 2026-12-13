//! **Lo que va a sonar fuera de las tareas**, para el pie de Programadas
//! (Android `RecordatoriosActivity`, «Otros avisos»): las notas de voz y los
//! mensajes con hora de todos los chats, con su «Quitar».
//!
//! Antes (Android `46c5bec7`) aqui vivia tambien el **telefono de la barra**
//! de Tareas: mantenerlo pulsado grababa una llamada y luego se elegia
//! cuando. Android lo quito de la vista (`6e5fa0ff`, `5b65b586`): la
//! llamada con tu voz se hace desde la caja de apuntar, grabando con el
//! microfono y manteniendo pulsado «Enviar» (en el PC, clic derecho o
//! Mayus+Intro) para elegir la hora y «Con mi voz». El PC lo sigue igual
//! desde el 11-dic-2026; las llamadas ya grabadas siguen saliendo aqui.

use std::path::Path;

use pindesk_proyecto::proximos_recordatorios::{self, Proximo};
use pindesk_proyecto::{almacen, cuaderno};
use pindesk_store::Catalogo;

/// Todo lo que va a sonar en todos los chats, con el chat de cada uno, del
/// mas proximo al mas lejano.
pub(super) fn proximos(raiz: &Path) -> Vec<(String, Proximo)> {
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    let mut v = Vec::new();
    for f in almacen::Indice::leer(raiz).proyectos {
        let Ok(c) = cuaderno::Cuaderno::leer_de(&almacen::carpeta(raiz, &f.id)) else {
            continue;
        };
        for p in proximos_recordatorios::de(
            &c.mensajes,
            ahora,
            &super::hora_de_tarea,
            &crate::recordatorios::de_local_a_utc,
            &crate::ventana_chat::lista_de_tareas::legible,
        ) {
            v.push((f.id.clone(), p));
        }
    }
    v.sort_by_key(|x| x.1.cuando);
    v
}

/// «18:00», «mañana 8:00» o «12/12 10:00»: cuando suena, en hora local,
/// contado desde `ahora_local`.
pub(super) fn rotulo_de_hora(local: i64, ahora_local: i64, textos: &Catalogo) -> String {
    const DIA: i64 = 86_400_000;
    let min = local.rem_euclid(DIA) / 60_000;
    let hora = format!("{}:{:02}", min / 60, min % 60);
    let dias = local.div_euclid(DIA) - ahora_local.div_euclid(DIA);
    match dias {
        0 => hora,
        1 => {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("hora", hora);
            textos.t_args("rec-manana-a-las", &a)
        }
        _ => {
            let f = pindesk_proyecto::mini::Fecha::de_ms_locales(local);
            format!("{}/{} {hora}", f.dia, f.mes)
        }
    }
}
