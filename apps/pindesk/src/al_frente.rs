//! **Lo que el usuario tiene abierto ahora**, para meterle lo que llega de
//! otro aparato del grupo (`suelto`, ver `pindesk_sincro::al_lienzo`).
//!
//! El usuario, 7-oct-2026: «pasar archivos de todo tipo de formato
//! rapidamente a cualquier chat que este abierto ese momento [...] en el
//! caso del canvas solo recibe fotos pero el chat cualquier cosa», y con un
//! lienzo delante y algo que no es foto, «directamente que se niegue».
//!
//! **Desde el 21-nov-2026 (Android 0.236, §9.4 de su guia para Windows)**,
//! lo que no es una foto con un lienzo delante va a **«Enviados»**
//! (`pindesk_proyecto::enviados`), el chat de solo este equipo que no se
//! sincroniza: desde el chat abierto o «Mensajes guardados», la vuelta
//! siguiente lo devolvia a todos los aparatos. Ya no se niega nada.
//!
//! Lo apuntan las propias ventanas en su bucle, cada vez que estan delante:
//! el editor del lienzo ([`poner_lienzo`]) y la del chat ([`poner_chat`],
//! con el proyecto que ensena, o sin el si esta en la lista). Gana la ultima
//! que estuvo delante y sigue viva: quien manda desde otro aparato no esta
//! mirando este, asi que «abierto» es lo ultimo que se miro aqui. Es el
//! `LienzoAlFrente` de Android, con el chat al lado.
//!
//! Lo que va a un lienzo se le deja en su cola ([`entregar_al_lienzo`]) y se
//! le da un toque: solo su hilo puede tocar su escena. Lo que va a un chat
//! se escribe en el proyecto desde aqui mismo, como un adjunto, y la ventana
//! se refresca (`ventana_chat::refrescar`).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use pindesk_sincro::al_lienzo::{Donde, Llegada, Recibe, Suelto};

/// Lo ultimo que estuvo delante.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frente {
    Lienzo {
        hwnd: isize,
    },
    /// La ventana del chat; `proyecto` es `(id, nombre)` del que ensena, o
    /// `None` si esta en la lista de proyectos.
    Chat {
        hwnd: isize,
        proyecto: Option<(String, String)>,
    },
}

impl Frente {
    fn hwnd(&self) -> isize {
        match self {
            Frente::Lienzo { hwnd } | Frente::Chat { hwnd, .. } => *hwnd,
        }
    }
}

static FRENTE: Mutex<Option<Frente>> = Mutex::new(None);
/// La ventana del chat la ultima vez que estuvo delante, con su proyecto,
/// aunque despues se haya puesto delante un lienzo (el arbol de la pantalla
/// del agente, `asistente::la_app`).
static CHAT: Mutex<Option<(isize, Option<(String, String)>)>> = Mutex::new(None);
/// Lo que espera a que su lienzo lo recoja: `(hwnd, fichero)`.
static PARA_LIENZOS: Mutex<Vec<(isize, PathBuf)>> = Mutex::new(Vec::new());

fn poner(f: Frente) {
    if let Ok(mut g) = FRENTE.lock()
        && g.as_ref() != Some(&f)
    {
        *g = Some(f);
    }
}

/// El editor de un lienzo esta delante.
pub fn poner_lienzo(hwnd: isize) {
    poner(Frente::Lienzo { hwnd });
}

/// La ventana del chat esta delante, con ese proyecto abierto (o ninguno).
pub fn poner_chat(hwnd: isize, proyecto: Option<(&str, &str)>) {
    if let Ok(mut g) = CHAT.lock() {
        *g = Some((hwnd, proyecto.map(|(i, n)| (i.to_string(), n.to_string()))));
    }
    poner(Frente::Chat {
        hwnd,
        proyecto: proyecto.map(|(i, n)| (i.to_string(), n.to_string())),
    });
}

/// Lo que esta abierto ahora, si sigue vivo.
pub fn actual() -> Option<Frente> {
    let f = FRENTE.lock().ok()?.clone()?;
    pindesk_shell::overlay::existe(f.hwnd()).then_some(f)
}

/// **La ventana del chat** (su HWND) y el proyecto que ensenaba la ultima
/// vez que estuvo delante (`(id, nombre)`, o nada en la lista), si sigue
/// viva.
pub fn chat() -> Option<(isize, Option<(String, String)>)> {
    let c = CHAT.lock().ok()?.clone()?;
    pindesk_shell::overlay::existe(c.0).then_some(c)
}

/// Deja `fichero` (una imagen) para el lienzo `hwnd` y lo despierta.
fn entregar_al_lienzo(hwnd: isize, fichero: PathBuf) {
    if let Ok(mut v) = PARA_LIENZOS.lock() {
        v.push((hwnd, fichero));
    }
    pindesk_shell::overlay::despertar(hwnd);
}

/// Lo que ha llegado para el lienzo `hwnd`. Lo llama su bucle en cada vuelta.
pub fn tomar_para(hwnd: isize) -> Vec<PathBuf> {
    let Ok(mut v) = PARA_LIENZOS.lock() else {
        return Vec::new();
    };
    if v.is_empty() {
        return Vec::new();
    }
    let (mias, otras): (Vec<_>, Vec<_>) = std::mem::take(&mut *v)
        .into_iter()
        .partition(|(h, _)| *h == hwnd);
    *v = otras;
    mias.into_iter().map(|(_, r)| r).collect()
}

/// A donde va algo que llega, segun lo que hay abierto. Pura, para probarla
/// (`LoAbierto.destino` de Android).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Destino {
    /// Una foto con un lienzo delante: al lienzo, como siempre.
    Lienzo(isize),
    /// Todo lo demas: a «Enviados», que no se sincroniza.
    Enviados,
}

fn decidir(frente: Option<&Frente>, es_imagen: bool) -> Destino {
    match frente {
        Some(Frente::Lienzo { hwnd }) if es_imagen => Destino::Lienzo(*hwnd),
        _ => Destino::Enviados,
    }
}

/// Quien atiende un `suelto` en este PC: lo pide el `Respondedor` de
/// `sincronizar`, uno por archivo.
pub struct AlFrente {
    pub raiz: PathBuf,
    /// Quien manda: su `id` sella los mensajes que entran en un chat.
    pub de: String,
    /// Y su nombre, para el aviso de que llego.
    pub de_nombre: String,
    /// Donde quedan las fotos que esperan a su lienzo: el fichero recibido
    /// se borra al volver de `guardar`.
    pub carpeta_lienzo: PathBuf,
    /// **La camara del movil** (`camara_remota` y las fotos y clips para
    /// la grabacion de aqui): ver `sincronizar::camara`. Sin ella, como un
    /// PC de antes.
    pub camara: Option<crate::sincronizar::camara::RecepcionPc>,
}

impl Recibe for AlFrente {
    fn aceptar(&mut self, _: &Suelto) -> Result<(), String> {
        // Nada se niega ya: lo que no cabe en el lienzo va a «Enviados».
        Ok(())
    }

    fn guardar(&mut self, p: &Suelto, fichero: &Path) -> Result<Llegada, String> {
        // Se decide otra vez: entre el «vale» y el ultimo trozo pudo cerrarse
        // el lienzo.
        let destino = decidir(actual().as_ref(), p.es_imagen());
        let nombre = Path::new(&p.nombre)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| "archivo".into());
        let llegada = self.colocar(destino, &nombre, fichero)?;
        // **El aviso al recibirlo** (17-oct-2026): PinDesk puede estar en la
        // bandeja sin nada a la vista, y lo que llega de otro aparato del
        // grupo sin escanear nada tiene que notarse. El movil no lo necesita:
        // alli solo se escucha con PinDesk delante.
        crate::sincronizar::al_movil::avisar(aviso_de_llegada(
            &pindesk_store::Catalogo::nuevo(crate::salida::idioma_actual()),
            &self.de_nombre,
            &nombre,
            &llegada,
        ));
        Ok(llegada)
    }

    fn camara(&mut self) -> Option<&mut dyn pindesk_sincro::camara::Camara> {
        self.camara
            .as_mut()
            .map(|c| c as &mut dyn pindesk_sincro::camara::Camara)
    }
}

impl AlFrente {
    /// Lo deja donde toca segun `destino`.
    fn colocar(&self, destino: Destino, nombre: &str, fichero: &Path) -> Result<Llegada, String> {
        match destino {
            Destino::Lienzo(hwnd) => {
                std::fs::create_dir_all(&self.carpeta_lienzo).map_err(|e| e.to_string())?;
                let propia = self.carpeta_lienzo.join(format!(
                    "{}-{nombre}",
                    crate::sincronizar::ahora_para_nombres()
                ));
                std::fs::copy(fichero, &propia).map_err(|e| e.to_string())?;
                entregar_al_lienzo(hwnd, propia);
                Ok(Llegada::en(Donde::Lienzo))
            }
            Destino::Enviados => {
                let ficha =
                    asegurar_enviados(&self.raiz, &pindesk_proyecto::codigos::de_aparato(&self.de))
                        .map_err(|e| e.to_string())?;
                meter_en_chat(&self.raiz, &ficha.id, nombre, fichero, &self.de)?;
                limpiar_enviados(&self.raiz);
                // Por el cable, como Android: `chat_abierto` con el nombre y
                // `soloAqui` (quien no lo sepa dice «al chat «Enviados»»).
                Ok(Llegada {
                    donde: Donde::ChatAbierto,
                    chat: Some(ficha.nombre),
                    solo_aqui: true,
                })
            }
        }
    }
}

/// «Enviados», creado si aun no esta, con el nombre del idioma. `aparato` es
/// el codigo corto (`codigos::de_aparato`).
pub(crate) fn asegurar_enviados(
    raiz: &Path,
    aparato: &str,
) -> std::io::Result<pindesk_proyecto::almacen::Ficha> {
    let t = pindesk_store::Catalogo::nuevo(crate::salida::idioma_actual());
    pindesk_proyecto::enviados::asegurar(
        raiz,
        &t.t("enviados-nombre"),
        crate::sincronizar::ahora_para_nombres(),
        aparato,
    )
}

/// **Lo caducado de «Enviados», fuera**, con un globo que dice cuantos se
/// fueron (`EnviadosEnElTelefono.limpiar`). Al recibir y al arrancar.
pub(crate) fn limpiar_enviados(raiz: &Path) {
    match pindesk_proyecto::enviados::limpiar(raiz, pindesk_shell::entorno::ahora_utc_ms()) {
        Ok(0) => {}
        Ok(n) => {
            let t = pindesk_store::Catalogo::nuevo(crate::salida::idioma_actual());
            let mut args = fluent_bundle::FluentArgs::new();
            args.set("n", n);
            crate::sincronizar::al_movil::avisar(t.t_args("enviados-borrados", &args));
            crate::ventana_chat::refrescar();
        }
        Err(e) => tracing::warn!(?e, "no se pudo limpiar «Enviados»"),
    }
}

/// Cada cuanto se mira el buzon con la app abierta: lo bastante a menudo
/// para que lo de ayer no siga a la vista hoy, y nada caro (un cuaderno que
/// no tiene nada caducado solo se lee).
const CADA_CUANTO_EL_BUZON: std::time::Duration = std::time::Duration::from_secs(60 * 60);

/// Al abrir la lista de chats no se vuelve a mirar si se miro hace menos.
const NO_ANTES_DE_MS: i64 = 10 * 60 * 1000;

/// Cuando se limpio el buzon la ultima vez (ms UTC), y si se esta limpiando.
static BUZON_LIMPIO_EN: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
static LIMPIANDO_BUZON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// **Lo caducado del buzon de todos los chats, fuera**
/// (`vista::limpiar_los_buzones`, como `MensajesActivity.cargar` del
/// movil), con su marca de borrado y a la papelera. Si se fue algo, el chat
/// abierto se relee para que no lo siga ensenando. Una sola limpieza a la
/// vez.
pub(crate) fn limpiar_buzones(raiz: &Path) {
    use std::sync::atomic::Ordering;
    if LIMPIANDO_BUZON.swap(true, Ordering::SeqCst) {
        return;
    }
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    match pindesk_proyecto::vista::limpiar_los_buzones(raiz, ahora) {
        Ok(0) => {}
        Ok(n) => {
            tracing::info!(n, "buzon caducado");
            crate::ventana_chat::refrescar();
        }
        Err(e) => tracing::warn!(?e, "no se pudo limpiar el buzon"),
    }
    BUZON_LIMPIO_EN.store(ahora, Ordering::SeqCst);
    LIMPIANDO_BUZON.store(false, Ordering::SeqCst);
}

/// [limpiar_buzones] en un hilo aparte, si no se hizo hace poco: al ensenar
/// la lista de chats.
pub(crate) fn limpiar_buzones_si_toca(raiz: &Path) {
    let antes = BUZON_LIMPIO_EN.load(std::sync::atomic::Ordering::SeqCst);
    if pindesk_shell::entorno::ahora_utc_ms().saturating_sub(antes) < NO_ANTES_DE_MS {
        return;
    }
    let raiz = raiz.to_path_buf();
    let _ = std::thread::Builder::new()
        .name("buzon-limpiar".into())
        .spawn(move || limpiar_buzones(&raiz));
}

/// **El buzon y «Enviados» se limpian solos con la app abierta** (29-nov-2026,
/// el dueno: «varios mensajes que debieron desaparecer y nada hasta
/// ahora»): al arrancar y luego cada hora. Antes el buzon solo se limpiaba
/// al entrar en un chat, y PinDesk se queda abierto dias en la bandeja. El
/// movil no lo necesita (limpia al entrar en Mensajes, y alli se entra
/// cada vez); al arrancar, «Enviados» ya lo limpia `main`.
pub(crate) fn vigilar_caducados(raiz: PathBuf) {
    let _ = std::thread::Builder::new()
        .name("caducados".into())
        .spawn(move || {
            limpiar_buzones(&raiz);
            loop {
                std::thread::sleep(CADA_CUANTO_EL_BUZON);
                limpiar_buzones(&raiz);
                limpiar_enviados(&raiz);
            }
        });
}

/// El globo de lo que llego: de quien, que y donde quedo.
fn aviso_de_llegada(t: &pindesk_store::Catalogo, de: &str, nombre: &str, l: &Llegada) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    let de = if de.trim().is_empty() { "?" } else { de };
    args.set("de", de.to_string());
    args.set("nombre", nombre.to_string());
    let clave = match (l.donde, &l.chat) {
        (Donde::Lienzo, _) => "al-frente-lienzo",
        (_, Some(c)) if l.solo_aqui => {
            args.set("chat", c.clone());
            "al-frente-enviados"
        }
        (Donde::ChatAbierto, Some(c)) => {
            args.set("chat", c.clone());
            "al-frente-chat-abierto"
        }
        _ => "al-frente-guardados",
    };
    t.t_args(clave, &args)
}

/// Un adjunto nuevo en el chat `proyecto`, como si se hubiera soltado ahi.
fn meter_en_chat(
    raiz: &Path,
    proyecto: &str,
    nombre: &str,
    fichero: &Path,
    de: &str,
) -> Result<(), String> {
    let bytes = std::fs::read(fichero).map_err(|e| e.to_string())?;
    crate::ventana_chat::meter_en_proyecto(raiz, proyecto, &[(nombre.to_string(), bytes)], de)
        .map_err(|e| e.to_string())
        .and_then(|hechos| {
            if hechos.is_empty() {
                Err("No se pudo guardar en el chat".into())
            } else {
                Ok(())
            }
        })?;
    crate::ventana_chat::refrescar();
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn chat(p: Option<(&str, &str)>) -> Frente {
        Frente::Chat {
            hwnd: 1,
            proyecto: p.map(|(i, n)| (i.into(), n.into())),
        }
    }

    #[test]
    fn con_un_chat_abierto_tambien_va_a_enviados() {
        // Android 0.236: ni el chat abierto ni la general, que se
        // sincronizan y lo devolverian a todos los aparatos.
        let f = chat(Some(("p1", "Tesis")));
        assert_eq!(decidir(Some(&f), true), Destino::Enviados);
        assert_eq!(decidir(Some(&f), false), Destino::Enviados);
    }

    #[test]
    fn un_lienzo_abierto_recibe_fotos_y_lo_demas_va_a_enviados() {
        let f = Frente::Lienzo { hwnd: 7 };
        assert_eq!(decidir(Some(&f), true), Destino::Lienzo(7));
        // Ya no se niega: un PDF con un lienzo delante, a «Enviados».
        assert_eq!(decidir(Some(&f), false), Destino::Enviados);
    }

    #[test]
    fn sin_nada_abierto_o_en_la_lista_va_a_enviados() {
        assert_eq!(decidir(None, false), Destino::Enviados);
        assert_eq!(decidir(Some(&chat(None)), true), Destino::Enviados);
    }

    /// De punta a punta, por TCP y con el `Respondedor` de verdad: otro
    /// aparato del grupo manda un PDF a este PC. Sin nada abierto (en las
    /// pruebas no hay ventanas), entra como adjunto en «Mensajes guardados».
    #[test]
    fn un_pc_del_grupo_recibe_un_pdf_y_va_a_enviados_que_no_se_ofrece() {
        use pindesk_proyecto::identidad::{Aparato, Identidad};
        use pindesk_sincro::mensajes as m;
        const CODIGO: &str = "ABCD2345";
        let raiz = std::env::temp_dir().join(format!("pixpin-al-frente-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let ficha = |id: &str, nombre: &str, letra: &str| Aparato {
            id: id.into(),
            nombre: nombre.into(),
            letra: Some(letra.into()),
            ..Default::default()
        };
        Identidad {
            yo: ficha("pc", "Portatil", "A"),
            codigo: Some(CODIGO.into()),
            miembros: vec![ficha("pc", "Portatil", "A"), ficha("tel", "Telefono", "B")],
            ..Default::default()
        }
        .guardar(&raiz)
        .unwrap();
        let escucha = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let puerto = escucha.local_addr().unwrap().port();
        let r2 = raiz.clone();
        let hilo = std::thread::spawn(move || {
            let (flujo, _) = escucha.accept().unwrap();
            let disco = pindesk_proyecto::vista::DiscoPc::nuevo(&r2);
            let fabrica = |otro: &m::Aparato| -> Box<dyn Recibe> {
                Box::new(AlFrente {
                    raiz: r2.clone(),
                    de: otro.id.clone(),
                    de_nombre: otro.nombre.clone(),
                    carpeta_lienzo: r2.join("al-lienzo"),
                    camara: None,
                })
            };
            pindesk_sincro::protocolo::Respondedor {
                disco: &disco,
                estado: &|_| {},
                ahora: &|| 1,
                mi_puerto: 0,
                al_saludar: &|_, _| {},
                suelto: Some(&fabrica),
            }
            .atender(flujo, [3; 32])
        });
        let yo = m::Aparato {
            id: "tel".into(),
            nombre: "Telefono".into(),
            letra: Some("B".into()),
            desde: 0,
            ..Default::default()
        };
        let hola = m::Hola {
            yo: yo.clone(),
            miembros: vec![
                m::Aparato {
                    id: "pc".into(),
                    nombre: "Portatil".into(),
                    letra: Some("A".into()),
                    desde: 0,
                    ..Default::default()
                },
                yo,
            ],
            reloj: 1,
            ..Default::default()
        };
        let pdf = raiz.join("informe.pdf");
        std::fs::write(&pdf, b"%PDF-1.7 de prueba").unwrap();
        let flujo = std::net::TcpStream::connect(("127.0.0.1", puerto)).unwrap();
        let mut c =
            pindesk_sincro::al_lienzo::Conexion::abrir(flujo, CODIGO, [4; 32], hola).unwrap();
        let l = c.mandar(&pdf, "informe.pdf").unwrap();
        assert_eq!(l.donde, Donde::ChatAbierto);
        assert!(l.solo_aqui, "quedo en «Enviados»: {l:?}");
        c.adios();
        hilo.join().unwrap().unwrap();
        // Esta en «Enviados», como un adjunto con su nombre.
        let indice = pindesk_proyecto::almacen::Indice::leer(&raiz);
        let guardados = indice
            .proyectos
            .iter()
            .find(|f| pindesk_proyecto::enviados::es_enviados(f))
            .expect("se creo «Enviados»");
        assert!(!indice.proyectos.iter().any(|f| f.es_guardados()));
        // Y el PC no lo ofrece en su catalogo.
        use pindesk_sincro::disco::Disco as _;
        let disco = pindesk_proyecto::vista::DiscoPc::nuevo(&raiz);
        assert!(
            disco
                .chats()
                .unwrap()
                .iter()
                .any(|c| c.id == pindesk_sincro::turno::ENVIADOS),
            "es un chat de aqui"
        );
        let cuaderno = pindesk_proyecto::cuaderno::Cuaderno::leer_de(
            &pindesk_proyecto::almacen::carpeta(&raiz, &guardados.id),
        )
        .unwrap();
        assert!(
            format!("{cuaderno:?}").contains("informe.pdf"),
            "el PDF no esta en el chat"
        );
    }

    #[test]
    fn cada_lienzo_recoge_solo_lo_suyo() {
        // Handles que no son ventanas: `despertar` falla y se ignora.
        entregar_al_lienzo(-11, PathBuf::from("a.png"));
        entregar_al_lienzo(-12, PathBuf::from("b.png"));
        entregar_al_lienzo(-11, PathBuf::from("c.png"));
        assert_eq!(
            tomar_para(-11),
            [PathBuf::from("a.png"), PathBuf::from("c.png")]
        );
        assert!(tomar_para(-11).is_empty());
        assert_eq!(tomar_para(-12), [PathBuf::from("b.png")]);
    }
}
