//! **Borrar mensajes: o todo, o nada** (25-dic-2026). Con la papelera sin
//! poder escribirse (disco lleno, sin permiso), el chat y sus archivos se
//! quedan como estaban: antes el adjunto se borraba del disco igual.

use std::collections::BTreeSet;
use std::path::PathBuf;

use pindesk_proyecto::almacen::{self, Ficha, Indice};
use pindesk_proyecto::cuaderno::{Cuaderno, Mensaje};
use pindesk_proyecto::vista::{self, DiscoPc};
use pindesk_sincro::disco::Disco;

const AHORA: i64 = 1_798_000_000_000;

struct Pc {
    raiz: PathBuf,
    ficha: Ficha,
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.raiz);
    }
}

fn foto(id: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id, "cuando": AHORA - 1000, "clase": "IMAGEN", "nombre": format!("{id}.png"),
        "ruta": format!("pixpin:files/guardados/{id}.png"), "uid": format!("uid{id}")
    })
}

fn pc(que: &str) -> Pc {
    let raiz = std::env::temp_dir().join(format!("pindesk-borrar-{que}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    let ficha = Ficha::nueva("Obra", AHORA, "PC");
    let mut i = Indice::leer(&raiz);
    i.proyectos.push(ficha.clone());
    i.guardar(&raiz).unwrap();
    let p = Pc { raiz, ficha };
    let texto: String = ["a", "b", "c"]
        .iter()
        .map(|id| foto(id).to_string() + "\n")
        .collect();
    std::fs::create_dir_all(p.carpeta()).unwrap();
    std::fs::write(p.carpeta().join("guardados.jsonl"), texto).unwrap();
    for id in ["a", "b", "c"] {
        let f = p.archivo(id);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, id).unwrap();
    }
    p
}

impl Pc {
    fn carpeta(&self) -> PathBuf {
        almacen::carpeta(&self.raiz, &self.ficha.id)
    }
    fn archivo(&self, id: &str) -> PathBuf {
        let ruta = format!("pixpin:files/guardados/{id}.png");
        vista::ruta_real(&self.raiz, &self.ficha.id, &ruta).expect("tiene sitio")
    }
    fn mensajes(&self) -> Vec<Mensaje> {
        Cuaderno::leer_de(&self.carpeta()).unwrap().mensajes
    }
    fn ids(&self) -> Vec<String> {
        self.mensajes().into_iter().map(|m| m.id).collect()
    }
    fn papelera(&self) -> PathBuf {
        self.raiz.join("papelera").join("mensajes")
    }
    fn borrar(&self, ids: &[&str]) -> std::io::Result<vista::Borrado> {
        let ids: BTreeSet<String> = ids.iter().map(|i| i.to_string()).collect();
        vista::borrar_del_chat(&self.raiz, &self.ficha.id, &ids, AHORA)
    }
    fn marcas(&self) -> usize {
        DiscoPc::nuevo(&self.raiz).marcas().len()
    }
}

#[test]
fn lo_borrado_va_a_la_papelera_con_su_archivo_y_se_puede_deshacer() {
    let p = pc("bien");
    let van: Vec<Mensaje> = p.mensajes().into_iter().filter(|m| m.id == "a").collect();
    let hecho = p.borrar(&["a"]).unwrap();
    assert!(hecho.con_papelera && hecho.sin_marca.is_none());
    assert_eq!(hecho.quitados.len(), 1);
    assert_eq!(p.ids(), ["b", "c"]);
    assert!(!p.archivo("a").exists(), "se fue a la papelera");
    assert_eq!(p.marcas(), 1);
    assert!(vista::deshacer_borrado(&p.raiz, &p.ficha.id, &van, &[], AHORA + 1).unwrap());
    assert_eq!(p.mensajes().len(), 3);
    assert_eq!(std::fs::read(p.archivo("a")).unwrap(), b"a");
    assert_eq!(p.marcas(), 0, "sin marca: no se borra en el movil");
}

#[test]
fn si_la_papelera_falla_no_se_borra_nada() {
    let p = pc("falla");
    // La papelera no se puede crear: en su sitio hay un archivo.
    std::fs::create_dir_all(p.papelera().parent().unwrap()).unwrap();
    std::fs::write(p.papelera(), "x").unwrap();
    assert!(p.borrar(&["a", "b"]).is_err());
    assert_eq!(p.ids(), ["a", "b", "c"]);
    for id in ["a", "b", "c"] {
        assert_eq!(std::fs::read(p.archivo(id)).unwrap(), id.as_bytes());
    }
    assert_eq!(p.marcas(), 0);
    std::fs::remove_file(p.papelera()).unwrap();
    assert_eq!(p.borrar(&["a", "b"]).unwrap().quitados.len(), 2);
    assert_eq!(p.ids(), ["c"]);
}

#[test]
fn si_falla_a_medias_lo_ya_metido_vuelve_a_su_sitio() {
    let p = pc("medias");
    // La ficha del segundo no se puede escribir: su sitio es una carpeta.
    p.borrar(&["b"]).unwrap();
    let ficha = std::fs::read_dir(p.papelera())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|f| f.is_file())
        .expect("la ficha de b");
    let van: Vec<Mensaje> = vec![serde_json::from_value(foto("b")).unwrap()];
    assert!(vista::deshacer_borrado(&p.raiz, &p.ficha.id, &van, &[], AHORA + 1).unwrap());
    std::fs::create_dir_all(ficha.join("ocupado")).unwrap();
    assert!(p.borrar(&["a", "b"]).is_err());
    assert_eq!(p.mensajes().len(), 3);
    for id in ["a", "b", "c"] {
        assert_eq!(std::fs::read(p.archivo(id)).unwrap(), id.as_bytes(), "{id}");
    }
    assert_eq!(p.marcas(), 0);
}

#[test]
fn borrar_lo_que_ya_no_esta_no_toca_los_archivos() {
    let p = pc("ya-no");
    let hecho = p.borrar(&["z"]).unwrap();
    assert!(hecho.quitados.is_empty());
    assert!(hecho.con_papelera, "quien llama no borra archivos");
    assert_eq!(p.mensajes().len(), 3);
}
