//! Los flujos que faltaban respecto a Android (dic-2026), con la Mesa entera
//! sobre el repositorio de pruebas y sin pintar.

use pindesk_bases::interfaz::enlazada as enl;
use pindesk_bases::modelo::*;
use pindesk_bases::plantillas::fila as pf;
use pindesk_bases::repositorio::Azar;
use pindesk_bases::servicios::{CambioBloque, CambioEsquema, Operacion};
use pindesk_store::Catalogo;

use super::conectores::Encima;
use super::hojas::{AccionDeHoja, Hoja};
use super::pintores::{AccionDeBloque, PedidoDeVista};
use super::plantillas::AccionDePlantilla;
use super::{Accion, Campo, Entrada, Mesa, VK_ESCAPE, VK_Z};

const NADA: pindesk_geom::Punto = pindesk_geom::Punto { x: 0, y: 0 };

struct Prueba {
    m: Mesa,
    tx: Catalogo,
}

impl Prueba {
    fn hacer(&mut self, a: Accion) {
        self.m.hacer(a, NADA, None, &[], &self.tx);
        self.m.volver_del_filtro(&self.tx);
    }
    fn tecla(&mut self, vk: u32, ctrl: bool) {
        let shift = false;
        self.m
            .evento(Entrada::Tecla { vk, shift, ctrl }, &[], &self.tx);
    }
    fn base(&mut self) -> IdBase {
        self.m.crear_coleccion_desde(None, None, &self.tx);
        self.m.coleccion.as_ref().unwrap().estado.id.clone()
    }
    fn aplicar(&mut self, op: Operacion) {
        self.m.repo.borrow_mut().aplicar(&op).unwrap();
        self.m.atender_cambios();
    }
    fn filas(&self, b: &IdBase) -> Vec<Fila> {
        self.m.repo.borrow().filas(b).filas().cloned().collect()
    }
}

/// Obras, y Gastos con una relacion a Obras; la obra «Nave» abierta, con la
/// vista enlazada de sus gastos.
fn obras_y_gastos() -> (Prueba, IdBase, IdBase, IdFila, IdProp) {
    let mut p = Prueba {
        m: Mesa::default(),
        tx: Catalogo::nuevo(pindesk_store::Idioma::Espanol),
    };
    p.m.elegir(true);
    let obras = p.base();
    let gastos = p.base();
    let rel = IdProp::new("obra");
    p.aplicar(Operacion::EditarEsquema {
        base: gastos.clone(),
        cambio: CambioEsquema::PonerPropiedad(Box::new(Propiedad::nueva(
            rel.clone(),
            "Obra",
            TipoProp::Relacion,
            ConfigProp::relacion(obras.clone(), true, true, None),
            Orden::new("zz"),
        ))),
    });
    p.m.abrir_coleccion(&obras, &p.tx);
    let nave = p.m.crear_fila_con(None, Default::default()).unwrap();
    let destino = p.m.repo.borrow().base(&gastos).unwrap();
    let b = enl::bloque_nuevo(&[], None, &destino, Some(&obras), &mut Azar::new(7));
    p.m.abrir_fila(&nave, &p.tx);
    p.m.editar_bloques(&nave, vec![CambioBloque::Poner(b)], &p.tx);
    (p, obras, gastos, nave, rel)
}

fn bloque(p: &Prueba, obras: &IdBase) -> Bloque {
    p.filas(obras)[0].cuerpo[0].clone()
}

/// 1 y «Volver»: en «Ver todas», «+ Nueva» rellena lo que fija el filtro, y
/// Escape vuelve a la pagina desde la que se abrio.
#[test]
fn nueva_en_ver_todas_lleva_lo_que_fija_el_filtro() {
    let (mut p, obras, gastos, nave, rel) = obras_y_gastos();
    let de_la_nave = Some(Valor::Relacion([nave.clone()].into()));
    let ClaseBloque::VistaEnlazada { filtro_extra, .. } = bloque(&p, &obras).clase else {
        panic!("no es una vista enlazada");
    };
    let v = p.m.repo.borrow().base(&gastos).unwrap().vistas_vivas()[0].clone();
    let prestada = Vista {
        filtro: enl::combinar(v.filtro.as_ref(), filtro_extra.as_ref()),
        ..v
    };
    p.hacer(Accion::VerTodas(gastos.clone(), Box::new(prestada)));
    p.hacer(Accion::NuevaFila);
    let l = p.filas(&gastos);
    assert_eq!(l.len(), 1);
    assert_eq!(l[0].valores.get(&rel), de_la_nave.as_ref());
    let c = p.m.coleccion.as_ref().unwrap();
    assert_eq!(c.estado.resultado().filas(), [l[0].id.clone()]);
    p.m.foco_campo = None;
    p.m.coleccion.as_mut().unwrap().celda = None;
    p.tecla(VK_ESCAPE, false);
    let c = p.m.coleccion.as_ref().unwrap();
    assert_eq!(c.estado.id, obras);
    assert_eq!(c.documento.as_ref().map(|d| &d.fila), Some(&nave));

    // Y el «+» del bloque, igual y con su deshacer.
    let b = bloque(&p, &obras);
    let a = AccionDeBloque::FilaEnlazada(b.id.clone());
    p.hacer(Accion::Vista(PedidoDeVista::Bloque(a)));
    let l = p.filas(&gastos);
    assert_eq!(l.len(), 2);
    assert!(l.iter().all(|f| f.valores.get(&rel) == de_la_nave.as_ref()));
    p.hacer(Accion::DeshacerAviso);
    assert_eq!(p.filas(&gastos).len(), 1);
}

/// 4: cerrado el filtro de una vista enlazada, se vuelve a su pagina; lo
/// aplicado queda en el bloque y lo que se dejo sin aplicar, no.
#[test]
fn el_filtro_prestado_vuelve_solo_a_su_pagina() {
    let (mut p, obras, _, nave, _) = obras_y_gastos();
    let filtro = |b: &Bloque| match &b.clase {
        ClaseBloque::VistaEnlazada { filtro_extra, .. } => filtro_extra.clone(),
        _ => None,
    };
    let antes = bloque(&p, &obras);
    let abrir = Accion::Vista(PedidoDeVista::Bloque(AccionDeBloque::FiltroEnlazada(
        antes.id.clone(),
    )));
    let en_su_pagina = |p: &Prueba| {
        let c = p.m.coleccion.as_ref().unwrap();
        c.estado.id == obras && c.documento.as_ref().map(|d| &d.fila) == Some(&nave)
    };
    p.hacer(abrir.clone());
    assert!(!en_su_pagina(&p));
    assert!(matches!(
        p.m.coleccion.as_ref().unwrap().hoja,
        Some(Hoja::Filtros(_))
    ));
    p.hacer(Accion::Hoja(Box::new(AccionDeHoja::QuitarFiltros)));
    p.tecla(VK_ESCAPE, false);
    assert!(en_su_pagina(&p));
    assert_eq!(filtro(&bloque(&p, &obras)), filtro(&antes));

    p.hacer(abrir);
    p.hacer(Accion::Hoja(Box::new(AccionDeHoja::QuitarFiltros)));
    p.hacer(Accion::Hoja(Box::new(AccionDeHoja::AplicarFiltro)));
    assert!(en_su_pagina(&p));
    assert!(filtro(&antes).is_some() && filtro(&bloque(&p, &obras)).is_none());
}

/// 2: el nombre de la plantilla se cambia mientras se edita.
#[test]
fn la_plantilla_se_renombra_mientras_se_edita() {
    let (mut p, obras, ..) = obras_y_gastos();
    p.m.abrir_coleccion(&obras, &p.tx);
    p.hacer(Accion::Plantilla(AccionDePlantilla::NuevaVacia));
    let nombres = |p: &Prueba| -> Vec<String> {
        let b = p.m.repo.borrow().base(&obras).unwrap();
        pf::vivas(&b).iter().map(|x| x.nombre.clone()).collect()
    };
    assert!(p.m.coleccion.as_ref().unwrap().plantilla.is_some());
    p.hacer(Accion::Plantilla(AccionDePlantilla::Renombrar(None)));
    assert_eq!(p.m.foco_campo, Some(Campo::NombrePlantilla));
    p.m.caja(&Campo::NombrePlantilla)
        .poner_texto("  Obra nueva ");
    p.m.entrar_en(&Campo::NombrePlantilla, &p.tx);
    assert_eq!(nombres(&p), ["Obra nueva"]);
    assert!(p.m.coleccion.as_ref().unwrap().plantilla.is_some());
    // Vacio: se queda el que tenia.
    p.hacer(Accion::Plantilla(AccionDePlantilla::Renombrar(None)));
    p.m.caja(&Campo::NombrePlantilla).poner_texto(" ");
    p.m.entrar_en(&Campo::NombrePlantilla, &p.tx);
    assert_eq!(nombres(&p), ["Obra nueva"]);
}

/// 9: se elige una fila que con el tope de antes no salia.
#[test]
fn se_elige_cualquier_fila_por_su_nombre() {
    let (mut p, obras, gastos, _, rel) = obras_y_gastos();
    let titulo =
        p.m.repo
            .borrow()
            .base(&obras)
            .unwrap()
            .titulo()
            .unwrap()
            .id
            .clone();
    let ops = (0..900)
        .map(|i| {
            let v = [(titulo.clone(), Valor::texto(&format!("Obra {i:03}")))];
            Operacion::crear_fila(obras.clone(), v.into(), Vec::new())
        })
        .collect();
    p.aplicar(Operacion::Lote {
        base: obras.clone(),
        ops,
        etiqueta: "prueba".into(),
    });
    p.m.abrir_coleccion(&gastos, &p.tx);
    let g = p.m.crear_fila_con(None, Default::default()).unwrap();
    p.m.editar_celda(&g, &rel, &p.tx);
    let Some(Encima::Filas(_)) = &p.m.encima else {
        panic!("no se abrio la lista");
    };
    let id = |p: &Prueba, n: &str| {
        let t = Valor::texto(n);
        let l = p.filas(&obras);
        let f = l.iter().find(|f| f.valores.get(&titulo) == Some(&t));
        f.unwrap().id.clone()
    };
    let (a, b) = (id(&p, "Obra 899"), id(&p, "Obra 003"));
    p.hacer(Accion::ElegirFila(a.clone()));
    p.hacer(Accion::ElegirFila(b.clone()));
    assert!(p.m.encima.is_some(), "caben varias: sigue abierta");
    let puestas = |p: &Prueba| p.filas(&gastos)[0].valores.get(&rel).cloned();
    assert_eq!(
        puestas(&p),
        Some(Valor::Relacion([a.clone(), b.clone()].into()))
    );
    p.hacer(Accion::ElegirFila(b));
    assert_eq!(puestas(&p), Some(Valor::Relacion([a].into())));
}

/// 12: el Ctrl+Z que no puede hacerse se dice, y repetido sigue con el
/// anterior.
#[test]
fn ctrl_z_no_se_queda_atascado_en_una_fila_borrada() {
    let (mut p, _, gastos, ..) = obras_y_gastos();
    p.m.abrir_coleccion(&gastos, &p.tx);
    let titulo =
        p.m.repo
            .borrow()
            .base(&gastos)
            .unwrap()
            .titulo()
            .unwrap()
            .id
            .clone();
    let a = p.m.crear_fila_con(None, Default::default()).unwrap();
    let b = p.m.crear_fila_con(None, Default::default()).unwrap();
    for f in [&a, &b] {
        let v = Some(Valor::texto("x"));
        p.hacer(Accion::Vista(PedidoDeVista::PonerValor(
            f.clone(),
            titulo.clone(),
            v,
        )));
    }
    p.aplicar(Operacion::BorrarFilas {
        base: gastos.clone(),
        filas: [b].into(),
    });
    p.m.foco_campo = None;
    p.tecla(VK_Z, true);
    let aviso = p.m.aviso.as_ref().unwrap();
    assert_eq!(aviso.texto, p.tx.t("mesa-b-paso-imposible"));
    p.tecla(VK_Z, true);
    let l = p.filas(&gastos);
    assert_eq!((l.len(), l[0].valores.get(&titulo)), (1, None));
}

// ─────────────────────── Sobre el almacen de verdad ───────────────────────

mod de_verdad {
    use super::*;
    use pindesk_proyecto::almacen::{self, Ficha, Indice};
    use pindesk_proyecto::cuaderno::{self, Clase, Mensaje};
    use pindesk_proyecto::referencia_de_archivo as referencia;

    /// Una carpeta de datos con un chat «obra»: una lista de tareas, un PDF y
    /// un dibujo que solo tiene su lienzo.
    fn abrir(n: &str) -> (std::path::PathBuf, Prueba) {
        let r = std::env::temp_dir().join(format!("pindesk-mesa-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let obra = Ficha {
            id: "obra".into(),
            ..Ficha::nueva("Obra", 5, "PC01")
        };
        Indice::anadir(&r, obra).unwrap();
        let carpeta = almacen::carpeta(&r, "obra");
        std::fs::create_dir_all(carpeta.join("archivos")).unwrap();
        std::fs::write(carpeta.join("archivos/plano.pdf"), "%PDF-").unwrap();
        let m = |id: &str, clase: Clase| Mensaje {
            id: id.into(),
            uid: Some(format!("U{id}")),
            cuando: 5,
            clase: Some(clase),
            ..Default::default()
        };
        for x in [
            Mensaje {
                miniapp: Some(pindesk_proyecto::mini::TAREAS.into()),
                texto: "- [ ] Comprar\n- [ ] Pagar".into(),
                ..m("lista", Clase::MiniApp)
            },
            Mensaje {
                nombre: "plano.pdf".into(),
                ruta: Some("archivos/plano.pdf".into()),
                bytes: 5,
                ..m("plano", Clase::Archivo)
            },
            Mensaje {
                nombre: "Planta baja".into(),
                referencia: Some("d1".into()),
                ..m("dibujo", Clase::Dibujo)
            },
        ] {
            cuaderno::anadir(&carpeta, &x).unwrap();
        }
        let idioma = pindesk_store::Idioma::Espanol;
        let mut p = Prueba {
            m: Mesa::en(&r, idioma),
            tx: Catalogo::nuevo(idioma),
        };
        p.m.elegir(true);
        (r, p)
    }

    fn mensaje(r: &std::path::Path, id: &str) -> Mensaje {
        let c = cuaderno::Cuaderno::leer_de(&almacen::carpeta(r, "obra")).unwrap();
        c.mensajes.into_iter().find(|m| m.id == id).unwrap()
    }

    /// 5: la tarea abierta recibe su marcador y sigue abierta.
    #[test]
    fn la_tarea_abierta_se_sigue_al_recibir_su_marcador() {
        let (r, mut p) = abrir("tarea");
        let tareas = pindesk_bases::sistema::BaseDelSistema::Tareas.id();
        p.aplicar(Operacion::EditarEsquema {
            base: tareas.clone(),
            cambio: CambioEsquema::PonerPropiedad(Box::new(Propiedad::nueva(
                IdProp::new("coste"),
                "Coste",
                TipoProp::Texto,
                ConfigProp::texto(),
                Orden::new("zz"),
            ))),
        });
        p.m.abrir_coleccion(&tareas, &p.tx);
        let pos = IdFila::new("tarea:Ulista#i1");
        p.m.abrir_fila(&pos, &p.tx);
        let poner = |v: Option<&str>| {
            Accion::Vista(PedidoDeVista::PonerValor(
                pos.clone(),
                IdProp::new("coste"),
                v.map(Valor::texto),
            ))
        };
        p.hacer(poner(Some("12")));
        let c = p.m.coleccion.as_ref().unwrap();
        let abierta = c.documento.as_ref().unwrap().fila.clone();
        assert_ne!(abierta, pos);
        assert_eq!(c.enfocada.as_ref(), Some(&abierta));
        let valor = |p: &Prueba| {
            let e = &p.m.coleccion.as_ref().unwrap().estado;
            e.filas()
                .fila(&abierta)
                .unwrap()
                .valores
                .get(&IdProp::new("coste"))
                .cloned()
        };
        assert_eq!(valor(&p), Some(Valor::texto("12")));
        p.tecla(VK_Z, true);
        assert_eq!(valor(&p), None);
        assert!(p.m.coleccion.as_ref().unwrap().documento.is_some());
        let _ = std::fs::remove_dir_all(r);
    }

    /// 6, 7 y 10: un PDF y un dibujo del chat enlazados a una fila; de donde
    /// vienen, y quitarlos desde la barra de su visor sin tocar el chat.
    #[test]
    fn lo_enlazado_dice_de_donde_viene_y_se_quita_desde_su_visor() {
        let (r, mut p) = abrir("visor");
        let b = p.base();
        let f = p.m.crear_fila_con(None, Default::default()).unwrap();
        let titulo = p.m.coleccion.as_ref().unwrap().estado.base().unwrap();
        let titulo = titulo.titulo().unwrap().id.clone();
        p.hacer(Accion::Vista(PedidoDeVista::PonerValor(
            f.clone(),
            titulo,
            Some(Valor::texto("Pepito")),
        )));
        let l = ["plano", "dibujo"].map(|id| {
            let m = mensaje(&r, id);
            pindesk_bases::interfaz::enlaces::AEnlazar {
                nombre: m.nombre.clone(),
                archivo: referencia::de_hasta(&r, "obra", &m, Some("Obra"), 0),
            }
        });
        assert!(p.m.enlazar_en(&b, Some(&(f.clone(), None)), &l, &p.tx));
        let prop = {
            let e = &p.m.coleccion.as_ref().unwrap().estado;
            let q = e.base().unwrap().vivas();
            q.iter()
                .find(|x| x.tipo == TipoProp::Archivos)
                .unwrap()
                .id
                .clone()
        };
        let puestos = p.m.archivos_de_la_celda(&f, &prop);
        assert_eq!(puestos.len(), 2);

        // El dibujo no tiene fichero, y se ve y se abre por su mensaje.
        let dibujo = &puestos[1];
        let v = p.m.ver_archivo(dibujo);
        assert_eq!(
            (v.nombre.as_str(), v.esta, v.origen_borrado),
            ("Planta baja", true, false)
        );
        p.m.abrir_referencia(dibujo, Some((&f, &prop)));
        let Some(super::super::PedidoAVentana::AbrirArchivo(_, Some(de))) = p.m.pedido.take()
        else {
            panic!("no se abre");
        };
        assert!(de.rotulo().ends_with(" › Pepito"), "{}", de.rotulo());
        assert_eq!(de.en_el_chat, Some(("obra".into(), "Udibujo".into())));
        assert!(de.se_puede_quitar);

        // Desde la barra del visor, con otra cosa delante en la Mesa.
        p.hacer(Accion::Inicio);
        let de = crate::mesa::de_la_fila::Procedencia {
            archivo: puestos[0].clone(),
            ..*de
        };
        p.m.quitar_desde_el_visor(&de, &p.tx);
        let chat = pindesk_almacen::colecciones::chat_de(b.as_str());
        p.m.abrir_pedida(&chat, Some(f.as_str()), &p.tx);
        assert!(p.m.coleccion.as_ref().unwrap().documento.is_some());
        assert_eq!(p.m.archivos_de_la_celda(&f, &prop).len(), 1);
        assert_eq!(mensaje(&r, "plano").nombre, "plano.pdf");
        assert!(
            almacen::carpeta(&r, "obra")
                .join("archivos/plano.pdf")
                .is_file()
        );
        p.hacer(Accion::DeshacerAviso);
        assert_eq!(p.m.archivos_de_la_celda(&f, &prop).len(), 2);

        // Una base que ya no esta: se dice y no se abre otra.
        p.hacer(Accion::Inicio);
        p.m.abrir_pedida("colZZZZZZZZZZ", None, &p.tx);
        assert!(p.m.coleccion.is_none());
        assert_eq!(
            p.m.aviso.as_ref().map(|a| a.texto.clone()),
            Some(p.tx.t("col-no-disponible"))
        );
        let _ = std::fs::remove_dir_all(r);
    }
}

/// La tabla y los botones de Mesa, tal como los lee un lector de pantalla
/// (pintados de verdad: hace falta Direct3D, aunque sea por software). En
/// Linux no hay Direct3D ni quien lea la ventana todavia.
#[cfg(windows)]
#[test]
fn la_tabla_se_lee_por_celdas_y_el_menu_solo() {
    use pindesk_accesible::arbol::{Arbol, Contexto as Cx, montar};
    use pindesk_accesible::{Papel, apunte};
    let Some(d3d) = pindesk_render::fuera_de_pantalla::dispositivo() else {
        eprintln!("sin Direct3D");
        return;
    };
    let motor = pindesk_render::MotorRender::nuevo(&d3d).expect("motor");
    let (mut p, obras, _, nave, _) = obras_y_gastos();
    let titulo =
        p.m.repo
            .borrow()
            .base(&obras)
            .unwrap()
            .titulo()
            .unwrap()
            .id
            .clone();
    p.aplicar(Operacion::PonerValor {
        base: obras.clone(),
        fila: nave.clone(),
        prop: titulo,
        v: Some(Valor::texto("Nave norte")),
    });
    p.m.crear_fila_con(None, Default::default()).unwrap();
    p.m.abrir_coleccion(&obras, &p.tx);
    let (ancho, alto) = (1200u32, 760u32);
    let marco = pindesk_geom::Rect {
        x: 0,
        y: 0,
        ancho,
        alto,
    };
    let d = super::super::disponer(marco, 100, 320, None);
    let fuera =
        pindesk_render::fuera_de_pantalla::FueraDePantalla::nuevo(&motor, &d3d, ancho, alto)
            .expect("destino");
    let tx = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
    let foto = |m: &Mesa| -> Arbol {
        let mut apuntes = Vec::new();
        motor
            .dibujar(&fuera.destino, |pi| {
                apunte::empezar();
                let t = &super::super::OSCURO;
                m.pintar(pi, &d, t, 100, &tx, &[], std::time::Instant::now(), None);
                apuntes = apunte::acabar();
            })
            .expect("fotograma");
        let cx = Cx {
            titulo: "PinDesk".into(),
            ancho: ancho as f32,
            alto: alto as f32,
            ..Default::default()
        };
        montar(&[&apuntes], &cx)
    };
    let arbol = foto(&p.m);
    println!("{}", arbol.escrito());
    let de = |papel| arbol.elementos().iter().filter(move |e| e.papel == papel);
    assert_eq!(de(Papel::Tabla).count(), 1);
    assert!(de(Papel::CabeceraDeColumna).count() >= 1);
    let celda = de(Papel::Celda)
        .find(|e| e.nombre == "Nave norte")
        .expect("la celda del titulo");
    // Las dos nacen a la vez: cualquiera puede ir primero.
    assert!(matches!(celda.celda, Some((1 | 2, 0))), "{:?}", celda.celda);
    sin_nombre(&arbol);
    // Con un menu delante, solo el menu.
    let (menu, donde) = p
        .m
        .zonas
        .borrow()
        .iter()
        .find_map(|z| {
            matches!(&z.accion, Accion::Menu(m) if !m.is_empty()).then(|| (z.accion.clone(), z.r))
        })
        .expect("un menu");
    p.m.hacer(menu, NADA, Some(donde), &[], &p.tx);
    let abierto = foto(&p.m);
    println!("{}", abierto.escrito());
    assert!(abierto.elementos().iter().any(|e| e.papel == Papel::Menu));
    assert!(!abierto.elementos().iter().any(|e| e.papel == Papel::Tabla));
    sin_nombre(&abierto);
    // Las demas pantallas: todo lo que se pulsa tiene nombre.
    p.m.elegir(Parte::Mesa);
    p.m.abrir_coleccion(&obras, &p.tx);
    p.m.abrir_fila(&nave, &p.tx);
    for paso in ["fila", "hoja", "portada", "inbox"] {
        match paso {
            "hoja" => {
                p.m.abrir_coleccion(&obras, &p.tx);
                p.m.menu = None;
                p.m.coleccion.as_mut().unwrap().hoja =
                    Some(Hoja::Ver(super::hojas::SubVer::Principal));
            }
            "portada" => {
                p.m = Mesa::default();
                p.m.elegir(Parte::Mesa);
            }
            "inbox" => p.hacer(Accion::IrAlInbox),
            _ => {}
        }
        let a = foto(&p.m);
        println!("--- {paso}\n{}", a.escrito());
        sin_nombre(&a);
    }
}

#[cfg(windows)]
#[track_caller]
fn sin_nombre(a: &pindesk_accesible::arbol::Arbol) {
    for e in a.elementos() {
        if e.papel.se_enfoca() && !e.fuera {
            assert!(!e.nombre.trim().is_empty(), "sin nombre: {e:?}");
        }
    }
}
