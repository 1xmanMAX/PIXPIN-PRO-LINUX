//! Los números reales al escribir (8-dic-2026, de Universal Editor; ver PORTAR-AL-PC.md).
//!
//! `write_real` los escribía con 5 decimales: una `/Matrix` o un `cm` de 0.001845 (un formulario escalado,
//! habitual en planos y escaneos) quedaba en .00184 y la página se pintaba distinta también en el perfil sin
//! pérdida, porque la minificación del contenido lo daba por igual (tolerancia de 1e-4). Ahora se escribe el
//! decimal más corto que vuelve al mismo `f32`.

#![allow(clippy::approx_constant)] // Solo en Windows: 3.1415927 es un dato de la prueba.

use lopdf::content::Content;
use lopdf::{dictionary, Object, Stream};
use pdfsqueeze_core::testgen::Synth;
use pdfsqueeze_core::writer::write_object;
use pdfsqueeze_core::{compress, Options, Profile};

fn escrito(v: f32) -> String {
    let mut out = Vec::new();
    write_object(&mut out, &Object::Real(v));
    String::from_utf8(out).unwrap()
}

#[test]
fn los_numeros_reales_no_pierden_precision_al_escribirse() {
    for (v, txt) in [
        (0.001845f32, ".001845"),
        (-0.001845, "-.001845"),
        (-0.5, "-.5"),
        (12.25, "12.25"),
        (3.0, "3"),
        (0.1, ".1"),
        (0.000001, ".000001"),
        (123456.79, "123456.79"),
    ] {
        assert_eq!(escrito(v), txt, "{v}");
    }
}

#[test]
fn cada_real_escrito_se_lee_como_el_mismo_f32() {
    // Valores de todos los tamaños (también los que no caben en 5 decimales), leídos de vuelta como los lee
    // lopdf: tienen que dar el mismo f32 bit a bit, sin exponente (no es sintaxis de PDF).
    let mut semilla = 0x2545_f491_4f6c_dd1du64;
    for i in 0..20_000 {
        semilla ^= semilla << 13;
        semilla ^= semilla >> 7;
        semilla ^= semilla << 17;
        let mantisa = (semilla >> 40) as f32 / (1u64 << 24) as f32 - 0.5;
        let v = mantisa * 10f32.powi((i % 14) - 7);
        let txt = escrito(v);
        assert!(!txt.contains(['e', 'E']), "{v} -> {txt}");
        let ops = Content::decode(format!("{txt} 0 0 1 0 0 cm").as_bytes())
            .unwrap()
            .operations;
        let leido = match &ops[0].operands[0] {
            Object::Real(r) => *r,
            Object::Integer(n) => *n as f32,
            o => panic!("{o:?}"),
        };
        assert_eq!(leido.to_bits(), v.to_bits(), "{v} -> {txt} -> {leido}");
    }
}

/// Los operandos numéricos de todas las páginas, en orden.
fn numeros_de_las_paginas(pdf: &[u8]) -> Vec<f32> {
    let d = lopdf::Document::load_mem(pdf).unwrap();
    let mut todos = Vec::new();
    for (_, id) in d.get_pages() {
        let ops = Content::decode(&d.get_page_content(id).unwrap())
            .unwrap()
            .operations;
        for op in ops {
            for o in op.operands {
                match o {
                    Object::Real(r) => todos.push(r),
                    Object::Integer(n) => todos.push(n as f32),
                    _ => {}
                }
            }
        }
    }
    todos
}

#[test]
fn sin_perdida_el_contenido_conserva_sus_reales() {
    // Un contenido con espacios de sobra (para que la minificación lo reescriba) y reales que no caben en
    // 5 decimales, como lo escribe un programa de CAD.
    let mut contenido = String::new();
    for i in 0..200 {
        let x = 0.001845 + i as f32 * 0.0000137;
        contenido.push_str(&format!(
            "q   {x}   0   0   {x}   {}   {}   cm\n  0.0000123   w\n  10   10   m   20.123456   30.000017   l   S\nQ\n",
            12.5 + i as f32,
            3.141_592_7
        ));
    }
    contenido.push_str("q /Fm1 Do Q\n");
    let mut s = Synth::new();
    let pagina = s.content_page(contenido.into_bytes(), 0);
    // Y una /Matrix de formulario en un diccionario.
    let mut entrada = s.finish();
    {
        let mut d = lopdf::Document::load_mem(&entrada).unwrap();
        let fm = d.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject", "Subtype" => "Form",
                "BBox" => vec![0.into(), 0.into(), 1000.into(), 1000.into()],
                "Matrix" => vec![Object::Real(0.001845), 0.into(), 0.into(), Object::Real(0.001845), 0.into(), 0.into()],
            },
            b"0 0 m 1000 1000 l S".to_vec(),
        ));
        let recursos = d
            .get_object_mut(pagina)
            .unwrap()
            .as_dict_mut()
            .unwrap()
            .get_mut(b"Resources")
            .unwrap();
        let xo = recursos
            .as_dict_mut()
            .unwrap()
            .get_mut(b"XObject")
            .unwrap()
            .as_dict_mut()
            .unwrap();
        xo.set("Fm1", Object::Reference(fm));
        entrada.clear();
        d.save_to(&mut entrada).unwrap();
    }
    let antes = numeros_de_las_paginas(&entrada);
    let (salida, _) = compress(&entrada, &Options::from_profile(Profile::Lossless)).unwrap();
    let despues = numeros_de_las_paginas(&salida);
    assert_eq!(antes.len(), despues.len());
    for (a, b) in antes.iter().zip(&despues) {
        assert_eq!(a.to_bits(), b.to_bits(), "{a} -> {b}");
    }
    let d = lopdf::Document::load_mem(&salida).unwrap();
    let matriz = d
        .objects
        .values()
        .find_map(|o| match o {
            Object::Stream(s)
                if s.dict.get(b"Subtype").and_then(Object::as_name).ok() == Some(&b"Form"[..]) =>
            {
                s.dict
                    .get(b"Matrix")
                    .and_then(Object::as_array)
                    .ok()
                    .cloned()
            }
            _ => None,
        })
        .expect("el formulario sigue en la salida");
    assert_eq!(
        matriz[0].as_float().unwrap().to_bits(),
        0.001845f32.to_bits()
    );
    assert_eq!(
        matriz[3].as_float().unwrap().to_bits(),
        0.001845f32.to_bits()
    );
}
