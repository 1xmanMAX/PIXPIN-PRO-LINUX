//! Vistas enlazadas (§10.2, PT8): la consulta viva, lo compacto y el «+»
//! que rellena lo que fija el filtro.

use pindesk_bases::consultas::MotorDeConsultasColumnar;
use pindesk_bases::fecha::{Dia, Hora};
use pindesk_bases::formulas::{Ahora, Contexto};
use pindesk_bases::interfaz::enlazada::*;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{Azar, Muestras, RepositorioDeBasesFalso};
use std::sync::Arc;

fn cond(prop: IdProp, op: Operador, valor: Option<Operando>) -> Filtro {
    Filtro::Condicion {
        ruta: RutaProp {
            prop,
            atraves: None,
        },
        op,
        valor,
    }
}

fn hoy() -> Dia {
    Dia::leer("2026-12-14").unwrap()
}

#[test]
fn el_mas_rellena_lo_que_fija_el_filtro() {
    let b = Muestras::registro_de_planos(None);
    let f = Filtro::Grupo {
        todas: true,
        hijos: vec![
            cond(
                Muestras::estado(),
                Operador::Es,
                Some(Operando::Lit(Valor::Opcion(IdOpcion::new("rev")))),
            ),
            cond(
                Muestras::disciplina(),
                Operador::Es,
                Some(Operando::Lit(Valor::Opcion(IdOpcion::new("nada")))),
            ),
            // Lo de un grupo «alguna» no obliga.
            Filtro::Grupo {
                todas: false,
                hijos: vec![
                    cond(
                        Muestras::titulo(),
                        Operador::Es,
                        Some(Operando::Texto("a".into())),
                    ),
                    cond(
                        Muestras::titulo(),
                        Operador::Es,
                        Some(Operando::Texto("b".into())),
                    ),
                ],
            },
        ],
    };
    let v = valores_del_filtro(&b, Some(&f), None, None, hoy());
    assert_eq!(1, v.len(), "{v:?}");
    assert_eq!(
        Some(&Valor::Opcion(IdOpcion::new("rev"))),
        v.get(&Muestras::estado())
    );
    // Grupo de estado: la primera opcion de ese grupo.
    let g = cond(
        Muestras::estado(),
        Operador::GrupoEs,
        Some(Operando::Grupo(GrupoEstado::Hecho)),
    );
    let v = valores_del_filtro(&b, Some(&g), None, None, hoy());
    assert_eq!(
        Some(&Valor::Opcion(IdOpcion::new("emi"))),
        v.get(&Muestras::estado())
    );
    // Combinar con Y.
    let c = combinar(Some(&f), Some(&g)).unwrap();
    assert!(matches!(&c, Filtro::Grupo { todas: true, hijos } if hijos.len() == 2));
    assert!(combinar(None, None).is_none());
}

#[test]
fn consulta_viva_y_compacta() {
    let (repo, id) = RepositorioDeBasesFalso::con_ejemplos(Box::new(|| 0), 7);
    let base_ = repo.base(&id).unwrap();
    let mut azar = Azar::new(1);
    let b = bloque_nuevo(&[], None, base_, None, &mut azar);
    let ClaseBloque::VistaEnlazada {
        alto: a,
        filtro_extra,
        ..
    } = &b.clase
    else {
        panic!("no es una vista enlazada");
    };
    assert_eq!(5, *a);
    assert!(filtro_extra.is_none(), "sin relacion hacia la contenedora");
    let motor = MotorDeConsultasColumnar::default();
    let ctx = Contexto::new(
        Ahora {
            fecha: hoy(),
            hora: Hora::hm(9, 0),
            zona: "UTC".into(),
        },
        Arc::new(|_| None),
        Arc::new(|_| None),
    );
    match consultar(&repo, &b, &motor, &ctx) {
        EstadoEnlazado::Listo(l) => {
            let n = l.resultado.filas().len();
            match &l.compacto {
                Compacto::Filas(f) => assert_eq!(n.min(5), f.len()),
                Compacto::Columnas(c) => assert!(!c.is_empty()),
                Compacto::Agenda(_) => {}
            }
        }
        EstadoEnlazado::NoDisponible => panic!("deberia estar"),
    }
    let mut otra = b.clone();
    if let ClaseBloque::VistaEnlazada { base, .. } = &mut otra.clase {
        *base = IdBase::new("NoExiste01");
    }
    assert!(matches!(
        consultar(&repo, &otra, &motor, &ctx),
        EstadoEnlazado::NoDisponible
    ));
    assert_eq!(3, alto(1));
    assert_eq!(10, alto(99));
    assert!(cabe_otra(&[b]));
}

/// `RepositorioDeVistaPrestadaTest`: la vista prestada se cambia sin tocar
/// la coleccion; las filas van al repositorio de verdad.
#[test]
fn la_vista_prestada_no_toca_la_coleccion() {
    use pindesk_bases::interfaz::RepoCompartido;
    use pindesk_bases::interfaz::enlazada::RepositorioDeVistaPrestada;
    use pindesk_bases::repositorio::{RepositorioDeBases, RepositorioDeBasesFalso};
    use pindesk_bases::servicios::Operacion;
    use std::cell::RefCell;
    use std::rc::Rc;

    let (falso, id) = RepositorioDeBasesFalso::con_ejemplos(Box::new(|| 1_765_000_000_000), 5);
    let real: RepoCompartido = Rc::new(RefCell::new(falso));
    let b = real.borrow().base(&id).unwrap();
    let mut vista = b.vistas_vivas()[0].clone();
    vista.nombre = "Prestada".into();
    let mut p = RepositorioDeVistaPrestada::new(real.clone(), id.clone(), vista.clone());
    assert_eq!(p.base(&id).unwrap().vistas, vec![vista.clone()]);
    let mut otra = vista.clone();
    otra.nombre = "Cambiada".into();
    let a = p
        .aplicar(&Operacion::EditarVista {
            base: id.clone(),
            id: vista.id.clone(),
            vista: Some(Box::new(otra.clone())),
        })
        .unwrap();
    assert_eq!(p.vista.nombre, "Cambiada");
    assert_eq!(real.borrow().base(&id).unwrap().vistas, b.vistas);
    // Otra vista, no.
    let mut ajena = otra.clone();
    ajena.id = IdVista::new("otra");
    assert!(
        p.aplicar(&Operacion::EditarVista {
            base: id.clone(),
            id: ajena.id.clone(),
            vista: Some(Box::new(ajena)),
        })
        .is_err()
    );
    p.aplicar(&a.inversa).unwrap();
    assert_eq!(p.vista.nombre, "Prestada");
    // Las filas, al de verdad.
    let n = real.borrow().filas(&id).ids().len();
    p.aplicar(&Operacion::crear_fila(
        id.clone(),
        Default::default(),
        Vec::new(),
    ))
    .unwrap();
    assert_eq!(real.borrow().filas(&id).ids().len(), n + 1);
}

/// «+ Nueva» en «Ver todas»: la base mirada desde una fila rellena lo que
/// fija su filtro, tambien `EstaFila`; abierta de por si, nada.
#[test]
fn ver_todas_rellena_y_filtra_por_la_fila_desde_la_que_se_mira() {
    use pindesk_bases::interfaz::EstadoDeBase;
    use std::cell::RefCell;
    use std::rc::Rc;
    let mut repo = RepositorioDeBasesFalso::new(Default::default(), "PC", Box::new(|| 1), 1);
    let id = IdBase::new("tareas");
    let mut b = Muestras::registro_de_planos(Some(id.clone()));
    let rel = IdProp::new("obra");
    b.propiedades.push(Propiedad::nueva(
        rel.clone(),
        "Obra",
        TipoProp::Relacion,
        ConfigProp::relacion(IdBase::new("obras"), true, true, None),
        Orden::new("zz"),
    ));
    b.vistas.truncate(1);
    b.vistas[0].filtro = Some(cond(
        rel.clone(),
        Operador::Contiene,
        Some(Operando::EstaFila),
    ));
    b.vistas[0].agrupar = None;
    repo.sembrar(b, Vec::new());
    let repo = Rc::new(RefCell::new(repo));
    let abrir = |desde: Option<&str>| {
        let ahora = || Ahora::leer("2026-12-23T09:00:00+01:00[Europe/Madrid]").unwrap();
        let mut e = EstadoDeBase::new(id.clone(), repo.clone(), Box::new(ahora))
            .con_esta_fila(desde.map(IdFila::new));
        e.recargar();
        e
    };
    assert!(abrir(None).relleno().is_empty());
    let mut e = abrir(Some("obra-7"));
    let v = e.relleno();
    assert_eq!(
        v.get(&rel),
        Some(&Valor::Relacion([IdFila::new("obra-7")].into()))
    );
    let nueva = e.crear_fila(v).unwrap();
    assert_eq!(
        e.resultado().filas(),
        [nueva],
        "sale en la vista que la crea"
    );
    assert!(abrir(Some("obra-8")).resultado().filas().is_empty());
}
