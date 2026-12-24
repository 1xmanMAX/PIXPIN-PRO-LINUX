//! **La vista Tabla** (PT6a, §9.1, maqueta 01): `PintorDeTabla.kt` y
//! `PiezasDeTabla.kt` de Android, a la manera del escritorio. La logica es
//! la de `pindesk_bases::interfaz::tabla` (columnas fijas y moviles,
//! ventana de columnas, lista plana con grupos y «+ Nueva», teclado).
//!
//! - Cabecera fija arriba y pie fijo abajo; las columnas fijas no se mueven
//!   de lado y las demas si (rueda con Mayus o rueda horizontal). Solo se
//!   pintan las columnas de la ventana y las filas que entran.
//! - Clic en la cabecera (o boton derecho): ordenar, ancho, fijar, mover,
//!   ocultar, editar la propiedad. El borde derecho de la cabecera se
//!   arrastra para cambiar el ancho (se guarda al soltar). La columna «+»
//!   anade una propiedad.
//! - Clic en una celda: la hace activa; otro clic la edita (en el titulo,
//!   abre la fila). Ctrl+clic elige la fila. Boton derecho en una fila:
//!   abrir, seleccionar, editar.
//! - Teclado (D8): flechas, Tab/Mayus+Tab, Inicio/Fin, Intro o F2 (editar;
//!   en la casilla, cambiarla), Ctrl+Intro (abrir la fila), Supr (vaciar),
//!   Ctrl+C (el texto de la celda), Ctrl+V (texto convertido al tipo).
//! - El pie: el calculo de cada columna; un clic lo elige.
//! - Mesa v3: los archivos como fichas («+ Adjuntar» si no hay), la fecha
//!   corta, el nombre abre la fila, y con la vista en orden manual cada fila
//!   lleva su asa para arrastrarla a otro sitio.

use pindesk_accesible::{Papel, Zona as Dicha, apuntando};
use std::cell::RefCell;
use std::collections::BTreeMap;

use pindesk_bases::consultas::GrupoResultado;
use pindesk_bases::interfaz::colocar::colocar;
use pindesk_bases::interfaz::tabla::{self, Celda, Columnas, ElementoDeTabla, Tecla};
use pindesk_bases::modelo::*;
use pindesk_render::RectF;

use super::conectores::{AccionEncima, Confirmacion};
use super::hojas::Desplegable;
use super::pintores::{Agarre, Arrastre, DatosDeVista, PedidoDeVista, PintorDeVista};
use super::textos::{con, n, t};
use super::{Accion, OpcionDeMenu, Pz, celdas, con_alfa};

const ALTO_CABECERA: f32 = 40.0;
const ALTO_GRUPO: f32 = 40.0;
const ALTO_NUEVA: f32 = 40.0;
const ALTO_PIE: f32 = 36.0;
/// El borde de la cabecera que se arrastra (px a escala 100).
const BORDE: f32 = 6.0;
/// El hueco del asa de reordenar, delante de las columnas.
const ANCHO_ASA: i32 = 24;

const VK_TAB: u32 = 0x09;
const VK_ENTRAR: u32 = 0x0D;
const VK_RETROCESO: u32 = 0x08;
const VK_FIN: u32 = 0x23;
const VK_INICIO: u32 = 0x24;
const VK_IZQ: u32 = 0x25;
const VK_ARRIBA: u32 = 0x26;
const VK_DER: u32 = 0x27;
const VK_ABAJO: u32 = 0x28;
const VK_SUPR: u32 = 0x2E;
const VK_C: u32 = 0x43;
const VK_V: u32 = 0x56;
const VK_F2: u32 = 0x71;

/// Lo que se apunto al pintar el ultimo fotograma.
#[derive(Default)]
struct Apuntes {
    /// La escala del ultimo fotograma.
    e: f32,
    /// El ancho de la tabla en px a escala 100 (para las fijas).
    ancho: i32,
    tope_x: f32,
    cajas: Vec<(IdFila, IdProp, RectF)>,
    /// El arrastre de una fila en marcha: las filas de su tramo, la que se
    /// mueve y el sitio donde caeria.
    movida: Option<(Vec<IdFila>, usize, usize)>,
}

#[derive(Default)]
pub(super) struct PintorDeTabla {
    apuntes: RefCell<Apuntes>,
}

/// El alto de las filas: el de la vista, y al menos el de dos fichas si se
/// ve alguna columna de archivos.
fn alto_fila(v: &Vista, cols: &Columnas) -> f32 {
    let puesto = match &v.opciones {
        OpcionesVista::Tabla { altura_fila, .. } => (*altura_fila).max(40),
        _ => 52,
    };
    let con_archivos = cols.todas().any(|c| c.prop.tipo == TipoProp::Archivos);
    if con_archivos {
        puesto.max(tabla::ALTO_CON_ARCHIVOS) as f32
    } else {
        puesto as f32
    }
}

/// Si las filas se pueden mover a mano ahora mismo.
fn se_reordena(datos: &DatosDeVista) -> bool {
    !datos.solo_lectura
        && !datos.seleccionando
        && !datos.base.id.es_del_sistema()
        && tabla::a_mano(datos.base, datos.vista)
}

/// Si se pueden crear filas (en las bases del sistema, no).
fn puede_crear(datos: &DatosDeVista) -> bool {
    !datos.solo_lectura && !datos.base.id.es_del_sistema()
}

/// Mover la fila `fila` al sitio `a` de su tramo, como un paso de deshacer.
fn mover_a(
    datos: &DatosDeVista,
    tramo: &[IdFila],
    fila: &IdFila,
    a: usize,
) -> Option<PedidoDeVista> {
    let de = tramo.iter().position(|f| f == fila)?;
    if a == de || a >= tramo.len() {
        return None;
    }
    let mut azar = pindesk_bases::repositorio::Azar::new(super::reloj_ms() as u64);
    let ordenes = colocar(tramo, &datos.vista.manual, fila, a, &mut azar);
    (!ordenes.is_empty()).then(|| PedidoDeVista::MoverFila {
        fila: fila.clone(),
        valores: BTreeMap::new(),
        ordenes: ordenes.into_iter().map(|(f, o)| (f, Some(o))).collect(),
    })
}

/// Las filas del tramo del elemento `i` y el sitio de el en ellas.
fn tramo_de(elementos: &[ElementoDeTabla], i: usize) -> Option<(Vec<IdFila>, usize, usize)> {
    let t = tabla::tramo(elementos, i)?;
    let inicio = *t.start();
    let filas = elementos[t]
        .iter()
        .filter_map(|x| match x {
            ElementoDeTabla::DeFila { id, .. } => Some(id.clone()),
            _ => None,
        })
        .collect();
    Some((filas, i - inicio, inicio))
}

fn alto_de(el: &ElementoDeTabla, fila: f32) -> f32 {
    match el {
        ElementoDeTabla::Cabecera { .. } => ALTO_GRUPO,
        ElementoDeTabla::DeFila { .. } => fila,
        ElementoDeTabla::Anadir { .. } => ALTO_NUEVA,
    }
}

/// La vista con el ancho que lleva el arrastre de un borde.
fn vista_viva(datos: &DatosDeVista, e: f32) -> Vista {
    match datos.arrastre {
        Some(Arrastre {
            agarre: Agarre::BordeColumna(p, ancho),
            activo: true,
            ..
        }) => {
            let a = datos.arrastre.expect("hay");
            tabla::con_ancho(datos.vista, datos.base, p, ancho + (a.dx() / e) as i32)
        }
        _ => datos.vista.clone(),
    }
}

impl PintorDeVista for PintorDeTabla {
    fn tipo(&self) -> TipoVista {
        TipoVista::Tabla
    }

    fn tope_x(&self) -> f32 {
        self.apuntes.borrow().tope_x
    }

    fn caja_de(&self, fila: &IdFila, prop: &IdProp) -> Option<RectF> {
        self.apuntes
            .borrow()
            .cajas
            .iter()
            .find(|(f, p, _)| f == fila && p == prop)
            .map(|x| x.2)
    }

    fn soltar(&self, a: &Arrastre, datos: &DatosDeVista) -> Option<PedidoDeVista> {
        match &a.agarre {
            Agarre::BordeColumna(p, ancho) => {
                let e = self.escala();
                let v = tabla::con_ancho(datos.vista, datos.base, p, ancho + (a.dx() / e) as i32);
                Some(PedidoDeVista::CambiarVista(Box::new(v)))
            }
            Agarre::FilaDeTabla(f, _) => {
                let (tramo, _, destino) = self.apuntes.borrow_mut().movida.take()?;
                mover_a(datos, &tramo, f, destino)
            }
            _ => None,
        }
    }

    fn tecla(
        &self,
        vk: u32,
        shift: bool,
        ctrl: bool,
        datos: &DatosDeVista,
    ) -> Option<Vec<PedidoDeVista>> {
        let ancho = self.apuntes.borrow().ancho;
        let cols = tabla::columnas(datos.base, datos.vista, ancho.max(1), datos.seleccionando);
        let lista: Vec<&Columna> = cols.todas().collect();
        let elementos =
            tabla::aplanar(datos.resultado, datos.base, datos.vista, puede_crear(datos));
        let actual = datos.celda.and_then(|(f, p)| {
            let el = elementos
                .iter()
                .position(|x| matches!(x, ElementoDeTabla::DeFila { id, .. } if id == f))?;
            let col = lista.iter().position(|c| &c.prop.id == p)?;
            Some(Celda {
                elemento: el,
                columna: col,
            })
        });
        let celda_de = |c: Celda| -> Option<(IdFila, IdProp)> {
            match elementos.get(c.elemento)? {
                ElementoDeTabla::DeFila { id, .. } => {
                    Some((id.clone(), lista.get(c.columna)?.prop.id.clone()))
                }
                _ => None,
            }
        };
        let mover = |t: Tecla| -> Option<Vec<PedidoDeVista>> {
            let c = tabla::mover(actual, t, &elementos, lista.len())?;
            let (f, p) = celda_de(c)?;
            Some(vec![PedidoDeVista::Celda(f, p)])
        };
        match (vk, ctrl) {
            (VK_ARRIBA, false) => mover(Tecla::Arriba),
            (VK_ABAJO, false) => mover(Tecla::Abajo),
            (VK_IZQ, false) => mover(Tecla::Izquierda),
            (VK_DER, false) => mover(Tecla::Derecha),
            (VK_TAB, false) if shift => mover(Tecla::TabAtras),
            (VK_TAB, false) => mover(Tecla::Tab),
            (VK_INICIO, false) => mover(Tecla::Inicio),
            (VK_FIN, false) => mover(Tecla::Fin),
            (VK_ENTRAR, true) => {
                let (f, _) = datos.celda?;
                Some(vec![PedidoDeVista::Abrir(f.clone())])
            }
            (VK_ENTRAR, false) if shift => {
                let (f, _) = datos.celda?;
                Some(vec![PedidoDeVista::Abrir(f.clone())])
            }
            (VK_ENTRAR | VK_F2, false) => {
                let (f, p) = datos.celda?;
                Some(vec![PedidoDeVista::EditarCelda(f.clone(), p.clone())])
            }
            (VK_SUPR | VK_RETROCESO, false) if datos.seleccion.is_empty() => {
                let (f, p) = datos.celda?;
                let prop = datos.base.propiedad(p)?;
                if prop.tipo.es_de_solo_lectura() || datos.solo_lectura {
                    return Some(Vec::new());
                }
                Some(vec![PedidoDeVista::PonerValor(f.clone(), p.clone(), None)])
            }
            (VK_C, true) => {
                let (f, p) = datos.celda?;
                let fila = datos.filas.fila(f)?;
                let prop = datos.base.propiedad(p)?;
                let texto = datos.valores.texto(fila, prop);
                let _ = super::copiar_texto(&texto);
                Some(Vec::new())
            }
            (VK_V, true) => {
                let (f, p) = datos.celda?;
                if datos.solo_lectura {
                    return Some(Vec::new());
                }
                let texto = super::leer_texto()?;
                Some(vec![PedidoDeVista::Pegar(f.clone(), p.clone(), texto)])
            }
            _ => None,
        }
    }

    fn pintar(&self, pz: &Pz, zona: RectF, datos: &DatosDeVista, scroll: f32) -> f32 {
        let e = pz.e;
        let vista = vista_viva(datos, e);
        let base = datos.base;
        let ancho_logico = (zona.ancho / e) as i32;
        let cols = tabla::columnas(base, &vista, ancho_logico, datos.seleccionando);
        let casilla = if datos.seleccionando {
            tabla::ANCHO_CASILLA as f32 * e
        } else if se_reordena(datos) {
            ANCHO_ASA as f32 * e
        } else {
            0.0
        };
        let x_fijas = zona.x + casilla;
        let x_moviles = x_fijas + cols.ancho_fijas() as f32 * e;
        let visible = (zona.x + zona.ancho - x_moviles).max(0.0);
        let tope_x = cols.desplazamiento_maximo(visible / e, tabla::ANCHO_MAS) * e;
        let sx = datos.scroll_x.clamp(0.0, tope_x);
        let ventana = cols.ventana(sx / e, visible / e, 1);
        let moviles: Vec<&Columna> = match &ventana {
            Some(w) => cols.moviles[w.clone()].iter().collect(),
            None => Vec::new(),
        };
        {
            let mut a = self.apuntes.borrow_mut();
            a.ancho = ancho_logico;
            a.e = e;
            a.tope_x = tope_x;
            a.cajas.clear();
            a.movida = None;
        }
        let geo = Geo {
            e,
            x_fijas,
            x_moviles,
            sx,
            zona,
            casilla,
            columnas: if apuntando() {
                cols.todas().map(|c| c.prop.id.clone()).collect()
            } else {
                Vec::new()
            },
            fila: std::cell::Cell::new(0),
        };
        let elementos = tabla::aplanar(datos.resultado, base, &vista, puede_crear(datos));
        let fila_alto = alto_fila(&vista, &cols);
        let alto_total: f32 = elementos.iter().map(|x| alto_de(x, fila_alto) * e).sum();
        // El cuerpo, entre la cabecera y el pie.
        let cuerpo = RectF {
            x: zona.x,
            y: zona.y + ALTO_CABECERA * e,
            ancho: zona.ancho,
            alto: (zona.alto - (ALTO_CABECERA + ALTO_PIE) * e).max(0.0),
        };
        let _tabla = pz.p.abrir_grupo(|| {
            let filas = elementos
                .iter()
                .filter(|x| matches!(x, ElementoDeTabla::DeFila { .. }))
                .count();
            Dicha::nueva(Papel::Tabla, zona)
                .clave("tabla")
                .nombre(vista.nombre.as_str())
                .medidas(filas + 1, geo.columnas.len())
        });
        // Una fila en el aire: donde caeria y cuanto se corre cada una.
        let movida = self.fila_en_el_aire(&elementos, datos, cuerpo.y - scroll, fila_alto * e, e);
        pz.p.con_recorte(cuerpo, |_| {
            let mut y = cuerpo.y - scroll;
            let mut encima = None;
            for (i, el) in elementos.iter().enumerate() {
                if matches!(el, ElementoDeTabla::DeFila { .. }) {
                    geo.fila.set(geo.fila.get() + 1);
                }
                let alto = alto_de(el, fila_alto) * e;
                let mut r = RectF {
                    x: zona.x,
                    y,
                    ancho: zona.ancho,
                    alto,
                };
                y += alto;
                if let Some(m) = &movida
                    && i >= m.inicio
                    && i < m.inicio + m.cuantas
                {
                    let k = i - m.inicio;
                    if k == m.desde {
                        encima = Some((el, r));
                        continue;
                    }
                    r.y += tabla::corrimiento(k, m.desde, m.destino) as f32 * alto;
                }
                if r.y + r.alto < cuerpo.y || r.y > cuerpo.y + cuerpo.alto {
                    continue;
                }
                match el {
                    ElementoDeTabla::Cabecera {
                        grupo,
                        nivel,
                        plegado,
                        ..
                    } => self.pintar_grupo(
                        pz, r, grupo, *nivel, *plegado, &vista, &cols, &moviles, &geo, datos,
                    ),
                    ElementoDeTabla::DeFila { id, clave, .. } => {
                        if let Some(f) = datos.filas.fila(id) {
                            pz.zona_derecha(r, || {
                                let tramo = tramo_de(&elementos, i);
                                let tramo = tramo.as_ref().map(|t| (t.0.as_slice(), t.1));
                                Accion::Menu(menu_de_fila_en(pz, f, datos, tramo))
                            });
                            self.pintar_fila(pz, r, f, &cols, &moviles, &geo, datos);
                            self.pintar_asa(pz, r, f, clave, &geo, datos);
                        }
                    }
                    ElementoDeTabla::Anadir { valores, .. } => {
                        let sobre = pz.sobre(r);
                        if sobre {
                            pz.p.rellenar(r, pz.t.fila_sobre);
                        }
                        let texto = pz.tx.t("col-nueva-fila");
                        pz.texto_centrado(
                            &format!("+  {texto}"),
                            x_fijas + 12.0 * e,
                            r,
                            13.0 * e,
                            300.0 * e,
                            pz.t.apagado,
                        );
                        pz.zona(r, Accion::Vista(PedidoDeVista::CrearFila(valores.clone())));
                    }
                }
            }
            if let (Some(m), Some((ElementoDeTabla::DeFila { id, .. }, r))) = (&movida, encima) {
                // El hueco donde caeria y, encima, la fila que se lleva.
                let hueco = RectF {
                    y: cuerpo.y - scroll + m.y_tramo + m.destino as f32 * r.alto,
                    ..r
                };
                pz.p.rellenar(hueco, con_alfa(pz.t.enviar, 0.08));
                pz.p.trazar_discontinuo(hueco, 1.5 * e, pz.t.enviar);
                if let Some(f) = datos.filas.fila(id) {
                    let r = RectF { y: m.y, ..r };
                    self.pintar_fila(pz, r, f, &cols, &moviles, &geo, datos);
                    pz.p.trazar(r, 1.5 * e, pz.t.enviar);
                }
            }
            if datos.resultado.total == 0 && puede_crear(datos) {
                tarjeta_de_ayuda(pz, zona, y + 20.0 * e);
            }
        });
        self.pintar_cabecera(pz, &vista, &cols, &moviles, &geo, datos);
        self.pintar_pie(pz, &vista, &cols, &moviles, &geo, datos);
        (ALTO_CABECERA + ALTO_PIE) * e + alto_total
    }
}

/// Donde va cada cosa en este fotograma.
struct Geo {
    e: f32,
    x_fijas: f32,
    x_moviles: f32,
    sx: f32,
    zona: RectF,
    casilla: f32,
    /// Las columnas en su orden y la fila que se pinta (la 0 es la
    /// cabecera): lo que dice un lector de pantalla de cada celda.
    columnas: Vec<IdProp>,
    fila: std::cell::Cell<usize>,
}

impl Geo {
    fn columna_de(&self, c: &Columna) -> usize {
        self.columnas
            .iter()
            .position(|p| *p == c.prop.id)
            .unwrap_or(0)
    }

    fn x_de(&self, c: &Columna) -> f32 {
        if c.fija {
            self.x_fijas + c.x as f32 * self.e
        } else {
            self.x_moviles + c.x as f32 * self.e - self.sx
        }
    }
    fn caja(&self, c: &Columna, y: f32, alto: f32) -> RectF {
        RectF {
            x: self.x_de(c),
            y,
            ancho: c.ancho as f32 * self.e,
            alto,
        }
    }
    /// La zona de las moviles (para recortar).
    fn zona_moviles(&self, y: f32, alto: f32) -> RectF {
        RectF {
            x: self.x_moviles,
            y,
            ancho: (self.zona.x + self.zona.ancho - self.x_moviles).max(0.0),
            alto,
        }
    }
    fn fin_moviles(&self, cols: &Columnas) -> f32 {
        self.x_moviles + cols.ancho_moviles() as f32 * self.e - self.sx
    }
}

/// Lo de una fila que se esta arrastrando en este fotograma.
struct Movida {
    /// El primer elemento del tramo y cuantas filas tiene.
    inicio: usize,
    cuantas: usize,
    desde: usize,
    destino: usize,
    /// Donde empieza el tramo (desde el principio de la lista) y donde va
    /// la fila que se lleva.
    y_tramo: f32,
    y: f32,
}

impl PintorDeTabla {
    fn fila_en_el_aire(
        &self,
        elementos: &[ElementoDeTabla],
        datos: &DatosDeVista,
        y0: f32,
        alto: f32,
        e: f32,
    ) -> Option<Movida> {
        let a = datos.arrastre.filter(|a| a.activo)?;
        let Agarre::FilaDeTabla(_, clave) = &a.agarre else {
            return None;
        };
        let i = elementos.iter().position(|x| x.clave() == clave)?;
        let (tramo, desde, inicio) = tramo_de(elementos, i)?;
        let y_tramo: f32 = elementos[..inicio]
            .iter()
            .map(|x| alto_de(x, alto / e) * e)
            .sum();
        let centros: Vec<(usize, f32)> = (0..tramo.len())
            .map(|k| (k, y0 + y_tramo + (k as f32 + 0.5) * alto))
            .collect();
        let destino = tabla::destino(&centros, desde, a.punto.1, tramo.len());
        let m = Movida {
            inicio,
            cuantas: tramo.len(),
            desde,
            destino,
            y_tramo,
            y: a.punto.1 - alto / 2.0,
        };
        self.apuntes.borrow_mut().movida = Some((tramo, desde, destino));
        Some(m)
    }

    /// El asa de una fila, al pasar por encima: se arrastra para moverla.
    fn pintar_asa(&self, pz: &Pz, r: RectF, f: &Fila, clave: &str, g: &Geo, datos: &DatosDeVista) {
        if !se_reordena(datos) || !pz.sobre(r) {
            return;
        }
        let lado = 18.0 * g.e;
        let asa = RectF {
            ancho: g.casilla,
            ..r
        };
        if pz.sobre(asa) {
            pz.p.rellenar_redondeado(
                RectF {
                    x: asa.x + 2.0 * g.e,
                    y: asa.y + (asa.alto - 28.0 * g.e) / 2.0,
                    ancho: asa.ancho - 4.0 * g.e,
                    alto: 28.0 * g.e,
                },
                4.0 * g.e,
                pz.t.buscador,
            );
        }
        pz.p.icono(
            &super::mi::DRAG_INDICATOR,
            RectF {
                x: asa.x + (asa.ancho - lado) / 2.0,
                y: asa.y + (asa.alto - lado) / 2.0,
                ancho: lado,
                alto: lado,
            },
            pz.t.apagado,
        );
        pz.zona(
            asa,
            Accion::Vista(PedidoDeVista::Agarrar(
                Agarre::FilaDeTabla(f.id.clone(), clave.to_string()),
                Box::new(None),
            )),
        );
    }

    fn escala(&self) -> f32 {
        self.apuntes.borrow().e.max(0.1)
    }

    #[allow(clippy::too_many_arguments)]
    fn pintar_fila(
        &self,
        pz: &Pz,
        r: RectF,
        f: &Fila,
        cols: &Columnas,
        moviles: &[&Columna],
        g: &Geo,
        datos: &DatosDeVista,
    ) {
        let e = g.e;
        let elegida = datos.seleccion.contains(&f.id);
        let enfocada = datos.enfocada == Some(&f.id);
        let fondo = if elegida {
            pz.t.fila_elegida
        } else if enfocada || pz.sobre(r) {
            pz.t.fila_sobre
        } else {
            pz.t.lista
        };
        pz.p.rellenar(r, fondo);
        pz.p.linea(
            (r.x, r.y + r.alto - 0.5),
            (r.x + r.ancho, r.y + r.alto - 0.5),
            1.0,
            con_alfa(pz.t.separador, 0.6),
        );
        // Toda la fila es de la primera celda (por si se pulsa entre
        // columnas); las celdas van encima.
        let primera = cols.todas().next().map(|c| c.prop.id.clone());
        if let Some(p) = &primera {
            pz.zona_callada(
                r,
                Accion::Vista(PedidoDeVista::Celda(f.id.clone(), p.clone())),
            );
        }
        // Las moviles, recortadas a su zona.
        let zm = g.zona_moviles(r.y, r.alto);
        pz.p.con_recorte(zm, |_| {
            for c in moviles {
                self.pintar_celda(pz, g, r, c, f, datos, elegida);
            }
        });
        // Las fijas encima, con fondo opaco y una raya detras.
        if !cols.fijas.is_empty() {
            let wf = cols.ancho_fijas() as f32 * e;
            pz.p.rellenar(
                RectF {
                    x: g.x_fijas,
                    y: r.y,
                    ancho: wf,
                    alto: r.alto - 1.0,
                },
                fondo,
            );
            for c in &cols.fijas {
                self.pintar_celda(pz, g, r, c, f, datos, elegida);
            }
            pz.p.linea(
                (g.x_moviles - 0.5, r.y),
                (g.x_moviles - 0.5, r.y + r.alto),
                1.0,
                pz.t.separador,
            );
        }
        if datos.seleccionando {
            let lado = 20.0 * e;
            let caja = RectF {
                x: r.x + (g.casilla - lado) / 2.0,
                y: r.y + (r.alto - lado) / 2.0,
                ancho: lado,
                alto: lado,
            };
            pz.p.rellenar(
                RectF {
                    x: r.x,
                    y: r.y,
                    ancho: g.casilla,
                    alto: r.alto - 1.0,
                },
                fondo,
            );
            let icono = if elegida {
                &super::mi::CHECK_BOX
            } else {
                &super::mi::CHECK_BOX_OUTLINE_BLANK
            };
            pz.p.icono(
                icono,
                caja,
                if elegida {
                    pz.t.texto_elegido
                } else {
                    pz.t.texto
                },
            );
            pz.casilla(
                RectF {
                    ancho: g.casilla,
                    ..r
                },
                &datos.valores.titulo(f),
                elegida,
                Accion::Vista(PedidoDeVista::Alternar(f.id.clone())),
            );
        }
    }

    #[allow(clippy::too_many_arguments)] // la celda, de que fila y como esta
    fn pintar_celda(
        &self,
        pz: &Pz,
        g: &Geo,
        r: RectF,
        c: &Columna,
        f: &Fila,
        datos: &DatosDeVista,
        elegida: bool,
    ) {
        let e = pz.e;
        let caja = g.caja(c, r.y, r.alto);
        let activa = datos
            .celda
            .is_some_and(|(cf, cp)| *cf == f.id && *cp == c.prop.id);
        let dentro = RectF {
            x: caja.x + 10.0 * e,
            y: caja.y + 4.0 * e,
            ancho: (caja.ancho - 20.0 * e).max(0.0),
            alto: (caja.alto - 8.0 * e).max(0.0),
        };
        let editando = datos
            .editando
            .is_some_and(|(ef, ep)| *ef == f.id && *ep == c.prop.id);
        if !editando {
            celdas::pintar(pz, dentro, &c.prop, f, datos, elegida);
        }
        if activa {
            pz.p.trazar(
                RectF {
                    x: caja.x + 1.0,
                    y: caja.y + 1.0,
                    ancho: caja.ancho - 2.0,
                    alto: caja.alto - 2.0,
                },
                2.0 * e,
                pz.t.enviar,
            );
        }
        let pedido = if datos.seleccionando {
            PedidoDeVista::Alternar(f.id.clone())
        } else {
            PedidoDeVista::Celda(f.id.clone(), c.prop.id.clone())
        };
        pz.p.accesible(|| {
            let v = datos.valores.valor(f, &c.prop);
            let texto = datos
                .formateador
                .valor(&c.prop, v.as_ref(), &datos.hoy, &|_| None);
            let z = Dicha::nueva(Papel::Celda, caja)
                .clave(("celda", f.id.0.as_str(), c.prop.id.0.as_str()))
                .celda(g.fila.get(), g.columna_de(c))
                .foco(activa && !editando)
                .elegido(elegida);
            // Lo que no sabe decir (una relacion, unas fotos), lo pintado.
            if texto.trim().is_empty() {
                z
            } else {
                z.nombre(texto)
            }
        });
        pz.zona_callada(caja, Accion::Vista(pedido));
        if !datos.seleccionando && !editando {
            if c.prop.tipo == TipoProp::Archivos {
                celdas::zonas_de_archivos(pz, dentro, &c.prop, f, datos);
            } else if matches!(c.prop.tipo, TipoProp::Boton | TipoProp::Lugar) {
                celdas::zonas_propias(pz, dentro, &c.prop, f);
                if c.prop.tipo == TipoProp::Lugar {
                    pz.zona_derecha(caja, || {
                        let mut l = super::lugar::menu(pz.tx, f, &c.prop, datos.solo_lectura);
                        l.extend(menu_de_fila(pz, f, datos));
                        Accion::Menu(l)
                    });
                }
            } else if c.prop.tipo == TipoProp::Titulo {
                // El nombre abre la fila; el resto de la celda la elige.
                let (w, h) = pz.p.medir_texto(&datos.valores.titulo(f), 14.0 * e);
                let nombre = RectF {
                    x: dentro.x,
                    y: dentro.y + (dentro.alto - h) / 2.0,
                    ancho: w.min(dentro.ancho),
                    alto: h,
                };
                if pz.sobre(nombre) {
                    pz.p.linea(
                        (nombre.x, nombre.y + h),
                        (nombre.x + nombre.ancho, nombre.y + h),
                        1.0,
                        pz.t.texto,
                    );
                }
                pz.p.accesible(|| {
                    Dicha::nueva(Papel::Boton, nombre).nombre(format!(
                        "{} {}",
                        pz.tx.t("aviso-abrir"),
                        datos.valores.titulo(f)
                    ))
                });
                pz.zona_callada(nombre, Accion::Vista(PedidoDeVista::Abrir(f.id.clone())));
            }
        }
        self.apuntes
            .borrow_mut()
            .cajas
            .push((f.id.clone(), c.prop.id.clone(), caja));
    }

    #[allow(clippy::too_many_arguments)]
    fn pintar_grupo(
        &self,
        pz: &Pz,
        r: RectF,
        g: &GrupoResultado,
        nivel: usize,
        plegado: bool,
        vista: &Vista,
        cols: &Columnas,
        moviles: &[&Columna],
        geo: &Geo,
        datos: &DatosDeVista,
    ) {
        let e = pz.e;
        pz.p.rellenar(
            r,
            if nivel == 0 {
                pz.t.buscador
            } else {
                con_alfa(pz.t.buscador, 0.5)
            },
        );
        let x = geo.x_fijas + (12.0 + 16.0 * nivel as f32) * e;
        let lado = 16.0 * e;
        pz.p.icono(
            if plegado {
                &super::mi::CHEVRON_RIGHT
            } else {
                &super::mi::KEYBOARD_ARROW_DOWN
            },
            RectF {
                x,
                y: r.y + (r.alto - lado) / 2.0,
                ancho: lado,
                alto: lado,
            },
            pz.t.apagado,
        );
        let etiqueta = if g.clave == GrupoResultado::CLAVE_VACIO {
            pz.tx.t("col-tb-sin-valor")
        } else {
            g.etiqueta.clone()
        };
        let texto = con(pz.tx, "col-grupo-con-n", &[t(&etiqueta), n(g.filas.len())]);
        let tx = x + lado + 6.0 * e;
        let ancho_texto =
            (cols.ancho_fijas().max(220) as f32 * e - (tx - geo.x_fijas)).max(80.0 * e);
        pz.texto_centrado(&texto, tx, r, 13.0 * e, ancho_texto, pz.t.texto);
        // Los calculos del grupo, bajo su columna (menos CONTAR del titulo).
        let zm = geo.zona_moviles(r.y, r.alto);
        pz.p.con_recorte(zm, |_| {
            for c in moviles {
                pintar_calculo(
                    pz,
                    geo.caja(c, r.y, r.alto),
                    c,
                    &g.calculos,
                    vista,
                    datos,
                    true,
                );
            }
        });
        // Plegar o desplegar (el nivel 1, en la subagrupacion).
        let mut v = vista.clone();
        let a = if nivel == 0 {
            v.agrupar.as_mut()
        } else {
            v.subagrupar.as_mut()
        };
        if let Some(a) = a {
            if plegado {
                a.plegados.remove(&g.clave);
            } else {
                a.plegados.insert(g.clave.clone());
            }
            pz.zona(r, Accion::Vista(PedidoDeVista::CambiarVista(Box::new(v))));
        }
    }

    fn pintar_cabecera(
        &self,
        pz: &Pz,
        vista: &Vista,
        cols: &Columnas,
        moviles: &[&Columna],
        g: &Geo,
        datos: &DatosDeVista,
    ) {
        let e = pz.e;
        let r = RectF {
            x: g.zona.x,
            y: g.zona.y,
            ancho: g.zona.ancho,
            alto: ALTO_CABECERA * e,
        };
        pz.p.rellenar(r, pz.t.lista);
        pz.p.linea(
            (r.x, r.y + r.alto - 0.5),
            (r.x + r.ancho, r.y + r.alto - 0.5),
            1.0,
            pz.t.separador,
        );
        let zm = g.zona_moviles(r.y, r.alto);
        pz.p.con_recorte(zm, |_| {
            for c in moviles {
                self.celda_de_cabecera(pz, g, r, c, vista, cols, datos);
            }
            // La columna «+»: una propiedad nueva.
            if !datos.solo_lectura {
                let mas = RectF {
                    x: g.fin_moviles(cols),
                    y: r.y,
                    ancho: tabla::ANCHO_MAS as f32 * e,
                    alto: r.alto,
                };
                if pz.sobre(mas) {
                    pz.p.rellenar(mas, pz.t.fila_sobre);
                }
                let lado = 18.0 * e;
                pz.p.icono(
                    &super::mi::ADD,
                    RectF {
                        x: mas.x + (mas.ancho - lado) / 2.0,
                        y: mas.y + (mas.alto - lado) / 2.0,
                        ancho: lado,
                        alto: lado,
                    },
                    pz.t.apagado,
                );
                pz.zona_llamada(
                    mas,
                    "col-propiedad-nueva",
                    Accion::Vista(PedidoDeVista::EditarPropiedad(None)),
                );
            }
        });
        if !cols.fijas.is_empty() || datos.seleccionando {
            pz.p.rellenar(
                RectF {
                    x: r.x,
                    y: r.y,
                    ancho: g.x_moviles - r.x,
                    alto: r.alto - 1.0,
                },
                pz.t.lista,
            );
            for c in &cols.fijas {
                self.celda_de_cabecera(pz, g, r, c, vista, cols, datos);
            }
            pz.p.linea(
                (g.x_moviles - 0.5, r.y),
                (g.x_moviles - 0.5, r.y + r.alto),
                1.0,
                pz.t.separador,
            );
        }
    }

    #[allow(clippy::too_many_arguments)] // la columna, donde y con que
    fn celda_de_cabecera(
        &self,
        pz: &Pz,
        g: &Geo,
        r: RectF,
        c: &Columna,
        vista: &Vista,
        cols: &Columnas,
        datos: &DatosDeVista,
    ) {
        let e = pz.e;
        let caja = g.caja(c, r.y, r.alto);
        if pz.sobre(caja) {
            pz.p.rellenar(caja, pz.t.fila_sobre);
        }
        let lado = 16.0 * e;
        pz.p.icono(
            celdas::icono_de_tipo(c.prop.tipo),
            RectF {
                x: caja.x + 10.0 * e,
                y: caja.y + (caja.alto - lado) / 2.0,
                ancho: lado,
                alto: lado,
            },
            pz.t.apagado,
        );
        let orden = vista.ordenes.iter().find(|o| o.ruta.prop == c.prop.id);
        let mut nombre = c.prop.nombre.clone();
        if let Some(o) = orden {
            nombre.push_str(if o.asc { " ↑" } else { " ↓" });
        }
        let tx = caja.x + 10.0 * e + lado + 6.0 * e;
        pz.texto_centrado(
            &nombre,
            tx,
            caja,
            12.0 * e,
            (caja.x + caja.ancho - tx - 8.0 * e).max(0.0),
            pz.t.apagado,
        );
        let menu = menu_de_columna(pz, c, vista, cols, datos);
        pz.p.accesible(|| {
            Dicha::nueva(Papel::CabeceraDeColumna, caja)
                .clave(("columna", c.prop.id.0.as_str()))
                .nombre(nombre.as_str())
                .celda(0, g.columna_de(c))
        });
        pz.zona_callada(caja, Accion::Menu(menu.clone()));
        pz.zona_derecha(caja, || Accion::Menu(menu));
        // El borde que se arrastra para el ancho.
        let borde = RectF {
            x: caja.x + caja.ancho - BORDE * e / 2.0,
            y: caja.y,
            ancho: BORDE * e,
            alto: caja.alto,
        };
        let arrastrando = matches!(datos.arrastre, Some(Arrastre { agarre: Agarre::BordeColumna(p, _), .. }) if *p == c.prop.id);
        if pz.sobre(borde) || arrastrando {
            pz.p.rellenar(
                RectF {
                    x: caja.x + caja.ancho - 1.5 * e,
                    ancho: 3.0 * e,
                    ..caja
                },
                pz.t.enviar,
            );
        } else {
            pz.p.linea(
                (caja.x + caja.ancho - 0.5, caja.y + 8.0 * e),
                (caja.x + caja.ancho - 0.5, caja.y + caja.alto - 8.0 * e),
                1.0,
                con_alfa(pz.t.separador, 0.6),
            );
        }
        pz.zona(
            borde,
            Accion::Vista(PedidoDeVista::Agarrar(
                Agarre::BordeColumna(c.prop.id.clone(), c.ancho),
                Box::new(None),
            )),
        );
    }

    fn pintar_pie(
        &self,
        pz: &Pz,
        vista: &Vista,
        cols: &Columnas,
        moviles: &[&Columna],
        g: &Geo,
        datos: &DatosDeVista,
    ) {
        let e = pz.e;
        let r = RectF {
            x: g.zona.x,
            y: g.zona.y + g.zona.alto - ALTO_PIE * e,
            ancho: g.zona.ancho,
            alto: ALTO_PIE * e,
        };
        pz.p.rellenar(r, pz.t.lista);
        pz.p.linea(
            (r.x, r.y + 0.5),
            (r.x + r.ancho, r.y + 0.5),
            1.0,
            pz.t.separador,
        );
        let calculos = &datos.resultado.calculos;
        let zm = g.zona_moviles(r.y, r.alto);
        pz.p.con_recorte(zm, |_| {
            for c in moviles {
                let caja = g.caja(c, r.y, r.alto);
                pintar_calculo(pz, caja, c, calculos, vista, datos, false);
                pz.zona(
                    caja,
                    Accion::Desplegar(Box::new(Desplegable::Calculo(c.prop.id.clone()))),
                );
            }
        });
        for c in &cols.fijas {
            let caja = g.caja(c, r.y, r.alto);
            pz.p.rellenar(caja, pz.t.lista);
            pintar_calculo(pz, caja, c, calculos, vista, datos, false);
            pz.zona(
                caja,
                Accion::Desplegar(Box::new(Desplegable::Calculo(c.prop.id.clone()))),
            );
        }
    }
}

/// El calculo de una columna en el pie o en la cabecera de un grupo (D11).
fn pintar_calculo(
    pz: &Pz,
    caja: RectF,
    c: &Columna,
    calculos: &std::collections::BTreeMap<IdProp, pindesk_bases::servicios::ValorCalculado>,
    vista: &Vista,
    datos: &DatosDeVista,
    en_grupo: bool,
) {
    let e = pz.e;
    let puesta = vista.calculos.get(&c.prop.id).copied();
    // «N filas» siempre, bajo el nombre.
    if !en_grupo && c.prop.tipo == TipoProp::Titulo && puesta.is_none() {
        celdas::texto_alineado(
            pz,
            &con(pz.tx, "col-n-filas", &[n(datos.resultado.coinciden)]),
            RectF {
                x: caja.x + 10.0 * e,
                ancho: (caja.ancho - 20.0 * e).max(0.0),
                ..caja
            },
            12.0 * e,
            pz.t.apagado,
            false,
        );
        return;
    }
    let Some(func) = puesta else {
        return;
    };
    if func == FuncionCalculo::Ninguno {
        return;
    }
    let titulo_contar = c.prop.tipo == TipoProp::Titulo && func == FuncionCalculo::Contar;
    if en_grupo && titulo_contar {
        return;
    }
    let Some(v) = calculos.get(&c.prop.id) else {
        return;
    };
    let texto = if titulo_contar {
        match &v.dato {
            pindesk_bases::servicios::Dato::Num(x) => {
                let n = x.to_string().parse::<i64>().unwrap_or(0);
                con(pz.tx, "col-n-filas", &[super::textos::Dato::N(n)])
            }
            _ => v.texto.clone(),
        }
    } else {
        let valor = datos
            .formateador
            .calculo(func, &v.dato, Some(&c.prop.config), &datos.hoy);
        con(
            pz.tx,
            "col-tabla-calculo-de",
            &[t(&pz.tx.t(super::textos::calculo(func))), t(&valor)],
        )
    };
    let dentro = RectF {
        x: caja.x + 10.0 * e,
        ancho: (caja.ancho - 20.0 * e).max(0.0),
        ..caja
    };
    celdas::texto_alineado(
        pz,
        &texto,
        dentro,
        12.0 * e,
        pz.t.apagado,
        celdas::al_derecha(&c.prop, None),
    );
}

/// El menu de una columna (clic o boton derecho en su cabecera).
fn menu_de_columna(
    pz: &Pz,
    c: &Columna,
    vista: &Vista,
    cols: &Columnas,
    datos: &DatosDeVista,
) -> Vec<OpcionDeMenu> {
    let base = datos.base;
    let cambiar = |v: Vista| Accion::Vista(PedidoDeVista::CambiarVista(Box::new(v)));
    let ordenar = |asc: bool| tabla::con_orden(vista, &c.prop.id, asc);
    let orden = vista.ordenes.first().filter(|o| o.ruta.prop == c.prop.id);
    let mut l = vec![OpcionDeMenu {
        texto: con(
            pz.tx,
            "col-tabla-columna-de-tipo",
            &[t(&pz.tx.t(super::textos::tipo_prop(c.prop.tipo)))],
        ),
        marcada: false,
        accion: Accion::Nada,
    }];
    if let Some((asc, desc)) = tabla::textos_de_orden(c.prop.tipo) {
        l.push(OpcionDeMenu {
            texto: pz.tx.t(asc),
            marcada: orden.is_some_and(|o| o.asc),
            accion: cambiar(ordenar(true)),
        });
        l.push(OpcionDeMenu {
            texto: pz.tx.t(desc),
            marcada: orden.is_some_and(|o| !o.asc),
            accion: cambiar(ordenar(false)),
        });
    }
    if orden.is_some() {
        let mut v = vista.clone();
        v.ordenes.remove(0);
        l.push(OpcionDeMenu {
            texto: pz.tx.t("col-tabla-quitar-orden"),
            marcada: false,
            accion: cambiar(v),
        });
    }
    for (clave, ancho) in [
        ("col-tabla-estrecha", tabla::ESTRECHA),
        ("col-tabla-normal", tabla::NORMAL),
        ("col-tabla-ancha", tabla::ANCHA),
    ] {
        l.push(OpcionDeMenu {
            texto: pz.tx.t(clave),
            marcada: c.ancho == ancho,
            accion: cambiar(tabla::con_ancho(vista, base, &c.prop.id, ancho)),
        });
    }
    if c.fija {
        l.push(OpcionDeMenu {
            texto: pz.tx.t("col-tabla-desfijar"),
            marcada: false,
            accion: cambiar(tabla::con_fijas(vista, 0)),
        });
    } else if (c.indice as i32) < tabla::FIJAS_MAX {
        l.push(OpcionDeMenu {
            texto: pz.tx.t("col-tabla-fijar"),
            marcada: false,
            accion: cambiar(tabla::con_fijas(vista, c.indice as i32 + 1)),
        });
    }
    if c.indice > 0 {
        l.push(OpcionDeMenu {
            texto: pz.tx.t("col-tabla-mover-izq"),
            marcada: false,
            accion: cambiar(tabla::con_movida(vista, base, &c.prop.id, -1)),
        });
    }
    if c.indice + 1 < cols.cuantas() {
        l.push(OpcionDeMenu {
            texto: pz.tx.t("col-tabla-mover-der"),
            marcada: false,
            accion: cambiar(tabla::con_movida(vista, base, &c.prop.id, 1)),
        });
    }
    if c.prop.tipo != TipoProp::Titulo {
        l.push(OpcionDeMenu {
            texto: pz.tx.t("col-tabla-ocultar-en-vista"),
            marcada: false,
            accion: cambiar(tabla::con_oculta(vista, base, &c.prop.id)),
        });
    }
    let del_sistema = base.id.es_del_sistema()
        && pindesk_bases::sistema::PropsDelSistema::es_del_sistema(&c.prop.id);
    if !datos.solo_lectura && c.prop.tipo != TipoProp::Titulo && !del_sistema {
        l.push(OpcionDeMenu {
            texto: pz.tx.t("col-tabla-cambiar-tipo"),
            marcada: false,
            accion: Accion::Vista(PedidoDeVista::CambiarTipo(c.prop.id.clone())),
        });
    }
    if !datos.solo_lectura {
        l.push(OpcionDeMenu {
            texto: pz.tx.t("col-editar-propiedad"),
            marcada: false,
            accion: Accion::Vista(PedidoDeVista::EditarPropiedad(Some(c.prop.id.clone()))),
        });
    }
    if se_puede_borrar(datos, &c.prop) {
        l.push(OpcionDeMenu {
            texto: pz.tx.t("col-tabla-eliminar-propiedad"),
            marcada: false,
            accion: Accion::Encima(Box::new(AccionEncima::Preguntar(Box::new(Confirmacion {
                titulo: con(pz.tx, "col-tabla-eliminar-titulo", &[t(&c.prop.nombre)]),
                texto: pz.tx.t("col-tabla-eliminar-texto"),
                boton: pz.tx.t("col-tabla-eliminar"),
                accion: Accion::Vista(PedidoDeVista::BorrarPropiedad(c.prop.id.clone())),
            })))),
        });
    }
    l
}

/// Si la propiedad se puede borrar desde aqui: ni el titulo ni las que pone
/// una base del sistema.
fn se_puede_borrar(datos: &DatosDeVista, p: &Propiedad) -> bool {
    !datos.solo_lectura
        && p.tipo != TipoProp::Titulo
        && !(datos.base.id.es_del_sistema()
            && pindesk_bases::sistema::PropsDelSistema::es_del_sistema(&p.id))
}

/// La tarjeta de una base sin filas: que hacer con ella.
fn tarjeta_de_ayuda(pz: &Pz, zona: RectF, y: f32) {
    let e = pz.e;
    let ancho = (zona.ancho - 32.0 * e).clamp(0.0, 460.0 * e);
    let r = RectF {
        x: zona.x + (zona.ancho - ancho) / 2.0,
        y,
        ancho,
        alto: 138.0 * e,
    };
    pz.p.rellenar_redondeado(r, 14.0 * e, pz.t.buscador);
    let x = r.x + 20.0 * e;
    let w = r.ancho - 40.0 * e;
    pz.p.texto_linea(
        &pz.tx.t("col-tabla-vacia-titulo"),
        x,
        r.y + 14.0 * e,
        15.0 * e,
        w,
        pz.t.texto,
    );
    pz.p.texto_ajustado(
        &pz.tx.t("col-tabla-vacia-texto"),
        x,
        r.y + 40.0 * e,
        12.0 * e,
        w,
        pz.t.apagado,
    );
    let texto = pz.tx.t("col-tabla-anadir-inbox");
    let ancho_boton = pz.p.medir_texto(&texto, 13.0 * e).0 + 48.0 * e;
    pz.boton(
        RectF {
            x,
            y: r.y + r.alto - 48.0 * e,
            ancho: ancho_boton.min(w),
            alto: 34.0 * e,
        },
        Some(&super::mi::INBOX),
        &texto,
        Accion::FilasDelInbox,
        super::Estilo::Normal,
    );
}

/// El menu de una fila de la tabla: el de siempre y, segun el orden de la
/// vista, subirla y bajarla o pasar a orden manual.
fn menu_de_fila_en(
    pz: &Pz,
    f: &Fila,
    datos: &DatosDeVista,
    tramo: Option<(&[IdFila], usize)>,
) -> Vec<OpcionDeMenu> {
    let mut l = menu_de_fila(pz, f, datos);
    if datos.solo_lectura || datos.base.id.es_del_sistema() {
        return l;
    }
    let mut poner = |clave: &str, p: PedidoDeVista| {
        l.push(OpcionDeMenu {
            texto: pz.tx.t(clave),
            marcada: false,
            accion: Accion::Vista(p),
        })
    };
    if tabla::a_mano(datos.base, datos.vista) {
        if let Some((filas, i)) = tramo {
            if i > 0
                && let Some(p) = mover_a(datos, filas, &f.id, i - 1)
            {
                poner("col-subir", p);
            }
            if let Some(p) = mover_a(datos, filas, &f.id, i + 1) {
                poner("col-bajar", p);
            }
        }
    } else {
        let mut v = datos.vista.clone();
        v.ordenes.clear();
        poner(
            "col-tabla-pasar-a-manual",
            PedidoDeVista::CambiarVista(Box::new(v)),
        );
    }
    poner(
        "col-win-duplicar",
        PedidoDeVista::DuplicarFila(f.id.clone()),
    );
    poner("col-win-borrar", PedidoDeVista::BorrarFila(f.id.clone()));
    l
}

/// El menu de una fila (boton derecho): abrir, elegir, editar la celda.
pub(super) fn menu_de_fila(pz: &Pz, f: &Fila, datos: &DatosDeVista) -> Vec<OpcionDeMenu> {
    let elegida = datos.seleccion.contains(&f.id);
    vec![
        OpcionDeMenu {
            texto: pz.tx.t("col-accion-abrir"),
            marcada: false,
            accion: Accion::Vista(PedidoDeVista::Abrir(f.id.clone())),
        },
        OpcionDeMenu {
            texto: pz.tx.t(if elegida {
                "col-accion-deseleccionar"
            } else {
                "col-accion-seleccionar"
            }),
            marcada: elegida,
            accion: Accion::Vista(PedidoDeVista::Alternar(f.id.clone())),
        },
    ]
}

use tabla::Columna;
