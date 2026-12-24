//! **La IA de Colecciones en la Mesa** (PT10, `bases/ia/ui/*.kt` de
//! Android): crear filas desde una foto, un PDF o un texto, o rellenar las
//! propiedades vacias de unas filas, **con vista previa, edicion y
//! confirmacion**. Lo de pedir y validar es `pindesk_bases::ia`; el servicio,
//! `super::ia_linux::filas_de_coleccion::ProveedorConMotor` con el motor elegido
//! en Ajustes › Asistente.
//!
//! - Se pide en otro hilo (la red bloquea); la Mesa recoge la respuesta en
//!   [`Mesa::recoger`] y mientras tanto pide repintar.
//! - Nada se escribe hasta «Crear»/«Rellenar»: un solo lote por la puerta de
//!   la pantalla, que entra en deshacer como un paso.
//! - La foto o el PDF de origen se guarda entonces como mensaje del chat de
//!   la coleccion ([`GuardaEnElChat`]) y se enlaza a cada fila.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};

use pindesk_bases::ia::{
    AsistenteDeFilas, AvisoDeIa, CodigoDeFalloIa, Disponibilidad, EdicionDePropuesta,
    EnlaceDeOrigen, EnlaceSoloDeMensajes, EsquemaParaIa, EstadoDeValor, FalloDeIa, GuardaDeOrigen,
    ModoIa, Origen, Propuesta, ResumenDeOrigen, TipoDeOrigen, TitulosDeRelacion,
};
use pindesk_bases::modelo::*;
use pindesk_bases::servicios::CodigoDeValidacion;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::conectores::{AccionEncima, Encima, PedidoAVentana};
use super::hojas::Pila;
use super::textos::{con, con_n, t};
use super::{Accion, Campo, Estilo, Mesa, mi};

/// En que paso va la pantalla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Paso {
    Origen,
    Pensando,
    Revisar,
}

/// De donde salen los datos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum Fuente {
    Foto,
    Pdf,
    Texto,
}

type Respuesta = Result<Propuesta, FalloDeIa>;

/// **El estado de la pantalla de IA** (`EstadoDeIa.kt`).
pub(super) struct EstadoIa {
    pub base: IdBase,
    /// Las filas que se rellenan (vacio: crear filas nuevas).
    pub rellenar: Vec<IdFila>,
    pub paso: Paso,
    pub fuente: Option<Fuente>,
    pub origen: Option<Origen>,
    pub propuesta: Option<Propuesta>,
    pub fallo: Option<CodigoDeFalloIa>,
    pub disponibilidad: Disponibilidad,
    /// La propiedad que se edita en la vista previa: (fila propuesta, prop).
    pub editando: Option<(usize, IdProp)>,
    origen_usado: Option<Origen>,
    recibir: Option<mpsc::Receiver<Respuesta>>,
    cancelado: Option<Arc<AtomicBool>>,
}

impl EstadoIa {
    fn crear(&self) -> bool {
        self.rellenar.is_empty()
    }

    fn servicio(&self) -> String {
        match &self.disponibilidad {
            Disponibilidad::Lista(n) => n.clone(),
            _ => self
                .propuesta
                .as_ref()
                .map(|p| p.proveedor.clone())
                .unwrap_or_default(),
        }
    }

    pub fn pensando(&self) -> bool {
        self.recibir.is_some()
    }
}

/// El proveedor elegido en los ajustes y si se puede usar ahora.
fn proveedor_elegido(raiz: Option<&Path>) -> super::ia_linux::nube::Proveedor {
    match raiz {
        Some(r) => super::nube::eleccion_reciente(r),
        None => super::ia_linux::nube::Proveedor::Claude,
    }
}

fn disponibilidad(raiz: Option<&Path>) -> Disponibilidad {
    let p = proveedor_elegido(raiz);
    let nombre = super::nube::nombre_corto(p).to_string();
    if super::sin_red() {
        return Disponibilidad::SinConexion;
    }
    match super::nube::motor(p, false) {
        Ok(_) => Disponibilidad::Lista(nombre),
        Err(_) => Disponibilidad::SinClave(nombre),
    }
}

/// Los mensajes se apuntan de uno en uno, desde este hilo o desde otro: cada
/// uno lleva el numero siguiente.
static APUNTANDO: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// **Guarda la foto o el PDF de origen como mensaje del chat de la
/// coleccion** (`GuardaEnElChat` de Android) y lo enlaza; lo que ya es un
/// mensaje, tal cual.
pub(super) struct GuardaEnElChat {
    pub raiz: PathBuf,
    pub aparato: String,
    pub almacen: Arc<dyn pindesk_almacen::AlmacenDeMensajes>,
}

impl GuardaEnElChat {
    /// El archivo `bytes` como mensaje nuevo del chat de `base`: su uid.
    pub(super) fn guardar(&self, base: &Base, nombre: &str, bytes: &[u8]) -> Option<String> {
        let chat = pindesk_almacen::colecciones::chat_de(base.id.as_str());
        let ruta =
            pindesk_proyecto::almacen::guardar_adjunto(&self.raiz, &chat, nombre, bytes).ok()?;
        self.apuntar(&chat, nombre, &ruta, bytes.len() as i64)?.uid
    }

    /// El mensaje de lo que se acaba de guardar en `ruta` (relativa).
    pub(super) fn apuntar(
        &self,
        chat: &str,
        nombre: &str,
        ruta: &str,
        bytes: i64,
    ) -> Option<pindesk_proyecto::cuaderno::Mensaje> {
        use pindesk_proyecto::cuaderno::{self, Mensaje, Sello};
        let _uno = APUNTANDO.lock().unwrap_or_else(|e| e.into_inner());
        let numero = self
            .almacen
            .del_chat(chat)
            .map(|v| v.iter().map(|m| m.numero).max().unwrap_or(0) + 1)
            .unwrap_or(1);
        let m = Mensaje::adjunto(
            cuaderno::clase_de_nombre(nombre),
            nombre,
            ruta,
            bytes,
            &Sello {
                cuando: super::reloj_ms(),
                numero,
                aparato: self.aparato.clone(),
                proyecto: chat.to_string(),
            },
        );
        m.uid.as_ref()?;
        let nuevo = m.clone();
        pindesk_almacen::contrato::transaccion(
            &*self.almacen,
            chat,
            pindesk_almacen::Espera::Duradera,
            |t| {
                t.anadir(vec![m]);
                Ok(())
            },
        )
        .ok()?;
        Some(nuevo)
    }
}

impl GuardaDeOrigen for GuardaEnElChat {
    fn enlazar(&mut self, origen: &Origen, base: &Base) -> EnlaceDeOrigen {
        let guardado = match origen {
            Origen::Foto {
                bytes,
                nombre,
                mime,
                mensaje: None,
            } => self.guardar(base, nombre, bytes).map(|uid| Origen::Foto {
                bytes: Vec::new(),
                mime: mime.clone(),
                nombre: nombre.clone(),
                mensaje: Some(uid),
            }),
            Origen::Pdf {
                bytes,
                nombre,
                paginas,
                mensaje: None,
                ..
            } => self.guardar(base, nombre, bytes).map(|uid| Origen::Pdf {
                bytes: Vec::new(),
                nombre: nombre.clone(),
                texto: None,
                paginas: *paginas,
                hojas: Vec::new(),
                mensaje: Some(uid),
            }),
            _ => None,
        };
        EnlaceSoloDeMensajes.enlazar(guardado.as_ref().unwrap_or(origen), base)
    }
}

/// El texto del motivo de un valor que no vale.
fn motivo(c: Option<CodigoDeValidacion>) -> &'static str {
    match c {
        Some(
            CodigoDeValidacion::OpcionNoExiste
            | CodigoDeValidacion::OpcionBorrada
            | CodigoDeValidacion::DemasiadasOpciones,
        ) => "col-ia-motivo-opcion",
        Some(CodigoDeValidacion::NumeroNoValido | CodigoDeValidacion::DemasiadasCifras) => {
            "col-ia-motivo-numero"
        }
        Some(CodigoDeValidacion::TituloDemasiadoLargo | CodigoDeValidacion::DemasiadoTexto) => {
            "col-ia-motivo-largo"
        }
        _ => "col-ia-motivo-formato",
    }
}

fn clave_de_fallo(f: CodigoDeFalloIa) -> &'static str {
    match f {
        CodigoDeFalloIa::RespuestaIlegible => "col-ia-fallo-ilegible",
        CodigoDeFalloIa::SinFilas => "col-ia-fallo-sin-filas",
        CodigoDeFalloIa::OrigenIlegible => "col-ia-fallo-origen",
        CodigoDeFalloIa::NadaQueRellenar => "col-ia-fallo-nada",
        CodigoDeFalloIa::SinConexion => "col-ia-sin-conexion-expl",
        CodigoDeFalloIa::SoloLectura => "col-ia-solo-lectura-expl",
        _ => "col-ia-fallo-servicio",
    }
}

/// El nombre del origen para los textos («Leyendo «acta.pdf»…»).
fn nombre_de(r: &ResumenDeOrigen, tx: &Catalogo) -> String {
    if r.tipo == TipoDeOrigen::Texto && r.mensajes > 0 {
        con(tx, "col-ia-mensajes-de", &[t(&r.nombre)])
    } else {
        r.nombre.clone()
    }
}

fn accion(a: AccionDeIa) -> Accion {
    Accion::Encima(Box::new(AccionEncima::Ia(a)))
}

/// Lo que se hace en la pantalla de IA.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum AccionDeIa {
    Fuente(Fuente),
    ElegirArchivo,
    PegarTexto,
    QuitarOrigen,
    Proponer,
    Cancelar,
    VolverAlOrigen,
    Descartar(usize, bool),
    Editar(usize, IdProp),
    Quitar(usize, IdProp),
    Confirmar,
}

impl Mesa {
    /// Abre la pantalla de IA de la coleccion abierta: crear filas o (con
    /// `rellenar`) rellenar las elegidas o las visibles con algo vacio.
    pub(super) fn abrir_ia(&mut self, rellenar: bool) {
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        let filas = if rellenar {
            filas_a_rellenar(&c.estado, 25)
        } else {
            Vec::new()
        };
        if rellenar && filas.is_empty() {
            return;
        }
        self.encima = Some(Encima::Ia(Box::new(EstadoIa {
            base: c.estado.id.clone(),
            rellenar: filas,
            paso: Paso::Origen,
            fuente: None,
            origen: None,
            propuesta: None,
            fallo: None,
            disponibilidad: disponibilidad(self.raiz.as_deref()),
            editando: None,
            origen_usado: None,
            recibir: None,
            cancelado: None,
        })));
        self.encima_scroll = 0.0;
        self.caja(&Campo::TextoIa).vaciar();
    }

    /// Lo elegido en el «Abrir» para la IA: una imagen o un PDF (o un texto).
    pub(super) fn origen_elegido(&mut self, ruta: &Path) {
        let Some(Encima::Ia(ia)) = self.encima.as_mut() else {
            return;
        };
        let nombre = ruta
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ext = ruta
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let Ok(bytes) = std::fs::read(ruta) else {
            ia.fallo = Some(CodigoDeFalloIa::OrigenIlegible);
            return;
        };
        ia.fallo = None;
        ia.origen = Some(match ext.as_str() {
            "pdf" => {
                let textos = pindesk_pdf_rapido::textos(ruta, 50);
                Origen::Pdf {
                    bytes,
                    nombre,
                    paginas: textos.as_ref().map(|v| v.len() as u32),
                    texto: textos.map(|v| v.join("\n\n")),
                    hojas: Vec::new(),
                    mensaje: None,
                }
            }
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" => Origen::Foto {
                mime: match ext.as_str() {
                    "jpg" | "jpeg" => "image/jpeg".into(),
                    e => format!("image/{e}"),
                },
                bytes,
                nombre,
                mensaje: None,
            },
            _ => {
                let texto = pindesk_bases::conectores::texto_de_archivo::leer(&bytes, None).texto;
                Origen::Texto {
                    texto,
                    nombre,
                    mensajes: Vec::new(),
                }
            }
        });
    }

    pub(super) fn hacer_ia(&mut self, a: AccionDeIa, textos: &Catalogo) {
        let texto_campo = self.texto_de(&Campo::TextoIa);
        let Some(Encima::Ia(ia)) = self.encima.as_mut() else {
            return;
        };
        match a {
            AccionDeIa::Fuente(f) => {
                if ia.fuente != Some(f) {
                    ia.origen = None;
                    ia.fallo = None;
                }
                ia.fuente = Some(f);
                if f == Fuente::Texto {
                    self.foco_campo = Some(Campo::TextoIa);
                }
            }
            AccionDeIa::ElegirArchivo => self.pedido = Some(PedidoAVentana::ElegirArchivo),
            AccionDeIa::PegarTexto => {
                if let Some(s) = super::leer_texto().filter(|s| !s.trim().is_empty()) {
                    ia.origen = Some(origen_de_texto(&s));
                    ia.fallo = None;
                }
            }
            AccionDeIa::QuitarOrigen => {
                ia.origen = None;
                ia.fallo = None;
            }
            AccionDeIa::Proponer => {
                if ia.origen.is_none()
                    && ia.fuente == Some(Fuente::Texto)
                    && !texto_campo.trim().is_empty()
                {
                    ia.origen = Some(origen_de_texto(&texto_campo));
                }
                self.proponer();
            }
            AccionDeIa::Cancelar => {
                if let Some(c) = ia.cancelado.take() {
                    c.store(true, Ordering::SeqCst);
                }
                ia.recibir = None;
                ia.paso = Paso::Origen;
            }
            AccionDeIa::VolverAlOrigen => {
                ia.propuesta = None;
                ia.editando = None;
                ia.paso = Paso::Origen;
            }
            AccionDeIa::Descartar(clave, descartada) => {
                ia.propuesta = ia
                    .propuesta
                    .as_ref()
                    .map(|p| EdicionDePropuesta::descartar(p, clave, descartada));
            }
            AccionDeIa::Editar(clave, prop) => {
                let texto = ia
                    .propuesta
                    .as_ref()
                    .and_then(|p| p.filas.iter().find(|f| f.clave == clave))
                    .and_then(|f| f.valor(&prop))
                    .map(|v| v.crudo.clone())
                    .unwrap_or_default();
                ia.editando = Some((clave, prop));
                self.foco_campo = Some(Campo::ValorIa);
                let caja = self.caja(&Campo::ValorIa);
                caja.poner_texto(&texto);
                caja.elegir_todo();
            }
            AccionDeIa::Quitar(clave, prop) => {
                ia.propuesta = ia
                    .propuesta
                    .as_ref()
                    .map(|p| EdicionDePropuesta::poner(p, clave, &prop, None));
                ia.editando = None;
            }
            AccionDeIa::Confirmar => self.confirmar_ia(textos),
        }
    }

    /// Lo escrito en el campo de un valor de la vista previa (Enter).
    pub(super) fn escribir_valor_ia(&mut self, textos: &Catalogo) {
        let texto = self.texto_de(&Campo::ValorIa);
        let _ = textos;
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        let Some(base) = c.estado.base().cloned() else {
            return;
        };
        let relaciones = self.titulos_de_relacion(&base);
        let idioma = self.idioma;
        let Some(Encima::Ia(ia)) = self.encima.as_mut() else {
            return;
        };
        let Some((clave, prop)) = ia.editando.take() else {
            return;
        };
        let Some(campo) = base.propiedad(&prop).cloned() else {
            return;
        };
        let asis = asistente_local(idioma);
        let interprete = asis.interprete_de(&base, relaciones);
        ia.propuesta = ia
            .propuesta
            .as_ref()
            .map(|p| EdicionDePropuesta::escribir(p, clave, &texto, &interprete, &campo));
    }

    /// Los titulos de las filas de las colecciones a las que apuntan las
    /// relaciones de `base` (para rellenar una relacion por su titulo).
    fn titulos_de_relacion(&self, base: &Base) -> TitulosDeRelacion {
        let mut destinos: Vec<IdBase> = base
            .vivas()
            .iter()
            .filter_map(|p| match &p.config {
                ConfigProp::Relacion { destino, .. } => Some(destino.clone()),
                _ => None,
            })
            .collect();
        destinos.dedup();
        if destinos.is_empty() {
            return TitulosDeRelacion::ninguna();
        }
        let repo = self.repo.borrow();
        TitulosDeRelacion::new(
            destinos
                .into_iter()
                .filter_map(|d| {
                    let b = repo.base(&d)?;
                    let titulo = b.titulo()?.id.clone();
                    let filas = repo.filas(&d);
                    let l = filas
                        .ids()
                        .into_iter()
                        .filter_map(|id| {
                            let f = filas.fila(&id)?;
                            match f.valores.get(&titulo) {
                                Some(Valor::Texto(s)) => Some((s.clone(), id)),
                                _ => None,
                            }
                        })
                        .collect();
                    Some((d, l))
                })
                .collect(),
        )
    }

    /// Pide la propuesta en otro hilo. No escribe nada.
    fn proponer(&mut self) {
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        let Some(base) = c.estado.base().cloned() else {
            return;
        };
        let solo = c.estado.solo_lectura();
        let filas: Vec<Fila> = match self.encima.as_ref() {
            Some(Encima::Ia(ia)) => ia
                .rellenar
                .iter()
                .filter_map(|id| c.estado.filas().fila(id).cloned())
                .collect(),
            _ => return,
        };
        let relaciones = self.titulos_de_relacion(&base);
        let raiz = self.raiz.clone();
        let idioma = self.idioma;
        let Some(Encima::Ia(ia)) = self.encima.as_mut() else {
            return;
        };
        if ia.crear() && ia.origen.is_none() {
            return;
        }
        let modo = if ia.crear() {
            ModoIa::Crear
        } else {
            ModoIa::Rellenar(filas)
        };
        ia.disponibilidad = disponibilidad(raiz.as_deref());
        let disp = ia.disponibilidad.clone();
        let p = proveedor_elegido(raiz.as_deref());
        let motor = super::nube::motor(p, false).ok();
        let lee_pdf = p == super::ia_linux::nube::Proveedor::Claude;
        let proveedor = super::ia_linux::filas_de_coleccion::ProveedorConMotor::new(
            move || motor.clone(),
            move || disp.clone(),
            lee_pdf,
        );
        ia.cancelado = Some(proveedor.cancelador());
        let origen = ia.origen.clone();
        ia.origen_usado = origen.clone();
        ia.fallo = None;
        ia.paso = Paso::Pensando;
        let (tx, rx) = mpsc::channel();
        ia.recibir = Some(rx);
        let hoy = super::ahora_local().fecha;
        let zona = super::zona_id();
        let lanzado = std::thread::Builder::new()
            .name("ia-de-colecciones".into())
            .spawn(move || {
                let mut asis = AsistenteDeFilas::new(Box::new(proveedor), hoy, &zona);
                asis =
                    asis.con_formateador(pindesk_store::textos_formato::formateador_para(idioma));
                let interprete = asis.interprete_de(&base, relaciones.clone());
                let r = asis.proponer(
                    &base,
                    &modo,
                    origen.as_ref(),
                    solo,
                    &relaciones,
                    &interprete,
                );
                let _ = tx.send(r);
            });
        if lanzado.is_err() {
            ia.recibir = None;
            ia.paso = Paso::Origen;
            ia.fallo = Some(CodigoDeFalloIa::Servicio);
        }
    }

    /// **Recoge la respuesta de la IA** si llego (lo llama el bucle de la
    /// ventana en cada vuelta) y lo que acabo en otro hilo. Devuelve si hay
    /// que repintar.
    pub(in super::super) fn recoger(&mut self, textos: &Catalogo) -> bool {
        let algo = self.recoger_lo_de_fondo(textos) | self.recoger_consultas(textos);
        let Some(Encima::Ia(ia)) = self.encima.as_mut() else {
            return algo;
        };
        let Some(rx) = ia.recibir.as_ref() else {
            return algo;
        };
        let r = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return algo,
            Err(mpsc::TryRecvError::Disconnected) => Err(FalloDeIa::de(CodigoDeFalloIa::Servicio)),
        };
        ia.recibir = None;
        ia.cancelado = None;
        match r {
            Ok(p) => {
                ia.propuesta = Some(p);
                ia.editando = None;
                ia.paso = Paso::Revisar;
            }
            Err(f) => {
                if matches!(
                    f.codigo,
                    CodigoDeFalloIa::SinConexion | CodigoDeFalloIa::SinClave
                ) {
                    ia.disponibilidad = disponibilidad(self.raiz.as_deref());
                }
                ia.fallo = Some(f.codigo);
                ia.paso = Paso::Origen;
            }
        }
        self.encima_scroll = 0.0;
        true
    }

    /// **Escribe lo confirmado** (lo unico que escribe): guarda el origen y
    /// aplica un solo lote por la puerta de la pantalla.
    fn confirmar_ia(&mut self, textos: &Catalogo) {
        let guarda: Box<dyn GuardaDeOrigen> = match (&self.raiz, &self.almacen) {
            (Some(raiz), Some(almacen)) => Box::new(GuardaEnElChat {
                raiz: raiz.clone(),
                aparato: self.aparato.clone(),
                almacen: almacen.clone(),
            }),
            _ => Box::new(EnlaceSoloDeMensajes),
        };
        let idioma = self.idioma;
        let Some(Encima::Ia(ia)) = self.encima.as_ref() else {
            return;
        };
        let Some(p) = ia.propuesta.clone() else {
            return;
        };
        if p.por_escribir() == 0 || ia.paso != Paso::Revisar {
            return;
        }
        let origen = ia.origen_usado.clone();
        let crear = ia.crear();
        let base_ia = ia.base.clone();
        let Some(c) = self.coleccion.as_mut().filter(|c| c.estado.id == base_ia) else {
            return;
        };
        let Some(base) = c.estado.base().cloned() else {
            return;
        };
        let pie = origen.as_ref().map(|o| {
            let nombre = nombre_de(&o.resumen(), textos);
            con(
                textos,
                if crear {
                    "col-ia-pie"
                } else {
                    "col-ia-pie-rellenada"
                },
                &[t(&nombre)],
            )
        });
        let mut asis = asistente_local(idioma).con_guarda(guarda);
        let actuales = c.estado.filas().clone();
        let estado = &mut c.estado;
        let n = asis.confirmar(
            &p,
            &base,
            origen.as_ref(),
            pie.as_deref(),
            Some(&|id: &IdFila| actuales.fila(id).cloned()),
            &mut |op| estado.aplicar(op.clone()).is_some(),
        );
        if n == 0 {
            c.estado.olvidar_error();
            if let Some(Encima::Ia(ia)) = self.encima.as_mut() {
                ia.fallo = Some(CodigoDeFalloIa::Servicio);
            }
            return;
        }
        c.estado.olvidar_hecho();
        let _ = self.repo.borrow_mut().tomar_cambios();
        self.encima = None;
        self.foco_campo = None;
        self.aviso = Some(super::Aviso {
            texto: con_n(
                textos,
                if crear {
                    "col-ia-hecho-creadas"
                } else {
                    "col-ia-hecho-rellenadas"
                },
                n,
            ),
            deshacer: true,
            inversa: None,
            desde: std::time::Instant::now(),
        });
    }

    // ─────────────────────────────── Pintar ───────────────────────────────

    pub(super) fn titulo_ia(&self, tx: &Catalogo, ia: &EstadoIa) -> String {
        match (ia.paso, ia.crear()) {
            (Paso::Revisar, true) => tx.t("col-ia-revisar"),
            (Paso::Revisar, false) => tx.t("col-ia-revisar-rellenar"),
            (_, true) => tx.t("col-ia-crear"),
            (_, false) => tx.t("col-ia-titulo-rellenar"),
        }
    }

    pub(super) fn pintar_ia(&self, pila: &mut Pila, ia: &EstadoIa) {
        let pz = pila.pz;
        let tx = pz.tx;
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        // La linea de debajo del titulo: la coleccion y el servicio, o
        // cuanto se propone.
        let sub = match (&ia.propuesta, ia.paso) {
            (Some(p), Paso::Revisar) if p.rellenar => {
                con_n(tx, "col-ia-n-valores-propuestos", p.por_escribir())
            }
            (Some(p), Paso::Revisar) => con_n(tx, "col-ia-n-propuestas", p.filas.len()),
            _ if !ia.servicio().is_empty() => con(
                tx,
                "col-ia-con",
                &[
                    t(&c.estado
                        .base()
                        .map(|b| b.nombre.clone())
                        .unwrap_or_default()),
                    t(&ia.servicio()),
                ],
            ),
            _ => String::new(),
        };
        if !sub.is_empty() {
            pila.nota(&sub);
        }
        match ia.paso {
            Paso::Origen => self.pintar_ia_origen(pila, ia),
            Paso::Pensando => {
                let nombre = ia
                    .origen_usado
                    .as_ref()
                    .map(|o| nombre_de(&o.resumen(), tx))
                    .unwrap_or_else(|| {
                        c.estado
                            .base()
                            .map(|b| b.nombre.clone())
                            .unwrap_or_default()
                    });
                pila.titulo(&con(tx, "col-ia-leyendo", &[t(&nombre), t(&ia.servicio())]));
            }
            Paso::Revisar => {
                if let Some(p) = &ia.propuesta {
                    self.pintar_ia_revisar(pila, ia, p);
                }
            }
        }
    }

    fn pintar_ia_origen(&self, pila: &mut Pila, ia: &EstadoIa) {
        let pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        let solo = self
            .coleccion
            .as_ref()
            .is_some_and(|c| c.estado.solo_lectura());
        // El aviso de disponibilidad: sin conexion, sin clave, solo lectura.
        let aviso = if solo {
            Some(tx.t("col-ia-solo-lectura-expl"))
        } else {
            match &ia.disponibilidad {
                Disponibilidad::SinConexion => Some(format!(
                    "{} · {}",
                    tx.t("col-ia-sin-conexion"),
                    tx.t("col-ia-sin-conexion-expl")
                )),
                Disponibilidad::SinClave(n) => Some(format!(
                    "{} · {}",
                    tx.t("col-ia-sin-clave"),
                    con(tx, "col-ia-sin-clave-expl", &[t(n)])
                )),
                Disponibilidad::Lista(_) => None,
            }
        };
        let puede = aviso.is_none();
        if let Some(a) = aviso {
            pila.nota(&a);
        }
        if let Some(f) = ia.fallo {
            pila.nota(&tx.t(clave_de_fallo(f)));
        }
        if !ia.crear() {
            pila.fila(
                &con_n(tx, "col-ia-rellenar-filas", ia.rellenar.len()),
                Some(&tx.t("col-ia-rellenar-info")),
                false,
                Accion::Nada,
            );
        }
        pila.titulo(&tx.t("col-ia-origen-pregunta"));
        for (f, icono, titulo, sub) in [
            (
                Fuente::Foto,
                &mi::PHOTO_CAMERA,
                "col-ia-foto",
                "col-ia-foto-sub",
            ),
            (
                Fuente::Pdf,
                &mi::DESCRIPTION,
                "col-ia-pdf",
                "col-ia-pdf-sub",
            ),
            (
                Fuente::Texto,
                &mi::FORUM,
                "col-ia-texto",
                "col-ia-texto-sub",
            ),
        ] {
            let r = pila.r(56.0);
            if ia.fuente == Some(f) {
                pz.p.rellenar_redondeado(r, 10.0 * e, pz.t.fila_elegida);
            }
            pz.fila_grande(
                r,
                icono,
                &tx.t(titulo),
                Some(&tx.t(sub)),
                if puede {
                    accion(AccionDeIa::Fuente(f))
                } else {
                    Accion::Nada
                },
            );
            pila.y += r.alto + 2.0 * e;
            if ia.fuente != Some(f) || !puede {
                continue;
            }
            // Lo de la fuente elegida: el origen cargado, o como cargarlo.
            if let Some(o) = &ia.origen {
                let r = o.resumen();
                pila.fila(
                    &nombre_de(&r, tx),
                    None,
                    true,
                    accion(AccionDeIa::QuitarOrigen),
                );
                let w = pz.p.medir_texto(&tx.t("col-ia-quitar-origen"), 13.0 * e).0 + 24.0 * e;
                pz.boton(
                    RectF {
                        x: pila.x + pila.ancho - w - 8.0 * e,
                        y: pila.y - 38.0 * e,
                        ancho: w,
                        alto: 32.0 * e,
                    },
                    None,
                    &tx.t("col-ia-quitar-origen"),
                    accion(AccionDeIa::QuitarOrigen),
                    Estilo::Plano,
                );
                continue;
            }
            let mut x = pila.x + 12.0 * e;
            let boton = |x: &mut f32, y: f32, icono, texto: String, a: Accion| {
                let w = pz.p.medir_texto(&texto, 13.0 * e).0 + 48.0 * e;
                pz.boton(
                    RectF {
                        x: *x,
                        y,
                        ancho: w,
                        alto: 34.0 * e,
                    },
                    Some(icono),
                    &texto,
                    a,
                    Estilo::Normal,
                );
                *x += w + 8.0 * e;
            };
            match f {
                Fuente::Foto => boton(
                    &mut x,
                    pila.y,
                    &mi::IMAGE,
                    tx.t("col-ia-elegir-imagen"),
                    accion(AccionDeIa::ElegirArchivo),
                ),
                Fuente::Pdf => boton(
                    &mut x,
                    pila.y,
                    &mi::DESCRIPTION,
                    tx.t("col-imp-elegir"),
                    accion(AccionDeIa::ElegirArchivo),
                ),
                Fuente::Texto => {
                    let r = pila.r(36.0);
                    self.campo(
                        pz,
                        RectF {
                            x: r.x + 12.0 * e,
                            ancho: r.ancho - 24.0 * e,
                            ..r
                        },
                        Campo::TextoIa,
                        &tx.t("col-ia-pegar"),
                    );
                    pila.y += 44.0 * e;
                    boton(
                        &mut x,
                        pila.y,
                        &mi::CONTENT_PASTE,
                        tx.t("col-pegar-seguir"),
                        accion(AccionDeIa::PegarTexto),
                    );
                }
            }
            pila.y += 44.0 * e;
        }
        pila.nota(&tx.t("col-ia-nada-sin-confirmar"));
    }

    fn pintar_ia_revisar(&self, pila: &mut Pila, ia: &EstadoIa, p: &Propuesta) {
        let pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        let Some(base) = c.estado.base() else {
            return;
        };
        if let Some(o) = &p.origen
            && !p.rellenar
        {
            pila.nota(&format!(
                "{} · {}",
                nombre_de(o, tx),
                tx.t("col-ia-se-enlazara")
            ));
        }
        for (a, n) in &p.avisos {
            let texto = match a {
                AvisoDeIa::RespuestaReparada => tx.t("col-ia-aviso-reparada"),
                AvisoDeIa::RespuestaCortada => tx.t("col-ia-aviso-cortada"),
                AvisoDeIa::FilasRecortadas => con_n(tx, "col-ia-aviso-recortadas", *n),
                AvisoDeIa::FilasNoValidas => con_n(tx, "col-ia-aviso-no-validas", *n),
                AvisoDeIa::ClavesDesconocidas => con_n(tx, "col-ia-aviso-ignoradas", *n),
                AvisoDeIa::FueraDeLoPedido => con_n(tx, "col-ia-aviso-fuera", *n),
            };
            pila.nota(&texto);
        }
        if let Some(f) = ia.fallo {
            pila.nota(&tx.t(clave_de_fallo(f)));
        }
        let campos = EsquemaParaIa::campos(base, false, &[]);
        let total = p.filas.len();
        for (i, f) in p.filas.iter().enumerate() {
            // La cabecera de la fila: «Fila 2 de 5», sus insignias y
            // «Descartar»/«Recuperar».
            let mut cab = con(
                tx,
                "col-ia-fila-n",
                &[t(&(i + 1).to_string()), t(&total.to_string())],
            );
            if !f.incluida {
                cab = format!("{cab} · {}", tx.t("col-ia-descartada"));
            } else {
                if f.convertidos() > 0 {
                    cab = format!(
                        "{cab} · {}",
                        con_n(tx, "col-ia-n-arreglados", f.convertidos())
                    );
                }
                if f.rechazados() > 0 {
                    cab = format!("{cab} · {}", con_n(tx, "col-ia-n-no-valen", f.rechazados()));
                }
            }
            pila.y += 4.0 * e;
            let r = pila.r(36.0);
            pz.p.rellenar_redondeado(r, 8.0 * e, pz.t.buscador);
            pz.texto_centrado(&cab, r.x + 12.0 * e, r, 13.0 * e, r.ancho * 0.6, pz.t.texto);
            let texto_boton = tx.t(if f.incluida {
                "col-ia-descartar"
            } else {
                "col-ia-recuperar"
            });
            let w = pz.p.medir_texto(&texto_boton, 13.0 * e).0 + 24.0 * e;
            pz.boton(
                RectF {
                    x: r.x + r.ancho - w - 4.0 * e,
                    y: r.y + 2.0 * e,
                    ancho: w,
                    alto: 32.0 * e,
                },
                None,
                &texto_boton,
                accion(AccionDeIa::Descartar(f.clave, f.incluida)),
                Estilo::Plano,
            );
            pila.y += r.alto + 2.0 * e;
            if !f.incluida {
                continue;
            }
            // Una linea por propiedad pedida: su nombre, el valor (pulsar
            // para editar) y la nota de lo arreglado o lo que no vale.
            for prop in campos
                .iter()
                .filter(|cp| !p.rellenar || f.valor(&cp.id).is_some())
            {
                let vp = f.valor(&prop.id);
                let editando = ia.editando.as_ref() == Some(&(f.clave, prop.id.clone()));
                let r = pila.r(36.0);
                pz.p.texto_linea(
                    &prop.nombre,
                    r.x + 12.0 * e,
                    r.y + 9.0 * e,
                    12.0 * e,
                    r.ancho * 0.3,
                    pz.t.apagado,
                );
                let caja = RectF {
                    x: r.x + r.ancho * 0.32,
                    y: r.y + 2.0 * e,
                    ancho: r.ancho * 0.68 - 44.0 * e,
                    alto: 32.0 * e,
                };
                if editando {
                    self.campo(pz, caja, Campo::ValorIa, &prop.nombre);
                } else {
                    let texto = match vp {
                        Some(v) if v.valido() => c.estado.texto_para_editar(prop, v.valor.as_ref()),
                        Some(v) => v.crudo.clone(),
                        None => tx.t("col-ia-vacio-tocar"),
                    };
                    let color = match vp {
                        Some(v) if v.estado == EstadoDeValor::Rechazado => super::celdas::ROJO,
                        Some(_) => pz.t.texto,
                        None => pz.t.apagado,
                    };
                    if pz.sobre(caja) {
                        pz.p.rellenar_redondeado(caja, 6.0 * e, pz.t.fila_sobre);
                    }
                    pz.texto_centrado(
                        &texto,
                        caja.x + 8.0 * e,
                        caja,
                        13.0 * e,
                        caja.ancho - 16.0 * e,
                        color,
                    );
                    pz.zona(caja, accion(AccionDeIa::Editar(f.clave, prop.id.clone())));
                }
                if vp.is_some() {
                    pz.boton_icono(
                        RectF {
                            x: r.x + r.ancho - 38.0 * e,
                            y: r.y + 2.0 * e,
                            ancho: 32.0 * e,
                            alto: 32.0 * e,
                        },
                        &mi::CLOSE,
                        accion(AccionDeIa::Quitar(f.clave, prop.id.clone())),
                        true,
                    );
                }
                pila.y += r.alto;
                let nota = match vp {
                    Some(v) if v.estado == EstadoDeValor::Convertido && !v.editado => {
                        Some(con(tx, "col-ia-arreglado", &[t(&recorte(&v.crudo))]))
                    }
                    Some(v) if v.estado == EstadoDeValor::Rechazado => Some(con(
                        tx,
                        "col-ia-no-vale",
                        &[t(&recorte(&v.crudo)), t(&tx.t(motivo(v.motivo)))],
                    )),
                    _ => None,
                };
                if let Some(nota) = nota {
                    pz.p.texto_linea(
                        &nota,
                        caja.x + 8.0 * e,
                        pila.y,
                        11.0 * e,
                        caja.ancho,
                        pz.t.apagado,
                    );
                    pila.y += 18.0 * e;
                }
            }
        }
    }

    /// Los botones del pie de la pantalla de IA.
    pub(super) fn pie_de_ia(&self, tx: &Catalogo, ia: &EstadoIa) -> Vec<(String, Accion, Estilo)> {
        let solo = self
            .coleccion
            .as_ref()
            .is_some_and(|c| c.estado.solo_lectura());
        let puede = ia.disponibilidad.lista() && !solo;
        match ia.paso {
            Paso::Origen => {
                let texto_campo = self.texto_de(&Campo::TextoIa);
                let hay_origen = ia.origen.is_some()
                    || (ia.fuente == Some(Fuente::Texto) && !texto_campo.trim().is_empty());
                let listo = puede && (!ia.crear() || hay_origen);
                let texto = tx.t(if ia.crear() {
                    "col-ia-proponer"
                } else {
                    "col-ia-proponer-valores"
                });
                vec![
                    (
                        texto,
                        if listo {
                            accion(AccionDeIa::Proponer)
                        } else {
                            Accion::Nada
                        },
                        if listo {
                            Estilo::Primario
                        } else {
                            Estilo::Normal
                        },
                    ),
                    (
                        tx.t("col-ia-cancelar"),
                        Accion::Encima(Box::new(AccionEncima::Cerrar)),
                        Estilo::Normal,
                    ),
                ]
            }
            Paso::Pensando => vec![(
                tx.t("col-ia-cancelar"),
                accion(AccionDeIa::Cancelar),
                Estilo::Normal,
            )],
            Paso::Revisar => {
                let n = ia.propuesta.as_ref().map_or(0, Propuesta::por_escribir);
                let texto = con_n(
                    tx,
                    if ia.crear() {
                        "col-ia-crear-n"
                    } else {
                        "col-ia-rellenar-n"
                    },
                    n,
                );
                vec![
                    (
                        texto,
                        if n > 0 {
                            accion(AccionDeIa::Confirmar)
                        } else {
                            Accion::Nada
                        },
                        if n > 0 {
                            Estilo::Primario
                        } else {
                            Estilo::Normal
                        },
                    ),
                    (
                        tx.t("col-ia-cancelar"),
                        accion(AccionDeIa::VolverAlOrigen),
                        Estilo::Normal,
                    ),
                ]
            }
        }
    }
}

fn recorte(s: &str) -> String {
    s.chars().take(60).collect()
}

fn origen_de_texto(s: &str) -> Origen {
    let nombre: String = s
        .lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default()
        .trim()
        .chars()
        .take(40)
        .collect();
    Origen::Texto {
        texto: s.to_string(),
        nombre,
        mensajes: Vec::new(),
    }
}

/// Un asistente para lo que no va a la red (interpretar lo escrito y
/// confirmar): su proveedor no se llama.
fn asistente_local(idioma: pindesk_store::Idioma) -> AsistenteDeFilas {
    let proveedor = super::ia_linux::filas_de_coleccion::ProveedorConMotor::new(
        || None,
        || Disponibilidad::SinConexion,
        false,
    );
    AsistenteDeFilas::new(
        Box::new(proveedor),
        super::ahora_local().fecha,
        &super::zona_id(),
    )
    .con_formateador(pindesk_store::textos_formato::formateador_para(idioma))
}

/// Las filas que se rellenan: las elegidas o, sin seleccion, las visibles
/// con algo vacio (como mucho `maximo`).
pub(super) fn filas_a_rellenar(
    c: &pindesk_bases::interfaz::EstadoDeBase,
    maximo: usize,
) -> Vec<IdFila> {
    let Some(base) = c.base() else {
        return Vec::new();
    };
    let campos = EsquemaParaIa::campos(base, false, &[]);
    let mut candidatas = c.resultado().filas();
    if c.seleccionando() && !c.seleccion().is_empty() {
        candidatas.retain(|id| c.seleccion().contains(id));
    }
    candidatas
        .into_iter()
        .filter(|id| {
            c.filas()
                .fila(id)
                .is_some_and(|f| campos.iter().any(|p| !f.valores.contains_key(&p.id)))
        })
        .take(maximo)
        .collect()
}
