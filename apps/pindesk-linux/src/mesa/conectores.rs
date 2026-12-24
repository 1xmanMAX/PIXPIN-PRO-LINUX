//! **Los conectores en la Mesa** (PT9): importar un CSV, XLSX, Markdown o
//! JSON (soltandolo sobre la Mesa, eligiendolo o desde el boton del
//! inicio), exportar la vista o la coleccion entera y pegar filas del
//! portapapeles. Porte de `bases/conectores/ui/*.kt` de Android; la logica
//! es la de `pindesk_bases::conectores` y la lectura de archivos la de
//! `pindesk_proyecto::colecciones::leer`.
//!
//! En Android son hojas que suben desde abajo; aqui, una tarjeta encima de
//! la Mesa como las hojas de la coleccion ([`super::hojas`]). Lo de Windows:
//! el «Compartir» es soltar un archivo o el portapapeles, y exportar abre el
//! «Guardar como» del sistema (lo hace la ventana con
//! [`PedidoAVentana::Guardar`]).

use pindesk_bases::conectores::exportadores::{
    Alcance, ExportadorCsv, ExportadorMarkdown, ExportadorXlsx, TextoDeCelda, exportar_json,
};
use pindesk_bases::conectores::filas_de_fuera::ConvertirEnColeccion;
use pindesk_bases::conectores::importador::{
    Destino, ErrorDeImportacion, Importador, InformeDeImportacion, PlanDeImportacion, TablaLeida,
    VistaPrevia,
};
use pindesk_bases::conectores::lector_csv;
use pindesk_bases::conectores::pegar;
use pindesk_bases::conectores::restaurar;
use pindesk_bases::conectores::texto_de_archivo::Codificacion;
use pindesk_bases::modelo::*;
use pindesk_bases::servicios::Operacion;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::hojas::Pila;
use super::textos::{self, con, n, t};
use super::{Accion, Aviso, Campo, Estilo, Mesa, OpcionDeMenu, Pz, mi};

/// Lo que la Mesa pide a la ventana (los dialogos del sistema).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) enum PedidoAVentana {
    /// El «Abrir» del sistema; lo elegido vuelve por
    /// [`Mesa::archivos_elegidos`].
    ElegirArchivo,
    /// El «Guardar como» con estos bytes; el resultado vuelve por
    /// [`Mesa::guardado`].
    Guardar {
        nombre: String,
        tipo: String,
        extension: String,
        bytes: Vec<u8>,
    },
    /// Abrir un mensaje en su visor (el de tocar su burbuja): la ventana lo
    /// pide con [`Mesa::para_abrir`]. Con la fila desde la que se abre, para
    /// la barra del visor.
    AbrirArchivo(RefArchivo, Option<Box<super::de_la_fila::Procedencia>>),
    /// «Abrir con…» de Windows.
    AbrirCon(std::path::PathBuf),
    AbrirEnlace(String),
    /// Volver al chat, en ese mensaje.
    VerEnElChat {
        chat: String,
        uid: String,
    },
}

/// Algo que se pregunta antes de hacerlo.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) struct Confirmacion {
    pub titulo: String,
    pub texto: String,
    pub boton: String,
    pub accion: Accion,
}

/// En que paso va el asistente de importacion (§8.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fase {
    Elegir,
    Previa,
    Hecho,
    Error,
}

/// **El asistente de importacion** (`EstadoDeImportacion.kt`): leer, vista
/// previa con el destino de cada columna y la columna clave, importar e
/// informe. Aqui se lee y se importa en el hilo de la ventana: el
/// importador ya es rapido con 50 000 filas.
pub(super) struct Importacion {
    /// La coleccion a la que se importa (nada: una nueva).
    pub destino: Option<IdBase>,
    bytes: Vec<u8>,
    nombre: String,
    opciones: lector_csv::Opciones,
    hoja: usize,
    leida: Option<TablaLeida>,
    previa: Option<VistaPrevia>,
    base: Option<Base>,
    destinos: Vec<Destino>,
    clave: Option<usize>,
    pub fase: Fase,
    informe: Option<InformeDeImportacion>,
}

impl Importacion {
    pub fn nueva(destino: Option<IdBase>) -> Importacion {
        Importacion {
            destino,
            bytes: Vec::new(),
            nombre: String::new(),
            opciones: lector_csv::Opciones::default(),
            hoja: 0,
            leida: None,
            previa: None,
            base: None,
            destinos: Vec::new(),
            clave: None,
            fase: Fase::Elegir,
            informe: None,
        }
    }

    /// Las filas que se importaran.
    fn n_filas(&self) -> usize {
        match (&self.leida, &self.previa) {
            (Some(l), _) if l.coleccion.is_some() => {
                l.coleccion.as_ref().map_or(0, |c| c.filas.len())
            }
            (_, Some(p)) => p.total,
            _ => 0,
        }
    }

    fn copia_completa(&self) -> bool {
        self.leida.as_ref().is_some_and(|l| l.coleccion.is_some())
    }

    /// Vuelve a leer con las opciones puestas (separador, codificacion,
    /// cabecera, hoja).
    fn releer(&mut self, base: Option<Base>) {
        self.informe = None;
        match pindesk_proyecto::colecciones::leer(
            &self.bytes,
            &self.nombre,
            None,
            &self.opciones,
            self.hoja,
        ) {
            Ok(l) => {
                let p = VistaPrevia::de(&l, base.as_ref());
                self.destinos = p.destinos();
                if self.clave.is_some_and(|c| c >= p.columnas.len()) {
                    self.clave = None;
                }
                self.fase = if l.coleccion.is_none() && p.columnas.is_empty() {
                    Fase::Error
                } else {
                    Fase::Previa
                };
                self.base = base;
                self.leida = Some(l);
                self.previa = Some(p);
            }
            Err(_) => {
                self.leida = None;
                self.previa = None;
                self.fase = Fase::Error;
            }
        }
    }
}

/// Lo que esta encima de la Mesa (fuera de las hojas de una coleccion).
pub(super) enum Encima {
    Importar(Box<Importacion>),
    /// Exportar la coleccion abierta: `entera` o solo la vista.
    Exportar {
        entera: bool,
    },
    /// Un pegado grande, por confirmar.
    Pegar(Vec<Vec<String>>),
    /// «Anadir a una coleccion» un mensaje del chat.
    Anadir(Box<super::desde_chat::Anadir>),
    /// La IA de la coleccion (PT10).
    Ia(Box<super::ia::EstadoIa>),
    /// Las plantillas de fila de la coleccion abierta (PT8).
    Plantillas,
    /// «Nueva coleccion»: en blanco o desde una plantilla propia.
    NuevaColeccion(Vec<pindesk_bases::servicios::PlantillaDeBase>),
    /// El historial de la fila abierta (PT7).
    Historial(Box<super::historial::HistorialAbierto>),
    /// Los comentarios de un bloque de la fila abierta (PT7).
    Comentarios(Box<super::comentarios::ComentariosAbiertos>),
    /// Los detalles de una tarea del cronograma: inicio y fin.
    Tarea(Box<super::tarea::FechasDeTarea>),
    /// «Anadir N elementos a…» (Mesa v3).
    AUnaBase(Box<super::a_una_base::AUnaBase>),
    Confirmar(Box<Confirmacion>),
    /// Crear una base, su cabecera y su papelera.
    Base(super::base::HojaDeBase),
    /// Un archivo enlazado, en grande.
    Archivo(super::hoja_archivo::HojaDeArchivo),
    /// «Vincular con otra fila» de la fila abierta.
    Vincular(Vec<super::vincular::BaseConFilas>),
    /// Elegir las filas de una relacion, con buscador.
    Filas(Box<super::elegir_filas::ElegirFilas>),
}

/// Lo que se puede hacer en lo de encima.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum AccionEncima {
    Cerrar,
    ElegirArchivo,
    Separador(char),
    Codificacion(Codificacion),
    Cabecera(bool),
    HojaDelLibro(usize),
    Destino(usize, Destino),
    Clave(Option<usize>),
    Importar,
    AbrirImportada(IdBase),
    Entera(bool),
    Exportar(FormatoDeExportar),
    PegarYa,
    AnadirA(IdBase),
    PlantillaParaAnadir(Option<String>),
    Ia(super::ia::AccionDeIa),
    /// Abrir el historial de la fila abierta y recuperar uno de sus valores.
    AbrirHistorial,
    Recuperar(usize),
    /// Los comentarios de un bloque: abrirlos, responder a un hilo,
    /// resolverlo o reabrirlo, y enviar lo escrito.
    Comentarios(IdBloque),
    Responder(String),
    Resolver(String, bool),
    EnviarComentario,
    /// Los detalles de una tarea: abrirlos, mover el inicio (`true`) o el
    /// fin unos dias, hito o no, y aplicar.
    Tarea(IdFila),
    MoverFecha(bool, i64),
    Hito,
    AplicarFechas,
    AUnaBase(super::a_una_base::AccionDeAnadir),
    /// Preguntar algo, y hacerlo al confirmarlo.
    Preguntar(Box<Confirmacion>),
    Confirmado,
}

/// Los formatos de exportar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum FormatoDeExportar {
    Csv,
    Xlsx,
    Markdown,
    Json,
    /// «A una tabla del chat»: se copia como tabla del chat de la
    /// coleccion (o de «Mensajes guardados»).
    Tabla,
}

/// El texto de lo que se pregunta y sus dos botones.
fn pintar_confirmar(pila: &mut Pila, c: &Confirmacion) {
    let pz = pila.pz;
    let e = pz.e;
    pila.nota(&c.texto);
    pila.y += 8.0 * e;
    let r = pila.r(38.0);
    let mut bx = r.x + r.ancho - 12.0 * e;
    for (texto, accion, estilo) in [
        (c.boton.clone(), AccionEncima::Confirmado, Estilo::Primario),
        (
            pz.tx.t("borr-cancelar"),
            AccionEncima::Cerrar,
            Estilo::Normal,
        ),
    ] {
        let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 32.0 * e;
        bx -= w;
        pz.boton(
            RectF {
                x: bx,
                ancho: w,
                ..r
            },
            None,
            &texto,
            encima(accion),
            estilo,
        );
        bx -= 8.0 * e;
    }
    pila.y += r.alto;
}

fn encima(a: AccionEncima) -> Accion {
    Accion::Encima(Box::new(a))
}

/// El texto de «(antes) nombre» con el catalogo, sin guardar el catalogo:
/// se traduce una vez con una marca y la marca se cambia por el nombre.
pub(super) fn plantilla_antes(textos: &Catalogo) -> Box<dyn Fn(&str) -> String> {
    const MARCA: &str = "\u{1}";
    let plantilla = con(textos, "col-imp-antes", &[t(MARCA)]);
    Box::new(move |nombre| plantilla.replace(MARCA, nombre))
}

impl Mesa {
    /// Abre el asistente de importacion: a la coleccion abierta si se puede
    /// escribir en ella; si no, a una nueva.
    pub(super) fn abrir_importar(&mut self, a_la_abierta: bool) {
        let destino = self
            .coleccion
            .as_ref()
            .filter(|c| a_la_abierta && !c.estado.solo_lectura() && !c.estado.id.es_del_sistema())
            .map(|c| c.estado.id.clone());
        self.menu = None;
        self.encima = Some(Encima::Importar(Box::new(Importacion::nueva(destino))));
        self.encima_scroll = 0.0;
    }

    /// Lo elegido en el «Abrir» del sistema (o soltado).
    pub(in super::super) fn archivos_elegidos(
        &mut self,
        rutas: &[std::path::PathBuf],
        textos: &Catalogo,
    ) {
        let destino = self.adjuntar_a.take();
        let Some(ruta) = rutas.first() else {
            return;
        };
        if let Some(para) = destino {
            self.adjuntar_del_equipo(&para, rutas, textos);
            return;
        }
        if matches!(self.encima, Some(Encima::Ia(_))) {
            self.origen_elegido(ruta);
            return;
        }
        let Some(Encima::Importar(imp)) = self.encima.as_mut() else {
            return;
        };
        let Ok(bytes) = std::fs::read(ruta) else {
            imp.fase = Fase::Error;
            return;
        };
        let nombre = ruta
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        imp.bytes = bytes;
        imp.nombre = nombre.clone();
        imp.opciones = lector_csv::Opciones::default();
        imp.hoja = 0;
        imp.clave = None;
        let base = imp
            .destino
            .as_ref()
            .and_then(|d| self.repo.borrow().base(d));
        imp.releer(base);
        // El nombre de la coleccion nueva: el del archivo sin la extension.
        let sin_ext = std::path::Path::new(&nombre)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(nombre);
        let caja = self.caja(&Campo::NombreImportacion);
        caja.poner_texto(&sin_ext);
        let _ = textos;
    }

    /// «Pegar filas» (menu ⋯ o Ctrl+V en la coleccion): con muchas celdas
    /// se pregunta antes.
    pub(super) fn pegar_filas(&mut self, textos: &Catalogo) {
        let texto = super::leer_texto();
        let celdas = pegar::celdas(texto.as_deref(), None);
        if celdas.is_empty() {
            self.avisar(textos.t("col-pegar-vacio"));
            return;
        }
        if celdas.iter().map(Vec::len).sum::<usize>() > pegar::CONFIRMAR {
            self.encima = Some(Encima::Pegar(celdas));
        } else {
            self.pegar_ya(&celdas, textos);
        }
    }

    fn pegar_ya(&mut self, celdas: &[Vec<String>], textos: &Catalogo) {
        let Some(c) = self.coleccion.as_mut() else {
            return;
        };
        let Some(base) = c.estado.base().cloned() else {
            return;
        };
        let columnas: Vec<IdProp> = c
            .estado
            .vista()
            .map(|v| v.visibles.iter().map(|x| x.prop.clone()).collect())
            .filter(|v: &Vec<IdProp>| !v.is_empty())
            .unwrap_or_else(|| Alcance::columnas_de(&base));
        let p = pegar::como_filas_nuevas(&base, &columnas, celdas, super::separador_decimal());
        let Some(op) = p.op else {
            self.avisar(textos.t("col-pegar-vacio"));
            return;
        };
        if c.estado.aplicar(op).is_some() {
            let texto = con(textos, "col-pegar-hecho", &[n(p.creadas), n(p.cambiadas)]);
            c.estado.olvidar_hecho();
            self.aviso = Some(Aviso {
                texto,
                deshacer: true,
                inversa: None,
                desde: std::time::Instant::now(),
            });
        } else {
            self.despues(textos);
        }
    }

    /// El menu «⋯» de la coleccion abierta (`MenuDeConectores`): importar,
    /// exportar y pegar filas, o el aviso de coleccion del sistema.
    pub(super) fn menu_de_coleccion(
        &self,
        tx: &Catalogo,
        est: &pindesk_bases::interfaz::EstadoDeBase,
    ) -> Vec<OpcionDeMenu> {
        let sistema = est.id.es_del_sistema();
        let escribe = !est.solo_lectura() && !sistema;
        let mut v = Vec::new();
        let mut poner = |clave: &str, accion: Accion| {
            v.push(OpcionDeMenu {
                texto: tx.t(clave),
                marcada: false,
                accion,
            })
        };
        if escribe {
            poner("col-menu-importar", Accion::Importar(true));
        }
        poner("col-menu-exportar", Accion::Exportar);
        if escribe {
            poner("mesa-b-elegir-inbox", Accion::FilasDelInbox);
            poner("col-seleccionar", Accion::EmpezarSeleccion);
            poner("col-menu-pegar", Accion::PegarFilas);
            // La IA (PT10): crear filas y, si hay filas con algo vacio,
            // rellenarlas.
            // La edicion restringida puede quitar el asistente.
            if super::hay_asistente() {
                poner("col-ia-crear", Accion::Ia(false));
                if !super::ia::filas_a_rellenar(est, 1).is_empty() {
                    poner("col-ia-rellenar", Accion::Ia(true));
                }
            }
        }
        if sistema {
            poner("col-sis-aviso", Accion::Nada);
        }
        self.menu_de_plantillas(tx, &mut v);
        v.extend(self.menu_de_base(tx, &est.id));
        v
    }

    pub(super) fn avisar(&mut self, texto: String) {
        self.aviso = Some(Aviso {
            texto,
            deshacer: false,
            inversa: None,
            desde: std::time::Instant::now(),
        });
    }

    /// El «Guardar como» acabo: `ok` si se escribio.
    pub(in super::super) fn guardado(&mut self, ok: Option<bool>, textos: &Catalogo) {
        match ok {
            Some(true) => self.encima = None,
            Some(false) => self.avisar(textos.t("col-exp-error")),
            None => {}
        }
    }

    pub(super) fn hacer_encima(&mut self, a: AccionEncima, textos: &Catalogo) {
        match a {
            AccionEncima::AbrirHistorial => self.abrir_historial(),
            AccionEncima::Recuperar(i) => self.recuperar_del_historial(i, textos),
            AccionEncima::Comentarios(b) => self.abrir_comentarios(b),
            AccionEncima::Tarea(f) => self.abrir_tarea(f, textos),
            a @ (AccionEncima::MoverFecha(..)
            | AccionEncima::Hito
            | AccionEncima::AplicarFechas) => self.hacer_tarea(a, textos),
            a @ (AccionEncima::Responder(_)
            | AccionEncima::Resolver(..)
            | AccionEncima::EnviarComentario) => self.hacer_comentario(a),
            AccionEncima::AUnaBase(a) => self.hacer_a_una_base(a, textos),
            AccionEncima::Preguntar(c) => {
                self.encima = Some(Encima::Confirmar(c));
                self.encima_scroll = 0.0;
            }
            // El segundo clic de uno doble no contesta la pregunta que abrio
            // el primero.
            AccionEncima::Confirmado if self.es_el_doble_de_un_boton() => {}
            AccionEncima::Confirmado => {
                if let Some(Encima::Confirmar(c)) = self.encima.take() {
                    self.hacer(
                        c.accion,
                        pindesk_geom::Punto { x: 0, y: 0 },
                        None,
                        &[],
                        textos,
                    );
                }
            }
            AccionEncima::Cerrar => {
                if let Some(Encima::Ia(ia)) = &self.encima
                    && ia.pensando()
                {
                    self.hacer_ia(super::ia::AccionDeIa::Cancelar, textos);
                }
                self.encima = None;
                if self.foco_campo == Some(Campo::NombreImportacion) {
                    self.foco_campo = None;
                }
            }
            AccionEncima::ElegirArchivo => self.pedido = Some(PedidoAVentana::ElegirArchivo),
            AccionEncima::Separador(_)
            | AccionEncima::Codificacion(_)
            | AccionEncima::Cabecera(_)
            | AccionEncima::HojaDelLibro(_) => {
                let repo = self.repo.clone();
                if let Some(Encima::Importar(imp)) = self.encima.as_mut() {
                    match a {
                        AccionEncima::Separador(s) => imp.opciones.separador = Some(s),
                        AccionEncima::Codificacion(c) => imp.opciones.codificacion = Some(c),
                        AccionEncima::Cabecera(si) => imp.opciones.con_cabecera = si,
                        AccionEncima::HojaDelLibro(h) => imp.hoja = h,
                        _ => {}
                    }
                    let base = imp.destino.as_ref().and_then(|d| repo.borrow().base(d));
                    imp.releer(base);
                }
            }
            AccionEncima::Destino(i, d) => {
                if let Some(Encima::Importar(imp)) = self.encima.as_mut()
                    && i < imp.destinos.len()
                {
                    if d == Destino::Ignorar && imp.clave == Some(i) {
                        imp.clave = None;
                    }
                    imp.destinos[i] = d;
                }
            }
            AccionEncima::Clave(c) => {
                if let Some(Encima::Importar(imp)) = self.encima.as_mut() {
                    imp.clave = c;
                }
            }
            AccionEncima::Importar => self.importar(textos),
            AccionEncima::AbrirImportada(id) => {
                self.encima = None;
                self.abrir_coleccion(&id, textos);
            }
            AccionEncima::Entera(si) => {
                if let Some(Encima::Exportar { entera }) = self.encima.as_mut() {
                    *entera = si;
                }
            }
            AccionEncima::Exportar(f) => self.exportar(f, textos),
            AccionEncima::AnadirA(id) => self.anadir_a(id, textos),
            AccionEncima::Ia(a) => self.hacer_ia(a, textos),
            AccionEncima::PlantillaParaAnadir(p) => {
                if let Some(Encima::Anadir(a)) = self.encima.as_mut() {
                    a.plantilla = p;
                }
            }
            AccionEncima::PegarYa => {
                if let Some(Encima::Pegar(celdas)) = self.encima.take() {
                    self.pegar_ya(&celdas, textos);
                }
            }
        }
    }

    /// Importa (o restaura la copia completa) con lo elegido en la previa.
    fn importar(&mut self, textos: &Catalogo) {
        let nombre_base = self.texto_de(&Campo::NombreImportacion);
        let Some(Encima::Importar(imp)) = self.encima.as_mut() else {
            return;
        };
        let Some(leida) = imp.leida.clone() else {
            return;
        };
        let nombre_base = if nombre_base.trim().is_empty() {
            imp.nombre.clone()
        } else {
            nombre_base
        };
        let plan = PlanDeImportacion {
            destinos: imp.destinos.clone(),
            clave: imp.clave,
            nombre_base: nombre_base.clone(),
        };
        let mut importador = Importador::new(super::reloj_ms() as u64);
        importador.zona = super::zona_id();
        importador.nombre_antes = plantilla_antes(textos);
        importador.nombre_vista = textos.t("col-vista-todos");
        let destino = imp.destino.clone();
        let informe = match (&leida.coleccion, &destino) {
            (Some(c), None) => {
                let r =
                    restaurar::coleccion(&mut *self.repo.borrow_mut(), c, None, Some(&nombre_base));
                InformeDeImportacion {
                    base: r.base,
                    creadas: r.filas.len(),
                    actualizadas: 0,
                    sin_convertir: Vec::new(),
                    total_sin_convertir: 0,
                    propiedades_nuevas: 0,
                    error: r.error,
                    filas_creadas: r.filas,
                }
            }
            (_, Some(d)) if self.coleccion.as_ref().is_some_and(|c| &c.estado.id == d) => {
                // A la coleccion abierta: un solo paso de deshacer.
                let (base, filas) = {
                    let r = self.repo.borrow();
                    (r.base(d), r.filas(d))
                };
                let prep =
                    importador.preparar(&leida, &plan, base.as_ref(), Some(&filas), &mut |_| true);
                let mut inf = prep.informe;
                inf.base = Some(d.clone());
                if inf.ok() && !prep.lote.is_empty() {
                    let c = self.coleccion.as_mut().expect("abierta");
                    match c.estado.aplicar(Operacion::Lote {
                        base: d.clone(),
                        ops: prep.lote,
                        etiqueta: "importar".into(),
                    }) {
                        Some(a) => inf.filas_creadas = a.creadas,
                        None => {
                            c.estado.olvidar_error();
                            inf.error = Some(ErrorDeImportacion::NoSePudoEscribir);
                        }
                    }
                    c.estado.olvidar_hecho();
                }
                inf
            }
            _ => importador.importar(
                &mut *self.repo.borrow_mut(),
                &leida,
                &plan,
                destino.as_ref(),
                None,
                "importar",
                &mut |_| true,
            ),
        };
        let _ = self.repo.borrow_mut().tomar_cambios();
        if let Some(c) = self.coleccion.as_mut() {
            c.estado.recargar();
        }
        if let Some(Encima::Importar(imp)) = self.encima.as_mut() {
            imp.fase = if informe.ok() {
                Fase::Hecho
            } else {
                Fase::Error
            };
            imp.informe = Some(informe);
        }
        self.foco_campo = None;
    }

    /// Exporta la vista o la coleccion entera: los bytes van al «Guardar
    /// como» de la ventana.
    fn exportar(&mut self, f: FormatoDeExportar, textos: &Catalogo) {
        let entera = matches!(self.encima, Some(Encima::Exportar { entera: true }));
        // La vista, con todas sus filas: no con las de una consulta a medias.
        if let Some(c) = self.coleccion.as_mut() {
            c.estado.asentar();
        }
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        let est = &c.estado;
        let Some(base) = est.base() else {
            return;
        };
        let filas = est.filas();
        let a = match est.vista() {
            Some(v) if !entera => Alcance::de_vista(base, v, est.resultado().filas()),
            _ => Alcance::entera(base, filas),
        };
        let nombre = if base.nombre.trim().is_empty() {
            textos.t("col-sin-nombre")
        } else {
            base.nombre.clone()
        };
        let desfase = pindesk_sistema::entorno::desfase_local_ms();
        let Some(vistos) = est.valores(c.formulas.clone(), desfase) else {
            return;
        };
        let textos_de = |t: TextoDeCelda| {
            let mut t = t.con_valores(&vistos, &a);
            t.zona = super::zona_id();
            t
        };
        if f == FormatoDeExportar::Tabla {
            let valores =
                ConvertirEnColeccion::a_tabla(base, &a, filas, &textos_de(TextoDeCelda::new(',')));
            let chat = base
                .dentro_de
                .as_ref()
                .and_then(|d| d.as_str().strip_prefix("chat:").map(str::to_string));
            let hecha = self.raiz.clone().and_then(|raiz| {
                let ahora = super::reloj_ms();
                let chat = match chat {
                    Some(c) => c,
                    None => {
                        pindesk_proyecto::almacen::asegurar_guardados(&raiz, ahora, &self.aparato)
                            .ok()?
                            .id
                    }
                };
                super::nueva_tabla(&raiz, &chat, &self.aparato, &nombre, &valores, true, ahora).ok()
            });
            self.encima = None;
            self.avisar(textos.t(if hecha.is_some() {
                "col-exp-tabla-hecha"
            } else {
                "col-exp-error"
            }));
            return;
        }
        let (tipo, extension, bytes) = match f {
            FormatoDeExportar::Csv => {
                let sep = ExportadorCsv::separador_para(super::separador_decimal());
                let mut v = Vec::new();
                let mut e = ExportadorCsv::new(sep);
                e.textos = textos_de(e.textos);
                if e.escribir(base, &a, filas, &mut v).is_err() {
                    self.avisar(textos.t("col-exp-error"));
                    return;
                }
                ("CSV", "csv", v)
            }
            FormatoDeExportar::Xlsx => (
                "Excel",
                "xlsx",
                ExportadorXlsx {
                    textos: textos_de(TextoDeCelda::new('.')),
                }
                .escribir(base, &a, filas),
            ),
            FormatoDeExportar::Markdown => (
                "Markdown",
                "md",
                ExportadorMarkdown {
                    textos: textos_de(TextoDeCelda::new('.')),
                }
                .texto(base, &a, filas)
                .into_bytes(),
            ),
            FormatoDeExportar::Json => {
                let mut v = Vec::new();
                if exportar_json(base, &a, filas, &mut v).is_err() {
                    self.avisar(textos.t("col-exp-error"));
                    return;
                }
                ("JSON", "json", v)
            }
            FormatoDeExportar::Tabla => return,
        };
        self.pedido = Some(PedidoAVentana::Guardar {
            nombre: format!("{nombre}.{extension}"),
            tipo: tipo.into(),
            extension: extension.into(),
            bytes,
        });
    }

    // ─────────────────────────────── Pintar ───────────────────────────────

    /// Pinta lo de encima en `caja`. Devuelve el tope del scroll.
    pub(super) fn pintar_encima(&self, pz: &Pz, caja: RectF, en: &Encima) -> f32 {
        let e = pz.e;
        pz.p.rellenar_redondeado(caja, 14.0 * e, pz.t.lista);
        pz.zona(caja, Accion::Nada);
        let cab = RectF {
            alto: 52.0 * e,
            ..caja
        };
        let titulo = match en {
            Encima::Importar(_) => pz.tx.t("col-imp-titulo"),
            Encima::Exportar { .. } => pz.tx.t("col-exp-titulo"),
            Encima::Pegar(_) => pz.tx.t("col-menu-pegar"),
            Encima::Anadir(_) => pz.tx.t("col-anadir-titulo"),
            Encima::Ia(ia) => self.titulo_ia(pz.tx, ia),
            Encima::Plantillas => con(
                pz.tx,
                "col-pla-gestionar",
                &[t(self
                    .coleccion
                    .as_ref()
                    .and_then(|c| c.estado.base())
                    .map_or("", |b| b.nombre.as_str()))],
            ),
            Encima::NuevaColeccion(_) => pz.tx.t("col-plc-titulo"),
            Encima::Historial(_) => pz.tx.t("col-fila-historial"),
            Encima::Comentarios(_) => super::comentarios::titulo(pz.tx),
            Encima::Tarea(_) => pz.tx.t("col-crono-cambiar-fechas"),
            Encima::AUnaBase(a) => super::inbox::plural(pz.tx, "mesa-anadir-n-a", a.cuantos()),
            Encima::Confirmar(c) => c.titulo.clone(),
            Encima::Base(h) => h.titulo(pz.tx),
            Encima::Archivo(_) => pz.tx.t("mesa-inbox-p-archivo"),
            Encima::Vincular(_) => pz.tx.t("mesa-b-vincular-con"),
            Encima::Filas(x) => x.titulo.clone(),
        };
        let b = RectF {
            x: caja.x + 8.0 * e,
            y: cab.y + 10.0 * e,
            ancho: 32.0 * e,
            alto: 32.0 * e,
        };
        pz.boton_icono(b, &mi::CLOSE, encima(AccionEncima::Cerrar), true);
        let tx = b.x + b.ancho + 6.0 * e;
        pz.texto_centrado(
            &titulo,
            tx,
            cab,
            16.0 * e,
            caja.x + caja.ancho - tx - 16.0 * e,
            pz.t.texto,
        );
        let pie = match en {
            Encima::Importar(imp) if imp.fase == Fase::Previa => 56.0 * e,
            Encima::Pegar(_) | Encima::Ia(_) | Encima::Tarea(_) => 56.0 * e,
            _ => 0.0,
        };
        let cuerpo = RectF {
            x: caja.x,
            y: cab.y + cab.alto,
            ancho: caja.ancho,
            alto: (caja.alto - cab.alto - pie).max(0.0),
        };
        pz.p.linea(
            (caja.x, cuerpo.y + 0.5),
            (caja.x + caja.ancho, cuerpo.y + 0.5),
            1.0,
            pz.t.separador,
        );
        let mut alto_contenido = 0.0;
        pz.p.con_recorte(cuerpo, |_| {
            let mut pila = Pila {
                pz,
                x: cuerpo.x + 8.0 * e,
                ancho: cuerpo.ancho - 16.0 * e,
                y: cuerpo.y + 8.0 * e - self.encima_scroll,
            };
            match en {
                Encima::Importar(imp) => self.pintar_importacion(&mut pila, imp),
                Encima::Exportar { entera } => self.pintar_exportar(&mut pila, *entera),
                Encima::Anadir(a) => self.pintar_anadir(&mut pila, a),
                Encima::Ia(ia) => self.pintar_ia(&mut pila, ia),
                Encima::Plantillas => self.pintar_plantillas(&mut pila),
                Encima::NuevaColeccion(l) => self.pintar_nueva_coleccion(&mut pila, l),
                Encima::Historial(hz) => self.pintar_historial(&mut pila, hz),
                Encima::Comentarios(c) => self.pintar_comentarios(&mut pila, c),
                Encima::Tarea(ft) => self.pintar_tarea(&mut pila, ft),
                Encima::AUnaBase(a) => self.pintar_a_una_base(&mut pila, a),
                Encima::Confirmar(c) => pintar_confirmar(&mut pila, c),
                Encima::Base(h) => self.pintar_hoja_de_base(&mut pila, h),
                Encima::Archivo(h) => self.pintar_hoja_de_archivo(&mut pila, h, cuerpo.alto),
                Encima::Vincular(l) => self.pintar_vincular(&mut pila, l),
                Encima::Filas(x) => self.pintar_elegir_filas(&mut pila, x, cuerpo),
                Encima::Pegar(celdas) => {
                    let total: usize = celdas.iter().map(Vec::len).sum();
                    pila.nota(&con(pz.tx, "col-pegar-confirmar", &[n(total)]));
                }
            }
            alto_contenido = pila.y + self.encima_scroll - cuerpo.y + 16.0 * e;
        });
        if pie > 0.0 {
            let r = RectF {
                x: caja.x,
                y: caja.y + caja.alto - pie,
                ancho: caja.ancho,
                alto: pie,
            };
            pz.p.linea(
                (r.x, r.y + 0.5),
                (r.x + r.ancho, r.y + 0.5),
                1.0,
                pz.t.separador,
            );
            self.pintar_pie_de_encima(pz, r, en);
        }
        (alto_contenido - cuerpo.alto).max(0.0)
    }

    fn pintar_pie_de_encima(&self, pz: &Pz, pie: RectF, en: &Encima) {
        let e = pz.e;
        let alto = 36.0 * e;
        let y = pie.y + (pie.alto - alto) / 2.0;
        let mut x = pie.x + pie.ancho - 12.0 * e;
        let mut boton = |texto: String, a: Accion, estilo: Estilo| {
            let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 32.0 * e;
            x -= w;
            pz.boton(
                RectF {
                    x,
                    y,
                    ancho: w,
                    alto,
                },
                None,
                &texto,
                a,
                estilo,
            );
            x -= 8.0 * e;
        };
        match en {
            Encima::Importar(imp) => {
                let filas = con(pz.tx, "col-n-filas", &[n(imp.n_filas())]);
                let etiqueta = if imp.copia_completa() {
                    format!("{} · {filas}", pz.tx.t("col-imp-restaurar-boton"))
                } else {
                    con(pz.tx, "col-imp-importar", &[t(&filas)])
                };
                boton(etiqueta, encima(AccionEncima::Importar), Estilo::Primario);
                boton(
                    pz.tx.t("col-win-cancelar"),
                    encima(AccionEncima::Cerrar),
                    Estilo::Normal,
                );
            }
            Encima::Pegar(_) => {
                boton(
                    pz.tx.t("col-pegar-seguir"),
                    encima(AccionEncima::PegarYa),
                    Estilo::Primario,
                );
                boton(
                    pz.tx.t("col-win-cancelar"),
                    encima(AccionEncima::Cerrar),
                    Estilo::Normal,
                );
            }
            Encima::Ia(ia) => {
                for (texto, a, estilo) in self.pie_de_ia(pz.tx, ia) {
                    boton(texto, a, estilo);
                }
            }
            Encima::Tarea(_) => {
                for (texto, a, estilo) in self.pie_de_tarea(pz.tx) {
                    boton(texto, a, estilo);
                }
            }
            Encima::Exportar { .. }
            | Encima::Anadir(_)
            | Encima::Plantillas
            | Encima::NuevaColeccion(_)
            | Encima::Historial(_)
            | Encima::AUnaBase(_)
            | Encima::Confirmar(_)
            | Encima::Base(_)
            | Encima::Archivo(_)
            | Encima::Vincular(_)
            | Encima::Filas(_)
            | Encima::Comentarios(_) => {}
        }
    }

    fn pintar_importacion(&self, pila: &mut Pila, imp: &Importacion) {
        let pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        let boton_elegir = |pila: &mut Pila| {
            let texto = tx.t("col-imp-elegir");
            let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 48.0 * e;
            pz.boton(
                RectF {
                    x: pila.x + 12.0 * e,
                    y: pila.y,
                    ancho: w,
                    alto: 36.0 * e,
                },
                Some(&mi::CLOUD_UPLOAD),
                &texto,
                encima(AccionEncima::ElegirArchivo),
                Estilo::Primario,
            );
            pila.y += 48.0 * e;
        };
        match imp.fase {
            Fase::Elegir => {
                pila.nota(&tx.t("col-imp-formatos"));
                pila.nota(&tx.t("col-win-imp-soltar"));
                boton_elegir(pila);
            }
            Fase::Error => {
                let texto = match imp.informe.as_ref().and_then(|i| i.error) {
                    Some(ErrorDeImportacion::DemasiadasFilas) => tx.t("col-imp-err-filas"),
                    Some(ErrorDeImportacion::DemasiadasColumnas) => tx.t("col-imp-err-columnas"),
                    Some(ErrorDeImportacion::SinPermiso) => tx.t("col-imp-err-permiso"),
                    Some(ErrorDeImportacion::NoSePudoEscribir) => tx.t("col-imp-err-escribir"),
                    Some(ErrorDeImportacion::Vacia) => tx.t("col-imp-vacia"),
                    _ if imp.previa.as_ref().is_some_and(|p| p.columnas.is_empty()) => {
                        tx.t("col-imp-vacia")
                    }
                    _ => tx.t("col-imp-no-se-lee"),
                };
                pila.nota(&texto);
                boton_elegir(pila);
            }
            Fase::Hecho => {
                if let Some(inf) = &imp.informe {
                    let filas = con(tx, "col-n-filas", &[n(inf.creadas)]);
                    pila.titulo(&con(tx, "col-imp-hecho", &[t(&filas)]));
                    if inf.actualizadas > 0 {
                        pila.nota(&con(tx, "col-imp-actualizadas", &[n(inf.actualizadas)]));
                    }
                    if inf.total_sin_convertir > 0 {
                        pila.nota(&con(
                            tx,
                            "col-imp-sin-convertir",
                            &[n(inf.total_sin_convertir)],
                        ));
                    }
                    if let Some(id) = &inf.base {
                        let texto = tx.t("col-imp-abrir");
                        let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 32.0 * e;
                        pz.boton(
                            RectF {
                                x: pila.x + 12.0 * e,
                                y: pila.y,
                                ancho: w,
                                alto: 36.0 * e,
                            },
                            None,
                            &texto,
                            encima(AccionEncima::AbrirImportada(id.clone())),
                            Estilo::Primario,
                        );
                        pila.y += 48.0 * e;
                    }
                }
            }
            Fase::Previa => self.pintar_previa(pila, imp),
        }
    }

    fn pintar_previa(&self, pila: &mut Pila, imp: &Importacion) {
        let pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        let (Some(leida), Some(previa)) = (&imp.leida, &imp.previa) else {
            return;
        };
        pila.nota(&imp.nombre);
        if leida.coleccion.is_some() {
            pila.nota(&tx.t("col-imp-restaurar"));
        }
        if imp.destino.is_none() {
            pila.titulo(&tx.t("col-imp-nombre"));
            let r = pila.r(36.0);
            self.campo(
                pz,
                RectF {
                    x: r.x + 12.0 * e,
                    ancho: r.ancho - 24.0 * e,
                    ..r
                },
                Campo::NombreImportacion,
                &tx.t("col-imp-nombre"),
            );
            pila.y += 44.0 * e;
        }
        if leida.coleccion.is_some() {
            return;
        }
        // Las opciones de lectura: cabecera, separador y codificacion (CSV),
        // hoja (libro).
        pila.fila(
            &tx.t("col-imp-cabecera"),
            None,
            imp.opciones.con_cabecera,
            encima(AccionEncima::Cabecera(!imp.opciones.con_cabecera)),
        );
        if let Some(sep) = leida.separador {
            let nombres = [
                (',', "col-imp-sep-coma"),
                (';', "col-imp-sep-punto-coma"),
                ('\t', "col-imp-sep-tab"),
                ('|', "col-imp-sep-barra"),
            ];
            let puesto = nombres
                .iter()
                .find(|(c, _)| *c == sep)
                .map_or("col-imp-sep-coma", |x| x.1);
            let opciones = nombres
                .iter()
                .map(|(c, k)| OpcionDeMenu {
                    texto: tx.t(k),
                    marcada: *c == sep,
                    accion: encima(AccionEncima::Separador(*c)),
                })
                .collect();
            desplegable(pila, &tx.t("col-imp-separador"), &tx.t(puesto), opciones);
        }
        if let Some(cod) = leida.codificacion {
            let opciones = [
                Codificacion::Utf8,
                Codificacion::Utf16Le,
                Codificacion::Utf16Be,
                Codificacion::Windows1252,
            ]
            .iter()
            .map(|c| OpcionDeMenu {
                texto: c.etiqueta().to_string(),
                marcada: *c == cod,
                accion: encima(AccionEncima::Codificacion(*c)),
            })
            .collect();
            desplegable(
                pila,
                &tx.t("col-imp-codificacion"),
                cod.etiqueta(),
                opciones,
            );
        }
        if leida.hojas.len() > 1 {
            let opciones = leida
                .hojas
                .iter()
                .enumerate()
                .map(|(i, h)| OpcionDeMenu {
                    texto: h.clone(),
                    marcada: i == leida.hoja,
                    accion: encima(AccionEncima::HojaDelLibro(i)),
                })
                .collect();
            desplegable(
                pila,
                &tx.t("col-imp-hoja"),
                &leida.hojas[leida.hoja],
                opciones,
            );
        }
        // Las columnas: lo detectado, unos ejemplos y su destino.
        pila.titulo(&tx.t("col-imp-columnas"));
        let vivas: Vec<&Propiedad> = imp.base.as_ref().map(|b| b.vivas()).unwrap_or_default();
        for (i, c) in previa.columnas.iter().enumerate() {
            let destino = imp.destinos.get(i).cloned().unwrap_or(Destino::Ignorar);
            let texto_destino = |d: &Destino| match d {
                Destino::Nueva { tipo, .. } => {
                    con(tx, "col-imp-nueva", &[t(&tx.t(textos::tipo_prop(*tipo)))])
                }
                Destino::Existente(p) => {
                    let nombre = imp
                        .base
                        .as_ref()
                        .and_then(|b| b.propiedad(p))
                        .map(|p| p.nombre.clone())
                        .unwrap_or_default();
                    con(tx, "col-imp-existente", &[t(&nombre)])
                }
                Destino::Ignorar => tx.t("col-imp-ignorar"),
            };
            let detectado = con(
                tx,
                "col-imp-detectado",
                &[t(&tx.t(textos::tipo_prop(c.tipo_sugerido)))],
            );
            let ejemplos: Vec<String> = c
                .ejemplos
                .iter()
                .take(3)
                .map(|s| s.replace('\n', " ").chars().take(24).collect())
                .collect();
            pz.p.texto_linea(
                &c.nombre,
                pila.x + 12.0 * e,
                pila.y + 4.0 * e,
                14.0 * e,
                pila.ancho * 0.5,
                pz.t.texto,
            );
            pz.p.texto_linea(
                &format!(
                    "{detectado} · {}",
                    con(tx, "col-imp-ejemplos", &[t(&ejemplos.join(" · "))])
                ),
                pila.x + 12.0 * e,
                pila.y + 24.0 * e,
                11.0 * e,
                pila.ancho * 0.5 - 16.0 * e,
                pz.t.apagado,
            );
            let mut opciones: Vec<OpcionDeMenu> = TipoProp::TODOS
                .iter()
                .filter(|tp| !tp.es_calculado())
                .map(|tp| {
                    let d = Destino::Nueva {
                        nombre: c.nombre.clone(),
                        tipo: *tp,
                    };
                    OpcionDeMenu {
                        texto: texto_destino(&d),
                        marcada: d == destino,
                        accion: encima(AccionEncima::Destino(i, d)),
                    }
                })
                .collect();
            for p in vivas.iter().filter(|p| !p.tipo.es_calculado()) {
                let d = Destino::Existente(p.id.clone());
                opciones.push(OpcionDeMenu {
                    texto: texto_destino(&d),
                    marcada: d == destino,
                    accion: encima(AccionEncima::Destino(i, d)),
                });
            }
            opciones.push(OpcionDeMenu {
                texto: tx.t("col-imp-ignorar"),
                marcada: destino == Destino::Ignorar,
                accion: encima(AccionEncima::Destino(i, Destino::Ignorar)),
            });
            let r = RectF {
                x: pila.x + pila.ancho * 0.5,
                y: pila.y + 4.0 * e,
                ancho: pila.ancho * 0.5 - 12.0 * e,
                alto: 36.0 * e,
            };
            boton_desplegable(pz, r, &texto_destino(&destino), opciones);
            pila.y += 48.0 * e;
        }
        // La columna clave.
        let ninguna = tx.t("col-imp-clave-ninguna");
        let puesta = imp
            .clave
            .and_then(|i| previa.columnas.get(i))
            .map_or(ninguna.clone(), |c| c.nombre.clone());
        let mut opciones = vec![OpcionDeMenu {
            texto: ninguna,
            marcada: imp.clave.is_none(),
            accion: encima(AccionEncima::Clave(None)),
        }];
        for (i, c) in previa.columnas.iter().enumerate() {
            if imp.destinos.get(i) != Some(&Destino::Ignorar) {
                opciones.push(OpcionDeMenu {
                    texto: c.nombre.clone(),
                    marcada: imp.clave == Some(i),
                    accion: encima(AccionEncima::Clave(Some(i))),
                });
            }
        }
        desplegable(pila, &tx.t("col-imp-clave"), &puesta, opciones);
        pila.nota(&tx.t("col-imp-clave-ayuda"));
        // La vista previa: las primeras filas.
        pila.titulo(&format!(
            "{} · {}",
            tx.t("col-imp-vista-previa"),
            con(tx, "col-n-filas", &[n(previa.total)])
        ));
        let columnas = previa.columnas.len().max(1);
        let w = ((pila.ancho - 24.0 * e) / columnas as f32).max(60.0 * e);
        let fila = |pila: &mut Pila, celdas: &[String], cabecera: bool| {
            let alto = 26.0 * e;
            if cabecera {
                pz.p.rellenar_redondeado(pila.r(26.0), 6.0 * e, pz.t.buscador);
            }
            for (j, s) in celdas.iter().enumerate().take(columnas) {
                let x = pila.x + 12.0 * e + j as f32 * w;
                if x > pila.x + pila.ancho {
                    break;
                }
                pz.p.texto_linea(
                    &s.replace('\n', " "),
                    x,
                    pila.y + 5.0 * e,
                    12.0 * e,
                    w - 8.0 * e,
                    if cabecera { pz.t.texto } else { pz.t.apagado },
                );
            }
            pila.y += alto;
        };
        let cab: Vec<String> = previa.columnas.iter().map(|c| c.nombre.clone()).collect();
        fila(pila, &cab, true);
        for f in &previa.filas {
            fila(pila, f, false);
        }
    }

    fn pintar_exportar(&self, pila: &mut Pila, entera: bool) {
        let pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        let est = &c.estado;
        let n_vista = est.resultado().coinciden;
        let n_todas = est.filas().tamano();
        let hay_vista = est.vista().is_some();
        if hay_vista {
            pila.fila(
                &con(
                    tx,
                    "col-exp-vista",
                    &[t(&con(tx, "col-n-filas", &[n(n_vista)]))],
                ),
                None,
                !entera,
                encima(AccionEncima::Entera(false)),
            );
        }
        pila.fila(
            &con(
                tx,
                "col-exp-entera",
                &[t(&con(tx, "col-n-filas", &[n(n_todas)]))],
            ),
            None,
            entera || !hay_vista,
            encima(AccionEncima::Entera(true)),
        );
        pila.y += 8.0 * e;
        let del_sistema = est.base().is_none_or(|b| b.id.es_del_sistema());
        let tabla = (!del_sistema).then(|| {
            (
                &mi::TABLE_CHART,
                tx.t("col-exp-tabla"),
                tx.t("col-exp-tabla-det"),
                FormatoDeExportar::Tabla,
            )
        });
        for (icono, titulo, detalle, f) in [
            (
                &mi::LIST,
                "CSV".to_string(),
                tx.t("col-exp-csv-det"),
                FormatoDeExportar::Csv,
            ),
            (
                &mi::GRID_ON,
                "Excel (XLSX)".to_string(),
                tx.t("col-exp-xlsx-det"),
                FormatoDeExportar::Xlsx,
            ),
            (
                &mi::DESCRIPTION,
                "Markdown".to_string(),
                tx.t("col-exp-md-det"),
                FormatoDeExportar::Markdown,
            ),
            (
                &mi::CONTENT_COPY,
                tx.t("col-exp-json"),
                tx.t("col-exp-json-det"),
                FormatoDeExportar::Json,
            ),
        ]
        .into_iter()
        .chain(tabla)
        {
            let r = pila.r(56.0);
            pz.fila_grande(
                r,
                icono,
                &titulo,
                Some(&detalle),
                encima(AccionEncima::Exportar(f)),
            );
            pila.y += r.alto + 4.0 * e;
        }
    }
}

/// Un desplegable con su nombre a la izquierda.
fn desplegable(pila: &mut Pila, nombre: &str, valor: &str, opciones: Vec<OpcionDeMenu>) {
    let pz = pila.pz;
    let e = pz.e;
    let r = pila.r(40.0);
    pz.texto_centrado(
        nombre,
        r.x + 12.0 * e,
        r,
        13.0 * e,
        r.ancho * 0.5 - 16.0 * e,
        pz.t.texto,
    );
    boton_desplegable(
        pz,
        RectF {
            x: r.x + r.ancho * 0.5,
            y: r.y + 2.0 * e,
            ancho: r.ancho * 0.5 - 12.0 * e,
            alto: 36.0 * e,
        },
        valor,
        opciones,
    );
    pila.y += r.alto + 4.0 * e;
}

pub(super) fn boton_desplegable(pz: &Pz, r: RectF, texto: &str, opciones: Vec<OpcionDeMenu>) {
    let e = pz.e;
    let fondo = if pz.sobre(r) {
        pz.t.fila_sobre
    } else {
        pz.t.buscador
    };
    pz.p.rellenar_redondeado(r, 8.0 * e, fondo);
    let lado = 16.0 * e;
    pz.texto_centrado(
        texto,
        r.x + 10.0 * e,
        r,
        13.0 * e,
        r.ancho - lado - 20.0 * e,
        pz.t.texto,
    );
    pz.p.icono(
        &mi::KEYBOARD_ARROW_DOWN,
        RectF {
            x: r.x + r.ancho - lado - 8.0 * e,
            y: r.y + (r.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        pz.t.apagado,
    );
    pz.zona(r, Accion::Menu(opciones));
}
