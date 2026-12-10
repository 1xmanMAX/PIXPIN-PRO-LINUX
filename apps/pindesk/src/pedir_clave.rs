//! **El dialogo de la contrasena de un archivo** («Este archivo tiene
//! contraseña»), pintado por la app con Direct2D y DirectWrite (15-nov-2026;
//! antes, `pindesk_shell::pedir_clave`, con los controles grises de Windows:
//! el usuario lo llamo «malisimo»). Puerto de `conclave/PuertaConClave.kt`
//! de Android 0.210.
//!
//! Lleva el candado en su circulo, el titulo, el nombre del archivo con el
//! icono de su tipo (recortado por en medio si es largo), el campo de la
//! contrasena con su ojo para verla u ocultarla, el aviso de Bloq Mayus,
//! «Recordar en este equipo» (apagado) y Abrir y Cancelar. Con una
//! contrasena mala **no se cierra**: el campo se pone en rojo y se sacude,
//! dice debajo que no es la buena y se vacia para probar otra. Mientras se
//! prueba, Abrir dice «Abriendo…» con su circulito y no deja tocar nada.
//!
//! Teclado: Intro abre, Escape cancela, Tab y Mayus+Tab recorren el campo,
//! el ojo, el interruptor y los dos botones (con el anillo del foco a la
//! vista), Espacio pulsa lo enfocado; pegar vale (Ctrl+V, Mayus+Insertar),
//! copiar y cortar no. Las letras llegan por `WM_CHAR`, IME incluido:
//! cualquier letra de cualquier idioma.
//!
//! Corre en el hilo que lo llama, con su propio bucle, y vuelve cuando se
//! abre o se cancela: lo llama el hilo de un visor antes de abrir su ventana
//! (`con_clave::puerta`). La prueba de la contrasena va a otro hilo (el de
//! `std::thread::scope`, que vuelve antes que este) para que el circulito
//! gire y la ventana no se quede «sin responder».
//!
//! **La contrasena**: nunca pasa por `tracing`; vive en el bufer fijo de
//! [`pindesk_ui::pedir_clave::Campo`] (sin copias al crecer, a ceros al
//! vaciarse) y lo que se prueba es un `Secreto` que se borra al volver.
//! Tapada se pinta con puntos (circulos, no texto); vista, letra a letra,
//! para que la cache de textos de DirectWrite no guarde la contrasena entera
//! (y esa cache muere con el motor del dialogo al cerrarse).
//!
//! Si no hay con que pintar (sin GPU ni WARP), sale el de los controles de
//! Windows de siempre (`pindesk_shell::pedir_clave`), con lo mismo.

#![forbid(unsafe_code)]

use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use pindesk_geom::Punto;
use pindesk_render::{Pintor, Superficie};
use pindesk_shell::overlay::{EventoOverlay, FormaCursorWin, VentanaOverlay};
use pindesk_ui::dialogo::{self, Caja, Estado, Paleta};
use pindesk_ui::pedir_clave::{self as puro, Accion, Campo, Disposicion, Foco, Respuesta};

use crate::dialogo_pintado::{self as pieza, color, rect};
use crate::overlay::Recursos;

pub use pindesk_shell::pedir_clave::Intento;

/// Los textos del dialogo, ya traducidos.
#[derive(Debug, Clone)]
pub struct Pedido {
    /// «Este archivo tiene contraseña» (titulo de la ventana y cabecera).
    pub titulo: String,
    /// «Escribe la contraseña para abrirlo.»
    pub subtitulo: String,
    /// El nombre del archivo.
    pub nombre: String,
    /// «Contraseña»: la invitacion del campo vacio.
    pub contrasena: String,
    /// «Mostrar la contraseña» (el dialogo de Windows de reserva).
    pub mostrar: String,
    /// «Recordar en este equipo».
    pub recordar: String,
    pub abrir: String,
    pub cancelar: String,
    /// «La contraseña no es correcta. Prueba otra vez.»
    pub mala: String,
    pub abriendo: String,
    /// «Bloq Mayús está activado».
    pub mayusculas: String,
}

/// Lo que se puede pulsar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zona {
    Campo,
    Ojo,
    Recordar,
    Abrir,
    Cancelar,
}

/// Lo que dura la animacion del interruptor.
const INTERRUPTOR_MS: f32 = 140.0;
/// Doble clic en el campo: todo elegido.
const DOBLE_CLIC: Duration = Duration::from_millis(500);
/// El paso de los puntos que tapan la contrasena y su radio (logicos).
const PUNTO_PASO: f32 = 10.0;
const PUNTO_RADIO: f32 = 3.4;

/// **Todo lo del dialogo** menos la ventana: si el dispositivo grafico se
/// pierde y la ventana se vuelve a abrir, sigue lo escrito.
struct Dialogo {
    campo: Campo,
    ver: bool,
    recordar: bool,
    /// Por donde va la perilla del interruptor (0 apagado, 1 puesto).
    recordar_t: f32,
    foco: Foco,
    /// El ultimo movimiento del foco fue con el teclado: se ensena el anillo.
    teclado: bool,
    /// La contrasena era mala: campo en rojo y el aviso debajo, hasta que se
    /// escriba otra.
    mala: bool,
    sacudida: Option<Instant>,
    /// La ultima vez que se toco el campo (la rayita cuenta desde aqui).
    tocado: Instant,
    /// Desde cuando se esta probando (`None`: no se prueba).
    probando: Option<Instant>,
    raton: (f32, f32),
    pulsado: Option<Zona>,
    eligiendo: bool,
    ultimo_clic: Option<Instant>,
    /// Lo que se corre el texto del campo para que se vea la rayita.
    corrido: f32,
    /// Lo que dejo el ultimo pintado para los clics: donde empieza el texto
    /// (ya corrido) y el ancho de cada letra.
    origen_x: f32,
    anchos: Vec<f32>,
    /// Donde quedo la rayita (para el IME).
    rayita: (f32, f32),
    bloq_mayus: bool,
    /// Como acabo: `Some(true)` abierto, `Some(false)` cancelado o sin abrir.
    fin: Option<bool>,
    anterior: Instant,
    /// Los colores con que se pinta (los del tema de ahora).
    paleta: Paleta,
}

impl Dialogo {
    fn nuevo() -> Self {
        let ahora = Instant::now();
        Dialogo {
            campo: Campo::nuevo(),
            ver: false,
            recordar: false,
            recordar_t: 0.0,
            foco: Foco::Campo,
            teclado: false,
            mala: false,
            sacudida: None,
            tocado: ahora,
            probando: None,
            raton: (-1.0, -1.0),
            pulsado: None,
            eligiendo: false,
            ultimo_clic: None,
            corrido: 0.0,
            origen_x: 0.0,
            anchos: Vec::new(),
            rayita: (0.0, 0.0),
            bloq_mayus: false,
            fin: None,
            anterior: ahora,
            paleta: Paleta::actual(),
        }
    }

    fn zona(&self, d: &Disposicion, p: (f32, f32)) -> Option<Zona> {
        // El ojo antes que el campo: esta dentro de el.
        [
            (d.ojo, Zona::Ojo),
            (d.campo, Zona::Campo),
            (d.recordar, Zona::Recordar),
            (d.abrir, Zona::Abrir),
            (d.cancelar, Zona::Cancelar),
        ]
        .into_iter()
        .find(|(c, _)| c.contiene(p))
        .map(|(_, z)| z)
    }

    /// Lo escrito cambio: el aviso de la mala se va (como antes con
    /// `EN_CHANGE`) y la rayita se enciende.
    fn cambio(&mut self) {
        self.mala = false;
        self.tocado = Instant::now();
    }

    fn indice_en(&self, x: f32) -> usize {
        puro::indice_en_x(&self.anchos, x - self.origen_x)
    }

    /// Algo se anima: hay que volver a pintar pronto.
    fn animando(&self, ahora: Instant) -> bool {
        let objetivo = if self.recordar { 1.0 } else { 0.0 };
        self.probando.is_some()
            || (self.recordar_t - objetivo).abs() > f32::EPSILON
            || self
                .sacudida
                .is_some_and(|s| ahora.duration_since(s).as_millis() < puro::SACUDIDA_MS)
    }
}

/// **Pide la contrasena** y la prueba con `probar(contrasena, recordar)`
/// hasta que abra o se cancele. `true` si se abrio. `probar` corre en otro
/// hilo mientras el dialogo ensena «Abriendo…» (de ahi el `Send`).
pub fn pedir(p: &Pedido, probar: &mut (dyn FnMut(&str, bool) -> Intento + Send)) -> bool {
    let mut st = Dialogo::nuevo();
    let hecho = crate::dispositivo_perdido::con_recursos("pedir clave", |r| {
        if st.fin.is_some() {
            return Ok(());
        }
        abrir_ventana(r, p, &mut st, probar)
    });
    match (hecho, st.fin) {
        (_, Some(abierto)) => abierto,
        (Err(e), None) => {
            // Sin con que pintar: el de Windows de siempre.
            tracing::warn!(
                ?e,
                "contraseña de archivo: sin dialogo pintado, el de Windows"
            );
            drop(st);
            let reserva = pindesk_shell::pedir_clave::Pedido {
                titulo: p.titulo.clone(),
                nombre: p.nombre.clone(),
                contrasena: p.contrasena.clone(),
                mostrar: p.mostrar.clone(),
                recordar: p.recordar.clone(),
                abrir: p.abrir.clone(),
                cancelar: p.cancelar.clone(),
                mala: p.mala.clone(),
                abriendo: p.abriendo.clone(),
            };
            pindesk_shell::pedir_clave::pedir(&reserva, probar)
        }
        (Ok(()), None) => false,
    }
}

/// El monitor de un punto, o el principal.
fn monitor_en(
    monitores: &pindesk_geom::monitores::DisposicionMonitores,
    p: Punto,
) -> Option<pindesk_geom::monitores::Monitor> {
    monitores
        .monitor_en(p)
        .or_else(|| monitores.principal())
        .cloned()
}

fn tamano(d: &Disposicion) -> (u32, u32) {
    (d.ventana.0.ceil() as u32, d.ventana.1.ceil() as u32)
}

/// La ventana y su bucle, con los recursos de este hilo.
fn abrir_ventana(
    recursos: &Recursos,
    p: &Pedido,
    st: &mut Dialogo,
    probar: &mut (dyn FnMut(&str, bool) -> Intento + Send),
) -> Result<()> {
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    // Centrado sobre la ventana que tenia delante el usuario al pedirlo (la
    // del chat, la carpeta...), o en su monitor.
    let padre = pindesk_shell::overlay::rect_si_se_ve(pindesk_shell::overlay::ventana_delante());
    let centro = padre
        .map(|r| Punto {
            x: r.x + r.ancho as i32 / 2,
            y: r.y + r.alto as i32 / 2,
        })
        .unwrap_or_else(pindesk_shell::overlay::raton_en_pantalla);
    let monitor = monitor_en(&monitores, centro).context("sin monitor")?;
    let mut d = puro::disponer(monitor.escala_por_cien as f32 / 100.0);
    let (w, h) = tamano(&d);
    let (x, y) = puro::colocar(padre, monitor.area_trabajo, w, h);
    let mut marco = pindesk_geom::Rect {
        x,
        y,
        ancho: w,
        alto: h,
    };
    let mut ventana = VentanaOverlay::nueva_normal(marco, &p.titulo).context("sin ventana")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(&motor, &recursos.d3d(), ventana.handle(), w, h)
        .context("sin superficie")?;
    // Encima, como el de antes: se abre sin ventana del visor detras y
    // quedar tapado es perderlo.
    ventana.poner_siempre_encima(true);
    ventana.mostrar();
    ventana.enfocar();
    poner_arrastre(&ventana, &d);

    let mut pintar = true;
    loop {
        pindesk_shell::overlay::bombear_pendientes();
        ventana.seguir_sitio(&mut marco);
        let mut abrir = false;
        for (hv, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if hv != ventana.handle() {
                continue;
            }
            pintar = true;
            match ev {
                EventoOverlay::Cerrar => {
                    if recursos.perdido().is_some() {
                        // Se cierra porque se perdio la GPU: `con_recursos`
                        // la vuelve a abrir con lo escrito.
                        return Ok(());
                    }
                    st.fin = Some(false);
                }
                EventoOverlay::CambioDpi => {
                    let c = Punto {
                        x: marco.x + marco.ancho as i32 / 2,
                        y: marco.y + marco.alto as i32 / 2,
                    };
                    if let Some(m) = monitor_en(&monitores, c) {
                        d = puro::disponer(m.escala_por_cien as f32 / 100.0);
                        let (w, h) = tamano(&d);
                        marco.ancho = w;
                        marco.alto = h;
                        ventana.mover(marco);
                        let _ = superficie.redimensionar(w, h);
                        poner_arrastre(&ventana, &d);
                    }
                }
                EventoOverlay::RatonMovido(q) => {
                    st.raton = ((q.x - marco.x) as f32, (q.y - marco.y) as f32);
                    if st.eligiendo {
                        let i = st.indice_en(st.raton.0);
                        st.campo.ir_a(i, true);
                        st.tocado = Instant::now();
                    }
                    let sobre_texto = d.campo.contiene(st.raton) && !d.ojo.contiene(st.raton);
                    ventana.poner_cursor(if sobre_texto && st.probando.is_none() {
                        FormaCursorWin::Texto
                    } else {
                        FormaCursorWin::Flecha
                    });
                }
                EventoOverlay::BotonPulsado(q) => {
                    st.raton = ((q.x - marco.x) as f32, (q.y - marco.y) as f32);
                    if st.probando.is_some() {
                        continue;
                    }
                    st.teclado = false;
                    st.pulsado = st.zona(&d, st.raton);
                    if st.pulsado == Some(Zona::Campo) {
                        st.foco = Foco::Campo;
                        let ahora = Instant::now();
                        if st
                            .ultimo_clic
                            .is_some_and(|t| ahora.duration_since(t) < DOBLE_CLIC)
                        {
                            st.campo.elegir_todo();
                            st.ultimo_clic = None;
                        } else {
                            let i = st.indice_en(st.raton.0);
                            st.campo.ir_a(i, false);
                            st.eligiendo = true;
                            st.ultimo_clic = Some(ahora);
                        }
                        st.tocado = ahora;
                        ventana.capturar_raton();
                    }
                }
                EventoOverlay::BotonSoltado(q) => {
                    st.raton = ((q.x - marco.x) as f32, (q.y - marco.y) as f32);
                    if st.eligiendo {
                        st.eligiendo = false;
                        ventana.soltar_raton();
                    }
                    let soltado = st.zona(&d, st.raton);
                    if let Some(z) = st.pulsado.take().filter(|z| Some(*z) == soltado)
                        && st.probando.is_none()
                    {
                        match z {
                            Zona::Campo => {}
                            Zona::Ojo => {
                                st.ver = !st.ver;
                                st.foco = Foco::Campo;
                            }
                            Zona::Recordar => st.recordar = !st.recordar,
                            Zona::Abrir => abrir = true,
                            Zona::Cancelar => st.fin = Some(false),
                        }
                    }
                }
                // Con Alt, las de Windows (Alt+F4 llega como `Cerrar`).
                EventoOverlay::Tecla {
                    vk,
                    shift,
                    ctrl,
                    alt: false,
                } => {
                    let ocupado = st.probando.is_some();
                    match puro::tecla(st.foco, vk, shift, ctrl, ocupado) {
                        Some(Accion::Abrir) => abrir = true,
                        Some(Accion::Cancelar) => st.fin = Some(false),
                        Some(Accion::AlternarOjo) => st.ver = !st.ver,
                        Some(Accion::AlternarRecordar) => st.recordar = !st.recordar,
                        Some(Accion::Enfocar(f)) => {
                            st.foco = f;
                            st.teclado = true;
                            st.tocado = Instant::now();
                        }
                        Some(Accion::AlCampo) => match st.campo.tecla(vk, shift, ctrl) {
                            Respuesta::Cambiada => st.cambio(),
                            Respuesta::Movida => st.tocado = Instant::now(),
                            Respuesta::Pegar => {
                                if pegar(&mut st.campo) {
                                    st.cambio();
                                }
                            }
                            Respuesta::NoEsMia => {}
                        },
                        None => {}
                    }
                }
                // Escribir con el foco en otro sitio lo lleva al campo (menos
                // el espacio, que pulsa lo enfocado).
                EventoOverlay::Caracter(c)
                    if st.probando.is_none()
                        && (st.foco == Foco::Campo || c != ' ')
                        && st.campo.escribir(c) =>
                {
                    st.foco = Foco::Campo;
                    st.cambio();
                }
                _ => {}
            }
        }
        if st.fin.is_some() {
            break;
        }
        if abrir && !st.campo.is_empty() && st.probando.is_none() {
            st.fin = probar_ahora(&ventana, &superficie, recursos, &d, p, st, probar);
            if st.fin.is_some() {
                break;
            }
            pintar = true;
        }
        let ahora = Instant::now();
        let mayus = pindesk_shell::entrada::bloq_mayus_puesto();
        if mayus != st.bloq_mayus {
            st.bloq_mayus = mayus;
            pintar = true;
        }
        pintar |= st.animando(ahora);
        if pintar {
            pintar_fotograma(&superficie, recursos, &d, p, st);
            if st.foco == Foco::Campo {
                ventana.poner_posicion_ime(Punto {
                    x: st.rayita.0 as i32,
                    y: st.rayita.1 as i32,
                });
            }
            pintar = false;
        }
        // Hasta cuando dormir: lo que se anima, el parpadeo de la rayita o
        // medio segundo (Bloq Mayus y el tema de Windows se miran asi).
        let espera = if st.animando(Instant::now()) {
            16
        } else if st.foco == Foco::Campo {
            let (_, siguiente) = puro::rayita(st.tocado.elapsed().as_millis());
            if siguiente.is_some() {
                pintar = true;
            }
            siguiente.unwrap_or(500).min(500)
        } else {
            500
        };
        pindesk_shell::overlay::esperar_eventos(Some(espera));
        // El tema (Aurora de dia o de noche, o quitarlo) pudo cambiar.
        let pal = Paleta::actual();
        if pal != st.paleta {
            st.paleta = pal;
            pintar = true;
        }
    }
    Ok(())
}

/// Le dice a Windows que la cabecera arrastra la ventana.
fn poner_arrastre(ventana: &VentanaOverlay, d: &Disposicion) {
    let a = d.arrastre;
    ventana.poner_arrastre(
        vec![pindesk_geom::marco_vivo::cubrir(a.x, a.y, a.ancho, a.alto)],
        Vec::new(),
    );
}

/// Ctrl+V: lo del portapapeles al campo, y la copia leida a ceros.
fn pegar(campo: &mut Campo) -> bool {
    use pindesk_codec::portapapeles::ContenidoPortapapeles as C;
    let Some(C::Texto(t)) = pindesk_codec::portapapeles::leer() else {
        return false;
    };
    let cambio = campo.pegar(&t);
    let mut b = t.into_bytes();
    b.fill(0);
    std::hint::black_box(&mut b);
    cambio
}

/// **Prueba lo escrito** en otro hilo mientras gira el circulito. Devuelve
/// como acaba el dialogo (`None`: era mala, sigue abierto).
fn probar_ahora(
    ventana: &VentanaOverlay,
    superficie: &Superficie,
    recursos: &Recursos,
    d: &Disposicion,
    p: &Pedido,
    st: &mut Dialogo,
    probar: &mut (dyn FnMut(&str, bool) -> Intento + Send),
) -> Option<bool> {
    st.probando = Some(Instant::now());
    st.pulsado = None;
    st.eligiendo = false;
    ventana.poner_cursor(FormaCursorWin::Flecha);
    let secreto = st.campo.secreto();
    let recordar = st.recordar;
    let resultado = std::thread::scope(|s| {
        let hilo = std::thread::Builder::new()
            .name("probar-clave".into())
            .spawn_scoped(s, || {
                let _com = pindesk_shell::ComDelHilo::iniciar();
                probar(&secreto, recordar)
            });
        let hilo = match hilo {
            Ok(h) => h,
            Err(e) => {
                tracing::warn!(?e, "no se pudo lanzar el hilo de probar la contraseña");
                return Intento::Fin;
            }
        };
        while !hilo.is_finished() {
            pindesk_shell::overlay::bombear_pendientes();
            // Mientras, solo se pinta: lo que llegue (teclas, clics, cerrar)
            // se descarta, como el dialogo de antes con todo desactivado.
            let _ = pindesk_shell::overlay::tomar_eventos_pendientes();
            pintar_fotograma(superficie, recursos, d, p, st);
            pindesk_shell::overlay::esperar_eventos(Some(16));
        }
        hilo.join().unwrap_or_else(|_| {
            tracing::warn!("el hilo de probar la contraseña se cayo");
            Intento::Fin
        })
    });
    // La contrasena fuera de la memoria en cuanto se probo.
    drop(secreto);
    st.probando = None;
    match resultado {
        Intento::Abierto => Some(true),
        Intento::Fin => Some(false),
        Intento::Mala => {
            st.campo.vaciar();
            st.corrido = 0.0;
            st.mala = true;
            st.foco = Foco::Campo;
            st.teclado = false;
            st.tocado = Instant::now();
            st.sacudida = (!pindesk_ui::ahorro::ahorra(pindesk_ui::ahorro::Ahorro::ANIMACIONES))
                .then(Instant::now);
            None
        }
    }
}

fn pintar_fotograma(
    superficie: &Superficie,
    recursos: &Recursos,
    d: &Disposicion,
    p: &Pedido,
    st: &mut Dialogo,
) {
    let motor = recursos.motor();
    // La perilla del interruptor hacia donde toca.
    let ahora = Instant::now();
    let dt = ahora.duration_since(st.anterior).as_secs_f32() * 1000.0;
    st.anterior = ahora;
    let objetivo = if st.recordar { 1.0 } else { 0.0 };
    let paso = if pindesk_ui::ahorro::ahorra(pindesk_ui::ahorro::Ahorro::ANIMACIONES) {
        1.0
    } else {
        (dt / INTERRUPTOR_MS).min(1.0)
    };
    st.recordar_t += (objetivo - st.recordar_t).clamp(-paso, paso);
    let pal = st.paleta;
    if let Ok(destino) = superficie.empezar(&motor) {
        let _ = motor.dibujar(&destino, |pintor: &Pintor| pintar(pintor, d, &pal, p, st));
        let _ = superficie.presentar();
    }
}

/// **El dialogo entero**, en su estado.
fn pintar(g: &Pintor, d: &Disposicion, pal: &Paleta, p: &Pedido, st: &mut Dialogo) {
    let e = d.escala;
    let ocupado = st.probando.is_some();
    g.limpiar_transparente();
    pieza::tarjeta(g, pal, d.tarjeta, e);

    // La cabecera: el candado en su circulo, el titulo y el subtitulo.
    let (cx, cy) = d.candado.centro();
    g.circulo((cx, cy), d.candado.ancho / 2.0, color(pal.halo, 1.0));
    candado(
        g,
        (cx, cy),
        e,
        color(pal.sobre_halo, 1.0),
        color(pal.halo, 1.0),
    );
    pieza::centrado(
        g,
        &p.titulo,
        d.tarjeta,
        d.titulo_y,
        dialogo::LETRA_TITULO * e,
        Some(&pieza::negrita()),
        color(pal.texto, 1.0),
    );
    pieza::centrado(
        g,
        &p.subtitulo,
        d.tarjeta,
        d.subtitulo_y,
        dialogo::LETRA_CUERPO * e,
        None,
        color(pal.tenue, 1.0),
    );
    ficha_del_archivo(g, d, pal, &p.nombre);

    // El campo, sacudido si toca.
    let dx = st
        .sacudida
        .map(|s| puro::sacudida(s.elapsed().as_millis()) * e)
        .unwrap_or(0.0);
    campo(g, d, pal, p, st, dx);

    // Debajo del campo: lo que fallo o, si no, Bloq Mayus.
    let linea = if st.mala {
        Some((&p.mala, pal.error, Marca::Error))
    } else if st.bloq_mayus && !ocupado {
        Some((&p.mayusculas, pal.aviso, Marca::Mayus))
    } else {
        None
    };
    if let Some((texto, tinta, marca)) = linea {
        let tam = dialogo::LETRA_NOTA * e;
        let (_, h) = g.medir_texto(texto, tam);
        let lado = 14.0 * e;
        let x = d.campo.x + 2.0 * e + dx;
        let medio = d.mensaje_y + h / 2.0;
        match marca {
            Marca::Error => aviso_redondo(g, (x + lado / 2.0, medio), lado / 2.0, e, tinta, pal),
            Marca::Mayus => flecha_mayus(g, (x + lado / 2.0, medio), lado, e, color(tinta, 1.0)),
        }
        g.texto(
            texto,
            x + lado + 6.0 * e,
            d.mensaje_y,
            tam,
            color(tinta, 1.0),
        );
    }

    // «Recordar en este equipo».
    let encima = |c: Caja| c.contiene(st.raton) && !ocupado;
    let estado_recordar = Estado::de(
        ocupado,
        st.pulsado == Some(Zona::Recordar),
        encima(d.recordar),
    );
    pieza::interruptor(
        g,
        pal,
        d.interruptor,
        st.recordar_t,
        estado_recordar,
        st.foco == Foco::Recordar && st.teclado && !ocupado,
        e,
    );
    let tam = dialogo::LETRA_CUERPO * e;
    let (_, h) = g.medir_texto(&p.recordar, tam);
    let tinta = color(
        pal.texto,
        if ocupado {
            dialogo::OPACIDAD_APAGADO
        } else {
            1.0
        },
    );
    g.texto(
        &p.recordar,
        d.interruptor.derecha() + 12.0 * e,
        d.interruptor.y + (d.interruptor.alto - h) / 2.0,
        tam,
        tinta,
    );

    // Los botones.
    let vacio = st.campo.is_empty();
    pieza::boton(
        g,
        pal,
        d.abrir,
        if ocupado { &p.abriendo } else { &p.abrir },
        true,
        if ocupado {
            Estado::Normal
        } else {
            Estado::de(
                vacio,
                st.pulsado == Some(Zona::Abrir) && encima(d.abrir),
                encima(d.abrir),
            )
        },
        st.foco == Foco::Abrir && st.teclado && !ocupado,
        e,
        st.probando.map(|t| t.elapsed().as_millis()),
    );
    pieza::boton(
        g,
        pal,
        d.cancelar,
        &p.cancelar,
        false,
        Estado::de(
            ocupado,
            st.pulsado == Some(Zona::Cancelar) && encima(d.cancelar),
            encima(d.cancelar),
        ),
        st.foco == Foco::Cancelar && st.teclado && !ocupado,
        e,
        None,
    );
}

#[derive(Clone, Copy)]
enum Marca {
    Error,
    Mayus,
}

/// **El campo de la contrasena**: su borde (foco, rojo si era mala), los
/// puntos o las letras, lo elegido, la rayita, el ojo y el aviso de Bloq
/// Mayus si la linea de debajo ya la ocupa el error.
fn campo(g: &Pintor, d: &Disposicion, pal: &Paleta, p: &Pedido, st: &mut Dialogo, dx: f32) {
    let e = d.escala;
    let ocupado = st.probando.is_some();
    let c = d.campo.mover(dx, 0.0);
    let radio = dialogo::RADIO_CONTROL * e;
    let enfocado = matches!(st.foco, Foco::Campo | Foco::Ojo) && !ocupado;
    let alfa = if ocupado {
        dialogo::OPACIDAD_APAGADO
    } else {
        1.0
    };
    // El halo de fuera (foco o error) y el borde.
    let (borde, grosor) = if st.mala {
        (pal.error, 2.0 * e)
    } else if enfocado {
        (pal.foco, 2.0 * e)
    } else if c.contiene(st.raton) && !ocupado {
        (pal.texto, 1.0 * e)
    } else {
        (pal.campo_borde, 1.0 * e)
    };
    if (enfocado || st.mala) && !ocupado {
        let halo = c.crecer(3.0 * e);
        g.rellenar_redondeado(rect(halo), radio + 3.0 * e, color(borde, 0.18));
    }
    pieza::con_filete(
        g,
        c,
        radio,
        color(pal.campo, 1.0),
        color(borde, alfa),
        grosor.max(1.0),
    );

    // Lo escrito.
    let t = d.texto.mover(dx, 0.0);
    let tam = dialogo::LETRA_CAMPO * e;
    let letras = st.campo.letras();
    st.anchos.clear();
    if st.ver {
        for l in letras {
            let mut b = [0u8; 4];
            st.anchos.push(g.medir_texto(l.encode_utf8(&mut b), tam).0);
        }
    } else {
        st.anchos.resize(letras.len(), PUNTO_PASO * e);
    }
    let total: f32 = st.anchos.iter().sum();
    let rayita_x: f32 = st.anchos[..st.campo.cursor()].iter().sum();
    st.corrido = puro::corrido(rayita_x, total, t.ancho, st.corrido);
    st.origen_x = t.x - st.corrido;
    let (_, alto_linea) = g.medir_texto("Ag", tam);
    let y_texto = t.y + (t.alto - alto_linea) / 2.0;
    g.empujar_recorte(rect(Caja::nueva(
        t.x - 2.0 * e,
        c.y,
        t.ancho + 4.0 * e,
        c.alto,
    )));
    if letras.is_empty() {
        g.texto(
            &p.contrasena,
            t.x,
            y_texto,
            tam,
            color(pal.invitacion, alfa),
        );
    } else {
        if let Some((a, b)) = st.campo.eleccion() {
            let x0: f32 = st.anchos[..a].iter().sum();
            let x1: f32 = st.anchos[..b].iter().sum();
            g.rellenar_redondeado(
                rect(Caja::nueva(
                    st.origen_x + x0,
                    y_texto - 1.0 * e,
                    x1 - x0,
                    alto_linea + 2.0 * e,
                )),
                3.0 * e,
                color(pal.seleccion, if enfocado { 1.0 } else { 0.5 }),
            );
        }
        let tinta = color(pal.texto, alfa);
        let mut x = st.origen_x;
        for (l, w) in letras.iter().zip(&st.anchos) {
            if x + w >= t.x - 2.0 * e && x <= t.derecha() + 2.0 * e {
                if st.ver {
                    let mut b = [0u8; 4];
                    g.texto(l.encode_utf8(&mut b), x, y_texto, tam, tinta);
                } else {
                    g.circulo((x + w / 2.0, t.y + t.alto / 2.0), PUNTO_RADIO * e, tinta);
                }
            }
            x += w;
        }
    }
    // La rayita.
    let rx = st.origen_x + rayita_x;
    st.rayita = (rx, y_texto);
    if st.foco == Foco::Campo && !ocupado && st.campo.eleccion().is_none() {
        let (se_ve, _) = puro::rayita(st.tocado.elapsed().as_millis());
        if se_ve {
            g.rellenar(
                rect(Caja::nueva(
                    rx.round() - 0.5 * e,
                    y_texto,
                    1.5 * e,
                    alto_linea,
                )),
                color(pal.texto, 1.0),
            );
        }
    }
    g.soltar_recorte();

    // Bloq Mayus dentro del campo, si la linea de debajo dice el error.
    if st.bloq_mayus && st.mala && !ocupado {
        let m = d.mayus.mover(dx, 0.0);
        g.circulo(m.centro(), m.ancho / 2.0, color(pal.aviso, 0.16));
        flecha_mayus(g, m.centro(), m.ancho * 0.6, e, color(pal.aviso, 1.0));
    }

    // El ojo.
    let ojo = d.ojo.mover(dx, 0.0);
    let estado = Estado::de(
        ocupado,
        st.pulsado == Some(Zona::Ojo) && ojo.contiene(st.raton),
        ojo.contiene(st.raton),
    );
    if let Some(v) = dialogo::velo_de_icono(pal, estado) {
        g.rellenar_redondeado(rect(ojo), 8.0 * e, color(v, 1.0));
    }
    let tinta = if matches!(estado, Estado::Encima | Estado::Pulsado) {
        pal.texto
    } else {
        pal.tenue
    };
    ojo_icono(g, ojo.centro(), e, color(tinta, alfa), st.ver);
    if st.foco == Foco::Ojo && st.teclado && !ocupado {
        pieza::anillo_de_foco(g, pal, ojo, 8.0 * e, e);
    }
}

/// **La ficha del archivo**: el icono de su tipo (el color de su familia con
/// la extension encima) y el nombre recortado por en medio, centrada.
fn ficha_del_archivo(g: &Pintor, d: &Disposicion, pal: &Paleta, nombre: &str) {
    let e = d.escala;
    let tam = dialogo::LETRA_CUERPO * e;
    let lado = 24.0 * e;
    let (pi, hueco, pd) = (6.0 * e, 10.0 * e, 14.0 * e);
    let max = d.ficha.ancho - pi - lado - hueco - pd;
    let corto = puro::elipsis_en_medio(nombre, max, |s| g.medir_texto(s, tam).0);
    let (w, h) = g.medir_texto(&corto, tam);
    let ancho = pi + lado + hueco + w + pd;
    let f = Caja::nueva(
        d.ficha.x + (d.ficha.ancho - ancho) / 2.0,
        d.ficha.y,
        ancho,
        d.ficha.alto,
    );
    g.rellenar_redondeado(rect(f), f.alto / 2.0, color(pal.chip, 1.0));
    // El icono del tipo.
    let familia = pindesk_ui::color_de_extension::de(nombre);
    let icono = Caja::nueva(f.x + pi, f.y + (f.alto - lado) / 2.0, lado, lado);
    g.rellenar_redondeado(rect(icono), 6.0 * e, color(familia.color, 1.0));
    let rotulo = pindesk_ui::color_de_extension::rotulo(nombre).to_uppercase();
    if !rotulo.is_empty() {
        let letra = pieza::negrita();
        let mut t = 8.0 * e;
        let mut medida = g.medir_con_letra(&rotulo, t, pindesk_render::letras::SIN_PARTIR, &letra);
        if medida.0 > lado - 4.0 * e {
            t *= (lado - 4.0 * e) / medida.0;
            medida = g.medir_con_letra(&rotulo, t, pindesk_render::letras::SIN_PARTIR, &letra);
        }
        let tinta = pindesk_ui::color_de_extension::tinta(familia.texto_oscuro);
        g.texto_con_letra(
            &rotulo,
            icono.x + (lado - medida.0) / 2.0,
            icono.y + (lado - medida.1) / 2.0,
            t,
            pindesk_render::letras::SIN_PARTIR,
            &letra,
            color(tinta, 1.0),
        );
    }
    g.texto(
        &corto,
        icono.derecha() + hueco,
        f.y + (f.alto - h) / 2.0,
        tam,
        color(pal.texto, 1.0),
    );
}

/// El candado de la cabecera, centrado en `c`.
fn candado(
    g: &Pintor,
    c: (f32, f32),
    e: f32,
    tinta: pindesk_render::Color,
    fondo: pindesk_render::Color,
) {
    let (cuerpo_w, cuerpo_h) = (20.0 * e, 15.0 * e);
    let arriba = c.1 - 2.0 * e;
    // El arco: dos patas y media vuelta por arriba.
    let r = 5.5 * e;
    let grosor = 2.4 * e;
    let mut v = vec![(c.0 - r, arriba + 1.0 * e)];
    v.extend(dialogo::arco(
        (c.0, arriba - 5.0 * e),
        r,
        std::f32::consts::PI,
        std::f32::consts::PI,
        16,
    ));
    v.push((c.0 + r, arriba + 1.0 * e));
    g.polilinea(&v, grosor, tinta);
    let cuerpo = Caja::nueva(c.0 - cuerpo_w / 2.0, arriba, cuerpo_w, cuerpo_h);
    g.rellenar_redondeado(rect(cuerpo), 4.0 * e, tinta);
    // El ojo de la cerradura, del color de detras.
    let ojo = (c.0, arriba + 6.0 * e);
    g.circulo(ojo, 2.2 * e, fondo);
    g.rellenar_redondeado(
        rect(Caja::nueva(ojo.0 - 1.0 * e, ojo.1, 2.0 * e, 5.0 * e)),
        1.0 * e,
        fondo,
    );
}

/// El ojo del campo: abierto mientras esta tapada (pulsarlo la ensena) y
/// tachado mientras se ve (pulsarlo la tapa), como el de Windows y Edge.
fn ojo_icono(g: &Pintor, c: (f32, f32), e: f32, tinta: pindesk_render::Color, tachado: bool) {
    let (w, h) = (9.0 * e, 5.6 * e);
    let grosor = 1.6 * e;
    let pasos = 14;
    let mut v = Vec::with_capacity(2 * pasos + 3);
    for i in 0..=pasos {
        let t = i as f32 / pasos as f32;
        let x = c.0 - w + 2.0 * w * t;
        v.push((x, c.1 - h * (std::f32::consts::PI * t).sin()));
    }
    for i in (0..=pasos).rev() {
        let t = i as f32 / pasos as f32;
        let x = c.0 - w + 2.0 * w * t;
        v.push((x, c.1 + h * (std::f32::consts::PI * t).sin()));
    }
    g.polilinea(&v, grosor, tinta);
    g.anillo(c, 2.4 * e, grosor, tinta);
    if tachado {
        g.linea(
            (c.0 - w * 0.85, c.1 + h * 1.3),
            (c.0 + w * 0.85, c.1 - h * 1.3),
            grosor,
            tinta,
        );
    }
}

/// La flecha de Bloq Mayus (⇪), en una caja de `lado`.
fn flecha_mayus(g: &Pintor, c: (f32, f32), lado: f32, e: f32, tinta: pindesk_render::Color) {
    let s = lado / 14.0;
    let grosor = 1.4 * e;
    let p = |x: f32, y: f32| (c.0 + x * s, c.1 + y * s);
    let flecha = [
        p(0.0, -6.0),
        p(5.5, 0.0),
        p(2.5, 0.0),
        p(2.5, 2.5),
        p(-2.5, 2.5),
        p(-2.5, 0.0),
        p(-5.5, 0.0),
        p(0.0, -6.0),
    ];
    g.polilinea(&flecha, grosor, tinta);
    g.linea(p(-2.5, 5.5), p(2.5, 5.5), grosor, tinta);
}

/// El circulito con «!» de lo que fallo.
fn aviso_redondo(g: &Pintor, c: (f32, f32), r: f32, e: f32, tinta: u32, pal: &Paleta) {
    g.circulo(c, r, color(tinta, 1.0));
    let fondo = color(pal.tarjeta, 1.0);
    g.rellenar_redondeado(
        rect(Caja::nueva(
            c.0 - 0.8 * e,
            c.1 - r * 0.55,
            1.6 * e,
            r * 0.65,
        )),
        0.8 * e,
        fondo,
    );
    g.circulo((c.0, c.1 + r * 0.45), 0.95 * e, fondo);
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_store::{Catalogo, Idioma};

    fn pedido() -> Pedido {
        let t = Catalogo::nuevo(Idioma::Espanol);
        Pedido {
            titulo: t.t("clave-titulo"),
            subtitulo: t.t("clave-subtitulo"),
            nombre: "Presupuesto de la obra — calle Mayor 14 (revisión final).pdf".into(),
            contrasena: t.t("clave-contrasena"),
            mostrar: t.t("clave-mostrar"),
            recordar: t.t("clave-recordar"),
            abrir: t.t("clave-abrir"),
            cancelar: t.t("clave-cancelar"),
            mala: t.t("clave-mala"),
            abriendo: t.t("clave-abriendo"),
            mayusculas: t.t("clave-mayusculas"),
        }
    }

    #[test]
    fn los_textos_del_dialogo_estan_en_todos_los_idiomas() {
        for idioma in Idioma::TODOS {
            let t = Catalogo::nuevo(idioma);
            for clave in [
                "clave-titulo",
                "clave-subtitulo",
                "clave-contrasena",
                "clave-recordar",
                "clave-mayusculas",
                "clave-mala",
                "clave-abriendo",
            ] {
                assert!(t.traducida(clave), "{clave} en {idioma:?}");
            }
        }
    }

    /// **El dialogo pintado de verdad**, en cada estado y tema, a PNG en
    /// `PINDESK_MUESTRAS` (o la carpeta temporal): la maqueta HTML del
    /// rediseño se hizo con estas mismas medidas.
    #[test]
    #[ignore = "necesita GPU; genera PNG para mirarlos"]
    fn muestras_del_dialogo() {
        let p = pedido();
        let d = puro::disponer(1.5);
        let (w, h) = tamano(&d);
        let casos: [(&str, Paleta, fn(&mut Dialogo)); 7] = [
            ("clave-vacio", Paleta::CLASICA, |_| {}),
            ("clave-escribiendo", Paleta::CLASICA, |st| {
                st.campo.pegar("Obra#2026!");
            }),
            ("clave-ver", Paleta::CLASICA, |st| {
                st.campo.pegar("Obra#2026!");
                st.ver = true;
            }),
            ("clave-mala", Paleta::CLASICA, |st| {
                st.mala = true;
                st.bloq_mayus = true;
            }),
            ("clave-abriendo", Paleta::CLASICA, |st| {
                st.campo.pegar("Obra#2026!");
                st.recordar = true;
                st.recordar_t = 1.0;
                st.probando = Instant::now().checked_sub(Duration::from_millis(520));
            }),
            (
                "clave-aurora-dia",
                Paleta::de_aurora(&pindesk_ui::aurora::DIA),
                |st| {
                    st.campo.pegar("Obra#2026!");
                    st.bloq_mayus = true;
                    st.recordar = true;
                    st.recordar_t = 1.0;
                },
            ),
            (
                "clave-aurora-noche",
                Paleta::de_aurora(&pindesk_ui::aurora::NOCHE),
                |st| {
                    st.campo.pegar("Obra#2026!");
                    st.foco = Foco::Abrir;
                    st.teclado = true;
                    st.recordar = true;
                    st.recordar_t = 1.0;
                },
            ),
        ];
        for (nombre, pal, preparar) in casos {
            let mut st = Dialogo::nuevo();
            preparar(&mut st);
            crate::ventanita::muestra(nombre, w, h, |g, _| pintar(g, &d, &pal, &p, &mut st));
        }
    }
}
