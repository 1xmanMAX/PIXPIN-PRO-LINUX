//! **Filtro de los resumenes** («contar donde Estado no es Hecho», §7.6): la
//! parte del filtro de `MotorDeConsultasSencillo.kt` (§6.1–6.3) que necesitan
//! los resumenes con filtro mientras no llega el motor de consultas (PT3).
//! Se puede cambiar por otro con [`super::FiltradorDeFilas`].

use std::collections::BTreeSet;
use std::sync::Arc;

use super::lexico::es_cifra;
use super::{Contexto, MotorDeFormulas, ResolverRelacion};
use crate::conversion::sin_acentos;
use crate::decimal::Decimal;
use crate::fecha::{Dia, Instante, dias_del_mes};
use crate::modelo::*;
use crate::servicios::Dato;

/// Intervalos de las fechas relativas (§6.2), en dias locales
/// (`FechasRelativas.intervalo`). `semana_empieza`: 1 lunes … 7 domingo.
pub fn intervalo_relativo(r: RelativaFecha, n: i32, hoy: Dia, semana_empieza: u32) -> (Dia, Dia) {
    let atras = (i64::from(hoy.dia_de_la_semana()) - i64::from(semana_empieza)).rem_euclid(7);
    let lunes = hoy.mas_dias(-atras);
    let k = i64::from(n.max(1));
    let mes = |d: Dia, delta: i64| {
        let t = i64::from(d.anio) * 12 + i64::from(d.mes) - 1 + delta;
        let anio = t.div_euclid(12) as i32;
        let m = (t.rem_euclid(12) + 1) as u32;
        let ini = Dia::nuevo(anio, m, 1).unwrap_or(d);
        let fin = Dia::nuevo(anio, m, dias_del_mes(anio, m)).unwrap_or(d);
        (ini, fin)
    };
    use RelativaFecha as R;
    match r {
        R::Hoy => (hoy, hoy),
        R::Ayer => (hoy.mas_dias(-1), hoy.mas_dias(-1)),
        R::Manana => (hoy.mas_dias(1), hoy.mas_dias(1)),
        R::EstaSemana => (lunes, lunes.mas_dias(6)),
        R::SemanaPasada => (lunes.mas_dias(-7), lunes.mas_dias(-1)),
        R::SemanaQueViene => (lunes.mas_dias(7), lunes.mas_dias(13)),
        R::EsteMes => mes(hoy, 0),
        R::MesPasado => mes(hoy, -1),
        R::MesQueViene => mes(hoy, 1),
        R::EsteAnio => (
            Dia::nuevo(hoy.anio, 1, 1).unwrap_or(hoy),
            Dia::nuevo(hoy.anio, 12, 31).unwrap_or(hoy),
        ),
        R::ProximosNDias => (hoy, hoy.mas_dias(k - 1)),
        R::UltimosNDias => (hoy.mas_dias(-(k - 1)), hoy),
        R::ProximasNSemanas => (lunes, lunes.mas_dias(7 * k - 1)),
        R::UltimasNSemanas => (lunes.mas_dias(-7 * (k - 1)), lunes.mas_dias(6)),
    }
}

/// Las filas de `filas` que cumplen `filtro` en la base `base`.
pub(crate) fn filtrar<'f>(
    motor: &MotorDeFormulas,
    filtro: &Filtro,
    base: &Base,
    filas: Vec<&'f Fila>,
    ctx: &Contexto,
) -> Vec<&'f Fila> {
    let e = Ejecucion { motor, ctx };
    let esquema = Arc::new(base.propiedades.clone());
    filas
        .into_iter()
        .filter(|f| e.cumple(filtro, f, base, &esquema))
        .collect()
}

struct Ejecucion<'a> {
    motor: &'a MotorDeFormulas,
    ctx: &'a Contexto,
}

struct PorBases<'a>(&'a Contexto);

impl ResolverRelacion for PorBases<'_> {
    fn esquema(&self, destino: &IdBase) -> Option<Arc<Vec<Propiedad>>> {
        (self.0.bases)(destino).map(|b| Arc::new(b.propiedades.clone()))
    }
}

fn opcion_viva<'p>(p: &'p Propiedad, id: &IdOpcion) -> Option<&'p Opcion> {
    p.opciones()
        .and_then(|o| o.opcion(id))
        .filter(|o| o.borrada.is_none())
}

fn en_blanco(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

impl Ejecucion<'_> {
    fn hoy(&self) -> Dia {
        self.ctx.ahora.fecha
    }

    /// Lo que vale una propiedad en una fila, ya resuelto. Nada = vacio.
    fn valor(&self, f: &Fila, p: &Propiedad, esquema: &Arc<Vec<Propiedad>>) -> Option<Valor> {
        let persona = |id: &Option<String>| {
            id.as_ref().map(|i| {
                let nombre = i.split_once(':').map_or(i.as_str(), |(_, r)| r);
                Valor::Personas(vec![RefPersona::nueva(i, nombre)])
            })
        };
        match p.tipo {
            TipoProp::Creado => Some(self.fecha_de_ms(f.meta.creado)),
            TipoProp::Editado => Some(self.fecha_de_ms(f.meta.editado)),
            TipoProp::CreadoPor => persona(&f.meta.creado_por),
            TipoProp::EditadoPor => persona(&f.meta.editado_por),
            TipoProp::Formula => {
                let fuente = match &p.config {
                    ConfigProp::Formula { fuente } => fuente.clone(),
                    _ => String::new(),
                };
                let comp = self.motor.compilar(&fuente, esquema, &PorBases(self.ctx));
                match self.motor.evaluar(&comp, f, self.ctx).dato {
                    Dato::Num(n) => Some(Valor::Numero(n)),
                    Dato::Txt(t) => (!t.is_empty()).then_some(Valor::Texto(t)),
                    Dato::Logico(b) => Some(Valor::Casilla(b)),
                    Dato::Fecha { inicio, fin } => Some(Valor::Fecha { inicio, fin }),
                    _ => None,
                }
            }
            TipoProp::Resumen => None,
            _ => f.valores.get(&p.id).cloned(),
        }
    }

    fn fecha_de_ms(&self, ms: i64) -> Valor {
        let z = self.ctx.ahora.zona();
        let (d, h) = z.local(ms.div_euclid(1000));
        Valor::fecha(Instante::con_hora(d, h, Some(&z.id)))
    }

    fn es_vacio(p: &Propiedad, v: Option<&Valor>) -> bool {
        match v {
            None => true,
            Some(Valor::Texto(t)) => en_blanco(t),
            Some(Valor::Opcion(id)) => opcion_viva(p, id).is_none(),
            Some(Valor::Opciones(ids)) => !ids.iter().any(|id| opcion_viva(p, id).is_some()),
            Some(Valor::Personas(v)) => v.is_empty(),
            Some(Valor::Archivos(v)) => v.is_empty(),
            Some(Valor::Relacion(v)) => v.is_empty(),
            Some(Valor::Casilla(b)) => !b,
            _ => false,
        }
    }

    fn cumple(&self, f: &Filtro, fila: &Fila, b: &Base, esquema: &Arc<Vec<Propiedad>>) -> bool {
        match f {
            Filtro::Grupo { todas, hijos } => {
                if hijos.is_empty() {
                    true
                } else if *todas {
                    hijos.iter().all(|h| self.cumple(h, fila, b, esquema))
                } else {
                    hijos.iter().any(|h| self.cumple(h, fila, b, esquema))
                }
            }
            Filtro::Condicion { ruta, op, valor } => {
                self.condicion(ruta, *op, valor.as_ref(), fila, b, esquema)
            }
        }
    }

    fn condicion(
        &self,
        ruta: &RutaProp,
        op: Operador,
        valor: Option<&Operando>,
        fila: &Fila,
        b: &Base,
        esquema: &Arc<Vec<Propiedad>>,
    ) -> bool {
        if let Some(atraves) = &ruta.atraves {
            let Some(rel) = b
                .propiedad(atraves)
                .filter(|p| p.borrada.is_none() && p.tipo == TipoProp::Relacion)
            else {
                return true; // sin propiedad: se ignora (§12.2)
            };
            let ConfigProp::Relacion { destino, .. } = &rel.config else {
                return true;
            };
            let Some(base_destino) = (self.ctx.bases)(destino) else {
                return false;
            };
            let Some(filas) = (self.ctx.otras)(destino) else {
                return false;
            };
            let esquema_destino = Arc::new(base_destino.propiedades.clone());
            let directa = RutaProp::de(ruta.prop.clone());
            return match fila.valores.get(&rel.id) {
                Some(Valor::Relacion(ids)) => ids.iter().any(|id| {
                    filas.fila(id).is_some_and(|f| {
                        self.condicion(&directa, op, valor, f, &base_destino, &esquema_destino)
                    })
                }),
                _ => false,
            };
        }
        let Some(p) = b.propiedad(&ruta.prop).filter(|p| p.borrada.is_none()) else {
            return true;
        };
        let v = self.valor(fila, p, esquema);
        let vacio = Self::es_vacio(p, v.as_ref());
        match op {
            Operador::Vacio => return vacio,
            Operador::NoVacio => return !vacio,
            Operador::Marcada => return matches!(v, Some(Valor::Casilla(true))),
            Operador::NoMarcada => return !matches!(v, Some(Valor::Casilla(true))),
            _ => {}
        }
        if vacio {
            return op.es_negativo();
        }
        match &v {
            Some(Valor::Texto(t)) => texto(p, t, op, valor),
            Some(Valor::Numero(n)) => numero(n, op, valor),
            Some(Valor::Ident(n)) => numero(&Decimal::de_entero(*n), op, valor),
            Some(Valor::Opcion(id)) => opcion(p, id, op, valor),
            Some(Valor::Opciones(ids)) => multi(ids, op, valor),
            Some(Valor::Fecha { inicio, fin }) => self.fecha(inicio, fin.as_ref(), op, valor),
            Some(Valor::Personas(v)) => {
                let ids: BTreeSet<&str> = v.iter().map(|x| x.id.as_str()).collect();
                self.personas(&ids, op, valor)
            }
            Some(Valor::Relacion(ids)) => self.relacion(ids, op, valor),
            Some(Valor::Archivos(v)) => op == Operador::Contiene && archivos(v, valor),
            Some(Valor::Casilla(_)) | None => false,
        }
    }

    fn personas(&self, ids: &BTreeSet<&str>, op: Operador, o: Option<&Operando>) -> bool {
        let q: BTreeSet<&str> = match o {
            Some(Operando::Lit(Valor::Personas(v))) => v.iter().map(|x| x.id.as_str()).collect(),
            Some(Operando::Lista(l)) => l
                .iter()
                .flat_map(|v| match v {
                    Valor::Personas(p) => p.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
                    _ => Vec::new(),
                })
                .collect(),
            _ => BTreeSet::new(),
        };
        match op {
            Operador::Contiene | Operador::Es => ids.iter().any(|i| q.contains(i)),
            Operador::NoContiene | Operador::NoEs => !ids.iter().any(|i| q.contains(i)),
            Operador::SoyYo => ids.iter().any(|i| self.ctx.yo.contains(*i)),
            _ => false,
        }
    }

    fn relacion(&self, ids: &BTreeSet<IdFila>, op: Operador, o: Option<&Operando>) -> bool {
        let q: BTreeSet<IdFila> = match o {
            Some(Operando::EstaFila) => self.ctx.esta_fila.iter().cloned().collect(),
            Some(Operando::Lit(Valor::Relacion(f))) => f.clone(),
            Some(Operando::Lista(l)) => l
                .iter()
                .flat_map(|v| match v {
                    Valor::Relacion(f) => f.iter().cloned().collect::<Vec<_>>(),
                    _ => Vec::new(),
                })
                .collect(),
            _ => BTreeSet::new(),
        };
        match op {
            Operador::Contiene | Operador::Es => ids.iter().any(|i| q.contains(i)),
            Operador::NoContiene | Operador::NoEs => !ids.iter().any(|i| q.contains(i)),
            _ => false,
        }
    }

    /// Intervalo de dias locales [desde, hasta] de un operando de fecha.
    fn intervalo(&self, o: Option<&Operando>) -> Option<(Dia, Dia)> {
        match o {
            Some(Operando::Lit(Valor::Fecha { inicio, fin })) => {
                Some((inicio.fecha, fin.as_ref().unwrap_or(inicio).fecha))
            }
            Some(Operando::Rango(a, b)) => {
                let a = match a {
                    Valor::Fecha { inicio, .. } => inicio.fecha,
                    _ => return None,
                };
                let b = match b {
                    Valor::Fecha { inicio, fin } => fin.as_ref().unwrap_or(inicio).fecha,
                    _ => return None,
                };
                Some((a.min(b), a.max(b)))
            }
            Some(Operando::FechaRel(r, n)) => Some(intervalo_relativo(
                *r,
                *n,
                self.hoy(),
                self.ctx.semana_empieza,
            )),
            _ => None,
        }
    }

    fn fecha(
        &self,
        inicio: &Instante,
        fin: Option<&Instante>,
        op: Operador,
        o: Option<&Operando>,
    ) -> bool {
        let ini = inicio.fecha;
        let fin = fin.unwrap_or(inicio).fecha;
        let Some((d, h)) = self.intervalo(o) else {
            return op.es_negativo();
        };
        match op {
            Operador::Es | Operador::Entre | Operador::Relativa => fin >= d && ini <= h,
            Operador::NoEs => fin < d || ini > h,
            Operador::Antes => fin < d,
            Operador::Despues => ini > h,
            Operador::EnOAntes => fin <= h,
            Operador::EnODespues => ini >= d,
            _ => false,
        }
    }
}

fn texto_de(o: Option<&Operando>) -> Option<&str> {
    match o {
        Some(Operando::Texto(t)) => Some(t),
        Some(Operando::Lit(Valor::Texto(t))) => Some(t),
        _ => None,
    }
}

fn texto(p: &Propiedad, v: &str, op: Operador, o: Option<&Operando>) -> bool {
    let Some(q) = texto_de(o) else {
        return op.es_negativo();
    };
    let (a, b) = if p.tipo == TipoProp::Telefono {
        let cifras = |s: &str| {
            s.chars()
                .filter(|c| c.len_utf16() == 1 && es_cifra(*c as u16))
                .collect::<String>()
        };
        (cifras(v), cifras(q))
    } else {
        (sin_acentos(v.trim()), sin_acentos(q.trim()))
    };
    match op {
        Operador::Es => a == b,
        Operador::NoEs => a != b,
        Operador::Contiene => a.contains(&b),
        Operador::NoContiene => !a.contains(&b),
        Operador::Empieza => a.starts_with(&b),
        Operador::Termina => a.ends_with(&b),
        _ => false,
    }
}

fn numero_de(v: &Valor) -> Option<Decimal> {
    match v {
        Valor::Numero(n) => Some(*n),
        Valor::Ident(n) => Some(Decimal::de_entero(*n)),
        _ => None,
    }
}

fn numero(n: &Decimal, op: Operador, o: Option<&Operando>) -> bool {
    if op == Operador::Entre {
        let Some(Operando::Rango(d, h)) = o else {
            return false;
        };
        let (Some(d), Some(h)) = (numero_de(d), numero_de(h)) else {
            return false;
        };
        return *n >= d.min(h) && *n <= h.max(d);
    }
    let x = match o {
        Some(Operando::Lit(v)) => numero_de(v),
        _ => None,
    };
    let Some(x) = x else {
        return op.es_negativo();
    };
    let k = n.cmp(&x);
    use std::cmp::Ordering::*;
    match op {
        Operador::Igual | Operador::Es => k == Equal,
        Operador::Distinto | Operador::NoEs => k != Equal,
        Operador::Mayor => k == Greater,
        Operador::MayorIgual => k != Less,
        Operador::Menor => k == Less,
        Operador::MenorIgual => k != Greater,
        _ => false,
    }
}

fn opciones(o: Option<&Operando>) -> BTreeSet<IdOpcion> {
    let de = |v: &Valor| match v {
        Valor::Opcion(id) => vec![id.clone()],
        Valor::Opciones(ids) => ids.iter().cloned().collect(),
        _ => Vec::new(),
    };
    match o {
        Some(Operando::Lit(v)) => de(v).into_iter().collect(),
        Some(Operando::Lista(l)) => l.iter().flat_map(de).collect(),
        _ => BTreeSet::new(),
    }
}

fn opcion(p: &Propiedad, id: &IdOpcion, op: Operador, o: Option<&Operando>) -> bool {
    match op {
        Operador::Es | Operador::AlgunaDe => opciones(o).contains(id),
        Operador::NoEs | Operador::NingunaDe => !opciones(o).contains(id),
        Operador::GrupoEs => {
            let g = match o {
                Some(Operando::Grupo(g)) => Some(*g),
                _ => None,
            };
            opcion_viva(p, id).and_then(|x| x.grupo) == g
        }
        _ => false,
    }
}

fn multi(ids: &BTreeSet<IdOpcion>, op: Operador, o: Option<&Operando>) -> bool {
    let q = opciones(o);
    match op {
        Operador::Contiene | Operador::AlgunaDe | Operador::Es => ids.iter().any(|i| q.contains(i)),
        Operador::NoContiene | Operador::NingunaDe | Operador::NoEs => {
            !ids.iter().any(|i| q.contains(i))
        }
        Operador::TodasDe => q.is_subset(ids),
        _ => false,
    }
}

fn archivos(v: &[RefArchivo], o: Option<&Operando>) -> bool {
    let Some(tipo) = texto_de(o).map(str::to_lowercase) else {
        return !v.is_empty();
    };
    v.iter().any(|r| match r {
        RefArchivo::Enlace(url) => {
            let u = url.to_lowercase();
            u.rsplit_once('.').map_or(u.as_str(), |(_, e)| e) == tipo
        }
        _ => false,
    })
}
