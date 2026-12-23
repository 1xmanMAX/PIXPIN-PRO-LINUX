//! **Lo que Mesa hace por las vistas de PT6** (tabla, tablero…): el
//! registro de pintores, los datos que reciben, los arrastres con el raton,
//! el boton derecho, la rueda de lado y el zoom, el teclado de la tabla y el
//! editor de una celda. Es `impl Mesa` aparte para no engordar `mesa.rs`.
//!
//! Equivalentes de escritorio de los gestos de Android: arrastrar con el
//! raton (la tarjeta, el borde de una columna, una barra), la rueda con
//! Mayus (o la horizontal) para ir de lado, Ctrl+rueda para el zoom del
//! cronograma, y el boton derecho en vez de la pulsacion larga.

use pindesk_bases::modelo::*;
use pindesk_geom::Punto;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::pintores::{Agarre, Arrastre, DatosDeVista, PedidoDeVista, RegistroDePintores};
use super::textos::{con, t};
use super::{Accion, Aviso, Campo, Coleccion, Menu, Mesa, OpcionDeMenu, Pz, ahora_local};

/// Lo que hay que mover el raton para que un clic pase a arrastre (px).
const UMBRAL_ARRASTRE: f32 = 5.0;
/// Lo que corre la rueda de lado por cada muesca (px a escala 100).
const PASO_DE_LADO: f32 = 64.0;

/// Los pintores de PT6, uno por tipo de vista.
pub(super) fn registro() -> RegistroDePintores {
    let mut r = RegistroDePintores::default();
    r.registrar(Box::new(super::tabla::PintorDeTabla::default()));
    r.registrar(Box::new(super::lista::PintorDeLista::default()));
    r.registrar(Box::new(super::tablero::PintorDeTablero::default()));
    r.registrar(Box::new(super::galeria::PintorDeGaleria));
    r.registrar(Box::new(super::calendario::PintorDeCalendario::default()));
    r.registrar(Box::new(super::cronograma::PintorDeCronograma::default()));
    r.registrar(Box::new(super::grafico::PintorDeGrafico::default()));
    r
}

fn desfase_ms() -> i64 {
    pindesk_sistema::entorno::desfase_local_ms()
}

impl Mesa {
    /// Hace `f` con los datos de la vista de `c` (como se pintan).
    pub(super) fn con_datos<R>(
        &self,
        c: &Coleccion,
        f: impl FnOnce(&DatosDeVista) -> R,
    ) -> Option<R> {
        let est = &c.estado;
        let (base, vista) = (est.base()?, est.vista()?);
        let ahora = ahora_local();
        let valores = est.valores(c.formulas.clone(), desfase_ms())?;
        let datos = DatosDeVista {
            base,
            vista,
            resultado: est.resultado(),
            filas: est.filas(),
            seleccion: est.seleccion(),
            seleccionando: est.seleccionando(),
            solo_lectura: est.solo_lectura(),
            formateador: &est.formateador,
            hoy: ahora.fecha,
            enfocada: c.enfocada.as_ref(),
            scroll_x: c.scroll_x,
            arrastre: c.arrastre.as_ref(),
            celda: c.celda.as_ref(),
            editando: c.editando.as_ref(),
            valores: &valores,
            adjunto: &|uid| self.portada_de(uid),
            archivo: &|r| self.ver_archivo(r),
        };
        Some(f(&datos))
    }

    /// Pinta la vista de la coleccion en `cuerpo` y, encima, el editor de
    /// la celda que se edita.
    pub(super) fn pintar_vista(&self, pz: &Pz, cuerpo: RectF, c: &Coleccion) {
        let e = pz.e;
        self.con_datos(c, |datos| {
            let pintor = self.pintores.de(datos.vista.tipo);
            pz.p.con_recorte(cuerpo, |_| {
                let alto = pintor.pintar(pz, cuerpo, datos, c.scroll + self.desfase.get());
                self.tope.set((alto - cuerpo.alto + 24.0 * e).max(0.0));
            });
            if let Some((f, p)) = &c.editando
                && let Some(r) = pintor.caja_de(f, p)
            {
                let r = RectF {
                    x: r.x.max(cuerpo.x),
                    ancho: r.ancho.max(160.0 * e),
                    alto: r.alto.max(34.0 * e),
                    ..r
                };
                self.campo(
                    pz,
                    r,
                    Campo::Celda,
                    &super::celdas::invitacion(pz, datos.base, p),
                );
            }
        });
    }

    // ─────────────────────────────── Arrastrar ───────────────────────────────

    /// El raton se mueve: si hay un arrastre, sigue al raton.
    pub(super) fn arrastrar(&mut self, l: Punto) {
        let e = self.escala();
        if let Some(a) = self.coleccion.as_mut().and_then(|c| c.arrastre.as_mut()) {
            a.punto = (l.x as f32, l.y as f32);
            if !a.activo
                && (a.dx().abs() > UMBRAL_ARRASTRE * e || a.dy().abs() > UMBRAL_ARRASTRE * e)
            {
                a.activo = true;
            }
        }
    }

    /// Se suelta el boton: un arrastre activo hace lo que diga el pintor.
    pub(super) fn soltar_arrastre(&mut self, l: Punto, textos: &Catalogo) {
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        let Some(mut a) = c.arrastre.take() else {
            return;
        };
        if !a.activo {
            return;
        }
        a.punto = (l.x as f32, l.y as f32);
        if let Agarre::Bloque(id) = &a.agarre {
            self.soltar_bloque(id, a.punto.1, textos);
            return;
        }
        let c = self.coleccion.as_ref().expect("abierta");
        let pedido = self
            .con_datos(c, |datos| {
                self.pintores.de(datos.vista.tipo).soltar(&a, datos)
            })
            .flatten();
        if let Some(p) = pedido {
            self.pedido_de_vista(p, textos);
        }
    }

    fn escala(&self) -> f32 {
        // La escala del ultimo fotograma: la de la zona pintada respecto a
        // la ventana no se guarda; el umbral es pequeno, basta con 1.
        1.0
    }

    // ─────────────────────────────── Boton derecho ───────────────────────────────

    /// El boton derecho: el menu de la zona de debajo (si la hay).
    pub(super) fn pulsar_derecho(&mut self, l: Punto, textos: &Catalogo) {
        self.menu = None;
        self.raton = Some(l);
        let capa_arriba = self.zonas.borrow().iter().map(|z| z.capa).max();
        let pulsada = {
            let zonas = self.zonas.borrow();
            zonas
                .iter()
                .rev()
                .filter(|z| Some(z.capa) == capa_arriba && z.derecho)
                .find(|z| z.r.contiene(l))
                .map(|z| z.accion.clone())
        };
        if let Some(Accion::Vista(p)) = pulsada {
            self.pedido_de_vista(p, textos);
        } else if let Some(Accion::Menu(opciones)) = pulsada
            && !opciones.is_empty()
        {
            self.menu = Some(Menu::en(
                RectF {
                    x: l.x as f32,
                    y: l.y as f32,
                    ancho: 0.0,
                    alto: 0.0,
                },
                opciones,
            ));
        }
    }

    // ─────────────────────────────── Rueda ───────────────────────────────

    /// La rueda sobre la vista: con Mayus va de lado; con Ctrl, el zoom de
    /// la vista que lo tenga. Devuelve si la uso.
    pub(super) fn rueda_de_vista(&mut self, delta: i32, textos: &Catalogo) -> bool {
        let shift = super::tecla_pulsada_ahora(0x10);
        let ctrl = super::tecla_pulsada_ahora(0x11);
        self.rueda_con(delta, shift, ctrl, textos)
    }

    /// La rueda horizontal (o con Mayus): de lado.
    pub(super) fn rueda_con(
        &mut self,
        delta: i32,
        de_lado: bool,
        ctrl: bool,
        textos: &Catalogo,
    ) -> bool {
        let Some(c) = self.coleccion.as_ref() else {
            return false;
        };
        if c.hoja.is_some() {
            return false;
        }
        let Some(tipo) = c.estado.vista().map(|v| v.tipo) else {
            return false;
        };
        if ctrl {
            let p = self
                .con_datos(c, |datos| self.pintores.de(tipo).zoom(delta, datos))
                .flatten();
            return match p {
                Some(p) => {
                    self.pedido_de_vista(p, textos);
                    true
                }
                None => false,
            };
        }
        if !de_lado {
            return false;
        }
        let tope = self.pintores.de(tipo).tope_x();
        if tope <= 0.0 {
            return false;
        }
        let paso = delta as f32 / 120.0 * PASO_DE_LADO;
        if let Some(c) = self.coleccion.as_mut() {
            c.scroll_x = (c.scroll_x - paso).clamp(0.0, tope);
        }
        true
    }

    // ─────────────────────────────── Teclado ───────────────────────────────

    /// Una tecla con la vista delante (sin campo, hoja ni menu): la tabla
    /// se mueve por celdas. Devuelve si la uso.
    pub(super) fn tecla_de_vista(
        &mut self,
        vk: u32,
        shift: bool,
        ctrl: bool,
        textos: &Catalogo,
    ) -> bool {
        if self.foco_campo.is_some() || self.menu.is_some() {
            return false;
        }
        let Some(c) = self.coleccion.as_ref().filter(|c| c.documento.is_none()) else {
            return false;
        };
        if c.hoja.is_some() {
            return false;
        }
        let Some(tipo) = c.estado.vista().map(|v| v.tipo) else {
            return false;
        };
        let pedidos = self
            .con_datos(c, |datos| {
                self.pintores.de(tipo).tecla(vk, shift, ctrl, datos)
            })
            .flatten();
        match pedidos {
            Some(l) => {
                for p in l {
                    self.pedido_de_vista(p, textos);
                }
                true
            }
            None => false,
        }
    }

    // ─────────────────────────────── Pedidos de PT6 ───────────────────────────────

    pub(super) fn pedido_nuevo(&mut self, p: PedidoDeVista, textos: &Catalogo) {
        let raton = self.raton;
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        match p {
            PedidoDeVista::Abrir(f) => self.abrir_fila(&f, textos),
            PedidoDeVista::Agarrar(agarre, y_ademas) => {
                if c.estado.solo_lectura() && !matches!(agarre, Agarre::BordeColumna(..)) {
                    if let Some(p) = *y_ademas {
                        self.pedido_de_vista(p, textos);
                    }
                    return;
                }
                let punto = raton.map_or((0.0, 0.0), |l| (l.x as f32, l.y as f32));
                c.arrastre = Some(Arrastre {
                    agarre,
                    desde: punto,
                    punto,
                    activo: false,
                });
                if let Some(p) = *y_ademas {
                    self.pedido_de_vista(p, textos);
                }
            }
            PedidoDeVista::MoverFila {
                fila,
                valores,
                ordenes,
            } => {
                let hecho = c.estado.mover_fila(&fila, &valores, &ordenes);
                self.despues(textos);
                if hecho && valores.is_empty() {
                    self.avisar_de_la_fila_movida(&fila, textos);
                }
            }
            PedidoDeVista::PonerValores(l) => {
                c.estado.poner_valores(&l);
                self.despues(textos);
            }
            PedidoDeVista::CambiarVista(v) => {
                c.estado.cambiar_vista(*v);
                self.despues(textos);
            }
            PedidoDeVista::Celda(f, p) => {
                // Ctrl+clic o en modo seleccion: alterna la fila (D2).
                if c.estado.seleccionando() || super::tecla_pulsada_ahora(0x11) {
                    c.estado.alternar(&f);
                    c.enfocada = Some(f);
                    return;
                }
                let antes = c.celda.clone();
                c.celda = Some((f.clone(), p.clone()));
                c.enfocada = Some(f.clone());
                // El segundo clic en la celda activa: el titulo abre la fila
                // (PT7), las demas se editan en su sitio.
                if antes.as_ref() == Some(&(f.clone(), p.clone())) {
                    let es_titulo = c
                        .estado
                        .base()
                        .and_then(|b| b.propiedad(&p))
                        .is_some_and(|x| x.tipo == TipoProp::Titulo);
                    let es_boton = c
                        .estado
                        .base()
                        .and_then(|b| b.propiedad(&p))
                        .is_some_and(|x| x.tipo == TipoProp::Boton);
                    if es_boton {
                        // Solo se pulsa en el boton (o con Intro), no en lo
                        // que le sobra a la celda.
                    } else if es_titulo {
                        self.abrir_fila(&f, textos);
                    } else {
                        self.editar_celda(&f, &p, textos);
                    }
                }
            }
            PedidoDeVista::EditarCelda(f, p) => self.editar_celda(&f, &p, textos),
            PedidoDeVista::Pegar(f, p, texto) => {
                let Some(prop) = c.estado.base().and_then(|b| b.propiedad(&p)).cloned() else {
                    return;
                };
                if let Some(v) = c.estado.valor_de_texto(&prop, &texto) {
                    c.estado.poner_valor(&f, &p, v);
                    self.despues(textos);
                }
            }
            PedidoDeVista::DuplicarFila(f) => {
                c.estado.duplicar_fila(&f);
                self.despues(textos);
            }
            PedidoDeVista::BorrarFila(f) => {
                c.estado.borrar_fila(&f);
                self.despues(textos);
            }
            PedidoDeVista::BorrarPropiedad(p) => {
                c.estado.borrar_propiedad(&p);
                self.despues(textos);
            }
            a @ (PedidoDeVista::Adjuntar(..)
            | PedidoDeVista::AbrirArchivo(..)
            | PedidoDeVista::OpcionesDeArchivo(..)
            | PedidoDeVista::QuitarArchivo(..)) => self.pedido_de_archivo(a, textos),
            otro => self.pedido_de_vista(otro, textos),
        }
    }

    /// Una fila recien creada en la tabla: se escribe su nombre ahi mismo.
    pub(super) fn nombrar_en_la_tabla(&mut self, f: Option<IdFila>, textos: &Catalogo) {
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        let (Some(f), Some(p)) = (
            f,
            c.estado
                .base()
                .and_then(|b| b.titulo())
                .map(|p| p.id.clone()),
        ) else {
            return;
        };
        let en_tabla = c.estado.vista().is_some_and(|v| v.tipo == TipoVista::Tabla);
        if !en_tabla || c.documento.is_some() {
            return;
        }
        // La nueva suele ir al final: que se vea.
        let ultima = c.estado.resultado().filas().last() == Some(&f);
        if ultima && self.tope.get() > 0.0 {
            c.scroll = self.tope.get() + 52.0;
        }
        self.editar_celda(&f, &p, textos);
    }

    fn avisar_de_la_fila_movida(&mut self, f: &IdFila, textos: &Catalogo) {
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        let titulo = c
            .estado
            .base()
            .zip(c.estado.filas().fila(f))
            .map(|(b, f)| pindesk_bases::interfaz::enlaces::titulo_de_fila(b, f))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| textos.t("col-fmt-sin-titulo"));
        self.aviso = Some(Aviso {
            texto: con(textos, "col-tabla-fila-movida", &[t(&titulo)]),
            deshacer: true,
            inversa: None,
            desde: std::time::Instant::now(),
        });
    }

    // ─────────────────────────────── Editar una celda ───────────────────────────────

    /// **Editar una celda en su sitio** (los editores de PT6a, a la manera
    /// del escritorio): la casilla cambia sin mas; las opciones y las
    /// relaciones de esta coleccion salen en un menu; el resto, en un campo
    /// de una linea encima de la celda (Intro guarda, Escape cancela).
    pub(super) fn editar_celda(&mut self, f: &IdFila, p: &IdProp, textos: &Catalogo) {
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        let Some(prop) = c.estado.base().and_then(|b| b.propiedad(p)).cloned() else {
            return;
        };
        if prop.tipo == TipoProp::Boton {
            // Tambien en una base de solo lectura: puede solo abrir enlaces.
            self.pulsar_boton(f, p, false, textos);
            return;
        }
        if c.estado.solo_lectura() {
            return;
        }
        let Some(fila) = c.estado.filas().fila(f).cloned() else {
            return;
        };
        let aviso = |m: &mut Mesa, clave: &str| {
            m.aviso = Some(Aviso {
                texto: textos.t(clave),
                deshacer: false,
                inversa: None,
                desde: std::time::Instant::now(),
            });
        };
        if prop.tipo == TipoProp::Id {
            return aviso(self, "col-tabla-id-no-editable");
        }
        // De un calculo que falla, el porque.
        let fallo = c
            .estado
            .valores(c.formulas.clone(), desfase_ms())
            .and_then(|v| match v.calculado(&fila, &prop) {
                pindesk_bases::servicios::Dato::Error(e) => Some(e.mensaje),
                _ => None,
            });
        if let Some(mensaje) = fallo {
            return self.avisar(mensaje);
        }
        if prop.tipo.es_calculado()
            || matches!(prop.config, ConfigProp::Relacion { duenia: false, .. })
        {
            return aviso(self, "col-tabla-se-calcula");
        }
        let actual = fila.valores.get(p).cloned();
        let accion_poner =
            |v: Option<Valor>| Accion::Vista(PedidoDeVista::PonerValor(f.clone(), p.clone(), v));
        let menu: Option<Vec<OpcionDeMenu>> = match prop.tipo {
            TipoProp::Casilla => {
                let v = !matches!(actual, Some(Valor::Casilla(true)));
                c.estado
                    .poner_valor(f, p, v.then_some(Valor::Casilla(true)));
                self.despues(textos);
                return;
            }
            TipoProp::Seleccion | TipoProp::Estado | TipoProp::Multi => {
                let vivas = prop.opciones().map(|o| o.vivas()).unwrap_or_default();
                let mut l: Vec<OpcionDeMenu> = vivas
                    .iter()
                    .map(|o| {
                        let (marcada, v) = match (&actual, prop.tipo) {
                            (Some(Valor::Opciones(s)), TipoProp::Multi) => {
                                let mut s = s.clone();
                                let esta = !s.insert(o.id.clone());
                                if esta {
                                    s.remove(&o.id);
                                }
                                (esta, (!s.is_empty()).then_some(Valor::Opciones(s)))
                            }
                            (_, TipoProp::Multi) => {
                                (false, Some(Valor::Opciones([o.id.clone()].into())))
                            }
                            (Some(Valor::Opcion(id)), _) if *id == o.id => (true, None),
                            _ => (false, Some(Valor::Opcion(o.id.clone()))),
                        };
                        OpcionDeMenu {
                            texto: o.nombre.clone(),
                            marcada,
                            accion: accion_poner(v),
                        }
                    })
                    .collect();
                l.push(OpcionDeMenu {
                    texto: textos.t("col-win-editar-opciones"),
                    marcada: false,
                    accion: Accion::Vista(PedidoDeVista::EditarPropiedad(Some(p.clone()))),
                });
                Some(l)
            }
            TipoProp::Relacion => {
                let varias = matches!(prop.config, ConfigProp::Relacion { varias: true, .. });
                let elegidas = match &actual {
                    Some(Valor::Relacion(s)) => s.clone(),
                    _ => Default::default(),
                };
                // De esta base o de otra; ninguna fila consigo misma.
                let Some(filas) =
                    super::boton::filas_para_elegir(c, &prop, &elegidas, Some(f), textos)
                else {
                    return aviso(self, "col-boton-m-base");
                };
                let l = filas
                    .into_iter()
                    .map(|(id, titulo, esta)| {
                        let mut s = if varias {
                            elegidas.clone()
                        } else {
                            Default::default()
                        };
                        if esta {
                            s.remove(&id);
                        } else {
                            s.insert(id);
                        }
                        OpcionDeMenu {
                            texto: titulo,
                            marcada: esta,
                            accion: accion_poner((!s.is_empty()).then_some(Valor::Relacion(s))),
                        }
                    })
                    .collect();
                Some(l)
            }
            TipoProp::Archivos => {
                let p = PedidoDeVista::Adjuntar(f.clone(), p.clone());
                return self.pedido_de_archivo(p, textos);
            }
            _ => None,
        };
        let tipo = c.estado.vista().map(|v| v.tipo);
        match menu {
            Some(opciones) => {
                let ancla = tipo.and_then(|t| self.pintores.de(t).caja_de(f, p));
                if let Some(ancla) = ancla
                    && !opciones.is_empty()
                {
                    self.menu = Some(Menu::en(ancla, opciones));
                }
            }
            None => {
                let texto = c.estado.texto_para_editar(&prop, actual.as_ref());
                c.editando = Some((f.clone(), p.clone()));
                c.celda = Some((f.clone(), p.clone()));
                let caja = self.caja(&Campo::Celda);
                caja.poner_texto(&texto);
                caja.elegir_todo();
                self.foco_campo = Some(Campo::Celda);
            }
        }
    }

    /// Intro en el editor de una celda (o pulsar fuera): guarda lo escrito
    /// convertido al tipo; si no vale, lo dice y sigue editando.
    pub(super) fn guardar_celda(&mut self, textos: &Catalogo) {
        let texto = self.texto_de(&Campo::Celda);
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        let Some((f, p)) = c.editando.clone() else {
            return;
        };
        let Some(prop) = c.estado.base().and_then(|b| b.propiedad(&p)).cloned() else {
            c.editando = None;
            return;
        };
        match c.estado.valor_de_texto(&prop, &texto) {
            Some(v) => {
                c.editando = None;
                if c.estado.filas().fila(&f).and_then(|x| x.valores.get(&p)) != v.as_ref() {
                    c.estado.poner_valor(&f, &p, v);
                    self.despues(textos);
                }
            }
            None => {
                let clave = match prop.tipo {
                    TipoProp::Numero => "col-tabla-err-numero",
                    TipoProp::Correo => "col-tabla-err-correo",
                    TipoProp::Url => "col-tabla-err-url",
                    TipoProp::Telefono => "col-tabla-err-telefono",
                    _ => "col-tabla-err-generico",
                };
                self.aviso = Some(Aviso {
                    texto: con(textos, clave, &[t(&texto)]),
                    deshacer: false,
                    inversa: None,
                    desde: std::time::Instant::now(),
                });
                self.foco_campo = Some(Campo::Celda);
            }
        }
    }
}
