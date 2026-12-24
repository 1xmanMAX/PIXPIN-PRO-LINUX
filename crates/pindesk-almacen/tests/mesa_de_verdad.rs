//! La Mesa sobre el almacen de verdad: una tarea que recibe su marcador al
//! ponerle un valor propio, lo de `mesa/sistema` y restaurar una fila.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use pindesk_almacen::colecciones::RepositorioDeBasesAlmacen;
use pindesk_almacen::lo_propio_que_viaja::{LoPropioQueViaja, SitioEnElAlmacen, carpeta_de_antes};
use pindesk_bases::fecha::{Dia, Hora};
use pindesk_bases::formulas::Ahora;
use pindesk_bases::historial::{Cambio, QueLePaso};
use pindesk_bases::interfaz::EstadoDeBase;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::RepositorioDeBases;
use pindesk_bases::servicios::{CambioEsquema, Operacion};
use pindesk_bases::sistema::{
    AlmacenDeLoPropio, BaseDelSistema, LoPropio, LoPropioEnDisco, PropsDelSistema,
    RepositorioConSistema, RepositorioDelSistema, TextosDelSistemaEs,
};
use pindesk_proyecto::almacen::{self, Ficha, Indice};
use pindesk_proyecto::cuaderno::{self, Clase, Cuaderno, Mensaje};

struct Raiz(PathBuf);

impl Drop for Raiz {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Un chat «obra» con una lista de tres tareas; la ultima, con marcador.
fn raiz(n: &str) -> Raiz {
    let d = std::env::temp_dir().join(format!("pindesk-mesa-{n}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let ficha = Ficha {
        id: "obra".into(),
        ..Ficha::nueva("Obra", 5, "PC01")
    };
    Indice::anadir(&d, ficha).unwrap();
    let lista = Mensaje {
        id: "l1".into(),
        uid: Some("Ul1".into()),
        cuando: 5,
        clase: Some(Clase::MiniApp),
        miniapp: Some(pindesk_proyecto::mini::TAREAS.into()),
        texto: "- [ ] Comprar pan #casa\n- [ ] Pedir hormigón\n- [ ] Pagar 🔗ab12".into(),
        ..Default::default()
    };
    cuaderno::anadir(&almacen::carpeta(&d, "obra"), &lista).unwrap();
    Raiz(d)
}

type Repo = RepositorioConSistema<RepositorioDeBasesAlmacen>;

fn abrir(r: &Raiz) -> Rc<RefCell<Repo>> {
    let raiz = &r.0;
    let a = pindesk_almacen::del_proceso(raiz);
    let mut t = 1_765_000_000_000;
    let reloj = move || {
        t += 1;
        t
    };
    let propio = RepositorioDeBasesAlmacen::new(raiz, a, "PC01", Box::new(reloj), 7);
    let sistema = RepositorioDelSistema::new(
        Box::new(pindesk_proyecto::colecciones::FuenteDelAlmacen::new(raiz)),
        Box::new(LoPropioQueViaja::new(
            SitioEnElAlmacen::new(raiz),
            [
                raiz.join("colecciones").join("sistema"),
                carpeta_de_antes(raiz),
            ],
        )),
        Some(Box::new(
            pindesk_proyecto::colecciones::EscritorDelAlmacen::new(raiz),
        )),
        Box::new(TextosDelSistemaEs),
        "UTC",
        Box::new(reloj),
    );
    Rc::new(RefCell::new(RepositorioConSistema::new(propio, sistema)))
}

fn ahora() -> Ahora {
    Ahora {
        fecha: Dia::nuevo(2026, 12, 23).unwrap(),
        hora: Hora::hm(9, 0),
        zona: "UTC".into(),
    }
}

fn estado(repo: &Rc<RefCell<Repo>>, id: IdBase) -> EstadoDeBase {
    let mut e = EstadoDeBase::new(id, repo.clone(), Box::new(ahora));
    e.recargar();
    e
}

fn coste() -> Propiedad {
    Propiedad::nueva(
        IdProp::new("coste"),
        "Coste",
        TipoProp::Texto,
        ConfigProp::texto(),
        Orden::new("zz"),
    )
}

fn valor(e: &EstadoDeBase, f: &IdFila, p: &str) -> Option<Valor> {
    e.filas().fila(f)?.valores.get(&IdProp::new(p)).cloned()
}

fn lista(r: &Raiz) -> String {
    let c = Cuaderno::leer_de(&almacen::carpeta(&r.0, "obra")).unwrap();
    c.mensajes[0].texto.clone()
}

/// Elegida, por deshacer y abierta: la tarea se sigue por su marcador.
#[test]
fn la_tarea_que_recibe_su_marcador_sigue_elegida_y_se_deshace() {
    let r = raiz("marcador");
    let repo = abrir(&r);
    let id = BaseDelSistema::Tareas.id();
    let mut e = estado(&repo, id.clone());
    assert!(e.guardar_propiedad(&coste(), &|n| n.into()));
    let pos = IdFila::new("tarea:Ul1#i0");
    // Un paso de antes, con el id por posicion: marcarla hecha.
    let hecha = IdProp::new(PropsDelSistema::HECHA);
    assert!(e.poner_valor(&pos, &hecha, Some(Valor::Casilla(true))));
    e.empezar_seleccion(Some(&pos));
    assert!(e.poner_valor(&pos, &IdProp::new("coste"), Some(Valor::texto("12"))));

    let cambios = e.tomar_renombradas();
    assert_eq!(cambios.len(), 1);
    let (de, a) = cambios[0].clone();
    assert_eq!(de, pos);
    assert!(e.filas().fila(&pos).is_none() && e.filas().fila(&a).is_some());
    assert!(e.seleccion().contains(&a) && e.seleccion().len() == 1);
    assert_eq!(valor(&e, &a, "coste"), Some(Valor::texto("12")));
    assert!(e.tomar_renombradas().is_empty());

    // Otra tarea: lo de la primera sigue ahi (y en el disco).
    let dos = IdFila::new("tarea:Ul1#i1");
    assert!(e.poner_valor(&dos, &IdProp::new("coste"), Some(Valor::texto("99"))));
    assert_eq!(valor(&e, &a, "coste"), Some(Valor::texto("12")));
    assert_eq!(
        valor(&estado(&abrir(&r), id.clone()), &a, "coste"),
        Some(Valor::texto("12"))
    );

    // Quien aun la tiene por su posicion escribe en ella.
    assert!(e.poner_valor(&pos, &IdProp::new("coste"), Some(Valor::texto("13"))));
    assert_eq!(valor(&e, &a, "coste"), Some(Valor::texto("13")));

    for _ in 0..3 {
        assert!(e.deshacer());
    }
    assert_eq!(valor(&e, &a, "coste"), None);
    assert!(lista(&r).starts_with("- [x] Comprar pan"));
    assert!(e.deshacer(), "marcarla, que era del id de antes");
    assert!(lista(&r).starts_with("- [ ] Comprar pan"), "{}", lista(&r));
    assert!(e.tomar_perdido().is_none());
}

/// La lista cambio por fuera desde que se vio: no se marca a otra tarea.
#[test]
fn si_en_esa_posicion_ya_hay_otra_tarea_no_se_escribe() {
    let r = raiz("otra");
    let repo = abrir(&r);
    let mut e = estado(&repo, BaseDelSistema::Tareas.id());
    assert!(e.guardar_propiedad(&coste(), &|n| n.into()));
    let otra = lista(&r).replacen("- [ ] Comprar pan #casa", "- [ ] Llamar al notario", 1);
    cuaderno::cambiar(&almacen::carpeta(&r.0, "obra"), "l1", |m| {
        m.texto = otra.clone();
        true
    })
    .unwrap();
    let pos = IdFila::new("tarea:Ul1#i0");
    assert!(!e.poner_valor(&pos, &IdProp::new("coste"), Some(Valor::texto("12"))));
    assert!(e.error().is_some());
    assert_eq!(lista(&r), otra);
}

/// El marcador llega de otro sitio: la abierta tambien se sigue.
#[test]
fn si_el_marcador_llega_de_fuera_tambien_se_sigue() {
    let r = raiz("fuera");
    let repo = abrir(&r);
    let mut e = estado(&repo, BaseDelSistema::Tareas.id());
    let pos = IdFila::new("tarea:Ul1#i1");
    e.empezar_seleccion(Some(&pos));
    cuaderno::cambiar(&almacen::carpeta(&r.0, "obra"), "l1", |m| {
        m.texto = m.texto.replace("hormigón", "hormigón 🔗zz99");
        true
    })
    .unwrap();
    repo.borrow().sistema.refrescar();
    let c = repo.borrow_mut().tomar_cambios();
    assert!(e.escuchar(&c));
    let ahora = IdFila::new("tarea:Ul1#zz99");
    assert_eq!(e.tomar_renombradas(), [(pos, ahora.clone())]);
    assert!(e.seleccion().contains(&ahora));
}

/// Lo que quedo en `mesa/sistema` (la carpeta de Android) y en la de antes
/// del PC pasa al almacen, sin pisarse, y los archivos se quedan guardados.
#[test]
fn las_dos_carpetas_de_antes_se_migran() {
    let r = raiz("migrar");
    let b = BaseDelSistema::Tareas;
    let con = |p: Propiedad, fila: &str, v: &str| {
        let mut esquema = estado(&abrir(&r), b.id()).base().unwrap().clone();
        esquema.propiedades = vec![p.clone()];
        let fila = IdFila::new(fila);
        LoPropio {
            esquema,
            valores: [(fila, [(p.id, Valor::texto(v))].into())].into(),
        }
    };
    let lugar = Propiedad {
        id: IdProp::new("sitio"),
        nombre: "Sitio".into(),
        ..coste()
    };
    let (pc, movil) = (
        r.0.join("colecciones").join("sistema"),
        carpeta_de_antes(&r.0),
    );
    // Lo del movil, en una tarea que aun va por su posicion.
    let del_pc = con(coste(), "tarea:Ul1#ab12", "7");
    let del_movil = con(lugar, "tarea:Ul1#i0", "Nave");
    LoPropioEnDisco::new(&pc).guardar(b, &del_pc);
    LoPropioEnDisco::new(&movil).guardar(b, &del_movil);
    let e = estado(&abrir(&r), b.id());
    let f = IdFila::new("tarea:Ul1#ab12");
    assert_eq!(valor(&e, &f, "coste"), Some(Valor::texto("7")));
    let sitio = IdProp::new("sitio");
    let suya = e.filas().filas().find(|f| f.valores.contains_key(&sitio));
    let suya = suya.expect("se ve ya la primera vez");
    assert!(!suya.id.as_str().contains("#i"), "{:?}", suya.id);
    assert_eq!(suya.valores.get(&sitio), Some(&Valor::texto("Nave")));
    for c in [pc, movil] {
        assert!(!c.join("tareas.json").exists());
        assert!(c.join("tareas.json.migrado").is_file());
    }
}

/// Restaurar una fila (o deshacer su borrado) queda en su historial.
#[test]
fn restaurar_una_fila_queda_en_el_historial() {
    let r = raiz("restaurar");
    let repo = abrir(&r);
    let id = repo.borrow_mut().crear_base("Clientes", None, None);
    let mut e = estado(&repo, id.clone());
    let titulo = e.base().unwrap().titulo().unwrap().id.clone();
    let f = e
        .crear_fila([(titulo.clone(), Valor::texto("Pepito"))].into())
        .unwrap();
    let que = |e: &EstadoDeBase| -> Vec<QueLePaso> {
        e.historial_de(&f)
            .iter()
            .filter_map(|x| match x.cambio {
                Cambio::Fila(q) => Some(q),
                _ => None,
            })
            .collect()
    };
    assert_eq!(que(&e), [QueLePaso::Creada]);
    assert!(e.borrar_fila(&f));
    assert!(e.deshacer());
    assert_eq!(valor(&e, &f, titulo.as_str()), Some(Valor::texto("Pepito")));
    use QueLePaso::{Borrada, Creada, Restaurada};
    assert_eq!(que(&e), [Creada, Borrada, Restaurada]);
    assert_eq!(e.historial_de(&f).last().unwrap().origen, "deshacer");
    // Y desde el historial («Recuperar»), igual.
    assert!(e.borrar_fila(&f));
    let volver = Operacion::RestaurarFilas {
        base: id.clone(),
        filas: [f.clone()].into(),
    };
    assert!(e.aplicar(volver).is_some());
    assert_eq!(que(&e).len(), 5);
    assert_eq!(e.historial_de(&f).last().unwrap().origen, "local");
    // Lo que no es una fila no lo apunta.
    let nombre = CambioEsquema::PonerPropiedad(Box::new(coste()));
    assert!(
        e.aplicar(Operacion::EditarEsquema {
            base: id,
            cambio: nombre
        })
        .is_some()
    );
    assert_eq!(que(&e).len(), 5);
}
