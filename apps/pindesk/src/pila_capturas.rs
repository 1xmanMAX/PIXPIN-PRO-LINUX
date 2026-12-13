//! **La pila de capturas, fundida con la bandeja temporal** (13-dic-2026).
//!
//! Antes (2-oct) era un recuadro propio en una esquina (`pindesk-pila`): tras
//! cada captura salia; un clic lo armaba y cada captura se sumaba a la
//! tanda hasta soltarlo; un Ctrl+V pegaba la tanda entera. El dueno pidio
//! «que lo de agrupar capturas de pantalla se fusione con esta funcion»: ya
//! no hay dos interfaces para lo mismo.
//!
//! - **Una tanda es UN elemento de grupo de la bandeja** (sus capturas
//!   dentro, `pindesk_bandeja::Elemento::piezas`): se copia, se arrastra y
//!   se abre entera, y se despliega para sacar una sola.
//! - **La pestana del borde hace de recuadro**: ensena la captura los
//!   `icono_segundos` (ajuste redirigido) y, armada, lleva el borde azul.
//!   Se arma con «Agrupar», en la ventana de la bandeja o en el menu de la
//!   pestana (`crate::bandeja_temporal::armar`).
//! - **Cuando se agrupa**: con «Agrupar» armado, siempre; sin armar, si la
//!   captura llega dentro de los `icono_segundos` de la anterior (lo que
//!   hacia el recuadro mientras se veia). Con `apilar_segundos = 0`, nunca:
//!   una captura, una imagen en el portapapeles y un elemento suelto.
//! - **Una captura entra una sola vez**: por aqui
//!   (`crate::bandeja_temporal::guardar_captura`). Su imagen va al
//!   portapapeles con la marca de PinDesk, y el vigia del portapapeles no la
//!   guarda otra vez.
//!
//! # Nada lento en el hilo principal
//!
//! El hilo principal es el que abre el overlay de la captura siguiente. Aqui
//! solo se reserva el nombre del PNG en la carpeta de capturas (crear el
//! fichero vacio: que dos capturas seguidas no se pisen) y se encargan las
//! cosas: el portapapeles se publica en su hilo, y codificar el PNG (una
//! sola vez), escribirlo, la miniatura y la tanda van al hilo de la bandeja.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use pindesk_codec::ImagenRgba;
use pindesk_store::{Capturas, Ubicacion};

/// El hilo del portapapeles. Nace con la primera captura y duerme en su
/// canal el resto del tiempo: montar el mapa de bits de una captura grande
/// son decenas de ms que no pueden ir en el hilo principal.
struct HiloPortapapeles {
    tx: Sender<Arc<ImagenRgba>>,
}

impl HiloPortapapeles {
    fn lanzar() -> Option<HiloPortapapeles> {
        let (tx, rx) = channel::<Arc<ImagenRgba>>();
        let lanzado = std::thread::Builder::new()
            .name("portapapeles-capturas".into())
            .spawn(move || {
                while let Ok(imagen) = rx.recv() {
                    copiar(&imagen);
                }
            });
        match lanzado {
            Ok(_) => Some(HiloPortapapeles { tx }),
            Err(e) => {
                tracing::warn!(?e, "no se pudo lanzar el hilo del portapapeles");
                None
            }
        }
    }
}

/// La captura al portapapeles, con la marca de PinDesk (ya entro en la
/// bandeja por aqui: el vigia no la guarda otra vez).
fn copiar(imagen: &ImagenRgba) {
    if let Err(e) = pindesk_codec::portapapeles::marcado(|| pindesk_codec::copiar_imagen(imagen)) {
        tracing::warn!(?e, "la captura no se pudo copiar al portapapeles");
    }
}

pub struct PilaCapturas {
    /// Si se agrupan capturas (`apilar_segundos` distinto de cero).
    apilar: bool,
    /// El plazo en que una captura se suma a la anterior sin armar.
    plazo: Duration,
    ultima: Option<Instant>,
    portapapeles: Option<HiloPortapapeles>,
}

impl PilaCapturas {
    pub fn nueva(ajustes: &Capturas) -> PilaCapturas {
        let mut p = PilaCapturas {
            apilar: true,
            plazo: Duration::ZERO,
            ultima: None,
            portapapeles: None,
        };
        p.ajustar(ajustes);
        p
    }

    /// Los ajustes cambiaron (la ventana de Ajustes se cerro con cambios).
    pub fn ajustar(&mut self, ajustes: &Capturas) {
        self.apilar = ajustes.apilar_segundos != 0;
        self.plazo = Duration::from_secs(u64::from(ajustes.icono_segundos));
    }

    /// Manda la imagen al hilo del portapapeles (lo lanza si hace falta).
    /// Si no hay hilo posible, se hace aqui: lento, pero la captura llega.
    fn al_portapapeles(&mut self, imagen: Arc<ImagenRgba>) {
        if self.portapapeles.is_none() {
            self.portapapeles = HiloPortapapeles::lanzar();
        }
        let imagen = match &self.portapapeles {
            Some(h) => match h.tx.send(imagen) {
                Ok(()) => return,
                Err(std::sync::mpsc::SendError(i)) => {
                    self.portapapeles = None;
                    i
                }
            },
            None => imagen,
        };
        copiar(&imagen);
    }

    /// **Una captura recien hecha que iba al portapapeles**: la imagen
    /// suelta al portapapeles (como siempre) y a la bandeja, suelta o en su
    /// tanda. Que falle reservar el PNG de la carpeta de capturas se
    /// registra y se sigue: perder el fichero es una molestia, perder la
    /// captura es el fallo.
    pub fn entrar(&mut self, imagen: ImagenRgba, ubicacion: &Ubicacion) -> Result<()> {
        let t0 = Instant::now();
        let imagen = Arc::new(imagen);
        self.al_portapapeles(Arc::clone(&imagen));
        let agrupar = self.apilar
            && (crate::bandeja_temporal::agrupando()
                || self.ultima.is_some_and(|t| t.elapsed() <= self.plazo));
        self.ultima = Some(Instant::now());
        // La carpeta de capturas (la galeria, la caducidad, las
        // automatizaciones «al capturar») sigue recibiendo su PNG con la
        // pila encendida, como antes.
        let destino = if self.apilar {
            reservar_ruta(ubicacion)
                .map_err(|e| tracing::warn!(?e, "la captura no tendra fichero en su carpeta"))
                .ok()
        } else {
            None
        };
        crate::bandeja_temporal::guardar_captura(imagen, destino, agrupar);
        tracing::info!(
            agrupar,
            ms = t0.elapsed().as_millis() as u64,
            "captura a la bandeja"
        );
        Ok(())
    }
}

/// Elige la ruta del PNG y la RESERVA creando el fichero vacio.
///
/// Reservar importa porque el PNG se escribe despues, en otro hilo: sin el
/// fichero en su sitio, dos capturas seguidas verian libre el mismo
/// `captura-NNNN.png` y la segunda pisaria a la primera.
fn reservar_ruta(ubicacion: &Ubicacion) -> Result<PathBuf> {
    let ruta = crate::ruta_captura_libre(ubicacion)?;
    // `CF_HDROP` rechaza las rutas relativas; en portable la raiz sale del
    // ejecutable y ya es absoluta, pero no cuesta nada asegurarlo.
    let ruta: PathBuf = std::path::absolute(&ruta).unwrap_or(ruta);
    reservar(&ruta)?;
    Ok(ruta)
}

fn reservar(ruta: &Path) -> Result<()> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(ruta)
        .map(|_| ())
        .with_context(|| format!("no se pudo reservar {}", ruta.display()))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reservar_dos_veces_la_misma_ruta_falla() {
        // Es lo que impide que dos capturas seguidas se pisen el fichero
        // mientras el primero aun se esta escribiendo.
        let ruta =
            std::env::temp_dir().join(format!("pixpin-pila-reserva-{}.png", std::process::id()));
        let _ = std::fs::remove_file(&ruta);
        assert!(reservar(&ruta).is_ok());
        assert!(reservar(&ruta).is_err());
        let _ = std::fs::remove_file(&ruta);
    }

    #[test]
    fn sin_apilar_no_se_agrupa_y_el_plazo_sale_de_los_ajustes() {
        let mut a = Capturas::default();
        let p = PilaCapturas::nueva(&a);
        assert!(p.apilar);
        assert_eq!(p.plazo, Duration::from_secs(u64::from(a.icono_segundos)));
        // Caso negativo: con `apilar_segundos = 0`, apagada.
        a.apilar_segundos = 0;
        let p = PilaCapturas::nueva(&a);
        assert!(!p.apilar);
    }
}
