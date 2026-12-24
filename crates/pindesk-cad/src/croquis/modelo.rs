//! **Un modelo BIM dentro del croquis**: de lo que lee el PC a la malla que
//! guarda el movil (`ModeloAMalla`), y de esa malla a lo que se pinta, con
//! los tipos apagados, los colores puestos a mano y la caja de seccion que
//! traiga (`PintorDeMalla`).

use std::collections::HashMap;

use super::modelo_del_movil::{Malla, Pieza};
use super::{Modelo3D, Pt3, color_de, largo, mas, normalizado, por};
use crate::modelo3d::{Constructor3d, Modelo3d, aristas_vivas, color_a_u32, tipo_legible};

/// Doblando menos que esto, dos caras se ven como una curva.
const GRADOS_LISOS: f32 = 30.0;

/// La malla del movil: en metros, un color por triangulo y cada elemento en
/// un tramo seguido.
pub fn a_malla(m: &Modelo3d) -> Malla {
    let k = if m.metros.is_finite() && m.metros > 0.0 {
        m.metros
    } else {
        1.0
    };
    let hay = m.vertices.len();
    let mut tri: Vec<[u32; 3]> = m
        .opacos
        .chunks_exact(3)
        .chain(m.transparentes.chunks_exact(3))
        .filter(|t| t.iter().all(|i| (*i as usize) < hay))
        .map(|t| [t[0], t[1], t[2]])
        .collect();
    let de = |t: &[u32; 3]| m.vertices[t[0] as usize].elemento;
    tri.sort_by_key(de);
    let mut s = Malla::default();
    let mut nuevo = vec![u32::MAX; hay];
    for t in &tri {
        for i in t {
            let n = &mut nuevo[*i as usize];
            if *n == u32::MAX {
                *n = (s.vertices.len() / 3) as u32;
                s.vertices
                    .extend(m.vertices[*i as usize].pos.map(|x| x * k));
            }
            s.triangulos.push(*n);
        }
        // RGBA con el rojo en el byte bajo -> ARGB.
        let [r, g, b, a] = m.vertices[t[0] as usize].color.to_le_bytes();
        s.colores.push(u32::from_be_bytes([a, r, g, b]));
    }
    let mut desde = 0;
    for tramo in tri.chunk_by(|a, b| de(a) == de(b)) {
        let hasta = desde + tramo.len() as u32;
        let e = m.elementos.get(de(&tramo[0]) as usize);
        let (tipo, nombre) = e.map_or(("", ""), |e| (&e.tipo, &e.nombre));
        s.piezas.push(Pieza {
            nombre: if nombre.trim().is_empty() {
                tipo_legible(tipo)
            } else {
                nombre.to_string()
            },
            tipo: tipo.to_uppercase(),
            desde,
            hasta,
        });
        desde = hasta;
    }
    s
}

/// Como se pinta una malla, en sus propios metros: con sus normales y sus
/// aristas. Se hace una vez por fichero.
pub(super) fn para_pintar(ma: &Malla) -> Modelo3d {
    let entera = [Pieza {
        hasta: ma.cuantos() as u32,
        ..Default::default()
    }];
    let piezas = if ma.piezas.is_empty() {
        &entera[..]
    } else {
        &ma.piezas[..]
    };
    let punto = |i: u32| {
        let i = i as usize * 3;
        [ma.vertices[i], ma.vertices[i + 1], ma.vertices[i + 2]]
    };
    let mut c = Constructor3d::nuevo();
    for pieza in piezas {
        let e = c.elemento(&pieza.tipo, &pieza.nombre);
        let desde = c.marca();
        // Sus triangulos, por color; los puntos, los suyos solo.
        let mut suyos: HashMap<u32, u32> = HashMap::new();
        let mut puntos: Vec<[f32; 3]> = Vec::new();
        let mut por_color: Vec<(u32, Vec<u32>)> = Vec::new();
        let hasta = (pieza.hasta as usize).min(ma.cuantos());
        for t in pieza.desde as usize..hasta {
            let color = ma.color(t);
            let k = por_color.iter().position(|x| x.0 == color);
            let k = k.unwrap_or_else(|| {
                por_color.push((color, Vec::new()));
                por_color.len() - 1
            });
            for i in &ma.triangulos[t * 3..t * 3 + 3] {
                let n = *suyos.entry(*i).or_insert_with(|| {
                    puntos.push(punto(*i));
                    puntos.len() as u32 - 1
                });
                por_color[k].1.push(n);
            }
        }
        let grandes: Vec<[f64; 3]> = puntos.iter().map(|p| p.map(f64::from)).collect();
        for (color, idx) in &por_color {
            let [a, r, g, b] = color.to_be_bytes();
            let q = [r, g, b, a].map(|x| f32::from(x) / 255.0);
            c.malla_lisa(e, &grandes, idx, q, GRADOS_LISOS);
        }
        let todos: Vec<u32> = por_color.into_iter().flat_map(|x| x.1).collect();
        let pares: Vec<[[f64; 3]; 2]> = aristas_vivas(&puntos, &todos, GRADOS_LISOS)
            .chunks_exact(2)
            .map(|p| [grandes[p[0] as usize], grandes[p[1] as usize]])
            .collect();
        c.aristas(e, desde, &pares);
    }
    c.terminar()
}

/// Lo que se ve de un modelo puesto en el croquis: que elementos (`None` el
/// apagado, y de que color el que lo tenga puesto a mano) y la caja que
/// corta, en sus metros.
struct Visto {
    elementos: Vec<Option<Option<u32>>>,
    corte: Option<[f64; 6]>,
}

impl Visto {
    fn de(m: &Modelo3D, p: &Modelo3d) -> Visto {
        let elementos = p.elementos.iter().map(|e| {
            if m.tipos_ocultos.contains(&e.tipo) {
                return None;
            }
            let a_mano = m.colores_por_tipo.get(&e.tipo);
            Some(a_mano.and_then(|t| color_de(t)).map(color_a_u32))
        });
        Visto {
            elementos: elementos.collect(),
            corte: m.seccion_en_el_modelo(),
        }
    }
}

/// **Los triangulos de un modelo, en el mundo**: los pone en `salida` con la
/// posicion relativa a `origen`. Devuelve si quedo algo.
pub(super) fn pintar(m: &Modelo3D, p: &Modelo3d, origen: Pt3, salida: &mut Modelo3d) -> bool {
    let visto = Visto::de(m, p);
    let o = p.origen;
    let base = salida.vertices.len() as u32;
    let primero = salida.elementos.len() as u32;
    let (cero, de_mundo) = (m.al_mundo(o[0], o[1], o[2]), |v: [f32; 3]| {
        let [x, y, z] = v.map(f64::from);
        mas(por(m.eje_x, x), mas(por(m.eje_y, y), por(m.eje_z, z)))
    });
    let cero = super::menos(cero, origen);
    let normal = |n: u32| {
        let b = |k: u32| f32::from((n >> (8 * k)) as u8 as i8);
        let v = de_mundo([b(0), b(1), b(2)]);
        if largo(v) < 1e-9 {
            return n;
        }
        let v = normalizado(v);
        crate::modelo3d::normal_a_u32([v.x as f32, v.y as f32, v.z as f32]) | (n & 0xff00_0000)
    };
    // El triangulo entra o no por su centro, como en el movil.
    let dentro = |ps: &[u32]| {
        let Some(c) = visto.corte else { return true };
        (0..3).all(|k| {
            let suma: f64 = ps
                .iter()
                .map(|i| f64::from(p.vertices[*i as usize].pos[k]))
                .sum();
            let x = suma / ps.len() as f64 + o[k];
            x >= c[k] && x <= c[k + 3]
        })
    };
    let pasa = |ps: &[u32]| {
        let e = p.vertices[ps[0] as usize].elemento as usize;
        visto.elementos.get(e).is_none_or(Option::is_some) && dentro(ps)
    };
    let mut hay = false;
    for (de, a, n) in [
        (&p.opacos, &mut salida.opacos, 3),
        (&p.transparentes, &mut salida.transparentes, 3),
        (&p.aristas, &mut salida.aristas, 2),
    ] {
        let antes = a.len();
        a.extend(
            de.chunks_exact(n)
                .filter(|t| pasa(t))
                .flatten()
                .map(|i| i + base),
        );
        hay |= a.len() > antes;
    }
    if !hay {
        return false;
    }
    salida.vertices.extend(p.vertices.iter().map(|v| {
        let q = mas(cero, de_mundo(v.pos));
        let a_mano = visto.elementos.get(v.elemento as usize).copied();
        crate::modelo3d::V3 {
            pos: [q.x as f32, q.y as f32, q.z as f32],
            normal: normal(v.normal),
            color: a_mano.flatten().flatten().unwrap_or(v.color),
            elemento: v.elemento + primero,
        }
    }));
    salida
        .elementos
        .extend(p.elementos.iter().map(|e| crate::modelo3d::Elemento {
            tipo: e.tipo.clone(),
            nombre: e.nombre.clone(),
            ..Default::default()
        }));
    true
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::croquis::malla::{Foto, Recursos, SinRecursos, a_modelo};
    use std::sync::Arc;

    /// Un muro de dos por uno y tres de alto, y un vidrio en milimetros.
    fn leido() -> Modelo3d {
        let mut c = Constructor3d::nuevo();
        let caja = |x: f64, y: f64, z: f64| -> (Vec<[f64; 3]>, Vec<u32>) {
            let p = (0..8)
                .map(|i| {
                    [
                        f64::from(i & 1) * x,
                        f64::from(i >> 1 & 1) * y,
                        f64::from(i >> 2) * z,
                    ]
                })
                .collect();
            let q = [
                [0, 1, 3, 2],
                [4, 5, 7, 6],
                [0, 1, 5, 4],
                [2, 3, 7, 6],
                [0, 2, 6, 4],
                [1, 3, 7, 5],
            ];
            (
                p,
                q.iter()
                    .flat_map(|q| [q[0], q[1], q[2], q[0], q[2], q[3]])
                    .collect(),
            )
        };
        let v = c.elemento("IfcWindow", "");
        let (p, i) = caja(500.0, 100.0, 1000.0);
        c.malla(v, &p, None, &i, [0.5, 0.7, 0.9, 0.4]);
        let e = c.elemento("IfcWall", "Muro 1");
        let (p, i) = caja(2000.0, 1000.0, 3000.0);
        c.malla(e, &p, None, &i, [1.0, 0.0, 0.0, 1.0]);
        let mut m = c.terminar();
        m.metros = 0.001;
        m
    }

    struct Con(Arc<Malla>);
    impl Recursos for Con {
        fn foto(&self, _: &str) -> Option<Arc<Foto>> {
            None
        }
        fn malla(&self, _: &str) -> Option<Arc<Malla>> {
            Some(self.0.clone())
        }
    }

    #[test]
    fn de_lo_leido_a_la_malla_del_movil() {
        let m = a_malla(&leido());
        assert_eq!((m.cuantos(), m.piezas.len()), (24, 2));
        assert_eq!(m.piezas[1].nombre, "Muro 1");
        assert_eq!(m.piezas[1].tipo, "IFCWALL");
        assert!(
            !m.piezas[0].nombre.is_empty(),
            "su tipo, si no tiene nombre"
        );
        assert_eq!((m.piezas[1].desde, m.piezas[1].hasta), (12, 24));
        assert_eq!(m.color(12), 0xffff_0000);
        let c = m.caja();
        for (a, b) in c.iter().zip([0.0, 0.0, 0.0, 2.0, 1.0, 3.0]) {
            assert!((a - b).abs() < 1e-3, "{c:?}");
        }
        assert_eq!(Malla::leer(&m.escribir()), Some(m));
    }

    #[test]
    fn se_pinta_entero_y_respeta_lo_que_el_movil_puso() {
        let ma = Arc::new(a_malla(&leido()));
        let con = |mas: &str| {
            let t = format!(
                r##"{{"modelos":[{{"id":"m","ruta":"r","nombre":"Casa","origen":{{"x":100.0,"y":0.0,"z":0.0}},"ejeX":{{"x":0.0,"y":40.0,"z":0.0}},"ejeY":{{"x":-40.0,"y":0.0,"z":0.0}},"ejeZ":{{"x":0.0,"y":0.0,"z":40.0}},"centro":{{"x":1.0,"y":0.5,"z":0.0}},"caja":[0.0,0.0,0.0,2.0,1.0,3.0]{mas}}}]}}"##
            );
            crate::croquis::leer(t.as_bytes()).unwrap()
        };
        let caras = |m: &Modelo3d, tipo: &str| {
            let de = |i: &u32| m.elementos[m.vertices[*i as usize].elemento as usize].tipo == tipo;
            let v = m.opacos.iter().chain(&m.transparentes);
            v.filter(|i| de(i)).count() / 3
        };
        let r = Con(ma.clone());
        let m = a_modelo(&con(""), &r);
        assert_eq!((caras(&m, "IFCWALL"), caras(&m, "IFCWINDOW")), (12, 12));
        assert!(!m.aristas.is_empty());
        // Girado y a escala: dos metros a lo largo de la Y del mundo.
        let muro: Vec<[f64; 3]> = m
            .vertices
            .iter()
            .filter(|v| m.elementos[v.elemento as usize].tipo == "IFCWALL")
            .map(|v| std::array::from_fn(|k| f64::from(v.pos[k]) + m.origen[k]))
            .collect();
        let lado = |k: usize| {
            let v = muro.iter().map(|p| p[k]);
            (
                v.clone().fold(f64::MAX, f64::min),
                v.fold(f64::MIN, f64::max),
            )
        };
        assert!((lado(1).0 + 40.0).abs() < 1e-2 && (lado(1).1 - 40.0).abs() < 1e-2);
        assert!((lado(0).0 - 80.0).abs() < 1e-2 && (lado(2).1 - 120.0).abs() < 1e-2);
        // Un tipo apagado, otro de otro color y la seccion a la mitad.
        let m = a_modelo(&con(r#","tiposOcultos":["IFCWINDOW"]"#), &r);
        assert_eq!((caras(&m, "IFCWALL"), caras(&m, "IFCWINDOW")), (12, 0));
        let m = a_modelo(&con(r##","coloresPorTipo":{"IFCWALL":"#00ff00"}"##), &r);
        let verde = color_a_u32([0.0, 1.0, 0.0, 1.0]);
        assert!(m.vertices.iter().any(|v| v.color == verde));
        let m = a_modelo(&con(r#","seccion":[0.0,0.0,0.0,1.0,1.0,0.5]"#), &r);
        assert!((1..12).contains(&caras(&m, "IFCWALL")));
        // Sin su fichero (aun no ha llegado), su caja.
        let m = a_modelo(&con(""), &SinRecursos);
        assert_eq!(caras(&m, "IFCWALL"), 0);
        assert!(m.lineas.len() >= 24);
    }
}
