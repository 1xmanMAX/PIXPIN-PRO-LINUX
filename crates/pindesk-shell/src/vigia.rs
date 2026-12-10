//! **El vigia** (15-nov-2026): que un cuelgue o un fallo nativo dejen
//! informe, no solo los panicos.
//!
//! El informe de un usuario («PinDesk se cerro sin dejar traza», el rastro
//! acababa en «Ajustes cerrados» y el dijo que al capturar la app se
//! paraba) no decia nada de lo que paso: el gancho del panico no llego a
//! correr. Eso pasa con un cuelgue que el usuario mata desde el
//! Administrador de tareas y con una excepcion nativa (acceso a memoria no
//! valida, pila desbordada), que no son panicos de Rust.
//!
//! - [`vigilar_cuelgues`]: un hilo pregunta cada segundo a la ventana
//!   principal con `WM_NULL` y tope (`SendMessageTimeoutW`). Cualquier bucle
//!   que bombee (el principal, el del overlay, un menu, un dialogo) contesta;
//!   un hilo parado en una espera que no bombea, no. A los 5 s sin contestar
//!   escribe el informe «PinDesk dejo de responder» con el rastro y un
//!   volcado de memoria (`registros/volcado-*.dmp`, con la pila de cada
//!   hilo); si vuelve, lo apunta. Si sigue colgado a los 20 s con la captura
//!   encima de todo, sale: ese overlay sordo deja el PC inservible
//!   (`pindesk_sistema::cuelgue`).
//! - [`vigilar_fallos_nativos`]: el filtro de excepciones sin atender
//!   (`SetUnhandledExceptionFilter`). Corre en el hilo que fallo, quiza sin
//!   pila (un desbordamiento), asi que no hace casi nada: apunta el puntero
//!   de la excepcion, despierta a un hilo preparado de antemano (con su
//!   propia pila y sus eventos ya creados) y le espera; ese hilo escribe el
//!   volcado y el informe. Despues sigue lo de Windows (WER).
//!
//! Los panicos siguen yendo por el gancho del panico: con `panic = "abort"`
//! Rust sale con `__fastfail`, que no pasa por este filtro.

use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicPtr, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use pindesk_sistema::cuelgue::{self, Que, Vigia};
use pindesk_sistema::informe_de_fallo;
use windows::Win32::Foundation::{CloseHandle, GENERIC_WRITE, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::Storage::FileSystem::{
    CREATE_ALWAYS, CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_NONE,
};
use windows::Win32::System::Diagnostics::Debug::{
    EXCEPTION_POINTERS, MINIDUMP_EXCEPTION_INFORMATION, MINIDUMP_TYPE, MiniDumpWithHandleData,
    MiniDumpWithThreadInfo, MiniDumpWithUnloadedModules, MiniDumpWriteDump,
    SetUnhandledExceptionFilter,
};
use windows::Win32::System::Threading::{
    CreateEventW, GetCurrentProcess, GetCurrentProcessId, GetCurrentThreadId, INFINITE, SetEvent,
    TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IsWindow, SMTO_NORMAL, SendMessageTimeoutW, WM_NULL,
};
use windows::core::PCWSTR;

/// Cada cuanto se pregunta, y cuanto se espera cada respuesta.
const PREGUNTA: Duration = Duration::from_millis(1000);

/// **Vigila la ventana `hwnd`** (la principal, de mensajes) desde un hilo
/// propio. `version` va en el informe. Una vez por proceso.
pub fn vigilar_cuelgues(hwnd: HWND, version: &'static str) {
    static UNA: AtomicBool = AtomicBool::new(false);
    if UNA.swap(true, Ordering::SeqCst) {
        return;
    }
    let crudo = hwnd.0 as isize;
    let lanzado = std::thread::Builder::new()
        .name("vigia-cuelgues".into())
        .spawn(move || bucle_de_cuelgues(crudo, version));
    if let Err(e) = lanzado {
        tracing::warn!(?e, "sin vigia de cuelgues");
    }
}

fn bucle_de_cuelgues(crudo: isize, version: &'static str) {
    let h = HWND(crudo as *mut _);
    let reloj = Instant::now();
    let ms = || reloj.elapsed().as_millis() as u64;
    let mut vigia = Vigia::default();
    let mut otras: Otras = Vec::new();
    loop {
        let desde = ms();
        let mut respuesta = 0usize;
        // SAFETY: WM_NULL no lleva punteros; con tope, esta llamada vuelve
        // aunque el otro hilo no bombee. Un handle muerto la hace fallar.
        let r = unsafe {
            SendMessageTimeoutW(
                h,
                WM_NULL,
                WPARAM(0),
                LPARAM(0),
                SMTO_NORMAL,
                PREGUNTA.as_millis() as u32,
                Some(&mut respuesta),
            )
        };
        // Una espera larga a sabiendas (la captura con scroll...) cuenta
        // como contestar: no es un cuelgue.
        let contesto = r.0 != 0 || cuelgue::hay_espera_adrede();
        // SAFETY: consulta de solo lectura.
        if r.0 == 0 && !unsafe { IsWindow(Some(h)) }.as_bool() {
            // La ventana principal ya no existe: PinDesk esta saliendo.
            return;
        }
        let ahora = ms();
        match vigia.mirar(desde, ahora, contesto, cuelgue::hay_captura_a_la_vista()) {
            Que::Nada => {}
            Que::Informar { ms } => {
                informe_de_fallo::paso(format!(
                    "la interfaz no responde ({} s{})",
                    ms / 1000,
                    if cuelgue::hay_captura_a_la_vista() {
                        ", con la captura a la vista"
                    } else {
                        ""
                    }
                ));
                // La linea va ANTES del volcado: escribir el volcado del
                // propio proceso para todos sus hilos y, si uno tiene un
                // candado del sistema, puede no volver (el 8-dic-2026 el
                // registro del dueno acabo sin esta linea).
                tracing::error!(ms, "PinDesk dejo de responder: se escribe el volcado");
                let volcado = escribir_volcado("cuelgue", None);
                let informe = informe_de_fallo::al_colgarse(version, ms, volcado.as_deref());
                tracing::error!(%informe, "PinDesk dejo de responder");
            }
            Que::Recuperado { ms } => {
                informe_de_fallo::paso(format!(
                    "la interfaz vuelve a responder tras {} s",
                    ms / 1000
                ));
                tracing::warn!(ms, "la interfaz vuelve a responder");
            }
            Que::Rendirse { ms } => {
                informe_de_fallo::paso(format!(
                    "colgado {} s con la captura encima de todo: PinDesk sale",
                    ms / 1000
                ));
                tracing::error!(
                    ms,
                    "colgado con la captura encima de todo: se sale para devolver la pantalla"
                );
                // Que el escritor del registro vuelque la linea.
                std::thread::sleep(Duration::from_millis(300));
                // SAFETY: terminar el propio proceso. No `exit`: los
                // destructores esperarian a candados que tiene el hilo
                // colgado.
                unsafe {
                    let _ = TerminateProcess(GetCurrentProcess(), 0xC0DE);
                }
                return;
            }
        }
        // Las otras ventanas vigiladas (el chat, en su hilo): el vigia solo
        // miraba la principal, y un chat colgado no dejaba rastro.
        mirar_las_otras(ms, &mut otras);
        if contesto {
            std::thread::sleep(PREGUNTA);
        }
    }
}

/// Otra ventana de interfaz con su propio hilo (el chat) que el vigia
/// pregunta tambien: su nombre y como saber su `HWND` (0 si no esta).
type Otra = (&'static str, fn() -> isize);

static OTRAS: std::sync::Mutex<Vec<Otra>> = std::sync::Mutex::new(Vec::new());

/// **Vigila tambien la ventana que diga `hwnd`** (que puede cambiar o no
/// estar: 0), con el nombre `nombre` en el rastro. Su cuelgue se apunta y
/// deja volcado como el de la principal, pero nunca hace salir a PinDesk.
pub fn vigilar_tambien(nombre: &'static str, hwnd: fn() -> isize) {
    if let Ok(mut v) = OTRAS.lock() {
        if !v.iter().any(|(n, _)| *n == nombre) {
            v.push((nombre, hwnd));
        }
    }
}

/// El estado de cada otra ventana: la que se vigilaba y su vigia.
type Otras = Vec<(&'static str, isize, Vigia)>;

/// Pregunta a cada otra ventana con `WM_NULL` y tope, como a la principal.
fn mirar_las_otras(ms: impl Fn() -> u64, otras: &mut Otras) {
    let lista: Vec<Otra> = OTRAS.lock().map(|v| v.clone()).unwrap_or_default();
    for (nombre, de_quien) in lista {
        let crudo = de_quien();
        let i = match otras.iter().position(|(n, ..)| *n == nombre) {
            Some(i) => i,
            None => {
                otras.push((nombre, crudo, Vigia::default()));
                otras.len() - 1
            }
        };
        // Otra ventana (se cerro y se abrio otra): se empieza de cero.
        if otras[i].1 != crudo {
            otras[i] = (nombre, crudo, Vigia::default());
        }
        if crudo == 0 {
            continue;
        }
        let h = HWND(crudo as *mut _);
        let desde = ms();
        let mut respuesta = 0usize;
        // SAFETY: como arriba: WM_NULL sin punteros, con tope.
        let r = unsafe {
            SendMessageTimeoutW(
                h,
                WM_NULL,
                WPARAM(0),
                LPARAM(0),
                SMTO_NORMAL,
                PREGUNTA.as_millis() as u32,
                Some(&mut respuesta),
            )
        };
        // SAFETY: consulta de solo lectura.
        if r.0 == 0 && !unsafe { IsWindow(Some(h)) }.as_bool() {
            continue;
        }
        let contesto = r.0 != 0 || cuelgue::hay_espera_adrede();
        match otras[i].2.mirar(desde, ms(), contesto, false) {
            Que::Informar { ms } => {
                informe_de_fallo::paso(format!("{nombre}: no responde ({} s)", ms / 1000));
                tracing::error!(
                    ms,
                    ventana = nombre,
                    "una ventana dejo de responder: se escribe el volcado"
                );
                let volcado = escribir_volcado(nombre, None);
                tracing::error!(ventana = nombre, volcado = ?volcado, "volcado del cuelgue escrito");
            }
            Que::Recuperado { ms } => {
                informe_de_fallo::paso(format!(
                    "{nombre}: vuelve a responder tras {} s",
                    ms / 1000
                ));
                tracing::warn!(ms, ventana = nombre, "la ventana vuelve a responder");
            }
            Que::Nada | Que::Rendirse { .. } => {}
        }
    }
}

/// Escribe un volcado de memoria del proceso en la carpeta del informe y
/// deja solo los ultimos. `excepcion`: el hilo y el puntero de una
/// excepcion, para que el volcado la lleve.
fn escribir_volcado(
    que: &str,
    excepcion: Option<(u32, *mut EXCEPTION_POINTERS)>,
) -> Option<PathBuf> {
    let carpeta = informe_de_fallo::carpeta()?;
    let ruta = carpeta.join(informe_de_fallo::nombre_de_volcado(
        que,
        informe_de_fallo::ahora(),
    ));
    let ancha: Vec<u16> = ruta
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: ruta terminada en cero y viva durante la llamada; el fichero
    // se cierra abajo pase lo que pase.
    let fichero = unsafe {
        CreateFileW(
            PCWSTR(ancha.as_ptr()),
            GENERIC_WRITE.0,
            FILE_SHARE_NONE,
            None,
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            None,
        )
    }
    .ok()?;
    let info = excepcion.map(|(hilo, punteros)| MINIDUMP_EXCEPTION_INFORMATION {
        ThreadId: hilo,
        ExceptionPointers: punteros,
        ClientPointers: false.into(),
    });
    // Las pilas y el estado de cada hilo, sin la memoria entera: unos megas.
    let tipo = MINIDUMP_TYPE(
        MiniDumpWithThreadInfo.0 | MiniDumpWithUnloadedModules.0 | MiniDumpWithHandleData.0,
    );
    // SAFETY: volcado del propio proceso desde un hilo que no es el que se
    // quiere ver; `info` vive durante la llamada.
    let hecho = unsafe {
        MiniDumpWriteDump(
            GetCurrentProcess(),
            GetCurrentProcessId(),
            fichero,
            tipo,
            info.as_ref().map(|i| i as *const _),
            None,
            None,
        )
    };
    // SAFETY: el handle es de CreateFileW de arriba.
    unsafe {
        let _ = CloseHandle(fichero);
    }
    podar_volcados(&carpeta);
    match hecho {
        Ok(()) => Some(ruta),
        Err(e) => {
            tracing::warn!(?e, "no se pudo escribir el volcado de memoria");
            let _ = std::fs::remove_file(&ruta);
            None
        }
    }
}

fn podar_volcados(carpeta: &std::path::Path) {
    let Ok(lista) = std::fs::read_dir(carpeta) else {
        return;
    };
    let nombres: Vec<String> = lista
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    for n in informe_de_fallo::volcados_que_sobran(&nombres) {
        let _ = std::fs::remove_file(carpeta.join(n));
    }
}

// --- Los fallos nativos ------------------------------------------------------

static EVENTO: AtomicIsize = AtomicIsize::new(0);
static HECHO: AtomicIsize = AtomicIsize::new(0);
static PUNTEROS: AtomicPtr<EXCEPTION_POINTERS> = AtomicPtr::new(std::ptr::null_mut());
static HILO: AtomicU32 = AtomicU32::new(0);
static PRINCIPAL: AtomicU32 = AtomicU32::new(0);
static YA_FALLO: AtomicBool = AtomicBool::new(false);

/// Lo que se espera al hilo que escribe antes de dejar seguir a Windows.
const ESPERA_INFORME_MS: u32 = 15_000;

/// **El filtro de excepciones sin atender.** Llamalo desde el hilo
/// principal (para que el informe lo nombre asi). Una vez por proceso.
pub fn vigilar_fallos_nativos(version: &'static str) {
    static UNA: AtomicBool = AtomicBool::new(false);
    if UNA.swap(true, Ordering::SeqCst) {
        return;
    }
    // SAFETY: dos eventos sin nombre, del proceso, que viven hasta que se
    // acaba (no se cierran: el filtro puede necesitarlos en cualquier
    // momento).
    let (evento, hecho) = unsafe {
        match (
            CreateEventW(None, false, false, PCWSTR::null()),
            CreateEventW(None, false, false, PCWSTR::null()),
        ) {
            (Ok(e), Ok(h)) => (e, h),
            _ => {
                tracing::warn!("sin eventos para el informe de fallos nativos");
                return;
            }
        }
    };
    EVENTO.store(evento.0 as isize, Ordering::SeqCst);
    HECHO.store(hecho.0 as isize, Ordering::SeqCst);
    // SAFETY: id del hilo que llama.
    PRINCIPAL.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
    let lanzado = std::thread::Builder::new()
        .name("informe-nativo".into())
        // Pila de sobra: el volcado y el informe corren aqui, no en el hilo
        // que fallo.
        .stack_size(1 << 20)
        .spawn(move || escritor_de_fallos(version));
    if let Err(e) = lanzado {
        tracing::warn!(?e, "sin hilo para el informe de fallos nativos");
        return;
    }
    // SAFETY: el filtro es una funcion `extern "system"` estatica.
    unsafe {
        SetUnhandledExceptionFilter(Some(filtro));
    }
}

/// Corre en el hilo que fallo: lo minimo, sin reservar memoria.
unsafe extern "system" fn filtro(punteros: *const EXCEPTION_POINTERS) -> i32 {
    // EXCEPTION_CONTINUE_SEARCH: despues, lo de Windows de siempre.
    const SEGUIR: i32 = 0;
    if YA_FALLO.swap(true, Ordering::SeqCst) {
        return SEGUIR;
    }
    PUNTEROS.store(punteros as *mut _, Ordering::SeqCst);
    // SAFETY: id del hilo que llama; los eventos se crearon en la
    // instalacion y no se cierran nunca.
    unsafe {
        HILO.store(GetCurrentThreadId(), Ordering::SeqCst);
        let _ = SetEvent(HANDLE(EVENTO.load(Ordering::SeqCst) as *mut _));
        let _ = WaitForSingleObject(
            HANDLE(HECHO.load(Ordering::SeqCst) as *mut _),
            ESPERA_INFORME_MS,
        );
    }
    SEGUIR
}

fn escritor_de_fallos(version: &'static str) {
    let evento = HANDLE(EVENTO.load(Ordering::SeqCst) as *mut _);
    let hecho = HANDLE(HECHO.load(Ordering::SeqCst) as *mut _);
    // SAFETY: espera sobre un evento propio que no se cierra.
    unsafe {
        let _ = WaitForSingleObject(evento, INFINITE);
    }
    let punteros = PUNTEROS.load(Ordering::SeqCst);
    let hilo = HILO.load(Ordering::SeqCst);
    // SAFETY: el hilo que fallo esta parado en el filtro esperando a
    // `hecho`, asi que su registro de excepcion sigue vivo.
    let (codigo, direccion) = unsafe {
        punteros
            .as_ref()
            .and_then(|p| p.ExceptionRecord.as_ref())
            .map(|r| (r.ExceptionCode.0 as u32, r.ExceptionAddress as usize))
            .unwrap_or((0, 0))
    };
    let nombre = if hilo == PRINCIPAL.load(Ordering::SeqCst) {
        format!("principal (id {hilo})")
    } else {
        format!("id {hilo}")
    };
    informe_de_fallo::paso(format!("fallo nativo 0x{codigo:08X}"));
    let volcado = escribir_volcado("nativo", Some((hilo, punteros)));
    let informe =
        informe_de_fallo::al_reventar(version, codigo, direccion, &nombre, volcado.as_deref());
    tracing::error!(%informe, "fallo nativo");
    // Que el escritor del registro vuelque la linea antes de que Windows
    // cierre el proceso.
    std::thread::sleep(Duration::from_millis(300));
    // SAFETY: evento propio que no se cierra.
    unsafe {
        let _ = SetEvent(hecho);
    }
}
