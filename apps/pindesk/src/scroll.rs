//! La captura larga con scroll (S1 §4, D75/D76), **a mano** desde el
//! 7-dic-2026.
//!
//! Antes PinDesk desplazaba solo, tres muescas de rueda por paso, y cosia.
//! Fallaba de raiz: en un navegador tres muescas son ~300 px (450 a 150 %),
//! mas que muchas zonas, y sin solape entre un fotograma y el siguiente no
//! hay nada que coser. Cada paso salia «incierto», la pagina se recorria
//! entera y al final solo quedaba el primer fotograma. El cosido tenia
//! ademas sus propios fallos (ver `pindesk_codec::cosido::Plan`).
//!
//! Ahora, elegida la zona, PinDesk no toca nada: la persona desplaza la
//! ventana de debajo con su rueda, el panel tactil o la barra, hasta donde
//! quiera, y PinDesk mira la zona varias veces por segundo y cose lo nuevo.
//! Al lado de la zona se ve lo cosido hasta ahora, que crece mientras se
//! desplaza. Intro o «Listo» terminan; Escape o «Cancelar» lo dejan. El
//! modo automatico queda como boton secundario, a una muesca por paso, y
//! se para en cuanto pierde el hilo.
//!
//! Para que la rueda llegue a la ventana de debajo, el marco es entero
//! transparente al raton y el panel no se activa: el foco y la rueda se
//! quedan en la aplicacion que se desplaza. Las dos ventanas se excluyen de
//! las capturas, por si alguna toca la zona.

use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use pindesk_capture::a_imagen;
use pindesk_codec::{Cosedor, ImagenRgba, Resultado};
use pindesk_geom::{Monitor, Punto, Rect};
use pindesk_render::{Color, MotorRender, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_store::Catalogo;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

use crate::overlay::Recursos;

/// Cada cuanto se mira la zona. Con la rueda a mano, entre dos miradas el
/// contenido se mueve poco y siempre queda solape de sobra.
const CADA_CAPTURA: Duration = Duration::from_millis(40);
/// Cada cuanto se atiende el raton y el teclado.
const LATIDO: Duration = Duration::from_millis(6);
/// Cada cuanto, como mucho, se rehace la vista previa.
const CADA_VISTA: Duration = Duration::from_millis(120);
/// Fotogramas dudosos seguidos que dan el aviso de «muy rapido».
const DUDOSOS_PARA_AVISAR: u32 = 3;
/// El modo automatico: una muesca y esperar a que asiente.
const CADA_MUESCA: Duration = Duration::from_millis(320);
/// Muescas seguidas sin contenido nuevo que dan la pagina por terminada.
const MUESCAS_QUIETAS: u32 = 4;

/// Grosor del borde y margen entre el borde y la zona (logicos).
const GROSOR: f32 = 3.0;
const MARGEN: i32 = 4;
/// El panel de al lado (logicos).
const PANEL_ANCHO: f32 = 216.0;
const PANEL_ALTO_MINIMO: f32 = 320.0;
const HOLGURA: f32 = 10.0;
const CABECERA: f32 = 54.0;
const BOTON_ALTO: f32 = 32.0;
const SEPARACION: f32 = 8.0;

const VK_RETURN: u32 = 0x0D;
const VK_ESCAPE: u32 = 0x1B;

const AZUL: Color = Color {
    r: 0.16,
    g: 0.51,
    b: 0.96,
    a: 1.0,
};
const AMBAR: Color = Color {
    r: 0.96,
    g: 0.66,
    b: 0.16,
    a: 1.0,
};
const FONDO: Color = Color {
    r: 0.08,
    g: 0.08,
    b: 0.09,
    a: 0.94,
};
const HUECO: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.06,
};
const TINTA: Color = Color {
    r: 0.95,
    g: 0.95,
    b: 0.96,
    a: 1.0,
};
const TENUE: Color = Color {
    r: 0.62,
    g: 0.63,
    b: 0.66,
    a: 1.0,
};
const TECLA: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.12,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Boton {
    Listo,
    Auto,
    Cancelar,
}

/// Lo que se le dice a la persona debajo del alto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Aviso {
    /// Todo bien: «desplaza con la rueda».
    Pista,
    /// Se ha perdido el hilo: «muy rapido, vuelve un poco atras».
    Rapido,
    /// El tope de alto de los ajustes.
    Lleno,
    /// El automatico llego al final.
    FinDePagina,
}

/// Por que termino la sesion, para el log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fin {
    Listo,
    Cancelado,
}

/// El marco alrededor de la zona: solo se ve. Transparente al raton entero
/// (`poner_pasante`): la rueda, los clics y el arrastre de la barra de
/// desplazamiento llegan a la ventana de debajo.
struct Marco {
    ventana: VentanaOverlay,
    superficie: Superficie,
    motor: std::rc::Rc<MotorRender>,
    escala: f32,
}

impl Marco {
    fn nuevo(recursos: &Recursos, zona: Rect, escala: f32) -> Option<Marco> {
        let area = marco_de(zona, escala);
        let ventana = VentanaOverlay::nueva(area).ok()?;
        let motor = recursos.motor();
        let superficie = Superficie::nueva(
            &motor,
            &recursos.d3d(),
            ventana.handle(),
            area.ancho,
            area.alto,
        )
        .ok()?;
        ventana.poner_pasante(true);
        ventana.poner_sin_activar();
        ventana.excluir_de_capturas();
        ventana.mostrar();
        Some(Marco {
            ventana,
            superficie,
            motor,
            escala,
        })
    }

    fn pintar(&self, color: Color) {
        let Ok(destino) = self.superficie.empezar(&self.motor) else {
            return;
        };
        let area = self.ventana.area();
        let (ancho, alto) = (area.ancho as f32, area.alto as f32);
        let g = GROSOR * self.escala;
        let _ = self.motor.dibujar(&destino, |p| {
            p.limpiar_transparente();
            // El borde, entero por FUERA de la zona: si invadiera un pixel,
            // saldria en cada fotograma.
            let banda = |x: f32, y: f32, w: f32, h: f32| {
                p.rellenar_redondeado(
                    RectF {
                        x,
                        y,
                        ancho: w,
                        alto: h,
                    },
                    0.0,
                    color,
                );
            };
            banda(0.0, 0.0, ancho, g);
            banda(0.0, alto - g, ancho, g);
            banda(0.0, 0.0, g, alto);
            banda(ancho - g, 0.0, g, alto);
        });
        let _ = self.superficie.presentar();
    }
}

/// La zona con el marco alrededor, en pixeles fisicos.
fn marco_de(zona: Rect, escala: f32) -> Rect {
    let m = ((GROSOR * escala).ceil() as i32) + MARGEN;
    Rect {
        x: zona.x - m,
        y: zona.y - m,
        ancho: zona.ancho + 2 * m as u32,
        alto: zona.alto + 2 * m as u32,
    }
}

/// Donde va el panel: a la derecha del marco; si no cabe, a la izquierda;
/// si tampoco (la zona ocupa todo el ancho), pegado al borde derecho del
/// monitor, encima de la zona: esta excluido de las capturas y no sale en
/// la imagen, solo tapa un trozo a la vista.
fn sitio_del_panel(zona: Rect, monitor: &Monitor, escala: f32) -> Rect {
    let pantalla = monitor.area_trabajo;
    let marco = marco_de(zona, escala);
    let ancho = (PANEL_ANCHO * escala) as i32;
    let tope_alto = pantalla.alto as i32 - 16;
    let alto = (marco.alto as i32)
        .max((PANEL_ALTO_MINIMO * escala) as i32)
        .min(tope_alto)
        .max(1);
    let x = if marco.derecha() + 8 + ancho <= pantalla.derecha() {
        marco.derecha() + 8
    } else if marco.x - 8 - ancho >= pantalla.x {
        marco.x - 8 - ancho
    } else {
        pantalla.derecha() - ancho - 8
    };
    let y = marco.y.min(pantalla.abajo() - alto - 8).max(pantalla.y + 8);
    Rect {
        x,
        y,
        ancho: ancho as u32,
        alto: alto as u32,
    }
}

/// Los botones del panel, en logicos, para un panel de `alto` logicos.
fn botones(alto: f32) -> [(Boton, RectF); 3] {
    let ancho = PANEL_ANCHO - 2.0 * HOLGURA;
    let mitad = (ancho - SEPARACION) / 2.0;
    let abajo = alto - HOLGURA - BOTON_ALTO;
    let encima = abajo - SEPARACION - BOTON_ALTO;
    [
        (
            Boton::Listo,
            RectF {
                x: HOLGURA,
                y: encima,
                ancho,
                alto: BOTON_ALTO,
            },
        ),
        (
            Boton::Auto,
            RectF {
                x: HOLGURA,
                y: abajo,
                ancho: mitad,
                alto: BOTON_ALTO,
            },
        ),
        (
            Boton::Cancelar,
            RectF {
                x: HOLGURA + mitad + SEPARACION,
                y: abajo,
                ancho: mitad,
                alto: BOTON_ALTO,
            },
        ),
    ]
}

/// Donde va la vista previa dentro del panel (logicos).
fn hueco_vista(alto: f32) -> RectF {
    let arriba = CABECERA;
    let abajo = alto - HOLGURA - 2.0 * BOTON_ALTO - 2.0 * SEPARACION;
    RectF {
        x: HOLGURA,
        y: arriba,
        ancho: PANEL_ANCHO - 2.0 * HOLGURA,
        alto: (abajo - arriba).max(1.0),
    }
}

/// El panel: cuanto llevas, la vista previa de lo cosido y los botones.
struct Panel {
    ventana: VentanaOverlay,
    superficie: Superficie,
    motor: std::rc::Rc<MotorRender>,
    escala: f32,
    /// Alto del panel en logicos.
    alto: f32,
    resaltado: Option<Boton>,
    /// La vista previa ya subida, con sus medidas.
    vista: Option<(ID2D1Bitmap1, u32, u32)>,
}

impl Panel {
    fn nuevo(recursos: &Recursos, zona: Rect, monitor: &Monitor, escala: f32) -> Option<Panel> {
        let sitio = sitio_del_panel(zona, monitor, escala);
        let ventana = VentanaOverlay::nueva(sitio).ok()?;
        let motor = recursos.motor();
        let superficie = Superficie::nueva(
            &motor,
            &recursos.d3d(),
            ventana.handle(),
            sitio.ancho,
            sitio.alto,
        )
        .ok()?;
        // Pulsarlo no lo activa: el foco (y con el, la rueda) se queda en la
        // aplicacion que se desplaza.
        ventana.poner_sin_activar();
        ventana.excluir_de_capturas();
        ventana.mostrar();
        Some(Panel {
            ventana,
            superficie,
            motor,
            escala,
            alto: sitio.alto as f32 / escala,
            resaltado: None,
            vista: None,
        })
    }

    /// El tamano (fisico) que puede ocupar la vista previa.
    fn tamano_vista(&self) -> (u32, u32) {
        let h = hueco_vista(self.alto);
        (
            (h.ancho * self.escala) as u32,
            (h.alto * self.escala) as u32,
        )
    }

    fn poner_vista(&mut self, imagen: &ImagenRgba) {
        match self
            .motor
            .bitmap_desde_pixeles(imagen.ancho, imagen.alto, &imagen.pixeles)
        {
            Ok(b) => self.vista = Some((b, imagen.ancho, imagen.alto)),
            Err(e) => tracing::warn!(?e, "la vista previa no se pudo subir"),
        }
    }

    fn boton_bajo(&self, punto: Punto) -> Option<Boton> {
        let sitio = self.ventana.area();
        if !sitio.contiene(punto) {
            return None;
        }
        let x = (punto.x - sitio.x) as f32 / self.escala;
        let y = (punto.y - sitio.y) as f32 / self.escala;
        botones(self.alto)
            .into_iter()
            .find(|(_, r)| x >= r.x && x < r.x + r.ancho && y >= r.y && y < r.y + r.alto)
            .map(|(b, _)| b)
    }

    fn pintar(&self, alto_px: usize, aviso: Aviso, auto: bool, textos: &Catalogo) {
        let Ok(destino) = self.superficie.empezar(&self.motor) else {
            return;
        };
        let e = self.escala;
        let escalar = |r: RectF| RectF {
            x: r.x * e,
            y: r.y * e,
            ancho: r.ancho * e,
            alto: r.alto * e,
        };
        let resaltado = self.resaltado;
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("px", alto_px.to_string());
        let rotulo_alto = textos.t_args("larga-alto", &args);
        let (rotulo_aviso, color_aviso) = match aviso {
            Aviso::Pista => (textos.t("larga-pista"), TENUE),
            Aviso::Rapido => (textos.t("larga-rapido"), AMBAR),
            Aviso::Lleno => (textos.t("larga-lleno"), AMBAR),
            Aviso::FinDePagina => (textos.t("larga-fin-pagina"), TENUE),
        };
        let _ = self.motor.dibujar(&destino, |p| {
            p.limpiar_transparente();
            p.rellenar_redondeado(
                RectF {
                    x: 0.0,
                    y: 0.0,
                    ancho: PANEL_ANCHO * e,
                    alto: self.alto * e,
                },
                10.0 * e,
                FONDO,
            );
            // Un texto que no cabe se encoge, no se corta: las traducciones
            // miden lo que miden.
            let escribir = |texto: &str, x: f32, y: f32, tam: f32, ancho: f32, color: Color| {
                let (w, _) = p.medir_texto(texto, tam);
                let tam = if w > ancho && w > 0.0 {
                    tam * ancho / w
                } else {
                    tam
                };
                p.texto(texto, x, y, tam, color);
            };
            let ancho_util = (PANEL_ANCHO - 2.0 * HOLGURA) * e;
            escribir(
                &rotulo_alto,
                HOLGURA * e,
                HOLGURA * e,
                17.0 * e,
                ancho_util,
                TINTA,
            );
            escribir(
                &rotulo_aviso,
                HOLGURA * e,
                (HOLGURA + 23.0) * e,
                12.0 * e,
                ancho_util,
                color_aviso,
            );

            // La vista previa: lo cosido entero, encogido para caber, de
            // arriba abajo. Crece mientras se desplaza.
            let hueco = escalar(hueco_vista(self.alto));
            p.rellenar_redondeado(hueco, 6.0 * e, HUECO);
            if let Some((b, w, h)) = &self.vista {
                let (w, h) = (*w as f32, *h as f32);
                let k = (hueco.ancho / w).min(hueco.alto / h).min(1.0);
                let destino = RectF {
                    x: hueco.x + (hueco.ancho - w * k) / 2.0,
                    y: hueco.y,
                    ancho: w * k,
                    alto: h * k,
                };
                p.bitmap(b, destino, None, false);
                p.trazar_redondeado(destino, 0.0, 1.0, TENUE);
            }

            for (boton, r) in botones(self.alto) {
                let r = escalar(r);
                let (texto, fondo, tinta) = match boton {
                    Boton::Listo => (textos.t("larga-listo"), Some(AZUL), TINTA),
                    Boton::Auto if auto => (textos.t("larga-auto-parar"), None, TINTA),
                    Boton::Auto => (textos.t("larga-auto"), None, TINTA),
                    Boton::Cancelar => (textos.t("larga-cancelar"), None, TENUE),
                };
                if let Some(c) = fondo {
                    p.rellenar_redondeado(r, 6.0 * e, c);
                }
                if resaltado == Some(boton) {
                    p.rellenar_redondeado(r, 6.0 * e, TECLA);
                } else if fondo.is_none() {
                    p.trazar_redondeado(r, 6.0 * e, 1.0 * e, TECLA);
                }
                let tam = 13.0 * e;
                let (w, h) = p.medir_texto(&texto, tam);
                let k = if w > r.ancho - 8.0 * e && w > 0.0 {
                    (r.ancho - 8.0 * e) / w
                } else {
                    1.0
                };
                p.texto(
                    &texto,
                    r.x + (r.ancho - w * k) / 2.0,
                    r.y + (r.alto - h * k) / 2.0,
                    tam * k,
                    tinta,
                );
            }
        });
        let _ = self.superficie.presentar();
    }
}

/// Abre la captura larga sobre `region` y no vuelve hasta que la persona
/// termina o cancela. Devuelve la pagina cosida, o `None` si cancelo o no
/// se llego a capturar nada.
///
/// `hwnd_app` es la ventana de mensajes de la aplicacion: mientras dura la
/// sesion, Intro y Escape se toman como atajos sobre ella, para que no le
/// lleguen tambien a la aplicacion que se esta desplazando.
pub fn ejecutar_sesion(
    recursos: &mut Recursos,
    region: Rect,
    hwnd_app: HWND,
    id_atajo: Option<u32>,
    alto_maximo: usize,
    textos: &Catalogo,
) -> Result<Option<ImagenRgba>> {
    let disposicion =
        pindesk_capture::enumerar_monitores().context("no se pudieron enumerar los monitores")?;
    let centro = Punto {
        x: region.x + region.ancho as i32 / 2,
        y: region.y + region.alto as i32 / 2,
    };
    let monitor = *disposicion
        .monitores()
        .iter()
        .find(|m| m.area.contiene(centro))
        .or_else(|| disposicion.principal())
        .context("sin monitor bajo la region")?;
    // La region se recorta al monitor: `recortar` exige contencion exacta.
    let region = region
        .interseccion(monitor.area)
        .context("la region no toca el monitor")?;
    let escala = monitor.escala_por_cien as f32 / 100.0;

    let t0 = Instant::now();
    let mut cosedor = Cosedor::nuevo(region.ancho, alto_maximo);
    let mut ultimo = capturar(recursos, &monitor, region)?;
    cosedor.anadir(&ultimo);

    let marco = Marco::nuevo(recursos, region, escala);
    let mut panel = Panel::nuevo(recursos, region, &monitor, escala);
    // Intro y Escape, solo mientras dure: al soltar el guardia vuelven.
    let _teclas = pindesk_shell::atajos::registrar_teclas_sueltas(
        hwnd_app,
        &[
            (pindesk_shell::atajos::ID_TECLA_LISTO, VK_RETURN),
            (pindesk_shell::atajos::ID_TECLA_CANCELAR, VK_ESCAPE),
        ],
    );
    // Por si alguna no se pudo tomar, tambien se sondea el teclado. Una
    // tecla cuenta al PULSARSE: la que ya estaba abajo al empezar (el Intro
    // que confirmo la zona) no termina nada.
    let mut intro_abajo = pindesk_shell::entrada::tecla_pulsada_ahora(VK_RETURN);
    let mut escape_abajo = pindesk_shell::escape_pulsado();

    let mut aviso = Aviso::Pista;
    let mut dudosos = 0u32;
    let mut auto = false;
    let mut siguiente_muesca = Instant::now();
    let mut muescas_quietas = 0u32;
    let mut siguiente_captura = Instant::now() + CADA_CAPTURA;
    let mut vista_pendiente = true;
    let mut ultima_vista = Instant::now() - CADA_VISTA;
    let mut repintar = true;
    let mut fotogramas = 1u32;

    let fin = 'sesion: loop {
        pindesk_shell::overlay::bombear_pendientes();

        for id in pindesk_shell::ventana::tomar_atajos_pendientes() {
            if id == pindesk_shell::atajos::ID_TECLA_LISTO || Some(id) == id_atajo {
                break 'sesion Fin::Listo;
            }
            if id == pindesk_shell::atajos::ID_TECLA_CANCELAR {
                break 'sesion Fin::Cancelado;
            }
        }
        let intro = pindesk_shell::entrada::tecla_pulsada_ahora(VK_RETURN);
        if intro && !intro_abajo {
            break Fin::Listo;
        }
        intro_abajo = intro;
        let escape = pindesk_shell::escape_pulsado();
        if escape && !escape_abajo {
            break Fin::Cancelado;
        }
        escape_abajo = escape;

        for (hwnd, evento) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            let Some(p) = panel.as_mut() else {
                continue;
            };
            if p.ventana.handle() != hwnd {
                continue;
            }
            match evento {
                EventoOverlay::BotonPulsado(punto) => match p.boton_bajo(punto) {
                    Some(Boton::Listo) => break 'sesion Fin::Listo,
                    Some(Boton::Cancelar) => break 'sesion Fin::Cancelado,
                    Some(Boton::Auto) => {
                        auto = !auto;
                        muescas_quietas = 0;
                        siguiente_muesca = Instant::now();
                        if auto && matches!(aviso, Aviso::FinDePagina | Aviso::Rapido) {
                            aviso = Aviso::Pista;
                        }
                        repintar = true;
                    }
                    None => {}
                },
                EventoOverlay::RatonMovido(punto) => {
                    let ahora = p.boton_bajo(punto);
                    if ahora != p.resaltado {
                        p.resaltado = ahora;
                        repintar = true;
                    }
                }
                EventoOverlay::Tecla { vk: VK_RETURN, .. } => break 'sesion Fin::Listo,
                EventoOverlay::Tecla { vk: VK_ESCAPE, .. } | EventoOverlay::Cerrar => {
                    break 'sesion Fin::Cancelado;
                }
                _ => {}
            }
        }

        let ahora = Instant::now();
        if ahora >= siguiente_captura {
            siguiente_captura = ahora + CADA_CAPTURA;
            match capturar(recursos, &monitor, region) {
                // Lo mismo que la vez anterior: no hay nada que mirar.
                Ok(marco_zona) if marco_zona.pixeles == ultimo.pixeles => {}
                Ok(marco_zona) => {
                    fotogramas += 1;
                    match cosedor.anadir(&marco_zona) {
                        Resultado::Primero | Resultado::Anadido => {
                            dudosos = 0;
                            muescas_quietas = 0;
                            if aviso == Aviso::Rapido {
                                aviso = Aviso::Pista;
                            }
                            vista_pendiente = true;
                            repintar = true;
                        }
                        Resultado::SinMovimiento => {}
                        Resultado::Incierto => {
                            dudosos += 1;
                            if dudosos >= DUDOSOS_PARA_AVISAR && aviso != Aviso::Rapido {
                                aviso = Aviso::Rapido;
                                repintar = true;
                            }
                            // El automatico se ha pasado: mejor pararlo que
                            // seguir bajando sin poder coser.
                            if auto {
                                auto = false;
                                repintar = true;
                            }
                        }
                        Resultado::Lleno => {
                            if aviso != Aviso::Lleno {
                                aviso = Aviso::Lleno;
                                auto = false;
                                repintar = true;
                            }
                        }
                    }
                    ultimo = marco_zona;
                }
                Err(e) => tracing::warn!(?e, "fotograma perdido en la captura larga"),
            }
        }

        if auto && ahora >= siguiente_muesca {
            if muescas_quietas >= MUESCAS_QUIETAS {
                auto = false;
                aviso = Aviso::FinDePagina;
                repintar = true;
            } else {
                // Una sola muesca: tres eran mas que la zona en muchas
                // paginas y no dejaban solape.
                pindesk_shell::rueda_en(centro, 1);
                muescas_quietas += 1;
                siguiente_muesca = ahora + CADA_MUESCA;
            }
        }

        if vista_pendiente && ahora.duration_since(ultima_vista) >= CADA_VISTA {
            if let Some(p) = panel.as_mut() {
                let (w, h) = p.tamano_vista();
                if let Some(v) = cosedor.vista_previa(w, h) {
                    p.poner_vista(&v);
                }
            }
            vista_pendiente = false;
            ultima_vista = ahora;
            repintar = true;
        }

        if repintar {
            repintar = false;
            if let Some(m) = &marco {
                m.pintar(if aviso == Aviso::Rapido { AMBAR } else { AZUL });
            }
            if let Some(p) = &panel {
                p.pintar(cosedor.alto_final(), aviso, auto, textos);
            }
        }
        std::thread::sleep(LATIDO);
    };

    // Fuera antes de componer la imagen y pinearla.
    drop(marco);
    drop(panel);
    pindesk_shell::overlay::bombear_pendientes();

    tracing::info!(
        fotogramas,
        cosidos = cosedor.cosidos(),
        alto = cosedor.alto_final(),
        ?fin,
        ms = t0.elapsed().as_millis() as u64,
        "captura larga terminada"
    );
    Ok(match fin {
        Fin::Listo => cosedor.terminar(),
        Fin::Cancelado => None,
    })
}

/// Captura una region de un monitor SIN abrir el overlay: la usan la
/// captura larga, fotograma a fotograma, la grabacion en GIF y la captura
/// directa, que repite el ultimo recorte sin preguntar nada.
pub fn capturar(recursos: &mut Recursos, monitor: &Monitor, region: Rect) -> Result<ImagenRgba> {
    let instantanea = recursos
        .congelar_monitor(monitor)
        .context("no se pudo capturar el monitor")?;
    let recorte = instantanea
        .recortar(recursos.dispositivo(), region)
        .context("no se pudo recortar la region")?;
    a_imagen(recursos.dispositivo(), &recorte).context("no se pudo bajar el recorte a memoria")
}
