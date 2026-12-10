//! **La ultima via: GDI** (`BitBlt` de la pantalla), para cuando la
//! Duplicacion de Escritorio no da fotograma y Windows.Graphics.Capture
//! tampoco contesta a tiempo (15-nov-2026, «al tomar captura la app solo se
//! para»).
//!
//! Es la via de siempre de las herramientas de captura: lenta (decenas de
//! milisegundos en 4K, la imagen pasa por la CPU) pero sin esperas: BitBlt
//! copia lo que el compositor tiene ahora y vuelve. Lo protegido sale en
//! negro, como en las otras dos. El resultado sube a una textura del mismo
//! dispositivo para que el resto del camino (recortar, componer, bajar) sea
//! el de siempre.

use pindesk_geom::Rect;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_SUBRESOURCE_DATA,
    D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC, CreateDIBSection,
    DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, HGDIOBJ, ReleaseDC, SRCCOPY,
    SelectObject,
};

use crate::dispositivo::{Dispositivo, ErrorCaptura};
use crate::instantanea::Instantanea;

/// Lo mas grande que se copia por GDI: 16K x 16K. Mas que eso no es una
/// pantalla de verdad sino un monitor mal enumerado, y reservar sus bytes
/// podria tumbar el proceso.
const LADO_MAXIMO: u32 = 16_384;

/// **La pantalla de `area` (escritorio virtual, pixeles fisicos) por GDI.**
pub fn capturar_gdi(dispositivo: &Dispositivo, area: Rect) -> Result<Instantanea, ErrorCaptura> {
    if area.ancho == 0 || area.alto == 0 || area.ancho > LADO_MAXIMO || area.alto > LADO_MAXIMO {
        return Err(ErrorCaptura::RegionFuera {
            region: area,
            disponible: Rect {
                x: 0,
                y: 0,
                ancho: LADO_MAXIMO,
                alto: LADO_MAXIMO,
            },
        });
    }
    let (ancho, alto) = (area.ancho as i32, area.alto as i32);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: ancho,
            // Negativo: filas de arriba abajo, como la textura.
            biHeight: -alto,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: DCs y mapa de bits creados y soltados aqui mismo, en orden
    // inverso; `bits` apunta a la memoria del DIB, que vive hasta el
    // DeleteObject del final, y solo se lee antes.
    unsafe {
        let pantalla = GetDC(None);
        if pantalla.is_invalid() {
            return Err(ErrorCaptura::SinFotograma);
        }
        let memoria = CreateCompatibleDC(Some(pantalla));
        if memoria.is_invalid() {
            ReleaseDC(None, pantalla);
            return Err(ErrorCaptura::SinFotograma);
        }
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let dib = match CreateDIBSection(Some(memoria), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(d) if !bits.is_null() => d,
            Ok(d) => {
                let _ = DeleteObject(HGDIOBJ(d.0));
                let _ = DeleteDC(memoria);
                ReleaseDC(None, pantalla);
                return Err(ErrorCaptura::SinFotograma);
            }
            Err(e) => {
                let _ = DeleteDC(memoria);
                ReleaseDC(None, pantalla);
                return Err(e.into());
            }
        };
        let antes = SelectObject(memoria, HGDIOBJ(dib.0));
        // CAPTUREBLT: las ventanas en capas (los pines, las barras) tambien
        // salen, como en las otras vias.
        let copiado = BitBlt(
            memoria,
            0,
            0,
            ancho,
            alto,
            Some(pantalla),
            area.x,
            area.y,
            SRCCOPY | CAPTUREBLT,
        );
        let _ = GdiFlush();
        let resultado = copiado.map_err(ErrorCaptura::from).and_then(|()| {
            let n = area.ancho as usize * area.alto as usize * 4;
            let pixeles = std::slice::from_raw_parts_mut(bits as *mut u8, n);
            // GDI deja el alfa a cero: la textura lo quiere opaco.
            opacar(pixeles);
            subir(dispositivo, area, pixeles)
        });
        SelectObject(memoria, antes);
        let _ = DeleteObject(HGDIOBJ(dib.0));
        let _ = DeleteDC(memoria);
        ReleaseDC(None, pantalla);
        resultado
    }
}

/// Pone el alfa de cada pixel BGRA a 255.
fn opacar(pixeles: &mut [u8]) {
    for p in pixeles.chunks_exact_mut(4) {
        p[3] = 255;
    }
}

/// Sube los pixeles BGRA a una textura del dispositivo, del formato de las
/// otras vias.
fn subir(
    dispositivo: &Dispositivo,
    area: Rect,
    pixeles: &[u8],
) -> Result<Instantanea, ErrorCaptura> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: area.ancho,
        Height: area.alto,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC {
            Count: 1,
            Quality: 0,
        },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let datos = D3D11_SUBRESOURCE_DATA {
        pSysMem: pixeles.as_ptr() as *const _,
        SysMemPitch: area.ancho * 4,
        SysMemSlicePitch: 0,
    };
    let mut textura = None;
    // SAFETY: `desc` completa; `datos` apunta a `ancho * alto * 4` bytes
    // vivos durante la llamada (CreateTexture2D los copia).
    unsafe {
        dispositivo
            .d3d()
            .CreateTexture2D(&desc, Some(&datos), Some(&mut textura))?
    };
    let textura = textura.ok_or(ErrorCaptura::SinFotograma)?;
    Ok(Instantanea::desde_partes(textura, area))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn opacar_pone_el_alfa_y_no_toca_el_color() {
        let mut p = vec![1, 2, 3, 0, 4, 5, 6, 7];
        opacar(&mut p);
        assert_eq!(p, vec![1, 2, 3, 255, 4, 5, 6, 255]);
    }

    #[test]
    fn caso_negativo_un_area_vacia_o_enorme_no_se_copia() {
        let d = match Dispositivo::nuevo() {
            Ok(d) => d,
            // Sin GPU ni WARP (un runner raro): lo de abajo no se puede
            // probar, y no es lo que mira este test.
            Err(_) => return,
        };
        let vacia = Rect {
            x: 0,
            y: 0,
            ancho: 0,
            alto: 10,
        };
        assert!(capturar_gdi(&d, vacia).is_err());
        let enorme = Rect {
            x: 0,
            y: 0,
            ancho: LADO_MAXIMO + 1,
            alto: 10,
        };
        assert!(capturar_gdi(&d, enorme).is_err());
    }

    #[test]
    #[ignore = "necesita sesion de escritorio; ejecutar con --ignored"]
    fn gdi_entrega_el_monitor_principal_entero() {
        let d = Dispositivo::nuevo().unwrap();
        let m = crate::monitores::enumerar_monitores().unwrap();
        let p = *m.principal().unwrap();
        let inst = capturar_gdi(&d, p.area).expect("captura por GDI");
        assert_eq!(inst.area(), p.area);
    }
}
