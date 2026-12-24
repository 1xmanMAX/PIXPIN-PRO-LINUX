//! **Un OBJ como modelo 3D** (Android, `motor/LectorObj.kt`): el formato que
//! abre y exporta cualquier programa (SketchUp, Blender, Rhino, Revit con
//! complementos).
//!
//! - OBJ va con la `y` hacia arriba y el visor con la `z`: `(x, y, z)` del
//!   archivo cae en `(x, −z, y)`. Se suponen metros.
//! - Cada `o` o `g` es un elemento, con su nombre.
//! - **Los colores** son los `Kd` (con su `d` o su `Tr`) del `.mtl` que pide,
//!   si esta a su lado; si no, uno de la paleta por material.
//!
//! Un OBJ es un archivo de fuera: se lee renglon a renglon con topes
//! ([`Topes`]) de tamano, de renglon, de vertices y de triangulos. Al llegar
//! al de triangulos se ensena lo leido, como en el movil; lo que no se
//! entiende se salta. `.obj` es tambien el objeto de un compilador: se nota
//! en que no es texto y se dice.

use std::collections::HashMap;
use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};

use pindesk_cad::modelo3d::{Constructor3d, Modelo3d, aristas_vivas};

/// Hasta donde se lee.
#[derive(Debug, Clone, Copy)]
struct Topes {
    bytes: u64,
    /// Lo mas largo de un renglon (con sus continuaciones).
    renglon: usize,
    vertices: usize,
    triangulos: usize,
    /// Los elementos: de ahi en adelante van todos al ultimo.
    piezas: usize,
}

const TOPES: Topes = Topes {
    bytes: 1 << 30,
    renglon: 1 << 20,
    vertices: 20_000_000,
    // El de Android (`LectorIfc.TOPE_DE_TRIANGULOS`).
    triangulos: 1_500_000,
    piezas: 100_000,
};
const TOPE_MTL: u64 = 16 << 20;
/// Mas lejos que esto del cero no es una medida: el numero esta roto.
const LEJOS: f64 = 1e10;
/// A partir de aqui un poligono se reparte en abanico: cortarle las orejas
/// crece con el cuadrado de sus lados.
const LADOS_CON_OREJAS: usize = 512;
/// Donde dobla mas que esto hay arista (y la luz no se suaviza).
const DOBLEZ: f32 = 30.0;

/// Los colores de los materiales sin `.mtl` (los del movil).
const PALETA: [u32; 6] = [0xD9D4CB, 0xA8B3BF, 0xBFA58A, 0x9FB59A, 0xC9B8D6, 0xD6C38F];
const SIN_MATERIAL: u32 = 0xC8C8C8;

type Color = [f32; 4];

fn de_rgb(c: u32) -> Color {
    let v = |s: u32| (c >> s & 0xff) as f32 / 255.0;
    [v(16), v(8), v(0), 1.0]
}

/// Si es un OBJ por su extension.
pub fn es_obj(ruta: &Path) -> bool {
    super::extension(ruta) == "obj"
}

/// Lee el OBJ de `ruta` con los colores de su `.mtl`, si esta al lado.
pub fn convertir(ruta: &Path) -> Result<Modelo3d, String> {
    let f = std::fs::File::open(ruta).map_err(|e| e.to_string())?;
    if f.metadata().map_err(|e| e.to_string())?.len() > TOPES.bytes {
        return Err("el OBJ es demasiado grande para abrirlo".into());
    }
    let colores = mtl_al_lado(ruta).map(|m| leer_mtl(&m)).unwrap_or_default();
    leer(std::io::BufReader::new(f), &colores, &TOPES)
}

// ------------------------------------------------------------ los renglones

/// Los renglones de un texto de fuera: sin pasar de `tope`, sin exigir UTF-8
/// y con los que acaban en `\` juntos al siguiente.
struct Renglones<R> {
    r: R,
    tope: usize,
    bruto: Vec<u8>,
}

impl<R: BufRead> Renglones<R> {
    fn nuevos(r: R, tope: usize) -> Self {
        Renglones {
            r,
            tope,
            bruto: Vec::new(),
        }
    }

    /// Deja en `s` el siguiente renglon. `Ok(false)`: no hay mas.
    fn siguiente(&mut self, s: &mut String) -> Result<bool, String> {
        s.clear();
        loop {
            self.bruto.clear();
            let n = (&mut self.r)
                .take(self.tope as u64 + 1)
                .read_until(b'\n', &mut self.bruto)
                .map_err(|e| e.to_string())?;
            if n == 0 {
                return Ok(!s.is_empty());
            }
            if s.len() + n > self.tope {
                return Err("el OBJ esta dañado: tiene un renglon interminable".into());
            }
            let t = String::from_utf8_lossy(&self.bruto);
            let t = t.trim();
            match t.strip_suffix('\\') {
                Some(sigue) => {
                    s.push_str(sigue);
                    s.push(' ');
                }
                None => {
                    s.push_str(t);
                    return Ok(true);
                }
            }
        }
    }
}

/// La palabra del principio y lo demas: `usemtl  Ladrillo rojo`.
fn partir(l: &str) -> (&str, &str) {
    match l.split_once(char::is_whitespace) {
        Some((a, b)) => (a, b.trim()),
        None => (l, ""),
    }
}

// ------------------------------------------------------------ el OBJ

/// Un `o` o `g` a medio leer: sus triangulos por color (un material que se
/// alterna cara a cara no hace una malla por cara).
#[derive(Default)]
struct Pieza {
    nombre: String,
    por_color: Vec<(Color, Vec<u32>)>,
    /// Donde esta cada color en `por_color`.
    sitio: HashMap<[u32; 4], usize>,
}

impl Pieza {
    fn poner(&mut self, color: Color, t: impl IntoIterator<Item = u32>) {
        let i = *self
            .sitio
            .entry(color.map(f32::to_bits))
            .or_insert_with(|| {
                self.por_color.push((color, Vec::new()));
                self.por_color.len() - 1
            });
        self.por_color[i].1.extend(t);
    }
}

fn leer(
    r: impl BufRead,
    colores: &HashMap<String, Color>,
    topes: &Topes,
) -> Result<Modelo3d, String> {
    let mut renglones = Renglones::nuevos(r, topes.renglon);
    let mut c = Constructor3d::nuevo();
    let mut v: Vec<[f64; 3]> = Vec::new();
    let mut color = de_rgb(SIN_MATERIAL);
    // Los materiales que el `.mtl` no trae, cada uno con el suyo.
    let mut inventados: HashMap<String, Color> = HashMap::new();
    let mut pieza = Pieza::default();
    let (mut triangulos, mut piezas) = (0usize, 0usize);
    let mut contorno: Vec<u32> = Vec::new();
    let mut l = String::new();
    let mut primero = true;
    while renglones.siguiente(&mut l)? {
        // Un `.obj` de compilador (COFF) lleva ceros desde el principio.
        if primero && l.contains('\0') {
            return Err("no es un modelo OBJ: es un archivo de un compilador".into());
        }
        primero = false;
        let (que, resto) = partir(&l);
        match que {
            "v" => {
                if v.len() >= topes.vertices {
                    return Err("el OBJ tiene demasiados puntos para abrirlo".into());
                }
                let mut n = resto.split_ascii_whitespace().map(|t| {
                    t.parse::<f64>()
                        .ok()
                        .filter(|x| x.is_finite() && x.abs() < LEJOS)
                        .unwrap_or(0.0)
                });
                let mut uno = || n.next().unwrap_or(0.0);
                let (x, y, z) = (uno(), uno(), uno());
                v.push([x, -z, y]);
            }
            "f" => {
                contorno.clear();
                contorno.extend(
                    resto
                        .split_ascii_whitespace()
                        .filter_map(|t| indice(t, v.len())),
                );
                // Un punto repetido seguido no es un lado.
                contorno.dedup();
                if contorno.len() > 1 && contorno.first() == contorno.last() {
                    contorno.pop();
                }
                if contorno.len() < 3 {
                    continue;
                }
                triangulos += contorno.len() - 2;
                pieza.poner(color, triangular(&v, &contorno));
                if triangulos >= topes.triangulos {
                    tracing::info!(triangulos, "OBJ muy grande: se ensena hasta aqui");
                    break;
                }
            }
            "usemtl" => {
                color = colores.get(resto).copied().unwrap_or_else(|| {
                    let siguiente = de_rgb(PALETA[inventados.len() % PALETA.len()]);
                    *inventados.entry(resto.to_string()).or_insert(siguiente)
                });
            }
            "o" | "g" if piezas < topes.piezas => {
                piezas += usize::from(cerrar(&mut c, &mut pieza, &v));
                pieza.nombre = resto.to_string();
            }
            _ => {}
        }
    }
    cerrar(&mut c, &mut pieza, &v);
    if triangulos == 0 {
        return Err("el OBJ no trae ninguna cara".into());
    }
    Ok(c.terminar())
}

/// El vertice de `7/2/7` (desde 1; desde el final si es negativo), en base 0.
fn indice(t: &str, n: usize) -> Option<u32> {
    let k: i64 = t.split('/').next()?.parse().ok()?;
    let i = if k < 0 {
        (n as i64).checked_add(k)?
    } else {
        k - 1
    };
    (0..n as i64).contains(&i).then_some(i as u32)
}

/// La pieza acabada, al modelo: por cada color, su malla con solo los puntos
/// que usa, lisa donde dobla poco y con sus aristas. Devuelve si tenia algo.
fn cerrar(c: &mut Constructor3d, pieza: &mut Pieza, v: &[[f64; 3]]) -> bool {
    let p = std::mem::take(pieza);
    if p.por_color.is_empty() {
        return false;
    }
    let nombre = if p.nombre.is_empty() {
        "Modelo"
    } else {
        &p.nombre
    };
    let el = c.elemento("OBJ", nombre);
    for (color, tri) in p.por_color {
        let mut suyo: HashMap<u32, u32> = HashMap::new();
        let mut puntos: Vec<[f64; 3]> = Vec::new();
        let idx: Vec<u32> = tri
            .iter()
            .map(|&i| {
                *suyo.entry(i).or_insert_with(|| {
                    puntos.push(v[i as usize]);
                    (puntos.len() - 1) as u32
                })
            })
            .collect();
        let desde = c.marca();
        c.malla_lisa(el, &puntos, &idx, color, DOBLEZ);
        if color[3] >= 0.98 {
            let o = puntos[0];
            let cerca: Vec<[f32; 3]> = puntos
                .iter()
                .map(|p| [0, 1, 2].map(|k| (p[k] - o[k]) as f32))
                .collect();
            let pares: Vec<[[f64; 3]; 2]> = aristas_vivas(&cerca, &idx, DOBLEZ)
                .chunks_exact(2)
                .map(|a| [puntos[a[0] as usize], puntos[a[1] as usize]])
                .collect();
            c.aristas(el, desde, &pares);
        }
    }
    true
}

// ------------------------------------------------------------ los poligonos

/// **Un poligono en triangulos** (indices de `v`), tambien si es concavo: se
/// mira en el plano en que mas se ve y se le van cortando orejas.
fn triangular(v: &[[f64; 3]], contorno: &[u32]) -> Vec<u32> {
    let n = contorno.len();
    let abanico = || (1..n - 1).flat_map(|i| [contorno[0], contorno[i], contorno[i + 1]]);
    if n == 3 || n > LADOS_CON_OREJAS {
        return abanico().collect();
    }
    let p3 = |i: usize| v[contorno[i] as usize];
    // La normal por Newell: vale aunque los primeros puntos esten en linea.
    let mut normal = [0.0f64; 3];
    for i in 0..n {
        let (a, b) = (p3(i), p3((i + 1) % n));
        for (k, suma) in normal.iter_mut().enumerate() {
            let (s, t) = ((k + 1) % 3, (k + 2) % 3);
            *suma += (a[s] - b[s]) * (a[t] + b[t]);
        }
    }
    // El eje que mas pesa en la normal es el que se quita.
    let quitar = (0..3)
        .max_by(|&a, &b| normal[a].abs().total_cmp(&normal[b].abs()))
        .unwrap_or(2);
    if normal[quitar] == 0.0 {
        return abanico().collect();
    }
    let (s, t) = ((quitar + 1) % 3, (quitar + 2) % 3);
    // En sentido contrario al reloj, visto desde donde apunta la normal.
    let signo = normal[quitar].signum();
    let p: Vec<[f64; 2]> = (0..n).map(|i| [p3(i)[s], p3(i)[t]]).collect();
    let area = |a: usize, b: usize, c: usize| signo * cruz2(&p[a], &p[b], &p[c]);
    let mut quedan: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity((n - 2) * 3);
    while quedan.len() > 3 {
        let m = quedan.len();
        let oreja = (0..m).find(|&i| {
            let (a, b, c) = (quedan[(i + m - 1) % m], quedan[i], quedan[(i + 1) % m]);
            area(a, b, c) > 0.0
                && quedan.iter().all(|&q| {
                    [a, b, c].contains(&q)
                        || area(a, b, q) < 0.0
                        || area(b, c, q) < 0.0
                        || area(c, a, q) < 0.0
                })
        });
        // Un poligono que se cruza no tiene orejas: se corta donde sea.
        let i = oreja.unwrap_or(0);
        out.extend([
            contorno[quedan[(i + m - 1) % m]],
            contorno[quedan[i]],
            contorno[quedan[(i + 1) % m]],
        ]);
        quedan.remove(i);
    }
    out.extend(quedan.iter().map(|&i| contorno[i]));
    out
}

fn cruz2(a: &[f64; 2], b: &[f64; 2], c: &[f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

// ------------------------------------------------------------ el .mtl

/// **El `.mtl` que pide `obj`**, si esta en su carpeta (o debajo): por su
/// ruta o por su nombre, sin mirar mayusculas. Nunca sale de la carpeta. Si
/// no pide ninguno, el que se llama como el.
pub fn mtl_al_lado(obj: &Path) -> Option<PathBuf> {
    let carpeta = obj.parent()?;
    let mut nombres = pedidos(obj);
    if nombres.is_empty() {
        nombres.push(format!("{}.mtl", obj.file_stem()?.to_string_lossy()));
    }
    nombres.iter().find_map(|n| {
        let trozos: Vec<&str> = n
            .split(['/', '\\'])
            .filter(|t| !t.is_empty() && *t != ".")
            .collect();
        let ultimo = trozos.last()?;
        if trozos.iter().any(|t| *t == ".." || t.contains(':')) {
            return None;
        }
        let exacto = trozos.iter().fold(carpeta.to_path_buf(), |p, t| p.join(t));
        if exacto.is_file() {
            return Some(exacto);
        }
        std::fs::read_dir(carpeta)
            .ok()?
            .flatten()
            .find(|e| e.file_name().to_string_lossy().to_lowercase() == ultimo.to_lowercase())
            .map(|e| e.path())
            .filter(|p| p.is_file())
    })
}

/// Lo que dicen los `mtllib` del principio del archivo: cada uno entero (un
/// nombre puede llevar espacios) y, si son varios, por separado.
fn pedidos(obj: &Path) -> Vec<String> {
    let Ok(f) = std::fs::File::open(obj) else {
        return Vec::new();
    };
    let mut renglones = Renglones::nuevos(std::io::BufReader::new(f), TOPES.renglon);
    let mut l = String::new();
    let mut v = Vec::new();
    for _ in 0..2000 {
        if !matches!(renglones.siguiente(&mut l), Ok(true)) {
            break;
        }
        if let ("mtllib", resto) = partir(&l) {
            v.push(resto.to_string());
            v.extend(resto.split_ascii_whitespace().map(str::to_string));
        }
    }
    v
}

/// Los colores de un `.mtl`: `Kd` y lo transparente (`d`, o `Tr`, que es al
/// reves), vengan en el orden que vengan. Lo que no se entiende se salta.
fn leer_mtl(f: &Path) -> HashMap<String, Color> {
    let mut r: HashMap<String, Color> = HashMap::new();
    let Ok(f) = std::fs::File::open(f) else {
        return r;
    };
    let mut renglones = Renglones::nuevos(std::io::BufReader::new(f.take(TOPE_MTL)), TOPES.renglon);
    let mut l = String::new();
    let mut actual = String::new();
    while matches!(renglones.siguiente(&mut l), Ok(true)) {
        let (que, resto) = partir(&l);
        let n: Vec<f32> = resto
            .split_ascii_whitespace()
            .map_while(|t| t.parse::<f32>().ok().filter(|x| x.is_finite()))
            .map(|x| x.clamp(0.0, 1.0))
            .collect();
        match que {
            "newmtl" => {
                actual = resto.to_string();
                r.insert(actual.clone(), de_rgb(SIN_MATERIAL));
            }
            // `Kd 0.8` es gris: los tres iguales.
            "Kd" if !n.is_empty() => {
                if let Some(c) = r.get_mut(&actual) {
                    for (k, v) in c.iter_mut().take(3).enumerate() {
                        *v = n.get(k).or(n.first()).copied().unwrap_or(0.8);
                    }
                }
            }
            "d" | "Tr" => {
                if let (Some(c), Some(a)) = (r.get_mut(&actual), n.first()) {
                    let a = if que == "d" { *a } else { 1.0 - a };
                    // Del todo transparente no se veria: casi.
                    c[3] = a.max(0.15);
                }
            }
            _ => {}
        }
    }
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn de(texto: &str) -> Result<Modelo3d, String> {
        leer(texto.as_bytes(), &HashMap::new(), &TOPES)
    }

    const CUBO: &str = "# un cubo de 2 x 2 x 2, con la y hacia arriba
o Caja uno
v 0 0 0\nv 2 0 0\nv 2 2 0\nv 0 2 0
v 0 0 2\nv 2 0 2\nv 2 2 2\nv 0 2 2
usemtl Rojo
f 1/1/1 4/4/1 3/3/1 2/2/1
f 5//1 6//1 7//1 8//1
f 1 2 6 5
f -1 -2 -6 -5
f 1 5 8 4
f 2 3 7 6
";

    #[test]
    fn un_cubo_sale_cerrado_de_pie_y_con_sus_doce_aristas() {
        let m = de(CUBO).unwrap();
        assert_eq!(m.elementos.len(), 1);
        assert_eq!(m.elementos[0].nombre, "Caja uno");
        assert!(m.elementos[0].medidas.cerrado);
        assert!((m.elementos[0].medidas.volumen - 8.0).abs() < 1e-3);
        assert_eq!(m.opacos.len(), 12 * 3);
        assert_eq!(m.aristas.len(), 12 * 2);
        // La y del archivo es la z del visor; la z, la -y.
        let alto = m.caja[5] - m.caja[2];
        assert_eq!(alto, 2.0);
        assert_eq!(m.origen[1] + f64::from(m.caja[1]), -2.0);
    }

    #[test]
    fn un_poligono_concavo_no_se_sale_de_su_forma() {
        // Una L de area 3 en el plano xz: en abanico desde el primer punto
        // saldria mas.
        let m =
            de("v 1 0 1\nv 2 0 1\nv 2 0 0\nv 0 0 0\nv 0 0 2\nv 1 0 2\nf 1 2 3 4 5 6\n").unwrap();
        assert_eq!(m.opacos.len(), 4 * 3);
        let s = m.elementos[0].medidas.superficie;
        assert!((s - 3.0).abs() < 1e-3, "{s}");
    }

    #[test]
    fn los_colores_salen_del_mtl_que_tiene_al_lado() {
        let dir = std::env::temp_dir().join(format!("pindesk-obj-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let obj = dir.join("casa.obj");
        std::fs::write(
            &obj,
            format!("mtllib .\\Mis Colores.mtl\n{CUBO}usemtl Vidrio\nf 1 2 3\n"),
        )
        .unwrap();
        // Con otras mayusculas, y el `d` detras del `Kd` (Blender).
        std::fs::write(
            dir.join("mis colores.MTL"),
            "newmtl Rojo\nKd 1 0 0\nmap_Kd C:\\x\\ladrillo.png\nnewmtl Vidrio\nKd 0 0 1\nd 0.5\n",
        )
        .unwrap();
        let m = convertir(&obj).unwrap();
        assert_eq!(m.vertices[m.opacos[0] as usize].color, 0xff00_00ff);
        assert_eq!(m.transparentes.len(), 3);
        // Caso negativo: nunca se sale de la carpeta.
        std::fs::write(&obj, "mtllib ../otra.mtl\nmtllib C:/otra.mtl\n").unwrap();
        assert_eq!(mtl_al_lado(&obj), None);
        std::fs::write(&obj, "v 0 0 0\n").unwrap();
        std::fs::write(dir.join("casa.mtl"), "").unwrap();
        assert_eq!(mtl_al_lado(&obj), Some(dir.join("casa.mtl")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sin_mtl_cada_material_lleva_su_color() {
        let m = de(
            "v 0 0 0\nv 1 0 0\nv 0 1 0\nusemtl A\nf 1 2 3\nusemtl B\nf 1 2 3\nusemtl A\nf 1 3 2\n",
        )
        .unwrap();
        let mut c: Vec<u32> = m.vertices.iter().map(|v| v.color).collect();
        c.sort_unstable();
        c.dedup();
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn lo_roto_no_revienta() {
        for malo in [
            "",
            "v\nf\nf 1\nf 1 1 1\n",
            "f 1 2 3\n",
            "v 0 0 0\nv 1 0 0\nf 1 2 99999999999999999999\nf 0 1 2\nf -9 1 2\nf -9223372036854775808 1 2\n",
            "hola\0\u{1}",
            "\\\n\\\n",
        ] {
            assert!(de(malo).is_err(), "{malo:?}");
        }
        // Numeros imposibles: se ve lo que se puede.
        assert!(de("v nan inf 1e999\nv 1 0 0\nv 0 1 x\nf 1/ 2/x 3//\n").is_ok());
        // Un objeto de un compilador.
        let e = leer(&b"\x64\x86\x00\x00\x00\n"[..], &HashMap::new(), &TOPES).unwrap_err();
        assert!(e.contains("compilador"), "{e}");
    }

    #[test]
    fn los_topes_cortan() {
        let t = Topes {
            renglon: 100,
            vertices: 8,
            triangulos: 3,
            piezas: 1,
            ..TOPES
        };
        let leer = |s: &str| leer(s.as_bytes(), &HashMap::new(), &t);
        // De mas triangulos, los primeros.
        assert_eq!(leer(CUBO).unwrap().opacos.len(), 4 * 3);
        assert!(
            leer(&format!("{CUBO}v 1 1 1\n")).is_ok(),
            "ya se corto antes"
        );
        assert!(leer(&"v 1 1 1\n".repeat(9)).unwrap_err().contains("puntos"));
        assert!(leer(&"x".repeat(200)).unwrap_err().contains("interminable"));
        // Y las piezas de mas van todas a la ultima.
        let m =
            leer("v 0 0 0\nv 1 0 0\nv 0 1 0\no A\nf 1 2 3\no B\nf 1 2 3\no C\nf 1 2 3\n").unwrap();
        assert_eq!(m.elementos.len(), 2);
    }
}
