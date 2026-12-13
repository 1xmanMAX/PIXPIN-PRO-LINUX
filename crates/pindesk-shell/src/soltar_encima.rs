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
//! de un navegador) se le dice que no, y no se resalta nada. **Salvo** en
//! las ventanas registradas con [`aceptar_arrastre_de_fuera_con_todo`] (la
//! bandeja temporal, 12-dic-2026: «soltar cualquier cosa encima la
//! guarda»): alli una imagen (`PNG` o `CF_DIB`) o un texto
//! (`CF_UNICODETEXT`) sin fichero se escriben en un fichero de la carpeta
//! temporal (`%TEMP%\PinDesk\soltado\`) y llegan como si fueran ficheros
//! soltados, por el mismo camino.
//!
//! Los metodos los llama COM en el hilo que registro la ventana (un STA), al
//! bombear sus mensajes: meten eventos en la misma cola que el WndProc.

use std::cell::Cell;
use std::path::PathBuf;

use pindesk_geom::Punto;
use windows::Win32::Foundation::{HWND, POINTL};
use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, IDataObject, TYMED_HGLOBAL};
use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::{
    CF_DIB, CF_HDROP, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE, IDropTarget,
    IDropTarget_Impl, OleInitialize, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::core::w;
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
    registrar(hwnd, false)
}

/// Como [`aceptar_arrastre_de_fuera`], pero **acepta tambien imagenes y
/// textos sin fichero**: llegan escritos en un fichero temporal (`.png`,
/// `.bmp` o `.txt`), como si se hubiera soltado ese fichero.
pub fn aceptar_arrastre_de_fuera_con_todo(hwnd: HWND) -> bool {
    registrar(hwnd, true)
}

fn registrar(hwnd: HWND, con_todo: bool) -> bool {
    if !asegurar_ole() {
        return false;
    }
    let destino: IDropTarget = Destino {
        hwnd,
        con_todo,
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
    /// Si tambien vale una imagen o un texto sin fichero.
    con_todo: bool,
    /// Si lo que entro trae ficheros (o, con `con_todo`, algo que guardar).
    con_ficheros: Cell<bool>,
    /// El ultimo punto avisado: el mismo otra vez no se repite.
    ultimo: Cell<Option<Punto>>,
}

fn formato_de_ficheros() -> FORMATETC {
    formato(CF_HDROP.0)
}

fn formato(cf: u16) -> FORMATETC {
    FORMATETC {
        cfFormat: cf,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

/// Lo que se acepta ademas de los ficheros con `con_todo`, por orden de
/// preferencia, con la extension del fichero que se escribe.
fn otros_formatos() -> [(u16, &'static str); 3] {
    // SAFETY: registrar un nombre de formato no tiene precondiciones; si ya
    // existe devuelve el mismo numero.
    let png = unsafe { RegisterClipboardFormatW(w!("PNG")) } as u16;
    [(png, "png"), (CF_DIB.0, "bmp"), (CF_UNICODETEXT.0, "txt")]
}

fn tiene(datos: &IDataObject, cf: u16) -> bool {
    let f = formato(cf);
    // SAFETY: preguntar no toca nada.
    cf != 0 && unsafe { datos.QueryGetData(&f) }.is_ok()
}

/// Los bytes de un formato en `HGLOBAL`, si lo trae.
fn bytes_de(datos: &IDataObject, cf: u16) -> Option<Vec<u8>> {
    let f = formato(cf);
    // SAFETY: `GetData` con un FORMATETC valido; el medio se libera abajo.
    let mut medio = unsafe { datos.GetData(&f) }.ok()?;
    // SAFETY: con TYMED_HGLOBAL, `hGlobal` es un bloque valido mientras viva
    // el medio; se lee entre `GlobalLock` y `GlobalUnlock` y no mas alla de
    // `GlobalSize`.
    unsafe {
        let h = medio.u.hGlobal;
        let largo = GlobalSize(h);
        let p = GlobalLock(h) as *const u8;
        let v = if p.is_null() || largo == 0 {
            None
        } else {
            Some(std::slice::from_raw_parts(p, largo).to_vec())
        };
        let _ = GlobalUnlock(h);
        ReleaseStgMedium(&mut medio);
        v
    }
}

/// **Un `.bmp` de un `CF_DIB`**: la cabecera de fichero de 14 bytes
/// delante. `None` si no parece un DIB.
pub fn bmp_de_dib(dib: &[u8]) -> Option<Vec<u8>> {
    let u32_en =
        |i: usize| -> Option<u32> { Some(u32::from_le_bytes(dib.get(i..i + 4)?.try_into().ok()?)) };
    let tam_cabecera = u32_en(0)? as usize;
    if !(12..=124).contains(&tam_cabecera) || dib.len() < tam_cabecera {
        return None;
    }
    let (bits, compresion, usados) = if tam_cabecera >= 40 {
        (
            u16::from_le_bytes(dib.get(14..16)?.try_into().ok()?) as u32,
            u32_en(16)?,
            u32_en(32)?,
        )
    } else {
        (
            u16::from_le_bytes(dib.get(10..12)?.try_into().ok()?) as u32,
            0,
            0,
        )
    };
    let colores = if usados > 0 {
        usados as usize
    } else if bits <= 8 {
        1usize << bits
    } else {
        0
    };
    // BI_BITFIELDS (3) con la cabecera de 40: las tres mascaras detras.
    let mascaras = if tam_cabecera == 40 && compresion == 3 {
        12
    } else {
        0
    };
    let entrada = if tam_cabecera == 12 { 3 } else { 4 };
    let desde = 14 + tam_cabecera + mascaras + colores * entrada;
    let total = 14 + dib.len();
    let mut v = Vec::with_capacity(total);
    v.extend_from_slice(b"BM");
    v.extend_from_slice(&(total as u32).to_le_bytes());
    v.extend_from_slice(&[0; 4]);
    v.extend_from_slice(&(desde as u32).to_le_bytes());
    v.extend_from_slice(dib);
    Some(v)
}

/// El texto de un `CF_UNICODETEXT` (UTF-16 hasta el primer cero), en UTF-8.
fn texto_de(bytes: &[u8]) -> String {
    let u: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|c| *c != 0)
        .collect();
    String::from_utf16_lossy(&u)
}

/// **Escribe lo soltado sin fichero** en uno temporal. `None` si no trae
/// nada que valga.
fn escribir_lo_soltado(datos: &IDataObject) -> Option<PathBuf> {
    for (cf, ext) in otros_formatos() {
        if !tiene(datos, cf) {
            continue;
        }
        let Some(bytes) = bytes_de(datos, cf) else {
            continue;
        };
        let contenido = match ext {
            "bmp" => bmp_de_dib(&bytes)?,
            "txt" => {
                let t = texto_de(&bytes);
                if t.trim().is_empty() {
                    continue;
                }
                t.into_bytes()
            }
            _ => bytes,
        };
        let carpeta = std::env::temp_dir().join("PinDesk").join("soltado");
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let ruta = carpeta.join(format!("soltado-{ms}.{ext}"));
        if std::fs::create_dir_all(&carpeta).is_ok() && std::fs::write(&ruta, contenido).is_ok() {
            return Some(ruta);
        }
    }
    None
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
        let si = pdataobj.as_ref().is_some_and(|d| {
            tiene(d, CF_HDROP.0)
                || (self.con_todo && otros_formatos().iter().any(|(cf, _)| tiene(d, *cf)))
        });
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
        let mut rutas = pdataobj.as_ref().map(rutas_de).unwrap_or_default();
        if tenia
            && rutas.is_empty()
            && self.con_todo
            && let Some(r) = pdataobj.as_ref().and_then(escribir_lo_soltado)
        {
            rutas.push(r);
        }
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

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_bmp_de_un_dib_lleva_su_cabecera_y_donde_empiezan_los_pixeles() {
        // Un DIB de 1 x 1 a 24 bits: cabecera de 40 y 4 bytes de pixel.
        let mut dib = vec![0u8; 44];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib[14..16].copy_from_slice(&24u16.to_le_bytes());
        let bmp = bmp_de_dib(&dib).unwrap();
        assert_eq!(&bmp[0..2], b"BM");
        assert_eq!(u32::from_le_bytes(bmp[2..6].try_into().unwrap()), 58);
        assert_eq!(u32::from_le_bytes(bmp[10..14].try_into().unwrap()), 54);
        // A 8 bits lleva su paleta de 256 colores delante.
        dib[14..16].copy_from_slice(&8u16.to_le_bytes());
        let bmp = bmp_de_dib(&dib).unwrap();
        assert_eq!(
            u32::from_le_bytes(bmp[10..14].try_into().unwrap()),
            54 + 1024
        );
        // Caso negativo: lo que no es un DIB.
        assert!(bmp_de_dib(&[1, 2, 3]).is_none());
        assert!(bmp_de_dib(&[0xFF; 64]).is_none());
    }

    #[test]
    fn el_texto_soltado_acaba_en_el_primer_cero() {
        let b: Vec<u8> = "hola\0basura"
            .encode_utf16()
            .flat_map(|c| c.to_le_bytes())
            .collect();
        assert_eq!(texto_de(&b), "hola");
    }
}
