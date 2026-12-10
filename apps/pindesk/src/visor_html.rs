//! El visor de HTML de PixPin: puerto de `ui/VisorHtmlActivity.kt` de
//! Android.
//!
//! Abre un `.html` del chat DENTRO de PinDesk, sin cromo de navegador —ni
//! barra de direcciones, ni pestanas—. El usuario lo pidio asi: «implementar
//! el nuestro pero sin bordes, uno ligero y facil de usar».
//!
//! **Como un pin, con la barra de los demas visores** (17-oct-2026, el
//! usuario: «modificar el visor de MD y de HTML para que tenga una UI igual a
//! la de los demas visores en formato de pin … de forma que la UI sea
//! unificada entre todos los visores»). Antes ocupaba el area de trabajo
//! entera, sin barra, y solo se cerraba con Escape; ahora es la ventana de
//! los lectores como pin (`lector_pin`), la misma del PDF, el Word, el Excel
//! o el pin de Office: del tamano de un pin, se estira por los bordes, la
//! barra va fuera con el asa, el nombre con el recuadro del tipo, la
//! luna/sol, pantalla completa (F11; Esc vuelve), el pin y cerrar. Lo propio
//! de una pagina va en sus botones ([`botones`]): **recargar**, **exportar**
//! (el componente comun) y **abrir en el navegador**. El nombre, como en el
//! pin de Office, es «Abrir con…».
//!
//! Va en su propio hilo ([`lanzar`]): antes corria en el del chat y lo
//! dejaba quieto mientras la pagina estaba abierta.
//!
//! # Lo que resuelve
//!
//! Estos HTML los genera PinDesk y traen su propio boton de guardar. Abiertos
//! en un navegador, ese boton DESCARGA una copia a la carpeta de descargas y
//! el fichero del chat se queda como estaba: «no quiero que se descargue
//! sino que se guarde directamente en el mismo chat, no como nuevo sino como
//! el mismo archivo».
//!
//! Aqui se guarda encima del mismo fichero, por dos caminos que trae
//! `pindesk-web`: el puente `PixPinVisor.guardar(nombre, base64)` —el mismo
//! nombre que en Android, asi que las paginas ya saben llamarlo— y, para las
//! que no lo conocen, la descarga interceptada.
//!
//! Este modulo no lleva `unsafe`: la ventana y el WebView2 los manejan
//! `pindesk-shell` y `pindesk-web`.

#![forbid(unsafe_code)]

pub mod capa_web;
pub mod riel;

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use anyhow::{Context, Result};
use pindesk_render::icono::material;
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_store::Catalogo;

use crate::lector_pin::{AccionPin, BotonLector, PinLector};

/// **La memoria del navegador de un visor al minimizarlo y al volver**
/// (9-nov-2026): minimizado se le pide poca (`pindesk_web::pedir_memoria`,
/// el nivel bajo de WebView2) y al volver la normal. Solo eso: ocultar el
/// WebView2 lo lleva quien lleva su visibilidad. Va en cada vuelta del
/// bucle del visor; minimizar y restaurar mandan mensajes a la ventana, asi
/// que la vuelta llega.
#[derive(Default)]
pub(crate) struct MemoriaAlMinimizar {
    minimizada: bool,
}

impl MemoriaAlMinimizar {
    /// Una vuelta: si cambio, `pedir(poca)` (la del visor que sea).
    pub(crate) fn vuelta(&mut self, minimizada: bool, pedir: impl FnOnce(bool) -> bool) {
        if minimizada != self.minimizada {
            self.minimizada = minimizada;
            pedir(minimizada);
        }
    }
}

/// Si este fichero se abre con el visor propio.
pub fn se_abre(nombre: &str) -> bool {
    Path::new(nombre)
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("html") || e.eq_ignore_ascii_case("htm"))
}

/// Los botones propios de la barra.
pub const RECARGAR: u8 = 0;
pub const EXPORTAR: u8 = 1;
pub const NAVEGADOR: u8 = 2;

/// **Lo que lleva la barra de una pagina**, entre el nombre y la luna/sol:
/// recargar (lo que otro programa cambio en el fichero), exportar (HTML, PDF,
/// el original, `.pindesk`) y abrir en el navegador. Sin «Copiar»: Ctrl+C
/// copia dentro de la pagina.
pub fn botones() -> Vec<BotonLector> {
    vec![
        BotonLector {
            id: RECARGAR,
            icono: &material::REPLAY,
            encendido: false,
        },
        BotonLector {
            id: EXPORTAR,
            icono: &material::IOS_SHARE,
            encendido: false,
        },
        BotonLector {
            id: NAVEGADOR,
            icono: &material::PUBLIC,
            encendido: false,
        },
    ]
}

/// **El globo de cada boton propio**: su nombre y su tecla.
pub fn pistas(textos: &Catalogo) -> Vec<(u8, String)> {
    vec![
        (RECARGAR, textos.t("web-recargar")),
        (EXPORTAR, textos.t("web-exportar")),
        (NAVEGADOR, textos.t("web-navegador")),
    ]
}

/// El fondo mientras la pagina carga: el de una pagina sin estilo (blanco)
/// o, en oscuro, el de las de PinDesk.
pub fn fondo(oscuro: bool) -> (u8, u8, u8) {
    if oscuro {
        crate::aurora_web::fondo_de_noche((0x1e, 0x1e, 0x20))
    } else {
        (0xff, 0xff, 0xff)
    }
}

/// El titulo de la ventana (la barra de tareas, Alt+Tab).
pub fn titulo_de_ventana(nombre_fichero: &str) -> String {
    format!("{nombre_fichero} — PinDesk")
}

/// **Abre `ruta` en el visor, en su propio hilo**: quien lo pide (el chat)
/// sigue a lo suyo. Sin el runtime de WebView2 no hay visor y se abre con el
/// navegador, como hasta ahora (no se instala nada a espaldas del usuario);
/// tambien si el visor no llega a abrirse. Si la pagina se guardo, el chat se
/// relee y ensena lo nuevo sin que el usuario toque nada.
pub fn lanzar(idioma: pindesk_store::Idioma, ruta: &Path) {
    if !pindesk_web::VisorHtml::hay_runtime() {
        tracing::info!("sin el runtime de WebView2: el html, al navegador");
        abrir_fuera(ruta);
        return;
    }
    let ruta = ruta.to_path_buf();
    let lanzado = std::thread::Builder::new()
        .name("visor-html".into())
        .spawn(move || {
            tracing::info!(ruta = %ruta.display(), "visor de HTML: hilo en marcha");
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let textos = Catalogo::nuevo(idioma);
            let hecho = abrir(&textos, &ruta);
            tracing::info!(ok = hecho.is_ok(), "visor de HTML: hilo acabando");
            match hecho {
                Ok(true) => {
                    tracing::info!(ruta = %ruta.display(), "html guardado desde el visor");
                    crate::ventana_chat::refrescar();
                }
                Ok(false) => {}
                Err(e) => {
                    tracing::warn!(?e, "sin visor de HTML propio; se abre fuera");
                    abrir_fuera(&ruta);
                }
            }
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el hilo del visor de HTML");
    }
}

/// Con el navegador (lo que Windows tenga para `.html`).
fn abrir_fuera(ruta: &Path) {
    if let Err(e) = pindesk_shell::abrir::abrir(ruta) {
        tracing::warn!(?e, ruta = %ruta.display(), "no se pudo abrir el html fuera");
    }
}

/// Abre `ruta` en el visor y no vuelve hasta que se cierra.
///
/// Devuelve si el fichero se guardo alguna vez. `Err` si no se pudo abrir
/// (quien llama lo abre en el navegador).
pub fn abrir(textos: &Catalogo, ruta: &Path) -> Result<bool> {
    let inicio = Instant::now();
    // Una pagina hecha de otro fichero (un cronograma o un presupuesto de
    // obra, `visor_obra`) se lee en nombre de ese: su nombre y su tipo en la
    // barra, y «Abrir con…», «Guardar» y exportar el original van con el.
    let original =
        pindesk_proyecto::anotado::original_de(ruta).unwrap_or_else(|| ruta.to_path_buf());
    let nombre_fichero = pindesk_docs::nombre(&original);
    let nombre = crate::lector_pin::nombre_limpio(&pindesk_docs::sin_extension(&nombre_fichero));
    let (area_pin, _) = crate::lector_pin::area_inicial();
    // La escala del monitor donde nace, no la del principal (8-dic-2026).
    let mut escala = pindesk_shell::overlay::escala_por_cien_en(area_pin);
    let e = escala as f32 / 100.0;
    // Abierto de fuera (de paso): «Guardar» en un chat.
    let de_paso = crate::oscuro::ubicacion()
        .is_some_and(|u| crate::guardar_de_paso::es_de_paso(u.raiz(), &original));
    let mut pin = PinLector::nuevo(area_pin, e)
        .con_extension(&pindesk_docs::extension(&nombre_fichero))
        .con_guardar(de_paso)
        // Y la pastilla de arriba («Abrir con otra aplicación»...).
        .con_paso(Some(&original));
    // Llana y no «normal»: la normal lleva `WS_EX_NOREDIRECTIONBITMAP`, que
    // es lo que quiere Direct2D y lo que ESTORBA a un WebView2 metido dentro.
    // Con ella el desplazamiento de la pagina iba a tirones.
    tracing::info!(escala, "visor de HTML: creando la ventana");
    let mut ventana = VentanaOverlay::nueva_llana(pin.area, &titulo_de_ventana(&nombre_fichero))
        .context("no se pudo abrir la ventana del visor de HTML")?;
    pin.al_nacer(&ventana);
    // Llevada a otro monitor, con la escala de Windows de ese monitor (la
    // pagina la sigue sola: WebView2 mira el DPI de su ventana).
    pin.seguir_dpi(&ventana);
    ventana.mostrar();
    ventana.enfocar();
    let hwnd = ventana.handle().0 as isize;
    pindesk_web::pintar_fondo(hwnd, fondo(pin.oscuro()));
    tracing::info!(
        ms = inicio.elapsed().as_millis() as u64,
        "visor de HTML: a la vista"
    );

    // La barra: sin GPU no la hay, pero la pagina se ve igual (y Esc cierra).
    let recursos = crate::overlay::Recursos::nuevos()
        .map_err(|e| tracing::warn!(?e, "visor de HTML sin barra"))
        .ok();
    let motor = recursos.as_ref().map(|r| r.motor());
    if let (Some(r), Some(m)) = (&recursos, &motor) {
        pin.crear_barra(m, &r.d3d(), &ventana);
    }
    tracing::info!(
        ms = inicio.elapsed().as_millis() as u64,
        barra = recursos.is_some(),
        "visor de HTML: barra hecha; pidiendo el WebView2"
    );
    let propios = botones();
    pin.poner_pistas(pistas(textos));
    // Pruebas (solo en debug): siempre encima, para fotografiar la pantalla
    // sin que otra ventana lo tape.
    #[cfg(debug_assertions)]
    if std::env::var_os("PINDESK_PRUEBA_ENCIMA").is_some() {
        pin.alternar_fijado(&ventana);
    }
    if let Some(m) = &motor {
        pin.actualizar(m, &nombre, &propios);
    }

    // Lo guardado y las teclas viajan de los avisos del WebView2 a este
    // bucle por celdas compartidas: los dos corren en el MISMO hilo (el
    // WebView2 entrega sus avisos en el bucle de mensajes), asi que basta
    // con `Rc<RefCell<…>>`.
    let recogido: Rc<RefCell<Vec<Vec<u8>>>> = Rc::new(RefCell::new(Vec::new()));
    let buzon = Rc::clone(&recogido);
    // Esc y F11 pulsados DENTRO de la pagina: el WebView2 se queda el
    // teclado, y sin este aviso no llegarian.
    let pulsadas: Rc<RefCell<Vec<u32>>> = Rc::new(RefCell::new(Vec::new()));
    let buzon_teclas = Rc::clone(&pulsadas);
    // **Una pagina con sus propios gestos** (un plano o un lienzo exportados
    // de PinDesk, o una que lo dice; Android v0.203): no se amplia como una
    // foto. Sin el zoom del WebView2 (Ctrl+rueda, el pellizco): la rueda y
    // los dedos son de la pagina, que acerca solo su lienzo.
    let gestos_propios = pindesk_ui::gestos_de_la_pagina::propios_de(ruta);
    if gestos_propios {
        tracing::info!("visor de HTML: la pagina lleva sus gestos; sin el zoom del navegador");
    }
    let visor = pindesk_web::VisorHtml::nuevo_con_gestos(
        ventana.handle(),
        pin.area_de_la_vista(),
        ruta,
        Box::new(move |bytes| buzon.borrow_mut().push(bytes)),
        Box::new(move |vk| buzon_teclas.borrow_mut().push(vk)),
        // Marcar el texto leyendo (2-nov-2026): resaltar, subrayar...
        // Con el estilo «Aurora», tambien su hoja para las paginas con su dia
        // y su noche (`aurora_web`).
        Some(&crate::aurora_web::guion_de_pagina(
            crate::marcas_web::GUION_PAGINA,
        )),
        gestos_propios,
    )
    .map_err(|e| anyhow::anyhow!("no se pudo abrir el visor de HTML: {e}"))?;
    // El modo oscuro de los visores (luna/sol, `crate::oscuro`): el de la
    // barra, que tambien avisa si cambia con el abierto.
    visor.poner_oscuro(pin.oscuro());
    tracing::info!(
        ms = inicio.elapsed().as_millis() as u64,
        "visor de HTML: pagina pedida"
    );

    // **El riel de los visores** (el marcador, el lapiz y el marco), en sus
    // ventanas por encima de la pagina: las marcas y la tinta, junto al html.
    let mut riel = match (&recursos, &motor) {
        (Some(r), Some(m)) => riel::RielDeLaVista::nuevo(
            Rc::clone(m),
            &r.d3d(),
            &ventana,
            riel::en_pantalla(pin.area, pin.area_de_la_vista()),
            escala,
            riel::Opciones {
                documento: Some(ruta.to_path_buf()),
                con_pagina: true,
                titulo: nombre.clone(),
                menu: false,
                maqueta: false,
                entero: Some(riel::Entero::Pagina(crate::marcos_doc::Entero::de_fichero(
                    ruta,
                ))),
                // Las pegatinas de comentario, sobre el texto de la pagina
                // (el de las marcas de texto).
                comentar: Some(pindesk_comentarios::ancla::SOBRE_HTML),
            },
            textos,
        ),
        _ => None,
    };

    // **Las marcas de texto** (2-nov-2026): las pone el guion de la pagina
    // (`marcas_web::GUION_PAGINA`); aqui, su fichero.
    let mut marcas = crate::marcas_web::MarcasDeLaPagina::abrir(
        Some(ruta),
        pindesk_docs::ancla_texto::SOBRE_HTML,
    );
    tracing::info!(
        ms = inicio.elapsed().as_millis() as u64,
        riel = riel.is_some(),
        "visor de HTML: riel y marcas listos; en su bucle"
    );
    let mut mirado = Instant::now();

    let mut area = pin.area;
    let mut guardados = 0usize;
    let mut vivo = true;
    let mut memoria = MemoriaAlMinimizar::default();
    // Una pagina con su dia y su noche (un cronograma o un presupuesto).
    let con_tema =
        std::fs::read_to_string(ruta).is_ok_and(|h| pindesk_cronogramas::pagina::tiene_tema(&h));
    let mut anotada = false;
    while vivo {
        pindesk_shell::overlay::bombear_pendientes();
        memoria.vuelta(ventana.minimizada(), |poca| visor.pedir_memoria(poca));
        let mut teclas: Vec<u32> = pulsadas.borrow_mut().drain(..).collect();
        // Lo que mando la pagina al riel: por donde va al desplazarse y las
        // teclas de los visores (I, M, A, Ctrl+M) pulsadas en ella.
        for m in visor.tomar_mensajes() {
            // El cronograma confirma un zoom (al quedarse quieto el
            // pellizco, Ctrl+rueda o los dos dedos; mientras, lo amplia el
            // solo) o pregunta el de ahora: el zoom de la pagina, el que el
            // riel ya sigue.
            if let Some(p) = pide_el_cronograma(&m) {
                // Una pagina con sus gestos no se amplia entera.
                if !gestos_propios {
                    match p {
                        PideElCronograma::Zoom(z) => visor.poner_zoom(z),
                        PideElCronograma::Hola => visor.ejecutar(
                            &format!("window.cronoVisor&&window.cronoVisor({})", visor.zoom()),
                            Box::new(|_| {}),
                        ),
                    }
                }
                continue;
            }
            if let Some(p) = crate::marcas_web::de_la_pagina_web(&m) {
                if let Some(js) = marcas.atender_web(p, textos) {
                    visor.ejecutar(&js, Box::new(|_| {}));
                }
                continue;
            }
            if let Some(r) = riel.as_mut() {
                match r.mensaje(&m, Some(&visor)) {
                    Some(riel::Pide::Teclado) => visor.enfocar(),
                    Some(riel::Pide::Tecla(vk)) => teclas.push(vk),
                    _ => {}
                }
            }
        }
        for (h, evento) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if let Some(r) = riel.as_mut()
                && r.es_suya(h)
            {
                match r.evento(h, &evento, Some(&visor), textos) {
                    riel::Pide::Teclado => visor.enfocar(),
                    riel::Pide::Tecla(vk) => teclas.push(vk),
                    riel::Pide::Nada => {}
                }
                continue;
            }
            if pin.es_de_la_barra(h) {
                let (accion, _) = pin.evento_barra(&evento, &mut ventana);
                match accion {
                    Some(AccionPin::Propio(RECARGAR)) => visor.recargar(),
                    Some(AccionPin::Propio(EXPORTAR)) => exportar(ruta, &original),
                    // Se abre fuera y el pin sigue: es una mirada en el
                    // navegador, no un cambio de visor.
                    Some(AccionPin::Propio(NAVEGADOR)) => abrir_fuera(ruta),
                    Some(AccionPin::Propio(_)) => {}
                    // «Abrir con…», como el pin de Office: elegida la app,
                    // el pin se cierra.
                    Some(AccionPin::Nombre) => {
                        if crate::abrir_con::abrir_con_o_avisar(ventana.handle(), &original, textos)
                        {
                            vivo = false;
                        }
                    }
                    Some(AccionPin::Guardar) => {
                        if let Some(u) = crate::oscuro::ubicacion()
                            && crate::guardar_de_paso::preguntar_y_guardar(
                                ventana.handle(),
                                u.raiz(),
                                &original,
                                crate::guardar_de_paso::Visor::Pagina,
                                &[],
                                textos,
                            )
                        {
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
            if h != ventana.handle() {
                continue;
            }
            if pin.evento_ventana(&evento, &mut ventana).consumido {
                continue;
            }
            match evento {
                EventoOverlay::Cerrar => vivo = false,
                // Ctrl+E: el «Exportar» comun, como el boton.
                EventoOverlay::Tecla {
                    vk: 0x45,
                    ctrl: true,
                    alt: false,
                    ..
                } => exportar(ruta, &original),
                // Ctrl+P con el teclado en la ventana: los marcos.
                EventoOverlay::Tecla {
                    vk: 0x50,
                    ctrl: true,
                    alt: false,
                    ..
                } if riel.as_ref().is_some_and(|r| r.hay_marcos()) => {
                    if let Some(r) = riel.as_mut() {
                        r.imprimir_marcos(Some(&visor));
                    }
                }
                // El teclado lo tenia la ventana (se toco su borde): la
                // tecla cuenta y el siguiente va ya a la pagina. Las de los
                // visores (I, A, M, Ctrl+M), al riel.
                EventoOverlay::Tecla {
                    vk,
                    ctrl,
                    alt: false,
                    ..
                } if riel.as_ref().is_some() => {
                    match riel.as_mut().and_then(|r| r.tecla(vk, ctrl, Some(&visor))) {
                        Some(riel::Pide::Tecla(v)) => teclas.push(v),
                        Some(riel::Pide::Teclado) => visor.enfocar(),
                        Some(riel::Pide::Nada) => {}
                        None => {
                            teclas.push(vk);
                            visor.enfocar();
                        }
                    }
                }
                EventoOverlay::Tecla { vk, .. } => {
                    teclas.push(vk);
                    visor.enfocar();
                }
                EventoOverlay::Pintar | EventoOverlay::CambioDpi => {
                    pindesk_web::pintar_fondo(hwnd, fondo(pin.oscuro()))
                }
                _ => {}
            }
        }
        // Esc y F11, vengan de la ventana o de la pagina: como en los demas
        // visores (`lector_pin::tecla`).
        for vk in teclas {
            // Ctrl+P con marcos, dentro de la pagina: imprimirlos en grupo.
            if vk == pindesk_web::CTRL_P {
                if let Some(r) = riel.as_mut() {
                    r.imprimir_marcos(Some(&visor));
                }
                continue;
            }
            // Esc con la tira de los marcadores abierta: solo la cierra.
            if vk == 0x1B && riel.as_mut().is_some_and(|r| r.soltar_esc()) {
                continue;
            }
            match crate::lector_pin::tecla(vk, pin.pantalla_completa) {
                Some(true) => vivo = false,
                Some(false) => pin.alternar_pantalla_completa(&mut ventana),
                None => {}
            }
        }
        if !vivo {
            break;
        }
        // Movida o estirada desde fuera (AltSnap, Win+flecha): el pin la sigue.
        pin.seguir_ventana(&mut ventana);
        if pin.area != area {
            area = pin.area;
            visor.redimensionar(pin.area_de_la_vista());
            pindesk_web::pintar_fondo(hwnd, fondo(pin.oscuro()));
        }
        // Otro monitor, otra escala: el riel la toma en `seguir`.
        escala = (pin.escala() * 100.0).round() as u32;
        // Mirando, desplazar la pagina aparta las barras (`barras_al_mover`).
        if let Some(r) = riel.as_mut() {
            r.apartar_al_mover(&mut pin, visor.zoom());
        }
        if let Some(m) = &motor
            && pin.actualizar(m, &nombre, &propios)
        {
            visor.poner_oscuro(pin.oscuro());
            pindesk_web::pintar_fondo(hwnd, fondo(pin.oscuro()));
        }
        // **Un cronograma que se empieza a anotar** pasa antes a su dibujo de
        // anotada (nada pegado al borde: lo anotado va en coordenadas del
        // documento), sin recargar: al soltar el lapiz no cambia nada y no
        // parpadea (Android v0.200).
        let anotando = riel.as_ref().is_some_and(|r| r.anotando_la_pagina());
        if anotando && !anotada && con_tema {
            visor.ejecutar("window.cronoAnotar&&window.cronoAnotar()", Box::new(|_| {}));
        }
        anotada = anotando;
        if let Some(r) = riel.as_mut() {
            r.seguir(
                riel::en_pantalla(pin.area, pin.area_de_la_vista()),
                escala,
                pin.fijado,
                pin.oscuro(),
            );
            r.seguir_barras(pin.por_cien_de_barras());
            // El riel se va y vuelve con la barra del pin.
            r.con_barras(pin.barra_a_la_vista());
            r.tic(Some(&visor));
            // Con marcos, Ctrl+P es suyo (y no la impresion de Edge).
            visor.tomar_ctrl_p(r.hay_marcos());
        }
        // Marcas que llegaron con la sincronizacion.
        if mirado.elapsed() >= std::time::Duration::from_secs(2) {
            mirado = Instant::now();
            if let Some(l) = marcas.mirar() {
                visor.ejecutar(
                    &crate::marcas_web::guion_recibir(&l, None),
                    Box::new(|_| {}),
                );
            }
        }
        // Lo que la pagina haya mandado guardar, al fichero del chat. Se
        // escribe aqui y no dentro del aviso del WebView2 para no tocar el
        // disco desde su reentrada.
        let pendientes: Vec<Vec<u8>> = recogido.borrow_mut().drain(..).collect();
        for bytes in pendientes {
            match escribir_encima(ruta, &bytes) {
                Ok(()) => {
                    guardados += 1;
                    tracing::info!(ruta = %ruta.display(), bytes = bytes.len(), "html guardado desde el visor");
                }
                Err(e) => tracing::warn!(?e, "no se pudo guardar el html"),
            }
        }
        // A dormir hasta que llegue algo, en vez de un `sleep` fijo: con 8 ms
        // de siesta cada vuelta, cada movimiento de rueda y cada pintado del
        // WebView2 esperaban su turno y la pagina se movia a tirones. Asi
        // vuelve en cuanto hay un mensaje, y en reposo no cuesta CPU. El tope
        // es la red para recoger lo que la pagina mande guardar y para que
        // la barra se vaya sola.
        let tope = if pin.quiere_reloj() { 50 } else { 100 };
        let tope = riel
            .as_ref()
            .and_then(|r| r.tope_ms())
            .map_or(tope, |t| t.min(tope));
        pindesk_shell::overlay::esperar_eventos(Some(tope));
    }
    tracing::info!("visor de HTML: cerrando");
    // Cerrar: se esconde ya (que se note al instante) y luego se suelta todo.
    // «En línea / Sin conexión» (`en_linea`): ya guardado lo del riel y
    // escondida la ventana, si se deja sin conexion se pregunta.
    let en_linea = riel.as_ref().and_then(|r| r.en_linea());
    if let Some(r) = riel.take() {
        r.cerrar();
    }
    drop(pin);
    ventana.ocultar();
    if let Some(n) = en_linea {
        n.al_cerrar(textos);
    }
    drop(visor);
    drop(ventana);
    tracing::info!("visor de HTML: cerrado");
    Ok(guardados > 0)
}

/// **Exportar la pagina**: ella misma (HTML), su PDF impreso por Edge, el
/// original (el `.html`, o el fichero del que se hizo la pagina) y el
/// `.pindesk`, con el componente comun.
fn exportar(ruta: &Path, original: &Path) {
    let Some(u) = crate::oscuro::ubicacion() else {
        return;
    };
    let titulo = pindesk_docs::sin_extension(&pindesk_docs::nombre(original));
    let mut x = crate::compartir::exportable::Exportable::nuevo(titulo.clone());
    x.raiz = Some(u.raiz().to_path_buf());
    x.original = Some(original.to_path_buf());
    let base = crate::compartir::nombre_de_fichero(&titulo);
    let (r1, b1) = (ruta.to_path_buf(), base.clone());
    x.propios.push(crate::compartir::exportable::Propio::nuevo(
        crate::compartir::WEB,
        "compartir-web",
        move |c| {
            // Entera y de dia (un cronograma o un presupuesto con su dia y su
            // noche); las demas, tal cual.
            let r = c.join(format!("{b1}.html"));
            match std::fs::read_to_string(&r1) {
                Ok(h) if pindesk_cronogramas::pagina::tiene_tema(&h) => {
                    std::fs::write(&r, pindesk_cronogramas::pagina::de_dia(&h))?
                }
                _ => {
                    std::fs::copy(&r1, &r)?;
                }
            }
            Ok(vec![r])
        },
    ));
    let r2 = ruta.to_path_buf();
    x.propios.push(crate::compartir::exportable::Propio::nuevo(
        crate::compartir::PDF,
        "compartir-pdf",
        move |c| {
            let r = c.join(format!("{base}.pdf"));
            // De dia y, un cronograma, entero en A3 apaisado.
            let html = pindesk_cronogramas::pagina::para_pdf(&std::fs::read_to_string(&r2)?);
            crate::timeline::exportar::a_pdf(&html, &r)
                .map_err(|e| anyhow::anyhow!("no se pudo imprimir el PDF: {e}"))?;
            Ok(vec![r])
        },
    ));
    crate::compartir::ventana::abrir(
        crate::compartir::idioma_de(&u),
        u,
        crate::compartir::Cosa::Visor(x),
    );
}

/// **Lo que pide un cronograma** (`pindesk_cronogramas::pagina::ALEJAR`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PideElCronograma {
    /// `{"pixpin_crono":"zoom","z":0.5}`: poner el zoom de la pagina a ese,
    /// ya acotado a lo que deja el navegador
    /// (`pindesk_cronogramas::vista::zoom_del_navegador`).
    Zoom(f64),
    /// `{"pixpin_crono":"hola"}`: que le digan el zoom de ahora
    /// (`cronoVisor(z)`).
    Hola,
}

/// Lo que pide un cronograma en `m`; lo demas, `None`.
pub fn pide_el_cronograma(m: &str) -> Option<PideElCronograma> {
    let v: serde_json::Value = serde_json::from_str(m).ok()?;
    match v.get("pixpin_crono")?.as_str()? {
        "zoom" => pindesk_cronogramas::vista::zoom_del_navegador(v.get("z")?.as_f64()?)
            .map(PideElCronograma::Zoom),
        "hola" => Some(PideElCronograma::Hola),
        _ => None,
    }
}

/// Escribe `bytes` sobre `ruta` sin dejarla a medias.
///
/// Fichero temporal y renombrado, como Android (`VisorHtmlActivity.kt`
/// escribe `.tmp` y hace `renameTo`): un corte a mitad de la escritura
/// dejaria el html del usuario partido, y eso es trabajo suyo.
fn escribir_encima(ruta: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temporal = ruta.with_extension("pixpin-tmp");
    std::fs::write(&temporal, bytes)?;
    // En Windows `rename` falla si el destino existe: se quita antes. Entre
    // las dos llamadas el fichero no esta, pero el contenido bueno ya esta
    // escrito en el temporal y no se pierde nada.
    let _ = std::fs::remove_file(ruta);
    std::fs::rename(&temporal, ruta)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_abre_htmls() {
        assert!(se_abre("informe.html"));
        assert!(se_abre("INFORME.HTM"));
        // Caso negativo: lo demas sigue abriendose con su aplicacion.
        assert!(!se_abre("plano.pdf"));
        assert!(!se_abre("html"));
        assert!(!se_abre("pagina.html.txt"));
    }

    #[test]
    fn la_barra_de_una_pagina_es_la_comun_con_recargar_exportar_y_navegador() {
        let ids: Vec<u8> = botones().iter().map(|b| b.id).collect();
        assert_eq!(ids, vec![RECARGAR, EXPORTAR, NAVEGADOR]);
        // La disposicion entera: la de todos los visores, con luna/sol.
        assert_eq!(
            crate::lector_pin::disposicion("informe", "html", &botones(), true),
            [
                "asa", "nombre", "propio:0", "propio:1", "propio:2", "oscuro", "pantalla", "fijar",
                "cerrar"
            ]
        );
        // Casos negativos: nada encendido al abrir, y ni editar ni copiar
        // (la pagina se edita y se copia dentro).
        assert!(botones().iter().all(|b| !b.encendido));
        assert!(
            !botones()
                .iter()
                .any(|b| std::ptr::eq(b.icono, &material::EDIT)
                    || std::ptr::eq(b.icono, &material::CONTENT_COPY))
        );
    }

    #[test]
    fn cada_boton_propio_tiene_su_globo_en_los_dos_idiomas() {
        for idioma in [
            pindesk_store::Idioma::Espanol,
            pindesk_store::Idioma::Ingles,
        ] {
            let t = Catalogo::nuevo(idioma);
            let p = pistas(&t);
            // Uno por boton, con su texto de verdad (no la clave sin traducir).
            assert_eq!(
                p.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
                botones().iter().map(|b| b.id).collect::<Vec<_>>()
            );
            assert!(
                p.iter()
                    .all(|(_, s)| !s.is_empty() && !s.starts_with("web-")),
                "{p:?}"
            );
        }
        // Y el de exportar lleva su tecla.
        assert!(
            pistas(&Catalogo::nuevo(pindesk_store::Idioma::Espanol))[1]
                .1
                .contains("Ctrl+E")
        );
    }

    #[test]
    fn el_titulo_lleva_el_fichero_y_el_fondo_sigue_al_tema() {
        assert_eq!(titulo_de_ventana("informe.html"), "informe.html — PinDesk");
        assert_ne!(fondo(true), fondo(false));
        // Caso negativo: en claro no se pinta oscuro (una pagina sin estilo
        // es blanca y saldria un fogonazo).
        assert_eq!(fondo(false), (0xff, 0xff, 0xff));
    }

    #[test]
    fn el_cronograma_pide_su_zoom() {
        use PideElCronograma::{Hola, Zoom};
        assert_eq!(
            pide_el_cronograma(r#"{"pixpin_crono":"zoom","z":1.25}"#),
            Some(Zoom(1.25))
        );
        // Acotado a lo que deja el navegador.
        assert_eq!(
            pide_el_cronograma(r#"{"pixpin_crono":"zoom","z":40}"#),
            Some(Zoom(5.0))
        );
        assert_eq!(
            pide_el_cronograma(r#"{"pixpin_crono":"zoom","z":0.01}"#),
            Some(Zoom(0.25))
        );
        assert_eq!(pide_el_cronograma(r#"{"pixpin_crono":"hola"}"#), Some(Hola));
        // Caso negativo: lo de otros, un zoom que no es y el relativo de
        // antes.
        assert_eq!(pide_el_cronograma(r#"{"pixpin_riel":"sitio","x":1}"#), None);
        assert_eq!(
            pide_el_cronograma(r#"{"pixpin_crono":"zoom","z":-1}"#),
            None
        );
        assert_eq!(
            pide_el_cronograma(r#"{"pixpin_crono":"zoom","f":1.1}"#),
            None
        );
        assert_eq!(pide_el_cronograma("no es json"), None);
    }

    #[test]
    fn guardar_deja_el_fichero_entero_y_no_deja_restos() {
        let dir = std::env::temp_dir().join(format!("pixpin-visor-html-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let ruta = dir.join("pagina.html");
        std::fs::write(&ruta, b"<html>viejo</html>").unwrap();

        escribir_encima(&ruta, b"<html>nuevo y mas largo</html>").unwrap();
        assert_eq!(
            std::fs::read(&ruta).unwrap(),
            b"<html>nuevo y mas largo</html>"
        );
        // El temporal no se queda por ahi: si se quedara, la carpeta del
        // proyecto acabaria llena de `.pixpin-tmp`.
        assert!(!ruta.with_extension("pixpin-tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod latencia {
    /// **Latencia hasta lo primero visible** del visor de HTML y del de
    /// Markdown, como los abre PinDesk. Abre ventanas de verdad unos segundos:
    /// solo a mano,
    /// `cargo test -p pindesk --bin pindesk latencia_de_los_visores_web -- --ignored --nocapture --test-threads=1`.
    #[test]
    #[ignore = "abre ventanas; mide la latencia a mano"]
    fn latencia_de_los_visores_web() {
        let _ = tracing_subscriber::fmt()
            .with_writer(std::io::stderr)
            .try_init();
        use std::time::Duration;
        let d = std::env::temp_dir().join(format!("pixpin-latencia-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let idioma = pindesk_store::Idioma::Espanol;
        // (Como la app: el navegador ya en marcha antes de abrir nada.)
        if std::env::var_os("PINDESK_PRECALENTAR").is_some() {
            pindesk_web::precalentar();
            std::thread::sleep(Duration::from_secs(3));
        }
        for vuelta in 0..3 {
            let html = d.join(format!("informe{vuelta}.html"));
            std::fs::write(
                &html,
                "<!doctype html><html><body><h1>Informe</h1><p>Hola</p></body></html>",
            )
            .unwrap();
            let r = html.clone();
            std::thread::spawn(move || {
                let _com = pindesk_shell::ComDelHilo::iniciar();
                let textos = pindesk_store::Catalogo::nuevo(idioma);
                let _ = super::abrir(&textos, &r);
            });
            let t = pindesk_web::esperar_visible(
                &super::titulo_de_ventana(&format!("informe{vuelta}.html")),
                Duration::from_secs(5),
            );
            eprintln!("vuelta {vuelta}: html visible en {t:?}");
            std::thread::sleep(Duration::from_millis(2500));
            let md = d.join(format!("prueba{vuelta}.md"));
            std::fs::write(&md, "# Prueba\n\nHola **mundo**\n\n- [ ] una\n").unwrap();
            let ub = pindesk_store::Ubicacion::Portable { raiz: d.clone() };
            crate::notas_md::abrir(idioma, ub, crate::notas_md::Destino::Fichero { ruta: md });
            let t = pindesk_web::esperar_visible(
                &format!("prueba{vuelta}.md — PinDesk"),
                Duration::from_secs(10),
            );
            eprintln!("vuelta {vuelta}: md visible en {t:?}");
            std::thread::sleep(Duration::from_millis(2500));
        }
    }

    /// La ventana del pin de ahora y su barra encima, a PNG.
    fn foto(nombre: &str) {
        let (area, _) = crate::lector_pin::area_inicial();
        let d = pindesk_capture::Dispositivo::nuevo().expect("GPU");
        let ms = pindesk_capture::enumerar_monitores().expect("monitores");
        let m = *ms.principal().expect("monitor");
        let e = m.escala_por_cien as f32 / 100.0;
        let arriba = ((60.0 * e) as i32).min(area.y - m.area.y).max(0);
        let region = pindesk_geom::Rect {
            x: area.x,
            y: area.y - arriba,
            ancho: area.ancho,
            alto: area.alto + arriba as u32,
        };
        let region = region.interseccion(m.area).expect("en su monitor");
        let foto = pindesk_capture::capturar_monitor(&d, m.id, m.area).expect("captura");
        let img = pindesk_capture::a_imagen(&d, &foto.recortar(&d, region).expect("recorte"))
            .expect("imagen");
        let carpeta = std::env::var_os("PINDESK_MUESTRAS")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let salida = carpeta.join(format!("visor-{nombre}.png"));
        std::fs::write(
            &salida,
            pindesk_codec::imagen::codificar_png(&img).expect("png"),
        )
        .expect("guardar");
        println!("{}", salida.display());
    }

    /// **Como se ven** el visor de Markdown y el de HTML como pin, en claro
    /// y en oscuro (la luna/sol no se guarda: en las pruebas no hay datos).
    /// Abre ventanas y fotografia su sitio en la pantalla: solo a mano,
    /// `PINDESK_MUESTRAS=<carpeta> cargo test -p pindesk --bin pindesk foto_de_los_visores_web -- --ignored --nocapture`.
    #[test]
    #[ignore = "abre ventanas y fotografia la pantalla; a mano"]
    fn foto_de_los_visores_web() {
        let _ = tracing_subscriber::fmt()
            .with_writer(std::io::stderr)
            .try_init();
        use std::time::Duration;
        let d = std::env::temp_dir().join(format!("pixpin-foto-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let idioma = pindesk_store::Idioma::Espanol;
        let html = "<!doctype html><html><head><style>@media (prefers-color-scheme: dark){body{background:#1e1e20;color:#eee}}</style></head><body><h1>Informe de obra</h1><p>Avance del 62 %.</p></body></html>";
        let md = "# Visita de obra\n\nLa losa ya esta **hormigonada**.\n\n- [x] encofrado\n- [ ] curado\n\n> Revisar juntas el lunes.\n";
        for (k, oscuro) in [false, true].into_iter().enumerate() {
            if oscuro != crate::oscuro::activo() {
                crate::oscuro::alternar();
            }
            let tema = if oscuro { "oscuro" } else { "claro" };
            let ruta = d.join(format!("Visita{k}.md"));
            std::fs::write(&ruta, md).unwrap();
            crate::notas_md::abrir(
                idioma,
                pindesk_store::Ubicacion::Portable { raiz: d.clone() },
                crate::notas_md::Destino::Fichero { ruta },
            );
            std::thread::sleep(Duration::from_millis(2500));
            foto(&format!("md-{tema}"));
            let r = d.join(format!("Informe{k}.html"));
            std::fs::write(&r, html).unwrap();
            std::thread::spawn(move || {
                let _com = pindesk_shell::ComDelHilo::iniciar();
                let _ = super::abrir(&pindesk_store::Catalogo::nuevo(idioma), &r);
            });
            std::thread::sleep(Duration::from_millis(2500));
            foto(&format!("html-{tema}"));
        }
    }

    /// **El riel sobre una pagina**, para fotografiarlo desde fuera: abre
    /// `PINDESK_RIEL_MUESTRA` (un `.html` en el visor, un `.md` en el lector de
    /// notas) y espera medio minuto; quien lo lanzo fotografia sus ventanas y
    /// lo cierra. Con `PINDESK_RIEL_LAPIZ`, el lapiz nace pulsado. A mano:
    /// `PINDESK_RIEL_MUESTRA=<fichero> cargo test -p pindesk --bin pindesk muestra_del_riel_web -- --ignored`.
    #[test]
    #[ignore = "abre ventanas; para las fotos del riel, a mano"]
    fn muestra_del_riel_web() {
        let _ = tracing_subscriber::fmt()
            .with_writer(std::io::stderr)
            .try_init();
        let Some(ruta) = std::env::var_os("PINDESK_RIEL_MUESTRA").map(std::path::PathBuf::from)
        else {
            return;
        };
        let idioma = pindesk_store::Idioma::Espanol;
        // Con `PINDESK_RIEL_OSCURO`, en oscuro (para ver que se imprime en claro).
        if std::env::var_os("PINDESK_RIEL_OSCURO").is_some() != crate::oscuro::activo() {
            crate::oscuro::alternar();
        }
        if super::se_abre(&pindesk_docs::nombre(&ruta)) {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let _ = super::abrir(&pindesk_store::Catalogo::nuevo(idioma), &ruta);
        } else {
            let raiz = ruta.parent().expect("carpeta").to_path_buf();
            crate::notas_md::abrir(
                idioma,
                pindesk_store::Ubicacion::Portable { raiz },
                crate::notas_md::Destino::Fichero { ruta },
            );
            std::thread::sleep(std::time::Duration::from_secs(30));
        }
    }
}
