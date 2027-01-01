//! **Que el agente no se rinda ni diga «hecho» de mas** (Android
//! `NoRendirseTest`, 31-dic-2026), por el turno de verdad.

use std::cell::RefCell;
use std::collections::VecDeque;

use pindesk_agente::app::{App, Archivo, Chat, Clase, Peticion, Seccion, Ventana};
use pindesk_agente::ejecutar::{nombra_al_abierto, nota_cambiada};
use pindesk_agente::planificador::{
    self, Llamada, Mensaje, Modelo, Motivo, NO_HICISTE_NADA, Opciones, PROBAR_OTRA_VIA, Respuesta,
    SOLO_HABLAR, SOLO_HABLAR_FALLO, dicho_sin_hacer,
};
use pindesk_agente::registro::Herramienta;
use pindesk_agente::{Agente, Dicho, Final, Pildora};
use pindesk_frase::fechas::{Momento, dias_de};
use serde_json::{Value, json};

/// Una app en la que fallan las herramientas de `fallan`.
#[derive(Default)]
struct AppDePrueba {
    fallan: Vec<(&'static str, &'static str)>,
    delante: Option<Ventana>,
    hechas: Vec<Peticion>,
    /// Lo que hace se puede deshacer.
    con_vuelta: bool,
    deshechas: Vec<u64>,
}

impl App for AppDePrueba {
    fn ve(&self, _f: &str) -> bool {
        true
    }
    fn manejar(&self) -> bool {
        true
    }
    fn archivos(&self) -> Vec<Archivo> {
        Vec::new()
    }
    fn chats(&self) -> Vec<Chat> {
        Vec::new()
    }
    fn ventanas(&self) -> Vec<Ventana> {
        self.delante.clone().into_iter().collect()
    }
    fn secciones(&self) -> Vec<Seccion> {
        Vec::new()
    }
    fn esquema(&self, h: &str) -> Option<Value> {
        let p = if h == "anotar_documento" || h == "proponer_cambios" {
            json!({"archivo": {"type": "string"}})
        } else {
            json!({})
        };
        Some(json!({"descripcion": "", "parametros": {"type": "object", "properties": p}}))
    }
    fn ahora(&self) -> Momento {
        Momento {
            dia: dias_de(2026, 12, 31),
            minuto: 600,
        }
    }
    fn tomar_vuelta(&mut self) -> Option<u64> {
        self.con_vuelta.then_some(self.hechas.len() as u64)
    }
    fn deshacer(&mut self, v: u64) -> Result<(), String> {
        self.deshechas.push(v);
        Ok(())
    }
    fn hacer(&mut self, p: Peticion) -> Result<String, String> {
        if let Peticion::Herramienta { nombre, .. } = &p
            && let Some((_, m)) = self.fallan.iter().find(|(n, _)| n == nombre)
        {
            return Err((*m).into());
        }
        self.hechas.push(p);
        Ok("Hecho del todo. [Comprobado: releído.]".into())
    }
}

/// Un modelo con guion, que apunta con que instrucciones se le llama y lo
/// ultimo que se le dijo.
struct Guion {
    r: RefCell<VecDeque<Respuesta>>,
    sistemas: RefCell<Vec<String>>,
    ultimos: RefCell<Vec<String>>,
}

impl Modelo for Guion {
    fn completar(
        &self,
        s: &str,
        m: &[Mensaje],
        _h: &[Herramienta],
        _al: &mut dyn FnMut(&str),
    ) -> Result<Respuesta, String> {
        self.sistemas.borrow_mut().push(s.into());
        self.ultimos
            .borrow_mut()
            .push(m.last().map(|m| m.texto.clone()).unwrap_or_default());
        Ok(self.r.borrow_mut().pop_front().unwrap_or_default())
    }
}

fn guion(r: Vec<Respuesta>) -> Guion {
    Guion {
        r: RefCell::new(r.into()),
        sistemas: RefCell::default(),
        ultimos: RefCell::default(),
    }
}

fn llama(n: &str, a: Value) -> Respuesta {
    Respuesta {
        texto: String::new(),
        llamadas: vec![Llamada {
            id: "c1".into(),
            nombre: n.into(),
            argumentos: a.to_string(),
        }],
    }
}

fn dice(t: &str) -> Respuesta {
    Respuesta {
        texto: t.into(),
        llamadas: Vec::new(),
    }
}

struct Si;
impl Pildora for Si {
    fn confirmar(&mut self, _p: &Dicho) -> bool {
        true
    }
}

fn pedir(app: &mut AppDePrueba, agente: &mut Agente, m: &Guion, pedido: &str) -> Final {
    planificador::turno(
        agente,
        app,
        Some(m),
        &mut Si,
        &mut Vec::new(),
        pedido,
        &Opciones {
            rapido: false,
            ..Opciones::default()
        },
    )
}

#[test]
fn un_fallo_se_intenta_por_otra_via_y_cuenta_como_hecho() {
    let mut app = AppDePrueba {
        fallan: vec![(
            "anotar_documento",
            "ese archivo no tiene capa; necesita otra",
        )],
        ..Default::default()
    };
    let mut agente = Agente::nuevo();
    let m = guion(vec![
        llama(
            "anotar_documento",
            json!({"tipo": "nota", "nota": "Falta la firma"}),
        ),
        llama("nota_en_chat", json!({"texto": "Falta la firma"})),
        dice("Listo."),
    ]);
    let f = pedir(&mut app, &mut agente, &m, "anota que falta la firma");
    assert_eq!(f.texto, "Listo.");
    assert!(f.avisos.is_empty(), "{:?}", f.avisos);
    assert_eq!(f.hechas, ["nota_en_chat"]);
    // El error llevaba la alternativa, y la vuelta, la orden de probarla.
    assert!(m.ultimos.borrow()[1].contains("Prueba: nota_en_chat"));
    assert!(m.sistemas.borrow()[1].ends_with(PROBAR_OTRA_VIA));
    assert!(!m.sistemas.borrow()[2].contains(PROBAR_OTRA_VIA));
    // «¿Ya lo hiciste?»: si, y sin lo comprobado, que es para el modelo.
    let t = agente
        .bitacora
        .contestar(pindesk_agente::bitacora::Que::Ultimo, false, app.ahora());
    assert!(t.starts_with("Sí") && !t.contains("Comprobado"), "{t}");
}

#[test]
fn dos_vias_como_mucho_y_sin_repetir_lo_mismo() {
    let fallan = vec![
        ("anotar_documento", "no se puede"),
        ("nota_en_chat", "no se puede"),
        ("escribir_en_chat", "no se puede"),
    ];
    let mut app = AppDePrueba {
        fallan: fallan.clone(),
        ..Default::default()
    };
    let m = guion(vec![
        llama("anotar_documento", json!({"tipo": "nota"})),
        llama("nota_en_chat", json!({"texto": "a"})),
        llama("escribir_en_chat", json!({"texto": "a"})),
        dice("Listo."),
    ]);
    let f = pedir(
        &mut app,
        &mut Agente::nuevo(),
        &m,
        "anota que falta la firma",
    );
    assert!(m.sistemas.borrow()[3].ends_with(SOLO_HABLAR_FALLO));
    // No dice «Listo.» de algo que fallo: dice el fallo.
    assert!(f.texto.is_empty());
    assert_eq!(f.avisos[0].clave, "agente-no-pude");
    // La misma llamada otra vez no es otra via.
    let mut app = AppDePrueba {
        fallan,
        ..Default::default()
    };
    let m = guion(vec![
        llama("anotar_documento", json!({"tipo": "nota"})),
        llama("anotar_documento", json!({"tipo": "nota"})),
        dice("No pude: no se puede."),
    ]);
    let f = pedir(
        &mut app,
        &mut Agente::nuevo(),
        &m,
        "anota que falta la firma",
    );
    assert_eq!(f.detalle.len(), 1);
    assert!(m.sistemas.borrow()[2].ends_with(SOLO_HABLAR_FALLO));
    assert!(f.texto.starts_with("No pude"));
}

#[test]
fn lo_que_borra_o_hay_que_preguntar_no_se_intenta_por_otra_via() {
    for (n, a, m0) in [
        ("borrar_chat", json!({"chat": "x"}), "no está"),
        ("navegar_web", json!({"objetivo": "x"}), "sin red"),
        (
            "anotar_documento",
            json!({"tipo": "nota"}),
            "Hay 2 que encajan: 1) a; 2) b. ¿Cual?",
        ),
    ] {
        let mut app = AppDePrueba {
            fallan: vec![(n, m0)],
            ..Default::default()
        };
        let m = guion(vec![llama(n, a), dice("No pude. ¿Qué hago?")]);
        pedir(&mut app, &mut Agente::nuevo(), &m, "hazlo");
        assert!(m.sistemas.borrow()[1].ends_with(SOLO_HABLAR), "{n}");
    }
}

#[test]
fn listo_sin_haber_hecho_nada_vuelve_al_modelo() {
    let mut app = AppDePrueba::default();
    let m = guion(vec![
        dice("Listo."),
        llama("nota_en_chat", json!({"texto": "a"})),
        dice("Listo."),
    ]);
    let f = pedir(
        &mut app,
        &mut Agente::nuevo(),
        &m,
        "apunta que falta la firma",
    );
    assert!(m.sistemas.borrow()[1].ends_with(NO_HICISTE_NADA));
    assert_eq!(f.hechas, ["nota_en_chat"]);
    for t in [
        "Listo.",
        "¡Hecho!",
        "Ya está.",
        "Ya lo puse.",
        "Done.",
        "Ya lo anoté en el contrato.",
        "All set!",
    ] {
        assert!(dicho_sin_hacer(t), "{t}");
    }
    for t in [
        "No pude: no está.",
        "¿Listo para seguir?",
        "Listo, pero falta la firma en la página dos del contrato",
        "Son las cinco.",
        "Hecho de hormigón armado con acero corrugado",
    ] {
        assert!(!dicho_sin_hacer(t), "{t}");
    }
}

/// Lo de al instante que falla lo sigue el modelo; sin modelo, se cuenta.
#[test]
fn lo_rapido_que_falla_lo_sigue_el_modelo() {
    let o = Opciones::default();
    let nuevo = || AppDePrueba {
        fallan: vec![("marcar_tarea", "no hay ninguna tarea así")],
        ..Default::default()
    };
    let pedido = "marca como hecha la tarea comprar pan";
    let (mut app, mut agente) = (nuevo(), Agente::nuevo());
    let f = planificador::turno(
        &mut agente,
        &mut app,
        None,
        &mut Si,
        &mut Vec::new(),
        pedido,
        &o,
    );
    assert_eq!(f.motivo, Motivo::Error, "{f:?}");
    let m = guion(vec![
        llama("editar_tarea", json!({"tarea": "pan"})),
        dice("Listo."),
    ]);
    let (mut app, mut agente) = (nuevo(), Agente::nuevo());
    let f = planificador::turno(
        &mut agente,
        &mut app,
        Some(&m),
        &mut Si,
        &mut Vec::new(),
        pedido,
        &o,
    );
    assert_eq!(f.texto, "Listo.");
    assert!(agente.bitacora.todos()[0].recuperada);
}

fn ventana(clase: Clase, doc: Option<&str>) -> Option<Ventana> {
    Some(Ventana {
        id: 7,
        titulo: "x".into(),
        clase,
        documento: doc.map(str::to_string),
    })
}

#[test]
fn sin_nombre_es_el_que_se_ve() {
    let ruta = "C:\\obra\\Contrato norte.pdf";
    for (dicho, va) in [
        (None, ruta),
        (Some("el contrato"), ruta),
        (Some("este PDF"), ruta),
        (Some("presupuesto"), "presupuesto"),
    ] {
        let mut app = AppDePrueba {
            delante: ventana(Clase::Lector, Some(ruta)),
            ..Default::default()
        };
        let mut a = json!({"tipo": "nota", "nota": "Ojo"});
        if let Some(d) = dicho {
            a["archivo"] = json!(d);
        }
        let m = guion(vec![llama("anotar_documento", a), dice("Listo.")]);
        pedir(&mut app, &mut Agente::nuevo(), &m, "anota ojo");
        let Peticion::Herramienta { args, .. } = &app.hechas[0] else {
            panic!("{:?}", app.hechas)
        };
        assert_eq!(args["archivo"], va);
    }
    assert!(!nombra_al_abierto("contrato sur", "Contrato norte.pdf"));
    assert!(!nombra_al_abierto("ese PDF", "Contrato norte.pdf"));
}

#[test]
fn la_celda_va_a_la_tabla_o_a_la_copia_del_excel() {
    let hacer = |v: Option<Ventana>| {
        let mut app = AppDePrueba {
            delante: v,
            ..Default::default()
        };
        let m = guion(vec![
            llama("cambiar_celda", json!({"celda": "b2", "valor": 48})),
            dice("Listo."),
        ]);
        pedir(&mut app, &mut Agente::nuevo(), &m, "la b2 son 48");
        app.hechas
    };
    assert_eq!(
        hacer(ventana(Clase::Tabla, None)),
        [Peticion::CambiarCelda {
            ventana: 7,
            celda: "B2".into(),
            valor: "48".into()
        }]
    );
    let h = hacer(ventana(Clase::Lector, Some("C:\\a\\Costos.xlsx")));
    let Peticion::Herramienta { nombre, args, .. } = &h[0] else {
        panic!("{h:?}")
    };
    assert_eq!(nombre, "proponer_cambios");
    assert_eq!(args["cambios"], json!(["B2 = 48"]));
    // Caso negativo: un PDF no tiene celdas.
    assert!(hacer(ventana(Clase::Lector, Some("C:\\a\\x.pdf"))).is_empty());
}

#[test]
fn la_nota_cambia_donde_se_dice() {
    assert_eq!(nota_cambiada("a\n", "b", None, None).unwrap(), "a\n\nb");
    assert_eq!(
        nota_cambiada("a", "b", Some("principio"), None).unwrap(),
        "b\n\na"
    );
    assert_eq!(
        nota_cambiada("uno DOS", "tres", None, Some("dos")).unwrap(),
        "uno tres"
    );
    assert!(nota_cambiada("uno", "x", None, Some("dos")).is_err());
    assert!(nota_cambiada("uno", " ", None, None).is_err());
}

/// **«Deshazlo»**, al instante: lo ultimo que se puede, una vez; y lo que no
/// se pudo deshacer, con su motivo.
#[test]
fn deshazlo_vuelve_atras_lo_ultimo() {
    let mut app = AppDePrueba {
        con_vuelta: true,
        ..Default::default()
    };
    let mut agente = Agente::nuevo();
    let m = guion(vec![
        llama("nota_en_chat", json!({"texto": "a"})),
        dice("Listo."),
    ]);
    pedir(&mut app, &mut agente, &m, "apunta que falta la firma");
    let mut decir = |app: &mut AppDePrueba, t: &str| {
        planificador::turno(
            &mut agente,
            app,
            None,
            &mut Si,
            &mut Vec::new(),
            t,
            &Opciones::default(),
        )
    };
    let f = decir(&mut app, "deshazlo");
    assert_eq!(f.avisos[0].arg("texto"), Some("Deshecho: Hecho del todo."));
    assert_eq!(app.deshechas, [1]);
    let f = decir(&mut app, "¿qué hiciste?");
    assert!(
        f.avisos[0]
            .arg("texto")
            .unwrap_or_default()
            .contains("(deshecho)")
    );
    // Ya no queda nada: no es de aqui (y sin modelo, se dice).
    let f = decir(&mut app, "deshazlo");
    assert_eq!(f.avisos[0].clave, "agente-sin-modelo");
}
