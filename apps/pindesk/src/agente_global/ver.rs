//! **Ver lo que el usuario tiene delante** (Android `d7efdc36`, «ver los
//! visores»: `ver_pantalla` y `VerLaPantalla`).
//!
//! En Android la captura era de la pantalla de la app y salia negra en los
//! visores de OpenGL (el plano, el 3D): se arreglo copiando cada superficie
//! aparte. **En el PC** la captura es la del escritorio (Desktop
//! Duplication), que ya trae lo que pinta cada visor (PDF, plano DWG, 3D,
//! hoja de calculo, lienzo) tal como se ve: no sale negra. Lo que hace falta
//! es **saber que ventana es**: la de delante que no es la pildora
//! (`pindesk_shell::ventanas_visibles`, que deja fuera las de herramientas
//! como ella), recortada a su marco. La pildora ademas se excluye de las
//! capturas (`WDA_EXCLUDEFROMCAPTURE`), asi que nunca se tapa a si misma.
//!
//! - **Solo si se pide** ([`pide_ver`]): «¿qué ves?», «mira esto», «este
//!   plano», «lo que tengo en pantalla»… Nada se fotografia sin pedirlo.
//! - **Con un modelo que ve** (Claude, y DeepSeek V4.1 Flash desde Android
//!   `0ed8ffc8`), la foto va con el pedido como una imagen mas, **a la
//!   medida del modelo** (Android `f581008e`, [`mirar_con_precision`]: lo que
//!   aprovecha cada uno, `pindesk_agente::vista_precisa::Presupuesto`), con
//!   donde caen las hojas si es un lector (`lector_pdf::encajes`) y la foto
//!   entera guardada para acercar de la pantalla ([`de_cerca`]).
//! - **Sin vision** (DeepSeek si su API rechazo las imagenes,
//!   `pindesk_ia::nube::vision`): lo que se lee de ella con el OCR del PC
//!   (`pindesk_ocr`), en texto, con el titulo de la ventana.
//! - **La de hace un momento vale** ([`mirar`]): mirar dos veces seguidas la
//!   misma ventana (su titulo y su marco) en 1,5 s no vuelve a capturar;
//!   cualquier herramienta del turno la olvida ([`olvidar`]).

use std::sync::OnceLock;
use std::time::Instant;

use anyhow::{Context, Result};
use pindesk_geom::Rect;
use pindesk_ia::captura_reciente::{self, CapturaReciente};

/// Lo mas que se le da al OCR del texto de una ventana.
const LETRAS_DEL_OCR: usize = 6_000;

/// Minusculas sin tildes, para mirar palabras.
fn llano(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            otro => otro,
        })
        .collect()
}

/// Lo que, dicho, pide mirar la pantalla (frases enteras, en minusculas sin
/// tildes, con los bordes de palabra).
const FRASES: &[&str] = &[
    "que ves",
    "que se ve",
    "que hay en la pantalla",
    "que hay en pantalla",
    "que tengo en pantalla",
    "que tengo delante",
    "que tengo abierto",
    "lo que tengo abierto",
    "lo que tengo en pantalla",
    "lo que tengo delante",
    "lo que ves",
    "lo que se ve",
    "en la pantalla",
    "en pantalla",
    "mi pantalla",
    "la pantalla",
    "mira esto",
    "mira esta",
    "mira este",
    "mira la",
    "mira el",
    "mira lo",
    "miralo",
    "mirala",
    "fijate",
    "este plano",
    "esta lamina",
    "este documento",
    "este pdf",
    "este modelo",
    "este dibujo",
    "este lienzo",
    "esta hoja",
    "esta tabla",
    "esta imagen",
    "esta foto",
    "esta ventana",
    "esta pagina",
    "aqui delante",
    "what do you see",
    "what's on my screen",
    "whats on my screen",
    "on my screen",
    "on screen",
    "the screen",
    "look at this",
    "look at the",
    "this drawing",
    "this plan",
    "this document",
    "this pdf",
    "this model",
    "this sheet",
    "this page",
    "this window",
];

/// **Si el pedido pide mirar lo que hay delante.**
pub fn pide_ver(pedido: &str) -> bool {
    let t = format!(" {} ", llano(pedido));
    let t: String = t
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '\'' {
                c
            } else {
                ' '
            }
        })
        .collect();
    let t = format!(" {} ", t.split_whitespace().collect::<Vec<_>>().join(" "));
    FRASES.iter().any(|f| t.contains(&format!(" {f} ")))
}

/// Lo que se ve, ya hecho: la foto entera (para el OCR) y como se llama la
/// ventana.
pub struct Vista {
    pub titulo: String,
    pub imagen: pindesk_codec::ImagenRgba,
    /// Lo fotografiado, en pixeles de la pantalla (la ventana dentro de su
    /// monitor).
    pub zona: Rect,
}

/// **Lo mirado, listo para el modelo**: la foto ligera o, sin vision, el
/// texto leido (ya como nota).
#[derive(Debug, Clone, PartialEq)]
pub enum Mirada {
    Foto {
        jpeg: Vec<u8>,
        ancho: u32,
        alto: u32,
        titulo: String,
    },
    Texto(String),
}

/// La ultima mirada: la ventana (titulo y marco) y si el modelo veia.
static RECIENTE: CapturaReciente<(String, Rect, bool), Mirada> = CapturaReciente::nueva();

fn reloj_ms() -> u64 {
    static ORIGEN: OnceLock<Instant> = OnceLock::new();
    ORIGEN.get_or_init(Instant::now).elapsed().as_millis() as u64
}

/// Algo cambio (una herramienta del turno): la proxima vez se mira de nuevo.
pub fn olvidar() {
    RECIENTE.olvidar();
}

/// **La ventana de delante** (la primera visible que no es de
/// herramientas: la pildora no cuenta).
fn ventana_de_delante() -> Option<(Rect, String)> {
    pindesk_shell::ventanas_visibles::ventanas_visibles()
        .into_iter()
        .next()
        .map(|v| (v.rect, v.titulo))
}

/// El titulo de la ventana de delante.
pub fn titulo_de_delante() -> Option<String> {
    ventana_de_delante().map(|(_, t)| t)
}

/// **Que ventana tiene delante**, dicho al modelo en cada pedido (Android
/// `4ce6cbcb`: lo que se ve va en cada vuelta): asi «este plano» o «esto»
/// tienen nombre y puede anotarlo o buscar en el por su titulo.
pub fn nota_de_delante() -> Option<String> {
    let (_, titulo) = ventana_de_delante()?;
    let t = titulo.trim();
    (!t.is_empty()).then(|| {
        format!(
            "\n\n(Delante tiene la ventana «{t}»: si dice «esto», «este plano» o «este documento», es esa; para anotarla, dibujar en su capa o buscar en ella, nombra el archivo por ese titulo.)"
        )
    })
}

/// **Fotografia la ventana de delante**, recortada a su monitor.
pub fn fotografiar() -> Result<Vista> {
    let (rect, titulo) = ventana_de_delante().context("no hay ninguna ventana delante")?;
    fotografiar_en(rect, titulo)
}

/// **Mira la ventana de delante** para un modelo que ve (`ve`: la foto
/// ligera) o que no (el texto que se lee). La de hace un momento, si es de
/// la misma ventana, vale.
pub fn mirar(ve: bool) -> Result<Mirada> {
    let (rect, titulo) = ventana_de_delante().context("no hay ninguna ventana delante")?;
    let clave = (titulo.clone(), rect, ve);
    if let Some(m) = RECIENTE.tomar(&clave, reloj_ms()) {
        tracing::debug!("agente: la captura de hace un momento vale");
        return Ok(m);
    }
    let t0 = Instant::now();
    let v = fotografiar_en(rect, titulo)?;
    let captura_ms = t0.elapsed().as_millis();
    let m = if ve {
        let (jpeg, ancho, alto) = ligera(v.imagen)?;
        tracing::debug!(
            captura_ms,
            jpeg_ms = t0.elapsed().as_millis() - captura_ms,
            kb = jpeg.len() / 1024,
            ancho,
            alto,
            "agente: captura"
        );
        Mirada::Foto {
            jpeg,
            ancho,
            alto,
            titulo: v.titulo,
        }
    } else {
        let lineas = pindesk_ocr::reconocer(v.imagen.ancho, v.imagen.alto, &v.imagen.pixeles)
            .unwrap_or_default();
        Mirada::Texto(nota_sin_vision(
            &v.titulo,
            lineas.iter().map(|l| l.texto.as_str()),
        ))
    };
    RECIENTE.guardar(clave, reloj_ms(), m.clone());
    Ok(m)
}

/// **La foto ligera**: reducida a [`captura_reciente::LADO`] de lado mayor
/// (nunca se agranda) y en JPEG a [`captura_reciente::CALIDAD`]. El JPEG y
/// sus medidas.
pub fn ligera(imagen: pindesk_codec::ImagenRgba) -> Result<(Vec<u8>, u32, u32)> {
    let (ancho, alto, _) =
        captura_reciente::medidas(imagen.ancho, imagen.alto, captura_reciente::LADO);
    let reducida = if (ancho, alto) == (imagen.ancho, imagen.alto) {
        imagen
    } else {
        pindesk_codec::imagen::redimensionar(imagen, ancho, alto).context("sin reducir")?
    };
    let jpeg = pindesk_codec::imagen::codificar_jpg(&reducida, captura_reciente::CALIDAD)
        .context("sin JPEG")?;
    Ok((jpeg, reducida.ancho, reducida.alto))
}

fn fotografiar_en(rect: Rect, titulo: String) -> Result<Vista> {
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let centro = pindesk_geom::Punto {
        x: rect.x + rect.ancho as i32 / 2,
        y: rect.y + rect.alto as i32 / 2,
    };
    let m = monitores
        .monitor_en(centro)
        .or_else(|| monitores.principal())
        .context("sin monitor")?;
    let zona = rect
        .interseccion(m.area)
        .context("la ventana no esta en ningun monitor")?;
    pindesk_sistema::informe_de_fallo::paso(format!("agente: foto del monitor {}", m.id));
    let d = pindesk_capture::Dispositivo::nuevo().context("sin dispositivo de captura")?;
    // Con tope y, si WGC no contesta, por GDI: el agente no se queda
    // esperando a una captura que no llega.
    let foto = pindesk_capture::capturar_monitor_seguro(
        &d,
        m.id,
        m.area,
        pindesk_ui::vigia_captura::TOPE_WGC,
    )
    .context("sin captura")?;
    let recorte = foto.recortar(&d, zona).context("sin recorte")?;
    let imagen = pindesk_capture::a_imagen(&d, &recorte).context("sin imagen")?;
    Ok(Vista {
        titulo,
        imagen,
        zona,
    })
}

/// La foto entera de lo ultimo mirado con precision (para acercar de la
/// pantalla a su resolucion de verdad) y su clave.
static ENTERA: std::sync::Mutex<Option<(u64, pindesk_codec::ImagenRgba)>> =
    std::sync::Mutex::new(None);
static CLAVES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// **Mira la ventana de delante para mirar con precision** (Android
/// `f581008e`): la foto reducida a lo que aprovecha el modelo (`p`), donde
/// caen las hojas si es un lector y la foto entera guardada con su clave.
pub fn mirar_con_precision(
    p: pindesk_agente::vista_precisa::Presupuesto,
) -> Result<pindesk_agente::Mirada> {
    let (rect, titulo) = ventana_de_delante().context("no hay ninguna ventana delante")?;
    let v = fotografiar_en(rect, titulo)?;
    let encajes = crate::lector_pdf::encajes::del_rectangulo(v.zona)
        .map(|d| crate::lector_pdf::encajes::encajes(&d, v.zona))
        .unwrap_or_default();
    let (ancho, alto, _) = pindesk_agente::vista_precisa::medidas(v.imagen.ancho, v.imagen.alto, p);
    let ventana = (v.imagen.ancho, v.imagen.alto);
    let reducida = if (ancho, alto) == ventana {
        v.imagen.clone()
    } else {
        pindesk_codec::imagen::redimensionar(v.imagen.clone(), ancho, alto)
            .context("sin reducir")?
    };
    let clave = CLAVES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if let Ok(mut g) = ENTERA.lock() {
        *g = Some((clave, v.imagen));
    }
    tracing::debug!(
        ancho,
        alto,
        encajes = encajes.len(),
        modelo = p.nombre,
        "agente: captura precisa"
    );
    Ok(pindesk_agente::Mirada {
        rgba: reducida.pixeles,
        ancho: reducida.ancho,
        alto: reducida.alto,
        ventana,
        titulo: v.titulo,
        encajes,
        clave,
    })
}

/// La calidad del JPEG de lo mirado con precision (mas que la ligera: es
/// para leer lo pequeño).
pub const CALIDAD_PRECISA: u8 = 80;

/// **Un trozo de la foto entera** de la captura `clave` (en sus pixeles,
/// que son los de la ventana), a `ancho` × `alto`, en JPEG. Devuelve
/// tambien la caja de verdad (a pixeles enteros).
pub fn de_cerca(
    clave: u64,
    zona: pindesk_agente::vista_precisa::Caja,
    ancho: u32,
    alto: u32,
) -> Result<(Vec<u8>, u32, u32, pindesk_agente::vista_precisa::Caja), String> {
    let g = ENTERA.lock().map_err(|_| "sin la captura")?;
    let (c, img) = g
        .as_ref()
        .ok_or("no hay ninguna captura: mira antes con ver_pantalla")?;
    if *c != clave {
        return Err("esa captura ya no está: vuelve a mirar con ver_pantalla".into());
    }
    let (w, h) = (img.ancho as f64, img.alto as f64);
    let x0 = zona.x0.floor().clamp(0.0, w - 1.0) as u32;
    let y0 = zona.y0.floor().clamp(0.0, h - 1.0) as u32;
    let x1 = (zona.x1.ceil().clamp(x0 as f64 + 1.0, w)) as u32;
    let y1 = (zona.y1.ceil().clamp(y0 as f64 + 1.0, h)) as u32;
    let (rw, rh) = (x1 - x0, y1 - y0);
    let mut pixeles = Vec::with_capacity((rw * rh * 4) as usize);
    for y in y0..y1 {
        let i = ((y * img.ancho + x0) * 4) as usize;
        pixeles.extend_from_slice(&img.pixeles[i..i + (rw * 4) as usize]);
    }
    let recorte = pindesk_codec::ImagenRgba {
        ancho: rw,
        alto: rh,
        pixeles,
    };
    // Con la proporcion del recorte de verdad, a lo pedido de ancho.
    let ancho = ancho.max(1);
    let _ = alto;
    let alto = ((ancho as f64 * rh as f64 / rw as f64).round() as u32).max(1);
    let grande = if (ancho, alto) == (rw, rh) {
        recorte
    } else {
        pindesk_codec::imagen::redimensionar(recorte, ancho, alto).map_err(|e| format!("{e:?}"))?
    };
    let jpeg = pindesk_codec::imagen::codificar_jpg(&grande, CALIDAD_PRECISA)
        .map_err(|e| format!("{e:?}"))?;
    Ok((
        jpeg,
        grande.ancho,
        grande.alto,
        pindesk_agente::vista_precisa::Caja::nueva(x0 as f64, y0 as f64, x1 as f64, y1 as f64),
    ))
}

/// **Lo que se le dice al modelo** de la foto que va: de que ventana es, su
/// tamaño y que sus pixeles no son coordenadas del documento (Android
/// `VerLaPantalla.COORDENADAS`).
pub fn nota_de_la_foto(titulo: &str, ancho: u32, alto: u32) -> String {
    format!(
        "\n\n(Te paso una captura de la ventana «{titulo}» ({ancho}×{alto} px), la que el usuario tiene delante: contesta mirandola. Para señalar un texto, buscalo por su texto; para algo que se ve, marcar_en_imagen con los pixeles de la captura.)"
    )
}

/// La nota sin vision con el texto leido, recortado.
pub fn nota_sin_vision<'a>(titulo: &str, lineas: impl Iterator<Item = &'a str>) -> String {
    let mut texto = String::new();
    for l in lineas {
        let l = l.trim();
        if l.is_empty() {
            continue;
        }
        if texto.chars().count() + l.chars().count() > LETRAS_DEL_OCR {
            texto.push('…');
            break;
        }
        texto.push_str(l);
        texto.push('\n');
    }
    if texto.trim().is_empty() {
        return format!(
            "\n\n(El usuario tiene delante la ventana «{titulo}»; no se pudo leer texto en ella y este modelo no ve imagenes.)"
        );
    }
    format!(
        "\n\n(El usuario tiene delante la ventana «{titulo}». Este modelo no ve imagenes: esto es lo que se lee en ella con el OCR, renglon a renglon:\n{})",
        texto.trim_end()
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_mira_si_se_pide() {
        for si in [
            "¿Qué ves?",
            "mira esto y dime si está bien",
            "¿cuántos pisos tiene este plano?",
            "resume lo que tengo en pantalla",
            "What do you see on my screen?",
            "explain this drawing",
        ] {
            assert!(pide_ver(si), "{si}");
        }
        for no in [
            "abre las tareas",
            "crea una nota con pan",
            "pon un temporizador de 5 minutos",
            "open the calendar",
        ] {
            assert!(!pide_ver(no), "{no}");
        }
    }

    #[test]
    fn la_nota_de_la_foto_dice_su_tamano_y_como_senalar() {
        let n = nota_de_la_foto("Plano.dwg", 1024, 576);
        assert!(n.contains("«Plano.dwg» (1024×576 px)"));
        assert!(n.contains("marcar_en_imagen"));
    }

    /// **La foto ligera** de una ventana tipica de 1920×1080 (una barra,
    /// renglones de texto, un degradado): 1024×576 y por debajo de
    /// [`captura_reciente::TOPE_BYTES`] (Android `CapturaRecienteTest`).
    #[test]
    fn la_foto_de_una_ventana_tipica_pesa_decenas_de_kb() {
        let (w, h) = (1920u32, 1080u32);
        let mut pixeles = vec![255u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let c: [u8; 3] = if y < 120 {
                    [30, 90, 200]
                } else if y > 900 {
                    [
                        (200 - x * 160 / w) as u8,
                        (120 + y % 40) as u8,
                        (40 + x * 80 / w) as u8,
                    ]
                } else if (y - 120) % 40 < 18 && (x / 9) % 7 != 0 && x > 48 && x < 1700 {
                    [40, 40, 40]
                } else {
                    [255, 255, 255]
                };
                pixeles[i..i + 3].copy_from_slice(&c);
            }
        }
        let imagen = pindesk_codec::ImagenRgba {
            ancho: w,
            alto: h,
            pixeles,
        };
        let (jpeg, ancho, alto) = ligera(imagen).unwrap();
        assert_eq!((ancho, alto), (1024, 576));
        assert!(
            (1..=captura_reciente::TOPE_BYTES).contains(&jpeg.len()),
            "{} bytes",
            jpeg.len()
        );
        // Es un JPEG de verdad.
        assert_eq!(&jpeg[..2], &[0xFF, 0xD8]);
    }

    #[test]
    fn sin_vision_va_el_texto_leido() {
        let n = nota_sin_vision(
            "Plano.dwg",
            ["  JR. ANTISUYO ", "", "Cota 3.20"].into_iter(),
        );
        assert!(n.contains("«Plano.dwg»"));
        assert!(n.contains("JR. ANTISUYO\nCota 3.20"));
        let vacia = nota_sin_vision("X", std::iter::empty());
        assert!(vacia.contains("no se pudo leer"));
    }
}
