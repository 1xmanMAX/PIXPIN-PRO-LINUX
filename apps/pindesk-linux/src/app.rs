//! **El bucle de la app**: un `winit` dirigido por eventos (sin nada que
//! hacer, el hilo duerme en `epoll`) con dos clases de ventana, la de elegir
//! la zona y los pines, y las ordenes que llegan de la bandeja, del atajo y
//! de otras copias de `pindesk` por el enchufe.
//!
//! **Wayland**: las ventanas se abren por XWayland siempre que lo haya,
//! porque Wayland no deja a una app ponerse «siempre encima» ni elegir donde
//! aparece, y un pin que se esconde detras de la ventana activa no sirve.
//! Por XWayland, GNOME (Mutter), KDE (KWin) y wlroots respetan
//! `_NET_WM_STATE_ABOVE`. La captura sigue yendo por el portal (XWayland no
//! ve las ventanas Wayland). `PINDESK_WAYLAND_NATIVO=1` usa Wayland a pelo.

use std::collections::HashMap;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::{Duration, Instant};

use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy, OwnedDisplayHandle};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{Fullscreen, Window, WindowId, WindowLevel};

use crate::captura::{self, Pantalla, Sesion};
use crate::letra::Letra;
use crate::orden::{self, Orden, Pedido};
use crate::pin::{AccionPin, Pin};
use crate::pixeles::{Imagen, Lienzo, Rect};
use crate::seleccion::{self, Accion, Seleccion};
use crate::{atajo_x11, bandeja, datos, instancia};

/// Lo que despierta al bucle desde otros hilos.
#[derive(Debug)]
pub enum Evento {
    Orden(Orden),
    Capturada(Result<Pantalla, String>, Destino),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destino {
    Elegir,
    Copiar,
}

pub fn principal() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let actual = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/"));
    let pedido = match orden::de_argumentos(&args, &actual) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("pindesk: {e}");
            return ExitCode::from(2);
        }
    };
    let primera = match pedido {
        Pedido::Ayuda => {
            print!("{}", orden::AYUDA);
            return ExitCode::SUCCESS;
        }
        Pedido::Version => {
            println!("pindesk {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Pedido::Arrancar => Vec::new(),
        Pedido::Ordenes(o) => o,
    };
    // Si ya corre una, se le pasan las ordenes y listo.
    match instancia::mandar(&primera) {
        Ok(true) if !primera.is_empty() => return ExitCode::SUCCESS,
        Ok(true) => {
            eprintln!("pindesk ya esta en marcha");
            return ExitCode::SUCCESS;
        }
        Ok(false) => {}
        Err(e) => eprintln!("pindesk: el enchufe de la instancia: {e}"),
    }
    if primera == [Orden::Salir] {
        return ExitCode::SUCCESS;
    }
    match arrancar(primera) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("pindesk: {e}");
            ExitCode::FAILURE
        }
    }
}

fn arrancar(primera: Vec<Orden>) -> Result<(), String> {
    let sesion = captura::sesion();
    let mut constructor = EventLoop::<Evento>::with_user_event();
    let por_xwayland = sesion == Sesion::Wayland
        && std::env::var_os("DISPLAY").is_some()
        && std::env::var_os("PINDESK_WAYLAND_NATIVO").is_none();
    if por_xwayland || sesion == Sesion::X11 {
        use winit::platform::x11::EventLoopBuilderExtX11;
        constructor.with_x11();
    }
    let bucle = constructor.build().map_err(|e| e.to_string())?;
    let proxy = bucle.create_proxy();

    let p = proxy.clone();
    let _guardia = instancia::escuchar(move |o| {
        let _ = p.send_event(Evento::Orden(o));
    })
    .map_err(|e| format!("enchufe de la instancia: {e}"))?
    .ok_or("ya hay otra PinDesk escuchando")?;

    let raiz = datos::raiz();
    let atajo = datos::atajo_de_capturar(&raiz);
    let atajo_texto = match (sesion, atajo) {
        (Sesion::X11, Some(a)) => {
            let p = proxy.clone();
            match atajo_x11::escuchar(a, move || {
                let _ = p.send_event(Evento::Orden(Orden::Capturar));
            }) {
                Ok(()) => texto_atajo(&a),
                Err(e) => {
                    avisar("No se pudo poner el atajo", &e);
                    "sin atajo".into()
                }
            }
        }
        (Sesion::X11, None) => "sin atajo".into(),
        (Sesion::Wayland, _) => "atajo del escritorio → pindesk capturar".into(),
    };

    let p = proxy.clone();
    let _icono = bandeja::poner(
        move |o| {
            // Que el menu de la bandeja se cierre antes de congelar.
            if matches!(o, Orden::Capturar | Orden::CapturarYCopiar) {
                std::thread::sleep(Duration::from_millis(220));
            }
            let _ = p.send_event(Evento::Orden(o));
        },
        atajo_texto,
    )
    .inspect_err(|e| eprintln!("pindesk: sin icono en la bandeja ({e})"))
    .ok();

    for o in primera {
        let _ = proxy.send_event(Evento::Orden(o));
    }

    let contexto = Context::new(bucle.owned_display_handle()).map_err(|e| e.to_string())?;
    let mut app = App {
        proxy,
        contexto,
        ventanas: HashMap::new(),
        letra: Letra::del_sistema(),
        portapapeles: None,
        raiz,
        mods: ModifiersState::empty(),
        ultima_zona: None,
        capturando: false,
    };
    bucle.run_app(&mut app).map_err(|e| e.to_string())
}

fn texto_atajo(a: &pindesk_sistema::Atajo) -> String {
    use pindesk_sistema::atajo::Tecla;
    let m = a.modificadores;
    let mut partes: Vec<String> = Vec::new();
    for (si, n) in [
        (m.ctrl, "Ctrl"),
        (m.alt, "Alt"),
        (m.shift, "Mayús"),
        (m.win, "Super"),
    ] {
        if si {
            partes.push(n.into());
        }
    }
    partes.push(match a.tecla {
        Tecla::Letra(c) => c.to_string(),
        Tecla::Digito(d) => d.to_string(),
        Tecla::Funcion(n) => format!("F{n}"),
        Tecla::Imprimir => "Impr".into(),
        Tecla::Insertar => "Insert".into(),
    });
    partes.join("+")
}

/// Un aviso del escritorio (`notify-send`, de libnotify) y en la consola.
fn avisar(titulo: &str, texto: &str) {
    eprintln!("pindesk: {titulo}: {texto}");
    let _ = std::process::Command::new("notify-send")
        .args(["-a", "PinDesk", "-i", "pindesk", titulo, texto])
        .spawn()
        .map(|mut h| std::thread::spawn(move || h.wait()));
}

enum Tipo {
    Seleccion {
        pantalla: Imagen,
        /// El monitor, en coordenadas de la pantalla (para poner el pin).
        monitor: Rect,
        sel: Option<Seleccion>,
    },
    Pin {
        pin: Pin,
        ultimo_clic: Option<Instant>,
    },
}

struct Ventana {
    win: Rc<Window>,
    sup: Surface<OwnedDisplayHandle, Rc<Window>>,
    tipo: Tipo,
}

struct App {
    proxy: EventLoopProxy<Evento>,
    contexto: Context<OwnedDisplayHandle>,
    ventanas: HashMap<WindowId, Ventana>,
    letra: Option<Letra>,
    /// Vivo mientras la app: en X11 y Wayland el portapapeles es de quien
    /// copio, y se pierde si se suelta.
    portapapeles: Option<arboard::Clipboard>,
    raiz: PathBuf,
    mods: ModifiersState,
    ultima_zona: Option<Rect>,
    capturando: bool,
}

impl App {
    fn portapapeles(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.portapapeles.is_none() {
            self.portapapeles = arboard::Clipboard::new()
                .inspect_err(|e| avisar("Sin portapapeles", &e.to_string()))
                .ok();
        }
        self.portapapeles.as_mut()
    }

    fn copiar_imagen(&mut self, img: &Imagen) {
        let datos = arboard::ImageData {
            width: img.ancho as usize,
            height: img.alto as usize,
            bytes: img.rgba().into(),
        };
        if let Some(p) = self.portapapeles()
            && let Err(e) = p.set_image(datos)
        {
            avisar("No se pudo copiar", &e.to_string());
        }
    }

    fn copiar_texto(&mut self, t: &str) {
        if let Some(p) = self.portapapeles()
            && let Err(e) = p.set_text(t)
        {
            avisar("No se pudo copiar", &e.to_string());
        }
    }

    fn guardar(&self, img: &Imagen) {
        match datos::guardar_en_galeria(&self.raiz, img) {
            Ok(r) => avisar("Guardada en la galería", &r.display().to_string()),
            Err(e) => avisar("No se pudo guardar", &e),
        }
    }

    fn crear_ventana(
        &mut self,
        el: &ActiveEventLoop,
        atr: winit::window::WindowAttributes,
        tipo: Tipo,
    ) {
        let win = match el.create_window(atr) {
            Ok(w) => Rc::new(w),
            Err(e) => return avisar("No se pudo abrir la ventana", &e.to_string()),
        };
        let sup = match Surface::new(&self.contexto, win.clone()) {
            Ok(s) => s,
            Err(e) => return avisar("No se pudo pintar", &e.to_string()),
        };
        win.request_redraw();
        self.ventanas.insert(win.id(), Ventana { win, sup, tipo });
    }

    fn orden(&mut self, el: &ActiveEventLoop, o: Orden) {
        match o {
            Orden::Capturar | Orden::CapturarYCopiar => {
                let abierta = self
                    .ventanas
                    .values()
                    .any(|v| matches!(v.tipo, Tipo::Seleccion { .. }));
                if self.capturando || abierta {
                    return;
                }
                self.capturando = true;
                let destino = if o == Orden::Capturar {
                    Destino::Elegir
                } else {
                    Destino::Copiar
                };
                let p = self.proxy.clone();
                std::thread::spawn(move || {
                    let _ = p.send_event(Evento::Capturada(captura::capturar(), destino));
                });
            }
            Orden::PinearPortapapeles => {
                let img = self.portapapeles().map(|p| p.get_image());
                match img {
                    Some(Ok(i)) => {
                        let img = Imagen::de_rgba(i.width as u32, i.height as u32, &i.bytes);
                        self.abrir_pin(el, img, None);
                    }
                    Some(Err(_)) => avisar("Nada que pinear", "No hay ninguna imagen copiada."),
                    None => {}
                }
            }
            Orden::Pinear(ruta) => match datos::leer_imagen(&ruta) {
                Ok(img) => self.abrir_pin(el, img, None),
                Err(e) => avisar("No se pudo abrir", &e),
            },
            Orden::AbrirGaleria => {
                let dir = datos::carpeta_galeria(&self.raiz);
                let _ = std::fs::create_dir_all(&dir);
                if let Err(e) = std::process::Command::new("xdg-open").arg(&dir).spawn() {
                    avisar("No se pudo abrir la galería", &e.to_string());
                }
            }
            Orden::Salir => el.exit(),
        }
    }

    fn capturada(&mut self, el: &ActiveEventLoop, r: Result<Pantalla, String>, d: Destino) {
        self.capturando = false;
        let pantalla = match r {
            Ok(p) => p,
            Err(e) => return avisar("No se pudo capturar", &e),
        };
        if d == Destino::Copiar {
            return self.copiar_imagen(&pantalla.imagen);
        }
        // El monitor donde esta el raton (en X11 se sabe; en Wayland el
        // portal da todo junto y la ventana va donde diga el compositor).
        let raton = raton_x11();
        let monitor = pantalla
            .monitores
            .iter()
            .copied()
            .find(|m| raton.is_some_and(|p| m.contiene(p)))
            .unwrap_or(pantalla.monitores[0]);
        let recorte = if monitor == pantalla.imagen.rect() {
            pantalla.imagen
        } else {
            pantalla.imagen.recortar(monitor)
        };
        let destino_winit = el.available_monitors().find(|m| {
            let p = m.position();
            let s = m.size();
            (p.x, p.y, s.width as i32, s.height as i32)
                == (monitor.x, monitor.y, monitor.ancho, monitor.alto)
        });
        let atr = Window::default_attributes()
            .with_title("PinDesk — captura")
            .with_decorations(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_position(PhysicalPosition::new(monitor.x, monitor.y))
            .with_inner_size(PhysicalSize::new(monitor.ancho as u32, monitor.alto as u32))
            .with_fullscreen(Some(Fullscreen::Borderless(destino_winit)));
        self.crear_ventana(
            el,
            atr,
            Tipo::Seleccion {
                pantalla: recorte,
                monitor,
                sel: None,
            },
        );
    }

    /// Abre un pin con `img`; `sitio` es donde ponerlo en la pantalla (la
    /// zona de la captura); sin sitio, centrado.
    fn abrir_pin(&mut self, el: &ActiveEventLoop, img: Imagen, sitio: Option<(i32, i32)>) {
        let pantalla = el
            .primary_monitor()
            .or_else(|| el.available_monitors().next())
            .map(|m| (m.size().width, m.size().height))
            .unwrap_or((1920, 1080));
        let max = (pantalla.0 * 8 / 10, pantalla.1 * 8 / 10);
        let zoom = Pin::zoom_para_caber(&img, max);
        let pin = Pin::nuevo(img, zoom);
        let (w, h) = pin.tamano();
        let (x, y) = sitio.unwrap_or((
            (pantalla.0 as i32 - w as i32) / 2,
            (pantalla.1 as i32 - h as i32) / 2,
        ));
        let atr = Window::default_attributes()
            .with_title("PinDesk — pin")
            .with_decorations(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_resizable(true)
            .with_inner_size(PhysicalSize::new(w, h))
            .with_position(PhysicalPosition::new(x, y));
        self.crear_ventana(
            el,
            atr,
            Tipo::Pin {
                pin,
                ultimo_clic: None,
            },
        );
    }

    fn pintar(&mut self, id: WindowId) {
        let Some(v) = self.ventanas.get_mut(&id) else {
            return;
        };
        let tam = v.win.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(tam.width), NonZeroU32::new(tam.height)) else {
            return;
        };
        if v.sup.resize(w, h).is_err() {
            return;
        }
        let Ok(mut buf) = v.sup.buffer_mut() else {
            return;
        };
        let mut l = Lienzo {
            px: &mut buf,
            ancho: w.get() as i32,
            alto: h.get() as i32,
        };
        match &mut v.tipo {
            Tipo::Seleccion { pantalla, sel, .. } => {
                if sel
                    .as_ref()
                    .is_none_or(|s| s.tamano_de_ventana() != (tam.width as i32, tam.height as i32))
                {
                    let ultima = self.ultima_zona;
                    *sel = Some(Seleccion::nueva(
                        pantalla.clone(),
                        (tam.width, tam.height),
                        ultima,
                    ));
                }
                if let Some(s) = sel {
                    s.pintar(&mut l, self.letra.as_ref());
                }
            }
            Tipo::Pin { pin, .. } => pin.pintar(&mut l),
        }
        v.win.pre_present_notify();
        let _ = buf.present();
    }

    fn accion_de_seleccion(&mut self, el: &ActiveEventLoop, id: WindowId, a: Accion) {
        let cerrar = !matches!(a, Accion::Nada | Accion::Repintar);
        let (zona, monitor) = match self.ventanas.get(&id) {
            Some(Ventana {
                tipo: Tipo::Seleccion { sel, monitor, .. },
                ..
            }) => (sel.as_ref().and_then(Seleccion::zona), *monitor),
            _ => return,
        };
        if cerrar {
            if zona.is_some() {
                self.ultima_zona = zona;
            }
            self.ventanas.remove(&id);
        }
        match a {
            Accion::Nada | Accion::Cancelar => {}
            Accion::Repintar => {
                if let Some(v) = self.ventanas.get(&id) {
                    v.win.request_redraw();
                }
            }
            Accion::Copiar(img) => self.copiar_imagen(&img),
            Accion::CopiarColor(hex) => self.copiar_texto(&hex),
            Accion::Guardar(img) => self.guardar(&img),
            Accion::Pinear(img, r) => {
                self.abrir_pin(el, img, Some((monitor.x + r.x, monitor.y + r.y)));
            }
        }
    }

    fn accion_de_pin(&mut self, id: WindowId, a: AccionPin) {
        let Some(v) = self.ventanas.get_mut(&id) else {
            return;
        };
        let Tipo::Pin { pin, .. } = &v.tipo else {
            return;
        };
        match a {
            AccionPin::Nada => {}
            AccionPin::Repintar => v.win.request_redraw(),
            AccionPin::Redimensionar(w, h) => {
                // Si el escritorio lo cambia ya, llega `Resized` y se repinta.
                let _ = v.win.request_inner_size(PhysicalSize::new(w, h));
            }
            AccionPin::Cerrar => {
                self.ventanas.remove(&id);
            }
            AccionPin::Copiar => {
                let img = pin.imagen.clone();
                self.copiar_imagen(&img);
            }
            AccionPin::Guardar => {
                let img = pin.imagen.clone();
                self.guardar(&img);
            }
        }
    }
}

/// Donde esta el raton en X11 (para elegir monitor). `None` si no se sabe.
fn raton_x11() -> Option<(i32, i32)> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::ConnectionExt as _;
    if captura::sesion() != Sesion::X11 {
        return None;
    }
    let (c, n) = x11rb::connect(None).ok()?;
    let raiz = c.setup().roots[n].root;
    let r = c.query_pointer(raiz).ok()?.reply().ok()?;
    Some((i32::from(r.root_x), i32::from(r.root_y)))
}

/// La tecla de `winit` a la de la seleccion.
fn tecla_de(k: &Key) -> Option<seleccion::Tecla> {
    use seleccion::Tecla as T;
    Some(match k {
        Key::Named(NamedKey::Escape) => T::Escape,
        Key::Named(NamedKey::Enter) => T::Intro,
        Key::Named(NamedKey::ArrowLeft) => T::Flecha(-1, 0),
        Key::Named(NamedKey::ArrowRight) => T::Flecha(1, 0),
        Key::Named(NamedKey::ArrowUp) => T::Flecha(0, -1),
        Key::Named(NamedKey::ArrowDown) => T::Flecha(0, 1),
        Key::Character(s) => T::Letra(s.chars().next()?.to_ascii_lowercase()),
        _ => return None,
    })
}

impl ApplicationHandler<Evento> for App {
    fn resumed(&mut self, _el: &ActiveEventLoop) {}

    fn user_event(&mut self, el: &ActiveEventLoop, e: Evento) {
        match e {
            Evento::Orden(o) => self.orden(el, o),
            Evento::Capturada(r, d) => self.capturada(el, r, d),
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, ev: WindowEvent) {
        if let WindowEvent::ModifiersChanged(m) = &ev {
            self.mods = m.state();
            return;
        }
        let ctrl = self.mods.control_key();
        let mayus = self.mods.shift_key();
        let es_seleccion = match self.ventanas.get(&id) {
            Some(v) => matches!(v.tipo, Tipo::Seleccion { .. }),
            None => return,
        };
        match ev {
            WindowEvent::RedrawRequested => self.pintar(id),
            WindowEvent::CloseRequested => {
                self.ventanas.remove(&id);
            }
            WindowEvent::Resized(_) => {
                if let Some(v) = self.ventanas.get(&id) {
                    v.win.request_redraw();
                }
            }
            _ if es_seleccion => {
                let Some(Ventana {
                    tipo: Tipo::Seleccion { sel: Some(s), .. },
                    ..
                }) = self.ventanas.get_mut(&id)
                else {
                    return;
                };
                let a = match ev {
                    WindowEvent::CursorMoved { position, .. } => {
                        s.raton_movido((position.x as i32, position.y as i32))
                    }
                    WindowEvent::MouseInput { state, button, .. } => match button {
                        MouseButton::Left => s.boton_izquierdo(state == ElementState::Pressed),
                        MouseButton::Right if state == ElementState::Pressed => s.boton_derecho(),
                        _ => Accion::Nada,
                    },
                    WindowEvent::KeyboardInput { event, .. }
                        if event.state == ElementState::Pressed =>
                    {
                        match tecla_de(&event.logical_key) {
                            Some(t) => s.tecla(t, ctrl, mayus),
                            None => Accion::Nada,
                        }
                    }
                    WindowEvent::Focused(false) => Accion::Nada,
                    _ => Accion::Nada,
                };
                self.accion_de_seleccion(el, id, a);
            }
            _ => {
                let Some(Ventana {
                    win,
                    tipo: Tipo::Pin { pin, ultimo_clic },
                    ..
                }) = self.ventanas.get_mut(&id)
                else {
                    return;
                };
                let a = match ev {
                    WindowEvent::MouseInput {
                        state: ElementState::Pressed,
                        button,
                        ..
                    } => match button {
                        MouseButton::Left => {
                            let doble = ultimo_clic
                                .is_some_and(|t| t.elapsed() < Duration::from_millis(400));
                            *ultimo_clic = Some(Instant::now());
                            if doble {
                                AccionPin::Cerrar
                            } else {
                                let _ = win.drag_window();
                                AccionPin::Nada
                            }
                        }
                        MouseButton::Middle => AccionPin::Cerrar,
                        _ => AccionPin::Nada,
                    },
                    WindowEvent::MouseWheel { delta, .. } => {
                        let pasos = match delta {
                            MouseScrollDelta::LineDelta(_, y) => y,
                            MouseScrollDelta::PixelDelta(p) => (p.y / 40.0) as f32,
                        };
                        pin.rueda(pasos)
                    }
                    WindowEvent::CursorEntered { .. } => {
                        pin.encima = true;
                        AccionPin::Repintar
                    }
                    WindowEvent::CursorLeft { .. } => {
                        pin.encima = false;
                        AccionPin::Repintar
                    }
                    WindowEvent::KeyboardInput { event, .. }
                        if event.state == ElementState::Pressed =>
                    {
                        let escape = event.logical_key == Key::Named(NamedKey::Escape);
                        let letra = match &event.logical_key {
                            Key::Character(s) => s.chars().next().map(|c| c.to_ascii_lowercase()),
                            _ => None,
                        };
                        pin.tecla(letra, escape, ctrl)
                    }
                    _ => AccionPin::Nada,
                };
                self.accion_de_pin(id, a);
            }
        }
    }
}
