//! **El punto de enganche de las vistas** (`PintorDeVista.kt`, PT5 → PT6).
//! Cada tipo de vista (tabla, tablero, lista, galeria, calendario,
//! cronograma, grafico) lo pintara su propio modulo: implementa
//! [`PintorDeVista`] y se registra en [`RegistroDePintores`] al crear Mesa.
//!
//! La pantalla de la coleccion pone encima la cabecera, las pestanas, la
//! barra (buscar, «Ver», deshacer, «+») y la barra de seleccion; el pintor
//! solo dibuja las filas que le llegan en [`DatosDeVista::resultado`] (ya
//! filtradas, buscadas, ordenadas y agrupadas por el motor) y pide todo
//! cambio apuntando un [`PedidoDeVista`] en la zona que lo hace (nunca
//! escribe en el repositorio por su cuenta: asi cada gesto entra en
//! deshacer). Mientras un tipo no tenga pintor se usa [`PintorDeListaMinima`].
//!
//! Reglas (§9, §11.4, §12.1): nada de consultas dentro (los datos de cada
//! fila con `datos.filas.fila(id)`); filas de al menos 40 px a escala 100;
//! en modo seleccion pulsar = [`PedidoDeVista::Alternar`]; Ctrl+clic empieza
//! la seleccion y el doble clic abre la fila.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use pindesk_bases::consultas::{GrupoResultado, ResultadoConsulta};
use pindesk_bases::fecha::Dia;
use pindesk_bases::formateador::Formateador;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::InstantaneaFilas;
use pindesk_render::RectF;

use super::{Accion, Pz};

/// Lo que recibe un pintor, de solo lectura.
pub(super) struct DatosDeVista<'a> {
    pub base: &'a Base,
    pub vista: &'a Vista,
    pub resultado: &'a ResultadoConsulta,
    pub filas: &'a InstantaneaFilas,
    pub seleccion: &'a BTreeSet<IdFila>,
    pub seleccionando: bool,
    pub solo_lectura: bool,
    pub busqueda: Option<&'a str>,
    pub formateador: &'a Formateador,
    pub hoy: Dia,
    /// La fila con el foco (el ultimo clic), resaltada.
    pub enfocada: Option<&'a IdFila>,
}

/// **Lo que un pintor puede pedir** (`AccionesDeVista`): la pantalla lo hace
/// con el estado de la coleccion, y entra en deshacer.
#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)] // los de editar en su sitio los usaran los pintores de PT6
pub(in super::super) enum PedidoDeVista {
    /// Un clic en la fila: en modo seleccion la alterna; si no, la enfoca
    /// (y el doble clic la abre, PT7).
    Fila(IdFila),
    /// Ctrl+clic o la casilla: entra en modo seleccion con esa fila.
    Alternar(IdFila),
    /// Editar un valor en su sitio. Nada = vaciar.
    PonerValor(IdFila, IdProp, Option<Valor>),
    /// Una fila nueva con lo que fija la vista.
    CrearFila(BTreeMap<IdProp, Valor>),
    /// Abrir el editor de la propiedad; nada = una nueva.
    EditarPropiedad(Option<IdProp>),
    /// Plegar o desplegar un grupo (se guarda en la vista).
    PlegarGrupo(String, bool),
}

/// Un pintor de un tipo de vista.
pub(super) trait PintorDeVista {
    fn tipo(&self) -> TipoVista;
    /// Pinta la vista en `zona`, corrida `scroll` px hacia arriba, y apunta
    /// sus zonas con `pz`. Devuelve lo que mide de alto todo lo pintable
    /// (para el tope del scroll).
    fn pintar(&self, pz: &Pz, zona: RectF, datos: &DatosDeVista, scroll: f32) -> f32;
}

/// **El registro de pintores**: uno por tipo; el ultimo que se registra
/// manda. Sin ninguno para un tipo, [`RegistroDePintores::de`] da la lista
/// minima.
#[derive(Default)]
pub(super) struct RegistroDePintores {
    pintores: HashMap<TipoVista, Box<dyn PintorDeVista>>,
}

#[allow(dead_code)] // registrar/quitar/tiene son para PT6
impl RegistroDePintores {
    pub fn registrar(&mut self, p: Box<dyn PintorDeVista>) {
        self.pintores.insert(p.tipo(), p);
    }
    pub fn quitar(&mut self, tipo: TipoVista) {
        self.pintores.remove(&tipo);
    }
    pub fn tiene(&self, tipo: TipoVista) -> bool {
        self.pintores.contains_key(&tipo)
    }
    pub fn de(&self, tipo: TipoVista) -> &dyn PintorDeVista {
        self.pintores
            .get(&tipo)
            .map_or(&PintorDeListaMinima as &dyn PintorDeVista, |p| p.as_ref())
    }
}

/// Lo que va en la lista, ya aplanado: cabeceras de grupo y filas.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Elemento<'a> {
    Cabecera(&'a GrupoResultado, usize),
    DeFila(&'a IdFila),
}

pub(super) fn aplanar(grupos: &[GrupoResultado]) -> Vec<Elemento<'_>> {
    fn rec<'a>(g: &'a GrupoResultado, nivel: usize, r: &mut Vec<Elemento<'a>>) {
        if g.clave != GrupoResultado::SIN_GRUPO {
            r.push(Elemento::Cabecera(g, nivel));
        }
        if g.subgrupos.is_empty() {
            r.extend(g.filas.iter().map(Elemento::DeFila));
        } else {
            for s in &g.subgrupos {
                rec(s, nivel + 1, r);
            }
        }
    }
    let mut r = Vec::new();
    for g in grupos {
        rec(g, 0, &mut r);
    }
    r
}

/// **La vista minima** (`PintorDeListaMinima`): el titulo y hasta tres
/// propiedades por fila, con sus grupos. Sirve para cualquier tipo de vista
/// mientras PT6 no registre el suyo. No es la «Lista» de verdad (§9.3).
pub(super) struct PintorDeListaMinima;

pub(super) const ALTO_FILA: f32 = 52.0;
pub(super) const ALTO_CABECERA: f32 = 36.0;

impl PintorDeVista for PintorDeListaMinima {
    fn tipo(&self) -> TipoVista {
        TipoVista::Lista
    }

    fn pintar(&self, pz: &Pz, zona: RectF, datos: &DatosDeVista, scroll: f32) -> f32 {
        let e = pz.e;
        let titulo = datos.base.titulo();
        let mostrar: Vec<&Propiedad> = datos
            .vista
            .visibles
            .iter()
            .filter_map(|c| datos.base.propiedad(&c.prop))
            .filter(|p| p.borrada.is_none() && p.tipo != TipoProp::Titulo)
            .take(3)
            .collect();
        let elementos = aplanar(&datos.resultado.grupos);
        let mut y = zona.y - scroll;
        for el in &elementos {
            let alto = match el {
                Elemento::Cabecera(..) => ALTO_CABECERA * e,
                Elemento::DeFila(_) => ALTO_FILA * e,
            };
            let r = RectF {
                x: zona.x,
                y,
                ancho: zona.ancho,
                alto,
            };
            y += alto;
            if r.y + r.alto < zona.y || r.y > zona.y + zona.alto {
                continue;
            }
            match el {
                Elemento::Cabecera(g, nivel) => {
                    pz.p.rellenar(r, pz.t.buscador);
                    let texto = super::textos::con(
                        pz.tx,
                        "col-grupo-con-n",
                        &[
                            super::textos::t(&g.etiqueta),
                            super::textos::n(g.filas.len()),
                        ],
                    );
                    let x = r.x + (16.0 + 16.0 * *nivel as f32) * e;
                    pz.texto_centrado(
                        &texto,
                        x,
                        r,
                        13.0 * e,
                        r.ancho - x + r.x - 8.0 * e,
                        pz.t.texto,
                    );
                }
                Elemento::DeFila(id) => {
                    let Some(f) = datos.filas.fila(id) else {
                        continue;
                    };
                    pintar_fila(pz, r, f, titulo, &mostrar, datos);
                }
            }
        }
        elementos
            .iter()
            .map(|el| match el {
                Elemento::Cabecera(..) => ALTO_CABECERA * e,
                Elemento::DeFila(_) => ALTO_FILA * e,
            })
            .sum()
    }
}

fn pintar_fila(
    pz: &Pz,
    r: RectF,
    f: &Fila,
    titulo: Option<&Propiedad>,
    mostrar: &[&Propiedad],
    datos: &DatosDeVista,
) {
    let e = pz.e;
    let elegida = datos.seleccion.contains(&f.id);
    let enfocada = datos.enfocada == Some(&f.id);
    let fondo = if elegida {
        Some(pz.t.fila_elegida)
    } else if enfocada || pz.sobre(r) {
        Some(pz.t.fila_sobre)
    } else {
        None
    };
    if let Some(c) = fondo {
        pz.p.rellenar(r, c);
    }
    let (texto, apagado) = if elegida {
        (pz.t.texto_elegido, pz.t.texto_elegido)
    } else {
        (pz.t.texto, pz.t.apagado)
    };
    pz.p.linea(
        (r.x + 16.0 * e, r.y + r.alto - 0.5),
        (r.x + r.ancho, r.y + r.alto - 0.5),
        1.0,
        super::super::con_alfa(pz.t.separador, 0.6),
    );
    let mut x = r.x + 16.0 * e;
    if datos.seleccionando {
        let lado = 20.0 * e;
        let caja = RectF {
            x,
            y: r.y + (r.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        };
        let icono = if elegida {
            &super::super::mi::CHECK_BOX
        } else {
            &super::super::mi::CHECK_BOX_OUTLINE_BLANK
        };
        pz.p.icono(icono, caja, texto);
        x += lado + 10.0 * e;
    }
    let nombre = titulo
        .and_then(|p| match f.valores.get(&p.id) {
            Some(Valor::Texto(t)) if !t.trim().is_empty() => Some(t.clone()),
            _ => None,
        })
        .unwrap_or_else(|| pz.tx.t("col-fmt-sin-titulo"));
    let ancho = (r.x + r.ancho - x - 12.0 * e).max(0.0);
    pz.p.texto_linea(&nombre, x, r.y + 7.0 * e, 14.0 * e, ancho, texto);
    // Los valores en pequeno: las opciones como fichas de color; lo demas
    // en texto con el formateador.
    let mut vx = x;
    let vy = r.y + 29.0 * e;
    for p in mostrar {
        let Some(v) = f.valores.get(&p.id) else {
            continue;
        };
        if vx > r.x + r.ancho - 40.0 * e {
            break;
        }
        let ops = p.opciones();
        let resto = r.x + r.ancho - vx - 12.0 * e;
        match (v, ops) {
            (Valor::Opcion(id), Some(o)) => {
                if let Some(op) = o.opcion(id) {
                    vx = pz.ficha(&op.nombre, op.color, vx, vy, resto) + 6.0 * e;
                }
            }
            (Valor::Opciones(ids), Some(o)) => {
                let vivas: Vec<_> = o
                    .vivas()
                    .into_iter()
                    .filter(|x| ids.contains(&x.id))
                    .collect();
                for op in vivas.iter().take(2) {
                    vx = pz.ficha(&op.nombre, op.color, vx, vy, r.x + r.ancho - vx - 12.0 * e)
                        + 4.0 * e;
                }
                if vivas.len() > 2 {
                    let mas = format!("+{}", vivas.len() - 2);
                    pz.p.texto(&mas, vx, vy, 12.0 * e, apagado);
                    vx += pz.p.medir_texto(&mas, 12.0 * e).0 + 6.0 * e;
                }
            }
            _ => {
                let t = datos.formateador.valor(p, Some(v), &datos.hoy, &|_| None);
                if t.is_empty() {
                    continue;
                }
                let tam = 12.0 * e;
                let w = pz.p.medir_texto(&t, tam).0.min(resto.min(220.0 * e));
                pz.p.texto_linea(&t, vx, vy, tam, w, apagado);
                vx += w + 12.0 * e;
            }
        }
    }
    pz.zona(r, Accion::Vista(PedidoDeVista::Fila(f.id.clone())));
}
