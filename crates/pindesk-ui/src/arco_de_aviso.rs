//! **El arco de la hora** (Android `507a55f32`, `avisos/ArcoDeAviso.kt`,
//! 26-dic-2026, como en el iPhone): se mantiene pulsado «Enviar» y, sin
//! soltar, se desliza hasta la hora; al soltar queda puesto. Dos anillos: el
//! de cerca, naranja, es un recordatorio; el de fuera, verde, una llamada.
//! Sin deslizar (o en el calendario) sale la hoja con cualquier hora; fuera,
//! no pasa nada.
//!
//! Aqui, solo las cuentas (en pixeles logicos, con la y hacia abajo). Lo
//! pinta y lo mueve `apps/pindesk/src/arco_de_aviso.rs`, el mismo en el chat
//! y en Tareas.

use crate::fecha_y_hora::{DIA_MS, MINUTO_MS, dia_del, en, minuto};
use crate::selector_de_fecha::TipoDeAviso;

/// Radios de los anillos, su grosor y lo que hay que alejarse para empezar
/// a elegir.
pub const DENTRO: f32 = 112.0;
pub const FUERA: f32 = 170.0;
pub const GRUESO: f32 = 52.0;
pub const QUIETO: f32 = 60.0;
/// Lo que se mantiene pulsado hasta que sale.
pub const ESPERA_MS: u64 = 280;
/// La hora de «mañana temprano».
const TEMPRANO: u32 = 9;

/// Que hay en una parada: lo corto que va en el anillo (una clave) o un
/// icono.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marca {
    Corto(&'static str),
    Amanecer,
    Calendario,
}

/// Una parada: lo que se ve, como se dice y cuando es (ms locales); `None`
/// es «otra hora», elegirla en la hoja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parada {
    pub marca: Marca,
    pub largo: &'static str,
    pub cuando: Option<i64>,
}

/// Las seis paradas de ahora, de la izquierda del boton a lo alto. Las de
/// «dentro de un rato» cuentan desde el milisegundo de ahora.
pub fn paradas(ahora: i64) -> [Parada; 6] {
    let rato = |corto, largo, min: i64| Parada {
        marca: Marca::Corto(corto),
        largo,
        cuando: Some(ahora + min * MINUTO_MS),
    };
    [
        rato("gav-corto-15m", "gav-en-15-min", 15),
        rato("gav-corto-30m", "gav-en-30-min", 30),
        rato("gav-corto-1h", "gav-en-1-hora", 60),
        rato("gav-corto-3h", "gav-en-3-horas", 180),
        Parada {
            marca: Marca::Amanecer,
            largo: "gav-manana-temprano",
            cuando: Some(en(dia_del(ahora) + 1, TEMPRANO, 0)),
        },
        Parada {
            marca: Marca::Calendario,
            largo: "gav-otra-hora",
            cuando: None,
        },
    ]
}

/// Donde va la parada `i` de `n`: de la izquierda del boton a lo alto.
pub fn sitio(i: usize, n: usize, radio: f32, centro: (f32, f32)) -> (f32, f32) {
    let a = i as f32 / n.saturating_sub(1).max(1) as f32 * std::f32::consts::FRAC_PI_2;
    (centro.0 - a.cos() * radio, centro.1 - a.sin() * radio)
}

/// Donde esta el puntero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Puntero {
    /// Aun sobre el boton.
    Quieto,
    /// Fuera del arco: soltar no hace nada.
    Nada,
    /// En la parada `i` de un anillo.
    En(TipoDeAviso, usize),
}

/// Donde esta el puntero `p` con el boton en `centro` y `n` paradas.
pub fn donde(p: (f32, f32), centro: (f32, f32), n: usize) -> Puntero {
    let (dx, dy) = (centro.0 - p.0, centro.1 - p.1);
    let d = dx.hypot(dy);
    if d < QUIETO {
        return Puntero::Quieto;
    }
    let grados = dy.atan2(dx).to_degrees();
    if grados <= -22.0 || grados >= 112.0 || d >= FUERA + GRUESO * 1.6 {
        return Puntero::Nada;
    }
    let i = (grados.clamp(0.0, 90.0) / 90.0 * n.saturating_sub(1) as f32).round() as usize;
    let forma = if d < (DENTRO + FUERA) / 2.0 {
        TipoDeAviso::Notificacion
    } else {
        TipoDeAviso::Llamada
    };
    Puntero::En(forma, i)
}

/// Lo que pasa al soltar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlSoltar {
    Nada,
    /// La hoja de la hora, con la forma del anillo si la hay.
    Hoja(Option<TipoDeAviso>),
    /// Queda puesto a esa hora (ms locales) y de esa forma.
    Puesto(i64, TipoDeAviso),
}

pub fn al_soltar(p: Puntero, paradas: &[Parada]) -> AlSoltar {
    match p {
        Puntero::Nada => AlSoltar::Nada,
        Puntero::Quieto => AlSoltar::Hoja(None),
        Puntero::En(f, i) => match paradas.get(i).and_then(|x| x.cuando) {
            Some(c) => AlSoltar::Puesto(c, f),
            None => AlSoltar::Hoja(Some(f)),
        },
    }
}

/// **La forma con que sale la hoja** (`HojaDeLaHora.pedir`): la del anillo
/// del que se viene o, si no, la ultima que se eligio.
pub fn forma_de_la_hoja(del_arco: Option<TipoDeAviso>, ultima: TipoDeAviso) -> TipoDeAviso {
    del_arco.unwrap_or(ultima)
}

/// **La hora que ya tenia escrita una tarea** o, si no, una hora despues de
/// ahora: por donde empiezan las ruedas al venir del arco.
pub fn inicio_de_la_hoja(inicial: Option<i64>, ahora: i64) -> i64 {
    match inicial {
        Some(t) if t > ahora && t - ahora < 3650 * DIA_MS => t,
        _ => minuto(ahora) + 60 * MINUTO_MS,
    }
}

/// **El gesto entero de «Enviar»**: un toque manda; mantenerlo saca el arco,
/// que sigue al puntero hasta que se suelta. Las posiciones, en pixeles
/// logicos de la ventana; los tiempos, en ms de un reloj cualquiera.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gesto {
    centro: (f32, f32),
    desde: u64,
    paradas: Option<[Parada; 6]>,
    puntero: Puntero,
    /// Lo mas que se ha ido del sitio antes de salir el arco.
    lejos: bool,
}

/// Lo que era al soltar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Suelta {
    /// Un toque: enviar.
    Toque,
    Arco(AlSoltar),
}

/// Lo que puede temblar el raton pulsado sin dejar de ser un toque.
const TEMBLOR: f32 = 24.0;

impl Gesto {
    /// Se pulsa el boton, con su centro en `centro`.
    pub fn nuevo(centro: (f32, f32), ahora: u64) -> Gesto {
        Gesto {
            centro,
            desde: ahora,
            paradas: None,
            puntero: Puntero::Quieto,
            lejos: false,
        }
    }

    pub fn abierto(&self) -> bool {
        self.paradas.is_some()
    }

    pub fn centro(&self) -> (f32, f32) {
        self.centro
    }

    pub fn puntero(&self) -> Puntero {
        self.puntero
    }

    pub fn paradas(&self) -> &[Parada] {
        self.paradas.as_ref().map_or(&[], |p| p.as_slice())
    }

    /// La parada elegida ahora, con su forma.
    pub fn elegida(&self) -> Option<(TipoDeAviso, Parada)> {
        match self.puntero {
            Puntero::En(f, i) => self.paradas().get(i).map(|p| (f, *p)),
            _ => None,
        }
    }

    /// Lo que falta (ms) para que salga el arco; `None` si ya salio o ya no
    /// va a salir.
    pub fn falta(&self, ahora: u64) -> Option<u64> {
        (!self.abierto() && !self.lejos)
            .then(|| ESPERA_MS.saturating_sub(ahora.saturating_sub(self.desde)))
    }

    /// Pasa el tiempo: `true` si acaba de salir el arco. `local` es la hora
    /// (ms locales) desde la que cuentan las paradas.
    pub fn avanzar(&mut self, ahora: u64, local: i64) -> bool {
        if self.falta(ahora) != Some(0) {
            return false;
        }
        self.paradas = Some(paradas(local));
        true
    }

    /// Se mueve el puntero: `true` si hay que volver a pintar.
    pub fn mover(&mut self, p: (f32, f32)) -> bool {
        if !self.abierto() {
            let d = (p.0 - self.centro.0).hypot(p.1 - self.centro.1);
            self.lejos |= d > TEMBLOR + 22.0;
            return false;
        }
        let nuevo = donde(p, self.centro, self.paradas().len());
        std::mem::replace(&mut self.puntero, nuevo) != nuevo
    }

    pub fn soltar(mut self, p: (f32, f32)) -> Suelta {
        self.mover(p);
        if self.abierto() {
            Suelta::Arco(al_soltar(self.puntero, self.paradas()))
        } else if self.lejos {
            Suelta::Arco(AlSoltar::Nada)
        } else {
            Suelta::Toque
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const C: (f32, f32) = (400.0, 800.0);

    #[test]
    fn cada_parada_se_elige_estando_encima_en_su_anillo() {
        let n = paradas(0).len();
        for (radio, forma) in [
            (DENTRO, TipoDeAviso::Notificacion),
            (FUERA, TipoDeAviso::Llamada),
        ] {
            for i in 0..n {
                assert_eq!(
                    donde(sitio(i, n, radio, C), C, n),
                    Puntero::En(forma, i),
                    "radio {radio}, parada {i}"
                );
            }
        }
    }

    #[test]
    fn cerca_del_boton_quieto_y_fuera_nada() {
        assert_eq!(donde(C, C, 6), Puntero::Quieto);
        assert_eq!(donde((C.0 - 59.0, C.1), C, 6), Puntero::Quieto);
        // Por debajo, por la derecha y demasiado lejos: nada.
        assert_eq!(donde((C.0, C.1 + 100.0), C, 6), Puntero::Nada);
        assert_eq!(donde((C.0 + 100.0, C.1), C, 6), Puntero::Nada);
        assert_eq!(donde((C.0 - 260.0, C.1), C, 6), Puntero::Nada);
        // Un poco pasado de los extremos aun es el extremo.
        assert_eq!(
            donde((C.0 - 110.0, C.1 + 20.0), C, 6),
            Puntero::En(TipoDeAviso::Notificacion, 0)
        );
    }

    #[test]
    fn las_horas_son_las_del_movil() {
        // 27-dic-2026 a las 22:10:30.
        let ahora = en(crate::fecha_y_hora::dia_de(2026, 12, 27), 22, 10) + 30_000;
        let p = paradas(ahora);
        assert_eq!(p[0].cuando, Some(ahora + 15 * MINUTO_MS));
        assert_eq!(p[3].cuando, Some(ahora + 180 * MINUTO_MS));
        let m = crate::fecha_y_hora::dia_de(2026, 12, 28);
        assert_eq!(p[4].cuando, Some(en(m, 9, 0)));
        assert_eq!(p[5].cuando, None);
    }

    #[test]
    fn soltar_pone_pide_o_no_hace_nada() {
        let p = paradas(0);
        let (av, ll) = (TipoDeAviso::Notificacion, TipoDeAviso::Llamada);
        assert_eq!(al_soltar(Puntero::Nada, &p), AlSoltar::Nada);
        assert_eq!(al_soltar(Puntero::Quieto, &p), AlSoltar::Hoja(None));
        assert_eq!(
            al_soltar(Puntero::En(ll, 1), &p),
            AlSoltar::Puesto(30 * MINUTO_MS, ll)
        );
        assert_eq!(al_soltar(Puntero::En(av, 5), &p), AlSoltar::Hoja(Some(av)));
        assert_eq!(forma_de_la_hoja(None, ll), ll);
        assert_eq!(forma_de_la_hoja(Some(av), ll), av);
        // Con una hora ya pasada, dentro de una hora.
        assert_eq!(inicio_de_la_hoja(Some(5), 10), 60 * MINUTO_MS);
        assert_eq!(inicio_de_la_hoja(Some(50), 10), 50);
    }

    #[test]
    fn un_toque_manda_y_mantenerlo_saca_el_arco() {
        let mut g = Gesto::nuevo(C, 1_000);
        assert_eq!(g.falta(1_100), Some(ESPERA_MS - 100));
        assert!(!g.avanzar(1_100, 0));
        assert!(!g.mover((C.0 + 5.0, C.1)));
        assert_eq!(g.soltar((C.0 + 5.0, C.1)), Suelta::Toque);
        // Arrastrarlo fuera antes de tiempo no manda nada.
        assert_eq!(g.soltar((C.0 - 200.0, C.1)), Suelta::Arco(AlSoltar::Nada));
        assert!(g.avanzar(1_000 + ESPERA_MS, 0));
        assert!(!g.avanzar(5_000, 0), "sale una vez");
        assert_eq!(g.falta(5_000), None);
        // Soltar sin deslizar: la hoja.
        assert_eq!(g.soltar(C), Suelta::Arco(AlSoltar::Hoja(None)));
        let en = sitio(1, 6, FUERA, C);
        assert!(g.mover(en));
        assert!(!g.mover(en), "sin cambios no se repinta");
        assert_eq!(g.elegida().map(|(f, _)| f), Some(TipoDeAviso::Llamada));
        assert_eq!(
            g.soltar(en),
            Suelta::Arco(AlSoltar::Puesto(30 * MINUTO_MS, TipoDeAviso::Llamada))
        );
    }
}
