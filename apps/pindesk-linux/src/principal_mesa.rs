//! **Mesa**, la tercera parte del interruptor de la barra (Chat · Mesa ·
//! Funciones), como en Windows 0.25.26 (`ventana_chat/mesa.rs`, Android
//! PT5): las paginas y las colecciones.
//!
//! - **El inicio**: el buscador, el aviso de vista previa, «Seguir donde lo
//!   dejaste», las colecciones y las paginas (los chats), con las
//!   colecciones de cada chat dentro.
//! - **La pantalla de una coleccion**: la cabecera con volver, las pestanas
//!   de sus vistas, buscar, deshacer, rehacer y «+ Nueva», y sus filas.
//!   Doble clic en una fila (o «+ Nueva») escribe su titulo ahi mismo;
//!   Supr la borra, con «Deshacer» en el aviso de abajo.
//!
//! Toda la logica es la de Windows y Android: `pindesk_bases::interfaz`
//! (`EstadoDeBase`), con su motor de consultas y su formateador. Como en
//! Windows, **los datos viven en memoria** (`RepositorioDeBasesFalso`)
//! hasta que llegue el almacen de verdad: se pierden al cerrar, y Mesa lo
//! dice. Lo que Windows tiene y aqui no todavia: las hojas «Ver» (filtros,
//! orden, agrupar, propiedades) y la seleccion de varias filas.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use pindesk_bases::consultas::MotorDeConsultasSencillo;
use pindesk_bases::fecha::{Dia, Hora};
use pindesk_bases::formulas::Ahora;
use pindesk_bases::interfaz::{Accion as Hecha, EstadoDeBase, RepoCompartido};
use pindesk_bases::modelo::{IdBase, IdFila, IdVista, Valor};
use pindesk_bases::repositorio::RepositorioDeBasesFalso;
use pindesk_bases::servicios::{CambioEsquema, Operacion, ResumenBase};
use pindesk_proyecto::almacen::Ficha;
use pindesk_render::icono::{Icono, material as mi};
use pindesk_render::{Color, Pintor, RectF};

use super::Colores;
use crate::ui::{self, Tecla, caja, rgb};

const DOBLE_CLIC: Duration = Duration::from_millis(450);
const AVISO: Duration = Duration::from_secs(6);
const RECIENTES: usize = 6;
const FILA: f32 = 48.0;
const ANCHO_MAX: f32 = 820.0;

/// Lo que hace cada zona pulsable de Mesa.
#[derive(Debug, Clone, PartialEq)]
enum Accion {
    Buscar,
    CerrarBusqueda,
    CrearColeccion(Option<String>),
    AbrirColeccion(IdBase),
    AbrirPagina(String),
    Volver,
    ElegirVista(IdVista),
    BuscarEnColeccion,
    CerrarBusquedaColeccion,
    Deshacer,
    Rehacer,
    NuevaFila,
    Fila(IdFila),
    DeshacerAviso,
}

/// Lo que pide Mesa a la ventana.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Salida {
    Nada,
    Repintar,
    /// Abrir ese chat (una pagina): la ventana vuelve al chat.
    AbrirChat(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Campo {
    Buscar,
    BuscarColeccion,
    Titulo,
}

struct Coleccion {
    estado: EstadoDeBase,
    buscando: bool,
    scroll: f32,
    enfocada: Option<IdFila>,
    ultimo_clic: Option<(IdFila, Instant)>,
    /// La fila cuyo titulo se esta escribiendo, y lo escrito.
    editando: Option<(IdFila, String)>,
}

pub(super) struct Mesa {
    repo: Rc<RefCell<RepositorioDeBasesFalso>>,
    coleccion: Option<Coleccion>,
    buscar: String,
    buscar_coleccion: String,
    foco: Option<Campo>,
    recientes: Vec<IdBase>,
    zonas: Vec<(RectF, Accion)>,
    raton: (f32, f32),
    scroll: f32,
    tope: f32,
    aviso: Option<(String, bool, Instant)>,
}

fn reloj_ms() -> i64 {
    pindesk_sistema::entorno::ahora_utc_ms()
}

/// «Ahora» para las fechas relativas, con la zona local.
fn ahora_local() -> Ahora {
    let desfase = pindesk_sistema::entorno::desfase_local_ms();
    let local = reloj_ms() + desfase;
    let min = desfase / 60_000;
    let ms = local.rem_euclid(86_400_000);
    let hora = Hora::nueva(
        (ms / 3_600_000) as u32,
        (ms / 60_000 % 60) as u32,
        (ms / 1000 % 60) as u32,
    )
    .unwrap_or(Hora::hm(0, 0));
    let signo = if min < 0 { '-' } else { '+' };
    Ahora {
        fecha: Dia::de_ordinal(local.div_euclid(86_400_000)),
        hora,
        zona: format!("{signo}{:02}:{:02}", min.abs() / 60, min.abs() % 60),
    }
}

fn sin_acentos(s: &str) -> String {
    pindesk_bases::conversion::sin_acentos(s.trim()).to_lowercase()
}

fn filas_en(n: usize) -> String {
    match n {
        1 => "1 fila".into(),
        n => format!("{n} filas"),
    }
}

impl Default for Mesa {
    fn default() -> Self {
        let repo = RepositorioDeBasesFalso::new(
            ["ap:LINUX".to_string()].into(),
            "LINUX",
            Box::new(reloj_ms),
            reloj_ms() as u64,
        );
        Mesa {
            repo: Rc::new(RefCell::new(repo)),
            coleccion: None,
            buscar: String::new(),
            buscar_coleccion: String::new(),
            foco: None,
            recientes: Vec::new(),
            zonas: Vec::new(),
            raton: (-1.0, -1.0),
            scroll: 0.0,
            tope: 0.0,
            aviso: None,
        }
    }
}

impl Mesa {
    fn colecciones(&self) -> Vec<ResumenBase> {
        self.repo.borrow().bases()
    }

    fn filtradas(&self) -> Vec<ResumenBase> {
        let aguja = sin_acentos(&self.buscar);
        self.colecciones()
            .into_iter()
            .filter(|b| aguja.is_empty() || sin_acentos(&b.nombre).contains(&aguja))
            .collect()
    }

    fn abrir_coleccion(&mut self, id: &IdBase) {
        let repo: RepoCompartido = self.repo.clone();
        let formateador =
            pindesk_store::textos_formato::formateador_para(pindesk_store::Idioma::Espanol);
        let mut estado = EstadoDeBase::new(id.clone(), repo, Box::new(ahora_local))
            .con_yo(self.repo.borrow().yo.clone())
            .con_formateador(formateador.clone())
            .con_motor(Box::new(MotorDeConsultasSencillo::new(formateador)));
        estado.recargar();
        self.recientes.retain(|r| r != id);
        self.recientes.insert(0, id.clone());
        self.recientes.truncate(RECIENTES);
        self.buscar_coleccion.clear();
        self.foco = None;
        self.coleccion = Some(Coleccion {
            estado,
            buscando: false,
            scroll: 0.0,
            enfocada: None,
            ultimo_clic: None,
            editando: None,
        });
    }

    /// **Una coleccion nueva** con los nombres de serie (como
    /// `ponerNombresDeSerie`), y abierta.
    fn crear_coleccion(&mut self, chat: Option<String>) -> IdBase {
        let dentro = chat.map(|c| IdFila::new(format!("chat:{c}")));
        let id = self
            .repo
            .borrow_mut()
            .crear_base("Colección sin título", dentro, None);
        {
            let mut r = self.repo.borrow_mut();
            if let Some(b) = r.base(&id).cloned() {
                if let Some(mut p) = b.titulo().cloned().filter(|p| p.nombre.trim().is_empty()) {
                    p.nombre = "Nombre".into();
                    let _ = r.aplicar(&Operacion::EditarEsquema {
                        base: id.clone(),
                        cambio: CambioEsquema::PonerPropiedad(Box::new(p)),
                    });
                }
                if let Some(mut v) = b
                    .vistas_vivas()
                    .first()
                    .map(|v| (*v).clone())
                    .filter(|v| v.nombre.trim().is_empty())
                {
                    v.nombre = "Todos".into();
                    let _ = r.aplicar(&Operacion::EditarVista {
                        base: id.clone(),
                        id: v.id.clone(),
                        vista: Some(Box::new(v)),
                    });
                }
            }
            let _ = r.tomar_cambios();
        }
        self.abrir_coleccion(&id);
        id
    }

    /// Tras escribir: el error o lo hecho, al aviso de abajo.
    fn despues(&mut self) {
        let _ = self.repo.borrow_mut().tomar_cambios();
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        if let Some(e) = c.estado.error().cloned() {
            c.estado.olvidar_error();
            self.aviso = Some((format!("No se pudo: {e:?}"), false, Instant::now()));
        } else if let Some(h) = c.estado.hecho() {
            c.estado.olvidar_hecho();
            let que = match h.accion {
                Hecha::Borradas => "Borradas",
                Hecha::Duplicadas => "Duplicadas",
                Hecha::Editadas => "Editadas",
                Hecha::VistaBorrada => "Vista borrada",
                Hecha::Convertida => "Tipo cambiado",
            };
            let texto = match h.accion {
                Hecha::VistaBorrada | Hecha::Convertida => que.to_string(),
                _ => format!("{que}: {}", h.n),
            };
            self.aviso = Some((texto, true, Instant::now()));
        }
    }

    /// Guarda el titulo que se estaba escribiendo.
    fn guardar_titulo(&mut self) {
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        let Some((fila, texto)) = c.editando.take() else {
            return;
        };
        self.foco = None;
        let Some(prop) = c
            .estado
            .base()
            .and_then(|b| b.titulo())
            .map(|p| p.id.clone())
        else {
            return;
        };
        let texto = texto.trim().to_string();
        let v = if texto.is_empty() {
            None
        } else {
            Some(Valor::Texto(texto))
        };
        c.estado.poner_valor(&fila, &prop, v);
        self.despues();
    }

    fn titulo_de(&self, f: &IdFila) -> String {
        let Some(c) = &self.coleccion else {
            return String::new();
        };
        let Some(prop) = c.estado.base().and_then(|b| b.titulo()) else {
            return String::new();
        };
        match c
            .estado
            .filas()
            .fila(f)
            .and_then(|f| f.valores.get(&prop.id))
        {
            Some(Valor::Texto(t)) => t.clone(),
            _ => String::new(),
        }
    }

    fn editar(&mut self, f: IdFila) {
        let t = self.titulo_de(&f);
        if let Some(c) = self.coleccion.as_mut() {
            c.enfocada = Some(f.clone());
            c.editando = Some((f, t));
            self.foco = Some(Campo::Titulo);
        }
    }

    fn hacer(&mut self, a: Accion) -> Salida {
        match a {
            Accion::Buscar => self.foco = Some(Campo::Buscar),
            Accion::CerrarBusqueda => {
                self.buscar.clear();
                self.foco = None;
            }
            Accion::CrearColeccion(chat) => {
                self.crear_coleccion(chat);
            }
            Accion::AbrirColeccion(id) => self.abrir_coleccion(&id),
            Accion::AbrirPagina(id) => return Salida::AbrirChat(id),
            Accion::Volver => {
                self.guardar_titulo();
                self.coleccion = None;
                self.foco = None;
            }
            Accion::ElegirVista(v) => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.estado.elegir_vista(&v);
                    c.scroll = 0.0;
                }
            }
            Accion::BuscarEnColeccion => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.buscando = true;
                }
                self.foco = Some(Campo::BuscarColeccion);
            }
            Accion::CerrarBusquedaColeccion => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.buscando = false;
                    c.estado.buscar(None);
                }
                self.buscar_coleccion.clear();
                self.foco = None;
            }
            Accion::Deshacer | Accion::DeshacerAviso => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.estado.deshacer();
                }
                self.aviso = None;
                self.despues();
            }
            Accion::Rehacer => {
                if let Some(c) = self.coleccion.as_mut() {
                    c.estado.rehacer();
                }
                self.aviso = None;
                self.despues();
            }
            Accion::NuevaFila => {
                self.guardar_titulo();
                let f = self
                    .coleccion
                    .as_mut()
                    .and_then(|c| c.estado.crear_fila(BTreeMap::new()));
                self.despues();
                if let Some(f) = f {
                    self.editar(f);
                }
            }
            Accion::Fila(f) => {
                let ahora = Instant::now();
                let ya = self
                    .coleccion
                    .as_ref()
                    .and_then(|c| c.editando.as_ref())
                    .is_some_and(|(e, _)| *e == f);
                if ya {
                    return Salida::Nada;
                }
                self.guardar_titulo();
                let Some(c) = self.coleccion.as_mut() else {
                    return Salida::Nada;
                };
                let doble = c
                    .ultimo_clic
                    .as_ref()
                    .is_some_and(|(g, t)| *g == f && ahora.duration_since(*t) < DOBLE_CLIC);
                c.ultimo_clic = Some((f.clone(), ahora));
                c.enfocada = Some(f.clone());
                if doble {
                    c.ultimo_clic = None;
                    self.editar(f);
                }
            }
        }
        Salida::Repintar
    }

    // ─────────────────────────────── Entrada ───────────────────────────────

    pub(super) fn raton(&mut self, x: f32, y: f32) -> bool {
        let antes = self.zona_en(self.raton.0, self.raton.1);
        self.raton = (x, y);
        antes != self.zona_en(x, y)
    }

    fn zona_en(&self, x: f32, y: f32) -> Option<usize> {
        self.zonas
            .iter()
            .rposition(|(r, _)| x >= r.x && x < r.x + r.ancho && y >= r.y && y < r.y + r.alto)
    }

    fn sobre(&self, r: RectF) -> bool {
        let (x, y) = self.raton;
        x >= r.x && x < r.x + r.ancho && y >= r.y && y < r.y + r.alto
    }

    pub(super) fn pulsar(&mut self, x: f32, y: f32) -> Salida {
        match self.zona_en(x, y).map(|i| self.zonas[i].1.clone()) {
            Some(a) => self.hacer(a),
            None => {
                self.guardar_titulo();
                if self.foco.is_some() {
                    self.foco = None;
                    return Salida::Repintar;
                }
                Salida::Nada
            }
        }
    }

    pub(super) fn rueda(&mut self, pasos: f32) -> bool {
        let tope = self.tope;
        let s = match self.coleccion.as_mut() {
            Some(c) => &mut c.scroll,
            None => &mut self.scroll,
        };
        let nuevo = (*s - pasos * 60.0).clamp(0.0, tope);
        let cambio = nuevo != *s;
        *s = nuevo;
        cambio
    }

    /// Las teclas con Mesa delante. `None`: no es de Mesa.
    pub(super) fn tecla(&mut self, t: &Tecla, ctrl: bool) -> Option<Salida> {
        if ctrl {
            return match t {
                Tecla::Texto(s) if s.eq_ignore_ascii_case("z") && self.coleccion.is_some() => {
                    Some(self.hacer(Accion::Deshacer))
                }
                Tecla::Texto(s) if s.eq_ignore_ascii_case("y") && self.coleccion.is_some() => {
                    Some(self.hacer(Accion::Rehacer))
                }
                Tecla::Texto(s) if s.eq_ignore_ascii_case("f") => {
                    Some(self.hacer(if self.coleccion.is_some() {
                        Accion::BuscarEnColeccion
                    } else {
                        Accion::Buscar
                    }))
                }
                Tecla::Texto(s) if s.eq_ignore_ascii_case("n") && self.coleccion.is_some() => {
                    Some(self.hacer(Accion::NuevaFila))
                }
                _ => None,
            };
        }
        if let Some(campo) = self.foco {
            return Some(self.escribir(campo, t));
        }
        match t {
            Tecla::Esc if self.coleccion.is_some() => Some(self.hacer(Accion::Volver)),
            Tecla::Supr => {
                let c = self.coleccion.as_mut()?;
                let f = c.enfocada.take()?;
                c.estado.empezar_seleccion(Some(&f));
                c.estado.borrar_seleccion();
                c.estado.cancelar_seleccion();
                self.despues();
                Some(Salida::Repintar)
            }
            Tecla::Intro => {
                let f = self.coleccion.as_ref()?.enfocada.clone()?;
                self.editar(f);
                Some(Salida::Repintar)
            }
            Tecla::Texto(s) if self.coleccion.is_none() && !s.trim().is_empty() => {
                // Escribir sin campo busca, como en el chat.
                self.foco = Some(Campo::Buscar);
                Some(self.escribir(Campo::Buscar, t))
            }
            _ => None,
        }
    }

    fn escribir(&mut self, campo: Campo, t: &Tecla) -> Salida {
        let texto: &mut String = match campo {
            Campo::Buscar => &mut self.buscar,
            Campo::BuscarColeccion => &mut self.buscar_coleccion,
            Campo::Titulo => match self.coleccion.as_mut().and_then(|c| c.editando.as_mut()) {
                Some((_, t)) => t,
                None => return Salida::Nada,
            },
        };
        match t {
            Tecla::Texto(s) => texto.push_str(s),
            Tecla::Borrar => {
                texto.pop();
            }
            Tecla::Esc => {
                match campo {
                    Campo::Titulo => {
                        if let Some(c) = self.coleccion.as_mut() {
                            c.editando = None;
                        }
                    }
                    Campo::Buscar => self.buscar.clear(),
                    Campo::BuscarColeccion => return self.hacer(Accion::CerrarBusquedaColeccion),
                }
                self.foco = None;
                return Salida::Repintar;
            }
            Tecla::Intro => {
                return match campo {
                    Campo::Titulo => {
                        self.guardar_titulo();
                        Salida::Repintar
                    }
                    Campo::Buscar => match self.filtradas().first() {
                        Some(b) => {
                            let id = b.id.clone();
                            self.abrir_coleccion(&id);
                            Salida::Repintar
                        }
                        None => Salida::Nada,
                    },
                    Campo::BuscarColeccion => {
                        self.foco = None;
                        Salida::Repintar
                    }
                };
            }
            _ => return Salida::Nada,
        }
        match campo {
            Campo::Buscar => self.scroll = 0.0,
            Campo::BuscarColeccion => {
                let b = self.buscar_coleccion.clone();
                if let Some(c) = self.coleccion.as_mut() {
                    c.estado.buscar(Some(&b));
                    c.scroll = 0.0;
                }
            }
            Campo::Titulo => {}
        }
        Salida::Repintar
    }

    // ─────────────────────────────── Pintar ───────────────────────────────

    /// Pinta Mesa en `ancho` x `alto` (debajo de la barra de titulo).
    pub(super) fn pintar(
        &mut self,
        p: &Pintor,
        c: &Colores,
        chats: &[Ficha],
        ancho: f32,
        alto: f32,
    ) {
        self.zonas.clear();
        p.rellenar(caja(0.0, 0.0, ancho, alto), c.lista);
        let w = (ancho - 32.0).min(ANCHO_MAX);
        let x = (ancho - w) / 2.0;
        let fin = alto - super::barra::RESERVA;
        if self.coleccion.is_some() {
            self.pintar_coleccion(p, c, x, w, fin);
        } else {
            self.pintar_inicio(p, c, chats, x, w, fin);
        }
        self.pintar_aviso(p, ancho, fin);
    }

    fn pintar_inicio(
        &mut self,
        p: &Pintor,
        c: &Colores,
        chats: &[Ficha],
        x: f32,
        w: f32,
        fin: f32,
    ) {
        let campo = caja(x, 14.0, w, 38.0);
        let foco = self.foco == Some(Campo::Buscar);
        crate::funciones::campo(p, c, campo, &self.buscar, "Buscar en Mesa", foco);
        self.zonas.push((campo, Accion::Buscar));
        if !self.buscar.is_empty() {
            let r = caja(campo.x + campo.ancho - 34.0, campo.y + 5.0, 28.0, 28.0);
            boton_icono(p, c, r, &mi::CLOSE, self.sobre(r));
            self.zonas.push((r, Accion::CerrarBusqueda));
        }
        let arriba = campo.y + campo.alto + 12.0;
        let colecciones = self.colecciones();
        let filtradas = self.filtradas();
        let scroll = self.scroll;
        let mut y = arriba - scroll;
        p.con_recorte(caja(0.0, arriba, x * 2.0 + w, (fin - arriba).max(0.0)), |p| {
            // El aviso de vista previa, discreto.
            let av = caja(x, y, w, 34.0);
            p.rellenar_redondeado(av, 10.0, con_alfa(rgb(0xF5B000), 0.16));
            p.icono(&mi::INFO, caja(x + 10.0, y + 8.0, 18.0, 18.0), rgb(0xB07A00));
            p.texto_linea(
                "Vista previa: lo que hagas en Mesa aún no se guarda y se pierde al cerrar PinDesk.",
                x + 36.0,
                y + 9.0,
                12.5,
                w - 46.0,
                c.texto,
            );
            y += 34.0 + 18.0;

            if !self.buscar.is_empty() {
                y = titulo(p, c, "Colecciones", x, y);
                if filtradas.is_empty() {
                    p.texto("Ninguna colección con ese nombre.", x, y, 13.0, c.apagado);
                    y += 24.0;
                }
                for b in &filtradas {
                    y = self.fila_coleccion(p, c, b, x, y, w, 0.0);
                }
                return;
            }

            // Seguir donde lo dejaste: las ultimas abiertas, en fichas.
            let vivas: Vec<&ResumenBase> = self
                .recientes
                .iter()
                .filter_map(|id| colecciones.iter().find(|b| &b.id == id))
                .collect();
            if !vivas.is_empty() {
                y = titulo(p, c, "Seguir donde lo dejaste", x, y);
                let mut fx = x;
                for b in vivas {
                    let tw = p.medir_texto(&b.nombre, 13.0).0.min(220.0);
                    let r = caja(fx, y, tw + 44.0, 34.0);
                    if r.x + r.ancho > x + w {
                        break;
                    }
                    p.rellenar_redondeado(r, 17.0, if self.sobre(r) { c.fila_sobre } else { c.buscador });
                    p.icono(&mi::TABLE_CHART, caja(r.x + 10.0, r.y + 8.0, 18.0, 18.0), c.enviar);
                    p.texto_linea(&b.nombre, r.x + 34.0, r.y + 8.0, 13.0, tw, c.texto);
                    self.zonas.push((r, Accion::AbrirColeccion(b.id.clone())));
                    fx += r.ancho + 8.0;
                }
                y += 34.0 + 18.0;
            }

            // Las colecciones, con «+ Nueva coleccion».
            let ty = y;
            y = titulo(p, c, "Colecciones", x, y);
            let nb = caja(x + w - 170.0, ty - 4.0, 170.0, 30.0);
            crate::funciones::boton(p, c, nb, Some(&mi::ADD), "Nueva colección", true, self.sobre(nb));
            self.zonas.push((nb, Accion::CrearColeccion(None)));
            if colecciones.is_empty() {
                y = parrafo(
                    p,
                    "Todavía no hay colecciones. Crea una para ordenar planos, pendientes o entregas en filas con columnas.",
                    x,
                    y,
                    w,
                    c.apagado,
                );
            }
            let sueltas: Vec<&ResumenBase> =
                colecciones.iter().filter(|b| b.dentro_de.is_none()).collect();
            for b in sueltas {
                y = self.fila_coleccion(p, c, b, x, y, w, 0.0);
            }
            y += 14.0;

            // Las paginas: los chats, con sus colecciones dentro.
            y = titulo(p, c, "Páginas", x, y);
            for f in chats {
                let r = caja(x, y, w, 44.0);
                if self.sobre(r) {
                    p.rellenar_redondeado(r, 10.0, c.fila_sobre);
                }
                p.circulo((x + 22.0, y + 22.0), 15.0, rgb(pindesk_ui::foto_del_chat::color_del_chat(&f.codigo_unico())));
                let ini = pindesk_ui::foto_del_chat::iniciales_del_chat(&f.nombre);
                let (iw, ih) = p.medir_texto(&ini, 11.5);
                p.texto(&ini, x + 22.0 - iw / 2.0, y + 22.0 - ih / 2.0, 11.5, Color::BLANCO);
                p.texto_linea(&f.nombre, x + 46.0, y + 13.0, 14.0, w - 120.0, c.texto);
                self.zonas.push((r, Accion::AbrirPagina(f.id.clone())));
                let mas = caja(x + w - 36.0, y + 8.0, 28.0, 28.0);
                if self.sobre(r) {
                    boton_icono(p, c, mas, &mi::ADD, self.sobre(mas));
                    self.zonas.push((mas, Accion::CrearColeccion(Some(f.id.clone()))));
                }
                y += 44.0;
                let dentro = format!("chat:{}", f.id);
                for b in colecciones
                    .iter()
                    .filter(|b| b.dentro_de.as_ref().is_some_and(|d| d.as_str() == dentro))
                {
                    y = self.fila_coleccion(p, c, b, x, y, w, 30.0);
                }
            }
        });
        self.tope = (y + scroll - arriba - (fin - arriba) + 40.0).max(0.0);
    }

    #[allow(clippy::too_many_arguments)]
    fn fila_coleccion(
        &mut self,
        p: &Pintor,
        c: &Colores,
        b: &ResumenBase,
        x: f32,
        y: f32,
        w: f32,
        sangria: f32,
    ) -> f32 {
        let r = caja(x + sangria, y, w - sangria, 42.0);
        if self.sobre(r) {
            p.rellenar_redondeado(r, 10.0, c.fila_sobre);
        }
        p.rellenar_redondeado(
            caja(r.x + 8.0, y + 7.0, 28.0, 28.0),
            8.0,
            con_alfa(c.enviar, 0.14),
        );
        p.icono(
            &mi::TABLE_CHART,
            caja(r.x + 13.0, y + 12.0, 18.0, 18.0),
            c.enviar,
        );
        p.texto_linea(
            &b.nombre,
            r.x + 46.0,
            y + 12.0,
            14.0,
            r.ancho - 140.0,
            c.texto,
        );
        let n = filas_en(b.filas);
        let nw = p.medir_texto(&n, 12.0).0;
        p.texto(&n, r.x + r.ancho - 12.0 - nw, y + 14.0, 12.0, c.apagado);
        self.zonas.push((r, Accion::AbrirColeccion(b.id.clone())));
        y + 42.0
    }

    fn pintar_coleccion(&mut self, p: &Pintor, c: &Colores, x: f32, w: f32, fin: f32) {
        let Some(col) = self.coleccion.as_ref() else {
            return;
        };
        let nombre = col
            .estado
            .base()
            .map(|b| b.nombre.clone())
            .unwrap_or_default();
        let total = col.estado.resultado().total;
        let coinciden = col.estado.resultado().coinciden;
        let vistas: Vec<(IdVista, String)> = col
            .estado
            .base()
            .map(|b| {
                b.vistas_vivas()
                    .iter()
                    .map(|v| (v.id.clone(), v.nombre.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let vista = col.estado.vista().map(|v| v.id.clone());
        let (puede_d, puede_r) = (col.estado.puede_deshacer(), col.estado.puede_rehacer());
        let buscando = col.buscando;

        // La cabecera: volver, el nombre y cuantas filas.
        let volver = caja(x, 12.0, 34.0, 34.0);
        boton_icono(p, c, volver, &mi::ARROW_BACK, self.sobre(volver));
        self.zonas.push((volver, Accion::Volver));
        ui::negrita(p, &nombre, x + 44.0, 15.0, 18.0, c.texto);
        let cuenta = if coinciden != total {
            format!("{coinciden} de {}", filas_en(total))
        } else {
            filas_en(total)
        };
        p.texto(&cuenta, x + 44.0, 38.0, 12.0, c.apagado);

        // La barra: buscar, deshacer, rehacer y «+ Nueva».
        let nueva = caja(x + w - 96.0, 14.0, 96.0, 30.0);
        crate::funciones::boton(
            p,
            c,
            nueva,
            Some(&mi::ADD),
            "Nueva",
            true,
            self.sobre(nueva),
        );
        self.zonas.push((nueva, Accion::NuevaFila));
        let mut bx = nueva.x - 40.0;
        for (icono, accion, activo) in [
            (&mi::REDO, Accion::Rehacer, puede_r),
            (&mi::UNDO, Accion::Deshacer, puede_d),
            (&mi::SEARCH, Accion::BuscarEnColeccion, true),
        ] {
            let r = caja(bx, 14.0, 30.0, 30.0);
            if activo {
                boton_icono(p, c, r, icono, self.sobre(r));
                self.zonas.push((r, accion));
            } else {
                p.icono(
                    icono,
                    caja(r.x + 6.0, r.y + 6.0, 18.0, 18.0),
                    con_alfa(c.apagado, 0.45),
                );
            }
            bx -= 36.0;
        }

        // Las pestanas de las vistas, o la busqueda.
        let mut y = 58.0;
        if buscando {
            let campo = caja(x, y, w, 34.0);
            let foco = self.foco == Some(Campo::BuscarColeccion);
            crate::funciones::campo(
                p,
                c,
                campo,
                &self.buscar_coleccion,
                "Buscar en la colección",
                foco,
            );
            self.zonas.push((campo, Accion::BuscarEnColeccion));
            let r = caja(campo.x + campo.ancho - 32.0, campo.y + 4.0, 26.0, 26.0);
            boton_icono(p, c, r, &mi::CLOSE, self.sobre(r));
            self.zonas.push((r, Accion::CerrarBusquedaColeccion));
        } else {
            let mut vx = x;
            for (id, n) in &vistas {
                let n = if n.trim().is_empty() {
                    "Vista"
                } else {
                    n.as_str()
                };
                let tw = p.medir_texto(n, 13.0).0;
                let r = caja(vx, y + 2.0, tw + 24.0, 30.0);
                let puesta = vista.as_ref() == Some(id);
                let fondo = if puesta {
                    c.fila_elegida
                } else if self.sobre(r) {
                    c.fila_sobre
                } else {
                    c.buscador
                };
                p.rellenar_redondeado(r, 15.0, fondo);
                p.texto(
                    n,
                    r.x + 12.0,
                    r.y + 7.0,
                    13.0,
                    if puesta { c.texto_elegido } else { c.texto },
                );
                self.zonas.push((r, Accion::ElegirVista(id.clone())));
                vx += r.ancho + 6.0;
            }
        }
        y += 44.0;
        p.rellenar(caja(x, y - 6.0, w, 1.0), c.separador);

        // Las filas.
        let col = self.coleccion.as_ref().expect("abierta");
        let titulo_prop = col
            .estado
            .base()
            .and_then(|b| b.titulo())
            .map(|p| p.id.clone());
        let mut ids: Vec<IdFila> = Vec::new();
        fn rec(g: &pindesk_bases::consultas::GrupoResultado, ids: &mut Vec<IdFila>) {
            if g.subgrupos.is_empty() {
                ids.extend(g.filas.iter().cloned());
            }
            for s in &g.subgrupos {
                rec(s, ids);
            }
        }
        for g in &col.estado.resultado().grupos {
            rec(g, &mut ids);
        }
        let filas: Vec<(IdFila, String)> = ids
            .into_iter()
            .map(|id| {
                let t = titulo_prop
                    .as_ref()
                    .and_then(|p| col.estado.filas().fila(&id)?.valores.get(p).cloned());
                let t = match t {
                    Some(Valor::Texto(t)) => t,
                    _ => String::new(),
                };
                (id, t)
            })
            .collect();
        let enfocada = col.enfocada.clone();
        let editando = col.editando.clone();
        let scroll = col.scroll;
        let arriba = y;
        let mut fy = y - scroll;
        p.con_recorte(
            caja(x - 4.0, arriba, w + 8.0, (fin - arriba).max(0.0)),
            |p| {
                if filas.is_empty() {
                    let t = if buscando {
                        "Ninguna fila con eso."
                    } else {
                        "Sin filas todavía. «+ Nueva» añade la primera (Ctrl+N)."
                    };
                    p.texto(t, x + 4.0, fy + 8.0, 13.0, c.apagado);
                }
                for (id, t) in &filas {
                    let r = caja(x, fy, w, FILA);
                    fy += FILA;
                    if r.y + r.alto < arriba || r.y > fin {
                        continue;
                    }
                    let elegida = enfocada.as_ref() == Some(id);
                    if elegida {
                        p.rellenar_redondeado(r, 8.0, c.fila_elegida);
                    } else if self.sobre(r) {
                        p.rellenar_redondeado(r, 8.0, c.fila_sobre);
                    }
                    p.rellenar(
                        caja(r.x + 14.0, r.y + r.alto - 0.5, r.ancho - 14.0, 0.5),
                        c.separador,
                    );
                    let tinta = if elegida { c.texto_elegido } else { c.texto };
                    match &editando {
                        Some((e, escrito)) if e == id => {
                            let campo = caja(r.x + 8.0, r.y + 7.0, r.ancho - 16.0, r.alto - 14.0);
                            crate::funciones::campo(
                                p,
                                c,
                                campo,
                                escrito,
                                "Nombre · Intro guarda",
                                true,
                            );
                        }
                        _ => {
                            let (texto, color) = if t.trim().is_empty() {
                                ("Sin título", if elegida { tinta } else { c.apagado })
                            } else {
                                (t.as_str(), tinta)
                            };
                            p.texto_linea(
                                texto,
                                r.x + 16.0,
                                r.y + 15.0,
                                14.5,
                                r.ancho - 32.0,
                                color,
                            );
                        }
                    }
                    self.zonas.push((r, Accion::Fila(id.clone())));
                }
            },
        );
        let alto_filas = filas.len() as f32 * FILA;
        self.tope = (alto_filas - (fin - arriba) + 40.0).max(0.0);
    }

    fn pintar_aviso(&mut self, p: &Pintor, ancho: f32, fin: f32) {
        let Some((texto, deshacer, desde)) = self.aviso.clone() else {
            return;
        };
        if desde.elapsed() > AVISO {
            self.aviso = None;
            return;
        }
        let tw = p.medir_texto(&texto, 13.0).0;
        let extra = if deshacer { 96.0 } else { 0.0 };
        let r = caja(
            (ancho - tw - 40.0 - extra) / 2.0,
            fin - 54.0,
            tw + 40.0 + extra,
            38.0,
        );
        p.rellenar_redondeado(r, 19.0, rgb(0x2B2B2B));
        p.texto(&texto, r.x + 20.0, r.y + 11.0, 13.0, Color::BLANCO);
        if deshacer {
            let d = caja(r.x + r.ancho - 100.0, r.y + 4.0, 92.0, 30.0);
            if self.sobre(d) {
                p.rellenar_redondeado(d, 15.0, rgb(0x444444));
            }
            p.texto("Deshacer", d.x + 16.0, d.y + 7.0, 13.0, rgb(0x8AB4F8));
            self.zonas.push((d, Accion::DeshacerAviso));
        }
    }

    /// Para las pruebas: cuantas colecciones hay.
    #[cfg(test)]
    fn cuantas(&self) -> usize {
        self.colecciones().len()
    }
}

fn con_alfa(c: Color, a: f32) -> Color {
    Color { a: c.a * a, ..c }
}

fn boton_icono(p: &Pintor, c: &Colores, r: RectF, icono: &Icono, sobre: bool) {
    if sobre {
        p.rellenar_redondeado(r, r.alto / 2.0, c.fila_sobre);
    }
    let l = r.alto * 0.6;
    p.icono(
        icono,
        caja(r.x + (r.ancho - l) / 2.0, r.y + (r.alto - l) / 2.0, l, l),
        c.texto,
    );
}

fn titulo(p: &Pintor, c: &Colores, t: &str, x: f32, y: f32) -> f32 {
    ui::negrita(p, t, x, y, 15.0, c.texto);
    y + 30.0
}

fn parrafo(p: &Pintor, t: &str, x: f32, y: f32, w: f32, color: Color) -> f32 {
    // Partido a mano en lineas que quepan.
    let mut linea = String::new();
    let mut y = y;
    for palabra in t.split_whitespace() {
        let prueba = if linea.is_empty() {
            palabra.to_string()
        } else {
            format!("{linea} {palabra}")
        };
        if p.medir_texto(&prueba, 13.0).0 > w && !linea.is_empty() {
            p.texto(&linea, x, y, 13.0, color);
            y += 19.0;
            linea = palabra.to_string();
        } else {
            linea = prueba;
        }
    }
    if !linea.is_empty() {
        p.texto(&linea, x, y, 13.0, color);
        y += 19.0;
    }
    y + 8.0
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_coleccion_nueva_trae_sus_nombres_de_serie_y_se_abre() {
        let mut m = Mesa::default();
        assert_eq!(m.cuantas(), 0);
        m.hacer(Accion::CrearColeccion(None));
        assert_eq!(m.cuantas(), 1);
        let c = m.coleccion.as_ref().expect("abierta");
        let b = c.estado.base().unwrap();
        assert_eq!(b.titulo().unwrap().nombre, "Nombre");
        assert_eq!(b.vistas_vivas()[0].nombre, "Todos");
        assert_eq!(m.recientes.len(), 1);
    }

    #[test]
    fn nueva_fila_se_escribe_se_busca_se_borra_y_se_deshace() {
        let mut m = Mesa::default();
        m.hacer(Accion::CrearColeccion(Some("chat-1".into())));
        m.hacer(Accion::NuevaFila);
        assert_eq!(m.foco, Some(Campo::Titulo));
        for s in ["Plano ", "A-101"] {
            m.tecla(&Tecla::Texto(s.into()), false);
        }
        m.tecla(&Tecla::Intro, false);
        let c = m.coleccion.as_ref().unwrap();
        assert_eq!(c.estado.resultado().total, 1);
        let f = c.enfocada.clone().unwrap();
        assert_eq!(m.titulo_de(&f), "Plano A-101");
        // Otra fila, y la busqueda solo deja la que coincide.
        m.hacer(Accion::NuevaFila);
        m.tecla(&Tecla::Texto("Cronograma".into()), false);
        m.tecla(&Tecla::Intro, false);
        m.hacer(Accion::BuscarEnColeccion);
        m.tecla(&Tecla::Texto("plano".into()), false);
        assert_eq!(
            m.coleccion.as_ref().unwrap().estado.resultado().coinciden,
            1
        );
        m.hacer(Accion::CerrarBusquedaColeccion);
        // Supr borra la enfocada, y deshacer la devuelve.
        m.coleccion.as_mut().unwrap().enfocada = Some(f);
        m.tecla(&Tecla::Supr, false);
        assert_eq!(m.coleccion.as_ref().unwrap().estado.resultado().total, 1);
        assert!(m.aviso.as_ref().is_some_and(|a| a.1), "con Deshacer");
        m.tecla(&Tecla::Texto("z".into()), true);
        assert_eq!(m.coleccion.as_ref().unwrap().estado.resultado().total, 2);
        // La coleccion vive dentro de su pagina.
        let b = &m.colecciones()[0];
        assert_eq!(b.dentro_de.as_ref().unwrap().as_str(), "chat:chat-1");
    }

    #[test]
    fn la_busqueda_de_mesa_filtra_por_nombre_sin_acentos() {
        let mut m = Mesa::default();
        m.crear_coleccion(None);
        m.coleccion = None;
        assert_eq!(m.filtradas().len(), 1);
        m.buscar = "COLECCION".into();
        assert_eq!(m.filtradas().len(), 1, "sin acentos ni mayusculas");
        m.buscar = "planos".into();
        assert!(m.filtradas().is_empty());
    }
}
