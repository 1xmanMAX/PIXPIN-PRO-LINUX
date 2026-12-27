//! Dos y tres equipos de verdad en este proceso, cada uno con su carpeta y su
//! [`Servicio`], hablando por 127.0.0.1. Sin mDNS ni baliza (las pruebas
//! correrian unas con otras): se encuentran por el enlace y la direccion.

use super::*;
use pindesk_proyecto::{almacen, cuaderno, mini};

struct Equipo {
    s: Arc<Servicio>,
    raiz: PathBuf,
}

impl Drop for Equipo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.raiz);
    }
}

fn equipo(nombre: &str) -> Equipo {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let raiz = std::env::temp_dir().join(format!(
        "pindesk-sincro-linux-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&raiz);
    std::fs::create_dir_all(&raiz).unwrap();
    let mut i = grupo::identidad(&raiz).unwrap();
    i.yo.nombre = nombre.into();
    for m in &mut i.miembros {
        m.nombre = nombre.into();
    }
    i.guardar(&raiz).unwrap();
    Equipo {
        s: Servicio::nuevo(&raiz, false, Box::new(|_| {})),
        raiz,
    }
}

/// Espera a que `f` sea verdad; si no llega, dice que se esperaba.
#[track_caller]
fn hasta(que: &str, segundos: u64, f: impl Fn() -> bool) {
    let fin = Instant::now() + Duration::from_secs(segundos);
    while !f() {
        assert!(Instant::now() < fin, "no llegó: {que}");
        std::thread::sleep(Duration::from_millis(40));
    }
}

impl Equipo {
    fn puerto(&self) -> u16 {
        self.s.puerto.load(Ordering::SeqCst)
    }

    fn quieto(&self) -> bool {
        self.s.marcha().trabajo.is_none()
    }

    /// Crea el grupo y da su codigo, ya escuchando.
    fn con_grupo(&self) -> String {
        self.s.crear_grupo();
        hasta("escuchar", 20, || self.puerto() != 0);
        self.s.foto().codigo.unwrap()
    }

    fn unirse_a(&self, otro: &Equipo, codigo: &str) {
        self.s
            .unirse(codigo, &format!("127.0.0.1:{}", otro.puerto()));
        hasta("unirse y sincronizar", 40, || {
            self.quieto() && self.s.foto().filas.iter().any(|f| f.miembro.ultima_vez > 0)
        });
    }

    fn nombres(&self) -> Vec<String> {
        let mut v: Vec<String> = crate::chat::proyectos(&self.raiz)
            .into_iter()
            .map(|p| p.nombre)
            .collect();
        v.sort();
        v
    }

    fn chat(&self, nombre: &str) -> Option<String> {
        crate::chat::proyectos(&self.raiz)
            .into_iter()
            .find(|p| p.nombre == nombre)
            .map(|p| p.id)
    }

    fn textos(&self, nombre: &str) -> Vec<String> {
        self.chat(nombre)
            .map(|id| {
                crate::chat::mensajes(&self.raiz, &id)
                    .into_iter()
                    .map(|m| m.texto)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn mandar(&self) {
        self.s.sincronizar_ya();
        std::thread::sleep(Duration::from_millis(50));
        hasta("acabar la vuelta", 60, || self.quieto());
    }
}

#[test]
fn se_une_con_el_codigo_y_los_chats_con_sus_archivos_pasan_en_los_dos_sentidos() {
    let a = equipo("Linux de casa");
    let b = equipo("Portátil");
    let obra = crate::chat::crear(&a.raiz, "Obra").unwrap();
    crate::chat::escribir(&a.raiz, &obra, "hola desde casa").unwrap();
    let foto = a.raiz.join("plano.pdf");
    std::fs::write(&foto, vec![7u8; 300_000]).unwrap();
    crate::chat::adjuntar(&a.raiz, &obra, &foto).unwrap();
    let tesis = crate::chat::crear(&b.raiz, "Tesis").unwrap();
    crate::chat::escribir(&b.raiz, &tesis, "del portátil").unwrap();

    let codigo = a.con_grupo();
    b.unirse_a(&a, &codigo);

    let (bien, dicho) = b.s.marcha().ultimo.map(|(t, b)| (b, t)).unwrap();
    assert!(bien, "{dicho}");
    assert!(
        b.nombres().contains(&"Obra".to_string()),
        "{:?}",
        b.nombres()
    );
    assert!(
        a.nombres().contains(&"Tesis".to_string()),
        "{:?}",
        a.nombres()
    );
    assert!(b.textos("Obra").contains(&"hola desde casa".to_string()));
    assert!(a.textos("Tesis").contains(&"del portátil".to_string()));
    let id = b.chat("Obra").unwrap();
    let llegado = almacen::carpeta(&b.raiz, &id)
        .join("archivos")
        .join("plano.pdf");
    assert_eq!(std::fs::read(llegado).unwrap(), vec![7u8; 300_000]);
    // Los dos se ven, con su nombre y conectados.
    let f = b.s.foto();
    assert_eq!(f.filas[0].miembro.nombre, "Linux de casa");
    assert!(f.filas[0].contesta);
    assert_eq!(a.s.foto().filas[0].miembro.nombre, "Portátil");
}

#[test]
fn el_enlace_del_qr_lleva_todo_y_uno_caducado_se_dice() {
    let a = equipo("Casa");
    a.con_grupo();
    let e = emparejar::Enlace::leer(&a.s.enlace().unwrap()).unwrap();
    assert_eq!(e.puerto, a.puerto());
    assert_eq!(e.nombre, "Casa");
    let b = equipo("Otro");
    let viejo = emparejar::Enlace {
        expira: Some(ahora_utc_ms() - 60 * 60_000),
        ..e
    };
    b.s.unirse(&viejo.texto(), "");
    let (texto, bien) = b.s.marcha().ultimo.unwrap();
    assert!(!bien && texto.contains("caducó"), "{texto}");
    // Y un codigo que no lo es, sin salir a la red.
    b.s.unirse("hola", "");
    assert!(b.s.marcha().ultimo.unwrap().0.contains("diez"));
    assert!(b.quieto());
}

#[test]
fn caso_negativo_con_otro_codigo_no_entra_y_se_explica() {
    let a = equipo("Casa");
    a.con_grupo();
    let b = equipo("Intruso");
    let clave = pindesk_sincro::grupo::nuevo_codigo(|n| red::azar_menor_que(n).unwrap());
    b.s.unirse(&clave, &format!("127.0.0.1:{}", a.puerto()));
    hasta("el no", 30, || b.quieto() && b.s.marcha().ultimo.is_some());
    let (texto, bien) = b.s.marcha().ultimo.unwrap();
    assert!(!bien && texto.contains("código"), "{texto}");
    assert!(b.s.foto().codigo.is_none());
    assert!(a.s.foto().filas.is_empty());
}

#[test]
fn una_tarea_tachada_llega_sola_en_un_par_de_segundos() {
    let a = equipo("Casa");
    let b = equipo("Portátil");
    let id = crate::chat::guardados(&a.raiz).unwrap();
    let doc = mini::anadir_el(
        &mini::escribir_tareas("Tareas", &[]),
        "comprar cemento",
        mini::Fecha::de_dias(20_000),
    );
    let sello = crate::chat::sello(&a.raiz, &id).unwrap();
    let mut m = cuaderno::Mensaje::miniapp("tareas", "Tareas", &doc, &sello);
    cuaderno::anadir(&almacen::carpeta(&a.raiz, &id), &m).unwrap();
    let codigo = a.con_grupo();
    b.unirse_a(&a, &codigo);
    let guardados = |e: &Equipo| {
        let id = crate::chat::guardados(&e.raiz).unwrap();
        crate::chat::mensajes(&e.raiz, &id)
            .into_iter()
            .find(|m| m.miniapp.as_deref() == Some("tareas"))
            .map(|m| mini::leer_tareas(&m.texto)[0].hecha)
    };
    assert_eq!(guardados(&b), Some(false));
    // El que atendio sabe quien es el otro y que contesta.
    hasta("que se vean", 20, || {
        a.s.foto().filas.iter().any(|f| f.contesta) && a.quieto()
    });
    // Que pase la vuelta de «aparecio».
    std::thread::sleep(Duration::from_millis(1_500));
    hasta("calma", 30, || a.quieto() && b.quieto());

    m.texto = mini::alternar(&m.texto, 0);
    assert!(cuaderno::reemplazar(&almacen::carpeta(&a.raiz, &id), &m).unwrap());
    a.s.tareas_cambiadas(&id);
    let t = Instant::now();
    hasta("la tarea tachada", 15, || guardados(&b) == Some(true));
    eprintln!("la tarea tardó {:?}", t.elapsed());
}

#[test]
fn con_tres_lo_de_uno_llega_a_los_otros_en_una_pulsacion() {
    let a = equipo("A");
    let b = equipo("B");
    let c = equipo("C");
    let codigo = a.con_grupo();
    b.unirse_a(&a, &codigo);
    c.unirse_a(&a, &codigo);
    let id = crate::chat::crear(&c.raiz, "Solo en C").unwrap();
    crate::chat::escribir(&c.raiz, &id, "para todos").unwrap();
    a.mandar();
    hasta("en B", 20, || {
        b.textos("Solo en C").contains(&"para todos".to_string())
    });
    assert!(a.nombres().contains(&"Solo en C".to_string()));
}

#[test]
fn salir_del_grupo_no_borra_nada_y_deja_de_atender() {
    let a = equipo("Casa");
    let b = equipo("Portátil");
    let id = crate::chat::crear(&a.raiz, "Obra").unwrap();
    crate::chat::escribir(&a.raiz, &id, "hola").unwrap();
    let codigo = a.con_grupo();
    b.unirse_a(&a, &codigo);
    a.s.salir_del_grupo();
    hasta("salir", 5, || a.s.tomar().grupo.is_none());
    assert!(a.s.foto().codigo.is_none());
    assert_eq!(a.textos("Obra"), vec!["hola".to_string()]);
    b.mandar();
    let (texto, bien) = b.s.marcha().ultimo.unwrap();
    assert!(!bien && texto.contains("Ninguno"), "{texto}");
}

#[test]
fn la_direccion_escrita_a_mano() {
    assert_eq!(direccion_escrita("  ", 1), None);
    assert_eq!(
        direccion_escrita(" 192.168.1.20 ", 47474),
        Some(("192.168.1.20".into(), 47474))
    );
    assert_eq!(
        direccion_escrita("192.168.1.20:5000", 1),
        Some(("192.168.1.20".into(), 5000))
    );
    assert_eq!(direccion_escrita("fe80::1", 9), Some(("fe80::1".into(), 9)));
}
