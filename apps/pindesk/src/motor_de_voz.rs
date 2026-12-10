//! **El motor de voz unico de la app** (Android `45d9962e`, `MotorDeVoz`):
//! gama alta o baja, elegida por el equipo o a mano en Ajustes › Voz
//! (`[voz] gama`). Lo puro esta en `pindesk_voz::motor_unico`; aqui, lo que
//! se guarda, lo que se baja y la linea de ayuda de la fila.
//!
//! Quien oye pregunta aqui:
//!
//! - **La llamada con IA y el agente** (`llamada_con_ia::oir::Transcriptor`):
//!   Vosk si esta bajado (si no, el orden de siempre) y cada frase cerrada,
//!   afinada con Qwen3-ASR en gama alta o con el servidor en gama baja
//!   ([`afinado`]).
//! - **Las notas y grabaciones** (`voz_motor`): Qwen3-ASR en gama alta,
//!   Whisper en gama baja ([`pindesk_voz::motor_unico::para_notas`]).
//! - **La reunion en vivo** (`voz_en_vivo`): Vosk en cuanto esta bajado,
//!   en las dos gamas.
//!
//! Nada se baja solo: la fila de Ajustes dice lo que falta y lo baja al
//! pulsarla ([`bajar_lo_que_falta`]).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};

use fluent_bundle::FluentArgs;
use pindesk_store::{Ajustes, Catalogo, Idioma, Ubicacion};
use pindesk_voz::motor_unico::{self, Afinado, Equipo, Falta, Gama, GamaDelEquipo};

/// La elegida a mano: 0 ninguna (la recomendada), 1 alta, 2 baja.
static ELEGIDA: AtomicU8 = AtomicU8::new(0);

/// **Aplica `[voz] gama`**: al arrancar y al cerrar los ajustes.
pub fn aplicar(a: &Ajustes) {
    let n = match Gama::de(&a.voz.gama) {
        None => 0,
        Some(Gama::Alta) => 1,
        Some(Gama::Baja) => 2,
    };
    ELEGIDA.store(n, Ordering::Relaxed);
}

/// La elegida a mano, o `None` (vale la recomendada).
pub fn elegida() -> Option<Gama> {
    match ELEGIDA.load(Ordering::Relaxed) {
        1 => Some(Gama::Alta),
        2 => Some(Gama::Baja),
        _ => None,
    }
}

/// Lo que se mira de este equipo: la memoria (`voz_motor::fijar_memoria`) y
/// la gama de `pindesk_nivel` (`va_lento::fijar_equipo`).
pub fn equipo() -> Equipo {
    Equipo {
        memoria_mb: crate::voz_motor::memoria_mb(),
        gama: match pindesk_ui::rendimiento::gama() {
            pindesk_ui::rendimiento::Gama::Alta => GamaDelEquipo::Alta,
            pindesk_ui::rendimiento::Gama::Media => GamaDelEquipo::Media,
            pindesk_ui::rendimiento::Gama::Baja => GamaDelEquipo::Baja,
        },
    }
}

/// **La gama con que se oye ahora.**
pub fn gama() -> Gama {
    motor_unico::efectiva(elegida(), equipo())
}

/// La recomendada para este equipo.
pub fn recomendada() -> Gama {
    motor_unico::recomendada(equipo())
}

/// **Lo de antes, al motor unico** (una vez, al arrancar): `[voz] motor =
/// "qwen3"` pasa a la gama alta si cabe; `[voz] en_vivo` deja de ser una
/// eleccion. Si cambio algo, se guarda (sin tocar los comentarios).
pub fn migrar(ubicacion: &Ubicacion, a: &mut Ajustes) {
    let alta = motor_unico::alta_posible(equipo());
    if a.migrar_motor_de_voz(alta) {
        tracing::info!(gama = %a.voz.gama, "motor de voz: lo de antes, a la gama");
        if let Err(e) = pindesk_store::ajustes::guardar_conservando(ubicacion, a) {
            tracing::warn!(?e, "motor de voz: no se pudo guardar la migracion");
        }
    }
}

/// Los idiomas con que se oye en todas partes: el de la app y, si se
/// entienden dos a la vez, el segundo de `[voz]` (o el ingles).
pub fn idiomas(a: &Ajustes, idioma: Idioma) -> Vec<String> {
    pindesk_voz::llamada::dos_idiomas::par(
        a.llamada.dos_idiomas,
        crate::voz::idioma_de_voz(idioma),
        &a.voz.segundo_idioma,
    )
    .todos()
    .into_iter()
    .map(str::to_string)
    .collect()
}

/// Si Qwen3-ASR esta bajado y ONNX Runtime a mano.
pub fn qwen3_listo(raiz: &Path) -> bool {
    pindesk_voz::qwen3::modelo_listo(raiz)
}

/// **Con que se afina cada frase** en la llamada y el agente.
pub fn afinado(raiz: &Path, nube: bool) -> Afinado {
    motor_unico::afinado_en_vivo(gama(), qwen3_listo(raiz), nube)
}

/// **Lo que falta bajar** para la gama de ahora.
pub fn falta(raiz: &Path, idiomas: &[String]) -> Falta {
    let ids: Vec<&str> = idiomas.iter().map(String::as_str).collect();
    motor_unico::que_falta(
        gama(),
        &ids,
        &|i| pindesk_voz::vosk_instalar::modelo_para(i).is_some(),
        &|i| pindesk_voz::vosk_instalar::listo(raiz, i),
        motor_unico::alta_posible(equipo()),
        qwen3_listo(raiz),
    )
}

/// Lo que pesa lo que falta, en MB.
pub fn megas_que_faltan(raiz: &Path, f: &Falta) -> u64 {
    let vosk: u64 = f
        .vosk
        .iter()
        .map(|i| pindesk_voz::vosk_instalar::falta_bajar(raiz, i))
        .sum::<u64>()
        .div_ceil(1_000_000);
    let qwen3 = if f.qwen3 {
        pindesk_voz::qwen3::megas_a_bajar(raiz)
    } else {
        0
    };
    vosk + qwen3
}

/// Si algo del motor se esta bajando.
pub fn bajando() -> bool {
    crate::voz_en_vivo::bajando() || crate::voz_motor::bajando()
}

/// **Baja lo que falta** (Vosk de cada idioma y, en gama alta, Qwen3-ASR),
/// cada cosa en su hilo, con su avance en la fila.
pub fn bajar_lo_que_falta(raiz: PathBuf, idiomas: &[String]) {
    let f = falta(&raiz, idiomas);
    if !f.vosk.is_empty() {
        crate::voz_en_vivo::empezar_descargas(raiz.clone(), f.vosk.clone());
    }
    if f.qwen3 {
        crate::voz_motor::empezar_descarga(raiz);
    }
}

/// El nombre de una gama, para la fila.
pub fn nombre(t: &Catalogo, g: Gama) -> String {
    t.t(match g {
        Gama::Alta => "ajustes2-voz-gama-alta",
        Gama::Baja => "ajustes2-voz-gama-baja",
    })
}

/// Las opciones de la fila: automatico (con la recomendada), alta y baja.
pub fn opciones(t: &Catalogo) -> Vec<String> {
    let mut a = FluentArgs::new();
    a.set("gama", nombre(t, recomendada()));
    vec![
        t.t_args("ajustes2-voz-gama-auto", &a),
        nombre(t, Gama::Alta),
        nombre(t, Gama::Baja),
    ]
}

/// La opcion elegida en la fila.
pub fn indice(guardada: &str) -> usize {
    match Gama::de(guardada) {
        None => 0,
        Some(Gama::Alta) => 1,
        Some(Gama::Baja) => 2,
    }
}

/// Lo que se guarda para la opcion `cual` de la fila.
pub fn guardar(cual: usize) -> String {
    match cual {
        1 => Gama::Alta.clave().to_string(),
        2 => Gama::Baja.clave().to_string(),
        _ => String::new(),
    }
}

/// **La linea de ayuda de la fila**: que hace la gama de ahora y como esta
/// (lista, lo que falta o bajandose).
pub fn estado(t: &Catalogo, raiz: &Path, idiomas: &[String]) -> String {
    let g = gama();
    let mut s = t.t(match g {
        Gama::Alta => "ajustes2-ayuda-voz-gama-alta",
        Gama::Baja => "ajustes2-ayuda-voz-gama-baja",
    });
    s.push(' ');
    if elegida() == Some(Gama::Alta) && g == Gama::Baja {
        s.push_str(&t.t("ajustes2-voz-gama-no-cabe"));
        return s;
    }
    if bajando() {
        s.push_str(&t.t("ajustes2-voz-gama-bajando"));
        return s;
    }
    if let Some(f) = crate::voz_en_vivo::fallo().or_else(crate::voz_motor::fallo) {
        let mut a = FluentArgs::new();
        a.set("fallo", f);
        s.push_str(&t.t_args("ajustes2-voz-gama-fallo", &a));
        return s;
    }
    let f = falta(raiz, idiomas);
    if f.nada() {
        s.push_str(&t.t("ajustes2-voz-gama-listo"));
    } else {
        let mut a = FluentArgs::new();
        a.set("megas", megas_que_faltan(raiz, &f) as i64);
        s.push_str(&t.t_args("ajustes2-voz-gama-falta", &a));
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_fila_guarda_y_lee_lo_mismo() {
        for cual in 0..3 {
            assert_eq!(indice(&guardar(cual)), cual);
        }
        assert_eq!(guardar(7), "");
        assert_eq!(indice("media"), 0);
    }

    #[test]
    fn lo_elegido_manda_y_sin_elegir_la_recomendada() {
        let mut a = Ajustes::default();
        a.voz.gama = "baja".into();
        aplicar(&a);
        assert_eq!(elegida(), Some(Gama::Baja));
        assert_eq!(gama(), Gama::Baja);
        a.voz.gama.clear();
        aplicar(&a);
        assert_eq!(elegida(), None);
        assert_eq!(gama(), recomendada());
    }
}
