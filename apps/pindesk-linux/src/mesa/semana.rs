//! **La vista Semana del calendario** (§9.5): `SemanaYHojas.kt` de Android
//! a la manera del escritorio. Los siete dias con su numero; arriba lo de
//! todo el dia y los rangos largos como barras (con carriles, como mucho
//! tres y «+n»), y debajo las 24 franjas horarias con los bloques con hora
//! (los que se solapan, en columnas). **Arrastrar un bloque** cambia el dia
//! y la hora (de 15 en 15 minutos); una barra de arriba solo cambia de dia.
//! El boton derecho en un hueco crea una fila ese dia a esa hora. La hora
//! es la del reloj del aparato.

use std::collections::BTreeMap;

use pindesk_bases::fecha::{Dia, Hora, Instante};
use pindesk_bases::interfaz::calendario as cal;
use pindesk_bases::modelo::*;
use pindesk_render::RectF;

use super::calendario::{PintorDeCalendario, menu_de_barra};
use super::pintores::{Agarre, Arrastre, DatosDeVista, PedidoDeVista};
use super::textos::{con, t};
use super::{Accion, OpcionDeMenu, Pz, con_alfa, zona_del_aparato};

const ALTO_CABECERA: f32 = 48.0;
const ALTO_DIAS: f32 = 60.0;
const MARGEN_HORAS: f32 = 56.0;
const ALTO_CARRIL: f32 = 24.0;
const CARRILES_ARRIBA: usize = 3;
const ALTO_HORA: f32 = 48.0;
/// Los minutos a los que se ajusta un bloque al soltarlo.
const PASO: u32 = 15;

/// Lo apuntado al pintar la Semana: donde empiezan las columnas de los
/// dias, su ancho, el borde de arriba de las franjas (ya desplazado) y el de
/// su caja en pantalla.
#[derive(Default)]
pub(super) struct ApuntesDeSemana {
    x: f32,
    ancho: f32,
    y_rejilla: f32,
    y_horas: f32,
    alto_hora: f32,
    dias: Vec<Dia>,
}

impl ApuntesDeSemana {
    fn dia_en(&self, x: f32) -> Option<Dia> {
        if self.ancho <= 0.0 || x < self.x {
            return None;
        }
        self.dias.get(((x - self.x) / self.ancho) as usize).copied()
    }
}

fn hora_de(minuto: u32) -> Hora {
    Hora::hm(minuto / 60, minuto % 60)
}

impl PintorDeCalendario {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pintar_semana(
        &self,
        pz: &Pz,
        zona: RectF,
        datos: &DatosDeVista,
        prop: &Propiedad,
        semana: &[Dia],
        filas: &cal::FilasDelCalendario,
        movible: bool,
        scroll: f32,
    ) -> f32 {
        let e = pz.e;
        let x0 = zona.x + MARGEN_HORAS * e;
        let ancho = (zona.x + zona.ancho - 8.0 * e - x0) / 7.0;
        // Arriba lo de todo el dia y lo que dura mas de una noche; abajo lo
        // que tiene hora y cabe en un dia.
        let (arriba, con_hora): (Vec<cal::Tramo>, Vec<cal::Tramo>) = filas
            .tramos
            .iter()
            .cloned()
            .partition(|t| t.todo_el_dia() || t.desde.dias_hasta(&t.hasta) > 1);
        let barras = cal::barras_de_semana(semana, &arriba, true);
        let carriles = barras
            .iter()
            .map(|b| b.carril + 1)
            .max()
            .unwrap_or(0)
            .min(CARRILES_ARRIBA);
        let ocultas = barras
            .iter()
            .filter(|b| b.carril >= CARRILES_ARRIBA)
            .count();
        let arrastrando = datos
            .arrastre
            .filter(|a| a.activo && matches!(a.agarre, Agarre::Fila(_)));
        let destino = arrastrando.and_then(|a| self.apuntes_semana.borrow().dia_en(a.punto.0));
        // Los dias: inicial y numero.
        let y_dias = zona.y + ALTO_CABECERA * e;
        let nombres = cal::dias_de_semana(super::calendario::primer_dia(datos));
        for (i, d) in semana.iter().enumerate() {
            let r = RectF {
                x: x0 + i as f32 * ancho,
                y: y_dias,
                ancho,
                alto: ALTO_DIAS * e,
            };
            if destino == Some(*d) {
                pz.p.rellenar_redondeado(r, 12.0 * e, con_alfa(pz.t.enviar, 0.15));
            }
            let nombre = pz.tx.t(&format!("horario-dia-{}", nombres[i] - 1));
            let w = pz.p.medir_texto(&nombre, 12.0 * e).0.min(ancho - 4.0 * e);
            pz.p.texto_linea(
                &nombre,
                r.x + (ancho - w) / 2.0,
                r.y + 4.0 * e,
                12.0 * e,
                w,
                pz.t.apagado,
            );
            let numero = d.dia.to_string();
            let tam = 15.0 * e;
            let (nw, _) = pz.p.medir_texto(&numero, tam);
            let centro = (r.x + ancho / 2.0, r.y + 38.0 * e);
            let color = if *d == datos.hoy {
                pz.p.circulo(centro, 15.0 * e, pz.t.enviar);
                pz.t.lista
            } else {
                pz.t.texto
            };
            pz.p.texto(
                &numero,
                centro.0 - nw / 2.0,
                centro.1 - tam * 0.65,
                tam,
                color,
            );
        }
        // Las barras de todo el dia.
        let y_barras = y_dias + ALTO_DIAS * e;
        let alto_barras =
            carriles as f32 * ALTO_CARRIL * e + if carriles > 0 { 6.0 * e } else { 0.0 };
        if ocultas > 0 {
            pz.p.texto(
                &format!("+{ocultas}"),
                zona.x + 12.0 * e,
                y_barras + 4.0 * e,
                12.0 * e,
                pz.t.apagado,
            );
        } else if carriles > 0 {
            pz.p.texto_linea(
                &pz.tx.t("col-cal-todo-el-dia"),
                zona.x + 4.0 * e,
                y_barras + 6.0 * e,
                10.0 * e,
                MARGEN_HORAS * e - 8.0 * e,
                pz.t.apagado,
            );
        }
        for b in &barras {
            if b.carril >= CARRILES_ARRIBA {
                continue;
            }
            let r = RectF {
                x: x0 + b.col0 as f32 * ancho + 1.0 * e,
                y: y_barras + 3.0 * e + b.carril as f32 * ALTO_CARRIL * e,
                ancho: (b.col1 - b.col0 + 1) as f32 * ancho - 2.0 * e,
                alto: ALTO_CARRIL * e - 3.0 * e,
            };
            self.barra(pz, r, b, datos, movible);
        }
        let y_rejilla = y_barras + alto_barras;
        pz.p.linea(
            (zona.x, y_rejilla + 0.5),
            (zona.x + zona.ancho, y_rejilla + 0.5),
            1.0,
            pz.t.separador,
        );
        // Las franjas horarias, desplazables.
        let caja = RectF {
            x: zona.x,
            y: y_rejilla + 1.0,
            ancho: zona.ancho,
            alto: (zona.y + zona.alto - y_rejilla - 1.0).max(0.0),
        };
        let alto_hora = ALTO_HORA * e;
        // Al llegar a una semana, se abre en la primera hora con algo (o a
        // las 8:00), con una hora de aire por encima.
        let clave = (datos.base.id.clone(), datos.vista.id.clone(), semana[0]);
        let mut scroll = scroll;
        if self.colocada.borrow().as_ref() != Some(&clave) {
            let primera = semana
                .iter()
                .flat_map(|d| cal::bloques_del_dia(d, &con_hora, 30))
                .map(|b| b.minuto_desde)
                .min()
                .unwrap_or(8 * 60);
            let y = (primera / 60).saturating_sub(1) as f32 * alto_hora;
            pz.pedir_scroll(scroll, y);
            scroll = y;
            *self.colocada.borrow_mut() = Some(clave);
        }
        let y_horas = caja.y - scroll;
        pz.p.con_recorte(caja, |_| {
            let linea = con_alfa(pz.t.separador, 0.6);
            for h in 0..24u32 {
                let y = y_horas + h as f32 * alto_hora;
                if h > 0 {
                    pz.p.linea((x0, y), (x0 + 7.0 * ancho, y), 1.0, linea);
                    let texto = format!("{h:02}:00");
                    let w = pz.p.medir_texto(&texto, 11.0 * e).0;
                    pz.p.texto(
                        &texto,
                        x0 - w - 8.0 * e,
                        y - 7.0 * e,
                        11.0 * e,
                        pz.t.apagado,
                    );
                }
            }
            for (i, d) in semana.iter().enumerate() {
                let col = RectF {
                    x: x0 + i as f32 * ancho,
                    y: y_horas,
                    ancho,
                    alto: 24.0 * alto_hora,
                };
                pz.p.linea((col.x, col.y), (col.x, col.y + col.alto), 1.0, linea);
                if destino == Some(*d) {
                    pz.p.rellenar(col, con_alfa(pz.t.enviar, 0.08));
                } else if *d == datos.hoy {
                    pz.p.rellenar(col, con_alfa(pz.t.enviar, 0.04));
                }
                self.huecos(pz, col, caja, d, prop, datos);
                for b in cal::bloques_del_dia(d, &con_hora, 30) {
                    let w = ancho / b.columnas as f32;
                    let r = RectF {
                        x: col.x + b.columna as f32 * w + 1.0 * e,
                        y: y_horas + b.minuto_desde as f32 / 60.0 * alto_hora,
                        ancho: w - 2.0 * e,
                        alto: ((b.minuto_hasta - b.minuto_desde) as f32 / 60.0 * alto_hora)
                            .max(22.0 * e)
                            - 1.0,
                    };
                    if r.y + r.alto < caja.y || r.y > caja.y + caja.alto {
                        continue;
                    }
                    self.bloque(pz, r, &b, datos, movible);
                }
            }
            // La linea de ahora.
            if let Some(i) = semana.iter().position(|d| *d == datos.hoy) {
                let h = super::ahora_local().hora;
                let y = y_horas + (h.hora * 60 + h.minuto) as f32 / 60.0 * alto_hora;
                let x = x0 + i as f32 * ancho;
                pz.p.linea((x, y), (x + ancho, y), 2.0 * e, super::celdas::ROJO);
                pz.p.circulo((x, y), 4.0 * e, super::celdas::ROJO);
            }
        });
        // El bloque que se arrastra, con el raton.
        if let Some(a) = arrastrando
            && let Agarre::Fila(id) = &a.agarre
        {
            let titulo = datos.valores.titulo_de(id).unwrap_or_default();
            let r = RectF {
                x: a.punto.0 - ancho / 2.0,
                y: a.punto.1 - 12.0 * e,
                ancho: ancho - 4.0 * e,
                alto: 24.0 * e,
            };
            pz.p.rellenar_redondeado(r, 5.0 * e, con_alfa(pz.t.enviar, 0.45));
            pz.texto_centrado(
                &titulo,
                r.x + 6.0 * e,
                r,
                11.5 * e,
                r.ancho - 10.0 * e,
                pz.t.texto,
            );
        }
        *self.apuntes_semana.borrow_mut() = ApuntesDeSemana {
            x: x0,
            ancho,
            y_rejilla,
            y_horas,
            alto_hora,
            dias: semana.to_vec(),
        };
        (y_rejilla - zona.y) + 24.0 * alto_hora + 8.0 * e
    }

    /// El boton derecho de un hueco: una fila nueva ese dia a esa hora (de
    /// media en media hora).
    fn huecos(
        &self,
        pz: &Pz,
        col: RectF,
        caja: RectF,
        d: &Dia,
        prop: &Propiedad,
        datos: &DatosDeVista,
    ) {
        if datos.solo_lectura || prop.tipo != TipoProp::Fecha {
            return;
        }
        let visible = RectF {
            y: col.y.max(caja.y),
            alto: (col.y + col.alto).min(caja.y + caja.alto) - col.y.max(caja.y),
            ..col
        };
        if visible.alto <= 0.0 || !pz.sobre(visible) {
            return;
        }
        let Some(y) = pz.punto_del_raton().map(|l| l.y as f32) else {
            return;
        };
        let minuto = cal::minuto_en_altura(y - col.y, col.alto / 24.0, 30);
        let hora = hora_de(minuto);
        let rango = matches!(prop.config, ConfigProp::Fecha { rango: true, .. });
        let inicio = Instante::con_hora(*d, hora, None);
        let fin =
            rango.then(|| Instante::con_hora(*d, hora_de((minuto + 60).min(23 * 60 + 59)), None));
        let valores: BTreeMap<IdProp, Valor> =
            [(prop.id.clone(), Valor::Fecha { inicio, fin })].into();
        let cuando = format!(
            "{} {:02}:{:02}",
            datos.formateador.dia(d, FormatoFecha::Larga, &datos.hoy),
            hora.hora,
            hora.minuto
        );
        pz.zona_derecha(visible, || {
            Accion::Menu(vec![OpcionDeMenu {
                texto: con(pz.tx, "col-cal-nueva-el", &[t(&cuando)]),
                marcada: false,
                accion: Accion::Vista(PedidoDeVista::CrearFila(valores)),
            }])
        });
    }

    fn bloque(
        &self,
        pz: &Pz,
        r: RectF,
        b: &cal::BloqueDeHora,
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
        pz.p.rellenar(
            RectF {
                ancho: 3.0 * e,
                ..r
            },
            pz.t.enviar,
        );
        let titulo = datos.valores.titulo_de(id).unwrap_or_default();
        let hora = format!("{:02}:{:02}", b.minuto_desde / 60, b.minuto_desde % 60);
        pz.p.texto_linea(
            &titulo,
            r.x + 6.0 * e,
            r.y + 3.0 * e,
            11.5 * e,
            r.ancho - 9.0 * e,
            pz.t.texto,
        );
        if r.alto > 36.0 * e {
            pz.p.texto_linea(
                &hora,
                r.x + 6.0 * e,
                r.y + 19.0 * e,
                10.5 * e,
                r.ancho - 9.0 * e,
                pz.t.apagado,
            );
        }
        let clic = PedidoDeVista::Fila(id.clone());
        let pedido = if movible && !datos.seleccionando {
            PedidoDeVista::Agarrar(Agarre::Fila(id.clone()), Box::new(Some(clic)))
        } else {
            clic
        };
        pz.zona(r, Accion::Vista(pedido));
        pz.zona_derecha(r, || Accion::Menu(menu_de_barra(pz, id, datos, movible)));
    }

    /// Soltar en la Semana: en las franjas, otro dia y otra hora (de 15 en
    /// 15 minutos, si la fecha tiene hora); en las barras, otro dia.
    pub(super) fn soltar_en_semana(
        &self,
        a: &Arrastre,
        id: &IdFila,
        p: &Propiedad,
        datos: &DatosDeVista,
    ) -> Option<PedidoDeVista> {
        let ap = self.apuntes_semana.borrow();
        let dia = ap.dia_en(a.punto.0)?;
        let Some(Valor::Fecha { inicio, fin }) = datos.filas.fila(id)?.valores.get(&p.id) else {
            return None;
        };
        let z = zona_del_aparato();
        let en_franjas = a.punto.1 >= ap.y_rejilla;
        let v = if en_franjas && inicio.hora.is_some() && ap.alto_hora > 0.0 {
            let minuto = cal::minuto_en_altura(a.punto.1 - ap.y_horas, ap.alto_hora, PASO);
            cal::con_hora(inicio, fin.as_ref(), &dia, &hora_de(minuto), &z)
        } else {
            cal::mover_a(inicio, fin.as_ref(), &dia, &z)
        };
        Some(PedidoDeVista::PonerValor(id.clone(), p.id.clone(), Some(v)))
    }
}
