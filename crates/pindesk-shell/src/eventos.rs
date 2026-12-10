//! **El registro de eventos de Windows** (9-dic-2026): lo que Windows apunto
//! de un cierre de golpe de PinDesk (1000 «Application Error», 1001 de WER,
//! 1002 «Application Hang»), para decir al abrir por que se cerro
//! (`pindesk_sistema::por_que_se_cerro`).
//!
//! Se le pregunta a `wevtutil` (va con Windows desde Vista) y no a
//! `EvtQuery`: el XML que devuelve es el mismo, sin `unsafe` ni otra
//! funcion del crate `windows`, y si algo va mal (una directiva que lo
//! bloquea, el servicio parado) solo falta el dato. Sin ventana de consola
//! (`CREATE_NO_WINDOW`) y con tope de tiempo. El analisis del XML es puro y
//! se prueba en Linux.

use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Sin ventana de consola.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Lo que se espera a `wevtutil` como mucho.
const TOPE: Duration = Duration::from_secs(15);
/// Cuantos eventos se piden (los mas nuevos primero).
const CUANTOS: u32 = 40;

/// **El XML de los eventos de la consulta `xpath`** en el registro
/// «Application», los mas nuevos primero. `None` si `wevtutil` no esta, no
/// contesta a tiempo o falla.
pub fn consultar_aplicacion(xpath: &str) -> Option<String> {
    let exe = std::env::var_os("SystemRoot")
        .map(|r| {
            std::path::PathBuf::from(r)
                .join("System32")
                .join("wevtutil.exe")
        })
        .filter(|p| p.is_file())
        .unwrap_or_else(|| "wevtutil.exe".into());
    let mut hijo = Command::new(exe)
        .args([
            "qe".to_string(),
            "Application".to_string(),
            format!("/q:{xpath}"),
            "/f:xml".to_string(),
            "/rd:true".to_string(),
            format!("/c:{CUANTOS}"),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| tracing::warn!(?e, "no se pudo lanzar wevtutil"))
        .ok()?;
    // La salida se lee en su hilo: si llena la tuberia, `wevtutil` se
    // quedaria esperando y aqui no se veria acabar.
    let mut salida = hijo.stdout.take()?;
    let lector = std::thread::Builder::new()
        .name("wevtutil".into())
        .spawn(move || {
            let mut b = Vec::new();
            let _ = salida.read_to_end(&mut b);
            b
        })
        .ok()?;
    let desde = Instant::now();
    let estado = loop {
        match hijo.try_wait() {
            Ok(Some(e)) => break Some(e),
            Ok(None) if desde.elapsed() < TOPE => std::thread::sleep(Duration::from_millis(50)),
            _ => {
                let _ = hijo.kill();
                let _ = hijo.wait();
                break None;
            }
        }
    };
    let bytes = lector.join().unwrap_or_default();
    match estado {
        Some(e) if e.success() => Some(pindesk_sistema::por_que_se_cerro::texto_de_salida(&bytes)),
        otro => {
            tracing::warn!(estado = ?otro, "wevtutil no dio los eventos");
            None
        }
    }
}
