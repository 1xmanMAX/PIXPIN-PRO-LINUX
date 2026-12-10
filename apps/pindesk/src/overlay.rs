//! La orquestacion del overlay: capturar, mostrar, interactuar, decidir.
//!
//! Secuencia innegociable (spec 2.2): la instantanea de TODOS los monitores
//! se toma ANTES de crear ventana alguna; al reves, la captura se incluiria
//! a si misma. El objetivo atajo->overlay visible es < 50 ms y queda medido
//! en el log.
//!
//! Este modulo es `forbid(unsafe_code)`: todo el dibujo pasa por el pintor
//! seguro de `pindesk-render` y toda la interaccion por el estado puro de
//! `pindesk-ui`. Aqui solo se cablean piezas ya probadas.

use crate::captura2::disposicion::{
    self as d2, Accion, BarraAcciones, BarraModos, EnModos, EnSelector, Modo, PanelLupa, Selector,
};
use crate::captura2::pintar as p2;
use crate::captura2::{Contexto, Sesion};
use crate::dibujo::permitidas::{self, Anfitrion};
use anyhow::{Context, Result};
use pindesk_capture::{
    Dispositivo, Duplicador, Instantanea, SesionViva, a_imagen, capturar_gdi,
    capturar_monitor_con_tope, componer_region, enumerar_monitores,
};
use pindesk_codec::ImagenRgba;
use pindesk_geom::Candidato;
use pindesk_geom::{Monitor, Punto, Rect};
use pindesk_motor2d::gesto::Herramienta;
use pindesk_nivel::Nivel;
use pindesk_render::{Color, MotorRender, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, FormaCursorWin, VentanaOverlay, bucle_modal};
use pindesk_shell::uia::Uia;
use pindesk_shell::ventana::Continuar;
use pindesk_sistema::informe_de_fallo::paso;
use pindesk_ui::CajaHerramientas;
use pindesk_ui::vigia_captura::{self as vigia, CierreSolo, VigiaOverlay};
use pindesk_ui::{
    Efecto, EstadoOverlay, EventoEntrada, Fase, FormaCursor, FormatoColorLupa, PanelTodo,
    TeclaOverlay, texto_color,
};
use std::rc::Rc;
use std::time::Instant;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Direct3D11::ID3D11Device;

/// Codigos de tecla virtuales que el overlay traduce. Numericos y con
/// nombre para no arrastrar mas features del crate windows al ejecutable.
const VK_ESCAPE: u32 = 0x1B;
const VK_RETURN: u32 = 0x0D;
const VK_SPACE: u32 = 0x20;
const VK_LEFT: u32 = 0x25;
const VK_UP: u32 = 0x26;
const VK_RIGHT: u32 = 0x27;
const VK_DOWN: u32 = 0x28;
const VK_BACK: u32 = 0x08;
const VK_TAB: u32 = 0x09;
const VK_SHIFT: u32 = 0x10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoConfirmacion {
    /// Confirmar muestra la barra de resultado.
    ConBarra,
    /// Confirmar copia al portapapeles y cierra, sin barra (Ctrl+Alt+C).
    DirectoAlPortapapeles,
    /// Confirmar deja el recorte flotando como pin, sin barra (Ctrl+Alt+F).
    Pinear,
    /// Confirmar cierra el overlay y arranca la captura con scroll de la
    /// region (Ctrl+Alt+S, D75).
    Scroll,
    /// Sin recuadro: un clic copia el color bajo el cursor y cierra
    /// (Ctrl+Alt+D, D78).
    Cuentagotas,
    /// Confirmar lee el texto del recorte y lo copia.
    Texto,
    /// Confirmar oculta el overlay y arranca la grabacion en GIF (P5).
    Gif,
    /// Confirmar deja la zona flotando como pin EN VIVO: se ve en directo
    /// lo que pase en ella.
    PinEnVivo,
    /// La zona de las capturas de una clase que se esta grabando
    /// (`grabar_clase`): confirmar la devuelve con la foto de ese momento.
    ZonaGrabacion,
}

/// Lo que el overlay decidio. La imagen ya esta recortada y en CPU.
pub enum AccionFinal {
    /// La region viaja para que la pila de capturas sepa en que monitor
    /// plantar su icono.
    Copiar {
        imagen: ImagenRgba,
        region: Rect,
    },
    /// El recorte del que hay que leer el texto (P4).
    Texto(ImagenRgba),
    /// La captura, de tarea para PixAgent (con lo anotado dentro).
    PixAgent(ImagenRgba),
    Guardar(ImagenRgba),
    GuardarComo(ImagenRgba),
    /// El pin nace 1:1 exactamente donde se recorto (D26): la region viaja.
    Pinear {
        imagen: ImagenRgba,
        region: Rect,
    },
    /// La region elegida para la captura con scroll (D75). No hay imagen:
    /// se captura muchas veces DESPUES, con el overlay ya oculto.
    /// La region elegida para grabar en GIF. Como el scroll, no hay
    /// imagen: se captura muchas veces despues, con el overlay oculto.
    Gif {
        region: Rect,
    },
    Scroll {
        region: Rect,
    },
    /// La zona del pin en vivo. Tampoco hay imagen: la trae la captura en
    /// directo, con el overlay ya cerrado.
    PinEnVivo {
        region: Rect,
    },
    /// La captura (con lo anotado) al chat de un proyecto, elegido en el
    /// selector de «Al chat», con su comentario.
    AlChat {
        imagen: ImagenRgba,
        region: Rect,
        proyecto: String,
        comentario: String,
    },
    /// La zona elegida para las capturas de la clase y su primera foto.
    ZonaGrabacion {
        imagen: ImagenRgba,
        region: Rect,
    },
    Nada,
}

impl AccionFinal {
    /// **La imagen capturada**, si la accion lleva una (no la de la zona de
    /// una grabacion, que va por su camino): la que entra tambien en la
    /// clase que se este grabando.
    pub fn imagen(&self) -> Option<&ImagenRgba> {
        match self {
            AccionFinal::Copiar { imagen, .. }
            | AccionFinal::Pinear { imagen, .. }
            | AccionFinal::AlChat { imagen, .. }
            | AccionFinal::Texto(imagen)
            | AccionFinal::PixAgent(imagen)
            | AccionFinal::Guardar(imagen)
            | AccionFinal::GuardarComo(imagen) => Some(imagen),
            AccionFinal::ZonaGrabacion { .. }
            | AccionFinal::Gif { .. }
            | AccionFinal::Scroll { .. }
            | AccionFinal::PinEnVivo { .. }
            | AccionFinal::Nada => None,
        }
    }
}

/// Etiquetas ya traducidas: el overlay no conoce el catalogo. Lo de la
/// captura v2 va en `captura2::Textos`, dentro del `Contexto`.
pub struct TextosBarra {
    /// El boton del panel antes de seleccionar: la pantalla entera (solo sin
    /// la barra de modos, que ya tiene «Pantalla»).
    pub todo: String,
}

/// Que parte de un rectangulo global le toca dibujar a este monitor, en
/// coordenadas locales del monitor.
///
/// La seleccion puede cruzar monitores; cada overlay recorta y traduce.
fn parte_local(global: Rect, monitor: Rect) -> Option<Rect> {
    global.interseccion(monitor).map(|r| Rect {
        x: r.x - monitor.x,
        y: r.y - monitor.y,
        ancho: r.ancho,
        alto: r.alto,
    })
}

fn a_rectf(r: Rect) -> RectF {
    RectF {
        x: r.x as f32,
        y: r.y as f32,
        ancho: r.ancho as f32,
        alto: r.alto as f32,
    }
}

/// Ventana + superficie persistentes de UN monitor. Viven en `Recursos`
/// entre capturas (ocultas): crearlas costaba ~90 ms de los 50 permitidos.
struct PiezaBase {
    monitor: Monitor,
    ventana: VentanaOverlay,
    superficie: Superficie,
}

/// Lo que cambia en CADA captura de un monitor: la instantanea congelada y
/// su bitmap. La ventana y la superficie son de `PiezaBase`.
struct Pieza<'a> {
    base: &'a PiezaBase,
    instantanea: Instantanea,
    fondo: ID2D1Bitmap1,
    fondo_vivo: Option<ID2D1Bitmap1>,
    sesion: Option<SesionViva>,
}

impl Pieza<'_> {
    fn monitor(&self) -> &Monitor {
        &self.base.monitor
    }
    fn ventana(&self) -> &VentanaOverlay {
        &self.base.ventana
    }
}

/// Lo caro que sobrevive ENTRE capturas: el dispositivo (90 ms), las
/// ventanas con su DComp y swapchain (90 ms) y un Duplicador DXGI por
/// monitor (pull: cero coste en reposo). Con todo persistente, el atajo
/// solo paga congelar (milisegundos) y ensenar ventanas ya hechas.
///
/// **Las ventanas y los duplicadores se sueltan en reposo** (9-nov-2026,
/// [`ReposoDeLaCaptura`]): cada monitor son ~16 MB de swapchain (1080p) y
/// la textura del duplicador, y en un equipo con graficos integrados eso es
/// RAM. Tras [`plazo_de_reposo`] sin capturar se tiran y la siguiente
/// captura vuelve a pagar crearlos. El dispositivo y el motor se quedan:
/// los comparten los pines.
pub struct Recursos {
    dispositivo: Dispositivo,
    /// En `Rc` porque los pines lo comparten: un solo motor D2D para todo.
    motor: Rc<MotorRender>,
    duplicadores: Vec<(u32, Duplicador)>,
    bases: Vec<PiezaBase>,
    /// La ultima vez que se capturo (se preparo una ventana o se congelo un
    /// monitor).
    ultimo_uso: Option<Instant>,
}

/// **Cuanto se esperan las ventanas y los duplicadores sin capturar**: cinco
/// minutos, o uno en modo cuidadoso (`pindesk_render::memoria`). Dentro del
/// plazo, capturar sigue costando milisegundos.
pub fn plazo_de_reposo() -> std::time::Duration {
    if pindesk_render::memoria::cuidadoso() {
        std::time::Duration::from_secs(60)
    } else {
        std::time::Duration::from_secs(5 * 60)
    }
}

/// **Lo que hace el bucle de la bandeja con la GPU en reposo**, al final de
/// cada vuelta (fuera de cualquier fotograma):
///
/// - al cerrarse el ultimo pin, o al acabar una captura sin dejar ninguno,
///   devuelve la reserva de memoria de video (`MotorRender::devolver_memoria`,
///   lo que el editor hace al quedarse detras);
/// - pasado [`plazo_de_reposo`] sin capturar, suelta las ventanas y los
///   duplicadores ([`Recursos::soltar_en_reposo`]). Para que esa vuelta
///   llegue sin que nadie toque nada, pide un toque a la ventana de la
///   bandeja al vencer el plazo.
#[derive(Default)]
pub struct ReposoDeLaCaptura {
    pines_antes: usize,
    uso_visto: Option<Instant>,
    /// Los avisos de poca memoria de Windows (`pindesk_nivel::presion`): el
    /// motor de los pines recorta sus caches segun el aviso.
    presion: pindesk_nivel::presion::Vigia,
}

impl ReposoDeLaCaptura {
    pub fn vuelta(&mut self, r: &mut Recursos, pines: usize, hwnd: isize) {
        // Los pines son de la bandeja, que nunca esta «delante»: el recorte
        // del aviso tal cual (a la mitad o todo lo que no se ve).
        let recorte = self.presion.recorte();
        if recorte != pindesk_nivel::presion::Recorte::Nada {
            r.motor.recortar(r.dispositivo.d3d(), recorte);
        }
        let capturo = r.ultimo_uso.is_some() && r.ultimo_uso != self.uso_visto;
        if pines == 0 && (self.pines_antes > 0 || capturo) {
            r.devolver_memoria();
        }
        self.pines_antes = pines;
        self.uso_visto = r.ultimo_uso;
        let plazo = plazo_de_reposo();
        if r.soltar_en_reposo(plazo) {
            tracing::info!(
                segundos = plazo.as_secs(),
                "sin capturar: se sueltan las ventanas y los duplicadores del overlay"
            );
            r.devolver_memoria();
        } else if capturo && let Some(u) = r.ultimo_uso {
            // Un segundo de mas: que al despertar el plazo ya haya vencido.
            despertar_en(hwnd, u + plazo + std::time::Duration::from_secs(1));
        }
    }
}

/// **Un toque a la ventana `hwnd` (la de la bandeja) a la hora `cuando`**,
/// desde un hilo que duerme hasta entonces. Solo vale el ultimo pedido: una
/// captura nueva corre el plazo.
fn despertar_en(hwnd: isize, cuando: Instant) {
    use std::sync::{Condvar, Mutex, OnceLock};
    type Pedido = (Mutex<Option<(isize, Instant)>>, Condvar);
    static PEDIDO: OnceLock<Pedido> = OnceLock::new();
    let mut nace = false;
    let p = PEDIDO.get_or_init(|| {
        nace = true;
        (Mutex::new(None), Condvar::new())
    });
    if nace {
        let lanzado = std::thread::Builder::new()
            .name("reposo-captura".into())
            .spawn(|| {
                let Some((m, cv)) = PEDIDO.get().map(|p| (&p.0, &p.1)) else {
                    return;
                };
                let Ok(mut g) = m.lock() else { return };
                loop {
                    let espera = match *g {
                        None => None,
                        Some((h, t)) => match t.checked_duration_since(Instant::now()) {
                            None => {
                                *g = None;
                                pindesk_shell::despertar(HWND(h as *mut _));
                                continue;
                            }
                            Some(d) => Some(d),
                        },
                    };
                    g = match espera {
                        None => match cv.wait(g) {
                            Ok(g) => g,
                            Err(_) => return,
                        },
                        Some(d) => match cv.wait_timeout(g, d) {
                            Ok((g, _)) => g,
                            Err(_) => return,
                        },
                    };
                }
            });
        if let Err(e) = lanzado {
            tracing::warn!(?e, "sin hilo de reposo de la captura");
        }
    }
    if let Ok(mut g) = p.0.lock() {
        *g = Some((hwnd, cuando));
    }
    p.1.notify_all();
}

impl Recursos {
    pub fn nuevos() -> Result<Recursos> {
        let dispositivo = Dispositivo::nuevo().context("sin dispositivo de captura")?;
        tracing::info!(grafica = %dispositivo.adaptador(), "dispositivo grafico creado");
        let motor = MotorRender::nuevo(dispositivo.d3d()).context("sin motor de dibujo")?;
        Ok(Recursos {
            dispositivo,
            motor: Rc::new(motor),
            duplicadores: Vec::new(),
            bases: Vec::new(),
            ultimo_uso: None,
        })
    }

    /// Devuelve la reserva de memoria de video del motor compartido
    /// (`MotorRender::devolver_memoria`). Entre fotogramas: lo llama el
    /// bucle de la bandeja, fuera de cualquier pintado.
    pub fn devolver_memoria(&self) {
        self.motor.devolver_memoria(self.dispositivo.d3d());
    }

    /// **Suelta las ventanas y los duplicadores** si hace `plazo` o mas que
    /// no se captura. Devuelve si solto algo. El dispositivo y el motor se
    /// quedan (los pines los usan); la siguiente captura rehace lo soltado.
    pub fn soltar_en_reposo(&mut self, plazo: std::time::Duration) -> bool {
        let vencido = self.ultimo_uso.is_some_and(|u| u.elapsed() >= plazo);
        if !vencido || (self.bases.is_empty() && self.duplicadores.is_empty()) {
            return false;
        }
        self.bases.clear();
        self.duplicadores.clear();
        true
    }

    /// El dispositivo D3D compartido. Clonar la interfaz es contar una
    /// referencia, no copiar nada.
    pub fn d3d(&self) -> ID3D11Device {
        self.dispositivo.d3d().clone()
    }

    pub fn motor(&self) -> Rc<MotorRender> {
        Rc::clone(&self.motor)
    }

    /// Si el dispositivo se perdio, por que (`GetDeviceRemovedReason`). Es
    /// barato: el bucle principal lo mira en cada vuelta.
    pub fn perdido(&self) -> Option<windows::core::HRESULT> {
        pindesk_render::perdida::motivo(self.dispositivo.d3d())
    }

    pub fn dispositivo(&self) -> &Dispositivo {
        &self.dispositivo
    }

    /// La pantalla de un monitor AHORA, por la via que este disponible.
    /// La usa la capa viva para quedarse con lo que el usuario veia.
    pub fn congelar_monitor(&mut self, m: &Monitor) -> Result<Instantanea> {
        self.congelar(m, std::time::Duration::ZERO)
    }

    /// Deja `bases` con exactamente una ventana por monitor actual. Si la
    /// disposicion no cambio, no hace nada; si cambio (monitor conectado,
    /// resolucion nueva), reconstruye solo entonces.
    fn preparar_bases(&mut self, monitores: &[Monitor]) -> Result<()> {
        self.ultimo_uso = Some(Instant::now());
        let coincide = self.bases.len() == monitores.len()
            && self
                .bases
                .iter()
                .zip(monitores)
                .all(|(b, m)| b.monitor == *m);
        if coincide {
            return Ok(());
        }
        self.bases.clear();
        for m in monitores {
            let ventana = VentanaOverlay::nueva(m.area).context("sin ventana de overlay")?;
            let superficie = Superficie::nueva(
                &self.motor,
                self.dispositivo.d3d(),
                ventana.handle(),
                m.area.ancho,
                m.area.alto,
            )
            .context("sin superficie de composicion")?;
            self.bases.push(PiezaBase {
                monitor: *m,
                ventana,
                superficie,
            });
        }
        Ok(())
    }

    /// La pantalla del monitor AHORA. Via rapida: duplicador persistente;
    /// caidas: recrear el duplicador si perdio el acceso, WGC si el
    /// duplicador esta frio (arranque con pantalla quieta) o no existe, y GDI
    /// si WGC no contesta a tiempo.
    ///
    /// `gastado`: lo que ya llevan congelados los otros monitores de esta
    /// captura. Todo esto corre en el hilo de la interfaz sin bombear, asi
    /// que la espera a WGC sale de un presupuesto comun
    /// (`vigia_captura::espera_wgc`); antes eran hasta 3 s POR MONITOR, y con
    /// dos pantallas sin duplicador la app se quedaba «parada» seis segundos.
    fn congelar(&mut self, m: &Monitor, gastado: std::time::Duration) -> Result<Instantanea> {
        let t = Instant::now();
        self.ultimo_uso = Some(Instant::now());
        for intento in 0..2 {
            let indice = match self.duplicadores.iter().position(|(id, _)| *id == m.id) {
                Some(i) => i,
                None => match Duplicador::nuevo(&self.dispositivo, m.id, m.area) {
                    Ok(d) => {
                        self.duplicadores.push((m.id, d));
                        self.duplicadores.len() - 1
                    }
                    Err(e) => {
                        tracing::info!(
                            ?e,
                            monitor = m.id,
                            "sin duplicador; congelando por WGC (lento)"
                        );
                        break;
                    }
                },
            };
            match self.duplicadores[indice].1.instantanea(&self.dispositivo) {
                Ok(inst) => return Ok(inst),
                Err(pindesk_capture::ErrorCaptura::AccesoPerdido) if intento == 0 => {
                    // Cambio de modo, pantalla exclusiva, sesion bloqueada:
                    // se recrea una vez y se reintenta.
                    self.duplicadores.remove(indice);
                }
                Err(e) => {
                    tracing::info!(
                        ?e,
                        monitor = m.id,
                        "duplicador sin fotograma; congelando por WGC (lento)"
                    );
                    break;
                }
            }
        }
        match vigia::espera_wgc(
            gastado + t.elapsed(),
            vigia::PRESUPUESTO_CONGELAR,
            vigia::TOPE_WGC,
            vigia::MINIMO_WGC,
        ) {
            Some(espera) => {
                paso(format!("captura: monitor {} por WGC", m.id));
                match capturar_monitor_con_tope(&self.dispositivo, m.id, m.area, espera) {
                    Ok(i) => return Ok(i),
                    Err(e) => tracing::warn!(
                        ?e,
                        monitor = m.id,
                        espera_ms = espera.as_millis() as u64,
                        "WGC no dio fotograma; congelando por GDI"
                    ),
                }
            }
            None => tracing::info!(
                monitor = m.id,
                "sin tiempo para esperar a WGC; congelando por GDI"
            ),
        }
        paso(format!("captura: monitor {} por GDI", m.id));
        capturar_gdi(&self.dispositivo, m.area)
            .with_context(|| format!("no se pudo capturar el monitor {}", m.id))
    }
}

/// Lo que no cambia durante un overlay y necesitan casi todos los pasos.
struct Ctx<'r> {
    dispositivo: &'r Dispositivo,
    motor: &'r MotorRender,
    nivel: Nivel,
    /// Con que se abrio (el atajo o el gesto). Lo que hace confirmar ahora
    /// lo dice `Sesion::confirmacion`, que puede cambiar con la barra.
    modo: ModoConfirmacion,
    textos: &'r TextosBarra,
    gesto: bool,
    uia: &'r Uia,
}

#[allow(clippy::too_many_arguments)] // el contexto de la captura v2 entra aqui y en ningun otro sitio
pub fn ejecutar_overlay(
    recursos: &mut Recursos,
    nivel: Nivel,
    modo: ModoConfirmacion,
    textos: &TextosBarra,
    formato_color: FormatoColorLupa,
    inicio: Option<Punto>,
    desde_ms: u32,
    contexto: Contexto,
) -> Result<AccionFinal> {
    let t0 = Instant::now();
    // Lo que ya se habia ido entre el gesto o el atajo y llegar aqui: la cola
    // del hilo principal. Si esto crece, el hilo estaba ocupado con otra cosa.
    let espera_cola_ms =
        pindesk_shell::gestos::ms_entre(desde_ms, pindesk_shell::gestos::reloj_ms());

    // 1. Congelar TODOS los monitores antes de ensenar ventana alguna.
    let disposicion = enumerar_monitores().context("sin monitores")?;
    if disposicion.monitores().is_empty() {
        anyhow::bail!("Windows no da ningun monitor que capturar");
    }
    let mut capturas: Vec<Instantanea> = Vec::new();
    for m in disposicion.monitores() {
        let t = Instant::now();
        capturas.push(recursos.congelar(m, t0.elapsed())?);
        let ms = t.elapsed().as_millis() as u64;
        // Congelar va en milisegundos con el duplicador caliente; pasado esto
        // ha caido a WGC o al primer fotograma de un duplicador frio, y es lo
        // que se busca cuando «el overlay sale tarde».
        if ms > 40 {
            tracing::info!(monitor = m.id, ms, "congelar lento");
        }
    }
    let t_captura = t0.elapsed().as_millis() as u64;
    paso(format!(
        "captura: {} monitor(es) congelados en {t_captura} ms",
        capturas.len()
    ));

    // 2. Ventanas persistentes (se crean solo si la disposicion cambio) y
    //    el bitmap fresco de cada monitor.
    recursos.preparar_bases(disposicion.monitores())?;
    let dispositivo = &recursos.dispositivo;
    let motor = &*recursos.motor;
    let bases = &recursos.bases;
    let t_motor = t0.elapsed().as_millis() as u64;
    let mut piezas: Vec<Pieza> = Vec::new();
    for (base, instantanea) in bases.iter().zip(capturas) {
        let fondo = motor
            .bitmap_desde_textura(instantanea.textura())
            .context("no se pudo envolver la captura")?;
        piezas.push(Pieza {
            base,
            instantanea,
            fondo,
            fondo_vivo: None,
            sesion: None,
        });
    }

    // 3. Estado puro, snap y mostrar. El primer overlay recibe los avisos.
    let gesto = inicio.is_some();
    let mut estado = EstadoOverlay::nuevo(disposicion.clone());
    let uia = Uia::nueva(piezas[0].ventana().handle());
    let mut sesion = Sesion::nueva(contexto, modo, gesto, formato_color, Vec::new());
    let mut muestra_color: [u8; 4] = [0, 0, 0, 255];
    // El cursor real desde el primer fotograma: sin el, la barra de modos y
    // la lupa saldrian en el monitor equivocado hasta mover el raton.
    let _ = estado.procesar(EventoEntrada::RatonMovido(
        pindesk_shell::entorno::posicion_del_cursor(),
    ));
    let ctx = Ctx {
        dispositivo,
        motor,
        nivel,
        modo,
        textos,
        gesto,
        uia: &uia,
    };

    // Pintar ANTES de mostrar: una ventana retenida ensenaria el fotograma
    // de la captura anterior durante un instante.
    let t_a = t0.elapsed().as_millis() as u64;
    for p in &piezas {
        pintar(p, &estado, &mut sesion, muestra_color, &ctx);
    }
    let t_b = t0.elapsed().as_millis() as u64;
    // Desde aqui hay una ventana encima de todo: si el hilo se colgara, el
    // vigia de cuelgues lo sabe (y no deja el PC tapado).
    pindesk_sistema::cuelgue::captura_a_la_vista(true);
    for p in &piezas {
        p.ventana().mostrar();
    }
    // "Visible" se mide AQUI: pintado y ensenado. El foco viene justo
    // despues y no es visibilidad — AttachThreadInput puede costar decenas
    // de ms y no debe contaminar el intocable.
    tracing::info!(
        ms = t0.elapsed().as_millis() as u64,
        // Del gesto o el atajo a visible: lo que siente la mano.
        desde_el_usuario_ms = espera_cola_ms as u64 + t0.elapsed().as_millis() as u64,
        espera_cola_ms,
        origen = if inicio.is_some() { "gesto" } else { "atajo" },
        captura_ms = t_captura,
        prep_ms = t_a - t_motor,
        pintar_ms = t_b - t_a,
        mostrar_ms = t0.elapsed().as_millis() as u64 - t_b,
        "overlay visible"
    );
    // Las ventanas con su nombre, para el modo «Ventana» y la etiqueta. Ya
    // con el overlay a la vista (no cuenta en lo de arriba): la lista no
    // incluye el overlay, que se reconoce por su clase.
    if sesion.activa {
        sesion.ventanas = pindesk_shell::ventanas_visibles::ventanas_visibles();
    }
    // El primero toma el foco: sin esto el overlay es sordo al teclado.
    paso("captura: overlay a la vista");
    piezas[0].ventana().enfocar();
    // El vigia: si nadie toca el overlay y no es la ventana de delante (el
    // teclado va a otra parte), o nadie lo toca en mucho rato, se cierra
    // solo. Late aunque no pase nada.
    let mut vigia_overlay = VigiaOverlay::nuevo(reloj_ms());
    piezas[0].ventana().latir(Some(vigia::LATIDO_MS));
    CIERRE_SOLO.with(|c| c.set(None));
    for p in &piezas {
        p.ventana().invalidar();
    }

    // Gesto con Alt (D81): el boton ya esta pulsado desde `inicio`, antes
    // de que el overlay existiera. Se toma la captura del raton y se
    // reproduce el pulsado, y el overlay arranca ya trazando; al soltar se
    // confirma solo. Si el boton se solto antes de llegar aqui (un clic sin
    // arrastre), el overlay abre normal, en exploracion.
    // Dos cosas distintas que antes iban en la misma bandera, y por eso el
    // gesto acababa pidiendo Enter: que el overlay lo haya abierto un gesto,
    // que es lo que decide si soltar confirma, y que el boton siga pulsado,
    // que es lo que decide si hay que reproducir el arrastre. Lo segundo
    // depende de un instante concreto y puede fallar; lo primero no.
    let arrastrando =
        gesto && (pindesk_shell::gesto_en_curso() || pindesk_shell::boton_del_raton_pulsado());
    // Si el arrastre ya acabo (el overlay tardo mas que la mano), el recorte
    // va de la pulsacion a la soltada que vio el gancho: nunca del sitio
    // donde estuviera el cursor al salir el overlay.
    let soltada = pindesk_shell::gestos::soltada_del_gesto().map(|(x, y)| Punto { x, y });
    let arranque = arranque_del_gesto(inicio, arrastrando, soltada);
    if gesto {
        tracing::info!(
            ?arranque,
            desde_pulsacion_ms =
                pindesk_shell::gestos::ms_entre(desde_ms, pindesk_shell::gestos::reloj_ms()),
            "arranque del gesto"
        );
    }
    let mut ya_decidido = false;
    if let Some(p) = inicio.filter(|_| arranque != ArranqueGesto::Ninguno) {
        let pieza = piezas
            .iter()
            .position(|z| z.monitor().area.contiene(p))
            .unwrap_or(0);
        let hwnd0 = piezas[pieza].ventana().handle();
        if matches!(arranque, ArranqueGesto::Arrastrando(_)) {
            piezas[pieza].ventana().capturar_raton();
        }
        for evento in eventos_de_arranque(arranque) {
            let seguir = procesar_evento(
                hwnd0,
                evento,
                &mut estado,
                &mut sesion,
                &mut muestra_color,
                &mut piezas,
                &ctx,
            );
            if seguir == Continuar::No {
                // La soltada reproducida ya confirmo: no hay nada que esperar.
                ya_decidido = true;
                break;
            }
        }
    }

    // El trazo en marcha es el que reprodujo el gesto (no uno empezado a
    // mano dentro del overlay): solo de ese sabe el gancho cuando se solto.
    let mut trazo_del_gesto = matches!(arranque, ArranqueGesto::Arrastrando(_));

    // 4. El bucle modal. Las ventanas viven en `piezas`; el slice del
    //    contrato queda vacio porque el bombeo no filtra por ventana.
    if !ya_decidido {
        bucle_modal(&[], |hwnd, evento| {
            if es_del_usuario(&evento) {
                vigia_overlay.entrada(reloj_ms());
            }
            let delante = piezas.iter().any(|p| p.ventana().delante());
            if let Some(motivo) = vigia_overlay.mirar(reloj_ms(), delante) {
                tracing::warn!(
                    ?motivo,
                    delante,
                    "el overlay no recibia nada: se cierra solo"
                );
                paso(format!("captura: cerrada sola ({motivo:?})"));
                CIERRE_SOLO.with(|c| c.set(Some(motivo)));
                PENDIENTE.take();
                return Continuar::No;
            }
            if evento == EventoOverlay::Latido {
                return Continuar::Si;
            }
            if matches!(evento, EventoOverlay::BotonPulsado(_)) {
                trazo_del_gesto = false;
            }
            // Red de seguridad: el gancho vio soltarse el boton del gesto y
            // la soltada no llego aqui. Sin esto el overlay se quedaria
            // trazando hasta un clic que la mano ya no va a dar.
            if trazo_del_gesto
                && let Some(p) = soltada_perdida(
                    estado.fase() == Fase::Trazando && !sesion.dibujando,
                    pindesk_shell::gesto_en_curso(),
                    pindesk_shell::boton_del_raton_pulsado(),
                    pindesk_shell::gestos::edad_de_la_soltada(),
                    pindesk_shell::gestos::soltada_del_gesto().map(|(x, y)| Punto { x, y }),
                )
            {
                trazo_del_gesto = false;
                tracing::warn!(
                    ?p,
                    "la soltada del gesto no llego al overlay: se da por soltado donde la vio el gancho"
                );
                let seguir = procesar_evento(
                    hwnd,
                    EventoOverlay::BotonSoltado(p),
                    &mut estado,
                    &mut sesion,
                    &mut muestra_color,
                    &mut piezas,
                    &ctx,
                );
                if seguir == Continuar::No {
                    return Continuar::No;
                }
            }
            // El gesto de Alt + central (D140) termina al soltar el central: para
            // la seleccion es la misma soltada que la del izquierdo. Fuera de un
            // gesto el central no significa nada aqui.
            let evento = match evento {
                EventoOverlay::BotonCentralSoltado(p) if gesto => {
                    if let Some(z) = piezas.first() {
                        z.ventana().soltar_raton();
                    }
                    EventoOverlay::BotonSoltado(p)
                }
                otro => otro,
            };
            procesar_evento(
                hwnd,
                evento,
                &mut estado,
                &mut sesion,
                &mut muestra_color,
                &mut piezas,
                &ctx,
            )
        });
    }

    // 5. Desmontar: sesiones fuera, ventanas OCULTAS (no destruidas: son
    //    persistentes) y el hilo UIA parado.
    let fuentes: Vec<Instantanea> = {
        let mut f = Vec::new();
        for mut p in piezas {
            if let Some(s) = p.sesion.take() {
                s.cerrar();
            }
            p.ventana().latir(None);
            // La captura del raton se suelta SIEMPRE: si la soltada del gesto
            // se perdio (la red de seguridad de arriba) nadie llamo a
            // ReleaseCapture, y la ventana oculta seguia quedandose con el
            // raton de las ventanas de este hilo (los pines, la pila).
            p.ventana().soltar_raton();
            p.ventana().ocultar();
            f.push(p.instantanea);
        }
        f
    };
    pindesk_sistema::cuelgue::captura_a_la_vista(false);
    uia.detener();

    // La imagen se materializa UNA vez, aqui, al final: es el unico punto
    // donde la seleccion cruza a la CPU.
    let pendiente = PENDIENTE.take();
    paso(match &pendiente {
        Some((que, _)) => format!("captura: elegido {que:?}"),
        None => "captura: cerrada sin elegir".to_string(),
    });
    match pendiente {
        // La captura con scroll no materializa nada aqui: se captura muchas
        // veces despues, con las ventanas ya ocultas (D75).
        Some((QueAccion::Scroll, region)) => Ok(AccionFinal::Scroll { region }),
        // La grabacion tampoco materializa nada aqui: se captura muchas
        // veces despues, con las ventanas ya ocultas.
        Some((QueAccion::Gif, region)) => Ok(AccionFinal::Gif { region }),
        Some((QueAccion::PinEnVivo, region)) => Ok(AccionFinal::PinEnVivo { region }),
        Some((que, region)) => {
            let recorte = componer_region(dispositivo, &fuentes, region)
                .context("no se pudo recortar la seleccion")?;
            let mut imagen =
                a_imagen(dispositivo, &recorte).context("no se pudo bajar la seleccion a CPU")?;
            // Lo anotado entra en la imagen; el texto (OCR) se lee de la
            // captura limpia, que es la que se lee mejor.
            if !matches!(que, QueAccion::Texto) {
                if let Some(a) = sesion.anotacion.as_mut().filter(|a| !a.vacia()) {
                    if let Err(e) = a.hornear(&mut imagen, motor, dispositivo.d3d()) {
                        tracing::warn!(?e, "lo anotado no se pudo meter en la captura");
                    }
                }
            }
            Ok(match que {
                QueAccion::Copiar => AccionFinal::Copiar { imagen, region },
                QueAccion::Texto => AccionFinal::Texto(imagen),
                QueAccion::Guardar => AccionFinal::Guardar(imagen),
                QueAccion::GuardarComo => AccionFinal::GuardarComo(imagen),
                QueAccion::Pinear => AccionFinal::Pinear { imagen, region },
                QueAccion::PixAgent => AccionFinal::PixAgent(imagen),
                QueAccion::AlChat => match sesion.al_chat.take() {
                    Some((proyecto, comentario)) => AccionFinal::AlChat {
                        imagen,
                        region,
                        proyecto,
                        comentario,
                    },
                    None => AccionFinal::Nada,
                },
                QueAccion::Scroll => AccionFinal::Scroll { region },
                QueAccion::Gif => AccionFinal::Gif { region },
                QueAccion::PinEnVivo => AccionFinal::PinEnVivo { region },
                QueAccion::ZonaGrabacion => AccionFinal::ZonaGrabacion { imagen, region },
            })
        }
        None => Ok(AccionFinal::Nada),
    }
}

/// Milisegundos de un reloj que solo avanza, para el vigia del overlay.
fn reloj_ms() -> u64 {
    use std::sync::OnceLock;
    static ORIGEN: OnceLock<Instant> = OnceLock::new();
    ORIGEN.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Si el evento es algo que hizo el usuario (y no un repintado, un latido o
/// un aviso de otro hilo).
fn es_del_usuario(e: &EventoOverlay) -> bool {
    !matches!(
        e,
        EventoOverlay::Pintar
            | EventoOverlay::Latido
            | EventoOverlay::Despierta
            | EventoOverlay::CambioDpi
            | EventoOverlay::Atajo(_)
    )
}

thread_local! {
    /// Si el ultimo overlay se cerro solo, y por que.
    static CIERRE_SOLO: std::cell::Cell<Option<CierreSolo>> = const { std::cell::Cell::new(None) };
}

/// **Si la ultima captura se cerro sola** (el vigia), y por que; una vez.
/// Quien la abrio se lo dice al usuario.
pub fn tomar_cierre_solo() -> Option<CierreSolo> {
    CIERRE_SOLO.with(|c| c.take())
}

/// La accion elegida dentro del bucle, pendiente de materializar la imagen
/// al salir. Thread-local del hilo de interfaz, como las colas del overlay.
#[derive(Clone, Copy, Debug)]
enum QueAccion {
    Copiar,
    Gif,
    /// Leer el texto del recorte y copiarlo, en vez de la imagen.
    Texto,
    Guardar,
    GuardarComo,
    Pinear,
    PinEnVivo,
    Scroll,
    /// Al chat del proyecto elegido en el selector (`Sesion::al_chat`).
    AlChat,
    /// A PixAgent, como tarea (`pixagent`).
    PixAgent,
    /// La zona de las capturas de la clase que se graba.
    ZonaGrabacion,
}

thread_local! {
    static PENDIENTE_ACCION: std::cell::Cell<Option<(QueAccion, Rect)>> =
        const { std::cell::Cell::new(None) };
}

struct Pendiente;
static PENDIENTE: Pendiente = Pendiente;

impl Pendiente {
    fn poner(&self, que: QueAccion, region: Rect) {
        PENDIENTE_ACCION.with(|p| p.set(Some((que, region))));
    }
    fn take(&self) -> Option<(QueAccion, Rect)> {
        PENDIENTE_ACCION.with(|p| p.take())
    }
}

/// Como arranca un overlay abierto por un gesto con Alt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ArranqueGesto {
    /// Sin gesto, o un gesto sin arrastre: el overlay abre en exploracion.
    Ninguno,
    /// El boton sigue abajo: se reproduce la pulsacion y se sigue trazando.
    Arrastrando(Punto),
    /// El arrastre acabo antes de que el overlay saliera: se reproduce
    /// entero, de la pulsacion a la soltada, y se confirma solo.
    YaSoltado { desde: Punto, hasta: Punto },
}

/// Decide el arranque. El punto de partida es SIEMPRE el de la pulsacion
/// que vio el gancho (`inicio`), nunca donde este el cursor al salir.
fn arranque_del_gesto(
    inicio: Option<Punto>,
    sigue_pulsado: bool,
    soltada: Option<Punto>,
) -> ArranqueGesto {
    match (inicio, sigue_pulsado, soltada) {
        (None, _, _) => ArranqueGesto::Ninguno,
        (Some(p), true, _) => ArranqueGesto::Arrastrando(p),
        (Some(desde), false, Some(hasta)) => ArranqueGesto::YaSoltado { desde, hasta },
        (Some(_), false, None) => ArranqueGesto::Ninguno,
    }
}

/// Cuanto se espera a la soltada de verdad despues de que el gancho la viera,
/// antes de darla por perdida. Normalmente llega en milisegundos; con el
/// hilo cargado puede tardar algo, y adelantarse solo cambia de donde sale
/// el mismo punto.
const ESPERA_SOLTADA_MS: u32 = 400;

/// Si la soltada del gesto se perdio por el camino y donde fue: el overlay
/// sigue trazando (`trazando`), el gancho ya no ve el boton abajo
/// (`!en_curso`), Windows tampoco (`!pulsado`), y el gancho la vio hace mas
/// de `ESPERA_SOLTADA_MS` en `soltada`.
///
/// Pura para poder probarla: el bucle le pasa lo que lee del gancho.
fn soltada_perdida(
    trazando: bool,
    en_curso: bool,
    pulsado: bool,
    edad_ms: Option<u32>,
    soltada: Option<Punto>,
) -> Option<Punto> {
    if !trazando || en_curso || pulsado {
        return None;
    }
    soltada.filter(|_| edad_ms.is_some_and(|e| e > ESPERA_SOLTADA_MS))
}

/// Los eventos que reproducen ese arranque, en orden.
fn eventos_de_arranque(a: ArranqueGesto) -> Vec<EventoOverlay> {
    match a {
        ArranqueGesto::Ninguno => Vec::new(),
        ArranqueGesto::Arrastrando(p) => {
            vec![
                EventoOverlay::RatonMovido(p),
                EventoOverlay::BotonPulsado(p),
            ]
        }
        ArranqueGesto::YaSoltado { desde, hasta } => vec![
            EventoOverlay::RatonMovido(desde),
            EventoOverlay::BotonPulsado(desde),
            EventoOverlay::RatonMovido(hasta),
            EventoOverlay::BotonSoltado(hasta),
        ],
    }
}

/// Cada cuanto se baja de la GPU el color bajo el cursor MIENTRAS se arrastra.
/// Bajarlo es esperar a que la GPU acabe todo lo pendiente; hacerlo en cada
/// movimiento del raton hacia que el recuadro fuera detras de la mano en un
/// equipo con la grafica integrada. Treinta milisegundos no se notan en el
/// numero de la lupa.
const MUESTRA_COLOR_ARRASTRANDO_MS: u128 = 30;

thread_local! {
    static ULTIMA_MUESTRA: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// Si toca bajar el color ahora. Quieto o explorando, siempre; trazando, como
/// mucho una vez cada `MUESTRA_COLOR_ARRASTRANDO_MS`.
fn toca_muestrear(fase: Fase) -> bool {
    if fase != Fase::Trazando {
        ULTIMA_MUESTRA.with(|u| u.set(Some(Instant::now())));
        return true;
    }
    ULTIMA_MUESTRA.with(|u| {
        let toca = u
            .get()
            .is_none_or(|t| t.elapsed().as_millis() >= MUESTRA_COLOR_ARRASTRANDO_MS);
        if toca {
            u.set(Some(Instant::now()));
        }
        toca
    })
}

/// Que se ensena ahora de la captura v2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Vista {
    /// Nada nuevo: un gesto, el cuentagotas, o se esta trazando (nada
    /// encima de la mano).
    Nada,
    /// Eligiendo: la barra de modos, las pistas, la lupa y la etiqueta.
    Elegir,
    /// Zona lista con un modo que pregunta: acciones y anotar.
    Despues,
    /// Zona lista con un modo que hace lo suyo (scroll, GIF, pin en vivo,
    /// texto): la barra de modos y un boton de confirmar.
    Confirmar,
}

fn vista(fase: Fase, activa: bool, confirmacion: ModoConfirmacion) -> Vista {
    if !activa {
        return Vista::Nada;
    }
    match fase {
        Fase::Explorando => Vista::Elegir,
        Fase::Lista if confirmacion == ModoConfirmacion::ConBarra => Vista::Despues,
        Fase::Lista => Vista::Confirmar,
        Fase::Trazando | Fase::Moviendo | Fase::Redimensionando => Vista::Nada,
    }
}

fn vista_de(estado: &EstadoOverlay, sesion: &Sesion, modo: ModoConfirmacion) -> Vista {
    vista(estado.fase(), sesion.activa, sesion.confirmacion(modo))
}

/// El monitor bajo un punto, o el primero.
fn monitor_en(piezas: &[Pieza], p: Punto) -> Monitor {
    piezas
        .iter()
        .find(|z| z.monitor().area.contiene(p))
        .map(|z| *z.monitor())
        .unwrap_or(*piezas[0].monitor())
}

/// El monitor de una region: el primero que toca.
fn monitor_de_region(piezas: &[Pieza], r: Rect) -> Monitor {
    piezas
        .iter()
        .find(|z| z.monitor().area.interseccion(r).is_some())
        .map(|z| *z.monitor())
        .unwrap_or(*piezas[0].monitor())
}

fn barra_modos(estado: &EstadoOverlay, piezas: &[Pieza]) -> (BarraModos, Monitor) {
    let m = monitor_en(piezas, estado.cursor());
    (BarraModos::colocar(m.area_trabajo, m.escala_por_cien), m)
}

/// **Las dos barras de despues**: la universal del lienzo (la caja de
/// `dibujo::permitidas` para el anfitrion `Captura`, pegada encima de la
/// zona) y la de acciones, debajo. Sin el grupo desplegado: ese lo lleva la
/// mano de la anotacion.
fn barras_despues(
    estado: &EstadoOverlay,
    piezas: &[Pieza],
) -> (CajaHerramientas, BarraAcciones, Monitor) {
    let sel = estado.seleccion();
    let m = monitor_de_region(piezas, sel);
    let caja = CajaHerramientas::barra_superior(
        m.area_trabajo,
        m.escala_por_cien,
        permitidas::botones(Anfitrion::Captura),
    );
    let (esquina, b) = d2::colocar_despues(
        &Accion::DE_LA_BARRA,
        (caja.marco.ancho, caja.marco.alto),
        sel,
        m.area_trabajo,
        m.escala_por_cien,
    );
    (caja.movida_a(esquina), b, m)
}

/// El selector de «Al chat» (Ctrl+M), colgado de la barra de acciones: su
/// boton ya no esta (7-dic-2026).
fn selector_de(sesion: &Sesion, acciones: &BarraAcciones, m: &Monitor) -> Option<Selector> {
    let es = sesion.selector.as_ref()?;
    let n = es.visibles(&sesion.proyectos).len();
    Some(Selector::colocar(
        acciones.panel,
        m.area_trabajo,
        n,
        m.escala_por_cien,
    ))
}

fn boton_confirmar(estado: &EstadoOverlay, piezas: &[Pieza]) -> (Rect, Monitor) {
    let sel = estado.seleccion();
    let m = monitor_de_region(piezas, sel);
    (
        d2::boton_confirmar(sel, m.area_trabajo, m.escala_por_cien),
        m,
    )
}

/// Que hay de lo nuevo bajo un punto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bajo {
    Nada,
    Modos(EnModos),
    Acciones(Option<Accion>),
    Selector(EnSelector),
    /// Fuera del selector abierto: el clic lo cierra y nada mas.
    FueraSelector,
    Confirmar,
    /// La chapa de la clase en marcha (`captura2::a_la_clase`).
    Clase,
}

fn que_hay(
    p: Punto,
    estado: &EstadoOverlay,
    sesion: &Sesion,
    piezas: &[Pieza],
    modo: ModoConfirmacion,
) -> Bajo {
    match vista_de(estado, sesion, modo) {
        Vista::Nada => Bajo::Nada,
        Vista::Despues => {
            // La barra universal y su panel no son de aqui: los atiende la
            // mano de la anotacion (`anotar_evento`), como en el lienzo.
            let (_, b, m) = barras_despues(estado, piezas);
            if let Some(s) = selector_de(sesion, &b, &m) {
                return match s.en(p) {
                    Some(x) => Bajo::Selector(x),
                    None => Bajo::FueraSelector,
                };
            }
            if let Some(x) = b.en(p) {
                return Bajo::Acciones(x);
            }
            if sesion.contexto.clase.is_some()
                && d2::chapa_clase(b.panel, m.area_trabajo, m.escala_por_cien).contiene(p)
            {
                return Bajo::Clase;
            }
            Bajo::Nada
        }
        v @ (Vista::Elegir | Vista::Confirmar) => {
            let (b, _) = barra_modos(estado, piezas);
            if let Some(x) = b.en(p) {
                return Bajo::Modos(x);
            }
            if v == Vista::Confirmar && boton_confirmar(estado, piezas).0.contiene(p) {
                return Bajo::Confirmar;
            }
            Bajo::Nada
        }
    }
}

/// Lo resaltado en los modos que no usan UI Automation: la ventana de
/// delante bajo el raton, o la pantalla entera.
fn candidatos_propios(sesion: &Sesion, piezas: &[Pieza], p: Punto) -> Vec<Candidato> {
    let rect = match sesion.modo {
        Modo::Ventana => sesion.ventana_en(p).map(|v| v.rect),
        Modo::Pantalla => Some(monitor_en(piezas, p).area),
        _ => None,
    };
    rect.map(|rect| {
        vec![Candidato {
            rect,
            profundidad: 0,
        }]
    })
    .unwrap_or_default()
}

fn cambiar_modo(
    m: Modo,
    estado: &mut EstadoOverlay,
    sesion: &mut Sesion,
    piezas: &[Pieza],
    ctx: &Ctx,
) {
    if sesion.anotada() {
        return;
    }
    sesion.modo = m;
    let c = if sesion.usa_uia() {
        ctx.uia.candidatos()
    } else {
        candidatos_propios(sesion, piezas, estado.cursor())
    };
    let _ = estado.procesar(EventoEntrada::Candidatos(c));
}

/// «Repetir la ultima zona»: la deja elegida, lista para su accion.
fn repetir(estado: &mut EstadoOverlay, sesion: &Sesion) {
    if sesion.anotada() {
        return;
    }
    if let Some(r) = sesion.contexto.ultima_region {
        let _ = estado.poner_seleccion(r);
    }
}

/// **La barra universal y el dibujo, con la zona lista** (`Vista::Despues`):
/// el raton por la `Mano` comun, como en el lienzo. Primero el trazo que se
/// este haciendo (hasta soltar es todo suyo); luego la barra, su
/// desplegable y el panel de propiedades (`Mano::interfaz`); y por ultimo
/// las herramientas dentro de la zona (`Mano::herramienta`).
///
/// Con la mano puesta y nada dibujado, el clic sigue siendo de la zona
/// (moverla y estirarla, como antes de anotar): devuelve `None` y el evento
/// sigue al estado de siempre. Con algo dibujado la zona ya no se mueve.
fn anotar_evento(
    hwnd: HWND,
    ev: &EventoOverlay,
    estado: &EstadoOverlay,
    sesion: &mut Sesion,
    piezas: &[Pieza],
) -> Option<Continuar> {
    let sel = estado.seleccion();
    let (caja, _, m) = barras_despues(estado, piezas);
    let (escala, trabajo) = (m.escala_por_cien, m.area_trabajo);
    let dibujando = sesion.dibujando;
    let anotada = sesion.anotada();
    let a = sesion.anotacion_en(sel, escala);
    let ventana = || piezas.iter().find(|z| z.ventana().handle() == hwnd);
    if dibujando {
        match ev {
            EventoOverlay::RatonMovido(_) => {
                a.herramienta(ev, trabajo, escala);
            }
            EventoOverlay::BotonSoltado(_) => {
                a.herramienta(ev, trabajo, escala);
                sesion.dibujando = false;
                if let Some(z) = ventana() {
                    z.ventana().soltar_raton();
                }
            }
            _ => return None,
        }
        return Some(Continuar::Si);
    }
    if a.interfaz(ev, &caja, trabajo, escala).consumido {
        return Some(Continuar::Si);
    }
    match *ev {
        EventoOverlay::BotonPulsado(p) => {
            if sel.contiene(p) && (a.puesta() != Herramienta::Mano || anotada) {
                a.herramienta(ev, trabajo, escala);
                sesion.dibujando = true;
                if let Some(z) = ventana() {
                    z.ventana().capturar_raton();
                }
                return Some(Continuar::Si);
            }
            // Con algo dibujado la zona ya no se mueve: lo anotado va
            // pegado a lo que tiene debajo.
            anotada.then_some(Continuar::Si)
        }
        // Sin boton pulsado, las herramientas que ensenan algo antes de
        // pulsar (el arco, el angulo) siguen al raton. El evento sigue
        // ademas su camino: el cursor y la lupa son del estado.
        EventoOverlay::RatonMovido(_) if a.puesta() != Herramienta::Mano => {
            a.herramienta(ev, trabajo, escala);
            None
        }
        _ => None,
    }
}

/// **Una tecla o una letra para la barra universal**: primero lo que se
/// escribe y el desplegable (`Mano::interfaz`) y, si `herramientas`, las
/// letras, Ctrl+Z, Supr y los atajos del motor (`Mano::herramienta`), como
/// en el lienzo. Devuelve si era suya.
fn anotar_tecla(
    ev: &EventoOverlay,
    estado: &EstadoOverlay,
    sesion: &mut Sesion,
    piezas: &[Pieza],
    herramientas: bool,
) -> bool {
    let sel = estado.seleccion();
    let (caja, _, m) = barras_despues(estado, piezas);
    let (escala, trabajo) = (m.escala_por_cien, m.area_trabajo);
    let a = sesion.anotacion_en(sel, escala);
    if a.interfaz(ev, &caja, trabajo, escala).consumido {
        return true;
    }
    herramientas && a.herramienta(ev, trabajo, escala).consumido
}

/// Hace una accion de despues. `No` cierra el overlay.
fn hacer_accion(a: Accion, estado: &EstadoOverlay, sesion: &mut Sesion) -> Continuar {
    let region = estado.seleccion();
    match a {
        Accion::Copiar => PENDIENTE.poner(QueAccion::Copiar, region),
        Accion::Pinear => PENDIENTE.poner(QueAccion::Pinear, region),
        Accion::Texto => PENDIENTE.poner(QueAccion::Texto, region),
        Accion::Guardar => PENDIENTE.poner(QueAccion::Guardar, region),
        // Sin su integracion no hay boton, y Ctrl+G no hace nada.
        Accion::PixAgent if !sesion.contexto.pixagent => return Continuar::Si,
        Accion::PixAgent => PENDIENTE.poner(QueAccion::PixAgent, region),
        Accion::Descartar => {}
        Accion::AlChat => {
            if sesion.selector.is_some() {
                sesion.selector = None;
            } else {
                sesion.abrir_selector();
            }
            return Continuar::Si;
        }
    }
    Continuar::No
}

/// Manda la captura al proyecto elegido del selector.
fn enviar(estado: &EstadoOverlay, sesion: &mut Sesion) -> Continuar {
    let Some(es) = &sesion.selector else {
        return Continuar::Si;
    };
    let Some(id) = es.destino(&sesion.proyectos) else {
        return Continuar::Si;
    };
    sesion.al_chat = Some((id, es.comentario.clone()));
    PENDIENTE.poner(QueAccion::AlChat, estado.seleccion());
    Continuar::No
}

/// El clic (pulsar y soltar) en algo de lo nuevo.
fn actuar(
    bajo: Bajo,
    estado: &mut EstadoOverlay,
    sesion: &mut Sesion,
    piezas: &mut [Pieza],
    ctx: &Ctx,
) -> Continuar {
    match bajo {
        Bajo::Nada => {}
        Bajo::FueraSelector => sesion.selector = None,
        Bajo::Selector(x) => match x {
            EnSelector::Fila(i) => {
                if let Some(es) = sesion.selector.as_mut() {
                    es.elegida = i;
                }
                return enviar(estado, sesion);
            }
            EnSelector::Enviar => return enviar(estado, sesion),
            EnSelector::Buscar => {
                if let Some(es) = sesion.selector.as_mut() {
                    es.en_comentario = false;
                }
            }
            EnSelector::Comentario => {
                if let Some(es) = sesion.selector.as_mut() {
                    es.en_comentario = true;
                }
            }
            EnSelector::Fondo => {}
        },
        Bajo::Acciones(Some(a)) => return hacer_accion(a, estado, sesion),
        Bajo::Acciones(None) => {}
        Bajo::Modos(x) => match x {
            EnModos::Modo(m) => cambiar_modo(m, estado, sesion, piezas, ctx),
            EnModos::Fondo => {}
        },
        Bajo::Confirmar => {
            let efecto = estado.procesar(EventoEntrada::Tecla(TeclaOverlay::Enter));
            return aplicar_efecto(efecto, estado, sesion, piezas, ctx);
        }
        Bajo::Clase => crate::captura2::a_la_clase::alternar(),
    }
    for p in piezas.iter() {
        p.ventana().invalidar();
    }
    Continuar::Si
}

fn procesar_evento(
    hwnd: HWND,
    evento: EventoOverlay,
    estado: &mut EstadoOverlay,
    sesion: &mut Sesion,
    muestra_color: &mut [u8; 4],
    piezas: &mut [Pieza],
    ctx: &Ctx,
) -> Continuar {
    let invalidar_todas = |piezas: &[Pieza]| {
        for p in piezas {
            p.ventana().invalidar();
        }
    };
    let modo = ctx.modo;

    match evento {
        EventoOverlay::RatonMovido(p) => {
            if vista_de(estado, sesion, modo) == Vista::Despues
                && let Some(seguir) = anotar_evento(hwnd, &evento, estado, sesion, piezas)
            {
                let forma = forma_del_cursor(p, estado, sesion, piezas, modo);
                for pieza in piezas.iter() {
                    pieza.ventana().poner_cursor(forma);
                }
                invalidar_todas(piezas);
                return seguir;
            }
            if sesion.usa_uia() {
                ctx.uia.pedir(p);
            }
            // El color bajo el cursor: un recorte de 1x1 y su bajada. Es
            // minusculo (4 bytes) y solo ocurre al mover el raton. Con las
            // barras de despues no hay lupa: no se baja nada.
            let con_lupa = vista_de(estado, sesion, modo) != Vista::Despues;
            if let Some(pieza) = piezas
                .iter()
                .find(|z| z.monitor().area.contiene(p))
                .filter(|_| con_lupa && toca_muestrear(estado.fase()))
            {
                let uno = Rect {
                    x: p.x,
                    y: p.y,
                    ancho: 1,
                    alto: 1,
                };
                if let Ok(rec) = pieza.instantanea.recortar(ctx.dispositivo, uno) {
                    if let Ok(img) = a_imagen(ctx.dispositivo, &rec) {
                        if img.pixeles.len() == 4 {
                            *muestra_color = [
                                img.pixeles[0],
                                img.pixeles[1],
                                img.pixeles[2],
                                img.pixeles[3],
                            ];
                        }
                    }
                }
            }
            let _ = estado.procesar(EventoEntrada::RatonMovido(p));
            if !sesion.usa_uia() && estado.fase() == Fase::Explorando {
                let c = candidatos_propios(sesion, piezas, p);
                let _ = estado.procesar(EventoEntrada::Candidatos(c));
            }
            let forma = forma_del_cursor(p, estado, sesion, piezas, modo);
            for pieza in piezas.iter() {
                pieza.ventana().poner_cursor(forma);
            }
            // La lupa sigue al raton: se redibujan todas las que tocan algo.
            invalidar_todas(piezas);
            Continuar::Si
        }
        EventoOverlay::BotonPulsado(p) => {
            // El cuentagotas (D78): el clic copia el color que la lupa esta
            // ensenando y cierra. No hay recuadro que empezar.
            if matches!(modo, ModoConfirmacion::Cuentagotas) {
                copiar_color(sesion.formato, *muestra_color);
                return Continuar::No;
            }
            let bajo = que_hay(p, estado, sesion, piezas, modo);
            if bajo != Bajo::Nada {
                // El clic se resuelve al soltar; tragarse el pulsado evita
                // que el estado empiece un trazado bajo la barra.
                sesion.pulsado_ui = true;
                invalidar_todas(piezas);
                return Continuar::Si;
            }
            sesion.pulsado_ui = false;
            // La barra universal, su panel y el dibujo (`anotar_evento`).
            if vista_de(estado, sesion, modo) == Vista::Despues
                && let Some(seguir) = anotar_evento(hwnd, &evento, estado, sesion, piezas)
            {
                invalidar_todas(piezas);
                return seguir;
            }
            // El panel «Seleccionar todo», solo sin la barra de modos (que
            // ya tiene «Pantalla») y mientras no hay seleccion.
            if !sesion.activa && estado.fase() == Fase::Explorando {
                let en_panel = piezas.iter().any(|z| {
                    let m = z.monitor();
                    m.area.contiene(p) && PanelTodo::colocar(m.area, m.escala_por_cien).contiene(p)
                });
                if en_panel {
                    let _ = estado.procesar(EventoEntrada::Tecla(TeclaOverlay::SeleccionarTodo));
                    invalidar_todas(piezas);
                    return Continuar::Si;
                }
            }
            let _ = estado.procesar(EventoEntrada::BotonPulsado(p));
            invalidar_todas(piezas);
            Continuar::Si
        }
        EventoOverlay::BotonSoltado(p) => {
            if sesion.pulsado_ui {
                sesion.pulsado_ui = false;
                let bajo = que_hay(p, estado, sesion, piezas, modo);
                return actuar(bajo, estado, sesion, piezas, ctx);
            }
            if vista_de(estado, sesion, modo) == Vista::Despues
                && let Some(seguir) = anotar_evento(hwnd, &evento, estado, sesion, piezas)
            {
                invalidar_todas(piezas);
                return seguir;
            }
            let efecto = estado.procesar(EventoEntrada::BotonSoltado(p));
            let seguir = aplicar_efecto(efecto, estado, sesion, piezas, ctx);
            // En un gesto con Alt (D81) soltar ya es confirmar: no hay
            // segundo paso. Solo si el arrastre dejo una seleccion; un clic
            // sin arrastre deja el overlay abierto para seleccionar a mano.
            if seguir == Continuar::Si && ctx.gesto && estado.fase() == Fase::Lista {
                let efecto = estado.procesar(EventoEntrada::Tecla(TeclaOverlay::Enter));
                return aplicar_efecto(efecto, estado, sesion, piezas, ctx);
            }
            seguir
        }
        EventoOverlay::Caracter(c) => {
            if let Some(es) = sesion.selector.as_mut() {
                // Con la busqueda vacia, el numero de una fila la elige y
                // manda: es la chapita que se ve en cada fila.
                let fila = c
                    .to_digit(10)
                    .filter(|d| (1..=d2::FILAS_SELECTOR as u32).contains(d))
                    .map(|d| d as usize - 1)
                    .filter(|i| {
                        !es.en_comentario
                            && es.busqueda.is_empty()
                            && *i < es.visibles(&sesion.proyectos).len()
                    });
                match fila {
                    Some(i) => {
                        es.elegida = i;
                        return enviar(estado, sesion);
                    }
                    None => es.escribir(c),
                }
            } else if vista_de(estado, sesion, modo) == Vista::Despues {
                // Lo que se escribe en un texto, o la letra de una
                // herramienta (y de la pluma), como en el lienzo.
                anotar_tecla(&evento, estado, sesion, piezas, true);
            }
            invalidar_todas(piezas);
            Continuar::Si
        }
        EventoOverlay::TeclaSoltada(vk) => {
            // Mayus sola, sin otra tecla en medio: cambia HEX/RGB. Al
            // soltarla y no al pulsarla, porque pulsada se repite sola.
            if vk == VK_SHIFT && sesion.mayus_sola {
                sesion.mayus_sola = false;
                if vista_de(estado, sesion, modo) != Vista::Despues {
                    sesion.cambiar_formato();
                    invalidar_todas(piezas);
                }
            }
            Continuar::Si
        }
        EventoOverlay::Tecla {
            vk,
            shift,
            ctrl,
            alt,
        } => {
            if vk == VK_SHIFT {
                sesion.mayus_sola = !ctrl;
                return Continuar::Si;
            }
            sesion.mayus_sola = false;
            let seguir = tecla(
                vk,
                (shift, ctrl, alt),
                estado,
                sesion,
                muestra_color,
                piezas,
                ctx,
            );
            invalidar_todas(piezas);
            seguir
        }
        EventoOverlay::Despierta => {
            // Dos emisores comparten MSG_DESPIERTA: el hilo UIA (candidatos
            // frescos) y las sesiones en vivo (fotograma nuevo). Atender
            // ambos es mas barato que distinguirlos.
            if sesion.usa_uia() {
                let _ = estado.procesar(EventoEntrada::Candidatos(ctx.uia.candidatos()));
            }
            if estado.vivo() {
                for p in piezas.iter_mut() {
                    if let Some(textura) = p.sesion.as_ref().and_then(|s| s.ultimo()) {
                        // Si envolver falla (textura en transito), se ignora:
                        // el proximo fotograma lo reintenta.
                        if let Ok(b) = ctx.motor.bitmap_desde_textura(&textura) {
                            p.fondo_vivo = Some(b);
                        }
                    }
                }
            }
            invalidar_todas(piezas);
            Continuar::Si
        }
        // El overlay de captura no acepta ficheros soltados (no llama a
        // `aceptar_ficheros`), asi que esto no deberia llegar nunca; si
        // llegara, se ignora antes que robarle el soltar a la ventana de
        // debajo.
        EventoOverlay::FicherosSoltados
        | EventoOverlay::FicherosEncima(_)
        | EventoOverlay::FicherosFuera => Continuar::Si,
        EventoOverlay::Pintar => {
            if let Some(pieza) = piezas.iter().find(|z| z.ventana().handle() == hwnd) {
                pintar(pieza, estado, sesion, *muestra_color, ctx);
            }
            Continuar::Si
        }
        EventoOverlay::CambioDpi => Continuar::Si,
        // Alt+F4 sobre el overlay: cancelar limpiamente.
        EventoOverlay::Cerrar => Continuar::No,
        // El overlay de captura no usa la rueda.
        // Un atajo global pulsado con el overlay abierto se descarta: si
        // volviera a la cola principal, reabriria el overlay al cerrarlo.
        // Esta ventana no pidio entrada fina (D106): no deberia llegar
        // Muestra, pero si llegara no hay nada que hacer con ella aqui.
        EventoOverlay::Rueda(_)
        | EventoOverlay::RuedaHorizontal(_)
        // Solo llegan a ventanas que pidieron gestos tactiles; esta no.
        | EventoOverlay::RuedaFina(_)
        | EventoOverlay::DeslizTactil(_)
        | EventoOverlay::PellizcoTactil(_)
        // El latido del vigia lo atiende el bucle antes de llegar aqui.
        | EventoOverlay::Latido
        | EventoOverlay::Atajo(_)
        | EventoOverlay::Muestra(_)
        | EventoOverlay::BotonCentralPulsado(_)
        // El derecho ya se convirtio en izquierdo antes de llegar aqui: en la
        // captura vale lo mismo (el gesto de Alt + derecho).
        | EventoOverlay::BotonDerechoPulsado(_)
        | EventoOverlay::BotonCentralSoltado(_) => Continuar::Si,
    }
}

/// La forma del cursor: la flecha sobre los botones, la cruz o la barra de
/// escribir al anotar, y la del estado en lo demas.
fn forma_del_cursor(
    p: Punto,
    estado: &EstadoOverlay,
    sesion: &Sesion,
    piezas: &[Pieza],
    modo: ModoConfirmacion,
) -> FormaCursorWin {
    if que_hay(p, estado, sesion, piezas, modo) != Bajo::Nada {
        return FormaCursorWin::Flecha;
    }
    if vista_de(estado, sesion, modo) == Vista::Despues {
        // Sobre la barra universal, su desplegable o el panel: la flecha.
        let (caja, _, m) = barras_despues(estado, piezas);
        let a = sesion.anotacion.as_ref();
        let caja = caja.con_desplegado(a.and_then(|a| a.mano.desplegado));
        let en_panel = a
            .and_then(|a| a.panel(m.area_trabajo, m.escala_por_cien))
            .is_some_and(|pl| {
                !matches!(
                    pl.destino(p),
                    pindesk_ui::panel_lateral::DestinoPanel::Fuera
                )
            });
        if caja.contiene(p) || en_panel {
            return FormaCursorWin::Flecha;
        }
        if estado.seleccion().contiene(p) {
            match sesion.herramienta() {
                Herramienta::Texto => return FormaCursorWin::Texto,
                Herramienta::Mano => {}
                _ => return FormaCursorWin::Cruz,
            }
        }
        if sesion.anotada() {
            return FormaCursorWin::Flecha;
        }
    }
    match estado.forma_cursor() {
        FormaCursor::Cruz => FormaCursorWin::Cruz,
        FormaCursor::Mover => FormaCursorWin::Mover,
        FormaCursor::RedimNS => FormaCursorWin::RedimNS,
        FormaCursor::RedimEO => FormaCursorWin::RedimEO,
        FormaCursor::RedimNeSo => FormaCursorWin::RedimNeSo,
        FormaCursor::RedimNoSe => FormaCursorWin::RedimNoSe,
    }
}

/// Una tecla pulsada. El orden decide quien se la queda: primero lo que se
/// esta escribiendo (el selector, un texto), despues las barras, y al final
/// el estado de siempre.
fn tecla(
    vk: u32,
    (shift, ctrl, alt): (bool, bool, bool),
    estado: &mut EstadoOverlay,
    sesion: &mut Sesion,
    muestra_color: &[u8; 4],
    piezas: &mut [Pieza],
    ctx: &Ctx,
) -> Continuar {
    let modo = ctx.modo;
    let letra = |c: u8| vk == u32::from(c);

    // Cuentagotas: Enter o C copian como el clic; Escape cancela.
    if matches!(modo, ModoConfirmacion::Cuentagotas) {
        return match vk {
            VK_RETURN => {
                copiar_color(sesion.formato, *muestra_color);
                Continuar::No
            }
            _ if letra(b'C') && !ctrl => {
                copiar_color(sesion.formato, *muestra_color);
                Continuar::No
            }
            VK_ESCAPE => Continuar::No,
            _ => Continuar::Si,
        };
    }

    // 1. El selector de proyecto.
    if let Some(es) = sesion.selector.as_mut() {
        let n = es.visibles(&sesion.proyectos).len();
        match vk {
            VK_ESCAPE => sesion.selector = None,
            VK_RETURN => return enviar(estado, sesion),
            VK_UP => es.mover(-1, n),
            VK_DOWN => es.mover(1, n),
            VK_TAB => es.en_comentario = !es.en_comentario,
            VK_BACK => es.borrar(),
            _ => {}
        }
        return Continuar::Si;
    }

    let v = vista_de(estado, sesion, modo);

    // 2. Despues de elegir.
    if v == Vista::Despues {
        let ev = EventoOverlay::Tecla {
            vk,
            shift,
            ctrl,
            alt,
        };
        // Lo que se escribe en un texto (sus letras llegan por `Caracter`)
        // y Escape con un grupo de la barra desplegado: de la barra
        // universal, como en el lienzo.
        if anotar_tecla(&ev, estado, sesion, piezas, false) {
            return Continuar::Si;
        }
        if ctrl && shift && letra(b'S') {
            PENDIENTE.poner(QueAccion::GuardarComo, estado.seleccion());
            return Continuar::No;
        }
        // Las de la captura mandan sobre las del dibujo: Enter y Ctrl+C
        // copian la captura (no lo elegido del dibujo). Sin PixAgent, Ctrl+G
        // es agrupar, como en el lienzo.
        if let Some(a) = Accion::de_tecla(vk, ctrl, shift)
            && (a != Accion::PixAgent || sesion.contexto.pixagent)
        {
            return hacer_accion(a, estado, sesion);
        }
        let anotada = sesion.anotada();
        // Sin nada dibujado, las flechas y el espacio siguen moviendo la
        // zona, y Ctrl+A elige la pantalla entera.
        let de_la_zona = !anotada
            && (matches!(vk, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN | VK_SPACE)
                || (ctrl && letra(b'A')));
        if !de_la_zona && anotar_tecla(&ev, estado, sesion, piezas, true) {
            return Continuar::Si;
        }
        if anotada {
            // La zona ya no se mueve ni cambia: el resto no hace nada.
            return Continuar::Si;
        }
    }

    // 3. Las letras de la barra de modos.
    if sesion.activa && !ctrl && matches!(v, Vista::Elegir | Vista::Confirmar) {
        if let Some(m) = Modo::de_tecla(vk) {
            cambiar_modo(m, estado, sesion, piezas, ctx);
            return Continuar::Si;
        }
        if letra(b'R') && sesion.contexto.ultima_region.is_some() {
            repetir(estado, sesion);
            return Continuar::Si;
        }
    }

    // C copia el color de la lupa mientras se elige.
    if !ctrl && letra(b'C') && matches!(estado.fase(), Fase::Explorando | Fase::Trazando) {
        copiar_color(sesion.formato, *muestra_color);
        return Continuar::No;
    }

    // Ctrl+A: la pantalla entera bajo el cursor, lista para confirmar. Mismo
    // camino que el boton del panel.
    if ctrl && letra(b'A') {
        let _ = estado.procesar(EventoEntrada::Tecla(TeclaOverlay::SeleccionarTodo));
        return Continuar::Si;
    }

    let paso = if shift { 10 } else { 1 };
    let t = match vk {
        VK_ESCAPE => Some(TeclaOverlay::Escape),
        VK_RETURN => Some(TeclaOverlay::Enter),
        VK_SPACE => Some(TeclaOverlay::Espacio),
        VK_LEFT => Some(TeclaOverlay::Flecha { dx: -paso, dy: 0 }),
        VK_RIGHT => Some(TeclaOverlay::Flecha { dx: paso, dy: 0 }),
        VK_UP => Some(TeclaOverlay::Flecha { dx: 0, dy: -paso }),
        VK_DOWN => Some(TeclaOverlay::Flecha { dx: 0, dy: paso }),
        _ => None,
    };
    match t {
        Some(t) => {
            let efecto = estado.procesar(EventoEntrada::Tecla(t));
            aplicar_efecto(efecto, estado, sesion, piezas, ctx)
        }
        None => Continuar::Si,
    }
}

/// El cuentagotas (D78): el color bajo el cursor, en el formato configurado,
/// al portapapeles. Un fallo del portapapeles se registra y se cierra igual.
fn copiar_color(formato: FormatoColorLupa, muestra: [u8; 4]) {
    let texto = texto_color(formato, muestra);
    match pindesk_codec::copiar_texto(&texto) {
        Ok(()) => tracing::info!(color = %texto, "color copiado"),
        Err(e) => tracing::warn!(?e, color = %texto, "no se pudo copiar el color"),
    }
}

fn aplicar_efecto(
    efecto: Efecto,
    estado: &mut EstadoOverlay,
    sesion: &mut Sesion,
    piezas: &mut [Pieza],
    ctx: &Ctx,
) -> Continuar {
    match efecto {
        Efecto::Nada => Continuar::Si,
        Efecto::Redibujar => {
            for p in piezas {
                p.ventana().invalidar();
            }
            Continuar::Si
        }
        Efecto::AlternarVivo => {
            if estado.vivo() {
                // Abrir una sesion WGC por monitor. El tope de FPS es el
                // primer consumidor real del nivel (D14/5.2): Completo sin
                // tope, Ligero a 30 fps — sobre una iGPU compartida,
                // refrescar a 60 Hz roba lo que la captura final necesita.
                let tope = match ctx.nivel {
                    Nivel::Completo => std::time::Duration::ZERO,
                    Nivel::Ligero => std::time::Duration::from_millis(33),
                };
                for p in piezas.iter_mut() {
                    let aviso = Some((
                        p.ventana().handle().0 as isize,
                        pindesk_shell::overlay::MSG_DESPIERTA,
                    ));
                    match SesionViva::nueva(ctx.dispositivo, p.monitor().id, tope, aviso) {
                        Ok(s) => p.sesion = Some(s),
                        Err(e) => {
                            tracing::warn!(?e, "sin sesion en vivo; el monitor queda congelado");
                        }
                    }
                }
            } else {
                // Volver a congelado: cerrar sesiones y soltar los fondos
                // vivos. La instantanea original sigue siendo el fondo.
                for p in piezas.iter_mut() {
                    if let Some(s) = p.sesion.take() {
                        // El total de fotogramas aceptados queda en el log:
                        // es como se verifica el tope de 30 en Ligero.
                        tracing::info!(aceptados = s.aceptados(), "sesion en vivo cerrada");
                        s.cerrar();
                    }
                    p.fondo_vivo = None;
                }
            }
            for p in piezas {
                p.ventana().invalidar();
            }
            Continuar::Si
        }
        Efecto::Cancelar => Continuar::No,
        Efecto::Confirmar(region) => match sesion.confirmacion(ctx.modo) {
            ModoConfirmacion::DirectoAlPortapapeles => {
                PENDIENTE.poner(QueAccion::Copiar, region);
                Continuar::No
            }
            ModoConfirmacion::Pinear => {
                PENDIENTE.poner(QueAccion::Pinear, region);
                Continuar::No
            }
            ModoConfirmacion::Gif => {
                PENDIENTE.poner(QueAccion::Gif, region);
                Continuar::No
            }
            ModoConfirmacion::Texto => {
                PENDIENTE.poner(QueAccion::Texto, region);
                Continuar::No
            }
            ModoConfirmacion::Scroll => {
                PENDIENTE.poner(QueAccion::Scroll, region);
                Continuar::No
            }
            ModoConfirmacion::PinEnVivo => {
                PENDIENTE.poner(QueAccion::PinEnVivo, region);
                Continuar::No
            }
            ModoConfirmacion::ZonaGrabacion => {
                PENDIENTE.poner(QueAccion::ZonaGrabacion, region);
                Continuar::No
            }
            // El cuentagotas no confirma regiones: su clic se resuelve al
            // pulsar, antes de llegar aqui.
            ModoConfirmacion::Cuentagotas => Continuar::No,
            // Confirmar con «preguntar» deja la zona elegida: las barras de
            // despues salen solas en cuanto la zona esta lista. Enter con
            // la zona ya lista es Copiar (lo atiende `tecla` antes).
            ModoConfirmacion::ConBarra => {
                if estado.fase() == Fase::Lista && estado.seleccion() == region {
                    PENDIENTE.poner(QueAccion::Copiar, region);
                    return Continuar::No;
                }
                let _ = estado.poner_seleccion(region);
                for p in piezas {
                    p.ventana().invalidar();
                }
                Continuar::Si
            }
        },
    }
}

/// Dibuja el fotograma completo de una pieza.
fn pintar(
    pieza: &Pieza,
    estado: &EstadoOverlay,
    sesion: &mut Sesion,
    muestra_color: [u8; 4],
    ctx: &Ctx,
) {
    let motor = ctx.motor;
    let monitor = pieza.monitor().area;
    let escala = pieza.monitor().escala_por_cien as f32 / 100.0;
    let l = p2::Local {
        ox: monitor.x,
        oy: monitor.y,
        e: escala,
    };
    let v = vista_de(estado, sesion, ctx.modo);
    let sel = estado.seleccion();
    // Lo anotado necesita su foto tapada antes de pintar (fuera del
    // fotograma: sube un bitmap).
    if v == Vista::Despues && monitor.interseccion(sel) == Some(sel) {
        if let Some(a) = sesion.anotacion.as_mut() {
            a.preparar(motor, || {
                let rec = pieza.instantanea.recortar(ctx.dispositivo, sel).ok()?;
                a_imagen(ctx.dispositivo, &rec).ok()
            });
        }
    }
    let Ok(destino) = pieza.base.superficie.empezar(motor) else {
        return;
    };
    let fondo = pieza.fondo_vivo.as_ref().unwrap_or(&pieza.fondo);
    let cursor = estado.cursor();
    let en_este = monitor.contiene(cursor);
    let modos_aqui = matches!(v, Vista::Elegir | Vista::Confirmar)
        && monitor_en(std::slice::from_ref(pieza), cursor).id == pieza.monitor().id
        && en_este;

    let _ = motor.dibujar(&destino, |p| {
        let todo = RectF {
            x: 0.0,
            y: 0.0,
            ancho: monitor.ancho as f32,
            alto: monitor.alto as f32,
        };
        p.bitmap(fondo, todo, None, false);

        let seleccion_local = if estado.fase() == Fase::Explorando {
            None
        } else {
            parte_local(sel, monitor)
        };

        // El velo: cuatro rectangulos alrededor del hueco (la seleccion, o
        // lo resaltado con la barra nueva), o entero.
        let hueco = match seleccion_local {
            Some(s) if !s.esta_vacio() => Some(s),
            Some(_) => None,
            None if sesion.activa => estado
                .rect_resaltado()
                .and_then(|r| parte_local(r, monitor))
                .filter(|r| !r.esta_vacio()),
            None => None,
        };
        let velo = Color::oscurecido();
        match hueco {
            Some(s) => {
                let (sx, sy) = (s.x as f32, s.y as f32);
                let (sw, sh) = (s.ancho as f32, s.alto as f32);
                for r in [
                    RectF {
                        x: 0.0,
                        y: 0.0,
                        ancho: todo.ancho,
                        alto: sy,
                    },
                    RectF {
                        x: 0.0,
                        y: sy + sh,
                        ancho: todo.ancho,
                        alto: todo.alto - sy - sh,
                    },
                    RectF {
                        x: 0.0,
                        y: sy,
                        ancho: sx,
                        alto: sh,
                    },
                    RectF {
                        x: sx + sw,
                        y: sy,
                        ancho: todo.ancho - sx - sw,
                        alto: sh,
                    },
                ] {
                    p.rellenar(r, velo);
                }
            }
            None => p.rellenar(todo, velo),
        }

        match seleccion_local {
            Some(s) if !s.esta_vacio() => {
                let (sx, sy) = (s.x as f32, s.y as f32);
                let (sw, sh) = (s.ancho as f32, s.alto as f32);
                let caja = RectF {
                    x: sx,
                    y: sy,
                    ancho: sw,
                    alto: sh,
                };
                // Lo anotado, encima de la foto y dentro de la zona entera
                // (aunque cruce monitores: la ventana recorta lo que sobra).
                if v == Vista::Despues {
                    if let Some(a) = sesion.anotacion.as_mut() {
                        let zona = RectF {
                            x: (sel.x - monitor.x) as f32,
                            y: (sel.y - monitor.y) as f32,
                            ancho: sel.ancho as f32,
                            alto: sel.alto as f32,
                        };
                        a.pintar(p, zona);
                    }
                }
                p.trazar(caja, 2.0 * escala, Color::ACENTO);
                if sesion.activa {
                    // Con algo dibujado la zona ya no se toca: sin tiradores.
                    if !sesion.anotada() {
                        p2::pintar_tiradores(p, caja, escala);
                    }
                } else {
                    let lado = 8.0 * escala;
                    for (tx, ty) in [
                        (sx, sy),
                        (sx + sw / 2.0, sy),
                        (sx + sw, sy),
                        (sx + sw, sy + sh / 2.0),
                        (sx + sw, sy + sh),
                        (sx + sw / 2.0, sy + sh),
                        (sx, sy + sh),
                        (sx, sy + sh / 2.0),
                    ] {
                        let cuadro = RectF {
                            x: tx - lado / 2.0,
                            y: ty - lado / 2.0,
                            ancho: lado,
                            alto: lado,
                        };
                        p.rellenar(cuadro, Color::BLANCO);
                        p.trazar(cuadro, 1.0 * escala, Color::ACENTO);
                    }
                }

                // Dimensiones y coordenadas, la spec pide ambas. Con las
                // barras de despues, dentro de la zona: encima va la barra
                // universal.
                {
                    let etiqueta =
                        format!("{}\u{d7}{} ({}, {})", sel.ancho, sel.alto, sel.x, sel.y);
                    let tam = 14.0 * escala;
                    let ty = if sy > tam * 2.5 && v != Vista::Despues {
                        sy - tam * 2.2
                    } else {
                        sy + 4.0 * escala
                    };
                    p.texto_con_fondo(
                        &etiqueta,
                        sx,
                        ty,
                        tam,
                        Color::BLANCO,
                        Color {
                            r: 0.0,
                            g: 0.0,
                            b: 0.0,
                            a: 0.7,
                        },
                    );
                }
            }
            _ => {
                if let Some(res) = estado.rect_resaltado() {
                    if let Some(local) = parte_local(res, monitor) {
                        if sesion.activa {
                            // Lo resaltado, como en la maqueta: borde azul
                            // firme y un velo azul muy suave.
                            let r = a_rectf(local);
                            p.rellenar(
                                r,
                                Color {
                                    r: 0.04,
                                    g: 0.52,
                                    b: 1.0,
                                    a: 0.08,
                                },
                            );
                            p.trazar(r, 3.0 * escala, p2::AZUL);
                        } else {
                            // El resaltado del snap, discontinuo.
                            p.trazar_discontinuo(a_rectf(local), 2.0 * escala, Color::ACENTO);
                        }
                    }
                }
            }
        }

        // El panel «Seleccionar todo», mientras no hay seleccion, sin la
        // barra nueva y sin el cuentagotas (ahi no hay nada que seleccionar).
        if !sesion.activa
            && estado.fase() == Fase::Explorando
            && !matches!(ctx.modo, ModoConfirmacion::Cuentagotas)
        {
            let panel = PanelTodo::colocar(pieza.monitor().area, pieza.monitor().escala_por_cien);
            if let Some(local) = parte_local(panel.rect, monitor) {
                let caja = a_rectf(local);
                p.rellenar_redondeado(
                    caja,
                    8.0 * escala,
                    Color {
                        r: 0.12,
                        g: 0.12,
                        b: 0.14,
                        a: 0.92,
                    },
                );
                let tam = 13.0 * escala;
                let (tw, th) = p.medir_texto(&ctx.textos.todo, tam);
                p.texto(
                    &ctx.textos.todo,
                    caja.x + (caja.ancho - tw) / 2.0,
                    caja.y + (caja.alto - th) / 2.0,
                    tam,
                    Color::BLANCO,
                );
            }
        }

        let t2 = &sesion.contexto.textos;

        // Lo de elegir: pistas arriba, etiqueta de lo resaltado, barra de
        // modos abajo, en el monitor del raton.
        let mut sobre_barra = false;
        if modos_aqui {
            let m = pieza.monitor();
            if v == Vista::Elegir && sesion.contexto.gestos {
                p2::pintar_pistas(
                    p,
                    l,
                    d2::fila_de_pistas(m.area_trabajo, m.escala_por_cien),
                    t2,
                );
            }
            if v == Vista::Elegir {
                if let Some(res) = estado.rect_resaltado() {
                    let titulo = match sesion.modo {
                        Modo::Pantalla => String::new(),
                        _ => sesion
                            .ventana_en(cursor)
                            .map(|w| w.titulo.clone())
                            .unwrap_or_default(),
                    };
                    let pista = if sesion.modo == Modo::Ventana {
                        &t2.pista_ventana
                    } else {
                        &t2.pista_zona
                    };
                    let ancho =
                        p2::ancho_etiqueta(p, escala, &titulo, (res.ancho, res.alto), pista);
                    let r = d2::etiqueta_de_ventana(res, ancho, m.area, m.escala_por_cien);
                    p2::pintar_etiqueta(p, l, r, &titulo, (res.ancho, res.alto), pista);
                }
            }
            let (b, _) = barra_modos(estado, std::slice::from_ref(pieza));
            sobre_barra = b.panel.contiene(cursor);
            p2::pintar_modos(p, l, &b, sesion, t2, cursor);
        }
        if v == Vista::Confirmar {
            let (r, m) = boton_confirmar(estado, std::slice::from_ref(pieza));
            if m.id == pieza.monitor().id && monitor.interseccion(sel).is_some() {
                p2::pintar_confirmar(p, l, r, t2.modo(sesion.modo), cursor);
            }
        }
        if v == Vista::Despues {
            let (caja, b, m) = barras_despues(estado, std::slice::from_ref(pieza));
            if m.id == pieza.monitor().id && monitor.interseccion(sel).is_some() {
                p2::pintar_acciones(p, l, &b, t2, cursor, monitor.alto as f32);
                if let Some((si, no)) = &sesion.contexto.clase {
                    let encendida = crate::captura2::a_la_clase::encendido();
                    p2::pintar_chapa_clase(
                        p,
                        l,
                        d2::chapa_clase(b.panel, m.area_trabajo, m.escala_por_cien),
                        if encendida { si } else { no },
                        encendida,
                        cursor,
                    );
                }
                // La barra universal con su panel, encima de lo demas: su
                // desplegable y su globo caen sobre la zona.
                p2::pintar_barra_universal(
                    p,
                    l,
                    &caja,
                    sesion.anotacion.as_ref(),
                    m.area_trabajo,
                    m.escala_por_cien,
                    cursor,
                );
                if let (Some(s), Some(es)) = (selector_de(sesion, &b, &m), sesion.selector.as_ref())
                {
                    let ultimo = crate::captura2::al_chat::ultimo();
                    p2::pintar_selector(
                        p,
                        l,
                        &s,
                        es,
                        &sesion.proyectos,
                        ultimo.as_deref(),
                        t2,
                        cursor,
                    );
                }
            }
        }

        // La lupa, si el cursor esta en este monitor, eligiendo y no encima
        // de la barra.
        let con_lupa = matches!(
            estado.fase(),
            Fase::Explorando | Fase::Trazando | Fase::Redimensionando
        ) || !sesion.activa;
        if en_este && con_lupa && !sobre_barra && v != Vista::Despues {
            if sesion.activa || matches!(ctx.modo, ModoConfirmacion::Cuentagotas) {
                let lupa = PanelLupa::colocar(cursor, monitor, pieza.monitor().escala_por_cien);
                let region = lupa.region(cursor, monitor);
                let fuente = a_rectf(parte_local(region, monitor).unwrap_or(region));
                p2::pintar_lupa(
                    p,
                    l,
                    &lupa,
                    &pieza.fondo,
                    fuente,
                    cursor,
                    muestra_color,
                    sesion,
                    t2,
                );
            } else {
                pintar_lupa_vieja(p, pieza, cursor, muestra_color, sesion.formato, escala);
            }
        }
    });
    let _ = pieza.base.superficie.presentar();
}

/// La lupa redonda de antes, para los gestos con Alt: mas pequena, porque
/// ahi la mano ya va arrastrando y no hay nada que leer.
fn pintar_lupa_vieja(
    p: &pindesk_render::Pintor,
    pieza: &Pieza,
    cursor: Punto,
    muestra_color: [u8; 4],
    formato: FormatoColorLupa,
    escala: f32,
) {
    let monitor = pieza.monitor().area;
    let lupa = pindesk_ui::Lupa::por_defecto(pieza.monitor().escala_por_cien);
    let fuente_global = lupa.region_fuente(cursor, monitor);
    let fuente_local = parte_local(fuente_global, monitor).unwrap_or(fuente_global);
    let pos = lupa.colocar(cursor, monitor);
    let d = lupa.diametro as f32;
    let destino_lupa = RectF {
        x: (pos.x - monitor.x) as f32,
        y: (pos.y - monitor.y) as f32,
        ancho: d,
        alto: d,
    };
    p.bitmap(
        &pieza.fondo,
        destino_lupa,
        Some(a_rectf(fuente_local)),
        true,
    );
    p.trazar(destino_lupa, 2.0 * escala, Color::ACENTO);
    let cx = destino_lupa.x + d / 2.0;
    let cy = destino_lupa.y + d / 2.0;
    let cruz = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 0.6,
    };
    p.linea((cx, destino_lupa.y), (cx, destino_lupa.y + d), 1.0, cruz);
    p.linea((destino_lupa.x, cy), (destino_lupa.x + d, cy), 1.0, cruz);
    let texto = texto_color(formato, muestra_color);
    p.texto_con_fondo(
        &texto,
        destino_lupa.x + 6.0 * escala,
        destino_lupa.y + d + 6.0 * escala,
        12.0 * escala,
        Color::BLANCO,
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.7,
        },
    );
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_gesto_arranca_siempre_en_la_pulsacion_y_no_donde_esta_el_cursor() {
        let p = Punto { x: -1887, y: 449 };
        let r = Punto { x: -1500, y: 700 };
        assert_eq!(
            arranque_del_gesto(Some(p), true, None),
            ArranqueGesto::Arrastrando(p)
        );
        // Lo que fallaba (2-oct): el overlay salia con el boton ya suelto y
        // abria en exploracion; el clic siguiente empezaba en otro sitio.
        assert_eq!(
            arranque_del_gesto(Some(p), false, Some(r)),
            ArranqueGesto::YaSoltado { desde: p, hasta: r }
        );
        // Una soltada vieja no gana a un boton que sigue abajo.
        assert_eq!(
            arranque_del_gesto(Some(p), true, Some(r)),
            ArranqueGesto::Arrastrando(p)
        );
    }

    /// La red de seguridad del overlay que nunca recibe la soltada: solo
    /// salta cuando de verdad nadie tiene el boton abajo y el gancho la vio
    /// hace rato, y siempre en el punto que vio el gancho.
    #[test]
    fn una_soltada_que_no_llego_se_da_por_hecha_solo_si_nadie_tiene_el_boton() {
        let q = Punto { x: 640, y: 480 };
        let tarde = Some(ESPERA_SOLTADA_MS + 1);
        assert_eq!(soltada_perdida(true, false, false, tarde, Some(q)), Some(q));
        // Casos negativos: cualquiera de estos deja esperar a la de verdad.
        assert_eq!(
            soltada_perdida(false, false, false, tarde, Some(q)),
            None,
            "no traza"
        );
        assert_eq!(
            soltada_perdida(true, true, false, tarde, Some(q)),
            None,
            "gesto en curso"
        );
        assert_eq!(
            soltada_perdida(true, false, true, tarde, Some(q)),
            None,
            "boton abajo"
        );
        assert_eq!(
            soltada_perdida(true, false, false, Some(ESPERA_SOLTADA_MS), Some(q)),
            None,
            "todavia puede llegar"
        );
        assert_eq!(
            soltada_perdida(true, false, false, None, None),
            None,
            "el gancho no la vio"
        );
    }

    #[test]
    fn sin_gesto_o_sin_soltada_conocida_el_overlay_abre_en_exploracion() {
        // Caso negativo: un atajo no reproduce nada aunque haya soltadas.
        let r = Punto { x: 5, y: 5 };
        assert_eq!(
            arranque_del_gesto(None, true, Some(r)),
            ArranqueGesto::Ninguno
        );
        assert_eq!(
            arranque_del_gesto(Some(Punto { x: 1, y: 1 }), false, None),
            ArranqueGesto::Ninguno
        );
        assert!(eventos_de_arranque(ArranqueGesto::Ninguno).is_empty());
    }

    #[test]
    fn un_arrastre_ya_soltado_se_reproduce_entero_y_en_orden() {
        let desde = Punto { x: 10, y: 20 };
        let hasta = Punto { x: 300, y: 200 };
        let ev = eventos_de_arranque(ArranqueGesto::YaSoltado { desde, hasta });
        assert_eq!(ev.len(), 4);
        assert!(matches!(ev[0], EventoOverlay::RatonMovido(q) if q == desde));
        assert!(matches!(ev[1], EventoOverlay::BotonPulsado(q) if q == desde));
        assert!(matches!(ev[2], EventoOverlay::RatonMovido(q) if q == hasta));
        assert!(matches!(ev[3], EventoOverlay::BotonSoltado(q) if q == hasta));
    }

    #[test]
    fn arrastrando_el_color_se_muestrea_con_freno_y_quieto_siempre() {
        assert!(toca_muestrear(Fase::Explorando));
        assert!(toca_muestrear(Fase::Explorando), "explorando, cada vez");
        assert!(
            !toca_muestrear(Fase::Trazando),
            "justo despues de una muestra, trazando no se repite"
        );
        std::thread::sleep(std::time::Duration::from_millis(
            MUESTRA_COLOR_ARRASTRANDO_MS as u64 + 5,
        ));
        assert!(toca_muestrear(Fase::Trazando), "pasado el freno, si");
    }

    #[test]
    fn una_seleccion_que_cruza_dos_monitores_se_reparte_bien() {
        let izquierdo = Rect {
            x: -1920,
            y: 0,
            ancho: 1920,
            alto: 1080,
        };
        let derecho = Rect {
            x: 0,
            y: 0,
            ancho: 1920,
            alto: 1080,
        };
        let seleccion = Rect {
            x: -100,
            y: 100,
            ancho: 300,
            alto: 200,
        };

        let en_izq = parte_local(seleccion, izquierdo).unwrap();
        let en_der = parte_local(seleccion, derecho).unwrap();
        // En el monitor izquierdo (que empieza en -1920), x local = 1820.
        assert_eq!(
            en_izq,
            Rect {
                x: 1820,
                y: 100,
                ancho: 100,
                alto: 200
            }
        );
        assert_eq!(
            en_der,
            Rect {
                x: 0,
                y: 100,
                ancho: 200,
                alto: 200
            }
        );
        // Caso negativo: un monitor que no toca la seleccion no dibuja nada.
        let tercero = Rect {
            x: 0,
            y: -1080,
            ancho: 1920,
            alto: 1080,
        };
        assert_eq!(parte_local(seleccion, tercero), None);
    }
}
