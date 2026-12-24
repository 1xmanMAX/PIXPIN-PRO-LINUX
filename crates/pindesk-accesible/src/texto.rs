//! **Moverse por lo escrito en una caja**, por letras, palabras, renglones o
//! entero: lo que pide un lector de pantalla para decir lo que hay bajo la
//! rayita. Posiciones en bytes, siempre en el borde de una letra.

/// De que tamano es el paso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unidad {
    Letra,
    Palabra,
    Renglon,
    Todo,
}

fn borde(t: &str, i: usize) -> usize {
    let mut i = i.min(t.len());
    while !t.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// Si en `i` empieza una unidad (o es el final).
fn empieza(t: &str, i: usize, u: Unidad) -> bool {
    if i == 0 || i >= t.len() {
        return true;
    }
    let antes = t[..i].chars().next_back();
    match u {
        Unidad::Letra => true,
        Unidad::Palabra => {
            let aqui = t[i..].chars().next();
            antes.is_some_and(char::is_whitespace) && !aqui.is_some_and(char::is_whitespace)
        }
        Unidad::Renglon => antes == Some('\n'),
        Unidad::Todo => false,
    }
}

/// El siguiente (o el anterior) principio de unidad desde `i`; `None` si ya
/// se esta en la punta.
pub fn paso(t: &str, i: usize, u: Unidad, delante: bool) -> Option<usize> {
    let mut i = borde(t, i);
    loop {
        i = if delante {
            i + t[i..].chars().next()?.len_utf8()
        } else {
            i - t[..i].chars().next_back()?.len_utf8()
        };
        if empieza(t, i, u) {
            return Some(i);
        }
    }
}

/// La unidad entera donde cae `i`: principio y final.
pub fn unidad_en(t: &str, i: usize, u: Unidad) -> (usize, usize) {
    let mut desde = borde(t, i);
    // Al final del todo, la ultima unidad; pero detras de un salto de linea
    // el renglon es el vacio de debajo.
    if desde == t.len() && !(u == Unidad::Renglon && t.ends_with('\n')) && u != Unidad::Letra {
        desde = t[..desde].char_indices().next_back().map_or(0, |(j, _)| j);
    }
    while !empieza(t, desde, u) {
        desde = t[..desde].char_indices().next_back().map_or(0, |(j, _)| j);
    }
    let hasta = paso(t, desde, u, true).unwrap_or(t.len());
    (desde, hasta)
}

/// `cuantos` pasos desde `i` (negativos, hacia atras): donde se acaba y
/// cuantos se dieron.
pub fn mover(t: &str, i: usize, u: Unidad, cuantos: i32) -> (usize, i32) {
    let mut en = borde(t, i);
    let mut dados = 0;
    while dados != cuantos {
        match paso(t, en, u, cuantos > 0) {
            Some(j) => en = j,
            None => break,
        }
        dados += cuantos.signum();
    }
    (en, dados)
}

/// **Lleva un trozo entero** `cuantos` unidades: uno vacio sigue vacio; uno
/// con algo dentro acaba abarcando una unidad entera, y nunca se queda
/// detras de la ultima. Da sus puntas y cuantos pasos se dieron.
pub fn mover_trozo(
    t: &str,
    (a, b): (usize, usize),
    u: Unidad,
    cuantos: i32,
) -> (usize, usize, i32) {
    if a == b {
        let (en, dados) = mover(t, a, u, cuantos);
        return (en, en, dados);
    }
    let (principio, _) = unidad_en(t, a, u);
    let (mut en, mut dados) = mover(t, principio, u, cuantos);
    if cuantos > 0 && en == t.len() {
        let ultima = match u {
            Unidad::Letra => paso(t, en, u, false).unwrap_or(0),
            _ => unidad_en(t, en, u).0,
        };
        if ultima != en {
            en = ultima;
            dados = (dados - 1).max(0);
        }
    }
    let (a, b) = unidad_en(t, en, u);
    (a, b, dados)
}

/// Donde esta `aguja` en `t[desde..hasta]`.
pub fn buscar(
    t: &str,
    (desde, hasta): (usize, usize),
    aguja: &str,
    atras: bool,
    sin_mayusculas: bool,
) -> Option<(usize, usize)> {
    let trozo = t.get(desde..hasta)?;
    if aguja.is_empty() {
        return None;
    }
    if !sin_mayusculas {
        let i = if atras {
            trozo.rfind(aguja)
        } else {
            trozo.find(aguja)
        }?;
        return Some((desde + i, desde + i + aguja.len()));
    }
    // Letra a letra: pasar a minusculas puede cambiar los bytes.
    let casa = |(i, _): (usize, char)| {
        let mut resto = trozo[i..].char_indices();
        for a in aguja.chars() {
            let (_, c) = resto.next()?;
            if !c.to_lowercase().eq(a.to_lowercase()) {
                return None;
            }
        }
        let fin = resto.next().map_or(trozo.len(), |(j, _)| i + j);
        Some((desde + i, desde + fin))
    };
    if atras {
        trozo.char_indices().rev().find_map(casa)
    } else {
        trozo.char_indices().find_map(casa)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const T: &str = "Hola, año nuevo\nadiós\n";

    #[test]
    fn se_anda_por_letras_palabras_y_renglones() {
        let trozo = |i, u| {
            let (a, b) = unidad_en(T, i, u);
            &T[a..b]
        };
        assert_eq!(trozo(7, Unidad::Letra), "ñ");
        assert_eq!(trozo(8, Unidad::Letra), "ñ"); // en medio de la letra
        assert_eq!(trozo(8, Unidad::Palabra), "año ");
        assert_eq!(trozo(0, Unidad::Renglon), "Hola, año nuevo\n");
        assert_eq!(trozo(T.len(), Unidad::Renglon), "");
        assert_eq!(trozo(T.len(), Unidad::Letra), "");
        assert_eq!(trozo(3, Unidad::Todo), T);
        assert_eq!(unidad_en("", 5, Unidad::Palabra), (0, 0));
    }

    #[test]
    fn mover_dice_cuantos_pasos_dio() {
        assert_eq!(mover(T, 0, Unidad::Palabra, 2), (11, 2));
        assert_eq!(mover(T, 0, Unidad::Palabra, -1), (0, 0));
        assert_eq!(mover(T, 0, Unidad::Renglon, 9), (T.len(), 2));
        assert_eq!(mover(T, T.len(), Unidad::Letra, -1), (T.len() - 1, -1));
        assert_eq!(mover("", 0, Unidad::Letra, i32::MAX), (0, 0));
        assert_eq!(mover("abc", 9999, Unidad::Todo, i32::MIN), (0, -1));
    }

    #[test]
    fn un_trozo_anda_de_unidad_en_unidad_y_se_para_en_la_ultima() {
        let t = "uno dos tres";
        let u = Unidad::Palabra;
        assert_eq!(mover_trozo(t, (0, 2), u, 1), (4, 8, 1));
        assert_eq!(mover_trozo(t, (4, 8), u, 9), (8, 12, 1));
        assert_eq!(mover_trozo(t, (8, 12), u, 1), (8, 12, 0));
        assert_eq!(mover_trozo(t, (8, 12), u, -9), (0, 4, -2));
        assert_eq!(mover_trozo("ab", (0, 1), Unidad::Letra, 5), (1, 2, 1));
        assert_eq!(mover_trozo("ab", (2, 2), Unidad::Letra, -1), (1, 1, -1));
        // El renglon vacio de detras de un salto tambien es uno.
        assert_eq!(mover_trozo("a\n", (0, 2), Unidad::Renglon, 1), (2, 2, 1));
    }

    #[test]
    fn buscar_en_los_dos_sentidos() {
        let todo = (0, T.len());
        assert_eq!(buscar(T, todo, "AÑO", false, true), Some((6, 10)));
        assert_eq!(buscar(T, todo, "AÑO", false, false), None);
        assert_eq!(buscar(T, todo, "o", true, false), Some((15, 16)));
        assert_eq!(buscar(T, (0, 9999), "o", true, false), None);
        assert_eq!(buscar(T, todo, "", true, true), None);
        assert_eq!(
            buscar(T, todo, "\n", true, true),
            Some((T.len() - 1, T.len()))
        );
    }
}
