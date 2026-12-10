//! **El recordatorio de llamada, directo, y los recordatorios dentro de
//! Tareas** (Android `46c5bec7`, 6-dic-2026).
//!
//! En el movil es un boton grande que se mantiene pulsado. Aqui es el
//! telefono de la barra de Tareas: **mantenerlo pulsado** graba (soltar
//! termina) y, como con el raton cuesta mas, **un clic corto** tambien vale:
//! empieza, y otro clic termina. Al terminar sale el menu de «¿cuando te
//! llamo?» (`pindesk_proyecto::recordatorio_de_llamada`) y lo grabado queda
//! como lo de siempre: una nota de voz en «Mensajes guardados» con su hora
//! (`recuerdaEn`), que viaja al movil y que a su hora suena como una llamada
//! (`crate::llamada`, la tarjeta de escritorio con Contestar / Colgar).
//!
//! La campana de al lado ensena todo lo que va a sonar
//! (`pindesk_proyecto::proximos_recordatorios`).

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

use pindesk_proyecto::proximos_recordatorios::{self, Proximo};
use pindesk_proyecto::recordatorio_de_llamada::{self as rl, Atajo};
use pindesk_proyecto::{almacen, cuaderno};
use pindesk_store::{Catalogo, Idioma, Ubicacion};

/// Menos que esto entre pulsar y soltar es un clic, no «mantener»: la
/// grabacion sigue hasta el siguiente clic.
const CLIC: Duration = Duration::from_millis(400);

/// Lo que esta pasando con el telefono de la barra.
#[derive(Default)]
pub(super) enum Telefono {
    #[default]
    Nada,
    Abriendo {
        rx: Receiver<Result<pindesk_audio::Grabadora, pindesk_audio::ErrorAudio>>,
        desde: Instant,
        /// Se solto (manteniendo) antes de que el microfono abriera: se para
        /// en cuanto abra.
        soltado: bool,
    },
    Grabando {
        g: pindesk_audio::Grabadora,
        desde: Instant,
    },
    Parando(Receiver<Result<pindesk_audio::Grabacion, pindesk_audio::ErrorAudio>>),
}

/// Lo que paso en esta vuelta.
pub(super) enum Salida {
    Nada,
    /// Grabado: falta elegir cuando.
    Lista(pindesk_audio::Grabacion),
    Fallo(String),
}

impl Telefono {
    pub(super) fn activo(&self) -> bool {
        !matches!(self, Telefono::Nada)
    }

    pub(super) fn grabando(&self) -> bool {
        matches!(self, Telefono::Grabando { .. } | Telefono::Abriendo { .. })
    }

    /// Pulsar el telefono: empieza a grabar o, si ya graba, para.
    pub(super) fn pulsar(
        &mut self,
        ubicacion: &Ubicacion,
        _idioma: Idioma,
        textos: &Catalogo,
    ) -> Option<String> {
        match std::mem::take(self) {
            Telefono::Nada => {
                *self = Telefono::Abriendo {
                    rx: crate::ventanita::abrir_microfono(temporal(ubicacion)),
                    desde: Instant::now(),
                    soltado: false,
                };
                Some(textos.t("rec-grabando"))
            }
            Telefono::Grabando { g, .. } => {
                *self = Telefono::Parando(crate::ventanita::cerrar_microfono(g));
                None
            }
            otro => {
                *self = otro;
                None
            }
        }
    }

    /// Soltar el boton: si se mantuvo, se para; si fue un clic, se sigue
    /// grabando hasta el siguiente.
    pub(super) fn soltar(&mut self) {
        match std::mem::take(self) {
            Telefono::Abriendo { rx, desde, .. } if desde.elapsed() >= CLIC => {
                *self = Telefono::Abriendo {
                    rx,
                    desde,
                    soltado: true,
                };
            }
            Telefono::Grabando { g, desde } if desde.elapsed() >= CLIC => {
                *self = Telefono::Parando(crate::ventanita::cerrar_microfono(g));
            }
            otro => *self = otro,
        }
    }

    /// Mira los hilos. Llamar en cada vuelta del bucle.
    pub(super) fn avanzar(&mut self, textos: &Catalogo) -> Salida {
        let (siguiente, salida) = match std::mem::take(self) {
            Telefono::Nada => (Telefono::Nada, Salida::Nada),
            Telefono::Abriendo { rx, desde, soltado } => match rx.try_recv() {
                Ok(Ok(g)) if soltado => (
                    Telefono::Parando(crate::ventanita::cerrar_microfono(g)),
                    Salida::Nada,
                ),
                Ok(Ok(g)) => (Telefono::Grabando { g, desde }, Salida::Nada),
                Ok(Err(e)) => (Telefono::Nada, Salida::Fallo(fallo(textos, &e))),
                Err(TryRecvError::Empty) => {
                    (Telefono::Abriendo { rx, desde, soltado }, Salida::Nada)
                }
                Err(TryRecvError::Disconnected) => (
                    Telefono::Nada,
                    Salida::Fallo(textos.t("timeline-mic-no-abre")),
                ),
            },
            g @ Telefono::Grabando { .. } => (g, Salida::Nada),
            Telefono::Parando(rx) => match rx.try_recv() {
                Ok(Ok(grabacion)) => (Telefono::Nada, Salida::Lista(grabacion)),
                Ok(Err(e)) => (Telefono::Nada, Salida::Fallo(fallo(textos, &e))),
                Err(TryRecvError::Empty) => (Telefono::Parando(rx), Salida::Nada),
                Err(TryRecvError::Disconnected) => (
                    Telefono::Nada,
                    Salida::Fallo(textos.t("timeline-mic-no-guarda")),
                ),
            },
        };
        *self = siguiente;
        salida
    }
}

fn temporal(ubicacion: &Ubicacion) -> PathBuf {
    let dir = ubicacion.raiz().join("cache");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("recordatorio-de-llamada.m4a")
}

fn fallo(textos: &Catalogo, e: &pindesk_audio::ErrorAudio) -> String {
    match e {
        pindesk_audio::ErrorAudio::SinMicrofono => textos.t("timeline-mic-sin-microfono"),
        pindesk_audio::ErrorAudio::DemasiadoCorta { .. } => textos.t("rec-corta"),
        otro => {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("error", otro.to_string());
            textos.t_args("timeline-mic-error", &a)
        }
    }
}

/// El rotulo de un atajo, con su hora cuando la tiene.
pub(super) fn rotulo_de_atajo(a: Atajo, textos: &Catalogo) -> String {
    textos.t(match a {
        Atajo::En10Min => "rec-en-10-min",
        Atajo::En1H => "rec-en-1-h",
        Atajo::EstaTarde => "rec-esta-tarde",
        Atajo::Manana8 => "rec-manana-8",
        Atajo::Fecha => "rec-fecha-y-hora",
    })
}

/// **Guarda la llamada grabada** para la hora local `cuando_local`: la nota
/// de voz en «Mensajes guardados» (el mismo camino que un fichero soltado en
/// el chat), su hora (`recuerdaEn`, en UTC) y el vigia de los recordatorios,
/// que a su hora la hace sonar como una llamada.
pub(super) fn guardar(
    raiz: &Path,
    aparato: &str,
    grabacion: &pindesk_audio::Grabacion,
    cuando_local: i64,
) -> anyhow::Result<cuaderno::Mensaje> {
    let ahora_utc = pindesk_shell::entorno::ahora_utc_ms();
    let ficha = almacen::asegurar_guardados(raiz, ahora_utc, aparato)?;
    let bytes = std::fs::read(&grabacion.ruta)?;
    let numero = crate::ventana_chat::siguiente_numero_en(raiz, &ficha.id)?;
    let nombre = rl::nombre_de_fichero(pindesk_shell::entorno::ahora_local_ms());
    let mut m = crate::ventana_chat::adjuntar_en_proyecto(
        raiz, &ficha.id, aparato, &nombre, &bytes, numero,
    )?;
    let _ = std::fs::remove_file(&grabacion.ruta);
    let carpeta = almacen::carpeta(raiz, &ficha.id);
    let cuando = crate::recordatorios::de_local_a_utc(cuando_local);
    m.duracion_ms = grabacion.duracion_ms;
    crate::recordatorios::poner_hora(&mut m, cuando);
    cuaderno::reemplazar(&carpeta, &m)?;
    crate::recordatorios::programar(&carpeta, &m.id, &m.resumen(), cuando);
    crate::sincronizar::automatica::algo_cambio();
    Ok(m)
}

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
