//! **Comentarios por bloque de una fila** (PT7, §10.1; `ComentariosDeBloque`,
//! `ComentariosEnDisco` y `ComentariosDelBloque` de Android).
//!
//! Van donde los de las notas: `pins/draw/anot-<uid>.comentarios.json` del
//! chat de la coleccion, con el codigo del mensaje de la fila, en el formato
//! de `pindesk_docs::md_comentarios`. Cada hilo lleva `bloque` en su resto:
//! aqui se cuelga de su bloque aunque el texto cambie; quien no lo conoce lo
//! ve como un comentario anclado a la cita (el texto del bloque). Viajan y
//! se borran con su mensaje, como lo anotado de cualquier adjunto.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

use pindesk_bases::interfaz::cuerpo;
use pindesk_bases::modelo::*;
use pindesk_docs::md_comentarios::{self as mc, Ancla, Comentarios, Hilo};
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::conectores::{AccionEncima, Encima};
use super::hojas::Pila;
use super::textos::con_n;
use super::{Accion, Campo, Estilo, Pz, mi};

/// La clave del bloque en el resto de un hilo.
const CLAVE: &str = "bloque";

/// Los comentarios de un bloque, abiertos encima.
pub(super) struct ComentariosAbiertos {
    pub fila: IdFila,
    pub bloque: IdBloque,
    pub fichero: Comentarios,
    /// A que hilo se responde con lo escrito (nada = un hilo nuevo).
    pub responder: Option<String>,
    /// El fichero no se entiende: no se escribe encima (se perderia).
    pub ilegible: bool,
}

/// Cuantos hilos abiertos tiene cada bloque de la fila enfocada (el
/// contador junto al bloque), releido como mucho cada pocos segundos.
#[derive(Default)]
pub(super) struct Contadores {
    de: Option<(IdFila, Instant, BTreeMap<String, usize>)>,
}

fn bloque_de(h: &Hilo) -> Option<&str> {
    h.resto.get(CLAVE)?.as_str()
}

/// Los hilos de `bloque`.
fn hilos<'a>(c: &'a Comentarios, bloque: &IdBloque) -> Vec<&'a Hilo> {
    c.comentarios
        .iter()
        .filter(|h| bloque_de(h) == Some(bloque.as_str()))
        .collect()
}

/// Cuantos hilos abiertos tiene cada bloque.
fn abiertos_por_bloque(c: &Comentarios) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for h in c.comentarios.iter().filter(|h| !h.resuelto) {
        if let Some(b) = bloque_de(h) {
            *m.entry(b.to_string()).or_insert(0) += 1;
        }
    }
    m
}

/// El codigo del mensaje de una fila: el suyo, o el del mensaje en una
/// fila del sistema (`msg:<uid>`).
fn uid_de(fila: &IdFila) -> String {
    fila.as_str()
        .trim_start_matches("msg:")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

impl super::Mesa {
    /// Quien escribe en este equipo (el de las pegatinas y las notas).
    fn quien_comenta(&self) -> mc::Quien {
        let q = super::quien(self.raiz.as_deref());
        mc::Quien {
            autor: q.autor,
            aparato: q.aparato,
        }
    }

    /// El fichero de los comentarios de `fila` (de la coleccion abierta).
    fn fichero_de_comentarios(&self, fila: &IdFila) -> Option<PathBuf> {
        let raiz = self.raiz.clone()?;
        let base = self.coleccion.as_ref()?.estado.id.clone();
        if base.es_del_sistema() {
            return None;
        }
        let sitio = pindesk_proyecto::anotado::Base {
            raiz,
            chat: pindesk_almacen::colecciones::chat_de(base.as_str()),
            base: format!("{}{}", pindesk_sincro::anotado::PREFIJO, uid_de(fila)),
        };
        Some(sitio.fichero(pindesk_sincro::anotado::COMENTARIOS))
    }

    /// Lee los de `fila`; `Err` si el fichero esta pero no se entiende.
    fn leer_comentarios(&self, fila: &IdFila) -> Result<Comentarios, String> {
        let Some(f) = self.fichero_de_comentarios(fila) else {
            return Ok(Comentarios::default());
        };
        match pindesk_proyecto::anotado::leer(&f) {
            None => Ok(Comentarios::default()),
            Some(t) => mc::leer(&t),
        }
    }

    /// Se pueden comentar las filas de esta coleccion.
    pub(super) fn se_comenta(&self) -> bool {
        self.fichero_de_comentarios(&IdFila::new("x")).is_some()
    }

    /// El contador de hilos abiertos de `bloque` en `fila`.
    pub(super) fn comentarios_abiertos(&self, fila: &IdFila, bloque: &IdBloque) -> usize {
        let mut c = self.contadores.borrow_mut();
        let viejo = match &c.de {
            Some((f, cuando, _)) => f != fila || cuando.elapsed().as_secs() >= 3,
            None => true,
        };
        if viejo {
            let m = self
                .leer_comentarios(fila)
                .map(|x| abiertos_por_bloque(&x))
                .unwrap_or_default();
            c.de = Some((fila.clone(), Instant::now(), m));
        }
        c.de.as_ref()
            .and_then(|(_, _, m)| m.get(bloque.as_str()).copied())
            .unwrap_or(0)
    }

    pub(super) fn abrir_comentarios(&mut self, bloque: IdBloque) {
        let Some(fila) = self
            .coleccion
            .as_ref()
            .and_then(|c| c.documento.as_ref())
            .map(|d| d.fila.clone())
        else {
            return;
        };
        let (fichero, ilegible) = match self.leer_comentarios(&fila) {
            Ok(c) => (c, false),
            Err(e) => {
                tracing::warn!(%e, "comentarios de la fila ilegibles");
                (Comentarios::default(), true)
            }
        };
        self.menu = None;
        self.encima = Some(Encima::Comentarios(Box::new(ComentariosAbiertos {
            fila,
            bloque,
            fichero,
            responder: None,
            ilegible,
        })));
        self.encima_scroll = 0.0;
        self.caja(&Campo::Comentario).vaciar();
        self.foco_campo = Some(Campo::Comentario);
    }

    /// Escribe el fichero de los comentarios abiertos.
    fn guardar_comentarios(&mut self) {
        let Some(Encima::Comentarios(c)) = &self.encima else {
            return;
        };
        if c.ilegible {
            return;
        }
        let Some(f) = self.fichero_de_comentarios(&c.fila) else {
            return;
        };
        if let Some(d) = f.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if let Err(e) = pindesk_proyecto::anotado::escribir(&f, &mc::escribir(&c.fichero)) {
            tracing::warn!(?e, "no se pudieron guardar los comentarios de la fila");
        }
        self.contadores.borrow_mut().de = None;
    }

    /// Lo escrito: un hilo nuevo sobre el bloque o una respuesta.
    pub(super) fn enviar_comentario(&mut self) {
        let texto = self.texto_de(&Campo::Comentario);
        if texto.trim().is_empty() {
            return;
        }
        let cita = self
            .coleccion
            .as_ref()
            .and_then(|c| {
                let Some(Encima::Comentarios(a)) = &self.encima else {
                    return None;
                };
                c.estado
                    .filas()
                    .fila(&a.fila)?
                    .cuerpo
                    .iter()
                    .find(|b| b.id == a.bloque)
                    .map(cuerpo::texto_de)
            })
            .unwrap_or_default();
        let quien = self.quien_comenta();
        let ahora = super::reloj_ms();
        let Some(Encima::Comentarios(a)) = self.encima.as_mut() else {
            return;
        };
        if a.ilegible {
            return;
        }
        let hecho = match a.responder.take() {
            Some(h) => a.fichero.responder(&h, &quien, ahora, &texto).is_some(),
            None => {
                let cita: String = cita.chars().take(200).collect();
                let ancla = Ancla {
                    cita: if cita.trim().is_empty() {
                        "¶".into()
                    } else {
                        cita
                    },
                    ..Default::default()
                };
                match a.fichero.nuevo(ancla, &quien, ahora, &texto) {
                    Some(id) => {
                        if let Some(h) = a.fichero.comentarios.iter_mut().find(|h| h.id == id) {
                            h.resto.insert(
                                CLAVE.into(),
                                serde_json::Value::String(a.bloque.as_str().into()),
                            );
                        }
                        true
                    }
                    None => false,
                }
            }
        };
        if hecho {
            self.caja(&Campo::Comentario).vaciar();
            self.guardar_comentarios();
        }
    }

    pub(super) fn hacer_comentario(&mut self, a: AccionEncima) {
        let quien = self.quien_comenta();
        let ahora = super::reloj_ms();
        let Some(Encima::Comentarios(c)) = self.encima.as_mut() else {
            return;
        };
        match a {
            AccionEncima::Responder(h) => {
                c.responder = Some(h);
                self.foco_campo = Some(Campo::Comentario);
            }
            AccionEncima::Resolver(h, si) => {
                if c.fichero.resolver(&h, si, &quien, ahora) {
                    self.guardar_comentarios();
                }
            }
            AccionEncima::EnviarComentario => self.enviar_comentario(),
            _ => {}
        }
    }

    pub(super) fn pintar_comentarios(&self, pila: &mut Pila, c: &ComentariosAbiertos) {
        let pz: &Pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        let lista = hilos(&c.fichero, &c.bloque);
        if lista.is_empty() {
            pila.nota(&tx.t("col-com-vacio"));
        } else {
            let abiertos = lista.iter().filter(|h| !h.resuelto).count();
            pila.titulo(&con_n(tx, "col-com-n", abiertos));
        }
        for h in lista {
            self.pintar_un_comentario(pila, &h.autor, h.cuando, &h.texto, 0.0, h.resuelto);
            for r in &h.respuestas {
                self.pintar_un_comentario(pila, &r.autor, r.cuando, &r.texto, 16.0, h.resuelto);
            }
            if !c.ilegible {
                let mut x = pila.x + 12.0 * e;
                for (texto, a) in [
                    (
                        tx.t("col-com-responder"),
                        AccionEncima::Responder(h.id.clone()),
                    ),
                    (
                        tx.t(if h.resuelto {
                            "col-com-reabrir"
                        } else {
                            "col-com-resolver"
                        }),
                        AccionEncima::Resolver(h.id.clone(), !h.resuelto),
                    ),
                ] {
                    let w = pz.p.medir_texto(&texto, 12.5 * e).0 + 20.0 * e;
                    let marcado = matches!(&a, AccionEncima::Responder(id) if c.responder.as_deref() == Some(id.as_str()));
                    pz.boton(
                        RectF {
                            x,
                            y: pila.y,
                            ancho: w,
                            alto: 28.0 * e,
                        },
                        None,
                        &texto,
                        Accion::Encima(Box::new(a)),
                        if marcado {
                            Estilo::Marcado
                        } else {
                            Estilo::Plano
                        },
                    );
                    x += w + 6.0 * e;
                }
                pila.y += 36.0 * e;
            }
            pz.p.linea(
                (pila.x + 12.0 * e, pila.y),
                (pila.x + pila.ancho - 12.0 * e, pila.y),
                1.0,
                pz.t.separador,
            );
            pila.y += 8.0 * e;
        }
        if c.ilegible {
            return;
        }
        // La caja para escribir y «Enviar».
        pila.y += 6.0 * e;
        let enviar = tx.t("col-com-enviar");
        let wb = pz.p.medir_texto(&enviar, 13.0 * e).0 + 32.0 * e;
        let r = pila.r(36.0);
        self.campo(
            pz,
            RectF {
                x: r.x + 12.0 * e,
                ancho: (r.ancho - 32.0 * e - wb).max(0.0),
                ..r
            },
            Campo::Comentario,
            &tx.t(if c.responder.is_some() {
                "col-com-responder"
            } else {
                "col-com-escribir"
            }),
        );
        pz.boton(
            RectF {
                x: r.x + r.ancho - wb - 12.0 * e,
                ancho: wb,
                ..r
            },
            Some(&mi::SEND),
            &enviar,
            Accion::Encima(Box::new(AccionEncima::EnviarComentario)),
            Estilo::Primario,
        );
        pila.y += 44.0 * e;
    }

    fn pintar_un_comentario(
        &self,
        pila: &mut Pila,
        autor: &str,
        cuando: i64,
        texto: &str,
        sangria: f32,
        resuelto: bool,
    ) {
        let pz: &Pz = pila.pz;
        let e = pz.e;
        let x = pila.x + (12.0 + sangria) * e;
        let ancho = (pila.ancho - (24.0 + sangria) * e).max(0.0);
        let fecha = self
            .coleccion
            .as_ref()
            .and_then(|c| {
                self.con_datos(c, |d| {
                    let dia = pindesk_bases::fecha::Dia::de_ordinal(
                        (cuando + super::reloj_local_ms() - super::reloj_ms())
                            .div_euclid(86_400_000),
                    );
                    d.formateador.dia(&dia, FormatoFecha::Corta, &d.hoy)
                })
            })
            .unwrap_or_default();
        let cab = if fecha.is_empty() {
            autor.to_string()
        } else {
            format!("{autor} · {fecha}")
        };
        pz.p.texto_linea(&cab, x, pila.y + 4.0 * e, 12.0 * e, ancho, pz.t.apagado);
        let color = if resuelto { pz.t.apagado } else { pz.t.texto };
        pz.p.texto_ajustado(texto, x, pila.y + 22.0 * e, 14.0 * e, ancho, color);
        let (_, h) = pz.p.medir_texto_ajustado(texto, 14.0 * e, ancho);
        pila.y += 28.0 * e + h;
    }
}

/// El contador junto a un bloque: abre sus comentarios.
pub(super) fn pintar_contador(pz: &Pz, r: RectF, n: usize, bloque: &IdBloque) {
    let e = pz.e;
    let texto = n.to_string();
    let w = pz.p.medir_texto(&texto, 11.5 * e).0 + 30.0 * e;
    let c = RectF {
        x: r.x + r.ancho + 4.0 * e,
        y: r.y + 2.0 * e,
        ancho: w,
        alto: 22.0 * e,
    };
    pz.p.rellenar_redondeado(c, 11.0 * e, pz.t.fila_sobre);
    pz.p.icono(
        &mi::FORUM,
        RectF {
            x: c.x + 6.0 * e,
            y: c.y + 4.0 * e,
            ancho: 14.0 * e,
            alto: 14.0 * e,
        },
        pz.t.apagado,
    );
    pz.p.texto(
        &texto,
        c.x + 22.0 * e,
        c.y + 4.0 * e,
        11.5 * e,
        pz.t.apagado,
    );
    pz.zona(
        c,
        Accion::Encima(Box::new(AccionEncima::Comentarios(bloque.clone()))),
    );
}

/// El titulo de lo de encima.
pub(super) fn titulo(tx: &Catalogo) -> String {
    tx.t("col-com-del-bloque")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn hilos_colgados_de_su_bloque() {
        let mut c = Comentarios::default();
        let q = mc::Quien {
            autor: "Ana".into(),
            aparato: "ap1".into(),
        };
        for (b, texto) in [("b1", "uno"), ("b1", "dos"), ("b2", "tres")] {
            let ancla = Ancla {
                cita: "cita".into(),
                ..Default::default()
            };
            let id = c.nuevo(ancla, &q, 1, texto).unwrap();
            let h = c.comentarios.iter_mut().find(|h| h.id == id).unwrap();
            h.resto
                .insert(CLAVE.into(), serde_json::Value::String(b.into()));
        }
        let id = c.comentarios[1].id.clone();
        assert!(c.resolver(&id, true, &q, 2));
        assert_eq!(2, hilos(&c, &IdBloque::new("b1")).len());
        let m = abiertos_por_bloque(&c);
        assert_eq!(Some(&1), m.get("b1"));
        assert_eq!(Some(&1), m.get("b2"));
        // Lo escrito se lee igual (la clave del bloque viaja en el resto).
        let otra = mc::leer(&mc::escribir(&c)).unwrap();
        assert_eq!(m, abiertos_por_bloque(&otra));
        assert_eq!("x_y", uid_de(&IdFila::new("msg:x/y")));
    }
}
