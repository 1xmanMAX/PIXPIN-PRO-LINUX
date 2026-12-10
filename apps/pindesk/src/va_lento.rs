//! **Rendimiento a eleccion y el aviso «va lento»** (Android v0.200,
//! `Rendimiento.kt`, `DetectorDeLentitud` y el aviso «Notamos que va lento.
//! ¿Optimizamos?»).
//!
//! - [`fijar_equipo`]: lo que `main` decidio del equipo (la gama por la
//!   generacion de su procesador y su grafica, `pindesk_nivel::gama`, y sus
//!   razones), para que Ajustes → General → Rendimiento lo ensene.
//! - [`aplicar`]: lo elegido en esos ajustes (cada optimizacion automatica,
//!   activada o desactivada) a `pindesk_ui::ahorro`, al momento.
//! - [`Vigia`]: lo lleva cada ventana que pinta (el chat, el lector de PDF):
//!   le da lo que costo cada fotograma y, cuando lleva unos segundos a saltos
//!   y no se esta usando, pregunta (si las reglas lo dejan: una vez por
//!   ventana, nunca a mitad de un gesto, dias de espera tras «No») si abrir
//!   Ajustes → General → Rendimiento, donde estan por su nombre y el boton
//!   «Recomendado para este equipo».
//!
//! Lo que recuerda el aviso (cuando se aviso, cuantas veces se dijo que no,
//! lo lento que iba cada sitio) no son ajustes: va en `rendimiento.json` de
//! la carpeta de datos.

use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use pindesk_nivel::{Decision, Hechos, Razon};
use pindesk_sistema::ritmo::DetectorDeLentitud;
use pindesk_store::Catalogo;
use pindesk_store::ajustes::{Eleccion, Optimizaciones};
use pindesk_ui::ahorro::{self, Ahorro};
use pindesk_ui::rendimiento::{self as rend, Gama, Historial, Momento, Visor};

/// Lo decidido del equipo al arrancar.
#[derive(Debug, Clone)]
pub struct Equipo {
    pub gama: Gama,
    pub razones: Vec<Razon>,
    pub procesador: String,
    pub grafica: String,
}

static EQUIPO: Mutex<Option<Equipo>> = Mutex::new(None);
static AVISAR: AtomicBool = AtomicBool::new(true);
/// Un aviso a la vista: no dos a la vez.
static PREGUNTANDO: AtomicBool = AtomicBool::new(false);

/// Lo fija `main` con los hechos y el nivel decidido.
pub fn fijar_equipo(hechos: &Hechos, decision: &Decision) {
    let (procesador, grafica) = pindesk_shell::hechos::nombres();
    let gama = match pindesk_nivel::gama::gama(hechos, decision.nivel) {
        pindesk_nivel::Gama::Alta => Gama::Alta,
        pindesk_nivel::Gama::Media => Gama::Media,
        pindesk_nivel::Gama::Baja => Gama::Baja,
    };
    rend::fijar_gama(gama);
    // Quien pinta los PDF (Android `44f5afd6`) pregunta aqui, en cada hoja.
    pindesk_pdf::rapido::dibujo::fijar_politica(politica_pdf);
    *EQUIPO.lock().unwrap_or_else(|e| e.into_inner()) = Some(Equipo {
        gama,
        razones: decision.razones.clone(),
        procesador,
        grafica,
    });
}

/// Lo decidido del equipo (sin fijar, las pruebas: media y sin nombres).
pub fn equipo() -> Equipo {
    EQUIPO
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or(Equipo {
            gama: Gama::Media,
            razones: Vec::new(),
            procesador: String::new(),
            grafica: String::new(),
        })
}

/// **Lo elegido, a `pindesk_ui::ahorro`**: las activadas y las desactivadas
/// (las automaticas, a lo suyo) y si se avisa.
pub fn aplicar(o: &Optimizaciones, avisar: bool) {
    let (si, no) = banderas(o);
    ahorro::fijar_elecciones(si, no);
    AVISAR.store(avisar, Ordering::SeqCst);
}

/// **«PDF: dibujo ligero»** para `pindesk_pdf` (Android `PdfDibujo.ligero`
/// y `nitidoElegido`): puesto (a mano, o en automatico en la gama baja), con
/// Windows; desactivada a mano, ninguna hoja pasa a ligera por pesada.
pub fn politica_pdf() -> pindesk_pdf::rapido::dibujo::Politica {
    use pindesk_pdf::rapido::dibujo::{Gama as GamaPdf, Politica};
    Politica {
        ligero: ahorro::ahorra(Ahorro::PDF_LIGERO),
        nitido_elegido: ahorro::eleccion(Ahorro::PDF_LIGERO) == Some(false),
        gama: match rend::gama() {
            Gama::Alta => GamaPdf::Alta,
            Gama::Media => GamaPdf::Media,
            Gama::Baja => GamaPdf::Baja,
        },
    }
}

/// Las activadas y las desactivadas de `o`, como banderas.
pub fn banderas(o: &Optimizaciones) -> (Ahorro, Ahorro) {
    let (mut si, mut no) = (Ahorro::NADA, Ahorro::NADA);
    for x in rend::OPTIMIZACIONES {
        match o.de(x.id) {
            Eleccion::Si => si = si.con(x.bandera),
            Eleccion::No => no = no.con(x.bandera),
            Eleccion::Auto => {}
        }
    }
    (si, no)
}

/// **«Recomendado para este equipo»**: lo recomendado, activado; lo demas,
/// automatico (no se guarda nada que apague: si manana el equipo cambia, lo
/// automatico lo sigue).
pub fn recomendado(lentitudes: &[(Visor, f32)]) -> Optimizaciones {
    let r = rend::recomendadas(equipo().gama, ahorro::automatico(), lentitudes);
    let mut o = Optimizaciones::default();
    for x in rend::OPTIMIZACIONES {
        if r.contiene(x.bandera) {
            o.poner(x.id, Eleccion::Si);
        }
    }
    o
}

/// El texto de la razon de un nivel Ligero (para Ajustes).
pub fn texto_de_razon(r: Razon, t: &Catalogo) -> String {
    t.t(match r {
        Razon::PocaRam => "rend-razon-ram",
        Razon::PocosNucleos => "rend-razon-nucleos",
        Razon::GpuPorSoftware => "rend-razon-software",
        Razon::NivelCaracteristicaBajo => "rend-razon-d3d",
        Razon::GraficosIntegradosConPocaRam => "rend-razon-integrada",
        Razon::ProcesadorViejo => "rend-razon-procesador",
        Razon::GraficaFloja => "rend-razon-grafica",
        Razon::ForzadoPorAjuste => "rend-razon-forzado",
    })
}

// ---------------------------------------------------------------------------
// Lo que recuerda el aviso

/// Lo guardado en `rendimiento.json`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Recuerdo {
    pub ultimo_aviso: i64,
    pub historial: Vec<(Visor, Historial)>,
    /// La peor lentitud notada en cada sitio (para lo recomendado).
    pub lentitudes: Vec<(Visor, f32)>,
}

impl Recuerdo {
    fn historial(&self, v: Visor) -> Historial {
        self.historial
            .iter()
            .find(|x| x.0 == v)
            .map(|x| x.1)
            .unwrap_or_default()
    }

    fn poner_historial(&mut self, v: Visor, h: Historial) {
        self.historial.retain(|x| x.0 != v);
        self.historial.push((v, h));
    }

    fn apuntar_lentitud(&mut self, v: Visor, g: f32) {
        match self.lentitudes.iter_mut().find(|x| x.0 == v) {
            Some(x) => x.1 = x.1.max(g),
            None => self.lentitudes.push((v, g)),
        }
    }

    /// A JSON.
    pub fn a_texto(&self) -> String {
        let mut h = serde_json::Map::new();
        for (v, x) in &self.historial {
            h.insert(
                v.clave().into(),
                serde_json::json!({ "no_antes_de": x.no_antes_de, "descartes": x.descartes }),
            );
        }
        let mut l = serde_json::Map::new();
        for (v, g) in &self.lentitudes {
            l.insert(v.clave().into(), serde_json::json!(g));
        }
        serde_json::json!({ "ultimo_aviso": self.ultimo_aviso, "historial": h, "lentitud": l })
            .to_string()
    }

    /// De JSON (lo que no se entienda, de cero).
    pub fn de_texto(s: &str) -> Recuerdo {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(s) else {
            return Recuerdo::default();
        };
        let mut r = Recuerdo {
            ultimo_aviso: v["ultimo_aviso"].as_i64().unwrap_or(0),
            ..Recuerdo::default()
        };
        for visor in Visor::TODOS {
            let h = &v["historial"][visor.clave()];
            if h.is_object() {
                r.historial.push((
                    visor,
                    Historial {
                        no_antes_de: h["no_antes_de"].as_i64().unwrap_or(0),
                        descartes: h["descartes"].as_u64().unwrap_or(0).min(64) as u32,
                    },
                ));
            }
            if let Some(g) = v["lentitud"][visor.clave()].as_f64() {
                r.lentitudes.push((visor, g as f32));
            }
        }
        r
    }
}

fn fichero() -> Option<PathBuf> {
    crate::oscuro::ubicacion().map(|u| u.raiz().join("rendimiento.json"))
}

/// Lo recordado (vacio si no hay).
pub fn recuerdo() -> Recuerdo {
    fichero()
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|s| Recuerdo::de_texto(&s))
        .unwrap_or_default()
}

fn guardar(r: &Recuerdo) {
    if let Some(f) = fichero()
        && let Err(e) = std::fs::write(&f, r.a_texto())
    {
        tracing::warn!(?e, "no se pudo guardar rendimiento.json");
    }
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

// ---------------------------------------------------------------------------
// El vigilante de cada ventana

/// **El vigilante de una ventana que pinta**: lo que cuesta cada fotograma
/// y, si va lento un rato, el aviso.
pub struct Vigia {
    visor: Visor,
    detector: DetectorDeLentitud,
    avisado: bool,
}

impl Vigia {
    pub fn nuevo(visor: Visor) -> Vigia {
        Vigia {
            visor,
            detector: DetectorDeLentitud::default(),
            avisado: false,
        }
    }

    /// Un fotograma pintado: de `desde` a ahora.
    pub fn fotograma(&mut self, desde: Instant) {
        let ahora = Instant::now();
        self.detector.anotar(
            ahora.saturating_duration_since(desde).as_secs_f32() * 1000.0,
            ahora,
        );
    }

    /// **Cada vuelta del bucle**: si va lento, no se esta usando y las
    /// reglas lo dejan, el aviso (en su hilo: la ventana sigue).
    pub fn vuelta(&mut self, idioma: pindesk_store::Idioma) {
        let Some(gravedad) = self.detector.lentitud() else {
            return;
        };
        if self.detector.en_uso(Instant::now()) {
            return;
        }
        self.detector.tomar();
        let mut r = recuerdo();
        r.apuntar_lentitud(self.visor, gravedad);
        let puestas = ahorro::actual();
        let (_, apagadas) = ahorro_elegido();
        let m = Momento {
            ahora_ms: ahora_ms(),
            avisos_encendidos: AVISAR.load(Ordering::SeqCst),
            hay_que_ofrecer: !rend::ofrecidas(self.visor, puestas, apagadas).is_empty(),
            en_uso: PREGUNTANDO.load(Ordering::SeqCst),
            ya_avisado_en_esta_ventana: self.avisado,
            ultimo_aviso_ms: r.ultimo_aviso,
        };
        tracing::info!(
            visor = self.visor.clave(),
            gravedad,
            "rendimiento: va lento un rato"
        );
        if !rend::puede_avisar(r.historial(self.visor), m) {
            guardar(&r);
            return;
        }
        self.avisado = true;
        r.ultimo_aviso = m.ahora_ms;
        guardar(&r);
        avisar(self.visor, idioma);
    }
}

/// Lo elegido a mano ahora: activadas y desactivadas.
fn ahorro_elegido() -> (Ahorro, Ahorro) {
    let mut si = Ahorro::NADA;
    let mut no = Ahorro::NADA;
    for x in rend::OPTIMIZACIONES {
        match ahorro::eleccion(x.bandera) {
            Some(true) => si = si.con(x.bandera),
            Some(false) => no = no.con(x.bandera),
            None => {}
        }
    }
    (si, no)
}

/// **«Notamos que va lento. ¿Optimizamos?»**: si dice que si, Ajustes →
/// General → Rendimiento; si no, dias de espera.
fn avisar(visor: Visor, idioma: pindesk_store::Idioma) {
    if PREGUNTANDO.swap(true, Ordering::SeqCst) {
        return;
    }
    let lanzado = std::thread::Builder::new()
        .name("va-lento".into())
        .spawn(move || {
            let t = Catalogo::nuevo(idioma);
            let si = pindesk_shell::dialogo::preguntar_al_frente(
                &t.t("rend-aviso-titulo"),
                &format!("{}\n\n{}", t.t("rend-aviso"), t.t("rend-aviso-texto")),
            );
            let mut r = recuerdo();
            let ahora = ahora_ms();
            let h = if si {
                rend::al_aplicar(ahora)
            } else {
                rend::al_descartar(r.historial(visor), ahora)
            };
            r.poner_historial(visor, h);
            guardar(&r);
            if si {
                crate::ventana_ajustes::ir_al_rendimiento();
                pindesk_shell::mensajero::pedir_ventana_principal(
                    pindesk_store::comandos::Comando::AbrirAjustes.id(),
                );
            }
            PREGUNTANDO.store(false, Ordering::SeqCst);
        });
    if lanzado.is_err() {
        PREGUNTANDO.store(false, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_recordado_va_y_vuelve() {
        let mut r = Recuerdo {
            ultimo_aviso: 1234,
            ..Recuerdo::default()
        };
        r.poner_historial(
            Visor::Chat,
            Historial {
                no_antes_de: 99,
                descartes: 2,
            },
        );
        r.apuntar_lentitud(Visor::Documentos, 1.8);
        r.apuntar_lentitud(Visor::Documentos, 1.2);
        let otra = Recuerdo::de_texto(&r.a_texto());
        assert_eq!(otra.ultimo_aviso, 1234);
        assert_eq!(otra.historial(Visor::Chat).descartes, 2);
        assert_eq!(otra.lentitudes, vec![(Visor::Documentos, 1.8)], "la peor");
        // Caso negativo: lo que no se entiende, de cero.
        assert_eq!(Recuerdo::de_texto("no es json"), Recuerdo::default());
    }

    #[test]
    fn lo_elegido_son_banderas_y_lo_recomendado_no_apaga_nada() {
        let mut o = Optimizaciones::default();
        o.poner("detalle", Eleccion::Si);
        o.poner("imagenes", Eleccion::No);
        let (si, no) = banderas(&o);
        assert_eq!((si, no), (Ahorro::DETALLE, Ahorro::IMAGENES));
        let r = recomendado(&[(Visor::Chat, 3.0)]);
        assert!(
            rend::OPTIMIZACIONES
                .iter()
                .all(|x| r.de(x.id) != Eleccion::No)
        );
        assert_eq!(r.de("animaciones"), Eleccion::Si);
    }

    #[test]
    fn cada_razon_y_cada_texto_estan_en_los_catorce_idiomas() {
        for idioma in pindesk_store::Idioma::TODOS {
            let t = Catalogo::nuevo(idioma);
            for r in [
                Razon::PocaRam,
                Razon::PocosNucleos,
                Razon::GpuPorSoftware,
                Razon::NivelCaracteristicaBajo,
                Razon::GraficosIntegradosConPocaRam,
                Razon::ProcesadorViejo,
                Razon::GraficaFloja,
                Razon::ForzadoPorAjuste,
            ] {
                assert!(
                    !texto_de_razon(r, &t).starts_with("rend-"),
                    "{idioma:?} {r:?}"
                );
            }
            for x in rend::OPTIMIZACIONES {
                for k in [format!("rend-o-{}", x.id), format!("rend-o-{}-desc", x.id)] {
                    assert!(t.traducida(&k), "falta {k} en {idioma:?}");
                }
            }
        }
    }
}
