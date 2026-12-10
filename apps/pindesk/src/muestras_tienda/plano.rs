//! **Un plano de planta creible, hecho aqui** (DXF R12, metros): el
//! departamento tipo de la «Obra Miraflores» con sus ejes, columnas, muros
//! rellenos, puertas, ventanas, mobiliario, nombres y areas de cada
//! ambiente, cotas encadenadas, norte, cuadro de areas y membrete. Para la
//! captura de la Store del visor de planos: no hace falta ningun binario en
//! el repositorio y se lee por el mismo camino que un plano de verdad.
//!
//! Solo usa `std`: se puede comprobar fuera de la app con `lector-cad`.

/// Un plano DXF en construccion: las entidades, ya en pares codigo/valor.
struct Dxf {
    e: Vec<(u16, String)>,
}

fn n(v: f64) -> String {
    format!("{v:.4}")
}

impl Dxf {
    fn par(&mut self, c: u16, v: impl Into<String>) {
        self.e.push((c, v.into()));
    }

    fn linea(&mut self, capa: &str, a: [f64; 2], b: [f64; 2]) {
        self.par(0, "LINE");
        self.par(8, capa);
        for (c, v) in [
            (10, a[0]),
            (20, a[1]),
            (30, 0.0),
            (11, b[0]),
            (21, b[1]),
            (31, 0.0),
        ] {
            self.par(c, n(v));
        }
    }

    fn rect(&mut self, capa: &str, a: [f64; 2], b: [f64; 2]) {
        self.linea(capa, [a[0], a[1]], [b[0], a[1]]);
        self.linea(capa, [b[0], a[1]], [b[0], b[1]]);
        self.linea(capa, [b[0], b[1]], [a[0], b[1]]);
        self.linea(capa, [a[0], b[1]], [a[0], a[1]]);
    }

    /// Un rectangulo relleno (un SOLID) con su contorno.
    fn macizo(&mut self, capa: &str, contorno: &str, a: [f64; 2], b: [f64; 2]) {
        self.par(0, "SOLID");
        self.par(8, capa);
        // El orden de SOLID: 1, 2, 4, 3 (el cuarto cruza).
        let p = [[a[0], a[1]], [b[0], a[1]], [a[0], b[1]], [b[0], b[1]]];
        for (k, q) in p.iter().enumerate() {
            self.par(10 + k as u16, n(q[0]));
            self.par(20 + k as u16, n(q[1]));
            self.par(30 + k as u16, n(0.0));
        }
        self.rect(contorno, a, b);
    }

    fn circulo(&mut self, capa: &str, c: [f64; 2], r: f64) {
        self.par(0, "CIRCLE");
        self.par(8, capa);
        for (k, v) in [(10, c[0]), (20, c[1]), (30, 0.0), (40, r)] {
            self.par(k, n(v));
        }
    }

    fn arco(&mut self, capa: &str, c: [f64; 2], r: f64, a0: f64, a1: f64) {
        self.par(0, "ARC");
        self.par(8, capa);
        for (k, v) in [
            (10, c[0]),
            (20, c[1]),
            (30, 0.0),
            (40, r),
            (50, a0),
            (51, a1),
        ] {
            self.par(k, n(v));
        }
    }

    /// Un texto; `centro`: centrado en `p` (en los dos sentidos).
    fn texto(&mut self, capa: &str, p: [f64; 2], alto: f64, t: &str, centro: bool) {
        self.par(0, "TEXT");
        self.par(8, capa);
        for (k, v) in [(10, p[0]), (20, p[1]), (30, 0.0), (40, alto)] {
            self.par(k, n(v));
        }
        self.par(1, t);
        if centro {
            self.par(72, "1");
            for (k, v) in [(11, p[0]), (21, p[1]), (31, 0.0)] {
                self.par(k, n(v));
            }
            self.par(73, "2");
        }
    }

    /// Una cota horizontal (`vertical` = false) o vertical entre `a` y `b`,
    /// con la linea a `d` del dibujo: extensiones, marcas a 45° y el valor.
    fn cota(&mut self, a: [f64; 2], b: [f64; 2], d: f64, vertical: bool) {
        let k = 0.12;
        if vertical {
            let x = d;
            self.linea(
                "COTAS",
                [a[0] - 0.1 * (a[0] - x).signum(), a[1]],
                [x - 0.15, a[1]],
            );
            self.linea(
                "COTAS",
                [b[0] - 0.1 * (b[0] - x).signum(), b[1]],
                [x - 0.15, b[1]],
            );
            self.linea("COTAS", [x, a[1]], [x, b[1]]);
            for y in [a[1], b[1]] {
                self.linea("COTAS", [x - k, y - k], [x + k, y + k]);
            }
            let m = (a[1] + b[1]) / 2.0;
            self.par(0, "TEXT");
            self.par(8, "COTAS");
            for (c, v) in [(10, x - 0.12), (20, m), (30, 0.0), (40, 0.2), (50, 90.0)] {
                self.par(c, n(v));
            }
            self.par(1, format!("{:.2}", (b[1] - a[1]).abs()));
            self.par(72, "1");
            for (c, v) in [(11, x - 0.12), (21, m), (31, 0.0)] {
                self.par(c, n(v));
            }
        } else {
            let y = d;
            self.linea(
                "COTAS",
                [a[0], a[1] - 0.1 * (a[1] - y).signum()],
                [a[0], y - 0.15],
            );
            self.linea(
                "COTAS",
                [b[0], b[1] - 0.1 * (b[1] - y).signum()],
                [b[0], y - 0.15],
            );
            self.linea("COTAS", [a[0], y], [b[0], y]);
            for x in [a[0], b[0]] {
                self.linea("COTAS", [x - k, y - k], [x + k, y + k]);
            }
            let m = (a[0] + b[0]) / 2.0;
            self.par(0, "TEXT");
            self.par(8, "COTAS");
            for (c, v) in [(10, m), (20, y + 0.12), (30, 0.0), (40, 0.2)] {
                self.par(c, n(v));
            }
            self.par(1, format!("{:.2}", (b[0] - a[0]).abs()));
            self.par(72, "1");
            for (c, v) in [(11, m), (21, y + 0.12), (31, 0.0)] {
                self.par(c, n(v));
            }
        }
    }

    /// Una puerta de `ancho` con la bisagra en `b`: la hoja abierta hacia
    /// `abierta` grados y el arco de su barrido desde `cerrada` (a lo largo
    /// del muro).
    fn puerta(&mut self, b: [f64; 2], ancho: f64, abierta: f64, cerrada: f64) {
        let r = abierta.to_radians();
        self.linea(
            "PUERTAS",
            b,
            [b[0] + ancho * r.cos(), b[1] + ancho * r.sin()],
        );
        self.arco(
            "PUERTAS",
            b,
            ancho,
            abierta.min(cerrada),
            abierta.max(cerrada),
        );
    }
}

/// Muros: (desde, hasta, grosor, huecos a lo largo `(desde, ancho)`).
type Muro = ([f64; 2], [f64; 2], f64, &'static [(f64, f64)]);

/// Los muros del departamento, por su eje (exteriores de 25 cm, tabiques de
/// 15). Los huecos son puertas y ventanas.
const MUROS: &[Muro] = &[
    // Fachada sur: ventanal de la sala, puerta de entrada, ventana de cocina.
    (
        [0.0, 0.0],
        [12.0, 0.0],
        0.25,
        &[(1.2, 3.0), (5.0, 1.0), (8.6, 2.0)],
    ),
    // Fachada norte: dormitorios y bano.
    (
        [0.0, 9.0],
        [12.0, 9.0],
        0.25,
        &[(1.0, 2.0), (4.6, 0.8), (8.5, 2.2)],
    ),
    ([0.0, 0.0], [0.0, 9.0], 0.25, &[(6.2, 1.6)]),
    ([12.0, 0.0], [12.0, 9.0], 0.25, &[(3.6, 1.2), (6.4, 1.8)]),
    // Tabiques.
    ([0.0, 5.0], [7.0, 5.0], 0.15, &[(4.7, 0.9)]),
    ([4.0, 5.0], [4.0, 9.0], 0.15, &[(0.4, 0.9)]),
    ([4.0, 6.8], [7.0, 6.8], 0.15, &[(0.5, 0.8)]),
    ([7.0, 3.0], [7.0, 9.0], 0.15, &[(2.7, 0.9)]),
    ([7.0, 3.0], [12.0, 3.0], 0.15, &[(0.4, 0.9), (2.7, 0.8)]),
    ([7.0, 5.5], [12.0, 5.5], 0.15, &[]),
    ([9.5, 3.0], [9.5, 5.5], 0.15, &[]),
];

/// Las fachadas: sus huecos son ventanas (menos la puerta de entrada).
fn es_ventana(muro: usize, hueco: (f64, f64)) -> bool {
    muro < 4 && !(muro == 0 && hueco.0 == 5.0)
}

/// Las puertas: bisagra, ancho, hacia donde queda la hoja abierta y donde
/// cierra (grados).
const PUERTAS: &[([f64; 2], f64, f64, f64)] = &[
    ([5.0, 0.125], 1.0, 90.0, 0.0),   // entrada
    ([4.7, 5.075], 0.9, 90.0, 0.0),   // hall
    ([3.925, 5.4], 0.9, 180.0, 90.0), // dormitorio 1
    ([4.5, 6.875], 0.8, 90.0, 0.0),   // bano
    ([7.075, 5.7], 0.9, 0.0, 90.0),   // dormitorio 2
    ([7.4, 3.075], 0.9, 90.0, 0.0),   // estudio
    ([9.7, 3.075], 0.8, 90.0, 0.0),   // lavanderia
];

/// Los ambientes: nombre, donde va el rotulo y la caja para el area.
const AMBIENTES: &[(&str, [f64; 2], [f64; 4])] = &[
    ("SALA - COMEDOR", [3.3, 3.6], [0.125, 0.125, 7.0, 4.925]),
    ("COCINA", [9.3, 1.4], [7.0, 0.125, 11.875, 2.925]),
    ("DORMITORIO 1", [2.0, 7.4], [0.125, 5.075, 3.925, 8.875]),
    ("BAÑO", [5.5, 8.2], [4.075, 6.875, 6.925, 8.875]),
    ("HALL", [6.2, 6.1], [4.075, 5.075, 6.925, 6.725]),
    ("DORMITORIO 2", [9.5, 7.6], [7.075, 5.575, 11.875, 8.875]),
    ("ESTUDIO", [7.95, 4.9], [7.075, 3.075, 9.425, 5.425]),
    ("LAVANDERÍA", [10.9, 4.35], [9.575, 3.075, 11.875, 5.425]),
];

fn area(c: [f64; 4]) -> f64 {
    (c[2] - c[0]) * (c[3] - c[1])
}

/// Los ejes: x (1-4) e y (A-C).
const EJES_X: [f64; 4] = [0.0, 4.0, 7.0, 12.0];
const EJES_Y: [f64; 3] = [0.0, 5.0, 9.0];

/// **Lo medido en la muestra** (puntos del plano): el ancho de la sala, de
/// cara a cara de sus muros, y despues su fondo hasta la fachada.
pub(crate) const MEDIDA: [[f64; 2]; 3] = [[6.925, 4.925], [0.125, 4.925], [0.125, 0.125]];
/// **La medida a medias** (los puntos ya puestos y donde engancha el
/// cursor): el largo del dormitorio 2.
pub(crate) const MIDIENDO: ([[f64; 2]; 1], [f64; 2]) = ([[7.075, 8.875]], [11.875, 8.875]);
/// Lo que se ve: el plano, sus cotas y el membrete.
pub(crate) const VISTA: [f64; 4] = [-2.6, -3.0, 21.0, 10.6];

/// **El DXF**, en bytes (R12, texto en Windows-1252 como pide
/// `$DWGCODEPAGE`).
pub(crate) fn dxf() -> Vec<u8> {
    let mut d = Dxf { e: Vec::new() };
    // Ejes, con sus circulos y letras.
    for (i, x) in EJES_X.iter().enumerate() {
        d.linea("EJES", [*x, -2.3], [*x, 10.4]);
        d.circulo("EJES", [*x, 10.8], 0.38);
        d.texto("EJES", [*x, 10.8], 0.32, &(i + 1).to_string(), true);
    }
    for (i, y) in EJES_Y.iter().enumerate() {
        d.linea("EJES", [-2.3, *y], [12.9, *y]);
        d.circulo("EJES", [-2.7, *y], 0.38);
        d.texto("EJES", [-2.7, *y], 0.32, ["A", "B", "C"][i], true);
    }
    // Muros: los trozos entre huecos, rellenos; en los huecos de fachada,
    // la ventana (tres lineas) y en los demas, nada (la puerta va aparte).
    for (k, (a, b, g, huecos)) in MUROS.iter().enumerate() {
        let horizontal = (b[1] - a[1]).abs() < 1e-9;
        let largo = if horizontal { b[0] - a[0] } else { b[1] - a[1] };
        let caja = |t0: f64, t1: f64| -> ([f64; 2], [f64; 2]) {
            if horizontal {
                ([a[0] + t0, a[1] - g / 2.0], [a[0] + t1, a[1] + g / 2.0])
            } else {
                ([a[0] - g / 2.0, a[1] + t0], [a[0] + g / 2.0, a[1] + t1])
            }
        };
        // Los exteriores se alargan medio grosor para cerrar las esquinas.
        let extra = if k < 4 { g / 2.0 } else { -0.0 };
        let mut t = -extra;
        for h in huecos.iter() {
            let (p, q) = caja(t, h.0);
            d.macizo("MUROS-RELLENO", "MUROS", p, q);
            t = h.0 + h.1;
            if es_ventana(k, *h) {
                let (p, q) = caja(h.0, h.0 + h.1);
                d.rect("VENTANAS", p, q);
                let (u, v) = if horizontal {
                    ([p[0], (p[1] + q[1]) / 2.0], [q[0], (p[1] + q[1]) / 2.0])
                } else {
                    ([(p[0] + q[0]) / 2.0, p[1]], [(p[0] + q[0]) / 2.0, q[1]])
                };
                d.linea("VENTANAS", u, v);
            }
        }
        let (p, q) = caja(t, largo + extra);
        d.macizo("MUROS-RELLENO", "MUROS", p, q);
    }
    // Columnas en los cruces de ejes del contorno y del centro.
    for x in EJES_X {
        for y in EJES_Y {
            let s = 0.18;
            d.macizo("COLUMNAS", "COLUMNAS", [x - s, y - s], [x + s, y + s]);
        }
    }
    for (b, ancho, abierta, cerrada) in PUERTAS {
        d.puerta(*b, *ancho, *abierta, *cerrada);
    }
    mobiliario(&mut d);
    for (nombre, p, caja) in AMBIENTES {
        d.texto("TEXTOS", *p, 0.24, nombre, true);
        d.texto(
            "AREAS",
            [p[0], p[1] - 0.42],
            0.18,
            &format!("{:.2} m²", area(*caja)),
            true,
        );
    }
    // Cotas encadenadas entre ejes y las totales, abajo y a la izquierda.
    for par in EJES_X.windows(2) {
        d.cota([par[0], -0.3], [par[1], -0.3], -1.3, false);
    }
    d.cota([0.0, -0.3], [12.0, -0.3], -2.0, false);
    for par in EJES_Y.windows(2) {
        d.cota([-0.3, par[0]], [-0.3, par[1]], -1.3, true);
    }
    d.cota([-0.3, 0.0], [-0.3, 9.0], -2.0, true);
    // Los huecos de la fachada sur, acotados por fuera.
    d.cota([1.2, -0.15], [4.2, -0.15], -0.7, false);
    d.cota([8.6, -0.15], [10.6, -0.15], -0.7, false);
    membrete(&mut d);
    escribir(&d)
}

fn mobiliario(d: &mut Dxf) {
    let m = "MOBILIARIO";
    // Sala: sofa en L, mesa de centro, comedor redondo con 4 sillas.
    d.rect(m, [0.4, 0.5], [3.0, 1.35]);
    d.rect(m, [0.4, 1.35], [1.25, 3.0]);
    d.rect(m, [1.7, 1.8], [2.7, 2.5]);
    d.circulo(m, [5.0, 2.5], 0.6);
    for (dx, dy) in [(0.85, 0.0), (-0.85, 0.0), (0.0, 0.85), (0.0, -0.85)] {
        let c: [f64; 2] = [5.0 + dx, 2.5 + dy];
        d.rect(m, [c[0] - 0.22, c[1] - 0.22], [c[0] + 0.22, c[1] + 0.22]);
    }
    // Cocina: encimera en L, lavadero y cuatro hornillas.
    d.rect(m, [7.3, 2.3], [11.8, 2.9]);
    d.rect(m, [11.2, 0.2], [11.8, 2.3]);
    d.rect(m, [8.0, 2.4], [8.8, 2.8]);
    for (x, y) in [(9.6, 2.45), (10.0, 2.45), (9.6, 2.75), (10.0, 2.75)] {
        d.circulo(m, [x, y], 0.12);
    }
    // Dormitorios: camas con velador y armario.
    for (c, ancho) in [([1.9, 7.6], 1.6), ([9.4, 7.4], 1.4)] {
        let (x0, x1) = (c[0] - ancho / 2.0, c[0] + ancho / 2.0);
        d.rect(m, [x0, c[1] - 1.0], [x1, 8.8]);
        d.rect(m, [x0 + 0.1, 8.2], [x1 - 0.1, 8.7]);
        d.rect(m, [x1 + 0.1, 8.3], [x1 + 0.55, 8.8]);
    }
    d.rect(m, [0.2, 5.15], [2.6, 5.75]);
    d.rect(m, [10.0, 5.65], [11.8, 6.25]);
    // Estudio: escritorio y silla.
    d.rect(m, [8.7, 3.4], [9.35, 5.3]);
    d.circulo(m, [8.35, 3.75], 0.22);
    // Bano: inodoro, lavatorio y ducha.
    d.rect(m, [4.25, 8.35], [4.75, 8.8]);
    d.circulo(m, [4.5, 8.05], 0.25);
    d.rect(m, [5.3, 8.4], [6.0, 8.8]);
    d.circulo(m, [5.65, 8.6], 0.15);
    d.rect(m, [6.0, 7.0], [6.85, 7.85]);
    d.linea(m, [6.0, 7.0], [6.85, 7.85]);
    d.linea(m, [6.0, 7.85], [6.85, 7.0]);
    // Lavanderia: lavadora y lavadero.
    d.rect(m, [9.8, 4.7], [10.5, 5.4]);
    d.circulo(m, [10.15, 5.05], 0.25);
    d.rect(m, [10.7, 4.7], [11.4, 5.4]);
}

/// El norte, el cuadro de areas y el membrete, a la derecha del plano.
fn membrete(d: &mut Dxf) {
    let t = "MEMBRETE";
    // Norte.
    d.circulo(t, [15.0, 8.6], 0.8);
    d.linea(t, [15.0, 7.6], [15.0, 9.8]);
    d.linea(t, [14.7, 9.2], [15.0, 9.8]);
    d.linea(t, [15.3, 9.2], [15.0, 9.8]);
    d.texto(t, [15.0, 10.15], 0.3, "N", true);
    // Cuadro de areas.
    let (x0, x1, y_top) = (13.6, 20.4, 7.0);
    d.texto(t, [x0, y_top + 0.3], 0.26, "CUADRO DE ÁREAS", false);
    let mut y = y_top;
    let mut total = 0.0;
    for (nombre, _, caja) in AMBIENTES {
        d.linea(t, [x0, y], [x1, y]);
        d.texto("TEXTOS", [x0 + 0.15, y - 0.42], 0.2, nombre, false);
        d.texto(
            "AREAS",
            [x1 - 1.3, y - 0.42],
            0.2,
            &format!("{:.2} m²", area(*caja)),
            false,
        );
        total += area(*caja);
        y -= 0.6;
    }
    d.linea(t, [x0, y], [x1, y]);
    d.texto(t, [x0 + 0.15, y - 0.42], 0.22, "ÁREA ÚTIL", false);
    d.texto(
        t,
        [x1 - 1.3, y - 0.42],
        0.22,
        &format!("{total:.2} m²"),
        false,
    );
    y -= 0.6;
    d.linea(t, [x0, y], [x1, y]);
    d.linea(t, [x0, y_top], [x0, y]);
    d.linea(t, [x1, y_top], [x1, y]);
    // Membrete.
    let (b0, b1) = (-2.6, 1.6);
    d.rect(t, [x0, b0], [x1, b1]);
    for yy in [0.6, -0.4, -1.4] {
        d.linea(t, [x0, yy], [x1, yy]);
    }
    d.linea(t, [17.2, -0.4], [17.2, b0]);
    d.texto(t, [x0 + 0.2, 1.05], 0.34, "OBRA MIRAFLORES", false);
    d.texto(
        t,
        [x0 + 0.2, 0.05],
        0.22,
        "Departamento tipo 302 · Arquitectura",
        false,
    );
    d.texto(t, [x0 + 0.2, -0.95], 0.22, "PLANTA DISTRIBUCIÓN", false);
    d.texto(t, [x0 + 0.2, -1.95], 0.2, "ESC. 1:50", false);
    d.texto(t, [17.4, -1.95], 0.2, "LÁMINA A-02", false);
    d.texto(t, [x0 + 0.2, -2.35], 0.14, "Dic. 2026", false);
}

/// Las capas: nombre y color (ACI).
const CAPAS: &[(&str, u8)] = &[
    ("EJES", 1),
    ("MUROS", 7),
    ("MUROS-RELLENO", 8),
    ("COLUMNAS", 7),
    ("PUERTAS", 2),
    ("VENTANAS", 4),
    ("MOBILIARIO", 9),
    ("TEXTOS", 7),
    ("AREAS", 3),
    ("COTAS", 3),
    ("MEMBRETE", 7),
];

fn escribir(d: &Dxf) -> Vec<u8> {
    let mut s = String::new();
    let mut par = |c: u16, v: &str| {
        s.push_str(&format!("{c}\n{v}\n"));
    };
    par(0, "SECTION");
    par(2, "HEADER");
    par(9, "$ACADVER");
    par(1, "AC1009");
    par(9, "$DWGCODEPAGE");
    par(3, "ANSI_1252");
    par(9, "$INSUNITS");
    par(70, "6");
    par(0, "ENDSEC");
    par(0, "SECTION");
    par(2, "TABLES");
    par(0, "TABLE");
    par(2, "LAYER");
    par(70, &CAPAS.len().to_string());
    for (nombre, color) in CAPAS {
        par(0, "LAYER");
        par(2, nombre);
        par(70, "0");
        par(62, &color.to_string());
        par(6, "CONTINUOUS");
    }
    par(0, "ENDTAB");
    par(0, "ENDSEC");
    par(0, "SECTION");
    par(2, "ENTITIES");
    for (c, v) in &d.e {
        par(*c, v);
    }
    par(0, "ENDSEC");
    par(0, "EOF");
    // Windows-1252: lo que se usa aqui (tildes, ñ, ², ·) esta en Latin-1.
    s.chars()
        .map(|c| u8::try_from(u32::from(c)).unwrap_or(b'?'))
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_plano_trae_sus_capas_y_cada_ambiente_con_su_area() {
        let b = dxf();
        let s: String = b.iter().map(|c| char::from(*c)).collect();
        assert!(s.starts_with("0\nSECTION\n2\nHEADER\n"));
        assert!(s.trim_end().ends_with("EOF"));
        for (capa, _) in CAPAS {
            assert!(s.contains(&format!("8\n{capa}\n")), "sin nada en {capa}");
        }
        assert!(s.contains("DORMITORIO 2"));
        // El area de la sala, de cara a cara de sus muros.
        assert!(s.contains("33.00 m²"), "sala: {}", area(AMBIENTES[0].2));
        // En Windows-1252: la ñ es un solo byte.
        assert!(b.windows(4).any(|w| w == b"BA\xd1O"));
        // Caso negativo: nada fuera de Latin-1 que saliera como «?».
        assert!(!s.contains('?'));
    }

    #[test]
    fn los_huecos_caben_en_sus_muros() {
        for (a, b, _, huecos) in MUROS {
            let largo = (b[0] - a[0]).abs() + (b[1] - a[1]).abs();
            for (desde, ancho) in huecos.iter() {
                assert!(
                    *desde > 0.0 && desde + ancho < largo,
                    "{a:?}-{b:?}: {desde}"
                );
            }
        }
    }
}
