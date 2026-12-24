//! **Una cuenta larga fuera del hilo de la ventana**: ordenar por un rollup
//! una base de miles de filas tarda lo bastante para que la ventana se quede
//! quieta. Se lanza en su hilo y se recoge cuando acaba.
//!
//! **Un resultado viejo no llega nunca a un estado nuevo**: quien lanza la
//! siguiente cuenta suelta la anterior, y con ella el canal por el que iba a
//! llegar; de paso, la que estaba en marcha se corta.

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, TryRecvError};
use std::time::Duration;

use crate::consultas::Cancelacion;

/// Una cuenta en marcha.
pub struct Fuera<T> {
    recibir: Receiver<Option<T>>,
    corte: Cancelacion,
}

/// Como va.
#[derive(Debug, PartialEq)]
pub enum Llego<T> {
    Aun,
    Listo(T),
    /// Su hilo se cayo o se corto: no va a llegar nada.
    Nada,
}

impl<T: Send + 'static> Fuera<T> {
    /// Hace `cuenta` en otro hilo; nada si no se pudo lanzar.
    pub fn lanzar(
        cuenta: impl FnOnce(&Cancelacion) -> Option<T> + Send + 'static,
    ) -> Option<Fuera<T>> {
        let (enviar, recibir) = mpsc::channel();
        let corte = Cancelacion::default();
        let suyo = corte.clone();
        std::thread::Builder::new()
            .name("mesa-consulta".into())
            .spawn(move || {
                let _ = enviar.send(cuenta(&suyo));
            })
            .ok()?;
        Some(Fuera { recibir, corte })
    }

    pub fn mirar(&self) -> Llego<T> {
        match self.recibir.try_recv() {
            Ok(Some(x)) => Llego::Listo(x),
            Err(TryRecvError::Empty) => Llego::Aun,
            Ok(None) | Err(TryRecvError::Disconnected) => Llego::Nada,
        }
    }

    /// Lo espera como mucho `cuanto`.
    pub fn esperar(&self, cuanto: Duration) -> Llego<T> {
        match self.recibir.recv_timeout(cuanto) {
            Ok(Some(x)) => Llego::Listo(x),
            Err(RecvTimeoutError::Timeout) => Llego::Aun,
            Ok(None) | Err(RecvTimeoutError::Disconnected) => Llego::Nada,
        }
    }

    /// Lo espera hasta el final.
    pub fn hasta_el_final(&self) -> Option<T> {
        self.recibir.recv().ok().flatten()
    }
}

impl<T> Drop for Fuera<T> {
    fn drop(&mut self) {
        self.corte.cancelar();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn llega_una_vez_y_si_se_cae_se_sabe() {
        let f = Fuera::lanzar(|_| Some(7)).unwrap();
        assert_eq!(f.esperar(Duration::from_secs(5)), Llego::Listo(7));
        assert_eq!(f.esperar(Duration::from_secs(5)), Llego::Nada);
        let f: Fuera<i32> = Fuera::lanzar(|_| panic!("se cae")).unwrap();
        assert_eq!(f.hasta_el_final(), None);
    }

    #[test]
    fn soltarla_corta_la_cuenta() {
        let (avisar, avisado) = mpsc::channel();
        let f: Fuera<()> = Fuera::lanzar(move |corte| {
            while !corte.cancelada() {
                std::thread::sleep(Duration::from_millis(1));
            }
            avisar.send(()).unwrap();
            None
        })
        .unwrap();
        assert_eq!(f.mirar(), Llego::Aun);
        drop(f);
        avisado.recv_timeout(Duration::from_secs(5)).unwrap();
    }
}
