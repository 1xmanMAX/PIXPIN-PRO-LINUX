//! **Buscar en el chat saltando de un resultado a otro**, como en Windows
//! 0.25.38 (`ventana_chat/buscar_en_el_chat.rs`, el `BuscarEnElChat.kt` de
//! Android). Antes la lupa filtraba las burbujas; ahora la conversacion se
//! queda entera, el resultado por el que se va lleva su franja y se centra, y
//! abajo, en el sitio de la caja de escribir, esta lo de buscar: cuantos hay
//! («3 de 12», el 1 es el mas nuevo), las dos flechas y «Ver en lista», que
//! deja solo los que casan como antes.
//!
//! Teclado: Intro, al anterior (mas viejo); con Mayus, al siguiente; ↑ y ↓,
//! igual que las flechas. Las cuentas son las de Windows
//! (`pindesk_ui::buscar_en_el_chat`).

use pindesk_geom::Rect;
use pindesk_render::icono::material;
use pindesk_render::{Color, Pintor, RectF};
use pindesk_ui::buscar_en_el_chat as cuentas;

use super::{Principal, Z, cuerpo, sombra_pastilla};
use crate::ui::{self, caja};

const TAM: f32 = 14.0;

#[derive(Debug, Default)]
pub(super) struct Estado {
    /// Se ven solo los que casan («Ver en lista»).
    como_lista: bool,
    /// Por cual se va (el id de su mensaje).
    actual: Option<String>,
    /// Lo buscado la ultima vez que se eligio por cual ir.
    buscado: Option<String>,
    /// A que mensaje hay que llevar la vista en el proximo pintado.
    pub(super) ir_a: Option<usize>,
}

impl Principal {
    /// Hay algo escrito en la lupa.
    pub(super) fn filtrando(&self) -> bool {
        self.buscando_en_chat && !self.en_chat.trim().is_empty()
    }

    /// Se ven solo los que casan, y no la conversacion.
    pub(super) fn en_lista(&self) -> bool {
        self.buscar.como_lista && self.filtrando()
    }

    /// **Los mensajes que llevan lo buscado**, en el orden del chat (el
    /// ultimo, el mas nuevo), sin acentos.
    pub(super) fn hallados(&self) -> Vec<usize> {
        if !self.filtrando() {
            return Vec::new();
        }
        let q = ui::sin_acentos(self.en_chat.trim());
        (0..self.mensajes.len())
            .filter(|&i| {
                let m = &self.mensajes[i];
                ui::sin_acentos(&cuerpo(m)).contains(&q) || ui::sin_acentos(&m.nombre).contains(&q)
            })
            .collect()
    }

    /// Donde esta, entre los hallados, por el que se va.
    fn donde(&self, hallados: &[usize]) -> usize {
        self.buscar
            .actual
            .as_deref()
            .and_then(|id| hallados.iter().position(|&i| self.mensajes[i].id == id))
            .unwrap_or(hallados.len().saturating_sub(1))
    }

    /// El id del resultado que lleva la franja, si se va saltando por la
    /// conversacion.
    pub(super) fn id_del_hallado(&self) -> Option<String> {
        if self.filtrando() && !self.en_lista() {
            self.buscar.actual.clone()
        } else {
            None
        }
    }

    /// **Al dia con lo buscado**, antes de pintar: al escribir se va al mas
    /// nuevo; si solo cambio el chat, se sigue en el mismo.
    pub(super) fn buscar_al_dia(&mut self) {
        if !self.buscando_en_chat {
            let ir_a = self.buscar.ir_a.take();
            self.buscar = Estado {
                ir_a,
                ..Estado::default()
            };
            return;
        }
        let v = self.hallados();
        let misma = self.buscar.buscado.as_deref() == Some(self.en_chat.as_str());
        let ids: Vec<&str> = v.iter().map(|&i| self.mensajes[i].id.as_str()).collect();
        if misma
            && self
                .buscar
                .actual
                .as_deref()
                .is_some_and(|a| ids.contains(&a))
        {
            return;
        }
        let k = cuentas::por_cual(&ids, self.buscar.actual.as_deref(), misma);
        let nuevo = ids.get(k).map(|id| (*id).to_string());
        let otro = nuevo != self.buscar.actual;
        self.buscar.actual = nuevo;
        self.buscar.buscado = Some(self.en_chat.clone());
        if otro && !self.en_lista() {
            self.buscar.ir_a = v.get(k).copied();
        }
    }

    /// Al resultado de al lado (`paso` -1, mas viejo).
    pub(super) fn buscar_mover(&mut self, paso: i32) {
        let v = self.hallados();
        if v.is_empty() || self.en_lista() {
            return;
        }
        let i = v[cuentas::mover(self.donde(&v), paso, v.len())];
        self.buscar.actual = Some(self.mensajes[i].id.clone());
        self.buscar.ir_a = Some(i);
    }

    /// «Ver en lista» y «Ver en el chat».
    pub(super) fn buscar_alternar_lista(&mut self) {
        if self.buscar.como_lista {
            let v = self.hallados();
            self.buscar.como_lista = false;
            self.buscar.ir_a = v.get(self.donde(&v)).copied();
        } else {
            self.buscar.como_lista = true;
            self.desde_abajo = 0.0;
        }
    }

    /// En la lista de lo encontrado, un clic lleva a su sitio en la
    /// conversacion.
    pub(super) fn a_su_sitio(&mut self, i: usize) {
        self.buscar.como_lista = false;
        self.buscar.actual = self.mensajes.get(i).map(|m| m.id.clone());
        self.buscar.ir_a = Some(i);
    }

    /// **Se apaga la lupa**: la vista se queda en el resultado en el que se
    /// estaba (o vuelve abajo si no habia ninguno).
    pub(super) fn cerrar_busqueda(&mut self) {
        let v = self.hallados();
        let aqui = (!v.is_empty()).then(|| v[self.donde(&v)]);
        self.buscando_en_chat = false;
        self.en_chat.clear();
        self.buscar = Estado {
            ir_a: aqui,
            ..Estado::default()
        };
        if aqui.is_none() {
            self.desde_abajo = 0.0;
        }
    }

    /// Lo que cuenta el pie.
    fn cuenta(&self, v: &[usize]) -> String {
        let mensajes = |n: usize| match n {
            1 => "1 mensaje".to_string(),
            n => format!("{n} mensajes"),
        };
        if !self.filtrando() {
            return mensajes(self.mensajes.len());
        }
        if v.is_empty() {
            return "Nada con eso".into();
        }
        if self.en_lista() {
            return mensajes(v.len());
        }
        format!(
            "{} de {}",
            cuentas::posicion(self.donde(v), v.len()),
            v.len()
        )
    }

    /// **Lo de abajo mientras se busca**, en el sitio `isla` de la caja de
    /// escribir: cuantos hay, las flechas y «Ver en lista».
    pub(super) fn pintar_pie_buscar(&mut self, p: &Pintor, isla: RectF) {
        let c = self.c;
        let v = self.hallados();
        let dicho = self.cuenta(&v);
        let rotulo = if self.en_lista() {
            "Ver en el chat"
        } else {
            "Ver en lista"
        };
        let (w_dicho, h) = p.medir_texto(&dicho, TAM);
        let icono = 20.0;
        let pide_dia = (14.0 + icono + 8.0 + w_dicho + 16.0).ceil() as u32;
        let pide_lista =
            (!v.is_empty()).then(|| (p.medir_texto(rotulo, TAM).0 + 28.0).ceil() as u32);
        let sitio = Rect {
            x: isla.x.round() as i32,
            y: isla.y.round() as i32,
            ancho: isla.ancho.max(0.0).round() as u32,
            alto: isla.alto.max(0.0).round() as u32,
        };
        let pie = cuentas::pie(
            sitio,
            pide_dia,
            pide_lista,
            v.len() > 1 && !self.en_lista(),
            100,
        );
        let rf = |r: Rect| caja(r.x as f32, r.y as f32, r.ancho as f32, r.alto as f32);
        let pastilla = |p: &Pintor, r: RectF| {
            sombra_pastilla(p, r, r.alto / 2.0);
            p.rellenar_redondeado(r, r.alto / 2.0, c.pildora);
        };
        let y = |r: RectF| r.y + (r.alto - h) / 2.0;
        // Cuantos hay.
        let dia = rf(pie.dia);
        pastilla(p, dia);
        let x = dia.x + 14.0;
        ui::icono_en(
            p,
            &material::SEARCH,
            caja(x, dia.y + (dia.alto - icono) / 2.0, icono, icono),
            icono,
            c.pildora_texto,
        );
        let tx = x + icono + 8.0;
        ui::texto_en(
            p,
            &dicho,
            caja(
                tx,
                dia.y,
                (dia.x + dia.ancho - 10.0 - tx).max(0.0),
                dia.alto,
            ),
            TAM,
            Color {
                a: 0.75,
                ..c.pildora_texto
            },
        );
        if let (Some(arriba), Some(abajo)) = (pie.anterior, pie.siguiente) {
            let (arriba, abajo) = (rf(arriba), rf(abajo));
            pastilla(
                p,
                caja(arriba.x, arriba.y, arriba.ancho + abajo.ancho, arriba.alto),
            );
            for (r, dibujo, z) in [
                (arriba, &material::KEYBOARD_ARROW_UP, Z::BuscarAnterior),
                (abajo, &material::KEYBOARD_ARROW_DOWN, Z::BuscarSiguiente),
            ] {
                if self.encima == Some(z) {
                    p.circulo(
                        (r.x + r.ancho / 2.0, r.y + r.alto / 2.0),
                        r.alto / 2.0 - 2.0,
                        Color {
                            a: 0.12,
                            ..c.pildora_texto
                        },
                    );
                }
                ui::icono_en(p, dibujo, r, 24.0, c.pildora_texto);
                self.zonas.poner(r, z);
            }
        }
        if let Some(r) = pie.lista {
            let r = rf(r);
            pastilla(p, r);
            p.texto(rotulo, r.x + 14.0, y(r), TAM, c.pildora_texto);
            self.zonas.poner(r, Z::BuscarLista);
        }
    }
}
