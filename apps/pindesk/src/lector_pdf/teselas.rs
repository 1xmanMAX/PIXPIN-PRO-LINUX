//! **Las teselas del lector** (Android `bbbecf36` y `6ab71a2a`; el usuario:
//! «al hacer zoom el texto se mueve un poquito y se ve borroso en partes;
//! que carguen rapido las partes nuevas», y «mucho lag al hacer zoom»).
//!
//! De cerca, una hoja que pinta el motor propio se ve como **su hoja base
//! (hasta `ANCHO_BASE`) y encima teselas nitidas** de la piramide de
//! `pindesk_pdf::rapido::teselas`, puestas en coma flotante en su
//! rectangulo exacto: ni la hoja ni lo nitido se redondean a pixeles
//! enteros, asi que el texto no salta al llegar lo nitido. Sustituye al
//! «trozo nitido» y al «trozo alrededor» (`cola::trozo_para` y
//! `cola::trozo_alrededor`), que se quedan solo para las hojas que pinta
//! `Windows.Data.Pdf` (el modo ligero, las que el motor no cubre): el
//! anillo del plan hace lo que hacia el trozo alrededor, lo de al lado ya
//! esta nitido al moverse.
//!
//! - **Los hilos** ([`Pintores`]): los nucleos menos dos (como mucho
//!   cuatro), por debajo de lo normal, con el documento propio compartido.
//!   Lo que deja de verse se cancela, tambien a medio pintar.
//! - **Mientras cambia el aumento** (la rueda con Ctrl, el pellizco del
//!   panel tactil, que llega como rueda) no se planea ni se pide nada: se
//!   estira lo que ya hay (las teselas del nivel mas cercano encima de la
//!   hoja base). Al quedarse quieto se planea al momento, con histeresis
//!   en el nivel.
//! - **La cache** ([`Cache`]): LRU con un tope segun la memoria del equipo,
//!   que se recorta a la mitad o se vacia con los avisos de poca memoria de
//!   Windows (`pindesk_nivel::presion`).
//!
//! La logica (niveles, plan, que se dibuja, la cache, la cola) es portable
//! y se prueba en Linux: `pindesk_pdf_rapido::teselas`.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc;

use pindesk_pdf::rapido::dibujo::{Imagen, NoDibuja};
use pindesk_pdf::rapido::teselas::{self as t, BYTES_POR_TESELA, Cache, Caja, Clave, Pintores};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

/// Lo que entrega un hilo de teselas.
struct Llegada {
    clave: Clave,
    img: Result<Imagen, NoDibuja>,
    /// Alto entre ancho de la hoja segun el lector propio.
    proporcion: Option<f64>,
}

/// Las teselas de un lector abierto.
pub(super) struct TeselasDelLector {
    /// El PDF que se lee de verdad (el del hilo de las hojas).
    ruta: PathBuf,
    ventana: isize,
    cache: Cache<ID2D1Bitmap1>,
    /// Los hilos, lanzados la primera vez que hacen falta.
    pintores: Option<(Pintores, mpsc::Receiver<Llegada>)>,
    /// Lo que dijo el hilo de las hojas de cada una: si la pinta el motor
    /// propio (y entonces lleva teselas).
    propias: HashMap<usize, bool>,
    /// Hojas en que el motor no pudo con una tesela: con el trozo de
    /// Windows, como las que no son propias.
    no_van: HashSet<usize>,
    /// Alto entre ancho de cada hoja segun el lector propio (con el que se
    /// pintan las teselas).
    proporciones: HashMap<usize, f64>,
    /// El nivel de cada hoja: cambia solo con el aumento quieto.
    niveles: HashMap<usize, i32>,
    ultimo_plan: Vec<Clave>,
}

impl TeselasDelLector {
    pub(super) fn nuevo(ruta: PathBuf, ventana: isize) -> Self {
        let total = pindesk_shell::prioridad::memoria_del_sistema().map_or(0, |(t, _)| t);
        let tope = t::tope_de_memoria(total, pindesk_render::memoria::cuidadoso());
        Self {
            ruta,
            ventana,
            cache: Cache::nueva(tope),
            pintores: None,
            propias: HashMap::new(),
            no_van: HashSet::new(),
            proporciones: HashMap::new(),
            niveles: HashMap::new(),
            ultimo_plan: Vec::new(),
        }
    }

    /// El hilo de las hojas dijo si la hoja `i` la pinta el motor propio.
    pub(super) fn apuntar_propia(&mut self, i: usize, propia: bool) {
        self.propias.insert(i, propia);
    }

    /// Si la hoja `i` lleva teselas.
    pub(super) fn van(&self, i: usize) -> bool {
        self.propias.get(&i) == Some(&true) && !self.no_van.contains(&i)
    }

    /// Si la hoja `i` va con el trozo de Windows (no la pinta el motor
    /// propio). Mientras no se sabe, ni una cosa ni otra.
    pub(super) fn sin_teselas(&self, i: usize) -> bool {
        self.propias.get(&i) == Some(&false) || self.no_van.contains(&i)
    }

    /// El alto de referencia de la hoja `i` a `ancho` px: con la proporcion
    /// del lector propio si se sabe (es con la que se pintan), y si no la de
    /// la vista.
    pub(super) fn alto_de_referencia(&self, i: usize, ancho: f64, proporcion: f32) -> f64 {
        ancho
            * self
                .proporciones
                .get(&i)
                .copied()
                .unwrap_or(proporcion as f64)
    }

    /// El nivel de la hoja `i` para dibujar: el ultimo firme.
    pub(super) fn nivel(&self, i: usize) -> i32 {
        self.niveles.get(&i).copied().unwrap_or(0)
    }

    /// Con el aumento quieto: el nivel de la hoja `i` para `aumento`, con
    /// histeresis.
    pub(super) fn nivel_firme(&mut self, i: usize, aumento: f64) -> i32 {
        let n = t::nivel_con_histeresis(aumento, self.nivel(i));
        self.niveles.insert(i, n);
        n
    }

    /// **Pide el plan** (ver `teselas::plan_de_hojas`): lo que ya no esta en
    /// el se cancela. Sin cambios, nada.
    pub(super) fn pedir(&mut self, plan: Vec<Clave>) {
        if plan == self.ultimo_plan {
            return;
        }
        self.cache.tocar(&plan);
        if self.pintores.is_none() && !plan.is_empty() {
            self.pintores = Some(self.lanzar());
        }
        if let Some((p, _)) = &self.pintores {
            let cache = &self.cache;
            p.pedir(&plan, |k| cache.contiene(k));
        }
        self.ultimo_plan = plan;
    }

    /// Cuantas teselas caben en un plan.
    pub(super) fn presupuesto(&self) -> usize {
        t::presupuesto(self.cache.tope())
    }

    fn lanzar(&self) -> (Pintores, mpsc::Receiver<Llegada>) {
        let (tx, rx) = mpsc::channel();
        let ruta = self.ruta.clone();
        let ventana = self.ventana;
        let nucleos = std::thread::available_parallelism().map_or(1, |n| n.get());
        let memoria_mb =
            pindesk_shell::prioridad::memoria_del_sistema().map_or(0, |(total, _)| total >> 20);
        // Con el perfil del procesador (Android `89a36405`): en uno hibrido,
        // no mas hilos que nucleos grandes.
        let hilos = t::hilos_del_perfil(
            pindesk_pdf::rapido::hilos_para(memoria_mb, false, nucleos),
            nucleos,
            &pindesk_shell::hechos::clases_de_los_nucleos(),
        );
        let p = Pintores::nuevo(
            hilos,
            // De fondo: por debajo de lo normal, como el compresor de PDF
            // (`pindesk_shell::prioridad`), para no quitarle la CPU a la
            // ventana; el «modo de fondo» de Windows baja tambien la
            // prioridad de la memoria y lo hace veinte veces mas lento.
            || {
                let _ = pindesk_shell::prioridad::hilo_por_debajo_de_lo_normal();
            },
            move |k, cancelar| {
                // Se pide cada vez (lo guarda `rapido`): un PDF proyectado
                // tiene que poder soltarse antes de escribir encima.
                let d = pindesk_pdf::rapido::abierto(&ruta)?;
                Some((d.pintar_tesela(k, Some(cancelar)), d.proporcion(k.hoja)))
            },
            move |clave, (img, proporcion)| {
                if matches!(img, Err(NoDibuja::Cancelado)) {
                    return;
                }
                let _ = tx.send(Llegada {
                    clave,
                    img,
                    proporcion,
                });
                pindesk_shell::overlay::despertar(ventana);
            },
        );
        tracing::debug!(hilos = p.hilos(), "lector-pdf: hilos de teselas");
        (p, rx)
    }

    /// **Recoge lo que llego** de los hilos y lo sube a la GPU. Devuelve si
    /// hay que volver a pintar.
    pub(super) fn recoger(&mut self, motor: &pindesk_render::MotorRender) -> bool {
        let Some((_, rx)) = &self.pintores else {
            return false;
        };
        let llegadas: Vec<Llegada> = rx.try_iter().collect();
        let hay = !llegadas.is_empty();
        for l in llegadas {
            if let Some(p) = l.proporcion {
                self.proporciones.insert(l.clave.hoja, p);
            }
            match l.img {
                Ok(img) => match motor.bitmap_desde_pixeles(img.ancho, img.alto, &img.rgba) {
                    Ok(b) => self.cache.poner(l.clave, b, BYTES_POR_TESELA),
                    Err(err) => tracing::warn!(?err, "no se pudo subir una tesela"),
                },
                Err(e) => {
                    // El motor no puede con esta hoja: con Windows, como antes.
                    tracing::debug!(?e, hoja = l.clave.hoja, "hoja sin teselas");
                    self.no_van.insert(l.clave.hoja);
                }
            }
        }
        hay
    }

    /// Lo que se dibuja de la hoja `i` (ver `teselas::a_dibujar`).
    pub(super) fn a_dibujar(
        &self,
        i: usize,
        ancho: u32,
        visto: Option<Caja>,
    ) -> Vec<(Clave, ID2D1Bitmap1)> {
        t::a_dibujar(self.cache.de_la_hoja(i, ancho), self.nivel(i), visto)
    }

    /// **Con poca memoria** (`pindesk_nivel::presion`): a la mitad (se va lo
    /// de uso menos reciente) o todo.
    pub(super) fn recortar(&mut self, recorte: pindesk_nivel::presion::Recorte) {
        use pindesk_nivel::presion::Recorte;
        match recorte {
            Recorte::Nada => {}
            Recorte::Mitad => self.cache.a_la_mitad(),
            Recorte::Todo => {
                self.cache.vaciar();
                // Lo que se ve se vuelve a pedir en el siguiente plan.
                self.ultimo_plan.clear();
            }
        }
    }

    /// Las teselas pedidas que aun no han llegado.
    #[cfg(test)]
    pub(super) fn pendientes(&self) -> usize {
        self.pintores.as_ref().map_or(0, |(p, _)| p.medidas().3)
    }

    /// Los bytes de las teselas guardadas.
    #[cfg(test)]
    pub(super) fn bytes(&self) -> usize {
        self.cache.bytes()
    }
}
