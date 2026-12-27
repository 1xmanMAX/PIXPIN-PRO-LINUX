//! **El aviso de un mensaje, puesto o ya pasado** (Android `507a55f32`,
//! `avisos/HoraDelMensaje.kt`, 26-dic-2026, como en el iPhone): cuando y si
//! llama o solo avisa. De aqui salen el color (naranja el recordatorio,
//! verde la llamada) y lo que se lee: «en 25 min», «mañana». Y lo que decide
//! la cuenta atras de lo proximo (`AvisoPermanente`).

use crate::fecha_y_hora::dia_del;
use crate::paleta_iphone as ios;

const MINUTO: i64 = 60_000;
const HORA: i64 = 60 * MINUTO;
const DIA: i64 = 24 * HORA;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HoraDelMensaje {
    /// Milisegundos UTC.
    pub cuando: i64,
    pub llamada: bool,
}

impl HoraDelMensaje {
    pub fn paso(self, ahora: i64) -> bool {
        self.cuando <= ahora
    }

    /// El degradado de su tarjeta; pasada, mas apagado.
    pub fn colores(self, ahora: i64) -> [u32; 2] {
        let c = if self.llamada {
            ios::LLAMADA
        } else {
            ios::RECORDATORIO
        };
        if self.paso(ahora) { c.map(apagado) } else { c }
    }

    /// El color de su icono suelto.
    pub fn color(self, noche: bool) -> u32 {
        if self.llamada {
            ios::VERDE.de(noche)
        } else {
            ios::NARANJA.de(noche)
        }
    }
}

/// La saturacion al 45 %, como en iOS (la matriz `setToSaturation`).
pub fn apagado(c: u32) -> u32 {
    let [r, g, b] = [c >> 16, c >> 8, c].map(|x| (x & 0xFF) as f32);
    let gris = 0.213 * r + 0.715 * g + 0.072 * b;
    let canal = |x: f32| (gris + (x - gris) * 0.45).round().clamp(0.0, 255.0) as u32;
    (canal(r) << 16) | (canal(g) << 8) | canal(b)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dia {
    Ayer,
    Hoy,
    Manana,
    Otro,
}

/// Que dia es, contado desde hoy (los dos en ms **locales**).
pub fn dia(cuando: i64, ahora: i64) -> Dia {
    match dia_del(cuando) - dia_del(ahora) {
        0 => Dia::Hoy,
        1 => Dia::Manana,
        -1 => Dia::Ayer,
        _ => Dia::Otro,
    }
}

/// Lo que falta, en dias, o en horas y minutos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Falta {
    pub dias: i64,
    pub horas: i64,
    pub minutos: i64,
}

/// **Lo que falta**, por lo que dicen los relojes (de las 2:16 a las 3:16,
/// una hora, aunque sobren segundos). `None` si ya paso.
pub fn falta(cuando: i64, ahora: i64) -> Option<Falta> {
    if cuando <= ahora {
        return None;
    }
    let min = (cuando.div_euclid(MINUTO) - ahora.div_euclid(MINUTO)).max(1);
    Some(if min < 24 * 60 {
        Falta {
            dias: 0,
            horas: min / 60,
            minutos: min % 60,
        }
    } else {
        Falta {
            dias: min / (24 * 60),
            horas: 0,
            minutos: 0,
        }
    })
}

/// Lo que falta para que cambie lo que se lee: hasta el minuto siguiente o
/// hasta la hora misma, lo que llegue antes. `None` si ya paso.
pub fn cambia_en(cuando: i64, ahora: i64) -> Option<i64> {
    (cuando > ahora).then(|| (MINUTO - ahora.rem_euclid(MINUTO)).min(cuando - ahora))
}

// ---------------------------------------------- la cuenta atras de lo proximo

/// Desde cuando se ensena la cuenta atras: tres horas antes.
pub const ANTELACION: i64 = 3 * HORA;
/// Lo que anade «10 min mas».
pub const MAS_TARDE: i64 = 10 * MINUTO;
/// Los que se ensenan como mucho.
pub const EN_LA_LISTA: usize = 4;

/// **Lo que ensena la cuenta atras**: vacio si el primero no llega en tres
/// horas; si no, los que vienen en un dia, hasta cuatro, del mas cercano al
/// mas lejano. `cuando` da la hora de cada uno.
pub fn a_la_vista<T: Clone>(todos: &[T], ahora: i64, cuando: impl Fn(&T) -> i64) -> Vec<T> {
    let mut v: Vec<T> = todos
        .iter()
        .filter(|x| {
            let c = cuando(x);
            c > ahora && c <= ahora + DIA
        })
        .cloned()
        .collect();
    v.sort_by_key(|x| cuando(x));
    if v.first().is_none_or(|x| cuando(x) > ahora + ANTELACION) {
        v.clear();
    }
    v.truncate(EN_LA_LISTA);
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_falta_va_por_los_relojes() {
        let f = |dias, horas, minutos| {
            Some(Falta {
                dias,
                horas,
                minutos,
            })
        };
        // A las 2:16:40, para las 3:16:00: una hora.
        let ahora = 2 * HORA + 16 * MINUTO + 40_000;
        assert_eq!(falta(3 * HORA + 16 * MINUTO, ahora), f(0, 1, 0));
        assert_eq!(falta(ahora + 10_000, ahora), f(0, 0, 1));
        assert_eq!(falta(ahora + 25 * MINUTO, ahora), f(0, 0, 25));
        assert_eq!(falta(ahora + 80 * MINUTO, ahora), f(0, 1, 20));
        assert_eq!(falta(ahora + 3 * DIA + HORA, ahora), f(3, 0, 0));
        assert_eq!(falta(ahora, ahora), None);
    }

    #[test]
    fn el_dia_se_cuenta_por_fechas_y_no_por_horas() {
        let ahora = 100 * DIA + 23 * HORA;
        assert_eq!(dia(ahora + HORA / 2, ahora), Dia::Hoy);
        assert_eq!(dia(ahora + 2 * HORA, ahora), Dia::Manana);
        assert_eq!(dia(ahora - DIA, ahora), Dia::Ayer);
        assert_eq!(dia(ahora + 3 * DIA, ahora), Dia::Otro);
    }

    #[test]
    fn ya_pasado_se_apaga_y_no_cambia_mas() {
        let h = HoraDelMensaje {
            cuando: 1_000,
            llamada: true,
        };
        assert_eq!(h.colores(0), ios::LLAMADA);
        assert_ne!(h.colores(1_000), ios::LLAMADA);
        // Un gris no cambia al quitarle color.
        assert_eq!(apagado(0x808080), 0x808080);
        assert_eq!(cambia_en(1_000, 0), Some(1_000));
        assert_eq!(cambia_en(10 * MINUTO, 20_000), Some(40_000));
        assert_eq!(cambia_en(5, 5), None);
    }

    #[test]
    fn la_cuenta_atras_sale_tres_horas_antes_y_ensena_cuatro() {
        let v = |xs: &[i64]| a_la_vista(xs, 0, |x| *x);
        assert!(v(&[ANTELACION + 1]).is_empty());
        assert_eq!(v(&[ANTELACION]), [ANTELACION]);
        // Con uno cerca, tambien los de despues; lo pasado y lo de pasado
        // manana, no.
        assert_eq!(
            v(&[5 * HORA, HORA, -5, 2 * DIA, 6 * HORA, 7 * HORA, 8 * HORA]),
            [HORA, 5 * HORA, 6 * HORA, 7 * HORA]
        );
    }
}
