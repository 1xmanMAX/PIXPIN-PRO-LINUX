//! **El panel lateral, dentro de la ventana del chat** (29-nov-2026, el
//! dueno, con la v0.25.2 delante: «la pastilla de la derecha solo con dos
//! botones, la lupa y el panel; lo de los tres puntos, dentro del panel; el
//! panel sin la lista de chats; y que se abra DENTRO de la ventana, no como
//! otra ventana flotando fuera»).
//!
//! Un cajon que entra deslizandose desde la derecha de la columna del chat,
//! bajo su cabecera y por encima de la conversacion, con el fondo, el filete
//! y las esquinas de las pastillas de la cabecera. Dentro, por este orden:
//!
//! - el buscador y el boton de cerrar;
//! - **las acciones del chat**, lo que era el menu de los tres puntos
//!   (`menu_de_cabecera`: el modelo, «Conversación nueva», la memoria y
//!   «Borrar chat» en el del asistente; la biblioteca de audio en «Mensajes
//!   guardados»; la caja de soltar ficheros y el fondo del chat). Pulsar una
//!   es lo mismo que elegirla en aquel menu (`hacer_del_menu!`): el modelo
//!   abre su lista colgando de donde se pulso;
//! - **Cuadernos**, **Clases grabadas** y **Reuniones** (`panel_del_chat::armar`,
//!   sin los chats): en «Mensajes guardados», los de todos los chats; dentro
//!   de cualquier otro chat, solo los suyos (Android afb3ef4d, 29-nov-2026),
//!   y si no tiene ninguno, una linea lo dice. Todos los de todos los chats
//!   siguen en Funciones › Cuadernos (`todos_los_cuadernos`). Pulsar uno
//!   abre su ventana.
//!
//! El buscador filtra todo. Pulsar fuera del cajon o Esc lo cierran (Esc
//! vacia antes lo escrito); el boton de la cabecera lo abre y lo cierra. Al
//! empezar a arrastrar una burbuja se cierra. **Es el unico panel lateral**:
//! la barra de soltar que salia del borde de la pantalla al arrastrar algo
//! se fue el mismo dia (el dueno: «arrastro para mandarlo a otra aplicacion,
//! no para ordenarlo dentro de PinDesk»).
//!
//! Se pinta con `lista_lateral::pintar_cuerpo` sobre su propio fondo, en el
//! fotograma del chat. Donde cae todo y que es cada clic
//! son puros (`pindesk_ui::cajon_lateral`, con sus pruebas).

use std::time::Instant;

use pindesk_geom::{Punto, Rect};
use pindesk_proyecto::almacen;
use pindesk_render::{Pintor, RectF};
use pindesk_shell::overlay::EventoOverlay;
use pindesk_store::Catalogo;
use pindesk_ui::cajon_lateral::{self as puro, Cajon, Clic};
use pindesk_ui::lista_lateral::Deslizamiento;
use pindesk_ui::panel_del_chat as panel_puro;

use super::carpetas::{Paleta, encoger};
use super::lista_lateral::{Contenido, DelPanel, Estado, pintar_cuerpo};
use super::panel_del_chat::{self as panel, Abrir, Lista};
use super::{Abierto, Accion, EntradaMenu, Tema, redaccion};

/// Un fotograma mientras entra o se va.
const FOTOGRAMA_MS: u32 = 16;
const VK_ESCAPE: u32 = 0x1B;
const VK_ENTRAR: u32 = 0x0D;

/// Con que se armo lo que ensena: si cambia algo, se rehace.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Llave {
    chat: Option<String>,
    mensajes: usize,
    generacion: u64,
    indice: u64,
    fichas: usize,
    tocado: i64,
    consulta: String,
}

/// Lo que hay bajo el raton.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sobre {
    Cerrar,
    Accion(usize),
    Fila(usize),
}

/// Lo que pide lo pulsado en el cajon.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Pedido {
    /// Abrir un cuaderno, una clase o una reunion.
    Abrir(Abrir),
    /// Lo mismo que elegir esta entrada en el menu de los tres puntos de
    /// antes; un menu que salga de ella cuelga de `ancla` (en la ventana).
    Accion(Accion, Punto),
}

/// Lo que fue un evento para el cajon.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Respuesta {
    /// No es suyo: que lo atienda el chat.
    NoEsMio,
    /// Era suyo y ya esta (el chat se repinta).
    Tragado,
    /// Era suyo y pide algo.
    Pedido(Pedido),
}

/// **El cajon del panel lateral**, uno por ventana de chat.
pub(super) struct CajonLateral {
    abierto: bool,
    deslizar: Deslizamiento,
    reloj: Instant,
    consulta: redaccion::CajaLinea,
    /// El buscador tiene el teclado.
    teclado: bool,
    lista: Lista,
    /// Las acciones del chat, todas, y las que casan con lo buscado.
    acciones: Vec<EntradaMenu>,
    visibles: Vec<usize>,
    llave: Option<Llave>,
    scroll: i32,
    sobre: Option<Sobre>,
    /// Falta pedir el indice de los otros chats (recien abierto).
    pedir_indice: bool,
    /// Hay que repintar el chat.
    sucio: bool,
    /// Si la rayita estaba encendida en el ultimo pintado.
    rayita: std::cell::Cell<bool>,
}

impl Default for CajonLateral {
    fn default() -> Self {
        CajonLateral {
            abierto: false,
            deslizar: Deslizamiento::default(),
            reloj: Instant::now(),
            consulta: redaccion::CajaLinea::nueva(),
            teclado: false,
            lista: Lista::default(),
            acciones: Vec::new(),
            visibles: Vec::new(),
            llave: None,
            scroll: 0,
            sobre: None,
            pedir_indice: false,
            sucio: false,
            rayita: std::cell::Cell::new(false),
        }
    }
}

/// La caja de la columna donde va la conversacion (bajo la cabecera):
/// pulsar ahi con el cajon abierto solo lo cierra.
fn conversacion(d: &pindesk_ui::chat::Disposicion) -> Rect {
    let arriba = d.cabecera_chat.abajo().max(d.chat.y);
    Rect {
        y: arriba,
        alto: (d.chat.abajo() - arriba).max(0) as u32,
        ..d.chat
    }
}

impl CajonLateral {
    fn ms(&self) -> u64 {
        self.reloj.elapsed().as_millis() as u64
    }

    fn animar() -> bool {
        !pindesk_shell::entorno::animaciones_quitadas()
    }

    /// Si esta abierto (o entrando).
    pub(super) fn abierto(&self) -> bool {
        self.abierto
    }

    /// **El boton de la cabecera del chat**: lo abre o lo cierra.
    pub(super) fn alternar(&mut self) {
        if self.abierto {
            self.cerrar();
        } else {
            self.abierto = true;
            // Abrirlo es para buscar o elegir: lo que se teclee va a su
            // buscador.
            self.teclado = true;
            self.consulta.despertar();
            self.scroll = 0;
            self.sobre = None;
            self.llave = None;
            self.pedir_indice = true;
            self.deslizar.entrar(self.ms(), Self::animar());
            self.sucio = true;
        }
    }

    /// Lo cierra (su ✕, Esc, pulsar fuera, abrir algo, empezar a
    /// arrastrar).
    pub(super) fn cerrar(&mut self) {
        if !self.abierto {
            return;
        }
        self.abierto = false;
        self.teclado = false;
        self.consulta.vaciar();
        self.llave = None;
        self.sobre = None;
        self.deslizar.salir(self.ms(), Self::animar());
        self.sucio = true;
    }

    /// Si lo que se teclea va a su buscador.
    pub(super) fn escribiendo(&self) -> bool {
        self.abierto && self.teclado
    }

    /// **Donde cae** en el chat de ahora (nada si no se ve o no cabe).
    fn colocar(&self, d: &pindesk_ui::chat::Disposicion, escala: u32) -> Option<Cajon> {
        if !self.deslizar.se_ve(self.ms()) {
            return None;
        }
        let marco = puro::marco(d.chat, d.cabecera_chat, escala);
        if marco.ancho == 0 || marco.alto == 0 {
            return None;
        }
        let secciones: Vec<usize> = self.lista.secciones.iter().map(|(_, n)| *n).collect();
        Some(Cajon::nuevo(
            marco,
            escala,
            self.visibles.len(),
            &secciones,
            self.consulta.trim().is_empty(),
            self.lista.en_un_chat && self.consulta.trim().is_empty(),
        ))
    }

    /// Lo que hay bajo `l` (en la ventana del chat).
    fn lo_de_debajo(&self, c: &Cajon, l: Punto) -> Option<Sobre> {
        if !c.marco.contiene(l) {
            return None;
        }
        let p = c.local(l);
        let scroll = self.scroll.min(c.disp.scroll_maximo());
        if c.disp.boton_en(p).is_some() {
            Some(Sobre::Cerrar)
        } else if let Some(n) = c.disp.accion_en(p, scroll) {
            Some(Sobre::Accion(n))
        } else {
            c.disp.destino_en(p, scroll).map(Sobre::Fila)
        }
    }

    /// Lo que abre la fila `k`.
    fn que_abre(&self, k: usize) -> Option<Abrir> {
        self.lista.elemento(k).and_then(panel::que_abre)
    }

    /// **Un evento del raton del chat** (`l`, sus puntos ya en la ventana;
    /// `cursor`, donde esta el raton ahora). `boton`, el del panel en la
    /// cabecera; `en_el_borde`, si el clic agarra el borde de la ventana
    /// (eso sigue siendo de la ventana).
    #[allow(clippy::too_many_arguments)] // el evento, donde cae y el chat
    pub(super) fn raton(
        &mut self,
        ev: &EventoOverlay,
        l: impl Fn(Punto) -> Punto,
        cursor: Punto,
        d: &pindesk_ui::chat::Disposicion,
        escala: u32,
        boton: Rect,
        en_el_borde: bool,
    ) -> Respuesta {
        if !self.abierto {
            return Respuesta::NoEsMio;
        }
        let Some(c) = self.colocar(d, escala) else {
            return Respuesta::NoEsMio;
        };
        match *ev {
            EventoOverlay::BotonPulsado(p) => {
                let l = l(p);
                match puro::que_es_el_clic(l, c.marco, boton) {
                    Clic::Boton => Respuesta::NoEsMio,
                    Clic::Fuera => {
                        self.cerrar();
                        if !en_el_borde && conversacion(d).contiene(l) {
                            Respuesta::Tragado
                        } else {
                            Respuesta::NoEsMio
                        }
                    }
                    Clic::Dentro => self.pulsado_dentro(&c, l),
                }
            }
            EventoOverlay::BotonDerechoPulsado(p) | EventoOverlay::BotonCentralPulsado(p)
                if c.marco.contiene(l(p)) =>
            {
                Respuesta::Tragado
            }
            EventoOverlay::RatonMovido(p) => {
                let l = l(p);
                if self.consulta.eligiendo() {
                    if self.consulta.arrastrar(c.local(l)) {
                        self.sucio = true;
                    }
                    return Respuesta::Tragado;
                }
                let sobre = self.lo_de_debajo(&c, l);
                if sobre != self.sobre {
                    self.sobre = sobre;
                    self.sucio = true;
                }
                if c.marco.contiene(l) {
                    Respuesta::Tragado
                } else {
                    Respuesta::NoEsMio
                }
            }
            EventoOverlay::BotonSoltado(_) => {
                if self.consulta.eligiendo() {
                    self.consulta.soltar_raton();
                    return Respuesta::Tragado;
                }
                Respuesta::NoEsMio
            }
            // De lado, nada: debajo no hay gesto de dos dedos que valga.
            EventoOverlay::RuedaHorizontal(_) if c.marco.contiene(cursor) => Respuesta::Tragado,
            EventoOverlay::Rueda(delta) if c.marco.contiene(cursor) => {
                let nuevo = c
                    .disp
                    .con_rueda(self.scroll.min(c.disp.scroll_maximo()), delta);
                if nuevo != self.scroll {
                    self.scroll = nuevo;
                    self.sobre = self.lo_de_debajo(&c, cursor);
                    self.sucio = true;
                }
                Respuesta::Tragado
            }
            _ => Respuesta::NoEsMio,
        }
    }

    /// Un clic dentro del cajon: su ✕, el buscador, una accion o una fila.
    fn pulsado_dentro(&mut self, c: &Cajon, l: Punto) -> Respuesta {
        let p = c.local(l);
        self.sucio = true;
        if c.disp.boton_en(p).is_some() {
            self.cerrar();
            return Respuesta::Tragado;
        }
        if c.disp.en_el_buscador(p) {
            self.teclado = true;
            self.consulta.pulsar(p, false, Instant::now());
            return Respuesta::Tragado;
        }
        // Lo demas del cajon no escribe: el teclado deja el buscador.
        self.teclado = false;
        let scroll = self.scroll.min(c.disp.scroll_maximo());
        if let Some(n) = c.disp.accion_en(p, scroll) {
            let accion = self
                .visibles
                .get(n)
                .and_then(|&i| self.acciones.get(i))
                .map(|e| e.accion.clone());
            if let Some(accion) = accion {
                self.cerrar();
                return Respuesta::Pedido(Pedido::Accion(accion, l));
            }
            return Respuesta::Tragado;
        }
        if let Some(que) = c.disp.destino_en(p, scroll).and_then(|k| self.que_abre(k)) {
            self.cerrar();
            return Respuesta::Pedido(Pedido::Abrir(que));
        }
        Respuesta::Tragado
    }

    /// **Una tecla con el cajon abierto**: Esc vacia lo escrito y, si no
    /// habia nada, lo cierra (tenga o no el teclado el buscador). Con el
    /// teclado suyo, las de su caja e Intro, que abre lo primero que se ve
    /// (la primera fila o, sin ninguna, la primera accion; `ancla`, donde
    /// colgar lo que salga de ella).
    pub(super) fn tecla(&mut self, vk: u32, shift: bool, ctrl: bool, ancla: Punto) -> Respuesta {
        if !self.abierto {
            return Respuesta::NoEsMio;
        }
        if vk == VK_ESCAPE {
            if self.consulta.trim().is_empty() {
                self.cerrar();
            } else {
                self.consulta.vaciar();
                self.sucio = true;
            }
            return Respuesta::Tragado;
        }
        if !self.teclado {
            return Respuesta::NoEsMio;
        }
        if vk == VK_ENTRAR && !ctrl {
            let fila = (0..self.lista.filas.len()).find_map(|k| self.que_abre(k));
            let pedido = match fila {
                Some(que) => Some(Pedido::Abrir(que)),
                None => self
                    .visibles
                    .first()
                    .and_then(|&i| self.acciones.get(i))
                    .map(|e| Pedido::Accion(e.accion.clone(), ancla)),
            };
            return match pedido {
                Some(p) => {
                    self.cerrar();
                    Respuesta::Pedido(p)
                }
                None => Respuesta::Tragado,
            };
        }
        if redaccion::CajaLinea::es_suya(vk, shift, ctrl) {
            if super::tecla_en_caja(&mut self.consulta, vk, shift, ctrl).cambio() {
                self.sucio = true;
            }
            return Respuesta::Tragado;
        }
        Respuesta::NoEsMio
    }

    /// Una letra para el buscador (solo si tiene el teclado).
    pub(super) fn caracter(&mut self, c: char) {
        if self.escribiendo() && redaccion::se_escribe(c) && self.consulta.caracter(c) {
            self.sucio = true;
        }
    }

    /// **Una vuelta del bucle del chat**: lo cierra si empieza un arrastre,
    /// pide lo de los otros chats al abrirlo, rehace lo que ensena si cambio
    /// algo y dice cuando volver (mientras entra o se va, y la rayita del
    /// buscador) y si hay que repintar el chat.
    #[allow(clippy::too_many_arguments)] // lo del chat, los chats y el indice
    pub(super) fn latido(
        &mut self,
        a: Option<&Abierto>,
        fichas: &[almacen::Ficha],
        indice: &mut panel::Indice,
        raiz: &std::path::Path,
        hwnd: isize,
        textos: &Catalogo,
    ) -> (Option<u32>, bool) {
        if self.abierto && a.is_some_and(|a| a.llevar.is_some()) {
            self.cerrar();
        }
        let ahora = self.ms();
        let se_ve = self.deslizar.se_ve(ahora);
        if !self.abierto && !se_ve {
            return (None, std::mem::take(&mut self.sucio));
        }
        let mut espera = None;
        if self.abierto {
            if std::mem::take(&mut self.pedir_indice) {
                indice.pedir(raiz, hwnd, false);
            }
            self.al_dia(a, fichas, indice, textos);
            if self.teclado {
                let t = Instant::now();
                if self.consulta.rayita_visible(t) != self.rayita.get() {
                    self.sucio = true;
                }
                espera = self.consulta.ms_hasta_parpadeo(t);
            }
        }
        if !self.deslizar.quieto(ahora) {
            self.sucio = true;
            espera = Some(FOTOGRAMA_MS);
        }
        (espera, std::mem::take(&mut self.sucio))
    }

    /// **Lo que ensena, al dia**: se rehace si cambio el chat abierto, sus
    /// mensajes, la lista de chats, lo leido de los otros o lo buscado.
    fn al_dia(
        &mut self,
        a: Option<&Abierto>,
        fichas: &[almacen::Ficha],
        indice: &panel::Indice,
        textos: &Catalogo,
    ) {
        let consulta = self.consulta.trim().to_string();
        let llave = Llave {
            chat: a.map(|a| a.ficha.id.clone()),
            mensajes: a.map_or(0, |a| a.mensajes.len()),
            generacion: a.map_or(0, |a| a.generacion.valor()),
            indice: indice.version,
            fichas: fichas.len(),
            tocado: fichas.iter().map(|f| f.tocado).max().unwrap_or(0),
            consulta,
        };
        if self.llave.as_ref() == Some(&llave) {
            return;
        }
        // Las acciones, las del menu de los tres puntos de antes, de este
        // chat (se miran al abrir y al cambiar de chat, no en cada vuelta).
        let otro_chat = self.llave.as_ref().map(|k| &k.chat) != Some(&llave.chat);
        if otro_chat || self.acciones.is_empty() {
            self.acciones = a
                .map(|a| {
                    super::menu_de_cabecera(
                        textos,
                        a.ficha.es_guardados(),
                        a.ficha
                            .es_asistente()
                            .then(|| super::asistente_nube::eleccion_reciente(&a.raiz)),
                    )
                })
                .unwrap_or_default();
        }
        let rotulos: Vec<&str> = self.acciones.iter().map(|e| e.texto.as_str()).collect();
        self.visibles = panel_puro::acciones_que_casan(&rotulos, &llave.consulta);
        self.lista = panel::armar(a, fichas, &indice.cuadernos, &llave.consulta, textos);
        // Lo buscado cambia lo que hay debajo; la lista no vuelve arriba al
        // llegar el indice, solo al buscar otra cosa.
        if self.llave.as_ref().map(|k| &k.consulta) != Some(&llave.consulta) {
            self.scroll = 0;
        }
        self.sobre = None;
        self.llave = Some(llave);
        self.sucio = true;
    }

    /// **Lo pinta** encima de la conversacion (quien llama, despues de ella
    /// y antes de los menus).
    pub(super) fn pintar(
        &self,
        p: &Pintor,
        d: &pindesk_ui::chat::Disposicion,
        tema: &Tema,
        escala: u32,
        textos: &Catalogo,
    ) {
        let Some(c) = self.colocar(d, escala) else {
            return;
        };
        let e = escala as f32 / 100.0;
        let dx = c.corrido(self.deslizar.progreso(self.ms()), escala);
        // Entrando, no se sale de la columna del chat (por la derecha).
        p.empujar_recorte(super::rf(d.chat));
        let m = RectF {
            x: c.marco.x as f32 + dx,
            ..super::rf(c.marco)
        };
        // El fondo de las pastillas de la cabecera: su sombra, su filete y
        // su relleno, con sus esquinas.
        let radio = (puro::RADIO * escala / 100) as f32;
        crate::caja_dibujo::sombra_isla(p, m, radio, e);
        let filete = (0.55 * e).max(1.0);
        p.rellenar_redondeado(m, radio, tema.pildora_borde);
        p.rellenar_redondeado(encoger(m, filete), (radio - filete).max(0.0), tema.pildora);
        let scroll = self.scroll.min(c.disp.scroll_maximo());
        let estado = Estado {
            disp: &c.disp,
            scroll,
            sobre: match self.sobre {
                Some(Sobre::Fila(k)) => Some(k),
                _ => None,
            },
            e,
            pal: Paleta::de_ahora(),
        };
        let contenido = Contenido {
            filas: &self.lista.filas,
            secciones: &self.lista.secciones,
            panel: DelPanel {
                consulta: &self.consulta,
                teclado: self.teclado,
                sobre_cerrar: self.sobre == Some(Sobre::Cerrar),
                acciones: self
                    .visibles
                    .iter()
                    .filter_map(|&i| self.acciones.get(i))
                    .map(|e| (e.icono, e.texto.as_str(), e.peligro))
                    .collect(),
                sobre_accion: match self.sobre {
                    Some(Sobre::Accion(n)) => Some(n),
                    _ => None,
                },
            },
        };
        let o = c.origen();
        p.desplazar(o.x as f32 + dx, o.y as f32);
        pintar_cuerpo(p, &estado, &contenido, textos);
        p.desplazar(0.0, 0.0);
        p.soltar_recorte();
        self.rayita
            .set(self.teclado && self.consulta.rayita_visible(Instant::now()));
    }
}
