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
use winit::window::{CursorIcon, Fullscreen, ResizeDirection, Window, WindowId, WindowLevel};

use crate::captura::{self, Pantalla, Sesion};
use crate::galeria::Galeria;
use crate::letra::Letra;
use crate::menu::{Menu, Opcion, Respuesta};
use crate::orden::{self, Orden, Pedido};
use crate::panel::Panel;
use crate::pin::{AccionPin, Pin};
use crate::pixeles::{Imagen, Lienzo, Rect};
use crate::principal::Principal;
use crate::seleccion::{self, Accion, Seleccion};
use crate::ui::{Pantalla as PantallaUi, Respuesta as RespuestaUi};
use crate::{atajo_x11, bandeja, chat, datos, instancia, panel, ui};

/// Lo que despierta al bucle desde otros hilos.
#[derive(Debug)]
pub enum Evento {
    Orden(Orden),
    Capturada(Result<Pantalla, String>, Destino),
    /// Hay miniaturas nuevas: repintar las ventanas con interfaz.
    Miniaturas,
    /// Algo cambio en el disco: que las ventanas vuelvan a leer.
    Refrescar,
    /// Los archivos elegidos en el dialogo del escritorio, para un chat.
    Adjuntar(String, Vec<PathBuf>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destino {
    Elegir,
    Copiar,
    /// La pantalla entera, ya elegida, con el lapiz.
    Anotar,
    /// Con la zona de la vez anterior elegida.
    UltimaZona,
    /// El cuentagotas: un clic copia el color.
    Color,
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
        // Desde el menu de aplicaciones: la ventana, como al abrir PinDesk en
        // Windows. Si ya corre, se le pide que la abra.
        Pedido::Arrancar => vec![Orden::AbrirPinDesk],
        Pedido::EnLaBandeja => Vec::new(),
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
    // **La base de datos rapida**, como en Windows: encendida de fabrica,
    // migra sola de fondo tras el arranque (y la migracion espera ademas
    // 90 s antes de lo caro). El JSONL se sigue escribiendo siempre.
    {
        let raiz = raiz.clone();
        let _ = std::thread::Builder::new()
            .name("base-rapida".into())
            .spawn(move || {
                std::thread::sleep(Duration::from_secs(3));
                let _ = pindesk_almacen::del_proceso(&raiz);
            });
    }
    // Lo que se copia en cualquier aplicacion, a la bandeja temporal.
    let p = proxy.clone();
    crate::vigia_portapapeles::escuchar(raiz.clone(), move || {
        let _ = p.send_event(Evento::Refrescar);
    });
    // Los recordatorios de los mensajes: avisan a su hora aunque no haya
    // ninguna ventana abierta.
    // La voz avisa cuando cambia (bajando, hablando, dictando): solo
    // repintar.
    let p = proxy.clone();
    crate::voz::iniciar(move || {
        let _ = p.send_event(Evento::Miniaturas);
    });
    let p = proxy.clone();
    crate::avisos::vigilar(raiz.clone(), avisar, move || {
        let _ = p.send_event(Evento::Refrescar);
    });
    // Sincronizar: vive lo que la app, tambien sin ventanas.
    let p = proxy.clone();
    crate::sincro::arrancar(&raiz, move |n| {
        use crate::sincro::Novedad;
        let _ = match n {
            Novedad::Estado => p.send_event(Evento::Miniaturas),
            Novedad::Datos => p.send_event(Evento::Refrescar),
            Novedad::Aviso(t, d) => {
                avisar(&t, &d);
                Ok(())
            }
        };
    });
    let atajo = datos::atajo_de_capturar(&raiz);
    // «Silenciar los atajos» del panel: el atajo sigue cogido (en X11 soltar
    // y volver a coger es otra conexion), pero no hace nada.
    let callados = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let atajo_texto = match (sesion, atajo) {
        (Sesion::X11, Some(a)) => {
            let p = proxy.clone();
            let callado = callados.clone();
            match atajo_x11::escuchar(a, move || {
                if !callado.load(std::sync::atomic::Ordering::Relaxed) {
                    let _ = p.send_event(Evento::Orden(Orden::Capturar));
                }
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
    // El de la bandeja temporal (Ctrl+Alt+B), como en Windows.
    if sesion == Sesion::X11
        && let Some(b) = datos::atajo_de_la_bandeja(&raiz)
    {
        let p = proxy.clone();
        let callado = callados.clone();
        if let Err(e) = atajo_x11::escuchar(b, move || {
            if !callado.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = p.send_event(Evento::Orden(Orden::BandejaTemporal));
            }
        }) {
            // Sin decirlo, parece que PinDesk no hace caso al atajo.
            avisar("No se pudo poner el atajo de la bandeja temporal", &e);
        }
    }

    let atajo_aviso_corto = if sesion == Sesion::X11 && atajo_texto != "sin atajo" {
        atajo_texto.clone()
    } else {
        "sin atajo".into()
    };
    let atajo_aviso = if sesion == Sesion::X11 && atajo_texto != "sin atajo" {
        atajo_texto.clone()
    } else {
        "«pindesk capturar» (ponlo en un atajo de teclado del escritorio)".into()
    };
    let p = proxy.clone();
    let _icono = bandeja::poner(
        move |o| {
            // Que el menu de la bandeja se cierre antes de congelar.
            if o.mira_la_pantalla() {
                std::thread::sleep(Duration::from_millis(220));
            }
            let _ = p.send_event(Evento::Orden(o));
        },
        atajo_texto,
    )
    .inspect_err(|e| {
        // Sin bandeja (GNOME sin la extension AppIndicator) nada dice que
        // PinDesk esta en marcha ni como se usa: se avisa una vez.
        eprintln!("pindesk: sin icono en la bandeja ({e})");
        avisar(
            "PinDesk está en marcha",
            &format!("Este escritorio no tiene bandeja. Para capturar: {atajo_aviso}."),
        );
    })
    .ok();

    // La pestana de la bandeja en el borde (si los ajustes la quieren).
    let _ = proxy.send_event(Evento::Orden(Orden::AbrirPestana));
    for o in primera {
        let _ = proxy.send_event(Evento::Orden(o));
    }

    let contexto = Context::new(bucle.owned_display_handle()).map_err(|e| e.to_string())?;
    let p = proxy.clone();
    let cx = ui::Contexto {
        miniaturas: ui::Miniaturas::nuevas(move || {
            let _ = p.send_event(Evento::Miniaturas);
        }),
    };
    let motor = pindesk_render::MotorRender::nuevo().map_err(|e| format!("{e:?}"))?;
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
        raton_en_menu: None,
        cx,
        motor,
        atajo: atajo_aviso_corto,
        pines_ocultos: false,
        paso_clics: false,
        callados,
        latido: None,
        mirar_completa: None,
        pestana_escondida: false,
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
        sel: Option<Box<Seleccion>>,
        destino: Destino,
        /// Donde se pinta lo de encima (lo dibujado y las barras).
        mapa: Option<pindesk_render::Mapa>,
    },
    /// El menu del clic derecho de un pin (`menu.rs`).
    Menu {
        menu: Menu,
        /// El pin al que se le pide lo elegido.
        pin: WindowId,
        /// Si ya tuvo el foco: winit avisa de `Focused(false)` al crearla,
        /// antes de tenerlo, y eso no es «clic fuera».
        tuvo_foco: bool,
    },
    /// Una ventana con interfaz (`ui.rs`): el panel, la galeria, la de
    /// proyectos.
    Ui {
        pantalla: Box<dyn PantallaUi>,
        /// Donde dibuja (se rehace si cambia el tamano).
        mapa: Option<pindesk_render::Mapa>,
        /// Donde esta el raton, en pixeles logicos.
        raton: (f32, f32),
        /// Como en el menu: `Focused(false)` llega antes de tenerlo.
        tuvo_foco: bool,
    },
    Pin {
        pin: Pin,
        ultimo_clic: Option<Instant>,
        /// Donde se pulso el izquierdo, mientras siga pulsado y sin
        /// arrastrar todavia (ver `ARRASTRE_MINIMO`).
        pulsado: Option<(f64, f64)>,
        /// Donde esta el raton dentro del pin.
        raton: (f64, f64),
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
    /// Donde esta el raton dentro del menu abierto (para saber que se
    /// elige al soltar: el evento de soltar no trae la posicion).
    raton_en_menu: Option<(i32, i32)>,
    cx: ui::Contexto,
    motor: pindesk_render::MotorRender,
    /// El atajo de capturar, para ensenarlo en el panel.
    atajo: String,
    pines_ocultos: bool,
    /// Los clics atraviesan los pines.
    paso_clics: bool,
    callados: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Cuando toca repintar las ventanas que laten (`Pantalla::latido`).
    latido: Option<Instant>,
    /// Cuando toca volver a mirar si hay algo a pantalla completa (para
    /// esconder la pestana, como en Windows), y si esta escondida.
    mirar_completa: Option<Instant>,
    pestana_escondida: bool,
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
        // Lo copiado por PinDesk no vuelve a entrar en la bandeja.
        let rgba = img.rgba();
        crate::vigia_portapapeles::propio(crate::vigia_portapapeles::huella_de_pixeles(
            img.ancho as usize,
            img.alto as usize,
            &rgba,
        ));
        let datos = arboard::ImageData {
            width: img.ancho as usize,
            height: img.alto as usize,
            bytes: rgba.into(),
        };
        if let Some(p) = self.portapapeles()
            && let Err(e) = p.set_image(datos)
        {
            avisar("No se pudo copiar", &e.to_string());
        }
    }

    fn copiar_texto(&mut self, t: &str) {
        crate::vigia_portapapeles::propio(crate::vigia_portapapeles::huella_de_texto(t));
        if let Some(p) = self.portapapeles()
            && let Err(e) = p.set_text(t)
        {
            avisar("No se pudo copiar", &e.to_string());
        }
    }

    /// «Guardar»: en la carpeta de Imagenes del usuario (`~/Imágenes/PinDesk`),
    /// donde la busca cualquier otro programa, y en la galeria de PinDesk.
    fn guardar(&mut self, img: &Imagen) {
        self.a_la_galeria(img);
        let carpeta = crate::escritorio::carpeta_de_imagenes();
        let hecho = std::fs::create_dir_all(&carpeta)
            .map_err(|e| format!("{}: {e}", carpeta.display()))
            .and_then(|()| {
                let ruta =
                    datos::ruta_nueva_en(&carpeta, pindesk_sistema::entorno::ahora_local_ms());
                datos::guardar_png(&ruta, img).map(|()| ruta)
            });
        match hecho {
            Ok(r) => avisar("Guardada en Imágenes", &r.display().to_string()),
            Err(e) => avisar("No se pudo guardar", &e),
        }
    }

    /// Toda captura que sale de la seleccion queda en la galeria, como en
    /// Windows (la pila de capturas), escrita en otro hilo.
    fn a_la_galeria(&self, img: &Imagen) {
        let (raiz, img, p) = (self.raiz.clone(), img.clone(), self.proxy.clone());
        std::thread::spawn(move || {
            match datos::guardar_en_galeria(&raiz, &img) {
                // Y a la bandeja temporal, como cada captura en Windows.
                Ok(r) => {
                    // Suelta, o sumada a la tanda con «Agrupar» armado.
                    if let Err(e) = crate::bandeja_temporal::meter_captura(&raiz, &r) {
                        eprintln!("pindesk: la bandeja no guardo la captura: {e}");
                    }
                }
                Err(e) => eprintln!("pindesk: la galeria no guardo la captura: {e}"),
            }
            let _ = p.send_event(Evento::Refrescar);
        });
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
        // La ventana nueva (la seleccion o un pin) recibe el teclado: en
        // X11 sin gestor de ventanas, o con uno que no da el foco a lo que
        // se abre, Esc y los atajos no llegarian. La pestana del borde, no:
        // no roba el foco.
        let opacidad = match &tipo {
            Tipo::Ui { pantalla, .. } => pantalla.opacidad(),
            _ => None,
        };
        match opacidad {
            Some(o) => poner_opacidad_x11(&win, o),
            None => win.focus_window(),
        }
        self.ventanas.insert(win.id(), Ventana { win, sup, tipo });
    }

    fn orden(&mut self, el: &ActiveEventLoop, o: Orden) {
        match o {
            Orden::Capturar
            | Orden::CapturarYCopiar
            | Orden::AnotarPantalla
            | Orden::CapturarUltima
            | Orden::Cuentagotas => {
                let abierta = self
                    .ventanas
                    .values()
                    .any(|v| matches!(v.tipo, Tipo::Seleccion { .. }));
                if self.capturando || abierta {
                    return;
                }
                self.capturando = true;
                let destino = match o {
                    Orden::CapturarYCopiar => Destino::Copiar,
                    Orden::AnotarPantalla => Destino::Anotar,
                    Orden::CapturarUltima if self.ultima_zona.is_some() => Destino::UltimaZona,
                    Orden::Cuentagotas => Destino::Color,
                    _ => Destino::Elegir,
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
                let raiz = self.raiz.clone();
                self.abrir_ui(el, "galeria", || {
                    let atr = Window::default_attributes()
                        .with_title("PinDesk — galería")
                        .with_inner_size(winit::dpi::LogicalSize::new(1180.0, 780.0))
                        .with_min_inner_size(winit::dpi::LogicalSize::new(520.0, 360.0));
                    (atr, Box::new(Galeria::nueva(raiz)) as Box<dyn PantallaUi>)
                });
            }
            Orden::AbrirPinDesk => {
                let raiz = self.raiz.clone();
                let oscuro = crate::escritorio::oscuro(&raiz);
                self.abrir_ui(el, "chats", || {
                    // Sin el marco del escritorio: la barra de titulo es la
                    // de Windows, con el interruptor «Chat · Funciones».
                    let atr = Window::default_attributes()
                        .with_title("PinDesk")
                        .with_decorations(false)
                        .with_inner_size(winit::dpi::LogicalSize::new(1100.0, 720.0))
                        .with_min_inner_size(winit::dpi::LogicalSize::new(760.0, 480.0));
                    (
                        atr,
                        Box::new(Principal::nueva(raiz, oscuro)) as Box<dyn PantallaUi>,
                    )
                });
            }
            Orden::AbrirPanel => self.abrir_panel(el),
            Orden::BandejaTemporal => self.abrir_bandeja_temporal(el),
            Orden::AlternarBandejaTemporal => {
                let abiertas: Vec<WindowId> = self
                    .ventanas
                    .iter()
                    .filter(|(_, v)| matches!(&v.tipo, Tipo::Ui { pantalla, .. } if pantalla.nombre() == "bandeja"))
                    .map(|(id, _)| *id)
                    .collect();
                if abiertas.is_empty() {
                    self.abrir_bandeja_temporal(el);
                } else {
                    for id in abiertas {
                        self.ventanas.remove(&id);
                    }
                }
            }
            Orden::AbrirPestana => self.abrir_pestana(el),
            Orden::MenuPestana => self.abrir_menu_pestana(el),
            Orden::AgruparCapturas => {
                crate::bandeja_temporal::armar(!crate::bandeja_temporal::agrupando());
                self.refrescar_ui();
            }
            Orden::LimpiarBandeja => {
                crate::bandeja_temporal::vaciar(&self.raiz);
                self.refrescar_ui();
            }
            Orden::AbrirBase(id, vista) => {
                self.orden(el, Orden::AbrirPinDesk);
                let chat = format!("col{id}");
                let codigo = vista.map(|v| format!("vista:{v}"));
                for v in self.ventanas.values_mut() {
                    if let Tipo::Ui { pantalla, .. } = &mut v.tipo
                        && pantalla.abrir_base(&chat, codigo.as_deref())
                    {
                        v.win.request_redraw();
                    }
                }
            }
            Orden::AUnaBase(ruta) => {
                self.orden(el, Orden::AbrirPinDesk);
                for v in self.ventanas.values_mut() {
                    if let Tipo::Ui { pantalla, .. } = &mut v.tipo
                        && pantalla.a_una_base(vec![ruta.clone()])
                    {
                        v.win.request_redraw();
                    }
                }
            }
            Orden::AbrirSincronizar => {
                if let Some(s) = crate::sincro::servicio() {
                    let oscuro = crate::escritorio::oscuro(&self.raiz);
                    self.abrir_ui(el, "sincronizar", || {
                        crate::sincro::ventana::abrir(s, oscuro)
                    });
                }
            }
            Orden::SincronizarYa => {
                if let Some(s) = crate::sincro::servicio() {
                    s.sincronizar_ya();
                }
            }
            Orden::Funcion(f) => self.abrir_funcion(el, f),
            Orden::AbrirLienzo(proyecto, referencia) => {
                let oscuro = crate::escritorio::oscuro(&self.raiz);
                let l = crate::funciones::lienzo::Lienzo::abrir(
                    self.raiz.clone(),
                    &proyecto,
                    &referencia,
                    oscuro,
                );
                let atr = Window::default_attributes()
                    .with_title("PinDesk — lienzo")
                    .with_inner_size(winit::dpi::LogicalSize::new(1100.0, 800.0))
                    .with_min_inner_size(winit::dpi::LogicalSize::new(480.0, 360.0));
                self.crear_ventana(
                    el,
                    atr,
                    Tipo::Ui {
                        pantalla: Box::new(l),
                        mapa: None,
                        raton: (-1.0, -1.0),
                        tuvo_foco: false,
                    },
                );
            }
            Orden::AbrirVoz => {
                let oscuro = crate::escritorio::oscuro(&self.raiz);
                self.abrir_ui(el, "voz", || {
                    let atr = Window::default_attributes()
                        .with_title("PinDesk — Voz y dictado")
                        .with_inner_size(winit::dpi::LogicalSize::new(600.0, 720.0))
                        .with_min_inner_size(winit::dpi::LogicalSize::new(440.0, 560.0));
                    (
                        atr,
                        Box::new(crate::voz::ajustes::VozAjustes::nueva(oscuro))
                            as Box<dyn PantallaUi>,
                    )
                });
            }
            Orden::AbrirAjustes => {
                let f = pindesk_sistema::nombre::ajustes_en(&self.raiz);
                if !f.exists() {
                    let _ = std::fs::create_dir_all(&self.raiz);
                    let _ = std::fs::write(
                        &f,
                        "# Ajustes de PinDesk (los mismos que en Windows).\n\n[atajos]\n# El atajo de capturar (X11). Vacio: sin atajo.\nregion = \"Ctrl+Alt+X\"\n",
                    );
                }
                abrir_con_el_escritorio(&f);
            }
            Orden::CapturarEn(segundos) => {
                let p = self.proxy.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(u64::from(segundos)));
                    let _ = p.send_event(Evento::Orden(Orden::Capturar));
                });
            }
            Orden::OcultarPines => {
                self.pines_ocultos = !self.pines_ocultos;
                for v in self.ventanas.values() {
                    if matches!(v.tipo, Tipo::Pin { .. }) {
                        v.win.set_visible(!self.pines_ocultos);
                    }
                }
                self.ventanas
                    .retain(|_, v| !matches!(v.tipo, Tipo::Menu { .. }));
            }
            Orden::CerrarPines => {
                self.ventanas
                    .retain(|_, v| !matches!(v.tipo, Tipo::Pin { .. } | Tipo::Menu { .. }));
            }
            Orden::DejarPasarClics => {
                self.paso_clics = !self.paso_clics;
                for v in self.ventanas.values() {
                    if matches!(v.tipo, Tipo::Pin { .. }) {
                        let _ = v.win.set_cursor_hittest(!self.paso_clics);
                    }
                }
                if self.paso_clics {
                    avisar(
                        "Los clics atraviesan los pines",
                        "Para volver a usarlos: el panel de la bandeja o «pindesk dejar-pasar».",
                    );
                }
                self.refrescar_ui();
            }
            Orden::SilenciarAtajos => {
                use std::sync::atomic::Ordering;
                let antes = self.callados.fetch_xor(true, Ordering::Relaxed);
                avisar(
                    if antes {
                        "Atajos de PinDesk de vuelta"
                    } else {
                        "Atajos de PinDesk en silencio"
                    },
                    "El atajo de capturar se cambia en el panel de la bandeja.",
                );
                self.refrescar_ui();
            }
            Orden::AbrirCarpetaGaleria => {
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
                destino: d,
                mapa: None,
            },
        );
    }

    /// Abre un pin con `img`; `sitio` es donde ponerlo en la pantalla (la
    /// zona de la captura); sin sitio, centrado.
    fn abrir_pin(&mut self, el: &ActiveEventLoop, img: Imagen, sitio: Option<(i32, i32)>) {
        // Un pin nuevo con los demas ocultos: vuelven todos (como en
        // Windows, ocultar no es perderlos).
        if self.pines_ocultos {
            self.pines_ocultos = false;
            for v in self.ventanas.values() {
                if matches!(v.tipo, Tipo::Pin { .. }) {
                    v.win.set_visible(true);
                }
            }
        }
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
                pulsado: None,
                raton: (0.0, 0.0),
            },
        );
        if self.paso_clics {
            for v in self.ventanas.values() {
                if matches!(v.tipo, Tipo::Pin { .. }) {
                    let _ = v.win.set_cursor_hittest(false);
                }
            }
        }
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
        if let Tipo::Ui { pantalla, mapa, .. } = &mut v.tipo {
            if mapa
                .as_ref()
                .is_none_or(|m| m.tamano() != (w.get(), h.get()))
            {
                *mapa = self.motor.mapa_de_dibujo(w.get(), h.get()).ok();
            }
            let Some(m) = mapa.as_ref() else {
                return;
            };
            let escala = v.win.scale_factor() as f32;
            let (lw, lh) = (w.get() as f32 / escala, h.get() as f32 / escala);
            let cx = &mut self.cx;
            let _ = self.motor.dibujar(m, |p| {
                p.con_escala((0.0, 0.0), escala, escala, |p| {
                    pantalla.pintar(p, cx, lw, lh);
                });
            });
            m.volcar_en(&mut buf, pantalla.fondo());
            v.win.pre_present_notify();
            let _ = buf.present();
            return;
        }
        let mut l = Lienzo {
            px: &mut buf,
            ancho: w.get() as i32,
            alto: h.get() as i32,
        };
        match &mut v.tipo {
            Tipo::Seleccion {
                pantalla,
                sel,
                destino,
                mapa,
                ..
            } => {
                if sel
                    .as_ref()
                    .is_none_or(|s| s.tamano_de_ventana() != (tam.width as i32, tam.height as i32))
                {
                    let ultima = self.ultima_zona;
                    let chats = chat::proyectos(&self.raiz)
                        .into_iter()
                        .map(|f| (f.id, f.nombre))
                        .collect();
                    let s = Seleccion::nueva(pantalla.clone(), (tam.width, tam.height), ultima)
                        .con_chats(chats)
                        .con_escala_ui(v.win.scale_factor() as f32);
                    *sel = Some(Box::new(match destino {
                        Destino::Anotar => s.empezando(seleccion::Empezar::Anotar),
                        Destino::UltimaZona => s.empezando(seleccion::Empezar::UltimaZona),
                        Destino::Color => s.como_cuentagotas(),
                        _ => s,
                    }));
                }
                if let Some(s) = sel {
                    s.pintar(&mut l, self.letra.as_ref());
                    // Lo de encima, con el Pintor, sobre lo ya pintado.
                    if mapa
                        .as_ref()
                        .is_none_or(|m| m.tamano() != (w.get(), h.get()))
                    {
                        *mapa = self.motor.mapa_de_dibujo(w.get(), h.get()).ok();
                    }
                    if let Some(m) = mapa.as_ref() {
                        m.cargar_desde(l.px);
                        let _ = self.motor.dibujar(m, |p| s.pintar_encima(p));
                        m.volcar_en(l.px, 0);
                    }
                }
            }
            Tipo::Pin { pin, .. } => pin.pintar(&mut l),
            Tipo::Menu { menu, .. } => menu.pintar(&mut l, self.letra.as_ref()),
            Tipo::Ui { .. } => {}
        }
        v.win.pre_present_notify();
        let _ = buf.present();
        if let Tipo::Menu {
            tuvo_foco: false, ..
        } = v.tipo
        {
            subir_x11(&v.win);
        }
    }

    fn accion_de_seleccion(&mut self, el: &ActiveEventLoop, id: WindowId, a: Accion) {
        let cerrar = !matches!(a, Accion::Nada | Accion::Repintar);
        let (zona, monitor) = match self.ventanas.get(&id) {
            Some(Ventana {
                tipo: Tipo::Seleccion { sel, monitor, .. },
                ..
            }) => (sel.as_ref().and_then(|s| s.zona()), *monitor),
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
            Accion::Copiar(img) => {
                self.a_la_galeria(&img);
                self.copiar_imagen(&img);
            }
            Accion::CopiarColor(hex) => {
                self.copiar_texto(&hex);
                avisar("Color copiado", &hex);
            }
            Accion::Guardar(img) => self.guardar(&img),
            Accion::AlChat(img, chat_id, comentario) => {
                self.a_la_galeria(&img);
                self.al_chat(&img, &chat_id, &comentario);
            }
            Accion::Pinear(img, r) => {
                self.a_la_galeria(&img);
                self.abrir_pin(el, img, Some((monitor.x + r.x, monitor.y + r.y)));
            }
        }
    }

    /// Abre el menu del pin `pin` con la esquina en `raton` (pantalla).
    fn abrir_menu(&mut self, el: &ActiveEventLoop, pin: WindowId, raton: (i32, i32)) {
        // Un menu a la vez: el de otro pin se cierra.
        self.ventanas
            .retain(|_, v| !matches!(v.tipo, Tipo::Menu { .. }));
        let tam = Menu::tamano(self.letra.as_ref());
        let pantalla = el
            .available_monitors()
            .map(|m| {
                let (p, s) = (m.position(), m.size());
                Rect::nuevo(p.x, p.y, s.width as i32, s.height as i32)
            })
            .find(|r| r.contiene(raton))
            .unwrap_or(Rect::nuevo(0, 0, 1920, 1080));
        let (x, y) = Menu::sitio(raton, tam, pantalla);
        let atr = Window::default_attributes()
            .with_title("PinDesk — menú")
            .with_decorations(false)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_inner_size(PhysicalSize::new(tam.0, tam.1))
            .with_position(PhysicalPosition::new(x, y));
        // En X11, como los menus de GTK o Qt: una ventana que el escritorio
        // no maneja (override-redirect). Si la manejara, decidiria el orden
        // y dejaba el menu tapado por su pin, que tambien es «siempre
        // encima» y acaba de subir al pulsarlo.
        let atr = {
            use winit::platform::x11::WindowAttributesExtX11;
            atr.with_override_redirect(captura::sesion() == Sesion::X11)
        };
        self.crear_ventana(
            el,
            atr,
            Tipo::Menu {
                menu: Menu::nuevo(),
                pin,
                tuvo_foco: false,
            },
        );
    }

    fn evento_de_menu(&mut self, id: WindowId, ev: WindowEvent) {
        let Some(Ventana {
            win,
            tipo:
                Tipo::Menu {
                    menu,
                    pin,
                    tuvo_foco,
                },
            ..
        }) = self.ventanas.get_mut(&id)
        else {
            return;
        };
        let ancho = win.inner_size().width as i32;
        let r = match ev {
            WindowEvent::CursorMoved { position, .. } => {
                let p = (position.x as i32, position.y as i32);
                self.raton_en_menu = Some(p);
                menu.raton_movido(ancho, p)
            }
            WindowEvent::CursorLeft { .. } => menu.raton_movido(ancho, (-1, -1)),
            WindowEvent::MouseInput {
                state: ElementState::Released,
                ..
            } => {
                let p = self.raton_en_menu.unwrap_or((-1, -1));
                menu.soltar(ancho, p)
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                match event.logical_key {
                    Key::Named(NamedKey::Escape) => Respuesta::Cerrar,
                    Key::Named(NamedKey::ArrowDown) => menu.flecha(true),
                    Key::Named(NamedKey::ArrowUp) => menu.flecha(false),
                    Key::Named(NamedKey::Enter) => menu.intro(),
                    _ => Respuesta::Nada,
                }
            }
            WindowEvent::Focused(true) => {
                *tuvo_foco = true;
                // El pin y el menu son «siempre encima», y el escritorio
                // deja arriba el pin que se acaba de pulsar: sin subirlo,
                // el menu sale tapado por su propio pin.
                subir_x11(win);
                Respuesta::Nada
            }
            // Clic fuera (otra ventana se lleva el foco): se va, como un
            // menu de cualquier escritorio.
            WindowEvent::Focused(false) if *tuvo_foco => Respuesta::Cerrar,
            _ => Respuesta::Nada,
        };
        let pin = *pin;
        match r {
            Respuesta::Nada => {}
            Respuesta::Repintar => win.request_redraw(),
            Respuesta::Cerrar => {
                self.ventanas.remove(&id);
                self.raton_en_menu = None;
                self.devolver_foco(pin);
            }
            Respuesta::Elegida(o) => {
                self.ventanas.remove(&id);
                self.raton_en_menu = None;
                self.devolver_foco(pin);
                self.opcion_del_menu(pin, o);
            }
        }
    }

    /// El menu abierto de `pin`, si lo tiene.
    fn menu_de(&self, pin: WindowId) -> Option<WindowId> {
        self.ventanas.iter().find_map(|(id, v)| match v.tipo {
            Tipo::Menu { pin: p, .. } if p == pin => Some(*id),
            _ => None,
        })
    }

    /// El teclado vuelve al pin del menu que se cerro.
    fn devolver_foco(&self, pin: WindowId) {
        if let Some(v) = self.ventanas.get(&pin) {
            v.win.focus_window();
        }
    }

    fn opcion_del_menu(&mut self, id: WindowId, o: Opcion) {
        let Some(Ventana {
            tipo: Tipo::Pin { pin, .. },
            ..
        }) = self.ventanas.get_mut(&id)
        else {
            return;
        };
        let a = match o {
            Opcion::Copiar => AccionPin::Copiar,
            Opcion::Guardar => AccionPin::Guardar,
            Opcion::TamanoReal => pin.tamano_real(),
            Opcion::Acercar => pin.rueda(1.0),
            Opcion::Alejar => pin.rueda(-1.0),
            Opcion::Cerrar => AccionPin::Cerrar,
        };
        self.accion_de_pin(id, a);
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
                // Y su menu, si estaba abierto.
                self.ventanas
                    .retain(|_, v| !matches!(v.tipo, Tipo::Menu { pin, .. } if pin == id));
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

/// Las ventanas con interfaz: abrirlas, pasarles los eventos y hacer lo que
/// piden.
impl App {
    /// Trae al frente la ventana `nombre` si ya esta abierta; si no, la abre
    /// con lo que da `hacer`.
    fn abrir_ui(
        &mut self,
        el: &ActiveEventLoop,
        nombre: &str,
        hacer: impl FnOnce() -> (winit::window::WindowAttributes, Box<dyn PantallaUi>),
    ) {
        for v in self.ventanas.values_mut() {
            if let Tipo::Ui { pantalla, .. } = &mut v.tipo
                && pantalla.nombre() == nombre
            {
                pantalla.refrescar();
                v.win.set_minimized(false);
                v.win.focus_window();
                v.win.request_redraw();
                return;
            }
        }
        let (atr, pantalla) = hacer();
        self.crear_ventana(
            el,
            atr,
            Tipo::Ui {
                pantalla,
                mapa: None,
                raton: (-1.0, -1.0),
                tuvo_foco: false,
            },
        );
    }

    /// La bandeja temporal: una columna pegada al lado derecho del monitor
    /// del raton, siempre encima (como en Windows). Una sola.
    /// **Una de las Funciones** (la rejilla, `pindesk funcion <nombre>`).
    fn abrir_funcion(&mut self, el: &ActiveEventLoop, f: pindesk_ui::funciones::Funcion) {
        use pindesk_ui::funciones::Funcion as F;
        match f {
            F::Galeria => self.orden(el, Orden::AbrirGaleria),
            otra => {
                let raiz = self.raiz.clone();
                let oscuro = crate::escritorio::oscuro(&raiz);
                self.abrir_ui(el, otra.nombre(), || {
                    crate::funciones::ventana(otra, raiz, oscuro)
                });
            }
        }
    }

    /// **La pestana de la bandeja** en el borde derecho del monitor
    /// principal (solo X11: en Wayland una ventana no elige su sitio). Una
    /// sola; con `[capturas] pestana_bandeja = false`, ninguna.
    fn abrir_pestana(&mut self, el: &ActiveEventLoop) {
        if captura::sesion() != Sesion::X11 || !crate::pestana::encendida(&self.raiz) {
            return;
        }
        let ya = self.ventanas.values().any(
            |v| matches!(&v.tipo, Tipo::Ui { pantalla, .. } if pantalla.nombre() == "pestana"),
        );
        if ya {
            return;
        }
        let (mx, my, mw, mh, escala) = monitor_principal(el);
        let f = crate::pestana::fraccion_guardada(&self.raiz);
        let (x, y, w, h) = crate::pestana::sitio((mx, my, mw, mh), escala, f);
        let atr = {
            use winit::platform::x11::{WindowAttributesExtX11, WindowType};
            Window::default_attributes()
                .with_title("PinDesk — pestaña de la bandeja")
                .with_decorations(false)
                .with_resizable(false)
                .with_active(false)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .with_inner_size(PhysicalSize::new(w, h))
                .with_position(PhysicalPosition::new(x, y))
                .with_x11_window_type(vec![WindowType::Utility])
        };
        let oscuro = crate::escritorio::oscuro(&self.raiz);
        let pantalla = crate::pestana::Pestana::nueva(self.raiz.clone(), oscuro);
        self.crear_ventana(
            el,
            atr,
            Tipo::Ui {
                pantalla: Box::new(pantalla),
                mapa: None,
                raton: (-1.0, -1.0),
                tuvo_foco: false,
            },
        );
    }

    /// La pestana se movio (arrastrada): pegada otra vez al borde derecho,
    /// y su altura se recuerda.
    fn pestana_movida(&mut self, el: &ActiveEventLoop, id: WindowId) {
        let Some(v) = self.ventanas.get(&id) else {
            return;
        };
        let (mx, my, mw, mh, escala) = monitor_principal(el);
        let (Ok(pos), tam) = (v.win.outer_position(), v.win.outer_size()) else {
            return;
        };
        let f = crate::pestana::fraccion_de((mx, my, mw, mh), pos.y, tam.height);
        let (x, y, _, _) = crate::pestana::sitio((mx, my, mw, mh), escala, f);
        if (pos.x, pos.y) != (x, y) {
            v.win.set_outer_position(PhysicalPosition::new(x, y));
        }
        crate::pestana::guardar_fraccion(&self.raiz, f);
    }

    fn es_pestana(&self, id: WindowId) -> bool {
        self.ventanas.get(&id).is_some_and(
            |v| matches!(&v.tipo, Tipo::Ui { pantalla, .. } if pantalla.nombre() == "pestana"),
        )
    }

    fn abrir_bandeja_temporal(&mut self, el: &ActiveEventLoop) {
        let (mx, my, mw, mh, escala) = monitor_de(el, raton_x11());
        let raiz = self.raiz.clone();
        // Con la pestana del borde, la bandeja sale a su lado (no encima).
        let pestana_x = self
            .ventanas
            .values()
            .find(
                |v| matches!(&v.tipo, Tipo::Ui { pantalla, .. } if pantalla.nombre() == "pestana"),
            )
            .and_then(|v| v.win.outer_position().ok())
            .map(|p| p.x)
            .filter(|x| *x > mx && *x <= mx + mw);
        self.abrir_ui(el, "bandeja", || {
            let (w, h) = (
                (380.0 * escala) as i32,
                ((680.0 * escala) as i32).min(mh - 48),
            );
            let atr = Window::default_attributes()
                .with_title("PinDesk — bandeja")
                .with_window_level(WindowLevel::AlwaysOnTop)
                .with_inner_size(PhysicalSize::new(w as u32, h as u32))
                .with_min_inner_size(winit::dpi::LogicalSize::new(300.0, 320.0))
                .with_position(PhysicalPosition::new(
                    pestana_x.map_or(mx + mw - w - 16, |px| px - w - 8),
                    my + (mh - h) / 2,
                ));
            (
                atr,
                Box::new(crate::bandeja_temporal::Bandeja::nueva(raiz)) as Box<dyn PantallaUi>,
            )
        });
    }

    /// **El menu de la pestana** (su clic derecho): junto a ella, por dentro
    /// de la pantalla.
    fn abrir_menu_pestana(&mut self, el: &ActiveEventLoop) {
        let Some((px, py)) = self
            .ventanas
            .values()
            .find(
                |v| matches!(&v.tipo, Tipo::Ui { pantalla, .. } if pantalla.nombre() == "pestana"),
            )
            .and_then(|v| v.win.outer_position().ok())
            .map(|p| (p.x, p.y))
        else {
            return;
        };
        let (_, my, _, mh, escala) = monitor_principal(el);
        let (w, h) = (
            (crate::pestana::ANCHO_MENU as f64 * escala) as i32,
            (crate::pestana::MenuPestana::alto() as f64 * escala) as i32,
        );
        let y = py.clamp(my, my + mh - h);
        let oscuro = crate::escritorio::oscuro(&self.raiz);
        let atr = {
            use winit::platform::x11::{WindowAttributesExtX11, WindowType};
            Window::default_attributes()
                .with_title("PinDesk — menú de la pestaña")
                .with_decorations(false)
                .with_resizable(false)
                .with_window_level(WindowLevel::AlwaysOnTop)
                .with_inner_size(PhysicalSize::new(w as u32, h as u32))
                .with_position(PhysicalPosition::new(px - w - 4, y))
                .with_x11_window_type(vec![WindowType::PopupMenu])
        };
        self.abrir_ui(el, "menu-pestana", || {
            (
                atr,
                Box::new(crate::pestana::MenuPestana::nuevo(oscuro)) as Box<dyn PantallaUi>,
            )
        });
    }

    /// Cada segundo, con la pestana abierta: si la ventana activa esta a
    /// pantalla completa (una pelicula, una presentacion), la pestana se
    /// esconde y vuelve al salir. Devuelve cuando hay que volver a mirar.
    fn mirar_pantalla_completa(&mut self) -> Option<Instant> {
        let pestana = self.ventanas.values().find(
            |v| matches!(&v.tipo, Tipo::Ui { pantalla, .. } if pantalla.nombre() == "pestana"),
        )?;
        let ahora = Instant::now();
        if self.mirar_completa.is_some_and(|t| ahora < t) {
            return self.mirar_completa;
        }
        let completa = activa_a_pantalla_completa_x11();
        if completa != self.pestana_escondida {
            self.pestana_escondida = completa;
            pestana.win.set_visible(!completa);
            if !completa {
                pestana.win.request_redraw();
            }
        }
        let espera = espera_pantalla_completa(completa, ms_sin_tocar_x11());
        self.mirar_completa = Some(ahora + Duration::from_millis(espera));
        self.mirar_completa
    }

    /// El panel de la bandeja, junto al raton (como sale junto al icono), o
    /// lo cierra si ya estaba abierto.
    fn abrir_panel(&mut self, el: &ActiveEventLoop) {
        let abierto: Vec<WindowId> = self
            .ventanas
            .iter()
            .filter(|(_, v)| matches!(&v.tipo, Tipo::Ui { pantalla, .. } if pantalla.nombre() == "panel"))
            .map(|(id, _)| *id)
            .collect();
        if !abierto.is_empty() {
            for id in abierto {
                self.ventanas.remove(&id);
            }
            return;
        }
        let raton = raton_x11();
        let (mx, my, mw, mh, escala) = monitor_de(el, raton);
        let (pw, ph) = (
            (f64::from(panel::ANCHO) * escala) as i32,
            ((f64::from(panel::ALTO) * escala) as i32).min(mh - 24),
        );
        // Sin raton conocido (Wayland), abajo a la derecha, junto al reloj.
        let (rx, ry) = raton.unwrap_or((mx + mw - 12, my + mh - 12));
        let x = (rx - pw / 2).clamp(mx + 12, mx + mw - pw - 12);
        let y = if ry > my + mh / 2 {
            ry - ph - 12
        } else {
            ry + 12
        }
        .clamp(my + 12, (my + mh - ph - 12).max(my));
        let pines = self
            .ventanas
            .values()
            .filter(|v| matches!(v.tipo, Tipo::Pin { .. }))
            .count();
        let atr = Window::default_attributes()
            .with_title("PinDesk — panel")
            .with_decorations(false)
            .with_resizable(false)
            .with_window_level(WindowLevel::AlwaysOnTop)
            .with_inner_size(PhysicalSize::new(pw as u32, ph as u32))
            .with_position(PhysicalPosition::new(x, y));
        let pantalla = Panel::nuevo(
            self.raiz.clone(),
            self.atajo.clone(),
            panel::Estado {
                pines,
                ocultos: self.pines_ocultos,
                paso_clics: self.paso_clics,
                callados: self.callados.load(std::sync::atomic::Ordering::Relaxed),
                sesion: match captura::sesion() {
                    Sesion::X11 => "X11",
                    Sesion::Wayland => "Wayland",
                },
            },
        );
        self.crear_ventana(
            el,
            atr,
            Tipo::Ui {
                pantalla: Box::new(pantalla),
                mapa: None,
                raton: (-1.0, -1.0),
                tuvo_foco: false,
            },
        );
    }

    /// Que vuelvan a leer del disco (una captura guardada, un mensaje).
    fn refrescar_ui(&mut self) {
        for v in self.ventanas.values_mut() {
            if let Tipo::Ui { pantalla, .. } = &mut v.tipo {
                pantalla.refrescar();
                v.win.request_redraw();
            }
        }
    }

    fn evento_de_ui(&mut self, el: &ActiveEventLoop, id: WindowId, ev: WindowEvent, ctrl: bool) {
        let Some(Ventana {
            win,
            tipo:
                Tipo::Ui {
                    pantalla,
                    raton,
                    tuvo_foco,
                    ..
                },
            ..
        }) = self.ventanas.get_mut(&id)
        else {
            return;
        };
        let escala = win.scale_factor() as f32;
        let r = match ev {
            WindowEvent::CursorMoved { position, .. } => {
                *raton = (position.x as f32 / escala, position.y as f32 / escala);
                if pantalla.marco_propio() {
                    let borde = borde_de(win, position.x, position.y);
                    win.set_cursor(borde.map_or(CursorIcon::Default, cursor_de));
                }
                pantalla.raton(raton.0, raton.1)
            }
            WindowEvent::CursorLeft { .. } => pantalla.fuera(),
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } => match button {
                MouseButton::Left | MouseButton::Right => {
                    if pantalla.opacidad().is_none() {
                        win.focus_window();
                    }
                    let (x, y) = *raton;
                    // Con la barra propia, los bordes cambian el tamano
                    // como los del marco del escritorio.
                    let borde = (pantalla.marco_propio() && button == MouseButton::Left)
                        .then(|| borde_de(win, (x * escala) as f64, (y * escala) as f64))
                        .flatten();
                    match borde {
                        Some(b) => {
                            let _ = win.drag_resize_window(b);
                            RespuestaUi::Nada
                        }
                        None => pantalla.pulsar(x, y, button == MouseButton::Right),
                    }
                }
                _ => RespuestaUi::Nada,
            },
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left | MouseButton::Right,
                ..
            } => pantalla.soltar(raton.0, raton.1),
            WindowEvent::MouseWheel { delta, .. } => {
                let (lado, pasos) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (x, y),
                    MouseScrollDelta::PixelDelta(p) => ((p.x / 60.0) as f32, (p.y / 60.0) as f32),
                };
                if lado != 0.0 && pasos == 0.0 {
                    pantalla.rueda_lado(lado)
                } else {
                    pantalla.rueda(pasos)
                }
            }
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                match tecla_ui(&event, ctrl) {
                    Some(t) => pantalla.tecla(t, ctrl),
                    None => RespuestaUi::Nada,
                }
            }
            WindowEvent::DroppedFile(ruta) => pantalla.soltado(ruta),
            WindowEvent::Focused(true) => {
                *tuvo_foco = true;
                RespuestaUi::Nada
            }
            WindowEvent::Focused(false) if *tuvo_foco && pantalla.efimera() => RespuestaUi::Cerrar,
            _ => RespuestaUi::Nada,
        };
        if matches!(r, RespuestaUi::Repintar)
            && let Some(o) = pantalla.opacidad()
        {
            poner_opacidad_x11(win, o);
        }
        self.respuesta_ui(el, id, r);
    }

    fn respuesta_ui(&mut self, el: &ActiveEventLoop, id: WindowId, r: RespuestaUi) {
        match r {
            RespuestaUi::Nada => {}
            RespuestaUi::Repintar => {
                if let Some(v) = self.ventanas.get(&id) {
                    v.win.request_redraw();
                }
            }
            RespuestaUi::Cerrar => {
                self.ventanas.remove(&id);
            }
            RespuestaUi::Hacer(o) => self.orden(el, o),
            RespuestaUi::HacerYCerrar(o) => {
                self.ventanas.remove(&id);
                // Que el panel se vaya antes de congelar la pantalla.
                if o.mira_la_pantalla() {
                    let p = self.proxy.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(180));
                        let _ = p.send_event(Evento::Orden(o));
                    });
                } else {
                    self.orden(el, o);
                }
            }
            RespuestaUi::CopiarImagen(ruta) => match datos::leer_imagen(&ruta) {
                Ok(img) => {
                    self.copiar_imagen(&img);
                    avisar("Copiada", "La captura está en el portapapeles.");
                }
                Err(e) => avisar("No se pudo copiar", &e),
            },
            RespuestaUi::CopiarTexto(t) => self.copiar_texto(&t),
            RespuestaUi::PegarEnChat(proyecto) => self.pegar_en_chat(&proyecto),
            RespuestaUi::Avisar(t, d) => {
                avisar(&t, &d);
                self.refrescar_ui();
            }
            RespuestaUi::AbrirFuera(ruta) => abrir_con_el_escritorio(&ruta),
            RespuestaUi::RefrescarTodo => self.refrescar_ui(),
            RespuestaUi::ArrastrarVentana => {
                if let Some(v) = self.ventanas.get(&id) {
                    let _ = v.win.drag_window();
                }
            }
            RespuestaUi::Minimizar => {
                if let Some(v) = self.ventanas.get(&id) {
                    v.win.set_minimized(true);
                }
            }
            RespuestaUi::Maximizar => {
                if let Some(v) = self.ventanas.get(&id) {
                    v.win.set_maximized(!v.win.is_maximized());
                }
            }
            RespuestaUi::ElegirArchivo(chat) => {
                let p = self.proxy.clone();
                std::thread::spawn(move || {
                    match crate::escritorio::elegir_archivos("Adjuntar al chat") {
                        Ok(v) if !v.is_empty() => {
                            let _ = p.send_event(Evento::Adjuntar(chat, v));
                        }
                        Ok(_) => {}
                        Err(e) => avisar("No se pudo adjuntar", &e),
                    }
                });
            }
        }
    }

    /// Una captura, como foto en el chat `id`, con su comentario.
    fn al_chat(&mut self, img: &Imagen, id: &str, comentario: &str) {
        let nombre = chat::proyectos(&self.raiz)
            .into_iter()
            .find(|f| f.id == id)
            .map(|f| f.nombre)
            .unwrap_or_default();
        let hecho = self.foto_al_chat(img, id).and_then(|()| {
            if comentario.trim().is_empty() {
                Ok(())
            } else {
                chat::escribir(&self.raiz, id, comentario)
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            }
        });
        self.refrescar_ui();
        match hecho {
            Ok(()) => avisar("En el chat", &format!("La captura está en «{nombre}».")),
            Err(e) => avisar("No se pudo mandar al chat", &e),
        }
    }

    /// Guarda `img` como PNG y la manda al chat de `proyecto`.
    fn foto_al_chat(&mut self, img: &Imagen, proyecto: &str) -> Result<(), String> {
        let tmp = self.raiz.join("tmp");
        let _ = std::fs::create_dir_all(&tmp);
        let ruta = datos::ruta_nueva_en(&tmp, pindesk_sistema::entorno::ahora_local_ms());
        let hecho = datos::guardar_png(&ruta, img)
            .and_then(|()| chat::adjuntar(&self.raiz, proyecto, &ruta).map_err(|e| e.to_string()));
        let _ = std::fs::remove_file(&ruta);
        self.refrescar_ui();
        hecho.map(|_| ())
    }

    /// La imagen copiada, como foto en el chat de `proyecto`.
    fn pegar_en_chat(&mut self, proyecto: &str) {
        let img = match self.portapapeles().map(|p| p.get_image()) {
            Some(Ok(i)) => Imagen::de_rgba(i.width as u32, i.height as u32, &i.bytes),
            Some(Err(_)) => return avisar("Nada que pegar", "No hay ninguna imagen copiada."),
            None => return,
        };
        // Espera en la caja, como lo elegido con el clip.
        let tmp = self.raiz.join("tmp");
        let _ = std::fs::create_dir_all(&tmp);
        let ruta = datos::ruta_nueva_en(&tmp, pindesk_sistema::entorno::ahora_local_ms());
        let hecho = datos::guardar_png(&ruta, &img).and_then(|()| {
            crate::espera::dejar_moviendo(&self.raiz, proyecto, &ruta).map_err(|e| e.to_string())
        });
        let _ = std::fs::remove_file(&ruta);
        match hecho {
            Ok(true) => {}
            Ok(false) => avisar(
                "La caja está llena",
                "Envía lo que espera antes de añadir más.",
            ),
            Err(e) => avisar("No se pudo pegar", &e),
        }
        self.refrescar_ui();
    }
}

/// Abre un fichero o carpeta con la aplicacion del escritorio.
fn abrir_con_el_escritorio(ruta: &std::path::Path) {
    match std::process::Command::new("xdg-open").arg(ruta).spawn() {
        Ok(mut h) => {
            std::thread::spawn(move || h.wait());
        }
        Err(e) => avisar("No se pudo abrir", &e.to_string()),
    }
}

/// La tecla de `winit` a la de las pantallas con interfaz.
fn tecla_ui(e: &winit::event::KeyEvent, ctrl: bool) -> Option<ui::Tecla> {
    use ui::Tecla as T;
    Some(match &e.logical_key {
        Key::Named(NamedKey::Escape) => T::Esc,
        Key::Named(NamedKey::Enter) => T::Intro,
        Key::Named(NamedKey::ArrowUp) => T::Arriba,
        Key::Named(NamedKey::ArrowDown) => T::Abajo,
        Key::Named(NamedKey::ArrowLeft) => T::Izquierda,
        Key::Named(NamedKey::ArrowRight) => T::Derecha,
        Key::Named(NamedKey::Backspace) => T::Borrar,
        Key::Named(NamedKey::Delete) => T::Supr,
        Key::Named(NamedKey::PageDown) => T::AvPag,
        Key::Named(NamedKey::PageUp) => T::RePag,
        Key::Named(NamedKey::Home) => T::Inicio,
        Key::Named(NamedKey::End) => T::Fin,
        Key::Named(NamedKey::Space) if !ctrl => T::Texto(" ".into()),
        Key::Character(s) if ctrl => T::Texto(s.to_string()),
        _ if !ctrl => {
            let t = e.text.as_ref()?;
            if t.chars().any(char::is_control) {
                return None;
            }
            T::Texto(t.to_string())
        }
        _ => return None,
    })
}

/// El identificador X11 de `win`; `None` en Wayland.
fn id_x11(win: &Window) -> Option<u32> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match win.window_handle().ok()?.as_raw() {
        RawWindowHandle::Xlib(h) => Some(h.window as u32),
        RawWindowHandle::Xcb(h) => Some(h.window.get()),
        _ => None,
    }
}

/// La opacidad de `win` en X11 (`_NET_WM_WINDOW_OPACITY`, la aplica el
/// compositor; sin compositor no cambia nada).
fn poner_opacidad_x11(win: &Window, opacidad: f32) {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, PropMode};
    use x11rb::wrapper::ConnectionExt as _;
    let Some(id) = id_x11(win) else {
        return;
    };
    let Ok((c, _)) = x11rb::connect(None) else {
        return;
    };
    let Some(atomo) = c
        .intern_atom(false, b"_NET_WM_WINDOW_OPACITY")
        .ok()
        .and_then(|r| r.reply().ok())
        .map(|r| r.atom)
    else {
        return;
    };
    let valor = (f64::from(opacidad.clamp(0.0, 1.0)) * f64::from(u32::MAX)) as u32;
    let _ = c.change_property32(PropMode::REPLACE, id, atomo, AtomEnum::CARDINAL, &[valor]);
    let _ = c.flush();
}

/// **Una conexion a X11 para lo que se mira a menudo** (si otra ventana esta
/// a pantalla completa y cuanto hace que nadie toca nada), con los atomos ya
/// pedidos: antes cada vistazo abria una conexion y pedia tres atomos.
struct MiradorX11 {
    c: x11rb::rust_connection::RustConnection,
    raiz: u32,
    activa: u32,
    estado: u32,
    completa: u32,
}

thread_local! {
    static MIRADOR_X11: std::cell::RefCell<Option<MiradorX11>> = const { std::cell::RefCell::new(None) };
}

impl MiradorX11 {
    fn abrir() -> Option<MiradorX11> {
        use x11rb::connection::Connection;
        use x11rb::protocol::xproto::ConnectionExt as _;
        let (c, n) = x11rb::connect(None).ok()?;
        let raiz = c.setup().roots[n].root;
        let atomo = |nombre: &[u8]| {
            c.intern_atom(false, nombre)
                .ok()
                .and_then(|r| r.reply().ok())
                .map(|r| r.atom)
        };
        let activa = atomo(b"_NET_ACTIVE_WINDOW")?;
        let estado = atomo(b"_NET_WM_STATE")?;
        let completa = atomo(b"_NET_WM_STATE_FULLSCREEN")?;
        Some(MiradorX11 {
            c,
            raiz,
            activa,
            estado,
            completa,
        })
    }

    /// `None` si la conexion fallo (se vuelve a abrir la proxima vez).
    fn pantalla_completa(&self) -> Option<bool> {
        use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};
        let r = self
            .c
            .get_property(false, self.raiz, self.activa, AtomEnum::WINDOW, 0, 1)
            .ok()?
            .reply()
            .ok()?;
        let Some(ventana) = r.value32().and_then(|mut v| v.next()).filter(|w| *w != 0) else {
            return Some(false);
        };
        // La ventana activa puede irse entre las dos preguntas: eso no es
        // que la conexion fallara.
        Some(
            self.c
                .get_property(false, ventana, self.estado, AtomEnum::ATOM, 0, 32)
                .ok()
                .and_then(|r| r.reply().ok())
                .and_then(|r| r.value32().map(|v| v.collect::<Vec<u32>>()))
                .is_some_and(|v| v.contains(&self.completa)),
        )
    }

    /// Cuanto hace que nadie toca el teclado ni el raton, en ms (la
    /// extension screensaver de X11). `None` si el servidor no la tiene.
    fn ms_sin_tocar(&self) -> Option<u32> {
        use x11rb::protocol::screensaver::ConnectionExt as _;
        self.c
            .screensaver_query_info(self.raiz)
            .ok()?
            .reply()
            .ok()
            .map(|r| r.ms_since_user_input)
    }
}

/// Lo que se pregunta con el [`MiradorX11`] del hilo, abriendolo si hace
/// falta y tirandolo si la conexion fallo.
fn con_mirador_x11<R>(f: impl FnOnce(&MiradorX11) -> Option<R>) -> Option<R> {
    MIRADOR_X11.with_borrow_mut(|m| {
        if m.is_none() {
            *m = MiradorX11::abrir();
        }
        let r = f(m.as_ref()?);
        if r.is_none() {
            *m = None;
        }
        r
    })
}

/// Si la ventana activa esta a pantalla completa (X11, `_NET_WM_STATE`).
fn activa_a_pantalla_completa_x11() -> bool {
    con_mirador_x11(MiradorX11::pantalla_completa).unwrap_or(false)
}

/// Cuanto hace que nadie toca nada en X11, en ms; cero si no se sabe.
fn ms_sin_tocar_x11() -> u32 {
    con_mirador_x11(MiradorX11::ms_sin_tocar).unwrap_or(0)
}

/// **Cada cuanto mirar si otra ventana se puso a pantalla completa**, en ms,
/// como la pestana de Windows en reposo: con el equipo quieto nadie puede
/// poner nada a pantalla completa, y escondida solo hace falta saber cuando
/// se quita.
fn espera_pantalla_completa(escondida: bool, ms_sin_tocar: u32) -> u64 {
    if escondida {
        2_000
    } else if ms_sin_tocar > 3_000 {
        1_500
    } else {
        1_000
    }
}

/// El monitor principal: `(x, y, ancho, alto, escala)`.
fn monitor_principal(el: &ActiveEventLoop) -> (i32, i32, i32, i32, f64) {
    el.primary_monitor()
        .or_else(|| el.available_monitors().next())
        .map(|m| {
            (
                m.position().x,
                m.position().y,
                m.size().width as i32,
                m.size().height as i32,
                m.scale_factor(),
            )
        })
        .unwrap_or((0, 0, 1920, 1080, 1.0))
}

/// Sube `win` encima de las demas en X11 (`XRaiseWindow`); en Wayland no
/// hace falta ni se puede (lo decide el compositor).
fn subir_x11(win: &Window) {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt as _, StackMode};
    let Some(id) = id_x11(win) else {
        return;
    };
    let Ok((c, _)) = x11rb::connect(None) else {
        return;
    };
    let _ = c.configure_window(id, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
    let _ = c.flush();
}

/// Cuantos pixeles hay que mover con el boton pulsado para que un clic en
/// un pin pase a ser arrastrarlo (lo de Windows: `SM_CXDRAG`, 4).
const ARRASTRE_MINIMO: f64 = 4.0;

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
        Key::Named(NamedKey::Backspace) => T::Borrar,
        Key::Named(NamedKey::Tab) => T::Tab,
        Key::Named(NamedKey::Space) => T::Letra(' '),
        Key::Character(s) => T::Letra(s.chars().next()?),
        _ => return None,
    })
}

impl ApplicationHandler<Evento> for App {
    fn resumed(&mut self, _el: &ActiveEventLoop) {}

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        // Las que laten (el reloj de Grabar) se repintan cada medio segundo;
        // sin ninguna, se espera a los eventos sin gastar nada.
        let laten: Vec<WindowId> = self
            .ventanas
            .iter()
            .filter(|(_, v)| matches!(&v.tipo, Tipo::Ui { pantalla, .. } if pantalla.latido()))
            .map(|(id, _)| *id)
            .collect();
        let completa = self.mirar_pantalla_completa();
        if laten.is_empty() {
            self.latido = None;
            el.set_control_flow(match completa {
                Some(t) => winit::event_loop::ControlFlow::WaitUntil(t),
                None => winit::event_loop::ControlFlow::Wait,
            });
            return;
        }
        let ahora = Instant::now();
        let toca = self.latido.is_none_or(|t| ahora >= t);
        if toca {
            for id in &laten {
                if let Some(v) = self.ventanas.get(id) {
                    v.win.request_redraw();
                }
            }
            self.latido = Some(ahora + Duration::from_millis(500));
        }
        if let Some(t) = self.latido {
            let t = completa.map_or(t, |c| c.min(t));
            el.set_control_flow(winit::event_loop::ControlFlow::WaitUntil(t));
        }
    }

    fn user_event(&mut self, el: &ActiveEventLoop, e: Evento) {
        match e {
            Evento::Orden(o) => self.orden(el, o),
            Evento::Capturada(r, d) => self.capturada(el, r, d),
            // Lo elegido con el clip espera en la caja hasta «Enviar».
            Evento::Adjuntar(chat, rutas) => {
                for r in rutas {
                    match crate::espera::dejar(&self.raiz, &chat, &r) {
                        Ok(true) => {}
                        Ok(false) => {
                            avisar(
                                "La caja está llena",
                                "Envía lo que espera antes de añadir más.",
                            );
                            break;
                        }
                        Err(e) => avisar("No se pudo adjuntar", &e.to_string()),
                    }
                }
                self.refrescar_ui();
            }
            Evento::Refrescar => self.refrescar_ui(),
            Evento::Miniaturas => {
                for v in self.ventanas.values() {
                    if matches!(v.tipo, Tipo::Ui { .. }) {
                        v.win.request_redraw();
                    }
                }
            }
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, ev: WindowEvent) {
        if let WindowEvent::ModifiersChanged(m) = &ev {
            self.mods = m.state();
            crate::mesa::poner_modificadores(self.mods.shift_key(), self.mods.control_key());
            return;
        }
        // **Las teclas «sinteticas» no cuentan**: al ganar el foco, winit
        // repite como pulsadas las teclas que siguen abajo. Cerrar la galeria
        // con Esc daba el foco al pin de detras, que recibia ese mismo Esc y
        // se cerraba tambien: un Esc cerraba dos ventanas.
        if let WindowEvent::KeyboardInput {
            is_synthetic: true, ..
        } = &ev
        {
            return;
        }
        let ctrl = self.mods.control_key();
        let mayus = self.mods.shift_key();
        let (es_seleccion, es_menu, es_ui) = match self.ventanas.get(&id) {
            Some(v) => (
                matches!(v.tipo, Tipo::Seleccion { .. }),
                matches!(v.tipo, Tipo::Menu { .. }),
                matches!(v.tipo, Tipo::Ui { .. }),
            ),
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
            WindowEvent::Moved(_) if self.es_pestana(id) => self.pestana_movida(el, id),
            _ if es_menu => self.evento_de_menu(id, ev),
            _ if es_ui => self.evento_de_ui(el, id, ev, ctrl),
            // **Con su menu abierto, el pin se lo pasa**: en X11 el menu no
            // lo maneja el escritorio y el teclado sigue en el pin, asi que
            // las flechas, Intro y Esc son del menu; y que el pin pierda el
            // foco (clic en otra ventana) o se pulse es «clic fuera».
            _ if self.menu_de(id).is_some()
                && matches!(
                    ev,
                    WindowEvent::KeyboardInput { .. }
                        | WindowEvent::Focused(false)
                        | WindowEvent::MouseInput {
                            state: ElementState::Pressed,
                            ..
                        }
                ) =>
            {
                let menu = self.menu_de(id).expect("mirado arriba");
                match ev {
                    WindowEvent::KeyboardInput { .. } => self.evento_de_menu(menu, ev),
                    WindowEvent::Focused(false) if captura::sesion() == Sesion::Wayland => {}
                    _ => {
                        self.ventanas.remove(&menu);
                        self.raton_en_menu = None;
                    }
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
                    tipo:
                        Tipo::Pin {
                            pin,
                            ultimo_clic,
                            pulsado,
                            raton,
                        },
                    ..
                }) = self.ventanas.get_mut(&id)
                else {
                    return;
                };
                let mut menu_en = None;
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
                                // El teclado del pin (Esc, Ctrl+C...) va a
                                // quien se pulso, aunque el escritorio no
                                // de el foco al hacer clic.
                                win.focus_window();
                                // El arrastre empieza al mover, no al pulsar:
                                // si el escritorio se llevara ya el raton para
                                // mover la ventana, el segundo clic de un
                                // doble clic seria suyo y el pin no se
                                // cerraria.
                                *pulsado = Some(*raton);
                                AccionPin::Nada
                            }
                        }
                        MouseButton::Middle => AccionPin::Cerrar,
                        MouseButton::Right => {
                            let origen = win.inner_position().unwrap_or_default();
                            menu_en = Some((origen.x + raton.0 as i32, origen.y + raton.1 as i32));
                            AccionPin::Nada
                        }
                        _ => AccionPin::Nada,
                    },
                    WindowEvent::MouseWheel { delta, .. } => {
                        let pasos = match delta {
                            MouseScrollDelta::LineDelta(_, y) => y,
                            MouseScrollDelta::PixelDelta(p) => (p.y / 40.0) as f32,
                        };
                        pin.rueda_en(pasos, Instant::now())
                    }
                    WindowEvent::MouseInput {
                        state: ElementState::Released,
                        button: MouseButton::Left,
                        ..
                    } => {
                        *pulsado = None;
                        AccionPin::Nada
                    }
                    WindowEvent::CursorMoved { position, .. } => {
                        *raton = (position.x, position.y);
                        if let Some((x, y)) = *pulsado
                            && (position.x - x).hypot(position.y - y) >= ARRASTRE_MINIMO
                        {
                            *pulsado = None;
                            let _ = win.drag_window();
                        }
                        AccionPin::Nada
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
                if let Some(sitio) = menu_en {
                    self.abrir_menu(el, id, sitio);
                }
            }
        }
    }
}

/// El monitor donde esta el raton (o el principal): posicion, tamano y
/// escala.
fn monitor_de(el: &ActiveEventLoop, raton: Option<(i32, i32)>) -> (i32, i32, i32, i32, f64) {
    el.available_monitors()
        .find(|m| {
            let (p, t) = (m.position(), m.size());
            raton.is_some_and(|(x, y)| {
                x >= p.x && y >= p.y && x < p.x + t.width as i32 && y < p.y + t.height as i32
            })
        })
        .or_else(|| el.primary_monitor())
        .or_else(|| el.available_monitors().next())
        .map(|m| {
            (
                m.position().x,
                m.position().y,
                m.size().width as i32,
                m.size().height as i32,
                m.scale_factor(),
            )
        })
        .unwrap_or((0, 0, 1920, 1080, 1.0))
}

/// La flecha de cambiar el tamano por ese borde.
fn cursor_de(b: ResizeDirection) -> CursorIcon {
    match b {
        ResizeDirection::North => CursorIcon::NResize,
        ResizeDirection::South => CursorIcon::SResize,
        ResizeDirection::East => CursorIcon::EResize,
        ResizeDirection::West => CursorIcon::WResize,
        ResizeDirection::NorthEast => CursorIcon::NeResize,
        ResizeDirection::NorthWest => CursorIcon::NwResize,
        ResizeDirection::SouthEast => CursorIcon::SeResize,
        ResizeDirection::SouthWest => CursorIcon::SwResize,
    }
}

/// El borde de la ventana sin marco bajo el punto (en pixeles fisicos), si
/// esta a menos de 6 px logicos de el. Maximizada no hay bordes.
fn borde_de(win: &Window, x: f64, y: f64) -> Option<ResizeDirection> {
    if win.is_maximized() {
        return None;
    }
    let t = win.inner_size();
    let m = 6.0 * win.scale_factor();
    let (w, h) = (f64::from(t.width), f64::from(t.height));
    let (iz, de, ar, ab) = (x < m, x > w - m, y < m, y > h - m);
    Some(match (iz, de, ar, ab) {
        (true, _, true, _) => ResizeDirection::NorthWest,
        (_, true, true, _) => ResizeDirection::NorthEast,
        (true, _, _, true) => ResizeDirection::SouthWest,
        (_, true, _, true) => ResizeDirection::SouthEast,
        (true, ..) => ResizeDirection::West,
        (_, true, ..) => ResizeDirection::East,
        (_, _, true, _) => ResizeDirection::North,
        (_, _, _, true) => ResizeDirection::South,
        _ => return None,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_pantalla_completa_se_mira_menos_cuanto_menos_puede_pasar() {
        // Alguien usa el equipo: puede poner algo a pantalla completa.
        assert_eq!(espera_pantalla_completa(false, 0), 1_000);
        assert_eq!(espera_pantalla_completa(false, 3_000), 1_000);
        // Nadie toca nada, o ya esta escondida: menos a menudo.
        assert_eq!(espera_pantalla_completa(false, 3_001), 1_500);
        assert_eq!(espera_pantalla_completa(true, 0), 2_000);
    }
}
