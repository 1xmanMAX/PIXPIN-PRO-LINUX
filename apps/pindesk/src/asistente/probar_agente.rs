//! **Probar el agente de verdad** (7-nov-2026, puerto del banco de pruebas
//! de Android, commit b0492e8f: `AgenteDeVerdadTest` y el flujo «Probar el
//! agente»). Un pedido real al modelo con las herramientas de crear, hecho de
//! verdad en un chat de usar y tirar (la miniapp creada y abierta en vivo,
//! Python corriendo en su navegador sin pantalla), y lo que paso calificado
//! con `pindesk_ia::artefactos::banco`.
//!
//! Dos caminos:
//!
//! - **Ajustes → Asistente → «Probar el agente»** ([`lanzar`]): la prueba
//!   corta ([`banco::PRUEBA_RAPIDA`]) con el motor de los ajustes (su
//!   clave, o la cuenta por el servidor, con la misma puerta del catalogo
//!   `asistente` que el chat). Va en su hilo; su fila dice si paso
//!   ([`estado`]) y el informe en Markdown queda en la carpeta temporal.
//! - **La prueba `#[ignore]`** de abajo: los cuatro pedidos de Android y la
//!   corta, contra Claude, con la clave de `CLAVE_CLAUDE_PRUEBAS_AGENTE` (o
//!   `ANTHROPIC_API_KEY`). Sin clave se salta.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use fluent_bundle::FluentArgs;
use pindesk_ia::agente::{self, Evento, Opciones};
use pindesk_ia::artefactos::banco::{self, Escenario, Espera, Registro};
use pindesk_ia::motor::{Mensaje, Motor, Rol, Seguir};
use pindesk_proyecto::cuaderno::Cuaderno;

use super::ejecutor::EjecutorDelChat;

/// El chat de usar y tirar donde se hace la prueba.
const CHAT: &str = "probar-el-agente";

/// **Corre un pedido del banco** con `motor`, en un chat nuevo dentro de
/// `carpeta` (que se vacia antes): lo que paso, para calificarlo, y los
/// segundos que tardo.
pub fn correr(e: &Escenario, motor: &dyn Motor, carpeta: &Path) -> (Registro, u64) {
    let _ = std::fs::remove_dir_all(carpeta);
    let _ = std::fs::create_dir_all(carpeta);
    let (tx, _rx) = std::sync::mpsc::channel();
    let parar = Arc::new(AtomicBool::new(false));
    let mut ejecutor = EjecutorDelChat::nuevo(tx, CHAT.into(), Vec::new(), parar)
        .con_raiz(Some(carpeta.to_path_buf()))
        .en_la_nube(true);
    let herramientas = pindesk_ia::herramientas::herramientas_de_crear();
    let mut historial = vec![
        Mensaje::sistema(agente::instrucciones()),
        Mensaje::usuario(e.pedido),
    ];
    let opciones = Opciones {
        ventana: super::pensado::VENTANA_NUBE,
        repasar: true,
        ..Opciones::default()
    };
    let mut r = Registro::default();
    let t0 = Instant::now();
    let fin = agente::turno_con(
        motor,
        &mut historial,
        &herramientas,
        &mut ejecutor,
        &opciones,
        &mut |ev| {
            match ev {
                Evento::Resultado { nombre, ok, texto } => {
                    r.llamadas.push(banco::Llamada { nombre, ok, texto });
                }
                Evento::Reintento { .. } => r.reintentos += 1,
                _ => {}
            }
            Seguir::Si
        },
    );
    let segundos = t0.elapsed().as_secs();
    match fin {
        Ok(f) => {
            r.cortado = f.cortado;
            r.fin = Some(Ok(f.texto));
        }
        Err(e) => r.fin = Some(Err(e.to_string())),
    }
    // Las que le llegaron: con su imagen o ya podadas (dicen que se quito).
    r.capturas = historial
        .iter()
        .filter(|m| {
            m.rol == Rol::Herramienta
                && (m.tiene_imagen() || m.texto_entero().contains("La captura ya se quito"))
        })
        .count();
    r.archivos = Cuaderno::leer_de(&pindesk_proyecto::almacen::carpeta(carpeta, CHAT))
        .map(|c| {
            c.mensajes
                .into_iter()
                .map(|m| m.nombre)
                .filter(|n| !n.is_empty())
                .collect()
        })
        .unwrap_or_default();
    (r, segundos)
}

// ---------------------------------------------------------------------------
// Ajustes → Asistente

/// Como va la prueba de Ajustes.
#[derive(Debug, Clone, PartialEq)]
enum Estado {
    Nada,
    Probando,
    /// Las comprobaciones con su nota, y los segundos.
    Hecha(Vec<(Espera, bool)>, u64),
    /// No se pudo ni empezar, o el turno fallo (sin clave, sin red, sin Pro).
    Error(String),
}

static ESTADO: Mutex<Estado> = Mutex::new(Estado::Nada);
static NOVEDADES: AtomicU64 = AtomicU64::new(0);

/// Sube cuando cambia la prueba: Ajustes repinta su fila.
pub fn novedades() -> u64 {
    NOVEDADES.load(Ordering::SeqCst)
}

fn poner(e: Estado, despertar: &(dyn Fn() + Send + Sync)) {
    *ESTADO.lock().unwrap_or_else(|x| x.into_inner()) = e;
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
    despertar();
}

/// Donde queda el informe de la ultima prueba de Ajustes.
pub fn informe() -> PathBuf {
    std::env::temp_dir()
        .join("pindesk-probar-el-agente")
        .join("informe.md")
}

/// **«Probar el agente»**: la prueba corta en su hilo, con el motor de los
/// ajustes (el fuerte, como en el chat al crear). Si ya hay una en marcha,
/// nada.
pub fn lanzar(raiz_datos: PathBuf, despertar: Arc<dyn Fn() + Send + Sync>) {
    {
        let mut g = ESTADO.lock().unwrap_or_else(|x| x.into_inner());
        if *g == Estado::Probando {
            return;
        }
        *g = Estado::Probando;
    }
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
    despertar();
    let d = despertar.clone();
    let lanzado = std::thread::Builder::new()
        .name("asistente-probar-agente".into())
        .spawn(move || {
            let ubicacion = pindesk_store::Ubicacion::Instalado { raiz: raiz_datos };
            let ajustes = pindesk_store::cargar(&ubicacion).unwrap_or_default();
            let p = super::nube::eleccion(&ajustes.asistente);
            let motor = match super::nube::motor(p, false) {
                Ok(m) => m.para_crear().unwrap_or(m),
                Err(e) => return poner(Estado::Error(e), d.as_ref()),
            };
            let carpeta = informe()
                .parent()
                .map(|c| c.join("chat"))
                .unwrap_or_default();
            let (r, s) = correr(&banco::PRUEBA_RAPIDA, motor.as_ref(), &carpeta);
            let texto = banco::informe(&banco::PRUEBA_RAPIDA, &r, s);
            if let Err(e) = std::fs::write(informe(), &texto) {
                tracing::warn!(%e, "asistente: no se pudo escribir el informe de la prueba");
            }
            let notas = banco::calificar(&banco::PRUEBA_RAPIDA, &r);
            tracing::info!(
                paso = banco::paso(&notas),
                segundos = s,
                "asistente: probar el agente"
            );
            let estado = match &r.fin {
                Some(Err(m)) => Estado::Error(m.clone()),
                _ => Estado::Hecha(notas, s),
            };
            poner(estado, d.as_ref());
        });
    if lanzado.is_err() {
        poner(
            Estado::Error("no se pudo lanzar la prueba".into()),
            despertar.as_ref(),
        );
    }
}

/// Lo que dice una comprobacion que fallo.
fn fallo(t: &pindesk_store::Catalogo, e: Espera) -> String {
    let mut args = FluentArgs::new();
    args.set("dato", e.dato());
    t.t_args(&format!("asistente-probar-agente-c-{}", e.id()), &args)
}

/// **La linea de la prueba** para la fila de Ajustes: vacia si no se probo.
pub fn estado(t: &pindesk_store::Catalogo) -> String {
    let e = ESTADO.lock().unwrap_or_else(|x| x.into_inner()).clone();
    match e {
        Estado::Nada => String::new(),
        Estado::Probando => t.t("asistente-probar-agente-probando"),
        Estado::Error(m) => {
            let mut args = FluentArgs::new();
            args.set("motivo", m);
            t.t_args("asistente-probar-agente-error", &args)
        }
        Estado::Hecha(notas, s) => {
            let mut args = FluentArgs::new();
            args.set("bien", notas.iter().filter(|(_, ok)| *ok).count());
            args.set("total", notas.len());
            args.set("segundos", s);
            match banco::primer_fallo(&notas) {
                None => t.t_args("asistente-probar-agente-paso", &args),
                Some(f) => {
                    args.set("que", fallo(t, f));
                    t.t_args("asistente-probar-agente-fallo", &args)
                }
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_fila_dice_como_fue() {
        let t = pindesk_store::Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let d: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        poner(Estado::Nada, d.as_ref());
        assert_eq!(estado(&t), "");
        let notas = vec![(Espera::Termina, true), (Espera::Archivo("html"), false)];
        poner(Estado::Hecha(notas, 30), d.as_ref());
        let dicho = estado(&t);
        assert!(
            dicho.contains("1") && dicho.contains("2") && dicho.contains(".html"),
            "{dicho}"
        );
        poner(Estado::Hecha(vec![(Espera::Termina, true)], 5), d.as_ref());
        assert!(estado(&t).contains('5'), "{}", estado(&t));
        poner(Estado::Error("sin clave".into()), d.as_ref());
        assert!(estado(&t).contains("sin clave"));
        poner(Estado::Nada, d.as_ref());
    }

    /// **El agente de verdad, contra Claude** (`AgenteDeVerdadTest` de
    /// Android): los cuatro pedidos y la prueba corta, con la clave de
    /// `CLAVE_CLAUDE_PRUEBAS_AGENTE` (o `ANTHROPIC_API_KEY`) y Sonnet, el
    /// modelo con que el chat crea. Las miniapps se abren en vivo, Python
    /// corre en su WebView2 y los PDF salen del navegador, como en la app.
    /// Lo creado y `informe.md` quedan en `SALIDA_PRUEBAS_AGENTE` (o la
    /// carpeta temporal). Como en Android, no falla por lo que conteste el
    /// modelo (lo cuenta el informe) salvo con `PINDESK_AGENTE_ESTRICTO=1`.
    ///
    /// ```text
    /// set CLAVE_CLAUDE_PRUEBAS_AGENTE=sk-ant-...
    /// cargo test -p pindesk --bin pindesk agente_de_verdad -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "habla con Claude de verdad (CLAVE_CLAUDE_PRUEBAS_AGENTE o ANTHROPIC_API_KEY)"]
    fn agente_de_verdad() {
        use pindesk_ia::nube::{MotorNube, Proveedor};
        let clave = ["CLAVE_CLAUDE_PRUEBAS_AGENTE", "ANTHROPIC_API_KEY"]
            .iter()
            .find_map(|v| std::env::var(v).ok().filter(|c| !c.trim().is_empty()));
        let Some(clave) = clave else {
            println!("Sin CLAVE_CLAUDE_PRUEBAS_AGENTE: se salta");
            return;
        };
        super::super::en_vivo::encender_en_pruebas();
        let motor = MotorNube::nuevo(Proveedor::Claude, clave.trim().to_string())
            .con_modelo(pindesk_ia::nube::claude::MODELO_CRITICO);
        let salida = std::env::var_os("SALIDA_PRUEBAS_AGENTE")
            .map(PathBuf::from)
            .unwrap_or_else(|| std::env::temp_dir().join("pindesk-agente-de-verdad"));
        let _ = std::fs::create_dir_all(&salida);
        let solo = std::env::var("PINDESK_AGENTE_SOLO").unwrap_or_default();
        let mut informe = String::from("# El agente de verdad\n\n");
        let mut fallaron = Vec::new();
        for e in banco::ESCENARIOS.iter().chain([&banco::PRUEBA_RAPIDA]) {
            if !solo.is_empty() && !e.nombre.contains(solo.as_str()) {
                continue;
            }
            let (r, s) = correr(e, &motor, &salida.join(e.nombre));
            let parte = banco::informe(e, &r, s);
            println!("{parte}");
            informe.push_str(&parte);
            if !banco::paso(&banco::calificar(e, &r)) {
                fallaron.push(e.nombre);
            }
        }
        std::fs::write(salida.join("informe.md"), &informe).unwrap();
        println!("informe: {}", salida.join("informe.md").display());
        if std::env::var("PINDESK_AGENTE_ESTRICTO").as_deref() == Ok("1") {
            assert!(fallaron.is_empty(), "fallaron: {fallaron:?}");
        }
    }
}
