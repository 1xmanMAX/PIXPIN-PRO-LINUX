//! Copiar y pegar elementos del lienzo.
//!
//! Dos cosas que parecen detalles y no lo son:
//!
//! - **Lo pegado estrena identidad.** Ids nuevos, claro, pero tambien nombres
//!   de grupo nuevos: si la copia conservara el grupo del original, mover uno
//!   arrastraria al otro y no habria forma de separarlos. Un grupo copiado es
//!   otro grupo.
//! - **Se pega desplazado y queda elegido**, como en Excalidraw. Pegar encima
//!   del original deja al usuario sin saber si paso algo.
//!
//! Las posiciones relativas se respetan: lo que estaba junto sigue junto.

use crate::elemento::Elemento;
use crate::escena::Escena;
use crate::seleccion::Seleccion;

/// Lo que se desplaza lo pegado respecto al original, en unidades de lienzo.
/// El mismo salto que usa duplicar.
pub const DESPLAZAMIENTO: f32 = 10.0;

/// Se lleva una copia de lo elegido, en el orden en que esta en la escena.
///
/// El orden importa: pegarlo despues tiene que reponer quien tapa a quien.
pub fn copiar(escena: &Escena, sel: &Seleccion) -> Vec<Elemento> {
    escena
        .visibles()
        .filter(|e| sel.contiene(e.id))
        .cloned()
        .collect()
}

/// Mete una copia en la escena, desplazada, y devuelve los ids nuevos para
/// poder elegirlos.
///
/// Todo en un solo paso de deshacer: pegar cinco figuras y tener que deshacer
/// cinco veces seria un castigo.
pub fn pegar(escena: &mut Escena, elementos: &[Elemento], dx: f32, dy: f32) -> Vec<u64> {
    if elementos.is_empty() {
        return Vec::new();
    }
    // Cada grupo del original necesita su equivalente en la copia, y el mismo
    // para todos los elementos que lo compartan: si no, dos figuras del mismo
    // grupo acabarian en dos grupos distintos.
    let mut equivalente: std::collections::HashMap<String, String> = Default::default();

    // De cada id del original, el de su copia.
    let mut ids: std::collections::HashMap<String, String> = Default::default();
    let mut copias = Vec::with_capacity(elementos.len());
    for original in elementos {
        let mut copia = original.clone();
        copia.mover(dx, dy);
        for g in &mut copia.grupos {
            let nuevo = equivalente.entry(g.clone()).or_insert_with(|| {
                // El mismo criterio que `organizar::agrupar`. Una parte con
                // nombre lo conserva (`parte:Salida@g…`), y una pieza de
                // anotar sigue siendo una pieza.
                let nuevo = crate::organizar::grupo_nuevo();
                match crate::biblioteca::nombre_de_parte(g) {
                    Some(n) => crate::biblioteca::grupo_de_parte(n, &nuevo),
                    None if g.starts_with("pieza-") => format!("pieza-{nuevo}"),
                    None => nuevo,
                }
            });
            g.clone_from(nuevo);
        }
        // La copia es otra figura: con el id del original, el fichero llevaria
        // dos con el mismo. **Lo de una pieza** lo lleva hecho de su grupo
        // (`<grupo>-<rol>`).
        let id = match (
            copia.grupos.first().filter(|g| g.starts_with("pieza-")),
            crate::piezas::en_escena::rol_de(&copia),
        ) {
            (Some(g), Some(rol)) => format!("{g}-{rol}"),
            _ => crate::ids::al_azar(),
        };
        ids.insert(crate::enlace::id_de_texto_de(original), id.clone());
        copia.extras.id_de_fichero = Some(id);
        copias.push(copia);
    }
    crate::ids::seguir(&mut copias, &ids);
    escena.abrir_paso();
    let nuevos = copias.into_iter().map(|c| escena.anadir(c)).collect();
    escena.cerrar_paso();
    nuevos
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::elemento::{ColorRgba, EstiloTrazo, Figura};

    fn rect(x: f32, y: f32) -> Elemento {
        Elemento {
            id: 0,
            figura: Figura::Rectangulo,
            x,
            y,
            ancho: 20.0,
            alto: 10.0,
            angulo: 0.0,
            trazo: ColorRgba::opaco(0.0, 0.0, 0.0),
            estilo_relleno: Default::default(),
            relleno: None,
            grosor: 2.0,
            estilo: EstiloTrazo::Solido,
            rugosidad: 1.0,
            opacidad: 1.0,
            semilla: 1,
            version: 0,
            borrado: false,
            grupos: Vec::new(),
            bloqueado: false,
            enlace: None,
            redondo: false,
            material: Default::default(),
            extras: Default::default(),
        }
    }

    fn escena_con(cuantos: usize) -> (Escena, Vec<u64>) {
        let mut e = Escena::nueva();
        let ids = (0..cuantos)
            .map(|i| e.anadir(rect(i as f32 * 100.0, 0.0)))
            .collect();
        (e, ids)
    }

    #[test]
    fn lo_pegado_conserva_las_distancias_y_queda_desplazado() {
        let (mut escena, ids) = escena_con(2);
        let mut sel = Seleccion::default();
        sel.poner_todos(ids.clone());
        let copiado = copiar(&escena, &sel);
        assert_eq!(copiado.len(), 2);

        let nuevos = pegar(&mut escena, &copiado, DESPLAZAMIENTO, DESPLAZAMIENTO);
        assert_eq!(nuevos.len(), 2);
        assert_eq!(escena.visibles().count(), 4, "los originales siguen ahi");

        let a = escena.buscar(nuevos[0]).unwrap();
        let b = escena.buscar(nuevos[1]).unwrap();
        assert_eq!((a.x, a.y), (DESPLAZAMIENTO, DESPLAZAMIENTO));
        // Lo que estaba a cien de distancia sigue a cien.
        assert_eq!(b.x - a.x, 100.0);
        // Y son otros elementos, no los mismos.
        assert!(!ids.contains(&nuevos[0]));
    }

    #[test]
    fn un_grupo_copiado_es_otro_grupo() {
        let (mut escena, ids) = escena_con(2);
        let mut sel = Seleccion::default();
        sel.poner_todos(ids.clone());
        let grupo = crate::organizar::agrupar(&mut escena, &sel).expect("dos elementos se agrupan");

        let copiado = copiar(&escena, &sel);
        let nuevos = pegar(&mut escena, &copiado, 10.0, 10.0);

        let g0 = escena.buscar(nuevos[0]).unwrap().grupos.clone();
        let g1 = escena.buscar(nuevos[1]).unwrap().grupos.clone();
        // Las dos copias comparten grupo entre ellas...
        assert_eq!(g0, g1);
        assert_eq!(g0.len(), 1);
        // ...pero NO el del original: si no, mover una arrastraria la otra y
        // no habria forma de separarlas.
        assert_ne!(g0[0], grupo);
    }

    #[test]
    fn pegar_es_un_solo_paso_de_deshacer() {
        let (mut escena, ids) = escena_con(3);
        let mut sel = Seleccion::default();
        sel.poner_todos(ids);
        let copiado = copiar(&escena, &sel);
        pegar(&mut escena, &copiado, 10.0, 10.0);
        assert_eq!(escena.visibles().count(), 6);
        // Una sola vez, no tres: pegar tres figuras y deshacer tres veces
        // seria un castigo.
        escena.deshacer();
        assert_eq!(escena.visibles().count(), 3);
    }

    #[test]
    fn sin_nada_elegido_no_se_copia_ni_se_pega_nada() {
        let (mut escena, _) = escena_con(2);
        let vacia = Seleccion::default();
        assert!(copiar(&escena, &vacia).is_empty());
        // Y pegar nada no abre un paso de deshacer vacio, que dejaria al
        // usuario pulsando Ctrl+Z sin que pase nada.
        assert!(pegar(&mut escena, &[], 10.0, 10.0).is_empty());
        assert_eq!(escena.visibles().count(), 2);
        escena.deshacer();
        assert_eq!(escena.visibles().count(), 1, "deshizo el ultimo anadir");
    }

    /// La copia es otra figura: id propio en cada pegada, y lo atado entre lo
    /// copiado sigue atado entre las copias; lo atado a lo de fuera se suelta.
    #[test]
    fn cada_copia_estrena_su_id_y_lo_atado_dentro_sigue_atado() {
        use crate::elemento::{Atado, Enganche};
        use crate::enlace::id_de_texto_de;
        let mut escena = Escena::nueva();
        let mut caja = rect(0.0, 0.0);
        caja.extras.id_de_fichero = Some("pc1".into());
        caja.extras.atados = ["pc2", "pc9"]
            .map(|id| Atado {
                id: id.into(),
                tipo: "arrow".into(),
            })
            .to_vec();
        let mut flecha = rect(50.0, 0.0);
        flecha.extras.id_de_fichero = Some("pc2".into());
        flecha.extras.contenedor = Some("pc1".into());
        let punta = |a: &str| {
            Some(Enganche {
                elemento: a.into(),
                foco: 0.0,
                hueco: 1.0,
                punto_fijo: None,
                modo: Default::default(),
            })
        };
        flecha.extras.enganche_inicio = punta("pc1");
        flecha.extras.enganche_fin = punta("pc9");
        let v = [caja, flecha];
        for e in &v {
            escena.anadir(e.clone());
        }
        let mut ids = std::collections::HashSet::new();
        for _ in 0..2 {
            let n = pegar(&mut escena, &v, 1.0, 1.0);
            let (c, f) = (escena.buscar(n[0]).unwrap(), escena.buscar(n[1]).unwrap());
            let (idc, idf) = (id_de_texto_de(c), id_de_texto_de(f));
            assert_eq!(c.extras.atados.len(), 1);
            assert_eq!(c.extras.atados[0].id, idf);
            assert_eq!(f.extras.contenedor.as_ref(), Some(&idc));
            assert_eq!(f.extras.enganche_inicio.as_ref().unwrap().elemento, idc);
            assert!(f.extras.enganche_fin.is_none());
            ids.extend([idc, idf]);
        }
        assert_eq!(ids.len(), 4);
        // Los originales, como estaban.
        assert_eq!(id_de_texto_de(&escena.elementos[0]), "pc1");
        assert_eq!(escena.elementos[0].extras.atados.len(), 2);
        assert_eq!(id_de_texto_de(&escena.elementos[1]), "pc2");
        // Y una copia a mano que se anade sin mas, tampoco lo repite.
        let n = escena.anadir(v[0].clone());
        assert_ne!(id_de_texto_de(escena.buscar(n).unwrap()), "pc1");
    }
}
