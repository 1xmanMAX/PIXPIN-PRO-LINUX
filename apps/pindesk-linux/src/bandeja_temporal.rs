//! **La bandeja temporal**, como en Windows 0.25.21 (`bandeja_temporal.rs`
//! y `bandeja_temporal/ventana.rs`): el estante de PinDesk donde se guarda
//! lo que se quiere tener a mano para llevarlo a otro sitio.
//!
//! - **Entra solo**: cada captura (la copiada, pineada, guardada o mandada
//!   al chat, ver `App::a_la_galeria`).
//! - **Entra soltandolo encima**: ficheros y carpetas del gestor de
//!   archivos.
//! - **Entra lo que se copia** en cualquier aplicacion (ficheros, imagenes y
//!   textos), salvo lo privado: `vigia_portapapeles`.
//! - Como en Windows desde el 13-dic-2026: **un clic lo copia** y **doble
//!   clic lo abre como pin** (una imagen; lo demas, con su programa,
//!   `xdg-open`). El clic derecho: abrir, abrir como pin, copiar, mostrar en
//!   la carpeta, fijar o quitar. «⋮»: vaciar el
//!   historial (lo fijado se queda) y abrir la carpeta de la bandeja.
//!
//! Lo puro (el historial, los limites con su limpieza: 200 elementos, 2 GB,
//! 30 dias; la carpeta con su `bandeja.json`) es `pindesk_bandeja`, el
//! mismo crate que en Windows. La carpeta es `<datos>/bandeja`.
//!
//! Lo que Windows tiene y aqui no todavia: arrastrar una fila a otra
//! aplicacion (winit no hace el XDND de salida) y soltar imagenes o textos
//! sin fichero.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use pindesk_bandeja::{Almacen, Cuando, Elemento, Limites, Origen, Tipo};
use pindesk_render::icono::{Icono, material};
use pindesk_render::{Color, Pintor, RectF};

use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja, tema};

/// Una sola escritura de `bandeja.json` a la vez (la ventana y el hilo de
/// las capturas).
static CANDADO: Mutex<()> = Mutex::new(());

const FILA: f32 = 58.0;
const CABECERA: f32 = 64.0;
const MARGEN: f32 = 10.0;

/// `<datos>/bandeja`.
pub fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join("bandeja")
}

/// La hora en ms, siempre mayor que la anterior: dos cosas soltadas en el
/// mismo milisegundo tienen que quedar en el orden en que llegaron (lo
/// ultimo, arriba).
fn ahora() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static ULTIMA: AtomicU64 = AtomicU64::new(0);
    let reloj = pindesk_sistema::entorno::ahora_utc_ms().max(0) as u64;
    let mut antes = ULTIMA.load(Ordering::Relaxed);
    loop {
        let t = reloj.max(antes + 1);
        match ULTIMA.compare_exchange_weak(antes, t, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return t,
            Err(otra) => antes = otra,
        }
    }
}

/// La hora de [`ahora`], para quien mete cosas desde fuera (el vigia del
/// portapapeles).
pub(crate) fn ahora_ms() -> u64 {
    ahora()
}

/// «2026-12-13 05.12.40», en hora local: lo que lleva el nombre de un texto
/// o una imagen copiados (`btemp-nombre-texto = Texto { $cuando }`).
pub(crate) fn sello(utc_ms: u64) -> String {
    let local = utc_ms as i64 + pindesk_sistema::entorno::desfase_local_ms();
    pindesk_sistema::informe_de_fallo::sello(local.max(0) as u128)
        .trim_end_matches(" UTC")
        .replace(':', ".")
}

/// [`con`] para fuera del modulo.
pub(crate) fn con_almacen<R>(raiz: &Path, f: impl FnOnce(&mut Almacen) -> R) -> R {
    con(raiz, f)
}

/// Abre la bandeja, hace `f` y la guarda, con el candado puesto.
fn con<R>(raiz: &Path, f: impl FnOnce(&mut Almacen) -> R) -> R {
    let _g = CANDADO.lock().unwrap_or_else(|e| e.into_inner());
    let mut a = Almacen::abrir(carpeta(raiz));
    let r = f(&mut a);
    if let Err(e) = a.guardar() {
        eprintln!("pindesk: la bandeja no se guardo: {e}");
    }
    r
}

/// **Mete un fichero** en la bandeja (una captura recien guardada, o lo
/// soltado encima). Si ya estaba, lo sube arriba.
pub fn meter(raiz: &Path, ruta: &Path, origen: Origen) -> std::io::Result<u64> {
    con(raiz, |a| {
        let l = Limites::default();
        let id = a.anadir_fichero(ruta, origen, ahora(), &l)?;
        a.limpiar(ahora(), &l);
        Ok(id)
    })
}

/// «Agrupar capturas» armado (el menu de la pestana): cada captura se suma
/// a la tanda hasta soltarlo, como en Windows.
static AGRUPANDO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// La tanda en curso: el id de su elemento de grupo.
static TANDA: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);

/// Si «Agrupar capturas» esta armado.
pub fn agrupando() -> bool {
    AGRUPANDO.load(std::sync::atomic::Ordering::Relaxed)
}

/// **Arma o suelta «Agrupar»**: al soltarlo, la siguiente empieza otra.
pub fn armar(si: bool) {
    if AGRUPANDO.swap(si, std::sync::atomic::Ordering::Relaxed) != si && !si {
        *TANDA.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// **Una captura recien guardada**: suelta o, con «Agrupar» armado, sumada
/// a la tanda (un solo elemento con sus piezas).
pub fn meter_captura(raiz: &Path, ruta: &Path) -> std::io::Result<u64> {
    if !agrupando() {
        return meter(raiz, ruta, Origen::Captura);
    }
    let tanda = *TANDA.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(id) = tanda {
        let nombre = ruta
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "captura.png".into());
        let bytes = std::fs::read(ruta)?;
        let sumada = con(raiz, |a| a.anadir_a_grupo(id, &nombre, &bytes, ahora()));
        if sumada.is_ok() {
            return Ok(id);
        }
    }
    let id = meter(raiz, ruta, Origen::Captura)?;
    *TANDA.lock().unwrap_or_else(|e| e.into_inner()) = Some(id);
    Ok(id)
}

/// **Limpiar**: fuera todo lo que no esta fijado. Devuelve cuantos.
pub fn vaciar(raiz: &Path) -> usize {
    *TANDA.lock().unwrap_or_else(|e| e.into_inner()) = None;
    con(raiz, |a| a.vaciar())
}

/// De donde vino, dicho corto.
fn origen(o: Origen) -> &'static str {
    match o {
        Origen::Soltado => "Soltado",
        Origen::Captura => "Captura",
        Origen::Exportado => "Exportado",
        Origen::Marco => "Marco",
        Origen::Archivo => "Archivo",
        Origen::Copiado => "Copiado",
    }
}

/// Lo que va debajo del nombre: de donde vino, cuando y lo que pesa.
fn detalle(e: &Elemento, existe: bool) -> String {
    let o = origen(e.origen);
    if !existe {
        return format!("{o} · no está");
    }
    let desfase = (pindesk_sistema::entorno::desfase_local_ms() / 60_000) as i32;
    let cuando = match pindesk_bandeja::modelo::cuando(e.usado_ms, ahora(), desfase) {
        Cuando::Hoy { hora, minuto } => format!("{hora:02}:{minuto:02}"),
        Cuando::Ayer => "ayer".into(),
        Cuando::Dia { dia, mes } => format!("{dia}/{mes}"),
    };
    if e.bytes > 0 {
        format!("{o} · {cuando} · {}", peso(e.bytes))
    } else {
        format!("{o} · {cuando}")
    }
}

fn peso(b: u64) -> String {
    let b = b as f64;
    if b >= 1024.0 * 1024.0 {
        format!("{:.1} MB", b / 1024.0 / 1024.0).replace('.', ",")
    } else {
        format!("{} KB", (b / 1024.0).ceil() as u64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    Fila(usize),
    Mas,
    Cerrar,
    Menu(Que),
}

/// Lo que se elige en los menus.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Que {
    Abrir,
    Pin,
    Copiar,
    Carpeta,
    Fijar,
    Quitar,
    Vaciar,
    AbrirCarpeta,
}

impl Que {
    fn rotulo(self, fijado: bool) -> &'static str {
        match self {
            Que::Abrir => "Abrir",
            Que::Pin => "Abrir como pin",
            Que::Copiar => "Copiar",
            Que::Carpeta => "Mostrar en la carpeta",
            Que::Fijar if fijado => "Soltar (puede borrarse)",
            Que::Fijar => "Fijar (no se borra)",
            Que::Quitar => "Quitar de la bandeja",
            Que::Vaciar => "Vaciar el historial",
            Que::AbrirCarpeta => "Abrir la carpeta de la bandeja",
        }
    }

    fn icono(self) -> &'static Icono {
        match self {
            Que::Abrir => &material::OPEN_IN_NEW,
            Que::Pin => &material::PUSH_PIN,
            Que::Copiar => &material::CONTENT_COPY,
            Que::Carpeta | Que::AbrirCarpeta => &material::FOLDER,
            Que::Fijar => &material::BOOKMARK,
            Que::Quitar | Que::Vaciar => &material::DELETE,
        }
    }
}

/// Un menu abierto: el de una fila (`Some`) o el de «⋮», y donde.
type MenuAbierto = (Option<usize>, f32, f32);

pub struct Bandeja {
    raiz: PathBuf,
    elementos: Vec<Elemento>,
    rutas: Vec<PathBuf>,
    existe: Vec<bool>,
    desplazada: f32,
    alto_total: f32,
    alto: f32,
    zonas: Zonas<Z>,
    encima: Option<Z>,
    menu: Option<MenuAbierto>,
    aviso: Option<String>,
    /// La fila y cuando se pulso, para el doble clic.
    ultimo_clic: Option<(usize, std::time::Instant)>,
}

impl Bandeja {
    pub fn nueva(raiz: PathBuf) -> Bandeja {
        // Al abrir, lo que ya caduco se va (y lo huerfano del disco).
        con(&raiz, |a| {
            a.limpiar(ahora(), &Limites::default());
            a.barrer();
        });
        let mut b = Bandeja {
            raiz,
            elementos: Vec::new(),
            rutas: Vec::new(),
            existe: Vec::new(),
            desplazada: 0.0,
            alto_total: 0.0,
            alto: 0.0,
            zonas: Zonas::default(),
            encima: None,
            menu: None,
            aviso: None,
            ultimo_clic: None,
        };
        b.refrescar();
        b
    }

    fn hacer(&mut self, que: Que, i: Option<usize>) -> Respuesta {
        self.menu = None;
        let el = i.and_then(|i| Some((self.elementos.get(i)?.clone(), self.rutas[i].clone())));
        match (que, el) {
            (Que::Abrir, Some((_, r))) => Respuesta::AbrirFuera(r),
            (Que::Pin, Some((e, r))) if e.tipo() == Tipo::Imagen => {
                self.aviso = Some("Abierto como pin".into());
                Respuesta::Hacer(crate::orden::Orden::Pinear(r))
            }
            (Que::Pin, Some((_, r))) => Respuesta::AbrirFuera(r),
            (Que::Copiar, Some((e, r))) => {
                self.aviso = Some("Copiado".into());
                match e.tipo() {
                    Tipo::Imagen => Respuesta::CopiarImagen(r),
                    // Un texto se copia como texto (lo copiado de otra app
                    // vuelve tal cual), no su ruta.
                    Tipo::Texto => match std::fs::read_to_string(&r) {
                        Ok(t) => Respuesta::CopiarTexto(t),
                        Err(_) => Respuesta::CopiarTexto(r.display().to_string()),
                    },
                    _ => Respuesta::CopiarTexto(r.display().to_string()),
                }
            }
            (Que::Carpeta, Some((_, r))) => match r.parent() {
                Some(d) => Respuesta::AbrirFuera(d.to_path_buf()),
                None => Respuesta::Nada,
            },
            (Que::Fijar, Some((e, _))) => {
                con(&self.raiz, |a| a.fijar(e.id, !e.fijado));
                self.aviso = Some(if e.fijado {
                    "Ya no está fijado".into()
                } else {
                    "Fijado: no se borrará".into()
                });
                self.refrescar();
                Respuesta::Repintar
            }
            (Que::Quitar, Some((e, _))) => {
                con(&self.raiz, |a| a.quitar(e.id));
                self.aviso = Some("Quitado de la bandeja".into());
                self.refrescar();
                Respuesta::Repintar
            }
            (Que::Vaciar, _) => {
                let n = con(&self.raiz, |a| a.vaciar());
                self.aviso = Some(match n {
                    0 => "No había nada sin fijar".into(),
                    1 => "Se quitó 1 elemento".into(),
                    n => format!("Se quitaron {n} elementos"),
                });
                self.refrescar();
                Respuesta::Repintar
            }
            (Que::AbrirCarpeta, _) => {
                let d = carpeta(&self.raiz);
                let _ = std::fs::create_dir_all(&d);
                Respuesta::AbrirFuera(d)
            }
            _ => Respuesta::Repintar,
        }
    }

    fn pintar_fila(&mut self, p: &Pintor, cx: &mut Contexto, i: usize, r: RectF) {
        let e = &self.elementos[i];
        let existe = self.existe[i];
        let encima = self.encima == Some(Z::Fila(i)) || self.menu.is_some_and(|m| m.0 == Some(i));
        p.rellenar_redondeado(
            r,
            8.0,
            if encima {
                tema::TARJETA_ENCIMA
            } else {
                tema::TARJETA
            },
        );
        p.trazar_redondeado(
            r,
            8.0,
            if encima { 1.5 } else { 1.0 },
            if encima { tema::ACENTO } else { tema::BORDE },
        );
        let lado = r.alto - 10.0;
        let mini = caja(r.x + 5.0, r.y + 5.0, lado, lado);
        let imagen = (e.tipo() == Tipo::Imagen && existe)
            .then(|| cx.miniaturas.de(p.motor(), &self.rutas[i], 96))
            .flatten();
        match imagen {
            Some(m) => ui::imagen_cubriendo(p, &m, mini, 6.0),
            None => {
                p.rellenar_redondeado(mini, 6.0, tema::PANEL);
                let icono = match e.tipo() {
                    Tipo::Carpeta => &material::FOLDER,
                    Tipo::Imagen => &material::IMAGE,
                    _ => &material::DESCRIPTION,
                };
                ui::icono_en(p, icono, mini, lado * 0.55, tema::TEXTO_2);
            }
        }
        let tx = mini.x + lado + 10.0;
        let derecha = r.x + r.ancho - if e.fijado { 30.0 } else { 10.0 };
        let tw = (derecha - tx).max(0.0);
        p.texto_linea(
            &e.nombre,
            tx,
            r.y + 10.0,
            13.0,
            tw,
            if existe { tema::TEXTO } else { tema::TEXTO_3 },
        );
        p.texto_linea(
            &detalle(e, existe),
            tx,
            r.y + 30.0,
            11.5,
            tw,
            if existe { tema::TEXTO_2 } else { tema::ROJO },
        );
        if e.fijado {
            ui::icono_en(
                p,
                &material::PUSH_PIN,
                caja(r.x + r.ancho - 28.0, r.y + 6.0, 20.0, 20.0),
                15.0,
                tema::ACENTO,
            );
        }
        self.zonas.poner(r, Z::Fila(i));
    }

    /// El recuadro de rayas donde se suelta (toda la ventana si esta vacia).
    fn pintar_hueco(p: &Pintor, r: RectF, texto: &str, nota: &str) {
        p.rellenar_redondeado(
            r,
            10.0,
            Color {
                a: 0.04,
                ..Color::BLANCO
            },
        );
        p.trazar_discontinuo(
            r,
            1.4,
            Color {
                a: 0.3,
                ..Color::BLANCO
            },
        );
        if r.alto < 80.0 {
            // La franja de arriba de la lista: el icono y la pista en una linea.
            let (w, _) = p.medir_texto(texto, 12.0);
            let x = r.x + ((r.ancho - w - 28.0) / 2.0).max(8.0);
            ui::icono_en(
                p,
                &material::INBOX,
                caja(x, r.y, 20.0, r.alto),
                18.0,
                tema::TEXTO_2,
            );
            p.texto_linea(
                texto,
                x + 28.0,
                r.y + (r.alto - 16.0) / 2.0,
                12.0,
                r.ancho - (x - r.x) - 36.0,
                tema::TEXTO_2,
            );
            return;
        }
        let lado = 24.0;
        let alto = lado + 8.0 + 18.0 + if nota.is_empty() { 0.0 } else { 18.0 };
        let y = r.y + ((r.alto - alto) / 2.0).max(4.0);
        ui::icono_en(
            p,
            &material::INBOX,
            caja(r.x + (r.ancho - lado) / 2.0, y, lado, lado),
            lado,
            tema::TEXTO_2,
        );
        ui::centrado(
            p,
            texto,
            caja(r.x, y + lado + 8.0, r.ancho, 18.0),
            12.5,
            tema::TEXTO_2,
        );
        if !nota.is_empty() {
            ui::centrado(
                p,
                nota,
                caja(r.x, y + lado + 26.0, r.ancho, 18.0),
                11.5,
                tema::TEXTO_3,
            );
        }
    }

    fn pintar_menu(&mut self, p: &Pintor, ancho: f32, alto: f32) {
        let Some((i, x, y)) = self.menu else { return };
        let fijado = i
            .and_then(|i| self.elementos.get(i))
            .is_some_and(|e| e.fijado);
        let opciones: &[Que] = if i.is_some() {
            &[
                Que::Abrir,
                Que::Pin,
                Que::Copiar,
                Que::Carpeta,
                Que::Fijar,
                Que::Quitar,
            ]
        } else {
            &[Que::Vaciar, Que::AbrirCarpeta]
        };
        let w = 250.0;
        let h = opciones.len() as f32 * 38.0 + 12.0;
        let r = caja(
            x.min(ancho - w - 6.0).max(6.0),
            y.min(alto - h - 6.0).max(6.0),
            w,
            h,
        );
        p.rellenar_redondeado(
            caja(r.x, r.y + 3.0, r.ancho, r.alto),
            12.0,
            Color {
                a: 0.3,
                ..Color::NEGRO
            },
        );
        p.rellenar_redondeado(r, 12.0, tema::TARJETA);
        p.trazar_redondeado(r, 12.0, 1.0, tema::BORDE);
        for (k, que) in opciones.iter().enumerate() {
            let f = caja(r.x + 6.0, r.y + 6.0 + k as f32 * 38.0, w - 12.0, 38.0);
            if self.encima == Some(Z::Menu(*que)) {
                p.rellenar_redondeado(f, 8.0, tema::TARJETA_ENCIMA);
            }
            let tinta = if matches!(que, Que::Quitar | Que::Vaciar) {
                tema::ROJO
            } else {
                tema::TEXTO
            };
            ui::icono_en(
                p,
                que.icono(),
                caja(f.x + 6.0, f.y, 28.0, 38.0),
                18.0,
                tinta,
            );
            p.texto(que.rotulo(fijado), f.x + 42.0, f.y + 10.0, 13.5, tinta);
            self.zonas.poner(f, Z::Menu(*que));
        }
    }
}

impl Pantalla for Bandeja {
    fn nombre(&self) -> &'static str {
        "bandeja"
    }

    fn refrescar(&mut self) {
        let a = {
            let _g = CANDADO.lock().unwrap_or_else(|e| e.into_inner());
            Almacen::abrir(carpeta(&self.raiz))
        };
        self.elementos = a.historial.en_orden();
        self.rutas = self.elementos.iter().map(|e| a.ruta(e)).collect();
        self.existe = self.elementos.iter().map(|e| a.existe(e)).collect();
        if self
            .menu
            .is_some_and(|m| m.0.is_some_and(|i| i >= self.elementos.len()))
        {
            self.menu = None;
        }
    }

    fn pintar(&mut self, p: &Pintor, cx: &mut Contexto, ancho: f32, alto: f32) {
        self.zonas.limpiar();
        self.alto = alto;
        p.limpiar(tema::FONDO_C);

        // La lista (pasa por debajo de la cabecera).
        let arriba = CABECERA;
        let hueco = 56.0;
        self.alto_total = hueco + self.elementos.len() as f32 * (FILA + 6.0) + MARGEN;
        let max = (self.alto_total - (alto - arriba)).max(0.0);
        self.desplazada = self.desplazada.clamp(0.0, max);
        if self.elementos.is_empty() {
            Self::pintar_hueco(
                p,
                caja(MARGEN, arriba, ancho - 2.0 * MARGEN, alto - arriba - MARGEN),
                "Suelta aquí archivos para guardarlos",
                "Las capturas entran solas",
            );
        } else {
            p.con_recorte(caja(0.0, arriba, ancho, alto - arriba), |p| {
                let mut y = arriba - self.desplazada;
                Self::pintar_hueco(
                    p,
                    caja(MARGEN, y, ancho - 2.0 * MARGEN, hueco - 10.0),
                    "Clic: copiar · doble clic: pin · suelta aquí para guardar",
                    "",
                );
                y += hueco;
                for i in 0..self.elementos.len() {
                    let r = caja(MARGEN, y, ancho - 2.0 * MARGEN, FILA);
                    y += FILA + 6.0;
                    if r.y > alto || r.y + r.alto < arriba {
                        continue;
                    }
                    self.pintar_fila(p, cx, i, r);
                }
            });
            self.zonas.recortar(caja(0.0, arriba, ancho, alto - arriba));
        }

        // La cabecera.
        p.rellenar(caja(0.0, 0.0, ancho, CABECERA), tema::PANEL);
        p.rellenar(caja(0.0, CABECERA - 1.0, ancho, 1.0), tema::BORDE);
        p.circulo((32.0, 32.0), 18.0, tema::ACENTO);
        ui::icono_en(
            p,
            &material::INBOX,
            caja(14.0, 14.0, 36.0, 36.0),
            20.0,
            Color::BLANCO,
        );
        let titulo = if self.elementos.is_empty() {
            "Bandeja".to_string()
        } else {
            format!("Bandeja · {}", self.elementos.len())
        };
        ui::negrita(p, &titulo, 60.0, 13.0, 15.0, tema::TEXTO);
        p.texto(
            "Lo capturado y lo soltado, a mano",
            60.0,
            35.0,
            11.5,
            tema::TEXTO_2,
        );
        for (k, (z, icono)) in [
            (Z::Cerrar, &material::CLOSE),
            (Z::Mas, &material::MORE_VERT),
        ]
        .into_iter()
        .enumerate()
        {
            let r = caja(ancho - 46.0 - k as f32 * 38.0, 14.0, 36.0, 36.0);
            if self.encima == Some(z) {
                p.circulo((r.x + 18.0, r.y + 18.0), 18.0, tema::TARJETA_ENCIMA);
            }
            ui::icono_en(p, icono, r, 20.0, tema::TEXTO);
            self.zonas.poner(r, z);
        }

        if let Some(t) = &self.aviso {
            let (w, _) = p.medir_texto(t, 12.5);
            let w = (w + 28.0).min(ancho - 24.0);
            let r = caja((ancho - w) / 2.0, alto - 46.0, w, 30.0);
            p.rellenar_redondeado(
                r,
                15.0,
                Color {
                    a: 0.85,
                    ..Color::NEGRO
                },
            );
            p.texto_linea(t, r.x + 14.0, r.y + 7.0, 12.5, w - 28.0, Color::BLANCO);
        }
        self.pintar_menu(p, ancho, alto);
    }

    fn raton(&mut self, x: f32, y: f32) -> Respuesta {
        let z = self.zonas.en(x, y);
        if z != self.encima {
            self.encima = z;
            return Respuesta::Repintar;
        }
        Respuesta::Nada
    }

    fn fuera(&mut self) -> Respuesta {
        self.encima = None;
        Respuesta::Repintar
    }

    fn pulsar(&mut self, x: f32, y: f32, derecho: bool) -> Respuesta {
        let z = self.zonas.en(x, y);
        self.aviso = None;
        if let Some((i, _, _)) = self.menu {
            return match z {
                Some(Z::Menu(que)) if !derecho => self.hacer(que, i),
                _ => {
                    self.menu = None;
                    Respuesta::Repintar
                }
            };
        }
        match (z, derecho) {
            (Some(Z::Fila(i)), true) => {
                self.menu = Some((Some(i), x, y));
                Respuesta::Repintar
            }
            (Some(Z::Fila(i)), false) => {
                let ahora = std::time::Instant::now();
                let doble = self
                    .ultimo_clic
                    .is_some_and(|(j, t)| j == i && ahora.duration_since(t).as_millis() < 450);
                if doble {
                    self.ultimo_clic = None;
                    self.hacer(Que::Pin, Some(i))
                } else {
                    self.ultimo_clic = Some((i, ahora));
                    self.hacer(Que::Copiar, Some(i))
                }
            }
            (Some(Z::Mas), _) => {
                self.menu = Some((None, x - 230.0, y + 14.0));
                Respuesta::Repintar
            }
            (Some(Z::Cerrar), false) => Respuesta::Cerrar,
            _ => Respuesta::Nada,
        }
    }

    fn rueda(&mut self, pasos: f32) -> Respuesta {
        let max = (self.alto_total - (self.alto - CABECERA)).max(0.0);
        let nuevo = (self.desplazada - pasos * 60.0).clamp(0.0, max);
        if nuevo == self.desplazada {
            return Respuesta::Nada;
        }
        self.desplazada = nuevo;
        Respuesta::Repintar
    }

    fn tecla(&mut self, t: Tecla, ctrl: bool) -> Respuesta {
        match t {
            Tecla::Esc if self.menu.is_some() => {
                self.menu = None;
                Respuesta::Repintar
            }
            Tecla::Esc => Respuesta::Cerrar,
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("w") => Respuesta::Cerrar,
            Tecla::Supr => match self.encima {
                Some(Z::Fila(i)) => self.hacer(Que::Quitar, Some(i)),
                _ => Respuesta::Nada,
            },
            Tecla::Intro => match self.encima {
                Some(Z::Fila(i)) => self.hacer(Que::Abrir, Some(i)),
                _ => Respuesta::Nada,
            },
            _ => Respuesta::Nada,
        }
    }

    fn soltado(&mut self, ruta: PathBuf) -> Respuesta {
        match meter(&self.raiz, &ruta, Origen::Soltado) {
            Ok(_) => {
                self.aviso = Some("Guardado en la bandeja".into());
                self.desplazada = 0.0;
                self.refrescar();
                Respuesta::Repintar
            }
            Err(e) => Respuesta::Avisar("No se pudo guardar en la bandeja".into(), e.to_string()),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn soltar_fijar_quitar_y_vaciar() {
        let raiz = std::env::temp_dir().join(format!("pindesk-bandeja-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let a = raiz.join("plano.pdf");
        let b = raiz.join("nota.txt");
        std::fs::write(&a, b"%PDF").unwrap();
        std::fs::write(&b, b"hola").unwrap();
        let mut v = Bandeja::nueva(raiz.clone());
        assert!(v.elementos.is_empty());
        v.soltado(a.clone());
        v.soltado(b.clone());
        // Lo ultimo, arriba; la copia lleva su nombre.
        assert_eq!(v.elementos.len(), 2);
        assert_eq!(v.elementos[0].nombre, "nota.txt");
        assert!(v.rutas[0].starts_with(carpeta(&raiz)));
        assert_eq!(std::fs::read(&v.rutas[0]).unwrap(), b"hola");
        // Soltarlo otra vez no lo duplica: lo sube.
        v.soltado(a);
        assert_eq!(v.elementos.len(), 2);
        assert_eq!(v.elementos[0].nombre, "plano.pdf");
        assert_eq!(
            v.hacer(Que::Abrir, Some(0)),
            Respuesta::AbrirFuera(v.rutas[0].clone())
        );
        assert!(matches!(
            v.hacer(Que::Copiar, Some(1)),
            Respuesta::CopiarTexto(_)
        ));
        v.hacer(Que::Fijar, Some(0));
        assert!(v.elementos[0].fijado);
        // Vaciar se lleva lo no fijado.
        v.hacer(Que::Vaciar, None);
        assert_eq!(v.elementos.len(), 1);
        v.hacer(Que::Quitar, Some(0));
        assert!(v.elementos.is_empty());
        assert!(detalle(&Elemento::default(), false).ends_with("no está"));
        std::fs::remove_dir_all(&raiz).ok();
    }
}
