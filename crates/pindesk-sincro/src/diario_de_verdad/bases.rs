//! **Las bases de datos entre aparatos de verdad** (`bases1`): lo que en
//! Android prueban `ColeccionesEnLaSincroTest` y `ReglasBases1Test`, y lo
//! propio de aqui: el PC de antes y la
//! primera vez de dos aparatos que ya tenian cosas acordadas sin `bases1`.
//! El telefono es el nuevo; la tableta hace de lo que toque.

use super::*;
use crate::bases1;
use crate::para_el_par::Acuerdo;
use crate::puerta_del_marcador::CAPACIDAD as MARCAS;

const COL: &str = "colBASE000001";
const PROPS: &str = r#"{"BASE000001":{"est001":"rev","num001":2.50}}"#;
const TITULO: &str = r#"{"id":"tit001","k":"x","v":"E-101"}"#;

/// Que es la tableta.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Tableta {
    Nueva,
    /// El PC 0.25.31: junta por registros.
    PcDeAntes,
    /// Un Android sin `bases1`: por parrafos, y no conoce `propiedades`.
    AndroidDeAntes,
}
use Tableta::*;

impl Tableta {
    fn sabe(self) -> Vec<&'static str> {
        crate::CAPACIDADES
            .into_iter()
            .filter(|c| *c != bases1::CAPACIDAD || self == Nueva)
            .filter(|c| *c != MARCAS || self != AndroidDeAntes)
            .collect()
    }
}

impl Par {
    /// Una vuelta, dirigida por el telefono o por la tableta.
    fn va(&self, dirige_tel: bool, t: Tableta) -> Hecho {
        let (tab, tel) = (t.sabe(), Nueva.sabe());
        let (de, a, d, r) = if dirige_tel {
            (&self.tel, &self.tab, &tel, &tab)
        } else {
            (&self.tab, &self.tel, &tab, &tel)
        };
        let como = Como {
            caps_dirige: d,
            caps_responde: r,
            ..Como::default()
        };
        if t == AndroidDeAntes {
            // Si las tenia de una version nueva, se le van al reescribir.
            let mut l = self.tab.leer_mensajes();
            for m in &mut l {
                if let Json::Objeto(o) = m {
                    o.quitar("propiedades");
                }
            }
            self.tab.escribir_mensajes(&l).unwrap();
        }
        crate::fusion::POR_PARRAFOS.set(!dirige_tel && t == AndroidDeAntes);
        // El PC de antes hace lo suyo de verdad.
        let como_es = match t {
            PcDeAntes => crate::para_el_par::Como::PcDeAntes,
            _ => crate::para_el_par::Como::Este,
        };
        crate::para_el_par::COMO_OTRO
            .lock()
            .unwrap()
            .insert(self.tab.raiz().parent().unwrap().to_path_buf(), como_es);
        let h = self.vuelta_de(de, a, como).unwrap().hecho;
        crate::fusion::POR_PARRAFOS.set(false);
        if t == AndroidDeAntes {
            for m in self.tab.leer_mensajes() {
                assert_eq!(props(&self.tab, id_de(&m)), None, "no se le mandan");
            }
        }
        h
    }

    fn se_ven(&self, t: Tableta) {
        self.va(true, t);
        self.va(false, t);
    }

    /// Ya no hay nada que mover, dirija quien dirija.
    fn quieto(&self, t: Tableta) {
        for dirige in [true, false] {
            let h = self.va(dirige, t);
            assert_eq!(
                (h.traidos, h.enviados, h.fusionados),
                (0, 0, 0),
                "{t:?} {dirige}"
            );
        }
    }
}

fn id_de(m: &Json) -> &str {
    kotlin::cadena(m, "id").unwrap()
}

fn uno(d: &DiscoAndroid, id: &str) -> Option<Json> {
    d.leer_mensajes().into_iter().find(|m| id_de(m) == id)
}

fn texto(d: &DiscoAndroid, id: &str) -> String {
    let m = uno(d, id).unwrap_or_else(|| panic!("no esta {id}"));
    kotlin::cadena(&m, "texto").unwrap().to_string()
}

fn props(d: &DiscoAndroid, id: &str) -> Option<String> {
    bases1::propiedades(&uno(d, id)?).map(Json::a_texto)
}

fn cambiar(d: &DiscoAndroid, id: &str, cambio: impl Fn(&mut crate::canonico::Objeto)) {
    let mut l = d.leer_mensajes();
    if let Some(Json::Objeto(o)) = l.iter_mut().find(|m| id_de(m) == id) {
        cambio(o);
    }
    d.escribir_mensajes(&l).unwrap();
}

fn poner_props(d: &DiscoAndroid, id: &str, t: &str) {
    cambiar(d, id, |o| {
        o.poner("propiedades", Json::analizar(t).unwrap())
    });
}

fn quitar_props(d: &DiscoAndroid, id: &str) {
    cambiar(d, id, |o| {
        o.quitar("propiedades");
    });
}

fn fila(registros: &[&str]) -> String {
    let cab = r#"{"base":"BASE000001","doc":"fila","formato":1,"k":"cab"}"#;
    [&[cab], registros].concat().join("\n")
}

fn celda(id: &str, v: &str) -> String {
    format!(r#"{{"id":"{id}","k":"x","v":"{v}"}}"#)
}

fn basedatos(extra: &str) -> String {
    format!(
        "{{\"doc\":\"basedatos\"{extra},\"formato\":1,\"k\":\"cab\",\"nombre\":\"Planos\"}}\n\
         {{\"id\":\"tit001\",\"k\":\"p\",\"nombre\":\"Nombre\",\"o\":\"V\",\"tipo\":\"titulo\"}}"
    )
}

fn documento(p: &Par, d: &DiscoAndroid, id: &str, que: &str, t: &str) {
    mensaje(
        d,
        &p.reloj,
        Nuevo {
            clase: "MINIAPP",
            miniapp: Some(que),
            proyecto: Some(COL),
            ..nota(id, t)
        },
    );
}

/// Una base con dos filas y una nota, en el telefono.
fn sembrar(etiqueta: &str, extra: &str) -> Par {
    let p = montar(etiqueta);
    p.emparejar();
    proyecto(&p.tel, COL, "Planos");
    documento(&p, &p.tel, "base", "basedatos", &basedatos(extra));
    documento(&p, &p.tel, "f1", "fila", &fila(&[TITULO]));
    documento(&p, &p.tel, "f2", "fila", &fila(&[TITULO]));
    let n = nota("n1", "uno\ndos\ntres");
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            proyecto: Some(COL),
            ..n
        },
    );
    p
}

#[test]
fn con_bases1_la_misma_fila_se_junta_celda_a_celda_y_las_propiedades_viajan() {
    for dirige in [true, false] {
        let p = sembrar(&format!("junta{dirige}"), "");
        poner_props(&p.tel, "n1", PROPS);
        p.va(dirige, Nueva);
        assert_eq!(props(&p.tab, "n1").as_deref(), Some(PROPS));
        retocar(&p.tel, "f1", &fila(&[&celda("num001", "3"), TITULO]));
        retocar(&p.tab, "f1", &fila(&[&celda("tit001", "E-102")]));
        // Y una fila borrada aqui y otra nueva alli.
        let uid = kotlin::unico(&uno(&p.tel, "f2").unwrap());
        crate::borrados::borrar_mensaje(&p.tel, COL, &uid, p.reloj.tic()).unwrap();
        documento(&p, &p.tab, "f3", "fila", &fila(&[TITULO]));
        p.va(dirige, Nueva);
        for d in [&p.tel, &p.tab] {
            let t = fila(&[&celda("num001", "3"), &celda("tit001", "E-102")]);
            assert_eq!(texto(d, "f1"), t);
            assert!(uno(d, "f2").is_none() && uno(d, "f3").is_some());
        }
        // Quitar las propiedades, entre dos con `bases1`, es quitarlas.
        quitar_props(&p.tab, "n1");
        p.va(dirige, Nueva);
        assert_eq!(props(&p.tel, "n1"), None);
        p.quieto(Nueva);
    }
}

#[test]
fn quien_no_conoce_las_propiedades_ni_las_recibe_ni_las_borra() {
    for dirige in [true, false] {
        let p = sembrar(&format!("no-conoce{dirige}"), "");
        poner_props(&p.tel, "n1", PROPS);
        p.va(dirige, AndroidDeAntes);
        p.quieto(AndroidDeAntes);
        // Cambiado en los dos: por parrafos y desde lo acordado (I2).
        retocar(&p.tel, "n1", "UNO\ndos\ntres");
        retocar(&p.tab, "n1", "uno\ndos\nTRES");
        p.va(dirige, AndroidDeAntes);
        for d in [&p.tel, &p.tab] {
            assert_eq!(texto(d, "n1"), "UNO\ndos\nTRES");
        }
        // Y solo alli: llega el texto y las de aqui siguen.
        retocar(&p.tab, "n1", "de alli");
        p.va(dirige, AndroidDeAntes);
        assert_eq!(texto(&p.tel, "n1"), "de alli");
        assert_eq!(props(&p.tel, "n1").as_deref(), Some(PROPS));
        p.quieto(AndroidDeAntes);
    }
}

/// El PC de antes las conserva, pero no se le mandan; las que ponga el se
/// suman a las de aqui, y al actualizarse le llegan todas.
#[test]
fn con_el_pc_de_antes_no_se_pierde_ninguna_y_al_actualizarse_las_tiene_todas() {
    for dirige in [true, false] {
        let p = sembrar(&format!("pc-de-antes{dirige}"), "");
        poner_props(&p.tel, "n1", PROPS);
        p.va(dirige, PcDeAntes);
        assert_eq!(props(&p.tab, "n1"), None);
        assert_eq!(props(&p.tel, "n1").as_deref(), Some(PROPS));
        p.quieto(PcDeAntes);
        poner_props(&p.tab, "n1", r#"{"BASE000001":{"num001":7,"sel001":"o2"}}"#);
        p.se_ven(PcDeAntes);
        let todas = r#"{"BASE000001":{"num001":7,"sel001":"o2","est001":"rev"}}"#;
        assert_eq!(props(&p.tel, "n1").as_deref(), Some(todas));
        retocar(&p.tab, "n1", "de alli");
        p.se_ven(PcDeAntes);
        assert_eq!(texto(&p.tel, "n1"), "de alli");
        assert_eq!(props(&p.tel, "n1").as_deref(), Some(todas));
        p.quieto(PcDeAntes);
        p.se_ven(Nueva);
        for d in [&p.tel, &p.tab] {
            assert_eq!(props(d, "n1").as_deref(), Some(todas));
        }
        p.quieto(Nueva);
    }
}

#[test]
fn las_propiedades_del_proyecto_siguen_las_mismas_reglas() {
    let suyas = |d: &DiscoAndroid| {
        let p = d.proyecto_portatil(COL).unwrap().unwrap();
        bases1::propiedades(&p).map(Json::a_texto)
    };
    let pone = |d: &DiscoAndroid, t: Option<&str>| {
        let mut l = d.leer_proyectos();
        for p in l.iter_mut().filter(|p| id_de(p) == COL) {
            if let Json::Objeto(o) = p {
                match t {
                    Some(t) => o.poner("propiedades", Json::analizar(t).unwrap()),
                    None => {
                        o.quitar("propiedades");
                    }
                }
            }
        }
        d.escribir_proyectos(&l).unwrap();
    };
    for dirige in [true, false] {
        for t in [AndroidDeAntes, PcDeAntes, Nueva] {
            let p = sembrar(&format!("proyecto{dirige}{t:?}"), "");
            p.va(dirige, t);
            pone(&p.tel, Some(PROPS));
            p.va(dirige, t);
            let alli = (t == Nueva).then_some(PROPS);
            assert_eq!(suyas(&p.tab).as_deref(), alli, "{t:?}");
            p.quieto(t);
            if t == Nueva {
                continue;
            }
            // Alli se le van (un Android con `bases1` se las quita al PC).
            pone(&p.tab, None);
            p.se_ven(t);
            assert_eq!(suyas(&p.tab), None, "{t:?} {dirige}");
            assert_eq!(suyas(&p.tel).as_deref(), Some(PROPS), "{t:?} {dirige}");
            p.quieto(t);
            p.se_ven(Nueva);
            assert_eq!(suyas(&p.tab).as_deref(), Some(PROPS), "{t:?} {dirige}");
        }
    }
}

#[test]
fn lo_que_pierde_un_android_de_antes_al_juntar_por_parrafos_se_rescata() {
    let p = sembrar("rescate", "");
    p.va(false, AndroidDeAntes);
    let (de_tel, de_tab) = (celda("num001", "7"), celda("num002", "9"));
    retocar(&p.tel, "f1", &fila(&[&de_tel, TITULO]));
    retocar(&p.tab, "f1", &fila(&[&de_tab, TITULO]));
    p.va(false, AndroidDeAntes);
    let viejo = texto(&p.tab, "f1");
    assert!(!viejo.contains("num001"), "por parrafos se pierde: {viejo}");
    let todo = fila(&[&de_tel, &de_tab, TITULO]);
    assert_eq!(texto(&p.tel, "f1"), todo);
    // Otra vuelta suya, con lo suyo tocado otra vez antes de recibirlo (I1).
    retocar(&p.tab, "f1", &fila(&[&celda("num002", "10"), TITULO]));
    p.va(false, AndroidDeAntes);
    p.va(true, AndroidDeAntes);
    let todo = todo.replace("\"9\"", "\"10\"");
    assert_eq!(texto(&p.tel, "f1"), todo);
    assert_eq!(texto(&p.tab, "f1"), todo);
    // Lo que alli se quita a proposito no vuelve.
    retocar(&p.tab, "f1", &fila(&[TITULO]));
    p.va(false, AndroidDeAntes);
    assert_eq!(texto(&p.tel, "f1"), fila(&[TITULO]));
    p.quieto(AndroidDeAntes);
}

/// **La primera vez**: lo acordado viene de vueltas sin `bases1`, cada uno
/// cambio cosas desde entonces, y los dos se actualizan antes de verse.
#[test]
fn la_primera_vez_con_bases1_ni_duplica_ni_pierde_ni_devuelve_lo_borrado() {
    for antes in [PcDeAntes, AndroidDeAntes] {
        for dirige in [true, false] {
            for cambios in [true, false] {
                let p = sembrar(&format!("primera{antes:?}{dirige}{cambios}"), "");
                poner_props(&p.tel, "n1", PROPS);
                for id in ["f3", "f4", "f5"] {
                    documento(&p, &p.tel, id, "fila", &fila(&[TITULO, &celda("zzz", "z")]));
                }
                p.se_ven(antes);
                p.quieto(antes);
                let mut hay = vec!["base", "f1", "f2", "f3", "f4", "f5", "n1"];
                let borra = |d: &DiscoAndroid, id: &str| {
                    let uid = kotlin::unico(&uno(d, id).unwrap());
                    crate::borrados::borrar_mensaje(d, COL, &uid, p.reloj.tic()).unwrap();
                };
                if cambios {
                    // La misma fila en columnas distintas y una celda quitada.
                    retocar(&p.tel, "f1", &fila(&[&celda("a", "tel"), TITULO]));
                    retocar(&p.tab, "f1", &fila(&[&celda("b", "tab"), TITULO]));
                    retocar(&p.tab, "f3", &fila(&[TITULO]));
                    borra(&p.tel, "f2");
                    borra(&p.tab, "f4");
                    documento(&p, &p.tel, "t1", "fila", &fila(&[TITULO]));
                    documento(&p, &p.tab, "t2", "fila", &fila(&[TITULO]));
                    retocar(&p.tab, "n1", "uno\ndos\nTRES");
                    hay = vec!["base", "f1", "f3", "f5", "n1", "t1", "t2"];
                }
                // Tambien sin ningun cambio: lo quieto se mira una vez.
                p.va(dirige, Nueva);
                for d in [&p.tel, &p.tab] {
                    let l = d.leer_mensajes();
                    let mut ids: Vec<&str> = l.iter().map(id_de).collect();
                    ids.sort_unstable();
                    assert_eq!(ids, hay, "{antes:?} {dirige} {cambios}");
                    assert_eq!(props(d, "n1").as_deref(), Some(PROPS), "{antes:?} {dirige}");
                    if cambios {
                        let f1 = fila(&[&celda("a", "tel"), &celda("b", "tab"), TITULO]);
                        assert_eq!(texto(d, "f1"), f1);
                        assert_eq!(texto(d, "f3"), fila(&[TITULO]));
                        assert_eq!(texto(d, "n1"), "uno\ndos\nTRES");
                    }
                    assert!(crate::borrados::avisos(d).is_empty());
                }
                p.quieto(Nueva);
                assert!(Acuerdo::leer(&p.tel, "id-tab").vale(COL, true));
                // Uno vuelve a la version de antes y luego otra vez a esta.
                retocar(&p.tab, "f5", &fila(&[&celda("c", "tab"), TITULO]));
                p.se_ven(antes);
                assert!(Acuerdo::leer(&p.tel, "id-tab").vale(COL, false));
                assert_eq!(texto(&p.tel, "f5"), texto(&p.tab, "f5"));
                p.se_ven(Nueva);
                assert_eq!(props(&p.tel, "n1").as_deref(), Some(PROPS));
                p.quieto(Nueva);
            }
        }
    }
}

/// El PC de antes daba por acordado lo que mando aunque el otro no lo
/// guardara: con eso, al actualizarse los dos, su falta parecia un borrado.
#[test]
fn unas_propiedades_dadas_por_acordadas_que_el_otro_nunca_tuvo_no_se_borran() {
    for dirige in [true, false] {
        let p = sembrar(&format!("nunca-tuvo{dirige}"), "");
        poner_props(&p.tel, "n1", PROPS);
        p.se_ven(PcDeAntes);
        quitar_props(&p.tab, "n1");
        p.va(dirige, Nueva);
        p.se_ven(Nueva);
        for d in [&p.tel, &p.tab] {
            assert_eq!(props(d, "n1").as_deref(), Some(PROPS), "{dirige}");
        }
    }
}

const SOLO_LECTURA: &str = r#","propietario":"ap:id-tel","soloLectura":true"#;

#[test]
fn de_una_coleccion_de_solo_lectura_no_entra_lo_de_quien_no_puede_editar() {
    for dirige in [true, false] {
        let p = sembrar(&format!("lectura{dirige}"), SOLO_LECTURA);
        p.va(true, Nueva);
        let (fila_de_antes, base) = (texto(&p.tel, "f1"), texto(&p.tel, "base"));
        // Un programa cambiado: la aplicacion no deja.
        retocar(&p.tab, "f1", &fila(&[&celda("a", "a escondidas")]));
        documento(&p, &p.tab, "f9", "fila", &fila(&[TITULO]));
        let me_apunto = format!(r#","editores":["ap:id-tab"]{SOLO_LECTURA}"#);
        retocar(&p.tab, "base", &basedatos(&me_apunto));
        let uid = kotlin::unico(&uno(&p.tab, "f2").unwrap());
        crate::borrados::borrar_mensaje(&p.tab, COL, &uid, p.reloj.tic()).unwrap();
        proyecto(&p.tab, COL, "Mia");
        p.va(dirige, Nueva);
        p.va(!dirige, Nueva);
        assert_eq!(texto(&p.tel, "f1"), fila_de_antes);
        assert_eq!(texto(&p.tel, "base"), base);
        assert!(uno(&p.tel, "f9").is_none() && uno(&p.tel, "f2").is_some());
        let nombre = p.tel.proyecto_portatil(COL).unwrap().unwrap();
        assert_eq!(kotlin::cadena(&nombre, "nombre"), Some("Planos"));
        // Lo del propietario si le llega al lector.
        retocar(&p.tel, "n1", "Aviso");
        p.va(dirige, Nueva);
        assert_eq!(texto(&p.tab, "n1"), "Aviso");
        // Y borrarla entera no se la borra a nadie: vuelve.
        p.tab
            .borrar_chat(COL, "prueba", p.reloj.tic(), "id-tab")
            .unwrap();
        p.va(dirige, Nueva);
        p.va(!dirige, Nueva);
        for d in [&p.tel, &p.tab] {
            assert_eq!(texto(d, "f1"), fila_de_antes, "{dirige}");
        }
        // Si la borra el propietario, se va de los dos.
        p.tel
            .borrar_chat(COL, "prueba", p.reloj.tic(), "id-tel")
            .unwrap();
        p.va(dirige, Nueva);
        assert!(uno(&p.tab, "f1").is_none());
    }
}

#[test]
fn un_editor_cambia_filas_pero_no_se_da_mas_derechos() {
    for dirige in [true, false] {
        let editor = format!(r#","editores":["ap:id-tab"]{SOLO_LECTURA}"#);
        let p = sembrar(&format!("editor{dirige}"), &editor);
        p.va(true, Nueva);
        retocar(&p.tab, "f1", &fila(&[&celda("a", "del editor")]));
        retocar(
            &p.tab,
            "base",
            &basedatos(&editor).replace("Planos", "De obra"),
        );
        p.va(dirige, Nueva);
        assert!(texto(&p.tel, "f1").contains("del editor"));
        assert!(texto(&p.tel, "base").contains("De obra"));
        p.quieto(Nueva);
        // Un programa cambiado que se pone de propietario: no entra.
        let suya = editor.replace("id-tel", "id-tab");
        retocar(&p.tab, "base", &basedatos(&suya));
        p.se_ven(Nueva);
        let b = texto(&p.tel, "base");
        assert!(b.contains(r#""propietario":"ap:id-tel""#), "{b}");
    }
}

/// Lo archivado aqui contesta a quien no conoce las `propiedades` sin ellas,
/// como el las apunta: si no, veria cambios que no hay.
#[test]
fn lo_congelado_tambien_va_como_lo_ve_el_otro() {
    let p = sembrar("congelado", "");
    let sin = p.tel.apuntes(COL).unwrap();
    poner_props(&p.tel, "n1", PROPS);
    let entero = p.tel.apuntes(COL).unwrap();
    let como_lo_ve = |t: Tableta| {
        let sabe = t.sabe().iter().map(|s| s.to_string()).collect();
        crate::para_el_par::ParaElPar::de(&p.tel, "id-tab", COL, &sabe)
            .corregir(entero.clone(), || p.tel.mensajes_por_clave(COL))
            .unwrap()
    };
    assert_eq!(como_lo_ve(Nueva), entero);
    assert_eq!(como_lo_ve(PcDeAntes), sin);
    assert_eq!(como_lo_ve(AndroidDeAntes), sin);
    assert_ne!(entero, sin);
}
