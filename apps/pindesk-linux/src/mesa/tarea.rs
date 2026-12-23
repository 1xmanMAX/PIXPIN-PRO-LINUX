//! **Los detalles de una tarea del cronograma** (`HojaDeFechas` de
//! Android, §9.6): el inicio y el fin, cada uno con un dia antes y un dia
//! despues, y «Hito (sin fin)». «Aplicar» lo escribe como un solo paso de
//! deshacer (`valores_con_fechas` → `poner_valores`).

use pindesk_bases::fecha::Dia;
use pindesk_bases::interfaz::cronograma as cr;
use pindesk_bases::modelo::*;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::conectores::{AccionEncima, Encima};
use super::hojas::Pila;
use super::{Accion, Estilo, Pz, mi};

/// Lo que se esta cambiando.
pub(super) struct FechasDeTarea {
    pub fila: IdFila,
    pub titulo: String,
    pub inicio: Dia,
    pub fin: Option<Dia>,
}

impl super::Mesa {
    pub(super) fn abrir_tarea(&mut self, fila: IdFila, textos: &Catalogo) {
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        let (Some(v), Some(f)) = (c.estado.vista(), c.estado.filas().fila(&fila)) else {
            return;
        };
        let hoy = super::ahora_local().fecha;
        let fechas = cr::fechas_de(f, &v.opciones);
        let inicio = fechas.as_ref().map_or(hoy, |(a, _)| a.fecha);
        let fin = fechas
            .and_then(|(_, b)| b)
            .map(|b| b.fecha)
            .filter(|b| *b != inicio);
        let titulo = self
            .con_datos(c, |d| d.valores.titulo(f))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| textos.t("col-fmt-sin-titulo"));
        self.menu = None;
        self.encima = Some(Encima::Tarea(Box::new(FechasDeTarea {
            fila,
            titulo,
            inicio,
            fin,
        })));
        self.encima_scroll = 0.0;
    }

    pub(super) fn hacer_tarea(&mut self, a: AccionEncima, textos: &Catalogo) {
        let Some(Encima::Tarea(ft)) = self.encima.as_mut() else {
            return;
        };
        match a {
            AccionEncima::MoverFecha(true, d) => {
                ft.inicio = ft.inicio.mas_dias(d);
                if let Some(f) = ft.fin
                    && f < ft.inicio
                {
                    ft.fin = Some(ft.inicio);
                }
            }
            AccionEncima::MoverFecha(false, d) => {
                if let Some(f) = ft.fin {
                    let n = f.mas_dias(d);
                    ft.fin = Some(if n < ft.inicio { ft.inicio } else { n });
                }
            }
            AccionEncima::Hito => {
                ft.fin = match ft.fin {
                    Some(_) => None,
                    None => Some(ft.inicio.mas_dias(7)),
                };
            }
            AccionEncima::AplicarFechas => {
                let (fila, inicio, fin) = (ft.fila.clone(), ft.inicio, ft.fin);
                self.encima = None;
                let Some(c) = self.coleccion.as_mut() else {
                    return;
                };
                let cambios = match (c.estado.vista(), c.estado.filas().fila(&fila)) {
                    (Some(v), Some(f)) => cr::valores_con_fechas(f, &v.opciones, inicio, fin),
                    _ => return,
                };
                let cambios: Vec<_> = cambios
                    .into_iter()
                    .map(|(p, v)| (fila.clone(), p, v))
                    .collect();
                c.estado.poner_valores(&cambios);
                self.despues(textos);
            }
            _ => {}
        }
    }

    pub(super) fn pintar_tarea(&self, pila: &mut Pila, ft: &FechasDeTarea) {
        let pz: &Pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        pz.p.texto_linea(
            &ft.titulo,
            pila.x + 12.0 * e,
            pila.y + 4.0 * e,
            15.0 * e,
            pila.ancho - 24.0 * e,
            pz.t.apagado,
        );
        pila.y += 32.0 * e;
        let fecha = |d: &Dia| {
            self.coleccion
                .as_ref()
                .and_then(|c| {
                    self.con_datos(c, |x| x.formateador.dia(d, FormatoFecha::Larga, &x.hoy))
                })
                .unwrap_or_else(|| d.to_string())
        };
        let mut campo = |nombre: String, dia: &Dia, es_inicio: bool| {
            pila.titulo(&nombre);
            let r = pila.r(40.0);
            let b = 40.0 * e;
            for (x, icono, delta) in [
                (r.x + 12.0 * e, &mi::CHEVRON_LEFT, -1),
                (r.x + r.ancho - 12.0 * e - b, &mi::CHEVRON_RIGHT, 1),
            ] {
                pz.boton_icono(
                    RectF {
                        x,
                        y: r.y,
                        ancho: b,
                        alto: b,
                    },
                    icono,
                    Accion::Encima(Box::new(AccionEncima::MoverFecha(es_inicio, delta))),
                    true,
                );
            }
            let caja = RectF {
                x: r.x + 12.0 * e + b + 8.0 * e,
                y: r.y,
                ancho: (r.ancho - 2.0 * b - 40.0 * e).max(0.0),
                alto: b,
            };
            pz.p.rellenar_redondeado(caja, 10.0 * e, pz.t.buscador);
            pz.texto_centrado(&fecha(dia), caja.x, caja, 14.0 * e, caja.ancho, pz.t.texto);
            pila.y += b + 8.0 * e;
        };
        campo(tx.t("col-crono-inicio"), &ft.inicio, true);
        if let Some(f) = &ft.fin {
            campo(tx.t("col-crono-fin"), f, false);
        }
        pila.y += 6.0 * e;
        let r = pila.r(44.0);
        pz.fila(
            r,
            &tx.t("col-crono-sin-fin"),
            None,
            ft.fin.is_none(),
            Accion::Encima(Box::new(AccionEncima::Hito)),
        );
        pila.y += r.alto;
    }

    /// El pie: «Cancelar» y «Aplicar».
    pub(super) fn pie_de_tarea(&self, tx: &Catalogo) -> Vec<(String, Accion, Estilo)> {
        vec![
            (
                tx.t("col-aplicar"),
                Accion::Encima(Box::new(AccionEncima::AplicarFechas)),
                Estilo::Primario,
            ),
            (
                tx.t("col-win-cancelar"),
                Accion::Encima(Box::new(AccionEncima::Cerrar)),
                Estilo::Normal,
            ),
        ]
    }
}
