//! **Los archivos de una coleccion de solo lectura** (decision 9): quien no
//! puede editarla tampoco cambia sus adjuntos, ni lo dibujado encima. Android
//! 0.289.0 solo lo mira en los mensajes.
//!
//! Quien no puede editarla si puede **pasar lo que falta**: un lector le da a
//! otro lector un adjunto que aun no tiene, y le devuelve al dueno el que
//! perdio. En un chat corriente, o compartido con personas, no hay permisos y
//! nada cambia.

use std::collections::BTreeSet;
use std::io;

use crate::base::Mapa;
use crate::bases1::{identidad, permisos_de};
use crate::canonico::Json;
use crate::diferencia::Paso;
use crate::disco::{self, Disco};
use crate::kotlin;
use crate::registros;

/// Los permisos de los archivos de un chat entre este aparato y otro. Solo lo
/// hay si alguno de los dos no puede editar.
pub struct Archivos {
    yo_edito: bool,
    el_edita: bool,
    /// Los adjuntos que nombran los mensajes de aqui, los tenga o no.
    nombrados: BTreeSet<String>,
}

impl Archivos {
    pub fn de<D: Disco + ?Sized>(d: &D, chat: &str, otro: &str) -> io::Result<Option<Archivos>> {
        let mensajes = d.mensajes_por_clave(chat)?;
        let Some(p) = permisos_de(mensajes.iter().map(|(_, m)| m)) else {
            return Ok(None);
        };
        let yo_edito = p.puede_editar(&identidad(&d.identidad()?.yo.id));
        let el_edita = p.puede_editar(&identidad(otro));
        if yo_edito && el_edita {
            return Ok(None);
        }
        Ok(Some(Archivos {
            yo_edito,
            el_edita,
            nombrados: mensajes.iter().flat_map(|(_, m)| adjuntos(m)).collect(),
        }))
    }

    /// Si se le acepta `rel` con ese `resumen` (si se sabe). `tengo`, si aqui
    /// ya hay uno; `acordado`, lo ultimo en comun.
    pub fn acepta(
        &self,
        rel: &str,
        resumen: Option<&str>,
        tengo: bool,
        acordado: Option<&str>,
    ) -> bool {
        self.el_edita || (!tengo && self.falta(self.yo_edito, rel, resumen, acordado))
    }

    /// Lo que le falta a uno, de quien no puede editar: a otro lector, todo;
    /// a quien edita, lo que ya tuvo o lo que nombran sus mensajes. Un dibujo
    /// nuevo sobre un adjunto suyo, no.
    fn falta(&self, edita: bool, rel: &str, resumen: Option<&str>, acordado: Option<&str>) -> bool {
        !edita || (resumen.is_some() && resumen == acordado) || self.nombrados.contains(rel)
    }

    /// El paso que queda de `p`: lo cambiado por quien no puede no viaja, y
    /// en un choque vale lo de quien puede. `mio` y `suyo` son sus resumenes.
    pub fn paso(
        &self,
        p: Paso,
        mio: Option<&str>,
        suyo: Option<&str>,
        acordado: Option<&str>,
    ) -> Option<Paso> {
        let rel = p.sena().to_string();
        let entra = self.acepta(&rel, suyo, mio.is_some(), acordado);
        let sale =
            self.yo_edito || (suyo.is_none() && self.falta(self.el_edita, &rel, mio, acordado));
        match p {
            Paso::Traer(_) => entra.then_some(p),
            Paso::Mandar(_) => sale.then_some(p),
            Paso::Fusionar(_) => match (entra, sale) {
                (true, true) => Some(p),
                (true, false) => Some(Paso::Traer(rel)),
                (false, true) => Some(Paso::Mandar(rel)),
                (false, false) => None,
            },
        }
    }
}

fn adjuntos(m: &Json) -> Vec<String> {
    let mut l = disco::en_texto(&m.a_texto());
    l.extend(
        kotlin::cadena(m, "ruta")
            .and_then(|r| r.strip_prefix(disco::PORTATIL))
            .map(str::to_string),
    );
    l.extend(registros::rutas_de(kotlin::cadena(m, "texto")));
    l
}

/// Si quien responde le acepta `rel` a quien dirige.
pub fn acepta<D: Disco + ?Sized>(
    d: &D,
    permisos: Option<&Archivos>,
    otro: &str,
    chat: &str,
    rel: &str,
    resumen: Option<&str>,
) -> bool {
    permisos.is_none_or(|p| {
        let base = d.base(otro, chat);
        let archivos: Option<&Mapa> = base.as_ref().map(|b| &b.archivos);
        p.acepta(
            rel,
            resumen,
            d.ruta(chat, rel).exists(),
            archivos.and_then(|a| a.obtener(rel)),
        )
    })
}
