//! **La ventana de la bandeja**: la bandeja temporal sola, sin visor, en
//! una columna pegada al lado derecho del monitor del raton, siempre encima
//! y sin boton en la barra de tareas (como la Salida).
//!
//! Se abre con `Ctrl+Alt+B` (el comando `bandeja-temporal`, se cambia en
//! Ajustes como los demas) o con el boton de la barra de los visores. Una
//! sola a la vez: pedirla otra vez la trae delante.
//!
//! - **Soltar encima** cualquier cosa (ficheros, carpetas, imagenes, textos)
//!   la guarda; mientras pasa por encima, la columna se resalta.
//! - **Arrastrar una fila** la saca a otra aplicacion; un clic la abre; el
//!   clic derecho, su menu (`super::menu_de_fila`).
//! - **«⋯»**: vaciar el historial y abrir su carpeta. La cabecera la mueve;
//!   `Esc` o la X la cierran.
//!
//! - **Dos secciones**: «Historial · n» (lo guardado) y «Marcos · n» (los
//!   marcos de los visores por documento, `super::marcos`), con los mismos
//!   gestos; los marcos no se quitan aqui (se quitan en su visor).
//!
//! Donde va cada cosa, puro: `pindesk_ui::lista_de_la_bandeja`.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use pindesk_geom::{Punto, Rect};
use pindesk_render::icono::material as mi;
use pindesk_render::{Pintor, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, FormaCursorWin, VentanaOverlay};
use pindesk_store::Catalogo;
use pindesk_ui::lista_de_la_bandeja::{self as lista, Lista, Zona};
use pindesk_ui::lista_de_marcos::{Caja, UMBRAL_DE_ARRASTRE};
use windows::Win32::Foundation::HWND;

use super::Fila;
use super::fila::{self, Miniaturas};
use crate::overlay::Recursos;
use crate::v2;
use crate::ventanita::Botones;

const VK_ESCAPE: u32 = 0x1B;
const VK_SUPR: u32 = 0x2E;
const AVISO: Duration = Duration::from_millis(2_500);
const MENU_VACIAR: u32 = 1;
const MENU_CARPETA: u32 = 2;

/// La ventana abierta (su `hwnd`; -1 mientras nace) y si la piden delante.
static ABIERTA: Mutex<Option<isize>> = Mutex::new(None);
static TRAER: AtomicBool = AtomicBool::new(false);
static CERRAR: AtomicBool = AtomicBool::new(false);

/// Si la ventana esta abierta (o naciendo).
pub(crate) fn abierta() -> bool {
    ABIERTA.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// **Cierra la ventana**, si esta abierta (otro clic en la pestana).
pub(crate) fn cerrar() {
    let h = *ABIERTA.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(h) = h {
        CERRAR.store(true, Ordering::Relaxed);
        if h > 0 {
            pindesk_shell::overlay::despertar(h);
        }
    }
}

/// **Abre la ventana de la bandeja**, o trae delante la que ya esta.
pub(crate) fn abrir() {
    {
        let mut a = ABIERTA.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(h) = *a {
            TRAER.store(true, Ordering::Relaxed);
            if h > 0 {
                pindesk_shell::overlay::despertar(h);
            }
            return;
        }
        *a = Some(-1);
    }
    CERRAR.store(false, Ordering::Relaxed);
    let lanzado = std::thread::Builder::new()
        .name("bandeja-ventana".into())
        .spawn(|| {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let textos = Catalogo::nuevo(crate::salida::idioma_actual());
            let mut e = Estado::default();
            if let Err(err) =
                crate::dispositivo_perdido::con_recursos("bandeja", |r| flotar(r, &textos, &mut e))
            {
                tracing::warn!(?err, "no se pudo abrir la bandeja");
            }
            *ABIERTA.lock().unwrap_or_else(|e| e.into_inner()) = None;
        });
    if let Err(err) = lanzado {
        *ABIERTA.lock().unwrap_or_else(|e| e.into_inner()) = None;
        tracing::warn!(?err, "no se pudo lanzar el hilo de la bandeja");
    }
}

#[derive(Default)]
struct Estado {
    /// Las filas de la seccion a la vista.
    filas: Vec<Fila>,
    /// 0, el historial; 1, los marcos.
    seccion: usize,
    historial: Vec<Fila>,
    marcos: Vec<Fila>,
    version: u64,
    minis: Miniaturas,
    desplazado: f32,
    raton: (f32, f32),
    /// Algo de fuera pasando por encima.
    soltando: bool,
    aviso: Option<(String, Instant)>,
    seleccion: lista::Seleccion,
    doble: lista::DobleClic,
}

impl Estado {
    fn avisar(&mut self, t: String) {
        self.aviso = Some((t, Instant::now()));
    }

    /// Pone a la vista las filas de su seccion.
    fn poner_seccion(&mut self) {
        self.filas = if self.seccion == 1 {
            self.marcos.clone()
        } else {
            self.historial.clone()
        };
        self.seleccion.retener(&super::claves(&self.filas));
    }

    /// Que filas son cabeceras de documento (para colocarlas).
    fn cabeceras(&self) -> Vec<bool> {
        self.filas.iter().map(|f| f.cabecera).collect()
    }
}

fn rf(c: Caja) -> RectF {
    RectF {
        x: c.x,
        y: c.y,
        ancho: c.ancho,
        alto: c.alto,
    }
}

fn flotar(recursos: &Recursos, textos: &Catalogo, e: &mut Estado) -> Result<()> {
    e.minis.soltar();
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let monitor = monitores
        .monitor_en(pindesk_shell::posicion_del_cursor())
        .or_else(|| monitores.principal())
        .context("sin monitor")?
        .to_owned();
    let area = monitor.area_trabajo;
    let s = monitor.escala_por_cien as f32 / 100.0;
    let w = (lista::ANCHO * s).round() as u32;
    let h = ((area.alto as f32 * 0.78).max(360.0 * s) as u32).min(area.alto);
    let margen = (16.0 * s) as i32;
    let mut marco = Rect {
        x: area.x + area.ancho as i32 - w as i32 - margen,
        y: area.y + (area.alto as i32 - h as i32) / 2,
        ancho: w,
        alto: h,
    };
    // Con la pestana del borde: junto a ella, a su altura.
    if let Some(p) = super::pestana::sitio() {
        let cy = p.y + p.alto as i32 / 2;
        marco.x = p.x - w as i32 - (8.0 * s) as i32;
        marco.y = (cy - h as i32 / 2).clamp(area.y, area.y + area.alto as i32 - h as i32);
    }
    let mut ventana = VentanaOverlay::nueva(marco).context("no se pudo abrir la bandeja")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(&motor, &recursos.d3d(), ventana.handle(), w, h)
        .context("sin superficie para la bandeja")?;
    ventana.mostrar();
    ventana.traer_encima();
    ventana.enfocar();
    ventana.aceptar_ficheros(true);
    let hwnd = ventana.handle();
    let con_ole = pindesk_shell::soltar_encima::aceptar_arrastre_de_fuera_con_todo(hwnd);
    let h_isize = hwnd.0 as isize;
    super::vigilar(h_isize);
    *ABIERTA.lock().unwrap_or_else(|e| e.into_inner()) = Some(h_isize);

    let mut botones: Botones<Zona> = Botones::default();
    e.raton = (-1.0, -1.0);
    let mut pulsado: Option<(Punto, Rect, Zona)> = None;
    let mut hay_que_pintar = true;
    let mut vivo = true;
    let mut tema_visto = crate::v2::tema::huella();
    let _despertador = crate::v2::tema::Despertador::nuevo(h_isize);
    let tam = (w as f32, h as f32);
    while vivo {
        if crate::v2::tema::cambio(&mut tema_visto) {
            hay_que_pintar = true;
        }
        if TRAER.swap(false, Ordering::Relaxed) {
            ventana.traer_encima();
            ventana.enfocar();
        }
        if CERRAR.swap(false, Ordering::Relaxed) {
            break;
        }
        let v = super::version();
        if v != e.version {
            e.version = v;
            e.historial = super::filas();
            e.marcos = super::marcos::filas(textos);
            e.poner_seccion();
            hay_que_pintar = true;
        }
        if e.minis.subir(&motor, &e.filas) {
            hay_que_pintar = true;
        }
        // Los marcos cambiados por fuera (como mucho cada pocos segundos).
        super::marcos::releer();
        pindesk_shell::overlay::bombear_pendientes();
        ventana.seguir_sitio(&mut marco);
        let l = Lista::colocar_con(tam, s, &e.cabeceras(), e.desplazado);
        let mut sacar: Option<usize> = None;
        let mut pulsar: Option<Zona> = None;
        let mut menu: Option<Zona> = None;
        for (hw, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if hw != hwnd {
                continue;
            }
            hay_que_pintar = true;
            let local = |p: Punto, m: Rect| ((p.x - m.x) as f32, (p.y - m.y) as f32);
            match ev {
                EventoOverlay::Cerrar => vivo = false,
                EventoOverlay::Tecla { vk: VK_ESCAPE, .. } => {
                    // Eligiendo, Esc deja de elegir; si no, cierra.
                    if e.seleccion.eligiendo() || e.seleccion.cuantas() > 0 {
                        e.seleccion.ninguna();
                    } else {
                        vivo = false;
                    }
                }
                EventoOverlay::Tecla { vk, ctrl: true, .. } if vk == u32::from(b'A') => {
                    e.seleccion.todas(&super::claves(&e.filas));
                }
                EventoOverlay::Tecla { vk, ctrl: true, .. } if vk == u32::from(b'C') => {
                    if let Some(t) = copiar_elegidas(e, textos) {
                        e.avisar(t);
                    }
                }
                EventoOverlay::Tecla { vk: VK_SUPR, .. } if e.seleccion.cuantas() > 0 => {
                    quitar_elegidas(e, textos);
                }
                EventoOverlay::RatonMovido(p) => {
                    e.raton = local(p, marco);
                    if let Some((desde, origen, zona)) = pulsado {
                        let (dx, dy) = ((p.x - desde.x) as f32, (p.y - desde.y) as f32);
                        let movido = (dx * dx + dy * dy).sqrt() > UMBRAL_DE_ARRASTRE * s;
                        match zona {
                            Zona::Cabecera if movido => {
                                marco = Rect {
                                    x: origen.x + p.x - desde.x,
                                    y: origen.y + p.y - desde.y,
                                    ..origen
                                };
                                ventana.mover(marco);
                                e.raton = local(p, marco);
                            }
                            Zona::Fila(k) if movido => {
                                sacar = Some(k);
                                pulsado = None;
                            }
                            _ => {}
                        }
                    }
                }
                EventoOverlay::BotonPulsado(p) => {
                    e.raton = local(p, marco);
                    pulsado = Some((p, marco, l.zona(e.raton)));
                    ventana.capturar_raton();
                }
                EventoOverlay::BotonSoltado(p) => {
                    e.raton = local(p, marco);
                    ventana.soltar_raton();
                    if let Some((_, _, zona)) = pulsado.take()
                        && l.zona(e.raton) == zona
                    {
                        pulsar = Some(zona);
                    }
                }
                EventoOverlay::BotonDerechoPulsado(p) => {
                    e.raton = local(p, marco);
                    menu = Some(l.zona(e.raton));
                }
                EventoOverlay::Rueda(d) => {
                    e.desplazado = l.rueda(e.desplazado, crate::lector::muescas(d), s);
                }
                EventoOverlay::FicherosEncima(_) => e.soltando = true,
                EventoOverlay::FicherosFuera => e.soltando = false,
                EventoOverlay::FicherosSoltados => {
                    e.soltando = false;
                    let rutas = pindesk_shell::overlay::ficheros_soltados();
                    if !rutas.is_empty() {
                        super::guardar_ficheros(rutas, pindesk_bandeja::Origen::Soltado);
                        e.avisar(textos.t("btemp-guardado"));
                    }
                }
                _ => {}
            }
        }
        match pulsar {
            Some(Zona::Cerrar) => vivo = false,
            Some(Zona::Mas) => menu = Some(Zona::Mas),
            Some(Zona::Fila(k)) => {
                if let Some(t) =
                    super::clic_en_fila(&mut e.seleccion, &mut e.doble, &e.filas, k, textos)
                {
                    e.avisar(t);
                }
            }
            Some(Zona::Boton(k)) => boton(e, k, hwnd, textos),
            Some(Zona::Seccion(k)) if k != e.seccion => {
                e.seccion = k;
                e.seleccion.ninguna();
                e.desplazado = 0.0;
                e.poner_seccion();
            }
            _ => {}
        }
        match menu {
            Some(Zona::Fila(k)) => {
                let varias = e
                    .filas
                    .get(k)
                    .map(|f| e.seleccion.las_de(f.clave(), &super::claves(&e.filas)))
                    .unwrap_or_default();
                if varias.len() > 1 {
                    let filas: Vec<Fila> = super::de_las_claves(&e.filas, &varias)
                        .into_iter()
                        .cloned()
                        .collect();
                    let refs: Vec<&Fila> = filas.iter().collect();
                    if let Some(t) = super::menu_de_varias(hwnd, &refs, textos) {
                        e.seleccion.ninguna();
                        e.avisar(t);
                    }
                } else if let Some(f) = e.filas.get(k).cloned()
                    && let Some(t) = super::menu_de_fila(hwnd, &f, textos)
                {
                    e.avisar(t);
                }
                hay_que_pintar = true;
            }
            Some(Zona::Boton(_) | Zona::Seccion(_)) => {}
            Some(_) => {
                if let Some(t) = menu_mas(hwnd, textos) {
                    e.avisar(t);
                }
                hay_que_pintar = true;
            }
            None => {}
        }
        if !vivo {
            break;
        }
        if let Some(k) = sacar
            && let Some(f) = e.filas.get(k)
        {
            // `DoDragDrop` lleva el raton el solo. Una de las elegidas se
            // lleva todas, en un solo arrastre.
            ventana.soltar_raton();
            let claves = e.seleccion.las_de(f.clave(), &super::claves(&e.filas));
            let filas: Vec<Fila> = super::de_las_claves(&e.filas, &claves)
                .into_iter()
                .cloned()
                .collect();
            let refs: Vec<&Fila> = filas.iter().collect();
            if super::sacar_filas(&refs) {
                e.avisar(textos.t("btemp-soltado"));
            }
            hay_que_pintar = true;
        }
        if e.aviso.as_ref().is_some_and(|(_, t)| t.elapsed() > AVISO) {
            e.aviso = None;
            hay_que_pintar = true;
        }
        ventana.poner_cursor(match l.zona(e.raton) {
            Zona::Cabecera => FormaCursorWin::Mover,
            Zona::Fila(k) if e.filas.get(k).is_some_and(|f| !f.cabecera) => FormaCursorWin::Giro,
            _ => FormaCursorWin::Flecha,
        });
        if hay_que_pintar {
            hay_que_pintar = false;
            let l = Lista::colocar_con(tam, s, &e.cabeceras(), e.desplazado);
            e.desplazado = e.desplazado.min(l.desplazado_maximo());
            if let Ok(destino) = superficie.empezar(&motor) {
                let _ = motor.dibujar(&destino, |p: &Pintor| {
                    p.limpiar_transparente();
                    pintar(p, &l, e, &mut botones, textos, s, con_ole);
                });
                let _ = superficie.presentar();
            }
        }
        pindesk_shell::overlay::esperar_eventos(Some(if e.aviso.is_some() { 200 } else { 1000 }));
    }
    pindesk_shell::soltar_encima::dejar_arrastre_de_fuera(hwnd);
    super::dejar_de_vigilar(h_isize);
    ventana.ocultar();
    Ok(())
}

/// Copia las elegidas (o nada). Devuelve el aviso.
fn copiar_elegidas(e: &mut Estado, textos: &Catalogo) -> Option<String> {
    let claves = e.seleccion.en_orden(&super::claves(&e.filas));
    let filas = super::de_las_claves(&e.filas, &claves);
    if filas.is_empty() || !super::copiar_filas(&filas) {
        return None;
    }
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("n", filas.len());
    Some(textos.t_args("btemp-copiadas-n", &a))
}

fn quitar_elegidas(e: &mut Estado, textos: &Catalogo) {
    // Los marcos se quitan en su visor.
    if e.seccion == 1 {
        return;
    }
    let claves = e.seleccion.en_orden(&super::claves(&e.filas));
    let filas = super::de_las_claves(&e.filas, &claves);
    if filas.is_empty() {
        return;
    }
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("n", filas.len());
    super::quitar_filas(&filas);
    e.seleccion.ninguna();
    e.avisar(textos.t_args("btemp-quitadas-n", &a));
}

/// **Un boton de la barra**: en reposo «Seleccionar», «Agrupar» y
/// «Limpiar»; eligiendo, «Copiar», «Quitar» y «Listo».
fn boton(e: &mut Estado, k: usize, hwnd: HWND, textos: &Catalogo) {
    if e.seleccion.eligiendo() {
        match k {
            0 => {
                if let Some(t) = copiar_elegidas(e, textos) {
                    e.avisar(t);
                }
            }
            1 => quitar_elegidas(e, textos),
            _ => e.seleccion.ninguna(),
        }
        return;
    }
    match k {
        0 => e.seleccion.casillas = true,
        1 if super::agrupar_encendido() => {
            let si = !super::agrupando();
            super::armar(si);
            e.avisar(textos.t(if si {
                "btemp-agrupando"
            } else {
                "btemp-sin-agrupar"
            }));
        }
        1 => e.avisar(textos.t("btemp-agrupar-apagado")),
        _ if e.seccion == 1 => {}
        _ => {
            if let Some(t) = super::preguntar_y_vaciar(hwnd, textos) {
                e.seleccion.ninguna();
                e.avisar(t);
            }
        }
    }
}

/// «⋯»: vaciar el historial y abrir la carpeta de la bandeja.
fn menu_mas(hwnd: HWND, textos: &Catalogo) -> Option<String> {
    let entradas = vec![
        (MENU_VACIAR, textos.t("btemp-vaciar"), true),
        (MENU_CARPETA, textos.t("btemp-abrir-carpeta"), true),
    ];
    match pindesk_shell::menu_llano_con(hwnd, &entradas)? {
        MENU_VACIAR => super::preguntar_y_vaciar(hwnd, textos),
        MENU_CARPETA => {
            super::abrir_carpeta();
            None
        }
        _ => None,
    }
}

fn pintar(
    p: &Pintor,
    l: &Lista,
    e: &Estado,
    botones: &mut Botones<Zona>,
    textos: &Catalogo,
    s: f32,
    con_ole: bool,
) {
    let t = v2::pal();
    botones.vaciar();
    botones.raton = e.raton;
    let todo = RectF {
        x: 0.0,
        y: 0.0,
        ancho: l.cabecera.ancho,
        alto: l.contenido.y + l.contenido.alto,
    };
    let radio = v2::RADIO_FLOTANTE * s;
    p.rellenar_redondeado(todo, radio, v2::velo(0.14));
    p.rellenar_redondeado(v2::geom::encoger(todo, 1.0 * s), radio - 1.0 * s, t.fondo);

    // La cabecera: el icono, «Bandeja · n», «⋯» y cerrar.
    let cab = rf(l.cabecera);
    let lado = 20.0 * s;
    let x0 = 14.0 * s;
    p.icono(
        &mi::INBOX,
        RectF {
            x: x0,
            y: cab.y + (cab.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        t.acento,
    );
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("n", e.historial.len());
    let titulo = textos.t_args("btemp-titulo-n", &a);
    let tam = v2::LETRA_TITULO_TARJETA * s;
    let (_, th) = p.medir_texto(&titulo, tam);
    let tx = x0 + lado + 8.0 * s;
    crate::lecciones::ui::negrita(
        p,
        &titulo,
        tx,
        cab.y + (cab.alto - th) / 2.0,
        tam,
        (l.mas.x - tx - 6.0 * s).max(0.0),
        t.texto,
    );
    v2::boton_icono(
        p,
        botones,
        rf(l.mas),
        Zona::Mas,
        &mi::MORE_VERT,
        false,
        false,
        s,
    );
    v2::boton_icono(
        p,
        botones,
        rf(l.cerrar),
        Zona::Cerrar,
        &mi::CLOSE,
        false,
        false,
        s,
    );

    // La barra de botones.
    let eligiendo = e.seleccion.eligiendo();
    let n = e.seleccion.cuantas();
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("n", n);
    let botones_de_la_barra: [(&pindesk_render::icono::Icono, String, bool, bool); 3] = if eligiendo
    {
        [
            (
                &mi::CONTENT_COPY,
                textos.t_args("btemp-copiar-n", &a),
                false,
                n > 0,
            ),
            (
                &mi::CLOSE,
                textos.t("btemp-quitar-corto"),
                false,
                n > 0 && e.seccion == 0,
            ),
            (&mi::CHECK, textos.t("btemp-listo"), false, true),
        ]
    } else {
        [
            (
                &mi::CHECKLIST,
                textos.t("btemp-seleccionar"),
                false,
                !e.filas.is_empty(),
            ),
            (
                &mi::PHOTO_LIBRARY,
                textos.t("btemp-agrupar"),
                super::agrupando(),
                super::agrupar_encendido(),
            ),
            (
                &mi::DELETE,
                textos.t("btemp-limpiar"),
                false,
                !e.filas.is_empty() && e.seccion == 0,
            ),
        ]
    };
    for (k, (icono, texto, activo, vivo)) in botones_de_la_barra.iter().enumerate() {
        boton_de_texto(
            p,
            botones,
            rf(l.botones[k]),
            Zona::Boton(k),
            icono,
            texto,
            *activo,
            *vivo,
            s,
        );
    }

    // Las dos secciones: «Historial · n» y «Marcos · n».
    let n_marcos = e.marcos.iter().filter(|f| !f.cabecera).count();
    for (k, (icono, clave, n)) in [
        (&mi::INBOX, "btemp-historial", e.historial.len()),
        (&mi::CROP_FREE, "marcos-panel-titulo", n_marcos),
    ]
    .into_iter()
    .enumerate()
    {
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("n", n);
        boton_de_texto(
            p,
            botones,
            rf(l.secciones[k]),
            Zona::Seccion(k),
            icono,
            &textos.t_args(clave, &a),
            e.seccion == k,
            true,
            s,
        );
    }

    // La pista o el aviso de lo hecho.
    let pista = rf(l.pista);
    let (linea, color) = match &e.aviso {
        Some((texto, _)) => (texto.clone(), t.verde),
        None => (textos.t("btemp-pista-clic"), t.gris),
    };
    p.texto_linea(
        &linea,
        pista.x + 4.0 * s,
        pista.y + 4.0 * s,
        v2::LETRA_SECUNDARIO * s,
        pista.ancho - 8.0 * s,
        color,
    );

    // Las filas, recortadas a lo de dentro; vacia, el hueco de soltar.
    let dentro = rf(l.contenido);
    if let Some(v) = l.vacia {
        let texto = textos.t(if e.seccion == 1 {
            "btemp-marcos-vacia"
        } else if con_ole {
            "btemp-vacia"
        } else {
            "btemp-vacia-ficheros"
        });
        fila::pintar_hueco(p, rf(v), &texto, e.soltando, s);
        return;
    }
    p.con_recorte(dentro, |p| {
        for (k, (c, f)) in l.filas.iter().zip(&e.filas).enumerate() {
            let c = rf(*c);
            if c.y > dentro.y + dentro.alto || c.y + c.alto < dentro.y {
                continue;
            }
            let marca = fila::Marca {
                encima: l.zona(e.raton) == Zona::Fila(k),
                elegida: (e.seleccion.eligiendo() || e.seleccion.casillas)
                    && e.seleccion.contiene(f.clave()),
                casilla: e.seleccion.casillas && !f.cabecera,
            };
            fila::pintar(p, c, f, &e.minis, marca, textos, s);
        }
    });
    if e.soltando {
        let r = v2::geom::encoger(dentro, 6.0 * s);
        p.rellenar_redondeado(r, 10.0 * s, t.velo(0.06));
        p.trazar_discontinuo(r, (1.6 * s).max(1.0), t.acento);
    }
}

/// Un boton de la barra: su icono y su texto en una pastilla. `activo`:
/// encendido (Agrupar armado); `vivo`: se puede pulsar.
#[allow(clippy::too_many_arguments)]
fn boton_de_texto(
    p: &Pintor,
    botones: &mut Botones<Zona>,
    c: RectF,
    que: Zona,
    icono: &pindesk_render::icono::Icono,
    texto: &str,
    activo: bool,
    vivo: bool,
    s: f32,
) {
    let t = v2::pal();
    let encima = vivo && botones.encima(c);
    let fondo = if activo {
        t.acento
    } else if encima {
        t.caja_encima
    } else {
        t.caja
    };
    p.rellenar_redondeado(c, c.alto / 2.0, fondo);
    let tinta = if activo {
        pindesk_render::Color::BLANCO
    } else if vivo {
        t.texto
    } else {
        t.gris
    };
    let lado = 15.0 * s;
    let tam = 11.5 * s;
    let (tw, th) = p.medir_texto(texto, tam);
    let hueco = 4.0 * s;
    let ancho = (lado + hueco + tw).min(c.ancho - 8.0 * s);
    let x = c.x + (c.ancho - ancho) / 2.0;
    p.icono(
        icono,
        RectF {
            x,
            y: c.y + (c.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        tinta,
    );
    p.texto_linea(
        texto,
        x + lado + hueco,
        c.y + (c.alto - th) / 2.0,
        tam,
        (c.x + c.ancho - 4.0 * s - (x + lado + hueco)).max(0.0),
        tinta,
    );
    if vivo {
        botones.zona(c, que);
    }
}
