//! Prueba a mano de editar un croquis 3D, sin la app:
//! `cargo run -p pindesk-cad --example croquis -- <croquis.gz> [guion]`.
//!
//! Guarda encima del fichero (sin juntar: eso es de la app). El guion mueve
//! el raton y las teclas de la ventana, una orden por linea: `clic x y`,
//! `arrastra x0 y0 x1 y1`, `gira x0 y0 x1 y1` (con el derecho), `mueve x y`,
//! `tecla <codigo>`, `escribe <texto>`, `espera <ms>`, `orden <numero de menu>` y `cierra`.
//!
//! Los modelos y lo que se traiga se buscan al lado del croquis:
//! `modelo.malla`, y de imagen un tablero.
#[cfg(not(windows))]
fn main() {
    eprintln!("el visor es solo de Windows");
}

#[cfg(windows)]
fn main() {
    use pindesk_cad::croquis::modelo_del_movil::Malla;
    use pindesk_cad::croquis::{malla, vista};
    use pindesk_cad::ventana3d::{
        Barra3d, ComoQuedo, Edicion, Extras, QueTraer, TextosMesa, Traido, ver_con_barra,
    };
    use pindesk_sincro::croquis::{Documento, a_gz};
    use std::sync::Arc;

    let _ = tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .try_init();
    let ruta = std::path::PathBuf::from(std::env::args().nth(1).expect("falta el croquis"));
    let documento = match std::fs::read(&ruta) {
        Ok(b) => Documento::leer(&b).expect("no es un croquis"),
        Err(_) => Documento::nuevo(),
    };
    if let Some(g) = std::env::args().nth(2) {
        let g = std::fs::read_to_string(g).expect("falta el guion");
        std::thread::spawn(move || guion(&g));
    }
    let c = vista(&documento);
    let al_lado = ruta.with_file_name("modelo.malla");
    let modelo = std::fs::read(al_lado).ok().and_then(|b| Malla::leer(&b));
    let recursos = Arc::new(AlLado(modelo.map(Arc::new)));
    let traido = recursos.0.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = tx.send(Ok(malla::a_modelo_de_la_mesa(&c, &*recursos)));
    let extras = Extras {
        claro: Some(malla::abre_claro(&c)),
        encuadre: malla::caja_de_lo_dibujado(&c, [0.0; 3]).map(|k| k.map(f64::from)),
        ..Default::default()
    };
    let edicion = Edicion {
        documento,
        textos: TextosMesa {
            tinta: "Tinta".into(),
            hojas: "Hojas".into(),
            capa: "Capa".into(),
            pinceles: ["Redonda", "Cuadrada", "Cuchilla", "Resaltador"].map(Into::into),
            materiales: ["Lisa", "Lapiz", "Luz", "Rayada", "Cruzada", "Puntos"].map(Into::into),
            ..Default::default()
        },
        recursos,
        traer: Arc::new(move |que, _| {
            Ok(match que {
                QueTraer::Imagen => Some(Traido::Imagen {
                    ruta: "pixpin:files/pins/tablero.png".into(),
                    proporcion: 0.5,
                }),
                QueTraer::Modelo => traido.as_ref().map(|m| Traido::Modelo {
                    ruta: "pixpin:files/croquis3d/modelos/modelo.malla".into(),
                    nombre: "Modelo".into(),
                    caja: m.caja(),
                    triangulos: m.cuantos(),
                }),
            })
        }),
        guardar: Box::new(move |t| {
            let hecho = a_gz(t).and_then(|b| pindesk_sincro::disco::escribir_atomico(&ruta, &b));
            eprintln!("guardado: {} letras, {hecho:?}", t.len());
            match hecho {
                Ok(()) => ComoQuedo::Bien,
                Err(e) => ComoQuedo::Aviso(e.to_string()),
            }
        }),
        llegado: Box::new(|| None),
        empezar: true,
    };
    let barra = Barra3d {
        sobrepuesto: None,
        edicion: Some(edicion),
        ..Default::default()
    };
    if let Err(e) = ver_con_barra("Croquis", barra, rx, Default::default(), extras) {
        eprintln!("error: {e}");
    }
}

/// La malla de al lado, y un tablero por foto.
#[cfg(windows)]
struct AlLado(Option<std::sync::Arc<pindesk_cad::croquis::modelo_del_movil::Malla>>);

#[cfg(windows)]
impl pindesk_cad::croquis::malla::Recursos for AlLado {
    fn foto(&self, _: &str) -> Option<std::sync::Arc<pindesk_cad::croquis::malla::Foto>> {
        let rgba = (0..64 * 32).flat_map(|i: u32| {
            let si = (i % 64 / 8 + i / 64 / 8) % 2 == 0;
            if si {
                [230, 120, 40, 255]
            } else {
                [250, 240, 220, 255]
            }
        });
        Some(std::sync::Arc::new(pindesk_cad::croquis::malla::Foto {
            ancho: 64,
            alto: 32,
            rgba: rgba.collect(),
        }))
    }
    fn malla(
        &self,
        _: &str,
    ) -> Option<std::sync::Arc<pindesk_cad::croquis::modelo_del_movil::Malla>> {
        self.0.clone()
    }
}

#[cfg(windows)]
fn guion(texto: &str) {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{PCWSTR, w};
    let duerme = |ms: u64| std::thread::sleep(std::time::Duration::from_millis(ms));
    let manda = |m: u32, a: usize, l: isize| {
        // SAFETY: busca la ventana de este proceso y le pone un mensaje.
        unsafe {
            if let Ok(v) = FindWindowW(w!("PinDeskModelo3d"), PCWSTR::null()) {
                let _ = PostMessageW(Some(v), m, WPARAM(a), LPARAM(l));
            }
        }
        duerme(25);
    };
    let en = |x: i64, y: i64| ((y << 16) | (x & 0xffff)) as isize;
    let raton = |v: &[i64], baja: u32, sube: u32, boton: usize| {
        let (a, b) = ((v[0], v[1]), (v[v.len() - 2], v[v.len() - 1]));
        manda(WM_MOUSEMOVE, 0, en(a.0, a.1));
        manda(baja, boton, en(a.0, a.1));
        if a != b {
            for i in 1..=12 {
                let (x, y) = (a.0 + (b.0 - a.0) * i / 12, a.1 + (b.1 - a.1) * i / 12);
                manda(WM_MOUSEMOVE, boton, en(x, y));
            }
        }
        manda(sube, 0, en(b.0, b.1));
    };
    for l in texto.lines() {
        let (que, resto) = l.trim().split_once(' ').unwrap_or((l.trim(), ""));
        let v: Vec<i64> = resto
            .split_whitespace()
            .filter_map(|x| x.parse().ok())
            .collect();
        match que {
            "clic" | "arrastra" => raton(&v, WM_LBUTTONDOWN, WM_LBUTTONUP, 1),
            "gira" => raton(&v, WM_RBUTTONDOWN, WM_RBUTTONUP, 2),
            "mueve" => manda(WM_MOUSEMOVE, 0, en(v[0], v[1])),
            "tecla" => manda(WM_KEYDOWN, v[0] as usize, 0),
            "escribe" => {
                for c in resto.encode_utf16() {
                    manda(WM_CHAR, usize::from(c), 0);
                }
            }
            "espera" => duerme(v[0] as u64),
            "orden" => manda(WM_COMMAND, v[0] as usize, 0),
            "cierra" => manda(WM_CLOSE, 0, 0),
            "" => {}
            otra => eprintln!("no se que es «{otra}»"),
        }
    }
}
