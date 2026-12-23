//! **«Vincular con otra fila»** (Mesa v3, decision 9): las filas de todas las
//! bases de la persona, con buscador. Elegir una la anade a la relacion que
//! ya apunte a su base o crea la propiedad «Vinculado con» hacia ella
//! (`pindesk_bases::interfaz::ficha::vincular`).

use pindesk_bases::conversion::sin_acentos;
use pindesk_bases::interfaz::{enlaces, ficha};
use pindesk_bases::modelo::*;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::conectores::Encima;
use super::hojas::Pila;
use super::portada::icono_de_base;
use super::textos::{con, t};
use super::{Accion, Campo, Mesa};

/// Una base con los titulos de sus filas.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct BaseConFilas {
    pub id: IdBase,
    pub nombre: String,
    pub icono: Option<String>,
    pub filas: Vec<(IdFila, String)>,
}

/// Cuantas filas de cada base se ensenan.
const POR_BASE: usize = 40;

/// Lo que se ve con esa busqueda: por el titulo de la fila o el nombre de la
/// base, sin acentos ni mayusculas; las bases sin nada no salen.
fn a_la_vista<'a>(
    l: &'a [BaseConFilas],
    aguja: &str,
) -> Vec<(&'a BaseConFilas, Vec<&'a (IdFila, String)>)> {
    let llano = |s: &str| sin_acentos(s).to_lowercase();
    let aguja = llano(aguja.trim());
    l.iter()
        .filter_map(|b| {
            let toda = aguja.is_empty() || llano(&b.nombre).contains(&aguja);
            let filas: Vec<_> = b
                .filas
                .iter()
                .filter(|(_, titulo)| toda || llano(titulo).contains(&aguja))
                .take(POR_BASE)
                .collect();
            (!filas.is_empty()).then_some((b, filas))
        })
        .collect()
}

impl Mesa {
    pub(super) fn abrir_vincular(&mut self) {
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        let Some(d) = c.documento.as_ref().filter(|_| c.plantilla.is_none()) else {
            return;
        };
        let propia = d.fila.clone();
        let sin_titulo = super::texto_en(self.idioma, "mesa-fila-sin-titulo");
        let l = {
            let r = self.repo.borrow();
            self.bases_propias()
                .into_iter()
                .filter_map(|b| {
                    let base = r.base(&b.id)?;
                    let filas = r
                        .filas(&b.id)
                        .filas()
                        .filter(|f| f.id != propia)
                        .map(|f| {
                            let titulo = enlaces::titulo_de_fila(&base, f);
                            let titulo = if titulo.trim().is_empty() {
                                sin_titulo.clone()
                            } else {
                                titulo
                            };
                            (f.id.clone(), titulo)
                        })
                        .collect();
                    Some(BaseConFilas {
                        nombre: if b.nombre.trim().is_empty() {
                            super::texto_en(self.idioma, "col-sin-nombre")
                        } else {
                            b.nombre
                        },
                        id: b.id,
                        icono: b.icono,
                        filas,
                    })
                })
                .collect()
        };
        self.caja(&Campo::BuscarFila).vaciar();
        self.foco_campo = Some(Campo::BuscarFila);
        self.menu = None;
        self.encima = Some(Encima::Vincular(l));
        self.encima_scroll = 0.0;
    }

    pub(super) fn vincular_con(&mut self, destino: &IdBase, otra: &IdFila, textos: &Catalogo) {
        let nombre_destino = match &self.encima {
            Some(Encima::Vincular(l)) => l
                .iter()
                .find(|b| &b.id == destino)
                .map(|b| b.nombre.clone())
                .unwrap_or_default(),
            _ => return,
        };
        self.encima = None;
        self.foco_campo = None;
        let id = self.propiedad_nueva(textos).id;
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        let op = {
            let (Some(b), Some(d)) = (c.estado.base(), c.documento.as_ref()) else {
                return;
            };
            let Some(f) = c.estado.filas().fila(&d.fila) else {
                return;
            };
            let nombre = if ficha::tiene_relacion(b) {
                con(textos, "mesa-b-vinculado-con-base", &[t(&nombre_destino)])
            } else {
                textos.t("mesa-b-vinculado-con")
            };
            ficha::vincular(b, f, destino, otra, c.estado.vista(), (id, &nombre))
        };
        if let Some(op) = op {
            c.estado.aplicar(op);
            self.despues(textos);
        }
    }

    pub(super) fn pintar_vincular(&self, pila: &mut Pila, l: &[BaseConFilas]) {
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
        let ver = a_la_vista(l, &self.texto_de(&Campo::BuscarFila));
        if ver.is_empty() {
            pila.nota(&pz.tx.t("mesa-b-sin-filas-que-vincular"));
        }
        for (b, filas) in ver {
            let r = pila.r(34.0);
            icono_de_base(
                pz,
                RectF {
                    x: r.x + 12.0 * e,
                    y: r.y + 5.0 * e,
                    ancho: 24.0 * e,
                    alto: 24.0 * e,
                },
                b.icono.as_deref(),
            );
            pz.texto_centrado(
                &b.nombre,
                r.x + 44.0 * e,
                r,
                13.0 * e,
                r.ancho - 56.0 * e,
                pz.t.apagado,
            );
            pila.y += r.alto;
            for (id, titulo) in filas {
                pila.fila(
                    titulo,
                    None,
                    false,
                    Accion::Vincular(Some((b.id.clone(), id.clone()))),
                );
            }
            pila.y += 6.0 * e;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_busca_por_la_fila_o_por_su_base_sin_acentos() {
        let l = [
            BaseConFilas {
                id: IdBase::new("b1"),
                nombre: "Obras".into(),
                icono: None,
                filas: vec![
                    (IdFila::new("f1"), "Jardín Norte".into()),
                    (IdFila::new("f2"), "Plaza".into()),
                ],
            },
            BaseConFilas {
                id: IdBase::new("b2"),
                nombre: "Vacía".into(),
                icono: None,
                filas: Vec::new(),
            },
        ];
        let cuantas = |aguja: &str| -> Vec<usize> {
            a_la_vista(&l, aguja).iter().map(|(_, f)| f.len()).collect()
        };
        assert_eq!(cuantas(""), [2]);
        assert_eq!(cuantas("jardin"), [1]);
        assert_eq!(cuantas("OBRAS"), [2]);
        assert!(cuantas("zz").is_empty());
    }
}
