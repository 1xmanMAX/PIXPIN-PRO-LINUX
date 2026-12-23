//! **La hoja de un archivo enlazado** (Mesa v3, decision 10): el archivo en
//! grande con su procedencia («Clientes › Pepito»), «Archivo 1 de 4» para
//! pasar a los demas de la fila, y lo que se puede hacer con el: abrirlo en
//! su visor de PinDesk, «Abrir con…», «Ver en el chat» y «Quitar de Pepito»
//! (que nunca lo borra).
//!
//! En Android la procedencia es una barra encima de cada visor; en el
//! escritorio los visores son ventanas propias que no se tocan, y la
//! procedencia se ve aqui, en la Mesa, sin perder de vista la fila.

use pindesk_bases::modelo::*;
use pindesk_bases::sistema::TipoDelInbox;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::conectores::{Encima, PedidoAVentana};
use super::hojas::Pila;
use super::pintores::PedidoDeVista;
use super::textos::{con, n, t};
use super::{Accion, Estilo, Mesa, archivos, mi};

/// Cual se esta viendo: el `i` de la propiedad `prop` de `fila`.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) struct HojaDeArchivo {
    pub fila: IdFila,
    pub prop: IdProp,
    pub i: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum AccionDeArchivo {
    /// El anterior (-1) o el siguiente (1).
    Pasar(isize),
    Abrir,
    AbrirCon,
    VerEnElChat,
    Quitar,
}

fn hacer(a: AccionDeArchivo) -> Accion {
    Accion::Archivo(a)
}

/// El indice al pasar `pasos`, sin salirse.
fn pasar(i: usize, pasos: isize, total: usize) -> usize {
    i.saturating_add_signed(pasos).min(total.saturating_sub(1))
}

/// La caja de una imagen de `w`×`h` que cabe entera en `r`, sin ampliarla.
fn que_quepa(r: RectF, w: f32, h: f32) -> RectF {
    let k = (r.ancho / w).min(r.alto / h);
    RectF {
        x: r.x + (r.ancho - w * k) / 2.0,
        y: r.y + (r.alto - h * k) / 2.0,
        ancho: w * k,
        alto: h * k,
    }
}

impl Mesa {
    /// Los archivos de esa propiedad de esa fila de la base abierta.
    pub(super) fn archivos_de_la_celda(&self, f: &IdFila, p: &IdProp) -> Vec<RefArchivo> {
        self.coleccion
            .as_ref()
            .and_then(|c| match c.estado.filas().fila(f)?.valores.get(p)? {
                Valor::Archivos(l) => Some(l.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    pub(super) fn abrir_hoja_de_archivo(&mut self, f: &IdFila, p: &IdProp, r: &RefArchivo) {
        let l = self.archivos_de_la_celda(f, p);
        let Some(i) = l.iter().position(|x| x.mismo_archivo(r)) else {
            // En una formula o un resumen: sin mas que su visor.
            self.abrir_referencia(r);
            return;
        };
        self.menu = None;
        self.foco_campo = None;
        self.encima = Some(Encima::Archivo(HojaDeArchivo {
            fila: f.clone(),
            prop: p.clone(),
            i,
        }));
        self.encima_scroll = 0.0;
    }

    fn el_de_la_hoja(&self) -> Option<(HojaDeArchivo, RefArchivo, usize)> {
        let Some(Encima::Archivo(h)) = &self.encima else {
            return None;
        };
        let l = self.archivos_de_la_celda(&h.fila, &h.prop);
        let r = l.get(h.i).or(l.last())?.clone();
        Some((h.clone(), r, l.len()))
    }

    pub(super) fn hacer_archivo(&mut self, a: AccionDeArchivo, textos: &Catalogo) {
        let Some((h, r, total)) = self.el_de_la_hoja() else {
            self.encima = None;
            return;
        };
        match a {
            AccionDeArchivo::Pasar(pasos) => {
                if let Some(Encima::Archivo(x)) = self.encima.as_mut() {
                    x.i = pasar(h.i, pasos, total);
                    self.encima_scroll = 0.0;
                }
            }
            AccionDeArchivo::Abrir => self.abrir_referencia(&r),
            AccionDeArchivo::AbrirCon => match self.fichero_de(&r) {
                Some(ruta) => self.pedido = Some(PedidoAVentana::AbrirCon(ruta)),
                None => self.avisar(textos.t("mesa-b-archivo-no-esta")),
            },
            AccionDeArchivo::VerEnElChat => {
                if let Some((chat, m)) = r.uid().and_then(|u| self.mensaje_de(u)) {
                    self.encima = None;
                    self.pedido = Some(PedidoAVentana::VerEnElChat {
                        chat,
                        uid: m.uid.clone().unwrap_or(m.id),
                    });
                }
            }
            AccionDeArchivo::Quitar => {
                self.quitar_archivo(&h.fila, Some(&h.prop), &r, textos);
                if total <= 1 {
                    self.encima = None;
                } else if let Some(Encima::Archivo(x)) = self.encima.as_mut() {
                    x.i = pasar(h.i, 0, total - 1);
                }
            }
        }
    }

    /// Si la referencia esta en un chat que se puede ensenar.
    pub(super) fn se_ve_en_el_chat(&self, r: &RefArchivo) -> bool {
        r.uid()
            .and_then(|u| self.inbox.indice.con_uid(u))
            .is_some_and(|e| !self.inbox.indice.origen(e).es_base)
    }

    pub(super) fn pintar_hoja_de_archivo(&self, pila: &mut Pila, h: &HojaDeArchivo, alto: f32) {
        let pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        let l = self.archivos_de_la_celda(&h.fila, &h.prop);
        let Some(r) = l.get(h.i).or(l.last()) else {
            pila.nota(&tx.t("mesa-b-sin-archivos"));
            return;
        };
        let v = self.ver_archivo(r);
        // «Clientes › Pepito» y «1 de 4» con sus flechas.
        let nombre_base = c
            .estado
            .base()
            .map(|b| b.nombre.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| tx.t("col-sin-nombre"));
        let fila = self.titulo_de_la_fila(&h.fila, tx);
        let linea = pila.r(34.0);
        let mut derecha = linea.x + linea.ancho - 6.0 * e;
        if l.len() > 1 {
            let lado = linea.alto;
            for (icono, pasos, puede) in [
                (&mi::CHEVRON_RIGHT, 1, h.i + 1 < l.len()),
                (&mi::CHEVRON_LEFT, -1, h.i > 0),
            ] {
                derecha -= lado;
                pz.boton_icono(
                    RectF {
                        x: derecha,
                        ancho: lado,
                        ..linea
                    },
                    icono,
                    if puede {
                        hacer(AccionDeArchivo::Pasar(pasos))
                    } else {
                        Accion::Nada
                    },
                    puede,
                );
            }
            let cuenta = con(tx, "col-tabla-calculo-de", &[n(h.i + 1), n(l.len())]);
            let w = pz.p.medir_texto(&cuenta, 12.0 * e).0;
            derecha -= w + 6.0 * e;
            pz.texto_centrado(&cuenta, derecha, linea, 12.0 * e, w + 1.0, pz.t.apagado);
        }
        pz.texto_centrado(
            &format!("{nombre_base} › {fila}"),
            linea.x + 12.0 * e,
            linea,
            13.0 * e,
            (derecha - linea.x - 20.0 * e).max(0.0),
            pz.t.apagado,
        );
        pila.y += linea.alto + 6.0 * e;
        // El archivo, en grande: un clic lo abre en su visor.
        let hueco = RectF {
            x: pila.x + 12.0 * e,
            y: pila.y,
            ancho: pila.ancho - 24.0 * e,
            alto: (alto - 200.0 * e).max(160.0 * e),
        };
        pz.p.rellenar_redondeado(hueco, 12.0 * e, pz.t.buscador);
        let foto = v
            .imagen
            .as_deref()
            .and_then(|x| pz.foto(x))
            .filter(|(_, w, h)| *w > 0 && *h > 0);
        match foto {
            Some((b, w, h)) => {
                pz.p.bitmap(b, que_quepa(hueco, w as f32, h as f32), None, false)
            }
            None => {
                let lado = (hueco.alto * 0.5).min(120.0 * e);
                archivos::miniatura(
                    pz,
                    RectF {
                        x: hueco.x + (hueco.ancho - lado) / 2.0,
                        y: hueco.y + (hueco.alto - lado) / 2.0,
                        ancho: lado,
                        alto: lado,
                    },
                    &v,
                );
            }
        }
        if pz.sobre(hueco) {
            pz.p.trazar_redondeado(hueco, 12.0 * e, 1.5 * e, pz.t.enviar);
        }
        pz.zona(hueco, hacer(AccionDeArchivo::Abrir));
        pila.y += hueco.alto + 10.0 * e;
        let ancho = pila.ancho - 24.0 * e;
        pz.p.texto_linea(
            &v.nombre,
            pila.x + 12.0 * e,
            pila.y,
            15.0 * e,
            ancho,
            pz.t.texto,
        );
        pila.y += 23.0 * e;
        // Tipo · tamano · chat.
        let mut detalle = vec![tx.t(archivos::clave_de_tipo(v.tipo))];
        let bytes = self.bytes_de(r);
        if bytes > 0 {
            detalle.push(pindesk_sincro::vuelta::tamano_legible(bytes));
        }
        if let Some((_, nombre)) = v.chat.as_ref().filter(|(_, x)| !x.trim().is_empty()) {
            detalle.push(con(tx, "mesa-b-chat-x", &[t(nombre)]));
        }
        pz.p.texto_linea(
            &detalle.join(" · "),
            pila.x + 12.0 * e,
            pila.y,
            12.0 * e,
            ancho,
            pz.t.apagado,
        );
        pila.y += 18.0 * e;
        if v.origen_borrado {
            pila.nota(&tx.t("mesa-b-origen-borrado"));
        } else if !v.esta {
            pila.nota(&tx.t("mesa-b-archivo-no-esta"));
        }
        pila.y += 8.0 * e;
        self.botones_del_archivo(pila, h, r, &v);
    }

    fn botones_del_archivo(
        &self,
        pila: &mut Pila,
        h: &HojaDeArchivo,
        r: &RefArchivo,
        v: &archivos::ArchivoVisto,
    ) {
        let pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        let escribe = self
            .coleccion
            .as_ref()
            .is_some_and(|c| !c.estado.solo_lectura() && !c.estado.id.es_del_sistema());
        let mut l = vec![(
            tx.t(if v.tipo == TipoDelInbox::Audio {
                "mesa-b-escuchar"
            } else {
                "mesa-b-ver-archivo"
            }),
            hacer(AccionDeArchivo::Abrir),
            Estilo::Primario,
        )];
        if r.uid().is_some() && v.esta && v.tipo != TipoDelInbox::Enlace {
            l.push((
                tx.t("chat-abrir-con"),
                hacer(AccionDeArchivo::AbrirCon),
                Estilo::Normal,
            ));
        }
        if self.se_ve_en_el_chat(r) {
            l.push((
                tx.t("mesa-b-ver-en-chat"),
                hacer(AccionDeArchivo::VerEnElChat),
                Estilo::Normal,
            ));
        }
        if escribe {
            l.push((
                con(
                    tx,
                    "mesa-b-quitar-de",
                    &[t(&self.titulo_de_la_fila(&h.fila, tx))],
                ),
                hacer(AccionDeArchivo::Quitar),
                Estilo::Normal,
            ));
        }
        let mut x = pila.x + 12.0 * e;
        let fin = pila.x + pila.ancho - 12.0 * e;
        for (texto, a, estilo) in l {
            let w = (pz.p.medir_texto(&texto, 13.0 * e).0 + 28.0 * e).min(pila.ancho - 24.0 * e);
            if x + w > fin {
                x = pila.x + 12.0 * e;
                pila.y += 42.0 * e;
            }
            pz.boton(
                RectF {
                    x,
                    y: pila.y,
                    ancho: w,
                    alto: 34.0 * e,
                },
                None,
                &texto,
                a,
                estilo,
            );
            x += w + 8.0 * e;
        }
        pila.y += 44.0 * e;
    }

    /// El pedido de la ficha: se abre su hoja.
    pub(super) fn abrir_ficha(&mut self, p: PedidoDeVista) {
        if let PedidoDeVista::AbrirArchivo(f, p, r) = p {
            self.abrir_hoja_de_archivo(&f, &p, &r);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn pasar_de_archivo_no_se_sale() {
        assert_eq!(pasar(0, -1, 4), 0);
        assert_eq!(pasar(0, 1, 4), 1);
        assert_eq!(pasar(3, 1, 4), 3);
        assert_eq!(pasar(3, 0, 3), 2, "tras quitar el ultimo");
        assert_eq!(pasar(0, 0, 0), 0);
    }

    #[test]
    fn la_imagen_cabe_entera_y_centrada() {
        let r = RectF {
            x: 10.0,
            y: 0.0,
            ancho: 200.0,
            alto: 100.0,
        };
        let c = que_quepa(r, 100.0, 100.0);
        assert_eq!((c.x, c.y, c.ancho, c.alto), (60.0, 0.0, 100.0, 100.0));
    }
}
