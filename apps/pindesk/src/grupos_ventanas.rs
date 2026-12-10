//! **Grupos de trabajo** (H9, y desde el 6-dic-2026 el espacio de trabajo
//! entero): lo de la multitarea del movil que si encaja en un escritorio.
//!
//! En el movil (`data/LienzosAbiertos.kt`, `GrupoDeAbiertos`) lo abierto en
//! la multitarea se guarda con un nombre y se vuelve a abrir de un toque.
//! Aqui un grupo junta **pines y ventanas de los visores**: una captura
//! pineada, una foto, un PDF, un plano de AutoCAD, un modelo de Revit, una
//! nota, un lienzo... De cada uno se guarda que es, donde estaba (su
//! `WINDOWPLACEMENT` o el sitio del pin, con la escala del monitor) y si se
//! ve o esta oculto por un rato (el dueño, 6-dic-2026: «lo añado a un
//! grupo, lo cierro, y mañana vuelvo y se vuelve a reabrir todo ese grupo en
//! la posicion en la que estaba, en el tamaño que tenia… y que pueda ocultar
//! algunos temporalmente o visibilizar algunos mas»).
//!
//! - **Ctrl+G** con un pin o un visor delante lo añade al grupo de Ctrl+G (el
//!   ultimo usado); sin ninguno, o con **Ctrl+Shift+G**, sale el menu para
//!   elegir el grupo o crear uno. Lo dice un aviso. El gancho es
//!   `pindesk_shell::atajo_de_grupo`; el lienzo se queda su Ctrl+G (agrupa
//!   figuras) y entra con «Añadir todo lo abierto».
//! - **En el menu del clic derecho del icono**, el submenu «Grupos»: cada
//!   grupo por su nombre, con ✓ si esta abierto; pulsarlo lo abre entero o,
//!   si ya lo estaba, lo cierra ([`para_la_bandeja`], [`alternar_grupo`]).
//!   Debajo, «Guardar lo abierto como grupo nuevo…» y «Administrar grupos…».
//! - **El gestor** es «Administrar grupos…» (alli, en el panel de la bandeja
//!   como «Grupos de ventanas» y en Ajustes): cada grupo con abrir y cerrar todo, sus miembros con la marca
//!   de visible (pulsar lo oculta o lo ensena), quitar, renombrar y borrar.
//! - **Abrir** un grupo abre lo visible donde estaba, encajado en los
//!   monitores de ahora (`grupos_de_trabajo::encajar`); lo que ya no existe
//!   se salta y se dice. **Cerrar** apunta donde estaba cada cosa y la
//!   cierra.
//!
//! Lo que no necesita Windows (el fichero, su version, añadir, ocultar,
//! encajar) esta en `pindesk_store::grupos_de_trabajo`, con sus pruebas.
//!
//! # Como se sabe que hay abierto
//!
//! Cada ventana que se puede guardar se **apunta** al nacer ([`apuntar`]):
//! una linea en quien la abre, que deja su clase y su hilo en una lista y se
//! borra sola al cerrarse (es un guardian). La ventana se encuentra despues
//! por su hilo (`EnumThreadWindows`), sin tocar el codigo que la crea. Las
//! ventanas que el hilo ya tenia al apuntarse no cuentan: asi el lienzo, que
//! se abre en el hilo del chat, no se confunde con el chat. Los pines los
//! conoce el gestor de pines (`pines::grupos`).
//!
//! # Lo abierto con la vista rapida
//!
//! Lo que un visor guarda de un fichero abierto con el espacio (por donde
//! iba, el zoom, lo anotado) va a una carpeta temporal que se borra al
//! cerrarlo (`guardar_de_paso`). Si el fichero es de un grupo, esa carpeta
//! se copia antes a la del grupo y vuelve al reabrirlo ([`al_borrar_de_paso`]).
//! Y un fichero que vive en una carpeta temporal (un adjunto abierto desde
//! el correo) se copia al grupo al añadirlo: si al reabrir ya no esta, se
//! abre la copia.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use pindesk_shell::colocacion::{self, Colocacion};
use pindesk_shell::menu_rico::EntradaRica;
use pindesk_store::grupos_de_trabajo::{self as gt, Caja, Pantalla};
use pindesk_store::{Catalogo, PinGuardado, Ubicacion};

use crate::pines::Pines;

/// Que es un miembro, con lo justo para volver a abrirlo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "clase", rename_all = "lowercase")]
pub enum Clase {
    /// Una hoja dibujada de un proyecto: su proyecto y la referencia de su
    /// dibujo (o el codigo unico de la pagina que aun no lo tiene), que es
    /// como la busca el universo (`abrir_hoja::abrir_hoja`).
    Lienzo {
        proyecto: String,
        referencia: String,
    },
    /// Un documento en su visor: PDF, Word, libro, plano, modelo, hoja,
    /// pagina... (lo que abre `lector::abrir_en_su_lector`).
    Lector { ruta: PathBuf },
    /// Una nota Markdown en su editor.
    Nota { destino: crate::notas_md::Destino },
    /// Un pin del almacen (captura, foto, ficha de un archivo, nota).
    Pin { entrada: u64 },
}

pub type Miembro = gt::Miembro<Clase, Colocacion>;
pub type Grupo = gt::Grupo<Clase, Colocacion>;
pub type Grupos = gt::Grupos<Clase, Colocacion>;

// ---------------------------------------------------------------------------
// El fichero

/// Donde se guardan: en la raiz de los datos y **no** en `proyectos/`. Son de
/// este equipo, como en el movil («es de este aparato: no viaja»): la
/// colocacion de una ventana no significa nada en otra pantalla.
fn fichero(raiz: &Path) -> PathBuf {
    raiz.join("grupos-de-ventanas.json")
}

/// La carpeta de los grupos: las copias de lo temporal.
fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join("grupos")
}

/// Leer, cambiar y escribir de una vez: escriben el bucle principal, la caja
/// del nombre y los visores al cerrarse, cada uno en su hilo.
static CAMBIANDO: Mutex<()> = Mutex::new(());

/// Lo que esta en algun grupo, para que los visores sepan sin leer el
/// fichero si tienen que apuntar donde estaban al cerrarse.
static MIEMBROS: Mutex<Vec<Clase>> = Mutex::new(Vec::new());

fn apuntar_miembros(g: &Grupos) {
    if let Ok(mut m) = MIEMBROS.lock() {
        *m = g
            .grupos
            .iter()
            .flat_map(|x| x.miembros.iter().map(|m| m.clase.clone()))
            .collect();
    }
}

pub fn leer(raiz: &Path) -> Grupos {
    let g = std::fs::read_to_string(fichero(raiz))
        .map(|t| gt::leer_texto(&t))
        .unwrap_or_default();
    apuntar_miembros(&g);
    g
}

fn escribir(raiz: &Path, grupos: &Grupos) -> std::io::Result<()> {
    let texto = gt::escribir_texto(grupos).map_err(std::io::Error::other)?;
    // A un temporal y luego se cambia el nombre: un corte a media escritura
    // deja los grupos de antes enteros.
    let destino = fichero(raiz);
    let temporal = destino.with_extension("json.tmp");
    std::fs::write(&temporal, texto)?;
    std::fs::rename(&temporal, &destino)?;
    apuntar_miembros(grupos);
    Ok(())
}

/// Lee, deja que `f` cambie y escribe (si algo falla al escribir, se dice
/// en el registro: lo de la pantalla ya esta hecho).
pub fn cambiar<R>(raiz: &Path, f: impl FnOnce(&mut Grupos) -> R) -> R {
    let _cerrojo = CAMBIANDO.lock();
    let mut g = leer(raiz);
    let r = f(&mut g);
    if let Err(e) = escribir(raiz, &g) {
        tracing::warn!(?e, "no se pudieron guardar los grupos de ventanas");
    }
    r
}

fn ahora() -> i64 {
    pindesk_shell::entorno::ahora_utc_ms()
}

// ---------------------------------------------------------------------------
// Lo abierto ahora

struct Registro {
    n: u64,
    hilo: u32,
    clase: Clase,
    /// La ventana, si quien se apunto la dio; si no, se busca por el hilo.
    hwnd: Option<isize>,
    /// Las ventanas que el hilo ya tenia al apuntarse: esas no son esta.
    antes: Vec<isize>,
}

static ABIERTAS: Mutex<Vec<Registro>> = Mutex::new(Vec::new());
static SIGUIENTE: AtomicU64 = AtomicU64::new(1);

/// El apunte de una ventana abierta. Mientras viva, la ventana cuenta como
/// abierta; al soltarse (al cerrarse la ventana) deja de contar.
pub struct Apunte {
    n: u64,
}

/// Apunta que el hilo que llama va a abrir (o ya abrio) una ventana de esa
/// clase. Hay que guardar lo que devuelve hasta que la ventana se cierre.
pub fn apuntar(clase: Clase) -> Apunte {
    let hilo = colocacion::hilo_actual();
    let n = SIGUIENTE.fetch_add(1, Ordering::SeqCst);
    let antes = colocacion::ventanas_del_hilo(hilo);
    if let Ok(mut v) = ABIERTAS.lock() {
        v.push(Registro {
            n,
            hilo,
            clase,
            hwnd: None,
            antes,
        });
    }
    seguir();
    Apunte { n }
}

impl Apunte {
    /// Dice cual es la ventana, cuando quien se apunto la conoce.
    pub fn con_ventana(&self, hwnd: isize) {
        self.cambiar(|r| r.hwnd = Some(hwnd));
    }

    /// Lo abierto cambio de identidad: una nota nueva que, al guardarse,
    /// pasa a ser un mensaje del proyecto.
    pub fn cambiar_clase(&self, clase: Clase) {
        self.cambiar(|r| r.clase = clase.clone());
    }

    fn cambiar(&self, f: impl Fn(&mut Registro)) {
        if let Ok(mut v) = ABIERTAS.lock()
            && let Some(r) = v.iter_mut().find(|r| r.n == self.n)
        {
            f(r);
        }
    }
}

impl Drop for Apunte {
    fn drop(&mut self) {
        let clase = match ABIERTAS.lock() {
            Ok(mut v) => {
                let clase = v.iter().find(|r| r.n == self.n).map(|r| r.clase.clone());
                v.retain(|r| r.n != self.n);
                // Si queda otra ventana de lo mismo, esa manda.
                clase.filter(|c| !v.iter().any(|r| r.clase == *c))
            }
            Err(_) => None,
        };
        if let Some(c) = clase {
            al_cerrarse(&c);
        }
    }
}

fn ventana_de(r: &Registro) -> Option<isize> {
    if let Some(h) = r.hwnd {
        return colocacion::es_principal(h).then_some(h);
    }
    colocacion::ventanas_del_hilo(r.hilo)
        .into_iter()
        .find(|h| !r.antes.contains(h) && colocacion::es_principal(*h))
}

/// Lo que hay abierto y se ve, con su ventana (tambien para el arbol de la
/// pantalla del agente, `asistente::la_app`).
pub(crate) fn abiertas() -> Vec<(Clase, isize)> {
    let registros: Vec<(Clase, Option<isize>)> = match ABIERTAS.lock() {
        Ok(v) => v.iter().map(|r| (r.clase.clone(), ventana_de(r))).collect(),
        Err(_) => Vec::new(),
    };
    registros
        .into_iter()
        .filter_map(|(c, h)| Some((c, h?)))
        .collect()
}

fn ventana_abierta(clase: &Clase) -> Option<isize> {
    abiertas()
        .into_iter()
        .find(|(c, _)| c == clase)
        .map(|(_, h)| h)
}

/// Un miembro con donde esta ahora su ventana.
fn miembro_de(clase: Clase, h: isize) -> Option<Miembro> {
    Some(Miembro::nuevo(
        clase,
        colocacion::leer(h)?,
        colocacion::escala_de(h),
    ))
}

/// Las ventanas abiertas ahora, cada una con su colocacion.
pub fn fotografiar() -> Vec<Miembro> {
    abiertas()
        .into_iter()
        .filter_map(|(clase, h)| miembro_de(clase, h))
        .collect()
}

// --- Donde estaba lo que se cierra suelto ----------------------------------

/// La ultima colocacion vista de cada ventana de un grupo, para apuntarla
/// cuando se cierre con su ✕ (al soltarse su apunte la ventana ya no esta).
static ULTIMAS: Mutex<Vec<(Clase, Colocacion, u32)>> = Mutex::new(Vec::new());
static SIGUIENDO: AtomicBool = AtomicBool::new(false);

/// Mira cada poco donde estan las ventanas abiertas que son de un grupo,
/// mientras haya alguna apuntada.
fn seguir() {
    if SIGUIENDO.swap(true, Ordering::SeqCst) {
        return;
    }
    let lanzado = std::thread::Builder::new()
        .name("grupos-seguir".into())
        .spawn(|| {
            loop {
                std::thread::sleep(Duration::from_millis(1500));
                let quedan = ABIERTAS.lock().is_ok_and(|v| !v.is_empty());
                if !quedan {
                    break;
                }
                let miembros = MIEMBROS.lock().map(|m| m.clone()).unwrap_or_default();
                if miembros.is_empty() {
                    continue;
                }
                let vistas: Vec<(Clase, Colocacion, u32)> = abiertas()
                    .into_iter()
                    .filter(|(c, _)| miembros.contains(c))
                    .filter_map(|(c, h)| Some((c, colocacion::leer(h)?, colocacion::escala_de(h))))
                    .collect();
                if let Ok(mut u) = ULTIMAS.lock() {
                    for (c, col, e) in vistas {
                        match u.iter_mut().find(|(x, _, _)| *x == c) {
                            Some(x) => *x = (c, col, e),
                            None => u.push((c, col, e)),
                        }
                    }
                }
            }
            SIGUIENDO.store(false, Ordering::SeqCst);
        });
    if lanzado.is_err() {
        SIGUIENDO.store(false, Ordering::SeqCst);
    }
}

/// Se cerro la ultima ventana de `clase`: si es de un grupo, el grupo
/// apunta donde estaba (en el hilo de quien se cierra).
fn al_cerrarse(clase: &Clase) {
    let ultima = ULTIMAS.lock().ok().and_then(|mut u| {
        let i = u.iter().position(|(c, _, _)| c == clase)?;
        Some(u.remove(i))
    });
    let (Some((_, col, escala)), Some(u)) = (ultima, crate::oscuro::ubicacion()) else {
        return;
    };
    if MIEMBROS.lock().is_ok_and(|m| m.contains(clase)) {
        cambiar(u.raiz(), |g| g.recolocar(clase, &col, escala));
    }
}

/// Se cerro un pin con su ✕: si es de un grupo, el grupo apunta donde
/// estaba (lo llama el gestor de pines).
pub fn recordar_pin(entrada: u64, sitio: PinGuardado) {
    let clase = Clase::Pin { entrada };
    if !MIEMBROS.lock().is_ok_and(|m| m.contains(&clase)) {
        return;
    }
    if let Some(u) = crate::oscuro::ubicacion() {
        cambiar(u.raiz(), |g| g.recolocar_pin(&clase, sitio));
    }
}

// ---------------------------------------------------------------------------
// Ctrl+G

/// La ventana del bucle principal, para darle un toque.
static PRINCIPAL: AtomicIsize = AtomicIsize::new(0);
/// Los Ctrl+G pendientes: la ventana de delante y si iba con Mayusculas.
static ATAJOS: Mutex<Vec<(isize, bool)>> = Mutex::new(Vec::new());
/// Lo que hay que decir con un aviso (desde otros hilos).
static AVISOS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// **La pregunta del gancho**, que tiene que ser rapida: un pin, o un visor
/// apuntado que no sea el lienzo (que agrupa sus figuras con Ctrl+G).
fn es_agrupable(h: isize) -> bool {
    pindesk_shell::atajo_de_grupo::clase_de(h) == "PinDeskPin"
        || abiertas()
            .iter()
            .any(|(c, x)| *x == h && !matches!(c, Clase::Lienzo { .. }))
}

/// Pone el gancho de Ctrl+G. Lo que se pulse llega al bucle principal por
/// [`tomar_atajos`].
pub fn instalar_atajo(hwnd_app: isize) -> Option<pindesk_shell::atajo_de_grupo::GanchoGrupo> {
    PRINCIPAL.store(hwnd_app, Ordering::SeqCst);
    let al_pulsar = |h: isize, mayusculas: bool| {
        if let Ok(mut a) = ATAJOS.lock() {
            a.push((h, mayusculas));
        }
        despertar();
    };
    match pindesk_shell::atajo_de_grupo::GanchoGrupo::instalar(es_agrupable, al_pulsar) {
        Ok(g) => Some(g),
        Err(e) => {
            tracing::warn!(?e, "sin gancho de Ctrl+G para los grupos");
            None
        }
    }
}

fn despertar() {
    let h = PRINCIPAL.load(Ordering::SeqCst);
    if h != 0 {
        pindesk_shell::despertar(windows::Win32::Foundation::HWND(h as *mut _));
    }
}

fn avisar_luego(texto: String) {
    if let Ok(mut a) = AVISOS.lock() {
        a.push(texto);
    }
    despertar();
}

/// Los Ctrl+G que esperan al bucle principal.
pub fn tomar_atajos() -> Vec<(isize, bool)> {
    ATAJOS
        .lock()
        .map(|mut a| std::mem::take(&mut *a))
        .unwrap_or_default()
}

/// Lo que hay que decir con un aviso.
pub fn tomar_avisos() -> Vec<String> {
    AVISOS
        .lock()
        .map(|mut a| std::mem::take(&mut *a))
        .unwrap_or_default()
}

/// Lo que hace falta para abrir y cerrar lo de un grupo, en el bucle
/// principal (los pines viven alli).
pub struct Contexto<'a> {
    pub lanzador: &'a Lanzador,
    pub textos: &'a Catalogo,
    pub pines: Option<&'a mut Pines>,
}

impl Contexto<'_> {
    fn raiz(&self) -> &Path {
        self.lanzador.ubicacion.raiz()
    }
}

/// Lo de la ventana `h` como miembro, con donde esta ahora.
fn miembro_de_ventana(cx: &Contexto, h: isize) -> Option<Miembro> {
    if let Some(id) = cx.pines.as_deref().and_then(|p| p.pin_de_ventana(h)) {
        let sitio = cx.pines.as_deref().and_then(|p| p.sitio_del_pin(id));
        return Some(Miembro::de_pin(Clase::Pin { entrada: id }, sitio));
    }
    let clase = abiertas().into_iter().find(|(_, x)| *x == h)?.0;
    if let Clase::Lector { ruta } = &clase {
        copiar_si_es_temporal(cx.raiz(), ruta);
    }
    miembro_de(clase, h)
}

/// Lo elegido en el menu de Ctrl+Shift+G.
enum Destino {
    Grupo(String),
    Nuevo,
}

const ID_NUEVO: u32 = 1;
const ID_ELEGIR: u32 = 100;

/// El menu para elegir a que grupo va: los grupos (el de Ctrl+G marcado) y
/// «Nuevo grupo…».
fn elegir_grupo(g: &Grupos, textos: &Catalogo) -> Option<Destino> {
    let mut v: Vec<EntradaRica> = g
        .grupos
        .iter()
        .enumerate()
        .map(|(i, x)| EntradaRica {
            marcada: g.actual.as_deref() == Some(x.id.as_str()),
            ..EntradaRica::de(ID_ELEGIR + i as u32, etiqueta_de_grupo(x))
        })
        .collect();
    if !v.is_empty() {
        v.push(EntradaRica::raya());
    }
    v.push(EntradaRica::de(ID_NUEVO, textos.t("grupos-nuevo")));
    match colocacion::menu_rico_sin_duena(&v)? {
        ID_NUEVO => Some(Destino::Nuevo),
        n => g
            .grupos
            .get(n.checked_sub(ID_ELEGIR)? as usize)
            .map(|x| Destino::Grupo(x.id.clone())),
    }
}

fn etiqueta_de_grupo(g: &Grupo) -> String {
    format!("{} · {}", g.nombre, g.miembros.len())
}

fn con_nombre(textos: &Catalogo, clave: &str, nombre: &str) -> String {
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("nombre", nombre.to_string());
    textos.t_args(clave, &a)
}

/// **Ctrl+G** (o Ctrl+Shift+G, `elegir`) con la ventana `h` delante.
/// Devuelve el aviso que hay que dar.
pub fn atender_atajo(cx: &mut Contexto, h: isize, elegir: bool) -> Option<String> {
    if !crate::hoja_pro::exigir(pindesk_cuenta::ids::GRUPOS_VENTANAS) {
        return None;
    }
    let Some(m) = miembro_de_ventana(cx, h) else {
        return Some(cx.textos.t("grupos-no-se-agrupa"));
    };
    let raiz = cx.raiz().to_path_buf();
    let grupos = leer(&raiz);
    let destino = match grupos.actual() {
        Some(g) if !elegir => Destino::Grupo(g.id.clone()),
        _ => elegir_grupo(&grupos, cx.textos)?,
    };
    match destino {
        Destino::Grupo(id) => {
            let (nuevo, nombre) = cambiar(&raiz, |g| {
                let nuevo = g.con_miembro(&id, m, ahora());
                (nuevo, g.grupo(&id).map(|x| x.nombre.clone()))
            });
            let nombre = nombre?;
            Some(match nuevo? {
                true => con_nombre(cx.textos, "grupos-anadido", &nombre),
                false => con_nombre(cx.textos, "grupos-ya-estaba", &nombre),
            })
        }
        Destino::Nuevo => {
            pedir_nombre(cx.textos, &grupos, "", move |nombre, textos, sin_nombre| {
                let nombre = cambiar(&raiz, |g| {
                    let id = g.nuevo_grupo(&nombre, ahora(), &sin_nombre);
                    g.con_miembro(&id, m, ahora());
                    g.grupo(&id).map(|x| x.nombre.clone())
                });
                if let Some(n) = nombre {
                    avisar_luego(con_nombre(&textos, "grupos-anadido", &n));
                }
            });
            None
        }
    }
}

/// Pide un nombre en la caja de texto de Windows y, en su hilo, llama a
/// `hecho(nombre, textos, «Grupo»)` si se guarda.
fn pedir_nombre(
    textos: &Catalogo,
    grupos: &Grupos,
    actual: &str,
    hecho: impl FnOnce(String, Catalogo, String) + Send + 'static,
) {
    let sin_nombre = textos.t("grupos-sin-nombre");
    let caja = pindesk_shell::caja_de_texto::abrir(pindesk_shell::caja_de_texto::Pedido {
        titulo: textos.t("grupos-nombre"),
        texto: if actual.is_empty() {
            format!("{sin_nombre} {}", grupos.grupos.len() + 1)
        } else {
            actual.to_string()
        },
        guardar: textos.t("grupos-guardar-boton"),
        cancelar: textos.t("chat-cancelar-caja"),
    });
    let idioma = textos.idioma();
    let lanzado = std::thread::Builder::new()
        .name("grupos-nombre".into())
        .spawn(move || {
            let Ok(Some(nombre)) = caja.recv() else {
                return;
            };
            let nombre = nombre.lines().next().unwrap_or("").to_string();
            hecho(nombre, Catalogo::nuevo(idioma), sin_nombre);
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo esperar el nombre del grupo");
    }
}

// ---------------------------------------------------------------------------
// Devolver cada ventana a su sitio

/// Lo que se le va a aplicar a una ventana que aun no ha nacido, o que ya
/// estaba abierta. Con su hora, para no esperar para siempre a una ventana
/// que no llega (un PDF que no se deja leer).
static PENDIENTES: Mutex<Vec<(Clase, Colocacion, Instant)>> = Mutex::new(Vec::new());
static VIGILANDO: AtomicBool = AtomicBool::new(false);
/// Cuanto se espera a que nazca una ventana del grupo. Un lector de PDF
/// grande tarda en abrir en el equipo suelo; pasado esto, se deja.
const ESPERA: Duration = Duration::from_secs(20);

/// Los monitores de ahora y lo que hay que sumar a una colocacion (que va en
/// coordenadas del area de trabajo del principal) para pasarla a pantalla.
fn pantallas() -> (Vec<Pantalla>, (i32, i32)) {
    let Ok(d) = pindesk_capture::enumerar_monitores() else {
        return (Vec::new(), (0, 0));
    };
    let caja = |r: pindesk_geom::Rect| Caja {
        x: r.x,
        y: r.y,
        ancho: r.ancho as i32,
        alto: r.alto as i32,
    };
    let desfase = d.principal().map_or((0, 0), |p| {
        (p.area_trabajo.x - p.area.x, p.area_trabajo.y - p.area.y)
    });
    let v = d
        .monitores()
        .iter()
        .map(|m| Pantalla {
            area: caja(m.area),
            trabajo: caja(m.area_trabajo),
            escala_por_cien: m.escala_por_cien,
            principal: m.principal,
        })
        .collect();
    (v, desfase)
}

/// La colocacion guardada, encajada en los monitores de ahora (si cambiaron:
/// otro monitor, otra escala, uno menos).
fn encajada(c: &Colocacion, escala: u32) -> Colocacion {
    let (p, (dx, dy)) = pantallas();
    if p.is_empty() {
        return *c;
    }
    let (l, t, r, b) = c.lados();
    let e = gt::encajar(Caja::de_lados(l + dx, t + dy, r + dx, b + dy), escala, &p);
    c.con_lados((e.x - dx, e.y - dy, e.derecha() - dx, e.abajo() - dy))
}

/// La colocacion que espera una ventana de esa clase, si la hay. La toma el
/// editor de notas antes de ensenarse, y asi nace ya en su sitio; las demas
/// ventanas las coloca el vigia al verlas aparecer.
pub fn tomar_colocacion(clase: &Clase) -> Option<Colocacion> {
    let mut v = PENDIENTES.lock().ok()?;
    let i = v.iter().position(|(c, _, _)| c == clase)?;
    Some(v.remove(i).1)
}

fn colocar_cuando_salga(clase: Clase, c: Colocacion) {
    if let Ok(mut p) = PENDIENTES.lock() {
        p.retain(|(x, _, _)| *x != clase);
        p.push((clase, c, Instant::now()));
    }
    vigilar();
}

/// Coloca en su hilo lo que va apareciendo, y se va cuando no queda nada.
fn vigilar() {
    if VIGILANDO.swap(true, Ordering::SeqCst) {
        return;
    }
    let lanzado = std::thread::Builder::new()
        .name("grupos-ventanas".into())
        .spawn(|| {
            loop {
                let listos: Vec<(isize, Colocacion)> = {
                    let Ok(mut v) = PENDIENTES.lock() else { break };
                    v.retain(|(_, _, desde)| desde.elapsed() < ESPERA);
                    let hay = abiertas();
                    let mut listos = Vec::new();
                    v.retain(|(clase, c, _)| match hay.iter().find(|(k, _)| k == clase) {
                        Some((_, h)) => {
                            listos.push((*h, *c));
                            false
                        }
                        None => true,
                    });
                    if v.is_empty() && listos.is_empty() {
                        break;
                    }
                    listos
                };
                for (h, c) in listos {
                    if !colocacion::poner(h, &c) {
                        tracing::warn!("no se pudo devolver una ventana a su sitio");
                    }
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            VIGILANDO.store(false, Ordering::SeqCst);
        });
    if lanzado.is_err() {
        VIGILANDO.store(false, Ordering::SeqCst);
    }
}

/// Lo que hace falta para abrir las ventanas de un grupo.
#[derive(Clone)]
pub struct Lanzador {
    pub idioma: pindesk_store::Idioma,
    pub ubicacion: Ubicacion,
    pub opciones: crate::ventana_chat::OpcionesLienzo,
}

/// La ruta que se abre de verdad: la suya o, si ya no esta, la copia que
/// guardo el grupo. `None` si no hay ninguna.
fn ruta_a_abrir(raiz: &Path, ruta: &Path) -> Option<PathBuf> {
    if ruta.is_file() {
        return Some(ruta.to_path_buf());
    }
    let copia = copia_de(raiz, ruta)?;
    copia.is_file().then_some(copia)
}

/// Abre lo que es `clase`. `Some(clase)` con lo que se abrio de verdad (la
/// copia de un fichero que ya no esta, o la misma clase), `None` si no se
/// pudo.
fn lanzar(l: &Lanzador, clase: &Clase) -> Option<Clase> {
    match clase {
        Clase::Lector { ruta } => {
            let raiz = l.ubicacion.raiz();
            let ruta = ruta_a_abrir(raiz, ruta)?;
            devolver_de_paso(raiz, &ruta);
            // Como el doble clic: el pin de Office para los suyos, lo demas
            // en su lector.
            if crate::pin_office::se_abre(&ruta) {
                crate::pin_office::lanzar(l.idioma, l.ubicacion.clone(), &ruta);
            } else if !crate::lector::abrir_en_su_lector(
                l.idioma,
                &l.ubicacion,
                &ruta,
                &pindesk_docs::nombre(&ruta),
            ) {
                return None;
            }
            Some(Clase::Lector { ruta })
        }
        Clase::Lienzo {
            proyecto,
            referencia,
        } => {
            // En su hilo, como el lienzo que abre el universo: el que pide
            // el grupo (el chat o la bandeja) sigue atendiendo.
            let (raiz, proyecto, referencia, opciones) = (
                l.ubicacion.raiz().to_path_buf(),
                proyecto.clone(),
                referencia.clone(),
                l.opciones,
            );
            std::thread::Builder::new()
                .name("lienzo-del-grupo".into())
                .spawn(move || {
                    let _com = pindesk_shell::ComDelHilo::iniciar();
                    crate::abrir_hoja::abrir_hoja(&raiz, &proyecto, &referencia, opciones);
                    // La burbuja del chat tiene que ensenar lo dibujado.
                    crate::ventana_chat::refrescar();
                })
                .ok()?;
            Some(clase.clone())
        }
        Clase::Nota { destino } => {
            if let crate::notas_md::Destino::Fichero { ruta } = destino
                && !ruta.is_file()
            {
                return None;
            }
            crate::notas_md::abrir(l.idioma, l.ubicacion.clone(), destino.clone());
            Some(clase.clone())
        }
        // Los pines los abre su gestor (`abrir_miembro`).
        Clase::Pin { .. } => None,
    }
}

/// El nombre de un miembro para el gestor y los avisos.
fn nombre_de(m: &Miembro, pines: Option<&Pines>, textos: &Catalogo) -> String {
    match &m.clase {
        Clase::Lector { ruta } => pindesk_docs::nombre(ruta),
        Clase::Nota {
            destino: crate::notas_md::Destino::Fichero { ruta },
        } => pindesk_docs::nombre(ruta),
        Clase::Nota { .. } => textos.t("grupos-tipo-nota"),
        Clase::Lienzo { .. } => textos.t("grupos-tipo-lienzo"),
        Clase::Pin { entrada } => pines
            .and_then(|p| p.nombre_del_pin(*entrada))
            .unwrap_or_else(|| format!("{} {entrada}", textos.t("grupos-tipo-pin"))),
    }
}

/// Si ya no se puede abrir (el fichero ya no esta y no hay copia, el pin se
/// elimino del almacen).
fn falta(m: &Miembro, pines: Option<&Pines>, raiz: &Path) -> bool {
    match &m.clase {
        Clase::Lector { ruta } => ruta_a_abrir(raiz, ruta).is_none(),
        Clase::Nota {
            destino: crate::notas_md::Destino::Fichero { ruta },
        } => !ruta.is_file(),
        Clase::Pin { entrada } => pines.is_some_and(|p| !p.pin_existe(*entrada)),
        _ => false,
    }
}

fn esta_abierto(m: &Miembro, pines: Option<&Pines>) -> bool {
    match &m.clase {
        Clase::Pin { entrada } => pines.is_some_and(|p| p.pin_abierto(*entrada)),
        c => ventana_abierta(c).is_some(),
    }
}

/// Abre (o coloca, si ya estaba abierto) un miembro. `false` si no se pudo.
fn abrir_miembro(cx: &mut Contexto, m: &Miembro) -> bool {
    if let Clase::Pin { entrada } = m.clase {
        let Some(p) = cx.pines.as_deref_mut() else {
            return false;
        };
        let Ok(d) = pindesk_capture::enumerar_monitores() else {
            return false;
        };
        return p.abrir_pin_del_grupo(entrada, m.pin, &d);
    }
    let destino = encajada(&m.colocacion, m.escala_por_cien);
    // Lo de antes (sin rectangulo) se abre donde le toque.
    let con_sitio = m.colocacion != Colocacion::default();
    if ventana_abierta(&m.clase).is_some() {
        if con_sitio {
            colocar_cuando_salga(m.clase.clone(), destino);
        }
        return true;
    }
    match lanzar(cx.lanzador, &m.clase) {
        Some(abierta) => {
            if con_sitio {
                colocar_cuando_salga(abierta, destino);
            }
            true
        }
        None => {
            tracing::info!(clase = ?m.clase, "un miembro del grupo ya no se puede abrir");
            false
        }
    }
}

/// Cierra un miembro abierto y devuelve el miembro con donde estaba.
fn cerrar_miembro(cx: &mut Contexto, m: &Miembro) -> Miembro {
    let mut m = m.clone();
    match m.clase {
        Clase::Pin { entrada } => {
            if let Some(p) = cx.pines.as_deref_mut()
                && p.pin_abierto(entrada)
                && let Some(sitio) = p.cerrar_pin_del_grupo(entrada)
            {
                m.pin = Some(sitio);
                m.escala_por_cien = sitio.escala_por_cien;
            }
        }
        ref c => {
            if let Some(h) = ventana_abierta(c) {
                if let Some(col) = colocacion::leer(h) {
                    m.colocacion = col;
                    m.escala_por_cien = colocacion::escala_de(h);
                }
                // Lo de su ✕ ya esta apuntado aqui: que no lo pise despues.
                if let Ok(mut u) = ULTIMAS.lock() {
                    u.retain(|(x, _, _)| x != c);
                }
                colocacion::pedir_que_se_cierre(h);
            }
        }
    }
    m
}

/// **Abre un grupo**: lo visible que no estaba abierto se abre, y todo
/// vuelve a su sitio. Lo demas que haya abierto no se toca (cerrar ventanas
/// del usuario sin preguntar seria perderle trabajo). Devuelve el aviso de
/// lo que ya no se encontro, si falta algo.
pub fn abrir_grupo(cx: &mut Contexto, id: &str) -> Option<String> {
    let raiz = cx.raiz().to_path_buf();
    let g = cambiar(&raiz, |g| {
        g.actual = Some(id.to_string());
        g.grupo(id).cloned()
    })?;
    let mut faltan = Vec::new();
    for m in g.miembros.iter().filter(|m| m.visible) {
        if !abrir_miembro(cx, m) {
            faltan.push(nombre_de(m, cx.pines.as_deref(), cx.textos));
        }
    }
    aviso_de_faltan(cx.textos, &faltan)
}

fn aviso_de_faltan(textos: &Catalogo, faltan: &[String]) -> Option<String> {
    if faltan.is_empty() {
        return None;
    }
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("nombres", faltan.join(", "));
    Some(textos.t_args("grupos-faltan", &a))
}

/// **Cierra un grupo**: apunta donde esta cada cosa y la cierra. Lo de un
/// miembro que tambien este en otro grupo abierto se cierra igual: se pidio
/// cerrar este.
pub fn cerrar_grupo(cx: &mut Contexto, id: &str) {
    let raiz = cx.raiz().to_path_buf();
    let Some(g) = leer(&raiz).grupo(id).cloned() else {
        return;
    };
    let cerrados: Vec<Miembro> = g
        .miembros
        .iter()
        .map(|m| {
            if esta_abierto(m, cx.pines.as_deref()) {
                cerrar_miembro(cx, m)
            } else {
                m.clone()
            }
        })
        .collect();
    cambiar(&raiz, |todos| {
        for m in &cerrados {
            match m.pin {
                Some(p) => {
                    todos.recolocar_pin(&m.clase, p);
                }
                None => {
                    todos.recolocar(&m.clase, &m.colocacion, m.escala_por_cien);
                }
            }
        }
    });
}

/// **Ocultar o ensenar un miembro** (el ojo): oculto se cierra y no se abre
/// con el grupo; ensenado se abre donde estaba.
pub fn alternar_miembro(cx: &mut Contexto, id: &str, i: usize) -> Option<String> {
    let raiz = cx.raiz().to_path_buf();
    let m = leer(&raiz).grupo(id)?.miembros.get(i)?.clone();
    if m.visible {
        let cerrado = if esta_abierto(&m, cx.pines.as_deref()) {
            cerrar_miembro(cx, &m)
        } else {
            m.clone()
        };
        cambiar(&raiz, |g| {
            if let Some(x) = g.grupo_mut(id).and_then(|g| g.miembros.get_mut(i))
                && x.clase == cerrado.clase
            {
                *x = gt::Miembro {
                    visible: false,
                    ..cerrado
                };
            }
        });
        None
    } else {
        cambiar(&raiz, |g| g.poner_visible(id, i, true));
        (!abrir_miembro(cx, &m))
            .then(|| aviso_de_faltan(cx.textos, &[nombre_de(&m, cx.pines.as_deref(), cx.textos)]))
            .flatten()
    }
}

/// Todo lo abierto ahora: las ventanas apuntadas y los pines a la vista.
fn todo_lo_abierto(cx: &Contexto) -> Vec<Miembro> {
    let mut v = fotografiar();
    for m in &v {
        if let Clase::Lector { ruta } = &m.clase {
            copiar_si_es_temporal(cx.raiz(), ruta);
        }
    }
    if let Some(p) = cx.pines.as_deref() {
        v.extend(
            p.pines_a_la_vista()
                .into_iter()
                .map(|(id, sitio)| Miembro::de_pin(Clase::Pin { entrada: id }, sitio)),
        );
    }
    v
}

/// **Al salir de PinDesk**: lo abierto de cada grupo apunta donde esta,
/// para que mañana el grupo vuelva asi aunque no se cerrara.
pub fn al_salir(cx: &Contexto) {
    let raiz = cx.raiz().to_path_buf();
    if leer(&raiz).grupos.is_empty() {
        return;
    }
    let abiertos = todo_lo_abierto(cx);
    cambiar(&raiz, |g| {
        for m in &abiertos {
            match m.pin {
                Some(p) => {
                    g.recolocar_pin(&m.clase, p);
                }
                None => {
                    g.recolocar(&m.clase, &m.colocacion, m.escala_por_cien);
                }
            }
        }
    });
    // Lo de paso de lo abierto con el espacio se borra al arrancar
    // (`guardar_de_paso::iniciar`): lo de los grupos se guarda ya.
    for m in &abiertos {
        if let Clase::Lector { ruta } = &m.clase {
            let temporal = crate::guardar_de_paso::carpeta_de_paso(&raiz)
                .join(pindesk_docs::junto::nombre_temporal(ruta));
            if temporal.is_dir() {
                al_borrar_de_paso(&temporal);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Las copias del grupo (lo temporal)

/// Si un fichero vive en una carpeta que se vacia sola: la temporal de
/// Windows (un adjunto abierto desde el correo) o la cache de PinDesk.
fn es_temporal(raiz: &Path, ruta: &Path) -> bool {
    ruta.starts_with(std::env::temp_dir()) || ruta.starts_with(raiz.join("cache"))
}

/// Donde guarda el grupo la copia de `ruta` (si es temporal).
fn copia_de(raiz: &Path, ruta: &Path) -> Option<PathBuf> {
    Some(
        carpeta(raiz)
            .join("archivos")
            .join(pindesk_docs::junto::nombre_temporal(ruta))
            .join(ruta.file_name()?),
    )
}

/// Un fichero temporal que entra en un grupo se copia al grupo: si se borra,
/// el grupo abre la copia.
fn copiar_si_es_temporal(raiz: &Path, ruta: &Path) {
    if !es_temporal(raiz, ruta) || !ruta.is_file() {
        return;
    }
    let Some(copia) = copia_de(raiz, ruta) else {
        return;
    };
    let hecho = copia
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::copy(ruta, &copia).map(|_| ()));
    if let Err(e) = hecho {
        tracing::warn!(?e, "no se pudo copiar al grupo un fichero temporal");
    }
}

/// La carpeta del grupo donde se guarda lo de paso de un documento.
fn de_paso_del_grupo(raiz: &Path, nombre: &str) -> PathBuf {
    carpeta(raiz).join("de-paso").join(nombre)
}

fn copiar_carpeta(desde: &Path, a: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(a)?;
    for e in std::fs::read_dir(desde)? {
        let e = e?;
        let destino = a.join(e.file_name());
        if e.file_type()?.is_dir() {
            copiar_carpeta(&e.path(), &destino)?;
        } else {
            std::fs::copy(e.path(), destino)?;
        }
    }
    Ok(())
}

/// **Se va a borrar la carpeta temporal de un documento abierto con el
/// espacio** (`guardar_de_paso::Temporal`, al cerrarse su ventana). Si el
/// documento es de un grupo, lo suyo (por donde iba, lo anotado) se copia
/// antes a la carpeta del grupo.
pub fn al_borrar_de_paso(temporal: &Path) {
    let (Some(u), Some(nombre)) = (crate::oscuro::ubicacion(), temporal.file_name()) else {
        return;
    };
    let nombre = nombre.to_string_lossy().into_owned();
    let es_de_un_grupo = MIEMBROS.lock().is_ok_and(|m| {
        m.iter().any(|c| match c {
            Clase::Lector { ruta } => pindesk_docs::junto::nombre_temporal(ruta) == nombre,
            _ => false,
        })
    });
    if !es_de_un_grupo {
        return;
    }
    let destino = de_paso_del_grupo(u.raiz(), &nombre);
    let _ = std::fs::remove_dir_all(&destino);
    if let Err(e) = copiar_carpeta(temporal, &destino) {
        tracing::warn!(
            ?e,
            "no se pudo guardar en el grupo lo de paso de un documento"
        );
    }
}

/// Antes de reabrir un documento de un grupo que se abrio con el espacio: lo
/// suyo vuelve a su carpeta temporal y se sigue leyendo de paso.
fn devolver_de_paso(raiz: &Path, ruta: &Path) {
    let nombre = pindesk_docs::junto::nombre_temporal(ruta);
    let guardado = de_paso_del_grupo(raiz, &nombre);
    if !guardado.is_dir() {
        return;
    }
    crate::guardar_de_paso::apuntar_vista_rapida(&[ruta.to_path_buf()]);
    let temporal = crate::guardar_de_paso::carpeta_de_paso(raiz).join(&nombre);
    if !temporal.exists()
        && let Err(e) = copiar_carpeta(&guardado, &temporal)
    {
        tracing::warn!(
            ?e,
            "no se pudo devolver lo de paso de un documento del grupo"
        );
    }
}

// ---------------------------------------------------------------------------
// El gestor (el menu)

const ID_GUARDAR: u32 = 1;
const ID_NADA: u32 = 2;
/// Cada grupo tiene sus cien numeros a partir de aqui.
const BASE: u32 = 1000;
const POR_GRUPO: u32 = 100;
const ABRIR: u32 = 0;
const CERRAR: u32 = 1;
const ANADIR: u32 = 2;
const USAR: u32 = 3;
const RENOMBRAR: u32 = 4;
const BORRAR: u32 = 5;
/// Los miembros (el ojo) desde aqui, y quitar cada uno desde `QUITAR`.
const MIEMBRO: u32 = 10;
const QUITAR: u32 = 55;
/// Cuantos miembros caben en el menu de un grupo.
const MIEMBROS_EN_EL_MENU: usize = (QUITAR - MIEMBRO) as usize;

/// Lo que se eligio en el gestor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Accion {
    GuardarLoAbierto,
    Abrir(usize),
    Cerrar(usize),
    AnadirLoAbierto(usize),
    Usar(usize),
    Renombrar(usize),
    Borrar(usize),
    Alternar(usize, usize),
    Quitar(usize, usize),
}

fn id_de(grupo: usize, que: u32) -> u32 {
    BASE + grupo as u32 * POR_GRUPO + que
}

/// El numero del menu, en lo que es (puro: se prueba).
fn accion_de(id: u32) -> Option<Accion> {
    if id == ID_GUARDAR {
        return Some(Accion::GuardarLoAbierto);
    }
    let n = id.checked_sub(BASE)?;
    let (g, que) = ((n / POR_GRUPO) as usize, n % POR_GRUPO);
    Some(match que {
        ABRIR => Accion::Abrir(g),
        CERRAR => Accion::Cerrar(g),
        ANADIR => Accion::AnadirLoAbierto(g),
        USAR => Accion::Usar(g),
        RENOMBRAR => Accion::Renombrar(g),
        BORRAR => Accion::Borrar(g),
        q if (MIEMBRO..QUITAR).contains(&q) => Accion::Alternar(g, (q - MIEMBRO) as usize),
        q if (QUITAR..POR_GRUPO).contains(&q) => Accion::Quitar(g, (q - QUITAR) as usize),
        _ => return None,
    })
}

/// Lo que dice cada miembro en el gestor: su nombre y, si ya no se puede
/// abrir, que no se encuentra.
struct Fila {
    nombre: String,
    visible: bool,
}

/// Las entradas del gestor (puro: se prueba).
fn entradas(
    hay: usize,
    grupos: &Grupos,
    filas: &[Vec<Fila>],
    textos: &Catalogo,
) -> Vec<EntradaRica> {
    let mut v = vec![EntradaRica::de(ID_NADA, textos.t("grupos-pista"))];
    if hay == 0 {
        v.push(EntradaRica::de(ID_NADA, textos.t("grupos-nada-abierto")));
    } else {
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("n", hay);
        v.push(EntradaRica::de(
            ID_GUARDAR,
            textos.t_args("grupos-guardar", &a),
        ));
    }
    if !grupos.grupos.is_empty() {
        v.push(EntradaRica::raya());
    }
    for (i, g) in grupos.grupos.iter().enumerate() {
        let mut hijas = vec![
            EntradaRica::de(id_de(i, ABRIR), textos.t("grupos-abrir-todo")),
            EntradaRica::de(id_de(i, CERRAR), textos.t("grupos-cerrar-todo")),
            EntradaRica::raya(),
        ];
        let suyas = filas.get(i).map(Vec::as_slice).unwrap_or(&[]);
        if suyas.is_empty() {
            hijas.push(EntradaRica::de(ID_NADA, textos.t("grupos-vacio")));
        }
        for (j, f) in suyas.iter().take(MIEMBROS_EN_EL_MENU).enumerate() {
            hijas.push(EntradaRica {
                marcada: f.visible,
                ..EntradaRica::de(id_de(i, MIEMBRO + j as u32), f.nombre.clone())
            });
        }
        hijas.push(EntradaRica::raya());
        hijas.push(EntradaRica::de(
            id_de(i, ANADIR),
            textos.t("grupos-anadir-abierto"),
        ));
        hijas.push(EntradaRica {
            marcada: grupos.actual.as_deref() == Some(g.id.as_str()),
            ..EntradaRica::de(id_de(i, USAR), textos.t("grupos-usar-atajo"))
        });
        if !suyas.is_empty() {
            hijas.push(EntradaRica::submenu(
                textos.t("grupos-quitar"),
                suyas
                    .iter()
                    .take(MIEMBROS_EN_EL_MENU)
                    .enumerate()
                    .map(|(j, f)| EntradaRica::de(id_de(i, QUITAR + j as u32), f.nombre.clone()))
                    .collect(),
            ));
        }
        hijas.push(EntradaRica::de(
            id_de(i, RENOMBRAR),
            textos.t("grupos-renombrar"),
        ));
        hijas.push(EntradaRica::de(
            id_de(i, BORRAR),
            con_nombre(textos, "grupos-borrar", &g.nombre),
        ));
        let etiqueta = if grupos.actual.as_deref() == Some(g.id.as_str()) {
            format!("{} · Ctrl+G", etiqueta_de_grupo(g))
        } else {
            etiqueta_de_grupo(g)
        };
        v.push(EntradaRica::submenu(etiqueta, hijas));
    }
    v
}

/// Pide el nombre y guarda `hay` como un grupo nuevo (el aviso, al acabar).
fn guardar_como_grupo_nuevo(textos: &Catalogo, grupos: &Grupos, raiz: PathBuf, hay: Vec<Miembro>) {
    pedir_nombre(textos, grupos, "", move |nombre, textos, sin_nombre| {
        let nombre = cambiar(&raiz, |g| {
            let id = g.con_grupo(&nombre, hay, ahora(), &sin_nombre);
            g.grupo(&id).map(|x| x.nombre.clone())
        });
        if let Some(n) = nombre {
            avisar_luego(con_nombre(&textos, "grupos-guardado", &n));
        }
    });
}

// ---------------------------------------------------------------------------
// Los grupos en el menu del icono de la bandeja (el dueno, 6-dic-2026: «para
// abrir los grupos, le de clic derecho al icono de PinDesk y aparezcan»).

/// Si algo de lo visible del grupo esta abierto ahora: entonces sale con ✓
/// en el menu del icono y pulsarlo lo cierra.
fn grupo_abierto(g: &Grupo, pines: Option<&Pines>) -> bool {
    g.miembros
        .iter()
        .any(|m| m.visible && esta_abierto(m, pines))
}

/// **Los grupos para el menu del icono**: su etiqueta («Obra · 3») y si
/// esta abierto, en el orden del fichero (el de `grupo_de_id`).
pub fn para_la_bandeja(raiz: &Path, pines: Option<&Pines>) -> Vec<(String, bool)> {
    leer(raiz)
        .grupos
        .iter()
        .map(|g| (etiqueta_de_grupo(g), grupo_abierto(g, pines)))
        .collect()
}

/// **El grupo `i` pulsado en el menu del icono**: si estaba abierto se
/// cierra entero (apuntando donde estaba cada cosa); si no, se abre todo
/// donde estaba. Devuelve el aviso que haya que dar.
pub fn alternar_grupo(cx: &mut Contexto, i: usize) -> Option<String> {
    let g = leer(cx.raiz()).grupos.get(i)?.clone();
    if grupo_abierto(&g, cx.pines.as_deref()) {
        cerrar_grupo(cx, &g.id);
        None
    } else {
        abrir_grupo(cx, &g.id)
    }
}

/// **Lo que otro programa pide de los grupos** (pedido `grupo`, 7-dic-2026:
/// rustyfiles, el gestor de archivos del dueño). Ya mirado en
/// `pedidos::pedido_de_grupo`: las rutas existen y el grupo tiene nombre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PedidoDeGrupo {
    /// Meter estos ficheros en el grupo `nombre` (por id o nombre; sin el,
    /// el de Ctrl+G; sin ninguno, uno nuevo) y abrirlos, como Ctrl+G sobre
    /// un fichero abierto con la vista rapida.
    Anadir {
        rutas: Vec<PathBuf>,
        nombre: Option<String>,
    },
    /// Abrir el grupo (id o nombre) con sus posiciones, como el submenu
    /// «Grupos» del icono.
    Abrir(String),
    /// Cerrarlo, apuntando donde estaba cada cosa.
    Cerrar(String),
}

/// Que miembro es un fichero que manda otro programa, como lo apuntaria
/// su ventana al abrirse con la vista rapida: un Markdown o un texto, en el
/// editor de notas; un documento, en su lector (o en el pin de Office).
/// `None` si se abre como un pin (una foto, una ficha): ese lo hace
/// [`atender_pedido`] con el gestor de pines.
fn clase_de_fichero(ruta: &Path) -> Option<Clase> {
    use crate::DestinoDeFichero as D;
    match crate::destino_de_fichero(ruta) {
        D::Nota => Some(Clase::Nota {
            destino: crate::notas_md::Destino::Fichero {
                ruta: ruta.to_path_buf(),
            },
        }),
        // El pin de Office por el previsualizador de Windows a secas no lo
        // abre `lanzar`: ese, como pin.
        D::Office if !crate::pin_office::se_abre(ruta) => None,
        D::Office | D::Lector => Some(Clase::Lector {
            ruta: ruta.to_path_buf(),
        }),
        _ => None,
    }
}

/// **Hace el pedido `grupo`** en el bucle principal. Devuelve el aviso.
pub fn atender_pedido(cx: &mut Contexto, pedido: PedidoDeGrupo) -> Option<String> {
    let raiz = cx.raiz().to_path_buf();
    let id_de = |cual: &str| leer(&raiz).buscar(cual).map(|g| g.id.clone());
    match pedido {
        PedidoDeGrupo::Abrir(cual) => match id_de(&cual) {
            Some(id) => abrir_grupo(cx, &id),
            None => Some(con_nombre(cx.textos, "grupos-pedido-no-existe", &cual)),
        },
        PedidoDeGrupo::Cerrar(cual) => match id_de(&cual) {
            Some(id) => {
                cerrar_grupo(cx, &id);
                None
            }
            None => Some(con_nombre(cx.textos, "grupos-pedido-no-existe", &cual)),
        },
        PedidoDeGrupo::Anadir { rutas, nombre } => anadir_ficheros(cx, &rutas, nombre.as_deref()),
    }
}

/// `anadir` del pedido `grupo`: cada fichero entra en el grupo (lo que ya
/// estaba se queda donde estaba) y se abre; una foto, como pin. Lo que no
/// puede ser de un grupo (una ficha de archivo, un audio) se dice.
fn anadir_ficheros(cx: &mut Contexto, rutas: &[PathBuf], nombre: Option<&str>) -> Option<String> {
    // Como Ctrl+G: es la funcion de los grupos.
    if !crate::hoja_pro::exigir(pindesk_cuenta::ids::GRUPOS_VENTANAS) {
        return None;
    }
    let raiz = cx.raiz().to_path_buf();
    let sin_nombre = cx.textos.t("grupos-sin-nombre");
    let id = cambiar(&raiz, |g| g.para_anadir(nombre, ahora(), &sin_nombre));
    let mut anadidos = Vec::new();
    let mut fuera = Vec::new();
    for ruta in rutas {
        let m = match clase_de_fichero(ruta) {
            Some(clase) => {
                if let Clase::Lector { ruta } = &clase {
                    copiar_si_es_temporal(&raiz, ruta);
                }
                Miembro::nuevo(clase, Colocacion::default(), 0)
            }
            None => match pinear_foto_del_grupo(cx, ruta) {
                Some(m) => m,
                None => {
                    fuera.push(pindesk_docs::nombre(ruta));
                    continue;
                }
            },
        };
        // Primero al grupo (asi su ventana se apunta al cerrarse) y luego
        // se abre: el pin ya lo esta.
        let puesto = cambiar(&raiz, |g| {
            g.con_miembro_sin_mover(&id, m.clone(), ahora())?;
            g.grupo(&id)?
                .miembros
                .iter()
                .find(|x| x.clase == m.clase)
                .cloned()
        });
        let Some(m) = puesto else {
            fuera.push(pindesk_docs::nombre(ruta));
            continue;
        };
        if matches!(m.clase, Clase::Pin { .. }) || abrir_miembro(cx, &m) {
            anadidos.push(pindesk_docs::nombre(ruta));
        } else {
            fuera.push(pindesk_docs::nombre(ruta));
        }
    }
    let nombre_del_grupo = leer(&raiz).grupo(&id).map(|g| g.nombre.clone())?;
    let mut avisos = Vec::new();
    if !anadidos.is_empty() {
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("nombre", nombre_del_grupo);
        a.set("nombres", anadidos.join(", "));
        avisos.push(cx.textos.t_args("grupos-pedido-anadidos", &a));
    }
    if !fuera.is_empty() {
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("nombres", fuera.join(", "));
        avisos.push(cx.textos.t_args("grupos-pedido-no-se-agrupan", &a));
    }
    (!avisos.is_empty()).then(|| avisos.join("\n"))
}

/// Una foto como pin del grupo (lo que haria la vista rapida con ella), con
/// donde salio. `None` si no es una foto que se pueda pinear.
fn pinear_foto_del_grupo(cx: &mut Contexto, ruta: &Path) -> Option<Miembro> {
    let p = cx.pines.as_deref_mut()?;
    let d = pindesk_capture::enumerar_monitores().ok()?;
    let monitor = d.principal()?.to_owned();
    let entrada = p
        .pinear_foto(ruta, &monitor)
        .map_err(|e| tracing::info!(?e, ruta = %ruta.display(), "no se pinea como foto del grupo"))
        .ok()?;
    let sitio = p.sitio_del_pin(entrada);
    Some(Miembro::de_pin(Clase::Pin { entrada }, sitio))
}

/// **«Guardar lo abierto como grupo nuevo…»** del menu del icono: pide el
/// nombre y guarda todo lo abierto. Sin nada abierto, lo dice.
pub fn guardar_lo_abierto(cx: &mut Contexto) -> Option<String> {
    let hay = todo_lo_abierto(cx);
    if hay.is_empty() {
        return Some(cx.textos.t("grupos-nada-abierto"));
    }
    let raiz = cx.raiz().to_path_buf();
    let grupos = leer(&raiz);
    guardar_como_grupo_nuevo(cx.textos, &grupos, raiz, hay);
    None
}

/// **El gestor de los grupos**, donde este el raton: guardar todo lo
/// abierto como grupo y, por grupo, abrir y cerrar todo, ocultar o ensenar
/// cada miembro, añadir lo abierto, el de Ctrl+G, quitar, renombrar y
/// borrar. Devuelve un aviso para ensenar, si hay que decir algo.
pub fn menu(cx: &mut Contexto) -> Option<String> {
    let raiz = cx.raiz().to_path_buf();
    let grupos = leer(&raiz);
    let hay = todo_lo_abierto(cx);
    let filas: Vec<Vec<Fila>> = grupos
        .grupos
        .iter()
        .map(|g| {
            g.miembros
                .iter()
                .map(|m| {
                    let mut nombre = nombre_de(m, cx.pines.as_deref(), cx.textos);
                    if falta(m, cx.pines.as_deref(), &raiz) {
                        nombre = format!("{nombre} · {}", cx.textos.t("grupos-falta-archivo"));
                    }
                    Fila {
                        nombre,
                        visible: m.visible,
                    }
                })
                .collect()
        })
        .collect();
    let lista = entradas(hay.len(), &grupos, &filas, cx.textos);
    let accion = accion_de(colocacion::menu_rico_sin_duena(&lista)?)?;
    let id_de_grupo = |i: usize| grupos.grupos.get(i).map(|g| g.id.clone());
    match accion {
        Accion::GuardarLoAbierto => {
            guardar_como_grupo_nuevo(cx.textos, &grupos, raiz, hay);
            None
        }
        Accion::Abrir(i) => abrir_grupo(cx, &id_de_grupo(i)?),
        Accion::Cerrar(i) => {
            cerrar_grupo(cx, &id_de_grupo(i)?);
            None
        }
        Accion::AnadirLoAbierto(i) => {
            let id = id_de_grupo(i)?;
            let nombre = cambiar(&raiz, |g| {
                for m in hay {
                    g.con_miembro(&id, m, ahora());
                }
                g.grupo(&id).map(|x| x.nombre.clone())
            })?;
            Some(con_nombre(cx.textos, "grupos-anadido", &nombre))
        }
        Accion::Usar(i) => {
            let id = id_de_grupo(i)?;
            cambiar(&raiz, |g| g.actual = Some(id));
            None
        }
        Accion::Renombrar(i) => {
            let g = grupos.grupos.get(i)?;
            let id = g.id.clone();
            pedir_nombre(cx.textos, &grupos, &g.nombre, move |nombre, _, _| {
                cambiar(&raiz, |g| g.renombrar(&id, &nombre));
            });
            None
        }
        Accion::Borrar(i) => {
            let id = id_de_grupo(i)?;
            cambiar(&raiz, |g| g.sin_grupo(&id));
            None
        }
        Accion::Alternar(i, j) => alternar_miembro(cx, &id_de_grupo(i)?, j),
        Accion::Quitar(i, j) => {
            let id = id_de_grupo(i)?;
            cambiar(&raiz, |g| g.sin_miembro(&id, j));
            None
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn c(x: i32, ancho: i32) -> Colocacion {
        Colocacion {
            mostrar: 1,
            banderas: 0,
            izquierda: x,
            arriba: 0,
            derecha: x + ancho,
            abajo: 600,
            min_x: -1,
            min_y: -1,
            max_x: -1,
            max_y: -1,
        }
    }

    fn lector(ruta: &str) -> Miembro {
        Miembro::nuevo(Clase::Lector { ruta: ruta.into() }, c(0, 800), 100)
    }

    fn textos() -> Catalogo {
        Catalogo::nuevo(pindesk_store::Idioma::Espanol)
    }

    #[test]
    fn los_grupos_se_escriben_y_se_leen_igual_con_todas_las_clases() {
        let dir = std::env::temp_dir().join(format!("pixpin-grupos-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut g = Grupos::default();
        let id = g.con_grupo(
            "Obra",
            vec![
                lector("C:\\a.pdf"),
                Miembro::nuevo(
                    Clase::Lienzo {
                        proyecto: "p1".into(),
                        referencia: "d1".into(),
                    },
                    c(10, 300),
                    125,
                ),
                Miembro::nuevo(
                    Clase::Nota {
                        destino: crate::notas_md::Destino::Mensaje {
                            proyecto: "p1".into(),
                            codigo: "U1".into(),
                        },
                    },
                    c(20, 500),
                    100,
                ),
                Miembro::de_pin(Clase::Pin { entrada: 9 }, None),
            ],
            5,
            "Grupo",
        );
        g.poner_visible(&id, 1, false);
        escribir(&dir, &g).unwrap();
        assert_eq!(leer(&dir), g);
        assert!(!dir.join("grupos-de-ventanas.json.tmp").exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn el_fichero_de_antes_se_sigue_leyendo() {
        let dir = std::env::temp_dir().join(format!("pixpin-grupos-v1-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let v1 = r#"[{"id":"g-1","nombre":"Obra","guardado":1,"ventanas":[
            {"clase":{"clase":"lector","ruta":"C:\\a.pdf"},
             "colocacion":{"mostrar":1,"banderas":0,"izquierda":0,"arriba":0,
                           "derecha":800,"abajo":600,"min_x":-1,"min_y":-1,
                           "max_x":-1,"max_y":-1}}]}]"#;
        std::fs::write(dir.join("grupos-de-ventanas.json"), v1).unwrap();
        let g = leer(&dir);
        assert_eq!(g.grupos[0].miembros[0].colocacion, c(0, 800));
        assert!(g.grupos[0].miembros[0].visible);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cada_numero_del_gestor_es_su_accion() {
        assert_eq!(accion_de(ID_GUARDAR), Some(Accion::GuardarLoAbierto));
        assert_eq!(accion_de(id_de(0, ABRIR)), Some(Accion::Abrir(0)));
        assert_eq!(accion_de(id_de(3, CERRAR)), Some(Accion::Cerrar(3)));
        assert_eq!(
            accion_de(id_de(2, MIEMBRO + 4)),
            Some(Accion::Alternar(2, 4))
        );
        assert_eq!(accion_de(id_de(1, QUITAR)), Some(Accion::Quitar(1, 0)));
        assert_eq!(accion_de(id_de(1, BORRAR)), Some(Accion::Borrar(1)));
        // Casos negativos: lo que no es nada.
        assert_eq!(accion_de(ID_NADA), None);
        assert_eq!(accion_de(id_de(0, 7)), None);
    }

    #[test]
    fn el_gestor_lista_cada_grupo_con_sus_miembros_y_su_ojo() {
        let t = textos();
        let mut g = Grupos::default();
        g.con_grupo("Obra", vec![lector("a.pdf"), lector("b.pdf")], 1, "Grupo");
        let filas = vec![vec![
            Fila {
                nombre: "a.pdf".into(),
                visible: true,
            },
            Fila {
                nombre: "b.pdf".into(),
                visible: false,
            },
        ]];
        let e = entradas(0, &g, &filas, &t);
        assert_eq!(e[1].id, ID_NADA, "sin nada abierto no se ofrece guardar");
        let grupo = e.last().unwrap();
        assert!(grupo.texto.starts_with("Obra · 2"));
        assert!(grupo.texto.ends_with("Ctrl+G"), "el de Ctrl+G se ve");
        let ojos: Vec<_> = grupo
            .hijas
            .iter()
            .filter(|h| accion_de(h.id).is_some_and(|a| matches!(a, Accion::Alternar(..))))
            .map(|h| (h.texto.clone(), h.marcada))
            .collect();
        assert_eq!(
            ojos,
            vec![("a.pdf".to_string(), true), ("b.pdf".to_string(), false)]
        );
        let e = entradas(3, &g, &filas, &t);
        assert_eq!(e[1].id, ID_GUARDAR);
    }

    #[test]
    fn una_ventana_apuntada_deja_de_contar_al_cerrarse() {
        let clase = Clase::Lector {
            ruta: "prueba-apunte-que-no-existe.pdf".into(),
        };
        let apunte = apuntar(clase.clone());
        assert!(ABIERTAS.lock().unwrap().iter().any(|r| r.clase == clase));
        // Sin ventana todavia no cuenta como abierta: no hay nada que colocar.
        assert!(ventana_abierta(&clase).is_none());
        drop(apunte);
        assert!(!ABIERTAS.lock().unwrap().iter().any(|r| r.clase == clase));
    }

    #[test]
    fn la_colocacion_pendiente_la_toma_una_sola_ventana() {
        let clase = Clase::Lector {
            ruta: "prueba-pendiente.pdf".into(),
        };
        PENDIENTES
            .lock()
            .unwrap()
            .push((clase.clone(), c(5, 400), Instant::now()));
        assert_eq!(tomar_colocacion(&clase), Some(c(5, 400)));
        assert_eq!(tomar_colocacion(&clase), None);
    }

    #[test]
    fn lo_temporal_se_copia_al_grupo_y_lo_demas_no() {
        let raiz = Path::new("C:\\datos");
        assert!(es_temporal(raiz, &std::env::temp_dir().join("adjunto.pdf")));
        assert!(es_temporal(
            raiz,
            Path::new("C:\\datos\\cache\\compartido\\a.pdf")
        ));
        assert!(!es_temporal(raiz, Path::new("D:\\obra\\plano.dwg")));
        let copia = copia_de(raiz, Path::new("D:\\obra\\plano.dwg")).unwrap();
        assert!(copia.starts_with("C:\\datos\\grupos\\archivos"));
        assert!(copia.ends_with("plano.dwg"));
    }
}
