//! **El horario, para el agente** (Android `9407ed83`, `HorarioDelAgente`):
//! consultar, añadir, cambiar y quitar clases sobre el mismo `horario.md`
//! que la vista Horario de Tareas (`horario::semana`, que reescribe solo
//! las lineas de clases y asignaturas). Los dias y las horas dichos los
//! entiende `pindesk_frase::horario_dicho`; lo que no se entiende se
//! pregunta.

use pindesk_frase::horario_dicho::{self, CORTOS, hhmm};
use pindesk_ia::fechas::Momento;
use pindesk_store::Catalogo;
use serde_json::Value;

use super::{Contexto, texto_de};
use crate::horario::semana::{Bloque, Semana};

fn falta(que: &str) -> String {
    format!("No hice nada: falta información ({que}). Pregúntaselo al usuario en una frase.")
}

fn ahora() -> Momento {
    Momento::de_ms_locales(pindesk_shell::entorno::ahora_local_ms())
}

/// El dia de la semana de hoy (0 lunes).
fn hoy() -> u8 {
    pindesk_frase::fechas::dia_de_la_semana(ahora().dia) as u8
}

fn mismo(a: &str, b: &str) -> bool {
    pindesk_ia::acciones::normalizar(a.trim()) == pindesk_ia::acciones::normalizar(b.trim())
}

/// La semana guardada y el texto de donde salio.
fn leer(cx: &Contexto) -> (Semana, String) {
    let ruta = crate::horario::ruta(cx.raiz());
    let texto =
        std::fs::read_to_string(&ruta).unwrap_or_else(|_| crate::horario::PLANTILLA.to_string());
    let h = crate::horario::leer(&texto, ahora());
    (Semana::de_horario(&h), texto)
}

/// Escribe la semana en `horario.md` (como la vista Horario) y relee los
/// avisos.
fn guardar(cx: &Contexto, original: &str, s: &Semana) -> Result<(), String> {
    let nuevo = crate::horario::semana::reescribir(original, s);
    if nuevo != original {
        std::fs::write(crate::horario::ruta(cx.raiz()), &nuevo)
            .map_err(|e| format!("no se pudo guardar el horario: {e}"))?;
    }
    crate::recordatorios::releer(cx.raiz());
    Ok(())
}

fn renglon(b: &Bloque) -> String {
    let mut s = format!(
        "{} {}-{} {}",
        CORTOS[usize::from(b.dia.min(6))],
        hhmm(b.inicio),
        hhmm(b.fin),
        b.nombre
    );
    if let Some(a) = b.aula.as_deref().filter(|a| !a.trim().is_empty()) {
        s.push_str(&format!(" (aula {a})"));
    }
    s
}

/// **El horario en texto**: la semana o un dia.
fn consultar(s: &Semana, dia: Option<u8>) -> String {
    let lineas: Vec<String> = s
        .bloques
        .iter()
        .filter(|b| dia.is_none_or(|d| b.dia == d))
        .map(renglon)
        .collect();
    match (dia, lineas.is_empty()) {
        (Some(d), true) => format!("El {} no hay clases en el horario.", CORTOS[usize::from(d)]),
        (None, true) => "El horario no tiene clases todavía.".into(),
        _ => format!("Horario:\n{}", lineas.join("\n")),
    }
}

/// Los bloques de `asignatura` (y de `dia`, si se dice).
fn suyos(s: &Semana, asignatura: &str, dia: Option<u8>) -> Vec<usize> {
    s.bloques
        .iter()
        .enumerate()
        .filter(|(_, b)| mismo(&b.nombre, asignatura) && dia.is_none_or(|d| b.dia == d))
        .map(|(i, _)| i)
        .collect()
}

/// **Hace una de las del horario.**
pub fn hacer(herramienta: &str, args: &Value, cx: &Contexto) -> Result<String, String> {
    use pindesk_ia::la_app as h;
    let r = match herramienta {
        h::CONSULTAR_HORARIO => {
            let (s, _) = leer(cx);
            let dia = match texto_de(args, "dia") {
                Some(d) => Some(
                    horario_dicho::dia(d, hoy())
                        .ok_or_else(|| falta(&format!("qué día es «{d}»")))?,
                ),
                None => None,
            };
            Ok(consultar(&s, dia))
        }
        h::ANADIR_CLASE => anadir(args, cx),
        h::CAMBIAR_CLASE => cambiar(args, cx),
        h::QUITAR_CLASE => quitar(args, cx),
        otra => Err(format!("la herramienta «{otra}» no es del horario")),
    };
    match r {
        Err(e) if e.starts_with("No hice nada: falta") => Ok(e),
        otro => otro,
    }
}

fn hora_de(args: &Value, campo: &str) -> Result<Option<u32>, String> {
    match texto_de(args, campo) {
        Some(t) => horario_dicho::hora(t)
            .map(Some)
            .ok_or_else(|| falta(&format!("a qué hora es «{t}»"))),
        None => Ok(None),
    }
}

fn anadir(args: &Value, cx: &Contexto) -> Result<String, String> {
    let asignatura = texto_de(args, "asignatura").ok_or_else(|| falta("qué asignatura"))?;
    let dias_dichos = texto_de(args, "dias").ok_or_else(|| falta("qué días"))?;
    let dias = horario_dicho::dias(dias_dichos, hoy())
        .ok_or_else(|| falta(&format!("qué días son «{dias_dichos}»")))?;
    let inicio = hora_de(args, "inicio")?.ok_or_else(|| falta("a qué hora empieza"))?;
    let fin = hora_de(args, "fin")?.unwrap_or((inicio + 60).min(24 * 60 - 1));
    if fin <= inicio {
        return Err(falta("a qué hora acaba (acaba antes de empezar)"));
    }
    let (mut s, original) = leer(cx);
    let aula = texto_de(args, "aula").map(str::to_string);
    for d in &dias {
        s.bloques.push(Bloque {
            dia: *d,
            inicio,
            fin,
            nombre: asignatura.to_string(),
            aula: aula.clone(),
            notas: Vec::new(),
            antelacion: None,
        });
    }
    s.bloques
        .sort_by(|a, b| (a.dia, a.inicio, &a.nombre).cmp(&(b.dia, b.inicio, &b.nombre)));
    guardar(cx, &original, &s)?;
    let dichos: Vec<String> = s
        .bloques
        .iter()
        .filter(|b| mismo(&b.nombre, asignatura))
        .map(renglon)
        .collect();
    Ok(format!("Añadida al horario: {}.", dichos.join(" | ")))
}

fn cambiar(args: &Value, cx: &Contexto) -> Result<String, String> {
    let asignatura = texto_de(args, "asignatura").ok_or_else(|| falta("qué clase"))?;
    let dia = match texto_de(args, "dia") {
        Some(d) => {
            Some(horario_dicho::dia(d, hoy()).ok_or_else(|| falta(&format!("qué día es «{d}»")))?)
        }
        None => None,
    };
    let nuevos = match texto_de(args, "nuevos_dias") {
        Some(d) => Some(
            horario_dicho::dias(d, hoy()).ok_or_else(|| falta(&format!("qué días son «{d}»")))?,
        ),
        None => None,
    };
    let inicio = hora_de(args, "inicio")?;
    let fin = hora_de(args, "fin")?;
    let aula = texto_de(args, "aula").map(str::to_string);
    if nuevos.is_none() && inicio.is_none() && fin.is_none() && aula.is_none() {
        return Err(falta("qué cambio: días, hora o aula"));
    }
    let (mut s, original) = leer(cx);
    let cuales = suyos(&s, asignatura, dia);
    let Some(&primero) = cuales.first() else {
        return Err(format!(
            "no hay ninguna clase de «{asignatura}» en el horario{}",
            dia.map(|d| format!(" el {}", CORTOS[usize::from(d)]))
                .unwrap_or_default()
        ));
    };
    let mut modelo = s.bloques[primero].clone();
    let largo = modelo.fin.saturating_sub(modelo.inicio).max(15);
    if let Some(i) = inicio {
        modelo.inicio = i;
        modelo.fin = fin.unwrap_or((i + largo).min(24 * 60 - 1));
    } else if let Some(f) = fin {
        modelo.fin = f;
    }
    if modelo.fin <= modelo.inicio {
        return Err(falta("a qué hora acaba (acaba antes de empezar)"));
    }
    if let Some(a) = aula {
        modelo.aula = Some(a);
    }
    match nuevos {
        // Otros dias: fuera los de antes y uno por dia nuevo.
        Some(dias) => {
            let quitar: std::collections::BTreeSet<usize> = cuales.iter().copied().collect();
            let mut i = 0;
            s.bloques.retain(|_| {
                let queda = !quitar.contains(&i);
                i += 1;
                queda
            });
            for d in dias {
                s.bloques.push(Bloque {
                    dia: d,
                    ..modelo.clone()
                });
            }
        }
        None => {
            for i in cuales {
                let b = &mut s.bloques[i];
                b.inicio = modelo.inicio;
                b.fin = modelo.fin;
                b.aula = modelo.aula.clone();
            }
        }
    }
    s.bloques
        .sort_by(|a, b| (a.dia, a.inicio, &a.nombre).cmp(&(b.dia, b.inicio, &b.nombre)));
    guardar(cx, &original, &s)?;
    let ahora: Vec<String> = suyos(&s, asignatura, None)
        .into_iter()
        .map(|i| renglon(&s.bloques[i]))
        .collect();
    Ok(format!("Cambiada. Ahora: {}.", ahora.join(" | ")))
}

fn quitar(args: &Value, cx: &Contexto) -> Result<String, String> {
    let asignatura = texto_de(args, "asignatura").ok_or_else(|| falta("qué clase"))?;
    let dicho = texto_de(args, "dia");
    let dia = match dicho {
        Some(d) => {
            Some(horario_dicho::dia(d, hoy()).ok_or_else(|| falta(&format!("qué día es «{d}»")))?)
        }
        None => None,
    };
    let (mut s, original) = leer(cx);
    let cuales = suyos(&s, asignatura, dia);
    if cuales.is_empty() {
        return Err(format!(
            "no hay ninguna clase de «{asignatura}» en el horario así"
        ));
    }
    let textos = Catalogo::nuevo(cx.idioma);
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("asignatura", asignatura.to_string());
    let pregunta = match dicho {
        Some(d) => {
            a.set("dia", d.to_string());
            textos.t_args("agente-preg-quitar-clase-dia", &a)
        }
        None => textos.t_args("agente-preg-quitar-clase", &a),
    };
    if !(cx.confirmar)(&pregunta) {
        return Ok("El usuario dijo que no; el horario sigue igual.".into());
    }
    let quitar: std::collections::BTreeSet<usize> = cuales.iter().copied().collect();
    let mut i = 0;
    s.bloques.retain(|_| {
        let queda = !quitar.contains(&i);
        i += 1;
        queda
    });
    guardar(cx, &original, &s)?;
    Ok(format!(
        "Quitada{} la clase de «{asignatura}»{}.",
        if quitar.len() > 1 { "s" } else { "" },
        dicho.map(|d| format!(" ({d})")).unwrap_or_default()
    ))
}
