//! **Corridas de glifos en color**: lo que hace `ENABLE_COLOR_FONT` en
//! `DrawTextLayout`, para quien pinta glifo a glifo con `DrawGlyphRun` (las
//! paginas de Office, que pintan con los avances con que se maqueto).
//!
//! `DrawGlyphRun` no tiene esa opcion: pinta cada glifo con el pincel, y un
//! emoji de Segoe UI Emoji sale como su silueta. Aqui, si la cara es de
//! color, DirectWrite traduce la corrida a sus capas
//! (`TranslateColorGlyphRun`) y cada una se pinta como dice: las de contorno
//! (COLR) con el color de su paleta, o con el pincel del texto si la letra la
//! deja «del color del texto»; las de mapa (PNG, JPEG, TIFF) y las SVG con
//! `ID2D1DeviceContext4` si lo hay. Una cara sin color va por el
//! `DrawGlyphRun` de siempre: nada cambia para el texto normal.

use std::cell::OnceCell;

use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_COLOR_BITMAP_GLYPH_SNAP_OPTION_DEFAULT, ID2D1DeviceContext, ID2D1DeviceContext4,
    ID2D1SolidColorBrush, ID2D1SvgGlyphStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_COLOR_F, DWRITE_FACTORY_TYPE_SHARED, DWRITE_GLYPH_IMAGE_FORMATS,
    DWRITE_GLYPH_IMAGE_FORMATS_CFF, DWRITE_GLYPH_IMAGE_FORMATS_COLR,
    DWRITE_GLYPH_IMAGE_FORMATS_JPEG, DWRITE_GLYPH_IMAGE_FORMATS_PNG,
    DWRITE_GLYPH_IMAGE_FORMATS_PREMULTIPLIED_B8G8R8A8, DWRITE_GLYPH_IMAGE_FORMATS_SVG,
    DWRITE_GLYPH_IMAGE_FORMATS_TIFF, DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE, DWRITE_GLYPH_RUN,
    DWRITE_MEASURING_MODE, DWriteCreateFactory, IDWriteFactory2, IDWriteFactory4, IDWriteFontFace2,
};
use windows::core::Interface;
use windows_numerics::Vector2;

/// El indice de paleta de una capa que va «del color del texto».
const COLOR_DEL_TEXTO: u16 = 0xFFFF;

/// Las fabricas de DirectWrite que traducen corridas de color: la 4 (todos
/// los formatos, Windows 10 1607 en adelante) y, si no, la 2 (solo COLR,
/// Windows 8.1). La fabrica compartida es una por proceso.
struct Fabricas {
    f4: Option<IDWriteFactory4>,
    f2: Option<IDWriteFactory2>,
}

thread_local! {
    static FABRICAS: OnceCell<Fabricas> = const { OnceCell::new() };
}

fn con_fabricas<R>(f: impl FnOnce(&Fabricas) -> R) -> R {
    FABRICAS.with(|c| {
        f(c.get_or_init(|| {
            // SAFETY: crear la fabrica compartida no toma punteros del
            // llamante.
            let f2: Option<IDWriteFactory2> =
                unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }.ok();
            Fabricas {
                f4: f2.as_ref().and_then(|f| f.cast().ok()),
                f2,
            }
        }))
    })
}

/// Los formatos que se saben pintar con `ID2D1DeviceContext4`.
fn formatos_pintables() -> DWRITE_GLYPH_IMAGE_FORMATS {
    DWRITE_GLYPH_IMAGE_FORMATS(
        DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE.0
            | DWRITE_GLYPH_IMAGE_FORMATS_CFF.0
            | DWRITE_GLYPH_IMAGE_FORMATS_COLR.0
            | DWRITE_GLYPH_IMAGE_FORMATS_SVG.0
            | DWRITE_GLYPH_IMAGE_FORMATS_PNG.0
            | DWRITE_GLYPH_IMAGE_FORMATS_JPEG.0
            | DWRITE_GLYPH_IMAGE_FORMATS_TIFF.0
            | DWRITE_GLYPH_IMAGE_FORMATS_PREMULTIPLIED_B8G8R8A8.0,
    )
}

/// Como se pinta una capa, por su formato.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Capa {
    /// Contorno (TrueType, CFF, COLR): `DrawGlyphRun` con un pincel.
    Contorno,
    /// Mapa de bits: `DrawColorBitmapGlyphRun`.
    Mapa,
    /// SVG: `DrawSvgGlyphRun`.
    Svg,
}

fn capa_de(formato: DWRITE_GLYPH_IMAGE_FORMATS) -> Capa {
    let f = formato.0;
    if f & DWRITE_GLYPH_IMAGE_FORMATS_SVG.0 != 0 {
        Capa::Svg
    } else if f
        & (DWRITE_GLYPH_IMAGE_FORMATS_PNG.0
            | DWRITE_GLYPH_IMAGE_FORMATS_JPEG.0
            | DWRITE_GLYPH_IMAGE_FORMATS_TIFF.0
            | DWRITE_GLYPH_IMAGE_FORMATS_PREMULTIPLIED_B8G8R8A8.0)
        != 0
    {
        Capa::Mapa
    } else {
        Capa::Contorno
    }
}

/// El color de una capa de la paleta con la transparencia del texto: un
/// texto que se desvanece desvanece tambien sus emojis.
fn color_de_capa(capa: DWRITE_COLOR_F, alfa_del_texto: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: capa.r,
        g: capa.g,
        b: capa.b,
        a: capa.a * alfa_del_texto.clamp(0.0, 1.0),
    }
}

/// **Pinta una corrida de glifos**, en color si su cara lo es. Mismo
/// contrato que `DrawGlyphRun` sin descripcion: dentro del fotograma, con la
/// corrida y sus arrays vivos durante la llamada.
pub(crate) fn dibujar_corrida(
    c: &ID2D1DeviceContext,
    origen: Vector2,
    corrida: &DWRITE_GLYPH_RUN,
    pincel: &ID2D1SolidColorBrush,
    medida: DWRITE_MEASURING_MODE,
) {
    let de_color = corrida
        .fontFace
        .as_ref()
        .and_then(|f| f.cast::<IDWriteFontFace2>().ok())
        // SAFETY: consulta de una marca de la cara, viva.
        .is_some_and(|f| unsafe { f.IsColorFont() }.as_bool());
    if de_color && en_capas(c, origen, corrida, pincel, medida) {
        return;
    }
    // SAFETY: lo garantiza quien llama (ver arriba).
    unsafe { c.DrawGlyphRun(origen, corrida, None, pincel, medida) };
}

/// Pinta la corrida capa a capa; `false` si DirectWrite no la tradujo (no
/// tiene glifos de color, o no hay fabrica que sepa): entonces va entera
/// con el pincel.
fn en_capas(
    c: &ID2D1DeviceContext,
    origen: Vector2,
    corrida: &DWRITE_GLYPH_RUN,
    pincel: &ID2D1SolidColorBrush,
    medida: DWRITE_MEASURING_MODE,
) -> bool {
    let c4: Option<ID2D1DeviceContext4> = c.cast().ok();
    // SAFETY: el pincel vive; leer su color no toma punteros.
    let alfa = unsafe { pincel.GetColor().a * pincel.GetOpacity() };
    // Un pincel para las capas de la paleta, hecho al primero que se pida y
    // cambiado de color en las demas.
    let mut de_paleta: Option<ID2D1SolidColorBrush> = None;
    let mut pintar_contorno =
        |g: &DWRITE_GLYPH_RUN, o: Vector2, color: DWRITE_COLOR_F, indice: u16| {
            let p = if indice == COLOR_DEL_TEXTO {
                Some(pincel.clone())
            } else {
                let color = color_de_capa(color, alfa);
                match &de_paleta {
                    Some(p) => {
                        // SAFETY: pincel vivo, color local.
                        unsafe { p.SetColor(&color) };
                        Some(p.clone())
                    }
                    None => {
                        // SAFETY: dentro del fotograma; el color es local.
                        de_paleta = unsafe { c.CreateSolidColorBrush(&color, None) }.ok();
                        de_paleta.clone()
                    }
                }
            };
            if let Some(p) = p {
                // SAFETY: la capa la da el enumerador, vivo durante la llamada.
                unsafe { c.DrawGlyphRun(o, g, None, &p, medida) };
            }
        };
    con_fabricas(|f| {
        if let (Some(f4), Some(c4)) = (&f.f4, &c4) {
            // SAFETY: la corrida vive durante la llamada; sin descripcion ni
            // transformada; el enumerador es nuestro.
            let Ok(capas) = (unsafe {
                f4.TranslateColorGlyphRun(
                    origen,
                    corrida,
                    None,
                    formatos_pintables(),
                    medida,
                    None,
                    0,
                )
            }) else {
                return false;
            };
            // SAFETY: se recorre el enumerador vivo; cada capa vale hasta el
            // siguiente `MoveNext`, y se pinta antes.
            unsafe {
                while capas.MoveNext().is_ok_and(|b| b.as_bool()) {
                    let Ok(capa) = capas.GetCurrentRun() else {
                        break;
                    };
                    let Some(capa) = capa.as_ref() else {
                        break;
                    };
                    let base = &capa.Base;
                    let o = Vector2 {
                        X: base.baselineOriginX,
                        Y: base.baselineOriginY,
                    };
                    match capa_de(capa.glyphImageFormat) {
                        Capa::Contorno => {
                            pintar_contorno(&base.glyphRun, o, base.runColor, base.paletteIndex)
                        }
                        Capa::Mapa => c4.DrawColorBitmapGlyphRun(
                            capa.glyphImageFormat,
                            o,
                            &base.glyphRun,
                            capa.measuringMode,
                            D2D1_COLOR_BITMAP_GLYPH_SNAP_OPTION_DEFAULT,
                        ),
                        Capa::Svg => c4.DrawSvgGlyphRun(
                            o,
                            &base.glyphRun,
                            pincel,
                            None::<&ID2D1SvgGlyphStyle>,
                            0,
                            capa.measuringMode,
                        ),
                    }
                }
            }
            return true;
        }
        let Some(f2) = &f.f2 else {
            return false;
        };
        // SAFETY: como arriba, con la fabrica de Windows 8.1 (solo COLR).
        let Ok(capas) = (unsafe {
            f2.TranslateColorGlyphRun(origen.X, origen.Y, corrida, None, medida, None, 0)
        }) else {
            return false;
        };
        // SAFETY: como arriba.
        unsafe {
            while capas.MoveNext().is_ok_and(|b| b.as_bool()) {
                let Ok(capa) = capas.GetCurrentRun() else {
                    break;
                };
                let Some(capa) = capa.as_ref() else {
                    break;
                };
                pintar_contorno(
                    &capa.glyphRun,
                    Vector2 {
                        X: capa.baselineOriginX,
                        Y: capa.baselineOriginY,
                    },
                    capa.runColor,
                    capa.paletteIndex,
                );
            }
        }
        true
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_formato_de_capa_se_pinta_a_su_manera() {
        assert_eq!(capa_de(DWRITE_GLYPH_IMAGE_FORMATS_COLR), Capa::Contorno);
        assert_eq!(capa_de(DWRITE_GLYPH_IMAGE_FORMATS_TRUETYPE), Capa::Contorno);
        assert_eq!(capa_de(DWRITE_GLYPH_IMAGE_FORMATS_CFF), Capa::Contorno);
        assert_eq!(capa_de(DWRITE_GLYPH_IMAGE_FORMATS_PNG), Capa::Mapa);
        assert_eq!(
            capa_de(DWRITE_GLYPH_IMAGE_FORMATS_PREMULTIPLIED_B8G8R8A8),
            Capa::Mapa
        );
        assert_eq!(capa_de(DWRITE_GLYPH_IMAGE_FORMATS_SVG), Capa::Svg);
        // Caso negativo: nada pedido no es un mapa ni un SVG.
        assert_eq!(
            capa_de(windows::Win32::Graphics::DirectWrite::DWRITE_GLYPH_IMAGE_FORMATS_NONE),
            Capa::Contorno
        );
    }

    #[test]
    fn la_capa_de_paleta_toma_la_transparencia_del_texto() {
        let rojo = DWRITE_COLOR_F {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0,
        };
        let c = color_de_capa(rojo, 0.5);
        assert_eq!((c.r, c.g, c.b, c.a), (1.0, 0.0, 0.0, 0.5));
        // Caso negativo: un texto opaco no cambia la capa, y un alfa fuera
        // de rango no la vuelve mas que opaca.
        assert_eq!(color_de_capa(rojo, 1.0).a, 1.0);
        assert_eq!(color_de_capa(rojo, 3.0).a, 1.0);
    }
}
