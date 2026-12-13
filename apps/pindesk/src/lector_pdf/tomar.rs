//! **«Tomar» del documento** (Android `94caf066`, `TomarEnElLector.kt`): la
//! herramienta del lector de PDF y del de Word o PowerPoint maquetado
//! (tomado de su PDF en vectores, `office::pdf_para_tomar`).
//!
//! **Es la cuarta opcion del riel** (Android 18c99979, el usuario: «que este
//! en la barra lateral como una cuarta opcion»): un clic en su boton entra
//! en Tomar sin pasar por el lapiz y otro sale; el clic derecho elige su
//! dibujo (`crate::icono_de_tomar`). Anotar, los marcos o poner un marcador
//! lo dejan, y entrar en Tomar deja lo otro
//! (`pindesk_ui::interfaz_de_los_visores::HerramientasDelRiel`).
//!
//! - **Clic**: elige el grupo de lo que hay debajo (la formula entera, la
//!   grafica con sus rotulos, la imagen) con la heuristica de la libreria
//!   (`pindesk_pdf_rapido::tomar`) y resalta el contorno de cada pieza;
//!   «−» y «+» (o la rueda sobre el panel, o las teclas) lo reducen o lo
//!   amplian.
//! - **Arrastrar**: enmarca con un rectangulo o, con «Lazo», rodea a mano.
//!
//! **Una sola accion: «Guardar»** (Android `246201d8`, el usuario: las
//! opciones de formatos, colores y copiar «no son utiles», y «cuando lo
//! guardo no se donde se guarda»). Un clic (o Ctrl+S) y lo elegido queda en
//! **«Mias»**, la libreria de figuras que se sincroniza, en el formato que
//! toca sin preguntar (`pdf::que_guardar`: vectores → el SVG propio, que el
//! lienzo pinta en vectores, `crate::figura_vectorial`; una imagen sola o
//! una hoja escaneada → PNG). Se guarda en otro hilo y sale un aviso corto,
//! «Guardado en Mias», con un «Ver» pequeno que se va solo
//! (`pindesk_ui::aviso_de_guardado`): «Ver» pasa a anotar con el panel de
//! las piezas abierto en «Mias» y la figura elegida. Desde «Mias» se
//! comparte con el boton derecho (`crate::dibujo::piezas`). En una hoja
//! escaneada avisa de que se recorta como imagen.
//!
//! Con «Tomar» puesto, el raton es suyo: la tinta no ve nada hasta quitarlo.

use std::sync::Arc;

use pindesk_pdf_rapido::Documento as DocumentoPdf;
use pindesk_pdf_rapido::tomar::{self as pdf, Formato, Opciones, QueGuardar, Seleccion, Tipo};
use pindesk_ui::aviso_de_guardado::{self as aviso, AvisoDeGuardado};

use super::*;

/// El azul de lo elegido (el de Android).
const ACENTO: Color = Color {
    r: 0.129,
    g: 0.588,
    b: 0.953,
    a: 1.0,
};
/// El ambar del aviso de hoja escaneada.
const AMBAR: Color = Color {
    r: 1.0,
    g: 0.8,
    b: 0.5,
    a: 1.0,
};
/// El azul claro de «Guardar» y su tinta (los de Android).
const AZUL_CLARO: Color = Color {
    r: 0.565,
    g: 0.792,
    b: 0.976,
    a: 1.0,
};
const TINTA_SOBRE_AZUL: Color = Color {
    r: 0.051,
    g: 0.106,
    b: 0.165,
    a: 1.0,
};
/// La holgura del clic, en pixeles de la pantalla (logicos).
const HOLGURA_PX: f32 = 8.0;
/// Lo que hay que mover el raton para que el clic sea un arrastre.
const UMBRAL_PX: f32 = 4.0;

/// Como se elige arrastrando.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Modo {
    #[default]
    Rectangulo,
    Lazo,
}

/// Un boton de «Tomar».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Boton {
    Dejar,
    Modo(Modo),
    Menos,
    Mas,
    /// La unica accion: a «Mias».
    Guardar,
    /// El cristal del panel, entre botones: no hace nada.
    Fondo,
}

/// Un arrastre en curso, en pixeles de la ventana.
struct Gesto {
    puntos: Vec<(f32, f32)>,
    movido: bool,
}

/// De donde se toma.
enum Fuente {
    Listo(Arc<DocumentoPdf>),
    Preparando,
    Sin,
}

/// El estado de «Tomar» en el lector.
#[derive(Default)]
pub(super) struct Tomar {
    /// La version del dibujo de «Tomar» (y de su boton) que se pinto
    /// (`crate::icono_de_tomar::version`): otra, a repintar.
    dibujo_visto: u32,
    pub(super) activo: bool,
    pub(super) sel: Option<Seleccion>,
    modo: Modo,
    gesto: Option<Gesto>,
    /// El ultimo clic (hoja, fracciones): «−»/«+» vuelven a tocar ahi.
    ultimo: Option<(usize, f64, f64)>,
    /// Guardando en «Mias» en otro hilo: el id de la figura, o `None` si no
    /// se pudo.
    guardando: Option<mpsc::Receiver<Option<String>>>,
    /// El aviso de «Guardado en Mias», con el id de lo guardado para «Ver».
    aviso: Option<AvisoDeGuardado<String>>,
    /// Donde se pinto el aviso (para su «Ver»).
    cajas_del_aviso: Option<aviso::Cajas>,
    /// El documento no se puede tomar.
    sin_motor: bool,
    /// Office: el PDF en vectores (hecho o por hacer) y el hilo que lo hace.
    pdf_office: Option<PathBuf>,
    preparando: Option<mpsc::Receiver<bool>>,
    botones: Vec<(RectF, Boton)>,
    panel: Option<RectF>,
}

impl Tomar {
    /// Si hay algo en otro hilo (el PDF de un Office, guardar): el bucle
    /// tiene que volver a mirar.
    pub(super) fn trabajando(&self) -> bool {
        self.preparando.is_some() || self.guardando.is_some()
    }

    /// Cuando se va el aviso de «guardado» (para los plazos del bucle).
    pub(super) fn plazo(&self) -> Option<u64> {
        self.aviso.as_ref().map(|a| a.hasta + 1)
    }

    fn boton_en(&self, q: (f32, f32)) -> Option<Boton> {
        if !self.activo {
            return None;
        }
        self.botones
            .iter()
            .rev()
            .find(|(r, _)| dentro(r, q.0, q.1))
            .map(|(_, b)| *b)
            .or_else(|| {
                self.panel
                    .filter(|r| dentro(r, q.0, q.1))
                    .map(|_| Boton::Fondo)
            })
    }
}

/// Lo que paso con un evento.
#[derive(Debug, Default, Clone)]
pub(super) struct Hecho {
    pub(super) consumido: bool,
    pub(super) capturar: bool,
    pub(super) soltar: bool,
    /// «Ver» del aviso: el lector abre «Mias» con esta figura elegida.
    pub(super) ver_en_mias: Option<String>,
}

fn consumido() -> Hecho {
    Hecho {
        consumido: true,
        ..Hecho::default()
    }
}

fn local(m: Marco, q: pindesk_geom::Punto) -> (f32, f32) {
    ((q.x - m.area.x) as f32, (q.y - m.area.y) as f32)
}

/// La hoja y las fracciones bajo un punto de la ventana.
fn a_hoja(e: &Estado, m: Marco, q: (f32, f32)) -> Option<(usize, f64, f64)> {
    if e.hojas.cuantas() == 0 {
        return None;
    }
    let s = px(e, m);
    let y = e.y + q.1 / s;
    let i = e.hojas.en(y);
    let alto = *e.hojas.altos.get(i)?;
    let fy = (y - e.hojas.arriba[i]) / alto.max(1e-3);
    let fx = (e.x + q.0 / s) / vista::ANCHO_HOJA;
    (0.0..=1.0)
        .contains(&fy)
        .then_some((i, fx as f64, fy as f64))
}

/// Un punto de la hoja `i` (fracciones) en la ventana.
fn a_pantalla(e: &Estado, m: Marco, i: usize, fx: f64, fy: f64) -> Option<(f32, f32)> {
    let s = px(e, m);
    let arriba = *e.hojas.arriba.get(i)?;
    let alto = *e.hojas.altos.get(i)?;
    Some((
        (fx as f32 * vista::ANCHO_HOJA - e.x) * s,
        (arriba + fy as f32 * alto - e.y) * s,
    ))
}

fn caja_en_pantalla(e: &Estado, m: Marco, i: usize, c: [f64; 4]) -> Option<RectF> {
    let a = a_pantalla(e, m, i, c[0], c[1])?;
    let b = a_pantalla(e, m, i, c[2], c[3])?;
    Some(RectF {
        x: a.0.min(b.0),
        y: a.1.min(b.1),
        ancho: (a.0 - b.0).abs(),
        alto: (a.1 - b.1).abs(),
    })
}

fn avisar(e: &mut Estado, texto: String) {
    e.aviso = Some((texto, ahora_ms() + 3000));
}

/// **El documento del que se toma**: el PDF del lector o, en un Office, su
/// PDF en vectores (que se empieza a hacer la primera vez, en otro hilo).
fn fuente(e: &mut Estado, ruta: &Path) -> Fuente {
    if e.office.is_none() {
        return match pindesk_pdf_rapido::abierto(ruta) {
            Some(d) if !d.necesita_clave() => Fuente::Listo(d),
            _ => Fuente::Sin,
        };
    }
    if e.tomar.preparando.is_some() {
        return Fuente::Preparando;
    }
    if let Some(p) = &e.tomar.pdf_office {
        return match p
            .is_file()
            .then(|| pindesk_pdf_rapido::abierto(p))
            .flatten()
        {
            Some(d) => Fuente::Listo(d),
            None => Fuente::Sin,
        };
    }
    match office::pdf_para_tomar(e, ruta) {
        None => Fuente::Sin,
        Some((destino, hacer)) => {
            e.tomar.pdf_office = Some(destino.clone());
            match hacer {
                None => match pindesk_pdf_rapido::abierto(&destino) {
                    Some(d) => Fuente::Listo(d),
                    None => Fuente::Sin,
                },
                Some(hacer) => {
                    let (tx, rx) = mpsc::channel();
                    let lanzado = std::thread::Builder::new()
                        .name("tomar-office-pdf".into())
                        .spawn(move || {
                            let _ = tx.send(hacer());
                        });
                    if lanzado.is_err() {
                        return Fuente::Sin;
                    }
                    e.tomar.preparando = Some(rx);
                    Fuente::Preparando
                }
            }
        }
    }
}

/// Cada vuelta del bucle: si el PDF de un Office ya esta, si se eligio otro
/// dibujo (en este visor, en otro o en Ajustes) o se quito el boton (en
/// Ajustes: tomando, se deja, que su boton era la salida) y si se puso otra
/// herramienta del riel, que deja Tomar. `true` si hay que repintar.
pub(super) fn vuelta(e: &mut Estado, textos: &Catalogo) -> bool {
    let mut repintar = false;
    let v = crate::icono_de_tomar::version();
    if v != e.tomar.dibujo_visto {
        e.tomar.dibujo_visto = v;
        if e.tomar.activo && !crate::icono_de_tomar::puesto() {
            dejar(e);
        }
        repintar = true;
    }
    // Anotar, los marcos o poner un marcador (con su boton o con su tecla)
    // dejan Tomar: van de uno en uno.
    if e.tomar.activo && (e.anotando || e.marcos.activo || e.poniendo_marca) {
        dejar(e);
        repintar = true;
    }
    if guardado(e, textos) {
        repintar = true;
    }
    if e.tomar.aviso.as_ref().is_some_and(|a| !a.vivo(ahora_ms())) {
        e.tomar.aviso = None;
        e.tomar.cajas_del_aviso = None;
        repintar = true;
    }
    preparado(e) || repintar
}

/// Si acabo de guardarse en «Mias» lo elegido: el aviso, con su «Ver».
fn guardado(e: &mut Estado, textos: &Catalogo) -> bool {
    let Some(rx) = &e.tomar.guardando else {
        return false;
    };
    let hecho = match rx.try_recv() {
        Ok(h) => h,
        Err(mpsc::TryRecvError::Empty) => return false,
        Err(mpsc::TryRecvError::Disconnected) => None,
    };
    e.tomar.guardando = None;
    match hecho {
        Some(id) => {
            e.tomar.aviso = Some(AvisoDeGuardado::nuevo(
                textos.t("tomar-guardado"),
                Some((textos.t("tomar-ver"), id)),
                ahora_ms(),
            ));
        }
        None => avisar(e, textos.t("tomar-fallo")),
    }
    true
}

fn preparado(e: &mut Estado) -> bool {
    let Some(rx) = &e.tomar.preparando else {
        return false;
    };
    match rx.try_recv() {
        Ok(bien) => {
            e.tomar.preparando = None;
            if !bien {
                e.tomar.sin_motor = true;
                e.tomar.pdf_office = None;
            }
            true
        }
        Err(mpsc::TryRecvError::Empty) => false,
        Err(mpsc::TryRecvError::Disconnected) => {
            e.tomar.preparando = None;
            e.tomar.sin_motor = true;
            e.tomar.pdf_office = None;
            true
        }
    }
}

/// Pone o quita «Tomar».
pub(super) fn alternar(e: &mut Estado, ruta: &Path) {
    let t = &mut e.tomar;
    t.activo = !t.activo;
    t.sel = None;
    t.gesto = None;
    t.ultimo = None;
    if t.activo {
        t.sin_motor = false;
        // El documento, ya: un Office empieza a hacer su PDF.
        if matches!(fuente(e, ruta), Fuente::Sin) {
            e.tomar.sin_motor = true;
        }
    }
}

/// Deja «Tomar» (otra herramienta del riel se puso). Lo que se este
/// guardando acaba igual; su aviso ya no sale.
pub(super) fn dejar(e: &mut Estado) {
    e.tomar.activo = false;
    e.tomar.sel = None;
    e.tomar.gesto = None;
    e.tomar.aviso = None;
    e.tomar.cajas_del_aviso = None;
}

/// Los puntos de la hoja `i` por pixel de la ventana.
fn puntos_por_px(e: &Estado, m: Marco, d: &DocumentoPdf, i: usize) -> f64 {
    let Some((w, _)) = d.tomar_medida(i) else {
        return 1.0;
    };
    let ancho_px = (px(e, m) * vista::ANCHO_HOJA) as f64;
    w / ancho_px.max(1.0)
}

fn tocar(
    e: &mut Estado,
    m: Marco,
    ruta: &Path,
    textos: &Catalogo,
    (i, fx, fy): (usize, f64, f64),
    nivel: i32,
) {
    let Fuente::Listo(d) = fuente(e, ruta) else {
        return;
    };
    let tol = (HOLGURA_PX * m.e) as f64 * puntos_por_px(e, m, &d, i);
    match d.tomar_tocar(i, fx, fy, tol, nivel) {
        Some(s) => e.tomar.sel = Some(s),
        None => {
            e.tomar.sel = None;
            avisar(e, textos.t("tomar-nada"));
        }
    }
}

fn rodear(e: &mut Estado, m: Marco, ruta: &Path, textos: &Catalogo, puntos: &[(f32, f32)]) {
    let Fuente::Listo(d) = fuente(e, ruta) else {
        return;
    };
    let en_hoja: Vec<(usize, f64, f64)> = puntos.iter().filter_map(|q| a_hoja(e, m, *q)).collect();
    let Some(i) = en_hoja.first().map(|h| h.0) else {
        return;
    };
    let propios: Vec<(f64, f64)> = en_hoja
        .iter()
        .filter(|h| h.0 == i)
        .map(|h| (h.1, h.2))
        .collect();
    if propios.len() < 2 {
        return;
    }
    let fr = if e.tomar.modo == Modo::Rectangulo || propios.len() < 3 {
        let (mut a, mut b) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
        for (x, y) in &propios {
            a = (a.0.min(*x), a.1.min(*y));
            b = (b.0.max(*x), b.1.max(*y));
        }
        pdf::rectangulo(a, b)
    } else {
        propios
    };
    e.tomar.ultimo = None;
    match d.tomar_region(i, &fr) {
        Some(s) => e.tomar.sel = Some(s),
        None => {
            e.tomar.sel = None;
            avisar(e, textos.t("tomar-nada"));
        }
    }
}

/// «−» o «+»: el mismo sitio, otro nivel.
fn nivel(e: &mut Estado, m: Marco, ruta: &Path, textos: &Catalogo, paso: i32) {
    let (Some(s), Some(u)) = (e.tomar.sel.as_ref(), e.tomar.ultimo) else {
        return;
    };
    if s.nivel < 0 {
        return;
    }
    let n = (s.nivel + paso).clamp(0, 3);
    if n != s.nivel {
        tocar(e, m, ruta, textos, u, n);
    }
}

// ---------------------------------------------------------------------------
// Lo que hacen los botones

/// **Guardar en «Mias»**, en el formato que toca y sin preguntar: una
/// imagen sola, su original; un escaneado, su recorte en PNG; lo demas
/// (formulas, graficas, dibujos, texto), el SVG propio (`pdf::que_guardar`).
/// Devuelve el id de la figura guardada. Trabajo de disco: en otro hilo.
fn guardar_en_mias(d: &DocumentoPdf, s: &Seleccion) -> Option<String> {
    use pindesk_motor2d::figuras_propias::libreria;
    let op = Opciones::default();
    let carpeta = libreria::carpeta(&crate::biblioteca_figuras::raiz_de_datos());
    let ahora = ahora_ms() as i64;
    let como_png = |b: &[u8]| -> Option<String> {
        let png = if libreria::es_png(b) {
            Some(b.to_vec())
        } else {
            pindesk_codec::imagen::cargar_bytes(b)
                .ok()
                .and_then(|i| pindesk_codec::codificar_png(&i).ok())
        }?;
        libreria::guardar_png(&carpeta, &png, ahora)
            .ok()
            .map(|(f, _)| f.id)
    };
    match pdf::que_guardar(s, &op) {
        QueGuardar::Original => d.tomar_original(s).and_then(|(b, _)| como_png(&b)),
        QueGuardar::PngRecortado => d
            .tomar_exportar(s, Formato::Png, &op, pdf::escala_png(s))
            .and_then(|b| como_png(&b)),
        QueGuardar::Svg => d
            .tomar_exportar(s, Formato::Svg, &op, 1.0)
            .and_then(|b| libreria::guardar_svg(&carpeta, &b, ahora).ok())
            .map(|(f, _)| f.id),
    }
}

/// **«Guardar»**: a «Mias» en otro hilo; al acabar, el aviso (`vuelta`).
fn guardar(e: &mut Estado, ruta: &Path, textos: &Catalogo) {
    if e.tomar.guardando.is_some() {
        return;
    }
    let Some(s) = e.tomar.sel.clone() else {
        return;
    };
    let Fuente::Listo(d) = fuente(e, ruta) else {
        return;
    };
    let (tx, rx) = mpsc::channel();
    let lanzado = std::thread::Builder::new()
        .name("tomar-guardar".into())
        .spawn(move || {
            let _ = tx.send(guardar_en_mias(&d, &s));
        });
    match lanzado {
        Ok(_) => {
            e.tomar.aviso = None;
            e.tomar.guardando = Some(rx);
        }
        Err(err) => {
            tracing::warn!(?err, "tomar: no se pudo lanzar el guardado");
            avisar(e, textos.t("tomar-fallo"));
        }
    }
}

fn pulsar(e: &mut Estado, m: Marco, ruta: &Path, textos: &Catalogo, b: Boton) {
    match b {
        Boton::Dejar => alternar(e, ruta),
        Boton::Fondo => {}
        Boton::Modo(modo) => e.tomar.modo = modo,
        Boton::Menos => nivel(e, m, ruta, textos, -1),
        Boton::Mas => nivel(e, m, ruta, textos, 1),
        Boton::Guardar => guardar(e, ruta, textos),
    }
}

// ---------------------------------------------------------------------------
// Los eventos

/// **Un evento con «Tomar» puesto**: su panel, el raton sobre el documento
/// y las teclas suyas. El riel y los botones del lector van antes.
pub(super) fn evento(
    e: &mut Estado,
    ev: &EventoOverlay,
    ruta: &Path,
    m: Marco,
    textos: &Catalogo,
) -> Hecho {
    match *ev {
        EventoOverlay::BotonPulsado(q) => {
            let q = local(m, q);
            e.raton = q;
            // «Ver» del aviso de «guardado».
            if let (Some(a), Some(c)) = (&e.tomar.aviso, &e.tomar.cajas_del_aviso)
                && let Some(id) = a.pulsado(c, q.0, q.1)
            {
                e.tomar.aviso = None;
                e.tomar.cajas_del_aviso = None;
                return Hecho {
                    ver_en_mias: Some(id),
                    ..consumido()
                };
            }
            if let Some(b) = e.tomar.boton_en(q) {
                pulsar(e, m, ruta, textos, b);
                return consumido();
            }
            if !e.tomar.activo || super::el_lector_primero(e, m) {
                return Hecho::default();
            }
            e.tomar.gesto = Some(Gesto {
                puntos: vec![q],
                movido: false,
            });
            Hecho {
                capturar: true,
                ..consumido()
            }
        }
        EventoOverlay::RatonMovido(q) => {
            let q = local(m, q);
            e.raton = q;
            let Some(g) = e.tomar.gesto.as_mut() else {
                return Hecho::default();
            };
            let ultimo = *g.puntos.last().unwrap_or(&q);
            let inicio = g.puntos[0];
            if !g.movido && (q.0 - inicio.0).hypot(q.1 - inicio.1) > UMBRAL_PX * m.e {
                g.movido = true;
            }
            if g.movido && (q.0 - ultimo.0).hypot(q.1 - ultimo.1) > 3.0 {
                g.puntos.push(q);
            }
            consumido()
        }
        EventoOverlay::BotonSoltado(q) => {
            let Some(g) = e.tomar.gesto.take() else {
                return Hecho::default();
            };
            let q = local(m, q);
            e.raton = q;
            if g.movido {
                let mut puntos = g.puntos;
                if puntos.last() != Some(&q) {
                    puntos.push(q);
                }
                rodear(e, m, ruta, textos, &puntos);
            } else if let Some(h) = a_hoja(e, m, g.puntos[0]) {
                e.tomar.ultimo = Some(h);
                tocar(e, m, ruta, textos, h, 1);
            } else {
                e.tomar.sel = None;
            }
            Hecho {
                soltar: true,
                ..consumido()
            }
        }
        // La rueda sobre el panel: agrupar menos o mas.
        EventoOverlay::Rueda(delta)
            if e.tomar.activo
                && e.tomar
                    .panel
                    .is_some_and(|r| dentro(&r, e.raton.0, e.raton.1)) =>
        {
            nivel(e, m, ruta, textos, if delta > 0 { 1 } else { -1 });
            consumido()
        }
        EventoOverlay::Tecla { vk, ctrl, alt, .. } if e.tomar.activo && !alt => {
            const VK_ESCAPE: u32 = 0x1B;
            const VK_ADD: u32 = 0x6B;
            const VK_SUBTRACT: u32 = 0x6D;
            const VK_OEM_PLUS: u32 = 0xBB;
            const VK_OEM_MINUS: u32 = 0xBD;
            let b = match (vk, ctrl) {
                (VK_ESCAPE, false) => {
                    if e.tomar.gesto.take().is_none() && e.tomar.sel.take().is_none() {
                        alternar(e, ruta);
                    }
                    return consumido();
                }
                (VK_ADD | VK_OEM_PLUS, false) => Boton::Mas,
                (VK_SUBTRACT | VK_OEM_MINUS, false) => Boton::Menos,
                (v, false) if v == b'R' as u32 => Boton::Modo(Modo::Rectangulo),
                (v, false) if v == b'L' as u32 => Boton::Modo(Modo::Lazo),
                (v, true) if v == b'S' as u32 && e.tomar.sel.is_some() => Boton::Guardar,
                _ => return Hecho::default(),
            };
            pulsar(e, m, ruta, textos, b);
            consumido()
        }
        EventoOverlay::Caracter(_) if e.tomar.activo => consumido(),
        _ => Hecho::default(),
    }
}

// ---------------------------------------------------------------------------
// Pintar

/// Lo elegido y el arrastre, sobre las hojas (en pixeles de la ventana).
pub(super) fn pintar_encima(e: &Estado, p: &Pintor, m: Marco) {
    if !e.tomar.activo {
        return;
    }
    let k = m.e;
    if let Some(s) = &e.tomar.sel {
        for pz in s.piezas.iter().take(4000) {
            let Some(r) = caja_en_pantalla(e, m, s.pagina, pz.caja) else {
                continue;
            };
            p.rellenar(r, con_alfa(ACENTO, 0.10));
            p.trazar_redondeado(r, 0.0, 1.2 * k, con_alfa(ACENTO, 0.7));
        }
        if let Some(r) = caja_en_pantalla(e, m, s.pagina, s.caja) {
            let h = 3.0 * k;
            let (x0, y0, x1, y1) = (r.x - h, r.y - h, r.x + r.ancho + h, r.y + r.alto + h);
            p.polilinea_discontinua(
                &[(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)],
                2.0 * k,
                ACENTO,
            );
        }
    }
    if let Some(g) = e
        .tomar
        .gesto
        .as_ref()
        .filter(|g| g.movido && g.puntos.len() >= 2)
    {
        let t = &g.puntos;
        let vertices: Vec<(f32, f32)> = match e.tomar.modo {
            Modo::Lazo => t.clone(),
            Modo::Rectangulo => {
                let (a, b) = (t[0], t[t.len() - 1]);
                vec![(a.0, a.1), (b.0, a.1), (b.0, b.1), (a.0, b.1)]
            }
        };
        p.poligono(&vertices, con_alfa(ACENTO, 0.12));
        let mut cerrado = vertices.clone();
        cerrado.push(vertices[0]);
        p.polilinea(&cerrado, 2.0 * k, ACENTO);
    }
}

/// Una ficha del panel.
struct Ficha {
    texto: String,
    boton: Boton,
    elegida: bool,
}

fn nombre_del_tipo(t: Tipo) -> &'static str {
    match t {
        Tipo::Formula => "tomar-tipo-formula",
        Tipo::Grafica => "tomar-tipo-grafica",
        Tipo::Imagen => "tomar-tipo-imagen",
        Tipo::Texto => "tomar-tipo-texto",
        Tipo::Dibujo => "tomar-tipo-dibujo",
        _ => "tomar-tipo-mezcla",
    }
}

/// **El panel de «Tomar»**, puesto: arriba, debajo de la pastilla del
/// nombre (donde sale tambien la tira de los marcadores). En pixeles de la
/// ventana.
pub(super) fn pintar_interfaz(e: &mut Estado, p: &Pintor, m: Marco, textos: &Catalogo) {
    e.tomar.botones.clear();
    e.tomar.panel = None;
    e.tomar.cajas_del_aviso = None;
    if !e.tomar.activo {
        return;
    }
    pintar_panel(e, p, m, textos, 60.0 * m.e);
    pintar_aviso(e, p, m);
}

/// **El aviso corto de «Guardado en Mias»**, abajo, con su «Ver».
fn pintar_aviso(e: &mut Estado, p: &Pintor, m: Marco) {
    let Some(a) = e.tomar.aviso.as_ref().filter(|a| a.vivo(ahora_ms())) else {
        return;
    };
    let k = m.e;
    let tam = 14.0 * k;
    let (w, h) = p.medir_texto(&a.texto, tam);
    let accion = a.accion.as_ref().map(|(rotulo, _)| rotulo.as_str());
    let medida_accion = accion.map(|r| p.medir_texto(r, tam).0);
    let c = aviso::cajas(m.ancho, m.alto, w, h, medida_accion, k);
    let pastilla = RectF {
        x: c.pastilla.x,
        y: c.pastilla.y,
        ancho: c.pastilla.ancho,
        alto: c.pastilla.alto,
    };
    p.rellenar_redondeado(
        pastilla,
        pastilla.alto / 2.0,
        Color {
            r: 0.125,
            g: 0.129,
            b: 0.141,
            a: 0.95,
        },
    );
    p.texto(&a.texto, c.texto.0, c.texto.1, tam, Color::BLANCO);
    if let (Some(rotulo), Some(r)) = (accion, c.accion) {
        let r = RectF {
            x: r.x,
            y: r.y,
            ancho: r.ancho,
            alto: r.alto,
        };
        if dentro(&r, e.raton.0, e.raton.1) {
            p.rellenar_redondeado(r, r.alto / 2.0, con_alfa(Color::BLANCO, 0.12));
        }
        let (wr, hr) = p.medir_texto(rotulo, tam);
        p.texto(
            rotulo,
            r.x + (r.ancho - wr) / 2.0,
            r.y + (r.alto - hr) / 2.0,
            tam,
            AZUL_CLARO,
        );
    }
    e.tomar.cajas_del_aviso = Some(c);
}

fn pintar_panel(e: &mut Estado, p: &Pintor, m: Marco, textos: &Catalogo, debajo_de: f32) {
    let k = m.e;
    let tam = 13.5 * k;
    let t = &e.tomar;
    let preparando = t.preparando.is_some();
    // El titulo: lo que es lo elegido, o como se elige.
    let titulo = if t.sin_motor {
        textos.t("tomar-sin-motor")
    } else if preparando {
        textos.t("tomar-preparando")
    } else if let Some(s) = &t.sel {
        textos.t(nombre_del_tipo(s.tipo))
    } else if t.modo == Modo::Lazo {
        textos.t("tomar-pista-lazo")
    } else {
        textos.t("tomar-pista")
    };
    // Como se elige y, con algo elegido, **«Guardar»** y nada mas.
    let mut fila = vec![
        Ficha {
            texto: textos.t("tomar-rectangulo"),
            boton: Boton::Modo(Modo::Rectangulo),
            elegida: t.modo == Modo::Rectangulo,
        },
        Ficha {
            texto: textos.t("tomar-lazo"),
            boton: Boton::Modo(Modo::Lazo),
            elegida: t.modo == Modo::Lazo,
        },
    ];
    if t.sel.is_some() {
        fila.push(Ficha {
            texto: textos.t("figp-guardar"),
            boton: Boton::Guardar,
            elegida: false,
        });
    }
    let filas = [fila];
    let escaneada = t.sel.as_ref().is_some_and(|s| s.escaneada);
    let niveles = t.sel.as_ref().filter(|s| s.nivel >= 0).map(|s| s.nivel);

    // Medidas: el panel, centrado bajo la barra.
    let ancho = (m.ancho - 32.0 * k).min(760.0 * k).max(200.0 * k);
    let x0 = (m.ancho - ancho) / 2.0;
    let y0 = debajo_de + 10.0 * k;
    let margen = 10.0 * k;
    let alto_ficha = 32.0 * k;
    let hueco = 4.0 * k;
    let lado_boton = 32.0 * k;
    // Primera fila: el titulo y, a la derecha, −, + y cerrar.
    let mut botones: Vec<(RectF, Boton, String)> = Vec::new();
    let mut derecha = x0 + ancho - margen;
    let mut iconos: Vec<(Boton, &str)> = vec![(Boton::Dejar, "✕")];
    if niveles.is_some() {
        iconos.push((Boton::Mas, "+"));
        iconos.push((Boton::Menos, "−"));
    }
    for (b, _) in &iconos {
        derecha -= lado_boton;
        botones.push((
            RectF {
                x: derecha,
                y: y0 + margen,
                ancho: lado_boton,
                alto: lado_boton,
            },
            *b,
            String::new(),
        ));
        derecha -= hueco;
    }
    // El dibujo de «Tomar», delante del titulo: se ve que se esta tomando.
    let lado_dibujo = 28.0 * k;
    let x_titulo = x0 + margen + lado_dibujo + 8.0 * k;
    let ancho_titulo = (derecha - x_titulo - margen).max(40.0 * k);
    let (_, alto_titulo) = p.medir_texto_ajustado(&titulo, tam, ancho_titulo);
    let mut y = y0 + margen + alto_titulo.max(lado_boton) + hueco;
    let aviso_escaneada = escaneada.then(|| textos.t("tomar-escaneado"));
    let alto_aviso = aviso_escaneada.as_ref().map_or(0.0, |a| {
        p.medir_texto_ajustado(a, tam, ancho - 2.0 * margen).1 + hueco
    });
    let y_aviso = y;
    y += alto_aviso;
    let mut fichas: Vec<(RectF, Boton, String, bool)> = Vec::new();
    for fila in &filas {
        let mut x = x0 + margen;
        for f in fila {
            let (w, _) = p.medir_texto(&f.texto, tam);
            let wf = w + 28.0 * k;
            if x > x0 + margen && x + wf > x0 + ancho - margen {
                x = x0 + margen;
                y += alto_ficha + hueco;
            }
            // «Guardar», a la derecha de la fila.
            if f.boton == Boton::Guardar {
                x = x.max(x0 + ancho - margen - wf);
            }
            fichas.push((
                RectF {
                    x,
                    y,
                    ancho: wf,
                    alto: alto_ficha,
                },
                f.boton,
                f.texto.clone(),
                f.elegida,
            ));
            x += wf + hueco;
        }
        y += alto_ficha + hueco;
    }
    let panel = RectF {
        x: x0,
        y: y0,
        ancho,
        alto: y - y0 + margen - hueco,
    };

    // Pintar.
    p.rellenar_redondeado(
        RectF {
            y: panel.y + 2.0 * k,
            ..panel
        },
        14.0 * k,
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.30,
        },
    );
    p.rellenar_redondeado(panel, 14.0 * k, con_alfa(lector::cristal(), 0.97));
    crate::icono_de_tomar::pintar(
        p,
        crate::icono_de_tomar::elegido(),
        RectF {
            x: x0 + margen,
            y: y0 + margen + (lado_boton - lado_dibujo) / 2.0,
            ancho: lado_dibujo,
            alto: lado_dibujo,
        },
    );
    p.texto_ajustado(
        &titulo,
        x_titulo,
        y0 + margen + (lado_boton - alto_titulo).max(0.0) / 2.0,
        tam,
        ancho_titulo,
        TEXTO,
    );
    if let Some(a) = &aviso_escaneada {
        p.texto_ajustado(a, x0 + margen, y_aviso, tam, ancho - 2.0 * margen, AMBAR);
    }
    let raton = e.raton;
    let mut nombre_encima = None;
    for ((r, b, _), (_, icono)) in botones.iter().zip(&iconos) {
        let activo = match b {
            Boton::Menos => niveles.is_some_and(|n| n > 0),
            Boton::Mas => niveles.is_some_and(|n| n < 3),
            _ => true,
        };
        if activo && dentro(r, raton.0, raton.1) {
            p.rellenar_redondeado(*r, r.alto / 2.0, con_alfa(TEXTO, 0.12));
            nombre_encima = Some((
                *r,
                textos.t(match b {
                    Boton::Menos => "tomar-menos",
                    Boton::Mas => "tomar-mas",
                    _ => "tomar-dejar",
                }),
            ));
        }
        let t = 18.0 * k;
        let (w, h) = p.medir_texto(icono, t);
        p.texto(
            icono,
            r.x + (r.ancho - w) / 2.0,
            r.y + (r.alto - h) / 2.0,
            t,
            if activo { TEXTO } else { APAGADO },
        );
    }
    let listo = !preparando && !e.tomar.sin_motor && e.tomar.guardando.is_none();
    for (r, b, texto, elegida) in &fichas {
        let fuerte = *b == Boton::Guardar;
        if fuerte {
            // La unica accion, rellena con el azul claro (la de Android).
            let fondo = if !listo {
                con_alfa(AZUL_CLARO, 0.4)
            } else if dentro(r, raton.0, raton.1) {
                con_alfa(AZUL_CLARO, 0.85)
            } else {
                AZUL_CLARO
            };
            p.rellenar_redondeado(*r, r.alto / 2.0, fondo);
        } else if *elegida {
            p.rellenar_redondeado(*r, r.alto / 2.0, con_alfa(TEXTO, 0.16));
        } else if dentro(r, raton.0, raton.1) {
            p.rellenar_redondeado(*r, r.alto / 2.0, con_alfa(TEXTO, 0.10));
        }
        let (_, h) = p.medir_texto(texto, tam);
        let color = if fuerte {
            TINTA_SOBRE_AZUL
        } else if !listo {
            APAGADO
        } else if *elegida {
            ACENTO
        } else {
            TEXTO
        };
        p.texto(texto, r.x + 14.0 * k, r.y + (r.alto - h) / 2.0, tam, color);
    }
    // El nombre del boton bajo el raton, debajo del panel.
    if let Some((r, nombre)) = nombre_encima {
        let (w, h) = p.medir_texto(&nombre, 13.0 * k);
        let caja = RectF {
            x: (r.x + r.ancho / 2.0 - w / 2.0 - 8.0 * k)
                .clamp(0.0, (m.ancho - w - 16.0 * k).max(0.0)),
            y: panel.y + panel.alto + 6.0 * k,
            ancho: w + 16.0 * k,
            alto: h + 10.0 * k,
        };
        p.rellenar_redondeado(caja, 6.0 * k, con_alfa(lector::cristal(), 0.97));
        p.texto(&nombre, caja.x + 8.0 * k, caja.y + 5.0 * k, 13.0 * k, TEXTO);
    }
    let t = &mut e.tomar;
    t.panel = Some(panel);
    t.botones = botones.into_iter().map(|(r, b, _)| (r, b)).collect();
    // Sin documento listo, las fichas de lo elegido no hacen nada.
    t.botones.extend(
        fichas
            .into_iter()
            .filter(|(_, b, _, _)| listo || matches!(b, Boton::Modo(_)))
            .map(|(r, b, _, _)| (r, b)),
    );
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_panel_solo_responde_con_tomar_puesto() {
        let mut t = Tomar {
            panel: Some(RectF {
                x: 100.0,
                y: 0.0,
                ancho: 200.0,
                alto: 100.0,
            }),
            ..Tomar::default()
        };
        t.botones.push((
            RectF {
                x: 110.0,
                y: 10.0,
                ancho: 40.0,
                alto: 30.0,
            },
            Boton::Mas,
        ));
        // Sin Tomar puesto no hay nada suyo (ya no hay pastilla: su boton
        // es el del riel).
        assert_eq!(t.boton_en((120.0, 20.0)), None);
        assert_eq!(t.boton_en((10.0, 10.0)), None);
        t.activo = true;
        assert_eq!(t.boton_en((120.0, 20.0)), Some(Boton::Mas));
        assert_eq!(t.boton_en((250.0, 80.0)), Some(Boton::Fondo));
        assert_eq!(t.boton_en((500.0, 80.0)), None);
    }
}
