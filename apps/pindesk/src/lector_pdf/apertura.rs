//! **La apertura del lector, por tramos, al registro** (12-dic-2026, el
//! dueno con la 0.25.19: «los PDF se demoran en abrir… primero aparece la
//! barra superior y luego recien esta cargando el PDF… la primera vez»).
//!
//! Desde que el hilo del lector empieza a abrir la ventana: cuando estan la
//! ventana y su barra, el primer fotograma (sin hojas aun), las medidas de
//! las hojas, la primera hoja que llega y **la primera hoja pintada**. Va al
//! registro una vez, como `lector-pdf: apertura`, con `sin_windows` (la hoja
//! la pinto el motor propio sin esperar a `Windows.Data.Pdf`, ver
//! [`primeras_sin_windows`]) y lo que tardo Windows en abrir el PDF lo dice
//! su hilo (`lector-pdf: Windows abrio el PDF`). Asi se mide en el equipo de
//! verdad y no a ojo.
//!
//! [`primeras_sin_windows`] es el arreglo: la primera hoja de un PDF ya no
//! espera a que `Windows.Data.Pdf` lo abra (`StorageFile` y
//! `PdfDocument.LoadFromFileAsync`, que en frio, la primera vez en el
//! proceso, cargan sus DLL y tardan), si el motor propio la pinta igual.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Instant;

use super::{Llega, cola};

/// Lo apuntado de una apertura (ms desde [`Apertura::nueva`]).
pub(super) struct Apertura {
    empezo: Instant,
    ventana: Option<u64>,
    fotograma: Option<u64>,
    medidas: Option<u64>,
    llega: Option<u64>,
    sin_windows: bool,
    dicho: bool,
}

impl Apertura {
    pub(super) fn nueva() -> Self {
        Self {
            empezo: Instant::now(),
            ventana: None,
            fotograma: None,
            medidas: None,
            llega: None,
            sin_windows: false,
            dicho: false,
        }
    }

    fn ms(&self) -> u64 {
        self.empezo.elapsed().as_millis() as u64
    }

    /// La ventana y su barra, creadas.
    pub(super) fn ventana(&mut self) {
        self.ventana.get_or_insert(self.ms());
    }

    /// Un fotograma presentado (solo cuenta el primero).
    pub(super) fn fotograma(&mut self) {
        let ms = self.ms();
        self.fotograma.get_or_insert(ms);
    }

    /// Llegaron las medidas de las hojas (solo cuentan las primeras).
    pub(super) fn medidas(&mut self) {
        let ms = self.ms();
        self.medidas.get_or_insert(ms);
    }

    /// Llego una hoja entera; `sin_windows`, de [`primeras_sin_windows`].
    pub(super) fn hoja(&mut self, sin_windows: bool) {
        if self.llega.is_none() {
            self.llega = Some(self.ms());
            self.sin_windows = sin_windows;
        }
    }

    /// Se presento un fotograma con `hojas` hojas pintadas: la primera vez
    /// que hay alguna, al registro.
    pub(super) fn pintado(&mut self, hojas: usize) {
        if self.dicho || hojas == 0 {
            return;
        }
        self.dicho = true;
        let total = self.ms();
        tracing::info!(
            primera_hoja_pintada_ms = total,
            lenta = total > LENTA_MS,
            ventana_y_barra_ms = ?self.ventana,
            primer_fotograma_ms = ?self.fotograma,
            medidas_ms = ?self.medidas,
            primera_hoja_llega_ms = ?self.llega,
            sin_windows = self.sin_windows,
            "lector-pdf: apertura"
        );
    }
}

/// Mas que esto hasta la primera hoja: `lenta` en el registro.
const LENTA_MS: u64 = 600;

/// **Las hojas que se ven, con el motor propio y sin esperar a Windows**:
/// las de la primera lista que pide la ventana (`trabajos`, las hojas
/// enteras de lo que se ve), en un hilo propio a prioridad normal (el de
/// las hojas va por debajo de lo normal y antes abre `Windows.Data.Pdf`).
/// Cada una llega como una hoja hecha con la serie 0, que no cuenta para la
/// cola (sus entregas empiezan en 1). Las que el motor propio no pinta igual
/// que Windows no se mandan: las hace el hilo de las hojas, como siempre, y
/// si se mandan las hace igual (sale de lo ya pintado del motor).
pub(super) fn primeras_sin_windows(
    ruta: PathBuf,
    medidas: Vec<(f32, f32)>,
    trabajos: Vec<cola::Trabajo>,
    salida: mpsc::Sender<Llega>,
    ventana: isize,
) {
    if trabajos.is_empty() {
        return;
    }
    let lanzado = std::thread::Builder::new()
        .name("lector-pdf-primera".into())
        .spawn(move || {
            for t in trabajos {
                let cola::Trabajo::Hoja { hoja, ancho } = t else {
                    continue;
                };
                let t0 = Instant::now();
                let Some(img) = pindesk_pdf::rapido::hoja_sin_windows(&ruta, hoja, ancho, &medidas)
                else {
                    tracing::debug!(hoja, "lector-pdf: esta hoja espera a Windows");
                    continue;
                };
                tracing::debug!(
                    hoja,
                    ancho,
                    ms = t0.elapsed().as_millis() as u64,
                    "lector-pdf: hoja pintada sin esperar a Windows"
                );
                if salida
                    .send(Llega::Hecho {
                        serie: SERIE_SIN_WINDOWS,
                        trabajo: t,
                        img: Some(img),
                        propia: true,
                    })
                    .is_err()
                {
                    return;
                }
                pindesk_shell::overlay::despertar(ventana);
            }
        });
    if let Err(e) = lanzado {
        tracing::debug!(?e, "lector-pdf: sin hilo para la primera hoja");
    }
}

/// La serie de lo que manda [`primeras_sin_windows`]: la cola entrega desde
/// el 1, asi que no pisa lo visto.
pub(super) const SERIE_SIN_WINDOWS: u64 = 0;

/// Las hojas enteras de lo que se ve en una lista de trabajos.
pub(super) fn hojas_que_se_ven(lista: &[(cola::Prioridad, cola::Trabajo)]) -> Vec<cola::Trabajo> {
    lista
        .iter()
        .filter(|(p, t)| *p == cola::Prioridad::Visible && matches!(t, cola::Trabajo::Hoja { .. }))
        .map(|(_, t)| *t)
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use cola::{Prioridad, Trabajo};

    #[test]
    fn solo_las_hojas_enteras_que_se_ven() {
        let lista = vec![
            (
                Prioridad::Visible,
                Trabajo::Hoja {
                    hoja: 0,
                    ancho: 900,
                },
            ),
            (
                Prioridad::Vecina,
                Trabajo::Hoja {
                    hoja: 1,
                    ancho: 900,
                },
            ),
            (Prioridad::Texto, Trabajo::Texto { hoja: 0 }),
            (
                Prioridad::Visible,
                Trabajo::Hoja {
                    hoja: 2,
                    ancho: 900,
                },
            ),
        ];
        assert_eq!(
            hojas_que_se_ven(&lista),
            vec![
                Trabajo::Hoja {
                    hoja: 0,
                    ancho: 900
                },
                Trabajo::Hoja {
                    hoja: 2,
                    ancho: 900
                },
            ]
        );
    }

    #[test]
    fn caso_negativo_sin_hojas_que_se_vean_no_hay_nada() {
        let lista = vec![
            (
                Prioridad::Vecina,
                Trabajo::Hoja {
                    hoja: 1,
                    ancho: 900,
                },
            ),
            (Prioridad::Texto, Trabajo::Texto { hoja: 0 }),
        ];
        assert!(hojas_que_se_ven(&lista).is_empty());
        assert!(hojas_que_se_ven(&[]).is_empty());
    }

    #[test]
    fn la_apertura_se_dice_una_vez_y_solo_con_una_hoja() {
        let mut a = Apertura::nueva();
        a.ventana();
        a.fotograma();
        a.pintado(0);
        assert!(!a.dicho, "sin hojas pintadas no se dice");
        a.medidas();
        a.hoja(true);
        a.hoja(false);
        assert!(a.sin_windows, "cuenta la primera que llega");
        a.pintado(1);
        assert!(a.dicho);
    }
}
