//! **La voz de PinDesk en Linux** (manual de la voz y el chat del iPad,
//! 1-ene-2027): **Pokka Mini** para leer en voz alta y **TinyASR** para
//! dictar, los dos en Rust, en el procesador y sin internet tras bajarlos.
//!
//! - La voz del sistema (`spd-say`) queda de segunda opción y de reserva:
//!   mientras no esté bajado el modelo, o si se elige en Ajustes.
//! - Los modelos no van en la app: se pregunta una vez, con lo que pesan los
//!   dos juntos ([`modelo::falta_bajar`]), y si se dice que no, no se vuelve
//!   a preguntar: queda el botón en Ajustes.
//! - Tras bajarlo, el aparato **se mide una vez** (`afinar`) y se queda con
//!   el número de hilos más rápido.
//! - El modelo se abre al hacer falta y se suelta a los 2 minutos sin uso.
//! - Voces: mujer y hombre, y las **copiadas** con 5–10 segundos de
//!   grabación, que no salen del equipo (`<id>.voz` y `voces.json`, el mismo
//!   formato que el iPad).
//!
//! Todo lo lento va en un hilo; la pantalla pregunta con [`estado`] y se
//! repinta con el aviso que se da en [`iniciar`].

pub mod ajustes;
pub mod altavoz;
pub mod dictado;
pub mod modelo;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// **Lo que se elige en Ajustes › Voz y dictado** (de este equipo: no se
/// sincroniza).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ajustes {
    /// La de PinDesk (`true`) o la del sistema.
    pub pindesk: bool,
    /// «mujer», «hombre» o el id de una copiada.
    pub voz: String,
    /// De 0,75 a 2.
    pub velocidad: f32,
    /// Lo que dijo `afinar` (0: sin medir).
    pub nucleos: u32,
    pub veces: f64,
    /// Si ya se preguntó por bajar la voz.
    pub preguntado: bool,
}

impl Default for Ajustes {
    fn default() -> Self {
        Ajustes {
            pindesk: true,
            voz: "mujer".into(),
            velocidad: 1.0,
            nucleos: 0,
            veces: 0.0,
            preguntado: false,
        }
    }
}

fn fichero_ajustes() -> PathBuf {
    modelo::base().join("voz.json")
}

/// Los ajustes de voz de este equipo.
pub fn ajustes() -> Ajustes {
    std::fs::read(fichero_ajustes())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn guardar_ajustes(a: &Ajustes) {
    let f = fichero_ajustes();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Ok(t) = serde_json::to_vec_pretty(a) {
        let tmp = f.with_extension("json.tmp");
        if std::fs::write(&tmp, t).is_ok() {
            let _ = std::fs::rename(tmp, f);
        }
    }
}

/// Cambia los ajustes y se avisa a la pantalla.
pub fn cambiar(f: impl FnOnce(&mut Ajustes)) {
    let mut a = ajustes();
    f(&mut a);
    guardar_ajustes(&a);
    avisar();
}

/// **Una voz copiada** (`voces.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Copiada {
    pub id: String,
    pub nombre: String,
}

fn carpeta_voces() -> PathBuf {
    modelo::base().join("voces")
}

/// Las voces copiadas en este equipo.
pub fn copiadas() -> Vec<Copiada> {
    std::fs::read(carpeta_voces().join("voces.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn guardar_copiadas(v: &[Copiada]) -> Result<(), String> {
    let d = carpeta_voces();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let t = serde_json::to_vec_pretty(v).map_err(|e| e.to_string())?;
    std::fs::write(d.join("voces.json"), t).map_err(|e| e.to_string())
}

/// Quita una copiada (y si era la elegida, vuelve a «mujer»).
pub fn quitar_copiada(id: &str) {
    let mut v = copiadas();
    v.retain(|c| c.id != id);
    let _ = guardar_copiadas(&v);
    let _ = std::fs::remove_file(carpeta_voces().join(format!("{id}.voz")));
    cambiar(|a| {
        if a.voz == id {
            a.voz = "mujer".into();
        }
    });
}

/// El idioma de la app para la voz: el del escritorio si es inglés; si no,
/// español.
pub fn idioma() -> &'static str {
    let l = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LANG"))
        .unwrap_or_default();
    if l.starts_with("en") { "en" } else { "es" }
}

/// La huella de la voz elegida para `idioma`.
fn huella(nombre: &str, idioma: &str) -> Result<Vec<f32>, String> {
    let de_pokka = match (nombre, idioma) {
        ("hombre", "en") => Some("en-us-m"),
        ("hombre", _) => Some("es-m"),
        ("mujer", "en") => Some("en-us-f"),
        ("mujer", _) => Some("es"),
        _ => None,
    };
    if let Some(v) = de_pokka {
        return voz_pokka::voz(v);
    }
    let b = std::fs::read(carpeta_voces().join(format!("{nombre}.voz")))
        .map_err(|_| "esa voz copiada ya no está".to_string())?;
    let v: Vec<f32> = b
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    if v.is_empty() || v.len() % voz_pokka::ANCHO != 0 {
        return Err("esa voz copiada no vale".into());
    }
    Ok(v)
}

/// **Cómo va la voz**, para pintar.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Estado {
    /// Lo que se está leyendo (el id que se dio en [`decir`]).
    pub hablando: Option<String>,
    /// Bajando los modelos: de 0 a 1.
    pub bajando: Option<f32>,
    /// Midiendo el equipo tras bajar.
    pub afinando: bool,
    /// Copiando una voz.
    pub copiando: bool,
    /// Lo último que falló (se enseña en Ajustes).
    pub fallo: Option<String>,
}

static ESTADO: Mutex<Estado> = Mutex::new(Estado {
    hablando: None,
    bajando: None,
    afinando: false,
    copiando: false,
    fallo: None,
});

pub(super) fn con_estado(f: impl FnOnce(&mut Estado)) {
    if let Ok(mut e) = ESTADO.lock() {
        f(&mut e);
    }
    avisar();
}

pub fn estado() -> Estado {
    ESTADO.lock().map(|e| e.clone()).unwrap_or_default()
}

type Aviso = Box<dyn Fn() + Send + Sync>;
static AVISO: OnceLock<Aviso> = OnceLock::new();

/// **Lo que hace repintar** cuando la voz cambia (lo da la app al arrancar).
pub fn iniciar(aviso: impl Fn() + Send + Sync + 'static) {
    let _ = AVISO.set(Box::new(aviso));
}

fn avisar() {
    if let Some(a) = AVISO.get() {
        a();
    }
}

/// Si la voz de PinDesk está bajada entera.
pub fn lista() -> bool {
    modelo::faltan_pokka(&modelo::carpeta_pokka(&modelo::base())).is_empty()
}

/// **Si hay que preguntar** por bajarla: no está, no se está bajando y no se
/// preguntó nunca.
pub fn hay_que_preguntar() -> bool {
    let a = ajustes();
    a.pindesk
        && !a.preguntado
        && estado().bajando.is_none()
        && modelo::falta_bajar(&modelo::base()) > 0
}

/// Lo que se contesta a la pregunta: se apunta para no volver a preguntar.
pub fn contestar(bajar_ya: bool) {
    cambiar(|a| a.preguntado = true);
    if bajar_ya {
        bajar();
    }
}

enum Pedido {
    Decir { id: String, texto: String, vez: u64 },
    Afinar,
    Copiar { pcm: Vec<f32>, nombre: String },
}

/// Cada [`decir`] y cada [`callar`] lo cambian: lo que habla mira si sigue
/// siendo su vez.
static VEZ: AtomicU64 = AtomicU64::new(0);
/// El reproductor que suena ahora (0: ninguno).
static SUENA: AtomicU32 = AtomicU32::new(0);
static CANCELAR_BAJADA: AtomicBool = AtomicBool::new(false);

fn hilo() -> Option<Sender<Pedido>> {
    static H: OnceLock<Mutex<Sender<Pedido>>> = OnceLock::new();
    H.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Pedido>();
        let _ = std::thread::Builder::new()
            .name("voz".into())
            .spawn(move || {
                let mut abierta: Option<voz_pokka::Habla> = None;
                loop {
                    let p = match rx.recv_timeout(Duration::from_secs(120)) {
                        Ok(p) => p,
                        // Dos minutos sin uso: se suelta (250 MB).
                        Err(RecvTimeoutError::Timeout) => {
                            abierta = None;
                            continue;
                        }
                        Err(RecvTimeoutError::Disconnected) => return,
                    };
                    atender(p, &mut abierta);
                }
            });
        Mutex::new(tx)
    })
    .lock()
    .ok()
    .map(|s| s.clone())
}

fn abrir(abierta: &mut Option<voz_pokka::Habla>) -> Result<&voz_pokka::Habla, String> {
    if abierta.is_none() {
        let dir = modelo::carpeta_pokka(&modelo::base());
        let h = voz_pokka::Habla::abrir(&dir.to_string_lossy())?;
        let n = ajustes().nucleos;
        if n > 0 {
            voz_pokka::nucleos(n as usize);
        }
        *abierta = Some(h);
    }
    abierta.as_ref().ok_or_else(|| "sin voz".to_string())
}

fn atender(p: Pedido, abierta: &mut Option<voz_pokka::Habla>) {
    match p {
        Pedido::Decir { id, texto, vez } => {
            if VEZ.load(Ordering::SeqCst) != vez {
                return;
            }
            con_estado(|e| e.hablando = Some(id));
            let a = ajustes();
            let hecho = if a.pindesk && lista() {
                decir_con_pokka(abierta, &a, &texto, vez).or_else(|e| {
                    tracing::warn!(error = %e, "voz: Pokka no pudo; la del sistema");
                    decir_con_el_sistema(&texto, vez)
                })
            } else {
                decir_con_el_sistema(&texto, vez)
            };
            SUENA.store(0, Ordering::SeqCst);
            con_estado(|e| {
                if VEZ.load(Ordering::SeqCst) == vez {
                    e.hablando = None;
                }
                if let Err(f) = hecho {
                    e.fallo = Some(f);
                }
            });
        }
        Pedido::Afinar => {
            con_estado(|e| e.afinando = true);
            let r = abrir(abierta).and_then(|h| {
                let i = idioma();
                let v = huella("mujer", i)?;
                h.afinar(i, &v)
            });
            con_estado(|e| e.afinando = false);
            match r {
                Ok((n, veces)) => cambiar(|a| {
                    a.nucleos = n as u32;
                    a.veces = veces;
                }),
                Err(f) => con_estado(|e| e.fallo = Some(f)),
            }
        }
        Pedido::Copiar { pcm, nombre } => {
            let r = abrir(abierta).and_then(|h| h.copiar(&pcm)).and_then(|v| {
                let mut lista = copiadas();
                let n = lista.len() + 1;
                let id = format!("copiada-{}-{n}", pindesk_sistema::entorno::ahora_utc_ms());
                let b: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
                std::fs::create_dir_all(carpeta_voces()).map_err(|e| e.to_string())?;
                std::fs::write(carpeta_voces().join(format!("{id}.voz")), b)
                    .map_err(|e| e.to_string())?;
                lista.push(Copiada {
                    id: id.clone(),
                    nombre,
                });
                guardar_copiadas(&lista)?;
                Ok(id)
            });
            con_estado(|e| {
                e.copiando = false;
                e.fallo = r.as_ref().err().cloned();
            });
            if let Ok(id) = r {
                cambiar(|a| a.voz = id);
            }
        }
    }
}

fn decir_con_pokka(
    abierta: &mut Option<voz_pokka::Habla>,
    a: &Ajustes,
    texto: &str,
    vez: u64,
) -> Result<(), String> {
    let i = idioma();
    let v = huella(&a.voz, i).or_else(|_| huella("mujer", i))?;
    let h = abrir(abierta)?;
    let mut alto = altavoz::Altavoz::abrir(a.velocidad)?;
    if let Some(pid) = alto.pid() {
        SUENA.store(pid, Ordering::SeqCst);
    }
    let mut sigue = true;
    h.decir(texto, i, &v, |pcm, _| {
        sigue = VEZ.load(Ordering::SeqCst) == vez && alto.dar(pcm);
        sigue
    })?;
    if sigue {
        alto.acabar();
    }
    Ok(())
}

/// **La voz del sistema** (speech-dispatcher, o espeak-ng si no está).
fn decir_con_el_sistema(texto: &str, vez: u64) -> Result<(), String> {
    let mut c = if altavoz::hay("spd-say") {
        let mut c = std::process::Command::new("spd-say");
        c.args(["-w", "-l", idioma()]).arg(texto);
        c
    } else if altavoz::hay("espeak-ng") {
        let mut c = std::process::Command::new("espeak-ng");
        c.args(["-v", idioma()]).arg(texto);
        c
    } else {
        return Err(
            "Aún no está la voz de PinDesk, y el sistema no tiene otra (speech-dispatcher).".into(),
        );
    };
    let mut hijo = c
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    SUENA.store(hijo.id(), Ordering::SeqCst);
    loop {
        if VEZ.load(Ordering::SeqCst) != vez {
            let _ = hijo.kill();
            let _ = hijo.wait();
            if altavoz::hay("spd-say") {
                let _ = std::process::Command::new("spd-say").arg("-S").status();
            }
            return Ok(());
        }
        if hijo.try_wait().map_err(|e| e.to_string())?.is_some() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(60));
    }
}

/// **Lee `texto` en voz alta**; `id` dice qué se lee (un mensaje). Calla lo
/// que sonara antes.
pub fn decir(id: &str, texto: &str) {
    callar();
    let vez = VEZ.load(Ordering::SeqCst);
    let t = texto.trim();
    if t.is_empty() {
        return;
    }
    if let Some(tx) = hilo() {
        let _ = tx.send(Pedido::Decir {
            id: id.to_string(),
            texto: t.to_string(),
            vez,
        });
    }
}

/// **Calla al momento.**
pub fn callar() {
    VEZ.fetch_add(1, Ordering::SeqCst);
    let pid = SUENA.swap(0, Ordering::SeqCst);
    if pid != 0 {
        altavoz::matar(pid);
    }
    con_estado(|e| e.hablando = None);
}

/// Lo que se lee ahora, si algo.
pub fn hablando() -> Option<String> {
    estado().hablando
}

/// **Baja la voz y el dictado** (los dos juntos) en un hilo; al acabar, mide
/// el equipo.
pub fn bajar() {
    if estado().bajando.is_some() {
        return;
    }
    CANCELAR_BAJADA.store(false, Ordering::SeqCst);
    con_estado(|e| {
        e.bajando = Some(0.0);
        e.fallo = None;
    });
    let _ = std::thread::Builder::new()
        .name("bajar-voz".into())
        .spawn(|| {
            let base = modelo::base();
            let mut ultimo = -1.0f32;
            let r = modelo::bajar_todo(
                &base,
                &mut |x| {
                    if x - ultimo >= 0.01 {
                        ultimo = x;
                        con_estado(|e| e.bajando = Some(x));
                    }
                },
                &CANCELAR_BAJADA,
            );
            con_estado(|e| {
                e.bajando = None;
                e.fallo = r.as_ref().err().filter(|f| *f != "cancelado").cloned();
            });
            if r.is_ok() && ajustes().nucleos == 0 {
                afinar();
            }
        });
}

pub fn cancelar_bajada() {
    CANCELAR_BAJADA.store(true, Ordering::SeqCst);
}

/// Mide con cuántos hilos va mejor este equipo (unos segundos).
pub fn afinar() {
    if let Some(tx) = hilo() {
        let _ = tx.send(Pedido::Afinar);
    }
}

/// **Copia una voz** de una grabación (24 kHz, un canal).
pub fn copiar(pcm: Vec<f32>, nombre: &str) {
    con_estado(|e| {
        e.copiando = true;
        e.fallo = None;
    });
    if let Some(tx) = hilo() {
        let _ = tx.send(Pedido::Copiar {
            pcm,
            nombre: nombre.to_string(),
        });
    }
}

/// Borra la voz de PinDesk y pasa a la del sistema (las copiadas se quedan).
pub fn borrar() {
    callar();
    let _ = modelo::borrar_pokka(&modelo::base());
    cambiar(|a| {
        a.pindesk = false;
        a.nucleos = 0;
        a.veces = 0.0;
    });
}

/// Lo que se lee de un mensaje: su texto, sin las marcas.
pub fn texto_de(cuerpo: &str) -> String {
    cuerpo
        .lines()
        .map(|l| l.trim_start_matches(['#', '>', '-', '*', ' ']))
        .collect::<Vec<_>>()
        .join("\n")
        .replace("**", "")
        .replace('`', "")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_voces_que_trae_y_las_marcas_que_no_se_leen() {
        for (v, i) in [
            ("mujer", "es"),
            ("hombre", "es"),
            ("mujer", "en"),
            ("hombre", "en"),
        ] {
            let x = huella(v, i).unwrap();
            assert!(!x.is_empty() && x.len() % voz_pokka::ANCHO == 0, "{v} {i}");
        }
        assert!(huella("copiada-que-no-hay", "es").is_err());
        assert_eq!(texto_de("## **Hola** `a`\n- uno"), "Hola a\nuno");
        let a = Ajustes::default();
        assert!(a.pindesk && a.voz == "mujer" && !a.preguntado);
        let b: Ajustes = serde_json::from_str("{\"voz\":\"hombre\"}").unwrap();
        assert_eq!(b.velocidad, 1.0);
        assert_eq!(b.voz, "hombre");
    }

    /// **De punta a punta, con los modelos de verdad**: solo con
    /// `PINDESK_VOZ_PRUEBA=<una carpeta XDG_DATA_HOME>` (baja lo que falte).
    /// Pokka lee una frase a un fichero (`PINDESK_ALTAVOZ`) y TinyASR tiene
    /// que oírla igual.
    #[test]
    fn lee_en_voz_alta_y_el_dictado_lo_oye() {
        let Some(xdg) = std::env::var_os("PINDESK_VOZ_PRUEBA") else {
            return;
        };
        let xdg = PathBuf::from(xdg);
        let sale = xdg.join("sonado.f32");
        let _ = std::fs::remove_file(&sale);
        // SAFETY: esta prueba es la unica que toca estas variables.
        unsafe {
            std::env::set_var("XDG_DATA_HOME", &xdg);
            std::env::set_var("PINDESK_ALTAVOZ", &sale);
        }
        let base = modelo::base();
        modelo::bajar_todo(&base, &mut |_| {}, &AtomicBool::new(false)).unwrap();
        assert!(lista() && dictado::listo() && modelo::falta_bajar(&base) == 0);
        guardar_ajustes(&Ajustes {
            velocidad: 1.25,
            ..Ajustes::default()
        });
        let frase = "Mañana revisamos la obra temprano.";
        decir("prueba", frase);
        let desde = std::time::Instant::now();
        while estado().hablando.is_none() && desde.elapsed().as_secs() < 5 {
            std::thread::sleep(Duration::from_millis(20));
        }
        while estado().hablando.is_some() && desde.elapsed().as_secs() < 60 {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(estado().fallo, None);
        let pcm: Vec<f32> = std::fs::read(&sale)
            .unwrap()
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        let s = pcm.len() as f32 / voz_pokka::HERCIOS as f32;
        assert!(s > 1.0 && s < 4.0, "{s} s");
        // De 24 kHz a 16 kHz, y a TinyASR.
        let a16: Vec<i16> = (0..pcm.len() * 2 / 3)
            .map(|i| (pcm[i * 3 / 2].clamp(-1.0, 1.0) * 32_000.0) as i16)
            .collect();
        let mut m = pindesk_voz::tinyasr::Motor::cargar(&base, &modelo::par_dictado()).unwrap();
        let oido = m.frase(&a16).unwrap().texto.to_lowercase();
        for p in ["mañana", "obra", "temprano"] {
            assert!(oido.contains(p), "oyó «{oido}»");
        }
    }
}
