//! **La mini carpeta de un ZIP del chat** (Android 0.236,
//! `guardados/zip/ZipActivity.kt`; el usuario: «si subo un zip, que se vea
//! como una mini carpeta»): su arbol de carpetas y archivos, para mirar, y
//! cada archivo se abre con su visor de siempre **con sus referencias** (lo
//! que el archivo pide esta sacado a su lado, en la cache: ver
//! `pindesk_docs::zip_carpeta`). No es un cuaderno: no se mezcla con ellos ni
//! se guarda nada que viaje. Un eTransmit de AutoCAD dice arriba su plano
//! principal.
//!
//! Ademas de lo de Android (alli el sistema guarda lo sacado), aqui cada
//! archivo se puede **guardar** donde se quiera (el boton de su fila) y el ZIP
//! entero **sacarse en una carpeta** («Sacar todo…»), con las mismas defensas:
//! nada sale de su carpeta, las bombas se paran y lo que va con contrasena no
//! se saca (se dice).
//!
//! Clic en una carpeta: entrar; Atras o Retroceso: subir; Esc: subir o
//! cerrar; la rueda: recorrer la lista.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use pindesk_docs::zip_carpeta::{self as zc, ArchivoZip, Entrada, Fallo, Limites};
use pindesk_geom::Punto;
use pindesk_render::icono::material as mi;
use pindesk_render::{Pintor, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, FormaCursorWin, VentanaOverlay};
use pindesk_store::{Catalogo, Idioma, Ubicacion};
use pindesk_ui::dialogo::{Caja, Paleta};

use crate::dialogo_pintado::{self as pieza, color, rect};
use crate::overlay::Recursos;

/// Lo que se puede pulsar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zona {
    Atras,
    Cerrar,
    SacarTodo,
    Principal,
    Fila(usize),
    Guardar(usize),
}

/// Los textos, ya traducidos.
struct Textos {
    carpeta: String,
    abriendo: String,
    plano_principal: String,
    omitidas: String,
    vacia: String,
    no_se_lee: String,
    con_contrasena: String,
    sacar_todo: String,
    hecho: String,
    t: Catalogo,
}

impl Textos {
    fn de(idioma: Idioma) -> Textos {
        let t = Catalogo::nuevo(idioma);
        let con = |clave: &str, var: &str| {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set(var, format!("{{{var}}}"));
            t.t_args(clave, &a)
        };
        Textos {
            carpeta: con("zip-carpeta", "n"),
            abriendo: t.t("zip-abriendo"),
            plano_principal: t.t("zip-plano-principal"),
            omitidas: con("zip-omitidas", "n"),
            vacia: t.t("zip-vacia"),
            no_se_lee: con("zip-no-se-lee", "motivo"),
            con_contrasena: t.t("zip-con-contrasena"),
            sacar_todo: t.t("zip-sacar-todo"),
            hecho: con("zip-sacado", "ruta"),
            t,
        }
    }

    /// Por que no se pudo, en el idioma.
    fn motivo(&self, f: &Fallo) -> String {
        let con_nombre = |clave: &str, n: &str| {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("nombre", n.to_string());
            self.t.t_args(clave, &a)
        };
        let m = match f {
            Fallo::Roto(_) => self.t.t("zip-motivo-roto"),
            Fallo::ConContrasena(n) => con_nombre("zip-motivo-contrasena", n),
            Fallo::Compresion(n) => con_nombre("zip-motivo-compresion", n),
            Fallo::DemasiadoGrande(_) => self.t.t("zip-motivo-grande"),
            Fallo::Disco(_) => self.t.t("zip-motivo-disco"),
        };
        self.no_se_lee.replace("{motivo}", &m)
    }
}

/// Lo que llega del hilo que saca.
enum Sacado {
    /// Lo sacado para abrirlo (y el nombre con que se abre).
    Abrir(PathBuf, String),
    /// Guardado o sacado todo: donde.
    Hecho(PathBuf),
    Fallo(Fallo),
}

/// Todo lo de la ventana menos la ventana.
struct Estado {
    zip: Option<ArchivoZip>,
    error: Option<String>,
    principal: Option<Entrada>,
    carpeta: String,
    hijos: Vec<Entrada>,
    desplazado: f32,
    raton: (f32, f32),
    encima: Option<Zona>,
    pulsado: Option<Zona>,
    sacando: Option<(Receiver<Sacado>, Instant)>,
    aviso: Option<(String, Instant)>,
    fin: bool,
    paleta: Paleta,
}

impl Estado {
    fn ir_a(&mut self, carpeta: String) {
        self.hijos = self
            .zip
            .as_ref()
            .map(|z| z.dentro_de(&carpeta))
            .unwrap_or_default();
        self.carpeta = carpeta;
        self.desplazado = 0.0;
    }

    fn subir(&mut self) -> bool {
        if self.carpeta.is_empty() {
            return false;
        }
        let arriba = self
            .carpeta
            .rsplit_once('/')
            .map_or(String::new(), |(p, _)| p.to_string());
        self.ir_a(arriba);
        true
    }
}

/// Las medidas de la ventana (logicas, por la escala).
const ANCHO: f32 = 520.0;
const ALTO: f32 = 600.0;
const CABECERA: f32 = 64.0;
const FILA: f32 = 52.0;
const PIE: f32 = 56.0;

/// **Abre la mini carpeta de `zip`** en su propio hilo. `nombre`: el que se
/// ve (el del mensaje).
pub fn lanzar(idioma: Idioma, ubicacion: Ubicacion, zip: &Path, nombre: &str) {
    let (zip, nombre) = (zip.to_path_buf(), nombre.to_string());
    let lanzado = std::thread::Builder::new()
        .name("carpeta-zip".into())
        .spawn(move || {
            // Los dialogos de guardar y de elegir carpeta son COM.
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let textos = Textos::de(idioma);
            let mut st = Estado {
                zip: None,
                error: None,
                principal: None,
                carpeta: String::new(),
                hijos: Vec::new(),
                desplazado: 0.0,
                raton: (0.0, 0.0),
                encima: None,
                pulsado: None,
                sacando: None,
                aviso: None,
                fin: false,
                paleta: Paleta::actual(),
            };
            match ArchivoZip::abrir(&zip, &Limites::default()) {
                Ok(z) => {
                    let cache = crate::plano_cad::cache_de_zip(ubicacion.raiz()).join("informes");
                    let informe = zc::informe_de_transmision(&z)
                        .and_then(|e| z.sacar(e, &cache, &Limites::default()).ok())
                        .and_then(|f| std::fs::read(f).ok())
                        .map(|b| zc::texto_de(&b));
                    st.principal = zc::plano_principal(&z, informe.as_deref()).cloned();
                    st.zip = Some(z);
                    st.ir_a(String::new());
                }
                Err(f) => st.error = Some(textos.motivo(&f)),
            }
            let hecho = crate::dispositivo_perdido::con_recursos("carpeta zip", |r| {
                if st.fin {
                    return Ok(());
                }
                abrir_ventana(r, idioma, &ubicacion, &nombre, &textos, &mut st)
            });
            if let Err(e) = hecho {
                tracing::warn!(?e, "carpeta zip: sin ventana, se abre con Windows");
                let _ = pindesk_shell::abrir::abrir(&zip);
            }
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar la carpeta zip");
    }
}

/// Donde va cada cosa, en pixeles de la ventana.
struct Disposicion {
    escala: f32,
    ventana: (f32, f32),
    atras: Caja,
    cerrar: Caja,
    lista: Caja,
    sacar_todo: Caja,
}

fn disponer(escala: f32) -> Disposicion {
    let (w, h) = (ANCHO * escala, ALTO * escala);
    let b = 36.0 * escala;
    let m = 14.0 * escala;
    Disposicion {
        escala,
        ventana: (w, h),
        atras: Caja::nueva(m, (CABECERA * escala - b) / 2.0, b, b),
        cerrar: Caja::nueva(w - m - b, (CABECERA * escala - b) / 2.0, b, b),
        lista: Caja::nueva(0.0, CABECERA * escala, w, h - (CABECERA + PIE) * escala),
        sacar_todo: Caja::nueva(
            w - m - 170.0 * escala,
            h - PIE * escala + 10.0 * escala,
            170.0 * escala,
            36.0 * escala,
        ),
    }
}

/// Las filas de la lista: la del plano principal (en la raiz) y las de lo
/// que hay en la carpeta, con su caja (ya desplazada).
fn filas(d: &Disposicion, st: &Estado) -> Vec<(Zona, Caja)> {
    let e = d.escala;
    let mut y = d.lista.y + 8.0 * e - st.desplazado;
    let mut v = Vec::new();
    if st.principal.is_some() && st.carpeta.is_empty() {
        v.push((
            Zona::Principal,
            Caja::nueva(12.0 * e, y, d.lista.ancho - 24.0 * e, 64.0 * e),
        ));
        y += 72.0 * e;
    }
    if st.zip.as_ref().is_some_and(|z| !z.omitidas.is_empty()) && st.carpeta.is_empty() {
        y += 24.0 * e;
    }
    for i in 0..st.hijos.len() {
        v.push((Zona::Fila(i), Caja::nueva(0.0, y, d.lista.ancho, FILA * e)));
        y += FILA * e;
    }
    v
}

fn alto_de_la_lista(d: &Disposicion, st: &Estado) -> f32 {
    filas(d, st).last().map_or(0.0, |(_, c)| {
        c.abajo() + st.desplazado - d.lista.y + 8.0 * d.escala
    })
}

/// El boton de guardar de una fila.
fn boton_guardar(d: &Disposicion, fila: Caja) -> Caja {
    let b = 32.0 * d.escala;
    Caja::nueva(
        fila.derecha() - b - 14.0 * d.escala,
        fila.y + (fila.alto - b) / 2.0,
        b,
        b,
    )
}

fn zona_en(d: &Disposicion, st: &Estado, p: (f32, f32)) -> Option<Zona> {
    if d.atras.contiene(p) && !st.carpeta.is_empty() {
        return Some(Zona::Atras);
    }
    if d.cerrar.contiene(p) {
        return Some(Zona::Cerrar);
    }
    if d.sacar_todo.contiene(p) && st.zip.is_some() {
        return Some(Zona::SacarTodo);
    }
    if !d.lista.contiene(p) {
        return None;
    }
    for (z, c) in filas(d, st) {
        if c.contiene(p) {
            if let Zona::Fila(i) = z
                && !st.hijos[i].carpeta
                && boton_guardar(d, c).contiene(p)
            {
                return Some(Zona::Guardar(i));
            }
            return Some(z);
        }
    }
    None
}

/// Lo que mide en bytes, corto.
fn tamano(b: u64) -> String {
    pindesk_ui::chat::tamano_corto(b)
}

fn abrir_ventana(
    recursos: &Recursos,
    idioma: Idioma,
    ubicacion: &Ubicacion,
    nombre: &str,
    textos: &Textos,
    st: &mut Estado,
) -> Result<()> {
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let padre = pindesk_shell::overlay::rect_si_se_ve(pindesk_shell::overlay::ventana_delante());
    let centro = padre
        .map(|r| Punto {
            x: r.x + r.ancho as i32 / 2,
            y: r.y + r.alto as i32 / 2,
        })
        .unwrap_or_else(pindesk_shell::overlay::raton_en_pantalla);
    let monitor = monitores
        .monitor_en(centro)
        .or_else(|| monitores.principal())
        .cloned()
        .context("sin monitor")?;
    let mut d = disponer(monitor.escala_por_cien as f32 / 100.0);
    let (w, h) = (d.ventana.0.ceil() as u32, d.ventana.1.ceil() as u32);
    let (x, y) = pindesk_ui::pedir_clave::colocar(padre, monitor.area_trabajo, w, h);
    let mut marco = pindesk_geom::Rect {
        x,
        y,
        ancho: w,
        alto: h,
    };
    let ventana = VentanaOverlay::nueva_normal(marco, nombre).context("sin ventana")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(&motor, &recursos.d3d(), ventana.handle(), w, h)
        .context("sin superficie")?;
    ventana.redondear_esquinas();
    ventana.mostrar();
    ventana.enfocar();
    // Llevada a otro monitor, con la escala de Windows de ese monitor.
    ventana.reescalar_con_dpi(true);
    // La cabecera arrastra la ventana (menos sus botones).
    let arrastre = |d: &Disposicion| {
        let cab = CABECERA * d.escala;
        ventana.poner_arrastre(
            vec![pindesk_geom::marco_vivo::cubrir(0.0, 0.0, d.ventana.0, cab)],
            vec![
                pindesk_geom::marco_vivo::cubrir(d.atras.x, d.atras.y, d.atras.ancho, d.atras.alto),
                pindesk_geom::marco_vivo::cubrir(
                    d.cerrar.x,
                    d.cerrar.y,
                    d.cerrar.ancho,
                    d.cerrar.alto,
                ),
            ],
        );
    };
    arrastre(&d);
    let hwnd = ventana.handle();
    let cache = crate::plano_cad::cache_de_zip(ubicacion.raiz());
    let mut pintar = true;
    loop {
        pindesk_shell::overlay::bombear_pendientes();
        ventana.seguir_sitio(&mut marco);
        // **Otro monitor, otra escala** (8-dic-2026): Windows ya le dio el
        // tamano de alli; lo de dentro, a la escala nueva.
        if let Some(e) = pindesk_geom::dpi::escala_cambiada(d.escala, ventana.escala_por_cien()) {
            d = disponer(e);
            if let Some(r) = ventana.rect_del_sistema() {
                marco = r;
            }
            let _ = superficie.redimensionar(marco.ancho, marco.alto);
            arrastre(&d);
            pintar = true;
        }
        let mut pulsada: Option<Zona> = None;
        for (hv, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if hv != ventana.handle() {
                continue;
            }
            pintar = true;
            match ev {
                EventoOverlay::Cerrar => {
                    if recursos.perdido().is_some() {
                        return Ok(());
                    }
                    st.fin = true;
                }
                EventoOverlay::RatonMovido(q) => {
                    st.raton = ((q.x - marco.x) as f32, (q.y - marco.y) as f32);
                    st.encima = zona_en(&d, st, st.raton);
                    ventana.poner_cursor(FormaCursorWin::Flecha);
                }
                EventoOverlay::BotonPulsado(q) => {
                    st.raton = ((q.x - marco.x) as f32, (q.y - marco.y) as f32);
                    st.pulsado = zona_en(&d, st, st.raton);
                }
                EventoOverlay::BotonSoltado(q) => {
                    st.raton = ((q.x - marco.x) as f32, (q.y - marco.y) as f32);
                    let z = zona_en(&d, st, st.raton);
                    if let Some(p) = st.pulsado.take().filter(|p| Some(*p) == z) {
                        pulsada = Some(p);
                    }
                }
                EventoOverlay::Rueda(delta) => {
                    let max = (alto_de_la_lista(&d, st) - d.lista.alto).max(0.0);
                    st.desplazado = (st.desplazado - delta as f32 / 120.0 * FILA * d.escala * 2.0)
                        .clamp(0.0, max);
                    st.encima = zona_en(&d, st, st.raton);
                }
                EventoOverlay::Tecla { vk, alt: false, .. } => match vk {
                    // Esc: subir o cerrar.
                    0x1B => {
                        if !st.subir() {
                            st.fin = true;
                        }
                    }
                    // Retroceso: subir.
                    0x08 => {
                        st.subir();
                    }
                    _ => {}
                },
                _ => {}
            }
        }
        if st.fin {
            break;
        }
        // Lo pulsado.
        let ocupado = st.sacando.is_some();
        match pulsada {
            Some(Zona::Cerrar) => break,
            Some(Zona::Atras) => {
                st.subir();
            }
            Some(Zona::Principal) if !ocupado => {
                if let (Some(z), Some(e)) = (&st.zip, &st.principal) {
                    st.sacando = Some((abrir_entrada(&cache, z, e), Instant::now()));
                }
            }
            Some(Zona::Fila(i)) if !ocupado => {
                if let Some(e) = st.hijos.get(i).cloned() {
                    if e.carpeta {
                        st.ir_a(e.ruta.trim_end_matches('/').to_string());
                    } else if let Some(z) = &st.zip {
                        st.sacando = Some((abrir_entrada(&cache, z, &e), Instant::now()));
                    }
                }
            }
            Some(Zona::Guardar(i)) if !ocupado => {
                if let (Some(e), Some(z)) = (st.hijos.get(i).cloned(), &st.zip) {
                    let ext = e
                        .nombre()
                        .rsplit_once('.')
                        .map(|(_, x)| x.to_string())
                        .unwrap_or_default();
                    let tipo = if ext.is_empty() {
                        "*".to_string()
                    } else {
                        ext.to_uppercase()
                    };
                    if let Some(destino) =
                        pindesk_shell::guardar::pedir_ruta_para(hwnd, e.nombre(), &tipo, &ext)
                    {
                        st.sacando = Some((guardar_entrada(z, &e, destino), Instant::now()));
                    }
                }
            }
            Some(Zona::SacarTodo) if !ocupado => {
                if let Some(z) = &st.zip
                    && let Some(c) =
                        pindesk_shell::elegir_carpeta::pedir_carpeta(hwnd, &textos.sacar_todo)
                {
                    st.sacando = Some((sacar_todo(z, c), Instant::now()));
                }
            }
            _ => {}
        }
        // Lo que llega del hilo que saca.
        if let Some((rx, _)) = &st.sacando {
            match rx.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    st.sacando = None;
                    pintar = true;
                }
                Ok(s) => {
                    st.sacando = None;
                    pintar = true;
                    match s {
                        Sacado::Abrir(f, n) => abrir_en_su_visor(idioma, ubicacion, &f, &n),
                        Sacado::Hecho(r) => {
                            st.aviso = Some((
                                textos.hecho.replace("{ruta}", &r.display().to_string()),
                                Instant::now(),
                            ));
                        }
                        Sacado::Fallo(f) => st.aviso = Some((textos.motivo(&f), Instant::now())),
                    }
                }
            }
        }
        if st
            .aviso
            .as_ref()
            .is_some_and(|(_, t)| t.elapsed() > Duration::from_secs(8))
        {
            st.aviso = None;
            pintar = true;
        }
        let pal = Paleta::actual();
        if pal != st.paleta {
            st.paleta = pal;
            pintar = true;
        }
        if pintar || st.sacando.is_some() {
            if let Ok(destino) = superficie.empezar(&motor) {
                let _ = motor.dibujar(&destino, |g: &Pintor| {
                    pintar_todo(g, &d, nombre, textos, st)
                });
                let _ = superficie.presentar();
            }
            pintar = false;
        }
        pindesk_shell::overlay::esperar_eventos(Some(if st.sacando.is_some() { 16 } else { 500 }));
    }
    Ok(())
}

/// **Abre lo sacado con su visor de siempre**, donde esta (sin copiarlo
/// aparte: asi ve lo que tiene al lado). Lo mismo que tocar un archivo en el
/// chat (`ventana_chat::abrir_el_mensaje`): una pagina en el visor HTML, un
/// Markdown en las notas, un plano, un documento o un modelo en su lector,
/// un Office viejo en su pin, otro ZIP como mini carpeta; lo demas, con
/// Windows (una imagen, como pin: PinDesk es su app).
fn abrir_en_su_visor(idioma: Idioma, ubicacion: &Ubicacion, ruta: &Path, nombre: &str) {
    if zc::es_zip(nombre) {
        lanzar(idioma, ubicacion.clone(), ruta, nombre);
        return;
    }
    if crate::visor_html::se_abre(nombre) {
        crate::visor_html::lanzar(idioma, ruta);
        return;
    }
    if crate::notas_md::es_markdown(ruta) {
        crate::notas_md::abrir(
            idioma,
            ubicacion.clone(),
            crate::notas_md::Destino::Fichero {
                ruta: ruta.to_path_buf(),
            },
        );
        return;
    }
    if crate::lector::se_lee_al_tocar_burbuja(ruta)
        && crate::lector::abrir_en_su_lector(idioma, ubicacion, ruta, nombre)
    {
        return;
    }
    if crate::pin_office::se_abre(ruta) {
        crate::pin_office::lanzar(idioma, ubicacion.clone(), ruta);
        return;
    }
    if let Err(e) = pindesk_shell::abrir::abrir(ruta) {
        tracing::warn!(?e, ruta = %ruta.display(), "carpeta zip: no se pudo abrir");
    }
}

/// Saca `e` (y lo que referencia) en otro hilo, para abrirla.
fn abrir_entrada(cache: &Path, z: &ArchivoZip, e: &Entrada) -> Receiver<Sacado> {
    let (tx, rx) = std::sync::mpsc::channel();
    let (cache, z, e) = (cache.to_path_buf(), z.clone(), e.clone());
    let _ = std::thread::Builder::new()
        .name("zip-sacar".into())
        .spawn(move || {
            let libre = pindesk_sistema::archivos::espacio_libre(&cache).unwrap_or(u64::MAX);
            let r =
                zc::sacar_para_abrir(&cache, &z, &e, libre, &Limites::default(), &mut |_, _| {});
            let _ = tx.send(match r {
                Ok(f) => Sacado::Abrir(f, e.nombre().to_string()),
                Err(f) => Sacado::Fallo(f),
            });
        });
    rx
}

/// Guarda `e` en `destino` (lo elegido en «Guardar como»).
fn guardar_entrada(z: &ArchivoZip, e: &Entrada, destino: PathBuf) -> Receiver<Sacado> {
    let (tx, rx) = std::sync::mpsc::channel();
    let (z, e) = (z.clone(), e.clone());
    let _ = std::thread::Builder::new()
        .name("zip-guardar".into())
        .spawn(move || {
            // Se saca aparte (con todas las defensas) y se mueve a su sitio.
            let tmp = std::env::temp_dir().join(format!("pindesk-zip-{}", std::process::id()));
            let r = z.sacar(&e, &tmp, &Limites::default()).and_then(|f| {
                std::fs::copy(&f, &destino)
                    .map(|_| ())
                    .map_err(|x| Fallo::Disco(x.to_string()))
            });
            let _ = std::fs::remove_dir_all(&tmp);
            let _ = tx.send(match r {
                Ok(()) => Sacado::Hecho(destino),
                Err(f) => Sacado::Fallo(f),
            });
        });
    rx
}

/// Saca todo el ZIP en `carpeta/<nombre del zip>/`.
fn sacar_todo(z: &ArchivoZip, carpeta: PathBuf) -> Receiver<Sacado> {
    let (tx, rx) = std::sync::mpsc::channel();
    let z = z.clone();
    let _ = std::thread::Builder::new()
        .name("zip-sacar-todo".into())
        .spawn(move || {
            let base = z
                .archivo
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_else(|| "zip".into());
            let mut destino = carpeta.join(&base);
            let mut n = 2;
            while destino.exists() {
                destino = carpeta.join(format!("{base} ({n})"));
                n += 1;
            }
            let r = z.sacar_todo(&destino, &Limites::default(), &mut |_, _| {});
            let _ = tx.send(match r {
                Ok(fallos) => match fallos.into_iter().next() {
                    Some(f) => Sacado::Fallo(f),
                    None => Sacado::Hecho(destino),
                },
                Err(f) => Sacado::Fallo(f),
            });
        });
    rx
}

/// **La ventana entera**, en su estado.
fn pintar_todo(g: &Pintor, d: &Disposicion, nombre: &str, t: &Textos, st: &Estado) {
    let e = d.escala;
    let pal = st.paleta;
    g.limpiar(color(pal.tarjeta, 1.0));
    let tinta = color(pal.texto, 1.0);
    let tenue = color(pal.tenue, 1.0);
    let velo = color(if pal.noche { 0xFFFFFF } else { 0x000000 }, 0.06);
    // La cabecera: atras, el icono del ZIP, el nombre y lo que lleva; cerrar.
    if !st.carpeta.is_empty() {
        if st.encima == Some(Zona::Atras) {
            g.rellenar_redondeado(rect(d.atras), d.atras.alto / 2.0, velo);
        }
        g.icono(&mi::ARROW_BACK, rect(d.atras.crecer(-8.0 * e)), tinta);
    }
    if st.encima == Some(Zona::Cerrar) {
        g.rellenar_redondeado(rect(d.cerrar), d.cerrar.alto / 2.0, velo);
    }
    g.icono(&mi::CLOSE, rect(d.cerrar.crecer(-8.0 * e)), tinta);
    let x0 = d.atras.derecha() + 8.0 * e;
    crate::ventana_chat::icono_de_tipo::pintar(
        g,
        "x.zip",
        RectF {
            x: x0,
            y: 14.0 * e,
            ancho: 30.0 * e,
            alto: 36.0 * e,
        },
    );
    let xt = x0 + 40.0 * e;
    let ancho_t = d.cerrar.x - xt - 8.0 * e;
    g.texto_con_letra(
        &recortar(g, nombre, 15.0 * e, ancho_t),
        xt,
        12.0 * e,
        15.0 * e,
        pindesk_render::letras::SIN_PARTIR,
        &pieza::negrita(),
        tinta,
    );
    if let Some(z) = &st.zip {
        let mut sub = format!(
            "{} · {}",
            t.carpeta.replace("{n}", &z.archivos().count().to_string()),
            tamano(z.tamano_total())
        );
        if !st.carpeta.is_empty() {
            sub.push_str(&format!(" · /{}", st.carpeta));
        }
        g.texto(
            &recortar(g, &sub, 12.0 * e, ancho_t),
            xt,
            34.0 * e,
            12.0 * e,
            tenue,
        );
    }
    g.rellenar(
        RectF {
            x: 0.0,
            y: d.lista.y - 1.0,
            ancho: d.ventana.0,
            alto: e.max(1.0),
        },
        color(pal.filete, 1.0),
    );
    // La lista.
    g.empujar_recorte(rect(d.lista));
    if let Some(err) = &st.error {
        g.texto_ajustado(
            err,
            24.0 * e,
            d.lista.y + 24.0 * e,
            13.5 * e,
            d.ventana.0 - 48.0 * e,
            tinta,
        );
    } else if st.zip.is_some() {
        if st.carpeta.is_empty()
            && let Some(z) = &st.zip
            && !z.omitidas.is_empty()
        {
            let y = filas(d, st)
                .iter()
                .find(|(z, _)| matches!(z, Zona::Fila(_)))
                .map_or(d.lista.y + 8.0 * e, |(_, c)| c.y - 22.0 * e);
            g.texto(
                &t.omitidas.replace("{n}", &z.omitidas.len().to_string()),
                16.0 * e,
                y,
                12.0 * e,
                color(pal.error, 1.0),
            );
        }
        if st.hijos.is_empty() {
            g.texto(&t.vacia, 24.0 * e, d.lista.y + 24.0 * e, 13.5 * e, tenue);
        }
        for (z, c) in filas(d, st) {
            if c.abajo() < d.lista.y || c.y > d.lista.abajo() {
                continue;
            }
            match z {
                Zona::Principal => {
                    let Some(p) = &st.principal else { continue };
                    g.rellenar_redondeado(rect(c), 14.0 * e, color(pal.halo, 1.0));
                    if st.encima == Some(Zona::Principal) {
                        g.rellenar_redondeado(rect(c), 14.0 * e, velo);
                    }
                    crate::ventana_chat::icono_de_tipo::pintar(
                        g,
                        p.nombre(),
                        RectF {
                            x: c.x + 12.0 * e,
                            y: c.y + 12.0 * e,
                            ancho: 34.0 * e,
                            alto: 40.0 * e,
                        },
                    );
                    let sobre = color(pal.sobre_halo, 1.0);
                    g.texto(
                        &t.plano_principal,
                        c.x + 58.0 * e,
                        c.y + 12.0 * e,
                        12.0 * e,
                        sobre,
                    );
                    g.texto_con_letra(
                        &recortar(g, p.nombre(), 14.0 * e, c.ancho - 70.0 * e),
                        c.x + 58.0 * e,
                        c.y + 30.0 * e,
                        14.0 * e,
                        pindesk_render::letras::SIN_PARTIR,
                        &pieza::negrita(),
                        tinta,
                    );
                }
                Zona::Fila(i) => {
                    let h = &st.hijos[i];
                    if matches!(st.encima, Some(Zona::Fila(k) | Zona::Guardar(k)) if k == i) {
                        g.rellenar(rect(c), velo);
                    }
                    let icono = RectF {
                        x: c.x + 16.0 * e,
                        y: c.y + 8.0 * e,
                        ancho: 30.0 * e,
                        alto: 36.0 * e,
                    };
                    if h.carpeta {
                        g.circulo(
                            (icono.x + icono.ancho / 2.0, icono.y + icono.alto / 2.0),
                            18.0 * e,
                            color(pal.chip, 1.0),
                        );
                        g.icono(
                            &mi::FOLDER,
                            RectF {
                                x: icono.x + 3.0 * e,
                                y: icono.y + 6.0 * e,
                                ancho: 24.0 * e,
                                alto: 24.0 * e,
                            },
                            color(pal.sobre_halo, 1.0),
                        );
                    } else {
                        crate::ventana_chat::icono_de_tipo::pintar(g, h.nombre(), icono);
                    }
                    let xn = c.x + 60.0 * e;
                    let ancho_n = c.derecha() - xn - 60.0 * e;
                    let sub = if h.carpeta {
                        String::new()
                    } else if h.cifrada {
                        format!("{} · {}", tamano(h.tamano), t.con_contrasena)
                    } else {
                        tamano(h.tamano)
                    };
                    let yn = if sub.is_empty() {
                        c.y + 16.0 * e
                    } else {
                        c.y + 8.0 * e
                    };
                    g.texto(
                        &recortar(g, h.nombre(), 13.5 * e, ancho_n),
                        xn,
                        yn,
                        13.5 * e,
                        tinta,
                    );
                    if !sub.is_empty() {
                        g.texto(&sub, xn, c.y + 28.0 * e, 11.5 * e, tenue);
                    }
                    if !h.carpeta {
                        let b = boton_guardar(d, c);
                        if st.encima == Some(Zona::Guardar(i)) {
                            g.rellenar_redondeado(rect(b), b.alto / 2.0, velo);
                        }
                        g.icono(&mi::FILE_DOWNLOAD, rect(b.crecer(-6.0 * e)), tenue);
                    }
                }
                _ => {}
            }
        }
    }
    g.soltar_recorte();
    // El pie: lo que se esta sacando o el aviso, y «Sacar todo…».
    let yp = d.ventana.1 - PIE * e;
    g.rellenar(
        RectF {
            x: 0.0,
            y: yp,
            ancho: d.ventana.0,
            alto: e.max(1.0),
        },
        color(pal.filete, 1.0),
    );
    let ancho_pie = d.sacar_todo.x - 30.0 * e;
    if let Some((_, desde)) = &st.sacando {
        pieza::circulito(
            g,
            (24.0 * e, yp + PIE * e / 2.0),
            8.0 * e,
            e,
            color(pal.acento, 1.0),
            desde.elapsed().as_millis(),
        );
        g.texto(
            &recortar(g, &t.abriendo, 13.0 * e, ancho_pie),
            40.0 * e,
            yp + 19.0 * e,
            13.0 * e,
            tinta,
        );
    } else if let Some((a, _)) = &st.aviso {
        g.texto_ajustado(a, 16.0 * e, yp + 8.0 * e, 12.0 * e, ancho_pie, tinta);
    }
    if st.zip.is_some() {
        let estado = pindesk_ui::dialogo::Estado::de(
            st.sacando.is_some(),
            st.pulsado == Some(Zona::SacarTodo),
            st.encima == Some(Zona::SacarTodo),
        );
        pieza::boton(
            g,
            &pal,
            d.sacar_todo,
            &t.sacar_todo,
            false,
            estado,
            false,
            e,
            None,
        );
    }
}

/// `t` recortado con «…» para que quepa en `ancho`.
fn recortar(g: &Pintor, t: &str, tam: f32, ancho: f32) -> String {
    if g.medir_texto(t, tam).0 <= ancho {
        return t.to_string();
    }
    let c: Vec<char> = t.chars().collect();
    let (mut lo, mut hi) = (0usize, c.len());
    while lo < hi {
        let m = (lo + hi).div_ceil(2);
        let s: String = c[..m].iter().collect::<String>() + "…";
        if g.medir_texto(&s, tam).0 <= ancho {
            lo = m;
        } else {
            hi = m - 1;
        }
    }
    c[..lo].iter().collect::<String>() + "…"
}
