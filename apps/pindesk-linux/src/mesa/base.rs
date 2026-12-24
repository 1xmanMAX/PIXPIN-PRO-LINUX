//! **Una base de datos: crearla, su cabecera y su papelera** (Mesa v3,
//! decision 5): `NuevaBaseDeDatos.kt` y `CabeceraDeBase.kt` de Android.
//!
//! - «Nueva base de datos»: el nombre (obligatorio), el icono, una
//!   descripcion y como empezar: en blanco, con una de las cuatro plantillas
//!   o con las de siempre (las de obra, las de estudios y las propias).
//! - La cabecera: el icono, el nombre y la descripcion se cambian al pulsar
//!   cada uno; «⋮» y el boton derecho de la portada, ademas, la duplican o la
//!   mandan a la papelera (se deshace desde el aviso).
//! - La papelera de bases, con «Restaurar».

use pindesk_bases::interfaz::copia;
use pindesk_bases::interfaz::esquemas::{self, ComoEmpezar, ICONOS};
use pindesk_bases::modelo::*;
use pindesk_bases::servicios::{CambioEsquema, Operacion};
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::conectores::{AccionEncima, Confirmacion, Encima};
use super::hojas::Pila;
use super::inbox::{columnas_de, plural};
use super::portada::icono_de_base;
use super::textos::{con, con_n, n, t};
use super::{Accion, Aviso, Campo, Estilo, Mesa, OpcionDeMenu, Pz, con_alfa, mi, plantillas};

/// Las hojas de una base.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum HojaDeBase {
    Nueva {
        como: ComoEmpezar,
        /// El que se eligio; nada: el de como empieza.
        icono: Option<String>,
        eligiendo_icono: bool,
    },
    Papelera,
    Nombre(IdBase),
    Descripcion(IdBase),
    Icono(IdBase),
}

#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum AccionDeBase {
    Abrir(HojaDeBase),
    Como(ComoEmpezar),
    ElegirIcono,
    /// El icono elegido (nada: quitarlo).
    Icono(Option<String>),
    Crear,
    /// Guardar el nombre o la descripcion que se escribe.
    Guardar,
    Duplicar(IdBase),
    /// A la papelera (ya confirmado).
    ALaPapelera(IdBase),
    Restaurar(IdBase),
    /// Una de la papelera, para siempre (ya confirmado).
    ParaSiempre(IdBase),
}

pub(super) fn hacer(a: AccionDeBase) -> Accion {
    Accion::Base(Box::new(a))
}

pub(super) fn nueva_base() -> Accion {
    hacer(AccionDeBase::Abrir(HojaDeBase::Nueva {
        como: ComoEmpezar::EnBlanco,
        icono: None,
        eligiendo_icono: false,
    }))
}

/// «descripcion · 12 filas», o solo una de las dos.
fn linea_de_cabecera(descripcion: Option<&str>, invitacion: Option<&str>, filas: &str) -> String {
    match descripcion.filter(|d| !d.trim().is_empty()).or(invitacion) {
        Some(d) => format!("{d} · {filas}"),
        None => filas.to_string(),
    }
}

impl HojaDeBase {
    pub fn titulo(&self, tx: &Catalogo) -> String {
        tx.t(match self {
            HojaDeBase::Nueva {
                eligiendo_icono: true,
                ..
            }
            | HojaDeBase::Icono(_) => "mesa-b-cambiar-icono",
            HojaDeBase::Nueva { .. } => "mesa-nueva-base",
            HojaDeBase::Papelera => "mesa-b-papelera",
            HojaDeBase::Nombre(_) => "mesa-b-renombrar",
            HojaDeBase::Descripcion(_) => "mesa-b-editar-descripcion",
        })
    }
}

impl Mesa {
    /// Si la persona puede cambiar esa base.
    fn puede_cambiar(&self, id: &IdBase) -> bool {
        !id.es_del_sistema()
            && self
                .repo
                .borrow()
                .base(id)
                .is_some_and(|b| b.permisos.puede_editar(&self.yo))
    }

    pub(super) fn hacer_base(&mut self, a: AccionDeBase, textos: &Catalogo) {
        match a {
            AccionDeBase::Abrir(h) => self.abrir_hoja_de_base(h),
            AccionDeBase::Como(c) => {
                if let Some(Encima::Base(HojaDeBase::Nueva { como, .. })) = self.encima.as_mut() {
                    *como = c;
                }
            }
            AccionDeBase::ElegirIcono => {
                if let Some(Encima::Base(HojaDeBase::Nueva {
                    eligiendo_icono, ..
                })) = self.encima.as_mut()
                {
                    *eligiendo_icono = !*eligiendo_icono;
                    self.encima_scroll = 0.0;
                }
            }
            AccionDeBase::Icono(i) => match self.encima.as_mut() {
                Some(Encima::Base(HojaDeBase::Nueva {
                    icono,
                    eligiendo_icono,
                    ..
                })) => {
                    *icono = i;
                    *eligiendo_icono = false;
                    self.encima_scroll = 0.0;
                }
                Some(Encima::Base(HojaDeBase::Icono(id))) => {
                    let id = id.clone();
                    self.encima = None;
                    self.cambiar_cabecera(&id, |b| b.icono = i, textos);
                }
                _ => {}
            },
            AccionDeBase::Crear => self.crear_la_base(textos),
            AccionDeBase::Guardar => match self.encima.clone_de_base() {
                Some(HojaDeBase::Nombre(id)) => {
                    let nombre = self.texto_de(&Campo::NombreBase).trim().to_string();
                    if nombre.is_empty() {
                        return;
                    }
                    self.encima = None;
                    self.foco_campo = None;
                    self.cambiar_cabecera(&id, |b| b.nombre = nombre, textos);
                }
                Some(HojaDeBase::Descripcion(id)) => {
                    let d = self.texto_de(&Campo::DescripcionBase);
                    self.encima = None;
                    self.foco_campo = None;
                    self.cambiar_esquema(&id, CambioEsquema::descripcion(d.trim()), textos);
                }
                _ => {}
            },
            AccionDeBase::Duplicar(id) => self.duplicar_base(&id, textos),
            AccionDeBase::ALaPapelera(id) => self.a_la_papelera(&id, textos),
            AccionDeBase::ParaSiempre(id) => self.borrar_para_siempre(&id, textos),
            AccionDeBase::Restaurar(id) => {
                self.cambiar_esquema(&id, CambioEsquema::papelera(None), textos);
                if self.tiradas().is_empty() {
                    self.encima = None;
                }
                self.revisar_enlazados();
            }
        }
    }

    fn abrir_hoja_de_base(&mut self, h: HojaDeBase) {
        let (nombre, descripcion) = match &h {
            HojaDeBase::Nueva { .. } | HojaDeBase::Papelera => Default::default(),
            HojaDeBase::Nombre(id) | HojaDeBase::Descripcion(id) | HojaDeBase::Icono(id) => {
                if !self.puede_cambiar(id) {
                    return;
                }
                self.repo
                    .borrow()
                    .base(id)
                    .map(|b| (b.nombre.clone(), b.descripcion.clone().unwrap_or_default()))
                    .unwrap_or_default()
            }
        };
        self.caja(&Campo::NombreBase).poner_texto(&nombre);
        self.caja(&Campo::DescripcionBase).poner_texto(&descripcion);
        self.foco_campo = match &h {
            HojaDeBase::Nueva { .. } | HojaDeBase::Nombre(_) => Some(Campo::NombreBase),
            HojaDeBase::Descripcion(_) => Some(Campo::DescripcionBase),
            _ => None,
        };
        if matches!(h, HojaDeBase::Nombre(_)) {
            self.caja(&Campo::NombreBase).elegir_todo();
        }
        self.menu = None;
        self.encima = Some(Encima::Base(h));
        self.encima_scroll = 0.0;
    }

    /// Crea la base de la hoja y la abre; sin nombre, no hace nada.
    fn crear_la_base(&mut self, textos: &Catalogo) {
        let nombre = self.texto_de(&Campo::NombreBase).trim().to_string();
        let Some(HojaDeBase::Nueva { como, icono, .. }) = self.encima.clone_de_base() else {
            return;
        };
        if nombre.is_empty() {
            self.foco_campo = Some(Campo::NombreBase);
            return;
        }
        let descripcion = self.texto_de(&Campo::DescripcionBase).trim().to_string();
        let icono = icono.unwrap_or_else(|| como.icono().to_string());
        let p = esquemas::de(como, &nombre, Some(&icono), &|c| textos.t(c));
        let id = {
            let mut r = self.repo.borrow_mut();
            let id = r.crear_base(&nombre, None, Some(&p));
            if !descripcion.is_empty() {
                let _ = r.aplicar(&Operacion::EditarEsquema {
                    base: id.clone(),
                    cambio: CambioEsquema::descripcion(&descripcion),
                });
            }
            let _ = r.tomar_cambios();
            id
        };
        self.encima = None;
        self.foco_campo = None;
        self.abrir_coleccion(&id, textos);
    }

    fn cambiar_cabecera(&mut self, id: &IdBase, f: impl FnOnce(&mut Base), textos: &Catalogo) {
        let Some(mut b) = self.repo.borrow().base(id) else {
            return;
        };
        f(&mut b);
        self.cambiar_esquema(
            id,
            CambioEsquema::Cabecera {
                nombre: b.nombre,
                icono: b.icono,
                dentro_de: b.dentro_de,
                permisos: b.permisos,
            },
            textos,
        );
    }

    /// Cambia la base, por la pila de deshacer de la abierta si es ella.
    fn cambiar_esquema(&mut self, id: &IdBase, cambio: CambioEsquema, textos: &Catalogo) {
        let op = Operacion::EditarEsquema {
            base: id.clone(),
            cambio,
        };
        let aviso = self.aviso.take();
        self.aplicar_en(id, op, String::new(), textos);
        // Lo cambiado se ve: el aviso solo si algo fallo.
        if self.aviso.as_ref().is_some_and(|a| a.texto.is_empty()) {
            self.aviso = aviso;
        }
    }

    /// Una copia con sus vistas y sus filas; los archivos siguen siendo los
    /// mismos, **enlazados** (no se copia ninguno).
    fn duplicar_base(&mut self, id: &IdBase, textos: &Catalogo) {
        let nombre = {
            let r = self.repo.borrow();
            let Some(b) = r.base(id) else {
                return;
            };
            con(textos, "col-vista-copia", &[t(&b.nombre)])
        };
        let hecha = {
            let mut r = self.repo.borrow_mut();
            let c = copia::duplicar(&mut *r, id, &nombre, &mut pindesk_proyecto::codigos::nuevo);
            let _ = r.tomar_cambios();
            c
        };
        let Some(c) = hecha else {
            return;
        };
        self.avisar(aviso_de_copia(textos, &nombre, c.sin_copiar));
    }

    /// La base se va del todo; lo que enlazaba y sigue en un chat o en otra
    /// base se queda (`borrar_base_para_siempre`).
    fn borrar_para_siempre(&mut self, id: &IdBase, textos: &Catalogo) {
        let tirada = self.tiradas().into_iter().find(|b| &b.id == id);
        let Some(b) = tirada.filter(|_| self.puede_cambiar(id)) else {
            return;
        };
        let Some(raiz) = self.raiz.clone() else {
            return;
        };
        let nombre = super::nombre_de(textos, &b);
        // Fuera de la papelera ya; antes de irse deja a otros chats y bases lo
        // que usan de ella, que puede ser mucho: en otro hilo.
        self.borrando.insert(id.clone());
        self.volver_a_la_papelera();
        let (ahora, suya) = (super::reloj_ms(), id.clone());
        let (id, id2, nombre2) = (id.clone(), id.clone(), nombre.clone());
        self.en_fondo(
            move || {
                let hecho = pindesk_almacen::colecciones::borrar_base_para_siempre(
                    &raiz,
                    suya.as_str(),
                    ahora,
                );
                let bien = hecho.unwrap_or_else(|e| {
                    tracing::warn!(?e, "la base no se pudo borrar para siempre");
                    false
                });
                Box::new(move |m: &mut Mesa, tx: &Catalogo| m.borrada(&id, &nombre, bien, tx))
            },
            move |m, tx| m.borrada(&id2, &nombre2, false, tx),
        );
    }

    /// Las bases de la papelera, sin las que se estan borrando del todo.
    pub(super) fn tiradas(&self) -> Vec<pindesk_bases::servicios::ResumenBase> {
        let mut l = self.repo.borrow().bases_en_la_papelera();
        l.retain(|b| !self.borrando.contains(&b.id));
        l
    }

    /// La hoja de la papelera, si queda algo en ella.
    fn volver_a_la_papelera(&mut self) {
        self.encima = (!self.tiradas().is_empty()).then_some(Encima::Base(HojaDeBase::Papelera));
    }

    /// Acabo el borrado de `id`.
    fn borrada(&mut self, id: &IdBase, nombre: &str, bien: bool, textos: &Catalogo) {
        self.borrando.remove(id);
        let clave = match bien {
            true => "mesa-b-borrada-para-siempre",
            false => "mesa-b-no-borrada",
        };
        if let Some(a) = &self.almacen {
            a.soltar_cache();
        }
        self.refrescar();
        super::REFRESCAR.store(true, std::sync::atomic::Ordering::SeqCst);
        // Si la papelera seguia a la vista, se queda con lo que haya.
        if matches!(self.encima, Some(Encima::Base(HojaDeBase::Papelera))) {
            self.volver_a_la_papelera();
        }
        self.avisar(con(textos, clave, &[t(nombre)]));
    }

    fn a_la_papelera(&mut self, id: &IdBase, textos: &Catalogo) {
        if !self.puede_cambiar(id) {
            return;
        }
        let nombre = self
            .repo
            .borrow()
            .base(id)
            .map(|b| b.nombre)
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| textos.t("col-sin-nombre"));
        let op = Operacion::EditarEsquema {
            base: id.clone(),
            cambio: CambioEsquema::papelera(Some(super::reloj_ms())),
        };
        let hecho = self.repo.borrow_mut().aplicar(&op);
        self.atender_cambios();
        let Ok(hecho) = hecho else {
            self.avisar(textos.t("mesa-no-se-pudo-anadir"));
            return;
        };
        if self.coleccion.as_ref().is_some_and(|c| &c.estado.id == id) {
            self.coleccion = None;
            self.pantalla = super::Pantalla::Inicio;
            self.scroll = 0.0;
        }
        self.recientes.retain(|r| r != id);
        self.revisar_enlazados();
        self.aviso = Some(Aviso {
            texto: con(textos, "mesa-b-borrada", &[t(&nombre)]),
            deshacer: true,
            inversa: Some((id.clone(), hecho.inversa)),
            desde: std::time::Instant::now(),
        });
    }

    /// Lo que se puede hacer con una base, desde «⋮» o con el boton derecho.
    pub(super) fn menu_de_base(&self, tx: &Catalogo, id: &IdBase) -> Vec<OpcionDeMenu> {
        if id.es_del_sistema() {
            return Vec::new();
        }
        let editable = self.puede_cambiar(id);
        let mut l = Vec::new();
        let mut poner = |clave: &str, accion: Accion| {
            l.push(OpcionDeMenu {
                texto: tx.t(clave),
                marcada: false,
                accion,
            })
        };
        if editable {
            for (clave, h) in [
                ("mesa-b-renombrar", HojaDeBase::Nombre(id.clone())),
                ("mesa-b-cambiar-icono", HojaDeBase::Icono(id.clone())),
                (
                    "mesa-b-editar-descripcion",
                    HojaDeBase::Descripcion(id.clone()),
                ),
            ] {
                poner(clave, hacer(AccionDeBase::Abrir(h)));
            }
        }
        poner("mesa-b-duplicar", hacer(AccionDeBase::Duplicar(id.clone())));
        if editable {
            let nombre = self
                .repo
                .borrow()
                .base(id)
                .map(|b| b.nombre)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| tx.t("col-sin-nombre"));
            poner(
                "mesa-b-borrar",
                Accion::Encima(Box::new(AccionEncima::Preguntar(Box::new(Confirmacion {
                    titulo: con(tx, "mesa-b-borrar-titulo", &[t(&nombre)]),
                    texto: tx.t("mesa-b-borrar-texto"),
                    boton: tx.t("mesa-b-a-la-papelera"),
                    accion: hacer(AccionDeBase::ALaPapelera(id.clone())),
                })))),
            );
        }
        l
    }

    // ─────────────────────────────── Pintar ───────────────────────────────

    /// La cabecera de la base abierta; devuelve donde acaba.
    pub(super) fn pintar_cabecera_de_base(&self, pz: &Pz, r: RectF, base: &Base) -> f32 {
        let e = pz.e;
        let y = r.y + 10.0 * e;
        let volver = RectF {
            x: r.x + 8.0 * e,
            y: y + 8.0 * e,
            ancho: 36.0 * e,
            alto: 36.0 * e,
        };
        pz.boton_icono(volver, &mi::ARROW_BACK, Accion::Volver, true);
        let editable = self.puede_cambiar(&base.id);
        let ic = RectF {
            x: volver.x + volver.ancho + 6.0 * e,
            y,
            ancho: 52.0 * e,
            alto: 52.0 * e,
        };
        icono_de_base(pz, ic, base.icono.as_deref());
        let poner = |r: RectF, h: HojaDeBase| {
            if editable {
                if pz.sobre(r) {
                    pz.p.trazar_redondeado(r, 8.0 * e, 1.0, pz.t.separador);
                }
                let a = hacer(AccionDeBase::Abrir(h));
                if r == ic {
                    pz.zona_llamada(r, "mesa-b-cambiar-icono", a);
                } else {
                    pz.zona(r, a);
                }
            }
        };
        poner(ic, HojaDeBase::Icono(base.id.clone()));
        let x = ic.x + ic.ancho + 12.0 * e;
        let ancho = (r.x + r.ancho - x - 16.0 * e).max(0.0);
        let nombre = if base.nombre.trim().is_empty() {
            pz.tx.t("col-sin-nombre")
        } else {
            base.nombre.clone()
        };
        let w = pz.p.medir_texto(&nombre, 20.0 * e).0.min(ancho);
        pz.p.texto_linea(&nombre, x, y + 2.0 * e, 20.0 * e, ancho, pz.t.texto);
        poner(
            RectF {
                x: x - 5.0 * e,
                y,
                ancho: w + 10.0 * e,
                alto: 28.0 * e,
            },
            HojaDeBase::Nombre(base.id.clone()),
        );
        let recuento = self.coleccion.as_ref().map_or_else(String::new, |c| {
            let res = c.estado.resultado();
            if res.coinciden == res.total {
                con(pz.tx, "col-n-filas", &[n(res.total)])
            } else {
                con(pz.tx, "col-recuento", &[n(res.coinciden), n(res.total)])
            }
        });
        let invitacion = editable.then(|| pz.tx.t("mesa-b-anadir-descripcion"));
        let linea = linea_de_cabecera(
            base.descripcion.as_deref(),
            invitacion.as_deref(),
            &recuento,
        );
        let w = pz.p.medir_texto(&linea, 12.0 * e).0.min(ancho);
        pz.p.texto_linea(&linea, x, y + 31.0 * e, 12.0 * e, ancho, pz.t.apagado);
        poner(
            RectF {
                x: x - 5.0 * e,
                y: y + 28.0 * e,
                ancho: w + 10.0 * e,
                alto: 22.0 * e,
            },
            HojaDeBase::Descripcion(base.id.clone()),
        );
        y + 60.0 * e
    }

    pub(super) fn pintar_hoja_de_base(&self, pila: &mut Pila, h: &HojaDeBase) {
        let pz = pila.pz;
        let tx = pz.tx;
        match h {
            HojaDeBase::Nueva {
                eligiendo_icono: true,
                como,
                icono,
            } => {
                let puesto = icono.as_deref().unwrap_or(como.icono());
                pintar_iconos(pila, Some(puesto));
            }
            HojaDeBase::Nueva { como, icono, .. } => self.pintar_nueva_base(pila, *como, icono),
            HojaDeBase::Icono(id) => {
                let puesto = self.repo.borrow().base(id).and_then(|b| b.icono);
                pintar_iconos(pila, puesto.as_deref());
                if puesto.is_some() {
                    pila.fila(
                        &tx.t("mesa-win-quitar-icono"),
                        None,
                        false,
                        hacer(AccionDeBase::Icono(None)),
                    );
                }
            }
            HojaDeBase::Nombre(_) => {
                self.campo_de_hoja(pila, Campo::NombreBase, &tx.t("col-prop-nombre"));
                let vacio = self.texto_de(&Campo::NombreBase).trim().is_empty();
                boton_de_hoja(
                    pila,
                    &tx.t("col-win-guardar"),
                    AccionDeBase::Guardar,
                    !vacio,
                );
            }
            HojaDeBase::Descripcion(_) => {
                self.campo_de_hoja(pila, Campo::DescripcionBase, &tx.t("mesa-b-descripcion"));
                boton_de_hoja(pila, &tx.t("col-win-guardar"), AccionDeBase::Guardar, true);
            }
            HojaDeBase::Papelera => self.pintar_papelera(pila),
        }
    }

    fn campo_de_hoja(&self, pila: &mut Pila, campo: Campo, invitacion: &str) {
        let e = pila.pz.e;
        let r = pila.r(38.0);
        self.campo(
            pila.pz,
            RectF {
                x: r.x + 12.0 * e,
                ancho: r.ancho - 24.0 * e,
                ..r
            },
            campo,
            invitacion,
        );
        pila.y += r.alto + 10.0 * e;
    }

    fn pintar_nueva_base(&self, pila: &mut Pila, como: ComoEmpezar, icono: &Option<String>) {
        let pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        // El icono y, a su lado, el nombre.
        let ic = RectF {
            x: pila.x + 12.0 * e,
            y: pila.y,
            ancho: 46.0 * e,
            alto: 46.0 * e,
        };
        icono_de_base(pz, ic, Some(icono.as_deref().unwrap_or(como.icono())));
        if pz.sobre(ic) {
            pz.p.trazar_redondeado(ic, 12.0 * e, 1.5 * e, pz.t.enviar);
        }
        pz.zona(ic, hacer(AccionDeBase::ElegirIcono));
        let r = pila.r(38.0);
        self.campo(
            pz,
            RectF {
                x: ic.x + ic.ancho + 10.0 * e,
                y: r.y + 4.0 * e,
                ancho: (r.ancho - ic.ancho - 34.0 * e).max(0.0),
                alto: r.alto,
            },
            Campo::NombreBase,
            &tx.t("col-prop-nombre"),
        );
        pila.y += 56.0 * e;
        self.campo_de_hoja(
            pila,
            Campo::DescripcionBase,
            &tx.t("mesa-b-descripcion-opcional"),
        );
        pila.titulo(&tx.t("mesa-b-como-empezar"));
        let (nombre, trae) = ComoEmpezar::EnBlanco.claves();
        let r = pila.r(64.0);
        self.pintar_como(
            pz,
            r,
            ComoEmpezar::EnBlanco,
            como,
            &tx.t(nombre),
            &tx.t(trae),
        );
        pila.y += r.alto + 6.0 * e;
        pila.titulo(&tx.t("mesa-b-con-plantilla"));
        let mitad = (pila.ancho - 8.0 * e) / 2.0;
        for (k, c) in ComoEmpezar::PLANTILLAS.into_iter().enumerate() {
            let (nombre, trae) = c.claves();
            let r = RectF {
                x: pila.x + (k % 2) as f32 * (mitad + 8.0 * e),
                y: pila.y + (k / 2) as f32 * 72.0 * e,
                ancho: mitad,
                alto: 64.0 * e,
            };
            self.pintar_como(pz, r, c, como, &tx.t(nombre), &tx.t(trae));
        }
        pila.y += 146.0 * e;
        pila.fila(
            &tx.t("mesa-b-mas-plantillas"),
            None,
            false,
            Accion::Plantilla(plantillas::AccionDePlantilla::NuevaColeccion),
        );
        let tiradas = self.tiradas().len();
        if tiradas > 0 {
            pila.fila(
                &plural(tx, "mesa-b-papelera-n", tiradas),
                None,
                false,
                hacer(AccionDeBase::Abrir(HojaDeBase::Papelera)),
            );
        }
        pila.y += 6.0 * e;
        let vacio = self.texto_de(&Campo::NombreBase).trim().is_empty();
        boton_de_hoja(
            pila,
            &tx.t("mesa-b-crear-base"),
            AccionDeBase::Crear,
            !vacio,
        );
    }

    /// Una forma de empezar: su icono, su nombre y lo que trae.
    fn pintar_como(
        &self,
        pz: &Pz,
        r: RectF,
        c: ComoEmpezar,
        puesta: ComoEmpezar,
        nombre: &str,
        trae: &str,
    ) {
        let e = pz.e;
        let si = c == puesta;
        pz.p.rellenar_redondeado(
            r,
            12.0 * e,
            if si {
                con_alfa(pz.t.enviar, 0.14)
            } else if pz.sobre(r) {
                pz.t.fila_sobre
            } else {
                pz.t.buscador
            },
        );
        if si {
            pz.p.trazar_redondeado(r, 12.0 * e, 1.5 * e, pz.t.enviar);
        }
        pz.p.texto(
            c.icono(),
            r.x + 12.0 * e,
            r.y + 12.0 * e,
            20.0 * e,
            pz.t.texto,
        );
        let x = r.x + 46.0 * e;
        let w = (r.ancho - 56.0 * e).max(0.0);
        pz.p.texto_linea(nombre, x, r.y + 8.0 * e, 14.0 * e, w, pz.t.texto);
        pz.p.con_recorte(r, |p| {
            p.texto_ajustado(trae, x, r.y + 28.0 * e, 11.0 * e, w, pz.t.apagado)
        });
        pz.zona(r, hacer(AccionDeBase::Como(c)));
    }

    fn pintar_papelera(&self, pila: &mut Pila) {
        let pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        for b in self.tiradas() {
            let r = pila.r(56.0);
            let ic = RectF {
                x: r.x + 12.0 * e,
                y: r.y + 9.0 * e,
                ancho: 38.0 * e,
                alto: 38.0 * e,
            };
            icono_de_base(pz, ic, b.icono.as_deref());
            let texto = tx.t("mesa-b-restaurar");
            let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 28.0 * e;
            let boton = RectF {
                x: r.x + r.ancho - w - 12.0 * e,
                y: r.y + 11.0 * e,
                ancho: w,
                alto: 34.0 * e,
            };
            pz.boton(
                boton,
                None,
                &texto,
                hacer(AccionDeBase::Restaurar(b.id.clone())),
                Estilo::Normal,
            );
            let nombre = super::nombre_de(tx, &b);
            let texto = tx.t("borr-para-siempre");
            let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 28.0 * e;
            let boton = RectF {
                x: boton.x - w - 8.0 * e,
                ancho: w,
                ..boton
            };
            pz.boton(
                boton,
                None,
                &texto,
                Accion::Encima(Box::new(AccionEncima::Preguntar(Box::new(Confirmacion {
                    titulo: con(tx, "mesa-b-para-siempre-titulo", &[t(&nombre)]),
                    texto: tx.t("mesa-b-para-siempre-texto"),
                    boton: texto.clone(),
                    accion: hacer(AccionDeBase::ParaSiempre(b.id.clone())),
                })))),
                Estilo::Normal,
            );
            let x = ic.x + ic.ancho + 12.0 * e;
            let w = (boton.x - x - 8.0 * e).max(0.0);
            pz.p.texto_linea(&nombre, x, r.y + 9.0 * e, 14.0 * e, w, pz.t.texto);
            pz.p.texto_linea(
                &con(tx, "col-n-filas", &[n(b.filas)]),
                x,
                r.y + 31.0 * e,
                12.0 * e,
                w,
                pz.t.apagado,
            );
            pila.y += r.alto + 2.0 * e;
        }
    }
}

/// El boton de abajo de una hoja; apagado no hace nada.
fn boton_de_hoja(pila: &mut Pila, texto: &str, a: AccionDeBase, activo: bool) {
    let pz = pila.pz;
    let e = pz.e;
    let r = pila.r(38.0);
    let w = pz.p.medir_texto(texto, 13.0 * e).0 + 48.0 * e;
    pz.boton(
        RectF {
            x: r.x + r.ancho - w - 12.0 * e,
            ancho: w,
            ..r
        },
        Some(&mi::CHECK),
        texto,
        if activo { hacer(a) } else { Accion::Nada },
        if activo {
            Estilo::Primario
        } else {
            Estilo::Normal
        },
    );
    pila.y += r.alto + 10.0 * e;
}

fn pintar_iconos(pila: &mut Pila, puesto: Option<&str>) {
    let pz = pila.pz;
    let e = pz.e;
    let lado = 46.0 * e;
    let hueco = 8.0 * e;
    let ancho = pila.ancho - 24.0 * e;
    let columnas = columnas_de(ancho, lado, hueco);
    for (k, i) in ICONOS.into_iter().enumerate() {
        let r = RectF {
            x: pila.x + 12.0 * e + (k % columnas) as f32 * (lado + hueco),
            y: pila.y + (k / columnas) as f32 * (lado + hueco),
            ancho: lado,
            alto: lado,
        };
        icono_de_base(pz, r, Some(i));
        if puesto == Some(i) || pz.sobre(r) {
            pz.p.trazar_redondeado(r, 12.0 * e, 1.5 * e, pz.t.enviar);
        }
        pz.zona(r, hacer(AccionDeBase::Icono(Some(i.to_string()))));
    }
    pila.y += ICONOS.len().div_ceil(columnas) as f32 * (lado + hueco) + 6.0 * e;
}

/// La hoja de base que este abierta, copiada (para cerrarla al guardar).
trait DeBase {
    fn clone_de_base(&self) -> Option<HojaDeBase>;
}

impl DeBase for Option<Encima> {
    fn clone_de_base(&self) -> Option<HojaDeBase> {
        match self {
            Some(Encima::Base(h)) => Some(h.clone()),
            _ => None,
        }
    }
}

/// Lo que se dice al duplicar una base: la copia y, si algo ya no valia y no
/// se copio, cuanto.
fn aviso_de_copia(tx: &Catalogo, nombre: &str, sin_copiar: usize) -> String {
    let hecha = con(tx, "mesa-b-duplicada", &[t(nombre)]);
    if sin_copiar == 0 {
        return hecha;
    }
    format!(
        "{hecha} · {}",
        con_n(tx, "mesa-b-duplicada-sin", sin_copiar)
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_geom::Punto;

    fn textos() -> Catalogo {
        Catalogo::nuevo(pindesk_store::Idioma::Espanol)
    }

    fn crear(m: &mut Mesa, nombre: &str, tx: &Catalogo) -> IdBase {
        m.hacer(nueva_base(), Punto { x: 0, y: 0 }, None, &[], tx);
        // Sin nombre no se crea.
        m.hacer_base(AccionDeBase::Crear, tx);
        assert!(m.coleccion.is_none());
        m.caja(&Campo::NombreBase).poner_texto(nombre);
        m.caja(&Campo::DescripcionBase).poner_texto("Los de 2026");
        m.hacer_base(AccionDeBase::Como(ComoEmpezar::Recibos), tx);
        m.hacer_base(AccionDeBase::Crear, tx);
        m.coleccion.as_ref().expect("abierta").estado.id.clone()
    }

    #[test]
    fn la_base_nueva_lleva_lo_que_se_escribio_y_se_duplica() {
        let tx = textos();
        let mut m = Mesa::default();
        let id = crear(&mut m, "Clientes", &tx);
        let b = m.repo.borrow().base(&id).unwrap();
        assert_eq!(b.nombre, "Clientes");
        assert_eq!(b.descripcion.as_deref(), Some("Los de 2026"));
        assert_eq!(b.icono.as_deref(), Some(ComoEmpezar::Recibos.icono()));
        m.hacer_base(AccionDeBase::Duplicar(id.clone()), &tx);
        let otras = m.bases_propias();
        assert_eq!(otras.len(), 2);
        let copia = otras.iter().find(|b| b.id != id).unwrap();
        assert_eq!(copia.descripcion.as_deref(), Some("Los de 2026"));
        assert_eq!(copia.icono, b.icono);
    }

    #[test]
    fn al_duplicar_se_dice_lo_que_no_se_pudo_copiar() {
        let tx = textos();
        let bien = aviso_de_copia(&tx, "Obras", 0);
        assert!(bien.contains("Obras"));
        for n in [1, 3] {
            let mal = aviso_de_copia(&tx, "Obras", n);
            assert!(
                mal.starts_with(&bien) && mal.contains(&n.to_string()),
                "{mal}"
            );
        }
    }

    #[test]
    fn borrar_una_base_la_manda_a_la_papelera_y_se_deshace() {
        let tx = textos();
        let mut m = Mesa::default();
        let id = crear(&mut m, "Clientes", &tx);
        m.hacer_base(AccionDeBase::ALaPapelera(id.clone()), &tx);
        assert!(m.coleccion.is_none());
        assert!(m.bases_propias().is_empty());
        assert_eq!(m.repo.borrow().bases_en_la_papelera().len(), 1);
        m.deshacer_aviso(&tx);
        assert_eq!(m.bases_propias().len(), 1);
        m.hacer_base(AccionDeBase::ALaPapelera(id.clone()), &tx);
        m.hacer_base(AccionDeBase::Restaurar(id), &tx);
        assert_eq!(m.bases_propias().len(), 1);
    }

    #[test]
    fn la_cabecera_dice_la_descripcion_o_invita_a_ponerla() {
        assert_eq!(linea_de_cabecera(Some("De 2026"), None, "3"), "De 2026 · 3");
        assert_eq!(linea_de_cabecera(None, Some("Añadir"), "3"), "Añadir · 3");
        assert_eq!(linea_de_cabecera(Some(" "), None, "3"), "3");
    }
}
