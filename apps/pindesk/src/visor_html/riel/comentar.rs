//! **Las pegatinas de comentario sobre una pagina** (11-nov-2026): el visor
//! de HTML (paginas, cronogramas y presupuestos) y el lector de notas. El
//! usuario: «que el boton de comentar sea universal para todos los
//! formatos», y solo leyendo.
//!
//! Es el componente de todos los visores ([`crate::comentarios::Pegador`]:
//! el boton, la tira, la lista, el menu, el minichat), en **una ventana mas
//! encima de la pagina**, como el riel: un WebView2 tapa su sitio y Direct2D
//! no puede pintar encima en la misma ventana. La ventana deja pasar el
//! raton a la pagina (`poner_pasante`) salvo donde es suyo: el boton, la
//! tira, la lista, el menu y cada pegatina, o mientras se elige donde pegar
//! una, con su menu abierto o arrastrandola. Encima de la pagina no llegan
//! los movimientos del raton, asi que se mira donde esta en cada vuelta del
//! bucle del visor (a menudo solo con el raton dentro de la vista).
//!
//! **El ancla es la del formato**: `texto`, con su cita y su contexto, sobre
//! el texto de la pagina (`html`, el de las marcas de texto) o el Markdown
//! de la nota (`markdown`); ver `docs/comentarios.md` §3. La cita y buscarla
//! otra vez se cuentan aqui ([`Ancla::texto`], [`Ancla::ubicar`]); la pagina
//! solo dice su texto, que posicion hay bajo un punto y donde esta una
//! posicion (`window.__pixpinPeg`, `herramientas/lector-md/src/pegatinas-web.js`).
//! Lo que dice llega tarde (un guion del WebView2): pegar y soltar una
//! arrastrada se terminan al llegar la respuesta ([`Pegador::plantar`],
//! [`Pegador::mover_a`]). Donde cae cada pegatina se guarda en pixeles CSS
//! del documento, los de la tinta, y se vuelve a preguntar al desplazar y de
//! vez en cuando (la pagina se recoloca con el ancho).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use pindesk_comentarios::{Ancla, Sitio as SitioDelAncla};
use pindesk_geom::{Punto, Rect};
use pindesk_motor2d::camara::Camara;
use pindesk_render::MotorRender;
use pindesk_shell::overlay::EventoOverlay;

use super::{Capita, Pagina, capa_web};
use crate::comentarios::{Contexto, ModoVisor, Pedido, Pegador, Ubicar};

/// Cada cuanto se vuelve a preguntar donde estan (la pagina pudo
/// recolocarse: imagenes que llegan, otro ancho, una que se escribe sola).
const REFRESCAR: Duration = Duration::from_millis(1500);
/// Tras moverse la pagina, lo que se espera para volver a preguntar (el
/// editor de notas solo sabe donde esta lo que ha pintado).
const TRAS_MOVERSE: Duration = Duration::from_millis(150);
/// Una pregunta sin respuesta en este tiempo se da por perdida.
const SIN_RESPUESTA: Duration = Duration::from_millis(2000);
/// Cada cuanto se mira el raton con el dentro de la vista, y fuera.
const MIRAR_RATON_MS: u32 = 60;
const MIRAR_RATON_FUERA_MS: u32 = 400;

/// Lo que el riel sabe de la vista en esta vuelta.
pub(super) struct Vista {
    /// La vista en la pantalla.
    pub area: Rect,
    pub e: f32,
    /// Documento (pixeles CSS) a pixeles de la vista.
    pub camara: Camara,
    /// Lo que el zoom de pellizco adelanta la vista (pixeles CSS).
    pub vx: f32,
    pub vy: f32,
    pub modo: ModoVisor,
    /// La ventana del visor (duena del minichat).
    pub dueno: isize,
}

impl Vista {
    /// Un punto de la vista (pixeles) en el documento (pixeles CSS).
    fn a_documento(&self, q: (f32, f32)) -> (f32, f32) {
        let z = self.camara.zoom.max(1e-3);
        (q.0 / z + self.camara.x, q.1 / z + self.camara.y)
    }

    /// Un punto de la vista en la de la pagina (`clientX`, `clientY`).
    fn a_la_pagina(&self, q: (f32, f32)) -> (f32, f32) {
        let z = self.camara.zoom.max(1e-3);
        (q.0 / z + self.vx, q.1 / z + self.vy)
    }

    fn local(&self, p: Punto) -> (f32, f32) {
        ((p.x - self.area.x) as f32, (p.y - self.area.y) as f32)
    }

    fn dentro(&self, p: Punto) -> bool {
        let a = self.area;
        p.x >= a.x && p.y >= a.y && p.x < a.x + a.ancho as i32 && p.y < a.y + a.alto as i32
    }
}

/// La clave de un ancla en [`ComentariosWeb::donde`].
fn clave(a: &Ancla) -> String {
    serde_json::to_string(a).unwrap_or_default()
}

/// **Las anclas sobre la pagina**: donde cae cada una (lo ultimo que dijo
/// la pagina) con la camara de ahora. De la pantalla al ancla no se sabe
/// sin preguntar: eso va aparte ([`ComentariosWeb::evento`]).
struct UbicarWeb<'a> {
    donde: &'a HashMap<String, (f32, f32)>,
    camara: Camara,
}

impl Ubicar for UbicarWeb<'_> {
    fn a_pantalla(&self, a: &Ancla) -> Option<(f32, f32)> {
        let (x, y) = *self.donde.get(&clave(a))?;
        let c = self.camara;
        Some(((x - c.x) * c.zoom, (y - c.y) * c.zoom))
    }

    fn de_pantalla(&self, _p: (f32, f32)) -> Option<Ancla> {
        None
    }
}

/// Lo que contesta la pagina (`window.__pixpinPeg`).
#[derive(Debug, Default, serde::Deserialize)]
struct DeLaPagina {
    /// La version de su texto.
    #[serde(default)]
    v: f64,
    /// El texto, si cambio desde la version que se le dijo.
    #[serde(default)]
    texto: Option<String>,
    /// Donde esta cada posicion pedida, en el documento.
    #[serde(default)]
    cajas: Option<Vec<Option<[f32; 2]>>>,
    /// La posicion del texto bajo el punto pedido.
    #[serde(default)]
    pos: Option<f64>,
}

/// Para que se pregunto.
#[derive(Debug, Clone, PartialEq)]
enum Para {
    /// Donde estan: las claves en el orden de las posiciones pedidas.
    Cajas(Vec<String>),
    /// Pegar la del tipo elegido donde se pulso (punto del documento).
    Plantar((f32, f32)),
    /// Soltar la arrastrada `id` donde cayo (punto del documento).
    Mover(String, (f32, f32)),
}

/// **El guion de donde estan**: la version del texto (y el texto si no es
/// `v`) y, si es `v`, el punto del documento de cada posicion de `pos`.
fn guion_cajas(v: f64, pos: &[usize]) -> String {
    let lista = serde_json::to_string(pos).unwrap_or_else(|_| "[]".into());
    format!(
        "{}\n(function(v,pos){{var P=window.__pixpinPeg;if(!P)return null;var r={{v:P.version()}};\
if(r.v!==v){{r.texto=P.texto();return r;}}var s=window.__pixpinRiel.sitio();\
r.cajas=P.cajas(pos).map(function(c){{return c?[c[0]+s.x,c[1]+s.y]:null;}});return r;}})({v},{lista})",
        capa_web::INSTALAR
    )
}

/// **El guion de que hay bajo un punto** de la pagina (`clientX`,
/// `clientY`): la posicion del texto, y el texto si cambio desde `v`.
fn guion_pos(v: f64, x: f32, y: f32) -> String {
    let fin = |a: f32| if a.is_finite() { a } else { 0.0 };
    format!(
        "(function(v,x,y){{var P=window.__pixpinPeg;if(!P)return null;\
var r={{v:P.version(),pos:P.posEn(x,y)}};if(r.v!==v)r.texto=P.texto();return r;}})({v},{},{})",
        fin(x),
        fin(y)
    )
}

/// Las pegatinas de una pagina, su ventana y lo que se le pregunta.
pub(super) struct ComentariosWeb {
    pub(super) peg: Pegador,
    pub(super) capa: Capita,
    /// En que texto cuentan las anclas (`html` o `markdown`).
    sobre: &'static str,
    /// El texto de la pagina y su version.
    texto: Option<(f64, Vec<u16>)>,
    /// Donde cae cada ancla (por [`clave`]), en el documento.
    donde: HashMap<String, (f32, f32)>,
    buzon: Rc<RefCell<Vec<(Para, Option<DeLaPagina>)>>>,
    /// Preguntando donde estan, desde entonces.
    en_vuelo: Option<Instant>,
    refrescado: Instant,
    /// Hay que preguntar en cuanto se pueda.
    refrescar: bool,
    /// Lo que se puso por ultima vez (para ver si cambio).
    huella: u64,
    camara: Option<Camara>,
    modo: ModoVisor,
    pasante: bool,
    repintar: bool,
    /// Si el boton esta apartado (mover la vista).
    apartado: bool,
}

impl ComentariosWeb {
    /// Sobre la vista `area`, con su ventana poseida por `dueno` (la de la
    /// tinta: siempre encima de ella).
    pub(super) fn nuevo(
        motor: &MotorRender,
        d3d: &windows::Win32::Graphics::Direct3D11::ID3D11Device,
        dueno: windows::Win32::Foundation::HWND,
        area: Rect,
        documento: Option<&std::path::Path>,
        sobre: &'static str,
    ) -> Option<ComentariosWeb> {
        let capa = Capita::nueva(motor, d3d, dueno, area)?;
        capa.ventana.poner_sin_activar();
        capa.ventana.poner_pasante(true);
        Some(ComentariosWeb {
            peg: documento.map_or_else(Pegador::sin_fichero, Pegador::del_documento),
            capa,
            sobre,
            texto: None,
            donde: HashMap::new(),
            buzon: Rc::new(RefCell::new(Vec::new())),
            en_vuelo: None,
            refrescado: Instant::now(),
            refrescar: true,
            huella: 0,
            camara: None,
            modo: ModoVisor::Ver,
            pasante: true,
            repintar: true,
            apartado: false,
        })
    }

    fn contexto<'a>(v: &Vista, ubicar: &'a UbicarWeb<'a>) -> Contexto<'a> {
        Contexto {
            area: v.area,
            e: v.e,
            reserva_abajo: 0.0,
            ubicar,
            ocupado: false,
            dueno: v.dueno,
            modo: v.modo,
            atajo: None,
        }
    }

    /// Las anclas de texto de este visor (las de otro sitio no son suyas).
    fn mias(&self) -> impl Iterator<Item = &Ancla> {
        self.peg.pegatinas.vivas().map(|c| &c.ancla).filter(
            |a| matches!(a.sitio(), SitioDelAncla::Texto { sobre, .. } if sobre == self.sobre),
        )
    }

    /// Una huella de las anclas de ahora; 0 sin ninguna.
    fn huella_de_las_anclas(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        let mut n = 0usize;
        for a in self.mias() {
            clave(a).hash(&mut h);
            n += 1;
        }
        if n == 0 { 0 } else { h.finish() | 1 }
    }

    fn version(&self) -> f64 {
        self.texto.as_ref().map_or(-1.0, |(v, _)| *v)
    }

    fn preguntar(&self, pagina: &dyn Pagina, js: &str, para: Para) {
        let buzon = Rc::clone(&self.buzon);
        pagina.ejecutar(
            js,
            Box::new(move |json| {
                let de = serde_json::from_str::<Option<DeLaPagina>>(&json)
                    .ok()
                    .flatten();
                buzon.borrow_mut().push((para, de));
            }),
        );
    }

    /// Pregunta donde estan las de ahora (con el texto que se tiene).
    fn preguntar_donde(&mut self, pagina: &dyn Pagina) {
        let mut claves = Vec::new();
        let mut pos = Vec::new();
        let mut sin_sitio = Vec::new();
        if let Some((_, t)) = &self.texto {
            for a in self.mias() {
                match a.ubicar(t) {
                    Some((desde, _)) => {
                        claves.push(clave(a));
                        pos.push(desde);
                    }
                    // Lo citado ya no esta: sin sitio (sale en la lista).
                    None => sin_sitio.push(clave(a)),
                }
            }
        }
        for k in sin_sitio {
            self.donde.remove(&k);
        }
        let js = guion_cajas(self.version(), &pos);
        self.preguntar(pagina, &js, Para::Cajas(claves));
        self.en_vuelo = Some(Instant::now());
        self.refrescado = Instant::now();
        self.refrescar = false;
    }

    /// Lo que contesto la pagina. `true` si hay que repintar.
    fn atender(&mut self, v: &Vista) -> bool {
        let llegados: Vec<_> = self.buzon.borrow_mut().drain(..).collect();
        let mut repintar = false;
        for (para, de) in llegados {
            if matches!(para, Para::Cajas(_)) {
                self.en_vuelo = None;
            }
            // Sin `__pixpinPeg` (aun cargando): se vuelve a preguntar luego.
            let Some(de) = de else {
                continue;
            };
            if let Some(t) = &de.texto {
                self.texto = Some((de.v, t.encode_utf16().collect()));
                self.refrescar = true;
            }
            match para {
                Para::Cajas(claves) => {
                    let Some(cajas) = de.cajas.filter(|_| de.v == self.version()) else {
                        continue;
                    };
                    for (k, c) in claves.into_iter().zip(cajas) {
                        match c {
                            Some([x, y]) => {
                                self.donde.insert(k, (x, y));
                            }
                            None => {
                                self.donde.remove(&k);
                            }
                        }
                    }
                    repintar = true;
                }
                Para::Plantar(doc) => {
                    if let Some(a) = self.ancla_de(&de) {
                        self.donde.insert(clave(&a), doc);
                        self.refrescar = true;
                        let ubicar = UbicarWeb {
                            donde: &self.donde,
                            camara: v.camara,
                        };
                        // Su minichat (no vuelve hasta cerrarlo).
                        self.peg.plantar(a, &Self::contexto(v, &ubicar));
                        repintar = true;
                    }
                }
                Para::Mover(id, doc) => {
                    if let Some(a) = self.ancla_de(&de) {
                        self.donde.insert(clave(&a), doc);
                        self.refrescar = true;
                        self.peg.mover_a(&id, a);
                        repintar = true;
                    }
                }
            }
        }
        repintar
    }

    /// El ancla de la palabra bajo el punto que contesto la pagina.
    fn ancla_de(&self, de: &DeLaPagina) -> Option<Ancla> {
        let (version, t) = self.texto.as_ref()?;
        if *version != de.v {
            return None;
        }
        let p = de.pos.filter(|p| p.is_finite() && *p >= 0.0)? as usize;
        Ancla::texto(self.sobre, t, p, p)
    }

    /// **Cada vuelta del bucle del visor**: lo que contesto la pagina, lo
    /// que llego de otro aparato, si el raton es suyo y pintar.
    pub(super) fn tic(
        &mut self,
        v: &Vista,
        pagina: Option<&dyn Pagina>,
        motor: &MotorRender,
        tapado: bool,
    ) {
        if self.atender(v) {
            self.repintar = true;
        }
        if self.peg.al_dia() {
            self.repintar = true;
        }
        let huella = self.huella_de_las_anclas();
        if huella != self.huella {
            self.huella = huella;
            self.refrescar = true;
            self.repintar = true;
        }
        if v.modo != self.modo {
            self.modo = v.modo;
            self.repintar = true;
            // A editar: lo abierto se cierra (como en los demas visores).
            if !crate::comentarios::se_puede_comentar(v.modo) {
                self.peg.soltar();
            }
        }
        if self.camara != Some(v.camara) {
            self.camara = Some(v.camara);
            self.repintar = true;
            if self.refrescado.elapsed() >= TRAS_MOVERSE {
                self.refrescar = true;
            }
        }
        if self.en_vuelo.is_some_and(|t| t.elapsed() > SIN_RESPUESTA) {
            self.en_vuelo = None;
        }
        if let Some(pg) = pagina
            && self.en_vuelo.is_none()
            && self.huella != 0
            && (self.refrescar || self.refrescado.elapsed() >= REFRESCAR)
        {
            self.preguntar_donde(pg);
        }
        // El raton: suyo o de la pagina.
        let raton = pindesk_shell::overlay::raton_en_pantalla();
        let ubicar = UbicarWeb {
            donde: &self.donde,
            camara: v.camara,
        };
        let cx = Self::contexto(v, &ubicar);
        let quiere = v.dentro(raton) && !tapado && self.peg.quiere_el_raton(v.local(raton), &cx);
        if quiere == self.pasante {
            self.pasante = !quiere;
            self.capa.ventana.poner_pasante(self.pasante);
        }
        if self.capa.colocar(v.area) {
            self.repintar = true;
        }
        if self.repintar {
            self.repintar = false;
            if let Ok(destino) = self.capa.superficie.empezar(motor) {
                let peg = &self.peg;
                let _ = motor.dibujar(&destino, |p| {
                    p.limpiar_transparente();
                    peg.pintar_pegatinas(p, &ubicar, v.e);
                    peg.pintar_interfaz(p, &cx, 8.0 * v.e);
                });
                let _ = self.capa.superficie.presentar();
            }
        }
        if !self.capa.visible {
            self.capa.mostrar(true);
        }
    }

    /// **Un evento de su ventana** (solo llegan donde el raton es suyo).
    /// Devuelve el punto del documento al que llevar la vista (una de la
    /// lista) y la rueda que hay que pasarle a la pagina.
    pub(super) fn evento(
        &mut self,
        ev: &EventoOverlay,
        v: &Vista,
        pagina: Option<&dyn Pagina>,
    ) -> (Option<(f32, f32)>, Option<i32>) {
        let ubicar = UbicarWeb {
            donde: &self.donde,
            camara: v.camara,
        };
        let cx = Self::contexto(v, &ubicar);
        match *ev {
            EventoOverlay::Pintar | EventoOverlay::CambioDpi => {
                self.repintar = true;
                return (None, None);
            }
            // Pegar: lo que hay bajo el clic lo sabe la pagina.
            EventoOverlay::BotonPulsado(p)
                if self.peg.plantando()
                    && crate::comentarios::se_puede_comentar(v.modo)
                    && !self.peg.sobre_la_interfaz(v.local(p), &cx) =>
            {
                if let Some(pg) = pagina {
                    let q = v.local(p);
                    let (x, y) = v.a_la_pagina(q);
                    let js = guion_pos(self.version(), x, y);
                    self.preguntar(pg, &js, Para::Plantar(v.a_documento(q)));
                }
                return (None, None);
            }
            // Soltar una arrastrada: donde cae, tambien.
            EventoOverlay::BotonSoltado(p) => {
                if let (Some(pg), Some((id, ancla))) =
                    (pagina, self.peg.soltaria_en(v.local(p), v.e))
                {
                    let (x, y) = v.a_la_pagina(ancla);
                    let js = guion_pos(self.version(), x, y);
                    self.preguntar(pg, &js, Para::Mover(id, v.a_documento(ancla)));
                }
            }
            _ => {}
        }
        let r = self.peg.evento(ev, &cx);
        if let Some(c) = r.cursor {
            self.capa.ventana.poner_cursor(c);
        }
        if r.repintar {
            self.repintar = true;
        }
        let ir = match r.pedido {
            Some(Pedido::IrA(a)) => self.donde.get(&clave(&a)).copied(),
            _ => None,
        };
        // La rueda sobre ella (eligiendo donde pegar, con la ventana entera
        // suya) sigue moviendo la pagina.
        let rueda = match *ev {
            EventoOverlay::Rueda(d) if !r.consumido => Some(d),
            _ => None,
        };
        (ir, rueda)
    }

    /// Escape: cierra lo abierto. `true` si habia algo.
    /// Apartar el boton mientras se desplaza la pagina
    /// (`crate::comentarios::Pegador::apartar`), repintando si cambia.
    pub(super) fn apartar(&mut self, si: bool) {
        if si != self.apartado {
            self.apartado = si;
            self.peg.apartar(si);
            self.repintar = true;
        }
    }

    pub(super) fn soltar(&mut self) -> bool {
        let habia = self.peg.soltar();
        if habia {
            self.repintar = true;
        }
        habia
    }

    pub(super) fn esconder(&mut self) {
        self.capa.mostrar(false);
    }

    /// Cuanto puede dormir el bucle: con el raton dentro, poco (para coger
    /// el raton a tiempo encima de una pegatina o del boton).
    pub(super) fn tope_ms(&self, v: &Vista) -> u32 {
        if v.dentro(pindesk_shell::overlay::raton_en_pantalla()) || self.en_vuelo.is_some() {
            MIRAR_RATON_MS
        } else {
            MIRAR_RATON_FUERA_MS
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_guiones_llevan_la_version_y_no_cuelan_lo_que_no_es_un_numero() {
        let g = guion_cajas(3.0, &[4, 17]);
        assert!(g.starts_with(capa_web::INSTALAR));
        assert!(g.ends_with("})(3,[4,17])"), "{g}");
        assert!(guion_cajas(-1.0, &[]).ends_with("})(-1,[])"));
        let g = guion_pos(2.0, 10.5, f32::NAN);
        assert!(g.ends_with("})(2,10.5,0)"), "{g}");
    }

    #[test]
    fn de_la_vista_al_documento_y_a_la_pagina() {
        let v = Vista {
            area: Rect {
                x: 100,
                y: 50,
                ancho: 800,
                alto: 600,
            },
            e: 1.5,
            camara: Camara {
                x: 0.0,
                y: 1000.0,
                zoom: 2.0,
            },
            vx: 0.0,
            vy: 0.0,
            modo: ModoVisor::Ver,
            dueno: 0,
        };
        assert_eq!(v.a_documento((200.0, 100.0)), (100.0, 1050.0));
        assert_eq!(v.a_la_pagina((200.0, 100.0)), (100.0, 50.0));
        assert_eq!(v.local(Punto { x: 150, y: 60 }), (50.0, 10.0));
        assert!(v.dentro(Punto { x: 100, y: 50 }));
        // Caso negativo: el borde de la derecha ya es fuera.
        assert!(!v.dentro(Punto { x: 900, y: 60 }));
        // Y lo que dijo la pagina de un ancla vuelve a la vista.
        let a = Ancla::texto("html", &"La losa".encode_utf16().collect::<Vec<_>>(), 4, 4).unwrap();
        let mut donde = HashMap::new();
        donde.insert(clave(&a), (100.0, 1050.0));
        let u = UbicarWeb {
            donde: &donde,
            camara: v.camara,
        };
        assert_eq!(u.a_pantalla(&a), Some((200.0, 100.0)));
        assert!(u.de_pantalla((1.0, 1.0)).is_none());
    }

    #[test]
    fn la_respuesta_de_la_pagina_se_entiende_y_null_es_nada() {
        let d: Option<DeLaPagina> =
            serde_json::from_str(r#"{"v":2,"cajas":[[1,2],null],"pos":5}"#).unwrap();
        let d = d.unwrap();
        assert_eq!(d.v, 2.0);
        assert_eq!(d.cajas.unwrap(), vec![Some([1.0, 2.0]), None]);
        assert_eq!(d.pos, Some(5.0));
        let n: Option<DeLaPagina> = serde_json::from_str("null").unwrap();
        assert!(n.is_none());
    }
}
