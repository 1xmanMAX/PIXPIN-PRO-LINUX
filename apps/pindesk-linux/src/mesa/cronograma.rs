//! **La vista Cronograma** (PT6d, §9.6): `PintorDeCronograma.kt` de
//! Android a la manera del escritorio. La logica es la de
//! `pindesk_bases::interfaz::cronograma` (con pruebas).
//!
//! - Columna fija con las tareas (y los carriles si la vista agrupa) y, a la
//!   derecha, las barras sobre la escala (Dia · Semana · Mes · Trimestre).
//!   Mayus+rueda o la rueda horizontal: de lado; **Ctrl+rueda: zoom**.
//! - **Arrastrar una barra** la mueve; sus bordes alargan o acortan. Si eso
//!   deja incumplida una tarea que depende de ella, segun el ajuste «Al
//!   mover» se pregunta (un menu: mover tambien las dependientes o dejarlas),
//!   se empujan siempre o nunca. Todo es un solo paso de deshacer.
//! - Las dependencias son flechas; las incumplidas, en rojo (con su recuento
//!   arriba). Boton derecho en una barra: abrir, un dia antes o despues,
//!   alargar o acortar.

use std::cell::{Cell, RefCell};

use pindesk_bases::fecha::Dia;
use pindesk_bases::interfaz::cronograma::{
    self as cr, Asidero, EscalaCrono, ModeloCronograma, Renglon,
};
use pindesk_bases::modelo::*;
use pindesk_render::RectF;

use super::pintores::{Agarre, Arrastre, DatosDeVista, ParteDeBarra, PedidoDeVista, PintorDeVista};
use super::textos::{con, n, t};
use super::{Accion, Estilo, OpcionDeMenu, Pz, con_alfa};

const ALTO_BARRA_SUPERIOR: f32 = 44.0;
const ALTO_ESCALA: f32 = 28.0;
const ALTO_RENGLON: f32 = 34.0;
const ANCHO_COLUMNA: f32 = 220.0;
const ROJO: pindesk_render::Color = pindesk_render::Color {
    r: 0.85,
    g: 0.2,
    b: 0.2,
    a: 1.0,
};

#[derive(Default)]
pub(super) struct PintorDeCronograma {
    /// El zoom elegido con Ctrl+rueda (px por dia a escala 100); nada = el
    /// de la escala.
    zoom: Cell<Option<(EscalaCrono, f32)>>,
    apuntes: RefCell<Apuntes>,
}

#[derive(Default)]
struct Apuntes {
    px_por_dia: f32,
    tope_x: f32,
}

use super::zona_del_aparato;

fn valida(datos: &DatosDeVista) -> bool {
    matches!(&datos.vista.opciones, OpcionesVista::Cronograma { inicio, .. }
        if datos.base.propiedad(inicio).is_some_and(|p| p.tipo == TipoProp::Fecha && p.borrada.is_none()))
}

/// Lo que se hace al cambiar las fechas de `id` (`PedidoDeVista::MoverBarra`):
/// con el ajuste «Al mover», escribir (con o sin las dependientes) o
/// preguntar con un menu.
pub(super) fn pedido_mover(
    pz_tx: &pindesk_store::Catalogo,
    datos: &DatosDeVista,
    id: &IdFila,
    parte: ParteDeBarra,
    dias: i64,
) -> Option<PedidoDeVista> {
    let a = match parte {
        ParteDeBarra::Entera => Asidero::Todo,
        ParteDeBarra::Inicio => Asidero::Inicio,
        ParteDeBarra::Fin => Asidero::Fin,
    };
    let f = datos.filas.fila(id)?;
    let o = &datos.vista.opciones;
    let cambios = cr::valores_al_mover(f, o, a, dias);
    if cambios.is_empty() {
        return None;
    }
    let plan = cr::plan_al_mover(datos.base, o, datos.filas, &zona_del_aparato(), id, cambios);
    let lote = |l: Vec<(IdFila, std::collections::BTreeMap<IdProp, Option<Valor>>)>| {
        PedidoDeVista::PonerValores(
            l.into_iter()
                .flat_map(|(f, m)| m.into_iter().map(move |(p, v)| (f.clone(), p, v)))
                .collect(),
        )
    };
    if !plan.afecta_a_otras() || plan.n() == 0 {
        return Some(lote(plan.todos()));
    }
    match cr::al_mover_de(datos.vista) {
        cr::AlMover::Siempre => Some(lote(plan.todos())),
        cr::AlMover::Nunca => Some(lote(plan.sin_empujar())),
        cr::AlMover::Preguntar => {
            let mut menu = vec![
                OpcionDeMenu {
                    texto: con(pz_tx, "col-crono-mover-tambien", &[n(plan.n())]),
                    marcada: false,
                    accion: Accion::Vista(lote(plan.todos())),
                },
                OpcionDeMenu {
                    texto: pz_tx.t("col-crono-dejar"),
                    marcada: false,
                    accion: Accion::Vista(lote(plan.sin_empujar())),
                },
            ];
            if let Some((a, b)) = plan.empujes.ciclos.first() {
                let titulo = |x: &IdFila| datos.valores.titulo_de(x).unwrap_or_default();
                menu.push(OpcionDeMenu {
                    texto: con(pz_tx, "col-crono-ciclo", &[t(&titulo(a)), t(&titulo(b))]),
                    marcada: false,
                    accion: Accion::Nada,
                });
            }
            Some(PedidoDeVista::Menu(menu))
        }
    }
}

impl PintorDeVista for PintorDeCronograma {
    fn tipo(&self) -> TipoVista {
        TipoVista::Cronograma
    }

    fn tope_x(&self) -> f32 {
        self.apuntes.borrow().tope_x
    }

    fn zoom(&self, delta: i32, _datos: &DatosDeVista) -> Option<PedidoDeVista> {
        Some(PedidoDeVista::Interno(if delta > 0 { 1 } else { -1 }))
    }

    fn interno(&self, valor: i64, datos: &DatosDeVista) {
        let escala = cr::escala_de(datos.vista);
        if valor == 0 {
            self.zoom.set(None);
            return;
        }
        let actual = self
            .px_propio(escala)
            .unwrap_or_else(|| escala.px_por_dia());
        let factor = if valor > 0 { 1.25 } else { 0.8 };
        self.zoom
            .set(Some((escala, (actual * factor).clamp(0.3, 120.0))));
    }

    fn soltar(&self, a: &Arrastre, _datos: &DatosDeVista) -> Option<PedidoDeVista> {
        let Agarre::Barra(id, parte) = &a.agarre else {
            return None;
        };
        let px = self.apuntes.borrow().px_por_dia;
        if px <= 0.0 {
            return None;
        }
        let dias = (a.dx() / px).round() as i64;
        if dias == 0 {
            return None;
        }
        Some(PedidoDeVista::MoverBarra(id.clone(), *parte, dias))
    }

    fn pintar(&self, pz: &Pz, zona: RectF, datos: &DatosDeVista, scroll: f32) -> f32 {
        let e = pz.e;
        if !valida(datos) {
            pz.p.texto_ajustado(
                &pz.tx.t("col-cal-sin-propiedad"),
                zona.x + 16.0 * e,
                zona.y + 16.0 * e,
                14.0 * e,
                zona.ancho - 32.0 * e,
                pz.t.apagado,
            );
            return 0.0;
        }
        let z = zona_del_aparato();
        let m = ModeloCronograma::construir(
            datos.base,
            &datos.vista.opciones,
            datos.resultado,
            datos.filas,
            &z,
            datos.hoy,
        );
        let escala = cr::escala_de(datos.vista);
        let px = self
            .px_propio(escala)
            .unwrap_or_else(|| escala.px_por_dia())
            * e;
        let x_barras = zona.x + ANCHO_COLUMNA * e;
        let ancho_barras = (zona.ancho - ANCHO_COLUMNA * e).max(10.0);
        let limites = m.limites(ancho_barras);
        let total_px = ((limites.hasta - limites.desde) as f32 * px - ancho_barras).max(0.0);
        // Al principio, «hoy» a un cuarto del ancho (scroll_x = 0 es el
        // principio de las fechas, asi que se suma el de partida).
        let inicial = cr::Encuadre::inicial(&m, px, ancho_barras, datos.hoy);
        let base_x = ((inicial.dia0 - limites.desde) as f32 * px).clamp(0.0, total_px);
        let sx = (base_x + datos.scroll_x).clamp(0.0, total_px);
        let enc = cr::Encuadre {
            px_por_dia: px,
            dia0: limites.desde + f64::from(sx / px),
        };
        {
            let mut a = self.apuntes.borrow_mut();
            a.px_por_dia = px;
            // El tope de Mesa cuenta desde el de partida.
            a.tope_x = (total_px - base_x).max(0.0);
        }
        self.barra_superior(pz, zona, datos, escala, &m);
        let y_escala = zona.y + ALTO_BARRA_SUPERIOR * e;
        let y0 = y_escala + ALTO_ESCALA * e;
        let cuerpo = RectF {
            x: zona.x,
            y: y0,
            ancho: zona.ancho,
            alto: (zona.y + zona.alto - y0).max(0.0),
        };
        let barras = RectF {
            x: x_barras,
            ancho: ancho_barras,
            ..cuerpo
        };
        // La escala: marcas y lineas.
        let unidad = cr::unidad_para(px / e);
        let dia_fin = enc.dia(ancho_barras);
        let desde = Dia::de_ordinal(enc.dia0.floor() as i64);
        let hasta = Dia::de_ordinal(dia_fin.ceil() as i64 + 1);
        let marcas = cr::marcas(desde, hasta, unidad, 1, 400);
        pz.p.con_recorte(
            RectF {
                x: x_barras,
                y: y_escala,
                ancho: ancho_barras,
                alto: zona.y + zona.alto - y_escala,
            },
            |_| {
                for d in &marcas {
                    let x = x_barras + enc.x(d.ordinal() as f64);
                    pz.p.linea((x, y_escala), (x, zona.y + zona.alto), 0.5, pz.t.separador);
                    let texto = match unidad {
                        cr::UnidadDeMarca::Dia => d.dia.to_string(),
                        cr::UnidadDeMarca::Semana => format!("{}/{}", d.dia, d.mes),
                        cr::UnidadDeMarca::Mes => datos.formateador.nombre_del_mes(d.mes),
                        cr::UnidadDeMarca::Trimestre => {
                            format!("T{} {}", (d.mes - 1) / 3 + 1, d.anio)
                        }
                    };
                    pz.p.texto(
                        &texto,
                        x + 4.0 * e,
                        y_escala + 6.0 * e,
                        11.0 * e,
                        pz.t.apagado,
                    );
                }
                // Hoy.
                let xh = x_barras + enc.x(datos.hoy.ordinal() as f64 + 0.5);
                pz.p.linea(
                    (xh, y_escala),
                    (xh, zona.y + zona.alto),
                    1.5 * e,
                    pz.t.enviar,
                );
            },
        );
        // Los renglones.
        let mut y = y0 - scroll;
        let mut pos: std::collections::HashMap<IdFila, f32> = std::collections::HashMap::new();
        pz.p.con_recorte(cuerpo, |_| {
            for r in &m.renglones {
                let fila_r = RectF {
                    x: zona.x,
                    y,
                    ancho: zona.ancho,
                    alto: ALTO_RENGLON * e,
                };
                match r {
                    Renglon::Carril {
                        etiqueta,
                        n: cuantas,
                        ..
                    } => {
                        pz.p.rellenar(fila_r, con_alfa(pz.t.buscador, 0.8));
                        let texto = con(pz.tx, "col-grupo-con-n", &[t(etiqueta), n(*cuantas)]);
                        pz.texto_centrado(
                            &texto,
                            zona.x + 12.0 * e,
                            fila_r,
                            12.0 * e,
                            zona.ancho - 24.0 * e,
                            pz.t.apagado,
                        );
                    }
                    Renglon::Tarea { id, .. } => {
                        pos.entry(id.clone()).or_insert(y);
                        if y + fila_r.alto >= cuerpo.y && y <= cuerpo.y + cuerpo.alto {
                            self.tarea(pz, fila_r, x_barras, ancho_barras, id, &m, &enc, datos);
                        }
                    }
                }
                y += ALTO_RENGLON * e;
            }
        });
        // Las flechas de las dependencias.
        pz.p.con_recorte(barras, |_| {
            for (fila, preds) in &m.predecesoras {
                let (Some(ys), Some(ts)) = (pos.get(fila), m.tramos.get(fila)) else {
                    continue;
                };
                for p in preds {
                    let (Some(yp), Some(tp)) = (pos.get(p), m.tramos.get(p)) else {
                        continue;
                    };
                    let mala = m.incumplidas.get(fila).is_some_and(|s| s.contains(p));
                    let color = if mala {
                        ROJO
                    } else {
                        con_alfa(pz.t.apagado, 0.8)
                    };
                    let x1 = x_barras + enc.x(tp.fin_de_dependencia().en_dias());
                    let x2 = x_barras + enc.x(ts.inicio.en_dias());
                    let y1 = yp + ALTO_RENGLON * e / 2.0;
                    let y2 = ys + ALTO_RENGLON * e / 2.0;
                    let codo = x1 + 6.0 * e;
                    pz.p.linea((x1, y1), (codo, y1), 1.2 * e, color);
                    pz.p.linea((codo, y1), (codo, y2), 1.2 * e, color);
                    pz.p.linea((codo, y2), (x2, y2), 1.2 * e, color);
                    pz.p.circulo((x2, y2), 2.5 * e, color);
                }
            }
        });
        // El separador de la columna fija.
        pz.p.linea(
            (x_barras, y_escala),
            (x_barras, zona.y + zona.alto),
            1.0,
            pz.t.separador,
        );
        ALTO_BARRA_SUPERIOR * e
            + ALTO_ESCALA * e
            + m.renglones.len() as f32 * ALTO_RENGLON * e
            + 16.0 * e
    }
}

impl PintorDeCronograma {
    fn barra_superior(
        &self,
        pz: &Pz,
        zona: RectF,
        datos: &DatosDeVista,
        escala: EscalaCrono,
        m: &ModeloCronograma,
    ) {
        let e = pz.e;
        let mut x = zona.x + 8.0 * e;
        let y = zona.y + 6.0 * e;
        for (es, clave) in [
            (EscalaCrono::Dia, "col-crono-dia"),
            (EscalaCrono::Semana, "col-crono-semana"),
            (EscalaCrono::Mes, "col-crono-mes"),
            (EscalaCrono::Trimestre, "col-crono-trimestre"),
        ] {
            let texto = pz.tx.t(clave);
            let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 22.0 * e;
            let r = RectF {
                x,
                y,
                ancho: w,
                alto: 32.0 * e,
            };
            let estilo = if es == escala {
                Estilo::Marcado
            } else {
                Estilo::Normal
            };
            // La escala elegida otra vez: vuelve a su zoom.
            let pedido = if es == escala {
                PedidoDeVista::Interno(0)
            } else {
                PedidoDeVista::CambiarVista(Box::new(cr::con_escala(datos.vista, es)))
            };
            pz.boton(r, None, &texto, Accion::Vista(pedido), estilo);
            x += w + 6.0 * e;
        }
        // «Fin: …» y «Depende de: …» (`ElegirFin`, `ElegirDependencia`).
        if !datos.solo_lectura
            && let OpcionesVista::Cronograma {
                inicio,
                fin,
                dependencias,
                ..
            } = &datos.vista.opciones
        {
            let (fechas, relaciones) = cr::candidatas(datos.base, datos.vista);
            let nombre_de = |id: &IdProp| {
                datos
                    .base
                    .propiedad(id)
                    .filter(|p| p.borrada.is_none())
                    .map(|p| p.nombre.clone())
            };
            let rango = con(
                pz.tx,
                "col-crono-fin-rango",
                &[t(&nombre_de(inicio).unwrap_or_default())],
            );
            let actual = fin.as_ref().filter(|f| *f != inicio).and_then(nombre_de);
            let mut menu = vec![OpcionDeMenu {
                texto: rango.clone(),
                marcada: actual.is_none(),
                accion: Accion::Vista(PedidoDeVista::CambiarVista(Box::new(cr::con_fin(
                    datos.vista,
                    None,
                )))),
            }];
            for p in fechas {
                menu.push(OpcionDeMenu {
                    texto: p.nombre.clone(),
                    marcada: fin.as_ref() == Some(&p.id),
                    accion: Accion::Vista(PedidoDeVista::CambiarVista(Box::new(cr::con_fin(
                        datos.vista,
                        Some(p.id.clone()),
                    )))),
                });
            }
            let texto = con(pz.tx, "col-crono-fin-de", &[t(&actual.unwrap_or(rango))]);
            let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 22.0 * e;
            let r = RectF {
                x: x + 6.0 * e,
                y,
                ancho: w,
                alto: 32.0 * e,
            };
            pz.boton(r, None, &texto, Accion::Menu(menu), Estilo::Normal);
            x += w + 6.0 * e;
            if !relaciones.is_empty() {
                let ninguna = pz.tx.t("col-crono-ninguna");
                let actual = dependencias
                    .as_ref()
                    .filter(|d| cr::es_dependencia_valida(datos.base, d))
                    .and_then(nombre_de);
                let mut menu = vec![OpcionDeMenu {
                    texto: ninguna.clone(),
                    marcada: actual.is_none(),
                    accion: Accion::Vista(PedidoDeVista::CambiarVista(Box::new(
                        cr::con_dependencias(datos.vista, datos.base, None),
                    ))),
                }];
                for p in relaciones {
                    menu.push(OpcionDeMenu {
                        texto: p.nombre.clone(),
                        marcada: dependencias.as_ref() == Some(&p.id),
                        accion: Accion::Vista(PedidoDeVista::CambiarVista(Box::new(
                            cr::con_dependencias(datos.vista, datos.base, Some(p.id.clone())),
                        ))),
                    });
                }
                let texto = con(
                    pz.tx,
                    "col-crono-depende-de",
                    &[t(&actual.unwrap_or(ninguna))],
                );
                let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 22.0 * e;
                let r = RectF {
                    x: x + 6.0 * e,
                    y,
                    ancho: w,
                    alto: 32.0 * e,
                };
                pz.boton(r, None, &texto, Accion::Menu(menu), Estilo::Normal);
                x += w + 6.0 * e;
            }
        }
        // «Al mover: …».
        let actual = cr::al_mover_de(datos.vista);
        let nombre = |a: cr::AlMover| {
            pz.tx.t(match a {
                cr::AlMover::Preguntar => "col-crono-al-mover-preguntar",
                cr::AlMover::Siempre => "col-crono-al-mover-siempre",
                cr::AlMover::Nunca => "col-crono-al-mover-nunca",
            })
        };
        let texto = con(pz.tx, "col-crono-al-mover", &[t(&nombre(actual))]);
        let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 22.0 * e;
        let menu = [
            cr::AlMover::Preguntar,
            cr::AlMover::Siempre,
            cr::AlMover::Nunca,
        ]
        .into_iter()
        .map(|a| OpcionDeMenu {
            texto: nombre(a),
            marcada: a == actual,
            accion: Accion::Vista(PedidoDeVista::CambiarVista(Box::new(cr::con_al_mover(
                datos.vista,
                a,
            )))),
        })
        .collect();
        let r = RectF {
            x: x + 6.0 * e,
            y,
            ancho: w,
            alto: 32.0 * e,
        };
        if !datos.solo_lectura {
            pz.boton(r, None, &texto, Accion::Menu(menu), Estilo::Normal);
        }
        let inc = m.num_incumplidas();
        if inc > 0 {
            let texto = con(pz.tx, "col-crono-incumplidas", &[n(inc)]);
            let w = pz.p.medir_texto(&texto, 12.0 * e).0;
            pz.p.texto(
                &texto,
                zona.x + zona.ancho - w - 12.0 * e,
                y + 9.0 * e,
                12.0 * e,
                ROJO,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn tarea(
        &self,
        pz: &Pz,
        r: RectF,
        x_barras: f32,
        ancho_barras: f32,
        id: &IdFila,
        m: &ModeloCronograma,
        enc: &cr::Encuadre,
        datos: &DatosDeVista,
    ) {
        let e = pz.e;
        let elegida = datos.seleccion.contains(id);
        let col = RectF {
            ancho: x_barras - r.x,
            ..r
        };
        if elegida {
            pz.p.rellenar(col, pz.t.fila_elegida);
        } else if pz.sobre(r) || datos.enfocada == Some(id) {
            pz.p.rellenar(r, con_alfa(pz.t.fila_sobre, 0.7));
        }
        let titulo = datos.valores.titulo_de(id).unwrap_or_default();
        let mala = m.incumplidas.contains_key(id);
        pz.texto_centrado(
            &titulo,
            r.x + 12.0 * e,
            col,
            13.0 * e,
            col.ancho - 20.0 * e,
            if mala { ROJO } else { pz.t.texto },
        );
        pz.zona(col, Accion::Vista(PedidoDeVista::Fila(id.clone())));
        let Some(tr) = m.tramos.get(id) else {
            return;
        };
        let arrastre = match datos.arrastre {
            Some(a) if a.activo && matches!(&a.agarre, Agarre::Barra(x, _) if x == id) => Some(a),
            _ => None,
        };
        let px = enc.px_por_dia;
        let (mut x1, mut x2) = (
            x_barras + enc.x(tr.inicio.en_dias()),
            x_barras + enc.x(tr.fin_excl.en_dias()),
        );
        if let Some(a) = arrastre {
            let d = (a.dx() / px).round() * px;
            match &a.agarre {
                Agarre::Barra(_, ParteDeBarra::Entera) => {
                    x1 += d;
                    x2 += d;
                }
                Agarre::Barra(_, ParteDeBarra::Inicio) => x1 = (x1 + d).min(x2),
                Agarre::Barra(_, ParteDeBarra::Fin) => x2 = (x2 + d).max(x1),
                _ => {}
            }
        }
        if x2 < x_barras || x1 > x_barras + ancho_barras {
            return;
        }
        let movible = !datos.solo_lectura && !datos.seleccionando;
        let color = if mala { ROJO } else { pz.t.enviar };
        let cy = r.y + r.alto / 2.0;
        if tr.hito {
            let xh = x_barras
                + enc.x(tr.punto_del_hito().en_dias())
                + (x1 - (x_barras + enc.x(tr.inicio.en_dias())));
            pz.p.circulo((xh, cy), 6.0 * e, color);
            let caja = RectF {
                x: xh - 10.0 * e,
                y: r.y,
                ancho: 20.0 * e,
                alto: r.alto,
            };
            pz.p.texto_linea(
                &titulo,
                xh + 10.0 * e,
                cy - 8.0 * e,
                11.0 * e,
                200.0 * e,
                pz.t.apagado,
            );
            self.zonas_de_barra(pz, caja, id, movible, false);
            return;
        }
        let b = RectF {
            x: x1,
            y: r.y + 7.0 * e,
            ancho: (x2 - x1).max(3.0 * e),
            alto: r.alto - 14.0 * e,
        };
        pz.p.rellenar_redondeado(
            b,
            5.0 * e,
            con_alfa(color, if arrastre.is_some() { 0.5 } else { 0.85 }),
        );
        pz.p.texto_linea(
            &titulo,
            b.x + 6.0 * e,
            b.y + 2.0 * e,
            11.0 * e,
            (b.ancho - 10.0 * e).max(0.0),
            pz.t.lista,
        );
        self.zonas_de_barra(pz, b, id, movible, true);
    }

    fn zonas_de_barra(&self, pz: &Pz, b: RectF, id: &IdFila, movible: bool, bordes: bool) {
        let e = pz.e;
        let clic = PedidoDeVista::Fila(id.clone());
        let agarrar = |parte| {
            if movible {
                PedidoDeVista::Agarrar(
                    Agarre::Barra(id.clone(), parte),
                    Box::new(Some(clic.clone())),
                )
            } else {
                clic.clone()
            }
        };
        pz.zona(b, Accion::Vista(agarrar(ParteDeBarra::Entera)));
        if bordes && movible && b.ancho > 18.0 * e {
            let w = 6.0 * e;
            pz.zona(
                RectF { ancho: w, ..b },
                Accion::Vista(agarrar(ParteDeBarra::Inicio)),
            );
            pz.zona(
                RectF {
                    x: b.x + b.ancho - w,
                    ancho: w,
                    ..b
                },
                Accion::Vista(agarrar(ParteDeBarra::Fin)),
            );
        }
        pz.zona_derecha(b, || {
            let mut l = vec![OpcionDeMenu {
                texto: pz.tx.t("col-accion-abrir"),
                marcada: false,
                accion: Accion::Vista(PedidoDeVista::Abrir(id.clone())),
            }];
            if movible {
                l.push(OpcionDeMenu {
                    texto: pz.tx.t("col-crono-cambiar-fechas"),
                    marcada: false,
                    accion: Accion::Encima(Box::new(super::conectores::AccionEncima::Tarea(
                        id.clone(),
                    ))),
                });
                for (clave, parte, d) in [
                    ("col-crono-antes", ParteDeBarra::Entera, -1),
                    ("col-crono-despues", ParteDeBarra::Entera, 1),
                    ("col-crono-alargar", ParteDeBarra::Fin, 1),
                    ("col-crono-acortar", ParteDeBarra::Fin, -1),
                ] {
                    l.push(OpcionDeMenu {
                        texto: pz.tx.t(clave),
                        marcada: false,
                        accion: Accion::Vista(PedidoDeVista::MoverBarra(id.clone(), parte, d)),
                    });
                }
            }
            Accion::Menu(l)
        });
    }
}

impl PintorDeCronograma {
    fn px_propio(&self, escala: EscalaCrono) -> Option<f32> {
        self.zoom
            .get()
            .filter(|(e, _)| *e == escala)
            .map(|(_, p)| p)
    }
}
