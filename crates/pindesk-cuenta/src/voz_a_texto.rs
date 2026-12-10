//! **Voz a texto por el servidor** (Android `83401814`, `7ba3cbcd`,
//! `7830ab7b`; `servidor/pindesk/src/voz.mjs`): en la llamada con IA, la
//! frase del usuario (WAV a 16 kHz mono) va al servidor de PinDesk con la
//! sesion de la cuenta y vuelve su texto (Whisper en Groq). **La clave de
//! Groq solo vive en el servidor**: aqui no hay ninguna.
//!
//! - `GET /v1/voz-a-texto` (Bearer) → `{"configurada", "permitida",
//!   "modelo", "modo", "cupo"}`: si hay con que, sin gastar nada. Se
//!   pregunta al contestar; sin su «si» la nube no es de fiar.
//! - **La voz por persona** (Android `03173ea3`, el servidor): la funcion
//!   [`ids::VOZ_NUBE`](crate::ids::VOZ_NUBE) del catalogo y el modo de cada
//!   uno en el panel (plan, ilimitado, limitado o solo de pago) con su modelo
//!   de Whisper. Sin permiso, el GET dice `configurada: false`, `permitida:
//!   false` y su `error` (`voz_no_permitida`, `voz_solo_pago`); el POST, 403
//!   con ese error, o 429 `cupo_de_voz_agotado`. Lo lee
//!   `pindesk_voz::llamada::oido::{EstadoDelServidor, SinNube}`: se le dice
//!   al usuario una vez y se oye con lo del PC. Si el catalogo firmado se la
//!   quito a esta cuenta, ni se pregunta ([`hay_sesion`]).
//! - `POST /v1/voz-a-texto` (Bearer, `audio/wav`, `x-pindesk-idioma` y, si
//!   hay, `x-pindesk-pista`) → `{"texto"}`. Topes del servidor: 30 s y
//!   1,1 MB.
//! - **La pista de vocabulario** (Android `d7efdc36`, `PistaDeVoz`): los
//!   nombres que pueden salir (chats, documentos, «Canvas», «Revit»…) para
//!   que Whisper los escriba bien; el servidor la pasa como `prompt`. Va
//!   codificada como URL (las cabeceras no llevan tildes), sin caracteres
//!   de control y como mucho [`MAX_PISTA`] letras.
//! - **Dos idiomas a la vez** (Android `49ee1085`): con `x-pindesk-idiomas:
//!   es,en` ([`cabecera_de_idiomas`]) el servidor no fuerza `language`
//!   (Whisper detecta) y pone un ejemplo mezclado delante de la pista.
//!   `x-pindesk-idioma` sigue con el primero, para un servidor que aun no
//!   sabe de dos; uno viejo la ignora.
//!
//! Lo que contestan lo leen `pindesk_voz::llamada::oido::{leer_estado,
//! leer_texto}`. Bloquea: llamarlo desde un hilo de fondo.

use pindesk_ia::nube::http::{self, Fallo as FalloHttp};

/// La ruta del servidor.
pub const RUTA: &str = "/v1/voz-a-texto";
/// Lo mas que se manda: el tope del servidor.
pub const MAXIMO_BYTES: usize = 1_100_000;

/// Por que no salio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fallo {
    /// Sin servidor, sin cuenta o sin el asistente: no se puede.
    SinSesion,
    /// Sin red o el servidor no contesta.
    SinRed(String),
    /// El servidor dijo que no, con su codigo y su cuerpo.
    Servidor { codigo: u32, cuerpo: String },
}

impl std::fmt::Display for Fallo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fallo::SinSesion => f.write_str("sin sesión de PinDesk"),
            Fallo::SinRed(e) => write!(f, "sin conexión: {e}"),
            Fallo::Servidor { codigo, cuerpo } => {
                write!(
                    f,
                    "el servidor dijo {codigo}: {}",
                    cuerpo.chars().take(160).collect::<String>()
                )
            }
        }
    }
}

fn de_http(f: FalloHttp) -> Fallo {
    match f {
        FalloHttp::Red(e) => Fallo::SinRed(e),
        FalloHttp::Http { codigo, cuerpo, .. } => Fallo::Servidor { codigo, cuerpo },
    }
}

fn sesion() -> Result<(&'static str, String), Fallo> {
    crate::asistente_por_el_servidor().ok_or(Fallo::SinSesion)
}

/// Si se puede preguntar (hay servidor, cuenta, asistente y la voz en la
/// nube no se le quito en el catalogo).
pub fn hay_sesion() -> bool {
    crate::asistente_por_el_servidor().is_some() && crate::puede(crate::ids::VOZ_NUBE)
}

/// **¿Hay voz a texto?** El JSON de `GET /v1/voz-a-texto`, tal cual.
pub fn estado() -> Result<String, Fallo> {
    let (servidor, sesion) = sesion()?;
    let r = http::pedir(
        "GET",
        &format!("{}{RUTA}", servidor.trim_end_matches('/')),
        &[
            ("Authorization", format!("Bearer {sesion}")),
            ("Accept", "application/json".to_string()),
        ],
        &[],
        64 * 1024,
    )
    .map_err(de_http)?;
    Ok(String::from_utf8_lossy(&r.cuerpo).into_owned())
}

/// Lo mas larga que va la pista (el servidor corta en 400).
pub const MAX_PISTA: usize = 400;

/// **La pista como va en la cabecera**: sin caracteres de control, como
/// mucho [`MAX_PISTA`] letras y codificada como URL (`%20` para el
/// espacio). `None` si queda vacia.
pub fn cabecera_de_pista(pista: &str) -> Option<String> {
    let limpia: String = pista
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_PISTA)
        .collect();
    if limpia.is_empty() {
        return None;
    }
    let mut r = String::with_capacity(limpia.len() * 3);
    for b in limpia.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            r.push(b as char);
        } else {
            r.push_str(&format!("%{b:02X}"));
        }
    }
    Some(r)
}

/// **Una frase a texto**: `wav` (16 kHz mono) en el idioma `idioma` (dos
/// letras). El JSON de la respuesta, tal cual.
pub fn transcribir(wav: &[u8], idioma: &str) -> Result<String, Fallo> {
    transcribir_con_pista(wav, idioma, None)
}

/// [`transcribir`] con **la pista de vocabulario** (ver arriba).
pub fn transcribir_con_pista(
    wav: &[u8],
    idioma: &str,
    pista: Option<&str>,
) -> Result<String, Fallo> {
    transcribir_en(wav, idioma, pista, &[])
}

/// **`x-pindesk-idiomas`**: los codigos de dos letras, sin repetir y tres
/// como mucho (lo que acepta el servidor), o `None` con menos de dos.
pub fn cabecera_de_idiomas(idiomas: &[&str]) -> Option<String> {
    let mut v: Vec<String> = Vec::new();
    for i in idiomas {
        let c: String = i
            .trim()
            .chars()
            .take_while(char::is_ascii_alphabetic)
            .collect::<String>()
            .to_ascii_lowercase();
        if c.len() == 2 && !v.contains(&c) {
            v.push(c);
        }
        if v.len() == 3 {
            break;
        }
    }
    (v.len() >= 2).then(|| v.join(","))
}

/// [`transcribir_con_pista`] con **los idiomas que habla** (`idiomas`: el
/// primero y el segundo; con uno o ninguno, como siempre).
pub fn transcribir_en(
    wav: &[u8],
    idioma: &str,
    pista: Option<&str>,
    idiomas: &[&str],
) -> Result<String, Fallo> {
    let (servidor, sesion) = sesion()?;
    if wav.len() > MAXIMO_BYTES {
        return Err(Fallo::Servidor {
            codigo: 413,
            cuerpo: "audio_demasiado_largo".into(),
        });
    }
    let idioma: String = idioma
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .take(2)
        .collect::<String>()
        .to_ascii_lowercase();
    let mut cabeceras = vec![
        ("Authorization", format!("Bearer {sesion}")),
        ("Content-Type", "audio/wav".to_string()),
        ("Accept", "application/json".to_string()),
        ("x-pindesk-idioma", idioma),
    ];
    if let Some(p) = pista.and_then(cabecera_de_pista) {
        cabeceras.push(("x-pindesk-pista", p));
    }
    if let Some(i) = cabecera_de_idiomas(idiomas) {
        cabeceras.push(("x-pindesk-idiomas", i));
    }
    let r = http::pedir(
        "POST",
        &format!("{}{RUTA}", servidor.trim_end_matches('/')),
        &cabeceras,
        wav,
        256 * 1024,
    )
    .map_err(de_http)?;
    Ok(String::from_utf8_lossy(&r.cuerpo).into_owned())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_idiomas_van_en_dos_letras_sin_repetir_y_solo_si_son_dos() {
        assert_eq!(cabecera_de_idiomas(&["es", "en"]).as_deref(), Some("es,en"));
        assert_eq!(
            cabecera_de_idiomas(&["es-PE", "EN-us", "es"]).as_deref(),
            Some("es,en")
        );
        assert_eq!(
            cabecera_de_idiomas(&["es", "en", "fr", "de"]).as_deref(),
            Some("es,en,fr")
        );
        assert_eq!(cabecera_de_idiomas(&["es"]), None);
        assert_eq!(cabecera_de_idiomas(&["es", "../x", "1"]), None);
        assert_eq!(cabecera_de_idiomas(&[]), None);
    }

    #[test]
    fn la_pista_va_limpia_y_codificada_como_url() {
        assert_eq!(
            cabecera_de_pista("Canvas, plano\nde  Juliaca").as_deref(),
            Some("Canvas%2C%20plano%20de%20Juliaca")
        );
        assert_eq!(
            cabecera_de_pista("cimentación").as_deref(),
            Some("cimentaci%C3%B3n")
        );
        assert_eq!(cabecera_de_pista(" \t\n"), None);
        let larga = "a".repeat(MAX_PISTA + 50);
        assert_eq!(cabecera_de_pista(&larga).unwrap().len(), MAX_PISTA);
    }
}
