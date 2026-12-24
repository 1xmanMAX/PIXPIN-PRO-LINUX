//! **Con que se dibuja**: la punta, el material, lo que tapa y las tintas
//! guardadas, los del movil (`Pincel`, `MaterialDeLaTinta`, `PuntaGuardada`).
//!
//! La punta puesta se guarda como el objeto que es, no solo con lo que aqui
//! se conoce: al usar una tinta del movil con su seccion o su marca dibujada
//! a mano, lo que se traza en el PC la lleva entera, aunque aqui se pinte
//! redonda.

use super::*;

/// Las cuatro puntas que ofrece Android (`Pincel.LAS_QUE_HAY`).
pub const PINCELES: [Pincel; 4] = [
    Pincel::Redondo,
    Pincel::Cuadrado,
    Pincel::Cuchilla,
    Pincel::Resaltador,
];

/// Cuanto tapa.
pub const OPACIDADES: [f64; 4] = [1.0, 0.75, 0.5, 0.25];

/// Como se llama en el fichero.
fn clave(p: Pincel) -> &'static str {
    match p {
        Pincel::Cuadrado => "CUADRADO",
        Pincel::Cuchilla => "CUCHILLA",
        Pincel::Resaltador => "RESALTADOR",
        Pincel::Luz => "LUZ",
        _ => "REDONDO",
    }
}

/// Lo gordo de verdad del numero del selector (`Tinta.gordoDe`): el rodillo
/// se ensancha seis veces y la cuchilla se ahonda cuatro.
pub fn gordo(p: Pincel, selector: f64) -> f64 {
    selector
        * match p {
            Pincel::Resaltador => 6.0,
            Pincel::Cuchilla => 4.0,
            _ => 1.0,
        }
}

/// De que esta hecha la tinta: uno cada vez.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Material {
    Liso,
    /// Una raya sin bulto, para anotar.
    Lapiz,
    Luz,
    Rayado,
    Cruzado,
    Puntos,
}

impl Material {
    pub const TODOS: [Material; 6] = [
        Material::Liso,
        Material::Lapiz,
        Material::Luz,
        Material::Rayado,
        Material::Cruzado,
        Material::Puntos,
    ];

    fn de(punta: &Objeto) -> Material {
        let si = |k: &str| punta.obtener(k) == Some(&Json::booleano(true));
        match punta.obtener("trama").and_then(Json::como_cadena) {
            _ if si("alumbra") => Material::Luz,
            _ if si("plana") => Material::Lapiz,
            Some("RAYADO") => Material::Rayado,
            Some("CRUZADO") => Material::Cruzado,
            Some("PUNTOS") => Material::Puntos,
            _ => Material::Liso,
        }
    }

    /// La misma punta, de este material. Lo que vale lo de fabrica no se
    /// escribe, como hace Android.
    fn en(self, punta: &mut Objeto) {
        for k in ["alumbra", "plana", "trama"] {
            punta.quitar(k);
        }
        match self {
            Material::Liso => {}
            Material::Lapiz => punta.poner("plana", Json::booleano(true)),
            Material::Luz => punta.poner("alumbra", Json::booleano(true)),
            Material::Rayado => punta.poner("trama", Json::cadena("RAYADO")),
            Material::Cruzado => punta.poner("trama", Json::cadena("CRUZADO")),
            Material::Puntos => punta.poner("trama", Json::cadena("PUNTOS")),
        }
    }
}

/// Las de fabrica (`LAS_DE_FABRICA`): la punta, su material, el grueso y lo
/// que tapa. El color es el que se tenga.
pub const DE_FABRICA: [(Pincel, Material, f64, f64); 5] = [
    (Pincel::Redondo, Material::Liso, 3.0, 1.0),
    (Pincel::Cuadrado, Material::Liso, 6.0, 1.0),
    (Pincel::Resaltador, Material::Liso, 12.0, 0.45),
    (Pincel::Redondo, Material::Luz, 5.0, 1.0),
    (Pincel::Redondo, Material::Rayado, 10.0, 1.0),
];

/// La punta con la que se dibuja.
#[derive(Debug, Clone)]
pub struct Punta {
    pub pincel: Pincel,
    pub opacidad: f64,
    /// El `PuntaDelPincel` entero.
    pub(super) punta: Objeto,
}

impl Default for Punta {
    fn default() -> Self {
        Punta {
            pincel: Pincel::Redondo,
            opacidad: 1.0,
            punta: Objeto::nuevo(),
        }
    }
}

impl Punta {
    pub fn material(&self) -> Material {
        Material::de(&self.punta)
    }

    /// Si no da lo mismo desde todos los lados: entonces el trazo tiene que
    /// decir hacia donde mira su canto (`ejeDeLaPunta`).
    fn de_canto(&self) -> bool {
        let largo = self
            .punta
            .obtener("largo")
            .and_then(Json::contenido)
            .and_then(|t| t.parse::<f64>().ok())
            .unwrap_or(1.0);
        let perfil = self.punta.obtener("perfil").and_then(Json::como_lista);
        self.pincel == Pincel::Cuadrado || largo > 1.05 || perfil.is_some_and(|p| p.len() >= 3)
    }
}

impl Mesa {
    /// Lo de la punta puesta, en un trazo nuevo sobre un plano de ejes `u` y
    /// `v`. `pareja`: sin pulso (una linea, una figura).
    pub(super) fn poner_la_punta(&self, o: &mut Objeto, u: Pt3, v: Pt3, pareja: bool) {
        let g = gordo(self.punta.pincel, self.grosor);
        o.poner("grosor", numero(g));
        o.poner("calibre", numero(g));
        if self.punta.pincel != Pincel::Redondo {
            o.poner("pincel", Json::cadena(clave(self.punta.pincel)));
        }
        if self.punta.opacidad < 1.0 {
            o.poner("opacidad", numero(self.punta.opacidad));
        }
        let mut p = self.punta.punta.clone();
        if pareja {
            p.poner("pulso", Json::booleano(false));
        }
        if self.punta.de_canto() {
            let a = p
                .obtener("angulo")
                .and_then(Json::contenido)
                .and_then(|t| t.parse::<f64>().ok())
                .unwrap_or(0.0);
            let e = mas(por(u, a.cos()), por(v, a.sin()));
            o.poner("ejeDeLaPunta", punto_json(limpio(e)));
        }
        if !p.is_empty() {
            o.poner("punta", Json::Objeto(p));
        }
    }

    /// La punta, la de lo elegido tambien (`empincelarLaSeleccion`).
    pub(super) fn cambiar_pincel(&mut self, p: Pincel) {
        self.punta.pincel = p;
        self.en_lo_elegido(&["trazos"], |_, o| {
            if p == Pincel::Redondo {
                o.quitar("pincel");
            } else {
                o.poner("pincel", Json::cadena(clave(p)));
            }
        });
    }

    pub(super) fn cambiar_material(&mut self, m: Material) {
        m.en(&mut self.punta.punta);
        self.en_lo_elegido(&["trazos"], |_, o| {
            let mut p = match o.obtener("punta") {
                Some(Json::Objeto(p)) => p.clone(),
                _ => Objeto::nuevo(),
            };
            m.en(&mut p);
            if p.is_empty() {
                o.quitar("punta");
            } else {
                o.poner("punta", Json::Objeto(p));
            }
        });
    }

    pub(super) fn cambiar_opacidad(&mut self, v: f64) {
        self.punta.opacidad = v;
        self.en_lo_elegido(&["trazos", "imagenes"], |_, o| {
            if v < 1.0 {
                o.poner("opacidad", numero(v));
            } else {
                o.quitar("opacidad");
            }
        });
    }

    /// Las tintas guardadas en el croquis: su id y como se ven.
    pub fn tintas(&self) -> Vec<(String, Punta, String, f64)> {
        self.doc
            .lista("puntas")
            .iter()
            .filter_map(|j| {
                let o = j.como_objeto()?;
                let n = |k: &str| o.obtener(k)?.contenido()?.parse::<f64>().ok();
                let pincel = o
                    .obtener("pincel")
                    .and_then(super::super::cosa_de::<Pincel>)
                    .unwrap_or_default();
                let punta = match o.obtener("punta") {
                    Some(Json::Objeto(p)) => p.clone(),
                    _ => Objeto::nuevo(),
                };
                Some((
                    o.obtener("id")?.como_cadena()?.to_string(),
                    Punta {
                        pincel: pincel.vigente(),
                        opacidad: n("opacidad").unwrap_or(1.0),
                        punta,
                    },
                    o.obtener("color")?.como_cadena()?.to_string(),
                    n("grosor")?,
                ))
            })
            .collect()
    }

    /// Vuelve a una tinta (`usarLaPunta`): las de fabrica no tocan el color.
    pub(super) fn usar_tinta(&mut self, id: &str) -> bool {
        let Some((_, punta, color, grosor)) = self.tintas().into_iter().find(|t| t.0 == id) else {
            return false;
        };
        (self.punta, self.color, self.grosor) = (punta, color, grosor);
        true
    }

    pub(super) fn usar_de_fabrica(&mut self, i: usize) -> bool {
        let Some(&(pincel, m, grosor, opacidad)) = DE_FABRICA.get(i) else {
            return false;
        };
        let mut punta = Objeto::nuevo();
        m.en(&mut punta);
        self.punta = Punta {
            pincel,
            opacidad,
            punta,
        };
        self.grosor = grosor;
        true
    }

    pub(super) fn guardar_tinta(&mut self) -> bool {
        let mut o = Objeto::nuevo();
        o.poner("id", Json::cadena(nuevo_id()));
        o.poner("punta", Json::Objeto(self.punta.punta.clone()));
        o.poner("color", Json::cadena(self.color.clone()));
        o.poner("grosor", numero(self.grosor));
        o.poner("opacidad", numero(self.punta.opacidad));
        if self.punta.pincel != Pincel::Redondo {
            o.poner("pincel", Json::cadena(clave(self.punta.pincel)));
        }
        let c = self.doc.anadir("puntas", o);
        self.anotar(c.into_iter().collect())
    }
}
