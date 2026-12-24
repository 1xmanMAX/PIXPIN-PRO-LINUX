//! **«Ponerme al dia con este lienzo»**: solo ese archivo, y lo acordado bien
//! apuntado en los dos lados ([`crate::al_dia`]).

use super::*;
use crate::al_dia;
use crate::para_el_par::Acuerdo;

const REL: &str = "pins/draw/d1.excalidraw.gz";

/// Los trazos `ids` del lienzo; con `foto`, nombra ese archivo.
fn trazos(d: &DiscoAndroid, ids: &[&str], foto: Option<&str>) {
    let elementos: Vec<_> = ids
        .iter()
        .map(|i| json!({"id": i, "type": "text", "text": i, "version": 1, "versionNonce": 1}))
        .collect();
    let files = foto.map_or(
        json!({}),
        |r| json!({"f1": {"id": "f1", "ruta": d.absoluta(r)}}),
    );
    let f = d.raiz().join(REL);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    let mut e = flate2::write::GzEncoder::new(
        std::fs::File::create(&f).unwrap(),
        flate2::Compression::default(),
    );
    e.write_all(
        json!({"elements": elementos, "files": files})
            .to_string()
            .as_bytes(),
    )
    .unwrap();
    e.finish().unwrap();
    d.diario().archivo(REL);
}

fn hay(d: &DiscoAndroid) -> Vec<String> {
    let v: serde_json::Value = serde_json::from_str(&d.texto_de("p1", REL).unwrap()).unwrap();
    let l = v["elements"].as_array().unwrap();
    let mut l: Vec<String> = l
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_string())
        .collect();
    l.sort();
    l
}

impl Par {
    fn ponerse_al_dia(&self, dirige_tel: bool, como: Como<'_>) -> bool {
        let (a, b) = if dirige_tel {
            (&self.tel, &self.tab)
        } else {
            (&self.tab, &self.tel)
        };
        conectado(a, b, false, None, &self.reloj, como, |s| {
            al_dia::traer(s, "p1", REL, self.reloj.ahora(), &mut Hecho::default())
        })
        .unwrap()
    }
}

fn con_lienzo(etiqueta: &str) -> Par {
    let p = montar(etiqueta);
    p.emparejar();
    proyecto(&p.tel, "p1", "Obra");
    trazos(&p.tel, &["a", "b"], None);
    let n = Nuevo {
        clase: "DIBUJO",
        referencia: Some("d1"),
        proyecto: Some("p1"),
        ..nota("m1", "")
    };
    mensaje(&p.tel, &p.reloj, n);
    let n = nota("n1", "nota");
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            proyecto: Some("p1"),
            ..n
        },
    );
    p.vuelta();
    p
}

#[test]
fn solo_viaja_el_lienzo_y_un_trazo_borrado_no_vuelve() {
    for dirige_tel in [true, false] {
        let p = con_lienzo(&format!("un-lienzo{dirige_tel}"));
        // Uno borra un trazo y el otro anade; y una nota que no debe viajar.
        trazos(&p.tel, &["a"], None);
        trazos(&p.tab, &["a", "b", "c"], None);
        retocar(&p.tel, "n1", "cambiada");
        let v = conectado(
            &p.tel,
            &p.tab,
            false,
            None,
            &p.reloj,
            Como::default(),
            |s| al_dia::mirar(s, "p1", REL),
        );
        let suya = v.unwrap().unwrap();
        assert_ne!(
            Some(suya.resumen),
            al_dia::de_aqui(&p.tel, "p1", REL).map(|v| v.resumen)
        );
        assert!(p.ponerse_al_dia(dirige_tel, Como::default()));
        for d in [&p.tel, &p.tab] {
            assert_eq!(hay(d), ["a", "c"]);
        }
        let texto = |d: &DiscoAndroid| {
            let l = d.leer_mensajes();
            let m = l.iter().find(|m| kotlin::cadena(m, "id") == Some("n1"));
            kotlin::cadena(m.unwrap(), "texto").unwrap().to_string()
        };
        assert_eq!(texto(&p.tab), "nota", "solo el lienzo");
        // Otra vez no trae nada.
        assert!(!p.ponerse_al_dia(dirige_tel, Como::default()));
        // Y sobre lo acordado: se borra «c» en uno, y la vuelta entera no lo
        // devuelve ni devuelve «b».
        trazos(&p.tel, &["a", "e"], None);
        p.vuelta_de(&p.tab, &p.tel, Como::default()).unwrap();
        for d in [&p.tel, &p.tab] {
            assert_eq!(hay(d), ["a", "e"], "{dirige_tel}");
            assert_eq!(texto(d), "cambiada");
        }
        let v = p.vuelta();
        assert_eq!(
            (v.hecho.archivos, v.hecho.enviados, v.hecho.traidos),
            (0, 0, 0)
        );
    }
}

/// Traerse un lienzo no es haber mirado el chat: la primera vuelta con
/// `bases1` sigue siendo la primera.
#[test]
fn un_lienzo_suelto_no_cuenta_como_la_primera_vuelta_con_bases1() {
    let p = con_lienzo("lienzo-y-bases1");
    let sin: Vec<&str> = crate::CAPACIDADES
        .into_iter()
        .filter(|c| *c != crate::bases1::CAPACIDAD)
        .collect();
    let de_antes = Como {
        caps_responde: &sin,
        ..Como::default()
    };
    p.vuelta_de(&p.tel, &p.tab, de_antes).unwrap();
    trazos(&p.tab, &["a", "b", "c"], None);
    assert!(p.ponerse_al_dia(true, Como::default()));
    for (d, otro) in [(&p.tel, "id-tab"), (&p.tab, "id-tel")] {
        assert!(Acuerdo::leer(d, otro).vale("p1", false), "{otro}");
    }
    p.vuelta();
    assert!(Acuerdo::leer(&p.tab, "id-tel").vale("p1", true));
}

#[test]
fn con_el_lienzo_llegan_las_imagenes_que_nombra() {
    let p = con_lienzo("lienzo-con-foto");
    let foto = "guardados/foto1.png";
    let bytes = binario(&p.tab, foto, 5_000, 3);
    trazos(&p.tab, &["a", "b", "f"], Some(foto));
    assert!(p.ponerse_al_dia(true, Como::default()));
    assert_eq!(std::fs::read(p.tel.raiz().join(foto)).unwrap(), bytes);
}
