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
//! **En todo Windows** (13-dic-2026, el dueno: «quiero que aparezca en todo
//! Windows [...] que toda captura de pantalla y cosas que copie al
//! clipboard se muestre ahi y con un solo clic al elemento lo copie de nuevo
//! para pegarlo rapido, o pueda arrastrarlo, o pueda darle doble clic y
//! verlo como un pin»):
//!
//! - **la pestana del borde** ([`pestana`]): la misma pastilla de la barra
//!   plegada de los visores, siempre en el borde derecho del monitor
//!   principal, semitransparente; un clic despliega la ventana;
//! - **lo copiado entra solo** ([`portapapeles`]): ficheros, imagenes y
//!   textos copiados en cualquier aplicacion, salvo lo que pide no
//!   guardarse (contrasenas). Lo que la bandeja (o una captura) pone en el
//!   portapapeles lleva la marca `PinDesk.DeLaBandeja` y no vuelve a entrar;
//! - **una captura entra una sola vez**, por `pila_capturas::entrar`, que la
//!   manda aqui ([`guardar_captura`]); su imagen va al portapapeles con la
//!   marca, asi que el vigia no la guarda otra vez;
//! - **las capturas agrupadas** (la pila de capturas, fundida aqui): una
//!   tanda es UN elemento de grupo (`pindesk_bandeja::Elemento::piezas`) que
//!   se copia, se arrastra y se abre entero, y se despliega para sacar una
//!   sola. Se agrupa con «Agrupar» armado o dentro de los `icono_segundos`
//!   de la captura anterior;
//! - **las filas**: un clic copia; doble clic, como pin (el mismo camino que
//!   abrir un fichero con PinDesk, [`tomar_pines`]); Ctrl/Mayus+clic o las
//!   casillas eligen varias, que se copian, se arrastran o se quitan juntas.
//!
//! - **la seccion «Marcos»** ([`marcos`]): los marcos de los visores,
//!   aparte del historial y agrupados por documento, leidos de donde ya se
//!   guardan; sus recortes PNG, en su hilo y en una cache.
//!
//! Lo puro (el historial, los limites con su limpieza, el orden y la
//! carpeta con su `bandeja.json`) vive en `pindesk_bandeja`, con sus
//! pruebas. La carpeta es `<datos>\bandeja`; lo que tarda (copiar, la
//! miniatura) va en un hilo propio, y quien ensena la bandeja se entera por
//! [`version`] y un toque a su ventana ([`vigilar`]).

pub(crate) mod fila;
pub(crate) mod marcos;
pub(crate) mod pestana;
pub(crate) mod portapapeles;
pub(crate) mod ventana;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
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
/// La ventana principal (para los pines que se piden desde aqui).
static PRINCIPAL: AtomicIsize = AtomicIsize::new(0);
/// Los grupos desplegados (sus piezas se ven como filas debajo).
static DESPLEGADOS: Mutex<Option<HashSet<u64>>> = Mutex::new(None);

/// Los ajustes que mira la bandeja, al dia con los de `[capturas]`.
static GUARDAR_COPIADO: AtomicBool = AtomicBool::new(true);
static AGRUPAR_ENCENDIDO: AtomicBool = AtomicBool::new(true);
static DESTELLO_SEGUNDOS: AtomicU32 = AtomicU32::new(8);
/// «Agrupar» armado: cada captura se suma a la tanda hasta soltarlo.
static AGRUPANDO: AtomicBool = AtomicBool::new(false);
/// La tanda en curso (el id de su elemento), la decide el hilo de la
/// bandeja al guardar cada captura.
static TANDA: Mutex<Option<u64>> = Mutex::new(None);

/// **Arranca la bandeja en todo Windows** (una vez, al arrancar PinDesk): la
/// pestana del borde y el vigia del portapapeles, segun los ajustes.
pub(crate) fn arrancar(principal: HWND, ajustes: &pindesk_store::Capturas) {
    PRINCIPAL.store(principal.0 as isize, Ordering::Relaxed);
    ajustar(ajustes);
}

/// **Los ajustes cambiaron** (o al arrancar): la pestana sale o se va, el
/// vigia escucha o calla.
pub(crate) fn ajustar(a: &pindesk_store::Capturas) {
    GUARDAR_COPIADO.store(a.guardar_copiado, Ordering::Relaxed);
    AGRUPAR_ENCENDIDO.store(a.apilar_segundos != 0, Ordering::Relaxed);
    DESTELLO_SEGUNDOS.store(a.icono_segundos, Ordering::Relaxed);
    if a.apilar_segundos == 0 {
        armar(false);
    }
    if cfg!(test) {
        return;
    }
    if a.pestana_bandeja {
        pestana::abrir();
    } else {
        pestana::cerrar();
    }
    if a.guardar_copiado {
        portapapeles::escuchar();
    } else {
        pindesk_shell::vigia_portapapeles::callar();
    }
}

pub(crate) fn guardar_copiado() -> bool {
    GUARDAR_COPIADO.load(Ordering::Relaxed)
}

/// Si se pueden agrupar capturas (`apilar_segundos` distinto de cero).
pub(crate) fn agrupar_encendido() -> bool {
    AGRUPAR_ENCENDIDO.load(Ordering::Relaxed)
}

/// Los segundos que la pestana ensena la ultima captura (y en los que la
/// siguiente se suma a su tanda).
pub(crate) fn destello_segundos() -> u32 {
    DESTELLO_SEGUNDOS.load(Ordering::Relaxed)
}

/// Si «Agrupar» esta armado.
pub(crate) fn agrupando() -> bool {
    AGRUPANDO.load(Ordering::Relaxed)
}

/// **Arma o suelta «Agrupar»**: armado, cada captura se suma a la tanda
/// sin plazo; al soltarlo, la siguiente empieza otra.
pub(crate) fn armar(si: bool) {
    let si = si && agrupar_encendido();
    if AGRUPANDO.swap(si, Ordering::Relaxed) != si {
        if !si {
            *TANDA.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
        tracing::info!(armada = si, "bandeja: agrupar capturas");
        cambio();
    }
}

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

/// **Una fila** de la bandeja, lista para pintar y usar: un elemento o, de
/// un grupo desplegado, una de sus piezas.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Fila {
    pub id: u64,
    /// De un grupo desplegado: la pieza `k` (debajo de su grupo).
    pub pieza: Option<usize>,
    /// De un grupo: cuantas capturas lleva (0 si no es un grupo).
    pub piezas: usize,
    pub desplegada: bool,
    pub nombre: String,
    /// De un texto copiado: sus primeras palabras.
    pub extracto: Option<String>,
    /// Lo que se copia o se arrastra (las piezas de un grupo, o lo suyo).
    pub rutas: Vec<PathBuf>,
    pub origen: Origen,
    pub tipo: Tipo,
    /// Lo suyo (la copia o, un enlace, el original).
    pub ruta: PathBuf,
    pub miniatura: Option<PathBuf>,
    pub fijado: bool,
    pub enlace: bool,
    pub usado_ms: u64,
    /// Si lo suyo sigue ahi (un enlace a un fichero movido, no). De un
    /// marco, si ya esta su recorte.
    pub existe: bool,
    /// De la seccion «Marcos» ([`marcos`]): su documento y su numero (de la
    /// cabecera, cuantos tiene). `None` en el historial.
    pub marco: Option<MarcoDe>,
    /// De «Marcos»: la cabecera de un documento (su nombre), no un marco.
    pub cabecera: bool,
}

/// Un marco de un visor (o la cabecera de su documento) en la bandeja.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MarcoDe {
    pub doc: PathBuf,
    pub n: usize,
    pub clave: u64,
}

impl Fila {
    /// **La clave estable** de la fila (para elegirla y su miniatura): el
    /// id y, de una pieza, su numero.
    pub fn clave(&self) -> u64 {
        match &self.marco {
            Some(m) => m.clave,
            None => clave(self.id, self.pieza),
        }
    }

    /// Si es de la seccion «Marcos» (un marco o su cabecera).
    pub fn es_marco(&self) -> bool {
        self.marco.is_some()
    }

    /// Si es un texto copiado (se copia y se pinea como texto).
    pub fn es_texto(&self) -> bool {
        self.extracto.is_some() && self.pieza.is_none()
    }
}

/// La clave de la fila del elemento `id` (o de su pieza `k`).
pub(crate) fn clave(id: u64, pieza: Option<usize>) -> u64 {
    id.saturating_mul(4096) + pieza.map_or(0, |k| (k as u64 + 1).min(4095))
}

/// Las claves de unas filas, en su orden (sin las cabeceras de documento,
/// que no se eligen).
pub(crate) fn claves(filas: &[Fila]) -> Vec<u64> {
    filas
        .iter()
        .filter(|f| !f.cabecera)
        .map(Fila::clave)
        .collect()
}

/// Despliega o pliega un grupo (sus piezas como filas debajo).
pub(crate) fn desplegar(id: u64, si: bool) {
    {
        let mut g = DESPLEGADOS.lock().unwrap_or_else(|e| e.into_inner());
        let d = g.get_or_insert_with(HashSet::new);
        if si {
            d.insert(id);
        } else {
            d.remove(&id);
        }
    }
    cambio();
}

/// **Lo que hay**, en el orden en que se ve (lo fijado arriba, luego lo
/// ultimo guardado), con las piezas de los grupos desplegados debajo de
/// cada uno.
pub(crate) fn filas() -> Vec<Fila> {
    let desplegados = DESPLEGADOS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default();
    con(|a| {
        let mut v = Vec::new();
        for e in a.historial.en_orden() {
            let ruta = a.ruta(&e);
            let rutas = a.rutas(&e);
            let desplegada = e.es_grupo() && desplegados.contains(&e.id);
            let base = Fila {
                id: e.id,
                pieza: None,
                piezas: if e.es_grupo() { e.piezas.len() } else { 0 },
                desplegada,
                tipo: e.tipo(),
                miniatura: e.miniatura.then(|| a.ruta_miniatura(e.id)),
                existe: ruta.exists(),
                ruta,
                rutas: rutas.clone(),
                nombre: e.nombre.clone(),
                extracto: e.extracto.clone(),
                origen: e.origen,
                fijado: e.fijado,
                enlace: e.enlace,
                usado_ms: e.usado_ms,
                marco: None,
                cabecera: false,
            };
            v.push(base.clone());
            if desplegada {
                for (k, (nombre, r)) in e.piezas.iter().zip(rutas).enumerate() {
                    let mini = a.ruta_miniatura_pieza(e.id, k);
                    v.push(Fila {
                        pieza: Some(k),
                        piezas: 0,
                        desplegada: false,
                        tipo: Tipo::Imagen,
                        miniatura: mini.exists().then_some(mini),
                        existe: r.exists(),
                        ruta: r.clone(),
                        rutas: vec![r],
                        nombre: nombre.clone(),
                        extracto: None,
                        ..base.clone()
                    });
                }
            }
        }
        v
    })
}

// --- Guardar (en su hilo) -----------------------------------------------------

enum Trabajo {
    Ficheros(Vec<PathBuf>, Origen),
    Imagen(Arc<ImagenRgba>, Origen),
    /// Una captura: su PNG (uno solo) va a `destino` (la carpeta de las
    /// capturas, si la pila esta encendida) y a la bandeja, suelta o sumada
    /// a la tanda.
    Captura {
        img: Arc<ImagenRgba>,
        destino: Option<PathBuf>,
        agrupar: bool,
    },
    /// Lo copiado en otra aplicacion (el vigia del portapapeles).
    Copiado(pindesk_codec::portapapeles::CopiadoParaLaBandeja),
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
                    Trabajo::Imagen(img, origen) => {
                        guardar_imagen(&img, origen);
                    }
                    Trabajo::Captura {
                        img,
                        destino,
                        agrupar,
                    } => guardar_la_captura(&img, destino, agrupar),
                    Trabajo::Copiado(c) => portapapeles::guardar(c),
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

/// Lo copiado en otra aplicacion, a guardar en su hilo.
fn guardar_lo_copiado(c: pindesk_codec::portapapeles::CopiadoParaLaBandeja) {
    encargar(Trabajo::Copiado(c));
}

/// **Guarda una captura** (desde `pila_capturas::entrar`, la UNICA via por
/// la que entra una captura): en su hilo, el PNG a `destino` (la carpeta de
/// capturas) y a la bandeja, suelto o sumado a la tanda si `agrupar`.
pub(crate) fn guardar_captura(img: Arc<ImagenRgba>, destino: Option<PathBuf>, agrupar: bool) {
    encargar(Trabajo::Captura {
        img,
        destino,
        agrupar,
    });
}

fn guardar_la_captura(img: &Arc<ImagenRgba>, destino: Option<PathBuf>, agrupar: bool) {
    let png = match pindesk_codec::codificar_png(img) {
        Ok(p) => p,
        Err(err) => {
            tracing::warn!(?err, "bandeja: la captura no se pudo codificar");
            return;
        }
    };
    if let Some(d) = &destino {
        match std::fs::write(d, &png) {
            // Las automatizaciones «al capturar» (13-oct): con el PNG escrito.
            Ok(()) => crate::automatizaciones::motor::al_capturar(d),
            Err(err) => {
                tracing::warn!(?err, ruta = %d.display(), "una captura no se pudo guardar");
                let _ = std::fs::remove_file(d);
            }
        }
    }
    let nombre = nombre_con_sello("btemp-nombre-captura", "png");
    let tanda = if agrupar {
        *TANDA.lock().unwrap_or_else(|e| e.into_inner())
    } else {
        None
    };
    let sumada = tanda.and_then(|id| {
        con(|a| a.anadir_a_grupo(id, &nombre, &png, ahora()))
            .map_err(|err| tracing::debug!(?err, "bandeja: la tanda ya no esta"))
            .ok()
            .map(|k| (id, k))
    });
    let id = match sumada {
        Some((id, k)) => {
            if let Some(m) = miniatura_de_imagen(img) {
                let ruta = con(|a| a.ruta_miniatura_pieza(id, k));
                let _ = ruta.parent().map(std::fs::create_dir_all);
                let _ = pindesk_codec::guardar(&m, &ruta, pindesk_codec::FormatoImagen::Png);
            }
            // Un solo Ctrl+V pega la tanda entera: la ultima como imagen y
            // todas como ficheros (con la marca: ya esta en la bandeja).
            let rutas = con(|a| a.historial.get(id).map(|e| a.rutas(e)).unwrap_or_default());
            let r = pindesk_codec::portapapeles::marcado(|| {
                pindesk_codec::copiar_imagen_y_ficheros(img, &rutas)
            });
            match r {
                Ok(()) => tracing::info!(cuantas = rutas.len(), "capturas agrupadas publicadas"),
                Err(err) => tracing::warn!(?err, "la tanda no se pudo publicar"),
            }
            despues_de_meter(Ok(id), None);
            Some(id)
        }
        None => {
            let r = con(|a| a.anadir_bytes(&nombre, &png, Origen::Captura, ahora()));
            let id = r.as_ref().ok().copied();
            despues_de_meter(r, miniatura_de_imagen(img));
            id
        }
    };
    if id.is_some() {
        *TANDA.lock().unwrap_or_else(|e| e.into_inner()) = id;
        pestana::destello();
    }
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
pub(crate) fn nombre_con_sello(clave: &str, ext: &str) -> String {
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

pub(crate) fn guardar_fichero(ruta: &Path, origen: Origen) {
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
            // Un texto soltado, como uno copiado: con su extracto y sin
            // repetirse.
            let nombre = nombre_con_sello("btemp-nombre-texto", "txt");
            let texto = String::from_utf8_lossy(&bytes).into_owned();
            let r = con(|a| a.anadir_texto(&nombre, &texto, origen, ahora())).map(|(id, _)| id);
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

fn guardar_imagen(img: &ImagenRgba, origen: Origen) -> Option<u64> {
    let png = match pindesk_codec::codificar_png(img) {
        Ok(p) => p,
        Err(err) => {
            tracing::warn!(?err, "bandeja: la imagen no se pudo codificar");
            return None;
        }
    };
    let clave = match origen {
        Origen::Captura => "btemp-nombre-captura",
        Origen::Marco => "btemp-nombre-marco",
        _ => "btemp-nombre-imagen",
    };
    let nombre = nombre_con_sello(clave, "png");
    let r = con(|a| a.anadir_bytes(&nombre, &png, origen, ahora()));
    let id = r.as_ref().ok().copied();
    despues_de_meter(r, miniatura_de_imagen(img));
    id
}

/// Con lo metido: su miniatura, la limpieza, guardar y avisar.
pub(crate) fn despues_de_meter(r: std::io::Result<u64>, mini: Option<ImagenRgba>) {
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

pub(crate) fn miniatura_de_imagen(img: &ImagenRgba) -> Option<ImagenRgba> {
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

/// **Quita varias filas** de una vez: elementos enteros o piezas sueltas de
/// un grupo (las de un mismo grupo, de la ultima a la primera, para que los
/// numeros de las demas no se muevan).
pub(crate) fn quitar_filas(filas: &[&Fila]) {
    // Los marcos no se quitan desde aqui: son del documento (se quitan en
    // su visor, y entonces se van solos).
    let filas: Vec<&Fila> = filas.iter().copied().filter(|f| !f.es_marco()).collect();
    let mut piezas: Vec<(u64, usize)> = filas
        .iter()
        .filter_map(|f| f.pieza.map(|k| (f.id, k)))
        .collect();
    piezas.sort_unstable_by(|a, b| b.cmp(a));
    let enteros: HashSet<u64> = filas
        .iter()
        .filter(|f| f.pieza.is_none())
        .map(|f| f.id)
        .collect();
    con(|a| {
        for (id, k) in piezas {
            if !enteros.contains(&id) {
                a.quitar_pieza(id, k);
            }
        }
        for id in &enteros {
            a.quitar(*id);
        }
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
    *TANDA.lock().unwrap_or_else(|e| e.into_inner()) = None;
    cambio();
    n
}

/// Lo suyo al portapapeles: como fichero y, si es una imagen, tambien como
/// imagen (para pegarla en un chat o en Word); un texto copiado, como texto.
pub(crate) fn copiar(f: &Fila) -> bool {
    copiar_filas(&[f])
}

/// El texto de una fila de texto (su `.txt`).
fn texto_de(f: &Fila) -> Option<String> {
    std::fs::read(&f.ruta)
        .ok()
        .map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// **Copia varias filas a la vez** (con la marca de la bandeja, para que el
/// vigia no las guarde otra vez): solo textos, unidos por saltos de linea;
/// una imagen (o un grupo), como imagen y como ficheros; lo demas, todos
/// los ficheros en un solo `CF_HDROP`.
pub(crate) fn copiar_filas(filas: &[&Fila]) -> bool {
    let filas: Vec<&Fila> = filas.iter().copied().filter(|f| f.existe).collect();
    if filas.is_empty() {
        return false;
    }
    let hecho = pindesk_codec::portapapeles::marcado(|| {
        if filas.iter().all(|f| f.es_texto()) {
            let textos: Vec<String> = filas.iter().filter_map(|f| texto_de(f)).collect();
            return pindesk_codec::copiar_texto(&textos.join("\n"));
        }
        let rutas: Vec<PathBuf> = filas.iter().flat_map(|f| f.rutas.clone()).collect();
        let imagen = match filas.as_slice() {
            [f] if f.tipo == Tipo::Imagen => Some(f.ruta.clone()),
            [f] if f.tipo == Tipo::Grupo => f.rutas.last().cloned(),
            _ => None,
        };
        match imagen.and_then(|r| pindesk_codec::cargar(&r).ok()) {
            Some(img) => pindesk_codec::copiar_imagen_y_ficheros(&img, &rutas),
            None => pindesk_codec::copiar_ficheros(&rutas),
        }
    });
    hecho
        .map_err(|err| tracing::warn!(?err, "bandeja: no se pudo copiar"))
        .is_ok()
}

pub(crate) fn abrir(f: &Fila) -> bool {
    pindesk_shell::abrir(&f.ruta)
        .map_err(|err| tracing::warn!(?err, "bandeja: no se pudo abrir"))
        .is_ok()
}

/// Lo que se pide abrir como pin desde la bandeja (lo hace la ventana
/// principal, donde viven los pines).
pub(crate) enum PinPedido {
    /// Como al abrir unos ficheros con PinDesk (`main::abrir_ficheros`): una
    /// imagen como pin, un PDF en su lector...
    Ficheros(Vec<PathBuf>),
    /// Un texto copiado, como pin de texto (una nota).
    Texto(String),
}

static PINES: Mutex<Vec<PinPedido>> = Mutex::new(Vec::new());

/// **Abre unas filas como pin** con el previsualizador de PinDesk (doble
/// clic): se apunta y se despierta a la ventana principal.
pub(crate) fn abrir_como_pin(filas: &[&Fila]) {
    let mut pedidos = Vec::new();
    let mut rutas = Vec::new();
    for f in filas.iter() {
        if !f.existe {
            // Un marco sin recorte (o la cabecera): su documento.
            if let Some(m) = &f.marco
                && !rutas.contains(&m.doc)
            {
                rutas.push(m.doc.clone());
            }
            continue;
        }
        match f.es_texto().then(|| texto_de(f)).flatten() {
            Some(t) => pedidos.push(PinPedido::Texto(t)),
            None => rutas.extend(f.rutas.iter().cloned()),
        }
    }
    if !rutas.is_empty() {
        pedidos.push(PinPedido::Ficheros(rutas));
    }
    if pedidos.is_empty() {
        return;
    }
    PINES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .extend(pedidos);
    let h = PRINCIPAL.load(Ordering::Relaxed);
    if h != 0 {
        pindesk_shell::ventana::despertar(HWND(h as *mut _));
    }
}

/// Lo que espera a abrirse como pin (lo vacia; desde el bucle principal).
pub(crate) fn tomar_pines() -> Vec<PinPedido> {
    std::mem::take(&mut *PINES.lock().unwrap_or_else(|e| e.into_inner()))
}

/// **Saca varias filas** en un solo arrastre (todos sus ficheros en un
/// `CF_HDROP`; un texto copiado va como su `.txt`). `true` si se solto.
pub(crate) fn sacar_filas(filas: &[&Fila]) -> bool {
    let rutas: Vec<PathBuf> = filas
        .iter()
        .filter(|f| f.existe)
        .flat_map(|f| f.rutas.clone())
        .collect();
    let carga = match rutas.as_slice() {
        [] => return false,
        [una] => pindesk_pin::Carga::Fichero(una.clone()),
        _ => pindesk_pin::Carga::Ficheros(rutas),
    };
    match pindesk_pin::arrastrar(carga) {
        Ok(pindesk_pin::ResultadoArrastre::Soltado) => true,
        Ok(pindesk_pin::ResultadoArrastre::Cancelado) => false,
        Err(err) => {
            tracing::warn!(?err, "bandeja: el arrastre hacia fuera fallo");
            false
        }
    }
}

/// **Un clic en una fila** (igual en la ventana y en la barra de los
/// visores): con Ctrl, Mayus o las casillas, elegir; sin teclas, elegirla
/// sola y copiarla; el segundo de un doble clic, abrirla como pin. Devuelve
/// el aviso corto, si hay que darlo.
pub(crate) fn clic_en_fila(
    sel: &mut pindesk_ui::lista_de_la_bandeja::Seleccion,
    doble: &mut pindesk_ui::lista_de_la_bandeja::DobleClic,
    filas: &[Fila],
    k: usize,
    textos: &Catalogo,
) -> Option<String> {
    use pindesk_ui::lista_de_la_bandeja::TrasElClic;
    let f = filas.get(k)?;
    let m = pindesk_shell::entrada::modificadores_pulsados();
    let orden = claves(filas);
    let tope = u64::from(pindesk_shell::gestos::tiempo_de_doble_clic());
    let es_doble = !m.ctrl && !m.shift && doble.clic(f.clave(), ahora(), tope);
    if f.cabecera {
        // La cabecera de un documento: doble clic lo abre; no se elige.
        if es_doble {
            abrir_como_pin(&[f]);
        }
        return None;
    }
    if es_doble && !sel.casillas {
        abrir_como_pin(&[f]);
        return Some(textos.t("btemp-abierto-pin"));
    }
    match sel.clic(f.clave(), m.ctrl, m.shift, &orden) {
        TrasElClic::Copiar(_) => copiar(f).then(|| textos.t("btemp-copiado")),
        TrasElClic::Elegir => None,
    }
}

/// Las filas de unas claves, en su orden.
pub(crate) fn de_las_claves<'a>(filas: &'a [Fila], claves: &[u64]) -> Vec<&'a Fila> {
    filas
        .iter()
        .filter(|f| claves.contains(&f.clave()))
        .collect()
}

const MENU_ABRIR: u32 = 101;
const MENU_ABRIR_CON: u32 = 102;
const MENU_COPIAR: u32 = 103;
const MENU_CARPETA: u32 = 104;
const MENU_FIJAR: u32 = 105;
const MENU_QUITAR: u32 = 106;
const MENU_VACIAR: u32 = 107;
const MENU_PIN: u32 = 108;
const MENU_DESPLEGAR: u32 = 109;

/// **El clic derecho de una fila**: abrir, abrir con, copiar, mostrar en
/// la carpeta, fijar o soltar, quitar y vaciar el historial. Devuelve el
/// aviso de lo hecho, si hay que darlo.
pub(crate) fn menu_de_fila(hwnd: HWND, f: &Fila, textos: &Catalogo) -> Option<String> {
    if f.es_marco() {
        return menu_de_marco(hwnd, f, textos);
    }
    let mut entradas = vec![
        (MENU_PIN, textos.t("btemp-abrir-pin"), f.existe),
        (MENU_ABRIR, textos.t("btemp-abrir"), f.existe),
        (
            MENU_ABRIR_CON,
            textos.t("btemp-abrir-con"),
            f.existe && f.tipo != Tipo::Grupo,
        ),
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
    if f.piezas > 1 {
        let clave = if f.desplegada {
            "btemp-plegar-grupo"
        } else {
            "btemp-desplegar-grupo"
        };
        entradas.insert(1, (MENU_DESPLEGAR, textos.t(clave), true));
    }
    if f.pieza.is_some() {
        // Una pieza suelta de un grupo: no se fija aparte.
        entradas.retain(|(m, _, _)| *m != MENU_FIJAR);
    }
    match pindesk_shell::menu_llano_con(hwnd, &entradas)? {
        MENU_PIN => {
            abrir_como_pin(&[f]);
            None
        }
        MENU_DESPLEGAR => {
            desplegar(f.id, !f.desplegada);
            None
        }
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
            quitar_filas(&[f]);
            Some(textos.t("btemp-quitada"))
        }
        MENU_VACIAR => preguntar_y_vaciar(hwnd, textos),
        _ => None,
    }
}

const MENU_DOCUMENTO: u32 = 110;

/// **El clic derecho de un marco** (o de la cabecera de su documento):
/// copiarlo, abrirlo como pin, abrir su documento o mostrarlo en su
/// carpeta. Quitarlo no: se quita en su visor.
fn menu_de_marco(hwnd: HWND, f: &Fila, textos: &Catalogo) -> Option<String> {
    let m = f.marco.as_ref()?;
    let recorte = f.existe && !f.cabecera;
    let entradas = vec![
        (MENU_COPIAR, textos.t("marcos-panel-copiar"), recorte),
        (MENU_PIN, textos.t("btemp-abrir-pin"), recorte),
        (
            MENU_DOCUMENTO,
            textos.t("btemp-abrir-documento"),
            m.doc.exists(),
        ),
        (MENU_CARPETA, textos.t("btemp-carpeta"), m.doc.exists()),
    ];
    match pindesk_shell::menu_llano_con(hwnd, &entradas)? {
        MENU_COPIAR => copiar(f).then(|| textos.t("marcos-panel-copiado")),
        MENU_PIN => {
            abrir_como_pin(&[f]);
            Some(textos.t("btemp-abierto-pin"))
        }
        MENU_DOCUMENTO => {
            PINES
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(PinPedido::Ficheros(vec![m.doc.clone()]));
            let h = PRINCIPAL.load(Ordering::Relaxed);
            if h != 0 {
                pindesk_shell::ventana::despertar(HWND(h as *mut _));
            }
            None
        }
        MENU_CARPETA => {
            if let Err(err) = pindesk_shell::abrir_ubicacion(&m.doc) {
                tracing::warn!(?err, "bandeja: no se pudo mostrar en la carpeta");
            }
            None
        }
        _ => None,
    }
}

/// **El clic derecho con varias filas elegidas**: copiarlas, abrirlas como
/// pin o quitarlas todas. Devuelve el aviso de lo hecho.
pub(crate) fn menu_de_varias(hwnd: HWND, filas: &[&Fila], textos: &Catalogo) -> Option<String> {
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("n", filas.len());
    let mut entradas = vec![
        (MENU_COPIAR, textos.t_args("btemp-copiar-n", &a), true),
        (MENU_PIN, textos.t("btemp-abrir-pin"), true),
        (MENU_QUITAR, textos.t_args("btemp-quitar-n", &a), true),
    ];
    if filas.iter().all(|f| f.es_marco()) {
        // Los marcos se quitan en su visor.
        entradas.retain(|(m, _, _)| *m != MENU_QUITAR);
    }
    match pindesk_shell::menu_llano_con(hwnd, &entradas)? {
        MENU_COPIAR => copiar_filas(filas).then(|| textos.t_args("btemp-copiadas-n", &a)),
        MENU_PIN => {
            abrir_como_pin(filas);
            Some(textos.t("btemp-abierto-pin"))
        }
        MENU_QUITAR => {
            quitar_filas(filas);
            Some(textos.t_args("btemp-quitadas-n", &a))
        }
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
