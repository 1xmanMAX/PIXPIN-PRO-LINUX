//! **La ventana de PinDesk**: la de los chats, como la de Windows hoy
//! (`ventana_chat.rs`, con la cara de Telegram que comparte con Android):
//! la lista de chats a la izquierda, con su avatar, su ultima linea, la
//! fecha y lo que queda por leer, y el chat elegido a la derecha sobre su
//! papel de color, con las burbujas verdes de lo que mandas tu y blancas de
//! lo demas, el dia en una pastilla y el codigo de cada mensaje
//! (`#12·K7Q2`).
//!
//! Lee y escribe los mismos ficheros (`chat.rs`): un chat que llega de
//! Windows o de Android se abre aqui tal cual.
//!
//! Sigue el tema claro u oscuro del escritorio (`escritorio::oscuro`), con
//! los colores de Windows para cada uno.
//!
//! Al pie de la lista, la barra flotante de Windows 0.25.21
//! (`principal_barra.rs`) y la fila «Archivados · N»; clic derecho en un
//! chat lo archiva (`principal_archivados.rs`).
//!
//! Teclado: escribir va a la caja de abajo; Intro manda; Ctrl+V pega la
//! imagen copiada; Ctrl+O adjunta un archivo; Ctrl+F busca un chat;
//! Ctrl+Shift+F busca dentro del chat; Ctrl+N crea uno; Alt o Ctrl con ↑ ↓
//! cambian de chat; AvPag y RePag desplazan; Esc borra la busqueda; Ctrl+W
//! cierra la ventana (PinDesk sigue en la bandeja).

use std::path::PathBuf;

use pindesk_proyecto::almacen::Ficha;
use pindesk_proyecto::chats_archivados::{self as almacen_arc, Archivado, Linea};
use pindesk_proyecto::cuaderno::{Clase, Mensaje};
use pindesk_render::icono::{Icono, material};
use pindesk_render::{Color, Pintor, RectF};

use crate::chat;
use crate::con_la_ia;
use crate::orden::Orden;
use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja, rgb, rgba};

#[path = "principal_archivados.rs"]
mod archivados;
#[path = "principal_barra.rs"]
mod barra;
#[path = "principal_buscar.rs"]
mod buscar;
#[path = "principal_marco.rs"]
mod marco;
use crate::mesa;
use barra::Celda;
use marco::{BARRA, Parte};
pub(crate) use marco::{
    acento as acento_de_funcion, icono as icono_de_funcion, textos as textos_de_funcion,
};

const FILA: f32 = 62.0;
const ARRIBA_LISTA: f32 = 68.0;
const CABECERA: f32 = 60.0;
const ABAJO: f32 = 70.0;
const RADIO_BURBUJA: f32 = 17.0;
const LADO_FOTO: f32 = 320.0;
const TEXTO_TAM: f32 = 14.0;
/// La miniatura de un lienzo en su burbuja.
const ANCHO_LIENZO: f32 = 300.0;
const ALTO_LIENZO: f32 = 190.0;
/// Las tareas que se ven en la burbuja de una lista.
const TAREAS_A_LA_VISTA: usize = 8;
/// Lo que la lista deja libre debajo de su ultima fila: la barra flotante
/// y el «+» encima de ella.
const PIE_LISTA: f32 = barra::RESERVA + 70.0;

/// Los colores de un tema: los de `CLARO` y `OSCURO` de Windows.
#[derive(Debug, Clone, Copy)]
pub struct Colores {
    pub(crate) lista: Color,
    pub(crate) texto: Color,
    pub(crate) apagado: Color,
    pub(crate) fila_sobre: Color,
    pub(crate) fila_elegida: Color,
    pub(crate) texto_elegido: Color,
    pub(crate) contador: Color,
    pub(crate) buscador: Color,
    pub(crate) enviar: Color,
    pub(crate) papel: (Color, Color),
    pub(crate) separador: Color,
    pub(crate) burbuja_mia: Color,
    pub(crate) tinta_mia: Color,
    pub(crate) hora_mia: Color,
    pub(crate) burbuja_otra: Color,
    pub(crate) tinta_otra: Color,
    pub(crate) hora_otra: Color,
    pub(crate) dia: Color,
    pub(crate) dia_texto: Color,
    pub(crate) isla: Color,
    pub(crate) isla_borde: Color,
    pub(crate) campo: Color,
    pub(crate) campo_apagado: Color,
    pub(crate) pildora: Color,
    pub(crate) pildora_texto: Color,
    pub(crate) circulo: Color,
    pub(crate) circulo_icono: Color,
    pub(crate) redondo: Color,
    pub(crate) redondo_icono: Color,
    /// La barra de titulo, y sus botones con el raton encima.
    pub(crate) barra: Color,
    pub(crate) boton_sobre: Color,
    pub(crate) cerrar_sobre: Color,
}

pub const CLARO: Colores = Colores {
    lista: rgb(0xffffff),
    texto: rgb(0x222222),
    apagado: rgb(0x999999),
    fila_sobre: rgb(0xf1f1f1),
    fila_elegida: rgb(0x419fd9),
    texto_elegido: rgb(0xffffff),
    contador: rgb(0x40a7e3),
    buscador: rgb(0xf1f1f1),
    enviar: rgb(0x40a7e3),
    papel: (rgb(0x86bfb2), rgb(0x8ab8d2)),
    separador: rgb(0xe0e0e0),
    burbuja_mia: rgb(0xefffde),
    tinta_mia: rgb(0x101b24),
    hora_mia: rgb(0x3f7a30),
    burbuja_otra: rgb(0xffffff),
    tinta_otra: rgb(0x222222),
    hora_otra: rgb(0x707579),
    dia: rgb(0xe1e3f3),
    dia_texto: rgb(0x42465e),
    isla: rgb(0xffffff),
    isla_borde: rgba(0x101b24, 0.10),
    campo: rgb(0xeceef8),
    campo_apagado: rgb(0x5d5f71),
    pildora: rgb(0xffffff),
    pildora_texto: rgb(0x1b1b21),
    circulo: rgb(0xffdea6),
    circulo_icono: rgb(0x3e2d00),
    redondo: rgb(0x4a3a12),
    redondo_icono: rgb(0xf5e6b8),
    barra: rgb(0xf1f1f1),
    boton_sobre: rgb(0xe5e5e5),
    cerrar_sobre: rgb(0xe81123),
};

pub const OSCURO: Colores = Colores {
    lista: rgb(0x17212b),
    texto: rgb(0xf5f5f5),
    apagado: rgb(0x7f91a4),
    fila_sobre: rgb(0x202b36),
    fila_elegida: rgb(0x2b5278),
    texto_elegido: rgb(0xffffff),
    contador: rgb(0x4082bc),
    buscador: rgb(0x242f3d),
    enviar: rgb(0x5288c1),
    papel: (rgb(0x151e27), rgb(0x10161d)),
    separador: rgb(0x101921),
    burbuja_mia: rgb(0x3e618a),
    tinta_mia: rgb(0xfafafa),
    hora_mia: rgb(0xc8e0f2),
    burbuja_otra: rgb(0x243447),
    tinta_otra: rgb(0xf5f5f5),
    hora_otra: rgb(0xadb9c5),
    dia: rgb(0x242b55),
    dia_texto: rgb(0xc5c9ea),
    isla: rgb(0x14192d),
    isla_borde: rgb(0x3a4060),
    campo: rgb(0x242b55),
    campo_apagado: rgb(0xb4b9d7),
    pildora: rgb(0x161b31),
    pildora_texto: rgb(0xe8eaf6),
    circulo: rgb(0x493a11),
    circulo_icono: rgb(0xfee8b7),
    redondo: rgb(0x4a3a12),
    redondo_icono: rgb(0xf5e6b8),
    barra: rgb(0x242f3d),
    boton_sobre: rgb(0x2c3847),
    cerrar_sobre: rgb(0xe92539),
};

/// Lo del menu del clic derecho sobre un mensaje.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OpcionMensaje {
    Copiar,
    Abrir,
    /// «Convertir en base de datos» o «Añadir a una base de datos» (Mesa).
    AColeccion,
    /// A la papelera, con sus archivos: o todo, o nada (como en Windows).
    Borrar,
    /// «Crear sticker» de una foto (a la caja).
    CrearSticker,
    /// «Recordar»: el menu pasa a las paradas de la hora.
    Recordar,
    /// Una parada de «Recordar» (`avisos::paradas`).
    RecordarEn(u8),
    QuitarRecordatorio,
    /// «Escuchar» (o «Callar» mientras se lee): la voz de PinDesk.
    Escuchar,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    Buscar,
    /// La pastilla «✦ IA» / «Chat» de la cabecera: al otro lado.
    Lado,
    /// El anillo de las tareas del chat: abre Tareas.
    Tareas,
    /// El «⋮» de la fila del buscador, y lo que hay en su menu.
    Mas,
    MasOpcion(usize),
    /// Un mosaico de la pestana Funciones.
    Funcion(usize),
    Nuevo,
    Chat(usize),
    BuscarEnChat,
    /// Las flechas del pie de buscar y «Ver en lista».
    BuscarAnterior,
    BuscarSiguiente,
    BuscarLista,
    /// El ✕ de algo que espera en la caja.
    QuitarEspera(usize),
    /// La carita de la caja: la coleccion de stickers.
    BotonStickers,
    Sticker(usize),
    /// El ✕ de un sticker de la coleccion: fuera de ella, en este equipo.
    QuitarSticker(usize),
    Escribir,
    Adjuntar,
    /// El microfono de la caja: dictar con TinyASR.
    Dictar,
    Enviar,
    Mensaje(usize),
    Foto(usize),
    /// La fila «Archivados · N».
    Archivados,
    /// La flecha de volver de los archivados a los chats.
    Volver,
    Archivado(usize),
    Desarchivar,
    MenuArchivar,
    MenuArchivados,
    /// Una opcion del menu del clic derecho sobre un mensaje.
    MenuMensaje(OpcionMensaje),
    Barra(Celda),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Foco {
    Escribir,
    Buscar,
    Nuevo,
    BuscarEnChat,
}

pub struct Principal {
    raiz: PathBuf,
    oscuro: bool,
    c: Colores,
    chats: Vec<Ficha>,
    elegido: Option<String>,
    mensajes: Vec<Mensaje>,
    /// **El lado «IA» del chat** (manual de la voz y el chat, §8): lo
    /// hablado con la IA, aparte. `otro_lado`: el borrador y por donde se
    /// leia en el lado que no se ve.
    lado_ia: bool,
    otro_lado: (String, f32),
    escrito: String,
    buscado: String,
    nuevo: String,
    en_chat: String,
    /// La barra de buscar dentro del chat esta abierta.
    buscando_en_chat: bool,
    /// Por cual resultado se va y si se ven en lista.
    buscar: buscar::Estado,
    foco: Foco,
    /// Cuanto se subio el chat desde abajo del todo.
    desde_abajo: f32,
    alto_chat: f32,
    alto_vista: f32,
    desplazada_lista: f32,
    alto_lista: f32,
    zonas: Zonas<Z>,
    encima: Option<Z>,
    /// El menu del clic derecho: el chat y donde se abrio.
    menu: Option<(usize, f32, f32)>,
    /// El menu del clic derecho sobre un mensaje: el mensaje y donde.
    menu_mensaje: Option<(usize, f32, f32)>,
    /// El menu del mensaje ensena las paradas de «Recordar».
    menu_recordar: bool,
    /// La coleccion de stickers abierta encima de la caja.
    panel_stickers: Option<Vec<crate::stickers::Guardado>>,
    /// Con algo, la lista ensena los chats archivados.
    archivo: Option<Vec<Archivado>>,
    /// El archivado que se ve a la derecha y sus mensajes.
    visto: Option<usize>,
    lineas: Vec<Linea>,
    /// Cuantos hay archivados (la fila del pie).
    cuantos_archivados: usize,
    /// Lo que se dice al pie de la lista tras archivar o desarchivar.
    aviso: Option<String>,
    alto_ventana: f32,
    /// La barra de titulo y la pestana Funciones.
    marco: marco::Marco,
    /// Mesa: las colecciones (la tercera parte del interruptor).
    mesa: mesa::Mesa,
    /// Los textos de Mesa (el catalogo en espanol).
    textos: pindesk_store::Catalogo,
    /// Donde estaba el raton (para la rueda en Mesa).
    mesa_raton: pindesk_geom::Punto,
    /// Las fotos de la Mesa ya subidas (portadas, archivos).
    mesa_fotos: mesa::Fotos,
    /// Un dialogo del escritorio que la Mesa pidio (abrir o guardar), en
    /// su hilo.
    mesa_dialogo: Option<std::sync::mpsc::Receiver<DeDialogo>>,
    /// El menu del «⋮» esta abierto.
    menu_mas: bool,
    /// Las miniaturas de los lienzos ya leidas, por su referencia.
    lienzos: std::cell::RefCell<
        std::collections::HashMap<String, std::rc::Rc<Vec<pindesk_motor2d::Elemento>>>,
    >,
}

/// **El color del tema** de `pindesk.toml` (`color_tema`, Funciones →
/// Color del tema) sobre los colores de siempre: la fila elegida, el boton
/// de enviar y los contadores, como el acento de Windows.
fn con_color_del_tema(mut c: Colores, raiz: &std::path::Path) -> Colores {
    if let Some(s) = crate::datos::color_del_tema(raiz) {
        let k = rgb(s);
        c.fila_elegida = k;
        c.enviar = k;
        c.contador = k;
    }
    c
}

/// El ancho de la lista para una ventana de `ancho`.
fn ancho_lista(ancho: f32) -> f32 {
    if ancho >= 1000.0 {
        392.0
    } else {
        (ancho * 0.36).clamp(260.0, 392.0)
    }
}

/// Si los ajustes dicen que la ventana empieza en Mesa
/// (`vista_principal = "mesa"`, como en Windows).
fn empieza_en_mesa(raiz: &std::path::Path) -> bool {
    std::fs::read_to_string(pindesk_sistema::nombre::ajustes_en(raiz))
        .ok()
        .and_then(|t| t.parse::<toml::Table>().ok())
        .is_some_and(|t| t.get("vista_principal").and_then(|v| v.as_str()) == Some("mesa"))
}

/// Un punto de la ventana en pixeles enteros, para Mesa.
fn punto(x: f32, y: f32) -> pindesk_geom::Punto {
    pindesk_geom::Punto {
        x: x.round() as i32,
        y: y.round() as i32,
    }
}

/// La tecla de Linux con el codigo de tecla de Windows que entiende Mesa.
fn vk_de(t: &Tecla) -> Option<u32> {
    Some(match t {
        Tecla::Esc => 0x1B,
        Tecla::Intro => 0x0D,
        Tecla::Arriba => 0x26,
        Tecla::Abajo => 0x28,
        Tecla::Izquierda => 0x25,
        Tecla::Derecha => 0x27,
        Tecla::Borrar => 0x08,
        Tecla::Supr => 0x2E,
        Tecla::AvPag => 0x22,
        Tecla::RePag => 0x21,
        Tecla::Inicio => 0x24,
        Tecla::Fin => 0x23,
        Tecla::Texto(s) => {
            let c = s.chars().next()?.to_ascii_uppercase();
            if !c.is_ascii_alphanumeric() {
                return None;
            }
            c as u32
        }
    })
}

/// Lo que vuelve de un dialogo del escritorio pedido por la Mesa.
enum DeDialogo {
    Elegidos(Vec<PathBuf>),
    Guardado(Option<bool>),
}

impl Principal {
    /// Un evento para Mesa, con los chats y los textos.
    fn mesa_evento(&mut self, ev: mesa::Entrada) -> mesa::Respuesta {
        if let mesa::Entrada::Mover(l) | mesa::Entrada::Pulsar(l) = ev {
            self.mesa_raton = l;
        }
        self.mesa.evento(ev, &self.chats, &self.textos)
    }

    /// Lo que pide Mesa, hecho en la ventana.
    fn tras_mesa(&mut self, r: mesa::Respuesta) -> Respuesta {
        match r {
            mesa::Respuesta::NoEsMio => Respuesta::Nada,
            mesa::Respuesta::Hecho => Respuesta::Repintar,
            mesa::Respuesta::Igual => Respuesta::Nada,
            mesa::Respuesta::Pedir(pedido) => self.pedido_de_mesa(pedido),
        }
    }

    /// Lo que la Mesa pide a la ventana: los dialogos del escritorio (en su
    /// hilo, para no parar la ventana), abrir con su programa, volver al chat.
    fn pedido_de_mesa(&mut self, pedido: mesa::PedidoAVentana) -> Respuesta {
        use mesa::PedidoAVentana as P;
        match pedido {
            P::ElegirArchivo => {
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let r =
                        crate::escritorio::elegir_archivos("Importar a Mesa").unwrap_or_default();
                    let _ = tx.send(DeDialogo::Elegidos(r));
                });
                self.mesa_dialogo = Some(rx);
                Respuesta::Repintar
            }
            P::Guardar {
                nombre,
                extension,
                bytes,
                ..
            } => {
                let (tx, rx) = std::sync::mpsc::channel();
                std::thread::spawn(move || {
                    let ok = crate::escritorio::guardar_como(&nombre, &extension)
                        .map(|ruta| std::fs::write(ruta, &bytes).is_ok());
                    let _ = tx.send(DeDialogo::Guardado(ok));
                });
                self.mesa_dialogo = Some(rx);
                Respuesta::Repintar
            }
            P::AbrirArchivo(r, _) => {
                let fichero = self
                    .mesa
                    .para_abrir(&r)
                    .and_then(|(chat, m)| mesa::fichero_de_mensaje(&self.raiz, &chat, &m));
                match fichero {
                    Some(f) => Respuesta::AbrirFuera(f),
                    None => Respuesta::Avisar(
                        "No se pudo abrir".into(),
                        "El archivo no está en este equipo".into(),
                    ),
                }
            }
            P::AbrirCon(ruta) => Respuesta::AbrirFuera(ruta),
            P::AbrirEnlace(url) => {
                if url.starts_with("https://") || url.starts_with("http://") {
                    Respuesta::AbrirFuera(PathBuf::from(url))
                } else {
                    Respuesta::Nada
                }
            }
            P::VerEnElChat { chat, .. } => {
                self.cambiar_a(Parte::Chat);
                self.abrir(&chat);
                Respuesta::Repintar
            }
        }
    }

    /// Lo que llego a la Mesa desde otros hilos: el dialogo, los trabajos
    /// en el fondo, la IA y lo que pidio releer.
    fn recoger_mesa(&mut self) {
        if let Some(rx) = &self.mesa_dialogo {
            match rx.try_recv() {
                Ok(DeDialogo::Elegidos(rutas)) => {
                    self.mesa_dialogo = None;
                    self.mesa.archivos_elegidos(&rutas, &self.textos);
                }
                Ok(DeDialogo::Guardado(ok)) => {
                    self.mesa_dialogo = None;
                    self.mesa.guardado(ok, &self.textos);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(_) => self.mesa_dialogo = None,
            }
        }
        self.mesa.recoger(&self.textos);
        if mesa::tomar_refrescar() {
            self.mesa.atender_cambios();
        }
    }

    /// Una tecla para Mesa: la tecla (con Ctrl y Mayus) y, si se escribe,
    /// sus letras.
    fn tecla_en_mesa(&mut self, t: &Tecla, ctrl: bool) -> mesa::Respuesta {
        let shift = mesa::mayus_ahora();
        let mut r = mesa::Respuesta::NoEsMio;
        let escribe = matches!(t, Tecla::Texto(_)) && !ctrl;
        if !escribe && let Some(vk) = vk_de(t) {
            r = self.mesa_evento(mesa::Entrada::Tecla { vk, shift, ctrl });
        }
        if escribe && let Tecla::Texto(s) = t {
            for c in s.chars() {
                r = self.mesa_evento(mesa::Entrada::Caracter(c));
            }
        }
        r
    }

    pub fn nueva(raiz: PathBuf, oscuro: bool) -> Principal {
        let mut p = Principal {
            c: con_color_del_tema(if oscuro { OSCURO } else { CLARO }, &raiz),
            raiz,
            oscuro,
            chats: Vec::new(),
            elegido: None,
            mensajes: Vec::new(),
            lado_ia: false,
            otro_lado: (String::new(), 0.0),
            escrito: String::new(),
            buscado: String::new(),
            nuevo: String::new(),
            en_chat: String::new(),
            buscando_en_chat: false,
            buscar: Default::default(),
            foco: Foco::Escribir,
            desde_abajo: 0.0,
            alto_chat: 0.0,
            alto_vista: 0.0,
            desplazada_lista: 0.0,
            alto_lista: 0.0,
            zonas: Zonas::default(),
            encima: None,
            menu: None,
            menu_mensaje: None,
            menu_recordar: false,
            panel_stickers: None,
            archivo: None,
            visto: None,
            lineas: Vec::new(),
            cuantos_archivados: 0,
            aviso: None,
            alto_ventana: 0.0,
            marco: marco::Marco::default(),
            mesa: mesa::Mesa::default(),
            textos: pindesk_store::Catalogo::nuevo(pindesk_store::idioma::Idioma::Espanol),
            mesa_raton: pindesk_geom::Punto { x: 0, y: 0 },
            mesa_fotos: Default::default(),
            mesa_dialogo: None,
            menu_mas: false,
            lienzos: Default::default(),
        };
        p.refrescar();
        // La Mesa sobre el almacen de verdad (los chats de coleccion).
        p.mesa = mesa::Mesa::en(&p.raiz, pindesk_store::idioma::Idioma::Espanol);
        // Con «Vista principal: Mesa» en los ajustes, se abre en Mesa.
        if empieza_en_mesa(&p.raiz) {
            p.cambiar_a(Parte::Mesa);
        }
        p
    }

    fn visibles(&self) -> Vec<usize> {
        let q = ui::sin_acentos(&self.buscado);
        (0..self.chats.len())
            .filter(|&i| {
                let f = &self.chats[i];
                q.is_empty()
                    || ui::sin_acentos(&f.nombre).contains(&q)
                    || ui::sin_acentos(&f.resumen).contains(&q)
            })
            .collect()
    }

    /// Los mensajes que se ven: la conversacion entera, o solo los que
    /// llevan lo buscado con «Ver en lista».
    fn a_la_vista(&self) -> Vec<usize> {
        if self.en_lista() {
            return self.hallados();
        }
        (0..self.mensajes.len()).collect()
    }

    fn abrir(&mut self, id: &str) {
        // **El de una base se ve en la Mesa** (como en Windows y Android),
        // se llegue por donde se llegue.
        if mesa::es_de_la_mesa(id) {
            if self.marco.parte != Parte::Mesa {
                self.cambiar_a(Parte::Mesa);
            }
            self.mesa.abrir_pedida(id, None, &self.textos);
            return;
        }
        if self.elegido.as_deref() != Some(id) {
            self.lado_ia = false;
            self.otro_lado = (String::new(), 0.0);
        }
        self.elegido = Some(id.to_string());
        self.mensajes = self.leer(id);
        self.desde_abajo = 0.0;
        self.foco = Foco::Escribir;
        self.buscando_en_chat = false;
        self.en_chat.clear();
        self.buscar = Default::default();
    }

    /// Los mensajes del chat `id` que se ven en el lado de ahora.
    fn leer(&self, id: &str) -> Vec<Mensaje> {
        let mut v = chat::mensajes(&self.raiz, id);
        if self.se_parte(id) {
            v.retain(|m| con_la_ia::se_ve(m, self.lado_ia));
            if self.lado_ia {
                for m in &mut v {
                    con_la_ia::sin_mencion_delante(m);
                }
            }
        }
        v
    }

    /// Si el chat `id` tiene los dos lados (el «Asistente» no).
    fn se_parte(&self, id: &str) -> bool {
        self.chats
            .iter()
            .find(|f| f.id == id)
            .is_some_and(|f| con_la_ia::se_parte(&f.nombre))
    }

    /// Lo que hay en el chat antes de mandar algo desde el lado de la IA
    /// (`None` en el del chat): lo nuevo luego es suyo.
    fn antes_de_mandar(&self, id: &str) -> Option<std::collections::HashSet<String>> {
        (self.lado_ia && self.se_parte(id)).then(|| {
            chat::mensajes(&self.raiz, id)
                .into_iter()
                .map(|m| m.id)
                .collect()
        })
    }

    /// Lo mandado desde el lado de la IA (una nota, un archivo, un sticker)
    /// se queda en el: lleva `conLaIa`.
    fn tras_mandar(&self, id: &str, antes: Option<std::collections::HashSet<String>>) {
        let Some(antes) = antes else { return };
        let aparato = chat::aparato(&self.raiz);
        if let Err(e) = con_la_ia::lo_nuevo_es_suyo(&self.raiz, id, &aparato, &antes) {
            tracing::warn!(error = %e, "no se pudo dejar en el lado de la IA");
        }
    }

    /// **Al otro lado**: cada uno guarda su borrador y por donde se leia.
    fn cambiar_de_lado(&mut self, ia: bool) {
        if self.lado_ia == ia {
            return;
        }
        let (borrador, leido) = std::mem::take(&mut self.otro_lado);
        self.otro_lado = (
            std::mem::replace(&mut self.escrito, borrador),
            self.desde_abajo,
        );
        self.desde_abajo = leido;
        self.lado_ia = ia;
        self.buscando_en_chat = false;
        self.en_chat.clear();
        self.buscar = Default::default();
        if let Some(id) = self.elegido.clone() {
            self.mensajes = self.leer(&id);
        }
    }

    fn ficha(&self) -> Option<&Ficha> {
        let id = self.elegido.as_deref()?;
        self.chats.iter().find(|f| f.id == id)
    }

    fn enviar(&mut self) -> Respuesta {
        let texto = self.escrito.trim().to_string();
        let Some(id) = self.elegido.clone() else {
            return Respuesta::Nada;
        };
        // Lo que se manda desde el lado de la IA se queda en el (una foto,
        // un archivo, una nota); lo que menciona a la IA desde el chat lleva
        // a su lado.
        let partido = self.se_parte(&id);
        let a_la_ia = partido && !self.lado_ia && con_la_ia::menciona(&texto);
        // Con @asistente desde el chat, la foto o el archivo que van con la
        // pregunta tambien son de la IA (Windows 0.25.60).
        let antes = if a_la_ia {
            Some(
                chat::mensajes(&self.raiz, &id)
                    .into_iter()
                    .map(|m| m.id)
                    .collect(),
            )
        } else {
            self.antes_de_mandar(&id)
        };
        // Lo escrito y lo que espera en la caja, juntos.
        match crate::espera::enviar(&self.raiz, &id, &texto) {
            Ok(false) => Respuesta::Nada,
            Ok(true) => {
                self.tras_mandar(&id, antes);
                self.escrito.clear();
                if a_la_ia {
                    self.cambiar_de_lado(true);
                }
                self.refrescar();
                self.desde_abajo = 0.0;
                Respuesta::Repintar
            }
            Err(e) => Respuesta::Avisar("No se pudo guardar el mensaje".into(), e.to_string()),
        }
    }

    fn crear(&mut self) -> Respuesta {
        let nombre = self.nuevo.trim().to_string();
        if nombre.is_empty() {
            self.foco = Foco::Escribir;
            return Respuesta::Repintar;
        }
        match chat::crear(&self.raiz, &nombre) {
            Ok(id) => {
                self.nuevo.clear();
                self.refrescar();
                self.abrir(&id);
                Respuesta::Repintar
            }
            Err(e) => Respuesta::Avisar("No se pudo crear el chat".into(), e.to_string()),
        }
    }

    fn mover_eleccion(&mut self, paso: isize) -> Respuesta {
        let v = self.visibles();
        if v.is_empty() {
            return Respuesta::Nada;
        }
        let ahora = v
            .iter()
            .position(|&i| Some(self.chats[i].id.as_str()) == self.elegido.as_deref())
            .unwrap_or(0) as isize;
        let k = (ahora + paso).clamp(0, v.len() as isize - 1) as usize;
        let id = self.chats[v[k]].id.clone();
        self.abrir(&id);
        Respuesta::Repintar
    }

    fn desplazar_chat(&mut self, dy: f32) -> Respuesta {
        let max = (self.alto_chat - self.alto_vista).max(0.0);
        let nuevo = (self.desde_abajo + dy).clamp(0.0, max);
        if nuevo == self.desde_abajo {
            return Respuesta::Nada;
        }
        self.desde_abajo = nuevo;
        Respuesta::Repintar
    }

    /// Todo lo de debajo de la barra de titulo, en `ancho` x `alto`.
    fn pintar_debajo(&mut self, p: &Pintor, cx: &mut Contexto, ancho: f32, alto: f32) {
        let lista = ancho_lista(ancho);
        self.alto_ventana = alto;
        if self.marco.parte == Parte::Mesa {
            // Mesa tapa la lista y el chat; la barra de abajo sigue.
            let c = self.c;
            let d = mesa::Disposicion {
                zona: pindesk_geom::Rect {
                    x: 0,
                    y: 0,
                    ancho: ancho.max(0.0) as u32,
                    alto: alto.max(0.0) as u32,
                },
                pie_lista: barra::RESERVA as i32,
            };
            self.recoger_mesa();
            // Las fotos que pidio el fotograma anterior: las que ya estan
            // hechas se suben; las demas llegan (y repintan) solas.
            if self.mesa_fotos.len() > 256 {
                self.mesa_fotos.clear();
            }
            for r in self.mesa.fotos_a_cargar() {
                if !self.mesa_fotos.contains_key(&r)
                    && let Some(m) = cx.miniaturas.de(p.motor(), &r, 480)
                {
                    let (w, h) = m.tamano();
                    self.mesa_fotos.insert(r, (m, w, h));
                }
            }
            self.mesa.pintar(
                p,
                &d,
                &c,
                100,
                &self.textos,
                &self.chats,
                std::time::Instant::now(),
                Some(&self.mesa_fotos),
            );
            self.pintar_pie_de_lista(p, lista, alto, false);
            return;
        }
        if self.marco.parte == Parte::Funciones {
            self.pintar_chat(p, cx, lista, ancho, alto);
            self.pintar_funciones(p, lista, alto);
            self.pintar_menu(p, ancho, alto);
            return;
        }
        if self.archivo.is_some() {
            self.pintar_archivado(p, lista, ancho, alto);
            let c = self.c;
            p.rellenar(caja(0.0, 0.0, lista, alto), c.lista);
            p.rellenar(caja(lista - 1.0, 0.0, 1.0, alto), c.separador);
            self.pintar_lista_archivados(p, lista, alto);
            self.pintar_pie_de_lista(p, lista, alto, false);
        } else {
            self.pintar_chat(p, cx, lista, ancho, alto);
            self.pintar_lista(p, lista, alto);
        }
        self.pintar_menu(p, ancho, alto);
        self.pintar_menu_mas(p, lista);
        self.pintar_menu_mensaje(p, ancho, alto);
    }

    /// Las opciones del menu de un mensaje: copiar (el texto o la foto),
    /// abrir (un archivo) y llevarlo a la Mesa.
    fn opciones_de_mensaje(&self, i: usize) -> Vec<(OpcionMensaje, &'static Icono, String)> {
        let Some(m) = self.mensajes.get(i) else {
            return Vec::new();
        };
        let mut v = Vec::new();
        if self.menu_recordar {
            // Las paradas del arco de Windows (sin «otra hora»).
            let ahora = pindesk_sistema::entorno::ahora_utc_ms();
            for (k, (texto, _)) in crate::avisos::paradas(ahora).into_iter().enumerate() {
                v.push((
                    OpcionMensaje::RecordarEn(k as u8),
                    &material::ALARM,
                    texto.to_string(),
                ));
            }
            if crate::avisos::tiene_hora(m) {
                v.push((
                    OpcionMensaje::QuitarRecordatorio,
                    &material::CLOSE,
                    "Quitar el recordatorio".to_string(),
                ));
            }
            return v;
        }
        if !cuerpo(m).trim().is_empty() || self.foto_de(m).is_some() {
            v.push((
                OpcionMensaje::Copiar,
                &material::CONTENT_COPY,
                "Copiar".to_string(),
            ));
        }
        if !crate::voz::texto_de(&cuerpo(m)).trim().is_empty() {
            let leyendo = crate::voz::hablando().as_deref() == Some(m.id.as_str());
            v.push((
                OpcionMensaje::Escuchar,
                if leyendo {
                    &material::STOP
                } else {
                    &material::VOLUME_UP
                },
                if leyendo { "Callar" } else { "Escuchar" }.to_string(),
            ));
        }
        if self.foto_de(m).is_some() && !crate::stickers::es(m) {
            v.push((
                OpcionMensaje::CrearSticker,
                &material::EMOJI_EMOTIONS,
                "Crear sticker".to_string(),
            ));
        }
        if self
            .elegido
            .as_deref()
            .and_then(|id| chat::fichero(&self.raiz, id, m))
            .is_some()
        {
            v.push((
                OpcionMensaje::Abrir,
                &material::OPEN_IN_NEW,
                "Abrir".to_string(),
            ));
        }
        if self
            .elegido
            .as_deref()
            .is_some_and(|id| !pindesk_proyecto::almacen::es_chat_de_coleccion(id))
        {
            let clave = if mesa::se_convierte(m) {
                "col-convertir"
            } else {
                "col-anadir-titulo"
            };
            v.push((
                OpcionMensaje::AColeccion,
                &material::TABLE_CHART,
                self.textos.t(clave),
            ));
        }
        if self.elegido.is_some() {
            v.push((
                OpcionMensaje::Recordar,
                &material::ALARM,
                if crate::avisos::tiene_hora(m) {
                    "Cambiar el recordatorio…".to_string()
                } else {
                    "Recordar…".to_string()
                },
            ));
            v.push((
                OpcionMensaje::Borrar,
                &material::DELETE,
                self.textos.t("chat-borrar"),
            ));
        }
        v
    }

    fn pintar_menu_mensaje(&mut self, p: &Pintor, ancho: f32, alto: f32) {
        let Some((i, x, y)) = self.menu_mensaje else {
            return;
        };
        let opciones = self.opciones_de_mensaje(i);
        if opciones.is_empty() {
            return;
        }
        let c = self.c;
        let w = opciones
            .iter()
            .map(|o| p.medir_texto(&o.2, 14.0).0 + 64.0)
            .fold(200.0_f32, f32::max);
        let h = opciones.len() as f32 * 40.0 + 12.0;
        let r = caja(x.min(ancho - w - 6.0), y.min(alto - h - 6.0), w, h);
        sombra_pastilla(p, r, 12.0);
        p.rellenar_redondeado(r, 12.0, c.isla);
        p.trazar_redondeado(r, 12.0, 1.0, c.isla_borde);
        let mut fy = r.y + 6.0;
        for (o, icono, rotulo) in opciones {
            let fr = caja(r.x + 6.0, fy, w - 12.0, 40.0);
            let z = Z::MenuMensaje(o);
            if self.encima == Some(z) {
                p.rellenar_redondeado(fr, 8.0, c.fila_sobre);
            }
            ui::icono_en(p, icono, caja(fr.x + 6.0, fr.y, 28.0, 40.0), 20.0, c.texto);
            p.texto(&rotulo, fr.x + 42.0, fr.y + 11.0, 14.0, c.texto);
            self.zonas.poner(fr, z);
            fy += 40.0;
        }
    }

    fn opcion_de_mensaje(&mut self, i: usize, o: OpcionMensaje) -> Respuesta {
        let Some(m) = self.mensajes.get(i).cloned() else {
            return Respuesta::Repintar;
        };
        match o {
            OpcionMensaje::Copiar => match self.foto_de(&m) {
                Some(f) if cuerpo(&m).trim().is_empty() => Respuesta::CopiarImagen(f),
                _ => Respuesta::CopiarTexto(cuerpo(&m).trim().to_string()),
            },
            OpcionMensaje::Abrir => match self
                .elegido
                .as_deref()
                .and_then(|id| chat::fichero(&self.raiz, id, &m))
            {
                Some(f) => Respuesta::AbrirFuera(f),
                // Antes, clic y silencio (mejora 10 de Windows).
                None => Respuesta::Avisar(
                    "PinDesk".into(),
                    "Ese archivo no está en este equipo.".into(),
                ),
            },
            OpcionMensaje::Borrar => self.borrar_mensaje(&m.id),
            OpcionMensaje::Escuchar => {
                if crate::voz::hablando().as_deref() == Some(m.id.as_str()) {
                    crate::voz::callar();
                    return Respuesta::Repintar;
                }
                crate::voz::decir(&m.id, &crate::voz::texto_de(&cuerpo(&m)));
                // La primera vez se pregunta por bajar la voz de PinDesk;
                // mientras, lee la del sistema.
                if crate::voz::hay_que_preguntar() {
                    return Respuesta::Hacer(Orden::AbrirVoz);
                }
                Respuesta::Repintar
            }
            OpcionMensaje::Recordar => Respuesta::Repintar,
            OpcionMensaje::CrearSticker => {
                let (Some(chat_id), Some(foto)) = (self.elegido.clone(), self.foto_de(&m)) else {
                    return Respuesta::Repintar;
                };
                match crate::stickers::crear(&self.raiz, &chat_id, &foto) {
                    Ok(()) => Respuesta::Repintar,
                    Err(e) => Respuesta::Avisar("No se pudo crear el sticker".into(), e),
                }
            }
            OpcionMensaje::RecordarEn(k) => {
                let ahora = pindesk_sistema::entorno::ahora_utc_ms();
                let Some((_, cuando)) = crate::avisos::paradas(ahora).get(usize::from(k)).copied()
                else {
                    return Respuesta::Repintar;
                };
                self.cambiar_recordatorio(&m.id, Some(cuando))
            }
            OpcionMensaje::QuitarRecordatorio => self.cambiar_recordatorio(&m.id, None),
            OpcionMensaje::AColeccion => {
                let Some(f) = self.ficha().cloned() else {
                    return Respuesta::Repintar;
                };
                match self.mesa.desde_mensaje(&f.id, &f.nombre, &m, &self.textos) {
                    mesa::DesdeMensaje::Aviso(t) => Respuesta::Avisar("Mesa".into(), t),
                    mesa::DesdeMensaje::Elegir => self.cambiar_a(Parte::Mesa),
                }
            }
        }
    }

    /// Pone (o quita, con `None`) la hora del recordatorio del mensaje `id`.
    fn cambiar_recordatorio(&mut self, id: &str, cuando_utc: Option<i64>) -> Respuesta {
        let Some(chat_id) = self.elegido.clone() else {
            return Respuesta::Repintar;
        };
        let hecho = match cuando_utc {
            Some(t) => crate::avisos::poner(&self.raiz, &chat_id, id, t),
            None => crate::avisos::quitar(&self.raiz, &chat_id, id),
        };
        if let Err(e) = hecho {
            return Respuesta::Avisar("No se pudo poner el recordatorio".into(), e.to_string());
        }
        self.mensajes = self.leer(&chat_id);
        Respuesta::Repintar
    }

    /// Borra el mensaje `id` del chat abierto: primero a la papelera, con sus
    /// archivos, y solo entonces fuera del chat. Si algo falla, el chat se
    /// queda como estaba y se dice.
    fn borrar_mensaje(&mut self, id: &str) -> Respuesta {
        let Some(chat_id) = self.elegido.clone() else {
            return Respuesta::Repintar;
        };
        let ids = std::collections::BTreeSet::from([id.to_string()]);
        // Con la hora del reloj (UTC): se compara con la del movil.
        let ahora = pindesk_sistema::entorno::ahora_utc_ms();
        let hecho = pindesk_proyecto::vista::borrar_del_chat(&self.raiz, &chat_id, &ids, ahora);
        if hecho.as_ref().is_ok_and(|b| !b.quitados.is_empty()) {
            // La fila de la lista ensena lo ultimo que queda.
            let resumen = chat::mensajes(&self.raiz, &chat_id)
                .last()
                .map(|m| m.resumen())
                .unwrap_or_default();
            let _ = pindesk_proyecto::almacen::Indice::cambiar_ficha(&self.raiz, &chat_id, |f| {
                f.resumen = resumen;
            });
        }
        self.refrescar();
        match hecho {
            Err(e) => Respuesta::Avisar("PinDesk".into(), format!("No se borró el mensaje: {e}")),
            Ok(b) => {
                if !b.con_papelera {
                    // Sin papelera (un chat que no la lleva): los archivos
                    // de lo quitado se van del disco, como en Windows.
                    // Menos lo que enlaza una fila de la Mesa.
                    for m in &b.quitados {
                        if pindesk_proyecto::vista::enlazado(&self.raiz, &chat_id, m) {
                            continue;
                        }
                        if let Some(f) = chat::fichero(&self.raiz, &chat_id, m) {
                            let _ = std::fs::remove_file(f);
                        }
                    }
                }
                match b.sin_marca {
                    Some(e) => Respuesta::Avisar(
                        "PinDesk".into(),
                        format!(
                            "Borrado aquí, pero los demás aparatos aún no lo saben y \
                             la sincronización puede traerlo otra vez: {e}"
                        ),
                    ),
                    None => Respuesta::Repintar,
                }
            }
        }
    }

    /// Lo que lleva el menu del «⋮»: lo de Linux que en Windows esta en la
    /// bandeja y en los botones de la cabecera.
    const MAS: [(&'static Icono, &'static str); 6] = [
        (&material::CROP_FREE, "Capturar una zona"),
        (&material::DRAW, "Anotar la pantalla"),
        (&material::INBOX, "Bandeja temporal"),
        (&material::ADD, "Nuevo chat"),
        (&material::RECORD_VOICE_OVER, "Voz y dictado"),
        (&material::SETTINGS, "Ajustes"),
    ];

    fn opcion_mas(&mut self, k: usize) -> Respuesta {
        match k {
            0 => Respuesta::Hacer(Orden::Capturar),
            1 => Respuesta::Hacer(Orden::AnotarPantalla),
            2 => Respuesta::Hacer(Orden::BandejaTemporal),
            3 => {
                self.marco.parte = Parte::Chat;
                self.archivo = None;
                self.foco = Foco::Nuevo;
                self.desplazada_lista = 0.0;
                Respuesta::Repintar
            }
            4 => Respuesta::Hacer(Orden::AbrirVoz),
            5 => Respuesta::Hacer(Orden::AbrirAjustes),
            _ => Respuesta::Nada,
        }
    }

    /// El menu del «⋮», colgado debajo de el.
    fn pintar_menu_mas(&mut self, p: &Pintor, lista: f32) {
        if !self.menu_mas {
            return;
        }
        let c = self.c;
        let w = 240.0;
        let h = Self::MAS.len() as f32 * 40.0 + 12.0;
        let r = caja((lista - 12.0 - w).max(6.0), 56.0, w, h);
        sombra_pastilla(p, r, 12.0);
        p.rellenar_redondeado(r, 12.0, c.isla);
        p.trazar_redondeado(r, 12.0, 1.0, c.isla_borde);
        for (k, (icono, rotulo)) in Self::MAS.iter().enumerate() {
            let fr = caja(r.x + 6.0, r.y + 6.0 + k as f32 * 40.0, w - 12.0, 40.0);
            if self.encima == Some(Z::MasOpcion(k)) {
                p.rellenar_redondeado(fr, 8.0, c.fila_sobre);
            }
            ui::icono_en(p, icono, caja(fr.x + 6.0, fr.y, 28.0, 40.0), 20.0, c.texto);
            p.texto(rotulo, fr.x + 42.0, fr.y + 11.0, 14.0, c.texto);
            self.zonas.poner(fr, Z::MasOpcion(k));
        }
    }

    fn adjuntar(&self) -> Respuesta {
        match &self.elegido {
            Some(id) => Respuesta::ElegirArchivo(id.clone()),
            None => Respuesta::Nada,
        }
    }

    // ---- Pintar ---------------------------------------------------------

    fn pintar_lista(&mut self, p: &Pintor, lista: f32, alto: f32) {
        let c = self.c;
        p.rellenar(caja(0.0, 0.0, lista, alto), c.lista);
        p.rellenar(caja(lista - 1.0, 0.0, 1.0, alto), c.separador);

        // La fila del buscador de Windows con la barra inferior: el logo, el
        // buscador y el «⋮» redondo, marron con el icono crema.
        ui::logo(p, caja(12.0, 19.0, 30.0, 30.0));
        let buscar = caja(48.0, 17.0, lista - 48.0 - 56.0, 34.0);
        pastilla_campo(
            p,
            buscar,
            &self.buscado,
            "Buscar",
            self.foco == Foco::Buscar,
            c.buscador,
            c.texto,
            c.apagado,
        );
        self.zonas.poner(buscar, Z::Buscar);
        let mas = caja(lista - 46.0, 17.0, 34.0, 34.0);
        boton_redondo(
            p,
            mas,
            &material::MORE_VERT,
            self.encima == Some(Z::Mas) || self.menu_mas,
            &c,
        );
        self.zonas.poner(mas, Z::Mas);

        let arriba = ARRIBA_LISTA;
        let mut y = arriba - self.desplazada_lista;
        let visibles = self.visibles();
        let con_pie = self.cuantos_archivados > 0 && self.buscado.is_empty();
        self.alto_lista = visibles.len() as f32 * FILA
            + if self.foco == Foco::Nuevo { FILA } else { 0.0 }
            + if con_pie { 44.0 } else { 0.0 }
            + PIE_LISTA;
        p.con_recorte(caja(0.0, arriba, lista - 1.0, alto - arriba), |p| {
            if self.foco == Foco::Nuevo {
                let r = caja(12.0, y + 12.0, lista - 24.0, 38.0);
                pastilla_campo(
                    p,
                    r,
                    &self.nuevo,
                    "Nombre del chat nuevo · Intro",
                    true,
                    c.buscador,
                    c.texto,
                    c.apagado,
                );
                y += FILA;
            }
            if visibles.is_empty() {
                ui::centrado(
                    p,
                    "Ningún chat se llama así",
                    caja(0.0, y + 20.0, lista, 24.0),
                    13.0,
                    c.apagado,
                );
            }
            let hoy = ui::dia_local(pindesk_sistema::entorno::ahora_utc_ms());
            for i in visibles {
                let r = caja(0.0, y, lista - 1.0, FILA);
                y += FILA;
                if r.y > alto || r.y + r.alto < arriba {
                    continue;
                }
                let f = &self.chats[i];
                let elegido = Some(f.id.as_str()) == self.elegido.as_deref();
                if elegido {
                    p.rellenar(r, c.fila_elegida);
                } else if self.encima == Some(Z::Chat(i)) {
                    p.rellenar(r, c.fila_sobre);
                }
                let (tinta, suave) = if elegido {
                    (c.texto_elegido, rgba(0xffffff, 0.85))
                } else {
                    (c.texto, c.apagado)
                };
                avatar_de_chat(p, f, (33.0, r.y + FILA / 2.0), 23.0);
                let x = 68.0;
                let cuando = if f.tocado > 0 {
                    let dia = ui::dia_local(f.tocado);
                    if dia == hoy {
                        ui::hora(f.tocado)
                    } else {
                        let (_, m, d) = ui::fecha_de_dia(dia);
                        format!("{d:02}/{m:02}")
                    }
                } else {
                    String::new()
                };
                let (ancho_c, _) = p.medir_texto(&cuando, 12.0);
                p.texto(&cuando, lista - 14.0 - ancho_c, r.y + 12.0, 12.0, suave);
                p.texto_linea(
                    &f.nombre,
                    x,
                    r.y + 10.0,
                    14.0,
                    lista - x - 22.0 - ancho_c,
                    tinta,
                );
                let resumen = if !f.resumen.is_empty() {
                    f.resumen.replace('\n', " ")
                } else {
                    "Sin mensajes todavía".into()
                };
                let mut ancho_r = lista - x - 14.0;
                if f.sin_leer > 0 && !elegido {
                    let t = f.sin_leer.to_string();
                    let (w, _) = p.medir_texto(&t, 11.5);
                    let lado = (w + 12.0).max(20.0);
                    let b = caja(lista - 14.0 - lado, r.y + 32.0, lado, 20.0);
                    p.rellenar_redondeado(b, 10.0, c.contador);
                    ui::centrado(p, &t, b, 11.5, Color::BLANCO);
                    ancho_r -= lado + 8.0;
                }
                p.texto_linea(&resumen, x, r.y + 34.0, 13.0, ancho_r, suave);
                self.zonas.poner(r, Z::Chat(i));
            }
            // «Archivados · N», discreta al pie (solo sin buscar).
            if con_pie {
                let r = caja(0.0, y, lista - 1.0, 44.0);
                if self.encima == Some(Z::Archivados) {
                    p.rellenar(r, c.fila_sobre);
                }
                ui::icono_en(
                    p,
                    &ui::iconos::ARCHIVAR,
                    caja(18.0, r.y, 30.0, 44.0),
                    20.0,
                    c.apagado,
                );
                p.texto(
                    &format!("Archivados · {}", self.cuantos_archivados),
                    68.0,
                    r.y + 13.0,
                    13.5,
                    c.apagado,
                );
                self.zonas.poner(r, Z::Archivados);
            }
        });
        self.pintar_pie_de_lista(p, lista, alto, true);
    }

    /// Lo de abajo de la lista: la barra flotante, el «+» encima (si
    /// `con_mas`) y el aviso de lo ultimo hecho.
    fn pintar_pie_de_lista(&mut self, p: &Pintor, lista: f32, alto: f32, con_mas: bool) {
        let c = self.c;
        let tope = self.pintar_barra(p, lista, alto);
        if let Some(t) = self.aviso.clone() {
            let (w, _) = p.medir_texto(&t, 12.5);
            let w = (w + 28.0).min(lista - 24.0);
            let r = caja((lista - w) / 2.0, tope - 44.0, w, 30.0);
            p.rellenar_redondeado(r, 15.0, rgba(0x000000, 0.72));
            p.texto_linea(&t, r.x + 14.0, r.y + 7.0, 12.5, w - 28.0, Color::BLANCO);
        }
        if !con_mas {
            return;
        }
        let centro = (lista - 46.0, tope - 10.0 - 27.0);
        let mas = caja(centro.0 - 27.0, centro.1 - 27.0, 54.0, 54.0);
        p.circulo((centro.0, centro.1 + 2.0), 28.0, rgba(0x000000, 0.12));
        p.circulo(
            centro,
            27.0,
            if self.encima == Some(Z::Nuevo) {
                mezclar(c.enviar, Color::NEGRO, 0.1)
            } else {
                c.enviar
            },
        );
        ui::icono_en(p, &material::ADD, mas, 30.0, Color::BLANCO);
        self.zonas.poner(mas, Z::Nuevo);
    }

    /// El ancho maximo de una burbuja en un chat de `ancho_c`.
    fn ancho_max(ancho_c: f32) -> f32 {
        (ancho_c * 0.68).clamp(220.0, 520.0)
    }

    /// Lo que mide de alto un mensaje (sin el hueco).
    fn alto_de(&self, p: &Pintor, cx: &mut Contexto, m: &Mensaje, maximo: f32) -> f32 {
        let pie = 20.0;
        if chat::es_lienzo(m) {
            return 8.0 + ALTO_LIENZO + 30.0 + pie;
        }
        if chat::es_lista_de_tareas(m) {
            let n = pindesk_proyecto::mini::leer_tareas(&m.texto).len();
            let filas = n.min(TAREAS_A_LA_VISTA) as f32;
            let mas = if n > TAREAS_A_LA_VISTA { 22.0 } else { 0.0 };
            return 14.0 + 26.0 + filas * 26.0 + mas + 8.0 + pie;
        }
        if let Some(f) = self.foto_de(m).filter(|_| crate::stickers::es(m)) {
            let (_, h) = tamano_sticker(cx, p, &f);
            return h + 4.0 + 22.0;
        }
        if let Some(f) = self.foto_de(m) {
            let (w, h) = tamano_foto(cx, p, &f);
            let texto = if m.texto.trim().is_empty() {
                0.0
            } else {
                p.medir_parrafo(m.texto.trim(), TEXTO_TAM, maximo - 24.0, &[])
                    .1
                    + 6.0
                    + pie
            };
            let _ = w;
            return h + 8.0 + texto;
        }
        if let Some(ic) = adjunto(m) {
            let _ = ic;
            let (_, h) = p.medir_parrafo(&detalle(m), 12.5, maximo - 90.0, &[]);
            return 16.0 + 20.0 + h.max(16.0) + 6.0 + pie;
        }
        p.medir_parrafo(&cuerpo(m), TEXTO_TAM, maximo - 24.0, &[]).1 + 16.0 + pie
    }

    /// Los elementos del lienzo de `m`, leidos una vez y guardados hasta
    /// que algo cambie (`refrescar`).
    fn elementos_del_lienzo(&self, m: &Mensaje) -> std::rc::Rc<Vec<pindesk_motor2d::Elemento>> {
        let (Some(id), Some(r)) = (self.elegido.as_deref(), m.referencia.as_deref()) else {
            return Default::default();
        };
        if let Some(e) = self.lienzos.borrow().get(r) {
            return e.clone();
        }
        let ruta = pindesk_proyecto::almacen::lienzo(&self.raiz, id, r);
        let e = std::rc::Rc::new(
            std::fs::read_to_string(ruta)
                .ok()
                .and_then(|t| pindesk_motor2d::excalidraw::leer(&t).ok())
                .map(|l| l.elementos())
                .unwrap_or_default(),
        );
        self.lienzos.borrow_mut().insert(r.to_string(), e.clone());
        e
    }

    fn foto_de(&self, m: &Mensaje) -> Option<PathBuf> {
        if !chat::es_imagen(m) {
            return None;
        }
        chat::fichero(&self.raiz, self.elegido.as_deref()?, m)
    }

    fn pintar_chat(&mut self, p: &Pintor, cx: &mut Contexto, x0: f32, ancho: f32, alto: f32) {
        let c = self.c;
        let ancho_c = ancho - x0;
        p.rect_degradado(
            caja(x0, 0.0, ancho_c, alto),
            (x0, 0.0),
            (ancho, alto),
            c.papel.0,
            c.papel.1,
        );
        let Some(f) = self.ficha().cloned() else {
            let t = "Elige un chat para empezar";
            let (w, _) = p.medir_texto(t, 13.0);
            let r = caja(
                x0 + (ancho_c - w - 28.0) / 2.0,
                alto / 2.0 - 14.0,
                w + 28.0,
                28.0,
            );
            p.rellenar_redondeado(r, 14.0, rgba(0x000000, 0.22));
            ui::centrado(p, t, r, 13.0, Color::BLANCO);
            return;
        };

        // Los mensajes, de abajo arriba.
        let arriba = CABECERA;
        // Lo que espera en la caja va encima de ella: se le deja su sitio.
        let esperan = self
            .elegido
            .as_deref()
            .is_some_and(|id| !crate::espera::de(&self.raiz, id).is_empty());
        let abajo = alto - ABAJO - if esperan { 42.0 } else { 0.0 };
        self.alto_vista = abajo - arriba;
        let maximo = Self::ancho_max(ancho_c);
        let hoy = ui::dia_local(pindesk_sistema::entorno::ahora_utc_ms());
        self.buscar_al_dia();
        let vista = self.a_la_vista();
        let mut altos = Vec::with_capacity(vista.len());
        let mut total = 14.0;
        let mut dia_antes = None;
        for &i in &vista {
            let m = &self.mensajes[i];
            let dia = ui::dia_local(m.cuando);
            let separador = if dia_antes != Some(dia) { 40.0 } else { 0.0 };
            dia_antes = Some(dia);
            let h = self.alto_de(p, cx, m, maximo);
            altos.push((separador, h));
            total += separador + h + 6.0;
        }
        self.alto_chat = total;
        let tope = (total - self.alto_vista).max(0.0);
        // A un resultado de buscar: en el centro de lo que se ve.
        if let Some(i) = self.buscar.ir_a.take() {
            let mut antes = 0.0;
            for (k, &j) in vista.iter().enumerate() {
                let (sep, h) = altos[k];
                antes += sep;
                if j == i {
                    let centro = arriba + self.alto_vista / 2.0;
                    self.desde_abajo = centro - h / 2.0 - (abajo - total + 6.0 + antes);
                    break;
                }
                antes += h + 6.0;
            }
        }
        self.desde_abajo = self.desde_abajo.clamp(0.0, tope);
        let mut y = abajo - total + self.desde_abajo + 6.0;
        let hallado = self.id_del_hallado();
        let mensajes = std::mem::take(&mut self.mensajes);
        p.con_recorte(caja(x0, 0.0, ancho_c, abajo), |p| {
            if vista.is_empty() {
                let t = if mensajes.is_empty() {
                    "Aún no hay mensajes aquí"
                } else {
                    "Ningún mensaje lleva eso"
                };
                let (w, _) = p.medir_texto(t, 13.0);
                let r = caja(
                    x0 + (ancho_c - w - 28.0) / 2.0,
                    alto / 2.0 - 40.0,
                    w + 28.0,
                    28.0,
                );
                p.rellenar_redondeado(r, 14.0, c.dia);
                ui::centrado(p, t, r, 13.0, c.dia_texto);
            }
            let mut dia_antes = None;
            for (k, &i) in vista.iter().enumerate() {
                let m = &mensajes[i];
                let (sep, h) = altos[k];
                let dia = ui::dia_local(m.cuando);
                if dia_antes != Some(dia) {
                    dia_antes = Some(dia);
                    if y + sep > 0.0 && y < abajo {
                        let t = ui::nombre_de_dia(dia, hoy);
                        let (w, _) = p.medir_texto(&t, 12.5);
                        let r = caja(x0 + (ancho_c - w - 24.0) / 2.0, y + 9.0, w + 24.0, 24.0);
                        p.rellenar_redondeado(r, 12.0, c.dia);
                        ui::centrado(p, &t, r, 12.5, c.dia_texto);
                    }
                    y += sep;
                }
                if y + h > 0.0 && y < abajo {
                    // **La franja del resultado por el que se va**, de lado
                    // a lado.
                    if hallado.as_deref() == Some(m.id.as_str()) {
                        p.rellenar(
                            caja(x0, y - 1.0, ancho_c, h + 2.0),
                            Color {
                                a: 0.10,
                                ..c.enviar
                            },
                        );
                    }
                    self.pintar_mensaje(p, cx, i, m, x0, ancho_c, maximo, y, h);
                }
                y += h + 6.0;
            }
        });
        self.mensajes = mensajes;

        // La cabecera sobre el papel, con un velo que apaga lo que pasa por
        // detras (Windows 0.25.63, `FundidoDelBorde` de Android e iPhone):
        // entero hasta la mitad y luego una curva sin codos hasta nada.
        let velo = c.papel.0;
        let alto_velo = CABECERA + 14.0;
        p.rect_degradado_paradas(
            caja(x0, 0.0, ancho_c, alto_velo),
            (x0, 0.0),
            (x0, alto_velo),
            &paradas_del_velo(velo),
        );
        self.pintar_cabecera(p, &f, x0, ancho_c);
        self.pintar_caja(p, x0, ancho_c, alto);
        self.pintar_panel_stickers(p, cx, x0, ancho_c, alto);
    }

    fn pintar_cabecera(&mut self, p: &Pintor, f: &Ficha, x0: f32, ancho_c: f32) {
        let c = self.c;
        let y = 8.0;
        let h = 44.0;
        let derecha = x0 + ancho_c - 10.0 - h;
        let lupa = caja(derecha, y, h, h);
        sombra_pastilla(p, lupa, h / 2.0);
        p.rellenar_redondeado(lupa, h / 2.0, c.pildora);
        ui::icono_en(
            p,
            if self.buscando_en_chat {
                &material::CLOSE
            } else {
                &material::SEARCH
            },
            lupa,
            22.0,
            c.pildora_texto,
        );
        self.zonas.poner(lupa, Z::BuscarEnChat);

        if self.buscando_en_chat {
            let ancho = (ancho_c - 2.0 * h - 60.0).min(420.0);
            let r = caja(x0 + (ancho_c - ancho) / 2.0, y, ancho, h);
            sombra_pastilla(p, r, h / 2.0);
            pastilla_campo(
                p,
                r,
                &self.en_chat,
                "Buscar en este chat",
                self.foco == Foco::BuscarEnChat,
                c.pildora,
                c.pildora_texto,
                c.campo_apagado,
            );
            return;
        }
        // Al otro lado: «✦ IA» desde el chat, «Chat» desde la IA.
        let partido = con_la_ia::se_parte(&f.nombre);
        let mut borde = derecha;
        if partido {
            let (icono, rotulo) = if self.lado_ia {
                (&material::FORUM, "Chat")
            } else {
                (&material::AUTO_AWESOME, "IA")
            };
            let wl = p.medir_texto(rotulo, 14.0).0 + 48.0;
            let lado = caja(derecha - 8.0 - wl, y, wl, h);
            sombra_pastilla(p, lado, h / 2.0);
            p.rellenar_redondeado(lado, h / 2.0, c.pildora);
            if self.encima == Some(Z::Lado) {
                p.rellenar_redondeado(lado, h / 2.0, rgba(0x808080, 0.15));
            }
            ui::icono_en(
                p,
                icono,
                caja(lado.x + 8.0, y, 24.0, h),
                18.0,
                c.pildora_texto,
            );
            ui::texto_en(
                p,
                rotulo,
                caja(lado.x + 34.0, y, wl - 38.0, h),
                14.0,
                c.pildora_texto,
            );
            self.zonas.poner(lado, Z::Lado);
            borde = lado.x;
        }
        // El anillo de las tareas del chat, a la izquierda de «IA».
        if let Some(cuenta) = cuenta_de_tareas(&self.mensajes) {
            let b = caja(borde - 8.0 - h, y, h, h);
            sombra_pastilla(p, b, h / 2.0);
            p.rellenar_redondeado(b, h / 2.0, c.pildora);
            if self.encima == Some(Z::Tareas) {
                p.rellenar_redondeado(b, h / 2.0, rgba(0x808080, 0.15));
            }
            pintar_anillo(p, &c, b, cuenta);
            self.zonas.poner(b, Z::Tareas);
            borde = b.x;
        }
        // **El nombre, suelto** (Windows 0.25.63, como el iPhone y Android):
        // a la izquierda y sin pastilla, sobre el velo.
        let r = caja(x0 + 12.0, y, (borde - x0 - 24.0).max(0.0), h);
        avatar_de_chat(p, f, (r.x + 16.0, r.y + h / 2.0), 16.0);
        ui::texto_en(
            p,
            &f.nombre,
            caja(r.x + 32.0 + 10.0, r.y, (r.ancho - 48.0).max(0.0), h),
            15.5,
            c.texto,
        );
        let (w, _) = p.medir_texto(&f.nombre, 15.5);
        let r = caja(r.x, r.y, (32.0 + 10.0 + w + 16.0).min(r.ancho), h);
        // En el lado de la IA, el globito «✦ IA» en la esquina del nombre.
        if partido && self.lado_ia {
            let g = caja(r.x + r.ancho - 34.0, r.y - 6.0, 40.0, 18.0);
            p.rellenar_redondeado(g, 9.0, c.enviar);
            ui::centrado(p, "✦ IA", g, 10.5, Color::BLANCO);
        }
    }

    fn pintar_caja(&mut self, p: &Pintor, x0: f32, ancho_c: f32, alto: f32) {
        let c = self.c;
        let isla = caja(x0 + 8.0, alto - ABAJO + 8.0, ancho_c - 16.0, ABAJO - 16.0);
        if self.buscando_en_chat {
            self.pintar_pie_buscar(p, isla);
            return;
        }
        // Lo dictado entra en lo escrito segun se oye.
        for t in crate::voz::dictado::recoger() {
            self.escrito = crate::voz::dictado::juntar(&self.escrito, &t);
        }
        sombra_pastilla(p, isla, isla.alto / 2.0);
        p.rellenar_redondeado(isla, isla.alto / 2.0, c.isla);
        p.trazar_redondeado(isla, isla.alto / 2.0, 1.0, c.isla_borde);
        let clip = caja(isla.x + 6.0, isla.y + 6.0, 42.0, isla.alto - 12.0);
        if self.encima == Some(Z::Adjuntar) {
            p.circulo(
                (clip.x + 21.0, clip.y + clip.alto / 2.0),
                19.0,
                rgba(0x808080, 0.15),
            );
        }
        ui::icono_en(p, &material::ATTACH_FILE, clip, 22.0, c.campo_apagado);
        self.zonas.poner(clip, Z::Adjuntar);
        let carita = caja(clip.x + 42.0, clip.y, 40.0, clip.alto);
        if self.encima == Some(Z::BotonStickers) || self.panel_stickers.is_some() {
            p.circulo(
                (carita.x + 20.0, carita.y + carita.alto / 2.0),
                18.0,
                rgba(0x808080, 0.15),
            );
        }
        ui::icono_en(p, &material::EMOJI_EMOTIONS, carita, 22.0, c.campo_apagado);
        self.zonas.poner(carita, Z::BotonStickers);
        let campo = caja(
            isla.x + 94.0,
            isla.y + 6.0,
            isla.ancho - 94.0 - 100.0,
            isla.alto - 12.0,
        );
        pastilla_campo(
            p,
            campo,
            &self.escrito,
            if self.lado_ia {
                "Escribe a la IA de este chat…"
            } else {
                "Escribe un mensaje…"
            },
            self.foco == Foco::Escribir,
            c.campo,
            c.pildora_texto,
            c.campo_apagado,
        );
        self.zonas.poner(campo, Z::Escribir);
        // Dictar: rojo mientras escucha.
        let micro = caja(
            isla.x + isla.ancho - 96.0,
            isla.y + 4.0,
            42.0,
            isla.alto - 8.0,
        );
        let dictando = crate::voz::dictado::en_marcha();
        if dictando {
            p.circulo(
                (micro.x + 21.0, micro.y + micro.alto / 2.0),
                18.0,
                rgba(0xd03a2e, 0.18),
            );
        } else if self.encima == Some(Z::Dictar) {
            p.circulo(
                (micro.x + 21.0, micro.y + micro.alto / 2.0),
                18.0,
                rgba(0x808080, 0.15),
            );
        }
        let tinta_micro = if dictando {
            rgb(0xd03a2e)
        } else {
            c.campo_apagado
        };
        ui::icono_en(p, &material::MIC, micro, 22.0, tinta_micro);
        self.zonas.poner(micro, Z::Dictar);
        let enviar = caja(
            isla.x + isla.ancho - 52.0,
            isla.y + 4.0,
            46.0,
            isla.alto - 8.0,
        );
        let esperan = self
            .elegido
            .as_deref()
            .map(|id| crate::espera::de(&self.raiz, id))
            .unwrap_or_default();
        self.pintar_esperan(p, &esperan, isla);
        let tinta = if self.escrito.trim().is_empty() && esperan.is_empty() {
            mezclar(c.enviar, c.isla, 0.35)
        } else {
            c.enviar
        };
        if self.encima == Some(Z::Enviar) {
            p.circulo(
                (enviar.x + 23.0, enviar.y + enviar.alto / 2.0),
                20.0,
                rgba(0x808080, 0.15),
            );
        }
        ui::icono_en(p, &material::SEND, enviar, 24.0, tinta);
        self.zonas.poner(enviar, Z::Enviar);
    }

    /// **La coleccion de stickers**, encima de la caja: pulsar uno lo manda.
    fn pintar_panel_stickers(
        &mut self,
        p: &Pintor,
        cx: &mut Contexto,
        x0: f32,
        ancho_c: f32,
        alto: f32,
    ) {
        let Some(lista) = self.panel_stickers.clone() else {
            return;
        };
        let c = self.c;
        let lado = 76.0;
        let aire = 8.0;
        let ancho = (ancho_c - 16.0).min(6.0 * (lado + aire) + aire + 8.0);
        let por_fila = (((ancho - aire) / (lado + aire)).floor() as usize).max(1);
        let filas = lista.len().div_ceil(por_fila).clamp(1, 3);
        let alto_panel = if lista.is_empty() {
            64.0
        } else {
            filas as f32 * (lado + aire) + aire
        };
        let r = caja(x0 + 8.0, alto - ABAJO - alto_panel - 6.0, ancho, alto_panel);
        sombra_pastilla(p, r, 16.0);
        p.rellenar_redondeado(r, 16.0, c.isla);
        p.trazar_redondeado(r, 16.0, 1.0, c.isla_borde);
        if lista.is_empty() {
            ui::centrado(
                p,
                "Aún no hay stickers: crea uno con el clic derecho en una foto",
                r,
                13.0,
                c.campo_apagado,
            );
            return;
        }
        for (k, s) in lista.iter().enumerate().take(por_fila * 3) {
            let (fila, col) = (k / por_fila, k % por_fila);
            let celda = caja(
                r.x + aire + col as f32 * (lado + aire),
                r.y + aire + fila as f32 * (lado + aire),
                lado,
                lado,
            );
            if self.encima == Some(Z::Sticker(k)) || self.encima == Some(Z::QuitarSticker(k)) {
                p.rellenar_redondeado(celda, 10.0, c.fila_sobre);
            }
            if let Some(mp) = cx.miniaturas.de(p.motor(), &s.ruta, 200) {
                let (w, h) = mp.tamano();
                let k2 = ((lado - 8.0) / w.max(1) as f32).min((lado - 8.0) / h.max(1) as f32);
                let (dw, dh) = (w as f32 * k2, h as f32 * k2);
                p.bitmap(
                    &mp,
                    caja(
                        celda.x + (lado - dw) / 2.0,
                        celda.y + (lado - dh) / 2.0,
                        dw,
                        dh,
                    ),
                    None,
                    false,
                );
            }
            self.zonas.poner(celda, Z::Sticker(k));
            if self.encima == Some(Z::Sticker(k)) || self.encima == Some(Z::QuitarSticker(k)) {
                let q = caja(celda.x + lado - 22.0, celda.y + 2.0, 20.0, 20.0);
                p.circulo((q.x + 10.0, q.y + 10.0), 10.0, rgba(0x000000, 0.45));
                ui::icono_en(p, &material::CLOSE, q, 14.0, Color::BLANCO);
                self.zonas.poner(q, Z::QuitarSticker(k));
            }
        }
    }

    /// **Lo que espera en la caja**: pastillas encima de ella, con su ✕.
    fn pintar_esperan(
        &mut self,
        p: &Pintor,
        esperan: &[pindesk_proyecto::por_enviar::Pendiente],
        isla: RectF,
    ) {
        let c = self.c;
        let alto = 34.0;
        let y = isla.y - alto - 8.0;
        let mut x = isla.x + 4.0;
        let fin = isla.x + isla.ancho;
        for (k, pe) in esperan.iter().enumerate() {
            let quedan = esperan.len() - k;
            let (wn, _) = p.medir_texto(&pe.nombre, 13.0);
            let w = (wn + 30.0 + 26.0 + 16.0).min(220.0);
            // Sin sitio: «+N» con lo que no cabe.
            if x + w > fin - 60.0 && quedan > 1 {
                let t = format!("+{quedan}");
                let (wt, _) = p.medir_texto(&t, 13.0);
                let r = caja(x, y, wt + 24.0, alto);
                sombra_pastilla(p, r, alto / 2.0);
                p.rellenar_redondeado(r, alto / 2.0, c.pildora);
                ui::centrado(p, &t, r, 13.0, c.pildora_texto);
                break;
            }
            let r = caja(x, y, w, alto);
            sombra_pastilla(p, r, alto / 2.0);
            p.rellenar_redondeado(r, alto / 2.0, c.pildora);
            let icono = if pe.es_foto() {
                &material::IMAGE
            } else {
                &material::ATTACH_FILE
            };
            ui::icono_en(p, icono, caja(r.x + 8.0, r.y, 22.0, alto), 18.0, c.enviar);
            ui::texto_en(
                p,
                &pe.nombre,
                caja(r.x + 34.0, r.y, w - 34.0 - 30.0, alto),
                13.0,
                c.pildora_texto,
            );
            let q = caja(r.x + w - 30.0, r.y + 4.0, 26.0, alto - 8.0);
            if self.encima == Some(Z::QuitarEspera(k)) {
                p.circulo((q.x + 13.0, q.y + q.alto / 2.0), 12.0, rgba(0x808080, 0.18));
            }
            ui::icono_en(p, &material::CLOSE, q, 16.0, c.campo_apagado);
            self.zonas.poner(q, Z::QuitarEspera(k));
            x += w + 8.0;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn pintar_mensaje(
        &mut self,
        p: &Pintor,
        cx: &mut Contexto,
        i: usize,
        m: &Mensaje,
        x0: f32,
        ancho_c: f32,
        maximo: f32,
        y: f32,
        h: f32,
    ) {
        let c = self.c;
        let mia = es_mio(m);
        let (fondo, tinta, hora) = if mia {
            (c.burbuja_mia, c.tinta_mia, c.hora_mia)
        } else {
            (c.burbuja_otra, c.tinta_otra, c.hora_otra)
        };
        // **Con recordatorio**, la burbuja es una tarjeta de su color (naranja
        // el aviso, verde la llamada; apagada cuando ya sono) y el pie dice
        // cuando, como en Windows y el movil.
        let aviso = crate::avisos::de(&self.raiz, m);
        let ahora = pindesk_sistema::entorno::ahora_utc_ms();
        let (fondo, tinta, hora) = match aviso {
            Some(a) => (
                rgb(a.colores(ahora)[0]),
                Color::BLANCO,
                Color {
                    a: 0.85,
                    ..Color::BLANCO
                },
            ),
            None => (fondo, tinta, hora),
        };
        let foto = self.foto_de(m);
        let mut pie = pie_de(m);
        if let Some(a) = aviso {
            pie.1 = format!("{} · {}", pie.1, crate::avisos::texto(a, ahora));
        }
        // **Un sticker no lleva burbuja**: la figura y, debajo, su pildora.
        if let Some(f) = foto.as_ref().filter(|_| crate::stickers::es(m)) {
            let (w, hh) = tamano_sticker(cx, p, f);
            let x = if mia {
                x0 + ancho_c - 16.0 - w
            } else {
                x0 + 16.0
            };
            let d = caja(x, y, w, hh);
            if let Some(mp) = cx.miniaturas.de(p.motor(), f, 360) {
                p.bitmap(&mp, d, None, false);
            }
            if matches!(self.encima, Some(Z::Mensaje(k) | Z::Foto(k)) if k == i) {
                p.rellenar_redondeado(d, 12.0, rgba(0x000000, 0.05));
            }
            self.zonas.poner(d, Z::Mensaje(i));
            let (w1, _) = p.medir_texto(&pie.0, 10.5);
            let (w2, _) = p.medir_texto(&pie.1, 11.0);
            let pw = w1 + w2 + 26.0;
            let px = if mia { x + w - pw } else { x };
            let pr = caja(px, y + hh + 4.0, pw, 20.0);
            let fondo_pie = match aviso {
                Some(a) => rgb(a.colores(ahora)[0]),
                None => rgba(0x000000, 0.35),
            };
            p.rellenar_redondeado(pr, 10.0, fondo_pie);
            p.texto(&pie.0, pr.x + 8.0, pr.y + 3.5, 10.5, Color::BLANCO);
            p.texto(&pie.1, pr.x + 14.0 + w1, pr.y + 3.0, 11.0, Color::BLANCO);
            let _ = (fondo, tinta, hora, maximo, h);
            return;
        }
        let (ancho_pie, _) = p.medir_texto(&pie.0, 10.5);
        let ancho_pie = ancho_pie + 12.0 + p.medir_texto(&pie.1, 11.0).0 + 22.0;
        let ancho = if let Some(f) = &foto {
            let (w, _) = tamano_foto(cx, p, f);
            w + 8.0
        } else if chat::es_lienzo(m) {
            ANCHO_LIENZO.min(maximo)
        } else if chat::es_lista_de_tareas(m) {
            (maximo).min(360.0)
        } else if adjunto(m).is_some() {
            let (w1, _) = p.medir_texto(&titulo_adjunto(m), 14.0);
            let (w2, _) = p.medir_parrafo(&detalle(m), 12.5, maximo - 90.0, &[]);
            (w1.max(w2) + 90.0).max(ancho_pie).min(maximo)
        } else {
            let (w, _) = p.medir_parrafo(&cuerpo(m), TEXTO_TAM, maximo - 24.0, &[]);
            (w + 24.0).max(ancho_pie).min(maximo)
        };
        let x = if mia {
            x0 + ancho_c - 16.0 - ancho
        } else {
            x0 + 16.0
        };
        let r = caja(x, y, ancho, h);
        p.rellenar_redondeado(
            caja(r.x, r.y + 1.0, r.ancho, r.alto),
            RADIO_BURBUJA,
            rgba(0x000000, 0.08),
        );
        p.rellenar_redondeado(r, RADIO_BURBUJA, fondo);
        if matches!(self.encima, Some(Z::Mensaje(k) | Z::Foto(k)) if k == i) {
            p.rellenar_redondeado(r, RADIO_BURBUJA, rgba(0x000000, 0.04));
        }
        self.zonas.poner(r, Z::Mensaje(i));

        if let Some(f) = &foto {
            let (w, hh) = tamano_foto(cx, p, f);
            let d = caja(x + 4.0, y + 4.0, w, hh);
            match cx.miniaturas.de(p.motor(), f, 720) {
                Some(mp) => ui::imagen_cubriendo(p, &mp, d, RADIO_BURBUJA - 4.0),
                None => {
                    p.rellenar_redondeado(d, RADIO_BURBUJA - 4.0, rgba(0x000000, 0.12));
                    ui::icono_en(p, &material::IMAGE, d, 32.0, hora);
                }
            }
            self.zonas.poner(d, Z::Foto(i));
            if m.texto.trim().is_empty() {
                // El pie encima de la foto, en una pastilla oscura.
                let (w1, _) = p.medir_texto(&pie.0, 10.5);
                let (w2, _) = p.medir_texto(&pie.1, 11.0);
                let pw = w1 + w2 + 26.0;
                let pr = caja(d.x + d.ancho - pw - 8.0, d.y + d.alto - 28.0, pw, 20.0);
                p.rellenar_redondeado(pr, 10.0, rgba(0x000000, 0.45));
                let cx_ = pr.x + 6.0;
                let et = caja(cx_ - 2.0, pr.y + 2.0, w1 + 8.0, 16.0);
                p.rellenar_redondeado(et, 5.0, rgba(0xffffff, 0.18));
                p.texto(&pie.0, cx_ + 2.0, pr.y + 3.5, 10.5, Color::BLANCO);
                p.texto(
                    &pie.1,
                    et.x + et.ancho + 4.0,
                    pr.y + 3.0,
                    11.0,
                    Color::BLANCO,
                );
            } else {
                p.parrafo(
                    m.texto.trim(),
                    x + 12.0,
                    d.y + d.alto + 6.0,
                    TEXTO_TAM,
                    maximo - 24.0,
                    &[],
                    tinta,
                );
                pintar_pie(p, &pie, x + 10.0, y + h - 19.0, tinta, hora);
            }
            return;
        }
        if chat::es_lienzo(m) {
            // La miniatura del dibujo sobre blanco; pulsarla lo abre.
            let d = caja(x + 4.0, y + 4.0, r.ancho - 8.0, ALTO_LIENZO);
            p.rellenar_redondeado(d, RADIO_BURBUJA - 4.0, Color::BLANCO);
            let elementos = self.elementos_del_lienzo(m);
            crate::funciones::lienzo::miniatura(p, &elementos, d);
            if elementos.is_empty() {
                ui::icono_en(p, &material::DRAW, d, 32.0, hora);
            }
            self.zonas.poner(d, Z::Foto(i));
            let nombre = if m.nombre.is_empty() {
                "Lienzo"
            } else {
                &m.nombre
            };
            p.icono(
                &material::DRAW,
                caja(x + 12.0, d.y + d.alto + 7.0, 16.0, 16.0),
                hora,
            );
            p.texto_linea(
                nombre,
                x + 34.0,
                d.y + d.alto + 6.0,
                14.0,
                r.ancho - 46.0,
                tinta,
            );
            pintar_pie(p, &pie, x + 10.0, y + h - 19.0, tinta, hora);
            return;
        }
        if chat::es_lista_de_tareas(m) {
            // La lista con sus casillas, como la tarjeta de Windows.
            let tareas = pindesk_proyecto::mini::leer_tareas(&m.texto);
            let (hechas, todas) = pindesk_proyecto::mini::cuenta(&tareas);
            let titulo = pindesk_proyecto::mini::titulo(&m.texto);
            let titulo = if titulo.is_empty() {
                "Tareas".to_string()
            } else {
                titulo
            };
            p.icono(
                &material::CHECKLIST,
                caja(x + 12.0, y + 12.0, 18.0, 18.0),
                c.enviar,
            );
            ui::negrita(p, &titulo, x + 36.0, y + 12.0, 14.0, tinta);
            let cuenta = format!("{hechas}/{todas}");
            let (wc, _) = p.medir_texto(&cuenta, 12.0);
            p.texto(&cuenta, x + r.ancho - 14.0 - wc, y + 14.0, 12.0, hora);
            let mut ty = y + 40.0;
            for t in tareas.iter().take(TAREAS_A_LA_VISTA) {
                let sx = x + 14.0 + f32::from(t.nivel) * 16.0;
                let cc = (sx + 8.0, ty + 9.0);
                if t.hecha {
                    p.circulo(cc, 8.0, c.enviar);
                    p.icono(
                        &material::CHECK,
                        caja(cc.0 - 6.0, cc.1 - 6.0, 12.0, 12.0),
                        Color::BLANCO,
                    );
                } else {
                    p.trazar_redondeado(caja(cc.0 - 8.0, cc.1 - 8.0, 16.0, 16.0), 8.0, 1.5, hora);
                }
                let (visible, _) = pindesk_proyecto::mini::partir(&t.texto);
                let (texto, _) = pindesk_proyecto::mini::imagenes_de(visible);
                let tw = x + r.ancho - 12.0 - (sx + 24.0);
                p.texto_linea(
                    &texto,
                    sx + 24.0,
                    ty + 1.0,
                    13.5,
                    tw,
                    if t.hecha { hora } else { tinta },
                );
                ty += 26.0;
            }
            if tareas.len() > TAREAS_A_LA_VISTA {
                p.texto(
                    &format!(
                        "y {} más · ábrela en Tareas",
                        tareas.len() - TAREAS_A_LA_VISTA
                    ),
                    x + 14.0,
                    ty + 2.0,
                    12.0,
                    hora,
                );
            }
            self.zonas.poner(r, Z::Foto(i));
            pintar_pie(p, &pie, x + 10.0, y + h - 19.0, tinta, hora);
            return;
        }
        if let Some(ic) = adjunto(m) {
            let centro = (x + 12.0 + 22.0, y + 12.0 + 22.0);
            p.circulo(centro, 22.0, c.circulo);
            ui::icono_en(
                p,
                ic,
                caja(centro.0 - 22.0, centro.1 - 22.0, 44.0, 44.0),
                22.0,
                c.circulo_icono,
            );
            p.texto_linea(
                &titulo_adjunto(m),
                x + 66.0,
                y + 12.0,
                14.0,
                r.ancho - 78.0,
                tinta,
            );
            p.parrafo(
                &detalle(m),
                x + 66.0,
                y + 32.0,
                12.5,
                maximo - 90.0,
                &[],
                hora,
            );
            pintar_pie(p, &pie, x + 10.0, y + h - 19.0, tinta, hora);
            return;
        }
        p.parrafo(
            &cuerpo(m),
            x + 12.0,
            y + 8.0,
            TEXTO_TAM,
            maximo - 24.0,
            &[],
            tinta,
        );
        pintar_pie(p, &pie, x + 10.0, y + h - 19.0, tinta, hora);
    }
}

/// **Un boton redondo de la fila del buscador**, como en Windows
/// (`pintar_boton_de_la_cabecera`): marron oscuro con el icono crema, y un
/// velo con el raton encima.
fn boton_redondo(p: &Pintor, r: RectF, icono: &Icono, sobre: bool, c: &Colores) {
    let radio = r.alto / 2.0;
    p.rellenar_redondeado(r, radio, c.redondo);
    if sobre {
        p.rellenar_redondeado(r, radio, Color { a: 0.18, ..c.texto });
    }
    ui::icono_en(p, icono, r, r.ancho * 0.56, c.redondo_icono);
}

/// Un circulo en degradado de arriba (`arriba`) abajo (`abajo`), el fondo
/// de las fotos de emoji y de los logos de fabrica (`logo::pintar_fondo`).
fn circulo_degradado(p: &Pintor, centro: (f32, f32), radio: f32, (arriba, abajo): (u32, u32)) {
    let r = caja(centro.0 - radio, centro.1 - radio, radio * 2.0, radio * 2.0);
    if arriba == abajo || !p.empujar_recorte_redondeado(r, radio) {
        p.circulo(centro, radio, rgb(arriba));
        return;
    }
    p.rect_degradado(
        r,
        (centro.0, r.y),
        (centro.0, r.y + r.alto),
        rgb(arriba),
        rgb(abajo),
    );
    p.soltar_recorte_redondeado();
}

/// El avatar de un chat, como en Windows: Asistente, Enviados y Mensajes
/// guardados con su logo de fabrica (`logo_de_fabrica.rs`: el degradado y
/// el dibujo blanco); la foto de emoji o de color que viaja con el chat; y
/// si no, sus iniciales sobre su color.
fn avatar_de_chat(p: &Pintor, f: &Ficha, centro: (f32, f32), radio: f32) {
    use pindesk_proyecto::avatar::{self, DeFabrica};
    let propio = avatar::de_ficha(f).filter(|a| !a.es_lo_de_siempre() && !a.es_imagen());
    if propio.is_none()
        && let Some(cual) = DeFabrica::de(f)
    {
        circulo_degradado(p, centro, radio, cual.fondo());
        let dibujo = match cual {
            DeFabrica::Asistente => &material::AUTO_AWESOME,
            DeFabrica::Enviados => &material::SEND,
            DeFabrica::Guardados => &material::BOOKMARK,
        };
        let lado = radio * 2.0 * 0.56;
        // El avion de `send` pesa a la izquierda: un pelo a la derecha.
        let dx = if cual == DeFabrica::Enviados {
            0.06 * radio
        } else {
            0.0
        };
        p.icono(
            dibujo,
            caja(
                centro.0 - lado / 2.0 + dx,
                centro.1 - lado / 2.0,
                lado,
                lado,
            ),
            Color::BLANCO,
        );
        return;
    }
    if let Some(a) = &propio {
        let fondo = a.fondo().unwrap_or_else(|| {
            let c = color_de_avatar(&f.codigo_unico());
            let u = |v: f32| (v * 255.0).round() as u32;
            let x = (u(c.r) << 16) | (u(c.g) << 8) | u(c.b);
            (x, x)
        });
        circulo_degradado(p, centro, radio, fondo);
        if let Some(e) = a.el_emoji() {
            let tam = radio * 2.0 * 0.52;
            let (w, h) = p.medir_texto(e, tam);
            p.texto_color(
                e,
                centro.0 - w / 2.0,
                centro.1 - h / 2.0,
                tam,
                Color::BLANCO,
            );
            return;
        }
    } else {
        // Sin foto: el circulo del color del chat (el mismo en Windows y en
        // Android, por su codigo) con sus iniciales.
        p.circulo(centro, radio, color_de_avatar(&f.codigo_unico()));
    }
    let i = pindesk_ui::foto_del_chat::iniciales_del_chat(&f.nombre);
    let tam = radio * 0.75;
    let (ancho, alto) = p.medir_texto(&i, tam);
    p.texto(
        &i,
        centro.0 - ancho / 2.0,
        centro.1 - alto / 2.0,
        tam,
        Color::BLANCO,
    );
}

/// Los siete de Telegram, elegidos por el codigo del chat como en Windows
/// (`color_avatar`): un chat tiene el mismo color en todos los aparatos.
fn color_de_avatar(codigo: &str) -> Color {
    rgb(pindesk_ui::foto_del_chat::color_del_chat(codigo))
}

fn mezclar(a: Color, b: Color, t: f32) -> Color {
    Color {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: 1.0,
    }
}

fn sombra_pastilla(p: &Pintor, r: RectF, radio: f32) {
    p.rellenar_redondeado(
        caja(r.x, r.y + 1.5, r.ancho, r.alto),
        radio,
        rgba(0x000000, 0.10),
    );
}

/// Un campo de texto redondo del todo, sin borde.
#[allow(clippy::too_many_arguments)]
fn pastilla_campo(
    p: &Pintor,
    r: RectF,
    escrito: &str,
    pista: &str,
    foco: bool,
    fondo: Color,
    tinta: Color,
    apagado: Color,
) {
    p.rellenar_redondeado(r, r.alto / 2.0, fondo);
    let x = r.x + 14.0;
    let dentro = caja(x, r.y, r.ancho - 28.0, r.alto);
    let (_, alto_letra) = p.medir_texto("Ag", 14.0);
    let cy = r.y + r.alto / 2.0;
    if escrito.is_empty() {
        ui::texto_en(p, pista, dentro, 14.0, apagado);
        if foco {
            p.rellenar(caja(x, cy - alto_letra / 2.0, 1.5, alto_letra), tinta);
        }
    } else {
        // Lo ultimo escrito siempre a la vista.
        let (ancho, _) = p.medir_texto(escrito, 14.0);
        let sobra = (ancho - dentro.ancho + 4.0).max(0.0);
        p.con_recorte(dentro, |p| {
            p.texto(escrito, x - sobra, cy - alto_letra / 2.0, 14.0, tinta);
        });
        if foco {
            let cx = (x + ancho - sobra + 1.0).min(dentro.x + dentro.ancho);
            p.rellenar(caja(cx, cy - alto_letra / 2.0, 1.5, alto_letra), tinta);
        }
    }
}

/// El codigo del mensaje (`#12·K7Q2`) y su hora.
fn pie_de(m: &Mensaje) -> (String, String) {
    (
        m.codigo_chat().map(|c| format!("#{c}")).unwrap_or_default(),
        ui::hora(m.cuando),
    )
}

fn pintar_pie(p: &Pintor, pie: &(String, String), x: f32, y: f32, tinta: Color, hora: Color) {
    let mut px = x;
    if !pie.0.is_empty() {
        let (w, _) = p.medir_texto(&pie.0, 10.5);
        let et = caja(px, y - 1.0, w + 10.0, 16.0);
        p.rellenar_redondeado(et, 5.0, Color { a: 0.08, ..tinta });
        p.texto(&pie.0, px + 5.0, y + 0.5, 10.5, hora);
        px += et.ancho + 6.0;
    }
    p.texto(&pie.1, px, y, 11.0, hora);
}

/// Las paradas del velo de arriba: entero hasta la mitad y luego una curva
/// suave hasta nada (las de Windows).
fn paradas_del_velo(color: Color) -> Vec<(f32, Color)> {
    const PASOS: u32 = 10;
    const ENTERO: f32 = 0.5;
    const TINTE: f32 = 0.94;
    let con = |a: f32| Color {
        a: a * TINTE,
        ..color
    };
    std::iter::once((0.0, con(1.0)))
        .chain((0..=PASOS).map(|k| {
            let t = k as f32 / PASOS as f32;
            (
                ENTERO + t * (1.0 - ENTERO),
                con(1.0 - t * t * (3.0 - 2.0 * t)),
            )
        }))
        .collect()
}

/// **Las tareas del chat**: cuantas quedan y cuantas hay; `None` sin
/// ninguna (el anillo de la cabecera).
fn cuenta_de_tareas(mensajes: &[Mensaje]) -> Option<(usize, usize)> {
    let (mut quedan, mut todas) = (0, 0);
    for m in mensajes.iter().filter(|m| chat::es_lista_de_tareas(m)) {
        for t in pindesk_proyecto::mini::leer_tareas(&m.texto) {
            todas += 1;
            quedan += usize::from(!t.hecha);
        }
    }
    (todas > 0).then_some((quedan, todas))
}

/// **El anillo de las tareas que quedan** (Windows 0.25.63, `AnilloDeTareas`
/// del iPhone y de Android): cuantas, dentro de un aro que se llena con las
/// hechas; con todas hechas, una marca.
fn pintar_anillo(p: &Pintor, c: &Colores, r: RectF, (quedan, todas): (usize, usize)) {
    let (cx, cy) = (r.x + r.ancho / 2.0, r.y + r.alto / 2.0);
    let (radio, grosor) = (12.5, 2.4);
    let arco = |hasta: f32| -> Vec<(f32, f32)> {
        let n = (64.0 * hasta).ceil().max(2.0) as usize;
        (0..=n)
            .map(|i| {
                let a = (i as f32 / n as f32 * hasta - 0.25) * std::f32::consts::TAU;
                (cx + radio * a.cos(), cy + radio * a.sin())
            })
            .collect()
    };
    p.polilinea(
        &arco(1.0),
        grosor,
        Color {
            a: 0.16,
            ..c.pildora_texto
        },
    );
    let lleno = (todas - quedan) as f32 / todas as f32;
    if lleno > 0.0 {
        p.polilinea(&arco(lleno), grosor, c.enviar);
    }
    if quedan == 0 {
        ui::icono_en(p, &material::CHECK, r, 15.0, c.enviar);
        return;
    }
    let (t, tam) = if quedan > 99 {
        ("99+".to_string(), 9.0)
    } else {
        (quedan.to_string(), 12.0)
    };
    let (w, h) = p.medir_texto(&t, tam);
    p.texto(&t, cx - w / 2.0, cy - h / 2.0, tam, c.pildora_texto);
}

/// Lo de quien es: a la derecha y en verde lo que se manda desde los
/// aparatos de uno; a la izquierda lo del asistente.
fn es_mio(m: &Mensaje) -> bool {
    !con_la_ia::es_del_asistente(m)
}

/// El tamano en el chat de una foto (logico).
/// Lo que mide un sticker en el chat, sin burbuja.
fn tamano_sticker(cx: &mut Contexto, p: &Pintor, f: &std::path::Path) -> (f32, f32) {
    let (w, h) = cx
        .miniaturas
        .de(p.motor(), f, 360)
        .map(|m| m.tamano())
        .unwrap_or((176, 176));
    crate::stickers::tamano(w, h)
}

fn tamano_foto(cx: &mut Contexto, p: &Pintor, f: &std::path::Path) -> (f32, f32) {
    let (w, h) = cx
        .miniaturas
        .de(p.motor(), f, 720)
        .map(|m| m.tamano())
        .unwrap_or((320, 200));
    let escala = (LADO_FOTO / w as f32).min(LADO_FOTO / h as f32);
    (
        (w as f32 * escala).max(140.0),
        (h as f32 * escala).max(90.0),
    )
}

/// Lo que se lee de un mensaje de texto.
fn cuerpo(m: &Mensaje) -> String {
    match m.clase {
        Some(Clase::Voz) => m
            .transcripcion
            .clone()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| "Nota de voz".into()),
        _ => {
            let t = m.resumen();
            if t.trim().is_empty() {
                if m.nombre.is_empty() {
                    "(vacío)".into()
                } else {
                    m.nombre.clone()
                }
            } else {
                t
            }
        }
    }
}

/// Los mensajes que van con su circulo (archivo, nota de voz...).
fn adjunto(m: &Mensaje) -> Option<&'static Icono> {
    match m.clase {
        Some(Clase::Voz) => Some(&material::MIC),
        Some(Clase::Archivo) => Some(&material::DESCRIPTION),
        Some(Clase::Pagina) => Some(&material::MENU_BOOK),
        Some(Clase::Proyecto) => Some(&material::FOLDER),
        Some(Clase::MiniApp) => Some(&material::CHECKLIST),
        _ => None,
    }
}

fn titulo_adjunto(m: &Mensaje) -> String {
    match m.clase {
        Some(Clase::Voz) => {
            let s = m.duracion_ms / 1000;
            format!("Nota de voz · {}:{:02}", s / 60, s % 60)
        }
        _ if !m.nombre.is_empty() => m.nombre.clone(),
        _ => "Archivo".into(),
    }
}

fn detalle(m: &Mensaje) -> String {
    match m.clase {
        Some(Clase::Voz) => m
            .transcripcion
            .clone()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or_else(|| "Sin transcribir".into()),
        _ => {
            let kb = m.bytes as f64 / 1024.0;
            let peso = if m.bytes <= 0 {
                String::new()
            } else if kb >= 1024.0 {
                format!("{:.1} MB", kb / 1024.0)
            } else {
                format!("{kb:.0} KB")
            };
            let tipo = std::path::Path::new(&m.nombre)
                .extension()
                .map(|e| e.to_string_lossy().to_uppercase())
                .unwrap_or_default();
            match (tipo.is_empty(), peso.is_empty()) {
                (false, false) => format!("{tipo} · {peso}"),
                (false, true) => tipo,
                (true, false) => peso,
                (true, true) => "Archivo".into(),
            }
        }
    }
}

impl Pantalla for Principal {
    fn nombre(&self) -> &'static str {
        "chats"
    }

    fn fondo(&self) -> u32 {
        let c = self.c.lista;
        ((c.r * 255.0) as u32) << 16 | ((c.g * 255.0) as u32) << 8 | (c.b * 255.0) as u32
    }

    fn refrescar(&mut self) {
        self.c = con_color_del_tema(if self.oscuro { OSCURO } else { CLARO }, &self.raiz);
        self.lienzos.borrow_mut().clear();
        self.chats = chat::proyectos(&self.raiz);
        self.cuantos_archivados = almacen_arc::cuantos(&self.raiz);
        if self.archivo.is_some() {
            let id = self
                .visto
                .and_then(|k| self.archivo.as_ref().and_then(|v| v.get(k)))
                .map(|a| a.chat.id.clone());
            let v = almacen_arc::lista(&self.raiz);
            self.visto = id.and_then(|id| v.iter().position(|a| a.chat.id == id));
            if self.visto.is_none() {
                self.lineas.clear();
            }
            self.archivo = Some(v);
        }
        let sigue = self
            .elegido
            .as_ref()
            .is_some_and(|id| self.chats.iter().any(|f| &f.id == id));
        if sigue {
            let id = self.elegido.clone().unwrap_or_default();
            self.mensajes = self.leer(&id);
        } else if let Some(f) = self.chats.first() {
            let id = f.id.clone();
            self.abrir(&id);
        }
    }

    fn marco_propio(&self) -> bool {
        true
    }

    fn pintar(&mut self, p: &Pintor, cx: &mut Contexto, ancho: f32, alto: f32) {
        self.zonas.limpiar();
        p.limpiar(self.c.lista);
        self.pintar_titulo(p, ancho);
        // Lo de debajo de la barra, con su origen arriba a la izquierda: las
        // zonas se apuntan ahi y el raton se corre lo mismo.
        let alto = (alto - BARRA).max(0.0);
        p.con_vista_encima(1.0, (0.0, BARRA), |p| {
            p.con_recorte(caja(0.0, 0.0, ancho, alto), |p| {
                self.pintar_debajo(p, cx, ancho, alto);
            });
        });
    }

    fn raton(&mut self, x: f32, y: f32) -> Respuesta {
        let en_barra = self.raton_en_barra(x, y);
        let z = if y < BARRA {
            None
        } else {
            self.zonas.en(x, y - BARRA)
        };
        // Mesa solo pide repintar si con el raton cambia algo de lo pintado.
        let en_mesa = self.marco.parte == Parte::Mesa
            && !matches!(
                self.mesa_evento(mesa::Entrada::Mover(punto(x, y - BARRA))),
                mesa::Respuesta::NoEsMio | mesa::Respuesta::Igual
            );
        if z != self.encima || en_barra || en_mesa {
            self.encima = z;
            return Respuesta::Repintar;
        }
        Respuesta::Nada
    }

    fn latido(&self) -> bool {
        // La rayita de un campo de Mesa parpadea un rato.
        self.marco.parte == Parte::Mesa
            && (self
                .mesa
                .ms_hasta_parpadeo(std::time::Instant::now())
                .is_some()
                || self.mesa.ocupada()
                || self.mesa_dialogo.is_some())
    }

    fn soltar(&mut self, x: f32, y: f32) -> Respuesta {
        if self.marco.parte == Parte::Mesa {
            let r = self.mesa_evento(mesa::Entrada::Soltar(punto(x, y - BARRA)));
            return self.tras_mesa(r);
        }
        Respuesta::Nada
    }

    fn fuera(&mut self) -> Respuesta {
        self.encima = None;
        self.marco.sobre = None;
        Respuesta::Repintar
    }

    fn pulsar(&mut self, x: f32, y: f32, derecho: bool) -> Respuesta {
        self.aviso = None;
        if y < BARRA {
            self.menu = None;
            self.menu_mas = false;
            return self.pulsar_barra(x, y, derecho);
        }
        let y = y - BARRA;
        let z = self.zonas.en(x, y);
        if self.marco.parte == Parte::Mesa && !matches!(z, Some(Z::Barra(_))) {
            let r = self.mesa_evento(if derecho {
                mesa::Entrada::PulsarDerecho(punto(x, y))
            } else {
                mesa::Entrada::Pulsar(punto(x, y))
            });
            return self.tras_mesa(r);
        }
        if self.menu_mas {
            // Con el menu del «⋮» abierto, el clic es para el (o lo cierra).
            self.menu_mas = false;
            return match z {
                Some(Z::MasOpcion(k)) if !derecho => self.opcion_mas(k),
                _ => Respuesta::Repintar,
            };
        }
        // La coleccion de stickers se cierra al pulsar fuera de ella.
        if self.panel_stickers.is_some()
            && !matches!(
                z,
                Some(Z::BotonStickers | Z::Sticker(_) | Z::QuitarSticker(_))
            )
        {
            self.panel_stickers = None;
        }
        if let Some(abierto) = self.menu_mensaje {
            self.menu_mensaje = None;
            let recordar = std::mem::take(&mut self.menu_recordar);
            return match z {
                // «Recordar» no cierra el menu: pasa a sus paradas.
                Some(Z::MenuMensaje(OpcionMensaje::Recordar)) if !derecho && !recordar => {
                    self.menu_mensaje = Some(abierto);
                    self.menu_recordar = true;
                    Respuesta::Repintar
                }
                Some(Z::MenuMensaje(o)) if !derecho => self.opcion_de_mensaje(abierto.0, o),
                _ => Respuesta::Repintar,
            };
        }
        if self.menu.is_some() {
            // Con el menu abierto, el clic es para el menu (o lo cierra).
            let i = self.menu.map(|m| m.0).unwrap_or_default();
            return match z {
                Some(Z::MenuArchivar) if !derecho && self.por_que_no(i).is_none() => {
                    self.archivar(i)
                }
                Some(Z::MenuArchivar) => Respuesta::Nada,
                Some(Z::MenuArchivados) if !derecho => self.ver_archivados(),
                _ => {
                    self.menu = None;
                    Respuesta::Repintar
                }
            };
        }
        if derecho {
            return match z {
                Some(Z::Chat(i)) => {
                    self.menu = Some((i, x, y));
                    Respuesta::Repintar
                }
                Some(Z::Mensaje(i) | Z::Foto(i)) if i < self.mensajes.len() => {
                    self.menu_mensaje = Some((i, x, y));
                    Respuesta::Repintar
                }
                _ => Respuesta::Nada,
            };
        }
        match z {
            Some(Z::Buscar) => {
                self.foco = Foco::Buscar;
                Respuesta::Repintar
            }
            Some(Z::Mas) => {
                self.menu_mas = true;
                Respuesta::Repintar
            }
            Some(Z::MasOpcion(_)) => Respuesta::Nada,
            Some(Z::Funcion(i)) => {
                self.marco.elegida = Some(i);
                self.abrir_mosaico(i)
            }
            Some(Z::Archivados) => self.ver_archivados(),
            Some(Z::Volver) => self.salir_de_archivados(),
            Some(Z::Archivado(k)) => self.ver_archivado(k),
            Some(Z::Desarchivar) => self.desarchivar(),
            Some(Z::MenuArchivar | Z::MenuArchivados | Z::MenuMensaje(_)) => Respuesta::Nada,
            Some(Z::Barra(celda)) => match celda.orden() {
                Some(o) => Respuesta::Hacer(o),
                None if self.marco.parte != Parte::Chat => self.cambiar_a(Parte::Chat),
                None if self.archivo.is_some() => self.salir_de_archivados(),
                None => {
                    self.desplazada_lista = 0.0;
                    Respuesta::Repintar
                }
            },
            Some(Z::Nuevo) => {
                self.foco = Foco::Nuevo;
                self.desplazada_lista = 0.0;
                Respuesta::Repintar
            }
            Some(Z::Chat(i)) => {
                let id = self.chats[i].id.clone();
                self.abrir(&id);
                Respuesta::Repintar
            }
            Some(Z::BuscarEnChat) => {
                if self.buscando_en_chat {
                    self.cerrar_busqueda();
                    self.foco = Foco::Escribir;
                } else {
                    self.buscando_en_chat = true;
                    self.en_chat.clear();
                    self.foco = Foco::BuscarEnChat;
                }
                Respuesta::Repintar
            }
            Some(Z::BuscarAnterior) => {
                self.buscar_mover(-1);
                Respuesta::Repintar
            }
            Some(Z::BuscarSiguiente) => {
                self.buscar_mover(1);
                Respuesta::Repintar
            }
            Some(Z::BotonStickers) => {
                self.panel_stickers = match self.panel_stickers {
                    Some(_) => None,
                    None => Some(crate::stickers::coleccion(&self.raiz)),
                };
                Respuesta::Repintar
            }
            Some(Z::Sticker(k)) => {
                let s = self
                    .panel_stickers
                    .take()
                    .and_then(|v| v.into_iter().nth(k));
                let (Some(chat_id), Some(s)) = (self.elegido.clone(), s) else {
                    return Respuesta::Repintar;
                };
                let antes = self.antes_de_mandar(&chat_id);
                match crate::stickers::mandar(&self.raiz, &chat_id, &s) {
                    Ok(()) => {
                        self.tras_mandar(&chat_id, antes);
                        self.refrescar();
                        self.desde_abajo = 0.0;
                        Respuesta::Repintar
                    }
                    Err(e) => Respuesta::Avisar("No se pudo mandar".into(), e.to_string()),
                }
            }
            Some(Z::QuitarSticker(k)) => {
                if let Some(v) = self.panel_stickers.as_mut()
                    && k < v.len()
                {
                    let s = v.remove(k);
                    crate::stickers::quitar(&self.raiz, &s.nombre);
                }
                Respuesta::Repintar
            }
            Some(Z::QuitarEspera(k)) => {
                if let Some(id) = self.elegido.clone()
                    && let Some(p) = crate::espera::de(&self.raiz, &id).get(k)
                    && let Err(e) = crate::espera::quitar(&self.raiz, &id, &p.id)
                {
                    return Respuesta::Avisar("No se pudo quitar".into(), e.to_string());
                }
                Respuesta::Repintar
            }
            Some(Z::BuscarLista) => {
                self.buscar_alternar_lista();
                Respuesta::Repintar
            }
            Some(Z::Mensaje(i) | Z::Foto(i)) if self.en_lista() && i < self.mensajes.len() => {
                self.a_su_sitio(i);
                Respuesta::Repintar
            }
            Some(Z::Escribir) => {
                self.foco = Foco::Escribir;
                Respuesta::Repintar
            }
            Some(Z::Enviar) => self.enviar(),
            Some(Z::Adjuntar) => self.adjuntar(),
            Some(Z::Tareas) => {
                Respuesta::Hacer(Orden::Funcion(pindesk_ui::funciones::Funcion::Tareas))
            }
            Some(Z::Lado) => {
                self.cambiar_de_lado(!self.lado_ia);
                Respuesta::Repintar
            }
            Some(Z::Dictar) => {
                if crate::voz::dictado::en_marcha() {
                    crate::voz::dictado::parar();
                    return Respuesta::Repintar;
                }
                self.foco = Foco::Escribir;
                match crate::voz::dictado::empezar() {
                    Ok(()) => Respuesta::Repintar,
                    // Sin bajar: a Voz y dictado, donde se baja.
                    Err(_) if !crate::voz::dictado::listo() => Respuesta::Hacer(Orden::AbrirVoz),
                    Err(e) => Respuesta::Avisar("Dictar".into(), e),
                }
            }
            Some(Z::Foto(i)) if self.mensajes.get(i).is_some_and(chat::es_lista_de_tareas) => {
                Respuesta::Hacer(Orden::Funcion(pindesk_ui::funciones::Funcion::Tareas))
            }
            Some(Z::Foto(i)) if self.mensajes.get(i).is_some_and(chat::es_lienzo) => {
                match (self.elegido.clone(), self.mensajes[i].referencia.clone()) {
                    (Some(p), Some(r)) => Respuesta::Hacer(Orden::AbrirLienzo(p, r)),
                    _ => Respuesta::Nada,
                }
            }
            Some(Z::Foto(i)) => match self.mensajes.get(i).and_then(|m| self.foto_de(m)) {
                Some(f) => Respuesta::Hacer(Orden::Pinear(f)),
                None => Respuesta::Nada,
            },
            Some(Z::Mensaje(i)) => {
                // Un archivo se abre con su programa, como en el gestor de
                // archivos.
                let m = self.mensajes.get(i);
                match m
                    .filter(|m| adjunto(m).is_some())
                    .and_then(|m| chat::fichero(&self.raiz, self.elegido.as_deref()?, m))
                {
                    Some(f) => Respuesta::AbrirFuera(f),
                    None => Respuesta::Nada,
                }
            }
            None => Respuesta::Nada,
        }
    }

    fn abrir_base(&mut self, chat: &str, codigo: Option<&str>) -> bool {
        if !mesa::es_de_la_mesa(chat) {
            return false;
        }
        if self.marco.parte != Parte::Mesa {
            self.cambiar_a(Parte::Mesa);
        }
        self.mesa.abrir_pedida(chat, codigo, &self.textos);
        true
    }

    fn a_una_base(&mut self, rutas: Vec<PathBuf>) -> bool {
        if self.marco.parte != Parte::Mesa {
            self.cambiar_a(Parte::Mesa);
        }
        self.mesa.de_fuera(rutas, None);
        true
    }

    fn rueda_lado(&mut self, pasos: f32) -> Respuesta {
        if self.marco.parte != Parte::Mesa {
            return Respuesta::Nada;
        }
        let l = self.mesa_raton;
        let r = self.mesa_evento(mesa::Entrada::RuedaLado((pasos * 120.0) as i32, l));
        self.tras_mesa(r)
    }

    fn rueda(&mut self, pasos: f32) -> Respuesta {
        if self.marco.parte == Parte::Mesa {
            let l = self.mesa_raton;
            let r = self.mesa_evento(mesa::Entrada::Rueda((pasos * 120.0) as i32, l));
            return self.tras_mesa(r);
        }
        if self.encima.is_some_and(|z| {
            matches!(
                z,
                Z::Chat(_) | Z::Archivado(_) | Z::Archivados | Z::Barra(_) | Z::Nuevo
            )
        }) {
            let max = (self.alto_lista - (self.alto_ventana - ARRIBA_LISTA)).max(0.0);
            let nuevo = (self.desplazada_lista - pasos * 60.0).clamp(0.0, max);
            if nuevo != self.desplazada_lista {
                self.desplazada_lista = nuevo;
                return Respuesta::Repintar;
            }
            return Respuesta::Nada;
        }
        self.desplazar_chat(pasos * 60.0)
    }

    fn tecla(&mut self, t: Tecla, ctrl: bool) -> Respuesta {
        let pagina = (self.alto_vista - 60.0).max(60.0);
        self.aviso = None;
        if t == Tecla::Esc && self.panel_stickers.take().is_some() {
            return Respuesta::Repintar;
        }
        if t == Tecla::Esc && (self.menu.is_some() || self.menu_mas || self.menu_mensaje.is_some())
        {
            self.menu_mensaje = None;
            self.menu_recordar = false;
            self.menu = None;
            self.menu_mas = false;
            return Respuesta::Repintar;
        }
        if self.marco.parte == Parte::Funciones
            && !ctrl
            && let Some(r) = self.tecla_en_funciones(&t)
        {
            return r;
        }
        if self.marco.parte == Parte::Mesa {
            let r = self.tecla_en_mesa(&t, ctrl);
            if r != mesa::Respuesta::NoEsMio {
                return self.tras_mesa(r);
            }
            return match t {
                Tecla::Esc => self.cambiar_a(Parte::Chat),
                Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("w") => Respuesta::Cerrar,
                _ => Respuesta::Nada,
            };
        }
        if self.archivo.is_some() {
            // En los archivados no se escribe: solo moverse y volver.
            return match t {
                Tecla::Esc => self.salir_de_archivados(),
                Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("w") => Respuesta::Cerrar,
                Tecla::Arriba | Tecla::Abajo => {
                    let n = self.archivo.as_ref().map_or(0, Vec::len);
                    if n == 0 {
                        return Respuesta::Nada;
                    }
                    let k = match (self.visto, t == Tecla::Arriba) {
                        (None, _) => 0,
                        (Some(k), true) => k.saturating_sub(1),
                        (Some(k), false) => (k + 1).min(n - 1),
                    };
                    self.ver_archivado(k)
                }
                Tecla::RePag => self.desplazar_chat(pagina),
                Tecla::AvPag => self.desplazar_chat(-pagina),
                _ => Respuesta::Nada,
            };
        }
        if ctrl {
            return match t {
                Tecla::Texto(s) if s == "F" => {
                    self.buscando_en_chat = true;
                    self.foco = Foco::BuscarEnChat;
                    Respuesta::Repintar
                }
                Tecla::Texto(s) if s == "f" => {
                    self.foco = Foco::Buscar;
                    Respuesta::Repintar
                }
                Tecla::Texto(s) if s.eq_ignore_ascii_case("n") => {
                    self.foco = Foco::Nuevo;
                    Respuesta::Repintar
                }
                Tecla::Texto(s) if s.eq_ignore_ascii_case("o") => self.adjuntar(),
                Tecla::Texto(s) if s.eq_ignore_ascii_case("w") => Respuesta::Cerrar,
                Tecla::Texto(s) if s.eq_ignore_ascii_case("v") => match &self.elegido {
                    Some(id) => Respuesta::PegarEnChat(id.clone()),
                    None => Respuesta::Nada,
                },
                Tecla::Arriba => self.mover_eleccion(-1),
                Tecla::Abajo => self.mover_eleccion(1),
                Tecla::Inicio => self.desplazar_chat(f32::MAX),
                Tecla::Fin => self.desplazar_chat(f32::MIN),
                _ => Respuesta::Nada,
            };
        }
        let texto = match self.foco {
            Foco::Escribir => &mut self.escrito,
            Foco::Buscar => &mut self.buscado,
            Foco::Nuevo => &mut self.nuevo,
            Foco::BuscarEnChat => &mut self.en_chat,
        };
        match t {
            Tecla::Texto(s) => {
                texto.push_str(&s);
                match self.foco {
                    Foco::Buscar => self.desplazada_lista = 0.0,
                    // La lista vuelve a su final; la conversacion no se
                    // mueve hasta saber a que resultado ir.
                    Foco::BuscarEnChat if self.en_lista() => self.desde_abajo = 0.0,
                    _ => {}
                }
                Respuesta::Repintar
            }
            Tecla::Borrar => {
                texto.pop();
                Respuesta::Repintar
            }
            Tecla::Intro => match self.foco {
                Foco::Escribir => self.enviar(),
                Foco::Nuevo => self.crear(),
                Foco::BuscarEnChat => {
                    self.buscar_mover(if mesa::mayus_ahora() { 1 } else { -1 });
                    Respuesta::Repintar
                }
                Foco::Buscar => {
                    if let Some(&i) = self.visibles().first() {
                        let id = self.chats[i].id.clone();
                        self.abrir(&id);
                    }
                    Respuesta::Repintar
                }
            },
            Tecla::Esc => {
                match self.foco {
                    Foco::Buscar => self.buscado.clear(),
                    Foco::Nuevo => self.nuevo.clear(),
                    Foco::BuscarEnChat => self.cerrar_busqueda(),
                    Foco::Escribir if !self.escrito.is_empty() => self.escrito.clear(),
                    Foco::Escribir if self.buscando_en_chat => self.cerrar_busqueda(),
                    Foco::Escribir => {}
                }
                self.foco = Foco::Escribir;
                Respuesta::Repintar
            }
            Tecla::Arriba if self.foco == Foco::BuscarEnChat && self.filtrando() => {
                self.buscar_mover(-1);
                Respuesta::Repintar
            }
            Tecla::Abajo if self.foco == Foco::BuscarEnChat && self.filtrando() => {
                self.buscar_mover(1);
                Respuesta::Repintar
            }
            Tecla::Arriba if self.escrito.is_empty() || self.foco != Foco::Escribir => {
                self.mover_eleccion(-1)
            }
            Tecla::Abajo if self.escrito.is_empty() || self.foco != Foco::Escribir => {
                self.mover_eleccion(1)
            }
            Tecla::RePag => self.desplazar_chat(pagina),
            Tecla::AvPag => self.desplazar_chat(-pagina),
            _ => Respuesta::Nada,
        }
    }

    fn soltado(&mut self, ruta: PathBuf) -> Respuesta {
        // Soltado sobre la Mesa: a la fila de debajo, importado o fila nueva.
        if self.marco.parte == Parte::Mesa {
            let donde = Some(self.mesa_raton);
            return if self.mesa.soltar_ficheros(&[ruta], donde, &self.textos) {
                Respuesta::Repintar
            } else {
                Respuesta::Nada
            };
        }
        let Some(id) = self.elegido.clone() else {
            return Respuesta::Nada;
        };
        // Soltado en el chat: espera en la caja hasta «Enviar».
        match crate::espera::dejar(&self.raiz, &id, &ruta) {
            Ok(true) => Respuesta::Repintar,
            Ok(false) => Respuesta::Avisar(
                "La caja está llena".into(),
                "Envía lo que espera antes de añadir más.".into(),
            ),
            Err(e) => Respuesta::Avisar("No se pudo añadir".into(), e.to_string()),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_anillo_cuenta_las_tareas_de_las_listas() {
        let m = |tareas: bool, texto: &str| Mensaje {
            miniapp: tareas.then(|| "tareas".into()),
            texto: texto.into(),
            ..Mensaje::default()
        };
        let v = [
            m(true, "- [ ] una\n- [x] dos"),
            m(false, "- [ ] esto es una nota"),
            m(true, "- [x] tres"),
        ];
        assert_eq!(cuenta_de_tareas(&v), Some((1, 3)));
        assert_eq!(cuenta_de_tareas(&v[1..2]), None);
        let p = paradas_del_velo(Color::BLANCO);
        assert!(p.first().unwrap().1.a > 0.9 && p.last().unwrap().1.a == 0.0);
    }

    #[test]
    fn crear_escribir_buscar_y_cambiar_de_chat() {
        let raiz = std::env::temp_dir().join(format!("pindesk-principal-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        let mut v = Principal::nueva(raiz.clone(), false);
        // Al abrir, «Mensajes guardados» esta y se abre.
        assert_eq!(v.chats.len(), 1);
        assert!(v.elegido.is_some());
        v.tecla(Tecla::Texto("n".into()), true);
        for c in "Obra".chars() {
            v.tecla(Tecla::Texto(c.to_string()), false);
        }
        v.tecla(Tecla::Intro, false);
        assert_eq!(v.ficha().unwrap().nombre, "Obra");
        for t in ["hola", "adiós"] {
            for c in t.chars() {
                v.tecla(Tecla::Texto(c.to_string()), false);
            }
            v.tecla(Tecla::Intro, false);
        }
        assert_eq!(v.mensajes.len(), 2);
        assert_eq!(v.mensajes[0].texto, "hola");
        assert!(v.escrito.is_empty());
        // Buscar dentro del chat, sin acentos.
        v.tecla(Tecla::Texto("F".into()), true);
        for c in "adios".chars() {
            v.tecla(Tecla::Texto(c.to_string()), false);
        }
        // La conversacion se queda entera y se va por el resultado; «Ver en
        // lista» deja solo los que casan.
        assert_eq!(v.hallados(), vec![1]);
        assert_eq!(v.a_la_vista().len(), 2);
        v.buscar_al_dia();
        assert_eq!(
            v.id_del_hallado().as_deref(),
            Some(v.mensajes[1].id.as_str())
        );
        v.buscar_alternar_lista();
        assert_eq!(v.a_la_vista(), vec![1]);
        v.tecla(Tecla::Esc, false);
        assert_eq!(v.a_la_vista().len(), 2);
        assert!(v.hallados().is_empty());
        assert!(matches!(
            v.tecla(Tecla::Texto("o".into()), true),
            Respuesta::ElegirArchivo(_)
        ));
        assert_eq!(v.tecla(Tecla::Texto("w".into()), true), Respuesta::Cerrar);
        v.tecla(Tecla::Arriba, true);
        assert!(v.ficha().unwrap().es_guardados());
        std::fs::remove_dir_all(&raiz).ok();
    }

    #[test]
    fn archivar_ver_en_solo_lectura_y_desarchivar() {
        let raiz = std::env::temp_dir().join(format!("pindesk-archivar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let mut v = Principal::nueva(raiz.clone(), false);
        let obra = chat::crear(&raiz, "Obra").unwrap();
        chat::escribir(&raiz, &obra, "la grieta del muro").unwrap();
        v.refrescar();
        let i = v.chats.iter().position(|f| f.id == obra).unwrap();
        let g = v.chats.iter().position(|f| f.es_guardados()).unwrap();
        // «Mensajes guardados» no se archiva, y el menu lo dice.
        assert!(v.por_que_no(g).is_some());
        assert_eq!(v.por_que_no(i), None);
        v.archivar(i);
        assert!(v.chats.iter().all(|f| f.id != obra));
        assert_eq!(v.cuantos_archivados, 1);
        assert!(v.aviso.as_deref().unwrap().contains("archivado"));
        // La fila del pie lleva a los archivados; se ve en solo lectura.
        v.ver_archivados();
        assert_eq!(v.archivo.as_ref().unwrap().len(), 1);
        v.ver_archivado(0);
        assert_eq!(v.lineas.len(), 1);
        assert_eq!(v.lineas[0].texto, "la grieta del muro");
        // En los archivados no se escribe, y Esc vuelve.
        assert_eq!(v.tecla(Tecla::Texto("x".into()), false), Respuesta::Nada);
        v.desarchivar();
        assert!(v.archivo.is_none());
        assert_eq!(v.cuantos_archivados, 0);
        assert_eq!(v.elegido.as_deref(), Some(obra.as_str()));
        assert_eq!(chat::mensajes(&raiz, &obra).len(), 1);
        std::fs::remove_dir_all(&raiz).ok();
    }

    #[test]
    fn lo_de_la_ia_va_a_la_izquierda() {
        let mut m = Mensaje::default();
        assert!(es_mio(&m));
        m.aparato = Some("IA".into());
        assert!(!es_mio(&m));
        assert_eq!(ancho_lista(1100.0), 392.0);
        assert!(ancho_lista(700.0) < 392.0);
    }
}
