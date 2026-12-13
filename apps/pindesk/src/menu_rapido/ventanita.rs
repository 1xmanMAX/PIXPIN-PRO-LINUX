//! **Las ventanitas del menu rapido** (Android `28ca0568`, «Menú rápido 2»;
//! `bd3da91b` y `243aa85d`, 29/30-nov-2026): sin cabecera, flotando encima de
//! todo y con lo justo.
//!
//! - **La tarea** (`TareaDelMenuActivity`): la caja con su **boton de
//!   dictar** (el microfono de las lecciones, Whisper) y debajo **como
//!   avisa**, con nombres claros («Nivel 1 · Tarjeta», «Nivel 2 · Llamada»,
//!   «Nivel 3 · Escalonado»). Con el 2 o el 3, **el dia y la hora** de la
//!   llamada: «Hoy», «Mañana», otro dia y la hora; tocando el dia o la hora
//!   salen **tres ruedas que giran** (dia, hora y minutos, el tambor de
//!   `pindesk_ui::rueda_giratoria`). Al sacarlas el teclado pasa a ellas (en
//!   el movil se esconde el teclado para dejarles sitio): las flechas las
//!   giran y escribir vuelve a la caja. La ventanita crece con ellas y, si
//!   no cabe en la pantalla, se desplaza con la rueda del raton y las ensena.
//!   Lo que decide todo eso esta en `pindesk_ui::tarea_rapida`, con pruebas.
//! - **La orden a la IA** (`OrdenRapidaActivity`): la caja con el ejemplo,
//!   dictar y «Enviar».
//! - **El pin de texto** (6-dic-2026): la caja, dictar y «Pinear», con las
//!   **palabras magicas a la vista** (una ficha por herramienta; tocarla la
//!   escribe) y una linea que dice que va a salir («Se abrirá: Temporizador
//!   · 5:00») mientras se escribe. Lo pidio el dueno: no sabia que existian
//!   ni como se usaban.
//!
//! Intro acepta (Mayusculas+Intro parte el renglon), Esc cierra. Se arrastra
//! por cualquier sitio que no sea un boton. Va en su hilo y devuelve lo
//! escrito por un canal, como `caja_de_texto`.

#![forbid(unsafe_code)]

use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

use anyhow::{Context, Result};
use pindesk_geom::{Punto, Rect};
use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Pintor, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_store::{Catalogo, Idioma, Ubicacion};
use pindesk_ui::dialogo::Caja;
use pindesk_ui::fecha_y_hora as fy;
use pindesk_ui::rueda_giratoria::Giro;
use pindesk_ui::tarea_rapida::{RuedaDeTarea, TareaRapida};

use pindesk_pin::magia::{self, MiniApp};
use pindesk_proyecto::mini::tiempos;

use crate::lecciones::dictar::{Dictado, Salida};
use crate::lecciones::ui::{self, Campo, VK_ENTRAR, VK_ESCAPE, VK_TAB};
use crate::overlay::Recursos;
use crate::v2::pal;
use crate::ventanita::Botones;

/// Que ventanita.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    /// La tarea, con el nivel de Ajustes.
    Tarea { nivel: u8 },
    /// La orden a la IA.
    Orden,
    /// El pin de texto, con las palabras magicas.
    Pin,
}

/// Lo que se apunto: el texto y, en la tarea, el nivel y la hora (ms
/// locales) si llama.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hecho {
    pub texto: String,
    pub nivel: u8,
    pub hora: Option<i64>,
}

/// El ancho de la ventanita (logico) y lo que se aparta del borde.
const ANCHO: f32 = 460.0;
const MARGEN: f32 = 16.0;
/// Las filas de las ruedas (la del medio, la elegida) y su alto.
const FILAS: i32 = 5;
const FILA: f32 = 30.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Accion {
    Mover,
    Campo,
    Dictar,
    Nivel(u8),
    Hoy,
    Manana,
    OtroDia,
    Hora,
    Fila(RuedaDeTarea, i32),
    /// La ficha de una palabra magica (`MiniApp::indice`): la escribe.
    Palabra(u8),
    Cancelar,
    Aceptar,
}

/// **Abre la ventanita** y vuelve en el acto. Por el canal llega una vez
/// `Some(Hecho)` al aceptar o `None` al cerrar.
pub fn abrir(modo: Modo, ubicacion: Ubicacion, idioma: Idioma) -> Receiver<Option<Hecho>> {
    let (enviar, recibir) = channel();
    let lanzado = std::thread::Builder::new()
        .name("menu-rapido-ventanita".into())
        .spawn(move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let mut fin = None;
            let hecho = crate::dispositivo_perdido::con_recursos("menu rapido", |r| {
                bucle(r, modo, &ubicacion, idioma, &mut fin)
            });
            if let Err(e) = hecho {
                tracing::warn!(?e, "no se pudo abrir la ventanita del menu rapido");
            }
            let _ = enviar.send(fin);
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar la ventanita del menu rapido");
    }
    recibir
}

/// Todo lo de la ventanita menos la ventana.
struct Estado {
    modo: Modo,
    textos: Catalogo,
    fy: fy::Textos,
    campo: Campo,
    tarea: TareaRapida,
    dictado: Dictado,
    aviso: Option<(String, Instant)>,
    botones: Botones<Accion>,
    scroll: f32,
    alto_contenido: f32,
    /// Las ruedas: donde se pintaron (para la rueda del raton) y lo que les
    /// falta para llegar a su sitio.
    cajas: [Caja; 3],
    giros: [Giro; 3],
    /// El dia (desde hoy), la hora y el minuto que ensenaban.
    antes: (i64, u32, u32),
    ultimo_giro: Instant,
    resto_rueda: i32,
    /// Al sacar las ruedas, desplazar hasta que se vean.
    ensenar_ruedas: bool,
    /// Donde acaban las ruedas en el contenido (sin desplazar).
    fondo_ruedas: f32,
    /// Arrastrando la ventanita: donde se pulso y donde estaba.
    moviendo: Option<(Punto, Rect)>,
    /// Las palabras magicas de los ajustes (el pin de texto).
    palabras: std::collections::BTreeMap<String, MiniApp>,
}

fn indice(r: RuedaDeTarea) -> usize {
    match r {
        RuedaDeTarea::Dia => 0,
        RuedaDeTarea::Hora => 1,
        RuedaDeTarea::Minuto => 2,
    }
}

impl Estado {
    fn es_tarea(&self) -> bool {
        matches!(self.modo, Modo::Tarea { .. })
    }

    fn avisar(&mut self, m: &str) {
        self.aviso = Some((m.to_string(), Instant::now()));
    }

    /// Lo escrito, si se puede aceptar.
    fn hecho(&self, ahora: i64) -> Option<Hecho> {
        let texto = self.campo.texto().trim().to_string();
        if texto.is_empty() || self.tarea.hora_pasada(ahora) {
            return None;
        }
        Some(Hecho {
            texto,
            nivel: self.tarea.nivel,
            hora: if self.es_tarea() {
                self.tarea.hora()
            } else {
                None
            },
        })
    }

    /// **Las ruedas ruedan** hasta lo elegido (ver `hoja_fecha`). Devuelve si
    /// alguna sigue girando.
    fn girar_ruedas(&mut self, ahora: i64) -> bool {
        let (h, m) = self.tarea.reloj();
        let d = self.tarea.dias_desde_hoy(ahora);
        let (d0, h0, m0) = self.antes;
        if (d, h, m) != (d0, h0, m0) {
            self.giros[0].empujar((d - d0) as i32);
            self.giros[1].empujar(crate::dialogo_pintado::pasos_en_vuelta(
                h0 as i32, h as i32, 24,
            ));
            let p = fy::PASO_DE_MINUTOS as i32;
            self.giros[2].empujar(crate::dialogo_pintado::pasos_en_vuelta(
                m0 as i32 / p,
                m as i32 / p,
                60 / p,
            ));
            self.antes = (d, h, m);
        }
        let ms = self.ultimo_giro.elapsed().as_millis() as u64;
        self.ultimo_giro = Instant::now();
        let mut sigue = false;
        for g in &mut self.giros {
            sigue |= g.avanzar(ms);
        }
        sigue
    }

    /// Lo que hace un clic. Devuelve el final, si lo hay.
    fn pulsar(&mut self, a: Accion, ahora: i64, u: &Ubicacion, idioma: Idioma) -> Option<Fin> {
        match a {
            Accion::Mover => {}
            Accion::Campo => self.tarea.teclado_en_ruedas = false,
            Accion::Dictar => {
                if let Some(m) = self.dictado.pulsar(u, idioma, &self.textos) {
                    self.avisar(&m);
                }
            }
            Accion::Nivel(n) => self.tarea.elegir_nivel(n),
            Accion::Hoy => self.tarea.poner_dia(0, ahora),
            Accion::Manana => self.tarea.poner_dia(1, ahora),
            Accion::OtroDia | Accion::Hora => {
                let r = if a == Accion::Hora {
                    RuedaDeTarea::Hora
                } else {
                    RuedaDeTarea::Dia
                };
                self.tarea.alternar_ruedas(r);
                self.ensenar_ruedas = self.tarea.ruedas;
            }
            Accion::Fila(r, k) => {
                self.tarea.rueda = r;
                self.tarea.girar(r, k, ahora);
            }
            Accion::Palabra(i) => {
                if let Some(w) = MiniApp::por_indice(i)
                    .and_then(|app| magia::palabra_de_muestra(&self.palabras, app))
                {
                    self.campo.poner(&w);
                }
            }
            Accion::Cancelar => return Some(Fin::Cancelar),
            Accion::Aceptar => return self.hecho(ahora).map(Fin::Hecho),
        }
        None
    }
}

enum Fin {
    Cancelar,
    Hecho(Hecho),
}

fn bucle(
    recursos: &Recursos,
    modo: Modo,
    ubicacion: &Ubicacion,
    idioma: Idioma,
    fin_fuera: &mut Option<Hecho>,
) -> Result<()> {
    let textos = Catalogo::nuevo(idioma);
    let ahora = pindesk_shell::entorno::ahora_local_ms();
    let tarea = TareaRapida::nueva(
        match modo {
            Modo::Tarea { nivel } => nivel,
            Modo::Orden | Modo::Pin => 1,
        },
        ahora,
    );
    let mut e = Estado {
        modo,
        fy: crate::hoja_fecha::textos_de(&textos),
        textos,
        campo: Campo::default(),
        antes: (
            tarea.dias_desde_hoy(ahora),
            tarea.reloj().0,
            tarea.reloj().1,
        ),
        tarea,
        dictado: Dictado::Nada,
        aviso: None,
        botones: Botones::default(),
        scroll: 0.0,
        alto_contenido: 0.0,
        cajas: [Caja::nueva(0.0, 0.0, 0.0, 0.0); 3],
        giros: [Giro::default(); 3],
        ultimo_giro: Instant::now(),
        resto_rueda: 0,
        ensenar_ruedas: false,
        fondo_ruedas: 0.0,
        moviendo: None,
        palabras: magia::vigentes(),
    };

    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let monitor = monitores
        .monitor_en(pindesk_shell::posicion_del_cursor())
        .or_else(|| monitores.principal())
        .context("sin monitor")?
        .to_owned();
    let s = monitor.escala_por_cien as f32 / 100.0;
    let area = monitor.area_trabajo;
    let alto_inicial = match e.modo {
        Modo::Tarea { .. } => 300,
        Modo::Orden => 160,
        Modo::Pin => 280,
    };
    let mut marco =
        crate::ventanita::centrado(area, ANCHO as u32, alto_inicial, monitor.escala_por_cien);
    let titulo = e.textos.t(match e.modo {
        Modo::Tarea { .. } => "mr-tarea",
        Modo::Orden => "mr-ia",
        Modo::Pin => "mr-pin-texto",
    });
    let mut ventana =
        VentanaOverlay::nueva_normal(marco, &titulo).context("sin ventana para el menu rapido")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(
        &motor,
        &recursos.d3d(),
        ventana.handle(),
        marco.ancho,
        marco.alto,
    )
    .context("sin superficie para el menu rapido")?;
    ventana.redondear_esquinas();
    ventana.poner_siempre_encima(true);
    ventana.mostrar();
    ventana.traer_encima();
    ventana.enfocar();

    let mut fin: Option<Fin> = None;
    while fin.is_none() {
        pindesk_shell::overlay::bombear_pendientes();
        ventana.seguir_sitio(&mut marco);
        let ahora = pindesk_shell::entorno::ahora_local_ms();
        for (h, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if h != ventana.handle() {
                continue;
            }
            let local = |p: Punto, m: Rect| ((p.x - m.x) as f32, (p.y - m.y) as f32);
            match ev {
                EventoOverlay::Cerrar => fin = Some(Fin::Cancelar),
                EventoOverlay::RatonMovido(p) => {
                    if let Some((desde, origen)) = e.moviendo {
                        marco = Rect {
                            x: origen.x + (p.x - desde.x),
                            y: origen.y + (p.y - desde.y),
                            ..origen
                        };
                        ventana.mover(marco);
                    }
                    e.botones.raton = local(p, marco);
                }
                EventoOverlay::BotonPulsado(p) => {
                    e.botones.raton = local(p, marco);
                    match e.botones.bajo_el_raton() {
                        Some(Accion::Mover) | None => {
                            e.moviendo = Some((p, marco));
                            ventana.capturar_raton();
                        }
                        Some(a) => {
                            if let Some(f) = e.pulsar(a, ahora, ubicacion, idioma) {
                                fin = Some(f);
                            }
                        }
                    }
                }
                EventoOverlay::BotonSoltado(_) => {
                    if e.moviendo.take().is_some() {
                        ventana.soltar_raton();
                    }
                }
                EventoOverlay::Rueda(d) => {
                    // Encima de una rueda la gira; si no, desplaza.
                    let r = RuedaDeTarea::TODAS
                        .into_iter()
                        .find(|r| e.tarea.ruedas && e.cajas[indice(*r)].contiene(e.botones.raton));
                    match r {
                        Some(r) => {
                            let pasos = fy::pasos_de_rueda(d, &mut e.resto_rueda);
                            e.tarea.rueda = r;
                            e.tarea.girar(r, pasos, ahora);
                        }
                        None => e.scroll -= d as f32 / 120.0 * 60.0 * s,
                    }
                }
                EventoOverlay::Caracter(c) => {
                    // Escribir vuelve a la caja (como en la hoja de la fecha).
                    // Las de control (Tab, Intro) llegan por `Tecla`.
                    if !c.is_control() {
                        e.tarea.teclado_en_ruedas = false;
                        e.campo.letra(c);
                    }
                }
                EventoOverlay::Tecla {
                    vk, shift, ctrl, ..
                } => match vk {
                    VK_ESCAPE => fin = Some(Fin::Cancelar),
                    VK_ENTRAR if !shift => {
                        if let Some(h) = e.hecho(ahora) {
                            fin = Some(Fin::Hecho(h));
                        }
                    }
                    _ if e.tarea.tecla(vk, ahora) => {}
                    VK_TAB if e.tarea.ruedas => e.tarea.teclado_en_ruedas = true,
                    _ => {
                        e.campo.tecla(vk, ctrl, shift, true);
                    }
                },
                _ => {}
            }
        }
        if fin.is_some() {
            break;
        }
        match e.dictado.avanzar(ubicacion, idioma, &e.textos) {
            Salida::Nada => {}
            // Aqui se dicta sin conservar la grabacion: `Grabada` no llega.
            Salida::Texto(dicho) | Salida::Grabada(dicho, _) => {
                let antes = e.campo.texto().trim_end().to_string();
                if antes.is_empty() {
                    e.campo.poner(&dicho);
                } else {
                    e.campo.poner(&format!("{antes} {dicho}"));
                }
            }
            Salida::Fallo(m) => e.avisar(&m),
        }
        if e.aviso
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed().as_millis() > 3_000)
        {
            e.aviso = None;
        }
        let girando = e.girar_ruedas(ahora);
        let alto = marco.alto as f32;
        if let Ok(d) = superficie.empezar(&motor) {
            let _ = motor.dibujar(&d, |p: &Pintor| pintar(&mut e, p, marco, s, ahora));
            let _ = superficie.presentar();
        }
        // **Crece con lo que lleva** (las ruedas) sin salirse de la pantalla;
        // lo que no quepa se desplaza, y al sacar las ruedas se ensenan.
        let tope = (area.alto as f32 - 2.0 * MARGEN * s).max(120.0 * s);
        let quiere = e.alto_contenido.min(tope).ceil();
        if (quiere - alto).abs() >= 1.0 {
            let y = marco.y.min(area.abajo() - quiere as i32).max(area.y);
            marco = Rect {
                y,
                alto: quiere as u32,
                ..marco
            };
            ventana.mover(marco);
            let _ = superficie.redimensionar(marco.ancho, marco.alto);
        }
        let visible = marco.alto as f32;
        if e.ensenar_ruedas {
            e.ensenar_ruedas = false;
            if e.fondo_ruedas > e.scroll + visible {
                e.scroll = e.fondo_ruedas - visible;
            }
        }
        e.scroll = e.scroll.clamp(0.0, (e.alto_contenido - visible).max(0.0));
        let espera = if girando || e.moviendo.is_some() || (quiere - alto).abs() >= 1.0 {
            16
        } else if e.dictado.activo() {
            100
        } else {
            // La rayita de la caja y el aviso que se va.
            500
        };
        pindesk_shell::overlay::esperar_eventos(Some(espera));
    }
    ventana.ocultar();
    *fin_fuera = match fin {
        Some(Fin::Hecho(h)) => Some(h),
        _ => None,
    };
    Ok(())
}

/// Un texto del catalogo.
fn t(e: &Estado, clave: &str) -> String {
    e.textos.t(clave)
}

/// **Pinta la ventanita** y deja en `e` lo que mide y donde estan las
/// ruedas.
fn pintar(e: &mut Estado, p: &Pintor, marco: Rect, s: f32, ahora: i64) {
    e.botones.vaciar();
    let w = marco.ancho as f32;
    p.limpiar(pal().fondo);
    p.trazar(
        RectF {
            x: 0.5 * s,
            y: 0.5 * s,
            ancho: w - s,
            alto: marco.alto as f32 - s,
        },
        1.0 * s,
        ui::con_alfa(pal().texto, 0.12),
    );
    // Todo es para arrastrar menos lo que se pulsa (se apunta despues).
    e.botones.zona(
        RectF {
            x: 0.0,
            y: 0.0,
            ancho: w,
            alto: marco.alto as f32,
        },
        Accion::Mover,
    );
    let m = MARGEN * s;
    let ancho = w - 2.0 * m;
    let mut y = m - e.scroll;

    // La caja, con el microfono dentro a la derecha.
    let tam = 15.0 * s;
    let reserva = 44.0 * s;
    let alto_caja = e.campo.alto(p, ancho, tam, 2, reserva, s);
    let caja = RectF {
        x: m,
        y,
        ancho,
        alto: alto_caja,
    };
    let pista = t(
        e,
        match e.modo {
            Modo::Tarea { .. } => "mr-tarea-pista",
            Modo::Orden => "mr-ia-ejemplo",
            Modo::Pin => "mr-pin-pista",
        },
    );
    e.campo
        .pintar(p, caja, tam, !e.tarea.teclado_en_ruedas, &pista, reserva, s);
    e.botones.zona(caja, Accion::Campo);
    let lado = 34.0 * s;
    let mic = RectF {
        x: caja.x + caja.ancho - lado - 6.0 * s,
        y: caja.y + 6.0 * s,
        ancho: lado,
        alto: lado,
    };
    let grabando = matches!(e.dictado, Dictado::Grabando(_));
    p.circulo(
        (mic.x + lado / 2.0, mic.y + lado / 2.0),
        lado / 2.0,
        if grabando {
            pal().rojo
        } else if e.botones.encima(mic) {
            pal().caja_encima
        } else {
            pal().caja
        },
    );
    p.icono(&mi::MIC, ui::encoger(mic, 8.0 * s), pal().texto);
    e.botones.zona(mic, Accion::Dictar);
    y += alto_caja + 6.0 * s;
    if let Some(estado) = e.dictado.estado(&e.textos) {
        p.texto_color(
            &estado,
            m,
            y,
            12.5 * s,
            if grabando { pal().rojo } else { pal().gris },
        );
        y += 20.0 * s;
    }

    if e.es_tarea() {
        y = pintar_tarea(e, p, m, y, ancho, s, ahora);
    }
    if e.modo == Modo::Pin {
        y = pintar_palabras(e, p, m, y, ancho, s);
    }

    // Los botones: Cancelar y Apuntar (o Enviar).
    y += 10.0 * s;
    let principal = t(
        e,
        match e.modo {
            Modo::Tarea { .. } => "mr-tarea-apuntar",
            Modo::Orden => "mr-ia-mandar",
            Modo::Pin => "mr-pin-pinear",
        },
    );
    let cancelar = t(e, "mr-cancelar");
    let alto_boton = 36.0 * s;
    let wp = p.medir_texto(&principal, 14.0 * s).0 + 36.0 * s;
    let wc = p.medir_texto(&cancelar, 14.0 * s).0 + 28.0 * s;
    let listo = e.hecho(ahora).is_some();
    let caja_p = RectF {
        x: m + ancho - wp,
        y,
        ancho: wp,
        alto: alto_boton,
    };
    ui::boton(
        p,
        &mut e.botones,
        caja_p,
        Accion::Aceptar,
        &principal,
        if listo {
            ui::v2::azul()
        } else {
            crate::v2::color::con_alfa(ui::v2::azul(), 0.25)
        },
        if listo { ui::v2::BLANCO } else { pal().gris },
        14.0 * s,
        s,
    );
    ui::boton(
        p,
        &mut e.botones,
        RectF {
            x: caja_p.x - wc - 8.0 * s,
            y,
            ancho: wc,
            alto: alto_boton,
        },
        Accion::Cancelar,
        &cancelar,
        pal().caja,
        pal().texto,
        14.0 * s,
        s,
    );
    y += alto_boton + m;
    e.alto_contenido = y + e.scroll;
    if let Some((aviso, _)) = &e.aviso {
        ui::aviso(p, aviso, w, marco.alto as f32 + 70.0 * s, s);
    }
}

/// **Que va a salir** con lo escrito, si es una herramienta: «Se abrirá:
/// Temporizador · 5:00» con su tiempo, o solo el nombre. Lo demas es una
/// nota y no hace falta decirlo.
fn que_saldra(e: &Estado) -> Option<String> {
    let texto = e.campo.texto();
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    let nombre = |app| {
        e.textos
            .t(crate::ventana_ajustes::nombre_de_herramienta(app))
    };
    let mut args = fluent_bundle::FluentArgs::new();
    if let Some(d) = crate::pines::herramienta::temporizador_de_la_orden(texto, &e.palabras, ahora)
    {
        let t = tiempos::leer_temporizador(&d);
        args.set("herramienta", nombre(MiniApp::Temporizador));
        args.set("tiempo", tiempos::como_se_lee_corto(t.duracion));
        return Some(e.textos.t_args("mr-pin-sera-tiempo", &args));
    }
    let app = magia::detectar(texto, &e.palabras)?;
    args.set("herramienta", nombre(app));
    Some(e.textos.t_args("mr-pin-sera", &args))
}

/// **Las palabras magicas, a la vista** (el pin de texto): que va a salir,
/// una ficha por herramienta con su palabra mas corta (tocarla la escribe) y
/// un ejemplo con tiempo. Devuelve la `y` de debajo.
fn pintar_palabras(e: &mut Estado, p: &Pintor, m: f32, mut y: f32, ancho: f32, s: f32) -> f32 {
    y += 4.0 * s;
    if let Some(sera) = que_saldra(e) {
        p.texto_color(&sera, m, y, 13.5 * s, ui::puesto());
        y += 24.0 * s;
    }
    p.texto_color(&t(e, "mr-pin-magicas"), m, y, 13.0 * s, pal().gris);
    y += 22.0 * s;
    let fichas: Vec<(String, Accion, bool, bool)> = MiniApp::TODAS
        .into_iter()
        .filter_map(|app| {
            let w = magia::palabra_de_muestra(&e.palabras, app)?;
            let nombre = e
                .textos
                .t(crate::ventana_ajustes::nombre_de_herramienta(app));
            Some((
                format!("{nombre} · {w}"),
                Accion::Palabra(app.indice()),
                false,
                false,
            ))
        })
        .collect();
    if fichas.is_empty() {
        p.texto_color(&t(e, "mr-pin-sin-magicas"), m, y, 13.0 * s, pal().gris);
        y += 20.0 * s;
    } else {
        y = ui::fila_de_fichas(p, &mut e.botones, m, y, ancho, &fichas, 13.0 * s, s);
        y += 8.0 * s;
        p.texto_color(&t(e, "mr-pin-ejemplo"), m, y, 12.5 * s, pal().gris);
        y += 20.0 * s;
    }
    y
}

/// Lo de la tarea: como avisa y, si llama, el dia y la hora. Devuelve la
/// `y` de debajo.
#[allow(clippy::too_many_arguments)] // estado, pintor, sitio, ancho, escala y hora
fn pintar_tarea(
    e: &mut Estado,
    p: &Pintor,
    m: f32,
    mut y: f32,
    ancho: f32,
    s: f32,
    ahora: i64,
) -> f32 {
    y += 6.0 * s;
    p.texto_color(&t(e, "mr-tarea-como-avisa"), m, y, 13.0 * s, pal().gris);
    y += 22.0 * s;
    for n in 1..=3u8 {
        let fila = RectF {
            x: m,
            y,
            ancho,
            alto: 30.0 * s,
        };
        if e.botones.encima(fila) {
            p.rellenar_redondeado(fila, 8.0 * s, crate::v2::velo(0.06));
        }
        let c = (m + 14.0 * s, y + 15.0 * s);
        let puesto = e.tarea.nivel == n;
        p.anillo(
            c,
            8.0 * s,
            1.6 * s,
            if puesto { ui::puesto() } else { pal().gris },
        );
        if puesto {
            p.circulo(c, 4.5 * s, ui::puesto());
        }
        let rotulo = t(e, &format!("mr-tarea-nivel-{n}"));
        let (_, th) = p.medir_texto(&rotulo, 14.0 * s);
        p.texto_color(
            &rotulo,
            m + 32.0 * s,
            y + (30.0 * s - th) / 2.0,
            14.0 * s,
            pal().texto,
        );
        e.botones.zona(fila, Accion::Nivel(n));
        y += 30.0 * s;
    }
    if !e.tarea.necesita_hora() {
        e.fondo_ruedas = 0.0;
        return y;
    }
    y += 8.0 * s;
    p.texto_color(&t(e, "mr-tarea-cuando"), m, y, 13.0 * s, pal().gris);
    y += 22.0 * s;
    let dias = e.tarea.dias_desde_hoy(ahora);
    let hoy = fy::dia_del(ahora);
    let (h, mi) = e.tarea.reloj();
    let otro = if dias > 1 {
        format!("📅 {}", fy::dia(hoy + dias, hoy, &e.fy, false))
    } else {
        "📅 …".to_string()
    };
    let fichas = vec![
        (e.fy.hoy.clone(), Accion::Hoy, dias == 0, false),
        (e.fy.manana.clone(), Accion::Manana, dias == 1, false),
        (otro, Accion::OtroDia, dias > 1, false),
        (format!("🕘 {h:02}:{mi:02}"), Accion::Hora, true, false),
    ];
    y = ui::fila_de_fichas(p, &mut e.botones, m, y, ancho, &fichas, 13.5 * s, s);
    if e.tarea.ruedas {
        y = pintar_ruedas(e, p, m, y + 10.0 * s, ancho, s, ahora);
        e.fondo_ruedas = y + e.scroll + 8.0 * s;
    }
    if e.tarea.hora_pasada(ahora) {
        y += 6.0 * s;
        p.texto_color(&t(e, "mr-tarea-hora-pasada"), m, y, 13.0 * s, pal().rojo);
        y += 20.0 * s;
    }
    y
}

/// **Las tres ruedas**: el dia, la hora y los minutos, que giran.
#[allow(clippy::too_many_arguments)] // estado, pintor, sitio, ancho, escala y hora
fn pintar_ruedas(
    e: &mut Estado,
    p: &Pintor,
    m: f32,
    y: f32,
    ancho: f32,
    s: f32,
    ahora: i64,
) -> f32 {
    let fila = FILA * s;
    let alto = fila * FILAS as f32;
    let medio = FILAS / 2;
    let (w_dia, w_num, hueco) = (150.0 * s, 70.0 * s, 18.0 * s);
    let total = w_dia + 2.0 * w_num + 2.0 * hueco;
    let x0 = m + ((ancho - total) / 2.0).max(0.0);
    e.cajas = [
        Caja::nueva(x0, y, w_dia, alto),
        Caja::nueva(x0 + w_dia + hueco, y, w_num, alto),
        Caja::nueva(x0 + w_dia + w_num + 2.0 * hueco, y, w_num, alto),
    ];
    let (_, hc) = p.medir_texto(":", 20.0 * s);
    p.texto_color(
        ":",
        e.cajas[2].x - hueco / 2.0 - 3.0 * s,
        y + (alto - hc) / 2.0,
        20.0 * s,
        pal().texto,
    );
    let hoy = fy::dia_del(ahora);
    for r in RuedaDeTarea::TODAS {
        let i = indice(r);
        let caja = e.cajas[i];
        let banda = RectF {
            x: caja.x,
            y: caja.y + medio as f32 * fila,
            ancho: caja.ancho,
            alto: fila,
        };
        p.rellenar_redondeado(banda, 10.0 * s, ui::puesto_fondo());
        if e.tarea.teclado_en_ruedas && e.tarea.rueda == r {
            p.trazar(banda, 1.5 * s, ui::puesto());
        }
        let tarea = e.tarea.clone();
        let fy_textos = e.fy.clone();
        let valor = move |k: i32| match tarea.valor(r, k, ahora) {
            None => String::new(),
            Some(ms) => match r {
                RuedaDeTarea::Dia => {
                    let d = fy::dia_del(ms);
                    match d - hoy {
                        0 => fy_textos.hoy.clone(),
                        1 => fy_textos.manana.clone(),
                        _ => fy::dia(d, hoy, &fy_textos, false),
                    }
                }
                RuedaDeTarea::Hora => format!("{:02}", fy::minuto_del_dia(ms) / 60),
                RuedaDeTarea::Minuto => format!("{:02}", fy::minuto_del_dia(ms) % 60),
            },
        };
        let tinta = Color {
            a: 1.0,
            ..pal().texto
        };
        let filas = crate::dialogo_pintado::tambor(
            p,
            caja,
            fila,
            medio,
            &e.giros[i],
            &valor,
            17.0 * s,
            tinta,
        );
        for (k, c) in filas {
            if e.tarea.valor(r, k, ahora).is_none() {
                continue;
            }
            let rc = crate::dialogo_pintado::rect(c);
            if e.botones.encima(rc) {
                p.rellenar_redondeado(rc, 8.0 * s, ui::con_alfa(pal().texto, 0.06));
            }
            e.botones.zona(rc, Accion::Fila(r, k));
        }
    }
    y + alto
}
