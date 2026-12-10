//! **Los niveles de optimizacion del lector** en la ventana (Android
//! `2becaa6d`, `pdf/NivelesEnElLector.kt`): medir el ritmo con los
//! fotogramas que mueven la vista, con que nivel empieza cada PDF (lo
//! aprendido de el o de los parecidos, en otro hilo al abrir) y aprender al
//! cerrar. La logica (la tabla, el regulador, la huella, lo aprendido) es
//! portable y se prueba en Linux: `pindesk_pdf_rapido::niveles`.
//!
//! Lo aprendido va en la carpeta de lo de los planos
//! (`pindesk_cad::calidad`): la curva de los parecidos como un visor mas
//! («pdf», en `niveles-aprendidos.txt`) y el nivel de cada PDF en
//! `niveles-de-cada-pdf.txt`, los dos con la huella del equipo y el tamano
//! de la pantalla (en otro equipo, de cero).
//!
//! El diagnostico va al registro al cerrar (como el de los visores de
//! planos, `pindesk_cad::diagnostico`): en el PC no hay aviso de nivel en
//! pantalla ni panel de diagnostico.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use pindesk_pdf_rapido::niveles::{
    HuellaDelPdf, LoAprendidoDelPdf, MAXIMO, NivelesDelPdf, Origen, RitmoDelPdf,
};

/// El visor en lo aprendido.
const VISOR: &str = "pdf";
/// El archivo de lo aprendido de cada PDF.
const DE_CADA_PDF: &str = "niveles-de-cada-pdf.txt";

/// Lo que dice el hilo de la huella.
struct Partida {
    huella: HuellaDelPdf,
    inicial: usize,
    predicho: Option<usize>,
    origen: Origen,
}

/// Los niveles de un lector abierto.
pub(super) struct NivelesDelLector {
    pub(super) ritmo: RitmoDelPdf,
    /// La vista del fotograma anterior: si cambio, el fotograma se movio.
    vista_antes: [f64; 3],
    en_camino: Option<mpsc::Receiver<Partida>>,
}

impl Default for NivelesDelLector {
    fn default() -> Self {
        Self {
            ritmo: RitmoDelPdf::default(),
            vista_antes: [f64::NAN; 3],
            en_camino: None,
        }
    }
}

impl NivelesDelLector {
    /// **Al abrir un PDF**: su huella y con que nivel empieza, en otro hilo
    /// (interpreta la primera hoja, lo mismo que hara falta para verla).
    pub(super) fn al_abrir(ruta: PathBuf, ventana: isize) -> Self {
        let (tx, rx) = mpsc::channel();
        let lanzado = std::thread::Builder::new()
            .name("lector-pdf-niveles".into())
            .spawn(move || {
                let _ = pindesk_shell::prioridad::hilo_por_debajo_de_lo_normal();
                if let Some(p) = partida(&ruta) {
                    let _ = tx.send(p);
                    pindesk_shell::overlay::despertar(ventana);
                }
            });
        Self {
            en_camino: lanzado.is_ok().then_some(rx),
            ..Self::default()
        }
    }

    /// Lo que llego del hilo de la huella, si llego.
    pub(super) fn recoger(&mut self) {
        let Some(rx) = &self.en_camino else { return };
        match rx.try_recv() {
            Ok(p) => {
                tracing::debug!(
                    inicial = p.inicial,
                    predicho = ?p.predicho,
                    origen = p.origen.texto(),
                    complejidad = p.huella.complejidad(),
                    "lector-pdf: nivel de partida"
                );
                self.ritmo.empezar_en(p.inicial, p.predicho);
                self.ritmo.huella = Some(p.huella);
                self.ritmo.origen = p.origen;
                self.en_camino = None;
            }
            Err(mpsc::TryRecvError::Disconnected) => self.en_camino = None,
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    /// **Un fotograma** a los `ahora` ms con la vista `vista` (x, y,
    /// aumento) y si hay un boton pulsado.
    pub(super) fn fotograma(&mut self, ahora: u64, vista: [f64; 3], boton: bool) {
        let cambio = vista != self.vista_antes && !self.vista_antes[0].is_nan();
        self.vista_antes = vista;
        self.ritmo.vuelta(ahora as i64, cambio, boton);
    }

    /// Lo que hace el nivel puesto.
    pub(super) fn niveles(&self) -> NivelesDelPdf {
        self.ritmo.niveles()
    }

    /// **Al cerrar**: se aprende el nivel que fue bien (para este PDF y para
    /// los parecidos) y el diagnostico va al registro.
    pub(super) fn al_cerrar(&mut self) {
        let r = &self.ritmo;
        tracing::info!(target: "pindesk_cad::diagnostico", "{}", r.corto());
        if r.forzado.is_some() {
            return;
        }
        let (Some(h), Some(n)) = (r.huella.clone(), r.control.observacion()) else {
            return;
        };
        pindesk_cad::calidad::apuntar(VISOR, MAXIMO, h.complejidad(), n);
        if let Some((texto, equipo)) = pindesk_cad::calidad::leer_de(DE_CADA_PDF, VISOR) {
            let mut a = LoAprendidoDelPdf::de_texto(texto.as_deref(), &equipo);
            a.apuntar(&h.clave(), n);
            pindesk_cad::calidad::guardar_en(DE_CADA_PDF, VISOR, &a.a_texto(&equipo));
        }
        self.ritmo.control.olvidar_lo_medido();
    }
}

/// La huella de `ruta` y con que nivel empieza (lo de este PDF, la curva de
/// los parecidos o el 0). `None` si el motor propio no lo abre.
fn partida(ruta: &Path) -> Option<Partida> {
    let bytes = std::fs::metadata(ruta).map(|m| m.len()).unwrap_or(0);
    let huella = pindesk_pdf::rapido::abierto(ruta)?.huella_de_niveles(bytes);
    let parecidos = pindesk_cad::calidad::aprendido(VISOR, MAXIMO);
    let de_cada = pindesk_cad::calidad::leer_de(DE_CADA_PDF, VISOR)
        .map(|(texto, equipo)| LoAprendidoDelPdf::de_texto(texto.as_deref(), &equipo))
        .unwrap_or_default();
    let (inicial, predicho, origen) = LoAprendidoDelPdf::partida(&huella, &de_cada, &parecidos);
    Some(Partida {
        huella,
        inicial,
        predicho,
        origen,
    })
}
