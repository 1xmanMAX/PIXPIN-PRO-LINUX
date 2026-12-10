//! **Los textos del instalador, en el idioma de Windows.**
//!
//! Salen del catalogo de la app (`crates/pindesk-store/i18n/<idioma>/main.ftl`,
//! las claves `instalador-*`): build.rs las copia al compilar, asi que se
//! traducen y se comprueban como todas (`herramientas/idiomas.py`). Sin
//! Fluent: son frases de una linea con, como mucho, `{ $variable }`, que se
//! sustituye aqui. La red es la de la app: el idioma, despues ingles y
//! despues español; y el idioma sale del locale de Windows con las mismas
//! reglas que `pindesk_store::idioma` (un idioma sin catalogo, ingles).

include!(concat!(env!("OUT_DIR"), "/textos.rs"));

/// Las claves que usa el instalador (sin `instalador-`). Una prueba mira que
/// esten en los catorce catalogos.
pub const CLAVES: [&str; 28] = [
    "titulo",
    "subtitulo",
    "escritorio",
    "instalar",
    "cerrar",
    "reintentar",
    "abrir",
    "paso-cerrando",
    "paso-copiando",
    "paso-accesos",
    "listo",
    "listo-detalle",
    "fallo",
    "fallo-sin-carga",
    "fallo-rota",
    "fallo-en-uso",
    "fallo-disco",
    "desinstalar-titulo",
    "desinstalar-detalle",
    "borrar-datos",
    "desinstalar",
    "paso-quitando",
    "desinstalado",
    "desinstalado-detalle",
    "desinstalado-datos",
    "fallo-desinstalar",
    "acceso",
    "acceso-plantillas",
];

/// La etiqueta del catalogo (`es-ES`, `zh-CN`...) para un locale de Windows
/// o POSIX (`es-MX`, `zh-Hans-CN`, `pt_PT`). Como
/// `pindesk_store::idioma::idioma_del_locale`.
pub fn etiqueta_del_locale(locale: &str) -> &'static str {
    let primera = locale
        .split(['-', '_', '.', '@'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match primera.as_str() {
        "es" => "es-ES",
        "en" => "en-US",
        "zh" => "zh-CN",
        "hi" => "hi-IN",
        "ar" => "ar-SA",
        "pt" => "pt-BR",
        "fr" => "fr-FR",
        "de" => "de-DE",
        "ja" => "ja-JP",
        "ru" => "ru-RU",
        "ko" => "ko-KR",
        "it" => "it-IT",
        "id" | "in" => "id-ID",
        "tr" => "tr-TR",
        _ => "en-US",
    }
}

/// Los textos en un idioma.
#[derive(Debug, Clone, Copy)]
pub struct Textos {
    etiqueta: &'static str,
}

impl Textos {
    pub fn de_locale(locale: &str) -> Textos {
        Textos {
            etiqueta: etiqueta_del_locale(locale),
        }
    }

    pub fn etiqueta(&self) -> &'static str {
        self.etiqueta
    }

    /// El arabe se lee de derecha a izquierda.
    pub fn de_derecha_a_izquierda(&self) -> bool {
        self.etiqueta == "ar-SA"
    }

    fn buscar(etiqueta: &str, clave: &str) -> Option<&'static str> {
        CATALOGOS
            .iter()
            .find(|(e, _)| *e == etiqueta)
            .and_then(|(_, textos)| textos.iter().find(|(k, _)| *k == clave))
            .map(|(_, v)| *v)
    }

    /// El texto de `clave` (sin `instalador-`): el del idioma, el ingles o
    /// el español. Si no esta en ninguno, la clave (nunca un hueco).
    pub fn t(&self, clave: &str) -> String {
        [self.etiqueta, "en-US", "es-ES"]
            .into_iter()
            .find_map(|e| Self::buscar(e, clave))
            .map(str::to_string)
            .unwrap_or_else(|| format!("instalador-{clave}"))
    }

    /// [`Textos::t`] con sus `{ $variable }` puestas.
    pub fn con(&self, clave: &str, variables: &[(&str, &str)]) -> String {
        sustituir(&self.t(clave), variables)
    }
}

/// Pone cada `{ $nombre }` (con o sin espacios) de `texto`.
pub fn sustituir(texto: &str, variables: &[(&str, &str)]) -> String {
    let mut s = texto.to_string();
    for (nombre, valor) in variables {
        for forma in [
            format!("{{ ${nombre} }}"),
            format!("{{${nombre}}}"),
            format!("{{ ${nombre}}}"),
            format!("{{${nombre} }}"),
        ] {
            s = s.replace(&forma, valor);
        }
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_catorce_tienen_todos_los_textos() {
        assert_eq!(CATALOGOS.len(), 14);
        for (etiqueta, textos) in CATALOGOS {
            for clave in CLAVES {
                assert!(
                    textos
                        .iter()
                        .any(|(k, v)| *k == clave && !v.trim().is_empty()),
                    "falta instalador-{clave} en {etiqueta}"
                );
            }
            // Y ninguno sobra (una clave que el instalador ya no usa).
            for (k, _) in textos.iter() {
                assert!(CLAVES.contains(k), "instalador-{k} en {etiqueta} no se usa");
            }
        }
    }

    #[test]
    fn el_idioma_sale_del_locale_de_windows() {
        assert_eq!(etiqueta_del_locale("es-MX"), "es-ES");
        assert_eq!(etiqueta_del_locale("zh-Hans-CN"), "zh-CN");
        assert_eq!(etiqueta_del_locale("pt_PT"), "pt-BR");
        assert_eq!(etiqueta_del_locale("in-ID"), "id-ID");
        assert_eq!(etiqueta_del_locale("nl-NL"), "en-US");
        assert_eq!(etiqueta_del_locale(""), "en-US");
        assert!(Textos::de_locale("ar-EG").de_derecha_a_izquierda());
        assert!(!Textos::de_locale("fr-FR").de_derecha_a_izquierda());
    }

    #[test]
    fn las_variables_se_ponen() {
        let es = Textos::de_locale("es-ES");
        assert_eq!(
            es.con("titulo", &[("version", "0.23.0")]),
            "Instalar PinDesk 0.23.0"
        );
        let en = Textos::de_locale("en-GB");
        assert_eq!(
            en.con("titulo", &[("version", "1.0")]),
            "Install PinDesk 1.0"
        );
        assert_eq!(sustituir("a {$x} b { $x }", &[("x", "1")]), "a 1 b 1");
        // Ninguna traduccion se deja una variable sin poner.
        for (etiqueta, _) in CATALOGOS {
            let t = Textos { etiqueta };
            for clave in CLAVES {
                let s = t.con(
                    clave,
                    &[
                        ("version", "1"),
                        ("archivo", "a"),
                        ("carpeta", "c"),
                        ("motivo", "m"),
                    ],
                );
                assert!(
                    !s.contains('{') && !s.contains('$'),
                    "{etiqueta} {clave}: {s}"
                );
            }
        }
        // Una clave que no esta se ve como clave, no como hueco.
        assert_eq!(es.t("no-existe"), "instalador-no-existe");
    }
}
