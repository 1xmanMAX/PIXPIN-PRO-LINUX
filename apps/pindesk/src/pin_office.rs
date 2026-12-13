//! **El pin de Office** (10-oct-2026): los formatos VIEJOS de Office y los
//! que no son OOXML —un `.doc`, un `.xls`, un `.ppt`, un Visio, un correo
//! `.msg`, un OpenDocument— abiertos como un pin con la vista previa que
//! Office registra para el panel del Explorador
//! (`pindesk_shell::vista_previa`). Se ven tal cual en Office, sin convertir.
//!
//! Un Word o un PowerPoint de antes (`.doc`, `.ppt`, RTF, OpenDocument) solo
//! pasa por aqui la primera vez: detras se convierte a `.docx`/`.pptx`
//! (`office_convertido`) y el pin se cambia al visor propio, donde se anota y
//! viaja; desde entonces se abre ahi directamente (20-oct-2026).
//!
//! Desde el 13-dic-2026 (puerto de Android) ni siquiera la primera vez: los
//! lectores propios (`pindesk-office-antiguos`) convierten en un momento,
//! sin Office, el Word 97-2003 y 6/95, el RTF, el PowerPoint 97-2003, el
//! OpenDocument (tambien sus plantillas y los «planos» `.fodt`/`.fodp`/
//! `.fods`) y el `.xlsb`, y lo abren en el visor de siempre con el nombre
//! del original; un archivo sin extension se reconoce por dentro. Con
//! contrasena, demasiado antiguo o demasiado grande: un aviso. Solo lo que
//! el lector propio no entiende sigue viniendo al pin de Office.
//!
//! Los OOXML (`.docx`, `.xlsx`, `.pptx` y sus primos) NO pasan por aqui: los
//! abrira el motor nativo de PinDesk, sin Office. Y Office solo vive mientras
//! el pin esta abierto (el usuario, 10-oct: «no es buena idea tener Office
//! abierto, consume RAM en segundo plano y va contra la filosofia de la
//! app»): al cerrar el pin, el servidor de Office se va.
//!
//! La ventana es la de los lectores como pin (`lector_pin`): del tamano de
//! un pin (nace sin fijar; su pin lo deja encima), la barra fuera con el asa, el nombre, pantalla
//! completa (F11, y Esc para volver), el pin y cerrar; se estira por los
//! bordes. Es una ventana «llana» (sin `WS_EX_NOREDIRECTIONBITMAP`): la
//! vista de Office es una ventana de Windows metida dentro, y bajo una
//! ventana de DirectComposition saldria negra.
//!
//! Sale en seguida con «Abriendo…» y la vista llega cuando Office la tiene
//! (Office tiene que arrancar cada vez). No le quita el foco a nadie:
//! abierto con el espacio en el Explorador, el teclado sigue en el
//! Explorador y otro espacio lo cierra.
//!
//! En la barra, segun lo que sea:
//! - **Abrir con…** (siempre, el ↗): el cuadro de Windows con las apps que
//!   abren el formato (Word, Excel, LibreOffice...); elegida, el pin se cierra.
//! - **Presentar** (`.ppt`, `.pps`, `.odp`): el modo de presentar de siempre.
//! - El nombre: lo mismo, «Abrir con…».
//!
//! Lo que viene de internet no se previsualiza (lo decide Windows en el
//! Explorador por seguridad, y aqui se respeta): sale el pin con el aviso y
//! «Abrir con…».
//!
//! Este modulo no lleva `unsafe`: lo de Windows esta en `pindesk-shell`.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result};
use pindesk_render::icono::material;
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_shell::vista_previa::{self, Carteles, Estado, VistaPrevia};
use pindesk_store::{Catalogo, Ubicacion};

use crate::lector_pin::{AccionPin, BotonLector, PinLector, area_de_la_vista, tecla};
use crate::overlay::Recursos;

/// Lo que abre el pin de Office, si el equipo tiene previsualizador para
/// ello: los formatos que el motor nativo NO lee. Word 97-2003 y RTF; Excel
/// 97-2003 y binario; PowerPoint 97-2003; OpenDocument; Visio; los correos
/// de Outlook. Ni los OOXML (motor nativo) ni un `.csv` (su hoja de calculo
/// o el Bloc de notas, como en el chat).
pub const EXTENSIONES: [&str; 17] = [
    "doc", "dot", "rtf", // Word
    "xls", "xlsb", "xlt", // Excel
    "ppt", "pps", "pot", // PowerPoint
    "odt", "ods", "odp", // OpenDocument
    "vsd", "vsdx", "vsdm", "vssx", // Visio
    "msg",  // Outlook
];

/// Si la extension (sin punto, en minusculas) es de las del pin de Office.
pub fn es_de_office(ext: &str) -> bool {
    EXTENSIONES.contains(&ext)
}

/// **La decision, sin Windows** (para probarla): va al pin de Office si es
/// de los suyos, el equipo tiene previsualizador y el hilo de las vistas no
/// esta atascado (un Office colgado).
pub fn va_al_pin(ext: &str, hay_previsualizador: bool, atascado: bool) -> bool {
    es_de_office(ext) && hay_previsualizador && !atascado
}

/// **Si este fichero se abre en el pin de Office** en este equipo, ahora.
/// Tambien lo que se convierte sin Office (`office_convertido`), aunque no
/// haya previsualizador: [`lanzar`] lo lleva al visor propio.
pub fn se_abre(ruta: &Path) -> bool {
    if crate::office_convertido::se_convierte(ruta).is_some() {
        return true;
    }
    let ext = vista_previa::extension_de(ruta);
    if !es_de_office(&ext) {
        return false;
    }
    // Un Excel 97-2003 que el visor de hojas abre sin Office (rapido, sin
    // lanzar Office en segundo plano) ya no pasa por aqui. Si no lo
    // entiende (cifrado, roto, Excel 5), el pin de Office queda de respaldo.
    if matches!(ext.as_str(), "xls" | "xlt") && crate::visor_hoja::se_abre_fichero(ruta) {
        return false;
    }
    let hay = vista_previa::manejador_de_extension(&ext).is_some();
    va_al_pin(&ext, hay, vista_previa::atascado())
}

/// **Cualquier otro documento con previsualizador de Windows** (el del panel
/// del Explorador: SolidWorks, Illustrator, un `.eml`, lo que el equipo
/// tenga): tambien al pin de Office, que es el anfitrion de esas vistas. Es
/// el ultimo recurso de la vista rapida y de «Abrir con PinDesk», despues de
/// los visores propios: ni fotos, ni videos, ni audios (tienen su pin).
pub fn se_previsualiza(ruta: &Path) -> bool {
    use pindesk_shell::asociaciones::{AUDIOS, IMAGENES, VIDEOS};
    let ext = vista_previa::extension_de(ruta);
    !ext.is_empty()
        && !IMAGENES.contains(&ext.as_str())
        && !VIDEOS.contains(&ext.as_str())
        && !AUDIOS.contains(&ext.as_str())
        && !vista_previa::atascado()
        && vista_previa::manejador_de_extension(&ext).is_some()
}

/// Abre `ruta` en un pin de Office, en su propio hilo.
pub fn lanzar(idioma: pindesk_store::Idioma, ubicacion: Ubicacion, ruta: &Path) {
    let ruta = ruta.to_path_buf();
    let lanzado = std::thread::Builder::new()
        .name("pin-office".into())
        .spawn(move || {
            // Un Word o un PowerPoint de antes ya convertido: al visor propio,
            // donde se anota y viaja (`office_convertido`).
            if let Some(c) = crate::office_convertido::lista(ubicacion.raiz(), &ruta)
                && crate::lector::abrir_en_su_lector(
                    idioma,
                    &ubicacion,
                    &c,
                    &pindesk_docs::nombre(&c),
                )
            {
                return;
            }
            // **Sin Office** (13-dic-2026): los lectores propios lo
            // convierten en un momento y va al visor propio. Lo que no
            // entienden se queda en el pin de Office (que aun prueba con
            // Office detras); con contrasena, antiguo o grande, un aviso.
            if crate::office_convertido::se_convierte(&ruta).is_some() {
                match crate::office_convertido::convertir_sin_office(ubicacion.raiz(), &ruta) {
                    Ok(c) => {
                        if crate::lector::abrir_en_su_lector(
                            idioma,
                            &ubicacion,
                            &c,
                            &pindesk_docs::nombre(&c),
                        ) {
                            return;
                        }
                    }
                    Err(m) => {
                        let ext = vista_previa::extension_de(&ruta);
                        let respaldo = m == crate::office_convertido::Motivo::Danado
                            && va_al_pin(
                                &ext,
                                vista_previa::manejador_de_extension(&ext).is_some(),
                                vista_previa::atascado(),
                            );
                        if !respaldo {
                            tracing::info!(motivo = %m, ruta = %ruta.display(), "Office antiguo: no se abre");
                            avisar(idioma, &ruta, m);
                            return;
                        }
                    }
                }
            }
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let textos = Catalogo::nuevo(idioma);
            let hecho = crate::dispositivo_perdido::con_recursos("pin-office", |r| {
                abrir(r, &textos, &ubicacion, &ruta, idioma)
            });
            if let Err(e) = hecho {
                tracing::warn!(?e, ruta = %ruta.display(), "no se pudo abrir el pin de Office");
            }
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el hilo del pin de Office");
    }
}

/// El aviso de un Office antiguo que no se abre: con contrasena, danado,
/// demasiado antiguo o demasiado grande (las claves `antiguo-*`).
fn avisar(idioma: pindesk_store::Idioma, ruta: &Path, m: crate::office_convertido::Motivo) {
    let t = Catalogo::nuevo(idioma);
    let toast = pindesk_shell::notificacion::Toast {
        titulo: pindesk_docs::nombre(ruta),
        texto: t.t(m.clave()),
        ..Default::default()
    };
    pindesk_shell::notificacion::mostrar_o(toast, |_| {});
}

/// Los botones propios de la barra: presentar, en un PowerPoint, y
/// compartir (12-dic-2026, el dueño: en todos los visores). «Abrir con…»
/// lo pone la barra comun (`lector_pin`), como en todos los visores.
const PRESENTAR: u8 = 2;
const COMPARTIR: u8 = 3;

fn botones(nombre: &str) -> Vec<BotonLector> {
    let mut v = Vec::new();
    if crate::diapositivas::es_presentacion(nombre) {
        v.push(BotonLector {
            id: PRESENTAR,
            icono: &material::PLAY_ARROW,
            encendido: false,
        });
    }
    v.push(BotonLector {
        id: COMPARTIR,
        icono: &material::IOS_SHARE,
        encendido: false,
    });
    v
}

fn abrir(
    recursos: &Recursos,
    textos: &Catalogo,
    ubicacion: &Ubicacion,
    ruta: &Path,
    idioma: pindesk_store::Idioma,
) -> Result<()> {
    let nombre_fichero = pindesk_docs::nombre(ruta);
    let nombre = crate::lector_pin::nombre_limpio(&pindesk_docs::sin_extension(&nombre_fichero));
    // Cuenta como abierto para los grupos de trabajo mientras viva.
    let _grupo = crate::grupos_ventanas::apuntar(crate::grupos_ventanas::Clase::Lector {
        ruta: ruta.to_path_buf(),
    });
    let (area_pin, _) = crate::lector_pin::area_inicial();
    // La escala del monitor donde nace, no la del principal (8-dic-2026).
    let e = pindesk_shell::overlay::escala_por_cien_en(area_pin) as f32 / 100.0;
    // Sin luna/sol: la vista previa la pinta Office en su ventana y no se
    // puede oscurecer desde aqui.
    let mut pin = PinLector::nuevo(area_pin, e)
        .con_extension(&pindesk_docs::extension(&nombre_fichero))
        .sin_oscuro()
        // Abierto de fuera (de paso): «Guardar» en un chat.
        .con_guardar(crate::guardar_de_paso::es_de_paso(ubicacion.raiz(), ruta))
        // Y la pastilla de arriba («Abrir con otra aplicación»...).
        .con_paso(Some(ruta));
    let mut area = pin.area;
    let mut ventana =
        VentanaOverlay::nueva_llana(area, &format!("{nombre} — {}", textos.t("office-titulo")))
            .context("no se pudo abrir la ventana del pin de Office")?;
    // Como un pin pero sin fijar (lo fija su pin): al frente, una ventana
    // mas, y SIN quitarle el foco a nadie.
    pin.al_nacer(&ventana);
    // Llevada a otro monitor, con la escala de Windows de ese monitor.
    pin.seguir_dpi(&ventana);
    ventana.mostrar();
    let motor = recursos.motor();
    pin.crear_barra(&motor, &recursos.d3d(), &ventana);
    // El borde, a la escala de ahora (la del monitor donde esta).
    let borde = |pin: &PinLector| {
        if pin.pantalla_completa {
            0
        } else {
            (crate::lector_pin::BORDE * pin.escala()).round() as i32
        }
    };
    let dentro = area_de_la_vista(area.ancho, area.alto, borde(&pin));

    let de_internet = vista_previa::bloqueado_por_internet(ruta);
    let vista = if de_internet {
        tracing::info!(ruta = %ruta.display(), "pin de Office: viene de internet, sin vista previa");
        VistaPrevia::solo_cartel(ventana.handle(), dentro, &textos.t("office-internet"))
    } else {
        let carteles = Carteles {
            abriendo: textos.t("office-abriendo"),
            tarda: textos.t("office-tarda"),
            fallo: textos.t("office-fallo"),
        };
        VistaPrevia::abrir(ventana.handle(), ruta, dentro, carteles)
    };
    let Some(vista) = vista else {
        // Ni previsualizador ni hilo: lo de siempre, con su programa.
        drop(pin);
        drop(ventana);
        anyhow::bail!("sin vista previa para {}", ruta.display());
    };
    // Un Word o un PowerPoint de antes se convierte detras (`office_convertido`)
    // y, cuando esta, el pin se cambia al visor propio. Lo de internet no: es
    // lo que Windows no deja abrir sin preguntar.
    let (dar_copia, copia_lista) = std::sync::mpsc::channel::<PathBuf>();
    if !de_internet && crate::office_convertido::se_convierte(ruta).is_some() {
        let (raiz, original) = (ubicacion.raiz().to_path_buf(), ruta.to_path_buf());
        let _ = std::thread::Builder::new().name("office-convertir".into()).spawn(move || match crate::office_convertido::convertir(&raiz, &original) {
            Ok(c) => {
                let _ = dar_copia.send(c);
            }
            Err(e) => tracing::warn!(?e, ruta = %original.display(), "Office viejo: se queda en el pin de Office"),
        });
    }
    let mut al_visor: Option<PathBuf> = None;
    vista_previa::pintar_fondo(ventana.handle());
    // **El riel de los visores** (el lapiz y el marco; sin marcas: la vista
    // de Office no dice por donde va), por encima de la vista de Office.
    let escala = (e * 100.0).round() as u32;
    let mut riel = crate::visor_html::riel::RielDeLaVista::nuevo(
        motor.clone(),
        &recursos.d3d(),
        &ventana,
        crate::visor_html::riel::en_pantalla(pin.area, dentro),
        escala,
        crate::visor_html::riel::Opciones {
            documento: None,
            con_pagina: false,
            titulo: nombre.clone(),
            menu: false,
            maqueta: false,
            // Entero, con su aplicacion (Word, Excel...): la vista previa de
            // Office no imprime.
            entero: Some(crate::visor_html::riel::Entero::ConSuApp(
                crate::marcos_doc::Entero::de_fichero(ruta),
                ruta.to_path_buf(),
            )),
            // Sin pegatinas: la vista previa de Office no dice que texto
            // hay ni donde (el mismo fichero en el lector de PDF y Office si
            // las tiene).
            comentar: None,
        },
        textos,
    );
    let ext = vista_previa::extension_de(ruta);
    let propios = botones(&nombre_fichero);
    // El globo de cada boton propio: su nombre (y su tecla).
    pin.poner_pistas(vec![
        (PRESENTAR, textos.t("office-pista-presentar")),
        (COMPARTIR, textos.t("compartir-lector")),
    ]);
    let mut contado = false;
    let mut avisado_tarda = false;
    let mut vivo = true;
    // Lo que se hace al cerrar, despues de quitar la vista.
    let mut despues: Option<u8> = None;
    while vivo {
        pindesk_shell::overlay::bombear_pendientes();
        let mut teclas: Vec<u32> = vista.tomar_teclas();
        for (hwnd, evento) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if let Some(r) = riel.as_mut()
                && r.es_suya(hwnd)
            {
                if let crate::visor_html::riel::Pide::Tecla(vk) =
                    r.evento(hwnd, &evento, None, textos)
                {
                    teclas.push(vk);
                }
                continue;
            }
            if pin.es_de_la_barra(hwnd) {
                let (accion, _) = pin.evento_barra(&evento, &mut ventana);
                // «Abrir con…» de la barra comun: elegida la app, el pin se
                // cierra (y Office suelta el fichero mientras la otra
                // arranca); cerrado el cuadro sin elegir, el pin sigue.
                if pin.tomar_abierto_fuera() {
                    vivo = false;
                }
                match accion {
                    // El nombre no hace nada: «Abrir con…» es el ↗.
                    Some(AccionPin::Nombre) => {}
                    Some(AccionPin::Propio(COMPARTIR)) => crate::compartir::ventana::abrir(
                        idioma,
                        ubicacion.clone(),
                        crate::compartir::Cosa::Documento(ruta.to_path_buf()),
                    ),
                    Some(AccionPin::Propio(PRESENTAR)) => {
                        despues = Some(PRESENTAR);
                        vivo = false;
                    }
                    Some(AccionPin::Propio(_)) => {}
                    Some(AccionPin::Guardar) => {
                        if crate::guardar_de_paso::preguntar_y_guardar(
                            ventana.handle(),
                            ubicacion.raiz(),
                            ruta,
                            crate::guardar_de_paso::Visor::Otro,
                            &[],
                            textos,
                        ) {
                            pin.poner_guardar(false);
                        }
                    }
                    Some(AccionPin::PantallaCompleta) => {
                        pin.alternar_pantalla_completa(&mut ventana)
                    }
                    Some(AccionPin::Fijar) => pin.alternar_fijado(&ventana),
                    Some(AccionPin::Cerrar) => vivo = false,
                    None => {}
                }
                continue;
            }
            if hwnd != ventana.handle() {
                continue;
            }
            if pin.evento_ventana(&evento, &mut ventana).consumido {
                continue;
            }
            match evento {
                EventoOverlay::Cerrar => vivo = false,
                // Las de todos los visores (I, los marcos; A, el lapiz), al
                // riel; lo demas (Esc, F11), al pin.
                EventoOverlay::Tecla {
                    vk,
                    ctrl,
                    alt: false,
                    ..
                } => match riel.as_mut().and_then(|r| r.tecla(vk, ctrl, None)) {
                    Some(crate::visor_html::riel::Pide::Tecla(v)) => teclas.push(v),
                    Some(_) => {}
                    None => teclas.push(vk),
                },
                EventoOverlay::Tecla { vk, .. } => teclas.push(vk),
                EventoOverlay::Pintar | EventoOverlay::CambioDpi => {
                    vista_previa::pintar_fondo(ventana.handle())
                }
                _ => {}
            }
        }
        // Las teclas, vengan de la ventana o del previsualizador (Esc y F11
        // con el foco dentro de la vista de Office).
        for vk in teclas {
            match tecla(vk, pin.pantalla_completa) {
                Some(true) => vivo = false,
                Some(false) => pin.alternar_pantalla_completa(&mut ventana),
                None => {}
            }
        }
        // Convertido: al visor propio, donde se anota y viaja.
        if let Ok(c) = copia_lista.try_recv() {
            al_visor = Some(c);
            vivo = false;
        }
        if !vivo {
            break;
        }
        // Movida o estirada desde fuera (AltSnap, Win+flecha): el pin la sigue.
        pin.seguir_ventana(&mut ventana);
        if pin.area != area {
            area = pin.area;
            vista.mover(area_de_la_vista(area.ancho, area.alto, borde(&pin)));
            vista_previa::pintar_fondo(ventana.handle());
        }
        // Lo que tardo, al registro (una vez).
        match vista.estado() {
            Estado::Lista { ms } if !contado => {
                contado = true;
                tracing::info!(%ext, ms, "pin de Office: listo");
            }
            Estado::Fallo(motivo) if !contado => {
                contado = true;
                tracing::warn!(%ext, %motivo, "pin de Office: Office no pudo; queda «abrir con su programa»");
            }
            Estado::Abriendo if !avisado_tarda && vista.edad() > vista_previa::TARDA => {
                avisado_tarda = true;
                tracing::warn!(%ext, ms = vista.edad().as_millis() as u64, "pin de Office: tarda");
            }
            _ => {}
        }
        pin.actualizar(&motor, &nombre, &propios);
        if let Some(r) = riel.as_mut() {
            let dentro = area_de_la_vista(pin.area.ancho, pin.area.alto, borde(&pin));
            r.seguir(
                crate::visor_html::riel::en_pantalla(pin.area, dentro),
                (pin.escala() * 100.0).round() as u32,
                pin.fijado,
                false,
            );
            r.seguir_barras(pin.por_cien_de_barras());
            // El riel se va y vuelve con la barra del pin.
            r.con_barras(pin.barra_a_la_vista());
            r.tic(None);
        }
        let tope = if pin.quiere_reloj() { 50 } else { 250 };
        let tope = riel
            .as_ref()
            .and_then(|r| r.tope_ms())
            .map_or(tope, |t| t.min(tope));
        pindesk_shell::overlay::esperar_eventos(Some(tope));
    }

    // Cerrar: se esconde ya (que se note al instante) y luego se quita la
    // vista. Si Office esta colgado y el hilo no contesta, la ventana se
    // queda escondida en vez de destruirse: destruirla esperaria al hilo.
    if let Some(r) = riel.take() {
        r.cerrar();
    }
    drop(pin);
    ventana.ocultar();
    let cierre = vista.pedir_cierre();
    // Lo que el hilo «office» no quito a tiempo: la ventana, escondida, se
    // sigue esperando abajo (despues de abrir lo que toque).
    let pendiente = if cierre.esperar(Duration::from_millis(1500)) {
        drop(ventana);
        None
    } else {
        tracing::warn!("pin de Office: la vista no se quito a tiempo; se espera escondida");
        Some(ventana)
    };
    if let Some(c) = al_visor
        && !crate::lector::abrir_en_su_lector(idioma, ubicacion, &c, &pindesk_docs::nombre(&c))
    {
        tracing::warn!(copia = %c.display(), "Office viejo: el visor propio no lo abrio");
    }
    if let Some(PRESENTAR) = despues {
        crate::diapositivas::lanzar(idioma, ubicacion.clone(), ruta)
    }
    // **Sin fugas** (9-dic-2026, el registro del dueno: el hilo la quitaba
    // 0,8 s despues y la ventana se quedaba escondida para siempre, con su
    // superficie y su memoria): se sigue esperando, en este hilo que ya no
    // pinta nada, y en cuanto la quita se destruye. Solo si Office sigue
    // colgado pasado el tope se queda escondida, que destruirla esperaria
    // al hilo atascado.
    if let Some(ventana) = pendiente {
        let t = std::time::Instant::now();
        if cierre.esperar(Duration::from_secs(30)) {
            tracing::info!(
                ms = t.elapsed().as_millis() as u64 + 1500,
                "pin de Office: la vista se quito tarde; ventana liberada"
            );
            drop(ventana);
        } else {
            tracing::warn!(
                "pin de Office: Office sigue sin quitar la vista; la ventana queda escondida"
            );
            std::mem::forget(ventana);
        }
    }
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn van_al_pin_los_formatos_viejos_con_previsualizador() {
        for ext in [
            "doc", "dot", "rtf", "xls", "xlsb", "xlt", "ppt", "pps", "pot", "odt", "ods", "odp",
            "vsd", "vsdx", "vsdm", "vssx", "msg",
        ] {
            assert!(va_al_pin(ext, true, false), "{ext}");
        }
    }

    #[test]
    fn caso_negativo_los_ooxml_son_del_motor_nativo() {
        for ext in [
            "docx", "docm", "dotx", "dotm", "xlsx", "xlsm", "pptx", "pptm", "ppsx", "potx",
        ] {
            assert!(!va_al_pin(ext, true, false), "{ext}");
        }
    }

    #[test]
    fn caso_negativo_sin_previsualizador_o_atascado_o_no_es_de_office() {
        // Sin previsualizador (un equipo sin Office): a lo de siempre.
        assert!(!va_al_pin("xls", false, false));
        assert!(!va_al_pin("doc", false, false));
        // El hilo de las vistas atascado (Office colgado): tampoco.
        assert!(!va_al_pin("ppt", true, true));
        // Lo que no es de Office, aunque Windows tenga vista previa para ello.
        for ext in ["pdf", "png", "csv", "txt", "zip", "", "doc.txt"] {
            assert!(!va_al_pin(ext, true, false), "{ext}");
        }
    }

    #[test]
    fn lo_que_se_convierte_sin_office_se_abre_aunque_no_haya_previsualizador() {
        let d = std::env::temp_dir().join(format!("pixpin-pin-office-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        let muestras = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/pindesk-office-antiguos/pruebas/antiguos");
        for n in ["Carta.ott", "Charla.fodp", "Cuentas.fods", "Libro.xlsb"] {
            assert!(se_abre(Path::new(n)), "{n}");
        }
        // Sin extension, por dentro.
        let sin = d.join("adjunto");
        std::fs::copy(muestras.join("presentacion.ppt"), &sin).unwrap();
        assert!(se_abre(&sin));
        // Caso negativo: un texto sin extension no es de Office.
        let texto = d.join("leeme");
        std::fs::write(&texto, "hola, esto es un texto cualquiera").unwrap();
        assert!(crate::office_convertido::se_convierte(&texto).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn la_barra_lleva_lo_que_toca_a_cada_uno() {
        let ids = |n: &str| botones(n).iter().map(|b| b.id).collect::<Vec<_>>();
        assert_eq!(ids("Clase.ppt"), vec![PRESENTAR]);
        assert_eq!(ids("Clase.odp"), vec![PRESENTAR]);
        // Caso negativo: un Excel o un Word no se presentan.
        assert!(ids("Gastos.xls").is_empty());
        assert!(ids("Carta.doc").is_empty());
    }
}
