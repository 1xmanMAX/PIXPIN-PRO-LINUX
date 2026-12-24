//! **El micrófono y las ventanas de inicio de sesión** del navegador
//! (Android `AsistentesEnLaWeb`, ee125307 y 086aa6c4; el dueño: «que pueda
//! hablar con ChatGPT, DeepSeek, Qwen o Claude en el navegador, también con
//! la voz»). Las reglas, sin ventanas:
//!
//! - **Micrófono** ([`Microfono::decidir`]): se pregunta la primera vez por
//!   sitio y se recuerda el sí (en el disco); el no, solo hasta cerrar el
//!   navegador. Nunca mientras navega el agente. La cámara se niega siempre
//!   (eso lo hace el navegador).
//! - **Ventanas emergentes** ([`ventana_propia`]): el «Continuar con
//!   Microsoft / Apple…» de un inicio de sesión abre una ventana con medidas
//!   (`window.open(…, "width=…")`) que luego vuelve a su página y se cierra
//!   sola. Va a una ventana propia solo si la pidió un toque del usuario y no
//!   navega el agente; un enlace a otra ventana (`target=_blank`), a una
//!   página nueva con la misma condición; lo demás, en la misma vista.
//!   Google no deja entrar dentro de una app: eso sigue con su aviso
//!   (`anuncios::es_login_de_google`).

use std::collections::BTreeSet;

use serde_json::{Value, json};

/// Qué hacer cuando una página pide el micrófono.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Micro {
    Conceder,
    Preguntar,
    Negar,
}

/// **Lo decidido sobre el micrófono**, por sitio.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Microfono {
    /// Los sitios a los que se dijo que sí (se guardan).
    pub permitidos: BTreeSet<String>,
    /// Los que se dijo que no en esta sesión (no se guardan).
    negados: BTreeSet<String>,
}

impl Microfono {
    /// **La decisión** para `sitio` ([`sitio`] de su dirección).
    pub fn decidir(&self, sitio: &str, agente: bool) -> Micro {
        if agente || sitio.is_empty() || self.negados.contains(sitio) {
            Micro::Negar
        } else if self.permitidos.contains(sitio) {
            Micro::Conceder
        } else {
            Micro::Preguntar
        }
    }

    /// Lo que dijo el usuario. Devuelve si hay que guardar.
    pub fn responder(&mut self, sitio: &str, si: bool) -> bool {
        if sitio.is_empty() {
            return false;
        }
        if si {
            self.negados.remove(sitio);
            self.permitidos.insert(sitio.to_string())
        } else {
            self.negados.insert(sitio.to_string());
            false
        }
    }

    pub fn de_json(t: &str) -> Microfono {
        let v: Value = serde_json::from_str(t).unwrap_or(Value::Null);
        let permitidos = v
            .get("permitidos")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(sitio)
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        Microfono {
            permitidos,
            negados: BTreeSet::new(),
        }
    }

    pub fn a_json(&self) -> String {
        json!({ "permitidos": self.permitidos }).to_string()
    }
}

/// **El sitio** de una dirección: `https://servidor[:puerto]`, en
/// minúsculas; vacío si no es `http(s)`.
pub fn sitio(url: &str) -> String {
    let u = url.trim();
    let Some((esquema, resto)) = u.split_once("://") else {
        return String::new();
    };
    let esquema = esquema.to_ascii_lowercase();
    if esquema != "https" && esquema != "http" {
        return String::new();
    }
    let servidor = resto.split(['/', '?', '#']).next().unwrap_or("");
    let servidor = servidor.rsplit_once('@').map_or(servidor, |(_, s)| s);
    if servidor.is_empty() {
        return String::new();
    }
    format!("{esquema}://{}", servidor.to_ascii_lowercase())
}

/// Adónde va una ventana nueva que pide una web.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Destino {
    /// La de un inicio de sesión (`window.open` con medidas): su ventanita.
    Ventanita,
    /// Un enlace en otra ventana: una página nueva.
    PaginaNueva,
    /// Sin un toque del usuario, con el agente navegando o a algo que no es
    /// de la web: la misma vista (que solo va a `http(s)`).
    EnLaMisma,
}

/// **Adónde va la ventana nueva** que pide una web.
pub fn destino_de_la_ventana(url: &str, toque: bool, con_medidas: bool, agente: bool) -> Destino {
    // `about:blank`: muchas la abren en blanco y luego le ponen la dirección.
    let vale = !sitio(url).is_empty() || url == "about:blank";
    match (toque && !agente && vale, con_medidas) {
        (true, true) => Destino::Ventanita,
        (true, false) => Destino::PaginaNueva,
        _ => Destino::EnLaMisma,
    }
}

/// Las medidas de la ventana propia: las pedidas, entre un mínimo y un
/// máximo razonables (en píxeles lógicos).
pub fn medidas_de_la_ventana(pedidas: Option<(u32, u32)>) -> (u32, u32) {
    let (a, l) = pedidas.unwrap_or((520, 680));
    (a.clamp(360, 1200), l.clamp(420, 900))
}

/// **Las cookies de terceros** (Android `tercerosPara`): apagadas de serie;
/// se encienden en el menú para todas las webs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cookies {
    pub de_terceros: bool,
}

impl Cookies {
    /// **¿Se cortan en la página de `url`?** En los sitios de los accesos
    /// de la página de inicio, nunca: sus inicios de sesión y sus
    /// comprobaciones las necesitan.
    pub fn se_cortan(self, url: &str, accesos: &crate::accesos::Accesos) -> bool {
        !self.de_terceros && !accesos.es_acceso(&crate::instantanea::dominio_de(url))
    }

    pub fn de_json(t: &str) -> Cookies {
        let v: Value = serde_json::from_str(t).unwrap_or(Value::Null);
        Cookies {
            de_terceros: v.get("terceros").and_then(Value::as_bool) == Some(true),
        }
    }

    pub fn a_json(self) -> String {
        json!({ "terceros": self.de_terceros }).to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_micro_se_pregunta_una_vez_por_sitio() {
        let mut m = Microfono::default();
        let chat = sitio("https://Chat.DeepSeek.com/a/chat?x=1");
        assert_eq!(chat, "https://chat.deepseek.com");
        assert_eq!(m.decidir(&chat, false), Micro::Preguntar);
        assert!(m.responder(&chat, true));
        assert_eq!(m.decidir(&chat, false), Micro::Conceder);
        // Con el agente navegando, nunca.
        assert_eq!(m.decidir(&chat, true), Micro::Negar);
        // El no se recuerda en la sesión, pero no se guarda.
        let otro = sitio("https://claude.ai/new");
        assert!(!m.responder(&otro, false));
        assert_eq!(m.decidir(&otro, false), Micro::Negar);
        let guardado = Microfono::de_json(&m.a_json());
        assert_eq!(guardado.decidir(&chat, false), Micro::Conceder);
        assert_eq!(guardado.decidir(&otro, false), Micro::Preguntar);
        // Lo que no es una web, no.
        assert_eq!(m.decidir(&sitio("file:///C:/a.html"), false), Micro::Negar);
        assert_eq!(Microfono::de_json("basura"), Microfono::default());
    }

    #[test]
    fn las_cookies_de_terceros_se_cortan_salvo_en_los_accesos() {
        let mut a = crate::accesos::Accesos::default();
        let c = Cookies::default();
        assert!(c.se_cortan("https://elpais.com/", &a));
        assert!(!c.se_cortan("https://chatgpt.com/c/1", &a));
        assert!(!c.se_cortan("https://auth.chatgpt.com/", &a));
        // Un nombre parecido no es un acceso.
        assert!(c.se_cortan("https://chatgpt.com.malo.es/", &a));
        a.quitar("chatgpt");
        assert!(!c.se_cortan("https://chatgpt.com/", &a));
        let si = Cookies { de_terceros: true };
        assert!(!si.se_cortan("https://elpais.com/", &a));
        assert_eq!(Cookies::de_json(&si.a_json()), si);
        assert_eq!(Cookies::de_json("roto"), c);
    }

    #[test]
    fn el_sitio_de_una_direccion() {
        assert_eq!(sitio("http://a.es:8080/x"), "http://a.es:8080");
        assert_eq!(sitio("https://usuario@b.es/"), "https://b.es");
        assert_eq!(sitio("javascript:alert(1)"), "");
        assert_eq!(sitio("https://"), "");
    }

    #[test]
    fn las_ventanas_nuevas_de_un_toque_no_se_llevan_la_pagina() {
        use Destino::*;
        let login = "https://login.microsoftonline.com/common/oauth2";
        let d = destino_de_la_ventana;
        assert_eq!(d(login, true, true, false), Ventanita);
        assert_eq!(d("about:blank", true, true, false), Ventanita);
        assert_eq!(d(login, true, false, false), PaginaNueva);
        // Sin toque, con el agente o a un fichero, nada nuevo.
        assert_eq!(d(login, false, true, false), EnLaMisma);
        assert_eq!(d(login, false, false, false), EnLaMisma);
        assert_eq!(d(login, true, true, true), EnLaMisma);
        assert_eq!(d(login, true, false, true), EnLaMisma);
        assert_eq!(d("file:///C:/x", true, true, false), EnLaMisma);
        assert_eq!(d("javascript:alert(1)", true, false, false), EnLaMisma);
        assert_eq!(medidas_de_la_ventana(None), (520, 680));
        assert_eq!(medidas_de_la_ventana(Some((10, 5000))), (360, 900));
    }
}
