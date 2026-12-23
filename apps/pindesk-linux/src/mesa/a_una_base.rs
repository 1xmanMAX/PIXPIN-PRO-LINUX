//! **«Anadir N elementos a…»** (Mesa v3, decision 8): la hoja con la que lo
//! elegido en el Inbox (o un mensaje del chat) entra en una base de datos.
//! Cada archivo puede ser una fila nueva, o todos ir a una fila que ya
//! existe. **Se enlaza, no se copia**: el archivo sigue en su chat.
//!
//! Las operaciones son las de [`pindesk_bases::interfaz::enlaces`]; entran en
//! deshacer y viajan con la sincronizacion como cualquier otra.

use pindesk_bases::interfaz::enlaces::{self, AEnlazar, PropiedadNueva};
use pindesk_bases::interfaz::esquemas::{self, ComoEmpezar};
use pindesk_bases::interfaz::inbox::Elemento;
use pindesk_bases::modelo::*;
use pindesk_bases::servicios::Operacion;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::conectores::{AccionEncima, Encima};
use super::hojas::Pila;
use super::inbox::{ParaElegir, plural};
use super::textos::{con, n, t};
use super::{Accion, Aviso, Campo, Estilo, Mesa, con_alfa, mi, nombre_de, portada};
use pindesk_almacen::por_enlazar::PorEnlazar;

/// Las filas que se ensenan a la vez: con mas, se busca.
const FILAS_A_LA_VISTA: usize = 60;

pub(super) struct AUnaBase {
    pub elementos: Vec<AEnlazar>,
    /// Los que vienen de este equipo: se guardan en el chat de la base al
    /// confirmar.
    pub ficheros: Vec<std::path::PathBuf>,
    pub base: Option<IdBase>,
    /// A una fila que ya existe (si no, una fila nueva por archivo).
    pub existente: bool,
    pub fila: Option<IdFila>,
    /// Las filas de la base elegida, con su titulo.
    filas: Vec<(IdFila, String)>,
    /// Creando una base aqui mismo.
    creando: bool,
    /// Al acabar se abre la base (viene de fuera de la Mesa).
    pub abrir: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum AccionDeAnadir {
    Base(IdBase),
    Existente(bool),
    Fila(IdFila),
    Nueva,
    Crear,
    Anadir,
}

impl AUnaBase {
    pub fn cuantos(&self) -> usize {
        self.elementos.len() + self.ficheros.len()
    }

    fn nombres(&self) -> Vec<String> {
        let de = |r: &std::path::PathBuf| {
            r.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        self.elementos
            .iter()
            .map(|x| x.nombre.clone())
            .chain(self.ficheros.iter().map(de))
            .collect()
    }
}

fn hacer(a: AccionDeAnadir) -> Accion {
    Accion::Encima(Box::new(AccionEncima::AUnaBase(a)))
}

/// Las filas que se ven con esa busqueda: la fila elegida nunca se pierde.
fn filas_a_la_vista<'a>(filas: &'a [(IdFila, String)], aguja: &str) -> Vec<&'a (IdFila, String)> {
    use pindesk_bases::conversion::sin_acentos;
    let aguja = sin_acentos(aguja.trim()).to_lowercase();
    filas
        .iter()
        .filter(|(_, s)| aguja.is_empty() || sin_acentos(s).to_lowercase().contains(&aguja))
        .take(FILAS_A_LA_VISTA)
        .collect()
}

/// «a.pdf, b.pdf y 3 mas».
pub(super) fn resumen(tx: &Catalogo, nombres: &[String]) -> String {
    let dos = nombres
        .iter()
        .take(2)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    match nombres.len() {
        0..=2 => dos,
        k => con(tx, "mesa-resumen-y-mas", &[t(&dos), n(k - 2)]),
    }
}

impl Mesa {
    /// La propiedad de archivos que se crea si la base no tiene ninguna.
    pub(super) fn propiedad_nueva(&self, tx: &Catalogo) -> PropiedadNueva {
        PropiedadNueva {
            nombre: tx.t("mesa-b-prop-archivos"),
            id: IdProp::new(pindesk_proyecto::codigos::nuevo()),
        }
    }

    /// Lo que se enlaza de un elemento del Inbox.
    pub(super) fn a_enlazar(&self, e: &Elemento) -> AEnlazar {
        let nombre = super::archivos::nombre_visible(self.idioma, e);
        let archivo = match (e.tipo, &e.enlace) {
            (pindesk_bases::sistema::TipoDelInbox::Enlace, Some(u)) if e.uid.is_empty() => {
                RefArchivo::Enlace(u.clone())
            }
            _ => self.referencia_de(&e.uid),
        };
        AEnlazar { archivo, nombre }
    }

    /// La referencia al mensaje `uid`, con sus datos (Mesa v3, decision 4):
    /// asi se vale sola en otro aparato o si el mensaje se borra.
    pub(super) fn referencia_de(&self, uid: &str) -> RefArchivo {
        match self.mensaje_de(uid) {
            Some((chat, m)) => self.referencia_al_mensaje(&chat, &m),
            None => RefArchivo::mensaje(uid),
        }
    }

    pub(super) fn referencia_al_mensaje(
        &self,
        chat: &str,
        m: &pindesk_proyecto::cuaderno::Mensaje,
    ) -> RefArchivo {
        use pindesk_proyecto::referencia_de_archivo as referencia;
        let Some(raiz) = self.raiz.as_ref() else {
            return RefArchivo::mensaje(m.codigo_unico());
        };
        let nombre = self
            .inbox
            .indice
            .origenes
            .iter()
            .find(|o| o.chat == chat && !o.es_base)
            .map(|o| o.nombre.as_str());
        // Sin leer el archivo: su huella se saca en otro hilo, al enlazarlo
        // (`enlazar_luego`).
        referencia::de_hasta(raiz, chat, m, nombre, 0)
    }

    pub(super) fn anadir_a_una_base(&mut self, l: &[Elemento]) {
        let elementos: Vec<AEnlazar> = l.iter().map(|e| self.a_enlazar(e)).collect();
        self.abrir_a_una_base(elementos, Vec::new(), false);
    }

    /// Lo compartido con PinDesk desde Windows.
    pub(in super::super) fn de_fuera(
        &mut self,
        ficheros: Vec<std::path::PathBuf>,
        enlace: Option<String>,
    ) {
        let elementos = enlace
            .into_iter()
            .map(|u| AEnlazar {
                nombre: u.clone(),
                archivo: RefArchivo::Enlace(u),
            })
            .collect();
        self.abrir_a_una_base(elementos, ficheros, true);
    }

    pub(super) fn abrir_a_una_base(
        &mut self,
        elementos: Vec<AEnlazar>,
        ficheros: Vec<std::path::PathBuf>,
        abrir: bool,
    ) {
        if elementos.is_empty() && ficheros.is_empty() {
            return;
        }
        // La marcada: la ultima abierta, o la ultima cambiada.
        let bases = self.bases_donde_escribir();
        let base = self
            .recientes
            .iter()
            .find(|r| bases.iter().any(|b| &b.id == *r))
            .cloned()
            .or_else(|| bases.iter().max_by_key(|b| b.editado).map(|b| b.id.clone()));
        self.caja(&Campo::BuscarFila).vaciar();
        self.caja(&Campo::NombreBase).vaciar();
        self.encima = Some(Encima::AUnaBase(Box::new(AUnaBase {
            elementos,
            ficheros,
            creando: base.is_none(),
            base: None,
            existente: false,
            fila: None,
            filas: Vec::new(),
            abrir,
        })));
        self.encima_scroll = 0.0;
        self.menu = None;
        self.foco_campo = None;
        match base {
            Some(b) => self.base_para_anadir(b),
            None => self.foco_campo = Some(Campo::NombreBase),
        }
    }

    pub(super) fn bases_donde_escribir(&self) -> Vec<pindesk_bases::servicios::ResumenBase> {
        self.bases_propias()
            .into_iter()
            .filter(|b| b.permisos.puede_editar(&self.yo))
            .collect()
    }

    fn base_para_anadir(&mut self, id: IdBase) {
        let (base, filas) = {
            let r = self.repo.borrow();
            (r.base(&id), r.filas(&id))
        };
        let Some(Encima::AUnaBase(a)) = self.encima.as_mut() else {
            return;
        };
        a.filas = base
            .map(|b| {
                filas
                    .filas()
                    .map(|f| (f.id.clone(), enlaces::titulo_de_fila(&b, f)))
                    .collect()
            })
            .unwrap_or_default();
        a.base = Some(id);
        a.fila = None;
        a.creando = false;
    }

    pub(super) fn hacer_a_una_base(&mut self, a: AccionDeAnadir, textos: &Catalogo) {
        if let AccionDeAnadir::Base(id) = a {
            self.base_para_anadir(id);
            return;
        }
        let nombre = self.texto_de(&Campo::NombreBase).trim().to_string();
        let Some(Encima::AUnaBase(h)) = self.encima.as_mut() else {
            return;
        };
        match a {
            AccionDeAnadir::Base(_) => {}
            AccionDeAnadir::Existente(si) => h.existente = si,
            AccionDeAnadir::Fila(f) => h.fila = Some(f),
            AccionDeAnadir::Nueva => {
                h.creando = true;
                self.foco_campo = Some(Campo::NombreBase);
            }
            AccionDeAnadir::Crear if nombre.is_empty() => {}
            AccionDeAnadir::Crear => {
                let como = ComoEmpezar::EnBlanco;
                let p = esquemas::de(como, &nombre, Some(como.icono()), &|c| textos.t(c));
                let id = self.repo.borrow_mut().crear_base(&nombre, None, Some(&p));
                self.atender_cambios();
                self.foco_campo = None;
                self.base_para_anadir(id);
            }
            AccionDeAnadir::Anadir => self.anadir_ya(textos),
        }
    }

    fn anadir_ya(&mut self, textos: &Catalogo) {
        let Some(Encima::AUnaBase(h)) = self.encima.take() else {
            return;
        };
        let Some(id) = h.base.clone().filter(|_| !h.existente || h.fila.is_some()) else {
            self.encima = Some(Encima::AUnaBase(h));
            return;
        };
        let fila = h.fila.clone().filter(|_| h.existente).map(|f| (f, None));
        self.inbox.eligiendo = false;
        self.inbox.elegidos = Default::default();
        // La base se abre ya; lo que se anade entra en ella al acabar.
        if h.abrir {
            self.abrir_coleccion(&id, textos);
        }
        self.enlazar_luego(
            PorEnlazar {
                fila,
                elementos: h.elementos,
                ficheros: super::adjuntar::con_su_nombre(&h.ficheros),
                ..PorEnlazar::nuevo(id)
            },
            textos,
        );
    }

    /// Lo elegido en el Inbox va a donde se pidio.
    pub(super) fn confirmar_lo_elegido(&mut self, textos: &Catalogo) {
        let Some(ParaElegir { base, fila }) = self.inbox.para.take() else {
            return;
        };
        let l: Vec<AEnlazar> = self
            .inbox
            .lo_elegido()
            .iter()
            .map(|e| self.a_enlazar(e))
            .collect();
        self.inbox.eligiendo = false;
        self.inbox.elegidos = Default::default();
        self.enlazar_luego(
            PorEnlazar {
                fila,
                elementos: l,
                ..PorEnlazar::nuevo(base)
            },
            textos,
        );
    }

    /// **Enlaza `l` a una fila, o hace una fila nueva por cada archivo**, y
    /// lo dice con «Deshacer». Devuelve si se pudo.
    pub(super) fn enlazar_en(
        &mut self,
        id: &IdBase,
        fila: Option<&(IdFila, Option<IdProp>)>,
        l: &[AEnlazar],
        textos: &Catalogo,
    ) -> bool {
        if l.is_empty() {
            return false;
        }
        let nueva = self.propiedad_nueva(textos);
        let (op, donde) = {
            let r = self.repo.borrow();
            let Some(base) = r.base(id) else {
                return false;
            };
            let nombre = if base.nombre.trim().is_empty() {
                textos.t("col-sin-nombre")
            } else {
                base.nombre.clone()
            };
            match fila {
                Some((f, prop)) => {
                    let filas = r.filas(id);
                    let Some(f) = filas.fila(f) else {
                        return false;
                    };
                    let titulo = enlaces::titulo_de_fila(&base, f);
                    let donde = if titulo.trim().is_empty() {
                        nombre
                    } else {
                        titulo
                    };
                    (enlaces::enlazar(&base, f, l, prop.as_ref(), &nueva), donde)
                }
                None => (enlaces::filas_nuevas(&base, l, &nueva), nombre),
            }
        };
        let Some(op) = op else {
            self.avisar(textos.t("mesa-b-ya-estaban"));
            return true;
        };
        let cuantos = enlaces::sin_repetir(l).len();
        let texto = con(textos, "mesa-anadidos-a", &[n(cuantos), t(&donde)]);
        self.aplicar_en(id, op, texto, textos)
    }

    /// **Aplica `op` a la base `id`, este abierta o no**, y lo dice con
    /// «Deshacer»: si es la abierta, por su pila de deshacer; si no, con la
    /// operacion inversa.
    pub(super) fn aplicar_en(
        &mut self,
        id: &IdBase,
        op: Operacion,
        texto: String,
        textos: &Catalogo,
    ) -> bool {
        let abierta = self
            .coleccion
            .as_mut()
            .filter(|c| &c.estado.id == id && !c.prestada && c.plantilla.is_none());
        let inversa = if let Some(c) = abierta {
            if c.estado.aplicar(op).is_none() {
                self.despues(textos);
                return false;
            }
            c.estado.olvidar_hecho();
            self.atender_cambios();
            None
        } else {
            let r = self.repo.borrow_mut().aplicar(&op);
            self.atender_cambios();
            match r {
                Ok(a) => Some((id.clone(), a.inversa)),
                Err(_) => {
                    self.avisar(textos.t("mesa-no-se-pudo-anadir"));
                    return false;
                }
            }
        };
        self.aviso = Some(Aviso {
            texto,
            deshacer: true,
            inversa,
            desde: std::time::Instant::now(),
        });
        self.revisar_enlazados();
        true
    }

    /// «Deshacer» del aviso.
    pub(super) fn deshacer_aviso(&mut self, textos: &Catalogo) {
        let Some(a) = self.aviso.take() else {
            return;
        };
        match a.inversa {
            Some((id, op)) => {
                let ok = self.repo.borrow_mut().aplicar(&op).is_ok();
                self.atender_cambios();
                if let Some(c) = self.coleccion.as_mut().filter(|c| c.estado.id == id) {
                    c.estado.recargar();
                }
                if !ok {
                    self.avisar(textos.t("mesa-no-se-pudo-anadir"));
                }
            }
            None => self.paso(true, textos),
        }
        self.revisar_enlazados();
    }

    // ─────────────────────────────── Pintar ───────────────────────────────

    pub(super) fn pintar_a_una_base(&self, pila: &mut Pila, a: &AUnaBase) {
        let pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        pila.nota(&resumen(tx, &a.nombres()));
        let bases = self.bases_donde_escribir();
        if bases.is_empty() && !a.creando {
            pila.nota(&tx.t("mesa-hoja-sin-bases"));
        }
        for b in &bases {
            let r = pila.r(52.0);
            let puesta = a.base.as_ref() == Some(&b.id) && !a.creando;
            if puesta {
                pz.p.rellenar_redondeado(r, 10.0 * e, con_alfa(pz.t.enviar, 0.14));
            } else if pz.sobre(r) {
                pz.p.rellenar_redondeado(r, 10.0 * e, pz.t.fila_sobre);
            }
            marca(pz, r, puesta);
            let ic = RectF {
                x: r.x + 44.0 * e,
                y: r.y + 8.0 * e,
                ancho: 36.0 * e,
                alto: 36.0 * e,
            };
            portada::icono_de_base(pz, ic, b.icono.as_deref());
            let x = ic.x + ic.ancho + 10.0 * e;
            let cuantas = con(tx, "col-n-filas", &[n(b.filas)]);
            let w = pz.p.medir_texto(&cuantas, 12.0 * e).0;
            pz.texto_centrado(
                &nombre_de(tx, b),
                x,
                r,
                14.0 * e,
                r.x + r.ancho - x - w - 24.0 * e,
                pz.t.texto,
            );
            pz.texto_centrado(
                &cuantas,
                r.x + r.ancho - w - 12.0 * e,
                r,
                12.0 * e,
                w + 1.0,
                pz.t.apagado,
            );
            pz.zona(r, hacer(AccionDeAnadir::Base(b.id.clone())));
            pila.y += r.alto + 2.0 * e;
        }
        if a.creando {
            let r = pila.r(38.0);
            let crear = tx.t("mesa-b-crear-base");
            let w = pz.p.medir_texto(&crear, 13.0 * e).0 + 28.0 * e;
            self.campo(
                pz,
                RectF {
                    x: r.x + 12.0 * e,
                    ancho: r.ancho - w - 32.0 * e,
                    ..r
                },
                Campo::NombreBase,
                &tx.t("mesa-nueva-base"),
            );
            pz.boton(
                RectF {
                    x: r.x + r.ancho - w - 12.0 * e,
                    ancho: w,
                    ..r
                },
                None,
                &crear,
                hacer(AccionDeAnadir::Crear),
                Estilo::Primario,
            );
        } else {
            pz.fila_grande(
                pila.r(44.0),
                &mi::ADD,
                &tx.t("mesa-nueva-base"),
                None,
                hacer(AccionDeAnadir::Nueva),
            );
        }
        pila.y += 50.0 * e;
        if a.creando || a.base.is_none() {
            return;
        }
        pila.titulo(&tx.t("mesa-como-anadirlos"));
        let r = pila.r(36.0);
        let mitad = (r.ancho - 32.0 * e) / 2.0;
        for (k, (texto, si)) in [
            (plural(tx, "mesa-n-filas-nuevas", a.cuantos()), false),
            (tx.t("mesa-a-fila-existente"), true),
        ]
        .into_iter()
        .enumerate()
        {
            pz.boton(
                RectF {
                    x: r.x + 12.0 * e + k as f32 * (mitad + 8.0 * e),
                    ancho: mitad,
                    ..r
                },
                None,
                &texto,
                hacer(AccionDeAnadir::Existente(si)),
                if a.existente == si {
                    Estilo::Marcado
                } else {
                    Estilo::Normal
                },
            );
        }
        pila.y += r.alto + 4.0 * e;
        pila.nota(&tx.t(if a.existente {
            "mesa-explica-fila-existente"
        } else {
            "mesa-explica-filas-nuevas"
        }));
        if a.existente && a.filas.is_empty() {
            pila.nota(&tx.t("mesa-base-sin-filas"));
        } else if a.existente {
            let r = pila.r(36.0);
            self.campo(
                pz,
                RectF {
                    x: r.x + 12.0 * e,
                    ancho: r.ancho - 24.0 * e,
                    ..r
                },
                Campo::BuscarFila,
                &tx.t("mesa-buscar-fila"),
            );
            pila.y += r.alto + 6.0 * e;
            for (id, titulo) in filas_a_la_vista(&a.filas, &self.texto_de(&Campo::BuscarFila)) {
                let r = pila.r(38.0);
                let puesta = a.fila.as_ref() == Some(id);
                if pz.sobre(r) {
                    pz.p.rellenar_redondeado(r, 8.0 * e, pz.t.fila_sobre);
                }
                marca(pz, r, puesta);
                let titulo = if titulo.trim().is_empty() {
                    tx.t("mesa-fila-sin-titulo")
                } else {
                    titulo.clone()
                };
                pz.texto_centrado(
                    &titulo,
                    r.x + 44.0 * e,
                    r,
                    13.0 * e,
                    r.ancho - 56.0 * e,
                    pz.t.texto,
                );
                pz.zona(r, hacer(AccionDeAnadir::Fila(id.clone())));
                pila.y += r.alto;
            }
        }
        pila.y += 10.0 * e;
        // «Anadir N».
        let listo = !a.existente || a.fila.is_some();
        let texto = plural(tx, "mesa-anadir-n", a.cuantos());
        let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 48.0 * e;
        let r = pila.r(38.0);
        pz.boton(
            RectF {
                x: r.x + r.ancho - w - 12.0 * e,
                ancho: w,
                ..r
            },
            Some(&mi::CHECK),
            &texto,
            if listo {
                hacer(AccionDeAnadir::Anadir)
            } else {
                Accion::Nada
            },
            if listo {
                Estilo::Primario
            } else {
                Estilo::Normal
            },
        );
        pila.y += r.alto + 8.0 * e;
    }
}

/// La marca redonda de elegir una entre varias.
pub(super) fn marca(pz: &super::Pz, r: RectF, puesta: bool) {
    let e = pz.e;
    let lado = 18.0 * e;
    let c = RectF {
        x: r.x + 14.0 * e,
        y: r.y + (r.alto - lado) / 2.0,
        ancho: lado,
        alto: lado,
    };
    let color = if puesta { pz.t.enviar } else { pz.t.apagado };
    pz.p.trazar_redondeado(c, lado / 2.0, 2.0 * e, color);
    if puesta {
        let d = 5.0 * e;
        pz.p.rellenar_redondeado(
            RectF {
                x: c.x + d,
                y: c.y + d,
                ancho: lado - 2.0 * d,
                alto: lado - 2.0 * d,
            },
            lado,
            color,
        );
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_resumen_dice_dos_nombres_y_cuantos_mas() {
        let tx = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let l = |k: usize| -> Vec<String> { (0..k).map(|i| format!("{i}.pdf")).collect() };
        assert_eq!(resumen(&tx, &l(1)), "0.pdf");
        assert_eq!(resumen(&tx, &l(2)), "0.pdf, 1.pdf");
        let r = resumen(&tx, &l(5));
        assert!(r.starts_with("0.pdf, 1.pdf") && r.contains('3'), "{r}");
    }

    #[test]
    fn se_ven_las_primeras_filas_y_se_busca_sin_tildes() {
        let l: Vec<(IdFila, String)> = (0..100)
            .map(|i| (IdFila::new(format!("f{i}")), format!("Peñón {i}")))
            .collect();
        assert_eq!(filas_a_la_vista(&l, "").len(), FILAS_A_LA_VISTA);
        assert_eq!(filas_a_la_vista(&l, "penon 99").len(), 1);
    }
}
