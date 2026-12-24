//! **Lo que parece una clave no se lee**, venga de donde venga: la red de
//! debajo de [`crate::apunte::secreto`], para el enlace con su clave dentro
//! que alguien pego en una nota o en un ajuste.

use std::borrow::Cow;
use std::ops::Range;

const TAPADO: &str = "•••";

/// Los datos de un enlace que dan paso, sin `-` ni `_` y en minusculas.
const DATOS: [&str; 22] = [
    "key",
    "apikey",
    "xapikey",
    "token",
    "accesstoken",
    "refreshtoken",
    "idtoken",
    "authtoken",
    "auth",
    "authorization",
    "secret",
    "clientsecret",
    "password",
    "passwd",
    "pwd",
    "clave",
    "contrasena",
    "sig",
    "signature",
    "xamzsignature",
    "session",
    "sessionid",
];

/// Como empiezan las claves de los servicios y los QR de PinDesk.
const PRINCIPIOS: [&str; 14] = [
    "sk-",
    "ghp_",
    "gho_",
    "github_pat_",
    "xoxb-",
    "xoxp-",
    "AIza",
    "AKIA",
    "ts_live_",
    "pixpin-envio:",
    "pixpin-recibe:",
    "pixpin-chat:",
    "pindesk-envio:",
    "pindesk-recibe:",
];

/// Los enlaces de PinDesk que llevan el codigo del grupo: enteros fuera, en
/// mayusculas o no (`pindesk_sincro::emparejar::Enlace`).
const ENLACES: [&str; 2] = ["pindesk://emparejar", "pixpin://emparejar"];

/// Lo mas corto que puede ser una clave: «sk-learn» no lo es.
const LARGO_MINIMO: usize = 16;

/// Lo que se mira mas alla de un corte: ahi puede estar la `@` que dice que
/// lo de antes era una clave.
const DE_MAS: usize = 2000;

/// `t` con lo que parezca una clave tapado. Lo corriente sale tal cual.
pub fn sin_claves(t: &str) -> Cow<'_, str> {
    sustituir(t, &trozos(t), |_| Cow::Borrowed(TAPADO))
}

/// Como [`sin_claves`], sin cambiar lo que mide (un `*` por byte): la rayita
/// y lo elegido de una caja siguen en su sitio.
pub fn sin_claves_a_la_medida(t: &str) -> Cow<'_, str> {
    sustituir(t, &trozos(t), |r| Cow::Owned("*".repeat(r.len())))
}

/// Las primeras `tope` letras de `t`, sin claves. Se mira hasta el final de
/// la palabra cortada, para que media clave no pase por no parecerlo.
pub fn principio_sin_claves(t: &str, tope: usize) -> Cow<'_, str> {
    let Some((corte, _)) = t.char_indices().nth(tope) else {
        return sin_claves(t);
    };
    let mut fin = t[corte..]
        .find(char::is_whitespace)
        .map_or(t.len(), |k| corte + k)
        .min(corte + DE_MAS)
        .min(t.len());
    while !t.is_char_boundary(fin) {
        fin -= 1;
    }
    let mut v = trozos(&t[..fin]);
    v.retain(|r| r.start < corte);
    if let Some(r) = v.last_mut() {
        r.end = r.end.min(corte);
    }
    sustituir(&t[..corte], &v, |_| Cow::Borrowed(TAPADO))
}

fn sustituir<'a>(
    t: &'a str,
    v: &[Range<usize>],
    con: impl Fn(&Range<usize>) -> Cow<'static, str>,
) -> Cow<'a, str> {
    if v.is_empty() {
        return Cow::Borrowed(t);
    }
    let mut sale = String::with_capacity(t.len());
    let mut desde = 0;
    for r in v {
        sale.push_str(&t[desde..r.start]);
        sale.push_str(&con(r));
        desde = r.end;
    }
    sale.push_str(&t[desde..]);
    Cow::Owned(sale)
}

/// Donde hay una clave en `t`: en orden y sin pisarse.
fn trozos(t: &str) -> Vec<Range<usize>> {
    let mut v = Vec::new();
    if !t.contains("://") && !PRINCIPIOS.iter().any(|p| t.contains(p)) {
        return v;
    }
    let mut desde = 0;
    for trozo in t.split_inclusive(char::is_whitespace) {
        let palabra = trozo.trim_end_matches(char::is_whitespace);
        en_la_palabra(palabra, desde, &mut v);
        desde += trozo.len();
    }
    v
}

fn en_la_palabra(palabra: &str, desde: usize, v: &mut Vec<Range<usize>>) {
    // Desde donde empieza una clave, hasta el final de la palabra. Todas las
    // veces que sale cada principio: la primera puede no ser una.
    let suelta = |i: usize| {
        palabra[..i]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric())
    };
    let clave = PRINCIPIOS
        .iter()
        .flat_map(|p| palabra.match_indices(p))
        .map(|(i, _)| i)
        .filter(|i| palabra.len() - i >= LARGO_MINIMO && suelta(*i))
        .min();
    let enlace = palabra.contains("://").then(|| {
        let p = palabra.to_ascii_lowercase();
        ENLACES.iter().filter_map(|x| p.find(x)).min()
    });
    let fin = clave
        .into_iter()
        .chain(enlace.flatten())
        .min()
        .unwrap_or(palabra.len());
    en_el_enlace(&palabra[..fin], desde, v);
    if fin < palabra.len() {
        v.push(desde + fin..desde + palabra.len());
    }
}

/// Lo que da paso dentro de un enlace: `usuario:clave@` y los datos con
/// nombre de clave.
fn en_el_enlace(palabra: &str, desde: usize, v: &mut Vec<Range<usize>>) {
    let Some(i) = palabra.find("://").map(|i| i + 3) else {
        return;
    };
    let resto = &palabra[i..];
    let sitio = resto.find(['/', '?', '#']).unwrap_or(resto.len());
    let mut k = 0;
    if let Some(a) = resto[..sitio].rfind('@')
        && resto[..a].contains(':')
    {
        v.push(desde + i..desde + i + a);
        k = a;
    }
    for (n, dato) in resto[k..].split_inclusive(['?', '&', '#', ';']).enumerate() {
        let d = dato.trim_end_matches(['?', '&', '#', ';']);
        if n > 0
            && let Some((nombre, valor)) = d.split_once('=')
            && !valor.is_empty()
            && da_paso(nombre)
        {
            let a = desde + i + k + nombre.len() + 1;
            v.push(a..a + valor.len());
        }
        k += dato.len();
    }
}

fn da_paso(nombre: &str) -> bool {
    let n: String = nombre
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase();
    DATOS.contains(&n.as_str())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_tapa_la_clave_y_se_lee_lo_demas() {
        for (va, sale) in [
            (
                "mira https://a.com/x?id=3&api_key=ABC123&v=2 ya",
                "mira https://a.com/x?id=3&api_key=•••&v=2 ya",
            ),
            (
                "https://a.com/#access_token=xyz",
                "https://a.com/#access_token=•••",
            ),
            ("ftp://ana:secreta@casa.es/f", "ftp://•••@casa.es/f"),
            ("clave «sk-ant-0123456789abcdef»", "clave «•••"),
            ("pixpin-chat:1:K7Q2M9XP::47474", "•••"),
            ("a\nsk-0123456789abcdef\nb", "a\n•••\nb"),
            // La primera «sk-» no es una clave; la segunda, si.
            ("sk-a/sk-0123456789abcdef", "•••"),
            ("risk-1:sk-0123456789abcdef", "risk-1:•••"),
            (
                "PINDESK://emparejar?v=1&c=K7Q2M9XMPA&h=10.0.0.5 y ya",
                "••• y ya",
            ),
            ("(pixpin://emparejar?c=K7Q2M9XMPA)", "(•••"),
            (
                "https://u:p@a.es/?pwd=uno&x=2&sig=dos",
                "https://•••@a.es/?pwd=•••&x=2&sig=•••",
            ),
        ] {
            assert_eq!(sin_claves(va), sale);
        }
    }

    #[test]
    fn a_la_medida_nada_se_mueve() {
        let t = "Reunión: https://zoom.us/j/123?pwd=áb3d a las 9";
        let s = sin_claves_a_la_medida(t);
        assert_eq!(s, "Reunión: https://zoom.us/j/123?pwd=***** a las 9");
        assert_eq!(s.len(), t.len());
        for t in ["pixpin-chat:1:K7Q2M9XP::47474 ñ", "ftp://a:ñ@b", "nada"] {
            assert_eq!(sin_claves_a_la_medida(t).len(), t.len(), "{t}");
        }
    }

    #[test]
    fn el_corte_no_deja_media_clave() {
        // Cortada donde ya no parece una: ni lo que quedaba.
        assert_eq!(principio_sin_claves("ñ sk-0123456789abcdef x", 9), "ñ •••");
        assert_eq!(
            principio_sin_claves("ftp://ana:secreta@casa.es", 13),
            "ftp://•••"
        );
        assert_eq!(
            principio_sin_claves("https://a.es/?token=abcdef", 22),
            "https://a.es/?token=•••"
        );
        // Lo de despues del corte no pinta nada.
        assert_eq!(
            principio_sin_claves("hola https://a.es/?token=x", 4),
            "hola"
        );
        assert_eq!(principio_sin_claves("añb", 2), "añ");
        assert_eq!(principio_sin_claves("corto", 99), "corto");
        let sin_fin = format!("http://a{}", "ñ".repeat(5000));
        assert_eq!(principio_sin_claves(&sin_fin, 10).chars().count(), 10);
    }

    #[test]
    fn lo_corriente_no_se_toca() {
        for t in [
            "",
            "hola",
            "https://a.com/buscar?q=token&p=2",
            "https://a.com/key=3/x",
            "https://a.com/x?key=",
            "sk-learn y ñandú",
            "risk-0123456789abcdef",
            "http://",
        ] {
            assert!(matches!(sin_claves(t), Cow::Borrowed(s) if s == t), "{t}");
        }
    }
}
