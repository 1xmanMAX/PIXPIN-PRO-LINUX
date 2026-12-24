//! **Ponerse al dia con un solo lienzo, antes de escribir en el** (Android
//! `sincro/AlDia.kt`). Una vuelta compara el chat entero; esto pregunta por
//! un archivo y lo junta. Va en dos tiempos, en dos conexiones cortas:
//! primero se mira que version tiene cada aparato ([`mirar`]) y luego se trae
//! ([`traer`]).
//!
//! Lo juntado queda **acordado** ([`Sesion::apuntar_archivo`]): sin eso, la
//! vuelta siguiente veria los dos lados cambiados desde lo de antes y un trazo
//! borrado podria volver.

use std::io::{Read, Write};

use crate::disco::{self, Disco};
use crate::protocolo::{Hecho, Resultado, Sesion};

/// La version de un lienzo en un aparato.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// Cuando se toco, en la hora de aqui.
    pub tocado: i64,
    pub resumen: String,
}

/// La de aqui, si lo hay.
pub fn de_aqui<D: Disco + ?Sized>(d: &D, chat: &str, rel: &str) -> Option<Version> {
    let l = d.archivos(chat, &Default::default()).ok()?;
    l.into_iter().find(|a| a.ruta == rel).map(|a| Version {
        tocado: a.tocado,
        resumen: a.resumen,
    })
}

/// La del otro, sin mover nada.
pub fn mirar<D: Disco + ?Sized, F: Read + Write>(
    s: &mut Sesion<'_, D, F>,
    chat: &str,
    rel: &str,
) -> Resultado<Option<Version>> {
    let desfase = s.desfase;
    Ok(s.info_de(chat, rel)?.map(|a| Version {
        tocado: a.tocado - desfase,
        resumen: a.resumen,
    }))
}

/// **Junta ese lienzo con el del otro** y lo deja acordado; y se trae las
/// imagenes y demas archivos que nombra y aqui no estan, que sin ellos se
/// veria con huecos. Devuelve si aqui cambio.
pub fn traer<D: Disco + ?Sized, F: Read + Write>(
    s: &mut Sesion<'_, D, F>,
    chat: &str,
    rel: &str,
    ahora: i64,
    hecho: &mut Hecho,
) -> Resultado<bool> {
    let d = s.disco();
    // Antes de tocar nada, como estaba: es lo que deja volver atras.
    let motivo = format!("Antes de ponerme al día con {}", s.otro.nombre);
    d.hacer_copia(chat, &motivo, ahora)?;
    let antes = d.resumen_de_archivo(chat, rel).ok();
    uno(s, chat, rel, hecho)?;
    let faltan = d.texto_de(chat, rel).map_or_else(
        |_| Vec::new(),
        |t| {
            let mut l = disco::en_texto(&t);
            l.retain(|r| disco::permitida(r) && !d.ruta(chat, r).exists());
            l.sort();
            l.dedup();
            l
        },
    );
    for r in faltan {
        uno(s, chat, &r, hecho)?;
    }
    Ok(d.resumen_de_archivo(chat, rel).ok() != antes)
}

fn uno<D: Disco + ?Sized, F: Read + Write>(
    s: &mut Sesion<'_, D, F>,
    chat: &str,
    rel: &str,
    hecho: &mut Hecho,
) -> Resultado<()> {
    let prep = s.solo_este_archivo(chat, rel)?;
    s.aplicar_archivos(&prep, hecho, &mut |_| {})?;
    s.apuntar_archivo(chat, rel)
}
