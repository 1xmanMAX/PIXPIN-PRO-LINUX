//! **Todas las hojas de un documento a la vez** (26-dic-2026, la guia del
//! iPhone; Android `ui/HojasDelDocumento.kt`): para ir a una o para
//! reorganizarlas. Aqui lo que se va cambiando —el orden, las que se quitan,
//! las que no se imprimen y lo elegido, con su deshacer— y donde cae cada
//! miniatura; la ventana la lleva la app. Mover y quitar se guardan como un
//! PDF nuevo: el original no se toca.

use std::collections::BTreeSet;

/// Lo que se puede deshacer.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Paso {
    /// Las hojas del original, en su orden de ahora.
    orden: Vec<usize>,
    sin_imprimir: BTreeSet<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct Hojas {
    cuantas: usize,
    ahora: Paso,
    pila: Vec<Paso>,
    elegidas: BTreeSet<usize>,
    /// Las que se llevan con el raton, y como estaba al cogerlas.
    arrastradas: BTreeSet<usize>,
    al_cogerlas: Option<Paso>,
    /// La ultima pulsada, para elegir un tramo con Mayus.
    ancla: Option<usize>,
}

/// `cuales` juntas y en su orden a partir del sitio `sitio` (desde 0) de las
/// que quedan.
pub fn movidas(orden: &[usize], cuales: &BTreeSet<usize>, sitio: usize) -> Vec<usize> {
    let (van, mut quedan): (Vec<usize>, Vec<usize>) =
        orden.iter().partition(|i| cuales.contains(i));
    let sitio = sitio.min(quedan.len());
    quedan.splice(sitio..sitio, van);
    quedan
}

impl Hojas {
    pub fn nuevas(cuantas: usize, sin_imprimir: BTreeSet<usize>) -> Hojas {
        Hojas {
            cuantas,
            ahora: Paso {
                orden: (0..cuantas).collect(),
                sin_imprimir,
            },
            ..Hojas::default()
        }
    }

    pub fn orden(&self) -> &[usize] {
        &self.ahora.orden
    }

    pub fn sin_imprimir(&self) -> &BTreeSet<usize> {
        &self.ahora.sin_imprimir
    }

    pub fn elegidas(&self) -> &BTreeSet<usize> {
        &self.elegidas
    }

    pub fn arrastrada(&self, i: usize) -> bool {
        self.arrastradas.contains(&i)
    }

    /// Si hay algo que guardar en un PDF nuevo.
    pub fn hay_cambios(&self) -> bool {
        !self.ahora.orden.iter().copied().eq(0..self.cuantas)
    }

    pub fn se_puede_deshacer(&self) -> bool {
        !self.pila.is_empty()
    }

    pub fn se_puede_quitar(&self) -> bool {
        !self.elegidas.is_empty() && self.elegidas.len() < self.ahora.orden.len()
    }

    /// Si todas las elegidas ya estan marcadas «no imprimir».
    pub fn ya_sin_imprimir(&self) -> bool {
        !self.elegidas.is_empty() && self.elegidas.is_subset(&self.ahora.sin_imprimir)
    }

    fn cambiar(&mut self, nuevo: Paso, desde: Paso) {
        if nuevo != desde {
            self.pila.push(desde);
        }
        self.poner(nuevo);
    }

    fn poner(&mut self, p: Paso) {
        self.elegidas.retain(|i| p.orden.contains(i));
        self.ahora = p;
    }

    pub fn deshacer(&mut self) {
        if let Some(p) = self.pila.pop() {
            self.poner(p);
        }
    }

    pub fn soltar_lo_elegido(&mut self) {
        self.elegidas.clear();
        self.ancla = None;
    }

    /// Un clic para elegir: la pone o la quita; con `tramo` (Mayus), todas
    /// las que hay entre la ultima pulsada y esta.
    pub fn elegir(&mut self, i: usize, tramo: bool) {
        let sitio = |h: usize| self.ahora.orden.iter().position(|&x| x == h);
        if tramo && let (Some(a), Some(b)) = (self.ancla.and_then(sitio), sitio(i)) {
            self.elegidas.extend(&self.ahora.orden[a.min(b)..=a.max(b)]);
        } else if !self.elegidas.remove(&i) {
            self.elegidas.insert(i);
        }
        self.ancla = Some(i);
    }

    pub fn elegir_todas(&mut self) {
        self.elegidas = if self.elegidas.len() == self.ahora.orden.len() {
            BTreeSet::new()
        } else {
            self.ahora.orden.iter().copied().collect()
        };
    }

    /// Quita las elegidas; siempre queda alguna.
    pub fn quitar(&mut self) {
        if !self.se_puede_quitar() {
            return;
        }
        let mut p = self.ahora.clone();
        p.orden.retain(|i| !self.elegidas.contains(i));
        self.cambiar(p, self.ahora.clone());
    }

    pub fn alternar_imprimir(&mut self) {
        let mut p = self.ahora.clone();
        if self.ya_sin_imprimir() {
            p.sin_imprimir.retain(|i| !self.elegidas.contains(i));
        } else {
            p.sin_imprimir.extend(&self.elegidas);
        }
        self.cambiar(p, self.ahora.clone());
    }

    /// Las elegidas, a partir del sitio `n` (desde 1).
    pub fn mover_a(&mut self, n: usize) {
        let mut p = self.ahora.clone();
        p.orden = movidas(&p.orden, &self.elegidas, n.saturating_sub(1));
        self.cambiar(p, self.ahora.clone());
    }

    /// Coger la hoja `i` para llevarla: si esta entre las elegidas, todas.
    pub fn coger(&mut self, i: usize) {
        self.al_cogerlas = Some(self.ahora.clone());
        self.arrastradas = if self.elegidas.contains(&i) {
            self.elegidas.clone()
        } else {
            [i].into()
        };
    }

    /// Lo que se lleva pasa por encima de `i`: se hace sitio ahi. Hacia
    /// delante quedan detras de `i`; hacia atras, delante.
    pub fn pasar_sobre(&mut self, i: usize) -> bool {
        if self.arrastradas.is_empty() || self.arrastradas.contains(&i) {
            return false;
        }
        let o = &self.ahora.orden;
        let (Some(a), Some(primera)) = (
            o.iter().position(|&x| x == i),
            o.iter().position(|x| self.arrastradas.contains(x)),
        ) else {
            return false;
        };
        let antes = o[..a]
            .iter()
            .filter(|x| !self.arrastradas.contains(x))
            .count();
        let nuevo = movidas(
            o,
            &self.arrastradas,
            if primera < a { antes + 1 } else { antes },
        );
        let cambia = nuevo != self.ahora.orden;
        self.ahora.orden = nuevo;
        cambia
    }

    pub fn soltar(&mut self) {
        self.arrastradas.clear();
        if let Some(antes) = self.al_cogerlas.take() {
            let ahora = self.ahora.clone();
            self.cambiar(ahora, antes);
        }
    }
}

// ------------------------------------------------ las que no se imprimen

/// «12,3,4»: un documento de 12 hojas con la 3 y la 4 (desde 0) marcadas.
/// Con otro numero de hojas (el documento cambio), lo marcado ya no vale.
/// El mismo texto que Android (`HojasSinImprimir`).
pub fn a_texto(marcadas: &BTreeSet<usize>, hojas: usize) -> String {
    std::iter::once(&hojas)
        .chain(marcadas)
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

pub fn de_texto(t: &str, hojas: usize) -> BTreeSet<usize> {
    let mut v = t.split(',').filter_map(|x| x.trim().parse::<usize>().ok());
    if v.next() != Some(hojas) {
        return BTreeSet::new();
    }
    v.filter(|i| *i < hojas).collect()
}

// --------------------------------------------------------------- la rejilla

/// Medidas en pixeles logicos.
pub const ANCHO_HOJITA: f32 = 132.0;
const HUECO: f32 = 18.0;
/// El numero, debajo de la hoja.
pub const ALTO_NUMERO: f32 = 26.0;
/// La fila mide lo de una hoja de pie; la apaisada va centrada en ella.
pub const ALTO_HOJITA: f32 = 176.0;
const FILA: f32 = ALTO_HOJITA + ALTO_NUMERO + 12.0;

/// La rejilla en un hueco de `ancho` x `alto`, corrida `corrida`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rejilla {
    pub ancho: f32,
    pub alto: f32,
    pub corrida: f32,
}

impl Rejilla {
    pub fn columnas(&self) -> usize {
        (((self.ancho - HUECO) / (ANCHO_HOJITA + HUECO)) as usize).max(1)
    }

    fn tope(&self, n: usize) -> f32 {
        (n.div_ceil(self.columnas()) as f32 * FILA + HUECO - self.alto).max(0.0)
    }

    pub fn correr(&mut self, cuanto: f32, n: usize) {
        self.corrida = (self.corrida + cuanto).clamp(0.0, self.tope(n));
    }

    /// La esquina de la casilla `k` dentro del hueco.
    pub fn sitio(&self, k: usize) -> (f32, f32) {
        let c = self.columnas();
        let ocupa = c as f32 * (ANCHO_HOJITA + HUECO) - HUECO;
        (
            (self.ancho - ocupa) / 2.0 + (k % c) as f32 * (ANCHO_HOJITA + HUECO),
            HUECO + (k / c) as f32 * FILA - self.corrida,
        )
    }

    /// Las casillas que asoman, de `n`.
    pub fn a_la_vista(&self, n: usize) -> std::ops::Range<usize> {
        let c = self.columnas();
        let desde = ((self.corrida - HUECO) / FILA).max(0.0) as usize * c;
        let hasta = (((self.corrida + self.alto) / FILA) as usize + 1) * c;
        desde.min(n)..hasta.min(n)
    }

    /// La casilla de `(x, y)`; con su hueco de la derecha y de abajo, para
    /// que al arrastrar no haya sitios muertos.
    pub fn casilla_en(&self, x: f32, y: f32, n: usize) -> Option<usize> {
        self.a_la_vista(n).find(|&k| {
            let (a, b) = self.sitio(k);
            x >= a && x < a + ANCHO_HOJITA && y >= b && y < b + ALTO_HOJITA + ALTO_NUMERO
        })
    }

    /// Lleva la casilla `k` a la vista, con una fila encima.
    pub fn ensenar(&mut self, k: usize, n: usize) {
        let fila = (k / self.columnas()) as f32 * FILA;
        self.corrida = (fila - FILA).clamp(0.0, self.tope(n));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn de(n: usize) -> Hojas {
        Hojas::nuevas(n, BTreeSet::new())
    }

    #[test]
    fn mover_varias_las_junta_en_su_orden() {
        let c = |v: &[usize]| v.iter().copied().collect::<BTreeSet<_>>();
        assert_eq!(movidas(&[0, 1, 2, 3, 4], &c(&[1, 3]), 0), [1, 3, 0, 2, 4]);
        assert_eq!(movidas(&[0, 1, 2, 3, 4], &c(&[1, 3]), 9), [0, 2, 4, 1, 3]);
        let mut h = de(5);
        h.elegir(0, false);
        h.elegir(1, false);
        h.mover_a(3);
        assert_eq!(h.orden(), [2, 3, 0, 1, 4]);
        assert!(h.hay_cambios());
        h.deshacer();
        assert!(!h.hay_cambios() && !h.se_puede_deshacer());
    }

    #[test]
    fn arrastrar_hace_sitio_y_es_un_solo_paso() {
        let mut h = de(4);
        h.coger(0);
        assert!(!h.pasar_sobre(0));
        assert!(h.pasar_sobre(1));
        assert_eq!(h.orden(), [1, 0, 2, 3]);
        h.pasar_sobre(2);
        h.pasar_sobre(3);
        assert_eq!(h.orden(), [1, 2, 3, 0]);
        // De vuelta: queda delante.
        h.pasar_sobre(2);
        assert_eq!(h.orden(), [1, 0, 2, 3]);
        h.soltar();
        h.deshacer();
        assert_eq!(h.orden(), [0, 1, 2, 3], "un arrastre, un deshacer");
        // Coger y soltar sin mover no deja paso.
        h.coger(2);
        h.soltar();
        assert!(!h.se_puede_deshacer());
    }

    #[test]
    fn quitar_deja_siempre_alguna_y_mayus_elige_un_tramo() {
        let mut h = de(5);
        h.elegir(1, false);
        h.elegir(3, true);
        assert_eq!(h.elegidas().len(), 3);
        h.quitar();
        assert_eq!(h.orden(), [0, 4]);
        assert!(h.elegidas().is_empty());
        h.elegir_todas();
        assert!(!h.se_puede_quitar());
        h.quitar();
        assert_eq!(h.orden(), [0, 4], "no se queda sin hojas");
        h.elegir_todas();
        assert!(h.elegidas().is_empty(), "otra vez, ninguna");
    }

    #[test]
    fn no_imprimir_se_pone_y_se_quita_y_no_cuenta_como_cambio() {
        let mut h = de(3);
        h.elegir(2, false);
        h.alternar_imprimir();
        assert!(h.ya_sin_imprimir() && !h.hay_cambios());
        assert_eq!(a_texto(h.sin_imprimir(), 3), "3,2");
        assert_eq!(de_texto("3,2", 3), [2].into());
        assert!(de_texto("3,2", 4).is_empty(), "el documento cambio");
        assert!(de_texto("", 3).is_empty());
        h.alternar_imprimir();
        assert!(h.sin_imprimir().is_empty());
    }

    #[test]
    fn la_rejilla_encuentra_lo_que_coloca_y_no_se_pasa() {
        let mut r = Rejilla {
            ancho: 640.0,
            alto: 500.0,
            corrida: 0.0,
        };
        assert_eq!(r.columnas(), 4);
        for k in r.a_la_vista(40) {
            let (x, y) = r.sitio(k);
            assert_eq!(r.casilla_en(x + 5.0, y + 5.0, 40), Some(k));
        }
        assert_eq!(r.casilla_en(1.0, 1.0, 40), None);
        r.correr(1e9, 40);
        assert!(r.a_la_vista(40).contains(&39));
        r.correr(-1e9, 40);
        assert_eq!(r.corrida, 0.0);
        r.ensenar(30, 40);
        assert!(r.a_la_vista(40).contains(&30));
        r.ensenar(2, 3);
        assert_eq!(r.corrida, 0.0, "con pocas no se corre");
    }
}
