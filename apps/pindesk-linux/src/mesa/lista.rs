//! **La vista Lista** (PT6b, §9.3): `PintorDeLista.kt` de Android a la
//! manera del escritorio (sustituye a la lista minima de PT5). Una fila por
//! elemento, el codigo y el titulo a la izquierda y hasta `mostrar` (3)
//! propiedades visibles a la derecha; grupos y subgrupos plegables con su
//! recuento y «+ Nueva fila» en cada grupo (rellena lo que fija el grupo).
//! El orden a mano se cambia arrastrando la fila con el raton (como en el
//! tablero, un solo paso de deshacer) o con el boton derecho («Mover a …»,
//! «Subir», «Bajar»…). El modelo es el de `interfaz::grupos`.

use std::cell::RefCell;

use pindesk_bases::consultas::GrupoResultado;
use pindesk_bases::interfaz::grupos::*;
use pindesk_bases::interfaz::tabla::partir_codigo;
use pindesk_bases::modelo::*;
use pindesk_render::RectF;

use super::pintores::{Agarre, Arrastre, DatosDeVista, PedidoDeVista, PintorDeVista};
use super::tablero::{cambiar, hay_valor, menu_de_tarjeta, plan, raya};
use super::{Accion, Pz, celdas, con_alfa, mi};

const ALTO_GRUPO: f32 = 44.0;
const ALTO_SUBGRUPO: f32 = 36.0;
const ALTO_FILA: f32 = 56.0;
const ALTO_NUEVA: f32 = 40.0;
const ANCHO_VALOR: f32 = 150.0;

#[derive(Default)]
struct Apuntes {
    piezas: Vec<ElementoVisible>,
    /// El borde de arriba de la lista en pantalla y el desplazamiento.
    y0: f32,
    scroll: f32,
}

#[derive(Default)]
pub(super) struct PintorDeLista {
    apuntes: RefCell<Apuntes>,
}

fn modelo(datos: &DatosDeVista, vacia: &str) -> Agrupado {
    Agrupado::de(
        datos.base,
        datos.vista,
        datos.resultado,
        vacia,
        false,
        &|id| datos.valores.titulo_de(id),
        None,
    )
}

/// Las propiedades de la derecha: las visibles, sin el titulo ni las de los
/// grupos, hasta `mostrar`.
fn a_mostrar<'a>(datos: &DatosDeVista<'a>, m: &Agrupado) -> Vec<&'a Propiedad> {
    let max = match &datos.vista.opciones {
        OpcionesVista::Lista { mostrar } => (*mostrar).clamp(0, 6) as usize,
        _ => 3,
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

impl PintorDeVista for PintorDeLista {
    fn tipo(&self) -> TipoVista {
        TipoVista::Lista
    }

    fn soltar(&self, a: &Arrastre, datos: &DatosDeVista) -> Option<PedidoDeVista> {
        let Agarre::Fila(fila) = &a.agarre else {
            return None;
        };
        let m = modelo(datos, "");
        let destino = self.destino(a, fila, &m)?;
        let de = m.lugar_de(fila, None)?;
        if destino == de {
            return None;
        }
        plan(&m, datos, fila, &de, &destino)
    }

    fn pintar(&self, pz: &Pz, zona: RectF, datos: &DatosDeVista, scroll: f32) -> f32 {
        let e = pz.e;
        let vacia = pz.tx.t("col-tb-sin-valor");
        let m = modelo(datos, &vacia);
        let props = a_mostrar(datos, &m);
        let agrupada = m.prop_columna.is_some();
        let arrastrada = datos
            .arrastre
            .filter(|a| a.activo)
            .and_then(|a| match &a.agarre {
                Agarre::Fila(f) => Some(f),
                _ => None,
            });
        let destino = match (arrastrada, datos.arrastre) {
            (Some(f), Some(a)) => self.destino(a, f, &m),
            _ => None,
        };
        let movible =
            !datos.solo_lectura && !datos.seleccionando && (m.a_mano || m.columnas_movibles);
        let mut piezas = Vec::new();
        let mut y = 0.0f32;
        let y0 = zona.y;
        let en_pantalla = |r: &RectF| r.y + r.alto >= zona.y && r.y <= zona.y + zona.alto;
        for c in &m.columnas {
            if agrupada {
                let r = RectF {
                    x: zona.x,
                    y: y0 + y - scroll,
                    ancho: zona.ancho,
                    alto: ALTO_GRUPO * e,
                };
                if en_pantalla(&r) {
                    self.cabecera(pz, r, c, None, &m, datos, c.plegada);
                }
                piezas.push(ElementoVisible {
                    pieza: Pieza::Grupo(c.clave.clone()),
                    inicio: y,
                    alto: r.alto,
                });
                y += r.alto;
                if c.plegada {
                    continue;
                }
            }
            for l in &c.carriles {
                let plegado = m.con_carriles() && m.carriles_plegados.contains(&l.clave);
                if m.con_carriles() {
                    let r = RectF {
                        x: zona.x,
                        y: y0 + y - scroll,
                        ancho: zona.ancho,
                        alto: ALTO_SUBGRUPO * e,
                    };
                    if en_pantalla(&r) {
                        self.cabecera(pz, r, c, Some(l), &m, datos, plegado);
                    }
                    piezas.push(ElementoVisible {
                        pieza: Pieza::Cabecera(c.clave.clone(), l.clave.clone()),
                        inicio: y,
                        alto: r.alto,
                    });
                    y += r.alto;
                }
                if !plegado {
                    let sin: Vec<&IdFila> =
                        l.filas.iter().filter(|x| Some(*x) != arrastrada).collect();
                    for f in &l.filas {
                        let r = RectF {
                            x: zona.x,
                            y: y0 + y - scroll,
                            ancho: zona.ancho,
                            alto: ALTO_FILA * e,
                        };
                        if let Some(d) = &destino
                            && d.columna == c.clave
                            && d.carril == l.clave
                            && sin.get(d.indice) == Some(&f)
                        {
                            raya(pz, r.x + 12.0 * e, r.y, r.ancho - 24.0 * e);
                        }
                        if en_pantalla(&r)
                            && let Some(fila) = datos.filas.fila(f)
                        {
                            let levantada = arrastrada == Some(f);
                            self.fila(pz, r, fila, &props, datos, movible, levantada);
                            let clic = PedidoDeVista::Fila(f.clone());
                            let pedido = if movible {
                                PedidoDeVista::Agarrar(
                                    Agarre::Fila(f.clone()),
                                    Box::new(Some(clic)),
                                )
                            } else {
                                clic
                            };
                            pz.zona(r, Accion::Vista(pedido));
                            pz.zona_derecha(r, || {
                                Accion::Menu(menu_de_tarjeta(pz, f, c, l, &m, datos))
                            });
                        }
                        piezas.push(ElementoVisible {
                            pieza: Pieza::Tarjeta(c.clave.clone(), l.clave.clone(), f.clone()),
                            inicio: y,
                            alto: r.alto,
                        });
                        y += r.alto;
                    }
                    if let Some(d) = &destino
                        && d.columna == c.clave
                        && d.carril == l.clave
                        && d.indice >= sin.len()
                    {
                        raya(
                            pz,
                            zona.x + 12.0 * e,
                            y0 + y - scroll,
                            zona.ancho - 24.0 * e,
                        );
                    }
                }
                let crear = agrupada
                    && !plegado
                    && !datos.solo_lectura
                    && !c.es_otros()
                    && (m.columnas_movibles || c.es_vacia());
                let alto = if crear { ALTO_NUEVA } else { 8.0 } * e;
                if crear {
                    let r = RectF {
                        x: zona.x,
                        y: y0 + y - scroll,
                        ancho: zona.ancho,
                        alto,
                    };
                    if en_pantalla(&r) {
                        self.nueva(pz, r, &m, &c.clave, &l.clave);
                    }
                }
                piezas.push(ElementoVisible {
                    pieza: Pieza::Nueva(c.clave.clone(), l.clave.clone()),
                    inicio: y,
                    alto,
                });
                y += alto;
            }
        }
        // La fila que se arrastra, con el raton.
        if let (Some(f), Some(a)) = (arrastrada, datos.arrastre)
            && let Some(fila) = datos.filas.fila(f)
        {
            let r = RectF {
                x: zona.x + 8.0 * e,
                y: a.punto.1 - ALTO_FILA * e / 2.0,
                ancho: zona.ancho - 16.0 * e,
                alto: ALTO_FILA * e,
            };
            pz.p.rellenar_redondeado(
                RectF {
                    x: r.x + 3.0 * e,
                    y: r.y + 4.0 * e,
                    ..r
                },
                12.0 * e,
                con_alfa(pindesk_render::Color::NEGRO, 0.18),
            );
            pz.p.rellenar_redondeado(r, 12.0 * e, pz.t.lista);
            self.fila(pz, r, fila, &props, datos, true, false);
        }
        let mut ap = self.apuntes.borrow_mut();
        ap.piezas = piezas;
        ap.y0 = y0;
        ap.scroll = scroll;
        y + 24.0 * e
    }
}

impl PintorDeLista {
    /// El hueco bajo el raton de un arrastre (con lo apuntado al pintar).
    fn destino(&self, a: &Arrastre, fila: &IdFila, m: &Agrupado) -> Option<Lugar> {
        let ap = self.apuntes.borrow();
        let y = a.punto.1 - ap.y0 + ap.scroll;
        destino_en_lista(&ap.piezas, y, fila, m, None)
    }

    /// La cabecera de un grupo (`l` nada) o de un subgrupo: plegable, con su
    /// ficha de color y su recuento.
    #[allow(clippy::too_many_arguments)]
    fn cabecera(
        &self,
        pz: &Pz,
        r: RectF,
        c: &Columna,
        l: Option<&Carril>,
        m: &Agrupado,
        datos: &DatosDeVista,
        plegado: bool,
    ) {
        let e = pz.e;
        let fondo = if pz.sobre(r) {
            pz.t.fila_sobre
        } else if l.is_none() {
            pz.t.buscador
        } else {
            con_alfa(pz.t.buscador, 0.5)
        };
        pz.p.rellenar(r, fondo);
        let x0 = r.x + if l.is_none() { 12.0 } else { 32.0 } * e;
        let lado = 20.0 * e;
        pz.p.icono(
            if plegado {
                &mi::CHEVRON_RIGHT
            } else {
                &mi::KEYBOARD_ARROW_DOWN
            },
            RectF {
                x: x0,
                y: r.y + (r.alto - lado) / 2.0,
                ancho: lado,
                alto: lado,
            },
            pz.t.apagado,
        );
        let (clave, etiqueta, cuantas) = match l {
            None => (&c.clave, c.etiqueta.clone(), c.total()),
            Some(l) => (
                &l.clave,
                m.etiqueta_de_carril(&l.clave).to_string(),
                l.filas.len(),
            ),
        };
        let etiqueta = if etiqueta.is_empty() || *clave == GrupoResultado::CLAVE_VACIO {
            pz.tx.t("col-tb-sin-valor")
        } else {
            etiqueta
        };
        let opcion = match l {
            None => c.opcion.clone(),
            Some(l) => m
                .prop_carril
                .as_ref()
                .and_then(|p| p.opciones())
                .and_then(|o| o.opcion(&IdOpcion::new(l.clave.clone())))
                .cloned(),
        };
        let x = x0 + lado + 8.0 * e;
        let resto = r.x + r.ancho - x - 60.0 * e;
        let fin = match opcion {
            Some(o) => pz.ficha(
                &etiqueta,
                o.color,
                x,
                r.y + (r.alto - 22.0 * e) / 2.0,
                resto,
            ),
            None => {
                let w = pz.p.medir_texto(&etiqueta, 14.0 * e).0.min(resto);
                pz.texto_centrado(&etiqueta, x, r, 14.0 * e, w, pz.t.texto);
                x + w
            }
        };
        pz.texto_centrado(
            &format!("· {cuantas}"),
            fin + 8.0 * e,
            r,
            13.0 * e,
            60.0 * e,
            pz.t.apagado,
        );
        if datos.solo_lectura {
            return;
        }
        let v = datos.vista;
        let accion = match l {
            None => agrupacion_de(v).map(|mut a| {
                if plegado {
                    a.plegados.remove(&c.clave);
                } else {
                    a.plegados.insert(c.clave.clone());
                }
                cambiar(con_agrupacion(v, Some(a), subagrupacion_de(v)))
            }),
            Some(l) => subagrupacion_de(v).map(|mut s| {
                if plegado {
                    s.plegados.remove(&l.clave);
                } else {
                    s.plegados.insert(l.clave.clone());
                }
                cambiar(con_agrupacion(v, agrupacion_de(v), Some(s)))
            }),
        };
        if let Some(a) = accion {
            pz.zona(r, a);
        }
    }

    fn nueva(&self, pz: &Pz, r: RectF, m: &Agrupado, columna: &str, carril: &str) {
        let e = pz.e;
        if pz.sobre(r) {
            pz.p.rellenar(r, pz.t.fila_sobre);
        }
        let x = r.x + if m.con_carriles() { 36.0 } else { 16.0 } * e;
        let lado = 18.0 * e;
        pz.p.icono(
            &mi::ADD,
            RectF {
                x,
                y: r.y + (r.alto - lado) / 2.0,
                ancho: lado,
                alto: lado,
            },
            pz.t.apagado,
        );
        pz.texto_centrado(
            &pz.tx.t("col-nueva-fila"),
            x + lado + 8.0 * e,
            r,
            13.0 * e,
            r.ancho - lado - 40.0 * e,
            pz.t.apagado,
        );
        pz.zona(
            r,
            Accion::Vista(PedidoDeVista::CrearFila(valores_de_sitio(
                m, columna, carril,
            ))),
        );
    }

    /// Una fila: casilla al elegir, codigo y titulo, valores a la derecha y
    /// el asa ⠿ si se puede mover.
    #[allow(clippy::too_many_arguments)]
    fn fila(
        &self,
        pz: &Pz,
        r: RectF,
        f: &Fila,
        props: &[&Propiedad],
        datos: &DatosDeVista,
        con_asa: bool,
        levantada: bool,
    ) {
        let e = pz.e;
        let elegida = datos.seleccion.contains(&f.id);
        let fondo = if elegida {
            Some(pz.t.fila_elegida)
        } else if pz.sobre(r) || datos.enfocada == Some(&f.id) {
            Some(pz.t.fila_sobre)
        } else {
            None
        };
        if let Some(c) = fondo {
            pz.p.rellenar(r, c);
        }
        pz.p.linea(
            (r.x + 16.0 * e, r.y + r.alto - 0.5),
            (r.x + r.ancho, r.y + r.alto - 0.5),
            1.0,
            con_alfa(pz.t.separador, 0.5),
        );
        if levantada {
            pz.p.rellenar(r, con_alfa(pz.t.lista, 0.7));
            return;
        }
        let texto = if elegida {
            pz.t.texto_elegido
        } else {
            pz.t.texto
        };
        let mut x = r.x + 16.0 * e;
        if datos.seleccionando {
            let lado = 20.0 * e;
            pz.p.icono(
                if elegida {
                    &mi::CHECK_BOX
                } else {
                    &mi::CHECK_BOX_OUTLINE_BLANK
                },
                RectF {
                    x,
                    y: r.y + (r.alto - lado) / 2.0,
                    ancho: lado,
                    alto: lado,
                },
                texto,
            );
            x += lado + 10.0 * e;
        }
        let asa = if con_asa { 40.0 * e } else { 0.0 };
        let con_valor: Vec<&&Propiedad> = props.iter().filter(|p| hay_valor(datos, f, p)).collect();
        let ancho_valores = (con_valor.len() as f32 * ANCHO_VALOR * e).min(r.ancho * 0.5);
        let derecha = r.x + r.ancho - asa - 12.0 * e;
        let ancho_titulo = (derecha - ancho_valores - x - 12.0 * e).max(40.0 * e);
        let titulo = datos.valores.titulo(f);
        let (codigo, resto) = partir_codigo(&titulo);
        match codigo {
            Some(c) => {
                pz.p.texto_linea(&c, x, r.y + 8.0 * e, 12.0 * e, ancho_titulo, pz.t.enviar);
                pz.p.texto_linea(&resto, x, r.y + 26.0 * e, 14.0 * e, ancho_titulo, texto);
            }
            None => pz.texto_centrado(&resto, x, r, 14.0 * e, ancho_titulo, texto),
        }
        if !con_valor.is_empty() {
            let w = ancho_valores / con_valor.len() as f32;
            for (i, p) in con_valor.iter().enumerate() {
                let caja = RectF {
                    x: derecha - ancho_valores + i as f32 * w,
                    y: r.y + (r.alto - 20.0 * e) / 2.0,
                    ancho: w - 8.0 * e,
                    alto: 20.0 * e,
                };
                celdas::pintar(pz, caja, p, f, datos, elegida);
            }
        }
        if con_asa {
            let lado = 20.0 * e;
            pz.p.icono(
                &mi::DRAG_INDICATOR,
                RectF {
                    x: r.x + r.ancho - asa + (asa - lado) / 2.0,
                    y: r.y + (r.alto - lado) / 2.0,
                    ancho: lado,
                    alto: lado,
                },
                con_alfa(pz.t.apagado, 0.7),
            );
        }
    }
}
