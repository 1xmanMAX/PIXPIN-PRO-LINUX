//! Dialogos nativos de Win32 que no dependen de una ventana propia.
//!
//! Hoy solo hay uno: un cuadro de error para fallos que ocurren antes de
//! tener bandeja, ventana o consola con las que avisar al usuario (p. ej.
//! un fallo de arranque). Vive aqui y no en `apps/pindesk` a proposito: el
//! documento maestro reparte los crates entre los que tienen
//! `#![forbid(unsafe_code)]` y los que hablan con Win32 de forma auditada,
//! y el ejecutable no es ninguno de los dos -- cualquier `unsafe` suyo
//! quedaria fuera de esa contabilidad. Ademas, S1-B va a necesitar el mismo
//! tipo de dialogo, asi que de paso queda reutilizable.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
use windows::core::HSTRING;

/// Muestra un cuadro de error modal, sin ventana propietaria.
///
/// Pensado como ultimo recurso cuando no hay bandeja, ventana ni consola con
/// las que avisar al usuario de un fallo. No traduce `mensaje` ni `titulo`:
/// quien la llame es responsable de pasar texto ya traducido si tiene un
/// catalogo cargado, o texto sin traducir si el fallo ocurrio antes de
/// tenerlo (mejor un mensaje en el idioma equivocado que ningun mensaje).
pub fn mostrar_error_fatal(titulo: &str, mensaje: &str) {
    let mensaje = HSTRING::from(mensaje);
    let titulo = HSTRING::from(titulo);

    // SAFETY: `mensaje` y `titulo` son HSTRING propias, vivas durante toda la
    // llamada; None como ventana propietaria es un uso valido y documentado
    // de MessageBoxW (crea un cuadro sin padre).
    unsafe {
        let _ = MessageBoxW(None, &mensaje, &titulo, MB_OK | MB_ICONERROR);
    }
}

/// Pregunta si continuar con algo irreversible. `false` si el usuario dice
/// que no **y tambien** si cierra el cuadro: ante la duda, no se destruye.
///
/// El boton por defecto es «No» (`MB_DEFBUTTON2`) a proposito: quien pulsa
/// Intro por inercia sobre un cuadro que no leyo no debe borrar nada.
pub fn confirmar_destructivo(propietaria: HWND, titulo: &str, mensaje: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO};

    let mensaje = HSTRING::from(mensaje);
    let titulo = HSTRING::from(titulo);
    // SAFETY: HSTRING propias vivas durante la llamada; la ventana
    // propietaria es del llamante y esta viva mientras el cuadro es modal.
    let r = unsafe {
        MessageBoxW(
            Some(propietaria),
            &mensaje,
            &titulo,
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
        )
    };
    r == IDYES
}

/// Pregunta de si/no con el icono de pregunta y Si como opcion por defecto:
/// para «¿guardar lo dibujado?» (D54), donde perder el trabajo es peor que
/// crear un pin de mas.
pub fn preguntar(propietaria: HWND, titulo: &str, mensaje: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IDYES, MB_ICONQUESTION, MB_YESNO};

    let mensaje = HSTRING::from(mensaje);
    let titulo = HSTRING::from(titulo);
    // SAFETY: HSTRING propias vivas durante la llamada; la ventana
    // propietaria es del llamante y esta viva mientras el cuadro es modal.
    unsafe {
        MessageBoxW(
            Some(propietaria),
            &mensaje,
            &titulo,
            MB_YESNO | MB_ICONQUESTION,
        ) == IDYES
    }
}

/// Pregunta de si/no **sin ventana propia y por encima de todo**, con «No»
/// por defecto: la usa la linea de ordenes cuando un enlace `pixpin://` pide
/// algo que no esta en la lista blanca (`orden::seguridad`). La copia que
/// pregunta no tiene ventanas, y sin `MB_TOPMOST`/`MB_SETFOREGROUND` el
/// cuadro podria nacer detras del navegador que lanzo el enlace.
pub fn confirmar_al_frente(titulo: &str, mensaje: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO,
    };
    let mensaje = HSTRING::from(mensaje);
    let titulo = HSTRING::from(titulo);
    // SAFETY: HSTRING propias vivas durante la llamada; sin propietaria.
    let r = unsafe {
        MessageBoxW(
            None,
            &mensaje,
            &titulo,
            MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2 | MB_TOPMOST | MB_SETFOREGROUND,
        )
    };
    r == IDYES
}

/// Pregunta de si/no **sin ventana propia y por encima de todo, con «Si»
/// por defecto**: «Salir» de la bandeja con una reunion grabandose, donde
/// «Si» es terminar y guardar (lo que se queria al salir) y «No» seguir
/// grabando. Ninguna de las dos pierde nada.
pub fn preguntar_al_frente(titulo: &str, mensaje: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_DEFBUTTON1, MB_ICONQUESTION, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO,
    };
    let mensaje = HSTRING::from(mensaje);
    let titulo = HSTRING::from(titulo);
    // SAFETY: HSTRING propias vivas durante la llamada; sin propietaria.
    let r = unsafe {
        MessageBoxW(
            None,
            &mensaje,
            &titulo,
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON1 | MB_TOPMOST | MB_SETFOREGROUND,
        )
    };
    r == IDYES
}

/// Lo elegido en [`elegir_al_frente`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eleccion {
    /// «Si».
    Si,
    /// «No».
    No,
    /// «Cancelar» o el cuadro cerrado: ni una cosa ni otra, por ahora.
    Luego,
}

/// Pregunta de **si / no / cancelar sin ventana propia y por encima de
/// todo**, con «Si» por defecto: «Se cortó una grabación… ¿Recuperar?»,
/// donde «Si» recupera, «No» descarta (y quien llama vuelve a preguntar
/// antes de borrar) y «Cancelar» lo deja para la proxima vez.
pub fn elegir_al_frente(titulo: &str, mensaje: &str) -> Eleccion {
    use windows::Win32::UI::WindowsAndMessaging::{
        IDNO, IDYES, MB_DEFBUTTON1, MB_ICONWARNING, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNOCANCEL,
    };
    let mensaje = HSTRING::from(mensaje);
    let titulo = HSTRING::from(titulo);
    // SAFETY: HSTRING propias vivas durante la llamada; sin propietaria.
    let r = unsafe {
        MessageBoxW(
            None,
            &mensaje,
            &titulo,
            MB_YESNOCANCEL | MB_ICONWARNING | MB_DEFBUTTON1 | MB_TOPMOST | MB_SETFOREGROUND,
        )
    };
    if r == IDYES {
        Eleccion::Si
    } else if r == IDNO {
        Eleccion::No
    } else {
        Eleccion::Luego
    }
}

/// Un aviso de solo «Aceptar», sin ventana propia y por encima de todo:
/// lo que la linea de ordenes no pudo hacer cuando no hay consola donde
/// decirlo (un enlace, el menu del Explorador).
pub fn avisar_al_frente(titulo: &str, mensaje: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{
        MB_ICONINFORMATION, MB_SETFOREGROUND, MB_TOPMOST,
    };
    let mensaje = HSTRING::from(mensaje);
    let titulo = HSTRING::from(titulo);
    // SAFETY: HSTRING propias vivas durante la llamada; sin propietaria.
    unsafe {
        let _ = MessageBoxW(
            None,
            &mensaje,
            &titulo,
            MB_OK | MB_ICONINFORMATION | MB_TOPMOST | MB_SETFOREGROUND,
        );
    }
}

thread_local! {
    /// Los rotulos de los dos botones de [`copiar_o_descartar`] y el gancho
    /// que los pone, mientras el cuadro esta abierto en este hilo.
    static ROTULOS: std::cell::RefCell<Option<(HSTRING, HSTRING, isize)>> =
        const { std::cell::RefCell::new(None) };
}

/// El gancho de CBT que cambia «Si»/«No» por los rotulos propios al
/// activarse el cuadro, y se quita solo.
unsafe extern "system" fn rotular(
    codigo: i32,
    w: windows::Win32::Foundation::WPARAM,
    l: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, HCBT_ACTIVATE, HHOOK, IDNO, IDYES, SetDlgItemTextW, UnhookWindowsHookEx,
    };
    if codigo == HCBT_ACTIVATE as i32 {
        let cuadro = HWND(w.0 as *mut core::ffi::c_void);
        ROTULOS.with(|r| {
            if let Some((si, no, gancho)) = r.borrow_mut().take() {
                // SAFETY: `cuadro` es el MessageBox que se esta activando en
                // este hilo; las HSTRING viven hasta el final del bloque. El
                // gancho es el que se puso en `copiar_o_descartar`.
                unsafe {
                    let _ = SetDlgItemTextW(cuadro, IDYES.0, &si);
                    let _ = SetDlgItemTextW(cuadro, IDNO.0, &no);
                    let _ = UnhookWindowsHookEx(HHOOK(gancho as *mut core::ffi::c_void));
                }
            }
        });
    }
    // SAFETY: pasar el aviso al siguiente gancho, como pide la API.
    unsafe { CallNextHookEx(None, codigo, w, l) }
}

/// **Un aviso con dos botones propios** («Copiar» y «Descartar»), sin
/// ventana propia y por encima de todo: el informe de un fallo al abrir.
/// `true` si se pulso el primero. Es un `MessageBoxW` de «Si/No» con los
/// rotulos cambiados por un gancho de CBT del propio hilo (sin el manifiesto
/// de Common Controls 6 no hay `TaskDialog`).
pub fn copiar_o_descartar(titulo: &str, mensaje: &str, primero: &str, segundo: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::MB_ICONWARNING;
    dos_botones(titulo, mensaje, primero, segundo, MB_ICONWARNING)
}

/// Lo mismo para una pregunta que no avisa de nada malo: «Traer de todos» y
/// «Cerrar». `true` si se pulso el primero.
pub fn elegir_de_dos_al_frente(titulo: &str, mensaje: &str, primero: &str, segundo: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::MB_ICONQUESTION;
    dos_botones(titulo, mensaje, primero, segundo, MB_ICONQUESTION)
}

fn dos_botones(
    titulo: &str,
    mensaje: &str,
    primero: &str,
    segundo: &str,
    icono: windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE,
) -> bool {
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        IDYES, MB_DEFBUTTON1, MB_SETFOREGROUND, MB_TOPMOST, MB_YESNO, SetWindowsHookExW,
        UnhookWindowsHookEx, WH_CBT,
    };
    let mensaje = HSTRING::from(mensaje);
    let titulo = HSTRING::from(titulo);
    // SAFETY: gancho de este hilo (`GetCurrentThreadId`), sin modulo; se
    // quita en `rotular` al activarse el cuadro o aqui si no llego a
    // activarse.
    let gancho = unsafe { SetWindowsHookExW(WH_CBT, Some(rotular), None, GetCurrentThreadId()) };
    if let Ok(g) = gancho {
        ROTULOS.with(|r| {
            *r.borrow_mut() = Some((HSTRING::from(primero), HSTRING::from(segundo), g.0 as isize))
        });
    }
    // SAFETY: HSTRING propias vivas durante la llamada; sin propietaria.
    let r = unsafe {
        MessageBoxW(
            None,
            &mensaje,
            &titulo,
            MB_YESNO | icono | MB_DEFBUTTON1 | MB_TOPMOST | MB_SETFOREGROUND,
        )
    };
    // Si el cuadro no llego a activarse, el gancho sigue: se quita.
    if let Some((_, _, g)) = ROTULOS.with(|r| r.borrow_mut().take()) {
        // SAFETY: el gancho puesto arriba, aun sin quitar.
        unsafe {
            let _ = UnhookWindowsHookEx(windows::Win32::UI::WindowsAndMessaging::HHOOK(
                g as *mut core::ffi::c_void,
            ));
        }
    }
    r == IDYES
}

thread_local! {
    static ROTULOS_TRES: std::cell::RefCell<Option<([HSTRING; 3], isize)>> =
        const { std::cell::RefCell::new(None) };
}

unsafe extern "system" fn rotular_tres(
    codigo: i32,
    w: windows::Win32::Foundation::WPARAM,
    l: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, HCBT_ACTIVATE, HHOOK, IDCANCEL, IDNO, IDYES, SetDlgItemTextW,
        UnhookWindowsHookEx,
    };
    if codigo == HCBT_ACTIVATE as i32 {
        let cuadro = HWND(w.0 as *mut core::ffi::c_void);
        ROTULOS_TRES.with(|r| {
            if let Some((t, gancho)) = r.borrow_mut().take() {
                // SAFETY: `cuadro` es el cuadro que se activa en este hilo y
                // las cadenas viven en el `thread_local` hasta aqui.
                unsafe {
                    let _ = SetDlgItemTextW(cuadro, IDYES.0, &t[0]);
                    let _ = SetDlgItemTextW(cuadro, IDNO.0, &t[1]);
                    let _ = SetDlgItemTextW(cuadro, IDCANCEL.0, &t[2]);
                    let _ = UnhookWindowsHookEx(HHOOK(gancho as *mut core::ffi::c_void));
                }
            }
        });
    }
    // SAFETY: se pasa el aviso tal cual al siguiente gancho.
    unsafe { CallNextHookEx(None, codigo, w, l) }
}

/// **Una pregunta con tres botones propios** sobre `propietaria`: el primero
/// (`si`) es [`Eleccion::Si`], el segundo (`no`) [`Eleccion::No`] y el
/// tercero (`cancelar`, tambien Esc) [`Eleccion::Luego`]. Es el «Borrar
/// todo / Conservar las fotos en el chat / Cancelar» de borrar una clase
/// (Android 0.246). Como [`copiar_o_descartar`]: un `MessageBoxW` con los
/// rotulos cambiados por un gancho de CBT del propio hilo.
pub fn elegir_entre_tres(
    propietaria: HWND,
    titulo: &str,
    mensaje: &str,
    si: &str,
    no: &str,
    cancelar: &str,
) -> Eleccion {
    use windows::Win32::UI::WindowsAndMessaging::{MB_DEFBUTTON3, MB_ICONWARNING};
    tres_botones(
        Some(propietaria),
        titulo,
        mensaje,
        [si, no, cancelar],
        MB_ICONWARNING | MB_DEFBUTTON3,
    )
}

/// **Tres botones propios sin ventana propia y por encima de todo**: como
/// [`elegir_entre_tres`] pero para un aviso que llega solo (el «Por que se
/// cerro PinDesk» al abrir, con «Copiar», «Abrir carpeta» y «Cerrar»). El
/// tercero (y Esc, y la X) es [`Eleccion::Luego`].
pub fn elegir_entre_tres_al_frente(
    titulo: &str,
    mensaje: &str,
    si: &str,
    no: &str,
    cancelar: &str,
) -> Eleccion {
    use windows::Win32::UI::WindowsAndMessaging::{
        MB_DEFBUTTON1, MB_ICONERROR, MB_SETFOREGROUND, MB_TOPMOST,
    };
    tres_botones(
        None,
        titulo,
        mensaje,
        [si, no, cancelar],
        MB_ICONERROR | MB_DEFBUTTON1 | MB_TOPMOST | MB_SETFOREGROUND,
    )
}

fn tres_botones(
    propietaria: Option<HWND>,
    titulo: &str,
    mensaje: &str,
    [si, no, cancelar]: [&str; 3],
    banderas: windows::Win32::UI::WindowsAndMessaging::MESSAGEBOX_STYLE,
) -> Eleccion {
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        IDNO, IDYES, MB_YESNOCANCEL, SetWindowsHookExW, UnhookWindowsHookEx, WH_CBT,
    };
    let mensaje = HSTRING::from(mensaje);
    let titulo = HSTRING::from(titulo);
    // SAFETY: gancho de este hilo, sin modulo; se quita en `rotular_tres` al
    // activarse el cuadro o aqui si no llego a activarse.
    let gancho =
        unsafe { SetWindowsHookExW(WH_CBT, Some(rotular_tres), None, GetCurrentThreadId()) };
    if let Ok(g) = gancho {
        ROTULOS_TRES.with(|r| {
            *r.borrow_mut() = Some((
                [
                    HSTRING::from(si),
                    HSTRING::from(no),
                    HSTRING::from(cancelar),
                ],
                g.0 as isize,
            ))
        });
    }
    // SAFETY: HSTRING propias vivas durante la llamada.
    let r = unsafe { MessageBoxW(propietaria, &mensaje, &titulo, MB_YESNOCANCEL | banderas) };
    if let Some((_, g)) = ROTULOS_TRES.with(|r| r.borrow_mut().take()) {
        // SAFETY: el gancho puesto arriba, aun sin quitar.
        unsafe {
            let _ = UnhookWindowsHookEx(windows::Win32::UI::WindowsAndMessaging::HHOOK(
                g as *mut core::ffi::c_void,
            ));
        }
    }
    if r == IDYES {
        Eleccion::Si
    } else if r == IDNO {
        Eleccion::No
    } else {
        Eleccion::Luego
    }
}
