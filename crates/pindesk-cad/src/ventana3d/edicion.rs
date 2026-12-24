//! **Editar el croquis 3D en la ventana del visor** (24-dic-2026): une la
//! mesa de dibujo ([`crate::croquis::mesa`], que es toda la logica) con el
//! raton, el teclado, el riel y los menus, rehace la malla en otro hilo y
//! guarda.
//!
//! - **Guardar** no se pide: un segundo despues del ultimo cambio, y al
//!   cerrar. Lo hace la app ([`Edicion::guardar`]), que junta lo que hubiera
//!   llegado de otro aparato; si junto algo, vuelve aqui.
//! - **Lo que llega** con la ventana abierta entra solo ([`Edicion::llegado`]).
//! - Con el boton derecho se gira, con el central se mueve y con la rueda se
//!   acerca: el izquierdo es de la herramienta.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, HMENU, MF_POPUP, MF_SEPARATOR,
};
use windows::core::PCWSTR;

use crate::convertir::rgba;
use crate::croquis::malla::{Horno, Recursos};
use crate::croquis::mesa::{
    DE_FABRICA, EnLaPaleta, Herramienta, Material, Mesa, Mirada, Mods, OPACIDADES, Orden, PINCELES,
    Pista, Plano, Tono, en_metros, paleta,
};
use crate::croquis::{Croquis, FormaDeBola, Pincel, Pt, Vista3D};
use crate::modelo::{Constructor, Modelo};
use crate::modelo3d::Modelo3d;
use crate::texto::Textos;
use crate::ventana::{CAPA_FONDO, Ev, raya, rect, redondeado_en};
use pindesk_sincro::croquis::Documento;

/// Lo que pasa al guardar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComoQuedo {
    Bien,
    /// Se junto con lo que habia llegado: esto es lo que hay ahora.
    Junto(String),
    /// Algo que decir a quien dibuja (no se pudo, o quedo en una copia).
    Aviso(String),
}

/// Lo que se puede traer de fuera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueTraer {
    Imagen,
    Modelo,
}

/// Lo traido, ya copiado donde lo busca la sincronizacion.
#[derive(Debug, Clone, PartialEq)]
pub enum Traido {
    /// Su ruta portatil y su alto entre su ancho.
    Imagen { ruta: String, proporcion: f64 },
    /// Un BIM: su malla, su nombre, su caja en metros y sus triangulos.
    Modelo {
        ruta: String,
        nombre: String,
        caja: [f64; 6],
        triangulos: usize,
    },
}

/// Pide el fichero (la ventana, por su numero, para el dialogo) y lo copia.
/// Corre en su hilo. Nada si se cancela.
pub type Traer = Arc<dyn Fn(QueTraer, isize) -> Result<Option<Traido>, String> + Send + Sync>;

/// De donde sale el croquis y como se guarda.
pub struct Edicion {
    pub documento: Documento,
    pub textos: TextosMesa,
    /// Las fotos y los modelos del croquis, para la malla.
    pub recursos: Arc<dyn Recursos>,
    pub guardar: Box<dyn FnMut(&str) -> ComoQuedo>,
    /// El croquis de ahora en el disco, si otro lo cambio desde la ultima
    /// lectura o el ultimo guardar.
    pub llegado: Box<dyn FnMut() -> Option<String>>,
    pub traer: Traer,
    /// Si abre ya editando (uno recien creado).
    pub empezar: bool,
}

/// Los textos de la mesa. Los que llevan tecla, `Nombre\tTecla`.
#[derive(Debug, Clone, Default)]
pub struct TextosMesa {
    pub editar: String,
    pub terminar: String,
    pub elegir: String,
    pub linea: String,
    pub rectangulo: String,
    pub circulo: String,
    pub lapiz: String,
    pub plano: String,
    pub suelo: String,
    pub frente: String,
    pub lado: String,
    pub hoja: String,
    pub nivel: String,
    pub color: String,
    pub deshacer: String,
    pub rehacer: String,
    pub borrar: String,
    pub duplicar: String,
    pub agrupar: String,
    pub desagrupar: String,
    pub extruir: String,
    pub girar: String,
    pub escalar: String,
    pub reflejar: String,
    pub espejo_reflejar: String,
    pub espejo_poner: String,
    pub espejo_usar: String,
    pub espejo_quitar: String,
    pub capa: String,
    pub capa_ninguna: String,
    pub capa_nueva: String,
    pub ocultar: String,
    pub ensenar: String,
    pub guardar_vista: String,
    pub todo: String,
    pub p_elegir: String,
    pub p_elegido: String,
    pub p_linea: String,
    pub p_linea_en_curso: String,
    pub p_rectangulo: String,
    pub p_circulo: String,
    pub p_lapiz: String,
    pub p_nivel: String,
    pub p_extruir: String,
    pub p_girar: String,
    pub p_escalar: String,
    pub p_espejo: String,
    pub p_sin_hoja: String,
    pub tinta: String,
    /// En el orden de [`PINCELES`].
    pub pinceles: [String; 4],
    /// En el de [`Material::TODOS`].
    pub materiales: [String; 6],
    pub tinta_guardar: String,
    pub hojas: String,
    pub hoja_plano: String,
    pub hoja_elegido: String,
    /// Bola, cilindro, cono y anillo.
    pub cuerpos: [String; 4],
    pub hoja_quitar: String,
    pub p_cuerpo: String,
    pub imagen: String,
    pub modelo: String,
    pub trayendo: String,
    pub no_traido: String,
}

/// Los numeros de las ordenes en los menus.
pub(super) const M_MESA: u32 = 8_000;
pub(super) const M_MESA_FIN: u32 = 8_400;
/// La de dibujar sin capa; detras, una por grupo.
const CAPA: u32 = 100;
/// Las hojas: del plano, de lo elegido, quitarla y, detras, los cuerpos.
const HOJA: u32 = 30;
/// Lo que se trae de fuera: una imagen y, detras, un modelo.
const IMAGEN: u32 = 38;
/// Los menus de la tinta: puntas, materiales, lo que tapa, las de fabrica,
/// guardar la puesta y las guardadas (hasta la primera capa).
const PINCEL: u32 = 40;
const MATERIAL: u32 = 45;
const OPACIDAD: u32 = 52;
const DE_CASA: u32 = 57;
const GUARDAR_TINTA: u32 = 63;
const TINTA: u32 = 64;

const CUERPOS: [FormaDeBola; 4] = [
    FormaDeBola::Bola,
    FormaDeBola::Cilindro,
    FormaDeBola::Cono,
    FormaDeBola::Anillo,
];

/// Lo que se espera desde el ultimo cambio para guardar.
const ESPERA_PARA_GUARDAR: Duration = Duration::from_millis(1000);
/// Y como mucho, si guardar tarda.
const CALMA_MAXIMA: Duration = Duration::from_secs(8);
/// Si no se pudo guardar, cuando se vuelve a probar.
const OTRA_VEZ: Duration = Duration::from_secs(5);
/// Cada cuanto se mira si llego algo.
const MIRAR: Duration = Duration::from_secs(2);

/// Lo que contesta la mesa a un evento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Respuesta {
    /// Hecho: a otra cosa.
    Comido,
    /// No es suyo.
    Sigue,
}

pub(super) struct EnMarcha {
    pub mesa: Mesa,
    t: TextosMesa,
    guardar: Box<dyn FnMut(&str) -> ComoQuedo>,
    llegado: Box<dyn FnMut() -> Option<String>>,
    /// Si se esta editando (si no, solo se ve).
    pub activa: bool,
    paleta: bool,
    /// Lo que se espera sin tocar nada para guardar: mas, cuanto mas tarda
    /// (en un croquis enorme, un cuarto de segundo).
    calma: Duration,
    /// La version que hay en el disco, y la que ya va camino de la malla.
    guardada: u64,
    pedida: u64,
    cocida: u64,
    cambio: Option<Instant>,
    vista_en: u64,
    no_antes: Option<Instant>,
    mirado: Instant,
    aviso: Option<String>,
    traer: Traer,
    /// Lo que se esta trayendo, en su hilo.
    en_camino: Option<Receiver<Result<Option<Traido>, String>>>,
    no_vino: bool,
    /// La version desde la que hay que llevar la vista a lo elegido.
    encuadrar: Option<u64>,
    /// Cambio algo de lo que se pinta encima sin tocar la ventana.
    repintar: bool,
    al_horno: Sender<(u64, Croquis)>,
    del_horno: Receiver<(u64, Modelo3d)>,
    reloj: Instant,
}

/// El nombre sin su tecla, y `Nombre (Tecla)` para un globo.
fn con_tecla(t: &str) -> String {
    match t.split_once('\t') {
        Some((n, k)) => format!("{n} ({k})"),
        None => t.to_string(),
    }
}

/// Un submenu: sus grupos de ordenes, con raya entre ellos.
///
/// # Safety
/// `m` tiene que ser un menu vivo.
unsafe fn submenu(m: HMENU, nombre: &str, grupos: &[Vec<(u32, String, bool)>]) {
    // SAFETY: lo asegura quien llama; el submenu lo destruye su padre.
    unsafe {
        let Ok(sub) = CreatePopupMenu() else { return };
        for (i, g) in grupos.iter().filter(|g| !g.is_empty()).enumerate() {
            if i > 0 {
                let _ = AppendMenuW(sub, MF_SEPARATOR, 0, PCWSTR::null());
            }
            for (id, texto, marca) in g {
                super::poner_orden(sub, M_MESA + id, texto, *marca);
            }
        }
        let v: Vec<u16> = nombre.encode_utf16().chain(std::iter::once(0)).collect();
        let _ = AppendMenuW(m, MF_POPUP, sub.0 as usize, PCWSTR(v.as_ptr()));
    }
}

impl EnMarcha {
    pub fn nueva(e: Edicion, claro: bool) -> EnMarcha {
        let (al_horno, pedidos) = channel::<(u64, Croquis)>();
        let (sale, del_horno) = channel();
        let recursos = e.recursos;
        let _ = std::thread::Builder::new()
            .name("croquis-3d-mesa".into())
            .spawn(move || {
                let mut horno = Horno::default();
                while let Ok(mut p) = pedidos.recv() {
                    // Solo el ultimo: los de en medio ya no se van a ver.
                    while let Ok(q) = pedidos.try_recv() {
                        p = q;
                    }
                    let m = horno.de_la_mesa(&p.1, &*recursos);
                    if sale.send((p.0, m)).is_err() {
                        return;
                    }
                }
            });
        EnMarcha {
            mesa: Mesa::nueva(e.documento, claro),
            t: e.textos,
            guardar: e.guardar,
            llegado: e.llegado,
            activa: e.empezar,
            paleta: false,
            calma: ESPERA_PARA_GUARDAR,
            guardada: 0,
            pedida: 0,
            cocida: 0,
            cambio: None,
            vista_en: 0,
            no_antes: None,
            mirado: Instant::now(),
            aviso: None,
            traer: e.traer,
            en_camino: None,
            no_vino: false,
            encuadrar: None,
            repintar: false,
            al_horno,
            del_horno,
            reloj: Instant::now(),
        }
    }

    /// Empezar o dejar de editar.
    pub fn alternar(&mut self) {
        self.mesa.cancelar();
        self.mesa.hacer(Orden::Con(Herramienta::Elegir));
        self.paleta = false;
        self.activa = !self.activa;
    }

    /// A medio gesto con el raton: el riel no se lo quita.
    pub fn en_gesto(&self) -> bool {
        self.activa && self.mesa.ocupada()
    }

    /// Cuanto puede dormir el bucle (ms).
    pub fn espera(&self) -> u32 {
        if self.cocida != self.mesa.version() {
            return 15;
        }
        if self.guardada != self.mesa.version() || self.en_camino.is_some() {
            return 200;
        }
        MIRAR.as_millis() as u32
    }

    /// **Una vuelta del bucle**: manda a rehacer la malla, guarda y mira si
    /// llego algo. Devuelve la malla nueva, si ya esta.
    pub fn vuelta(&mut self, m: &Mirada) -> Option<Modelo3d> {
        self.recoger(m);
        let v = self.mesa.version();
        if v != self.vista_en {
            self.vista_en = v;
            self.cambio = Some(Instant::now());
        }
        if v != self.pedida {
            self.pedida = v;
            let _ = self.al_horno.send((v, self.mesa.croquis().clone()));
        }
        if !self.mesa.ocupada() {
            let toca = self.cambio.is_none_or(|t| t.elapsed() >= self.calma)
                && self.no_antes.is_none_or(|t| Instant::now() >= t);
            if self.guardada != v {
                if toca {
                    self.guardar_ya();
                }
            } else if self.mirado.elapsed() >= MIRAR {
                self.mirado = Instant::now();
                if let Some(t) = (self.llegado)() {
                    self.releer(&t);
                    self.guardada = self.mesa.version();
                }
            }
        }
        let mut ultima = None;
        while let Ok(x) = self.del_horno.try_recv() {
            ultima = Some(x);
        }
        let (v, m) = ultima?;
        self.cocida = v;
        Some(m)
    }

    /// La caja (relativa a `origen`) a la que hay que llevar la vista, cuando
    /// ya esta su malla.
    pub fn encuadre_pedido(&mut self, origen: [f64; 3]) -> Option<[f32; 6]> {
        if self.encuadrar.is_none_or(|v| self.cocida < v) {
            return None;
        }
        self.encuadrar = None;
        let ([a, b], o) = (self.mesa.caja_de_lo_elegido()?, origen);
        Some([
            (a.x - o[0]) as f32,
            (a.y - o[1]) as f32,
            (a.z - o[2]) as f32,
            (b.x - o[0]) as f32,
            (b.y - o[1]) as f32,
            (b.z - o[2]) as f32,
        ])
    }

    /// Si hay que volver a pintar lo de encima.
    pub fn repintar(&mut self) -> bool {
        std::mem::take(&mut self.repintar)
    }

    /// Pide algo de fuera, en su hilo: leer un fichero grande tarda.
    fn pedir(&mut self, que: QueTraer, hwnd: HWND) {
        if self.en_camino.is_some() {
            return;
        }
        let (tx, rx) = channel();
        let (traer, ventana) = (self.traer.clone(), hwnd.0 as isize);
        let hilo = std::thread::Builder::new()
            .name("croquis-3d-traer".into())
            .spawn(move || {
                let _ = tx.send(traer(que, ventana));
            });
        self.no_vino = hilo.is_err();
        self.en_camino = hilo.is_ok().then_some(rx);
        self.repintar = true;
    }

    /// Lo que ya llego, a la mesa.
    fn recoger(&mut self, m: &Mirada) {
        use std::sync::mpsc::TryRecvError;
        let Some(rx) = &self.en_camino else { return };
        // Con un gesto a medias no se le cambia la mesa de debajo.
        if self.mesa.ocupada() {
            return;
        }
        let r = match rx.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("se corto".into()),
        };
        self.en_camino = None;
        self.repintar = true;
        match r {
            Ok(Some(Traido::Imagen { ruta, proporcion })) => {
                self.mesa.poner_imagen(&ruta, proporcion, m);
            }
            Ok(Some(Traido::Modelo {
                ruta,
                nombre,
                caja,
                triangulos,
            })) => {
                self.mesa.poner_modelo(&ruta, &nombre, caja, triangulos, m);
                // Un edificio no cabe en lo que se estuviera mirando.
                self.encuadrar = Some(self.mesa.version());
            }
            Ok(None) => {}
            Err(e) => {
                tracing::warn!(%e, "croquis: no se pudo traer");
                self.no_vino = true;
            }
        }
    }

    fn releer(&mut self, texto: &str) {
        match Documento::de_texto(texto) {
            Ok(d) => self.mesa.releer(d),
            Err(e) => tracing::warn!(%e, "croquis: lo que llego no se entiende"),
        }
    }

    pub fn guardar_ya(&mut self) {
        let v = self.mesa.version();
        if self.guardada == v {
            return;
        }
        let empieza = Instant::now();
        let como = (self.guardar)(&self.mesa.documento().texto());
        self.calma = (empieza.elapsed() * 12).clamp(ESPERA_PARA_GUARDAR, CALMA_MAXIMA);
        match como {
            ComoQuedo::Bien => {
                self.guardada = v;
                self.aviso = None;
                self.no_antes = None;
            }
            ComoQuedo::Junto(t) => {
                self.releer(&t);
                self.guardada = self.mesa.version();
                self.aviso = None;
                self.no_antes = None;
            }
            ComoQuedo::Aviso(t) => {
                self.aviso = Some(t);
                self.no_antes = Some(Instant::now() + OTRA_VEZ);
            }
        }
    }

    /// Las vistas guardadas de ahora.
    pub fn vistas(&self) -> &[Vista3D] {
        &self.mesa.croquis().vistas
    }

    // ---- el riel y los menus

    /// Los botones del riel, editando.
    pub fn botones(&self) -> Vec<&'static str> {
        vec![
            "editar",
            "cr-elegir",
            "cr-linea",
            "cr-rectangulo",
            "cr-circulo",
            "cr-lapiz",
            "cr-plano",
            "cr-color",
            "cr-deshacer",
            "cr-rehacer",
            "cr-borrar",
        ]
    }

    pub fn activo(&self, boton: &str) -> bool {
        let con = |h| self.mesa.herramienta == h;
        match boton {
            "editar" => self.activa,
            "cr-elegir" => con(Herramienta::Elegir),
            "cr-linea" => con(Herramienta::Linea),
            "cr-rectangulo" => con(Herramienta::Rectangulo),
            "cr-circulo" => con(Herramienta::Circulo),
            "cr-lapiz" => con(Herramienta::Lapiz),
            "cr-plano" => con(Herramienta::Nivel),
            "cr-color" => self.paleta,
            _ => false,
        }
    }

    pub fn globo(&self, boton: &str) -> Option<String> {
        let t = &self.t;
        Some(con_tecla(match boton {
            "editar" if self.activa => &t.terminar,
            "editar" => &t.editar,
            "cr-elegir" => &t.elegir,
            "cr-linea" => &t.linea,
            "cr-rectangulo" => &t.rectangulo,
            "cr-circulo" => &t.circulo,
            "cr-lapiz" => &t.lapiz,
            "cr-plano" => &t.plano,
            "cr-color" => &t.color,
            "cr-deshacer" => &t.deshacer,
            "cr-rehacer" => &t.rehacer,
            "cr-borrar" => &t.borrar,
            _ => return None,
        }))
    }

    /// Un boton del riel (`caja`, la suya).
    pub fn pulsar(&mut self, boton: &str, hwnd: HWND, caja: [f64; 4]) {
        let o = match boton {
            "cr-elegir" => Orden::Con(Herramienta::Elegir),
            "cr-linea" => Orden::Con(Herramienta::Linea),
            "cr-rectangulo" => Orden::Con(Herramienta::Rectangulo),
            "cr-circulo" => Orden::Con(Herramienta::Circulo),
            "cr-lapiz" => Orden::Con(Herramienta::Lapiz),
            "cr-deshacer" => Orden::Deshacer,
            "cr-rehacer" => Orden::Rehacer,
            "cr-borrar" => Orden::Borrar,
            "cr-color" => {
                self.paleta = !self.paleta;
                return;
            }
            "cr-plano" => {
                let v = self.de_planos();
                super::menu_del_riel(hwnd, caja, |m| {
                    for (id, texto, marca) in &v {
                        // SAFETY: el menu que se esta llenando.
                        unsafe { super::poner_orden(m, M_MESA + id, texto, *marca) };
                    }
                });
                return;
            }
            _ => return,
        };
        self.mesa.hacer(o);
    }

    fn de_planos(&self) -> Vec<(u32, &str, bool)> {
        let (t, p) = (&self.t, self.mesa.plano);
        let mut v = vec![
            (0, t.suelo.as_str(), p == Plano::Suelo),
            (1, t.frente.as_str(), p == Plano::Frente),
            (2, t.lado.as_str(), p == Plano::Lado),
        ];
        if !self.mesa.croquis().laminas.is_empty() {
            v.push((3, t.hoja.as_str(), p == Plano::Hoja));
        }
        v.push((4, t.nivel.as_str(), false));
        v
    }

    /// El menu del clic derecho, editando.
    pub fn menu(&self, hwnd: HWND) {
        let t = &self.t;
        let hay = !self.mesa.elegidos().is_empty();
        let mut grupos: Vec<Vec<(u32, &str, bool)>> = Vec::new();
        if hay {
            grupos.push(vec![
                (10, &t.duplicar, false),
                (11, &t.agrupar, false),
                (12, &t.desagrupar, false),
                (23, &t.girar, false),
                (24, &t.escalar, false),
                (25, &t.reflejar, false),
                (21, &t.extruir, false),
                (13, &t.ocultar, false),
                (14, &t.borrar, false),
            ]);
        }
        let mut otras: Vec<(u32, &str, bool)> = Vec::new();
        if self.mesa.puede_deshacer() {
            otras.push((15, &t.deshacer, false));
        }
        if self.mesa.puede_rehacer() {
            otras.push((16, &t.rehacer, false));
        }
        otras.push((17, &t.todo, false));
        otras.push((18, &t.ensenar, false));
        grupos.push(otras);
        // El espejo del croquis: uno, y se dibuja con el o sin el.
        let mut de_espejo: Vec<(u32, &str, bool)> = Vec::new();
        if self.mesa.croquis().espejo.is_some() {
            if hay {
                de_espejo.push((26, &t.espejo_reflejar, false));
            }
            de_espejo.push((27, &t.espejo_usar, self.mesa.espejo().is_some()));
            de_espejo.push((28, &t.espejo_quitar, false));
        }
        if !hay {
            de_espejo.push((25, &t.espejo_poner, false));
        }
        grupos.push(de_espejo);
        grupos.push(self.de_planos());
        if self.en_camino.is_none() {
            grupos.push(vec![
                (IMAGEN, &t.imagen, false),
                (IMAGEN + 1, &t.modelo, false),
            ]);
        }
        grupos.push(vec![
            (19, &t.guardar_vista, false),
            (20, &t.terminar, false),
        ]);
        // SAFETY: menu propio que se destruye antes de salir.
        unsafe {
            let Ok(m) = CreatePopupMenu() else { return };
            for (i, g) in grupos.iter().enumerate() {
                if i > 0 {
                    let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
                }
                for (id, texto, marca) in g {
                    super::poner_orden(m, M_MESA + id, texto, *marca);
                }
            }
            submenu(m, &t.tinta, &self.de_tintas());
            submenu(m, &t.hojas, &self.de_hojas());
            // En que capa se dibuja.
            let puesta = self.mesa.capa();
            let mut capas = vec![(CAPA, t.capa_ninguna.clone(), puesta.is_none())];
            for (i, g) in self.capas().enumerate() {
                let suya = puesta == Some(&g.id);
                capas.push((CAPA + 1 + i as u32, g.nombre.clone(), suya));
            }
            let nueva = vec![(22, t.capa_nueva.clone(), false)];
            submenu(m, &t.capa, &[capas, nueva]);
            crate::ventana::sacar_menu(m, hwnd, None);
            let _ = DestroyMenu(m);
        }
    }

    fn de_hojas(&self) -> [Vec<(u32, String, bool)>; 2] {
        let t = &self.t;
        let mut v = vec![(HOJA, t.hoja_plano.clone(), false)];
        if !self.mesa.elegidos().is_empty() {
            v.push((HOJA + 1, t.hoja_elegido.clone(), false));
        }
        let cuerpos = t.cuerpos.iter().enumerate();
        v.extend(cuerpos.map(|(i, n)| (HOJA + 3 + i as u32, n.clone(), false)));
        let quitar = !self.mesa.croquis().laminas.is_empty();
        let quitar = quitar.then(|| (HOJA + 2, t.hoja_quitar.clone(), false));
        [v, quitar.into_iter().collect()]
    }

    /// Como se llama una tinta: su punta, su material, lo gorda que es y lo
    /// que tapa.
    fn nombre_de_tinta(&self, p: Pincel, m: Material, grosor: f64, opacidad: f64) -> String {
        let k = PINCELES.iter().position(|x| *x == p).unwrap_or(0);
        let j = Material::TODOS.iter().position(|x| *x == m).unwrap_or(0);
        let (p, m) = (&self.t.pinceles[k], &self.t.materiales[j]);
        format!("{p} · {m} · {grosor:.0} · {:.0} %", opacidad * 100.0)
    }

    fn de_tintas(&self) -> [Vec<(u32, String, bool)>; 5] {
        let (t, puesta) = (&self.t, self.mesa.punta());
        let pinceles = (PINCEL..).zip(PINCELES).zip(&t.pinceles);
        let materiales = (MATERIAL..).zip(Material::TODOS).zip(&t.materiales);
        let fabrica = (DE_CASA..).zip(DE_FABRICA);
        let mut suyas: Vec<_> = (TINTA..CAPA)
            .zip(self.mesa.tintas())
            .map(|(id, (_, p, color, g))| {
                let n = self.nombre_de_tinta(p.pincel, p.material(), g, p.opacidad);
                (id, format!("{n} · {color}"), false)
            })
            .collect();
        suyas.push((GUARDAR_TINTA, t.tinta_guardar.clone(), false));
        [
            pinceles
                .map(|((id, p), n)| (id, n.clone(), p == puesta.pincel))
                .collect(),
            materiales
                .map(|((id, m), n)| (id, n.clone(), m == puesta.material()))
                .collect(),
            (OPACIDAD..)
                .zip(OPACIDADES)
                .map(|(id, o)| (id, format!("{:.0} %", o * 100.0), o == puesta.opacidad))
                .collect(),
            fabrica
                .map(|(id, (p, m, g, o))| (id, self.nombre_de_tinta(p, m, g, o), false))
                .collect(),
            suyas,
        ]
    }

    /// Las capas que caben en el menu.
    fn capas(&self) -> impl Iterator<Item = &crate::croquis::Grupo3D> {
        let caben = (M_MESA_FIN - M_MESA - CAPA - 1) as usize;
        self.mesa.croquis().grupos.iter().take(caben)
    }

    /// Una orden de los menus. Devuelve si hay que dejar de editar.
    pub fn orden(&mut self, id: u32, m: &Mirada, hwnd: HWND) -> bool {
        let o = match id {
            IMAGEN => {
                self.pedir(QueTraer::Imagen, hwnd);
                return false;
            }
            n if n == IMAGEN + 1 => {
                self.pedir(QueTraer::Modelo, hwnd);
                return false;
            }
            0 => Orden::Sobre(Plano::Suelo),
            1 => Orden::Sobre(Plano::Frente),
            2 => Orden::Sobre(Plano::Lado),
            3 => Orden::Sobre(Plano::Hoja),
            4 => Orden::Con(Herramienta::Nivel),
            10 => Orden::Duplicar,
            11 => Orden::Agrupar,
            12 => Orden::Desagrupar,
            13 => Orden::Ocultar,
            14 => Orden::Borrar,
            15 => Orden::Deshacer,
            16 => Orden::Rehacer,
            17 => Orden::Todo,
            18 => Orden::Ensenar,
            19 => {
                self.mesa.guardar_vista(m);
                return false;
            }
            20 => return true,
            21 => Orden::Con(Herramienta::Extruir),
            22 => Orden::CapaNueva,
            23 => Orden::Con(Herramienta::Girar),
            24 => Orden::Con(Herramienta::Escalar),
            25 => Orden::Con(Herramienta::Espejo),
            26 => Orden::EnElEspejo,
            27 => Orden::ConElEspejo(self.mesa.espejo().is_none()),
            28 => Orden::QuitarElEspejo,
            HOJA => Orden::HojaDelPlano,
            n if n == HOJA + 1 => Orden::HojaDeLoElegido,
            n if n == HOJA + 2 => Orden::QuitarHoja,
            n if (HOJA + 3..HOJA + 7).contains(&n) => {
                Orden::Cuerpo(CUERPOS[(n - HOJA - 3) as usize])
            }
            n if (PINCEL..PINCEL + 4).contains(&n) => {
                Orden::Pincel(PINCELES[(n - PINCEL) as usize])
            }
            n if (MATERIAL..MATERIAL + 6).contains(&n) => {
                Orden::Material(Material::TODOS[(n - MATERIAL) as usize])
            }
            n if (OPACIDAD..OPACIDAD + 4).contains(&n) => {
                Orden::Opacidad(OPACIDADES[(n - OPACIDAD) as usize])
            }
            n if (DE_CASA..DE_CASA + 5).contains(&n) => Orden::DeFabrica((n - DE_CASA) as usize),
            GUARDAR_TINTA => Orden::GuardarTinta,
            n if (TINTA..CAPA).contains(&n) => {
                let v = self.mesa.tintas();
                let Some(x) = v.get((n - TINTA) as usize) else {
                    return false;
                };
                Orden::Tinta(x.0.clone())
            }
            CAPA => Orden::EnLaCapa(None),
            n if n > CAPA => {
                let g = self.capas().nth((n - CAPA - 1) as usize);
                Orden::EnLaCapa(g.map(|g| g.id.clone()))
            }
            _ => return false,
        };
        self.mesa.hacer(o);
        false
    }

    // ---- el raton y el teclado

    pub fn evento(&mut self, ev: &Ev, m: &Mirada, arrastrando: bool) -> Respuesta {
        // SAFETY: lee el estado de las teclas.
        let tecla = |vk: u16| unsafe { GetKeyState(i32::from(vk)) } < 0;
        let mods = Mods {
            mayus: tecla(VK_SHIFT.0),
            ctrl: tecla(VK_CONTROL.0),
        };
        let ahora = self.reloj.elapsed().as_secs_f64();
        let pt = |x: i32, y: i32| Pt {
            x: f64::from(x),
            y: f64::from(y),
        };
        let come = |si: bool| {
            if si {
                Respuesta::Comido
            } else {
                Respuesta::Sigue
            }
        };
        match *ev {
            // Girando o moviendo la vista, el raton es de ella.
            Ev::Mover(..) if arrastrando => Respuesta::Sigue,
            Ev::Mover(x, y) => come(self.mesa.mover(pt(x, y), m, mods, ahora)),
            Ev::Bajar(x, y, 0) | Ev::Doble(x, y) => {
                self.no_vino = false;
                if self.paleta {
                    let (fondo, v) = self.caja_de_la_paleta(m);
                    let p = pt(x, y);
                    let en = |k: &[f64; 4]| p.x >= k[0] && p.x < k[2] && p.y >= k[1] && p.y < k[3];
                    if en(&fondo) {
                        match v.into_iter().find(|(k, _)| en(k)).map(|x| x.1) {
                            Some(EnLaPaleta::Color(c)) => self.mesa.hacer(Orden::Color(c)),
                            Some(EnLaPaleta::Grosor(g)) => self.mesa.hacer(Orden::Grosor(g)),
                            Some(EnLaPaleta::Pincel(p)) => self.mesa.hacer(Orden::Pincel(p)),
                            Some(EnLaPaleta::Material(m)) => self.mesa.hacer(Orden::Material(m)),
                            Some(EnLaPaleta::Opacidad(o)) => self.mesa.hacer(Orden::Opacidad(o)),
                            None => false,
                        };
                        return Respuesta::Comido;
                    }
                    self.paleta = false;
                }
                if matches!(ev, Ev::Doble(..)) {
                    self.mesa.doble(pt(x, y), m, mods, ahora);
                } else {
                    self.mesa.bajar(pt(x, y), m, mods, ahora);
                }
                Respuesta::Comido
            }
            Ev::Subir(x, y, 0) => {
                self.mesa.subir(pt(x, y), m, mods);
                Respuesta::Comido
            }
            Ev::Tecla(0x1B) if self.paleta => {
                self.paleta = false;
                Respuesta::Comido
            }
            Ev::Tecla(vk) => {
                // Ctrl+S: ya, aunque se guarde solo.
                if mods.ctrl && vk == u32::from(b'S') {
                    self.no_antes = None;
                    self.guardar_ya();
                    return Respuesta::Comido;
                }
                come(self.mesa.tecla(vk, mods).is_some())
            }
            Ev::Caracter(c) => {
                if let Some(c) = char::from_u32(c) {
                    self.mesa.caracter(c);
                }
                Respuesta::Comido
            }
            _ => Respuesta::Sigue,
        }
    }

    // ---- lo que se pinta encima

    fn caja_de_la_paleta(&self, m: &Mirada) -> ([f64; 4], Vec<([f64; 4], EnLaPaleta)>) {
        let e = m.escala;
        let botones = self.botones();
        let k = botones.iter().position(|b| *b == "cr-color").unwrap_or(0);
        let boton = crate::ventana::riel_cajas(m.ancho, e, botones.len())
            .and_then(|(isla, c)| Some((isla[0], c.get(k)?[1])));
        let (x, y) = boton.unwrap_or((m.ancho as f64, 0.0));
        let colores = self.mesa.colores();
        let (_, v) = paleta(&colores, 0.0, 0.0, e);
        let alto = v.iter().map(|c| c.0[3]).fold(0.0, f64::max);
        // Que no se salga por abajo en una ventana baja.
        let y = y.min(m.alto as f64 - alto - 12.0 * e).max(0.0);
        paleta(&colores, x - 8.0 * e, y, e)
    }

    pub fn pintar(&self, textos: &mut Textos, m: &Mirada, claro: bool) -> Modelo {
        let mut c = Constructor::nuevo();
        let e = m.escala;
        let d = self.mesa.dibujo(m);
        let tono = |t: Tono| match t {
            Tono::Azul => rgba(0x00, 0x60, 0xDF),
            Tono::Naranja => rgba(0xFF, 0x8A, 0x00),
            Tono::Suave if claro => (rgba(0, 0, 0) & 0x00ff_ffff) | 0x3000_0000,
            Tono::Suave => (rgba(255, 255, 255) & 0x00ff_ffff) | 0x3000_0000,
            Tono::X => rgba(0xe0, 0x31, 0x31),
            Tono::Y => rgba(0x2f, 0x9e, 0x44),
            Tono::Z => rgba(0x19, 0x71, 0xc2),
        };
        for ([a, b], t, g) in &d.rayas {
            raya(&mut c, [a.x, a.y], [b.x, b.y], *g, tono(*t));
        }
        for (p, r, t) in &d.discos {
            super::disco(&mut c, [p.x, p.y], r + 1.5 * e, rgba(255, 255, 255));
            super::disco(&mut c, [p.x, p.y], *r, tono(*t));
        }
        let (pildora, letra) = if claro {
            (0xEE1C1C1Eu32, rgba(255, 255, 255))
        } else {
            (0xEEF5F5F7u32, rgba(0x1C, 0x1C, 0x1E))
        };
        let tam = 13.0 * e;
        let mut pastilla = |c: &mut Constructor, t: &str, x: f64, y: f64| {
            let ancho = textos.medir_pantalla(t, tam);
            rect(c, x, y, x + ancho + 20.0 * e, y + 26.0 * e, pildora);
            textos.en_pantalla(
                c,
                t,
                x + 10.0 * e,
                y + 17.5 * e,
                tam,
                letra,
                x + ancho + 40.0 * e,
            );
        };
        for (p, t) in &d.rotulos {
            pastilla(&mut c, t, p.x, p.y);
        }
        let abajo = m.alto as f64 - 38.0 * e;
        let t = &self.t;
        let pista = match self.mesa.pista() {
            Pista::Elegir => t.p_elegir.clone(),
            Pista::Elegido => match self.mesa.medida_de_lo_elegido() {
                Some((largo, [x, y, z])) => {
                    let u = crate::croquis::mesa::METRO;
                    let caja = format!(
                        "{} × {} × {}",
                        en_metros(x * u),
                        en_metros(y * u),
                        en_metros(z * u)
                    );
                    match largo {
                        Some(l) => format!("{} · {caja} · {}", en_metros(l * u), t.p_elegido),
                        None => format!("{caja} · {}", t.p_elegido),
                    }
                }
                None => t.p_elegido.clone(),
            },
            Pista::Linea => t.p_linea.clone(),
            Pista::LineaEnCurso => t.p_linea_en_curso.clone(),
            Pista::Rectangulo => t.p_rectangulo.clone(),
            Pista::Circulo => t.p_circulo.clone(),
            Pista::Lapiz => t.p_lapiz.clone(),
            Pista::Nivel => t.p_nivel.clone(),
            Pista::Extruir => t.p_extruir.clone(),
            Pista::Girar => t.p_girar.clone(),
            Pista::Escalar => t.p_escalar.clone(),
            Pista::Espejo => t.p_espejo.clone(),
            Pista::Cuerpo => t.p_cuerpo.clone(),
            Pista::SinHoja => t.p_sin_hoja.clone(),
        };
        let plano = match self.mesa.plano {
            Plano::Suelo => &t.suelo,
            Plano::Frente => &t.frente,
            Plano::Lado => &t.lado,
            Plano::Hoja => &t.hoja,
        };
        pastilla(&mut c, &format!("{plano} · {pista}"), 12.0 * e, abajo);
        let de_traer = match (&self.en_camino, self.no_vino) {
            (Some(_), _) => Some(&t.trayendo),
            (None, true) => Some(&t.no_traido),
            _ => None,
        };
        for (i, a) in self.aviso.iter().chain(de_traer).enumerate() {
            pastilla(&mut c, a, 12.0 * e, abajo - 30.0 * e * (i + 1) as f64);
        }
        if self.paleta {
            self.pintar_la_paleta(&mut c, m);
        }
        c.terminar()
    }

    fn pintar_la_paleta(&self, c: &mut Constructor, m: &Mirada) {
        let e = m.escala;
        let (f, v) = self.caja_de_la_paleta(m);
        // El cristal oscuro del riel, debajo de las casillas.
        let cristal = (rgba(0x26, 0x26, 0x2c) & 0x00ff_ffff) | 0xF500_0000;
        redondeado_en(c, f[0], f[1], f[2], f[3], 8.0 * e, cristal, CAPA_FONDO);
        let blanco = rgba(255, 255, 255);
        for (k, que) in &v {
            let centro = [(k[0] + k[2]) / 2.0, (k[1] + k[3]) / 2.0];
            let punta = self.mesa.punta();
            let puesto = match que {
                EnLaPaleta::Color(t) => *t == self.mesa.color,
                EnLaPaleta::Grosor(g) => *g == self.mesa.grosor,
                EnLaPaleta::Pincel(p) => *p == punta.pincel,
                EnLaPaleta::Material(m) => *m == punta.material(),
                EnLaPaleta::Opacidad(o) => *o == punta.opacidad,
            };
            if puesto {
                // Con el cristal: en la capa de los dibujos los taparia.
                let ([x, y], r) = (centro, 14.0 * e);
                let azul = rgba(0x00, 0x60, 0xDF);
                redondeado_en(c, x - r, y - r, x + r, y + r, r, azul, CAPA_FONDO);
            }
            let en = |x: f64, y: f64| [centro[0] + x * e, centro[1] + y * e];
            match que {
                EnLaPaleta::Color(t) => {
                    let q = crate::croquis::color_de(t).unwrap_or([0.5, 0.5, 0.5, 1.0]);
                    let b = |x: f32| (x * 255.0).round() as u8;
                    super::disco(c, centro, 11.0 * e, blanco);
                    super::disco(c, centro, 10.0 * e, rgba(b(q[0]), b(q[1]), b(q[2])));
                }
                EnLaPaleta::Grosor(g) => super::disco(c, centro, (g / 1.6 + 2.5) * e, blanco),
                // La huella que deja cada punta.
                EnLaPaleta::Pincel(p) => match p {
                    Pincel::Cuadrado => {
                        let (a, b) = (en(-5.5, -5.5), en(5.5, 5.5));
                        rect(c, a[0], a[1], b[0], b[1], blanco);
                    }
                    Pincel::Cuchilla => palo(c, en(-6.0, 7.0), en(6.0, -7.0), 2.0 * e, blanco),
                    Pincel::Resaltador => {
                        let (a, b) = (en(-8.0, -3.5), en(8.0, 3.5));
                        rect(c, a[0], a[1], b[0], b[1], blanco);
                    }
                    _ => super::disco(c, centro, 6.0 * e, blanco),
                },
                EnLaPaleta::Material(m) => pintar_material(c, *m, centro, e),
                EnLaPaleta::Opacidad(o) => {
                    let tapa = (blanco & 0x00ff_ffff) | (((o * 255.0) as u32) << 24);
                    super::disco(c, centro, 8.0 * e, tapa);
                }
            }
        }
    }
}

/// Una raya hecha de puntos: las rayas de verdad van en una capa de debajo y
/// el disco de lo puesto las taparia.
fn palo(c: &mut Constructor, a: [f64; 2], b: [f64; 2], g: f64, color: u32) {
    let n = ((b[0] - a[0]).hypot(b[1] - a[1]) / (g * 0.4))
        .ceil()
        .max(1.0);
    for i in 0..=n as u32 {
        let t = f64::from(i) / n;
        let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        super::disco(c, p, g / 2.0, color);
    }
}

/// El dibujo de cada material en su casilla.
fn pintar_material(c: &mut Constructor, m: Material, centro: [f64; 2], e: f64) {
    let blanco = rgba(255, 255, 255);
    let en = |x: f64, y: f64| [centro[0] + x * e, centro[1] + y * e];
    match m {
        Material::Liso => super::disco(c, centro, 8.0 * e, blanco),
        Material::Lapiz => palo(c, en(-8.0, 3.0), en(8.0, -3.0), 1.5 * e, blanco),
        Material::Luz => {
            super::disco(c, centro, 4.0 * e, blanco);
            for k in 0..8 {
                let (s, q) = (std::f64::consts::FRAC_PI_4 * f64::from(k)).sin_cos();
                palo(
                    c,
                    en(q * 6.5, s * 6.5),
                    en(q * 9.5, s * 9.5),
                    1.5 * e,
                    blanco,
                );
            }
        }
        Material::Rayado | Material::Cruzado => {
            for x in [-5.0, 0.0, 5.0] {
                palo(c, en(x, -8.0), en(x, 8.0), 1.6 * e, blanco);
                if m == Material::Cruzado {
                    palo(c, en(-8.0, x), en(8.0, x), 1.6 * e, blanco);
                }
            }
        }
        Material::Puntos => {
            for x in [-5.0, 0.0, 5.0] {
                for y in [-5.0, 0.0, 5.0] {
                    super::disco(c, en(x, y), 1.5 * e, blanco);
                }
            }
        }
    }
}
