//! **La vista Grafico** (PT6d, §9.7): `PintorDeGrafico.kt` de Android a la
//! manera del escritorio. Barras horizontales (caben las etiquetas largas),
//! columnas o anillo con leyenda, agrupando las filas del resultado por una
//! propiedad y contando o sumando, promediando o tomando el minimo o el
//! maximo de una propiedad numerica. Arriba, la forma, el valor y «Ver como
//! tabla»; un clic en una barra (un sector, su fila en la leyenda o en la
//! tabla) ensena encima esas filas, y «←» vuelve al grafico.

use std::cell::{Cell, RefCell};
use std::f32::consts::{FRAC_PI_2, TAU};

use pindesk_bases::decimal::Decimal;
use pindesk_bases::interfaz::grafico::{
    self as gr, Categoria, Contexto, DatosDeGrafico, FUNCIONES_DE_GRAFICO, FormaDeGrafico,
};
use pindesk_bases::modelo::*;
use pindesk_bases::servicios::Dato;
use pindesk_render::RectF;

use super::pintores::{ALTO_FILA, DatosDeVista, PedidoDeVista, PintorDeVista, pintar_fila};
use super::textos::{calculo, con, n, t};
use super::{Accion, Estilo, OpcionDeMenu, Pz, con_alfa, mi};

const ALTO_BARRA: f32 = 44.0;
const ALTO_TITULO: f32 = 36.0;
const ALTO_RENGLON: f32 = 44.0;
const ANCHO_ETIQUETA: f32 = 160.0;
/// [`PedidoDeVista::Interno`]: alternar «como tabla» y cerrar la lista de
/// una categoria; los demas (≥ 0) abren la categoria de ese indice.
const COMO_TABLA: i64 = -1;
const CERRAR: i64 = -2;

#[derive(Default)]
pub(super) struct PintorDeGrafico {
    como_tabla: Cell<bool>,
    /// La categoria cuyas filas se ensenan (su clave).
    detalle: RefCell<Option<String>>,
}

fn opciones(datos: &DatosDeVista) -> Option<OpcionesVista> {
    matches!(datos.vista.opciones, OpcionesVista::Grafico { .. })
        .then(|| datos.vista.opciones.clone())
}

fn agrupado(datos: &DatosDeVista, o: &OpcionesVista) -> DatosDeGrafico {
    let cx = Contexto {
        base: datos.base,
        filas: datos.filas,
        fmt: datos.formateador,
        hoy: datos.hoy,
        desfase_ms: pindesk_sistema::entorno::desfase_local_ms(),
    };
    gr::agrupar(
        &cx,
        o,
        &datos.resultado.filas(),
        datos.vista.agrupar.as_ref(),
        Some(datos.resultado),
        &datos.vista.calculos,
    )
}

fn decimal_f32(d: &Decimal) -> f32 {
    d.texto_plano().parse().unwrap_or(0.0)
}

/// La fraccion de la barra (0–1) de un valor sobre el maximo.
fn fraccion(g: &DatosDeGrafico, c: &Categoria) -> f32 {
    let (Some(v), m) = (&c.valor, decimal_f32(&g.maximo)) else {
        return 0.0;
    };
    let v = decimal_f32(v);
    if m <= 0.0 || v <= 0.0 {
        return 0.0;
    }
    (v / m).clamp(0.0, 1.0)
}

/// Recuentos enteros; lo demas con el formato de la propiedad numerica.
fn texto_de_valor(g: &DatosDeGrafico, c: &Categoria, datos: &DatosDeVista) -> String {
    texto_de(g, c.valor.as_ref(), datos)
}

fn texto_de(g: &DatosDeGrafico, valor: Option<&Decimal>, datos: &DatosDeVista) -> String {
    let Some(v) = valor else {
        return "—".into();
    };
    if g.funcion == FuncionCalculo::Contar {
        return datos.formateador.cifras(v, Some(0), true);
    }
    let cfg =
        g.de.as_ref()
            .and_then(|d| datos.base.propiedad(d))
            .map(|p| &p.config);
    datos
        .formateador
        .calculo(g.funcion, &Dato::Num(*v), cfg, &datos.hoy)
}

fn texto_de_porcentaje(g: &DatosDeGrafico, c: &Categoria, datos: &DatosDeVista) -> Option<String> {
    g.porcentaje(c)
        .map(|p| datos.formateador.porcentaje(&p, 1, true))
}

fn nombre_de(datos: &DatosDeVista, id: Option<&IdProp>) -> String {
    id.and_then(|i| datos.base.propiedad(i))
        .map(|p| p.nombre.clone())
        .unwrap_or_default()
}

/// «Suma de Hojas» o «Contar».
fn texto_del_valor(pz: &Pz, g: &DatosDeGrafico, datos: &DatosDeVista) -> String {
    if g.funcion == FuncionCalculo::Contar || g.de.is_none() {
        pz.tx.t("col-calc-contar")
    } else {
        con(
            pz.tx,
            "col-graf-de",
            &[
                t(&pz.tx.t(calculo(g.funcion))),
                t(&nombre_de(datos, g.de.as_ref())),
            ],
        )
    }
}

impl PintorDeVista for PintorDeGrafico {
    fn tipo(&self) -> TipoVista {
        TipoVista::Grafico
    }

    fn interno(&self, valor: i64, datos: &DatosDeVista) {
        match valor {
            COMO_TABLA => self.como_tabla.set(!self.como_tabla.get()),
            CERRAR => *self.detalle.borrow_mut() = None,
            k => {
                let Some(o) = opciones(datos) else {
                    return;
                };
                let g = agrupado(datos, &o);
                *self.detalle.borrow_mut() = g
                    .categorias
                    .get(usize::try_from(k).unwrap_or(usize::MAX))
                    .map(|c| c.clave.clone());
            }
        }
    }

    fn pintar(&self, pz: &Pz, zona: RectF, datos: &DatosDeVista, scroll: f32) -> f32 {
        let e = pz.e;
        let Some(o) = opciones(datos) else {
            return 0.0;
        };
        let g = agrupado(datos, &o);
        let detalle = self.detalle.borrow().clone();
        if let Some(c) = detalle.and_then(|k| g.categorias.iter().find(|c| c.clave == k)) {
            return self.lista(pz, zona, datos, &g, c, scroll);
        }
        let forma = gr::forma_de(datos.vista);
        let y0 = zona.y - scroll;
        self.barra(
            pz,
            RectF {
                x: zona.x,
                y: y0,
                ancho: zona.ancho,
                alto: ALTO_BARRA * e,
            },
            datos,
            &o,
            forma,
            &g,
        );
        let mut y = y0 + ALTO_BARRA * e;
        let x = zona.x + 20.0 * e;
        let ancho = zona.ancho - 40.0 * e;
        if g.eje.is_none() || g.categorias.is_empty() {
            pz.p.texto_ajustado(
                &pz.tx.t("col-graf-sin-eje"),
                x,
                y + 24.0 * e,
                14.0 * e,
                ancho,
                pz.t.apagado,
            );
            return ALTO_BARRA * e + 80.0 * e;
        }
        let titulo = con(
            pz.tx,
            "col-graf-titulo",
            &[
                t(&texto_del_valor(pz, &g, datos)),
                t(&nombre_de(datos, g.eje.as_ref())),
            ],
        );
        pz.p.texto_linea(&titulo, x, y + 8.0 * e, 16.0 * e, ancho, pz.t.texto);
        y += ALTO_TITULO * e;
        let cuerpo = RectF {
            x: zona.x + 16.0 * e,
            y,
            ancho: zona.ancho - 32.0 * e,
            alto: (zona.y + zona.alto - y).max(0.0),
        };
        let alto = if self.como_tabla.get() {
            self.tabla(pz, cuerpo, datos, &g)
        } else {
            match forma {
                FormaDeGrafico::Barras => self.barras(pz, cuerpo, datos, &g),
                FormaDeGrafico::Columnas => self.columnas(pz, cuerpo, datos, &g),
                FormaDeGrafico::Anillo => self.anillo(pz, cuerpo, datos, &g),
            }
        };
        (ALTO_BARRA + ALTO_TITULO) * e + alto + 24.0 * e
    }
}

/// Lo que se hace al pulsar la categoria `i`.
fn abrir(i: usize) -> Accion {
    Accion::Vista(PedidoDeVista::Interno(i as i64))
}

impl PintorDeGrafico {
    /// Forma, valor (y de que propiedad) y «Ver como tabla».
    #[allow(clippy::too_many_arguments)]
    fn barra(
        &self,
        pz: &Pz,
        r: RectF,
        datos: &DatosDeVista,
        o: &OpcionesVista,
        forma: FormaDeGrafico,
        g: &DatosDeGrafico,
    ) {
        let e = pz.e;
        let OpcionesVista::Grafico { valor, de, .. } = o else {
            return;
        };
        let mut x = r.x + 12.0 * e;
        let y = r.y + 6.0 * e;
        let medir = |s: &str| pz.p.medir_texto(s, 13.0 * e).0 + 22.0 * e;
        for (f, clave) in [
            (FormaDeGrafico::Barras, "col-graf-barras"),
            (FormaDeGrafico::Columnas, "col-graf-columnas"),
            (FormaDeGrafico::Anillo, "col-graf-anillo"),
        ] {
            let texto = pz.tx.t(clave);
            let w = medir(&texto);
            let caja = RectF {
                x,
                y,
                ancho: w,
                alto: 32.0 * e,
            };
            let estilo = if f == forma {
                Estilo::Marcado
            } else {
                Estilo::Normal
            };
            let accion = if datos.solo_lectura || f == forma {
                Accion::Nada
            } else {
                Accion::Vista(PedidoDeVista::CambiarVista(Box::new(gr::con_forma(
                    &gr::vista_con_motor(datos.vista, o.clone()),
                    f,
                ))))
            };
            pz.boton(caja, None, &texto, accion, estilo);
            x += w + 6.0 * e;
        }
        if !datos.solo_lectura {
            let numericas: Vec<&Propiedad> = datos
                .base
                .vivas()
                .into_iter()
                .filter(|p| p.tipo == TipoProp::Numero)
                .collect();
            let funciones: &[FuncionCalculo] = if numericas.is_empty() {
                &[FuncionCalculo::Contar]
            } else {
                &FUNCIONES_DE_GRAFICO
            };
            let con_de = |valor: FuncionCalculo, de: Option<IdProp>| {
                let OpcionesVista::Grafico { forma, eje, .. } = o else {
                    return Accion::Nada;
                };
                let nuevas = OpcionesVista::Grafico {
                    forma: *forma,
                    eje: eje.clone(),
                    valor,
                    de,
                };
                Accion::Vista(PedidoDeVista::CambiarVista(Box::new(gr::vista_con_motor(
                    datos.vista,
                    nuevas,
                ))))
            };
            let menu = funciones
                .iter()
                .map(|f| {
                    let de = if *f == FuncionCalculo::Contar {
                        de.clone()
                    } else {
                        de.clone()
                            .filter(|d| numericas.iter().any(|p| p.id == *d))
                            .or_else(|| numericas.first().map(|p| p.id.clone()))
                    };
                    OpcionDeMenu {
                        texto: pz.tx.t(calculo(*f)),
                        marcada: *f == g.funcion,
                        accion: con_de(*f, de),
                    }
                })
                .collect();
            let texto = con(
                pz.tx,
                "col-graf-valor-de",
                &[t(&pz.tx.t(calculo(g.funcion)))],
            );
            let w = medir(&texto) + 18.0 * e;
            x += 8.0 * e;
            super::conectores::boton_desplegable(
                pz,
                RectF {
                    x,
                    y,
                    ancho: w,
                    alto: 32.0 * e,
                },
                &texto,
                menu,
            );
            x += w + 6.0 * e;
            if g.funcion != FuncionCalculo::Contar && numericas.len() > 1 {
                let menu = numericas
                    .iter()
                    .map(|p| OpcionDeMenu {
                        texto: p.nombre.clone(),
                        marcada: g.de.as_ref() == Some(&p.id),
                        accion: con_de(*valor, Some(p.id.clone())),
                    })
                    .collect();
                let texto = con(
                    pz.tx,
                    "col-graf-de-prop",
                    &[t(&nombre_de(datos, g.de.as_ref()))],
                );
                let w = medir(&texto) + 18.0 * e;
                super::conectores::boton_desplegable(
                    pz,
                    RectF {
                        x,
                        y,
                        ancho: w,
                        alto: 32.0 * e,
                    },
                    &texto,
                    menu,
                );
            }
        }
        let texto = pz.tx.t(if self.como_tabla.get() {
            "col-graf-como-grafico"
        } else {
            "col-graf-como-tabla"
        });
        let w = medir(&texto) + 24.0 * e;
        pz.boton(
            RectF {
                x: r.x + r.ancho - w - 12.0 * e,
                y,
                ancho: w,
                alto: 32.0 * e,
            },
            Some(&mi::TABLE_CHART),
            &texto,
            Accion::Vista(PedidoDeVista::Interno(COMO_TABLA)),
            Estilo::Normal,
        );
    }

    fn barras(&self, pz: &Pz, r: RectF, datos: &DatosDeVista, g: &DatosDeGrafico) -> f32 {
        let e = pz.e;
        let ancho_valor = 88.0 * e;
        let etiqueta = (ANCHO_ETIQUETA * e).min(r.ancho * 0.35);
        for (i, c) in g.categorias.iter().enumerate() {
            let fila = RectF {
                x: r.x,
                y: r.y + i as f32 * ALTO_RENGLON * e,
                ancho: r.ancho,
                alto: ALTO_RENGLON * e,
            };
            if pz.sobre(fila) {
                pz.p.rellenar_redondeado(fila, 10.0 * e, pz.t.fila_sobre);
            }
            pz.texto_centrado(
                &c.etiqueta,
                fila.x + 6.0 * e,
                fila,
                14.0 * e,
                etiqueta - 12.0 * e,
                pz.t.texto,
            );
            let pista = RectF {
                x: fila.x + etiqueta,
                y: fila.y + 8.0 * e,
                ancho: (fila.ancho - etiqueta - ancho_valor).max(0.0),
                alto: fila.alto - 16.0 * e,
            };
            let (fondo, tinta) = super::textos::colores_de_opcion(c.color, pz.noche);
            pz.p.rellenar_redondeado(pista, 8.0 * e, con_alfa(tinta, 0.08));
            let w = pista.ancho * fraccion(g, c);
            if w > 0.0 {
                let b = RectF {
                    ancho: w.max(4.0 * e),
                    ..pista
                };
                pz.p.rellenar_redondeado(b, 8.0 * e, fondo);
                pz.p.trazar_redondeado(b, 8.0 * e, 1.25 * e, tinta);
            }
            let v = texto_de_valor(g, c, datos);
            let vw = pz.p.medir_texto(&v, 14.0 * e).0.min(ancho_valor - 8.0 * e);
            pz.texto_centrado(
                &v,
                fila.x + fila.ancho - vw - 6.0 * e,
                fila,
                14.0 * e,
                vw,
                pz.t.texto,
            );
            pz.zona(fila, abrir(i));
        }
        g.categorias.len() as f32 * ALTO_RENGLON * e
    }

    fn columnas(&self, pz: &Pz, r: RectF, datos: &DatosDeVista, g: &DatosDeGrafico) -> f32 {
        let e = pz.e;
        let alto = 260.0 * e;
        let ancho_col =
            ((r.ancho / g.categorias.len().max(1) as f32).clamp(48.0 * e, 120.0 * e)).min(r.ancho);
        let base_y = r.y + 24.0 * e + alto;
        pz.p.linea(
            (r.x, base_y + 0.5),
            (r.x + r.ancho, base_y + 0.5),
            1.0,
            pz.t.separador,
        );
        for (i, c) in g.categorias.iter().enumerate() {
            let col = RectF {
                x: r.x + i as f32 * ancho_col,
                y: r.y,
                ancho: ancho_col,
                alto: alto + 24.0 * e + 44.0 * e,
            };
            if col.x > r.x + r.ancho {
                break;
            }
            if pz.sobre(col) {
                pz.p.rellenar_redondeado(col, 10.0 * e, pz.t.fila_sobre);
            }
            let (fondo, tinta) = super::textos::colores_de_opcion(c.color, pz.noche);
            let h = alto * fraccion(g, c);
            let barra = RectF {
                x: col.x + col.ancho * 0.2,
                y: base_y - h.max(if c.valor.is_some() { 3.0 * e } else { 0.0 }),
                ancho: col.ancho * 0.6,
                alto: h.max(if c.valor.is_some() { 3.0 * e } else { 0.0 }),
            };
            if barra.alto > 0.0 {
                pz.p.rellenar_redondeado(barra, 6.0 * e, fondo);
                pz.p.trazar_redondeado(barra, 6.0 * e, 1.25 * e, tinta);
            }
            let v = texto_de_valor(g, c, datos);
            let vw = pz.p.medir_texto(&v, 12.0 * e).0.min(col.ancho - 4.0 * e);
            pz.p.texto_linea(
                &v,
                col.x + (col.ancho - vw) / 2.0,
                barra.y - 20.0 * e,
                12.0 * e,
                vw,
                pz.t.texto,
            );
            let ew =
                pz.p.medir_texto(&c.etiqueta, 12.0 * e)
                    .0
                    .min(col.ancho - 6.0 * e);
            pz.p.texto_linea(
                &c.etiqueta,
                col.x + (col.ancho - ew) / 2.0,
                base_y + 8.0 * e,
                12.0 * e,
                ew,
                pz.t.apagado,
            );
            pz.zona(col, abrir(i));
        }
        alto + 24.0 * e + 44.0 * e
    }

    fn anillo(&self, pz: &Pz, r: RectF, datos: &DatosDeVista, g: &DatosDeGrafico) -> f32 {
        let e = pz.e;
        let lado = (240.0 * e).min(r.ancho);
        let radio = lado / 2.0;
        let grueso = radio * 0.38;
        let centro = (r.x + r.ancho / 2.0, r.y + 12.0 * e + radio);
        let valores: Vec<f32> = g
            .categorias
            .iter()
            .map(|c| c.valor.as_ref().map_or(0.0, decimal_f32).max(0.0))
            .collect();
        let total: f32 = valores.iter().sum();
        let punto = |a: f32, rr: f32| (centro.0 + rr * a.cos(), centro.1 + rr * a.sin());
        if total <= 0.0 {
            // Nada que repartir: el aro vacio.
            let mut l: Vec<(f32, f32)> = (0..=64)
                .map(|k| punto(k as f32 / 64.0 * TAU, radio))
                .collect();
            l.extend(
                (0..=64)
                    .rev()
                    .map(|k| punto(k as f32 / 64.0 * TAU, radio - grueso)),
            );
            pz.p.poligono(&l, con_alfa(pz.t.separador, 0.6));
        } else {
            let mut a = -FRAC_PI_2;
            for (c, v) in g.categorias.iter().zip(&valores) {
                if *v <= 0.0 {
                    continue;
                }
                let barrido = v / total * TAU;
                let pasos = ((barrido / TAU * 96.0).ceil() as usize).max(2);
                let fuera: Vec<(f32, f32)> = (0..=pasos)
                    .map(|k| punto(a + barrido * k as f32 / pasos as f32, radio))
                    .collect();
                let dentro: Vec<(f32, f32)> = (0..=pasos)
                    .rev()
                    .map(|k| punto(a + barrido * k as f32 / pasos as f32, radio - grueso))
                    .collect();
                let (fondo, tinta) = super::textos::colores_de_opcion(c.color, pz.noche);
                let mut l = fuera.clone();
                l.extend(dentro.iter().copied());
                pz.p.poligono(&l, fondo);
                for w in fuera.windows(2).chain(dentro.windows(2)) {
                    pz.p.linea(w[0], w[1], 1.25 * e, tinta);
                }
                pz.p.linea(fuera[0], dentro[dentro.len() - 1], 1.0 * e, tinta);
                a += barrido;
            }
        }
        // En medio, el total si se puede sumar.
        if let Some(s) = &g.suma {
            let txt = texto_de(g, Some(s), datos);
            let tam = 20.0 * e;
            let w = pz.p.medir_texto(&txt, tam).0.min(2.0 * (radio - grueso));
            pz.p.texto_linea(
                &txt,
                centro.0 - w / 2.0,
                centro.1 - tam * 0.65,
                tam,
                w,
                pz.t.texto,
            );
        }
        // La leyenda, con texto: cada fila abre su categoria.
        let mut y = r.y + lado + 28.0 * e;
        for (i, c) in g.categorias.iter().enumerate() {
            let fila = RectF {
                x: r.x,
                y,
                ancho: r.ancho,
                alto: ALTO_RENGLON * e,
            };
            if pz.sobre(fila) {
                pz.p.rellenar_redondeado(fila, 10.0 * e, pz.t.fila_sobre);
            }
            let (fondo, tinta) = super::textos::colores_de_opcion(c.color, pz.noche);
            let m = 14.0 * e;
            let muestra = RectF {
                x: fila.x + 8.0 * e,
                y: fila.y + (fila.alto - m) / 2.0,
                ancho: m,
                alto: m,
            };
            pz.p.rellenar_redondeado(muestra, 3.0 * e, fondo);
            pz.p.trazar_redondeado(muestra, 3.0 * e, 1.0 * e, tinta);
            let v = match texto_de_porcentaje(g, c, datos) {
                Some(p) => format!("{}  ({p})", texto_de_valor(g, c, datos)),
                None => texto_de_valor(g, c, datos),
            };
            let vw = pz.p.medir_texto(&v, 14.0 * e).0.min(fila.ancho * 0.4);
            pz.texto_centrado(
                &c.etiqueta,
                muestra.x + m + 10.0 * e,
                fila,
                14.0 * e,
                fila.ancho - vw - m - 40.0 * e,
                pz.t.texto,
            );
            pz.texto_centrado(
                &v,
                fila.x + fila.ancho - vw - 8.0 * e,
                fila,
                14.0 * e,
                vw,
                pz.t.texto,
            );
            pz.zona(fila, abrir(i));
            y += ALTO_RENGLON * e;
        }
        y - r.y
    }

    /// Categoria · valor · %: lo mismo que el grafico, en texto.
    fn tabla(&self, pz: &Pz, r: RectF, datos: &DatosDeVista, g: &DatosDeGrafico) -> f32 {
        let e = pz.e;
        let col_pct = 90.0 * e;
        let col_valor = 140.0 * e;
        let cab = RectF {
            alto: 36.0 * e,
            ..r
        };
        let apagado = pz.t.apagado;
        let eje = nombre_de(datos, g.eje.as_ref());
        let eje = if eje.is_empty() {
            pz.tx.t("col-graf-categoria")
        } else {
            eje
        };
        pz.texto_centrado(
            &eje,
            cab.x + 8.0 * e,
            cab,
            13.0 * e,
            cab.ancho - col_valor - col_pct - 16.0 * e,
            apagado,
        );
        let cab_valor = texto_del_valor(pz, g, datos);
        pz.texto_centrado(
            &cab_valor,
            cab.x + cab.ancho - col_valor - col_pct,
            cab,
            13.0 * e,
            col_valor - 8.0 * e,
            apagado,
        );
        pz.texto_centrado(
            "%",
            cab.x + cab.ancho - col_pct,
            cab,
            13.0 * e,
            col_pct,
            apagado,
        );
        pz.p.linea(
            (cab.x, cab.y + cab.alto - 0.5),
            (cab.x + cab.ancho, cab.y + cab.alto - 0.5),
            1.0,
            pz.t.separador,
        );
        for (i, c) in g.categorias.iter().enumerate() {
            let fila = RectF {
                x: r.x,
                y: cab.y + cab.alto + i as f32 * ALTO_RENGLON * e,
                ancho: r.ancho,
                alto: ALTO_RENGLON * e,
            };
            if pz.sobre(fila) {
                pz.p.rellenar(fila, pz.t.fila_sobre);
            }
            pz.texto_centrado(
                &c.etiqueta,
                fila.x + 8.0 * e,
                fila,
                14.0 * e,
                fila.ancho - col_valor - col_pct - 16.0 * e,
                pz.t.texto,
            );
            pz.texto_centrado(
                &texto_de_valor(g, c, datos),
                fila.x + fila.ancho - col_valor - col_pct,
                fila,
                14.0 * e,
                col_valor - 8.0 * e,
                pz.t.texto,
            );
            if let Some(p) = texto_de_porcentaje(g, c, datos) {
                pz.texto_centrado(
                    &p,
                    fila.x + fila.ancho - col_pct,
                    fila,
                    14.0 * e,
                    col_pct,
                    pz.t.texto,
                );
            }
            pz.p.linea(
                (fila.x, fila.y + fila.alto - 0.5),
                (fila.x + fila.ancho, fila.y + fila.alto - 0.5),
                1.0,
                con_alfa(pz.t.separador, 0.6),
            );
            pz.zona(fila, abrir(i));
        }
        cab.alto + g.categorias.len() as f32 * ALTO_RENGLON * e
    }

    /// Las filas de una categoria, con «←» para volver al grafico.
    fn lista(
        &self,
        pz: &Pz,
        zona: RectF,
        datos: &DatosDeVista,
        g: &DatosDeGrafico,
        c: &Categoria,
        scroll: f32,
    ) -> f32 {
        let e = pz.e;
        let cab = RectF {
            x: zona.x,
            y: zona.y - scroll,
            ancho: zona.ancho,
            alto: ALTO_BARRA * e,
        };
        pz.boton_icono(
            RectF {
                x: cab.x + 8.0 * e,
                y: cab.y + 4.0 * e,
                ancho: 36.0 * e,
                alto: 36.0 * e,
            },
            &mi::ARROW_BACK,
            Accion::Vista(PedidoDeVista::Interno(CERRAR)),
            true,
        );
        let titulo = con(
            pz.tx,
            "col-grupo-con-n",
            &[
                t(&con(
                    pz.tx,
                    "col-graf-barra",
                    &[t(&nombre_de(datos, g.eje.as_ref())), t(&c.etiqueta)],
                )),
                n(c.filas.len()),
            ],
        );
        pz.texto_centrado(
            &titulo,
            cab.x + 52.0 * e,
            cab,
            15.0 * e,
            cab.ancho - 64.0 * e,
            pz.t.texto,
        );
        let titulo_prop = datos.base.titulo();
        let mostrar: Vec<&Propiedad> = datos
            .vista
            .visibles
            .iter()
            .filter_map(|v| datos.base.propiedad(&v.prop))
            .filter(|p| p.borrada.is_none() && p.tipo != TipoProp::Titulo)
            .take(3)
            .collect();
        let mut y = cab.y + cab.alto;
        for id in &c.filas {
            let r = RectF {
                x: zona.x,
                y,
                ancho: zona.ancho,
                alto: ALTO_FILA * e,
            };
            y += r.alto;
            if r.y + r.alto < zona.y || r.y > zona.y + zona.alto {
                continue;
            }
            if let Some(f) = datos.filas.fila(id) {
                pintar_fila(pz, r, f, titulo_prop, &mostrar, datos);
            }
        }
        y - (zona.y - scroll)
    }
}
