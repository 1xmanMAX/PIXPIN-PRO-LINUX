//! **Los recordatorios de los mensajes del chat**, como en Windows 0.25.38
//! (`avisos_del_chat.rs` y `recordatorios.rs`, el `AvisosDelChat.kt` de
//! Android).
//!
//! - **La hora** va en el mensaje (`recuerdaEn`, de cada aparato, y
//!   `suenaEn`, la que viaja; `pindesk_proyecto::hora_del_mensaje`, Windows
//!   0.25.51): un recordatorio puesto en el movil o el iPad suena aqui, y al
//!   reves.
//! - **Lo que ya sono**: al sonar, el mensaje pierde su hora y la que tuvo se
//!   apunta en `avisos_del_chat.json`, para seguir ensenandola apagada
//!   (`pindesk_proyecto::avisos_del_chat`).
//! - Linux no llama: avisa con una notificacion del escritorio
//!   (`notify-send`), y la tarjeta de una llamada puesta en otro aparato se
//!   ve verde, como alli.
//!
//! Se pone con el clic derecho de un mensaje › «Recordar» y las paradas del
//! arco de Windows (`pindesk_ui::arco_de_aviso::paradas`).

use std::path::Path;
use std::time::Duration;

use pindesk_proyecto::almacen;
use pindesk_proyecto::avisos_del_chat::{self as guardados, Aviso};
use pindesk_proyecto::cuaderno::{self, Cuaderno, Mensaje};
use pindesk_proyecto::hora_del_mensaje as hora;
use pindesk_sistema::entorno;
use pindesk_ui::hora_del_mensaje::{self as hm, HoraDelMensaje};

/// Las paradas del menu «Recordar»: las del arco de Windows menos «otra
/// hora», que en Linux no tiene hoja. `(texto, cuando en ms UTC)`.
pub fn paradas(ahora_utc: i64) -> Vec<(&'static str, i64)> {
    let desfase = entorno::desfase_local_ms();
    pindesk_ui::arco_de_aviso::paradas(ahora_utc + desfase)
        .iter()
        .filter_map(|p| Some((texto_de_parada(p.largo), p.cuando? - desfase)))
        .collect()
}

fn texto_de_parada(clave: &str) -> &'static str {
    match clave {
        "gav-en-15-min" => "En 15 minutos",
        "gav-en-30-min" => "En 30 minutos",
        "gav-en-1-hora" => "En 1 hora",
        "gav-en-3-horas" => "En 3 horas",
        "gav-manana-temprano" => "Mañana temprano",
        _ => "Más tarde",
    }
}

/// **Lo guardado**, leido de nuevo solo si el fichero cambio: se pide en
/// cada burbuja de cada fotograma.
fn leidos(raiz: &Path) -> std::rc::Rc<guardados::AvisosDelChat> {
    type Visto = Option<(
        std::path::PathBuf,
        Option<std::time::SystemTime>,
        std::rc::Rc<guardados::AvisosDelChat>,
    )>;
    thread_local! {
        static VISTO: std::cell::RefCell<Visto> = const { std::cell::RefCell::new(None) };
    }
    let cuando = std::fs::metadata(raiz.join(guardados::FICHERO))
        .and_then(|m| m.modified())
        .ok();
    VISTO.with_borrow_mut(|visto| {
        if let Some((r, c, a)) = visto.as_ref()
            && r == raiz
            && *c == cuando
        {
            return a.clone();
        }
        let a = std::rc::Rc::new(guardados::leer(raiz));
        *visto = Some((raiz.to_path_buf(), cuando, a.clone()));
        a
    })
}

/// El aviso de `m`: el puesto o, si ya sono, el que tuvo.
pub fn de(raiz: &Path, m: &Mensaje) -> Option<HoraDelMensaje> {
    leidos(raiz)
        .de(m, entorno::ahora_utc_ms())
        .map(|a| HoraDelMensaje {
            cuando: a.cuando,
            llamada: a.llama,
        })
}

/// **Lo que se lee en la tarjeta**: «aviso en 25 min», «llamada mañana a las
/// 8:00» o, ya pasado, «avisó a las 15:40».
pub fn texto(h: HoraDelMensaje, ahora_utc: i64) -> String {
    let que = if h.llamada { "llamada" } else { "aviso" };
    let a_las = crate::ui::hora(h.cuando);
    let desfase = entorno::desfase_local_ms();
    let dia = hm::dia(h.cuando + desfase, ahora_utc + desfase);
    match hm::falta(h.cuando, ahora_utc) {
        None => {
            let sono = if h.llamada { "llamó" } else { "avisó" };
            match dia {
                hm::Dia::Hoy => format!("{sono} a las {a_las}"),
                hm::Dia::Ayer => format!("{sono} ayer a las {a_las}"),
                _ => format!(
                    "{sono} el {}",
                    crate::ui::fecha_corta(crate::ui::dia_local(h.cuando))
                ),
            }
        }
        Some(f) if f.dias == 0 && f.horas == 0 => format!("{que} en {} min", f.minutos),
        Some(f) if f.dias == 0 && f.horas < 3 => {
            if f.minutos == 0 {
                format!("{que} en {} h", f.horas)
            } else {
                format!("{que} en {} h {} min", f.horas, f.minutos)
            }
        }
        Some(_) => match dia {
            hm::Dia::Hoy => format!("{que} a las {a_las}"),
            hm::Dia::Manana => format!("{que} mañana a las {a_las}"),
            _ => format!(
                "{que} el {} a las {a_las}",
                crate::ui::fecha_corta(crate::ui::dia_local(h.cuando))
            ),
        },
    }
}

/// **Le pone la hora** al mensaje `id` del chat `chat` (ms UTC). Linux solo
/// avisa: la forma se apunta como «avisar».
pub fn poner(raiz: &Path, chat: &str, id: &str, cuando_utc: i64) -> std::io::Result<()> {
    let hecho = cuaderno::cambiar(&almacen::carpeta(raiz, chat), id, |m| {
        hora::poner(m, cuando_utc);
        true
    })?;
    if hecho.is_none() {
        return Err(std::io::Error::other("ese mensaje ya no está"));
    }
    guardados::cambiar(raiz, |a| {
        a.poner_forma(id, false);
        a.apuntar(
            id,
            Aviso {
                cuando: cuando_utc,
                llama: false,
            },
        );
    })
}

/// **Le quita la hora** y olvida la que tuvo. La propia se borra (no se deja
/// a `null`) y la que viaja queda a cero, que es «se quito» para los demas.
pub fn quitar(raiz: &Path, chat: &str, id: &str) -> std::io::Result<()> {
    cuaderno::cambiar(&almacen::carpeta(raiz, chat), id, hora::quitar)?;
    guardados::cambiar(raiz, |a| a.olvidar(id))
}

/// Si `m` tiene una hora puesta (que aun no ha sonado).
pub fn tiene_hora(m: &Mensaje) -> bool {
    hora::leer(m).is_some()
}

/// Lo que ha llegado a su hora: `(chat, nombre del chat, mensaje)`.
fn vencidos(raiz: &Path, ahora_utc: i64) -> (Vec<(String, String, Mensaje)>, Option<i64>) {
    let mut v = Vec::new();
    let mut proximo: Option<i64> = None;
    for f in almacen::Indice::leer(raiz).visibles() {
        let Ok(c) = Cuaderno::leer_de(&almacen::carpeta(raiz, &f.id)) else {
            continue;
        };
        for m in c.mensajes {
            let Some(t) = hora::leer(&m) else {
                continue;
            };
            if t <= ahora_utc {
                v.push((f.id.clone(), f.nombre.clone(), m));
            } else {
                proximo = Some(proximo.map_or(t, |p| p.min(t)));
            }
        }
    }
    (v, proximo)
}

/// **Suena** un recordatorio: la notificacion, y el mensaje pierde su hora
/// (como el movil al avisar: si no, volveria a sonar en el siguiente
/// arranque); la que tuvo queda apuntada para la tarjeta apagada.
fn sonar(raiz: &Path, chat: &str, nombre_chat: &str, m: &Mensaje, avisar: &dyn Fn(&str, &str)) {
    let Some(cuando) = hora::leer(m) else {
        return;
    };
    let titulo = guardados::titulo_de(m);
    let titulo = if titulo.is_empty() {
        "Recordatorio".to_string()
    } else {
        titulo
    };
    avisar(&titulo, nombre_chat);
    let llama = guardados::leer(raiz).llama(m);
    let _ = guardados::cambiar(raiz, |a| a.apuntar(&m.id, Aviso { cuando, llama }));
    let _ = cuaderno::cambiar(&almacen::carpeta(raiz, chat), &m.id, hora::quitar);
}

/// **El vigia**: un hilo que duerme hasta el proximo recordatorio (y mira
/// cada minuto, por si llega uno puesto en otro aparato o en esta ventana),
/// y al sonar avisa y llama a `cambio` para que el chat se repinte.
pub fn vigilar(
    raiz: std::path::PathBuf,
    avisar: impl Fn(&str, &str) + Send + 'static,
    cambio: impl Fn() + Send + 'static,
) {
    let lanzado = std::thread::Builder::new()
        .name("recordatorios".into())
        .spawn(move || {
            loop {
                let ahora = entorno::ahora_utc_ms();
                let (vencidos, proximo) = vencidos(&raiz, ahora);
                if !vencidos.is_empty() {
                    for (chat, nombre, m) in &vencidos {
                        sonar(&raiz, chat, nombre, m, &avisar);
                    }
                    cambio();
                }
                let espera = proximo
                    .map(|t| (t - entorno::ahora_utc_ms()).clamp(500, 60_000))
                    .unwrap_or(60_000);
                std::thread::sleep(Duration::from_millis(espera as u64));
            }
        });
    if let Err(e) = lanzado {
        eprintln!("pindesk: sin vigía de recordatorios: {e}");
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_hora_puesta_en_el_ipad_cuenta_y_quitarla_se_dice_a_los_demas() {
        let mut m = Mensaje::default();
        m.resto
            .insert(hora::VIAJA.into(), serde_json::Value::from(9_000));
        assert!(tiene_hora(&m));
        assert!(hora::quitar(&mut m));
        assert!(!tiene_hora(&m));
        assert_eq!(m.resto[hora::VIAJA], 0);
    }

    #[test]
    fn lo_que_se_lee_en_la_tarjeta() {
        let ahora = 1_800_000_000_000;
        let h = |min: i64, llamada| HoraDelMensaje {
            cuando: ahora + min * 60_000,
            llamada,
        };
        assert_eq!(texto(h(25, false), ahora), "aviso en 25 min");
        assert_eq!(texto(h(60, true), ahora), "llamada en 1 h");
        assert_eq!(texto(h(90, false), ahora), "aviso en 1 h 30 min");
        assert!(texto(h(-5, false), ahora).starts_with("avisó"));
    }

    #[test]
    fn las_paradas_son_cinco_y_van_de_menos_a_mas() {
        let ahora = 1_800_000_000_000;
        let p = paradas(ahora);
        assert_eq!(p.len(), 5);
        assert_eq!(p[0], ("En 15 minutos", ahora + 15 * 60_000));
        assert!(p.windows(2).all(|w| w[0].1 < w[1].1));
    }

    #[test]
    fn poner_y_quitar_la_hora_y_sonar() {
        let raiz = std::env::temp_dir().join(format!("pindesk-avisos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let chat = crate::chat::guardados(&raiz).unwrap();
        crate::chat::escribir(&raiz, &chat, "comprar pan").unwrap();
        let m = crate::chat::mensajes(&raiz, &chat).pop().unwrap();
        let ahora = entorno::ahora_utc_ms();
        poner(&raiz, &chat, &m.id, ahora + 3_600_000).unwrap();
        let m = crate::chat::mensajes(&raiz, &chat).pop().unwrap();
        assert!(tiene_hora(&m));
        assert!(de(&raiz, &m).is_some_and(|h| !h.paso(ahora)));
        quitar(&raiz, &chat, &m.id).unwrap();
        let m = crate::chat::mensajes(&raiz, &chat).pop().unwrap();
        assert!(!tiene_hora(&m) && de(&raiz, &m).is_none());
        // Vencido: suena, pierde la hora y la tarjeta la sigue ensenando.
        poner(&raiz, &chat, &m.id, ahora - 1_000).unwrap();
        let (v, _) = vencidos(&raiz, ahora);
        assert_eq!(v.len(), 1);
        let sonados = std::cell::Cell::new(0);
        sonar(&raiz, &v[0].0, &v[0].1, &v[0].2, &|t, _| {
            assert_eq!(t, "comprar pan");
            sonados.set(sonados.get() + 1);
        });
        assert_eq!(sonados.get(), 1);
        let m = crate::chat::mensajes(&raiz, &chat).pop().unwrap();
        assert!(!tiene_hora(&m));
        assert!(de(&raiz, &m).is_some_and(|h| h.paso(ahora)));
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
