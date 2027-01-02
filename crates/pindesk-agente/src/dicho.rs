//! **Lo que se entiende de lo dicho sin preguntar a nadie** (2-ene-2027,
//! `agente_mac.rs` del iPad y `LoDicho.kt` de Android): moverse por lo que
//! hay delante ([`manejo_dicho`]), los saludos ([`cortesia`]), el nombre que
//! le pone el usuario ([`nombre_que_le_pone`]) y si pregunta por el documento
//! o por algo que solo se ve. Y el texto de un documento a la medida de una
//! conversacion ([`resumible`]). Puro.

/// Con tantas letras en la pagina, no es un escaneado ni una lamina.
pub const LETRAS_QUE_BASTAN: usize = 200;
/// Lo que se manda como mucho de un documento.
pub const LETRAS_DEL_DOCUMENTO: usize = 120_000;

/// La señal de un texto ya mandado: cambia si cambia.
pub fn marca_de(t: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    t.hash(&mut h);
    format!("[ref {:08x}]", h.finish() as u32)
}

/// **Que lo piense** («piénsalo bien», «think hard»): contesta el modelo de
/// siempre, no el rapido.
pub fn pide_pensar(pedido: &str) -> bool {
    let t = en_palabras(pedido);
    [
        " piensalo",
        " piensatelo",
        " piensa bien",
        " piensa mejor",
        " pensandolo bien",
        " con calma",
        " a fondo",
        " razonalo",
        " think hard",
        " think carefully",
        " think it through",
        " think about it",
    ]
    .iter()
    .any(|x| t.contains(x))
}

/// «Te llamas Pepe», «quiero que te llames Lola»: el nombre que le pone.
pub fn nombre_que_le_pone(pedido: &str) -> Option<String> {
    let t = en_palabras(pedido);
    let dicho = [
        " te llamaras ",
        " te voy a llamar ",
        " te vas a llamar ",
        " quiero que te llames ",
        " tu nombre es ",
        " tu nombre sera ",
        " ahora te llamas ",
        " llamate ",
        " your name is ",
        " i will call you ",
    ]
    .iter()
    .find_map(|x| t.split_once(x).map(|(_, r)| r.split_whitespace().count()))
    .or_else(|| {
        t.strip_prefix(" te llamas ")
            .map(|r| r.split_whitespace().count())
    })?;
    if !(1..=2).contains(&dicho) || pedido.contains('?') {
        return None;
    }
    let palabras: Vec<&str> = pedido.split_whitespace().collect();
    let n: Vec<String> = palabras[palabras.len().checked_sub(dicho)?..]
        .iter()
        .map(|p| {
            let p = p.trim_matches(|c: char| !c.is_alphanumeric());
            let mut l = p.chars();
            l.next()
                .map(|c| c.to_uppercase().collect::<String>() + l.as_str())
                .unwrap_or_default()
        })
        .collect();
    Some(n.join(" ")).filter(|n| !n.trim().is_empty())
}

pub fn resumible(paginas: &[String]) -> String {
    let n = paginas.len().max(1);
    let todo: usize = paginas.iter().map(|p| p.trim().chars().count() + 16).sum();
    // Con muchas paginas, a saltos: de cada una, algo que se entienda.
    let salto = if todo <= LETRAS_DEL_DOCUMENTO {
        1
    } else {
        n.div_ceil(LETRAS_DEL_DOCUMENTO / 400)
    };
    let cada = if todo <= LETRAS_DEL_DOCUMENTO {
        usize::MAX
    } else {
        LETRAS_DEL_DOCUMENTO / n.div_ceil(salto) - 16
    };
    paginas
        .iter()
        .enumerate()
        .step_by(salto)
        .filter(|(_, p)| !p.trim().is_empty())
        .map(|(i, p)| {
            format!(
                "[página {}]\n{}",
                i + 1,
                p.trim().chars().take(cada).collect::<String>()
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Un texto llano con un blanco a cada lado, para buscar palabras enteras.
fn en_palabras(t: &str) -> String {
    let t: String = crate::estudio::plano(t)
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    format!(" {} ", t.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// «¿De qué trata?», «resúmelo», «léeme la página»: del documento de delante.
pub fn pregunta_por_el_documento(pedido: &str) -> bool {
    let t = en_palabras(pedido);
    [
        " resum",
        " de que trata",
        " de que va",
        " documento",
        " pagina",
        " parrafo",
        " que dice",
        " que pone",
        " explica",
        " lee ",
        " leeme",
        " traduc",
        " seleccion",
        " summar",
        " what is this about",
        " document ",
        " page ",
        " paragraph",
        " explain",
        " read ",
        " translate",
    ]
    .iter()
    .any(|x| t.contains(x))
}

/// Lo que se ve y no se lee: una figura, una foto, un plano, una formula.
pub fn pregunta_por_una_figura(pedido: &str) -> bool {
    let t = en_palabras(pedido);
    [
        " grafic",
        " figura",
        " imagen",
        " dibujo",
        " diagrama",
        " formula",
        " tabla",
        " plano",
        " simbolo",
        " foto",
        " esquema",
        " color",
        " ves ",
        " mira ",
        " pantalla",
        " indicame",
        " senala",
        " donde esta",
        " cual de ",
        " cual es ",
        " encierra",
        " enmarca",
        " resalta",
        " recuadr",
        " chart",
        " graph",
        " figure",
        " picture",
        " image",
        " table",
        " symbol",
        " screen",
        " look ",
        " diagram",
        " drawing",
    ]
    .iter()
    .any(|x| t.contains(x))
}

/// **Lo que se puede hacer con lo que hay delante**: su nombre (el de
/// `manejar_app`) y como se dice, entero.
pub const MANEJOS: &[(&str, &[&str])] = &[
    (
        "pagina_siguiente",
        &[
            "siguiente",
            "siguiente pagina",
            "pagina siguiente",
            "la siguiente",
            "la siguiente pagina",
            "pasa la pagina",
            "pasa pagina",
            "pasa de pagina",
            "pasa a la siguiente",
            "pasa a la siguiente pagina",
            "pasa a la pagina siguiente",
            "ve a la siguiente pagina",
            "ve a la pagina siguiente",
            "next",
            "next page",
            "go to the next page",
        ],
    ),
    (
        "pagina_anterior",
        &[
            "anterior",
            "pagina anterior",
            "la anterior",
            "la pagina anterior",
            "vuelve a la pagina anterior",
            "ve a la pagina anterior",
            "pasa a la anterior",
            "pasa a la pagina anterior",
            "regresa a la pagina anterior",
            "previous",
            "previous page",
            "go to the previous page",
        ],
    ),
    (
        "primera_pagina",
        &[
            "primera pagina",
            "ve a la primera pagina",
            "ve al principio",
            "al principio",
            "llevame al principio",
            "first page",
            "go to the first page",
        ],
    ),
    (
        "ultima_pagina",
        &[
            "ultima pagina",
            "ve a la ultima pagina",
            "ve al final",
            "al final",
            "llevame al final",
            "last page",
            "go to the last page",
        ],
    ),
    (
        "bajar",
        &[
            "baja",
            "baja un poco",
            "mas abajo",
            "sigue bajando",
            "scroll down",
            "go down",
        ],
    ),
    (
        "subir",
        &[
            "sube",
            "sube un poco",
            "mas arriba",
            "sigue subiendo",
            "scroll up",
            "go up",
        ],
    ),
    (
        "acercar",
        &[
            "acerca",
            "acercalo",
            "acercate",
            "acerca un poco",
            "haz zoom",
            "mas zoom",
            "amplia",
            "amplialo",
            "hazlo mas grande",
            "zoom in",
        ],
    ),
    (
        "alejar",
        &[
            "aleja",
            "alejalo",
            "alejate",
            "aleja un poco",
            "menos zoom",
            "quita el zoom",
            "hazlo mas pequeno",
            "zoom out",
        ],
    ),
    (
        "atras",
        &[
            "atras",
            "vuelve",
            "vuelve atras",
            "regresa",
            "ve atras",
            "go back",
            "back",
        ],
    ),
    (
        "modo_oscuro",
        &[
            "modo oscuro",
            "pon el modo oscuro",
            "ponlo oscuro",
            "ponlo en oscuro",
            "modo noche",
            "pon el modo noche",
            "dark mode",
        ],
    ),
    (
        "modo_claro",
        &[
            "modo claro",
            "pon el modo claro",
            "ponlo claro",
            "ponlo en claro",
            "modo dia",
            "pon el modo dia",
            "quita el modo oscuro",
            "quita el modo noche",
            "light mode",
        ],
    ),
];

/// **Lo que se contesta sin preguntar a nadie**, si es todo lo que dijo.
pub fn cortesia(pedido: &str) -> Option<&'static str> {
    let t = en_palabras(pedido);
    Some(match t.trim() {
        "hola" | "hola hola" | "buenas" | "hey" | "hola que tal" | "hola como estas"
        | "que tal" | "como estas" => "¡Hola! ¿Qué necesitas?",
        "buenos dias" | "hola buenos dias" => "¡Buenos días! ¿Qué necesitas?",
        "buenas tardes" | "hola buenas tardes" => "¡Buenas tardes! ¿Qué necesitas?",
        "buenas noches" | "hola buenas noches" => "¡Buenas noches! ¿Qué necesitas?",
        "gracias" | "muchas gracias" | "ok gracias" | "vale gracias" | "listo gracias" => {
            "De nada."
        }
        "me oyes" | "me escuchas" | "estas ahi" | "hola me oyes" | "hola me escuchas"
        | "sigues ahi" => "Sí, te oigo. Dime.",
        "hello" | "hi" | "hi there" | "hello there" | "how are you" => "Hi! What do you need?",
        "good morning" => "Good morning! What do you need?",
        "thanks" | "thank you" | "thank you very much" => "You're welcome.",
        "can you hear me" | "are you there" => "Yes, I can hear you.",
        _ => return None,
    })
}

/// «Siguiente página», «acerca un poco, por favor»: que hacer, si eso es todo
/// lo que dijo.
pub fn manejo_dicho(pedido: &str) -> Option<&'static str> {
    let t = en_palabras(pedido);
    let mut t = t.trim();
    loop {
        let antes = t;
        for c in [
            "por favor",
            "porfa",
            "please",
            "oye",
            "vale",
            "ahora",
            "a ver",
            "y",
            "ok",
        ] {
            t = t
                .strip_prefix(c)
                .filter(|r| r.starts_with(' '))
                .unwrap_or(t)
                .trim();
            t = t
                .strip_suffix(c)
                .filter(|r| r.ends_with(' '))
                .unwrap_or(t)
                .trim();
        }
        if t == antes {
            break;
        }
    }
    MANEJOS
        .iter()
        .find(|(_, dichos)| dichos.contains(&t))
        .map(|(n, _)| *n)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn moverse_solo_si_es_todo_lo_que_dijo() {
        assert_eq!(
            manejo_dicho("Siguiente página, por favor."),
            Some("pagina_siguiente")
        );
        assert_eq!(manejo_dicho("oye, acerca un poco"), Some("acercar"));
        assert_eq!(manejo_dicho("Modo oscuro"), Some("modo_oscuro"));
        assert_eq!(manejo_dicho("vuelve"), Some("atras"));
        // Casos negativos: dicen algo mas.
        assert_eq!(manejo_dicho("¿qué dice la siguiente página?"), None);
        assert_eq!(manejo_dicho("baja el volumen"), None);
    }

    #[test]
    fn saludar_no_hace_pensar() {
        assert_eq!(cortesia("¡Hola!"), Some("¡Hola! ¿Qué necesitas?"));
        assert_eq!(cortesia("Gracias."), Some("De nada."));
        assert_eq!(cortesia("hola, abre las tareas"), None);
    }

    #[test]
    fn el_nombre_que_le_pone() {
        assert_eq!(
            nombre_que_le_pone("Quiero que te llames lola.").as_deref(),
            Some("Lola")
        );
        assert_eq!(
            nombre_que_le_pone("te llamas Ana María").as_deref(),
            Some("Ana María")
        );
        assert_eq!(nombre_que_le_pone("¿Cómo te llamas?"), None);
        assert_eq!(nombre_que_le_pone("te llamas como mi primo el mayor"), None);
    }

    #[test]
    fn por_que_pregunta() {
        assert!(
            pregunta_por_el_documento("resúmelo")
                && pregunta_por_el_documento("¿qué dice esta página?")
        );
        assert!(!pregunta_por_el_documento("abre las tareas"));
        assert!(pregunta_por_una_figura("indícame cuál es la de Pitágoras"));
        assert!(!pregunta_por_una_figura("resúmelo"));
        assert!(pide_pensar("piénsalo bien") && !pide_pensar("¿qué piensas?"));
    }

    #[test]
    fn el_documento_cabe_y_dice_sus_paginas() {
        let t = resumible(&["uno".into(), String::new(), "tres".into()]);
        assert_eq!(t, "[página 1]\nuno\n[página 3]\ntres");
        let largo = vec!["x".repeat(3_000); 200];
        let t = resumible(&largo);
        assert!(t.chars().count() <= LETRAS_DEL_DOCUMENTO + 200 * 16 && t.contains("[página 200]"));
        assert_eq!(marca_de("a"), marca_de("a"));
        assert_ne!(marca_de("a"), marca_de("b"));
    }
}
