//! **La figura vectorial de «Mias» en la pantalla** (Android `94caf066`,
//! `FiguraVectorial.pintar` y lo de `Renderer.drawImage`): lo tomado de un
//! PDF se guarda como el SVG propio de la libreria
//! (`pindesk_motor2d::figuras_propias::vectorial`) y aqui se pinta **en
//! vectores** con Direct2D (`pindesk_render::vectorial`): nitida a cualquier
//! aumento, sin estirar un PNG. Los pixeles ([`reserva`]) solo son la
//! reserva de quien no sabe de vectores (exportar el lienzo, guardarlo para
//! un aparato que no lo entienda).
//!
//! Tres cosas:
//!
//! - **Leer** ([`leer_bytes`], [`de_fichero`], este con lo leido recordado
//!   por ruta, largo y hora).
//! - **Las imagenes del lienzo que son vectoriales** ([`registrar`],
//!   [`de_id`]): por su `id_objeto`, para que `imagenes_lienzo` las pinte en
//!   vectores y las guarde como SVG.
//! - **Pintar** ([`pintar`]), con las geometrias y las imagenes de dentro ya
//!   hechas para el motor de la ventana (cada fotograma solo las recorre).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, Weak};
use std::time::SystemTime;

use pindesk_codec::ImagenRgba;
use pindesk_motor2d::figuras_propias::vectorial::{self, Dibujo, Extremo, Paso, Pieza, Union};
use pindesk_render::vectorial::{Doblez, EstiloDeTrazo, Geometria, PasoVectorial, Pluma};
use pindesk_render::{Color, Interpolacion, Pintor, RectF};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

/// Una figura vectorial leida: su dibujo y los bytes del SVG (lo que se
/// guarda y lo que viaja).
pub struct Vectorial {
    pub dibujo: Dibujo,
    pub svg: Vec<u8>,
}

impl Vectorial {
    /// Lo que mide en «pixeles» de diseno (la proporcion y el tamano de
    /// fabrica al ponerla).
    pub fn medida(&self) -> (u32, u32) {
        self.dibujo.medida_de_diseno()
    }
}

/// **Lee un SVG propio**; `None` si no se sabe pintar.
pub fn leer_bytes(svg: &[u8]) -> Option<Arc<Vectorial>> {
    if svg.len() > vectorial::MAX_BYTES || !vectorial::es_svg(svg) {
        return None;
    }
    let dibujo = vectorial::leer(std::str::from_utf8(svg).ok()?)?;
    Some(Arc::new(Vectorial {
        dibujo,
        svg: svg.to_vec(),
    }))
}

type ClaveFichero = (PathBuf, u64, Option<SystemTime>);

fn leidos() -> std::sync::MutexGuard<'static, Vec<(ClaveFichero, Arc<Vectorial>)>> {
    static LEIDOS: Mutex<Vec<(ClaveFichero, Arc<Vectorial>)>> = Mutex::new(Vec::new());
    LEIDOS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Si el fichero `ruta` es un SVG (por sus primeros bytes).
pub fn es_fichero_svg(ruta: &Path) -> bool {
    use std::io::Read;
    let mut ini = [0u8; 512];
    let n = std::fs::File::open(ruta)
        .and_then(|mut f| f.read(&mut ini))
        .unwrap_or(0);
    vectorial::es_svg(&ini[..n])
}

/// **El dibujo del fichero `ruta`** (`.svg`, o una imagen del lienzo
/// guardada sin extension), leido una vez; `None` si no es un SVG que se
/// sepa pintar.
pub fn de_fichero(ruta: &Path) -> Option<Arc<Vectorial>> {
    let m = std::fs::metadata(ruta).ok().filter(|m| m.is_file())?;
    if m.len() as usize > vectorial::MAX_BYTES {
        return None;
    }
    let clave = (ruta.to_path_buf(), m.len(), m.modified().ok());
    if let Some((_, v)) = leidos().iter().find(|(c, _)| *c == clave) {
        return Some(v.clone());
    }
    if !es_fichero_svg(ruta) {
        return None;
    }
    let v = leer_bytes(&std::fs::read(ruta).ok()?)?;
    let mut l = leidos();
    l.retain(|(c, _)| c.0 != clave.0);
    l.push((clave, v.clone()));
    if l.len() > 16 {
        l.remove(0);
    }
    Some(v)
}

/// **La reserva en pixeles**, de `ancho` px de ancho como mucho (y nunca
/// mas de [`vectorial::LADO_DE_RESERVA`] de lado).
pub fn reserva(v: &Vectorial, ancho: u32) -> Option<ImagenRgba> {
    let d = &v.dibujo;
    let lado = vectorial::LADO_DE_RESERVA as f64;
    let mayor = d.ancho.max(d.alto).max(1e-9);
    let tope = (lado * d.ancho / mayor).max(1.0) as u32;
    let decodificar = |b: &[u8]| {
        pindesk_codec::imagen::cargar_bytes(b)
            .ok()
            .map(|i| (i.ancho, i.alto, i.pixeles))
    };
    let (w, h, px) = vectorial::rasterizar(d, ancho.clamp(1, tope), &decodificar)?;
    Some(ImagenRgba {
        ancho: w,
        alto: h,
        pixeles: px,
    })
}

/// La reserva con su lado mayor de `lado` px (las miniaturas).
pub fn reserva_a_lado(v: &Vectorial, lado: u32) -> Option<ImagenRgba> {
    let d = &v.dibujo;
    let ancho = if d.ancho >= d.alto {
        lado as f64
    } else {
        lado as f64 * d.ancho / d.alto.max(1e-9)
    };
    reserva(v, (ancho.round() as u32).max(1))
}

/// La reserva a su medida de diseno ([`Vectorial::medida`]).
pub fn reserva_de_diseno(v: &Vectorial) -> Option<ImagenRgba> {
    reserva(v, v.medida().0)
}

// ---------------------------------------------------------------------------
// Las imagenes del lienzo que son vectoriales

fn registro() -> std::sync::MutexGuard<'static, HashMap<u64, Arc<Vectorial>>> {
    static REGISTRO: LazyLock<Mutex<HashMap<u64, Arc<Vectorial>>>> =
        LazyLock::new(Default::default);
    REGISTRO.lock().unwrap_or_else(|e| e.into_inner())
}

/// La imagen del lienzo `id` es la figura vectorial `v`.
pub fn registrar(id: u64, v: Arc<Vectorial>) {
    if id != 0 {
        registro().insert(id, v);
    }
}

/// La figura vectorial de la imagen del lienzo `id`, si lo es.
pub fn de_id(id: u64) -> Option<Arc<Vectorial>> {
    registro().get(&id).cloned()
}

// ---------------------------------------------------------------------------
// Pintar

/// Lo hecho de una figura para un motor: las geometrias de sus caminos y de
/// sus recortes, los estilos de sus trazos y las imagenes de dentro subidas.
struct Hecho {
    figura: Weak<Vectorial>,
    motor: usize,
    caminos: Vec<Option<Geometria>>,
    recortes: HashMap<String, Option<Geometria>>,
    estilos: Vec<Option<(bool, EstiloDeTrazo)>>,
    imagenes: Vec<Option<(ID2D1Bitmap1, (f32, f32))>>,
}

thread_local! {
    static HECHOS: RefCell<HashMap<usize, Hecho>> = RefCell::new(HashMap::new());
}

fn pasos(t: &vectorial::Trayecto) -> Vec<PasoVectorial> {
    let mut v = Vec::with_capacity(t.ops.len());
    let mut k = 0;
    for o in &t.ops {
        let Some(n) = t.nums.get(k..k + o.numeros()) else {
            break;
        };
        v.push(match o {
            Paso::M => PasoVectorial::Mover(n[0], n[1]),
            Paso::L => PasoVectorial::Linea(n[0], n[1]),
            Paso::Q => PasoVectorial::Cuadratica([n[0], n[1], n[2], n[3]]),
            Paso::C => PasoVectorial::Cubica([n[0], n[1], n[2], n[3], n[4], n[5]]),
            Paso::Z => PasoVectorial::Cerrar,
        });
        k += o.numeros();
    }
    v
}

fn afin(m: &vectorial::Matriz) -> [f32; 6] {
    m.map(|x| x as f32)
}

fn color(c: &[f32; 4], alfa: f32) -> Color {
    Color {
        r: c[0],
        g: c[1],
        b: c[2],
        a: (c[3] * alfa).clamp(0.0, 1.0),
    }
}

fn hacer(p: &Pintor, v: &Arc<Vectorial>) -> Hecho {
    let motor = p.motor();
    let d = &v.dibujo;
    let caminos = d
        .piezas
        .iter()
        .map(|pz| match pz {
            Pieza::Camino(c) => motor.geometria_vectorial(&pasos(&c.trayecto), c.par_impar),
            Pieza::Imagen(_) => None,
        })
        .collect();
    let recortes = d
        .recortes
        .iter()
        .map(|(id, r)| {
            (
                id.clone(),
                motor.geometria_vectorial(&pasos(&r.trayecto), r.par_impar),
            )
        })
        .collect();
    let imagenes = d
        .piezas
        .iter()
        .map(|pz| match pz {
            Pieza::Imagen(i) => {
                let img = pindesk_codec::imagen::cargar_bytes(&i.datos).ok()?;
                let b = motor
                    .bitmap_desde_pixeles_premultiplicado(img.ancho, img.alto, &img.pixeles)
                    .ok()?;
                Some((b, (img.ancho as f32, img.alto as f32)))
            }
            Pieza::Camino(_) => None,
        })
        .collect();
    Hecho {
        figura: Arc::downgrade(v),
        motor: std::ptr::from_ref(motor) as usize,
        caminos,
        recortes,
        estilos: vec![None; d.piezas.len()],
        imagenes,
    }
}

/// Pinta `f` dentro de los recortes `cadena` (de fuera a dentro).
fn con_recortes(p: &Pintor, cadena: &[(&Geometria, [f32; 6])], f: &mut dyn FnMut(&Pintor)) {
    match cadena.split_first() {
        None => f(p),
        Some(((g, m), resto)) => p.con_recorte_de(g, m, |p| con_recortes(p, resto, f)),
    }
}

/// **Pinta `v` en `destino`** (en las unidades de lo que ya este puesto),
/// estirado a esa caja, con `alfa` (0–1). Todo en vectores: se ve nitido al
/// aumento que tenga la vista. Las lineas mas finas que un pixel de la
/// pantalla, de un pixel.
pub fn pintar(p: &Pintor, v: &Arc<Vectorial>, destino: RectF, alfa: f32) {
    let d = &v.dibujo;
    if d.ancho <= 0.0 || d.alto <= 0.0 || destino.ancho == 0.0 || destino.alto == 0.0 {
        return;
    }
    let clave = Arc::as_ptr(v) as usize;
    let motor = std::ptr::from_ref(p.motor()) as usize;
    HECHOS.with(|celda| {
        let mut hechos = celda.borrow_mut();
        // Lo de figuras que ya no existen, fuera.
        hechos.retain(|_, h| h.figura.strong_count() > 0);
        let rehacer = hechos
            .get(&clave)
            .is_none_or(|h| h.motor != motor || h.figura.as_ptr() != Arc::as_ptr(v));
        if rehacer {
            hechos.insert(clave, hacer(p, v));
        }
        let Some(h) = hechos.get_mut(&clave) else {
            return;
        };
        let (sx, sy) = (destino.ancho as f64 / d.ancho, destino.alto as f64 / d.alto);
        let base = [
            sx as f32,
            0.0,
            0.0,
            sy as f32,
            (destino.x as f64 - d.x0 * sx) as f32,
            (destino.y as f64 - d.y0 * sy) as f32,
        ];
        p.con_afin(&base, |p| {
            for (k, pz) in d.piezas.iter().enumerate() {
                let cadena: Vec<(&Geometria, [f32; 6])> = d
                    .cadena_de_recortes(pz)
                    .into_iter()
                    .filter_map(|r| {
                        h.recortes
                            .get(&r.id)
                            .and_then(Option::as_ref)
                            .map(|g| (g, afin(&r.matriz)))
                    })
                    .collect();
                let (caminos, estilos, imagenes) = (&h.caminos, &mut h.estilos, &h.imagenes);
                con_recortes(p, &cadena, &mut |p| match pz {
                    Pieza::Camino(c) => {
                        let Some(g) = caminos.get(k).and_then(Option::as_ref) else {
                            return;
                        };
                        p.con_afin(&afin(&c.matriz), |p| {
                            if let Some(col) = &c.relleno {
                                p.rellenar_geometria(g, color(col, alfa));
                            }
                            if let Some(col) = &c.trazo {
                                // Menos de un pixel en la pantalla: la linea
                                // fina de un pixel (como en el visor).
                                let fino = c.grosor * p.escala_puesta() < 1.0;
                                let ya = estilos
                                    .get(k)
                                    .and_then(Option::as_ref)
                                    .filter(|(f, _)| *f == fino)
                                    .map(|(_, e)| e.clone());
                                let estilo = ya.unwrap_or_else(|| {
                                    let e = p.motor().estilo_de_trazo(&pluma(c), c.grosor, fino);
                                    if let Some(s) = estilos.get_mut(k) {
                                        *s = Some((fino, e.clone()));
                                    }
                                    e
                                });
                                p.trazar_geometria(g, color(col, alfa), c.grosor, &estilo);
                            }
                        });
                    }
                    Pieza::Imagen(i) => {
                        let Some((b, (iw, ih))) = imagenes.get(k).and_then(Option::as_ref) else {
                            return;
                        };
                        // La imagen va en su caja (x, y, ancho, alto) con su
                        // matriz.
                        let caja = [i.ancho, 0.0, 0.0, i.alto, i.x, i.y];
                        p.con_afin(&afin(&vectorial::mul(&caja, &i.matriz)), |p| {
                            p.bitmap_translucido(
                                b,
                                RectF {
                                    x: 0.0,
                                    y: 0.0,
                                    ancho: 1.0,
                                    alto: 1.0,
                                },
                                Some(RectF {
                                    x: 0.0,
                                    y: 0.0,
                                    ancho: *iw,
                                    alto: *ih,
                                }),
                                Interpolacion::Lineal,
                                (i.opacidad * alfa).clamp(0.0, 1.0),
                            );
                        });
                    }
                });
            }
        });
    });
}

fn pluma(c: &vectorial::Camino) -> Pluma {
    Pluma {
        extremo: match c.extremo {
            Extremo::Plano => pindesk_render::vectorial::Extremo::Plano,
            Extremo::Redondo => pindesk_render::vectorial::Extremo::Redondo,
            Extremo::Cuadrado => pindesk_render::vectorial::Extremo::Cuadrado,
        },
        doblez: match c.union {
            Union::Inglete => Doblez::Inglete,
            Union::Redonda => Doblez::Redondo,
            Union::Bisel => Doblez::Bisel,
        },
        inglete: c.inglete,
        guiones: c.guiones.clone().map(|g| (g, c.fase)),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" data-pindesk=\"tomar-1\" viewBox=\"0 0 20 10\" width=\"20pt\" height=\"10pt\"><path d=\"M2 2L18 2L18 8L2 8Z\" fill=\"#000000\"/></svg>";

    #[test]
    fn un_svg_propio_se_lee_se_recuerda_y_su_reserva_tiene_su_proporcion() {
        let v = leer_bytes(SVG.as_bytes()).expect("se lee");
        assert_eq!(v.medida(), (80, 40));
        let r = reserva_de_diseno(&v).unwrap();
        assert_eq!((r.ancho, r.alto), (80, 40));
        // En medio, negro opaco; en la esquina, nada.
        let px = |x: u32, y: u32| &r.pixeles[((y * 80 + x) * 4) as usize..][..4];
        assert_eq!(px(40, 20), [0, 0, 0, 255]);
        assert_eq!(px(1, 1)[3], 0);
        assert!(leer_bytes(b"\x89PNG\r\n").is_none());
        let dir = std::env::temp_dir().join(format!("pindesk-vectorial-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("pc0000abcd");
        std::fs::write(&f, SVG).unwrap();
        assert!(es_fichero_svg(&f));
        let a = de_fichero(&f).unwrap();
        let b = de_fichero(&f).unwrap();
        assert!(Arc::ptr_eq(&a, &b), "leido una vez");
        registrar(7, a.clone());
        assert!(de_id(7).is_some_and(|x| Arc::ptr_eq(&x, &a)));
        assert!(de_id(0).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
