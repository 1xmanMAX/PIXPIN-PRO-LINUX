//! **Lo anotado con las herramientas de la propia pagina se guarda solo**
//! (27-dic-2026, Android `ui/PaginaDelChat.kt` y el iPhone). Un lienzo
//! compartido como pagina trae su lapiz: lo que se dibuja en el va a su mismo
//! archivo del chat, al rato de cada cambio y al cerrar, sin pulsar nada. Y
//! si el archivo cambia por fuera (lo anoto otro aparato), se vuelve a leer.
//!
//! Aqui, los guiones y el reconocer una pagina entera; quien los corre y
//! escribe el fichero es el visor de HTML de la app.

/// Lo que va delante de la pagina en el mensaje: `1`, se pulso su
/// «Guardar»; `0`, salio sola.
pub const PREFIJO: &str = "pindesk-guardar:";

/// Las paginas que comparte PinDesk saben volver a escribirse con lo anotado
/// (`paginaAnotada`). Aqui su «Guardar» no descarga una copia: actualiza este
/// archivo. Y sin pulsarlo tambien, al rato de cada cambio.
///
/// Va en cada documento que se abre, antes que sus guiones: espera a que la
/// pagina este puesta.
pub const GUION_DE_GUARDAR: &str = r#"(function(){if(window.top!==window)return;function poner(){
if(typeof window.paginaAnotada!=='function'||window.__pindeskGuardar)return;
var base=window.paginaAnotada(),t=0,av=0;
function mandar(h,pedido){window.chrome.webview.postMessage('pindesk-guardar:'+(pedido?'1':'0')+h);}
function sacar(){clearTimeout(t);var h=window.paginaAnotada();if(h===base)return null;base=h;return h;}
function mirar(pedido){var h=sacar();if(h||pedido)mandar(h||'',!!pedido);}
window.__pindeskGuardar={mirar:mirar,sacar:sacar,otraVez:function(){base='';},ver:function(){return window.paginaAnotada()!==base;},decir:decir};
function decir(t){var a=document.getElementById('aviso');if(!a)return;a.textContent=t;a.hidden=false;clearTimeout(av);av=setTimeout(function(){a.hidden=true},1900);}
function luego(){clearTimeout(t);t=setTimeout(function(){mirar(false)},1200);}
['pointerup','keyup','input','click'].forEach(function(e){addEventListener(e,luego,true)});
document.addEventListener('visibilitychange',function(){if(document.hidden)mirar(false)});
addEventListener('click',function(e){if(e.target.closest&&e.target.closest('#guardar')){e.preventDefault();e.stopImmediatePropagation();mirar(true);}},true);
addEventListener('keydown',function(e){if((e.metaKey||e.ctrlKey)&&(e.key||'').toLowerCase()==='s'){e.preventDefault();e.stopImmediatePropagation();mirar(true);}},true);
}if(document.readyState==='complete')poner();else addEventListener('load',poner);})();"#;

/// Lo que quede sin guardar, al cerrar: la pagina entera, o `null`.
pub const GUION_SACAR: &str =
    "(function(){return window.__pindeskGuardar?__pindeskGuardar.sacar():null;})()";

/// Si hay algo sin guardar: `true`, `false` o `null` (no sabe guardarse).
pub const GUION_HAY_CAMBIOS: &str =
    "(function(){return window.__pindeskGuardar?__pindeskGuardar.ver():null;})()";

/// Que mande ya lo que tenga.
pub const GUION_MANDAR: &str = "window.__pindeskGuardar&&__pindeskGuardar.mirar(false)";

/// No se pudo escribir: que lo vuelva a mandar al siguiente cambio.
pub const GUION_OTRA_VEZ: &str = "window.__pindeskGuardar&&__pindeskGuardar.otraVez()";

/// Quedo escrito: la pagina deja de decir que hay cambios.
pub const GUION_GUARDADO: &str = "window.__pixpinGuardado&&window.__pixpinGuardado()";

/// Que lo diga la propia pagina, en su aviso de abajo. `texto`, ya entre
/// comillas (JSON).
pub fn guion_de_avisar(texto: &str) -> String {
    [
        "window.__pindeskGuardar&&__pindeskGuardar.decir(",
        texto,
        ")",
    ]
    .concat()
}

/// Un mensaje de la pagina: si se pulso «Guardar» y como ha quedado (vacia:
/// no habia nada nuevo). `None`, no es de estos.
pub fn de_la_pagina(mensaje: &str) -> Option<(bool, &str)> {
    let resto = mensaje.strip_prefix(PREFIJO)?;
    match resto.as_bytes().first()? {
        b'1' => Some((true, &resto[1..])),
        b'0' => Some((false, &resto[1..])),
        _ => None,
    }
}

/// Si `html` es una pagina nuestra **entera**: media pagina encima de la
/// buena la perderia.
pub fn es_entera(html: &str) -> bool {
    let empieza = html.trim_start().as_bytes();
    let acaba = html.trim_end().as_bytes();
    let (cabeza, cola): (&[u8], &[u8]) = (b"<!DOCTYPE html>", b"</html>");
    empieza.len() >= cabeza.len()
        && empieza[..cabeza.len()].eq_ignore_ascii_case(cabeza)
        && acaba.len() >= cola.len()
        && acaba[acaba.len() - cola.len()..].eq_ignore_ascii_case(cola)
        && html.contains("id=\"lienzo\"")
}

/// Si el fichero `antes` (su fecha al leerlo) cambio por fuera y que se
/// hace: volver a leerlo si aqui no hay nada a medias; si lo hay, gana lo de
/// aqui, que se esta dibujando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlCambiar {
    Leer,
    MandarLoDeAqui,
    Nada,
}

/// Lo que contesto [`GUION_HAY_CAMBIOS`] (en JSON).
pub fn al_cambiar(contesta: &str) -> AlCambiar {
    match contesta.trim() {
        "true" => AlCambiar::MandarLoDeAqui,
        "false" => AlCambiar::Leer,
        _ => AlCambiar::Nada,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_se_escribe_una_pagina_entera_y_nuestra() {
        let buena = "<!doctype HTML><html><body><div id=\"lienzo\"></div></body></html>\n";
        assert!(es_entera(buena));
        assert!(!es_entera(&buena[..buena.len() - 9]), "a medias");
        assert!(!es_entera("<!DOCTYPE html><html></html>"), "de otro");
        assert!(!es_entera(""));
        assert!(!es_entera("ñ"));
    }

    #[test]
    fn el_mensaje_dice_si_se_pidio_y_la_pagina() {
        assert_eq!(de_la_pagina("pindesk-guardar:1"), Some((true, "")));
        assert_eq!(de_la_pagina("pindesk-guardar:0<a>"), Some((false, "<a>")));
        assert_eq!(de_la_pagina("pindesk-guardar:"), None);
        assert_eq!(de_la_pagina("{\"tipo\":\"riel\"}"), None);
        assert!(GUION_DE_GUARDAR.contains(PREFIJO));
    }

    #[test]
    fn lo_que_llega_de_otro_aparato_no_pisa_lo_que_se_dibuja() {
        assert_eq!(al_cambiar("false"), AlCambiar::Leer);
        assert_eq!(al_cambiar("true"), AlCambiar::MandarLoDeAqui);
        assert_eq!(al_cambiar("null"), AlCambiar::Nada);
    }
}
