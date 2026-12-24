//! **El Inbox en pantalla** (Mesa v3, decision 3): todo lo de los chats que
//! lleva un archivo o un enlace, por dias, con sus vistas y sus contadores,
//! el buscador, el chat y el orden. Lo que se elige se anade a una base de
//! datos (`a_una_base.rs`). De aqui no se borra nada: es una vista de los
//! chats.
//!
//! La logica (el indice, la consulta, los dias y lo elegido) es la de
//! [`pindesk_bases::interfaz::inbox`]; aqui, lo que se ve y lo que se pulsa.
//! Lo de escritorio: Ctrl+clic y Mayus+clic eligen, Ctrl+A elige todo lo que
//! se ve, y el boton derecho abre las opciones de cada cosa.
//!
//! El mismo Inbox sirve para **elegir** (`para`): desde una celda de archivos,
//! la pagina de una fila o una base vacia, con «Anadir N» abajo.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use pindesk_bases::fecha::Dia;
use pindesk_bases::formateador::Formateador;
use pindesk_bases::interfaz::enlaces;
use pindesk_bases::interfaz::inbox::{
    DiaDelInbox, Elegidos, Elemento, Filtro, Indice, Pieza, Resultado, VistaDelInbox, piezas,
};
use pindesk_bases::modelo::*;
use pindesk_bases::sistema::{BaseDelSistema, TipoDelInbox};
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::textos::{con, n, t};
use super::{
    Accion, Campo, Estilo, Mesa, OpcionDeMenu, PedidoAVentana, Pz, archivos, con_alfa, mi,
};

/// A donde va lo que se elija, si el Inbox se abrio para elegir.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) struct ParaElegir {
    pub base: IdBase,
    /// La fila a la que se enlaza y su propiedad; sin ella, filas nuevas.
    pub fila: Option<(IdFila, Option<IdProp>)>,
}

type PiezasPintadas = Option<((usize, Dia), Rc<Vec<Pieza>>)>;

/// Lo del Inbox mientras la Mesa esta abierta.
pub(super) struct EstadoInbox {
    pub indice: Indice,
    pub filtro: Filtro,
    pub resultado: Resultado,
    pub elegidos: Elegidos,
    pub eligiendo: bool,
    /// En rejilla (nada: lo que toque a la vista; Fotos, en galeria).
    pub galeria: Option<bool>,
    pub para: Option<ParaElegir>,
    pub scroll: f32,
    /// Los uids que ya estan en alguna base («Sin clasificar»).
    enlazados: HashSet<String>,
    ultimo: Option<String>,
    piezas: RefCell<PiezasPintadas>,
    formateador: Option<Arc<Formateador>>,
}

impl Default for EstadoInbox {
    fn default() -> Self {
        EstadoInbox {
            indice: Indice::default(),
            filtro: Filtro {
                recientes_primero: true,
                ..Default::default()
            },
            resultado: Resultado::default(),
            elegidos: Elegidos::default(),
            eligiendo: false,
            galeria: None,
            para: None,
            scroll: 0.0,
            enlazados: HashSet::new(),
            ultimo: None,
            piezas: RefCell::new(None),
            formateador: None,
        }
    }
}

impl EstadoInbox {
    pub fn en_galeria(&self) -> bool {
        self.galeria.unwrap_or(self.filtro.vista.es_galeria())
    }

    fn consultar(&mut self) {
        self.resultado = self.indice.consultar(&self.filtro, &self.enlazados);
        *self.piezas.borrow_mut() = None;
    }

    fn piezas(&self, columnas: usize, hoy: Dia) -> Rc<Vec<Pieza>> {
        let mut g = self.piezas.borrow_mut();
        if let Some((k, l)) = g.as_ref()
            && *k == (columnas, hoy)
        {
            return l.clone();
        }
        let l = Rc::new(piezas(
            &self.indice,
            &self.resultado,
            &super::zona_del_aparato(),
            hoy,
            columnas,
        ));
        *g = Some(((columnas, hoy), l.clone()));
        l
    }

    /// Los elementos elegidos, en el orden en que se eligieron.
    pub fn lo_elegido(&self) -> Vec<Elemento> {
        self.elegidos
            .0
            .iter()
            .filter_map(|u| self.indice.con_uid(u).cloned())
            .collect()
    }

    fn dejar_de_elegir(&mut self) {
        self.elegidos = Elegidos::default();
        self.eligiendo = false;
        self.ultimo = None;
    }
}

/// Lo que se puede hacer en el Inbox.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum AccionDeInbox {
    Vista(VistaDelInbox),
    Chat(Option<String>),
    Orden(bool),
    Galeria(bool),
    CerrarBusqueda,
    /// Un clic en un elemento: lo abre, o lo elige si se esta eligiendo.
    Pulsar(String),
    Casilla(String),
    Eligiendo(bool),
    Todo,
    /// «Anadir a una base»: ese elemento, o lo elegido.
    Anadir(Option<String>),
    VerEnElChat(String),
    /// Lo elegido va a donde se pidio (`ParaElegir`).
    Confirmar,
}

pub(super) fn hacer(a: AccionDeInbox) -> Accion {
    Accion::Inbox(a)
}

fn clave_de_vista(v: VistaDelInbox) -> &'static str {
    match v {
        VistaDelInbox::Todo => "mesa-inbox-v-todo",
        VistaDelInbox::Fotos => "mesa-inbox-v-fotos",
        VistaDelInbox::Documentos => "mesa-inbox-v-documentos",
        VistaDelInbox::Audios => "mesa-inbox-v-audios",
        VistaDelInbox::Enlaces => "mesa-inbox-v-enlaces",
        VistaDelInbox::SinClasificar => "mesa-inbox-v-sin-clasificar",
    }
}

/// «N elementos» y sus plurales, con el numero en `d1`.
pub(super) fn plural(tx: &Catalogo, clave: &str, cuantos: usize) -> String {
    con(tx, clave, &[n(cuantos)])
}

impl Mesa {
    // ─────────────────────────────── Datos ───────────────────────────────

    /// Vuelve a hacer el indice con lo ultimo leido de los chats.
    pub(super) fn recalcular_inbox(&mut self) {
        let Some(leer) = &self.leer_indice else {
            return;
        };
        let bases: HashMap<String, String> = self
            .colecciones()
            .into_iter()
            .filter(|b| !b.id.es_del_sistema() && !b.chat.is_empty())
            .map(|b| (b.chat, b.nombre))
            .collect();
        self.inbox.indice = leer(&bases);
        let i = &mut self.inbox;
        i.elegidos.quedarse_con(&i.indice);
        self.revisar_enlazados();
    }

    /// Tras enlazar o quitar algo: «Sin clasificar» y los contadores.
    pub(super) fn revisar_enlazados(&mut self) {
        self.inbox.enlazados = enlaces::enlazados(&*self.repo.borrow());
        self.inbox.consultar();
    }

    /// El formateador de fechas, hecho una vez.
    pub(super) fn fechas(&self) -> Arc<Formateador> {
        self.inbox.formateador.clone().unwrap_or_else(|| {
            Arc::new(pindesk_store::textos_formato::formateador_para(self.idioma))
        })
    }

    /// Abre el Inbox (nada: a mirar; con destino, a elegir).
    pub(super) fn abrir_inbox(&mut self, para: Option<ParaElegir>) {
        if self.inbox.formateador.is_none() {
            self.inbox.formateador = Some(self.fechas());
        }
        self.inbox.dejar_de_elegir();
        self.inbox.eligiendo = para.is_some();
        self.inbox.para = para;
        self.inbox.scroll = 0.0;
        self.inbox.filtro.busqueda.clear();
        self.caja(&Campo::BuscarInbox).vaciar();
        self.foco_campo = None;
        self.menu = None;
        self.refrescar();
    }

    /// Si lo que se ve ahora es el Inbox.
    pub(super) fn en_inbox(&self) -> bool {
        self.inbox.para.is_some()
            || (self.coleccion.is_none() && self.pantalla == super::Pantalla::Inbox)
    }

    /// Escape o «Volver» en el Inbox: lo elegido, la busqueda y, si no hay
    /// nada de eso, atras.
    pub(super) fn atras_del_inbox(&mut self) {
        let i = &mut self.inbox;
        if i.para.is_some() {
            i.para = None;
            i.dejar_de_elegir();
        } else if i.eligiendo {
            i.dejar_de_elegir();
        } else if !i.filtro.busqueda.is_empty() {
            i.filtro.busqueda.clear();
            i.consultar();
            self.caja(&Campo::BuscarInbox).vaciar();
        } else {
            self.pantalla = super::Pantalla::Inicio;
        }
    }

    pub(super) fn buscar_en_inbox(&mut self, texto: &str) {
        self.inbox.filtro.busqueda = texto.to_string();
        self.inbox.scroll = 0.0;
        self.inbox.consultar();
    }

    pub(super) fn elegir_todo_el_inbox(&mut self) {
        let i = &mut self.inbox;
        i.eligiendo = true;
        i.elegidos.alternar_lo_visible(&i.indice, &i.resultado);
    }

    pub(super) fn hacer_inbox(&mut self, a: AccionDeInbox, textos: &Catalogo) {
        use super::tecla_pulsada_ahora;
        match a {
            AccionDeInbox::Vista(v) => {
                self.inbox.filtro.vista = v;
                self.inbox.galeria = None;
                self.inbox.scroll = 0.0;
                self.inbox.consultar();
            }
            AccionDeInbox::Chat(c) => {
                self.inbox.filtro.chat = c;
                self.inbox.scroll = 0.0;
                self.inbox.consultar();
            }
            AccionDeInbox::Orden(recientes) => {
                self.inbox.filtro.recientes_primero = recientes;
                self.inbox.scroll = 0.0;
                self.inbox.consultar();
            }
            AccionDeInbox::Galeria(si) => {
                self.inbox.galeria = Some(si);
                self.inbox.scroll = 0.0;
            }
            AccionDeInbox::CerrarBusqueda => {
                self.caja(&Campo::BuscarInbox).vaciar();
                self.foco_campo = None;
                self.buscar_en_inbox("");
            }
            AccionDeInbox::Casilla(uid) => self.elegir_del_inbox(uid),
            AccionDeInbox::Pulsar(uid) => {
                if self.inbox.eligiendo || tecla_pulsada_ahora(0x11) || tecla_pulsada_ahora(0x10) {
                    self.elegir_del_inbox(uid);
                } else {
                    self.abrir_del_inbox(&uid, textos);
                }
            }
            AccionDeInbox::Eligiendo(si) => {
                self.inbox.dejar_de_elegir();
                self.inbox.eligiendo = si;
            }
            AccionDeInbox::Todo => self.elegir_todo_el_inbox(),
            AccionDeInbox::Anadir(uno) => {
                let l = match uno {
                    Some(uid) => self
                        .inbox
                        .indice
                        .con_uid(&uid)
                        .cloned()
                        .into_iter()
                        .collect(),
                    None => self.inbox.lo_elegido(),
                };
                self.anadir_a_una_base(&l);
            }
            AccionDeInbox::VerEnElChat(uid) => {
                if let Some(e) = self.inbox.indice.con_uid(&uid) {
                    self.pedido = Some(PedidoAVentana::VerEnElChat {
                        chat: self.inbox.indice.origen(e).chat.clone(),
                        uid,
                    });
                }
            }
            AccionDeInbox::Confirmar => self.confirmar_lo_elegido(textos),
        }
    }

    fn elegir_del_inbox(&mut self, uid: String) {
        let i = &mut self.inbox;
        i.eligiendo = true;
        match i
            .ultimo
            .clone()
            .filter(|_| super::tecla_pulsada_ahora(0x10))
        {
            Some(desde) => i.elegidos.hasta(&i.indice, &i.resultado, &desde, &uid),
            None => i.elegidos.alternar(&uid),
        }
        i.ultimo = Some(uid);
        if i.elegidos.0.is_empty() && i.para.is_none() {
            i.eligiendo = false;
        }
    }

    /// El menu del boton derecho sobre un elemento.
    fn menu_de_elemento(&self, tx: &Catalogo, e: &Elemento) -> Vec<OpcionDeMenu> {
        let mut l = Vec::new();
        let mut poner = |clave: &str, a: AccionDeInbox| {
            l.push(OpcionDeMenu {
                texto: tx.t(clave),
                marcada: false,
                accion: hacer(a),
            })
        };
        if self.inbox.para.is_none() {
            poner("mesa-b-ver-archivo", AccionDeInbox::Pulsar(e.uid.clone()));
            poner(
                "mesa-inbox-anadir-a-base",
                AccionDeInbox::Anadir(Some(e.uid.clone())),
            );
        }
        if !self.inbox.indice.origen(e).es_base {
            poner(
                "mesa-inbox-ver-en-chat",
                AccionDeInbox::VerEnElChat(e.uid.clone()),
            );
        }
        if !self.inbox.eligiendo {
            poner(
                "mesa-inbox-elegir-varios",
                AccionDeInbox::Casilla(e.uid.clone()),
            );
        }
        l
    }

    fn menu_de_chats(&self, tx: &Catalogo) -> Vec<OpcionDeMenu> {
        let i = &self.inbox;
        let mut l = vec![OpcionDeMenu {
            texto: tx.t("mesa-inbox-chat-todos"),
            marcada: i.filtro.chat.is_none(),
            accion: hacer(AccionDeInbox::Chat(None)),
        }];
        l.extend(i.indice.origenes.iter().map(|o| OpcionDeMenu {
            texto: nombre_de_origen(tx, &o.nombre, o.es_base),
            marcada: i.filtro.chat.as_ref() == Some(&o.chat),
            accion: hacer(AccionDeInbox::Chat(Some(o.chat.clone()))),
        }));
        l
    }

    // ─────────────────────────────── Pintar ───────────────────────────────

    pub(super) fn pintar_inbox(&self, pz: &Pz, r: RectF) {
        let e = pz.e;
        let i = &self.inbox;
        let margen = 24.0 * e;
        let x = r.x + margen;
        let ancho = (r.ancho - 2.0 * margen).max(0.0);
        let alto_cabeza = 146.0 * e;
        let alto_pie = if i.eligiendo { 60.0 * e } else { 0.0 };
        let cuerpo = RectF {
            x: r.x,
            y: r.y + alto_cabeza,
            ancho: r.ancho,
            alto: (r.alto - alto_cabeza - alto_pie).max(0.0),
        };
        // El cuerpo antes que la cabecera: lo que asoma por arriba queda
        // tapado, y sus zonas tambien.
        pz.p.con_recorte(cuerpo, |_| self.pintar_elementos(pz, cuerpo, x, ancho));
        let cabeza = RectF {
            alto: alto_cabeza,
            ..r
        };
        pz.p.rellenar(cabeza, pz.t.lista);
        pz.zona(cabeza, Accion::Nada);
        self.pintar_cabeza_del_inbox(pz, r, x, ancho);
        if i.eligiendo {
            self.pintar_pie_del_inbox(
                pz,
                RectF {
                    y: r.y + r.alto - alto_pie,
                    alto: alto_pie,
                    ..r
                },
            );
        }
    }

    fn pintar_cabeza_del_inbox(&self, pz: &Pz, r: RectF, x: f32, ancho: f32) {
        let e = pz.e;
        let tx = pz.tx;
        let i = &self.inbox;
        let volver = RectF {
            x: r.x + 8.0 * e,
            y: r.y + 10.0 * e,
            ancho: 36.0 * e,
            alto: 36.0 * e,
        };
        pz.boton_icono(volver, &mi::ARROW_BACK, Accion::Volver, true);
        let titulo = tx.t(if i.para.is_some() {
            "mesa-selector-titulo"
        } else {
            "mesa-inbox"
        });
        let tx0 = volver.x + volver.ancho + 8.0 * e;
        let w = pz.p.medir_texto(&titulo, 20.0 * e).0;
        pz.p.texto_linea(
            &titulo,
            tx0,
            r.y + 14.0 * e,
            20.0 * e,
            (x + ancho - tx0).max(0.0),
            pz.t.texto,
        );
        let cuantos = plural(tx, "mesa-inbox-de-n-chats", i.indice.chats());
        pz.p.texto_linea(
            &cuantos,
            tx0 + w + 14.0 * e,
            r.y + 21.0 * e,
            12.0 * e,
            (x + ancho - tx0 - w - 14.0 * e).max(0.0),
            pz.t.apagado,
        );
        // Las vistas, con su contador.
        let mut px = x;
        let y = r.y + 54.0 * e;
        for v in VistaDelInbox::TODAS {
            let texto = format!("{} {}", tx.t(clave_de_vista(v)), i.resultado.contador(v));
            let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 26.0 * e;
            if px + w > x + ancho && v != i.filtro.vista {
                continue;
            }
            pz.boton(
                RectF {
                    x: px,
                    y,
                    ancho: w,
                    alto: 32.0 * e,
                },
                None,
                &texto,
                hacer(AccionDeInbox::Vista(v)),
                if v == i.filtro.vista {
                    Estilo::Marcado
                } else {
                    Estilo::Normal
                },
            );
            px += w + 6.0 * e;
        }
        // El buscador, el chat, el orden y como se ve.
        let y = r.y + 98.0 * e;
        let alto = 34.0 * e;
        let mut bx = x + ancho;
        let mut icono = |icono, accion, activo| {
            bx -= alto;
            pz.boton_icono(
                RectF {
                    x: bx,
                    y,
                    ancho: alto,
                    alto,
                },
                icono,
                accion,
                activo,
            );
            bx -= 2.0 * e;
        };
        if i.para.is_none() {
            icono(
                &mi::CHECK_BOX,
                hacer(AccionDeInbox::Eligiendo(!i.eligiendo)),
                true,
            );
            icono(
                &mi::TABLE_CHART,
                Accion::AbrirColeccion(BaseDelSistema::Inbox.id()),
                true,
            );
        }
        let galeria = i.en_galeria();
        icono(
            if galeria { &mi::LIST } else { &mi::GRID_VIEW },
            hacer(AccionDeInbox::Galeria(!galeria)),
            true,
        );
        let mut desplegable = |texto: &str, accion: Accion, puesto: bool| {
            let w = (pz.p.medir_texto(texto, 13.0 * e).0 + 26.0 * e).min(200.0 * e);
            bx -= w + 4.0 * e;
            pz.boton(
                RectF {
                    x: bx,
                    y,
                    ancho: w,
                    alto,
                },
                None,
                texto,
                accion,
                if puesto {
                    Estilo::Marcado
                } else {
                    Estilo::Normal
                },
            );
        };
        let recientes = i.filtro.recientes_primero;
        desplegable(
            &tx.t(if recientes {
                "mesa-inbox-recientes"
            } else {
                "mesa-inbox-antiguos"
            }),
            hacer(AccionDeInbox::Orden(!recientes)),
            false,
        );
        let chat = i
            .filtro
            .chat
            .as_ref()
            .and_then(|c| i.indice.origenes.iter().find(|o| &o.chat == c));
        desplegable(
            &chat.map_or_else(
                || tx.t("mesa-inbox-chat-todos"),
                |o| nombre_de_origen(tx, &o.nombre, o.es_base),
            ),
            Accion::Menu(self.menu_de_chats(tx)),
            chat.is_some(),
        );
        self.campo_buscar(
            pz,
            RectF {
                x,
                y,
                ancho: (bx - x - 8.0 * e).max(0.0),
                alto,
            },
            Campo::BuscarInbox,
            "mesa-inbox-buscar",
            hacer(AccionDeInbox::CerrarBusqueda),
        );
    }

    /// La barra de abajo al elegir: cuantos, todo, anadir y cancelar.
    fn pintar_pie_del_inbox(&self, pz: &Pz, r: RectF) {
        let e = pz.e;
        let tx = pz.tx;
        let i = &self.inbox;
        pz.p.rellenar(r, pz.t.lista);
        pz.zona(r, Accion::Nada);
        pz.p.linea(
            (r.x, r.y + 0.5),
            (r.x + r.ancho, r.y + 0.5),
            1.0,
            pz.t.separador,
        );
        let k = i.elegidos.0.len();
        let alto = 36.0 * e;
        let y = r.y + (r.alto - alto) / 2.0;
        let texto = if i.para.is_some() {
            plural(tx, "mesa-anadir-n", k)
        } else {
            tx.t("mesa-inbox-anadir-a-base")
        };
        let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 48.0 * e;
        let mut bx = r.x + r.ancho - 24.0 * e - w;
        let accion = if k == 0 {
            Accion::Nada
        } else if i.para.is_some() {
            hacer(AccionDeInbox::Confirmar)
        } else {
            hacer(AccionDeInbox::Anadir(None))
        };
        pz.boton(
            RectF {
                x: bx,
                y,
                ancho: w,
                alto,
            },
            Some(&mi::ADD),
            &texto,
            accion,
            if k == 0 {
                Estilo::Normal
            } else {
                Estilo::Primario
            },
        );
        for (clave, a) in [
            ("mesa-inbox-elegir-todo", hacer(AccionDeInbox::Todo)),
            ("mesa-inbox-salir-eleccion", Accion::Volver),
        ] {
            let texto = tx.t(clave);
            let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 26.0 * e;
            bx -= w + 6.0 * e;
            if bx < r.x + 130.0 * e {
                break;
            }
            pz.boton(
                RectF {
                    x: bx,
                    y,
                    ancho: w,
                    alto,
                },
                None,
                &texto,
                a,
                Estilo::Plano,
            );
        }
        pz.texto_centrado(
            &plural(tx, "mesa-inbox-n-elegidos", k),
            r.x + 24.0 * e,
            r,
            14.0 * e,
            (bx - r.x - 32.0 * e).max(0.0),
            pz.t.texto,
        );
    }

    fn pintar_elementos(&self, pz: &Pz, caja: RectF, x: f32, ancho: f32) {
        let e = pz.e;
        let tx = pz.tx;
        let i = &self.inbox;
        let mut y = caja.y + 4.0 * e - i.scroll;
        if i.filtro.vista == VistaDelInbox::SinClasificar {
            pz.p.texto_linea(
                &tx.t("mesa-inbox-sin-clasificar-ayuda"),
                x,
                y + 4.0 * e,
                12.0 * e,
                ancho,
                pz.t.apagado,
            );
            y += 26.0 * e;
        }
        if i.resultado.indices.is_empty() {
            let texto = tx.t(if i.indice.tamano() == 0 {
                "mesa-inbox-vacio"
            } else {
                "mesa-inbox-nada"
            });
            pz.p.texto_ajustado(&texto, x, y + 20.0 * e, 14.0 * e, ancho, pz.t.apagado);
            self.tope.set(0.0);
            return;
        }
        let galeria = i.en_galeria();
        let hueco = 10.0 * e;
        let columnas = if galeria {
            columnas_de(ancho, 150.0 * e, hueco)
        } else {
            1
        };
        let lado = (ancho - (columnas as f32 - 1.0) * hueco) / columnas as f32;
        let hoy = super::ahora_local().fecha;
        let f = self.fechas();
        for p in i.piezas(columnas, hoy).iter() {
            let alto = match p {
                Pieza::Cabecera(..) => 34.0 * e,
                Pieza::Elementos(_) if galeria => lado + 26.0 * e + hueco,
                Pieza::Elementos(_) => ALTO_FILA * e,
            };
            let visible = y + alto >= caja.y && y <= caja.y + caja.alto;
            if visible {
                match p {
                    Pieza::Cabecera(dia, cuantos) => {
                        let nombre = match dia {
                            DiaDelInbox::Hoy => tx.t("mesa-inbox-hoy"),
                            DiaDelInbox::Ayer => tx.t("mesa-inbox-ayer"),
                            DiaDelInbox::Fecha(d) if d.anio == hoy.anio => f.dia_y_mes(d),
                            DiaDelInbox::Fecha(d) => f.dia(d, FormatoFecha::Corta, &hoy),
                        };
                        pz.seccion(
                            &con(tx, "mesa-inbox-dia-n", &[t(&nombre), n(*cuantos)]),
                            x,
                            y + 10.0 * e,
                            ancho,
                        );
                    }
                    Pieza::Elementos(l) => {
                        for (k, ix) in l.iter().enumerate() {
                            let el = &i.indice.elementos[*ix];
                            if galeria {
                                let r = RectF {
                                    x: x + k as f32 * (lado + hueco),
                                    y,
                                    ancho: lado,
                                    alto: lado + 26.0 * e,
                                };
                                self.pintar_en_galeria(pz, r, el);
                            } else {
                                let r = RectF { x, y, ancho, alto };
                                self.pintar_en_lista(pz, r, el, &f);
                            }
                        }
                    }
                }
            }
            y += alto;
        }
        let total = y + i.scroll - caja.y + 16.0 * e;
        self.tope.set((total - caja.alto).max(0.0));
    }

    fn zonas_del_elemento(&self, pz: &Pz, r: RectF, casilla: RectF, el: &Elemento) {
        pz.zona(r, hacer(AccionDeInbox::Pulsar(el.uid.clone())));
        pz.zona_derecha(r, || Accion::Menu(self.menu_de_elemento(pz.tx, el)));
        let elegido = self.inbox.elegidos.tiene(&el.uid);
        if self.inbox.eligiendo || pz.sobre(r) {
            pz.p.icono(
                if elegido {
                    &mi::CHECK_BOX
                } else {
                    &mi::CHECK_BOX_OUTLINE_BLANK
                },
                casilla,
                if elegido { pz.t.enviar } else { pz.t.apagado },
            );
            pz.casilla(
                casilla,
                &pz.tx.t("col-elegir"),
                elegido,
                hacer(AccionDeInbox::Casilla(el.uid.clone())),
            );
        }
    }

    fn pintar_en_lista(&self, pz: &Pz, r: RectF, el: &Elemento, f: &Formateador) {
        let e = pz.e;
        let v = self.ver_elemento(el);
        if self.inbox.elegidos.tiene(&el.uid) {
            pz.p.rellenar_redondeado(r, 10.0 * e, con_alfa(pz.t.enviar, 0.14));
        } else if pz.sobre(r) {
            pz.p.rellenar_redondeado(r, 10.0 * e, pz.t.fila_sobre);
        }
        let casilla = RectF {
            x: r.x + 4.0 * e,
            y: r.y + (r.alto - 20.0 * e) / 2.0,
            ancho: 20.0 * e,
            alto: 20.0 * e,
        };
        let mini = RectF {
            x: r.x + 32.0 * e,
            y: r.y + 7.0 * e,
            ancho: 46.0 * e,
            alto: 46.0 * e,
        };
        archivos::miniatura(pz, mini, &v);
        let (_, h) = super::zona_del_aparato().local(el.cuando.div_euclid(1000));
        let hora = f.hora(&h);
        let w_hora = pz.p.medir_texto(&hora, 12.0 * e).0;
        pz.texto_centrado(
            &hora,
            r.x + r.ancho - w_hora - 10.0 * e,
            r,
            12.0 * e,
            w_hora + 2.0,
            pz.t.apagado,
        );
        let x = mini.x + mini.ancho + 12.0 * e;
        let ancho = (r.x + r.ancho - w_hora - 24.0 * e - x).max(0.0);
        pz.p.texto_linea(&v.nombre, x, r.y + 10.0 * e, 14.0 * e, ancho, pz.t.texto);
        let o = self.inbox.indice.origen(el);
        let de = nombre_de_origen(pz.tx, &o.nombre, o.es_base);
        let w = pz.p.medir_texto(&de, 11.0 * e).0.min(ancho * 0.7);
        let chapa = RectF {
            x,
            y: r.y + 32.0 * e,
            ancho: w + 14.0 * e,
            alto: 19.0 * e,
        };
        pz.p.rellenar_redondeado(chapa, chapa.alto / 2.0, con_alfa(pz.t.enviar, 0.12));
        pz.texto_centrado(&de, x + 7.0 * e, chapa, 11.0 * e, w + 1.0, pz.t.texto);
        let mut detalle = pz.tx.t(archivos::clave_de_tipo(el.tipo));
        if el.duracion_ms > 0 && !el.nombre.trim().is_empty() {
            detalle = format!("{detalle} · {}", archivos::duracion(el.duracion_ms));
        }
        let dx = chapa.x + chapa.ancho + 8.0 * e;
        pz.texto_centrado(
            &detalle,
            dx,
            chapa,
            11.0 * e,
            (x + ancho - dx).max(0.0),
            pz.t.apagado,
        );
        self.zonas_del_elemento(pz, r, casilla, el);
    }

    fn pintar_en_galeria(&self, pz: &Pz, r: RectF, el: &Elemento) {
        let e = pz.e;
        let v = self.ver_elemento(el);
        let foto = RectF { alto: r.ancho, ..r };
        archivos::miniatura(pz, foto, &v);
        if self.inbox.elegidos.tiene(&el.uid) {
            pz.p.trazar_redondeado(foto, 8.0 * e, 3.0 * e, pz.t.enviar);
        } else if pz.sobre(r) {
            pz.p.trazar_redondeado(foto, 8.0 * e, 1.5 * e, pz.t.apagado);
        }
        let mut pie = v.nombre;
        if el.tipo == TipoDelInbox::Video && el.duracion_ms > 0 {
            pie = format!("{} · {pie}", archivos::duracion(el.duracion_ms));
        }
        pz.p.texto_linea(
            &pie,
            r.x + 2.0 * e,
            r.y + r.ancho + 6.0 * e,
            12.0 * e,
            r.ancho - 4.0 * e,
            pz.t.texto,
        );
        let casilla = RectF {
            x: r.x + 8.0 * e,
            y: r.y + 8.0 * e,
            ancho: 22.0 * e,
            alto: 22.0 * e,
        };
        if self.inbox.eligiendo || pz.sobre(r) {
            pz.p.rellenar_redondeado(casilla, 5.0 * e, pz.t.lista);
        }
        self.zonas_del_elemento(pz, r, casilla, el);
    }
}

/// El alto de una fila de la lista (escala 100).
const ALTO_FILA: f32 = 60.0;

/// Cuantas columnas de al menos `minimo` caben en `ancho`.
pub(super) fn columnas_de(ancho: f32, minimo: f32, hueco: f32) -> usize {
    (((ancho + hueco) / (minimo + hueco)).floor() as usize).max(1)
}

/// «Chat: Obra norte» o «Base: Clientes».
pub(super) fn nombre_de_origen(tx: &Catalogo, nombre: &str, es_base: bool) -> String {
    let nombre = if nombre.trim().is_empty() {
        tx.t(if es_base {
            "col-sin-nombre"
        } else {
            "mesa-inbox-chat-sin-nombre"
        })
    } else {
        nombre.to_string()
    };
    con(
        tx,
        if es_base {
            "mesa-inbox-base-x"
        } else {
            "mesa-inbox-chat-x"
        },
        &[t(&nombre)],
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_columnas_de_la_rejilla_caben() {
        assert_eq!(columnas_de(100.0, 150.0, 10.0), 1);
        assert_eq!(columnas_de(310.0, 150.0, 10.0), 2);
        assert_eq!(columnas_de(309.0, 150.0, 10.0), 1);
    }

    #[test]
    fn fotos_se_ve_en_galeria_salvo_que_se_diga_otra_cosa() {
        let mut i = EstadoInbox::default();
        assert!(!i.en_galeria());
        i.filtro.vista = VistaDelInbox::Fotos;
        assert!(i.en_galeria());
        i.galeria = Some(false);
        assert!(!i.en_galeria());
    }

    /// Los dos fallos del Inbox de Android 0.288.0 (`EstadoDelInboxTest`):
    /// alli la consulta va en segundo plano y lo pintado podia ser de otro
    /// filtro o de otro indice. Aqui se rehace en el mismo paso; que siga asi.
    #[test]
    fn elegir_todo_y_borrar_un_archivo_miran_siempre_lo_que_se_ve() {
        use pindesk_bases::sistema::{ChatDelSistema, FotoDelSistema, MensajeDelSistema};
        let tx = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let foto = |uids: std::ops::Range<usize>| FotoDelSistema {
            chats: vec![ChatDelSistema::nuevo("obra", "Obra Norte", 1, 1)],
            mensajes: uids
                .map(|n| {
                    let id = format!("U{n}");
                    let clase = if n % 2 == 0 { "imagen" } else { "archivo" };
                    MensajeDelSistema {
                        nombre: format!("Elemento {n}"),
                        cuando: 1_700_000_000_000 - n as i64 * 60_000,
                        ..MensajeDelSistema::nuevo(&id, Some(&id), "obra", clase, "")
                    }
                })
                .collect(),
            ..Default::default()
        };
        let datos = Rc::new(RefCell::new(foto(0..10)));
        let mut m = Mesa::default();
        let de = datos.clone();
        m.leer_indice = Some(Box::new(move |bases| Indice::de(&de.borrow(), bases)));
        m.pantalla = super::super::Pantalla::Inbox;
        m.abrir_inbox(None);
        let hoy = super::super::ahora_local().fecha;
        let pintados = |m: &Mesa| -> Vec<String> {
            m.inbox
                .piezas(1, hoy)
                .iter()
                .flat_map(|p| match p {
                    Pieza::Elementos(l) => l.clone(),
                    Pieza::Cabecera(..) => Vec::new(),
                })
                .map(|i| m.inbox.indice.elementos[i].uid.clone())
                .collect()
        };
        assert_eq!(pintados(&m).len(), 10);
        // Nada mas pasar a «Fotos», solo las fotos.
        m.hacer_inbox(AccionDeInbox::Vista(VistaDelInbox::Fotos), &tx);
        m.elegir_todo_el_inbox();
        assert_eq!(m.inbox.elegidos.0, ["U0", "U2", "U4", "U6", "U8"]);
        // Se borra el primero con el Inbox en lista: lo pintado y lo elegido
        // son de los que quedan.
        m.hacer_inbox(AccionDeInbox::Vista(VistaDelInbox::Todo), &tx);
        assert_eq!(pintados(&m).len(), 10);
        *datos.borrow_mut() = foto(1..10);
        m.recalcular_inbox();
        assert_eq!(pintados(&m).first().map(String::as_str), Some("U1"));
        assert_eq!(pintados(&m).len(), 9);
        assert_eq!(m.inbox.elegidos.0, ["U2", "U4", "U6", "U8"]);
    }
}
