//! **Lo primero, antes que Windows** (22-nov-2026, «la app siempre lo mas
//! fluida posible»): lo que hacia esperar a la primera hoja de un PDF
//! grande y ya no la hace esperar.
//!
//! - **Las medidas de las hojas** salen del propio PDF
//!   (`pindesk_pdf::vistazo`) en un hilo aparte, **a la vez** que
//!   `Windows.Data.Pdf` abre el documento: la ventana coloca los huecos de
//!   todas las hojas en cuanto llegan, y la primera se pinta nada mas abrir
//!   Windows. Antes se le pedia a Windows la medida de cada hoja, una a una y
//!   en el mismo hilo que dibuja, antes de dibujar nada (5364 `GetPage` con
//!   el manual de Intel). Si el vistazo no sabe decirlas todas igual que
//!   Windows (un PDF raro, uno cifrado sin copia en claro), o no cuenta las
//!   mismas hojas, se le preguntan a Windows como antes.
//! - **Los marcadores del indice** (la primera vez que se abre) se leen en
//!   otro hilo y llegan despues: antes se leia el fichero entero en el hilo
//!   de la ventana antes del primer fotograma. Primero con el lector propio
//!   (`pindesk_pdf::rapido`, Android `f5ab4412`) y, si no, con el vistazo.
//!   Las medidas tambien (`vistazo::medidas_de_fichero` lo prueba primero).
//! - **El texto y los enlaces de una hoja** se sacan con el indice del PDF
//!   ya leido (no en cada hoja que toca el raton) y, en un PDF de mas de
//!   [`super::BYTES_PARA_GUARDAR`], de una proyeccion del fichero y no
//!   leyendolo entero cada vez.

use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use pindesk_motor2d::marcas::Marca;
use pindesk_pdf::vistazo::{Mapa, Vistazo};

use super::{BYTES_PARA_GUARDAR, Estado, Llega, elegir};

/// Las medidas que se estan sacando del PDF mientras Windows lo abre.
pub(super) struct Adelanto(Option<std::thread::JoinHandle<Option<Vec<(f32, f32)>>>>);

/// **Empieza a medir las hojas de `ruta`** sin Windows; si se saben todas,
/// van a la ventana en cuanto se tienen.
pub(super) fn medir(ruta: &Path, salida: &mpsc::Sender<Llega>, ventana: isize) -> Adelanto {
    let ruta = ruta.to_path_buf();
    let salida = salida.clone();
    let hilo = std::thread::Builder::new()
        .name("lector-pdf-medidas".into())
        .spawn(move || {
            let medidas = pindesk_pdf::vistazo::medidas_de_fichero(&ruta)?;
            let _ = salida.send(Llega::Medidas(medidas.clone()));
            pindesk_shell::overlay::despertar(ventana);
            Some(medidas)
        });
    if let Err(e) = &hilo {
        tracing::debug!(?e, "lector-pdf: sin hilo para medir las hojas");
    }
    Adelanto(hilo.ok())
}

impl Adelanto {
    /// **Las medidas de verdad**, ya abierto el documento: las adelantadas si
    /// cuentan las mismas hojas que Windows; si no, las de Windows, y
    /// entonces `true`: hay que mandarlas (las adelantadas, si se mandaron,
    /// eran de otro recuento).
    pub(super) fn recoger(
        self,
        paginas: usize,
        de_windows: impl FnOnce() -> Vec<(f32, f32)>,
    ) -> (Vec<(f32, f32)>, bool) {
        let adelantadas = self.0.and_then(|h| h.join().ok()).flatten();
        elegir_medidas(adelantadas, paginas, de_windows)
    }
}

/// Lo de [`Adelanto::recoger`], sin hilos: se prueba solo.
fn elegir_medidas(
    adelantadas: Option<Vec<(f32, f32)>>,
    paginas: usize,
    de_windows: impl FnOnce() -> Vec<(f32, f32)>,
) -> (Vec<(f32, f32)>, bool) {
    match adelantadas {
        Some(m) if m.len() == paginas => (m, false),
        otra => {
            if let Some(m) = otra {
                tracing::info!(
                    vistazo = m.len(),
                    windows = paginas,
                    "lector-pdf: el vistazo conto otras hojas; mandan las de Windows"
                );
            }
            (de_windows(), true)
        }
    }
}

/// **El texto y los enlaces de la hoja `hoja`.** El PDF se lee una vez si
/// cabe en [`BYTES_PARA_GUARDAR`] (en `guardado`) y su indice se lee una vez
/// (en `vistazo`); si es mas grande, se proyecta en cada pedido en vez de
/// leerlo entero. Con contrasena y abierto: de su copia en claro.
pub(super) fn texto_de_la_hoja<'a>(
    ruta: &Path,
    guardado: &'a OnceCell<Option<Vec<u8>>>,
    vistazo: &mut Option<Option<Vistazo<'a>>>,
    hoja: usize,
) -> Option<elegir::HojaPdf> {
    let legible = pindesk_conclave::archivos::legible(ruta);
    let bytes = guardado.get_or_init(|| {
        let largo = std::fs::metadata(&legible).ok()?.len();
        if largo > BYTES_PARA_GUARDAR {
            return None;
        }
        std::fs::read(&legible).ok()
    });
    let hecho = match bytes {
        Some(b) => match vistazo.get_or_insert_with(|| Vistazo::de_bytes(b)) {
            Some(v) => v.hoja_con_enlaces(hoja),
            // Lo que el vistazo no entiende, como siempre (y da lo mismo).
            None => pindesk_pdf::texto::hoja_con_enlaces(b, hoja),
        },
        None => {
            let mapa = Mapa::abrir(&legible).ok()?;
            match Vistazo::de_bytes(mapa.bytes()) {
                Some(v) => v.hoja_con_enlaces(hoja),
                None => pindesk_pdf::texto::hoja_con_enlaces(mapa.bytes(), hoja),
            }
        }
    };
    let (texto, enlaces) = match hecho {
        Ok(h) => h,
        // **Solo contrasena de propietario** (Android `4bb94442`): lo de
        // siempre no lo lee cifrado; el lector propio lo abre con la vacia
        // (sin los enlaces).
        Err(_) => {
            let d = pindesk_pdf::rapido::abierto(ruta).filter(|d| d.abre_sin_clave())?;
            (pindesk_pdf::rapido::pagina_de_texto(&d, hoja)?, Vec::new())
        }
    };
    Some(elegir::HojaPdf {
        texto,
        enlaces,
        reconocida: false,
    })
}

/// Los marcadores del indice que se estan leyendo en otro hilo.
pub(super) struct IndiceEnCamino(mpsc::Receiver<Option<Vec<Marca>>>);

/// **Los marcadores que ya trae el PDF**, la primera vez que se abre (ver
/// `recoger_el_indice`): si hace falta mirarlos, se leen en otro hilo y se
/// recogen con [`IndiceEnCamino::llegado`]. Devuelve si hay que guardar ya
/// los ajustes (no hacia falta mirar: ya se da por mirado).
pub(super) fn pedir_el_indice(e: &mut Estado, ruta: &Path) -> (bool, Option<IndiceEnCamino>) {
    if e.ajustes.indice {
        return (false, None);
    }
    // Un adjunto del chat cuyo mensaje ya tiene marcas (las puso el movil,
    // o se quitaron todas: el fichero queda vacio) no las recibe.
    if !e.marcas.is_empty() || crate::anotado_del_adjunto::hay_marcas_del_mensaje(ruta) {
        e.ajustes.indice = true;
        return (true, None);
    }
    let (tx, rx) = mpsc::channel();
    let ruta: PathBuf = ruta.to_path_buf();
    let lanzado = std::thread::Builder::new()
        .name("lector-pdf-indice".into())
        .spawn(move || {
            let _ = tx.send(marcas_del_fichero(&ruta));
        });
    match lanzado {
        Ok(_) => (false, Some(IndiceEnCamino(rx))),
        Err(e) => {
            tracing::debug!(?e, "lector-pdf: sin hilo para el indice");
            (false, None)
        }
    }
}

/// Los marcadores del indice de `ruta` como marcas del lector; `None` si no
/// se pudo leer el fichero (y entonces se vuelve a mirar la proxima vez).
fn marcas_del_fichero(ruta: &Path) -> Option<Vec<Marca>> {
    let ahora = super::ahora_ms() as i64;
    // Con el lector propio (Android `f5ab4412`), sin leer el fichero entero y
    // tambien por los destinos con nombre; si no lo entiende, el vistazo.
    if let Some(m) = pindesk_pdf::rapido::marcadores(ruta, pindesk_motor2d::marcas::MAXIMO) {
        return Some(super::marcas_de(m, ahora));
    }
    let mapa = Mapa::abrir(&pindesk_conclave::archivos::legible(ruta)).ok()?;
    Some(match Vistazo::de_bytes(mapa.bytes()) {
        Some(v) => super::marcas_de(v.marcadores(pindesk_motor2d::marcas::MAXIMO), ahora),
        None => super::marcas_del_indice(mapa.bytes(), ahora),
    })
}

impl IndiceEnCamino {
    /// Si ya llegaron: pasan a `e` y devuelve `Some(true)` si hay que
    /// guardar los ajustes. `None` mientras se leen.
    pub(super) fn llegado(&self, e: &mut Estado) -> Option<bool> {
        let marcas = match self.0.try_recv() {
            Ok(m) => m,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        Some(al_llegar_el_indice(e, marcas))
    }

    /// Esperando a que lleguen (para las pruebas).
    #[cfg(test)]
    pub(super) fn esperar(self, e: &mut Estado) -> bool {
        al_llegar_el_indice(e, self.0.recv().ok().flatten())
    }
}

/// Las marcas del indice, si mientras se leian no se puso ninguna a mano.
/// Solo se da el indice por mirado si se pudo leer el fichero.
fn al_llegar_el_indice(e: &mut Estado, marcas: Option<Vec<Marca>>) -> bool {
    let Some(marcas) = marcas else {
        return false;
    };
    e.ajustes.indice = true;
    if e.marcas.is_empty() && !marcas.is_empty() {
        tracing::info!(
            cuantos = marcas.len(),
            "marcadores recogidos del indice del PDF"
        );
        e.marcas = marcas;
    }
    true
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn mandan_las_medidas_adelantadas_si_cuentan_las_mismas_hojas_que_windows() {
        let pedidas = std::cell::Cell::new(0);
        let de_windows = || {
            pedidas.set(pedidas.get() + 1);
            vec![(1.0, 2.0); 3]
        };
        let (m, mandar) = elegir_medidas(Some(vec![(5.0, 7.0); 3]), 3, de_windows);
        assert_eq!(m, vec![(5.0, 7.0); 3]);
        assert!(!mandar, "ya se mandaron");
        assert_eq!(pedidas.get(), 0, "a Windows no se le pregunta");
        // Casos negativos: otro recuento, o sin vistazo: las de Windows, y se mandan.
        let (m, mandar) = elegir_medidas(Some(vec![(5.0, 7.0); 2]), 3, de_windows);
        assert_eq!((m.len(), mandar), (3, true));
        let (m, mandar) = elegir_medidas(None, 3, de_windows);
        assert_eq!((m, mandar), (vec![(1.0, 2.0); 3], true));
        assert_eq!(pedidas.get(), 2);
    }
}
