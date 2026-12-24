//! **Lo ultimo que se pinto de cada ventana**, para quien lo lea.
//!
//! El hilo de la ventana entrega cada fotograma; el lector pregunta desde
//! los hilos de UI Automation. Se comparte un arbol que no cambia (`Arc`): el
//! candado solo se tiene para copiar el puntero, nunca mientras se llama a
//! nadie, asi que un lector lento o colgado no puede parar la ventana.

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Instant;

use crate::Vivo;
use crate::apunte::{self, Apunte};
use crate::arbol::{Arbol, Contexto, montar};
use crate::novedades::{self, Aviso};

/// Lo que pide el lector que se haga con un elemento.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pedido {
    Pulsar,
    /// Llevar el foco a el.
    Foco,
    /// Traerlo a la vista.
    Ver,
    Escribir(String),
}

/// Las capas de una ventana: el lienzo de dibujo pinta su barra aparte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capa {
    Escena = 0,
    Interfaz = 1,
}

#[derive(Default)]
struct Adentro {
    capas: [Vec<Apunte>; 2],
    cx: Contexto,
    /// Hasta cuando se queda el anuncio en el arbol.
    anuncio_desde: Option<Instant>,
}

/// Una ventana que alguien ha preguntado.
pub struct Ventana {
    hwnd: isize,
    foto: Mutex<Arc<Arbol>>,
    dentro: Mutex<Adentro>,
    pedidos: Mutex<VecDeque<(u64, Pedido)>>,
    /// Lo que el lector escribe en una caja, hasta que se vea que es ella
    /// la que tiene el foco.
    por_escribir: Mutex<Option<(u64, String, Instant)>>,
    /// Un Tab (`true`, hacia atras) que espera al fotograma donde se sepa
    /// que hay.
    tab: Mutex<Option<bool>>,
    viva: AtomicBool,
    /// Hay quien la lea (o se anda por ella con Tab): se apunta lo pintado.
    leida: AtomicBool,
    tecleada: AtomicBool,
    con_foco: AtomicBool,
    /// Cuando se pregunto por ella la ultima vez (ms desde el arranque).
    preguntada: AtomicU64,
}

/// Lo que se queda un anuncio para quien pase por el.
const MS_DEL_ANUNCIO: u128 = 10_000;
/// Sin preguntas en este rato, se deja de apuntar.
const MS_SIN_PREGUNTAS: u64 = 60_000;
/// Los pedidos que esperan a que la ventana los atienda. Si no los atiende
/// (esta con un dialogo de Windows), los de mas se pierden.
const TOPE_DE_PEDIDOS: usize = 32;
/// Lo que se espera a que la caja pedida tenga el foco. Pasado, no se
/// escribe: seria en otra.
const MS_POR_ESCRIBIR: u128 = 2_000;

/// Cuantas ventanas se apuntan: con cero, `se_lee` no mira nada mas.
static CUANTAS: AtomicUsize = AtomicUsize::new(0);

fn registro() -> &'static Mutex<HashMap<isize, Arc<Ventana>>> {
    static R: OnceLock<Mutex<HashMap<isize, Arc<Ventana>>>> = OnceLock::new();
    R.get_or_init(Default::default)
}

/// El candado, tambien si un hilo cayo con el puesto: lo de dentro siempre
/// queda entero.
fn abrir<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn ahora_ms() -> u64 {
    static CERO: OnceLock<Instant> = OnceLock::new();
    CERO.get_or_init(Instant::now).elapsed().as_millis() as u64
}

thread_local! {
    /// Lo que se esta apuntando ahora en este hilo.
    static EN_MARCHA: Cell<Option<(isize, Capa)>> = const { Cell::new(None) };
}

/// La ventana, si alguien pregunto por ella.
pub fn de(hwnd: isize) -> Option<Arc<Ventana>> {
    if CUANTAS.load(Ordering::Acquire) == 0 {
        return None;
    }
    abrir(registro()).get(&hwnd).cloned()
}

/// La ventana, apuntandola si es la primera vez que un lector pregunta por
/// ella. La segunda mitad dice si hay que repintarla: hasta ahora no se
/// apuntaba.
pub fn preguntar(hwnd: isize, titulo: &str, ancho: f32, alto: f32) -> (Arc<Ventana>, bool) {
    let v = asegurar(hwnd, titulo, ancho, alto);
    let nueva = v.tocar();
    (v, nueva)
}

/// La ventana en el registro, sin que nadie la lea todavia.
pub fn asegurar(hwnd: isize, titulo: &str, ancho: f32, alto: f32) -> Arc<Ventana> {
    let mut r = abrir(registro());
    let v = r
        .entry(hwnd)
        .or_insert_with(|| {
            let cx = Contexto {
                titulo: titulo.to_owned(),
                ancho,
                alto,
                ..Default::default()
            };
            Arc::new(Ventana {
                hwnd,
                foto: Mutex::new(Arc::new(Arbol::vacio(&cx))),
                dentro: Mutex::new(Adentro {
                    cx,
                    ..Default::default()
                }),
                pedidos: Mutex::default(),
                por_escribir: Mutex::default(),
                tab: Mutex::default(),
                viva: AtomicBool::new(true),
                leida: AtomicBool::new(false),
                tecleada: AtomicBool::new(false),
                con_foco: AtomicBool::new(false),
                preguntada: AtomicU64::new(0),
            })
        })
        .clone();
    CUANTAS.store(r.len(), Ordering::Release);
    v
}

/// La ventana se cerro: quien la este leyendo recibe «ya no esta».
pub fn cerrar(hwnd: isize) -> Option<Arc<Ventana>> {
    if CUANTAS.load(Ordering::Acquire) == 0 {
        return None;
    }
    let mut r = abrir(registro());
    let v = r.remove(&hwnd);
    CUANTAS.store(r.len(), Ordering::Release);
    if let Some(v) = &v {
        v.viva.store(false, Ordering::Release);
        abrir(&v.pedidos).clear();
        *abrir(&v.por_escribir) = None;
    }
    v
}

/// **Empieza un fotograma de `hwnd`**, si se esta leyendo. Lo llama la
/// `Superficie` al pintar.
pub fn empezar(hwnd: isize, capa: Capa) -> bool {
    let se_lee = de(hwnd).is_some_and(|v| {
        v.repasar();
        v.se_apunta()
    });
    if se_lee {
        apunte::empezar();
        EN_MARCHA.with(|e| e.set(Some((hwnd, capa))));
    }
    se_lee
}

/// La clave del elemento al que se llego con Tab en lo que se esta pintando.
pub fn navega() -> Option<u64> {
    let (hwnd, _) = EN_MARCHA.with(Cell::get)?;
    let v = de(hwnd)?;
    let d = abrir(&v.dentro);
    d.cx.navega
}

/// Lo que pone quien habla con Windows (`pindesk-shell::narrador`).
pub struct Ganchos {
    /// Avisa al lector de lo que cambio.
    pub avisar: fn(&Arc<Ventana>, Vec<Aviso>),
    /// Si queda algun lector escuchando.
    pub hay_lector: fn() -> bool,
    /// Tras cada fotograma apuntado, en el hilo de la ventana: dar el Tab
    /// que esperaba.
    pub tras_el_fotograma: fn(&Arc<Ventana>),
}

static GANCHOS: OnceLock<Ganchos> = OnceLock::new();

pub fn poner_ganchos(g: Ganchos) {
    let _ = GANCHOS.set(g);
}

fn avisar(v: &Arc<Ventana>, avisos: &[Aviso]) {
    if let Some(g) = GANCHOS.get().filter(|_| !avisos.is_empty()) {
        (g.avisar)(v, avisos.to_vec());
    }
}

/// Acaba el fotograma empezado: monta el arbol, dice que cambio y avisa.
/// Si esperaba un Tab, ya se puede dar ([`Ventana::dar_el_tab`]).
pub fn acabar(titulo: Option<String>, tamano: Option<(f32, f32)>) -> Option<Vec<Aviso>> {
    let (hwnd, capa) = EN_MARCHA.with(Cell::take)?;
    let apuntes = apunte::acabar();
    let v = de(hwnd)?;
    let avisos = v.entregar(capa, apuntes, titulo, tamano);
    avisar(&v, &avisos);
    if let Some(g) = GANCHOS.get() {
        (g.tras_el_fotograma)(&v);
    }
    Some(avisos)
}

/// **Dice algo que no se pinta** en la ventana `hwnd` («Ana: hola», al
/// llegar un mensaje), si alguien la lee. `que` solo se llama entonces.
pub fn anunciar(hwnd: isize, vivo: Vivo, que: impl FnOnce() -> String) {
    if let Some(v) = de(hwnd).filter(|v| v.repasar()) {
        let avisos = v.anunciar(&que(), vivo);
        avisar(&v, &avisos);
    }
}

impl Ventana {
    pub fn hwnd(&self) -> isize {
        self.hwnd
    }

    pub fn viva(&self) -> bool {
        self.viva.load(Ordering::Acquire)
    }

    /// El arbol de ahora.
    pub fn foto(&self) -> Arc<Arbol> {
        abrir(&self.foto).clone()
    }

    /// Alguien pregunta: se (vuelve a) apuntar. `true` si no se hacia.
    pub fn tocar(&self) -> bool {
        self.preguntada.store(ahora_ms(), Ordering::Relaxed);
        !self.leida.swap(true, Ordering::AcqRel)
    }

    fn se_apunta(&self) -> bool {
        self.leida.load(Ordering::Acquire) || self.tecleada.load(Ordering::Acquire)
    }

    /// Si la lee un lector (y no solo se anda con Tab).
    pub fn leida(&self) -> bool {
        self.leida.load(Ordering::Acquire)
    }

    /// Si la lee un lector, mirando antes si se fue (y entonces se deja de
    /// apuntar, como si nunca hubiera estado). Para quien lo pregunta sin
    /// pintar: una ventana quieta no pasa por [`empezar`].
    pub fn repasar(&self) -> bool {
        if self.olvidada() && GANCHOS.get().is_some_and(|g| !(g.hay_lector)()) {
            self.dejar();
        }
        self.leida()
    }

    /// Hace rato que nadie pregunta: [`Ventana::repasar`] mira entonces si
    /// aun hay un lector.
    pub fn olvidada(&self) -> bool {
        self.leida()
            && ahora_ms().saturating_sub(self.preguntada.load(Ordering::Relaxed)) > MS_SIN_PREGUNTAS
    }

    /// Ya no la lee nadie.
    pub fn dejar(&self) {
        self.leida.store(false, Ordering::Release);
    }

    pub fn poner_foco(&self, si: bool) {
        self.con_foco.store(si, Ordering::Release);
    }

    pub fn con_foco(&self) -> bool {
        self.con_foco.load(Ordering::Acquire)
    }

    fn entregar(
        &self,
        capa: Capa,
        apuntes: Vec<Apunte>,
        titulo: Option<String>,
        tamano: Option<(f32, f32)>,
    ) -> Vec<Aviso> {
        let nuevo = {
            let mut d = abrir(&self.dentro);
            d.capas[capa as usize] = apuntes;
            if let Some(t) = titulo {
                d.cx.titulo = t;
            }
            if let Some((w, h)) = tamano {
                (d.cx.ancho, d.cx.alto) = (w, h);
            }
            if d.anuncio_desde
                .is_some_and(|t| t.elapsed().as_millis() > MS_DEL_ANUNCIO)
            {
                d.anuncio_desde = None;
                d.cx.anuncio = None;
            }
            montar(&[&d.capas[0], &d.capas[1]], &d.cx)
        };
        self.cambiar(nuevo)
    }

    fn cambiar(&self, nuevo: Arbol) -> Vec<Aviso> {
        let nuevo = Arc::new(nuevo);
        let viejo = std::mem::replace(&mut *abrir(&self.foto), nuevo.clone());
        if !self.leida() {
            return Vec::new();
        }
        novedades::entre(&viejo, &nuevo, self.con_foco())
    }

    /// Pone el anuncio ([`anunciar`]) y da lo que hay que avisar.
    fn anunciar(&self, dicho: &str, vivo: Vivo) -> Vec<Aviso> {
        let nuevo = {
            let mut d = abrir(&self.dentro);
            d.cx.anuncio = Some((crate::claves::sin_claves(dicho).into_owned(), vivo));
            d.anuncio_desde = Some(Instant::now());
            montar(&[&d.capas[0], &d.capas[1]], &d.cx)
        };
        self.cambiar(nuevo)
    }

    /// Apunta un pedido del lector para el hilo de la ventana. `false` si no
    /// cabe o la ventana ya no esta.
    pub fn pedir(&self, clave: u64, p: Pedido) -> bool {
        let mut cola = abrir(&self.pedidos);
        let cabe = self.viva() && cola.len() < TOPE_DE_PEDIDOS;
        if cabe {
            cola.push_back((clave, p));
        }
        cabe
    }

    pub fn tomar_pedido(&self) -> Option<(u64, Pedido)> {
        abrir(&self.pedidos).pop_front()
    }

    /// Escribir `t` en la caja `clave` cuando se vea con el foco.
    pub fn escribir_al_enfocar(&self, clave: u64, t: String) {
        *abrir(&self.por_escribir) = Some((clave, t, Instant::now()));
    }

    /// Lo que ya se puede escribir: el ultimo fotograma dice que la caja
    /// pedida es la del foco. Lo que espera demasiado se olvida.
    pub fn lo_que_se_escribe(&self) -> Option<String> {
        let mut p = abrir(&self.por_escribir);
        let (clave, _, desde) = p.as_ref()?;
        if desde.elapsed().as_millis() > MS_POR_ESCRIBIR {
            *p = None;
            return None;
        }
        if self.foto().foco().is_none_or(|f| f.clave != *clave) {
            return None;
        }
        p.take().map(|(_, t, _)| t)
    }

    /// Si hay algo esperando a [`Ventana::lo_que_se_escribe`].
    pub fn por_escribir(&self) -> bool {
        abrir(&self.por_escribir).is_some()
    }

    /// Se olvida lo que esperaba: la ventana no esta para nadie.
    pub fn no_escribir(&self) {
        *abrir(&self.por_escribir) = None;
    }

    /// Lo que tiene el foco por haber llegado con el teclado.
    pub fn navega(&self) -> Option<u64> {
        abrir(&self.dentro).cx.navega
    }

    /// Pone (o quita) el foco del teclado en un elemento. `true` si cambio.
    pub fn navegar(&self, a: Option<u64>) -> bool {
        self.tecleada.store(a.is_some(), Ordering::Release);
        let mut d = abrir(&self.dentro);
        std::mem::replace(&mut d.cx.navega, a) != a
    }

    /// Se pulso Tab: que se apunte el siguiente fotograma, aunque no haya
    /// lector, y con el se vera a donde va.
    pub fn pedir_tab(&self, atras: bool) {
        *abrir(&self.tab) = Some(atras);
        self.tecleada.store(true, Ordering::Release);
    }

    /// El Tab que esperaba: la clave a la que lleva, desde lo que tenia el
    /// foco. `None` si no esperaba ninguno o no hay a donde ir.
    pub fn dar_el_tab(&self) -> Option<u64> {
        let atras = abrir(&self.tab).take()?;
        let foto = self.foto();
        let k = foto.tab(foto.foco().map(|f| f.clave), atras);
        if k.is_none() {
            self.navegar(None);
        }
        k
    }

    /// Vuelve a montar el arbol con lo ya apuntado (cambio el foco del
    /// teclado) y dice que cambio.
    pub fn remontar(self: &Arc<Self>) {
        let nuevo = {
            let d = abrir(&self.dentro);
            montar(&[&d.capas[0], &d.capas[1]], &d.cx)
        };
        avisar(self, &self.cambiar(nuevo));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::apunte::Zona;
    use crate::{Caja, Papel, clave};

    fn pintar(hwnd: isize, nombre: &str) -> Option<Vec<Aviso>> {
        empezar(hwnd, Capa::Escena);
        apunte::zona(
            Zona::nueva(Papel::Boton, Caja::nueva(0.0, 0.0, 50.0, 20.0))
                .clave("b")
                .nombre(nombre)
                .foco(true),
        );
        acabar(None, None)
    }

    #[test]
    fn sin_preguntar_no_se_apunta_y_al_preguntar_si() {
        assert!(pintar(901, "a").is_none());
        let (v, nueva) = preguntar(901, "Una", 100.0, 100.0);
        assert!(nueva);
        assert_eq!(v.foto().elementos().len(), 1);
        v.poner_foco(true);
        let avisos = pintar(901, "a").unwrap();
        assert!(avisos.contains(&Aviso::Foco(clave("b"))), "{avisos:?}");
        assert_eq!(pintar(901, "a").unwrap(), []);
        assert_eq!(pintar(901, "b").unwrap(), [Aviso::Nombre(clave("b"))]);
        assert!(!preguntar(901, "Una", 1.0, 1.0).1);
        // Al cerrarse, quien la tenia lo sabe y ya no admite pedidos.
        assert!(v.pedir(clave("b"), Pedido::Pulsar));
        cerrar(901);
        assert!(!v.viva() && !v.pedir(clave("b"), Pedido::Pulsar));
        assert!(v.tomar_pedido().is_none());
        assert!(pintar(901, "a").is_none());
        assert_eq!(v.foto().elementos().len(), 2);
    }

    #[test]
    fn el_primer_tab_espera_a_que_se_pinte() {
        let v = asegurar(905, "", 100.0, 100.0);
        assert!(pintar(905, "a").is_none(), "sin tab ni lector no se apunta");
        v.pedir_tab(false);
        assert!(pintar(905, "a").is_some());
        let k = v.dar_el_tab();
        assert_eq!(k, Some(clave("b")));
        assert_eq!(v.dar_el_tab(), None);
        assert!(v.navegar(k));
        assert!(v.navegar(None));
        assert!(pintar(905, "a").is_none(), "y al dejarlo, tampoco");
        cerrar(905);
    }

    #[test]
    fn los_pedidos_tienen_tope() {
        let (v, _) = preguntar(902, "", 1.0, 1.0);
        for _ in 0..TOPE_DE_PEDIDOS {
            assert!(v.pedir(1, Pedido::Ver));
        }
        assert!(!v.pedir(1, Pedido::Ver));
        cerrar(902);
    }

    #[test]
    fn el_anuncio_sale_sin_repintar_y_dos_iguales_se_dicen_una_vez() {
        let (v, _) = preguntar(903, "", 100.0, 100.0);
        let k = clave("anuncio");
        assert!(
            v.anunciar("Ana: hola", Vivo::Cortes)
                .contains(&Aviso::Vivo(k))
        );
        assert_eq!(v.anunciar("Ana: hola", Vivo::Cortes), []);
        cerrar(903);
    }

    #[test]
    fn se_lee_desde_otros_hilos_mientras_se_pinta() {
        let (v, _) = preguntar(904, "", 100.0, 100.0);
        std::thread::scope(|s| {
            for _ in 0..3 {
                let v = v.clone();
                s.spawn(move || {
                    for _ in 0..2000 {
                        let f = v.foto();
                        for e in f.elementos() {
                            assert!(f.de(e.clave).is_some());
                        }
                        v.pedir(1, Pedido::Pulsar);
                    }
                });
            }
            for i in 0..500 {
                pintar(904, &i.to_string());
                while v.tomar_pedido().is_some() {}
            }
        });
        cerrar(904);
    }
}
