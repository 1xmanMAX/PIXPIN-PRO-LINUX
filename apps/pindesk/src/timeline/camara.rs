//! **La camara del modo «Camara» del timeline** (Android `8ca28c4c`): un
//! clic hace una foto y mantener pulsado graba un video ligero (720p como
//! mucho, `pindesk_timeline::entrada::modo_de_video_ligero`), cada uno su
//! momento.
//!
//! Como la camara de la reunion presencial
//! (`ventana_chat::grabar_clase::camara`), vive en su hilo, en el
//! apartamento multihilo que pide `MediaCapture`: abrirla tarda un segundo
//! y la ventana no puede esperar. Se abre al entrar en el modo y se cierra
//! al salir (o al cerrar la ventana): la luz de la camara no se queda
//! encendida mientras se escribe.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Instant;

use pindesk_capture::camara::{self, Camara, Flujo, OpcionesClip};
use pindesk_proyecto::presencial::{self, FalloDeCamara, ModoDeCamara};
use pindesk_timeline::entrada;

enum Encargo {
    Foto,
    EmpezarClip(PathBuf),
    /// Parar el clip; con `false` se tira (se solto fuera del boton).
    PararClip(bool),
}

/// Lo que vuelve del hilo.
pub(super) enum Vuelta {
    Abierta(Result<(), FalloDeCamara>),
    Foto(Result<Vec<u8>, FalloDeCamara>),
    ClipEmpezado(Result<(), FalloDeCamara>),
    /// El clip cerrado con su duracion (`None` si se tiro o no se cerro).
    ClipParado(Option<(PathBuf, i64)>),
}

/// La camara abierta, en su hilo. Soltarla la cierra.
pub(super) struct Camarografo {
    tx: Sender<Encargo>,
    rx: Receiver<Vuelta>,
    /// Grabando un clip desde entonces.
    clip: Option<Instant>,
}

impl Camarografo {
    /// Abre la primera camara del equipo (la de delante si hay varias).
    pub(super) fn abrir() -> Option<Camarografo> {
        let (tx, encargos) = channel::<Encargo>();
        let (vueltas, rx) = channel::<Vuelta>();
        let lanzado = std::thread::Builder::new()
            .name("timeline-camara".into())
            .spawn(move || hilo(encargos, vueltas));
        match lanzado {
            Ok(_) => Some(Camarografo { tx, rx, clip: None }),
            Err(e) => {
                tracing::warn!(?e, "no se pudo lanzar el hilo de la camara del timeline");
                None
            }
        }
    }

    pub(super) fn foto(&self) {
        let _ = self.tx.send(Encargo::Foto);
    }

    pub(super) fn empezar_clip(&mut self, ruta: PathBuf) {
        if self.clip.is_none() && self.tx.send(Encargo::EmpezarClip(ruta)).is_ok() {
            self.clip = Some(Instant::now());
        }
    }

    pub(super) fn parar_clip(&mut self, guardar: bool) {
        if self.clip.take().is_some() {
            let _ = self.tx.send(Encargo::PararClip(guardar));
        }
    }

    pub(super) fn grabando(&self) -> Option<std::time::Duration> {
        self.clip.map(|d| d.elapsed())
    }

    pub(super) fn recoger(&mut self) -> Vec<Vuelta> {
        let v: Vec<Vuelta> = self.rx.try_iter().collect();
        if v.iter().any(|x| matches!(x, Vuelta::ClipEmpezado(Err(_)))) {
            self.clip = None;
        }
        v
    }
}

fn modos_puros(v: &[camara::ModoCamara]) -> Vec<ModoDeCamara> {
    v.iter()
        .map(|m| ModoDeCamara {
            ancho: m.ancho,
            alto: m.alto,
            formato: m.formato.clone(),
            fps: m.fps,
        })
        .collect()
}

fn fotos_a_lo_mas_grande(c: &Camara) {
    let modos = c.modos(Flujo::Foto);
    if let Some(i) = presencial::mejor_modo(&modos_puros(&modos))
        && let Err(e) = c.poner_modo(Flujo::Foto, i)
    {
        tracing::info!(?e, "la camara se queda en su resolucion de fotos");
    }
}

fn fallo(e: &camara::ErrorCamara) -> FalloDeCamara {
    presencial::fallo_de_codigo(e.codigo)
}

fn hilo(encargos: Receiver<Encargo>, vueltas: Sender<Vuelta>) {
    let _com = camara::Apartamento::iniciar();
    let abierta = camara::camaras().map_err(|e| fallo(&e)).and_then(|v| {
        let info = v
            .iter()
            .find(|c| c.lado == camara::LadoCamara::Delante)
            .or(v.first())
            .ok_or(FalloDeCamara::SinCamara)?;
        Camara::abrir(&info.id, true).map_err(|e| fallo(&e))
    });
    let mut c = match abierta {
        Ok(c) => {
            fotos_a_lo_mas_grande(&c);
            let _ = vueltas.send(Vuelta::Abierta(Ok(())));
            c
        }
        Err(f) => {
            tracing::info!(?f, "la camara del timeline no se abrio");
            let _ = vueltas.send(Vuelta::Abierta(Err(f)));
            return;
        }
    };
    let hevc = pindesk_motor_video::hay_hevc_por_hardware();
    let mut clip: Option<(PathBuf, Instant)> = None;
    let parar = |c: &mut Camara, clip: &mut Option<(PathBuf, Instant)>, guardar: bool| {
        let (ruta, desde) = clip.take()?;
        let duracion_ms = desde.elapsed().as_millis() as i64;
        let parado = c.parar_clip();
        fotos_a_lo_mas_grande(c);
        match parado {
            Ok(()) if guardar && ruta.is_file() => Some((ruta, duracion_ms)),
            otro => {
                if let Err(e) = otro {
                    tracing::warn!(?e, "el video del timeline no se cerro");
                }
                let _ = std::fs::remove_file(&ruta);
                None
            }
        }
    };
    for e in encargos {
        let vuelta = match e {
            Encargo::Foto => Vuelta::Foto(c.foto_jpeg().map_err(|e| {
                tracing::warn!(?e, "la camara del timeline no hizo la foto");
                fallo(&e)
            })),
            Encargo::EmpezarClip(ruta) => {
                let modos = c.modos(Flujo::Video);
                let (mut w, mut h) = (1280, 720);
                let tamanos: Vec<_> = modos.iter().map(|m| (m.ancho, m.alto, m.fps)).collect();
                if let Some(i) = entrada::modo_de_video_ligero(&tamanos) {
                    match c.poner_modo(Flujo::Video, i) {
                        Ok(()) => (w, h) = (modos[i].ancho, modos[i].alto),
                        Err(e) => tracing::info!(?e, "el video va con el modo de la camara"),
                    }
                }
                let o = OpcionesClip {
                    hevc,
                    bits: entrada::bits_de_video(hevc),
                    bits_sonido: entrada::BITS_DE_SONIDO,
                };
                match c.empezar_clip(&ruta, o) {
                    Ok(en_hevc) => {
                        tracing::info!(w, h, en_hevc, "video del timeline empezado");
                        clip = Some((ruta, Instant::now()));
                        Vuelta::ClipEmpezado(Ok(()))
                    }
                    Err(e) => {
                        tracing::warn!(?e, "el video del timeline no empezo");
                        let _ = std::fs::remove_file(&ruta);
                        fotos_a_lo_mas_grande(&c);
                        Vuelta::ClipEmpezado(Err(fallo(&e)))
                    }
                }
            }
            Encargo::PararClip(guardar) => Vuelta::ClipParado(parar(&mut c, &mut clip, guardar)),
        };
        if vueltas.send(vuelta).is_err() {
            break;
        }
    }
    // La ventana solto la camara a mitad de un video: se tira.
    let _ = parar(&mut c, &mut clip, false);
}
