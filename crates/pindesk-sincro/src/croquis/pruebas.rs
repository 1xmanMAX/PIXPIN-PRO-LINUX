use super::*;
use crate::canonico;

/// Croquis hechos con el codigo de Android 0.289 (`Croquis3DControlador` con
/// gestos de verdad y el `Json` de `Croquis3DAlmacen`), sin retocar.
const MUESTRAS: [(&str, &[u8]); 4] = [
    ("vacio", include_bytes!("muestras/vacio.croquis.gz")),
    ("hoja", include_bytes!("muestras/solo-hoja.croquis.gz")),
    ("cono", include_bytes!("muestras/sobre-un-cono.croquis.gz")),
    ("todo", include_bytes!("muestras/completo.croquis.gz")),
];

fn j(t: &str) -> Json {
    Json::analizar(t).unwrap()
}

fn cosa(t: &str) -> Objeto {
    match j(t) {
        Json::Objeto(o) => o,
        _ => panic!("no es un objeto"),
    }
}

fn trazo(id: &str, x: i32, mas: &str) -> String {
    format!(
        r##"{{"id":"{id}","puntos":[{{"x":{x}.0,"y":0.0,"z":0.0}},{{"x":{x}.0,"y":9.0,"z":0.0}}],"color":"#1e1e1e","grosor":6.0{mas}}}"##
    )
}

fn croquis(trazos: &[String]) -> Json {
    j(&format!(r#"{{"trazos":[{}]}}"#, trazos.join(",")))
}

fn ids(c: &Json, lista: &str) -> Vec<String> {
    c.como_objeto()
        .unwrap()
        .obtener(lista)
        .and_then(Json::como_lista)
        .unwrap_or(&[])
        .iter()
        .filter_map(|e| id_de(e).map(str::to_string))
        .collect()
}

/// Junta y comprueba que sale lo mismo lo haga quien lo haga (salvo quien
/// gana y el orden, que es el de cada uno).
fn juntos(b: Option<&Json>, m: &Json, s: &Json) -> Json {
    let uno = juntar(b, m, s, &Criterio::default(), &mut Cuenta::default()).unwrap();
    let al_reves = Criterio {
        mio_mas_nuevo: false,
        desfase: 0,
    };
    let otro = juntar(b, s, m, &al_reves, &mut Cuenta::default()).unwrap();
    for l in LISTAS {
        let (mut a, mut b) = (ids(&uno, l), ids(&otro, l));
        a.sort();
        b.sort();
        assert_eq!(a, b, "{l}");
    }
    uno
}

#[test]
fn leer_y_escribir_un_croquis_de_android_no_cambia_ni_una_letra() {
    for (nombre, gz) in MUESTRAS {
        let texto = texto_de(gz).unwrap();
        let d = Documento::leer(gz).unwrap();
        assert_eq!(d.texto(), texto, "{nombre}");
        // Y por el gzip de aqui, igual.
        let vuelta = Documento::leer(&a_gz(&d.texto()).unwrap()).unwrap();
        assert_eq!(vuelta.texto(), texto, "{nombre}");
        assert_eq!(
            canonico::resumen(&vuelta.texto()),
            canonico::resumen(&texto)
        );
    }
}

#[test]
fn lo_que_no_se_conoce_se_queda_aunque_se_edite_lo_de_al_lado() {
    let futuro = r##"{"version":7,"trazos":[{"id":"a","tipo":"NURBS","nudos":[0.10,1.50E-7],"puntos":[]},{"id":"b","puntos":[{"x":1.0,"y":2.0,"z":3.0,"w":0.5}],"color":"#fff","grosor":1.0,"textura":{"mapa":"x"}}],"nubes":[{"sin":"id"}],"luces":{"encendidas":false,"tono":3}}"##;
    let mut d = Documento::de_texto(futuro).unwrap();
    assert_eq!(d.texto(), futuro);
    let c = d
        .cambiar("trazos", "b", |o| o.poner("color", Json::cadena("#000")))
        .unwrap();
    assert_eq!(
        d.texto(),
        futuro.replace(r##""color":"#fff""##, r##""color":"#000""##)
    );
    assert!(d.hacer(&c.al_reves()));
    assert_eq!(d.texto(), futuro);
}

#[test]
fn editar_un_trazo_de_un_croquis_de_verdad_deja_los_demas_como_estaban() {
    let original = Documento::leer(MUESTRAS[3].1).unwrap();
    let mut d = original.clone();
    let id = ids(&Json::Objeto(d.raiz().clone()), "trazos")[1].clone();
    let c = d
        .cambiar("trazos", &id, |o| o.poner("grosor", numero(14.0)))
        .unwrap();
    for (i, (a, b)) in original
        .lista("trazos")
        .iter()
        .zip(d.lista("trazos"))
        .enumerate()
    {
        assert_eq!(a.a_texto() == b.a_texto(), i != 1);
    }
    let q = d.quitar("trazos", &id).unwrap();
    let n = d.anadir("trazos", cosa(&trazo("nuevo", 1, ""))).unwrap();
    assert_ne!(d, original);
    for c in [n, q, c] {
        assert!(d.hacer(&c.al_reves()));
    }
    assert_eq!(d.texto(), original.texto());
}

#[test]
fn casos_que_no_se_hacen() {
    let mut d = Documento::nuevo();
    assert!(d.anadir("trazos", cosa(r#"{"puntos":[]}"#)).is_none());
    assert!(d.quitar("trazos", "a").is_none());
    assert!(d.anadir("trazos", cosa(&trazo("a", 1, ""))).is_some());
    assert!(d.anadir("trazos", cosa(&trazo("a", 2, ""))).is_none());
    // Sin cambio, o cambiando el id, no hay cambio que deshacer.
    assert!(d.cambiar("trazos", "a", |_| {}).is_none());
    assert!(
        d.cambiar("trazos", "a", |o| o.poner("id", Json::cadena("b")))
            .is_none()
    );
    assert!(d.poner_campo("sol", None).is_none());
    assert!(Documento::de_texto("[]").is_err());
    assert!(Documento::leer(b"\x1f\x8bno").is_err());
    assert!(Documento::leer(&[0xff, 0xfe]).is_err());
    assert_eq!(numero(f64::NAN), Json::Literal("0.0".into()));
    assert_eq!(numero(1.5e-7), Json::Literal("1.5E-7".into()));
    let (a, b) = (nuevo_id(), nuevo_id());
    assert!(a != b && a.len() == 21);
}

// ---- juntar ----

#[test]
fn cada_uno_dibuja_y_borra_lo_suyo_y_no_se_pierde_nada() {
    let base = croquis(&[trazo("a", 1, ""), trazo("b", 2, ""), trazo("c", 3, "")]);
    // Aqui: borro la a, muevo la b, dibujo la d.
    let pc = croquis(&[trazo("b", 20, ""), trazo("c", 3, ""), trazo("d", 4, "")]);
    // Alli: borran la c, la b de otro color, dibujan la e.
    let movil = croquis(&[
        trazo("a", 1, ""),
        trazo("b", 2, "").replace("#1e1e1e", "#e03131"),
        trazo("e", 5, ""),
    ]);
    let r = juntos(Some(&base), &pc, &movil);
    let mut l = ids(&r, "trazos");
    l.sort();
    assert_eq!(l, ["b", "d", "e"]);
    let t = r.a_texto();
    assert!(t.contains("#e03131") && t.contains("20.0"), "{t}");
}

#[test]
fn borrado_en_uno_y_cambiado_en_el_otro_se_queda() {
    let base = croquis(&[trazo("a", 1, ""), trazo("b", 2, "")]);
    let pc = croquis(&[trazo("b", 2, "")]);
    let movil = croquis(&[trazo("a", 9, ""), trazo("b", 2, "")]);
    let mut cuenta = Cuenta::default();
    let r = juntar(Some(&base), &pc, &movil, &Criterio::default(), &mut cuenta).unwrap();
    assert_eq!(ids(&r, "trazos").len(), 2);
    assert_eq!(cuenta.rescatados, 1);
}

#[test]
fn borrarlo_todo_en_un_lado_no_lo_devuelve_el_otro_al_dibujar() {
    let base = croquis(&[trazo("a", 1, ""), trazo("b", 2, "")]);
    let movil = croquis(&[trazo("a", 1, ""), trazo("b", 2, ""), trazo("c", 3, "")]);
    // Kotlin no escribe la lista vacia; el PC deja `[]`.
    for vaciado in ["{}", r#"{"trazos":[]}"#] {
        assert_eq!(
            ids(&juntos(Some(&base), &j(vaciado), &movil), "trazos"),
            ["c"]
        );
    }
    // Y si el otro no toco nada, queda vacio y escrito como el que vacio.
    let r = juntos(Some(&base), &j("{}"), &base);
    assert_eq!(r.a_texto(), "{}");
    // La fusion general si las devolvia: por eso esta esta.
    let vieja = fusion::json(
        Some(&base),
        Some(&j("{}")),
        Some(&movil),
        &Criterio::default(),
        &mut Cuenta::default(),
    )
    .unwrap();
    assert_eq!(ids(&vieja, "trazos").len(), 3);
}

#[test]
fn sin_base_se_queda_todo_lo_de_los_dos() {
    let r = juntos(
        None,
        &croquis(&[trazo("a", 1, "")]),
        &croquis(&[trazo("b", 1, "")]),
    );
    assert_eq!(ids(&r, "trazos").len(), 2);
}

#[test]
fn recortado_en_uno_y_movido_en_el_otro_los_puntos_y_el_pulso_casan() {
    let con = |n: usize, x: f64, mas: &str| {
        let p: Vec<String> = (0..n)
            .map(|i| format!(r#"{{"x":{x:?},"y":{i}.0,"z":0.0}}"#))
            .collect();
        let t: Vec<String> = (0..n).map(|i| format!("{i}.5")).collect();
        croquis(&[format!(
            r##"{{"id":"a","puntos":[{}],"color":"#1e1e1e","grosor":6.0,"presiones":[{}],"tiempos":[{}]{mas}}}"##,
            p.join(","),
            t.join(","),
            t.join(",")
        )])
    };
    let base = con(5, 0.0, "");
    let recortado = con(3, 0.0, "");
    let movido = con(5, 7.0, r#","opacidad":0.5"#);
    for (m, s) in [(&recortado, &movido), (&movido, &recortado)] {
        for mio in [true, false] {
            let c = Criterio {
                mio_mas_nuevo: mio,
                desfase: 0,
            };
            let r = juntar(Some(&base), m, s, &c, &mut Cuenta::default()).unwrap();
            let d = Documento::de_raiz(r.como_objeto().unwrap().clone());
            let t = d.cosa("trazos", "a").unwrap();
            let n = largo(t, "puntos");
            assert_eq!(largo(t, "presiones"), n);
            assert_eq!(largo(t, "tiempos"), n);
            // Lo que no va con los puntos entra igual.
            assert_eq!(t.obtener("opacidad"), Some(&j("0.5")));
        }
    }
}

#[test]
fn un_grupo_vaciado_alli_con_un_trazo_nuevo_aqui_no_se_va() {
    let base = j(&format!(
        r#"{{"trazos":[{}],"grupos":[{{"id":"g","nombre":"Patas"}}]}}"#,
        trazo("a", 1, r#","grupo":"g""#)
    ));
    let movil = j("{}");
    let pc = j(&format!(
        r#"{{"trazos":[{},{}],"grupos":[{{"id":"g","nombre":"Patas"}}]}}"#,
        trazo("a", 1, r#","grupo":"g""#),
        trazo("b", 2, r#","grupo":"g""#)
    ));
    let r = juntos(Some(&base), &pc, &movil);
    assert_eq!(ids(&r, "trazos"), ["b"]);
    assert_eq!(ids(&r, "grupos"), ["g"]);
}

#[test]
fn deshacer_despues_de_juntar_no_pisa_lo_que_llego() {
    let base = croquis(&[trazo("a", 1, ""), trazo("b", 2, "")]);
    let mut d = Documento::de_texto(&base.a_texto()).unwrap();
    let mover = d
        .cambiar("trazos", "a", |o| {
            *o = cosa(&trazo("a", 50, ""));
        })
        .unwrap();
    // Del movil: la a de otro color y una c nueva.
    let movil = croquis(&[
        trazo("a", 1, "").replace("#1e1e1e", "#2f9e44"),
        trazo("b", 2, ""),
        trazo("c", 3, ""),
    ]);
    let r = juntos(Some(&base), &Json::Objeto(d.raiz().clone()), &movil);
    let mut d = Documento::de_texto(&r.a_texto()).unwrap();
    assert!(d.hacer(&mover.al_reves()));
    let t = d.texto();
    assert!(t.contains("#2f9e44") && !t.contains("50.0"), "{t}");
    assert_eq!(d.lista("trazos").len(), 3);
    assert!(d.hacer(&mover));
    assert!(d.texto().contains("50.0"));
}

/// Dos aparatos editando a la vez, muchas veces, al azar: nada de lo que uno
/// dejo puesto falta al final, y nada de lo que los dos quitaron vuelve.
#[test]
fn muchas_ediciones_al_azar_en_los_dos_lados_sin_perdidas() {
    let mut semilla = 0x2026_1224u64;
    let mut azar = |n: usize| {
        semilla ^= semilla << 13;
        semilla ^= semilla >> 7;
        semilla ^= semilla << 17;
        (semilla % n as u64) as usize
    };
    let (mut siguiente, mut base) = (0usize, Documento::leer(MUESTRAS[3].1).unwrap());
    for vuelta in 0..200 {
        let mut lados = [base.clone(), base.clone()];
        let mut tocados: [HashSet<String>; 2] = Default::default();
        let mut quitados: [HashSet<String>; 2] = Default::default();
        for l in 0..2 {
            for _ in 0..azar(6) {
                let hay = ids(&Json::Objeto(lados[l].raiz().clone()), "trazos");
                match azar(3) {
                    0 => {
                        siguiente += 1;
                        let id = format!("n{siguiente}");
                        lados[l].anadir("trazos", cosa(&trazo(&id, 1, "")));
                        tocados[l].insert(id);
                    }
                    1 if !hay.is_empty() => {
                        let id = &hay[azar(hay.len())];
                        lados[l].quitar("trazos", id);
                        quitados[l].insert(id.clone());
                        tocados[l].remove(id);
                    }
                    _ if !hay.is_empty() => {
                        let id = &hay[azar(hay.len())];
                        let v = format!("#{:06x}", azar(1 << 24));
                        lados[l].cambiar("trazos", id, |o| o.poner("color", Json::cadena(v)));
                        tocados[l].insert(id.clone());
                    }
                    _ => {}
                }
            }
        }
        let [a, b] = lados.map(|d| Json::Objeto(d.raiz().clone()));
        let r = juntos(Some(&Json::Objeto(base.raiz().clone())), &a, &b);
        let queda: HashSet<String> = ids(&r, "trazos").into_iter().collect();
        for id in tocados[0].union(&tocados[1]) {
            assert!(queda.contains(id), "vuelta {vuelta}: falta {id}");
        }
        for id in quitados[0].union(&quitados[1]) {
            let vivo = tocados[0].contains(id) || tocados[1].contains(id);
            assert_eq!(queda.contains(id), vivo, "vuelta {vuelta}: {id}");
        }
        for id in ids(&Json::Objeto(base.raiz().clone()), "trazos") {
            if !quitados[0].contains(&id) && !quitados[1].contains(&id) {
                assert!(queda.contains(&id), "vuelta {vuelta}: se fue {id}");
            }
        }
        base = Documento::de_texto(&r.a_texto()).unwrap();
        // Lo de al lado de los trazos, intacto.
        assert_eq!(base.lista("modelos").len(), 1);
        assert_eq!(base.lista("vistas").len(), 1);
    }
}

#[test]
fn los_sitios_apuntados_siguen_a_los_cambios() {
    let cosa = |id: &str| {
        let mut o = Objeto::nuevo();
        o.poner("id", Json::cadena(id));
        o
    };
    let mut d = Documento::nuevo();
    for i in 0..30 {
        d.anadir("trazos", cosa(&format!("t{i}")));
    }
    let bien = |d: &Documento| {
        // Muchas preguntas: las ultimas, ya de lo apuntado.
        for _ in 0..3 {
            for (i, e) in d.lista("trazos").iter().enumerate() {
                assert_eq!(d.sitio_de("trazos", id_de(e).unwrap()), Some(i));
            }
            assert_eq!(d.sitio_de("trazos", "no"), None);
        }
    };
    bien(&d);
    let fuera = d.quitar("trazos", "t4").unwrap();
    bien(&d);
    assert_eq!(d.sitio_de("trazos", "t4"), None);
    // Cambiar un campo no mueve nada; volver a poner lo quitado, si.
    assert!(
        d.cambiar("trazos", "t9", |o| o.poner("a", Json::cadena("b")))
            .is_some()
    );
    bien(&d);
    assert!(d.hacer(&fuera.al_reves()));
    bien(&d);
    assert_eq!(d.sitio_de("trazos", "t4"), Some(4));
    d.poner_campo(
        "trazos",
        Some(Json::Lista(vec![Json::Objeto(cosa("otro"))])),
    );
    bien(&d);
    assert_eq!(d.sitio_de("trazos", "t9"), None);
    assert_eq!(d.clone(), d);
}
