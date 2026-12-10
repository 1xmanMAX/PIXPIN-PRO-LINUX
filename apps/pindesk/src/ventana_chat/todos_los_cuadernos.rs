//! **«Cuadernos» en Funciones** (21-nov-2026, el dueno: «en Funciones,
//! junto a Figuras, Horario y Capturas, que este Cuadernos, como en
//! Android, que abra los cuadernos»).
//!
//! Una ventana con **todos los cuadernos de todos los chats**, por chat y en
//! el orden de la lista de chats: cada uno con su sello, su nombre y lo que
//! lleva (y su fecha). Pulsarlo abre su ventana, la misma que su tarjeta en
//! el chat. Los de dentro de otro no salen sueltos: se abren desde el suyo
//! (`pindesk_proyecto::pieza_de_cuaderno::cuadernos_de`). Arriba, «Nuevo
//! cuaderno»: en el chat abierto o, sin chat, en «Guardados», y se abre.
//!
//! Lo que cambie por fuera (un cuaderno nuevo en el chat, uno borrado) se ve
//! al mirar el disco cada dos segundos. Con el estilo de la ventana del
//! cuaderno (Aurora, `carpetas::Paleta`).
//!
//! **Como en el movil** (21-nov-2026, el dueno: «la apariencia de los
//! cuadernos no es buena: arriba salen unos paneles blancos como iconos de
//! archivo genericos; mejor que salgan los logos»): cada fila lleva el sello
//! cuadrado y redondeado de la tarjeta de Android (`TarjetaDeCarpeta`: el
//! libro en el acento, el microfono en rojo una clase o reunion) y, a la
//! derecha, **el logo del formato** de sus primeras piezas (el PDF rojo, el
//! AutoCAD ambar, el Word, la foto...). Y **sin lapiz**: el clic derecho (o
//! la tecla de menu, Mayus+F10) da «Abrir» y «Cambiar nombre», que se
//! escribe en la propia fila; Enter lo guarda y Esc lo deja (F2 tambien).

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};

use anyhow::{Context, Result};
use pindesk_geom::{Punto, Rect};
use pindesk_proyecto::{almacen, cuaderno};
use pindesk_render::{Color, Pintor, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_store::{Catalogo, Idioma, Ubicacion};

use super::carpetas::{self, Estilo, Paleta, a_rect, boton, encoger, fuerte, sombra};
use super::{OpcionesLienzo, con_alfa, hex, mi, rf};
use crate::overlay::Recursos;

const VK_RETROCESO: u32 = 0x08;
const VK_ENTRAR: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;
const VK_ARRIBA: u32 = 0x26;
const VK_ABAJO: u32 = 0x28;
const VK_F2: u32 = 0x71;
const VK_F10: u32 = 0x79;
const VK_MENU_CONTEXTUAL: u32 = 0x5D;

const BARRA: u32 = 76;
const MARGEN: u32 = 24;
const FILA: u32 = 72;
/// Cuantas piezas ensena cada fila a su derecha, con el logo de su formato
/// (las tres de la tarjeta del chat, `PAGINAS_EN_LA_TARJETA`).
const CARAS: usize = 3;
/// El rojo de una grabacion, el del movil (`0xFFE53935`).
const ROJO_GRABACION: u32 = 0xE53935;
const CABEZA_CHAT: u32 = 40;
const MIRAR_CADA: std::time::Duration = std::time::Duration::from_secs(2);

/// La ventana abierta (su HWND), -1 mientras nace, 0 sin ventana.
static ABIERTA: AtomicIsize = AtomicIsize::new(0);

/// Lo que hace falta para abrir la lista (y desde ella, cada cuaderno).
#[derive(Clone)]
pub(crate) struct Abrir {
    pub idioma: Idioma,
    pub ubicacion: Ubicacion,
    pub identidad: String,
    pub lienzo: OpcionesLienzo,
    /// El chat abierto, donde nace un «Nuevo cuaderno» (sin el, «Guardados»).
    pub chat: Option<String>,
}

/// **Abre la lista de los cuadernos**, o la trae delante.
pub(crate) fn abrir(que: Abrir) {
    let ya = ABIERTA.load(Ordering::SeqCst);
    if ya > 0 {
        VentanaOverlay::restaurar_de_hwnd(windows::Win32::Foundation::HWND(ya as *mut _));
        return;
    }
    if ya < 0 {
        return;
    }
    ABIERTA.store(-1, Ordering::SeqCst);
    let lanzado = std::thread::Builder::new()
        .name("cuadernos".into())
        .spawn(move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let textos = Catalogo::nuevo(que.idioma);
            let mut v = Lista::nueva(que);
            v.recargar(&textos);
            let hecho = crate::dispositivo_perdido::con_recursos("cuadernos", |r| {
                bucle(r, &textos, &mut v)
            });
            if let Err(e) = hecho {
                tracing::warn!(?e, "no se pudo abrir la lista de cuadernos");
            }
            ABIERTA.store(0, Ordering::SeqCst);
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el hilo de los cuadernos");
        ABIERTA.store(0, Ordering::SeqCst);
    }
}

/// Lo que ensena una pieza en pequeno a la derecha de su cuaderno.
enum CaraChica {
    /// El logo de su formato, por este nombre (`plano.dwg`).
    Logo(String),
    /// Su icono (un lienzo, una nota, un subcuaderno).
    Icono(&'static pindesk_render::icono::Icono),
}

/// Un cuaderno de la lista.
struct Fila {
    proyecto: String,
    id: String,
    nombre: String,
    detalle: String,
    grabacion: bool,
    /// Sus primeras piezas, en su orden, y cuantas mas lleva.
    caras: Vec<CaraChica>,
    mas: usize,
}

/// Los cuadernos de un chat.
struct DeChat {
    nombre: String,
    filas: Vec<Fila>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zona {
    Barra,
    Cerrar,
    Nuevo,
    /// El cuaderno `n` (en el orden de todas las filas).
    Fila(usize),
    /// Una entrada del menu abierto, y el menu entero (se traga el clic).
    Entrada(Haz),
    Menu,
}

/// Lo que hace una entrada del menu de un cuaderno.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Haz {
    Abrir,
    CambiarNombre,
}

struct Lista {
    que: Abrir,
    raiz: PathBuf,
    chats: Vec<DeChat>,
    huella: Vec<Option<std::time::SystemTime>>,
    elegida: Option<usize>,
    /// El menu abierto: de que fila y donde.
    menu: Option<(usize, Punto)>,
    /// El cuaderno cuyo nombre se esta escribiendo, y lo escrito.
    renombrando: Option<(usize, String)>,
    raton: Punto,
    scroll: i32,
    alto_total: std::cell::Cell<i32>,
    zonas: RefCell<Vec<(Rect, Zona)>>,
}

impl Lista {
    fn nueva(que: Abrir) -> Lista {
        Lista {
            raiz: que.ubicacion.raiz().to_path_buf(),
            que,
            chats: Vec::new(),
            huella: Vec::new(),
            elegida: None,
            menu: None,
            renombrando: None,
            raton: Punto { x: -1, y: -1 },
            scroll: 0,
            alto_total: std::cell::Cell::new(0),
            zonas: RefCell::new(Vec::new()),
        }
    }

    /// El indice de los chats y el cuaderno de cada uno: si cambia, se relee.
    fn huella_actual(&self) -> Vec<Option<std::time::SystemTime>> {
        let fecha = |r: &std::path::Path| std::fs::metadata(r).and_then(|m| m.modified()).ok();
        let indice = almacen::Indice::leer(&self.raiz);
        std::iter::once(fecha(&almacen::ruta(&self.raiz)))
            .chain(
                indice
                    .proyectos
                    .iter()
                    .map(|f| fecha(&almacen::carpeta(&self.raiz, &f.id).join("guardados.jsonl"))),
            )
            .collect()
    }

    /// **Lee los cuadernos de todos los chats**, en el orden de la lista.
    fn recargar(&mut self, textos: &Catalogo) {
        let indice = almacen::Indice::leer(&self.raiz);
        self.chats = indice
            .ordenadas()
            .into_iter()
            .filter_map(|f| {
                let dir = almacen::carpeta(&self.raiz, &f.id);
                let mut mensajes = cuaderno::Cuaderno::leer_de(&dir).ok()?.mensajes;
                mensajes.sort_by_key(|m| m.cuando);
                let filas: Vec<Fila> =
                    pindesk_proyecto::pieza_de_cuaderno::cuadernos_de(&f.id, &mensajes)
                        .into_iter()
                        .map(|d| {
                            let m = &mensajes[d.indice];
                            let cuenta = if d.grabacion {
                                pindesk_proyecto::carpeta_de_paginas::Carpeta::de_mensaje(m)
                                    .map(|c| carpetas::detalle_de_grabacion(&c, textos))
                                    .unwrap_or_default()
                            } else {
                                carpetas::elementos(d.piezas, textos)
                            };
                            let detalle = if d.cuando > 0 {
                                format!("{cuenta} · {}", super::fecha_corta(textos, d.cuando))
                            } else {
                                cuenta
                            };
                            let caras = pindesk_proyecto::pieza_de_cuaderno::primeras_caras(
                                m, &mensajes, CARAS,
                            )
                            .into_iter()
                            .map(|(i, cara)| match cara {
                                pindesk_proyecto::pieza_de_cuaderno::Cara::Logo(n) => {
                                    CaraChica::Logo(n)
                                }
                                _ => CaraChica::Icono(carpetas::icono_de(&mensajes[i])),
                            })
                            .collect::<Vec<_>>();
                            Fila {
                                proyecto: d.proyecto,
                                id: m.id.clone(),
                                nombre: super::nombre_de_la_fila(m, textos),
                                detalle,
                                grabacion: d.grabacion,
                                mas: d.piezas.saturating_sub(caras.len()),
                                caras,
                            }
                        })
                        .collect();
                (!filas.is_empty()).then(|| DeChat {
                    nombre: f.nombre.clone(),
                    filas,
                })
            })
            .collect();
        let n = self.cuantas();
        self.elegida = self.elegida.filter(|&i| i < n);
        self.menu = self.menu.filter(|&(i, _)| i < n);
        self.huella = self.huella_actual();
    }

    /// «Cambiar nombre»: el nombre de ahora, listo para escribir encima.
    fn empezar_a_renombrar(&mut self, n: usize) {
        if let Some(f) = self.fila(n) {
            self.renombrando = Some((n, f.nombre.clone()));
            self.elegida = Some(n);
        }
        self.menu = None;
    }

    /// Enter (o un clic fuera) guarda el nombre escrito; Esc lo deja.
    fn terminar_de_renombrar(&mut self, guardar: bool, textos: &Catalogo) {
        let Some((n, escrito)) = self.renombrando.take() else {
            return;
        };
        let Some(f) = self.fila(n) else {
            return;
        };
        let dir = almacen::carpeta(&self.raiz, &f.proyecto);
        if guardar && carpetas::cambiar_nombre(&dir, &f.id, &f.nombre, &escrito) {
            self.recargar(textos);
        }
    }

    fn hacer(&mut self, haz: Haz) {
        let Some((n, _)) = self.menu.take() else {
            return;
        };
        match haz {
            Haz::Abrir => self.abrir_fila(n),
            Haz::CambiarNombre => self.empezar_a_renombrar(n),
        }
    }

    fn cuantas(&self) -> usize {
        self.chats.iter().map(|c| c.filas.len()).sum()
    }

    fn fila(&self, n: usize) -> Option<&Fila> {
        self.chats.iter().flat_map(|c| &c.filas).nth(n)
    }

    fn abrir_fila(&self, n: usize) {
        let Some(f) = self.fila(n) else {
            return;
        };
        carpetas::abrir(carpetas::Abrir {
            idioma: self.que.idioma,
            ubicacion: self.que.ubicacion.clone(),
            proyecto: f.proyecto.clone(),
            id: f.id.clone(),
            identidad: self.que.identidad.clone(),
            lienzo: self.que.lienzo,
        });
    }

    /// **«Nuevo cuaderno»**: en el chat abierto o en «Guardados», y se abre.
    fn nuevo(&mut self, textos: &Catalogo) {
        let proyecto = match self.que.chat.clone() {
            Some(p) => Ok(p),
            None => almacen::asegurar_guardados(
                &self.raiz,
                pindesk_shell::entorno::ahora_utc_ms(),
                &self.que.identidad,
            )
            .map(|f| f.id),
        };
        let hecho = proyecto.and_then(|p| {
            carpetas::crear_por_nombre(
                &self.raiz,
                &p,
                &self.que.identidad,
                "",
                &textos.t("carpeta-nombre-de-serie"),
            )
            .map(|(id, _)| (p, id))
        });
        match hecho {
            Ok((proyecto, id)) => {
                self.recargar(textos);
                carpetas::abrir(carpetas::Abrir {
                    idioma: self.que.idioma,
                    ubicacion: self.que.ubicacion.clone(),
                    proyecto,
                    id,
                    identidad: self.que.identidad.clone(),
                    lienzo: self.que.lienzo,
                });
            }
            Err(e) => tracing::warn!(?e, "no se pudo crear el cuaderno"),
        }
    }

    fn zona_en(&self, l: Punto) -> Option<Zona> {
        self.zonas
            .borrow()
            .iter()
            .rev()
            .find(|(r, _)| r.contiene(l))
            .map(|(_, z)| *z)
    }
}

fn bucle(recursos: &Recursos, textos: &Catalogo, v: &mut Lista) -> Result<()> {
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let monitor = monitores
        .monitor_en(pindesk_shell::posicion_del_cursor())
        .or_else(|| monitores.principal())
        .context("sin monitor")?
        .to_owned();
    let escala = monitor.escala_por_cien;
    let mut marco = crate::ventanita::centrado(monitor.area_trabajo, 640, 760, escala);
    let mut ventana = VentanaOverlay::nueva_normal(marco, &textos.t("cuadernos-titulo"))
        .context("no se pudo abrir la lista de cuadernos")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(
        &motor,
        &recursos.d3d(),
        ventana.handle(),
        marco.ancho,
        marco.alto,
    )
    .context("sin superficie para los cuadernos")?;
    ventana.mostrar();
    ventana.enfocar();
    ABIERTA.store(ventana.handle().0 as isize, Ordering::SeqCst);
    let mut moviendo: Option<(Punto, Rect)> = None;
    let mut vivo = true;
    let mut pintar = true;
    let mut mirado = std::time::Instant::now();
    while vivo {
        pindesk_shell::overlay::bombear_pendientes();
        ventana.seguir_sitio(&mut marco);
        for (hw, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if hw != ventana.handle() {
                continue;
            }
            let local = |p: Punto, m: Rect| Punto {
                x: p.x - m.x,
                y: p.y - m.y,
            };
            match ev {
                EventoOverlay::Cerrar => vivo = false,
                EventoOverlay::RatonMovido(p) => {
                    if let Some((desde, origen)) = moviendo {
                        marco = Rect {
                            x: origen.x + (p.x - desde.x),
                            y: origen.y + (p.y - desde.y),
                            ..origen
                        };
                        ventana.mover(marco);
                    }
                    let l = local(p, marco);
                    if v.zona_en(l) != v.zona_en(v.raton) {
                        pintar = true;
                    }
                    v.raton = l;
                }
                EventoOverlay::BotonPulsado(p) => {
                    let l = local(p, marco);
                    v.raton = l;
                    pintar = true;
                    let zona = v.zona_en(l);
                    // Con un menu abierto, el clic es suyo: una entrada lo
                    // hace y fuera lo cierra.
                    if v.menu.is_some() {
                        match zona {
                            Some(Zona::Entrada(haz)) => v.hacer(haz),
                            Some(Zona::Menu) => {}
                            _ => v.menu = None,
                        }
                        continue;
                    }
                    // Pulsar fuera del nombre que se escribe lo guarda.
                    if let Some((r, _)) = v.renombrando {
                        if zona == Some(Zona::Fila(r)) {
                            continue;
                        }
                        v.terminar_de_renombrar(true, textos);
                    }
                    match zona {
                        Some(Zona::Barra) => {
                            moviendo = Some((p, marco));
                            ventana.capturar_raton();
                        }
                        Some(Zona::Cerrar) => vivo = false,
                        Some(Zona::Nuevo) => v.nuevo(textos),
                        Some(Zona::Fila(n)) => {
                            v.elegida = Some(n);
                            v.abrir_fila(n);
                        }
                        Some(Zona::Entrada(_) | Zona::Menu) | None => {}
                    }
                }
                // **El clic derecho en un cuaderno**: «Abrir» y «Cambiar
                // nombre» (21-nov-2026, el dueno).
                EventoOverlay::BotonDerechoPulsado(p) => {
                    let l = local(p, marco);
                    v.raton = l;
                    pintar = true;
                    v.terminar_de_renombrar(true, textos);
                    v.menu = match v.zona_en(l) {
                        Some(Zona::Fila(n)) => {
                            v.elegida = Some(n);
                            Some((n, l))
                        }
                        _ => None,
                    };
                }
                EventoOverlay::Caracter(c) if !c.is_control() => {
                    if let Some((_, escrito)) = v.renombrando.as_mut()
                        && escrito.chars().count()
                            < pindesk_proyecto::carpeta_de_paginas::TOPE_TITULO
                    {
                        escrito.push(c);
                        pintar = true;
                    }
                }
                EventoOverlay::BotonSoltado(_) => {
                    if moviendo.take().is_some() {
                        ventana.soltar_raton();
                    }
                }
                EventoOverlay::Rueda(delta) => {
                    let paso = (FILA * escala / 100) as i32;
                    v.scroll =
                        (v.scroll - delta * paso / 120 * 2).clamp(0, v.alto_total.get().max(0));
                    pintar = true;
                }
                EventoOverlay::Tecla { vk, shift, .. } => {
                    let n = v.cuantas();
                    pintar = true;
                    if vk == VK_ESCAPE && v.menu.take().is_some() {
                        continue;
                    }
                    if let Some((_, escrito)) = v.renombrando.as_mut() {
                        match vk {
                            VK_ENTRAR => v.terminar_de_renombrar(true, textos),
                            VK_ESCAPE => v.terminar_de_renombrar(false, textos),
                            VK_RETROCESO => {
                                escrito.pop();
                            }
                            _ => {}
                        }
                        continue;
                    }
                    match vk {
                        VK_ESCAPE => vivo = false,
                        VK_F2 => {
                            if let Some(i) = v.elegida {
                                v.empezar_a_renombrar(i);
                            }
                        }
                        VK_MENU_CONTEXTUAL | VK_F10 if vk == VK_MENU_CONTEXTUAL || shift => {
                            if let Some(i) = v.elegida {
                                v.menu = Some((i, v.raton));
                            }
                        }
                        VK_ARRIBA if n > 0 => {
                            v.elegida = Some(v.elegida.map_or(0, |i| i.saturating_sub(1)))
                        }
                        VK_ABAJO if n > 0 => {
                            v.elegida = Some(v.elegida.map_or(0, |i| (i + 1).min(n - 1)))
                        }
                        VK_ENTRAR => {
                            if let Some(i) = v.elegida {
                                v.abrir_fila(i);
                            }
                        }
                        _ => {}
                    }
                }
                _ => pintar = true,
            }
        }
        if !vivo {
            break;
        }
        if mirado.elapsed() >= MIRAR_CADA && v.renombrando.is_none() {
            mirado = std::time::Instant::now();
            if v.huella_actual() != v.huella {
                v.recargar(textos);
                pintar = true;
            }
        }
        if pintar {
            pintar = false;
            let pal = Paleta::de_ahora();
            if let Ok(d) = superficie.empezar(&motor) {
                let _ = motor.dibujar(&d, |p: &Pintor| {
                    pintar_todo(p, v, marco.ancho, marco.alto, &pal, escala, textos)
                });
                let _ = superficie.presentar();
            }
        }
        pindesk_shell::overlay::esperar_eventos(Some(1_000));
    }
    ventana.ocultar();
    Ok(())
}

fn pintar_todo(
    p: &Pintor,
    v: &Lista,
    ancho: u32,
    alto: u32,
    pal: &Paleta,
    escala: u32,
    textos: &Catalogo,
) {
    let e = escala as f32 / 100.0;
    let ei = |x: u32| x * escala / 100;
    let mut zonas = v.zonas.borrow_mut();
    zonas.clear();
    let todo = Rect {
        x: 0,
        y: 0,
        ancho,
        alto,
    };
    p.rellenar(rf(todo), pal.fondo);

    // La cabecera: el sello, «Cuadernos» y cuantos hay; «Nuevo cuaderno» y
    // cerrar.
    let barra = Rect {
        alto: ei(BARRA),
        ..todo
    };
    p.rellenar(rf(barra), pal.cabecera);
    zonas.push((barra, Zona::Barra));
    let margen = ei(MARGEN) as f32;
    let cy = barra.alto as f32 / 2.0;
    let sello = RectF {
        x: margen,
        y: cy - 22.0 * e,
        ancho: 44.0 * e,
        alto: 44.0 * e,
    };
    p.rellenar_redondeado(sello, 12.0 * e, pal.sello);
    p.icono(&mi::MENU_BOOK, encoger(sello, 11.0 * e), pal.sobre_sello);
    let cerrar_lado = 40.0 * e;
    let cerrar = RectF {
        x: ancho as f32 - 8.0 * e - cerrar_lado,
        y: cy - cerrar_lado / 2.0,
        ancho: cerrar_lado,
        alto: cerrar_lado,
    };
    let rotulo = textos.t("cuadernos-nuevo");
    let w = carpetas::ancho_de_boton(p, &rotulo, e);
    let nuevo = RectF {
        x: cerrar.x - 8.0 * e - w,
        y: cy - 19.0 * e,
        ancho: w,
        alto: 38.0 * e,
    };
    let x_titulo = sello.x + sello.ancho + 14.0 * e;
    let ancho_titulo = (nuevo.x - x_titulo - 12.0 * e).max(0.0);
    fuerte(
        p,
        &textos.t("cuadernos-titulo"),
        x_titulo,
        cy - 22.0 * e,
        18.0 * e,
        ancho_titulo,
        pal.texto,
    );
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("n", v.cuantas() as i64);
    args.set("chats", v.chats.len() as i64);
    p.texto_linea(
        &textos.t_args("cuadernos-cuenta", &args),
        x_titulo,
        cy + 3.0 * e,
        12.5 * e,
        ancho_titulo,
        pal.apagado,
    );
    let r = a_rect(nuevo);
    boton(
        p,
        nuevo,
        &mi::ADD,
        &rotulo,
        Estilo::Lleno,
        r.contiene(v.raton),
        pal,
        e,
    );
    zonas.push((r, Zona::Nuevo));
    let cerrar_r = a_rect(cerrar);
    let sobre = cerrar_r.contiene(v.raton);
    if sobre {
        p.rellenar_redondeado(cerrar, cerrar_lado / 2.0, pal.cerrar_sobre);
    }
    p.icono(
        &mi::CLOSE,
        encoger(cerrar, 10.0 * e),
        if sobre { Color::BLANCO } else { pal.apagado },
    );
    zonas.push((cerrar_r, Zona::Cerrar));
    p.rellenar(
        RectF {
            x: 0.0,
            y: barra.abajo() as f32 - e,
            ancho: ancho as f32,
            alto: e,
        },
        pal.borde,
    );

    let lista = Rect {
        x: 0,
        y: barra.abajo(),
        ancho,
        alto: (alto as i32 - barra.abajo()).max(0) as u32,
    };
    if v.chats.is_empty() {
        let cx = ancho as f32 / 2.0;
        let mut y = lista.y as f32 + (lista.alto as f32 * 0.22).max(40.0 * e);
        let radio = 44.0 * e;
        p.circulo((cx, y + radio), radio, pal.sello);
        p.icono(
            &mi::MENU_BOOK,
            RectF {
                x: cx - 22.0 * e,
                y: y + radio - 22.0 * e,
                ancho: 44.0 * e,
                alto: 44.0 * e,
            },
            pal.sobre_sello,
        );
        y += 2.0 * radio + 22.0 * e;
        let titulo = textos.t("cuadernos-vacio-titulo");
        let (tw, th) = p.medir_texto(&titulo, 18.0 * e);
        fuerte(
            p,
            &titulo,
            cx - tw / 2.0,
            y,
            18.0 * e,
            ancho as f32,
            pal.texto,
        );
        y += th + 10.0 * e;
        let cuerpo = textos.t("cuadernos-vacio");
        let ancho_texto = (ancho as f32 - 96.0 * e).clamp(0.0, 460.0 * e);
        let (w, _) = p.medir_texto_ajustado(&cuerpo, 13.5 * e, ancho_texto);
        p.texto_ajustado(&cuerpo, cx - w / 2.0, y, 13.5 * e, ancho_texto, pal.apagado);
        return;
    }
    let alto_total: u32 = v
        .chats
        .iter()
        .map(|c| ei(CABEZA_CHAT) + c.filas.len() as u32 * (ei(FILA) + ei(6)))
        .sum::<u32>()
        + 2 * ei(16);
    v.alto_total.set(alto_total as i32 - lista.alto as i32);
    let scroll = v.scroll.clamp(0, v.alto_total.get().max(0));
    p.empujar_recorte(rf(lista));
    let mut y = lista.y + ei(16) as i32 - scroll;
    let mut n = 0;
    for chat in &v.chats {
        p.texto_linea(
            &chat.nombre.to_uppercase(),
            margen + 4.0 * e,
            y as f32 + 16.0 * e,
            11.5 * e,
            ancho as f32 - 2.0 * margen,
            pal.primario,
        );
        y += ei(CABEZA_CHAT) as i32;
        for f in &chat.filas {
            let fila = Rect {
                x: margen as i32,
                y,
                ancho: ancho.saturating_sub(2 * ei(MARGEN)),
                alto: ei(FILA),
            };
            y += (ei(FILA) + ei(6)) as i32;
            let caja = rf(fila);
            let encima = fila.contiene(v.raton) && lista.contiene(v.raton);
            let elegida = v.elegida == Some(n);
            if fila.abajo() >= lista.y && fila.y <= lista.abajo() {
                if encima {
                    sombra(p, caja, 16.0 * e, pal, e);
                }
                carpetas::con_borde(
                    p,
                    caja,
                    16.0 * e,
                    if elegida { 2.0 * e } else { e },
                    if elegida { pal.primario } else { pal.borde },
                    if encima {
                        pal.tarjeta_sobre
                    } else {
                        pal.tarjeta
                    },
                );
                // El sello, cuadrado y redondeado como en la tarjeta del
                // movil: el libro en el acento, el microfono en rojo.
                let lado = 44.0 * e;
                let sello = RectF {
                    x: caja.x + 14.0 * e,
                    y: caja.y + (caja.alto - lado) / 2.0,
                    ancho: lado,
                    alto: lado,
                };
                let tinta = if f.grabacion {
                    hex(ROJO_GRABACION)
                } else {
                    pal.primario
                };
                p.rellenar_redondeado(sello, 12.0 * e, con_alfa(tinta, 0.15));
                p.icono(
                    if f.grabacion {
                        &mi::MIC
                    } else {
                        &mi::MENU_BOOK
                    },
                    encoger(sello, 11.0 * e),
                    tinta,
                );
                // A la derecha, sus primeras piezas con el logo de su
                // formato (y cuantas mas), y la flecha.
                let flecha = 20.0 * e;
                let mut x_caras = caja.x + caja.ancho - 14.0 * e - flecha;
                let chica = 36.0 * e;
                let hueco = 6.0 * e;
                let mut cajas_caras = Vec::new();
                for _ in &f.caras {
                    x_caras -= chica + hueco;
                    cajas_caras.push(x_caras);
                }
                cajas_caras.reverse();
                let x_texto = sello.x + lado + 14.0 * e;
                let reservado = if f.caras.is_empty() { 0.0 } else { 12.0 * e };
                let ancho_texto = (x_caras - reservado - x_texto).max(0.0);
                // Si no caben, el nombre manda: sin caras.
                let con_caras = ancho_texto >= 140.0 * e;
                let ancho_texto = if con_caras {
                    ancho_texto
                } else {
                    (caja.x + caja.ancho - 14.0 * e - flecha - 8.0 * e - x_texto).max(0.0)
                };
                if con_caras {
                    for (cara, &x) in f.caras.iter().zip(&cajas_caras) {
                        let r = RectF {
                            x,
                            y: caja.y + (caja.alto - chica) / 2.0,
                            ancho: chica,
                            alto: chica,
                        };
                        pintar_cara_chica(p, cara, r, pal, e);
                    }
                    if f.mas > 0
                        && let Some(&x) = cajas_caras.last()
                    {
                        let resto = format!("+{}", f.mas);
                        let (w, h) = p.medir_texto(&resto, 10.5 * e);
                        let chapa = RectF {
                            x: x + chica - w - 8.0 * e,
                            y: caja.y + (caja.alto + chica) / 2.0 - h - 6.0 * e,
                            ancho: w + 8.0 * e,
                            alto: h + 4.0 * e,
                        };
                        p.rellenar_redondeado(
                            chapa,
                            chapa.alto / 2.0,
                            con_alfa(Color::NEGRO, 0.65),
                        );
                        p.texto(
                            &resto,
                            chapa.x + 4.0 * e,
                            chapa.y + 2.0 * e,
                            10.5 * e,
                            Color::BLANCO,
                        );
                    }
                }
                match v.renombrando.as_ref().filter(|(r, _)| *r == n) {
                    // El nombre nuevo, en su campo y con el cursor al final.
                    Some((_, escrito)) => {
                        let campo = RectF {
                            x: x_texto - 6.0 * e,
                            y: caja.y + 9.0 * e,
                            ancho: ancho_texto + 6.0 * e,
                            alto: 28.0 * e,
                        };
                        carpetas::con_borde(p, campo, 6.0 * e, 1.5 * e, pal.primario, pal.campo);
                        p.texto_linea(
                            &format!("{escrito}▏"),
                            x_texto,
                            caja.y + 14.0 * e,
                            14.0 * e,
                            ancho_texto - 6.0 * e,
                            pal.texto,
                        );
                    }
                    None => fuerte(
                        p,
                        &f.nombre,
                        x_texto,
                        caja.y + 15.0 * e,
                        14.5 * e,
                        ancho_texto,
                        pal.texto,
                    ),
                }
                p.texto_linea(
                    &f.detalle,
                    x_texto,
                    caja.y + 40.0 * e,
                    12.0 * e,
                    ancho_texto,
                    pal.apagado,
                );
                p.icono(
                    &mi::CHEVRON_RIGHT,
                    RectF {
                        x: caja.x + caja.ancho - 10.0 * e - flecha,
                        y: caja.y + (caja.alto - flecha) / 2.0,
                        ancho: flecha,
                        alto: flecha,
                    },
                    if encima { pal.texto } else { pal.apagado },
                );
                if let Some(visible) = fila.interseccion(lista) {
                    zonas.push((visible, Zona::Fila(n)));
                }
            }
            n += 1;
        }
    }
    p.soltar_recorte();
    pintar_menu(p, v, &mut zonas, ancho, alto, pal, textos, e);
}

/// **Una pieza en pequeno** a la derecha de su cuaderno: el logo de su
/// formato sobre un fondo suave de su color (como en la ventana del
/// cuaderno) o, lo que no es un archivo, su icono.
fn pintar_cara_chica(p: &Pintor, cara: &CaraChica, caja: RectF, pal: &Paleta, e: f32) {
    match cara {
        CaraChica::Logo(nombre) => {
            let (color, _) = super::icono_de_tipo::colores(nombre);
            p.rellenar_redondeado(caja, 8.0 * e, con_alfa(color, 0.14));
            super::icono_de_tipo::pintar_en_el_centro(p, nombre, caja, 0.78);
        }
        CaraChica::Icono(icono) => {
            p.rellenar_redondeado(caja, 8.0 * e, con_alfa(pal.tonal, 0.7));
            p.icono(icono, encoger(caja, 9.0 * e), pal.sobre_tonal);
        }
    }
}

/// **El menu de un cuaderno** (su clic derecho): «Abrir» y «Cambiar
/// nombre», con el estilo de los de la ventana del cuaderno.
#[allow(clippy::too_many_arguments)]
fn pintar_menu(
    p: &Pintor,
    v: &Lista,
    zonas: &mut Vec<(Rect, Zona)>,
    ancho: u32,
    alto: u32,
    pal: &Paleta,
    textos: &Catalogo,
    e: f32,
) {
    let Some((n, en)) = v.menu else {
        return;
    };
    let Some(f) = v.fila(n) else {
        return;
    };
    let entradas = [
        (
            &mi::OPEN_IN_NEW,
            textos.t("carpeta-abrir-pieza"),
            Haz::Abrir,
        ),
        (
            &mi::EDIT,
            textos.t("carpeta-cambiar-nombre"),
            Haz::CambiarNombre,
        ),
    ];
    let fila = 38.0 * e;
    let cabeza = 38.0 * e;
    let w = 260.0 * e;
    let h = cabeza + fila * entradas.len() as f32 + 8.0 * e;
    let x = (en.x as f32).min(ancho as f32 - w - 8.0 * e).max(8.0 * e);
    let y = (en.y as f32).min(alto as f32 - h - 8.0 * e).max(8.0 * e);
    let caja = RectF {
        x,
        y,
        ancho: w,
        alto: h,
    };
    sombra(p, caja, 14.0 * e, pal, e);
    carpetas::con_borde(p, caja, 14.0 * e, e, pal.borde, pal.menu);
    zonas.push((a_rect(caja), Zona::Menu));
    fuerte(
        p,
        &f.nombre,
        x + 16.0 * e,
        y + 12.0 * e,
        13.0 * e,
        w - 32.0 * e,
        pal.texto,
    );
    let mut yy = y + cabeza;
    for (icono, texto, haz) in entradas {
        let r = RectF {
            x: x + 6.0 * e,
            y: yy,
            ancho: w - 12.0 * e,
            alto: fila,
        };
        let rr = a_rect(r);
        if rr.contiene(v.raton) {
            p.rellenar_redondeado(r, 8.0 * e, pal.tarjeta_sobre);
        }
        let lado = 20.0 * e;
        p.icono(
            icono,
            RectF {
                x: r.x + 10.0 * e,
                y: r.y + (fila - lado) / 2.0,
                ancho: lado,
                alto: lado,
            },
            pal.apagado,
        );
        let (_, th) = p.medir_texto(&texto, 13.5 * e);
        p.texto_linea(
            &texto,
            r.x + 42.0 * e,
            r.y + (fila - th) / 2.0,
            13.5 * e,
            r.ancho - 50.0 * e,
            pal.texto,
        );
        zonas.push((rr, Zona::Entrada(haz)));
        yy += fila;
    }
}
