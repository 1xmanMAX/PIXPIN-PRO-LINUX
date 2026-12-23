//! **Los botones de una base** (propiedad BOTON, Android 0.288.1): pulsarlos
//! en la tabla o en la pagina de la fila, y el editor de sus acciones dentro
//! de la hoja de la propiedad. Que se hace y si se puede lo decide
//! `pindesk_bases::botones`; como cambia la lista de acciones,
//! `interfaz::editor_de_boton`. Aqui se pinta, se pregunta y se avisa.

use std::collections::BTreeMap;

use pindesk_bases::botones::{self, Motivo, NoSePuede};
use pindesk_bases::interfaz::Pulsado;
use pindesk_bases::interfaz::editor_de_boton::{self as ed, ClaseDeAccion, Eleccion, Ruta};
use pindesk_bases::modelo::*;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::conectores::{Confirmacion, Encima};
use super::hojas::{AccionDeHoja, BorradorProp, Desplegable, Hoja, Pila, desplegable};
use super::pintores::PedidoDeVista;
use super::textos::{con, n, t};
use super::{Accion, Campo, Coleccion, Estilo, Mesa, OpcionDeMenu, Pz, celdas, mi};

/// Lo que se hace en el editor de un boton.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum AccionDeEditor {
    Confirmar,
    Anadir(ClaseDeAccion),
    Quitar(usize),
    Mover(usize, i32),
    Base(usize, IdBase),
    AnadirValor(usize),
    QuitarValor(Ruta),
    Propiedad(Ruta, IdProp),
    Valor(Ruta, Eleccion),
    /// Una fila de la base relacionada: se suma o se quita.
    Fila(Ruta, IdFila),
    Enlace(usize, IdProp),
}

/// Las bases que hacen falta para pintar el editor, leidas una vez: las que
/// se ofrecen y el esquema de las que usan sus acciones.
#[derive(Debug, Clone, PartialEq, Default)]
pub(in super::super) struct OtrasBases {
    pub nombres: Vec<(IdBase, String)>,
    esquemas: BTreeMap<IdBase, Base>,
}

/// Cuantas filas se ofrecen en un menu.
const FILAS_EN_EL_MENU: usize = 500;

fn hacer(a: AccionDeEditor) -> AccionDeHoja {
    AccionDeHoja::Boton(a)
}

fn en_hoja(a: AccionDeEditor) -> Accion {
    Accion::Hoja(Box::new(hacer(a)))
}

/// Las acciones del borrador, si es un boton.
fn acciones(b: &BorradorProp) -> &[AccionDeBoton] {
    match &b.p.config {
        ConfigProp::Boton { acciones, .. } => acciones,
        _ => &[],
    }
}

fn clave_de_motivo(m: Motivo) -> &'static str {
    match m {
        Motivo::SinAcciones => "col-boton-m-sin-acciones",
        Motivo::PropiedadBorrada => "col-boton-m-borrada",
        Motivo::PropiedadDeOtroTipo => "col-boton-m-tipo",
        Motivo::OpcionBorrada => "col-boton-m-opcion",
        Motivo::ValorNoValido => "col-boton-m-valor",
        Motivo::BaseNoDisponible => "col-boton-m-base",
        Motivo::SinPermiso => "col-boton-m-permiso",
        Motivo::SinEnlace => "col-boton-m-enlace",
        Motivo::AccionDesconocida => "col-boton-m-desconocida",
        Motivo::EnPlantilla => "col-boton-m-plantilla",
    }
}

/// «No se ha hecho nada: la propiedad… (Hojas)».
fn texto_del_fallo(tx: &Catalogo, f: &NoSePuede) -> String {
    let mut s = format!(
        "{}: {}",
        tx.t("col-boton-nada"),
        tx.t(clave_de_motivo(f.motivo))
    );
    if let Some(n) = f.nombre.as_ref().filter(|n| !n.trim().is_empty()) {
        s.push_str(&format!(" ({n})"));
    }
    s
}

/// Donde se pinta (y se pulsa) el boton dentro de su celda.
pub(super) fn caja(pz: &Pz, r: RectF, p: &Propiedad) -> RectF {
    let e = pz.e;
    let w = pz.p.medir_texto(botones::texto_del_boton(p), 13.0 * e).0 + 24.0 * e;
    let alto = (28.0 * e).min(r.alto);
    RectF {
        x: r.x,
        y: r.y + (r.alto - alto) / 2.0,
        ancho: w.min(r.ancho),
        alto,
    }
}

/// El boton de una fila; su zona la apunta quien lo deja pulsar.
pub(super) fn pintar(pz: &Pz, r: RectF, p: &Propiedad) {
    let e = pz.e;
    let c = caja(pz, r, p);
    let fondo = if pz.sobre(c) {
        pz.t.fila_sobre
    } else {
        pz.t.buscador
    };
    pz.p.rellenar_redondeado(c, 8.0 * e, fondo);
    pz.p.trazar_redondeado(c, 8.0 * e, 1.0, pz.t.separador);
    pz.texto_centrado(
        botones::texto_del_boton(p),
        c.x + 12.0 * e,
        c,
        13.0 * e,
        c.ancho - 20.0 * e,
        pz.t.enviar,
    );
}

pub(super) fn zona(pz: &Pz, r: RectF, p: &Propiedad, f: &IdFila) {
    pz.zona(
        caja(pz, r, p),
        Accion::Vista(PedidoDeVista::PulsarBoton(f.clone(), p.id.clone(), false)),
    );
}

impl Mesa {
    /// Pulsa el boton `p` de la fila `f`: pregunta si asi se configuro, lo
    /// hace en un solo paso de deshacer y abre sus enlaces; o dice por que no.
    pub(super) fn pulsar_boton(
        &mut self,
        f: &IdFila,
        p: &IdProp,
        confirmado: bool,
        textos: &Catalogo,
    ) {
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        match c.estado.pulsar_boton(f, p, confirmado) {
            Pulsado::Nada => {}
            Pulsado::NoSePuede(motivo) => self.avisar(texto_del_fallo(textos, &motivo)),
            Pulsado::Preguntar { boton, titulo } => {
                self.encima = Some(Encima::Confirmar(Box::new(Confirmacion {
                    titulo: boton,
                    texto: if titulo.trim().is_empty() {
                        textos.t("col-boton-pregunta")
                    } else {
                        con(textos, "col-boton-pregunta-en", &[t(&titulo)])
                    },
                    boton: textos.t("col-boton-hacer"),
                    accion: Accion::Vista(PedidoDeVista::PulsarBoton(f.clone(), p.clone(), true)),
                })));
                self.encima_scroll = 0.0;
            }
            Pulsado::Fallo => self.despues(textos),
            Pulsado::Hecho(enlaces) => {
                self.despues(textos);
                for u in enlaces {
                    if !super::lugar::abrir_en_el_navegador(&u) {
                        self.avisar(textos.t("col-boton-no-abre"));
                    }
                }
            }
        }
    }

    /// Si la pregunta abierta es la de un boton y se acaba de pulsar.
    pub(super) fn es_el_doble_de_un_boton(&self) -> bool {
        match (&self.encima, &self.coleccion) {
            (Some(Encima::Confirmar(x)), Some(c)) => match &x.accion {
                Accion::Vista(PedidoDeVista::PulsarBoton(f, p, _)) => c.estado.recien_pulsado(f, p),
                _ => false,
            },
            _ => false,
        }
    }

    /// Lee lo que necesita el editor de un boton, una relacion, un rollup o
    /// una formula (las otras bases y sus esquemas) y pone sus campos con lo
    /// que hay en el borrador.
    pub(super) fn preparar_editor(&mut self) {
        self.campos
            .retain(|c, _| !matches!(c, Campo::ValorBoton(_)));
        if matches!(self.foco_campo, Some(Campo::ValorBoton(_))) {
            self.foco_campo = None;
        }
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        let Some(Hoja::Propiedad(b)) = c.hoja.as_ref() else {
            return;
        };
        let mut campos = match &b.p.config {
            ConfigProp::Boton { texto, .. } => vec![(Campo::TextoBoton, texto.clone())],
            ConfigProp::Formula { fuente } => vec![(Campo::Formula, fuente.clone())],
            ConfigProp::Relacion { .. } | ConfigProp::Resumen { .. } => Vec::new(),
            _ => return,
        };
        let editada = b.p.clone();
        c.estado.preparar_edicion(&editada);
        let Some(Hoja::Propiedad(b)) = c.hoja.as_ref() else {
            return;
        };
        let esta = c.estado.id.clone();
        let mut otras = OtrasBases::default();
        {
            let repo = c.estado.repo().borrow();
            otras.nombres = repo
                .bases()
                .into_iter()
                .filter(|x| x.id != esta && !x.id.es_del_sistema())
                .map(|x| (x.id, x.nombre))
                .collect();
            for a in acciones(b) {
                if let AccionDeBoton::CrearFila { base: Some(id), .. } = a
                    && *id != esta
                    && let Some(x) = repo.base(id)
                {
                    otras.esquemas.insert(id.clone(), x);
                }
            }
        }
        // Los campos de los valores que se escriben.
        for r in rutas(acciones(b)) {
            if let Some((p, v)) = propiedad_en(c, b, &otras, &r)
                && ed::se_escribe(p, v)
                && let Some(ValorPlantilla::Fijo(v)) = v
            {
                let texto = c.estado.texto_para_editar(p, Some(v));
                campos.push((Campo::ValorBoton(r), texto));
            }
        }
        if let Some(Hoja::Propiedad(b)) = c.hoja.as_mut() {
            b.otras = otras;
        }
        for (campo, texto) in campos {
            // Lo que se esta escribiendo no se toca.
            if self.foco_campo.as_ref() != Some(&campo) {
                self.caja(&campo).poner_texto(&texto);
            }
        }
        self.comprobar_calculo();
    }

    /// Lo escrito en el texto del boton.
    pub(super) fn texto_de_boton_escrito(&mut self, escrito: &str) {
        if let Some(Hoja::Propiedad(b)) = self.coleccion.as_mut().and_then(|c| c.hoja.as_mut())
            && let ConfigProp::Boton { texto, .. } = &mut b.p.config
        {
            *texto = escrito.trim().chars().take(ed::TEXTO_MAX).collect();
        }
    }

    /// Lo escrito en el valor de una accion, convertido a su tipo; si no
    /// vale, se queda como texto y el editor lo marca.
    pub(super) fn valor_de_boton_escrito(&mut self, r: &Ruta, escrito: &str) {
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        let Some(Hoja::Propiedad(b)) = c.hoja.as_ref() else {
            return;
        };
        let Some((p, _)) = propiedad_en(c, b, &b.otras, r) else {
            return;
        };
        let v = match c.estado.valor_de_texto(p, escrito) {
            Some(Some(v)) => v,
            Some(None) => Valor::Texto(String::new()),
            None => Valor::Texto(escrito.trim().to_string()),
        };
        if let Some(Hoja::Propiedad(b)) = c.hoja.as_mut()
            && let ConfigProp::Boton { acciones, .. } = &mut b.p.config
        {
            ed::poner(acciones, r, Some(ValorPlantilla::Fijo(v)));
        }
    }

    pub(super) fn hacer_en_boton(&mut self, a: AccionDeEditor) {
        use AccionDeEditor as A;
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        let Some(esta) = c.estado.base().cloned() else {
            return;
        };
        let Some(Hoja::Propiedad(b)) = c.hoja.as_ref() else {
            return;
        };
        // La base de la que son las propiedades de `r`, y la propiedad.
        let de = |r: &Ruta, id: &IdProp| {
            esquema_de(&esta, &b.otras, acciones(b), r)?
                .propiedad(id)
                .cloned()
        };
        let mut nuevas = acciones(b).to_vec();
        let mut escribir = None;
        match a {
            A::Confirmar => {
                if let Some(Hoja::Propiedad(b)) = c.hoja.as_mut()
                    && let ConfigProp::Boton { confirmar, .. } = &mut b.p.config
                {
                    *confirmar = !*confirmar;
                }
                return;
            }
            A::Anadir(clase) => {
                let Some(x) = ed::nueva(clase, &esta) else {
                    return;
                };
                nuevas.push(x);
            }
            A::Quitar(i) => {
                if i < nuevas.len() {
                    nuevas.remove(i);
                }
            }
            A::Mover(i, d) => ed::mover(&mut nuevas, i, d),
            A::Base(i, id) => ed::cambiar_base(&mut nuevas, i, &id, &esta.id),
            A::AnadirValor(i) => {
                let destino =
                    esquema_de(&esta, &b.otras, acciones(b), &Ruta::en(i, IdProp::new("")));
                if let Some(d) = destino {
                    ed::anadir_valor(&mut nuevas, i, d, &esta.id);
                }
            }
            A::QuitarValor(r) => ed::poner(&mut nuevas, &r, None),
            A::Propiedad(r, id) => {
                let Some(p) = de(&r, &id) else {
                    return;
                };
                ed::cambiar_propiedad(&mut nuevas, &r, &p, &esta.id);
            }
            A::Valor(r, e) => {
                let Some((id, v)) = ed::valor(&nuevas, &r) else {
                    return;
                };
                let Some(p) = de(&r, id) else {
                    return;
                };
                let v = ed::elegido(&p, &e, v);
                ed::poner(&mut nuevas, &r, v);
                if e == Eleccion::Escribir {
                    escribir = Some(Campo::ValorBoton(r));
                }
            }
            A::Fila(r, f) => {
                let Some((id, v)) = ed::valor(&nuevas, &r) else {
                    return;
                };
                let varias = matches!(
                    de(&r, id).map(|p| p.config),
                    Some(ConfigProp::Relacion { varias: true, .. })
                );
                let mut filas = match v {
                    Some(ValorPlantilla::Fijo(Valor::Relacion(l))) => l.clone(),
                    _ => Default::default(),
                };
                if !filas.remove(&f) {
                    if !varias {
                        filas.clear();
                    }
                    filas.insert(f);
                }
                let v = ValorPlantilla::Fijo(Valor::Relacion(filas));
                ed::poner(&mut nuevas, &r, Some(v));
            }
            A::Enlace(i, p) => {
                if let Some(x @ AccionDeBoton::Abrir(_)) = nuevas.get_mut(i) {
                    *x = AccionDeBoton::Abrir(p);
                }
            }
        }
        if let Some(Hoja::Propiedad(b)) = c.hoja.as_mut()
            && let ConfigProp::Boton { acciones, .. } = &mut b.p.config
        {
            *acciones = nuevas;
        }
        self.preparar_editor();
        if let Some(campo) = escribir {
            self.caja(&campo).elegir_todo();
            self.foco_campo = Some(campo);
        }
    }

    /// Los menus del editor.
    pub(super) fn opciones_de_boton(
        &self,
        c: &Coleccion,
        b: &BorradorProp,
        d: &Desplegable,
        textos: &Catalogo,
    ) -> Vec<OpcionDeMenu> {
        let Some(esta) = c.estado.base() else {
            return Vec::new();
        };
        let op = |texto: String, marcada: bool, a: AccionDeEditor| OpcionDeMenu {
            texto,
            marcada,
            accion: en_hoja(a),
        };
        let l = acciones(b);
        match d {
            Desplegable::BotonAnadir => {
                let url = ed::nueva(ClaseDeAccion::Abrir, esta).is_some();
                let mut v = Vec::new();
                if ed::nueva(ClaseDeAccion::Poner, esta).is_some() {
                    v.push(op(
                        textos.t("col-boton-poner"),
                        false,
                        AccionDeEditor::Anadir(ClaseDeAccion::Poner),
                    ));
                }
                v.push(op(
                    textos.t("col-boton-crear"),
                    false,
                    AccionDeEditor::Anadir(ClaseDeAccion::Crear),
                ));
                v.push(if url {
                    op(
                        textos.t("col-boton-abrir"),
                        false,
                        AccionDeEditor::Anadir(ClaseDeAccion::Abrir),
                    )
                } else {
                    OpcionDeMenu {
                        texto: format!(
                            "{} · {}",
                            textos.t("col-boton-abrir"),
                            textos.t("col-boton-sin-url")
                        ),
                        marcada: false,
                        accion: Accion::Nada,
                    }
                });
                v
            }
            Desplegable::BotonBase(i) => {
                let puesta = match l.get(*i) {
                    Some(AccionDeBoton::CrearFila { base, .. }) => base.as_ref(),
                    _ => return Vec::new(),
                };
                let en_esta = puesta.is_none_or(|x| *x == esta.id);
                std::iter::once(op(
                    textos.t("col-rel-esta-base"),
                    en_esta,
                    AccionDeEditor::Base(*i, esta.id.clone()),
                ))
                .chain(b.otras.nombres.iter().map(|(id, nombre)| {
                    op(
                        nombre_o_sin(textos, nombre),
                        puesta == Some(id),
                        AccionDeEditor::Base(*i, id.clone()),
                    )
                }))
                .collect()
            }
            Desplegable::BotonEnlace(i) => esta
                .vivas()
                .into_iter()
                .filter(|p| p.tipo == TipoProp::Url)
                .map(|p| {
                    op(
                        p.nombre.clone(),
                        l.get(*i) == Some(&AccionDeBoton::Abrir(p.id.clone())),
                        AccionDeEditor::Enlace(*i, p.id.clone()),
                    )
                })
                .collect(),
            Desplegable::BotonPropiedad(r) => {
                let Some(de) = esquema_de(esta, &b.otras, l, r) else {
                    return Vec::new();
                };
                let puesta = ed::valor(l, r).map(|x| x.0.clone());
                ed::ponibles(de)
                    .into_iter()
                    // En la fila nueva, cada propiedad una vez.
                    .filter(|p| {
                        r.prop.is_none()
                            || puesta.as_ref() == Some(&p.id)
                            || ed::valor(l, &Ruta::en(r.accion, p.id.clone())).is_none()
                    })
                    .map(|p| {
                        op(
                            p.nombre.clone(),
                            puesta.as_ref() == Some(&p.id),
                            AccionDeEditor::Propiedad(r.clone(), p.id.clone()),
                        )
                    })
                    .collect()
            }
            Desplegable::BotonValor(r) => {
                let Some((p, v)) = propiedad_en(c, b, &b.otras, r) else {
                    return Vec::new();
                };
                let mut salida = Vec::new();
                for e in ed::elecciones(p, r.prop.is_none(), &esta.id) {
                    if e == Eleccion::Filas {
                        let elegidas = match v {
                            Some(ValorPlantilla::Fijo(Valor::Relacion(l))) => l.clone(),
                            _ => Default::default(),
                        };
                        let filas = filas_para_elegir(c, p, &elegidas, None, textos);
                        salida.extend(filas.unwrap_or_default().into_iter().map(
                            |(id, titulo, puesta)| {
                                op(titulo, puesta, AccionDeEditor::Fila(r.clone(), id))
                            },
                        ));
                        continue;
                    }
                    salida.push(op(
                        texto_de_eleccion(textos, &e),
                        ed::puesta(&e, v),
                        AccionDeEditor::Valor(r.clone(), e),
                    ));
                }
                salida
            }
            _ => Vec::new(),
        }
    }
}

pub(super) fn nombre_o_sin(tx: &Catalogo, nombre: &str) -> String {
    if nombre.trim().is_empty() {
        tx.t("col-sin-nombre")
    } else {
        nombre.to_string()
    }
}

/// Las filas de la base a la que apunta `p`: su id, su titulo y si esta
/// elegida. Las elegidas, delante: que se puedan quitar aunque haya muchas.
/// Nada si la base ya no esta.
pub(super) fn filas_para_elegir(
    c: &Coleccion,
    p: &Propiedad,
    elegidas: &std::collections::BTreeSet<IdFila>,
    sin: Option<&IdFila>,
    textos: &Catalogo,
) -> Option<Vec<(IdFila, String, bool)>> {
    let ConfigProp::Relacion { destino, .. } = &p.config else {
        return None;
    };
    let repo;
    let (b, filas) = if *destino == c.estado.id {
        (c.estado.base()?.clone(), c.estado.filas().clone())
    } else {
        repo = c.estado.repo().borrow();
        (repo.base(destino)?, repo.filas(destino))
    };
    let mut l: Vec<&Fila> = filas.filas().filter(|f| Some(&f.id) != sin).collect();
    l.sort_by_key(|f| !elegidas.contains(&f.id));
    let l = l
        .into_iter()
        .take(FILAS_EN_EL_MENU.max(elegidas.len()))
        .map(|f| {
            let titulo = pindesk_bases::interfaz::enlaces::titulo_de_fila(&b, f);
            let titulo = if titulo.trim().is_empty() {
                textos.t("col-fmt-sin-titulo")
            } else {
                titulo
            };
            (f.id.clone(), titulo, elegidas.contains(&f.id))
        })
        .collect();
    Some(l)
}

fn texto_de_eleccion(tx: &Catalogo, e: &Eleccion) -> String {
    match e {
        Eleccion::Hoy => tx.t("col-pla-rel-hoy"),
        Eleccion::Ahora => tx.t("col-pla-rel-ahora"),
        Eleccion::Yo => tx.t("col-pla-rel-yo"),
        Eleccion::EstaFila => tx.t("col-boton-esta-fila"),
        Eleccion::Escribir | Eleccion::Filas => tx.t("col-boton-elegir"),
        Eleccion::Opcion(_, nombre) => nombre.clone(),
        Eleccion::Marcada => tx.t("col-fmt-si"),
        Eleccion::Vaciar => tx.t("col-vaciar"),
    }
}

/// Todas las rutas de valor de unas acciones.
fn rutas(l: &[AccionDeBoton]) -> Vec<Ruta> {
    l.iter()
        .enumerate()
        .flat_map(|(i, a)| match a {
            AccionDeBoton::Poner { .. } => vec![Ruta::de(i)],
            AccionDeBoton::CrearFila { valores, .. } => {
                valores.keys().map(|p| Ruta::en(i, p.clone())).collect()
            }
            _ => Vec::new(),
        })
        .collect()
}

/// La base de la que son las propiedades de `r`; nada si ya no esta.
fn esquema_de<'a>(
    esta: &'a Base,
    otras: &'a OtrasBases,
    l: &[AccionDeBoton],
    r: &Ruta,
) -> Option<&'a Base> {
    match l.get(r.accion)? {
        AccionDeBoton::CrearFila { base: Some(id), .. } if *id != esta.id => otras.esquemas.get(id),
        _ => Some(esta),
    }
}

/// La propiedad de `r` (viva) y su valor.
fn propiedad_en<'a>(
    c: &'a Coleccion,
    b: &'a BorradorProp,
    otras: &'a OtrasBases,
    r: &'a Ruta,
) -> Option<(&'a Propiedad, Option<&'a ValorPlantilla>)> {
    let l = acciones(b);
    let (id, v) = ed::valor(l, r)?;
    let p = esquema_de(c.estado.base()?, otras, l, r)?
        .propiedad(id)
        .filter(|p| p.borrada.is_none())?;
    Some((p, v))
}

// ─────────────────────────────── Pintar ───────────────────────────────

/// Un desplegable con su nombre delante.
fn con_nombre(pila: &mut Pila, sangria: f32, nombre: &str, valor: &str, d: Desplegable) {
    let pz = pila.pz;
    let e = pz.e;
    let r = pila.r(34.0);
    let x = r.x + (24.0 + sangria) * e;
    let w = 96.0 * e;
    pz.texto_centrado(nombre, x, r, 12.0 * e, w - 8.0 * e, pz.t.apagado);
    desplegable(
        pz,
        RectF {
            x: x + w,
            ancho: (r.x + r.ancho - 48.0 * e - x - w).max(0.0),
            ..r
        },
        valor,
        d,
    );
    pila.y += 40.0 * e;
}

/// El editor de las acciones, dentro de la hoja de la propiedad.
pub(super) fn pintar_editor(m: &Mesa, pila: &mut Pila, c: &Coleccion, b: &BorradorProp) {
    let ConfigProp::Boton {
        acciones: l,
        confirmar,
        ..
    } = &b.p.config
    else {
        return;
    };
    let Some(esta) = c.estado.base() else {
        return;
    };
    let pz = pila.pz;
    let e = pz.e;
    let tx = pz.tx;
    pila.titulo(&tx.t("col-boton-texto"));
    let r = pila.r(36.0);
    m.campo(
        pz,
        RectF {
            x: r.x + 12.0 * e,
            ancho: r.ancho - 24.0 * e,
            ..r
        },
        Campo::TextoBoton,
        &b.p.nombre,
    );
    pila.y += 42.0 * e;
    pila.fila(
        &tx.t("col-boton-confirmar"),
        None,
        *confirmar,
        en_hoja(AccionDeEditor::Confirmar),
    );
    pila.titulo(&tx.t("col-boton-al-pulsar"));
    for (i, a) in l.iter().enumerate() {
        let (icono, clave) = match a {
            AccionDeBoton::Poner { .. } => (&mi::EDIT, "col-boton-poner"),
            AccionDeBoton::CrearFila { .. } => (&mi::LIBRARY_ADD, "col-boton-crear"),
            AccionDeBoton::Abrir(_) => (&mi::PUBLIC, "col-boton-abrir"),
            AccionDeBoton::Desconocida(_) => (&mi::INFO, "col-boton-m-desconocida"),
        };
        let r = pila.r(36.0);
        let lado = 16.0 * e;
        pz.p.icono(
            icono,
            RectF {
                x: r.x + 14.0 * e,
                y: r.y + (r.alto - lado) / 2.0,
                ancho: lado,
                alto: lado,
            },
            pz.t.apagado,
        );
        pz.texto_centrado(
            &tx.t(clave),
            r.x + 38.0 * e,
            r,
            13.0 * e,
            r.ancho - 160.0 * e,
            pz.t.texto,
        );
        let botones = [
            (&mi::KEYBOARD_ARROW_UP, AccionDeEditor::Mover(i, -1), i > 0),
            (
                &mi::KEYBOARD_ARROW_DOWN,
                AccionDeEditor::Mover(i, 1),
                i + 1 < l.len(),
            ),
            (&mi::CLOSE, AccionDeEditor::Quitar(i), true),
        ];
        for (k, (icono, a, activo)) in botones.into_iter().enumerate() {
            pz.boton_icono(
                RectF {
                    x: r.x + r.ancho - (116.0 - k as f32 * 36.0) * e,
                    y: r.y + 2.0 * e,
                    ancho: 32.0 * e,
                    alto: 32.0 * e,
                },
                icono,
                en_hoja(a),
                activo,
            );
        }
        pila.y += 38.0 * e;
        match a {
            AccionDeBoton::Poner { .. } => {
                pintar_valor(m, pila, c, b, &Ruta::de(i));
            }
            AccionDeBoton::CrearFila { base, valores } => {
                let nombre = match base {
                    Some(id) if *id != esta.id => b
                        .otras
                        .nombres
                        .iter()
                        .find(|(x, _)| x == id)
                        .map_or_else(|| tx.t("col-boton-m-base"), |(_, n)| nombre_o_sin(tx, n)),
                    _ => tx.t("col-rel-esta-base"),
                };
                con_nombre(
                    pila,
                    0.0,
                    &tx.t("col-boton-en"),
                    &nombre,
                    Desplegable::BotonBase(i),
                );
                for p in valores.keys() {
                    pintar_valor(m, pila, c, b, &Ruta::en(i, p.clone()));
                }
                let destino = esquema_de(esta, &b.otras, l, &Ruta::de(i));
                let queda = destino
                    .is_some_and(|d| ed::ponibles(d).iter().any(|p| !valores.contains_key(&p.id)));
                if queda {
                    let r = pila.r(32.0);
                    let texto = tx.t("col-boton-anadir-valor");
                    let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 46.0 * e;
                    pz.boton(
                        RectF {
                            x: r.x + 24.0 * e,
                            ancho: w.min(r.ancho - 36.0 * e),
                            ..r
                        },
                        Some(&mi::ADD),
                        &texto,
                        en_hoja(AccionDeEditor::AnadirValor(i)),
                        Estilo::Plano,
                    );
                    pila.y += 38.0 * e;
                }
            }
            AccionDeBoton::Abrir(p) => {
                con_nombre(
                    pila,
                    0.0,
                    &tx.t("col-rollup-propiedad"),
                    &nombre_de(tx, Some(esta), p),
                    Desplegable::BotonEnlace(i),
                );
            }
            AccionDeBoton::Desconocida(_) => {}
        }
        pila.y += 4.0 * e;
    }
    let r = pila.r(34.0);
    let texto = tx.t("col-boton-anadir");
    let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 46.0 * e;
    pz.boton(
        RectF {
            x: r.x + 12.0 * e,
            ancho: w.min(r.ancho - 24.0 * e),
            ..r
        },
        Some(&mi::ADD),
        &texto,
        Accion::Desplegar(Box::new(Desplegable::BotonAnadir)),
        Estilo::Normal,
    );
    pila.y += 42.0 * e;
}

fn nombre_de(tx: &Catalogo, b: Option<&Base>, p: &IdProp) -> String {
    b.and_then(|b| b.propiedad(p))
        .filter(|p| p.borrada.is_none())
        .map_or_else(|| tx.t("col-boton-m-borrada"), |p| p.nombre.clone())
}

/// Una propiedad y lo que se le pone; si se escribe, con su campo debajo.
fn pintar_valor(m: &Mesa, pila: &mut Pila, c: &Coleccion, b: &BorradorProp, r: &Ruta) {
    let pz = pila.pz;
    let e = pz.e;
    let tx = pz.tx;
    let Some((id, _)) = ed::valor(acciones(b), r) else {
        return;
    };
    let base = c
        .estado
        .base()
        .and_then(|x| esquema_de(x, &b.otras, acciones(b), r));
    if r.prop.is_some() {
        let fila = pila.r(34.0);
        pz.boton_icono(
            RectF {
                x: fila.x + fila.ancho - 44.0 * e,
                y: fila.y + 1.0 * e,
                ancho: 32.0 * e,
                alto: 32.0 * e,
            },
            &mi::CLOSE,
            en_hoja(AccionDeEditor::QuitarValor(r.clone())),
            true,
        );
    }
    con_nombre(
        pila,
        0.0,
        &tx.t("col-rollup-propiedad"),
        &nombre_de(tx, base, id),
        Desplegable::BotonPropiedad(r.clone()),
    );
    let (Some((p, v)), Some(base)) = (propiedad_en(c, b, &b.otras, r), base) else {
        return;
    };
    let puesto = match v {
        None => tx.t("col-vaciar"),
        Some(ValorPlantilla::Hoy) => tx.t("col-pla-rel-hoy"),
        Some(ValorPlantilla::Ahora) => tx.t("col-pla-rel-ahora"),
        Some(ValorPlantilla::Yo) => tx.t("col-pla-rel-yo"),
        Some(ValorPlantilla::EstaPagina) => tx.t("col-boton-esta-fila"),
        Some(ValorPlantilla::Fijo(Valor::Relacion(l))) if !l.is_empty() => {
            con(tx, "col-n-filas", &[n(l.len())])
        }
        Some(ValorPlantilla::Fijo(x)) => {
            let hoy = super::ahora_local().fecha;
            let texto = c.estado.formateador.valor(p, Some(x), &hoy, &|_| None);
            if texto.trim().is_empty() || ed::se_escribe(p, v) {
                tx.t("col-boton-elegir")
            } else {
                texto
            }
        }
    };
    con_nombre(
        pila,
        14.0,
        &tx.t("col-boton-valor"),
        &puesto,
        Desplegable::BotonValor(r.clone()),
    );
    if ed::se_escribe(p, v) {
        let fila = pila.r(34.0);
        let x = fila.x + 134.0 * e;
        m.campo(
            pz,
            RectF {
                x,
                ancho: (fila.x + fila.ancho - 48.0 * e - x).max(0.0),
                ..fila
            },
            Campo::ValorBoton(r.clone()),
            &tx.t("col-boton-elegir"),
        );
        pila.y += 38.0 * e;
    }
    if v.is_some_and(|v| !botones::vale(base, p, v)) {
        pz.p.texto_linea(
            &tx.t("col-boton-m-valor"),
            pila.x + 134.0 * e,
            pila.y,
            11.0 * e,
            pila.ancho - 160.0 * e,
            celdas::ROJO,
        );
        pila.y += 20.0 * e;
    }
}

#[cfg(test)]
mod pruebas {
    use super::super::{VK_ABAJO, VK_DERECHA, VK_ENTRAR, VK_ESCAPE, VK_TAB};
    use super::*;
    use pindesk_geom::Punto;
    use pindesk_store::Idioma;

    fn con_una_fila() -> (Mesa, IdFila, Catalogo) {
        let tx = Catalogo::nuevo(Idioma::Espanol);
        let mut m = Mesa::default();
        m.elegir(true);
        m.crear_coleccion_desde(None, None, &tx);
        let c = m.coleccion.as_mut().unwrap();
        let f = c.estado.crear_fila(Default::default()).unwrap();
        (m, f, tx)
    }

    fn hacer_en(m: &mut Mesa, a: Accion, tx: &Catalogo) {
        m.hacer(a, Punto { x: 0, y: 0 }, None, &[], tx);
    }

    fn escribir(m: &mut Mesa, campo: Campo, texto: &str) {
        m.caja(&campo).poner_texto(texto);
        m.campo_cambiado(&campo);
    }

    fn borrador(m: &Mesa) -> &BorradorProp {
        match m.coleccion.as_ref().unwrap().hoja.as_ref() {
            Some(Hoja::Propiedad(b)) => b,
            _ => panic!("sin el editor de propiedad"),
        }
    }

    fn la_de(m: &Mesa, tipo: TipoProp) -> Propiedad {
        let b = m.coleccion.as_ref().unwrap().estado.base().unwrap();
        b.vivas()
            .into_iter()
            .find(|p| p.tipo == tipo)
            .unwrap()
            .clone()
    }

    /// Una columna nueva de `tipo`, eligiendolo en el selector con el teclado.
    fn columna(m: &mut Mesa, tipo: TipoProp, nombre: &str, tx: &Catalogo) -> IdProp {
        hacer_en(m, Accion::Vista(PedidoDeVista::EditarPropiedad(None)), tx);
        assert!(borrador(m).eligiendo);
        escribir(m, Campo::NombrePropiedad, nombre);
        assert!(
            m.tecla_del_selector(VK_TAB, false, tx),
            "del nombre al selector"
        );
        assert_eq!(m.foco_campo, Some(Campo::BuscarTipo));
        escribir(
            m,
            Campo::BuscarTipo,
            &tx.t(super::super::textos::tipo_prop(tipo)),
        );
        assert!(m.tecla_del_selector(VK_ENTRAR, false, tx));
        assert_eq!((borrador(m).p.tipo, borrador(m).eligiendo), (tipo, false));
        m.hacer_hoja(AccionDeHoja::GuardarPropiedad, tx);
        let p = la_de(m, tipo);
        assert_eq!(p.nombre, nombre);
        p.id
    }

    #[test]
    fn el_selector_se_recorre_con_las_flechas_y_escape_lo_pliega() {
        let (mut m, _, tx) = con_una_fila();
        let p = columna(&mut m, TipoProp::Numero, "Hojas", &tx);
        hacer_en(
            &mut m,
            Accion::Vista(PedidoDeVista::CambiarTipo(p.clone())),
            &tx,
        );
        assert_eq!(borrador(&m).foco_tipo, Some(TipoProp::Numero));
        assert!(m.tecla_del_selector(VK_ABAJO, false, &tx));
        assert_eq!(borrador(&m).foco_tipo, Some(TipoProp::Multi));
        assert!(m.tecla_del_selector(VK_DERECHA, false, &tx));
        assert_eq!(borrador(&m).foco_tipo, Some(TipoProp::Estado));
        assert!(m.tecla_del_selector(VK_ESCAPE, false, &tx));
        assert!(!borrador(&m).eligiendo);
        assert_eq!(
            borrador(&m).p.tipo,
            TipoProp::Numero,
            "sin elegir no cambia"
        );
        // Un rollup sin ninguna relacion no se puede elegir.
        m.hacer_hoja(AccionDeHoja::ElegirTipo, &tx);
        m.hacer_hoja(AccionDeHoja::TipoDePropiedad(TipoProp::Resumen), &tx);
        assert_eq!(borrador(&m).p.tipo, TipoProp::Numero);
        // El nombre del editor es el de la propiedad que se abre.
        escribir(&mut m, Campo::NombrePropiedad, "Otra cosa");
        m.cerrar_hoja();
        hacer_en(
            &mut m,
            Accion::Vista(PedidoDeVista::EditarPropiedad(Some(p))),
            &tx,
        );
        assert_eq!(m.texto_de(&Campo::NombrePropiedad), "Hojas");
    }

    #[test]
    fn se_configura_un_boton_y_se_pulsa_con_su_deshacer() {
        let (mut m, f, tx) = con_una_fila();
        let hojas = columna(&mut m, TipoProp::Numero, "Hojas", &tx);
        let btn = columna(&mut m, TipoProp::Boton, "Cerrar", &tx);
        let valor = |m: &Mesa| {
            let e = &m.coleccion.as_ref().unwrap().estado;
            e.filas().fila(&f).unwrap().valores.get(&hojas).cloned()
        };
        // Sin acciones lo dice y no hace nada.
        m.pulsar_boton(&f, &btn, false, &tx);
        let aviso = m.aviso.take().unwrap();
        assert!(aviso.texto.contains(&tx.t("col-boton-m-sin-acciones")));
        assert!(!aviso.deshacer);
        // «Poner un valor»: 12 en Hojas, preguntando antes.
        let editar = Accion::Vista(PedidoDeVista::EditarPropiedad(Some(btn.clone())));
        hacer_en(&mut m, editar, &tx);
        let r = Ruta::de(0);
        for a in [
            AccionDeEditor::Anadir(ClaseDeAccion::Poner),
            AccionDeEditor::Propiedad(r.clone(), hojas.clone()),
            AccionDeEditor::Confirmar,
        ] {
            m.hacer_hoja(AccionDeHoja::Boton(a), &tx);
        }
        assert_eq!(m.texto_de(&Campo::ValorBoton(r.clone())), "1");
        escribir(&mut m, Campo::ValorBoton(r), "12");
        escribir(&mut m, Campo::TextoBoton, "Cerrar plano");
        let menu = m.opciones_de(&Desplegable::BotonAnadir, &tx);
        assert_eq!(menu.len(), 3);
        m.hacer_hoja(AccionDeHoja::GuardarPropiedad, &tx);
        assert_eq!(
            botones::texto_del_boton(&la_de(&m, TipoProp::Boton)),
            "Cerrar plano"
        );
        m.cerrar_hoja();
        // Se abrio hace menos de medio segundo de la pulsacion de antes.
        std::thread::sleep(std::time::Duration::from_millis(
            botones::DOBLE_MS as u64 + 50,
        ));
        m.pulsar_boton(&f, &btn, false, &tx);
        let confirmar = || super::super::AccionEncima::Confirmado;
        m.hacer_encima(confirmar(), &tx);
        assert!(m.encima.is_some(), "el doble clic no contesta la pregunta");
        assert_eq!(valor(&m), None);
        std::thread::sleep(std::time::Duration::from_millis(
            botones::DOBLE_MS as u64 + 50,
        ));
        m.hacer_encima(confirmar(), &tx);
        assert!(m.encima.is_none());
        let doce = pindesk_bases::decimal::Decimal::de_entero(12);
        assert_eq!(valor(&m), Some(Valor::Numero(doce)));
        assert!(m.aviso.as_ref().is_some_and(|a| a.deshacer));
        hacer_en(&mut m, Accion::DeshacerAviso, &tx);
        assert_eq!(valor(&m), None);
    }

    /// Crear una fila en otra base, eligiendola en el editor.
    #[test]
    fn un_boton_crea_una_fila_en_otra_base() {
        let (mut m, f, tx) = con_una_fila();
        let una = m.coleccion.as_ref().unwrap().estado.id.clone();
        m.crear_coleccion_desde(None, None, &tx);
        let otra = m.coleccion.as_ref().unwrap().estado.id.clone();
        m.abrir_coleccion(&una, &tx);
        let btn = columna(&mut m, TipoProp::Boton, "Avisar", &tx);
        let editar = Accion::Vista(PedidoDeVista::EditarPropiedad(Some(btn.clone())));
        hacer_en(&mut m, editar, &tx);
        for a in [
            AccionDeEditor::Anadir(ClaseDeAccion::Crear),
            AccionDeEditor::Base(0, otra.clone()),
            AccionDeEditor::AnadirValor(0),
        ] {
            m.hacer_hoja(AccionDeHoja::Boton(a), &tx);
        }
        let r = rutas(acciones(borrador(&m)));
        assert_eq!(r.len(), 1);
        escribir(&mut m, Campo::ValorBoton(r[0].clone()), "Revisar");
        m.hacer_hoja(AccionDeHoja::GuardarPropiedad, &tx);
        m.pulsar_boton(&f, &btn, false, &tx);
        let filas = m.repo.borrow().filas(&otra);
        let titulos: Vec<&Valor> = filas.filas().flat_map(|f| f.valores.values()).collect();
        assert_eq!(titulos, [&Valor::texto("Revisar")]);
    }
}
