//! **Los recordatorios y las llamadas del chat** (Android `507a55f32`,
//! `avisos/AvisosDelChat.kt`, 26-dic-2026, como en el iPhone).
//!
//! - **La hora** va en el mensaje (`recuerdaEn`), y viaja con el.
//! - **La forma** (avisar o llamar) es de este equipo, como en las tareas y
//!   como en el movil (`LlamadasGuardadas.formaDeMensaje`): no viaja. Sin
//!   elegir, lo de siempre: una nota de voz llama y lo demas avisa.
//! - **Lo que ya sono**: al sonar, el mensaje pierde su hora; la que tuvo se
//!   apunta aqui para seguir ensenandola, tachada.
//!
//! Todo en un fichero junto a los datos ([`FICHERO`]), con lo que en el
//! movil son preferencias del aparato.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::cuaderno::{Clase, Mensaje};

pub const FICHERO: &str = "avisos_del_chat.json";
/// Pasados estos, se quedan los [`QUEDAN`] mas nuevos.
const TOPE: usize = 400;
const QUEDAN: usize = 300;

/// La hora de un aviso (ms UTC) y si llama.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aviso {
    pub cuando: i64,
    pub llama: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AvisosDelChat {
    /// Por mensaje: si llama (`true`) o solo avisa.
    formas: BTreeMap<String, bool>,
    /// Por mensaje: la hora que tuvo.
    horas: BTreeMap<String, Aviso>,
    /// Lo ultimo que se eligio en la hoja: si llamaba.
    pub ultima_llama: bool,
    /// La cuenta atras que se quito con su ✕: no vuelve por el mismo aviso.
    pub descartado: String,
    #[serde(flatten)]
    resto: serde_json::Map<String, serde_json::Value>,
}

/// Dos hilos no lo escriben a la vez (la ventana del chat, Tareas y el
/// vigia).
static CANDADO: Mutex<()> = Mutex::new(());

pub fn leer(raiz: &Path) -> AvisosDelChat {
    std::fs::read(raiz.join(FICHERO))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Lee, cambia y guarda. Si no cambio nada, no se escribe.
pub fn cambiar(raiz: &Path, que: impl FnOnce(&mut AvisosDelChat)) -> std::io::Result<()> {
    let _c = CANDADO.lock().unwrap_or_else(|e| e.into_inner());
    let antes = leer(raiz);
    let mut a = antes.clone();
    que(&mut a);
    if a == antes {
        return Ok(());
    }
    std::fs::create_dir_all(raiz)?;
    let destino = raiz.join(FICHERO);
    let temporal = destino.with_extension("json.tmp");
    std::fs::write(&temporal, serde_json::to_vec_pretty(&a)?)?;
    std::fs::rename(&temporal, &destino)
}

/// La hora puesta en un mensaje (`recuerdaEn`), si la tiene.
fn hora_puesta(m: &Mensaje) -> Option<i64> {
    m.resto.get("recuerdaEn")?.as_i64()
}

impl AvisosDelChat {
    /// Si `m` llama al llegar su hora.
    pub fn llama(&self, m: &Mensaje) -> bool {
        self.llama_con(&m.id, m.clase == Some(Clase::Voz))
    }

    /// Lo mismo sabiendo solo su id y si es una nota de voz.
    pub fn llama_con(&self, id: &str, es_voz: bool) -> bool {
        self.formas.get(id).copied().unwrap_or(es_voz)
    }

    /// El aviso de `m`: el puesto o, si ya sono, el que tuvo.
    pub fn de(&self, m: &Mensaje, ahora: i64) -> Option<Aviso> {
        if let Some(cuando) = hora_puesta(m) {
            return Some(Aviso {
                cuando,
                llama: self.llama(m),
            });
        }
        self.horas.get(&m.id).copied().filter(|a| a.cuando <= ahora)
    }

    pub fn poner_forma(&mut self, id: &str, llama: bool) {
        self.formas.insert(id.to_string(), llama);
    }

    /// Apunta la hora de un mensaje, para cuando pase (tambien la que se
    /// pospuso).
    pub fn apuntar(&mut self, id: &str, a: Aviso) {
        self.horas.insert(id.to_string(), a);
        // Los mas nuevos: lo de hace meses ya no hace falta.
        if self.horas.len() > TOPE {
            let mut v: Vec<i64> = self.horas.values().map(|a| a.cuando).collect();
            v.sort_unstable_by(|a, b| b.cmp(a));
            let corte = v[QUEDAN - 1];
            self.horas.retain(|_, a| a.cuando >= corte);
        }
    }

    pub fn olvidar(&mut self, id: &str) {
        self.horas.remove(id);
    }
}

/// **Como se llama lo que se recuerda**: la primera linea de lo escrito sin
/// los signos de Markdown de delante, o el nombre; en una nota de voz, el
/// nombre. Vacio si no dice nada.
pub fn titulo_de(m: &Mensaje) -> String {
    let escrito = m
        .texto
        .lines()
        .map(|l| {
            l.trim()
                .trim_start_matches(['#', '>', '-', '*', ' '])
                .trim()
        })
        .find(|l| !l.is_empty())
        .unwrap_or("");
    let t = if m.clase == Some(Clase::Voz) {
        let n = m.nombre.rsplit_once('.').map_or(&*m.nombre, |x| x.0);
        if n.trim().is_empty() { escrito } else { n }
    } else if escrito.is_empty() {
        &m.nombre
    } else {
        escrito
    };
    t.chars().take(120).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn carpeta(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("avisos-chat-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn mensaje(id: &str, clase: Clase, hora: Option<i64>) -> Mensaje {
        let mut m = Mensaje {
            id: id.into(),
            clase: Some(clase),
            ..Default::default()
        };
        if let Some(h) = hora {
            m.resto.insert("recuerdaEn".into(), h.into());
        }
        m
    }

    #[test]
    fn sin_elegir_la_voz_llama_y_lo_demas_avisa() {
        let mut a = AvisosDelChat::default();
        assert!(a.llama(&mensaje("v", Clase::Voz, None)));
        assert!(!a.llama(&mensaje("n", Clase::Nota, None)));
        a.poner_forma("v", false);
        a.poner_forma("n", true);
        assert!(!a.llama(&mensaje("v", Clase::Voz, None)));
        assert!(a.llama(&mensaje("n", Clase::Nota, None)));
    }

    #[test]
    fn lo_que_ya_sono_se_sigue_viendo_y_lo_quitado_no() {
        let r = carpeta("sono");
        let apuntada = Aviso {
            cuando: 100,
            llama: true,
        };
        cambiar(&r, |a| a.apuntar("n", apuntada)).unwrap();
        let a = leer(&r);
        let sin = mensaje("n", Clase::Nota, None);
        assert_eq!(a.de(&sin, 100), Some(apuntada));
        // Aun no es su hora y el mensaje no la lleva: se quito en el movil.
        assert_eq!(a.de(&sin, 99), None);
        // La puesta manda.
        assert_eq!(
            a.de(&mensaje("n", Clase::Nota, Some(500)), 100).unwrap(),
            Aviso {
                cuando: 500,
                llama: false
            }
        );
        cambiar(&r, |a| a.olvidar("n")).unwrap();
        assert_eq!(leer(&r).de(&sin, 100), None);
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn se_quedan_los_mas_nuevos_y_lo_desconocido_se_conserva() {
        let r = carpeta("tope");
        std::fs::create_dir_all(&r).unwrap();
        std::fs::write(r.join(FICHERO), r#"{"nuevo": 7}"#).unwrap();
        cambiar(&r, |a| {
            for i in 0..=TOPE as i64 {
                let av = Aviso {
                    cuando: i,
                    llama: false,
                };
                a.apuntar(&format!("m{i}"), av);
            }
        })
        .unwrap();
        let a = leer(&r);
        assert_eq!(a.horas.len(), QUEDAN);
        assert!(a.horas.contains_key(&format!("m{TOPE}")));
        assert!(!a.horas.contains_key("m0"));
        assert_eq!(a.resto["nuevo"], 7);
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn el_titulo_es_lo_escrito_sin_signos_o_el_nombre() {
        let mut m = mensaje("a", Clase::Nota, None);
        m.texto = "\n## - Pagar la luz\nantes del 10".into();
        assert_eq!(titulo_de(&m), "Pagar la luz");
        let mut v = mensaje("b", Clase::Voz, None);
        v.nombre = "Mamá.m4a".into();
        v.texto = "algo".into();
        assert_eq!(titulo_de(&v), "Mamá");
        let mut f = mensaje("c", Clase::Imagen, None);
        f.nombre = "foto.png".into();
        assert_eq!(titulo_de(&f), "foto.png");
    }
}
