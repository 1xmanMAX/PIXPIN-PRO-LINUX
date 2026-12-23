//! **La vista Galeria** (PT6c, §9.4): `PintorDeGaleria.kt` y
//! `PortadasDeGaleria.kt` de Android a la manera del escritorio. Arriba el
//! tamano, la portada y el ajuste; tarjetas en rejilla (pequenas, medianas
//! o grandes) con la portada (la foto del mensaje del chat de la coleccion:
//! de una propiedad ARCHIVOS o la primera imagen del cuerpo), el titulo y
//! hasta cuatro propiedades visibles. Con la vista agrupada, cada grupo con
//! su cabecera plegable y su rejilla. Clic la enfoca, doble clic la abre
//! (PT7), Ctrl+clic la elige, boton derecho su menu, y la ultima tarjeta es
//! «+ Nueva fila».

use pindesk_bases::consultas::GrupoResultado;
use pindesk_bases::interfaz::galeria::{self as ga, OrigenDePortada};
use pindesk_bases::interfaz::grupos::{agrupacion_de, con_agrupacion, subagrupacion_de};
use pindesk_bases::interfaz::tabla::partir_codigo;
use pindesk_bases::modelo::*;
use pindesk_render::RectF;

use super::archivos::ArchivoVisto;
use super::pintores::{DatosDeVista, PedidoDeVista, PintorDeVista};
use super::textos::{con, n, t};
use super::{Accion, OpcionDeMenu, Pz, celdas, con_alfa, mi, tabla};

const MARGEN: f32 = 16.0;
const HUECO: f32 = 12.0;
const ALTO_BARRA: f32 = 44.0;
const ALTO_GRUPO: f32 = 40.0;

/// Lo que se puede pintar como portada: imagenes (las de los PDF ya llegan
/// pintadas, `Mesa::portada_de`).
pub(super) fn es_imagen(ruta: &std::path::Path) -> bool {
    let ext = ruta
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "heic" | "heif" | "avif" | "tif" | "tiff"
    )
}

/// Lo que va en la galeria, ya aplanado: cabeceras de grupo y filas.
enum Pieza<'a> {
    Cabecera(&'a GrupoResultado, usize, bool),
    Rejilla(Vec<&'a IdFila>),
}

fn aplanar<'a>(
    grupos: &'a [GrupoResultado],
    plegados: &std::collections::BTreeSet<String>,
) -> Vec<Pieza<'a>> {
    fn rec<'a>(
        g: &'a GrupoResultado,
        nivel: usize,
        plegados: &std::collections::BTreeSet<String>,
        r: &mut Vec<Pieza<'a>>,
    ) {
        let plegado = nivel == 0 && plegados.contains(&g.clave);
        if g.clave != GrupoResultado::SIN_GRUPO {
            r.push(Pieza::Cabecera(g, nivel, plegado));
        }
        if plegado {
            return;
        }
        if g.subgrupos.is_empty() {
            r.push(Pieza::Rejilla(g.filas.iter().collect()));
        } else {
            for s in &g.subgrupos {
                rec(s, nivel + 1, plegados, r);
            }
        }
    }
    let mut r = Vec::new();
    for g in grupos {
        rec(g, 0, plegados, &mut r);
    }
    r
}

pub(super) struct PintorDeGaleria;

fn ancho_de(t: Tamano) -> f32 {
    match t {
        Tamano::P => 170.0,
        Tamano::M => 230.0,
        Tamano::G => 310.0,
    }
}

impl PintorDeVista for PintorDeGaleria {
    fn tipo(&self) -> TipoVista {
        TipoVista::Galeria
    }

    fn pintar(&self, pz: &Pz, zona: RectF, datos: &DatosDeVista, scroll: f32) -> f32 {
        let e = pz.e;
        let (portada, tamano, ajuste) = match &datos.vista.opciones {
            OpcionesVista::Galeria {
                portada,
                tamano,
                ajuste,
            } => (portada.clone(), *tamano, *ajuste),
            _ => (Portada::Ninguna, Tamano::M, Ajuste::Recortar),
        };
        let y_barra = zona.y - scroll;
        if !datos.solo_lectura {
            barra(
                pz,
                RectF {
                    x: zona.x,
                    y: y_barra,
                    ancho: zona.ancho,
                    alto: ALTO_BARRA * e,
                },
                datos,
                &portada,
                tamano,
                ajuste,
            );
        }
        let alto_barra = if datos.solo_lectura {
            0.0
        } else {
            ALTO_BARRA * e
        };
        let disponible = zona.ancho - 2.0 * MARGEN * e;
        let minimo = ancho_de(tamano) * e;
        let columnas = (((disponible + HUECO * e) / (minimo + HUECO * e)).floor() as usize).max(1);
        let ancho = (disponible - HUECO * e * (columnas - 1) as f32) / columnas as f32;
        let props: Vec<&Propiedad> = datos
            .vista
            .visibles
            .iter()
            .filter_map(|c| datos.base.propiedad(&c.prop))
            .filter(|p| p.borrada.is_none())
            .filter(|p| !matches!(p.tipo, TipoProp::Titulo | TipoProp::Boton))
            .filter(|p| !matches!(&portada, Portada::Prop(x) if *x == p.id))
            .take(if tamano == Tamano::P { 2 } else { 4 })
            .collect();
        let alto_portada = if portada == Portada::Ninguna {
            0.0
        } else if tamano == Tamano::G {
            ancho * 9.0 / 16.0
        } else {
            ancho / 1.6
        };
        let alto = alto_portada + (58.0 + props.len() as f32 * 24.0) * e;
        let plegados = agrupacion_de(datos.vista)
            .map(|a| a.plegados)
            .unwrap_or_default();
        let piezas = aplanar(&datos.resultado.grupos, &plegados);
        let mut y = y_barra + alto_barra + 12.0 * e;
        let ultima = piezas.iter().rposition(|p| matches!(p, Pieza::Rejilla(_)));
        if ultima.is_none() && !datos.solo_lectura {
            // Sin filas: solo «+ Nueva fila».
            let r = RectF {
                x: zona.x + MARGEN * e,
                y,
                ancho,
                alto,
            };
            nueva(pz, r);
            return y + alto + 12.0 * e - (zona.y - scroll);
        }
        for (k, pieza) in piezas.iter().enumerate() {
            match pieza {
                Pieza::Cabecera(g, nivel, plegado) => {
                    let r = RectF {
                        x: zona.x + MARGEN * e + *nivel as f32 * 16.0 * e,
                        y,
                        ancho: zona.ancho - 2.0 * MARGEN * e - *nivel as f32 * 16.0 * e,
                        alto: ALTO_GRUPO * e,
                    };
                    if r.y + r.alto >= zona.y && r.y <= zona.y + zona.alto {
                        cabecera(pz, r, g, *nivel, *plegado, datos);
                    }
                    y += r.alto + 4.0 * e;
                }
                Pieza::Rejilla(ids) => {
                    let con_nueva = Some(k) == ultima && !datos.solo_lectura;
                    let total = ids.len() + usize::from(con_nueva);
                    for i in 0..total {
                        let (fila, col) = (i / columnas, i % columnas);
                        let r = RectF {
                            x: zona.x + MARGEN * e + col as f32 * (ancho + HUECO * e),
                            y: y + fila as f32 * (alto + HUECO * e),
                            ancho,
                            alto,
                        };
                        if r.y > zona.y + zona.alto || r.y + r.alto < zona.y {
                            continue;
                        }
                        let Some(id) = ids.get(i) else {
                            nueva(pz, r);
                            continue;
                        };
                        if let Some(f) = datos.filas.fila(id) {
                            self.tarjeta(pz, r, f, &portada, ajuste, alto_portada, &props, datos);
                        }
                    }
                    y += total.div_ceil(columnas) as f32 * (alto + HUECO * e) + 8.0 * e;
                }
            }
        }
        y + 12.0 * e - (zona.y - scroll)
    }
}

/// «+ Nueva fila» como una tarjeta mas.
fn nueva(pz: &Pz, r: RectF) {
    let e = pz.e;
    pz.p.trazar_redondeado(r, 12.0 * e, 1.0, pz.t.separador);
    if pz.sobre(r) {
        pz.p.rellenar_redondeado(r, 12.0 * e, pz.t.fila_sobre);
    }
    pz.texto_centrado(
        &format!("+  {}", pz.tx.t("col-nueva-fila")),
        r.x + 16.0 * e,
        r,
        14.0 * e,
        r.ancho - 32.0 * e,
        pz.t.apagado,
    );
    pz.zona(
        r,
        Accion::Vista(PedidoDeVista::CrearFila(Default::default())),
    );
}

/// La cabecera de un grupo: plegable (los de primer nivel) y con su recuento.
fn cabecera(
    pz: &Pz,
    r: RectF,
    g: &GrupoResultado,
    nivel: usize,
    plegado: bool,
    datos: &DatosDeVista,
) {
    let e = pz.e;
    let plegable = nivel == 0 && !datos.solo_lectura;
    if plegable && pz.sobre(r) {
        pz.p.rellenar_redondeado(r, 8.0 * e, pz.t.fila_sobre);
    }
    let lado = 20.0 * e;
    pz.p.icono(
        if plegado {
            &mi::CHEVRON_RIGHT
        } else {
            &mi::KEYBOARD_ARROW_DOWN
        },
        RectF {
            x: r.x + 4.0 * e,
            y: r.y + (r.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        pz.t.apagado,
    );
    let etiqueta = if g.clave == GrupoResultado::CLAVE_VACIO || g.etiqueta.is_empty() {
        pz.tx.t("col-tb-sin-valor")
    } else {
        g.etiqueta.clone()
    };
    let texto = con(
        pz.tx,
        "col-grupo-con-n",
        &[
            t(&etiqueta),
            n(g.filas.len() + g.subgrupos.iter().map(|s| s.filas.len()).sum::<usize>()),
        ],
    );
    pz.texto_centrado(
        &texto,
        r.x + lado + 12.0 * e,
        r,
        14.0 * e,
        r.ancho - lado - 20.0 * e,
        pz.t.texto,
    );
    if !plegable {
        return;
    }
    let v = datos.vista;
    if let Some(mut a) = agrupacion_de(v) {
        if plegado {
            a.plegados.remove(&g.clave);
        } else {
            a.plegados.insert(g.clave.clone());
        }
        pz.zona(
            r,
            Accion::Vista(PedidoDeVista::CambiarVista(Box::new(con_agrupacion(
                v,
                Some(a),
                subagrupacion_de(v),
            )))),
        );
    }
}

/// Tamano, portada y ajuste.
fn barra(
    pz: &Pz,
    r: RectF,
    datos: &DatosDeVista,
    portada: &Portada,
    tamano: Tamano,
    ajuste: Ajuste,
) {
    let e = pz.e;
    let poner = |p: Portada, ta: Tamano, a: Ajuste| {
        let mut v = datos.vista.clone();
        v.opciones = OpcionesVista::Galeria {
            portada: p,
            tamano: ta,
            ajuste: a,
        };
        Accion::Vista(PedidoDeVista::CambiarVista(Box::new(v)))
    };
    let nombre_tamano = |ta: Tamano| {
        pz.tx.t(match ta {
            Tamano::P => "col-gal-tamano-p",
            Tamano::M => "col-gal-tamano-m",
            Tamano::G => "col-gal-tamano-g",
        })
    };
    let nombre_ajuste = |a: Ajuste| {
        pz.tx.t(if a == Ajuste::Encajar {
            "col-gal-encajar"
        } else {
            "col-gal-recortar"
        })
    };
    let nombre_portada = match portada {
        Portada::Ninguna => pz.tx.t("col-gal-portada-ninguna"),
        Portada::PrimeraImagen => pz.tx.t("col-gal-portada-imagen"),
        Portada::Prop(p) => datos
            .base
            .propiedad(p)
            .map_or_else(|| pz.tx.t("col-gal-portada-ninguna"), |p| p.nombre.clone()),
    };
    let mut menus: Vec<(String, Vec<OpcionDeMenu>)> = Vec::new();
    menus.push((
        nombre_tamano(tamano),
        [Tamano::P, Tamano::M, Tamano::G]
            .into_iter()
            .map(|ta| OpcionDeMenu {
                texto: nombre_tamano(ta),
                marcada: ta == tamano,
                accion: poner(portada.clone(), ta, ajuste),
            })
            .collect(),
    ));
    let mut portadas = vec![
        OpcionDeMenu {
            texto: pz.tx.t("col-gal-portada-ninguna"),
            marcada: *portada == Portada::Ninguna,
            accion: poner(Portada::Ninguna, tamano, ajuste),
        },
        OpcionDeMenu {
            texto: pz.tx.t("col-gal-portada-imagen"),
            marcada: *portada == Portada::PrimeraImagen,
            accion: poner(Portada::PrimeraImagen, tamano, ajuste),
        },
    ];
    for p in ga::propiedades_de_portada(datos.base) {
        portadas.push(OpcionDeMenu {
            texto: p.nombre.clone(),
            marcada: *portada == Portada::Prop(p.id.clone()),
            accion: poner(Portada::Prop(p.id.clone()), tamano, ajuste),
        });
    }
    menus.push((
        con(
            pz.tx,
            "col-graf-barra",
            &[t(&pz.tx.t("col-gal-portada")), t(&nombre_portada)],
        ),
        portadas,
    ));
    if *portada != Portada::Ninguna {
        menus.push((
            nombre_ajuste(ajuste),
            [Ajuste::Recortar, Ajuste::Encajar]
                .into_iter()
                .map(|a| OpcionDeMenu {
                    texto: nombre_ajuste(a),
                    marcada: a == ajuste,
                    accion: poner(portada.clone(), tamano, a),
                })
                .collect(),
        ));
    }
    let mut x = r.x + MARGEN * e;
    for (texto, menu) in menus {
        let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 44.0 * e;
        super::conectores::boton_desplegable(
            pz,
            RectF {
                x,
                y: r.y + 6.0 * e,
                ancho: w,
                alto: 32.0 * e,
            },
            &texto,
            menu,
        );
        x += w + 8.0 * e;
    }
}

impl PintorDeGaleria {
    #[allow(clippy::too_many_arguments)]
    fn tarjeta(
        &self,
        pz: &Pz,
        r: RectF,
        f: &Fila,
        portada: &Portada,
        ajuste: Ajuste,
        alto_portada: f32,
        props: &[&Propiedad],
        datos: &DatosDeVista,
    ) {
        let e = pz.e;
        let elegida = datos.seleccion.contains(&f.id);
        let fondo = if elegida {
            pz.t.fila_elegida
        } else if pz.sobre(r) || datos.enfocada == Some(&f.id) {
            pz.t.fila_sobre
        } else {
            pz.t.lista
        };
        pz.p.rellenar_redondeado(r, 12.0 * e, fondo);
        pz.p.trazar_redondeado(r, 12.0 * e, 1.0, pz.t.separador);
        let texto = if elegida {
            pz.t.texto_elegido
        } else {
            pz.t.texto
        };
        let titulo = datos.valores.titulo(f);
        if alto_portada > 0.0 {
            let cr = RectF {
                x: r.x + 1.0,
                y: r.y + 1.0,
                ancho: r.ancho - 2.0,
                alto: alto_portada,
            };
            pz.p.rellenar_redondeado(cr, 11.0 * e, con_alfa(pz.t.enviar, 0.10));
            // La foto del mensaje, si es una imagen y ya esta subida.
            // Con «Primera imagen», la del cuerpo; si no, el primer archivo
            // con vista previa (una foto o la primera pagina de un PDF).
            let del_cuerpo = match ga::origen(f, portada, datos.base, &|_| false) {
                Some(OrigenDePortada::Mensaje(uid)) if *portada == Portada::PrimeraImagen => {
                    (datos.adjunto)(&uid).filter(|r| es_imagen(r))
                }
                _ => None,
            };
            let vistos: Vec<ArchivoVisto> = if del_cuerpo.is_some() {
                Vec::new()
            } else {
                ga::archivos(f, portada, datos.base)
                    .iter()
                    .map(|r| (datos.archivo)(r))
                    .collect()
            };
            let visto = vistos
                .iter()
                .find(|v| v.imagen.is_some())
                .or(vistos.first());
            let foto = del_cuerpo
                .or_else(|| visto?.imagen.clone())
                .and_then(|r| pz.foto(&r));
            if let Some((b, w, h)) = foto.filter(|(_, w, h)| *w > 0 && *h > 0) {
                let (w, h) = (w as f32, h as f32);
                let k = if ajuste == Ajuste::Encajar {
                    (cr.ancho / w).min(cr.alto / h)
                } else {
                    (cr.ancho / w).max(cr.alto / h)
                };
                let (dw, dh) = (w * k, h * k);
                let destino = RectF {
                    x: cr.x + (cr.ancho - dw) / 2.0,
                    y: cr.y + (cr.alto - dh) / 2.0,
                    ancho: dw,
                    alto: dh,
                };
                pz.p.con_recorte(cr, |p| p.bitmap(b, destino, None, false));
            } else {
                // Sin imagen a mano: la inicial del titulo, o el icono del adjunto.
                if let Some(v) = visto {
                    let lado = (cr.alto * 0.55).min(72.0 * e);
                    super::archivos::miniatura(
                        pz,
                        RectF {
                            x: cr.x + (cr.ancho - lado) / 2.0,
                            y: cr.y + (cr.alto - lado) / 2.0,
                            ancho: lado,
                            alto: lado,
                        },
                        v,
                    );
                } else {
                    let inicial: String = partir_codigo(&titulo)
                        .1
                        .chars()
                        .take(1)
                        .collect::<String>()
                        .to_uppercase();
                    let tam = (cr.alto * 0.4).min(48.0 * e);
                    let (w, _) = pz.p.medir_texto(&inicial, tam);
                    pz.p.texto(
                        &inicial,
                        cr.x + (cr.ancho - w) / 2.0,
                        cr.y + (cr.alto - tam * 1.3) / 2.0,
                        tam,
                        con_alfa(pz.t.enviar, 0.6),
                    );
                }
            }
        }
        let x = r.x + 12.0 * e;
        let ancho = r.ancho - 24.0 * e;
        let mut y = r.y + alto_portada + 12.0 * e;
        let (codigo, resto) = partir_codigo(&titulo);
        let linea = match codigo {
            Some(c) => format!("{c} · {resto}"),
            None => resto,
        };
        pz.p.texto_linea(&linea, x, y, 15.0 * e, ancho, texto);
        y += 30.0 * e;
        for p in props {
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
            celdas::pintar(
                pz,
                RectF {
                    x: x + lado + 6.0 * e,
                    y,
                    ancho: ancho - lado - 6.0 * e,
                    alto: 20.0 * e,
                },
                p,
                f,
                datos,
                elegida,
            );
            y += 24.0 * e;
        }
        if datos.seleccionando {
            let lado = 20.0 * e;
            pz.p.icono(
                if elegida {
                    &mi::CHECK_BOX
                } else {
                    &mi::CHECK_BOX_OUTLINE_BLANK
                },
                RectF {
                    x: r.x + r.ancho - lado - 8.0 * e,
                    y: r.y + 8.0 * e,
                    ancho: lado,
                    alto: lado,
                },
                texto,
            );
        }
        pz.zona(r, Accion::Vista(PedidoDeVista::Fila(f.id.clone())));
        pz.zona_derecha(r, || Accion::Menu(tabla::menu_de_fila(pz, f, datos)));
    }
}
