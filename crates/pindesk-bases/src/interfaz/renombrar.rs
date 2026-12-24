//! **Las filas de una operacion guardada** (la pila de deshacer): seguir a la
//! que cambio de id —una tarea que pasa de su posicion a su marcador— y
//! quitar lo de las que ya no estan, para que el resto del paso se pueda dar.

use std::collections::BTreeSet;

use crate::modelo::*;
use crate::servicios::{CambioEsquema, Operacion};

/// `op` con `a` donde decia `de`, en lo que toca a `base`.
pub fn en_operacion(op: &mut Operacion, base: &IdBase, de: &IdFila, a: &IdFila) {
    if !matches!(op, Operacion::Lote { .. } | Operacion::EnVariasBases { .. }) && op.base() != base
    {
        return;
    }
    let una = |f: &mut IdFila| {
        if f == de {
            *f = a.clone();
        }
    };
    let varias = |s: &mut BTreeSet<IdFila>| {
        if s.remove(de) {
            s.insert(a.clone());
        }
    };
    match op {
        Operacion::PonerValor { fila, .. } | Operacion::EditarBloques { fila, .. } => una(fila),
        Operacion::BorrarFilas { filas, .. } | Operacion::RestaurarFilas { filas, .. } => {
            varias(filas)
        }
        Operacion::EditarEsquema {
            cambio: CambioEsquema::OrdenManual(_, fila, _),
            ..
        } => una(fila),
        Operacion::CrearFila { id, padre, .. } => {
            id.iter_mut().for_each(una);
            padre.iter_mut().for_each(una);
        }
        Operacion::Lote { ops, .. } | Operacion::EnVariasBases { partes: ops, .. } => {
            ops.iter_mut().for_each(|o| en_operacion(o, base, de, a))
        }
        Operacion::EditarEsquema { .. } | Operacion::EditarVista { .. } => {}
    }
}

/// `op` sin lo que escribe en filas que ya no estan (`esta`); nada si no
/// queda nada. Las que el propio paso devuelve o crea cuentan como que estan.
pub fn sin_las_que_faltan(
    op: &Operacion,
    esta: &dyn Fn(&IdBase, &IdFila) -> bool,
) -> Option<Operacion> {
    let mut vuelven = BTreeSet::new();
    las_que_vuelven(op, &mut vuelven);
    filtrar(op, &|b, f| vuelven.contains(f) || esta(b, f))
}

fn las_que_vuelven(op: &Operacion, l: &mut BTreeSet<IdFila>) {
    match op {
        Operacion::RestaurarFilas { filas, .. } => l.extend(filas.iter().cloned()),
        Operacion::CrearFila { id, .. } => l.extend(id.iter().cloned()),
        Operacion::Lote { ops, .. } | Operacion::EnVariasBases { partes: ops, .. } => {
            ops.iter().for_each(|o| las_que_vuelven(o, l));
        }
        _ => {}
    }
}

fn filtrar(op: &Operacion, esta: &dyn Fn(&IdBase, &IdFila) -> bool) -> Option<Operacion> {
    let quedan = |ops: &[Operacion]| -> Option<Vec<Operacion>> {
        let l: Vec<Operacion> = ops.iter().filter_map(|o| filtrar(o, esta)).collect();
        (!l.is_empty()).then_some(l)
    };
    match op {
        Operacion::PonerValor { base, fila, .. }
        | Operacion::EditarBloques { base, fila, .. }
        | Operacion::EditarEsquema {
            base,
            cambio: CambioEsquema::OrdenManual(_, fila, _),
        } => esta(base, fila).then(|| op.clone()),
        Operacion::BorrarFilas { base, filas } => {
            let filas: BTreeSet<IdFila> = filas.iter().filter(|f| esta(base, f)).cloned().collect();
            (!filas.is_empty()).then(|| Operacion::BorrarFilas {
                base: base.clone(),
                filas,
            })
        }
        Operacion::Lote {
            base,
            ops,
            etiqueta,
        } => Some(Operacion::Lote {
            base: base.clone(),
            ops: quedan(ops)?,
            etiqueta: etiqueta.clone(),
        }),
        Operacion::EnVariasBases { base, partes } => Some(Operacion::EnVariasBases {
            base: base.clone(),
            partes: quedan(partes)?,
        }),
        Operacion::CrearFila { .. }
        | Operacion::RestaurarFilas { .. }
        | Operacion::EditarEsquema { .. }
        | Operacion::EditarVista { .. } => Some(op.clone()),
    }
}
