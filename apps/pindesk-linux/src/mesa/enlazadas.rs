//! **El bloque de vista enlazada** (PT8, §10.2; `BloqueDeVistaEnlazada` de
//! Android): dentro del documento de una fila, una vista viva de otra
//! coleccion con su propio filtro. Arriba, la coleccion y la vista, «Ver
//! todas» y «+» (la fila nueva lleva lo que fija el filtro); debajo, lo
//! compacto (filas, columnas del tablero o la agenda). La consulta se cachea
//! unos segundos por bloque.

use std::collections::HashMap;
use std::time::Instant;

use pindesk_bases::consultas::MotorDeConsultasColumnar;
use pindesk_bases::formateador::Formateador;
use pindesk_bases::interfaz::EstadoDeBase;
use pindesk_bases::interfaz::enlazada::{self as enl, Compacto, Enlazada, EstadoEnlazado};
use pindesk_bases::interfaz::fuera::{Fuera, Llego};
use pindesk_bases::interfaz::relacionadas::LecturaDeBase;
use pindesk_bases::modelo::*;
use pindesk_bases::plantillas::fila as pf;
use pindesk_bases::servicios::CambioBloque;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::pintores::{AccionDeBloque, PedidoDeVista};
use super::textos::{con, t};
use super::{Accion, OpcionDeMenu, Pz, mi};

/// La vista prestada de un bloque mientras se edita su filtro.
pub(super) type Prestado = std::rc::Rc<std::cell::RefCell<enl::RepositorioDeVistaPrestada>>;

const ALTO_FILA: f32 = 26.0;

/// Las consultas de los bloques a la vista, con cuando se hicieron.
#[derive(Default)]
pub(super) struct CacheDeEnlazadas {
    de: HashMap<IdBloque, (Instant, EstadoEnlazado)>,
    /// Lo ultimo que se vio de cada uno, mientras se vuelve a consultar.
    antes: HashMap<IdBloque, EstadoEnlazado>,
    /// Las que se estan consultando en otro hilo.
    pendientes: HashMap<IdBloque, Fuera<EstadoEnlazado>>,
    /// Lo leido de cada base: con lo que no cambia siguen valiendo los
    /// resultados ya calculados.
    leidas: HashMap<IdBase, LecturaDeBase>,
}

impl CacheDeEnlazadas {
    /// Lo cambiado se vuelve a consultar en el fotograma siguiente (lo leido
    /// se queda: al releer se compara).
    pub fn olvidar(&mut self) {
        // Lo que estaba en marcha era de antes del cambio: no llega.
        self.pendientes.clear();
        for (b, (_, e)) in self.de.drain() {
            self.antes.insert(b, e);
        }
    }

    pub fn calculando(&self) -> bool {
        !self.pendientes.is_empty()
    }

    /// Lo que ya llego. Devuelve si hubo algo.
    pub fn recoger(&mut self) -> bool {
        let mut hechas = Vec::new();
        self.pendientes.retain(|b, f| match f.mirar() {
            Llego::Aun => true,
            Llego::Listo(e) => {
                hechas.push((b.clone(), Some(e)));
                false
            }
            Llego::Nada => {
                hechas.push((b.clone(), None));
                false
            }
        });
        let algo = !hechas.is_empty();
        for (b, e) in hechas {
            // Si se cayo, lo de antes: se vuelve a probar en unos segundos.
            if let Some(e) = e.or_else(|| self.antes.get(&b).cloned()) {
                self.de.insert(b, (Instant::now(), e));
            }
        }
        algo
    }
}

fn titulo_de(
    l: &Enlazada,
    fmt: &Formateador,
    hoy: &pindesk_bases::fecha::Dia,
    id: &IdFila,
) -> String {
    let Some(f) = l.filas.fila(id) else {
        return String::new();
    };
    match l.base.titulo() {
        Some(p) => fmt.valor(p, f.valores.get(&p.id), hoy, &|_| None),
        None => String::new(),
    }
}

impl super::Mesa {
    fn formateador(&self) -> Formateador {
        pindesk_store::textos_formato::formateador_para(self.idioma)
    }

    /// La consulta de `b` (de la cache si es reciente). Nada mientras la
    /// primera se hace en otro hilo.
    fn enlazada(&self, b: &Bloque) -> Option<EstadoEnlazado> {
        {
            let c = self.enlazadas.borrow();
            if let Some((cuando, e)) = c.de.get(&b.id)
                && cuando.elapsed().as_secs() < 3
            {
                return Some(e.clone());
            }
            if c.pendientes.contains_key(&b.id) {
                let visto = c.de.get(&b.id).map(|x| &x.1).or(c.antes.get(&b.id));
                return visto.cloned();
            }
        }
        let esta_fila = self
            .coleccion
            .as_ref()
            .and_then(|c| c.documento.as_ref())
            .map(|d| d.fila.clone());
        // Sus formulas y rollups, con las bases que miran.
        let (mut ctx, cuantas) = match &b.clase {
            ClaseBloque::VistaEnlazada { base, .. } => {
                let mut cache = self.enlazadas.borrow_mut();
                let antes = cache.leidas.get(base);
                let l = LecturaDeBase::leer(&*self.repo.borrow(), base, antes);
                let r = (l.contexto(super::ahora_local()), l.cuantas_filas());
                cache.leidas.insert(base.clone(), l);
                r
            }
            _ => return Some(EstadoEnlazado::NoDisponible),
        };
        ctx.yo = self.yo.clone();
        ctx.esta_fila = esta_fila;
        let mut motor = MotorDeConsultasColumnar::new(self.formateador());
        if let Some(c) = &self.coleccion {
            motor = motor.con_formulas(c.formulas.clone());
        }
        let Some(p) = enl::preparar(&*self.repo.borrow(), b) else {
            return Some(EstadoEnlazado::NoDisponible);
        };
        let mut cache = self.enlazadas.borrow_mut();
        let e = if cuantas < EstadoDeBase::FILAS_EN_OTRO_HILO {
            p.consultar(&motor, &ctx)
        } else {
            let f = Fuera::lanzar(move |_| Some(p.consultar(&motor, &ctx)));
            // Casi siempre llega enseguida, y no parpadea.
            let pronto = std::time::Duration::from_millis(25);
            match f.as_ref().map(|f| f.esperar(pronto)) {
                Some(Llego::Listo(e)) => e,
                _ => {
                    if let Some(f) = f {
                        cache.pendientes.insert(b.id.clone(), f);
                    }
                    let visto = cache.de.get(&b.id).map(|x| &x.1);
                    return visto.or(cache.antes.get(&b.id)).cloned();
                }
            }
        };
        cache.de.insert(b.id.clone(), (Instant::now(), e.clone()));
        Some(e)
    }

    /// Pinta el bloque; devuelve su alto.
    pub(super) fn pintar_enlazada(
        &self,
        pz: &Pz,
        x: f32,
        y: f32,
        ancho: f32,
        b: &Bloque,
        solo_lectura: bool,
    ) -> f32 {
        let e = pz.e;
        let tx = pz.tx;
        let caja = |alto: f32| RectF { x, y, ancho, alto };
        let l = match self.enlazada(b) {
            Some(EstadoEnlazado::Listo(l)) => l,
            otro => {
                let r = caja(40.0 * e);
                pz.p.trazar_redondeado(r, 8.0 * e, 1.0, pz.t.separador);
                pz.p.texto_linea(
                    &tx.t(match otro {
                        None => "mesa-b-calculando",
                        _ => "col-enl-no-disponible",
                    }),
                    x + 12.0 * e,
                    y + 12.0 * e,
                    13.0 * e,
                    ancho - 24.0 * e,
                    pz.t.apagado,
                );
                return r.alto;
            }
        };
        let fmt = self.formateador();
        // La cabecera: coleccion · vista, «Ver todas» y «+».
        let cab = 34.0 * e;
        pz.p.icono(
            &mi::TABLE_CHART,
            RectF {
                x: x + 10.0 * e,
                y: y + 9.0 * e,
                ancho: 16.0 * e,
                alto: 16.0 * e,
            },
            pz.t.apagado,
        );
        let mut bx = x + ancho - 6.0 * e;
        if !solo_lectura {
            bx -= 28.0 * e;
            pz.boton_icono(
                RectF {
                    x: bx,
                    y: y + 3.0 * e,
                    ancho: 28.0 * e,
                    alto: 28.0 * e,
                },
                &mi::ADD,
                Accion::Vista(PedidoDeVista::Bloque(AccionDeBloque::FilaEnlazada(
                    b.id.clone(),
                ))),
                true,
            );
        }
        let ver = con(
            tx,
            "col-enl-ver-todas",
            &[t(&l.resultado.coinciden.to_string())],
        );
        let wv = pz.p.medir_texto(&ver, 12.0 * e).0 + 16.0 * e;
        bx -= wv + 4.0 * e;
        let rv = RectF {
            x: bx,
            y: y + 5.0 * e,
            ancho: wv,
            alto: 24.0 * e,
        };
        if pz.sobre(rv) {
            pz.p.rellenar_redondeado(rv, 6.0 * e, pz.t.fila_sobre);
        }
        pz.p.texto(&ver, rv.x + 8.0 * e, rv.y + 5.0 * e, 12.0 * e, pz.t.enviar);
        pz.zona(
            rv,
            Accion::VerTodas(
                l.base.id.clone(),
                Box::new(Vista {
                    filtro: l.filtro.clone(),
                    ..l.vista.clone()
                }),
            ),
        );
        let nombre = format!(
            "{} · {}",
            if l.base.nombre.trim().is_empty() {
                tx.t("col-sin-nombre")
            } else {
                l.base.nombre.clone()
            },
            l.vista.nombre
        );
        pz.p.texto_linea(
            &nombre,
            x + 32.0 * e,
            y + 9.0 * e,
            13.0 * e,
            (bx - x - 40.0 * e).max(0.0),
            pz.t.texto,
        );
        let mut yy = y + cab;
        let hoy = super::ahora_local().fecha;
        let fila = |yy: &mut f32, id: &IdFila| {
            let r = RectF {
                x: x + 4.0 * e,
                y: *yy,
                ancho: ancho - 8.0 * e,
                alto: ALTO_FILA * e,
            };
            if pz.sobre(r) {
                pz.p.rellenar_redondeado(r, 6.0 * e, pz.t.fila_sobre);
            }
            let titulo = titulo_de(&l, &fmt, &hoy, id);
            let titulo = if titulo.trim().is_empty() {
                tx.t("col-fmt-sin-titulo")
            } else {
                titulo
            };
            pz.p.texto_linea(
                &titulo,
                r.x + 24.0 * e,
                r.y + 5.0 * e,
                13.0 * e,
                r.ancho - 32.0 * e,
                pz.t.texto,
            );
            pz.p.circulo((r.x + 12.0 * e, r.y + r.alto / 2.0), 2.5 * e, pz.t.apagado);
            pz.zona(
                r,
                Accion::AbrirEnlazada(l.base.id.clone(), Some(id.clone())),
            );
            *yy += r.alto;
        };
        let subtitulo = |yy: &mut f32, texto: &str| {
            pz.p.texto_linea(
                texto,
                x + 12.0 * e,
                *yy + 4.0 * e,
                11.5 * e,
                ancho - 24.0 * e,
                pz.t.apagado,
            );
            *yy += 20.0 * e;
        };
        let vacia = match &l.compacto {
            Compacto::Filas(f) => {
                for id in f {
                    fila(&mut yy, id);
                }
                f.is_empty()
            }
            Compacto::Columnas(cols) => {
                for (etiqueta, ids, total) in cols {
                    if !etiqueta.is_empty() {
                        subtitulo(&mut yy, &format!("{etiqueta} · {total}"));
                    }
                    for id in ids {
                        fila(&mut yy, id);
                    }
                }
                cols.iter().all(|c| c.1.is_empty())
            }
            Compacto::Agenda(dias) => {
                for (d, ids) in dias {
                    let texto = if *d == hoy {
                        tx.t("col-enl-hoy")
                    } else if *d == hoy.mas_dias(1) {
                        tx.t("col-enl-manana")
                    } else {
                        fmt.dia(d, FormatoFecha::Larga, &hoy)
                    };
                    subtitulo(&mut yy, &texto);
                    for id in ids {
                        fila(&mut yy, id);
                    }
                }
                dias.is_empty()
            }
        };
        if vacia {
            subtitulo(&mut yy, &tx.t("col-enl-vacia"));
        }
        yy += 6.0 * e;
        let r = caja(yy - y);
        pz.p.trazar_redondeado(r, 8.0 * e, 1.0, pz.t.separador);
        r.alto
    }

    /// El menu del bloque: la vista, la altura y quitarlo.
    pub(super) fn menu_de_enlazada(&self, tx: &Catalogo, b: &Bloque) -> Vec<OpcionDeMenu> {
        let ClaseBloque::VistaEnlazada {
            base,
            vista,
            alto: a,
            ..
        } = &b.clase
        else {
            return Vec::new();
        };
        let mut l = Vec::new();
        if let Some(esq) = self.repo.borrow().base(base) {
            for v in esq.vistas_vivas() {
                l.push(OpcionDeMenu {
                    texto: format!("{} → {}", tx.t("col-enl-cambiar-vista"), v.nombre),
                    marcada: vista.as_ref() == Some(&v.id),
                    accion: Accion::Vista(PedidoDeVista::Bloque(AccionDeBloque::VistaEnlazada(
                        b.id.clone(),
                        v.id.clone(),
                    ))),
                });
            }
        }
        for x in enl::ALTOS {
            l.push(OpcionDeMenu {
                texto: format!("{} → {x}", tx.t("col-enl-altura")),
                marcada: enl::alto(*a) == x as usize,
                accion: Accion::Vista(PedidoDeVista::Bloque(AccionDeBloque::AltoEnlazada(
                    b.id.clone(),
                    x,
                ))),
            });
        }
        l.push(OpcionDeMenu {
            texto: tx.t("col-enl-editar-filtro"),
            marcada: false,
            accion: Accion::Vista(PedidoDeVista::Bloque(AccionDeBloque::FiltroEnlazada(
                b.id.clone(),
            ))),
        });
        l.push(OpcionDeMenu {
            texto: tx.t("col-enl-quitar"),
            marcada: false,
            accion: Accion::Vista(PedidoDeVista::Bloque(AccionDeBloque::Quitar(b.id.clone()))),
        });
        l
    }

    /// «Vista de otra coleccion»: el menu con las colecciones.
    pub(super) fn menu_de_insertar_enlazada(
        &self,
        tx: &Catalogo,
        tras: &IdBloque,
    ) -> Option<OpcionDeMenu> {
        let actual = self.coleccion.as_ref()?.estado.id.clone();
        let mut opciones: Vec<OpcionDeMenu> = self
            .repo
            .borrow()
            .bases()
            .into_iter()
            .filter(|r| r.id != actual)
            .map(|r| OpcionDeMenu {
                texto: if r.nombre.trim().is_empty() {
                    tx.t("col-sin-nombre")
                } else {
                    r.nombre.clone()
                },
                marcada: false,
                accion: Accion::Vista(PedidoDeVista::Bloque(AccionDeBloque::NuevaEnlazada(
                    Some(tras.clone()),
                    r.id.clone(),
                ))),
            })
            .collect();
        if opciones.is_empty() {
            opciones.push(OpcionDeMenu {
                texto: tx.t("col-enl-sin-colecciones"),
                marcada: false,
                accion: Accion::Nada,
            });
        }
        Some(OpcionDeMenu {
            texto: tx.t("col-enl-insertar"),
            marcada: false,
            accion: Accion::Menu(opciones),
        })
    }

    /// Lo que cambia un bloque de vista enlazada (o crea su fila nueva).
    /// Devuelve los cambios del cuerpo que haya.
    /// «Editar el filtro»: la coleccion de origen con la vista del bloque
    /// prestada, con solo su filtro extra, y la hoja de filtros abierta. Al
    /// volver, lo puesto queda en el bloque (`guardar_filtro_enlazado`).
    pub(super) fn filtrar_enlazada(
        &mut self,
        id: &IdBloque,
        cuerpo_: &[Bloque],
        textos: &Catalogo,
    ) {
        let Some(b) = cuerpo_.iter().find(|b| b.id == *id) else {
            return;
        };
        let ClaseBloque::VistaEnlazada {
            base,
            vista,
            propia,
            filtro_extra,
            ..
        } = &b.clase
        else {
            return;
        };
        let Some(esq) = self.repo.borrow().base(base) else {
            self.avisar(textos.t("col-enl-no-disponible"));
            return;
        };
        let Some(v) = enl::vista_de(&esq, vista.as_ref(), propia.as_deref()) else {
            return;
        };
        let extra = filtro_extra.clone().map(|f| match f {
            g @ Filtro::Grupo { .. } => g,
            otro => Filtro::Grupo {
                todas: true,
                hijos: vec![otro],
            },
        });
        let vuelta = self.de_donde();
        let prestado: Prestado = std::rc::Rc::new(std::cell::RefCell::new(
            enl::RepositorioDeVistaPrestada::new(
                self.repo.clone(),
                base.clone(),
                Vista { filtro: extra, ..v },
            ),
        ));
        let repo: pindesk_bases::interfaz::RepoCompartido = prestado.clone();
        self.abrir_coleccion_con(base, repo, textos);
        if let Some(c) = self.coleccion.as_mut() {
            c.vuelta = vuelta;
            c.prestada = true;
            c.filtro_de = Some((id.clone(), prestado));
        }
        self.hacer_hoja(super::hojas::AccionDeHoja::AbrirFiltros, textos);
    }

    /// Lo puesto en la vista prestada, como filtro extra del bloque `id` de
    /// la fila `fila` (ya abierta otra vez).
    pub(super) fn guardar_filtro_enlazado(
        &mut self,
        fila: &IdFila,
        id: &IdBloque,
        prestado: &Prestado,
        textos: &Catalogo,
    ) {
        let filtro = prestado
            .borrow()
            .vista
            .filtro
            .clone()
            .filter(|f| !matches!(f, Filtro::Grupo { hijos, .. } if hijos.is_empty()));
        let Some(mut b) = self
            .coleccion
            .as_ref()
            .and_then(|c| c.estado.filas().fila(fila).cloned())
            .and_then(|f| f.cuerpo.into_iter().find(|b| b.id == *id))
        else {
            return;
        };
        let ClaseBloque::VistaEnlazada { filtro_extra, .. } = &mut b.clase else {
            return;
        };
        if *filtro_extra == filtro {
            return;
        }
        *filtro_extra = filtro;
        self.enlazadas.borrow_mut().olvidar();
        self.editar_bloques(fila, vec![CambioBloque::Poner(b)], textos);
    }

    pub(super) fn accion_enlazada(
        &mut self,
        a: AccionDeBloque,
        cuerpo_: &[Bloque],
        textos: &Catalogo,
    ) -> Vec<CambioBloque> {
        self.enlazadas.borrow_mut().olvidar();
        let bloque = |id: &IdBloque| cuerpo_.iter().find(|b| b.id == *id).cloned();
        match a {
            AccionDeBloque::NuevaEnlazada(tras, base) => {
                if !enl::cabe_otra(cuerpo_) {
                    self.avisar(textos.t("col-enl-limite"));
                    return Vec::new();
                }
                let Some(destino) = self.repo.borrow().base(&base) else {
                    return Vec::new();
                };
                let contenedor = self.coleccion.as_ref().map(|c| c.estado.id.clone());
                let mut azar = pindesk_bases::repositorio::Azar::new(super::reloj_ms() as u64);
                vec![CambioBloque::Poner(enl::bloque_nuevo(
                    cuerpo_,
                    tras.as_ref(),
                    &destino,
                    contenedor.as_ref(),
                    &mut azar,
                ))]
            }
            AccionDeBloque::VistaEnlazada(id, v) => bloque(&id)
                .map(|mut b| {
                    if let ClaseBloque::VistaEnlazada { vista, propia, .. } = &mut b.clase {
                        *vista = Some(v);
                        *propia = None;
                    }
                    vec![CambioBloque::Poner(b)]
                })
                .unwrap_or_default(),
            AccionDeBloque::AltoEnlazada(id, x) => bloque(&id)
                .map(|mut b| {
                    if let ClaseBloque::VistaEnlazada { alto, .. } = &mut b.clase {
                        *alto = x;
                    }
                    vec![CambioBloque::Poner(b)]
                })
                .unwrap_or_default(),
            AccionDeBloque::FilaEnlazada(id) => {
                let Some(b) = bloque(&id) else {
                    return Vec::new();
                };
                if let Some(EstadoEnlazado::Listo(l)) = self.enlazada(&b) {
                    let esta_fila = self
                        .coleccion
                        .as_ref()
                        .and_then(|c| c.documento.as_ref())
                        .map(|d| d.fila.clone());
                    // Lo que fija el filtro y la plantilla de la vista, como
                    // en Android; se deshace desde el aviso.
                    let ahora = super::ahora_local();
                    let cx = pf::ContextoDePlantilla {
                        hoy: ahora.fecha,
                        hora: ahora.hora,
                        yo: pf::persona_de(&self.yo),
                        pagina: esta_fila,
                    };
                    let valores = enl::valores_del_filtro(
                        &l.base,
                        l.filtro.as_ref(),
                        cx.pagina.as_ref(),
                        cx.yo.as_ref(),
                        cx.hoy,
                    );
                    let p = pf::por_defecto(&l.base, Some(&l.vista));
                    let op = pf::crear(&l.base, p, &valores, &cx);
                    let texto = con(textos, "col-enl-nueva-fila", &[t(&l.base.nombre)]);
                    self.aplicar_en(&l.base.id, op, texto, textos);
                    self.enlazadas.borrow_mut().olvidar();
                }
                Vec::new()
            }
            _ => Vec::new(),
        }
    }
}
