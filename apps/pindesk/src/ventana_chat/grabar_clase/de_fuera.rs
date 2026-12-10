//! **Las capturas de fuera, a la grabacion** (8-dic-2026, el estudiante:
//! «mientras se graba, cualquier captura que haga, de cualquier parte de
//! cualquier pantalla, que se adjunte sola a la grabacion con su minuto»).
//!
//! Mientras se graba, un hilo («clase-de-fuera») recoge tres caminos:
//!
//! - **La captura de PinDesk** (la de siempre, en todas las pantallas): la
//!   adjunta `captura2::a_la_clase`; aqui solo llega su huella
//!   ([`de_pindesk`]) para no adjuntarla otra vez si se copio.
//! - **El portapapeles**: Imprimir pantalla y Win+Mayus+S dejan ahi su
//!   imagen. Cuenta lo copiado despues de empezar
//!   (`capturas_de_la_grabacion::Portapapeles`).
//! - **La carpeta de capturas de Windows** (Win+Impr Pant y, en Windows 11,
//!   Recortes): los PNG nuevos, ya escritos
//!   (`capturas_de_la_grabacion::CarpetaVigilada`).
//!
//! La misma captura llega a menudo por dos caminos (Win+Mayus+S la deja en
//! el portapapeles y en la carpeta; la de PinDesk con «Copiar», aqui y en el
//! portapapeles): entra una vez (`Huellas`, por su color). Lo que entra va
//! como las capturas de siempre: un PNG a resolucion entera, en su minuto,
//! apuntado en el diario y en la nota igual que las de «Captura».

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pindesk_codec::imagen::ImagenRgba;
use pindesk_proyecto::capturas_de_la_grabacion::{
    CarpetaVigilada, Fichero, Huellas, Portapapeles, huella_rgb,
};

/// Lo que se mira el portapapeles (y se espera a la captura de PinDesk).
const PASO: Duration = Duration::from_millis(300);
/// Lo que se mira la carpeta de capturas.
const PASO_CARPETA: Duration = Duration::from_millis(1_000);

/// Una captura de fuera, lista para la grabacion: su PNG y cuando se hizo.
pub(super) struct Llegada {
    pub png: Vec<u8>,
    pub cuando: Instant,
}

/// Por donde la captura de PinDesk llega al hilo, mientras se graba.
static DE_PINDESK: Mutex<Option<Sender<(ImagenRgba, Instant)>>> = Mutex::new(None);

/// **Una captura hecha con la herramienta de PinDesk**, para la grabacion en
/// marcha (si la hay). Devuelve si se recogio.
pub(crate) fn de_pindesk(imagen: ImagenRgba) -> bool {
    DE_PINDESK
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .is_some_and(|tx| tx.send((imagen, Instant::now())).is_ok())
}

/// El hilo que vigila, mientras se graba.
#[derive(Default)]
pub(super) struct DeFuera {
    vivo: Option<Arc<AtomicBool>>,
    llegadas: Option<Receiver<Llegada>>,
}

impl DeFuera {
    /// Empieza a vigilar (si no vigilaba ya).
    pub(super) fn empezar(&mut self) {
        if self.vivo.is_some() {
            return;
        }
        let vivo = Arc::new(AtomicBool::new(true));
        let (tx_pindesk, rx_pindesk) = channel();
        let (tx, rx) = channel();
        let suyo = Arc::clone(&vivo);
        let lanzado = std::thread::Builder::new()
            .name("clase-de-fuera".into())
            .spawn(move || vigilar(&suyo, &rx_pindesk, &tx));
        match lanzado {
            Ok(_) => {
                *DE_PINDESK.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx_pindesk);
                self.vivo = Some(vivo);
                self.llegadas = Some(rx);
            }
            Err(e) => tracing::warn!(?e, "no se pudo lanzar la vigia de capturas de la clase"),
        }
    }

    /// Deja de vigilar: lo que ya llego se recoge aun con [`Self::recoger`].
    pub(super) fn parar(&mut self) {
        *DE_PINDESK.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if let Some(v) = self.vivo.take() {
            v.store(false, Ordering::SeqCst);
        }
    }

    /// Lo que ya llego, sin esperar.
    pub(super) fn recoger(&mut self) -> Vec<Llegada> {
        match &self.llegadas {
            Some(rx) => rx.try_iter().collect(),
            None => Vec::new(),
        }
    }
}

impl Drop for DeFuera {
    fn drop(&mut self) {
        self.parar();
    }
}

/// Lo que hay en la carpeta de capturas, como lo quiere la vigia.
fn listar(carpeta: &Path) -> Vec<Fichero> {
    let Ok(leida) = std::fs::read_dir(carpeta) else {
        return Vec::new();
    };
    leida
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            if !m.is_file() {
                return None;
            }
            let modificado_ms = m
                .modified()
                .ok()?
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_millis() as i64;
            Some(Fichero {
                nombre: e.file_name().to_string_lossy().into_owned(),
                modificado_ms,
                tamano: m.len(),
            })
        })
        .collect()
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// El hilo: hasta que `vivo` se apague.
fn vigilar(vivo: &AtomicBool, de_pindesk: &Receiver<(ImagenRgba, Instant)>, tx: &Sender<Llegada>) {
    let carpeta: Option<PathBuf> = pindesk_sistema::entorno::carpeta_de_capturas()
        .ok()
        .filter(|c| c.is_dir());
    let mut vigilada = CarpetaVigilada::nueva(
        &carpeta.as_deref().map(listar).unwrap_or_default(),
        ahora_ms(),
    );
    let mut portapapeles = Portapapeles::desde(pindesk_codec::portapapeles::secuencia());
    let mut huellas = Huellas::default();
    let reloj = Instant::now();
    let mut carpeta_mirada = Instant::now();
    // Si entra (no la habia), la pasa a PNG y la manda.
    // Con `png` None y `cuando` None solo apunta la huella (la de PinDesk).
    let mut entrar = |imagen: &ImagenRgba, png: Option<Vec<u8>>, cuando: Option<Instant>| -> bool {
        let huella = huella_rgb(imagen.ancho, imagen.alto, &imagen.pixeles);
        if !huellas.nueva(huella, reloj.elapsed().as_millis() as i64) {
            return true;
        }
        let Some(cuando) = cuando else {
            return true;
        };
        let png = match png {
            Some(p) => p,
            None => match pindesk_codec::codificar_png(imagen) {
                Ok(p) => p,
                Err(e) => {
                    tracing::warn!(?e, "una captura de fuera no se pudo pasar a PNG");
                    return true;
                }
            },
        };
        tx.send(Llegada { png, cuando }).is_ok()
    };
    while vivo.load(Ordering::SeqCst) {
        match de_pindesk.recv_timeout(PASO) {
            // La de PinDesk ya la adjunta `captura2::a_la_clase` (con su
            // chapa para no adjuntarla): aqui solo se apunta su huella, para
            // que el portapapeles no la meta otra vez.
            Ok((imagen, _cuando)) => {
                entrar(&imagen, None, None);
            }
            Err(RecvTimeoutError::Timeout) => {}
            // Ya no se graba: la vigia se acaba en la vuelta siguiente.
            Err(RecvTimeoutError::Disconnected) => std::thread::sleep(PASO),
        }
        if !vivo.load(Ordering::SeqCst) {
            break;
        }
        // Imprimir pantalla y Win+Mayus+S: una imagen nueva en el
        // portapapeles (lo demas que se copie no cuenta).
        if portapapeles.cambio(pindesk_codec::portapapeles::secuencia())
            && let Some(pindesk_codec::ContenidoPortapapeles::Imagen(imagen)) =
                pindesk_codec::portapapeles::leer()
            && !entrar(&imagen, None, Some(Instant::now()))
        {
            break;
        }
        // La carpeta de capturas, despacio.
        if let Some(c) = carpeta.as_deref()
            && carpeta_mirada.elapsed() >= PASO_CARPETA
        {
            carpeta_mirada = Instant::now();
            for nombre in vigilada.mirar(&listar(c)) {
                let ruta = c.join(&nombre);
                let leida = std::fs::read(&ruta)
                    .map_err(anyhow::Error::from)
                    .and_then(|b| {
                        let imagen = pindesk_codec::imagen::cargar_bytes(&b)?;
                        Ok((b, imagen))
                    });
                match leida {
                    Ok((png, imagen)) => {
                        if !entrar(&imagen, Some(png), Some(Instant::now())) {
                            return;
                        }
                    }
                    Err(e) => tracing::warn!(?e, %nombre, "una captura de la carpeta no se leyo"),
                }
            }
        }
    }
}

impl super::Estado {
    /// Empieza o deja de vigilar las capturas de fuera (al empezar y al
    /// acabar de grabar).
    pub(super) fn vigilar_de_fuera(&mut self, si: bool) {
        if si {
            self.de_fuera.empezar();
        } else {
            self.de_fuera.parar();
        }
    }

    /// **Las capturas de fuera que ya llegaron**, a la grabacion: en el
    /// minuto en que se hicieron, como las de «Captura» (al diario, a la
    /// nota y con su destello y su aviso).
    pub(super) fn de_fuera(&mut self, r: &super::Rotulos) {
        let llegadas = self.de_fuera.recoger();
        let super::Fase::Grabando(g) = &self.fase else {
            return;
        };
        let llevado = g.llevado_ms();
        for l in llegadas {
            let tardo = l.cuando.elapsed().as_millis() as i64;
            let ms = pindesk_proyecto::capturas_de_la_grabacion::ms_de_la_captura(llevado, tardo);
            self.anadir_captura(super::Captura::de_pantalla(ms, l.png));
            self.destello = Some((Instant::now(), false));
            self.avisar(super::con(&r.captura_hecha, &super::minuto(ms)));
        }
    }
}
