//! **La vista Galeria** (PT6c, §9.4): `PintorDeGaleria.kt` de Android a la
//! manera del escritorio. Tarjetas en rejilla (pequenas, medianas o
//! grandes) con la portada, el titulo y hasta cuatro propiedades visibles;
//! clic la enfoca, doble clic la abre (PT7), Ctrl+clic la elige, boton
//! derecho su menu, y la ultima tarjeta es «+ Nueva fila».

use pindesk_bases::interfaz::tabla::partir_codigo;
use pindesk_bases::modelo::*;
use pindesk_render::RectF;

use super::pintores::{DatosDeVista, PedidoDeVista, PintorDeVista};
use super::{Accion, Pz, celdas, con_alfa, mi, tabla};

const MARGEN: f32 = 16.0;
const HUECO: f32 = 12.0;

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
        let (portada, tamano) = match &datos.vista.opciones {
            OpcionesVista::Galeria {
                portada, tamano, ..
            } => (portada.clone(), *tamano),
            _ => (Portada::Ninguna, Tamano::M),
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
            .filter(|p| p.borrada.is_none() && p.tipo != TipoProp::Titulo)
            .filter(|p| !matches!(&portada, Portada::Prop(x) if *x == p.id))
            .take(if tamano == Tamano::P { 2 } else { 4 })
            .collect();
        let alto_portada = if portada == Portada::Ninguna {
            0.0
        } else {
            ancho * 0.5
        };
        let alto = alto_portada + (58.0 + props.len() as f32 * 24.0) * e;
        let ids = datos.resultado.filas();
        let total = ids.len() + usize::from(!datos.solo_lectura);
        let y0 = zona.y + 12.0 * e - scroll;
        for k in 0..total {
            let (fila, col) = (k / columnas, k % columnas);
            let r = RectF {
                x: zona.x + MARGEN * e + col as f32 * (ancho + HUECO * e),
                y: y0 + fila as f32 * (alto + HUECO * e),
                ancho,
                alto,
            };
            if r.y > zona.y + zona.alto || r.y + r.alto < zona.y {
                continue;
            }
            let Some(id) = ids.get(k) else {
                // «+ Nueva fila».
                let sobre = pz.sobre(r);
                pz.p.trazar_redondeado(r, 12.0 * e, 1.0, pz.t.separador);
                if sobre {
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
                continue;
            };
            let Some(f) = datos.filas.fila(id) else {
                continue;
            };
            self.tarjeta(pz, r, f, &portada, alto_portada, &props, datos);
        }
        let filas = total.div_ceil(columnas);
        24.0 * e + filas as f32 * (alto + HUECO * e)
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
            // Sin imagen a mano: la inicial del titulo, o el icono del adjunto.
            let tiene_archivo = match portada {
                Portada::Prop(p) => {
                    matches!(f.valores.get(p), Some(Valor::Archivos(l)) if !l.is_empty())
                }
                _ => f
                    .valores
                    .values()
                    .any(|v| matches!(v, Valor::Archivos(l) if !l.is_empty())),
            };
            if tiene_archivo {
                let lado = 32.0 * e;
                pz.p.icono(
                    &mi::IMAGE,
                    RectF {
                        x: cr.x + (cr.ancho - lado) / 2.0,
                        y: cr.y + (cr.alto - lado) / 2.0,
                        ancho: lado,
                        alto: lado,
                    },
                    pz.t.enviar,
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
