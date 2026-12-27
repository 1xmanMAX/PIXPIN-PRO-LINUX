//! **Lo principal de una foto, recortado** (27-dic-2026, Android
//! `SujetoDeLaFoto.kt`), para hacer un sticker. Una cuenta propia sobre los
//! pixeles, la misma del movil, sin librerias, sin modelos y sin mandar la
//! foto a ningun sitio:
//!
//! 1. El borde de la foto (arriba y a los lados; abajo solo las esquinas, que
//!    un retrato suele tocar abajo) dice de que colores es el fondo: unos
//!    pocos grupos de color.
//! 2. Lo que mas se aparta de ellos y esta hacia el centro es, seguro, la
//!    figura.
//! 3. Desde los dos lados se avanza por la foto pagando por cada salto de
//!    color: cada pixel es de quien llega antes. El contorno cae asi en los
//!    cantos de verdad.
//! 4. Se quitan las migas, se tapan los huecos que no son fondo y se suaviza
//!    el canto.
//!
//! Va bien con una persona o un objeto que se despegue del fondo; con un fondo
//! tan revuelto como la figura no se fia y devuelve `None`: mejor decirlo que
//! dejar un recorte roto.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::imagen::{ImagenRgba, redimensionar};

/// El lado al que se busca el contorno: de sobra para la forma, y rapido.
const LADO: u32 = 240;
/// Y el de lo que sale.
const SALIDA: u32 = 1024;
const GRUPOS: usize = 5;
const PASOS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// `ancho` x `alto` con el lado mayor en `lado` como mucho.
fn reducida(ancho: u32, alto: u32, lado: u32) -> (u32, u32) {
    let mayor = ancho.max(alto);
    if mayor <= lado {
        return (ancho.max(1), alto.max(1));
    }
    let k = |v: u32| ((f64::from(v) * f64::from(lado) / f64::from(mayor)).round() as u32).max(1);
    (k(ancho), k(alto))
}

/// **La foto con solo la figura** (lo demas transparente), o `None` si no se
/// distingue.
pub fn sacar(foto: &ImagenRgba) -> Option<ImagenRgba> {
    if foto.ancho == 0 || foto.alto == 0 || foto.pixeles.len() != foto.bytes_esperados() {
        return None;
    }
    let (ancho, alto) = reducida(foto.ancho, foto.alto, SALIDA);
    let mut grande = if (ancho, alto) == (foto.ancho, foto.alto) {
        foto.clone()
    } else {
        redimensionar(foto.clone(), ancho, alto).ok()?
    };
    let (w, h) = reducida(ancho, alto, LADO);
    let chica = redimensionar(grande.clone(), w, h).ok()?;
    let alfa = mascara(w as usize, h as usize, &chica.pixeles)?;
    for y in 0..alto {
        for x in 0..ancho {
            let a = bilineal(
                &alfa,
                w as usize,
                h as usize,
                (x as f32 + 0.5) * w as f32 / ancho as f32 - 0.5,
                (y as f32 + 0.5) * h as f32 / alto as f32 - 0.5,
            );
            grande.pixeles[((y * ancho + x) * 4 + 3) as usize] = (255.0 * suave(a)) as u8;
        }
    }
    Some(grande)
}

fn suave(a: f32) -> f32 {
    let t = ((a - 0.32) / 0.36).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn bilineal(v: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let en = |i: f32, j: f32| {
        let i = (i.max(0.0) as usize).min(w - 1);
        let j = (j.max(0.0) as usize).min(h - 1);
        v[j * w + i]
    };
    (en(x0, y0) * (1.0 - fx) + en(x0 + 1.0, y0) * fx) * (1.0 - fy)
        + (en(x0, y0 + 1.0) * (1.0 - fx) + en(x0 + 1.0, y0 + 1.0) * fx) * fy
}

type Color = [f32; 3];

fn lejos(a: Color, b: Color) -> f32 {
    let (x, y, z) = (a[0] - b[0], a[1] - b[1], a[2] - b[2]);
    (x * x + y * y + z * z).sqrt()
}

/// **Cuanto es figura cada pixel** (0 a 1), o `None` si no se distingue
/// ninguna. `rgba`: `w * h` pixeles.
pub fn mascara(w: usize, h: usize, rgba: &[u8]) -> Option<Vec<f32>> {
    let n = w * h;
    if w < 16 || h < 16 || rgba.len() < n * 4 {
        return None;
    }
    // Luz y color aparte: una sombra cambia la luz mas que el color, asi que
    // la luz pesa algo menos.
    let c: Vec<Color> = rgba
        .chunks_exact(4)
        .take(n)
        .map(|p| {
            let (r, g, b) = (f32::from(p[0]), f32::from(p[1]), f32::from(p[2]));
            let y = 0.299 * r + 0.587 * g + 0.114 * b;
            [y * 0.7, (b - y) * 0.9, (r - y) * 1.1]
        })
        .collect();
    // 1. El fondo, por el borde.
    let anillo = (w.min(h) / 24).max(2);
    let del_borde: Vec<usize> = (0..n)
        .filter(|i| {
            let (x, y) = (i % w, i / w);
            let lado = x < anillo || x >= w - anillo;
            let esquina = y >= h - anillo && (x < w / 6 || x >= w - w / 6);
            (lado && (y as f32) < h as f32 * 0.8) || y < anillo || esquina
        })
        .collect();
    let centros = grupos(&c, &del_borde);
    // Con lo que se dispersa cada grupo: con un fondo liso, poco basta para no
    // ser fondo.
    let rareza: Vec<f32> = c
        .iter()
        .map(|p| {
            centros
                .iter()
                .map(|(k, disp)| lejos(*p, *k) / disp)
                .fold(f32::MAX, f32::min)
        })
        .collect();
    // 2. La figura segura: rara y hacia el centro.
    let peso: Vec<f32> = rareza
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let dx = ((i % w) as f32 + 0.5) / w as f32 - 0.5;
            let dy = ((i / w) as f32 + 0.5) / h as f32 - 0.52;
            r * (1.0 - ((dx * dx + dy * dy) * 3.2).min(1.0))
        })
        .collect();
    let mut orden = peso.clone();
    orden.sort_by(f32::total_cmp);
    let corte = orden[((n as f32 * 0.88) as usize).min(n - 1)].max(2.2);
    let siembra: Vec<usize> = (0..n).filter(|i| peso[*i] >= corte).collect();
    if (siembra.len() as f32) < n as f32 * 0.006 {
        return None;
    }
    // 3. De los dos lados a la vez.
    let media = (0..n - 1)
        .filter(|i| i % w != w - 1)
        .map(|i| lejos(c[i], c[i + 1]))
        .sum::<f32>()
        / n as f32;
    let salto = |i: usize, j: usize| 0.02 + lejos(c[i], c[j]) / (media * 6.0 + 4.0);
    let mut fondo: Vec<usize> = del_borde
        .iter()
        .copied()
        .filter(|i| rareza[*i] < 2.2)
        .collect();
    if fondo.is_empty() {
        fondo = del_borde;
    }
    let al_borde = distancias(w, h, &fondo, |i, j| salto(i, j) + rareza[j].min(8.0) * 0.05);
    let a_la_figura = distancias(w, h, &siembra, |i, j| {
        salto(i, j) + (2.4 - rareza[j]).max(0.0) * 0.16
    });
    let mut es: Vec<bool> = (0..n).map(|i| a_la_figura[i] < al_borde[i]).collect();
    // 4. Limpieza.
    quitar_migas(&mut es, w, h);
    tapar_huecos(&mut es, w, h, &rareza);
    if !confianza(&es, &rareza, w, h) {
        return None;
    }
    let mut f: Vec<f32> = es.iter().map(|e| if *e { 1.0 } else { 0.0 }).collect();
    for _ in 0..2 {
        f = media3(&f, w, h);
    }
    Some(f)
}

/// Si hay figura de verdad: ni una miga ni la foto entera, y sus colores no
/// son los del fondo.
fn confianza(es: &[bool], rareza: &[f32], w: usize, h: usize) -> bool {
    let (mut dentro, mut sd, mut sf) = (0usize, 0f64, 0f64);
    for (e, r) in es.iter().zip(rareza) {
        let r = f64::from(r.min(12.0));
        if *e {
            dentro += 1;
            sd += r;
        } else {
            sf += r;
        }
    }
    let parte = dentro as f64 / es.len() as f64;
    if !(0.015..=0.92).contains(&parte) {
        return false;
    }
    let (raro, normal) = (sd / dentro as f64, sf / (es.len() - dentro) as f64);
    // El contorno no puede ser casi todo el borde de la foto (entonces es que
    // el fondo se tomo por figura).
    let toca = (0..w).filter(|x| es[*x]).count()
        + (0..h)
            .map(|y| usize::from(es[y * w]) + usize::from(es[y * w + w - 1]))
            .sum::<usize>();
    raro > 2.0 && raro > normal * 1.8 && (toca as f64) < (w + 2 * h) as f64 * 0.45
}

/// Unos pocos colores que resumen los de `cuales` (k-medias), cada uno con lo
/// que se dispersa.
fn grupos(c: &[Color], cuales: &[usize]) -> Vec<(Color, f32)> {
    let k = GRUPOS.min(cuales.len());
    let mut centros: Vec<Color> = (0..k)
        .map(|g| c[cuales[(cuales.len() - 1) * g / (k - 1).max(1)]])
        .collect();
    let mut de = vec![0usize; cuales.len()];
    for _ in 0..8 {
        for (q, i) in cuales.iter().enumerate() {
            de[q] = (0..k)
                .min_by(|a, b| lejos(c[*i], centros[*a]).total_cmp(&lejos(c[*i], centros[*b])))
                .unwrap_or(0);
        }
        let mut s = vec![([0f32; 3], 0f32); k];
        for (q, i) in cuales.iter().enumerate() {
            let t = &mut s[de[q]];
            for (suma, v) in t.0.iter_mut().zip(c[*i]) {
                *suma += v;
            }
            t.1 += 1.0;
        }
        for (centro, (suma, n)) in centros.iter_mut().zip(&s) {
            if *n > 0.0 {
                *centro = suma.map(|v| v / n);
            }
        }
    }
    let mut disp = vec![(0f32, 0usize); k];
    for (q, i) in cuales.iter().enumerate() {
        disp[de[q]].0 += lejos(c[*i], centros[de[q]]);
        disp[de[q]].1 += 1;
    }
    // Un grupo con cuatro pixeles es de la figura que toca el borde, no del
    // fondo.
    (0..k)
        .filter(|g| disp[*g].1 as f64 > cuales.len() as f64 * 0.04)
        .map(|g| (centros[g], (disp[g].0 / disp[g].1 as f32 * 1.6).max(5.0)))
        .collect()
}

/// Los vecinos de `i` por arriba, abajo y los lados.
fn vecinos(i: usize, w: usize, h: usize) -> impl Iterator<Item = usize> {
    let (x, y) = ((i % w) as i32, (i / w) as i32);
    PASOS.into_iter().filter_map(move |(dx, dy)| {
        let (nx, ny) = (x + dx, y + dy);
        (nx >= 0 && ny >= 0 && nx < w as i32 && ny < h as i32)
            .then(|| ny as usize * w + nx as usize)
    })
}

/// Lo que cuesta llegar a cada pixel desde `desde`, pagando `coste` por cada
/// paso (Dijkstra).
fn distancias(
    w: usize,
    h: usize,
    desde: &[usize],
    coste: impl Fn(usize, usize) -> f32,
) -> Vec<f32> {
    let mut v = vec![f32::MAX; w * h];
    // Los bits de un `f32` positivo ordenan igual que el.
    let mut cola: BinaryHeap<Reverse<(u32, usize)>> = BinaryHeap::with_capacity(1024);
    for i in desde {
        v[*i] = 0.0;
        cola.push(Reverse((0, *i)));
    }
    while let Some(Reverse((bits, i))) = cola.pop() {
        let x = f32::from_bits(bits);
        if x > v[i] {
            continue;
        }
        for j in vecinos(i, w, h) {
            let nuevo = x + coste(i, j);
            if nuevo < v[j] {
                v[j] = nuevo;
                cola.push(Reverse((nuevo.to_bits(), j)));
            }
        }
    }
    v
}

/// Las manchas de `valor`, cada una con sus pixeles.
fn manchas(es: &[bool], w: usize, h: usize, valor: bool) -> Vec<Vec<usize>> {
    let mut visto = vec![false; es.len()];
    let mut v = Vec::new();
    for s in 0..es.len() {
        if visto[s] || es[s] != valor {
            continue;
        }
        visto[s] = true;
        let mut mancha = vec![s];
        let mut k = 0;
        while k < mancha.len() {
            for j in vecinos(mancha[k], w, h) {
                if !visto[j] && es[j] == valor {
                    visto[j] = true;
                    mancha.push(j);
                }
            }
            k += 1;
        }
        v.push(mancha);
    }
    v
}

fn quitar_migas(es: &mut [bool], w: usize, h: usize) {
    let v = manchas(es, w, h, true);
    let mayor = v.iter().map(Vec::len).max().unwrap_or(0);
    for t in v.iter().filter(|t| (t.len() as f64) < mayor as f64 * 0.12) {
        for i in t {
            es[*i] = false;
        }
    }
}

/// Un hueco rodeado de figura se tapa si no es claramente fondo (el asa de una
/// taza si lo es).
fn tapar_huecos(es: &mut [bool], w: usize, h: usize, rareza: &[f32]) {
    for t in manchas(es, w, h, false) {
        let al_borde = t.iter().any(|i| {
            let (x, y) = (i % w, i / w);
            x == 0 || y == 0 || x == w - 1 || y == h - 1
        });
        if al_borde {
            continue;
        }
        let raro = t
            .iter()
            .map(|i| f64::from(rareza[*i].min(12.0)))
            .sum::<f64>()
            / t.len() as f64;
        if raro > 1.4 || (t.len() as f64) < es.len() as f64 * 0.002 {
            for i in t {
                es[i] = true;
            }
        }
    }
}

fn media3(v: &[f32], w: usize, h: usize) -> Vec<f32> {
    (0..v.len())
        .map(|i| {
            let (x, y) = (i % w, i / w);
            let (mut s, mut k) = (0f32, 0f32);
            for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    s += v[ny * w + nx];
                    k += 1.0;
                }
            }
            s / k
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un azar repetible.
    struct Azar(u64);

    impl Azar {
        fn hasta(&mut self, n: u32) -> i32 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((self.0 >> 33) as u32 % n) as i32
        }
    }

    /// Una foto inventada: un fondo con su degradado y su grano, y una figura
    /// de otro color (la de la prueba del movil).
    fn foto(w: usize, h: usize, con_figura: bool) -> (Vec<u8>, Vec<bool>) {
        let mut azar = Azar(7);
        let (mut px, mut dentro) = (Vec::new(), Vec::new());
        for i in 0..w * h {
            let (x, y) = ((i % w) as f32, (i / w) as f32);
            let (wf, hf) = (w as f32, h as f32);
            let es = con_figura
                && ((x - wf * 0.5).hypot(y - hf * 0.4) < hf * 0.2
                    || (y > hf * 0.55 && (x - wf * 0.5).abs() < wf * 0.22));
            dentro.push(es);
            let g = azar.hasta(21) - 10;
            let c = |v: f32| (v as i32 + g).clamp(0, 255) as u8;
            px.extend(if es {
                [
                    c(200.0),
                    c(if y > hf * 0.55 { 60.0 } else { 150.0 }),
                    c(50.0),
                    255,
                ]
            } else {
                [
                    c(120.0 + 40.0 * x / wf),
                    c(170.0 + 30.0 * y / hf),
                    c(200.0),
                    255,
                ]
            });
        }
        (px, dentro)
    }

    #[test]
    fn de_una_foto_sale_su_figura() {
        let (px, dentro) = foto(180, 220, true);
        let a = mascara(180, 220, &px).expect("no la encontro");
        let bien = a
            .iter()
            .zip(&dentro)
            .filter(|(a, d)| (**a > 0.5) == **d)
            .count();
        assert!(
            bien as f64 > dentro.len() as f64 * 0.95,
            "acierta {} %",
            100 * bien / dentro.len()
        );
    }

    #[test]
    fn una_foto_sin_nada_delante_lo_dice_en_vez_de_dejar_un_recorte_roto() {
        assert!(mascara(180, 220, &foto(180, 220, false).0).is_none());
        let mut azar = Azar(3);
        let ruido: Vec<u8> = (0..160 * 160)
            .flat_map(|_| {
                [
                    azar.hasta(256) as u8,
                    azar.hasta(256) as u8,
                    azar.hasta(256) as u8,
                    255,
                ]
            })
            .collect();
        assert!(mascara(160, 160, &ruido).is_none(), "puro ruido");
        assert!(mascara(4, 4, &[0; 64]).is_none());
    }

    #[test]
    fn el_sticker_de_una_foto_es_su_figura_con_lo_demas_transparente() {
        let (pixeles, _) = foto(360, 440, true);
        let i = ImagenRgba {
            ancho: 360,
            alto: 440,
            pixeles,
        };
        let png = crate::sticker::hacer(&i).unwrap();
        let hecho = crate::imagen::cargar_bytes(&png).unwrap();
        assert!(
            hecho.ancho < 250 && hecho.alto > 300,
            "{}x{}",
            hecho.ancho,
            hecho.alto
        );
        assert!(crate::sticker::recorte(&hecho).unwrap().transparente);
    }
}
