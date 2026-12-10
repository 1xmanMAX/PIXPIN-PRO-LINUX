//! **Los dedos en el panel tactil, por su entrada cruda** (22-nov-2026, el
//! dueño con la v0.24.8: en Telegram el deslizar de dos dedos no hace nada
//! mientras los dedos siguen puestos; lo hace al levantarlos).
//!
//! La rueda que manda el panel (`WM_MOUSEWHEEL`/`WM_MOUSEHWHEEL`) no tiene
//! «dedos fuera», y tras levantarlos sigue llegando (la inercia). Esto lo
//! saca del propio panel de precision:
//!
//! - **Un hilo propio** ([`vigilar`], una vez por proceso) con una ventana
//!   solo-mensajes (`HWND_MESSAGE`) que se apunta a la entrada cruda del
//!   digitalizador del panel (pagina 0x0D, uso 0x05) con `RIDEV_INPUTSINK`:
//!   le llegan los informes aunque la ventana del chat no este delante
//!   (Windows desplaza la ventana de debajo del raton aunque no lo este).
//!   Ninguna otra ventana del programa pide esa entrada, asi que no se le
//!   quita a nadie, y apuntarse a un digitalizador no cambia nada de lo de
//!   siempre: la rueda sigue llegando igual a todas las ventanas.
//! - **Cada informe** se lee con el analizador de HID de Windows (`hid.dll`):
//!   la cuenta de contactos (uso 0x54) y, en cada coleccion de dedo, si la
//!   punta toca (uso 0x42). Las cuentas (fotogramas hibridos, cuantos dedos
//!   son «puestos», el silencio) son de `pindesk_sistema::dedos`, puras y
//!   probadas.
//! - **Quien desliza** pregunta [`dedos`] (o [`puestos`]) al girar la rueda y
//!   en cada vuelta de su bucle. Es un candado con un `Contacto` dentro: nada
//!   que despertar ni mensajes entre hilos.
//!
//! Si el equipo no tiene panel de precision (o no deja leerlo), no llega
//! ningun informe y [`dedos`] dice [`Dedos::SinPanel`]: quien desliza
//! vuelve a lo de antes (acabar cuando la rueda para).

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

pub use pindesk_sistema::dedos::Dedos;
use pindesk_sistema::dedos::{Contacto, Informe};

use windows::Win32::Devices::HumanInterfaceDevice::{
    HIDP_BUTTON_CAPS, HIDP_CAPS, HIDP_STATUS_SUCCESS, HIDP_VALUE_CAPS, HidP_GetButtonCaps,
    HidP_GetCaps, HidP_GetUsageValue, HidP_GetUsages, HidP_GetValueCaps, HidP_Input,
    PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER,
    RID_INPUT, RIDEV_INPUTSINK, RIDI_PREPARSEDDATA, RIM_TYPEHID, RegisterRawInputDevices,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG,
    RegisterClassW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_INPUT, WNDCLASSW,
};
use windows::core::w;

/// La pagina de los digitalizadores en HID.
const PAGINA_DIGITALIZADOR: u16 = 0x0D;
/// El panel tactil (de precision) dentro de esa pagina.
const USO_PANEL: u16 = 0x05;
/// La punta del dedo toca.
const USO_PUNTA: u16 = 0x42;
/// La cuenta de contactos del fotograma.
const USO_CUENTA: u16 = 0x54;

static CONTACTO: Mutex<Contacto> = Mutex::new(Contacto::nuevo());
static EMPEZADO: AtomicBool = AtomicBool::new(false);
static ORIGEN: OnceLock<Instant> = OnceLock::new();

fn ahora_ms() -> u64 {
    ORIGEN.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// **Empezar a escuchar el panel**, si no se hacia ya. Lo llama cada ventana
/// que desliza con dos dedos al abrirse; solo la primera vez hace algo.
pub fn vigilar() {
    if EMPEZADO.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = ahora_ms();
    let lanzado = std::thread::Builder::new()
        .name("panel-tactil".into())
        .spawn(|| {
            if let Err(e) = escuchar() {
                tracing::info!(?e, "sin entrada cruda del panel tactil");
            }
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el hilo del panel tactil");
    }
}

/// **Los dedos ahora**.
pub fn dedos() -> Dedos {
    CONTACTO
        .lock()
        .map(|c| c.dedos(ahora_ms()))
        .unwrap_or(Dedos::SinPanel)
}

/// Si hay dos dedos (o mas) en el panel ahora.
pub fn puestos() -> bool {
    dedos().puestos()
}

fn escuchar() -> windows::core::Result<()> {
    // SAFETY: modulo propio; la clase apunta a un procedimiento estatico y a
    // un nombre estatico. Registrarla dos veces falla sin efecto, y
    // CreateWindowExW informa del fallo real si lo hubiera.
    let hwnd = unsafe {
        let instancia = GetModuleHandleW(None)?;
        let clase = WNDCLASSW {
            lpfnWndProc: Some(procedimiento),
            hInstance: instancia.into(),
            lpszClassName: w!("PinDeskPanelTactil"),
            ..Default::default()
        };
        let _ = RegisterClassW(&clase);
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("PinDeskPanelTactil"),
            w!(""),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instancia.into()),
            None,
        )?
    };
    let dispositivo = RAWINPUTDEVICE {
        usUsagePage: PAGINA_DIGITALIZADOR,
        usUsage: USO_PANEL,
        dwFlags: RIDEV_INPUTSINK,
        hwndTarget: hwnd,
    };
    // SAFETY: un solo dispositivo bien formado, con su tamano, y la ventana
    // de destino es de este hilo y vive mientras el.
    unsafe {
        RegisterRawInputDevices(&[dispositivo], std::mem::size_of::<RAWINPUTDEVICE>() as u32)?;
    }
    let mut msg = MSG::default();
    // SAFETY: el bucle de mensajes de siempre, del hilo que creo la ventana.
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

extern "system" fn procedimiento(
    hwnd: HWND,
    mensaje: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if mensaje == WM_INPUT {
        leer(HRAWINPUT(lparam.0 as *mut _));
    }
    // SAFETY: lo de siempre con los mismos argumentos que paso Windows
    // (WM_INPUT tambien: asi Windows libera lo suyo).
    unsafe { DefWindowProcW(hwnd, mensaje, wparam, lparam) }
}

/// Lo que se sabe de un aparato: su descripcion analizada y donde mirar.
struct Aparato {
    /// Los datos «preanalizados» de Windows, en `u64` para ir alineados.
    preanalizado: Vec<u64>,
    /// Las colecciones de dedo (las que tienen punta): una por hueco.
    dedos: Vec<u16>,
    /// La coleccion que trae la cuenta de contactos, si la trae.
    cuenta: Option<u16>,
}

impl Aparato {
    fn datos(&self) -> PHIDP_PREPARSED_DATA {
        PHIDP_PREPARSED_DATA(self.preanalizado.as_ptr() as isize)
    }

    fn nuevo(aparato: HANDLE) -> Option<Self> {
        let mut tam = 0u32;
        // SAFETY: sin destino, solo pregunta el tamano.
        unsafe {
            GetRawInputDeviceInfoW(Some(aparato), RIDI_PREPARSEDDATA, None, &mut tam);
        }
        if tam == 0 {
            return None;
        }
        let mut preanalizado = vec![0u64; (tam as usize).div_ceil(8)];
        // SAFETY: el destino tiene al menos `tam` bytes.
        let n = unsafe {
            GetRawInputDeviceInfoW(
                Some(aparato),
                RIDI_PREPARSEDDATA,
                Some(preanalizado.as_mut_ptr().cast()),
                &mut tam,
            )
        };
        if n == 0 || n == u32::MAX {
            return None;
        }
        let mut a = Aparato {
            preanalizado,
            dedos: Vec::new(),
            cuenta: None,
        };
        let datos = a.datos();
        let mut caps = HIDP_CAPS::default();
        // SAFETY: datos preanalizados recien leidos de Windows.
        if unsafe { HidP_GetCaps(datos, &mut caps) } != HIDP_STATUS_SUCCESS {
            return None;
        }
        let mut nb = caps.NumberInputButtonCaps;
        let mut botones = vec![HIDP_BUTTON_CAPS::default(); nb as usize];
        if nb > 0
            // SAFETY: el destino tiene sitio para `nb` entradas.
            && unsafe { HidP_GetButtonCaps(HidP_Input, botones.as_mut_ptr(), &mut nb, datos) }
                == HIDP_STATUS_SUCCESS
        {
            botones.truncate(nb as usize);
        } else {
            botones.clear();
        }
        for b in botones
            .iter()
            .filter(|b| b.UsagePage == PAGINA_DIGITALIZADOR)
        {
            // SAFETY: el union se lee segun `IsRange`, como dice Windows.
            let punta = unsafe {
                if b.IsRange {
                    (b.Anonymous.Range.UsageMin..=b.Anonymous.Range.UsageMax).contains(&USO_PUNTA)
                } else {
                    b.Anonymous.NotRange.Usage == USO_PUNTA
                }
            };
            if punta && !a.dedos.contains(&b.LinkCollection) {
                a.dedos.push(b.LinkCollection);
            }
        }
        let mut nv = caps.NumberInputValueCaps;
        let mut valores = vec![HIDP_VALUE_CAPS::default(); nv as usize];
        if nv > 0
            // SAFETY: el destino tiene sitio para `nv` entradas.
            && unsafe { HidP_GetValueCaps(HidP_Input, valores.as_mut_ptr(), &mut nv, datos) }
                == HIDP_STATUS_SUCCESS
        {
            valores.truncate(nv as usize);
        } else {
            valores.clear();
        }
        a.cuenta = valores
            .iter()
            .filter(|v| v.UsagePage == PAGINA_DIGITALIZADOR)
            .find(|v| {
                // SAFETY: el union se lee segun `IsRange`.
                unsafe {
                    if v.IsRange {
                        (v.Anonymous.Range.UsageMin..=v.Anonymous.Range.UsageMax)
                            .contains(&USO_CUENTA)
                    } else {
                        v.Anonymous.NotRange.Usage == USO_CUENTA
                    }
                }
            })
            .map(|v| v.LinkCollection);
        Some(a)
    }

    /// Un informe del aparato. `None`: no es de los dedos (otro informe del
    /// mismo aparato) y no dice nada.
    fn leer(&self, informe: &mut [u8]) -> Option<Informe> {
        let datos = self.datos();
        let contactos = self.cuenta.and_then(|c| {
            let mut v = 0u32;
            // SAFETY: informe entero del aparato de estos datos.
            let st = unsafe {
                HidP_GetUsageValue(
                    HidP_Input,
                    PAGINA_DIGITALIZADOR,
                    Some(c),
                    USO_CUENTA,
                    &mut v,
                    datos,
                    informe,
                )
            };
            (st == HIDP_STATUS_SUCCESS).then_some(v)
        });
        let mut leidas = false;
        let mut puntas = 0u32;
        for &c in &self.dedos {
            let mut lista = [0u16; 32];
            let mut largo = lista.len() as u32;
            // SAFETY: la lista tiene sitio para `largo` usos; informe entero.
            let st = unsafe {
                HidP_GetUsages(
                    HidP_Input,
                    PAGINA_DIGITALIZADOR,
                    Some(c),
                    lista.as_mut_ptr(),
                    &mut largo,
                    datos,
                    informe,
                )
            };
            if st == HIDP_STATUS_SUCCESS {
                leidas = true;
                let largo = (largo as usize).min(lista.len());
                if lista[..largo].contains(&USO_PUNTA) {
                    puntas += 1;
                }
            }
        }
        let puntas = leidas.then_some(puntas);
        let sin_nada_que_leer = self.dedos.is_empty() && self.cuenta.is_none();
        if puntas.is_none() && contactos.is_none() && !sin_nada_que_leer {
            return None;
        }
        Some(Informe {
            contactos,
            puntas,
            huecos: (self.dedos.len() as u32).max(1),
        })
    }
}

thread_local! {
    /// Los aparatos vistos, por su asa (`None`: no se pudo leer).
    static APARATOS: std::cell::RefCell<HashMap<isize, Option<Aparato>>> =
        std::cell::RefCell::new(HashMap::new());
}

fn leer(asa: HRAWINPUT) {
    let cabecera = std::mem::size_of::<RAWINPUTHEADER>() as u32;
    let mut tam = 0u32;
    // SAFETY: sin destino, solo pregunta el tamano.
    if unsafe { GetRawInputData(asa, RID_INPUT, None, &mut tam, cabecera) } != 0 || tam == 0 {
        return;
    }
    let mut buf = vec![0u64; (tam as usize).div_ceil(8)];
    // SAFETY: el destino tiene al menos `tam` bytes, alineados a 8.
    let n = unsafe {
        GetRawInputData(
            asa,
            RID_INPUT,
            Some(buf.as_mut_ptr().cast()),
            &mut tam,
            cabecera,
        )
    };
    if n == 0 || n == u32::MAX || (n as usize) < std::mem::size_of::<RAWINPUTHEADER>() {
        return;
    }
    let bytes = n as usize;
    let crudo = buf.as_mut_ptr().cast::<RAWINPUT>();
    // SAFETY: Windows escribio un RAWINPUT entero (`n` bytes) en `buf`.
    let cab = unsafe { (*crudo).header };
    if cab.dwType != RIM_TYPEHID.0 {
        return;
    }
    // SAFETY: es de un HID (dwType), asi que el union es `hid`.
    let (por_informe, cuantos, desde) = unsafe {
        let hid = std::ptr::addr_of_mut!((*crudo).data.hid);
        let datos = std::ptr::addr_of_mut!((*hid).bRawData).cast::<u8>();
        (
            (*hid).dwSizeHid as usize,
            (*hid).dwCount as usize,
            datos.offset_from(buf.as_ptr().cast::<u8>()) as usize,
        )
    };
    if por_informe == 0 || desde + por_informe * cuantos > bytes {
        return;
    }
    // SAFETY: el trozo esta dentro de lo que escribio Windows (mirado arriba).
    let todo = unsafe {
        std::slice::from_raw_parts_mut(
            buf.as_mut_ptr().cast::<u8>().add(desde),
            por_informe * cuantos,
        )
    };
    let ms = ahora_ms();
    APARATOS.with(|a| {
        let mut a = a.borrow_mut();
        let aparato = a
            .entry(cab.hDevice.0 as isize)
            .or_insert_with(|| Aparato::nuevo(cab.hDevice));
        let Some(aparato) = aparato.as_ref() else {
            return;
        };
        for informe in todo.chunks_exact_mut(por_informe) {
            if let Some(i) = aparato.leer(informe)
                && let Ok(mut c) = CONTACTO.lock()
            {
                c.informe(ms, i);
            }
        }
    });
}
