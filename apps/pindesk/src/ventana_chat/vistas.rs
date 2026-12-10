//! **Lo que se ve dentro de cada burbuja, leido cuando se va a ver**
//! (9-nov-2026). Al abrir un chat se leia el lienzo de cada dibujo, cada
//! pagina anotada y cada foto con algo dibujado encima, con todas sus
//! ordenes y su grafito cocido, y se guardaba mientras el chat siguiera
//! abierto: un chat de clase con cien dibujos tardaba segundos en abrirse en
//! un i3 y dejaba decenas de megas quietos.
//!
//! - **Al abrir** solo se lee lo barato (las tablas, las carpetas, la fila de
//!   un PDF, el tamano de una foto). Lo caro queda **por leer** con un hueco
//!   que mide lo mismo: un lienzo se ensena siempre del mismo tamano y una
//!   foto con el de su cabecera, asi que al leerlo la burbuja no crece ni
//!   empuja nada.
//! - **En cada fotograma** ([`vuelta`]) se leen las que se ven (y las paginas
//!   de las carpetas que se ven) y, de dos en dos, las de dos pantallas por
//!   cada lado (`pindesk_ui::vistas_perezosas`), dentro de un tiempo.
//! - **Lo lejano se suelta** cuando no cabe en el presupuesto
//!   ([`PRESUPUESTO_VISTAS`], el `Cupo` de lo menos usado): vuelve a su hueco,
//!   con su tamano, y se lee otra vez si se vuelve a ver.
//! - **Al releer el chat** (la sincronizacion, el asistente) lo ya leido se
//!   sigue ensenando, pero queda por leer: lo que cambio en el disco se ve
//!   en cuanto vuelve a estar cerca.

use std::time::{Duration, Instant};

use pindesk_proyecto::cuaderno::{Clase, Mensaje};
use pindesk_store::Ubicacion;
use pindesk_ui::cupo::Cupo;
use pindesk_ui::vistas_perezosas as vp;

use super::{
    Abierto, Disposicion, LienzoVisto, Ojeada, area_del_historial, ficha_del_chat, leer_vista,
    lienzo_adjunto, ruta_a_la_vista, solo_la_foto,
};

/// Lo que pueden pesar las ordenes y el grafito de las vistas leidas de un
/// chat antes de soltar las de lejos. Dividido en los equipos justos
/// (`pindesk_render::memoria::presupuesto`).
const PRESUPUESTO_VISTAS: usize = 64 << 20;

/// Cuantas de las de cerca (las que aun no se ven) se leen en una vuelta.
const DE_CERCA_POR_VUELTA: usize = 2;

/// El tiempo de leer en una vuelta: pasado, lo que falte (aunque se vea,
/// con su hueco) se lee en la siguiente. Siempre se lee al menos una.
const TIEMPO_POR_VUELTA: Duration = Duration::from_millis(8);

/// Y mientras se desliza (P9): lo que se ve, y poco, que la rueda tiene que
/// ir a su ritmo.
const TIEMPO_DESLIZANDO: Duration = Duration::from_millis(2);

/// Los ms del reloj con que se mira si la vista se mueve
/// (`Desliz::notar`): uno solo para todo el hilo del chat.
fn ahora_ms() -> u64 {
    static INICIO: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    INICIO.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Apunta en la rueda (`Desliz::notar`) lo que se ve ahora del historial.
/// Devuelve si justo ahora se quedo quieta.
fn notar_el_desliz(a: &mut Abierto, d: &Disposicion, escala: u32) -> bool {
    let area = area_del_historial(d, a, escala);
    let scroll = a
        .scroll
        .unwrap_or_else(|| pindesk_ui::historial::scroll_maximo(area, a.alto.get()));
    a.desliz.notar(scroll, ahora_ms())
}

/// **Si toca volver a leer lo de cerca** (P9): la vista se acaba de quedar
/// quieta tras deslizarse. El bucle lo mira en cada vuelta y, si si, pinta
/// otra vez (y [`vuelta`] lee lo cercano que se dejo).
pub(super) fn precarga_por_reanudar(a: Option<&mut Abierto>, d: &Disposicion, escala: u32) -> bool {
    a.filter(|a| a.info.is_none())
        .is_some_and(|a| notar_el_desliz(a, d, escala))
}

/// Cuanto puede dormir el bucle hasta que la vista se de por quieta (y
/// vuelva la precarga), si se esta moviendo a mano.
pub(super) fn ms_hasta_la_precarga(a: &Abierto) -> Option<u32> {
    a.desliz.ms_hasta_quieta(ahora_ms())
}

/// Lo de un mensaje: su vista (o el hueco que la sustituye) y si falta
/// leerla.
struct Celda {
    ojeada: Option<Ojeada>,
    por_leer: bool,
}

/// **Las vistas de los mensajes**, en paralelo a `Abierto::mensajes`.
pub(super) struct Vistas {
    celdas: Vec<Celda>,
    /// Lo que pesa cada vista leida que se puede soltar, por su posicion.
    cupo: Cupo<usize>,
}

impl Default for Vistas {
    fn default() -> Self {
        Self {
            celdas: Vec::new(),
            cupo: Cupo::nuevo(pindesk_render::memoria::presupuesto(PRESUPUESTO_VISTAS)),
        }
    }
}

impl From<Vec<Option<Ojeada>>> for Vistas {
    fn from(v: Vec<Option<Ojeada>>) -> Self {
        v.into_iter().collect()
    }
}

impl FromIterator<Option<Ojeada>> for Vistas {
    /// Todas ya leidas (lo de siempre).
    fn from_iter<T: IntoIterator<Item = Option<Ojeada>>>(v: T) -> Self {
        let mut vistas = Vistas::default();
        for o in v {
            vistas.push(o);
        }
        vistas
    }
}

impl Vistas {
    /// **Al abrir el chat**: lo barato leido, lo caro con su hueco.
    pub(super) fn al_abrir(ubicacion: &Ubicacion, proyecto: &str, mensajes: &[Mensaje]) -> Self {
        let mut v = Vistas::default();
        for m in mensajes {
            v.celdas.push(al_abrir(ubicacion, proyecto, m));
        }
        v
    }

    /// **Al releer el chat**: como al abrir, pero lo que ya estaba leido de
    /// un mensaje que sigue (por su id) se queda a la vista hasta leerlo
    /// otra vez (si no, cada sincronizacion dejaria los dibujos en blanco).
    pub(super) fn al_releer(
        mut self,
        antes: &[Mensaje],
        ubicacion: &Ubicacion,
        proyecto: &str,
        mensajes: &[Mensaje],
    ) -> Self {
        let mut de_antes: std::collections::HashMap<&str, Option<Ojeada>> = antes
            .iter()
            .zip(self.celdas.iter_mut())
            .map(|(m, c)| (m.id.as_str(), c.ojeada.take()))
            .collect();
        let mut v = Vistas::default();
        for m in mensajes {
            let mut celda = al_abrir(ubicacion, proyecto, m);
            if celda.por_leer
                && let Some(Some(ya)) = de_antes.remove(m.id.as_str())
                && misma_clase(&ya, celda.ojeada.as_ref())
            {
                celda.ojeada = Some(ya);
            }
            let i = v.celdas.len();
            let peso = celda.ojeada.as_ref().map_or(0, peso_de);
            v.celdas.push(celda);
            if peso > 0 {
                let fuera = v.cupo.meter(i, peso);
                v.soltar(fuera);
            }
        }
        v
    }

    /// La vista del mensaje `i` (el hueco, si aun no se leyo).
    pub(super) fn get(&self, i: usize) -> Option<&Option<Ojeada>> {
        self.celdas.get(i).map(|c| &c.ojeada)
    }

    /// Para cambiarla en su sitio: lo que se ponga cuenta como leido.
    pub(super) fn get_mut(&mut self, i: usize) -> Option<&mut Option<Ojeada>> {
        let c = self.celdas.get_mut(i)?;
        c.por_leer = false;
        self.cupo.quitar(&i);
        Some(&mut c.ojeada)
    }

    /// Pone la vista del mensaje `i`, ya leida. Fuera de la lista, nada.
    pub(super) fn poner(&mut self, i: usize, o: Option<Ojeada>) {
        if let Some(v) = self.get_mut(i) {
            *v = o;
        }
    }

    /// La de un mensaje nuevo, al final, ya leida.
    pub(super) fn push(&mut self, o: Option<Ojeada>) {
        self.celdas.push(Celda {
            ojeada: o,
            por_leer: false,
        });
    }

    pub(super) fn len(&self) -> usize {
        self.celdas.len()
    }

    /// Si falta leer la del mensaje `i`.
    pub(super) fn por_leer(&self, i: usize) -> bool {
        self.celdas.get(i).is_some_and(|c| c.por_leer)
    }

    /// Como `Vec::retain`, por la vista (el mensaje va en paralelo).
    pub(super) fn retain(&mut self, mut queda: impl FnMut(&Option<Ojeada>) -> bool) {
        self.celdas.retain(|c| queda(&c.ojeada));
        // Las posiciones cambiaron: las cuentas, de nuevo.
        self.cupo = Cupo::nuevo(pindesk_render::memoria::presupuesto(PRESUPUESTO_VISTAS));
        for i in 0..self.celdas.len() {
            let peso = self.celdas[i].ojeada.as_ref().map_or(0, peso_de);
            if peso > 0 {
                let fuera = self.cupo.meter(i, peso);
                self.soltar(fuera);
            }
        }
    }

    /// Lo leido del mensaje `i`; suelta lo que ya no quepa (lo de lejos).
    fn leida(&mut self, i: usize, o: Option<Ojeada>) {
        let Some(c) = self.celdas.get_mut(i) else {
            return;
        };
        let peso = o.as_ref().map_or(0, peso_de);
        c.ojeada = o;
        c.por_leer = false;
        if peso > 0 {
            let fuera = self.cupo.meter(i, peso);
            self.soltar(fuera);
        } else {
            self.cupo.quitar(&i);
        }
    }

    /// Las vistas `fuera`, de vuelta a su hueco (con su tamano).
    fn soltar(&mut self, fuera: Vec<usize>) {
        for k in fuera {
            if let Some(c) = self.celdas.get_mut(k) {
                c.ojeada = c.ojeada.as_ref().and_then(hueco_de);
                c.por_leer = true;
            }
        }
    }
}

/// Lo de un mensaje al abrir: lo barato, leido; lo caro, su hueco.
fn al_abrir(ubicacion: &Ubicacion, proyecto: &str, m: &Mensaje) -> Celda {
    let leida = |ojeada| Celda {
        ojeada,
        por_leer: false,
    };
    let hueco = |ojeada| Celda {
        ojeada: Some(ojeada),
        por_leer: true,
    };
    match m.clase {
        // Una foto: su tamano de la cabecera (como siempre) y lo dibujado
        // encima despues. Con «ver el dibujo entero» lo dibujado decide el
        // tamano: entonces todo ahora, como antes.
        Some(Clase::Imagen) if solo_la_foto(m) => {
            // Recordada (`rutas_a_la_vista`): al abrir un chat con cientos de
            // fotos del movil, cada una leia el indice entero.
            match ruta_a_la_vista(ubicacion.raiz(), proyecto, m)
                .filter(|r| r.is_file())
                // Las medidas guardadas con su previa (sin abrir la foto) o,
                // si aun no esta, las de su cabecera.
                .and_then(|r| {
                    pindesk_store::cache_previas::medidas(&r)
                        .or_else(|| pindesk_codec::imagen::medidas(&r).ok())
                }) {
                Some((w, h)) => hueco(Ojeada::Foto {
                    doc: (w as f32, h as f32),
                    dibujo: Vec::new(),
                    trazos: None,
                }),
                None => leida(leer_vista(ubicacion, proyecto, m)),
            }
        }
        // Un dibujo, o una pagina con su lienzo: siempre del mismo tamano.
        Some(Clase::Dibujo) | Some(Clase::Pagina)
            if m.referencia.as_deref().is_some_and(|r| !r.is_empty()) =>
        {
            hueco(Ojeada::Lienzo(LienzoVisto {
                ordenes: Vec::new(),
                grafitos: Vec::new(),
                caja: (0.0, 0.0, 1.0, 1.0),
                fondo: None,
                papel: None,
                giro_del_fondo: 0.0,
                falta: None,
            }))
        }
        // Un `.pindesk` o un `.excalidraw` adjunto (Android 0.247): como un
        // dibujo, del mismo tamano y leido cuando se vaya a ver.
        Some(Clase::Archivo) if lienzo_adjunto(ubicacion.raiz(), proyecto, m).is_some() => {
            hueco(Ojeada::Lienzo(LienzoVisto {
                ordenes: Vec::new(),
                grafitos: Vec::new(),
                caja: (0.0, 0.0, 1.0, 1.0),
                fondo: None,
                papel: None,
                giro_del_fondo: 0.0,
                falta: None,
            }))
        }
        _ => leida(leer_vista(ubicacion, proyecto, m)),
    }
}

/// **Si dos vistas miden lo mismo en su burbuja**: un lienzo siempre; una
/// foto con su tamano y la caja de lo dibujado.
fn misma_medida(a: Option<&Ojeada>, b: Option<&Ojeada>) -> bool {
    match (a, b) {
        (None, None) | (Some(Ojeada::Lienzo(_)), Some(Ojeada::Lienzo(_))) => true,
        (
            Some(Ojeada::Foto {
                doc: d1,
                trazos: t1,
                ..
            }),
            Some(Ojeada::Foto {
                doc: d2,
                trazos: t2,
                ..
            }),
        ) => d1 == d2 && t1 == t2,
        _ => false,
    }
}

/// Si lo leido antes `ya` puede ensenarse en el sitio de `hueco` hasta
/// leerlo otra vez: un lienzo, o una foto del mismo tamano.
fn misma_clase(ya: &Ojeada, hueco: Option<&Ojeada>) -> bool {
    match (ya, hueco) {
        (Ojeada::Lienzo(_), Some(Ojeada::Lienzo(_))) => true,
        (Ojeada::Foto { doc: a, .. }, Some(Ojeada::Foto { doc: b, .. })) => a == b,
        _ => false,
    }
}

/// El hueco de una vista leida: lo que mide, sin lo que pesa. Lo que no
/// pesa (una tabla, una carpeta) no se suelta nunca.
fn hueco_de(o: &Ojeada) -> Option<Ojeada> {
    match o {
        Ojeada::Lienzo(l) => Some(Ojeada::Lienzo(LienzoVisto {
            ordenes: Vec::new(),
            grafitos: Vec::new(),
            caja: l.caja,
            fondo: l.fondo.clone(),
            papel: l.papel,
            giro_del_fondo: l.giro_del_fondo,
            falta: l.falta,
        })),
        Ojeada::Foto { doc, trazos, .. } => Some(Ojeada::Foto {
            doc: *doc,
            dibujo: Vec::new(),
            trazos: *trazos,
        }),
        Ojeada::Tabla(_) | Ojeada::Carpeta(_) => None,
    }
}

/// Lo que pesa en memoria lo que se puede soltar de una vista (sus ordenes y
/// su grafito); cero en lo demas.
fn peso_de(o: &Ojeada) -> usize {
    match o {
        Ojeada::Lienzo(l) => {
            peso_de_ordenes(&l.ordenes) + l.grafitos.iter().map(|g| g.mapa.peso()).sum::<usize>()
        }
        Ojeada::Foto { dibujo, .. } => peso_de_ordenes(dibujo),
        Ojeada::Tabla(_) | Ojeada::Carpeta(_) => 0,
    }
}

fn peso_de_ordenes(ordenes: &[pindesk_motor2d::Orden]) -> usize {
    use pindesk_motor2d::Orden;
    let punto = std::mem::size_of::<pindesk_motor2d::vector::Punto2>();
    ordenes
        .iter()
        .map(|o| {
            std::mem::size_of::<Orden>()
                + match o {
                    Orden::Poligono { puntos, .. }
                    | Orden::Polilinea { puntos, .. }
                    | Orden::Relleno { puntos, .. } => puntos.len() * punto,
                    Orden::Tinta { contorno, .. } => contorno.len() * punto,
                    Orden::Velo { hueco, .. } => hueco.len() * punto,
                    Orden::Texto { texto, familia, .. } | Orden::Rotulo { texto, familia, .. } => {
                        texto.len() + familia.len()
                    }
                    Orden::Imagen { .. } => 0,
                }
        })
        .sum()
}

/// **Una vuelta, antes de pintar**: lee las vistas que se ven y las de
/// cerca que falten (con la colocacion del fotograma anterior) y apunta lo
/// que no se suelta. `true` si quedo algo por leer: otra vuelta enseguida.
pub(super) fn vuelta(a: &mut Abierto, d: &Disposicion, escala: u32, ubicacion: &Ubicacion) -> bool {
    // Deslizando (P9) solo se lee lo que se ve, y con menos tiempo: lo de
    // cerca vuelve cuando la vista se queda quieta (`QUIETO_MS`).
    let deslizando = a.info.is_none() && {
        notar_el_desliz(a, d, escala);
        a.desliz.en_marcha()
    };
    let (visibles, cerca, guardadas) = if a.info.is_some() {
        // La ficha del chat: la galeria (o la previa abierta).
        let v = ficha_del_chat::mensajes_a_la_vista(a, d, escala);
        (v, Vec::new(), Vec::new())
    } else {
        let (v, cerca, guardadas) = ventana_del_historial(a, d, escala);
        (v, if deslizando { Vec::new() } else { cerca }, guardadas)
    };
    let tiempo = if deslizando {
        TIEMPO_DESLIZANDO
    } else {
        TIEMPO_POR_VUELTA
    };
    let visibles = con_lo_de_dentro(a, visibles);
    let cerca = con_lo_de_dentro(a, cerca);
    // Lo que se ve, lo de cerca y lo guardado no se suelta al leer.
    a.vistas.cupo.nuevo_fotograma();
    for i in visibles.iter().chain(&cerca).chain(&guardadas) {
        a.vistas.cupo.usar(i);
    }
    let (orden, mut quedan) = vp::a_leer(
        visibles.iter().copied(),
        &cerca,
        |i| a.vistas.por_leer(i),
        DE_CERCA_POR_VUELTA,
    );
    let t = Instant::now();
    for (k, i) in orden.into_iter().enumerate() {
        if k > 0 && t.elapsed() > tiempo {
            quedan = true;
            break;
        }
        leer(a, i, ubicacion);
    }
    quedan
}

/// **Si lo que se ve tiene alguna vista por leer** (despues de pintar, con
/// la colocacion ya hecha): al abrir el chat, en el primer fotograma aun no
/// se sabia que se iba a ver.
pub(super) fn hay_a_la_vista_por_leer(a: &Abierto, d: &Disposicion, escala: u32) -> bool {
    let visibles = if a.info.is_some() {
        ficha_del_chat::mensajes_a_la_vista(a, d, escala)
    } else {
        ventana_del_historial(a, d, escala).0
    };
    con_lo_de_dentro(a, visibles)
        .into_iter()
        .any(|i| a.vistas.por_leer(i))
}

/// Lee la vista del mensaje `i` y, si su burbuja mide distinto que con el
/// hueco, la vuelve a medir (solo ella: `Abierto::remedir`).
fn leer(a: &mut Abierto, i: usize, ubicacion: &Ubicacion) {
    let Some(m) = a.mensajes.get(i) else {
        return;
    };
    let nueva = leer_vista(ubicacion, &a.ficha.id, m);
    let cambia = !misma_medida(a.vistas.get(i).and_then(|v| v.as_ref()), nueva.as_ref());
    let id = m.id.clone();
    a.vistas.leida(i, nueva);
    if cambia {
        a.remedir(&id);
    }
}

/// Las del historial (por su posicion en `mensajes`): las que se ven, las de
/// cerca y las guardadas, con la colocacion del ultimo fotograma. Una
/// burbuja cuya colocacion ya no es la de su mensaje (se releyo el chat) se
/// salta: el fotograma siguiente la trae bien.
fn ventana_del_historial(
    a: &Abierto,
    d: &Disposicion,
    escala: u32,
) -> (Vec<usize>, Vec<usize>, Vec<usize>) {
    use pindesk_ui::{desliz, historial as h};
    let c = a.colocado.borrow();
    if c.puestos.is_empty() {
        return (Vec::new(), Vec::new(), Vec::new());
    }
    let area = area_del_historial(d, a, escala);
    let scroll = a
        .scroll
        .unwrap_or_else(|| h::scroll_maximo(area, a.alto.get()));
    let (antes, llevaba) = a.sentido.get();
    let sentido = desliz::Sentido::de(antes, scroll, llevaba);
    let v = vp::ventana(&c.puestos, scroll, area.alto, sentido);
    let mensaje = |cual: usize| {
        let i = *c.visibles.get(cual)?;
        (a.mensajes.get(i).map(|m| &m.id) == c.ids.get(cual)).then_some(i)
    };
    (
        v.visibles.filter_map(mensaje).collect(),
        v.cerca.iter().filter_map(|&k| mensaje(k)).collect(),
        v.guardadas.iter().filter_map(|&k| mensaje(k)).collect(),
    )
}

/// Con las paginas que ensena la tarjeta de cada carpeta de `lista` (las
/// primeras, y la primera foto de una clase grabada): se pintan con su
/// vista, que tiene que estar leida.
fn con_lo_de_dentro(a: &Abierto, lista: Vec<usize>) -> Vec<usize> {
    let mut v = lista.clone();
    for i in lista {
        let Some(Some(Ojeada::Carpeta(ids))) = a.vistas.get(i) else {
            continue;
        };
        // Sin recorrer la carpeta entera: las primeras y hasta la primera foto.
        let mut dentro = ids.iter().filter_map(|id| a.indice_de_id(id));
        let primeras: Vec<usize> = dentro.by_ref().take(super::PAGINAS_EN_LA_TARJETA).collect();
        let es_foto = |j: &usize| matches!(a.vistas.get(*j), Some(Some(Ojeada::Foto { .. })));
        let primera_foto = match primeras.iter().copied().find(es_foto) {
            Some(j) => Some(j),
            None => dentro.find(es_foto),
        };
        for j in primeras.into_iter().chain(primera_foto) {
            if !v.contains(&j) {
                v.push(j);
            }
        }
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn lienzo(ordenes: usize) -> Ojeada {
        Ojeada::Lienzo(LienzoVisto {
            ordenes: (0..ordenes)
                .map(|_| pindesk_motor2d::Orden::Relleno {
                    puntos: vec![pindesk_motor2d::vector::Punto2 { x: 0.0, y: 0.0 }; 100],
                    color: pindesk_motor2d::elemento::ColorRgba {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                        a: 1.0,
                    },
                })
                .collect(),
            grafitos: Vec::new(),
            caja: (0.0, 0.0, 400.0, 300.0),
            fondo: None,
            papel: None,
            giro_del_fondo: 0.0,
            falta: None,
        })
    }

    #[test]
    fn el_hueco_mide_lo_mismo_y_no_pesa() {
        let l = lienzo(10);
        let h = hueco_de(&l).unwrap();
        assert!(misma_medida(Some(&l), Some(&h)));
        assert!(peso_de(&l) > 0);
        assert_eq!(peso_de(&h), 0);
        let foto = Ojeada::Foto {
            doc: (100.0, 80.0),
            dibujo: Vec::new(),
            trazos: Some((1.0, 2.0, 3.0, 4.0)),
        };
        assert!(misma_medida(Some(&foto), hueco_de(&foto).as_ref()));
        // Casos negativos: otra clase de vista, o nada, miden distinto.
        assert!(!misma_medida(Some(&l), Some(&foto)));
        assert!(!misma_medida(Some(&l), None));
        assert!(hueco_de(&Ojeada::Carpeta(Vec::new())).is_none());
    }

    #[test]
    fn lo_leido_que_no_cabe_vuelve_a_su_hueco_y_lo_de_ahora_no() {
        let mut v = Vistas {
            celdas: Vec::new(),
            cupo: Cupo::nuevo(peso_de(&lienzo(10)) * 2),
        };
        for _ in 0..3 {
            v.celdas.push(Celda {
                ojeada: hueco_de(&lienzo(0)),
                por_leer: true,
            });
        }
        v.cupo.nuevo_fotograma();
        v.leida(0, Some(lienzo(10)));
        v.cupo.nuevo_fotograma();
        v.leida(1, Some(lienzo(10)));
        v.cupo.nuevo_fotograma();
        // La 1 se sigue viendo; la 0 no: al leer la 2, se suelta la 0.
        v.cupo.usar(&1);
        v.leida(2, Some(lienzo(10)));
        assert!(v.por_leer(0), "la de lejos vuelve a estar por leer");
        assert!(matches!(v.get(0), Some(Some(Ojeada::Lienzo(l))) if l.ordenes.is_empty()));
        assert!(!v.por_leer(1) && !v.por_leer(2));
        // Lo que se pone a mano cuenta como leido y no se suelta.
        v.poner(0, Some(lienzo(1)));
        assert!(!v.por_leer(0));
    }

    #[test]
    fn retain_lleva_las_vistas_con_sus_mensajes() {
        let mut v: Vistas = vec![None, Some(lienzo(1)), None].into();
        let mut n = 0;
        v.retain(|_| {
            n += 1;
            n != 1
        });
        assert_eq!(v.len(), 2);
        assert!(matches!(v.get(0), Some(Some(Ojeada::Lienzo(_)))));
        assert!(v.get(2).is_none());
    }
}
