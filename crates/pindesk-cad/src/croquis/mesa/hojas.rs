//! **Las hojas y los cuerpos sobre los que se dibuja** (`Lamina3D`).
//!
//! En el movil hay una sola a la vez, la nueva sustituye a la vieja y se
//! lleva el espejo, que estaba trazado sobre ella: aqui igual, o el croquis
//! no se abriria alli como se dejo. Alli se trazan mirando; con raton se
//! ponen desde lo que ya hay: el plano de trabajo, uno o dos trazos elegidos,
//! o un clic y un radio.

use super::*;
use crate::croquis::FormaDeBola;

const COLOR_DE_LA_HOJA: &str = "#ffffff";
/// Lo que barre a cada lado una hoja que no se acaba (`EL_PLANO_ENTERO`).
const SIN_FIN: f64 = 40000.0;
/// Medio ancho de la hoja que sale del plano de trabajo.
const MEDIO_ANCHO: f64 = 10.0 * METRO;
/// Entre dos trazos, los puntos de la regla que los une.
const PUNTOS_DE_LA_REGLA: usize = 64;

/// `remuestreado`: el mismo recorrido con `n` puntos repartidos parejos.
pub fn remuestrear(p: &[Pt3], n: usize) -> Vec<Pt3> {
    if p.len() < 2 || n < 2 {
        return p.to_vec();
    }
    let tramos: Vec<f64> = p.windows(2).map(|w| largo(menos(w[1], w[0]))).collect();
    let total: f64 = tramos.iter().sum();
    if total < 1e-12 {
        return vec![p[0]; n];
    }
    let (mut i, mut llevado) = (0, 0.0);
    (0..n)
        .map(|k| {
            let meta = total * k as f64 / (n - 1) as f64;
            while i < tramos.len() - 1 && llevado + tramos[i] < meta {
                llevado += tramos[i];
                i += 1;
            }
            let t = if tramos[i] < 1e-12 {
                0.0
            } else {
                (meta - llevado) / tramos[i]
            };
            mas(p[i], por(menos(p[i + 1], p[i]), t))
        })
        .collect()
}

impl Mesa {
    fn hoja_nueva(&self, perfil: &[Pt3], direccion: Pt3, fondo: f64) -> Objeto {
        let mut o = Objeto::nuevo();
        o.poner("id", Json::cadena(nuevo_id()));
        o.poner(
            "perfil",
            Json::Lista(perfil.iter().map(|p| punto_json(limpio(*p))).collect()),
        );
        o.poner("direccion", punto_json(limpio(direccion)));
        o.poner("fondo", numero(fondo));
        o.poner("color", Json::cadena(COLOR_DE_LA_HOJA));
        o.poner("grosor", numero(self.grosor));
        o
    }

    /// La pone en vez de la que hubiera, y se pasa a dibujar en ella.
    fn poner_hoja(&mut self, o: Objeto) -> bool {
        let id = o
            .obtener("id")
            .and_then(Json::como_cadena)
            .map(String::from);
        let mut v = self.quitar_las_hojas();
        v.extend(self.doc.poner_campo("espejo", None));
        v.extend(self.doc.anadir("laminas", o));
        self.plano = Plano::Hoja;
        let hecho = self.anotar(v);
        // Elegida, para colocarla en seguida.
        self.herramienta = Herramienta::Elegir;
        self.elegidos = id.into_iter().collect();
        hecho
    }

    fn quitar_las_hojas(&mut self) -> Vec<Cambio> {
        let ids: Vec<String> = self
            .doc
            .lista("laminas")
            .iter()
            .filter_map(|j| Some(j.como_objeto()?.obtener("id")?.como_cadena()?.to_string()))
            .collect();
        ids.iter()
            .filter_map(|id| self.doc.quitar("laminas", id))
            .collect()
    }

    pub(super) fn quitar_la_hoja(&mut self) -> bool {
        let mut v = self.quitar_las_hojas();
        v.extend(self.doc.poner_campo("espejo", None));
        if self.plano == Plano::Hoja {
            self.plano = Plano::Suelo;
        }
        self.anotar(v)
    }

    /// El plano de trabajo, como hoja del croquis: el movil dibuja en el.
    pub(super) fn hoja_del_plano(&mut self) -> bool {
        if self.plano == Plano::Hoja {
            return false;
        }
        let (u, v, _) = self.plano.ejes();
        let (a, b) = (
            menos(self.nivel, por(u, MEDIO_ANCHO)),
            mas(self.nivel, por(u, MEDIO_ANCHO)),
        );
        let mut o = self.hoja_nueva(&[a, b], v, SIN_FIN);
        o.poner("infinita", Json::booleano(true));
        self.poner_hoja(o)
    }

    /// Con un trazo elegido, el barrido por la perpendicular de donde se
    /// dibujo; con dos, la superficie que va de uno a otro (`unirLosTrazos`).
    pub(super) fn hoja_de_lo_elegido(&mut self) -> bool {
        let t: Vec<(Vec<Pt3>, Option<Pt3>)> = self
            .trazos_elegidos()
            .filter(|t| t.puntos.len() > 1)
            .map(|t| (t.puntos.clone(), t.normal))
            .collect();
        let o = match t.as_slice() {
            [(p, n)] => {
                let n = n.unwrap_or_else(|| self.plano.ejes().2);
                let mut o = self.hoja_nueva(p, n, SIN_FIN);
                o.poner("infinita", Json::booleano(true));
                o
            }
            [(a, _), (b, _)] => {
                // En el mismo sentido, o la hoja sale retorcida.
                let mut b = b.clone();
                let (primero, ultimo) = (b[0], b[b.len() - 1]);
                if largo(menos(primero, a[0])) > largo(menos(ultimo, a[0])) {
                    b.reverse();
                }
                let n = a.len().max(b.len()).min(PUNTOS_DE_LA_REGLA);
                let otro = remuestrear(&b, n);
                let mut o = self.hoja_nueva(&remuestrear(a, n), self.plano.ejes().2, 0.0);
                o.poner(
                    "otroPerfil",
                    Json::Lista(otro.iter().map(|p| punto_json(limpio(*p))).collect()),
                );
                o
            }
            _ => return false,
        };
        self.poner_hoja(o)
    }

    /// Una bola, un cilindro, un cono o un anillo, de pie sobre el plano
    /// (`normal`) y con el centro en el.
    pub(super) fn cuerpo(&mut self, centro: Pt3, radio: f64, normal: Pt3) -> bool {
        let forma = match self.forma {
            FormaDeBola::Cilindro => "CILINDRO",
            FormaDeBola::Cono => "CONO",
            FormaDeBola::Anillo => "ANILLO",
            _ => "BOLA",
        };
        let (u, v) = self.ejes_en(normal);
        let mut e = Objeto::nuevo();
        e.poner("centro", punto_json(limpio(centro)));
        e.poner("radio", numero(radio));
        if normal.z.abs() < 1.0 - 1e-9 {
            // De pie en su plano y no en el suelo.
            let ejes = [u, v, normal].map(|x| punto_json(limpio(x)));
            e.poner("ejes", Json::Lista(ejes.to_vec()));
        }
        if forma != "BOLA" {
            e.poner("forma", Json::cadena(forma));
        }
        let mut o = self.hoja_nueva(&[centro, mas(centro, por(u, radio))], normal, 0.0);
        o.poner("esfera", Json::Objeto(e));
        self.poner_hoja(o)
    }

    /// Las lineas de una hoja, para tocarla y para ensenarla elegida.
    pub(super) fn lineas_de_la_hoja(l: &Lamina3D) -> Vec<Vec<Pt3>> {
        let Some(e) = &l.esfera else {
            // La que no se acaba, solo por donde se trazo.
            if l.infinita {
                return vec![l.perfil.clone()];
            }
            let mut c = l.contorno(l.fondo);
            c.extend(c.first().copied());
            return vec![c];
        };
        use std::f64::consts::{FRAC_PI_2, PI, TAU};
        const N: usize = 48;
        let vuelta = |s: f64| {
            (0..=N)
                .map(|i| e.punto(TAU * i as f64 / N as f64, s))
                .collect()
        };
        let subida = |v: f64| {
            (0..=N)
                .map(|i| e.punto(v, -FRAC_PI_2 + PI * i as f64 / N as f64))
                .collect()
        };
        let mut v: Vec<Vec<Pt3>> = [-FRAC_PI_2, 0.0, FRAC_PI_2].map(vuelta).to_vec();
        v.extend([0.0, FRAC_PI_2, PI, PI + FRAC_PI_2].map(subida));
        v
    }
}
