//! **Lo que la Mesa sigue mientras trabaja**: la fila que cambia de id —una
//! tarea que pasa de su posicion a su marcador— sigue siendo la abierta y la
//! elegida, y las consultas largas que van en otro hilo se recogen aqui.

use pindesk_bases::interfaz::{fuera::Fuera, fuera::Llego};
use pindesk_bases::modelo::*;
use pindesk_store::Catalogo;

use super::Mesa;
use super::conectores::Encima;

/// El recuento en directo del constructor de filtros, en otro hilo.
#[derive(Default)]
pub(super) struct Recuento {
    de: Option<Filtro>,
    cuantas: Option<usize>,
    pendiente: Option<Fuera<usize>>,
}

impl Mesa {
    /// Las filas de la base abierta que han cambiado de id: la abierta, la
    /// enfocada, la celda que se edita y la de la hoja de encima pasan al
    /// nuevo (la seleccion y lo que se deshace ya los lleva el estado).
    pub(super) fn seguir_las_filas(&mut self) {
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        let nuevas = c.estado.tomar_renombradas();
        if nuevas.is_empty() {
            return;
        }
        let base = c.estado.id.clone();
        for (de, a) in &nuevas {
            let seguir = |f: &mut IdFila| {
                if f == de {
                    *f = a.clone();
                }
            };
            c.enfocada.iter_mut().for_each(seguir);
            c.ultimo_clic.iter_mut().for_each(|x| seguir(&mut x.0));
            c.celda.iter_mut().for_each(|x| seguir(&mut x.0));
            c.editando.iter_mut().for_each(|x| seguir(&mut x.0));
            c.por_nombrar.iter_mut().for_each(seguir);
            c.documento.iter_mut().for_each(|d| seguir(&mut d.fila));
            c.vuelta
                .iter_mut()
                .filter(|v| v.0 == base)
                .for_each(|v| seguir(&mut v.1));
            match self.encima.as_mut() {
                Some(Encima::Historial(h)) => seguir(&mut h.fila),
                Some(Encima::Archivo(h)) => seguir(&mut h.fila),
                Some(Encima::Filas(x)) => x.seguir(de, a),
                _ => {}
            }
        }
    }

    /// Si hay alguna consulta en marcha.
    pub(super) fn calculando(&self) -> bool {
        self.coleccion
            .as_ref()
            .is_some_and(|c| c.estado.calculando())
            || self.enlazadas.borrow().calculando()
            || self.recuento.borrow().pendiente.is_some()
    }

    /// Lo que ya llego de las consultas en marcha. Devuelve si hay que
    /// repintar.
    pub(super) fn recoger_consultas(&mut self, textos: &Catalogo) -> bool {
        let mut algo = self.enlazadas.borrow_mut().recoger();
        algo |= {
            let r = &mut *self.recuento.borrow_mut();
            match r.pendiente.as_ref().map(Fuera::mirar) {
                Some(Llego::Listo(k)) => {
                    r.cuantas = Some(k);
                    r.pendiente = None;
                    true
                }
                Some(Llego::Nada) => {
                    // Se cayo: aqui mismo.
                    r.pendiente = None;
                    r.cuantas = self
                        .coleccion
                        .as_ref()
                        .map(|c| c.estado.contar(r.de.as_ref(), None));
                    true
                }
                Some(Llego::Aun) | None => false,
            }
        };
        if let Some(c) = self.coleccion.as_mut()
            && c.estado.recoger()
        {
            algo = true;
            if let Some(f) = c.por_nombrar.take() {
                self.nombrar_en_la_tabla(Some(f), textos);
            }
        }
        algo
    }

    /// Cuantas filas cumplen `filtro` en la vista abierta; nada mientras se
    /// cuentan en otro hilo.
    pub(super) fn contar(&self, filtro: &Filtro) -> Option<usize> {
        let est = &self.coleccion.as_ref()?.estado;
        let r = &mut *self.recuento.borrow_mut();
        if r.de.as_ref() != Some(filtro) {
            // Lo que se contaba para otro filtro se corta y no llega.
            r.pendiente = est.contar_fuera(Some(filtro));
            r.cuantas = match &r.pendiente {
                Some(_) => None,
                None => Some(est.contar(Some(filtro), None)),
            };
            r.de = Some(filtro.clone());
        }
        r.cuantas
    }

    /// La base o el constructor cambiaron: hay que volver a contar.
    pub(super) fn olvidar_recuento(&self) {
        *self.recuento.borrow_mut() = Recuento::default();
    }
}
