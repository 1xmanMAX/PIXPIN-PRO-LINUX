//! **La captura v2** (maquetas `Captura2-elegir` y `Captura2-despues`).
//!
//! Lo que el overlay de siempre (`overlay.rs`) gana con el rediseno:
//!
//! - **Al elegir**: la barra de abajo con cinco modos y su letra (Zona Z,
//!   Ventana V, Con scroll S, Grabar GIF G, Pin en vivo L), la ventana bajo
//!   el raton resaltada con su nombre, la fila de los gestos con Alt y la
//!   lupa con el codigo de color (C lo copia, Mayus cambia HEX/RGB). La
//!   seleccion es siempre libre (7-dic-2026, el dueno quito la pantalla
//!   completa, el texto, las medidas, las proporciones y «Repetir»: siguen
//!   sus letras P, T y R, y Ctrl+A).
//! - **Despues de elegir**: la barra de acciones bajo la zona, con el estilo
//!   de la barra universal: Copiar (Enter), Pinear (Ctrl P), Guardar
//!   (Ctrl S) y la X (Esc); Al chat (Ctrl M), PixAgent (Ctrl G) y el texto
//!   por OCR (Ctrl T) siguen con su atajo. Y encima de la zona, sin abrir
//!   otra ventana, **la barra universal del lienzo** con su panel de
//!   propiedades (`anotar`, anfitrion `Captura`).
//!
//! Aqui viven el estado de la sesion y lo que decide cada tecla; donde cae
//! cada cosa esta en `disposicion` (puro y probado), el dibujo en `pintar`,
//! lo anotado en `anotar` y el envio al chat en `al_chat`.

pub mod a_la_clase;
pub mod al_chat;
pub mod anotar;
pub mod disposicion;
#[cfg(test)]
mod muestras;
pub mod pintar;

use pindesk_geom::{Punto, Rect};
use pindesk_shell::ventanas_visibles::VentanaVisible;
use pindesk_store::Catalogo;
use pindesk_ui::FormatoColorLupa;

use crate::overlay::ModoConfirmacion;
use anotar::Anotacion;
use disposicion::{Modo, filtrar};

/// Los rotulos, ya traducidos: el overlay no conoce el catalogo.
#[derive(Debug, Clone, Default)]
pub struct Textos {
    pub modos: [String; 7],
    pub sin_abrir: String,
    pub gestos: [(String, String); 4],
    pub salir: String,
    pub pista_ventana: String,
    pub pista_zona: String,
    pub copiar_color: String,
    pub cambiar_formato: String,
    /// En el orden de `Accion::TODAS`.
    pub acciones: [String; 7],
    pub buscar_proyecto: String,
    pub recientes: String,
    pub el_ultimo: String,
    pub comentario: String,
    pub enviar: String,
    pub sin_proyectos: String,
}

impl Textos {
    pub fn de(t: &Catalogo) -> Textos {
        let s = |k: &str| t.t(k);
        Textos {
            modos: [
                s("captura2-zona"),
                s("captura2-ventana"),
                s("captura2-pantalla"),
                s("captura2-scroll"),
                s("captura2-gif"),
                s("captura2-pin-vivo"),
                s("captura2-texto"),
            ],
            sin_abrir: s("captura2-sin-abrir"),
            gestos: [
                (s("captura2-arrastrar-izq"), s("captura2-gesto-copiar")),
                (s("captura2-arrastrar-der"), s("captura2-gesto-pinear")),
                (s("captura2-arrastrar-centro"), s("captura2-gesto-pin-vivo")),
                (s("captura2-doble-centro"), s("captura2-gesto-anotar")),
            ],
            salir: s("captura2-salir"),
            pista_ventana: s("captura2-pista-ventana"),
            pista_zona: s("captura2-pista-zona"),
            copiar_color: s("captura2-copiar-color"),
            cambiar_formato: s("captura2-cambiar-formato"),
            acciones: [
                s("captura2-copiar"),
                s("captura2-pinear"),
                s("captura2-al-chat"),
                s("captura2-pixagent"),
                s("captura2-ocr"),
                s("captura2-guardar"),
                s("captura2-descartar"),
            ],
            buscar_proyecto: s("captura2-buscar-proyecto"),
            recientes: s("captura2-recientes"),
            el_ultimo: s("captura2-el-ultimo"),
            comentario: s("captura2-comentario"),
            enviar: s("captura2-enviar"),
            sin_proyectos: s("captura2-sin-proyectos"),
        }
    }

    pub fn modo(&self, m: Modo) -> &str {
        let i = Modo::TODOS.iter().position(|x| *x == m).unwrap_or(0);
        &self.modos[i]
    }

    pub fn accion(&self, a: disposicion::Accion) -> &str {
        let i = disposicion::Accion::TODAS
            .iter()
            .position(|x| *x == a)
            .unwrap_or(0);
        &self.acciones[i]
    }
}

/// Lo que el ejecutable sabe y el overlay no.
#[derive(Debug, Clone, Default)]
pub struct Contexto {
    pub textos: Textos,
    /// La ultima zona capturada en esta sesion de la app, para «Repetir».
    pub ultima_region: Option<Rect>,
    /// La carpeta de datos, para leer los proyectos de «Al chat» cuando se
    /// abre el selector (no antes: abrir la captura no lee nada de disco).
    pub raiz: Option<std::path::PathBuf>,
    /// El codigo de este equipo, por si hay que crear «Mensajes guardados».
    pub aparato: String,
    /// Si el gancho de los gestos con Alt esta puesto: sin el, la fila de
    /// pistas mentiria.
    pub gestos: bool,
    /// Si la barra de despues lleva «PixAgent» (su integracion encendida y
    /// el asistente en el catalogo, `integraciones::pixagent`).
    pub pixagent: bool,
    /// Con una clase grabandose (aqui o en el movil): los rotulos de la
    /// chapa de la barra de acciones, encendida y apagada
    /// ([`a_la_clase`]).
    pub clase: Option<(String, String)>,
}

/// El selector de proyecto abierto.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EstadoSelector {
    pub busqueda: String,
    pub comentario: String,
    /// La fila elegida (con las flechas o el raton), entre las filtradas.
    pub elegida: usize,
    /// Si se escribe en el comentario (si no, en la busqueda).
    pub en_comentario: bool,
}

impl EstadoSelector {
    /// Los proyectos que se ven ahora, como mucho `FILAS_SELECTOR`.
    pub fn visibles<'a>(&self, proyectos: &'a [(String, String)]) -> Vec<&'a (String, String)> {
        let mut v = filtrar(proyectos, &self.busqueda);
        v.truncate(disposicion::FILAS_SELECTOR);
        v
    }

    /// El id del proyecto al que iria la captura ahora.
    pub fn destino(&self, proyectos: &[(String, String)]) -> Option<String> {
        let v = self.visibles(proyectos);
        v.get(self.elegida.min(v.len().saturating_sub(1)))
            .map(|(id, _)| id.clone())
    }

    pub fn escribir(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        if self.en_comentario {
            if self.comentario.chars().count() < 500 {
                self.comentario.push(c);
            }
        } else if self.busqueda.chars().count() < 60 {
            self.busqueda.push(c);
            self.elegida = 0;
        }
    }

    pub fn borrar(&mut self) {
        if self.en_comentario {
            self.comentario.pop();
        } else {
            self.busqueda.pop();
            self.elegida = 0;
        }
    }

    pub fn mover(&mut self, delta: i32, cuantas: usize) {
        if cuantas == 0 {
            self.elegida = 0;
            return;
        }
        let n = cuantas as i32;
        self.elegida = (self.elegida as i32 + delta).rem_euclid(n) as usize;
    }
}

/// Todo lo de la captura v2 que dura lo que dura un overlay.
pub struct Sesion {
    pub contexto: Contexto,
    pub modo: Modo,
    /// Con que se abrio el overlay: es lo que hacen Zona, Ventana y
    /// Pantalla al confirmar (preguntar, copiar directo o pinear).
    pub base: ModoConfirmacion,
    /// Si se ensena lo nuevo. No con un gesto (soltar ya confirma) ni con el
    /// cuentagotas (no hay zona que elegir).
    pub activa: bool,
    pub ventanas: Vec<VentanaVisible>,
    pub formato: FormatoColorLupa,
    /// Mayus se pulso sola (sin otra tecla en medio): al soltarla cambia el
    /// formato del color.
    pub mayus_sola: bool,
    /// Lo anotado con la barra universal. Nace al ver la zona lista y se
    /// rehace (con la misma herramienta y estilo) si la zona se mueve antes
    /// de dibujar nada.
    pub anotacion: Option<Anotacion>,
    pub selector: Option<EstadoSelector>,
    /// Los proyectos del selector, leidos al abrirlo por primera vez.
    pub proyectos: Vec<(String, String)>,
    /// El destino elegido en el selector, para cuando se cierre el overlay.
    pub al_chat: Option<(String, String)>,
    /// Un trazo de anotacion en curso.
    pub dibujando: bool,
    /// El ultimo pulsado cayo en un boton de lo nuevo: la soltada es suya.
    pub pulsado_ui: bool,
}

impl Sesion {
    pub fn nueva(
        contexto: Contexto,
        modo: ModoConfirmacion,
        gesto: bool,
        formato: FormatoColorLupa,
        ventanas: Vec<VentanaVisible>,
    ) -> Sesion {
        let (inicial, base) = match modo {
            ModoConfirmacion::Scroll => (Modo::Scroll, ModoConfirmacion::ConBarra),
            ModoConfirmacion::Gif => (Modo::Gif, ModoConfirmacion::ConBarra),
            ModoConfirmacion::PinEnVivo => (Modo::PinEnVivo, ModoConfirmacion::ConBarra),
            ModoConfirmacion::Texto => (Modo::Texto, ModoConfirmacion::ConBarra),
            otro => (Modo::Zona, otro),
        };
        Sesion {
            contexto,
            modo: inicial,
            base,
            activa: !gesto && modo != ModoConfirmacion::Cuentagotas,
            ventanas,
            formato,
            mayus_sola: false,
            anotacion: None,
            selector: None,
            proyectos: Vec::new(),
            al_chat: None,
            dibujando: false,
            pulsado_ui: false,
        }
    }

    /// Lo que hace confirmar con el modo de ahora.
    pub fn confirmacion(&self, abierto_con: ModoConfirmacion) -> ModoConfirmacion {
        if !self.activa {
            return abierto_con;
        }
        match self.modo {
            Modo::Zona | Modo::Ventana | Modo::Pantalla => self.base,
            Modo::Scroll => ModoConfirmacion::Scroll,
            Modo::Gif => ModoConfirmacion::Gif,
            Modo::PinEnVivo => ModoConfirmacion::PinEnVivo,
            Modo::Texto => ModoConfirmacion::Texto,
        }
    }

    /// Si lo resaltado sale de UI Automation (los controles) o de aqui.
    pub fn usa_uia(&self) -> bool {
        !self.activa || !matches!(self.modo, Modo::Ventana | Modo::Pantalla)
    }

    /// Hay algo dibujado: la zona ya no se mueve ni cambia de modo.
    pub fn anotada(&self) -> bool {
        self.anotacion.as_ref().is_some_and(|a| !a.vacia())
    }

    /// La anotacion lista para dibujar sobre `zona`. Si existia vacia y la
    /// zona se movio, se rehace en su sitio nuevo con la misma herramienta y
    /// el mismo estilo.
    pub fn anotacion_en(&mut self, zona: Rect, escala: u32) -> &mut Anotacion {
        let rehacer = match &self.anotacion {
            None => true,
            Some(a) => a.vacia() && a.zona() != zona,
        };
        if rehacer {
            let mut a = Anotacion::nueva(zona, escala);
            if let Some(vieja) = &self.anotacion {
                a.heredar(vieja);
            }
            self.anotacion = Some(a);
        }
        self.anotacion.as_mut().expect("recien puesta")
    }

    /// La herramienta puesta en la barra universal (la mano sin anotacion).
    pub fn herramienta(&self) -> pindesk_motor2d::gesto::Herramienta {
        self.anotacion
            .as_ref()
            .map_or(pindesk_motor2d::gesto::Herramienta::Mano, Anotacion::puesta)
    }

    /// La ventana de mas arriba bajo `p`.
    pub fn ventana_en(&self, p: Punto) -> Option<&VentanaVisible> {
        pindesk_shell::ventanas_visibles::ventana_en(&self.ventanas, p)
    }

    /// Abre el selector de proyecto, leyendo la lista la primera vez. Si
    /// no hay ningun proyecto, se crea «Mensajes guardados», que es donde
    /// van las cosas sin proyecto (como en el chat).
    pub fn abrir_selector(&mut self) {
        if self.proyectos.is_empty() {
            if let Some(raiz) = &self.contexto.raiz {
                self.proyectos = al_chat::proyectos(raiz);
                if self.proyectos.is_empty() {
                    let ahora = pindesk_shell::entorno::ahora_utc_ms();
                    match pindesk_proyecto::almacen::asegurar_guardados(
                        raiz,
                        ahora,
                        &self.contexto.aparato,
                    ) {
                        Ok(_) => self.proyectos = al_chat::proyectos(raiz),
                        Err(e) => tracing::warn!(?e, "no se pudo preparar Mensajes guardados"),
                    }
                }
            }
        }
        self.selector = Some(EstadoSelector::default());
    }

    /// Mayus cambia entre HEX y RGB (y HSL si era el configurado).
    pub fn cambiar_formato(&mut self) {
        self.formato = match self.formato {
            FormatoColorLupa::Hex => FormatoColorLupa::Rgb,
            FormatoColorLupa::Rgb => FormatoColorLupa::Hex,
            FormatoColorLupa::Hsl => FormatoColorLupa::Hex,
        };
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn proyectos() -> Vec<(String, String)> {
        vec![
            ("g".into(), "Mensajes guardados".into()),
            ("t".into(), "Tesis".into()),
            ("o".into(), "Obra Miraflores".into()),
        ]
    }

    #[test]
    fn el_modo_de_apertura_elige_el_modo_de_la_barra() {
        let s = Sesion::nueva(
            Contexto::default(),
            ModoConfirmacion::Gif,
            false,
            FormatoColorLupa::Hex,
            vec![],
        );
        assert_eq!(s.modo, Modo::Gif);
        assert_eq!(s.confirmacion(ModoConfirmacion::Gif), ModoConfirmacion::Gif);
        let mut z = Sesion::nueva(
            Contexto::default(),
            ModoConfirmacion::Pinear,
            false,
            FormatoColorLupa::Hex,
            vec![],
        );
        assert_eq!(z.modo, Modo::Zona);
        // Zona con el atajo de pinear sigue pinando; Texto cambia a OCR.
        assert_eq!(
            z.confirmacion(ModoConfirmacion::Pinear),
            ModoConfirmacion::Pinear
        );
        z.modo = Modo::Texto;
        assert_eq!(
            z.confirmacion(ModoConfirmacion::Pinear),
            ModoConfirmacion::Texto
        );
    }

    #[test]
    fn con_un_gesto_o_el_cuentagotas_no_hay_barra_nueva() {
        // Caso negativo: el gesto confirma al soltar y manda su modo.
        let g = Sesion::nueva(
            Contexto::default(),
            ModoConfirmacion::DirectoAlPortapapeles,
            true,
            FormatoColorLupa::Hex,
            vec![],
        );
        assert!(!g.activa);
        assert_eq!(
            g.confirmacion(ModoConfirmacion::DirectoAlPortapapeles),
            ModoConfirmacion::DirectoAlPortapapeles
        );
        let c = Sesion::nueva(
            Contexto::default(),
            ModoConfirmacion::Cuentagotas,
            false,
            FormatoColorLupa::Hex,
            vec![],
        );
        assert!(!c.activa);
    }

    #[test]
    fn el_selector_filtra_mueve_y_da_el_destino() {
        let p = proyectos();
        let mut s = EstadoSelector::default();
        assert_eq!(s.destino(&p).as_deref(), Some("g"));
        s.mover(1, 3);
        assert_eq!(s.destino(&p).as_deref(), Some("t"));
        s.mover(-2, 3);
        assert_eq!(s.destino(&p).as_deref(), Some("o"), "da la vuelta");
        for c in "obra".chars() {
            s.escribir(c);
        }
        assert_eq!(s.elegida, 0, "buscar vuelve a la primera");
        assert_eq!(s.destino(&p).as_deref(), Some("o"));
        s.en_comentario = true;
        s.escribir('x');
        s.escribir('\u{8}');
        assert_eq!(s.comentario, "x", "un caracter de control no se escribe");
        s.en_comentario = false;
        for _ in 0..4 {
            s.borrar();
        }
        s.escribir('z');
        s.escribir('z');
        // Caso negativo: nada casa, no hay destino.
        assert_eq!(s.destino(&p), None);
    }

    #[test]
    fn la_anotacion_vacia_sigue_a_la_zona_y_la_llena_no() {
        use pindesk_motor2d::gesto::Herramienta;
        use pindesk_shell::overlay::EventoOverlay;
        let mut s = Sesion::nueva(
            Contexto::default(),
            ModoConfirmacion::ConBarra,
            false,
            FormatoColorLupa::Hex,
            vec![],
        );
        assert_eq!(s.herramienta(), Herramienta::Mano, "sin anotacion, la mano");
        let z1 = Rect {
            x: 10,
            y: 10,
            ancho: 300,
            alto: 200,
        };
        let a = s.anotacion_en(z1, 100);
        crate::dibujo::teclas::elegir_herramienta(&mut a.gesto, Herramienta::Rectangulo);
        assert_eq!(s.herramienta(), Herramienta::Rectangulo);
        let z2 = Rect { x: 50, ..z1 };
        assert_eq!(s.anotacion_en(z2, 100).origen().x, 50, "vacia: se muda");
        assert_eq!(
            s.herramienta(),
            Herramienta::Rectangulo,
            "y se lleva la herramienta"
        );
        let trabajo = Rect {
            x: 0,
            y: 0,
            ancho: 1920,
            alto: 1040,
        };
        let a = s.anotacion_en(z2, 100);
        for ev in [
            EventoOverlay::BotonPulsado(Punto { x: 60, y: 20 }),
            EventoOverlay::RatonMovido(Punto { x: 160, y: 120 }),
            EventoOverlay::BotonSoltado(Punto { x: 160, y: 120 }),
        ] {
            a.herramienta(&ev, trabajo, 100);
        }
        assert!(s.anotada());
        // Caso negativo: con algo dibujado no se muda.
        assert_eq!(s.anotacion_en(z1, 100).origen().x, 50);
    }

    #[test]
    fn mayus_alterna_hex_y_rgb() {
        let mut s = Sesion::nueva(
            Contexto::default(),
            ModoConfirmacion::ConBarra,
            false,
            FormatoColorLupa::Hex,
            vec![],
        );
        s.cambiar_formato();
        assert_eq!(s.formato, FormatoColorLupa::Rgb);
        s.cambiar_formato();
        assert_eq!(s.formato, FormatoColorLupa::Hex);
    }
}
