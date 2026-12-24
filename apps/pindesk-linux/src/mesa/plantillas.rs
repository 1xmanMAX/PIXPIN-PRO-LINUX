//! **Las plantillas en la Mesa** (PT8, §10.3): `PlantillasEnMesa.kt` y lo
//! de `PlantillasEnPantalla.kt` / `NuevaColeccion.kt` de Android a la
//! manera del escritorio.
//!
//! - **De fila**: «+ Nueva» usa la de por defecto de la vista; sin ella, si
//!   hay plantillas, pregunta (el boton derecho pregunta siempre). «⋯ →
//!   Plantillas de …» las gestiona: nueva, desde la fila enfocada, por
//!   defecto en la vista, duplicar y borrar (cada cosa entra en deshacer).
//! - **De coleccion propias, que viajan**: «⋯ → Guardar como plantilla»
//!   (con o sin las filas como ejemplo). Cada una es un mensaje MINIAPP
//!   «plantilla» del chat reservado [`CHAT`], con su documento de registros
//!   (`plantillas::propias`): viaja con la sincronizacion de siempre y no se
//!   ve como chat. «+ Coleccion nueva» deja elegir entre en blanco, las de
//!   serie (`plantillas::serie`: obra y estudios) y ellas.

use std::sync::Arc;

use pindesk_almacen::AlmacenDeMensajes;
use pindesk_bases::modelo::*;
use pindesk_bases::plantillas::modo::RepositorioDePlantilla;
use pindesk_bases::plantillas::serie::{self, GrupoDePlantillas};
use pindesk_bases::plantillas::{fila as pf, propias};
use pindesk_bases::repositorio::Azar;
use pindesk_bases::servicios::PlantillaDeBase;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::conectores::Encima;
use super::hojas::Pila;
use super::textos::{con, con_n, t};
use super::{Accion, Campo, Estilo, OpcionDeMenu, mi};

use pindesk_proyecto::almacen::CHAT_DE_PLANTILLAS as CHAT;

/// Lo que se hace con las plantillas.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum AccionDePlantilla {
    /// Una fila nueva con esa plantilla de fila (nada = en blanco).
    FilaCon(Option<String>),
    /// Una plantilla de fila vacia.
    NuevaVacia,
    /// La fila enfocada (o la abierta) como plantilla de fila.
    DesdeFila,
    /// La de por defecto de la vista de ahora (nada = ninguna).
    Defecto(Option<String>),
    Duplicar(String),
    Borrar(String),
    /// Abrir la gestion de las plantillas de fila.
    Gestionar,
    /// Guardar la coleccion como plantilla (con las filas de ejemplo o no).
    GuardarColeccion(bool),
    /// Editar esa plantilla de fila como una fila (modo plantilla).
    Editar(String),
    /// Salir del modo plantilla.
    Terminar,
    /// Cambiar el nombre de la que se edita; con un id, la abre antes.
    Renombrar(Option<String>),
    /// Poner un valor relativo (Hoy, Yo…) o quitarlo, en la plantilla que
    /// se edita.
    Relativo(IdProp, Option<ValorPlantilla>),
    /// «+ Coleccion nueva»: en blanco o desde una plantilla propia.
    NuevaColeccion,
    /// Crear la coleccion: en blanco (nada) o desde esa plantilla propia.
    ColeccionDesde(Option<String>),
    /// Crear la coleccion desde esa plantilla de serie (obra o estudios).
    ColeccionDeSerie(&'static str),
    BorrarPropia(String),
}

fn plantilla(a: AccionDePlantilla) -> Accion {
    Accion::Plantilla(a)
}

/// El nombre de un valor relativo («Hoy», «Yo»…).
fn texto_relativo(tx: &Catalogo, v: &ValorPlantilla) -> String {
    tx.t(match v {
        ValorPlantilla::Hoy => "col-pla-rel-hoy",
        ValorPlantilla::Ahora => "col-pla-rel-ahora",
        ValorPlantilla::Yo => "col-pla-rel-yo",
        ValorPlantilla::EstaPagina => "col-pla-rel-esta-pagina",
        ValorPlantilla::Fijo(_) => "col-pla-rel-ninguno",
    })
}

/// «Valores relativos»: por cada propiedad que los admite, «Ninguno» y los
/// suyos (marcado el puesto).
fn menu_de_relativos(tx: &Catalogo, base: &Base, p: &Plantilla) -> Vec<OpcionDeMenu> {
    let mut v = Vec::new();
    for prop in base.vivas() {
        let opciones = pf::relativos_para(prop);
        if opciones.is_empty() {
            continue;
        }
        let actual = p.valores.get(&prop.id);
        let ninguno = actual.is_none_or(|a| matches!(a, ValorPlantilla::Fijo(_)));
        v.push(OpcionDeMenu {
            texto: con(
                tx,
                "col-pla-rel-de",
                &[t(&prop.nombre), t(&tx.t("col-pla-rel-ninguno"))],
            ),
            marcada: ninguno,
            accion: plantilla(AccionDePlantilla::Relativo(
                prop.id.clone(),
                if ninguno { actual.cloned() } else { None },
            )),
        });
        for o in opciones {
            v.push(OpcionDeMenu {
                texto: con(
                    tx,
                    "col-pla-rel-de",
                    &[t(&prop.nombre), t(&texto_relativo(tx, &o))],
                ),
                marcada: actual == Some(&o),
                accion: plantilla(AccionDePlantilla::Relativo(prop.id.clone(), Some(o))),
            });
        }
    }
    v
}

/// Los textos de las plantillas de serie: `planos_p_titulo` es la clave
/// `col-plt-planos-p-titulo`.
fn textos_de_serie(tx: &Catalogo) -> impl Fn(&str) -> String + '_ {
    move |k: &str| tx.t(&format!("col-plt-{}", k.replace('_', "-")))
}

fn icono_de_serie(id: &str) -> &'static pindesk_render::icono::Icono {
    match id {
        "planos" => &mi::STRAIGHTEN,
        "rfi" => &mi::INFO,
        "incidencias" => &mi::FLAG,
        "actas" => &mi::EDIT_NOTE,
        "asignaturas" => &mi::MENU_BOOK,
        "trabajos" => &mi::DESCRIPTION,
        _ => &mi::CALENDAR_MONTH,
    }
}

// ─────────────────────────────── El almacen ───────────────────────────────

/// El codigo del mensaje de la plantilla `id`: el mismo en todos los
/// aparatos (guardarla otra vez pone al dia el mismo mensaje).
fn uid_de(id: &str) -> String {
    pindesk_proyecto::codigos::de(&format!("plantilla:{id}"))
}

/// Las plantillas propias, por cuando se crearon.
pub(super) fn listar(almacen: &dyn AlmacenDeMensajes) -> Vec<PlantillaDeBase> {
    let Ok(l) = almacen.del_chat(CHAT) else {
        return Vec::new();
    };
    let mut v: Vec<(i64, String, PlantillaDeBase)> = l
        .iter()
        .filter(|m| m.miniapp.as_deref() == Some(propias::DOC))
        .filter_map(|m| {
            let p = propias::leer(&m.texto)?;
            Some((
                propias::creada(&m.texto).unwrap_or(m.cuando),
                p.id.clone(),
                p,
            ))
        })
        .collect();
    v.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    v.into_iter().map(|x| x.2).collect()
}

/// El chat reservado, si aun no esta (o ya llego de otro aparato): mismo id
/// en todos, asi el proyecto se junta.
fn asegurar_chat(raiz: &std::path::Path, ahora: i64, aparato: &str) {
    let mut f = pindesk_proyecto::almacen::Ficha::nueva(
        pindesk_proyecto::almacen::NOMBRE_DEL_CHAT_DE_PLANTILLAS,
        ahora,
        aparato,
    );
    f.id = CHAT.into();
    let r = pindesk_proyecto::almacen::Indice::cambiar(raiz, |i| {
        if i.buscar(CHAT).is_none() {
            i.proyectos.push(f);
        }
        Ok(())
    });
    if let Err(e) = r {
        tracing::warn!(?e, "no se pudo crear el chat de las plantillas");
    }
}

/// Pone o anade el mensaje de `p`.
fn guardar(
    almacen: &dyn AlmacenDeMensajes,
    raiz: &std::path::Path,
    aparato: &str,
    p: &PlantillaDeBase,
) -> bool {
    use pindesk_proyecto::cuaderno::{Clase, Mensaje};
    let ahora = super::reloj_ms();
    asegurar_chat(raiz, ahora, aparato);
    let uid = uid_de(&p.id);
    let previo = almacen.por_uid(CHAT, &uid).ok().flatten();
    let cuando = previo
        .as_ref()
        .map_or(ahora, |m| propias::creada(&m.texto).unwrap_or(m.cuando));
    let texto = propias::escribir(p, cuando);
    let numero = almacen
        .del_chat(CHAT)
        .map(|v| v.iter().map(|m| m.numero).max().unwrap_or(0) + 1)
        .unwrap_or(1);
    let r = pindesk_almacen::contrato::transaccion(
        almacen,
        CHAT,
        pindesk_almacen::Espera::Duradera,
        |tr| {
            match previo.clone() {
                Some(m) if m.texto == texto => {}
                Some(mut m) => {
                    m.texto = texto.clone();
                    tr.poner(m);
                }
                None => tr.anadir(vec![Mensaje {
                    id: format!("plantilla-{uid}"),
                    cuando,
                    numero,
                    clase: Some(Clase::MiniApp),
                    texto: texto.clone(),
                    miniapp: Some(propias::DOC.into()),
                    proyecto: Some(CHAT.into()),
                    uid: Some(uid.clone()),
                    aparato: Some(aparato.into()).filter(|a: &String| !a.is_empty()),
                    ..Default::default()
                }]),
            }
            Ok(())
        },
    );
    r.is_ok()
}

fn borrar_propia(almacen: &dyn AlmacenDeMensajes, id: &str) -> bool {
    let uid = uid_de(id);
    pindesk_almacen::contrato::transaccion(almacen, CHAT, pindesk_almacen::Espera::Duradera, |tr| {
        tr.quitar(&[uid.clone()].into());
        Ok(())
    })
    .is_ok()
}

// ─────────────────────────────── Hacer ───────────────────────────────

impl super::Mesa {
    fn almacen_y_raiz(&self) -> Option<(Arc<dyn AlmacenDeMensajes>, std::path::PathBuf)> {
        Some((self.almacen.clone()?, self.raiz.clone()?))
    }

    fn contexto(&self) -> pf::ContextoDePlantilla {
        let ahora = super::ahora_local();
        pf::ContextoDePlantilla {
            hoy: ahora.fecha,
            hora: ahora.hora,
            yo: pf::persona_de(&self.yo),
            pagina: self
                .coleccion
                .as_ref()
                .and_then(|c| c.estado.esta_fila().cloned()),
        }
    }

    /// La plantilla de fila de por defecto de la vista abierta.
    pub(super) fn plantilla_por_defecto(&self) -> Option<Plantilla> {
        let est = &self.coleccion.as_ref()?.estado;
        pf::por_defecto(est.base()?, est.vista()).cloned()
    }

    /// Crear una fila con `id` (nada = en blanco) y `extra` (lo que fija el
    /// sitio donde se pulso); devuelve la creada. En «Ver todas», tambien lo
    /// que fija el filtro de la vista enlazada, para que salga en ella.
    pub(super) fn crear_fila_con(
        &mut self,
        id: Option<&str>,
        extra: std::collections::BTreeMap<IdProp, Valor>,
    ) -> Option<IdFila> {
        let cx = self.contexto();
        let c = self.coleccion.as_mut()?;
        let op = {
            let base = c.estado.base()?;
            let p = pf::de(base, id);
            let mut valores = c.estado.relleno();
            valores.extend(extra);
            pf::crear(base, p, &valores, &cx)
        };
        let f = c.estado.aplicar(op)?.creadas.into_iter().next();
        if f.is_some() {
            c.enfocada = f.clone();
        }
        f
    }

    /// El menu de «+ Nueva» con plantillas: en blanco o una de ellas.
    pub(super) fn menu_de_nueva_fila(&self, tx: &Catalogo) -> Vec<OpcionDeMenu> {
        let Some(est) = self.coleccion.as_ref().map(|c| &c.estado) else {
            return Vec::new();
        };
        let Some(base) = est.base() else {
            return Vec::new();
        };
        let defecto = pf::por_defecto(base, est.vista()).map(|p| p.id.clone());
        let mut l = vec![OpcionDeMenu {
            texto: tx.t("col-pla-en-blanco"),
            marcada: defecto.is_none(),
            accion: plantilla(AccionDePlantilla::FilaCon(None)),
        }];
        for p in pf::vivas(base) {
            l.push(OpcionDeMenu {
                texto: p.nombre.clone(),
                marcada: defecto.as_deref() == Some(p.id.as_str()),
                accion: plantilla(AccionDePlantilla::FilaCon(Some(p.id.clone()))),
            });
        }
        l.push(OpcionDeMenu {
            texto: con(tx, "col-pla-gestionar", &[t(&base.nombre)]),
            marcada: false,
            accion: plantilla(AccionDePlantilla::Gestionar),
        });
        l
    }

    /// Lo de las plantillas en el menu «⋯» de la coleccion.
    pub(super) fn menu_de_plantillas(&self, tx: &Catalogo, v: &mut Vec<OpcionDeMenu>) {
        let Some(base) = self.coleccion.as_ref().and_then(|c| c.estado.base()) else {
            return;
        };
        v.push(OpcionDeMenu {
            texto: con(tx, "col-pla-gestionar", &[t(&base.nombre)]),
            marcada: false,
            accion: plantilla(AccionDePlantilla::Gestionar),
        });
        if self.almacen.is_some() {
            v.push(OpcionDeMenu {
                texto: tx.t("col-plc-guardar-como"),
                marcada: false,
                accion: plantilla(AccionDePlantilla::GuardarColeccion(false)),
            });
            v.push(OpcionDeMenu {
                texto: format!(
                    "{} · {}",
                    tx.t("col-plc-guardar-como"),
                    tx.t("col-plc-con-ejemplos")
                ),
                marcada: false,
                accion: plantilla(AccionDePlantilla::GuardarColeccion(true)),
            });
        }
    }

    pub(super) fn hacer_plantilla(&mut self, a: AccionDePlantilla, textos: &Catalogo) {
        let mut azar = Azar::new(super::reloj_ms() as u64);
        match a.clone() {
            AccionDePlantilla::FilaCon(id) => {
                self.crear_fila_con(id.as_deref(), Default::default());
                self.despues(textos);
            }
            AccionDePlantilla::NuevaVacia | AccionDePlantilla::DesdeFila => {
                let desde = a == AccionDePlantilla::DesdeFila;
                let Some(c) = self.coleccion.as_mut() else {
                    return;
                };
                let op = {
                    let Some(base) = c.estado.base() else {
                        return;
                    };
                    let fila = desde
                        .then(|| {
                            c.documento
                                .as_ref()
                                .map(|d| d.fila.clone())
                                .or_else(|| c.enfocada.clone())
                        })
                        .flatten()
                        .and_then(|id| c.estado.filas().fila(&id).cloned());
                    if desde && fila.is_none() {
                        return;
                    }
                    let nombre = fila
                        .as_ref()
                        .and_then(|f| match base.titulo().and_then(|p| f.valores.get(&p.id)) {
                            Some(Valor::Texto(s)) if !s.trim().is_empty() => Some(s.clone()),
                            _ => None,
                        })
                        .unwrap_or_else(|| textos.t("col-pla-nueva-nombre"));
                    let p = pf::nueva(base, &nombre, &mut azar, fila.as_ref());
                    (p.id.clone(), pf::poner(base, p))
                };
                let (id, op) = op;
                let hecha = c.estado.aplicar(op).is_some();
                self.despues(textos);
                // La vacia se abre en modo plantilla para llenarla.
                if hecha && !desde {
                    self.editar_plantilla(&id, textos);
                }
            }
            AccionDePlantilla::Defecto(id) => {
                let Some(c) = self.coleccion.as_mut() else {
                    return;
                };
                let op = match (c.estado.base(), c.estado.vista()) {
                    (Some(b), Some(v)) => pf::marcar_por_defecto(b, v, id.as_deref()),
                    _ => return,
                };
                c.estado.aplicar(op);
                self.despues(textos);
            }
            AccionDePlantilla::Duplicar(id) | AccionDePlantilla::Borrar(id) => {
                let borrar = matches!(&a, AccionDePlantilla::Borrar(_));
                let Some(c) = self.coleccion.as_mut() else {
                    return;
                };
                let op = {
                    let Some(b) = c.estado.base() else {
                        return;
                    };
                    let Some(p) = pf::de(b, Some(&id)) else {
                        return;
                    };
                    if borrar {
                        pf::borrar(b, p, super::reloj_ms())
                    } else {
                        let nombre = con(textos, "col-pla-copia-de", &[t(&p.nombre)]);
                        pf::duplicar(b, p, &nombre, &mut azar)
                    }
                };
                c.estado.aplicar(op);
                self.despues(textos);
            }
            AccionDePlantilla::Gestionar => {
                self.menu = None;
                self.encima = Some(Encima::Plantillas);
                self.encima_scroll = 0.0;
            }
            AccionDePlantilla::GuardarColeccion(con_filas) => {
                let Some((almacen, raiz)) = self.almacen_y_raiz() else {
                    return;
                };
                let Some(c) = self.coleccion.as_ref() else {
                    return;
                };
                let Some(base) = c.estado.base() else {
                    return;
                };
                let filas: Vec<Fila> = c.estado.filas().filas().cloned().collect();
                let id = pindesk_proyecto::codigos::nuevo();
                let p = propias::desde_coleccion(base, &filas, &id, &base.nombre, con_filas);
                let texto = if guardar(&*almacen, &raiz, &self.aparato, &p) {
                    con(textos, "col-plc-guardada", &[t(&p.nombre)])
                } else {
                    textos.t("col-exp-error")
                };
                self.avisar(texto);
            }
            AccionDePlantilla::Editar(id) => self.editar_plantilla(&id, textos),
            AccionDePlantilla::Terminar => self.terminar_plantilla(textos),
            AccionDePlantilla::Renombrar(id) => {
                if let Some(id) = id {
                    self.editar_plantilla(&id, textos);
                }
                let nombre = self.plantilla_que_se_edita().map(|p| p.nombre);
                let Some(nombre) = nombre else {
                    return;
                };
                let caja = self.caja(&Campo::NombrePlantilla);
                caja.poner_texto(&nombre);
                caja.elegir_todo();
                self.foco_campo = Some(Campo::NombrePlantilla);
            }
            AccionDePlantilla::Relativo(prop, v) => {
                let Some(c) = self.coleccion.as_mut() else {
                    return;
                };
                let Some(id) = c.plantilla.clone() else {
                    return;
                };
                let op = c.estado.base().and_then(|b| {
                    pf::de(b, Some(&id)).map(|p| pf::poner(b, pf::con_valor(p, &prop, v)))
                });
                if let Some(op) = op {
                    c.estado.aplicar(op);
                }
            }
            AccionDePlantilla::NuevaColeccion => {
                let propias = self
                    .almacen
                    .as_ref()
                    .map(|a| listar(&**a))
                    .unwrap_or_default();
                self.menu = None;
                self.encima = Some(Encima::NuevaColeccion(propias));
                self.encima_scroll = 0.0;
            }
            AccionDePlantilla::ColeccionDeSerie(id) => {
                self.encima = None;
                if let Some(s) = serie::de(id) {
                    let p = s.construir(&textos_de_serie(textos), self.contexto().hoy);
                    self.crear_coleccion_desde(None, Some(&p), textos);
                }
            }
            AccionDePlantilla::ColeccionDesde(id) => {
                let p = match (&self.encima, id) {
                    (Some(Encima::NuevaColeccion(l)), Some(id)) => {
                        l.iter().find(|p| p.id == id).cloned()
                    }
                    _ => None,
                };
                self.encima = None;
                self.crear_coleccion_desde(None, p.as_ref(), textos);
            }
            AccionDePlantilla::BorrarPropia(id) => {
                if let Some(a) = self.almacen.clone()
                    && borrar_propia(&*a, &id)
                    && let Some(Encima::NuevaColeccion(l)) = self.encima.as_mut()
                {
                    l.retain(|p| p.id != id);
                }
            }
        }
    }

    /// **El modo plantilla**: la coleccion se abre otra vez sobre
    /// [`RepositorioDePlantilla`], que enseña la plantilla como su unica
    /// fila, y esa fila se abre como documento. Lo hecho entra en el
    /// deshacer de siempre.
    fn editar_plantilla(&mut self, id: &str, textos: &Catalogo) {
        let Some(base) = self.coleccion.as_ref().map(|c| c.estado.id.clone()) else {
            return;
        };
        let modo = RepositorioDePlantilla::new(self.repo.clone(), base.clone(), id);
        let fila = modo.fila.clone();
        let repo: pindesk_bases::interfaz::RepoCompartido =
            std::rc::Rc::new(std::cell::RefCell::new(modo));
        self.encima = None;
        self.abrir_coleccion_con(&base, repo, textos);
        if let Some(c) = self.coleccion.as_mut() {
            c.plantilla = Some(id.into());
        }
        self.abrir_fila(&fila, textos);
    }

    fn plantilla_que_se_edita(&self) -> Option<Plantilla> {
        let c = self.coleccion.as_ref()?;
        pf::de(c.estado.base()?, c.plantilla.as_deref()).cloned()
    }

    /// El nombre escrito arriba (Intro o pulsar fuera): vacio o el mismo,
    /// se queda el que tenia.
    pub(super) fn guardar_nombre_de_plantilla(&mut self, textos: &Catalogo) {
        self.foco_campo = None;
        let nombre = self.texto_de(&Campo::NombrePlantilla).trim().to_string();
        let Some(p) = self
            .plantilla_que_se_edita()
            .filter(|p| !nombre.is_empty() && p.nombre != nombre)
        else {
            return;
        };
        if let Some(c) = self.coleccion.as_mut()
            && let Some(op) = c.estado.base().map(|b| pf::renombrar(b, &p, &nombre))
        {
            c.estado.aplicar(op);
            self.despues(textos);
        }
    }

    /// Fuera del modo plantilla: la coleccion de verdad, otra vez.
    pub(super) fn terminar_plantilla(&mut self, textos: &Catalogo) {
        let Some(base) = self.coleccion.as_ref().map(|c| c.estado.id.clone()) else {
            return;
        };
        self.abrir_coleccion(&base, textos);
    }

    /// La banda de arriba del modo plantilla: el aviso, los valores
    /// relativos y «Terminar». Devuelve lo que queda para el documento.
    pub(super) fn pintar_modo_plantilla(
        &self,
        pz: &super::Pz,
        r: RectF,
        c: &super::Coleccion,
        id: &str,
    ) -> RectF {
        let e = pz.e;
        let tx = pz.tx;
        let Some(base) = c.estado.base() else {
            return r;
        };
        let Some(p) = pf::de(base, Some(id)) else {
            return r;
        };
        let alto = 76.0 * e;
        let banda = RectF { alto, ..r };
        pz.p.rellenar(banda, super::con_alfa(pz.t.enviar, 0.14));
        let nombre = if p.nombre.trim().is_empty() {
            tx.t("col-pla-nueva-nombre")
        } else {
            p.nombre.clone()
        };
        pz.p.icono(
            &mi::EDIT,
            RectF {
                x: r.x + 16.0 * e,
                y: r.y + 12.0 * e,
                ancho: 20.0 * e,
                alto: 20.0 * e,
            },
            pz.t.enviar,
        );
        let ancho_boton = 220.0 * e;
        let ancho_texto = (r.ancho - 56.0 * e - ancho_boton).max(40.0 * e);
        // El nombre se cambia pulsandolo.
        if self.foco_campo == Some(Campo::NombrePlantilla) {
            self.campo(
                pz,
                RectF {
                    x: r.x + 40.0 * e,
                    y: r.y + 5.0 * e,
                    ancho: ancho_texto.min(360.0 * e),
                    alto: 30.0 * e,
                },
                Campo::NombrePlantilla,
                &tx.t("col-pla-nueva-nombre"),
            );
        } else {
            let texto = con(tx, "col-pla-editando", &[t(&nombre)]);
            let w = pz.p.medir_texto(&texto, 14.0 * e).0.min(ancho_texto);
            let caja = RectF {
                x: r.x + 40.0 * e,
                y: r.y + 7.0 * e,
                ancho: w + 12.0 * e,
                alto: 26.0 * e,
            };
            if pz.sobre(caja) {
                pz.p.rellenar_redondeado(caja, 6.0 * e, pz.t.fila_sobre);
            }
            pz.p.texto_linea(
                &texto,
                r.x + 46.0 * e,
                r.y + 12.0 * e,
                14.0 * e,
                ancho_texto,
                pz.t.texto,
            );
            pz.zona(caja, plantilla(AccionDePlantilla::Renombrar(None)));
        }
        // Los relativos puestos, o la explicacion.
        let relativos: Vec<String> = base
            .vivas()
            .into_iter()
            .filter_map(|prop| match p.valores.get(&prop.id) {
                Some(v) if !matches!(v, ValorPlantilla::Fijo(_)) => Some(con(
                    tx,
                    "col-pla-rel-de",
                    &[t(&prop.nombre), t(&texto_relativo(tx, v))],
                )),
                _ => None,
            })
            .collect();
        let nota = if relativos.is_empty() {
            tx.t("col-pla-editando-desc")
        } else {
            relativos.join(" · ")
        };
        pz.p.texto_linea(
            &nota,
            r.x + 46.0 * e,
            r.y + 38.0 * e,
            12.0 * e,
            ancho_texto,
            pz.t.apagado,
        );
        let mut x = r.x + r.ancho - 16.0 * e;
        let terminar = tx.t("col-pla-terminar");
        let w = pz.p.medir_texto(&terminar, 13.0 * e).0 + 32.0 * e;
        x -= w;
        pz.boton(
            RectF {
                x,
                y: r.y + 20.0 * e,
                ancho: w,
                alto: 36.0 * e,
            },
            None,
            &terminar,
            plantilla(AccionDePlantilla::Terminar),
            Estilo::Primario,
        );
        let menu = menu_de_relativos(tx, base, p);
        if !menu.is_empty() {
            let texto = tx.t("col-pla-relativos");
            let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 32.0 * e;
            x -= w + 8.0 * e;
            pz.boton(
                RectF {
                    x,
                    y: r.y + 20.0 * e,
                    ancho: w,
                    alto: 36.0 * e,
                },
                None,
                &texto,
                Accion::Menu(menu),
                Estilo::Normal,
            );
        }
        RectF {
            y: r.y + alto,
            alto: (r.alto - alto).max(0.0),
            ..r
        }
    }

    // ─────────────────────────────── Pintar ───────────────────────────────

    /// La gestion de las plantillas de fila de la coleccion abierta.
    pub(super) fn pintar_plantillas(&self, pila: &mut Pila) {
        let pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        let Some(est) = self.coleccion.as_ref().map(|c| &c.estado) else {
            return;
        };
        let Some(base) = est.base() else {
            return;
        };
        let escribe = !est.solo_lectura() && !base.id.es_del_sistema();
        let vivas = pf::vivas(base);
        if vivas.is_empty() {
            pila.nota(&tx.t("col-pla-ninguna"));
        }
        let defecto = pf::por_defecto(base, est.vista()).map(|p| p.id.clone());
        let vista = est.vista().map(|v| v.nombre.clone()).unwrap_or_default();
        for p in vivas {
            let r = pila.r(56.0);
            let (props, secciones) = pf::resumen(base, p);
            let mut resumen = con(
                tx,
                "col-pla-resumen",
                &[
                    t(&con_n(tx, "col-pla-n-propiedades", props)),
                    t(&con_n(tx, "col-pla-n-secciones", secciones)),
                ],
            );
            let es_defecto = defecto.as_deref() == Some(p.id.as_str());
            if es_defecto {
                resumen = format!("{} · {resumen}", tx.t("col-pla-por-defecto"));
            }
            let mut menu = vec![OpcionDeMenu {
                texto: tx.t("col-pla-crear"),
                marcada: false,
                accion: plantilla(AccionDePlantilla::FilaCon(Some(p.id.clone()))),
            }];
            if escribe {
                menu.push(OpcionDeMenu {
                    texto: tx.t("col-pla-editar"),
                    marcada: false,
                    accion: plantilla(AccionDePlantilla::Editar(p.id.clone())),
                });
                menu.push(OpcionDeMenu {
                    texto: tx.t("col-renombrar"),
                    marcada: false,
                    accion: plantilla(AccionDePlantilla::Renombrar(Some(p.id.clone()))),
                });
                menu.push(OpcionDeMenu {
                    texto: if es_defecto {
                        tx.t("col-pla-quitar-defecto")
                    } else {
                        con(tx, "col-pla-marcar-defecto", &[t(&vista)])
                    },
                    marcada: es_defecto,
                    accion: plantilla(AccionDePlantilla::Defecto(
                        (!es_defecto).then(|| p.id.clone()),
                    )),
                });
                menu.push(OpcionDeMenu {
                    texto: tx.t("col-pla-duplicar"),
                    marcada: false,
                    accion: plantilla(AccionDePlantilla::Duplicar(p.id.clone())),
                });
                menu.push(OpcionDeMenu {
                    texto: tx.t("col-pla-borrar"),
                    marcada: false,
                    accion: plantilla(AccionDePlantilla::Borrar(p.id.clone())),
                });
            }
            pz.fila_grande(
                r,
                &mi::DESCRIPTION,
                &p.nombre,
                Some(&resumen),
                Accion::Menu(menu),
            );
            pila.y += r.alto + 2.0 * e;
        }
        if !escribe {
            return;
        }
        pila.y += 8.0 * e;
        let mut boton = |texto: String, a: AccionDePlantilla, estilo: Estilo| {
            let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 48.0 * e;
            pz.boton(
                RectF {
                    x: pila.x + 12.0 * e,
                    y: pila.y,
                    ancho: w,
                    alto: 36.0 * e,
                },
                Some(&mi::ADD),
                &texto,
                plantilla(a),
                estilo,
            );
            pila.y += 44.0 * e;
        };
        boton(
            tx.t("col-pla-nueva"),
            AccionDePlantilla::NuevaVacia,
            Estilo::Primario,
        );
        let hay_fila = self
            .coleccion
            .as_ref()
            .is_some_and(|c| c.documento.is_some() || c.enfocada.is_some());
        if hay_fila {
            boton(
                tx.t("col-plc-guardar-como"),
                AccionDePlantilla::DesdeFila,
                Estilo::Normal,
            );
        }
    }

    /// «Nueva coleccion»: en blanco o desde una plantilla propia.
    pub(super) fn pintar_nueva_coleccion(&self, pila: &mut Pila, propias: &[PlantillaDeBase]) {
        let pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        pila.nota(&tx.t("col-plc-subtitulo"));
        let r = pila.r(56.0);
        pz.fila_grande(
            r,
            &mi::ADD,
            &tx.t("col-plc-en-blanco"),
            Some(&tx.t("col-plc-en-blanco-desc")),
            plantilla(AccionDePlantilla::ColeccionDesde(None)),
        );
        pila.y += r.alto + 8.0 * e;
        let ts = textos_de_serie(tx);
        for g in [GrupoDePlantillas::Obra, GrupoDePlantillas::Estudios] {
            pila.titulo(&ts(g.clave()));
            for s in serie::TODAS.iter().filter(|s| s.grupo == g) {
                let r = pila.r(56.0);
                pz.fila_grande(
                    r,
                    icono_de_serie(s.id),
                    &s.nombre(&ts),
                    Some(&s.descripcion(&ts)),
                    plantilla(AccionDePlantilla::ColeccionDeSerie(s.id)),
                );
                pila.y += r.alto + 2.0 * e;
            }
            pila.y += 6.0 * e;
        }
        if propias.is_empty() {
            return;
        }
        pila.titulo(&tx.t("col-plc-mias"));
        for p in propias {
            let r = pila.r(56.0);
            let resumen = con(
                tx,
                "col-plc-resumen",
                &[
                    t(&con_n(tx, "col-pla-n-propiedades", p.esquema.vivas().len())),
                    t(&con_n(
                        tx,
                        "col-plc-n-vistas",
                        p.esquema.vistas_vivas().len(),
                    )),
                    t(&con_n(tx, "col-n-filas", p.filas_de_ejemplo.len())),
                ],
            );
            let borrar = RectF {
                x: r.x + r.ancho - 40.0 * e,
                y: r.y + (r.alto - 32.0 * e) / 2.0,
                ancho: 32.0 * e,
                alto: 32.0 * e,
            };
            pz.fila_grande(
                RectF {
                    ancho: r.ancho - 44.0 * e,
                    ..r
                },
                &mi::DESCRIPTION,
                &p.nombre,
                Some(&resumen),
                plantilla(AccionDePlantilla::ColeccionDesde(Some(p.id.clone()))),
            );
            pz.boton_icono(
                borrar,
                &mi::DELETE,
                Accion::Menu(vec![OpcionDeMenu {
                    texto: tx.t("col-plc-borrar"),
                    marcada: false,
                    accion: plantilla(AccionDePlantilla::BorrarPropia(p.id.clone())),
                }]),
                true,
            );
            pila.y += r.alto + 2.0 * e;
        }
    }
}
