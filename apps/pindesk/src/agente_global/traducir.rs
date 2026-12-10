//! **«Tradúceme esta página»** (Android `d4e17f85`, `TraducirPagina`): lo
//! que se ve en la ventana de delante (el PDF, el documento, la web o lo que
//! sea, aunque sea escaneado: se lee con el OCR del PC), traducido con el
//! modelo rapido de la pildora en **una sola peticion**, y la traduccion es
//! la respuesta tal cual. Se pide al instante (la pildora no pregunta a su
//! modelo, `pindesk_frase::agente::es_traducir_pagina`) o la pide el modelo
//! (`traducir_pagina`).

use std::sync::atomic::{AtomicBool, Ordering};

use pindesk_ia::motor::{Mensaje, Peticion, Seguir};
use pindesk_store::{Catalogo, Ubicacion};

/// Lo mas que se traduce de una vez (una pagina larga cabe de sobra).
pub const MAX_LETRAS: usize = 9_000;
const MAX_TOKENS: u32 = 4_000;

/// **El texto de lo que se ve** en la ventana de delante y su titulo.
pub fn lo_que_se_ve() -> Result<(String, String), String> {
    let v = super::ver::fotografiar().map_err(|e| format!("no se pudo mirar la ventana: {e}"))?;
    let lineas = pindesk_ocr::reconocer(v.imagen.ancho, v.imagen.alto, &v.imagen.pixeles)
        .unwrap_or_default();
    let texto: Vec<&str> = lineas
        .iter()
        .map(|l| l.texto.trim())
        .filter(|l| !l.is_empty())
        .collect();
    if texto.is_empty() {
        return Err("en esta pantalla no hay texto que traducir".into());
    }
    Ok((v.titulo, texto.join("\n")))
}

fn instrucciones(idioma: &str) -> String {
    format!(
        "Eres un traductor. Traduce al {idioma} el texto de la página que te paso, entero y fiel, con sus párrafos, listas y títulos \
         (Markdown sencillo: **negrita**, listas con «- », títulos con «## »). Solo la traducción: sin comentarios ni notas. \
         Deja tal cual los nombres propios, las cifras, las fórmulas y el código. El texto sale del OCR de la pantalla: \
         junta los renglones partidos y quita lo que sea de la interfaz (menús, botones). \
         Si el texto ya está en {idioma}, dilo en una frase corta."
    )
}

/// **Traduce** lo que se ve al `idioma` con el modelo rapido de la pildora.
pub fn traducir(
    ubicacion: &Ubicacion,
    idioma_app: pindesk_store::Idioma,
    idioma: &str,
    parar: &AtomicBool,
    avisar: &dyn Fn(&str),
) -> Result<String, String> {
    let textos = Catalogo::nuevo(idioma_app);
    let (_, texto) = lo_que_se_ve()?;
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("idioma", idioma.to_string());
    avisar(&textos.t_args("agente-traduciendo", &a));
    // El rapido: un pedido que no es importante.
    let motor = super::motor::del_agente(ubicacion, "traduce")?.motor;
    let recortado: String = texto.chars().take(MAX_LETRAS).collect();
    let mut p = Peticion::nueva(vec![
        Mensaje::sistema(instrucciones(idioma)),
        Mensaje::usuario(recortado),
    ]);
    p.max_tokens = MAX_TOKENS;
    p.temperatura = 0.2;
    let r = motor
        .completar(&p, &mut |_| {
            if parar.load(Ordering::SeqCst) {
                Seguir::Parar
            } else {
                Seguir::Si
            }
        })
        .map_err(|e| e.to_string())?;
    let t = r.texto.trim().to_string();
    if t.is_empty() {
        return Err("no salió ninguna traducción".into());
    }
    if texto.chars().count() > MAX_LETRAS {
        return Ok(format!(
            "{t}\n\n({})",
            textos.t("agente-traduccion-cortada")
        ));
    }
    Ok(t)
}
