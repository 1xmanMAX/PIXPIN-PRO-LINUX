//! **El estilo «Aurora» en las paginas** (Android 0.220): lo que se les pone
//! encima a las paginas de WebView2 que siguen el dia y la noche de PinDesk
//! para que, con Aurora puesto, salgan con sus colores.
//!
//! - **Las paginas con su dia y su noche** (un cronograma o un presupuesto de
//!   obra, `pindesk_cronogramas::pagina::MARCA`) en el visor de HTML: un
//!   guion que, si la pagina lleva la marca, le anade la hoja de Aurora
//!   (`pagina::hoja_aurora`). Solo en pantalla: imprimir, pasar a PDF y
//!   compartir siguen con el juego de siempre.
//! - **El lector de notas** (`recursos/lector-md.html`): sus variables de
//!   `nota.css`, puestas detras de las suyas en el `<head>`, de dia y de
//!   noche (`pindesk_ui::aurora::variables_nota`). Sin recompilar
//!   la pagina: se le anade una hoja al servirla.
//!
//! Con el estilo de siempre no se toca nada: las paginas salen tal cual.

use std::borrow::Cow;
use std::sync::OnceLock;

use pindesk_ui::aurora::hoja_nota;

/// **La pagina del lector de notas** que se sirve: la de siempre o, con
/// Aurora, la misma con [`hoja_nota`] al final del `<head>`. Hecha una vez.
pub fn pagina_de_notas(de_siempre: &'static [u8]) -> &'static [u8] {
    static CON_AURORA: OnceLock<Vec<u8>> = OnceLock::new();
    if !pindesk_ui::aurora::activo() {
        return de_siempre;
    }
    CON_AURORA.get_or_init(|| con_hoja(de_siempre, &hoja_nota()))
}

/// `html` con `<style id="pixpin-aurora">hoja</style>` antes de `</head>`.
fn con_hoja(html: &[u8], hoja: &str) -> Vec<u8> {
    let texto = String::from_utf8_lossy(html);
    let estilo = format!("<style id=\"pixpin-aurora\">{hoja}</style></head>");
    texto.replacen("</head>", &estilo, 1).into_bytes()
}

/// **El guion de las paginas del visor de HTML**: `base` y, con Aurora, lo
/// que le pone la hoja de Aurora a la que lleve su dia y su noche.
pub fn guion_de_pagina(base: &'static str) -> Cow<'static, str> {
    if !pindesk_ui::aurora::activo() {
        return Cow::Borrowed(base);
    }
    Cow::Owned(format!("{base}\n{}", guion_aurora()))
}

/// El guion que pone la hoja (al cargar el documento, una vez).
pub fn guion_aurora() -> String {
    let hoja = serde_json::to_string(&pindesk_cronogramas::pagina::hoja_aurora())
        .unwrap_or_else(|_| "\"\"".into());
    format!(
        "(function(){{var h={hoja};function poner(){{if(!document.querySelector('meta[name=\"pixpin-tema\"]')||document.getElementById('pixpin-aurora'))return;var s=document.createElement('style');s.id='pixpin-aurora';s.textContent=h;(document.head||document.documentElement).appendChild(s);}}if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',poner);else poner();}})();"
    )
}

/// El fondo mientras carga una pagina de noche: el papel de Aurora si esta
/// puesto, o `de_siempre`.
pub fn fondo_de_noche(de_siempre: (u8, u8, u8)) -> (u8, u8, u8) {
    if pindesk_ui::aurora::activo() {
        let c = pindesk_ui::aurora::juego(true).esquema.surface;
        ((c >> 16) as u8, (c >> 8) as u8, c as u8)
    } else {
        de_siempre
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_ui::aurora::{VARIABLES_NOTA, variables_nota};

    #[test]
    fn la_hoja_de_la_nota_lleva_todas_las_variables_de_dia_y_de_noche() {
        for noche in [false, true] {
            let v = variables_nota(noche);
            assert_eq!(v.iter().map(|x| x.0).collect::<Vec<_>>(), VARIABLES_NOTA);
        }
        // Y son las de `nota.css`: cada una esta en la pagina compilada.
        let pagina = include_str!("../recursos/lector-md.html");
        for k in VARIABLES_NOTA {
            assert!(
                pagina.contains(&format!("--{k}:")),
                "--{k} no esta en la pagina"
            );
        }
        let h = hoja_nota();
        assert!(h.starts_with(":root:root{--papel:#141d21"));
        assert!(h.contains("prefers-color-scheme: light){:root:root{--papel:#eff6fa"));
    }

    #[test]
    fn la_hoja_va_en_el_head_y_sin_aurora_la_pagina_sale_tal_cual() {
        let html = b"<html><head><style>a{}</style></head><body></body></html>";
        let con = String::from_utf8(con_hoja(html, "b{}")).unwrap();
        assert_eq!(
            con,
            "<html><head><style>a{}</style><style id=\"pixpin-aurora\">b{}</style></head><body></body></html>"
        );
        pindesk_ui::aurora::fijar(false);
        assert!(std::ptr::eq(pagina_de_notas(html), html.as_slice()));
        assert_eq!(guion_de_pagina("x"), "x");
        assert_eq!(fondo_de_noche((1, 2, 3)), (1, 2, 3));
        pindesk_ui::aurora::fijar(true);
        let g = guion_de_pagina("x");
        assert!(g.starts_with("x\n(function(){") && g.contains("pixpin-tema"));
        assert!(g.contains("--papel:#eff6fa"));
        assert_eq!(fondo_de_noche((1, 2, 3)), (0x14, 0x1d, 0x21));
        pindesk_ui::aurora::fijar(false);
    }
}
