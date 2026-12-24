//! **La espina suave de un trazo** (`EspinaDelTrazo.kt`): una curva de
//! Catmull-Rom centripeta por sus puntos, partida donde hace falta para que
//! no se le vean las esquinas y respetando las que alguien quiso. Es como
//! pinta el movil un trazo con tiempos, y lo que lleva dentro la pagina web
//! exportada ([`super::exportar`]): sin ella lo exportado saldria quebrado y
//! de un grueso parejo.

use super::{
    Pincel, Pt3, Trazo3D, anchos_del_mundo, escalar, largo, mas, menos, normalizado, p3, por,
    producto,
};

const NUDO_CASI_NULO: f64 = 1e-4;
const PARTICIONES: usize = 32;
const CASI_NADA: f64 = 1e-24;
const ANGULO_TOPE: f64 = 0.2;
const MUESTRAS: usize = 4096;
const TOLERANCIA_DEL_COCIDO: f64 = 0.02;
const COSENO_DE_ESQUINA: f64 = 0.5;
const COSENO_DE_PLIEGUE: f64 = 0.9;
const UMBRAL_DE_ESQUINA: f64 = 0.22;
const PASO_DE_LA_UNION: f64 = 0.22;
const POR_ESQUINA: usize = 16;

/// Una muestra: donde esta, hacia donde va, y de que tramo salio.
struct Muestra {
    p: Pt3,
    t: Pt3,
    tramo: usize,
    u: f64,
}

struct Obra {
    v: Vec<Muestra>,
    /// Las que quedan para la curva: los puntos de control van siempre.
    caben: usize,
}

impl Obra {
    fn emite(&mut self, p: Pt3, t: Pt3, tramo: usize, u: f64) {
        let mut t = t;
        if escalar(t, t) <= CASI_NADA
            && let Some(a) = self.v.last()
        {
            t = menos(p, a.p);
            if escalar(t, t) <= CASI_NADA {
                t = a.t;
            }
        }
        let l = largo(t);
        let t = if l * l > CASI_NADA {
            por(t, 1.0 / l)
        } else {
            p3(1.0, 0.0, 0.0)
        };
        self.v.push(Muestra { p, t, tramo, u });
    }
}

/// Un tramo de la curva: de `a` a `b`, con sus tangentes.
struct Tramo {
    a: Pt3,
    b: Pt3,
    m1: Pt3,
    m2: Pt3,
}

fn angulo(u: Pt3, v: Pt3) -> f64 {
    if escalar(u, u) <= CASI_NADA || escalar(v, v) <= CASI_NADA {
        return 0.0;
    }
    largo(producto(u, v)).atan2(escalar(u, v))
}

impl Tramo {
    fn nuevo(antes: Pt3, a: Pt3, b: Pt3, despues: Pt3) -> Tramo {
        let nudo = |p: Pt3, q: Pt3| {
            let d = menos(q, p);
            escalar(d, d).powf(0.25)
        };
        let (mut d0, mut d1, mut d2) = (nudo(antes, a), nudo(a, b), nudo(b, despues));
        if d1 < NUDO_CASI_NULO {
            d1 = 1.0;
        }
        if d0 < NUDO_CASI_NULO {
            d0 = d1;
        }
        if d2 < NUDO_CASI_NULO {
            d2 = d1;
        }
        let tangente = |p: Pt3, q: Pt3, r: Pt3, x: f64, y: f64| {
            let k = menos(por(menos(q, p), 1.0 / x), por(menos(r, p), 1.0 / (x + y)));
            por(mas(k, por(menos(r, q), 1.0 / y)), d1)
        };
        Tramo {
            a,
            b,
            m1: tangente(antes, a, b, d0, d1),
            m2: tangente(a, b, despues, d1, d2),
        }
    }

    fn parte(&self, o: &mut Obra, tol2: f64, tramo: usize) {
        let c = [
            self.a,
            mas(self.a, por(self.m1, 1.0 / 3.0)),
            menos(self.b, por(self.m2, 1.0 / 3.0)),
            self.b,
        ];
        self.entre(o, c, (0.0, 1.0), 0, tol2, tramo);
    }

    fn entre(
        &self,
        o: &mut Obra,
        c: [Pt3; 4],
        (u0, u1): (f64, f64),
        hondura: usize,
        tol2: f64,
        tramo: usize,
    ) {
        let cuerda = menos(c[3], c[0]);
        let cuerda2 = escalar(cuerda, cuerda);
        if cuerda2 > CASI_NADA {
            let d = largo(producto(menos(c[1], c[0]), cuerda))
                + largo(producto(menos(c[2], c[0]), cuerda));
            if d * d <= tol2 * cuerda2 {
                let (x, y, z) = (menos(c[1], c[0]), menos(c[2], c[1]), menos(c[3], c[2]));
                if angulo(x, y) + angulo(y, z) < ANGULO_TOPE {
                    return;
                }
            }
        } else {
            let (x, y) = (menos(c[1], c[0]), menos(c[2], c[3]));
            if escalar(x, x) <= tol2 && escalar(y, y) <= tol2 {
                return;
            }
        }
        if hondura >= PARTICIONES || o.caben == 0 {
            return;
        }
        let medio = |a: Pt3, b: Pt3| por(mas(a, b), 0.5);
        let (a, b, d) = (medio(c[0], c[1]), medio(c[1], c[2]), medio(c[2], c[3]));
        let (e, f) = (medio(a, b), medio(b, d));
        let m = medio(e, f);
        let um = (u0 + u1) * 0.5;
        self.entre(o, [c[0], a, e, m], (u0, um), hondura + 1, tol2, tramo);
        let d00 = 6.0 * um * um - 6.0 * um;
        let d10 = 3.0 * um * um - 4.0 * um + 1.0;
        let d11 = 3.0 * um * um - 2.0 * um;
        let t = mas(
            por(menos(self.a, self.b), d00),
            mas(por(self.m1, d10), por(self.m2, d11)),
        );
        if o.caben > 0 {
            o.caben -= 1;
            o.emite(m, t, tramo, um);
        }
        self.entre(o, [m, f, d, c[3]], (um, u1), hondura + 1, tol2, tramo);
    }
}

fn espina(p: &[Pt3], esquinas: &[usize], tolerancia: f64) -> Vec<Muestra> {
    let n = p.len();
    let mut o = Obra {
        v: Vec::new(),
        caben: MUESTRAS.saturating_sub(n),
    };
    if n < 2 {
        return o.v;
    }
    let mut quiebra = vec![false; n];
    for &i in esquinas {
        quiebra[i] = i > 0 && i < n - 1;
    }
    let mut fin = Pt3::default();
    for i in 0..n - 1 {
        let (a, b) = (p[i], p[i + 1]);
        let antes = if i == 0 || quiebra[i] { a } else { p[i - 1] };
        let despues = if i == n - 2 || quiebra[i + 1] {
            b
        } else {
            p[i + 2]
        };
        let t = Tramo::nuevo(antes, a, b, despues);
        o.emite(a, t.m1, i, 0.0);
        t.parte(&mut o, tolerancia * tolerancia, i);
        fin = t.m2;
    }
    o.emite(p[n - 1], fin, n - 2, 1.0);
    o.v
}

/// Las esquinas que alguien quiso: los quiebros del trazo y los pliegues de
/// la hoja.
fn esquinas_queridas(p: &[Pt3], normales: Option<&[Pt3]>) -> Vec<usize> {
    let mut v = Vec::new();
    for i in 1..p.len().saturating_sub(1) {
        let (a, b) = (menos(p[i], p[i - 1]), menos(p[i + 1], p[i]));
        let (la, lb) = (largo(a), largo(b));
        if la >= 1e-12 && lb >= 1e-12 && escalar(a, b) / (la * lb) < COSENO_DE_ESQUINA {
            v.push(i);
        }
    }
    if let Some(n) = normales.filter(|n| n.len() == p.len()) {
        for i in 1..n.len() {
            if escalar(n[i - 1], n[i]) < COSENO_DE_PLIEGUE {
                v.extend([i - 1, i]);
            }
        }
    }
    v
}

/// **Un trazo cocido** (`cocerEsqueleto`): por donde pasa y lo ancho que va
/// en cada muestra. `None` en los de antes de que hubiera tiempos, que se
/// pintan con sus puntos.
pub fn cocer(t: &Trazo3D) -> Option<(Vec<Pt3>, Vec<f64>)> {
    let (tiempos, calibre) = (t.tiempos.as_ref()?, t.calibre?);
    if t.puntos.len() < 2 {
        return None;
    }
    let esquinas = esquinas_queridas(&t.puntos, t.normales.as_deref());
    let e = espina(
        &t.puntos,
        &esquinas,
        (calibre * TOLERANCIA_DEL_COCIDO).max(1e-9),
    );
    let casa = |v: &Vec<f64>| v.len() == t.puntos.len();
    let interpola = |v: &Vec<f64>| -> Vec<f64> {
        e.iter()
            .map(|m| {
                let i = m.tramo.min(v.len() - 1);
                let j = (i + 1).min(v.len() - 1);
                v[i] * (1.0 - m.u) + v[j] * m.u
            })
            .collect()
    };
    let presiones = t.presiones.as_ref().filter(|v| casa(v)).map(interpola);
    let tiempos = Some(tiempos).filter(|v| casa(v)).map(interpola);
    let anchos = match presiones {
        Some(p) if t.pincel == Pincel::Redondo => {
            let mut recorrido = vec![0.0; e.len()];
            for i in 1..e.len() {
                recorrido[i] = recorrido[i - 1] + largo(menos(e[i].p, e[i - 1].p));
            }
            anchos_del_mundo(
                calibre,
                Some(&p),
                &recorrido,
                tiempos.as_deref(),
                true,
                true,
            )
        }
        _ => vec![calibre; e.len()],
    };
    // La union redondeada de una esquina: la misma muestra, repetida.
    let (mut p, mut a) = (Vec::new(), Vec::new());
    for (i, m) in e.iter().enumerate() {
        let giro = if i == 0 {
            0.0
        } else {
            escalar(e[i - 1].t, m.t).clamp(-1.0, 1.0).acos()
        };
        let cuantas = if giro > UMBRAL_DE_ESQUINA {
            ((giro / PASO_DE_LA_UNION).ceil() as usize).clamp(1, POR_ESQUINA)
        } else {
            0
        };
        for _ in 0..=cuantas {
            p.push(m.p);
            a.push(anchos[i]);
        }
    }
    if matches!(t.pincel, Pincel::Redondo | Pincel::Luz) {
        // Los domos de las dos puntas.
        let k = t.punta.ancho.clamp(0.2, 4.0) / 2.0;
        let (primera, ultima) = (e.first()?, e.last()?);
        let (a0, an) = (*a.first()?, *a.last()?);
        let mut antes = Vec::new();
        for d in (0..super::malla::SENOS_DEL_DOMO.len()).rev() {
            let s = super::malla::SENOS_DEL_DOMO[d];
            antes.push((
                menos(primera.p, por(primera.t, a0 * k * s)),
                a0 * super::malla::COSENOS_DEL_DOMO[d],
            ));
        }
        let (mut pp, mut aa): (Vec<Pt3>, Vec<f64>) = antes.into_iter().unzip();
        pp.append(&mut p);
        aa.append(&mut a);
        for (s, c) in super::malla::SENOS_DEL_DOMO
            .iter()
            .zip(super::malla::COSENOS_DEL_DOMO)
        {
            pp.push(mas(ultima.p, por(ultima.t, an * k * s)));
            aa.push(an * c);
        }
        (p, a) = (pp, aa);
    }
    Some((p, a))
}

/// Un marco por punto (dos perpendiculares a la tangente) por transporte
/// paralelo (`ExportarObj.marcos`): el tubo no se retuerce en las curvas.
pub fn marcos(p: &[Pt3]) -> Vec<(Pt3, Pt3)> {
    let n = p.len();
    let tangente = |i: usize| {
        let t = normalizado(menos(p[(i + 1).min(n - 1)], p[i.saturating_sub(1)]));
        if largo(t) < 1e-9 {
            p3(0.0, 1.0, 0.0)
        } else {
            t
        }
    };
    let cualquiera = |t: Pt3| {
        let otra = if t.z.abs() < 0.9 {
            p3(0.0, 0.0, 1.0)
        } else {
            p3(1.0, 0.0, 0.0)
        };
        normalizado(producto(t, otra))
    };
    let mut u = if n > 0 {
        cualquiera(tangente(0))
    } else {
        Pt3::default()
    };
    (0..n)
        .map(|i| {
            let t = tangente(i);
            let sin = menos(u, por(t, escalar(u, t)));
            u = if largo(sin) < 1e-9 {
                cualquiera(t)
            } else {
                normalizado(sin)
            };
            (u, normalizado(producto(t, u)))
        })
        .collect()
}
