//! [Universal Editor] **Campos de formulario, capas y campos aparte** (lo que el visor propio de Universal Editor le
//! pide a la librería): la lista de widgets con su campo, los campos que se rellenan encima sin pintar y las capas que
//! se encienden y apagan. Documentos inventados con el escritor de prueba.

mod comun;
use comun::*;
use pixpinpdf::dibujo::dibujar_pagina;
use pixpinpdf::Documento;

/// Una apariencia (XObject de formulario) de `w`×`h` rellena de negro.
fn negro(w: &mut Escritor, ancho: f64, alto: f64) -> u32 {
    w.flujo(vec![("Type", nm("XObject")), ("Subtype", nm("Form")), ("BBox", rect(0.0, 0.0, ancho, alto))], format!("0 g 0 0 {ancho} {alto} re f").as_bytes())
}

/// Página de 300×300 con: texto (con valor), casilla marcada, dos botones de opción, una combinada, un texto de solo
/// lectura y un pulsador; todos con apariencia negra.
fn formulario() -> Vec<u8> {
    let mut w = Escritor::nuevo();
    let raiz = w.reservar();
    let pagina = w.reservar();
    let ap = negro(&mut w, 100.0, 20.0);
    let si = negro(&mut w, 20.0, 20.0);
    let off = w.flujo(vec![("Type", nm("XObject")), ("Subtype", nm("Form")), ("BBox", rect(0.0, 0.0, 20.0, 20.0))], b"");
    let texto = w.obj(d(vec![("Type", nm("Annot")), ("Subtype", nm("Widget")), ("FT", nm("Tx")), ("T", s("nombre")), ("TU", s("Tu nombre")), ("V", s("Hola")), ("DA", s("/Helv 9 Tf 0 g")), ("Q", n(1)), ("MaxLen", n(20)), ("Rect", rect(10.0, 250.0, 110.0, 270.0)), ("P", r(pagina)), ("AP", d(vec![("N", r(ap))]))]));
    let casilla = w.obj(d(vec![("Type", nm("Annot")), ("Subtype", nm("Widget")), ("FT", nm("Btn")), ("T", s("acepto")), ("V", nm("Si")), ("AS", nm("Si")), ("Rect", rect(10.0, 200.0, 30.0, 220.0)), ("AP", d(vec![("N", d(vec![("Si", r(si)), ("Off", r(off))]))]))]));
    let grupo = w.reservar();
    let op_a = w.obj(d(vec![("Type", nm("Annot")), ("Subtype", nm("Widget")), ("Parent", r(grupo)), ("AS", nm("Off")), ("Rect", rect(50.0, 200.0, 70.0, 220.0)), ("AP", d(vec![("N", d(vec![("A", r(si)), ("Off", r(off))]))]))]));
    let op_b = w.obj(d(vec![("Type", nm("Annot")), ("Subtype", nm("Widget")), ("Parent", r(grupo)), ("AS", nm("B")), ("Rect", rect(80.0, 200.0, 100.0, 220.0)), ("AP", d(vec![("N", d(vec![("B", r(si)), ("Off", r(off))]))]))]));
    w.poner(grupo, d(vec![("FT", nm("Btn")), ("Ff", n(1 << 15)), ("T", s("talla")), ("V", nm("B")), ("Kids", a(vec![r(op_a), r(op_b)]))]));
    let combo = w.obj(d(vec![("Type", nm("Annot")), ("Subtype", nm("Widget")), ("FT", nm("Ch")), ("Ff", n(1 << 17)), ("T", s("pais")), ("V", s("pe")), ("Opt", a(vec![a(vec![s("pe"), s("Perú")]), a(vec![s("cl"), s("Chile")])])), ("Rect", rect(10.0, 150.0, 110.0, 170.0)), ("AP", d(vec![("N", r(ap))]))]));
    let fijo = w.obj(d(vec![("Type", nm("Annot")), ("Subtype", nm("Widget")), ("FT", nm("Tx")), ("Ff", n(1)), ("T", s("folio")), ("V", s("001")), ("Rect", rect(150.0, 250.0, 250.0, 270.0)), ("AP", d(vec![("N", r(ap))]))]));
    let pulsador = w.obj(d(vec![("Type", nm("Annot")), ("Subtype", nm("Widget")), ("FT", nm("Btn")), ("Ff", n(1 << 16)), ("T", s("enviar")), ("Rect", rect(150.0, 200.0, 250.0, 220.0)), ("AP", d(vec![("N", r(ap))]))]));
    let oculto = w.obj(d(vec![("Type", nm("Annot")), ("Subtype", nm("Widget")), ("FT", nm("Tx")), ("F", n(2)), ("T", s("interno")), ("Rect", rect(150.0, 150.0, 250.0, 170.0))]));
    let cont = w.flujo(vec![], b"");
    w.poner(pagina, d(vec![("Type", nm("Page")), ("Parent", r(raiz)), ("Contents", r(cont)), ("MediaBox", rect(0.0, 0.0, 300.0, 300.0)), ("Annots", a(vec![r(texto), r(casilla), r(op_a), r(op_b), r(combo), r(fijo), r(pulsador), r(oculto)]))]));
    w.poner(raiz, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(pagina)])), ("Count", n(1))]));
    let acro = d(vec![("Fields", a(vec![r(texto), r(casilla), r(grupo), r(combo), r(fijo), r(pulsador), r(oculto)])), ("DA", s("/Helv 0 Tf 0 g"))]);
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(raiz)), ("AcroForm", acro)]));
    w.escribir(&Opciones::default())
}

/// ¿Es negro el píxel del punto (x, y) de la página (puntos PDF, y hacia arriba), pintada a 1 px por punto?
fn negro_en(px: &[u8], ancho: u32, alto: u32, x: f64, y: f64) -> bool {
    let (cx, cy) = (x as usize, (alto as f64 - y) as usize);
    let k = (cy * ancho as usize + cx) * 4;
    px[k] < 60 && cy < alto as usize
}

#[test]
fn lista_los_widgets_con_su_campo() {
    let doc = Documento::desde_bytes(formulario(), None).unwrap();
    let ws = doc.campos_de_pagina(0);
    assert_eq!(ws.len(), 8);
    let t = &ws[0];
    assert_eq!((t.tipo.as_str(), t.nombre.as_str(), t.alt.as_str()), ("Tx", "nombre", "Tu nombre"));
    assert_eq!(t.valor, vec!["Hola".to_string()]);
    assert_eq!((t.tam, t.alineacion, t.max_len), (Some(9.0), 1, Some(20)));
    assert_eq!(t.campo, t.num, "campo y widget juntos");
    assert_eq!(t.rect, [10.0, 250.0, 110.0, 270.0]);
    let c = &ws[1];
    assert_eq!((c.tipo.as_str(), c.estado.as_deref(), c.encendido.as_deref()), ("Btn", Some("Si"), Some("Si")));
    assert!(!c.opcion() && !c.pulsador());
    let (a, b) = (&ws[2], &ws[3]);
    assert_eq!((a.nombre.as_str(), b.nombre.as_str()), ("talla", "talla"), "el nombre sale del padre");
    assert!(a.opcion() && b.opcion());
    assert_eq!(a.campo, b.campo, "los dos botones son del mismo campo");
    assert_ne!(a.campo, a.num);
    assert_eq!((a.encendido.as_deref(), b.encendido.as_deref(), b.estado.as_deref()), (Some("A"), Some("B"), Some("B")));
    let ch = &ws[4];
    assert!(ch.combinada());
    assert_eq!(ch.opciones, vec![("pe".to_string(), "Perú".to_string()), ("cl".to_string(), "Chile".to_string())]);
    assert!(ws[5].solo_lectura());
    assert!(ws[6].pulsador());
    assert!(ws[7].oculto());
    assert_eq!(ws[7].tam, Some(0.0), "el /DA del AcroForm");
}

#[test]
fn campos_aparte_no_pinta_lo_que_se_rellena_encima() {
    let doc = Documento::desde_bytes(formulario(), None).unwrap();
    let (w, h, px, _) = dibujar_pagina(&doc, 0, 1.0).unwrap();
    for (x, y) in [(60.0, 260.0), (20.0, 210.0), (90.0, 210.0), (60.0, 160.0), (200.0, 260.0), (200.0, 210.0)] {
        assert!(negro_en(&px, w, h, x, y), "pintado sin campos aparte en ({x}, {y})");
    }
    assert!(!negro_en(&px, w, h, 60.0, 210.0), "el botón apagado no");
    doc.dibujo_campos_aparte(true);
    let (_, _, px, _) = dibujar_pagina(&doc, 0, 1.0).unwrap();
    for (x, y) in [(60.0, 260.0), (20.0, 210.0), (90.0, 210.0), (60.0, 160.0)] {
        assert!(!negro_en(&px, w, h, x, y), "con campos aparte, sin pintar en ({x}, {y})");
    }
    assert!(negro_en(&px, w, h, 200.0, 260.0), "el de solo lectura se pinta");
    assert!(negro_en(&px, w, h, 200.0, 210.0), "el pulsador se pinta");
    doc.dibujo_campos_aparte(false);
    let (_, _, px, _) = dibujar_pagina(&doc, 0, 1.0).unwrap();
    assert!(negro_en(&px, w, h, 60.0, 260.0), "y vuelve");
}

#[test]
fn capas_que_se_encienden_y_apagan() {
    let mut w = Escritor::nuevo();
    let raiz = w.reservar();
    let planta = w.obj(d(vec![("Type", nm("OCG")), ("Name", s("Planta"))]));
    let cotas = w.obj(d(vec![("Type", nm("OCG")), ("Name", s("Cotas"))]));
    let notas = w.obj(d(vec![("Type", nm("OCG")), ("Name", s("Notas"))]));
    let cont = w.flujo(vec![], b"/OC /p BDC 0 g 10 10 30 30 re f EMC /OC /c BDC 0 g 50 10 30 30 re f EMC /OC /n BDC 0 g 90 10 30 30 re f EMC");
    let res = d(vec![("Properties", d(vec![("p", r(planta)), ("c", r(cotas)), ("n", r(notas))]))]);
    let pagina = w.obj(d(vec![("Type", nm("Page")), ("Parent", r(raiz)), ("Contents", r(cont)), ("MediaBox", rect(0.0, 0.0, 200.0, 100.0)), ("Resources", res)]));
    w.poner(raiz, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(pagina)])), ("Count", n(1))]));
    let ocp = d(vec![("OCGs", a(vec![r(planta), r(cotas), r(notas)])), ("D", d(vec![("Order", a(vec![r(planta), a(vec![r(cotas)])])), ("OFF", a(vec![r(notas)]))]))]);
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(raiz)), ("OCProperties", ocp)]));
    let doc = Documento::desde_bytes(w.escribir(&Opciones::default()), None).unwrap();
    let cs = doc.capas();
    let resumen: Vec<(String, bool, usize)> = cs.iter().map(|c| (c.nombre.clone(), c.visible, c.nivel)).collect();
    assert_eq!(resumen, vec![("Planta".into(), true, 0), ("Cotas".into(), true, 1), ("Notas".into(), false, 0)]);
    let pinta = |doc: &Documento| {
        let (w, h, px, _) = dibujar_pagina(doc, 0, 1.0).unwrap();
        [negro_en(&px, w, h, 25.0, 25.0), negro_en(&px, w, h, 65.0, 25.0), negro_en(&px, w, h, 105.0, 25.0)]
    };
    assert_eq!(pinta(&doc), [true, true, false]);
    doc.poner_capas(&[(cotas, false), (notas, true)]);
    assert_eq!(pinta(&doc), [true, false, true]);
    assert_eq!(doc.capas().iter().map(|c| c.visible).collect::<Vec<_>>(), vec![true, false, true]);
    doc.poner_capas(&[(cotas, true)]);
    assert_eq!(pinta(&doc), [true, true, true]);
}
