//! **El primer fotograma de un video**, para su miniatura (27-dic-2026): el
//! chat y la ficha ensenan el video y no solo su icono. Con el lector de Media
//! Foundation, que descodifica lo que sepa Windows; lo demas devuelve `None`.

use std::path::Path;

use pindesk_codec::imagen::ImagenRgba;
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFSample, IMFSourceReader, MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_SIZE,
    MF_MT_MAJOR_TYPE, MF_MT_SUBTYPE, MF_MT_VIDEO_ROTATION,
    MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
    MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MFCreateAttributes, MFCreateMediaType,
    MFCreateSourceReaderFromURL, MFMediaType_Video, MFVideoFormat_RGB32,
};
use windows::core::PCWSTR;

use crate::cuadrado::{cambiar_rojo_y_azul, girar};
use crate::mp4::{ComDelHilo, a_utf16, arrancar_media_foundation};

/// Cuantas lecturas sin fotograma se aguantan antes de rendirse.
const INTENTOS: u32 = 60;

/// El primero, derecho y a su tamano, o `None` si no se puede leer.
pub fn primero(ruta: &Path) -> Option<ImagenRgba> {
    let _com = ComDelHilo::nuevo();
    arrancar_media_foundation();
    let url = a_utf16(ruta);
    let flujo = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
    // SAFETY: COM y Media Foundation arrancados en este hilo; `url` termina
    // en cero y vive mas que la llamada; todos los objetos son de aqui.
    let (lector, giro) = unsafe {
        let mut atributos: Option<IMFAttributes> = None;
        MFCreateAttributes(&mut atributos, 1).ok()?;
        let atributos = atributos?;
        atributos
            .SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1)
            .ok()?;
        let lector = MFCreateSourceReaderFromURL(PCWSTR(url.as_ptr()), &atributos).ok()?;
        let giro = lector
            .GetNativeMediaType(flujo, 0)
            .and_then(|t| t.GetUINT32(&MF_MT_VIDEO_ROTATION))
            .unwrap_or(0);
        let quiere = MFCreateMediaType().ok()?;
        quiere.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video).ok()?;
        quiere.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32).ok()?;
        lector.SetCurrentMediaType(flujo, None, &quiere).ok()?;
        (lector, giro)
    };
    let muestra = leer(&lector, flujo)?;
    // SAFETY: el lector sigue vivo; son consultas de su tipo de salida.
    let (tam, paso) = unsafe {
        let tipo = lector.GetCurrentMediaType(flujo).ok()?;
        let tam = tipo.GetUINT64(&MF_MT_FRAME_SIZE).ok()?;
        (tam, tipo.GetUINT32(&MF_MT_DEFAULT_STRIDE).ok())
    };
    let (ancho, alto) = ((tam >> 32) as u32, tam as u32);
    let bytes = copiar(&muestra)?;
    let mut pixeles = filas(&bytes, ancho, alto, paso.map(|p| p as i32))?;
    cambiar_rojo_y_azul(&mut pixeles);
    for p in pixeles.chunks_exact_mut(4) {
        p[3] = 255;
    }
    let (pixeles, ancho, alto) = girar(pixeles, ancho, alto, giro);
    Some(ImagenRgba {
        ancho,
        alto,
        pixeles,
    })
}

fn leer(lector: &IMFSourceReader, flujo: u32) -> Option<IMFSample> {
    for _ in 0..INTENTOS {
        let (mut marcas, mut muestra) = (0u32, None);
        // SAFETY: punteros a locales; el lector esta vivo y en modo sincrono.
        unsafe { lector.ReadSample(flujo, 0, None, Some(&mut marcas), None, Some(&mut muestra)) }
            .ok()?;
        if muestra.is_some() {
            return muestra;
        }
        let acabo = MF_SOURCE_READERF_ENDOFSTREAM.0 | MF_SOURCE_READERF_ERROR.0;
        if marcas & acabo as u32 != 0 {
            return None;
        }
    }
    None
}

fn copiar(muestra: &IMFSample) -> Option<Vec<u8>> {
    // SAFETY: la muestra esta viva; `Lock` da un puntero a `largo` bytes que
    // vale hasta el `Unlock`, y en medio solo se copia.
    unsafe {
        let bufer = muestra.ConvertToContiguousBuffer().ok()?;
        let (mut datos, mut largo) = (std::ptr::null_mut::<u8>(), 0u32);
        bufer.Lock(&mut datos, None, Some(&mut largo)).ok()?;
        let v =
            (!datos.is_null()).then(|| std::slice::from_raw_parts(datos, largo as usize).to_vec());
        let _ = bufer.Unlock();
        v
    }
}

/// Las filas de arriba abajo y sin relleno. `paso`: lo que mide cada fila en
/// memoria; negativo, van de abajo arriba.
fn filas(bytes: &[u8], ancho: u32, alto: u32, paso: Option<i32>) -> Option<Vec<u8>> {
    let fila = ancho as usize * 4;
    let (h, paso) = (alto as usize, paso.unwrap_or(fila as i32));
    let largo = paso.unsigned_abs() as usize;
    if fila == 0 || h == 0 || largo < fila || bytes.len() < largo * (h - 1) + fila {
        return None;
    }
    let mut v = Vec::with_capacity(fila * h);
    for y in 0..h {
        let en = if paso < 0 { h - 1 - y } else { y } * largo;
        v.extend_from_slice(&bytes[en..en + fila]);
    }
    Some(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_filas_salen_de_arriba_abajo_y_sin_relleno() {
        // Dos filas de un pixel, con cuatro bytes de relleno.
        let v = [1, 1, 1, 1, 0, 0, 0, 0, 2, 2, 2, 2, 0, 0, 0, 0];
        assert_eq!(filas(&v, 1, 2, Some(8)), Some(vec![1, 1, 1, 1, 2, 2, 2, 2]));
        assert_eq!(
            filas(&v, 1, 2, Some(-8)),
            Some(vec![2, 2, 2, 2, 1, 1, 1, 1])
        );
        assert_eq!(filas(&v[..6], 1, 2, Some(8)), None);
        assert_eq!(filas(&v, 1, 2, Some(2)), None);
    }

    #[test]
    #[ignore = "necesita Media Foundation con H.264"]
    fn el_primer_fotograma_de_un_video_hecho_aqui_es_el_suyo() {
        let ruta = std::env::temp_dir().join("pindesk-primer-fotograma.mp4");
        let rojo = ImagenRgba {
            ancho: 160,
            alto: 120,
            pixeles: [250, 10, 10, 255].repeat(160 * 120),
        };
        crate::codificar_mp4(&vec![rojo; 6], crate::OpcionesMp4::default(), &ruta).unwrap();
        let i = primero(&ruta).unwrap();
        assert_eq!((i.ancho, i.alto), (160, 120));
        assert!(
            i.pixeles[0] > 200 && i.pixeles[2] < 60,
            "{:?}",
            &i.pixeles[..4]
        );
        let dura = crate::duracion::de_mp4(&mut std::fs::File::open(&ruta).unwrap());
        assert!((150..=260).contains(&dura.unwrap()), "{dura:?}");
        let _ = std::fs::remove_file(&ruta);
    }
}
