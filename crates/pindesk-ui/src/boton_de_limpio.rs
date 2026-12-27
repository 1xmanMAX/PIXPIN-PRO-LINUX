//! **Todo el contenido, sin nada encima** (26-dic-2026, la guia del iPhone;
//! Android `ui/BotonDeLimpio.kt` y `ui/QuietudDelVisor.kt`): el boton pequeno
//! que deja el documento limpio, igual en todos los visores y en el lienzo.
//!
//! - **Pulsarlo** (o F9) quita todos los botones; otra vez los trae.
//! - **Tirar de el hacia dentro** saca hasta cinco funciones rapidas de ese
//!   visor; hacia fuera, las guarda.
//! - **Arrastrarlo arriba o abajo** lo cambia de altura; con el **clic
//!   derecho** se pasa al otro lado. Las dos cosas se recuerdan para todos.
//! - Con el documento limpio lleva encima una ✕ para cerrar sin sacar lo
//!   demas.
//!
//! Lo del PC: acercar con la rueda **no** limpia solo (en el movil si, con
//! dos dedos). En un plano se acerca a cada paso y la barra, que aqui sale al
//! pasar el raton, dejaria de salir sin haberlo pedido. El boton sale con las
//! barras, con el raton encima del visor.
//!
//! Puro: las cuentas, la colocacion y el gesto. Pixeles logicos desde la
//! esquina de arriba a la izquierda del visor.

/// El lado del boton.
pub const LADO: f32 = 46.0;
/// Cuantas funciones caben en la pildora.
pub const FUNCIONES: usize = 5;
pub const ANCHO_FUNCION: f32 = 64.0;
/// Lo que mide de alto con las funciones a la vista.
pub const ALTO_ABIERTO: f32 = 54.0;
/// Del canto del visor.
pub const DEL_CANTO: f32 = 9.0;
const HUECO: f32 = 6.0;
/// Lo que hay que mover el raton para que sea arrastrar y no pulsar.
const MARGEN: f32 = 6.0;
/// Lo que hay que tirar hacia dentro para que salgan las funciones, y hacia
/// fuera para que se guarden.
const TIRAR: f32 = 22.0;
const GUARDAR: f32 = 14.0;

/// Lo que se recuerda para todos los visores.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sitio {
    pub izquierda: bool,
    /// De 0 a 1; `None`, nunca se movio.
    pub altura: Option<f32>,
}

/// **El centro del boton** en un visor de `alto`: donde se dejo o, si no, al
/// 78 % y por debajo del riel. Siempre dentro, con la ✕ encima.
pub fn altura(alto: f32, guardada: Option<f32>) -> f32 {
    let suya = guardada.map_or_else(|| (alto * 0.78).max(alto / 2.0 + 135.0), |g| alto * g);
    let tope = (alto - LADO / 2.0 - 14.0).max(LADO / 2.0);
    // Con la ✕ encima; en un visor bajo, lo que quepa.
    suya.clamp((LADO * 1.5 + HUECO + 8.0).min(tope), tope)
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Caja {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

impl Caja {
    pub fn contiene(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.ancho && y >= self.y && y < self.y + self.alto
    }

    fn corrida(self, dx: f32, dy: f32) -> Caja {
        Caja {
            x: self.x - dx,
            y: self.y - dy,
            ..self
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pieza {
    /// El boton (o, con las funciones a la vista, guardarlas).
    Boton,
    /// La ✕ de cerrar el visor.
    Cerrar,
    Funcion(usize),
}

/// Donde cae cada cosa. `area` va en el visor; lo demas, dentro de `area`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Disposicion {
    pub area: Caja,
    /// La pildora: el boton y, abiertas, las funciones.
    pub pildora: Caja,
    pub boton: Caja,
    pub cerrar: Option<Caja>,
    pub funciones: Vec<Caja>,
}

impl Disposicion {
    /// Que hay en `(x, y)`, dentro de `area`.
    pub fn pieza_en(&self, x: f32, y: f32) -> Option<Pieza> {
        if self.cerrar.is_some_and(|c| c.contiene(x, y)) {
            return Some(Pieza::Cerrar);
        }
        if let Some(i) = self.funciones.iter().position(|c| c.contiene(x, y)) {
            return Some(Pieza::Funcion(i));
        }
        self.boton.contiene(x, y).then_some(Pieza::Boton)
    }
}

/// El gesto en curso, en pixeles logicos de la pantalla: el boton se va
/// moviendo con el raton.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Gesto {
    x: f32,
    y: f32,
    /// `None`, aun no se sabe; `true`, de lado.
    de_lado: Option<bool>,
}

/// Lo que pide el gesto al soltar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Suceso {
    /// Pulsado: limpiar, o traer los botones.
    Alternar,
    /// Movido: la altura que se guarda, de 0 a 1.
    Altura(f32),
}

/// El boton de un visor.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Boton {
    /// Las funciones, a la vista.
    pub abierto: bool,
    /// Lo que lleva movido arriba o abajo el gesto de ahora.
    subido: f32,
    gesto: Option<Gesto>,
}

impl Boton {
    pub fn pulsado(&self) -> bool {
        self.gesto.is_some()
    }

    pub fn pulsar(&mut self, x: f32, y: f32) {
        self.gesto = Some(Gesto {
            x,
            y,
            de_lado: None,
        });
        self.subido = 0.0;
    }

    /// El raton se movio con el boton pulsado. Devuelve si cambio algo.
    pub fn mover(&mut self, x: f32, y: f32, izquierda: bool, hay_funciones: bool) -> bool {
        let Some(g) = &mut self.gesto else {
            return false;
        };
        let (dx, dy) = (x - g.x, y - g.y);
        if g.de_lado.is_none() && dx.hypot(dy) > MARGEN {
            g.de_lado = Some(dx.abs() >= dy.abs());
        }
        match g.de_lado {
            Some(true) => {
                let dentro = if izquierda { dx } else { -dx };
                let antes = self.abierto;
                if dentro > TIRAR && hay_funciones {
                    self.abierto = true;
                } else if dentro < -GUARDAR {
                    self.abierto = false;
                }
                antes != self.abierto
            }
            Some(false) => {
                self.subido = dy;
                true
            }
            None => false,
        }
    }

    /// Se solto en un visor de `alto`, con el boton en `sitio`.
    pub fn soltar(&mut self, alto: f32, sitio: Sitio) -> Option<Suceso> {
        let g = self.gesto.take()?;
        let subido = std::mem::take(&mut self.subido);
        match g.de_lado {
            None if self.abierto => {
                self.abierto = false;
                None
            }
            None => Some(Suceso::Alternar),
            Some(true) => None,
            Some(false) => {
                let y = altura(
                    alto,
                    Some((altura(alto, sitio.altura) + subido) / alto.max(1.0)),
                );
                Some(Suceso::Altura((y / alto.max(1.0)).clamp(0.0, 1.0)))
            }
        }
    }

    /// **Donde va cada cosa** en un visor de `ancho` x `alto`, con `limpio`
    /// (entonces lleva la ✕) y `funciones` que ofrecer.
    pub fn disponer(
        &self,
        ancho: f32,
        alto: f32,
        sitio: Sitio,
        limpio: bool,
        funciones: usize,
    ) -> Disposicion {
        let centro = altura(alto, sitio.altura) + self.subido;
        let centro = altura(alto, Some(centro / alto.max(1.0)));
        let caben = (((ancho - 2.0 * DEL_CANTO - LADO - 12.0) / ANCHO_FUNCION).max(0.0)) as usize;
        let n = if self.abierto {
            funciones.min(FUNCIONES).min(caben)
        } else {
            0
        };
        let h = if n > 0 { ALTO_ABIERTO } else { LADO };
        let w = LADO
            + if n > 0 {
                n as f32 * ANCHO_FUNCION + 6.0
            } else {
                0.0
            };
        let x = if sitio.izquierda {
            DEL_CANTO
        } else {
            ancho - DEL_CANTO - w
        };
        let pildora = Caja {
            x,
            y: centro - h / 2.0,
            ancho: w,
            alto: h,
        };
        let boton_x = if sitio.izquierda { x } else { x + w - LADO };
        let boton = Caja {
            x: boton_x,
            y: pildora.y,
            ancho: LADO,
            alto: h,
        };
        let x0 = if sitio.izquierda { x + LADO } else { x + 6.0 };
        let funciones = (0..n)
            .map(|i| Caja {
                x: x0 + i as f32 * ANCHO_FUNCION,
                y: pildora.y + 2.0,
                ancho: ANCHO_FUNCION,
                alto: h - 4.0,
            })
            .collect::<Vec<_>>();
        let cerrar = (limpio && n == 0).then_some(Caja {
            x: boton_x,
            y: pildora.y - HUECO - LADO,
            ancho: LADO,
            alto: LADO,
        });
        let arriba = cerrar.map_or(pildora.y, |c| c.y);
        let area = Caja {
            x: pildora.x,
            y: arriba,
            ancho: pildora.ancho,
            alto: pildora.y + pildora.alto - arriba,
        };
        let d = |c: Caja| c.corrida(area.x, area.y);
        Disposicion {
            area,
            pildora: d(pildora),
            boton: d(boton),
            cerrar: cerrar.map(d),
            funciones: funciones.into_iter().map(d).collect(),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const DERECHA: Sitio = Sitio {
        izquierda: false,
        altura: None,
    };

    #[test]
    fn la_altura_es_la_del_movil_y_nunca_se_sale() {
        assert_eq!(altura(1000.0, None), 780.0);
        // En una pantalla baja, por debajo del riel.
        assert!((altura(600.0, None) - 468.0).abs() < 1e-3);
        assert_eq!(altura(500.0, None), 390.0);
        assert_eq!(altura(1000.0, Some(0.5)), 500.0);
        assert_eq!(altura(1000.0, Some(1.0)), 1000.0 - 23.0 - 14.0);
        assert!(altura(1000.0, Some(0.0)) > LADO, "cabe la ✕ encima");
        // Un visor minusculo no hace que se cuelgue.
        assert!(altura(40.0, None).is_finite());
    }

    #[test]
    fn va_pegado_a_su_canto_y_con_la_x_solo_en_limpio() {
        let b = Boton::default();
        let d = b.disponer(1000.0, 800.0, DERECHA, false, 4);
        assert_eq!(d.area.x + d.area.ancho, 1000.0 - DEL_CANTO);
        assert_eq!((d.area.ancho, d.area.alto), (LADO, LADO));
        assert_eq!(d.cerrar, None);
        assert_eq!(d.pieza_en(5.0, 5.0), Some(Pieza::Boton));
        let l = b.disponer(1000.0, 800.0, DERECHA, true, 4);
        assert_eq!(l.pieza_en(5.0, 5.0), Some(Pieza::Cerrar));
        // El boton no se mueve al salir la ✕.
        assert_eq!(l.area.y + l.boton.y, d.area.y + d.boton.y);
        let i = b.disponer(
            1000.0,
            800.0,
            Sitio {
                izquierda: true,
                ..DERECHA
            },
            false,
            4,
        );
        assert_eq!(i.area.x, DEL_CANTO);
    }

    #[test]
    fn pulsar_alterna_y_tirar_saca_las_funciones() {
        let mut b = Boton::default();
        b.pulsar(900.0, 600.0);
        assert!(!b.mover(902.0, 601.0, false, true), "un temblor");
        assert_eq!(b.soltar(800.0, DERECHA), Some(Suceso::Alternar));
        // Hacia dentro (a la izquierda, si va a la derecha).
        b.pulsar(900.0, 600.0);
        assert!(b.mover(870.0, 600.0, false, true));
        assert!(b.abierto);
        assert_eq!(b.soltar(800.0, DERECHA), None);
        let d = b.disponer(1000.0, 800.0, DERECHA, true, 9);
        assert_eq!(d.funciones.len(), FUNCIONES);
        assert_eq!(d.cerrar, None, "con las funciones, sin ✕");
        assert_eq!(d.pieza_en(10.0, 20.0), Some(Pieza::Funcion(0)));
        assert_eq!(d.pieza_en(d.boton.x + 5.0, 20.0), Some(Pieza::Boton));
        // Pulsarlo abierto las guarda, sin limpiar.
        b.pulsar(900.0, 600.0);
        assert_eq!(b.soltar(800.0, DERECHA), None);
        assert!(!b.abierto);
        // Hacia fuera, o sin funciones, no sale nada.
        b.pulsar(900.0, 600.0);
        b.mover(940.0, 600.0, false, true);
        assert!(!b.abierto);
        b.mover(800.0, 600.0, false, false);
        assert!(!b.abierto);
    }

    #[test]
    fn arrastrarlo_arriba_lo_deja_alli_y_se_recuerda() {
        let mut b = Boton::default();
        b.pulsar(900.0, 624.0);
        assert!(b.mover(902.0, 424.0, false, true));
        let en_marcha = b.disponer(1000.0, 800.0, DERECHA, false, 0);
        let Some(Suceso::Altura(a)) = b.soltar(800.0, DERECHA) else {
            panic!("se movio");
        };
        assert!((a - 0.53).abs() < 0.01, "{a}");
        let sitio = Sitio {
            altura: Some(a),
            ..DERECHA
        };
        let luego = b.disponer(1000.0, 800.0, sitio, false, 0);
        assert!((luego.area.y - en_marcha.area.y).abs() < 0.5);
    }

    #[test]
    fn en_un_visor_estrecho_salen_las_que_caben() {
        let b = Boton {
            abierto: true,
            ..Boton::default()
        };
        let d = b.disponer(220.0, 500.0, DERECHA, false, 5);
        assert_eq!(d.funciones.len(), 2);
        assert!(d.area.x >= 0.0);
    }
}
