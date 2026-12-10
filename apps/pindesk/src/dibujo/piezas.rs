//! **El panel de las piezas de anotar** (`PanelDePiezas` del movil,
//! 22-nov-2026; Android 0.250 y 0.251): sale con la herramienta `Piezas` en
//! el lienzo y en todos los visores y lo elegido se pone con un clic en el
//! documento o con «Poner».
//!
//! En el movil es una hoja que sube desde abajo; en la tableta, un panel
//! lateral de alto completo de unos 400 dp y nunca mas del 45 % del ancho.
//! **Aqui es ese panel lateral**, una isla de Aurora a la izquierda, bajo la
//! barra si le cae encima:
//!
//! - arriba el titulo, ★ (guardar como favorito, con nombre opcional), «⋯»
//!   (volver a la de fabrica, rodear lo marcado) y ✕ (cerrar: vuelve a
//!   elegir); debajo las pestanas **Galeria** (la primera, Android
//!   `8d047e0a`, 7-dic-2026), **Mias** y **«+ Crear»**, el constructor;
//! - **Crear**: las categorias y las piezas, la **previsualizacion en vivo**
//!   (el mismo pintor del lienzo, a los pixeles por unidad del visor) con su
//!   lupa (`pindesk_motor2d::piezas::lupa`: la rueda, Ctrl+rueda, el
//!   pellizco del panel tactil, arrastrar, el doble clic y «−», «+» y
//!   «Encajar», que solo salen con el raton encima: Android `2412d815`,
//!   29-nov-2026, los quito porque tapaban la pieza), los ajustes en tres grupos —texto, estilo y opciones—, que
//!   se desplazan con la rueda, y abajo **«Poner»** (o «Aplicar» con una
//!   pieza marcada: el panel la edita);
//! - **Galeria**: «+ Crear una figura nueva», las **plantillas** (los
//!   favoritos) y las **piezas del constructor**, en cuadriculas de
//!   miniaturas; un clic carga una plantilla o abre la pieza en «+», y «⋯»
//!   (o el boton derecho) renombra o borra una plantilla. Se guardan en
//!   `piezas-favoritas.json` y viajan como `figuras.json`
//!   (`crate::piezas_favoritas`). Cada miniatura se construye una vez y se
//!   pinta a su mapa (Android `5fa2739a`, `df496feb`): despues solo se copia.
//!
//! **La pieza cae en la zona visible** (`zona_visible` del motor): el panel
//! le dice a la mano que se ve del documento —la ventana menos el panel y la
//! barra— y «Poner» la centra ahi; un clic junto al panel la corre lo justo.
//!
//! La logica (que es cada pieza, como se pone, como se rehace, la lupa, la
//! zona visible y los favoritos) es del motor (`pindesk_motor2d::piezas`);
//! aqui solo van el panel, sus clics y sus teclas, y el puente con la mano.
//!
//! El estado es del hilo, como el desplegable de `panel_dibujo`: lo pintan
//! funciones que no tienen la mano (`ventana_editor::pintar_barra_y_panel`),
//! y la pieza elegida y su color se quedan al pasar de un visor a otro.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use pindesk_geom::{Punto, Rect};
use pindesk_motor2d::Elemento;
use pindesk_motor2d::escena::Escena;
use pindesk_motor2d::figuras_propias::libreria::FormatoAlCompartir;
use pindesk_motor2d::gesto::{Gesto, Herramienta};
use pindesk_motor2d::piezas::catalogo::{self, Categoria, Entrada};
use pindesk_motor2d::piezas::construir::medidor_real;
use pindesk_motor2d::piezas::en_escena;
use pindesk_motor2d::piezas::favoritos::{self, Favorito};
use pindesk_motor2d::piezas::lupa::{self, Lupa, Marco};
use pindesk_motor2d::piezas::mano::{ManoDePiezas, Toque};
use pindesk_motor2d::piezas::muestra;
use pindesk_motor2d::piezas::zona_visible::{self, Caja};
use pindesk_motor2d::piezas::{ColorDePieza, Receta, TipoDePieza, escala, tintas};
use pindesk_render::{Color, Pintor, RectF};
use pindesk_shell::gestos_tactiles::RuedaCruda;
use pindesk_shell::overlay::EventoOverlay;

use super::mano::{Atendido, Repinte, Vista};
use crate::caja_dibujo::hex;
use crate::imagenes_lienzo::ImagenesLienzo;

mod mias;

/// Lo que dura el aviso de «Guardado en la galeria».
const AVISO: Duration = Duration::from_millis(2500);
/// Dos clics en la previsualizacion a menos de esto son un doble clic.
const DOBLE_CLIC: Duration = Duration::from_millis(450);

/// Lo que hace cada sitio del panel.
#[derive(Debug, Clone, PartialEq)]
enum Accion {
    Categoria(Categoria),
    Entrada(Entrada),
    Color(ColorDePieza),
    Sello(usize),
    SelloRfi,
    SelloLibre,
    ConFecha,
    GrupoEmoji(usize),
    Emoji(String),
    /// Escribir en un campo de la receta.
    Campo(&'static str, bool),
    /// El texto del punto siguiente (la insignia, para el acta).
    Punto,
    /// El numero de la insignia marcada.
    Numero,
    /// Un paso de un mando con numero (ancho, giro, tamano).
    Paso {
        campo: &'static str,
        delta: f64,
        min: f64,
        max: f64,
        si_no: f64,
    },
    Aplicar,
    Rodear,
    Pestana(Pestana),
    /// ★: guardar lo de ahora como favorito (pide el nombre).
    Estrella,
    /// Escribir el nombre del favorito.
    CampoNombre,
    GuardarNombre,
    CancelarNombre,
    /// Un favorito de la galeria: cargarlo.
    Cargar(String),
    /// Una pieza del constructor desde la galeria: abrirla en «+».
    DeLaGaleria(Entrada),
    /// «Crear una figura nueva» (el «+» de la galeria).
    NuevaFigura,
    /// Su «⋯»: renombrar o borrar.
    MenuDe(String),
    Renombrar(String),
    Borrar(String),
    /// «⋯» de arriba.
    Mas,
    Restablecer,
    Cerrar,
    Poner,
    Encajar,
    Acercar,
    Alejar,
    /// La caja de la previsualizacion: arrastrar y doble clic.
    Muestra,
    /// Girar lo de la previsualizacion estos grados (sus asas ⟲ ⟳).
    Girar(f64),
    /// Su tamano y su giro de fabrica.
    TamanoDeFabrica,
    /// «Mias»: coger una figura.
    Mia(String),
    /// Borrar una figura (su menu del boton derecho).
    MiaBorrar(String),
    /// Compartir una figura en un formato (su menu del boton derecho: PNG
    /// primero, Android `246201d8`).
    MiaCompartir(String, FormatoAlCompartir),
    /// «Anadir la mia» o «Foto»: el cuadro de Windows.
    MiaPedir(mias::Pedido),
    /// La tarjeta del portapapeles: pegarlo o «Ahora no».
    MiaPegar,
    MiaDescartar,
    /// Un boton del taller de la figura.
    Taller(mias::Orden),
    /// El fondo de un menu: no hace nada, pero el clic no pasa debajo.
    Nada,
}

/// Donde se escribe.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Foco {
    Campo(&'static str, bool),
    Punto,
    Numero,
    Nombre,
}

/// Las pestanas del panel: **la galeria primero** y el constructor en «+»
/// (Android `8d047e0a`, 6-dic-2026: «la galeria primero y el constructor en
/// "+"»).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Pestana {
    /// Las plantillas (los favoritos ★) y las piezas del constructor.
    #[default]
    Galeria,
    /// Las figuras propias y la foto (`mias`).
    Mias,
    /// El constructor («+»).
    Crear,
}

/// Una miniatura de la galeria: un favorito (por su sitio en la lista) o
/// una pieza del constructor.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Miniatura {
    Favorito(usize),
    Pieza(Entrada),
}

/// La pieza marcada que se esta editando.
#[derive(Debug, Clone)]
struct Edicion {
    grupo: String,
    version: u32,
    receta: Receta,
}

/// El nombre que se escribe: el de un favorito nuevo (`id` a `None`) o el
/// nuevo de uno de la galeria.
#[derive(Debug, Clone)]
struct Nombrando {
    id: Option<String>,
    texto: String,
}

struct Panel {
    mano: ManoDePiezas,
    categoria: Categoria,
    entrada: Entrada,
    color: ColorDePieza,
    /// Lo escrito en cada pieza, mientras dure la sesion.
    recetas: HashMap<Entrada, Receta>,
    edicion: Option<Edicion>,
    foco: Option<Foco>,
    grupo_emoji: usize,
    recientes: Vec<String>,
    /// Lo ultimo que se le dio a la mano: solo se le vuelve a dar si cambia
    /// (el kit, tras su primer toque, deja la insignia en la mano).
    cogido: Option<(Entrada, Receta)>,
    /// Si la herramienta estaba puesta en el ultimo aviso.
    activa: bool,
    hay_seleccion: bool,
    /// Donde va el panel (coordenadas del escritorio): la zona del panel de
    /// propiedades del ultimo aviso.
    zona: Option<Rect>,
    /// La barra de herramientas (coordenadas del escritorio), del ultimo
    /// pintado: el panel empieza bajo ella si le cae encima, y tapa.
    barra: Option<Rect>,
    /// La escala de la capa que puso el anfitrion (el PDF, por hoja), si no
    /// es la de la escena.
    escala_de_la_capa: Option<f64>,
    /// La de la ultima vez que se miro la escena (para pintar la muestra).
    k: f64,
    /// Los pixeles de pantalla por unidad de la capa del visor: el tope del
    /// encaje de la previsualizacion.
    px_por_unidad: f64,
    pestana: Pestana,
    lupa: Lupa,
    nombrando: Option<Nombrando>,
    /// El favorito con su «⋯» abierto.
    menu_de: Option<String>,
    /// El «⋯» de arriba, abierto.
    menu_mas: bool,
    /// Cuando se guardo el ultimo favorito (para su aviso).
    aviso: Option<Instant>,
    /// Los favoritos, sin los borrados, y la hora del fichero leido.
    ruta_favoritos: Option<PathBuf>,
    favoritos: Vec<Favorito>,
    leidos: Option<Option<SystemTime>>,
    /// El raton, del ultimo movimiento: la rueda no trae donde esta.
    raton: Option<(f32, f32)>,
    /// Arrastrando la previsualizacion: el ultimo punto.
    arrastre: Option<(f32, f32)>,
    /// El ultimo clic en la previsualizacion, para el doble clic.
    ultimo_clic: Option<(Instant, f32, f32)>,
    /// Lo que se ha bajado la lista (los ajustes o la galeria), en pixeles.
    desplazado: f32,
    desplazado_max: f32,
    /// Lo pintado la ultima vez: el marco, la escala de la interfaz, la caja
    /// de la previsualizacion y su marco de lupa, la lista y cada sitio que
    /// se pulsa.
    marco: Option<RectF>,
    e: f32,
    caja_muestra: Option<RectF>,
    marco_lupa: Option<Marco>,
    lista: Option<RectF>,
    botones: Vec<(RectF, Accion)>,
    /// **El tamano de lo que se pone** (la rueda encima de la
    /// previsualizacion): multiplica la escala de la capa.
    aumento: f64,
    /// «Mias»: las figuras propias, la foto y su taller.
    mias: mias::Mias,
}

impl Default for Panel {
    fn default() -> Self {
        Panel {
            mano: ManoDePiezas::default(),
            categoria: Categoria::Notas,
            entrada: Entrada::Nota,
            color: ColorDePieza::Amarillo,
            recetas: HashMap::new(),
            edicion: None,
            foco: None,
            grupo_emoji: 0,
            recientes: Vec::new(),
            cogido: None,
            activa: false,
            hay_seleccion: false,
            zona: None,
            barra: None,
            escala_de_la_capa: None,
            k: 1.0,
            px_por_unidad: 1.0,
            pestana: Pestana::Galeria,
            lupa: Lupa::default(),
            nombrando: None,
            menu_de: None,
            menu_mas: false,
            aviso: None,
            ruta_favoritos: None,
            favoritos: Vec::new(),
            leidos: None,
            raton: None,
            arrastre: None,
            ultimo_clic: None,
            desplazado: 0.0,
            desplazado_max: 0.0,
            marco: None,
            e: 1.0,
            caja_muestra: None,
            marco_lupa: None,
            lista: None,
            botones: Vec::new(),
            aumento: 1.0,
            mias: mias::Mias::default(),
        }
    }
}

/// Lo que puede crecer o encoger una pieza con la rueda.
const AUMENTO: (f64, f64) = (0.25, 8.0);

/// Cuanto agranda un paso de la rueda (120): 2^(1/4), un cuarto de octava.
fn paso_de_aumento(delta: i32) -> f64 {
    2f64.powf(delta as f64 / 120.0 / 4.0)
}

/// **El giro de fabrica** de las piezas que giran (las que llevan `giro` en
/// su receta: la nota, el acta y el sello); `None` si no gira.
fn giro_de_fabrica(tipo: TipoDePieza) -> Option<f64> {
    match tipo {
        TipoDePieza::Nota | TipoDePieza::Acta => Some(-2.0),
        TipoDePieza::Sello => Some(-5.0),
        _ => None,
    }
}

/// El giro nuevo tras girar `delta` grados, entre -180 y 180.
fn girado(giro: f64, delta: f64) -> f64 {
    let g = (giro + delta).rem_euclid(360.0);
    if g > 180.0 { g - 360.0 } else { g }
}

thread_local! {
    static PANEL: RefCell<Panel> = RefCell::new(Panel::default());
}

fn t(clave: &str) -> String {
    crate::panel_dibujo::textos().t(clave)
}

/// Un texto con el nombre de un formato (`{ $formato }`), que no se traduce.
fn t_formato(clave: &str, formato: &str) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("formato", formato);
    crate::panel_dibujo::textos().t_args(clave, &args)
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// La fecha corta de hoy, «21 nov», en el idioma de la aplicacion.
fn fecha_corta() -> String {
    crate::ventana_chat::fecha_corta(crate::panel_dibujo::textos(), ahora_ms())
}

/// Los mandos de la lupa se ven con el raton dentro de la caja de la
/// previsualizacion (ver `Panel::encima_de_la_muestra`).
fn lupa_a_la_vista(caja: Option<RectF>, raton: Option<(f32, f32)>) -> bool {
    matches!((caja, raton), (Some(c), Some(q)) if dentro(&c, q))
}

fn dentro(r: &RectF, (x, y): (f32, f32)) -> bool {
    x >= r.x && x <= r.x + r.ancho && y >= r.y && y <= r.y + r.alto
}

/// Lo de `r` que cae dentro de `recorte`, si algo.
fn recortado(r: RectF, recorte: RectF) -> Option<RectF> {
    let (x0, y0) = (r.x.max(recorte.x), r.y.max(recorte.y));
    let x1 = (r.x + r.ancho).min(recorte.x + recorte.ancho);
    let y1 = (r.y + r.alto).min(recorte.y + recorte.alto);
    (x1 > x0 && y1 > y0).then_some(RectF {
        x: x0,
        y: y0,
        ancho: x1 - x0,
        alto: y1 - y0,
    })
}

fn caja_de_rect(r: RectF) -> Caja {
    Caja::nueva(
        r.x as f64,
        r.y as f64,
        (r.x + r.ancho) as f64,
        (r.y + r.alto) as f64,
    )
}

impl Panel {
    /// La receta que se edita ahora: la de la pieza marcada, o la de la
    /// entrada elegida con el color elegido.
    fn receta(&self) -> Receta {
        if let Some(e) = &self.edicion {
            return e.receta.clone();
        }
        let r = self.recetas.get(&self.entrada).cloned().unwrap_or_else(|| {
            catalogo::de_fabrica(self.entrada, self.color, &|k| t(k), &fecha_corta())
        });
        r.con_color(self.color)
    }

    /// La receta de `entrada` para su miniatura de la galeria: la escrita en
    /// esta sesion, o la de fabrica, con el color elegido.
    fn receta_de_la_galeria(&self, entrada: Entrada) -> Receta {
        let r = self.recetas.get(&entrada).cloned().unwrap_or_else(|| {
            catalogo::de_fabrica(entrada, self.color, &|k| t(k), &fecha_corta())
        });
        r.con_color(self.color)
    }

    /// La entrada de lo que se ve: la de la pieza marcada (por su tipo) o la
    /// elegida. `None` si no es una pieza con receta (la nube, el acta).
    fn entrada_de_ahora(&self) -> Option<Entrada> {
        match &self.edicion {
            Some(e) => Entrada::del_tipo(e.receta.tipo),
            None => self.entrada.tipo().map(|_| self.entrada),
        }
    }

    fn cambiar(&mut self, f: impl FnOnce(Receta) -> Receta) {
        let r = f(self.receta());
        match &mut self.edicion {
            Some(e) => e.receta = r,
            None => {
                self.recetas.insert(self.entrada, r);
            }
        }
    }

    /// La escala de la capa: la que puso el anfitrion, o la de la escena.
    fn escala_de(&self, escena: &Escena) -> f64 {
        self.escala_de_la_capa
            .unwrap_or_else(|| escala::de_la_escena(escena))
    }

    /// **Si el raton esta encima de la previsualizacion**: solo entonces se
    /// ven «−», «+», «Encajar» y el tanto por ciento (Android `2412d815`,
    /// 29-nov-2026: en el telefono se quitaron porque tapaban la pieza; aqui
    /// salen al pasar el raton, como los mandos de un video). La rueda, el
    /// pellizco, arrastrar y el doble clic valen siempre.
    fn encima_de_la_muestra(&self) -> bool {
        lupa_a_la_vista(self.caja_muestra, self.raton)
    }

    /// Otra pieza en la previsualizacion: entera otra vez y la lista arriba.
    fn encajar(&mut self) {
        self.lupa = Lupa::default();
        self.desplazado = 0.0;
    }

    /// La mano al dia con el panel y lo marcado (el `LaunchedEffect` del
    /// panel del movil).
    fn sincronizar(&mut self, gesto: &mut Gesto, escena: &Escena) {
        let activa = gesto.herramienta == Herramienta::Piezas;
        if activa && !self.activa {
            self.cogido = None;
        }
        self.activa = activa;
        if !activa {
            self.foco = None;
            self.arrastre = None;
            self.menu_mas = false;
            self.menu_de = None;
            gesto.escribe_en_panel = false;
            return;
        }
        self.k = self.escala_de(escena);
        self.hay_seleccion = !gesto.seleccion.esta_vacia();
        match en_escena::marcada(escena, gesto.seleccion.ids()) {
            Some(p) => {
                let version = escena.buscar(p.base).map_or(0, |e| e.version);
                let otra = self
                    .edicion
                    .as_ref()
                    .is_none_or(|e| e.grupo != p.grupo || e.version != version);
                if otra {
                    if self.edicion.as_ref().is_none_or(|e| e.grupo != p.grupo) {
                        // Editar otra puesta: sus valores y entera.
                        if self.foco != Some(Foco::Nombre) {
                            self.foco = None;
                        }
                        self.pestana = Pestana::Crear;
                        self.encajar();
                    }
                    self.edicion = Some(Edicion {
                        grupo: p.grupo,
                        version,
                        receta: p.receta,
                    });
                }
                self.mano.soltar();
                self.cogido = None;
            }
            None => {
                if self.edicion.take().is_some() {
                    if self.foco != Some(Foco::Nombre) {
                        self.foco = None;
                    }
                    self.encajar();
                }
                let r = self.receta();
                if self.cogido.as_ref() != Some(&(self.entrada, r.clone())) {
                    match self.entrada {
                        Entrada::Nube => self.mano.coger_nube(),
                        Entrada::Kit => self.mano.coger(
                            r.clone(),
                            Some(catalogo::acta_de_fabrica(self.color, &|k| t(k))),
                        ),
                        _ => self.mano.coger(r.clone(), None),
                    }
                    self.cogido = Some((self.entrada, r));
                }
            }
        }
        gesto.escribe_en_panel = self.foco.is_some();
    }

    /// **Lo que se ve del documento**, para la mano: la ventana menos el
    /// panel y la barra, en unidades de la capa.
    fn poner_zona_visible(&mut self, vista: &Vista<'_>) {
        let Some(marco) = self.marco else {
            self.mano.zona_visible = None;
            return;
        };
        let a = vista.area;
        let lienzo = Caja::nueva(a.x as f64, a.y as f64, a.derecha() as f64, a.abajo() as f64);
        let mut tapas = vec![caja_de_rect(marco)];
        if let Some(b) = self.barra {
            tapas.push(Caja::nueva(
                b.x as f64,
                b.y as f64,
                b.derecha() as f64,
                b.abajo() as f64,
            ));
        }
        let z = zona_visible::de(lienzo, &tapas);
        // Un poco de aire con lo que tapa.
        let aire = (12.0 * self.e as f64)
            .min(z.ancho() / 4.0)
            .min(z.alto() / 4.0);
        let esquina = |x: f64, y: f64| {
            vista.al_documento(Punto {
                x: x.round() as i32,
                y: y.round() as i32,
            })
        };
        let p1 = esquina(z.x1 + aire, z.y1 + aire);
        let p2 = esquina(z.x2 - aire, z.y2 - aire);
        self.mano.zona_visible = Some(Caja::nueva(
            p1.x.min(p2.x) as f64,
            p1.y.min(p2.y) as f64,
            p1.x.max(p2.x) as f64,
            p1.y.max(p2.y) as f64,
        ));
    }

    /// Los favoritos al dia con su fichero (llega otro de la sincro, o se
    /// guardo uno): se vuelve a leer si cambio su hora.
    fn favoritos_al_dia(&mut self) {
        let ruta = self.ruta();
        let hora = std::fs::metadata(&ruta).and_then(|m| m.modified()).ok();
        if self.leidos == Some(hora) {
            return;
        }
        self.favoritos = favoritos::vivos(&favoritos::leer(&ruta));
        self.leidos = Some(hora);
    }

    fn ruta(&mut self) -> PathBuf {
        self.ruta_favoritos
            .get_or_insert_with(crate::piezas_favoritas::ruta)
            .clone()
    }

    /// Guardar el nombre escrito: un favorito nuevo con lo de ahora, o el
    /// nombre nuevo de uno de la galeria.
    fn confirmar_nombre(&mut self) {
        let Some(n) = self.nombrando.take() else {
            return;
        };
        if self.foco == Some(Foco::Nombre) {
            self.foco = None;
        }
        let ruta = self.ruta();
        match n.id {
            None => {
                let Some(entrada) = self.entrada_de_ahora() else {
                    return;
                };
                let f = favoritos::nuevo(entrada, &self.receta(), &n.texto, ahora_ms());
                if crate::piezas_favoritas::guardar(&ruta, f) {
                    self.aviso = Some(Instant::now());
                }
            }
            Some(id) => {
                crate::piezas_favoritas::renombrar(&ruta, &id, &n.texto);
            }
        }
        self.leidos = None;
    }

    /// Carga el favorito `id`: su pieza, su color y sus textos, en Crear.
    fn cargar(&mut self, id: &str, gesto: &mut Gesto) {
        self.favoritos_al_dia();
        let Some(f) = self.favoritos.iter().find(|f| f.id == id).cloned() else {
            return;
        };
        if self.edicion.take().is_some() {
            gesto.seleccion.limpiar();
        }
        self.entrada = f.entrada;
        self.categoria = f.entrada.categoria();
        self.color = f.receta.color;
        self.recetas.insert(f.entrada, f.receta);
        self.pestana = Pestana::Crear;
        self.encajar();
    }

    /// El valor de lo que se escribe en `foco`.
    fn valor(&self, foco: Foco) -> String {
        match foco {
            Foco::Campo(c, _) => self.receta().t(c, "").to_string(),
            Foco::Punto => self.mano.texto_del_punto.clone(),
            Foco::Numero => (self.receta().n("numero", 1.0) as i64).to_string(),
            Foco::Nombre => self
                .nombrando
                .as_ref()
                .map(|n| n.texto.clone())
                .unwrap_or_default(),
        }
    }

    fn poner_valor(&mut self, foco: Foco, v: String) {
        match foco {
            Foco::Campo(c, _) => self.cambiar(|r| r.con(c, v)),
            Foco::Punto => self.mano.texto_del_punto = v,
            Foco::Numero => {
                if let Ok(n) = v.trim().parse::<i64>() {
                    self.cambiar(|r| r.con_n("numero", n.max(1) as f64));
                }
            }
            Foco::Nombre => {
                if let Some(n) = &mut self.nombrando {
                    n.texto = v;
                }
            }
        }
    }

    /// Un clic en `a`. Devuelve si cambio el dibujo.
    fn pulsar(&mut self, a: Accion, gesto: &mut Gesto, escena: &mut Escena) -> bool {
        // Un clic en otra cosa deja de escribir.
        if !matches!(
            a,
            Accion::Campo(..) | Accion::Punto | Accion::Numero | Accion::CampoNombre
        ) {
            self.foco = None;
        }
        // Y cierra los menus que no son el suyo.
        if !matches!(a, Accion::Mas | Accion::Nada) {
            self.menu_mas = false;
        }
        if !matches!(a, Accion::MenuDe(_) | Accion::Nada) {
            self.menu_de = None;
        }
        if !matches!(a, Accion::MiaBorrar(_) | Accion::Nada) {
            self.mias.menu_de = None;
        }
        match a {
            Accion::Categoria(c) => {
                self.categoria = c;
                if !c.entradas().contains(&self.entrada) {
                    self.entrada = c.entradas()[0];
                    self.encajar();
                }
            }
            Accion::Entrada(e) => {
                if e != self.entrada {
                    self.encajar();
                }
                self.entrada = e;
            }
            Accion::Color(c) => match &mut self.edicion {
                Some(e) => e.receta.color = c,
                None => self.color = c,
            },
            Accion::Sello(i) => {
                let (clave, tinta) = catalogo::SELLOS[i];
                let texto = t(clave);
                self.cambiar(|r| r.con("texto", texto).con("tinta", tinta));
            }
            Accion::SelloRfi => self.cambiar(|r| {
                r.con("texto", catalogo::SELLO_RFI)
                    .con("tinta", tintas::MORADO)
            }),
            Accion::SelloLibre => self.cambiar(|r| r.con("texto", "").con("tinta", tintas::ROJO)),
            Accion::ConFecha => {
                let con = !self.receta().t("fecha", "").trim().is_empty();
                let fecha = if con {
                    String::new()
                } else {
                    fecha_corta().to_uppercase()
                };
                self.cambiar(|r| r.con("fecha", fecha));
            }
            Accion::GrupoEmoji(i) => self.grupo_emoji = i.min(catalogo::EMOJIS.len() - 1),
            Accion::Emoji(e) => {
                self.recientes = catalogo::con_reciente(&self.recientes, &e);
                self.cambiar(|r| r.con("emoji", e));
            }
            Accion::Campo(c, largo) => self.foco = Some(Foco::Campo(c, largo)),
            Accion::Punto => self.foco = Some(Foco::Punto),
            Accion::Numero => self.foco = Some(Foco::Numero),
            Accion::Paso {
                campo,
                delta,
                min,
                max,
                si_no,
            } => self.cambiar(|r| {
                let v = (r.n(campo, si_no) + delta).clamp(min, max);
                r.con_n(campo, v.round())
            }),
            Accion::Aplicar => {
                if let Some(e) = self.edicion.clone() {
                    let antes = escena.pasos_cerrados();
                    let hecho =
                        en_escena::rehacer(escena, &e.grupo, &e.receta, &medidor_real, ahora_ms());
                    tras_un_cambio(escena, antes);
                    // Queda marcada entera, como en el movil.
                    let ids: Vec<u64> = escena
                        .visibles()
                        .filter(|x| en_escena::grupo_de(x).as_deref() == Some(e.grupo.as_str()))
                        .map(|x| x.id)
                        .collect();
                    gesto.seleccion.poner_todos(ids);
                    self.sincronizar(gesto, escena);
                    return hecho;
                }
            }
            Accion::Rodear => {
                let k = self.escala_de(escena);
                let marcados: Vec<u64> = gesto.seleccion.ids().to_vec();
                let ids =
                    self.mano
                        .rodear(escena, &marcados, self.color, k, &medidor_real, ahora_ms());
                if !ids.is_empty() {
                    gesto.seleccion.poner_todos(ids);
                    return true;
                }
            }
            Accion::Pestana(p) => {
                if p != self.pestana {
                    self.desplazado = 0.0;
                }
                self.pestana = p;
                self.nombrando = None;
            }
            Accion::Estrella => {
                if self.entrada_de_ahora().is_some() {
                    self.nombrando = Some(Nombrando {
                        id: None,
                        texto: String::new(),
                    });
                    self.pestana = Pestana::Crear;
                    self.foco = Some(Foco::Nombre);
                }
            }
            Accion::CampoNombre => self.foco = Some(Foco::Nombre),
            Accion::GuardarNombre => self.confirmar_nombre(),
            Accion::CancelarNombre => self.nombrando = None,
            Accion::Cargar(id) => self.cargar(&id, gesto),
            Accion::DeLaGaleria(entrada) => {
                if self.edicion.take().is_some() {
                    gesto.seleccion.limpiar();
                }
                self.entrada = entrada;
                self.categoria = entrada.categoria();
                self.pestana = Pestana::Crear;
                self.encajar();
            }
            Accion::NuevaFigura => {
                self.pestana = Pestana::Crear;
                self.encajar();
            }
            Accion::MenuDe(id) => {
                self.menu_de = if self.menu_de.as_deref() == Some(id.as_str()) {
                    None
                } else {
                    Some(id)
                };
            }
            Accion::Renombrar(id) => {
                self.favoritos_al_dia();
                let texto = self
                    .favoritos
                    .iter()
                    .find(|f| f.id == id)
                    .map(|f| f.nombre.clone())
                    .unwrap_or_default();
                self.nombrando = Some(Nombrando {
                    id: Some(id),
                    texto,
                });
                self.foco = Some(Foco::Nombre);
            }
            Accion::Borrar(id) => {
                let ruta = self.ruta();
                crate::piezas_favoritas::borrar(&ruta, &id);
                self.leidos = None;
            }
            Accion::Mas => self.menu_mas = !self.menu_mas,
            Accion::Restablecer => match &mut self.edicion {
                Some(e) => {
                    if let Some(entrada) = Entrada::del_tipo(e.receta.tipo) {
                        let color = e.receta.color;
                        e.receta = catalogo::de_fabrica(entrada, color, &|k| t(k), &fecha_corta());
                    }
                }
                None => {
                    self.recetas.remove(&self.entrada);
                }
            },
            Accion::Cerrar => {
                super::teclas::elegir_herramienta(gesto, Herramienta::Mano);
            }
            Accion::Poner => {
                let k = self.escala_de(escena) * self.aumento;
                let antes = escena.pasos_cerrados();
                let toque = self
                    .mano
                    .poner_a_la_vista(escena, k, &medidor_real, ahora_ms());
                tras_un_cambio(escena, antes);
                if let Some(Toque::Puesto { ids, terminar }) = toque {
                    if terminar {
                        // Queda marcada, con la de elegir: lista para moverla.
                        super::teclas::elegir_herramienta(gesto, Herramienta::Mano);
                        gesto.seleccion.poner_todos(ids);
                        self.activa = false;
                        return true;
                    }
                    self.sincronizar(gesto, escena);
                    return true;
                }
            }
            Accion::Encajar => self.lupa = Lupa::default(),
            Accion::Acercar => {
                if let Some(m) = self.marco_lupa {
                    self.lupa = self.lupa.mas(&m);
                }
            }
            Accion::Alejar => {
                if let Some(m) = self.marco_lupa {
                    self.lupa = self.lupa.menos(&m);
                }
            }
            Accion::Girar(grados) => self.girar(grados),
            Accion::TamanoDeFabrica => {
                self.aumento = 1.0;
                let tipo = self.receta().tipo;
                if let Some(g0) = giro_de_fabrica(tipo) {
                    let g = self
                        .entrada_de_ahora()
                        .map(|en| {
                            catalogo::de_fabrica(en, self.color, &|k| t(k), &fecha_corta())
                                .n("giro", g0)
                        })
                        .unwrap_or(g0);
                    self.cambiar(|r| r.con_n("giro", g));
                }
            }
            Accion::Mia(id) => self.mias.elegir(id),
            Accion::MiaBorrar(id) => {
                self.mias.borrar(&id);
                self.mias.menu_de = None;
            }
            Accion::MiaPegar => self.mias.pegar(),
            Accion::MiaDescartar => self.mias.descartar(),
            Accion::Taller(o) => self.orden_del_taller(o),
            // La previsualizacion va por `pulsar_muestra`; el cuadro de
            // Windows y el panel de compartir, por `interfaz` (fuera del
            // panel prestado).
            Accion::Muestra | Accion::Nada | Accion::MiaPedir(_) | Accion::MiaCompartir(..) => {}
        }
        self.sincronizar(gesto, escena);
        false
    }

    /// **Gira** lo de la previsualizacion (si es de las que giran).
    fn girar(&mut self, grados: f64) {
        let Some(g0) = giro_de_fabrica(self.receta().tipo) else {
            return;
        };
        self.cambiar(|r| {
            let g = girado(r.n("giro", g0), grados);
            r.con_n("giro", g)
        });
    }

    /// **Agranda o encoge** lo que se va a poner (no lo marcado: eso se
    /// agranda en el documento, con sus asas).
    fn agrandar(&mut self, factor: f64) {
        if self.edicion.is_none() && factor.is_finite() && factor > 0.0 {
            self.aumento = (self.aumento * factor).clamp(AUMENTO.0, AUMENTO.1);
        }
    }

    /// Lo que dice la previsualizacion de su tamano y su giro.
    fn tamano_y_giro(&self) -> String {
        let r = self.receta();
        let mut s = format!(
            "{} {} %",
            t("piezas-tamano"),
            (self.aumento * 100.0).round()
        );
        if let Some(g0) = giro_de_fabrica(r.tipo) {
            s.push_str(&format!(
                " · {} {}°",
                t("piezas-giro"),
                r.n("giro", g0).round()
            ));
        }
        s
    }

    /// Un boton del taller: si se cierra, guardando o no.
    fn orden_del_taller(&mut self, o: mias::Orden) {
        let Some(taller) = self.mias.taller.as_mut() else {
            return;
        };
        match taller.orden(o) {
            Some(true) => self.mias.guardar_el_taller(),
            Some(false) => self.mias.taller = None,
            None => {}
        }
    }

    /// **El taller es modal**: todo el raton y las teclas son suyos mientras
    /// esta abierto.
    fn en_el_taller(&mut self, ev: &EventoOverlay) -> Repinte {
        const VK_ENTRAR: u32 = 0x0D;
        const VK_ESCAPE: u32 = 0x1B;
        let raton = self.raton;
        let Some(taller) = self.mias.taller.as_mut() else {
            return Repinte::NADA;
        };
        match *ev {
            EventoOverlay::RatonMovido(q) => {
                if taller.mover((q.x as f32, q.y as f32)) {
                    Repinte::ENCIMA
                } else {
                    Repinte::NADA
                }
            }
            EventoOverlay::BotonPulsado(q) => {
                let q = (q.x as f32, q.y as f32);
                let accion = taller
                    .botones
                    .iter()
                    .rev()
                    .find(|(r, _)| dentro(r, q))
                    .map(|(_, a)| a.clone());
                match accion {
                    Some(Accion::Taller(o)) => self.orden_del_taller(o),
                    Some(_) => {}
                    None if taller.en_la_vista(q) => taller.pulsar(q),
                    None => {}
                }
                Repinte::ENCIMA
            }
            EventoOverlay::BotonSoltado(_) => {
                if taller.soltar() {
                    Repinte::ENCIMA
                } else {
                    Repinte::NADA
                }
            }
            EventoOverlay::Rueda(delta)
            | EventoOverlay::RuedaFina(RuedaCruda {
                delta,
                horizontal: false,
                ..
            }) => match raton {
                Some(q) if taller.en_la_vista(q) && taller.rueda(delta, q) => Repinte::ENCIMA,
                _ => Repinte::NADA,
            },
            EventoOverlay::Tecla { vk: VK_ESCAPE, .. } => {
                self.mias.taller = None;
                Repinte::ENCIMA
            }
            EventoOverlay::Tecla { vk: VK_ENTRAR, .. } => {
                self.mias.guardar_el_taller();
                Repinte::ENCIMA
            }
            _ => Repinte::NADA,
        }
    }

    /// Un clic en la previsualizacion: empieza a arrastrarla y, si es el
    /// segundo seguido, amplia x2 ahi (o vuelve a encajar).
    fn pulsar_muestra(&mut self, x: f32, y: f32) {
        self.menu_mas = false;
        self.menu_de = None;
        let (Some(caja), Some(m)) = (self.caja_muestra, self.marco_lupa) else {
            return;
        };
        let ahora = Instant::now();
        let cerca = 6.0 * self.e;
        let doble = self.ultimo_clic.is_some_and(|(cuando, px, py)| {
            ahora.duration_since(cuando) <= DOBLE_CLIC
                && (x - px).abs() <= cerca
                && (y - py).abs() <= cerca
        });
        if doble {
            let fx = (x - (caja.x + caja.ancho / 2.0)) as f64;
            let fy = (y - (caja.y + caja.alto / 2.0)) as f64;
            self.lupa = self.lupa.doble_toque(&m, fx, fy);
            self.ultimo_clic = None;
        } else {
            self.ultimo_clic = Some((ahora, x, y));
        }
        self.arrastre = Some((x, y));
    }

    /// El raton arrastrando la previsualizacion: la pieza va con el.
    fn arrastrar(&mut self, x: f32, y: f32) {
        let (Some((px, py)), Some(m)) = (self.arrastre, self.marco_lupa) else {
            return;
        };
        self.lupa = self.lupa.mover(&m, (x - px) as f64, (y - py) as f64);
        self.arrastre = Some((x, y));
    }

    /// Baja (positivo) o sube la lista.
    fn desplazar(&mut self, cuanto: f32) {
        self.desplazado = (self.desplazado + cuanto).clamp(0.0, self.desplazado_max);
    }

    /// **La rueda, el pellizco y los dos dedos** encima del panel: sobre la
    /// previsualizacion, su lupa (la rueda y Ctrl+rueda acercan; los dos
    /// dedos y la rueda de lado la mueven); en el resto, la lista sube y
    /// baja. `None` si no es suyo; `Some(cambio)` si se lo queda.
    fn rueda(&mut self, ev: &EventoOverlay) -> Option<bool> {
        let marco = self.marco?;
        let en_la_muestra =
            |p: &Panel, q: (f32, f32)| p.caja_muestra.as_ref().is_some_and(|c| dentro(c, q));
        let foco = |p: &Panel, q: (f32, f32)| {
            p.caja_muestra.map_or((0.0, 0.0), |c| {
                (
                    (q.0 - (c.x + c.ancho / 2.0)) as f64,
                    (q.1 - (c.y + c.alto / 2.0)) as f64,
                )
            })
        };
        let paso = 48.0 * self.e;
        let (vertical, horizontal) = match *ev {
            EventoOverlay::Rueda(d) => (d, 0),
            EventoOverlay::RuedaHorizontal(d) => (0, d),
            EventoOverlay::RuedaFina(RuedaCruda {
                delta, horizontal, ..
            }) => {
                if horizontal {
                    (0, delta)
                } else {
                    (delta, 0)
                }
            }
            EventoOverlay::DeslizTactil(d) => {
                let q = self.raton?;
                if !dentro(&marco, q) {
                    return None;
                }
                if en_la_muestra(self, q) {
                    let m = self.marco_lupa?;
                    self.lupa = self.lupa.mover(&m, d.dx() as f64, d.dy() as f64);
                } else {
                    self.desplazar(-d.dy());
                }
                return Some(true);
            }
            EventoOverlay::PellizcoTactil(pz) => {
                let q = (pz.en.x as f32, pz.en.y as f32);
                if !dentro(&marco, q) {
                    return None;
                }
                if en_la_muestra(self, q)
                    && let Some(m) = self.marco_lupa
                {
                    let f = foco(self, q);
                    self.lupa = self.lupa.pellizcar(&m, pz.factor() as f64, f, (0.0, 0.0));
                    return Some(true);
                }
                return Some(false);
            }
            _ => return None,
        };
        let q = self.raton?;
        if !dentro(&marco, q) {
            return None;
        }
        if en_la_muestra(self, q) {
            // **La rueda es el tamano y, con Mayus o Ctrl, el giro** (Android
            // `4813c2ee`: los dos dedos sobre la vista previa; aqui no hay
            // dedos, y la rueda es lo que tiene la mano encima). Acercar la
            // vista queda para «+», «−», el doble clic y el pellizco.
            let m = pindesk_shell::entrada::modificadores_pulsados();
            let girar = m.shift || m.ctrl;
            if vertical != 0 {
                self.rueda_en_la_muestra(vertical, girar);
            } else if girar {
                self.rueda_en_la_muestra(horizontal, true);
            } else if let Some(m) = self.marco_lupa {
                self.lupa = self
                    .lupa
                    .mover(&m, -(horizontal as f64) / 120.0 * paso as f64, 0.0);
            }
            return Some(true);
        }
        if vertical != 0 {
            self.desplazar(-(vertical as f32) / 120.0 * paso);
        }
        Some(true)
    }

    /// La rueda (`delta`, 120 por muesca) encima de la previsualizacion:
    /// agranda o encoge lo que se va a poner, o lo gira 5° por muesca.
    fn rueda_en_la_muestra(&mut self, delta: i32, girar: bool) {
        if girar {
            self.girar(-(delta as f64) / 120.0 * 5.0);
        } else {
            self.agrandar(paso_de_aumento(delta));
        }
    }

    /// Una tecla mientras se escribe. Devuelve si se atendio.
    fn tecla(&mut self, ev: &EventoOverlay) -> bool {
        const VK_RETROCESO: u32 = 0x08;
        const VK_ENTRAR: u32 = 0x0D;
        const VK_ESCAPE: u32 = 0x1B;
        const VK_TAB: u32 = 0x09;
        let Some(foco) = self.foco else {
            return false;
        };
        match *ev {
            EventoOverlay::Caracter(c) if c >= ' ' && c != '\u{7f}' => {
                if matches!(foco, Foco::Numero) && !c.is_ascii_digit() {
                    return true;
                }
                let mut v = self.valor(foco);
                v.push(c);
                self.poner_valor(foco, v);
            }
            EventoOverlay::Caracter(_) | EventoOverlay::TeclaSoltada(_) => {}
            EventoOverlay::Tecla { vk, ctrl: true, .. } if vk == b'V' as u32 => {
                if let Some(pindesk_codec::ContenidoPortapapeles::Texto(texto)) =
                    pindesk_codec::portapapeles::leer()
                {
                    let largo = matches!(foco, Foco::Campo(_, true));
                    let texto = if largo {
                        texto.replace("\r\n", "\n")
                    } else {
                        texto.replace(['\r', '\n'], " ")
                    };
                    let mut v = self.valor(foco);
                    v.push_str(&texto);
                    self.poner_valor(foco, v);
                }
            }
            EventoOverlay::Tecla { vk, .. } => match vk {
                VK_RETROCESO => {
                    let mut v = self.valor(foco);
                    v.pop();
                    self.poner_valor(foco, v);
                }
                VK_ENTRAR if matches!(foco, Foco::Campo(_, true)) => {
                    let mut v = self.valor(foco);
                    v.push('\n');
                    self.poner_valor(foco, v);
                }
                VK_ENTRAR if foco == Foco::Nombre => self.confirmar_nombre(),
                VK_ESCAPE if foco == Foco::Nombre => {
                    self.nombrando = None;
                    self.foco = None;
                }
                VK_ENTRAR | VK_ESCAPE | VK_TAB => self.foco = None,
                _ => {}
            },
            _ => return false,
        }
        true
    }

    /// Lo que dice la linea de abajo: que hay que tocar ahora.
    fn pista(&self) -> String {
        if self.aviso.is_some_and(|a| a.elapsed() < AVISO) {
            return t("piezas-favorito-guardado");
        }
        if self.pestana == Pestana::Galeria {
            return t("piezas-galeria-pista");
        }
        if self.pestana == Pestana::Mias {
            return self.mias.pista();
        }
        let en_la_mano = self.mano.tipo();
        let clave = match self.entrada {
            Entrada::Kit if en_la_mano == Some(TipoDePieza::Insignia) => "piezas-toca-puntos",
            Entrada::Kit => "piezas-toca-kit",
            Entrada::Bocadillo if self.mano.primer_toque.is_some() => "piezas-toca-caja",
            Entrada::Bocadillo => "piezas-toca-punta",
            Entrada::Flecha if self.mano.primer_toque.is_some() => "piezas-toca-fin",
            Entrada::Flecha => "piezas-toca-inicio",
            Entrada::Insignia => "piezas-toca-puntos",
            Entrada::Visto => "piezas-toca-casilla",
            _ => "piezas-toca",
        };
        t(clave)
    }
}

/// Si se esta escribiendo en un campo del panel: las teclas son suyas.
pub fn escribiendo() -> bool {
    PANEL.with(|p| p.borrow().foco.is_some())
}

/// **Lo que se hace tras cada cambio del dibujo** (`PiezasEnEscena.alDia`):
/// las insignias seguidas y el acta con sus puntos, en el mismo paso de
/// deshacer que el cambio (`antes`: `pasos_cerrados` de antes del cambio).
pub fn tras_un_cambio(escena: &mut Escena, antes: u64) {
    if escena.paso_abierto() || escena.pasos_cerrados() == antes {
        return;
    }
    if en_escena::al_dia(escena, &medidor_real, ahora_ms()) {
        escena.juntar_pasos(antes);
    }
}

/// **La rueda, el pellizco y los dos dedos encima del panel**, para el
/// anfitrion que mueve su vista con ellos ANTES de dar el evento a la mano
/// (el lienzo): sobre el panel son suyos —la lupa de la previsualizacion, o
/// subir y bajar su lista— y no acercan el documento. `None` si no es suyo;
/// `Some(repintar)` si se lo queda.
pub fn rueda(ev: &EventoOverlay, gesto: &Gesto) -> Option<bool> {
    if gesto.herramienta != Herramienta::Piezas {
        return None;
    }
    PANEL.with(|celda| celda.borrow_mut().rueda(ev))
}

/// **Los clics y las teclas del panel**, antes que nada de la mano. `None`
/// si el evento no es suyo.
pub fn interfaz(
    ev: &EventoOverlay,
    gesto: &mut Gesto,
    escena: &mut Escena,
    vista: Vista<'_>,
    escala_de_la_capa: Option<f64>,
) -> Option<Atendido> {
    let atendido = PANEL.with(|celda| {
        let mut p = celda.borrow_mut();
        p.zona = Some(vista.interfaz);
        p.escala_de_la_capa = escala_de_la_capa;
        p.px_por_unidad = vista.camara.zoom as f64;
        let suyo = |repinte: Repinte| Atendido {
            consumido: true,
            repinte,
            ..Atendido::default()
        };
        // **Una imagen soltada encima** (desde el Explorador): a «Mias»,
        // con la herramienta puesta si no lo estaba.
        if let EventoOverlay::FicherosSoltados = *ev {
            let rutas = pindesk_shell::overlay::ficheros_soltados();
            let imagen = rutas.iter().find(|r| {
                r.extension()
                    .and_then(|e| e.to_str())
                    .and_then(pindesk_codec::FormatoImagen::por_extension)
                    .is_some()
            });
            let ruta = imagen?;
            if gesto.herramienta != Herramienta::Piezas {
                super::teclas::elegir_herramienta(gesto, Herramienta::Piezas);
            }
            p.pestana = Pestana::Mias;
            p.desplazado = 0.0;
            p.mias.llega_fichero(ruta);
            p.sincronizar(gesto, escena);
            return Some(Atendido {
                consumido: true,
                repinte: Repinte::DIBUJO,
                ..Atendido::default()
            });
        }
        p.sincronizar(gesto, escena);
        if gesto.herramienta != Herramienta::Piezas {
            return None;
        }
        p.poner_zona_visible(&vista);
        let lupa_antes = p.encima_de_la_muestra();
        if let EventoOverlay::RatonMovido(q) = *ev {
            p.raton = Some((q.x as f32, q.y as f32));
        }
        // El taller de la figura es modal.
        if p.mias.taller.is_some() {
            let repinte = p.en_el_taller(ev);
            return Some(suyo(repinte));
        }
        // Ctrl+V con «Mias» abierta: lo copiado, a la libreria.
        if p.pestana == Pestana::Mias
            && p.foco.is_none()
            && let EventoOverlay::Tecla { vk, ctrl: true, .. } = *ev
            && vk == b'V' as u32
        {
            p.mias.pegar();
            return Some(suyo(Repinte::ENCIMA));
        }
        // Entrar o salir de la previsualizacion ensena o esconde su lupa.
        let lupa_cambia = p.encima_de_la_muestra() != lupa_antes;
        // Los visores que dan la rueda a la mano (el lector): igual que el
        // lienzo, que la pasa antes por `rueda`.
        if let Some(cambio) = p.rueda(ev) {
            return Some(suyo(if cambio {
                Repinte::ENCIMA
            } else {
                Repinte::NADA
            }));
        }
        if p.tecla(ev) {
            gesto.escribe_en_panel = p.foco.is_some();
            return Some(suyo(Repinte::ENCIMA));
        }
        match *ev {
            EventoOverlay::BotonPulsado(q) | EventoOverlay::BotonDerechoPulsado(q) => {
                let punto = (q.x as f32, q.y as f32);
                let derecho = matches!(ev, EventoOverlay::BotonDerechoPulsado(_));
                if !p.marco.as_ref().is_some_and(|m| dentro(m, punto)) {
                    // Un clic fuera del panel deja de escribir y cierra sus
                    // menus.
                    p.foco = None;
                    p.menu_mas = false;
                    p.menu_de = None;
                    gesto.escribe_en_panel = false;
                    return None;
                }
                let accion = p
                    .botones
                    .iter()
                    .rev()
                    .find(|(r, _)| dentro(r, punto))
                    .map(|(_, a)| a.clone());
                let cambio = match (accion, derecho) {
                    // El boton derecho en un favorito abre su menu.
                    (Some(Accion::Cargar(id)), true) => p.pulsar(Accion::MenuDe(id), gesto, escena),
                    // Y en una figura propia, el suyo (compartirla o borrarla).
                    (Some(Accion::Mia(id)), true) => {
                        p.menu_de = None;
                        p.menu_mas = false;
                        p.mias.menu_de = Some(id);
                        false
                    }
                    (_, true) => false,
                    // El cuadro de Windows se abre al salir (es modal).
                    (Some(Accion::MiaPedir(que)), false) => {
                        p.mias.menu_de = None;
                        p.mias.pedido = Some((que, q));
                        false
                    }
                    // El panel Compartir de Windows, tambien al salir.
                    (Some(Accion::MiaCompartir(id, formato)), false) => {
                        p.mias.menu_de = None;
                        p.mias.compartir = Some((id, formato, q));
                        false
                    }
                    (Some(Accion::Muestra), false) => {
                        p.pulsar_muestra(punto.0, punto.1);
                        false
                    }
                    (Some(a), false) => p.pulsar(a, gesto, escena),
                    (None, false) => {
                        p.foco = None;
                        p.menu_mas = false;
                        p.menu_de = None;
                        false
                    }
                };
                gesto.escribe_en_panel = p.foco.is_some();
                Some(suyo(if cambio {
                    Repinte::DIBUJO
                } else {
                    Repinte::ENCIMA
                }))
            }
            // Arrastrando la previsualizacion, todo el raton es suyo hasta
            // soltar, aunque salga del panel.
            EventoOverlay::RatonMovido(q) if p.arrastre.is_some() => {
                p.arrastrar(q.x as f32, q.y as f32);
                Some(suyo(Repinte::ENCIMA))
            }
            EventoOverlay::BotonSoltado(_) if p.arrastre.take().is_some() => {
                Some(suyo(Repinte::NADA))
            }
            // El soltar y el mover encima del panel tambien son suyos.
            EventoOverlay::BotonSoltado(q) | EventoOverlay::RatonMovido(q)
                if p.marco
                    .as_ref()
                    .is_some_and(|r| dentro(r, (q.x as f32, q.y as f32))) =>
            {
                Some(suyo(if lupa_cambia {
                    Repinte::ENCIMA
                } else {
                    Repinte::NADA
                }))
            }
            _ => None,
        }
    });
    // «Anadir la mia» o «Foto»: el cuadro de Windows, ya sin el panel
    // prestado (es modal y su bucle de mensajes puede volver a pintar).
    let pedido = PANEL.with(|c| c.borrow_mut().mias.pedido.take());
    if let Some((que, donde)) = pedido {
        let dueno = pindesk_shell::overlay::ventana_bajo(donde);
        if let Some(ruta) = pindesk_shell::elegir::pedir_una_imagen(dueno) {
            PANEL.with(|c| {
                let mut p = c.borrow_mut();
                match que {
                    mias::Pedido::Figura => p.mias.llega_fichero(&ruta),
                    mias::Pedido::Foto => p.mias.llega_foto(&ruta),
                }
            });
        }
        return Some(Atendido {
            consumido: true,
            repinte: Repinte::DIBUJO,
            ..Atendido::default()
        });
    }
    // «Compartir» de una figura de «Mias»: el fichero y el panel de Windows,
    // ya sin el panel prestado.
    let compartir = PANEL.with(|c| c.borrow_mut().mias.compartir.take());
    if let Some((id, formato, donde)) = compartir {
        let figura = PANEL.with(|c| {
            let p = c.borrow();
            p.mias.figuras.iter().find(|f| f.id == id).cloned()
        });
        let hecho = figura.and_then(|f| mias::fichero_para_compartir(&f, formato));
        match hecho {
            Some(ruta) => {
                let dueno = pindesk_shell::overlay::ventana_bajo(donde);
                if let Err(err) = pindesk_shell::compartir::compartir(
                    dueno,
                    std::slice::from_ref(&ruta),
                    &t("figp-compartir-figura"),
                ) {
                    // Sin el panel (un Windows viejo): a la Salida, desde
                    // donde se arrastra a un chat o al correo.
                    tracing::warn!(?err, "mias: el panel de compartir no se abrio");
                    crate::salida::mostrar(vec![ruta], t("figp-compartir-figura"));
                }
            }
            None => PANEL.with(|c| c.borrow_mut().mias.avisar(t("figp-no-se-lee"))),
        }
        return Some(Atendido {
            consumido: true,
            repinte: Repinte::ENCIMA,
            ..Atendido::default()
        });
    }
    atendido
}

/// **«Ver» en «Mias»** (Android `246201d8`, lo recien guardado con
/// «Tomar»): el panel de las piezas abre la pestana «Mias» con la figura
/// `id` elegida. Quien llama pone antes la herramienta de las piezas.
pub fn mostrar_en_mias(id: &str) {
    PANEL.with(|c| {
        let mut p = c.borrow_mut();
        p.pestana = Pestana::Mias;
        p.desplazado = 0.0;
        p.menu_de = None;
        p.menu_mas = false;
        p.mias.releer();
        p.mias.elegir(id.to_string());
    });
}

/// **Un clic en el documento con la herramienta puesta**: pone lo que hay
/// en la mano. `None` si el evento no es de poner.
///
/// `imagenes` es el almacen de imagenes del anfitrion, si sabe guardarlas
/// (el lienzo): sin el, «Mias» y «Foto» no ponen nada.
pub fn poner(
    ev: &EventoOverlay,
    gesto: &mut Gesto,
    escena: &mut Escena,
    imagenes: Option<&mut ImagenesLienzo>,
    vista: Vista<'_>,
    escala_de_la_capa: Option<f64>,
) -> Option<Atendido> {
    if gesto.herramienta != Herramienta::Piezas {
        return None;
    }
    let suyo = |repinte: Repinte| Atendido {
        consumido: true,
        repinte,
        ..Atendido::default()
    };
    PANEL.with(|celda| celda.borrow_mut().mias.con_imagenes = imagenes.is_some());
    match *ev {
        EventoOverlay::BotonPulsado(q) => PANEL.with(|celda| {
            let mut p = celda.borrow_mut();
            p.escala_de_la_capa = escala_de_la_capa;
            p.sincronizar(gesto, escena);
            p.poner_zona_visible(&vista);
            // «Mias»: la figura (o la foto) cogida, como una imagen.
            if p.pestana == Pestana::Mias {
                let k = p.escala_de(escena) as f32;
                let puesta = imagenes.and_then(|imagenes| {
                    let (por_poner, lado) = p.mias.para_poner()?;
                    let id_objeto = match por_poner {
                        mias::PorPoner::Imagen(imagen) => imagenes.guardar(imagen)?,
                        mias::PorPoner::Vectorial(v) => imagenes.guardar_vectorial(v)?,
                    };
                    let (w, h) = imagenes.tamano(id_objeto)?;
                    let (ancho, alto) = pindesk_motor2d::figuras_propias::foto::medida_en_el_dibujo(
                        w as usize,
                        h as usize,
                        lado * k,
                    );
                    let centro = vista.al_documento(q);
                    Some(escena.anadir(crate::imagenes_lienzo::elemento_imagen(
                        id_objeto,
                        centro.x - ancho / 2.0,
                        centro.y - alto / 2.0,
                        ancho,
                        alto,
                    )))
                });
                let Some(id) = puesta else {
                    return Some(suyo(Repinte::ENCIMA));
                };
                p.mias.puesta();
                // Queda marcada, con la de elegir: lista para moverla,
                // agrandarla o girarla como cualquier imagen.
                super::teclas::elegir_herramienta(gesto, Herramienta::Mano);
                gesto.seleccion.poner_todos(vec![id]);
                p.activa = false;
                return Some(suyo(Repinte::DIBUJO));
            }
            // Con una pieza marcada el panel la edita: un clic fuera la suelta.
            if p.edicion.is_some() {
                gesto.seleccion.limpiar();
                p.sincronizar(gesto, escena);
                return Some(suyo(Repinte::DIBUJO));
            }
            let k = p.escala_de(escena) * p.aumento;
            let punto = vista.al_documento(q);
            let antes = escena.pasos_cerrados();
            let toque = p
                .mano
                .tocar(escena, punto, k, &[], &medidor_real, ahora_ms());
            tras_un_cambio(escena, antes);
            let repinte = match toque {
                Toque::Nada => Repinte::NADA,
                Toque::Primero => Repinte::ENCIMA,
                Toque::Puesto { ids, terminar } => {
                    if terminar {
                        // Queda marcada, con la de elegir: lista para moverla.
                        super::teclas::elegir_herramienta(gesto, Herramienta::Mano);
                        gesto.seleccion.poner_todos(ids);
                        p.activa = false;
                    }
                    Repinte::DIBUJO
                }
            };
            Some(suyo(repinte))
        }),
        EventoOverlay::BotonSoltado(_) | EventoOverlay::RatonMovido(_) => Some(suyo(Repinte::NADA)),
        _ => None,
    }
}

// -------------------------------------------------------------------------
// El panel en la pantalla
// -------------------------------------------------------------------------

struct Tonos {
    fondo: Color,
    tinta: Color,
    apagada: Color,
    pastilla: Color,
    elegida: Color,
    elegida_suave: Color,
    filo: Color,
}

fn tonos() -> Tonos {
    if crate::dibujo::tema::de_noche() {
        Tonos {
            fondo: hex(0x232329),
            tinta: hex(0xe3e3e8),
            apagada: hex(0xa3a3ad),
            pastilla: hex(0x2e2d39),
            elegida: hex(0xa8a5ff),
            elegida_suave: hex(0x403e6a),
            filo: hex(0x45454f),
        }
    } else {
        Tonos {
            fondo: hex(0xffffff),
            tinta: hex(0x1b1b1f),
            apagada: hex(0x5c5c66),
            pastilla: hex(0xf1f0ff),
            elegida: hex(0x6965db),
            elegida_suave: hex(0xe0dfff),
            filo: hex(0xdedee6),
        }
    }
}

fn color_de(hex_texto: &str) -> Color {
    let h = hex_texto.trim_start_matches('#');
    let v = u32::from_str_radix(h.get(..6).unwrap_or("000000"), 16).unwrap_or(0);
    hex(v)
}

/// Lo que se pinta, ya colocado (la primera pasada mide; la segunda pinta
/// el fondo a la medida y esto encima).
enum Dibujo {
    Texto {
        x: f32,
        y: f32,
        texto: String,
        tam: f32,
        color: Color,
    },
    /// Un texto partido en renglones a `ancho`.
    Parrafo {
        x: f32,
        y: f32,
        ancho: f32,
        texto: String,
        tam: f32,
        color: Color,
    },
    Pastilla {
        r: RectF,
        texto: String,
        tam: f32,
        elegida: bool,
        fuerte: bool,
        tinta: Option<Color>,
    },
    Muestra {
        centro: (f32, f32),
        radio: f32,
        color: ColorDePieza,
        elegida: bool,
    },
    Campo {
        r: RectF,
        valor: String,
        enfocado: bool,
    },
    /// La tarjeta de un menu o de una miniatura: el filo y el fondo.
    Tarjeta { r: RectF, fondo: Color },
}

/// La mesa de montaje del panel: va colocando en renglones y apunta que se
/// pulsa en cada sitio.
struct Montaje<'a> {
    p: &'a Pintor<'a>,
    e: f32,
    x0: f32,
    ancho: f32,
    x: f32,
    y: f32,
    alto_fila: f32,
    dibujos: Vec<Dibujo>,
    botones: Vec<(RectF, Accion)>,
}

impl<'a> Montaje<'a> {
    fn nuevo(p: &'a Pintor<'a>, e: f32, x0: f32, y: f32, ancho: f32) -> Montaje<'a> {
        Montaje {
            p,
            e,
            x0,
            ancho,
            x: x0,
            y,
            alto_fila: 0.0,
            dibujos: Vec::new(),
            botones: Vec::new(),
        }
    }

    fn d(&self, v: f32) -> f32 {
        v * self.e
    }

    fn salto(&mut self, extra: f32) {
        if self.x > self.x0 {
            self.y += self.alto_fila;
        }
        self.y += self.d(extra);
        self.x = self.x0;
        self.alto_fila = 0.0;
    }

    fn texto(&mut self, texto: &str, tam: f32, color: Color) {
        let tam = self.d(tam);
        let (_, h) = self.p.medir_texto(texto, tam);
        self.salto(0.0);
        self.dibujos.push(Dibujo::Texto {
            x: self.x,
            y: self.y,
            texto: texto.to_string(),
            tam,
            color,
        });
        self.y += h + self.d(4.0);
    }

    /// Un texto que se parte al ancho del panel.
    fn parrafo(&mut self, texto: &str, tam: f32, color: Color) {
        let tam = self.d(tam);
        let (_, h) = self.p.medir_texto_ajustado(texto, tam, self.ancho);
        self.salto(0.0);
        self.dibujos.push(Dibujo::Parrafo {
            x: self.x,
            y: self.y,
            ancho: self.ancho,
            texto: texto.to_string(),
            tam,
            color,
        });
        self.y += h + self.d(4.0);
    }

    /// El rotulo de un grupo de ajustes (texto, estilo, opciones).
    fn grupo(&mut self, rotulo: &str) {
        self.salto(8.0);
        self.texto(&rotulo.to_uppercase(), 10.5, tonos().apagada);
    }

    fn pastilla(
        &mut self,
        texto: &str,
        accion: Accion,
        elegida: bool,
        fuerte: bool,
        tinta: Option<Color>,
    ) {
        let tam = self.d(12.5);
        let (w, _) = self.p.medir_texto(texto, tam);
        let (ancho, alto) = (w + self.d(20.0), self.d(26.0));
        if self.x > self.x0 && self.x + ancho > self.x0 + self.ancho {
            self.salto(0.0);
        }
        let r = RectF {
            x: self.x,
            y: self.y,
            ancho,
            alto,
        };
        self.dibujos.push(Dibujo::Pastilla {
            r,
            texto: texto.to_string(),
            tam,
            elegida,
            fuerte,
            tinta,
        });
        self.botones.push((r, accion));
        self.x += ancho + self.d(6.0);
        self.alto_fila = self.alto_fila.max(alto + self.d(6.0));
    }

    fn campo(&mut self, rotulo: &str, valor: String, accion: Accion, enfocado: bool, largo: bool) {
        self.salto(0.0);
        let tam = self.d(11.5);
        self.dibujos.push(Dibujo::Texto {
            x: self.x,
            y: self.y + self.d(7.0),
            texto: rotulo.to_string(),
            tam,
            color: tonos().apagada,
        });
        let izq = self.d(92.0);
        let renglones = if largo {
            valor.split('\n').count().clamp(1, 4)
        } else {
            1
        } as f32;
        let r = RectF {
            x: self.x0 + izq,
            y: self.y,
            ancho: self.ancho - izq,
            alto: self.d(10.0) + renglones * self.d(17.0),
        };
        self.dibujos.push(Dibujo::Campo { r, valor, enfocado });
        self.botones.push((r, accion));
        self.y += r.alto + self.d(5.0);
    }

    fn paso(
        &mut self,
        rotulo: &str,
        campo: &'static str,
        valor: f64,
        rango: (f64, f64),
        paso: f64,
    ) {
        self.salto(0.0);
        self.dibujos.push(Dibujo::Texto {
            x: self.x,
            y: self.y + self.d(5.0),
            texto: format!("{rotulo}  {}", valor.round()),
            tam: self.d(11.5),
            color: tonos().apagada,
        });
        self.x = self.x0 + self.d(130.0);
        for (signo, delta) in [("−", -paso), ("+", paso)] {
            self.pastilla(
                signo,
                Accion::Paso {
                    campo,
                    delta,
                    min: rango.0,
                    max: rango.1,
                    si_no: valor,
                },
                false,
                false,
                None,
            );
        }
        self.salto(0.0);
    }
}

/// Un boton cuadrado con un signo (★, ⋯, ✕, −, +), en `r`.
fn boton(
    dibujos: &mut Vec<Dibujo>,
    botones: &mut Vec<(RectF, Accion)>,
    r: RectF,
    signo: &str,
    accion: Accion,
    elegido: bool,
    e: f32,
) {
    dibujos.push(Dibujo::Pastilla {
        r,
        texto: signo.to_string(),
        tam: 13.0 * e,
        elegida: elegido,
        fuerte: false,
        tinta: None,
    });
    botones.push((r, accion));
}

/// **Un menu** (el «⋯» de arriba, el de un favorito): una tarjeta con una
/// fila por opcion, que se pinta encima de todo.
fn menu(
    p: &Pintor,
    dibujos: &mut Vec<Dibujo>,
    botones: &mut Vec<(RectF, Accion)>,
    derecha: f32,
    y: f32,
    opciones: &[(String, Accion)],
    e: f32,
) {
    let tam = 12.5 * e;
    let ancho = opciones
        .iter()
        .map(|(o, _)| p.medir_texto(o, tam).0)
        .fold(0.0, f32::max)
        + 28.0 * e;
    let fila = 28.0 * e;
    let tarjeta = RectF {
        x: derecha - ancho,
        y,
        ancho,
        alto: opciones.len() as f32 * fila + 8.0 * e,
    };
    dibujos.push(Dibujo::Tarjeta {
        r: tarjeta,
        fondo: tonos().fondo,
    });
    // Que el clic en la tarjeta no caiga en lo de debajo.
    botones.push((tarjeta, Accion::Nada));
    for (i, (texto, accion)) in opciones.iter().enumerate() {
        let r = RectF {
            x: tarjeta.x + 4.0 * e,
            y: tarjeta.y + 4.0 * e + i as f32 * fila,
            ancho: tarjeta.ancho - 8.0 * e,
            alto: fila - 2.0 * e,
        };
        dibujos.push(Dibujo::Texto {
            x: r.x + 10.0 * e,
            y: r.y + (r.alto - p.medir_texto(texto, tam).1) / 2.0,
            texto: texto.clone(),
            tam,
            color: tonos().tinta,
        });
        botones.push((r, accion.clone()));
    }
}

/// **Pinta unos elementos de muestra** en `caja` (pixeles de la interfaz),
/// a `s` pixeles por unidad y con el punto `centro` (unidades) en el medio,
/// con el pintor del lienzo: nitido a cualquier aumento.
fn pintar_elementos(p: &Pintor, elementos: Vec<Elemento>, caja: RectF, s: f64, centro: (f64, f64)) {
    if elementos.is_empty() || !(s.is_finite() && s > 0.0) {
        return;
    }
    let escena = muestra::escena_de(elementos);
    let s32 = s as f32;
    let desp = (
        caja.x + caja.ancho / 2.0 - (centro.0 * s) as f32,
        caja.y + caja.alto / 2.0 - (centro.1 * s) as f32,
    );
    let vista = (
        (caja.x - desp.0) / s32,
        (caja.y - desp.1) / s32,
        (caja.x + caja.ancho - desp.0) / s32,
        (caja.y + caja.alto - desp.1) / s32,
    );
    let imagenes = crate::imagenes_lienzo::ImagenesLienzo::nuevo(16);
    p.con_recorte(caja, |p| {
        p.con_vista_encima(s32, desp, |p| {
            super::pintar::pintar_escena(
                p,
                &escena,
                &mut pindesk_motor2d::cache::Cache::nueva(),
                &mut pindesk_render::CacheTinta::nueva(),
                &imagenes,
                vista,
                s32,
                |_| true,
            );
        });
    });
}

/// La muestra de ahora: la pieza elegida (o la marcada) a la escala de la
/// capa, con el kit entero.
fn muestra_de(panel: &Panel) -> Vec<Elemento> {
    let receta = panel.receta();
    let entrada = panel.entrada_de_ahora();
    if entrada.is_none() && receta.tipo != TipoDePieza::Acta {
        return Vec::new();
    }
    let acta = (panel.edicion.is_none() && panel.entrada == Entrada::Kit)
        .then(|| catalogo::acta_de_fabrica(panel.color, &|k| t(k)));
    // Lo nuevo, con su tamano de la rueda; lo marcado, a la escala de la capa.
    let k = if panel.edicion.is_some() {
        panel.k
    } else {
        panel.k * panel.aumento
    };
    muestra::elementos(entrada, &receta, acta.as_ref(), &medidor_real, k, 0)
}

/// **Pinta el panel** si la herramienta esta puesta, en la zona del panel de
/// propiedades (coordenadas del escritorio: quien llama ya corrio el
/// pintor). `barra` es la barra de herramientas: el panel empieza debajo si
/// le cae encima.
pub fn pintar(p: &Pintor, gesto: &Gesto, escala_por_cien: u32, barra: Option<Rect>) {
    PANEL.with(|celda| {
        let mut panel = celda.borrow_mut();
        panel.marco = None;
        panel.caja_muestra = None;
        panel.lista = None;
        panel.botones.clear();
        panel.barra = barra;
        if gesto.herramienta != Herramienta::Piezas {
            return;
        }
        let Some(zona) = panel.zona else {
            return;
        };
        let e = escala_por_cien as f32 / 100.0;
        panel.e = e;
        let tn = tonos();
        // El panel lateral de la tableta: alto completo, ~400 y nunca mas
        // del 45 % del ancho.
        let margen = 12.0 * e;
        let x = zona.x as f32 + margen;
        let ancho = (400.0 * e)
            .min(zona.ancho as f32 * 0.45)
            .max((260.0 * e).min(zona.ancho as f32 - 2.0 * margen));
        let mut y = zona.y as f32 + margen;
        if let Some(b) = barra
            && (b.x as f32) < x + ancho
            && b.derecha() as f32 > x
            && b.abajo() as f32 + 8.0 * e > y
        {
            y = b.abajo() as f32 + 8.0 * e;
        }
        let alto = (zona.abajo() as f32 - margen - y).max(220.0 * e);
        let marco = RectF { x, y, ancho, alto };
        let relleno = 14.0 * e;
        let (x0, interior) = (x + relleno, ancho - 2.0 * relleno);
        let abajo = y + alto - relleno;

        // --- Lo fijo de arriba: el titulo, ★, ⋯, ✕ y las pestanas.
        let mut arriba = Montaje::nuevo(p, e, x0, y + relleno, interior);
        let lado = 28.0 * e;
        let fila_y = arriba.y;
        let derecha = x0 + interior;
        let cuadro = |i: f32| RectF {
            x: derecha - lado * (i + 1.0) - 6.0 * e * i,
            y: fila_y,
            ancho: lado,
            alto: lado,
        };
        arriba.dibujos.push(Dibujo::Texto {
            x: x0,
            y: fila_y + 5.0 * e,
            texto: t("herramientas-piezas"),
            tam: 14.0 * e,
            color: tn.tinta,
        });
        let r_mas = cuadro(1.0);
        {
            let Montaje {
                dibujos, botones, ..
            } = &mut arriba;
            boton(dibujos, botones, cuadro(0.0), "✕", Accion::Cerrar, false, e);
            boton(dibujos, botones, r_mas, "⋯", Accion::Mas, panel.menu_mas, e);
            if panel.entrada_de_ahora().is_some() {
                let nuevo = panel.nombrando.as_ref().is_some_and(|n| n.id.is_none());
                boton(
                    dibujos,
                    botones,
                    cuadro(2.0),
                    "★",
                    Accion::Estrella,
                    nuevo,
                    e,
                );
            }
        }
        arriba.y = fila_y + lado + 8.0 * e;
        // La galeria primero; el constructor, en «+» (Android `8d047e0a`).
        for (pe, rotulo) in [
            (Pestana::Galeria, t("piezas-hoja-galeria")),
            (Pestana::Mias, t("piezas-hoja-mias")),
            (Pestana::Crear, format!("+ {}", t("piezas-hoja-crear"))),
        ] {
            arriba.pastilla(
                &rotulo,
                Accion::Pestana(pe),
                panel.pestana == pe,
                true,
                None,
            );
        }
        arriba.salto(6.0);
        // El nombre que se escribe (★, o renombrar en la galeria).
        if let Some(n) = panel.nombrando.clone() {
            arriba.texto(
                &t(if n.id.is_none() {
                    "piezas-favorito"
                } else {
                    "piezas-renombrar"
                }),
                12.0,
                tn.tinta,
            );
            arriba.campo(
                &t("piezas-favorito-nombre"),
                n.texto,
                Accion::CampoNombre,
                panel.foco == Some(Foco::Nombre),
                false,
            );
            arriba.pastilla(
                &t("piezas-guardar"),
                Accion::GuardarNombre,
                true,
                true,
                None,
            );
            arriba.pastilla(
                &t("piezas-cancelar"),
                Accion::CancelarNombre,
                false,
                false,
                None,
            );
            arriba.salto(6.0);
        }

        // --- Lo fijo de abajo: «Poner» (o «Aplicar») y la pista.
        let mut abajo_m = Montaje::nuevo(p, e, x0, 0.0, interior);
        let pista = panel.pista();
        let tam_pista = 11.5 * e;
        let (_, alto_pista) = p.medir_texto_ajustado(&pista, tam_pista, interior);
        let alto_boton = 34.0 * e;
        let mut y_pista = abajo - alto_pista;
        if panel.pestana == Pestana::Crear {
            let r = RectF {
                x: x0,
                y: abajo - alto_boton,
                ancho: interior,
                alto: alto_boton,
            };
            let (texto, accion) = if panel.edicion.is_some() {
                (t("piezas-aplicar"), Accion::Aplicar)
            } else {
                (t("piezas-poner"), Accion::Poner)
            };
            let vale = panel.edicion.is_some() || !panel.mano.de_dos_toques();
            abajo_m.dibujos.push(Dibujo::Pastilla {
                r,
                texto,
                tam: 13.5 * e,
                elegida: vale,
                fuerte: true,
                tinta: (!vale).then_some(tn.apagada),
            });
            if vale {
                abajo_m.botones.push((r, accion));
            }
            y_pista = r.y - 8.0 * e - alto_pista;
        }
        abajo_m.dibujos.push(Dibujo::Parrafo {
            x: x0,
            y: y_pista,
            ancho: interior,
            texto: pista,
            tam: tam_pista,
            color: tn.apagada,
        });

        // --- Lo de en medio: la previsualizacion y la lista que se desplaza.
        let mut y_lista = arriba.y;
        let mut fijo = Montaje::nuevo(p, e, x0, arriba.y, interior);
        let mut miniaturas: Vec<(RectF, Miniatura)> = Vec::new();
        if panel.pestana == Pestana::Crear {
            if panel.edicion.is_some() {
                fijo.texto(&t("piezas-editar"), 13.0, tn.tinta);
            } else {
                for c in Categoria::TODAS {
                    fijo.pastilla(
                        &t(c.rotulo()),
                        Accion::Categoria(c),
                        c == panel.categoria,
                        true,
                        None,
                    );
                }
                fijo.salto(4.0);
                for en in panel.categoria.entradas() {
                    fijo.pastilla(
                        &format!("{}  {}", en.signo(), t(en.rotulo())),
                        Accion::Entrada(*en),
                        *en == panel.entrada,
                        false,
                        None,
                    );
                }
                fijo.salto(6.0);
            }
            // La previsualizacion: entre 150 y 260, un 30 % del alto.
            let alto_muestra = (alto * 0.30).clamp(150.0 * e, 260.0 * e);
            let caja = RectF {
                x: x0,
                y: fijo.y,
                ancho: interior,
                alto: alto_muestra,
            };
            panel.caja_muestra = Some(caja);
            fijo.botones.push((caja, Accion::Muestra));
            y_lista = caja.y + caja.alto + 6.0 * e;
        }
        // Los botones de la lupa, abajo a la derecha: solo con el raton
        // encima de la previsualizacion.
        if panel.pestana == Pestana::Crear
            && let Some(caja) = panel.caja_muestra.filter(|_| panel.encima_de_la_muestra())
        {
            let lado_lupa = 26.0 * e;
            let y_lupa = caja.y + caja.alto - lado_lupa - 6.0 * e;
            let mut xb = caja.x + caja.ancho - 6.0 * e;
            for (signo, accion) in [("+", Accion::Acercar), ("−", Accion::Alejar)] {
                xb -= lado_lupa;
                let r = RectF {
                    x: xb,
                    y: y_lupa,
                    ancho: lado_lupa,
                    alto: lado_lupa,
                };
                let Montaje {
                    dibujos, botones, ..
                } = &mut fijo;
                boton(dibujos, botones, r, signo, accion, false, e);
                xb -= 4.0 * e;
            }
            let encajar = t("piezas-encajar");
            let w = p.medir_texto(&encajar, 12.0 * e).0 + 16.0 * e;
            xb -= w;
            let r = RectF {
                x: xb,
                y: y_lupa,
                ancho: w,
                alto: lado_lupa,
            };
            fijo.dibujos.push(Dibujo::Pastilla {
                r,
                texto: encajar,
                tam: 12.0 * e,
                elegida: false,
                fuerte: false,
                tinta: None,
            });
            fijo.botones.push((r, Accion::Encajar));
            let x_texto = caja.x + 34.0 * e;
            fijo.dibujos.push(Dibujo::Texto {
                x: x_texto,
                y: y_lupa + 5.0 * e,
                texto: format!("{} %", panel.lupa.porciento()),
                tam: 11.0 * e,
                color: tn.apagada,
            });
            // Arriba: el tamano y el giro de lo que se va a poner, como se
            // cambian, y sus asas (⟲ ⟳ y «1:1», el de fabrica).
            fijo.dibujos.push(Dibujo::Texto {
                x: x_texto,
                y: caja.y + 6.0 * e,
                texto: panel.tamano_y_giro(),
                tam: 11.0 * e,
                color: tn.apagada,
            });
            fijo.dibujos.push(Dibujo::Texto {
                x: x_texto,
                y: caja.y + 22.0 * e,
                texto: t("piezas-pista-rueda"),
                tam: 10.5 * e,
                color: tn.apagada,
            });
            let mut xa = caja.x + caja.ancho - 6.0 * e;
            let mut asas = vec![("1:1", Accion::TamanoDeFabrica)];
            if giro_de_fabrica(panel.receta().tipo).is_some() {
                asas.push(("⟳", Accion::Girar(15.0)));
                asas.push(("⟲", Accion::Girar(-15.0)));
            }
            for (signo, accion) in asas {
                let w = p.medir_texto(signo, 12.0 * e).0.max(14.0 * e) + 12.0 * e;
                xa -= w;
                let r = RectF {
                    x: xa,
                    y: caja.y + 6.0 * e,
                    ancho: w,
                    alto: lado_lupa,
                };
                let Montaje {
                    dibujos, botones, ..
                } = &mut fijo;
                boton(dibujos, botones, r, signo, accion, false, e);
                xa -= 4.0 * e;
            }
        }
        // **El color, de lado** (como el de la pluma, Android `4813c2ee`):
        // una columna de muestras a la izquierda de la previsualizacion,
        // siempre a mano en vez de perdido entre los ajustes.
        if panel.pestana == Pestana::Crear
            && let Some(caja) = panel.caja_muestra
            && con_color(&panel)
        {
            let lado = 20.0 * e;
            let hueco = 4.0 * e;
            let n = ColorDePieza::TODOS.len() as f32;
            let y0 = caja.y + ((caja.alto - (n * lado + (n - 1.0) * hueco)) / 2.0).max(4.0 * e);
            let elegido = panel
                .edicion
                .as_ref()
                .map_or(panel.color, |x| x.receta.color);
            for (i, c) in ColorDePieza::TODOS.into_iter().enumerate() {
                let r = RectF {
                    x: caja.x + 6.0 * e,
                    y: y0 + i as f32 * (lado + hueco),
                    ancho: lado,
                    alto: lado,
                };
                fijo.dibujos.push(Dibujo::Muestra {
                    centro: (r.x + lado / 2.0, r.y + lado / 2.0),
                    radio: lado / 2.0,
                    color: c,
                    elegida: c == elegido,
                });
                fijo.botones.push((r, Accion::Color(c)));
            }
        }
        let lista = RectF {
            x: x0,
            y: y_lista,
            ancho: interior,
            alto: (y_pista - 6.0 * e - y_lista).max(0.0),
        };
        let mut medio = Montaje::nuevo(p, e, x0, lista.y - panel.desplazado, interior);
        let mut miniaturas_mias: mias::Miniaturas = Vec::new();
        match panel.pestana {
            Pestana::Crear => ajustes(&panel, &mut medio),
            Pestana::Mias => mias::pestana(&mut panel.mias, p, &mut medio, &mut miniaturas_mias),
            Pestana::Galeria => {
                panel.favoritos_al_dia();
                galeria(&panel, &mut medio, &mut miniaturas);
            }
        }
        medio.salto(0.0);
        let contenido = medio.y - (lista.y - panel.desplazado);
        panel.desplazado_max = (contenido - lista.alto).max(0.0);
        panel.desplazado = panel.desplazado.clamp(0.0, panel.desplazado_max);

        // --- Los menus, encima de todo.
        let mut menus = Montaje::nuevo(p, e, x0, 0.0, interior);
        if panel.menu_mas {
            let mut opciones = vec![(t("piezas-restablecer"), Accion::Restablecer)];
            if panel.hay_seleccion {
                opciones.push((t("piezas-rodear"), Accion::Rodear));
            }
            let Montaje {
                dibujos, botones, ..
            } = &mut menus;
            menu(
                p,
                dibujos,
                botones,
                r_mas.x + r_mas.ancho,
                r_mas.y + r_mas.alto + 4.0 * e,
                &opciones,
                e,
            );
        }
        if let Some(id) = panel.menu_de.clone()
            && let Some((r, _)) = medio
                .botones
                .iter()
                .find(|(_, a)| *a == Accion::MenuDe(id.clone()))
            && recortado(*r, lista).is_some()
        {
            let (derecha, y_menu) = (r.x + r.ancho, r.y + r.alto + 4.0 * e);
            let opciones = [
                (t("piezas-renombrar"), Accion::Renombrar(id.clone())),
                (t("piezas-borrar"), Accion::Borrar(id)),
            ];
            let Montaje {
                dibujos, botones, ..
            } = &mut menus;
            menu(p, dibujos, botones, derecha, y_menu, &opciones, e);
        }

        if let Some(id) = panel.mias.menu_de.clone()
            && let Some((r, _)) = medio
                .botones
                .iter()
                .find(|(_, a)| *a == Accion::Mia(id.clone()))
            && recortado(*r, lista).is_some()
        {
            let (derecha, y_menu) = (r.x + r.ancho, r.y + r.alto / 2.0);
            // **«Compartir» primero** (Android `246201d8`): PNG, que es lo
            // que va en los mensajes; SVG (si es vectorial) y PDF detras; y
            // borrar al final.
            let vectorial = panel
                .mias
                .figuras
                .iter()
                .find(|f| f.id == id)
                .is_some_and(|f| f.vectorial());
            let mut opciones: Vec<(String, Accion)> =
                pindesk_motor2d::figuras_propias::libreria::formatos_para_compartir(vectorial)
                    .into_iter()
                    .map(|f| {
                        let rotulo = if f == FormatoAlCompartir::Png {
                            t("figp-compartir-figura")
                        } else {
                            t_formato("figp-compartir-en", f.rotulo())
                        };
                        (rotulo, Accion::MiaCompartir(id.clone(), f))
                    })
                    .collect();
            opciones.push((t("figp-borrar"), Accion::MiaBorrar(id)));
            let Montaje {
                dibujos, botones, ..
            } = &mut menus;
            menu(p, dibujos, botones, derecha, y_menu, &opciones, e);
        }

        // --- A pintar: la isla, la lista recortada, lo fijo y los menus.
        let radio = 12.0 * e;
        crate::caja_dibujo::sombra_isla(p, marco, radio, e);
        p.rellenar_redondeado(marco, radio, tn.filo);
        p.rellenar_redondeado(
            RectF {
                x: marco.x + e,
                y: marco.y + e,
                ancho: marco.ancho - 2.0 * e,
                alto: marco.alto - 2.0 * e,
            },
            radio - e,
            tn.fondo,
        );
        let papel = super::tema::papel_del_fotograma();
        p.con_recorte(marco, |p| {
            // La previsualizacion: su papel, la pieza con su lupa y encima
            // sus botones.
            if let Some(caja) = panel.caja_muestra {
                p.rellenar_redondeado(caja, 10.0 * e, tn.filo);
                let papel_caja = RectF {
                    x: caja.x + e,
                    y: caja.y + e,
                    ancho: caja.ancho - 2.0 * e,
                    alto: caja.alto - 2.0 * e,
                };
                p.rellenar_redondeado(papel_caja, 9.0 * e, super::pintar::a_color(papel));
                let elementos = muestra_de(&panel);
                match muestra::caja_de(&elementos) {
                    Some(caja_u) => {
                        let pad = 6.0 * e;
                        let marco_lupa = Marco::de(
                            caja_u,
                            (caja.ancho - 2.0 * pad) as f64,
                            (caja.alto - 2.0 * pad) as f64,
                            panel.px_por_unidad.max(0.25 * e as f64),
                        );
                        panel.lupa = panel.lupa.ajustada(&marco_lupa);
                        panel.marco_lupa = Some(marco_lupa);
                        let s = panel.lupa.escala(&marco_lupa);
                        let centro = panel.lupa.punto_central(caja_u);
                        super::tema::con_papel(Some(papel), || {
                            pintar_elementos(p, elementos, papel_caja, s, centro);
                        });
                    }
                    None => {
                        // La nube no tiene receta: su signo, grande.
                        panel.marco_lupa = None;
                        let signo = panel.entrada.signo();
                        let tam = 40.0 * e;
                        let (w, h) = p.medir_texto(signo, tam);
                        p.texto_color(
                            signo,
                            caja.x + (caja.ancho - w) / 2.0,
                            caja.y + (caja.alto - h) / 2.0,
                            tam,
                            tn.apagada,
                        );
                    }
                }
            }
            p.con_recorte(lista, |p| {
                for d in &medio.dibujos {
                    pintar_dibujo(p, d, &tn, e);
                }
                for (r, m) in &miniaturas {
                    match *m {
                        Miniatura::Favorito(i) => {
                            if let Some(f) = panel.favoritos.get(i) {
                                pintar_miniatura(p, f.entrada, &f.receta, *r, papel, e);
                            }
                        }
                        Miniatura::Pieza(entrada) => {
                            let receta = panel.receta_de_la_galeria(entrada);
                            pintar_miniatura(p, entrada, &receta, *r, papel, e);
                        }
                    }
                }
                for (r, b) in &miniaturas_mias {
                    mias::pintar_ajustada(p, b, *r, e, true);
                }
            });
            for d in fijo
                .dibujos
                .iter()
                .chain(&arriba.dibujos)
                .chain(&abajo_m.dibujos)
                .chain(&menus.dibujos)
            {
                pintar_dibujo(p, d, &tn, e);
            }
        });
        // Lo que se pulsa, en el orden de mas abajo a mas arriba: la lista
        // (solo lo que se ve), lo fijo y los menus.
        let mut botones: Vec<(RectF, Accion)> = medio
            .botones
            .into_iter()
            .filter_map(|(r, a)| recortado(r, lista).map(|r| (r, a)))
            .collect();
        botones.extend(fijo.botones);
        botones.extend(arriba.botones);
        botones.extend(abajo_m.botones);
        botones.extend(menus.botones);
        panel.marco = Some(marco);
        panel.lista = Some(lista);
        panel.botones = botones;
        // --- El taller de la figura, encima de todo (es modal).
        if let Some(taller) = panel.mias.taller.as_mut() {
            let z = RectF {
                x: zona.x as f32,
                y: zona.y as f32,
                ancho: zona.ancho as f32,
                alto: zona.alto as f32,
            };
            taller.pintar(p, z, e);
        }
    });
}

/// **La galeria** (Android `8d047e0a`: «una sola biblioteca, la galeria
/// primero y el constructor en "+"»): arriba «Crear una figura nueva»;
/// despues las plantillas (los favoritos ★, con su «⋯») y las piezas del
/// constructor, cada una con su miniatura. Un clic en una plantilla la
/// carga y en una pieza la abre en «+».
fn galeria(panel: &Panel, m: &mut Montaje, miniaturas: &mut Vec<(RectF, Miniatura)>) {
    m.pastilla(
        &format!("+ {}", t("piezas-galeria-nueva")),
        Accion::NuevaFigura,
        true,
        true,
        None,
    );
    m.salto(4.0);
    m.grupo(&t("piezas-galeria-plantillas"));
    if panel.favoritos.is_empty() {
        m.parrafo(&t("piezas-galeria-vacia"), 12.0, tonos().apagada);
    } else {
        let casillas = panel
            .favoritos
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let nombre = if f.nombre.trim().is_empty() {
                    t(f.entrada.rotulo())
                } else {
                    f.nombre.clone()
                };
                Casilla {
                    nombre,
                    clic: Accion::Cargar(f.id.clone()),
                    menu: Some((
                        Accion::MenuDe(f.id.clone()),
                        panel.menu_de.as_deref() == Some(f.id.as_str()),
                    )),
                    miniatura: Miniatura::Favorito(i),
                }
            })
            .collect();
        rejilla(m, casillas, miniaturas);
    }
    m.grupo(&t("piezas-galeria-piezas"));
    let casillas = catalogo::para_la_galeria()
        .into_iter()
        .map(|entrada| Casilla {
            nombre: t(entrada.rotulo()),
            clic: Accion::DeLaGaleria(entrada),
            menu: None,
            miniatura: Miniatura::Pieza(entrada),
        })
        .collect();
    rejilla(m, casillas, miniaturas);
}

/// Una casilla de la galeria.
struct Casilla {
    nombre: String,
    clic: Accion,
    /// Su «⋯» y si esta abierto.
    menu: Option<(Accion, bool)>,
    miniatura: Miniatura,
}

/// Una cuadricula de casillas con su nombre (y su «⋯» si lo tienen).
fn rejilla(m: &mut Montaje, casillas: Vec<Casilla>, miniaturas: &mut Vec<(RectF, Miniatura)>) {
    m.salto(0.0);
    let e = m.e;
    let hueco = 8.0 * e;
    let columnas = ((m.ancho + hueco) / (112.0 * e + hueco)).floor().max(2.0);
    let lado = (m.ancho - hueco * (columnas - 1.0)) / columnas;
    let alto_nombre = 20.0 * e;
    let tam = 11.5 * e;
    let y0 = m.y;
    let mut fin = y0;
    for (i, c) in casillas.into_iter().enumerate() {
        let (col, fila) = ((i as f32) % columnas, (i as f32 / columnas).floor());
        let r = RectF {
            x: m.x0 + col * (lado + hueco),
            y: y0 + fila * (lado + alto_nombre + hueco),
            ancho: lado,
            alto: lado,
        };
        miniaturas.push((r, c.miniatura));
        m.dibujos.push(Dibujo::Texto {
            x: r.x + 2.0 * e,
            y: r.y + lado + 3.0 * e,
            texto: cortado(m.p, &c.nombre, tam, lado - 4.0 * e),
            tam,
            color: tonos().tinta,
        });
        m.botones.push((
            RectF {
                alto: lado + alto_nombre,
                ..r
            },
            c.clic,
        ));
        if let Some((accion, elegido)) = c.menu {
            let chico = 22.0 * e;
            let r_mas = RectF {
                x: r.x + r.ancho - chico - 4.0 * e,
                y: r.y + 4.0 * e,
                ancho: chico,
                alto: chico,
            };
            let Montaje {
                dibujos, botones, ..
            } = &mut *m;
            boton(dibujos, botones, r_mas, "⋯", accion, elegido, e);
        }
        fin = fin.max(r.y + lado + alto_nombre + hueco);
    }
    m.x = m.x0;
    m.alto_fila = 0.0;
    m.y = fin;
}

/// `texto` cortado con «…» para que quepa en `ancho`.
fn cortado(p: &Pintor, texto: &str, tam: f32, ancho: f32) -> String {
    if p.medir_texto(texto, tam).0 <= ancho {
        return texto.to_string();
    }
    let mut s: Vec<char> = texto.chars().collect();
    while !s.is_empty() {
        s.pop();
        let prueba: String = s.iter().collect::<String>() + "…";
        if p.medir_texto(&prueba, tam).0 <= ancho {
            return prueba;
        }
    }
    "…".to_string()
}

/// Los elementos ya construidos de las miniaturas, por su llave (la pieza
/// y la huella de su receta): construir una pieza mide sus textos con
/// DirectWrite, y la galeria no lo repite en cada fotograma (Android
/// `5fa2739a` y `df496feb`: «casillas con miniatura en cache»).
type Construidas = HashMap<u64, std::rc::Rc<(Vec<Elemento>, Caja)>>;

thread_local! {
    static CONSTRUIDAS: RefCell<Construidas> = RefCell::new(HashMap::new());
}

/// Las que caben: unas cuantas galerias enteras.
const CONSTRUIDAS_MAX: usize = 256;

/// La llave de una miniatura (sin donde cae: eso lo pone el mapa).
fn llave_de(entrada: Entrada, receta: &Receta) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    entrada.hash(&mut h);
    receta.huella().hash(&mut h);
    h.finish()
}

/// Los elementos de una miniatura y su caja, de la cache o construidos.
fn construida(entrada: Entrada, receta: &Receta) -> Option<std::rc::Rc<(Vec<Elemento>, Caja)>> {
    let llave = llave_de(entrada, receta);
    if let Some(c) = CONSTRUIDAS.with(|c| c.borrow().get(&llave).cloned()) {
        return Some(c);
    }
    let acta =
        (entrada == Entrada::Kit).then(|| catalogo::acta_de_fabrica(receta.color, &|k| t(k)));
    let elementos = muestra::elementos(Some(entrada), receta, acta.as_ref(), &medidor_real, 1.0, 0);
    let caja = muestra::caja_de(&elementos)?;
    let hecha = std::rc::Rc::new((elementos, caja));
    CONSTRUIDAS.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= CONSTRUIDAS_MAX {
            c.clear();
        }
        c.insert(llave, hecha.clone());
    });
    Some(hecha)
}

/// **Una miniatura de la galeria**: su papel y la pieza entera dentro. La
/// pieza se pinta una vez a su mapa (`Pintor::mapa_o_pintar`) y despues
/// solo se copia: desplazar la galeria o mover el raton por el panel no
/// vuelve a teselar ningun vector.
fn pintar_miniatura(
    p: &Pintor,
    entrada: Entrada,
    receta: &Receta,
    r: RectF,
    papel: pindesk_motor2d::ColorRgba,
    e: f32,
) {
    let tn = tonos();
    p.rellenar_redondeado(r, 9.0 * e, tn.filo);
    let dentro = RectF {
        x: r.x + e,
        y: r.y + e,
        ancho: r.ancho - 2.0 * e,
        alto: r.alto - 2.0 * e,
    };
    p.rellenar_redondeado(dentro, 8.0 * e, super::pintar::a_color(papel));
    let contenido = {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        llave_de(entrada, receta).hash(&mut h);
        for c in [papel.r, papel.g, papel.b, papel.a] {
            c.to_bits().hash(&mut h);
        }
        e.to_bits().hash(&mut h);
        dentro.ancho.to_bits().hash(&mut h);
        dentro.alto.to_bits().hash(&mut h);
        h.finish()
    };
    p.mapa_o_pintar(contenido, dentro, |p| {
        let Some(hecha) = construida(entrada, receta) else {
            return;
        };
        let (elementos, caja_u) = (&hecha.0, hecha.1);
        let pad = 8.0 * e;
        let marco = Marco::de(
            caja_u,
            (dentro.ancho - 2.0 * pad) as f64,
            (dentro.alto - 2.0 * pad) as f64,
            lupa::ESCALA_MAXIMA.min(1.5 * e as f64),
        );
        let l = Lupa::default();
        super::tema::con_papel(Some(papel), || {
            pintar_elementos(
                p,
                elementos.clone(),
                dentro,
                l.escala(&marco),
                l.punto_central(caja_u),
            );
        });
    });
}

fn pintar_dibujo(p: &Pintor, d: &Dibujo, tn: &Tonos, e: f32) {
    match d {
        Dibujo::Texto {
            x,
            y,
            texto,
            tam,
            color,
        } => p.texto(texto, *x, *y, *tam, *color),
        Dibujo::Parrafo {
            x,
            y,
            ancho,
            texto,
            tam,
            color,
        } => p.texto_ajustado(texto, *x, *y, *tam, *ancho, *color),
        Dibujo::Pastilla {
            r,
            texto,
            tam,
            elegida,
            fuerte,
            tinta,
        } => {
            let radio = r.alto.min(r.ancho) / 2.0;
            let (fondo, letra) = match (elegida, fuerte) {
                (true, true) => (tn.elegida, hex(0xffffff)),
                (true, false) => (tn.elegida_suave, tn.tinta),
                _ => (tn.pastilla, tinta.unwrap_or(tn.tinta)),
            };
            if *elegida && !*fuerte {
                p.rellenar_redondeado(*r, radio, tn.elegida);
                p.rellenar_redondeado(
                    RectF {
                        x: r.x + e,
                        y: r.y + e,
                        ancho: r.ancho - 2.0 * e,
                        alto: r.alto - 2.0 * e,
                    },
                    radio - e,
                    fondo,
                );
            } else {
                p.rellenar_redondeado(*r, radio, fondo);
            }
            let (w, h) = p.medir_texto(texto, *tam);
            p.texto(
                texto,
                r.x + (r.ancho - w) / 2.0,
                r.y + (r.alto - h) / 2.0,
                *tam,
                letra,
            );
        }
        Dibujo::Muestra {
            centro,
            radio,
            color,
            elegida,
        } => {
            if *elegida {
                p.circulo(*centro, *radio, tn.elegida);
            }
            let dentro = radio - 3.0 * e;
            p.circulo(*centro, dentro, color_de(color.fuerte()));
            p.circulo(*centro, dentro - 3.0 * e, color_de(color.pastel()));
        }
        Dibujo::Campo { r, valor, enfocado } => {
            let radio = 7.0 * e;
            if *enfocado {
                p.rellenar_redondeado(*r, radio, tn.elegida);
            }
            let dentro = RectF {
                x: r.x + 1.5 * e,
                y: r.y + 1.5 * e,
                ancho: r.ancho - 3.0 * e,
                alto: r.alto - 3.0 * e,
            };
            p.rellenar_redondeado(if *enfocado { dentro } else { *r }, radio, tn.pastilla);
            let mut texto = valor.clone();
            if *enfocado {
                texto.push('|');
            }
            p.con_recorte(*r, |p| {
                let tam = 13.0 * e;
                for (i, renglon) in texto.split('\n').take(4).enumerate() {
                    p.texto(
                        renglon,
                        r.x + 8.0 * e,
                        r.y + 5.0 * e + i as f32 * 17.0 * e,
                        tam,
                        tn.tinta,
                    );
                }
            });
        }
        Dibujo::Tarjeta { r, fondo } => {
            let radio = 10.0 * e;
            crate::caja_dibujo::sombra_isla(p, *r, radio, e);
            p.rellenar_redondeado(*r, radio, tn.filo);
            p.rellenar_redondeado(
                RectF {
                    x: r.x + e,
                    y: r.y + e,
                    ancho: r.ancho - 2.0 * e,
                    alto: r.alto - 2.0 * e,
                },
                radio - e,
                *fondo,
            );
        }
    }
}

/// **Los ajustes de la pieza de ahora**, en tres grupos: el texto, el
/// estilo (color, sello, emoji, medidas) y las opciones propias.
fn ajustes(panel: &Panel, m: &mut Montaje) {
    let receta = panel.receta();
    let editando = panel.edicion.is_some();
    let tipo = receta.tipo;
    if !editando && panel.entrada.tipo().is_none() {
        // La nube no tiene ajustes.
        return;
    }
    // El texto.
    let omitir: &[&str] = match (editando, tipo) {
        (_, TipoDePieza::Sello) => &["fecha"],
        (false, TipoDePieza::Insignia) => &["texto"],
        _ => &[],
    };
    if catalogo::campos_de(tipo)
        .iter()
        .any(|c| !omitir.contains(&c.clave))
    {
        m.grupo(&t("piezas-grupo-texto"));
        campos(panel, m, &receta, omitir);
    }
    // El estilo. El color va de lado, en la previsualizacion, y el tamano
    // y el giro con la rueda encima de ella (Android `4813c2ee`).
    let emojis_aqui = !editando && panel.entrada == Entrada::Emoji;
    let medidas = matches!(tipo, TipoDePieza::Nota | TipoDePieza::Acta);
    if tipo == TipoDePieza::Sello || emojis_aqui || medidas {
        m.grupo(&t("piezas-grupo-estilo"));
        if tipo == TipoDePieza::Sello {
            sellos(m, &receta);
        }
        if emojis_aqui {
            emojis(panel, m, &receta);
        }
        if medidas {
            notas(m, &receta);
        }
    }
    // Las opciones propias: el numero de la insignia o el texto del punto
    // siguiente (va al acta del kit con su numero).
    if tipo == TipoDePieza::Insignia {
        m.grupo(&t("piezas-grupo-opciones"));
        if editando {
            let foco = panel.foco == Some(Foco::Numero);
            m.campo(
                &t("piezas-campo-numero"),
                panel.valor(Foco::Numero),
                Accion::Numero,
                foco,
                false,
            );
        } else {
            let foco = panel.foco == Some(Foco::Punto);
            m.campo(
                &t("piezas-campo-punto"),
                panel.mano.texto_del_punto.clone(),
                Accion::Punto,
                foco,
                false,
            );
        }
    }
}

fn notas(m: &mut Montaje, r: &Receta) {
    m.paso(
        &t("piezas-ancho"),
        "ancho",
        r.n("ancho", 220.0),
        (160.0, 360.0),
        20.0,
    );
}

/// Si lo de ahora lleva color (y sale la columna de muestras).
fn con_color(panel: &Panel) -> bool {
    let editando = panel.edicion.is_some();
    if !editando && panel.entrada.tipo().is_none() {
        return false;
    }
    catalogo::lleva_color(panel.receta().tipo) || (!editando && panel.entrada == Entrada::Kit)
}

fn campos(panel: &Panel, m: &mut Montaje, r: &Receta, omitir: &[&str]) {
    for c in catalogo::campos_de(r.tipo) {
        if omitir.contains(&c.clave) {
            continue;
        }
        let foco = panel.foco == Some(Foco::Campo(c.clave, c.largo));
        m.campo(
            &t(c.rotulo),
            r.t(c.clave, "").to_string(),
            Accion::Campo(c.clave, c.largo),
            foco,
            c.largo,
        );
    }
}

fn sellos(m: &mut Montaje, r: &Receta) {
    m.salto(2.0);
    for (i, (clave, tinta)) in catalogo::SELLOS.iter().enumerate() {
        let texto = t(clave);
        let elegido = r.t("texto", "") == texto;
        m.pastilla(
            &texto,
            Accion::Sello(i),
            elegido,
            false,
            Some(color_de(tinta)),
        );
    }
    m.pastilla(
        "RFI-xxx",
        Accion::SelloRfi,
        r.t("texto", "").starts_with("RFI"),
        false,
        Some(color_de(tintas::MORADO)),
    );
    m.pastilla(
        &t("piezas-sello-libre"),
        Accion::SelloLibre,
        false,
        false,
        None,
    );
    let con = !r.t("fecha", "").trim().is_empty();
    m.pastilla(
        &format!("{} {}", if con { "☑" } else { "☐" }, t("piezas-con-fecha")),
        Accion::ConFecha,
        con,
        false,
        None,
    );
    m.salto(4.0);
}

fn emojis(panel: &Panel, m: &mut Montaje, r: &Receta) {
    let elegido = r.t("emoji", "");
    if !panel.recientes.is_empty() {
        m.texto(&t("piezas-recientes"), 11.0, tonos().apagada);
        for e in &panel.recientes {
            m.pastilla(e, Accion::Emoji(e.clone()), e == elegido, false, None);
        }
        m.salto(2.0);
    }
    for (i, (clave, _)) in catalogo::EMOJIS.iter().enumerate() {
        m.pastilla(
            &t(clave),
            Accion::GrupoEmoji(i),
            i == panel.grupo_emoji,
            false,
            None,
        );
    }
    m.salto(2.0);
    let grupo = catalogo::EMOJIS[panel.grupo_emoji.min(catalogo::EMOJIS.len() - 1)].1;
    for e in grupo {
        m.pastilla(e, Accion::Emoji(e.to_string()), e == elegido, false, None);
    }
    m.salto(4.0);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_lupa_de_la_previsualizacion_solo_sale_con_el_raton_encima() {
        let caja = RectF {
            x: 10.0,
            y: 100.0,
            ancho: 300.0,
            alto: 200.0,
        };
        assert!(lupa_a_la_vista(Some(caja), Some((150.0, 250.0))));
        // Caso negativo: el raton en el panel pero fuera de la caja, sin
        // raton todavia o sin previsualizacion (la Galeria).
        assert!(!lupa_a_la_vista(Some(caja), Some((150.0, 320.0))));
        assert!(!lupa_a_la_vista(Some(caja), None));
        assert!(!lupa_a_la_vista(None, Some((150.0, 250.0))));
        let mut p = Panel {
            caja_muestra: Some(caja),
            raton: Some((20.0, 110.0)),
            ..Panel::default()
        };
        assert!(p.encima_de_la_muestra());
        p.raton = Some((5.0, 110.0));
        assert!(!p.encima_de_la_muestra());
    }

    fn con_panel<R>(f: impl FnOnce(&mut Panel) -> R) -> R {
        PANEL.with(|c| {
            let mut p = c.borrow_mut();
            *p = Panel::default();
            f(&mut p)
        })
    }

    /// La galeria primero; una pieza de la galeria o «+» abren el
    /// constructor (Android `8d047e0a`).
    #[test]
    fn la_galeria_primero_y_el_constructor_en_el_mas() {
        let mut gesto = Gesto::nuevo();
        let mut escena = Escena::nueva();
        super::super::teclas::elegir_herramienta(&mut gesto, Herramienta::Piezas);
        con_panel(|p| {
            assert_eq!(p.pestana, Pestana::Galeria);
            p.pulsar(Accion::DeLaGaleria(Entrada::Sello), &mut gesto, &mut escena);
            assert_eq!(p.pestana, Pestana::Crear);
            assert_eq!(p.entrada, Entrada::Sello);
            assert_eq!(p.categoria, Categoria::Marcas);
            p.pulsar(Accion::Pestana(Pestana::Galeria), &mut gesto, &mut escena);
            p.pulsar(Accion::NuevaFigura, &mut gesto, &mut escena);
            assert_eq!(p.pestana, Pestana::Crear);
            // La miniatura de una pieza sale de su receta de fabrica, con
            // el color elegido, y su llave no cambia mientras no cambie.
            let r = p.receta_de_la_galeria(Entrada::Nota);
            assert_eq!(r.color, p.color);
            assert_eq!(
                llave_de(Entrada::Nota, &r),
                llave_de(Entrada::Nota, &p.receta_de_la_galeria(Entrada::Nota))
            );
            assert_ne!(llave_de(Entrada::Nota, &r), llave_de(Entrada::Banner, &r));
        });
    }

    #[test]
    fn elegir_una_pieza_la_deja_en_la_mano_y_un_clic_la_pone() {
        let mut gesto = Gesto::nuevo();
        let mut escena = Escena::nueva();
        super::super::teclas::elegir_herramienta(&mut gesto, Herramienta::Piezas);
        con_panel(|p| {
            p.pulsar(
                Accion::Categoria(Categoria::Marcas),
                &mut gesto,
                &mut escena,
            );
            p.pulsar(Accion::Entrada(Entrada::Insignia), &mut gesto, &mut escena);
            assert_eq!(p.mano.tipo(), Some(TipoDePieza::Insignia));
            let k = p.escala_de(&escena);
            for i in 0..2 {
                p.mano.tocar(
                    &mut escena,
                    pindesk_motor2d::Punto2::nuevo(i as f32 * 50.0, 0.0),
                    k,
                    &[],
                    &medidor_real,
                    0,
                );
            }
        });
        assert_eq!(en_escena::insignias(&escena).len(), 2);
    }

    #[test]
    fn escribir_en_un_campo_cambia_la_receta() {
        let mut gesto = Gesto::nuevo();
        let mut escena = Escena::nueva();
        super::super::teclas::elegir_herramienta(&mut gesto, Herramienta::Piezas);
        con_panel(|p| {
            p.pulsar(Accion::Categoria(Categoria::Notas), &mut gesto, &mut escena);
            p.pulsar(Accion::Entrada(Entrada::Nota), &mut gesto, &mut escena);
            p.pulsar(Accion::Campo("titulo", false), &mut gesto, &mut escena);
            p.poner_valor(Foco::Campo("titulo", false), String::new());
            for ch in "Hola".chars() {
                assert!(p.tecla(&EventoOverlay::Caracter(ch)));
            }
            assert!(p.tecla(&EventoOverlay::Tecla {
                vk: 0x08,
                shift: false,
                ctrl: false,
                alt: false
            }));
            assert_eq!(p.receta().t("titulo", ""), "Hol");
        });
    }

    /// «Poner» deja la pieza en el centro de lo que se ve y vuelve a elegir
    /// con ella marcada; las de dos toques esperan al clic.
    #[test]
    fn poner_la_deja_en_la_zona_visible() {
        let mut gesto = Gesto::nuevo();
        let mut escena = Escena::nueva();
        super::super::teclas::elegir_herramienta(&mut gesto, Herramienta::Piezas);
        con_panel(|p| {
            p.pulsar(Accion::Entrada(Entrada::Nota), &mut gesto, &mut escena);
            p.mano.zona_visible = Some(Caja::nueva(400.0, 0.0, 1200.0, 800.0));
            assert!(p.pulsar(Accion::Poner, &mut gesto, &mut escena));
            assert_eq!(gesto.herramienta, Herramienta::Mano);
            let puestos: Vec<Elemento> = escena.visibles().cloned().collect();
            let (cx, cy) = muestra::caja_de(&puestos).unwrap().centro();
            assert!((cx - 800.0).abs() < 2.0 && (cy - 400.0).abs() < 2.0);
            gesto.seleccion.limpiar();
            super::super::teclas::elegir_herramienta(&mut gesto, Herramienta::Piezas);
            p.pulsar(
                Accion::Categoria(Categoria::Marcas),
                &mut gesto,
                &mut escena,
            );
            p.pulsar(Accion::Entrada(Entrada::Flecha), &mut gesto, &mut escena);
            assert!(!p.pulsar(Accion::Poner, &mut gesto, &mut escena));
        });
    }

    /// ★ con nombre guarda la pieza tal como esta; la galeria la carga con
    /// sus valores, la renombra y la borra (marcada).
    #[test]
    fn la_estrella_guarda_y_la_galeria_carga_renombra_y_borra() {
        let dir = std::env::temp_dir().join(format!("pixpin-panel-piezas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ruta = dir.join("piezas-favoritas.json");
        let mut gesto = Gesto::nuevo();
        let mut escena = Escena::nueva();
        super::super::teclas::elegir_herramienta(&mut gesto, Herramienta::Piezas);
        con_panel(|p| {
            p.ruta_favoritos = Some(ruta.clone());
            p.pulsar(Accion::Entrada(Entrada::Nota), &mut gesto, &mut escena);
            p.pulsar(Accion::Color(ColorDePieza::Lila), &mut gesto, &mut escena);
            p.cambiar(|r| r.con("titulo", "Ojo aquí"));
            p.pulsar(Accion::Estrella, &mut gesto, &mut escena);
            assert_eq!(p.foco, Some(Foco::Nombre));
            for ch in "Aviso".chars() {
                p.tecla(&EventoOverlay::Caracter(ch));
            }
            p.tecla(&EventoOverlay::Tecla {
                vk: 0x0D,
                shift: false,
                ctrl: false,
                alt: false,
            });
            assert!(p.nombrando.is_none());
            p.favoritos_al_dia();
            assert_eq!(p.favoritos.len(), 1);
            let id = p.favoritos[0].id.clone();
            assert_eq!(p.favoritos[0].nombre, "Aviso");
            // Otra pieza, y cargar el favorito la devuelve con sus valores.
            p.pulsar(Accion::Entrada(Entrada::Banner), &mut gesto, &mut escena);
            p.pulsar(Accion::Color(ColorDePieza::Menta), &mut gesto, &mut escena);
            p.pulsar(Accion::Pestana(Pestana::Galeria), &mut gesto, &mut escena);
            p.pulsar(Accion::Cargar(id.clone()), &mut gesto, &mut escena);
            assert_eq!(p.pestana, Pestana::Crear);
            assert_eq!(p.entrada, Entrada::Nota);
            assert_eq!(p.receta().color, ColorDePieza::Lila);
            assert_eq!(p.receta().t("titulo", ""), "Ojo aquí");
            // Renombrar y borrar.
            p.pulsar(Accion::Renombrar(id.clone()), &mut gesto, &mut escena);
            p.poner_valor(Foco::Nombre, "Nuevo".into());
            p.pulsar(Accion::GuardarNombre, &mut gesto, &mut escena);
            assert_eq!(favoritos::leer(&ruta)[0].nombre, "Nuevo");
            p.pulsar(Accion::Borrar(id), &mut gesto, &mut escena);
            p.favoritos_al_dia();
            assert!(p.favoritos.is_empty());
            assert!(favoritos::leer(&ruta)[0].borrado);
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// La lupa: los botones van a pasos, la rueda sobre la previsualizacion
    /// acerca, el doble clic amplia y vuelve a encajar, y otra pieza la
    /// encaja.
    #[test]
    fn la_lupa_de_la_previsualizacion() {
        let mut gesto = Gesto::nuevo();
        let mut escena = Escena::nueva();
        super::super::teclas::elegir_herramienta(&mut gesto, Herramienta::Piezas);
        con_panel(|p| {
            p.marco = Some(RectF {
                x: 0.0,
                y: 0.0,
                ancho: 400.0,
                alto: 800.0,
            });
            p.caja_muestra = Some(RectF {
                x: 0.0,
                y: 100.0,
                ancho: 400.0,
                alto: 200.0,
            });
            p.marco_lupa = Some(Marco::de(
                Caja::nueva(0.0, 0.0, 180.0, 80.0),
                400.0,
                200.0,
                8.0,
            ));
            p.pulsar(Accion::Acercar, &mut gesto, &mut escena);
            assert!((p.lupa.zoom - lupa::PASO).abs() < 1e-9);
            p.pulsar(Accion::Encajar, &mut gesto, &mut escena);
            assert!(p.lupa.encajada());
            // La rueda encima de la previsualizacion agranda lo que se va a
            // poner (no la lupa); fuera, baja la lista sin tocar nada.
            p.raton = Some((200.0, 200.0));
            assert_eq!(p.rueda(&EventoOverlay::Rueda(120)), Some(true));
            assert!(p.aumento > 1.0);
            assert!(p.lupa.encajada());
            p.pulsar(Accion::Acercar, &mut gesto, &mut escena);
            let zoom = p.lupa.zoom;
            p.raton = Some((200.0, 600.0));
            assert_eq!(p.rueda(&EventoOverlay::Rueda(-120)), Some(true));
            assert!((p.lupa.zoom - zoom).abs() < 1e-9);
            // Fuera del panel no es suya.
            p.raton = Some((900.0, 600.0));
            assert_eq!(p.rueda(&EventoOverlay::Rueda(120)), None);
            // El doble clic vuelve a encajar.
            p.pulsar_muestra(200.0, 200.0);
            p.pulsar_muestra(200.0, 200.0);
            assert!(p.lupa.encajada());
            p.arrastre = None;
            // Y otra pieza la encaja.
            p.pulsar(Accion::Acercar, &mut gesto, &mut escena);
            p.pulsar(Accion::Entrada(Entrada::Banner), &mut gesto, &mut escena);
            assert!(p.lupa.encajada());
        });
    }
}
