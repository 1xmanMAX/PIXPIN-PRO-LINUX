//! **Actualizarse sola, como Telegram** (7-nov-2026), lo de `Actualizar.kt`
//! de Android para Windows.
//!
//! El servidor dice cual es la ultima version (`/v1/version`, **firmada**:
//! nadie puede colar otra direccion) y, en su parte `windows`, la direccion
//! del ZIP y su **huella SHA-256** (ver `pindesk_licencia::version`). La app
//! avisa; al pulsar «Actualizar» lo baja con su avance, comprueba que la
//! huella es la de la firma (si no, lo borra y no instala nada), pide a
//! PinDesk que se cierre (guardando lo suyo) y un `.cmd` aparte espera a que
//! se cierre, descomprime el ZIP y ejecuta su `Instalar.cmd`, que la copia a
//! `%LOCALAPPDATA%\Programs\PinDesk` (los `.exe` y `lector_project.dll`, el
//! lector de MS Project, con su licencia) y la vuelve a abrir.
//!
//! **Sin servidor (o si no dice nada), las releases de GitHub** (como
//! Android v0.179.0, `pindesk_licencia::version::de_github`): la edicion
//! restringida, las publicadas de `1xmanMAX/PINDESK-`; la completa, las
//! `-prueba` de este repositorio, que es privado: sin token GitHub contesta
//! 404, y eso es «no hay version» (sin aviso ni error en Ajustes, una sola
//! linea en el registro). La huella SHA-256 la da GitHub (`digest`) y se
//! comprueba igual al bajarlo. Se mira al arrancar y cada 6 horas
//! ([`crate::vigilar`]), tambien sin servidor.
//!
//! **El instalador antes que el ZIP** (16-nov-2026): si la release trae
//! `PinDesk-Windows-x64-Setup.exe` (`apps/pindesk-instalador`) con su
//! huella, se baja ese, se comprueba igual y se ejecuta con `/S` cuando
//! PinDesk se cierra; hace lo mismo que `Instalar.cmd` y la vuelve a abrir.
//! Si no lo trae (las releases de antes), el ZIP como siempre.
//!
//! Desde una copia que no esta instalada ahi (portable, de desarrollo), no
//! se instala encima: se abre la descarga en el navegador. En la rama
//! `microsoft-store` todo esto se apaga con [`crate::ACTUALIZARSE_SOLA`].

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use pindesk_ia::motor::Seguir;
use pindesk_licencia::version;
pub use pindesk_licencia::version::Nueva;
use pindesk_licencia::{Huella, Publica};

use crate::{Despertar, config, red};

/// Como va la actualizacion.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Situacion {
    /// La version nueva que hay, si hay.
    pub nueva: Option<Nueva>,
    /// Bajando: de 0 a 1 (o `None` si no se sabe el total).
    pub bajando: Option<Option<f32>>,
    /// La huella no era la de la firma: no se instalo nada.
    pub huella_mala: bool,
    pub fallo: Option<String>,
    /// Bajada y comprobada: PinDesk se cierra para instalarla.
    pub instalando: bool,
}

static ESTADO: Mutex<Situacion> = Mutex::new(Situacion {
    nueva: None,
    bajando: None,
    huella_mala: false,
    fallo: None,
    instalando: false,
});
static NOVEDADES: AtomicU64 = AtomicU64::new(0);

pub(crate) fn novedades() -> u64 {
    NOVEDADES.load(Ordering::SeqCst)
}

fn cambiar(f: impl FnOnce(&mut Situacion)) {
    f(&mut ESTADO.lock().unwrap_or_else(|e| e.into_inner()));
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
}

/// Lo de ahora.
pub fn situacion() -> Situacion {
    ESTADO.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Esta version (la del workspace: la misma de todos los `.exe`).
pub fn actual() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Si esta compilacion se actualiza sola (con servidor o sin el: sin el,
/// desde las releases de GitHub).
pub fn activa() -> bool {
    config::ACTUALIZARSE_SOLA
}

/// La version del servidor (firmada), si lo hay y **dice una para
/// Windows** (su parte `windows`): `Some(None)` si la dice y no es mas nueva
/// que esta (entonces GitHub no se mira: manda el servidor). `None` si no
/// hay servidor, no contesta o no dice nada de Windows: entonces, GitHub.
///
/// `contesto` se pone a `true` si el servidor contesto algo firmado (aunque
/// no diga nada de Windows): ver [`mirar`].
fn del_servidor(contesto: &mut bool) -> Option<Option<Nueva>> {
    if !config::configurado() {
        return None;
    }
    let k: &Publica = config::publica()?;
    let v = red::version().ok().and_then(|doc| k.comprobar(&doc))?;
    *contesto = true;
    version::con_windows(&v).then(|| version::desde(&v, actual()))
}

/// La version de las releases de GitHub de esta edicion, si hay una mas
/// nueva con su ZIP y su huella. Sin red, un repositorio privado (404) o
/// el limite de preguntas de GitHub (403): no hay, sin mas ruido que una
/// linea en el registro la primera vez, y `contesto` se queda como estaba.
fn de_github(contesto: &mut bool) -> Option<Nueva> {
    use pindesk_ia::nube::http::Fallo;
    static DICHO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let edicion = config::edicion();
    let url = version::url_de_releases(edicion);
    let publicas = edicion == pindesk_licencia::Edicion::Restringida;
    match red::releases(&url) {
        Ok(lista) => {
            *contesto = true;
            version::de_github(&lista, actual(), publicas)
        }
        Err(e) => {
            if !DICHO.swap(true, Ordering::SeqCst) {
                let motivo = match e {
                    Fallo::Http { codigo: 404, .. } => {
                        "404: el repositorio es privado o no tiene releases".to_string()
                    }
                    Fallo::Http { codigo, .. } => format!("contesto {codigo}"),
                    Fallo::Red(e) => e,
                };
                tracing::info!(
                    repo = version::repo_de(edicion),
                    "actualizacion: sin releases de GitHub ({motivo}); no hay version nueva"
                );
            }
            None
        }
    }
}

/// **Pregunta si hay una version nueva** (bloquea; desde un hilo de fondo):
/// al servidor (firmada) si lo hay; si no dice nada, a las releases de
/// GitHub de esta edicion (en la restringida, las publicadas de
/// `PINDESK-`). Si nadie contesta, la que ya se habia visto.
pub fn mirar() -> Option<Nueva> {
    if !activa() {
        return None;
    }
    // **Sin red se queda la version nueva ya vista** (Android `073fbc68`):
    // si ni el servidor ni GitHub contestan, no se borra la que ya se sabia.
    let mut contesto = false;
    let dicha = del_servidor(&mut contesto).unwrap_or_else(|| de_github(&mut contesto));
    let antes = situacion().nueva;
    let n = version::tras_mirar(antes.clone(), contesto.then_some(dicha));
    if n != antes {
        cambiar(|s| s.nueva = n.clone());
        if let Some(n) = &n {
            tracing::info!(version = %n.version, obligatoria = n.obligatoria, "hay una version nueva de PinDesk");
        }
    }
    n
}

/// `%LOCALAPPDATA%\Programs\PinDesk`: donde instala `Instalar.cmd`.
fn carpeta_instalada() -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").filter(|l| !l.is_empty())?;
    Some(PathBuf::from(local).join("Programs").join("PinDesk"))
}

/// Si este `.exe` es el instalado (y no una copia portable o de desarrollo).
pub fn instalada_normal() -> bool {
    let (Some(dir), Ok(exe)) = (carpeta_instalada(), std::env::current_exe()) else {
        return false;
    };
    let canon = |p: &std::path::Path| std::fs::canonicalize(p).ok();
    match (canon(&dir), exe.parent().and_then(canon)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// **Baja, comprueba e instala** la version nueva, en su hilo. `salir`
/// cierra PinDesk como «Salir» (guardando lo suyo): lo llama al final, con
/// el `.cmd` que instala ya esperando.
pub fn bajar_e_instalar(despertar: Despertar, salir: Arc<dyn Fn() + Send + Sync>) {
    let Some(n) = situacion().nueva else {
        return;
    };
    if situacion().bajando.is_some() || situacion().instalando {
        return;
    }
    if !instalada_normal() {
        // Una copia portable o de desarrollo: que la baje la persona.
        if let Err(e) = red::abrir_navegador(&n.url) {
            cambiar(|s| s.fallo = Some(e));
        }
        despertar();
        return;
    }
    cambiar(|s| {
        s.bajando = Some(Some(0.0));
        s.fallo = None;
        s.huella_mala = false;
    });
    despertar();
    let lanzado = std::thread::Builder::new()
        .name("actualizar".into())
        .spawn(move || {
            let r = bajar(&n, &despertar);
            cambiar(|s| s.bajando = None);
            match r {
                Ok(zip) => match lanzar_el_instalador(&zip, &n) {
                    Ok(()) => {
                        cambiar(|s| s.instalando = true);
                        despertar();
                        tracing::info!(version = %n.version, "actualizacion bajada y comprobada: PinDesk se cierra para instalarla");
                        salir();
                        return;
                    }
                    Err(e) => cambiar(|s| s.fallo = Some(e)),
                },
                Err(Bajada::HuellaMala) => cambiar(|s| s.huella_mala = true),
                Err(Bajada::Fallo(e)) => cambiar(|s| s.fallo = Some(e)),
            }
            despertar();
        });
    if lanzado.is_err() {
        cambiar(|s| s.bajando = None);
    }
}

enum Bajada {
    HuellaMala,
    Fallo(String),
}

/// La carpeta de las actualizaciones bajadas (en la temporal del usuario).
fn carpeta_temporal() -> PathBuf {
    std::env::temp_dir().join("PinDesk-actualizacion")
}

fn bajar(n: &Nueva, despertar: &Despertar) -> Result<PathBuf, Bajada> {
    use std::io::Write as _;
    let dir = carpeta_temporal();
    std::fs::create_dir_all(&dir).map_err(|e| Bajada::Fallo(e.to_string()))?;
    // El instalador (`.exe`, se ejecuta con `/S`) o el ZIP de siempre.
    let (nombre, parte) = if n.es_instalador() {
        (
            format!("PinDesk-Setup-{}.exe", limpio(&n.version)),
            "exe.parte",
        )
    } else {
        (format!("PinDesk-{}.zip", limpio(&n.version)), "zip.parte")
    };
    let destino = dir.join(nombre);
    let parte = destino.with_extension(parte);
    let mut f = std::io::BufWriter::new(
        std::fs::File::create(&parte).map_err(|e| Bajada::Fallo(e.to_string()))?,
    );
    let mut huella = Huella::nueva();
    let mut leido: u64 = 0;
    let mut roto: Option<String> = None;
    let mut ultimo = std::time::Instant::now();
    let r = pindesk_ia::nube::http::bajar_a_trozos(&n.url, &[], &mut |t| {
        if let Err(e) = f.write_all(t) {
            roto = Some(e.to_string());
            return Seguir::Parar;
        }
        huella.meter(t);
        leido += t.len() as u64;
        if ultimo.elapsed().as_millis() > 200 {
            ultimo = std::time::Instant::now();
            let avance = n
                .tamano
                .map(|total| (leido as f32 / total.max(1) as f32).min(1.0));
            cambiar(|s| s.bajando = Some(avance));
            despertar();
        }
        Seguir::Si
    });
    let cerrado = f.flush();
    let fallo = match (r, roto, cerrado) {
        (Err(e), _, _) => Some(match e {
            pindesk_ia::nube::http::Fallo::Red(e) => e,
            pindesk_ia::nube::http::Fallo::Http { codigo, .. } => {
                format!("la descarga contesto {codigo}")
            }
        }),
        (_, Some(e), _) => Some(e),
        (_, _, Err(e)) => Some(e.to_string()),
        _ => None,
    };
    if let Some(e) = fallo {
        let _ = std::fs::remove_file(&parte);
        return Err(Bajada::Fallo(e));
    }
    // La huella tiene que ser la de la version firmada: si no, no se
    // instala (y se borra lo bajado).
    if huella.hex() != n.sha256 {
        let _ = std::fs::remove_file(&parte);
        tracing::warn!(version = %n.version, "actualizacion: la huella no es la de la firma; no se instala");
        return Err(Bajada::HuellaMala);
    }
    let _ = std::fs::remove_file(&destino);
    std::fs::rename(&parte, &destino).map_err(|e| Bajada::Fallo(e.to_string()))?;
    Ok(destino)
}

/// `0.2.0` → `0.2.0` (y nada raro para un nombre de fichero).
fn limpio(v: &str) -> String {
    v.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
        .collect()
}

/// Escribe el `.cmd` que instala y lo deja corriendo aparte (minimizado:
/// si `Instalar.cmd` tuviera que avisar de algo, se ve en la barra). Con el
/// instalador, el `.cmd` solo espera y lo lanza con `/S`.
fn lanzar_el_instalador(bajado: &std::path::Path, n: &Nueva) -> Result<(), String> {
    let dir = carpeta_temporal();
    let guion = if n.es_instalador() {
        version::guion_de_instalar_exe(std::process::id(), &bajado.to_string_lossy())
    } else {
        let carpeta = dir.join(format!("v{}", limpio(&n.version)));
        version::guion_de_instalar(
            std::process::id(),
            &bajado.to_string_lossy(),
            &carpeta.to_string_lossy(),
        )
    };
    let cmd = dir.join("instalar-actualizacion.cmd");
    std::fs::write(&cmd, guion).map_err(|e| e.to_string())?;
    std::process::Command::new("cmd.exe")
        .arg("/c")
        .arg("start")
        .arg("PinDesk")
        .arg("/min")
        .arg(&cmd)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("no se pudo lanzar el instalador: {e}"))
}
