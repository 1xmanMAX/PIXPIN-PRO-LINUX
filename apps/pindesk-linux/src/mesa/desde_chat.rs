//! **Del chat a las colecciones** (PT9, `AnadirAColeccionActivity.kt`): la
//! entrada del menu de un mensaje. Una lista de tareas o una tabla del chat
//! se **convierten en coleccion** (una copia: el mensaje queda como esta,
//! decision 8); cualquier otro mensaje se **anade como fila** a la coleccion
//! que se elija, con su plantilla si se quiere.
//!
//! Si el mensaje trae un archivo o es un enlace, se **enlaza sin copiarlo**
//! (Mesa v3, decision 4) con la hoja «Anadir a» del Inbox (`a_una_base`).

use pindesk_almacen::por_enlazar::{FilaDeMensaje, PorEnlazar};
use pindesk_bases::conectores::filas_de_fuera::{
    self, ConvertirEnColeccion, FilasDeFuera, MensajeParaFila, NombresDeTareas, TareaParaFila,
};
use pindesk_bases::conectores::importador::Importador;
use pindesk_bases::interfaz::enlaces::AEnlazar;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::Azar;
use pindesk_proyecto::cuaderno::{Clase, Mensaje, primer_enlace};
use pindesk_proyecto::referencia_de_archivo;
use pindesk_render::RectF;
use pindesk_store::Catalogo;

use super::conectores::{AccionEncima, Encima};
use super::hojas::Pila;
use super::textos::{con, n, t};
use super::{Accion, Mesa, OpcionDeMenu, mi};

/// Lo que paso al pedirlo desde el menu del mensaje.
pub(in super::super) enum DesdeMensaje {
    /// Hecho (o no): el aviso del chat.
    Aviso(String),
    /// Hay que elegir la coleccion: la ventana pasa a la Mesa.
    Elegir,
}

/// «Anadir a una coleccion»: el mensaje y lo elegido.
pub(super) struct Anadir {
    pub mensaje: MensajeParaFila,
    /// El mensaje de verdad y su chat (para citar o copiar su archivo).
    pub origen: Option<(String, Mensaje)>,
    pub elegida: Option<IdBase>,
    pub plantilla: Option<String>,
}

/// El archivo de un mensaje de otro chat.
enum SuArchivo {
    /// No hay nada que copiar.
    Nada,
    /// Hay que copiarlo al chat de la base.
    Copiar {
        fichero: std::path::PathBuf,
        nombre: String,
        modo: ModoMedio,
    },
    /// Tenia uno y ya no esta: su nombre.
    Falta(String),
}

/// Si el menu del mensaje dice «Convertir en coleccion» (una lista de tareas
/// o una tabla) o «Anadir a una coleccion».
pub(in super::super) fn se_convierte(m: &Mensaje) -> bool {
    m.clase == Some(Clase::MiniApp)
        && matches!(
            m.miniapp.as_deref(),
            Some(pindesk_proyecto::mini::TAREAS) | Some(pindesk_proyecto::tabla::MINIAPP)
        )
}

/// Lo que no es un archivo suelto pero tampoco es solo texto: una hoja, un
/// dibujo, unos gastos… Se abre por su mensaje.
pub(super) fn sin_fichero(m: &Mensaje) -> bool {
    matches!(m.clase, Some(Clase::Dibujo | Clase::Pagina)) || m.clase == Some(Clase::MiniApp)
}

/// Si el mensaje se enlaza a una fila (un archivo, una hoja o un dibujo, o
/// una nota que es un enlace); un texto cualquiera sigue haciendose fila con
/// su texto.
fn se_enlaza(m: &Mensaje) -> bool {
    referencia_de_archivo::enlazable(m)
        || sin_fichero(m)
        || (matches!(m.clase, None | Some(Clase::Nota))
            && !m.texto.trim().contains(char::is_whitespace)
            && primer_enlace(&m.texto).is_some())
}

/// El modo del bloque con que se pinta el mensaje en el cuerpo de una fila;
/// nada si es solo texto (`ChatYColecciones.modoDe`).
fn modo_de(m: &Mensaje) -> Option<ModoMedio> {
    match m.clase.as_ref()? {
        Clase::Nota | Clase::Proyecto => None,
        Clase::Imagen => Some(ModoMedio::Imagen),
        Clase::Voz => Some(ModoMedio::Audio),
        Clase::Dibujo => Some(ModoMedio::Lienzo),
        Clase::Pagina => Some(ModoMedio::Plano),
        Clase::MiniApp if m.miniapp.as_deref() == Some(pindesk_proyecto::tabla::MINIAPP) => {
            Some(ModoMedio::Tabla)
        }
        _ if m.nombre.to_ascii_lowercase().ends_with(".pdf") => Some(ModoMedio::Plano),
        _ => Some(ModoMedio::Archivo),
    }
}

impl Mesa {
    /// El mensaje listo para hacerse fila de `base` y, si trae archivo y es
    /// de otro chat, el fichero que hay que copiar antes al de la base. Sin
    /// archivo, solo su texto.
    fn para_fila(&self, base: &IdBase, a: &Anadir) -> (MensajeParaFila, SuArchivo) {
        let solo_texto = a.mensaje.clone();
        let Some((chat, m)) = &a.origen else {
            return (solo_texto, SuArchivo::Nada);
        };
        let Some(modo) = modo_de(m) else {
            return (solo_texto, SuArchivo::Nada);
        };
        if *chat == pindesk_almacen::colecciones::chat_de(base.as_str()) {
            let suyo = MensajeParaFila {
                uid: m.uid.clone(),
                modo: Some(modo),
                ..solo_texto
            };
            return (suyo, SuArchivo::Nada);
        }
        let copia = self.raiz.as_ref().and_then(|raiz| {
            let fichero = super::fichero_del_mensaje(raiz, chat, m)?;
            let nombre = if m.nombre.trim().is_empty() {
                fichero.file_name()?.to_string_lossy().into_owned()
            } else {
                m.nombre.clone()
            };
            Some(SuArchivo::Copiar {
                fichero,
                nombre,
                modo,
            })
        });
        let suyo = copia.unwrap_or_else(|| match &m.ruta {
            Some(r) if !r.trim().is_empty() => {
                SuArchivo::Falta(referencia_de_archivo::nombre_de(m))
            }
            _ => SuArchivo::Nada,
        });
        (solo_texto, suyo)
    }

    /// La entrada del menu del mensaje `m` del chat `chat`.
    pub(in super::super) fn desde_mensaje(
        &mut self,
        chat: &str,
        nombre_del_chat: &str,
        m: &Mensaje,
        textos: &Catalogo,
    ) -> DesdeMensaje {
        if se_convierte(m) {
            return DesdeMensaje::Aviso(match self.convertir(chat, m, textos) {
                Some(nombre) => con(textos, "col-anadir-hecho", &[t(&nombre)]),
                None => textos.t("col-anadir-error"),
            });
        }
        // Con un archivo o un enlace: se enlaza, sin copiarlo (Mesa v3).
        if let Some(raiz) = self.raiz.as_ref()
            && se_enlaza(m)
        {
            let archivo = referencia_de_archivo::de_hasta(
                raiz,
                chat,
                m,
                Some(nombre_del_chat),
                // Su huella, en otro hilo al enlazarlo (`enlazar_luego`).
                0,
            );
            let nombre = Some(referencia_de_archivo::nombre_de(m))
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| textos.t("mesa-inbox-p-archivo"));
            self.abrir_a_una_base(vec![AEnlazar { archivo, nombre }], Vec::new(), true);
            return DesdeMensaje::Elegir;
        }
        let (titulo, _) = FilasDeFuera::partir_titulo(&m.texto);
        let nombre = if m.nombre.trim().is_empty() {
            titulo
        } else {
            m.nombre.clone()
        };
        self.encima = Some(Encima::Anadir(Box::new(Anadir {
            mensaje: MensajeParaFila {
                uid: None,
                texto: m.texto.clone(),
                nombre,
                modo: None,
            },
            origen: Some((chat.to_string(), m.clone())),
            elegida: None,
            plantilla: None,
        })));
        self.encima_scroll = 0.0;
        DesdeMensaje::Elegir
    }

    /// Lista o tabla → coleccion nueva en la pagina del chat. Devuelve su
    /// nombre.
    fn convertir(&mut self, chat: &str, m: &Mensaje, textos: &Catalogo) -> Option<String> {
        let (leida, plan) = if m.miniapp.as_deref() == Some(pindesk_proyecto::mini::TAREAS) {
            let tareas: Vec<TareaParaFila> = pindesk_proyecto::colecciones::de_tareas(m, chat)
                .into_iter()
                .map(|t| TareaParaFila {
                    lista: t.nombre_lista,
                    texto: t.texto,
                    hecha: t.hecha,
                    hora: t.hora,
                    etiquetas: t.etiquetas,
                })
                .collect();
            let nombre = tareas
                .first()
                .map(|t| t.lista.clone())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| textos.t("col-coleccion-nueva-nombre"));
            ConvertirEnColeccion::de_tareas(
                &tareas,
                &NombresDeTareas {
                    titulo: textos.t("col-sis-p-nombre"),
                    hecha: textos.t("col-sis-p-hecha"),
                    lista: textos.t("col-sis-p-lista"),
                    hora: textos.t("col-sis-p-hora"),
                    etiquetas: textos.t("col-sis-p-etiquetas"),
                },
                &nombre,
            )
        } else {
            let valores = pindesk_proyecto::colecciones::tabla_de(m)?;
            let nombre = if m.nombre.trim().is_empty() {
                textos.t("col-coleccion-nueva-nombre")
            } else {
                m.nombre.clone()
            };
            ConvertirEnColeccion::de_tabla(&valores, &nombre, '.')
        };
        let mut importador = Importador::new(super::reloj_ms() as u64);
        importador.zona = super::zona_id();
        importador.nombre_antes = super::conectores::plantilla_antes(textos);
        importador.nombre_vista = textos.t("col-vista-todos");
        let inf = importador.importar(
            &mut *self.repo.borrow_mut(),
            &leida,
            &plan,
            None,
            Some(IdFila::new(format!("chat:{chat}"))),
            "convertir",
            &mut |_| true,
        );
        self.atender_cambios();
        inf.ok().then_some(plan.nombre_base)
    }

    /// La coleccion elegida para el mensaje: si tiene plantillas, primero
    /// se elige la plantilla; si no (o ya elegida), se anade la fila.
    pub(super) fn anadir_a(&mut self, id: IdBase, textos: &Catalogo) {
        let Some(Encima::Anadir(a)) = self.encima.as_mut() else {
            return;
        };
        let Some(base) = self.repo.borrow().base(&id) else {
            return;
        };
        let tiene_plantillas = base.plantillas.iter().any(|p| p.borrada.is_none());
        if tiene_plantillas && a.elegida.as_ref() != Some(&id) {
            a.elegida = Some(id);
            a.plantilla = None;
            return;
        }
        let elegida = a.plantilla.clone();
        let (mensaje, copia) = {
            let Some(Encima::Anadir(a)) = self.encima.as_ref() else {
                return;
            };
            self.para_fila(&id, a)
        };
        self.encima = None;
        // La base se abre ya, tambien si hay que copiar antes el archivo: la
        // fila entra en ella al acabar, y quien entre tanto se fue a otra se
        // queda en la suya.
        self.abrir_coleccion(&id, textos);
        match copia {
            SuArchivo::Copiar {
                fichero,
                nombre,
                modo,
            } => self.enlazar_luego(
                PorEnlazar {
                    ficheros: vec![(fichero, nombre)],
                    mensaje: Some(FilaDeMensaje {
                        texto: mensaje.texto,
                        nombre: mensaje.nombre,
                        modo: Some(modo),
                        plantilla: elegida,
                    }),
                    ..PorEnlazar::nuevo(id)
                },
                textos,
            ),
            SuArchivo::Falta(f) => {
                self.anadir_la_fila(&id, &mensaje, elegida.as_deref(), Some(&f), textos);
            }
            SuArchivo::Nada => {
                self.anadir_la_fila(&id, &mensaje, elegida.as_deref(), None, textos);
            }
        }
    }

    /// Hace la fila del mensaje, ya con su archivo en el chat de la base (o
    /// sin el: `falta`, y se dice). No cambia de base a quien mira otra.
    pub(super) fn anadir_la_fila(
        &mut self,
        id: &IdBase,
        mensaje: &MensajeParaFila,
        plantilla: Option<&str>,
        falta: Option<&str>,
        textos: &Catalogo,
    ) -> bool {
        let Some(base) = self.repo.borrow().base(id) else {
            self.avisar(textos.t("col-anadir-error"));
            return false;
        };
        let plantilla = plantilla.and_then(|p| {
            base.plantillas
                .iter()
                .find(|x| x.id == p && x.borrada.is_none())
        });
        let ahora = super::ahora_local();
        let mut azar = Azar::new(super::reloj_ms() as u64);
        let yo = self.yo.iter().next().map(|id| RefPersona {
            id: id.clone(),
            nombre: String::new(),
        });
        let mut cx = filas_de_fuera::Contexto {
            hoy: ahora.fecha,
            ahora: ahora.hora,
            yo,
            azar: &mut azar,
        };
        let op = FilasDeFuera::de_mensaje(&base, mensaje, plantilla, &mut cx);
        let nombre = if base.nombre.trim().is_empty() {
            textos.t("col-sin-nombre")
        } else {
            base.nombre.clone()
        };
        let texto = match falta {
            Some(f) => con(textos, "mesa-b-sin-archivo", &[t(&nombre), t(f)]),
            None => con(textos, "col-anadir-hecho", &[t(&nombre)]),
        };
        let hecha = self.aplicar_en(id, op, texto, textos);
        if !hecha {
            self.avisar(textos.t("col-anadir-error"));
        }
        hecha
    }

    pub(super) fn pintar_anadir(&self, pila: &mut Pila, a: &Anadir) {
        let pz = pila.pz;
        let e = pz.e;
        let tx = pz.tx;
        let lista: Vec<_> = self
            .colecciones()
            .into_iter()
            .filter(|b| !b.id.es_del_sistema() && b.permisos.puede_editar(&self.yo))
            .collect();
        if lista.is_empty() {
            pila.nota(&tx.t("col-anadir-ninguna"));
            return;
        }
        pila.nota(&a.mensaje.nombre);
        if let Some(id) = &a.elegida
            && let Some(base) = self.repo.borrow().base(id)
        {
            let vivas: Vec<&Plantilla> = base
                .plantillas
                .iter()
                .filter(|p| p.borrada.is_none())
                .collect();
            let puesta = a
                .plantilla
                .as_ref()
                .and_then(|p| vivas.iter().find(|x| &x.id == p))
                .map_or_else(|| tx.t("col-anadir-sin-plantilla"), |p| p.nombre.clone());
            let mut opciones = vec![OpcionDeMenu {
                texto: tx.t("col-anadir-sin-plantilla"),
                marcada: a.plantilla.is_none(),
                accion: Accion::Encima(Box::new(AccionEncima::PlantillaParaAnadir(None))),
            }];
            opciones.extend(vivas.iter().map(|p| OpcionDeMenu {
                texto: p.nombre.clone(),
                marcada: a.plantilla.as_ref() == Some(&p.id),
                accion: Accion::Encima(Box::new(AccionEncima::PlantillaParaAnadir(Some(
                    p.id.clone(),
                )))),
            }));
            let r = pila.r(36.0);
            super::conectores::boton_desplegable(
                pz,
                RectF {
                    x: r.x + 12.0 * e,
                    ancho: r.ancho - 24.0 * e,
                    ..r
                },
                &con(tx, "col-anadir-plantilla", &[t(&puesta)]),
                opciones,
            );
            pila.y += 44.0 * e;
        }
        for b in lista {
            let r = pila.r(56.0);
            if a.elegida.as_ref() == Some(&b.id) {
                pz.p.rellenar_redondeado(r, 10.0 * e, pz.t.fila_elegida);
            }
            let nombre = if b.nombre.trim().is_empty() {
                tx.t("col-sin-nombre")
            } else {
                b.nombre.clone()
            };
            pz.fila_grande(
                r,
                &mi::TABLE_CHART,
                &nombre,
                Some(&con(tx, "col-n-filas", &[n(b.filas)])),
                Accion::Encima(Box::new(AccionEncima::AnadirA(b.id.clone()))),
            );
            pila.y += r.alto + 2.0 * e;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_enlazan_los_archivos_y_los_enlaces_sueltos() {
        let nota = |texto: &str| Mensaje {
            clase: Some(Clase::Nota),
            texto: texto.into(),
            ..Default::default()
        };
        assert!(se_enlaza(&nota("https://azulejos.es/gris")));
        assert!(!se_enlaza(&nota("mira https://azulejos.es/gris")));
        assert!(!se_enlaza(&nota("Llamar a Pepito")));
        // Una hoja o un dibujo sin fichero suyo: se enlazan, no se quedan en
        // su texto.
        for clase in [Clase::Dibujo, Clase::Pagina, Clase::MiniApp] {
            assert!(se_enlaza(&Mensaje {
                clase: Some(clase),
                texto: "Planta baja".into(),
                referencia: Some("d1".into()),
                ..Default::default()
            }));
        }
        assert!(se_enlaza(&Mensaje {
            clase: Some(Clase::Archivo),
            nombre: "a.pdf".into(),
            ruta: Some("adjuntos/a.pdf".into()),
            ..Default::default()
        }));
    }
}
