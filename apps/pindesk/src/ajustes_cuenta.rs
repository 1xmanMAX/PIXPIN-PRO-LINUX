//! **Ajustes → Cuenta** (7-nov-2026, docs/licencias.md), como la pantalla
//! de la cuenta de Android (`CuentaActivity`): quien entro, su plan (gratis,
//! la prueba de Pro o Pro, y hasta cuando), el cupo del asistente de hoy,
//! «Como tener Pro», que incluye Pro y la version nueva para actualizarse.
//!
//! Aqui solo las filas y lo que hace cada boton; la ventana
//! (`ventana_ajustes`) las pinta como las demas, con su `Clave::Cuenta(n)`.

#![forbid(unsafe_code)]

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use fluent_bundle::FluentArgs;
use pindesk_cuenta::{Aviso, Plan};
use pindesk_store::Catalogo;
use pindesk_ui::ajustes::{Control, Fila};

/// Que hace cada fila (el numero de su `Clave::Cuenta`).
pub(crate) const QUIEN: u8 = 0;
pub(crate) const PLAN: u8 = 1;
pub(crate) const COMO_TENER: u8 = 2;
pub(crate) const CUPO: u8 = 3;
pub(crate) const AVISO: u8 = 4;
pub(crate) const VERSION: u8 = 5;
/// «Entrar con correo» (Android v0.199.0). Desde Android 0.278 va dentro de
/// «Iniciar sesión» (la misma ventana); el numero se queda para no mover los
/// demas.
pub(crate) const CORREO: u8 = 6;
/// «Borrar mi cuenta» (Android `c78f78af`), con la cuenta dentro.
pub(crate) const BORRAR: u8 = 7;
/// «Política de privacidad» (Android `fe15015b`: tambien en Cuenta).
pub(crate) const POLITICA: u8 = 8;
/// Las funciones de Pro van de aqui en adelante (sin boton).
pub(crate) const DE_PRO: u8 = 16;

fn fila(etiqueta: String, ayuda: String, control: Control) -> Fila {
    Fila {
        etiqueta,
        ayuda,
        control,
        cambiado: false,
        quitar: false,
        alto_de_textos: 0,
        anchos_de_control: Vec::new(),
    }
}

/// `2026-11-07` de unos milisegundos desde 1970 (UTC; para una fecha de
/// vencer vale y se lee igual en todos los idiomas).
pub(crate) fn fecha(ms: i64) -> String {
    // De dias a fecha civil (Howard Hinnant, «days_from_civil» al reves).
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Lo que se pide al servidor al abrir la seccion: como mucho una vez por
/// minuto (como Android al abrir la cuenta).
fn refrescar_al_mirar() {
    static ULTIMA: Mutex<Option<Instant>> = Mutex::new(None);
    let mut u = ULTIMA.lock().unwrap_or_else(|e| e.into_inner());
    if u.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
        return;
    }
    *u = Some(Instant::now());
    pindesk_cuenta::actualizar_si_toca(60, Arc::new(|| {}));
}

/// El plan en una linea, y su explicacion.
fn plan(f: &pindesk_cuenta::Ficha, t: &Catalogo) -> (String, String) {
    let ahora = pindesk_cuenta::ahora_ms();
    let Some(l) = &f.licencia else {
        return (t.t("pro-plan-gratis"), t.t("ajustes2-ayuda-cuenta-gratis"));
    };
    let nombre = crate::hoja_pro::nombre_del_plan(l.plan, t);
    let ayuda = match (l.plan, l.hasta) {
        (Plan::Gratis, _) | (_, None) => t.t("ajustes2-ayuda-cuenta-gratis"),
        (Plan::Prueba, Some(h)) => {
            let mut a = FluentArgs::new();
            a.set("dias", l.dias_que_quedan(ahora).unwrap_or(0));
            a.set("fecha", fecha(h));
            t.t_args("ajustes2-cuenta-prueba-quedan", &a)
        }
        (Plan::Pro, Some(h)) => {
            let mut a = FluentArgs::new();
            a.set("fecha", fecha(h));
            t.t_args("ajustes2-cuenta-plan-hasta", &a)
        }
    };
    (nombre, ayuda)
}

/// **La version con la edicion** (como Android desde ae881824): «PinDesk
/// 0.17.0 · completa» o «· restringida». Las dos ediciones se llaman igual y
/// se instalan una encima de la otra; asi se ve cual es la que hay.
pub(crate) fn version_y_edicion() -> String {
    format!(
        "PinDesk {} · {}",
        pindesk_cuenta::actualizacion::actual(),
        pindesk_cuenta::edicion().texto()
    )
}

/// La fila de la version: siempre la version con su edicion y, si se
/// actualiza sola, lo que haya de nuevo.
fn version(t: &Catalogo) -> Option<Fila> {
    if !pindesk_cuenta::actualizacion::activa() {
        return Some(fila(version_y_edicion(), String::new(), Control::Nada));
    }
    let s = pindesk_cuenta::actualizacion::situacion();
    let mut a = FluentArgs::new();
    let Some(n) = &s.nueva else {
        a.set("version", pindesk_cuenta::actualizacion::actual());
        return Some(fila(
            version_y_edicion(),
            t.t_args("ajustes2-version-al-dia", &a),
            Control::Nada,
        ));
    };
    a.set("version", n.version.clone());
    let etiqueta = t.t_args(
        if n.obligatoria {
            "ajustes2-version-obligatoria"
        } else {
            "ajustes2-version-nueva"
        },
        &a,
    );
    let mut ayuda = format!(
        "{} · {}",
        version_y_edicion(),
        t.t("ajustes2-version-ayuda")
    );
    if !n.notas.trim().is_empty() {
        ayuda = format!("{} · {ayuda}", n.notas.trim());
    }
    let (ayuda, control) = if s.instalando {
        (t.t("ajustes2-version-instalando"), Control::Nada)
    } else if let Some(avance) = s.bajando {
        let texto = match avance {
            Some(x) => {
                let mut p = FluentArgs::new();
                p.set("porcentaje", (x * 100.0).round() as i64);
                t.t_args("ajustes2-version-bajando", &p)
            }
            None => t.t("ajustes2-version-bajando-sin"),
        };
        (texto, Control::Nada)
    } else if s.huella_mala {
        (
            format!("⚠️ {}", t.t("ajustes2-version-huella-mala")),
            Control::Boton(t.t("ajustes2-version-boton")),
        )
    } else if let Some(e) = &s.fallo {
        let mut m = FluentArgs::new();
        m.set("motivo", e.clone());
        (
            format!("⚠️ {}", t.t_args("cuenta-fallo", &m)),
            Control::Boton(t.t("ajustes2-version-boton")),
        )
    } else {
        (ayuda, Control::Boton(t.t("ajustes2-version-boton")))
    };
    Some(fila(etiqueta, ayuda, control))
}

/// **Las filas de la seccion**, con el numero de cada una.
pub(crate) fn filas(t: &Catalogo) -> Vec<(u8, Fila)> {
    refrescar_al_mirar();
    let mut v = vec![(u8::MAX, Fila::grupo(t.t("ajustes2-g-cuenta")))];
    if !pindesk_cuenta::configurado() {
        v.push((
            AVISO,
            fila(
                t.t("ajustes2-cuenta-sin-configurar"),
                String::new(),
                Control::Nada,
            ),
        ));
    } else if pindesk_cuenta::completa() {
        v.push((
            AVISO,
            fila(
                t.t("ajustes2-cuenta-completa"),
                String::new(),
                Control::Nada,
            ),
        ));
    }
    let f = pindesk_cuenta::ficha();
    let con_cuenta = pindesk_cuenta::con_cuenta();
    let quien = match (&f.cuenta, f.entrando) {
        (_, true) => (
            t.t("ajustes2-cuenta-sin-entrar"),
            t.t("cuenta-entrar-esperando"),
            Control::Boton(t.t("pro-cerrar")),
        ),
        (Some(c), false) if con_cuenta => (
            match &c.nombre {
                Some(n) => format!("{n} · {}", c.email),
                None => c.email.clone(),
            },
            t.t("ajustes2-ayuda-cuenta-salir"),
            Control::Boton(t.t("ajustes2-cuenta-salir")),
        ),
        // **Entrar es opcional** (Android 0.278): «Iniciar sesión» abre la
        // ventana de entrar de siempre (Google o el codigo por correo).
        _ => (
            t.t("ajustes2-cuenta-sin-entrar"),
            if pindesk_cuenta::cuenta_obligatoria() {
                t.t("cuenta-bienvenida-texto")
            } else {
                t.t("cta-opcional-texto")
            },
            if pindesk_cuenta::configurado() {
                Control::Boton(t.t("cta-iniciar-sesion"))
            } else {
                Control::Nada
            },
        ),
    };
    v.push((QUIEN, fila(quien.0, quien.1, quien.2)));
    // Lo que paso la ultima vez que se hablo con el servidor.
    let aviso = match &f.aviso {
        Some(Aviso::SesionCaducada) => Some(t.t("ajustes2-cuenta-sesion-caducada")),
        Some(Aviso::SinRed) => Some(t.t("ajustes2-cuenta-sin-red")),
        Some(Aviso::Bloqueada) => Some(t.t("cuenta-bloqueada")),
        Some(Aviso::Fallo(e)) => Some(texto_del_fallo(t, e)),
        Some(Aviso::ServidorNoDisponible) => Some(t.t("srv-no-disponible")),
        None => None,
    };
    if con_cuenta || aviso.is_some() {
        let (rotulo_plan, mut ayuda_plan) = plan(&f, t);
        if f.actualizando {
            ayuda_plan = format!("{ayuda_plan} · {}", t.t("pro-comprobando"));
        } else if let Some(a) = aviso {
            ayuda_plan = format!("{ayuda_plan} · ⚠️ {a}");
        }
        v.push((
            PLAN,
            fila(
                format!("{} · {rotulo_plan}", t.t("ajustes2-cuenta-plan")),
                ayuda_plan,
                if con_cuenta {
                    Control::Boton(t.t("ajustes2-cuenta-actualizar"))
                } else {
                    Control::Nada
                },
            ),
        ));
    }
    if let Some(c) = f.cupo {
        let mut a = FluentArgs::new();
        a.set("quedan", c.quedan);
        a.set("total", c.total);
        v.push((
            CUPO,
            fila(
                format!(
                    "{} · {}",
                    t.t("ajustes2-cuenta-cupo"),
                    t.t_args("ajustes2-cuenta-cupo-quedan", &a)
                ),
                t.t("ajustes2-ayuda-cuenta-cupo"),
                Control::Nada,
            ),
        ));
    }
    if pindesk_cuenta::pagina_pro().is_some() && !pindesk_cuenta::todo_abierto() {
        v.push((
            COMO_TENER,
            fila(
                t.t("pro-como-tener"),
                t.t("ajustes2-ayuda-cuenta-como-tener"),
                Control::Boton(t.t("ajustes2-cuenta-abrir")),
            ),
        ));
    }
    if con_cuenta && !f.entrando {
        v.push((
            BORRAR,
            fila(
                t.t("cuenta-borrar-boton"),
                t.t("cuenta-borrar-ayuda"),
                Control::Boton(t.t("cuenta-borrar-boton")),
            ),
        ));
    }
    v.push((
        POLITICA,
        fila(
            t.t("ajustes2-priv-politica"),
            t.t("ajustes2-ayuda-priv-politica"),
            Control::Boton(t.t("ajustes2-cuenta-abrir")),
        ),
    ));
    // Que incluye Pro: lo que el catalogo tiene como Pro ahora.
    if !f.de_pro.is_empty() {
        v.push((u8::MAX, Fila::grupo(t.t("ajustes2-g-pro"))));
        for (i, (id, _)) in f
            .de_pro
            .iter()
            .enumerate()
            .take(usize::from(u8::MAX - DE_PRO))
        {
            v.push((
                DE_PRO + i as u8,
                fila(
                    format!("✓ {}", crate::hoja_pro::nombre_de(id, t)),
                    pindesk_cuenta::aviso_de(id).unwrap_or_default(),
                    Control::Nada,
                ),
            ));
        }
    }
    if let Some(fv) = version(t) {
        v.push((u8::MAX, Fila::grupo(t.t("ajustes2-g-version"))));
        v.push((VERSION, fv));
    }
    v
}

/// **Lo que hace el boton de la fila `n`.** Vuelve en seguida: lo que habla
/// con el servidor va en su hilo y despierta la ventana al acabar.
pub(crate) fn pulsar(n: u8, despertar: Arc<dyn Fn() + Send + Sync>) {
    match n {
        QUIEN => {
            let f = pindesk_cuenta::ficha();
            if f.entrando {
                pindesk_cuenta::cancelar_entrar();
            } else if pindesk_cuenta::con_cuenta() {
                pindesk_cuenta::salir();
                // Con la cuenta obligatoria, la ventana de entrar otra vez.
                crate::hoja_pro::pedir_cuenta();
            } else {
                crate::hoja_pro::iniciar_sesion();
            }
            despertar();
            // El chat cambia la cuenta de su barra por «Iniciar sesión».
            crate::ventana_chat::avisar_de_la_sincronizacion();
        }
        PLAN => pindesk_cuenta::actualizar(despertar),
        COMO_TENER => crate::hoja_pro::abrir_pagina_pro(),
        CORREO => crate::hoja_pro::iniciar_sesion(),
        BORRAR => borrar_cuenta(despertar),
        POLITICA => {
            if let Err(e) = crate::privacidad::abrir_politica() {
                tracing::warn!(?e, "no se pudo abrir la politica de privacidad");
            }
        }
        VERSION => pindesk_cuenta::actualizacion::bajar_e_instalar(
            despertar,
            // Salir como «Salir» de la bandeja: guarda lo suyo y se cierra;
            // el `.cmd` que instala espera a que acabe.
            Arc::new(|| {
                pindesk_shell::mensajero::pedir_ventana_principal(
                    pindesk_store::comandos::Comando::Salir.id(),
                );
            }),
        ),
        _ => {}
    }
}

/// **Por que no salio, dicho claro** (Android `FalloDeGoogle`): lo de
/// entrar con Google con su explicacion y su codigo; lo demas, como siempre.
pub(crate) fn texto_del_fallo(t: &Catalogo, motivo: &str) -> String {
    use pindesk_cuenta::fallo_de_google as g;
    match g::clave(g::clasificar(motivo)) {
        // Siempre con el codigo del diagnostico (Android 0.254: la clase,
        // el motivo y la version), para que nos lo puedan leer.
        Some(clave) => {
            let mut a = FluentArgs::new();
            a.set("codigo", g::diagnostico(motivo, env!("CARGO_PKG_VERSION")));
            format!("{}\n{}", t.t(clave), t.t_args("cuenta-google-codigo", &a))
        }
        None => {
            let mut a = FluentArgs::new();
            a.set("motivo", motivo.to_string());
            t.t_args("cuenta-fallo", &a)
        }
    }
}

/// **«Borrar mi cuenta»** (Android `CuentaActivity.DialogoDeBorrar`): que se
/// borra en el servidor y que se queda en el PC, y la palabra que hay que
/// escribir para confirmarlo (no se hace con un clic sin querer). En su
/// hilo: los cuadros esperan sin parar la ventana de Ajustes.
fn borrar_cuenta(despertar: Arc<dyn Fn() + Send + Sync>) {
    let lanzado = std::thread::Builder::new()
        .name("cuenta-borrar-preguntar".into())
        .spawn(move || {
            let t = Catalogo::nuevo(crate::salida::idioma_actual());
            let titulo = t.t("cuenta-borrar-titulo");
            let texto = format!(
                "{}\n\n{}",
                t.t("cuenta-borrar-servidor"),
                t.t("cuenta-borrar-equipo")
            );
            if !pindesk_shell::dialogo::confirmar_al_frente(&titulo, &texto) {
                return;
            }
            let palabra = t.t("cuenta-borrar-palabra");
            let mut a = FluentArgs::new();
            a.set("palabra", palabra.clone());
            let caja = pindesk_shell::caja_de_texto::abrir(pindesk_shell::caja_de_texto::Pedido {
                titulo: t.t_args("cuenta-borrar-escribe", &a),
                texto: String::new(),
                guardar: t.t("cuenta-borrar-confirmar"),
                cancelar: t.t("cuenta-borrar-cancelar"),
            });
            let Ok(Some(escrito)) = caja.recv() else {
                return;
            };
            if !pindesk_cuenta::borrar::confirma(&escrito, &palabra) {
                pindesk_shell::dialogo::avisar_al_frente(
                    &titulo,
                    &t.t("cuenta-borrar-no-coincide"),
                );
                return;
            }
            pindesk_cuenta::borrar_cuenta(move |r| {
                use pindesk_cuenta::borrar::Resultado;
                let t = Catalogo::nuevo(crate::salida::idioma_actual());
                let aviso = match r {
                    Resultado::Borrada => t.t("cuenta-borrar-hecho"),
                    Resultado::SinConexion => t.t("cuenta-borrar-sin-conexion"),
                    Resultado::Error => {
                        let mut a = FluentArgs::new();
                        a.set(
                            "pagina",
                            pindesk_cuenta::pagina_de_borrar().unwrap_or_default(),
                        );
                        t.t_args("cuenta-borrar-error", &a)
                    }
                };
                despertar();
                pindesk_shell::dialogo::avisar_al_frente(&t.t("cuenta-borrar-titulo"), &aviso);
                // Como al salir: con la cuenta obligatoria, la ventana de
                // entrar otra vez.
                if r == Resultado::Borrada {
                    crate::hoja_pro::pedir_cuenta();
                }
            });
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "cuenta: no se pudo preguntar si borrar la cuenta");
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_fecha_es_la_del_calendario() {
        assert_eq!(fecha(0), "1970-01-01");
        assert_eq!(fecha(951_782_400_000), "2000-02-29");
        assert_eq!(fecha(1_794_009_600_000), "2026-11-07");
        assert_eq!(fecha(-86_400_000), "1969-12-31");
    }

    #[test]
    fn la_version_dice_la_edicion() {
        let v = version_y_edicion();
        assert!(
            v.starts_with(&format!("PinDesk {} · ", env!("CARGO_PKG_VERSION"))),
            "{v}"
        );
        // La de esta compilacion, y solo una de las dos.
        let ed = pindesk_cuenta::edicion().texto();
        assert!(v.ends_with(ed), "{v}");
        assert!(v.ends_with("completa") != v.ends_with("restringida"), "{v}");
        // Y la fila sale siempre, se actualice sola o no.
        let t = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        assert_eq!(version(&t).map(|f| f.etiqueta.contains(ed)), Some(true));
    }
}
