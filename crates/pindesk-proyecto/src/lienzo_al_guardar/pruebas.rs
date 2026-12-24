use std::time::Duration;

use super::*;
use pindesk_motor2d::excalidraw::{self, a_escena, con_escena};
use pindesk_motor2d::{Elemento, Figura};
use serde_json::json;

/// Una carpeta de datos con el lienzo `d1`.
struct Caso {
    raiz: PathBuf,
    ruta: PathBuf,
}

impl Drop for Caso {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.raiz);
    }
}

fn figura(id: &str, x: i64) -> Value {
    json!({"id": id, "type": "rectangle", "x": x, "y": 0, "width": 10, "height": 10,
           "version": 1, "versionNonce": 1, "updated": 1, "seed": 1})
}

fn caso(etiqueta: &str, figuras: Vec<Value>) -> Caso {
    let raiz =
        std::env::temp_dir().join(format!("pindesk-guardar-{etiqueta}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    let ruta = crate::almacen::lienzo(&raiz, "p1", "d1");
    std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
    let c = Caso { raiz, ruta };
    c.llega(json!({"type": "excalidraw", "elements": figuras, "files": {}}));
    c
}

impl Caso {
    /// Lo que escribe otro (la sincronizacion, el asistente).
    fn llega(&self, v: Value) {
        std::fs::write(&self.ruta, serde_json::to_string(&v).unwrap()).unwrap();
    }

    fn disco(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(&self.ruta).unwrap()).unwrap()
    }

    /// Las figuras a la vista, en orden.
    fn quedan(&self) -> Vec<String> {
        self.disco()["elements"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["isDeleted"] != true)
            .map(|f| f["id"].as_str().unwrap().to_string())
            .collect()
    }

    /// **Abrir, que pase algo fuera, editar y cerrar**, como el editor.
    fn abierto(
        &self,
        fuera: impl FnOnce(&Caso),
        editar: impl FnOnce(&mut pindesk_motor2d::Escena),
    ) -> Guardado {
        let sello = sello_de(&self.ruta);
        let lienzo = excalidraw::leer(&std::fs::read_to_string(&self.ruta).unwrap()).unwrap();
        let mut escena = a_escena(&lienzo);
        fuera(self);
        editar(&mut escena);
        guardar(
            Some(&self.raiz),
            &self.ruta,
            &Antes {
                sello,
                texto: &|| Some(excalidraw::escribir(&lienzo)),
            },
            &excalidraw::escribir(&con_escena(&lienzo, &escena)),
        )
        .unwrap()
    }
}

fn nueva(escena: &mut pindesk_motor2d::Escena, x: f32) {
    escena.anadir(Elemento {
        figura: Figura::Elipse,
        x,
        ancho: 5.0,
        alto: 5.0,
        ..Elemento::default()
    });
}

#[test]
fn lo_que_llega_con_el_lienzo_abierto_no_se_pisa_al_cerrar() {
    let c = caso("llega", vec![figura("A", 0), figura("B", 50)]);
    let g = c.abierto(
        // El movil anade C, mueve B y trae una foto.
        |c| {
            let mut b = figura("B", 77);
            b["version"] = 2.into();
            b["updated"] = 5.into();
            c.llega(
                json!({"type": "excalidraw", "elements": [figura("A", 0), b, figura("C", 9)],
                           "files": {"foto": {"id": "foto", "path": "imagenes/foto"}}}),
            );
        },
        // Y aqui se mueve A y se dibuja otra.
        |e| {
            e.buscar_mut(1).unwrap().x = 500.0;
            e.buscar_mut(1).unwrap().tocar();
            nueva(e, 200.0);
        },
    );
    assert_eq!(g, Guardado::Junto);
    let d = c.disco();
    let x = |id: &str| {
        d["elements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["id"] == id)
            .unwrap()["x"]
            .as_f64()
            .unwrap()
    };
    assert_eq!((x("A"), x("B"), x("C")), (500.0, 77.0, 9.0));
    assert_eq!(c.quedan().len(), 4);
    assert_eq!(d["files"]["foto"]["path"], "imagenes/foto");
}

#[test]
fn lo_borrado_a_proposito_se_queda_borrado_en_los_dos_sentidos() {
    let c = caso(
        "borrado",
        vec![figura("A", 0), figura("B", 50), figura("C", 99)],
    );
    c.abierto(
        // El movil quita B (alli desaparece del fichero).
        |c| c.llega(json!({"type": "excalidraw", "elements": [figura("A", 0), figura("C", 99)], "files": {}})),
        // Aqui se borra A y se dibuja una.
        |e| {
            e.borrar(1);
            nueva(e, 7.0);
        },
    );
    let q = c.quedan();
    assert!(q.contains(&"C".to_string()), "{q:?}");
    assert!(
        !q.contains(&"A".to_string()) && !q.contains(&"B".to_string()),
        "{q:?}"
    );
    assert_eq!(q.len(), 2);
}

#[test]
fn borrado_en_un_lado_y_cambiado_en_el_otro_no_se_pierde() {
    let c = caso("rescate", vec![figura("A", 0)]);
    c.abierto(
        |c| c.llega(json!({"elements": [], "files": {}})),
        |e| {
            e.buscar_mut(1).unwrap().x = 5.0;
            e.buscar_mut(1).unwrap().tocar();
        },
    );
    assert_eq!(c.quedan(), ["A"]);
}

#[test]
fn dos_equipos_que_dan_el_mismo_numero_a_dos_figuras_conservan_las_dos() {
    let c = caso("mismo-id", vec![figura("A", 0)]);
    let g = c.abierto(
        // El otro PC, con el mismo lienzo abierto: su figura nueva es tambien
        // la `pc2`, con un rotulo atado.
        |c| {
            let mut otra = figura("pc2", 900);
            otra["boundElements"] = json!([{"id": "pc3", "type": "text"}]);
            let mut rotulo = figura("pc3", 901);
            rotulo["type"] = "text".into();
            rotulo["text"] = "pc2".into();
            rotulo["containerId"] = "pc2".into();
            c.llega(json!({"elements": [figura("A", 0), otra, rotulo], "files": {}}));
        },
        |e| {
            nueva(e, 1.0);
            nueva(e, 2.0);
        },
    );
    assert_eq!(g, Guardado::Junto);
    let q = c.quedan();
    assert_eq!(q.len(), 5, "{q:?}");
    // Los suyos, con su nombre y atados; los de aqui, con otro.
    let d = c.disco();
    let r = d["elements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == "pc3")
        .unwrap();
    assert_eq!(
        (r["containerId"].as_str(), r["text"].as_str()),
        (Some("pc2"), Some("pc2"))
    );
}

#[test]
fn sin_cambios_de_fuera_se_escribe_tal_cual() {
    let c = caso("tal", vec![figura("A", 0)]);
    assert_eq!(c.abierto(|_| {}, |e| nueva(e, 3.0)), Guardado::Tal);
    // Tocado sin cambiar nada (otra fecha, otra sangria): tampoco se junta.
    let g = c.abierto(
        |c| {
            let v = c.disco();
            std::fs::write(&c.ruta, serde_json::to_string_pretty(&v).unwrap() + "\n\n").unwrap();
        },
        |e| nueva(e, 4.0),
    );
    assert_eq!(g, Guardado::Tal);
    assert_eq!(c.quedan().len(), 3);
}

#[test]
fn si_lo_del_disco_no_se_entiende_no_se_toca_y_lo_de_aqui_va_a_una_copia() {
    for roto in ["{a medias", "[]", r#"{"elements":[{"type":"line"}]}"#] {
        let c = caso("roto", vec![figura("A", 0)]);
        let g = c.abierto(
            |c| std::fs::write(&c.ruta, roto).unwrap(),
            |e| nueva(e, 3.0),
        );
        let Guardado::Aparte(copia) = g else {
            panic!("{g:?}")
        };
        assert_eq!(std::fs::read_to_string(&c.ruta).unwrap(), roto);
        let t = std::fs::read_to_string(&copia).unwrap();
        assert_eq!(excalidraw::leer(&t).unwrap().elementos().len(), 2);
        // Al lado (que no viaja: `tests/sincronizar_con_el_movil.rs`).
        assert_eq!(copia.parent().unwrap().parent(), c.ruta.parent());
    }
}

#[test]
fn los_clavos_de_los_dos_lados_quedan() {
    let l = |clavos: Value| json!({"elements": [figura("A", 0)], "alfileres": clavos}).to_string();
    let junto = juntar(
        Some(&l(json!([{"x": 1}, {"x": 2}]))),
        &l(json!([{"x": 1}, {"x": 2}, {"x": 3}])),
        &l(json!([{"x": 2}, {"x": 4}])),
    )
    .unwrap();
    let v: Value = serde_json::from_str(&junto).unwrap();
    assert_eq!(v["alfileres"], json!([{"x": 2}, {"x": 3}, {"x": 4}]));
}

#[test]
fn un_lienzo_que_no_estaba_y_llego_mientras_tanto_se_junta() {
    let c = caso("estreno", vec![figura("M", 0)]);
    let mio = json!({"elements": [figura("pc1", 5)]}).to_string();
    let g = guardar(
        None,
        &c.ruta,
        &Antes {
            sello: None,
            texto: &|| None,
        },
        &mio,
    )
    .unwrap();
    assert_eq!(g, Guardado::Junto);
    assert_eq!(c.quedan().len(), 2);
}

/// La vuelta en marcha tiene el turno: se guarda sin esperarla, y lo que ella
/// escriba despues con lo de antes se junta al acabar.
#[test]
fn lo_que_la_vuelta_pisa_se_junta_al_acabar() {
    let c = caso("vuelta", vec![figura("A", 0)]);
    let disco = DiscoPc::nuevo(&c.raiz);
    assert!(protocolo::ocupar(&disco));
    assert_eq!(c.abierto(|_| {}, |e| nueva(e, 3.0)), Guardado::Tal);
    assert_eq!(c.quedan().len(), 2);
    // Ella ya habia leido el de antes: escribe lo suyo encima.
    c.llega(json!({"elements": [figura("A", 0), figura("C", 9)], "files": {}}));
    assert!(repasar() >= 1, "todavia no");
    assert_eq!(c.quedan(), ["A", "C"]);
    protocolo::soltar(&disco);
    let t = std::time::Instant::now();
    while c.quedan().len() < 3 && t.elapsed() < Duration::from_secs(10) {
        repasar();
    }
    let q = c.quedan();
    assert_eq!(q.len(), 3, "{q:?}");
    assert!(q.contains(&"C".to_string()));
}

// ---- los croquis 3D

fn texto_croquis(ids: &[&str]) -> String {
    let t: Vec<String> = ids
        .iter()
        .map(|i| format!(r##"{{"id":"{i}","puntos":[],"color":"#1e1e1e","grosor":6.0}}"##))
        .collect();
    format!(r#"{{"trazos":[{}],"delFuturo":1.50}}"#, t.join(","))
}

fn en_croquis(c: &Caso, id: &str) -> PathBuf {
    let ruta = c.raiz.join(format!("croquis3d/{id}.croquis.gz"));
    std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
    ruta
}

fn trazos_de(ruta: &Path) -> Vec<String> {
    let v: Value =
        serde_json::from_str(&croquis::texto_de(&std::fs::read(ruta).unwrap()).unwrap()).unwrap();
    assert_eq!(v["delFuturo"], json!(1.5));
    v["trazos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap().to_string())
        .collect()
}

/// Como el de arriba, con un croquis: la vuelta en marcha no lo pierde.
#[test]
fn un_croquis_que_la_vuelta_pisa_se_junta_al_acabar() {
    let c = caso("vuelta-croquis", vec![]);
    let ruta = en_croquis(&c, "cr");
    let llega = |ids: &[&str]| {
        std::fs::write(&ruta, croquis::a_gz(&texto_croquis(ids)).unwrap()).unwrap();
    };
    llega(&["A", "B"]);
    let sello = sello_de(&ruta);
    let disco = DiscoPc::nuevo(&c.raiz);
    assert!(protocolo::ocupar(&disco));
    let antes = Antes {
        sello,
        texto: &|| Some(texto_croquis(&["A", "B"])),
    };
    let g = guardar(
        Some(&c.raiz),
        &ruta,
        &antes,
        &texto_croquis(&["A", "del-pc"]),
    );
    assert_eq!(g.unwrap(), Guardado::Tal);
    assert_eq!(trazos_de(&ruta), ["A", "del-pc"]);
    llega(&["A", "B", "del-movil"]);
    protocolo::soltar(&disco);
    let t = std::time::Instant::now();
    while trazos_de(&ruta).len() < 3 || trazos_de(&ruta).contains(&"B".into()) {
        assert!(t.elapsed() < Duration::from_secs(10));
        repasar();
    }
    let mut q = trazos_de(&ruta);
    q.sort();
    assert_eq!(q, ["A", "del-movil", "del-pc"]);
}

#[test]
fn un_croquis_estropeado_en_el_disco_no_se_toca_y_lo_de_aqui_va_a_una_copia() {
    let c = caso("croquis-roto", vec![]);
    let ruta = en_croquis(&c, "cr");
    std::fs::write(&ruta, b"\x1f\x8bmal").unwrap();
    let antes = Antes {
        sello: None,
        texto: &|| None,
    };
    let g = guardar(Some(&c.raiz), &ruta, &antes, &texto_croquis(&["A"])).unwrap();
    let Guardado::Aparte(copia) = g else {
        panic!("{g:?}")
    };
    assert_eq!(std::fs::read(&ruta).unwrap(), b"\x1f\x8bmal");
    assert!(copia.to_string_lossy().ends_with(".croquis.gz"));
    assert_eq!(trazos_de(&copia), ["A"]);
}

mod varios_guardados;
