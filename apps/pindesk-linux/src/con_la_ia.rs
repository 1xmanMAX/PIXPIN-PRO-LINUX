//! **Lo hablado con la IA, aparte** (manual de la voz y el chat, §8; el
//! `asistente/chat.rs` del iPad): un chat tiene dos lados, «Chat» e «IA».
//!
//! Un mensaje es de la IA del chat si lo escribió ella (`aparato == "IA"`),
//! es una nota que la menciona (`@asistente`) o lleva `"conLaIa": true` en
//! `resto`: lo que se manda desde el lado de la IA sin mencionarla (una
//! foto, un archivo). Los aparatos que no lo conocen lo conservan y lo
//! enseñan en el chat, como antes.
//!
//! | | «Chat» | «IA» |
//! |---|---|---|
//! | Nota mía normal | sí | no |
//! | `@asistente …` y su respuesta | no | sí |
//! | Foto o archivo con `conLaIa` | no | sí |
//! | Lienzo, tabla o documento que hizo la IA | sí | sí |
//!
//! El chat «Asistente» no se parte: ahí todo es de la IA.

use std::collections::HashSet;
use std::path::Path;

use pindesk_proyecto::almacen;
use pindesk_proyecto::cuaderno::{self, Clase, Mensaje};

/// La mención que lo llama desde otro chat.
pub const MENCION: &str = "@asistente";
/// El campo nuevo, en `resto`.
pub const CON_LA_IA: &str = "conLaIa";

fn de_la_ia(s: &Option<String>) -> bool {
    s.as_deref()
        .is_some_and(|s| matches!(s.to_ascii_lowercase().as_str(), "ia" | "asistente"))
}

/// Si lo escribió la IA.
pub fn es_del_asistente(m: &Mensaje) -> bool {
    de_la_ia(&m.aparato) || de_la_ia(&m.origen)
}

fn es_nota(m: &Mensaje) -> bool {
    matches!(m.clase, None | Some(Clase::Nota))
}

/// Si el texto la menciona (palabra entera, sin mirar mayúsculas).
pub fn menciona(texto: &str) -> bool {
    let bajo = texto.to_lowercase();
    let mut desde = 0;
    while let Some(i) = bajo[desde..].find(MENCION) {
        let i = desde + i;
        let fin = i + MENCION.len();
        let antes = i == 0
            || !bajo[..i]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric);
        let despues = !bajo[fin..]
            .chars()
            .next()
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        if antes && despues {
            return true;
        }
        desde = fin;
    }
    false
}

/// **Lo hablado con la IA en un chat**: lo suyo, lo que la menciona y lo que
/// se le mandó desde su lado.
pub fn es_con_la_ia(m: &Mensaje) -> bool {
    es_del_asistente(m)
        || m.resto.get(CON_LA_IA).and_then(|v| v.as_bool()) == Some(true)
        || (es_nota(m) && menciona(&m.texto))
}

/// Lo que solo se ve en el lado de la IA: un documento que hizo ella (un
/// lienzo, una tabla) también es del chat.
pub fn solo_de_la_ia(m: &Mensaje) -> bool {
    es_con_la_ia(m) && !(es_del_asistente(m) && !es_nota(m))
}

/// En el lado de la IA ya se sabe para quien es: lo escrito se ve sin la
/// mencion delante (solo al pintar; en el disco sigue igual).
pub fn sin_mencion_delante(m: &mut Mensaje) {
    if es_del_asistente(m) || !m.texto.to_lowercase().starts_with(MENCION) {
        return;
    }
    let resto = m.texto[MENCION.len()..].trim_start_matches([',', ':', ' ', '\n']);
    if !resto.is_empty() {
        m.texto = resto.to_string();
    }
}

/// Si `m` se ve en ese lado.
pub fn se_ve(m: &Mensaje, lado_ia: bool) -> bool {
    if lado_ia {
        es_con_la_ia(m)
    } else {
        !solo_de_la_ia(m)
    }
}

/// Si el chat se parte en dos lados (el «Asistente» no).
pub fn se_parte(nombre_del_chat: &str) -> bool {
    !nombre_del_chat.trim().eq_ignore_ascii_case("asistente")
}

/// **Lo puesto desde el lado de la IA, suyo**: los mensajes de este aparato
/// que no estaban en `antes` (ids) y no son ya de la IA llevan `conLaIa`.
/// Devuelve cuántos.
pub fn lo_nuevo_es_suyo(
    raiz: &Path,
    chat: &str,
    aparato: &str,
    antes: &HashSet<String>,
) -> std::io::Result<usize> {
    let carpeta = almacen::carpeta(raiz, chat);
    let es = |m: &Mensaje| {
        !antes.contains(&m.id)
            && !es_con_la_ia(m)
            && !cuaderno::es_de_sistema(m)
            && m.aparato.as_deref() == Some(aparato)
    };
    let nuevos: Vec<String> = crate::chat::mensajes(raiz, chat)
        .into_iter()
        .filter(|m| es(m))
        .map(|m| m.id)
        .collect();
    let mut n = 0;
    for id in nuevos {
        // Sobre lo que haya en ese momento.
        let hecho = cuaderno::cambiar(&carpeta, &id, |m| {
            let si = es(m);
            if si {
                m.resto.insert(CON_LA_IA.into(), true.into());
            }
            si
        })?;
        n += usize::from(hecho.is_some());
    }
    Ok(n)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn nota(texto: &str) -> Mensaje {
        Mensaje {
            texto: texto.into(),
            ..Mensaje::default()
        }
    }

    #[test]
    fn que_se_ve_en_cada_lado() {
        let mia = nota("hola");
        assert!(se_ve(&mia, false) && !se_ve(&mia, true));
        let pregunta = nota("Oye @Asistente, ¿cuánto mide?");
        assert!(!se_ve(&pregunta, false) && se_ve(&pregunta, true));
        assert!(!menciona("@asistentes") && !menciona("x@asistente") && menciona("@asistente:"));
        let mut respuesta = nota("Mide 4 m");
        respuesta.aparato = Some("IA".into());
        assert!(!se_ve(&respuesta, false) && se_ve(&respuesta, true));
        let mut foto = Mensaje {
            clase: Some(Clase::Imagen),
            ..Mensaje::default()
        };
        assert!(se_ve(&foto, false));
        foto.resto.insert(CON_LA_IA.into(), true.into());
        assert!(!se_ve(&foto, false) && se_ve(&foto, true));
        // Un lienzo que hizo ella: en los dos.
        let lienzo = Mensaje {
            clase: Some(Clase::Dibujo),
            aparato: Some("IA".into()),
            ..Mensaje::default()
        };
        assert!(se_ve(&lienzo, false) && se_ve(&lienzo, true));
        assert!(!se_parte("Asistente") && se_parte("Obra"));
        let mut p = nota("@Asistente: ¿cuánto mide?");
        sin_mencion_delante(&mut p);
        assert_eq!(p.texto, "¿cuánto mide?");
    }

    #[test]
    fn lo_mandado_desde_la_ia_se_queda_alli() {
        let r = std::env::temp_dir().join(format!("pindesk-con-la-ia-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let id = crate::chat::crear(&r, "Obra").unwrap();
        crate::chat::escribir(&r, &id, "del chat").unwrap();
        let antes: HashSet<String> = crate::chat::mensajes(&r, &id)
            .into_iter()
            .map(|m| m.id)
            .collect();
        crate::chat::escribir(&r, &id, "para la IA").unwrap();
        let aparato = crate::chat::aparato(&r);
        assert_eq!(lo_nuevo_es_suyo(&r, &id, &aparato, &antes).unwrap(), 1);
        // Ya marcado: otra vez no cambia nada.
        assert_eq!(lo_nuevo_es_suyo(&r, &id, &aparato, &antes).unwrap(), 0);
        let v = crate::chat::mensajes(&r, &id);
        let lado = |ia: bool| -> Vec<&str> {
            v.iter()
                .filter(|m| se_ve(m, ia))
                .map(|m| m.texto.as_str())
                .collect()
        };
        assert_eq!(lado(false), ["del chat"]);
        assert_eq!(lado(true), ["para la IA"]);
        // En el disco, el campo que viaja.
        let t = std::fs::read_to_string(almacen::carpeta(&r, &id).join("guardados.jsonl")).unwrap();
        assert!(t.contains("\"conLaIa\":true"));
        let _ = std::fs::remove_dir_all(&r);
    }
}
