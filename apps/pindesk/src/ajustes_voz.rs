//! **Ajustes › Voz › Llamada con IA: el oido** (Android `757db20a`,
//! `470cbfcd`, `050af268`, `17c5cf1b`, `d7011b37`; la tarjeta
//! `OidoDeLaLlamadaCard`): con que se oye la llamada, el modelo y bajarlo
//! ya, **probar el microfono** con su barra, con que voz habla, interrumpirla
//! y los turnos.
//!
//! Aqui lo que hace cada fila; las filas son de `ventana_ajustes`. Nada de
//! esto tumba la ventana: lo que mira el disco o la red va en su hilo y avisa
//! (`voz_motor::avisar`) para repintar.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use fluent_bundle::FluentArgs;
use pindesk_store::{Catalogo, Idioma};
use pindesk_voz::llamada::micro;
use pindesk_voz::llamada::modelos;
use pindesk_voz::llamada::oido::{EleccionDelOido, Reconocedor};

fn avisar() {
    crate::voz_motor::avisar();
}

// ------------------------------------------------------------ con que se oye

/// El nombre de un reconocedor para la fila.
fn nombre(t: &Catalogo, r: Reconocedor) -> String {
    t.t(match r {
        Reconocedor::Whisper => "ajustes2-llamada-oido-whisper",
        Reconocedor::Vosk => "ajustes2-llamada-oido-vosk",
        Reconocedor::Windows => "ajustes2-llamada-oido-windows",
        Reconocedor::Servidor => "ajustes2-llamada-oido-servidor",
    })
}

/// Las opciones de «Con que se oye», en el orden de
/// [`EleccionDelOido::OPCIONES`].
pub fn opciones_del_oido(t: &Catalogo) -> Vec<String> {
    EleccionDelOido::OPCIONES
        .iter()
        .map(|e| match e {
            EleccionDelOido::Automatico => t.t("ajustes2-llamada-oido-auto"),
            EleccionDelOido::Solo(r) => nombre(t, *r),
        })
        .collect()
}

pub fn indice_del_oido(guardada: &str) -> usize {
    let e = EleccionDelOido::de(guardada);
    EleccionDelOido::OPCIONES
        .iter()
        .position(|x| *x == e)
        .unwrap_or(0)
}

/// **Con que se oye ahora** (la linea de ayuda de la fila): el primero del
/// orden (con el motor de voz unico, Vosk si esta), con que se afina cada
/// frase (Android `6110c57e`: «Ajustes › Voz dice con que oye el agente») y
/// lo del servidor.
pub fn estado_del_oido(t: &Catalogo, raiz: &Path, idioma: Idioma, guardada: &str) -> String {
    let o =
        crate::llamada_con_ia::oir::oidos(raiz, idioma, crate::llamada_con_ia::oir::SERVIDOR_SI);
    let e = pindesk_voz::motor_unico::eleccion_del_oido(EleccionDelOido::de(guardada), o.vosk);
    let orden = pindesk_voz::llamada::oido::orden(e, o);
    let mut s = match orden.first() {
        Some(r) => {
            let mut a = FluentArgs::new();
            a.set("motor", nombre(t, *r));
            t.t_args("ajustes2-llamada-oido-usa", &a)
        }
        None => t.t("ajustes2-llamada-oido-nada"),
    };
    let afina = match crate::motor_de_voz::afinado(raiz, o.servidor) {
        pindesk_voz::motor_unico::Afinado::Qwen3 => Some("ajustes2-llamada-afina-qwen3"),
        pindesk_voz::motor_unico::Afinado::Nube => Some("ajustes2-llamada-afina-nube"),
        pindesk_voz::motor_unico::Afinado::Nada => None,
    };
    if let Some(k) = afina {
        s.push(' ');
        s.push_str(&t.t(k));
    }
    if crate::motor_de_voz::gama() == pindesk_voz::motor_unico::Gama::Alta
        && !crate::motor_de_voz::qwen3_listo(raiz)
    {
        s.push(' ');
        s.push_str(&t.t("ajustes2-llamada-afina-qwen3-falta"));
    }
    s.push(' ');
    s.push_str(&t.t(if o.servidor {
        "ajustes2-llamada-servidor-si"
    } else {
        "ajustes2-llamada-servidor-no"
    }));
    s
}

// ------------------------------------------------------------ el modelo

static BAJANDO_WHISPER: AtomicBool = AtomicBool::new(false);
/// Milesimas de la descarga de los modelos de los turnos o de Whisper.
static AVANCE: AtomicU32 = AtomicU32::new(0);
static FALLO: Mutex<Option<String>> = Mutex::new(None);

/// Lo que hace falta para oir con lo elegido (sin contar el servidor): que
/// falta, en MB.
/// `segundo`: el otro idioma que se entiende a la vez (`[llamada]
/// dos_idiomas`, Android `49ee1085`): con Vosk, su modelo tambien.
fn falta(
    raiz: &Path,
    idioma: Idioma,
    segundo: Option<&str>,
    guardada: &str,
    turnos: bool,
) -> Vec<(String, u64)> {
    let codigo = crate::voz::idioma_de_voz(idioma);
    let mut v = Vec::new();
    match EleccionDelOido::de(guardada) {
        EleccionDelOido::Solo(Reconocedor::Vosk) => {
            let b = pindesk_voz::vosk_instalar::falta_bajar(raiz, codigo);
            if b > 0 {
                v.push(("Vosk".to_string(), b.div_ceil(1_000_000)));
            }
            if let Some(s) = segundo {
                // El motor (la DLL) es el mismo: si falta, ya va con el primero.
                let mut b = pindesk_voz::vosk_instalar::falta_bajar(raiz, s);
                if pindesk_voz::idiomas::buscar_motor(raiz, None).is_none() {
                    b = b.saturating_sub(pindesk_voz::vosk_instalar::MOTOR.bytes);
                }
                if b > 0 {
                    v.push((format!("Vosk ({s})"), b.div_ceil(1_000_000)));
                }
            }
        }
        EleccionDelOido::Solo(Reconocedor::Windows | Reconocedor::Servidor) => {}
        _ => {
            if !pindesk_voz::whisper::modelo_listo(raiz) {
                v.push(("Whisper".to_string(), pindesk_voz::whisper::MEGAS));
            }
        }
    }
    if turnos && !modelos::listos(raiz) {
        v.push(("Silero + Smart Turn".to_string(), modelos::megas()));
    }
    v
}

/// Si se esta bajando algo de la llamada.
pub fn bajando() -> bool {
    BAJANDO_WHISPER.load(Ordering::SeqCst)
        || crate::llamada_con_ia::oir::bajando_turnos()
        || crate::voz_en_vivo::bajando()
}

/// **El segundo idioma con que se oye** la llamada (o `None`): el de
/// `[voz]` o el ingles, si `[llamada] dos_idiomas` esta encendido.
pub fn segundo_idioma(a: &pindesk_store::Ajustes, idioma: Idioma) -> Option<String> {
    pindesk_voz::llamada::dos_idiomas::par(
        a.llamada.dos_idiomas,
        crate::voz::idioma_de_voz(idioma),
        &a.voz.segundo_idioma,
    )
    .segundo
}

/// **La linea del modelo**: lo que hay, lo que falta (y cuanto pesa), como
/// va la descarga o por que fallo. Y si queda algo por bajar.
pub fn estado_del_modelo(
    t: &Catalogo,
    raiz: &Path,
    idioma: Idioma,
    segundo: Option<&str>,
    guardada: &str,
    turnos: bool,
) -> (String, bool) {
    if bajando() {
        let mut a = FluentArgs::new();
        a.set("pct", (AVANCE.load(Ordering::Relaxed) / 10).to_string());
        return (t.t_args("ajustes2-llamada-modelo-bajando", &a), false);
    }
    let faltan = falta(raiz, idioma, segundo, guardada, turnos);
    let mut s = if faltan.is_empty() {
        t.t("ajustes2-llamada-modelo-listo")
    } else {
        let mut a = FluentArgs::new();
        a.set(
            "que",
            faltan
                .iter()
                .map(|(q, _)| q.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        );
        a.set("mb", faltan.iter().map(|(_, m)| m).sum::<u64>().to_string());
        t.t_args("ajustes2-llamada-modelo-falta", &a)
    };
    if let Some(f) = FALLO.lock().ok().and_then(|f| f.clone()) {
        s.push_str(" ⚠ ");
        s.push_str(&f);
    }
    (s, !faltan.is_empty())
}

/// **Bajar ahora** lo que falte para oir con lo elegido (y Silero y Smart
/// Turn si los turnos estan encendidos), en su hilo.
pub fn bajar_ahora(
    raiz: PathBuf,
    idioma: Idioma,
    segundo: Option<&str>,
    guardada: &str,
    turnos: bool,
) {
    if let Ok(mut f) = FALLO.lock() {
        *f = None;
    }
    AVANCE.store(0, Ordering::Relaxed);
    match EleccionDelOido::de(guardada) {
        EleccionDelOido::Solo(Reconocedor::Vosk) => {
            let mut idiomas = vec![crate::voz::idioma_de_voz(idioma).to_string()];
            idiomas.extend(segundo.map(str::to_string));
            crate::voz_en_vivo::empezar_descargas(raiz.clone(), idiomas);
        }
        EleccionDelOido::Solo(Reconocedor::Windows | Reconocedor::Servidor) => {}
        _ => {
            if !pindesk_voz::whisper::modelo_listo(&raiz)
                && !BAJANDO_WHISPER.swap(true, Ordering::SeqCst)
            {
                let r = raiz.clone();
                let hecho = std::thread::Builder::new()
                    .name("bajar-whisper-llamada".into())
                    .spawn(move || {
                        pindesk_shell::prioridad::hilo_por_debajo_de_lo_normal();
                        let parar = AtomicBool::new(false);
                        let res = crate::voz::bajar_modelo(
                            &r,
                            &mut |a| {
                                let n = (a.clamp(0.0, 1.0) * 1000.0) as u32;
                                if AVANCE.swap(n, Ordering::Relaxed) / 10 != n / 10 {
                                    avisar();
                                }
                            },
                            &parar,
                        );
                        if let Err(e) = res
                            && let Ok(mut f) = FALLO.lock()
                        {
                            *f = Some(e.to_string());
                        }
                        BAJANDO_WHISPER.store(false, Ordering::SeqCst);
                        avisar();
                    });
                if hecho.is_err() {
                    BAJANDO_WHISPER.store(false, Ordering::SeqCst);
                }
            }
        }
    }
    if turnos {
        crate::llamada_con_ia::oir::bajar_turnos(
            raiz,
            Some(std::sync::Arc::new(|a: f32| {
                if a < 0.0 {
                    if let Ok(mut f) = FALLO.lock() {
                        *f = Some("Silero / Smart Turn".into());
                    }
                } else {
                    AVANCE.store((a.clamp(0.0, 1.0) * 1000.0) as u32, Ordering::Relaxed);
                }
                avisar();
            })),
        );
    }
    avisar();
}

// ------------------------------------------------------------ probar el microfono

static PROBANDO: AtomicBool = AtomicBool::new(false);
/// El rms de ahora (bits de un f64) y si da silencio digital.
static NIVEL: AtomicU64 = AtomicU64::new(0);
static MUDO: AtomicBool = AtomicBool::new(false);

/// Lo que dura la prueba como mucho.
const PRUEBA: Duration = Duration::from_secs(20);

pub fn probando() -> bool {
    PROBANDO.load(Ordering::SeqCst)
}

/// **Empieza o para la prueba del microfono**: lo que suena, cada 100 ms,
/// a la barra de la fila. No se guarda nada.
pub fn alternar_prueba() {
    if PROBANDO.swap(true, Ordering::SeqCst) {
        PROBANDO.store(false, Ordering::SeqCst);
        avisar();
        return;
    }
    NIVEL.store(0f64.to_bits(), Ordering::SeqCst);
    MUDO.store(false, Ordering::SeqCst);
    let hecho = std::thread::Builder::new()
        .name("probar-microfono".into())
        .spawn(|| {
            let destino = std::env::temp_dir()
                .join(format!("pindesk-prueba-micro-{}.m4a", std::process::id()));
            let (sus, receptor) = pindesk_motor_audio::pcm::suscripcion(64);
            let g = match pindesk_audio::Grabadora::empezar_con_pcm(
                &destino,
                pindesk_audio::Fuentes::MICROFONO,
                vec![sus],
            ) {
                Ok(g) => g,
                Err(e) => {
                    tracing::warn!(?e, "probar el microfono: no abre");
                    MUDO.store(true, Ordering::SeqCst);
                    PROBANDO.store(false, Ordering::SeqCst);
                    avisar();
                    return;
                }
            };
            let t0 = Instant::now();
            let mut vigia = micro::VigiaDelSilencio::default();
            let mut ultimo = Instant::now();
            let mut maximo = 0f64;
            while PROBANDO.load(Ordering::SeqCst) && t0.elapsed() < PRUEBA {
                match receptor.recibir_hasta(Duration::from_millis(100)) {
                    Ok(b) => {
                        let r = micro::rms(&b.muestras);
                        let ms = (b.muestras.len() as i64 * 1000)
                            / (i64::from(b.muestreo.max(1)) * i64::from(b.canales.max(1)));
                        if vigia.mirar(micro::pico(&b.muestras), r, ms, true) {
                            MUDO.store(true, Ordering::SeqCst);
                        }
                        maximo = maximo.max(r);
                        receptor.devolver(b);
                    }
                    Err(pindesk_audio::SinBloque::Vacio) => {}
                    Err(pindesk_audio::SinBloque::Cerrado) => break,
                }
                if ultimo.elapsed() >= Duration::from_millis(100) {
                    NIVEL.store(maximo.to_bits(), Ordering::SeqCst);
                    maximo = 0.0;
                    ultimo = Instant::now();
                    avisar();
                }
            }
            g.cancelar();
            PROBANDO.store(false, Ordering::SeqCst);
            avisar();
        });
    if hecho.is_err() {
        PROBANDO.store(false, Ordering::SeqCst);
    }
    avisar();
}

/// **La linea de la prueba**: la barra y los dB mientras se prueba; si da
/// silencio, el aviso; si no, la ayuda.
pub fn linea_del_micro(t: &Catalogo) -> String {
    if MUDO.load(Ordering::SeqCst) {
        return t.t("ajustes2-llamada-micro-mudo");
    }
    if probando() {
        let r = f64::from_bits(NIVEL.load(Ordering::SeqCst));
        return micro::barra_en_letras(r, 16);
    }
    t.t("ajustes2-ayuda-llamada-micro")
}

// ------------------------------------------------------------ con que voz

static PIDIENDO_VOCES: AtomicBool = AtomicBool::new(false);

/// **Las voces que se ofrecen**: automatica, la de Windows y las mejores de
/// Microsoft del idioma (de la lista guardada; si no hay, se pide en su
/// hilo y se repinta). (lo que se guarda, el rotulo)
pub fn voces(t: &Catalogo, raiz: &Path, idioma: Idioma) -> Vec<(String, String)> {
    let mut v = vec![
        (String::new(), t.t("ajustes2-llamada-voz-auto")),
        ("windows".to_string(), t.t("ajustes2-llamada-voz-windows")),
    ];
    let carpeta = crate::leer_en_voz::carpeta_de_edge(raiz);
    let guardadas = pindesk_voz::edge::voces_guardadas(&carpeta);
    if guardadas.is_empty() && !PIDIENDO_VOCES.swap(true, Ordering::SeqCst) {
        let _ = std::thread::Builder::new()
            .name("voces-de-microsoft".into())
            .spawn(move || {
                let _ = pindesk_voz::edge::voces(&carpeta);
                avisar();
            });
    }
    let codigo = crate::voz::idioma_de_voz(idioma);
    for x in pindesk_voz::edge::las_mejores(&guardadas, codigo)
        .into_iter()
        .take(4)
    {
        v.push((x.nombre.clone(), format!("{} · Microsoft", x.corto())));
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_opciones_del_oido_van_y_vuelven() {
        for (i, e) in EleccionDelOido::OPCIONES.iter().enumerate() {
            assert_eq!(indice_del_oido(e.guardar()), i);
        }
        assert_eq!(indice_del_oido("lo que sea"), 0);
    }
}
