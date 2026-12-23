//! **Lo que tarda, fuera del hilo de la ventana**: copiar un archivo del
//! equipo al chat de una base, sacar su huella SHA-256 o borrar una base para
//! siempre (que antes copia lo que otros siguen usando). La parte del disco
//! va en su hilo; lo que toca la Mesa vuelve al de la ventana
//! ([`Mesa::recoger`], el mismo sitio por el que llega la respuesta de la IA).
//! Lo que se va a enlazar queda ademas apuntado en el disco (`por_enlazar`):
//! con la ventana ya cerrada, la fila se hace al abrir otra.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, mpsc};

use pindesk_almacen::por_enlazar::{self, PorEnlazar};
use pindesk_bases::conectores::filas_de_fuera::MensajeParaFila;
use pindesk_bases::modelo::*;
use pindesk_store::Catalogo;

use super::Mesa;
use super::ia::GuardaEnElChat;
use super::textos::{con, t};

/// Lo que queda por hacer en el hilo de la ventana.
pub(super) type Vuelta = Box<dyn FnOnce(&mut Mesa, &Catalogo) + Send>;

/// Un trabajo en marcha. Si su hilo se cae sin contestar, `si_falla`.
pub(super) struct EnFondo {
    recibir: mpsc::Receiver<Vuelta>,
    si_falla: Vuelta,
}

/// Cada cuanto se mira si acabo, mientras haya algo en marcha.
pub(super) const CADA_MS: u32 = 100;

/// Los pedidos que esta haciendo un hilo de este proceso, de esta ventana o de
/// una que ya se cerro.
static EN_MARCHA: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

/// Si puede haber algo apuntado que nadie este haciendo: al empezar, y cuando
/// un hilo acabo sin ventana que hiciera la fila.
static REPASAR: AtomicBool = AtomicBool::new(true);

fn en_marcha() -> std::sync::MutexGuard<'static, BTreeSet<String>> {
    EN_MARCHA.lock().unwrap_or_else(|e| e.into_inner())
}

/// Un pedido en marcha. Va con el hasta que hay fila; si por el camino se
/// pierde (la ventana se cerro, el hilo se cayo), otra lo retoma.
struct EnMarcha {
    id: String,
    hecho: bool,
}

impl EnMarcha {
    /// Nada si ya lo esta haciendo otro.
    fn empezar(id: &str) -> Option<EnMarcha> {
        en_marcha().insert(id.to_string()).then(|| EnMarcha {
            id: id.to_string(),
            hecho: false,
        })
    }

    /// Ya no hay que retomarlo.
    fn acabado(mut self) {
        self.hecho = true;
    }
}

impl Drop for EnMarcha {
    fn drop(&mut self) {
        en_marcha().remove(&self.id);
        if !self.hecho {
            REPASAR.store(true, Ordering::SeqCst);
            super::refrescar();
        }
    }
}

impl GuardaEnElChat {
    /// [`GuardaEnElChat::guardar`] copiando el fichero por trozos: para otro
    /// hilo. Devuelve el mensaje nuevo.
    pub(super) fn guardar_fichero(
        &self,
        base: &IdBase,
        nombre: &str,
        origen: &Path,
    ) -> Option<pindesk_proyecto::cuaderno::Mensaje> {
        let chat = pindesk_almacen::colecciones::chat_de(base.as_str());
        match pindesk_proyecto::almacen::copiar_adjunto(&self.raiz, &chat, nombre, origen) {
            Ok((ruta, bytes)) => self.apuntar(&chat, nombre, &ruta, bytes),
            Err(e) => {
                tracing::warn!(?e, "no se pudo copiar un archivo al chat de la base");
                None
            }
        }
    }
}

impl Mesa {
    /// Hace `trabajo` en otro hilo; lo que devuelve se hace en este.
    pub(super) fn en_fondo(
        &mut self,
        trabajo: impl FnOnce() -> Vuelta + Send + 'static,
        si_falla: impl FnOnce(&mut Mesa, &Catalogo) + Send + 'static,
    ) {
        let (tx, recibir) = mpsc::channel();
        // Si el hilo no nace, `tx` se suelta y cuenta como caido.
        let lanzado = std::thread::Builder::new()
            .name("mesa-en-fondo".into())
            .spawn(move || {
                let _ = tx.send(trabajo());
            });
        if let Err(e) = lanzado {
            tracing::warn!(?e, "no se pudo lanzar un trabajo de la Mesa");
        }
        self.trabajos.push(EnFondo {
            recibir,
            si_falla: Box::new(si_falla),
        });
    }

    /// Lo que acabo de los trabajos en marcha. Devuelve si hubo algo.
    pub(super) fn recoger_lo_de_fondo(&mut self, textos: &Catalogo) -> bool {
        self.retomar_lo_apuntado(textos);
        let mut hechos: Vec<Vuelta> = Vec::new();
        let mut siguen = Vec::new();
        for t in std::mem::take(&mut self.trabajos) {
            match t.recibir.try_recv() {
                Ok(v) => hechos.push(v),
                Err(mpsc::TryRecvError::Empty) => siguen.push(t),
                Err(mpsc::TryRecvError::Disconnected) => hechos.push(t.si_falla),
            }
        }
        self.trabajos = siguen;
        let algo = !hechos.is_empty();
        for v in hechos {
            v(self, textos);
        }
        algo
    }

    /// **Enlaza `p`** a su fila (o hace una por archivo). Lo que haya que
    /// leer entero —copiar un archivo del equipo, sacar una huella— va antes
    /// en otro hilo; si no hay nada que leer, se enlaza ya.
    pub(super) fn enlazar_luego(&mut self, mut p: PorEnlazar, textos: &Catalogo) {
        let (true, Some(raiz), Some(almacen)) =
            (p.tarda(), self.raiz.clone(), self.almacen.clone())
        else {
            self.acabar_de_enlazar(&p, textos);
            return;
        };
        let Some(marca) = EnMarcha::empezar(&p.id) else {
            return;
        };
        // Antes de empezar: si se cierra la ventana o la app, se acaba al
        // volver a abrir.
        if let Err(e) = por_enlazar::poner(&raiz, &p) {
            tracing::warn!(?e, "no se pudo apuntar lo que se va a enlazar");
        }
        let guarda = GuardaEnElChat {
            raiz,
            aparato: self.aparato.clone(),
            almacen,
        };
        self.en_fondo(
            move || {
                let base = p.base.clone();
                let copiado = por_enlazar::copiar(&guarda.raiz, &mut p, &|nombre, f| {
                    guarda.guardar_fichero(&base, nombre, f)
                });
                Box::new(move |m: &mut Mesa, textos: &Catalogo| {
                    // Lo recien guardado no esta aun en lo leido del chat.
                    m.adjuntos.borrow_mut().clear();
                    // Sin la base (no se pudo leer), sigue apuntado para la
                    // proxima vez.
                    if copiado && m.repo.borrow().base(&p.base).is_some() {
                        if m.acabar_de_enlazar(&p, textos) {
                            por_enlazar::quitar(&guarda.raiz, &p.id);
                        }
                    } else {
                        m.avisar(textos.t("mesa-no-se-pudo-anadir"));
                    }
                    marca.acabado();
                })
            },
            // Se cayo: `EnMarcha` lo deja para retomarlo, y si no hay manera
            // se dice alli.
            |_, _| {},
        );
    }

    /// Lo de `p` ya esta todo en el chat de su base: la fila, y lo que no se
    /// pudo copiar. `false`: la fila no se pudo escribir y hay que volver a
    /// probar; lo copiado sigue apuntado.
    fn acabar_de_enlazar(&mut self, p: &PorEnlazar, textos: &Catalogo) -> bool {
        let faltan = (!p.fallidos.is_empty()).then(|| p.fallidos.join(", "));
        if let Some(x) = &p.mensaje {
            let uid = p.elementos.iter().find_map(|x| match &x.archivo {
                RefArchivo::Mensaje(uid, _) => Some(uid.clone()),
                RefArchivo::Enlace(_) => None,
            });
            let mensaje = MensajeParaFila {
                modo: x.modo.filter(|_| uid.is_some()),
                uid,
                texto: x.texto.clone(),
                nombre: x.nombre.clone(),
            };
            let plantilla = x.plantilla.as_deref();
            return self.anadir_la_fila(&p.base, &mensaje, plantilla, faltan.as_deref(), textos);
        }
        let sin = |f: &str| con(textos, "mesa-b-no-copiados", &[t(f)]);
        if p.elementos.is_empty() {
            self.avisar(faltan.map_or_else(|| textos.t("mesa-b-no-se-pudo"), |f| sin(&f)));
            return true;
        }
        // La fila pudo irse mientras se copiaba: entonces no hay que insistir.
        let esta = p.fila.as_ref().is_none_or(|(f, _)| {
            let r = self.repo.borrow();
            r.filas(&p.base).fila(f).is_some()
        });
        let hecho = self.enlazar_en(&p.base, p.fila.as_ref(), &p.elementos, textos);
        if !hecho {
            self.avisar(textos.t("mesa-no-se-pudo-anadir"));
        }
        if let (Some(f), Some(a)) = (faltan, self.aviso.as_mut()) {
            a.texto = format!("{}. {}", a.texto, sin(&f));
        }
        hecho || !esta
    }

    /// **Lo que quedo a medias** al cerrarse la ventana o la app, si lo hay y
    /// nadie lo esta haciendo.
    fn retomar_lo_apuntado(&mut self, textos: &Catalogo) {
        let (Some(raiz), Some(_)) = (self.raiz.clone(), self.almacen.as_ref()) else {
            return;
        };
        if !REPASAR.swap(false, Ordering::SeqCst) {
            return;
        }
        for mut p in por_enlazar::pendientes(&raiz) {
            if en_marcha().contains(&p.id) {
                continue;
            }
            p.intentos += 1;
            if p.intentos > por_enlazar::MAX_INTENTOS {
                por_enlazar::quitar(&raiz, &p.id);
                if let Some(t) = &p.tirar {
                    let _ = std::fs::remove_dir_all(t);
                }
                let mut l = p.fallidos;
                l.extend(p.ficheros.into_iter().map(|f| f.1));
                l.extend(p.elementos.into_iter().map(|x| x.nombre));
                self.avisar(con(textos, "mesa-b-no-copiados", &[t(&l.join(", "))]));
            } else if p.tarda() {
                self.enlazar_luego(p, textos);
            } else if self.repo.borrow().base(&p.base).is_some() {
                self.adjuntos.borrow_mut().clear();
                if self.acabar_de_enlazar(&p, textos) {
                    por_enlazar::quitar(&raiz, &p.id);
                } else {
                    let _ = por_enlazar::poner(&raiz, &p);
                }
            } else {
                let _ = por_enlazar::poner(&raiz, &p);
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_de_otro_hilo_vuelve_a_la_mesa_y_si_se_cae_se_dice() {
        let tx = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut m = Mesa::default();
        assert!(!m.recoger_lo_de_fondo(&tx));
        m.en_fondo(
            || Box::new(|m: &mut Mesa, _: &Catalogo| m.avisar("hecho".into())),
            |m, _| m.avisar("mal".into()),
        );
        let espera = |m: &mut Mesa| {
            for _ in 0..200 {
                if m.recoger_lo_de_fondo(&tx) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            panic!("no llego");
        };
        espera(&mut m);
        assert_eq!(m.aviso.as_ref().unwrap().texto, "hecho");
        m.en_fondo(|| panic!("se cayo"), |m, _| m.avisar("mal".into()));
        espera(&mut m);
        assert_eq!(m.aviso.as_ref().unwrap().texto, "mal");
        assert!(m.trabajos.is_empty());
    }

    /// Se cierra la ventana con el archivo a medio copiar: el que mira
    /// despues sabe que hay algo que retomar, y no lo hacen dos a la vez.
    #[test]
    fn sin_ventana_que_lo_acabe_queda_para_retomarlo() {
        let mut m = Mesa::default();
        let marca = EnMarcha::empezar("prueba-1").unwrap();
        assert!(EnMarcha::empezar("prueba-1").is_none());
        m.en_fondo(
            move || Box::new(move |_: &mut Mesa, _: &Catalogo| marca.acabado()),
            |_, _| {},
        );
        REPASAR.store(false, Ordering::SeqCst);
        drop(m);
        for _ in 0..200 {
            if !en_marcha().contains("prueba-1") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(REPASAR.load(Ordering::SeqCst));
        assert!(EnMarcha::empezar("prueba-1").is_some());
    }
}
