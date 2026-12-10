//! **Las muestras de las capturas de la Microsoft Store** que no tenian
//! prueba propia: el visor de planos con un plano de planta medido y el del
//! modelo 3D con un edificio cortado por la caja de seccion. Pintan las
//! ventanas de verdad sin ensenarlas (`pindesk_cad::ventana::muestra` y
//! `pindesk_cad::ventana3d::muestra`) y dejan el PNG en `PINDESK_MUESTRAS`
//! (o la temporal), como las demas (ver `.github/workflows/capturas-tienda.yml`
//! y `tienda/ficha/capturas/componer.py`).
//!
//! Los ejemplos se hacen aqui ([`plano`], [`edificio`]): ningun binario en el
//! repositorio y ningun dato de este equipo.
//!
//! ```text
//! PINDESK_MUESTRAS=<carpeta> cargo test -p pindesk --bin pindesk muestra_del_plano_para_la_tienda -- --ignored --nocapture
//! PINDESK_MUESTRAS=<carpeta> cargo test -p pindesk --bin pindesk muestra_del_modelo_para_la_tienda -- --ignored --nocapture
//! ```

pub(crate) mod edificio;
pub(crate) mod plano;

use std::path::PathBuf;

use pindesk_store::{Catalogo, Idioma};

/// El tamano de las muestras: el de una ventana grande en una pantalla de
/// 1080p (con la barra encima, unos 1600 x 900).
const ANCHO: u32 = 1600;
const ALTO: u32 = 844;

/// Una carpeta propia y vacia en la temporal para los ejemplos.
fn carpeta(nombre: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "pindesk-muestra-tienda-{nombre}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("carpeta");
    d
}

/// Deja la muestra en `PINDESK_MUESTRAS` (o la temporal) como PNG.
fn guardar(nombre: &str, (ancho, alto, pixeles): (u32, u32, Vec<u8>)) {
    // Algo pintado de verdad: muchos colores, no un fondo liso.
    let colores: std::collections::HashSet<&[u8]> = pixeles.chunks(4).collect();
    assert!(
        colores.len() > 200,
        "{nombre}: casi vacia ({})",
        colores.len()
    );
    let png = pindesk_codec::imagen::codificar_png(&pindesk_codec::ImagenRgba {
        ancho,
        alto,
        pixeles,
    })
    .expect("png");
    let dir = std::env::var_os("PINDESK_MUESTRAS")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&dir).expect("carpeta");
    let ruta = dir.join(format!("{nombre}.png"));
    std::fs::write(&ruta, png).expect("escribe");
    println!("{nombre}: {}", ruta.display());
}

/// **El visor de planos**: el departamento tipo de la Obra Miraflores en
/// oscuro, con el ancho y el fondo de la sala medidos y el largo del
/// dormitorio midiendose (el enganche en verde y la pista abajo).
#[test]
#[ignore = "necesita Direct3D; genera la muestra de la Store"]
fn muestra_del_plano_para_la_tienda() {
    let d = carpeta("plano");
    let ruta = d.join("Obra Miraflores - Planta 302.dxf");
    std::fs::write(&ruta, plano::dxf()).expect("dxf");
    let (m, _) = pindesk_cad::convertir::convertir_fichero(&ruta).expect("plano");
    let t = Catalogo::nuevo(Idioma::Espanol);
    let pista = t.t("cad-plano-pista-acotar");
    let nombre = crate::plano_cad::nombre_para_la_barra(&ruta);
    let x = pindesk_cad::ventana::muestra::Muestra {
        nombre: &nombre,
        tipo: crate::plano_cad::tipo_de_archivo(&ruta),
        ancho: ANCHO,
        alto: ALTO,
        e: 1.0,
        claro: false,
        vista: Some(plano::VISTA),
        medidas: vec![plano::MEDIDA.to_vec()],
        midiendo: Some((plano::MIDIENDO.0.to_vec(), plano::MIDIENDO.1)),
        pista: &pista,
        riel: &["marcador", "anotar", "marcos"],
    };
    let img = pindesk_cad::ventana::muestra::pintar(&m, &x).expect("pinta");
    guardar("plano-dxf-cotas", img);
    let _ = std::fs::remove_dir_all(&d);
}

/// **El visor del modelo 3D**: el edificio de la Obra Miraflores desde el
/// sureste, cortado por la caja de seccion (sin la esquina este ni el
/// ultimo piso: se ven las losas, la escalera y las columnas por dentro),
/// con el tirador de arriba cogido, el panel de niveles abierto y una
/// columna elegida con sus datos.
#[test]
#[ignore = "necesita Direct3D; genera la muestra de la Store"]
fn muestra_del_modelo_para_la_tienda() {
    let d = carpeta("modelo");
    let ruta = d.join("Obra Miraflores.ifc");
    std::fs::write(&ruta, edificio::ifc()).expect("ifc");
    let m = pindesk_bim::convertir_fichero(&ruta).expect("modelo");
    let columna = edificio::nombre_columna(2, 1, 3);
    let elegido = m
        .elementos
        .iter()
        .position(|e| e.nombre == columna)
        .map(|i| i as u32);
    assert!(elegido.is_some(), "no esta {columna}");
    let ui = crate::modelo_bim::textos(Idioma::Espanol);
    let nombre = crate::plano_cad::nombre_para_la_barra(&ruta);
    let x = pindesk_cad::ventana3d::muestra::Muestra3d {
        nombre: &nombre,
        tipo: crate::plano_cad::tipo_de_archivo(&ruta),
        ancho: ANCHO,
        alto: ALTO,
        e: 1.0,
        claro: true,
        rumbo: -0.85,
        altura: 0.42,
        acercar: 0.92,
        seccion: Some([0.0, 0.0, 0.0, 0.7, 1.0, 0.78]),
        cara: Some(5),
        elegido,
        panel: true,
        ui: &ui,
        riel: &["marcador", "paseo", "piezas", "medir"],
    };
    let img = pindesk_cad::ventana3d::muestra::pintar(&m, &x).expect("pinta");
    guardar("modelo-ifc-seccion", img);
    let _ = std::fs::remove_dir_all(&d);
}
