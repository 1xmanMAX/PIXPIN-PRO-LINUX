//! **Un SVG como pagina que solo ensena** (Android 0.289: el movil lo abre en
//! su visor de paginas).
//!
//! Un SVG puede llevar guiones y pedir cosas a la red. Abierto tal cual en el
//! visor de paginas los correria, asi que no se abre el: se abre una pagina
//! propia con el dibujo dentro de un `<img>`. En un `<img>` el navegador pinta
//! el SVG en su «modo estatico seguro»: sin guiones, sin enlaces y sin cargar
//! nada de fuera (solo lo que lleve incrustado). Y la pagina lo repite con su
//! `Content-Security-Policy`: nada de red, solo imagenes `data:`.
//!
//! Aqui no se interpreta el dibujo: solo se lee su etiqueta raiz, para saber
//! de que tamano es y para ponerle los espacios de nombres que le falten (sin
//! `xmlns` un `<img>` no lo pinta, y muchos SVG copiados de una web no lo
//! traen).

use std::path::Path;

use base64::Engine;

use crate::ErrorDocs;

/// Lo mas grande que se abre. Un SVG de mas es un volcado de datos, y el
/// navegador se quedaria quieto intentandolo.
pub const MAX_BYTES: u64 = 48 * 1024 * 1024;

/// El lado mayor con que nace el dibujo, en px: cabe en un pin y deja que el
/// zoom de la pagina (Ctrl+rueda) lo agrande.
const LADO_MAXIMO: f64 = 1100.0;
/// Y el menor: un icono de 24 px se ve grande de entrada, que es un vector.
const LADO_MINIMO: f64 = 320.0;

/// Si es un SVG por su nombre.
pub fn se_abre(nombre: &str) -> bool {
    crate::extension(nombre) == "svg"
}

/// **La pagina que ensena el SVG de `ruta`**. `no_se_ve` es lo que se lee si
/// el dibujo esta roto y el navegador no puede con el.
pub fn pagina_de(ruta: &Path, no_se_ve: &str) -> Result<String, ErrorDocs> {
    let grande = || ErrorDocs::NoSeLee("el SVG es demasiado grande".into());
    if std::fs::metadata(ruta)?.len() > MAX_BYTES {
        return Err(grande());
    }
    // El fichero puede crecer entre medir y leer: se corta igual.
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(
        &mut std::io::Read::take(std::fs::File::open(ruta)?, MAX_BYTES + 1),
        &mut bytes,
    )?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(grande());
    }
    let titulo = crate::sin_extension(&crate::nombre(ruta));
    pagina(&crate::texto_de(&bytes), &titulo, no_se_ve)
}

/// [`pagina_de`] con el texto del SVG en la mano.
pub fn pagina(svg: &str, titulo: &str, no_se_ve: &str) -> Result<String, ErrorDocs> {
    let raiz = raiz(svg).ok_or_else(|| ErrorDocs::NoSeLee("no es un SVG".into()))?;
    let (ancho, alto) = a_la_vista(medidas(&raiz.atributos));
    let limpio = preparado(svg, &raiz);
    let datos = base64::engine::general_purpose::STANDARD.encode(limpio);
    Ok(format!(
        "<!doctype html>\n<html><head><meta charset=\"utf-8\">\
<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; img-src data:; style-src 'unsafe-inline'\">\
<meta name=\"color-scheme\" content=\"light dark\"><title>{}</title><style>\
html,body{{margin:0;min-height:100%}}\
body{{display:grid;place-items:center;min-height:100vh;background:#f3f3f5}}\
img{{display:block;margin:24px;background:#fff;font:15px sans-serif;color:#444}}\
@media (prefers-color-scheme:dark){{body{{background:#1e1e20}}}}\
@media print{{body{{background:#fff}}img{{margin:0;max-width:100%;height:auto}}}}\
</style></head><body><img alt=\"{}\" style=\"width:{ancho}px;height:{alto}px\" src=\"data:image/svg+xml;base64,{datos}\"></body></html>\n",
        escapado(titulo),
        escapado(no_se_ve),
    ))
}

/// La etiqueta raiz: donde acaba su nombre en el texto y sus atributos.
struct Raiz<'a> {
    /// El byte justo despues de `<svg` (o `<svg:svg`).
    tras_el_nombre: usize,
    /// El prefijo del espacio de nombres (`svg` en `<svg:svg>`).
    prefijo: &'a str,
    atributos: Vec<(&'a str, &'a str)>,
}

/// Busca la raiz saltando lo que puede ir delante: la declaracion, los
/// comentarios y el DOCTYPE (con su parte interna entre corchetes, que es
/// donde Illustrator declara sus entidades). `None` si lo primero que hay no
/// es un `<svg`.
fn raiz(s: &str) -> Option<Raiz<'_>> {
    let mut i = 0;
    loop {
        i += s[i..].find('<')?;
        let r = &s[i..];
        if r.starts_with("<?") {
            i += r.find("?>")? + 2;
        } else if let Some(c) = r.strip_prefix("<!--") {
            i += c.find("-->")? + 7;
        } else if r.starts_with("<!") {
            i += fin_del_doctype(r)?;
        } else {
            break;
        }
    }
    let nombre = &s[i + 1..];
    let largo = nombre.find(|c: char| c.is_whitespace() || c == '>' || c == '/')?;
    let nombre = &nombre[..largo];
    let (prefijo, local) = nombre.split_once(':').unwrap_or(("", nombre));
    if local != "svg" {
        return None;
    }
    let tras_el_nombre = i + 1 + largo;
    Some(Raiz {
        tras_el_nombre,
        prefijo,
        atributos: atributos(&s[tras_el_nombre..])?,
    })
}

/// Cuanto ocupa un `<!DOCTYPE …>`: hasta su `>`, sin contar los que van entre
/// comillas o dentro de los corchetes.
fn fin_del_doctype(r: &str) -> Option<usize> {
    let (mut comilla, mut dentro) = (None, false);
    for (i, b) in r.bytes().enumerate() {
        match (comilla, b) {
            (Some(c), _) if b == c => comilla = None,
            (Some(_), _) => {}
            (None, b'"' | b'\'') => comilla = Some(b),
            (None, b'[') => dentro = true,
            (None, b']') => dentro = false,
            (None, b'>') if !dentro => return Some(i + 1),
            _ => {}
        }
    }
    None
}

/// Los atributos hasta el `>` de la etiqueta. `None` si no se cierra.
fn atributos(mut r: &str) -> Option<Vec<(&str, &str)>> {
    let mut v = Vec::new();
    loop {
        r = r.trim_start_matches(|c: char| c.is_whitespace() || c == '/');
        if r.starts_with('>') {
            return Some(v);
        }
        let igual = r.find(['=', '>'])?;
        if r[igual..].starts_with('>') {
            return Some(v);
        }
        let nombre = r[..igual].trim();
        let valor = r[igual + 1..].trim_start();
        let comilla = valor.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let valor = &valor[1..];
        let fin = valor.find(comilla)?;
        v.push((nombre, &valor[..fin]));
        r = &valor[fin + 1..];
    }
}

fn atributo<'a>(v: &[(&str, &'a str)], nombre: &str) -> Option<&'a str> {
    v.iter().find(|(n, _)| *n == nombre).map(|(_, x)| *x)
}

/// El tamano del dibujo en px: `width` y `height` o, si faltan o van en
/// tanto por ciento, la proporcion de su `viewBox`.
fn medidas(v: &[(&str, &str)]) -> Option<(f64, f64)> {
    let lado = |n| atributo(v, n).and_then(pixeles);
    let caja = atributo(v, "viewBox").and_then(|c| {
        let n: Vec<f64> = c
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|t| !t.is_empty())
            .filter_map(|t| t.parse().ok())
            .collect();
        match n[..] {
            [_, _, w, h] if vale(w) && vale(h) => Some((w, h)),
            _ => None,
        }
    });
    match (lado("width"), lado("height"), caja) {
        (Some(w), Some(h), _) => Some((w, h)),
        (Some(w), None, Some((cw, ch))) => Some((w, w * ch / cw)),
        (None, Some(h), Some((cw, ch))) => Some((h * cw / ch, h)),
        (_, _, c) => c,
    }
}

fn vale(n: f64) -> bool {
    n.is_finite() && n > 0.0
}

/// Una longitud de CSS en px. `None` en `%`, `em` y lo que no se entienda.
fn pixeles(t: &str) -> Option<f64> {
    let t = t.trim();
    let corte = t
        .char_indices()
        // La `e` de `1e3` es del numero; la de `em`, de la unidad.
        .find(|&(i, c)| {
            !(c.is_ascii_digit()
                || matches!(c, '.' | '-' | '+')
                || (matches!(c, 'e' | 'E')
                    && t[i + 1..].starts_with(|c: char| c.is_ascii_digit() || c == '-')))
        })
        .map_or(t.len(), |(i, _)| i);
    let n: f64 = t[..corte].parse().ok()?;
    let k = match t[corte..].trim().to_ascii_lowercase().as_str() {
        "" | "px" => 1.0,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        _ => return None,
    };
    Some(n * k).filter(|p| vale(*p))
}

/// Con que tamano se ensena, sin deformarlo: ni un icono diminuto ni un
/// plano que no cabe. Sin medidas, un cuadrado.
fn a_la_vista(m: Option<(f64, f64)>) -> (u32, u32) {
    let (w, h) = m.unwrap_or((LADO_MAXIMO, LADO_MAXIMO));
    let mayor = w.max(h);
    let k = mayor.clamp(LADO_MINIMO, LADO_MAXIMO) / mayor;
    let lado = |x: f64| (x * k).round().max(1.0) as u32;
    (lado(w), lado(h))
}

/// El SVG tal como va dentro de la pagina: en UTF-8 y sin su declaracion (la
/// que dice `encoding="UTF-16"` ya no es verdad), con los espacios de nombres
/// que le falten.
fn preparado(s: &str, raiz: &Raiz<'_>) -> String {
    let inicio = s
        .find("<?xml")
        .filter(|i| s[..*i].trim().is_empty() && *i < raiz.tras_el_nombre)
        .and_then(|i| s[i..].find("?>").map(|f| i + f + 2))
        .unwrap_or(0);
    let mut faltan = String::new();
    if raiz.prefijo.is_empty() && atributo(&raiz.atributos, "xmlns").is_none() {
        faltan.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
    }
    if s.contains("xlink:") && atributo(&raiz.atributos, "xmlns:xlink").is_none() {
        faltan.push_str(" xmlns:xlink=\"http://www.w3.org/1999/xlink\"");
    }
    let (antes, despues) = s.split_at(raiz.tras_el_nombre);
    format!("{}{faltan}{despues}", &antes[inicio..])
}

fn escapado(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dentro(pagina: &str) -> String {
        let b = pagina.split("base64,").nth(1).unwrap();
        let b = b.split('"').next().unwrap();
        String::from_utf8(base64::engine::general_purpose::STANDARD.decode(b).unwrap()).unwrap()
    }

    #[test]
    fn un_svg_con_guiones_queda_dentro_de_una_imagen_y_sin_red() {
        let malo = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100" onload="alert(1)"><script>fetch('https://malo.example/')</script><image href="https://malo.example/x.png"/></svg>"#;
        let p = pagina(malo, "plano", "no se ve").unwrap();
        // Lo del fichero solo va codificado: ni una etiqueta suya suelta.
        assert!(!p.contains("<script") && !p.contains("malo.example") && !p.contains("onload"));
        assert!(p.contains("default-src 'none'; img-src data:"));
        assert!(
            p.contains("<img alt=\"no se ve\" style=\"width:320px;height:160px\""),
            "{p}"
        );
        assert_eq!(dentro(&p), malo);
    }

    #[test]
    fn el_nombre_no_se_cuela_como_etiqueta() {
        let p = pagina("<svg/>", "a\"><script>x</script>", "<b>").unwrap();
        assert!(!p.contains("<script>") && !p.contains("<b>"));
    }

    #[test]
    fn lo_que_va_delante_se_salta_y_lo_que_falta_se_pone() {
        let illustrator = "<?xml version=\"1.0\" encoding=\"utf-16\"?>\n<!-- <svg> de mentira -->\n<!DOCTYPE svg PUBLIC \"-//W3C//DTD SVG 1.1//EN\" \"x>y\" [\n<!ENTITY ns_svg \"http://www.w3.org/2000/svg\">\n]>\n<svg viewBox='0,0 50 100'><use xlink:href=\"#a\"/></svg>";
        let p = pagina(illustrator, "x", "").unwrap();
        let s = dentro(&p);
        assert!(!s.contains("<?xml") && s.contains("<!ENTITY"), "{s}");
        assert!(
            s.contains("<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox="),
            "{s}"
        );
        assert!(p.contains("width:160px;height:320px"), "{p}");
        // Caso negativo: con los suyos no se repiten (seria un XML roto).
        let bueno = "<svg:svg xmlns:svg=\"http://www.w3.org/2000/svg\"/>";
        assert_eq!(dentro(&pagina(bueno, "x", "").unwrap()), bueno);
    }

    #[test]
    fn las_medidas_salen_de_sus_unidades_o_del_viewbox() {
        let m = |s: &str| medidas(&raiz(s).unwrap().atributos);
        assert_eq!(m("<svg width='1in' height='72pt'/>"), Some((96.0, 96.0)));
        assert_eq!(m("<svg width='1e2px' height='5'/>"), Some((100.0, 5.0)));
        assert_eq!(
            m("<svg width='100%' height='100%' viewBox='0 0 30 10'>"),
            Some((30.0, 10.0))
        );
        assert_eq!(
            m("<svg width='60' viewBox='0 0 30 10'>"),
            Some((60.0, 20.0))
        );
        assert_eq!(m("<svg width='-4' height='nan' viewBox='0 0 0 1'>"), None);
        assert_eq!(pixeles("12em"), None);
        assert_eq!(a_la_vista(Some((1e9, 1.0))), (1100, 1));
        assert_eq!(a_la_vista(None), (1100, 1100));
    }

    #[test]
    fn lo_roto_y_lo_que_no_es_svg_se_dice_sin_reventar() {
        for malo in [
            "",
            "<",
            "<svg",
            "<svg a",
            "<svg a=\"",
            "<svg a=b>",
            "<!DOCTYPE svg [",
            "<!--",
            "<?xml",
            "<html><svg/></html>",
            "hola <ñ",
        ] {
            assert!(pagina(malo, "x", "").is_err(), "{malo}");
        }
        assert!(se_abre("Logo.SVG") && !se_abre("svg") && !se_abre("a.svg.png"));
    }

    #[test]
    fn se_lee_del_disco_en_utf16_y_uno_enorme_no_se_abre() {
        let dir = std::env::temp_dir().join(format!("pindesk-svg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("dibujo.svg");
        let mut b = vec![0xFF, 0xFE];
        b.extend(
            "<svg><text>año</text></svg>"
                .encode_utf16()
                .flat_map(u16::to_le_bytes),
        );
        std::fs::write(&f, b).unwrap();
        let p = pagina_de(&f, "").unwrap();
        assert!(p.contains("<title>dibujo</title>") && dentro(&p).contains("año"));
        let g = std::fs::File::create(&f).unwrap();
        g.set_len(MAX_BYTES + 1).unwrap();
        assert!(matches!(pagina_de(&f, ""), Err(ErrorDocs::NoSeLee(_))));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
