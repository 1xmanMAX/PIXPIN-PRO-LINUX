//! **El lector de PDF**: todas las hojas una debajo de otra, a pantalla
//! completa, para leer con la rueda y anotar encima de cualquiera sin crear
//! ningun proyecto. Puerto de `pdf/LectorPdfActivity.kt` del movil
//! (v0.60 el lector ligero, v0.69-v0.70 anotar sobre todas las hojas, v0.78
//! y v0.85 los espacios para anotar a boton, v0.81 los marcadores).
//!
//! # Con que se pinta
//!
//! Las hojas las dibuja **el motor propio** (Android `44f5afd6`, dentro de
//! `pindesk_pdf::Documento::renderizar` y `renderizar_trozo`): las letras y
//! las lineas se trazan a la resolucion pedida, asi que el trozo nitido de
//! muy de cerca sale nitido de verdad. `Windows.Data.Pdf` queda como «PDF:
//! dibujo ligero» (Ajustes → Rendimiento) y como red de las hojas que el
//! motor no puede. Se descarto WebView2 para esto: el visor de PDF de Edge
//! se ve bien, pero no deja poner la tinta **en la misma pasada** que la
//! hoja (seria otra vez el fallo de la tinta que va un fotograma por detras)
//! y cuesta un proceso del navegador por documento.
//!
//! Rasterizar una hoja son decenas de milisegundos, asi que va **en un hilo
//! aparte** con su propio `Documento` (el de WinRT no cruza de hilo): la
//! ventana le pide las hojas que se ven, por orden, y las pinta en cuanto
//! llegan; mientras, un hueco del tamano justo, porque las medidas de todas
//! las hojas se piden al abrir y el desplazamiento no salta. Mientras la
//! rueda cambia el aumento **no se rasteriza nada** (se estira lo que hay,
//! que es gratis) y al parar se pide la hoja a la resolucion nueva: es lo
//! que el movil aprendio con el pellizco.
//!
//! **La cola** (`cola`, 11-oct-2026): lo que se ve primero (la hoja mas
//! cercana al centro delante), luego las vecinas y al final el texto de la
//! hoja bajo el raton; cada lista nueva cancela lo que ya no se ve, lo
//! repetido se funde y lo ya entregado no se dibuja dos veces. Pasando hojas
//! deprisa no se pide nada (`MS_PASANDO`), y lo pintado se guarda dentro de
//! `PRESUPUESTO_MAPAS`, soltando lo mas lejano. **Muy de cerca** la hoja
//! entera se queda a `ANCHO_BASE` de fondo y lo que se ve llega nitido como
//! un trozo (`Documento::renderizar_trozo`); mientras, se ve lo de antes
//! estirado, sin huecos. Medido en `medir`.
//!
//! **Texto y enlaces** (`elegir`): leyendo, arrastrar sobre el texto lo
//! elige (doble clic la palabra, triple el renglon, Ctrl+C copia) y un
//! enlace del PDF lleva a su hoja o abre el navegador.
//!
//! **Marcar lo elegido** (`marcar`, 1-nov-2026): encima de lo elegido sale
//! la barrita de los pines (resaltar, ondulada, subrayar, tachar, tapar,
//! quitar) y la marca va a la capa de la hoja como dibujo. En una hoja
//! escaneada el texto lo pone el OCR (solo, al pasar el raton, o con T).
//!
//! # Las unidades y la tinta
//!
//! Cada hoja mide `vista::ANCHO_HOJA` (1400, el `PAGE_WIDTH` del movil) y
//! tiene **su propio dibujo**, con el cero en su esquina: los margenes para
//! anotar son las equis negativas y las de mas alla de 1400. La hoja y su
//! tinta se pintan con la misma transformada, asi que ni desplazar ni
//! acercar las separa. Cada dibujo va a `<nombre>.pdf.pixpin-anotado/
//! hoja-<n>.excalidraw` (ver `lector_tinta`).
//!
//! # Teclas y raton
//!
//! Rueda: pasar hojas. Ctrl+rueda: acercar o alejar hacia el raton.
//! Mayus+rueda o la rueda de lado: a los margenes. Arrastrar (izquierdo
//! leyendo, central siempre): mover. Doble clic fuera del texto: por tres
//! alli mismo, y acercado, al tamano (`doble_clic_en`; hasta 24 aumentos).
//! Flechas, AvPag/RePag, Espacio, Inicio/Fin. Ctrl+0 aumento normal. Ctrl+[ y Ctrl+] (o los mandos de los
//! lados, abajo, como en el movil): espacio para anotar a cada lado. `L`
//! escuchar en voz alta (`voz`).
//! `M` marcador, Ctrl+1..9 ir, clic derecho en su punto: quitar. `A`
//! anotar (P lapiz, R resaltador, E goma, 1-5 color, Ctrl+Z/Ctrl+Y). `G`
//! ajustes. Esc salir.
//!
//! # Word y PowerPoint
//!
//! Un `.docx` o un `.pptx` se abre **en este mismo lector**, con sus paginas
//! tal como las imprime Office: lo que cambia es de donde salen las hojas
//! (maquetadas y pintadas en vectores en este hilo, ver `office`), y todo lo
//! demas (el pin, el aumento, la tinta, buscar, escuchar, el negativo) es lo
//! de un PDF. Ademas: elegir texto con el raton y Ctrl+C, los
//! hipervinculos, imprimir (Ctrl+P) y, en un PowerPoint, pasar de una en una
//! y presentar (F5).

#![forbid(unsafe_code)]

use anyhow::{Context, Result};
use pindesk_codec::imagen::ImagenRgba;
use pindesk_docs::{lectura, vista};
use pindesk_motor2d::marcas::{self, Marca};
use pindesk_motor2d::pintado::{self, Orden};
use pindesk_motor2d::vector::Punto2;
use pindesk_render::icono::material;
use pindesk_render::{Color, Pintor, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_store::{Catalogo, Ubicacion};
use pindesk_ui::riel_marcas::DestinoRiel;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

use crate::lector::{
    self, APAGADO, CRISTAL, DORADO, EMOJIS, FONDO_PDF, PAPEL_DEL_MARGEN, RAYA, TEXTO, ahora_ms,
    con_alfa, dentro,
};
use crate::lector_tinta::{self, Capa, Tinta};
use crate::overlay::Recursos;
use pindesk_pdf::rapido::teselas as teselas_rapido;

/// Las medidas, el indice y el texto sin esperar a Windows.
mod adelanto;
/// Lo que otro escribe en las capas con el lector abierto, a la vista.
mod al_dia;
mod cola;
/// Las pegatinas de comentario (`crate::comentarios`) sobre sus paginas.
mod comentar;
pub(crate) mod elegir;
pub(crate) mod encajes;
/// Imprimir el PDF entero (el clic derecho en el boton del marco).
mod entero;
/// Marcar el texto leyendo: resaltar, subrayar, tachar, tapar.
mod marcar;
#[cfg(test)]
mod medir;
/// Los niveles de optimizacion (Android `2becaa6d`): medir, empezar y aprender.
mod niveles;
pub(crate) mod office;
/// De cerca, las teselas nitidas del motor propio encima de la hoja base.
mod teselas;
/// La tinta de cada hoja en una imagen mientras se mueve (Android `daafe173`).
mod tinta_en_imagen;
/// «Tomar» del documento: formulas, graficas e imagenes, a «Mias» o fuera.
mod tomar;
mod vivo;
mod voz;

pub(crate) use office::DeOffice;

/// La pastilla del nombre se va sola tras esto.
const MS_DE_LA_PASTILLA: u64 = 2600;
/// Tras cambiar el aumento, lo que se espera antes de volver a rasterizar:
/// dos muescas seguidas no piden dos rasterizados (el respiro del movil).
const MS_ZOOM_FIRME: u64 = 180;
/// El tope de pixeles de una hoja rasterizada: un A1 a cuatro veces el
/// ancho de la pantalla serian cincuenta megas por hoja
/// (`PIXELES_POR_HOJA` del movil). Con el tope la hoja sale a menos
/// aumento del pedido, pero sale.
const PIXELES_POR_HOJA: f32 = 16_000_000.0;
/// Los anchos de rasterizado van por escalones: sin ellos cada muesca de la
/// rueda pediria otra hoja de un pixel mas.
const ESCALON: u32 = 256;
/// Hojas que se guardan pintadas por encima y por debajo de las que se ven.
const HOJAS_DE_RESERVA: usize = 3;
/// **El presupuesto de los mapas de bits** de las hojas: lo que se ve entra
/// siempre; las vecinas, de la mas cercana a la mas lejana, mientras quepan.
/// Medido con la tesis de muestra (306 hojas): sin el, al acercar al maximo
/// se juntaban 110-160 MB de hojas a 16 megapixeles. Dividido en los
/// equipos justos ([`presupuesto_mapas`]): lo que se ve entra igual.
const PRESUPUESTO_MAPAS: usize = 96 << 20;

/// [`PRESUPUESTO_MAPAS`] para este equipo (`pindesk_render::memoria`).
fn presupuesto_mapas() -> usize {
    pindesk_render::memoria::presupuesto(PRESUPUESTO_MAPAS)
}
/// El ancho maximo de una hoja entera. Mas cerca, la hoja entera se queda a
/// este ancho (de fondo) y lo que se ve llega nitido como un trozo
/// (`cola::trozo_para`): una hoja entera a 7000 pixeles serian 200 MB y
/// varios segundos; el trozo de la pantalla, unos megas y lo de una hoja.
const ANCHO_BASE: u32 = 2048;
/// Pasar hojas deprisa (cambia la de arriba dos veces en menos de esto): no
/// se piden las que pasan, que llegarian cuando ya no se ven (medido: de
/// 4 a 12 hojas dibujadas en vano al pasar cien con la rueda).
const MS_PASANDO: u64 = 60;
/// El PDF se guarda en memoria para sacar el texto de una hoja solo si es
/// de este tamano o menos; mas grande, se lee cada vez.
const BYTES_PARA_GUARDAR: u64 = 48 << 20;
/// Aire arriba y abajo del documento, en unidades: una hoja sola no queda
/// pegada al borde (el hueco del 28 % del movil con una hoja).
const AIRE: f32 = 60.0;
/// Lo mas que se aleja: se ven varias hojas a la vez. En el movil sin
/// espacios no se aleja por debajo de 1 porque 1 ya es la hoja de borde a
/// borde; en un monitor apaisado 1 es una hoja en medio, y alejar para ver
/// por donde se va es de lo mas util.
const ZOOM_MINIMO_PDF: f32 = 0.3;

const VK_ESCAPE: u32 = 0x1B;
const VK_ESPACIO: u32 = 0x20;
const VK_PRIOR: u32 = 0x21;
const VK_NEXT: u32 = 0x22;
const VK_END: u32 = 0x23;
const VK_HOME: u32 = 0x24;
const VK_LEFT: u32 = 0x25;
const VK_UP: u32 = 0x26;
const VK_RIGHT: u32 = 0x27;
const VK_DOWN: u32 = 0x28;
const VK_0: u32 = 0x30;
const VK_A: u32 = 0x41;
const VK_D: u32 = 0x44;
const VK_G: u32 = 0x47;
const VK_F: u32 = 0x46;
const VK_F2: u32 = 0x71;
const VK_F3: u32 = 0x72;
const VK_M: u32 = 0x4D;
const VK_N: u32 = 0x4E;
const VK_L: u32 = 0x4C;
const VK_S: u32 = 0x53;
const VK_T: u32 = 0x54;
const VK_Y: u32 = 0x59;
const VK_Z: u32 = 0x5A;
const VK_C: u32 = 0x43;
const VK_P: u32 = 0x50;
const VK_F5: u32 = 0x74;
const VK_MAS: u32 = 0xBB;
const VK_MENOS: u32 = 0xBD;
const VK_MAS_NUM: u32 = 0x6B;
const VK_MENOS_NUM: u32 = 0x6D;
/// `[` y `]` en un teclado espanol o ingles (`VK_OEM_4` y `VK_OEM_6`).
const VK_CORCHETE_ABRE: u32 = 0xDB;
const VK_CORCHETE_CIERRA: u32 = 0xDD;

/// Las paginas pedidas para la proxima vez que se abra cada fichero (la
/// cita del asistente: `abrir` con `pagina`). Se toman al abrir.
static PAGINA_AL_ABRIR: std::sync::Mutex<Vec<(std::path::PathBuf, u32)>> =
    std::sync::Mutex::new(Vec::new());

/// **Que la proxima vez que se abra `ruta` empiece en `pagina`** (desde 0),
/// en vez de donde se dejo.
pub fn abrir_en_la_pagina(ruta: &Path, pagina: u32) {
    let mut v = PAGINA_AL_ABRIR.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|(r, _)| r != ruta);
    v.push((ruta.to_path_buf(), pagina));
    drop(v);
    despertar(ruta);
}

/// La pagina pedida para `ruta`, si la hay (y se olvida).
fn tomar_pagina_al_abrir(ruta: &Path) -> Option<u32> {
    let mut v = PAGINA_AL_ABRIR.lock().unwrap_or_else(|e| e.into_inner());
    let i = v.iter().position(|(r, _)| r == ruta)?;
    Some(v.remove(i).1)
}

/// Lo que se busca al abrir un fichero (el asistente: `abrir` con
/// `buscar`). Como [`PAGINA_AL_ABRIR`], se toma al abrir.
static BUSQUEDA_AL_ABRIR: std::sync::Mutex<Vec<(std::path::PathBuf, String)>> =
    std::sync::Mutex::new(Vec::new());

/// **Que la proxima vez que se abra `ruta` busque `texto`** y lo ensene.
pub fn abrir_buscando(ruta: &Path, texto: &str) {
    let mut v = BUSQUEDA_AL_ABRIR.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|(r, _)| r != ruta);
    v.push((ruta.to_path_buf(), texto.to_string()));
    drop(v);
    despertar(ruta);
}

/// Los espacios para anotar que pidio el asistente (`ESPACIO_IZQUIERDA` o
/// `ESPACIO_DERECHA`), por fichero: el lector abierto los abre en su
/// siguiente vuelta; cerrado, ya estan en su `.pixpin-lectura`.
static ESPACIOS_PEDIDOS: std::sync::Mutex<Vec<(std::path::PathBuf, u8)>> =
    std::sync::Mutex::new(Vec::new());

/// **Que el lector de `ruta` tenga abierto el espacio `lado`** (no lo
/// cierra si ya lo estaba).
pub fn pedir_espacio(ruta: &Path, lado: u8) {
    let mut v = ESPACIOS_PEDIDOS.lock().unwrap_or_else(|e| e.into_inner());
    v.push((ruta.to_path_buf(), lado));
    if v.len() > 32 {
        v.remove(0);
    }
    drop(v);
    despertar(ruta);
}

fn tomar_espacio_pedido(ruta: &Path) -> Option<u8> {
    let mut v = ESPACIOS_PEDIDOS.lock().unwrap_or_else(|e| e.into_inner());
    let i = v.iter().position(|(r, _)| r == ruta)?;
    Some(v.remove(i).1)
}

fn tomar_busqueda_al_abrir(ruta: &Path) -> Option<String> {
    let mut v = BUSQUEDA_AL_ABRIR.lock().unwrap_or_else(|e| e.into_inner());
    let i = v.iter().position(|(r, _)| r == ruta)?;
    Some(v.remove(i).1)
}

/// Los ficheros con un lector abierto ahora (15-oct, el asistente: «ve a la
/// pagina 12» con el PDF ya delante), con la ventana de cada uno. Ese lector
/// mira en cada vuelta si le piden una pagina o una busqueda
/// ([`abrir_en_la_pagina`], [`abrir_buscando`]) y va ahi, sin abrir otra
/// ventana; quien lo pide lo despierta ([`despertar`]), que el bucle duerme
/// sin plazo cuando no hay nada que hacer.
static ABIERTOS: std::sync::Mutex<Vec<(std::path::PathBuf, isize)>> =
    std::sync::Mutex::new(Vec::new());

/// Si hay un lector abierto con `ruta`.
pub fn esta_abierto(ruta: &Path) -> bool {
    ABIERTOS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|(r, _)| r == ruta)
}

/// **Despierta al lector de `ruta`**, si esta abierto: algo que mira en su
/// vuelta acaba de cambiar (una pagina pedida, un espacio para anotar).
pub fn despertar(ruta: &Path) {
    let v = ABIERTOS.lock().unwrap_or_else(|e| e.into_inner());
    for (r, hwnd) in v.iter() {
        if r == ruta {
            pindesk_shell::overlay::despertar(*hwnd);
        }
    }
}

/// **Despierta a todos los lectores abiertos**: lo que cambio puede ser de
/// cualquiera (la sincronizacion escribio capas o comentarios, el
/// asistente anoto, Lectura Veloz movio un 🟢, luna/sol). Cada uno mira lo
/// suyo y, si no era suyo, vuelve a dormir.
pub fn despertar_todos() {
    let v = ABIERTOS.lock().unwrap_or_else(|e| e.into_inner());
    for (_, hwnd) in v.iter() {
        pindesk_shell::overlay::despertar(*hwnd);
    }
}

/// Apunta el lector como abierto mientras viva.
struct Abierto(std::path::PathBuf, isize);

impl Abierto {
    fn nuevo(ruta: &Path, hwnd: isize) -> Abierto {
        ABIERTOS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((ruta.to_path_buf(), hwnd));
        Abierto(ruta.to_path_buf(), hwnd)
    }
}

impl Drop for Abierto {
    fn drop(&mut self) {
        let mut v = ABIERTOS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = v.iter().position(|(r, h)| *r == self.0 && *h == self.1) {
            v.remove(i);
        }
    }
}

/// Abre el lector con ese PDF, en su propio hilo (como el visor).
pub fn lanzar(idioma: pindesk_store::Idioma, ubicacion: Ubicacion, ruta: &Path) {
    let ruta = ruta.to_path_buf();
    // Ya abierto con su contrasena en otro visor: la misma copia en claro.
    let ya = crate::con_clave::retener(&ruta);
    let lanzado = std::thread::Builder::new()
        .name("lector-pdf".into())
        .spawn(move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let textos = Catalogo::nuevo(idioma);
            // **Con contrasena** (Android 0.210): se pide antes de abrir la
            // ventana; la copia en claro vive lo que viva `_clave`.
            let Some(_clave) = ya.or_else(|| crate::con_clave::puerta(&ruta, &textos)) else {
                return;
            };
            let hecho = crate::dispositivo_perdido::con_recursos("lector_pdf", |r| {
                abrir(r, &textos, &ubicacion, &ruta)
            });
            if let Err(e) = hecho {
                tracing::warn!(?e, ruta = %ruta.display(), "no se pudo abrir el lector de PDF");
            }
            al_cerrar(&ubicacion);
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el hilo del lector de PDF");
    }
}

/// **Al cerrar el lector**: si se estaba anotando la copia de un documento
/// de otra persona (una version vinculada, 27-oct-2026), el chat la recoge
/// ahora y no a la siguiente vuelta. Sin borradores apuntados, nada.
fn al_cerrar(ubicacion: &Ubicacion) {
    if pindesk_proyecto::versiones::hay_en_curso(ubicacion.raiz()) {
        crate::ventana_chat::refrescar();
    }
}

/// Si esto lo abre el lector de PDF.
pub fn se_abre(nombre: &str) -> bool {
    pindesk_docs::extension(nombre) == "pdf"
}

/// Si esto lo abre el lector con sus paginas de Office: los Word y los
/// PowerPoint de ahora (`.docx`, `.docm`, `.dotx`, `.dotm`, `.pptx`,
/// `.pptm`, `.ppsx`, `.ppsm`, `.potx`, `.potm`). Los de antes (`.doc`,
/// `.ppt`) no son un ZIP y van por otro camino.
pub fn se_abre_office(nombre: &str) -> bool {
    // Por la extension de verdad: un fichero llamado «docx» a secas no lo es.
    pindesk_office::tipo_de(&format!("x.{}", pindesk_docs::extension(nombre))).is_some()
}

/// **Abre un Word o un PowerPoint** en el lector, como un pin, en su propio
/// hilo. Leer el paquete son milisegundos; si no se deja (roto, cifrado,
/// otra cosa con esa extension), va a donde iba antes: el Word al lector de
/// documentos (`visor`) y el PowerPoint a presentarlo por PowerPoint.
pub fn lanzar_office(idioma: pindesk_store::Idioma, ubicacion: Ubicacion, ruta: &Path) {
    let empezo = std::time::Instant::now();
    let ruta = ruta.to_path_buf();
    let ya = crate::con_clave::retener(&ruta);
    let lanzado = std::thread::Builder::new().name("lector-office".into()).spawn(move || {
        let _com = pindesk_shell::ComDelHilo::iniciar();
        // **Un Word o un PowerPoint con contrasena** ya no es un ZIP: se pide
        // y se lee su copia en claro (Android 0.210).
        let Some(_clave) = ya.or_else(|| crate::con_clave::puerta(&ruta, &Catalogo::nuevo(idioma))) else {
            return;
        };
        let documento = match pindesk_office::Documento::abrir(&ruta) {
            Ok(d) => d,
            Err(err) => {
                tracing::warn!(%err, ruta = %ruta.display(), "office: no se pudo leer; se abre como antes");
                como_antes(idioma, ubicacion, &ruta);
                return;
            }
        };
        tracing::info!(ms = empezo.elapsed().as_millis() as u64, tipo = ?documento.tipo(), "office: documento leido");
        let textos = Catalogo::nuevo(idioma);
        let mut documento = Some(documento);
        let hecho = crate::dispositivo_perdido::con_recursos("lector_office", |r| {
            // Si el dispositivo se pierde, la ventana se rehace y el
            // documento se vuelve a leer (el de antes se fue con ella).
            let documento = match documento.take() {
                Some(d) => d,
                None => pindesk_office::Documento::abrir(&ruta).map_err(|e| anyhow::anyhow!("{e}"))?,
            };
            abrir_con(r, &textos, &ubicacion, &ruta, Some(DeOffice { documento, idioma, empezo }))
        });
        if let Err(e) = hecho {
            tracing::warn!(?e, ruta = %ruta.display(), "no se pudo abrir el lector de Office");
        }
        al_cerrar(&ubicacion);
    });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el hilo del lector de Office");
    }
}

/// A donde iba un Word o un PowerPoint antes de este lector.
fn como_antes(idioma: pindesk_store::Idioma, ubicacion: Ubicacion, ruta: &Path) {
    let nombre = pindesk_docs::nombre(ruta);
    match pindesk_office::tipo_de(&nombre) {
        Some(pindesk_office::Tipo::PowerPoint) => {
            crate::diapositivas::lanzar_con_powerpoint(idioma, ubicacion, ruta)
        }
        _ if crate::visor::se_abre(&nombre) => crate::visor::lanzar(idioma, ubicacion, ruta),
        _ => {
            if let Err(e) = pindesk_shell::abrir::abrir(ruta) {
                tracing::warn!(?e, "office: tampoco se pudo abrir con su programa");
            }
        }
    }
}

// ---------------------------------------------------------------------------
// El hilo que rasteriza

enum Pedido {
    /// Lo que hace falta, con su prioridad: sustituye a la lista anterior
    /// (lo que ya no se ve no se pinta; ver `cola`). `visto` es la ultima
    /// entrega que la ventana ya recogio.
    Quiero {
        lista: Vec<(cola::Prioridad, cola::Trabajo)>,
        visto: u64,
    },
    /// El PDF entero con lo anotado: las ordenes de cada hoja que tiene
    /// algo, lo que se abre a cada lado y donde escribirlo.
    Exportar {
        tinta: HashMap<usize, Vec<Orden>>,
        altos: Vec<f32>,
        espacios: (f32, f32),
        /// Los marcadores, que van al indice del PDF.
        marcas: Vec<Marca>,
        destino: PathBuf,
    },
    /// T: el texto de una hoja por el OCR, aunque el PDF traiga el suyo
    /// (`marcar`). Llega como un `Llega::Texto` mas.
    Reconocer { hoja: usize },
}

enum Llega {
    Medidas(Vec<(f32, f32)>),
    /// Una hoja entera o un trozo, con su numero de entrega; sin imagen si
    /// no se pudo dibujar (y no se vuelve a pedir). `propia`: la hoja la
    /// pinto el motor propio, y de cerca lleva teselas (`teselas`).
    Hecho {
        serie: u64,
        trabajo: cola::Trabajo,
        img: Option<ImagenRgba>,
        propia: bool,
    },
    /// El texto y los enlaces de una hoja (o nada si no se pudo leer).
    Texto {
        serie: u64,
        hoja: usize,
        hoja_pdf: Option<elegir::HojaPdf>,
    },
    NoSeAbre(String),
    /// No se abre el PDF: se dice si es que tiene contrasena o esta danado.
    NoSeAbrePdf(PathBuf),
    Progreso(usize, usize),
    Exportado(std::result::Result<PathBuf, String>),
}

fn hilo_de_hojas(
    ruta: PathBuf,
    pedidos: mpsc::Receiver<Pedido>,
    salida: mpsc::Sender<Llega>,
    ventana: isize,
) {
    let avisar = |l: Llega| {
        let _ = salida.send(l);
        pindesk_shell::overlay::despertar(ventana);
    };
    // De fondo (Android `6ab71a2a`): las hojas no le quitan la CPU a la
    // ventana mientras se acerca o se mueve (ver `teselas`).
    let _ = pindesk_shell::prioridad::hilo_por_debajo_de_lo_normal();
    // Las medidas del propio PDF, a la vez que Windows lo abre (`adelanto`).
    let adelanto = adelanto::medir(&ruta, &salida, ventana);
    let documento = match pindesk_pdf::Documento::abrir(&ruta) {
        Ok(d) => d,
        Err(e) => {
            // Con contrasena o danado son cosas distintas (Android 0.210).
            avisar(match e {
                pindesk_pdf::ErrorPdf::Cifrado(_)
                | pindesk_pdf::ErrorPdf::Corrupto { .. }
                | pindesk_pdf::ErrorPdf::NoEsPdf(_) => Llega::NoSeAbrePdf(ruta.clone()),
                otro => Llega::NoSeAbre(otro.to_string()),
            });
            return;
        }
    };
    let (medidas, mandar) = adelanto.recoger(documento.paginas() as usize, || documento.medidas());
    // La proporcion de cada hoja (alto entre ancho), para los trozos.
    let proporciones: Vec<f32> = medidas
        .iter()
        .map(|&(w, h)| if w > 0.0 && h > 0.0 { h / w } else { 1.414 })
        .collect();
    if mandar {
        avisar(Llega::Medidas(medidas));
    }
    let mut cola = cola::Cola::default();
    // El PDF en memoria para el texto de las hojas, leido la primera vez, y
    // su indice ya leido (`adelanto::texto_de_la_hoja`).
    let guardado = std::cell::OnceCell::new();
    let mut vistazo = None;
    // El texto que puso el OCR, por hoja: leer una hoja escaneada cuesta un
    // segundo y la ventana suelta el texto de las hojas lejanas.
    let mut reconocidas: HashMap<usize, pindesk_pdf::texto::PaginaDeTexto> = HashMap::new();
    loop {
        // Sin trabajo se duerme hasta el siguiente pedido; con trabajo solo
        // mira si ha llegado una lista mas nueva.
        let primero = if cola.vacia() {
            match pedidos.recv() {
                Ok(p) => Some(p),
                Err(_) => {
                    tracing::debug!(
                        cancelados = cola.cancelados,
                        en_vano = cola.en_vano,
                        "lector-pdf: cola de hojas"
                    );
                    return;
                }
            }
        } else {
            None
        };
        for p in primero
            .into_iter()
            .chain(std::iter::from_fn(|| pedidos.try_recv().ok()))
        {
            match p {
                Pedido::Quiero { lista, visto } => cola.pedir(lista, visto),
                Pedido::Exportar {
                    tinta,
                    altos,
                    espacios,
                    marcas,
                    destino,
                } => {
                    let hecho = exportar(
                        &documento,
                        &tinta,
                        &altos,
                        espacios,
                        &marcas,
                        &destino,
                        &|n, t| avisar(Llega::Progreso(n, t)),
                    );
                    avisar(Llega::Exportado(hecho.map(|_| destino)));
                }
                Pedido::Reconocer { hoja } => {
                    let mut h =
                        adelanto::texto_de_la_hoja(documento.ruta(), &guardado, &mut vistazo, hoja)
                            .unwrap_or_default();
                    if let Some(t) = marcar::reconocer_hoja(&documento, hoja, false) {
                        reconocidas.insert(hoja, t.clone());
                        h.texto = t;
                    }
                    h.reconocida = true;
                    avisar(Llega::Texto {
                        serie: 0,
                        hoja,
                        hoja_pdf: Some(h),
                    });
                }
            }
        }
        let Some(t) = cola.tomar() else { continue };
        match t {
            cola::Trabajo::Hoja { hoja, ancho } => {
                let img = documento
                    .renderizar(hoja as u32, ancho)
                    .map_err(|e| tracing::warn!(?e, hoja, "hoja del PDF que no se pudo dibujar"))
                    .ok();
                // La pinto el motor propio: de cerca, teselas del mismo motor.
                let propia = img.is_some() && documento.pinta_el_propio(hoja as u32);
                let (serie, _) = cola.entregar(t);
                avisar(Llega::Hecho {
                    serie,
                    trabajo: t,
                    img,
                    propia,
                });
            }
            cola::Trabajo::Trozo { hoja, .. } => {
                let proporcion = proporciones.get(hoja).copied().unwrap_or(1.414);
                let img = cola::trozo_en_fracciones(t, proporcion).and_then(|(f, w, h)| {
                    documento
                        .renderizar_trozo(hoja as u32, (f[0], f[1], f[2], f[3]), w, h)
                        .map_err(|e| {
                            tracing::warn!(?e, hoja, "trozo del PDF que no se pudo dibujar")
                        })
                        .ok()
                });
                let (serie, _) = cola.entregar(t);
                avisar(Llega::Hecho {
                    serie,
                    trabajo: t,
                    img,
                    propia: false,
                });
            }
            cola::Trabajo::Texto { hoja } => {
                let mut hoja_pdf =
                    adelanto::texto_de_la_hoja(documento.ruta(), &guardado, &mut vistazo, hoja);
                // **Una hoja escaneada**: su texto por el OCR, el mismo de
                // los pines, para elegirlo y marcarlo (`marcar`).
                if let Some(h) = hoja_pdf.as_mut() {
                    if let Some(t) = reconocidas.get(&hoja) {
                        h.texto = t.clone();
                        h.reconocida = true;
                    } else if marcar::sin_texto(&h.texto)
                        && let Some(t) = crate::ocr_de_escaneados::ya_leida(documento.ruta(), hoja)
                    {
                        // Ya leida por el OCR otro dia (o por el agente): la
                        // capa guardada en el lector propio, al instante.
                        reconocidas.insert(hoja, t.clone());
                        h.texto = t;
                        h.reconocida = true;
                    } else if marcar::sin_texto(&h.texto)
                        && pindesk_ocr::disponible()
                        && let Some(t) = marcar::reconocer_hoja(&documento, hoja, true)
                    {
                        reconocidas.insert(hoja, t.clone());
                        h.texto = t;
                        h.reconocida = true;
                    }
                }
                let (serie, _) = cola.entregar(t);
                avisar(Llega::Texto {
                    serie,
                    hoja,
                    hoja_pdf,
                });
            }
        }
    }
}

/// **Una hoja del PDF con lo anotado**, lista para cualquier formato: la
/// pagina como imagen (id `i + 1`: el cero lo reserva el escritor de PDF
/// para «sin imagen») a su ancho de unidades, la tinta encima y los espacios
/// para anotar que haya puestos. La usan el «Exportar» de aqui y la hoja de
/// compartir (`compartir.rs`), que asi sacan la misma hoja.
pub(crate) fn hoja_anotada(
    i: usize,
    altos: &[f32],
    tinta: Option<&[Orden]>,
    (izq, der): (f32, f32),
) -> Option<pindesk_motor2d::exportar::Hoja> {
    let alto = *altos.get(i)?;
    let mut ordenes = vec![Orden::Imagen {
        id_objeto: i as u64 + 1,
        x: 0.0,
        y: 0.0,
        ancho: vista::ANCHO_HOJA,
        alto,
        opacidad: 1.0,
        recorte: None,
        angulo: 0.0,
    }];
    ordenes.extend(tinta.unwrap_or_default().iter().cloned());
    Some(pindesk_motor2d::exportar::Hoja {
        nombre: String::new(),
        caja: (-izq, 0.0, vista::ANCHO_HOJA + der, alto),
        ordenes,
        marcos: Vec::new(),
        granos: Vec::new(),
        grafitos: Vec::new(),
    })
}

/// **El PDF con lo anotado** (el «Exportar» del lector del movil,
/// `ExportarPdfAnotado`): cada hoja dibujada a su ancho de unidades, con su
/// tinta encima y con los espacios para anotar que haya puestos, escrito con
/// el `pindesk_pdf::escribir` de siempre.
fn exportar(
    documento: &pindesk_pdf::Documento,
    tinta: &HashMap<usize, Vec<Orden>>,
    altos: &[f32],
    (izq, der): (f32, f32),
    marcas: &[Marca],
    destino: &Path,
    progreso: &dyn Fn(usize, usize),
) -> std::result::Result<(), String> {
    let total = altos.len();
    // **El PDF de siempre con lo anotado encima** (`PdfConAnotaciones` del
    // movil): texto que se busca, vectores y el peso del original mas la
    // tinta. Solo si no se deja (cifrado, roto) va como antes, pintado.
    let limpio = std::fs::read(documento.ruta()).ok().map(|mut b| {
        if let Some(n) = pindesk_pdf::cocido::largo_sin_lo_cocido(&b) {
            b.truncate(n);
        }
        b
    });
    let indice = crate::compartir::pdf_anotado::marcadores_de(marcas);
    if let Some(bytes) = limpio
        .and_then(|b| crate::compartir::pdf_anotado::con_tinta(&b, tinta, (izq, der), &indice))
    {
        progreso(total, total);
        if let Some(carpeta) = destino.parent() {
            std::fs::create_dir_all(carpeta).map_err(|e| e.to_string())?;
        }
        // Nunca encima: en Windows un fichero proyectado (el lector propio,
        // de este o de otro visor) no se deja recortar ni sustituir; se
        // aparta (Android `57584116`).
        return pindesk_pdf::rapido::escribir_encima(destino, &bytes).map_err(|e| e.to_string());
    }
    tracing::info!("el PDF no se deja anotar encima; se exporta pintado");
    let hojas: Vec<_> = (0..total)
        .filter_map(|i| hoja_anotada(i, altos, tinta.get(&i).map(Vec::as_slice), (izq, der)))
        .collect();
    // **Los marcadores, en el indice del PDF**: cada uno con su emoticono y
    // su hoja, y llevando a su altura, como el riel del lector.
    let indice: Vec<pindesk_pdf::escribir::Marcador> = marcas
        .iter()
        .filter_map(|m| {
            let hoja = marcas::pagina_de(m) as usize;
            let alto = *altos.get(hoja)?;
            Some(pindesk_pdf::escribir::Marcador {
                titulo: format!("{} Hoja {}", m.emoji, hoja + 1),
                hoja,
                y: marcas::alto_en_la_pagina(m) as f32 * alto,
            })
        })
        .collect();
    let hechas = std::cell::Cell::new(0usize);
    let bytes = pindesk_pdf::escribir::de_hojas_con_indice(
        &hojas,
        None,
        &|id| {
            let i = id.checked_sub(1)? as u32;
            hechas.set(hechas.get() + 1);
            progreso(hechas.get(), total);
            documento
                .renderizar(i, vista::ANCHO_HOJA as u32)
                .ok()
                .map(|img| pindesk_pdf::escribir::Pixeles {
                    ancho: img.ancho,
                    alto: img.alto,
                    rgba: img.pixeles,
                })
        },
        None,
        &indice,
    )
    .ok_or_else(|| "sin hojas".to_string())?;
    if let Some(carpeta) = destino.parent() {
        std::fs::create_dir_all(carpeta).map_err(|e| e.to_string())?;
    }
    pindesk_pdf::rapido::escribir_encima(destino, &bytes).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// La ventana

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Accion {
    Engranaje,
    /// Escuchar en voz alta (`voz`).
    Escuchar,
    /// Un boton de la barra de escuchar.
    Voz(crate::leer_en_voz::BotonVoz),
    /// Lo de la voz en el engranaje (las voces de Microsoft).
    AjusteVoz(crate::leer_en_voz::AjusteVoz),
    /// Un boton de los mandos de los lados.
    Lado(lector::BotonLado),
    #[allow(dead_code)]
    Exportar,
    /// La hoja de compartir de toda la aplicacion, con este PDF.
    Compartir,
    AbrirCarpeta,
    QuitarMarcas,
    QuitarTinta,
    /// «Al proyecto» (`LectorPdfActivity`): el PDF pasa a ser un proyecto con
    /// lo anotado en sus hojas, que asi viaja al sincronizar.
    AlProyecto,
    /// Pulsar el nombre: cambiarlo (D5).
    Renombrar,
    /// Pantalla completa o de vuelta a pin (`lector_pin`).
    PantallaCompleta,
    /// Un boton de la caja de buscar (D9).
    Buscar(crate::buscador::Boton),
    /// Office: el dialogo de imprimir (Ctrl+P).
    Imprimir,
    /// PowerPoint: presentar desde la que se mira (F5).
    Presentar,
    /// Word: el documento reflujado en el lector de documentos.
    ModoLectura,
    /// Luna/sol en pantalla completa (en pin va en su barra).
    Oscuro,
    /// **Que suba sola** (el boton de las dos flechas, o D).
    Auto,
    /// Un boton de la barra de la pagina que sube sola.
    AutoBoton(lector::BotonAuto),
    /// Los marcos numerados: imprimirlos todos y quitarlos todos (el menu
    /// del plano).
    ImprimirMarcos,
    BorrarMarcos,
    /// PDF: «Ver como texto», en el lector de Word (`visor::como_texto`).
    ComoTexto,
    /// Un boton de la barrita de marcar lo elegido (`marcar`).
    Marcar(pindesk_ui::barra_marcar::BotonMarcar),
    /// El cristal de la barrita, entre dos botones: no hace nada.
    FondoBarrita,
}

#[derive(Debug, Clone, Copy)]
enum Arrastre {
    Mover {
        desde: (f32, f32),
        vista: (f32, f32),
        movido: bool,
    },
    /// Anotando: el gesto entero va a la tinta (a la capa de su hoja, que
    /// guarda `Tinta::hoja`) aunque el raton se salga por abajo.
    Trazo,
    /// Office: eligiendo texto (lo lleva `office`).
    Elegir,
}

/// Lo que ocupa abajo la barra del lector (escuchar, subir sola): el boton
/// de comentar va encima.
const RESERVA_ABAJO: f32 = 56.0;

#[derive(Debug, Clone, Copy)]
struct Marco {
    ancho: f32,
    alto: f32,
    e: f32,
    escala_por_cien: u32,
    /// La del riel: la de Windows, mas compacta en una pantalla baja
    /// (`PinLector::por_cien_de_barras`).
    riel_por_cien: u32,
    /// La ventana en el escritorio: los eventos llegan en esas coordenadas.
    area: pindesk_geom::Rect,
}

struct Estado {
    nombre: String,
    ajustes: lectura::Ajustes,
    medidas: Vec<(f32, f32)>,
    hojas: vista::Hojas,
    /// Cada hoja ya pintada: con que ancho y su bitmap.
    pintadas: HashMap<usize, (u32, ID2D1Bitmap1)>,
    ultima_lista: Vec<(cola::Prioridad, cola::Trabajo)>,
    /// **El trozo nitido** de cada hoja que se ve muy de cerca y que pinta
    /// Windows (las del motor propio llevan `teselas`): su trabajo, su caja
    /// en unidades de la hoja y su bitmap. Se pinta encima de la hoja.
    trozos: HashMap<usize, (cola::Trabajo, RectF, ID2D1Bitmap1)>,
    /// **Las teselas** de las hojas que pinta el motor propio (`teselas`).
    teselas: teselas::TeselasDelLector,
    /// **Los niveles de optimizacion** (Android `2becaa6d`, `niveles`): lo
    /// medido moviendo el documento decide cuanto se aligeran las teselas.
    niveles: niveles::NivelesDelLector,
    /// **La tinta de cada hoja en una imagen** mientras se mueve (Android
    /// `41002daa` y `daafe173`, `tinta_en_imagen`).
    tinta_imagen: tinta_en_imagen::TintaDelLector,
    /// **Lo anotado mientras cambia el aumento** (Android `6ab71a2a`, «con
    /// anotaciones el lag incrementa»): las capas que se ven, pintadas una
    /// vez en una foto que solo se estira; al quedarse quieto, vectores
    /// otra vez. `foto_de`: las hojas que tiene.
    foto_capas: pindesk_render::FotoDeCapa,
    foto_de: std::collections::HashSet<usize>,
    /// La ultima entrega del hilo de las hojas que ya se recogio.
    visto: u64,
    /// Lo que el hilo no pudo dibujar: no se vuelve a pedir.
    fallidos: std::collections::HashSet<cola::Trabajo>,
    /// La hoja de arriba la ultima vez que cambio, y cuando: para saber si
    /// se estan pasando hojas deprisa (`MS_PASANDO`).
    paso: (usize, u64),
    pasando_hasta: u64,
    /// Elegir texto y seguir enlaces en un PDF (`elegir`).
    elegir: elegir::ElegirPdf,
    /// El gesto de elegir texto en vivo, en un PDF o en un Word (`vivo`).
    vivo: vivo::Vivo,
    /// Marcar lo elegido, en un PDF o en un Word (`marcar`).
    marcar: marcar::MarcarTexto,
    x: f32,
    y: f32,
    zoom: f32,
    zoom_cambiado: u64,
    marcas: Vec<Marca>,
    capas: HashMap<usize, Capa>,
    /// Como estaba en el disco cada capa leida: lo que escriba otro (el
    /// asistente, la sincronizacion) se ve sin reabrir (`al_dia`).
    al_dia: al_dia::AlDia,
    /// Donde va la capa de cada hoja: la hoja del proyecto si el PDF es de
    /// uno (y viaja al sincronizar, como en el movil), o junto al PDF.
    donde: crate::lector_pdf_proyecto::DondeVa,
    /// Las hojas tocadas, en orden, para que Ctrl+Z deshaga en la que toca.
    hechos: Vec<usize>,
    deshechos: Vec<usize>,
    anotando: bool,
    /// Las herramientas de dibujo del lienzo (`lector_tinta::Tinta`). Una para
    /// todo el PDF; cada evento va a la capa de su hoja.
    tinta: Tinta,
    /// «Tomar» del documento, la cuarta opcion del riel (`tomar`).
    tomar: tomar::Tomar,
    /// La hoja que la tinta cambio en el gesto en curso: al acabar se
    /// apunta en `hechos`, un paso por gesto, como antes.
    cambio_en: Option<usize>,
    ultimo_trazo: u64,
    arrastre: Option<Arrastre>,
    lateral: Option<(f32, u64)>,
    /// **Centrada a lo ancho** mientras el usuario no la mueva de lado (al
    /// abrir, y con Ctrl+0): como siempre, la hoja en medio de la ventana. En
    /// cuanto se arrastra, se va de lado o se acerca con la rueda, se queda
    /// donde la deja, sin iman al centro (`vista::libre`).
    centrada: bool,
    pastilla_hasta: u64,
    /// El ultimo clic sin arrastrar fuera del texto (cuando y donde), para
    /// el doble clic que acerca (`doble_clic_en`).
    clic_suelto: Option<(u64, (f32, f32))>,
    panel: bool,
    /// La ventana del lector: duena del menu «⋯».
    hwnd: isize,
    /// Los marcos numerados (`marcos_doc`), con la logica del plano.
    marcos: crate::marcos_doc::Marcos,
    /// Lo que guarda cada marcador ademas de su sitio: el zoom y el sitio
    /// exacto (`marcos_doc::Vistas`).
    vistas: crate::marcos_doc::Vistas,
    /// Fotografiando los marcos para imprimirlos en grupo.
    fotos: Option<FotosDeMarcos>,
    /// Pintar solo las hojas, sin interfaz (para esas fotos).
    fotografiando: bool,
    poniendo_marca: bool,
    /// El contenido en negativo (N, 10-oct-2026): solo al pintar, sin
    /// tocar el documento; la interfaz y la tinta quedan con sus colores.
    en_negativo: bool,
    /// **Modo oscuro** (luna/sol de la barra, `crate::oscuro`): la hoja de
    /// un PDF con la luz invertida y el tono conservado al pintarla (sin
    /// tocar la cache de hojas); la de un Word o un PowerPoint, con el papel
    /// oscuro y su texto claro (`PintorOffice::poner_oscuro`).
    oscuro: bool,
    encima: DestinoRiel,
    aviso: Option<(String, u64)>,
    botones: Vec<(RectF, Accion)>,
    raton: (f32, f32),
    /// Por que no se pudo abrir, si no se pudo.
    error: Option<String>,
    /// Se esta escribiendo el PDF anotado.
    exportando: bool,
    /// Buscar dentro (D9): la caja y el texto de las hojas.
    hallar: HallarPdf,
    /// El nombre de la pastilla y, si se esta cambiando, lo escrito (D5).
    renombre: crate::renombrar_doc::Pastilla,
    /// **Escuchando** (la barra de abajo): la voz y los trozos de las hojas (`voz`).
    voz: Option<voz::VozDelPdf>,
    /// Se pidio escuchar y el texto del PDF aun no habia llegado.
    escuchar_al_llegar: bool,
    /// Se pidio el menu de las voces de Microsoft (lo saca el bucle).
    elegir_voz: bool,
    /// Engancharse a la voz de la app en cuanto llegue el texto: el PDF se
    /// estaba escuchando con el lector cerrado.
    engancharse: bool,
    /// **Como un pin** (`lector_pin`): fuera de pantalla completa la pastilla
    /// de arriba no se pinta (lo suyo va en la barra de fuera).
    en_pin: bool,
    /// Si la barra de fuera (la del pin) se ve: el riel se va con ella.
    barra_del_pin: bool,
    /// **Mirando, las barras se apartan al mover la vista** y vuelven al
    /// parar (`pindesk_ui::barras_al_mover`), y si lo estan ahora: el riel,
    /// la pastilla y el boton de comentar se van con la barra del pin.
    al_mover: pindesk_ui::barras_al_mover::BarrasAlMover,
    apartadas: bool,
    /// Pantalla completa (o volver a pin) pedida desde dentro: la pastilla o Esc.
    pedir_pantalla_completa: bool,
    /// **Un Word o un PowerPoint** (`office`): sus hojas maquetadas en vez
    /// de las del hilo del PDF.
    office: Option<office::HojasOffice>,
    /// **La pagina que sube sola** (la barra de abajo), si esta puesta.
    auto: Option<pindesk_docs::auto_desplazar::Marcha>,
    /// Las palabras del documento, en cuanto llega su texto: hasta entonces
    /// la barra dice «Contando las palabras…» y no corre.
    palabras: Option<usize>,
    /// Donde se recuerda la velocidad (`lector::ppm_guardadas`).
    ubicacion: Ubicacion,
    /// «Ver como texto» en marcha: lo que dira su hilo.
    como_texto: Option<mpsc::Receiver<Result<PathBuf, crate::visor::como_texto::NoSale>>>,
}

pub fn abrir(
    recursos: &Recursos,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
    ruta: &Path,
) -> Result<()> {
    abrir_con(recursos, textos, ubicacion, ruta, None)
}

/// El lector, con las hojas de un PDF o (con `de_office`) las de un Word o
/// un PowerPoint.
fn abrir_con(
    recursos: &Recursos,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
    ruta: &Path,
    de_office: Option<DeOffice>,
) -> Result<()> {
    // Las hojas de Office se pintan con el motor de esta ventana: el pintor,
    // antes que la ventana, y si no se puede (sin letras del sistema), como
    // antes.
    let office = match de_office {
        Some(d) => {
            let idioma = d.idioma;
            match office::HojasOffice::nuevo(d, &recursos.motor()) {
                Some(o) => Some(o),
                None => {
                    tracing::warn!("office: sin pintor (letras del sistema); se abre como antes");
                    como_antes(idioma, ubicacion.clone(), ruta);
                    return Ok(());
                }
            }
        }
        None => None,
    };
    // Cuenta como abierto para los grupos de ventanas (H9) mientras viva.
    let _grupo = crate::grupos_ventanas::apuntar(crate::grupos_ventanas::Clase::Lector {
        ruta: ruta.to_path_buf(),
    });
    let (area_pin, _) = crate::lector_pin::area_inicial();
    // La escala del monitor donde nace (el del raton), no la del principal:
    // con un portatil al 200 % y un monitor al 100 %, cada uno la suya.
    let escala_por_cien = pindesk_shell::overlay::escala_por_cien_en(area_pin);
    // Un Word o un PowerPoint de antes convertido lleva la etiqueta del
    // suyo (`.doc`), no la de la copia (`office_convertido`).
    let mut pin = crate::lector_pin::PinLector::nuevo(area_pin, escala_por_cien as f32 / 100.0)
        .con_extension(&pindesk_docs::extension(&pindesk_docs::nombre(
            &pindesk_proyecto::anotado::original_de(ruta).unwrap_or_else(|| ruta.to_path_buf()),
        )))
        // Abierto de fuera (de paso): «Guardar» en un chat.
        .con_guardar(crate::guardar_de_paso::es_de_paso(ubicacion.raiz(), ruta))
        // Y la pastilla de arriba: «Abrir con otra aplicación» abre el
        // original (el Word, no su PDF de paginas), si lo hay.
        .con_paso(Some(
            &pindesk_proyecto::anotado::original_de(ruta).unwrap_or_else(|| ruta.to_path_buf()),
        ));
    let mut area = pin.area;
    let mut marco = Marco {
        ancho: area.ancho as f32,
        alto: area.alto as f32,
        e: escala_por_cien as f32 / 100.0,
        escala_por_cien,
        riel_por_cien: pin.por_cien_de_barras(),
        area,
    };
    let titulo = if office.is_some() {
        "lector-office-titulo"
    } else {
        "lector-pdf-titulo"
    };
    let mut ventana = VentanaOverlay::nueva_normal(area, &textos.t(titulo))
        .context("no se pudo abrir la ventana del lector de PDF")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(
        &motor,
        &recursos.d3d(),
        ventana.handle(),
        area.ancho,
        area.alto,
    )
    .context("sin superficie para el lector de PDF")?;
    ventana.mostrar();
    ventana.enfocar();
    // Llevada a otro monitor, con la escala de Windows de ese monitor.
    pin.seguir_dpi(&ventana);
    // Todos los puntos del trazo y la presion del lapiz, como en el lienzo.
    ventana.pedir_entrada_fina();
    // Como un pin pero sin fijar (lo fija su pin): al frente, una ventana
    // mas entre las demas, y su barra fuera.
    pin.al_nacer(&ventana);
    pin.crear_barra(&motor, &recursos.d3d(), &ventana);
    // El nombre y el atajo de sus botones, para el globo de la barra.
    pin.poner_pistas(vec![
        (1, textos.t("lector-escuchar")),
        (4, textos.t("lector-auto")),
        (5, textos.t("compartir-lector")),
        (2, textos.t("lector-mas")),
        (3, textos.t("lector-presentar")),
    ]);

    let (tx_pedidos, rx_pedidos) = mpsc::channel::<Pedido>();
    let (tx_llega, rx_llega) = mpsc::channel::<Llega>();
    let hwnd = ventana.handle().0 as isize;
    // Antes que nada: de que proyecto es, y lo anotado antes junto al PDF
    // adoptado en sus hojas. Se pinta su copia limpia si la tiene.
    let donde = crate::lector_pdf_proyecto::DondeVa::de(ubicacion.raiz(), ruta, ahora_ms() as i64);
    let ruta_hilo = donde.documento(ruta);
    // Las teselas leen el mismo PDF que el hilo de las hojas.
    let ruta_teselas = ruta_hilo.clone();
    // Un Office no tiene hilo de hojas: se maquetan y pintan aqui.
    let hilo = if office.is_none() {
        Some(
            std::thread::Builder::new()
                .name("lector-pdf-hojas".into())
                .spawn(move || hilo_de_hojas(ruta_hilo, rx_pedidos, tx_llega, hwnd))
                .context("sin hilo para dibujar las hojas")?,
        )
    } else {
        drop((rx_pedidos, tx_llega));
        None
    };

    // Con lo que viaja del chat encima, si es un adjunto (v0.96).
    let mut ajustes = crate::anotado_del_adjunto::leer(ruta);
    // Abierto desde una cita del asistente: en esa pagina, arriba.
    if let Some(p) = tomar_pagina_al_abrir(ruta) {
        ajustes.pagina = f64::from(p);
    }
    let mut e = Estado {
        nombre: pindesk_docs::sin_extension(&pindesk_docs::nombre(ruta)),
        marcas: marcas::de_texto(&ajustes.marcas),
        zoom: ajustes.zoom,
        ajustes,
        medidas: Vec::new(),
        hojas: vista::Hojas::default(),
        pintadas: HashMap::new(),
        ultima_lista: Vec::new(),
        trozos: HashMap::new(),
        teselas: teselas::TeselasDelLector::nuevo(ruta_teselas.clone(), hwnd),
        // Un Office no lleva teselas ni niveles.
        niveles: if office.is_none() {
            niveles::NivelesDelLector::al_abrir(ruta_teselas, hwnd)
        } else {
            Default::default()
        },
        tinta_imagen: tinta_en_imagen::TintaDelLector::nueva(),
        foto_capas: pindesk_render::FotoDeCapa::nueva(),
        foto_de: Default::default(),
        visto: 0,
        fallidos: Default::default(),
        paso: (0, 0),
        pasando_hasta: 0,
        elegir: Default::default(),
        vivo: Default::default(),
        marcar: Default::default(),
        x: 0.0,
        y: 0.0,
        zoom_cambiado: 0,
        capas: HashMap::new(),
        al_dia: Default::default(),
        donde,
        hechos: Vec::new(),
        deshechos: Vec::new(),
        anotando: false,
        tinta: Tinta::de_visor(crate::panel_dibujo::tipo::PDF),
        tomar: tomar::Tomar::default(),
        cambio_en: None,
        ultimo_trazo: 0,
        arrastre: None,
        lateral: None,
        centrada: true,
        pastilla_hasta: ahora_ms() + MS_DE_LA_PASTILLA,
        clic_suelto: None,
        hwnd,
        marcos: crate::marcos_doc::Marcos::de(Some(ruta)),
        vistas: crate::marcos_doc::Vistas::de_documento(Some(ruta)),
        fotos: None,
        fotografiando: false,
        panel: false,
        poniendo_marca: false,
        en_negativo: false,
        oscuro: false,
        encima: DestinoRiel::Fuera,
        aviso: None,
        botones: Vec::new(),
        raton: (0.0, 0.0),
        error: None,
        exportando: false,
        hallar: HallarPdf::default(),
        renombre: crate::renombrar_doc::Pastilla::de(ubicacion.raiz(), ruta),
        voz: None,
        escuchar_al_llegar: false,
        elegir_voz: false,
        // Si se esta escuchando este PDF con su lector cerrado: se engancha
        // al llegar el texto (se pide abajo).
        engancharse: crate::leer_en_voz::suena(ruta),
        en_pin: true,
        barra_del_pin: true,
        al_mover: Default::default(),
        apartadas: false,
        pedir_pantalla_completa: false,
        office,
        auto: None,
        palabras: None,
        ubicacion: ubicacion.clone(),
        como_texto: None,
    };

    // El nombre de la pastilla: el del mensaje del chat si es de uno.
    e.nombre = pindesk_docs::sin_extension(&e.renombre.visto);
    // El indice de marcadores es cosa de un PDF. Se lee en otro hilo: la
    // primera hoja no lo espera (`adelanto`).
    let mut indice_en_camino = None;
    if e.office.is_none() {
        let (guardar, en_camino) = adelanto::pedir_el_indice(&mut e, ruta);
        if guardar {
            guardar_ajustes(&mut e, ruta);
        }
        indice_en_camino = en_camino;
    }
    // Se estaba escuchando con el lector cerrado: hace falta su texto para
    // engancharse (`voz::vuelta`).
    if e.engancharse {
        voz::pedir_el_texto(&mut e, ruta);
    }
    // Abierto por el asistente para ensenar un texto: la caja de buscar ya
    // escrita; al llegar el texto (`recoger_texto`) salta a la coincidencia
    // desde la pagina pedida y la marca, como con Ctrl+F.
    // Pruebas: imprimir los marcos solo, a los 2 s de abrir (con
    // `PINDESK_IMPRIMIR_A_PDF`, a un fichero), sin Ctrl+P de verdad.
    let mut imprimir_al_abrir =
        std::env::var_os("PINDESK_IMPRIMIR_MARCOS_AL_ABRIR").map(|_| ahora_ms() + 2000);
    if let Some(q) = tomar_busqueda_al_abrir(ruta) {
        e.hallar.caja.buscar_ya(&q);
        voz::pedir_el_texto(&mut e, ruta);
    }
    let mut hay_que_pintar = true;
    // Para `medir_apertura`: el primer fotograma se dice una vez.
    let mut primer_fotograma_dicho = false;
    let mut vivo = true;
    // «En línea / Sin conexión», si el PDF es de un chat de la nube.
    let en_linea = crate::en_linea::EnLinea::de(ruta);
    // Las pegatinas de comentario del documento (`crate::comentarios`).
    let mut comentarios = crate::comentarios::Pegador::del_documento(ruta);
    // La ruta cambia si se renombra un PDF suelto (D5).
    let mut ruta_viva = ruta.to_path_buf();
    let mut ruta_nueva: Option<PathBuf> = None;
    // Abierto: el asistente lo lleva a una pagina o un texto sin otra ventana.
    let _abierto = Abierto::nuevo(ruta, hwnd);
    // Y para Lectura Veloz, que mueve el 🟢 mientras se lee alli.
    let _para_lectura_veloz = crate::lectura_veloz::abierto(ruta);
    // El plazo de la pastilla que ya se quito de la vista.
    let mut pastilla_vencida = 0;
    // Al quedarse detras o minimizada devuelve la reserva de memoria de
    // video, como el editor (`pindesk_render::memoria::AlQuedarseDetras`).
    let mut al_quedarse_detras = pindesk_render::memoria::AlQuedarseDetras::nuevo();
    let d3d = recursos.d3d();
    // **«Va lento»** (Android v0.200): lo que cuesta cada fotograma; si va a
    // saltos unos segundos, el aviso con el camino a Ajustes → Rendimiento.
    let mut vigia = crate::va_lento::Vigia::nuevo(pindesk_ui::rendimiento::Visor::Documentos);
    while vivo {
        vigia.vuelta(textos.idioma());
        let ruta_de_la_vuelta = ruta_viva.clone();
        let ruta: &Path = &ruta_de_la_vuelta;
        pindesk_shell::overlay::bombear_pendientes();
        // Con poca memoria, las teselas a la mitad o fuera (y la foto de lo
        // anotado), ademas de las caches del motor.
        let recorte = al_quedarse_detras.vuelta(ventana.handle(), &motor, &d3d);
        if recorte != pindesk_nivel::presion::Recorte::Nada {
            e.teselas.recortar(recorte);
            e.tinta_imagen.recortar(recorte);
            if recorte == pindesk_nivel::presion::Recorte::Todo {
                soltar_foto_de_capas(&mut e);
            }
            hay_que_pintar = true;
        }
        // Lo que manda el hilo de las hojas.
        // El texto del PDF, cuando llega de su hilo (D9).
        if recoger_texto(&mut e, marco) {
            hay_que_pintar = true;
        }
        // Los marcadores del indice, la primera vez que se abre.
        if let Some(guardar) = indice_en_camino.as_ref().and_then(|c| c.llegado(&mut e)) {
            indice_en_camino = None;
            if guardar {
                guardar_ajustes(&mut e, ruta);
                hay_que_pintar = true;
            }
        }
        // La voz: lo siguiente que decir (y empezar si llego el texto).
        if voz::vuelta(&mut e, textos, ruta, marco) {
            hay_que_pintar = true;
        }
        // Lo que pide el asistente con el lector ya abierto (15-oct): ir a
        // una pagina o buscar un texto, como al abrirlo.
        if let Some(p) = tomar_pagina_al_abrir(ruta) {
            office::ir_a(&mut e, p as usize, marco);
            hay_que_pintar = true;
        }
        // Lo leido en Lectura Veloz (de fondo): el 🟢 y la vista, ahi.
        if let Some(p) = crate::lectura_veloz::tomar(ruta) {
            al_dia_de_lectura_veloz(&mut e, &p);
            hay_que_pintar = true;
        }
        if let Some(q) = tomar_busqueda_al_abrir(ruta) {
            e.hallar.caja.buscar_ya(&q);
            voz::pedir_el_texto(&mut e, ruta);
            // Con el texto ya leido, busca ahora; si no, al llegar.
            rebuscar(&mut e);
            hay_que_pintar = true;
        }
        // La pagina que sube sola y el PDF pasado a texto.
        if subir_sola(&mut e, marco) {
            hay_que_pintar = true;
        }
        if recoger_como_texto(&mut e, textos, ubicacion) {
            hay_que_pintar = true;
        }
        // «Tomar» en un Office: su PDF en vectores, hecho en otro hilo.
        if tomar::vuelta(&mut e, textos) {
            hay_que_pintar = true;
        }
        while let Ok(l) = rx_llega.try_recv() {
            hay_que_pintar = true;
            let son_las_hojas = matches!(l, Llega::Medidas(_));
            recibir(&mut e, l, &motor, textos);
            if son_las_hojas {
                al_saber_las_hojas(&e, ruta);
            }
        }
        // Las teselas que llegaron de sus hilos.
        if e.teselas.recoger(&motor) {
            hay_que_pintar = true;
        }
        // Con que nivel de optimizacion empieza este PDF (de su hilo).
        e.niveles.recoger();
        // Un Office: unas cuantas hojas mas maquetadas en cada vuelta.
        if office::vuelta(&mut e, ruta, marco) {
            hay_que_pintar = true;
        }
        for (h, evento) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if pin.es_de_la_barra(h) {
                let (accion, _) = pin.evento_barra(&evento, &mut ventana);
                match accion {
                    Some(crate::lector_pin::AccionPin::Propio(id)) => {
                        if let Some(a) = accion_del_pin(id) {
                            hacer(&mut e, a, textos, ruta, ubicacion, &tx_pedidos, marco);
                        }
                    }
                    Some(crate::lector_pin::AccionPin::Nombre) => hacer(
                        &mut e,
                        Accion::Renombrar,
                        textos,
                        ruta,
                        ubicacion,
                        &tx_pedidos,
                        marco,
                    ),
                    Some(crate::lector_pin::AccionPin::Guardar) => {
                        // Lo anotado, al disco antes de llevarlo al chat.
                        guardar_capas(&mut e, ruta);
                        guardar_ajustes(&mut e, ruta);
                        if crate::guardar_de_paso::preguntar_y_guardar(
                            ventana.handle(),
                            ubicacion.raiz(),
                            ruta,
                            crate::guardar_de_paso::Visor::Pdf,
                            &[],
                            textos,
                        ) {
                            pin.poner_guardar(false);
                        }
                    }
                    Some(crate::lector_pin::AccionPin::PantallaCompleta) => {
                        pin.alternar_pantalla_completa(&mut ventana)
                    }
                    Some(crate::lector_pin::AccionPin::Fijar) => pin.alternar_fijado(&ventana),
                    Some(crate::lector_pin::AccionPin::Cerrar) => vivo = false,
                    None => {}
                }
                hay_que_pintar = true;
                continue;
            }
            if h != ventana.handle() {
                continue;
            }
            // Estirar por los bordes es del pin.
            if pin.evento_ventana(&evento, &mut ventana).consumido {
                hay_que_pintar = true;
                continue;
            }
            hay_que_pintar = true;
            // El «Deshacer» de la ventanita de los marcos se va a su rato.
            e.marcos.caducar();
            let local = |p: pindesk_geom::Punto| ((p.x - area.x) as f32, (p.y - area.y) as f32);
            if let EventoOverlay::BotonPulsado(q) = &evento {
                // Posar el boton (o el lapiz) aplaza lo pendiente de guardar
                // (Android `6baced82`): no se escribe en mitad de otro gesto.
                let sucias = e.capas.values().any(|c| c.sucia);
                e.ultimo_trazo =
                    pindesk_ui::aviso_de_guardado::aplazar(sucias, e.ultimo_trazo, ahora_ms());
                let (x, y) = local(*q);
                if en_linea.pulsar(x, y) {
                    continue;
                }
            }
            // Las pegatinas de comentario, antes que la tinta y el lector:
            // su boton, su tira y cada pegatina son botones.
            if !e.fotografiando {
                let ubicar = comentar::UbicarPdf { e: &e, m: marco };
                let r = comentarios.evento(
                    &evento,
                    &crate::comentarios::Contexto {
                        area,
                        e: marco.e,
                        reserva_abajo: RESERVA_ABAJO * marco.e,
                        ubicar: &ubicar,
                        ocupado: e.arrastre.is_some(),
                        dueno: ventana.handle().0 as isize,
                        modo: crate::comentarios::ModoVisor::de(e.anotando),
                        atajo: None,
                    },
                );
                if let Some(c) = r.cursor {
                    ventana.poner_cursor(c);
                }
                if let Some(crate::comentarios::Pedido::IrA(a)) = &r.pedido {
                    comentar::ir_a(&mut e, marco, a);
                }
                if r.consumido {
                    continue;
                }
            }
            // **Anotando, la tinta primero**: las herramientas del lienzo
            // (`lector_tinta::Tinta`), cada evento a la capa de su hoja. El
            // clic mira antes el riel y los botones del lector; Escape solo es
            // de la tinta si tiene algo que soltar; y Ctrl+Z/Ctrl+Y van al
            // deshacer del lector, que sabe en que hoja fue lo ultimo.
            // «Tomar» puesto (la cuarta opcion del riel): su panel y el raton
            // sobre el documento; el riel y los botones del lector, antes.
            if e.tomar.activo {
                let h = tomar::evento(&mut e, &evento, ruta, marco, textos);
                if h.capturar {
                    ventana.capturar_raton();
                }
                if h.soltar {
                    ventana.soltar_raton();
                }
                if let Some(id) = &h.ver_en_mias {
                    ver_en_mias(&mut e, ruta, id);
                    hay_que_pintar = true;
                }
                if h.consumido {
                    continue;
                }
            }
            if e.anotando && !e.tomar.activo {
                let para_la_tinta = match evento {
                    EventoOverlay::RatonMovido(_)
                    | EventoOverlay::Muestra(_)
                    | EventoOverlay::BotonSoltado(_) => true,
                    EventoOverlay::Caracter(_) => !escribiendo(&e),
                    EventoOverlay::BotonPulsado(p) => {
                        e.raton = local(p);
                        !el_lector_primero(&e, marco)
                    }
                    EventoOverlay::Tecla {
                        vk: VK_S,
                        shift: true,
                        ctrl: true,
                        ..
                    } => false,
                    EventoOverlay::Tecla {
                        vk: VK_Z | VK_Y,
                        ctrl: true,
                        ..
                    } => e.tinta.gesto.esta_escribiendo(),
                    // Los corchetes con Ctrl son los margenes del PDF, salvo con
                    // algo elegido, que entonces lo suben o lo bajan.
                    EventoOverlay::Tecla {
                        vk: VK_CORCHETE_ABRE | VK_CORCHETE_CIERRA,
                        ctrl: true,
                        ..
                    } => !e.tinta.gesto.seleccion.esta_vacia(),
                    EventoOverlay::Tecla { vk, ctrl, .. } => {
                        !escribiendo(&e)
                            && !(ctrl && vk == VK_F)
                            && vk != VK_F3
                            && vk != VK_F2
                            && (vk != VK_ESCAPE || e.tinta.quiere_escape())
                    }
                    _ => false,
                };
                if para_la_tinta {
                    if let EventoOverlay::RatonMovido(p) | EventoOverlay::BotonPulsado(p) = evento {
                        e.raton = local(p);
                    }
                    let h = a_la_tinta(&mut e, &evento, ruta, marco);
                    if let Some(c) = h.cursor {
                        ventana.poner_cursor(crate::dibujo::teclas::forma_de(c));
                    }
                    if h.cambio {
                        e.ultimo_trazo = ahora_ms();
                        e.cambio_en = e.tinta.hoja;
                    }
                    if h.arrastra {
                        e.arrastre = Some(Arrastre::Trazo);
                        ventana.capturar_raton();
                    }
                    let acaba = match evento {
                        EventoOverlay::BotonSoltado(_) => {
                            if matches!(e.arrastre, Some(Arrastre::Trazo)) {
                                e.arrastre = None;
                                ventana.soltar_raton();
                            }
                            true
                        }
                        EventoOverlay::RatonMovido(_) | EventoOverlay::Muestra(_) => false,
                        _ => !e.tinta.trazando(),
                    };
                    // Un paso de deshacer por gesto: el lector deshace en la
                    // hoja de lo ultimo que se hizo.
                    if acaba && let Some(i) = e.cambio_en.take() {
                        e.hechos.push(i);
                        e.deshechos.clear();
                    }
                    if h.salir {
                        alternar_anotar(&mut e, ruta);
                    }
                    if let EventoOverlay::RatonMovido(_) = evento {
                        mover_raton(&mut e, marco);
                    }
                    if h.consumido || h.salir {
                        continue;
                    }
                }
            }
            match evento {
                EventoOverlay::Cerrar => vivo = false,
                // Los marcos numerados (`marcos_doc`), como en el plano: con el
                // modo puesto, arrastrar en el documento pone uno; los botones y
                // el riel siguen siendo suyos.
                EventoOverlay::BotonPulsado(p)
                    if e.marcos.activo
                        && (e.marcos.en_la_barra(local(p), marco.alto, marco.e)
                            || !sobre_la_interfaz(&e, marco, local(p))) =>
                {
                    e.raton = local(p);
                    // Una ficha de abajo: a ese marco; la ventanita de los
                    // marcos: suyo hasta soltar; si no, uno nuevo.
                    match e.marcos.pulsar_abajo(e.raton, marco.alto, marco.e) {
                        Some(crate::marcos_doc::Abajo::Ir(i)) => ir_al_marco(&mut e, marco, i),
                        Some(crate::marcos_doc::Abajo::Lista) => ventana.capturar_raton(),
                        None => {
                            e.marcos.pulsar(doc_del_raton(&e, marco), 0);
                            ventana.capturar_raton();
                        }
                    }
                    hay_que_pintar = true;
                }
                EventoOverlay::RatonMovido(p) if e.marcos.en_la_lista() => {
                    e.raton = local(p);
                    e.marcos.mover_en_la_lista(e.raton, marco.alto, marco.e);
                }
                EventoOverlay::BotonSoltado(p) if e.marcos.en_la_lista() => {
                    e.raton = local(p);
                    ventana.soltar_raton();
                    if let Some(i) = e.marcos.soltar_en_la_lista(e.raton, marco.alto, marco.e) {
                        ir_al_marco(&mut e, marco, i);
                    }
                }
                EventoOverlay::Rueda(delta)
                    if e.marcos.rueda_en_la_lista(
                        e.raton,
                        crate::lector::muescas(delta),
                        marco.alto,
                        marco.e,
                    ) => {}
                EventoOverlay::RatonMovido(p) if e.marcos.arrastrando() => {
                    e.raton = local(p);
                    e.marcos.mover(doc_del_raton(&e, marco));
                    hay_que_pintar = true;
                }
                EventoOverlay::BotonSoltado(p) if e.marcos.arrastrando() => {
                    e.raton = local(p);
                    e.marcos
                        .soltar(doc_del_raton(&e, marco), px(&e, marco) as f64);
                    ventana.soltar_raton();
                    hay_que_pintar = true;
                }
                // I: el modo; Supr: quitar el ultimo; Ctrl+P con marcos: todos.
                EventoOverlay::Tecla {
                    vk,
                    ctrl,
                    shift: false,
                    ..
                } if !escribiendo(&e)
                    && ((vk == crate::marcos_doc::VK_I && !ctrl && !e.anotando)
                        || (vk == crate::marcos_doc::VK_SUPR && !ctrl && e.marcos.activo)
                        || (vk == VK_P && ctrl && !e.marcos.lista.is_empty())) =>
                {
                    match e.marcos.tecla(vk, ctrl) {
                        Some(crate::marcos_doc::Pedido::Imprimir) => {
                            imprimir_marcos(&mut e, ruta);
                        }
                        Some(crate::marcos_doc::Pedido::Alternado) if e.marcos.activo => {
                            e.poniendo_marca = false;
                        }
                        _ => {}
                    }
                    hay_que_pintar = true;
                }
                EventoOverlay::RatonMovido(p) => {
                    e.raton = local(p);
                    mover_raton(&mut e, marco);
                    // Office: la mano en un hipervinculo, la barra en el texto.
                    if let Some(forma) = office::cursor(&mut e, marco) {
                        ventana.poner_cursor(forma);
                    }
                    // PDF: la mano en un enlace, la barra en el texto.
                    if let Some(forma) = elegir::cursor(&mut e, marco) {
                        ventana.poner_cursor(forma);
                    }
                    // Sobre un asa de lo elegido, la de mover a lo ancho.
                    if vivo::sobre_un_asa(&mut e, marco) {
                        ventana.poner_cursor(pindesk_shell::overlay::FormaCursorWin::RedimEO);
                        // Al salir del asa se vuelve a poner el de debajo.
                        e.elegir.cursor = None;
                        if let Some(o) = e.office.as_mut() {
                            o.cursor = None;
                        }
                    }
                }
                // Office: imprimir y presentar, que necesitan la ventana o
                // donde viven los datos.
                EventoOverlay::Tecla {
                    vk: VK_P,
                    ctrl: true,
                    shift: false,
                    ..
                } if e.office.is_some() => {
                    office::imprimir(&mut e, ventana.handle().0 as isize, ruta, textos)
                }
                EventoOverlay::Tecla { vk: VK_F5, .. }
                    if e.office.is_some() && !escribiendo(&e) =>
                {
                    hacer(
                        &mut e,
                        Accion::Presentar,
                        textos,
                        ruta,
                        ubicacion,
                        &tx_pedidos,
                        marco,
                    )
                }
                EventoOverlay::Tecla {
                    vk: VK_C,
                    ctrl: true,
                    ..
                } if e.office.is_some() && !escribiendo(&e) => {
                    office::copiar(&mut e, Some(textos));
                }
                EventoOverlay::Tecla {
                    vk: VK_C,
                    ctrl: true,
                    ..
                } if e.office.is_none() && !escribiendo(&e) && e.elegir.seleccion.is_some() => {
                    elegir::copiar(&mut e, textos);
                }
                EventoOverlay::BotonPulsado(p) => {
                    e.raton = local(p);
                    // Mayus+clic extiende lo elegido (`vivo`).
                    e.vivo.mayus = pindesk_shell::entrada::modificadores_pulsados().shift;
                    if pulsar(&mut e, textos, ruta, ubicacion, &tx_pedidos, marco) {
                        ventana.capturar_raton();
                    }
                }
                EventoOverlay::BotonSoltado(p) => {
                    e.raton = local(p);
                    soltar(&mut e, marco);
                    ventana.soltar_raton();
                }
                EventoOverlay::BotonCentralPulsado(p) => {
                    e.raton = local(p);
                    e.arrastre = Some(Arrastre::Mover {
                        desde: e.raton,
                        vista: (e.x, e.y),
                        movido: true,
                    });
                    e.lateral = Some((e.x, ahora_ms()));
                    ventana.capturar_raton();
                }
                EventoOverlay::BotonCentralSoltado(_) => {
                    e.arrastre = None;
                    ventana.soltar_raton();
                    fin_de_lateral(&mut e, marco);
                }
                EventoOverlay::BotonDerechoPulsado(p) => {
                    e.raton = local(p);
                    pulsar_derecho(&mut e, ruta, marco, textos);
                    hay_que_pintar = true;
                }
                EventoOverlay::Rueda(delta) => rueda(&mut e, delta, marco),
                EventoOverlay::RuedaHorizontal(delta) => {
                    lado(&mut e, lector::muescas(delta) * 60.0, marco)
                }
                // Ctrl+Mayus+S: compartir, el atajo del editor. Aqui y no en
                // `tecla`, que no tiene donde viven los datos.
                EventoOverlay::Tecla {
                    vk: VK_S,
                    shift: true,
                    ctrl: true,
                    ..
                } => hacer(
                    &mut e,
                    Accion::Compartir,
                    textos,
                    ruta,
                    ubicacion,
                    &tx_pedidos,
                    marco,
                ),
                // T: el texto de la hoja por el OCR, para elegirlo y
                // marcarlo, como en los pines (`marcar`).
                EventoOverlay::Tecla {
                    vk: VK_T,
                    ctrl: false,
                    ..
                } if !e.anotando
                    && !escribiendo(&e)
                    && marcar::reconocer(&mut e, &tx_pedidos, textos, marco) => {}
                // L: escuchar (play/pausa con la barra abierta).
                EventoOverlay::Tecla {
                    vk: VK_L,
                    ctrl: false,
                    ..
                } if !e.anotando && !escribiendo(&e) => {
                    // Escuchar cierra la pagina que sube sola.
                    e.auto = None;
                    voz::escuchar(&mut e, textos, ruta, marco)
                }
                EventoOverlay::Tecla {
                    vk, shift, ctrl, ..
                } => {
                    let (suya, nueva) =
                        tecla_de_las_cajas(&mut e, vk, shift, ctrl, textos, ruta, ubicacion);
                    if nueva.is_some() {
                        ruta_nueva = nueva;
                    }
                    if !suya && !tecla(&mut e, vk, shift, ctrl, ruta, marco) {
                        vivo = false;
                    }
                    // G: el menu «⋯» (la tecla solo lo pide; se abre aqui,
                    // donde estan los textos).
                    if std::mem::take(&mut e.panel) {
                        hacer(
                            &mut e,
                            Accion::Engranaje,
                            textos,
                            ruta,
                            ubicacion,
                            &tx_pedidos,
                            marco,
                        );
                    }
                }
                // Llevar a la guarda una llamada que cambia `e` la esconderia.
                #[allow(clippy::collapsible_match)]
                EventoOverlay::Caracter(c) => {
                    if !caracter_de_las_cajas(&mut e, c, ruta) {
                        caracter(&mut e, c, ruta);
                    }
                }
                _ => {}
            }
        }
        if let Some(nueva) = ruta_nueva.take() {
            e.nombre = pindesk_docs::sin_extension(&e.renombre.visto);
            ruta_viva = nueva;
        }
        if !vivo {
            break;
        }

        // Pantalla completa pedida desde dentro (la pastilla o Esc).
        if e.pedir_pantalla_completa {
            e.pedir_pantalla_completa = false;
            pin.alternar_pantalla_completa(&mut ventana);
        }
        // «Voz de Microsoft» en el engranaje: el menu de las voces.
        if std::mem::take(&mut e.elegir_voz) {
            if let Some(aviso) =
                crate::leer_en_voz::elegir_voz(ventana.handle(), textos, e.ubicacion.raiz())
            {
                e.aviso = Some((aviso, ahora_ms() + 4000));
            }
            hay_que_pintar = true;
        }
        // Imprimir pedido desde el panel (necesita la ventana).
        if e.office
            .as_mut()
            .is_some_and(|o| std::mem::take(&mut o.pedir_imprimir))
        {
            office::imprimir(&mut e, ventana.handle().0 as isize, ruta, textos);
            hay_que_pintar = true;
        }
        // Movida o estirada desde fuera (AltSnap, Win+flecha): el pin la sigue.
        pin.seguir_ventana(&mut ventana);
        // **La ventana cambio** (estirada, llevada, a pantalla completa): la
        // superficie y el marco, a su medida nueva; las hojas se repintan al
        // ancho nuevo.
        if pin.area != area {
            if (pin.area.ancho, pin.area.alto) != (area.ancho, area.alto) {
                let _ = superficie.redimensionar(pin.area.ancho, pin.area.alto);
            }
            area = pin.area;
            marco = Marco {
                ancho: area.ancho as f32,
                alto: area.alto as f32,
                area,
                ..marco
            };
            hay_que_pintar = true;
        }
        // **Otro monitor, otra escala** (8-dic-2026): la barra, el riel, las
        // letras y la tinta a la del monitor donde esta ahora; la foto de lo
        // anotado se hizo a la vieja.
        if (pin.escala() - marco.e).abs() > f32::EPSILON {
            marco.e = pin.escala();
            marco.escala_por_cien = (marco.e * 100.0).round() as u32;
            soltar_foto_de_capas(&mut e);
            hay_que_pintar = true;
        }
        // **Las barras, mas compactas en una pantalla baja** (8-dic-2026):
        // el riel a la escala de las barras del pin.
        if pin.por_cien_de_barras() != marco.riel_por_cien {
            marco.riel_por_cien = pin.por_cien_de_barras();
            hay_que_pintar = true;
        }
        e.en_pin = !pin.pantalla_completa;
        // Mirando, mover la vista aparta las barras (`barras_al_mover`).
        let entrada = pindesk_ui::barras_al_mover::Entrada {
            vista: vista_de(&e),
            mirando: !e.anotando
                && !e.tomar.activo
                && !e.marcos.activo
                && !e.poniendo_marca
                && e.renombre.editando.is_none(),
            pulsado: e.arrastre.is_some(),
            retener: e.panel
                || e.hallar.caja.abierto
                || comentarios.retiene()
                || riel_de(&e, marco).contiene(lector::punto(e.raton.0, e.raton.1)),
        };
        let apartadas = lector::apartar_al_mover(&mut e.al_mover, &mut pin, entrada);
        comentarios.apartar(apartadas);
        if apartadas != e.apartadas {
            e.apartadas = apartadas;
            hay_que_pintar = true;
        }
        // El riel se va y vuelve con la barra del pin.
        if pin.barra_a_la_vista() != e.barra_del_pin {
            e.barra_del_pin = pin.barra_a_la_vista();
            hay_que_pintar = true;
        }
        // Luna/sol (de este pin o de otro): a repintar con el modo nuevo.
        if pin.actualizar(
            &motor,
            &crate::lector_pin::nombre_limpio(&nombre_del_pin(&e)),
            &botones_del_pin(&e),
        ) {
            hay_que_pintar = true;
        }
        e.oscuro = pin.oscuro();

        let ahora = ahora_ms();
        // La pastilla se va sola: al vencer, un repintado (una vez).
        if e.pastilla_hasta <= ahora && e.pastilla_hasta != pastilla_vencida {
            pastilla_vencida = e.pastilla_hasta;
            hay_que_pintar = true;
        }
        if e.aviso.as_ref().is_some_and(|(_, hasta)| *hasta < ahora) {
            e.aviso = None;
            hay_que_pintar = true;
        }
        // Eligiendo texto con el raton en el borde: la hoja corre sola.
        if matches!(e.arrastre, Some(Arrastre::Elegir)) && vivo::auto_desplazar(&mut e, marco) {
            hay_que_pintar = true;
        }
        if e.arrastre.is_none() && e.lateral.is_some_and(|(_, cuando)| ahora > cuando + 250) {
            fin_de_lateral(&mut e, marco);
            hay_que_pintar = true;
        }
        // Se dejo de pasar hojas deprisa: toca pedir las que se ven.
        if e.pasando_hasta > 0 && ahora >= e.pasando_hasta {
            e.pasando_hasta = 0;
            hay_que_pintar = true;
        }
        // El aumento acaba de quedarse quieto: toca pedir las hojas nitidas.
        if e.zoom_cambiado > 0 && ahora > e.zoom_cambiado + MS_ZOOM_FIRME {
            e.zoom_cambiado = 0;
            hay_que_pintar = true;
        }
        // El gesto de pararse: el trazo quieto se convierte en figura.
        let s = px(&e, marco);
        if e.anotando
            && let Some(i) = e.tinta.hoja
            && let Some(capa) = e.capas.get_mut(&i)
            && e.tinta.forma_rapida(capa, s)
        {
            e.ultimo_trazo = ahora;
            hay_que_pintar = true;
        }
        // Lo que el asistente o la sincronizacion escribio en una capa
        // abierta, a la vista (sin pisar lo que se este anotando).
        if al_dia::mirar(&mut e, ruta) {
            hay_que_pintar = true;
        }
        // El asistente puso sus notas fuera de la hoja: el espacio para
        // anotar de ese lado, abierto.
        if let Some(lado) = tomar_espacio_pedido(ruta)
            && e.ajustes.espacios & lado == 0
        {
            alternar_espacio(&mut e, lado, ruta);
            hay_que_pintar = true;
        }
        if comentarios.al_dia() {
            hay_que_pintar = true;
        }
        // **Guardar con espera** (Android `246201d8`): 1,2 s despues del
        // ultimo cambio, una vez, y no en cada gesto.
        let sucias = e.capas.values().any(|c| c.sucia);
        if pindesk_ui::aviso_de_guardado::toca_guardar(
            sucias,
            e.tinta.trazando(),
            ahora,
            e.ultimo_trazo,
        ) {
            guardar_capas(&mut e, ruta);
        }

        if imprimir_al_abrir.is_some_and(|t| ahora_ms() > t) {
            imprimir_al_abrir = None;
            imprimir_marcos(&mut e, ruta);
        }
        if paso_de_las_fotos(&mut e, marco) {
            hay_que_pintar = true;
        }
        // El documento acaba de quedarse quieto, o toca pedir lo nitido tras
        // la espera del nivel (`niveles`).
        if e.niveles
            .ritmo
            .vence(ahora_ms() as i64, e.arrastre.is_some())
        {
            hay_que_pintar = true;
        }
        if hay_que_pintar {
            hay_que_pintar = false;
            acotar(&mut e, marco);
            if e.office.is_none() {
                // El ritmo: si este fotograma mueve la vista (antes de
                // planear, que lee si se mueve y el nivel).
                let vista = vista_de(&e);
                e.niveles.fotograma(ahora_ms(), vista, e.arrastre.is_some());
                pedir_hojas(&mut e, &tx_pedidos, marco);
            }
            cargar_capas_visibles(&mut e, ruta, marco);
            al_dia::apuntar(&mut e, ruta);
            al_dia::apuntar_turnos(&mut e);
            let t = std::time::Instant::now();
            // Un Office: las hojas que se ven, a su mapa de bits (fuera del
            // fotograma, que se pintan con el mismo contexto). Las que no
            // cupieron en este, en el siguiente.
            if office::preparar_mapas(&mut e, &motor, marco) {
                hay_que_pintar = true;
            }
            // Cambiando el aumento, lo anotado en su foto (fuera del
            // fotograma: se pinta con el mismo contexto).
            preparar_foto_de_capas(&mut e, &motor, marco);
            // Lo anotado de cada hoja, en su imagen para moverse.
            tinta_en_imagen::preparar(&mut e, &motor, marco);
            // Donde caen las hojas, para el agente (`encajes`).
            apuntar_encajes(&e, ruta, marco);
            if let Ok(destino) = superficie.empezar(&motor) {
                let dibujado = motor.dibujar(&destino, |p: &Pintor| {
                    pintar(&mut e, p, marco, textos);
                    if !e.fotografiando {
                        let ubicar = comentar::UbicarPdf { e: &e, m: marco };
                        comentarios.pintar_pegatinas(p, &ubicar, marco.e);
                        comentarios.pintar_interfaz(
                            p,
                            &crate::comentarios::Contexto {
                                area,
                                e: marco.e,
                                reserva_abajo: RESERVA_ABAJO * marco.e,
                                ubicar: &ubicar,
                                ocupado: false,
                                dueno: 0,
                                modo: crate::comentarios::ModoVisor::de(e.anotando),
                                atajo: None,
                            },
                            64.0 * marco.e,
                        );
                    }
                    en_linea.pintar(p, 14.0 * marco.e, 14.0 * marco.e, marco.e, textos);
                });
                let _ = superficie.presentar();
                e.niveles.ritmo.pintado(ahora_ms() as i64);
                if !primer_fotograma_dicho {
                    primer_fotograma_dicho = true;
                    crate::medir_apertura::primer_fotograma("lector-pdf", ruta);
                }
                // Lo que se movio al pintar (los topes, el sitio de al
                // abrir) no es la mano: no aparta las barras.
                e.al_mover.asentar(vista_de(&e));
                vigia.fotograma(t);
                // Office pinta en vectores las hojas que cambian (y sus
                // mapas): si un fotograma tarda o falla, que quede escrito.
                if e.office.is_some() {
                    if let Err(err) = &dibujado {
                        tracing::warn!(
                            ?err,
                            zoom = e.zoom,
                            "office: el fotograma no se pudo pintar"
                        );
                    } else if t.elapsed().as_millis() > 50 {
                        tracing::info!(
                            ms = t.elapsed().as_millis() as u64,
                            zoom = e.zoom,
                            "office: fotograma lento"
                        );
                    }
                }
            }
        }
        // **Dormir hasta lo siguiente que toca** (y no a 20 Hz para
        // siempre): lo que llega de otros hilos (las hojas del PDF, su
        // texto, la sincronizacion, el asistente, Lectura Veloz, luna/sol)
        // despierta al bucle con un mensaje; aqui solo cuentan los plazos.
        let tope = if hay_que_pintar {
            // Quedo algo por pintar (las hojas de Office sin mapa): al
            // siguiente refresco.
            Some(16)
        } else {
            espera_del_bucle(&e, &pin, imprimir_al_abrir, ahora_ms())
        };
        // Arrastrando lo anotado (mover, estirar, girar, la punta de una
        // flecha, la marquesina) solo cuenta el ultimo punto: Windows deja de
        // traer los fusionados (`pausar_historial_raton`), como en el lienzo,
        // y cada aviso del raton es UNA pasada del gesto y no hasta 64.
        ventana.pausar_historial_raton(e.anotando && e.tinta.gesto.funde_avisos());
        pindesk_shell::overlay::esperar_eventos(tope);
    }

    let ruta: &Path = &ruta_viva;
    encajes::olvidar(e.hwnd);
    // Lo que fue bien con este PDF, aprendido (y al registro).
    e.niveles.al_cerrar();
    guardar_capas(&mut e, ruta);
    if !e.hojas.arriba.is_empty() {
        e.ajustes.pagina = e.hojas.sitio(e.y);
    }
    e.ajustes.zoom = e.zoom;
    guardar_ajustes(&mut e, ruta);
    en_linea.al_cerrar(textos);
    // La voz sigue con el lector cerrado (es de la app): solo se suelta, ya
    // guardado lo de aqui, y desde ahora el verde lo apunta ella.
    e.voz = None;
    // Soltar el canal despierta al hilo, que ve que no hay nadie y acaba.
    drop(tx_pedidos);
    if e.exportando
        && let Some(hilo) = hilo
    {
        // Un PDF anotado a medio escribir no se deja tirado: se espera.
        let _ = hilo.join();
    }
    Ok(())
}

/// Cuanto vigilar sin mensajes lo que va por el tiempo y no avisa (la voz
/// de la app, la barra del pin que sigue al raton, las fotos de los marcos).
const MS_VIGILANDO: u32 = 50;

/// **Cuanto puede dormir el bucle** sin que llegue nada: `None` es sin plazo
/// (hasta el siguiente mensaje). Va al refresco con una animacion (el iman,
/// la pagina que sube sola), enseguida mientras se maquetan hojas de
/// Office, vigilando lo que no avisa y, si no, hasta el primer plazo que
/// venza (la pastilla, el aviso, el zoom que se queda quieto, guardar...).
fn espera_del_bucle(
    e: &Estado,
    pin: &crate::lector_pin::PinLector,
    imprimir_al_abrir: Option<u64>,
    ahora: u64,
) -> Option<u32> {
    if e.office.as_ref().is_some_and(|o| o.maquetando()) {
        return Some(1);
    }
    let tope = if subiendo(e) || e.vivo.desplazando {
        Some(16)
    } else if e.voz.is_some()
        || e.engancharse
        || e.fotos.is_some()
        || e.tomar.trabajando()
        || pin.quiere_reloj()
    {
        Some(MS_VIGILANDO)
    } else {
        None
    };
    let sucias = e.capas.values().any(|c| c.sucia);
    let plazos = [
        (e.pastilla_hasta > ahora).then_some(e.pastilla_hasta),
        e.aviso.as_ref().map(|(_, hasta)| hasta + 1),
        e.lateral
            .filter(|_| e.arrastre.is_none())
            .map(|(_, cuando)| cuando + 251),
        (e.pasando_hasta > 0).then_some(e.pasando_hasta),
        (e.zoom_cambiado > 0).then_some(e.zoom_cambiado + MS_ZOOM_FIRME + 1),
        e.niveles
            .ritmo
            .plazo(e.arrastre.is_some())
            .map(|t| t.max(0) as u64),
        pindesk_ui::aviso_de_guardado::plazo_de_guardar(sucias, e.tinta.trazando(), e.ultimo_trazo),
        e.tomar.plazo(),
        imprimir_al_abrir.map(|t| t + 1),
        // Las barras que se funden o vuelven tras mover la vista.
        e.al_mover.proxima_ms(ahora).map(|t| ahora + t),
    ];
    use pindesk_ui::plazos::{el_menor, hasta_el_primer_plazo};
    let tope = el_menor(tope, hasta_el_primer_plazo(ahora, plazos));
    el_menor(tope, e.tinta.mano.tope_forma_ms())
}

fn recibir(e: &mut Estado, l: Llega, motor: &pindesk_render::MotorRender, textos: &Catalogo) {
    match l {
        Llega::Medidas(medidas) => {
            // Las segundas (Windows conto otras hojas que el vistazo,
            // `adelanto`): se sigue por donde se iba.
            let sitio = if e.medidas.is_empty() {
                e.ajustes.pagina
            } else {
                e.hojas.sitio(e.y)
            };
            e.medidas = medidas;
            e.hojas = vista::Hojas::colocar(&e.medidas);
            // Se vuelve a la hoja y al punto de ella donde se dejo, con la
            // marca de sitio arriba, un poco por debajo del borde.
            e.y = e.hojas.y_de(sitio);
        }
        Llega::Hecho {
            serie,
            trabajo,
            img,
            propia,
        } => {
            e.visto = e.visto.max(serie);
            let Some(img) = img else {
                e.fallidos.insert(trabajo);
                return;
            };
            let i = trabajo.hoja();
            if let cola::Trabajo::Hoja { .. } = trabajo {
                e.teselas.apuntar_propia(i, propia);
            }
            if let cola::Trabajo::Trozo { .. } = trabajo {
                // El trozo va encima de su hoja, en su caja de unidades.
                let proporcion = e
                    .hojas
                    .altos
                    .get(i)
                    .map_or(1.414, |a| a / vista::ANCHO_HOJA);
                let Some((f, _, _)) = cola::trozo_en_fracciones(trabajo, proporcion) else {
                    return;
                };
                let alto = alto_de(&e.hojas, i);
                let caja = RectF {
                    x: f[0] * vista::ANCHO_HOJA,
                    y: f[1] * alto,
                    ancho: f[2] * vista::ANCHO_HOJA,
                    alto: f[3] * alto,
                };
                match motor.bitmap_desde_pixeles(img.ancho, img.alto, &img.pixeles) {
                    Ok(b) => {
                        e.trozos.insert(i, (trabajo, caja, b));
                    }
                    Err(err) => tracing::warn!(?err, hoja = i, "no se pudo subir el trozo"),
                }
                return;
            }
            // Una hoja girada llega con otra proporcion que la de su papel
            // (ver `pindesk_pdf::Documento::medidas`): se corrige su sitio sin
            // perder por donde se iba.
            if let Some(medida) = e.medidas.get_mut(i) {
                let antes = if medida.0 > 0.0 {
                    medida.1 / medida.0
                } else {
                    0.0
                };
                let ahora = img.alto as f32 / img.ancho.max(1) as f32;
                if (antes - ahora).abs() > 0.02 {
                    let sitio = e.hojas.sitio(e.y);
                    *medida = (img.ancho as f32, img.alto as f32);
                    e.hojas = vista::Hojas::colocar(&e.medidas);
                    e.y = e.hojas.y_de(sitio);
                }
            }
            match motor.bitmap_desde_pixeles(img.ancho, img.alto, &img.pixeles) {
                Ok(b) => {
                    e.pintadas.insert(i, (img.ancho, b));
                }
                Err(err) => tracing::warn!(?err, hoja = i, "no se pudo subir la hoja"),
            }
        }
        Llega::Texto {
            serie,
            hoja,
            hoja_pdf,
        } => {
            e.visto = e.visto.max(serie);
            // Sin texto (cifrado, roto) queda vacia: tampoco se vuelve a pedir.
            let h = hoja_pdf.unwrap_or_default();
            marcar::al_llegar_el_texto(e, hoja, &h, textos);
            e.elegir.hojas.insert(hoja, std::sync::Arc::new(h));
            if e.elegir.falta == Some(hoja) {
                e.elegir.falta = None;
            }
        }
        Llega::NoSeAbre(texto) => e.error = Some(texto),
        Llega::NoSeAbrePdf(ruta) => {
            e.error = Some(crate::con_clave::por_que_no_se_abre(&ruta, textos))
        }
        Llega::Progreso(n, total) => {
            let mut args = fluent_bundle::FluentArgs::new();
            args.set("hechas", n);
            args.set("total", total);
            e.aviso = Some((
                textos.t_args("lector-exportando", &args),
                ahora_ms() + 60_000,
            ));
        }
        Llega::Exportado(hecho) => {
            e.exportando = false;
            let texto = match hecho {
                Ok(destino) => {
                    let mut args = fluent_bundle::FluentArgs::new();
                    args.set("nombre", pindesk_docs::nombre(&destino));
                    // A la Salida y no a la carpeta: desde ahi se arrastra,
                    // se manda o se abre la carpeta si se quiere.
                    let texto = textos.t_args("visor-guardado", &args);
                    crate::salida::mostrar(vec![destino], textos.t("salida-titulo-exportado"));
                    texto
                }
                Err(err) => {
                    tracing::warn!(%err, "no se pudo escribir el PDF anotado");
                    textos.t("visor-no-guardado")
                }
            };
            e.aviso = Some((texto, ahora_ms() + 4000));
        }
    }
}

// ---------------------------------------------------------------------------
// La vista

/// Lo que mide una hoja en pantalla a aumento 1: una hoja comoda de leer,
/// no de borde a borde de un monitor apaisado (saldria una A4 de dos metros).
fn ancho_base(m: Marco) -> f32 {
    (m.ancho - 120.0 * m.e).min(1000.0 * m.e).max(300.0 * m.e)
}

/// Pixeles de pantalla por unidad.
fn px(e: &Estado, m: Marco) -> f32 {
    ancho_base(m) / vista::ANCHO_HOJA * e.zoom
}

fn limites(e: &Estado) -> (f32, f32) {
    let (izq, der) = vista::espacios_del_pdf(e.ajustes.espacios);
    (-izq, vista::ANCHO_HOJA + der)
}

fn zoom_minimo(e: &Estado, m: Marco) -> f32 {
    let (izq, der) = limites(e);
    let cabe = vista::zoom_minimo(der - izq, m.ancho, ancho_base(m) / vista::ANCHO_HOJA);
    cabe.min(ZOOM_MINIMO_PDF)
}

/// **Lo que mas se acerca este PDF**: el veinticuatro del movil
/// (`vista::ZOOM_MAXIMO_PDF`, 2-dic-2026), y en las hojas mas grandes que un
/// A1, seis por cada ancho de A4. Todas las hojas miden lo mismo en el
/// lector (`ANCHO_HOJA`), asi que con un tope fijo un plano A0 o un rollo
/// llegarian a menos detalle que un A1 (4-nov-2026, el usuario: «el zoom no
/// es suficiente»). Muy de cerca se dibuja solo el trozo que se ve
/// (`cola::trozo_para`, hasta `ANCHO_VIRTUAL_MAXIMO`): nitido sin gastar.
fn zoom_maximo(e: &Estado) -> f32 {
    zoom_maximo_para(&e.medidas)
}

fn zoom_maximo_para(medidas: &[(f32, f32)]) -> f32 {
    /// El ancho de un A4 en puntos, y lo que se acerca por cada uno.
    const ANCHO_A4: f32 = 595.0;
    const POR_A4: f32 = 6.0;
    let mas_ancha = medidas.iter().map(|&(w, _)| w).fold(0.0f32, f32::max);
    vista::ZOOM_MAXIMO_PDF.max(POR_A4 * (mas_ancha / ANCHO_A4).clamp(1.0, 8.0))
}

fn acotar(e: &mut Estado, m: Marco) {
    e.zoom = e.zoom.clamp(zoom_minimo(e, m), zoom_maximo(e));
    let s = px(e, m);
    let (izq, der) = limites(e);
    // Sin iman (17-nov-2026, «que sea libre»): la hoja se queda donde la deja
    // el usuario, solo sin perderla de vista; centrada solo al abrir y con
    // Ctrl+0 hasta que se mueva de lado. Fotografiando los marcos manda la
    // vista de cada foto (al acabar vuelve la de antes, centrada o no).
    let x = if e.centrada && !e.fotografiando {
        f32::NAN
    } else {
        e.x
    };
    let (x, y) = vista::libre(
        x,
        e.y + AIRE,
        izq,
        der,
        e.hojas.total + 2.0 * AIRE,
        m.ancho / s,
        m.alto / s,
    );
    e.x = x;
    e.y = y - AIRE;
}

/// El ancho que pide el aumento de ahora para una hoja, por escalones: el
/// de los trozos nitidos. Pasa del tope de `Windows.Data.Pdf`
/// (`pindesk_pdf::ANCHO_MAXIMO`) porque nunca se dibuja la hoja entera a
/// este ancho, solo el trozo que se ve (`cola::trozo_para`), que mide lo que
/// la ventana: a veinticuatro aumentos (Android 0.267) un plano en una
/// pantalla grande pasa de 16 384 y, con ese tope, se veia estirado.
fn ancho_deseado(e: &Estado, m: Marco) -> u32 {
    escalon_del_ancho(vista::ANCHO_HOJA * px(e, m))
}

/// Lo mas ancha que se imagina una hoja para sacar de ella un trozo nitido:
/// sus casillas (`cola::LADO_TROZO`) siguen cabiendo en un `u16` de sobra.
const ANCHO_VIRTUAL_MAXIMO: u32 = 1 << 17;

fn escalon_del_ancho(pixeles: f32) -> u32 {
    let deseado = pixeles.ceil().clamp(1.0, ANCHO_VIRTUAL_MAXIMO as f32) as u32;
    (deseado.div_ceil(ESCALON) * ESCALON).clamp(ESCALON, ANCHO_VIRTUAL_MAXIMO)
}

/// Alto entre ancho de la hoja `i`.
fn proporcion_de(e: &Estado, i: usize) -> f32 {
    e.hojas
        .altos
        .get(i)
        .map_or(1.414, |a| a / vista::ANCHO_HOJA)
        .max(0.05)
}

/// El ancho al que se rasteriza **la hoja entera** `i`: el que pide el
/// aumento hasta `ANCHO_BASE` y el tope de pixeles (una hoja muy larga).
/// Mas cerca, lo que se ve llega como un trozo (ver `lista_de_trabajos`).
fn ancho_para(e: &Estado, i: usize, m: Marco) -> u32 {
    let cabe = (PIXELES_POR_HOJA / proporcion_de(e, i)).sqrt() as u32;
    ancho_deseado(e, m).min(ANCHO_BASE).min(cabe).max(ESCALON)
}

/// Los bytes de una hoja rasterizada a `ancho`.
fn bytes_de(ancho: u32, proporcion: f32) -> usize {
    ancho as usize * cola::alto_en_pixeles(ancho, proporcion) as usize * 4
}

/// Lo que se ve de la hoja `i`, en fracciones de ella (x0, y0, x1, y1).
fn vista_de_la_hoja(e: &Estado, i: usize, m: Marco) -> [f32; 4] {
    let s = px(e, m);
    let arriba = e.hojas.arriba.get(i).copied().unwrap_or(0.0);
    let alto = alto_de(&e.hojas, i).max(1.0);
    [
        e.x / vista::ANCHO_HOJA,
        (e.y - arriba) / alto,
        (e.x + m.ancho / s) / vista::ANCHO_HOJA,
        (e.y + m.alto / s - arriba) / alto,
    ]
}

/// Las hojas que se ven.
fn visibles(e: &Estado, m: Marco) -> std::ops::Range<usize> {
    let s = px(e, m);
    e.hojas.visibles(e.y, e.y + m.alto / s)
}

/// A cuantas hojas de lo que se ve esta la `i` (0: se ve).
fn distancia(vis: &std::ops::Range<usize>, i: usize) -> usize {
    if i < vis.start {
        vis.start - i
    } else if i >= vis.end {
        i + 1 - vis.end
    } else {
        0
    }
}

/// **Lo que hace falta pedir al hilo**, con su prioridad (`cola`):
///
/// - lo que se ve, la hoja mas cercana al centro de la ventana delante: la
///   hoja entera (hasta `ANCHO_BASE`) si falta o se ve a otro aumento, y
///   muy de cerca, el trozo nitido de lo que se ve si el que hay no lo cubre;
/// - las dos vecinas, si caben en `PRESUPUESTO_MAPAS`;
/// - el texto de la hoja bajo el raton, si se pidio (`elegir`).
///
/// Mientras la rueda cambia el aumento no se pide lo que ya hay pintado (se
/// estira, que es gratis), y **pasando hojas deprisa** no se pide nada: lo
/// que pasa llegaria cuando ya no se ve.
fn lista_de_trabajos(e: &Estado, m: Marco, pasando: bool) -> Vec<(cola::Prioridad, cola::Trabajo)> {
    use cola::{Prioridad, Trabajo};
    let mut lista = Vec::new();
    let n = e.hojas.cuantas();
    if n == 0 {
        return lista;
    }
    let firme = e.zoom_cambiado == 0;
    // **El modo imagen** (el ultimo nivel, `niveles`): las hojas del motor
    // propio tambien van con el trozo de lo que se ve, pedido solo quieto y
    // tras la espera del nivel; ni teselas ni trozo de alrededor.
    let imagen = modo_imagen(e);
    let imagen_ya =
        imagen && !e.niveles.ritmo.en_marcha() && e.niveles.ritmo.toca_planear(ahora_ms() as i64);
    let s = px(e, m);
    let centro = e.y + m.alto / s / 2.0;
    let vis = visibles(e, m);
    let mut orden: Vec<usize> = vis.clone().collect();
    orden.sort_by(|a, b| {
        let d = |i: usize| (e.hojas.arriba[i] + e.hojas.altos[i] / 2.0 - centro).abs();
        d(*a).total_cmp(&d(*b))
    });
    let deseado = ancho_deseado(e, m);
    let mut usado = 0usize;
    let pedir = |lista: &mut Vec<_>, p, t: Trabajo| {
        if !e.fallidos.contains(&t) {
            lista.push((p, t));
        }
    };
    for i in orden {
        let p = proporcion_de(e, i);
        let base = ancho_para(e, i, m);
        let tiene = e.pintadas.get(&i).map(|(a, _)| *a);
        usado += bytes_de(base.max(tiene.unwrap_or(0)), p);
        let falta = match tiene {
            None => !pasando,
            Some(a) => a != base && firme && !pasando,
        };
        if falta {
            pedir(
                &mut lista,
                Prioridad::Visible,
                Trabajo::Hoja {
                    hoja: i,
                    ancho: base,
                },
            );
        }
        // Las hojas del motor propio van con teselas (`plan_de_teselas`);
        // las de Windows, con el trozo de lo que se ve y el de alrededor.
        let propia_en_imagen = imagen && e.teselas.van(i);
        if firme
            && !pasando
            && deseado > base
            && (e.teselas.sin_teselas(i) || (propia_en_imagen && imagen_ya))
        {
            let vista_hoja = vista_de_la_hoja(e, i, m);
            // Primero lo que se ve; luego, al mismo aumento, una zona mayor
            // alrededor (`cola::trozo_alrededor`, Android c4f3b49c): al
            // moverse, lo de al lado ya esta nitido y no hay que esperar a
            // soltar. Lo ya trazado basta mientras cubra lo que se ve con
            // algo de margen (`cola::basta`).
            let hay = e.trozos.get(&i).map(|(t0, _, _)| *t0);
            let basta = hay.is_some_and(|t0| cola::basta(t0, deseado, p, vista_hoja));
            if let Some(t) = cola::trozo_para(i, deseado, p, vista_hoja) {
                let ya = hay.is_some_and(|t0| {
                    matches!(t0, Trabajo::Trozo { ancho, .. } if ancho == deseado)
                        && cola::cubre(t0, p, vista_hoja)
                });
                if !ya {
                    pedir(&mut lista, Prioridad::Visible, t);
                }
                if let Some((_, w, h)) = cola::trozo_en_fracciones(t, p) {
                    usado += w as usize * h as usize * 4;
                }
            }
            if !basta
                && !propia_en_imagen
                && let Some(t) = cola::trozo_alrededor(i, deseado, p, vista_hoja)
                && let Some((_, w, h)) = cola::trozo_en_fracciones(t, p)
            {
                let bytes = w as usize * h as usize * 4;
                // Tras lo que se ve de todas las hojas: va como vecina.
                if usado + bytes <= presupuesto_mapas() {
                    pedir(&mut lista, Prioridad::Vecina, t);
                    usado += bytes;
                }
            }
        }
    }
    if !pasando {
        let antes = vis.start.checked_sub(1);
        let despues = (vis.end < n).then_some(vis.end);
        for i in [despues, antes].into_iter().flatten() {
            let p = proporcion_de(e, i);
            let base = ancho_para(e, i, m);
            let bytes = bytes_de(base, p);
            if usado + bytes > presupuesto_mapas() {
                continue;
            }
            usado += bytes;
            let falta = match e.pintadas.get(&i) {
                None => true,
                Some((a, _)) => *a != base && firme,
            };
            if falta {
                pedir(
                    &mut lista,
                    Prioridad::Vecina,
                    Trabajo::Hoja {
                        hoja: i,
                        ancho: base,
                    },
                );
            }
        }
    }
    if e.office.is_none()
        && let Some(i) = e.elegir.falta
        && i < n
        && !e.elegir.hojas.contains_key(&i)
    {
        pedir(&mut lista, Prioridad::Texto, Trabajo::Texto { hoja: i });
    }
    lista
}

/// Pide al hilo lo que falta (ver [`lista_de_trabajos`]) y suelta lo que ya
/// no cabe: de lo pintado, lo que se ve siempre se queda; lo demas, de lo
/// mas cercano a lo mas lejano mientras quepa en `PRESUPUESTO_MAPAS`.
fn pedir_hojas(e: &mut Estado, tx: &mpsc::Sender<Pedido>, m: Marco) {
    if e.hojas.cuantas() == 0 {
        return;
    }
    let ahora = ahora_ms();
    let vis = visibles(e, m);
    if vis.start != e.paso.0 {
        if ahora.saturating_sub(e.paso.1) < MS_PASANDO {
            e.pasando_hasta = ahora + MS_PASANDO;
        }
        e.paso = (vis.start, ahora);
    }
    let pasando = ahora < e.pasando_hasta;
    let lista = lista_de_trabajos(e, m, pasando);
    if lista != e.ultima_lista {
        let _ = tx.send(Pedido::Quiero {
            lista: lista.clone(),
            visto: e.visto,
        });
        e.ultima_lista = lista;
    }
    // Las teselas: con el aumento quieto y sin pasar hojas deprisa (lo que
    // pasa llegaria cuando ya no se ve); cambiando el aumento no se planea
    // nada y se estira lo que hay.
    // Con el nivel de optimizacion (`niveles`): moviendose, cada cuanto lo
    // diga; quieto, tras su espera.
    let ahora = ahora as i64;
    if e.office.is_none() && e.zoom_cambiado == 0 && !pasando && e.niveles.ritmo.toca_planear(ahora)
    {
        let plan = plan_de_teselas(e, m);
        let cuantas = plan.len();
        e.teselas.pedir(plan);
        e.niveles.ritmo.apuntar_plan(ahora, cuantas);
    }
    // Los trozos, solo de lo que se ve, si sigue haciendo falta acercarse y
    // si la hoja no lleva teselas (o va en el modo imagen).
    let de_cerca = ancho_deseado(e, m) > ANCHO_BASE || e.zoom_cambiado != 0;
    let imagen = modo_imagen(e);
    let teselas = &e.teselas;
    e.trozos
        .retain(|i, _| de_cerca && vis.contains(i) && (imagen || !teselas.van(*i)));
    let en_trozos: usize = e
        .trozos
        .values()
        .filter_map(|(t, _, _)| cola::trozo_en_fracciones(*t, proporcion_de(e, t.hoja())))
        .map(|(_, w, h)| w as usize * h as usize * 4)
        .sum();
    let items: Vec<(usize, usize, usize)> = e
        .pintadas
        .iter()
        .map(|(i, (a, _))| (*i, bytes_de(*a, proporcion_de(e, *i)), distancia(&vis, *i)))
        .filter(|(_, _, d)| *d <= HOJAS_DE_RESERVA)
        .collect();
    let quedan = cola::lo_que_cabe(&items, presupuesto_mapas().saturating_sub(en_trozos));
    e.pintadas.retain(|i, _| quedan.contains(i));
    elegir::olvidar_lejos(e, vis);
}

/// **El ancho de referencia** de las teselas de la hoja `i`: el mayor de su
/// hoja base (`ANCHO_BASE`, o menos si es muy larga). El nivel 0 de la
/// piramide es esa hoja; los demas, √2 mas cada uno.
fn ancho_de_referencia(e: &Estado, i: usize) -> u32 {
    let cabe = (PIXELES_POR_HOJA / proporcion_de(e, i)).sqrt() as u32;
    ANCHO_BASE.min(cabe).max(ESCALON)
}

/// Lo que se ve de la hoja `i` en pixeles de su referencia de `ancho` x
/// `alto`, dentro de la hoja (o `None`).
fn visto_en_referencia(
    e: &Estado,
    i: usize,
    m: Marco,
    ancho: f64,
    alto: f64,
) -> Option<teselas_rapido::Caja> {
    let [a, b, c, d] = vista_de_la_hoja(e, i, m).map(|v| v.clamp(0.0, 1.0) as f64);
    (c > a && d > b).then_some(teselas_rapido::Caja {
        l: a * ancho,
        t: b * alto,
        r: c * ancho,
        b: d * alto,
    })
}

/// **El plan de las teselas** de las hojas que se ven y las llevan, de la
/// mas cercana al centro a la mas lejana: el nivel (con histeresis) del
/// aumento de ahora sobre su referencia, y lo que se ve con su anillo y sus
/// niveles vecinos (`teselas_rapido::plan_de_hojas`). Solo con el aumento
/// quieto: es tambien cuando cambia el nivel de cada hoja.
fn plan_de_teselas(e: &mut Estado, m: Marco) -> Vec<teselas_rapido::Clave> {
    use pindesk_pdf_rapido::niveles as nv;
    let niveles = e.niveles.niveles();
    let en_marcha = e.niveles.ritmo.en_marcha();
    let mut de_cada: HashMap<usize, i32> = HashMap::new();
    let s = px(e, m);
    let centro = e.y + m.alto / s / 2.0;
    let mut orden: Vec<usize> = visibles(e, m).filter(|i| e.teselas.van(*i)).collect();
    orden.sort_by(|a, b| {
        let d = |i: usize| (e.hojas.arriba[i] + e.hojas.altos[i] / 2.0 - centro).abs();
        d(*a).total_cmp(&d(*b))
    });
    let mut hojas = Vec::with_capacity(orden.len());
    for i in orden {
        let ancho = ancho_de_referencia(e, i);
        let aumento = (vista::ANCHO_HOJA * s) as f64 / ancho as f64;
        // El nivel firme (el que se dibuja) y el que se pide con el nivel
        // de optimizacion: moviendose, mas basto o nada.
        let nivel = e.teselas.nivel_firme(i, aumento);
        let nivel = nv::nivel_de_teselas(nivel, &niveles, en_marcha);
        de_cada.insert(i, nivel);
        if nivel < 1 {
            continue;
        }
        let (ancho, alto) = (
            ancho as f64,
            e.teselas
                .alto_de_referencia(i, ancho as f64, proporcion_de(e, i)),
        );
        if let Some(visto) = visto_en_referencia(e, i, m, ancho, alto) {
            hojas.push((i, nivel, visto, ancho, alto));
        }
    }
    let plan = teselas_rapido::plan_de_hojas_con(
        &hojas,
        nv::presupuesto(&niveles, e.teselas.presupuesto()),
        nv::margen(&niveles, teselas_rapido::MARGEN),
        nv::arriba(&niveles, true),
    );
    nv::recortar_plan(
        plan,
        |h| de_cada.get(&h).copied().unwrap_or(-1),
        &niveles,
        en_marcha,
    )
}

/// Si va en el modo imagen (el ultimo nivel de optimizacion, `niveles`).
fn modo_imagen(e: &Estado) -> bool {
    e.office.is_none() && e.niveles.niveles().modo_imagen
}

/// Los bytes de los mapas de bits de las hojas y de los trozos.
#[cfg(test)]
fn bytes_en_mapas(e: &Estado) -> usize {
    let hojas: usize = e
        .pintadas
        .iter()
        .map(|(i, (a, _))| bytes_de(*a, proporcion_de(e, *i)))
        .sum();
    let trozos: usize = e
        .trozos
        .values()
        .filter_map(|(t, _, _)| cola::trozo_en_fracciones(*t, proporcion_de(e, t.hoja())))
        .map(|(_, w, h)| w as usize * h as usize * 4)
        .sum();
    hojas + trozos
}

/// **Las teselas de la hoja `i` que se dibujan ahora**, de abajo arriba
/// (`teselas_rapido::a_dibujar`: las del nivel mas cercano encima, lo
/// tapado no): su rectangulo en unidades de la hoja (`alto` de alto), el
/// trozo de la tesela que va (las del borde no se salen de la hoja) y su
/// mapa. Todo en coma flotante: de la referencia a las unidades se escala
/// sin redondear, con el alto de la hoja segun el motor (con el que se
/// pinto la hoja base, que tambien va de borde a borde).
fn teselas_a_la_vista(
    e: &Estado,
    i: usize,
    m: Marco,
    alto: f32,
) -> Vec<(RectF, RectF, ID2D1Bitmap1)> {
    let ancho = ancho_de_referencia(e, i);
    let alto_ref = e
        .teselas
        .alto_de_referencia(i, ancho as f64, proporcion_de(e, i));
    let visto = visto_en_referencia(e, i, m, ancho as f64, alto_ref);
    let kx = vista::ANCHO_HOJA as f64 / ancho as f64;
    let ky = alto as f64 / alto_ref.max(1e-9);
    let todas = e.teselas.a_dibujar(i, ancho, visto);
    // Moviendose, solo las capas de encima que diga el nivel (`niveles`).
    pindesk_pdf_rapido::niveles::a_dibujar(todas, &e.niveles.niveles(), e.niveles.ritmo.en_marcha())
        .into_iter()
        .filter_map(|(k, b)| {
            let (d, f) = teselas_rapido::recortada(&k, alto_ref)?;
            Some((
                RectF {
                    x: (d.l * kx) as f32,
                    y: (d.t * ky) as f32,
                    ancho: (d.w() * kx) as f32,
                    alto: (d.h() * ky) as f32,
                },
                RectF {
                    x: f.l as f32,
                    y: f.t as f32,
                    ancho: f.w() as f32,
                    alto: f.h() as f32,
                },
                b,
            ))
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Lo anotado mientras cambia el aumento (Android `6ab71a2a`)

/// La huella de lo anotado en las hojas `hojas` y de como se pinta: si
/// cambia, la foto ya no vale.
fn huella_de_capas(e: &Estado, hojas: &[usize]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mezclar = |v: u64| {
        h ^= v;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    };
    mezclar(e.oscuro as u64 | (e.en_negativo as u64) << 1);
    mezclar(u64::from(e.ajustes.espacios));
    for &i in hojas {
        mezclar(i as u64);
        if let Some(c) = e.capas.get(&i) {
            mezclar(c.escena.elementos.len() as u64);
            for el in &c.escena.elementos {
                mezclar(el.id);
                mezclar((u64::from(el.version) << 1) | el.borrado as u64);
            }
        }
    }
    h
}

/// El papel sobre el que va la tinta (el de `pintar`).
fn papel_de_la_tinta(e: &Estado) -> pindesk_motor2d::ColorRgba {
    let papel = if e.oscuro {
        pindesk_render::oscuro::PAPEL
    } else {
        Color::BLANCO
    };
    lector_tinta::papel(if e.en_negativo && !e.fotografiando {
        papel.invertido()
    } else {
        papel
    })
}

fn soltar_foto_de_capas(e: &mut Estado) {
    e.foto_capas.soltar();
    e.foto_de.clear();
}

/// **La foto de lo anotado mientras cambia el aumento** (Android
/// `6ab71a2a`: «si hay anotaciones el lag incrementa»): con la rueda o el
/// pellizco en marcha, las capas que se ven se pintan una vez en un mapa
/// del tamano de la ventana (`pindesk_render::FotoDeCapa`) y cada
/// fotograma solo lo estira; al quedarse quieto el aumento se suelta y
/// vuelven los vectores, nitidos. Anotando, no: lo de encima (el gesto, lo
/// elegido) tiene que verse vivo.
fn preparar_foto_de_capas(e: &mut Estado, motor: &pindesk_render::MotorRender, m: Marco) {
    let en_gesto = e.zoom_cambiado != 0 && !e.anotando && !e.fotografiando;
    let con_tinta: Vec<usize> = if en_gesto {
        visibles(e, m)
            .filter(|i| {
                e.capas
                    .get(i)
                    .is_some_and(|c| c.escena.cuantos_visibles() > 0)
            })
            .collect()
    } else {
        Vec::new()
    };
    if con_tinta.is_empty() {
        if e.foto_capas.bytes() > 0 {
            soltar_foto_de_capas(e);
        }
        return;
    }
    let tamano = (m.ancho.max(1.0) as u32, m.alto.max(1.0) as u32);
    let huella = huella_de_capas(e, &con_tinta);
    if e.foto_capas.vale(huella, tamano) {
        return;
    }
    let s = px(e, m);
    let (x, y) = (e.x, e.y);
    let papel = papel_de_la_tinta(e);
    let ventana = (m.ancho / s, m.alto / s);
    let hojas: Vec<(usize, f32)> = con_tinta.iter().map(|&i| (i, e.hojas.arriba[i])).collect();
    let (foto, tinta, capas) = (&mut e.foto_capas, &mut e.tinta, &e.capas);
    let hecha = foto.hacer(motor, tamano, (x, y, s), huella, |p| {
        for &(i, arriba) in &hojas {
            let Some(capa) = capas.get(&i) else { continue };
            p.poner_vista((0.0, 0.0), s, (-x * s, (arriba - y) * s));
            let vista_hoja = (x, y - arriba, x + ventana.0, y - arriba + ventana.1);
            tinta.pintar_capa(p, i, capa, vista_hoja, s, papel, false);
        }
    });
    match hecha {
        Ok(()) => e.foto_de = con_tinta.into_iter().collect(),
        Err(err) => {
            tracing::warn!(?err, "no se pudo hacer la foto de lo anotado");
            soltar_foto_de_capas(e);
        }
    }
}

/// Donde va en la ventana la foto de lo anotado de la hoja `i` (la hoja y
/// sus margenes de anotar, en pixeles), si la foto la tiene entera para lo
/// que se ve ahora de ella; si no, `None` y la capa se pinta viva.
fn caja_de_la_foto(e: &Estado, i: usize, m: Marco, (izq, der): (f32, f32)) -> Option<RectF> {
    if !e.foto_de.contains(&i) {
        return None;
    }
    let s = px(e, m);
    let arriba = *e.hojas.arriba.get(i)?;
    let alto = *e.hojas.altos.get(i)?;
    // La hoja con sus margenes, y lo que se ve de ella, en el documento.
    let (x0, y0) = ((-izq).max(e.x), arriba.max(e.y));
    let (x1, y1) = (
        (vista::ANCHO_HOJA + der).min(e.x + m.ancho / s),
        (arriba + alto).min(e.y + m.alto / s),
    );
    if x1 <= x0 || y1 <= y0 || !e.foto_capas.la_tiene((x0, y0, x1, y1)) {
        return None;
    }
    Some(RectF {
        x: (x0 - e.x) * s,
        y: (y0 - e.y) * s,
        ancho: (x1 - x0) * s,
        alto: (y1 - y0) * s,
    })
}

/// Lee del disco lo anotado de las hojas que se ven (una vez cada una).
fn cargar_capas_visibles(e: &mut Estado, ruta: &Path, m: Marco) {
    for i in visibles(e, m) {
        // Una hoja de Office aun sin maquetar no sabe su alto de verdad: su
        // tinta se lee cuando llegue.
        if e.office.as_ref().is_some_and(|o| o.pagina(i).is_none()) {
            continue;
        }
        let (donde, espacios, alto) = (&e.donde, e.ajustes.espacios, alto_de(&e.hojas, i));
        e.capas
            .entry(i)
            .or_insert_with(|| donde.leer_capa(ruta, i, espacios, alto));
    }
}

/// La camara de la hoja `i`: la misma transformada con la que `pintar` pone
/// su vista (cada hoja con su propio cero), para que la tinta traduzca el
/// raton exactamente donde se pinta.
fn camara_de_la_hoja(e: &Estado, i: usize, m: Marco) -> pindesk_motor2d::camara::Camara {
    pindesk_motor2d::camara::Camara {
        x: e.x,
        y: e.y - e.hojas.arriba.get(i).copied().unwrap_or(0.0),
        zoom: px(e, m),
    }
}

/// Un evento para la tinta, con la capa de su hoja: la del gesto en curso,
/// o al pulsar, la de debajo del raton (lo elegido en otra hoja se suelta).
fn a_la_tinta(e: &mut Estado, ev: &EventoOverlay, ruta: &Path, m: Marco) -> lector_tinta::Hecho {
    let bajo = en_la_hoja(e, m).map(|(i, _)| i);
    if matches!(ev, EventoOverlay::BotonPulsado(_))
        && let Some(i) = bajo
    {
        e.tinta.a_la_hoja(i);
    }
    let Some(i) = e.tinta.hoja.or(bajo) else {
        return lector_tinta::Hecho::default();
    };
    e.tinta.hoja = Some(i);
    let camara = camara_de_la_hoja(e, i, m);
    let (donde, espacios, alto) = (&e.donde, e.ajustes.espacios, alto_de(&e.hojas, i));
    let capa = e
        .capas
        .entry(i)
        .or_insert_with(|| donde.leer_capa(ruta, i, espacios, alto));
    // Las piezas de anotar a la escala de la hoja: mide `ANCHO_HOJA` de
    // ancho, mida lo que mida en puntos (`EscalaDePiezas.pdf` del movil).
    e.tinta.mano.escala_de_piezas = e
        .medidas
        .get(i)
        .map(|&(w, _)| pindesk_motor2d::piezas::escala::pdf(vista::ANCHO_HOJA as f64, w as f64));
    e.tinta.evento(ev, capa, &camara, m.area, m.escala_por_cien)
}

/// Si el clic es del lector aunque se este anotando: el riel, sus botones,
/// o cerrar lo que hubiera abierto.
fn el_lector_primero(e: &Estado, m: Marco) -> bool {
    !matches!(destino_del_riel(e, m), DestinoRiel::Fuera)
        || que_hay_debajo(e).is_some()
        || e.panel
        || e.poniendo_marca
}

/// La hoja bajo el raton y el punto de ella, en sus unidades.
fn en_la_hoja(e: &Estado, m: Marco) -> Option<(usize, Punto2)> {
    if e.hojas.cuantas() == 0 {
        return None;
    }
    let s = px(e, m);
    let y = e.y + e.raton.1 / s;
    let i = e.hojas.en(y);
    Some((i, Punto2::nuevo(e.x + e.raton.0 / s, y - e.hojas.arriba[i])))
}

/// Por donde va la lectura: la hoja de arriba y la fraccion que ha pasado.
fn sitio(e: &Estado) -> f64 {
    e.hojas.sitio(e.y.max(0.0))
}

// ---------------------------------------------------------------------------
// Pintar

/// **Apunta donde caen las hojas que se ven** (para el agente: acercar y
/// marcar por coordenadas, `encajes`).
fn apuntar_encajes(e: &Estado, ruta: &Path, m: Marco) {
    let s = px(e, m);
    let hojas = visibles(e, m)
        .filter_map(|i| {
            Some(encajes::HojaVista {
                hoja: i,
                alto: *e.hojas.altos.get(i)?,
                x: -e.x * s,
                y: (e.hojas.arriba.get(i)? - e.y) * s,
                escala: s,
            })
        })
        .collect();
    encajes::apuntar(
        e.hwnd,
        encajes::DelLector {
            ruta: ruta.to_path_buf(),
            area: m.area,
            hojas,
            pdf: e.office.is_none(),
        },
    );
}

fn pintar(e: &mut Estado, p: &Pintor, m: Marco, textos: &Catalogo) {
    let mut botones = Vec::new();
    p.rellenar(
        RectF {
            x: 0.0,
            y: 0.0,
            ancho: m.ancho,
            alto: m.alto,
        },
        // En oscuro, mas oscuro que la hoja (que es gris muy oscuro): que se
        // vea donde acaba cada una.
        if e.oscuro {
            Color {
                r: 0.055,
                g: 0.055,
                b: 0.063,
                a: 1.0,
            }
        } else {
            FONDO_PDF
        },
    );
    if let Some(err) = &e.error {
        let texto = format!("{} — {err}", textos.t("lector-pdf-no-se-abre"));
        let (w, _) = p.medir_texto(&texto, 15.0 * m.e);
        p.texto(&texto, (m.ancho - w) / 2.0, m.alto / 2.0, 15.0 * m.e, TEXTO);
        e.botones = botones;
        return;
    }
    if e.hojas.cuantas() == 0 {
        let texto = textos.t("lector-pdf-abriendo");
        let (w, _) = p.medir_texto(&texto, 15.0 * m.e);
        p.texto(
            &texto,
            (m.ancho - w) / 2.0,
            m.alto / 2.0,
            15.0 * m.e,
            APAGADO,
        );
        e.botones = botones;
        return;
    }

    let s = px(e, m);
    let (izq, der) = vista::espacios_del_pdf(e.ajustes.espacios);
    let vis = visibles(e, m);
    // Modo oscuro: el papel (la hoja que aun no llega, los margenes de
    // anotar) y el de la tinta, oscuros; las hojas, al pintarlas.
    let papel = if e.oscuro {
        pindesk_render::oscuro::PAPEL
    } else {
        Color::BLANCO
    };
    let papel_margen = if e.oscuro && !e.fotografiando {
        pindesk_render::oscuro::invertir_luz(PAPEL_DEL_MARGEN)
    } else {
        PAPEL_DEL_MARGEN
    };
    if let Some(o) = e.office.as_ref() {
        o.poner_oscuro(e.oscuro && !e.fotografiando);
    }
    // La hoja de un PDF en oscuro: la matriz de color en la GPU, sin tocar
    // ni duplicar la cache.
    // Fotografiando para imprimir, la hoja con sus colores de verdad.
    let oscuro = e.oscuro && !e.fotografiando;
    // Moviendose, sin filtrar si el nivel de optimizacion lo dice
    // (`niveles`): al vecino mas cercano, sin mezclar pixeles.
    let sin_filtro =
        !pindesk_pdf_rapido::niveles::filtrar(&e.niveles.niveles(), e.niveles.ritmo.en_marcha());
    let imagen = modo_imagen(e);
    let hoja_pdf_de = |b: &ID2D1Bitmap1, caja: RectF, fuente: Option<RectF>| {
        if oscuro {
            p.bitmap_oscuro(b, caja, fuente)
        } else {
            p.bitmap(b, caja, fuente, sin_filtro)
        }
    };
    let hoja_pdf = |b: &ID2D1Bitmap1, caja: RectF| hoja_pdf_de(b, caja, None);
    // Cambiando el aumento, lo anotado sale de su foto (`foto_capas`).
    let con_foto = e.zoom_cambiado != 0 && e.foto_capas.bytes() > 0;
    for i in vis {
        let arriba = e.hojas.arriba[i];
        let alto = e.hojas.altos[i];
        // Cada hoja con su propio cero: la hoja y su tinta, en la misma
        // transformada.
        p.poner_vista((0.0, 0.0), s, (-e.x * s, (arriba - e.y) * s));
        if izq > 0.0 {
            p.rellenar(
                RectF {
                    x: -izq,
                    y: 0.0,
                    ancho: izq,
                    alto,
                },
                papel_margen,
            );
        }
        if der > 0.0 {
            p.rellenar(
                RectF {
                    x: vista::ANCHO_HOJA,
                    y: 0.0,
                    ancho: der,
                    alto,
                },
                papel_margen,
            );
        }
        let hoja = RectF {
            x: 0.0,
            y: 0.0,
            ancho: vista::ANCHO_HOJA,
            alto,
        };
        // Un Office se pinta en vectores, a la transformada de la hoja.
        let en_vectores = e.office.as_mut().is_some_and(|o| o.pintar_hoja(p, i));
        match e.pintadas.get(&i) {
            _ if en_vectores => {}
            Some((_, b)) => hoja_pdf(b, hoja),
            None => {
                p.rellenar(hoja, papel);
                let n = format!("{}", i + 1);
                p.texto(&n, 40.0, 40.0, 48.0, con_alfa(APAGADO, 0.6));
            }
        }
        // Muy de cerca, lo que se ve nitido encima de la hoja (que hace de
        // fondo mientras llega): las teselas del motor propio, cada una en
        // su rectangulo exacto en coma flotante (el texto no se mueve al
        // llegar), o el trozo de Windows.
        if !en_vectores && e.teselas.van(i) && !imagen {
            for (caja, fuente, b) in teselas_a_la_vista(e, i, m, alto) {
                hoja_pdf_de(&b, caja, Some(fuente));
            }
        } else if !en_vectores && let Some((_, caja, b)) = e.trozos.get(&i) {
            hoja_pdf(b, *caja);
        }
        if izq > 0.0 || der > 0.0 {
            // El canto de la hoja contra el margen: se ve donde acaba el
            // papel del documento y empieza el de anotar.
            let linea = 1.0 / s;
            for x in [0.0, vista::ANCHO_HOJA - linea] {
                p.rellenar(
                    RectF {
                        x,
                        y: 0.0,
                        ancho: linea,
                        alto,
                    },
                    con_alfa(RAYA, 0.5),
                );
            }
        }
        // N: la hoja (y sus margenes de anotar) en negativo. Antes de lo
        // encontrado, lo que suena y la tinta, que conservan sus colores.
        if e.en_negativo && !e.fotografiando {
            p.invertir_colores(
                RectF {
                    x: -izq,
                    y: 0.0,
                    ancho: izq + vista::ANCHO_HOJA + der,
                    alto,
                },
                0.0,
            );
        }
        marcas_de_busqueda(e, p, i);
        office::pintar_seleccion(e, p, i, s, m.e);
        elegir::pintar_seleccion(e, p, i, s, m.e);
        voz::pintar_lo_que_suena(e, p, i);
        // Cambiando el aumento, lo anotado de esta hoja en su foto, si la
        // tiene entera para lo que se ve ahora: una sola llamada, estirada.
        // Moviendose, la de su imagen (`tinta_en_imagen`), si la tiene.
        if tinta_en_imagen::poner(e, p, i, arriba, s) {
        } else if con_foto && let Some(r) = caja_de_la_foto(e, i, m, (izq, der)) {
            p.desplazar(0.0, 0.0);
            p.con_recorte(r, |p| e.foto_capas.poner(p, (e.x, e.y, s)));
        } else if let Some(capa) = e.capas.get(&i) {
            let vista_hoja = (
                e.x,
                e.y - arriba,
                e.x + m.ancho / s,
                e.y - arriba + m.alto / s,
            );
            // En la misma pasada y con la misma transformada que la hoja.
            let activa = e.anotando && e.tinta.hoja == Some(i);
            e.tinta.pintar_capa(
                p,
                i,
                capa,
                vista_hoja,
                s,
                // En negativo el papel es negro: la tinta se ajusta a el
                // como sobre cualquier papel oscuro y se sigue leyendo.
                lector_tinta::papel(if e.en_negativo && !e.fotografiando {
                    papel.invertido()
                } else {
                    papel
                }),
                activa,
            );
        }
    }
    p.desplazar(0.0, 0.0);

    // Fotografiando un marco para imprimirlo: solo las hojas y su tinta.
    if e.fotografiando {
        e.botones = Vec::new();
        return;
    }
    // Los marcos numerados, pegados al documento (`marcos_doc`).
    let (ex, ey) = (e.x, e.y);
    e.marcos.pintar(
        p,
        0,
        &|q| ((q[0] as f32 - ex) * s, (q[1] as f32 - ey) * s),
        m.e,
    );

    // Las marcas, en su sitio del documento: un redondel en el canto
    // derecho de su hoja, a su altura.
    for mm in &e.marcas {
        let i = marcas::pagina_de(mm) as usize;
        if i >= e.hojas.cuantas() {
            continue;
        }
        let y_doc = e.hojas.arriba[i] + marcas::alto_en_la_pagina(mm) as f32 * e.hojas.altos[i];
        let x_doc = vista::ANCHO_HOJA + 20.0;
        let (sx, sy) = ((x_doc - e.x) * s, (y_doc - e.y) * s);
        // Pegado al canto de su hoja SIEMPRE (20-oct-2026, el usuario: «si
        // muevo la hoja se mueve para siempre estar dentro de la vista…
        // tiene que quedarse en el borde de la hoja»): antes se recortaba a
        // la ventana y perseguia a la vista. Fuera de ella, no se ve.
        if sy > -40.0 && sy < m.alto + 40.0 && sx > -40.0 && sx < m.ancho + 40.0 {
            lector::redondel(p, &mm.emoji, (sx, sy), 14.0 * m.e, 0.8);
        }
    }

    barra_de_avance(e, p, m);
    // Lo elegido de «Tomar» y su arrastre, sobre las hojas.
    tomar::pintar_encima(e, p, m);
    // Copiados: «Tomar» (`tomar::pintar_interfaz`) toca el estado antes de
    // pintar la tira de los marcadores encima de todo.
    let emojis_propios: Vec<String> = e.marcas.iter().map(|x| x.emoji.clone()).collect();
    let emojis: Vec<&str> = emojis_propios.iter().map(String::as_str).collect();
    let riel = riel_a_la_vista(e, m).then(|| riel_de(e, m));
    if let Some(riel) = &riel {
        lector::pintar_riel_con(
            p,
            riel,
            &emojis,
            e.encima,
            e.poniendo_marca,
            e.anotando,
            e.marcos.activo,
        );
        lector::pintar_boton_de_tomar(p, riel, e.encima, e.tomar.activo);
    }
    // Abajo: la barra de escuchar o los mandos de los lados (los mismos del
    // lector de Word: espacio a cada lado y el candado), con la pastilla o
    // con el raton en la franja de abajo.
    if e.voz.is_some() && !e.poniendo_marca {
        for (r, b) in voz::pintar_barra(e, p, m) {
            botones.push((r, Accion::Voz(b)));
        }
    } else if let Some(a) = e.auto.as_ref().filter(|_| !e.poniendo_marca && !e.anotando) {
        // La pagina que sube sola: lo que queda, contando desde la hoja de
        // arriba (`firstVisibleItemIndex` del movil).
        let quedan = match e.palabras {
            None => textos.t("lector-auto-contando"),
            Some(n) => {
                let progreso = (e.y.max(0.0) / e.hojas.total.max(1.0)).clamp(0.0, 1.0);
                lector::rotulo_de_lo_que_queda(textos, n, progreso, a.ppm, lector::minutos_de_hoy())
            }
        };
        let velocidad = lector::rotulo_de_ppm(textos, a.ppm);
        for (r, b) in
            lector::pintar_barra_de_auto(p, m.ancho, m.alto, m.e, &velocidad, a.en_marcha, &quedan)
        {
            botones.push((r, Accion::AutoBoton(b)));
        }
    } else if !e.anotando
        && !e.panel
        && !e.poniendo_marca
        && e.hojas.cuantas() > 0
        // Solo con el raton abajo: al abrir no salen solos (queja del usuario:
        // el «+» solo donde se dibuja; el movil los ensena al tocar). Y no
        // con la barrita de marcar ni con la de los marcos: se les quedaban
        // debajo (Android e91d9387, «se superpone a nuestros botones de
        // resaltar»).
        && pindesk_ui::interfaz_de_los_visores::mandos_de_los_lados_se_ven(
            lector::raton_abajo(e.raton.1, m.alto, m.e),
            marcar::barrita_a_la_vista(e),
            e.marcos.activo,
        )
    {
        let izq = u32::from(e.ajustes.espacios & vista::ESPACIO_IZQUIERDA != 0);
        let der = u32::from(e.ajustes.espacios & vista::ESPACIO_DERECHA != 0);
        for (r, b) in lector::pintar_mandos_de_los_lados(
            p,
            m.ancho,
            m.alto,
            m.e,
            izq,
            der,
            1,
            e.ajustes.sin_lado,
        ) {
            botones.push((r, Accion::Lado(b)));
        }
    }
    if e.anotando {
        // La barra y el panel del lienzo (`lector_tinta::Tinta`).
        let activa = e.tinta.hoja.and_then(|i| e.capas.get(&i));
        e.tinta
            .pintar_interfaz(p, activa, m.area, m.escala_por_cien);
    } else if e.renombre.editando.is_some()
        || (!e.en_pin
            && !e.hallar.caja.abierto
            && !e.apartadas
            && (e.pastilla_hasta > ahora_ms() || e.panel))
    {
        pastilla(e, p, m, &mut botones, textos);
    }
    // El panel de «Tomar», puesto: debajo de la pastilla del nombre.
    tomar::pintar_interfaz(e, p, m, textos);
    if e.renombre.editando.is_none() {
        let aviso = aviso_de_buscar(e, textos);
        for (zona, b) in e
            .hallar
            .caja
            .pintar(p, m.ancho, m.e, textos, aviso.as_deref())
        {
            botones.push((zona, Accion::Buscar(b)));
        }
    }
    // Las asas de lo elegido y, **encima de todo** (Android e91d9387), la
    // barra de los marcadores, la de los marcos y la barrita de marcar,
    // junto a lo elegido (`marcar`). Al pulsar se miran antes que lo demas.
    if let Some(riel) = &riel {
        lector::pintar_tira_de_marcas(p, riel, &emojis, e.encima, &textos.t("marca-elige"));
    }
    vivo::pintar_asas(e, p, m);
    e.marcos.pintar_barra(p, m.alto, m.e, e.raton);
    marcar::pintar_barrita(e, p, m, textos, &mut botones);
    if let Some((texto, _)) = &e.aviso {
        lector::aviso_abajo(p, texto, m.ancho, m.alto, m.e);
    }
    e.botones = botones;
}

fn barra_de_avance(e: &Estado, p: &Pintor, m: Marco) {
    let s = px(e, m);
    let visto = m.alto / s;
    if e.hojas.total <= visto {
        return;
    }
    let ancho = 3.0 * m.e;
    let largo = (m.alto * visto / e.hojas.total).max(30.0 * m.e);
    let y = (e.y / (e.hojas.total - visto)).clamp(0.0, 1.0) * (m.alto - largo);
    p.rellenar_redondeado(
        RectF {
            x: m.ancho - ancho - 4.0 * m.e,
            y,
            ancho,
            alto: largo,
        },
        ancho / 2.0,
        RAYA,
    );
}

/// **La pastilla de arriba** (a pantalla completa): el nombre y la hoja, y
/// lo principal a la vista como en la de Android (21-nov-2026, el dueño:
/// «los botones de las funciones principales deben aparecer claramente; las
/// menos usadas se ocultan como en Android, pero siguen ahi»): presentar en
/// un PowerPoint, escuchar, que suba sola, compartir y el ⋮ con lo demas;
/// luego luna/sol y volver a pin. Cada uno con su globo, como en la barra
/// del pin.
fn pastilla(
    e: &Estado,
    p: &Pintor,
    m: Marco,
    botones: &mut Vec<(RectF, Accion)>,
    textos: &Catalogo,
) {
    let tam = 15.0 * m.e;
    // Escribiendo el nombre (D5) se ensena solo lo escrito, sin la hoja.
    let hoja = if let Some(t) = e.renombre.escrito() {
        if t.is_empty() {
            " ".to_string()
        } else {
            t.to_owned()
        }
    } else if e.hojas.cuantas() > 0 {
        format!(
            "{} · {}/{}",
            e.nombre,
            e.hojas.en(e.y.max(0.0)) + 1,
            e.hojas.cuantas()
        )
    } else {
        e.nombre.clone()
    };
    let (w, h) = p.medir_texto(&hoja, tam);
    let lado = 34.0 * m.e;
    let es_presentacion = e
        .office
        .as_ref()
        .is_some_and(|o| o.tipo == pindesk_office::Tipo::PowerPoint);
    let iconos: Vec<(&pindesk_render::icono::Icono, bool, Accion)> = [
        // **Presentar** un PowerPoint, a mano como en el pin.
        es_presentacion.then_some((&material::PLAY_ARROW, false, Accion::Presentar)),
        // **Escuchar** (`RecordVoiceOver`), como la pastilla del movil.
        Some((
            &material::RECORD_VOICE_OVER,
            e.voz.is_some(),
            Accion::Escuchar,
        )),
        // **Que suba sola** (`KeyboardDoubleArrowDown`, «Desplazar sola»).
        Some((&lector::DOBLE_FLECHA_ABAJO, e.auto.is_some(), Accion::Auto)),
        // **Compartir**, a la vista como en Android (antes, en el ⋮).
        Some((&material::IOS_SHARE, false, Accion::Compartir)),
        Some((&material::MORE_VERT, false, Accion::Engranaje)),
        // Sol/luna: el modo oscuro de los visores (en pin, en su barra). Lo
        // pinta el boton redondo de `boton_dia_noche`.
        (!e.en_pin).then_some((&material::LIGHT_MODE, false, Accion::Oscuro)),
        // De pantalla completa, de vuelta a pin.
        (!e.en_pin).then_some((&material::FULLSCREEN_EXIT, false, Accion::PantallaCompleta)),
    ]
    .into_iter()
    .flatten()
    .collect();
    let total = w + 28.0 * m.e + iconos.len() as f32 * lado;
    let caja = RectF {
        x: (m.ancho - total) / 2.0,
        y: 14.0 * m.e,
        ancho: total,
        alto: h + 14.0 * m.e,
    };
    p.rellenar_redondeado(caja, caja.alto / 2.0, con_alfa(CRISTAL, 0.94));
    // Escribiendo el nombre, la caja de una linea comun (la rayita donde se
    // escribe y lo elegido) con su subrayado; si no, el nombre.
    let x0 = caja.x + 14.0 * m.e;
    if !e.renombre.pintar_escribiendo(p, caja, x0, w, tam, m.e) {
        p.texto(&hoja, x0, caja.y + 7.0 * m.e, tam, TEXTO);
    }
    if e.renombre.se_puede() {
        botones.push((
            RectF {
                x: caja.x,
                y: caja.y,
                ancho: w + 22.0 * m.e,
                alto: caja.alto,
            },
            Accion::Renombrar,
        ));
    }
    let x0 = caja.x + 14.0 * m.e + w + 4.0 * m.e;
    let l = 19.0 * m.e;
    let mut globo: Option<(RectF, String)> = None;
    for (n, (icono, encendido, que)) in iconos.into_iter().enumerate() {
        let zona = RectF {
            x: x0 + n as f32 * lado,
            y: caja.y,
            ancho: lado,
            alto: caja.alto,
        };
        if dentro(&zona, e.raton.0, e.raton.1) {
            globo = pista_de_la_pastilla(que, textos).map(|t| (zona, t));
        }
        // El ☀/☾ redondo del movil (2-nov-2026): dice el modo puesto.
        if matches!(que, Accion::Oscuro) {
            let d = (zona.alto - 4.0 * m.e).min(lado - 4.0 * m.e);
            crate::boton_dia_noche::pintar_quieto(
                p,
                RectF {
                    x: zona.x + (lado - d) / 2.0,
                    y: zona.y + (zona.alto - d) / 2.0,
                    ancho: d,
                    alto: d,
                },
                e.oscuro,
                false,
                &crate::boton_dia_noche::Colores::OSCURO,
            );
            botones.push((zona, que));
            continue;
        }
        p.icono(
            icono,
            RectF {
                x: zona.x + (lado - l) / 2.0,
                y: zona.y + (zona.alto - l) / 2.0,
                ancho: l,
                alto: l,
            },
            if encendido { DORADO } else { APAGADO },
        );
        botones.push((zona, que));
    }
    if let Some((zona, t)) = globo {
        lector::globo_debajo(p, zona, &t, m.ancho, m.e);
    }
}

/// El globo de un boton de la [`pastilla`]: su nombre y su tecla, los de la
/// barra del pin.
fn pista_de_la_pastilla(a: Accion, textos: &Catalogo) -> Option<String> {
    let clave = match a {
        Accion::Presentar => "lector-presentar",
        Accion::Escuchar => "lector-escuchar",
        Accion::Auto => "lector-auto",
        Accion::Compartir => "compartir-lector",
        Accion::Engranaje => "lector-mas",
        Accion::Oscuro => "barra-oscuro",
        Accion::PantallaCompleta => "barra-pantalla",
        _ => return None,
    };
    Some(textos.t(clave))
}

/// **Lo que va en el «⋯»** (19-oct-2026, el usuario: «muchas son repetidas»):
/// solo lo que NO tiene ya su boton. Escuchar, desplazar sola, compartir
/// (a la vista desde el 21-nov-2026, como en Android) y guardar el PDF con
/// lo anotado se quedan en la barra, no aqui otra vez. Lo que solo estaba en
/// el clic derecho del boton del marco (imprimir el PDF entero) tambien va
/// aqui: nada queda solo en el clic derecho.
fn filas_del_panel(e: &Estado, textos: &Catalogo) -> Vec<(String, Accion)> {
    let mut filas = Vec::new();
    // Un Word o un PowerPoint: imprimir, y lo suyo (presentar, o leerlo
    // reflujado).
    if let Some(o) = &e.office {
        if o.tipo != pindesk_office::Tipo::PowerPoint {
            filas.push((textos.t("lector-modo-lectura"), Accion::ModoLectura));
        }
        filas.push((textos.t("lector-imprimir"), Accion::Imprimir));
    } else {
        // «Ver como texto» va primero, en «Vista», como en el engranaje del movil.
        filas.push((textos.t("lector-ver-como-texto"), Accion::ComoTexto));
        filas.push((textos.t("marcos-menu-entero-pdf"), Accion::Imprimir));
        filas.push((textos.t("visor-abrir-carpeta"), Accion::AbrirCarpeta));
    }
    // Sin «⚡ Lectura veloz» (29-oct-2026, como el movil 442eadf; el
    // usuario: «Lectura veloz se abre solo desde el menu del mensaje»).
    if !e.marcas.is_empty() {
        filas.push((textos.t("visor-quitar-marcadores"), Accion::QuitarMarcas));
    }
    if !e.marcos.lista.is_empty() {
        filas.push((textos.t("marcos-imprimir"), Accion::ImprimirMarcos));
        filas.push((textos.t("marcos-borrar"), Accion::BorrarMarcos));
    }
    filas.push((textos.t("lector-quitar-tinta"), Accion::QuitarTinta));
    // Solo si no lo es ya: como en el movil, anotar no crea ningun proyecto.
    if e.office.is_none() && !e.donde.es_de_un_proyecto() {
        filas.push((textos.t("lector-al-proyecto"), Accion::AlProyecto));
    }
    // El apartado «Voz» del movil: las voces de Microsoft y cual.
    filas.extend(
        crate::leer_en_voz::filas(textos, e.ubicacion.raiz())
            .into_iter()
            .map(|(t, a)| (t, Accion::AjusteVoz(a))),
    );
    filas
}

/// **El menu «⋯»**: el desplegable de siempre de la app (el de los pines y
/// las tarjetas), no un panel abajo. Devuelve lo elegido.
fn menu(e: &Estado, textos: &Catalogo) -> Option<Accion> {
    let filas = filas_del_panel(e, textos);
    let entradas: Vec<(u32, String)> = filas
        .iter()
        .enumerate()
        .map(|(i, (t, _))| (i as u32 + 1, t.clone()))
        .collect();
    let hwnd = windows::Win32::Foundation::HWND(e.hwnd as *mut core::ffi::c_void);
    let k = pindesk_shell::menu_llano(hwnd, &entradas)?;
    filas.get(k as usize - 1).map(|(_, a)| *a)
}

// ---------------------------------------------------------------------------
// Raton y teclado

fn que_hay_debajo(e: &Estado) -> Option<Accion> {
    let (x, y) = e.raton;
    e.botones
        .iter()
        .rev()
        .find(|(c, _)| dentro(c, x, y))
        .map(|(_, a)| *a)
}

/// El riel del lector, con **«Tomar» como cuarta opcion**: el PDF y el
/// Word o PowerPoint maquetado son donde se puede tomar.
fn riel_de(e: &Estado, m: Marco) -> pindesk_ui::riel_marcas::Riel {
    lector::riel_con_tomar(
        m.ancho,
        m.alto,
        m.riel_por_cien,
        e.marcas.len(),
        e.poniendo_marca,
    )
}

/// **Si el riel se ve** (`pindesk_ui::riel_a_la_vista`): con la pastilla de
/// arriba (o la barra del pin), mientras se anota, se enmarca o se pone un
/// marcador, o con el raton cerca de su borde.
fn riel_a_la_vista(e: &Estado, m: Marco) -> bool {
    let barras = if e.en_pin {
        e.barra_del_pin
    } else {
        e.renombre.editando.is_some()
            || (!e.hallar.caja.abierto && (e.pastilla_hasta > ahora_ms() || e.panel))
    };
    lector::riel_a_la_vista(
        barras,
        // Tomando, como anotando: el riel es la salida.
        e.anotando || e.tomar.activo,
        e.marcos.activo,
        e.poniendo_marca,
        e.raton,
        m.ancho,
        m.alto,
        m.e,
        e.apartadas,
    )
}

/// La camara de la vista, para ver si se movio (`barras_al_mover`).
fn vista_de(e: &Estado) -> [f64; 3] {
    [e.x as f64, e.y as f64, e.zoom as f64]
}

/// Lo que hay del riel bajo el raton: nada si esta escondido.
fn destino_del_riel(e: &Estado, m: Marco) -> DestinoRiel {
    if !riel_a_la_vista(e, m) {
        return DestinoRiel::Fuera;
    }
    riel_de(e, m).destino(lector::punto(e.raton.0, e.raton.1))
}

fn mover_raton(e: &mut Estado, m: Marco) {
    e.encima = destino_del_riel(e, m);
    match e.arrastre {
        Some(Arrastre::Mover {
            desde,
            vista: v,
            movido,
        }) => {
            let (dx, dy) = (e.raton.0 - desde.0, e.raton.1 - desde.1);
            let movido = movido || dx.abs().max(dy.abs()) > lector::UMBRAL_DE_ARRASTRE;
            if movido {
                let s = px(e, m);
                if !vista::candado_de_lado(e.ajustes.sin_lado, e.zoom) {
                    e.x = v.0 - dx / s;
                    e.centrada = false;
                }
                e.y = v.1 - dy / s;
                acotar(e, m);
            }
            e.arrastre = Some(Arrastre::Mover {
                desde,
                vista: v,
                movido,
            });
        }
        // El trazo lo lleva la tinta, en el bucle.
        Some(Arrastre::Trazo) => {}
        Some(Arrastre::Elegir) if e.office.is_some() => office::mover(e, m),
        Some(Arrastre::Elegir) => elegir::mover(e, m),
        None => {}
    }
}

fn pulsar(
    e: &mut Estado,
    textos: &Catalogo,
    ruta: &Path,
    ubicacion: &Ubicacion,
    tx: &mpsc::Sender<Pedido>,
    m: Marco,
) -> bool {
    // Un clic fuera del nombre deja de cambiarlo sin guardar (se guarda con
    // Intro, como en el movil).
    if e.renombre.editando.is_some() && que_hay_debajo(e) != Some(Accion::Renombrar) {
        e.renombre.editando = None;
    }
    match destino_del_riel(e, m) {
        DestinoRiel::PonerMarca => {
            e.poniendo_marca = !e.poniendo_marca;
            return false;
        }
        // **«Tomar», la cuarta** (Android 18c99979): entra sin pasar por el
        // lapiz (y deja lo demas) u otro clic sale.
        DestinoRiel::Tomar => {
            pulsar_tomar(e, ruta);
            return false;
        }
        DestinoRiel::Imprimir => {
            alternar_marcos(e, ruta);
            return false;
        }
        DestinoRiel::Hojita => {
            // Anotar y poner marcos no van a la vez (como en el plano).
            if e.marcos.activo {
                e.marcos.alternar();
            }
            alternar_anotar(e, ruta);
            return false;
        }
        DestinoRiel::Marca(i) => {
            ir_a_la_marca(e, i);
            return false;
        }
        // La lista de la tira (Android v0.200): ir, o quitar de un clic.
        DestinoRiel::IrAMarca(i) => {
            e.poniendo_marca = false;
            ir_a_la_marca(e, i);
            return false;
        }
        DestinoRiel::QuitarMarca(i) => {
            quitar_la_marca(e, i, ruta);
            return false;
        }
        DestinoRiel::Emoji(i) => {
            poner_marca(e, i, ruta);
            return false;
        }
        DestinoRiel::OjoDeLaLista => {
            lector::alternar_lista_de_marcadores();
            return false;
        }
        DestinoRiel::Hueco => return false,
        DestinoRiel::Fuera => {}
    }
    if let Some(a) = que_hay_debajo(e) {
        hacer(e, a, textos, ruta, ubicacion, tx, m);
        return false;
    }
    // Un clic fuera de la barrita suelta la marca elegida (al soltar se
    // vuelve a mirar si cae en otra).
    e.marcar.de_marca = None;
    if e.panel || e.poniendo_marca {
        e.panel = false;
        e.poniendo_marca = false;
        return false;
    }
    if e.anotando {
        // Si llega aqui, la tinta no lo quiso (ver el bucle): nada.
        return false;
    }
    // Office: sobre texto, se elige (o se sigue un hipervinculo).
    if office::pulsar(e, m) {
        e.arrastre = Some(Arrastre::Elegir);
        return true;
    }
    // PDF: sobre texto se elige; en un enlace, se sigue al soltar.
    if elegir::pulsar(e, m) {
        e.arrastre = Some(Arrastre::Elegir);
        return true;
    }
    e.arrastre = Some(Arrastre::Mover {
        desde: e.raton,
        vista: (e.x, e.y),
        movido: false,
    });
    e.lateral = Some((e.x, ahora_ms()));
    true
}

fn soltar(e: &mut Estado, m: Marco) {
    match e.arrastre.take() {
        Some(Arrastre::Trazo) => {
            // El trazo lo lleva la tinta; el paso de deshacer lo apunta el
            // bucle al acabar el gesto.
            e.ultimo_trazo = ahora_ms();
        }
        Some(Arrastre::Mover { movido: false, .. }) => {
            e.lateral = None;
            // Un clic en una marca la elige (para cambiarla o quitarla); el
            // segundo de un doble clic acerca alli; en lo demas, la pastilla
            // del nombre.
            if marcar::elegir_la_marca(e, m) {
                e.clic_suelto = None;
            } else if es_doble_clic(e.clic_suelto, ahora_ms(), e.raton, m) {
                e.clic_suelto = None;
                e.pastilla_hasta = 0;
                doble_clic_en(e, m);
            } else {
                e.clic_suelto = Some((ahora_ms(), e.raton));
                e.pastilla_hasta = if e.pastilla_hasta > ahora_ms() {
                    0
                } else {
                    ahora_ms() + MS_DE_LA_PASTILLA
                };
            }
        }
        Some(Arrastre::Mover { .. }) => fin_de_lateral(e, m),
        Some(Arrastre::Elegir) => {
            if e.office.is_some() {
                office::soltar(e);
            } else {
                elegir::soltar(e, m);
            }
            // Un clic (sin elegir nada) sobre una marca la elige.
            marcar::elegir_la_marca(e, m);
        }
        None => {}
    }
}

fn pulsar_derecho(e: &mut Estado, ruta: &Path, m: Marco, textos: &Catalogo) {
    // El boton del marco: que imprimir (el clic izquierdo sigue poniendo y
    // quitando el modo).
    if destino_del_riel(e, m) == DestinoRiel::Imprimir {
        menu_del_marco(e, ruta, textos);
        return;
    }
    if let DestinoRiel::Marca(i) = destino_del_riel(e, m) {
        quitar_la_marca(e, i, ruta);
        return;
    }
    // «Tomar»: elegir su dibujo (en el movil, mantenerlo pulsado).
    if destino_del_riel(e, m) == DestinoRiel::Tomar {
        crate::icono_de_tomar::menu(e.hwnd, textos);
        return;
    }
    // **Sobre lo elegido** (leyendo): copiar, resaltar, buscar o preguntar.
    if !e.anotando
        && que_hay_debajo(e).is_none()
        && let Some(a) = vivo::menu(e, textos)
    {
        lo_elegido(e, a, ruta, textos);
    }
}

/// Lo pedido en el menu de lo elegido.
fn lo_elegido(e: &mut Estado, a: vivo::DelMenu, ruta: &Path, textos: &Catalogo) {
    use pindesk_motor2d::marcas_texto::Marca;
    use pindesk_ui::barra_marcar::BotonMarcar;
    match a {
        vivo::DelMenu::Copiar => marcar::boton(e, BotonMarcar::Copiar, ruta, textos),
        vivo::DelMenu::Resaltar => {
            marcar::boton(e, BotonMarcar::Marcar(Marca::Resaltar), ruta, textos)
        }
        vivo::DelMenu::Buscar => {
            let q = vivo::corto(&vivo::texto(e), 120);
            if !q.is_empty() {
                e.hallar.caja.buscar_ya(&q);
                if e.office.is_some() {
                    office::pedir_el_texto(e);
                } else {
                    voz::pedir_el_texto(e, ruta);
                }
                rebuscar(e);
            }
        }
        vivo::DelMenu::Preguntar => vivo::preguntar(e, ruta),
    }
}

/// **Quita la marca `i`** (su papelera en la lista de la tira, o el derecho
/// sobre su punto), con su vista: la lista se guarda sin ella.
fn quitar_la_marca(e: &mut Estado, i: usize, ruta: &Path) {
    if let Some(id) = e.marcas.get(i).map(|x| x.id) {
        e.marcas = marcas::sin(&e.marcas, id);
        e.vistas.quitar(&id.to_string());
        guardar_ajustes(e, ruta);
    }
}

/// Acabo un gesto de lado (arrastrar, Mayus+rueda, las flechas). **Sin
/// iman al centro** (17-nov-2026, el dueño: «hay un imán que te lleva al
/// centro de la pantalla; que sea libre»): la hoja se queda donde se solto.
fn fin_de_lateral(e: &mut Estado, _m: Marco) {
    e.lateral = None;
}

fn rueda(e: &mut Estado, delta: i32, m: Marco) {
    let modificadores = pindesk_shell::entrada::modificadores_pulsados();
    if modificadores.ctrl {
        acercar(e, lector::muescas(delta), m);
    } else if modificadores.shift {
        lado(e, -lector::muescas(delta) * 60.0, m);
    } else {
        // Tres «renglones» de 40 pixeles de pantalla por muesca: pasar
        // hojas no depende del aumento que se tenga.
        e.y += lector::desplazamiento_de_rueda(delta, 40.0 * m.e / px(e, m));
        acotar(e, m);
    }
}

fn lado(e: &mut Estado, cuanto: f32, m: Marco) {
    // Con el candado de los mandos de abajo, a lo ancho no se mueve; pero
    // solo a su tamano: acercado, se va a los bordes (Android 0.267).
    if vista::candado_de_lado(e.ajustes.sin_lado, e.zoom) {
        return;
    }
    let antes = e.lateral.map_or(e.x, |(a, _)| a);
    e.lateral = Some((antes, ahora_ms()));
    e.centrada = false;
    e.x += cuanto / px(e, m);
    acotar(e, m);
}

/// Si un clic en `raton` a las `ahora` es el segundo de un doble clic, tras
/// el `antes` (cuando y donde): el tiempo y la holgura de elegir con doble
/// clic (`vivo`).
fn es_doble_clic(
    antes: Option<(u64, (f32, f32))>,
    ahora: u64,
    raton: (f32, f32),
    m: Marco,
) -> bool {
    antes.is_some_and(|(t, (x, y))| {
        ahora.saturating_sub(t) <= vivo::MS_DOBLE_CLIC
            && (raton.0 - x).abs().max((raton.1 - y).abs()) <= vivo::PX_DOBLE_CLIC * m.e
    })
}

/// **El doble clic acerca justo donde se pulsa** (Android 0.267, 2-dic-2026,
/// el usuario: «ni puedo hacer zoom directamente en el costado»): fuera del
/// texto (sobre el texto, el doble clic elige la palabra), por tres con el
/// punto pulsado quieto bajo el raton; acercado, vuelve al tamano. Con los
/// mismos topes que la rueda.
fn doble_clic_en(e: &mut Estado, m: Marco) {
    let antes = px(e, m);
    e.zoom = vista::aumento_del_doble_clic(e.zoom, zoom_maximo(e)).max(zoom_minimo(e, m));
    let despues = px(e, m);
    if vista::candado_de_lado(e.ajustes.sin_lado, e.zoom) {
        // Con el candado, de vuelta a su tamano: la hoja en medio, como Ctrl+0.
        e.centrada = true;
    } else {
        e.x = vista::con_foco(e.x, e.raton.0, antes, despues);
        e.centrada = false;
    }
    e.y = vista::con_foco(e.y, e.raton.1, antes, despues);
    e.zoom_cambiado = ahora_ms();
    acotar(e, m);
}

fn acercar(e: &mut Estado, muescas: f32, m: Marco) {
    let antes = px(e, m);
    e.zoom = vista::zoom_con_rueda(e.zoom, muescas, zoom_minimo(e, m), zoom_maximo(e));
    let despues = px(e, m);
    e.x = vista::con_foco(e.x, e.raton.0, antes, despues);
    e.y = vista::con_foco(e.y, e.raton.1, antes, despues);
    e.centrada = false;
    e.zoom_cambiado = ahora_ms();
    acotar(e, m);
}

fn tecla(e: &mut Estado, vk: u32, shift: bool, ctrl: bool, ruta: &Path, m: Marco) -> bool {
    let s = px(e, m);
    let linea = 40.0 * m.e / s;
    let pantalla = m.alto / s * 0.9;
    // Anotando, una letra que elige una herramienta es de la herramienta: la
    // M de la mano no pone una marca ni la G abre los ajustes.
    if e.anotando && !ctrl && lector_tinta::letra_de_herramienta(vk) {
        return true;
    }
    // Un PowerPoint pasa de diapositiva en diapositiva.
    if !e.anotando && office::tecla_de_diapositivas(e, vk, shift, ctrl, m) {
        acotar(e, m);
        return true;
    }
    match (vk, ctrl) {
        (VK_ESCAPE, _) => {
            if marcar::soltar_lo_elegido(e) {
                // La primera Esc quita lo elegido (y la marca elegida).
            } else if e.poniendo_marca || e.panel {
                e.poniendo_marca = false;
                e.panel = false;
            } else if e.voz.is_some() {
                // La primera Esc cierra la barra de escuchar.
                voz::dejar(e);
            } else if e.auto.is_some() {
                // Y la de la pagina que sube sola (el `BackHandler` del movil).
                e.auto = None;
            } else if e.anotando {
                alternar_anotar(e, ruta);
            } else if !e.en_pin {
                // En pantalla completa, Esc vuelve a pin; en pin, cierra.
                e.pedir_pantalla_completa = true;
            } else {
                return false;
            }
        }
        // F11, pantalla completa y vuelta, como en cualquier programa.
        (0x7A, _) => e.pedir_pantalla_completa = true,
        (VK_DOWN, false) => e.y += linea,
        (VK_UP, false) => e.y -= linea,
        (VK_NEXT, _) => e.y += pantalla,
        (VK_PRIOR, _) => e.y -= pantalla,
        (VK_ESPACIO, false) => e.y += if shift { -pantalla } else { pantalla },
        (VK_HOME, _) => e.y = -AIRE,
        // Fin: la ultima hoja acabando en el borde de abajo (sin iman, el tope
        // ya no la pone ahi: dejaria la ventana casi en blanco).
        (VK_END, _) => e.y = (e.hojas.total + AIRE - m.alto / s).max(-AIRE),
        (VK_LEFT, false) => lado(e, -60.0 * m.e, m),
        (VK_RIGHT, false) => lado(e, 60.0 * m.e, m),
        (VK_0, true) => {
            e.raton = (m.ancho / 2.0, m.alto / 2.0);
            let antes = px(e, m);
            e.zoom = 1.0;
            // Ctrl+0: el aumento de siempre y la hoja otra vez en medio.
            e.centrada = true;
            let despues = px(e, m);
            e.y = vista::con_foco(e.y, e.raton.1, antes, despues);
            e.zoom_cambiado = ahora_ms();
        }
        (VK_MAS | VK_MAS_NUM, _) => {
            e.raton = (m.ancho / 2.0, m.alto / 2.0);
            acercar(e, 1.0, m);
        }
        (VK_MENOS | VK_MENOS_NUM, _) => {
            e.raton = (m.ancho / 2.0, m.alto / 2.0);
            acercar(e, -1.0, m);
        }
        (VK_CORCHETE_ABRE, true) => alternar_espacio(e, vista::ESPACIO_IZQUIERDA, ruta),
        (VK_CORCHETE_CIERRA, true) => alternar_espacio(e, vista::ESPACIO_DERECHA, ruta),
        (VK_Z, true) => {
            if shift {
                rehacer(e);
            } else {
                deshacer(e);
            }
        }
        (VK_Y, true) => rehacer(e),
        (VK_S, true) => guardar_capas(e, ruta),
        (VK_M, _) => {
            e.poniendo_marca = !e.poniendo_marca;
            e.panel = false;
        }
        (VK_A, false) => alternar_anotar(e, ruta),
        (VK_D, false) => alternar_auto(e, ruta),
        (VK_G, false) => e.panel = true,
        // N: las hojas en negativo y vuelta, como en los pines.
        (VK_N, false) => e.en_negativo = !e.en_negativo,
        (v, true) if (0x31..=0x39).contains(&v) => ir_a_la_marca(e, (v - 0x31) as usize),
        _ => e.pastilla_hasta = ahora_ms() + MS_DE_LA_PASTILLA,
    }
    acotar(e, m);
    true
}

fn caracter(e: &mut Estado, c: char, ruta: &Path) {
    if e.poniendo_marca {
        if let Some(i) = lector::emoji_de_cifra(c) {
            poner_marca(e, i, ruta);
        }
    }
    // Anotando, las cifras son de la tinta (el grosor, como en el lienzo) y
    // ya las atendio ella en el bucle.
}

// ---------------------------------------------------------------------------
// La pagina que sube sola (`LectorPdfActivity`, v0.92) y «Ver como texto»

/// Abre o cierra la barra de la pagina que sube sola. Las palabras salen
/// del texto de las hojas, que se pide a su hilo si aun no estaba.
fn alternar_auto(e: &mut Estado, ruta: &Path) {
    if e.auto.take().is_some() || e.hojas.cuantas() == 0 {
        return;
    }
    voz::dejar(e);
    voz::pedir_el_texto(e, ruta);
    e.auto = Some(pindesk_docs::auto_desplazar::Marcha::nueva(
        lector::ppm_guardadas(&e.ubicacion),
    ));
}

/// **Las palabras del documento** (`PdfAHtml.contarPalabras`): las del
/// texto de sus hojas; un escaneo (o un PDF que no se lee) cuenta
/// `POR_HOJA_SI_NO_HAY` por hoja, lo de una pagina corriente. Nada mientras
/// el texto no ha llegado.
fn palabras_de(texto: Option<&TextoPdf>, hojas: usize) -> Option<usize> {
    let cuenta = match texto? {
        Ok(paginas) => paginas
            .iter()
            .map(|p| pindesk_docs::auto_desplazar::contar_palabras(&p.texto))
            .sum(),
        Err(_) => 0,
    };
    Some(if cuenta > 0 {
        cuenta
    } else {
        hojas * pindesk_docs::pdf_a_texto::POR_HOJA_SI_NO_HAY
    })
}

/// Si la pagina esta subiendo ahora (para despertar a sesenta por segundo).
fn subiendo(e: &Estado) -> bool {
    e.auto.as_ref().is_some_and(|a| a.en_marcha) && !e.anotando && e.voz.is_none()
}

/// **Una vuelta del bucle**: baja lo que toque, en pixeles enteros de
/// pantalla; la velocidad sale del alto de todas las hojas y de sus
/// palabras. La rueda puede mover la vista entre medias; al final se para.
fn subir_sola(e: &mut Estado, m: Marco) -> bool {
    if e.auto.is_none() {
        return false;
    }
    let mut cambio = false;
    if e.palabras.is_none() {
        e.palabras = palabras_de(e.hallar.texto.as_ref(), e.hojas.cuantas());
        cambio = e.palabras.is_some();
    }
    let quieta = e.anotando || e.voz.is_some() || e.palabras.is_none();
    let s = px(e, m);
    let (palabras, alto) = (e.palabras.unwrap_or(0), e.hojas.total);
    let Some(a) = e.auto.as_mut() else {
        return cambio;
    };
    let v = pindesk_docs::auto_desplazar::pixeles_por_segundo(a.ppm, palabras, alto) * s;
    let n = a.paso(ahora_ms(), v, quieta);
    if n <= 0 {
        return cambio;
    }
    let antes = e.y;
    e.y += n as f32 / s;
    acotar(e, m);
    if e.y <= antes + 1e-4
        && let Some(a) = e.auto.as_mut()
    {
        a.al_final();
    }
    true
}

/// Un boton de la barra; la velocidad nueva se recuerda en este equipo.
fn boton_de_auto(e: &mut Estado, b: lector::BotonAuto) {
    let Some(a) = e.auto.as_mut() else {
        return;
    };
    match b {
        lector::BotonAuto::Menos | lector::BotonAuto::Mas => {
            a.cambiar(if b == lector::BotonAuto::Mas { 1 } else { -1 });
            lector::guardar_ppm(&e.ubicacion, a.ppm);
        }
        lector::BotonAuto::Alternar => a.alternar(),
        lector::BotonAuto::Cerrar => e.auto = None,
    }
}

/// **«Ver como texto»** (`VisorHtmlActivity.abrirPdfComoTexto`): el PDF se
/// pasa a texto en un hilo (la segunda vez sale de la cache) y se abre en el
/// lector de Word. Un escaneo o un PDF cifrado lo dicen aqui.
fn ver_como_texto(e: &mut Estado, textos: &Catalogo, ruta: &Path) {
    if e.como_texto.is_some() || e.office.is_some() {
        return;
    }
    let (tx, rx) = mpsc::channel();
    let raiz = e.ubicacion.raiz().to_path_buf();
    let pdf = ruta.to_path_buf();
    let del_aparato = crate::leer_en_voz::idioma_de_la_app(textos);
    let hoja = textos.t("lector-hoja");
    let hwnd = e.hwnd;
    let lanzado = std::thread::Builder::new()
        .name("pdf-como-texto".into())
        .spawn(move || {
            let _ = tx.send(crate::visor::como_texto::preparar(
                &raiz,
                &pdf,
                &del_aparato,
                &hoja,
            ));
            // El bucle duerme sin plazo: que lo recoja ya.
            pindesk_shell::overlay::despertar(hwnd);
        });
    match lanzado {
        Ok(_) => {
            e.como_texto = Some(rx);
            e.aviso = Some((textos.t("lector-pasando-a-texto"), ahora_ms() + 3000));
        }
        Err(err) => tracing::warn!(?err, "sin hilo para pasar el PDF a texto"),
    }
}

/// Lo que dice el hilo de «Ver como texto»: abrir la pagina o el aviso.
fn recoger_como_texto(e: &mut Estado, textos: &Catalogo, ubicacion: &Ubicacion) -> bool {
    let Some(rx) = &e.como_texto else {
        return false;
    };
    let hecho = match rx.try_recv() {
        Ok(h) => h,
        Err(mpsc::TryRecvError::Empty) => return false,
        Err(mpsc::TryRecvError::Disconnected) => Err(crate::visor::como_texto::NoSale::NoSeLee),
    };
    e.como_texto = None;
    match hecho {
        Ok(pagina) => {
            e.aviso = None;
            crate::visor::lanzar(
                crate::compartir::idioma_de(ubicacion),
                ubicacion.clone(),
                &pagina,
            );
        }
        Err(n) => e.aviso = Some((textos.t(n.clave()), ahora_ms() + 5000)),
    }
    true
}

// ---------------------------------------------------------------------------
// Hacer

/// **El boton del marco o la I**: entrar o salir de poner los marcos
/// numerados. Como en el plano, poner marcos deja de anotar y de marcar.
fn alternar_marcos(e: &mut Estado, ruta: &Path) {
    e.marcos.alternar();
    if e.marcos.activo {
        e.poniendo_marca = false;
        if e.anotando {
            alternar_anotar(e, ruta);
        }
    }
}

/// Si en `q` (pixeles de la ventana) hay interfaz: un boton o el riel.
fn sobre_la_interfaz(e: &Estado, m: Marco, q: (f32, f32)) -> bool {
    (riel_a_la_vista(e, m) && riel_de(e, m).contiene(lector::punto(q.0, q.1)))
        || e.botones.iter().any(|(r, _)| lector::dentro(r, q.0, q.1))
}

/// El documento bajo el raton (unidades del lector: x de la hoja, y de
/// todas las hojas seguidas).
/// **A ese marco**: acercarse hasta que llena la ventana, centrado (lo
/// mismo que para su foto, sin fotografiar).
fn ir_al_marco(e: &mut Estado, m: Marco, i: usize) {
    let Some(marco) = e.marcos.lista.get(i).cloned() else {
        return;
    };
    let s = crate::marcos_doc::px_para_llenar(&marco, m.ancho, m.alto) as f32;
    e.zoom = zoom_para(e, m, s);
    let s = px(e, m);
    let c = marco.centro();
    e.x = c[0] as f32 - m.ancho / (2.0 * s);
    e.y = c[1] as f32 - m.alto / (2.0 * s);
    // Ir a un marco lo pone en medio de la ventana, no la hoja.
    e.centrada = false;
}

fn doc_del_raton(e: &Estado, m: Marco) -> [f64; 2] {
    let s = px(e, m);
    [(e.x + e.raton.0 / s) as f64, (e.y + e.raton.1 / s) as f64]
}

/// Las fotos de los marcos para imprimirlos en grupo (`marcos_doc`): por
/// cual va, cuando se puso a su vista y lo de antes para volver.
pub(crate) struct FotosDeMarcos {
    pub(crate) i: usize,
    pub(crate) desde: u64,
    pub(crate) antes: (f32, f32, f32),
    fotos: Vec<ImagenRgba>,
    titulo: String,
    /// Imprimiendo el documento entero: sus trozos de papel
    /// (`marcos_doc::trozos`), que se fotografian como si fueran marcos.
    trozos: Option<Vec<crate::marcos_doc::Marco>>,
}

impl FotosDeMarcos {
    /// Para empezar desde el primer marco, con la vista `antes` para volver.
    pub(crate) fn nuevas(antes: (f32, f32, f32), titulo: &str) -> FotosDeMarcos {
        FotosDeMarcos {
            i: 0,
            desde: 0,
            antes,
            fotos: Vec::new(),
            titulo: titulo.to_string(),
            trozos: None,
        }
    }

    /// Para imprimir el documento entero: los `trozos` en vez de los
    /// marcos, con las mismas fotos.
    pub(crate) fn de_trozos(
        antes: (f32, f32, f32),
        titulo: &str,
        trozos: Vec<crate::marcos_doc::Marco>,
    ) -> FotosDeMarcos {
        FotosDeMarcos {
            trozos: Some(trozos),
            ..FotosDeMarcos::nuevas(antes, titulo)
        }
    }

    /// Lo que se fotografia: los trozos o, si no, los marcos del documento.
    pub(crate) fn lista<'a>(
        &'a self,
        marcos: &'a [crate::marcos_doc::Marco],
    ) -> &'a [crate::marcos_doc::Marco] {
        self.trozos.as_deref().unwrap_or(marcos)
    }

    /// Lo pintado ya esta en la pantalla: la foto de `r` (pixeles de la
    /// ventana `hwnd`) y al siguiente marco.
    pub(crate) fn fotografiar(&mut self, hwnd: isize, r: RectF) {
        pindesk_shell::overlay::esperar_composicion();
        if let Some((_, cliente)) = pindesk_shell::overlay::area_cliente(Some(hwnd)) {
            let area = pindesk_geom::Rect {
                x: cliente.x + r.x.round() as i32,
                y: cliente.y + r.y.round() as i32,
                ancho: r.ancho.round().max(1.0) as u32,
                alto: r.alto.round().max(1.0) as u32,
            };
            match area
                .interseccion(cliente)
                .and_then(crate::marco_imprimir::foto_de_pantalla)
            {
                Some(foto) => self.fotos.push(foto),
                None => tracing::warn!(i = self.i, "marcos: sin foto del marco"),
            }
        }
        self.i += 1;
        self.desde = 0;
    }

    /// Todas juntas al dialogo de imprimir, una hoja por marco.
    pub(crate) fn imprimir(self, hwnd: isize) {
        tracing::info!(marcos = self.fotos.len(), "marcos: a imprimir en grupo");
        if let Err(err) = crate::marco_imprimir::imprimir_fotos(hwnd, self.fotos, &self.titulo) {
            tracing::warn!(?err, "marcos: no se pudo imprimir");
        }
    }
}

/// **El clic derecho en el boton del marco** (27-oct-2026, como la
/// pulsacion larga del movil): imprimir los marcos (lo de Ctrl+P) o el
/// documento entero (el PDF con lo anotado, o el Word o el PowerPoint con el
/// imprimir de siempre).
fn menu_del_marco(e: &mut Estado, ruta: &Path, textos: &Catalogo) {
    use crate::marcos_doc::{Entero, QueImprimir};
    let entero = match e.office.as_ref().map(|o| o.tipo) {
        Some(pindesk_office::Tipo::Word) => Entero::Word,
        Some(pindesk_office::Tipo::PowerPoint) => Entero::PowerPoint,
        None => Entero::Pdf,
    };
    let elegido =
        crate::marcos_doc::menu_de_imprimir(e.hwnd, textos, e.marcos.lista.len(), Some(entero));
    match elegido {
        Some(QueImprimir::Marcos) => {
            imprimir_marcos(e, ruta);
        }
        Some(QueImprimir::Entero) if e.office.is_some() => {
            office::imprimir(e, e.hwnd, ruta, textos)
        }
        Some(QueImprimir::Entero) => entero::imprimir(e, ruta, textos),
        None => {}
    }
}

/// Ctrl+P con marcos: empieza a fotografiarlos (anotando, primero se deja
/// de anotar, para que lo anotado salga sin la barra). Sin marcos, `false`.
fn imprimir_marcos(e: &mut Estado, ruta: &Path) -> bool {
    // Con contrasena no se imprime lo descifrado (Android 0.210).
    if e.marcos.lista.is_empty() || pindesk_conclave::archivos::esta(ruta) {
        return false;
    }
    if e.anotando {
        alternar_anotar(e, ruta);
    }
    e.poniendo_marca = false;
    e.fotos = Some(FotosDeMarcos::nuevas((e.x, e.y, e.zoom), &e.nombre));
    true
}

/// **Un paso de las fotos de los marcos**: se acerca al siguiente hasta
/// que llena la ventana, deja que lleguen las hojas nitidas, lo fotografia
/// y, con el ultimo, vuelve a como estaba y abre el dialogo de imprimir con
/// todas (una hoja por marco). Devuelve si hay que pintar.
fn paso_de_las_fotos(e: &mut Estado, m: Marco) -> bool {
    let Some(mut f) = e.fotos.take() else {
        return false;
    };
    let ahora = ahora_ms();
    let Some(marco) = f.lista(&e.marcos.lista).get(f.i).cloned() else {
        // Se quitaron marcos mientras tanto: lo hecho, a imprimir.
        terminar_fotos(e, f);
        return true;
    };
    if f.desde == 0 {
        let base = ancho_base(m) / vista::ANCHO_HOJA;
        let s = crate::marcos_doc::px_para_llenar(&marco, m.ancho, m.alto) as f32;
        e.zoom = (s / base).clamp(0.05, zoom_maximo(e));
        let s = px(e, m);
        let c = marco.centro();
        e.x = c[0] as f32 - m.ancho / (2.0 * s);
        e.y = c[1] as f32 - m.alto / (2.0 * s);
        // Las hojas nitidas ya, sin esperar a que el zoom se quede quieto.
        e.zoom_cambiado = 0;
        e.fotografiando = true;
        f.desde = ahora;
        e.fotos = Some(f);
        return true;
    }
    // Un Word se pinta en vectores al momento; un PDF espera sus hojas.
    let espera = if e.office.is_some() { 250 } else { 900 };
    if ahora < f.desde + espera {
        e.fotos = Some(f);
        return false;
    }
    let s = px(e, m);
    let (ex, ey) = (e.x, e.y);
    let r = crate::marcos_doc::caja_en_pantalla(marco.caja, &|q| {
        ((q[0] as f32 - ex) * s, (q[1] as f32 - ey) * s)
    });
    f.fotografiar(e.hwnd, r);
    if f.i >= f.lista(&e.marcos.lista).len() {
        terminar_fotos(e, f);
    } else {
        e.fotos = Some(f);
    }
    true
}

fn terminar_fotos(e: &mut Estado, f: FotosDeMarcos) {
    (e.x, e.y, e.zoom) = f.antes;
    e.fotografiando = false;
    e.zoom_cambiado = ahora_ms();
    f.imprimir(e.hwnd);
}

fn alternar_anotar(e: &mut Estado, ruta: &Path) {
    if e.anotando {
        e.anotando = false;
        guardar_capas(e, ruta);
    } else {
        e.anotando = true;
        e.poniendo_marca = false;
        e.panel = false;
        tomar::dejar(e);
    }
}

/// **«Ver» del aviso de «Guardado en Mias»** (Android `246201d8`): a anotar
/// con el panel de las piezas abierto en «Mias» y lo recien guardado
/// elegido. Anotar deja «Tomar».
fn ver_en_mias(e: &mut Estado, ruta: &Path, id: &str) {
    if !e.anotando {
        alternar_anotar(e, ruta);
    }
    tomar::dejar(e);
    crate::dibujo::teclas::elegir_herramienta(
        &mut e.tinta.gesto,
        pindesk_motor2d::gesto::Herramienta::Piezas,
    );
    crate::dibujo::piezas::mostrar_en_mias(id);
}

/// **Un clic en «Tomar» del riel** (`HerramientasDelRiel::al_pulsar_tomar`):
/// sin tomar, se deja de anotar (guardando lo anotado), los marcos y el
/// marcador, y se toma; tomando, se deja.
fn pulsar_tomar(e: &mut Estado, ruta: &Path) {
    use pindesk_ui::interfaz_de_los_visores::HerramientasDelRiel;
    let antes = HerramientasDelRiel {
        anotando: e.anotando,
        marcos: e.marcos.activo,
        poniendo_marca: e.poniendo_marca,
        tomando: e.tomar.activo,
    };
    let despues = antes.al_pulsar_tomar();
    if antes.anotando && !despues.anotando {
        alternar_anotar(e, ruta);
    }
    if antes.marcos && !despues.marcos {
        e.marcos.alternar();
    }
    e.poniendo_marca = despues.poniendo_marca;
    if despues.tomando != e.tomar.activo {
        tomar::alternar(e, ruta);
    }
}

/// **Al abrir, el marco a toda la tinta que aun no lo tiene** (Android
/// v0.98.5, `LaunchedEffect(cuantas) { capas.fijarLoViejo(cuantas) }`): en
/// cuanto se sabe cuantas hojas hay y lo que mide cada una, la tinta de antes
/// de v0.98 recibe el marco de los espacios de ahora, sin tocarla. Asi, si
/// luego llegan otros espacios del movil, esa tinta ya no se corre. Solo
/// escribe en un adjunto del chat (`fijar_lo_viejo` no toca lo demas).
fn al_saber_las_hojas(e: &Estado, ruta: &Path) {
    if !e.hojas.altos.is_empty() {
        e.donde
            .fijar_lo_viejo(ruta, e.ajustes.espacios, &e.hojas.altos);
    }
}

fn alternar_espacio(e: &mut Estado, lado: u8, ruta: &Path) {
    // **La tinta ya no se corre al poner un espacio** (Android v0.98.0):
    // antes de cambiarlos, la tinta de un adjunto que aun no tiene marco
    // recibe el de la regla vieja con los espacios de ahora
    // (`fijarLoViejo`), y desde ahi manda el marco. Lo abierto ya esta en
    // las unidades de la hoja y se queda como esta.
    e.donde
        .fijar_lo_viejo(ruta, e.ajustes.espacios, &e.hojas.altos);
    e.ajustes.espacios = vista::con_espacio(e.ajustes.espacios, lado);
    guardar_ajustes(e, ruta);
}

/// Una marca donde se esta leyendo: la hoja de arriba y la fraccion de ella
/// (`dondeEstoy` del movil), centrada a lo ancho.
fn poner_marca(e: &mut Estado, i: usize, ruta: &Path) {
    // La ultima de la tira es el verde: uno solo, «se leera desde aqui».
    if i == lector::VERDE_EN_LA_TIRA {
        voz::verde_aqui(e, ruta);
        return;
    }
    let s = sitio(e);
    let pagina = s.floor() as i32;
    let (x, y) = marcas::en_la_pagina(pagina, s - pagina as f64, 0.5);
    let emoji = EMOJIS.get(i).copied().unwrap_or(EMOJIS[0]);
    let antes: Vec<i64> = e.marcas.iter().map(|m| m.id).collect();
    e.marcas = marcas::con(&e.marcas, x, y, emoji, ahora_ms() as i64);
    // Y la vista de ese momento: volver a ella es volver con el mismo zoom.
    if let Some(nueva) = e.marcas.iter().find(|m| !antes.contains(&m.id)) {
        e.vistas.poner(
            &nueva.id.to_string(),
            crate::marcos_doc::zoom_a_texto(e.zoom as f64, e.x as f64, e.y as f64),
        );
    }
    e.poniendo_marca = false;
    guardar_ajustes(e, ruta);
}

/// A esa hoja y a esa altura, con la marca **arriba**: es lo que se fue a
/// ver.
fn ir_a_la_marca(e: &mut Estado, i: usize) {
    if let Some(mm) = e.marcas.get(i) {
        // Con su vista guardada, a ella entera (zoom y sitio exacto); las de
        // antes, solo a su altura.
        if let Some((z, x, y)) = e
            .vistas
            .de_marca(&mm.id.to_string())
            .and_then(crate::marcos_doc::zoom_de_texto)
        {
            e.zoom = z as f32;
            e.x = x as f32;
            e.y = y as f32;
            e.centrada = false;
            e.zoom_cambiado = ahora_ms();
        } else {
            e.y = e.hojas.y_de(mm.y);
        }
    }
}

/// Las hojas cuyo ultimo paso (o el recien deshecho, `deshecho`) es el
/// turno del asistente que tenga la hoja `i` en esa misma situacion.
fn hojas_del_turno(e: &Estado, i: usize, deshecho: bool) -> Vec<usize> {
    let esta = |c: &crate::lector_tinta::Capa| {
        c.turno
            .as_ref()
            .filter(|t| {
                if deshecho {
                    t.deshecho(&c.escena)
                } else {
                    t.arriba(&c.escena)
                }
            })
            .map(|t| t.grupo.clone())
    };
    let Some(grupo) = e.capas.get(&i).and_then(esta) else {
        return Vec::new();
    };
    let mut v: Vec<usize> = e
        .capas
        .iter()
        .filter(|(_, c)| esta(c).as_deref() == Some(grupo.as_str()))
        .map(|(k, _)| *k)
        .collect();
    v.sort_unstable();
    v
}

/// Quita de `pila` la ultima vez que sale cada hoja de `hojas`.
fn quitar_ultimas(pila: &mut Vec<usize>, hojas: &[usize]) {
    for h in hojas {
        if let Some(k) = pila.iter().rposition(|x| x == h) {
            pila.remove(k);
        }
    }
}

fn deshacer(e: &mut Estado) {
    while let Some(i) = e.hechos.pop() {
        // Lo que puso el asistente en un turno se quita entero, en todas las
        // hojas que toco, con un solo Ctrl+Z (`lector_tinta::turnos`).
        let turno = hojas_del_turno(e, i, false);
        if !turno.is_empty() {
            let otras: Vec<usize> = turno.iter().copied().filter(|k| *k != i).collect();
            quitar_ultimas(&mut e.hechos, &otras);
            for k in turno {
                if e.capas.get_mut(&k).is_some_and(|c| c.deshacer()) {
                    e.deshechos.push(k);
                }
            }
            e.ultimo_trazo = ahora_ms();
            return;
        }
        if e.capas.get_mut(&i).is_some_and(|c| c.deshacer()) {
            e.deshechos.push(i);
            e.ultimo_trazo = ahora_ms();
            return;
        }
    }
}

fn rehacer(e: &mut Estado) {
    while let Some(i) = e.deshechos.pop() {
        let turno = hojas_del_turno(e, i, true);
        if !turno.is_empty() {
            let otras: Vec<usize> = turno.iter().copied().filter(|k| *k != i).collect();
            quitar_ultimas(&mut e.deshechos, &otras);
            for k in turno {
                if e.capas.get_mut(&k).is_some_and(|c| c.rehacer()) {
                    e.hechos.push(k);
                }
            }
            e.ultimo_trazo = ahora_ms();
            return;
        }
        if e.capas.get_mut(&i).is_some_and(|c| c.rehacer()) {
            e.hechos.push(i);
            e.ultimo_trazo = ahora_ms();
            return;
        }
    }
}

#[allow(clippy::too_many_arguments)] // la accion puede tocar cualquier cosa del lector
fn hacer(
    e: &mut Estado,
    a: Accion,
    textos: &Catalogo,
    ruta: &Path,
    ubicacion: &Ubicacion,
    tx: &mpsc::Sender<Pedido>,
    m: Marco,
) {
    // **Con contrasena** (Android 0.210): no se imprime, ni se pasa a
    // texto, ni se exporta lo descifrado; el original sigue cifrado.
    if matches!(
        a,
        Accion::Imprimir | Accion::ImprimirMarcos | Accion::ComoTexto | Accion::Exportar
    ) && pindesk_conclave::archivos::esta(ruta)
    {
        e.aviso = Some((textos.t("clave-no-disponible"), ahora_ms() + 4000));
        return;
    }
    match a {
        Accion::Marcar(b) => marcar::boton(e, b, ruta, textos),
        Accion::FondoBarrita => {}
        Accion::Imprimir => {
            e.panel = false;
            if let Some(o) = e.office.as_mut() {
                o.pedir_imprimir = true;
            } else {
                // El PDF entero, como el clic derecho en el boton del marco.
                entero::imprimir(e, ruta, textos);
            }
        }
        Accion::Presentar => {
            e.panel = false;
            office::presentar(e, ubicacion, ruta, m);
        }
        Accion::ModoLectura => {
            e.panel = false;
            office::modo_lectura(e, ubicacion, ruta);
        }
        // Pulsar el nombre ya no lo cambia (19-oct-2026, el usuario: «puede
        // pasar que se cambie por accidente»).
        Accion::Renombrar => {}
        // Para toda la app; el lector se repinta en la vuelta (`lector_pin`).
        Accion::ImprimirMarcos => {
            imprimir_marcos(e, ruta);
        }
        Accion::BorrarMarcos => e.marcos.borrar(),
        Accion::Oscuro => {
            crate::oscuro::alternar();
        }
        Accion::PantallaCompleta => e.pedir_pantalla_completa = true,
        Accion::AlProyecto => al_proyecto(e, textos, ruta, ubicacion),
        Accion::Buscar(b) => {
            let h = e.hallar.caja.boton(b);
            hecho_de_buscar(e, h, ruta);
        }
        Accion::Engranaje => {
            e.panel = false;
            if let Some(a) = menu(e, textos) {
                hacer(e, a, textos, ruta, ubicacion, tx, m);
            }
        }
        Accion::Escuchar => {
            // Escuchar cierra la pagina que sube sola (`dejarDeAutoDesplazar`).
            e.auto = None;
            voz::escuchar(e, textos, ruta, m)
        }
        Accion::Voz(b) => voz::boton(e, b, ruta, m),
        Accion::AjusteVoz(crate::leer_en_voz::AjusteVoz::Microsoft) => {
            crate::leer_en_voz::alternar_microsoft(e.ubicacion.raiz());
        }
        // El menu necesita la ventana: lo saca el bucle.
        Accion::AjusteVoz(crate::leer_en_voz::AjusteVoz::ElegirVoz) => e.elegir_voz = true,
        Accion::Auto => {
            e.panel = false;
            alternar_auto(e, ruta);
        }
        Accion::AutoBoton(b) => boton_de_auto(e, b),
        Accion::ComoTexto => {
            e.panel = false;
            ver_como_texto(e, textos, ruta);
        }
        // Los mandos de abajo: en un PDF cada lado tiene un paso (esta o no).
        Accion::Lado(b) => match b {
            lector::BotonLado::Izquierda(mas) => {
                if mas != (e.ajustes.espacios & vista::ESPACIO_IZQUIERDA != 0) {
                    alternar_espacio(e, vista::ESPACIO_IZQUIERDA, ruta);
                }
            }
            lector::BotonLado::Derecha(mas) => {
                if mas != (e.ajustes.espacios & vista::ESPACIO_DERECHA != 0) {
                    alternar_espacio(e, vista::ESPACIO_DERECHA, ruta);
                }
            }
            lector::BotonLado::Candado => {
                e.ajustes.sin_lado = !e.ajustes.sin_lado;
                let clave = if e.ajustes.sin_lado {
                    "lector-sin-lado"
                } else {
                    "lector-con-lado"
                };
                e.aviso = Some((textos.t(clave), ahora_ms() + 2500));
                guardar_ajustes(e, ruta);
            }
        },
        Accion::Exportar => {
            if e.exportando {
                return;
            }
            guardar_capas(e, ruta);
            let tinta = tinta_de_todas(e, ruta);
            let base = pindesk_docs::sin_extension(&pindesk_docs::nombre(ruta));
            let destino = ubicacion
                .raiz()
                .join("exportado")
                .join(format!("{base} ({}).pdf", textos.t("lector-anotado")));
            let pedido = Pedido::Exportar {
                tinta,
                altos: e.hojas.altos.clone(),
                espacios: vista::espacios_del_pdf(e.ajustes.espacios),
                marcas: e.marcas.clone(),
                destino,
            };
            if tx.send(pedido).is_ok() {
                e.exportando = true;
                e.panel = false;
            }
        }
        // Lo anotado, a disco antes (solo las hojas tocadas): la hoja lo lee
        // de alli, en su hilo, y prepara todo lo demas alli.
        Accion::Compartir => {
            guardar_capas(e, ruta);
            e.panel = false;
            // Un PowerPoint (o lo que no es un Word): sus hojas impresas, con
            // el «Exportar» comun; se pintan en el hilo de la hoja.
            let cosa = match e.office.as_ref().map(|o| o.tipo) {
                Some(t) if t != pindesk_office::Tipo::Word => office::exportable(e, ruta),
                _ => None,
            }
            .unwrap_or_else(|| crate::compartir::Cosa::Documento(ruta.to_path_buf()));
            crate::compartir::ventana::abrir(
                crate::compartir::idioma_de(ubicacion),
                ubicacion.clone(),
                cosa,
            );
        }
        Accion::AbrirCarpeta => {
            let _ = pindesk_shell::abrir_ubicacion(&ubicacion.raiz().join("exportado"));
        }
        Accion::QuitarMarcas => {
            e.marcas.clear();
            guardar_ajustes(e, ruta);
        }
        Accion::QuitarTinta => {
            for i in 0..e.hojas.cuantas() {
                let de_aqui = e.donde.para_leer(ruta, i);
                if de_aqui.is_file() || e.capas.contains_key(&i) {
                    let (donde, espacios, alto) =
                        (&e.donde, e.ajustes.espacios, alto_de(&e.hojas, i));
                    let capa = e
                        .capas
                        .entry(i)
                        .or_insert_with(|| donde.leer_capa(ruta, i, espacios, alto));
                    capa.vaciar();
                    e.hechos.push(i);
                }
            }
            guardar_capas(e, ruta);
            e.aviso = Some((textos.t("lector-tinta-quitada"), ahora_ms() + 4000));
        }
    }
}

/// **«Al proyecto»** (`LectorPdfActivity.alProyecto`): lo anotado a disco,
/// el PDF pasa a ser un proyecto (`capas_del_pdf::al_proyecto`) y desde ese
/// momento la tinta de cada hoja es la de su hoja del proyecto, la que viaja
/// al sincronizar.
fn al_proyecto(e: &mut Estado, textos: &Catalogo, ruta: &Path, ubicacion: &Ubicacion) {
    guardar_capas(e, ruta);
    let paginas = u32::try_from(e.hojas.cuantas()).unwrap_or(0);
    // Lo anotado hasta ahora, de donde este (con el codigo del mensaje si
    // es un adjunto del chat), pasa a las hojas del proyecto nuevo.
    let donde = e.donde.clone();
    let hecho = pindesk_proyecto::capas_del_pdf::al_proyecto(
        ubicacion.raiz(),
        ruta,
        &e.nombre,
        paginas,
        ahora_ms() as i64,
        &|i| donde.para_leer(ruta, i as usize),
    );
    let aviso = match hecho {
        Ok(ficha) => {
            tracing::info!(%ficha, "PDF del lector pasado a proyecto");
            // Lo abierto se vuelve a leer de las hojas del proyecto.
            e.donde =
                crate::lector_pdf_proyecto::DondeVa::de(ubicacion.raiz(), ruta, ahora_ms() as i64);
            e.capas.clear();
            e.al_dia.olvidar();
            e.hechos.clear();
            e.deshechos.clear();
            e.tinta.olvidar_lo_calculado();
            e.panel = false;
            crate::ventana_chat::refrescar();
            textos.t("lector-al-proyecto-hecho")
        }
        Err(err) => {
            tracing::warn!(?err, "no se pudo pasar el PDF a proyecto");
            textos.t("lector-al-proyecto-fallo")
        }
    };
    e.aviso = Some((aviso, ahora_ms() + 4000));
}

/// Lo anotado en cada hoja que tiene algo, como ordenes del motor: lo que
/// ya esta abierto y lo que solo esta en disco.
fn tinta_de_todas(e: &mut Estado, ruta: &Path) -> HashMap<usize, Vec<Orden>> {
    let mut salida = HashMap::new();
    for i in 0..e.hojas.cuantas() {
        let ordenes = match e.capas.get(&i) {
            Some(c) => pintado::ordenes_de_escena(&c.escena),
            None => {
                let r = e.donde.para_leer(ruta, i);
                if !r.is_file() {
                    continue;
                }
                pintado::ordenes_de_escena(
                    &e.donde
                        .leer_capa(ruta, i, e.ajustes.espacios, alto_de(&e.hojas, i))
                        .escena,
                )
            }
        };
        if !ordenes.is_empty() {
            salida.insert(i, ordenes);
        }
    }
    salida
}

/// **Los marcadores que ya trae el PDF** (Android v0.98.2): los de su
/// indice (`/Outlines`) —un PDF exportado desde PinDesk los lleva ahi— pasan
/// al riel **la primera vez que se abre**, y solo si aun no se guardo
/// ninguno: quitados a mano, no vuelven. «⭐ Hoja 3» vuelve a ser una
/// estrella; lo que no empiece por uno de los nuestros, un 🔖. Devuelve si
/// hay algo que guardar (la marca de que ya se miro, y las marcas).
///
/// Al abrir no se espera a esto: se lee en otro hilo
/// (`adelanto::pedir_el_indice`) y llega despues de la primera hoja.
#[cfg(test)]
fn recoger_el_indice(e: &mut Estado, ruta: &Path) -> bool {
    match adelanto::pedir_el_indice(e, ruta) {
        (guardar, None) => guardar,
        (_, Some(en_camino)) => en_camino.esperar(e),
    }
}

/// Los marcadores del indice de `bytes` como marcas del lector (ver
/// [`recoger_el_indice`]), puestas a las `ahora`.
fn marcas_del_indice(bytes: &[u8], ahora: i64) -> Vec<Marca> {
    marcas_de(
        pindesk_pdf::con_anotaciones::marcadores_del_indice(bytes, marcas::MAXIMO),
        ahora,
    )
}

/// Unos marcadores del indice como marcas del lector, puestas a las `ahora`.
fn marcas_de(marcadores: Vec<pindesk_pdf::con_anotaciones::Marcador>, ahora: i64) -> Vec<Marca> {
    let mut lista = Vec::new();
    for m in marcadores {
        let emoji = EMOJIS
            .iter()
            .copied()
            .find(|x| m.titulo.starts_with(x))
            .unwrap_or(EMOJIS[0]);
        let pagina = i32::try_from(m.pagina).unwrap_or(i32::MAX);
        let (x, y) = marcas::en_la_pagina(pagina, m.alto, 0.5);
        lista = marcas::con(&lista, x, y, emoji, ahora);
    }
    lista
}

/// **Lo que llego de Lectura Veloz con el lector abierto**: el 🟢 y la
/// pagina, en memoria (al cerrar se guarda esto y no lo de antes), y la
/// vista ahi. De corrido (un Word en hojas), la fraccion del documento.
fn al_dia_de_lectura_veloz(e: &mut Estado, p: &pindesk_docs::lectura_veloz::Progreso) {
    use pindesk_docs::lectura_veloz::Destino;
    let hay_hojas = e.hojas.cuantas() > 0;
    let donde = match p.destino() {
        Destino::Hojas => p.sitio_de_hojas(),
        Destino::Corrido if hay_hojas => e.hojas.sitio(p.fraccion * e.hojas.total),
        Destino::Corrido => return,
    };
    let pagina = donde.floor().max(0.0);
    let (x, y) = marcas::en_la_pagina(pagina as i32, donde - pagina, 0.5);
    e.marcas = marcas::con_una_sola(
        &e.marcas,
        x,
        y,
        pindesk_docs::voz_alta::EMOJI_DE_VOZ,
        ahora_ms() as i64,
    );
    e.ajustes.marcas = marcas::a_texto(&e.marcas);
    e.ajustes.pagina = donde;
    if hay_hojas {
        e.y = e.hojas.y_de(donde);
    }
}

fn guardar_ajustes(e: &mut Estado, ruta: &Path) {
    e.ajustes.marcas = marcas::a_texto(&e.marcas);
    if let Err(err) = crate::anotado_del_adjunto::escribir(ruta, &e.ajustes) {
        tracing::info!(?err, "no se pudo guardar la lectura junto al PDF");
    }
}

/// El alto de la hoja `i` en unidades del lector (0 si no existe: sin alto
/// no hay marco que leer ni que escribir).
fn alto_de(hojas: &vista::Hojas, i: usize) -> f32 {
    hojas.altos.get(i).copied().unwrap_or(0.0)
}

/// Solo lo que cambio: pedir donde escribir le pone su dibujo a la hoja del
/// proyecto, y mirar una hoja no la anota. Lo que cambio tambien en el
/// disco con el lector abierto se junta, no se pisa (`al_dia`).
fn guardar_capas(e: &mut Estado, ruta: &Path) {
    al_dia::guardar(e, ruta);
}

// ---------------------------------------------------------------------------
// Buscar dentro (D9) y cambiar el nombre (D5)

/// El texto de todas las hojas, o por que no lo hay.
type TextoPdf = Result<Vec<pindesk_pdf::texto::PaginaDeTexto>, pindesk_pdf::texto::SinTexto>;

/// Lo de buscar en el PDF. El texto no se lee al abrir: solo la primera vez
/// que se pulsa Ctrl+F, y en otro hilo (medio segundo en un articulo de
/// veinte hojas medido aqui), para que leer siga siendo inmediato.
#[derive(Default)]
struct HallarPdf {
    caja: crate::buscador::Buscador,
    texto: Option<TextoPdf>,
    leyendo: Option<mpsc::Receiver<TextoPdf>>,
    /// En la siguiente vuelta, llevar la vista a la coincidencia actual.
    saltar: bool,
}

fn escribiendo(e: &Estado) -> bool {
    e.hallar.caja.abierto || e.renombre.editando.is_some()
}

/// Las teclas de las dos cajas. Devuelve si era suya y, si al cambiar el
/// nombre se movio el fichero, su ruta nueva.
fn tecla_de_las_cajas(
    e: &mut Estado,
    vk: u32,
    shift: bool,
    ctrl: bool,
    textos: &Catalogo,
    ruta: &Path,
    ubicacion: &Ubicacion,
) -> (bool, Option<PathBuf>) {
    use crate::renombrar_doc::Tecla;
    match e.renombre.tecla(vk, shift, ctrl) {
        Tecla::Consumida => return (true, None),
        Tecla::Confirmar => {
            // Lo pendiente, al nombre de ahora: si el fichero se mueve, se
            // lleva ya su tinta y su sitio.
            guardar_capas(e, ruta);
            guardar_ajustes(e, ruta);
            let hecho = e.renombre.confirmar(ubicacion.raiz(), ruta, textos);
            e.nombre = pindesk_docs::sin_extension(&e.renombre.visto);
            if let Some(t) = hecho.aviso {
                e.aviso = Some((t, ahora_ms() + 3500));
            }
            e.pastilla_hasta = ahora_ms() + MS_DE_LA_PASTILLA;
            return (true, hecho.ruta_nueva);
        }
        Tecla::NoEsMia if e.renombre.editando.is_some() => return (false, None),
        Tecla::NoEsMia => {}
    }
    let h = e.hallar.caja.tecla(vk, shift, ctrl);
    if h == crate::buscador::Hecho::NoEsMia {
        return (false, None);
    }
    hecho_de_buscar(e, h, ruta);
    (true, None)
}

fn caracter_de_las_cajas(e: &mut Estado, c: char, ruta: &Path) -> bool {
    if e.renombre.caracter(c) {
        return true;
    }
    match e.hallar.caja.caracter(c) {
        Some(h) => {
            hecho_de_buscar(e, h, ruta);
            true
        }
        None => false,
    }
}

fn hecho_de_buscar(e: &mut Estado, h: crate::buscador::Hecho, ruta: &Path) {
    use crate::buscador::Hecho;
    if matches!(h, Hecho::Abierta | Hecho::Siguiente | Hecho::Anterior) {
        voz::pedir_el_texto(e, ruta);
    }
    match h {
        Hecho::Abierta | Hecho::Escrito => rebuscar(e),
        Hecho::Siguiente | Hecho::Anterior => {
            e.hallar.caja.abierto = true;
            if e.hallar.caja.busqueda.coincidencias.is_empty() {
                rebuscar(e);
            } else if h == Hecho::Siguiente {
                e.hallar.caja.busqueda.siguiente();
            } else {
                e.hallar.caja.busqueda.anterior();
            }
            e.hallar.saltar = true;
        }
        Hecho::Cerrada | Hecho::Nada | Hecho::NoEsMia => {}
    }
}

/// Busca lo escrito en el texto de las hojas, desde la que se esta leyendo.
fn rebuscar(e: &mut Estado) {
    let Some(Ok(paginas)) = &e.hallar.texto else {
        return;
    };
    let desde = if e.hojas.cuantas() > 0 {
        e.hojas.en(e.y.max(0.0))
    } else {
        0
    };
    e.hallar
        .caja
        .busqueda
        .rehacer(paginas.iter().map(|p| p.texto.as_str()), desde);
    e.hallar.saltar = e.hallar.caja.busqueda.la_actual().is_some();
}

/// Lo que llega del hilo del texto, y el salto pendiente. `true` si hay que
/// repintar.
fn recoger_texto(e: &mut Estado, m: Marco) -> bool {
    let mut cambio = false;
    if let Some(rx) = &e.hallar.leyendo
        && let Ok(t) = rx.try_recv()
    {
        e.hallar.leyendo = None;
        e.hallar.texto = Some(t);
        rebuscar(e);
        cambio = true;
    }
    if e.hallar.saltar {
        saltar_a_la_actual(e, m);
        cambio = true;
    }
    cambio
}

/// Lo que dice la caja en vez de «n de m» mientras no hay que contar.
fn aviso_de_buscar(e: &Estado, textos: &Catalogo) -> Option<String> {
    if !e.hallar.caja.abierto {
        return None;
    }
    if e.hallar.leyendo.is_some() {
        return Some(textos.t("buscar-leyendo"));
    }
    match &e.hallar.texto {
        Some(Err(pindesk_pdf::texto::SinTexto::Cifrado)) => Some(textos.t("buscar-cifrado")),
        Some(Err(_)) => Some(textos.t("buscar-sin-texto")),
        Some(Ok(p)) if p.iter().all(|h| h.texto.trim().is_empty()) => {
            Some(textos.t("buscar-sin-texto"))
        }
        _ => None,
    }
}

/// Las cajas de una coincidencia en unidades de su hoja.
fn cajas_en_la_hoja(e: &Estado, k: pindesk_docs::buscar::Coincidencia) -> Vec<RectF> {
    let (Some(Ok(paginas)), Some(alto)) = (&e.hallar.texto, e.hojas.altos.get(k.texto)) else {
        return Vec::new();
    };
    let Some(p) = paginas.get(k.texto) else {
        return Vec::new();
    };
    p.cajas_de(k.inicio, k.largo)
        .into_iter()
        .map(|c| RectF {
            x: c[0] * vista::ANCHO_HOJA,
            y: c[1] * alto,
            ancho: (c[2] - c[0]) * vista::ANCHO_HOJA,
            alto: (c[3] - c[1]) * alto,
        })
        .collect()
}

/// Marca lo encontrado en la hoja `i`, ya con la transformada de la hoja
/// puesta. Con la caja cerrada no se marca nada.
fn marcas_de_busqueda(e: &Estado, p: &Pintor, i: usize) {
    if !e.hallar.caja.abierto {
        return;
    }
    let b = &e.hallar.caja.busqueda;
    let desde = b.coincidencias.partition_point(|k| k.texto < i);
    for (n, k) in b.coincidencias.iter().enumerate().skip(desde) {
        if k.texto != i {
            break;
        }
        let color = if Some(n) == b.actual {
            crate::buscador::MARCA_ACTUAL
        } else {
            crate::buscador::MARCA
        };
        for r in cajas_en_la_hoja(e, *k) {
            p.rellenar_redondeado(r, 2.0, color);
        }
    }
}

/// Lleva la vista a la coincidencia actual si no se ve (a un tercio de la
/// ventana); sin cajas, al menos a su hoja.
fn saltar_a_la_actual(e: &mut Estado, m: Marco) {
    e.hallar.saltar = false;
    let Some(k) = e.hallar.caja.busqueda.la_actual() else {
        return;
    };
    let Some(arriba) = e.hojas.arriba.get(k.texto).copied() else {
        return;
    };
    let s = px(e, m);
    let (ancho, alto) = (m.ancho / s, m.alto / s);
    let Some(r) = cajas_en_la_hoja(e, k).first().copied() else {
        e.y = arriba;
        return;
    };
    let y = arriba + r.y;
    let tapado = 70.0 * m.e / s;
    if y < e.y + tapado || y + r.alto > e.y + alto {
        e.y = y - alto / 3.0;
    }
    if r.x < e.x || r.x + r.ancho > e.x + ancho {
        e.x = r.x - ancho / 3.0;
        e.centrada = false;
    }
}

/// Los botones propios del lector de PDF en la barra de su pin: lo que iba
/// en la pastilla de arriba (escuchar y los ajustes).
fn botones_del_pin(e: &Estado) -> Vec<crate::lector_pin::BotonLector> {
    use crate::lector_pin::BotonLector;
    let mut v = vec![
        BotonLector {
            id: 1,
            icono: &material::RECORD_VOICE_OVER,
            encendido: e.voz.is_some(),
        },
        BotonLector {
            id: 4,
            icono: &lector::DOBLE_FLECHA_ABAJO,
            encendido: e.auto.is_some(),
        },
        // **Compartir**, a la vista como en Android (21-nov-2026).
        BotonLector {
            id: 5,
            icono: &material::IOS_SHARE,
            encendido: false,
        },
        BotonLector {
            id: 2,
            icono: &material::MORE_VERT,
            encendido: false,
        },
    ];
    // Un PowerPoint: presentar, a mano en la barra.
    if e.office
        .as_ref()
        .is_some_and(|o| o.tipo == pindesk_office::Tipo::PowerPoint)
    {
        v.insert(
            0,
            BotonLector {
                id: 3,
                icono: &material::PLAY_ARROW,
                encendido: false,
            },
        );
    }
    v
}

fn accion_del_pin(id: u8) -> Option<Accion> {
    Some(match id {
        1 => Accion::Escuchar,
        2 => Accion::Engranaje,
        3 => Accion::Presentar,
        4 => Accion::Auto,
        5 => Accion::Compartir,
        _ => return None,
    })
}

/// El nombre que lleva la barra del pin, con la hoja que se ve: «Tema 3 · 4/20».
fn nombre_del_pin(e: &Estado) -> String {
    if e.hojas.cuantas() > 0 {
        format!(
            "{} · {}/{}",
            e.nombre,
            e.hojas.en(e.y.max(0.0)) + 1,
            e.hojas.cuantas()
        )
    } else {
        e.nombre.clone()
    }
}

/// El zoom que da `s` pixeles por unidad del lector.
fn zoom_para(e: &Estado, m: Marco, s: f32) -> f32 {
    (s / (ancho_base(m) / vista::ANCHO_HOJA)).clamp(0.05, zoom_maximo(e))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    pub(super) fn marco() -> Marco {
        Marco {
            ancho: 1920.0,
            alto: 1080.0,
            e: 1.0,
            escala_por_cien: 100,
            riel_por_cien: 100,
            area: pindesk_geom::Rect {
                x: 0,
                y: 0,
                ancho: 1920,
                alto: 1080,
            },
        }
    }

    pub(super) fn estado(paginas: usize) -> Estado {
        let medidas = vec![(595.0, 842.0); paginas];
        Estado {
            nombre: "plano".into(),
            ajustes: lectura::Ajustes::default(),
            hojas: vista::Hojas::colocar(&medidas),
            medidas,
            pintadas: HashMap::new(),
            ultima_lista: Vec::new(),
            trozos: HashMap::new(),
            teselas: teselas::TeselasDelLector::nuevo(PathBuf::new(), 0),
            niveles: Default::default(),
            tinta_imagen: tinta_en_imagen::TintaDelLector::con_tope(64 << 20),
            foto_capas: pindesk_render::FotoDeCapa::nueva(),
            foto_de: Default::default(),
            visto: 0,
            fallidos: Default::default(),
            paso: (0, 0),
            pasando_hasta: 0,
            elegir: Default::default(),
            vivo: Default::default(),
            marcar: Default::default(),
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
            zoom_cambiado: 0,
            marcas: Vec::new(),
            capas: HashMap::new(),
            al_dia: Default::default(),
            donde: crate::lector_pdf_proyecto::DondeVa::solo_leer(Path::new("plano.pdf")),
            hechos: Vec::new(),
            deshechos: Vec::new(),
            anotando: false,
            tinta: Tinta::nueva(),
            tomar: tomar::Tomar::default(),
            cambio_en: None,
            ultimo_trazo: 0,
            arrastre: None,
            lateral: None,
            centrada: true,
            pastilla_hasta: 0,
            clic_suelto: None,
            hwnd: 0,
            marcos: Default::default(),
            vistas: Default::default(),
            fotos: None,
            fotografiando: false,
            panel: false,
            poniendo_marca: false,
            en_negativo: false,
            oscuro: false,
            encima: DestinoRiel::Fuera,
            aviso: None,
            botones: Vec::new(),
            raton: (0.0, 0.0),
            error: None,
            exportando: false,
            hallar: HallarPdf::default(),
            renombre: Default::default(),
            voz: None,
            escuchar_al_llegar: false,
            elegir_voz: false,
            engancharse: false,
            en_pin: false,
            barra_del_pin: false,
            al_mover: Default::default(),
            apartadas: false,
            pedir_pantalla_completa: false,
            office: None,
            auto: None,
            palabras: None,
            ubicacion: Ubicacion::Portable {
                raiz: std::env::temp_dir()
                    .join(format!("pixpin-lector-pdf-prueba-{}", std::process::id())),
            },
            como_texto: None,
        }
    }

    #[test]
    fn un_pdf_se_acerca_veinticuatro_veces_y_un_plano_mayor_que_un_a1_mas() {
        // Un A4 y un A1 (2384 pt de ancho, el del usuario): veinticuatro.
        let a4 = zoom_maximo_para(&[(595.0, 842.0)]);
        let a1 = zoom_maximo_para(&[(2384.0, 1684.0)]);
        assert_eq!(a4, vista::ZOOM_MAXIMO_PDF);
        assert!((a1 - vista::ZOOM_MAXIMO_PDF).abs() < 0.1, "{a1}");
        // Un A0 (3370 pt) llega al mismo detalle que un A1: seis por A4.
        let a0 = zoom_maximo_para(&[(3370.0, 2384.0)]);
        assert!((a0 - 6.0 * 3370.0 / 595.0).abs() < 1e-3, "{a0}");
        // Caso negativo: una hoja pequena, o un PDF sin medidas aun, no baja
        // del veinticuatro, y un rollo enorme no se dispara.
        assert_eq!(zoom_maximo_para(&[(300.0, 400.0)]), vista::ZOOM_MAXIMO_PDF);
        assert_eq!(zoom_maximo_para(&[]), vista::ZOOM_MAXIMO_PDF);
        assert_eq!(zoom_maximo_para(&[(20_000.0, 1000.0)]), 48.0);
    }

    #[test]
    fn el_doble_clic_acerca_donde_se_pulsa_y_el_candado_solo_sujeta_a_su_tamano() {
        let m = marco();
        let mut e = estado(3);
        acotar(&mut e, m);
        // Dos clics seguidos en el mismo sitio son doble; lejos o tarde, no.
        let doble = |t, r| es_doble_clic(Some((1000, (300.0, 200.0))), t, r, m);
        assert!(doble(1300, (302.0, 201.0)));
        assert!(!doble(1300, (330.0, 200.0)));
        assert!(!doble(1700, (300.0, 200.0)));
        assert!(!es_doble_clic(None, 1000, (300.0, 200.0), m));
        // El punto del documento bajo el raton se queda quieto al acercar.
        e.raton = (700.0, 400.0);
        let bajo = |e: &Estado| {
            let s = px(e, m);
            (e.x + e.raton.0 / s, e.y + e.raton.1 / s)
        };
        let antes = bajo(&e);
        doble_clic_en(&mut e, m);
        assert!((e.zoom - 3.0).abs() < 1e-4, "{}", e.zoom);
        let despues = bajo(&e);
        assert!((antes.0 - despues.0).abs() < 0.5 && (antes.1 - despues.1).abs() < 0.5);
        // Acercado, el candado ya no sujeta: se arrastra de lado.
        e.ajustes.sin_lado = true;
        let x = e.x;
        lado(&mut e, 200.0, m);
        assert!(e.x != x, "acercado se mueve de lado con el candado");
        // Otro doble clic vuelve al tamano y, con el candado, a medio.
        doble_clic_en(&mut e, m);
        assert_eq!(e.zoom, 1.0);
        assert!(e.centrada);
        // Caso negativo: a su tamano el candado sujeta.
        let x = e.x;
        lado(&mut e, 200.0, m);
        assert_eq!(e.x, x);
    }

    #[test]
    fn muy_de_cerca_el_trozo_nitido_pasa_del_ancho_de_windows_sin_pesar_mas() {
        // Un A1 a su tope en una pantalla de 4K al 200 %: la hoja dibujada
        // mediria unos 48 000 pixeles de ancho. El trozo se pide a ese ancho
        // (nitido, no estirado de 16 384), pero solo mide lo que se ve.
        let deseado = escalon_del_ancho(2000.0 * 24.0);
        assert!(deseado > pindesk_pdf::ANCHO_MAXIMO, "{deseado}");
        let p = 1684.0 / 2384.0;
        let t = cola::trozo_para(0, deseado, p, [0.5, 0.5, 0.58, 0.545]).unwrap();
        let (_, w, h) = cola::trozo_en_fracciones(t, p).unwrap();
        assert!(w <= pindesk_pdf::ANCHO_MAXIMO && h <= pindesk_pdf::ANCHO_MAXIMO);
        assert!(w < 5000 && h < 3000, "{w}x{h}");
        // Caso negativo: no se dispara mas alla del tope virtual.
        assert_eq!(escalon_del_ancho(1e9), ANCHO_VIRTUAL_MAXIMO);
    }

    // ---- La pagina que sube sola y «Ver como texto» ----

    #[test]
    fn la_pagina_sube_sola_hasta_el_final_y_se_para() {
        let mut e = estado(3);
        let m = marco();
        acotar(&mut e, m);
        e.auto = Some(pindesk_docs::auto_desplazar::Marcha::nueva(700));
        // Sin texto aun: no corre, la barra dice «Contando…».
        assert!(!subir_sola(&mut e, m));
        e.hallar.texto = Some(Ok(vec![pagina_con("tres palabras aqui", 0.1); 3]));
        // Al llegar el texto se cuentan: 9 palabras, una velocidad enorme.
        subir_sola(&mut e, m);
        assert_eq!(e.palabras, Some(9));
        let y0 = e.y;
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(subir_sola(&mut e, m), "baja");
        assert!(e.y > y0);
        // Hasta el final, y ahi se para sola.
        for _ in 0..400 {
            std::thread::sleep(std::time::Duration::from_millis(2));
            subir_sola(&mut e, m);
            if !e.auto.as_ref().unwrap().en_marcha {
                break;
            }
        }
        assert!(!e.auto.as_ref().unwrap().en_marcha, "al final se para");
        // Anotando no corre (caso negativo).
        let mut a = estado(3);
        acotar(&mut a, m);
        a.auto = Some(pindesk_docs::auto_desplazar::Marcha::nueva(700));
        a.palabras = Some(9);
        a.anotando = true;
        let y = a.y;
        subir_sola(&mut a, m);
        std::thread::sleep(std::time::Duration::from_millis(30));
        assert!(!subir_sola(&mut a, m));
        assert_eq!(a.y, y);
    }

    #[test]
    fn un_escaneo_cuenta_lo_de_una_pagina_corriente_por_hoja() {
        let vacias = Ok(vec![pagina_con("", 0.1); 4]);
        assert_eq!(
            palabras_de(Some(&vacias), 4),
            Some(4 * pindesk_docs::pdf_a_texto::POR_HOJA_SI_NO_HAY)
        );
        let cifrado = Err(pindesk_pdf::texto::SinTexto::Cifrado);
        assert_eq!(palabras_de(Some(&cifrado), 2), Some(500));
        assert_eq!(palabras_de(None, 2), None);
        let con = Ok(vec![pagina_con("uno dos", 0.1), pagina_con("tres", 0.1)]);
        assert_eq!(palabras_de(Some(&con), 2), Some(3));
    }

    #[test]
    fn lectura_veloz_ya_no_esta_en_el_menu_pero_lo_que_llega_mueve_el_verde() {
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut e = estado(5);
        // Se abre desde el menu del mensaje del chat (29-oct-2026).
        let lv = crate::lectura_veloz::rotulo(&textos, None);
        assert!(!filas_del_panel(&e, &textos).iter().any(|(t, _)| *t == lv));
        e.marcas = marcas::de_texto("1:0.5:0.2:⭐|2:0.5:1.5:🟢");
        let campos = [
            ("doc", "uid-1"),
            ("ruta", r"C:\x\plano.pdf"),
            ("tipo", "pdf"),
            ("pagina", "3"),
            ("frac", "0.5"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
        let p = pindesk_docs::lectura_veloz::Progreso::de_campos(&campos).unwrap();
        al_dia_de_lectura_veloz(&mut e, &p);
        let verdes: Vec<_> = e.marcas.iter().filter(|m| m.emoji == "🟢").collect();
        assert_eq!(verdes.len(), 1);
        assert_eq!(verdes[0].y, 3.5);
        assert!(e.marcas.iter().any(|m| m.emoji == "⭐"));
        assert_eq!(e.ajustes.pagina, 3.5);
        // La vista, en la mitad de la cuarta hoja.
        assert!(
            (e.hojas.sitio(e.y) - 3.5).abs() < 1e-3,
            "{}",
            e.hojas.sitio(e.y)
        );
        assert_eq!(e.ajustes.marcas, marcas::a_texto(&e.marcas));
    }

    #[test]
    fn ver_como_texto_se_ofrece_en_un_pdf_y_un_escaneo_lo_dice() {
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut e = estado(1);
        assert!(
            filas_del_panel(&e, &textos)
                .iter()
                .any(|(_, a)| *a == Accion::ComoTexto)
        );
        // Lo que ya tiene su boton en la barra no se repite en el «⋮»; lo
        // que solo estaba en el clic derecho (el PDF entero), si.
        assert!(
            filas_del_panel(&e, &textos)
                .iter()
                .any(|(_, a)| *a == Accion::Imprimir)
        );
        assert!(
            botones_del_pin(&e)
                .iter()
                .any(|b| accion_del_pin(b.id) == Some(Accion::Compartir))
        );
        for repetida in [
            Accion::Auto,
            Accion::Escuchar,
            Accion::Exportar,
            Accion::Compartir,
        ] {
            assert!(
                !filas_del_panel(&e, &textos)
                    .iter()
                    .any(|(_, a)| *a == repetida),
                "{repetida:?}"
            );
        }
        // Un PDF que es una foto: el hilo contesta y el lector lo avisa.
        let dir =
            std::env::temp_dir().join(format!("pixpin-como-texto-lector-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let foto = dir.join("foto.pdf");
        std::fs::write(&foto, b"%PDF-1.4\n1 0 obj << /Type /Catalog /Pages 2 0 R >> endobj\n2 0 obj << /Type /Pages /Kids [3 0 R] /Count 1 >> endobj\n3 0 obj << /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >> endobj\ntrailer << /Root 1 0 R >>\n%%EOF\n").unwrap();
        e.ubicacion = Ubicacion::Portable {
            raiz: dir.join("raiz"),
        };
        ver_como_texto(&mut e, &textos, &foto);
        assert_eq!(
            e.aviso.as_ref().map(|a| a.0.clone()),
            Some(textos.t("lector-pasando-a-texto"))
        );
        let u = e.ubicacion.clone();
        let mut llego = false;
        for _ in 0..200 {
            if recoger_como_texto(&mut e, &textos, &u) {
                llego = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(llego);
        assert_eq!(
            e.aviso.as_ref().map(|a| a.0.clone()),
            Some(textos.t("lector-texto-escaneo"))
        );
        assert!(e.como_texto.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn pagina_con(texto: &str, v: f32) -> pindesk_pdf::texto::PaginaDeTexto {
        let n = texto.chars().count();
        pindesk_pdf::texto::PaginaDeTexto {
            texto: texto.into(),
            cajas: (0..n)
                .map(|i| Some([0.1 + i as f32 * 0.01, v, 0.11 + i as f32 * 0.01, v + 0.02]))
                .collect(),
        }
    }

    #[test]
    fn buscar_en_el_pdf_salta_a_la_hoja_y_al_renglon_de_la_palabra() {
        let mut e = estado(3);
        let m = marco();
        e.hallar.texto = Some(Ok(vec![
            pagina_con("portada", 0.1),
            pagina_con("nada", 0.1),
            pagina_con("aqui esta el Árbol", 0.5),
        ]));
        let ruta = std::path::Path::new("no-existe.pdf");
        e.hallar.caja.tecla(VK_F, false, true);
        for c in "arbol".chars() {
            assert!(caracter_de_las_cajas(&mut e, c, ruta));
        }
        assert_eq!(e.hallar.caja.busqueda.cuenta(), Some((1, 1)));
        assert!(recoger_texto(&mut e, m), "el salto pendiente pide repintar");
        // La palabra queda a la vista: por debajo de la caja de buscar y
        // dentro de la ventana.
        let y_palabra = e.hojas.arriba[2] + 0.5 * e.hojas.altos[2];
        let s = px(&e, m);
        assert!(
            y_palabra > e.y && y_palabra < e.y + m.alto / s,
            "{} {}",
            e.y,
            y_palabra
        );
        // Sin texto que buscar, la caja lo dice en vez de «sin resultados».
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        assert_eq!(aviso_de_buscar(&e, &textos), None);
        e.hallar.texto = Some(Ok(vec![pagina_con("", 0.1)]));
        assert!(aviso_de_buscar(&e, &textos).is_some());
        e.hallar.texto = Some(Err(pindesk_pdf::texto::SinTexto::Cifrado));
        assert_eq!(
            aviso_de_buscar(&e, &textos),
            Some(textos.t("buscar-cifrado"))
        );
    }

    #[test]
    fn buscar_en_el_pdf_sin_cajas_al_menos_lleva_a_la_hoja() {
        let mut e = estado(3);
        let m = marco();
        e.hallar.texto = Some(Ok(vec![
            pagina_con("uno", 0.1),
            pagina_con("dos", 0.1),
            pindesk_pdf::texto::PaginaDeTexto {
                texto: "tres".into(),
                cajas: vec![None; 4],
            },
        ]));
        e.hallar.caja.tecla(VK_F, false, true);
        for c in "tres".chars() {
            caracter_de_las_cajas(&mut e, c, std::path::Path::new("x.pdf"));
        }
        recoger_texto(&mut e, m);
        assert_eq!(e.y, e.hojas.arriba[2]);
    }

    #[test]
    fn el_lector_de_pdf_solo_se_ofrece_para_pdf() {
        assert!(se_abre("plano.PDF"));
        assert!(se_abre("a.pdf"));
        assert!(!se_abre("a.docx"));
        assert!(!se_abre("pdf"));
    }

    #[test]
    fn los_word_y_powerpoint_de_ahora_van_al_lector_con_sus_paginas() {
        for si in [
            "tesis.docx",
            "a.DOCM",
            "plantilla.dotx",
            "b.dotm",
            "charla.pptx",
            "c.pptm",
            "d.ppsx",
            "e.potx",
        ] {
            assert!(se_abre_office(si), "{si}");
            // Tocar la burbuja o abrir con PinDesk los lleva a su lector.
            assert!(crate::lector::se_lee_al_tocar(si), "{si}");
            assert!(crate::lector::tiene_lector(si), "{si}");
        }
        // Caso negativo: los de antes (no son un ZIP), un PDF y una hoja de
        // calculo van por su camino.
        for no in ["viejo.doc", "viejo.ppt", "a.pdf", "b.xlsx", "docx"] {
            assert!(!se_abre_office(no), "{no}");
        }
    }

    #[test]
    fn en_un_powerpoint_avpag_lleva_a_la_siguiente_diapositiva_centrada() {
        let mut e = estado(3);
        // Diapositivas apaisadas: caben enteras en la ventana.
        e.medidas = vec![(960.0, 540.0); 3];
        e.hojas = vista::Hojas::colocar(&e.medidas);
        let m = marco();
        office::ir_a(&mut e, 0, m);
        assert_eq!(office::la_de_ahora(&e, m), 0);
        office::ir_a(&mut e, 2, m);
        assert_eq!(office::la_de_ahora(&e, m), 2);
        // Centrada: tanto aire arriba como abajo.
        let s = px(&e, m);
        let arriba = (e.hojas.arriba[2] - e.y) * s;
        let abajo = m.alto - arriba - e.hojas.altos[2] * s;
        assert!((arriba - abajo).abs() < 1.0, "{arriba} {abajo}");
        // Caso negativo: sin documento de PowerPoint las teclas no son suyas.
        assert!(!office::tecla_de_diapositivas(
            &mut e, VK_NEXT, false, false, m
        ));
    }

    #[test]
    fn al_proyecto_se_ofrece_solo_si_el_pdf_no_es_ya_de_uno() {
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let tiene = |e: &Estado| {
            filas_del_panel(e, &textos)
                .iter()
                .any(|(_, a)| matches!(a, Accion::AlProyecto))
        };
        let mut e = estado(3);
        assert!(tiene(&e), "un PDF suelto puede pasar a proyecto");
        // Caso negativo: el documento de un proyecto ya lo es.
        let raiz =
            std::env::temp_dir().join(format!("pixpin-lector-al-proyecto-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let pdf = raiz.join("fuera/plano.pdf");
        std::fs::create_dir_all(pdf.parent().unwrap()).unwrap();
        std::fs::write(&pdf, b"%PDF-1.4").unwrap();
        pindesk_proyecto::capas_del_pdf::al_proyecto(&raiz, &pdf, "plano", 3, 1, &|_| {
            raiz.join("no")
        })
        .unwrap();
        let doc = std::fs::read_dir(raiz.join("proyectos"))
            .unwrap()
            .flatten()
            .map(|d| d.path().join("archivos/doc-1.pdf"))
            .find(|p| p.is_file())
            .unwrap();
        e.donde = crate::lector_pdf_proyecto::DondeVa::de(&raiz, &doc, 2);
        assert!(!tiene(&e));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn la_hoja_se_centra_en_un_monitor_apaisado() {
        let mut e = estado(3);
        let m = marco();
        acotar(&mut e, m);
        let s = px(&e, m);
        let izquierda_en_pantalla = -e.x * s;
        let derecha_en_pantalla = (vista::ANCHO_HOJA - e.x) * s;
        assert!((izquierda_en_pantalla - (m.ancho - derecha_en_pantalla)).abs() < 1.0);
        assert!(
            (derecha_en_pantalla - izquierda_en_pantalla - 1000.0).abs() < 1.0,
            "a aumento 1 la hoja mide 1000 px"
        );
    }

    /// Fin lleva la ultima hoja al borde de abajo: con la vista libre el tope
    /// ya no la deja ahi solo (se quedaria la ventana casi en blanco).
    #[test]
    fn fin_deja_la_ultima_hoja_abajo_y_no_la_ventana_en_blanco() {
        let mut e = estado(3);
        let m = marco();
        acotar(&mut e, m);
        tecla(&mut e, VK_END, false, false, Path::new("x.pdf"), m);
        acotar(&mut e, m);
        let s = px(&e, m);
        let abajo = e.y + m.alto / s;
        assert!((abajo - (e.hojas.total + AIRE)).abs() < 0.01, "{abajo}");
        // Caso negativo: Inicio vuelve arriba del todo.
        tecla(&mut e, VK_HOME, false, false, Path::new("x.pdf"), m);
        acotar(&mut e, m);
        assert_eq!(e.y, -AIRE);
    }

    /// Ir a un sitio a proposito (un marco, una marca con su vista, las fotos
    /// de los marcos) no lo deshace el «centrada» de al abrir: antes, con la
    /// hoja aun sin mover, `acotar` la devolvia al medio.
    #[test]
    fn ir_a_un_sitio_no_lo_deshace_la_hoja_centrada() {
        let mut e = estado(3);
        let m = marco();
        acotar(&mut e, m);
        let centro = e.x;
        assert!(e.centrada);
        // Fotografiando un marco manda su vista; al acabar, centrada otra vez.
        e.fotografiando = true;
        e.x = centro + 200.0;
        acotar(&mut e, m);
        assert!((e.x - (centro + 200.0)).abs() < 0.01, "{} {centro}", e.x);
        e.fotografiando = false;
        e.x = centro;
        acotar(&mut e, m);
        assert!((e.x - centro).abs() < 0.01);
        // Caso negativo: sin fotos, una x suelta con la hoja centrada se
        // centra (es lo de al abrir y Ctrl+0).
        e.x = centro + 200.0;
        acotar(&mut e, m);
        assert!((e.x - centro).abs() < 0.01);
    }

    /// **Sin iman al centro** (17-nov-2026): arrastrada a un lado, la hoja
    /// se queda alli al soltar y tras el plazo del gesto, aunque quepa entera;
    /// Ctrl+0 la vuelve a centrar, y nunca se pierde del todo.
    #[test]
    fn la_hoja_se_queda_donde_se_suelta_sin_iman_al_centro() {
        let mut e = estado(3);
        let m = marco();
        acotar(&mut e, m);
        let centro = e.x;
        // Arrastrar 200 px a la derecha y soltar.
        e.raton = (500.0, 300.0);
        e.arrastre = Some(Arrastre::Mover {
            desde: e.raton,
            vista: (e.x, e.y),
            movido: false,
        });
        e.lateral = Some((e.x, 0));
        e.raton = (700.0, 340.0);
        mover_raton(&mut e, m);
        soltar(&mut e, m);
        fin_de_lateral(&mut e, m);
        acotar(&mut e, m);
        let s = px(&e, m);
        assert!(
            (e.x - (centro - 200.0 / s)).abs() < 0.01,
            "{} {centro}",
            e.x
        );
        // Acercar con la rueda tampoco la recoloca en medio.
        let x = e.x;
        e.raton = (m.ancho / 2.0, m.alto / 2.0);
        acercar(&mut e, 0.0, m);
        assert!((e.x - x).abs() < 0.01);
        // Caso negativo: no se puede echar fuera del todo.
        e.x = 1e6;
        acotar(&mut e, m);
        let s = px(&e, m);
        assert!(
            (vista::ANCHO_HOJA - e.x) * s >= 0.19 * m.ancho,
            "algo de la hoja a la vista"
        );
        // Ctrl+0: centrada otra vez.
        tecla(&mut e, VK_0, false, true, Path::new("x.pdf"), m);
        acotar(&mut e, m);
        let s = px(&e, m);
        let izq = -e.x * s;
        let der = (vista::ANCHO_HOJA - e.x) * s;
        assert!((izq - (m.ancho - der)).abs() < 1.0);
    }

    #[test]
    fn con_los_dos_espacios_se_aleja_hasta_ver_la_hoja_y_sus_margenes() {
        let mut e = estado(3);
        let m = Marco {
            ancho: 1280.0,
            ..marco()
        };
        e.ajustes.espacios = 3;
        e.zoom = 0.01;
        acotar(&mut e, m);
        let s = px(&e, m);
        let ancho_total = (vista::ANCHO_HOJA + 2.0 * 1050.0) * s;
        assert!(ancho_total <= m.ancho + 1.0, "cabe todo: {ancho_total}");
        assert!(e.zoom >= vista::ZOOM_MINIMO);
    }

    #[test]
    fn la_marca_se_pone_en_la_hoja_de_arriba_y_devuelve_alli() {
        let dir = std::env::temp_dir().join("pixpin-lector-pdf-marca");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("plano.pdf");
        let mut e = estado(5);
        e.y = e.hojas.arriba[2] + e.hojas.altos[2] * 0.25;
        poner_marca(&mut e, 0, &ruta);
        assert_eq!(e.marcas.len(), 1);
        assert_eq!(marcas::pagina_de(&e.marcas[0]), 2);
        assert!((marcas::alto_en_la_pagina(&e.marcas[0]) - 0.25).abs() < 0.01);
        let guardado = lectura::leer(&ruta);
        // Se guarda la linea del movil (centesimas), no el numero entero.
        assert_eq!(guardado.marcas, marcas::a_texto(&e.marcas));
        assert_eq!(
            marcas::pagina_de(&marcas::de_texto(&guardado.marcas)[0]),
            2,
            "y vuelve a la misma hoja"
        );
        e.y = 0.0;
        ir_a_la_marca(&mut e, 0);
        assert!((e.y - (e.hojas.arriba[2] + e.hojas.altos[2] * 0.25)).abs() < 2.0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_trazo_cae_en_la_hoja_que_hay_bajo_el_raton_y_en_sus_unidades() {
        let mut e = estado(3);
        let m = marco();
        acotar(&mut e, m);
        e.y = e.hojas.arriba[1] - 10.0;
        let s = px(&e, m);
        // A la mitad de la hoja a lo ancho, 100 unidades por debajo de su
        // borde de arriba.
        e.raton = ((700.0 - e.x) * s, 110.0 * s);
        let (i, q) = en_la_hoja(&e, m).unwrap();
        assert_eq!(i, 1);
        assert!(
            (q.x - 700.0).abs() < 0.5 && (q.y - 100.0).abs() < 0.5,
            "{q:?}"
        );
    }

    #[test]
    fn deshacer_va_a_la_hoja_del_ultimo_trazo() {
        let mut e = estado(3);
        for i in [0usize, 2] {
            let c = e.capas.entry(i).or_default();
            e.tinta
                .trazar(c, &[Punto2::nuevo(10.0, 10.0), Punto2::nuevo(50.0, 50.0)]);
            e.hechos.push(i);
        }
        deshacer(&mut e);
        assert!(e.capas[&2].vacia(), "lo ultimo fue en la tercera hoja");
        assert!(!e.capas[&0].vacia());
        rehacer(&mut e);
        assert!(!e.capas[&2].vacia());
        let mut sin_nada = estado(1);
        deshacer(&mut sin_nada);
        rehacer(&mut sin_nada);
    }

    #[test]
    fn se_pide_la_hoja_a_la_resolucion_del_aumento_y_por_escalones() {
        let mut e = estado(2);
        let m = marco();
        let a1 = ancho_para(&e, 0, m);
        assert_eq!(a1 % ESCALON, 0);
        assert!(a1 >= 1000, "la hoja se ve a 1000 px: {a1}");
        e.zoom = 4.0;
        let a4 = ancho_para(&e, 0, m);
        assert!(a4 > a1);
        let alto = e.hojas.altos[0] / vista::ANCHO_HOJA * a4 as f32;
        assert!(
            a4 as f32 * alto <= PIXELES_POR_HOJA * 1.1,
            "con el tope de pixeles"
        );
    }

    #[test]
    fn mientras_cambia_el_aumento_no_se_pide_otra_vez_lo_que_ya_esta_pintado() {
        let (tx, rx) = mpsc::channel();
        let mut e = estado(3);
        let m = marco();
        acotar(&mut e, m);
        pedir_hojas(&mut e, &tx, m);
        let Ok(Pedido::Quiero { lista, .. }) = rx.try_recv() else {
            panic!("se esperaba una lista");
        };
        assert!(!lista.is_empty());
        assert_eq!(lista[0].1.hoja(), 0, "la que se ve primero");
        // La misma lista no se vuelve a mandar.
        pedir_hojas(&mut e, &tx, m);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn los_espacios_se_guardan_por_documento() {
        let dir = std::env::temp_dir().join("pixpin-lector-pdf-espacios");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("plano.pdf");
        let mut e = estado(1);
        alternar_espacio(&mut e, vista::ESPACIO_DERECHA, &ruta);
        assert_eq!(lectura::leer(&ruta).espacios, vista::ESPACIO_DERECHA);
        assert_eq!(limites(&e), (0.0, vista::ANCHO_HOJA + 1050.0));
        alternar_espacio(&mut e, vista::ESPACIO_DERECHA, &ruta);
        assert_eq!(lectura::leer(&ruta).espacios, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Un PDF de verdad de dos hojas con dos marcadores en su indice, como
    /// lo exporta PinDesk.
    fn pdf_con_indice() -> Vec<u8> {
        let img = pindesk_codec::ImagenRgba {
            ancho: 20,
            alto: 30,
            pixeles: [250, 250, 250, 255].repeat(600),
        };
        let base = pindesk_pdf::union::de_imagenes(&[img.clone(), img]).unwrap();
        let nada = |_: usize| None;
        let sin = |_: u64| None;
        let marcadores = [
            pindesk_pdf::con_anotaciones::Marcador {
                titulo: "⭐ Hoja 1".into(),
                pagina: 0,
                alto: 0.25,
            },
            pindesk_pdf::con_anotaciones::Marcador {
                titulo: "Capitulo 2".into(),
                pagina: 1,
                alto: 0.0,
            },
        ];
        let a = pindesk_pdf::con_anotaciones::Anotaciones {
            tinta: &nada,
            izquierda: 0.0,
            derecha: 0.0,
            marcadores: &marcadores,
            imagenes: &sin,
            letra: None,
        };
        pindesk_pdf::con_anotaciones::hacer(&base, &a).unwrap()
    }

    /// **Los marcadores vuelven** (Android v0.98.2): un PDF exportado desde
    /// PinDesk trae los suyos en el indice y el lector los recoge la primera
    /// vez que lo abre, con su emoticono; los de otro programa, con 🔖.
    #[test]
    fn la_primera_vez_el_lector_recoge_los_marcadores_del_indice_y_no_mas() {
        let dir = std::env::temp_dir().join(format!("pixpin-lector-indice-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pdf = dir.join("exportado.pdf");
        std::fs::write(&pdf, pdf_con_indice()).unwrap();
        let mut e = estado(2);
        assert!(recoger_el_indice(&mut e, &pdf));
        let resumen: Vec<(u32, &str)> = e
            .marcas
            .iter()
            .map(|m| (marcas::pagina_de(m), m.emoji.as_str()))
            .collect();
        assert_eq!(resumen, vec![(0, "⭐"), (1, "🔖")]);
        assert!((marcas::alto_en_la_pagina(&e.marcas[0]) - 0.25).abs() < 1e-3);
        assert!(e.ajustes.indice);
        // Quitadas a mano, no vuelven: ya se miro.
        e.marcas.clear();
        assert!(!recoger_el_indice(&mut e, &pdf));
        assert!(e.marcas.is_empty());
        // Caso negativo: con marcas propias no se mira el indice.
        let mut con = estado(2);
        con.marcas = marcas::con(&[], 0.5, 1.5, "❗", 1);
        assert!(recoger_el_indice(&mut con, &pdf));
        assert_eq!(con.marcas.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **Poner o quitar un espacio ya no mueve la tinta** (Android v0.98.0):
    /// la de antes, sin marco, recibe el suyo con los espacios de antes de
    /// cambiarlos y se queda donde estaba; el fichero no se toca. En un PDF
    /// suelto (caso negativo) no se escribe nada.
    /// **Al abrir, la tinta sin marco recibe el suyo** (Android v0.98.5,
    /// `fijarLoViejo` en cuanto se saben las hojas): si luego llegan otros
    /// espacios (del movil, por la sincronizacion), ya no se corre. Sin
    /// fijarlo al abrir (caso negativo), los espacios nuevos la mueven.
    #[test]
    fn al_abrir_un_adjunto_su_tinta_sin_marco_recibe_el_suyo_y_no_se_corre() {
        let preparar = |etiqueta: &str| {
            let r = crate::anotado_del_adjunto::pruebas::raiz(etiqueta);
            let pdf =
                crate::anotado_del_adjunto::pruebas::con_adjunto(&r, "tesis.pdf", b"%PDF-1.4");
            let mut e = estado(1);
            e.donde = crate::lector_pdf_proyecto::DondeVa::de(&r, &pdf, 1);
            let h = e.donde.para_escribir(&pdf, 0);
            std::fs::create_dir_all(h.parent().unwrap()).unwrap();
            std::fs::write(&h, r#"{"elements":[{"id":"jDNyxAFkaxm2qZ-KsluKG","type":"freedraw","x":-800,"y":1000,"width":250,"height":0,"strokeWidth":1,"points":[{"x":0.0,"y":0.0},{"x":250.0,"y":0.0}]}]}"#).unwrap();
            (r, pdf, e)
        };
        let x = |e: &Estado, pdf: &Path| {
            e.donde
                .leer_capa(pdf, 0, e.ajustes.espacios, alto_de(&e.hojas, 0))
                .escena
                .caja()
                .unwrap()
                .0
        };
        let (r, pdf, mut e) = preparar("abrir-fija");
        al_saber_las_hojas(&e, &pdf);
        e.ajustes.espacios = 3;
        assert!(
            (x(&e, &pdf) - 99.2).abs() < 1.0,
            "fijada al abrir: {}",
            x(&e, &pdf)
        );
        let _ = std::fs::remove_dir_all(&r);
        // Caso negativo: sin fijarla al abrir, los espacios que llegan la mueven.
        let (r, pdf, mut e) = preparar("abrir-sin-fijar");
        e.ajustes.espacios = 3;
        assert!(
            (x(&e, &pdf) - 99.2).abs() > 1.0,
            "sin marco se corre: {}",
            x(&e, &pdf)
        );
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn un_espacio_puesto_en_un_adjunto_deja_su_tinta_donde_estaba_como_el_movil() {
        let r = crate::anotado_del_adjunto::pruebas::raiz("espacio-adjunto");
        let pdf = crate::anotado_del_adjunto::pruebas::con_adjunto(&r, "tesis.pdf", b"%PDF-1.4");
        let mut e = estado(1);
        e.donde = crate::lector_pdf_proyecto::DondeVa::de(&r, &pdf, 1);
        let h = e.donde.para_escribir(&pdf, 0);
        std::fs::create_dir_all(h.parent().unwrap()).unwrap();
        std::fs::write(&h, r#"{"elements":[{"id":"jDNyxAFkaxm2qZ-KsluKG","type":"freedraw","x":-800,"y":1000,"width":250,"height":0,"strokeWidth":1,"points":[{"x":0.0,"y":0.0},{"x":250.0,"y":0.0}]}]}"#).unwrap();
        let x = |e: &mut Estado| {
            let (donde, espacios, alto) = (&e.donde, e.ajustes.espacios, alto_de(&e.hojas, 0));
            e.capas
                .entry(0)
                .or_insert_with(|| donde.leer_capa(&pdf, 0, espacios, alto))
                .escena
                .caja()
                .unwrap()
                .0
        };
        assert!(
            (x(&mut e) - 99.2).abs() < 1.0,
            "sin espacios: {}",
            x(&mut e)
        );
        alternar_espacio(&mut e, vista::ESPACIO_IZQUIERDA, &pdf);
        alternar_espacio(&mut e, vista::ESPACIO_DERECHA, &pdf);
        assert!(
            (x(&mut e) - 99.2).abs() < 1.0,
            "con los dos, donde estaba: {}",
            x(&mut e)
        );
        // Leida otra vez desde el disco, igual: manda su marco.
        e.capas.clear();
        assert!((x(&mut e) - 99.2).abs() < 1.0, "releida: {}", x(&mut e));
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&h).unwrap()).unwrap();
        assert_eq!(
            v["elements"][0]["x"].as_f64(),
            Some(-800.0),
            "el fichero no cambia"
        );
        // Caso negativo: un PDF suelto no depende de los espacios.
        let mut suelto = estado(1);
        suelto.capas.insert(0, Capa::default());
        alternar_espacio(&mut suelto, vista::ESPACIO_DERECHA, &r.join("suelto.pdf"));
        assert!(suelto.capas.contains_key(&0));
        let _ = std::fs::remove_dir_all(&r);
    }

    /// Un PDF de verdad para las muestras: el de un documento de texto, que
    /// `pindesk_docs::pdf` sabe escribir sin traer nada.
    fn pdf_de_muestra(ruta: &Path) {
        use pindesk_docs::documento::{Bloque, Clase, Documento, Trozo};
        let texto = "Memoria de calidades. La estructura será de hormigón armado con forjados \
                     unidireccionales; la cubierta, plana transitable con aislamiento térmico.";
        let mut bloques = vec![Bloque::nuevo(
            Clase::Titulo(1),
            vec![Trozo::llano("Proyecto de ejecución")],
        )];
        for _ in 0..40 {
            bloques.push(Bloque::nuevo(Clase::Parrafo, vec![Trozo::llano(texto)]));
        }
        let doc = Documento {
            titulo: "Proyecto".into(),
            bloques,
            ..Default::default()
        };
        std::fs::write(ruta, pindesk_docs::pdf::de_documento(&doc)).expect("pdf de muestra");
    }

    /// **El lector de PDF pintado de verdad**, y el PDF anotado que exporta,
    /// en PNG para mirarlos: dos hojas a la vista con los dos espacios para
    /// anotar, tinta en la hoja y en el margen, una marca y la barra de
    /// anotar. Necesita GPU: `cargo test -p pindesk --bin pindesk
    /// muestra_del_lector_de_pdf -- --ignored --nocapture`.
    #[test]
    #[ignore = "necesita GPU; genera PNG para mirarlos"]
    fn muestra_del_lector_de_pdf() {
        muestra_del_lector_de_pdf_inventado();
    }

    /// **La tinta del movil sobre un PDF del usuario, en el PC** (K16): una
    /// copia del PDF (`PINDESK_PDF`) y la tinta de una hoja tal como la mando
    /// el movil (`PINDESK_HOJA_TINTA`, `anot-<uid>-p<n>`, de la hoja
    /// `PINDESK_HOJA`), la hoja entera con los dos espacios abiertos: leida
    /// tal cual (como la leia el PC hasta el 29-sep, dos veces y media mas
    /// grande sin espacios) y en las unidades de la capa del movil con sus
    /// espacios (`PINDESK_ESPACIOS`, 0 si no hay `.espacios`). Necesita GPU:
    /// `cargo test -p pindesk --bin pindesk muestra_de_la_tinta_del_movil_en_un_pdf -- --ignored --nocapture`.
    #[test]
    #[ignore = "necesita GPU y una copia de los datos del usuario"]
    fn muestra_de_la_tinta_del_movil_en_un_pdf() {
        use pindesk_render::MotorRender;
        use pindesk_render::fuera_de_pantalla::FueraDePantalla;

        let ruta = PathBuf::from(std::env::var("PINDESK_PDF").expect("PINDESK_PDF"));
        let tinta = PathBuf::from(std::env::var("PINDESK_HOJA_TINTA").expect("PINDESK_HOJA_TINTA"));
        let hoja: usize = std::env::var("PINDESK_HOJA")
            .ok()
            .and_then(|h| h.parse().ok())
            .unwrap_or(0);
        let carpeta = std::env::var_os("PINDESK_MUESTRAS")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let d = pindesk_capture::Dispositivo::nuevo().expect("GPU real");
        let motor = MotorRender::nuevo(d.d3d()).expect("motor");
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let documento = pindesk_pdf::Documento::abrir(&ruta).expect("abre");
        let mut e = estado(0);
        e.medidas = documento.medidas();
        e.hojas = vista::Hojas::colocar(&e.medidas);
        let (w, h) = e.medidas[hoja];
        println!(
            "hoja {hoja}: {w}x{h} puntos -> {} de alto en unidades (1400 * {h}/{w} = {})",
            e.hojas.altos[hoja],
            1400.0 * h / w
        );
        // Los espacios del movil para este PDF (`anot-<uid>.espacios`, sin
        // fichero 0): con ellos se leen sus unidades (`capa_del_movil`).
        let espacios: u8 = std::env::var("PINDESK_ESPACIOS")
            .ok()
            .and_then(|h| h.parse().ok())
            .unwrap_or(0);
        e.ajustes.espacios = 3;
        let u = lector_tinta::Unidades::de_la_capa_del_movil(espacios);
        // Y con lo dibujado antes en el PC pasado a esas unidades (una copia).
        let copia = carpeta.join(format!("k16-hoja{hoja}.excalidraw"));
        std::fs::copy(&tinta, &copia).expect("copia de la tinta");
        let _ = std::fs::remove_dir_all(lector_tinta::carpeta_de(&copia.with_extension("pdf")));
        crate::anotado_del_adjunto::lo_del_pc_a_la_capa_del_movil(
            &copia.with_extension("pdf"),
            hoja,
            &copia,
            u,
        );
        for (como, capa) in [
            ("tal-cual", Capa::leer(&tinta)),
            ("unidades-del-movil", Capa::leer_en(&tinta, u)),
            ("con-lo-del-pc-pasado", Capa::leer_en(&copia, u)),
        ] {
            e.capas.insert(hoja, capa);
            e.tinta.olvidar_lo_calculado();
            let caja = e.capas[&hoja].escena.caja().expect("hay tinta");
            println!("{como}: tinta (unidades de la hoja): {caja:?}");
            // La hoja entera en la ventana, con sus dos margenes.
            let (ancho, alto) = (1400u32, 1000u32);
            let m = Marco {
                ancho: ancho as f32,
                alto: alto as f32,
                e: 1.0,
                escala_por_cien: 100,
                riel_por_cien: 100,
                area: pindesk_geom::Rect {
                    x: 0,
                    y: 0,
                    ancho,
                    alto,
                },
            };
            let fuera = FueraDePantalla::nuevo(&motor, d.d3d(), ancho, alto).expect("superficie");
            e.zoom = 1.0;
            let meta = m.alto / (e.hojas.altos[hoja] * 1.04);
            e.zoom *= meta / px(&e, m);
            let s = px(&e, m);
            e.x = vista::ANCHO_HOJA / 2.0 - m.ancho / s / 2.0;
            e.y = e.hojas.arriba[hoja] + e.hojas.altos[hoja] / 2.0 - m.alto / s / 2.0;
            e.pintadas.clear();
            for i in visibles(&e, m) {
                let img = documento
                    .renderizar(i as u32, ancho_para(&e, i, m))
                    .expect("hoja");
                let b = motor
                    .bitmap_desde_pixeles(img.ancho, img.alto, &img.pixeles)
                    .expect("bitmap");
                e.pintadas.insert(i, (img.ancho, b));
            }
            motor
                .dibujar(&fuera.destino, |p| pintar(&mut e, p, m, &textos))
                .expect("pintar");
            fuera.esperar_gpu().expect("esperar");
            let (a, b, pixeles) = fuera.leer_rgba().expect("leer");
            let png = pindesk_codec::imagen::codificar_png(&ImagenRgba {
                ancho: a,
                alto: b,
                pixeles,
            })
            .expect("png");
            let salida = carpeta.join(format!("k16-hoja{hoja}-{como}.png"));
            std::fs::write(&salida, png).expect("guardar");
            println!("{como}: {}", salida.display());
        }
    }

    /// **El marco de la tinta sobre un PDF del usuario** (K21): la misma
    /// copia de datos que [`muestra_de_la_tinta_del_movil_en_un_pdf`]. Se
    /// pinta leida con la regla vieja, con el marco calculado para su escala
    /// (`anot-<uid>-p<n>.hoja`, que se escribe al lado para mirarlo), y
    /// reescrita en otra escala y otro origen con su marco: tiene que caer
    /// en el mismo sitio. Y, como caso negativo, esa ultima sin marco.
    /// Necesita GPU:
    /// `cargo test -p pindesk --bin pindesk muestra_del_marco_de_la_tinta -- --ignored --nocapture`.
    #[test]
    #[ignore = "necesita GPU y una copia de los datos del usuario"]
    fn muestra_del_marco_de_la_tinta() {
        use crate::lector_pdf_proyecto::hoja_propia;
        use lector_tinta::Unidades;
        use pindesk_render::MotorRender;
        use pindesk_render::fuera_de_pantalla::FueraDePantalla;
        use pindesk_sincro::anotado::MarcoDeLaHoja;

        let ruta = PathBuf::from(std::env::var("PINDESK_PDF").expect("PINDESK_PDF"));
        let tinta = PathBuf::from(std::env::var("PINDESK_HOJA_TINTA").expect("PINDESK_HOJA_TINTA"));
        let hoja: usize = std::env::var("PINDESK_HOJA")
            .ok()
            .and_then(|h| h.parse().ok())
            .unwrap_or(0);
        let espacios: u8 = std::env::var("PINDESK_ESPACIOS")
            .ok()
            .and_then(|h| h.parse().ok())
            .unwrap_or(0);
        let carpeta = std::env::var_os("PINDESK_MUESTRAS")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let d = pindesk_capture::Dispositivo::nuevo().expect("GPU real");
        let motor = MotorRender::nuevo(d.d3d()).expect("motor");
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let documento = pindesk_pdf::Documento::abrir(&ruta).expect("abre");
        let mut e = estado(0);
        e.medidas = documento.medidas();
        e.hojas = vista::Hojas::colocar(&e.medidas);
        let propia = hoja_propia(e.hojas.altos[hoja]);

        // El marco para la escala en que esta escrita (la de la capa del
        // movil con sus espacios), escrito al lado como lo escribiria el PC.
        let vieja = Unidades::de_la_capa_del_movil(espacios);
        let marco = vieja.marco_de(&propia);
        let fichero_marco = carpeta.join(format!("k21-hoja{hoja}.hoja"));
        std::fs::write(&fichero_marco, marco.a_texto()).expect("marco");
        println!(
            "marco ({}): {}",
            fichero_marco.display(),
            marco.a_texto().trim()
        );
        let leido = MarcoDeLaHoja::de_texto(&std::fs::read_to_string(&fichero_marco).unwrap())
            .expect("se entiende");
        let con_marco = Unidades::del_marco(&propia, &leido).expect("marco valido");

        // La misma tinta reescrita en otras unidades (0,6 a lo ancho y 0,7 a
        // lo alto, el cero en (200, -150)) con su marco.
        let otra = Unidades {
            ex: 0.6,
            ey: 0.7,
            dx: 200.0,
            dy: -150.0,
        };
        let copia = carpeta.join(format!("k21-hoja{hoja}-otra-escala.excalidraw"));
        let mut c = Capa::leer_en(&tinta, vieja);
        c.sucia = true;
        c.guardar_en(&copia, otra).expect("copia en otra escala");
        let marco_otra = otra.marco_de(&propia);
        println!("marco de la otra escala: {}", marco_otra.a_texto().trim());
        let con_marco_otra = Unidades::del_marco(
            &propia,
            &MarcoDeLaHoja::de_texto(&marco_otra.a_texto()).unwrap(),
        )
        .unwrap();

        let mut cajas = Vec::new();
        for (como, capa) in [
            ("regla-vieja", Capa::leer_en(&tinta, vieja)),
            ("con-su-marco", Capa::leer_en(&tinta, con_marco)),
            (
                "otra-escala-con-marco",
                Capa::leer_en(&copia, con_marco_otra),
            ),
            ("otra-escala-sin-marco", Capa::leer_en(&copia, vieja)),
        ] {
            e.capas.insert(hoja, capa);
            e.tinta.olvidar_lo_calculado();
            let caja = e.capas[&hoja].escena.caja().expect("hay tinta");
            println!("{como}: tinta (unidades de la hoja): {caja:?}");
            cajas.push(caja);
            let (ancho, alto) = (1400u32, 1000u32);
            let m = Marco {
                ancho: ancho as f32,
                alto: alto as f32,
                e: 1.0,
                escala_por_cien: 100,
                riel_por_cien: 100,
                area: pindesk_geom::Rect {
                    x: 0,
                    y: 0,
                    ancho,
                    alto,
                },
            };
            let fuera = FueraDePantalla::nuevo(&motor, d.d3d(), ancho, alto).expect("superficie");
            e.ajustes.espacios = 3;
            e.zoom = 1.0;
            let meta = m.alto / (e.hojas.altos[hoja] * 1.04);
            e.zoom *= meta / px(&e, m);
            let s = px(&e, m);
            e.x = vista::ANCHO_HOJA / 2.0 - m.ancho / s / 2.0;
            e.y = e.hojas.arriba[hoja] + e.hojas.altos[hoja] / 2.0 - m.alto / s / 2.0;
            e.pintadas.clear();
            for i in visibles(&e, m) {
                let img = documento
                    .renderizar(i as u32, ancho_para(&e, i, m))
                    .expect("hoja");
                let b = motor
                    .bitmap_desde_pixeles(img.ancho, img.alto, &img.pixeles)
                    .expect("bitmap");
                e.pintadas.insert(i, (img.ancho, b));
            }
            motor
                .dibujar(&fuera.destino, |p| pintar(&mut e, p, m, &textos))
                .expect("pintar");
            fuera.esperar_gpu().expect("esperar");
            let (a, b, pixeles) = fuera.leer_rgba().expect("leer");
            let png = pindesk_codec::imagen::codificar_png(&ImagenRgba {
                ancho: a,
                alto: b,
                pixeles,
            })
            .expect("png");
            let salida = carpeta.join(format!("k21-hoja{hoja}-{como}.png"));
            std::fs::write(&salida, png).expect("guardar");
            println!("{como}: {}", salida.display());
        }
        let igual = |a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)| {
            [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)]
                .iter()
                .all(|(x, y)| (x - y).abs() < 0.5)
        };
        assert!(
            igual(cajas[0], cajas[1]),
            "con su marco, donde la regla vieja"
        );
        assert!(
            igual(cajas[1], cajas[2]),
            "en otra escala con su marco, en el mismo sitio"
        );
        assert!(!igual(cajas[1], cajas[3]), "sin marco, en otro sitio");
    }

    /// **Una hoja de PDF en modo oscuro** (luna/sol), pintada fuera de
    /// pantalla a PNG para mirarla: la misma hoja en claro y en oscuro. La
    /// hoja oscura sale de la matriz de color al pintar: el bitmap guardado
    /// es el mismo. `PINDESK_PDF` es el PDF (una copia, nunca el original) y
    /// `PINDESK_MUESTRAS` la carpeta de los PNG:
    /// `cargo test -p pindesk --bin pindesk muestra_del_lector_de_pdf_en_oscuro -- --ignored --nocapture`.
    #[test]
    #[ignore = "necesita GPU y un PDF de muestra"]
    fn muestra_del_lector_de_pdf_en_oscuro() {
        use pindesk_render::MotorRender;
        use pindesk_render::fuera_de_pantalla::FueraDePantalla;

        let Some(ruta) = std::env::var_os("PINDESK_PDF").map(std::path::PathBuf::from) else {
            println!("sin PINDESK_PDF");
            return;
        };
        let carpeta = std::env::var_os("PINDESK_MUESTRAS")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let d = pindesk_capture::Dispositivo::nuevo().expect("GPU real");
        let motor = MotorRender::nuevo(d.d3d()).expect("motor");
        let m = Marco {
            ancho: 1200.0,
            alto: 900.0,
            e: 1.0,
            escala_por_cien: 100,
            riel_por_cien: 100,
            area: pindesk_geom::Rect {
                x: 0,
                y: 0,
                ancho: 1200,
                alto: 900,
            },
        };
        let fuera = FueraDePantalla::nuevo(&motor, d.d3d(), 1200, 900).expect("superficie");
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let documento = pindesk_pdf::Documento::abrir(&ruta).expect("abre");
        let mut e = estado(0);
        e.medidas = documento.medidas();
        e.hojas = vista::Hojas::colocar(&e.medidas);
        let hoja: usize = std::env::var("PINDESK_PDF_HOJA")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
            .min(e.hojas.cuantas() - 1);
        e.zoom = 0.5;
        acotar(&mut e, m);
        e.y = e.hojas.arriba[hoja];
        acotar(&mut e, m);
        for i in visibles(&e, m) {
            let img = documento
                .renderizar(i as u32, ancho_para(&e, i, m))
                .expect("hoja");
            let b = motor
                .bitmap_desde_pixeles(img.ancho, img.alto, &img.pixeles)
                .expect("bitmap");
            e.pintadas.insert(i, (img.ancho, b));
        }
        let mut medias = Vec::new();
        for (oscuro, nombre) in [
            (false, "lector-pdf-claro.png"),
            (true, "lector-pdf-oscuro.png"),
        ] {
            e.oscuro = oscuro;
            motor
                .dibujar(&fuera.destino, |p| pintar(&mut e, p, m, &textos))
                .expect("pintar");
            fuera.esperar_gpu().expect("esperar");
            let (ancho, alto, pixeles) = fuera.leer_rgba().expect("leer");
            // La luz media del centro de la ventana (la hoja).
            let mut suma = 0u64;
            let mut n = 0u64;
            for y in (alto / 4)..(alto * 3 / 4) {
                for x in (ancho / 4)..(ancho * 3 / 4) {
                    let k = ((y * ancho + x) * 4) as usize;
                    suma += (pixeles[k] as u64 + pixeles[k + 1] as u64 + pixeles[k + 2] as u64) / 3;
                    n += 1;
                }
            }
            medias.push(suma / n.max(1));
            let png = pindesk_codec::imagen::codificar_png(&ImagenRgba {
                ancho,
                alto,
                pixeles,
            })
            .expect("png");
            let salida = carpeta.join(nombre);
            std::fs::write(&salida, png).expect("guardar");
            println!("{}", salida.display());
        }
        println!(
            "luz media de la hoja: claro {} / oscuro {}",
            medias[0], medias[1]
        );
        assert!(medias[0] > 160, "en claro la hoja es clara");
        assert!(medias[1] < 90, "en oscuro la hoja es oscura");
    }

    fn muestra_del_lector_de_pdf_inventado() {
        use pindesk_render::MotorRender;
        use pindesk_render::fuera_de_pantalla::FueraDePantalla;

        let dir = std::env::temp_dir().join("pixpin-muestra-lector-pdf");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("proyecto.pdf");
        pdf_de_muestra(&ruta);
        let carpeta = std::env::var_os("PINDESK_MUESTRAS")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);

        let d = pindesk_capture::Dispositivo::nuevo().expect("GPU real");
        let motor = MotorRender::nuevo(d.d3d()).expect("motor");
        let m = Marco {
            ancho: 1600.0,
            alto: 900.0,
            e: 1.0,
            escala_por_cien: 100,
            riel_por_cien: 100,
            area: pindesk_geom::Rect {
                x: 0,
                y: 0,
                ancho: 1600,
                alto: 900,
            },
        };
        let fuera = FueraDePantalla::nuevo(&motor, d.d3d(), 1600, 900).expect("superficie");
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);

        let documento = pindesk_pdf::Documento::abrir(&ruta).expect("abre");
        let mut e = estado(0);
        e.medidas = documento.medidas();
        e.hojas = vista::Hojas::colocar(&e.medidas);
        assert!(e.hojas.cuantas() >= 2, "la muestra tiene varias hojas");
        e.ajustes.espacios = 3;
        e.zoom = 0.45;
        acotar(&mut e, m);
        e.y = e.hojas.arriba[0] + e.hojas.altos[0] * 0.6;
        acotar(&mut e, m);
        for i in visibles(&e, m) {
            let img = documento
                .renderizar(i as u32, ancho_para(&e, i, m))
                .expect("hoja");
            let b = motor
                .bitmap_desde_pixeles(img.ancho, img.alto, &img.pixeles)
                .expect("bitmap");
            e.pintadas.insert(i, (img.ancho, b));
        }
        // Tinta: un circulo sobre la hoja y una nota en el margen derecho,
        // con el lapiz del lienzo en rojo, y un rectangulo alrededor.
        use pindesk_motor2d::gesto::Herramienta;
        e.tinta.gesto.estilo.trazo = pindesk_motor2d::ColorRgba::opaco(0.88, 0.19, 0.19);
        let capa = e.capas.entry(0).or_default();
        let circulo: Vec<Punto2> = (0..=40)
            .map(|k| {
                let a = k as f32 / 40.0 * std::f32::consts::TAU;
                Punto2::nuevo(700.0 + 260.0 * a.cos(), 1500.0 + 90.0 * a.sin())
            })
            .collect();
        e.tinta.trazar(capa, &circulo);
        let nota: Vec<Punto2> = (0..30)
            .map(|k| {
                let t = k as f32 * 20.0;
                Punto2::nuevo(1500.0 + t, 1450.0 + 40.0 * (t / 60.0).sin())
            })
            .collect();
        e.tinta.trazar(capa, &nota);
        crate::dibujo::teclas::elegir_herramienta(&mut e.tinta.gesto, Herramienta::Rectangulo);
        e.tinta.trazar(
            capa,
            &[Punto2::nuevo(380.0, 1360.0), Punto2::nuevo(1020.0, 1640.0)],
        );
        e.marcas = marcas::con(&[], 0.5, 0.7, "⭐", 1);
        e.anotando = true;
        motor
            .dibujar(&fuera.destino, |p| pintar(&mut e, p, m, &textos))
            .expect("pintar");
        fuera.esperar_gpu().expect("esperar");
        let (ancho, alto, pixeles) = fuera.leer_rgba().expect("leer");
        let png = pindesk_codec::imagen::codificar_png(&ImagenRgba {
            ancho,
            alto,
            pixeles,
        })
        .expect("png");
        let salida = carpeta.join("lector-pdf-anotando.png");
        std::fs::write(&salida, png).expect("guardar");
        println!("lector: {}", salida.display());

        // El PDF anotado: se escribe, se vuelve a abrir y su primera hoja
        // (con el margen y la tinta) sale a PNG.
        let mut tinta = HashMap::new();
        tinta.insert(0, pintado::ordenes_de_escena(&e.capas[&0].escena));
        let exportado = dir.join("anotado.pdf");
        exportar(
            &documento,
            &tinta,
            &e.hojas.altos,
            vista::espacios_del_pdf(3),
            &e.marcas,
            &exportado,
            &|_, _| {},
        )
        .expect("exporta");
        // Con la marca en el indice del PDF, si la hay.
        let crudo = std::fs::read(&exportado).expect("leido");
        assert_eq!(
            String::from_utf8_lossy(&crudo).contains("/Type /Outlines"),
            !e.marcas.is_empty(),
            "los marcadores viajan en el indice"
        );
        let otro = pindesk_pdf::Documento::abrir(&exportado).expect("el anotado abre");
        assert_eq!(
            otro.paginas() as usize,
            e.hojas.cuantas(),
            "todas las hojas"
        );
        let primera = otro.renderizar(0, 900).expect("hoja anotada");
        assert!(
            primera.ancho < primera.alto * 2,
            "con los dos margenes la hoja es mas ancha: {}x{}",
            primera.ancho,
            primera.alto
        );
        let png = pindesk_codec::imagen::codificar_png(&primera).expect("png");
        let salida = carpeta.join("lector-pdf-exportado.png");
        std::fs::write(&salida, png).expect("guardar");
        println!("exportado: {}", salida.display());
        drop(otro);
        drop(documento);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// El apunte de clase de la captura de la Store: un tema de concreto
    /// armado con titulos, una lista de ecuaciones y la tabla de un ejemplo.
    /// Las alturas de las lineas salen de la maqueta de `pindesk_docs::pdf`
    /// (A4, margen de 2 cm, 11 pt con 1.35 de interlineado).
    fn apunte_de_vigas(ruta: &Path) {
        use pindesk_docs::documento::{Bloque, Clase, Documento, Trozo};
        let b = |clase, t: &str| Bloque::nuevo(clase, vec![Trozo::llano(t)]);
        let mut bloques = vec![
            b(Clase::Titulo(1), "Diseño de vigas por flexión"),
            b(
                Clase::Nota,
                "Concreto armado II · Semana 6 · Ing. Lucía Torres",
            ),
            b(Clase::Titulo(2), "1. Hipótesis de diseño"),
            b(
                Clase::Parrafo,
                "Las secciones planas permanecen planas: la deformación unitaria del acero y \
                 del concreto es proporcional a su distancia al eje neutro. El concreto no \
                 resiste tracción y su deformación máxima útil es 0.003. El bloque de \
                 compresiones se reemplaza por uno rectangular equivalente de 0.85·f'c.",
            ),
            b(Clase::Titulo(2), "2. Ecuaciones"),
            b(Clase::Lista, "a = As·fy / (0.85·f'c·b)"),
            b(Clase::Lista, "Mn = As·fy·(d - a/2)"),
            b(Clase::Lista, "Mu no debe superar 0.90·Mn"),
            b(Clase::Titulo(2), "3. Ejemplo: viga V-101"),
        ];
        for fila in [
            "Dato | Valor",
            "b | 25 cm",
            "h | 50 cm",
            "d | 44 cm",
            "f'c | 210 kg/cm²",
            "fy | 4200 kg/cm²",
            "As (3 de 5/8\") | 5.94 cm²",
            "Mu | 8.9 t·m",
            "0.90·Mn | 9.4 t·m (cumple)",
        ] {
            bloques.push(b(Clase::Fila, fila));
        }
        for t in [
            "4. Cuantía mínima y máxima",
            "5. Vigas doblemente reforzadas",
            "6. Vigas T",
        ] {
            bloques.push(b(Clase::Titulo(2), t));
            for _ in 0..4 {
                bloques.push(b(
                    Clase::Parrafo,
                    "El acero en tracción debe fluir antes de que el concreto alcance su \
                     deformación última: así la viga avisa con fisuras y flechas grandes \
                     antes de romperse. Se comprueba con la profundidad del eje neutro.",
                ));
            }
        }
        let doc = Documento {
            bloques,
            ..Default::default()
        };
        std::fs::write(ruta, pindesk_docs::pdf::de_documento(&doc)).expect("pdf de muestra");
    }

    /// **El PDF para la captura de la Store**: un apunte de clase con una
    /// linea resaltada, la ecuacion rodeada en rojo con una nota y una
    /// flecha en el margen, el resultado del ejemplo en un recuadro y tres
    /// marcadores. 1600 x 900.
    #[test]
    #[ignore = "necesita GPU; genera la muestra de la Store"]
    fn muestra_del_pdf_para_la_tienda() {
        use pindesk_motor2d::ColorRgba;
        use pindesk_motor2d::gesto::Herramienta;
        use pindesk_render::MotorRender;
        use pindesk_render::fuera_de_pantalla::FueraDePantalla;

        let dir = std::env::temp_dir().join(format!("pindesk-muestra-pdf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("Diseño de vigas - Concreto armado II.pdf");
        apunte_de_vigas(&ruta);
        let carpeta = std::env::var_os("PINDESK_MUESTRAS")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let d = pindesk_capture::Dispositivo::nuevo().expect("GPU real");
        let motor = MotorRender::nuevo(d.d3d()).expect("motor");
        let (ancho, alto) = (1600u32, 900u32);
        let m = Marco {
            ancho: ancho as f32,
            alto: alto as f32,
            e: 1.0,
            escala_por_cien: 100,
            riel_por_cien: 100,
            area: pindesk_geom::Rect {
                x: 0,
                y: 0,
                ancho,
                alto,
            },
        };
        let fuera = FueraDePantalla::nuevo(&motor, d.d3d(), ancho, alto).expect("superficie");
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let documento = pindesk_pdf::Documento::abrir(&ruta).expect("abre");
        let mut e = estado(0);
        e.nombre = "Diseño de vigas - Concreto armado II".into();
        e.medidas = documento.medidas();
        e.hojas = vista::Hojas::colocar(&e.medidas);
        e.ajustes.espacios = 3;
        // La hoja a unos 820 px de ancho, desde su cabeza.
        e.zoom = 1.0;
        e.zoom *= 820.0 / vista::ANCHO_HOJA / px(&e, m);
        acotar(&mut e, m);
        e.y = e.hojas.arriba[0] - 30.0;
        acotar(&mut e, m);
        for i in visibles(&e, m) {
            let img = documento
                .renderizar(i as u32, ancho_para(&e, i, m))
                .expect("hoja");
            let b = motor
                .bitmap_desde_pixeles(img.ancho, img.alto, &img.pixeles)
                .expect("bitmap");
            e.pintadas.insert(i, (img.ancho, b));
        }
        // De puntos del PDF (y hacia arriba) a unidades de la hoja.
        let u = vista::ANCHO_HOJA / 595.28;
        let y_de = |base: f32| (841.89 - base - 3.5) * u;
        let mut con = |herramienta, color: ColorRgba, puntos: &[Punto2]| {
            crate::dibujo::teclas::elegir_herramienta(&mut e.tinta.gesto, herramienta);
            e.tinta.gesto.estilo.trazo = color;
            let capa = e.capas.entry(0).or_default();
            e.tinta.trazar(capa, puntos);
        };
        // El resaltador sobre las dos primeras lineas del parrafo.
        let amarillo = ColorRgba::opaco(1.0, 0.86, 0.1);
        for (base, hasta) in [(672.09, 1255.0), (657.24, 1150.0)] {
            con(
                Herramienta::Resaltador,
                amarillo,
                &[
                    Punto2::nuevo(128.0, y_de(base)),
                    Punto2::nuevo(hasta, y_de(base)),
                ],
            );
        }
        // La ecuacion del momento, rodeada, con una flecha y una nota a mano
        // en el margen.
        let rojo = ColorRgba::opaco(0.86, 0.16, 0.18);
        let (cx, cy) = (300.0, y_de(555.74));
        let circulo: Vec<Punto2> = (0..=48)
            .map(|k| {
                let a = k as f32 / 48.0 * std::f32::consts::TAU;
                Punto2::nuevo(cx + 160.0 * a.cos(), cy + 28.0 * a.sin())
            })
            .collect();
        con(Herramienta::Lapiz, rojo, &circulo);
        con(
            Herramienta::Flecha,
            rojo,
            &[Punto2::nuevo(1480.0, cy - 10.0), Punto2::nuevo(480.0, cy)],
        );
        let nota: Vec<Punto2> = (0..40)
            .map(|k| {
                let t = k as f32 * 12.0;
                Punto2::nuevo(1500.0 + t, cy - 60.0 + 14.0 * (t / 18.0).sin())
            })
            .collect();
        con(Herramienta::Lapiz, rojo, &nota);
        // El resultado del ejemplo, en un recuadro azul.
        let azul = ColorRgba::opaco(0.13, 0.42, 0.86);
        con(
            Herramienta::Rectangulo,
            azul,
            &[
                Punto2::nuevo(112.0, y_de(334.34) - 32.0),
                Punto2::nuevo(560.0, y_de(334.34) + 28.0),
            ],
        );
        // Tres marcadores: el titulo, el ejemplo y la hoja siguiente.
        let mut lista = Vec::new();
        for (k, (pagina, alto, emoji)) in [(0, 0.1, "⭐"), (0, 0.55, "📌"), (1, 0.2, "💡")]
            .iter()
            .enumerate()
        {
            let (x, y) = marcas::en_la_pagina(*pagina, *alto, 0.04);
            lista = marcas::con(&lista, x, y, emoji, 1 + k as i64);
        }
        e.marcas = lista;
        e.anotando = true;
        crate::dibujo::teclas::elegir_herramienta(&mut e.tinta.gesto, Herramienta::Resaltador);
        e.tinta.gesto.estilo.trazo = amarillo;
        motor
            .dibujar(&fuera.destino, |p| pintar(&mut e, p, m, &textos))
            .expect("pintar");
        fuera.esperar_gpu().expect("esperar");
        let (a, b, pixeles) = fuera.leer_rgba().expect("leer");
        let png = pindesk_codec::imagen::codificar_png(&ImagenRgba {
            ancho: a,
            alto: b,
            pixeles,
        })
        .expect("png");
        let salida = carpeta.join("pdf-anotado.png");
        std::fs::write(&salida, png).expect("guardar");
        println!("pdf-anotado: {}", salida.display());
        drop(documento);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// La caja de lo que es claramente rojo en un RGBA: la tinta de las
    /// pruebas de grafito (el resto —la hoja, su numero, la otra tinta, que
    /// va en azul— no cuenta).
    /// Y cuanta tinta roja hay (la suma de lo que le falta de verde a cada
    /// pixel rojo): un trazo que se aclara o adelgaza la pierde aunque su
    /// caja siga igual.
    fn caja_de_lo_rojo(px: &[u8], ancho: u32) -> Option<((u32, u32, u32, u32), u64)> {
        let mut caja: Option<(u32, u32, u32, u32)> = None;
        let mut tinta = 0u64;
        for (i, c) in px.chunks_exact(4).enumerate() {
            let (r, g, b) = (c[0] as i32, c[1] as i32, c[2] as i32);
            let (x, y) = (i as u32 % ancho, i as u32 / ancho);
            // Fuera de la hoja y de la barra: el panel de la izquierda tiene
            // una muestra roja del color elegido.
            if r - g > 12 && r - b > 12 && x >= 400 && y >= 80 {
                tinta += (r - g) as u64;
                caja = Some(match caja {
                    None => (x, y, x, y),
                    Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
                });
            }
        }
        caja.map(|c| (c, tinta))
    }

    /// Un garabato de `n` puntos en unidades de la hoja, en zigzag a lo
    /// ancho, que empieza en `(x, y)`.
    fn garabato(x: f32, y: f32, n: usize) -> Vec<Punto2> {
        (0..n)
            .map(|k| {
                let t = k as f32;
                Punto2::nuevo(x + (t * 7.0) % 500.0, y + 30.0 * (t / 9.0).sin() + t * 0.4)
            })
            .collect()
    }

    /// El lector con la tinta sin ajustes del usuario, dos hojas a la vista
    /// (el pie de la primera y la cabeza de la segunda), anotando con el
    /// grafito.
    fn lector_anotando(m: Marco) -> Estado {
        let mut e = estado(3);
        e.tinta = Tinta::sin_ajustes();
        e.zoom = 0.45;
        acotar(&mut e, m);
        e.y = e.hojas.arriba[0] + e.hojas.altos[0] * 0.6;
        acotar(&mut e, m);
        e.anotando = true;
        crate::dibujo::teclas::elegir_herramienta(
            &mut e.tinta.gesto,
            pindesk_motor2d::gesto::Herramienta::Grafito,
        );
        e
    }

    /// **El grafito del lector no cambia de tamano al soltar** (lo reporto
    /// el usuario: «dibujo algo y cuando suelto el dibujo se achica»). Se
    /// pinta fuera de pantalla el trazo a medias (largo, pintado mientras
    /// crece) y el mismo ya suelto, y la caja de su tinta y cuanta hay tienen
    /// que ser las mismas (antes, al soltar se recocia con otro paso y salia
    /// mas claro y fino: ver `grafito::paso_de`); sin nada mas anotado y con
    /// otras hojas anotadas con los mismos ids. Necesita GPU.
    #[test]
    #[ignore = "necesita GPU"]
    fn el_grafito_del_lector_no_cambia_de_tamano_al_soltar() {
        use pindesk_render::MotorRender;
        use pindesk_render::fuera_de_pantalla::FueraDePantalla;
        let d = pindesk_capture::Dispositivo::nuevo().expect("GPU real");
        let motor = MotorRender::nuevo(d.d3d()).expect("motor");
        let m = Marco {
            ancho: 1600.0,
            alto: 900.0,
            e: 1.0,
            escala_por_cien: 100,
            riel_por_cien: 100,
            area: pindesk_geom::Rect {
                x: 0,
                y: 0,
                ancho: 1600,
                alto: 900,
            },
        };
        let fuera = FueraDePantalla::nuevo(&motor, d.d3d(), 1600, 900).expect("superficie");
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let rojo = pindesk_motor2d::ColorRgba::opaco(0.88, 0.10, 0.10);
        let azul = pindesk_motor2d::ColorRgba::opaco(0.10, 0.20, 0.90);
        let carpeta = std::env::var_os("PINDESK_MUESTRAS").map(std::path::PathBuf::from);
        let pintar_y_medir = |e: &mut Estado, nombre: &str| {
            motor
                .dibujar(&fuera.destino, |p| pintar(e, p, m, &textos))
                .expect("pintar");
            fuera.esperar_gpu().expect("esperar");
            if nombre.is_empty() {
                return ((0, 0, 0, 0), 0);
            }
            let (ancho, alto, pixeles) = fuera.leer_rgba().expect("leer");
            if let Some(c) = &carpeta {
                let png = pindesk_codec::imagen::codificar_png(&ImagenRgba {
                    ancho,
                    alto,
                    pixeles: pixeles.clone(),
                })
                .expect("png");
                std::fs::write(c.join(format!("{nombre}.png")), png).expect("guardar");
            }
            caja_de_lo_rojo(&pixeles, ancho).expect("hay tinta roja a la vista")
        };
        for otras in [0usize, 12] {
            let mut e = lector_anotando(m);
            let y0 = e.y - e.hojas.arriba[0] + 300.0;
            // Lo anotado antes, en azul: en la otra hoja y en esta, con los
            // mismos ids (cada hoja numera los suyos desde 1).
            e.tinta.gesto.estilo.trazo = azul;
            for k in 0..otras {
                let c = e.capas.entry(1).or_default();
                e.tinta
                    .trazar(c, &garabato(200.0, 40.0 + k as f32 * 25.0, 80 + k * 10));
            }
            for k in 0..otras.saturating_sub(1) {
                let c = e.capas.entry(0).or_default();
                e.tinta.trazar(
                    c,
                    &garabato(200.0, y0 + 300.0 + k as f32 * 10.0, 80 + k * 10),
                );
            }
            e.tinta.hoja = Some(0);
            e.tinta.gesto.estilo.trazo = rojo;
            // Largo de verdad (unas 10.000 unidades: un garabato de media
            // hoja a este aumento), que es donde el paso crece con el largo,
            // y pintado mientras crece, de 25 en 25 puntos, como se dibuja.
            let puntos = garabato(300.0, y0, 1500);
            let c = e.capas.entry(0).or_default();
            e.tinta.empezar_trazo(c, &puntos[..2]);
            for trozo in puntos[2..].chunks(25) {
                let c = e.capas.get_mut(&0).unwrap();
                for q in trozo {
                    e.tinta.seguir_trazo(c, *q);
                }
                pintar_y_medir(&mut e, "");
            }
            let en_curso = pintar_y_medir(&mut e, &format!("lector-grafito-{otras}-en-curso"));
            let c = e.capas.get_mut(&0).unwrap();
            e.tinta.acabar_trazo(c, *puntos.last().unwrap());
            let suelto = pintar_y_medir(&mut e, &format!("lector-grafito-{otras}-suelto"));
            let otra_vez = pintar_y_medir(&mut e, &format!("lector-grafito-{otras}-otra-vez"));
            println!(
                "otras {otras}: en curso {en_curso:?}, suelto {suelto:?}, otra vez {otra_vez:?}"
            );
            let cerca = |(a, ta): ((u32, u32, u32, u32), u64),
                         (b, tb): ((u32, u32, u32, u32), u64)| {
                a.0.abs_diff(b.0) <= 3
                    && a.1.abs_diff(b.1) <= 3
                    && a.2.abs_diff(b.2) <= 3
                    && a.3.abs_diff(b.3) <= 3
                    && ta.abs_diff(tb) as f64 <= tb as f64 * 0.02
            };
            assert!(
                cerca(en_curso, suelto),
                "con {otras} trazos en otras hojas: {en_curso:?} -> {suelto:?}"
            );
            assert!(
                cerca(suelto, otra_vez),
                "con {otras}: {suelto:?} -> {otra_vez:?}"
            );
        }
    }
}
