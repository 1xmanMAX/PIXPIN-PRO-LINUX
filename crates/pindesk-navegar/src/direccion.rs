//! **La barra de dirección**: lo que se escribe en ella (una dirección o una
//! búsqueda, Android `abrirDelUsuario`) y cómo se enseña la dirección de la
//! página de delante.
//!
//! Lo que se enseña es siempre el **servidor de verdad**: sin el usuario que
//! se puede poner delante (`https://banco.es@malo.com` es `malo.com`), con
//! los nombres internacionales tal como los da el navegador (`xn--…`, que no
//! se confunden con otras letras) y aparte del resto de la dirección, para
//! que la cinta nunca lo corte.

/// Qué hacer con lo escrito.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Escrito {
    /// Una dirección o la búsqueda de lo escrito: se abre.
    Abrir(String),
    /// Vacío: nada.
    Nada,
    /// Un esquema que no es de la web (`file:`, `javascript:`…): ni se abre
    /// ni se busca (mandaría a un buscador una ruta de este PC).
    NoSePuede(String),
}

/// El buscador, el mismo del móvil.
const BUSCADOR: &str = "https://duckduckgo.com/?q=";

/// **Lo escrito en la barra**: una dirección (`https://` si no lleva
/// esquema) o una búsqueda.
pub fn de_lo_escrito(texto: &str) -> Escrito {
    let t: String = texto.chars().filter(|c| !c.is_control()).collect();
    let t = t.trim();
    if t.is_empty() {
        return Escrito::Nada;
    }
    let minus = t.to_ascii_lowercase();
    for e in ["https://", "http://"] {
        if minus.starts_with(e) {
            return match servidor_de(t) {
                Some(_) => Escrito::Abrir(t.replace(' ', "%20")),
                None => Escrito::NoSePuede(e.trim_end_matches("//").to_string()),
            };
        }
    }
    if let Some(e) = esquema_ajeno(&minus) {
        return Escrito::NoSePuede(format!("{e}:"));
    }
    // Una ruta de Windows o de red tampoco se busca.
    if es_una_ruta(t) {
        return Escrito::NoSePuede("file:".into());
    }
    if !t.contains(char::is_whitespace) && parece_un_servidor(t) {
        let local = nombre_de(t).eq_ignore_ascii_case("localhost");
        return Escrito::Abrir(format!("{}://{t}", if local { "http" } else { "https" }));
    }
    Escrito::Abrir(format!("{BUSCADOR}{}", codificar(t)))
}

/// `t` para la consulta de una dirección.
fn codificar(t: &str) -> String {
    let mut o = String::with_capacity(t.len());
    for b in t.bytes() {
        match b {
            b' ' => o.push('+'),
            _ if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) => o.push(b as char),
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

fn es_una_ruta(t: &str) -> bool {
    let b = t.as_bytes();
    t.starts_with("\\\\")
        || (b.len() > 2
            && b[0].is_ascii_alphabetic()
            && b[1] == b':'
            && (b[2] == b'\\' || b[2] == b'/'))
}

/// El esquema de `t` si lo lleva y no es un `servidor:puerto` ni una frase
/// («nota: comprar pan»).
fn esquema_ajeno(t: &str) -> Option<&str> {
    let (e, resto) = t.split_once(':')?;
    let bueno = e.starts_with(|c: char| c.is_ascii_alphabetic())
        && e.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    if !bueno || resto.starts_with(char::is_whitespace) || resto.is_empty() {
        return None;
    }
    let conocido = [
        "file",
        "javascript",
        "data",
        "about",
        "blob",
        "filesystem",
        "view-source",
        "vbscript",
        "edge",
        "chrome",
        "shell",
        "search-ms",
        "mailto",
        "tel",
        "intent",
        "content",
    ]
    .contains(&e)
        || e.starts_with("ms-")
        || resto.starts_with("//");
    conocido.then_some(e)
}

/// El nombre del servidor de algo escrito sin esquema.
fn nombre_de(t: &str) -> &str {
    let s = t.split(['/', '?', '#']).next().unwrap_or("");
    s.split(':').next().unwrap_or("")
}

/// Si algo escrito sin esquema es un servidor (`ugr.es/horarios`,
/// `192.168.1.1:8080`, `localhost`) y no una palabra o un número.
fn parece_un_servidor(t: &str) -> bool {
    let s = t.split(['/', '?', '#']).next().unwrap_or("");
    let (nombre, puerto) = s.split_once(':').map_or((s, None), |(n, p)| (n, Some(p)));
    if puerto.is_some_and(|p| p.parse::<u16>().is_err()) {
        return false;
    }
    if nombre.eq_ignore_ascii_case("localhost") || nombre.parse::<std::net::Ipv4Addr>().is_ok() {
        return true;
    }
    let partes: Vec<&str> = nombre.split('.').collect();
    let fin = partes.last().copied().unwrap_or("");
    partes.len() > 1
        && partes.iter().all(|p| {
            !p.is_empty()
                && !p.starts_with('-')
                && p.chars()
                    .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        })
        && fin.chars().count() > 1
        && (fin.starts_with("xn--") || fin.chars().all(char::is_alphabetic))
}

/// Si la conexión con la página es segura.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seguridad {
    /// `https` con su certificado bueno.
    Segura,
    /// `http`: lo que se mande puede leerlo otro.
    NoSegura,
    /// `https` con un certificado que no vale.
    CertificadoMalo,
    /// Ni una cosa ni la otra (una página en blanco).
    Ninguna,
}

/// **Lo que se enseña de una dirección.**
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Partes {
    /// El servidor de verdad, con su puerto si no es el de siempre.
    pub servidor: String,
    /// Lo de detrás (`/ruta?x=1#y`).
    pub resto: String,
}

/// El servidor y lo de detrás de una dirección `http(s)`; sin nada si no lo
/// es.
pub fn partes(url: &str) -> Partes {
    let Some((servidor, resto)) = servidor_de(url) else {
        return Partes::default();
    };
    Partes {
        servidor: servidor.to_lowercase(),
        resto: if resto == "/" {
            String::new()
        } else {
            resto.to_string()
        },
    }
}

/// `(servidor[:puerto], resto)`, como lo entiende un navegador: `\` vale
/// por `/` y lo de antes de la última `@` del servidor no es el servidor.
fn servidor_de(url: &str) -> Option<(&str, &str)> {
    let (e, sin) = url.trim().split_once("://")?;
    if !e.eq_ignore_ascii_case("https") && !e.eq_ignore_ascii_case("http") {
        return None;
    }
    let fin = sin.find(['/', '\\', '?', '#']).unwrap_or(sin.len());
    let (s, resto) = sin.split_at(fin);
    let s = s.rsplit_once('@').map_or(s, |(_, x)| x);
    (!s.is_empty() && !s.contains(char::is_whitespace)).then_some((s, resto))
}

/// Si la página de `url` es segura; `certificado_malo` lo dice el navegador
/// (del servidor de esa dirección).
pub fn seguridad(url: &str, certificado_malo: bool) -> Seguridad {
    let u = url.trim().to_ascii_lowercase();
    if servidor_de(&u).is_none() {
        Seguridad::Ninguna
    } else if u.starts_with("http://") {
        Seguridad::NoSegura
    } else if certificado_malo {
        Seguridad::CertificadoMalo
    } else {
        Seguridad::Segura
    }
}

/// **La página de una dirección**, sin su `#…`: de ella cuelga lo dibujado
/// (Android `substringBefore('#')`). Vacía si no es de la web.
pub fn clave(url: &str) -> String {
    if servidor_de(url).is_none() {
        return String::new();
    }
    url.split('#').next().unwrap_or("").to_string()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn abre(t: &str) -> String {
        match de_lo_escrito(t) {
            Escrito::Abrir(u) => u,
            otro => panic!("{t}: {otro:?}"),
        }
    }

    #[test]
    fn una_direccion_se_abre_y_lo_demas_se_busca() {
        assert_eq!(abre("ugr.es/horarios"), "https://ugr.es/horarios");
        assert_eq!(abre("  https://A.es/x "), "https://A.es/x");
        assert_eq!(abre("http://a.es"), "http://a.es");
        assert_eq!(
            abre("192.168.1.1:8080/admin"),
            "https://192.168.1.1:8080/admin"
        );
        assert_eq!(abre("localhost:3000"), "http://localhost:3000");
        assert_eq!(abre("españa.es"), "https://españa.es");
        assert_eq!(
            abre("vuelos a cuzco & lima"),
            "https://duckduckgo.com/?q=vuelos+a+cuzco+%26+lima"
        );
        // Casos negativos: un número, una palabra o una frase no son un sitio.
        for t in [
            "3.5",
            "cemento",
            "nota: comprar pan",
            "a.b c.d",
            "fin.",
            "x:y",
        ] {
            assert!(abre(t).starts_with(BUSCADOR), "{t}");
        }
        assert_eq!(de_lo_escrito(" \n "), Escrito::Nada);
    }

    #[test]
    fn ni_ficheros_ni_guiones_se_abren_ni_se_mandan_al_buscador() {
        for t in [
            "file:///C:/Users/yo/x.html",
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "data:text/html,x",
            "ms-settings:privacy",
            "about:blank",
            r"C:\Users\yo\cuentas.xlsx",
            r"\\servidor\obra",
            "ftp://a.es/x",
            "https://",
            "https://usuario@",
        ] {
            assert!(matches!(de_lo_escrito(t), Escrito::NoSePuede(_)), "{t}");
        }
        // Un salto de línea pegado en medio no esconde el esquema.
        assert!(matches!(
            de_lo_escrito("java\nscript:alert(1)"),
            Escrito::NoSePuede(_)
        ));
    }

    #[test]
    fn se_ensena_el_servidor_de_verdad() {
        let s = |u: &str| partes(u).servidor;
        assert_eq!(s("https://www.Banco.es/entrar?x=1"), "www.banco.es");
        assert_eq!(partes("https://banco.es/entrar?x=1").resto, "/entrar?x=1");
        assert_eq!(partes("https://banco.es/").resto, "");
        // Los trucos de siempre.
        assert_eq!(s("https://banco.es@malo.com/"), "malo.com");
        assert_eq!(s("https://banco.es:clave@malo.com:8443/"), "malo.com:8443");
        assert_eq!(s("https://malo.com\\@banco.es/"), "malo.com");
        assert_eq!(s("https://malo.com/#@banco.es"), "malo.com");
        assert_eq!(s("https://malo.com?https://banco.es"), "malo.com");
        assert_eq!(s("https://banco.es.malo.com/"), "banco.es.malo.com");
        assert_eq!(s("https://xn--bnco-0ra.es/"), "xn--bnco-0ra.es");
        // Lo que no es una web no enseña servidor.
        assert_eq!(partes("about:blank"), Partes::default());
        assert_eq!(partes("file://banco.es/x"), Partes::default());
    }

    #[test]
    fn segura_solo_con_https_y_su_certificado() {
        assert_eq!(seguridad("https://a.es/", false), Seguridad::Segura);
        assert_eq!(seguridad("https://a.es/", true), Seguridad::CertificadoMalo);
        assert_eq!(seguridad("HTTP://a.es/", false), Seguridad::NoSegura);
        assert_eq!(seguridad("about:blank", false), Seguridad::Ninguna);
        assert_eq!(seguridad("", false), Seguridad::Ninguna);
    }

    #[test]
    fn lo_dibujado_cuelga_de_la_pagina_sin_su_ancla() {
        assert_eq!(clave("https://a.es/x?y=1#z"), "https://a.es/x?y=1");
        assert_eq!(clave("about:blank"), "");
        assert_ne!(clave("https://a.es/x"), clave("https://a.es/y"));
    }
}
