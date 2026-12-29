//! **Buscar dentro del documento** (D9): la caja de Ctrl+F de cualquier
//! navegador, sobre el texto que el lector ya tiene.
//!
//! El movil no tiene esto todavia (es el punto 12 de su hoja de ruta), asi
//! que se copia lo que hace el buscador de un navegador, que es lo que el
//! usuario ya conoce: **sin distinguir mayusculas ni tildes** («arbol»
//! encuentra «Árbol»), todas las coincidencias marcadas, la actual mas
//! fuerte, «3 de 12», Intro/F3 a la siguiente y Mayus a la anterior, dando
//! la vuelta al llegar al final.
//!
//! Es puro a proposito: recibe textos y devuelve donde esta cada
//! coincidencia. El lector de Word y libros le pasa sus bloques ya
//! colocados y el de PDF el texto de cada pagina (`pindesk_pdf::texto`);
//! pintar y saltar es cosa de ellos.
//!
//! **Las posiciones van en letras (`char`), no en bytes**: un bloque con
//! acentos no puede partir una letra por la mitad. Quien pinta con
//! DirectWrite las pasa a UTF-16 con [`a_utf16`].

/// Donde esta una coincidencia: en que texto de la lista, y desde que letra
/// cuantas letras.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Coincidencia {
    pub texto: usize,
    pub inicio: usize,
    pub largo: usize,
}

/// Una letra tal como se compara: en minuscula y sin su tilde. Una letra da
/// siempre UNA letra, para que las posiciones del texto plegado sean las del
/// original sin llevar ninguna cuenta aparte.
///
/// La ñ se pliega a n como en el buscador de Chrome y Edge: quien teclea
/// «espana» en un teclado sin ñ espera encontrar «España».
pub fn plegar(c: char) -> char {
    if c.is_whitespace() {
        // El espacio duro de un Word y el tabulador cuentan como espacio: se
        // teclea un espacio y se espera encontrar la frase.
        return ' ';
    }
    let c = c.to_lowercase().next().unwrap_or(c);
    match c {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' | 'ā' => 'a',
        'é' | 'è' | 'ê' | 'ë' | 'ē' | 'ę' | 'ė' => 'e',
        'í' | 'ì' | 'î' | 'ï' | 'ī' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' => 'o',
        'ú' | 'ù' | 'û' | 'ü' | 'ū' => 'u',
        'ñ' | 'ń' => 'n',
        'ç' | 'ć' | 'č' => 'c',
        'ý' | 'ÿ' => 'y',
        'š' | 'ś' => 's',
        'ž' | 'ź' | 'ż' => 'z',
        // Las comillas y los guiones «tipograficos» de un Word frente a los
        // del teclado: se buscan con los del teclado.
        '\u{2018}' | '\u{2019}' | '\u{00B4}' => '\'',
        '\u{201C}' | '\u{201D}' | '\u{00AB}' | '\u{00BB}' => '"',
        '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}' => '-',
        otra => otra,
    }
}

/// Un texto como se compara, y de que letra del original sale cada una: las
/// tildes sueltas (`i` + U+0301) no cuentan. La ultima posicion es el final.
fn plegado(texto: &str) -> (Vec<char>, Vec<usize>) {
    let mut letras = Vec::with_capacity(texto.len());
    let mut de = Vec::with_capacity(texto.len() + 1);
    let mut n = 0;
    for c in texto.chars() {
        if !matches!(c, '\u{0300}'..='\u{036F}') {
            letras.push(plegar(c));
            de.push(n);
        }
        n += 1;
    }
    de.push(n);
    (letras, de)
}

/// Lo que separa palabras, ademas de los blancos.
fn separa(c: char) -> bool {
    c.is_whitespace() || "-.,:;_/\\()[]{}\"'«»“”‘’–—·•*|¿?¡!".contains(c)
}

/// **Lo que se busca, por palabras** (29-dic-2026, Android `BuscarPalabras`):
/// tienen que seguirse en el texto, en su orden, con cualquier blanco o
/// puntuacion en medio: «jr. mama ocllo» encuentra «Jr.Mama Ocllo».
///
/// - **Hace falta algo en medio**: «mama ocllo» no encuentra «mamaocllo».
///   Entre una letra y una cifra puede no haber nada: «R-10» encuentra «R10».
/// - **Entre cifras, lo escrito** (la coma y el punto son lo mismo): «2.57»
///   encuentra «2,57» y no «257».
/// - Lo que no es puntuacion (`%`, `²`…) cuenta como una letra. Si solo se
///   escriben signos, se buscan tal cual.
///
/// La misma regla que la del lector de PDF (`librerias/lector-pdf`,
/// `buscar.rs`): si cambia una, cambia la otra.
#[derive(Debug, Clone)]
pub struct Palabras {
    palabras: Vec<Vec<char>>,
    /// Lo que va antes de cada palabra menos la primera.
    entre: Vec<Entre>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Entre {
    Algo,
    LoQueSea,
    Tal(Vec<char>),
}

/// La puntuacion entre dos cifras, para compararla: los blancos en uno y la
/// coma hecha punto.
fn entre_cifras(s: &[char]) -> Vec<char> {
    let mut r: Vec<char> = Vec::new();
    for c in s {
        match c {
            ',' => r.push('.'),
            ' ' if r.last() == Some(&' ') => {}
            c => r.push(*c),
        }
    }
    r
}

/// Cuantos separadores hay al principio.
fn separadores(s: &[char]) -> usize {
    s.iter().take_while(|c| separa(**c)).count()
}

impl Palabras {
    /// `None` si no hay nada que buscar.
    pub fn nueva(consulta: &str) -> Option<Palabras> {
        let (q, _) = plegado(consulta.trim());
        if q.is_empty() {
            return None;
        }
        let mut a = Palabras {
            palabras: Vec::new(),
            entre: Vec::new(),
        };
        let mut resto = &q[separadores(&q)..];
        while !resto.is_empty() {
            let fin = resto.iter().position(|c| separa(*c)).unwrap_or(resto.len());
            let (palabra, cola) = resto.split_at(fin);
            a.palabras.push(palabra.to_vec());
            let medio = separadores(cola);
            if let (Some(x), Some(y)) = (palabra.last(), cola.get(medio)) {
                a.entre
                    .push(match (x.is_ascii_digit(), y.is_ascii_digit()) {
                        (true, true) => Entre::Tal(entre_cifras(&cola[..medio])),
                        (true, false) if y.is_alphabetic() => Entre::LoQueSea,
                        (false, true) if x.is_alphabetic() => Entre::LoQueSea,
                        _ => Entre::Algo,
                    });
            }
            resto = &cola[medio..];
        }
        if a.palabras.is_empty() {
            a.palabras.push(q);
        }
        Some(a)
    }

    /// Si empieza en `t[ini..]`, donde acaba.
    fn aqui(&self, t: &[char], ini: usize) -> Option<usize> {
        let primera = &self.palabras[0];
        if !t[ini..].starts_with(primera) {
            return None;
        }
        let mut fin = ini + primera.len();
        for (e, p) in self.entre.iter().zip(&self.palabras[1..]) {
            let medio = separadores(&t[fin..]);
            let vale = match e {
                Entre::Algo => medio > 0,
                Entre::LoQueSea => true,
                Entre::Tal(x) => entre_cifras(&t[fin..fin + medio]) == *x,
            };
            if !vale || !t[fin + medio..].starts_with(p) {
                return None;
            }
            fin += medio + p.len();
        }
        Some(fin)
    }

    /// Las veces que `texto` lo dice: desde que letra y cuantas, de izquierda
    /// a derecha y sin pisarse («aa» en «aaaa» son dos, como en el navegador).
    pub fn tramos(&self, texto: &str) -> Vec<(usize, usize)> {
        let mut v = Vec::new();
        // Donde no cabe no se pliega (los bytes nunca son menos que las letras).
        if texto.len() < self.palabras[0].len() {
            return v;
        }
        let (t, de) = plegado(texto);
        let mut i = 0;
        while i < t.len() {
            match self.aqui(&t, i) {
                Some(fin) => {
                    v.push((de[i], de[fin] - de[i]));
                    i = fin;
                }
                None => i += 1,
            }
        }
        v
    }

    /// Si `texto` lo dice.
    pub fn esta(&self, texto: &str) -> bool {
        !self.tramos(texto).is_empty()
    }
}

/// **Todas las coincidencias** de `consulta` en `textos` ([`Palabras`]), en
/// orden de lectura.
///
/// Una consulta vacia o solo de espacios no encuentra nada: marcar cada
/// espacio del libro no le sirve a nadie.
pub fn buscar<'a>(textos: impl IntoIterator<Item = &'a str>, consulta: &str) -> Vec<Coincidencia> {
    let Some(q) = Palabras::nueva(consulta) else {
        return Vec::new();
    };
    textos
        .into_iter()
        .enumerate()
        .flat_map(|(texto, t)| {
            q.tramos(t)
                .into_iter()
                .map(move |(inicio, largo)| Coincidencia {
                    texto,
                    inicio,
                    largo,
                })
        })
        .collect()
}

/// De una posicion en letras a una en unidades UTF-16 (lo que cuenta
/// DirectWrite). Mas alla del final da el largo entero.
pub fn a_utf16(texto: &str, letras: usize) -> usize {
    texto.chars().take(letras).map(char::len_utf16).sum()
}

/// **La busqueda en curso**: lo escrito, lo encontrado y cual es la actual.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Busqueda {
    pub consulta: String,
    pub coincidencias: Vec<Coincidencia>,
    pub actual: Option<usize>,
}

impl Busqueda {
    /// Vuelve a buscar con lo escrito ahora. La actual pasa a ser **la
    /// primera desde donde se esta leyendo** (`desde_texto`), como en el
    /// navegador: escribir no te manda al principio del libro.
    pub fn rehacer<'a>(&mut self, textos: impl IntoIterator<Item = &'a str>, desde_texto: usize) {
        self.coincidencias = buscar(textos, &self.consulta);
        self.actual = if self.coincidencias.is_empty() {
            None
        } else {
            Some(
                self.coincidencias
                    .iter()
                    .position(|c| c.texto >= desde_texto)
                    .unwrap_or(0),
            )
        };
    }

    /// A la siguiente, y del final vuelta a la primera.
    pub fn siguiente(&mut self) -> Option<Coincidencia> {
        let n = self.coincidencias.len();
        if n == 0 {
            return None;
        }
        let i = self.actual.map_or(0, |i| (i + 1) % n);
        self.actual = Some(i);
        self.coincidencias.get(i).copied()
    }

    /// A la anterior, y de la primera vuelta a la ultima.
    pub fn anterior(&mut self) -> Option<Coincidencia> {
        let n = self.coincidencias.len();
        if n == 0 {
            return None;
        }
        let i = self.actual.map_or(n - 1, |i| (i + n - 1) % n);
        self.actual = Some(i);
        self.coincidencias.get(i).copied()
    }

    pub fn la_actual(&self) -> Option<Coincidencia> {
        self.actual.and_then(|i| self.coincidencias.get(i).copied())
    }

    /// «3 de 12», contando desde uno. `None` sin coincidencias.
    pub fn cuenta(&self) -> Option<(usize, usize)> {
        Some((self.actual? + 1, self.coincidencias.len()))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_encuentra_sin_mirar_mayusculas_ni_tildes() {
        let textos = ["El Árbol de la ciencia", "un arbol", "ARBOLEDA"];
        let c = buscar(textos, "árbol");
        assert_eq!(c.len(), 3);
        assert_eq!(
            c[0],
            Coincidencia {
                texto: 0,
                inicio: 3,
                largo: 5
            }
        );
        assert_eq!(c[1].texto, 1);
        assert_eq!(
            c[2],
            Coincidencia {
                texto: 2,
                inicio: 0,
                largo: 5
            }
        );
        // Y al reves: escribir con tilde encuentra lo escrito sin ella.
        assert_eq!(buscar(["arbol"], "ÁRBOL").len(), 1);
    }

    #[test]
    fn la_enie_y_las_comillas_de_word_se_encuentran_con_el_teclado() {
        assert_eq!(buscar(["Viva España"], "espana").len(), 1);
        assert_eq!(buscar(["dijo \u{201C}hola\u{201D}"], "\"hola\"").len(), 1);
        assert_eq!(buscar(["2010\u{2013}2020"], "2010-2020").len(), 1);
        assert_eq!(buscar(["cien\u{00A0}euros"], "cien euros").len(), 1);
    }

    /// La misma tabla que `BuscarPalabrasTest` de Android y
    /// `tests/busqueda.rs` del lector de PDF.
    #[test]
    fn varias_palabras_sin_mirar_la_puntuacion_de_en_medio() {
        for (texto, busco, esta) in [
            ("Jr.Mama Ocllo: V-8", "Jr. mama ocllo", true),
            ("Jr.Mama Ocllo: V-8", "JR MAMÁ OCLLO", true),
            ("Jr.Mama Ocllo: V-8", "jr.", true),
            ("Jr.Mama Ocllo: V-8", "ocllo mama", false),
            ("Jr.Mama Ocllo: V-8", "ocllo v8", false),
            ("Jr.Mama Ocllo: V-8", "ocllo v 8", true),
            ("es ala", "sala", false),
            ("Mamaocllo", "mama ocllo", false),
            ("rampa R10", "R-10", true),
            ("Area: 2.57 m", "area 2,57", true),
            ("Area: 2.57 m", "257", false),
            ("Area: 257 m", "2.57", false),
            ("Area: 2 57 m", "2.57", false),
            ("junta 1-4", "1/4", false),
            ("mama mama ocllo", "mama ocllo", true),
            ("junta (a)", "()", false),
            ("al 50% de", "50%", true),
            ("al 50 de", "50%", false),
            ("TUBERÍA\nPRINCIPAL", "tuberia principal", true),
            ("tuberi\u{301}a", "TUBERÍA", true),
        ] {
            assert_eq!(
                !buscar([texto], busco).is_empty(),
                esta,
                "«{busco}» en «{texto}»"
            );
        }
        // Lo que se marca es lo del texto de verdad, tildes sueltas incluidas.
        let t = "La Tubería vieja; la TUBERI\u{301}A nueva";
        let letras: Vec<char> = t.chars().collect();
        let marcado: Vec<String> = buscar([t], "tubería")
            .iter()
            .map(|c| letras[c.inicio..c.inicio + c.largo].iter().collect())
            .collect();
        assert_eq!(marcado, ["Tubería", "TUBERI\u{301}A"]);
    }

    #[test]
    fn las_posiciones_son_letras_y_no_bytes() {
        // «ñ» son dos bytes: una posicion en bytes pondria la marca una
        // letra mas alla.
        let c = buscar(["año nuevo"], "nuevo");
        assert_eq!(c[0].inicio, 4);
        assert_eq!(a_utf16("año nuevo", 4), 4);
        // Un emoticono son dos unidades UTF-16: lo que va detras se corre.
        assert_eq!(a_utf16("🖼 imagen", 2), 3);
        assert_eq!(a_utf16("ab", 99), 2, "mas alla del final, el largo entero");
    }

    #[test]
    fn las_coincidencias_no_se_pisan() {
        assert_eq!(buscar(["aaaa"], "aa").len(), 2);
        assert_eq!(buscar(["aaa"], "aa").len(), 1);
    }

    #[test]
    fn nada_escrito_o_nada_parecido_no_encuentra_nada() {
        assert!(buscar(["hola"], "").is_empty());
        assert!(buscar(["hola que tal"], "   ").is_empty());
        assert!(buscar(["hola"], "adios").is_empty());
        assert!(
            buscar(["ho"], "hola").is_empty(),
            "una aguja mas larga que el texto"
        );
        let vacio: [&str; 0] = [];
        assert!(buscar(vacio, "hola").is_empty());
    }

    #[test]
    fn siguiente_y_anterior_dan_la_vuelta() {
        let textos = ["uno x", "dos x", "tres x"];
        let mut b = Busqueda {
            consulta: "x".into(),
            ..Default::default()
        };
        b.rehacer(textos, 0);
        assert_eq!(b.cuenta(), Some((1, 3)));
        assert_eq!(b.siguiente().map(|c| c.texto), Some(1));
        assert_eq!(b.siguiente().map(|c| c.texto), Some(2));
        assert_eq!(
            b.siguiente().map(|c| c.texto),
            Some(0),
            "del final a la primera"
        );
        assert_eq!(
            b.anterior().map(|c| c.texto),
            Some(2),
            "de la primera a la ultima"
        );
        assert_eq!(b.cuenta(), Some((3, 3)));
    }

    #[test]
    fn al_escribir_la_actual_es_la_primera_desde_donde_se_lee() {
        let textos = ["x", "nada", "x", "x"];
        let mut b = Busqueda {
            consulta: "x".into(),
            ..Default::default()
        };
        b.rehacer(textos, 1);
        assert_eq!(b.la_actual().map(|c| c.texto), Some(2));
        // Leyendo pasada la ultima, se vuelve a la primera.
        b.rehacer(textos, 9);
        assert_eq!(b.la_actual().map(|c| c.texto), Some(0));
    }

    #[test]
    fn sin_coincidencias_no_hay_actual_ni_cuenta_ni_salto() {
        let mut b = Busqueda {
            consulta: "zzz".into(),
            ..Default::default()
        };
        b.rehacer(["hola"], 0);
        assert_eq!(b.cuenta(), None);
        assert_eq!(b.siguiente(), None);
        assert_eq!(b.anterior(), None);
    }

    #[test]
    fn buscar_en_un_libro_grande_es_rapido() {
        // Un libro de unas 400 paginas: dos millones de letras.
        let parrafo = "En un lugar de la Mancha, de cuyo nombre no quiero acordarme, no ha mucho tiempo que vivía un hidalgo. ";
        let textos: Vec<String> = (0..20_000).map(|_| parrafo.to_string()).collect();
        let t0 = std::time::Instant::now();
        let c = buscar(textos.iter().map(String::as_str), "hidalgo");
        let ms = t0.elapsed().as_millis();
        assert_eq!(c.len(), 20_000);
        eprintln!("buscar en {} letras: {ms} ms", parrafo.len() * 20_000);
        // En modo de pruebas (sin optimizar) y en la maquina suelo sigue
        // siendo una pulsacion: se comprueba holgado.
        assert!(ms < 3000, "{ms} ms");
    }
}
