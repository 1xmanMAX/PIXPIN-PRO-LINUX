//! **El croquis fuera de PinDesk**, igual que lo saca Android: un modelo OBJ
//! con su MTL (`ExportarObj.kt`) y la geometria de la pagina web
//! (`ExportarCroquisHtml.kt`), que pinta el visor de
//! `pindesk_motor2d::exportar_html`. Las pruebas comparan los dos con lo que
//! escribe el codigo de Android del mismo croquis.
//!
//! Lo escondido no sale en ninguno de los dos.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::sync::Arc;

use super::espina::{cocer, marcos};
use super::modelo_del_movil::Malla;
use super::{
    Camara3D, Croquis, Lamina3D, Modelo3D, Pt3, escalar, largo, mas, menos, normalizado, p3, por,
    producto,
};

/// Los triangulos de un modelo del croquis, por su ruta.
pub type Mallas<'a> = &'a dyn Fn(&str) -> Option<Arc<Malla>>;

const LADOS: usize = 8;
/// Mas triangulos que estos no caben en una pagina que se abra en un
/// telefono.
const TRIANGULOS_EN_LA_WEB: usize = 600_000;

/// Un numero con `n` decimales como mucho y sin ceros de sobra.
fn num(v: f64, n: usize) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let t = format!("{v:.n$}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    if t == "-0" || t.is_empty() {
        "0".into()
    } else {
        t.into()
    }
}

fn limpio(id: &str) -> String {
    let t: String = id
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-'))
        .collect();
    if t.is_empty() { "x".into() } else { t }
}

/// El color de `#rrggbb` o `#aarrggbb`, de 0 a 1.
fn rgb(color: &str) -> [f64; 3] {
    match super::color_de(color) {
        Some(c) => [c[0], c[1], c[2]].map(|x| (f64::from(x) * 255.0).round() / 255.0),
        None => [0.2; 3],
    }
}

fn refleja(m: &Modelo3D) -> bool {
    escalar(m.eje_x, producto(m.eje_y, m.eje_z)) < 0.0
}

// ------------------------------------------------------------ OBJ

/// Un modelo OBJ y sus materiales.
#[derive(Debug, Clone, PartialEq)]
pub struct Obj {
    pub obj: String,
    pub mtl: String,
    pub vertices: usize,
    pub caras: usize,
}

struct ObraObj {
    o: String,
    materiales: BTreeMap<usize, (String, String)>,
    vertices: usize,
    normales: usize,
    caras: usize,
}

impl ObraObj {
    fn material(&mut self, color: &str, opacidad: f64) -> String {
        let [r, g, b] = rgb(color);
        let d = opacidad.clamp(0.0, 1.0);
        let clave = format!(
            "m_{}_{}",
            color.trim().trim_start_matches('#').to_lowercase(),
            (d * 100.0) as i32
        );
        if !self.materiales.values().any(|m| m.0 == clave) {
            let n = |x: f64| num(x, 4);
            let texto = format!(
                "newmtl {clave}\nKd {} {} {}\nKa {} {} {}\nKs 0.1 0.1 0.1\nNs 20\nd {}\nillum 2\n",
                n(r),
                n(g),
                n(b),
                n(r * 0.2),
                n(g * 0.2),
                n(b * 0.2),
                n(d)
            );
            self.materiales
                .insert(self.materiales.len(), (clave.clone(), texto));
        }
        clave
    }

    /// La Y arriba, que es como lo espera casi todo: `(x, z, -y)`. El color,
    /// ademas, en el vertice: Blender lo lee aunque se pierda el MTL.
    fn vertice(&mut self, p: Pt3, c: Option<[f64; 3]>) -> usize {
        let n = |x: f64| num(x, 4);
        let _ = write!(self.o, "v {} {} {}", n(p.x), n(p.z), n(-p.y));
        if let Some([r, g, b]) = c {
            let _ = write!(self.o, " {} {} {}", n(r), n(g), n(b));
        }
        self.o.push('\n');
        self.vertices += 1;
        self.vertices
    }

    fn normal(&mut self, d: Pt3) -> usize {
        let u = normalizado(d);
        let n = |x: f64| num(x, 4);
        let _ = writeln!(self.o, "vn {} {} {}", n(u.x), n(u.z), n(-u.y));
        self.normales += 1;
        self.normales
    }

    fn cara(&mut self, v: [(usize, usize); 3]) {
        let [(a, x), (b, y), (c, z)] = v;
        let _ = writeln!(self.o, "f {a}//{x} {b}//{y} {c}//{z}");
        self.caras += 1;
    }
}

/// **El croquis entero como OBJ**: cada trazo un tubo de ocho lados, las hojas
/// sus tiras translucidas y los modelos pieza a pieza. `None` si no hay nada
/// que se vea.
pub fn obj(c: &Croquis, nombre: &str, mallas: Mallas) -> Option<Obj> {
    let mut o = ObraObj {
        o: format!(
            "# PinDesk — croquis en el espacio: {nombre}\n# Unidades del croquis. Ejes: y arriba, z hacia quien mira.\nmtllib {nombre}.mtl\n"
        ),
        materiales: BTreeMap::new(),
        vertices: 0,
        normales: 0,
        caras: 0,
    };
    for t in c.trazos.iter().filter(|t| !t.oculto) {
        let mut p: Vec<Pt3> = Vec::with_capacity(t.puntos.len());
        for q in &t.puntos {
            if p.last().is_none_or(|u| largo(menos(*q, *u)) > 1e-6) {
                p.push(*q);
            }
        }
        if p.len() < 2 {
            continue;
        }
        let radio = (t.calibre.unwrap_or(t.grosor) / 2.0).max(0.05);
        let color = Some(rgb(&t.color));
        let material = o.material(&t.color, t.opacidad);
        let _ = write!(o.o, "o trazo_{}\nusemtl {material}\n", limpio(&t.id));
        let (v0, n0) = (o.vertices + 1, o.normales + 1);
        for (q, (u, v)) in p.iter().zip(marcos(&p)) {
            for k in 0..LADOS {
                let a = std::f64::consts::TAU * k as f64 / LADOS as f64;
                let radial = mas(por(u, a.cos()), por(v, a.sin()));
                o.vertice(mas(*q, por(radial, radio)), color);
                o.normal(radial);
            }
        }
        let en = |i: usize, k: usize| {
            let j = i * LADOS + k % LADOS;
            (v0 + j, n0 + j)
        };
        for i in 0..p.len() - 1 {
            for k in 0..LADOS {
                o.cara([en(i, k), en(i, k + 1), en(i + 1, k + 1)]);
                o.cara([en(i, k), en(i + 1, k + 1), en(i + 1, k)]);
            }
        }
        // Las dos bocas, tapadas.
        let n = p.len();
        let v = o.vertice(p[0], color);
        let m = o.normal(menos(p[0], p[1]));
        for k in 0..LADOS {
            o.cara([(v, m), (en(0, k + 1).0, m), (en(0, k).0, m)]);
        }
        let v = o.vertice(p[n - 1], color);
        let m = o.normal(menos(p[n - 1], p[n - 2]));
        for k in 0..LADOS {
            o.cara([(v, m), (en(n - 1, k).0, m), (en(n - 1, k + 1).0, m)]);
        }
    }
    for l in &c.laminas {
        let tiras = l.tiras();
        if tiras.is_empty() {
            continue;
        }
        let color = Some(rgb(&l.color));
        let material = o.material(&l.color, (l.opacidad * 0.35).clamp(0.05, 1.0));
        let _ = write!(o.o, "o hoja_{}\nusemtl {material}\n", limpio(&l.id));
        for q in tiras {
            let n = producto(menos(q[1], q[0]), menos(q[3], q[0]));
            if largo(n) < 1e-12 {
                continue;
            }
            let n = o.normal(n);
            let v = q.map(|p| (o.vertice(p, color), n));
            o.cara([v[0], v[1], v[2]]);
            o.cara([v[0], v[2], v[3]]);
        }
    }
    for m in c.modelos.iter().filter(|m| !m.oculto) {
        let Some(ma) = mallas(&m.ruta) else { continue };
        let v0 = o.vertices as u32 + 1;
        for v in ma.vertices.chunks_exact(3) {
            o.vertice(
                m.al_mundo(f64::from(v[0]), f64::from(v[1]), f64::from(v[2])),
                None,
            );
        }
        let entera = [super::modelo_del_movil::Pieza {
            nombre: m.nombre.clone(),
            hasta: ma.cuantos() as u32,
            ..Default::default()
        }];
        let piezas = if ma.piezas.is_empty() {
            &entera[..]
        } else {
            &ma.piezas[..]
        };
        let al_reves = refleja(m);
        let mut hechos: HashMap<u32, String> = HashMap::new();
        for (k, pieza) in piezas.iter().enumerate() {
            let _ = writeln!(o.o, "o {}_{k}_{}", limpio(&m.nombre), limpio(&pieza.nombre));
            let mut puesto = None;
            for t in pieza.desde..pieza.hasta.min(ma.cuantos() as u32) {
                let color = ma.color(t as usize);
                if puesto != Some(color) {
                    puesto = Some(color);
                    let alfa = f64::from(color >> 24) / 255.0;
                    let material = hechos
                        .entry(color)
                        .or_insert_with(|| {
                            let alfa = if alfa > 0.0 { alfa } else { 1.0 };
                            o.material(&format!("#{:06x}", color & 0xFF_FFFF), alfa)
                        })
                        .clone();
                    let _ = writeln!(o.o, "usemtl {material}");
                }
                let i = t as usize * 3;
                let [a, mut b, mut d] = [0, 1, 2].map(|j| v0 + ma.triangulos[i + j]);
                if al_reves {
                    std::mem::swap(&mut b, &mut d);
                }
                let _ = writeln!(o.o, "f {a} {b} {d}");
                o.caras += 1;
            }
        }
    }
    if o.caras == 0 {
        return None;
    }
    let mut mtl = format!("# PinDesk — materiales de {nombre}\n");
    for (_, t) in o.materiales.values() {
        mtl.push_str(t);
        mtl.push('\n');
    }
    Some(Obj {
        obj: o.o,
        mtl,
        vertices: o.vertices,
        caras: o.caras,
    })
}

// ------------------------------------------------------------ la pagina web

/// Lo que hace falta para la pagina web.
pub struct ParaLaWeb<'a> {
    pub croquis: &'a Croquis,
    /// Desde donde se abre.
    pub camara: Camara3D,
    /// Una foto de la vista (`data:image/…`), para ensenar algo mientras
    /// arranca.
    pub portada: Option<&'a str>,
    /// Una imagen del croquis, dentro del texto (`data:image/…`).
    pub imagen: &'a dyn Fn(&str) -> Option<String>,
    pub mallas: Mallas<'a>,
}

/// La caja de lo que se va escribiendo.
struct Caja([f64; 3], [f64; 3]);

impl Caja {
    fn nueva() -> Caja {
        Caja([f64::MAX; 3], [f64::MIN; 3])
    }
    fn mete(&mut self, p: Pt3) {
        for (k, x) in [p.x, p.y, p.z].into_iter().enumerate() {
            self.0[k] = self.0[k].min(x);
            self.1[k] = self.1[k].max(x);
        }
    }
    fn json(&self) -> String {
        if self.0[0] > self.1[0] {
            return "[0,0,0,0,0,0]".into();
        }
        let v: Vec<String> = self.0.iter().chain(&self.1).map(|x| n3(*x)).collect();
        format!("[{}]", v.join(","))
    }
}

fn n3(v: f64) -> String {
    num(v, 3)
}

fn texto(t: &str) -> String {
    serde_json::to_string(t).unwrap_or_else(|_| "\"\"".into())
}

fn camara(c: &Camara3D) -> String {
    format!(
        "{{\"g\":{},\"i\":{},\"z\":{},\"b\":{},\"l\":{},\"r\":{},\"c\":[{},{},{}]}}",
        n3(c.giro),
        n3(c.inclinacion),
        n3(c.zoom),
        n3(c.balanceo),
        n3(c.lente),
        u8::from(c.rectilinea),
        n3(c.centro.x),
        n3(c.centro.y),
        n3(c.centro.z)
    )
}

/// Los puntos seguidos, sin parentesis: `x,y,z,x,y,z`.
fn puntos(v: &[Pt3], caja: &mut Caja) -> String {
    let mut s = String::with_capacity(v.len() * 18);
    for (i, p) in v.iter().enumerate() {
        caja.mete(*p);
        let coma = if i > 0 { "," } else { "" };
        let _ = write!(s, "{coma}{},{},{}", n3(p.x), n3(p.y), n3(p.z));
    }
    s
}

fn lista<T>(v: &[T], mut f: impl FnMut(&T) -> String) -> String {
    let v: Vec<String> = v.iter().map(&mut f).collect();
    format!("[{}]", v.join(","))
}

/// La luz del croquis: la del sol, o la del aire (`luzDelMundo`).
fn luz(c: &Croquis) -> Pt3 {
    match c.sol {
        Some(s) => por(s.rayo(), -1.0),
        None => normalizado(p3(0.35, -0.25, 0.9)),
    }
}

fn del_grupo(g: Option<&str>) -> String {
    g.map(|g| format!(",\"g\":{}", texto(g)))
        .unwrap_or_default()
}

fn b64(b: impl Iterator<Item = [u8; 4]>) -> String {
    let b: Vec<u8> = b.flatten().collect();
    en_base64(&b)
}

/// Base64 corriente, con sus `=`.
pub fn en_base64(b: &[u8]) -> String {
    const L: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(c.get(1).copied().unwrap_or(0)) << 8)
            | u32::from(c.get(2).copied().unwrap_or(0));
        for k in 0..4 {
            if k <= c.len() {
                s.push(L[(n >> (18 - 6 * k)) as usize & 63] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

fn modelo(m: &Modelo3D, ma: &Malla, caja: &mut Caja) -> String {
    let mut suya = Caja::nueva();
    for p in m.aristas().into_iter().flatten() {
        suya.mete(p);
        caja.mete(p);
    }
    let v = b64(ma.vertices.chunks_exact(3).flat_map(|v| {
        let p = m.al_mundo(f64::from(v[0]), f64::from(v[1]), f64::from(v[2]));
        [p.x, p.y, p.z].map(|x| (x as f32).to_le_bytes())
    }));
    let al_reves = refleja(m);
    let t = b64(ma.triangulos.chunks_exact(3).flat_map(|t| {
        let t = if al_reves {
            [t[0], t[2], t[1]]
        } else {
            [t[0], t[1], t[2]]
        };
        t.map(u32::to_le_bytes)
    }));
    let k = b64((0..ma.cuantos()).map(|i| ma.color(i).to_le_bytes()));
    format!(
        "{{\"n\":{}{},\"v\":\"{v}\",\"t\":\"{t}\",\"k\":\"{k}\",\"cj\":{}}}",
        texto(&m.nombre),
        del_grupo(m.grupo.as_deref()),
        suya.json()
    )
}

/// **La geometria del croquis para el visor de la pagina**, en JSON. `None` si
/// no hay nada que ensenar.
pub fn datos_web(x: &ParaLaWeb) -> Option<String> {
    let c = x.croquis;
    let trazos: Vec<_> = c
        .trazos
        .iter()
        .filter(|t| !t.oculto && t.puntos.len() >= 2)
        .collect();
    let hojas: Vec<&Lamina3D> = c.laminas.iter().filter(|l| !l.tiras().is_empty()).collect();
    let imagenes: Vec<_> = c
        .imagenes
        .iter()
        .filter(|i| !i.oculto && i.esquinas.len() >= 4)
        .filter_map(|i| Some((i, (x.imagen)(&i.ruta)?)))
        .collect();
    let mut caben = TRIANGULOS_EN_LA_WEB;
    let modelos: Vec<_> = c
        .modelos
        .iter()
        .filter(|m| !m.oculto)
        .filter_map(|m| {
            let ma = (x.mallas)(&m.ruta).filter(|ma| (1..=caben).contains(&ma.cuantos()))?;
            caben -= ma.cuantos();
            Some((m, ma))
        })
        .collect();
    if trazos.is_empty() && hojas.is_empty() && imagenes.is_empty() && modelos.is_empty() {
        return None;
    }
    let mut caja = Caja::nueva();
    let l = luz(c);
    let mut usados: Vec<&str> = Vec::new();
    let grupos = trazos.iter().map(|t| &t.grupo);
    let grupos = grupos.chain(imagenes.iter().map(|i| &i.0.grupo));
    for g in grupos.chain(modelos.iter().map(|m| &m.0.grupo)).flatten() {
        if !usados.contains(&g.as_str()) {
            usados.push(g);
        }
    }
    let mut s = format!(
        "{{\"f\":{},\"luz\":[{},{},{}],\"c\":{}",
        texto(c.color_del_fondo.as_deref().unwrap_or("")),
        n3(l.x),
        n3(l.y),
        n3(l.z),
        camara(&x.camara)
    );
    let _ = write!(
        s,
        ",\"gr\":{}",
        lista(&usados, |g| format!(
            "{{\"i\":{},\"n\":{}}}",
            texto(g),
            texto(c.nombre_de_grupo(Some(g)).unwrap_or(g))
        ))
    );
    let tr = lista(&trazos, |t| {
        let mut s = format!(
            "{{\"c\":{},\"w\":{}",
            texto(&t.color),
            n3(t.calibre.unwrap_or(t.grosor))
        );
        if t.opacidad < 1.0 {
            let _ = write!(s, ",\"o\":{}", n3(t.opacidad));
        }
        s.push_str(&del_grupo(t.grupo.as_deref()));
        // El lapiz va como una raya lisa: sin espina ni anchos.
        match (!t.punta.plana).then(|| cocer(t)).flatten() {
            Some((p, a)) => {
                let _ = write!(s, ",\"p\":[{}]", puntos(&p, &mut caja));
                let _ = write!(s, ",\"a\":{}", lista(&a, |a| n3(*a)));
            }
            None => {
                let _ = write!(s, ",\"p\":[{}]", puntos(&t.puntos, &mut caja));
            }
        }
        s + "}"
    });
    let _ = write!(s, ",\"tr\":{tr}");
    let ho = lista(&hojas, |l| {
        let mut s = format!("{{\"c\":{},\"o\":{}", texto(&l.color), n3(l.opacidad));
        let contorno = l.contorno(l.fondo);
        if contorno.len() < 3 {
            let caras = lista(&l.tiras(), |q| format!("[{}]", puntos(q, &mut caja)));
            let _ = write!(s, ",\"k\":1,\"s\":{caras}");
        } else {
            let _ = write!(s, ",\"b\":[{}]", puntos(&contorno, &mut caja));
            let n = normalizado(producto(
                menos(contorno[1], contorno[0]),
                menos(contorno[3], contorno[0]),
            ));
            let _ = write!(s, ",\"n\":[{},{},{}]", n3(n.x), n3(n.y), n3(n.z));
        }
        s + "}"
    });
    let _ = write!(s, ",\"ho\":{ho}");
    let im = lista(&imagenes, |(i, uri)| {
        let mut s = format!("{{\"u\":{}", texto(uri));
        if i.opacidad < 1.0 {
            let _ = write!(s, ",\"o\":{}", n3(i.opacidad));
        }
        s.push_str(&del_grupo(i.grupo.as_deref()));
        let _ = write!(s, ",\"e\":[{}]}}", puntos(&i.esquinas[..4], &mut caja));
        s
    });
    let _ = write!(s, ",\"im\":{im}");
    let mo = lista(&modelos, |(m, ma)| modelo(m, ma, &mut caja));
    let _ = write!(s, ",\"mo\":{mo}");
    let vi = lista(&c.vistas, |v| {
        format!("{{\"n\":{},\"c\":{}}}", texto(&v.nombre), camara(&v.camara))
    });
    let _ = write!(s, ",\"vi\":{vi}");
    if c.sol.is_some() && c.luces.cuanto() > 0.0 {
        let _ = write!(s, ",\"sol\":[{},{},{}]", n3(l.x), n3(l.y), n3(l.z));
    }
    let _ = write!(s, ",\"cj\":{}", caja.json());
    if let Some(p) = x.portada.filter(|p| p.starts_with("data:image/")) {
        let _ = write!(s, ",\"po\":{}", texto(p));
    }
    Some(s + "}")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const TODO: &[u8] =
        include_bytes!("../../../pindesk-sincro/src/croquis/muestras/completo.croquis.gz");

    fn malla() -> Arc<Malla> {
        Arc::new(Malla::leer(include_bytes!("oro/modelo.malla")).unwrap())
    }

    /// Los trozos de un texto que son numeros, y los que no.
    fn trozos(t: &str) -> (Vec<f64>, String) {
        let (mut n, mut resto, mut num) = (Vec::new(), String::new(), String::new());
        for c in t.chars().chain(['\n']) {
            if c.is_ascii_digit() || matches!(c, '.' | '-') {
                num.push(c);
                continue;
            }
            match num.parse::<f64>() {
                Ok(v) => {
                    n.push(v);
                    resto.push('#');
                }
                Err(_) => resto.push_str(&num),
            }
            num.clear();
            resto.push(c);
        }
        (n, resto)
    }

    /// Dice lo mismo que el de Android: el mismo texto, y los numeros con el
    /// redondeo de la ultima cifra de margen.
    fn casa(mio: &str, oro: &str, margen: f64) {
        let ((a, x), (b, y)) = (trozos(mio), trozos(oro));
        assert_eq!(a.len(), b.len());
        assert_eq!(x, y);
        for (i, (p, q)) in a.iter().zip(&b).enumerate() {
            assert!((p - q).abs() <= margen, "el {i}: {p} y no {q}");
        }
    }

    #[test]
    fn el_obj_es_el_que_escribe_android() {
        let c = super::super::leer(TODO).unwrap();
        let o = obj(&c, "prueba", &|_| Some(malla())).unwrap();
        casa(&o.obj, include_str!("oro/prueba.obj"), 1.01e-4);
        casa(&o.mtl, include_str!("oro/prueba.mtl"), 1.01e-4);
        assert_eq!((o.vertices, o.caras), (496, 944));
        assert!(obj(&Croquis::default(), "x", &|_| None).is_none());
    }

    #[test]
    fn la_geometria_de_la_pagina_es_la_que_escribe_android() {
        let c = super::super::leer(TODO).unwrap();
        let x = ParaLaWeb {
            croquis: &c,
            camara: Camara3D::default(),
            portada: None,
            imagen: &|_| None,
            mallas: &|_| Some(malla()),
        };
        let mio = datos_web(&x).unwrap();
        casa(&mio, include_str!("oro/datos.json"), 1.01e-3);
        serde_json::from_str::<serde_json::Value>(&mio).unwrap();
        // Con su foto y su portada.
        let con = datos_web(&ParaLaWeb {
            imagen: &|_| Some("data:image/png;base64,AA==".into()),
            portada: Some("data:image/jpeg;base64,BB=="),
            ..x
        })
        .unwrap();
        let v: serde_json::Value = serde_json::from_str(&con).unwrap();
        assert_eq!(v["im"][0]["e"].as_array().unwrap().len(), 12);
        assert!(v["po"].is_string());
        let nada = ParaLaWeb {
            croquis: &Croquis::default(),
            camara: Camara3D::default(),
            portada: None,
            imagen: &|_| None,
            mallas: &|_| None,
        };
        assert!(datos_web(&nada).is_none());
    }

    #[test]
    fn el_base64_de_siempre() {
        for (a, b) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(en_base64(a.as_bytes()), b);
        }
    }
}
