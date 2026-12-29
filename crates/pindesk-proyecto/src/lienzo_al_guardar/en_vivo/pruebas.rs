use super::super::{Antes, guardar};
use super::*;
use pindesk_motor2d::Figura;
use serde_json::json;
use std::path::PathBuf;

struct Editor {
    raiz: PathBuf,
    ruta: PathBuf,
    comun: EnComun,
    escena: Escena,
}

impl Drop for Editor {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.raiz);
    }
}

fn figura(id: &str, x: i64, version: i64) -> Value {
    json!({"id": id, "type": "rectangle", "x": x, "y": 0, "width": 10, "height": 10,
           "version": version, "versionNonce": 1, "updated": version, "seed": 1})
}

fn lienzo(figuras: &[Value]) -> Value {
    json!({"type": "excalidraw", "elements": figuras, "files": {}})
}

/// Abre un lienzo con `figuras`, como el editor.
fn abrir(etiqueta: &str, figuras: &[Value]) -> Editor {
    let raiz = std::env::temp_dir().join(format!("pindesk-vivo-{etiqueta}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    let ruta = crate::almacen::lienzo(&raiz, "p1", "d1");
    std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
    std::fs::write(&ruta, lienzo(figuras).to_string()).unwrap();
    let l = Arc::new(excalidraw::leer(&std::fs::read_to_string(&ruta).unwrap()).unwrap());
    let escena = a_escena(&l);
    let comun = EnComun::al_abrir(sello_de(&ruta), l);
    Editor {
        raiz,
        ruta,
        comun,
        escena,
    }
}

impl Editor {
    /// El otro aparato deja `v`, y llega.
    fn llega(&mut self, v: Value) -> bool {
        std::fs::write(&self.ruta, v.to_string()).unwrap();
        let t = traer(&self.raiz, &self.ruta, &self.comun, &self.escena).expect("se junta");
        self.comun = t.comun;
        self.escena = t.escena;
        t.cambia
    }

    fn numero(&self, id: &str) -> u64 {
        self.escena
            .elementos
            .iter()
            .find(|e| e.extras.id_de_fichero.as_deref() == Some(id))
            .unwrap_or_else(|| panic!("falta {id}"))
            .id
    }

    fn mover(&mut self, n: u64, x: f32) {
        self.escena.abrir_paso();
        self.escena.apuntar_edicion(n);
        let e = self.escena.buscar_mut(n).unwrap();
        e.x = x;
        e.tocar();
        self.escena.cerrar_paso();
    }

    /// Los ids a la vista en la escena, de abajo arriba.
    fn se_ve(&self) -> Vec<String> {
        self.escena
            .visibles()
            .map(|e| e.extras.id_de_fichero.clone().unwrap())
            .collect()
    }

    /// Cierra el editor, como `guardar_hoja_dibujada`; lo que queda a la
    /// vista: id y x.
    fn cerrar(&self) -> Vec<(String, f64)> {
        let mio = escribir(&con_escena(
            &self.comun.lienzo,
            &self.comun.para_escribir(&self.escena),
        ));
        guardar(
            Some(&self.raiz),
            &self.ruta,
            &Antes {
                sello: self.comun.sello,
                texto: &|| Some(escribir(&self.comun.lienzo)),
            },
            &mio,
        )
        .unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&self.ruta).unwrap()).unwrap();
        v["elements"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["isDeleted"] != true)
            .map(|f| (f["id"].as_str().unwrap().into(), f["x"].as_f64().unwrap()))
            .collect()
    }
}

fn elipse(x: f32) -> Elemento {
    Elemento {
        figura: Figura::Elipse,
        x,
        ancho: 5.0,
        alto: 5.0,
        ..Elemento::default()
    }
}

#[test]
fn lo_del_otro_se_ve_y_lo_de_aqui_sigue_con_su_numero_y_su_deshacer() {
    let mut e = abrir("ve", &[figura("A", 0, 1), figura("B", 50, 1)]);
    let mia = e.escena.anadir(elipse(200.0));
    e.mover(1, 500.0);
    // El otro pone C entre A y B, y mueve B.
    assert!(e.llega(lienzo(&[
        figura("A", 0, 1),
        figura("C", 9, 1),
        figura("B", 77, 2)
    ])));
    assert_eq!(e.escena.buscar(1).unwrap().x, 500.0, "A, como la deje");
    assert_eq!(
        e.escena.buscar(2).unwrap().x,
        77.0,
        "B, como la dejo el otro"
    );
    assert_eq!(e.escena.buscar(mia).unwrap().x, 200.0);
    let c = e.numero("C");
    assert!(![1, 2, mia].contains(&c));
    let ve = e.se_ve();
    assert_eq!(ve[..3], ["A", "C", "B"], "cada una en su altura");
    assert_eq!(ve.len(), 4);
    // Deshacer lo de aqui: A vuelve, y lo del otro sigue.
    assert!(e.escena.deshacer());
    assert_eq!(e.escena.buscar(1).unwrap().x, 0.0);
    assert!(e.escena.rehacer());
    let queda = e.cerrar();
    assert_eq!(queda.len(), 4, "{queda:?}");
    for esperado in [("A", 500.0), ("B", 77.0), ("C", 9.0)] {
        assert!(
            queda.contains(&(esperado.0.into(), esperado.1)),
            "{queda:?}"
        );
    }
}

#[test]
fn llega_dos_veces_y_al_cerrar_no_se_repite_ni_se_cruza_nada() {
    let mut e = abrir("dos", &[figura("A", 0, 1), figura("B", 50, 1)]);
    e.llega(lienzo(&[
        figura("C", 9, 1),
        figura("A", 0, 1),
        figura("B", 50, 1),
    ]));
    let (a, b, c) = (e.numero("A"), e.numero("B"), e.numero("C"));
    e.mover(b, 60.0);
    e.llega(lienzo(&[
        figura("D", 1, 1),
        figura("C", 10, 2),
        figura("A", 0, 1),
        figura("B", 50, 1),
    ]));
    assert_eq!((a, b, c), (e.numero("A"), e.numero("B"), e.numero("C")));
    e.mover(e.numero("D"), 2.0);
    let mut queda = e.cerrar();
    queda.sort_by(|a, b| a.0.cmp(&b.0));
    let n = |s: &str, x| (s.to_string(), x);
    assert_eq!(
        queda,
        [n("A", 0.0), n("B", 60.0), n("C", 10.0), n("D", 2.0)]
    );
}

#[test]
fn lo_que_el_otro_borra_se_va_y_lo_que_yo_cambie_se_queda() {
    let mut e = abrir(
        "borra",
        &[figura("A", 0, 1), figura("B", 50, 1), figura("C", 90, 1)],
    );
    e.mover(2, 51.0);
    e.mover(3, 91.0);
    // C, con lapida; A, sin ella; B, borrada tambien, pero yo la movi.
    let mut b = figura("B", 50, 2);
    b["isDeleted"] = true.into();
    assert!(e.llega(lienzo(&[b, figura("C", 90, 1)])));
    assert_eq!(e.se_ve(), ["B", "C"]);
    // Deshacer lo de B y C no trae a A de vuelta.
    while e.escena.deshacer() && e.escena.pasos_en_historial().1 < 2 {}
    assert!(!e.se_ve().contains(&"A".to_string()));
}

#[test]
fn deshacer_lo_mio_no_se_lleva_lo_del_otro_en_la_misma_figura() {
    let mut e = abrir("misma", &[figura("A", 0, 1)]);
    e.mover(1, 30.0);
    let mut a = figura("A", 0, 2);
    a["height"] = 99.into();
    assert!(e.llega(lienzo(&[a])));
    let f = e.escena.buscar(1).unwrap();
    assert_eq!((f.x, f.alto), (30.0, 99.0), "lo de los dos");
    assert!(e.escena.deshacer());
    let f = e.escena.buscar(1).unwrap();
    assert_eq!((f.x, f.alto), (0.0, 99.0), "solo se deshace lo mio");
}

#[test]
fn sin_nada_nuevo_no_hay_nada_y_un_fichero_a_medias_se_deja() {
    let e = abrir("nada", &[figura("A", 0, 1)]);
    assert!(traer(&e.raiz, &e.ruta, &e.comun, &e.escena).is_none());
    std::fs::write(&e.ruta, "{\"elements\": [").unwrap();
    assert!(traer(&e.raiz, &e.ruta, &e.comun, &e.escena).is_none());
}

#[test]
fn una_foto_recien_pegada_que_aun_no_se_escribe_no_desaparece() {
    let mut e = abrir("foto", &[figura("A", 0, 1)]);
    let foto = e.escena.anadir(Elemento {
        figura: Figura::Imagen { id_objeto: 12345 },
        ..elipse(5.0)
    });
    e.llega(lienzo(&[figura("A", 0, 1), figura("B", 7, 1)]));
    assert!(e.escena.buscar(foto).is_some_and(|f| !f.borrado));
    assert_eq!(e.se_ve().len(), 3);
}

#[test]
fn deshacer_un_cambio_de_orden_no_tira_lo_que_llego_despues() {
    let mut e = abrir("orden", &[figura("A", 0, 1), figura("B", 50, 1)]);
    e.escena.abrir_paso();
    e.escena.apuntar_reordenamiento();
    e.escena.traer_al_frente(1);
    e.escena.cerrar_paso();
    e.llega(lienzo(&[
        figura("A", 0, 1),
        figura("B", 50, 1),
        figura("C", 9, 1),
    ]));
    assert!(e.escena.deshacer());
    assert!(e.se_ve().contains(&"C".to_string()), "{:?}", e.se_ve());
}

#[test]
fn el_papel_que_cambio_el_otro_tambien_llega() {
    let mut e = abrir("papel", &[figura("A", 0, 1)]);
    let mut v = lienzo(&[figura("A", 0, 1)]);
    v["backgroundColor"] = "#121212".into();
    assert!(e.llega(v));
    assert!(pindesk_motor2d::escena::es_papel_de_noche(e.escena.fondo));
}
