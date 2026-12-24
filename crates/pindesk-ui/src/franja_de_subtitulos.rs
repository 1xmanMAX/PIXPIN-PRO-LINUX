//! **La franja de los subtitulos en vivo** (Android `CapaDeSubtitulos`,
//! `SubtitulosService`): las cuentas puras de la ventana que flota sobre
//! todo, para probarlas sin Windows.
//!
//! Son **dos ventanas**: el texto, que deja pasar todos los clics a lo de
//! debajo, y una barra pequena con los mandos ([`mandos`]), que es lo unico
//! que se pulsa. Con una sola habria que ir quitando y poniendo el paso del
//! raton segun por donde ande, y un clic rapido se colaria.
//!
//! Lo que se recuerda ([`Franja`]) va en un fichero de texto de este equipo
//! (`subtitulos-en-vivo.txt`, `clave valor` por linea): el sitio, el ancho,
//! la letra, lo opaco del fondo y de donde se oye. **Nunca** si estaban
//! encendidos: PinDesk no se pone a escuchar solo al arrancar.

use pindesk_geom::Rect;

/// De donde se oye.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fuente {
    /// Lo que suena en el PC (cualquier programa).
    #[default]
    Equipo,
    Microfono,
}

impl Fuente {
    pub const TODAS: [Fuente; 2] = [Fuente::Equipo, Fuente::Microfono];

    pub fn id(self) -> &'static str {
        match self {
            Fuente::Equipo => "equipo",
            Fuente::Microfono => "microfono",
        }
    }

    pub fn de(id: &str) -> Fuente {
        Fuente::TODAS
            .into_iter()
            .find(|f| f.id() == id.trim())
            .unwrap_or_default()
    }

    pub fn otra(self) -> Fuente {
        match self {
            Fuente::Equipo => Fuente::Microfono,
            Fuente::Microfono => Fuente::Equipo,
        }
    }
}

/// Lo que mide la franja como poco y como mucho de ancho (logico), y su
/// ancho de fabrica.
pub const ANCHO_MINIMO: u32 = 320;
pub const ANCHO_MAXIMO: u32 = 2400;
pub const ANCHO: u32 = 820;
/// El tamano de la letra (logico).
pub const LETRA_MINIMA: u32 = 14;
pub const LETRA_MAXIMA: u32 = 48;
pub const LETRA: u32 = 22;
pub const PASO_DE_LETRA: u32 = 2;
/// Lo opaco del fondo, en tanto por ciento. Las letras no se aclaran nunca.
pub const OPACIDADES: [u32; 5] = [100, 85, 60, 35, 10];
pub const OPACIDAD: u32 = 85;
/// Los renglones que puede ocupar cada una de las dos lineas al partirse.
pub const RENGLONES: u32 = 3;
/// El aire de la franja (logico).
pub const MARGEN: u32 = 14;
/// Lo alto de la barra de mandos y lo que la separa del texto (logico).
pub const MANDOS_ALTO: u32 = 34;
pub const HUECO: u32 = 4;

/// **Lo que se recuerda de la franja.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Franja {
    pub fuente: Fuente,
    /// La esquina de arriba a la izquierda del texto, en el escritorio
    /// (pixeles fisicos). `None`: donde nace.
    pub sitio: Option<(i32, i32)>,
    pub ancho: u32,
    pub letra: u32,
    pub opacidad: u32,
}

impl Default for Franja {
    fn default() -> Franja {
        Franja {
            fuente: Fuente::default(),
            sitio: None,
            ancho: ANCHO,
            letra: LETRA,
            opacidad: OPACIDAD,
        }
    }
}

impl Franja {
    /// Tal cual se guarda.
    pub fn a_texto(&self) -> String {
        let mut campos = vec![
            ("fuente", self.fuente.id().to_string()),
            ("ancho", self.ancho.to_string()),
            ("letra", self.letra.to_string()),
            ("opacidad", self.opacidad.to_string()),
        ];
        if let Some((x, y)) = self.sitio {
            campos.push(("x", x.to_string()));
            campos.push(("y", y.to_string()));
        }
        campos.iter().map(|(k, v)| format!("{k} {v}\n")).collect()
    }

    /// Lo guardado, leido: lo que no se entiende o se sale de sus limites
    /// vuelve a lo de fabrica o al limite.
    pub fn de_texto(texto: &str) -> Franja {
        let mut f = Franja::default();
        let (mut x, mut y) = (None, None);
        for l in texto.lines() {
            let Some((k, v)) = l.trim().split_once(' ') else {
                continue;
            };
            let v = v.trim();
            match k {
                "fuente" => f.fuente = Fuente::de(v),
                "ancho" => f.ancho = v.parse().unwrap_or(ANCHO),
                "letra" => f.letra = v.parse().unwrap_or(LETRA),
                "opacidad" => f.opacidad = v.parse().unwrap_or(OPACIDAD),
                "x" => x = v.parse().ok(),
                "y" => y = v.parse().ok(),
                _ => {}
            }
        }
        f.sitio = x.zip(y);
        f.ancho = f.ancho.clamp(ANCHO_MINIMO, ANCHO_MAXIMO);
        f.letra = f.letra.clamp(LETRA_MINIMA, LETRA_MAXIMA);
        f.opacidad = f.opacidad.clamp(10, 100);
        f
    }

    /// Un paso mas o menos de letra.
    pub fn con_letra(self, mas: bool) -> Franja {
        let letra = if mas {
            self.letra + PASO_DE_LETRA
        } else {
            self.letra.saturating_sub(PASO_DE_LETRA)
        };
        Franja {
            letra: letra.clamp(LETRA_MINIMA, LETRA_MAXIMA),
            ..self
        }
    }

    /// La siguiente opacidad del fondo, en ciclo.
    pub fn otra_opacidad(self) -> Franja {
        let i = OPACIDADES.iter().position(|o| *o < self.opacidad);
        Franja {
            opacidad: i.map_or(OPACIDADES[0], |i| OPACIDADES[i]),
            ..self
        }
    }
}

fn e(v: u32, escala_por_cien: u32) -> u32 {
    v * escala_por_cien.max(1) / 100
}

/// Lo que mide el texto (fisico) en `area`: el ancho elegido y sitio para
/// dos frases, partidas en los renglones que pida el ancho.
pub fn medida(f: &Franja, area: Rect, escala_por_cien: u32) -> (u32, u32) {
    let ancho = e(f.ancho, escala_por_cien).min(area.ancho).max(1);
    // Una letra ocupa a lo ancho algo mas de medio cuerpo. 90 es lo que
    // puede traer cada linea (`pindesk_voz::subtitulos::LETRAS_POR_LINEA`).
    let dentro = f.ancho.saturating_sub(MARGEN * 2).max(1);
    let renglones = (90 * f.letra * 55 / 100)
        .div_ceil(dentro)
        .clamp(1, RENGLONES);
    let alto = 2 * renglones * f.letra * 14 / 10 + MARGEN * 2;
    (ancho, e(alto, escala_por_cien).min(area.alto).max(1))
}

/// **Donde va el texto**: en su sitio de siempre o, la primera vez, centrado
/// y abajo; entero dentro de `area` (el area de trabajo de un monitor que
/// existe: el de antes pudo irse) y con sitio para los mandos encima.
pub fn colocar(f: &Franja, area: Rect, escala_por_cien: u32) -> Rect {
    let (ancho, alto) = medida(f, area, escala_por_cien);
    let mandos = e(MANDOS_ALTO + HUECO, escala_por_cien) as i32;
    let (x, y) = f.sitio.unwrap_or((
        area.x + (area.ancho - ancho) as i32 / 2,
        area.y + (area.alto as i32 - alto as i32) * 92 / 100,
    ));
    let arriba = (area.y + mandos).min(area.abajo() - alto as i32);
    Rect {
        x: x.clamp(area.x, area.derecha() - ancho as i32),
        y: y.clamp(arriba, area.abajo() - alto as i32),
        ancho,
        alto,
    }
}

/// **Donde va la barra de los mandos**: encima del texto y pegada a su
/// derecha (asi el mando de ensanchar va bajo el raton).
pub fn mandos(texto: Rect, ancho_logico: u32, escala_por_cien: u32) -> Rect {
    let ancho = e(ancho_logico, escala_por_cien).max(1);
    let alto = e(MANDOS_ALTO, escala_por_cien).max(1);
    Rect {
        x: texto.derecha() - ancho as i32,
        y: texto.y - alto as i32 - e(HUECO, escala_por_cien) as i32,
        ancho,
        alto,
    }
}

/// El ancho (logico) tras arrastrar el mando `dx` pixeles desde `antes`.
pub fn ancho_arrastrado(antes: u32, dx: i32, escala_por_cien: u32) -> u32 {
    let paso = dx * 100 / escala_por_cien.max(1) as i32;
    (antes as i32 + paso).clamp(ANCHO_MINIMO as i32, ANCHO_MAXIMO as i32) as u32
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const AREA: Rect = Rect {
        x: 1920,
        y: 0,
        ancho: 1920,
        alto: 1040,
    };

    #[test]
    fn se_guarda_y_se_lee_igual_y_lo_raro_no_rompe() {
        let f = Franja {
            fuente: Fuente::Microfono,
            sitio: Some((-300, 40)),
            ancho: 600,
            letra: 30,
            opacidad: 35,
        };
        assert_eq!(Franja::de_texto(&f.a_texto()), f);
        assert_eq!(Franja::de_texto(""), Franja::default());
        let raro = Franja::de_texto("fuente radio\nancho 9\nletra mucha\nopacidad 900\nx 5\nhola");
        assert_eq!(raro.fuente, Fuente::Equipo);
        assert_eq!(raro.ancho, ANCHO_MINIMO);
        assert_eq!(raro.letra, LETRA);
        assert_eq!(raro.opacidad, 100);
        assert_eq!(raro.sitio, None, "sin las dos no hay sitio");
        // Lo guardado no dice nunca que esten encendidos.
        assert!(!f.a_texto().contains("encend"));
    }

    #[test]
    fn nace_abajo_y_centrada_y_siempre_entera_en_un_monitor() {
        let f = Franja::default();
        for escala in [100, 150, 250] {
            let r = colocar(&f, AREA, escala);
            assert!(r.x >= AREA.x && r.derecha() <= AREA.derecha(), "{r:?}");
            assert!(r.abajo() <= AREA.abajo(), "{r:?}");
            assert!(r.y > AREA.y + AREA.alto as i32 / 2, "{r:?}");
            let centro = r.x + r.ancho as i32 / 2;
            assert!((centro - (AREA.x + 960)).abs() <= 1);
            // Los mandos caben encima, sin pisar el texto.
            let m = mandos(r, 330, escala);
            assert!(m.y >= AREA.y && m.abajo() < r.y, "{m:?}");
            assert_eq!(m.derecha(), r.derecha());
        }
        // Guardada en un monitor que ya no esta: entra en el que hay.
        let lejos = Franja {
            sitio: Some((-5000, -5000)),
            ..f
        };
        let r = colocar(&lejos, AREA, 100);
        assert_eq!(r.x, AREA.x);
        assert!(mandos(r, 330, 100).y >= AREA.y);
        // Una letra enorme en un monitor bajo no se sale.
        let bajo = Rect { alto: 200, ..AREA };
        let grande = Franja { letra: 48, ..f };
        let r = colocar(&grande, bajo, 250);
        assert!(r.alto <= 200 && r.y >= bajo.y && r.abajo() <= bajo.abajo());
    }

    #[test]
    fn la_letra_la_opacidad_y_el_ancho_se_mueven_dentro_de_sus_limites() {
        let mut f = Franja::default();
        for _ in 0..40 {
            f = f.con_letra(true);
        }
        assert_eq!(f.letra, LETRA_MAXIMA);
        for _ in 0..40 {
            f = f.con_letra(false);
        }
        assert_eq!(f.letra, LETRA_MINIMA);
        // En ciclo por todas, y desde una escrita a mano.
        let mut vistas = Vec::new();
        for _ in 0..OPACIDADES.len() {
            f = f.otra_opacidad();
            vistas.push(f.opacidad);
        }
        vistas.sort();
        vistas.dedup();
        assert_eq!(vistas.len(), OPACIDADES.len());
        assert_eq!(Franja { opacidad: 70, ..f }.otra_opacidad().opacidad, 60);
        assert_eq!(ancho_arrastrado(800, 150, 150), 900);
        assert_eq!(ancho_arrastrado(800, -5000, 100), ANCHO_MINIMO);
        assert_eq!(ancho_arrastrado(800, 9000, 100), ANCHO_MAXIMO);
    }

    #[test]
    fn estrecha_o_con_letra_grande_deja_mas_renglones() {
        let ancha = medida(
            &Franja {
                ancho: 1400,
                ..Default::default()
            },
            AREA,
            100,
        );
        let estrecha = medida(
            &Franja {
                ancho: 500,
                ..Default::default()
            },
            AREA,
            100,
        );
        assert!(estrecha.1 > ancha.1);
    }

    #[test]
    fn las_fuentes_van_y_vuelven() {
        for f in Fuente::TODAS {
            assert_eq!(Fuente::de(f.id()), f);
            assert_eq!(f.otra().otra(), f);
            assert_ne!(f.otra(), f);
        }
    }
}
