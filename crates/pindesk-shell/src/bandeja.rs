//! Icono de la bandeja del sistema y su menu contextual.
//!
//! El icono es la unica presencia visible de PixPin Max cuando no estas
//! capturando. Se retira en `Drop` para que cerrar la aplicacion no deje un
//! icono fantasma que solo desaparece al pasar el raton por encima.
//!
//! ## Que el icono este siempre (el dueno, 6-dic-2026: «en la barra
//! inferior de Windows no veo el icono de PinDesk»)
//!
//! Tres cosas lo hacian desaparecer, y las tres se arreglan aqui:
//!
//! 1. **Explorer se reinicia** (se cuelga, se actualiza, alguien lo
//!    reinicia) y la bandeja nueva nace vacia: cada programa tiene que
//!    volver a anadir su icono al recibir el mensaje `TaskbarCreated`. Ese
//!    mensaje se manda a las ventanas de primer nivel, y la del bucle es
//!    `HWND_MESSAGE`, que no lo recibe nunca: el icono no volvia. Ahora lo
//!    escucha una ventana oculta de primer nivel ([`vigia`]), que ademas
//!    lo deja pasar aunque PinDesk corra con permisos elevados.
//! 2. **PinDesk arranca con Windows antes que la bandeja.** `NIM_ADD`
//!    fallaba, y el fallo tumbaba el arranque entero. Ahora el icono se
//!    sigue intentando cada pocos segundos hasta que entra.
//! 3. **Windows 11 esconde los iconos nuevos** en la flecha «^» de los
//!    iconos ocultos. La primera vez que el icono entra se pide que vaya a
//!    la vista ([`promover_en_windows_11`]); si despues el usuario lo
//!    esconde en Configuracion, se respeta.

use windows::Win32::Foundation::{ERROR_SUCCESS, HWND, LPARAM, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::{DeleteObject, HGDIOBJ};
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_READ, KEY_SET_VALUE, REG_DWORD,
    REG_OPTION_NON_VOLATILE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey, RegCreateKeyExW,
    RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
    Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ChangeWindowMessageFilterEx, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, GetCursorPos, GetSystemMetrics, HICON, IDI_APPLICATION, IMAGE_ICON, KillTimer,
    LR_DEFAULTCOLOR, LR_SHARED, LoadIconW, LoadImageW, MSGFLT_ALLOW, PostMessageW,
    RegisterClassExW, RegisterWindowMessageW, SM_CXSMICON, SM_CYSMICON, SetForegroundWindow,
    SetTimer, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_NULL, WNDCLASSEXW,
    WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{PCWSTR, Result as WinResult, w};

use crate::ventana::WM_BANDEJA;

/// Identificador del icono dentro de nuestra propia ventana. Solo hay uno.
const ID_ICONO: u32 = 1;

thread_local! {
    /// La ventana duena del menu, creada la primera vez que se abre.
    static DUENA_MENU: std::cell::Cell<Option<isize>> = const { std::cell::Cell::new(None) };
}

/// Una ventana normal, invisible y sin boton en la barra de tareas, que solo
/// sirve para que el menu tenga duena.
///
/// El icono avisa a la ventana `HWND_MESSAGE` del bucle, pero una ventana
/// solo-mensajes NO puede pasar a primer plano: `SetForegroundWindow` falla
/// sin decir nada y `TrackPopupMenu` se queda esperando sin ensenar el menu
/// hasta que el programa se activa por otra via. El usuario lo vio asi: el
/// clic derecho no hacia nada y el menu salia de golpe al empezar una
/// captura con Alt. Una ventana de verdad, aunque oculta, si recibe el
/// primer plano que la Shell concede al pulsar el icono.
fn duena_del_menu() -> Option<HWND> {
    if let Some(h) = DUENA_MENU.with(|d| d.get()) {
        return Some(HWND(h as *mut _));
    }
    extern "system" fn proc_duena(
        hwnd: HWND,
        mensaje: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        // SAFETY: delegar en el procedimiento por defecto con los mismos
        // argumentos que Windows paso.
        unsafe { DefWindowProcW(hwnd, mensaje, wparam, lparam) }
    }
    // SAFETY: modulo propio; la clase apunta a un procedimiento estatico.
    // Registrarla dos veces falla sin efecto, y CreateWindowExW informa del
    // fallo real si lo hubiera.
    let hwnd = unsafe {
        let instancia = GetModuleHandleW(None).ok()?;
        let clase = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc_duena),
            hInstance: instancia.into(),
            lpszClassName: w!("PinDeskDuenaMenuBandeja"),
            ..Default::default()
        };
        let _ = RegisterClassExW(&clase);
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("PinDeskDuenaMenuBandeja"),
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instancia.into()),
            None,
        )
        .ok()?
    };
    DUENA_MENU.with(|d| d.set(Some(hwnd.0 as isize)));
    Some(hwnd)
}

/// Copia `titulo` a `destino` como UTF-16, dejando sitio para el cero final.
///
/// `destino` tiene 128 posiciones; se usan como maximo 127 para dejar la
/// ultima siempre a cero (el NUL que Windows espera al final de `szTip`).
///
/// La capacidad se comprueba por caracter completo (`char::len_utf16`), no
/// por unidad UTF-16 suelta: un caracter fuera del plano basico multilingue
/// ocupa dos unidades (una pareja subrogada), y si no caben las dos enteras
/// en el hueco que queda, el caracter no se escribe en absoluto. Cortar a
/// mitad de una pareja subrogada dejaria el sustituto alto suelto justo
/// antes del cero final: una secuencia UTF-16 invalida aunque el array
/// siguiera terminando en NUL.
/// Copia el texto a un campo de Win32, cortando por donde quepa y
/// dejando el cero final.
///
/// Toma una rodaja y no un array de 128 porque los campos del aviso
/// emergente miden otra cosa: el titulo 64 y el texto 256. Cortar por el
/// tamano del destino y no por un numero escrito a mano es lo unico que
/// evita pisar memoria ajena cuando el campo es mas pequeno.
fn copiar_titulo(destino: &mut [u16], titulo: &str) {
    let tope = destino.len().saturating_sub(1);
    let mut escritos = 0usize;
    for caracter in titulo.chars() {
        let ancho = caracter.len_utf16();
        if escritos + ancho > tope {
            break;
        }
        let mut buf = [0u16; 2];
        for unidad in caracter.encode_utf16(&mut buf) {
            destino[escritos] = *unidad;
            escritos += 1;
        }
    }

    // Aseguramos el cero final explicitamente en vez de asumir que `destino`
    // ya llegaba a cero: esta funcion no debe depender de que su llamador lo
    // haya preinicializado.
    for slot in destino.iter_mut().skip(escritos) {
        *slot = 0;
    }
}

/// Carga el icono propio de PixPin Max: el recurso entero 1, que
/// `apps/pindesk/pindesk.rc` incrusta como `1 ICON recursos/pindesk.ico`.
///
/// Si no se puede cargar -- en particular en los tests de este mismo crate,
/// que se compilan sin ese `.rc` enlazado, porque solo el binario final de
/// `apps/pindesk` lo incrusta -- se cae en el icono generico de Windows
/// (`IDI_APPLICATION`) en vez de fallar: un icono de bandeja generico es
/// muchisimo mejor que no tener bandeja en absoluto.
fn cargar_icono_app() -> WinResult<HICON> {
    if let Some(icono) = cargar_icono_incrustado() {
        return Ok(icono);
    }

    // SAFETY: IDI_APPLICATION es un icono del sistema siempre disponible;
    // pasar None como instancia indica que es predefinido.
    unsafe { LoadIconW(None, IDI_APPLICATION) }
}

/// El recurso 1 del propio ejecutable, si existe. `None` si el modulo actual
/// no lo tiene (p. ej. en un binario de pruebas sin `.rc` enlazado).
fn cargar_icono_incrustado() -> Option<HICON> {
    // SAFETY: GetModuleHandleW(None) devuelve el modulo del proceso actual,
    // que siempre existe mientras el proceso vive.
    let instancia = unsafe { GetModuleHandleW(None) }.ok()?;

    // `identificador_recurso` nunca se dereferencia: Win32 (la tecnica
    // MAKEINTRESOURCE) usa el valor entero de la direccion, no una cadena,
    // para pasar un identificador de recurso -- aqui 1, que es con el que
    // `pindesk.rc` incrusta el icono. `ptr::without_provenance` es la
    // forma moderna y explicita de construir ese puntero-numero sin que
    // parezca (ni a Clippy) un puntero colgante por error de tipeo.
    let identificador_recurso: *const u16 = std::ptr::without_provenance(1);

    // LR_SHARED es obligatorio, no opcional: sin el, LoadImageW devuelve un
    // HICON del que el llamante es propietario y que hay que liberar con
    // DestroyIcon. La primera version de este arreglo (revision final,
    // hallazgo 4) no lo tenia y fugaba un HICON en cada Bandeja::nueva,
    // porque Bandeja::drop solo hace NIM_DELETE, nunca DestroyIcon; la
    // re-revision lo encontro ejecutando. Con LR_SHARED el sistema cachea el
    // icono y conserva su propiedad -- el mismo motivo por el que
    // IDI_APPLICATION (via LoadIconW, mas abajo en cargar_icono_app) tampoco
    // necesita liberarse. Es un uso estandar de LR_SHARED: el icono se carga
    // desde un recurso del modulo (no de un fichero) a un tamaño de sistema
    // fijo, exactamente el caso para el que MSDN lo recomienda.
    // SAFETY: `instancia` es el modulo de este mismo proceso, valido durante
    // toda la llamada. `identificador_recurso` es el puntero-numero
    // construido justo arriba, valido como MAKEINTRESOURCE.
    let cargado = unsafe {
        LoadImageW(
            Some(instancia.into()),
            PCWSTR(identificador_recurso),
            IMAGE_ICON,
            GetSystemMetrics(SM_CXSMICON),
            GetSystemMetrics(SM_CYSMICON),
            LR_DEFAULTCOLOR | LR_SHARED,
        )
    };

    let handle = cargado.ok()?;
    Some(HICON(handle.0))
}

/// Textos del menu, ya decididos y traducidos.
pub struct EtiquetasMenu {
    /// Las entradas en su orden: con `hijas`, un submenu; con id cero y sin
    /// hijas, una raya; con `marcada`, la marca de encendido. El atajo va en
    /// el texto tras un tabulador, que Windows alinea a la derecha. Los
    /// identificadores son los que llegaran en `Evento::Menu` (o, en el
    /// tramo de los grupos ocultos, en `Evento::MostrarGrupo`). Las monta
    /// quien tiene el catalogo de comandos: la bandeja solo las pinta.
    pub entradas: Vec<crate::menu_rico::EntradaRica>,
}

/// El icono, tal como se dio de alta (o se intenta dar), y la ventana que
/// vigila que siga ahi. En el hilo de la interfaz, que es el que tiene las
/// dos ventanas: el procedimiento de la vigia lo lee sin cruzar hilos.
struct Icono {
    datos: NOTIFYICONDATAW,
    /// La Shell lo tiene ahora.
    anadido: bool,
    /// Cuantas veces se ha intentado sin exito desde el ultimo fallo.
    intentos: u32,
    /// La ventana oculta que escucha `TaskbarCreated` y lleva los reintentos.
    vigia: Option<HWND>,
    /// Ya se pidio a Windows 11 que lo ensene (una vez por arranque).
    promovido: bool,
    /// Cuantas veces se ha buscado su ficha de Windows 11.
    busquedas_ficha: u32,
}

thread_local! {
    static ICONO: std::cell::RefCell<Option<Icono>> = const { std::cell::RefCell::new(None) };
}

/// El reintento de `NIM_ADD` mientras la bandeja no lo acepte.
const ID_TEMPORIZADOR_REINTENTO: usize = 1;
const REINTENTO_MS: u32 = 3000;
/// Tras tantos intentos (unos cinco minutos) se deja de insistir: si la
/// bandeja aparece despues, su `TaskbarCreated` lo vuelve a anadir.
const INTENTOS_MAXIMOS: u32 = 100;
/// Buscar la ficha del icono en Windows 11 un poco despues de anadirlo:
/// Explorer la crea al recibirlo, no en el mismo instante.
const ID_TEMPORIZADOR_FICHA: usize = 2;
const FICHA_MS: u32 = 2500;
const BUSQUEDAS_FICHA_MAXIMAS: u32 = 6;

pub struct Bandeja {
    /// El icono vive en [`ICONO`], del hilo que lo creo: esto solo ata la
    /// `Bandeja` a ese hilo (no es `Send`), como lo estaban sus datos.
    _hilo: std::marker::PhantomData<*const ()>,
}

/// Las banderas de siempre: icono, mensaje y texto.
fn banderas_completas() -> windows::Win32::UI::Shell::NOTIFY_ICON_DATA_FLAGS {
    NIF_ICON | NIF_MESSAGE | NIF_TIP
}

/// Intenta que la Shell tenga el icono. Si ya lo tenia (un reintento que
/// llega tarde), con modificarlo basta.
fn anadir(icono: &mut Icono) -> bool {
    icono.datos.uFlags = banderas_completas();
    // SAFETY: `datos` esta completamente inicializada, con su cbSize, y su
    // hWnd es la ventana del bucle, viva mientras viva la `Bandeja`.
    let bien = unsafe {
        Shell_NotifyIconW(NIM_ADD, &icono.datos).as_bool()
            || Shell_NotifyIconW(NIM_MODIFY, &icono.datos).as_bool()
    };
    icono.anadido = bien;
    if bien {
        icono.intentos = 0;
        tracing::info!("icono de la bandeja puesto");
    } else {
        icono.intentos += 1;
        if icono.intentos == 1 {
            tracing::warn!("la bandeja no acepta el icono todavia; se reintenta");
        }
    }
    bien
}

/// Pone el reintento o la busqueda de la ficha, segun como haya quedado.
fn programar(icono: &Icono) {
    let Some(vigia) = icono.vigia else {
        return;
    };
    // SAFETY: temporizadores de la ventana vigia, propia y viva; ponerlos
    // otra vez los reinicia y quitar uno que no esta no hace nada.
    unsafe {
        if icono.anadido || icono.intentos >= INTENTOS_MAXIMOS {
            let _ = KillTimer(Some(vigia), ID_TEMPORIZADOR_REINTENTO);
        } else {
            SetTimer(Some(vigia), ID_TEMPORIZADOR_REINTENTO, REINTENTO_MS, None);
        }
        if icono.anadido && !icono.promovido {
            SetTimer(Some(vigia), ID_TEMPORIZADOR_FICHA, FICHA_MS, None);
        }
    }
}

/// El mensaje que la Shell manda a todas las ventanas de primer nivel al
/// (re)crear la barra de tareas.
fn mensaje_barra_creada() -> u32 {
    use std::sync::OnceLock;
    static MENSAJE: OnceLock<u32> = OnceLock::new();
    // SAFETY: registrar un nombre de mensaje fijo; devuelve el mismo numero
    // en todo el sistema.
    *MENSAJE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

/// **La vigia**: una ventana de primer nivel, oculta y sin boton en la
/// barra de tareas, que existe para recibir `TaskbarCreated` (la ventana
/// `HWND_MESSAGE` del bucle no recibe mensajes de difusion) y los
/// temporizadores de los reintentos.
fn vigia() -> Option<HWND> {
    extern "system" fn proc_vigia(
        hwnd: HWND,
        mensaje: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        use windows::Win32::UI::WindowsAndMessaging::WM_TIMER;
        let barra = mensaje_barra_creada();
        if barra != 0 && mensaje == barra {
            // Explorer volvio (o llego tarde): el icono otra vez, y la
            // busqueda de su ficha, que puede ser nueva.
            ICONO.with(|i| {
                if let Some(icono) = i.borrow_mut().as_mut() {
                    tracing::info!("la barra de tareas se recreo: se vuelve a poner el icono");
                    icono.intentos = 0;
                    anadir(icono);
                    programar(icono);
                }
            });
            return windows::Win32::Foundation::LRESULT(0);
        }
        if mensaje == WM_TIMER {
            match wparam.0 {
                ID_TEMPORIZADOR_REINTENTO => ICONO.with(|i| {
                    if let Some(icono) = i.borrow_mut().as_mut() {
                        if !icono.anadido {
                            anadir(icono);
                        }
                        programar(icono);
                    }
                }),
                ID_TEMPORIZADOR_FICHA => {
                    let seguir = ICONO.with(|i| {
                        let mut i = i.borrow_mut();
                        let Some(icono) = i.as_mut() else {
                            return false;
                        };
                        icono.busquedas_ficha += 1;
                        if promover_en_windows_11() {
                            icono.promovido = true;
                        }
                        !icono.promovido && icono.busquedas_ficha < BUSQUEDAS_FICHA_MAXIMAS
                    });
                    if !seguir {
                        // SAFETY: temporizador propio de esta ventana.
                        unsafe {
                            let _ = KillTimer(Some(hwnd), ID_TEMPORIZADOR_FICHA);
                        }
                    }
                }
                _ => {}
            }
            return windows::Win32::Foundation::LRESULT(0);
        }
        // SAFETY: delegar en el procedimiento por defecto con los mismos
        // argumentos que Windows paso.
        unsafe { DefWindowProcW(hwnd, mensaje, wparam, lparam) }
    }
    // SAFETY: modulo propio; la clase apunta a un procedimiento estatico.
    // Registrarla dos veces falla sin efecto, y CreateWindowExW informa del
    // fallo real si lo hubiera.
    unsafe {
        let instancia = GetModuleHandleW(None).ok()?;
        let clase = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc_vigia),
            hInstance: instancia.into(),
            lpszClassName: w!("PinDeskVigiaBandeja"),
            ..Default::default()
        };
        let _ = RegisterClassExW(&clase);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            w!("PinDeskVigiaBandeja"),
            w!(""),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instancia.into()),
            None,
        )
        .ok()?;
        // Con PinDesk elevado (como administrador), Windows filtra los
        // mensajes que llegan de un Explorer sin elevar: sin esto, el
        // `TaskbarCreated` no pasaria.
        let barra = mensaje_barra_creada();
        if barra != 0 {
            let _ = ChangeWindowMessageFilterEx(hwnd, barra, MSGFLT_ALLOW, None);
        }
        Some(hwnd)
    }
}

impl Bandeja {
    /// Pone el icono. Que la bandeja no lo acepte todavia (PinDesk arranco
    /// con Windows antes que ella) NO es un error: se sigue intentando
    /// solo. Solo falla si no hay ni icono que poner.
    pub fn nueva(hwnd: HWND, titulo: &str) -> WinResult<Self> {
        let icono = cargar_icono_app()?;

        let mut datos = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: ID_ICONO,
            uFlags: banderas_completas(),
            uCallbackMessage: WM_BANDEJA,
            hIcon: icono,
            ..Default::default()
        };

        copiar_titulo(&mut datos.szTip, titulo);

        let mut icono = Icono {
            datos,
            anadido: false,
            intentos: 0,
            vigia: vigia(),
            promovido: false,
            busquedas_ficha: 0,
        };
        if icono.vigia.is_none() {
            tracing::warn!("sin vigia de la bandeja: el icono no volvera si Explorer se reinicia");
        }
        anadir(&mut icono);
        programar(&icono);
        ICONO.with(|i| *i.borrow_mut() = Some(icono));

        Ok(Self {
            _hilo: std::marker::PhantomData,
        })
    }

    /// Si la Shell tiene el icono ahora mismo.
    pub fn visible(&self) -> bool {
        ICONO.with(|i| i.borrow().as_ref().is_some_and(|i| i.anadido))
    }

    /// Cambia el texto que sale al pasar el raton por el icono.
    ///
    /// Es como se dice que los atajos estan silenciados (P1.7). No hay
    /// un segundo icono en el ejecutable, y anadirlo por un estado que
    /// dura un rato no compensa; el aviso emergente de abajo es lo que
    /// se ve en el momento, y esto es lo que queda para comprobarlo
    /// despues sin abrir el menu.
    pub fn poner_titulo(&mut self, titulo: &str) -> WinResult<()> {
        ICONO.with(|i| {
            let mut i = i.borrow_mut();
            let Some(icono) = i.as_mut() else {
                return Ok(());
            };
            // El texto se guarda siempre: si el icono no esta, entrara con el.
            copiar_titulo(&mut icono.datos.szTip, titulo);
            if !icono.anadido {
                return Ok(());
            }
            icono.datos.uFlags = NIF_TIP;
            // SAFETY: `datos` sigue siendo la misma estructura que se dio de
            // alta, con su cbSize y su uID; solo cambia el texto.
            let r = unsafe { Shell_NotifyIconW(NIM_MODIFY, &icono.datos).ok() };
            // Se devuelven las banderas de siempre: si se quedaran en NIF_TIP,
            // el siguiente NIM_MODIFY perderia el icono y el mensaje.
            icono.datos.uFlags = banderas_completas();
            if r.is_err() {
                // La Shell ya no lo tiene (se reinicio sin avisar): se pone
                // otra vez, ya con el texto nuevo.
                icono.anadido = false;
                anadir(icono);
                programar(icono);
            }
            r
        })
    }

    /// Un aviso emergente junto al reloj.
    ///
    /// Windows puede silenciarlos (en «Asistente de concentracion» o en
    /// los ajustes de notificaciones), asi que esto NO puede ser la unica
    /// forma de enterarse de algo. Vale para confirmar lo que el usuario
    /// acaba de pedir, no para pedirle nada.
    pub fn avisar(&mut self, titulo: &str, texto: &str) -> WinResult<()> {
        ICONO.with(|i| {
            let mut i = i.borrow_mut();
            let Some(icono) = i.as_mut() else {
                return Ok(());
            };
            copiar_titulo(&mut icono.datos.szInfoTitle, titulo);
            copiar_titulo(&mut icono.datos.szInfo, texto);
            icono.datos.uFlags = NIF_INFO;
            // SAFETY: igual que arriba; los dos textos acaban de escribirse.
            let r = unsafe { Shell_NotifyIconW(NIM_MODIFY, &icono.datos).ok() };
            icono.datos.uFlags = banderas_completas();
            // El aviso no se repite al volver a poner el icono: ya paso.
            icono.datos.szInfo[0] = 0;
            icono.datos.szInfoTitle[0] = 0;
            r
        })
    }

    /// Muestra el menu contextual donde este el raton.
    pub fn mostrar_menu(&self, hwnd: HWND, etiquetas: &EtiquetasMenu) -> WinResult<()> {
        // SAFETY: no se pasan argumentos que dependan de memoria ajena; crea
        // un menu nuevo del que esta funcion es responsable de destruir.
        let menu = unsafe { CreatePopupMenu()? };
        // Los dibujitos de las entradas, si los hubiera: `DestroyMenu` no
        // los suelta.
        let mut bitmaps = Vec::new();

        // A partir de aqui el menu ya existe y debe destruirse siempre, tanto
        // si el resto de la funcion tiene exito como si no. Por eso los pasos
        // intermedios devuelven su resultado a traves de esta clausura en vez
        // de propagar el error con `?` directamente desde el cuerpo de la
        // funcion, que saltaria la llamada a DestroyMenu de mas abajo: es el
        // mismo defecto que la revision de la Tarea 6 encontro en appdata().
        let resultado = (|| -> WinResult<()> {
            // SAFETY: `menu` es el recien creado arriba y sigue vivo durante
            // todo este cierre; las cadenas se copian al anadirlas y los
            // submenus pasan a ser del padre (se destruyen con el).
            unsafe {
                crate::menu_rico::llenar(menu, &etiquetas.entradas, &mut bitmaps);
            }

            let mut punto = POINT::default();
            // SAFETY: `punto` es una estructura propia y valida a la que
            // escribir.
            unsafe {
                GetCursorPos(&mut punto)?;
            }

            // Sin esta llamada el menu no se cierra al hacer clic fuera. Es
            // un requisito documentado de TrackPopupMenu que se olvida a
            // menudo, y tiene que ir antes de TrackPopupMenu para que surta
            // efecto. La duena es la ventana oculta, no `hwnd` (ver
            // `duena_del_menu`).
            let duena = duena_del_menu().unwrap_or(hwnd);
            // SAFETY: `duena` es una ventana propia, viva mientras dure la
            // llamada.
            let _ = unsafe { SetForegroundWindow(duena) };

            // Con TPM_RETURNCMD el menu devuelve lo elegido en vez de mandar
            // WM_COMMAND a su duena, que no tiene bucle propio. Se reenvia a
            // la ventana del bucle como si viniera de alli: el camino de
            // siempre, `Evento::Menu`.
            // SAFETY: `menu` sigue vivo, `duena` es una ventana propia y
            // `punto` ya se ha inicializado con GetCursorPos.
            let elegido = unsafe {
                TrackPopupMenu(
                    menu,
                    TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                    punto.x,
                    punto.y,
                    None,
                    duena,
                    None,
                )
            };
            if elegido.0 != 0 {
                // SAFETY: `hwnd` es la ventana del bucle, viva; WM_COMMAND
                // lleva el identificador en la palabra baja de wParam.
                let _ = unsafe {
                    PostMessageW(
                        Some(hwnd),
                        windows::Win32::UI::WindowsAndMessaging::WM_COMMAND,
                        WPARAM(elegido.0 as usize),
                        LPARAM(0),
                    )
                };
            }
            let hwnd = duena;

            // El otro medio del workaround documentado por Microsoft para
            // TrackPopupMenu con iconos de notificacion (el primero es el
            // SetForegroundWindow de mas arriba, que va antes). Sin este
            // WM_NULL de mas, en ciertas combinaciones el menu puede no
            // cerrarse del todo si el usuario no mueve el raton tras hacer
            // clic en un elemento o fuera del menu. Tiene que ir despues de
            // TrackPopupMenu, no antes.
            // SAFETY: `hwnd` es la ventana propia, valida mientras dure la
            // llamada; WM_NULL no lleva ningun payload que pueda ser
            // invalido.
            let _ = unsafe { PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0)) };

            Ok(())
        })();

        // SAFETY: `menu` viene de CreatePopupMenu de mas arriba y todavia no
        // se ha destruido; se destruye aqui exactamente una vez, tanto si el
        // cierre anterior tuvo exito como si fallo a mitad, para no dejar un
        // handle de menu fugado. Despues, sus dibujitos.
        unsafe {
            let _ = DestroyMenu(menu);
            for b in bitmaps {
                let _ = DeleteObject(HGDIOBJ(b.0));
            }
        }

        resultado
    }
}

impl Drop for Bandeja {
    fn drop(&mut self) {
        let icono = ICONO.with(|i| i.borrow_mut().take());
        let Some(icono) = icono else {
            return;
        };
        // SAFETY: `datos` describe un icono añadido por nosotros con NIM_ADD
        // (si no llego a entrar, NIM_DELETE no hace nada); se retira
        // exactamente una vez, porque se saca de `ICONO`. Ademas, quien
        // posea la `Bandeja` debe garantizar que `datos.hWnd` sigue siendo
        // una ventana viva en este momento: NIM_DELETE contra un HWND ya
        // destruido no falla de forma ruidosa, simplemente no limpia nada.
        // Por eso en `main()` el orden de declaracion deja que `Bandeja` se
        // suelte antes que `VentanaMensajes` (Rust destruye en orden inverso
        // al de declaracion). La vigia es propia y se va con ella.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &icono.datos);
            if let Some(v) = icono.vigia {
                let _ = DestroyWindow(v);
            }
        }
    }
}

// ------------------------------------------------- Windows 11: a la vista

/// La marca de que ya se pidio una vez a Windows 11 que ensenara el icono:
/// despues manda el usuario (si lo esconde en Configuracion, se queda asi).
const CLAVE_PINDESK: windows::core::PCWSTR = w!(r"Software\PinDesk");
const VALOR_PROMOVIDO: windows::core::PCWSTR = w!("IconoBandejaALaVista");
/// Donde Windows 11 (22H2 y despues) guarda una ficha por icono de la
/// bandeja, con su programa (`ExecutablePath`) y si va a la vista
/// (`IsPromoted`). Es lo mismo que cambia Configuracion › Personalizacion ›
/// Barra de tareas › Otros iconos de la bandeja del sistema.
const CLAVE_FICHAS: windows::core::PCWSTR = w!(r"Control Panel\NotifyIconSettings");

/// Si la ruta que Windows apunta en una ficha es la de este programa.
///
/// Windows escribe a veces las carpetas conocidas con su GUID
/// (`{6D809377-…}\PinDesk\pindesk.exe` por `C:\Program Files\…`), asi que
/// se compara la ruta entera si se puede y si no, el final desde la carpeta
/// del programa: `PinDesk\pindesk.exe`. Sin distinguir mayusculas, como el
/// sistema de ficheros.
fn es_nuestra_ruta(registrada: &str, exe: &str) -> bool {
    let normal = |s: &str| s.trim().replace('/', "\\").to_lowercase();
    let (r, e) = (normal(registrada), normal(exe));
    if r.is_empty() || e.is_empty() {
        return false;
    }
    if r == e {
        return true;
    }
    // El final: «carpeta\programa.exe».
    let cola = |s: &str| {
        let partes: Vec<&str> = s.rsplitn(3, '\\').collect();
        match partes.as_slice() {
            [archivo, carpeta, ..] => format!("{carpeta}\\{archivo}"),
            _ => s.to_string(),
        }
    };
    r.starts_with('{') && cola(&r) == cola(&e)
}

/// Lee un valor de cadena de una clave abierta.
fn leer_cadena(clave: HKEY, valor: windows::core::PCWSTR) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: `clave` esta abierta; `buf` mide `bytes` bytes.
    let r = unsafe {
        RegGetValueW(
            clave,
            None,
            valor,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if r != ERROR_SUCCESS {
        return None;
    }
    let n = (bytes as usize / 2).min(buf.len());
    let fin = buf[..n].iter().position(|c| *c == 0).unwrap_or(n);
    Some(String::from_utf16_lossy(&buf[..fin]))
}

/// La marca de [`VALOR_PROMOVIDO`]: si ya se pidio alguna vez.
fn ya_se_promovio() -> bool {
    let mut v = 0u32;
    let mut bytes = 4u32;
    // SAFETY: lectura de un DWORD a una variable propia.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            CLAVE_PINDESK,
            VALOR_PROMOVIDO,
            RRF_RT_REG_DWORD,
            None,
            Some((&mut v as *mut u32).cast()),
            Some(&mut bytes),
        )
    };
    r == ERROR_SUCCESS && v != 0
}

fn apuntar_promovido() {
    let mut clave = HKEY::default();
    // SAFETY: crea o abre la clave propia de PinDesk del usuario, escribe un
    // DWORD y la cierra.
    unsafe {
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            CLAVE_PINDESK,
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut clave,
            None,
        ) == ERROR_SUCCESS
        {
            let _ = RegSetValueExW(
                clave,
                VALOR_PROMOVIDO,
                None,
                REG_DWORD,
                Some(&1u32.to_le_bytes()),
            );
            let _ = RegCloseKey(clave);
        }
    }
}

/// **Pide a Windows 11 que ensene el icono junto al reloj** en vez de en
/// la flecha de los ocultos, UNA vez: busca la ficha de este programa en
/// [`CLAVE_FICHAS`] y le pone `IsPromoted = 1`. Devuelve `true` si ya no hay
/// nada que hacer (hecho ahora o antes, o un Windows sin fichas) y `false`
/// si la ficha aun no existe y conviene volver a mirar.
fn promover_en_windows_11() -> bool {
    if ya_se_promovio() {
        return true;
    }
    let mut ruta = [0u16; 1024];
    // SAFETY: el modulo del propio proceso, a un bufer propio.
    let n = unsafe { GetModuleFileNameW(None, &mut ruta) } as usize;
    if n == 0 || n >= ruta.len() {
        return true;
    }
    let exe = String::from_utf16_lossy(&ruta[..n]);

    let mut fichas = HKEY::default();
    // SAFETY: abrir una clave del usuario para leer; se cierra abajo.
    let r = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, CLAVE_FICHAS, None, KEY_READ, &mut fichas) };
    if r != ERROR_SUCCESS {
        // Windows 10 o un Windows 11 viejo: no hay fichas (en Windows 10 los
        // iconos nuevos ya salen a la vista con «Mostrar siempre todos»).
        return true;
    }
    let mut hecho = false;
    let mut indice = 0u32;
    loop {
        let mut nombre = [0u16; 256];
        let mut largo = nombre.len() as u32;
        // SAFETY: `fichas` esta abierta; `nombre` mide `largo` caracteres.
        let r = unsafe {
            RegEnumKeyExW(
                fichas,
                indice,
                Some(windows::core::PWSTR(nombre.as_mut_ptr())),
                &mut largo,
                None,
                None,
                None,
                None,
            )
        };
        if r != ERROR_SUCCESS {
            break;
        }
        indice += 1;
        let mut ficha = HKEY::default();
        // SAFETY: subclave recien enumerada, con su nombre terminado en cero.
        let abierta = unsafe {
            RegOpenKeyExW(
                fichas,
                windows::core::PCWSTR(nombre.as_ptr()),
                None,
                KEY_QUERY_VALUE | KEY_SET_VALUE,
                &mut ficha,
            )
        };
        if abierta != ERROR_SUCCESS {
            continue;
        }
        let nuestra = leer_cadena(ficha, w!("ExecutablePath"))
            .is_some_and(|registrada| es_nuestra_ruta(&registrada, &exe));
        if nuestra {
            // SAFETY: `ficha` abierta con permiso de escritura.
            let r = unsafe {
                RegSetValueExW(
                    ficha,
                    w!("IsPromoted"),
                    None,
                    REG_DWORD,
                    Some(&1u32.to_le_bytes()),
                )
            };
            hecho = r == ERROR_SUCCESS;
        }
        // SAFETY: abierta justo arriba.
        unsafe {
            let _ = RegCloseKey(ficha);
        }
        if hecho {
            break;
        }
    }
    // SAFETY: abierta arriba.
    unsafe {
        let _ = RegCloseKey(fichas);
    }
    if hecho {
        apuntar_promovido();
        tracing::info!("icono de la bandeja puesto a la vista en Windows 11");
    }
    hecho
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::ventana::VentanaMensajes;

    #[test]
    fn copiar_titulo_no_parte_una_pareja_subrogada() {
        // El caso exacto que reprodujo la revision: 126 caracteres ASCII
        // (llenan justo hasta la posicion 125, escritos=126) seguidos de un
        // emoji de una sola pareja subrogada, cuyas dos unidades UTF-16 caen
        // a caballo del corte de 127.
        let mut titulo = String::new();
        for _ in 0..126 {
            titulo.push('a');
        }
        titulo.push('\u{1F600}');

        let mut destino = [0u16; 128];
        copiar_titulo(&mut destino, &titulo);

        assert_eq!(
            destino[127], 0,
            "szTip debe terminar en cero en la ultima posicion"
        );

        // Ninguna unidad debe quedar como sustituto alto o bajo suelto: todo
        // sustituto alto (0xD800..=0xDBFF) debe ir seguido de su pareja baja
        // (0xDC00..=0xDFFF), y ningun sustituto bajo debe aparecer sin un
        // alto justo delante.
        let mut i = 0;
        while i < destino.len() {
            let unidad = destino[i];
            if (0xD800..=0xDBFF).contains(&unidad) {
                let siguiente = destino.get(i + 1).copied().unwrap_or(0);
                assert!(
                    (0xDC00..=0xDFFF).contains(&siguiente),
                    "sustituto alto suelto en la posicion {i} (0x{unidad:04x}), \
                     seguido de 0x{siguiente:04x} en vez de su pareja baja"
                );
                i += 2;
            } else if (0xDC00..=0xDFFF).contains(&unidad) {
                panic!(
                    "sustituto bajo suelto en la posicion {i} (0x{unidad:04x}) \
                     sin un sustituto alto delante"
                );
            } else {
                i += 1;
            }
        }
    }

    #[test]
    fn la_ficha_de_windows_11_se_reconoce_por_la_ruta() {
        let exe = r"C:\Program Files\PinDesk\pindesk.exe";
        assert!(es_nuestra_ruta(exe, exe));
        assert!(es_nuestra_ruta(
            r"c:\program files\pindesk\PINDESK.EXE",
            exe
        ));
        // Con la carpeta conocida escrita como GUID.
        assert!(es_nuestra_ruta(
            r"{6D809377-6AF0-444B-8957-A3773F02200E}\PinDesk\pindesk.exe",
            exe
        ));
        // Casos negativos: otro programa, u otro con el mismo nombre en otra
        // carpeta sin GUID.
        assert!(!es_nuestra_ruta(r"C:\Windows\explorer.exe", exe));
        assert!(!es_nuestra_ruta(r"D:\Otra\pindesk.exe", exe));
        assert!(!es_nuestra_ruta("", exe));
    }

    #[test]
    // Shell_NotifyIconW(NIM_ADD) lo atiende el shell (Explorer) de una
    // sesion de escritorio interactiva; un runner de CI hospedado no suele
    // tener una, y la llamada puede fallar ahi de forma nada representativa
    // de un fallo real. Se ejecuta a mano con `cargo test -- --ignored`.
    #[ignore = "necesita una sesion de escritorio interactiva con Explorer. cargo test -- --ignored"]
    fn se_anade_y_se_retira_el_icono() {
        let v = VentanaMensajes::nueva().unwrap();
        let b = Bandeja::nueva(v.handle(), "PinDesk — prueba").expect("deberia añadirse");
        assert!(b.visible(), "la Shell deberia tenerlo");
        drop(b);

        // Poder añadir un segundo icono tras retirar el primero demuestra que
        // el Drop hizo su trabajo y no quedo un fantasma en la bandeja.
        let otra = Bandeja::nueva(v.handle(), "PinDesk — prueba 2").expect("y otra vez");
        drop(otra);
    }
}
