//! **El chat de un proyecto de obra, para la captura de la Store**: la
//! «Obra Miraflores» con una nota, dos fotos con su descripcion, una nota de
//! voz, el informe semanal en PDF y la tabla de materiales de la semana,
//! y algo a medio escribir en la caja. Todo hecho aqui (las fotos y el PDF
//! se pintan en la prueba): ningun dato de este equipo. Pintado con las
//! mismas funciones que la ventana y la GPU de verdad, a 1600 x 900.
//!
//! ```text
//! PINDESK_MUESTRAS=<carpeta> cargo test -p pindesk --bin pindesk muestra_del_chat_de_la_obra -- --ignored --nocapture --test-threads=1
//! ```

use pindesk_geom::Rect;
use pindesk_proyecto::almacen::{Ficha, Indice};
use pindesk_proyecto::{almacen, cuaderno, mini};
use pindesk_render::MotorRender;
use pindesk_render::fuera_de_pantalla::FueraDePantalla;
use pindesk_store::{Catalogo, Idioma, Ubicacion};

use super::{
    CLARO, Lista, Pinta, abrir_proyecto, disponer, fotos_del_historial, papel_de, pintar,
    pintar_historial, pintar_redaccion,
};

/// Un ruido estable (sin azar): textura para las fotos.
fn ruido(x: u32, y: u32) -> f32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xff) as f32 / 255.0
}

fn mezclar(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Una foto `w` x `h` pintada pixel a pixel por `color` (RGB de 0 a 255),
/// con un poco de grano, a PNG.
fn foto(w: u32, h: u32, color: impl Fn(f32, f32) -> [f32; 3]) -> Vec<u8> {
    let mut px = vec![255u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let c = color(x as f32 / w as f32, y as f32 / h as f32);
            let g = (ruido(x, y) - 0.5) * 10.0;
            let i = ((y * w + x) * 4) as usize;
            for k in 0..3 {
                px[i + k] = (c[k] + g).clamp(0.0, 255.0) as u8;
            }
        }
    }
    pindesk_codec::imagen::codificar_png(&pindesk_codec::ImagenRgba {
        ancho: w,
        alto: h,
        pixeles: px,
    })
    .expect("png")
}

/// **La losa armada**: el encofrado de madera con la malla de acero en
/// perspectiva, los separadores y la luz de la manana.
fn foto_de_la_losa() -> Vec<u8> {
    foto(720, 480, |u, v| {
        // Mas lejos arriba: la malla se aprieta.
        let fondo = 0.18 + v * 0.82;
        let x = (u - 0.5) / fondo + 0.5;
        let y = 1.0 / fondo;
        let madera = mezclar([150.0, 112.0, 70.0], [196.0, 152.0, 98.0], v);
        let veta = ((x * 9.0).rem_euclid(1.0) < 0.02) as u8 as f32;
        let mut c = mezclar(madera, [110.0, 80.0, 50.0], veta * 0.6);
        let paso = 0.075;
        let ancho = 0.0045 / fondo.max(0.3);
        let en = |t: f32| {
            let r = t.rem_euclid(paso) / paso;
            r < ancho / paso || r > 1.0 - ancho / paso
        };
        if en(x) || en(y * 0.32) {
            let brillo = 0.5 + 0.5 * ((x * 40.0 + y * 3.0).sin());
            c = mezclar([92.0, 58.0, 40.0], [150.0, 104.0, 78.0], brillo);
        }
        // Un separador amarillo de vez en cuando.
        let (cx, cy) = ((x / paso).round() * paso, (y * 0.32 / paso).round() * paso);
        if ((cx * 7.0 + cy * 3.0) * 10.0).round() as i32 % 7 == 0
            && (x - cx).abs() < 0.012
            && (y * 0.32 - cy).abs() < 0.012
        {
            c = [236.0, 190.0, 40.0];
        }
        // El cielo arriba del todo y una sombra suave en la esquina.
        if v < 0.12 {
            c = mezclar([170.0, 200.0, 232.0], c, v / 0.12);
        }
        let sombra = ((u - 0.85).max(0.0) * 3.0).min(0.35);
        mezclar(c, [40.0, 40.0, 50.0], sombra)
    })
}

/// **La estructura desde la calle**: el cielo, el esqueleto de concreto de
/// cinco pisos con sus huecos y la grua amarilla.
fn foto_de_la_estructura() -> Vec<u8> {
    foto(720, 480, |u, v| {
        let mut c = mezclar([120.0, 170.0, 225.0], [214.0, 230.0, 245.0], v * 1.4);
        // El edificio: de u 0.2 a 0.75, desde v 0.25 hasta el suelo.
        if (0.2..0.75).contains(&u) && v > 0.25 && v < 0.88 {
            let piso = ((v - 0.25) / 0.126).fract();
            let vano = ((u - 0.2) / 0.1375).fract();
            let losa = piso < 0.14;
            let columna = !(0.12..=0.88).contains(&vano);
            c = if losa || columna {
                mezclar([176.0, 176.0, 170.0], [140.0, 140.0, 136.0], u)
            } else {
                // Dentro, oscuro, con algun puntal.
                let puntal = (vano - 0.5).abs() < 0.015;
                if puntal {
                    [150.0, 120.0, 80.0]
                } else {
                    mezclar([62.0, 64.0, 70.0], [40.0, 42.0, 48.0], piso)
                }
            };
        }
        // La grua: el mastil y la pluma.
        let mastil = (0.8..0.815).contains(&u) && v > 0.05 && v < 0.88;
        let pluma = (0.05..0.065).contains(&v) && u > 0.35 && u < 0.95;
        let celosia = mastil && ((v * 120.0).fract() < 0.25);
        if (mastil && !celosia) || pluma {
            c = [236.0, 182.0, 30.0];
        }
        if (0.065..0.2).contains(&v) && (u - 0.45).abs() < 0.0015 {
            c = [60.0, 60.0, 60.0];
        }
        // El suelo de la obra.
        if v >= 0.88 {
            c = mezclar([150.0, 125.0, 95.0], [120.0, 98.0, 72.0], (v - 0.88) * 8.0);
        }
        c
    })
}

/// Un texto de PDF con las letras de WinAnsi (las tildes, en octal).
fn pdf_texto(t: &str) -> String {
    let mut s = String::new();
    for c in t.chars() {
        match c {
            '(' | ')' | '\\' => {
                s.push('\\');
                s.push(c);
            }
            c if c.is_ascii() => s.push(c),
            c if (c as u32) < 256 => s.push_str(&format!("\\{:03o}", c as u32)),
            _ => s.push('?'),
        }
    }
    s
}

/// **El informe semanal**, un PDF de una pagina (A4) hecho a mano: el
/// titulo, el avance por partida en barras y la tabla de la semana.
fn informe_pdf() -> Vec<u8> {
    let mut c = String::new();
    let mut texto = |x: f32, y: f32, tam: f32, negrita: bool, t: &str| {
        let f = if negrita { "F2" } else { "F1" };
        c.push_str(&format!(
            "BT /{f} {tam} Tf {x} {y} Td ({}) Tj ET\n",
            pdf_texto(t)
        ));
    };
    texto(56.0, 780.0, 20.0, true, "Informe semanal de avance N.º 14");
    texto(
        56.0,
        756.0,
        11.0,
        false,
        "Obra Miraflores · Edificio de 5 pisos · Semana del 30 nov al 6 dic",
    );
    let mut d = String::new();
    // La franja azul de la cabecera.
    d.push_str("0.16 0.48 0.89 rg 56 740 483 3 re f\n");
    texto(56.0, 712.0, 13.0, true, "Avance por partida");
    let partidas = [
        ("Movimiento de tierras", 1.0),
        ("Cimentación", 1.0),
        ("Estructura · pisos 1 a 3", 0.82),
        ("Estructura · pisos 4 y 5", 0.35),
        ("Albañilería", 0.18),
        ("Instalaciones", 0.1),
    ];
    for (k, (nombre, avance)) in partidas.iter().enumerate() {
        let y = 684.0 - k as f32 * 26.0;
        texto(56.0, y, 10.0, false, nombre);
        d.push_str(&format!("0.9 0.92 0.95 rg 230 {} 250 12 re f\n", y - 2.0));
        d.push_str(&format!(
            "0.16 0.48 0.89 rg 230 {} {} 12 re f\n",
            y - 2.0,
            250.0 * avance
        ));
        texto(488.0, y, 10.0, true, &format!("{:.0} %", avance * 100.0));
    }
    texto(56.0, 500.0, 13.0, true, "Concreto vaciado en la semana");
    let filas = [
        ("Elemento", "Volumen", "f'c", true),
        ("Losa aligerada piso 3", "38.5 m³", "210 kg/cm²", false),
        ("Vigas piso 3", "12.2 m³", "210 kg/cm²", false),
        ("Columnas piso 4", "6.8 m³", "280 kg/cm²", false),
        ("Total", "57.5 m³", "", true),
    ];
    for (k, (a, b, f, negrita)) in filas.iter().enumerate() {
        let y = 470.0 - k as f32 * 22.0;
        texto(60.0, y, 10.0, *negrita, a);
        texto(300.0, y, 10.0, *negrita, b);
        texto(420.0, y, 10.0, *negrita, f);
        d.push_str(&format!(
            "0.75 0.78 0.82 RG 0.5 w 56 {} m 539 {} l S\n",
            y - 7.0,
            y - 7.0
        ));
    }
    texto(56.0, 330.0, 13.0, true, "Observaciones");
    for (k, l) in [
        "· Probetas de la losa del piso 2 a 28 días: 236 kg/cm² (cumple).",
        "· Llegó el fierro para los pisos 4 y 5; se almacena en el lote norte.",
        "· Próximo vaciado: losa del piso 4, jueves 10 a las 8:00.",
    ]
    .iter()
    .enumerate()
    {
        texto(56.0, 306.0 - k as f32 * 18.0, 10.0, false, l);
    }
    texto(
        56.0,
        60.0,
        9.0,
        false,
        "Ing. residente: Lucía Torres · CIP 123456",
    );
    let contenido = format!("{d}{c}");
    let objetos = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R \
         /Resources << /Font << /F1 5 0 R /F2 6 0 R >> >> >>"
            .to_string(),
        format!(
            "<< /Length {} >>\nstream\n{contenido}endstream",
            contenido.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_string(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>"
            .to_string(),
    ];
    let mut pdf = String::from("%PDF-1.4\n");
    let mut donde = Vec::new();
    for (k, o) in objetos.iter().enumerate() {
        donde.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{o}\nendobj\n", k + 1));
    }
    let xref = pdf.len();
    pdf.push_str(&format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objetos.len() + 1
    ));
    for d in &donde {
        pdf.push_str(&format!("{d:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objetos.len() + 1
    ));
    pdf.into_bytes()
}

/// Los picos de una nota de voz de unos 40 segundos: una voz que habla
/// a rachas.
fn picos() -> Vec<i64> {
    (0..48)
        .map(|i| {
            let f = i as f32;
            let habla = 0.55 + 0.45 * (f * 0.37).sin() * (f * 0.11).cos();
            (habla * (0.6 + 0.4 * ruido(i, 7)) * 100.0) as i64
        })
        .collect()
}

#[test]
#[ignore = "necesita GPU; genera la muestra de la Store"]
fn muestra_del_chat_de_la_obra() {
    let raiz = std::env::temp_dir().join(format!("pindesk-muestra-obra-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    std::fs::create_dir_all(&raiz).unwrap();
    let u = Ubicacion::Portable { raiz: raiz.clone() };
    let ficha = Ficha {
        id: "miraflores".into(),
        nombre: "Obra Miraflores".into(),
        tocado: 1,
        ..Default::default()
    };
    Indice {
        proyectos: vec![ficha.clone()],
        ..Default::default()
    }
    .guardar(&raiz)
    .unwrap();
    let carpeta = almacen::carpeta(&raiz, &ficha.id);
    std::fs::create_dir_all(&carpeta).unwrap();
    let aparato = "PC";
    let mut numero = 0;
    let mut siguiente = || {
        numero += 1;
        numero
    };
    super::escribir_nota(
        &raiz,
        &ficha.id,
        aparato,
        "Vaciado de la losa del piso 3 confirmado para el jueves a las 8:00. La bomba llega a las 7:30.",
        super::descripcion::hora_sin_repetir(),
        siguiente(),
        None,
    )
    .unwrap();
    super::adjuntar_con_pie(
        &raiz,
        &ficha.id,
        aparato,
        "losa-piso-3.png",
        &foto_de_la_losa(),
        siguiente(),
        "Armado de la losa revisado: recubrimientos y separadores OK, lista para vaciar.",
        None,
    )
    .unwrap();
    super::adjuntar_con_pie(
        &raiz,
        &ficha.id,
        aparato,
        "estructura-desde-la-calle.png",
        &foto_de_la_estructura(),
        siguiente(),
        "Avance de la estructura desde la calle",
        None,
    )
    .unwrap();
    // La nota de voz, con su onda y lo que dice.
    let mut voz = super::adjuntar_en_proyecto(
        &raiz,
        &ficha.id,
        aparato,
        "Nota de voz.m4a",
        include_bytes!("../../recursos/ejemplos/comunes/melodia.m4a"),
        siguiente(),
    )
    .unwrap();
    voz.duracion_ms = 42_000;
    voz.resto.insert("picos".into(), serde_json::json!(picos()));
    voz.transcripcion = Some(
        "Ya llegó el camión del fierro para los pisos 4 y 5; lo dejamos en el lote norte.".into(),
    );
    cuaderno::reemplazar(&carpeta, &voz).unwrap();
    super::adjuntar_en_proyecto(
        &raiz,
        &ficha.id,
        aparato,
        "Informe semanal 14 - Obra Miraflores.pdf",
        &informe_pdf(),
        siguiente(),
    )
    .unwrap();
    // La tabla: los materiales de la semana, con su total.
    let soles = mini::gastos::Moneda::de_codigo("PEN").expect("moneda");
    let libro = mini::gastos::Libro {
        titulo: "Materiales de la semana".into(),
        moneda: soles,
        gastos: [
            ("Cemento Portland tipo I · 120 bolsas", 354_000),
            ("Fierro corrugado 1/2\" · 180 varillas", 892_050),
            ("Arena gruesa · 12 m³", 108_000),
            ("Piedra chancada 1/2\" · 10 m³", 132_000),
            ("Alquiler de mezcladora · 6 días", 45_000),
        ]
        .into_iter()
        .map(|(concepto, centimos)| mini::gastos::Gasto {
            concepto: concepto.into(),
            centimos,
        })
        .collect(),
    };
    let tabla = cuaderno::Mensaje::miniapp(
        mini::GASTOS,
        &libro.titulo,
        &mini::gastos::escribir(&libro),
        &cuaderno::Sello {
            cuando: super::descripcion::hora_sin_repetir(),
            numero: siguiente(),
            aparato: aparato.into(),
            proyecto: ficha.id.clone(),
        },
    );
    cuaderno::anadir(&carpeta, &tabla).unwrap();

    let textos = Catalogo::nuevo(Idioma::Espanol);
    let mut a = abrir_proyecto(&u, &ficha);
    assert_eq!(
        a.mensajes.len(),
        6,
        "{:?}",
        a.mensajes.iter().map(|m| &m.nombre).collect::<Vec<_>>()
    );
    a.borrador = "Probetas a 7 días: 214 kg/cm²".into();
    a.cursor.poner(&a.borrador, a.borrador.len(), false);

    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    let d3 = pindesk_capture::Dispositivo::nuevo().expect("GPU real");
    let motor = MotorRender::nuevo(d3.d3d()).expect("motor");
    let (ancho, alto) = (1600u32, 900u32);
    let destino = FueraDePantalla::nuevo(&motor, d3.d3d(), ancho, alto).expect("destino");
    // A 125 %: la ventana grande de un portatil, que se lee bien en pequeno.
    let escala = 125;
    let marco = Rect {
        x: 0,
        y: 0,
        ancho,
        alto,
    };
    let d = disponer(
        marco,
        escala,
        pindesk_ui::chat::ancho_inicial(ancho, escala),
        Some(&a),
    );
    let miniaturas = crate::miniaturas::Miniaturas::nuevo();
    let mut previas = crate::miniaturas::Miniaturas::con_lado(super::PREVIA_LADO);
    let fichas = super::muestra_lista::fichas(&ficha, &a, ahora);
    let orden = super::muestra_lista::orden(&fichas);
    let marcados = Default::default();
    // Unas vueltas: las vistas previas (las fotos, la pagina del PDF) llegan
    // de su hilo.
    for _ in 0..12 {
        let rutas = fotos_del_historial(&a, &d, escala);
        if !rutas.is_empty() {
            previas.asegurar(&rutas, &motor);
        }
        let lista = Lista {
            fichas: &fichas,
            orden: &orden,
            scroll: 0,
            sobre: None,
            elegida: Some(0),
            ahora,
            textos: &textos,
            busqueda: &crate::caja_texto::CajaLinea::nueva(),
            buscando: false,
            marcados: &marcados,
            raiz: std::path::Path::new(""),
            giro_sincro: 0.0,
            sincro_fallo: false,
            en_chats: None,
            sobre_mensaje: None,
            archivados: 0,
        };
        motor
            .dibujar(&destino.destino, |p| {
                pintar(
                    p,
                    &d,
                    &CLARO,
                    papel_de(0, true),
                    escala,
                    &textos,
                    None,
                    &lista,
                );
                a.zonas.borrow_mut().clear();
                let c = Pinta {
                    tema: &CLARO,
                    escala,
                    textos: &textos,
                    ahora,
                    miniaturas: &miniaturas,
                    previas: &previas,
                };
                let alto_texto =
                    (pindesk_ui::chat::REDACCION_TAM * escala as f32 / 100.0 * 1.3).ceil() as u32;
                a.alto_caja.set(alto_texto);
                pintar_historial(p, &d, &c, &a, papel_de(0, true));
                pintar_redaccion(p, &d, &c, &a, alto_texto);
            })
            .expect("fotograma");
        destino.esperar_gpu().expect("GPU");
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    let (w, hh, pixeles) = destino.leer_rgba().expect("leer");
    let png = pindesk_codec::imagen::codificar_png(&pindesk_codec::imagen::ImagenRgba {
        ancho: w,
        alto: hh,
        pixeles,
    })
    .expect("codificar");
    let salida = std::env::var_os("PINDESK_MUESTRAS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&salida).unwrap();
    let ruta = salida.join("chat-obra-miraflores.png");
    std::fs::write(&ruta, png).unwrap();
    println!("chat-obra-miraflores: {}", ruta.display());
    let _ = std::fs::remove_dir_all(&raiz);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_informe_es_un_pdf_entero_con_su_xref() {
        let b = informe_pdf();
        let s = String::from_utf8(b.clone()).expect("ascii");
        assert!(s.starts_with("%PDF-1.4"));
        assert!(s.ends_with("%%EOF\n"));
        // Cada desplazamiento de la tabla apunta a su objeto.
        let xref = s.rfind("xref\n").unwrap();
        for (k, l) in s[xref..].lines().skip(3).take(6).enumerate() {
            let donde: usize = l[..10].parse().unwrap();
            assert!(s[donde..].starts_with(&format!("{} 0 obj", k + 1)), "{k}");
        }
        // Las tildes en octal de WinAnsi; nada fuera.
        assert!(s.contains("Cimentaci\\363n"));
        assert!(!s.contains('?'));
    }

    #[test]
    fn las_fotos_tienen_color_y_no_son_lisas() {
        let png = foto_de_la_estructura();
        assert!(png.len() > 50_000, "{}", png.len());
        assert!(picos().iter().all(|p| (0..=100).contains(p)));
    }
}
