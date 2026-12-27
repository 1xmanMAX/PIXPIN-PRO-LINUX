//! **El repaso de hoy, de una en una, y la lista de comprobacion**
//! (`ColaDeRepaso` de `Rapida.kt` y `ListaDeComprobacion` de
//! `LeccionesActivity.kt`): que se pregunta, en que paso va y que filas
//! salen. Las cuentas del repaso espaciado son de [`crate::Repaso`].

use crate::Leccion;

/// Las que tocan hoy, en fila. Guarda ids y no lecciones: una puede cambiar
/// (o borrarse) en otra ventana mientras se repasa.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ColaDeRepaso {
    cola: Vec<String>,
    i: usize,
    /// Cuantas se contestaron (las saltadas no cuentan).
    hechas: usize,
}

impl ColaDeRepaso {
    pub fn nueva(cola: Vec<String>) -> ColaDeRepaso {
        ColaDeRepaso {
            cola,
            ..Default::default()
        }
    }

    /// El id de la de ahora; `None` al acabar.
    pub fn actual(&self) -> Option<&str> {
        self.cola.get(self.i).map(String::as_str)
    }

    /// Cual va (desde 1) y de cuantas.
    pub fn progreso(&self) -> (usize, usize) {
        ((self.i + 1).min(self.cola.len()), self.cola.len())
    }

    /// Lo que lleva hecho, de 0 a 1, para la barra.
    pub fn fraccion(&self) -> f32 {
        if self.cola.is_empty() {
            1.0
        } else {
            self.i as f32 / self.cola.len() as f32
        }
    }

    pub fn hechas(&self) -> usize {
        self.hechas
    }

    /// A la siguiente. `contada`: si se contesto (y no se salto).
    pub fn pasar(&mut self, contada: bool) {
        if self.i < self.cola.len() {
            self.i += 1;
            if contada {
                self.hechas += 1;
            }
        }
    }
}

/// En que paso va: 1 pensar, 2 mirar (ya escribio algo), 3 contestar (la
/// respuesta a la vista).
pub fn paso(respuesta: &str, mostrada: bool) -> usize {
    if mostrada {
        3
    } else if !respuesta.trim().is_empty() {
        2
    } else {
        1
    }
}

/// Lo que se pregunta: lo que paso; si no se apunto, sus etiquetas o el
/// area. Sin adornos de idioma: los pone quien lo ensena.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Situacion {
    QuePaso(String),
    /// «Cuando #obra #prisa…» o «Cuando Trabajo…».
    Cuando(String),
    /// No dice nada mas que lo aprendido: «Recuerda esta leccion».
    Nada,
}

pub fn situacion(l: &Leccion) -> Situacion {
    if !l.que_paso.trim().is_empty() {
        return Situacion::QuePaso(l.que_paso.trim().to_string());
    }
    let etiquetas: Vec<String> = l
        .todas_las_etiquetas()
        .iter()
        .map(|t| format!("#{t}"))
        .collect();
    if !etiquetas.is_empty() {
        return Situacion::Cuando(etiquetas.join(" "));
    }
    if !l.area.trim().is_empty() {
        return Situacion::Cuando(l.area.trim().to_string());
    }
    Situacion::Nada
}

/// **La lista de comprobacion**: de `lecciones`, los indices de las que
/// salen —las que quieren salir y dicen que hacer distinto, y los errores—,
/// primero las graves y las que mas se repiten.
pub fn comprobacion(lecciones: &[&Leccion]) -> Vec<usize> {
    let mut v: Vec<usize> = (0..lecciones.len())
        .filter(|&i| {
            let l = lecciones[i];
            l.en_lista && (!l.proxima.trim().is_empty() || l.es_error())
        })
        .collect();
    v.sort_by(|&a, &b| {
        let (a, b) = (lecciones[a], lecciones[b]);
        b.gravedad
            .cmp(&a.gravedad)
            .then(b.repeticiones.len().cmp(&a.repeticiones.len()))
    });
    v
}

/// Lo que dice una fila de la lista: lo que hare distinto o, si no se
/// apunto, lo aprendido.
pub fn linea(l: &Leccion) -> &str {
    if l.proxima.trim().is_empty() {
        l.titulo.trim()
    } else {
        l.proxima.trim()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::leccion::TIPO_ERROR;

    fn l(id: &str, proxima: &str, gravedad: i64, veces: usize) -> Leccion {
        Leccion {
            proxima: proxima.into(),
            gravedad,
            repeticiones: vec![1; veces],
            en_lista: true,
            ..Leccion::nueva(id, 0, &format!("titulo {id}"))
        }
    }

    #[test]
    fn la_cola_pasa_de_una_en_una_y_las_saltadas_no_cuentan() {
        let mut c = ColaDeRepaso::nueva(vec!["a".into(), "b".into(), "c".into()]);
        assert_eq!((c.actual(), c.progreso()), (Some("a"), (1, 3)));
        assert_eq!(c.fraccion(), 0.0);
        c.pasar(true);
        c.pasar(false);
        assert_eq!((c.actual(), c.progreso()), (Some("c"), (3, 3)));
        c.pasar(true);
        assert_eq!((c.actual(), c.progreso()), (None, (3, 3)));
        assert_eq!((c.hechas(), c.fraccion()), (2, 1.0));
        // Acabada, pasar otra vez no suma.
        c.pasar(true);
        assert_eq!(c.hechas(), 2);
        assert_eq!(ColaDeRepaso::nueva(Vec::new()).fraccion(), 1.0);
    }

    #[test]
    fn los_tres_pasos_pensar_mirar_y_contestar() {
        assert_eq!(paso("  ", false), 1);
        assert_eq!(paso("mirar el plano", false), 2);
        assert_eq!(paso("", true), 3);
    }

    #[test]
    fn se_pregunta_lo_que_paso_o_sus_etiquetas_o_el_area() {
        let mut x = l("a", "", 1, 0);
        assert_eq!(situacion(&x), Situacion::Nada);
        x.area = "Trabajo".into();
        assert_eq!(situacion(&x), Situacion::Cuando("Trabajo".into()));
        x.etiquetas = vec!["obra".into(), "prisa".into()];
        assert_eq!(situacion(&x), Situacion::Cuando("#obra #prisa".into()));
        x.que_paso = " Se cayo el muro ".into();
        assert_eq!(situacion(&x), Situacion::QuePaso("Se cayo el muro".into()));
    }

    #[test]
    fn en_la_lista_van_las_que_dicen_que_hacer_y_los_errores_las_graves_primero() {
        let a = l("a", "si llueve, tapar", 1, 0);
        let b = l("b", "revisar antes", 3, 0);
        let c = l("c", "llamar", 3, 2);
        let sin_nada = l("d", "", 3, 5);
        let error = Leccion {
            tipo: TIPO_ERROR.into(),
            ..l("e", "", 2, 0)
        };
        let fuera = Leccion {
            en_lista: false,
            ..l("f", "algo", 3, 9)
        };
        let v = [&a, &b, &c, &sin_nada, &error, &fuera];
        assert_eq!(comprobacion(&v), [2, 1, 4, 0]);
        assert_eq!(linea(&b), "revisar antes");
        assert_eq!(linea(&error), "titulo e");
    }
}
