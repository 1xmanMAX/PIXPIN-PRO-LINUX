//! **La pista de vocabulario de la pildora** (Android `PistaDeVoz.kt`,
//! `d7efdc36`; el dueno: «que me entienda mejor»): lo que el usuario puede
//! nombrar —sus chats, las ventanas que tiene abiertas— y las palabras de la
//! app que un reconocedor general escribe mal («Canvas», «Revit», «DWG»). Va
//! al servidor con cada frase (`x-pindesk-pista`, que Whisper en Groq toma
//! como lo dicho antes y escribe esos nombres igual); Vosk, Whisper en el PC
//! y el de Windows no la usan.

use std::collections::HashSet;
use std::path::Path;

/// Las de la app, siempre.
pub const DE_LA_APP: &[&str] = &[
    "PinDesk",
    "Canvas",
    "lienzo",
    "PDF",
    "Revit",
    "AutoCAD",
    "DWG",
    "IFC",
    "plano",
    "modelo 3D",
    "Excel",
    "Word",
    "tareas",
    "horario",
    "ajustes",
    "captura",
    "pilotes",
    "cimentación",
    "Claude",
    "DeepSeek",
];

/// **La pista** (puro): lo abierto, las de la app y los chats, sin repetir
/// y sin pasar de `max` letras (lo primero, lo mas probable).
pub fn pista(abiertos: &[String], chats: &[String], max: usize) -> String {
    let mut vistos = HashSet::new();
    let mut r = String::new();
    let todos = abiertos
        .iter()
        .map(String::as_str)
        .chain(DE_LA_APP.iter().copied())
        .chain(chats.iter().map(String::as_str));
    for t0 in todos {
        let t: String = t0
            .chars()
            .map(|c| if c.is_control() || c == ',' { ' ' } else { c })
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(60)
            .collect();
        if t.chars().count() < 2 || !vistos.insert(t.to_lowercase()) {
            continue;
        }
        let mas = if r.is_empty() { t } else { format!(", {t}") };
        if r.chars().count() + mas.chars().count() > max {
            break;
        }
        r.push_str(&mas);
    }
    r
}

/// El nombre de una ventana sin el « - PinDesk» ni la extension.
fn sin_programa(titulo: &str) -> String {
    let t = titulo.rsplit_once(" - ").map_or(titulo, |(a, _)| a).trim();
    match t.rsplit_once('.') {
        Some((nombre, ext)) if !nombre.is_empty() && ext.len() <= 5 && !ext.contains(' ') => {
            nombre.to_string()
        }
        _ => t.to_string(),
    }
}

/// **La de ahora**: las ventanas de delante, las de la app y los chats.
pub fn ahora(raiz: &Path) -> Option<String> {
    let abiertos: Vec<String> = pindesk_shell::ventanas_visibles::ventanas_visibles()
        .into_iter()
        .take(4)
        .map(|v| sin_programa(&v.titulo))
        .collect();
    let chats: Vec<String> = pindesk_proyecto::almacen::Indice::leer(raiz)
        .proyectos
        .into_iter()
        .map(|f| f.nombre)
        .take(40)
        .collect();
    let p = pista(&abiertos, &chats, pindesk_cuenta::voz_a_texto::MAX_PISTA);
    (!p.is_empty()).then_some(p)
}

/// Cada cuanto se vuelven a mirar los nombres del usuario (Android
/// `VocabularioDelUsuario.VIGENCIA_MS`).
const VIGENCIA: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// **Los nombres que puede decir el usuario** (Android
/// `VocabularioDelUsuario`): los de sus archivos y paginas (lo mas nuevo
/// primero) y sus chats.
fn nombres_del_usuario(raiz: &Path) -> Vec<String> {
    use pindesk_proyecto::almacen;
    use pindesk_proyecto::cuaderno::{Clase, Cuaderno};
    let fichas = almacen::Indice::leer(raiz).proyectos;
    let mut archivos: Vec<(i64, String)> = Vec::new();
    for f in &fichas {
        let Ok(c) = Cuaderno::leer_de(&almacen::carpeta(raiz, &f.id)) else {
            continue;
        };
        for m in &c.mensajes {
            if m.en_buzon
                || !matches!(
                    m.clase,
                    Some(Clase::Archivo | Clase::Pagina | Clase::Imagen)
                )
            {
                continue;
            }
            let n = pindesk_agente::texto::sin_extension(m.nombre.trim()).trim();
            if !n.is_empty() {
                archivos.push((m.cuando, n.to_string()));
            }
        }
    }
    archivos.sort_by_key(|a| std::cmp::Reverse(a.0));
    archivos
        .into_iter()
        .map(|(_, n)| n)
        .chain(fichas.into_iter().map(|f| f.nombre))
        .collect()
}

/// **El vocabulario de la voz de ahora** (Android 0.241,
/// `VocabularioDeVoz`): las palabras que el usuario le enseno (primero: las
/// quiso el, Android `24ca7223`), sus nombres y la base de terminos
/// tecnicos, mirados como mucho cada [`VIGENCIA`]. Para corregir lo oido
/// («dipsik» → «DeepSeek») antes del modelo.
pub fn terminos(raiz: &Path) -> Vec<pindesk_agente::vocabulario::Termino> {
    let mut t = crate::asistente::palabras_de_voz::terminos(raiz);
    t.extend(terminos_de_siempre(raiz));
    t
}

/// Los nombres del usuario y la base, guardados [`VIGENCIA`].
fn terminos_de_siempre(raiz: &Path) -> Vec<pindesk_agente::vocabulario::Termino> {
    use std::sync::{Mutex, OnceLock};
    use std::time::Instant;
    type Guardado = Option<(Instant, Vec<pindesk_agente::vocabulario::Termino>)>;
    static GUARDADO: OnceLock<Mutex<Guardado>> = OnceLock::new();
    let g = GUARDADO.get_or_init(|| Mutex::new(None));
    if let Ok(v) = g.lock()
        && let Some((cuando, t)) = v.as_ref()
        && cuando.elapsed() < VIGENCIA
    {
        return t.clone();
    }
    let t = pindesk_agente::vocabulario::terminos(&nombres_del_usuario(raiz));
    if let Ok(mut v) = g.lock() {
        *v = Some((Instant::now(), t.clone()));
    }
    t
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_pista_lleva_lo_abierto_primero_sin_repetir_ni_pasarse() {
        let abiertos = vec!["Plano Juliaca".to_string(), "canvas".to_string()];
        let chats = vec!["Obra, Puno".to_string(), "PLANO JULIACA".to_string()];
        let p = pista(&abiertos, &chats, 400);
        assert!(p.starts_with("Plano Juliaca, canvas, PinDesk"));
        assert!(!p.contains("Canvas,"), "Canvas ya iba (canvas)");
        assert!(p.ends_with("Obra Puno"));
        assert!(pista(&abiertos, &chats, 30).chars().count() <= 30);
    }

    #[test]
    fn el_titulo_sin_el_programa_ni_la_extension() {
        assert_eq!(sin_programa("Plano Juliaca.dwg - PinDesk"), "Plano Juliaca");
        assert_eq!(sin_programa("Tareas"), "Tareas");
        assert_eq!(sin_programa("v. 2.0 de algo"), "v. 2.0 de algo");
    }
}
