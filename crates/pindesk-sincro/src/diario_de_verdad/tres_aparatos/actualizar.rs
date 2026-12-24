//! **Actualizar un PC con moviles 0.289.0 delante**, en cualquier orden.
//! Aqui cada aparato hace lo suyo de verdad: el PC de antes guarda lo que le
//! llega tal cual, y un movil le quita las `propiedades` y, con `bases1`,
//! toma su falta por un borrado.

use super::*;
use crate::para_el_par::Como as Aparato;

const HECHO: &str = r#"{"sis":{"estado":"hecho"}}"#;
const REVISADO: &str = r#"{"sis":{"estado":"revisado"}}"#;

/// Uno de los dos, el mismo en todos: si dos aparatos se ven con valores
/// distintos que nunca acordaron entre si, no hay como saber cual es el nuevo.
const CUALQUIERA: &str = "";

/// `moviles` moviles y el resto PC 0.25.31. Con una nota y el proyecto «p1»
/// en todos, y luego sus `propiedades`, puestas en el ultimo PC y pasadas a
/// los moviles (que ademas se vieron entre si).
fn con_propiedades(etiqueta: &str, moviles: usize) -> (Arc<Mundo>, String) {
    con_propiedades_y(etiqueta, moviles, &|_| {})
}

/// Y con lo que ponga `antes`, ya en todos.
fn con_propiedades_y(
    etiqueta: &str,
    moviles: usize,
    antes: &dyn Fn(&Mundo),
) -> (Arc<Mundo>, String) {
    let m = Mundo::nuevo(etiqueta, true);
    m.ap[2].de_antes.store(0, Ordering::SeqCst);
    for x in 0..3 {
        if x < moviles {
            m.es(x, Aparato::Android);
        } else {
            m.poner_version(x, PC_DE_ANTES);
        }
    }
    let nota = m.escribe(2, "p1", "del PC");
    antes(&m);
    al_dia(&m);
    m.propiedad(2, &nota, "estado", json!("hecho"));
    m.propiedad_del_proyecto(2, "p1", "hecho");
    for x in 0..moviles {
        m.vuelta(2, x, [None, None]).unwrap();
    }
    if moviles == 2 {
        m.vuelta(0, 1, [None, None]).unwrap();
    }
    (m, nota)
}

fn las_de(m: &Mundo, x: usize, nota: &str) -> [Option<String>; 2] {
    let d = m.d(x);
    let p = d.proyecto_portatil("p1").unwrap().unwrap();
    [mensaje_con(&d, nota).unwrap(), p].map(|m| crate::bases1::propiedades(&m).map(Json::a_texto))
}

/// Al final las tienen todos: la nota, lo ultimo que se puso; y el proyecto.
fn comprobar_que_siguen(m: &Mundo, nota: &str, cual: &str, que: &str) -> Result<(), String> {
    let cual = if cual == CUALQUIERA {
        las_de(m, 0, nota)[0].clone().unwrap_or_default()
    } else {
        cual.to_string()
    };
    for (x, nombre) in NOMBRES.iter().enumerate() {
        let hay = las_de(m, x, nota);
        if hay != [Some(cual.clone()), Some(HECHO.to_string())] {
            return Err(format!("{que}: {nombre} tiene {hay:?} y era {cual}"));
        }
    }
    // Y ya no van y vienen.
    for x in 0..3 {
        let y = (x + 1) % 3;
        let antes = [m.foto(x), m.foto(y)];
        m.vuelta(x, y, [None, None]).unwrap();
        if antes != [m.foto(x), m.foto(y)] {
            return Err(format!("{que}: {x}->{y} aun mueve algo"));
        }
    }
    Ok(())
}

/// Las seis vueltas posibles.
fn arista(k: usize) -> (usize, usize) {
    [(0, 1), (1, 0), (0, 2), (2, 0), (1, 2), (2, 1)][k % 6]
}

/// Con dos moviles y un PC: toda combinacion de `antes` vueltas, actualizar y
/// otra vuelta. `caso` las numera.
fn un_pc(caso: usize, antes: usize) -> Result<(), String> {
    let (m, nota) = con_propiedades(&format!("un-pc-{antes}-{caso}"), 2);
    let mut k = caso;
    let mut dicho = Vec::new();
    let mut va = |m: &Mundo| {
        let (a, b) = arista(k);
        k /= 6;
        m.vuelta(a, b, [None, None]).unwrap();
        dicho.push(format!("{a}->{b}"));
    };
    for _ in 0..antes {
        va(&m);
    }
    m.poner_version(2, NUEVA);
    va(&m);
    al_dia(&m);
    comprobar_que_siguen(&m, &nota, HECHO, &dicho.join(" "))
}

/// Que tiene la nota en cada uno: h(echo), r(evisado) o nada.
fn resumen(m: &Mundo, nota: &str) -> String {
    let de = |x| match las_de(m, x, nota)[0].as_deref() {
        Some(HECHO) => 'h',
        Some(REVISADO) => 'r',
        Some(_) => '?',
        None => '-',
    };
    format!("({}{}{})", de(0), de(1), de(2))
}

/// Al azar: vueltas, un movil que cambia el valor, y cada PC que se actualiza
/// cuando le toca.
fn al_azar(semilla: u64, moviles: usize) -> Result<(), String> {
    let (m, nota) = con_propiedades(&format!("azar-{moviles}-{semilla}"), moviles);
    let mut x = Azar(semilla * 7919);
    let pasos = 4 + x.de(8);
    let actualiza = [x.de(pasos), x.de(pasos)];
    // Ya actualizados: un PC de antes le da al movil lo viejo como un cambio
    // con cualquier version de los demas. (En el proyecto, los dos valores
    // chocan sin nada acordado: con un movil nunca lo hubo.)
    let desde = actualiza[..3 - moviles].iter().copied().max().unwrap_or(0);
    let cambia = (x.de(2) == 0).then(|| desde + x.de(pasos - desde));
    let mut cual = HECHO;
    let mut dicho = Vec::new();
    for i in 0..pasos {
        for (k, cuando) in (moviles..3).zip(actualiza) {
            if i == cuando {
                m.poner_version(k, NUEVA);
                dicho.push(format!("nuevo {k}"));
            }
        }
        if cambia == Some(i) {
            m.propiedad(0, &nota, "estado", json!("revisado"));
            cual = REVISADO;
            dicho.push("0 lo cambia".into());
            if x.de(3) == 0 {
                cual = CUALQUIERA;
            } else {
                // Los que tuvieran el viejo se enteran por el.
                for b in 1..=3 - moviles {
                    m.vuelta(0, b, [None, None]).unwrap();
                    dicho.push(format!("0->{b}"));
                }
            }
        }
        let (a, b) = arista(x.de(6));
        m.vuelta(a, b, [None, None]).unwrap();
        dicho.push(format!("{a}->{b}{}", resumen(&m, &nota)));
    }
    for (a, b) in [(0, 1), (1, 2), (2, 0)] {
        m.vuelta(a, b, [None, None]).unwrap();
        dicho.push(format!("{a}->{b}{}", resumen(&m, &nota)));
    }
    al_dia(&m);
    comprobar_que_siguen(&m, &nota, cual, &format!("{semilla}: {}", dicho.join(" ")))
}

fn sin_fallos(que: &str, l: impl Iterator<Item = Result<(), String>>) {
    let l: Vec<Result<(), String>> = l.collect();
    let fallos: Vec<String> = l.iter().filter_map(|r| r.clone().err()).collect();
    println!("== {que}: {} casos, {} fallos", l.len(), fallos.len());
    assert!(fallos.is_empty(), "{}", fallos.join("\n"));
}

fn en_fila() -> MutexGuard<'static, ()> {
    let f = EN_FILA.lock().unwrap_or_else(|e| e.into_inner());
    diario::poner_activo(true);
    f
}

/// El caso que lo destapo: un movil se las quita al PC de antes, el PC se
/// actualiza y lo primero que hace es verse con el otro movil.
#[test]
fn un_pc_al_que_se_las_quitaron_no_las_borra_en_los_demas_al_actualizarse() {
    let _f = en_fila();
    // 0->2 o 2->0, y luego 1->2 o 2->1.
    let casos = [2 + 6 * 4, 2 + 6 * 5, 3 + 6 * 4, 3 + 6 * 5];
    sin_fallos("el caso", casos.into_iter().map(|c| un_pc(c, 1)));
    let (m, nota) = con_propiedades("se-las-quitan", 2);
    m.vuelta(0, 2, [None, None]).unwrap();
    assert_eq!(las_de(&m, 2, &nota), [None, None], "si no, no prueba nada");
}

#[test]
fn da_igual_en_que_orden_se_actualicen_y_se_vean() {
    let _f = en_fila();
    sin_fallos("dos moviles", (1..=8).map(|s| al_azar(s, 2)));
    sin_fallos("dos PC", (1..=12).map(|s| al_azar(s, 1)));
}

/// Lo que se quita con todos al dia no vuelve, aunque un PC recuperara
/// antes las suyas y aun no se hubiera visto con todos.
#[test]
fn lo_que_se_quita_despues_de_actualizar_no_vuelve() {
    let _f = en_fila();
    for primero in [0, 1] {
        let (m, nota) = con_propiedades(&format!("quitar-{primero}"), 2);
        m.vuelta(0, 2, [None, None]).unwrap();
        m.poner_version(2, NUEVA);
        m.vuelta(2, primero, [None, None]).unwrap();
        let hecho = Some(HECHO.to_string());
        assert_eq!(las_de(&m, 2, &nota), [hecho.clone(), hecho.clone()]);
        // En el PC, y con el otro movil aun sin ver con `bases1`.
        let d = m.d(2);
        let mut l = d.leer_mensajes();
        for x in &mut l {
            if let Json::Objeto(o) = x {
                o.quitar("propiedades");
            }
        }
        d.escribir_mensajes(&l).unwrap();
        m.vuelta(2, 1 - primero, [None, None]).unwrap();
        al_dia(&m);
        for x in 0..3 {
            assert_eq!(las_de(&m, x, &nota), [None, hecho.clone()], "{primero} {x}");
        }
    }
}

/// Lo de [con_propiedades] con dos moviles y un archivo del PC con el que
/// ponerse al dia.
fn con_un_archivo(etiqueta: &str) -> (Arc<Mundo>, String, String) {
    let rel = std::cell::OnceCell::new();
    let (m, nota) = con_propiedades_y(etiqueta, 2, &|m| {
        let _ = rel.set(m.adjunta(2, "p1", 300, 9).1);
    });
    (m, nota, rel.into_inner().unwrap())
}

/// **El movil `x` se pone al dia con un archivo del PC** (Android
/// `PonerseAlDia.kt`), y el PC 0.25.32 lo da por una vuelta con `bases1` del
/// chat entero sin haberlo mirado.
fn marca_falsa(m: &Arc<Mundo>, x: usize, rel: &str) {
    let (a, b) = (m.d(x), m.d(2));
    let como = Como {
        caps_dirige: &m.sabe(x),
        caps_responde: &m.sabe(2),
        ..Como::default()
    };
    conectado(&a, &b, false, None, &m.reloj, como, |s| {
        crate::al_dia::traer(s, "p1", rel, m.reloj.ahora(), &mut Hecho::default())
    })
    .unwrap();
    let f = b
        .sincro()
        .join("bases1")
        .join(format!("{}.json", disco::limpio(&m.id(x))));
    let mut con: serde_json::Value = std::fs::read(&f)
        .ok()
        .and_then(|t| serde_json::from_slice(&t).ok())
        .unwrap_or_else(|| json!({"con": []}));
    let l = con["con"].as_array_mut().unwrap();
    if !l.contains(&json!("p1")) {
        l.push(json!("p1"));
    }
    disco::escribir_atomico(&f, con.to_string().as_bytes()).unwrap();
}

/// **Un PC que ya trae la marca falsa de la 0.25.32**: una vuelta antes de
/// actualizar, la marca (de un movil o del otro), quiza otra vuelta aun con la
/// 0.25.32 (`entre`), y se pone esta. 72 sin ella y 432 con ella.
fn ya_marcado(caso: usize, con_otra: bool) -> Result<(), String> {
    let (m, nota, rel) = con_un_archivo(&format!("marcado-{con_otra}-{caso}"));
    let marca = caso / 36 % 2;
    let mut dicho = vec![format!("marca {marca}")];
    let mut va = |k: usize| {
        let (a, b) = arista(k);
        m.vuelta(a, b, [None, None]).unwrap();
        dicho.push(format!("{a}->{b}{}", resumen(&m, &nota)));
        (a, b)
    };
    va(caso % 6);
    m.poner_version(2, NUEVA);
    m.es(2, Aparato::Pc32);
    marca_falsa(&m, marca, &rel);
    if con_otra {
        let (a, b) = arista(caso / 72);
        // Con el de la marca, ahi mismo se perdian: ya no hay que salvar.
        if a + b == marca + 2 {
            return Ok(());
        }
        va(caso / 72);
    }
    m.es(2, Aparato::Este);
    va(caso / 6 % 6);
    al_dia(&m);
    comprobar_que_siguen(&m, &nota, HECHO, &dicho.join(" "))
}

#[test]
fn la_marca_falsa_de_la_0_25_32_no_borra_nada_en_ningun_orden() {
    let _f = en_fila();
    sin_fallos("ya marcado", (0..72).map(|c| ya_marcado(c, false)));
}

/// Lo quitado a proposito cuando ya se hablaban con `bases1` sigue quitado
/// al poner esta version, con marca falsa de por medio o sin ella.
#[test]
fn lo_quitado_con_bases1_en_la_0_25_32_no_vuelve_al_actualizar() {
    let _f = en_fila();
    for caso in 0..8 {
        let (falsa, quien, primero) = (caso & 1, caso >> 1 & 1, caso >> 2 & 1);
        let (m, nota, rel) = con_un_archivo(&format!("quitado-32-{caso}"));
        m.poner_version(2, NUEVA);
        m.es(2, Aparato::Pc32);
        al_dia(&m);
        // Quien lo quita: el PC o un movil. Y una vuelta entre medias.
        let d = m.d(if quien == 0 { 2 } else { 0 });
        let mut l = d.leer_mensajes();
        for x in &mut l {
            if let Json::Objeto(o) = x {
                o.quitar("propiedades");
            }
        }
        d.escribir_mensajes(&l).unwrap();
        if quien == 1 {
            m.vuelta(0, 2, [None, None]).unwrap();
        }
        if falsa == 1 {
            marca_falsa(&m, 1, &rel);
        }
        m.es(2, Aparato::Este);
        m.vuelta(2, primero, [None, None]).unwrap();
        al_dia(&m);
        for x in 0..3 {
            assert_eq!(las_de(&m, x, &nota)[0], None, "{caso} {x}");
        }
    }
}

/// Se perdieron ya en el movil de la marca y en el PC, pero el otro movil las
/// conserva: vuelven a todos si el PC lo ve antes que el de la marca. (Si se
/// ven antes los dos moviles, entre ellos ya es un borrado y no hay remedio.)
#[test]
fn lo_ya_perdido_vuelve_si_un_movil_aun_las_tiene() {
    let _f = en_fila();
    let (m, nota, rel) = con_un_archivo("ya-perdido");
    m.vuelta(1, 2, [None, None]).unwrap();
    m.poner_version(2, NUEVA);
    m.es(2, Aparato::Pc32);
    marca_falsa(&m, 0, &rel);
    m.vuelta(0, 2, [None, None]).unwrap();
    assert_eq!(las_de(&m, 0, &nota)[0], None, "si no, no prueba nada");
    m.es(2, Aparato::Este);
    m.vuelta(2, 1, [None, None]).unwrap();
    m.vuelta(2, 0, [None, None]).unwrap();
    al_dia(&m);
    for x in 0..3 {
        assert_eq!(las_de(&m, x, &nota)[0].as_deref(), Some(HECHO), "{x}");
    }
}

#[test]
#[ignore = "larga: con otra vuelta en la 0.25.32"]
fn la_marca_falsa_y_otra_vuelta_antes_de_actualizar() {
    let _f = en_fila();
    let casos = semillas(432).map(|s| (s as usize - 1) % 432);
    sin_fallos("ya marcado y otra", casos.map(|c| ya_marcado(c, true)));
}

/// `PINDESK_PRIMERA` y `PINDESK_SEMILLAS` las reparten: 36 + 216 + 1296.
#[test]
#[ignore = "larga: todas las combinaciones"]
fn un_pc_en_todos_los_ordenes() {
    let _f = en_fila();
    let casos = semillas(1548).map(|s| match s as usize - 1 {
        k @ ..36 => (k, 1),
        k @ ..252 => (k - 36, 2),
        k => ((k - 252) % 1296, 3),
    });
    sin_fallos("un PC, todos los ordenes", casos.map(|(k, n)| un_pc(k, n)));
}

#[test]
#[ignore = "larga: muchas semillas"]
fn actualizar_al_azar_muchas_semillas() {
    let _f = en_fila();
    sin_fallos("dos moviles", semillas(300).map(|s| al_azar(s, 2)));
    sin_fallos("dos PC", semillas(300).map(|s| al_azar(s, 1)));
}

/// **Un lector no cambia los adjuntos de una coleccion de solo lectura**, ni
/// dirigiendo ni respondiendo, por trozos o como siempre; pero devuelve el
/// que el dueno perdio, y en un chat corriente no hay lectores.
#[test]
fn un_lector_no_cambia_los_archivos_de_la_coleccion() {
    let _f = en_fila();
    for (tope, de_antes) in [(70_000, 0), (900, 0), (1_300_000, 0), (1_300_000, 1)] {
        for dirige in [0, 1] {
            let m = Mundo::nuevo(&format!("lector-{tope}-{de_antes}-{dirige}"), true);
            m.ap[1].sin_trozos.store(de_antes, Ordering::SeqCst);
            let (_, suyo) = m.adjunta(0, COL, tope, 3);
            let (_, comun) = m.adjunta(0, "p1", tope, 4);
            let base = json!({"doc": "basedatos", "formato": 1, "k": "cab", "nombre": "N",
                "propietario": format!("ap:{}", m.id(0)), "soloLectura": true});
            retocar(&m.d(0), "base", &crate::canonico::de(&base.to_string()));
            al_dia(&m);
            let lee = |x: usize, rel: &str| std::fs::read(m.d(x).raiz().join(rel)).ok();
            let del_dueno = lee(0, &suyo);
            assert!(del_dueno.is_some() && lee(1, &suyo) == del_dueno);
            m.reloj.tic();
            binario(&m.d(1), &suyo, tope, 98);
            let nuevo = binario(&m.d(1), &comun, tope, 99);
            for (a, b) in [(dirige, 1 - dirige), (1 - dirige, dirige)] {
                m.vuelta(a, b, [None, None]).unwrap();
                assert!(lee(0, &suyo) == del_dueno, "{tope} {de_antes} {dirige}");
                assert!(lee(0, &comun).as_ref() == Some(&nuevo));
            }
            // El dueno lo cambia: al lector le llega.
            m.reloj.tic();
            let otro = binario(&m.d(0), &suyo, tope, 5);
            m.vuelta(dirige, 1 - dirige, [None, None]).unwrap();
            assert!(lee(1, &suyo).as_ref() == Some(&otro));
            m.vuelta(1 - dirige, dirige, [None, None]).unwrap();
            // Y si lo pierde, el lector se lo devuelve.
            std::fs::remove_file(m.d(0).raiz().join(&suyo)).unwrap();
            m.vuelta(dirige, 1 - dirige, [None, None]).unwrap();
            assert!(lee(0, &suyo).as_ref() == Some(&otro), "{tope} {dirige}");
        }
    }
}
