//! **Historial de la fila** (PT7, §11.2; `HistorialDeLaFila` de Android):
//! los cambios de la fila abierta por dia, del mas nuevo al mas viejo, cada
//! uno con «Recuperar este valor». Lo apunta el almacen
//! (`pindesk_almacen::historial`) y lo lee `pindesk_bases::historial`.

use pindesk_bases::fecha::Dia;
use pindesk_bases::historial::{self as h, Cambio, EntradaDeHistorial, QueLePaso};
use pindesk_bases::interfaz::cuerpo;
use pindesk_bases::modelo::*;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::conectores::{AccionEncima, Encima};
use super::hojas::Pila;
use super::textos::{con, t};
use super::{Accion, Estilo, Pz};

/// El historial abierto encima: de que fila y lo leido.
pub(super) struct HistorialAbierto {
    pub fila: IdFila,
    pub entradas: Vec<EntradaDeHistorial>,
}

fn desfase_ms() -> i64 {
    super::reloj_local_ms() - super::reloj_ms()
}

impl super::Mesa {
    /// La fila abierta (o la enfocada): la del historial.
    fn fila_del_historial(&self) -> Option<IdFila> {
        let c = self.coleccion.as_ref()?;
        c.documento
            .as_ref()
            .map(|d| d.fila.clone())
            .or_else(|| c.enfocada.clone())
    }

    pub(super) fn abrir_historial(&mut self) {
        let Some(fila) = self.fila_del_historial() else {
            return;
        };
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        let entradas = c.estado.historial_de(&fila);
        self.menu = None;
        self.encima = Some(Encima::Historial(Box::new(HistorialAbierto {
            fila,
            entradas,
        })));
        self.encima_scroll = 0.0;
    }

    /// «Recuperar este valor»: el antes como una edicion nueva (que tambien
    /// se apunta y se puede deshacer).
    pub(super) fn recuperar_del_historial(&mut self, i: usize, textos: &Catalogo) {
        let op = match (&self.encima, self.coleccion.as_ref()) {
            (Some(Encima::Historial(hz)), Some(c)) => hz
                .entradas
                .get(i)
                .and_then(|e| h::recuperar(&c.estado.id, e)),
            _ => None,
        };
        let Some(op) = op else {
            return;
        };
        if let Some(c) = self.coleccion.as_mut() {
            c.estado.aplicar(op);
        }
        self.despues(textos);
        // Lo recuperado tambien es un cambio: se relee.
        if let (Some(Encima::Historial(hz)), Some(c)) =
            (self.encima.as_mut(), self.coleccion.as_ref())
        {
            hz.entradas = c.estado.historial_de(&hz.fila);
        }
    }

    fn descripcion(&self, tx: &Catalogo, e: &EntradaDeHistorial, base: Option<&Base>) -> String {
        match &e.cambio {
            Cambio::Valor {
                prop,
                antes,
                despues,
            } => {
                let p = base.and_then(|b| b.propiedad(prop));
                let vacio = tx.t("col-fmt-vacio");
                let texto = |v: &Option<Valor>| match (p, v) {
                    (Some(p), Some(v)) => self
                        .coleccion
                        .as_ref()
                        .and_then(|c| {
                            self.con_datos(c, |d| {
                                d.formateador
                                    .valor(p, Some(v), &d.hoy, &|id| d.valores.titulo_de(id))
                            })
                        })
                        .unwrap_or_else(|| vacio.clone()),
                    _ => vacio.clone(),
                };
                con(
                    tx,
                    "col-hist-valor",
                    &[
                        t(&p.map_or_else(|| prop.as_str().to_string(), |p| p.nombre.clone())),
                        t(&texto(antes)),
                        t(&texto(despues)),
                    ],
                )
            }
            Cambio::Bloque { antes, despues, .. } => {
                let texto: String = despues
                    .as_ref()
                    .or(antes.as_ref())
                    .map(cuerpo::texto_de)
                    .unwrap_or_default()
                    .chars()
                    .take(60)
                    .collect();
                let que = tx.t(match (antes, despues) {
                    (None, _) => "col-hist-bloque-nuevo",
                    (_, None) => "col-hist-bloque-borrado",
                    _ => "col-hist-bloque-cambiado",
                });
                if texto.trim().is_empty() {
                    que
                } else {
                    format!("{que}: «{}»", texto.trim())
                }
            }
            Cambio::Fila(q) => tx.t(match q {
                QueLePaso::Creada => "col-hist-creada",
                QueLePaso::Borrada => "col-hist-borrada",
                QueLePaso::Restaurada => "col-hist-restaurada",
            }),
        }
    }

    pub(super) fn pintar_historial(&self, pila: &mut Pila, hz: &HistorialAbierto) {
        let pz: &Pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        if hz.entradas.is_empty() {
            pila.nota(&tx.t("col-hist-vacio"));
            return;
        }
        let base = c.estado.base();
        let escribe = !c.estado.solo_lectura();
        let desfase = desfase_ms();
        let hoy = super::ahora_local().fecha;
        let ayer = Dia::de_ordinal(hoy.ordinal() - 1);
        for (dia, lista) in h::por_dia(&hz.entradas, desfase) {
            let titulo = if dia == hoy {
                tx.t("col-hist-hoy")
            } else if dia == ayer {
                tx.t("col-hist-ayer")
            } else {
                self.con_datos(c, |d| d.formateador.dia(&dia, FormatoFecha::Larga, &d.hoy))
                    .unwrap_or_else(|| dia.to_string())
            };
            pila.titulo(&titulo);
            for en in lista {
                let i = hz
                    .entradas
                    .iter()
                    .position(|x| std::ptr::eq(x, en))
                    .unwrap_or(0);
                let local = en.cuando + desfase;
                let ms = local.rem_euclid(86_400_000);
                let mut pie = vec![format!("{:02}:{:02}", ms / 3_600_000, ms / 60_000 % 60)];
                pie.push(if en.aparato.trim().is_empty() {
                    tx.t("col-hist-este-aparato")
                } else {
                    en.aparato.clone()
                });
                if en.choque {
                    pie.push(tx.t("col-hist-choque"));
                }
                let pie = pie.join(" · ");
                let texto = self.descripcion(tx, en, base);
                let recuperar = escribe
                    && !matches!(en.cambio, Cambio::Fila(_))
                    && h::recuperar(&c.estado.id, en).is_some();
                let boton = tx.t("col-hist-recuperar");
                let wb = if recuperar {
                    pz.p.medir_texto(&boton, 13.0 * e).0 + 24.0 * e
                } else {
                    0.0
                };
                let ancho_texto = (pila.ancho - 32.0 * e - wb).max(0.0);
                let (_, alto) = pz.p.medir_texto_ajustado(&texto, 14.0 * e, ancho_texto);
                let alto = alto.min(14.0 * e * 1.35 * 3.0);
                let r = RectF {
                    x: pila.x,
                    y: pila.y,
                    ancho: pila.ancho,
                    alto: (alto + 30.0 * e).max(52.0 * e),
                };
                pz.p.con_recorte(
                    RectF {
                        x: r.x + 12.0 * e,
                        y: r.y + 6.0 * e,
                        ancho: ancho_texto,
                        alto,
                    },
                    |_| {
                        pz.p.texto_ajustado(
                            &texto,
                            r.x + 12.0 * e,
                            r.y + 6.0 * e,
                            14.0 * e,
                            ancho_texto,
                            pz.t.texto,
                        );
                    },
                );
                pz.p.texto_linea(
                    &pie,
                    r.x + 12.0 * e,
                    r.y + 10.0 * e + alto,
                    11.5 * e,
                    ancho_texto,
                    if en.choque {
                        super::celdas::ROJO
                    } else {
                        pz.t.apagado
                    },
                );
                if recuperar {
                    pz.boton(
                        RectF {
                            x: r.x + r.ancho - wb - 8.0 * e,
                            y: r.y + (r.alto - 32.0 * e) / 2.0,
                            ancho: wb,
                            alto: 32.0 * e,
                        },
                        None,
                        &boton,
                        Accion::Encima(Box::new(AccionEncima::Recuperar(i))),
                        Estilo::Plano,
                    );
                }
                pila.y += r.alto;
            }
        }
    }
}
