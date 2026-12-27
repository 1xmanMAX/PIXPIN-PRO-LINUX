//! **Los stickers** (27-dic-2026, Android `Stickers.kt`, como en el iPhone):
//! un sticker es una foto PNG con transparencia que se llama
//! `sticker-<huella>.png`. No hay carpeta aparte: **la coleccion son los que
//! hay en los chats**, y asi llega a los demas aparatos por la sincronizacion
//! de siempre. En un PinDesk que no los conoce es una foto mas.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::cuaderno::{Clase, Mensaje};

/// Como empieza su nombre: viaja entre aparatos, no se puede cambiar.
pub const PREFIJO: &str = "sticker-";

/// Si `m` es un sticker.
pub fn es(m: &Mensaje) -> bool {
    m.clase == Some(Clase::Imagen)
        && m.ruta.as_deref().is_some_and(|r| !r.is_empty())
        && m.nombre.starts_with(PREFIJO)
}

/// El mismo dibujo, el mismo nombre (los 8 primeros bytes de su SHA-256): no
/// se repite en la coleccion.
pub fn nombre(png: &[u8]) -> String {
    let huella = pindesk_sincro::disco::sha256_de(&mut &png[..]).unwrap_or_default();
    format!("{PREFIJO}{}.png", huella.get(..16).unwrap_or("0"))
}

/// Un sticker de la coleccion: su nombre, su fichero en este equipo y la
/// ultima vez que se uso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guardado {
    pub nombre: String,
    pub ruta: PathBuf,
    pub cuando: i64,
}

/// La coleccion, haciendose con los mensajes de cada chat.
#[derive(Debug, Default)]
pub struct Coleccion(HashMap<String, Guardado>);

impl Coleccion {
    /// Los de un chat. `fichero`: el de ese mensaje, si esta en este equipo.
    pub fn sumar<'a>(
        &mut self,
        mensajes: impl IntoIterator<Item = &'a Mensaje>,
        fichero: impl Fn(&Mensaje) -> Option<PathBuf>,
    ) {
        for m in mensajes.into_iter().filter(|m| !m.en_buzon && es(m)) {
            if let Some(ya) = self.0.get_mut(&m.nombre) {
                ya.cuando = ya.cuando.max(m.cuando);
            } else if let Some(ruta) = fichero(m) {
                self.0.insert(
                    m.nombre.clone(),
                    Guardado {
                        nombre: m.nombre.clone(),
                        ruta,
                        cuando: m.cuando,
                    },
                );
            }
        }
    }

    /// Sin repetir y el ultimo usado primero, menos los `quitados` de la
    /// coleccion en este equipo (en los chats siguen).
    pub fn lista(self, quitados: &[String]) -> Vec<Guardado> {
        let mut v: Vec<Guardado> = self
            .0
            .into_values()
            .filter(|g| !quitados.contains(&g.nombre))
            .collect();
        v.sort_by(|a, b| {
            b.cuando
                .cmp(&a.cuando)
                .then_with(|| a.nombre.cmp(&b.nombre))
        });
        v
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn m(nombre: &str, cuando: i64) -> Mensaje {
        Mensaje {
            id: format!("{nombre}{cuando}"),
            clase: Some(Clase::Imagen),
            nombre: nombre.into(),
            ruta: Some(format!("adjuntos/{nombre}")),
            cuando,
            ..Mensaje::default()
        }
    }

    #[test]
    fn el_nombre_es_el_del_movil() {
        // El SHA-256 de «abc» empieza por ba7816bf8f01cfea.
        assert_eq!(nombre(b"abc"), "sticker-ba7816bf8f01cfea.png");
        assert_eq!(nombre(b"abc"), nombre(b"abc"));
        assert_ne!(nombre(b"abc"), nombre(b"abd"));
    }

    #[test]
    fn la_coleccion_no_repite_y_el_ultimo_usado_va_primero() {
        let mut foto = m("foto.png", 9);
        assert!(!es(&foto));
        foto.nombre = "sticker-aa.png".into();
        foto.clase = Some(Clase::Archivo);
        assert!(!es(&foto), "uno adjunto como archivo no lo es");
        let mut del_buzon = m("sticker-dd.png", 50);
        del_buzon.en_buzon = true;
        let v = [
            m("sticker-aa.png", 1),
            m("sticker-bb.png", 5),
            m("sticker-aa.png", 8),
            m("sticker-cc.png", 9),
            m("foto.png", 10),
            del_buzon,
        ];
        let hecha = |quitados: &[String]| {
            let mut c = Coleccion::default();
            // El `cc` aun no ha llegado a este equipo.
            c.sumar(&v, |m| (m.nombre != "sticker-cc.png").then(|| "x".into()));
            c.lista(quitados)
                .into_iter()
                .map(|g| (g.nombre, g.cuando))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            hecha(&[]),
            [("sticker-aa.png".into(), 8), ("sticker-bb.png".into(), 5)]
        );
        assert_eq!(hecha(&["sticker-aa.png".into()]).len(), 1);
    }
}
