//! **La forma de un mensaje de video corto** (27-dic-2026, Android
//! `FormaDeVideo.kt`, como en el iPhone): un circulo, un cuadrado, un corazon
//! o un hexagono. Va en el nombre del fichero
//! —`videomensaje-<forma>-<yyyyMMdd_HHmmss>.mp4`— para que se vea igual en
//! todos los aparatos: ni [`PREFIJO`] ni [`FormaDeVideo::id`] se pueden
//! cambiar.
//!
//! Aqui, sin pantalla: que dice un nombre, el contorno de cada forma (el
//! recorte y el aro salen de los mismos puntos) y las medidas con que viaja.

/// Como empieza el nombre de un mensaje de video corto.
pub const PREFIJO: &str = "videomensaje-";
/// El lado mayor del video, en pixeles (28-dic-2026, como en el movil: antes
/// 480): siempre cuadrado y derecho.
pub const LADO: u32 = 1080;
/// Lo mas que dura.
pub const MAXIMO_MS: i64 = 60_000;
/// Menos que esto es un resbalon en el boton, no un mensaje.
pub const MINIMO_MS: i64 = 700;
/// Fotogramas por segundo.
pub const FPS: u32 = 30;
/// Lo que mide en el chat, en pixeles logicos.
pub const EN_EL_CHAT: f32 = 236.0;

/// El lado del cuadrado que sale de un fotograma de `ancho` x `alto`: el suyo,
/// sin pasar de [`LADO`] y par (`ComprimirVideoCorto.lado`).
pub fn lado(ancho: u32, alto: u32) -> u32 {
    (ancho.min(alto).min(LADO) / 2 * 2).max(16)
}

/// Los bits por segundo de la imagen de un cuadrado de `lado`
/// (`ComprimirVideoCorto.bits`).
pub fn bits(lado: u32) -> u32 {
    match lado {
        1000.. => 4_500_000,
        700.. => 2_500_000,
        _ => 1_000_000,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FormaDeVideo {
    #[default]
    Circulo,
    Cuadrado,
    Corazon,
    Hexagono,
}

impl FormaDeVideo {
    pub const TODAS: [FormaDeVideo; 4] = [
        FormaDeVideo::Circulo,
        FormaDeVideo::Cuadrado,
        FormaDeVideo::Corazon,
        FormaDeVideo::Hexagono,
    ];

    /// Como se escribe en el nombre del fichero.
    pub fn id(self) -> &'static str {
        match self {
            FormaDeVideo::Circulo => "circulo",
            FormaDeVideo::Cuadrado => "cuadrado",
            FormaDeVideo::Corazon => "corazon",
            FormaDeVideo::Hexagono => "hexagono",
        }
    }

    pub fn de_id(id: &str) -> Option<FormaDeVideo> {
        Self::TODAS.into_iter().find(|f| f.id() == id)
    }

    /// La que dice el nombre de un fichero; el circulo si no se conoce.
    pub fn de(fichero: &str) -> FormaDeVideo {
        let nombre = fichero.rsplit(['/', '\\']).next().unwrap_or_default();
        nombre
            .split_once(PREFIJO)
            .and_then(|(_, resto)| resto.split('-').next())
            .and_then(FormaDeVideo::de_id)
            .unwrap_or_default()
    }

    /// `videomensaje-<forma>-<yyyyMMdd_HHmmss>.mp4`, con la hora local.
    pub fn nombre(self, (ano, mes, dia): (i64, u32, u32), (h, m, s): (u32, u32, u32)) -> String {
        format!(
            "{PREFIJO}{}-{ano:04}{mes:02}{dia:02}_{h:02}{m:02}{s:02}.mp4",
            self.id()
        )
    }

    /// **El contorno**, en un cuadro de lado `lado` con la esquina en `x, y`:
    /// un poligono cerrado que empieza arriba en el centro y va hacia la
    /// derecha. `radio`: el de las esquinas del cuadrado.
    pub fn contorno(self, x: f32, y: f32, lado: f32, radio: f32) -> Vec<(f32, f32)> {
        use std::f32::consts::{FRAC_PI_2, PI, TAU};
        let en = |(a, b): (f32, f32)| (x + a * lado, y + b * lado);
        match self {
            FormaDeVideo::Circulo => (0..96)
                .map(|i| {
                    let a = i as f32 / 96.0 * TAU - FRAC_PI_2;
                    en((0.5 + a.cos() * 0.5, 0.5 + a.sin() * 0.5))
                })
                .collect(),
            FormaDeVideo::Cuadrado => {
                let r = (radio / lado.max(1.0)).clamp(0.0, 0.5);
                let mut v = vec![en((0.5, 0.0))];
                // Las cuatro esquinas, desde la de arriba a la derecha.
                for (cx, cy, desde) in [
                    (1.0 - r, r, -FRAC_PI_2),
                    (1.0 - r, 1.0 - r, 0.0),
                    (r, 1.0 - r, FRAC_PI_2),
                    (r, r, PI),
                ] {
                    for i in 0..=12 {
                        let a = desde + i as f32 / 12.0 * FRAC_PI_2;
                        v.push(en((cx + a.cos() * r, cy + a.sin() * r)));
                    }
                }
                v
            }
            FormaDeVideo::Corazon => {
                // Las mismas curvas del movil, empezando en el hueco de arriba.
                let curvas = [
                    [(0.5, 0.2), (0.62, -0.06), (1.0, 0.0), (1.0, 0.33)],
                    [(1.0, 0.33), (1.0, 0.62), (0.68, 0.86), (0.5, 0.98)],
                    [(0.5, 0.98), (0.32, 0.86), (0.0, 0.62), (0.0, 0.33)],
                    [(0.0, 0.33), (0.0, 0.0), (0.38, -0.06), (0.5, 0.2)],
                ];
                let mut v = Vec::with_capacity(4 * 24);
                for c in curvas {
                    for i in 0..24 {
                        v.push(en(cubica(c, i as f32 / 24.0)));
                    }
                }
                v
            }
            FormaDeVideo::Hexagono => (0..6)
                .map(|i| {
                    let a = i as f32 * PI / 3.0 - FRAC_PI_2;
                    en((0.5 + a.cos() * 0.5, 0.5 + a.sin() * 0.5))
                })
                .collect(),
        }
    }
}

fn cubica([a, b, c, d]: [(f32, f32); 4], t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let (p, q, r, s) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (
        p * a.0 + q * b.0 + r * c.0 + s * d.0,
        p * a.1 + q * b.1 + r * c.1 + s * d.1,
    )
}

/// **Si el fichero de este nombre es un mensaje de video corto.**
pub fn es_video_corto(nombre: &str) -> bool {
    nombre.starts_with(PREFIJO)
        && nombre
            .get(nombre.len().saturating_sub(4)..)
            .is_some_and(|e| e.eq_ignore_ascii_case(".mp4"))
}

/// **El trozo del contorno que ya se recorrio** (el aro que avanza): de su
/// primer punto hasta la fraccion `hasta` (0 a 1) de lo que mide entero.
pub fn recorrido(contorno: &[(f32, f32)], hasta: f32) -> Vec<(f32, f32)> {
    let hasta = hasta.clamp(0.0, 1.0);
    if contorno.len() < 2 || hasta <= 0.0 {
        return Vec::new();
    }
    let n = contorno.len();
    let lado = |i: usize| {
        let (a, b) = (contorno[i], contorno[(i + 1) % n]);
        (a, b, (b.0 - a.0).hypot(b.1 - a.1))
    };
    let mut queda = (0..n).map(|i| lado(i).2).sum::<f32>() * hasta;
    let mut v = vec![contorno[0]];
    for i in 0..n {
        let (a, b, largo) = lado(i);
        if queda >= largo {
            v.push(b);
            queda -= largo;
            continue;
        }
        let k = queda / largo.max(f32::EPSILON);
        v.push((a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k));
        break;
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_video_sale_al_lado_de_la_camara_sin_pasar_de_1080() {
        assert_eq!(lado(1920, 1080), 1080);
        assert_eq!(lado(3840, 2160), 1080);
        assert_eq!(lado(1280, 720), 720);
        assert_eq!(lado(641, 481), 480, "par");
        assert_eq!(
            [1080, 720, 480].map(bits),
            [4_500_000, 2_500_000, 1_000_000]
        );
    }

    #[test]
    fn el_nombre_es_el_del_movil_y_se_lee_de_vuelta() {
        assert_eq!(
            FormaDeVideo::Corazon.nombre((2026, 12, 26), (9, 5, 7)),
            "videomensaje-corazon-20261226_090507.mp4"
        );
        for f in FormaDeVideo::TODAS {
            let n = f.nombre((2026, 1, 2), (3, 4, 5));
            assert!(es_video_corto(&n));
            assert_eq!(FormaDeVideo::de(&n), f);
            assert_eq!(
                FormaDeVideo::de(&format!("pixpin:files/guardados/{n}")),
                f,
                "tambien en una ruta"
            );
        }
        assert_eq!(
            FormaDeVideo::TODAS.map(FormaDeVideo::id),
            ["circulo", "cuadrado", "corazon", "hexagono"]
        );
        // Una forma de una version futura se ve redonda, no se rompe.
        assert_eq!(
            FormaDeVideo::de("videomensaje-estrella-20261226_090507.mp4"),
            FormaDeVideo::Circulo
        );
        assert!(!es_video_corto("clase.mp4"));
        assert!(!es_video_corto("videomensaje-circulo-1.mov"));
        assert!(!es_video_corto("ñ"));
    }

    #[test]
    fn cada_forma_llena_su_cuadro_y_empieza_arriba_en_el_centro() {
        for f in FormaDeVideo::TODAS {
            let v = f.contorno(10.0, 20.0, 100.0, 22.0);
            assert!((v[0].0 - 60.0).abs() < 0.01, "{f:?}: {:?}", v[0]);
            for (x, y) in &v {
                assert!(
                    (9.9..=110.1).contains(x) && (19.9..=120.1).contains(y),
                    "{f:?} se sale: {x},{y}"
                );
            }
            // Hacia la derecha: el aro avanza como las agujas del reloj.
            assert!(v[1].0 > v[0].0, "{f:?}");
        }
    }

    #[test]
    fn el_aro_va_de_nada_a_todo() {
        let v = FormaDeVideo::Hexagono.contorno(0.0, 0.0, 60.0, 0.0);
        assert!(recorrido(&v, 0.0).is_empty());
        let medio = recorrido(&v, 0.5);
        let fin = medio.last().unwrap();
        assert!((fin.0 - 30.0).abs() < 0.1 && (fin.1 - 60.0).abs() < 0.1);
        let todo = recorrido(&v, 1.0);
        assert!((todo.last().unwrap().0 - v[0].0).abs() < 0.1);
    }
}
