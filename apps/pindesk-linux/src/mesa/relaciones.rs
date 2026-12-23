//! **Relacion, Rollup y Formula en el editor de propiedad**
//! (`ConfiguracionDeRelaciones.kt`, Android 0.288.1): con que base, que se
//! resume y como, y la formula con lo que dice de ella el compilador. Que se
//! ofrece lo decide `interfaz::editor_de_relaciones`; las otras bases las
//! lee el estado (`interfaz::relacionadas`), nunca al pintar.

use pindesk_bases::interfaz::editor_de_relaciones as ed;
use pindesk_bases::modelo::*;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::boton::nombre_o_sin;
use super::hojas::{AccionDeHoja, BorradorProp, Desplegable, Hoja, Pila, desplegable};
use super::{Accion, Campo, Coleccion, Mesa, OpcionDeMenu, celdas, textos};

/// Lo que se cambia de una relacion o un rollup.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum AccionDeRelacion {
    Destino(IdBase),
    Varias,
    PorRelacion(IdProp),
    /// Nada: las filas relacionadas mismas.
    Propiedad(Option<IdProp>),
    Calculo(FuncionResumen),
}

/// Los menus de la relacion y del rollup.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in super::super) enum MenuDeRelacion {
    Destino,
    PorRelacion,
    Propiedad,
    Calculo,
}

fn nombre_de_funcion(f: FuncionResumen) -> &'static str {
    use FuncionResumen as F;
    match f {
        F::Contar => "col-calc-contar",
        F::ContarValores => "col-calc-contar-valores",
        F::ContarVacias => "col-calc-contar-vacias",
        F::Distintos => "col-calc-distintos",
        F::Suma => "col-calc-suma",
        F::Media => "col-calc-media",
        F::Mediana => "col-calc-mediana",
        F::Min => "col-calc-min",
        F::Max => "col-calc-max",
        F::RangoFechas => "col-calc-rango",
        F::Marcadas => "col-calc-marcadas",
        F::PctMarcadas => "col-calc-pct-marcadas",
        F::PctGrupoHecho => "col-calc-pct-hecho",
        F::Mostrar => "col-rollup-mostrar",
        F::MasReciente => "col-calc-mas-tardia",
    }
}

/// Si aun se puede elegir la base: la guardada no se cambia.
fn sin_guardar(b: &BorradorProp) -> bool {
    b.nueva || b.tipo_antes != TipoProp::Relacion
}

/// La relacion de un rollup y la base a la que apunta, si esta.
fn del_rollup<'a>(
    c: &'a Coleccion,
    b: &'a BorradorProp,
) -> Option<(Option<&'a Propiedad>, Option<&'a Base>)> {
    let ConfigProp::Resumen { relacion, .. } = &b.p.config else {
        return None;
    };
    let base = c.estado.base()?;
    let rel = ed::relaciones(base).into_iter().find(|p| p.id == *relacion);
    let destino = rel.and_then(|r| match &r.config {
        ConfigProp::Relacion { destino, .. } if *destino == base.id => Some(base),
        ConfigProp::Relacion { destino, .. } => {
            c.estado.de_la_edicion().base(destino).map(|b| &**b)
        }
        _ => None,
    });
    Some((rel, destino))
}

impl Mesa {
    /// Lo que dice el compilador de la formula o el rollup que se edita.
    pub(super) fn comprobar_calculo(&mut self) {
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        let Some(Hoja::Propiedad(b)) = c.hoja.as_mut() else {
            return;
        };
        b.fallo = matches!(b.p.tipo, TipoProp::Formula | TipoProp::Resumen)
            .then(|| c.estado.comprobar(&c.formulas, &b.p).err())
            .flatten()
            .map(|e| e.mensaje);
    }

    pub(super) fn formula_escrita(&mut self, texto: &str) {
        if let Some(Hoja::Propiedad(b)) = self.coleccion.as_mut().and_then(|c| c.hoja.as_mut())
            && let ConfigProp::Formula { fuente } = &mut b.p.config
        {
            *fuente = texto.to_string();
            self.comprobar_calculo();
        }
    }

    pub(super) fn hacer_en_relacion(&mut self, a: AccionDeRelacion) {
        use AccionDeRelacion as A;
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        let Some(Hoja::Propiedad(b)) = c.hoja.as_ref() else {
            return;
        };
        let nueva = match a {
            A::Destino(id) if sin_guardar(b) => ed::con_destino(&b.p.config, &id),
            A::Destino(_) => return,
            A::Varias => {
                let mut x = b.p.config.clone();
                if let ConfigProp::Relacion { varias, .. } = &mut x {
                    *varias = !*varias;
                }
                x
            }
            A::PorRelacion(id) => ed::rollup_de(&id),
            A::Propiedad(id) => {
                let destino = del_rollup(c, b).and_then(|x| x.1);
                let p = id.as_ref().and_then(|id| destino?.propiedad(id));
                if id.is_some() && p.is_none() {
                    return;
                }
                ed::con_propiedad(&b.p.config, p)
            }
            A::Calculo(f) => ed::con_funcion(&b.p.config, f),
        };
        if let Some(Hoja::Propiedad(b)) = self.coleccion.as_mut().and_then(|c| c.hoja.as_mut()) {
            b.p.config = nueva;
        }
        self.preparar_editor();
    }

    pub(super) fn opciones_de_relacion(
        &self,
        c: &Coleccion,
        b: &BorradorProp,
        d: MenuDeRelacion,
        tx: &Catalogo,
    ) -> Vec<OpcionDeMenu> {
        let op = |texto: String, marcada: bool, a: AccionDeRelacion| OpcionDeMenu {
            texto,
            marcada,
            accion: Accion::Hoja(Box::new(AccionDeHoja::Relacion(a))),
        };
        let Some(esta) = c.estado.base() else {
            return Vec::new();
        };
        match (d, &b.p.config) {
            (MenuDeRelacion::Destino, ConfigProp::Relacion { destino, .. }) if sin_guardar(b) => {
                std::iter::once(op(
                    tx.t("col-rel-esta-base"),
                    *destino == esta.id,
                    AccionDeRelacion::Destino(esta.id.clone()),
                ))
                .chain(b.otras.nombres.iter().map(|(id, nombre)| {
                    op(
                        nombre_o_sin(tx, nombre),
                        destino == id,
                        AccionDeRelacion::Destino(id.clone()),
                    )
                }))
                .collect()
            }
            (MenuDeRelacion::PorRelacion, ConfigProp::Resumen { relacion, .. }) => {
                ed::relaciones(esta)
                    .into_iter()
                    .map(|p| {
                        op(
                            p.nombre.clone(),
                            p.id == *relacion,
                            AccionDeRelacion::PorRelacion(p.id.clone()),
                        )
                    })
                    .collect()
            }
            (MenuDeRelacion::Propiedad, ConfigProp::Resumen { propiedad, .. }) => {
                let props = del_rollup(c, b)
                    .and_then(|x| x.1)
                    .map(ed::resumibles)
                    .unwrap_or_default();
                std::iter::once(op(
                    tx.t("col-rollup-filas"),
                    propiedad.is_none(),
                    AccionDeRelacion::Propiedad(None),
                ))
                .chain(props.into_iter().map(|p| {
                    op(
                        p.nombre.clone(),
                        propiedad.as_ref() == Some(&p.id),
                        AccionDeRelacion::Propiedad(Some(p.id.clone())),
                    )
                }))
                .collect()
            }
            (
                MenuDeRelacion::Calculo,
                ConfigProp::Resumen {
                    propiedad, funcion, ..
                },
            ) => {
                let destino = del_rollup(c, b).and_then(|x| x.1);
                let p = propiedad.as_ref().and_then(|p| destino?.propiedad(p));
                ed::funciones(p.map(|p| p.tipo))
                    .into_iter()
                    .map(|f| {
                        op(
                            tx.t(nombre_de_funcion(f)),
                            f == *funcion,
                            AccionDeRelacion::Calculo(f),
                        )
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}

/// Un titulo y su desplegable (o el valor a secas, si no se puede cambiar).
fn campo_de_menu(pila: &mut Pila, clave: &str, valor: &str, d: Option<MenuDeRelacion>) {
    let pz = pila.pz;
    let e = pz.e;
    pila.titulo(&pz.tx.t(clave));
    let r = pila.r(36.0);
    let r = RectF {
        x: r.x + 12.0 * e,
        ancho: r.ancho - 24.0 * e,
        ..r
    };
    match d {
        Some(d) => desplegable(pz, r, valor, Desplegable::Relacion(d)),
        None => pz.texto_centrado(
            valor,
            r.x + 10.0 * e,
            r,
            13.0 * e,
            r.ancho - 20.0 * e,
            pz.t.apagado,
        ),
    }
    pila.y += 42.0 * e;
}

/// La configuracion de la relacion, el rollup o la formula que se edita.
pub(super) fn pintar(m: &Mesa, pila: &mut Pila, c: &Coleccion, b: &BorradorProp) {
    let pz = pila.pz;
    let e = pz.e;
    let tx = pz.tx;
    let Some(esta) = c.estado.base() else {
        return;
    };
    match &b.p.config {
        ConfigProp::Relacion {
            destino, varias, ..
        } => {
            let nombre = if *destino == esta.id {
                tx.t("col-rel-esta-base")
            } else {
                let otra = c.estado.de_la_edicion().base(destino);
                otra.map_or_else(|| tx.t("col-boton-m-base"), |x| nombre_o_sin(tx, &x.nombre))
            };
            let menu = sin_guardar(b).then_some(MenuDeRelacion::Destino);
            campo_de_menu(pila, "col-rel-con", &nombre, menu);
            if menu.is_none() {
                pila.nota(&tx.t("col-rel-fija"));
            }
            pila.fila(
                &tx.t("col-varias-filas"),
                None,
                *varias,
                Accion::Hoja(Box::new(AccionDeHoja::Relacion(AccionDeRelacion::Varias))),
            );
        }
        ConfigProp::Resumen {
            propiedad, funcion, ..
        } => {
            let (rel, destino) = del_rollup(c, b).unwrap_or_default();
            let borrada = || tx.t("col-boton-m-borrada");
            campo_de_menu(
                pila,
                textos::tipo_prop(TipoProp::Relacion),
                &rel.map_or_else(borrada, |p| p.nombre.clone()),
                Some(MenuDeRelacion::PorRelacion),
            );
            let nombre = match (propiedad, destino) {
                (None, _) => tx.t("col-rollup-filas"),
                (Some(_), None) => tx.t("col-boton-m-base"),
                (Some(p), Some(d)) => d
                    .propiedad(p)
                    .filter(|p| p.borrada.is_none())
                    .map_or_else(borrada, |p| p.nombre.clone()),
            };
            campo_de_menu(
                pila,
                "col-rollup-propiedad",
                &nombre,
                destino.map(|_| MenuDeRelacion::Propiedad),
            );
            campo_de_menu(
                pila,
                "col-rollup-calculo",
                &tx.t(nombre_de_funcion(*funcion)),
                Some(MenuDeRelacion::Calculo),
            );
        }
        ConfigProp::Formula { .. } => {
            pila.titulo(&tx.t(textos::tipo_prop(TipoProp::Formula)));
            let r = pila.r(36.0);
            m.campo(
                pz,
                RectF {
                    x: r.x + 12.0 * e,
                    ancho: r.ancho - 24.0 * e,
                    ..r
                },
                Campo::Formula,
                "",
            );
            pila.y += 42.0 * e;
        }
        _ => return,
    }
    if let Some(fallo) = &b.fallo {
        let ancho = pila.ancho - 24.0 * e;
        let x = pila.x + 12.0 * e;
        pz.p.texto_ajustado(fallo, x, pila.y, 12.0 * e, ancho, celdas::ROJO);
        pila.y += pz.p.medir_texto_ajustado(fallo, 12.0 * e, ancho).1 + 10.0 * e;
    }
}

#[cfg(test)]
mod pruebas {
    use super::super::pintores::PedidoDeVista;
    use super::*;
    use pindesk_bases::servicios::Dato;
    use pindesk_geom::Punto;

    fn nueva(m: &mut Mesa, tipo: TipoProp, nombre: &str, tx: &Catalogo) {
        let a = Accion::Vista(PedidoDeVista::EditarPropiedad(None));
        m.hacer(a, Punto { x: 0, y: 0 }, None, &[], tx);
        m.caja(&Campo::NombrePropiedad).poner_texto(nombre);
        m.hacer_hoja(AccionDeHoja::TipoDePropiedad(tipo), tx);
    }

    fn guardar(m: &mut Mesa, tx: &Catalogo) -> Propiedad {
        m.hacer_hoja(AccionDeHoja::GuardarPropiedad, tx);
        let b = m.coleccion.as_ref().unwrap().estado.base().unwrap();
        b.vivas().last().copied().unwrap().clone()
    }

    fn borrador(m: &Mesa) -> &BorradorProp {
        match m.coleccion.as_ref().unwrap().hoja.as_ref() {
            Some(Hoja::Propiedad(b)) => b,
            _ => panic!("sin el editor de propiedad"),
        }
    }

    /// Relacion con otra base, su rollup y una formula, todo desde el editor.
    #[test]
    fn se_configuran_y_se_calculan_con_la_otra_base() {
        let tx = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut m = Mesa::default();
        m.elegir(true);
        // «Gastos», con una fila de 12.
        m.crear_coleccion_desde(None, None, &tx);
        nueva(&mut m, TipoProp::Numero, "Importe", &tx);
        let imp = guardar(&mut m, &tx);
        let doce = Valor::Numero(pindesk_bases::decimal::Decimal::de_entero(12));
        let c = m.coleccion.as_mut().unwrap();
        let gastos = c.estado.id.clone();
        let valores = [(imp.id.clone(), doce)].into();
        let factura = c.estado.crear_fila(valores).unwrap();
        // «Obras»: la relacion hacia «Gastos».
        m.crear_coleccion_desde(None, None, &tx);
        nueva(&mut m, TipoProp::Relacion, "Gastos", &tx);
        let a = |a| AccionDeHoja::Relacion(a);
        m.hacer_hoja(a(AccionDeRelacion::Destino(gastos.clone())), &tx);
        let rel = guardar(&mut m, &tx);
        assert!(matches!(&rel.config, ConfigProp::Relacion { destino, .. } if *destino == gastos));
        let c = m.coleccion.as_mut().unwrap();
        let v = [(rel.id.clone(), Valor::Relacion([factura].into()))].into();
        let obra = c.estado.crear_fila(v).unwrap();
        // El rollup: la suma de sus importes.
        nueva(&mut m, TipoProp::Resumen, "Total", &tx);
        let quiero = a(AccionDeRelacion::Propiedad(Some(imp.id.clone())));
        m.hacer_hoja(quiero, &tx);
        let menu = m.opciones_de(&Desplegable::Relacion(MenuDeRelacion::Calculo), &tx);
        let puesta: Vec<&str> = menu
            .iter()
            .filter(|o| o.marcada)
            .map(|o| &*o.texto)
            .collect();
        assert_eq!(puesta, [tx.t("col-calc-suma")]);
        assert_eq!(borrador(&m).fallo, None);
        let total = guardar(&mut m, &tx);
        // La formula: con su error mientras esta mal escrita.
        nueva(&mut m, TipoProp::Formula, "Doble", &tx);
        m.formula_escrita("[Totl] * 2");
        assert!(borrador(&m).fallo.is_some());
        m.formula_escrita("[Total] * 2");
        assert_eq!(borrador(&m).fallo, None);
        let doble = guardar(&mut m, &tx);
        let c = m.coleccion.as_ref().unwrap();
        let celda = |p: &Propiedad| {
            let f = c.estado.filas().fila(&obra).unwrap();
            m.con_datos(c, |d| d.valores.calculado(f, p)).unwrap()
        };
        let n = |x| Dato::Num(pindesk_bases::decimal::Decimal::de_entero(x));
        assert_eq!((celda(&total), celda(&doble)), (n(12), n(24)));
        // Guardada, la relacion ya no cambia de base.
        let editar = Accion::Vista(PedidoDeVista::EditarPropiedad(Some(rel.id.clone())));
        m.hacer(editar, Punto { x: 0, y: 0 }, None, &[], &tx);
        let menu = m.opciones_de(&Desplegable::Relacion(MenuDeRelacion::Destino), &tx);
        assert!(menu.is_empty());
        let esta = m.coleccion.as_ref().unwrap().estado.id.clone();
        m.hacer_hoja(a(AccionDeRelacion::Destino(esta)), &tx);
        assert_eq!(borrador(&m).p.config, rel.config);
    }
}
