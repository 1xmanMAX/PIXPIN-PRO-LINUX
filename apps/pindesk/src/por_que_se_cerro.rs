//! **«Por que se cerro PinDesk»** al abrir (9-dic-2026). El dueno: «ponle un
//! sistema para que directamente me de por que se cerro».
//!
//! Si la sesion anterior no se cerro bien, en su hilo (no frena el
//! arranque): se le pregunta al registro de eventos de Windows
//! (`pindesk_shell::eventos`), se junta con lo que dejo la propia sesion y
//! se diagnostica (`pindesk_sistema::por_que_se_cerro`). Con causa, sale un
//! aviso con la explicacion sencilla, los datos tecnicos, «Copiar» (todo al
//! portapapeles) y «Abrir carpeta» (la de los registros); el informe se
//! anexa a `fallo.txt` y va al registro. **Sin causa** (apagar Windows, el
//! Administrador de tareas, el instalador) no sale nada, como decidio
//! Android el 29-nov-2026.

use std::path::PathBuf;

use pindesk_shell::dialogo::{Eleccion, elegir_entre_tres_al_frente};
use pindesk_sistema::informe_de_fallo::{self, SesionAnterior};
use pindesk_sistema::por_que_se_cerro::{self as pq, Diagnostico};
use pindesk_store::{Catalogo, Idioma};

/// El ejecutable, como lo nombra Windows en sus eventos.
fn exe() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|r| r.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "pindesk.exe".to_string())
}

/// **Mira por que se cerro** la sesion anterior y, si hay causa, lo dice.
pub fn mirar(lengua: Idioma, carpeta: PathBuf, sesion: SesionAnterior) {
    let lanzado = std::thread::Builder::new()
        .name("por-que-se-cerro".into())
        .spawn(move || {
            let exe = exe();
            let ahora = informe_de_fallo::ahora();
            let consulta = pq::consulta_xpath(pq::ventana_ms(&sesion, ahora));
            let fallos: Vec<pq::FalloDeWindows> =
                pindesk_shell::eventos::consultar_aplicacion(&consulta)
                    .map(|xml| {
                        pq::leer_eventos(&xml)
                            .iter()
                            .filter_map(pq::interpretar)
                            .collect()
                    })
                    .unwrap_or_default();
            let evento = pq::casar(&fallos, &exe, &sesion, ahora);
            let Some(d) = pq::diagnosticar(&sesion, evento.as_ref(), &exe) else {
                tracing::info!(
                    eventos = fallos.len(),
                    "la sesion anterior no se cerro bien, sin fallo: apagar Windows, el \
                     Administrador de tareas o el instalador"
                );
                return;
            };
            let tecnico = pq::redactar(&d, env!("CARGO_PKG_VERSION"), ahora);
            tracing::error!(%tecnico, "por que se cerro PinDesk la vez anterior");
            if let Err(e) = informe_de_fallo::guardar(&carpeta, &tecnico) {
                tracing::warn!(?e, "no se pudo anexar el porque del cierre a fallo.txt");
            }
            ensenar(lengua, &carpeta, &d, &tecnico);
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo mirar por que se cerro PinDesk");
    }
}

/// El texto del aviso: la causa, lo que estaba haciendo y los datos.
fn mensaje(t: &Catalogo, d: &Diagnostico) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("modulo", d.modulo.clone().unwrap_or_default());
    let mut s = format!(
        "{}\n\n{}",
        t.t("cierre-intro"),
        t.t_args(d.causa.clave(), &args)
    );
    if let Some(p) = &d.ultimo_paso {
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("paso", p.clone());
        s.push_str(&format!("\n\n{}", t.t_args("cierre-haciendo", &a)));
    }
    s.push_str(&format!("\n\n{}", t.t("cierre-tecnico")));
    let mut dato = |clave: &str, valor: String| {
        s.push_str(&format!("\n{}: {valor}", t.t(clave)));
    };
    if let Some(m) = &d.modulo {
        let v = d.version_modulo.as_deref().unwrap_or_default();
        dato("cierre-dato-modulo", format!("{m} {v}").trim().to_string());
    }
    if let Some(c) = d.codigo {
        dato("cierre-dato-codigo", pq::codigo_en_hex(c));
    }
    if let Some(o) = &d.desplazamiento {
        dato("cierre-dato-desplazamiento", o.clone());
    }
    if let Some(m) = &d.motivo {
        dato("cierre-dato-motivo", m.clone());
    }
    dato(
        "cierre-dato-version",
        d.version
            .clone()
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string()),
    );
    if let Some(c) = d.cuando_ms {
        dato("cierre-dato-cuando", informe_de_fallo::sello(c));
    }
    if let Some(v) = &d.volcado {
        dato("cierre-dato-volcado", v.clone());
    }
    s
}

fn ensenar(lengua: Idioma, carpeta: &std::path::Path, d: &Diagnostico, tecnico: &str) {
    let t = Catalogo::nuevo(lengua);
    let texto = mensaje(&t, d);
    match elegir_entre_tres_al_frente(
        &t.t("cierre-titulo"),
        &texto,
        &t.t("cierre-copiar"),
        &t.t("cierre-abrir-carpeta"),
        &t.t("cierre-cerrar"),
    ) {
        Eleccion::Si => {
            if let Err(e) =
                pindesk_codec::portapapeles::copiar_texto(&format!("{texto}\n\n{tecnico}"))
            {
                tracing::warn!(?e, "no se pudo copiar el porque del cierre");
            }
        }
        Eleccion::No => {
            if let Err(e) = pindesk_shell::abrir::abrir(carpeta) {
                tracing::warn!(?e, "no se pudo abrir la carpeta de los registros");
            }
        }
        Eleccion::Luego => {}
    }
}
