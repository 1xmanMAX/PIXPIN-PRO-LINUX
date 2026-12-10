//! **Los archivos del chat con el icono de su tipo** (v0.98.4 del movil,
//! 30-sep-2026): en la fila de un archivo, en vez del boton redondo con el
//! icono de documento, la hoja de su color con la esquina doblada y la
//! extension escrita, como Telegram. Rojo los PDF, azul los Word, verde las
//! hojas de calculo, naranja las presentaciones...
//!
//! **Con el logo de su formato** (15-nov-2026, el usuario: «los logos de
//! todos los archivos tienen que ser el de su extension, como el de Revit el
//! .rvt, no un plano que lleva dentro»): la «R» azul de Revit, la «A» roja
//! de AutoCAD, la «W» de Word... y nunca lo que lleva dentro. La tabla vive
//! en `pindesk_ui::logo_de_tipo` (sobre la del movil,
//! `color_de_extension`) y la forma en `pindesk_render::icono::archivo`;
//! aqui solo se decide a que mensajes les toca y con que nombre, y se juntan
//! las dos. Lo usan la fila del chat, la ficha del chat (filas, rejilla y
//! previa), el buscador de chats, el cuadro de enviar y los PNG del plugin
//! de Flow.

use pindesk_proyecto::cuaderno::{Clase, Mensaje};
use pindesk_render::icono::archivo::TEXTO_OSCURO;
use pindesk_render::{Color, Pintor, RectF};
#[cfg(test)]
use pindesk_ui::color_de_extension as ce;
use pindesk_ui::logo_de_tipo as logo;

/// **El nombre por el que se elige el icono**, solo si el mensaje es un
/// archivo (`if (m.clase == Clase.ARCHIVO)`): una foto, una nota de voz o un
/// lienzo siguen con su boton redondo. Como el movil, el nombre y, si esta
/// en blanco, la ruta (`m.nombre.ifBlank { m.ruta }`).
pub(super) fn nombre_para_el_icono(m: &Mensaje) -> Option<String> {
    if m.clase != Some(Clase::Archivo) {
        return None;
    }
    if m.nombre.trim().is_empty() {
        Some(m.ruta.clone().unwrap_or_default())
    } else {
        Some(m.nombre.clone())
    }
}

/// El color de la hoja y el de la letra de un archivo llamado `nombre`: los
/// de su logo.
pub(crate) fn colores(nombre: &str) -> (Color, Color) {
    colores_del_logo(&logo::de(nombre))
}

fn colores_del_logo(l: &logo::Logo) -> (Color, Color) {
    let (r, g, b) = logo::rgb(l);
    let letra = if l.texto_oscuro {
        TEXTO_OSCURO
    } else {
        Color::BLANCO
    };
    (Color { r, g, b, a: 1.0 }, letra)
}

/// **Pinta el logo del tipo de `nombre`** en `caja` (el sitio del boton
/// redondo, 44, o una celda de la galeria): la hoja de su color, su marca y
/// su extension.
pub(crate) fn pintar(p: &Pintor, nombre: &str, caja: RectF) {
    let l = logo::de(nombre);
    let (hoja, letra) = colores_del_logo(&l);
    p.logo_de_archivo(caja, hoja, l.marca, &l.rotulo, letra);
}

/// El logo de `nombre` en el centro de `celda`, cuadrado como el del movil
/// y sin deformarse (una celda de la galeria no es cuadrada, el logo si):
/// ocupa `parte` del lado menor.
pub(crate) fn pintar_en_el_centro(p: &Pintor, nombre: &str, celda: RectF, parte: f32) {
    let lado = (celda.ancho.min(celda.alto) * parte).max(1.0);
    pintar(
        p,
        nombre,
        RectF {
            x: celda.x + (celda.ancho - lado) / 2.0,
            y: celda.y + (celda.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
    );
}

// --- Los iconos en PNG, para fuera (pedido «iconos») ----------------------

/// El lado de los PNG del pedido «iconos».
pub(super) const LADO_PNG: u32 = 64;

/// Donde quedan: `<raiz>/cache/iconos-de-extension/<ext>.png`. El plugin de
/// Flow Launcher los lee de ahi para ensenar cada archivo con el mismo icono
/// que el chat.
///
/// La carpeta lleva [`VERSION_PNG`] en [`FICHERO_VERSION`]: si los PNG se
/// pintaron con otros logos (los de antes de las marcas), se tiran y se
/// vuelven a pintar, que si no Flow seguiria con el `.rvt` amarillo.
pub(super) fn carpeta_png(raiz: &std::path::Path) -> std::path::PathBuf {
    raiz.join("cache").join("iconos-de-extension")
}

/// La version de los dibujos de los PNG: subirla cuando cambie un logo.
/// «3-colores»: la paleta de Android `12bcdae6` (29-nov-2026), cada
/// familia de un color que no se confunde con otro.
pub(super) const VERSION_PNG: &str = "3-colores";

/// Donde se apunta con que version se pintaron.
pub(super) const FICHERO_VERSION: &str = "version.txt";

/// Si los PNG de `carpeta` se pintaron con otra version de los logos, los
/// tira (solo los `.png`: la carpeta es de PinDesk, pero no se borra nada
/// mas) y apunta la de ahora. Devuelve si tiro alguno.
pub(super) fn al_dia(carpeta: &std::path::Path) -> std::io::Result<bool> {
    let fichero = carpeta.join(FICHERO_VERSION);
    if std::fs::read_to_string(&fichero).is_ok_and(|v| v.trim() == VERSION_PNG) {
        return Ok(false);
    }
    let mut tirados = false;
    if let Ok(dentro) = std::fs::read_dir(carpeta) {
        for e in dentro.flatten() {
            let ruta = e.path();
            if ruta
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("png"))
            {
                std::fs::remove_file(&ruta)?;
                tirados = true;
            }
        }
    }
    std::fs::create_dir_all(carpeta)?;
    std::fs::write(&fichero, VERSION_PNG)?;
    Ok(tirados)
}

/// Una extension tal como se acepta para nombrar un fichero: en minusculas,
/// sin el punto, solo letras y cifras ASCII y ocho como mucho. Lo demas no
/// es una extension (y `..\\` en un nombre de fichero seria salirse de la
/// carpeta).
pub(super) fn extension_saneada(ext: &str) -> Option<String> {
    let e = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    (!e.is_empty() && e.len() <= 8 && e.bytes().all(|b| b.is_ascii_alphanumeric())).then_some(e)
}

/// **Pinta a PNG los iconos que falten** de `extensiones` (64 px, fondo
/// transparente) y devuelve cuantos pinto. Los que ya estan no se tocan:
/// el plugin los pide cada vez que busca y repintarlos seria trabajo tirado.
///
/// Fuera de pantalla, como las muestras (`ventanita::muestra`): una textura
/// de la GPU, leida y pasada a PNG. Bloquea mientras la GPU pinta, asi que
/// lo llama un hilo propio, nunca la interfaz.
pub(super) fn pintar_los_que_faltan(
    raiz: &std::path::Path,
    extensiones: &[String],
) -> anyhow::Result<usize> {
    use anyhow::Context;
    use pindesk_render::MotorRender;
    use pindesk_render::fuera_de_pantalla::FueraDePantalla;

    let carpeta = carpeta_png(raiz);
    if carpeta.is_dir() && al_dia(&carpeta)? {
        tracing::info!("iconos de extension de otra version: se vuelven a pintar");
    }
    let mut faltan: Vec<String> = extensiones
        .iter()
        .filter_map(|e| extension_saneada(e))
        .filter(|e| !carpeta.join(format!("{e}.png")).is_file())
        .collect();
    faltan.sort();
    faltan.dedup();
    if faltan.is_empty() {
        return Ok(0);
    }
    std::fs::create_dir_all(&carpeta)?;
    al_dia(&carpeta)?;
    let d = pindesk_capture::Dispositivo::nuevo().context("sin GPU para los iconos")?;
    let motor = MotorRender::nuevo(d.d3d()).context("sin motor para los iconos")?;
    let fuera = FueraDePantalla::nuevo(&motor, d.d3d(), LADO_PNG, LADO_PNG)
        .context("sin superficie para los iconos")?;
    let lado = LADO_PNG as f32;
    // Un pixel de aire alrededor: el borde suavizado de la hoja no se corta.
    let caja = RectF {
        x: 1.0,
        y: 1.0,
        ancho: lado - 2.0,
        alto: lado - 2.0,
    };
    for ext in &faltan {
        let nombre = format!("x.{ext}");
        motor
            .dibujar(&fuera.destino, |p| {
                p.limpiar_transparente();
                pintar(p, &nombre, caja);
            })
            .context("pintar el icono")?;
        fuera.esperar_gpu().context("esperar a la GPU")?;
        let (ancho, alto, pixeles) = fuera.leer_rgba().context("leer el icono")?;
        let png = pindesk_codec::imagen::codificar_png(&pindesk_codec::imagen::ImagenRgba {
            ancho,
            alto,
            pixeles,
        })
        .context("codificar el icono")?;
        // Por un temporal: el plugin puede estar leyendo esa carpeta, y un
        // PNG a medio escribir se veria como un icono roto.
        let destino = carpeta.join(format!("{ext}.png"));
        let temporal = carpeta.join(format!("{ext}.png.tmp"));
        std::fs::write(&temporal, png)?;
        std::fs::rename(&temporal, &destino)?;
    }
    Ok(faltan.len())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn mensaje(clase: Clase, nombre: &str, ruta: Option<&str>) -> Mensaje {
        Mensaje {
            id: "m".into(),
            clase: Some(clase),
            nombre: nombre.into(),
            ruta: ruta.map(str::to_string),
            ..Mensaje::default()
        }
    }

    #[test]
    fn solo_un_archivo_lleva_el_icono_de_su_tipo() {
        let pdf = mensaje(Clase::Archivo, "Tesis.pdf", Some("archivos/a.pdf"));
        assert_eq!(nombre_para_el_icono(&pdf).as_deref(), Some("Tesis.pdf"));
        // Casos negativos: lo que no es un archivo sigue con su redondo.
        for clase in [Clase::Voz, Clase::Imagen, Clase::Dibujo, Clase::Nota] {
            let m = mensaje(clase.clone(), "recado.m4a", Some("archivos/recado.m4a"));
            assert_eq!(nombre_para_el_icono(&m), None, "{clase:?}");
        }
        assert_eq!(nombre_para_el_icono(&Mensaje::default()), None);
    }

    #[test]
    fn sin_nombre_el_icono_sale_de_la_ruta_como_en_el_movil() {
        let m = mensaje(Clase::Archivo, "  ", Some("archivos/planta.dwg"));
        assert_eq!(
            nombre_para_el_icono(&m).as_deref(),
            Some("archivos/planta.dwg")
        );
        assert_eq!(ce::de("archivos/planta.dwg"), ce::PLANO);
    }

    #[test]
    fn solo_una_extension_de_verdad_nombra_un_png() {
        assert_eq!(extension_saneada(" .PDF ").as_deref(), Some("pdf"));
        assert_eq!(extension_saneada("docx").as_deref(), Some("docx"));
        // Casos negativos: lo que se saldria de la carpeta o no es extension.
        for mala in ["", ".", "..\\x", "a/b", "tar.gz", "muylargaext", "ñ", "p d"] {
            assert_eq!(extension_saneada(mala), None, "{mala:?}");
        }
    }

    /// Necesita GPU (la de cualquier equipo con Windows, o WARP).
    #[test]
    fn un_icono_se_pinta_a_png_con_su_hoja_y_no_se_repinta() {
        let raiz = std::env::temp_dir().join(format!("pixpin-iconos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let pedidas = vec!["PDF".to_string(), "pdf".into(), "../x".into()];
        assert_eq!(pintar_los_que_faltan(&raiz, &pedidas).unwrap(), 1);
        let png = carpeta_png(&raiz).join("pdf.png");
        let img = pindesk_codec::imagen::cargar(&png).unwrap();
        assert_eq!((img.ancho, img.alto), (LADO_PNG, LADO_PNG));
        let opacos = img.pixeles.chunks_exact(4).filter(|p| p[3] > 200).count();
        let vacios = img.pixeles.chunks_exact(4).filter(|p| p[3] == 0).count();
        assert!(opacos > 1000, "la hoja tiene que verse: {opacos}");
        assert!(vacios > 0, "el fondo tiene que ser transparente");
        // La hoja es roja (la de los PDF): en el centro manda el rojo.
        let centro = ((LADO_PNG / 2 + 12) * LADO_PNG + 8) as usize * 4;
        assert!(
            img.pixeles[centro] > img.pixeles[centro + 2],
            "{:?}",
            &img.pixeles[centro..centro + 4]
        );
        // La segunda vez ya esta y no se repinta.
        assert_eq!(pintar_los_que_faltan(&raiz, &pedidas).unwrap(), 0);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn sobre_el_amarillo_la_letra_va_oscura_y_sobre_el_rojo_blanca() {
        assert_eq!(colores("corte.dxf").1, TEXTO_OSCURO);
        assert_eq!(colores("tesis.pdf").1, Color::BLANCO);
        // El DWG, la «A» ambar de AutoCAD: la letra oscura, no la del PDF.
        assert_eq!(colores("planta.dwg").1, TEXTO_OSCURO);
        assert_ne!(colores("planta.dwg").0, colores("tesis.pdf").0);
    }

    #[test]
    fn la_tinta_oscura_es_la_de_la_tabla() {
        let t = pindesk_ui::color_de_extension::TINTA_OSCURA;
        let c = |d: u32| ((t >> d) & 0xFF) as f32 / 255.0;
        assert_eq!(
            (TEXTO_OSCURO.r, TEXTO_OSCURO.g, TEXTO_OSCURO.b),
            (c(16), c(8), c(0))
        );
        // El audio, ahora rosa claro, tambien lleva la letra oscura.
        assert_eq!(colores("clase.mp3").1, TEXTO_OSCURO);
    }

    #[test]
    fn un_revit_es_su_r_azul_y_no_su_plano() {
        let (hoja, letra) = colores("Nave.RVT");
        assert!(hoja.b > hoja.r && hoja.b > hoja.g, "{hoja:?}");
        assert_eq!(letra, Color::BLANCO);
        assert_eq!(logo::de("Nave.RVT").marca, Some("R"));
    }

    #[test]
    fn los_png_de_otra_version_se_tiran_y_los_de_esta_no() {
        let carpeta =
            std::env::temp_dir().join(format!("pixpin-iconos-version-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&carpeta);
        std::fs::create_dir_all(&carpeta).unwrap();
        std::fs::write(carpeta.join("rvt.png"), b"viejo").unwrap();
        std::fs::write(carpeta.join("otra.txt"), b"no se toca").unwrap();
        assert!(al_dia(&carpeta).unwrap(), "sin version: se tiran");
        assert!(!carpeta.join("rvt.png").exists());
        assert!(carpeta.join("otra.txt").exists(), "solo los PNG");
        // Caso negativo: ya al dia, no se tira nada.
        std::fs::write(carpeta.join("rvt.png"), b"nuevo").unwrap();
        assert!(!al_dia(&carpeta).unwrap());
        assert!(carpeta.join("rvt.png").exists());
        let _ = std::fs::remove_dir_all(&carpeta);
    }

    /// `cargo test -p pindesk --bin pindesk muestra_del_icono_de_tipo --
    /// --ignored --nocapture`: filas de archivo de varias extensiones sobre
    /// el chat claro y el oscuro.
    #[test]
    #[ignore = "necesita GPU; genera PNG para mirarlos"]
    fn muestra_del_icono_de_tipo() {
        let nombres = [
            "Tesis final.pdf",
            "Informe.docx",
            "Cuentas.xlsx",
            "Charla.pptx",
            "Planta baja.dwg",
            "Nave.rvt",
            "Puerta.rfa",
            "Obra.mpp",
            "Presupuesto.bc3",
            "Modelo.ifc",
            "Fotos.zip",
            "pagina.html",
            "PixPin-0.98.4.apk",
            "proyecto.pixpin",
            "datos.xyz",
            "LEEME",
        ];
        for (etiqueta, tema) in [
            ("claro", &super::super::CLARO),
            ("oscuro", &super::super::OSCURO),
        ] {
            let (ancho, fila) = (360u32, 56.0f32);
            let alto = (fila * nombres.len() as f32 + 16.0) as u32;
            crate::ventanita::muestra(&format!("icono-de-tipo-{etiqueta}"), ancho, alto, |p, _| {
                p.limpiar(tema.chat);
                for (i, n) in nombres.iter().enumerate() {
                    let y = 8.0 + i as f32 * fila;
                    p.rellenar_redondeado(
                        RectF {
                            x: 8.0,
                            y,
                            ancho: 300.0,
                            alto: fila - 6.0,
                        },
                        12.0,
                        tema.burbuja_otra,
                    );
                    pintar(
                        p,
                        n,
                        RectF {
                            x: 14.0,
                            y: y + 3.0,
                            ancho: 44.0,
                            alto: 44.0,
                        },
                    );
                    p.texto(n, 70.0, y + 14.0, 14.0, tema.texto);
                }
            });
        }
    }
}
