//! La exportación a DXF 2004 (`escribir2004`, de Universal Editor): un DWG y los DXF de prueba pasan enteros (al
//! releer el DXF escrito sale lo mismo) y lo que no pasa tal cual se cuenta. Los planos de `tests/datos` son propios
//! (`generar-obra.py`, `generar-planta.py`).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::path::Path;

use lector_cad::escribir2004::{self, verificar::diferencias, ACADVER};
use lector_cad::{Dibujo, Forma, Opciones};

fn datos(n: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/datos")
            .join(n),
    )
    .unwrap()
}
fn leer(b: &[u8]) -> Dibujo {
    lector_cad::leer(
        b,
        &Opciones {
            hilos: 1,
            ..Default::default()
        },
    )
    .unwrap()
}
fn cuenta(d: &Dibujo, t: &str) -> usize {
    d.modelo().iter().filter(|e| e.tipo() == t).count()
}
fn textos(d: &Dibujo) -> Vec<String> {
    d.modelo()
        .iter()
        .filter_map(|e| match &e.forma {
            Forma::Texto(t) => Some(t.texto.clone()),
            Forma::TextoM(t) => Some(t.texto.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn el_dwg_pasa_entero_a_dxf_2004() {
    let orig = leer(&datos("obra.dwg"));
    let s = escribir2004::escribir(&orig);
    assert!(s.perdidas.is_empty(), "pierde {:?}", s.perdidas);
    assert_eq!(escribir2004::perdidas(&orig), s.perdidas);
    assert!(s.bytes.windows(6).any(|w| w == ACADVER.as_bytes()));
    let d = leer(&s.bytes);
    let dif = diferencias(&orig, &d);
    assert!(dif.is_empty(), "{dif:#?}");
    for c in [
        "MUROS",
        "EJES",
        "TEXTOS",
        "COTAS",
        "MOBILIARIO",
        "APAGADA",
        "CONGELADA",
        "BLOQUEADA",
    ] {
        assert!(d.capas.iter().any(|x| x.nombre == c), "falta la capa {c}");
    }
    assert!(
        !d.capas
            .iter()
            .find(|c| c.nombre == "APAGADA")
            .unwrap()
            .encendida
    );
    for c in &orig.capas {
        let x = d.capas.iter().find(|x| x.nombre == c.nombre).unwrap();
        assert_eq!(
            (x.encendida, x.congelada, x.bloqueada, &x.color),
            (c.encendida, c.congelada, c.bloqueada, &c.color),
            "{}",
            c.nombre
        );
    }
    assert!(d.bloques.iter().any(|b| b.nombre == "PUERTA"));
    assert!(d.presentaciones.iter().any(|p| p.nombre == "A3"));
    assert_eq!(d.cabecera.insunits, 6);
    assert!(
        textos(&d)
            .iter()
            .any(|t| t.contains("Baño") && t.contains("Ø")),
        "{:?}",
        textos(&d)
    );
    for t in [
        "LINE",
        "LWPOLYLINE",
        "CIRCLE",
        "ARC",
        "ELLIPSE",
        "SPLINE",
        "HATCH",
        "INSERT",
        "TEXT",
        "MTEXT",
        "LEADER",
        "SOLID",
        "POINT",
    ] {
        assert_eq!(cuenta(&d, t), cuenta(&orig, t), "{t}");
    }
    // Y escrito otra vez desde lo releído, lo mismo (la exportación es estable).
    let d2 = leer(&escribir2004::escribir(&d).bytes);
    assert!(diferencias(&d, &d2).is_empty());
}

#[test]
fn los_dxf_de_prueba_pasan_enteros_a_dxf_2004() {
    for n in [
        "planta-r12.dxf",
        "planta-r2000.dxf",
        "planta-r2018.dxf",
        "planta-r2018-bin.dxf",
        "planta-crlf.dxf",
    ] {
        let orig = leer(&datos(n));
        let s = escribir2004::escribir(&orig);
        let d = leer(&s.bytes);
        let dif = diferencias(&orig, &d);
        assert!(dif.is_empty(), "{n}: {dif:#?}");
        assert_eq!(d.modelo().len(), orig.modelo().len(), "{n}");
        assert_eq!(textos(&d), textos(&orig), "{n}");
    }
}

#[test]
fn un_plano_vacio_tambien_se_escribe() {
    let orig = leer(b"0\nSECTION\n2\nENTITIES\n0\nENDSEC\n0\nEOF\n");
    let s = escribir2004::escribir(&orig);
    let d = leer(&s.bytes);
    assert!(d.modelo().is_empty());
    assert!(diferencias(&orig, &d).is_empty());
}

/// Un DXF mínimo con una cota de ordenada X y una angular de dos líneas (con su punto 16 del arco) y un MTEXT de alto 0.
const COTAS: &str = "0\nSECTION\n2\nHEADER\n9\n$TEXTSIZE\n40\n0.35\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n\
0\nBLOCK\n8\n0\n2\n*D1\n70\n1\n10\n0.0\n20\n0.0\n30\n0.0\n0\nLINE\n5\nB1\n8\n0\n10\n1.0\n20\n1.0\n30\n0.0\n11\n3.0\n21\n3.0\n31\n0.0\n0\nENDBLK\n8\n0\n\
0\nBLOCK\n8\n0\n2\n*D2\n70\n1\n10\n0.0\n20\n0.0\n30\n0.0\n0\nARC\n5\nB2\n8\n0\n10\n0.0\n20\n0.0\n30\n0.0\n40\n8.6\n50\n0.0\n51\n30.0\n0\nENDBLK\n8\n0\n\
0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
0\nDIMENSION\n5\nA1\n8\nCOTAS\n2\n*D1\n10\n1.0\n20\n1.0\n30\n0.0\n11\n3.0\n21\n3.0\n31\n0.0\n70\n230\n1\n<>\n3\nMIESTILO\n\
13\n1.0\n23\n1.0\n33\n0.0\n14\n3.0\n24\n3.0\n34\n0.0\n\
0\nDIMENSION\n5\nA2\n8\nCOTAS\n2\n*D2\n10\n10.0\n20\n5.0\n30\n0.0\n11\n6.0\n21\n6.0\n31\n0.0\n70\n162\n1\n<>\n3\nMIESTILO\n\
13\n0.0\n23\n0.0\n33\n0.0\n14\n10.0\n24\n0.0\n34\n0.0\n15\n0.0\n25\n0.0\n35\n0.0\n16\n7.5\n26\n4.25\n36\n0.0\n\
0\nMTEXT\n5\nA3\n8\nTEXTOS\n10\n2.0\n20\n8.0\n30\n0.0\n40\n0.0\n1\nSin alto\n\
0\nENDSEC\n0\nEOF\n";

fn cotas(d: &Dibujo) -> Vec<lector_cad::Cota> {
    d.modelo()
        .iter()
        .filter_map(|e| match &e.forma {
            Forma::Cota(c) => Some((**c).clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn la_cota_de_ordenada_x_y_el_arco_de_la_angular_pasan_a_dxf_2004() {
    let orig = leer(COTAS.as_bytes());
    let c = cotas(&orig);
    assert_eq!(c.len(), 2);
    assert_eq!(
        (c[0].tipo, c[0].ordenada_x, c[0].estilo.as_str()),
        (6, true, "MIESTILO")
    );
    assert_eq!(
        (c[1].tipo, c[1].p16, c[1].def),
        (2, [7.5, 4.25, 0.0], [10.0, 5.0, 0.0])
    );
    let s = escribir2004::escribir(&orig);
    assert!(s.perdidas.is_empty(), "{:?}", s.perdidas);
    let d = leer(&s.bytes);
    assert!(
        diferencias(&orig, &d).is_empty(),
        "{:#?}",
        diferencias(&orig, &d)
    );
    let c2 = cotas(&d);
    assert!(c2[0].ordenada_x);
    assert_eq!(c2[1].p16, [7.5, 4.25, 0.0]);
    assert_eq!(c2[0].estilo, "MIESTILO");
}

#[test]
fn el_mtext_de_alto_0_se_dibuja_con_el_de_la_cabecera() {
    let d = leer(COTAS.as_bytes());
    assert_eq!(d.cabecera.textsize, 0.35);
    let t = lector_cad::teselar::teselar(&d, &Default::default());
    let x = t
        .textos
        .iter()
        .find(|x| x.texto == "Sin alto")
        .expect("el MTEXT de alto 0 no se dibuja");
    assert!((x.alto - 0.35).abs() < 1e-9, "{}", x.alto);
}

/// Las cotas de un DWG llevan el nombre de su estilo (DIMSTYLE); antes salían sin él. `cotas.dwg` es la copia DXF
/// 2004 de `planta-r2018.dxf` con una cota de ordenada y una angular de más, pasada a DWG 2000 con `dwgwrite`.
#[test]
fn las_cotas_de_un_dwg_llevan_su_estilo() {
    let d = leer(&datos("cotas.dwg"));
    let c = cotas(&d);
    assert_eq!(c.iter().map(|c| c.tipo).collect::<Vec<_>>(), vec![0, 6, 2]);
    assert!(
        c.iter().all(|c| c.estilo == "EZDXF"),
        "{:?}",
        c.iter().map(|c| &c.estilo).collect::<Vec<_>>()
    );
    // Y pasan así a DXF 2004.
    let r = leer(&escribir2004::escribir(&d).bytes);
    assert!(cotas(&r).iter().all(|c| c.estilo == "EZDXF"));
}

/// Con los planos de ejemplo de AutoCAD (`example_<versión>.dwg` y `.dxf`, los de las pruebas de LibreDWG, que no van
/// en el repositorio) en `LECTOR_CAD_EJEMPLOS`: las cotas del DWG (estilo, ordenada X, punto 16 del arco y los demás
/// puntos) son las mismas que las del DXF que AutoCAD guardó del mismo plano.
#[test]
#[ignore = "lee los planos de LECTOR_CAD_EJEMPLOS"]
fn las_cotas_del_dwg_son_las_del_dxf() {
    let Ok(dir) = std::env::var("LECTOR_CAD_EJEMPLOS") else {
        return;
    };
    let dir = Path::new(&dir);
    for v in ["r14", "2000", "2004", "2007", "2010", "2013", "2018"] {
        let (Ok(a), Ok(b)) = (
            std::fs::read(dir.join(format!("example_{v}.dwg"))),
            std::fs::read(dir.join(format!("example_{v}.dxf"))),
        ) else {
            continue;
        };
        // (sin las ARC_DIMENSION, que el DXF de R14 no tiene; y sin el nombre del bloque anónimo, que se numera aparte)
        let quitar = |d: &Dibujo| {
            cotas(d)
                .into_iter()
                .filter(|c| c.tipo != 7)
                .map(|c| lector_cad::Cota {
                    bloque: String::new(),
                    ..c
                })
                .collect::<Vec<_>>()
        };
        let (ca, cb) = (quitar(&leer(&a)), quitar(&leer(&b)));
        assert!(!ca.is_empty(), "{v}");
        assert_eq!(ca.len(), cb.len(), "{v}");
        for (x, y) in ca.iter().zip(&cb) {
            let cerca =
                |p: [f64; 3], q: [f64; 3]| p.iter().zip(q).all(|(a, b)| (a - b).abs() < 1e-6);
            assert_eq!(
                (x.tipo, &x.estilo, x.ordenada_x),
                (y.tipo, &y.estilo, y.ordenada_x),
                "{v}"
            );
            assert!(
                cerca(x.p16, y.p16)
                    && cerca(x.def, y.def)
                    && cerca(x.p13, y.p13)
                    && cerca(x.p14, y.p14)
                    && cerca(x.p15, y.p15),
                "{v}: {x:?} {y:?}"
            );
        }
    }
}
