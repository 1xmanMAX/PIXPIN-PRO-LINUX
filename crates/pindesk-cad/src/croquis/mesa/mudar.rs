//! **Mover, girar, escalar y reflejar lo elegido** (24-dic-2026). La cuenta
//! se hace una vez, sobre un punto, y vale para todo lo que lleva el croquis
//! (`cambiarLaSeleccion` de Android): los puntos de un trazo, las esquinas de
//! una imagen, el origen y los ejes de un modelo, el centro de un cuerpo.
//!
//! Dos cosas que alli no: las perpendiculares del trazo (`normal`,
//! `normales`, `ejeDeLaPunta`) giran con el —si no, la banda de un rodillo
//! girado seguia tumbada en la hoja de antes—, y el centro es el de la caja,
//! no la media de los puntos, que en un trazo a mano se va hacia donde se
//! dibujo despacio.

use super::*;
use crate::croquis::Espejo3D;

/// Un cambio de sitio de algo del croquis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mudanza {
    Correr(Pt3),
    /// Alrededor de un eje (unitario) por `centro`, en radianes.
    Girar {
        centro: Pt3,
        eje: Pt3,
        radianes: f64,
    },
    /// Cuanto por cada eje del mundo, con `centro` quieto.
    Escalar {
        centro: Pt3,
        por: Pt3,
    },
    /// Al otro lado de un plano.
    Reflejar {
        punto: Pt3,
        normal: Pt3,
    },
}

impl Mudanza {
    pub fn de_espejo(e: &Espejo3D) -> Mudanza {
        Mudanza::Reflejar {
            punto: e.punto,
            normal: normalizado(e.normal),
        }
    }

    pub fn punto(&self, p: Pt3) -> Pt3 {
        match *self {
            Mudanza::Correr(d) => mas(p, d),
            Mudanza::Girar { centro, .. } => mas(centro, self.direccion(menos(p, centro))),
            Mudanza::Escalar { centro, por: k } => {
                let v = menos(p, centro);
                mas(centro, p3(v.x * k.x, v.y * k.y, v.z * k.z))
            }
            Mudanza::Reflejar { punto, .. } => mas(punto, self.direccion(menos(p, punto))),
        }
    }

    /// Una direccion: gira y se refleja, pero no esta en ningun sitio.
    pub fn direccion(&self, d: Pt3) -> Pt3 {
        match *self {
            // Rodrigues.
            Mudanza::Girar { eje, radianes, .. } => {
                let (s, c) = radianes.sin_cos();
                mas(
                    mas(por(d, c), por(producto(eje, d), s)),
                    por(eje, escalar(eje, d) * (1.0 - c)),
                )
            }
            Mudanza::Reflejar { normal, .. } => menos(d, por(normal, 2.0 * escalar(d, normal))),
            _ => d,
        }
    }

    /// Si no cambia nada.
    pub fn nula(&self) -> bool {
        match *self {
            Mudanza::Correr(d) => largo(d) < 1e-9,
            Mudanza::Girar { radianes, .. } => {
                (radianes / std::f64::consts::TAU).fract().abs() < 1e-9
            }
            Mudanza::Escalar { por: k, .. } => largo(menos(k, p3(1.0, 1.0, 1.0))) < 1e-9,
            Mudanza::Reflejar { .. } => false,
        }
    }
}

fn leer_punto(j: Option<&Json>) -> Option<Pt3> {
    let o = j?.como_objeto()?;
    let n = |k: &str| o.obtener(k)?.contenido()?.parse::<f64>().ok();
    Some(p3(n("x")?, n("y")?, n("z")?))
}

/// Pone un punto en su sitio nuevo. Una cifra que no cambia se queda como
/// estaba escrita, y lo que el punto lleve de mas, tambien.
fn escribir_punto(j: &Json, antes: Pt3, despues: Pt3) -> Json {
    let Some(o) = j.como_objeto() else {
        return j.clone();
    };
    let mut o = o.clone();
    for (k, a, b) in [
        ("x", antes.x, despues.x),
        ("y", antes.y, despues.y),
        ("z", antes.z, despues.z),
    ] {
        if (a - b).abs() > 1e-12 {
            o.poner(k, numero(b));
        }
    }
    Json::Objeto(o)
}

/// Pasa por `f` el punto (o la lista de puntos) de `clave`, si lo hay.
fn cada_punto(o: &mut Objeto, clave: &str, f: &dyn Fn(Pt3) -> Pt3) {
    let uno = |j: &Json| match leer_punto(Some(j)) {
        Some(p) => escribir_punto(j, p, f(p)),
        None => j.clone(),
    };
    let nuevo = match o.obtener(clave) {
        Some(Json::Lista(l)) => Json::Lista(l.iter().map(uno).collect()),
        Some(j @ Json::Objeto(_)) => uno(j),
        _ => return,
    };
    o.poner(clave, nuevo);
}

/// **Muda una cosa del croquis** de la lista `lista`.
pub fn mudar(lista: &str, o: &mut Objeto, m: &Mudanza) {
    let punto = |p: Pt3| m.punto(p);
    let direccion = |d: Pt3| m.direccion(d);
    match lista {
        "trazos" => {
            cada_punto(o, "puntos", &punto);
            for k in ["normal", "normales", "ejeDeLaPunta"] {
                cada_punto(o, k, &direccion);
            }
        }
        "imagenes" => cada_punto(o, "esquinas", &punto),
        "modelos" => {
            // Los ejes llevan dentro la escala: la punta de cada uno se muda
            // como cualquier punto.
            let Some(origen) = leer_punto(o.obtener("origen")) else {
                return;
            };
            let nuevo = m.punto(origen);
            cada_punto(o, "origen", &punto);
            for k in ["ejeX", "ejeY", "ejeZ"] {
                cada_punto(o, k, &|e| menos(m.punto(mas(origen, e)), nuevo));
            }
        }
        "laminas" => {
            cada_punto(o, "perfil", &punto);
            cada_punto(o, "otroPerfil", &punto);
            cada_punto(o, "direccion", &direccion);
            cada_punto(o, "direcciones", &direccion);
            if let Some(Json::Objeto(e)) = o.obtener("esfera") {
                let mut e = e.clone();
                mudar_cuerpo(&mut e, m);
                o.poner("esfera", Json::Objeto(e));
            }
        }
        _ => {}
    }
}

/// Un cuerpo: su centro, hacia donde miran sus ejes y cuanto mide.
fn mudar_cuerpo(o: &mut Objeto, m: &Mudanza) {
    cada_punto(o, "centro", &|p| m.punto(p));
    let mundo = [p3(1.0, 0.0, 0.0), p3(0.0, 1.0, 0.0), p3(0.0, 0.0, 1.0)];
    let suyos: [Pt3; 3] = std::array::from_fn(|k| {
        o.obtener("ejes")
            .and_then(Json::como_lista)
            .and_then(|l| leer_punto(l.get(k)))
            .unwrap_or(mundo[k])
    });
    match *m {
        Mudanza::Girar { .. } | Mudanza::Reflejar { .. } => {
            let v = suyos.map(|e| punto_json(limpio(normalizado(m.direccion(e)))));
            o.poner("ejes", Json::Lista(v.to_vec()));
        }
        Mudanza::Escalar { por: k, .. } => {
            // Parejo, el radio; si no, el estirado de cada eje segun cuanto
            // mire hacia donde se estira (`deformarLaSeleccion`).
            if (k.x - k.y).abs() < 1e-12 && (k.y - k.z).abs() < 1e-12 {
                let r = o
                    .obtener("radio")
                    .and_then(Json::contenido)
                    .and_then(|t| t.parse::<f64>().ok())
                    .unwrap_or(0.0);
                o.poner("radio", numero(r * k.x));
            } else {
                let cuanto = |e: Pt3| {
                    1.0 + (k.x - 1.0) * e.x.abs()
                        + (k.y - 1.0) * e.y.abs()
                        + (k.z - 1.0) * e.z.abs()
                };
                let s = leer_punto(o.obtener("escala")).unwrap_or(p3(1.0, 1.0, 1.0));
                o.poner(
                    "escala",
                    punto_json(p3(
                        s.x * cuanto(suyos[0]),
                        s.y * cuanto(suyos[1]),
                        s.z * cuanto(suyos[2]),
                    )),
                );
            }
        }
        Mudanza::Correr(_) => {}
    }
}

// ------------------------------------------------------------ el gesto

/// Girando o escalando con el raton.
pub(super) struct Manejo {
    pub(super) centro: Pt3,
    /// La del plano de trabajo: el eje del giro si no se ata a otro.
    normal: Pt3,
    /// Donde empezo el raton: el angulo, o los pixeles hasta el centro.
    arranque: Option<f64>,
    /// Los radianes, o cuantas veces.
    valor: f64,
}

/// El giro va de quince en quince grados, y la escala de cinco en cinco
/// centesimas; con Ctrl, sueltos.
const PASO_DEL_GIRO: f64 = 15.0;
const PASO_DE_LA_ESCALA: f64 = 0.05;
/// Desde mas cerca del centro que esto (px), la escala seria a saltos.
const LO_MENOS_DEL_CENTRO: f64 = 30.0;

impl Mesa {
    /// El centro de lo elegido: por donde gira y se escala.
    pub fn centro_de_lo_elegido(&self) -> Option<Pt3> {
        let (mut a, mut b) = (
            p3(f64::MAX, f64::MAX, f64::MAX),
            p3(f64::MIN, f64::MIN, f64::MIN),
        );
        let puntos = self.elegidos.iter().flat_map(|id| self.lineas_de(id));
        for q in puntos.flatten() {
            a = p3(a.x.min(q.x), a.y.min(q.y), a.z.min(q.z));
            b = p3(b.x.max(q.x), b.y.max(q.y), b.z.max(q.z));
        }
        (a.x <= b.x).then(|| por(mas(a, b), 0.5))
    }

    pub(super) fn empezar_a_manejar(&mut self, h: Herramienta) -> bool {
        self.cancelar();
        let Some(centro) = self.centro_de_lo_elegido() else {
            return false;
        };
        self.herramienta = h;
        self.en_curso = vec![centro];
        self.manejo = Some(Manejo {
            centro,
            normal: self.plano.ejes().2,
            arranque: None,
            valor: if h == Herramienta::Girar { 0.0 } else { 1.0 },
        });
        true
    }

    fn eje_del_manejo(&self, normal: Pt3) -> Pt3 {
        let ejes = [p3(1.0, 0.0, 0.0), p3(0.0, 1.0, 0.0), p3(0.0, 0.0, 1.0)];
        self.eje.map_or(normal, |k| ejes[k])
    }

    pub(super) fn manejar(&mut self, p: Pt, m: &Mirada, mods: Mods) {
        let Some((centro, normal)) = self.manejo.as_ref().map(|x| (x.centro, x.normal)) else {
            return;
        };
        let eje = self.eje_del_manejo(normal);
        let girando = self.herramienta == Herramienta::Girar;
        let ahora = if girando {
            // El angulo del raton alrededor del centro, en el plano del giro.
            let plano = Plano3D {
                punto: centro,
                normal: eje,
            };
            let Some((q, t)) = plano.corte(&m.rayo(p)) else {
                return;
            };
            if t <= 0.0 {
                return;
            }
            let (u, v) = base_de(eje);
            let d = menos(q, centro);
            escalar(d, v).atan2(escalar(d, u))
        } else {
            let Some(c) = m.a_pantalla(centro) else {
                return;
            };
            lejos(p, c).max(1.0)
        };
        let Some(x) = &mut self.manejo else { return };
        let desde = *x.arranque.get_or_insert(if girando {
            ahora
        } else {
            ahora.max(LO_MENOS_DEL_CENTRO * m.escala)
        });
        x.valor = if girando {
            let mut g = (ahora - desde).to_degrees();
            g -= 360.0 * (g / 360.0).round();
            if !mods.ctrl {
                g = (g / PASO_DEL_GIRO).round() * PASO_DEL_GIRO;
            }
            g.to_radians()
        } else {
            let k = ahora / desde;
            if mods.ctrl {
                k
            } else {
                ((k / PASO_DE_LA_ESCALA).round() * PASO_DE_LA_ESCALA).max(PASO_DE_LA_ESCALA)
            }
        };
    }

    /// Otro eje: el raton vuelve a empezar desde donde esta.
    pub(super) fn cambiar_de_eje(&mut self) {
        if let Some(x) = &mut self.manejo {
            x.arranque = None;
            x.valor = if self.herramienta == Herramienta::Girar {
                0.0
            } else {
                1.0
            };
        }
    }

    /// Lo que se le esta haciendo a lo elegido, para verlo antes de soltar.
    pub(super) fn mudanza(&self) -> Option<Mudanza> {
        if let Some(a) = &self.agarre {
            return Some(Mudanza::Correr(a.delta));
        }
        let x = self.manejo.as_ref()?;
        Some(match self.herramienta {
            Herramienta::Girar => Mudanza::Girar {
                centro: x.centro,
                eje: self.eje_del_manejo(x.normal),
                radianes: x.valor,
            },
            _ => Mudanza::Escalar {
                centro: x.centro,
                por: match self.eje {
                    Some(0) => p3(x.valor, 1.0, 1.0),
                    Some(1) => p3(1.0, x.valor, 1.0),
                    Some(_) => p3(1.0, 1.0, x.valor),
                    None => p3(x.valor, x.valor, x.valor),
                },
            },
        })
    }

    pub(super) fn acabar_de_manejar(&mut self) -> bool {
        let m = self.mudanza();
        self.cancelar();
        if let Some(m) = m {
            self.mudar_lo_elegido(&m);
        }
        true
    }

    /// Lo escrito con el teclado: grados, o cuantas veces. `None` si no se
    /// entiende o no vale (una escala de cero lo aplastaria todo).
    pub(super) fn valor_escrito(&self, texto: &str) -> Option<f64> {
        let v = texto.replace(',', ".").parse::<f64>().ok()?;
        match self.herramienta {
            Herramienta::Girar => Some(v.to_radians()),
            _ => (1e-3..=1e3).contains(&v).then_some(v),
        }
    }

    pub(super) fn poner_valor(&mut self, v: f64) {
        if let Some(x) = &mut self.manejo {
            x.valor = v;
        }
    }

    pub(super) fn rotulo_del_manejo(&self) -> Option<String> {
        let x = self.manejo.as_ref()?;
        let girando = self.herramienta == Herramienta::Girar;
        Some(match (girando, self.cifras.is_empty()) {
            (true, true) => format!("{:.1}°", x.valor.to_degrees()),
            (true, false) => format!("{}°", self.cifras),
            (false, true) => format!("× {:.2}", x.valor),
            (false, false) => format!("× {}", self.cifras),
        })
    }

    /// Lo hace de verdad, en un solo paso para deshacer.
    pub fn mudar_lo_elegido(&mut self, m: &Mudanza) -> bool {
        if m.nula() {
            return false;
        }
        self.en_lo_elegido(&MUDABLES, |l, o| mudar(l, o, m))
    }

    // ---- el espejo

    /// El espejo del croquis, si lo hay y se esta dibujando con el.
    pub fn espejo(&self) -> Option<Espejo3D> {
        self.c
            .espejo
            .filter(|e| self.espejo_puesto && largo(e.normal) > 0.5)
    }

    /// Lo que se acaba de poner y su reflejo, si hay espejo
    /// (`Croquis3DControlador.soltar`). Uno mas y no una copia atada: se
    /// borra o se mueve por su cuenta. Lo que cae justo en el espejo no se
    /// repite.
    pub(super) fn con_su_reflejo(&mut self, c: Option<Cambio>) -> Vec<Cambio> {
        let mut v: Vec<Cambio> = c.into_iter().collect();
        let Some(m) = self.espejo().map(|e| Mudanza::de_espejo(&e)) else {
            return v;
        };
        if let Some(Cambio::Cosa {
            lista,
            despues: Some(Json::Objeto(o)),
            ..
        }) = v.first()
        {
            let lista = lista.clone();
            let reflejado = reflejo(&lista, o, &m);
            v.extend(reflejado.and_then(|r| self.doc.anadir(&lista, r)));
        }
        v
    }

    /// **Una copia de lo elegido al otro lado** del plano, elegida.
    pub fn reflejar_lo_elegido(&mut self, m: &Mudanza) -> bool {
        let mut v = Vec::new();
        let mut nuevos = BTreeSet::new();
        for id in self.elegidos.clone() {
            for l in COSAS {
                let copia = self.doc.cosa(l, &id).and_then(|o| reflejo(l, o, m));
                if let Some(c) = copia.and_then(|o| self.doc.anadir(l, o)) {
                    if let Cambio::Cosa { id, .. } = &c {
                        nuevos.insert(id.clone());
                    }
                    v.push(c);
                }
            }
        }
        if v.is_empty() {
            return false;
        }
        self.elegidos = nuevos;
        self.anotar(v)
    }

    /// El eje que se trazo de `a` a `b`, con la hoja de perpendicular
    /// `normal`: con algo elegido, su reflejo; sin nada, el espejo del
    /// croquis (el mismo que pone el movil).
    pub(super) fn espejo_de(&mut self, a: Pt3, b: Pt3, normal: Pt3) -> bool {
        let eje = normalizado(menos(b, a));
        let n = normalizado(producto(eje, normal));
        // Un eje de punta no da plano: reflejar mandaria las cosas a
        // cualquier sitio.
        if largo(menos(b, a)) < 1e-6 || largo(n) < 0.5 {
            return false;
        }
        let e = Espejo3D {
            punto: limpio(a),
            direccion: limpio(eje),
            normal: limpio(n),
        };
        if !self.elegidos.is_empty() {
            return self.reflejar_lo_elegido(&Mudanza::de_espejo(&e));
        }
        let mut o = Objeto::nuevo();
        for (k, p) in [
            ("punto", e.punto),
            ("direccion", e.direccion),
            ("normal", e.normal),
        ] {
            o.poner(k, punto_json(p));
        }
        self.espejo_puesto = true;
        let c = self.doc.poner_campo("espejo", Some(Json::Objeto(o)));
        self.anotar(c.into_iter().collect())
    }

    pub(super) fn quitar_el_espejo(&mut self) -> bool {
        let c = self.doc.poner_campo("espejo", None);
        self.anotar(c.into_iter().collect())
    }
}

/// Una copia de `o` al otro lado, con otro `id`. Nada si es ella misma.
fn reflejo(lista: &str, o: &Objeto, m: &Mudanza) -> Option<Objeto> {
    let mut r = o.clone();
    mudar(lista, &mut r, m);
    let clave = match lista {
        "trazos" => "puntos",
        "imagenes" => "esquinas",
        _ => "origen",
    };
    let puntos = |o: &Objeto| -> Vec<Pt3> {
        match o.obtener(clave) {
            Some(Json::Lista(l)) => l.iter().filter_map(|j| leer_punto(Some(j))).collect(),
            j => leer_punto(j).into_iter().collect(),
        }
    };
    let (a, b) = (puntos(o), puntos(&r));
    let en_el_espejo =
        lista == "trazos" && a.iter().zip(&b).all(|(p, q)| largo(menos(*p, *q)) < 1e-6);
    if en_el_espejo {
        return None;
    }
    r.poner("id", Json::cadena(nuevo_id()));
    Some(r)
}

/// Dos perpendiculares a `n` y entre ellas.
pub(super) fn base_de(n: Pt3) -> (Pt3, Pt3) {
    let a = if n.z.abs() < 0.9 {
        p3(0.0, 0.0, 1.0)
    } else {
        p3(1.0, 0.0, 0.0)
    };
    let u = normalizado(menos(a, por(n, escalar(a, n))));
    (u, normalizado(producto(n, u)))
}
