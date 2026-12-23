//! **La vista Tablero** (PT6b, §9.2): `PintorDeTablero.kt` y
//! `PiezasDeMover.kt` de Android, a la manera del escritorio. El modelo es
//! el de `pindesk_bases::interfaz::grupos` (columnas, carriles, que valor
//! pone cada columna, el plan de un movimiento y el hueco bajo el raton).
//!
//! - Columnas de 300 px lado a lado (de lado con Mayus+rueda o la rueda
//!   horizontal) con su punto de color, el recuento, «+» y el menu (clic en
//!   la cabecera o boton derecho): plegar, ocultar, mover a la izquierda o
//!   a la derecha. Las plegadas son una tira con el nombre en vertical; las
//!   ocultas salen al final en «Ocultas · n» para volver a mostrarlas.
//! - Carriles (subgrupos) con su cabecera plegable y «+ Nueva fila» al pie.
//! - **Arrastrar una tarjeta con el raton** la lleva a otra columna, carril
//!   o sitio (un solo paso de deshacer): mientras se arrastra, la tarjeta va
//!   con el raton, una raya marca el hueco y la columna destino se tine.
//!   Sin arrastrar, el boton derecho de la tarjeta da «Mover a …», «Pasar al
//!   carril …», «Subir», «Bajar», «Al principio», «Al final» y «Abrir».
//! - Doble clic en la tarjeta: abrir la fila.

use std::cell::RefCell;

use pindesk_bases::consultas::GrupoResultado;
use pindesk_bases::interfaz::grupos::{self, *};
use pindesk_bases::interfaz::tabla::partir_codigo;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::Azar;
use pindesk_render::RectF;

use super::pintores::{Agarre, Arrastre, DatosDeVista, PedidoDeVista, PintorDeVista};
use super::textos::{con, n, t};
use super::{Accion, OpcionDeMenu, Pz, celdas, con_alfa};

const ANCHO_COLUMNA: f32 = 300.0;
const ANCHO_PLEGADA: f32 = 56.0;
const HUECO: f32 = 12.0;
const ALTO_CABECERA: f32 = 48.0;
const ALTO_CARRIL: f32 = 34.0;
const ALTO_NUEVA: f32 = 36.0;
const MARGEN: f32 = 16.0;

/// Una columna pintada: donde esta y lo que lleva su lista (y relativa al
/// borde de arriba de la lista, sin el desplazamiento).
struct ColumnaPintada {
    clave: String,
    x: f32,
    ancho: f32,
    piezas: Vec<ElementoVisible>,
}

#[derive(Default)]
struct Apuntes {
    tope_x: f32,
    columnas: Vec<ColumnaPintada>,
    /// El borde de arriba de las listas en pantalla y el desplazamiento.
    y_listas: f32,
    scroll: f32,
}

#[derive(Default)]
pub(super) struct PintorDeTablero {
    apuntes: RefCell<Apuntes>,
}

fn modelo(datos: &DatosDeVista, pz_vacia: &str) -> Agrupado {
    Agrupado::de(
        datos.base,
        datos.vista,
        datos.resultado,
        pz_vacia,
        true,
        &|id| datos.valores.titulo_de(id),
        None,
    )
}

/// Las propiedades que lleva la tarjeta: las visibles, sin el titulo ni la
/// de las columnas ni la de los carriles, hasta 4 (2 en tamano P).
fn de_tarjeta<'a>(datos: &DatosDeVista<'a>, m: &Agrupado) -> Vec<&'a Propiedad> {
    let max = match &datos.vista.opciones {
        OpcionesVista::Tablero {
            tamano: Tamano::P, ..
        } => 2,
        _ => 4,
    };
    let fuera = |p: &Propiedad| {
        // Un boton se pulsa en la tabla o en la pagina de la fila.
        matches!(p.tipo, TipoProp::Titulo | TipoProp::Boton)
            || m.prop_columna.as_ref().is_some_and(|c| c.id == p.id)
            || m.prop_carril.as_ref().is_some_and(|c| c.id == p.id)
    };
    datos
        .vista
        .visibles
        .iter()
        .filter_map(|c| datos.base.propiedad(&c.prop))
        .filter(|p| p.borrada.is_none() && !fuera(p))
        .take(max)
        .collect()
}

pub(super) fn hay_valor(datos: &DatosDeVista, f: &Fila, p: &Propiedad) -> bool {
    match datos.valores.valor(f, p) {
        None => false,
        Some(Valor::Texto(t)) => !t.trim().is_empty(),
        Some(Valor::Opciones(s)) => !s.is_empty(),
        Some(Valor::Personas(l)) => !l.is_empty(),
        Some(Valor::Relacion(s)) => !s.is_empty(),
        Some(Valor::Archivos(l)) => !l.is_empty(),
        Some(_) => true,
    }
}

/// Lo que mide una tarjeta (a escala 100).
fn alto_tarjeta(datos: &DatosDeVista, f: &Fila, props: &[&Propiedad]) -> f32 {
    let titulo = datos.valores.titulo(f);
    let codigo = partir_codigo(&titulo).0.is_some();
    let lineas = props.iter().filter(|p| hay_valor(datos, f, p)).count();
    20.0 + if codigo { 16.0 } else { 0.0 } + 22.0 + lineas as f32 * 24.0
}

impl PintorDeVista for PintorDeTablero {
    fn tipo(&self) -> TipoVista {
        TipoVista::Tablero
    }

    fn tope_x(&self) -> f32 {
        self.apuntes.borrow().tope_x
    }

    fn soltar(&self, a: &Arrastre, datos: &DatosDeVista) -> Option<PedidoDeVista> {
        let Agarre::Fila(fila) = &a.agarre else {
            return None;
        };
        let m = modelo(datos, "");
        let destino = self.destino(a, fila, &m)?;
        let de = m.lugar_de(fila, None)?;
        plan(&m, datos, fila, &de, &destino)
    }

    fn pintar(&self, pz: &Pz, zona: RectF, datos: &DatosDeVista, scroll: f32) -> f32 {
        let e = pz.e;
        let vacia = pz.tx.t("col-tb-sin-valor");
        let m = modelo(datos, &vacia);
        if m.prop_columna.is_none() {
            pz.p.texto_ajustado(
                &pz.tx.t("col-tb-sin-agrupar"),
                zona.x + MARGEN * e,
                zona.y + 16.0 * e,
                14.0 * e,
                zona.ancho - 2.0 * MARGEN * e,
                pz.t.apagado,
            );
            self.apuntes.borrow_mut().columnas.clear();
            return 0.0;
        }
        let props = de_tarjeta(datos, &m);
        let visibles = m.visibles();
        // Lo ancho de todo, para el tope de lado.
        let mut total = MARGEN;
        for c in &visibles {
            total += if c.plegada {
                ANCHO_PLEGADA
            } else {
                ANCHO_COLUMNA
            } + HUECO;
        }
        let ocultas = m.ocultas();
        if !ocultas.is_empty() {
            total += 160.0;
        }
        let tope_x = (total * e - zona.ancho).max(0.0);
        let sx = datos.scroll_x.clamp(0.0, tope_x);
        let y_listas = zona.y + ALTO_CABECERA * e;
        let arrastrada = match datos.arrastre {
            Some(Arrastre {
                agarre: Agarre::Fila(f),
                activo: true,
                ..
            }) => Some(f),
            _ => None,
        };
        let destino = arrastrada.and_then(|f| self.destino(datos.arrastre.expect("hay"), f, &m));
        let mut pintadas = Vec::new();
        let mut alto_max: f32 = 0.0;
        let mut x = zona.x + MARGEN * e - sx;
        for (i, c) in visibles.iter().enumerate() {
            let ancho = if c.plegada {
                ANCHO_PLEGADA
            } else {
                ANCHO_COLUMNA
            } * e;
            let r = RectF {
                x,
                y: zona.y,
                ancho,
                alto: zona.alto,
            };
            x += ancho + HUECO * e;
            if r.x > zona.x + zona.ancho || r.x + r.ancho < zona.x {
                // Fuera de la vista: no se pinta, pero su sitio cuenta.
                pintadas.push(ColumnaPintada {
                    clave: c.clave.clone(),
                    x: r.x,
                    ancho: r.ancho,
                    piezas: Vec::new(),
                });
                continue;
            }
            if c.plegada {
                self.pintar_plegada(pz, r, c, &m, datos);
                pintadas.push(ColumnaPintada {
                    clave: c.clave.clone(),
                    x: r.x,
                    ancho: r.ancho,
                    piezas: Vec::new(),
                });
                continue;
            }
            let es_destino = destino.as_ref().is_some_and(|d| d.columna == c.clave);
            let (piezas, alto) = self.pintar_columna(
                pz,
                r,
                c,
                i,
                &visibles,
                &m,
                &props,
                datos,
                scroll,
                y_listas,
                destino.as_ref().filter(|_| es_destino),
                arrastrada,
            );
            alto_max = alto_max.max(alto);
            pintadas.push(ColumnaPintada {
                clave: c.clave.clone(),
                x: r.x,
                ancho: r.ancho,
                piezas,
            });
        }
        if !ocultas.is_empty() {
            let texto = con(pz.tx, "col-tb-ocultas", &[n(ocultas.len())]);
            let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 24.0 * e;
            let b = RectF {
                x,
                y: zona.y + 8.0 * e,
                ancho: w,
                alto: 32.0 * e,
            };
            let menu: Vec<OpcionDeMenu> = ocultas
                .iter()
                .map(|c| {
                    let mut l = columnas_ocultas(datos.vista);
                    l.remove(&c.clave);
                    OpcionDeMenu {
                        texto: con(pz.tx, "col-tb-mostrar-columna", &[t(&c.etiqueta)]),
                        marcada: false,
                        accion: cambiar(grupos::con_ocultas(datos.vista, &l)),
                    }
                })
                .collect();
            pz.boton(b, None, &texto, Accion::Menu(menu), super::Estilo::Normal);
        }
        // La tarjeta que se arrastra, con el raton.
        if let (Some(f), Some(a)) = (arrastrada, datos.arrastre)
            && let Some(fila) = datos.filas.fila(f)
        {
            let alto = alto_tarjeta(datos, fila, &props) * e;
            let r = RectF {
                x: a.punto.0 - 40.0 * e,
                y: a.punto.1 - 16.0 * e,
                ancho: (ANCHO_COLUMNA - 16.0) * e,
                alto,
            };
            pz.p.rellenar_redondeado(
                RectF {
                    x: r.x + 3.0 * e,
                    y: r.y + 4.0 * e,
                    ..r
                },
                10.0 * e,
                con_alfa(pindesk_render::Color::NEGRO, 0.18),
            );
            self.pintar_tarjeta(pz, r, fila, &props, datos, true, false);
        }
        let mut a = self.apuntes.borrow_mut();
        a.tope_x = tope_x;
        a.columnas = pintadas;
        a.y_listas = y_listas;
        a.scroll = scroll;
        ALTO_CABECERA * e + alto_max
    }
}

pub(super) fn cambiar(v: Vista) -> Accion {
    Accion::Vista(PedidoDeVista::CambiarVista(Box::new(v)))
}

/// El plan de llevar `fila` de `de` a `a`, como pedido.
pub(super) fn plan(
    m: &Agrupado,
    datos: &DatosDeVista,
    fila: &IdFila,
    de: &Lugar,
    a: &Lugar,
) -> Option<PedidoDeVista> {
    let f = datos.filas.fila(fila)?;
    let mut azar = Azar::new(super::reloj_ms() as u64);
    let p = planear(m, datos.vista, f, de, a, &mut azar)?;
    Some(PedidoDeVista::MoverFila {
        fila: fila.clone(),
        valores: p.valores,
        ordenes: p.ordenes.into_iter().map(|(f, o)| (f, Some(o))).collect(),
    })
}

impl PintorDeTablero {
    /// El hueco bajo el raton de un arrastre (con lo apuntado al pintar).
    fn destino(&self, a: &Arrastre, fila: &IdFila, m: &Agrupado) -> Option<Lugar> {
        let ap = self.apuntes.borrow();
        let (x, y) = a.punto;
        let col = ap
            .columnas
            .iter()
            .find(|c| x >= c.x && x <= c.x + c.ancho)
            .or_else(|| {
                // Entre dos columnas o fuera: la mas cercana.
                ap.columnas.iter().min_by(|p, q| {
                    let dp = (p.x + p.ancho / 2.0 - x).abs();
                    let dq = (q.x + q.ancho / 2.0 - x).abs();
                    dp.total_cmp(&dq)
                })
            })?;
        let y_lista = y - ap.y_listas + ap.scroll;
        destino_en_lista(&col.piezas, y_lista, fila, m, Some(&col.clave))
    }

    #[allow(clippy::too_many_arguments)]
    fn pintar_columna(
        &self,
        pz: &Pz,
        r: RectF,
        c: &Columna,
        i: usize,
        visibles: &[&Columna],
        m: &Agrupado,
        props: &[&Propiedad],
        datos: &DatosDeVista,
        scroll: f32,
        y_listas: f32,
        destino: Option<&Lugar>,
        arrastrada: Option<&IdFila>,
    ) -> (Vec<ElementoVisible>, f32) {
        let e = pz.e;
        let fondo = if destino.is_some() {
            con_alfa(pz.t.enviar, 0.10)
        } else {
            con_alfa(pz.t.buscador, 0.6)
        };
        pz.p.rellenar_redondeado(r, 12.0 * e, fondo);
        // La lista (recortada bajo la cabecera).
        let lista = RectF {
            x: r.x,
            y: y_listas,
            ancho: r.ancho,
            alto: (r.y + r.alto - y_listas).max(0.0),
        };
        let mut piezas = Vec::new();
        let mut y = 0.0f32;
        let dentro = RectF {
            x: r.x + 8.0 * e,
            ancho: r.ancho - 16.0 * e,
            ..r
        };
        pz.p.con_recorte(lista, |_| {
            for l in &c.carriles {
                let plegado = m.con_carriles() && m.carriles_plegados.contains(&l.clave);
                if m.con_carriles() {
                    let alto = ALTO_CARRIL * e;
                    let cr = RectF {
                        x: dentro.x,
                        y: lista.y + y - scroll,
                        ancho: dentro.ancho,
                        alto,
                    };
                    self.pintar_carril(pz, cr, l, plegado, m, datos);
                    piezas.push(ElementoVisible {
                        pieza: Pieza::Cabecera(c.clave.clone(), l.clave.clone()),
                        inicio: y,
                        alto,
                    });
                    y += alto;
                    if plegado {
                        continue;
                    }
                }
                for (k, f) in l.filas.iter().enumerate() {
                    let Some(fila) = datos.filas.fila(f) else {
                        continue;
                    };
                    let alto = alto_tarjeta(datos, fila, props) * e;
                    let tr = RectF {
                        x: dentro.x,
                        y: lista.y + y - scroll + 4.0 * e,
                        ancho: dentro.ancho,
                        alto,
                    };
                    // La raya del hueco, delante de esta tarjeta.
                    if let Some(d) = destino
                        && d.carril == l.clave
                    {
                        let sin: Vec<&IdFila> =
                            l.filas.iter().filter(|x| Some(*x) != arrastrada).collect();
                        if sin.get(d.indice) == Some(&f) {
                            raya(pz, dentro.x, tr.y - 3.0 * e, dentro.ancho);
                        }
                    }
                    let _ = k;
                    if tr.y + tr.alto >= lista.y && tr.y <= lista.y + lista.alto {
                        let levantada = arrastrada == Some(f);
                        self.pintar_tarjeta(pz, tr, fila, props, datos, false, levantada);
                        let doble = PedidoDeVista::Fila(f.clone());
                        let pedido = if datos.seleccionando || datos.solo_lectura {
                            doble
                        } else {
                            PedidoDeVista::Agarrar(Agarre::Fila(f.clone()), Box::new(Some(doble)))
                        };
                        pz.zona(tr, Accion::Vista(pedido));
                        pz.zona_derecha(tr, || {
                            Accion::Menu(menu_de_tarjeta(pz, f, c, l, m, datos))
                        });
                    }
                    let total = alto + 8.0 * e;
                    piezas.push(ElementoVisible {
                        pieza: Pieza::Tarjeta(c.clave.clone(), l.clave.clone(), f.clone()),
                        inicio: y,
                        alto: total,
                    });
                    y += total;
                }
                // La raya al final del carril.
                if let Some(d) = destino
                    && d.carril == l.clave
                    && d.indice >= l.filas.iter().filter(|x| Some(*x) != arrastrada).count()
                {
                    raya(pz, dentro.x, lista.y + y - scroll, dentro.ancho);
                }
                let alto = ALTO_NUEVA * e;
                if !datos.solo_lectura && !c.es_otros() {
                    let nr = RectF {
                        x: dentro.x,
                        y: lista.y + y - scroll,
                        ancho: dentro.ancho,
                        alto,
                    };
                    if pz.sobre(nr) {
                        pz.p.rellenar_redondeado(nr, 8.0 * e, pz.t.fila_sobre);
                    }
                    pz.texto_centrado(
                        &format!("+  {}", pz.tx.t("col-nueva-fila")),
                        nr.x + 8.0 * e,
                        nr,
                        13.0 * e,
                        nr.ancho - 16.0 * e,
                        pz.t.apagado,
                    );
                    pz.zona(
                        nr,
                        Accion::Vista(PedidoDeVista::CrearFila(valores_de_sitio(
                            m, &c.clave, &l.clave,
                        ))),
                    );
                }
                piezas.push(ElementoVisible {
                    pieza: Pieza::Nueva(c.clave.clone(), l.clave.clone()),
                    inicio: y,
                    alto,
                });
                y += alto;
            }
        });
        self.pintar_cabecera(pz, r, c, i, visibles, m, datos);
        (piezas, y + 16.0 * e)
    }

    #[allow(clippy::too_many_arguments)]
    fn pintar_cabecera(
        &self,
        pz: &Pz,
        r: RectF,
        c: &Columna,
        i: usize,
        visibles: &[&Columna],
        m: &Agrupado,
        datos: &DatosDeVista,
    ) {
        let e = pz.e;
        let cab = RectF {
            alto: ALTO_CABECERA * e,
            ..r
        };
        let mut x = cab.x + 14.0 * e;
        if let Some(o) = &c.opcion {
            let (fondo, _) = super::textos::colores_de_opcion(o.color, pz.noche);
            pz.p.circulo((x + 5.0 * e, cab.y + cab.alto / 2.0), 5.0 * e, fondo);
            x += 16.0 * e;
        }
        let nombre = c.etiqueta.clone();
        let cuenta = c.total().to_string();
        let wc = pz.p.medir_texto(&cuenta, 12.0 * e).0;
        let botones = if datos.solo_lectura { 32.0 } else { 64.0 } * e;
        let ancho = (cab.x + cab.ancho - x - wc - botones - 16.0 * e).max(0.0);
        pz.texto_centrado(&nombre, x, cab, 14.0 * e, ancho, pz.t.texto);
        let wn = pz.p.medir_texto(&nombre, 14.0 * e).0.min(ancho);
        pz.texto_centrado(&cuenta, x + wn + 8.0 * e, cab, 12.0 * e, wc, pz.t.apagado);
        let menu = menu_de_columna(pz, c, i, visibles, m, datos);
        let mut bx = cab.x + cab.ancho - 36.0 * e;
        let b = RectF {
            x: bx,
            y: cab.y + 8.0 * e,
            ancho: 32.0 * e,
            alto: 32.0 * e,
        };
        pz.boton_icono(b, &super::mi::MORE_VERT, Accion::Menu(menu.clone()), true);
        if !datos.solo_lectura && !c.es_otros() {
            bx -= 34.0 * e;
            let b = RectF { x: bx, ..b };
            let carril = c
                .carriles
                .first()
                .map_or(GrupoResultado::SIN_GRUPO, |l| l.clave.as_str());
            pz.boton_icono(
                b,
                &super::mi::ADD,
                Accion::Vista(PedidoDeVista::CrearFila(valores_de_sitio(
                    m, &c.clave, carril,
                ))),
                true,
            );
        }
        pz.zona_derecha(cab, || Accion::Menu(menu));
    }

    fn pintar_plegada(&self, pz: &Pz, r: RectF, c: &Columna, m: &Agrupado, datos: &DatosDeVista) {
        let e = pz.e;
        let sobre = pz.sobre(r);
        pz.p.rellenar_redondeado(
            r,
            12.0 * e,
            if sobre {
                pz.t.fila_sobre
            } else {
                con_alfa(pz.t.buscador, 0.6)
            },
        );
        let cuenta = c.total().to_string();
        let (wc, _) = pz.p.medir_texto(&cuenta, 12.0 * e);
        pz.p.texto(
            &cuenta,
            r.x + (r.ancho - wc) / 2.0,
            r.y + 14.0 * e,
            12.0 * e,
            pz.t.apagado,
        );
        // El nombre en vertical.
        let centro = (r.x + r.ancho / 2.0, r.y + 48.0 * e);
        let tam = 14.0 * e;
        pz.p.con_giro((0.0, 0.0), centro, 1, false, false, |p| {
            p.texto_linea(
                &c.etiqueta,
                centro.0,
                centro.1 - tam * 0.7,
                tam,
                400.0 * e,
                pz.t.texto,
            );
        });
        let mut v = grupos::agrupacion_de(datos.vista);
        if let Some(a) = v.as_mut() {
            a.plegados.remove(&c.clave);
        }
        let _ = m;
        pz.zona(
            r,
            cambiar(con_agrupacion(
                datos.vista,
                v,
                subagrupacion_de(datos.vista),
            )),
        );
    }

    fn pintar_carril(
        &self,
        pz: &Pz,
        r: RectF,
        l: &Carril,
        plegado: bool,
        m: &Agrupado,
        datos: &DatosDeVista,
    ) {
        let e = pz.e;
        if pz.sobre(r) {
            pz.p.rellenar_redondeado(r, 8.0 * e, pz.t.fila_sobre);
        }
        let lado = 16.0 * e;
        pz.p.icono(
            if plegado {
                &super::mi::CHEVRON_RIGHT
            } else {
                &super::mi::KEYBOARD_ARROW_DOWN
            },
            RectF {
                x: r.x + 4.0 * e,
                y: r.y + (r.alto - lado) / 2.0,
                ancho: lado,
                alto: lado,
            },
            pz.t.apagado,
        );
        let etiqueta = if l.clave == GrupoResultado::CLAVE_VACIO {
            pz.tx.t("col-tb-sin-valor")
        } else {
            m.etiqueta_de_carril(&l.clave).to_string()
        };
        let texto = con(pz.tx, "col-grupo-con-n", &[t(&etiqueta), n(l.filas.len())]);
        pz.texto_centrado(
            &texto,
            r.x + 24.0 * e,
            r,
            12.0 * e,
            r.ancho - 28.0 * e,
            pz.t.apagado,
        );
        // Se pliegan a la vez en todas las columnas.
        let mut s = subagrupacion_de(datos.vista);
        if let Some(s) = s.as_mut() {
            if plegado {
                s.plegados.remove(&l.clave);
            } else {
                s.plegados.insert(l.clave.clone());
            }
        }
        pz.zona(
            r,
            cambiar(con_agrupacion(datos.vista, agrupacion_de(datos.vista), s)),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn pintar_tarjeta(
        &self,
        pz: &Pz,
        r: RectF,
        f: &Fila,
        props: &[&Propiedad],
        datos: &DatosDeVista,
        volando: bool,
        levantada: bool,
    ) {
        let e = pz.e;
        let elegida = datos.seleccion.contains(&f.id);
        let enfocada = datos.enfocada == Some(&f.id);
        let fondo = if elegida {
            pz.t.fila_elegida
        } else if (pz.sobre(r) || enfocada) && !volando {
            pz.t.fila_sobre
        } else {
            pz.t.lista
        };
        let alfa = if levantada { 0.35 } else { 1.0 };
        pz.p.rellenar_redondeado(r, 10.0 * e, con_alfa(fondo, alfa));
        pz.p.trazar_redondeado(r, 10.0 * e, 1.0, con_alfa(pz.t.separador, alfa));
        if levantada {
            return;
        }
        let (texto_c, _) = if elegida {
            (pz.t.texto_elegido, pz.t.texto_elegido)
        } else {
            (pz.t.texto, pz.t.apagado)
        };
        let x = r.x + 12.0 * e;
        let ancho = r.ancho - 24.0 * e - if datos.seleccionando { 24.0 * e } else { 0.0 };
        let mut y = r.y + 10.0 * e;
        let titulo = datos.valores.titulo(f);
        let (codigo, resto) = partir_codigo(&titulo);
        if let Some(c) = codigo {
            pz.p.texto_linea(&c, x, y, 11.0 * e, ancho, pz.t.enviar);
            y += 16.0 * e;
        }
        pz.p.texto_linea(&resto, x, y, 14.0 * e, ancho, texto_c);
        y += 22.0 * e;
        for p in props {
            if !hay_valor(datos, f, p) {
                continue;
            }
            let lado = 14.0 * e;
            pz.p.icono(
                celdas::icono_de_tipo(p.tipo),
                RectF {
                    x,
                    y: y + 3.0 * e,
                    ancho: lado,
                    alto: lado,
                },
                pz.t.apagado,
            );
            let cr = RectF {
                x: x + lado + 6.0 * e,
                y,
                ancho: ancho - lado - 6.0 * e,
                alto: 20.0 * e,
            };
            celdas::pintar(pz, cr, p, f, datos, elegida);
            y += 24.0 * e;
        }
        if datos.seleccionando {
            let lado = 20.0 * e;
            let icono = if elegida {
                &super::mi::CHECK_BOX
            } else {
                &super::mi::CHECK_BOX_OUTLINE_BLANK
            };
            pz.p.icono(
                icono,
                RectF {
                    x: r.x + r.ancho - lado - 10.0 * e,
                    y: r.y + 10.0 * e,
                    ancho: lado,
                    alto: lado,
                },
                texto_c,
            );
        }
    }
}

/// La raya que marca el hueco al arrastrar.
pub(super) fn raya(pz: &Pz, x: f32, y: f32, ancho: f32) {
    let e = pz.e;
    pz.p.rellenar_redondeado(
        RectF {
            x,
            y: y - 1.5 * e,
            ancho,
            alto: 3.0 * e,
        },
        1.5 * e,
        pz.t.enviar,
    );
}

/// El menu de una columna: plegar, ocultar, moverla.
fn menu_de_columna(
    pz: &Pz,
    c: &Columna,
    i: usize,
    visibles: &[&Columna],
    m: &Agrupado,
    datos: &DatosDeVista,
) -> Vec<OpcionDeMenu> {
    let v = datos.vista;
    let mut l = Vec::new();
    if let Some(mut a) = agrupacion_de(v) {
        a.plegados.insert(c.clave.clone());
        l.push(OpcionDeMenu {
            texto: pz.tx.t("col-tb-plegar-columna"),
            marcada: false,
            accion: cambiar(con_agrupacion(v, Some(a), subagrupacion_de(v))),
        });
    }
    let mut ocultas = columnas_ocultas(v);
    ocultas.insert(c.clave.clone());
    l.push(OpcionDeMenu {
        texto: pz.tx.t("col-tb-ocultar-columna"),
        marcada: false,
        accion: cambiar(grupos::con_ocultas(v, &ocultas)),
    });
    // Mover: el orden de todas las columnas, con esta cambiada de sitio.
    let mover = |delta: i32| -> Option<Accion> {
        let j = i as i32 + delta;
        if j < 0 || j as usize >= visibles.len() {
            return None;
        }
        let mut orden: Vec<String> = m.columnas.iter().map(|x| x.clave.clone()).collect();
        let a = orden.iter().position(|x| *x == c.clave)?;
        let b = orden
            .iter()
            .position(|x| *x == visibles[j as usize].clave)?;
        orden.swap(a, b);
        orden.retain(|x| x != GrupoResultado::CLAVE_VACIO);
        let mut ag = agrupacion_de(v)?;
        ag.orden_manual = orden;
        Some(cambiar(con_agrupacion(v, Some(ag), subagrupacion_de(v))))
    };
    if let Some(a) = mover(-1) {
        l.push(OpcionDeMenu {
            texto: pz.tx.t("col-tb-mover-izquierda"),
            marcada: false,
            accion: a,
        });
    }
    if let Some(a) = mover(1) {
        l.push(OpcionDeMenu {
            texto: pz.tx.t("col-tb-mover-derecha"),
            marcada: false,
            accion: a,
        });
    }
    l
}

/// **«Mover sin arrastrar»** (el boton derecho de una tarjeta): abrir,
/// elegir, a otra columna, a otro carril, subir, bajar, al principio o al
/// final.
pub(super) fn menu_de_tarjeta(
    pz: &Pz,
    f: &IdFila,
    c: &Columna,
    l: &Carril,
    m: &Agrupado,
    datos: &DatosDeVista,
) -> Vec<OpcionDeMenu> {
    let mut r = Vec::new();
    r.push(OpcionDeMenu {
        texto: pz.tx.t("col-accion-abrir"),
        marcada: false,
        accion: Accion::Vista(PedidoDeVista::Abrir(f.clone())),
    });
    let elegida = datos.seleccion.contains(f);
    r.push(OpcionDeMenu {
        texto: pz.tx.t(if elegida {
            "col-accion-deseleccionar"
        } else {
            "col-accion-seleccionar"
        }),
        marcada: elegida,
        accion: Accion::Vista(PedidoDeVista::Alternar(f.clone())),
    });
    if datos.solo_lectura {
        return r;
    }
    let Some(de) = m.lugar_de(f, Some(&c.clave)) else {
        return r;
    };
    let mut mover = |texto: String, a: Lugar| {
        if let Some(p) = plan(m, datos, f, &de, &a) {
            r.push(OpcionDeMenu {
                texto,
                marcada: false,
                accion: Accion::Vista(p),
            });
        }
    };
    if m.columnas_movibles {
        for o in m.visibles() {
            if o.clave == c.clave || o.es_otros() {
                continue;
            }
            let carril = if o.carril(&l.clave).is_some() {
                l.clave.clone()
            } else {
                o.carriles
                    .first()
                    .map_or(String::new(), |x| x.clave.clone())
            };
            let etiqueta = o.etiqueta.clone();
            let n = m.lista(&o.clave, &carril).len();
            mover(
                con(pz.tx, "col-mover-a-grupo", &[t(&etiqueta)]),
                Lugar::new(&o.clave, &carril, n),
            );
        }
    }
    if m.carriles_movibles {
        for (k, e) in &m.carriles {
            if *k == l.clave || c.carril(k).is_none() {
                continue;
            }
            let n = m.lista(&c.clave, k).len();
            mover(
                con(pz.tx, "col-tb-mover-carril", &[t(e)]),
                Lugar::new(&c.clave, k, n),
            );
        }
    }
    if m.a_mano {
        let total = l.filas.len();
        if de.indice > 0 {
            mover(
                pz.tx.t("col-tb-al-principio"),
                Lugar {
                    indice: 0,
                    ..de.clone()
                },
            );
            mover(
                pz.tx.t("col-subir"),
                Lugar {
                    indice: de.indice - 1,
                    ..de.clone()
                },
            );
        }
        if de.indice + 1 < total {
            mover(
                pz.tx.t("col-bajar"),
                Lugar {
                    indice: de.indice + 1,
                    ..de.clone()
                },
            );
            mover(
                pz.tx.t("col-tb-al-final"),
                Lugar {
                    indice: total - 1,
                    ..de.clone()
                },
            );
        }
    }
    r
}
