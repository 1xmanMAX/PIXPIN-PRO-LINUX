//! **Ficheros que pasan por encima, con OLE** (`IDropTarget`), para ver
//! donde caerian antes de soltarlos (17-nov-2026, los cuadernos del chat:
//! «que se pueda jalar y soltar al cuaderno directamente cualquier
//! documento»).
//!
//! `WM_DROPFILES` (`VentanaOverlay::aceptar_ficheros`) solo avisa al soltar:
//! mientras el Explorador arrastra, la ventana no recibe ni un movimiento del
//! raton (lo lleva el bucle de `DoDragDrop` del otro programa). Con un
//! `IDropTarget` registrado, Windows nos cuenta el camino: entra
//! ([`EventoOverlay::FicherosEncima`]), se mueve (el mismo, con el punto
//! nuevo; solo si cambio, y quien lo atiende se queda con el ultimo de cada
//! vuelta), se va o se cancela con Esc ([`EventoOverlay::FicherosFuera`]) y
//! se suelta (las rutas, como `WM_DROPFILES`, en `ficheros_soltados`, y el
//! punto en `donde_se_soltaron`).
//!
//! Solo ficheros (`CF_HDROP`): a lo demas (un texto, una imagen sin fichero
//! de un navegador) se le dice que no, y no se resalta nada.
//!
//! Los metodos los llama COM en el hilo que registro la ventana (un STA), al
//! bombear sus mensajes: meten eventos en la misma cola que el WndProc.

use std::cell::Cell;
use std::path::PathBuf;

use pindesk_geom::Punto;
use windows::Win32::Foundation::{HWND, POINTL};
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::Ole::{
    CF_HDROP, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl,
    OleInitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::core::{Ref, implement};

use crate::overlay::{EventoOverlay, apuntar_soltados, encolar_para};

thread_local! {
    /// Si este hilo ya entro en OLE (es por hilo: el apartamento lo es).
    static OLE_LISTO: Cell<bool> = const { Cell::new(false) };
}

fn asegurar_ole() -> bool {
    OLE_LISTO.with(|listo| {
        if listo.get() {
            return true;
        }
        // SAFETY: `OleInitialize` no tiene precondiciones; el reservado va
        // en nulo. En un hilo que ya es STA solo sube la cuenta. No se baja
        // nunca: el hilo de la ventana vive lo que ella, como en el arrastre
        // de los pines (`pindesk-pin::arrastre`).
        let ok = unsafe { OleInitialize(None) }.is_ok();
        listo.set(ok);
        ok
    })
}

/// **Registra la ventana `hwnd` para que le cuenten los arrastres de
/// ficheros que pasan por encima.** Devuelve si se pudo; si no, sigue
/// valiendo `WM_DROPFILES` (sin resaltar nada hasta soltar).
pub fn aceptar_arrastre_de_fuera(hwnd: HWND) -> bool {
    if !asegurar_ole() {
        return false;
    }
    let destino: IDropTarget = Destino {
        hwnd,
        con_ficheros: Cell::new(false),
        ultimo: Cell::new(None),
    }
    .into();
    // SAFETY: ventana propia y viva, del hilo que llama (OLE lo exige); el
    // registro se queda con su propia referencia del destino.
    unsafe { RegisterDragDrop(hwnd, &destino) }.is_ok()
}

/// Lo contrario de [`aceptar_arrastre_de_fuera`]. Hay que llamarlo antes de
/// destruir la ventana (si no, OLE lo hace al destruirla, con un aviso).
pub fn dejar_arrastre_de_fuera(hwnd: HWND) {
    // SAFETY: si no estaba registrada solo devuelve un error.
    let _ = unsafe { RevokeDragDrop(hwnd) };
}

#[implement(IDropTarget)]
struct Destino {
    hwnd: HWND,
    /// Si lo que entro trae ficheros.
    con_ficheros: Cell<bool>,
    /// El ultimo punto avisado: el mismo otra vez no se repite.
    ultimo: Cell<Option<Punto>>,
}

fn formato_de_ficheros() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

fn punto(pt: &POINTL) -> Punto {
    Punto { x: pt.x, y: pt.y }
}

fn efecto(salida: *mut DROPEFFECT, que: DROPEFFECT) {
    if !salida.is_null() {
        // SAFETY: OLE pasa un puntero valido durante la llamada.
        unsafe { *salida = que };
    }
}

/// Las rutas de un `CF_HDROP`, como en `WM_DROPFILES`.
fn rutas_de(datos: &IDataObject) -> Vec<PathBuf> {
    let formato = formato_de_ficheros();
    // SAFETY: `GetData` con un FORMATETC valido; el medio se libera abajo
    // con `ReleaseStgMedium` pase lo que pase.
    let Ok(mut medio) = (unsafe { datos.GetData(&formato) }) else {
        return Vec::new();
    };
    let mut rutas = Vec::new();
    // SAFETY: con TYMED_HGLOBAL y CF_HDROP, `hGlobal` es un HDROP valido
    // mientras viva el medio.
    unsafe {
        let arrastre = HDROP(medio.u.hGlobal.0);
        let cuantos = DragQueryFileW(arrastre, 0xFFFF_FFFF, None);
        for i in 0..cuantos {
            let largo = DragQueryFileW(arrastre, i, None) as usize;
            if largo == 0 {
                continue;
            }
            let mut buffer = vec![0u16; largo + 1];
            let escritos = DragQueryFileW(arrastre, i, Some(&mut buffer)) as usize;
            if escritos > 0 {
                rutas.push(PathBuf::from(String::from_utf16_lossy(&buffer[..escritos])));
            }
        }
        ReleaseStgMedium(&mut medio);
    }
    rutas
}

impl Destino_Impl {
    fn avisar(&self, p: Punto) {
        if self.ultimo.get() != Some(p) {
            self.ultimo.set(Some(p));
            encolar_para(self.hwnd, EventoOverlay::FicherosEncima(p));
        }
    }
}

impl IDropTarget_Impl for Destino_Impl {
    fn DragEnter(
        &self,
        pdataobj: Ref<IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let formato = formato_de_ficheros();
        let si = pdataobj
            .as_ref()
            // SAFETY: preguntar no toca nada.
            .is_some_and(|d| unsafe { d.QueryGetData(&formato) }.is_ok());
        self.con_ficheros.set(si);
        self.ultimo.set(None);
        if si {
            efecto(pdweffect, DROPEFFECT_COPY);
            self.avisar(punto(pt));
        } else {
            efecto(pdweffect, DROPEFFECT_NONE);
        }
        Ok(())
    }

    fn DragOver(
        &self,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        if self.con_ficheros.get() {
            efecto(pdweffect, DROPEFFECT_COPY);
            self.avisar(punto(pt));
        } else {
            efecto(pdweffect, DROPEFFECT_NONE);
        }
        Ok(())
    }

    fn DragLeave(&self) -> windows::core::Result<()> {
        if self.con_ficheros.replace(false) {
            self.ultimo.set(None);
            encolar_para(self.hwnd, EventoOverlay::FicherosFuera);
        }
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: Ref<IDataObject>,
        _grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> windows::core::Result<()> {
        let tenia = self.con_ficheros.replace(false);
        self.ultimo.set(None);
        let rutas = pdataobj.as_ref().map(rutas_de).unwrap_or_default();
        if !tenia || rutas.is_empty() {
            efecto(pdweffect, DROPEFFECT_NONE);
            encolar_para(self.hwnd, EventoOverlay::FicherosFuera);
            return Ok(());
        }
        efecto(pdweffect, DROPEFFECT_COPY);
        encolar_para(self.hwnd, EventoOverlay::FicherosFuera);
        apuntar_soltados(self.hwnd, rutas, punto(pt));
        Ok(())
    }
}
