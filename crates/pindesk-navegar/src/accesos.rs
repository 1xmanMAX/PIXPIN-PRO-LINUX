//! **Los accesos de la página de inicio** (Android `AccesosRapidos`,
//! 9-dic-2026: «en la página de inicio, ChatGPT, DeepSeek, Qwen, Claude…, y
//! que pueda poner los míos»): los asistentes web de serie y los que añada la
//! persona. Se ordenan, se ocultan (los de serie), se quitan (los propios) y
//! se restablecen.
//!
//! Se guardan con el mismo JSON que el móvil (`{"orden":[…],"ocultos":[…],
//! "propios":[{"id","nombre","url"}]}`). En el móvil son ajustes de ese
//! teléfono y no viajan al sincronizar; aquí tampoco.

use pindesk_frase::asistentes_web::DE_SERIE;
use serde_json::{Value, json};

use crate::instantanea::dominio_de;

/// Un acceso: su id, su nombre, su dirección y si es de serie.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Acceso {
    pub id: String,
    pub nombre: String,
    pub url: String,
    pub de_serie: bool,
}

impl Acceso {
    /// Su dominio sin `www.`: la clave de su icono.
    pub fn sitio(&self) -> String {
        dominio_de(&self.url)
    }
}

/// La lista, tal como se guarda.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Accesos {
    pub orden: Vec<String>,
    pub ocultos: Vec<String>,
    pub propios: Vec<Acceso>,
}

/// Una dirección escrita, como web: con `https://` si no lo lleva; `None` si
/// no es `http(s)`, tiene espacios o el dominio no tiene punto.
pub fn normalizar(texto: &str) -> Option<String> {
    let t = texto.trim();
    if t.is_empty() || t.contains(char::is_whitespace) || t.contains(char::is_control) {
        return None;
    }
    let con = if t.contains("://") {
        t.to_string()
    } else {
        format!("https://{t}")
    };
    let p = crate::direccion::partes(&con);
    let nombre = p.servidor.split(':').next().unwrap_or("");
    if !nombre.contains('.') || nombre.starts_with('.') || nombre.ends_with('.') {
        return None;
    }
    let sin = con.split_once("://").map_or("", |(_, r)| r);
    Some(if sin.contains('/') {
        con
    } else {
        format!("{con}/")
    })
}

fn misma(a: &str, b: &str) -> bool {
    a.trim_end_matches('/')
        .eq_ignore_ascii_case(b.trim_end_matches('/'))
}

impl Accesos {
    /// Todos, los ocultos también, en su orden; lo que no está en `orden`,
    /// al final.
    pub fn todos(&self) -> Vec<Acceso> {
        let mut v: Vec<Acceso> = DE_SERIE
            .iter()
            .map(|a| Acceso {
                id: a.id.into(),
                nombre: a.nombre.into(),
                url: a.url.into(),
                de_serie: true,
            })
            .chain(self.propios.iter().cloned())
            .collect();
        v.sort_by_key(|a| {
            self.orden
                .iter()
                .position(|i| *i == a.id)
                .unwrap_or(usize::MAX)
        });
        v
    }

    pub fn oculto(&self, id: &str) -> bool {
        self.ocultos.iter().any(|i| i == id)
    }

    /// Los de la página de inicio.
    pub fn visibles(&self) -> Vec<Acceso> {
        self.todos()
            .into_iter()
            .filter(|a| !self.oculto(&a.id))
            .collect()
    }

    /// **Añade** uno al final; `false` si la dirección no vale o ya está.
    /// Uno de serie oculto de ese sitio se vuelve a mostrar.
    pub fn anadir(&mut self, nombre: &str, direccion: &str) -> bool {
        let Some(url) = normalizar(direccion) else {
            return false;
        };
        let sitio = dominio_de(&url);
        let todos = self.todos();
        if let Some(a) = todos
            .iter()
            .find(|a| a.de_serie && a.sitio() == sitio && self.oculto(&a.id))
        {
            self.mostrar(&a.id);
            return true;
        }
        if self.visibles().iter().any(|a| misma(&a.url, &url)) {
            return false;
        }
        let nombre: String = match nombre.trim() {
            "" => {
                let n = sitio.split('.').next().unwrap_or("");
                let mut c = n.chars();
                c.next()
                    .map(|p| p.to_uppercase().chain(c).collect())
                    .unwrap_or_default()
            }
            n => n.to_string(),
        };
        let raiz: String = sitio
            .chars()
            .map(|c| {
                if c.is_ascii_lowercase() || c.is_ascii_digit() {
                    c
                } else {
                    '-'
                }
            })
            .collect();
        let raiz = format!("propio-{raiz}");
        let mut id = raiz.clone();
        let mut k = 2;
        while todos.iter().any(|a| a.id == id) {
            id = format!("{raiz}-{k}");
            k += 1;
        }
        self.orden = todos.into_iter().map(|a| a.id).collect();
        self.orden.push(id.clone());
        self.propios.push(Acceso {
            id,
            nombre: nombre.chars().take(40).collect(),
            url,
            de_serie: false,
        });
        true
    }

    /// **Quita** uno: el propio se borra; el de serie se oculta.
    pub fn quitar(&mut self, id: &str) {
        if self.propios.iter().any(|a| a.id == id) {
            self.propios.retain(|a| a.id != id);
            self.orden.retain(|i| i != id);
        } else if DE_SERIE.iter().any(|a| a.id == id) && !self.oculto(id) {
            self.ocultos.push(id.to_string());
        }
    }

    pub fn mostrar(&mut self, id: &str) {
        self.ocultos.retain(|i| i != id);
    }

    /// **Mueve** `id` `paso` puestos (negativo, hacia el principio).
    pub fn mover(&mut self, id: &str, paso: i32) {
        let mut ids: Vec<String> = self.todos().into_iter().map(|a| a.id).collect();
        let Some(i) = ids.iter().position(|x| x == id) else {
            return;
        };
        let j = (i as i64 + i64::from(paso)).clamp(0, ids.len() as i64 - 1) as usize;
        if i != j {
            let x = ids.remove(i);
            ids.insert(j, x);
            self.orden = ids;
        }
    }

    /// Los de serie, todos y en su orden; los propios se quedan, detrás.
    pub fn restablecer(&mut self) {
        self.orden.clear();
        self.ocultos.clear();
    }

    /// **¿Es `dominio` de un acceso?** (aunque esté oculto). Para ellos se
    /// aceptan las cookies de terceros: sus inicios de sesión las necesitan.
    pub fn es_acceso(&self, dominio: &str) -> bool {
        let d = dominio.to_lowercase();
        let d = d.strip_prefix("www.").unwrap_or(&d);
        !d.is_empty()
            && self.todos().iter().any(|a| {
                let s = a.sitio();
                d == s || d.ends_with(&format!(".{s}"))
            })
    }

    pub fn a_json(&self) -> String {
        json!({
            "orden": self.orden,
            "ocultos": self.ocultos,
            "propios": self.propios.iter()
                .map(|a| json!({"id": a.id, "nombre": a.nombre, "url": a.url}))
                .collect::<Vec<_>>(),
        })
        .to_string()
    }

    /// Lo guardado, o la lista de serie si no hay nada o está roto.
    pub fn de_json(t: &str) -> Accesos {
        let v: Value = serde_json::from_str(t).unwrap_or(Value::Null);
        let lista = |k: &str| -> Vec<String> {
            v.get(k)
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .filter(|s| !s.trim().is_empty())
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        };
        let mut propios: Vec<Acceso> = Vec::new();
        for (i, p) in v
            .get("propios")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            let campo = |k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").trim();
            let Some(url) = normalizar(campo("url")) else {
                continue;
            };
            let id = match campo("id") {
                "" => format!("propio-{i}"),
                x => x.to_string(),
            };
            if propios.iter().any(|a| a.id == id) || DE_SERIE.iter().any(|a| a.id == id) {
                continue;
            }
            let nombre = match campo("nombre") {
                "" => dominio_de(&url),
                n => n.to_string(),
            };
            propios.push(Acceso {
                id,
                nombre,
                url,
                de_serie: false,
            });
        }
        Accesos {
            orden: lista("orden"),
            ocultos: lista("ocultos"),
            propios,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ids(v: &[Acceso]) -> Vec<&str> {
        v.iter().map(|a| a.id.as_str()).collect()
    }

    #[test]
    fn se_anaden_se_ordenan_y_se_quitan() {
        let mut l = Accesos::default();
        assert_eq!(ids(&l.visibles())[..2], ["chatgpt", "deepseek"]);
        assert!(l.anadir("", "www.sunat.gob.pe"));
        let a = l.visibles().last().unwrap().clone();
        assert_eq!(
            (a.id.as_str(), a.nombre.as_str(), a.url.as_str()),
            ("propio-sunat-gob-pe", "Sunat", "https://www.sunat.gob.pe/")
        );
        // Repetido o malo, no.
        assert!(!l.anadir("Otra", "https://www.sunat.gob.pe"));
        for malo in [
            "",
            "hola",
            "file:///C:/x",
            "javascript:alert(1)",
            "a b.es",
            ".es",
        ] {
            assert!(!l.anadir("x", malo), "{malo}");
        }
        // Otra página del mismo sitio, con otro id.
        assert!(l.anadir("RUC", "https://www.sunat.gob.pe/ruc"));
        assert_eq!(l.visibles().last().unwrap().id, "propio-sunat-gob-pe-2");
        l.mover("propio-sunat-gob-pe", -100);
        assert_eq!(ids(&l.visibles())[0], "propio-sunat-gob-pe");
        l.quitar("propio-sunat-gob-pe");
        assert!(!l.todos().iter().any(|a| a.id == "propio-sunat-gob-pe"));
        // El de serie se oculta, y añadir su sitio lo trae de vuelta.
        l.quitar("claude");
        assert!(l.oculto("claude") && !ids(&l.visibles()).contains(&"claude"));
        assert!(l.anadir("Mi Claude", "claude.ai"));
        assert!(!l.oculto("claude"));
        l.quitar("qwen");
        l.restablecer();
        assert_eq!(ids(&l.visibles())[0], "chatgpt");
        assert!(ids(&l.visibles()).contains(&"propio-sunat-gob-pe-2"));
    }

    #[test]
    fn el_json_es_el_del_movil() {
        // Tal como lo escribe `ListaDeAccesos.aJson()`.
        let movil = r#"{"orden":["claude","chatgpt","propio-x-es"],"ocultos":["grok"],"propios":[{"id":"propio-x-es","nombre":"X","url":"https:\/\/x.es\/"},{"id":"malo","nombre":"M","url":"file:\/\/\/C"}]}"#;
        let l = Accesos::de_json(movil);
        assert_eq!(
            ids(&l.visibles())[..3],
            ["claude", "chatgpt", "propio-x-es"]
        );
        assert!(l.oculto("grok"));
        // El de `file:` no entra.
        assert_eq!(l.propios.len(), 1);
        assert_eq!(Accesos::de_json(&l.a_json()), l);
        assert_eq!(Accesos::de_json("roto"), Accesos::default());
    }

    #[test]
    fn los_de_los_accesos_llevan_cookies_de_terceros() {
        let l = Accesos::default();
        assert!(l.es_acceso("chatgpt.com") && l.es_acceso("auth.claude.ai"));
        assert!(!l.es_acceso("noclaude.ai") && !l.es_acceso("") && !l.es_acceso("a.es"));
    }
}
