//! **La fila como documento** (PT7, maqueta 05): `PantallaDeFila.kt`,
//! `PropiedadesDeFila.kt` y `BloquesUi.kt` de Android, a la manera del
//! escritorio. Doble clic en una fila (o Ctrl+Intro en la tabla) la abre:
//!
//! - arriba, volver, la coleccion, fila anterior y siguiente y el menu
//!   («Copiar como texto»);
//! - el icono, el titulo (clic para editarlo) y las propiedades con su valor
//!   (clic: el mismo editor que la celda de la tabla);
//! - el **cuerpo de bloques**: parrafos, titulos, listas, numeradas, tareas,
//!   citas y destacados, codigo, plegables y separadores, con su sangria.
//!   Clic en un bloque para escribir (Intro sigue en uno nuevo, Tab y
//!   Mayus+Tab sangran, Retroceso en uno vacio lo borra, flechas arriba y
//!   abajo pasan al vecino); **arrastrarlo con el raton** lo mueve con sus
//!   hijos; el boton derecho da Subir, Bajar, Sangrar, Duplicar, Borrar y
//!   «Convertir en…». Cada gesto es un paso de deshacer (Ctrl+Z de Mesa).
//!
//! La logica es la de `pindesk_bases::interfaz::cuerpo` (con pruebas).

use std::cell::RefCell;
use std::collections::BTreeSet;

use pindesk_bases::interfaz::cuerpo::{self, Cabecera, Hueco};
use pindesk_bases::interfaz::ficha;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::Azar;
use pindesk_render::RectF;
use pindesk_render::icono::Icono;
use pindesk_store::Catalogo;

use super::pintores::{AccionDeBloque, Agarre, DatosDeVista, PedidoDeVista};
use super::{Accion, Campo, Coleccion, Mesa, OpcionDeMenu, Pz, archivos, celdas, con_alfa, mi};

const ANCHO_MAX: f32 = 760.0;
const ALTO_PROP: f32 = 34.0;
const SANGRIA: f32 = 24.0;
/// El lado de la miniatura de un archivo en la pagina de la fila.
const LADO_ARCHIVO: f32 = 96.0;

const VK_ATRAS: u32 = 0x08;
const VK_TAB: u32 = 0x09;
const VK_ARRIBA: u32 = 0x26;
const VK_ABAJO: u32 = 0x28;

/// El documento abierto: que fila, que bloque se escribe y que plegables
/// estan cerrados.
pub(super) struct Documento {
    pub fila: IdFila,
    pub bloque: Option<IdBloque>,
    plegados: BTreeSet<IdBloque>,
    /// Donde estaba la vista, para volver alli.
    scroll_vista: f32,
    apuntes: RefCell<Apuntes>,
}

/// Lo pintado en el ultimo fotograma.
#[derive(Default)]
struct Apuntes {
    props: Vec<(IdProp, RectF)>,
    bloques: Vec<(IdBloque, RectF)>,
}

const ESTILOS: [(EstiloTexto, bool, &str); 12] = [
    (EstiloTexto::Parrafo, false, "col-bloque-parrafo"),
    (EstiloTexto::Titulo1, false, "col-bloque-titulo1"),
    (EstiloTexto::Titulo2, false, "col-bloque-titulo2"),
    (EstiloTexto::Titulo3, false, "col-bloque-titulo3"),
    (EstiloTexto::Lista, false, "col-bloque-lista"),
    (EstiloTexto::Numerada, false, "col-bloque-numerada"),
    (EstiloTexto::Casilla, false, "col-bloque-casilla"),
    (EstiloTexto::Cita, false, "col-bloque-cita"),
    (EstiloTexto::Cita, true, "col-bloque-destacado"),
    (EstiloTexto::Codigo, false, "col-bloque-codigo"),
    (EstiloTexto::Desplegable, false, "col-bloque-desplegable"),
    (EstiloTexto::Separador, false, "col-bloque-separador"),
];

fn tam_de(estilo: EstiloTexto) -> f32 {
    match estilo {
        EstiloTexto::Titulo1 => 24.0,
        EstiloTexto::Titulo2 => 20.0,
        EstiloTexto::Titulo3 => 17.0,
        EstiloTexto::Codigo => 13.0,
        _ => 14.0,
    }
}

fn azar() -> Azar {
    Azar::new(super::reloj_ms() as u64)
}

fn titulo_de_base(b: &Base) -> Option<&Propiedad> {
    b.propiedades
        .iter()
        .find(|p| p.tipo == TipoProp::Titulo && p.borrada.is_none())
}

/// La fila como texto (Markdown sencillo): titulo, propiedades y cuerpo.
pub(super) fn como_texto(datos: &DatosDeVista, f: &Fila) -> String {
    let mut s = format!("# {}\n\n", datos.valores.titulo(f));
    for p in ficha::propiedades(datos.base, Some(datos.vista)) {
        let v = datos.valores.texto(f, p);
        if !v.trim().is_empty() {
            s.push_str(&format!("{}: {}\n", p.nombre, v));
        }
    }
    let vis = cuerpo::visibles(&f.cuerpo);
    if !vis.is_empty() {
        s.push('\n');
    }
    for (i, b) in vis.iter().enumerate() {
        let sangria = "  ".repeat(b.sangria.max(0) as usize);
        let texto = cuerpo::texto_de(b);
        let linea = match &b.clase {
            ClaseBloque::Texto { estilo, hecha, .. } => match estilo {
                EstiloTexto::Titulo1 => format!("# {texto}"),
                EstiloTexto::Titulo2 => format!("## {texto}"),
                EstiloTexto::Titulo3 => format!("### {texto}"),
                EstiloTexto::Lista | EstiloTexto::Desplegable => format!("- {texto}"),
                EstiloTexto::Numerada => format!("{}. {texto}", cuerpo::numero_de_lista(&vis, i)),
                EstiloTexto::Casilla => {
                    format!(
                        "- [{}] {texto}",
                        if *hecha == Some(true) { "x" } else { " " }
                    )
                }
                EstiloTexto::Cita => format!("> {texto}"),
                EstiloTexto::Codigo => format!("```\n{texto}\n```"),
                EstiloTexto::Separador => "---".to_string(),
                EstiloTexto::Parrafo => texto,
            },
            ClaseBloque::Subpagina { fila } => datos.valores.titulo_de(fila).unwrap_or_default(),
            _ => texto,
        };
        if !linea.is_empty() {
            s.push_str(&sangria);
            s.push_str(&linea);
        }
        s.push('\n');
    }
    s
}

/// El icono y el nombre de una linea de la ficha.
fn nombre_de_linea(pz: &Pz, r: RectF, icono: &Icono, nombre: &str, ancho: f32) {
    let e = pz.e;
    let lado = 16.0 * e;
    pz.p.icono(
        icono,
        RectF {
            x: r.x + 4.0 * e,
            y: r.y + (r.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        pz.t.apagado,
    );
    pz.texto_centrado(
        nombre,
        r.x + 28.0 * e,
        r,
        13.0 * e,
        ancho - 36.0 * e,
        pz.t.apagado,
    );
}

/// «Cambiar tipo» y «Editar propiedad», los mismos que en la cabecera de la
/// tabla.
fn menu_de_la_propiedad(tx: &Catalogo, p: &Propiedad, datos: &DatosDeVista) -> Vec<OpcionDeMenu> {
    let del_sistema = datos.base.id.es_del_sistema()
        && pindesk_bases::sistema::PropsDelSistema::es_del_sistema(&p.id);
    if datos.solo_lectura || del_sistema {
        return Vec::new();
    }
    let op = |clave: &str, pedido: PedidoDeVista| OpcionDeMenu {
        texto: tx.t(clave),
        marcada: false,
        accion: Accion::Vista(pedido),
    };
    vec![
        op(
            "col-tabla-cambiar-tipo",
            PedidoDeVista::CambiarTipo(p.id.clone()),
        ),
        op(
            "col-editar-propiedad",
            PedidoDeVista::EditarPropiedad(Some(p.id.clone())),
        ),
    ]
}

impl Documento {
    pub fn scroll_vista(&self) -> f32 {
        self.scroll_vista
    }
}

impl Mesa {
    // ─────────────────────────────── Pintar ───────────────────────────────

    pub(super) fn pintar_documento(&self, pz: &Pz, r: RectF, c: &Coleccion, d: &Documento) {
        let e = pz.e;
        self.con_datos(c, |datos| {
            let mut ap = Apuntes::default();
            let y0 = r.y + 10.0 * e;
            let volver = RectF {
                x: r.x + 8.0 * e,
                y: y0,
                ancho: 36.0 * e,
                alto: 36.0 * e,
            };
            pz.boton_icono(
                volver,
                &mi::ARROW_BACK,
                Accion::Vista(PedidoDeVista::CerrarFila),
                true,
            );
            let Some(f) = datos.filas.fila(&d.fila) else {
                pz.p.texto_ajustado(
                    &pz.tx.t("col-no-disponible"),
                    r.x + 24.0 * e,
                    y0 + 56.0 * e,
                    14.0 * e,
                    r.ancho - 48.0 * e,
                    pz.t.apagado,
                );
                *d.apuntes.borrow_mut() = ap;
                return;
            };
            // Arriba a la derecha: anterior, siguiente y el menu.
            let ids = datos.resultado.filas();
            let i = ids.iter().position(|x| *x == f.id);
            let mut bx = r.x + r.ancho - 44.0 * e;
            let b = RectF { x: bx, ..volver };
            let menu = vec![
                OpcionDeMenu {
                    texto: pz.tx.t("col-fila-copiar-texto"),
                    marcada: false,
                    accion: Accion::Vista(PedidoDeVista::CopiarFila),
                },
                OpcionDeMenu {
                    texto: pz.tx.t("col-fila-historial"),
                    marcada: false,
                    accion: Accion::Encima(Box::new(
                        super::conectores::AccionEncima::AbrirHistorial,
                    )),
                },
            ];
            pz.boton_icono(b, &mi::MORE_VERT, Accion::Menu(menu), true);
            for (icono, otra) in [
                (&mi::KEYBOARD_ARROW_DOWN, i.and_then(|i| ids.get(i + 1))),
                (
                    &mi::KEYBOARD_ARROW_UP,
                    i.and_then(|i| i.checked_sub(1)).and_then(|i| ids.get(i)),
                ),
            ] {
                bx -= 38.0 * e;
                let b = RectF { x: bx, ..volver };
                let accion = otra.map_or(Accion::Nada, |o| {
                    Accion::Vista(PedidoDeVista::IrAFila(o.clone()))
                });
                pz.boton_icono(b, icono, accion, otra.is_some());
            }
            let nombre = if datos.base.nombre.trim().is_empty() {
                pz.tx.t("col-sin-nombre")
            } else {
                datos.base.nombre.clone()
            };
            pz.p.texto_linea(
                &nombre,
                volver.x + volver.ancho + 8.0 * e,
                y0 + 9.0 * e,
                13.0 * e,
                (bx - volver.x - volver.ancho - 16.0 * e).max(0.0),
                pz.t.apagado,
            );
            let caja = RectF {
                x: r.x,
                y: y0 + 46.0 * e,
                ancho: r.ancho,
                alto: (r.y + r.alto - y0 - 46.0 * e).max(0.0),
            };
            let ancho = (r.ancho - 64.0 * e).min(ANCHO_MAX * e).max(0.0);
            let x = r.x + (r.ancho - ancho) / 2.0;
            let mut alto_total = 0.0;
            pz.p.con_recorte(caja, |_| {
                let inicio = caja.y + 8.0 * e - c.scroll;
                let mut y = inicio;
                y = self.pintar_cabeza(pz, x, y, ancho, f, datos, &mut ap);
                y = self.pintar_propiedades(pz, x, y, ancho, f, datos, &mut ap);
                pz.p.linea(
                    (x, y + 8.0 * e),
                    (x + ancho, y + 8.0 * e),
                    1.0,
                    pz.t.separador,
                );
                y += 20.0 * e;
                y = self.pintar_cuerpo(pz, x, y, ancho, f, d, datos, &mut ap);
                alto_total = y - inicio + 40.0 * e;
            });
            self.tope.set((alto_total - caja.alto).max(0.0));
            // Los editores encima.
            if let Some((ef, ep)) = &c.editando
                && *ef == f.id
                && let Some((_, rr)) = ap.props.iter().find(|(p, _)| p == ep)
            {
                let rr = RectF {
                    alto: rr.alto.max(34.0 * e),
                    ..*rr
                };
                self.campo(
                    pz,
                    rr,
                    Campo::Celda,
                    &celdas::invitacion(pz, datos.base, ep),
                );
            }
            if let Some(b) = &d.bloque
                && let Some((_, rr)) = ap.bloques.iter().find(|(x, _)| x == b)
            {
                let rr = RectF {
                    alto: rr.alto.max(34.0 * e),
                    ..*rr
                };
                self.campo(pz, rr, Campo::Bloque, &pz.tx.t("col-win-fila-escribe"));
            }
            *d.apuntes.borrow_mut() = ap;
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn pintar_cabeza(
        &self,
        pz: &Pz,
        x: f32,
        mut y: f32,
        ancho: f32,
        f: &Fila,
        datos: &DatosDeVista,
        ap: &mut Apuntes,
    ) -> f32 {
        let e = pz.e;
        let cab = Cabecera::de(&f.cuerpo);
        if let Some(i) = &cab.icono {
            pz.p.texto(i, x, y, 34.0 * e, pz.t.texto);
            y += 50.0 * e;
        }
        let titulo = datos.valores.titulo(f);
        let tam = 26.0 * e;
        let (_, h) = pz.p.medir_texto_ajustado(&titulo, tam, ancho);
        let alto = h.max(tam * 1.3) + 8.0 * e;
        let r = RectF { x, y, ancho, alto };
        let editando = datos
            .editando
            .is_some_and(|(_, p)| titulo_de_base(datos.base).is_some_and(|t| t.id == *p));
        if !editando {
            if pz.sobre(r) && !datos.solo_lectura {
                pz.p.rellenar_redondeado(r, 6.0 * e, pz.t.fila_sobre);
            }
            pz.p.texto_ajustado(&titulo, x, y + 4.0 * e, tam, ancho, pz.t.texto);
        }
        if let Some(t) = titulo_de_base(datos.base) {
            if !datos.solo_lectura {
                pz.zona(
                    r,
                    Accion::Vista(PedidoDeVista::EditarCelda(f.id.clone(), t.id.clone())),
                );
            }
            ap.props.push((t.id.clone(), r));
        }
        y + alto + 10.0 * e
    }

    #[allow(clippy::too_many_arguments)]
    fn pintar_propiedades(
        &self,
        pz: &Pz,
        x: f32,
        mut y: f32,
        ancho: f32,
        f: &Fila,
        datos: &DatosDeVista,
        ap: &mut Apuntes,
    ) -> f32 {
        let e = pz.e;
        let ancho_nombre = (ancho * 0.32).min(180.0 * e);
        let en_plantilla = self
            .coleccion
            .as_ref()
            .is_some_and(|c| c.plantilla.is_some());
        for p in ficha::propiedades(datos.base, Some(datos.vista)) {
            if p.tipo == TipoProp::Archivos {
                y = self.pintar_archivos_de_la_fila(pz, x, y, ancho, ancho_nombre, p, f, datos);
                continue;
            }
            let fila = RectF {
                x,
                y,
                ancho,
                alto: ALTO_PROP * e,
            };
            let valor = RectF {
                x: x + ancho_nombre,
                y: y + 4.0 * e,
                ancho: ancho - ancho_nombre,
                alto: (ALTO_PROP - 8.0) * e,
            };
            if pz.sobre(fila) && !datos.solo_lectura {
                pz.p.rellenar_redondeado(fila, 6.0 * e, pz.t.fila_sobre);
            }
            let lado = 16.0 * e;
            pz.p.icono(
                celdas::icono_de_tipo(p.tipo),
                RectF {
                    x: x + 4.0 * e,
                    y: y + (fila.alto - lado) / 2.0,
                    ancho: lado,
                    alto: lado,
                },
                pz.t.apagado,
            );
            pz.texto_centrado(
                &p.nombre,
                x + 28.0 * e,
                fila,
                13.0 * e,
                ancho_nombre - 36.0 * e,
                pz.t.apagado,
            );
            let editando = datos
                .editando
                .is_some_and(|(ef, ep)| *ef == f.id && *ep == p.id);
            if !editando {
                celdas::pintar(pz, valor, p, f, datos, false);
            }
            if !datos.solo_lectura && p.tipo != TipoProp::Boton {
                pz.zona(
                    fila,
                    Accion::Vista(PedidoDeVista::EditarCelda(f.id.clone(), p.id.clone())),
                );
            }
            // En una plantilla no hay fila sobre la que actuar.
            if !editando && !(en_plantilla && p.tipo == TipoProp::Boton) {
                celdas::zonas_propias(pz, valor, p, f);
            }
            // Con el boton derecho: ir a las filas vinculadas, el mapa y la
            // propiedad misma.
            pz.zona_derecha(fila, || {
                let mut l = Vec::new();
                if let (ConfigProp::Relacion { destino, .. }, Some(Valor::Relacion(filas))) =
                    (&p.config, f.valores.get(&p.id))
                    && !filas.is_empty()
                {
                    l.extend(self.menu_de_vinculadas(destino, filas));
                }
                if p.tipo == TipoProp::Lugar {
                    l.extend(super::lugar::menu(pz.tx, f, p, datos.solo_lectura));
                }
                l.extend(menu_de_la_propiedad(pz.tx, p, datos));
                Accion::Menu(l)
            });
            ap.props.push((p.id.clone(), valor));
            y += ALTO_PROP * e;
        }
        let editable = !datos.solo_lectura && !datos.base.id.es_del_sistema();
        y = self.pintar_chats_de_la_fila(pz, x, y, ancho, ancho_nombre, f, datos);
        if editable {
            let mut l = Vec::new();
            if !en_plantilla {
                l.push((&mi::LINK, "mesa-b-vincular-otra", Accion::Vincular(None)));
            }
            l.push((
                &mi::ADD,
                "mesa-b-anadir-propiedad",
                Accion::Vista(PedidoDeVista::EditarPropiedad(None)),
            ));
            for (icono, clave, accion) in l {
                let r = RectF {
                    x,
                    y,
                    ancho,
                    alto: ALTO_PROP * e,
                };
                if pz.sobre(r) {
                    pz.p.rellenar_redondeado(r, 6.0 * e, pz.t.fila_sobre);
                }
                nombre_de_linea(pz, r, icono, &pz.tx.t(clave), ancho);
                pz.zona(r, accion);
                y += r.alto;
            }
        }
        y
    }

    /// «Abrir» cada fila vinculada.
    fn menu_de_vinculadas(&self, destino: &IdBase, filas: &BTreeSet<IdFila>) -> Vec<OpcionDeMenu> {
        let r = self.repo.borrow();
        let Some(base) = r.base(destino) else {
            return Vec::new();
        };
        let l = r.filas(destino);
        filas
            .iter()
            .filter_map(|id| l.fila(id))
            .map(|f| OpcionDeMenu {
                texto: format!(
                    "↗ {}",
                    pindesk_bases::interfaz::enlaces::titulo_de_fila(&base, f)
                ),
                marcada: false,
                accion: Accion::AbrirEnlazada(destino.clone(), Some(f.id.clone())),
            })
            .collect()
    }

    /// **Los archivos de la fila en miniaturas grandes** (maqueta 09), con su
    /// nombre: un clic abre su hoja y el boton derecho, sus opciones. Al
    /// final, «Adjuntar».
    #[allow(clippy::too_many_arguments)]
    fn pintar_archivos_de_la_fila(
        &self,
        pz: &Pz,
        x: f32,
        y: f32,
        ancho: f32,
        ancho_nombre: f32,
        p: &Propiedad,
        f: &Fila,
        datos: &DatosDeVista,
    ) -> f32 {
        let e = pz.e;
        let escribe = !datos.solo_lectura && !datos.base.id.es_del_sistema();
        let linea = RectF {
            x,
            y,
            ancho,
            alto: ALTO_PROP * e,
        };
        nombre_de_linea(
            pz,
            linea,
            celdas::icono_de_tipo(p.tipo),
            &p.nombre,
            ancho_nombre,
        );
        let l: &[RefArchivo] = match f.valores.get(&p.id) {
            Some(Valor::Archivos(l)) => l,
            _ => &[],
        };
        let adjuntar = Accion::Vista(PedidoDeVista::Adjuntar(f.id.clone(), p.id.clone()));
        let x0 = x + ancho_nombre;
        if l.is_empty() {
            let texto = pz.tx.t(if escribe {
                "mesa-b-adjuntar"
            } else {
                "mesa-b-sin-archivos"
            });
            let r = RectF {
                x: x0,
                ancho: ancho - ancho_nombre,
                ..linea
            };
            if escribe {
                if pz.sobre(r) {
                    pz.p.rellenar_redondeado(r, 6.0 * e, pz.t.fila_sobre);
                }
                pz.zona(r, adjuntar);
            }
            let (texto, color) = if escribe {
                (format!("+ {texto}"), pz.t.enviar)
            } else {
                (texto, pz.t.apagado)
            };
            pz.texto_centrado(&texto, x0 + 6.0 * e, r, 13.0 * e, r.ancho, color);
            return y + linea.alto;
        }
        let total = l.len() + usize::from(escribe);
        let (lado, paso) = (LADO_ARCHIVO * e, (LADO_ARCHIVO + 10.0) * e);
        let columnas = (((ancho - ancho_nombre + 10.0 * e) / paso).floor() as usize).max(1);
        let alto = (LADO_ARCHIVO + 26.0) * e;
        for i in 0..total {
            let r = RectF {
                x: x0 + (i % columnas) as f32 * paso,
                y: y + 4.0 * e + (i / columnas) as f32 * alto,
                ancho: lado,
                alto: lado,
            };
            let Some(a) = l.get(i) else {
                pz.p.trazar_redondeado(r, 10.0 * e, 1.0, pz.t.separador);
                if pz.sobre(r) {
                    pz.p.rellenar_redondeado(r, 10.0 * e, pz.t.fila_sobre);
                }
                let k = 24.0 * e;
                pz.p.icono(
                    &mi::ADD,
                    RectF {
                        x: r.x + (lado - k) / 2.0,
                        y: r.y + (lado - k) / 2.0,
                        ancho: k,
                        alto: k,
                    },
                    pz.t.enviar,
                );
                pz.zona_llamada(r, "narrador-anadir", adjuntar.clone());
                continue;
            };
            let v = (datos.archivo)(a);
            archivos::miniatura(pz, r, &v);
            let todo = RectF {
                alto: alto - 4.0 * e,
                ..r
            };
            if pz.sobre(todo) {
                pz.p.trazar_redondeado(r, 10.0 * e, 1.5 * e, pz.t.enviar);
            }
            pz.p.texto_linea(
                &v.nombre,
                r.x,
                r.y + lado + 4.0 * e,
                11.0 * e,
                lado,
                if v.esta { pz.t.texto } else { pz.t.apagado },
            );
            let (fi, pi) = (f.id.clone(), p.id.clone());
            pz.zona(
                todo,
                Accion::Vista(PedidoDeVista::AbrirArchivo(
                    fi.clone(),
                    pi.clone(),
                    a.clone(),
                )),
            );
            pz.zona_derecha(todo, || {
                Accion::Vista(PedidoDeVista::OpcionesDeArchivo(fi, pi, a.clone()))
            });
        }
        y + total.div_ceil(columnas) as f32 * alto + 6.0 * e
    }

    /// De que chats vienen sus archivos; pulsar uno lleva a su mensaje.
    #[allow(clippy::too_many_arguments)]
    fn pintar_chats_de_la_fila(
        &self,
        pz: &Pz,
        x: f32,
        y: f32,
        ancho: f32,
        ancho_nombre: f32,
        f: &Fila,
        datos: &DatosDeVista,
    ) -> f32 {
        let e = pz.e;
        let mut chats: Vec<(String, String, Option<String>)> = Vec::new();
        for v in f.valores.values() {
            let Valor::Archivos(l) = v else {
                continue;
            };
            for r in l {
                let Some((id, nombre)) = (datos.archivo)(r).chat else {
                    continue;
                };
                let de_una_base = pindesk_proyecto::almacen::es_chat_de_coleccion(&id);
                if de_una_base || nombre.trim().is_empty() || chats.iter().any(|c| c.0 == id) {
                    continue;
                }
                let uid = r
                    .uid()
                    .filter(|_| self.se_ve_en_el_chat(r))
                    .map(str::to_string);
                chats.push((id, nombre, uid));
            }
        }
        if chats.is_empty() {
            return y;
        }
        let linea = RectF {
            x,
            y,
            ancho,
            alto: ALTO_PROP * e,
        };
        nombre_de_linea(pz, linea, &mi::FORUM, &pz.tx.t("mesa-b-chat"), ancho_nombre);
        let mut cx = x + ancho_nombre;
        for (_, nombre, uid) in chats {
            let w = (pz.p.medir_texto(&nombre, 12.0 * e).0 + 20.0 * e).min(220.0 * e);
            if cx + w > x + ancho {
                break;
            }
            let r = RectF {
                x: cx,
                y: y + 5.0 * e,
                ancho: w,
                alto: 24.0 * e,
            };
            pz.p.rellenar_redondeado(
                r,
                12.0 * e,
                con_alfa(pz.t.enviar, if pz.sobre(r) { 0.24 } else { 0.12 }),
            );
            pz.texto_centrado(
                &nombre,
                cx + 10.0 * e,
                r,
                12.0 * e,
                w - 18.0 * e,
                pz.t.texto,
            );
            if let Some(uid) = uid {
                pz.zona(
                    r,
                    Accion::Inbox(super::inbox::AccionDeInbox::VerEnElChat(uid)),
                );
            }
            cx += w + 6.0 * e;
        }
        y + linea.alto
    }

    #[allow(clippy::too_many_arguments)]
    fn pintar_cuerpo(
        &self,
        pz: &Pz,
        x: f32,
        mut y: f32,
        ancho: f32,
        f: &Fila,
        d: &Documento,
        datos: &DatosDeVista,
        ap: &mut Apuntes,
    ) -> f32 {
        let e = pz.e;
        let vis = cuerpo::visibles(&f.cuerpo);
        let ver = cuerpo::a_la_vista(&vis, &d.plegados);
        let mut huecos = Vec::new();
        let arrastrado = match datos.arrastre {
            Some(a) if a.activo => match &a.agarre {
                Agarre::Bloque(b) => Some((b.clone(), a.punto.1)),
                _ => None,
            },
            _ => None,
        };
        for b in &ver {
            let i = vis.iter().position(|x| x.id == b.id).unwrap_or(0);
            let bx = x + b.sangria.max(0) as f32 * SANGRIA * e;
            let editando = d.bloque.as_ref() == Some(&b.id);
            let movido = arrastrado.as_ref().is_some_and(|(m, _)| *m == b.id);
            let (alto, texto_r) = self.pintar_bloque(
                pz,
                bx,
                y,
                x + ancho - bx,
                b,
                &vis,
                i,
                d.plegados.contains(&b.id),
                editando,
                movido,
                datos,
            );
            let r = RectF {
                x: x - 24.0 * e,
                y,
                ancho: ancho + 24.0 * e,
                alto,
            };
            huecos.push(Hueco {
                id: b.id.clone(),
                arriba: y,
                abajo: y + alto,
            });
            ap.bloques.push((b.id.clone(), texto_r));
            if !datos.solo_lectura {
                // El asa a la izquierda, al pasar por encima.
                if pz.sobre(r) && !editando {
                    let lado = 18.0 * e;
                    pz.p.icono(
                        &mi::DRAG_INDICATOR,
                        RectF {
                            x: x - 24.0 * e,
                            y: y + 4.0 * e,
                            ancho: lado,
                            alto: lado,
                        },
                        pz.t.apagado,
                    );
                }
                let es_texto = matches!(b.clase, ClaseBloque::Texto { .. })
                    && !matches!(
                        b.clase,
                        ClaseBloque::Texto {
                            estilo: EstiloTexto::Separador,
                            ..
                        }
                    );
                let clic =
                    es_texto.then(|| PedidoDeVista::Bloque(AccionDeBloque::Editar(b.id.clone())));
                // Una vista enlazada tiene sus zonas: se agarra por el asa.
                let enlazada = matches!(b.clase, ClaseBloque::VistaEnlazada { .. });
                pz.zona(
                    if enlazada {
                        RectF {
                            ancho: 24.0 * e,
                            ..r
                        }
                    } else {
                        r
                    },
                    Accion::Vista(PedidoDeVista::Agarrar(
                        Agarre::Bloque(b.id.clone()),
                        Box::new(clic),
                    )),
                );
                pz.zona_derecha(r, || {
                    let mut l = if enlazada {
                        self.menu_de_enlazada(pz.tx, b)
                    } else {
                        Vec::new()
                    };
                    l.extend(menu_de_bloque(pz, b, &vis, i));
                    if let Some(o) = self.menu_de_insertar_enlazada(pz.tx, &b.id) {
                        l.insert(if enlazada { l.len() } else { 1 }, o);
                    }
                    Accion::Menu(l)
                });
                // La casilla y la flecha del plegable, encima.
                if let ClaseBloque::Texto { estilo, hecha, .. } = &b.clase {
                    let marca = RectF {
                        x: bx,
                        y,
                        ancho: 24.0 * e,
                        alto: (tam_de(*estilo) * 1.5 + 8.0) * e,
                    };
                    match estilo {
                        EstiloTexto::Casilla => pz.zona(
                            marca,
                            Accion::Vista(PedidoDeVista::Bloque(AccionDeBloque::Casilla(
                                b.id.clone(),
                                *hecha != Some(true),
                            ))),
                        ),
                        EstiloTexto::Desplegable => pz.zona(
                            marca,
                            Accion::Vista(PedidoDeVista::Bloque(AccionDeBloque::Plegar(
                                b.id.clone(),
                            ))),
                        ),
                        _ => {}
                    }
                }
            }
            // Los comentarios abiertos del bloque, a su derecha (PT7).
            if self.se_comenta() {
                let n = self.comentarios_abiertos(&f.id, &b.id);
                if n > 0 {
                    super::comentarios::pintar_contador(pz, RectF { x, y, ancho, alto }, n, &b.id);
                }
            }
            y += alto;
        }
        // La raya del hueco al arrastrar.
        if let Some((m, centro)) = &arrastrado
            && let Some(destino) = cuerpo::soltar_bloque(&ver, &huecos, m, *centro)
        {
            let ry = match &destino {
                Some(antes) => huecos
                    .iter()
                    .find(|h| h.id == *antes)
                    .map_or(y, |h| h.arriba),
                None => y,
            };
            pz.p.rellenar_redondeado(
                RectF {
                    x,
                    y: ry - 1.5 * e,
                    ancho,
                    alto: 3.0 * e,
                },
                1.5 * e,
                pz.t.enviar,
            );
        }
        // Al final: «+» y, si no hay nada, la invitacion.
        if !datos.solo_lectura {
            let r = RectF {
                x,
                y: y + 4.0 * e,
                ancho,
                alto: 34.0 * e,
            };
            let invitacion = if ver.is_empty() {
                pz.tx.t("col-fila-vacio-toca")
            } else {
                pz.tx.t("col-fila-insertar")
            };
            let sobre = pz.sobre(r);
            if sobre {
                pz.p.rellenar_redondeado(r, 6.0 * e, pz.t.fila_sobre);
            }
            let lado = 18.0 * e;
            pz.p.icono(
                &mi::ADD,
                RectF {
                    x: x + 4.0 * e,
                    y: r.y + (r.alto - lado) / 2.0,
                    ancho: lado,
                    alto: lado,
                },
                pz.t.apagado,
            );
            pz.texto_centrado(
                &invitacion,
                x + 30.0 * e,
                r,
                14.0 * e,
                ancho - 34.0 * e,
                pz.t.apagado,
            );
            let ultimo = vis.last().map(|b| b.id.clone());
            pz.zona(
                r,
                Accion::Vista(PedidoDeVista::Bloque(AccionDeBloque::Nuevo(
                    ultimo,
                    EstiloTexto::Parrafo,
                ))),
            );
            y += 42.0 * e;
        }
        y
    }

    /// Pinta un bloque; da lo que mide y la caja del texto (para el editor).
    #[allow(clippy::too_many_arguments)]
    fn pintar_bloque(
        &self,
        pz: &Pz,
        x: f32,
        y: f32,
        ancho: f32,
        b: &Bloque,
        vis: &[Bloque],
        i: usize,
        plegado: bool,
        editando: bool,
        movido: bool,
        datos: &DatosDeVista,
    ) -> (f32, RectF) {
        let e = pz.e;
        let color = if movido {
            con_alfa(pz.t.texto, 0.35)
        } else {
            pz.t.texto
        };
        let apagado = pz.t.apagado;
        let pad = 4.0 * e;
        let linea =
            |texto: &str, icono: &'static pindesk_render::icono::Icono, c| -> (f32, RectF) {
                let lado = 16.0 * e;
                let alto = 28.0 * e;
                pz.p.icono(
                    icono,
                    RectF {
                        x,
                        y: y + (alto - lado) / 2.0,
                        ancho: lado,
                        alto: lado,
                    },
                    apagado,
                );
                let r = RectF {
                    x: x + 24.0 * e,
                    y,
                    ancho: ancho - 24.0 * e,
                    alto,
                };
                pz.texto_centrado(texto, r.x, r, 14.0 * e, r.ancho, c);
                (alto + pad, r)
            };
        match &b.clase {
            ClaseBloque::Texto { estilo, md, hecha } => {
                let tam = tam_de(*estilo) * e;
                if *estilo == EstiloTexto::Separador {
                    let alto = 20.0 * e;
                    pz.p.linea(
                        (x, y + alto / 2.0),
                        (x + ancho, y + alto / 2.0),
                        1.0,
                        pz.t.separador,
                    );
                    return (alto, RectF { x, y, ancho, alto });
                }
                let marca = match estilo {
                    EstiloTexto::Lista
                    | EstiloTexto::Numerada
                    | EstiloTexto::Casilla
                    | EstiloTexto::Desplegable => 24.0 * e,
                    EstiloTexto::Cita => 14.0 * e,
                    EstiloTexto::Codigo => 10.0 * e,
                    _ => 0.0,
                };
                let aviso = cuerpo::aviso_de(b);
                let extra_aviso = if aviso.is_some() { 26.0 * e } else { 0.0 };
                let tx = x + marca + extra_aviso;
                let w = (ancho
                    - marca
                    - extra_aviso
                    - if *estilo == EstiloTexto::Codigo {
                        10.0 * e
                    } else {
                        0.0
                    })
                .max(10.0 * e);
                let (_, h) = if md.is_empty() {
                    (0.0, tam * 1.35)
                } else {
                    pz.p.medir_texto_ajustado(md, tam, w)
                };
                let alto_texto = h.max(tam * 1.35);
                let arriba = match estilo {
                    EstiloTexto::Titulo1 | EstiloTexto::Titulo2 => 10.0 * e,
                    EstiloTexto::Titulo3 => 6.0 * e,
                    _ => 3.0 * e,
                };
                let alto = alto_texto
                    + arriba
                    + 5.0 * e
                    + if *estilo == EstiloTexto::Codigo {
                        8.0 * e
                    } else {
                        0.0
                    };
                let caja = RectF {
                    x: tx - 4.0 * e,
                    y,
                    ancho: w + 8.0 * e,
                    alto,
                };
                let ty = y + arriba;
                match estilo {
                    EstiloTexto::Codigo => {
                        pz.p.rellenar_redondeado(
                            RectF { x, y, ancho, alto },
                            6.0 * e,
                            pz.t.buscador,
                        );
                    }
                    EstiloTexto::Cita if aviso.is_some() => {
                        pz.p.rellenar_redondeado(
                            RectF { x, y, ancho, alto },
                            8.0 * e,
                            con_alfa(pz.t.enviar, 0.10),
                        );
                    }
                    EstiloTexto::Cita => {
                        pz.p.rellenar(
                            RectF {
                                x: x + 2.0 * e,
                                y: y + 2.0 * e,
                                ancho: 3.0 * e,
                                alto: alto - 4.0 * e,
                            },
                            pz.t.separador,
                        );
                    }
                    _ => {}
                }
                if let Some(a) = &aviso {
                    pz.p.texto(a, x + marca + 4.0 * e, ty, tam, color);
                }
                let centro_y = ty + tam * 0.68;
                match estilo {
                    EstiloTexto::Lista => {
                        pz.p.circulo((x + 9.0 * e, centro_y), 2.6 * e, color);
                    }
                    EstiloTexto::Numerada => {
                        let n = format!("{}.", cuerpo::numero_de_lista(vis, i));
                        pz.p.texto(&n, x, ty, tam, color);
                    }
                    EstiloTexto::Casilla => {
                        let lado = 18.0 * e;
                        pz.p.icono(
                            if *hecha == Some(true) {
                                &mi::CHECK_BOX
                            } else {
                                &mi::CHECK_BOX_OUTLINE_BLANK
                            },
                            RectF {
                                x,
                                y: centro_y - lado / 2.0,
                                ancho: lado,
                                alto: lado,
                            },
                            if *hecha == Some(true) {
                                pz.t.enviar
                            } else {
                                apagado
                            },
                        );
                    }
                    EstiloTexto::Desplegable => {
                        let lado = 18.0 * e;
                        pz.p.icono(
                            if plegado {
                                &mi::CHEVRON_RIGHT
                            } else {
                                &mi::KEYBOARD_ARROW_DOWN
                            },
                            RectF {
                                x,
                                y: centro_y - lado / 2.0,
                                ancho: lado,
                                alto: lado,
                            },
                            apagado,
                        );
                    }
                    _ => {}
                }
                if !editando && !md.is_empty() {
                    let c = if *estilo == EstiloTexto::Casilla && *hecha == Some(true) {
                        apagado
                    } else {
                        color
                    };
                    let dx = if *estilo == EstiloTexto::Codigo {
                        6.0 * e
                    } else {
                        0.0
                    };
                    pz.p.texto_ajustado(md, tx + dx, ty, tam, w, c);
                }
                (alto, caja)
            }
            ClaseBloque::Medio { modo, pie, .. } => {
                let (icono, clave) = match modo {
                    ModoMedio::Imagen => (&mi::IMAGE, "col-bloque-imagen"),
                    _ => (&mi::ATTACH_FILE, "col-bloque-archivo"),
                };
                let t = pie.clone().unwrap_or_else(|| pz.tx.t(clave));
                linea(&t, icono, color)
            }
            ClaseBloque::Enlace { url } => linea(url, &mi::LINK, pz.t.enviar),
            ClaseBloque::Subpagina { fila } => {
                let t = format!(
                    "{} · {}",
                    datos.valores.titulo_de(fila).unwrap_or_default(),
                    pz.tx.t("col-bloque-subpagina")
                );
                linea(&t, &mi::DESCRIPTION, color)
            }
            ClaseBloque::VistaEnlazada { .. } => {
                let h = self.pintar_enlazada(pz, x, y, ancho, b, datos.solo_lectura);
                (
                    h + pad,
                    RectF {
                        x,
                        y,
                        ancho,
                        alto: h,
                    },
                )
            }
            ClaseBloque::Desconocido { .. } => linea(
                &pz.tx.t("col-bloque-no-compatible"),
                &mi::MORE_VERT,
                apagado,
            ),
        }
    }

    // ─────────────────────────────── Hacer ───────────────────────────────

    /// Abre la fila como documento.
    pub(super) fn abrir_fila(&mut self, f: &IdFila, _textos: &Catalogo) {
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        if c.estado.filas().fila(f).is_none() {
            return;
        }
        let scroll_vista = match c.documento.take() {
            Some(d) => d.scroll_vista,
            None => c.scroll + self.desfase.take(),
        };
        c.documento = Some(Documento {
            fila: f.clone(),
            bloque: None,
            plegados: BTreeSet::new(),
            scroll_vista,
            apuntes: RefCell::default(),
        });
        c.enfocada = Some(f.clone());
        c.scroll = 0.0;
        c.celda = None;
        c.editando = None;
        c.arrastre = None;
        if matches!(self.foco_campo, Some(Campo::Celda | Campo::Bloque)) {
            self.foco_campo = None;
        }
    }

    pub(super) fn cerrar_fila(&mut self, textos: &Catalogo) {
        if self.foco_campo == Some(Campo::Bloque) {
            self.guardar_bloque(false, textos);
        }
        if self
            .coleccion
            .as_ref()
            .is_some_and(|c| c.plantilla.is_some())
        {
            self.terminar_plantilla(textos);
            return;
        }
        if let Some(c) = self.coleccion.as_mut()
            && let Some(d) = c.documento.take()
        {
            c.scroll = d.scroll_vista;
            c.editando = None;
        }
        if matches!(self.foco_campo, Some(Campo::Celda | Campo::Bloque)) {
            self.foco_campo = None;
        }
    }

    /// Los pedidos del documento.
    pub(super) fn pedido_documento(&mut self, p: PedidoDeVista, textos: &Catalogo) {
        match p {
            PedidoDeVista::CerrarFila => self.cerrar_fila(textos),
            PedidoDeVista::IrAFila(f) => {
                if self.foco_campo == Some(Campo::Bloque) {
                    self.guardar_bloque(false, textos);
                }
                self.abrir_fila(&f, textos);
            }
            PedidoDeVista::CopiarFila => {
                let Some(c) = self.coleccion.as_ref() else {
                    return;
                };
                let Some(id) = c.documento.as_ref().map(|d| d.fila.clone()) else {
                    return;
                };
                let texto = self
                    .con_datos(c, |datos| {
                        datos.filas.fila(&id).map(|f| como_texto(datos, f))
                    })
                    .flatten();
                if let Some(t) = texto {
                    let _ = super::copiar_texto(&t);
                }
            }
            PedidoDeVista::Bloque(a) => self.accion_de_bloque(a, textos),
            _ => {}
        }
    }

    fn cuerpo_abierto(&self) -> Option<(IdFila, Vec<Bloque>)> {
        let c = self.coleccion.as_ref()?;
        let d = c.documento.as_ref()?;
        let f = c.estado.filas().fila(&d.fila)?;
        Some((f.id.clone(), f.cuerpo.clone()))
    }

    fn accion_de_bloque(&mut self, a: AccionDeBloque, textos: &Catalogo) {
        // Lo que se estaba escribiendo se guarda antes de otro gesto.
        if self.foco_campo == Some(Campo::Bloque) && !matches!(&a, AccionDeBloque::Editar(_)) {
            self.guardar_bloque(false, textos);
        }
        let Some((fila, cuerpo_)) = self.cuerpo_abierto() else {
            return;
        };
        let bloque = |id: &IdBloque| cuerpo_.iter().find(|b| b.id == *id).cloned();
        let cambios = match a {
            AccionDeBloque::Editar(id) => {
                if self.foco_campo == Some(Campo::Bloque)
                    && self
                        .coleccion
                        .as_ref()
                        .and_then(|c| c.documento.as_ref())
                        .and_then(|d| d.bloque.as_ref())
                        != Some(&id)
                {
                    self.guardar_bloque(false, textos);
                }
                self.editar_bloque(&id);
                return;
            }
            AccionDeBloque::Nuevo(tras, estilo) => {
                let n =
                    cuerpo::nuevo_texto(&cuerpo_, tras.as_ref(), estilo, &mut azar(), "", false);
                let id = n.id.clone();
                if self.editar_bloques(
                    &fila,
                    vec![pindesk_bases::servicios::CambioBloque::Poner(n)],
                    textos,
                ) {
                    self.editar_bloque(&id);
                }
                return;
            }
            AccionDeBloque::Estilo(id, estilo, aviso) => bloque(&id)
                .map(|b| {
                    vec![pindesk_bases::servicios::CambioBloque::Poner(
                        cuerpo::con_estilo(&b, estilo, aviso),
                    )]
                })
                .unwrap_or_default(),
            AccionDeBloque::Sangrar(id, d) => cuerpo::sangrar(&cuerpo_, &id, d),
            AccionDeBloque::Mover(id, arriba) => cuerpo::mover(&cuerpo_, &id, arriba),
            AccionDeBloque::MoverAntesDe(id, antes) => {
                cuerpo::mover_antes_de(&cuerpo_, &id, antes.as_ref())
            }
            AccionDeBloque::Quitar(id) => cuerpo::quitar(&cuerpo_, &id),
            AccionDeBloque::Duplicar(id) => cuerpo::duplicar(&cuerpo_, &id, &mut azar()),
            AccionDeBloque::Casilla(id, v) => bloque(&id)
                .map(|b| {
                    vec![pindesk_bases::servicios::CambioBloque::Poner(
                        cuerpo::con_hecha(&b, v),
                    )]
                })
                .unwrap_or_default(),
            a @ (AccionDeBloque::NuevaEnlazada(..)
            | AccionDeBloque::VistaEnlazada(..)
            | AccionDeBloque::AltoEnlazada(..)
            | AccionDeBloque::FilaEnlazada(_)) => self.accion_enlazada(a, &cuerpo_, textos),
            AccionDeBloque::FiltroEnlazada(id) => {
                self.filtrar_enlazada(&id, &cuerpo_, textos);
                return;
            }
            AccionDeBloque::Plegar(id) => {
                if let Some(d) = self.coleccion.as_mut().and_then(|c| c.documento.as_mut())
                    && !d.plegados.remove(&id)
                {
                    d.plegados.insert(id);
                }
                return;
            }
        };
        self.editar_bloques(&fila, cambios, textos);
    }

    pub(super) fn editar_bloques(
        &mut self,
        fila: &IdFila,
        cambios: Vec<pindesk_bases::servicios::CambioBloque>,
        textos: &Catalogo,
    ) -> bool {
        let Some(c) = self.coleccion.as_mut() else {
            return false;
        };
        let hecho = c.estado.editar_bloques(fila, cambios);
        if hecho {
            self.despues(textos);
        }
        hecho
    }

    /// Pone el editor de una linea sobre el bloque.
    fn editar_bloque(&mut self, id: &IdBloque) {
        let Some((_, cuerpo_)) = self.cuerpo_abierto() else {
            return;
        };
        let Some(b) = cuerpo_.iter().find(|b| b.id == *id) else {
            return;
        };
        if self
            .coleccion
            .as_ref()
            .is_some_and(|c| c.estado.solo_lectura())
        {
            return;
        }
        let texto = cuerpo::texto_de(b);
        if let Some(d) = self.coleccion.as_mut().and_then(|c| c.documento.as_mut()) {
            d.bloque = Some(id.clone());
        }
        if let Some(c) = self.coleccion.as_mut() {
            c.editando = None;
        }
        let caja = self.caja(&Campo::Bloque);
        caja.poner_texto(&texto);
        self.foco_campo = Some(Campo::Bloque);
    }

    /// Guarda lo escrito en el bloque; `seguir` (Intro) abre uno nuevo
    /// debajo (una lista sigue siendo lista; una vacia vuelve a parrafo).
    pub(super) fn guardar_bloque(&mut self, seguir: bool, textos: &Catalogo) {
        let texto = self.texto_de(&Campo::Bloque);
        let Some(id) = self
            .coleccion
            .as_mut()
            .and_then(|c| c.documento.as_mut())
            .and_then(|d| d.bloque.take())
        else {
            return;
        };
        self.foco_campo = None;
        let Some((fila, cuerpo_)) = self.cuerpo_abierto() else {
            return;
        };
        let Some(b) = cuerpo_.iter().find(|b| b.id == id).cloned() else {
            return;
        };
        let estilo = match &b.clase {
            ClaseBloque::Texto { estilo, .. } => Some(*estilo),
            _ => None,
        };
        let sigue_lista = matches!(
            estilo,
            Some(EstiloTexto::Lista | EstiloTexto::Numerada | EstiloTexto::Casilla)
        );
        if seguir && texto.is_empty() && sigue_lista {
            // Intro en una lista vacia: termina la lista.
            let n = cuerpo::con_estilo(&b, EstiloTexto::Parrafo, false);
            self.editar_bloques(
                &fila,
                vec![pindesk_bases::servicios::CambioBloque::Poner(n)],
                textos,
            );
            self.editar_bloque(&id);
            return;
        }
        let mut cambios = Vec::new();
        if cuerpo::texto_de(&b) != texto {
            cambios.push(pindesk_bases::servicios::CambioBloque::Poner(
                cuerpo::con_texto(&b, &texto),
            ));
        }
        let mut nuevo = None;
        if seguir {
            let con_cambio = cuerpo::aplicar(&cuerpo_, &cambios);
            let e = if sigue_lista {
                estilo.unwrap_or(EstiloTexto::Parrafo)
            } else {
                EstiloTexto::Parrafo
            };
            // Detras del bloque y de sus hijos, con su sangria.
            let n = cuerpo::nuevo_texto(&con_cambio, Some(&id), e, &mut azar(), "", false);
            nuevo = Some(n.id.clone());
            cambios.push(pindesk_bases::servicios::CambioBloque::Poner(n));
        }
        if !cambios.is_empty() {
            self.editar_bloques(&fila, cambios, textos);
        }
        if let Some(n) = nuevo {
            self.editar_bloque(&n);
        }
    }

    /// Las teclas especiales del editor de un bloque. `true` si la uso.
    pub(super) fn tecla_de_bloque(&mut self, vk: u32, shift: bool, textos: &Catalogo) -> bool {
        let Some(id) = self
            .coleccion
            .as_ref()
            .and_then(|c| c.documento.as_ref())
            .and_then(|d| d.bloque.clone())
        else {
            return false;
        };
        match vk {
            VK_TAB => {
                self.guardar_bloque(false, textos);
                self.accion_de_bloque(
                    AccionDeBloque::Sangrar(id.clone(), if shift { -1 } else { 1 }),
                    textos,
                );
                self.editar_bloque(&id);
                true
            }
            VK_ATRAS if self.texto_de(&Campo::Bloque).is_empty() => {
                let Some((fila, cuerpo_)) = self.cuerpo_abierto() else {
                    return false;
                };
                let vis = cuerpo::visibles(&cuerpo_);
                let i = vis.iter().position(|b| b.id == id);
                let anterior = i.and_then(|i| i.checked_sub(1)).map(|i| vis[i].id.clone());
                if let Some(d) = self.coleccion.as_mut().and_then(|c| c.documento.as_mut()) {
                    d.bloque = None;
                }
                self.foco_campo = None;
                self.editar_bloques(&fila, cuerpo::quitar(&cuerpo_, &id), textos);
                if let Some(a) = anterior {
                    self.editar_bloque(&a);
                }
                true
            }
            VK_ARRIBA | VK_ABAJO => {
                let Some((_, cuerpo_)) = self.cuerpo_abierto() else {
                    return false;
                };
                let plegados = self
                    .coleccion
                    .as_ref()
                    .and_then(|c| c.documento.as_ref())
                    .map(|d| d.plegados.clone())
                    .unwrap_or_default();
                let ver = cuerpo::a_la_vista(&cuerpo::visibles(&cuerpo_), &plegados);
                let Some(i) = ver.iter().position(|b| b.id == id) else {
                    return false;
                };
                let otro = if vk == VK_ARRIBA {
                    i.checked_sub(1).and_then(|j| ver.get(j))
                } else {
                    ver.get(i + 1)
                };
                let Some(otro) = otro
                    .filter(|b| matches!(b.clase, ClaseBloque::Texto { .. }))
                    .map(|b| b.id.clone())
                else {
                    return false;
                };
                self.guardar_bloque(false, textos);
                self.editar_bloque(&otro);
                true
            }
            _ => false,
        }
    }

    /// Soltar un bloque arrastrado: delante del bloque bajo el raton.
    pub(super) fn soltar_bloque(&mut self, id: &IdBloque, centro: f32, textos: &Catalogo) {
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        let Some(d) = c.documento.as_ref() else {
            return;
        };
        let Some(f) = c.estado.filas().fila(&d.fila) else {
            return;
        };
        let ver = cuerpo::a_la_vista(&cuerpo::visibles(&f.cuerpo), &d.plegados);
        let huecos: Vec<Hueco> = d
            .apuntes
            .borrow()
            .bloques
            .iter()
            .map(|(b, r)| Hueco {
                id: b.clone(),
                arriba: r.y,
                abajo: r.y + r.alto,
            })
            .collect();
        if let Some(antes) = cuerpo::soltar_bloque(&ver, &huecos, id, centro) {
            self.accion_de_bloque(AccionDeBloque::MoverAntesDe(id.clone(), antes), textos);
        }
    }
}

/// El menu de un bloque (el boton derecho).
fn menu_de_bloque(pz: &Pz, b: &Bloque, vis: &[Bloque], i: usize) -> Vec<OpcionDeMenu> {
    let id = &b.id;
    let op = |clave: &str, a: AccionDeBloque| OpcionDeMenu {
        texto: pz.tx.t(clave),
        marcada: false,
        accion: Accion::Vista(PedidoDeVista::Bloque(a)),
    };
    let mut l = vec![op(
        "col-fila-insertar-debajo",
        AccionDeBloque::Nuevo(Some(id.clone()), EstiloTexto::Parrafo),
    )];
    l.push(OpcionDeMenu {
        texto: pz.tx.t("col-bloque-comentar"),
        marcada: false,
        accion: Accion::Encima(Box::new(super::conectores::AccionEncima::Comentarios(
            id.clone(),
        ))),
    });
    if i > 0 {
        l.push(op("col-subir", AccionDeBloque::Mover(id.clone(), true)));
    }
    if cuerpo::fin_de_hijos(vis, i) + 1 < vis.len() {
        l.push(op("col-bajar", AccionDeBloque::Mover(id.clone(), false)));
    }
    l.push(op(
        "col-bloque-sangrar",
        AccionDeBloque::Sangrar(id.clone(), 1),
    ));
    if b.sangria > 0 {
        l.push(op(
            "col-bloque-quitar-sangria",
            AccionDeBloque::Sangrar(id.clone(), -1),
        ));
    }
    if let ClaseBloque::Texto { estilo, hecha, .. } = &b.clase {
        if *estilo == EstiloTexto::Casilla {
            let hecha = *hecha == Some(true);
            l.push(op(
                if hecha {
                    "col-bloque-desmarcar"
                } else {
                    "col-bloque-marcar"
                },
                AccionDeBloque::Casilla(id.clone(), !hecha),
            ));
        }
        let aviso = cuerpo::aviso_de(b).is_some();
        for (e, av, clave) in ESTILOS {
            if e == *estilo && av == aviso {
                continue;
            }
            l.push(OpcionDeMenu {
                texto: format!("{} → {}", pz.tx.t("col-bloque-convertir"), pz.tx.t(clave)),
                marcada: false,
                accion: Accion::Vista(PedidoDeVista::Bloque(AccionDeBloque::Estilo(
                    id.clone(),
                    e,
                    av,
                ))),
            });
        }
    }
    l.push(op("col-win-duplicar", AccionDeBloque::Duplicar(id.clone())));
    l.push(op("col-bloque-borrar", AccionDeBloque::Quitar(id.clone())));
    l
}
