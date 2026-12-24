//! **Elegir las filas de una relacion**, con buscador y sin tope: desde su
//! celda o desde el editor de un boton que pone una relacion. La lista se
//! lee una vez al abrirla y solo se pintan las que se ven
//! (`pindesk_bases::interfaz::elegir_filas`).

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use pindesk_bases::interfaz::editor_de_boton::Ruta;
use pindesk_bases::interfaz::elegir_filas::{Candidatas, a_la_vista, al_pulsar};
use pindesk_bases::modelo::*;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::boton::AccionDeEditor;
use super::conectores::Encima;
use super::hojas::{AccionDeHoja, Pila};
use super::{Accion, Campo, Mesa};

/// A donde va lo que se elige.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum ParaQue {
    Celda(IdFila, IdProp),
    Boton(Ruta),
}

pub(super) struct ElegirFilas {
    pub titulo: String,
    para: ParaQue,
    varias: bool,
    candidatas: Candidatas,
    /// Lo encontrado con la ultima busqueda.
    vistas: RefCell<Option<(String, Rc<Vec<usize>>)>>,
}

impl ElegirFilas {
    pub fn seguir(&mut self, de: &IdFila, a: &IdFila) {
        self.candidatas.seguir(de, a);
        if let ParaQue::Celda(f, _) = &mut self.para
            && f == de
        {
            *f = a.clone();
        }
    }

    fn vistas(&self, aguja: &str) -> Rc<Vec<usize>> {
        let mut v = self.vistas.borrow_mut();
        match &*v {
            Some((a, l)) if a == aguja => l.clone(),
            _ => {
                let l = Rc::new(self.candidatas.buscar(aguja));
                *v = Some((aguja.to_string(), l.clone()));
                l
            }
        }
    }
}

const ALTO: f32 = 40.0;

impl Mesa {
    /// Abre la lista de la relacion `p`; `false` si su base ya no esta.
    pub(super) fn abrir_elegir_filas(
        &mut self,
        p: &Propiedad,
        para: ParaQue,
        textos: &Catalogo,
    ) -> bool {
        let ConfigProp::Relacion {
            destino, varias, ..
        } = &p.config
        else {
            return false;
        };
        let elegidas = self.elegidas_de(&para);
        let Some(c) = self.coleccion.as_ref() else {
            return false;
        };
        let sin = match &para {
            ParaQue::Celda(f, _) => Some(f),
            ParaQue::Boton(_) => None,
        };
        let candidatas = {
            let r = c.estado.repo().borrow();
            let Some(b) = r.base(destino) else {
                return false;
            };
            let sin_titulo = textos.t("col-fmt-sin-titulo");
            Candidatas::de(&b, &r.filas(destino), &elegidas, sin, &sin_titulo)
        };
        self.caja(&Campo::BuscarFila).vaciar();
        self.foco_campo = Some(Campo::BuscarFila);
        self.menu = None;
        self.encima = Some(Encima::Filas(Box::new(ElegirFilas {
            titulo: p.nombre.clone(),
            para,
            varias: *varias,
            candidatas,
            vistas: RefCell::default(),
        })));
        self.encima_scroll = 0.0;
        true
    }

    /// Las que estan puestas ahora.
    fn elegidas_de(&self, para: &ParaQue) -> BTreeSet<IdFila> {
        let Some(c) = self.coleccion.as_ref() else {
            return BTreeSet::new();
        };
        match para {
            ParaQue::Celda(f, p) => match c.estado.filas().fila(f).and_then(|x| x.valores.get(p)) {
                Some(Valor::Relacion(l)) => l.clone(),
                _ => BTreeSet::new(),
            },
            ParaQue::Boton(r) => super::boton::filas_de_la_ruta(c, r),
        }
    }

    /// Una pulsada: se suma o se quita (o, si solo cabe una, se pone y se
    /// cierra).
    pub(super) fn elegir_fila(&mut self, f: &IdFila, textos: &Catalogo) {
        let Some(Encima::Filas(x)) = &self.encima else {
            return;
        };
        let (para, varias) = (x.para.clone(), x.varias);
        match &para {
            ParaQue::Celda(fila, prop) => {
                let l = al_pulsar(&self.elegidas_de(&para), f, varias);
                if let Some(c) = self.coleccion.as_mut() {
                    let v = (!l.is_empty()).then_some(Valor::Relacion(l));
                    c.estado.poner_valor(fila, prop, v);
                }
                self.despues(textos);
            }
            ParaQue::Boton(r) => self.hacer_hoja(
                AccionDeHoja::Boton(AccionDeEditor::Fila(r.clone(), f.clone())),
                textos,
            ),
        }
        if !varias {
            self.encima = None;
            self.foco_campo = None;
        }
    }

    pub(super) fn pintar_elegir_filas(&self, pila: &mut Pila, x: &ElegirFilas, cuerpo: RectF) {
        let pz = pila.pz;
        let e = pz.e;
        let r = pila.r(36.0);
        self.campo(
            pz,
            RectF {
                x: r.x + 12.0 * e,
                ancho: r.ancho - 24.0 * e,
                ..r
            },
            Campo::BuscarFila,
            &pz.tx.t("mesa-buscar-fila"),
        );
        pila.y += r.alto + 8.0 * e;
        let vistas = x.vistas(&self.texto_de(&Campo::BuscarFila));
        if vistas.is_empty() {
            pila.nota(&pz.tx.t("mesa-b-sin-filas-que-vincular"));
            return;
        }
        let elegidas = self.elegidas_de(&x.para);
        let alto = ALTO * e;
        let arriba = pila.y;
        for i in a_la_vista(vistas.len(), alto, cuerpo.y - arriba, cuerpo.alto) {
            let Some(c) = x.candidatas.una(vistas[i]) else {
                continue;
            };
            pila.y = arriba + i as f32 * alto;
            pila.fila(
                &c.titulo,
                None,
                elegidas.contains(&c.id),
                Accion::ElegirFila(c.id.clone()),
            );
        }
        pila.y = arriba + vistas.len() as f32 * alto;
    }
}
