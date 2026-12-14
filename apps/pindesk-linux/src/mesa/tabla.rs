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

use std::cell::RefCell;

use pindesk_bases::consultas::GrupoResultado;
use pindesk_bases::interfaz::tabla::{self, Celda, Columnas, ElementoDeTabla, Tecla};
use pindesk_bases::modelo::*;
use pindesk_render::RectF;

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
}

#[derive(Default)]
pub(super) struct PintorDeTabla {
    apuntes: RefCell<Apuntes>,
}

fn alto_fila(v: &Vista) -> f32 {
    match &v.opciones {
        OpcionesVista::Tabla { altura_fila, .. } => (*altura_fila).max(40) as f32,
        _ => 52.0,
    }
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
        let elementos = tabla::aplanar(
            datos.resultado,
            datos.base,
            datos.vista,
            !datos.solo_lectura,
        );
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
        }
        let geo = Geo {
            e,
            x_fijas,
            x_moviles,
            sx,
            zona,
            casilla,
        };
        let elementos = tabla::aplanar(datos.resultado, base, &vista, !datos.solo_lectura);
        let fila_alto = alto_fila(&vista);
        let alto_total: f32 = elementos.iter().map(|x| alto_de(x, fila_alto) * e).sum();
        // El cuerpo, entre la cabecera y el pie.
        let cuerpo = RectF {
            x: zona.x,
            y: zona.y + ALTO_CABECERA * e,
            ancho: zona.ancho,
            alto: (zona.alto - (ALTO_CABECERA + ALTO_PIE) * e).max(0.0),
        };
        pz.p.con_recorte(cuerpo, |_| {
            let mut y = cuerpo.y - scroll;
            for el in &elementos {
                let alto = alto_de(el, fila_alto) * e;
                let r = RectF {
                    x: zona.x,
                    y,
                    ancho: zona.ancho,
                    alto,
                };
                y += alto;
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
                    ElementoDeTabla::DeFila { id, .. } => {
                        if let Some(f) = datos.filas.fila(id) {
                            self.pintar_fila(pz, r, f, &cols, &moviles, &geo, datos);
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
}

impl Geo {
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

impl PintorDeTabla {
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
            pz.zona(
                r,
                Accion::Vista(PedidoDeVista::Celda(f.id.clone(), p.clone())),
            );
        }
        pz.zona_derecha(r, || Accion::Menu(menu_de_fila(pz, f, datos)));
        // Las moviles, recortadas a su zona.
        let zm = g.zona_moviles(r.y, r.alto);
        pz.p.con_recorte(zm, |_| {
            for c in moviles {
                self.pintar_celda(pz, g.caja(c, r.y, r.alto), c, f, datos, elegida);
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
                self.pintar_celda(pz, g.caja(c, r.y, r.alto), c, f, datos, elegida);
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
            pz.zona(
                RectF {
                    ancho: g.casilla,
                    ..r
                },
                Accion::Vista(PedidoDeVista::Alternar(f.id.clone())),
            );
        }
    }

    fn pintar_celda(
        &self,
        pz: &Pz,
        caja: RectF,
        c: &Columna,
        f: &Fila,
        datos: &DatosDeVista,
        elegida: bool,
    ) {
        let e = pz.e;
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
        pz.zona(caja, Accion::Vista(pedido));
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
                self.celda_de_cabecera(pz, g.caja(c, r.y, r.alto), c, vista, cols, datos);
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
                pz.zona(mas, Accion::Vista(PedidoDeVista::EditarPropiedad(None)));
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
                self.celda_de_cabecera(pz, g.caja(c, r.y, r.alto), c, vista, cols, datos);
            }
            pz.p.linea(
                (g.x_moviles - 0.5, r.y),
                (g.x_moviles - 0.5, r.y + r.alto),
                1.0,
                pz.t.separador,
            );
        }
    }

    fn celda_de_cabecera(
        &self,
        pz: &Pz,
        caja: RectF,
        c: &Columna,
        vista: &Vista,
        cols: &Columnas,
        datos: &DatosDeVista,
    ) {
        let e = pz.e;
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
        pz.zona(caja, Accion::Menu(menu.clone()));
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
    let Some(func) = vista.calculos.get(&c.prop.id).copied() else {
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
    let ordenar = |asc: bool| {
        let mut v = vista.clone();
        v.ordenes.retain(|o| o.ruta.prop != c.prop.id);
        v.ordenes.insert(
            0,
            CriterioOrden {
                ruta: RutaProp::de(c.prop.id.clone()),
                asc,
            },
        );
        v
    };
    let orden = vista.ordenes.first().filter(|o| o.ruta.prop == c.prop.id);
    let mut l = vec![
        OpcionDeMenu {
            texto: pz.tx.t("col-orden-asc"),
            marcada: orden.is_some_and(|o| o.asc),
            accion: cambiar(ordenar(true)),
        },
        OpcionDeMenu {
            texto: pz.tx.t("col-orden-desc"),
            marcada: orden.is_some_and(|o| !o.asc),
            accion: cambiar(ordenar(false)),
        },
    ];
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
            texto: pz.tx.t("col-ocultar"),
            marcada: false,
            accion: cambiar(tabla::con_oculta(vista, base, &c.prop.id)),
        });
    }
    if !datos.solo_lectura {
        l.push(OpcionDeMenu {
            texto: pz.tx.t("col-editar-propiedad"),
            marcada: false,
            accion: Accion::Vista(PedidoDeVista::EditarPropiedad(Some(c.prop.id.clone()))),
        });
    }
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
