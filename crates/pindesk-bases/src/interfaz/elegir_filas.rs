//! **Las filas que se pueden relacionar** (`EditorDeRelacion` de Android):
//! todas las de la base de destino, con buscador; las ya elegidas al abrir,
//! delante, y el resto por su titulo.

use crate::conversion::sin_acentos;
use crate::interfaz::enlaces::titulo_de_fila;
use crate::modelo::*;
use crate::repositorio::InstantaneaFilas;

#[derive(Clone, Debug, PartialEq)]
pub struct Candidata {
    pub id: IdFila,
    pub titulo: String,
    llano: String,
}

/// Las de una base, ya ordenadas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Candidatas(Vec<Candidata>);

fn llano(s: &str) -> String {
    sin_acentos(s).to_lowercase()
}

impl Candidatas {
    /// `sin`: la fila de la que se elige, que no se relaciona consigo misma.
    pub fn de(
        base: &Base,
        filas: &InstantaneaFilas,
        elegidas: &std::collections::BTreeSet<IdFila>,
        sin: Option<&IdFila>,
        sin_titulo: &str,
    ) -> Candidatas {
        let mut l: Vec<Candidata> = filas
            .filas()
            .filter(|f| Some(&f.id) != sin)
            .map(|f| {
                let t = titulo_de_fila(base, f);
                let titulo = if t.trim().is_empty() {
                    sin_titulo.to_string()
                } else {
                    t
                };
                Candidata {
                    llano: llano(&titulo),
                    id: f.id.clone(),
                    titulo,
                }
            })
            .collect();
        l.sort_by_cached_key(|c| (!elegidas.contains(&c.id), c.llano.clone()));
        Candidatas(l)
    }

    pub fn una(&self, i: usize) -> Option<&Candidata> {
        self.0.get(i)
    }

    /// Las que llevan todas las palabras de `aguja` (sin acentos ni
    /// mayusculas), en su orden: sus indices.
    pub fn buscar(&self, aguja: &str) -> Vec<usize> {
        let aguja = llano(aguja);
        let palabras: Vec<&str> = aguja.split_whitespace().collect();
        self.0
            .iter()
            .enumerate()
            .filter(|(_, c)| palabras.iter().all(|p| c.llano.contains(p)))
            .map(|(i, _)| i)
            .collect()
    }

    /// La que cambio de id.
    pub fn seguir(&mut self, de: &IdFila, a: &IdFila) {
        for c in self.0.iter_mut().filter(|c| c.id == *de) {
            c.id = a.clone();
        }
    }
}

/// Las elegidas tras pulsar `f`: se quita si estaba; si no, se anade o, si
/// solo cabe una, la sustituye.
pub fn al_pulsar(
    elegidas: &std::collections::BTreeSet<IdFila>,
    f: &IdFila,
    varias: bool,
) -> std::collections::BTreeSet<IdFila> {
    let mut s = elegidas.clone();
    if !s.remove(f) {
        if !varias {
            s.clear();
        }
        s.insert(f.clone());
    }
    s
}

/// De una lista de `total` filas de `alto`, las que caen en una ventana de
/// `ventana` a partir de `desde` (negativo: aun no se ha llegado).
pub fn a_la_vista(total: usize, alto: f32, desde: f32, ventana: f32) -> std::ops::Range<usize> {
    if alto <= 0.0 || ventana <= 0.0 {
        return 0..0;
    }
    let primera = (desde / alto).floor().max(0.0) as usize;
    let ultima = ((desde + ventana) / alto).ceil().max(0.0) as usize;
    primera.min(total)..ultima.min(total)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::repositorio::Muestras;

    fn muchas(n: usize) -> (Base, InstantaneaFilas) {
        let b = Muestras::registro_de_planos(Some(IdBase::new("b")));
        let t = b.titulo().unwrap().id.clone();
        let filas = (0..n)
            .map(|i| {
                let v = [(t.clone(), Valor::texto(&format!("Plano {i:05} Jardín")))];
                let m = MetaFila::simple(i as i64, 0, None, None, "c");
                let f = IdFila::new(format!("f{i}"));
                Fila::nueva(f, b.id.clone(), v.into(), Vec::new(), m)
            })
            .collect();
        (b.clone(), InstantaneaFilas::de(b.id, filas, 1))
    }

    #[test]
    fn se_encuentra_una_entre_miles_y_las_elegidas_van_delante() {
        let (b, filas) = muchas(20_000);
        let elegidas = [IdFila::new("f19000")].into();
        let c = Candidatas::de(&b, &filas, &elegidas, Some(&IdFila::new("f3")), "(nada)");
        let todas = c.buscar("");
        assert_eq!(todas.len(), 19_999);
        assert_eq!(c.una(todas[0]).unwrap().id.as_str(), "f19000");
        assert_eq!(c.una(todas[1]).unwrap().id.as_str(), "f0");
        let una = c.buscar(" JARDIN 19999 ");
        assert_eq!(una.len(), 1);
        assert_eq!(c.una(una[0]).unwrap().id.as_str(), "f19999");
        assert!(c.buscar("00003 jardín").is_empty(), "ella misma no sale");
    }

    #[test]
    fn pulsar_suma_quita_o_sustituye() {
        let (a, b) = (IdFila::new("a"), IdFila::new("b"));
        let una = al_pulsar(&Default::default(), &a, true);
        assert_eq!(al_pulsar(&una, &b, true).len(), 2);
        assert_eq!(al_pulsar(&una, &b, false), [b].into());
        assert!(al_pulsar(&una, &a, false).is_empty());
    }

    #[test]
    fn solo_se_pintan_las_que_se_ven() {
        assert_eq!(a_la_vista(20_000, 40.0, 0.0, 400.0), 0..10);
        assert_eq!(a_la_vista(20_000, 40.0, 60.0, 400.0), 1..12);
        assert_eq!(a_la_vista(5, 40.0, -30.0, 400.0), 0..5);
        assert_eq!(a_la_vista(5, 40.0, 900.0, 400.0), 5..5);
        assert_eq!(a_la_vista(5, 40.0, -900.0, 400.0), 0..0);
    }
}
