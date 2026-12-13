//! **La barra lateral de los marcos del PDF** (12-dic-2026, el dueno:
//! «cuando pongo un frame, se crea una barra lateral en la que se muestran
//! los frames, como imagenes o el mismo documento PDF, como en un
//! contenedor, del que puedo jalar y arrastrar facilmente»).
//!
//! En cuanto el documento tiene un marco sale a la derecha una columna con
//! **la miniatura de cada uno** (lo que recorta, pintado de verdad) y su
//! numero, con los colores del tema (`crate::v2::pal`):
//!
//! - **clic**: a ese marco (`ir_al_marco`, lo mismo que su ficha);
//! - **arrastrar dentro**: cambiarlo de sitio (el orden de imprimir, el del
//!   `marcos.json` de siempre);
//! - **arrastrar fuera de la ventana**: se suelta en otra aplicacion como
//!   **imagen** (`CF_DIB` y un PNG, `pindesk_pin::arrastrar`) o, con
//!   **Mayus**, como **PDF** de una hoja;
//! - **clic derecho**: ir, copiar como imagen o quitarlo;
//! - **el boton de la cabecera** la pliega en una pestana.
//!
//! Lo puro (donde va cada cosa, los gestos, que hojas recorta un marco y
//! como se juntan) esta en `pindesk_ui::panel_de_marcos`, con sus pruebas.
//!
//! **Con la bandeja temporal** (12-dic-2026, `crate::bandeja_temporal`): la
//! misma barra lleva arriba **«este archivo»** (arrastrarlo saca el
//! original), luego los marcos y debajo **el historial de la bandeja** (cada
//! fila se arrastra a otra aplicacion, un clic la abre, el clic derecho
//! trae su menu). Asi sale tambien sin marcos: plegada en su pestana hasta
//! que se abre o se suelta algo encima. Soltar en la ventana del visor un
//! fichero, una imagen o un texto de fuera lo guarda en la bandeja; un
//! marco arrastrado hasta la seccion de la bandeja, tambien. El boton de la
//! cabecera abre la bandeja aparte, en su ventana.
//!
//! Las miniaturas las pinta **un hilo propio** con su copia del documento
//! (`pindesk_pdf::Documento`, que no es `Send`): no se le cuela nada a las
//! hojas que se estan leyendo, y solo arranca si hay marcos. Sale lo del PDF
//! (sin la tinta de encima); en un Word o un PowerPoint, solo el numero.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};

use pindesk_codec::imagen::ImagenRgba;
use pindesk_render::icono::material;
use pindesk_render::{Color, Pintor, RectF};
use pindesk_store::Catalogo;
use pindesk_ui::panel_de_marcos as pm;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

use super::{Estado, Marco, ahora_ms, vista};
use crate::bandeja_temporal::{self as bandeja, Fila, fila::Miniaturas};

/// El lado mayor de la imagen de un recorte: nitida en la miniatura y
/// suficiente al soltarla en un chat o un documento.
pub(crate) const LADO_DEL_RECORTE: u32 = 1400;
/// Lo que se ve el aviso de lo hecho.
const MS_AVISO: u64 = 3000;

/// La imagen de un marco ya pintada y su bitmap para la miniatura.
struct Hecha {
    img: ImagenRgba,
    bitmap: Option<ID2D1Bitmap1>,
}

/// Lo que se le pide al hilo: la clave del marco, sus trozos de hoja y la
/// medida de la imagen.
struct Encargo {
    clave: u64,
    piezas: Vec<pm::Pieza>,
    salida: (u32, u32),
}

/// **La barra de los marcos de un lector**: el panel (gestos, plegada,
/// desplazada) y las miniaturas.
#[derive(Default)]
pub(super) struct PanelDelLector {
    pub(super) panel: pm::Panel,
    /// Por clave del marco (`pm::clave`): su imagen, o `None` si no se pudo
    /// pintar (no se vuelve a pedir).
    hechas: HashMap<u64, Option<Hecha>>,
    pedidas: HashSet<u64>,
    hilo: Option<(
        mpsc::Sender<Encargo>,
        mpsc::Receiver<(u64, Option<ImagenRgba>)>,
    )>,
    /// La bandeja temporal: sus filas, la version con que se leyeron y sus
    /// miniaturas en el motor de esta ventana.
    filas: Vec<Fila>,
    version: u64,
    minis: Miniaturas,
    /// Lo elegido y el doble clic de las filas (como en la ventana de la
    /// bandeja, `bandeja::clic_en_fila`).
    seleccion: pindesk_ui::lista_de_la_bandeja::Seleccion,
    doble: pindesk_ui::lista_de_la_bandeja::DobleClic,
    /// El nombre del fichero (con su extension, para el logo de su tipo).
    fichero: String,
    /// Si ya se decidio como nace (plegada sin marcos), si el usuario la
    /// plego o abrio a mano y los marcos de la vuelta anterior.
    iniciada: bool,
    tocada: bool,
    marcos_antes: usize,
    /// Algo de fuera pasando por encima de la ventana.
    soltando: bool,
}

fn clave_de(m: &crate::marcos_doc::Marco) -> u64 {
    pm::clave(m.caja, m.parte)
}

fn proporciones(e: &Estado) -> Vec<f32> {
    e.marcos
        .lista
        .iter()
        .map(|m| (m.alto() / m.ancho().max(1e-9)) as f32)
        .collect()
}

fn ventana(m: Marco) -> (f32, f32) {
    (m.ancho, m.alto)
}

fn rf(c: pm::Caja) -> RectF {
    RectF {
        x: c.x,
        y: c.y,
        ancho: c.ancho,
        alto: c.alto,
    }
}

/// Si la barra se ve: leyendo (anotando tiene su panel) y no fotografiando
/// para imprimir. Con la bandeja sale siempre (sin marcos, plegada).
fn a_la_vista(e: &Estado) -> bool {
    !e.anotando && !e.fotografiando && e.fotos.is_none()
}

/// **Cada vuelta del bucle**: recoge las miniaturas que acabo el hilo,
/// pide las que falten y olvida las de marcos que ya no estan. `true` si
/// hay que repintar.
pub(super) fn recoger(e: &mut Estado, motor: &pindesk_render::MotorRender, ruta: &Path) -> bool {
    let mut repintar = false;
    let p = &mut e.panel_marcos;
    // La bandeja: releida si cambio, con sus miniaturas.
    let v = bandeja::version();
    if v != p.version {
        p.version = v;
        p.filas = bandeja::filas();
        p.seleccion.retener(&bandeja::claves(&p.filas));
        repintar = true;
    }
    p.panel.bandeja = Some(p.filas.len());
    if p.minis.subir(motor, &p.filas) {
        repintar = true;
    }
    // Nace plegada si no hay marcos; con el primer marco se abre (como antes
    // de la bandeja), salvo que el usuario ya la plegara o abriera.
    let n = e.marcos.lista.len();
    if !p.iniciada {
        p.iniciada = true;
        p.panel.plegada = n == 0;
        p.marcos_antes = n;
        p.fichero = ruta
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();
    }
    if p.marcos_antes == 0 && n > 0 && !p.tocada && p.panel.plegada {
        p.panel.plegada = false;
        repintar = true;
    }
    p.marcos_antes = n;
    if let Some((_, rx)) = &p.hilo {
        while let Ok((clave, img)) = rx.try_recv() {
            p.pedidas.remove(&clave);
            let hecha = img.map(|img| {
                let bitmap = motor
                    .bitmap_desde_pixeles(img.ancho, img.alto, &img.pixeles)
                    .map_err(|err| tracing::warn!(?err, "marcos: miniatura sin bitmap"))
                    .ok();
                Hecha { img, bitmap }
            });
            p.hechas.insert(clave, hecha);
            repintar = true;
        }
    }
    if e.marcos.lista.is_empty() {
        if !p.hechas.is_empty() {
            p.hechas.clear();
            repintar = true;
        }
        return repintar;
    }
    let vivas: HashSet<u64> = e.marcos.lista.iter().map(clave_de).collect();
    p.hechas.retain(|k, _| vivas.contains(k));
    // Un Word o un PowerPoint no tiene PDF que pintar: solo el numero.
    if e.office.is_some() || e.hojas.cuantas() == 0 {
        return repintar;
    }
    for m in &e.marcos.lista {
        let clave = clave_de(m);
        if p.hechas.contains_key(&clave) || p.pedidas.contains(&clave) {
            continue;
        }
        let salida = pm::medidas_del_recorte(m.ancho(), m.alto(), LADO_DEL_RECORTE);
        let piezas = pm::piezas(
            m.caja,
            vista::ANCHO_HOJA,
            &e.hojas.arriba,
            &e.hojas.altos,
            salida,
        );
        let hilo = p
            .hilo
            .get_or_insert_with(|| arrancar(ruta.to_path_buf(), e.hwnd));
        if hilo
            .0
            .send(Encargo {
                clave,
                piezas,
                salida,
            })
            .is_ok()
        {
            p.pedidas.insert(clave);
        } else {
            p.hechas.insert(clave, None);
        }
    }
    repintar
}

/// El hilo de las miniaturas, con su copia del documento (abierta al
/// primer encargo).
fn arrancar(
    ruta: PathBuf,
    hwnd: isize,
) -> (
    mpsc::Sender<Encargo>,
    mpsc::Receiver<(u64, Option<ImagenRgba>)>,
) {
    let (tx, rx_encargos) = mpsc::channel::<Encargo>();
    let (tx_hechas, rx) = mpsc::channel();
    let r = std::thread::Builder::new()
        .name("marcos-miniaturas".into())
        .spawn(move || {
            let _ = pindesk_shell::prioridad::hilo_por_debajo_de_lo_normal();
            let mut documento: Option<Option<pindesk_pdf::Documento>> = None;
            while let Ok(encargo) = rx_encargos.recv() {
                let doc = documento.get_or_insert_with(|| {
                    pindesk_pdf::Documento::abrir(&ruta)
                        .map_err(|err| tracing::warn!(?err, "marcos: el PDF no se abre"))
                        .ok()
                });
                let img = doc.as_ref().and_then(|d| pintar_recorte(d, &encargo));
                if tx_hechas.send((encargo.clave, img)).is_err() {
                    break;
                }
                pindesk_shell::overlay::despertar(hwnd);
            }
        });
    if let Err(err) = r {
        tracing::warn!(?err, "marcos: sin hilo de miniaturas");
    }
    (tx, rx)
}

/// Pinta cada trozo de hoja y los junta en la imagen del recorte (blanco
/// donde no hay hoja). `None` si no salio ninguno.
fn pintar_recorte(d: &pindesk_pdf::Documento, encargo: &Encargo) -> Option<ImagenRgba> {
    pintar_piezas(d, &encargo.piezas, encargo.salida)
}

/// Pinta los trozos de hoja `piezas` de un PDF abierto y los junta en una
/// imagen de `salida` pixeles (tambien la usa la seccion «Marcos» de la
/// bandeja, `bandeja_temporal::marcos`).
pub(crate) fn pintar_piezas(
    d: &pindesk_pdf::Documento,
    piezas: &[pm::Pieza],
    salida: (u32, u32),
) -> Option<ImagenRgba> {
    let mut trozos = Vec::new();
    for p in piezas {
        let f = p.fraccion;
        match d.renderizar_trozo(
            p.hoja as u32,
            (f[0], f[1], f[2], f[3]),
            p.destino[2].max(1),
            p.destino[3].max(1),
        ) {
            Ok(img) => trozos.push((p.destino, img)),
            Err(err) => tracing::debug!(?err, hoja = p.hoja, "marcos: trozo sin pintar"),
        }
    }
    if trozos.is_empty() {
        return None;
    }
    let vistas: Vec<([u32; 4], u32, u32, &[u8])> = trozos
        .iter()
        .map(|(dest, img)| (*dest, img.ancho, img.alto, img.pixeles.as_slice()))
        .collect();
    let (ancho, alto) = salida;
    Some(ImagenRgba {
        ancho,
        alto,
        pixeles: pm::componer(ancho, alto, [255, 255, 255, 255], &vistas),
    })
}

/// **Pulsar** en `q`: `true` si es de la barra (el bucle captura el raton).
pub(super) fn pulsar(e: &mut Estado, m: Marco, q: (f32, f32)) -> bool {
    if !a_la_vista(e) {
        return false;
    }
    let pr = proporciones(e);
    e.panel_marcos.panel.pulsar(ventana(m), m.e, &pr, q)
}

/// Si el gesto en marcha es de la barra.
pub(super) fn pulsada(e: &Estado) -> bool {
    e.panel_marcos.panel.pulsada()
}

/// Mover con el boton pulsado: `Some(pedido)` si hay que sacar algo con el
/// arrastre de Windows (un marco que salio de la ventana, «este archivo» o
/// una fila de la bandeja): soltar la captura y [`sacar`].
pub(super) fn mover(e: &mut Estado, m: Marco, q: (f32, f32)) -> Option<pm::Pedido> {
    let pr = proporciones(e);
    match e.panel_marcos.panel.mover(ventana(m), m.e, &pr, q) {
        p @ (pm::Pedido::Sacar(_) | pm::Pedido::SacarArchivo | pm::Pedido::SacarFila(_)) => Some(p),
        _ => None,
    }
}

/// Soltar: ir al marco u ordenarlo (y guardarlo), guardar un marco en la
/// bandeja, abrir una fila o la bandeja aparte.
pub(super) fn soltar(e: &mut Estado, m: Marco, q: (f32, f32), ruta: &Path, textos: &Catalogo) {
    let pr = proporciones(e);
    match e.panel_marcos.panel.soltar(ventana(m), m.e, &pr, q) {
        pm::Pedido::Ir(i) => super::ir_al_marco(e, m, i),
        pm::Pedido::Mover { de, a } if pm::mover(&mut e.marcos.lista, de, a) => {
            e.marcos.guardar();
        }
        pm::Pedido::GuardarMarco(i) => guardar_marco(e, i, ruta, textos),
        pm::Pedido::ClicFila(k) => {
            let p = &mut e.panel_marcos;
            if let Some(t) =
                bandeja::clic_en_fila(&mut p.seleccion, &mut p.doble, &p.filas, k, textos)
            {
                avisar(e, t);
            }
        }
        pm::Pedido::Aparte => bandeja::ventana::abrir(),
        pm::Pedido::Plegar | pm::Pedido::Desplegar => e.panel_marcos.tocada = true,
        _ => {}
    }
}

/// **Algo de fuera pasa por encima** de la ventana (`Some`) o se fue
/// (`None`): la barra se abre y se resalta donde caera.
pub(super) fn soltando(e: &mut Estado, encima: bool) {
    if !a_la_vista(e) {
        return;
    }
    let p = &mut e.panel_marcos;
    p.soltando = encima;
    if encima {
        p.panel.plegada = false;
    }
}

/// **Se solto algo** en la ventana: a la bandeja.
pub(super) fn soltado(e: &mut Estado, textos: &Catalogo) {
    e.panel_marcos.soltando = false;
    let rutas = pindesk_shell::overlay::ficheros_soltados();
    if rutas.is_empty() || !a_la_vista(e) {
        return;
    }
    bandeja::guardar_ficheros(rutas, pindesk_bandeja::Origen::Soltado);
    e.panel_marcos.panel.plegada = false;
    avisar(e, textos.t("btemp-guardado"));
}

/// Guarda el marco `i` en la bandeja (su imagen, como PNG).
fn guardar_marco(e: &mut Estado, i: usize, ruta: &Path, textos: &Catalogo) {
    if protegido(ruta) {
        return;
    }
    let Some(img) = imagen_de(e, i).cloned() else {
        avisar(e, textos.t("marcos-panel-aun-no"));
        return;
    };
    bandeja::guardar_imagen_en_la_bandeja(Arc::new(img), pindesk_bandeja::Origen::Marco);
    avisar(e, textos.t("btemp-guardado"));
}

/// El fichero de verdad del documento (si se lee una copia en nombre de
/// otro, ese otro), como el `Ctrl` + arrastrar.
fn original(ruta: &Path) -> PathBuf {
    pindesk_proyecto::anotado::original_de(ruta)
        .filter(|o| o.exists())
        .unwrap_or_else(|| ruta.to_path_buf())
}

/// La rueda sobre la barra: `true` si es suya.
pub(super) fn rueda(e: &mut Estado, m: Marco, muescas: f32) -> bool {
    if !a_la_vista(e) {
        return false;
    }
    let pr = proporciones(e);
    let q = e.raton;
    e.panel_marcos.panel.rueda(ventana(m), m.e, &pr, q, muescas)
}

/// Que hay bajo `q` en la barra (un marco ya con su sitio en la lista).
fn zona_en(e: &Estado, m: Marco, q: (f32, f32)) -> Option<pm::Zona> {
    if !a_la_vista(e) {
        return None;
    }
    let pr = proporciones(e);
    let p = &e.panel_marcos.panel;
    let g = p.geometria(ventana(m), m.e, &pr)?;
    match g.zona(q)? {
        pm::Zona::Tarjeta(k) => p.orden(pr.len()).get(k).copied().map(pm::Zona::Tarjeta),
        z => Some(z),
    }
}

/// Si `q` cae en la barra (el clic derecho y lo demas son suyos).
pub(super) fn encima(e: &Estado, m: Marco, q: (f32, f32)) -> bool {
    if !a_la_vista(e) {
        return false;
    }
    let pr = proporciones(e);
    e.panel_marcos
        .panel
        .geometria(ventana(m), m.e, &pr)
        .and_then(|g| g.zona(q))
        .is_some()
}

const MENU_IR: u32 = 1;
const MENU_COPIAR: u32 = 2;
const MENU_QUITAR: u32 = 3;
const MENU_A_LA_BANDEJA: u32 = 4;
const MENU_CARPETA: u32 = 5;
const MENU_APARTE: u32 = 6;

fn hwnd_de(e: &Estado) -> windows::Win32::Foundation::HWND {
    windows::Win32::Foundation::HWND(e.hwnd as *mut core::ffi::c_void)
}

/// **El clic derecho** en la barra: sobre una miniatura, ir, copiar como
/// imagen, guardarla en la bandeja o quitarla; sobre «este archivo»,
/// guardarlo en la bandeja o mostrarlo en su carpeta; sobre una fila de la
/// bandeja, su menu (`bandeja::menu_de_fila`). `true` si era de la barra.
pub(super) fn menu(
    e: &mut Estado,
    m: Marco,
    q: (f32, f32),
    ruta: &Path,
    textos: &Catalogo,
) -> bool {
    if !encima(e, m, q) {
        return false;
    }
    match zona_en(e, m, q) {
        Some(pm::Zona::Tarjeta(i)) => menu_de_marco(e, m, i, ruta, textos),
        Some(pm::Zona::Fila(k)) => {
            let p = &e.panel_marcos;
            let varias = p
                .filas
                .get(k)
                .map(|f| p.seleccion.las_de(f.clave(), &bandeja::claves(&p.filas)))
                .unwrap_or_default();
            if varias.len() > 1 {
                menu_de_varias(e, &varias, textos);
            } else if let Some(f) = e.panel_marcos.filas.get(k).cloned()
                && let Some(t) = bandeja::menu_de_fila(hwnd_de(e), &f, textos)
            {
                avisar(e, t);
            }
        }
        Some(pm::Zona::Archivo) => menu_del_archivo(e, ruta, textos),
        _ => {}
    }
    true
}

/// El clic derecho con varias filas elegidas: copiarlas, abrirlas como pin
/// o quitarlas todas.
fn menu_de_varias(e: &mut Estado, claves: &[u64], textos: &Catalogo) {
    let filas: Vec<Fila> = bandeja::de_las_claves(&e.panel_marcos.filas, claves)
        .into_iter()
        .cloned()
        .collect();
    let refs: Vec<&Fila> = filas.iter().collect();
    if let Some(t) = bandeja::menu_de_varias(hwnd_de(e), &refs, textos) {
        e.panel_marcos.seleccion.ninguna();
        avisar(e, t);
    }
}

fn menu_de_marco(e: &mut Estado, m: Marco, i: usize, ruta: &Path, textos: &Catalogo) {
    let hay_imagen = imagen_de(e, i).is_some() && !protegido(ruta);
    let entradas = vec![
        (MENU_IR, textos.t("marcos-panel-ir"), true),
        (MENU_COPIAR, textos.t("marcos-panel-copiar"), hay_imagen),
        (
            MENU_A_LA_BANDEJA,
            textos.t("btemp-guardar-aqui"),
            hay_imagen,
        ),
        (MENU_QUITAR, textos.t("marcos-lista-quitar"), true),
    ];
    match pindesk_shell::menu_llano_con(hwnd_de(e), &entradas) {
        Some(MENU_IR) => super::ir_al_marco(e, m, i),
        Some(MENU_COPIAR) => copiar(e, i, ruta, textos),
        Some(MENU_A_LA_BANDEJA) => guardar_marco(e, i, ruta, textos),
        Some(MENU_QUITAR) if i < e.marcos.lista.len() => {
            e.marcos.lista.remove(i);
            e.marcos.guardar();
            avisar(e, textos.t("marcos-lista-quitado"));
        }
        _ => {}
    }
}

fn menu_del_archivo(e: &mut Estado, ruta: &Path, textos: &Catalogo) {
    let libre = !protegido(ruta);
    let entradas = vec![
        (MENU_A_LA_BANDEJA, textos.t("btemp-guardar-aqui"), libre),
        (MENU_CARPETA, textos.t("btemp-carpeta"), true),
        (MENU_APARTE, textos.t("btemp-abrir-aparte"), true),
    ];
    match pindesk_shell::menu_llano_con(hwnd_de(e), &entradas) {
        Some(MENU_A_LA_BANDEJA) => {
            bandeja::guardar_ficheros(vec![original(ruta)], pindesk_bandeja::Origen::Archivo);
            avisar(e, textos.t("btemp-guardado"));
        }
        Some(MENU_CARPETA) => {
            if let Err(err) = pindesk_shell::abrir_ubicacion(&original(ruta)) {
                tracing::warn!(?err, "marcos: no se pudo mostrar en la carpeta");
            }
        }
        Some(MENU_APARTE) => bandeja::ventana::abrir(),
        _ => {}
    }
}

fn imagen_de(e: &Estado, i: usize) -> Option<&ImagenRgba> {
    let m = e.marcos.lista.get(i)?;
    e.panel_marcos
        .hechas
        .get(&clave_de(m))?
        .as_ref()
        .map(|h| &h.img)
}

fn avisar(e: &mut Estado, texto: String) {
    e.aviso = Some((texto, ahora_ms() + MS_AVISO));
}

/// Un documento con contrasena no deja salir lo descifrado (como imprimir).
fn protegido(ruta: &Path) -> bool {
    pindesk_conclave::archivos::esta(ruta)
}

fn copiar(e: &mut Estado, i: usize, ruta: &Path, textos: &Catalogo) {
    if protegido(ruta) {
        return;
    }
    let Some(img) = imagen_de(e, i) else {
        avisar(e, textos.t("marcos-panel-aun-no"));
        return;
    };
    let Ok(png) = pindesk_codec::imagen::codificar_png(img) else {
        return;
    };
    if pindesk_shell::exportar::copiar_imagen(img.ancho, img.alto, &img.pixeles, &png, None) {
        avisar(e, textos.t("marcos-panel-copiado"));
    }
}

/// El nombre del fichero que se suelta: «documento - Marco 2».
fn nombre_del_fichero(e: &Estado, i: usize, textos: &Catalogo) -> String {
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("n", i + 1);
    let base = Path::new(&e.nombre)
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| e.nombre.clone());
    let n = format!("{base} - {}", textos.t_args("marcos-lista-fila", &a));
    n.chars()
        .map(|c| {
            if c.is_control() || "\\/:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect()
}

/// **Saca a otra aplicacion** lo pedido por [`mover`]: un marco, «este
/// archivo» (el original) o una fila de la bandeja. El bucle ya solto la
/// captura del raton.
pub(super) fn sacar(e: &mut Estado, pedido: pm::Pedido, ruta: &Path, textos: &Catalogo) {
    match pedido {
        pm::Pedido::Sacar(i) => sacar_marco(e, i, ruta, textos),
        pm::Pedido::SacarArchivo => {
            if protegido(ruta) {
                return;
            }
            match pindesk_pin::arrastrar(pindesk_pin::Carga::Fichero(original(ruta))) {
                Ok(pindesk_pin::ResultadoArrastre::Soltado) => {
                    avisar(e, textos.t("marcos-panel-soltado"))
                }
                Ok(pindesk_pin::ResultadoArrastre::Cancelado) => {}
                Err(err) => tracing::warn!(?err, "marcos: el original no salio"),
            }
        }
        pm::Pedido::SacarFila(k) => {
            // Arrastrar una de las elegidas se lleva todas, en un arrastre.
            let p = &e.panel_marcos;
            let Some(f) = p.filas.get(k) else { return };
            let claves = p.seleccion.las_de(f.clave(), &bandeja::claves(&p.filas));
            let filas: Vec<Fila> = bandeja::de_las_claves(&p.filas, &claves)
                .into_iter()
                .cloned()
                .collect();
            let refs: Vec<&Fila> = filas.iter().collect();
            if bandeja::sacar_filas(&refs) {
                avisar(e, textos.t("btemp-soltado"));
            }
        }
        _ => {}
    }
}

/// **Saca el marco `i` a otra aplicacion** con el arrastre de Windows
/// (modal: vuelve al soltar). Como imagen; con Mayus, un PDF de una hoja.
fn sacar_marco(e: &mut Estado, i: usize, ruta: &Path, textos: &Catalogo) {
    if protegido(ruta) {
        return;
    }
    let Some(img) = imagen_de(e, i).cloned() else {
        avisar(e, textos.t("marcos-panel-aun-no"));
        return;
    };
    let como_pdf = pindesk_shell::entrada::modificadores_pulsados().shift;
    let carga = if como_pdf {
        let Some(bytes) = pindesk_pdf::union::de_imagenes(std::slice::from_ref(&img)) else {
            return;
        };
        let carpeta = std::env::temp_dir().join("PinDesk").join("marcos");
        let destino = carpeta.join(format!("{}.pdf", nombre_del_fichero(e, i, textos)));
        if let Err(err) =
            std::fs::create_dir_all(&carpeta).and_then(|_| std::fs::write(&destino, bytes))
        {
            tracing::warn!(?err, "marcos: el PDF del marco no se pudo escribir");
            return;
        }
        pindesk_pin::Carga::Fichero(destino)
    } else {
        pindesk_pin::Carga::Imagen(img)
    };
    match pindesk_pin::arrastrar(carga) {
        Ok(pindesk_pin::ResultadoArrastre::Soltado) => avisar(e, textos.t("marcos-panel-soltado")),
        Ok(pindesk_pin::ResultadoArrastre::Cancelado) => {}
        Err(err) => tracing::warn!(?err, "marcos: el arrastre hacia fuera fallo"),
    }
}

/// **Pinta la barra**: la cabecera con sus botones, «este archivo», una
/// miniatura por marco con su numero (la arrastrada, bajo el raton), el
/// historial de la bandeja o, plegada, su pestana.
pub(super) fn pintar(e: &Estado, p: &Pintor, m: Marco, textos: &Catalogo) {
    if !a_la_vista(e) {
        return;
    }
    let pr = proporciones(e);
    let panel = &e.panel_marcos.panel;
    let Some(g) = panel.geometria(ventana(m), m.e, &pr) else {
        return;
    };
    let t = crate::v2::pal();
    let s = m.e;
    let caja = rf(g.panel);
    let encima = panel
        .zona_pulsada()
        .is_none()
        .then(|| g.zona(e.raton))
        .flatten();
    let n = e.marcos.lista.len();
    let filas = &e.panel_marcos.filas;
    if g.plegada {
        // La misma pestana que la del borde de la pantalla (`fila::pintar_pestana`).
        let sobre = encima == Some(pm::Zona::Desplegar);
        crate::bandeja_temporal::fila::pintar_pestana(p, caja, sobre, n == 0, 1.0, s);
        if sobre {
            let clave = if n > 0 {
                "marcos-panel-desplegar"
            } else {
                "btemp-desplegar"
            };
            rotulo_al_lado(p, caja, &textos.t(clave), s);
        }
        if n > 0 {
            numero(
                p,
                caja.x + (caja.ancho - 22.0 * s) / 2.0,
                caja.y + 34.0 * s,
                n,
                s,
            );
        }
        return;
    }
    // La sombra y el fondo del panel, del tema.
    p.rellenar_redondeado(
        RectF {
            x: caja.x - 1.0 * s,
            y: caja.y + 2.0 * s,
            ancho: caja.ancho + 2.0 * s,
            alto: caja.alto + 2.0 * s,
        },
        12.0 * s,
        Color {
            a: 0.18,
            ..Color::NEGRO
        },
    );
    p.rellenar_redondeado(caja, 12.0 * s, t.panel);
    p.trazar_redondeado(caja, 12.0 * s, 1.0 * s, t.borde);
    // La cabecera: el titulo y los botones de abrir aparte y plegar.
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("n", n);
    let titulo = if g.archivo.is_some() {
        textos.t("btemp-titulo")
    } else {
        textos.t_args("marcos-panel-titulo", &a)
    };
    let tam = 13.0 * s;
    let (_, h) = p.medir_texto(&titulo, tam);
    let cab = rf(g.cabecera);
    let hasta = if g.aparte.ancho > 0.0 {
        g.aparte.x
    } else {
        g.plegar.x
    };
    p.texto_linea(
        &titulo,
        cab.x + 12.0 * s,
        cab.y + (cab.alto - h) / 2.0,
        tam,
        (hasta - cab.x - 16.0 * s).max(0.0),
        t.texto,
    );
    let lado = 18.0 * s;
    let en_medio = |b: RectF| RectF {
        x: b.x + (b.ancho - lado) / 2.0,
        y: b.y + (b.alto - lado) / 2.0,
        ancho: lado,
        alto: lado,
    };
    if g.aparte.ancho > 0.0 {
        let b = rf(g.aparte);
        if encima == Some(pm::Zona::Aparte) {
            p.rellenar_redondeado(b, 6.0 * s, t.velo(0.10));
            rotulo_al_lado(p, b, &textos.t("btemp-abrir-aparte"), s);
        }
        p.icono(&material::OPEN_IN_NEW, en_medio(b), t.suave);
    }
    let b = rf(g.plegar);
    if encima == Some(pm::Zona::Plegar) {
        p.rellenar_redondeado(b, 6.0 * s, t.velo(0.10));
        let clave = if n > 0 {
            "marcos-panel-plegar"
        } else {
            "btemp-plegar"
        };
        rotulo_al_lado(p, b, &textos.t(clave), s);
    }
    p.icono(&material::CHEVRON_RIGHT, en_medio(b), t.suave);
    // Lo de dentro, recortado: «este archivo», los marcos y la bandeja.
    let orden = panel.orden(n);
    let arrastrada = panel.arrastrada(ventana(m), m.e, &pr);
    let marco_a_la_bandeja = panel.marco_sobre_la_bandeja(ventana(m), m.e, &pr);
    p.con_recorte(rf(g.contenido), |p| {
        if let Some(c) = g.archivo {
            archivo(e, p, rf(c), encima == Some(pm::Zona::Archivo), textos, s);
        }
        if let Some(r) = g.rotulo_marcos {
            rotulo(p, rf(r), &textos.t_args("marcos-panel-titulo", &a), s);
        }
        for (k, c) in g.tarjetas.iter().enumerate() {
            let Some(&i) = orden.get(k) else { continue };
            let c = rf(*c);
            if arrastrada.is_some_and(|(j, _)| j == i) {
                // Su hueco, donde caeria.
                p.rellenar_redondeado(c, 8.0 * s, t.velo(0.06));
                p.trazar_redondeado(c, 8.0 * s, 1.5 * s, t.acento);
                continue;
            }
            let sobre = arrastrada.is_none() && encima == Some(pm::Zona::Tarjeta(k));
            tarjeta(e, p, c, i, sobre, s);
        }
        if let Some(r) = g.rotulo_bandeja {
            let mut b = fluent_bundle::FluentArgs::new();
            b.set("n", filas.len());
            rotulo(p, rf(r), &textos.t_args("btemp-historial", &b), s);
        }
        if let Some(v) = g.vacia {
            let activo = e.panel_marcos.soltando || marco_a_la_bandeja;
            crate::bandeja_temporal::fila::pintar_hueco(
                p,
                rf(v),
                &textos.t("btemp-vacia"),
                activo,
                s,
            );
        }
        for (k, (c, f)) in g.filas.iter().zip(filas).enumerate() {
            let sel = &e.panel_marcos.seleccion;
            let marca = crate::bandeja_temporal::fila::Marca {
                encima: encima == Some(pm::Zona::Fila(k)),
                elegida: sel.eligiendo() && sel.contiene(f.clave()),
                casilla: false,
            };
            crate::bandeja_temporal::fila::pintar(
                p,
                rf(*c),
                f,
                &e.panel_marcos.minis,
                marca,
                textos,
                s,
            );
        }
    });
    // Lo que se suelta caera en la bandeja: su seccion, resaltada.
    if (e.panel_marcos.soltando || marco_a_la_bandeja)
        && g.vacia.is_none()
        && let Some(z) = g.zona_de_la_bandeja()
    {
        let z = rf(z);
        p.rellenar_redondeado(z, 8.0 * s, t.velo(0.06));
        p.trazar_discontinuo(z, (1.6 * s).max(1.0), t.acento);
    }
    if let Some((i, c)) = arrastrada {
        let c = rf(c);
        p.con_recorte(caja, |p| tarjeta(e, p, c, i, true, s));
    }
    // La pista, junto a lo que hay bajo el raton.
    let pista = match encima {
        Some(pm::Zona::Tarjeta(k)) => g
            .tarjetas
            .get(k)
            .map(|c| (*c, textos.t("marcos-panel-pista"))),
        Some(pm::Zona::Archivo) => g.archivo.map(|c| (c, textos.t("btemp-pista-archivo"))),
        Some(pm::Zona::Fila(k)) => g
            .filas
            .get(k)
            .map(|c| (*c, textos.t("btemp-pista-fila-clic"))),
        _ => None,
    };
    if let Some((c, texto)) = pista
        && rf(g.contenido).y <= c.y + c.alto / 2.0
    {
        rotulo_al_lado(p, rf(c), &texto, s);
    }
}

/// La ficha de «este archivo»: el logo de su tipo, su nombre y «arrastralo».
fn archivo(e: &Estado, p: &Pintor, c: RectF, sobre: bool, textos: &Catalogo, s: f32) {
    let t = crate::v2::pal();
    p.rellenar_redondeado(c, 8.0 * s, if sobre { t.tarjeta_encima } else { t.tarjeta });
    p.trazar_redondeado(
        c,
        8.0 * s,
        if sobre { 1.5 } else { 1.0 } * s,
        if sobre { t.acento } else { t.borde },
    );
    let lado = c.alto - 10.0 * s;
    let logo = RectF {
        x: c.x + 5.0 * s,
        y: c.y + 5.0 * s,
        ancho: lado,
        alto: lado,
    };
    crate::ventana_chat::icono_de_tipo::pintar_en_el_centro(p, &e.panel_marcos.fichero, logo, 0.9);
    let tx = logo.x + lado + 8.0 * s;
    let tw = (c.x + c.ancho - tx - 8.0 * s).max(0.0);
    p.texto_linea(&e.nombre, tx, c.y + 6.0 * s, 12.5 * s, tw, t.texto);
    p.texto_linea(
        &textos.t("btemp-este-archivo"),
        tx,
        c.y + 24.0 * s,
        11.0 * s,
        tw,
        t.gris,
    );
}

/// El rotulo de una seccion («Marcos · 2», «Historial · 5»).
fn rotulo(p: &Pintor, c: RectF, texto: &str, s: f32) {
    let t = crate::v2::pal();
    let tam = 11.5 * s;
    let (_, h) = p.medir_texto(texto, tam);
    p.texto_linea(
        texto,
        c.x + 2.0 * s,
        c.y + (c.alto - h) / 2.0,
        tam,
        c.ancho,
        t.suave,
    );
}

/// Una miniatura: su imagen encajada (o, aun sin ella, el papel), su borde
/// y su numero en el cuadrito azul de los marcos.
fn tarjeta(e: &Estado, p: &Pintor, c: RectF, i: usize, sobre: bool, s: f32) {
    let t = crate::v2::pal();
    p.rellenar_redondeado(c, 8.0 * s, t.tarjeta);
    let hecha = e
        .marcos
        .lista
        .get(i)
        .and_then(|m| e.panel_marcos.hechas.get(&clave_de(m)))
        .and_then(Option::as_ref);
    if let Some(h) = hecha
        && let Some(b) = &h.bitmap
    {
        // Encajada sin deformar (la miniatura puede ir topada).
        let (iw, ih) = (h.img.ancho.max(1) as f32, h.img.alto.max(1) as f32);
        let k = (c.ancho / iw).min(c.alto / ih);
        let (w, hh) = (iw * k, ih * k);
        let dentro = RectF {
            x: c.x + (c.ancho - w) / 2.0,
            y: c.y + (c.alto - hh) / 2.0,
            ancho: w,
            alto: hh,
        };
        if e.oscuro {
            p.bitmap_oscuro(b, dentro, None);
        } else {
            p.bitmap(b, dentro, None, false);
        }
    } else {
        p.rellenar_redondeado(c, 8.0 * s, t.velo(0.05));
    }
    p.trazar_redondeado(
        c,
        8.0 * s,
        if sobre { 2.0 } else { 1.0 } * s,
        if sobre { t.acento } else { t.borde },
    );
    numero(p, c.x + 6.0 * s, c.y + 6.0 * s, i + 1, s);
}

/// El numero de un marco en su cuadrito azul (el de los marcos del
/// documento: `marcos_doc::AZUL`).
fn numero(p: &Pintor, x: f32, y: f32, n: usize, s: f32) {
    let texto = n.to_string();
    let tam = 12.0 * s;
    let (w, h) = p.medir_texto(&texto, tam);
    let r = RectF {
        x,
        y,
        ancho: (w + 12.0 * s).max(22.0 * s),
        alto: 22.0 * s,
    };
    p.rellenar_redondeado(r, 6.0 * s, crate::marcos_doc::AZUL);
    p.texto(
        &texto,
        r.x + (r.ancho - w) / 2.0,
        r.y + (r.alto - h) / 2.0,
        tam,
        Color::BLANCO,
    );
}

/// Un rotulo en su pastilla a la izquierda de `caja` (la barra va a la
/// derecha: a ese lado siempre cabe).
fn rotulo_al_lado(p: &Pintor, caja: RectF, texto: &str, s: f32) {
    let t = crate::v2::pal();
    let tam = 12.0 * s;
    let (w, h) = p.medir_texto(texto, tam);
    let ancho = w + 20.0 * s;
    let alto = h + 10.0 * s;
    let r = RectF {
        x: (caja.x - ancho - 8.0 * s).max(4.0 * s),
        y: caja.y + (caja.alto.min(80.0 * s) - alto) / 2.0,
        ancho,
        alto,
    };
    p.rellenar_redondeado(r, alto / 2.0, t.dialogo);
    p.trazar_redondeado(r, alto / 2.0, 1.0 * s, t.borde);
    p.texto(texto, r.x + 10.0 * s, r.y + 5.0 * s, tam, t.texto);
}
