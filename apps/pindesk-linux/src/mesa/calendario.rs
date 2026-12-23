//! **La vista Calendario** (PT6c, §9.5): `PintorDeCalendario.kt` de
//! Android, vista Mes, a la manera del escritorio. La logica (rejilla,
//! tramos en la zona del aparato, barras con carriles, mover una fecha) es
//! la de `pindesk_bases::interfaz::calendario`.
//!
//! - Arriba: mes anterior y siguiente, «Hoy», el mes y «N sin fecha» (un
//!   menu para abrirlas).
//! - Cada fila con fecha es una barra en sus dias (los rangos cruzan dias y
//!   semanas). **Arrastrarla con el raton** a otro dia la mueve (conserva el
//!   largo y la hora); su boton derecho: abrir, un dia antes o despues,
//!   quitar la fecha. Doble clic la abre.
//! - En cada dia, «+» (al pasar por encima) o el boton derecho crean una
//!   fila en ese dia. Lo que no cabe sale como «+n».

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use pindesk_bases::fecha::Dia;
use pindesk_bases::interfaz::calendario as cal;
use pindesk_bases::modelo::*;
use pindesk_render::RectF;

use super::pintores::{Agarre, Arrastre, DatosDeVista, PedidoDeVista, PintorDeVista};
use super::textos::{con, n, t};
use super::{Accion, Estilo, OpcionDeMenu, Pz, con_alfa, mi};

const ALTO_CABECERA: f32 = 48.0;
const ALTO_DIAS: f32 = 24.0;
const ALTO_BARRA: f32 = 20.0;

#[derive(Default)]
pub(super) struct PintorDeCalendario {
    /// El mes que se ensena (nada = el de hoy).
    mes: Cell<Option<(i32, u32)>>,
    /// Un dia de la semana que se ensena en la vista Semana (nada = hoy).
    pub(super) semana: Cell<Option<Dia>>,
    apuntes: RefCell<Apuntes>,
    /// Lo apuntado al pintar la vista Semana (para soltar un arrastre).
    pub(super) apuntes_semana: RefCell<super::semana::ApuntesDeSemana>,
    /// La semana (coleccion, vista y primer dia) ya colocada en su primera
    /// hora con algo: se coloca una vez al llegar a cada semana.
    pub(super) colocada: RefCell<Option<(IdBase, IdVista, Dia)>>,
}

#[derive(Default)]
struct Apuntes {
    x: f32,
    y: f32,
    ancho: f32,
    alto: f32,
    semanas: Vec<Vec<Dia>>,
}

use super::zona_del_aparato;

pub(super) fn prop_fecha<'a>(datos: &DatosDeVista<'a>) -> Option<&'a Propiedad> {
    let OpcionesVista::Calendario { fecha, .. } = &datos.vista.opciones else {
        return None;
    };
    datos
        .base
        .propiedad(fecha)
        .filter(|p| cal::es_de_fecha(Some(p)) && p.borrada.is_none())
}

fn mover_mes((a, m): (i32, u32), delta: i64) -> (i32, u32) {
    let total = i64::from(a) * 12 + i64::from(m) - 1 + delta;
    (
        total.div_euclid(12) as i32,
        (total.rem_euclid(12) + 1) as u32,
    )
}

pub(super) fn modo_de(datos: &DatosDeVista) -> ModoCal {
    match &datos.vista.opciones {
        OpcionesVista::Calendario { modo, .. } => *modo,
        _ => ModoCal::Mes,
    }
}

pub(super) fn primer_dia(datos: &DatosDeVista) -> u32 {
    cal::primer_dia_de_semana(datos.formateador.regional.etiqueta)
}

impl PintorDeVista for PintorDeCalendario {
    fn tipo(&self) -> TipoVista {
        TipoVista::Calendario
    }

    fn interno(&self, valor: i64, datos: &DatosDeVista) {
        if modo_de(datos) == ModoCal::Semana {
            self.semana.set(match valor {
                0 => None,
                d => Some(self.semana.get().unwrap_or(datos.hoy).mas_dias(7 * d)),
            });
            return;
        }
        let hoy = (datos.hoy.anio, datos.hoy.mes);
        self.mes.set(match valor {
            0 => None,
            d => Some(mover_mes(self.mes.get().unwrap_or(hoy), d)),
        });
    }

    fn soltar(&self, a: &Arrastre, datos: &DatosDeVista) -> Option<PedidoDeVista> {
        let Agarre::Fila(id) = &a.agarre else {
            return None;
        };
        let p = prop_fecha(datos).filter(|p| cal::se_puede_mover(Some(p)))?;
        if modo_de(datos) == ModoCal::Semana {
            return self.soltar_en_semana(a, id, p, datos);
        }
        let dia = self.dia_bajo(a.punto)?;
        let Some(Valor::Fecha { inicio, fin }) = datos.filas.fila(id)?.valores.get(&p.id) else {
            return None;
        };
        let v = cal::mover_a(inicio, fin.as_ref(), &dia, &zona_del_aparato());
        Some(PedidoDeVista::PonerValor(id.clone(), p.id.clone(), Some(v)))
    }

    fn pintar(&self, pz: &Pz, zona: RectF, datos: &DatosDeVista, _scroll: f32) -> f32 {
        let e = pz.e;
        let Some(prop) = prop_fecha(datos) else {
            pz.p.texto_ajustado(
                &pz.tx.t("col-cal-sin-propiedad"),
                zona.x + 16.0 * e,
                zona.y + 16.0 * e,
                14.0 * e,
                zona.ancho - 32.0 * e,
                pz.t.apagado,
            );
            return 0.0;
        };
        let z = zona_del_aparato();
        let ids = datos.resultado.filas();
        let filas = cal::filas(&ids, datos.filas, datos.base, &prop.id, &z);
        let movible = cal::se_puede_mover(Some(prop)) && !datos.solo_lectura;
        let primero = primer_dia(datos);
        if modo_de(datos) == ModoCal::Semana {
            let semana = cal::semana(&self.semana.get().unwrap_or(datos.hoy), primero);
            let titulo = con(
                pz.tx,
                "col-cal-del-al",
                &[
                    t(&datos
                        .formateador
                        .dia(&semana[0], FormatoFecha::Corta, &datos.hoy)),
                    t(&datos
                        .formateador
                        .dia(&semana[6], FormatoFecha::Corta, &datos.hoy)),
                ],
            );
            self.cabecera(pz, zona, datos, &titulo, &filas);
            return self.pintar_semana(pz, zona, datos, prop, &semana, &filas, movible, _scroll);
        }
        let (anio, mes) = self.mes.get().unwrap_or((datos.hoy.anio, datos.hoy.mes));
        let semanas = cal::semanas_del_mes(anio, mes, primero);
        let titulo = datos.formateador.mes(&Dia { anio, mes, dia: 1 });
        self.cabecera(pz, zona, datos, &titulo, &filas);
        // Los nombres de los dias.
        let x0 = zona.x + 8.0 * e;
        let ancho_dia = (zona.ancho - 16.0 * e) / 7.0;
        let y_dias = zona.y + ALTO_CABECERA * e;
        for (i, d) in cal::dias_de_semana(primero).iter().enumerate() {
            let r = RectF {
                x: x0 + i as f32 * ancho_dia,
                y: y_dias,
                ancho: ancho_dia,
                alto: ALTO_DIAS * e,
            };
            let nombre = pz.tx.t(&format!("horario-dia-{}", d - 1));
            pz.texto_centrado(
                &nombre,
                r.x + 6.0 * e,
                r,
                12.0 * e,
                r.ancho - 8.0 * e,
                pz.t.apagado,
            );
        }
        let y0 = y_dias + ALTO_DIAS * e;
        let alto_semana =
            ((zona.y + zona.alto - y0 - 8.0 * e) / semanas.len() as f32).max(96.0 * e);
        let caben = (((alto_semana - 28.0 * e) / ((ALTO_BARRA + 2.0) * e)).floor() as usize).max(1);
        let destino = match datos.arrastre {
            Some(a) if a.activo && matches!(a.agarre, Agarre::Fila(_)) => {
                *self.apuntes.borrow_mut() = Apuntes {
                    x: x0,
                    y: y0,
                    ancho: ancho_dia,
                    alto: alto_semana,
                    semanas: semanas.clone(),
                };
                self.dia_bajo(a.punto)
            }
            _ => None,
        };
        for (si, semana) in semanas.iter().enumerate() {
            let ys = y0 + si as f32 * alto_semana;
            // Las celdas.
            for (di, d) in semana.iter().enumerate() {
                let r = RectF {
                    x: x0 + di as f32 * ancho_dia,
                    y: ys,
                    ancho: ancho_dia,
                    alto: alto_semana,
                };
                self.celda(pz, r, d, mes, datos, prop, destino == Some(*d));
            }
            // Las barras de la semana (tambien las de un dia).
            let barras = cal::barras_de_semana(semana, &filas.tramos, true);
            let mut ocultas: BTreeMap<usize, usize> = BTreeMap::new();
            for b in &barras {
                if b.carril >= caben {
                    for c in b.col0..=b.col1 {
                        *ocultas.entry(c).or_default() += 1;
                    }
                    continue;
                }
                let r = RectF {
                    x: x0 + b.col0 as f32 * ancho_dia + if b.sigue_antes { 0.0 } else { 3.0 * e },
                    y: ys + 26.0 * e + b.carril as f32 * (ALTO_BARRA + 2.0) * e,
                    ancho: (b.col1 - b.col0 + 1) as f32 * ancho_dia
                        - if b.sigue_antes { 0.0 } else { 3.0 * e }
                        - if b.sigue_despues { 0.0 } else { 3.0 * e },
                    alto: ALTO_BARRA * e,
                };
                self.barra(pz, r, b, datos, movible);
            }
            for (c, n_ocultas) in ocultas {
                let texto = format!("+{n_ocultas}");
                pz.p.texto(
                    &texto,
                    x0 + c as f32 * ancho_dia + 6.0 * e,
                    ys + alto_semana - 18.0 * e,
                    11.0 * e,
                    pz.t.apagado,
                );
            }
        }
        *self.apuntes.borrow_mut() = Apuntes {
            x: x0,
            y: y0,
            ancho: ancho_dia,
            alto: alto_semana,
            semanas,
        };
        let total = ALTO_CABECERA * e
            + ALTO_DIAS * e
            + alto_semana * self.apuntes.borrow().semanas.len() as f32;
        total.min(zona.alto)
    }
}

impl PintorDeCalendario {
    fn dia_bajo(&self, (x, y): (f32, f32)) -> Option<Dia> {
        let a = self.apuntes.borrow();
        cal::dia_en_punto(x - a.x, y - a.y, a.ancho, a.alto, &a.semanas)
    }

    fn cabecera(
        &self,
        pz: &Pz,
        zona: RectF,
        datos: &DatosDeVista,
        titulo: &str,
        filas: &cal::FilasDelCalendario,
    ) {
        let e = pz.e;
        let y = zona.y + 6.0 * e;
        let b = |x: f32| RectF {
            x,
            y,
            ancho: 34.0 * e,
            alto: 34.0 * e,
        };
        let mut x = zona.x + 8.0 * e;
        pz.boton_icono(
            b(x),
            &mi::CHEVRON_LEFT,
            Accion::Vista(PedidoDeVista::Interno(-1)),
            true,
        );
        x += 36.0 * e;
        pz.boton_icono(
            b(x),
            &mi::CHEVRON_RIGHT,
            Accion::Vista(PedidoDeVista::Interno(1)),
            true,
        );
        x += 42.0 * e;
        let hoy = pz.tx.t("col-cal-hoy");
        let w = pz.p.medir_texto(&hoy, 13.0 * e).0 + 24.0 * e;
        pz.boton(
            RectF { ancho: w, ..b(x) },
            None,
            &hoy,
            Accion::Vista(PedidoDeVista::Interno(0)),
            Estilo::Normal,
        );
        x += w + 12.0 * e;
        let ancho_sin = if filas.sin_fecha.is_empty() {
            0.0
        } else {
            150.0 * e
        };
        // Mes o Semana, a la derecha.
        let mut xd = zona.x + zona.ancho - ancho_sin - 16.0 * e;
        let modo = modo_de(datos);
        let mut modos = Vec::new();
        for (m, clave) in [
            (ModoCal::Semana, "col-cal-semana"),
            (ModoCal::Mes, "col-cal-mes"),
        ] {
            let texto = pz.tx.t(clave);
            let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 22.0 * e;
            xd -= w + 4.0 * e;
            modos.push((m, texto, xd, w));
        }
        for (m, texto, xm, w) in modos {
            let accion = match &datos.vista.opciones {
                OpcionesVista::Calendario {
                    fecha,
                    modo: actual,
                } if *actual != m => {
                    let mut v = datos.vista.clone();
                    v.opciones = OpcionesVista::Calendario {
                        fecha: fecha.clone(),
                        modo: m,
                    };
                    Accion::Vista(PedidoDeVista::CambiarVista(Box::new(v)))
                }
                _ => Accion::Nada,
            };
            let estilo = if m == modo {
                Estilo::Marcado
            } else {
                Estilo::Normal
            };
            pz.boton(
                RectF {
                    x: xm,
                    ancho: w,
                    ..b(xm)
                },
                None,
                &texto,
                accion,
                estilo,
            );
        }
        pz.p.texto_linea(
            titulo,
            x,
            y + 5.0 * e,
            18.0 * e,
            (xd - x - 8.0 * e).max(0.0),
            pz.t.texto,
        );
        if !filas.sin_fecha.is_empty() {
            let texto = con(pz.tx, "col-cal-n-sin-fecha", &[n(filas.sin_fecha.len())]);
            let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 24.0 * e;
            let menu: Vec<OpcionDeMenu> = filas
                .sin_fecha
                .iter()
                .take(40)
                .map(|id| OpcionDeMenu {
                    texto: datos.valores.titulo_de(id).unwrap_or_default(),
                    marcada: false,
                    accion: Accion::Vista(PedidoDeVista::Abrir(id.clone())),
                })
                .collect();
            pz.boton(
                RectF {
                    x: zona.x + zona.ancho - w - 8.0 * e,
                    ancho: w,
                    ..b(x)
                },
                None,
                &texto,
                Accion::Menu(menu),
                Estilo::Normal,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn celda(
        &self,
        pz: &Pz,
        r: RectF,
        d: &Dia,
        mes: u32,
        datos: &DatosDeVista,
        prop: &Propiedad,
        destino: bool,
    ) {
        let e = pz.e;
        pz.p.trazar(r, 0.5, pz.t.separador);
        if destino {
            pz.p.rellenar(r, con_alfa(pz.t.enviar, 0.12));
        } else if pz.sobre(r) {
            pz.p.rellenar(r, con_alfa(pz.t.fila_sobre, 0.6));
        }
        let numero = d.dia.to_string();
        let (w, _) = pz.p.medir_texto(&numero, 12.0 * e);
        let nx = r.x + 6.0 * e;
        let ny = r.y + 4.0 * e;
        if *d == datos.hoy {
            let rr = (w / 2.0 + 6.0 * e).max(10.0 * e);
            pz.p.circulo((nx + w / 2.0, ny + 8.0 * e), rr, pz.t.enviar);
            pz.p.texto(&numero, nx, ny, 12.0 * e, pz.t.lista);
        } else {
            let c = if d.mes == mes {
                pz.t.texto
            } else {
                pz.t.apagado
            };
            pz.p.texto(&numero, nx, ny, 12.0 * e, c);
        }
        let Some(v) = cal::valor_para_dia(prop, d).filter(|_| !datos.solo_lectura) else {
            return;
        };
        let valores: BTreeMap<IdProp, Valor> = [(prop.id.clone(), v)].into();
        let crear = PedidoDeVista::CrearFila(valores);
        if pz.sobre(r) {
            let b = RectF {
                x: r.x + r.ancho - 26.0 * e,
                y: r.y + 2.0 * e,
                ancho: 24.0 * e,
                alto: 22.0 * e,
            };
            pz.boton_icono(b, &mi::ADD, Accion::Vista(crear.clone()), true);
        }
        let dia = datos.formateador.dia(d, FormatoFecha::Larga, &datos.hoy);
        pz.zona_derecha(r, || {
            Accion::Menu(vec![OpcionDeMenu {
                texto: con(pz.tx, "col-cal-nueva-el", &[t(&dia)]),
                marcada: false,
                accion: Accion::Vista(crear),
            }])
        });
    }

    pub(super) fn barra(
        &self,
        pz: &Pz,
        r: RectF,
        b: &cal::Barra,
        datos: &DatosDeVista,
        movible: bool,
    ) {
        let e = pz.e;
        let id = &b.tramo.fila;
        let elegida = datos.seleccion.contains(id);
        let levantada =
            matches!(datos.arrastre, Some(a) if a.activo && a.agarre == Agarre::Fila(id.clone()));
        let fondo = if elegida {
            pz.t.fila_elegida
        } else if pz.sobre(r) || datos.enfocada == Some(id) {
            con_alfa(pz.t.enviar, 0.30)
        } else {
            con_alfa(pz.t.enviar, 0.18)
        };
        pz.p.rellenar_redondeado(
            r,
            5.0 * e,
            if levantada {
                con_alfa(fondo, 0.4)
            } else {
                fondo
            },
        );
        let titulo = datos.valores.titulo_de(id).unwrap_or_default();
        let texto = match (&b.tramo.hora_desde, b.sigue_antes) {
            (Some(h), false) if !b.tramo.varios_dias() => {
                format!("{:02}:{:02} {titulo}", h.hora, h.minuto)
            }
            _ => titulo,
        };
        pz.texto_centrado(
            &texto,
            r.x + 6.0 * e,
            r,
            11.5 * e,
            r.ancho - 10.0 * e,
            pz.t.texto,
        );
        let clic = PedidoDeVista::Fila(id.clone());
        let pedido = if movible && !datos.seleccionando {
            PedidoDeVista::Agarrar(Agarre::Fila(id.clone()), Box::new(Some(clic)))
        } else {
            clic
        };
        pz.zona(r, Accion::Vista(pedido));
        pz.zona_derecha(r, || Accion::Menu(menu_de_barra(pz, id, datos, movible)));
    }
}

pub(super) fn menu_de_barra(
    pz: &Pz,
    id: &IdFila,
    datos: &DatosDeVista,
    movible: bool,
) -> Vec<OpcionDeMenu> {
    let mut l = vec![OpcionDeMenu {
        texto: pz.tx.t("col-accion-abrir"),
        marcada: false,
        accion: Accion::Vista(PedidoDeVista::Abrir(id.clone())),
    }];
    let Some(p) = prop_fecha(datos).filter(|_| movible) else {
        return l;
    };
    let Some(Valor::Fecha { inicio, fin }) =
        datos.filas.fila(id).and_then(|f| f.valores.get(&p.id))
    else {
        return l;
    };
    let z = zona_del_aparato();
    for (clave, d) in [("col-cal-dia-antes", -1), ("col-cal-dia-despues", 1)] {
        l.push(OpcionDeMenu {
            texto: pz.tx.t(clave),
            marcada: false,
            accion: Accion::Vista(PedidoDeVista::PonerValor(
                id.clone(),
                p.id.clone(),
                Some(cal::mover_dias(inicio, fin.as_ref(), d, &z)),
            )),
        });
    }
    l.push(OpcionDeMenu {
        texto: pz.tx.t("col-cal-quitar-fecha"),
        marcada: false,
        accion: Accion::Vista(PedidoDeVista::PonerValor(id.clone(), p.id.clone(), None)),
    });
    l
}
