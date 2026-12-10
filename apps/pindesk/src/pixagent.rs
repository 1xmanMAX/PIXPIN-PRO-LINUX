//! **«Enviar a PixAgent»** (8-nov-2026, docs/integraciones.md): lo que se
//! le pide desde PinDesk (un mensaje del chat, una captura, la bandeja) va
//! al PixAgent abierto en este equipo, y lo que hace vuelve **al chat**
//! como adjuntos de un mensaje y, si se quiere, **fijado en pantalla**.
//!
//! El protocolo es el suyo de verdad (su HTTP y su WebSocket), en
//! `pindesk_pixagent`; aqui, las ventanas:
//!
//! 1. Si no contesta, se dice si falta abrirlo (`iniciar.bat`) o instalarlo,
//!    con su pagina a un clic.
//! 2. Una caja pregunta que hacer (con el texto del mensaje de partida).
//! 3. Se suben los adjuntos y va la tarea; un aviso de Windows dice que
//!    esta trabajando.
//! 4. **Cada permiso que pide** (la shell siempre, salvo en su modo `full`;
//!    con `ask` tambien Python y PixPin) sale en un cuadro por encima de
//!    todo con lo que haria y **«No» por defecto**. Nada se aprueba solo.
//!    Sus preguntas, en la caja de escribir.
//! 5. Al acabar se baja lo que creo a `<raiz>\cache\pixagent\<sesion>\`, y
//!    un pedido `chat` lo mete en el chat de donde salio (o en «Mensajes
//!    guardados»), que lo copia a su `archivos/`. Lo que el agente pidio
//!    fijar (su herramienta `pixpin`) se fija aqui; lo demas, solo con
//!    «Fijar en pantalla lo que vuelve» encendido.
//!
//! Todo en su hilo: el chat y la captura siguen a lo suyo.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use fluent_bundle::FluentArgs;
use pindesk_pixagent::cliente::{self, Cliente, Oyente};
use pindesk_pixagent::config::{self, Permisos};
use pindesk_pixagent::protocolo::{self, Permiso, Pregunta};
use pindesk_shell::caja_de_texto;
use pindesk_store::{Catalogo, Idioma};
use serde_json::json;

/// Lo que se le manda.
#[derive(Debug, Clone)]
pub enum Adjunto {
    /// Un fichero del disco (el de un mensaje del chat).
    Fichero(PathBuf),
    /// Una imagen ya en PNG (una captura).
    Png { nombre: String, datos: Vec<u8> },
}

/// Un encargo para PixAgent.
#[derive(Debug, Clone)]
pub struct Encargo {
    pub idioma: Idioma,
    /// Donde estan los datos de PinDesk.
    pub raiz: PathBuf,
    /// El chat al que vuelve lo hecho; `None`, «Mensajes guardados».
    pub proyecto: Option<String>,
    pub adjuntos: Vec<Adjunto>,
    /// Con lo que empieza la caja de la tarea (el texto del mensaje).
    pub texto: String,
}

/// El tope de un adjunto (PixAgent reduce las fotos; un PDF enorme no
/// tiene sentido mandarlo por aqui).
const TOPE_ADJUNTO: u64 = 200 * 1024 * 1024;

/// Si hay un encargo en marcha: uno a la vez (cada uno saca sus cuadros).
static EN_MARCHA: Mutex<bool> = Mutex::new(false);

/// **Manda el encargo**, en su hilo. Si ya hay otro, lo dice y no hace nada.
pub fn enviar(e: Encargo) {
    let lanzado = std::thread::Builder::new()
        .name("pixagent".into())
        .spawn(move || {
            {
                let mut g = EN_MARCHA.lock().unwrap_or_else(|x| x.into_inner());
                if *g {
                    let t = Catalogo::nuevo(e.idioma);
                    pindesk_shell::dialogo::avisar_al_frente(
                        &t.t("pixagent-titulo"),
                        &t.t("pixagent-ya-trabajando"),
                    );
                    return;
                }
                *g = true;
            }
            correr(e);
            *EN_MARCHA.lock().unwrap_or_else(|x| x.into_inner()) = false;
        });
    if let Err(err) = lanzado {
        tracing::warn!(?err, "pixagent: no se pudo lanzar su hilo");
    }
}

fn con(t: &Catalogo, clave: &str, pares: &[(&str, String)]) -> String {
    let mut a = FluentArgs::new();
    for (k, v) in pares {
        a.set(*k, v.clone());
    }
    t.t_args(clave, &a)
}

/// Lo que PixAgent tiene en el disco, con las variables de este proceso.
fn en_el_disco() -> config::EnElDisco {
    config::en_el_disco(&|k| std::env::var(k).ok())
}

/// Lo que dice un modo de permisos, para el cuadro y para Ajustes.
pub fn rotulo_permisos(t: &Catalogo, p: &Permisos) -> String {
    match p {
        Permisos::Auto => t.t("pixagent-permisos-auto"),
        Permisos::Preguntar => t.t("pixagent-permisos-ask"),
        Permisos::Total => t.t("pixagent-permisos-full"),
        Permisos::Otro(x) => x.clone(),
    }
}

/// No contesta: se dice por que y se ofrece su pagina.
fn no_contesta(t: &Catalogo, d: &config::EnElDisco, fallo: &pindesk_pixagent::http::Fallo) {
    let puerto = d.config.puerto.to_string();
    let texto = match fallo {
        // Contesto, pero mal (un 401 sin token, otro programa en el puerto).
        pindesk_pixagent::http::Fallo::Respuesta(m) => {
            con(t, "pixagent-no-se-entiende", &[("motivo", m.clone())])
        }
        pindesk_pixagent::http::Fallo::Red(_) if d.instalado => {
            con(t, "pixagent-no-abierto", &[("puerto", puerto)])
        }
        pindesk_pixagent::http::Fallo::Red(_) => t.t("pixagent-no-instalado"),
    };
    tracing::info!(%fallo, instalado = d.instalado, "pixagent: no contesta");
    if pindesk_shell::dialogo::preguntar_al_frente(&t.t("pixagent-titulo"), &texto) {
        crate::integraciones::abrir_pagina(pindesk_pixagent::README);
    }
}

/// La persona, que decide lo que el agente pide.
struct Persona<'a> {
    t: &'a Catalogo,
    permisos: Permisos,
}

impl Oyente for Persona<'_> {
    fn permiso(&mut self, p: &Permiso) -> bool {
        let resumen: String = p.resumen.chars().take(1500).collect();
        let texto = format!(
            "{}\n\n{resumen}\n\n{}",
            con(
                self.t,
                "pixagent-permiso",
                &[
                    ("herramienta", p.herramienta.clone()),
                    ("modo", rotulo_permisos(self.t, &self.permisos)),
                ],
            ),
            self.t.t("pixagent-permiso-pregunta")
        );
        let ok = pindesk_shell::dialogo::confirmar_al_frente(
            &self.t.t("pixagent-permiso-titulo"),
            &texto,
        );
        tracing::info!(herramienta = %p.herramienta, ok, "pixagent: permiso contestado");
        ok
    }

    fn pregunta(&mut self, q: &Pregunta) -> Option<String> {
        let partida = protocolo::caja_de_pregunta(q);
        let rx = caja_de_texto::abrir(caja_de_texto::Pedido {
            titulo: self.t.t("pixagent-pregunta-titulo"),
            texto: caja_de_texto::a_windows(&partida),
            guardar: self.t.t("pixagent-contestar"),
            cancelar: self.t.t("pixagent-cancelar"),
        });
        let escrito = rx.recv().ok().flatten()?;
        protocolo::respuesta_de_la_caja(q, &partida, &caja_de_texto::de_windows(&escrito))
    }
}

/// Un aviso de Windows (sin el, nada: lo importante queda en el chat).
fn avisar(titulo: String, texto: String, proyecto: Option<&str>) {
    let toast = pindesk_shell::notificacion::Toast {
        titulo,
        texto,
        al_pulsar: Some(json!({"pindesk": 1, "accion": "ventana_principal", "proyecto": proyecto})),
        ..Default::default()
    };
    pindesk_shell::notificacion::mostrar_o(toast, |_| {});
}

fn leer_adjuntos(t: &Catalogo, adjuntos: &[Adjunto]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut v = Vec::new();
    for a in adjuntos {
        match a {
            Adjunto::Png { nombre, datos } => v.push((nombre.clone(), datos.clone())),
            Adjunto::Fichero(ruta) => {
                let nombre = ruta
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "archivo".into());
                let grande = std::fs::metadata(ruta).map(|m| m.len() > TOPE_ADJUNTO);
                if matches!(grande, Ok(true)) {
                    return Err(con(t, "pixagent-adjunto-grande", &[("nombre", nombre)]));
                }
                let datos = std::fs::read(ruta).map_err(|e| {
                    con(
                        t,
                        "pixagent-adjunto-no-se-lee",
                        &[("nombre", nombre.clone()), ("motivo", e.to_string())],
                    )
                })?;
                v.push((nombre, datos));
            }
        }
    }
    Ok(v)
}

fn correr(e: Encargo) {
    let t = Catalogo::nuevo(e.idioma);
    let d = en_el_disco();
    let c = Cliente::de_config(&d.config);
    let estado = match c.estado() {
        Ok(s) => s,
        Err(f) => return no_contesta(&t, &d, &f),
    };
    recordar(Estado::Abierto {
        version: estado.version.clone(),
        permisos: estado.permisos.clone(),
    });
    // Que hacer: la caja, con el texto de partida.
    let titulo = if e.adjuntos.is_empty() {
        t.t("pixagent-caja-titulo")
    } else {
        con(
            &t,
            "pixagent-caja-titulo-con",
            &[("n", e.adjuntos.len().to_string())],
        )
    };
    let rx = caja_de_texto::abrir(caja_de_texto::Pedido {
        titulo,
        texto: caja_de_texto::a_windows(&e.texto),
        guardar: t.t("pixagent-enviar"),
        cancelar: t.t("pixagent-cancelar"),
    });
    let Ok(Some(tarea)) = rx.recv() else { return };
    let tarea = caja_de_texto::de_windows(&tarea).trim().to_string();
    if tarea.is_empty() {
        return;
    }
    let falla = |m: String| {
        tracing::warn!(%m, "pixagent: la tarea no salio");
        pindesk_shell::dialogo::avisar_al_frente(&t.t("pixagent-titulo"), &m);
    };
    let ficheros = match leer_adjuntos(&t, &e.adjuntos) {
        Ok(f) => f,
        Err(m) => return falla(m),
    };
    let subidos = match c.subir(&ficheros) {
        Ok(s) => s,
        Err(f) => return falla(con(&t, "pixagent-fallo", &[("motivo", f.to_string())])),
    };
    let corta: String = tarea.chars().take(80).collect();
    avisar(
        t.t("pixagent-titulo"),
        con(&t, "pixagent-trabajando", &[("tarea", corta.clone())]),
        e.proyecto.as_deref(),
    );
    let mut persona = Persona {
        t: &t,
        permisos: estado.permisos.clone(),
    };
    tracing::info!(adjuntos = subidos.len(), "pixagent: tarea enviada");
    let r = match c.tarea(&tarea, &subidos, &mut persona) {
        Ok(r) => r,
        Err(f) => return falla(con(&t, "pixagent-fallo", &[("motivo", f.to_string())])),
    };
    traer(&t, &e, &c, &tarea, &corta, r);
}

fn es_imagen(p: &Path) -> bool {
    p.extension().and_then(|x| x.to_str()).is_some_and(|x| {
        matches!(
            x.to_ascii_lowercase().as_str(),
            "png" | "jpg" | "jpeg" | "bmp" | "gif" | "webp"
        )
    })
}

/// Un nombre que aun no esta en `carpeta`.
fn libre(carpeta: &Path, nombre: &str) -> PathBuf {
    let p = carpeta.join(nombre);
    if !p.exists() {
        return p;
    }
    let base = Path::new(nombre);
    let raiz = base
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("resultado");
    let ext = base.extension().and_then(|s| s.to_str());
    (2..1000)
        .map(|i| match ext {
            Some(x) => carpeta.join(format!("{raiz} ({i}).{x}")),
            None => carpeta.join(format!("{raiz} ({i})")),
        })
        .find(|p| !p.exists())
        .unwrap_or(p)
}

/// **Lo hecho, al chat** (y a la pantalla).
fn traer(t: &Catalogo, e: &Encargo, c: &Cliente, tarea: &str, corta: &str, r: cliente::Resultado) {
    let sesion: String = r
        .sesion
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    let carpeta = e
        .raiz
        .join("cache")
        .join("pixagent")
        .join(if sesion.is_empty() {
            "sin-sesion".into()
        } else {
            sesion
        });
    if let Err(err) = std::fs::create_dir_all(&carpeta) {
        tracing::warn!(?err, "pixagent: no se pudo crear su carpeta de paso");
    }
    let mut locales: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut no_bajados = Vec::new();
    for rel in &r.archivos {
        let destino = libre(&carpeta, &protocolo::nombre_local(rel));
        match c.bajar(rel).and_then(|datos| {
            std::fs::write(&destino, datos)
                .map_err(|e| pindesk_pixagent::http::Fallo::Red(e.to_string()))
        }) {
            Ok(()) => {
                locales.insert(rel.clone(), destino);
            }
            Err(f) => {
                tracing::warn!(%f, rel, "pixagent: no se pudo bajar un resultado");
                no_bajados.push(rel.clone());
            }
        }
    }
    let (imagenes, archivos): (Vec<&PathBuf>, Vec<&PathBuf>) = r
        .archivos
        .iter()
        .filter_map(|a| locales.get(a))
        .partition(|p| es_imagen(p));
    // El mensaje: lo pedido, lo que contesto y lo que salio mal.
    let respuesta: String = r.texto.chars().take(20_000).collect();
    let mut texto = con(t, "pixagent-resultado", &[("tarea", corta.to_string())]);
    if !respuesta.trim().is_empty() {
        texto.push_str("\n\n");
        texto.push_str(respuesta.trim());
    }
    for f in r.fallos.iter().take(5) {
        texto.push_str(&format!("\n⚠️ {}", f.chars().take(500).collect::<String>()));
    }
    for n in &no_bajados {
        texto.push_str(&format!(
            "\n⚠️ {}",
            con(t, "pixagent-no-bajado", &[("ruta", n.clone())])
        ));
    }
    if r.cancelada {
        texto.push_str(&format!("\n{}", t.t("pixagent-cancelada")));
    }
    let pedido = json!({
        "pindesk": 1,
        "accion": "chat",
        "texto": texto,
        "proyecto": e.proyecto,
        "imagenes": imagenes.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(),
        "archivos": archivos.iter().map(|p| p.to_string_lossy()).collect::<Vec<_>>(),
    });
    let respuesta = pindesk_shell::mensajero::enviar_pedido(&pedido.to_string());
    if respuesta != pindesk_shell::mensajero::respuesta::ACEPTADO {
        tracing::warn!(respuesta, "pixagent: el chat no acepto el resultado");
    }
    // A la pantalla: lo que pidio fijar, y todo lo que vuelve si se quiere.
    let mut fijar: Vec<PathBuf> = r
        .a_fijar
        .iter()
        .filter_map(|a| locales.get(a).cloned())
        .collect();
    if crate::integraciones::ajustes().pixagent_fijar {
        for p in imagenes.iter().chain(archivos.iter()) {
            if !fijar.contains(p) {
                fijar.push((*p).clone());
            }
        }
    }
    if !fijar.is_empty() && !pindesk_shell::mensajero::enviar_ficheros(&fijar) {
        tracing::warn!("pixagent: nadie escucha para fijar lo que volvio");
    }
    let n = locales.len().to_string();
    let titulo = if r.fallos.is_empty() && no_bajados.is_empty() {
        t.t("pixagent-hecho")
    } else {
        t.t("pixagent-hecho-a-medias")
    };
    avisar(
        titulo,
        con(
            t,
            "pixagent-hecho-texto",
            &[("tarea", tarea.chars().take(80).collect()), ("n", n)],
        ),
        e.proyecto.as_deref(),
    );
}

// ------------------------------------------------------------ como esta

/// Como esta PixAgent en este equipo (para Ajustes → Integraciones).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Estado {
    /// Contesta, con su version y su modo de permisos.
    Abierto {
        version: String,
        permisos: Permisos,
    },
    /// Esta en el disco pero no contesta.
    Instalado,
    NoEsta,
}

/// Lo ultimo mirado y cuando; se vuelve a mirar en su hilo cada 5 s como
/// mucho mientras alguien lo pida (la ventana de Ajustes, en su bucle).
static MIRADO: Mutex<Option<(Instant, Estado)>> = Mutex::new(None);
static MIRANDO: Mutex<bool> = Mutex::new(false);
/// Sube cada vez que cambia lo mirado (la ventana de Ajustes repinta).
static NOVEDADES: AtomicU64 = AtomicU64::new(0);

fn recordar(e: Estado) {
    let mut g = MIRADO.lock().unwrap_or_else(|x| x.into_inner());
    if g.as_ref().is_none_or(|(_, antes)| *antes != e) {
        NOVEDADES.fetch_add(1, Ordering::SeqCst);
    }
    *g = Some((Instant::now(), e));
}

fn mirar_ahora() -> Estado {
    let d = en_el_disco();
    match Cliente::de_config(&d.config).estado() {
        Ok(s) => Estado::Abierto {
            version: s.version,
            permisos: s.permisos,
        },
        Err(_) if d.instalado => Estado::Instalado,
        Err(_) => Estado::NoEsta,
    }
}

/// **Lo ultimo que se miro** (`None` si aun nada), sin esperar.
pub fn visto() -> Option<Estado> {
    MIRADO
        .lock()
        .unwrap_or_else(|x| x.into_inner())
        .as_ref()
        .map(|(_, e)| e.clone())
}

/// Cuantas veces cambio lo mirado.
pub fn novedades() -> u64 {
    NOVEDADES.load(Ordering::SeqCst)
}

/// **Lo mira otra vez de fondo** si lo visto tiene mas de 5 s;
/// `despertar` avisa si cambio.
pub fn mirar_de_fondo(despertar: impl Fn() + Send + 'static) {
    let viejo = MIRADO
        .lock()
        .unwrap_or_else(|x| x.into_inner())
        .as_ref()
        .is_none_or(|(c, _)| c.elapsed() > Duration::from_secs(5));
    if !viejo || cfg!(test) {
        return;
    }
    let mut m = MIRANDO.lock().unwrap_or_else(|x| x.into_inner());
    if *m {
        return;
    }
    *m = true;
    let lanzado = std::thread::Builder::new()
        .name("pixagent-estado".into())
        .spawn(move || {
            let antes = novedades();
            recordar(mirar_ahora());
            *MIRANDO.lock().unwrap_or_else(|x| x.into_inner()) = false;
            if novedades() != antes {
                despertar();
            }
        });
    if lanzado.is_err() {
        *m = false;
    }
}

/// Lo que se ensena de un estado.
pub fn rotulo(t: &Catalogo, e: Option<&Estado>) -> String {
    match e {
        None => t.t("integraciones-mirando"),
        Some(Estado::Abierto { version, permisos }) => con(
            t,
            "integraciones-pixagent-abierto",
            &[
                ("version", version.clone()),
                ("modo", rotulo_permisos(t, permisos)),
            ],
        ),
        Some(Estado::Instalado) => t.t("integraciones-pixagent-instalado"),
        Some(Estado::NoEsta) => t.t("integraciones-no-encontrada"),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_nombres_que_no_pisan() {
        let d = std::env::temp_dir().join(format!("pindesk-pixagent-libre-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(libre(&d, "plano.png"), d.join("plano.png"));
        std::fs::write(d.join("plano.png"), b"x").unwrap();
        assert_eq!(libre(&d, "plano.png"), d.join("plano (2).png"));
        std::fs::write(d.join("LEEME"), b"x").unwrap();
        assert_eq!(libre(&d, "LEEME"), d.join("LEEME (2)"));
        let _ = std::fs::remove_dir_all(&d);
        assert!(es_imagen(Path::new("a.JPG")));
        assert!(!es_imagen(Path::new("a.pdf")));
    }

    #[test]
    fn cada_estado_tiene_su_rotulo() {
        let t = Catalogo::nuevo(Idioma::Espanol);
        for e in [
            None,
            Some(Estado::Abierto {
                version: "0.1.0".into(),
                permisos: Permisos::Auto,
            }),
            Some(Estado::Instalado),
            Some(Estado::NoEsta),
        ] {
            let r = rotulo(&t, e.as_ref());
            assert!(!r.is_empty() && !r.contains("integraciones-"), "{r}");
        }
        assert!(
            rotulo(
                &t,
                Some(&Estado::Abierto {
                    version: "0.1.0".into(),
                    permisos: Permisos::Preguntar
                })
            )
            .contains("0.1.0")
        );
    }
}
