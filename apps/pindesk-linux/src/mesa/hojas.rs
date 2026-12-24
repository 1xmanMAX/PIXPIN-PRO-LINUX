//! **Las hojas de la pantalla de coleccion** (PT5): «Ver» (`HojaVer.kt`),
//! el constructor de filtros (`ConstructorDeFiltros.kt`), el editor de
//! propiedad (`EditorDePropiedad.kt`) y «Vista nueva» (`HojaVistaNueva.kt`).
//!
//! En el movil son hojas que suben desde abajo; aqui, una tarjeta centrada
//! encima de la coleccion, con el velo detras (pulsar fuera la cierra y
//! Escape vuelve atras). Los cambios de «Ver» se guardan al momento y se ven
//! detras; el filtro se edita en un borrador con el recuento en directo y se
//! guarda con «Aplicar».

use pindesk_bases::decimal::Decimal;
use pindesk_bases::interfaz::arbol_de_filtro::{self as arbol, ClaseDeOperando};
use pindesk_bases::interfaz::editor_de_boton::Ruta;
use pindesk_bases::interfaz::selector_de_tipo as selector;
use pindesk_bases::interfaz::{EstadoDeBase, tabla, vistas};
use pindesk_bases::modelo::*;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::boton::{self, AccionDeEditor, OtrasBases};
use super::relaciones::{self, AccionDeRelacion, MenuDeRelacion};
use super::textos::{self, con, n, t};
use super::{Accion, Campo, Coleccion, Estilo, Mesa, OpcionDeMenu, Pz, mi};

/// Las subpantallas de «Ver».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum SubVer {
    Principal,
    Diseno,
    Propiedades,
    Ordenar,
    Agrupar,
    Calculos,
    Reordenar,
    Renombrar,
}

/// El borrador del constructor de filtros: el arbol, de la vista puesta.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) struct BorradorFiltro {
    pub raiz: Filtro,
}

/// El borrador del editor de propiedad.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) struct BorradorProp {
    pub p: Propiedad,
    pub nueva: bool,
    /// El tipo con que llego (para el aviso de conversion).
    pub tipo_antes: TipoProp,
    /// El aviso de conversion (convertidos, sin convertir, vacios,
    /// cancelada), calculado al cambiar de tipo.
    pub conversion: Option<(usize, usize, usize, bool)>,
    /// Y cuantos de los que se convierten cambian de texto.
    pub cambiados: usize,
    /// El selector de tipo abierto; elegido, se pliega en una linea.
    pub eligiendo: bool,
    /// El tipo donde estan las flechas dentro del selector.
    pub foco_tipo: Option<TipoProp>,
    /// Lo leido de otras bases para el editor de un boton.
    pub otras: OtrasBases,
    /// El error de la formula o del rollup, si lo tiene.
    pub fallo: Option<String>,
}

/// El borrador de «Vista nueva».
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) struct BorradorVista {
    pub tipo: TipoVista,
    pub eleccion: Option<IdProp>,
    pub filtros_de: Option<IdVista>,
}

/// Una hoja abierta.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum Hoja {
    Ver(SubVer),
    Filtros(Box<BorradorFiltro>),
    Propiedad(Box<BorradorProp>),
    VistaNueva(BorradorVista),
}

/// Lo que se puede hacer dentro de una hoja.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum AccionDeHoja {
    Ir(SubVer),
    AbrirFiltros,
    DuplicarVista,
    CopiarEnlace,
    GuardarNombreVista,
    SubirVista(IdVista),
    BajarVista(IdVista),
    BorrarVista(IdVista),
    AlternarVisible(IdProp),
    MoverColumna(IdProp, i32),
    EditarPropiedad(Option<IdProp>),
    AlternarOrden(usize),
    QuitarOrden(usize),
    AnadirOrden(IdProp),
    Agrupar(Option<IdProp>),
    OcultarVacios,
    Subagrupar(Option<IdProp>),
    Calculo(IdProp, FuncionCalculo),
    TipoDeVista(TipoVista),
    AjustarTexto,
    // El constructor de filtros (rutas de `arbol_de_filtro`).
    AnadirCondicion(Vec<usize>),
    AnadirGrupo(Vec<usize>),
    QuitarNodo(Vec<usize>),
    DuplicarNodo(Vec<usize>),
    MoverNodo(Vec<usize>, i32),
    ConvertirEnGrupo(Vec<usize>),
    PonerTodas(Vec<usize>, bool),
    PropiedadDe(Vec<usize>, IdProp),
    OperadorDe(Vec<usize>, Operador),
    OpcionDe(Vec<usize>, IdOpcion),
    GrupoDe(Vec<usize>, GrupoEstado),
    RelativaDe(Vec<usize>, RelativaFecha),
    CuantosDe(Vec<usize>, i32),
    AplicarFiltro,
    QuitarFiltros,
    // El editor de propiedad.
    ElegirTipo,
    TipoDePropiedad(TipoProp),
    Boton(AccionDeEditor),
    Relacion(AccionDeRelacion),
    ColorDeOpcion(IdOpcion),
    QuitarOpcion(IdOpcion),
    AnadirOpcion,
    OcultarPropiedad,
    GuardarPropiedad,
    DuplicarPropiedad,
    BorrarPropiedad,
    // «Vista nueva».
    TipoNuevo(TipoVista),
    EleccionNueva(IdProp),
    EmpezarCon(Option<IdVista>),
    CrearVista,
}

/// Los menus desplegables de las hojas.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum Desplegable {
    TipoDeVista,
    AnadirOrden,
    Agrupar,
    Subagrupar,
    Calculo(IdProp),
    PropiedadDe(Vec<usize>),
    OperadorDe(Vec<usize>),
    ValorDe(Vec<usize>),
    EleccionNueva,
    EmpezarCon,
    // El editor de un boton.
    BotonAnadir,
    BotonBase(usize),
    BotonPropiedad(Ruta),
    BotonValor(Ruta),
    BotonEnlace(usize),
    // La relacion o el rollup que se edita.
    Relacion(MenuDeRelacion),
}

fn hoja(a: AccionDeHoja) -> Accion {
    Accion::Hoja(Box::new(a))
}

fn desplegar(d: Desplegable) -> Accion {
    Accion::Desplegar(Box::new(d))
}

impl Hoja {
    /// Escape o «‹» dentro de una hoja: de la subpantalla a la principal.
    /// Devuelve si se quedo abierta.
    pub fn atras(&mut self) -> bool {
        match self {
            Hoja::Ver(s) if *s != SubVer::Principal => {
                *s = SubVer::Principal;
                true
            }
            _ => false,
        }
    }

    /// El campo que tiene el teclado al abrirla.
    pub fn campo_inicial(&self) -> Option<Campo> {
        match self {
            Hoja::Ver(SubVer::Renombrar) => Some(Campo::NombreVista),
            Hoja::VistaNueva(_) => Some(Campo::NombreVistaNueva),
            _ => None,
        }
    }

    pub fn texto_inicial(&self, e: &EstadoDeBase) -> String {
        match self {
            Hoja::Ver(SubVer::Renombrar) => e.vista().map(|v| v.nombre.clone()).unwrap_or_default(),
            _ => String::new(),
        }
    }

    pub fn vista_nueva(e: &EstadoDeBase) -> Hoja {
        let _ = e;
        Hoja::VistaNueva(BorradorVista {
            tipo: TipoVista::Tabla,
            eleccion: None,
            filtros_de: None,
        })
    }

    /// El editor de una propiedad (nada: una nueva, de texto, con el
    /// selector de tipo abierto).
    pub fn propiedad(e: &mut EstadoDeBase, prop: Option<&IdProp>, textos: &Catalogo) -> Hoja {
        let existente = prop.and_then(|id| e.base()?.propiedad(id).cloned());
        let b = match existente {
            Some(p) => BorradorProp {
                tipo_antes: p.tipo,
                p,
                nueva: false,
                conversion: None,
                cambiados: 0,
                eligiendo: false,
                foco_tipo: None,
                otras: OtrasBases::default(),
                fallo: None,
            },
            None => {
                let orden = pindesk_bases::orden::primera();
                let p = Propiedad::nueva(
                    IdProp::new(e.nuevo_id()),
                    &textos.t("col-propiedad-nueva"),
                    TipoProp::Texto,
                    ConfigProp::texto(),
                    orden,
                );
                BorradorProp {
                    tipo_antes: TipoProp::Texto,
                    p,
                    nueva: true,
                    conversion: None,
                    cambiados: 0,
                    eligiendo: true,
                    foco_tipo: Some(TipoProp::Texto),
                    otras: OtrasBases::default(),
                    fallo: None,
                }
            }
        };
        Hoja::Propiedad(Box::new(b))
    }

    /// «Cambiar tipo»: el editor con el selector a la vista. El titulo no
    /// cambia de tipo.
    pub fn cambiar_tipo(e: &mut EstadoDeBase, prop: &IdProp, textos: &Catalogo) -> Hoja {
        let mut h = Hoja::propiedad(e, Some(prop), textos);
        if let Hoja::Propiedad(b) = &mut h {
            b.eligiendo = b.p.tipo != TipoProp::Titulo;
            b.foco_tipo = Some(b.p.tipo);
        }
        h
    }
}

/// La configuracion que tendria la propiedad al pasar a `tipo`; nada si no se
/// puede (un rollup sin ninguna relacion). Volver al tipo con que llego le
/// devuelve la suya.
fn config_para(
    b: &BorradorProp,
    base: &Base,
    tipo: TipoProp,
    textos: &Catalogo,
    ids: &mut dyn FnMut() -> String,
) -> Option<ConfigProp> {
    if !b.nueva && tipo == b.tipo_antes {
        return base.propiedad(&b.p.id).map(|p| p.config.clone());
    }
    let nombres = |g: GrupoEstado| textos.t(textos::grupo(g));
    vistas::config_por_defecto(tipo, base, !b.nueva, &nombres, ids)
}

impl BorradorFiltro {
    /// Lo escrito en el campo del valor de la condicion de `ruta`.
    pub fn valor_escrito(&mut self, ruta: &[usize], texto: &str, hasta: bool) {
        let Some(Filtro::Condicion {
            ruta: rp,
            op,
            valor,
        }) = arbol::nodo(&self.raiz, ruta).cloned()
        else {
            return;
        };
        let numero = |s: &str| {
            Valor::Numero(
                Decimal::leer(s.trim().replace(',', ".").as_str()).unwrap_or(Decimal::CERO),
            )
        };
        let nuevo = match valor {
            Some(Operando::Rango(a, b)) => {
                if hasta {
                    Operando::Rango(a, numero(texto))
                } else {
                    Operando::Rango(numero(texto), b)
                }
            }
            Some(Operando::Lit(Valor::Numero(_))) => Operando::Lit(numero(texto)),
            _ => Operando::Texto(texto.to_string()),
        };
        let c = Filtro::Condicion {
            ruta: rp,
            op,
            valor: Some(nuevo),
        };
        if let Some(r) = arbol::reemplazar(&self.raiz, ruta, &c) {
            self.raiz = r;
        }
    }
}

/// Donde va la tarjeta de la hoja dentro de Mesa.
pub(super) fn caja_de_hoja(zona: RectF, e: f32, pie: f32) -> RectF {
    let ancho = (600.0 * e).min(zona.ancho - 32.0 * e).max(0.0);
    let alto = (zona.alto - pie - 48.0 * e).clamp(0.0, 720.0 * e);
    RectF {
        x: zona.x + (zona.ancho - ancho) / 2.0,
        y: zona.y + 24.0 * e,
        ancho,
        alto,
    }
}

// ─────────────────────────────── Hacer ───────────────────────────────

impl Mesa {
    fn borrador_filtro(&mut self) -> Option<&mut BorradorFiltro> {
        match self.coleccion.as_mut()?.hoja.as_mut()? {
            Hoja::Filtros(b) => Some(b),
            _ => None,
        }
    }

    fn borrador_prop(&mut self) -> Option<&mut BorradorProp> {
        match self.coleccion.as_mut()?.hoja.as_mut()? {
            Hoja::Propiedad(b) => Some(b),
            _ => None,
        }
    }

    /// Los campos de los valores del filtro, otra vez desde el borrador
    /// (tras mover, duplicar o quitar, las rutas cambian).
    fn sincronizar_campos_de_filtro(&mut self) {
        self.campos
            .retain(|c, _| !matches!(c, Campo::Valor(_) | Campo::Hasta(_)));
        if matches!(self.foco_campo, Some(Campo::Valor(_) | Campo::Hasta(_))) {
            self.foco_campo = None;
        }
        let Some(b) = self.borrador_filtro().cloned() else {
            return;
        };
        let mut pendientes = Vec::new();
        recorrer(&b.raiz, &mut Vec::new(), &mut |ruta, f| {
            if let Filtro::Condicion { valor: Some(v), .. } = f {
                match v {
                    Operando::Texto(s) => pendientes.push((Campo::Valor(ruta.to_vec()), s.clone())),
                    Operando::Lit(Valor::Numero(d)) => {
                        pendientes.push((Campo::Valor(ruta.to_vec()), d.texto_plano()))
                    }
                    Operando::Rango(a, z) => {
                        if let Valor::Numero(d) = a {
                            pendientes.push((Campo::Valor(ruta.to_vec()), d.texto_plano()));
                        }
                        if let Valor::Numero(d) = z {
                            pendientes.push((Campo::Hasta(ruta.to_vec()), d.texto_plano()));
                        }
                    }
                    _ => {}
                }
            }
        });
        for (c, s) in pendientes {
            let mut caja = super::redaccion::CajaLinea::nueva();
            caja.poner_texto(&s);
            self.campos.insert(c, caja);
        }
    }

    /// Edita el borrador del filtro con `f` (nada = no se puede, y no cambia).
    fn editar_filtro(&mut self, f: impl FnOnce(&Filtro) -> Option<Filtro>) {
        if let Some(b) = self.borrador_filtro()
            && let Some(nueva) = f(&b.raiz)
        {
            b.raiz = nueva;
        }
        self.sincronizar_campos_de_filtro();
    }

    /// Cambia una condicion del borrador con `f(propiedad, condicion)`.
    fn editar_condicion(
        &mut self,
        ruta: &[usize],
        f: impl FnOnce(&Propiedad, RutaProp, Operador, Option<Operando>) -> Filtro,
    ) {
        let Some(base) = self
            .coleccion
            .as_ref()
            .and_then(|c| c.estado.base().cloned())
        else {
            return;
        };
        self.editar_filtro(|raiz| {
            let Some(Filtro::Condicion {
                ruta: rp,
                op,
                valor,
            }) = arbol::nodo(raiz, ruta).cloned()
            else {
                return None;
            };
            let p = base.propiedad(&rp.prop)?.clone();
            arbol::reemplazar(raiz, ruta, &f(&p, rp, op, valor))
        });
    }

    /// **Abre el editor de propiedad**, desde donde se abra (la tabla, la
    /// pagina de la fila o «Ver»), con sus campos puestos: los de la que se
    /// edito antes se quedaban escritos y al guardar le cambiaban el nombre.
    pub(super) fn abrir_propiedad(&mut self, h: Hoja) {
        let Hoja::Propiedad(b) = &h else {
            return;
        };
        let nombre = b.p.nombre.clone();
        let foco = if b.eligiendo && !b.nueva {
            Campo::BuscarTipo
        } else {
            Campo::NombrePropiedad
        };
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        c.hoja = Some(h);
        c.hoja_scroll = 0.0;
        for (campo, texto) in [
            (Campo::NombrePropiedad, nombre.as_str()),
            (Campo::OpcionNueva, ""),
            (Campo::BuscarTipo, ""),
        ] {
            let caja = self.caja(&campo);
            caja.poner_texto(texto);
            caja.elegir_todo();
        }
        self.foco_campo = Some(foco);
        self.preparar_editor();
    }

    pub(super) fn hacer_hoja(&mut self, a: AccionDeHoja, textos: &Catalogo) {
        use AccionDeHoja as A;
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        let est = &mut c.estado;
        let vista = est.vista().cloned();
        match a {
            A::Ir(s) => {
                c.hoja = Some(Hoja::Ver(s));
                c.hoja_scroll = 0.0;
                if s == SubVer::Renombrar {
                    let nombre = vista.map(|v| v.nombre).unwrap_or_default();
                    let caja = self.caja(&Campo::NombreVista);
                    caja.poner_texto(&nombre);
                    caja.elegir_todo();
                    self.foco_campo = Some(Campo::NombreVista);
                }
                return;
            }
            A::AbrirFiltros => {
                let raiz = vista.and_then(|v| v.filtro).unwrap_or_else(arbol::vacio);
                c.hoja = Some(Hoja::Filtros(Box::new(BorradorFiltro { raiz })));
                c.hoja_scroll = 0.0;
                self.olvidar_recuento();
                self.sincronizar_campos_de_filtro();
                return;
            }
            A::DuplicarVista => {
                if let Some(v) = vista {
                    let nombre = con(textos, "col-vista-copia", &[t(&v.nombre)]);
                    est.duplicar_vista(&v.id, &nombre);
                }
            }
            A::CopiarEnlace => {
                if let (Some(b), Some(v)) = (est.base(), vista) {
                    let enlace = vistas::enlace_de_vista(b, &v.id);
                    if let Ok(mut c) = arboard::Clipboard::new() {
                        let _ = c.set_text(enlace.clone());
                    }
                    self.aviso = Some(super::Aviso {
                        texto: textos.t("col-enlace-copiado"),
                        deshacer: false,
                        inversa: None,
                        desde: std::time::Instant::now(),
                    });
                }
                return;
            }
            A::GuardarNombreVista => {
                let nombre = self.texto_de(&Campo::NombreVista);
                if let (Some(v), Some(c)) = (vista, self.coleccion.as_mut()) {
                    c.estado.renombrar_vista(&v.id, &nombre);
                    c.hoja = Some(Hoja::Ver(SubVer::Principal));
                }
                self.foco_campo = None;
            }
            A::SubirVista(v) => {
                est.mover_vista(&v, -1);
            }
            A::BajarVista(v) => {
                est.mover_vista(&v, 1);
            }
            A::BorrarVista(v) => {
                est.borrar_vista(&v);
            }
            A::AlternarVisible(p) => {
                est.alternar_visible(&p);
            }
            A::MoverColumna(p, d) => {
                est.mover_columna(&p, d);
            }
            A::EditarPropiedad(p) => {
                let h = Hoja::propiedad(est, p.as_ref(), textos);
                self.abrir_propiedad(h);
                return;
            }
            A::AlternarOrden(i) => {
                if let Some(mut v) = vista
                    && let Some(o) = v.ordenes.get_mut(i)
                {
                    o.asc = !o.asc;
                    est.cambiar_vista(v);
                }
            }
            A::QuitarOrden(i) => {
                if let Some(mut v) = vista
                    && i < v.ordenes.len()
                {
                    v.ordenes.remove(i);
                    est.cambiar_vista(v);
                }
            }
            A::AnadirOrden(p) => {
                if let Some(mut v) = vista {
                    v.ordenes.push(CriterioOrden {
                        ruta: RutaProp::de(p),
                        asc: true,
                    });
                    est.cambiar_vista(v);
                }
            }
            A::Agrupar(p) => {
                if let Some(mut v) = vista {
                    match p.and_then(|id| est.base()?.propiedad(&id).cloned()) {
                        None => {
                            v.agrupar = None;
                            v.subagrupar = None;
                        }
                        Some(p) => {
                            let mut a = Agrupacion::de(RutaProp::de(p.id.clone()));
                            if matches!(
                                p.tipo,
                                TipoProp::Fecha | TipoProp::Creado | TipoProp::Editado
                            ) {
                                a.por = PorGrupo::Mes;
                            }
                            v.subagrupar = v.subagrupar.filter(|s| s.ruta.prop != p.id);
                            v.agrupar = Some(a);
                        }
                    }
                    est.cambiar_vista(v);
                }
            }
            A::OcultarVacios => {
                if let Some(mut v) = vista
                    && let Some(a) = v.agrupar.as_mut()
                {
                    a.ocultar_vacios = !a.ocultar_vacios;
                    est.cambiar_vista(v);
                }
            }
            A::Subagrupar(p) => {
                if let Some(mut v) = vista {
                    v.subagrupar = p.map(|id| Agrupacion::de(RutaProp::de(id)));
                    est.cambiar_vista(v);
                }
            }
            A::Calculo(p, f) => {
                if let Some(mut v) = vista {
                    if f == FuncionCalculo::Ninguno {
                        v.calculos.remove(&p);
                    } else {
                        v.calculos.insert(p, f);
                    }
                    est.cambiar_vista(v);
                }
            }
            A::TipoDeVista(tipo) => {
                if let (Some(mut v), Some(b)) = (vista, est.base())
                    && let Some(o) = vistas::opciones_por_defecto(tipo, b, None, Some(&v.opciones))
                {
                    if let OpcionesVista::Tablero { columnas_por, .. } = &o
                        && v.agrupar.is_none()
                    {
                        v.agrupar = Some(Agrupacion::de(columnas_por.clone()));
                    }
                    v.tipo = tipo;
                    v.opciones = o;
                    est.cambiar_vista(v);
                }
            }
            A::AjustarTexto => {
                if let Some(mut v) = vista
                    && let OpcionesVista::Tabla { ajustar_texto, .. } = &mut v.opciones
                {
                    *ajustar_texto = !*ajustar_texto;
                    est.cambiar_vista(v);
                }
            }
            A::AnadirCondicion(ruta) => {
                let Some(p) = est.base().and_then(|b| b.titulo().cloned()) else {
                    return;
                };
                let cond = arbol::condicion_por_defecto(&p);
                self.editar_filtro(|r| arbol::anadir_condicion(r, &ruta, &cond));
                return;
            }
            A::AnadirGrupo(ruta) => {
                let Some(p) = est.base().and_then(|b| b.titulo().cloned()) else {
                    return;
                };
                let cond = arbol::condicion_por_defecto(&p);
                self.editar_filtro(|r| arbol::anadir_grupo(r, &ruta, &cond, false));
                return;
            }
            A::QuitarNodo(ruta) => {
                self.editar_filtro(|r| arbol::quitar(r, &ruta));
                return;
            }
            A::DuplicarNodo(ruta) => {
                self.editar_filtro(|r| arbol::duplicar(r, &ruta));
                return;
            }
            A::MoverNodo(ruta, d) => {
                self.editar_filtro(|r| arbol::mover(r, &ruta, d));
                return;
            }
            A::ConvertirEnGrupo(ruta) => {
                self.editar_filtro(|r| arbol::convertir_en_grupo(r, &ruta));
                return;
            }
            A::PonerTodas(ruta, todas) => {
                self.editar_filtro(|r| arbol::poner_todas(r, &ruta, todas));
                return;
            }
            A::PropiedadDe(ruta, prop) => {
                let Some(p) = est.base().and_then(|b| b.propiedad(&prop).cloned()) else {
                    return;
                };
                let cond = arbol::condicion_por_defecto(&p);
                self.editar_filtro(|r| arbol::reemplazar(r, &ruta, &cond));
                return;
            }
            A::OperadorDe(ruta, op) => {
                self.editar_condicion(&ruta, |p, rp, _, valor| Filtro::Condicion {
                    ruta: rp,
                    op,
                    valor: arbol::operando_por_defecto(p, op, valor.as_ref()),
                });
                return;
            }
            A::OpcionDe(ruta, id) => {
                self.editar_condicion(&ruta, |_, rp, op, valor| {
                    let v = Valor::Opcion(id);
                    let valor = match valor {
                        Some(Operando::Lista(mut l)) => {
                            if let Some(i) = l.iter().position(|x| *x == v) {
                                l.remove(i);
                            } else {
                                l.push(v);
                            }
                            Operando::Lista(l)
                        }
                        _ => Operando::Lit(v),
                    };
                    Filtro::Condicion {
                        ruta: rp,
                        op,
                        valor: Some(valor),
                    }
                });
                return;
            }
            A::GrupoDe(ruta, g) => {
                self.editar_condicion(&ruta, |_, rp, op, _| Filtro::Condicion {
                    ruta: rp,
                    op,
                    valor: Some(Operando::Grupo(g)),
                });
                return;
            }
            A::RelativaDe(ruta, r) => {
                self.editar_condicion(&ruta, |_, rp, op, valor| {
                    let cuantos = match valor {
                        Some(Operando::FechaRel(_, n)) if n > 0 => n,
                        _ => 7,
                    };
                    Filtro::Condicion {
                        ruta: rp,
                        op,
                        valor: Some(Operando::FechaRel(r, if con_n(r) { cuantos } else { 0 })),
                    }
                });
                return;
            }
            A::CuantosDe(ruta, d) => {
                self.editar_condicion(&ruta, |_, rp, op, valor| {
                    let valor = match valor {
                        Some(Operando::FechaRel(r, n)) => {
                            Operando::FechaRel(r, (n + d).clamp(1, 365))
                        }
                        otro => otro.unwrap_or(Operando::FechaRel(RelativaFecha::ProximosNDias, 7)),
                    };
                    Filtro::Condicion {
                        ruta: rp,
                        op,
                        valor: Some(valor),
                    }
                });
                return;
            }
            A::AplicarFiltro => {
                let raiz = match &c.hoja {
                    Some(Hoja::Filtros(b)) => b.raiz.clone(),
                    _ => return,
                };
                if let Some(mut v) = vista {
                    v.filtro = arbol::para_guardar(&raiz);
                    est.cambiar_vista(v);
                }
                c.hoja = Some(Hoja::Ver(SubVer::Principal));
                self.campos
                    .retain(|c, _| !matches!(c, Campo::Valor(_) | Campo::Hasta(_)));
                self.foco_campo = None;
            }
            A::QuitarFiltros => {
                self.editar_filtro(|_| Some(arbol::vacio()));
                return;
            }
            A::ElegirTipo => {
                if let Some(b) = self.borrador_prop() {
                    b.eligiendo = true;
                    b.foco_tipo = Some(b.p.tipo);
                }
                self.caja(&Campo::BuscarTipo).vaciar();
                self.foco_campo = Some(Campo::BuscarTipo);
                return;
            }
            A::Boton(a) => {
                self.hacer_en_boton(a, textos);
                return;
            }
            A::Relacion(a) => {
                self.hacer_en_relacion(a);
                return;
            }
            A::TipoDePropiedad(tipo) => {
                let Some(b) = est.base().cloned() else {
                    return;
                };
                let Some(mut borrador) = (match &c.hoja {
                    Some(Hoja::Propiedad(x)) => Some(x.clone()),
                    _ => None,
                }) else {
                    return;
                };
                if tipo != borrador.p.tipo {
                    let mut ids = || est.nuevo_id();
                    let Some(config) = config_para(&borrador, &b, tipo, textos, &mut ids) else {
                        return;
                    };
                    let convertir = !borrador.nueva && borrador.tipo_antes != tipo;
                    borrador.p.tipo = tipo;
                    borrador.conversion = if convertir {
                        let x = est.previsualizar_conversion(&borrador.p.id, tipo, &config);
                        borrador.cambiados = x.as_ref().map_or(0, |x| x.cambiados());
                        x.map(|x| (x.convertidos(), x.sin_convertir(), x.vacios(), x.cancelada))
                    } else {
                        None
                    };
                    borrador.p.config = config;
                }
                borrador.eligiendo = false;
                borrador.fallo = None;
                c.hoja = Some(Hoja::Propiedad(borrador));
                c.hoja_scroll = 0.0;
                self.foco_campo = None;
                self.preparar_editor();
                return;
            }
            A::ColorDeOpcion(id) => {
                if let Some(b) = self.borrador_prop()
                    && let ConfigProp::Opciones(o) = &mut b.p.config
                    && let Some(op) = o.opciones.iter_mut().find(|x| x.id == id)
                {
                    let i = Color::TODOS
                        .iter()
                        .position(|c| *c == op.color)
                        .unwrap_or(0);
                    op.color = Color::TODOS[(i + 1) % Color::TODOS.len()];
                }
                return;
            }
            A::QuitarOpcion(id) => {
                let nueva = self.borrador_prop().is_some_and(|b| b.nueva);
                if let Some(b) = self.borrador_prop()
                    && let ConfigProp::Opciones(o) = &mut b.p.config
                {
                    if nueva {
                        o.opciones.retain(|x| x.id != id);
                    } else if let Some(op) = o.opciones.iter_mut().find(|x| x.id == id) {
                        op.borrada = Some(super::reloj_ms());
                    }
                }
                return;
            }
            A::AnadirOpcion => {
                let nombre = self.texto_de(&Campo::OpcionNueva);
                if nombre.trim().is_empty() {
                    return;
                }
                let Some(c) = self.coleccion.as_mut() else {
                    return;
                };
                let Some(Hoja::Propiedad(b)) = c.hoja.as_ref() else {
                    return;
                };
                let p = b.p.clone();
                let actuales: Vec<Opcion> =
                    p.opciones().map(|o| o.opciones.clone()).unwrap_or_default();
                let op = c.estado.opcion_nueva(&p, nombre.trim(), &actuales, None);
                if let Some(Hoja::Propiedad(b)) = c.hoja.as_mut()
                    && let ConfigProp::Opciones(o) = &mut b.p.config
                {
                    o.opciones.push(op);
                }
                self.caja(&Campo::OpcionNueva).vaciar();
                self.foco_campo = Some(Campo::OpcionNueva);
                return;
            }
            A::OcultarPropiedad => {
                if let Some(b) = self.borrador_prop() {
                    b.p.oculta = !b.p.oculta;
                }
                return;
            }
            A::GuardarPropiedad => {
                let nombre = self.texto_de(&Campo::NombrePropiedad);
                let Some(c) = self.coleccion.as_mut() else {
                    return;
                };
                let Some(Hoja::Propiedad(b)) = c.hoja.as_ref() else {
                    return;
                };
                let mut p = b.p.clone();
                if !nombre.trim().is_empty() {
                    p.nombre = nombre.trim().to_string();
                }
                let antes = |n: &str| con(textos, "col-fmt-antes", &[t(n)]);
                if c.estado.guardar_propiedad(&p, &antes) {
                    c.hoja = Some(Hoja::Ver(SubVer::Propiedades));
                    self.foco_campo = None;
                }
            }
            A::DuplicarPropiedad => {
                let Some(Hoja::Propiedad(b)) = c.hoja.as_ref() else {
                    return;
                };
                let nombre = con(textos, "col-vista-copia", &[t(&b.p.nombre)]);
                let id = b.p.id.clone();
                if est.duplicar_propiedad(&id, &nombre).is_some() {
                    c.hoja = Some(Hoja::Ver(SubVer::Propiedades));
                    self.foco_campo = None;
                }
            }
            A::BorrarPropiedad => {
                let Some(Hoja::Propiedad(b)) = c.hoja.as_ref() else {
                    return;
                };
                let id = b.p.id.clone();
                if est.borrar_propiedad(&id) {
                    c.hoja = Some(Hoja::Ver(SubVer::Propiedades));
                    self.foco_campo = None;
                }
            }
            A::TipoNuevo(tipo) => {
                if let Some(Hoja::VistaNueva(b)) = c.hoja.as_mut() {
                    b.tipo = tipo;
                    b.eleccion = None;
                }
                return;
            }
            A::EleccionNueva(p) => {
                if let Some(Hoja::VistaNueva(b)) = c.hoja.as_mut() {
                    b.eleccion = Some(p);
                }
                return;
            }
            A::EmpezarCon(v) => {
                if let Some(Hoja::VistaNueva(b)) = c.hoja.as_mut() {
                    b.filtros_de = v;
                }
                return;
            }
            A::CrearVista => {
                let nombre = self.texto_de(&Campo::NombreVistaNueva);
                let Some(c) = self.coleccion.as_mut() else {
                    return;
                };
                let Some(Hoja::VistaNueva(b)) = c.hoja.clone() else {
                    return;
                };
                let Some(base) = c.estado.base().cloned() else {
                    return;
                };
                let eleccion = b.eleccion.as_ref().and_then(|id| base.propiedad(id));
                let Some(o) = vistas::opciones_por_defecto(b.tipo, &base, eleccion, None) else {
                    return;
                };
                let nombre = if nombre.trim().is_empty() {
                    textos.t("col-vista-nueva-nombre")
                } else {
                    nombre
                };
                let de = b
                    .filtros_de
                    .as_ref()
                    .and_then(|id| base.vistas.iter().find(|v| &v.id == id));
                if c.estado.crear_vista(&nombre, b.tipo, o, de).is_some() {
                    c.hoja = None;
                    self.foco_campo = None;
                }
            }
        }
        self.despues(textos);
    }

    /// Las opciones de un menu desplegable, con la puesta marcada.
    pub(super) fn opciones_de(&self, d: &Desplegable, textos: &Catalogo) -> Vec<OpcionDeMenu> {
        use AccionDeHoja as A;
        let Some(c) = self.coleccion.as_ref() else {
            return Vec::new();
        };
        let est = &c.estado;
        let (Some(base), Some(vista)) = (est.base(), est.vista()) else {
            return Vec::new();
        };
        let op = |texto: String, marcada: bool, a: AccionDeHoja| OpcionDeMenu {
            texto,
            marcada,
            accion: hoja(a),
        };
        match d {
            Desplegable::TipoDeVista => tabla::VISTAS_EN_ORDEN
                .iter()
                .filter(|tv| vistas::opciones_por_defecto(**tv, base, None, None).is_some())
                .map(|tv| {
                    op(
                        textos.t(textos::tipo_vista(*tv)),
                        *tv == vista.tipo,
                        A::TipoDeVista(*tv),
                    )
                })
                .collect(),
            Desplegable::AnadirOrden => vistas::con_valor(base)
                .into_iter()
                .filter(|p| p.tipo != TipoProp::Archivos)
                .filter(|p| !vista.ordenes.iter().any(|o| o.ruta.prop == p.id))
                .map(|p| op(p.nombre.clone(), false, A::AnadirOrden(p.id.clone())))
                .collect(),
            Desplegable::Agrupar => {
                let puesta = vista.agrupar.as_ref().map(|a| &a.ruta.prop);
                std::iter::once(op(
                    textos.t("col-sin-agrupar"),
                    puesta.is_none(),
                    A::Agrupar(None),
                ))
                .chain(vistas::agrupables(base).into_iter().map(|p| {
                    op(
                        p.nombre.clone(),
                        puesta == Some(&p.id),
                        A::Agrupar(Some(p.id.clone())),
                    )
                }))
                .collect()
            }
            Desplegable::Subagrupar => {
                let Some(a) = &vista.agrupar else {
                    return Vec::new();
                };
                let puesta = vista.subagrupar.as_ref().map(|s| &s.ruta.prop);
                std::iter::once(op(
                    textos.t("col-quitar-subgrupos"),
                    puesta.is_none(),
                    A::Subagrupar(None),
                ))
                .chain(
                    vistas::agrupables(base)
                        .into_iter()
                        .filter(|p| p.id != a.ruta.prop)
                        .map(|p| {
                            op(
                                p.nombre.clone(),
                                puesta == Some(&p.id),
                                A::Subagrupar(Some(p.id.clone())),
                            )
                        }),
                )
                .collect()
            }
            Desplegable::Calculo(prop) => {
                let Some(p) = base.propiedad(prop) else {
                    return Vec::new();
                };
                let puesta = vista
                    .calculos
                    .get(prop)
                    .copied()
                    .unwrap_or(FuncionCalculo::Ninguno);
                vistas::calculos_de(p.tipo)
                    .into_iter()
                    .map(|f| {
                        op(
                            textos.t(textos::calculo(f)),
                            f == puesta,
                            A::Calculo(prop.clone(), f),
                        )
                    })
                    .collect()
            }
            Desplegable::PropiedadDe(ruta) => {
                let puesta = match self.filtro_abierto().and_then(|r| arbol::nodo(r, ruta)) {
                    Some(Filtro::Condicion { ruta: rp, .. }) => Some(rp.prop.clone()),
                    _ => None,
                };
                vistas::con_valor(base)
                    .into_iter()
                    .map(|p| {
                        op(
                            p.nombre.clone(),
                            puesta.as_ref() == Some(&p.id),
                            A::PropiedadDe(ruta.clone(), p.id.clone()),
                        )
                    })
                    .collect()
            }
            Desplegable::OperadorDe(ruta) => {
                let Some(Filtro::Condicion {
                    ruta: rp,
                    op: puesto,
                    ..
                }) = self.filtro_abierto().and_then(|r| arbol::nodo(r, ruta))
                else {
                    return Vec::new();
                };
                let Some(p) = base.propiedad(&rp.prop) else {
                    return Vec::new();
                };
                arbol::operadores_de(p.tipo)
                    .into_iter()
                    .map(|o| {
                        op(
                            textos.t(textos::operador(o)),
                            o == *puesto,
                            A::OperadorDe(ruta.clone(), o),
                        )
                    })
                    .collect()
            }
            Desplegable::ValorDe(ruta) => {
                let Some(Filtro::Condicion {
                    ruta: rp,
                    op: o,
                    valor,
                }) = self.filtro_abierto().and_then(|r| arbol::nodo(r, ruta))
                else {
                    return Vec::new();
                };
                let Some(p) = base.propiedad(&rp.prop) else {
                    return Vec::new();
                };
                match arbol::clase(p.tipo, *o) {
                    ClaseDeOperando::Opcion | ClaseDeOperando::Opciones => {
                        let puestas: Vec<&Valor> = match valor {
                            Some(Operando::Lit(v)) => vec![v],
                            Some(Operando::Lista(l)) => l.iter().collect(),
                            _ => Vec::new(),
                        };
                        p.opciones()
                            .map(|ops| {
                                ops.vivas()
                                    .into_iter()
                                    .map(|x| {
                                        let v = Valor::Opcion(x.id.clone());
                                        op(
                                            x.nombre.clone(),
                                            puestas.contains(&&v),
                                            A::OpcionDe(ruta.clone(), x.id.clone()),
                                        )
                                    })
                                    .collect()
                            })
                            .unwrap_or_default()
                    }
                    ClaseDeOperando::Grupo => GrupoEstado::TODOS
                        .iter()
                        .map(|g| {
                            op(
                                textos.t(textos::grupo(*g)),
                                *valor == Some(Operando::Grupo(*g)),
                                A::GrupoDe(ruta.clone(), *g),
                            )
                        })
                        .collect(),
                    ClaseDeOperando::Fecha | ClaseDeOperando::Relativa | ClaseDeOperando::Dias => {
                        let (puesta, cuantos) = match valor {
                            Some(Operando::FechaRel(r, n)) => (Some(*r), *n),
                            _ => (None, 7),
                        };
                        textos::RELATIVAS
                            .iter()
                            .map(|r| {
                                op(
                                    textos::relativa(
                                        textos,
                                        *r,
                                        if cuantos > 0 { cuantos } else { 7 },
                                    ),
                                    puesta == Some(*r),
                                    A::RelativaDe(ruta.clone(), *r),
                                )
                            })
                            .collect()
                    }
                    _ => Vec::new(),
                }
            }
            Desplegable::EleccionNueva => {
                let Some(Hoja::VistaNueva(b)) = &c.hoja else {
                    return Vec::new();
                };
                vistas::elecciones_de(b.tipo, base)
                    .unwrap_or_default()
                    .into_iter()
                    .map(|p| {
                        op(
                            p.nombre.clone(),
                            b.eleccion.as_ref() == Some(&p.id),
                            A::EleccionNueva(p.id.clone()),
                        )
                    })
                    .collect()
            }
            Desplegable::EmpezarCon => {
                let Some(Hoja::VistaNueva(b)) = &c.hoja else {
                    return Vec::new();
                };
                std::iter::once(op(
                    textos.t("col-en-blanco"),
                    b.filtros_de.is_none(),
                    A::EmpezarCon(None),
                ))
                .chain(base.vistas_vivas().into_iter().map(|v| {
                    op(
                        con(textos, "col-filtros-de", &[t(&v.nombre)]),
                        b.filtros_de.as_ref() == Some(&v.id),
                        A::EmpezarCon(Some(v.id.clone())),
                    )
                }))
                .collect()
            }
            Desplegable::Relacion(d) => match &c.hoja {
                Some(Hoja::Propiedad(b)) => self.opciones_de_relacion(c, b, *d, textos),
                _ => Vec::new(),
            },
            d => match &c.hoja {
                Some(Hoja::Propiedad(b)) => self.opciones_de_boton(c, b, d, textos),
                _ => Vec::new(),
            },
        }
    }

    fn filtro_abierto(&self) -> Option<&Filtro> {
        match self.coleccion.as_ref()?.hoja.as_ref()? {
            Hoja::Filtros(b) => Some(&b.raiz),
            _ => None,
        }
    }
}

/// Si la fecha relativa lleva un numero («los proximos N dias»).
fn con_n(r: RelativaFecha) -> bool {
    matches!(
        r,
        RelativaFecha::ProximosNDias
            | RelativaFecha::UltimosNDias
            | RelativaFecha::ProximasNSemanas
            | RelativaFecha::UltimasNSemanas
    )
}

fn recorrer(f: &Filtro, ruta: &mut Vec<usize>, cb: &mut dyn FnMut(&[usize], &Filtro)) {
    cb(ruta, f);
    if let Filtro::Grupo { hijos, .. } = f {
        for (i, h) in hijos.iter().enumerate() {
            ruta.push(i);
            recorrer(h, ruta, cb);
            ruta.pop();
        }
    }
}

// ─────────────────────────────── Pintar ───────────────────────────────

/// Lo que se apila en una hoja: va bajando `y`.
pub(super) struct Pila<'a, 'b, 'c> {
    pub pz: &'a Pz<'b, 'c>,
    pub x: f32,
    pub ancho: f32,
    pub y: f32,
}

impl Pila<'_, '_, '_> {
    pub(super) fn r(&self, alto: f32) -> RectF {
        RectF {
            x: self.x,
            y: self.y,
            ancho: self.ancho,
            alto: alto * self.pz.e,
        }
    }

    pub(super) fn fila(&mut self, texto: &str, detalle: Option<&str>, marcada: bool, a: Accion) {
        let r = self.r(40.0);
        self.pz.fila(r, texto, detalle, marcada, a);
        self.y += r.alto;
    }

    pub(super) fn nota(&mut self, texto: &str) {
        let e = self.pz.e;
        self.pz.p.texto_ajustado(
            texto,
            self.x + 12.0 * e,
            self.y + 6.0 * e,
            12.0 * e,
            self.ancho - 24.0 * e,
            self.pz.t.apagado,
        );
        let (_, h) = self
            .pz
            .p
            .medir_texto_ajustado(texto, 12.0 * e, self.ancho - 24.0 * e);
        self.y += h + 12.0 * e;
    }

    pub(super) fn titulo(&mut self, texto: &str) {
        let e = self.pz.e;
        self.y += 6.0 * e;
        self.pz
            .seccion(texto, self.x + 12.0 * e, self.y, self.ancho);
        self.y += 24.0 * e;
    }
}

/// Pinta la hoja abierta en `caja`. Devuelve el tope del scroll.
pub(super) fn pintar(m: &Mesa, pz: &Pz, caja: RectF, c: &Coleccion, h: &Hoja) -> f32 {
    let e = pz.e;
    pz.p.rellenar_redondeado(caja, 14.0 * e, pz.t.lista);
    pz.zona(caja, Accion::Nada);
    // La cabecera: «‹» (en una subpantalla), el titulo y «Listo».
    let cab = RectF {
        alto: 52.0 * e,
        ..caja
    };
    let (titulo, atras) = match h {
        Hoja::Ver(SubVer::Principal) => (pz.tx.t("col-ver"), false),
        Hoja::Ver(s) => (
            pz.tx.t(match s {
                SubVer::Diseno => "col-ver-diseno",
                SubVer::Propiedades => "col-ver-propiedades",
                SubVer::Ordenar => "col-ver-ordenar",
                SubVer::Agrupar => "col-ver-agrupar",
                SubVer::Calculos => "col-ver-calculos",
                SubVer::Reordenar => "col-ver-reordenar",
                SubVer::Renombrar | SubVer::Principal => "col-ver-renombrar",
            }),
            true,
        ),
        Hoja::Filtros(_) => (pz.tx.t("col-ver-filtro"), true),
        Hoja::Propiedad(b) => (
            pz.tx.t(if b.nueva {
                "col-propiedad-nueva"
            } else {
                "col-editar-propiedad"
            }),
            true,
        ),
        Hoja::VistaNueva(_) => (pz.tx.t("col-vista-nueva"), false),
    };
    let mut tx = caja.x + 16.0 * e;
    if atras {
        let b = RectF {
            x: caja.x + 8.0 * e,
            y: cab.y + 10.0 * e,
            ancho: 32.0 * e,
            alto: 32.0 * e,
        };
        pz.boton_icono(
            b,
            &mi::ARROW_BACK,
            hoja(AccionDeHoja::Ir(SubVer::Principal)),
            true,
        );
        tx = b.x + b.ancho + 6.0 * e;
    }
    let listo = pz.tx.t("col-win-listo");
    let w_listo = pz.p.medir_texto(&listo, 13.0 * e).0 + 24.0 * e;
    pz.texto_centrado(
        &titulo,
        tx,
        cab,
        16.0 * e,
        caja.x + caja.ancho - tx - w_listo - 24.0 * e,
        pz.t.texto,
    );
    pz.boton(
        RectF {
            x: caja.x + caja.ancho - w_listo - 12.0 * e,
            y: cab.y + 10.0 * e,
            ancho: w_listo,
            alto: 32.0 * e,
        },
        None,
        &listo,
        Accion::CerrarHoja,
        Estilo::Plano,
    );
    // El pie (con sus botones), si la hoja lo lleva.
    let alto_pie = match h {
        Hoja::Filtros(_) | Hoja::Propiedad(_) | Hoja::VistaNueva(_) => 56.0 * e,
        _ => 0.0,
    };
    let cuerpo = RectF {
        x: caja.x,
        y: cab.y + cab.alto,
        ancho: caja.ancho,
        alto: (caja.alto - cab.alto - alto_pie).max(0.0),
    };
    pz.p.linea(
        (caja.x, cuerpo.y + 0.5),
        (caja.x + caja.ancho, cuerpo.y + 0.5),
        1.0,
        pz.t.separador,
    );
    let mut alto_contenido = 0.0;
    pz.p.con_recorte(cuerpo, |_| {
        let mut pila = Pila {
            pz,
            x: cuerpo.x + 8.0 * e,
            ancho: cuerpo.ancho - 16.0 * e,
            y: cuerpo.y + 8.0 * e - c.hoja_scroll,
        };
        match h {
            Hoja::Ver(s) => pintar_ver(m, &mut pila, c, *s),
            Hoja::Filtros(b) => pintar_filtros(m, &mut pila, c, b),
            Hoja::Propiedad(b) => pintar_propiedad(m, &mut pila, c, b),
            Hoja::VistaNueva(b) => pintar_vista_nueva(m, &mut pila, c, b),
        }
        alto_contenido = pila.y + c.hoja_scroll - cuerpo.y + 16.0 * e;
    });
    if alto_pie > 0.0 {
        let pie = RectF {
            x: caja.x,
            y: caja.y + caja.alto - alto_pie,
            ancho: caja.ancho,
            alto: alto_pie,
        };
        pz.p.linea(
            (pie.x, pie.y + 0.5),
            (pie.x + pie.ancho, pie.y + 0.5),
            1.0,
            pz.t.separador,
        );
        pintar_pie(m, pz, pie, c, h);
    }
    (alto_contenido - cuerpo.alto).max(0.0)
}

fn pintar_pie(m: &Mesa, pz: &Pz, pie: RectF, c: &Coleccion, h: &Hoja) {
    let e = pz.e;
    let alto = 36.0 * e;
    let y = pie.y + (pie.alto - alto) / 2.0;
    let mut x = pie.x + pie.ancho - 12.0 * e;
    let mut boton = |texto: String, a: Accion, estilo: Estilo| {
        let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 32.0 * e;
        x -= w;
        pz.boton(
            RectF {
                x,
                y,
                ancho: w,
                alto,
            },
            None,
            &texto,
            a,
            estilo,
        );
        x -= 8.0 * e;
    };
    match h {
        Hoja::Filtros(b) => {
            boton(
                pz.tx.t("col-aplicar"),
                hoja(AccionDeHoja::AplicarFiltro),
                Estilo::Primario,
            );
            boton(
                pz.tx.t("col-quitar-filtros"),
                hoja(AccionDeHoja::QuitarFiltros),
                Estilo::Normal,
            );
            // El recuento en directo (§4.4 de D2): las de la vista con este filtro.
            let total = c.estado.filas().tamano();
            let texto = match m.contar(&b.raiz) {
                Some(cuantas) => con(pz.tx, "col-recuento", &[n(cuantas), n(total)]),
                None => pz.tx.t("mesa-b-calculando"),
            };
            pz.texto_centrado(
                &texto,
                pie.x + 16.0 * e,
                pie,
                13.0 * e,
                x - pie.x - 16.0 * e,
                pz.t.apagado,
            );
        }
        Hoja::Propiedad(b) => {
            boton(
                pz.tx.t("col-win-guardar"),
                hoja(AccionDeHoja::GuardarPropiedad),
                Estilo::Primario,
            );
            boton(
                pz.tx.t("col-win-cancelar"),
                Accion::CerrarHoja,
                Estilo::Normal,
            );
            if !b.nueva && b.p.tipo != TipoProp::Titulo {
                boton(
                    pz.tx.t("col-win-duplicar"),
                    hoja(AccionDeHoja::DuplicarPropiedad),
                    Estilo::Plano,
                );
                boton(
                    pz.tx.t("col-win-borrar"),
                    hoja(AccionDeHoja::BorrarPropiedad),
                    Estilo::Plano,
                );
            }
        }
        Hoja::VistaNueva(b) => {
            let se_puede = c.estado.base().is_some_and(|base| {
                vistas::opciones_por_defecto(b.tipo, base, None, None).is_some()
            });
            boton(
                pz.tx.t("col-crear-vista"),
                if se_puede {
                    hoja(AccionDeHoja::CrearVista)
                } else {
                    Accion::Nada
                },
                if se_puede {
                    Estilo::Primario
                } else {
                    Estilo::Normal
                },
            );
            boton(
                pz.tx.t("col-win-cancelar"),
                Accion::CerrarHoja,
                Estilo::Normal,
            );
        }
        Hoja::Ver(_) => {}
    }
}

/// Un boton desplegable: su texto y la flecha; abre su menu.
pub(super) fn desplegable(pz: &Pz, r: RectF, texto: &str, d: Desplegable) {
    let e = pz.e;
    let fondo = if pz.sobre(r) {
        pz.t.fila_sobre
    } else {
        pz.t.buscador
    };
    pz.p.rellenar_redondeado(r, 8.0 * e, fondo);
    let lado = 16.0 * e;
    pz.texto_centrado(
        texto,
        r.x + 10.0 * e,
        r,
        13.0 * e,
        r.ancho - lado - 20.0 * e,
        pz.t.texto,
    );
    pz.p.icono(
        &mi::KEYBOARD_ARROW_DOWN,
        RectF {
            x: r.x + r.ancho - lado - 8.0 * e,
            y: r.y + (r.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        pz.t.apagado,
    );
    pz.zona(r, desplegar(d));
}

fn pintar_ver(m: &Mesa, pila: &mut Pila, c: &Coleccion, s: SubVer) {
    let pz = pila.pz;
    let e = pz.e;
    let est = &c.estado;
    let (Some(base), Some(vista)) = (est.base(), est.vista()) else {
        return;
    };
    let tx = pz.tx;
    match s {
        SubVer::Principal => {
            // Una fila por aspecto, con su resumen legible (maqueta 02).
            let diseno = tx.t(textos::tipo_vista(vista.tipo));
            let visibles: Vec<&Propiedad> = vista
                .visibles
                .iter()
                .filter_map(|c| base.propiedad(&c.prop))
                .filter(|p| p.borrada.is_none())
                .collect();
            let ocultas = base
                .vivas()
                .iter()
                .filter(|p| !p.oculta && !visibles.iter().any(|v| v.id == p.id))
                .count();
            let mut props = visibles
                .iter()
                .take(4)
                .map(|p| p.nombre.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            if visibles.len() > 4 {
                props.push('…');
            }
            if ocultas > 0 {
                props = format!("{props} · {}", con(tx, "col-n-ocultas", &[n(ocultas)]));
            }
            let filtro = match Filtro::condiciones(vista.filtro.as_ref()) {
                0 => tx.t("col-sin-filtro"),
                k => con(tx, "col-n-condiciones", &[n(k)]),
            };
            let orden = if vista.ordenes.is_empty() {
                tx.t("col-sin-orden")
            } else {
                vista
                    .ordenes
                    .iter()
                    .map(|o| {
                        let nombre = base
                            .propiedad(&o.ruta.prop)
                            .map_or("?", |p| p.nombre.as_str());
                        con(
                            tx,
                            if o.asc {
                                "col-orden-asc"
                            } else {
                                "col-orden-desc"
                            },
                            &[t(nombre)],
                        )
                    })
                    .reduce(|a, b| con(tx, "col-despues", &[t(&a), t(&b)]))
                    .unwrap_or_default()
            };
            let agrupar = match &vista.agrupar {
                None => tx.t("col-sin-agrupar"),
                Some(a) => {
                    let nombre = base
                        .propiedad(&a.ruta.prop)
                        .map_or("?".into(), |p| p.nombre.clone());
                    match vista
                        .subagrupar
                        .as_ref()
                        .and_then(|s| base.propiedad(&s.ruta.prop))
                    {
                        Some(sub) => con(tx, "col-agrupar-con-sub", &[t(&nombre), t(&sub.nombre)]),
                        None => nombre,
                    }
                }
            };
            let calculos: Vec<String> = vista
                .calculos
                .values()
                .filter(|f| **f != FuncionCalculo::Ninguno)
                .map(|f| tx.t(textos::calculo(*f)))
                .collect();
            let calculos = if calculos.is_empty() {
                tx.t("col-calc-ninguno")
            } else {
                calculos.join(" · ")
            };
            pila.fila(
                &tx.t("col-ver-diseno"),
                Some(&diseno),
                false,
                hoja(AccionDeHoja::Ir(SubVer::Diseno)),
            );
            pila.fila(
                &tx.t("col-ver-propiedades"),
                Some(&props),
                false,
                hoja(AccionDeHoja::Ir(SubVer::Propiedades)),
            );
            pila.fila(
                &tx.t("col-ver-filtro"),
                Some(&filtro),
                false,
                hoja(AccionDeHoja::AbrirFiltros),
            );
            pila.fila(
                &tx.t("col-ver-ordenar"),
                Some(&orden),
                false,
                hoja(AccionDeHoja::Ir(SubVer::Ordenar)),
            );
            pila.fila(
                &tx.t("col-ver-agrupar"),
                Some(&agrupar),
                false,
                hoja(AccionDeHoja::Ir(SubVer::Agrupar)),
            );
            pila.fila(
                &tx.t("col-ver-calculos"),
                Some(&calculos),
                false,
                hoja(AccionDeHoja::Ir(SubVer::Calculos)),
            );
            // Al pie: duplicar, renombrar, reordenar y el enlace.
            pila.y += 10.0 * e;
            let botones = [
                (tx.t("col-win-duplicar"), hoja(AccionDeHoja::DuplicarVista)),
                (
                    tx.t("col-renombrar"),
                    hoja(AccionDeHoja::Ir(SubVer::Renombrar)),
                ),
                (
                    tx.t("col-reordenar"),
                    hoja(AccionDeHoja::Ir(SubVer::Reordenar)),
                ),
                (tx.t("col-enlace"), hoja(AccionDeHoja::CopiarEnlace)),
            ];
            let w = (pila.ancho - 3.0 * 8.0 * e) / 4.0;
            for (i, (texto, a)) in botones.into_iter().enumerate() {
                pz.boton(
                    RectF {
                        x: pila.x + i as f32 * (w + 8.0 * e),
                        y: pila.y,
                        ancho: w,
                        alto: 36.0 * e,
                    },
                    None,
                    &texto,
                    a,
                    Estilo::Normal,
                );
            }
            pila.y += 44.0 * e;
        }
        SubVer::Diseno => {
            let r = pila.r(36.0);
            desplegable(
                pz,
                RectF {
                    x: r.x + 12.0 * e,
                    ancho: r.ancho - 24.0 * e,
                    ..r
                },
                &tx.t(textos::tipo_vista(vista.tipo)),
                Desplegable::TipoDeVista,
            );
            pila.y += 44.0 * e;
            if let OpcionesVista::Tabla { ajustar_texto, .. } = vista.opciones {
                pila.fila(
                    &tx.t("col-ajustar-texto"),
                    None,
                    ajustar_texto,
                    hoja(AccionDeHoja::AjustarTexto),
                );
            }
            if let Some(p) =
                vistas::propiedad_elegida(&vista.opciones).and_then(|id| base.propiedad(id))
            {
                pila.nota(&format!(
                    "{} · {}",
                    tx.t(textos::eleccion_de(vista.tipo)),
                    p.nombre
                ));
            }
        }
        SubVer::Propiedades => {
            let mut lista: Vec<&Propiedad> = vista
                .visibles
                .iter()
                .filter_map(|c| base.propiedad(&c.prop))
                .filter(|p| p.borrada.is_none())
                .collect();
            let n_visibles = lista.len();
            lista.extend(
                base.vivas()
                    .into_iter()
                    .filter(|p| !vista.visibles.iter().any(|c| c.prop == p.id)),
            );
            for (i, p) in lista.iter().enumerate() {
                let visible = i < n_visibles;
                let r = pila.r(40.0);
                if pz.sobre(r) {
                    pz.p.rellenar_redondeado(r, 8.0 * e, pz.t.fila_sobre);
                }
                // El ojo, el nombre (abre el editor) y subir/bajar.
                let ojo = RectF {
                    x: r.x + 4.0 * e,
                    y: r.y + 4.0 * e,
                    ancho: 32.0 * e,
                    alto: 32.0 * e,
                };
                pz.boton_icono(
                    ojo,
                    if visible {
                        &mi::VISIBILITY
                    } else {
                        &mi::VISIBILITY_OFF
                    },
                    hoja(AccionDeHoja::AlternarVisible(p.id.clone())),
                    !est.solo_lectura(),
                );
                let nombre = RectF {
                    x: ojo.x + ojo.ancho + 4.0 * e,
                    ancho: r.ancho - 120.0 * e,
                    ..r
                };
                let detalle = tx.t(textos::tipo_prop(p.tipo));
                pz.texto_centrado(
                    &p.nombre,
                    nombre.x + 4.0 * e,
                    nombre,
                    13.0 * e,
                    nombre.ancho * 0.6,
                    if visible { pz.t.texto } else { pz.t.apagado },
                );
                pz.texto_centrado(
                    &detalle,
                    nombre.x + nombre.ancho * 0.62,
                    nombre,
                    12.0 * e,
                    nombre.ancho * 0.38,
                    pz.t.apagado,
                );
                pz.zona(
                    nombre,
                    hoja(AccionDeHoja::EditarPropiedad(Some(p.id.clone()))),
                );
                if visible {
                    let sube = RectF {
                        x: r.x + r.ancho - 72.0 * e,
                        y: r.y + 4.0 * e,
                        ancho: 32.0 * e,
                        alto: 32.0 * e,
                    };
                    let baja = RectF {
                        x: sube.x + 36.0 * e,
                        ..sube
                    };
                    pz.boton_icono(
                        sube,
                        &mi::KEYBOARD_ARROW_UP,
                        hoja(AccionDeHoja::MoverColumna(p.id.clone(), -1)),
                        i > 0,
                    );
                    pz.boton_icono(
                        baja,
                        &mi::KEYBOARD_ARROW_DOWN,
                        hoja(AccionDeHoja::MoverColumna(p.id.clone(), 1)),
                        i + 1 < n_visibles,
                    );
                }
                pila.y += r.alto;
            }
            if !est.solo_lectura() {
                pila.y += 8.0 * e;
                let w = pz.p.medir_texto(&tx.t("col-propiedad-nueva"), 13.0 * e).0 + 48.0 * e;
                pz.boton(
                    RectF {
                        x: pila.x + 12.0 * e,
                        y: pila.y,
                        ancho: w,
                        alto: 34.0 * e,
                    },
                    Some(&mi::ADD),
                    &tx.t("col-propiedad-nueva"),
                    hoja(AccionDeHoja::EditarPropiedad(None)),
                    Estilo::Normal,
                );
                pila.y += 42.0 * e;
            }
        }
        SubVer::Ordenar => {
            for (i, o) in vista.ordenes.iter().enumerate() {
                let nombre = base
                    .propiedad(&o.ruta.prop)
                    .map_or_else(|| tx.t("col-filtro-sin-propiedad"), |p| p.nombre.clone());
                let r = pila.r(40.0);
                pz.texto_centrado(
                    &nombre,
                    r.x + 12.0 * e,
                    r,
                    13.0 * e,
                    r.ancho - 170.0 * e,
                    pz.t.texto,
                );
                let sentido = tx.t(if o.asc { "col-asc" } else { "col-desc" });
                pz.boton(
                    RectF {
                        x: r.x + r.ancho - 150.0 * e,
                        y: r.y + 4.0 * e,
                        ancho: 100.0 * e,
                        alto: 32.0 * e,
                    },
                    None,
                    &sentido,
                    hoja(AccionDeHoja::AlternarOrden(i)),
                    Estilo::Normal,
                );
                pz.boton_icono(
                    RectF {
                        x: r.x + r.ancho - 40.0 * e,
                        y: r.y + 4.0 * e,
                        ancho: 32.0 * e,
                        alto: 32.0 * e,
                    },
                    &mi::DELETE,
                    hoja(AccionDeHoja::QuitarOrden(i)),
                    true,
                );
                pila.y += r.alto;
            }
            if vista.ordenes.is_empty() {
                pila.nota(&tx.t("col-sin-orden"));
            }
            if vista.ordenes.len() < 5 {
                let r = pila.r(36.0);
                desplegable(
                    pz,
                    RectF {
                        x: r.x + 12.0 * e,
                        ancho: 240.0 * e,
                        ..r
                    },
                    &tx.t("col-anadir-orden"),
                    Desplegable::AnadirOrden,
                );
                pila.y += 44.0 * e;
            }
        }
        SubVer::Agrupar => {
            let puesta = vista
                .agrupar
                .as_ref()
                .and_then(|a| base.propiedad(&a.ruta.prop))
                .map_or_else(|| tx.t("col-sin-agrupar"), |p| p.nombre.clone());
            let r = pila.r(36.0);
            desplegable(
                pz,
                RectF {
                    x: r.x + 12.0 * e,
                    ancho: r.ancho - 24.0 * e,
                    ..r
                },
                &puesta,
                Desplegable::Agrupar,
            );
            pila.y += 44.0 * e;
            if let Some(a) = &vista.agrupar {
                pila.fila(
                    &tx.t("col-ocultar-vacios"),
                    None,
                    a.ocultar_vacios,
                    hoja(AccionDeHoja::OcultarVacios),
                );
                pila.titulo(&tx.t("col-subagrupar"));
                let sub = vista
                    .subagrupar
                    .as_ref()
                    .and_then(|s| base.propiedad(&s.ruta.prop))
                    .map_or_else(|| tx.t("col-quitar-subgrupos"), |p| p.nombre.clone());
                let r = pila.r(36.0);
                desplegable(
                    pz,
                    RectF {
                        x: r.x + 12.0 * e,
                        ancho: r.ancho - 24.0 * e,
                        ..r
                    },
                    &sub,
                    Desplegable::Subagrupar,
                );
                pila.y += 44.0 * e;
            }
        }
        SubVer::Calculos => {
            for col in &vista.visibles {
                let Some(p) = base.propiedad(&col.prop).filter(|p| p.borrada.is_none()) else {
                    continue;
                };
                let f = vista
                    .calculos
                    .get(&p.id)
                    .copied()
                    .unwrap_or(FuncionCalculo::Ninguno);
                let r = pila.r(40.0);
                pz.texto_centrado(
                    &p.nombre,
                    r.x + 12.0 * e,
                    r,
                    13.0 * e,
                    r.ancho * 0.45,
                    pz.t.texto,
                );
                desplegable(
                    pz,
                    RectF {
                        x: r.x + r.ancho * 0.5,
                        y: r.y + 3.0 * e,
                        ancho: r.ancho * 0.5 - 8.0 * e,
                        alto: 34.0 * e,
                    },
                    &tx.t(textos::calculo(f)),
                    Desplegable::Calculo(p.id.clone()),
                );
                pila.y += r.alto;
            }
        }
        SubVer::Reordenar => {
            let vivas = base.vistas_vivas();
            let total = vivas.len();
            for (i, v) in vivas.iter().enumerate() {
                let r = pila.r(40.0);
                pz.texto_centrado(
                    &v.nombre,
                    r.x + 12.0 * e,
                    r,
                    13.0 * e,
                    r.ancho - 130.0 * e,
                    pz.t.texto,
                );
                let sube = RectF {
                    x: r.x + r.ancho - 112.0 * e,
                    y: r.y + 4.0 * e,
                    ancho: 32.0 * e,
                    alto: 32.0 * e,
                };
                let baja = RectF {
                    x: sube.x + 36.0 * e,
                    ..sube
                };
                let borra = RectF {
                    x: baja.x + 36.0 * e,
                    ..sube
                };
                pz.boton_icono(
                    sube,
                    &mi::KEYBOARD_ARROW_UP,
                    hoja(AccionDeHoja::SubirVista(v.id.clone())),
                    i > 0,
                );
                pz.boton_icono(
                    baja,
                    &mi::KEYBOARD_ARROW_DOWN,
                    hoja(AccionDeHoja::BajarVista(v.id.clone())),
                    i + 1 < total,
                );
                pz.boton_icono(
                    borra,
                    &mi::DELETE,
                    hoja(AccionDeHoja::BorrarVista(v.id.clone())),
                    total > 1 && !est.solo_lectura(),
                );
                pila.y += r.alto;
            }
            if total <= 1 {
                pila.nota(&tx.t("col-error-ultima-vista"));
            }
        }
        SubVer::Renombrar => {
            let r = pila.r(36.0);
            m.campo(
                pz,
                RectF {
                    x: r.x + 12.0 * e,
                    ancho: r.ancho - 24.0 * e,
                    ..r
                },
                Campo::NombreVista,
                &tx.t("col-nombre"),
            );
            pila.y += 46.0 * e;
            let w = pz.p.medir_texto(&tx.t("col-win-guardar"), 13.0 * e).0 + 32.0 * e;
            pz.boton(
                RectF {
                    x: pila.x + pila.ancho - w - 12.0 * e,
                    y: pila.y,
                    ancho: w,
                    alto: 34.0 * e,
                },
                None,
                &tx.t("col-win-guardar"),
                hoja(AccionDeHoja::GuardarNombreVista),
                Estilo::Primario,
            );
            pila.y += 42.0 * e;
        }
    }
}

/// El valor de una condicion en palabras («Anulado», «los próximos 7 días»).
fn texto_de_operando(tx: &Catalogo, p: Option<&Propiedad>, valor: Option<&Operando>) -> String {
    let opcion = |id: &IdOpcion| {
        p.and_then(|p| p.opciones()?.opcion(id).map(|o| o.nombre.clone()))
            .unwrap_or_default()
    };
    match valor {
        None => String::new(),
        Some(Operando::Lit(Valor::Opcion(id))) => opcion(id),
        Some(Operando::Lit(Valor::Texto(s)) | Operando::Texto(s)) => s.clone(),
        Some(Operando::Lit(Valor::Numero(d))) => d.texto_plano(),
        Some(Operando::Lit(_)) => String::new(),
        Some(Operando::Lista(l)) => l
            .iter()
            .filter_map(|v| match v {
                Valor::Opcion(id) => Some(opcion(id)),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(", "),
        Some(Operando::Grupo(g)) => tx.t(textos::grupo(*g)),
        Some(Operando::FechaRel(r, n)) => textos::relativa(tx, *r, *n),
        Some(Operando::Rango(a, b)) => {
            let num = |v: &Valor| match v {
                Valor::Numero(d) => d.texto_plano(),
                _ => String::new(),
            };
            format!("{} – {}", num(a), num(b))
        }
        Some(Operando::EstaFila) => tx.t("col-esta-pagina"),
    }
}

fn pintar_filtros(m: &Mesa, pila: &mut Pila, c: &Coleccion, b: &BorradorFiltro) {
    let pz = pila.pz;
    let tx = pz.tx;
    let Some(base) = c.estado.base() else {
        return;
    };
    if let Some(v) = c.estado.vista() {
        pila.nota(&con(tx, "col-solo-en-vista", &[t(&v.nombre)]));
    }
    if !arbol::editable(Some(&b.raiz)) {
        pila.nota(&tx.t("col-filtro-avanzado"));
        return;
    }
    pila.nota(&tx.t("col-mostrar-las-filas"));
    pintar_grupo(m, pila, base, &b.raiz, &mut Vec::new(), 0);
}

fn pintar_grupo(
    m: &Mesa,
    pila: &mut Pila,
    base: &Base,
    g: &Filtro,
    ruta: &mut Vec<usize>,
    nivel: usize,
) {
    let pz = pila.pz;
    let e = pz.e;
    let tx = pz.tx;
    let Filtro::Grupo { todas, hijos } = g else {
        return;
    };
    let sangria = 14.0 * e * nivel as f32;
    let x0 = pila.x + sangria;
    let ancho = pila.ancho - sangria;
    // «Todas / Alguna de estas».
    let r = RectF {
        x: x0,
        y: pila.y,
        ancho,
        alto: 34.0 * e,
    };
    let mut x = r.x + 8.0 * e;
    if nivel > 0 {
        pz.texto_centrado(&tx.t("col-grupo"), x, r, 13.0 * e, 80.0 * e, pz.t.apagado);
        x += pz.p.medir_texto(&tx.t("col-grupo"), 13.0 * e).0 + 10.0 * e;
    }
    for (texto, valor) in [(tx.t("col-todas"), true), (tx.t("col-alguna"), false)] {
        let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 24.0 * e;
        pz.boton(
            RectF {
                x,
                y: r.y + 2.0 * e,
                ancho: w,
                alto: 30.0 * e,
            },
            None,
            &texto,
            hoja(AccionDeHoja::PonerTodas(ruta.clone(), valor)),
            if *todas == valor {
                Estilo::Marcado
            } else {
                Estilo::Normal
            },
        );
        x += w + 4.0 * e;
    }
    pz.texto_centrado(
        &tx.t("col-de-estas"),
        x + 4.0 * e,
        r,
        13.0 * e,
        120.0 * e,
        pz.t.apagado,
    );
    if nivel > 0 {
        pz.boton_icono(
            RectF {
                x: r.x + r.ancho - 34.0 * e,
                y: r.y + 1.0 * e,
                ancho: 32.0 * e,
                alto: 32.0 * e,
            },
            &mi::DELETE,
            hoja(AccionDeHoja::QuitarNodo(ruta.clone())),
            true,
        );
    }
    pila.y += 40.0 * e;
    let union = tx.t(if *todas { "col-y" } else { "col-o" });
    for (i, h) in hijos.iter().enumerate() {
        ruta.push(i);
        if i > 0 {
            pz.p.texto(&union, x0 + 12.0 * e, pila.y, 12.0 * e, pz.t.enviar);
            pila.y += 18.0 * e;
        }
        match h {
            Filtro::Grupo { .. } => {
                let arriba = pila.y;
                pintar_grupo(m, pila, base, h, ruta, nivel + 1);
                pz.p.linea(
                    (x0 + 6.0 * e, arriba),
                    (x0 + 6.0 * e, pila.y - 4.0 * e),
                    2.0 * e,
                    pz.t.separador,
                );
            }
            Filtro::Condicion {
                ruta: rp,
                op,
                valor,
            } => {
                pintar_condicion(m, pila, base, ruta, rp, *op, valor.as_ref(), x0, ancho);
            }
        }
        ruta.pop();
    }
    // «+ Condición» y «+ Grupo» (si cabe un nivel mas).
    let mut bx = x0 + 8.0 * e;
    let mut anadir = |texto: String, a: AccionDeHoja| {
        let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 44.0 * e;
        pz.boton(
            RectF {
                x: bx,
                y: pila.y,
                ancho: w,
                alto: 30.0 * e,
            },
            Some(&mi::ADD),
            &texto,
            hoja(a),
            Estilo::Plano,
        );
        bx += w + 6.0 * e;
    };
    anadir(
        tx.t("col-condicion"),
        AccionDeHoja::AnadirCondicion(ruta.clone()),
    );
    if arbol::cabe_grupo_en(ruta) {
        anadir(tx.t("col-grupo"), AccionDeHoja::AnadirGrupo(ruta.clone()));
    }
    pila.y += 40.0 * e;
}

#[allow(clippy::too_many_arguments)]
fn pintar_condicion(
    m: &Mesa,
    pila: &mut Pila,
    base: &Base,
    ruta: &[usize],
    rp: &RutaProp,
    op: Operador,
    valor: Option<&Operando>,
    x0: f32,
    ancho: f32,
) {
    let pz = pila.pz;
    let e = pz.e;
    let tx = pz.tx;
    let p = base.propiedad(&rp.prop);
    let tarjeta = RectF {
        x: x0 + 4.0 * e,
        y: pila.y,
        ancho: ancho - 8.0 * e,
        alto: 84.0 * e,
    };
    pz.p.trazar_redondeado(tarjeta, 10.0 * e, 1.0, pz.t.separador);
    let fila1 = RectF {
        x: tarjeta.x + 8.0 * e,
        y: tarjeta.y + 6.0 * e,
        ancho: tarjeta.ancho - 16.0 * e,
        alto: 34.0 * e,
    };
    // La propiedad y el operador.
    let w = (fila1.ancho - 4.0 * 34.0 * e - 8.0 * e) / 2.0;
    let nombre = p.map_or_else(|| tx.t("col-filtro-sin-propiedad"), |p| p.nombre.clone());
    desplegable(
        pz,
        RectF {
            ancho: w - 4.0 * e,
            ..fila1
        },
        &nombre,
        Desplegable::PropiedadDe(ruta.to_vec()),
    );
    desplegable(
        pz,
        RectF {
            x: fila1.x + w,
            ancho: w - 4.0 * e,
            ..fila1
        },
        &tx.t(textos::operador(op)),
        Desplegable::OperadorDe(ruta.to_vec()),
    );
    // Subir, bajar, duplicar y convertir en grupo / quitar.
    let mut bx = fila1.x + 2.0 * w;
    let ultimo = ruta.last().copied().unwrap_or(0);
    let mut icono = |i: &pindesk_render::icono::Icono, a: AccionDeHoja, activo: bool| {
        pz.boton_icono(
            RectF {
                x: bx,
                y: fila1.y + 1.0 * e,
                ancho: 32.0 * e,
                alto: 32.0 * e,
            },
            i,
            hoja(a),
            activo,
        );
        bx += 34.0 * e;
    };
    icono(
        &mi::KEYBOARD_ARROW_UP,
        AccionDeHoja::MoverNodo(ruta.to_vec(), -1),
        ultimo > 0,
    );
    icono(
        &mi::CONTENT_COPY,
        AccionDeHoja::DuplicarNodo(ruta.to_vec()),
        true,
    );
    let cabe = arbol::cabe_grupo_en(&ruta[..ruta.len().saturating_sub(1)]);
    icono(
        &mi::LAYERS,
        AccionDeHoja::ConvertirEnGrupo(ruta.to_vec()),
        cabe,
    );
    icono(&mi::DELETE, AccionDeHoja::QuitarNodo(ruta.to_vec()), true);
    // El valor, segun su clase.
    let fila2 = RectF {
        y: fila1.y + 40.0 * e,
        ..fila1
    };
    if let Some(p) = p {
        match arbol::clase(p.tipo, op) {
            ClaseDeOperando::Ninguno => {}
            ClaseDeOperando::Texto | ClaseDeOperando::Numero => {
                m.campo(
                    pz,
                    fila2,
                    Campo::Valor(ruta.to_vec()),
                    con(tx, "col-campo-valor", &[t("")]).trim(),
                );
            }
            ClaseDeOperando::RangoNumero => {
                let mitad = (fila2.ancho - 8.0 * e) / 2.0;
                m.campo(
                    pz,
                    RectF {
                        ancho: mitad,
                        ..fila2
                    },
                    Campo::Valor(ruta.to_vec()),
                    &tx.t("col-campo-desde"),
                );
                m.campo(
                    pz,
                    RectF {
                        x: fila2.x + mitad + 8.0 * e,
                        ancho: mitad,
                        ..fila2
                    },
                    Campo::Hasta(ruta.to_vec()),
                    &tx.t("col-campo-hasta"),
                );
            }
            ClaseDeOperando::EstaFila => {
                pz.texto_centrado(
                    &tx.t("col-esta-pagina"),
                    fila2.x + 4.0 * e,
                    fila2,
                    13.0 * e,
                    fila2.ancho,
                    pz.t.apagado,
                );
            }
            clase => {
                let texto = texto_de_operando(tx, Some(p), valor);
                let texto = if texto.is_empty() {
                    tx.t("col-elegir")
                } else {
                    texto
                };
                let con_cuantos = matches!(valor, Some(Operando::FechaRel(r, _)) if con_n(*r))
                    && matches!(
                        clase,
                        ClaseDeOperando::Fecha | ClaseDeOperando::Relativa | ClaseDeOperando::Dias
                    );
                let ancho_valor = if con_cuantos {
                    fila2.ancho - 76.0 * e
                } else {
                    fila2.ancho
                };
                desplegable(
                    pz,
                    RectF {
                        ancho: ancho_valor,
                        ..fila2
                    },
                    &texto,
                    Desplegable::ValorDe(ruta.to_vec()),
                );
                if con_cuantos {
                    let menos = RectF {
                        x: fila2.x + ancho_valor + 6.0 * e,
                        y: fila2.y + 1.0 * e,
                        ancho: 32.0 * e,
                        alto: 32.0 * e,
                    };
                    let mas = RectF {
                        x: menos.x + 36.0 * e,
                        ..menos
                    };
                    pz.boton_icono(
                        menos,
                        &mi::KEYBOARD_ARROW_DOWN,
                        hoja(AccionDeHoja::CuantosDe(ruta.to_vec(), -1)),
                        true,
                    );
                    pz.boton_icono(
                        mas,
                        &mi::KEYBOARD_ARROW_UP,
                        hoja(AccionDeHoja::CuantosDe(ruta.to_vec(), 1)),
                        true,
                    );
                }
            }
        }
    }
    pila.y += tarjeta.alto + 8.0 * e;
}

fn pintar_propiedad(m: &Mesa, pila: &mut Pila, c: &Coleccion, b: &BorradorProp) {
    let pz = pila.pz;
    let e = pz.e;
    let tx = pz.tx;
    pila.titulo(&tx.t("col-prop-nombre"));
    let r = pila.r(36.0);
    m.campo(
        pz,
        RectF {
            x: r.x + 12.0 * e,
            ancho: r.ancho - 24.0 * e,
            ..r
        },
        Campo::NombrePropiedad,
        &tx.t("col-nombre"),
    );
    pila.y += 44.0 * e;
    if b.p.tipo == TipoProp::Titulo {
        pila.titulo(&tx.t("col-tipo"));
        pila.nota(&tx.t("col-titulo-no-cambia"));
    } else if b.eligiendo {
        pintar_selector(m, pila, c, b);
    } else {
        pintar_tipo_puesto(pila, b.p.tipo);
    }
    // El aviso de conversion, antes de guardar (§3.1).
    if let Some((convertidos, sin, _vacios, cancelada)) = b.conversion {
        let tipo = tx.t(textos::tipo_prop(b.p.tipo));
        let antes = con(tx, "col-fmt-antes", &[t(&b.p.nombre)]);
        let texto = if cancelada {
            tx.t("col-conversion-cancelada")
        } else if b.p.tipo.es_calculado() {
            con(tx, "col-conversion-a-calculado", &[t(&tipo), t(&antes)])
        } else if sin > 0 {
            con(
                tx,
                "col-conversion-parcial",
                &[t(&tipo), n(convertidos), n(sin), t(&antes)],
            )
        } else {
            con(tx, "col-conversion-conserva", &[t(&tipo), n(convertidos)])
        };
        pila.nota(&texto);
        if b.cambiados > 0 && !cancelada {
            pila.nota(&con(
                tx,
                "col-conversion-cambian",
                &[n(b.cambiados), t(&antes)],
            ));
        }
    }
    boton::pintar_editor(m, pila, c, b);
    relaciones::pintar(m, pila, c, b);
    // Las opciones (seleccion, varias, estado).
    if let Some(o) = b.p.opciones() {
        pila.titulo(&tx.t(if b.conversion.is_some() {
            "col-opciones-tras-convertir"
        } else {
            "col-opciones"
        }));
        for op in o.vivas() {
            let r = pila.r(36.0);
            let fin = pz.ficha(
                &op.nombre,
                op.color,
                r.x + 12.0 * e,
                r.y + 10.0 * e,
                r.ancho * 0.6,
            );
            // El nombre del color, por si la ficha no basta (daltonismo).
            let detalle = match op.grupo {
                Some(g) => format!(
                    "{} · {}",
                    tx.t(textos::grupo(g)),
                    tx.t(textos::color(op.color))
                ),
                None => tx.t(textos::color(op.color)),
            };
            {
                pz.p.texto(
                    &detalle,
                    fin + 10.0 * e,
                    r.y + 10.0 * e,
                    12.0 * e,
                    pz.t.apagado,
                );
            }
            if b.conversion.is_none() {
                let color = RectF {
                    x: r.x + r.ancho - 76.0 * e,
                    y: r.y + 2.0 * e,
                    ancho: 32.0 * e,
                    alto: 32.0 * e,
                };
                pz.boton_icono(
                    color,
                    &mi::PALETTE,
                    hoja(AccionDeHoja::ColorDeOpcion(op.id.clone())),
                    true,
                );
                pz.boton_icono(
                    RectF {
                        x: color.x + 36.0 * e,
                        ..color
                    },
                    &mi::CLOSE,
                    hoja(AccionDeHoja::QuitarOpcion(op.id.clone())),
                    true,
                );
            }
            pila.y += r.alto;
        }
        if b.conversion.is_none() {
            let r = pila.r(36.0);
            let w_boton = pz.p.medir_texto(&tx.t("col-anadir-opcion"), 13.0 * e).0 + 32.0 * e;
            m.campo(
                pz,
                RectF {
                    x: r.x + 12.0 * e,
                    ancho: r.ancho - w_boton - 32.0 * e,
                    ..r
                },
                Campo::OpcionNueva,
                &tx.t("col-opcion-nueva"),
            );
            pz.boton(
                RectF {
                    x: r.x + r.ancho - w_boton - 12.0 * e,
                    ancho: w_boton,
                    ..r
                },
                None,
                &tx.t("col-anadir-opcion"),
                hoja(AccionDeHoja::AnadirOpcion),
                Estilo::Normal,
            );
            pila.y += 44.0 * e;
        }
    }
    if b.p.tipo != TipoProp::Titulo {
        pila.y += 4.0 * e;
        pila.fila(
            &tx.t("col-ocultar"),
            None,
            b.p.oculta,
            hoja(AccionDeHoja::OcultarPropiedad),
        );
    }
}

/// El tipo ya elegido, plegado en una linea: pulsarlo abre el selector.
fn pintar_tipo_puesto(pila: &mut Pila, tipo: TipoProp) {
    let pz = pila.pz;
    let e = pz.e;
    pila.titulo(&pz.tx.t("col-tipo"));
    let r = pila.r(40.0);
    let r = RectF {
        x: r.x + 12.0 * e,
        ancho: r.ancho - 24.0 * e,
        ..r
    };
    let fondo = if pz.sobre(r) {
        pz.t.fila_sobre
    } else {
        pz.t.buscador
    };
    pz.p.rellenar_redondeado(r, 8.0 * e, fondo);
    let cambiar = pz.tx.t("col-tabla-cambiar-tipo");
    let w = pz.p.medir_texto(&cambiar, 12.0 * e).0;
    icono_y_nombre(
        pz,
        r,
        tipo,
        r.ancho - w - 24.0 * e,
        pz.t.texto,
        pz.t.apagado,
    );
    pz.texto_centrado(
        &cambiar,
        r.x + r.ancho - w - 12.0 * e,
        r,
        12.0 * e,
        w,
        pz.t.enviar,
    );
    pz.zona(r, hoja(AccionDeHoja::ElegirTipo));
    pila.y += 48.0 * e;
}

fn icono_y_nombre(
    pz: &Pz,
    r: RectF,
    tipo: TipoProp,
    ancho: f32,
    letra: pindesk_render::Color,
    tinta: pindesk_render::Color,
) {
    let e = pz.e;
    let lado = 18.0 * e;
    pz.p.icono(
        super::celdas::icono_de_tipo(tipo),
        RectF {
            x: r.x + 10.0 * e,
            y: r.y + (r.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        tinta,
    );
    pz.texto_centrado(
        &pz.tx.t(textos::tipo_prop(tipo)),
        r.x + 38.0 * e,
        r,
        13.0 * e,
        ancho - 38.0 * e,
        letra,
    );
}

/// El alto de una fila del selector y del hueco entre dos grupos.
const ALTO_TIPO: f32 = 38.0;
const HUECO_DE_GRUPO: f32 = 14.0;
/// La linea que explica el rollup, debajo de su fila.
const ALTO_EXPLICACION: f32 = 14.0;

/// A que alto de la rejilla (escala 100) esta la fila de `tipo`.
fn altura_de(grupos: &[Vec<TipoProp>], tipo: Option<TipoProp>) -> f32 {
    let mut y = 0.0;
    for (g, grupo) in grupos.iter().enumerate() {
        if g > 0 {
            y += HUECO_DE_GRUPO;
        }
        for fila in grupo.chunks(selector::COLUMNAS) {
            if tipo.is_some_and(|t| fila.contains(&t)) {
                return y;
            }
            y += ALTO_TIPO;
            if fila.contains(&TipoProp::Resumen) {
                y += ALTO_EXPLICACION;
            }
        }
    }
    y
}

/// **«Selecciona el tipo»**: el buscador y los tipos en dos columnas y tres
/// grupos. Es el mismo en la tabla, en la pagina de la fila y al cambiar de
/// tipo. Con el raton, o con las flechas e Intro (`Mesa::tecla_del_selector`).
fn pintar_selector(m: &Mesa, pila: &mut Pila, c: &Coleccion, b: &BorradorProp) {
    let pz = pila.pz;
    let e = pz.e;
    let tx = pz.tx;
    pila.titulo(&tx.t("col-tipo-elige"));
    let r = pila.r(34.0);
    m.campo_buscar(
        pz,
        RectF {
            x: r.x + 12.0 * e,
            ancho: r.ancho - 24.0 * e,
            ..r
        },
        Campo::BuscarTipo,
        "col-tipo-buscar",
        hoja(AccionDeHoja::ElegirTipo),
    );
    pila.y += 42.0 * e;
    let grupos = selector::visibles(&m.texto_de(&Campo::BuscarTipo), &|t| {
        tx.t(textos::tipo_prop(t))
    });
    if grupos.is_empty() {
        pila.nota(&tx.t("col-tipo-ninguno"));
        return;
    }
    let foco = selector::foco(&grupos, b.foco_tipo);
    let base = c.estado.base();
    let w = (pila.ancho - 24.0 * e) / selector::COLUMNAS as f32;
    for (g, grupo) in grupos.iter().enumerate() {
        if g > 0 {
            let y = pila.y + HUECO_DE_GRUPO * e / 2.0;
            pz.p.linea(
                (pila.x + 16.0 * e, y),
                (pila.x + pila.ancho - 16.0 * e, y),
                1.0,
                pz.t.separador,
            );
            pila.y += HUECO_DE_GRUPO * e;
        }
        for fila in grupo.chunks(selector::COLUMNAS) {
            for (k, tipo) in fila.iter().enumerate() {
                let r = RectF {
                    x: pila.x + 12.0 * e + k as f32 * w,
                    y: pila.y + 1.0 * e,
                    ancho: w - 4.0 * e,
                    alto: (ALTO_TIPO - 2.0) * e,
                };
                let puesto = *tipo == b.p.tipo;
                let puede = puesto
                    || base.is_some_and(|x| {
                        config_para(b, x, *tipo, tx, &mut || "x".into()).is_some()
                    });
                if puesto {
                    pz.p.rellenar_redondeado(r, 8.0 * e, pz.t.fila_elegida);
                } else if puede && pz.sobre(r) {
                    pz.p.rellenar_redondeado(r, 8.0 * e, pz.t.fila_sobre);
                }
                if foco == Some(*tipo) {
                    pz.p.trazar_redondeado(r, 8.0 * e, 1.5 * e, pz.t.enviar);
                    // Las flechas lo dejan a la vista.
                    m.tipo_enfocado.set(Some((r.y, e)));
                }
                let (letra, tinta) = if puesto {
                    (pz.t.texto_elegido, pz.t.texto_elegido)
                } else if puede {
                    (pz.t.texto, pz.t.apagado)
                } else {
                    let c = super::con_alfa(pz.t.apagado, 0.6);
                    (c, c)
                };
                icono_y_nombre(pz, r, *tipo, r.ancho - 6.0 * e, letra, tinta);
                pz.zona(
                    r,
                    if puede {
                        hoja(AccionDeHoja::TipoDePropiedad(*tipo))
                    } else {
                        Accion::Nada
                    },
                );
            }
            // Que hace un rollup, o que le falta, debajo de su fila.
            if fila.contains(&TipoProp::Resumen) {
                let puede = base.is_some_and(|x| {
                    config_para(b, x, TipoProp::Resumen, tx, &mut || "x".into()).is_some()
                });
                pila.y += ALTO_TIPO * e;
                pz.p.texto_linea(
                    &tx.t(if puede {
                        "col-tipo-rollup-explica"
                    } else {
                        "col-tipo-rollup-falta"
                    }),
                    pila.x
                        + 12.0 * e
                        + w * fila
                            .iter()
                            .position(|t| *t == TipoProp::Resumen)
                            .unwrap_or(0) as f32
                        + 38.0 * e,
                    pila.y - 4.0 * e,
                    11.0 * e,
                    w - 44.0 * e,
                    pz.t.apagado,
                );
                pila.y += ALTO_EXPLICACION * e;
            } else {
                pila.y += ALTO_TIPO * e;
            }
        }
    }
    pila.y += 8.0 * e;
}

impl Mesa {
    /// Las teclas del selector de tipo: arriba, abajo y Tab siempre; las
    /// demas flechas, Inicio y Fin, con el buscador vacio; Intro elige y
    /// Escape borra lo escrito o lo pliega.
    pub(super) fn tecla_del_selector(&mut self, vk: u32, shift: bool, textos: &Catalogo) -> bool {
        if self.menu.is_some() || self.encima.is_some() {
            return false;
        }
        let campo = self.foco_campo.clone();
        let busca = self.texto_de(&Campo::BuscarTipo);
        let Some(b) = self.borrador_prop().filter(|b| b.eligiendo) else {
            return false;
        };
        use tabla::Tecla as T;
        let tecla = match vk {
            super::VK_ARRIBA => T::Arriba,
            super::VK_ABAJO => T::Abajo,
            super::VK_TAB if shift => T::TabAtras,
            super::VK_TAB => T::Tab,
            super::VK_IZQUIERDA if busca.is_empty() => T::Izquierda,
            super::VK_DERECHA if busca.is_empty() => T::Derecha,
            super::VK_INICIO if busca.is_empty() => T::Inicio,
            super::VK_FIN if busca.is_empty() => T::Fin,
            super::VK_ENTRAR | super::VK_ESCAPE if campo != Some(Campo::NombrePropiedad) => {
                let foco = b.foco_tipo;
                let nueva = b.nueva;
                if vk == super::VK_ENTRAR {
                    let grupos = selector::visibles(&busca, &|t| textos.t(textos::tipo_prop(t)));
                    if let Some(t) = selector::foco(&grupos, foco) {
                        self.hacer_hoja(AccionDeHoja::TipoDePropiedad(t), textos);
                    }
                } else if !busca.is_empty() {
                    self.caja(&Campo::BuscarTipo).vaciar();
                } else if nueva {
                    return false;
                } else {
                    b.eligiendo = false;
                    self.foco_campo = None;
                }
                return true;
            }
            _ => return false,
        };
        if campo == Some(Campo::NombrePropiedad) {
            // Del nombre se baja al selector.
            if matches!(tecla, T::Abajo | T::Tab) {
                self.foco_campo = Some(Campo::BuscarTipo);
                return true;
            }
            return false;
        }
        let grupos = selector::visibles(&busca, &|t| textos.t(textos::tipo_prop(t)));
        let desde = selector::foco(&grupos, b.foco_tipo);
        let hasta = selector::mover(&grupos, desde, tecla);
        b.foco_tipo = hasta;
        self.foco_campo = Some(Campo::BuscarTipo);
        // Que quede a la vista: se sabe donde se pinto el de antes.
        if let (Some((y, e)), Some(caja), Some(c)) = (
            self.tipo_enfocado.get(),
            self.caja_hoja.get(),
            self.coleccion.as_mut(),
        ) {
            let y = y + (altura_de(&grupos, hasta) - altura_de(&grupos, desde)) * e;
            let arriba = caja.y + (52.0 + 8.0) * e;
            let abajo = caja.y + caja.alto - (56.0 + 8.0) * e;
            let paso = if y < arriba {
                y - arriba
            } else {
                (y + ALTO_TIPO * e - abajo).max(0.0)
            };
            c.hoja_scroll = (c.hoja_scroll + paso).clamp(0.0, self.tope_hoja.get());
            self.tipo_enfocado.set(Some((y - paso, e)));
        }
        true
    }
}

fn pintar_vista_nueva(m: &Mesa, pila: &mut Pila, c: &Coleccion, b: &BorradorVista) {
    let pz = pila.pz;
    let e = pz.e;
    let tx = pz.tx;
    let Some(base) = c.estado.base() else {
        return;
    };
    pila.titulo(&tx.t("col-nombre"));
    let r = pila.r(36.0);
    m.campo(
        pz,
        RectF {
            x: r.x + 12.0 * e,
            ancho: r.ancho - 24.0 * e,
            ..r
        },
        Campo::NombreVistaNueva,
        &tx.t("col-vista-nueva-nombre"),
    );
    pila.y += 44.0 * e;
    pila.titulo(&tx.t("col-como-mostrarla"));
    // Los siete tipos en rejilla; sin con que (sin fecha…), apagados.
    let columnas = if pila.ancho > 420.0 * e { 3 } else { 2 };
    let w = (pila.ancho - 24.0 * e - (columnas as f32 - 1.0) * 8.0 * e) / columnas as f32;
    for (i, tipo) in tabla::VISTAS_EN_ORDEN.iter().enumerate() {
        let col = i % columnas;
        let fila = i / columnas;
        let r = RectF {
            x: pila.x + 12.0 * e + col as f32 * (w + 8.0 * e),
            y: pila.y + fila as f32 * 64.0 * e,
            ancho: w,
            alto: 56.0 * e,
        };
        let se_puede = vistas::opciones_por_defecto(*tipo, base, None, None).is_some();
        let puesto = *tipo == b.tipo;
        let fondo = if puesto {
            pz.t.fila_elegida
        } else if pz.sobre(r) && se_puede {
            pz.t.fila_sobre
        } else {
            pz.t.buscador
        };
        pz.p.rellenar_redondeado(r, 10.0 * e, fondo);
        let (letra, detalle) = if puesto {
            (pz.t.texto_elegido, pz.t.texto_elegido)
        } else if se_puede {
            (pz.t.texto, pz.t.apagado)
        } else {
            (pz.t.apagado, pz.t.apagado)
        };
        pz.p.texto_linea(
            &tx.t(textos::tipo_vista(*tipo)),
            r.x + 10.0 * e,
            r.y + 9.0 * e,
            13.0 * e,
            r.ancho - 20.0 * e,
            letra,
        );
        let desc = if se_puede {
            tx.t(textos::tipo_vista_desc(*tipo))
        } else if matches!(tipo, TipoVista::Tablero) {
            tx.t("col-falta-seleccion")
        } else {
            tx.t("col-falta-fecha")
        };
        pz.p.texto_linea(
            &desc,
            r.x + 10.0 * e,
            r.y + 30.0 * e,
            11.0 * e,
            r.ancho - 20.0 * e,
            detalle,
        );
        pz.zona(
            r,
            if se_puede {
                hoja(AccionDeHoja::TipoNuevo(*tipo))
            } else {
                Accion::Nada
            },
        );
    }
    let filas = tabla::VISTAS_EN_ORDEN.len().div_ceil(columnas);
    pila.y += filas as f32 * 64.0 * e + 8.0 * e;
    if let Some(elecciones) = vistas::elecciones_de(b.tipo, base) {
        pila.titulo(&tx.t(textos::eleccion_de(b.tipo)));
        let puesta = b
            .eleccion
            .as_ref()
            .and_then(|id| base.propiedad(id))
            .or(elecciones.first().copied())
            .map_or_else(|| tx.t("col-elegir"), |p| p.nombre.clone());
        let r = pila.r(36.0);
        desplegable(
            pz,
            RectF {
                x: r.x + 12.0 * e,
                ancho: r.ancho - 24.0 * e,
                ..r
            },
            &puesta,
            Desplegable::EleccionNueva,
        );
        pila.y += 44.0 * e;
    }
    pila.titulo(&tx.t("col-empezar-con"));
    let puesta = b
        .filtros_de
        .as_ref()
        .and_then(|id| base.vistas.iter().find(|v| &v.id == id))
        .map_or_else(
            || tx.t("col-en-blanco"),
            |v| con(tx, "col-filtros-de", &[t(&v.nombre)]),
        );
    let r = pila.r(36.0);
    desplegable(
        pz,
        RectF {
            x: r.x + 12.0 * e,
            ancho: r.ancho - 24.0 * e,
            ..r
        },
        &puesta,
        Desplegable::EmpezarCon,
    );
    pila.y += 44.0 * e;
}
