//! **Los niveles de aviso de las tareas con hora** (Android `e1d5905a`,
//! `RecordatoriosDeTareas` y `LlamadasGuardadas`): lo que en el PC hace que
//! una tarea con `⏰` avise con su nivel (`pindesk_frase::avisos`).
//!
//! - **1, tarjeta**: la tarjeta llamativa ([`crate::tarjeta_de_aviso`]) en vez
//!   del pin de siempre, que pide atencion hasta que se ve.
//! - **2, llamada**: la llamada de las notas de voz con hora
//!   ([`crate::llamada`]), que al contestar lee la tarea y deja hablar con la
//!   IA; «Volver a llamar en…» le vuelve a poner la hora ([`volver_a_poner`]).
//! - **3, escalonado**: tarjetas antes de la hora ([`previos_del_cuaderno`],
//!   ids `tarea-aviso:…` que no tocan la tarea al sonar), cada una con mas
//!   fuerza, y a la hora la llamada con sonido.
//!
//! El nivel de cada tarea es **solo de este equipo** (como en el movil, solo
//! del telefono): se guarda en `<datos>/niveles-de-aviso.txt`, fuera de los
//! chats, y no viaja. El de serie, las antelaciones y el sonido estan en
//! Ajustes › Tareas (`[avisos]`).
//!
//! Tras reiniciar no hace falta nada: el vigia vuelve a leer los cuadernos al
//! arrancar y aqui salen otra vez todos los avisos que faltan.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use pindesk_frase::avisos::{self, Filtro, Nivel, Niveles};
use pindesk_proyecto::cuaderno::{self, Cuaderno};
use pindesk_proyecto::mini;
use pindesk_store::Catalogo;
use pindesk_store::ajustes::Avisos;

use crate::recordatorios::Recordatorio;

/// Donde se guarda el nivel de cada tarea.
const FICHERO: &str = "niveles-de-aviso.txt";

/// Lo que se lee y se escribe a la vez.
static CERROJO: Mutex<()> = Mutex::new(());

pub fn ruta(raiz: &Path) -> PathBuf {
    raiz.join(FICHERO)
}

/// Los niveles elegidos a mano.
pub fn niveles(raiz: &Path) -> Niveles {
    std::fs::read_to_string(ruta(raiz))
        .map(|t| avisos::leer_niveles(&t))
        .unwrap_or_default()
}

/// **El nivel con que avisa** la tarea `crudo` (con o sin su hora) de la
/// lista `mensaje`: el elegido o el de Ajustes.
pub fn nivel_de(raiz: &Path, mensaje: &str, crudo: &str) -> Nivel {
    avisos::nivel(
        &niveles(raiz),
        mensaje,
        &crate::tareas::sin_hora(crudo),
        ajustes().nivel(),
    )
}

/// **Que la tarea avise con `nivel`**, y que el vigia lo sepa ya (el nivel 3
/// pone o quita los avisos previos).
pub fn poner_nivel(raiz: &Path, mensaje: &str, crudo: &str, nivel: Nivel) -> std::io::Result<()> {
    {
        let _g = CERROJO.lock().unwrap_or_else(|e| e.into_inner());
        let n = avisos::con_nivel(
            &niveles(raiz),
            mensaje,
            &crate::tareas::sin_hora(crudo),
            nivel,
        );
        std::fs::write(ruta(raiz), avisos::escribir_niveles(&n))?;
    }
    crate::recordatorios::releer(raiz);
    Ok(())
}

/// Lo leido de `[avisos]` y cuando (como `integraciones::ajustes`).
static LEIDO: Mutex<Option<(Instant, Avisos)>> = Mutex::new(None);

/// **Lo de Ajustes** (`[avisos]`), releido como mucho cada dos segundos.
pub fn ajustes() -> Avisos {
    let mut g = LEIDO.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((cuando, a)) = &*g
        && cuando.elapsed() < Duration::from_secs(2)
    {
        return a.clone();
    }
    let a = crate::oscuro::ubicacion()
        .and_then(|u| pindesk_store::cargar(&u).ok())
        .map(|a| a.avisos)
        .unwrap_or_default();
    *g = Some((Instant::now(), a.clone()));
    a
}

/// Lo que acaba de cambiar Ajustes vale ya.
pub fn poner_ajustes(a: Avisos) {
    *LEIDO.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), a));
}

/// **Lo que deja Windows ahora** (`pindesk_shell::no_molestar`), y sin
/// sonido mientras se graba una reunion con «Silenciar» encendido
/// (`ventana_chat::grabar_clase::avisos_silenciados`).
pub fn filtro() -> Filtro {
    let de_windows = match pindesk_shell::no_molestar::ahora() {
        pindesk_shell::no_molestar::Estado::Libre => Filtro::Todo,
        pindesk_shell::no_molestar::Estado::Silencio => Filtro::Prioridad,
        pindesk_shell::no_molestar::Estado::Ocupado => Filtro::Nada,
    };
    avisos::con_la_grabacion_silenciada(
        de_windows,
        crate::ventana_chat::avisos_silenciados_por_la_clase(),
    )
}

/// La lista y la hora local de un id `tarea:<mensaje>:<local_ms>`.
fn de_id(id: &str) -> Option<(&str, i64)> {
    id.strip_prefix("tarea:")
        .and_then(|r| r.rsplit_once(':'))
        .and_then(|(m, t)| Some((m, t.parse::<i64>().ok()?)))
}

/// **Los avisos previos del nivel 3** de las tareas pendientes de un
/// cuaderno: los que aun no han pasado. La hora de cada tarea sigue siendo
/// la de `tareas::avisos_del_cuaderno`.
pub fn previos_del_cuaderno(c: &Cuaderno, raiz: &Path, ahora_utc: i64) -> Vec<Recordatorio> {
    let a = ajustes();
    let de_serie = a.nivel();
    let antes = a.antes();
    let elegidos = niveles(raiz);
    let mut v = Vec::new();
    for m in c.mensajes.iter().filter(|m| crate::pedidos::es_lista(m)) {
        for t in mini::leer_tareas(&m.texto).into_iter().filter(|t| !t.hecha) {
            let Some(local) = crate::tareas::hora_de_tarea(&t.texto) else {
                continue;
            };
            let sin = crate::tareas::sin_hora(&t.texto);
            if avisos::nivel(&elegidos, &m.id, &sin, de_serie) != Nivel::Escalonado {
                continue;
            }
            let id_final = crate::tareas::id_de_recordatorio(&m.id, local);
            let texto = format!("☑ {}", mini::partir(&sin).0.trim());
            for aviso in avisos::plan(
                &id_final,
                crate::recordatorios::de_local_a_utc(local),
                Nivel::Escalonado,
                &antes,
                ahora_utc,
            ) {
                if aviso.llamada {
                    continue;
                }
                v.push(Recordatorio {
                    id: aviso.id,
                    cuando_utc_ms: aviso.cuando,
                    texto: texto.clone(),
                });
            }
        }
    }
    v
}

/// Una tarea pendiente con hora, como la ve el aviso.
struct Pendiente {
    mensaje: String,
    lista: String,
    crudo: String,
    local: i64,
}

/// La tarea pendiente de la lista `mensaje` con la hora local `local`.
fn pendiente(carpeta: &Path, mensaje: &str, local: i64) -> Option<Pendiente> {
    let c = Cuaderno::leer_de(carpeta).ok()?;
    let m = c.mensajes.iter().find(|m| m.id == mensaje)?;
    let t = mini::leer_tareas(&m.texto)
        .into_iter()
        .find(|t| !t.hecha && crate::tareas::hora_de_tarea(&t.texto) == Some(local))?;
    Some(Pendiente {
        mensaje: m.id.clone(),
        lista: crate::pedidos::nombre_de_lista(m),
        crudo: t.texto,
        local,
    })
}

/// La raiz de los datos de la carpeta de un chat (`<raiz>/proyectos/<id>`).
fn raiz_de(carpeta: &Path) -> Option<&Path> {
    carpeta.parent()?.parent()
}

/// **Sono la hora de una tarea** (`tarea:…`): avisa con su nivel. `false` si
/// no es de una tarea que siga pendiente con esa hora: entonces sale como
/// siempre (el pin). `respaldo`: lo que sale si la tarjeta no se puede abrir.
pub fn sonar(
    carpeta: &Path,
    r: &Recordatorio,
    textos: &Catalogo,
    rotulos: crate::llamada::Rotulos,
    hwnd_app: isize,
    respaldo: Option<pindesk_shell::notificacion::Toast>,
) -> bool {
    let Some((mensaje, local)) = de_id(&r.id) else {
        return false;
    };
    let (Some(p), Some(raiz)) = (pendiente(carpeta, mensaje, local), raiz_de(carpeta)) else {
        return false;
    };
    let nivel = nivel_de(raiz, &p.mensaje, &p.crudo);
    tracing::info!(id = %r.id, nivel = nivel.numero(), "suena una tarea con su nivel");
    let tarjeta = tarjeta(carpeta, &p, 0, None, textos, respaldo, hwnd_app);
    if nivel.llama() {
        let a = ajustes();
        let sin_tono = !avisos::sonido_de_la_llamada(nivel, filtro(), a.sonar_con_no_molestar);
        let lista = if p.lista.trim().is_empty() {
            textos.t("aviso-tarea")
        } else {
            p.lista.clone()
        };
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("lista", lista);
        let detalle = format!("📞 {}", textos.t_args("aviso-detalle-llamada", &args));
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("tarea", tarjeta.titulo.clone());
        let texto = textos.t_args("aviso-recuerda", &args);
        // **Con mi voz** (Android 0.280, `Nivel::Voz`): al contestar suena la
        // grabacion de la tarea, si esta en este equipo; si no, se lee el
        // texto, como la llamada de siempre.
        let grabacion = pindesk_proyecto::adjuntos_de_tarea::grabacion(&p.crudo).and_then(|g| {
            let proyecto = carpeta.file_name()?.to_str()?;
            crate::tareas::ruta_de_imagen(raiz, proyecto, &g)
        });
        let (audio, texto) = avisos::recado(nivel, grabacion, texto);
        crate::llamada::lanzar(
            crate::llamada::Llamada {
                audio,
                nombre: tarjeta.titulo.clone(),
                carpeta: carpeta.to_path_buf(),
                mensaje: avisos::id_de_llamada(&p.mensaje, &tarjeta.sin_hora),
                detalle,
                texto,
                sin_tono,
            },
            rotulos,
            hwnd_app,
        );
        return true;
    }
    crate::tarjeta_de_aviso::mostrar(tarjeta);
    true
}

/// **Un aviso previo del nivel 3** (`tarea-aviso:…`): la tarjeta con lo que
/// falta y la fuerza de su paso. No toca la tarea; si ya no esta pendiente
/// a esa hora (hecha, quitada, cambiada de hora), nada.
pub fn sonar_previo(carpeta: &Path, id: &str, textos: &Catalogo, hwnd_app: isize) {
    let Some(previo) = avisos::de_previo(id) else {
        return;
    };
    let Some((mensaje, local)) = de_id(&previo.id_final) else {
        return;
    };
    let Some(p) = pendiente(carpeta, mensaje, local) else {
        tracing::info!(id, "el aviso previo es de una tarea que ya no espera");
        return;
    };
    let fuerza = avisos::intensidad_de_paso(previo.paso, previo.total);
    let t = tarjeta(
        carpeta,
        &p,
        previo.minutos,
        Some(fuerza),
        textos,
        None,
        hwnd_app,
    );
    crate::tarjeta_de_aviso::mostrar(t);
}

/// Lo que ensena la tarjeta de una tarea, ya traducido (el `Catalogo` no
/// cruza hilos).
fn tarjeta(
    carpeta: &Path,
    p: &Pendiente,
    minutos_antes: u32,
    intensidad: Option<u8>,
    textos: &Catalogo,
    respaldo: Option<pindesk_shell::notificacion::Toast>,
    hwnd_app: isize,
) -> crate::tarjeta_de_aviso::Tarjeta {
    use pindesk_frase::estilo_de_tarjeta as e;
    let sin_hora = crate::tareas::sin_hora(&p.crudo).trim().to_string();
    let visible = mini::partir(&sin_hora).0.trim().to_string();
    let f = crate::tareas::frase::marcas(&visible);
    let titulo = [f.titulo.trim(), visible.as_str()]
        .into_iter()
        .find(|t| !t.is_empty())
        .unwrap_or("🖼️")
        .to_string();
    let urgencia = e::urgencia(&p.crudo, f.urgencia);
    let tema = e::tema(&titulo, &p.lista, &f.etiquetas);
    let oscuro = !pindesk_sistema::entorno::tema_claro_de_windows();
    let a = ajustes();
    let filtro = filtro();
    let ahora = pindesk_shell::entorno::ahora_local_ms();
    let unidades = (
        textos.t("aviso-unidad-d"),
        textos.t("aviso-unidad-h"),
        textos.t("aviso-unidad-min"),
    );
    let cuando = if minutos_antes == 0 {
        textos.t("aviso-ahora")
    } else {
        let mut args = fluent_bundle::FluentArgs::new();
        args.set(
            "cuanto",
            avisos::duracion(minutos_antes, &unidades.0, &unidades.1, &unidades.2),
        );
        textos.t_args("aviso-en", &args)
    };
    let urgencia_rotulo = match urgencia {
        e::Urgencia::Baja => Some(textos.t("aviso-urgencia-baja")),
        e::Urgencia::Normal => None,
        e::Urgencia::Urgente => Some(textos.t("aviso-urgencia-urgente")),
        e::Urgencia::MuyUrgente => Some(textos.t("aviso-urgencia-muy")),
    };
    crate::tarjeta_de_aviso::Tarjeta {
        clave: avisos::clave(&p.mensaje, &sin_hora),
        carpeta: carpeta.to_path_buf(),
        mensaje: p.mensaje.clone(),
        sin_hora,
        titulo,
        nota: f.nota.filter(|n| !n.trim().is_empty()),
        lista: if p.lista.trim().is_empty() {
            textos.t("aviso-tarea")
        } else {
            p.lista.clone()
        },
        hora: crate::recordatorios::cuando_legible(p.local, ahora),
        cuando,
        urgencia: urgencia_rotulo,
        estilo: e::estilo(tema, urgencia, oscuro),
        intensidad: intensidad.unwrap_or_else(|| avisos::intensidad_de_urgencia(urgencia)),
        modo: avisos::modo_de_atencion(filtro, a.sonido),
        rotulos: crate::tarjeta_de_aviso::Rotulos {
            completar: textos.t("aviso-completar"),
            descompletar: textos.t("aviso-descompletar"),
            hecha: textos.t("aviso-hecha"),
            cerrar: textos.t("aviso-cerrar"),
            achicar: textos.t("aviso-achicar"),
            ver_mas: textos.t("aviso-ver-mas"),
            posponer: textos.t("aviso-posponer"),
            cinco_min: textos.t("aviso-posponer-5-min"),
            una_hora: textos.t("aviso-posponer-1-h"),
            manana: textos.t("aviso-posponer-manana"),
            abrir: textos.t("aviso-abrir"),
            hecho: textos.t("aviso-hecho"),
            pospuesta: {
                let mut args = fluent_bundle::FluentArgs::new();
                args.set("cuando", crate::tarjeta_de_aviso::HUECO);
                textos.t_args("aviso-pospuesta", &args)
            },
        },
        respaldo,
        hwnd_app,
        // A la hora, no en un aviso previo: posponer moveria la tarea atras.
        posponer: minutos_antes == 0,
    }
}

/// **La burbuja de la tarjeta**: marca (`hecha`) o desmarca la tarea
/// `sin_hora` de la lista `mensaje`, y el vigia lo sabe ya (los avisos que
/// le quedaban se quitan). `Ok(false)` si ya no esta.
pub fn marcar(carpeta: &Path, mensaje: &str, sin_hora: &str, hecha: bool) -> anyhow::Result<bool> {
    let (Some(raiz), Some(proyecto)) = (
        raiz_de(carpeta),
        carpeta.file_name().and_then(|n| n.to_str()),
    ) else {
        return Ok(false);
    };
    let m = crate::pedidos::mensaje_de(raiz, proyecto, mensaje)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    let Some(i) = mini::leer_tareas(&m.texto).iter().position(|t| {
        t.hecha != hecha && crate::tareas::sin_hora(&t.texto).trim() == sin_hora.trim()
    }) else {
        return Ok(false);
    };
    crate::pedidos::marcar_tarea(raiz, proyecto, mensaje, i, hecha)
        .map_err(|e| anyhow::anyhow!("{e:?}"))?;
    crate::recordatorios::releer(raiz);
    crate::tareas::refrescar();
    crate::ventana_chat::refrescar();
    Ok(true)
}

/// **«Volver a llamar en…» de una tarea** (`id` de
/// `avisos::id_de_llamada`): le vuelve a poner la hora (al sonar se le
/// quito). `Ok(false)` si ya no esta pendiente: entonces no vuelve a llamar.
pub fn volver_a_poner(carpeta: &Path, id: &str, cuando_utc_ms: i64) -> std::io::Result<bool> {
    let Some((mensaje, sin)) = avisos::de_id_de_llamada(id) else {
        return Ok(false);
    };
    let c = Cuaderno::leer_de(carpeta)?;
    let Some(m) = c.mensajes.iter().find(|m| m.id == mensaje) else {
        return Ok(false);
    };
    let mut tareas = mini::leer_tareas(&m.texto);
    let Some(t) = tareas
        .iter_mut()
        .find(|t| !t.hecha && crate::tareas::sin_hora(&t.texto).trim() == sin.trim())
    else {
        return Ok(false);
    };
    let local = pindesk_shell::entorno::a_local(cuando_utc_ms);
    t.texto = crate::tareas::con_hora(&t.texto, local);
    let mut m = m.clone();
    m.texto = mini::escribir_tareas(&mini::titulo(&m.texto), &tareas);
    let puesto = cuaderno::reemplazar(carpeta, &m)?;
    if puesto {
        crate::sincronizar::automatica::avisar_tareas_en(carpeta);
        if let Some(raiz) = raiz_de(carpeta) {
            crate::recordatorios::releer(raiz);
        }
        crate::tareas::refrescar();
    }
    Ok(puesto)
}

/// El rotulo de un nivel en los menus: «🔔 Tarjeta».
pub fn rotulo(textos: &Catalogo, n: Nivel) -> String {
    format!(
        "{} {}",
        n.emoji(),
        textos.t(match n {
            Nivel::Tarjeta => "aviso-nivel-1",
            Nivel::Llamada => "aviso-nivel-2",
            Nivel::Escalonado => "aviso-nivel-3",
            Nivel::Voz => "aviso-nivel-4",
        })
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_nivel_de_cada_tarea_se_guarda_aparte_y_sigue_a_la_tarea() {
        let raiz = std::env::temp_dir().join(format!("pindesk-niveles-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let crudo = "pagar el alquiler ⏰ 2026-12-01 10:00";
        poner_nivel(&raiz, "lista-1", crudo, Nivel::Escalonado).unwrap();
        // Sin la hora (al sonar se quita) sigue siendo la misma tarea.
        assert_eq!(
            avisos::nivel(
                &niveles(&raiz),
                "lista-1",
                "pagar el alquiler",
                Nivel::Tarjeta
            ),
            Nivel::Escalonado
        );
        // Caso negativo: otra lista no tiene ese nivel.
        assert_eq!(
            avisos::nivel(&niveles(&raiz), "otra", "pagar el alquiler", Nivel::Tarjeta),
            Nivel::Tarjeta
        );
        assert_eq!(de_id("tarea:lista-1:123"), Some(("lista-1", 123)));
        assert_eq!(de_id("tarea-aviso:5:1:2:tarea:x:1"), None);
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
