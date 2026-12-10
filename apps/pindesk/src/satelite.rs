//! **El fondo de satelite de un visor** (Android 0.256+, `planos/satelite/`;
//! el usuario: «ver cada coordenada con la vista del satelite de fondo»).
//! Las cuentas (que teselas, a que nivel, su malla en la UTM del plano, la
//! cache en disco con tope) estan en `pindesk_geom::civil::teselas`; aqui,
//! lo que necesita Windows:
//!
//! - **Las descargas**, en [`PARALELAS`] hilos, con WinHTTP (el del
//!   asistente: mismo proxy y certificados del sistema) y un agente
//!   generico, sin nada del usuario. Las del centro primero; lo que deja de
//!   verse no se pide. Sin red no pasa nada: el dibujo sigue,
//!   [`Capa::sin_red`] lo dice y se vuelve a probar al cabo de
//!   [`REINTENTO`].
//! - **La cache en disco**, en `%LOCALAPPDATA%\PinDesk\teselas-satelite`,
//!   con 200 MB de tope (se borran las que hace mas que no se usan), y en
//!   memoria las ultimas ya leidas.
//! - **Las piezas** de cada vista ([`Capa::piezas`]): cada tesela con su
//!   malla y su imagen o, mientras llega, la de un nivel mas grueso
//!   recortada (borroso un momento en vez de un hueco; y donde Esri no
//!   tiene ese nivel, un 404 con `blankTile=false`, se pide el primer
//!   antepasado que la tenga, hasta 7 niveles: `teselas::que_pedir`). Las pinta el visor
//!   de puntos con Direct2D ([`Capa::pintar`], en afines que se solapan:
//!   `teselas::afines`) y el de planos en su tarjeta, con el plano
//!   (`pindesk_cad::satelite`, que usa esta capa por [`Teselas`]).
//!
//! La fuente es Esri World Imagery; su atribucion se enseña siempre que el
//! fondo esta puesto (la pinta quien usa la capa con [`ATRIBUCION`]).

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use pindesk_cad::satelite::Teselas;
pub use pindesk_cad::satelite::{Pieza, VELO, Vista};
use pindesk_codec::imagen::ImagenRgba;
use pindesk_geom::civil::teselas::{self, CacheDeTeselas, Tesela, esri};
use pindesk_render::{Pintor, RectF};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

/// Lo que se enseña en una esquina mientras el fondo esta puesto.
pub const ATRIBUCION: &str = esri::ATRIBUCION;
/// Las descargas a la vez.
pub const PARALELAS: usize = 4;
/// Cuanto se espera para volver a pedir una que fallo.
pub const REINTENTO: Duration = Duration::from_secs(15);
/// Las teselas leidas que se guardan en memoria.
const EN_MEMORIA: usize = 320;

/// La carpeta de la cache del disco.
pub fn carpeta() -> PathBuf {
    pindesk_sistema::nombre::carpeta_local()
        .unwrap_or_else(std::env::temp_dir)
        .join("teselas-satelite")
}

#[derive(Default)]
struct Compartido {
    listas: HashMap<String, Arc<ImagenRgba>>,
    orden: VecDeque<String>,
    vacias: HashSet<String>,
    fallos: HashMap<String, Instant>,
    cola: VecDeque<Tesela>,
    en_marcha: HashSet<String>,
    sin_red: bool,
    /// Las que han llegado (para repintar).
    llegadas: u64,
    fin: bool,
}

struct Comun {
    m: Mutex<Compartido>,
    hay: Condvar,
    disco: Mutex<CacheDeTeselas>,
}

/// **La capa** de un visor: sus hilos de descarga y lo ya subido a la
/// tarjeta (los bitmaps son del hilo de la ventana).
pub struct Capa {
    comun: Arc<Comun>,
    /// Lo subido a la tarjeta, con su tamaño.
    bitmaps: HashMap<String, (ID2D1Bitmap1, (f32, f32))>,
    mallas: HashMap<String, Vec<[f64; 2]>>,
    clave_de_mallas: String,
    /// Si se esta estirando el nivel mas fino.
    pub sobremuestreo: bool,
}

impl Capa {
    /// Una capa que despierta a la ventana `hwnd` cuando llega una tesela.
    pub fn nueva(hwnd: isize) -> Capa {
        let comun = Arc::new(Comun {
            m: Mutex::new(Compartido::default()),
            hay: Condvar::new(),
            disco: Mutex::new(CacheDeTeselas::nueva(carpeta(), teselas::TOPE)),
        });
        for i in 0..PARALELAS {
            let c = comun.clone();
            let lanzado = std::thread::Builder::new()
                .name(format!("satelite-{i}"))
                .spawn(move || trabajar(&c, hwnd));
            if let Err(e) = lanzado {
                tracing::warn!(?e, "satelite: no se pudo lanzar una descarga");
            }
        }
        Capa {
            comun,
            bitmaps: HashMap::new(),
            mallas: HashMap::new(),
            clave_de_mallas: String::new(),
            sobremuestreo: false,
        }
    }

    /// Si la ultima descarga fallo por la red.
    pub fn sin_red(&self) -> bool {
        self.comun.m.lock().is_ok_and(|m| m.sin_red)
    }

    /// Si hay descargas pendientes (para repintar pronto).
    pub fn pendientes(&self) -> bool {
        self.comun
            .m
            .lock()
            .is_ok_and(|m| !m.cola.is_empty() || !m.en_marcha.is_empty())
    }

    /// Fuera lo pedido (al apagar el fondo).
    pub fn cancelar(&mut self) {
        if let Ok(mut m) = self.comun.m.lock() {
            m.cola.clear();
        }
    }

    /// **Las piezas de la vista `v`**: lo que falta, a la cola (las del
    /// centro primero; lo que ya no se ve, fuera de ella); y de cada tesela,
    /// su malla en el plano y su imagen o, si aun no llego, la de un nivel
    /// mas grueso recortada.
    pub fn piezas(&mut self, v: &Vista) -> Vec<Pieza> {
        let Some(plan) = teselas::plan(
            v.ancho,
            v.alto,
            v.metros_por_pixel,
            v.a_geo,
            esri::ZOOM_MAXIMO,
            teselas::MAX_TESELAS,
        ) else {
            return Vec::new();
        };
        self.sobremuestreo = plan.sobremuestreo;
        if v.clave != self.clave_de_mallas {
            self.mallas.clear();
            self.clave_de_mallas = v.clave.clone();
        }
        let mut listas: HashMap<String, Arc<ImagenRgba>> = HashMap::new();
        if let Ok(mut m) = self.comun.m.lock() {
            let ahora = Instant::now();
            for t in &plan.teselas {
                let k = t.clave();
                if let Some(i) = m.listas.get(&k) {
                    listas.insert(k, i.clone());
                }
            }
            // Las que faltan y, de las que la fuente no tiene a este nivel,
            // el primer antepasado que pueda tenerla (para estirar su trozo).
            let cola: VecDeque<Tesela> = teselas::que_pedir(
                &plan.teselas,
                |t| m.listas.contains_key(&t.clave()),
                |t| m.vacias.contains(&t.clave()),
                |t| {
                    let k = t.clave();
                    m.en_marcha.contains(&k)
                        || m.fallos.get(&k).is_some_and(|f| ahora - *f < REINTENTO)
                },
            )
            .into();
            // Las de mas arriba que ya esten, para el recorte borroso.
            for t in &plan.teselas {
                if let Some((p, _)) =
                    teselas::recorte_de_arriba(t, |p| m.listas.contains_key(&p.clave()))
                {
                    let k = p.clave();
                    if let Some(i) = m.listas.get(&k) {
                        listas.insert(k, i.clone());
                    }
                }
            }
            m.cola = cola;
            self.comun.hay.notify_all();
        }
        let mut piezas = Vec::with_capacity(plan.teselas.len());
        for t in &plan.teselas {
            let k = t.clave();
            let n = teselas::divisiones(t.z);
            let malla = match self.mallas.get(&k) {
                Some(m) => m.clone(),
                None => match teselas::malla(t, n, v.a_plano) {
                    Some(m) => {
                        self.mallas.insert(k.clone(), m.clone());
                        m
                    }
                    None => continue,
                },
            };
            // La suya o, si aun no llego (o la fuente no la tiene a este
            // nivel), la de uno mas grueso recortada.
            let hallada = match listas.get(&k) {
                Some(i) => Some((k.clone(), i.clone(), [0.0, 0.0, 1.0, 1.0])),
                None => teselas::recorte_de_arriba(t, |p| listas.contains_key(&p.clave()))
                    .and_then(|(p, fuente)| {
                        listas
                            .get(&p.clave())
                            .map(|i| (p.clave(), i.clone(), fuente))
                    }),
            };
            if let Some((de, imagen, fuente)) = hallada {
                piezas.push(Pieza {
                    clave: k,
                    de,
                    imagen,
                    n,
                    malla,
                    fuente,
                });
            }
        }
        piezas
    }

    /// **Pinta el fondo** de `v` con Direct2D; `a_pantalla` pasa del plano
    /// a la pantalla. Cada trozo de la malla, en afines que se solapan un
    /// pelo con su imagen (`teselas::afines`): sin rendijas ni cuñas.
    pub fn pintar(&mut self, g: &Pintor, v: &Vista, a_pantalla: &dyn Fn(f64, f64) -> (f32, f32)) {
        let piezas = self.piezas(v);
        for pz in &piezas {
            let Some((bmp, (bw, bh))) = self.bitmap(g, &pz.de, &pz.imagen) else {
                continue;
            };
            let n = pz.n;
            let p = |f: usize, c: usize| {
                let (x, y) = a_pantalla(pz.malla[f * (n + 1) + c][0], pz.malla[f * (n + 1) + c][1]);
                [x, y]
            };
            let f = pz.fuente;
            for fi in 0..n {
                for co in 0..n {
                    let celda = [
                        (f[0] + f[2] * co as f32 / n as f32) * bw,
                        (f[1] + f[3] * fi as f32 / n as f32) * bh,
                        f[2] / n as f32 * bw,
                        f[3] / n as f32 * bh,
                    ];
                    let esquinas = [p(fi, co), p(fi, co + 1), p(fi + 1, co + 1), p(fi + 1, co)];
                    for a in teselas::afines(celda, esquinas, [bw, bh]) {
                        let [x, y, ancho, alto] = a.fuente;
                        let [e0, e1, e2] = a.esquinas;
                        g.bitmap_afin(
                            &bmp,
                            RectF { x, y, ancho, alto },
                            [(e0[0], e0[1]), (e1[0], e1[1]), (e2[0], e2[1])],
                            1.0,
                        );
                    }
                }
            }
        }
        // Lo subido a la tarjeta que ya no se ve, fuera (si hay mucho).
        if self.bitmaps.len() > 3 * teselas::MAX_TESELAS {
            self.bitmaps
                .retain(|k, _| piezas.iter().any(|p| &p.de == k));
        }
    }

    fn bitmap(
        &mut self,
        g: &Pintor,
        k: &str,
        i: &ImagenRgba,
    ) -> Option<(ID2D1Bitmap1, (f32, f32))> {
        if let Some(b) = self.bitmaps.get(k) {
            return Some(b.clone());
        }
        let b = g
            .motor()
            .bitmap_desde_pixeles(i.ancho, i.alto, &i.pixeles)
            .ok()?;
        let par = (b, (i.ancho as f32, i.alto as f32));
        self.bitmaps.insert(k.to_string(), par.clone());
        Some(par)
    }
}

/// La capa, para el visor de planos (que pinta las piezas en su tarjeta).
impl Teselas for Capa {
    fn piezas(&mut self, v: &Vista) -> Vec<Pieza> {
        Capa::piezas(self, v)
    }
    fn sin_red(&self) -> bool {
        Capa::sin_red(self)
    }
    fn pendientes(&self) -> bool {
        Capa::pendientes(self)
    }
    fn cancelar(&mut self) {
        Capa::cancelar(self)
    }
    fn llegadas(&self) -> u64 {
        self.comun.m.lock().map_or(0, |m| m.llegadas)
    }
}

impl Drop for Capa {
    fn drop(&mut self) {
        if let Ok(mut m) = self.comun.m.lock() {
            m.fin = true;
            m.cola.clear();
        }
        self.comun.hay.notify_all();
    }
}

/// Lo que hace cada hilo: tomar una de la cola, leerla del disco o
/// bajarla, y dejarla lista.
fn trabajar(c: &Comun, hwnd: isize) {
    loop {
        let t = {
            let Ok(mut m) = c.m.lock() else { return };
            loop {
                if m.fin {
                    return;
                }
                if let Some(t) = m.cola.pop_front() {
                    m.en_marcha.insert(t.clave());
                    break t;
                }
                m = match c.hay.wait_timeout(m, Duration::from_secs(30)) {
                    Ok((m, _)) => m,
                    Err(_) => return,
                };
            }
        };
        let r = traer(c, &t);
        let Ok(mut m) = c.m.lock() else { return };
        let k = t.clave();
        m.en_marcha.remove(&k);
        match r {
            Ok(Some(img)) => {
                m.fallos.remove(&k);
                m.sin_red = false;
                m.listas.insert(k.clone(), Arc::new(img));
                m.llegadas += 1;
                m.orden.push_back(k);
                while m.orden.len() > EN_MEMORIA {
                    if let Some(viejo) = m.orden.pop_front() {
                        m.listas.remove(&viejo);
                    }
                }
            }
            Ok(None) => {
                m.vacias.insert(k);
            }
            Err(red) => {
                m.fallos.insert(k, Instant::now());
                if red {
                    m.sin_red = true;
                }
            }
        }
        drop(m);
        pindesk_shell::overlay::despertar(hwnd);
    }
}

/// La imagen de `t`: del disco o de la red. `Ok(None)` si la fuente no la
/// tiene (un 404); `Err(true)` sin red, `Err(false)` otro fallo.
fn traer(c: &Comun, t: &Tesela) -> Result<Option<ImagenRgba>, bool> {
    let clave = format!("{}/{}/{}/{}", esri::EN_DISCO, t.z, t.x, t.y);
    let en_disco = c.disco.lock().ok().and_then(|mut d| {
        d.leer(&clave)?;
        d.archivo(&clave)
    });
    let ruta = match en_disco {
        Some(r) => r,
        None => {
            use pindesk_ia::nube::http::{Fallo, pedir};
            let cabeceras = [("Accept", "image/jpeg,image/png,image/*".to_string())];
            let bytes = match pedir("GET", &esri::url(t), &cabeceras, &[], 4 << 20) {
                Ok(r) if !r.cuerpo.is_empty() => r.cuerpo,
                Ok(_) => return Ok(None),
                Err(Fallo::Http {
                    codigo: 400 | 404, ..
                }) => return Ok(None),
                Err(Fallo::Http { codigo, .. }) => {
                    tracing::debug!(codigo, "satelite: la fuente no dio la tesela");
                    return Err(false);
                }
                Err(Fallo::Red(e)) => {
                    tracing::debug!(%e, "satelite: sin red");
                    return Err(true);
                }
            };
            let guardada = c
                .disco
                .lock()
                .ok()
                .and_then(|mut d| d.guardar(&clave, &bytes));
            match guardada {
                Some(r) => r,
                None => {
                    // Sin disco: se lee desde un temporal.
                    let r = std::env::temp_dir().join(format!(
                        "pindesk-tesela-{}.img",
                        t.clave().replace('/', "-")
                    ));
                    std::fs::write(&r, &bytes).map_err(|_| false)?;
                    r
                }
            }
        }
    };
    match pindesk_codec::imagen::cargar(&ruta) {
        Ok(i) if i.ancho > 0 && i.alto > 0 => Ok(Some(i)),
        _ => Err(false),
    }
}
