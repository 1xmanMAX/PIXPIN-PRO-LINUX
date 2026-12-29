//! **Lo que llega de otro aparato, en el lienzo abierto** (28-dic-2026,
//! Android `LienzoAlDia.traer` y `JuntarEscenas`): sin cerrarlo, sin perder lo
//! que falta por guardar ni lo de deshacer, y con los numeros de siempre en
//! las figuras de siempre (la seleccion y el historial van por numero).
//!
//! Es la misma fusion que al guardar ([`super::guardar`]). Despues, lo comun
//! con el fichero ([`EnComun`]) es lo que se acaba de leer: el siguiente
//! guardado parte de ahi.
//!
//! Sin ventana ni hilos: quien edita lo llama desde otro hilo con una copia de
//! su escena (`ventana_editor::ponerse_al_dia`).

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use pindesk_motor2d::excalidraw::{self, Entrada, Lienzo, a_escena, con_escena, escribir};
use pindesk_motor2d::leidos::{Sello, sello_de};
use pindesk_motor2d::{Elemento, Escena, nudos};
use serde_json::Value;

use super::{con_lo_que_espera, juntar, juntar_y_nombres, rescatar_lo_cambiado};

/// Lo ultimo que el editor tiene en comun con el fichero.
#[derive(Debug, Clone)]
pub struct EnComun {
    pub sello: Option<Sello>,
    pub lienzo: Arc<Lienzo>,
    /// El numero en la escena de cada entrada nuestra del lienzo, en orden.
    pub numeros: Vec<u64>,
}

impl EnComun {
    /// Recien abierto: `escena` es `a_escena(lienzo)`, que numera en orden.
    pub fn al_abrir(sello: Option<Sello>, lienzo: Arc<Lienzo>) -> EnComun {
        let n = nuestras(&lienzo).count() as u64;
        EnComun {
            sello,
            lienzo,
            numeros: (1..=n).collect(),
        }
    }

    /// `escena` como la espera `con_escena` con este lienzo.
    pub fn para_escribir(&self, escena: &Escena) -> Escena {
        escena.renumerada(&self.numeros)
    }
}

/// Lo que salio de [`traer`].
pub struct Traido {
    pub comun: EnComun,
    pub escena: Escena,
    /// Si cambia algo de lo que se ve.
    pub cambia: bool,
}

/// **`escena` con lo que otro dejo en `ruta`** desde `comun`. `None` si no hay
/// nada nuevo o no se deja juntar (entonces se junta, o se aparta, al
/// guardar).
pub fn traer(raiz: &Path, ruta: &Path, comun: &EnComun, escena: &Escena) -> Option<Traido> {
    // El sello, antes que el texto: de cambiar entre medias, se vuelve a mirar.
    let sello = sello_de(ruta)?;
    if Some(sello) == comun.sello {
        return None;
    }
    let suyo = std::fs::read_to_string(ruta).ok()?;
    let suyo = con_lo_que_espera(raiz, ruta, suyo);
    let (comun, escena, cambia) = poner(sello, &suyo, comun, escena)?;
    Some(Traido {
        comun,
        escena,
        cambia,
    })
}

fn poner(
    sello: Sello,
    suyo: &str,
    comun: &EnComun,
    escena: &Escena,
) -> Option<(EnComun, Escena, bool)> {
    let l_suyo = excalidraw::leer(suyo).ok()?;
    let mut base = escribir(&comun.lienzo);
    let mio = escribir(&con_escena(&comun.lienzo, &comun.para_escribir(escena)));
    let l_mio = excalidraw::leer(&mio).ok()?;
    // Dos figuras con el mismo id no se sabe cual es cual: al guardar.
    let (de_suyo, de_mio) = (por_id(&l_suyo)?, por_id(&l_mio)?);
    rescatar_lo_cambiado(&mut base, &mio, suyo);
    let (junto, nombres) = juntar_y_nombres(Some(&base), &mio, suyo)?;
    let l_junto = excalidraw::leer(&junto).ok()?;
    let de_junto = por_id(&l_junto)?;

    let mut viejas: HashMap<&str, &Elemento> = HashMap::new();
    for e in &escena.elementos {
        if viejas
            .insert(e.extras.id_de_fichero.as_deref()?, e)
            .is_some()
        {
            return None;
        }
    }
    // Una de aqui que se llamaba como otra nacida alli cambia de nombre.
    let se_llamaba: HashMap<&str, &str> = nombres
        .iter()
        .map(|(a, b)| (b.as_str(), a.as_str()))
        .collect();
    let la_de_aqui = |id: &str| match se_llamaba.get(id) {
        Some(antes) => viejas.get(antes).copied(),
        None if nombres.contains_key(id) => None,
        None => viejas.get(id).copied(),
    };

    let partida = a_escena(&l_junto);
    let mut siguiente = escena.siguiente_id.max(partida.siguiente_id).max(1);
    let mut otro_numero = || {
        siguiente += 1;
        siguiente - 1
    };
    let mut numero: HashMap<&str, u64> = HashMap::new();
    let mut elementos: Vec<Elemento> = Vec::new();
    let mut puestas: HashSet<u64> = HashSet::new();
    // Las que ya estaban y el otro cambio, por su numero.
    let mut tocadas: HashMap<u64, &str> = HashMap::new();
    let mut cambia = false;
    for (id, e) in nuestras(&l_junto) {
        let vieja = la_de_aqui(id);
        let n = vieja.map_or_else(&mut otro_numero, |v| v.id);
        numero.insert(id, n);
        puestas.insert(n);
        match vieja {
            // Tal como la deje: la de la escena, sin pasar por el fichero.
            Some(v) if de_mio.get(id).is_some_and(|(m, _)| *m == e) => elementos.push(v.clone()),
            _ => {
                let version = vieja.map_or(0, |v| v.version).max(e.version) + 1;
                cambia |= !e.borrado || vieja.is_some_and(|v| !v.borrado);
                if vieja.is_some() {
                    tocadas.insert(n, id);
                }
                elementos.push(Elemento {
                    id: n,
                    version,
                    ..e.clone()
                });
            }
        }
    }
    // Lo que no esta en lo junto: lo que el otro quito, borrado (deshacer lo
    // necesita); lo que aun no se escribe (una foto recien pegada), se queda.
    for v in &escena.elementos {
        if puestas.contains(&v.id) {
            continue;
        }
        let mut v = v.clone();
        let id = v.extras.id_de_fichero.clone().unwrap_or_default();
        if !v.borrado && de_mio.contains_key(id.as_str()) {
            v.borrado = true;
            v.version += 1;
            cambia = true;
        }
        elementos.push(v);
    }
    let orden = |l: &[Elemento]| {
        l.iter()
            .filter(|e| !e.borrado)
            .map(|e| e.id)
            .collect::<Vec<_>>()
    };
    cambia |= orden(&elementos) != orden(&escena.elementos);

    // Lo que guarda deshacer de lo que el otro cambio, con lo suyo dentro.
    let de_base = por_id(&comun.lienzo).unwrap_or_default();
    let con_lo_suyo = |antes: &Elemento| -> Option<Elemento> {
        let id = *tocadas.get(&antes.id)?;
        let borrada = de_junto.get(id).is_none_or(|(e, _)| e.borrado);
        if borrada {
            return Some(Elemento {
                borrado: true,
                ..antes.clone()
            });
        }
        juntar_una(de_base.get(id)?.1, antes, de_suyo.get(id)?.1)
    };
    let mut nueva = escena.clone();
    nueva.poner_lo_de_fuera(elementos, con_lo_suyo);

    // Lo que no son figuras: de quien lo cambio.
    let de_aqui = a_escena(&l_mio);
    if partida.fondo != de_aqui.fondo {
        nueva.fondo = partida.fondo;
        cambia = true;
    }
    if partida.escala != de_aqui.escala {
        nueva.escala = partida.escala;
        cambia = true;
    }
    if partida.referencias_visibles != de_aqui.referencias_visibles {
        nueva.referencias_visibles = partida.referencias_visibles;
        cambia = true;
    }
    if (&partida.tablas, partida.origen_coordenadas)
        != (&de_aqui.tablas, de_aqui.origen_coordenadas)
    {
        nueva.tablas = partida.tablas;
        nueva.origen_coordenadas = partida.origen_coordenadas;
        cambia = true;
    }
    if l_junto.resto.get("alfileres") != l_mio.resto.get("alfileres") {
        nueva.alfileres = nudos::leer_del_fichero(&l_junto.resto, &nueva.elementos);
        cambia = true;
    }

    let numeros = nuestras(&l_suyo)
        .map(|(id, _)| numero.get(id).copied().unwrap_or_else(&mut otro_numero))
        .collect();
    nueva.siguiente_id = nueva.siguiente_id.max(siguiente);
    let comun = EnComun {
        sello: Some(sello),
        lienzo: Arc::new(l_suyo),
        numeros,
    };
    Some((comun, nueva, cambia))
}

/// Las figuras que se saben dibujar, con su `id` del fichero (vacio, sin el).
fn nuestras(l: &Lienzo) -> impl Iterator<Item = (&str, &Elemento)> {
    l.entradas.iter().filter_map(|e| match e {
        Entrada::Nuestro { elemento, .. } => Some((
            elemento.extras.id_de_fichero.as_deref().unwrap_or_default(),
            elemento,
        )),
        Entrada::Ajeno(_) => None,
    })
}

/// Por su `id`. `None` si a alguna le falta o se repite.
fn por_id(l: &Lienzo) -> Option<HashMap<&str, (&Elemento, &Value)>> {
    let mut m = HashMap::new();
    for e in &l.entradas {
        let Entrada::Nuestro { elemento, original } = e else {
            continue;
        };
        let id = elemento.extras.id_de_fichero.as_deref()?;
        if m.insert(id, (elemento, &**original)).is_some() {
            return None;
        }
    }
    Some(m)
}

/// `antes` (como estaba aqui) con lo que el otro cambio de `base` a `suya`.
fn juntar_una(base: &Value, antes: &Elemento, suya: &Value) -> Option<Elemento> {
    let solo = |v: &Value| serde_json::json!({ "elements": [v] }).to_string();
    let base = solo(base);
    let l = excalidraw::leer(&base).ok()?;
    let mut e = Escena::nueva();
    e.anadir_tal_cual(antes.clone());
    let mio = escribir(&con_escena(&l, &e));
    let junta = excalidraw::leer(&juntar(Some(&base), &mio, &solo(suya))?).ok()?;
    let (_, junta) = nuestras(&junta).next()?;
    Some(Elemento {
        id: antes.id,
        version: antes.version,
        borrado: antes.borrado,
        ..junta.clone()
    })
}

#[cfg(test)]
mod pruebas;
