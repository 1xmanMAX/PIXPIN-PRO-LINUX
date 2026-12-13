//! **La bandeja temporal** (12-dic-2026): un estante de todo PinDesk donde
//! se guarda lo que se quiere tener a mano para jalarlo a otro sitio.
//!
//! El dueno: «una barra temporal donde pueda guardar archivos o mantenerlos
//! ahi (capturas de planos, textos...), con todo el historial; llego a un
//! lugar, jalo, arrastro, suelto y se guarda automaticamente. Igual que
//! cuando exporto algo en PinDesk aparece una ventanita flotante con lo
//! exportado, que se puede jalar y soltar en cualquier parte».
//!
//! - **Entra solo**: cada captura ([`crate::pila_capturas`]) y todo lo
//!   exportado o compartido (la ventanita de la Salida, [`crate::salida`]):
//!   la Salida y la bandeja ensenan lo mismo.
//! - **Entra soltandolo encima**: un fichero o una carpeta del Explorador,
//!   una imagen o un texto arrastrados de otra aplicacion
//!   (`pindesk_shell::soltar_encima::aceptar_arrastre_de_fuera_con_todo`) o
//!   un marco de un documento.
//! - **Sale arrastrandolo** a cualquier sitio (el chat de PinDesk, el
//!   asistente, el Explorador, Word, WhatsApp...) con el arrastre de
//!   Windows (`pindesk_pin::arrastrar`), y con el clic derecho: abrir, abrir
//!   con, copiar, mostrar en la carpeta, fijar, quitar o vaciar el historial.
//!
//! Se ve en dos sitios, que son la misma bandeja: **la barra lateral de los
//! visores** (debajo de «este archivo» y sus marcos,
//! `lector_pdf::panel_de_marcos`) y **su ventana** ([`ventana`], `Ctrl+Alt+B`
//! o el boton de la barra).
//!
//! Lo puro (el historial, los limites con su limpieza, el orden y la
//! carpeta con su `bandeja.json`) vive en `pindesk_bandeja`, con sus
//! pruebas. La carpeta es `<datos>\bandeja`; lo que tarda (copiar, la
//! miniatura) va en un hilo propio, y quien ensena la bandeja se entera por
//! [`version`] y un toque a su ventana ([`vigilar`]).

pub(crate) mod fila;
pub(crate) mod ventana;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use pindesk_bandeja::{Almacen, Limites, Origen, Tipo};
use pindesk_codec::ImagenRgba;
use pindesk_store::Catalogo;
use windows::Win32::Foundation::HWND;

/// El lado mayor de las miniaturas guardadas: nitidas a 2x en la fila.
const LADO_MINIATURA: u32 = 160;

static ALMACEN: Mutex<Option<Almacen>> = Mutex::new(None);
/// Sube cada vez que cambia algo: quien ensena la bandeja la relee.
static VERSION: AtomicU64 = AtomicU64::new(1);
/// Las ventanas que ensenan la bandeja: se las despierta al cambiar.
static VIGILANTES: Mutex<Vec<isize>> = Mutex::new(Vec::new());

/// `<datos>\bandeja`.
pub(crate) fn carpeta() -> PathBuf {
    crate::biblioteca_figuras::raiz_de_datos().join("bandeja")
}

fn ahora() -> u64 {
    pindesk_shell::entorno::ahora_utc_ms().max(0) as u64
}

fn limites() -> Limites {
    Limites::default()
}

/// Con la bandeja abierta (la primera vez se lee del disco, se barre lo
/// huerfano y se limpia lo pasado de los limites).
fn con<T>(f: impl FnOnce(&mut Almacen) -> T) -> T {
    let mut g = ALMACEN.lock().unwrap_or_else(|e| e.into_inner());
    let a = g.get_or_insert_with(|| {
        let mut a = Almacen::abrir(carpeta());
        let barridos = a.barrer();
        let idos = a.limpiar(ahora(), &limites());
        if barridos + idos > 0 {
            tracing::info!(barridos, idos, "bandeja: limpiada al abrir");
            guardar(&a);
        }
        a
    });
    f(a)
}

fn guardar(a: &Almacen) {
    if let Err(err) = a.guardar() {
        tracing::warn!(?err, "bandeja: no se pudo guardar el historial");
    }
}

/// Algo cambio: sube la version y despierta a quien la ensena.
fn cambio() {
    VERSION.fetch_add(1, Ordering::Relaxed);
    let v = VIGILANTES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    for h in v {
        pindesk_shell::overlay::despertar(h);
    }
}

/// La version de ahora: si no es la que se vio, releer [`filas`].
pub(crate) fn version() -> u64 {
    VERSION.load(Ordering::Relaxed)
}

/// La ventana `hwnd` ensena la bandeja: se la despierta al cambiar.
pub(crate) fn vigilar(hwnd: isize) {
    let mut v = VIGILANTES.lock().unwrap_or_else(|e| e.into_inner());
    if !v.contains(&hwnd) {
        v.push(hwnd);
    }
}

pub(crate) fn dejar_de_vigilar(hwnd: isize) {
    VIGILANTES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|h| *h != hwnd);
}

/// **Una ventana de visor** con la bandeja en su barra: lo que se suelte
/// encima (ficheros, imagenes, textos) llega como ficheros soltados, y se
/// la despierta al cambiar la bandeja.
pub(crate) fn en_el_visor(hwnd: HWND) {
    if !pindesk_shell::soltar_encima::aceptar_arrastre_de_fuera_con_todo(hwnd) {
        tracing::debug!("bandeja: el visor no acepta arrastres de fuera");
    }
    vigilar(hwnd.0 as isize);
}

/// Antes de cerrar la ventana del visor.
pub(crate) fn fuera_del_visor(hwnd: HWND) {
    pindesk_shell::soltar_encima::dejar_arrastre_de_fuera(hwnd);
    dejar_de_vigilar(hwnd.0 as isize);
}

/// **Una fila** de la bandeja, lista para pintar y usar.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Fila {
    pub id: u64,
    pub nombre: String,
    pub origen: Origen,
    pub tipo: Tipo,
    /// Lo suyo (la copia o, un enlace, el original).
    pub ruta: PathBuf,
    pub miniatura: Option<PathBuf>,
    pub fijado: bool,
    pub enlace: bool,
    pub usado_ms: u64,
    /// Si lo suyo sigue ahi (un enlace a un fichero movido, no).
    pub existe: bool,
}

/// **Lo que hay**, en el orden en que se ve (lo fijado arriba, luego lo
/// ultimo guardado).
pub(crate) fn filas() -> Vec<Fila> {
    con(|a| {
        a.historial
            .en_orden()
            .into_iter()
            .map(|e| {
                let ruta = a.ruta(&e);
                Fila {
                    id: e.id,
                    tipo: e.tipo(),
                    miniatura: e.miniatura.then(|| a.ruta_miniatura(e.id)),
                    existe: ruta.exists(),
                    ruta,
                    nombre: e.nombre,
                    origen: e.origen,
                    fijado: e.fijado,
                    enlace: e.enlace,
                    usado_ms: e.usado_ms,
                }
            })
            .collect()
    })
}

// --- Guardar (en su hilo) -----------------------------------------------------

enum Trabajo {
    Ficheros(Vec<PathBuf>, Origen),
    Imagen(Arc<ImagenRgba>, Origen),
}

static TRABAJADOR: Mutex<Option<mpsc::Sender<Trabajo>>> = Mutex::new(None);

fn encargar(t: Trabajo) {
    // En las pruebas no se escribe en los datos del usuario.
    if cfg!(test) {
        return;
    }
    let mut g = TRABAJADOR.lock().unwrap_or_else(|e| e.into_inner());
    let t = match g.as_ref() {
        Some(tx) => match tx.send(t) {
            Ok(()) => return,
            Err(mpsc::SendError(t)) => t,
        },
        None => t,
    };
    let (tx, rx) = mpsc::channel::<Trabajo>();
    let lanzado = std::thread::Builder::new()
        .name("bandeja".into())
        .spawn(move || {
            let _ = pindesk_shell::prioridad::hilo_por_debajo_de_lo_normal();
            let _com = pindesk_shell::ComDelHilo::iniciar();
            while let Ok(t) = rx.recv() {
                match t {
                    Trabajo::Ficheros(rutas, origen) => {
                        for r in rutas {
                            guardar_fichero(&r, origen);
                        }
                    }
                    Trabajo::Imagen(img, origen) => guardar_imagen(&img, origen),
                }
            }
        });
    match lanzado {
        Ok(_) => {
            if tx.send(t).is_ok() {
                *g = Some(tx);
            }
        }
        Err(err) => tracing::warn!(?err, "bandeja: sin hilo"),
    }
}

/// **Guarda unos ficheros** (o carpetas) en la bandeja, en su hilo.
pub(crate) fn guardar_ficheros(rutas: Vec<PathBuf>, origen: Origen) {
    let rutas: Vec<PathBuf> = rutas.into_iter().filter(|r| r.is_absolute()).collect();
    if !rutas.is_empty() {
        encargar(Trabajo::Ficheros(rutas, origen));
    }
}

/// **Guarda una imagen** (una captura, un marco) como PNG, en su hilo.
pub(crate) fn guardar_imagen_en_la_bandeja(img: Arc<ImagenRgba>, origen: Origen) {
    encargar(Trabajo::Imagen(img, origen));
}

/// La fecha y hora local para el nombre: «2026-12-12 15.30.12».
fn sello() -> String {
    let local = pindesk_shell::entorno::ahora_utc_ms() + crate::asistente::desfase_local_ms();
    let s = local.div_euclid(1000);
    let (dias, seg) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    let (a, m, d) = pindesk_bandeja::modelo::fecha_completa(dias);
    format!(
        "{a:04}-{m:02}-{d:02} {:02}.{:02}.{:02}",
        seg / 3600,
        seg / 60 % 60,
        seg % 60
    )
}

fn textos() -> Catalogo {
    Catalogo::nuevo(crate::salida::idioma_actual())
}

/// El nombre de lo que llega sin nombre propio: «Captura 2026-12-12 ...».
fn nombre_con_sello(clave: &str, ext: &str) -> String {
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("cuando", sello());
    format!("{}.{ext}", textos().t_args(clave, &a))
}

/// Si `ruta` es lo soltado sin fichero que escribio `soltar_encima` en la
/// carpeta temporal (se renombra y luego se borra).
fn soltado_sin_fichero(ruta: &Path) -> bool {
    ruta.parent()
        == Some(
            std::env::temp_dir()
                .join("PinDesk")
                .join("soltado")
                .as_path(),
        )
}

fn guardar_fichero(ruta: &Path, origen: Origen) {
    let l = limites();
    let sin_fichero = soltado_sin_fichero(ruta);
    if !sin_fichero && let Some(id) = con(|a| a.ya_esta(ruta)) {
        con(|a| {
            a.historial.tocar(id, ahora());
            guardar(a);
        });
        cambio();
        return;
    }
    if !ruta.exists() {
        return;
    }
    if sin_fichero {
        // Un BMP de un arrastre sin fichero entra como PNG; un texto, con
        // un nombre que diga lo que es.
        let ext = ruta
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if ext != "txt"
            && let Ok(img) = pindesk_codec::cargar(ruta)
        {
            guardar_imagen(&img, origen);
        } else if let Ok(bytes) = std::fs::read(ruta) {
            let nombre = nombre_con_sello("btemp-nombre-texto", "txt");
            let r = con(|a| a.anadir_bytes(&nombre, &bytes, origen, ahora()));
            despues_de_meter(r, None);
        }
        let _ = std::fs::remove_file(ruta);
        return;
    }
    let nombre = ruta
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let enlace = Almacen::va_como_enlace(ruta, &l);
    let preparado = con(|a| a.preparar(&nombre, origen, Some(ruta), enlace, ahora()));
    let p = match preparado {
        Ok(p) => p,
        Err(err) => {
            tracing::warn!(?err, "bandeja: no se pudo preparar");
            return;
        }
    };
    let mut e = p.elemento;
    if !e.enlace {
        // Sin el candado: copiar algo grande no deja la bandeja cerrada.
        match pindesk_bandeja::almacen::copiar(ruta, &p.destino) {
            Ok(n) => e.bytes = n,
            Err(err) => {
                tracing::warn!(?err, "bandeja: no se pudo copiar");
                if let Some(dir) = p.destino.parent() {
                    let _ = std::fs::remove_dir_all(dir);
                }
                return;
            }
        }
    }
    let id = e.id;
    let mini = miniatura_de_fichero(&p.destino, e.tipo());
    con(|a| a.meter(e));
    despues_de_meter(Ok(id), mini);
}

fn guardar_imagen(img: &ImagenRgba, origen: Origen) {
    let png = match pindesk_codec::codificar_png(img) {
        Ok(p) => p,
        Err(err) => {
            tracing::warn!(?err, "bandeja: la imagen no se pudo codificar");
            return;
        }
    };
    let clave = match origen {
        Origen::Captura => "btemp-nombre-captura",
        Origen::Marco => "btemp-nombre-marco",
        _ => "btemp-nombre-imagen",
    };
    let nombre = nombre_con_sello(clave, "png");
    let r = con(|a| a.anadir_bytes(&nombre, &png, origen, ahora()));
    despues_de_meter(r, miniatura_de_imagen(img));
}

/// Con lo metido: su miniatura, la limpieza, guardar y avisar.
fn despues_de_meter(r: std::io::Result<u64>, mini: Option<ImagenRgba>) {
    let id = match r {
        Ok(id) => id,
        Err(err) => {
            tracing::warn!(?err, "bandeja: no se pudo guardar");
            return;
        }
    };
    con(|a| {
        if let Some(m) = mini {
            let ruta = a.ruta_miniatura(id);
            let hecha = ruta
                .parent()
                .is_some_and(|d| std::fs::create_dir_all(d).is_ok())
                && pindesk_codec::guardar(&m, &ruta, pindesk_codec::FormatoImagen::Png).is_ok();
            if hecha {
                a.con_miniatura(id);
            }
        }
        let idos = a.limpiar(ahora(), &limites());
        if idos > 0 {
            tracing::info!(idos, "bandeja: limpiada");
        }
        guardar(a);
    });
    cambio();
}

fn miniatura_de_imagen(img: &ImagenRgba) -> Option<ImagenRgba> {
    let (ancho, alto, pixeles) =
        pindesk_bandeja::miniatura::reducir(img.ancho, img.alto, &img.pixeles, LADO_MINIATURA)?;
    Some(ImagenRgba {
        ancho,
        alto,
        pixeles,
    })
}

/// La miniatura de un fichero: una imagen, reducida; un PDF o un video, la
/// de la Shell (la del Explorador) si la hay; lo demas, ninguna (la fila
/// lleva el logo de su tipo).
fn miniatura_de_fichero(ruta: &Path, tipo: Tipo) -> Option<ImagenRgba> {
    match tipo {
        Tipo::Imagen => pindesk_codec::cargar(ruta)
            .ok()
            .and_then(|img| miniatura_de_imagen(&img)),
        Tipo::Pdf | Tipo::Otro if ruta.is_file() => pindesk_pin::miniatura_de(ruta, LADO_MINIATURA),
        _ => None,
    }
}

// --- Lo que se hace con una fila ------------------------------------------------

/// Quita una fila (su copia se borra; un enlace no toca el original).
pub(crate) fn quitar(id: u64) {
    con(|a| {
        a.quitar(id);
        guardar(a);
    });
    cambio();
}

pub(crate) fn fijar(id: u64, si: bool) {
    con(|a| {
        a.fijar(id, si);
        guardar(a);
    });
    cambio();
}

/// Vacia el historial (lo fijado se queda). Devuelve cuantos se fueron.
pub(crate) fn vaciar() -> usize {
    let n = con(|a| {
        let n = a.vaciar();
        guardar(a);
        n
    });
    cambio();
    n
}

/// Lo suyo al portapapeles: como fichero y, si es una imagen, tambien como
/// imagen (para pegarla en un chat o en Word).
pub(crate) fn copiar(f: &Fila) -> bool {
    let una = std::slice::from_ref(&f.ruta);
    let hecho = if f.tipo == Tipo::Imagen {
        match pindesk_codec::cargar(&f.ruta) {
            Ok(img) => pindesk_codec::portapapeles::copiar_imagen_y_ficheros(&img, una),
            Err(_) => pindesk_codec::portapapeles::copiar_ficheros(una),
        }
    } else {
        pindesk_codec::portapapeles::copiar_ficheros(una)
    };
    hecho
        .map_err(|err| tracing::warn!(?err, "bandeja: no se pudo copiar"))
        .is_ok()
}

pub(crate) fn abrir(f: &Fila) -> bool {
    pindesk_shell::abrir(&f.ruta)
        .map_err(|err| tracing::warn!(?err, "bandeja: no se pudo abrir"))
        .is_ok()
}

/// **Saca una fila** a otra aplicacion con el arrastre de Windows (modal:
/// vuelve al soltar). `true` si se solto.
pub(crate) fn sacar(f: &Fila) -> bool {
    if !f.existe {
        return false;
    }
    match pindesk_pin::arrastrar(pindesk_pin::Carga::Fichero(f.ruta.clone())) {
        Ok(pindesk_pin::ResultadoArrastre::Soltado) => true,
        Ok(pindesk_pin::ResultadoArrastre::Cancelado) => false,
        Err(err) => {
            tracing::warn!(?err, "bandeja: el arrastre hacia fuera fallo");
            false
        }
    }
}

const MENU_ABRIR: u32 = 101;
const MENU_ABRIR_CON: u32 = 102;
const MENU_COPIAR: u32 = 103;
const MENU_CARPETA: u32 = 104;
const MENU_FIJAR: u32 = 105;
const MENU_QUITAR: u32 = 106;
const MENU_VACIAR: u32 = 107;

/// **El clic derecho de una fila**: abrir, abrir con, copiar, mostrar en
/// la carpeta, fijar o soltar, quitar y vaciar el historial. Devuelve el
/// aviso de lo hecho, si hay que darlo.
pub(crate) fn menu_de_fila(hwnd: HWND, f: &Fila, textos: &Catalogo) -> Option<String> {
    let entradas = vec![
        (MENU_ABRIR, textos.t("btemp-abrir"), f.existe),
        (MENU_ABRIR_CON, textos.t("btemp-abrir-con"), f.existe),
        (MENU_COPIAR, textos.t("btemp-copiar"), f.existe),
        (MENU_CARPETA, textos.t("btemp-carpeta"), f.existe),
        (
            MENU_FIJAR,
            textos.t(if f.fijado {
                "btemp-desfijar"
            } else {
                "btemp-fijar"
            }),
            true,
        ),
        (MENU_QUITAR, textos.t("btemp-quitar"), true),
        (MENU_VACIAR, textos.t("btemp-vaciar"), true),
    ];
    match pindesk_shell::menu_llano_con(hwnd, &entradas)? {
        MENU_ABRIR => {
            abrir(f);
            None
        }
        MENU_ABRIR_CON => {
            if let Err(err) = pindesk_shell::abrir_con_otra::abrir_con_otra(hwnd, &f.ruta) {
                tracing::warn!(?err, "bandeja: abrir con fallo");
            }
            None
        }
        MENU_COPIAR => copiar(f).then(|| textos.t("btemp-copiado")),
        MENU_CARPETA => {
            if let Err(err) = pindesk_shell::abrir_ubicacion(&f.ruta) {
                tracing::warn!(?err, "bandeja: no se pudo mostrar en la carpeta");
            }
            None
        }
        MENU_FIJAR => {
            fijar(f.id, !f.fijado);
            Some(textos.t(if f.fijado {
                "btemp-desfijada"
            } else {
                "btemp-fijada"
            }))
        }
        MENU_QUITAR => {
            quitar(f.id);
            Some(textos.t("btemp-quitada"))
        }
        MENU_VACIAR => preguntar_y_vaciar(hwnd, textos),
        _ => None,
    }
}

/// «Vaciar el historial», preguntando antes (lo fijado se queda).
pub(crate) fn preguntar_y_vaciar(hwnd: HWND, textos: &Catalogo) -> Option<String> {
    if !pindesk_shell::dialogo::confirmar_destructivo(
        hwnd,
        &textos.t("btemp-vaciar"),
        &textos.t("btemp-vaciar-pregunta"),
    ) {
        return None;
    }
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("n", vaciar());
    Some(textos.t_args("btemp-vaciada", &a))
}

/// Abre la carpeta de la bandeja en el Explorador.
pub(crate) fn abrir_carpeta() {
    let c = carpeta();
    let _ = std::fs::create_dir_all(&c);
    if let Err(err) = pindesk_shell::abrir(&c) {
        tracing::warn!(?err, "bandeja: no se pudo abrir su carpeta");
    }
}
