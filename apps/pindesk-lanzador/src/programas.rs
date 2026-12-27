//! **Los programas del equipo en «Buscar en PinDesk»** (Android,
//! `AppsDelBuscador`; el usuario, 8-dic-2026: «quiero que tambien busque por
//! las apps»). Aqui, como se encuentran y en que orden salen; la lista la da
//! Windows (`pindesk_shell::programas`). El plugin de Flow no los usa: Flow
//! ya busca programas.
//!
//! Casa sin tildes ni mayusculas por el nombre del menu Inicio: igual, al
//! principio, al principio de una palabra («maps» → «Google Maps»), por
//! iniciales («vsc» → «Visual Studio Code», «pp» → «PowerPoint») o dentro. Lo
//! de buscar por el paquete de Android no se trae: el identificador de
//! Windows es una ruta o una clave que nadie teclea.

use crate::normalizar::normalizar;
use crate::resultados::{Accion, Resultado, glifo};
use std::collections::BTreeMap;

/// Un programa que se puede abrir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Programa {
    pub nombre: String,
    /// Con lo que Windows lo abre (su AppUserModelID en `shell:AppsFolder`).
    pub id: String,
    plegado: String,
    iniciales: String,
    /// Contando las mayusculas pegadas: «PowerPoint» → «pp».
    iniciales_pegadas: String,
}

pub const IGUAL: u32 = 100;
pub const PRINCIPIO: u32 = 90;
pub const PALABRA: u32 = 80;
pub const INICIALES: u32 = 70;
pub const DENTRO: u32 = 50;
/// Desde aqui la coincidencia es fuerte.
pub const FUERTE: u32 = INICIALES;
/// Cuantos salen como mucho en «Todo» (en su pestana, todos).
pub const EN_TODO: usize = 5;

/// Delante de su identificador, para `ShellExecute`.
pub const CARPETA: &str = r"shell:AppsFolder\";
/// Como empieza la clave de su resultado.
pub const CLAVE: &str = "programa/";

fn iniciales(nombre: &str, pegadas: bool) -> String {
    let mut s = String::new();
    let mut anterior: Option<char> = None;
    for c in nombre.chars() {
        let empieza = c.is_alphanumeric()
            && anterior.is_none_or(|a| {
                !a.is_alphanumeric() || (pegadas && c.is_uppercase() && a.is_lowercase())
            });
        if empieza {
            s.push(c);
        }
        anterior = Some(c);
    }
    normalizar(&s)
}

fn empieza_palabra(texto: &str, q: &str) -> bool {
    texto.match_indices(q).any(|(i, _)| {
        texto[..i]
            .chars()
            .next_back()
            .is_none_or(|a| !a.is_alphanumeric())
    })
}

impl Programa {
    pub fn nuevo(nombre: &str, id: &str) -> Programa {
        Programa {
            plegado: normalizar(nombre.trim()),
            iniciales: iniciales(nombre, false),
            iniciales_pegadas: iniciales(nombre, true),
            nombre: nombre.trim().to_string(),
            id: id.to_string(),
        }
    }

    /// Cuanto vale para `consulta`. 0: no casa.
    pub fn puntuar(&self, consulta: &str) -> u32 {
        let q = normalizar(&consulta.split_whitespace().collect::<Vec<_>>().join(" "));
        if q.is_empty() {
            return 0;
        }
        let e = self.plegado.as_str();
        if e == q {
            return IGUAL;
        }
        if e.starts_with(&q) {
            return PRINCIPIO;
        }
        if empieza_palabra(e, &q) {
            return PALABRA;
        }
        // Una letra sola, solo al principio: si no, «m» traeria media lista.
        if q.chars().count() < 2 {
            return 0;
        }
        if !q.contains(' ')
            && (self.iniciales.starts_with(&q) || self.iniciales_pegadas.starts_with(&q))
        {
            return INICIALES;
        }
        if e.contains(&q) {
            return DENTRO;
        }
        let palabras: Vec<&str> = q.split(' ').collect();
        if palabras.len() > 1 {
            if palabras.iter().all(|p| empieza_palabra(e, p)) {
                return PALABRA;
            }
            if palabras.iter().all(|p| e.contains(p)) {
                return DENTRO;
            }
        }
        0
    }

    /// Su fila en el buscador. `que_es`: «Programa», en el idioma de la app.
    pub fn resultado(&self, que_es: &str) -> Resultado {
        let abrir = format!("{CARPETA}{}", self.id);
        let mut r = Resultado::nuevo(
            &self.nombre,
            que_es,
            glifo::WINDOWS,
            Accion::Windows(abrir.clone()),
        );
        r.icono = Some(abrir);
        r.clave = Some(format!("{CLAVE}{}", self.id));
        r
    }
}

/// Los que casan, del mejor al peor, con sus puntos. `veces`: cuantas se
/// abrio cada uno desde el buscador (por su id): entre iguales, el mas
/// abierto primero.
pub fn buscar<'a>(
    programas: &'a [Programa],
    consulta: &str,
    veces: &BTreeMap<String, u32>,
) -> Vec<(&'a Programa, u32)> {
    let mut v: Vec<(&Programa, u32)> = programas
        .iter()
        .map(|p| (p, p.puntuar(consulta)))
        .filter(|(_, n)| *n > 0)
        .collect();
    v.sort_by(|(a, na), (b, nb)| {
        nb.cmp(na)
            .then_with(|| usado(veces, b).cmp(&usado(veces, a)))
            .then_with(|| a.plegado.cmp(&b.plegado))
    });
    v
}

/// Sin escribir, en su pestana: todos, los mas abiertos primero.
pub fn todos<'a>(programas: &'a [Programa], veces: &BTreeMap<String, u32>) -> Vec<&'a Programa> {
    let mut v: Vec<&Programa> = programas.iter().collect();
    v.sort_by(|a, b| {
        usado(veces, b)
            .cmp(&usado(veces, a))
            .then_with(|| a.plegado.cmp(&b.plegado))
    });
    v
}

fn usado(veces: &BTreeMap<String, u32>, p: &Programa) -> u32 {
    veces.get(&p.id).copied().unwrap_or(0)
}

/// Si los programas hallados van delante de lo de PinDesk: solo con una
/// coincidencia fuerte y si lo primero de PinDesk (`mejor`, su titulo) no
/// empieza ya por lo escrito. En el movil van delante siempre que es fuerte;
/// aqui Intro abre lo primero, y «chat» tiene que seguir abriendo el chat y
/// no ChatGPT.
pub fn van_delante(puntos: u32, consulta: &str, mejor: Option<&str>) -> bool {
    puntos >= FUERTE
        && mejor.is_none_or(|t| !normalizar(t).starts_with(&normalizar(consulta.trim())))
}

/// Los que el menu Inicio ensena pero no son programas que abrir: los
/// desinstaladores y los enlaces a paginas web.
pub fn estorba(nombre: &str, id: &str) -> bool {
    let n = normalizar(nombre);
    let i = id.to_lowercase();
    n.trim().is_empty()
        || i.starts_with("http://")
        || i.starts_with("https://")
        || ["uninstall", "desinstalar", "deinstall", "desinstaller"]
            .iter()
            .any(|p| empieza_palabra(&n, p))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn p(n: &str) -> Programa {
        Programa::nuevo(n, n)
    }

    #[test]
    fn se_encuentra_por_el_principio_la_palabra_las_iniciales_o_dentro() {
        for (nombre, q, puntos) in [
            ("Mapas", "mapas", IGUAL),
            ("Mapas", "ma", PRINCIPIO),
            ("Google Maps", "maps", PALABRA),
            ("Visual Studio Code", "vsc", INICIALES),
            ("PowerPoint", "pp", INICIALES),
            ("Mapas", "apa", DENTRO),
            ("Cálculo de áreas", "areas", PALABRA),
            ("Visual Studio Code", "code visual", PALABRA),
            ("Visual Studio Code", "ode sual", DENTRO),
            // Caso negativo.
            ("Mapas", "p", 0),
            ("Mapas", "xyz", 0),
            ("Mapas", "  ", 0),
        ] {
            assert_eq!(p(nombre).puntuar(q), puntos, "{nombre} / {q}");
        }
    }

    #[test]
    fn entre_iguales_primero_el_que_mas_se_abre() {
        let v = [p("Word"), p("WordPad"), p("Excel")];
        let nada = BTreeMap::new();
        let nombres = |veces: &BTreeMap<String, u32>, q: &str| -> Vec<String> {
            buscar(&v, q, veces)
                .iter()
                .map(|(x, _)| x.nombre.clone())
                .collect()
        };
        assert_eq!(nombres(&nada, "wo"), ["Word", "WordPad"]);
        let veces = BTreeMap::from([("WordPad".to_string(), 3)]);
        assert_eq!(nombres(&veces, "wo"), ["WordPad", "Word"]);
        // Igual al nombre gana aunque se abra menos.
        assert_eq!(nombres(&veces, "word"), ["Word", "WordPad"]);
        let todos: Vec<&str> = todos(&v, &veces)
            .iter()
            .map(|x| x.nombre.as_str())
            .collect();
        assert_eq!(todos, ["WordPad", "Excel", "Word"]);
    }

    #[test]
    fn solo_van_delante_si_lo_de_pindesk_no_se_llama_asi() {
        assert!(van_delante(PRINCIPIO, "word", Some("Apuntar tarea: word")));
        assert!(van_delante(PRINCIPIO, "word", None));
        assert!(!van_delante(PRINCIPIO, "chat", Some("Chat de la obra")));
        assert!(!van_delante(DENTRO, "ord", None));
    }

    #[test]
    fn los_desinstaladores_y_las_webs_no_son_programas() {
        assert!(estorba("Uninstall 7-Zip", "x"));
        assert!(estorba("Desinstalar Foo", "x"));
        assert!(estorba("Ayuda", "https://ejemplo.com"));
        assert!(estorba("  ", "x"));
        assert!(!estorba("7-Zip File Manager", "7zFM"));
    }

    #[test]
    fn su_fila_abre_el_programa_y_vuelve_de_los_recientes() {
        let r = p("Word").resultado("Programa");
        assert_eq!(r.clave.as_deref(), Some("programa/Word"));
        assert_eq!(r.accion, Accion::Windows(r"shell:AppsFolder\Word".into()));
        assert_eq!(Accion::de_valor(&r.accion.a_valor()), Some(r.accion));
    }
}
