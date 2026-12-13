//! **Un PDF pasado a texto**: sus parrafos, para el modo «Solo texto» del
//! lector de PDF (`lector_pdf::solo_texto`, 12-dic-2026).
//!
//! El texto lo saca `pindesk_pdf::texto::trozos_de_bytes` y lo junta en
//! lineas y parrafos `pindesk_docs::pdf_a_texto` (lo mismo que el movil,
//! `VisorHtmlActivity.abrirPdfComoTexto`).
//!
//! Antes la pagina se escribia en `cache/pdf-como-texto/<huella>/` y se
//! abria en el lector de Word; las que ya hay siguen abriendose (el lector
//! de Word y lo anotado del adjunto saben de que PDF salen por su `origen`).

use std::path::{Path, PathBuf};

use pindesk_docs::pdf_a_texto::{self, Parrafo, Trozo};
use pindesk_pdf::texto::{SinTexto, TrozoDeTexto};

/// Por que un PDF no se puede leer como texto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NoSale {
    NoSeLee,
    Cifrado,
    /// No tiene texto: un escaneo.
    Escaneo,
}

impl NoSale {
    /// La clave del aviso que se le ensena al usuario.
    pub(crate) fn clave(self) -> &'static str {
        match self {
            NoSale::NoSeLee => "lector-texto-no-se-lee",
            NoSale::Cifrado => "lector-texto-cifrado",
            NoSale::Escaneo => "lector-texto-escaneo",
        }
    }
}

const CARPETA: &str = "pdf-como-texto";
const ORIGEN: &str = "origen";

fn a_trozo(t: TrozoDeTexto) -> Trozo {
    Trozo {
        x: t.x as f64,
        y: t.y as f64,
        fin: t.fin as f64,
        alto: t.alto as f64,
        texto: t.texto,
        negrita: t.negrita,
        cursiva: t.cursiva,
    }
}

/// **Los parrafos de un PDF**, sin tocar el disco (`nivel` 1-3, titulos).
/// Un escaneo (sin texto), un cifrado o lo que no es un PDF lo dicen.
pub(crate) fn parrafos(bytes: &[u8]) -> Result<Vec<Parrafo>, NoSale> {
    let por_hoja: Vec<Vec<Trozo>> = pindesk_pdf::texto::trozos_de_bytes(bytes)
        .map_err(|e| match e {
            SinTexto::NoEsPdf => NoSale::NoSeLee,
            SinTexto::Cifrado => NoSale::Cifrado,
        })?
        .into_iter()
        .map(|h| h.into_iter().map(a_trozo).collect())
        .collect();
    let parrafos = pdf_a_texto::parrafos_de_hojas(&por_hoja);
    if parrafos.is_empty() {
        return Err(NoSale::Escaneo);
    }
    Ok(parrafos)
}

/// Si `ruta` es la pagina de un PDF leido como texto, el PDF del que sale
/// (para «Ver el PDF original, en hojas»).
pub(crate) fn pdf_de_origen(raiz: &Path, ruta: &Path) -> Option<PathBuf> {
    let carpeta = ruta.parent()?;
    if carpeta.parent()? != raiz.join("cache").join(CARPETA) {
        return None;
    }
    let origen = PathBuf::from(std::fs::read_to_string(carpeta.join(ORIGEN)).ok()?);
    origen.is_file().then_some(origen)
}

/// **El PDF del que sale una pagina leida como texto**, sin saber donde
/// vive la app: la pagina esta en `…/cache/pdf-como-texto/<huella>/` con su
/// `origen` al lado. Lo usa `anotado_del_adjunto` para que lo anotado viaje
/// como `anot-<uid>-texto`. `None` si no es una de esas paginas.
pub(crate) fn origen_de_la_pagina(ruta: &Path) -> Option<PathBuf> {
    let carpeta = ruta.parent()?;
    let cache = carpeta.parent()?;
    if cache.file_name()? != CARPETA || cache.parent()?.file_name()? != "cache" {
        return None;
    }
    let origen = PathBuf::from(std::fs::read_to_string(carpeta.join(ORIGEN)).ok()?.trim());
    origen
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        .then_some(origen)
}

/// Si un bloque es la marca «Hoja N» de un PDF leido como texto (en los dos
/// idiomas de la app): no se lee en voz alta.
pub(crate) fn es_marca(texto: &str) -> bool {
    pdf_a_texto::es_marca_de_hoja(texto, "Hoja") || pdf_a_texto::es_marca_de_hoja(texto, "Page")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un PDF de verdad con su indice, escrito como en `PdfAHtmlTest.kt`.
    fn pdf_de(hojas: &[String], fuentes: &str) -> Vec<u8> {
        let n = hojas.len();
        let mut objetos = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
            format!(
                "<< /Type /Pages /Kids [{}] /Count {n} >>",
                (0..n)
                    .map(|i| format!("{} 0 R", 3 + 2 * i))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        ];
        let fuente = 3 + 2 * n;
        for h in hojas {
            objetos.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents {} 0 R /Resources << /Font << /F1 {fuente} 0 R /F2 {} 0 R >> >> >>",
                objetos.len() + 2,
                fuente + 1
            ));
            objetos.push(format!("<< /Length {} >>\nstream\n{h}\nendstream", h.len()));
        }
        objetos.push(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .into(),
        );
        objetos.push(fuentes.to_string());
        let mut s: Vec<u8> = b"%PDF-1.4\n".to_vec();
        let mut sitios = Vec::new();
        for (i, o) in objetos.iter().enumerate() {
            sitios.push(s.len());
            s.extend(format!("{} 0 obj\n", i + 1).bytes());
            // WinAnsi: las letras acentuadas en un byte, como el ISO_8859_1 del movil.
            s.extend(o.chars().map(|c| c as u32 as u8));
            s.extend(b"\nendobj\n");
        }
        let xref = s.len();
        s.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objetos.len() + 1).bytes());
        for d in sitios {
            s.extend(format!("{d:010} 00000 n \n").bytes());
        }
        s.extend(
            format!(
                "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
                objetos.len() + 1
            )
            .bytes(),
        );
        s
    }

    fn esc(s: &str) -> String {
        s.replace('\\', "\\\\")
            .replace('(', "\\(")
            .replace(')', "\\)")
    }

    fn texto_en(f: &str, tam: u32, x: u32, y: u32, t: &str) -> String {
        format!("BT /{f} {tam} Tf {x} {y} Td ({}) Tj ET\n", esc(t))
    }

    /// Las dos hojas de `PdfAHtmlTest.pdf()`.
    fn apuntes() -> Vec<u8> {
        let hoja1 = texto_en("F1", 22, 72, 760, "Capítulo uno")
            + &texto_en(
                "F1",
                11,
                72,
                720,
                "La ingeniería de los materiales estudia cómo se",
            )
            + &texto_en(
                "F1",
                11,
                72,
                706,
                "comportan las cosas cuando se cargan y por qué se rompen.",
            )
            + &texto_en(
                "F1",
                11,
                72,
                670,
                "Es la base de todo lo que se construye, y en esta hoja lo vemos.",
            )
            + &texto_en("F1", 9, 297, 40, "1");
        let hoja2 = texto_en(
            "F1",
            11,
            72,
            760,
            "Segunda hoja con más texto para que se lea bien el idioma de la página y de los que la leen.",
        ) + &texto_en("F1", 9, 297, 40, "2");
        pdf_de(
            &[hoja1, hoja2],
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>",
        )
    }

    /// Los parrafos de todo el PDF, uno por renglon, para buscar en ellos.
    fn todo(p: &[Parrafo]) -> String {
        p.iter()
            .map(|p| p.texto.as_str())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn un_pdf_de_verdad_sale_en_titulos_y_parrafos_con_su_hoja() {
        let p = parrafos(&apuntes()).unwrap();
        assert_eq!(p[0].texto, "Capítulo uno");
        assert!(matches!(p[0].nivel, 1 | 2), "{p:?}");
        let t = todo(&p);
        assert!(
            t.contains("La ingeniería de los materiales estudia cómo se comportan las cosas cuando se cargan"),
            "{t}"
        );
        assert!(
            p.iter()
                .any(|x| x.pagina == 1 && x.texto.starts_with("Segunda hoja con más texto")),
            "{p:?}"
        );
        // El numero de pagina no es texto.
        assert!(!p.iter().any(|x| x.texto == "1" || x.texto == "2"), "{p:?}");
    }

    /// Una hoja de articulo a dos columnas, con titulo de ancho entero, un
    /// subtitulo en negrita y el numero de pagina: lo que sale de LaTeX o de
    /// una revista.
    fn articulo() -> Vec<u8> {
        let mut h = texto_en(
            "F1",
            18,
            100,
            780,
            "Un estudio a dos columnas sobre el hormigón",
        );
        let izq = [
            "El hormigón armado se usa en casi todas las obras",
            "porque resiste bien a compresión y el acero le da",
            "la resistencia a tracción que le falta. Esta es la",
            "primera columna y se tiene que leer entera antes.",
        ];
        let der = [
            "La segunda columna empieza aquí arriba, a la misma",
            "altura que la primera, y solo se lee después de",
            "acabar la de la izquierda, como en cualquier revista",
            "que se imprime a dos columnas con su pasillo.",
        ];
        h += &format!("BT /F2 11 Tf 56 746 Td ({}) Tj ET\n", esc("Introducción"));
        for (k, (a, b)) in izq.iter().zip(der).enumerate() {
            let y = 720 - 14 * k as u32;
            h += &texto_en("F1", 10, 56, y, a);
            h += &texto_en("F1", 10, 330, y, b);
        }
        pdf_de(
            &[h],
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>",
        )
    }

    #[test]
    fn un_pdf_a_dos_columnas_se_lee_columna_a_columna() {
        let p = parrafos(&articulo()).unwrap();
        let todo = todo(&p);
        let primera = todo.find("primera columna").expect(&todo);
        let segunda = todo.find("La segunda columna").expect(&todo);
        assert!(primera < segunda, "la izquierda entera antes: {todo}");
        assert!(
            todo.contains("El hormigón armado se usa en casi todas las obras porque resiste"),
            "{todo}"
        );
        assert!(
            !todo.contains("obras La segunda"),
            "no se intercalan: {todo}"
        );
        // El subtitulo en negrita y corto es un titulo de nivel 3.
        assert!(
            p.iter().any(|x| x.nivel == 3 && x.texto == "Introducción"),
            "{todo}"
        );
    }

    #[test]
    fn un_escaneo_un_cifrado_y_lo_que_no_es_pdf_dicen_que_no() {
        let foto = pdf_de(
            &["0 0 1 rg 10 10 500 700 re f".into()],
            "<< /Type /Font /Subtype /Type1 /BaseFont /X >>",
        );
        assert_eq!(parrafos(&foto), Err(NoSale::Escaneo));
        assert_eq!(parrafos(b"esto no es un pdf"), Err(NoSale::NoSeLee));
        assert_eq!(NoSale::Cifrado.clave(), "lector-texto-cifrado");
    }

    /// **El PDF de dos columnas real**: uno hecho con LaTeX
    /// (`\documentclass[twocolumn]{article}`), en la ruta de
    /// `PINDESK_PDF_DOS_COLUMNAS`. Escribe lo sacado al lado para mirarlo.
    #[test]
    #[ignore]
    fn un_pdf_real_a_dos_columnas() {
        let ruta = std::env::var("PINDESK_PDF_DOS_COLUMNAS").expect("PINDESK_PDF_DOS_COLUMNAS");
        let bytes = std::fs::read(&ruta).unwrap();
        let p = parrafos(&bytes).unwrap();
        let todo = todo(&p);
        std::fs::write(format!("{ruta}.txt"), &todo).unwrap();
        let a = todo.find("FINIZQUIERDA").expect("fin de la izquierda");
        let b = todo.find("INICIODERECHA").expect("inicio de la derecha");
        assert!(a < b, "la columna izquierda entera antes que la derecha");
    }
}
