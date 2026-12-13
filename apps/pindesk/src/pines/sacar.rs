//! Lo que el gestor hace con las herramientas pineadas: sacarlas (palabra
//! magica, «Convertir en…»), atender sus toques y teclas, guardarlas, el
//! fondo de la pizarra y el panel de propiedades de la anotacion.
//!
//! Va aparte de `pines.rs` solo por tamano: es el mismo `impl Pines`, y como
//! modulo hijo ve sus campos sin hacerlos publicos.

use std::path::PathBuf;
use std::rc::Rc;

use anyhow::{Context, Result};
use pindesk_codec::codificar_png;
use pindesk_geom::{Monitor, Punto, Rect, recolocar_en_area};
use pindesk_pin::magia::{self, Clasificado, MiniApp};
use pindesk_pin::{CambioPin, Contenido, Paleta};

use super::herramienta::{self, Cuadro, Hecho, Herramienta};
use super::{Pines, pizarra, tarea, textos, widget};

/// Lo que dura el «Copiado» de un pin de color.
const DURA_EL_COPIADO_MS: u32 = 1500;

/// Lo que se guarda junto a la imagen de una pizarra (`<objeto>.pizarra`).
const EXTENSION_PIZARRA: &str = "pizarra";

/// Escribe `bytes` en `ruta` sin dejar nunca un fichero a medias: temporal y
/// renombrar, como el indice del almacen.
fn reescribir(ruta: &std::path::Path, bytes: &[u8]) -> Result<()> {
    let temporal = ruta.with_extension("tmp");
    std::fs::write(&temporal, bytes)
        .with_context(|| format!("no se pudo escribir {}", temporal.display()))?;
    std::fs::rename(&temporal, ruta)
        .with_context(|| format!("no se pudo reemplazar {}", ruta.display()))?;
    Ok(())
}

impl Pines {
    /// **Un texto del portapapeles**: una palabra magica sola saca su
    /// herramienta, un color su muestra, una tabla pegada sale como tabla y
    /// lo demas como nota (`ContentClassifier` del movil). Las palabras son
    /// las de los ajustes (`magia::vigentes`).
    ///
    /// Detras de la palabra del temporizador puede ir lo que dura («timer
    /// 5m», «temporizador 10 min», «pomodoro 25:00»): entonces sale ya en
    /// marcha con ese tiempo (6-dic-2026).
    pub fn pinear_texto(&mut self, texto: &str, monitor: &Monitor) -> Result<()> {
        let palabras = magia::vigentes();
        if let Some(documento) = herramienta::temporizador_de_la_orden(
            texto,
            &palabras,
            pindesk_shell::entorno::ahora_utc_ms(),
        ) {
            tracing::info!("palabra magica con su tiempo");
            return self
                .pinear_con_documento(
                    pindesk_proyecto::mini::TEMPORIZADOR,
                    documento,
                    None,
                    monitor,
                )
                .map(|_| ());
        }
        match magia::clasificar(texto, &palabras) {
            Clasificado::Herramienta(app) => {
                tracing::info!(herramienta = app.nombre(), "palabra magica");
                self.pinear_herramienta(app, "", None, monitor).map(|_| ())
            }
            Clasificado::Color(argb) => {
                tracing::info!(color = %pindesk_pin::color::a_hex(argb), "pin de color");
                self.pinear_documento(herramienta::COLOR, texto.trim(), None, monitor)
                    .map(|_| ())
            }
            Clasificado::Tabla => self
                .pinear_documento(herramienta::TABLA, texto, None, monitor)
                .map(|_| ()),
            Clasificado::Texto | Clasificado::Vacio => self.pinear_nota(texto, monitor),
        }
    }

    /// Saca la herramienta `app`, sembrada con `texto`. `donde` es la esquina
    /// en la que nace (la de la nota que se convierte); sin ella, centrada.
    pub fn pinear_herramienta(
        &mut self,
        app: MiniApp,
        texto: &str,
        donde: Option<Punto>,
        monitor: &Monitor,
    ) -> Result<u64> {
        match herramienta::cual_de(app) {
            Some(cual) => self.pinear_documento(cual, texto, donde, monitor),
            None => self.pinear_dibujo(app, donde, monitor),
        }
    }

    /// Donde nace un pin de tamano `(w, h)`: en `donde` si se da, y si no
    /// centrado; siempre dentro del area de trabajo.
    fn sitio(&self, contenido: &Contenido, donde: Option<Punto>, monitor: &Monitor) -> Rect {
        let centrada = self.region_centrada(contenido, monitor);
        match donde {
            Some(p) => recolocar_en_area(
                Rect {
                    x: p.x,
                    y: p.y,
                    ..centrada
                },
                monitor.area_trabajo,
            ),
            None => centrada,
        }
    }

    /// Una mini-app o una tabla: su documento va al almacen como nota con
    /// el origen que dice que es, y el pin la pinta.
    fn pinear_documento(
        &mut self,
        cual: &str,
        texto: &str,
        donde: Option<Punto>,
        monitor: &Monitor,
    ) -> Result<u64> {
        let moneda = herramienta::moneda(textos());
        let documento = herramienta::documento_nuevo(cual, texto, &moneda)
            .context("esa herramienta no se sabe sacar")?;
        self.pinear_con_documento(cual, documento, donde, monitor)
    }

    /// Una herramienta con su documento ya hecho (el temporizador de «timer
    /// 5m», ya en marcha).
    fn pinear_con_documento(
        &mut self,
        cual: &str,
        documento: String,
        donde: Option<Punto>,
        monitor: &Monitor,
    ) -> Result<u64> {
        let moneda = herramienta::moneda(textos());
        let h = Herramienta::nueva(cual, documento.clone());
        let (ancho, alto) = herramienta::tamano_natural(&h, monitor.escala_por_cien, &moneda);
        let contenido = Contenido::Herramienta { ancho, alto };
        let region = self.sitio(&contenido, donde, monitor);
        let id = self
            .almacen
            .borrow_mut()
            .guardar_nota(
                &documento,
                &herramienta::origen_de(cual),
                Some(Pines::guardado_desde(region, monitor.escala_por_cien, 100)),
            )
            .context("no se pudo guardar la herramienta")?;
        self.herramientas.insert(id, h);
        self.crear_ventana(id, contenido, region, monitor.escala_por_cien)?;
        tracing::info!(id, cual, "herramienta pineada");
        Ok(id)
    }

    /// **Un widget del movil como pin** (Android 0.242): «Hoy» o «Próxima
    /// clase» (`widget::HOY`, `widget::CLASE`), centrado en `monitor`.
    pub fn pinear_widget(&mut self, cual: &str, monitor: &Monitor) -> Result<u64> {
        let nombre = textos().t(widget::clave_del_nombre(cual));
        self.pinear_documento(cual, &nombre, None, monitor)
    }

    /// **La lista de tareas de un mensaje del chat**, sacada a la pantalla
    /// («Sacar a la pantalla» del menu del mensaje). Lo que se toca en el pin
    /// se guarda en ese mensaje (ver `herramienta::Vinculo`).
    ///
    /// Si ese mensaje ya tiene su pin abierto no sale otro: dos pines de la
    /// misma lista se pisarian el uno al otro sin saberlo.
    pub fn pinear_lista_del_chat(
        &mut self,
        vinculo: herramienta::Vinculo,
        monitor: &Monitor,
    ) -> Result<u64> {
        if let Some((id, _)) = self
            .herramientas
            .iter()
            .find(|(id, h)| h.vinculo.as_ref() == Some(&vinculo) && self.vivos.contains_key(id))
        {
            tracing::info!(id, "esa lista ya esta en la pantalla");
            return Ok(*id);
        }
        let m = pindesk_proyecto::cuaderno::Cuaderno::leer_de(&vinculo.carpeta)
            .context("no se pudo leer el cuaderno del proyecto")?
            .mensajes
            .into_iter()
            .find(|m| m.id == vinculo.mensaje)
            .context("ese mensaje ya no esta")?;
        let cual = m
            .miniapp
            .as_deref()
            .and_then(|c| pindesk_proyecto::mini::TODAS.into_iter().find(|t| *t == c))
            .filter(|c| *c == pindesk_proyecto::mini::TAREAS)
            .context("ese mensaje no es una lista de tareas")?;
        let mut h = Herramienta::nueva(cual, m.texto.clone());
        h.vinculo = Some(vinculo.clone());
        let moneda = herramienta::moneda(textos());
        let (ancho, alto) = herramienta::tamano_natural(&h, monitor.escala_por_cien, &moneda);
        let contenido = Contenido::Herramienta { ancho, alto };
        let region = self.sitio(&contenido, None, monitor);
        let id = self
            .almacen
            .borrow_mut()
            .guardar_nota(
                &m.texto,
                &herramienta::origen_vinculado(cual, &vinculo),
                Some(Pines::guardado_desde(region, monitor.escala_por_cien, 100)),
            )
            .context("no se pudo guardar la lista")?;
        self.herramientas.insert(id, h);
        self.crear_ventana(id, contenido, region, monitor.escala_por_cien)?;
        tracing::info!(id, mensaje = %vinculo.mensaje, "lista del chat pineada");
        Ok(id)
    }

    /// **El pin pequeño de una tarea** (17-oct-2026, `tarea.rs`): la tarea
    /// `indice` de la lista del mensaje `vinculo`, arriba a la derecha del
    /// area de trabajo para no tapar lo que se esta haciendo. Si esa tarea
    /// ya tiene su pin, no sale otro.
    pub fn pinear_tarea_del_chat(
        &mut self,
        vinculo: herramienta::Vinculo,
        indice: usize,
        monitor: &Monitor,
    ) -> Result<u64> {
        let m = pindesk_proyecto::cuaderno::Cuaderno::leer_de(&vinculo.carpeta)
            .context("no se pudo leer el cuaderno del proyecto")?
            .mensajes
            .into_iter()
            .find(|m| m.id == vinculo.mensaje)
            .context("ese mensaje ya no esta")?;
        let crudo = pindesk_proyecto::mini::leer_tareas(&m.texto)
            .into_iter()
            .nth(indice)
            .context("esa tarea ya no esta")?
            .texto;
        let mut h = Herramienta::nueva(tarea::TAREA, crudo.clone());
        h.vinculo = Some(vinculo.clone());
        let titulo = tarea::titulo_de(&h);
        if let Some((id, _)) = self.herramientas.iter().find(|(id, o)| {
            o.es_tarea()
                && o.vinculo.as_ref() == Some(&vinculo)
                && tarea::titulo_de(o) == titulo
                && self.vivos.contains_key(id)
        }) {
            tracing::info!(id, "esa tarea ya esta en la pantalla");
            return Ok(*id);
        }
        let (ancho, alto) = tarea::tamano_natural(monitor.escala_por_cien);
        let contenido = Contenido::Herramienta { ancho, alto };
        // Los pines de tareas que ya hay, uno bajo otro.
        let ya = self
            .herramientas
            .iter()
            .filter(|(id, o)| o.es_tarea() && self.vivos.contains_key(id))
            .count() as i32;
        let hueco = (16 * monitor.escala_por_cien / 100) as i32;
        let area = monitor.area_trabajo;
        let donde = Punto {
            x: area.derecha() - ancho as i32 - hueco,
            y: area.y + hueco + ya * (alto as i32 + hueco / 2),
        };
        let region = self.sitio(&contenido, Some(donde), monitor);
        let id = self
            .almacen
            .borrow_mut()
            .guardar_nota(
                &crudo,
                &herramienta::origen_vinculado(tarea::TAREA, &vinculo),
                Some(Pines::guardado_desde(region, monitor.escala_por_cien, 100)),
            )
            .context("no se pudo guardar la tarea")?;
        self.herramientas.insert(id, h);
        self.crear_ventana(id, contenido, region, monitor.escala_por_cien)?;
        tracing::info!(id, mensaje = %vinculo.mensaje, indice, "tarea pineada");
        Ok(id)
    }

    /// Un toque o una tecla en el pin de una tarea: la caja de la nota y,
    /// al guardarla, la nota dentro de la tarea de su mensaje.
    fn dentro_de_tarea(&mut self, id: u64, cambio: CambioPin) -> Result<()> {
        let Some(pin) = self.vivos.get(&id) else {
            return Ok(());
        };
        let rect = pin.rect_contenido();
        let escala = pin.escala_por_cien();
        let Some(h) = self.herramientas.get_mut(&id) else {
            return Ok(());
        };
        let r = match cambio {
            CambioPin::ClicInterior { x, y } => {
                tarea::clic(h, Punto { x, y }, (rect.ancho, rect.alto), escala)
            }
            CambioPin::TeclaInterior { vk, .. } => tarea::tecla(h, vk),
            CambioPin::CaracterInterior(c) => tarea::caracter(h, c),
            _ => tarea::Respuesta::Nada,
        };
        match r {
            tarea::Respuesta::Nada => {}
            tarea::Respuesta::Repintar => self.colgar_herramienta(id),
            tarea::Respuesta::Cerrar => self.cerrar_uno(id),
            tarea::Respuesta::Guardar(nota) => {
                h.nota = None;
                if let Some(v) = h.vinculo.clone() {
                    match crate::tareas::poner_nota(
                        &v.carpeta,
                        &v.mensaje,
                        &tarea::titulo_de(h),
                        &nota,
                    ) {
                        Ok(Some(crudo)) => h.documento = crudo,
                        Ok(None) => tracing::warn!(id, "la tarea del pin ya no esta en su lista"),
                        Err(e) => tracing::warn!(?e, id, "no se pudo guardar la nota de la tarea"),
                    }
                    crate::tareas::refrescar();
                } else {
                    h.documento = crate::tareas::frase::con_nota(&h.documento, &nota);
                }
                self.colgar_herramienta(id);
                if let Err(e) = self.guardar_herramienta(id) {
                    tracing::warn!(?e, id, "no se pudo guardar el pin de la tarea");
                }
            }
        }
        Ok(())
    }

    /// La pizarra, el lienzo y la hoja: pines de imagen con su fondo hecho
    /// aqui y lo dibujado encima, como en el movil.
    fn pinear_dibujo(
        &mut self,
        app: MiniApp,
        donde: Option<Punto>,
        monitor: &Monitor,
    ) -> Result<u64> {
        let (imagen, origen) = match app {
            MiniApp::Pizarra => (pizarra::fondo(0, 0), "pizarra"),
            MiniApp::Hoja => (pizarra::papel_de_la_hoja(), "hoja"),
            _ => (pizarra::papel_del_lienzo(), "lienzo"),
        };
        let png = codificar_png(&imagen).context("no se pudo codificar el papel")?;
        // El papel pasa al pin sin copiarlo: ya esta en `png`.
        let contenido = Contenido::de_imagen(imagen);
        let region = self.sitio(&contenido, donde, monitor);
        let id = self
            .almacen
            .borrow_mut()
            .guardar_imagen(
                &png,
                origen,
                Some(Pines::guardado_desde(region, monitor.escala_por_cien, 100)),
            )
            .context("no se pudo guardar el papel")?;
        match app {
            MiniApp::Pizarra => {
                if let Some(ruta) = self.ruta_pizarra(id) {
                    reescribir(&ruta, pizarra::escribir_estado(0, 0).as_bytes())?;
                }
                self.pizarras.insert(id, (0, 0));
            }
            MiniApp::Hoja => {
                // La hoja nace con su marco de papel ya dibujado: es lo que
                // la distingue del lienzo (`escenaConHoja`).
                let ruta = self
                    .ruta_anotacion(id)
                    .context("la hoja no tiene donde guardar su dibujo")?;
                pindesk_motor2d::guardar(
                    &ruta,
                    &pizarra::escena_de_la_hoja(&textos().t("pin-hoja-nombre")),
                )
                .context("no se pudo guardar la hoja")?;
            }
            _ => {}
        }
        self.crear_ventana(id, contenido, region, monitor.escala_por_cien)?;
        // El lienzo y la hoja abren su editor ya: la palabra es la orden de
        // ponerse a dibujar, no la de mirar un papel en blanco en un pin
        // (`DrawEditorActivity.abrir` del movil). La pizarra se anota dentro.
        if matches!(app, MiniApp::Lienzo | MiniApp::Hoja) {
            self.pedir_lienzo(id)?;
        }
        tracing::info!(id, origen, "papel pineado");
        Ok(id)
    }

    /// El fichero que dice de que color y pauta es una pizarra.
    fn ruta_pizarra(&self, id: u64) -> Option<PathBuf> {
        let a = self.almacen.borrow();
        let e = a.entradas().iter().find(|e| e.id == id)?;
        (!e.objeto.is_empty()).then(|| a.ruta_objeto(e).with_extension(EXTENSION_PIZARRA))
    }

    /// Lo que se sabe de un pin al restaurarlo: si es una herramienta, su
    /// estado; si es una pizarra, su fondo. `None` si es un pin corriente.
    pub(super) fn reconocer_al_restaurar(
        &mut self,
        id: u64,
        origen: &str,
        texto: Option<&str>,
    ) -> Option<Contenido> {
        if let Some(cual) = herramienta::cual_de_origen(origen) {
            let vinculo = herramienta::vinculo_de_origen(origen);
            // Una lista del chat vuelve con lo que diga HOY su mensaje: el
            // chat o el movil pueden haberla cambiado con PinDesk cerrado. Si
            // el mensaje ya no esta, con lo ultimo que se vio.
            let al_dia = vinculo.as_ref().and_then(|v| {
                let m = pindesk_proyecto::cuaderno::Cuaderno::leer_de(&v.carpeta)
                    .ok()?
                    .mensajes
                    .into_iter()
                    .find(|m| m.id == v.mensaje)?;
                if cual != tarea::TAREA {
                    return Some(m.texto);
                }
                // El pin de una tarea: la suya, por su titulo, como este hoy.
                let titulo = crate::tareas::frase::marcas(texto?).titulo;
                pindesk_proyecto::mini::leer_tareas(&m.texto)
                    .into_iter()
                    .find(|t| crate::tareas::frase::marcas(&t.texto).titulo == titulo)
                    .map(|t| t.texto)
            });
            // «Lista de un grupo» (Android 0.242): si su mensaje ya no esta
            // (se borro aqui, en el movil o en un chat compartido), el pin lo
            // dice en vez de ensenar la copia como si nada.
            let borrada = cual == pindesk_proyecto::mini::TAREAS
                && vinculo.as_ref().is_some_and(|v| {
                    pindesk_proyecto::cuaderno::Cuaderno::leer_de(&v.carpeta)
                        .is_ok_and(|c| !c.mensajes.iter().any(|m| m.id == v.mensaje))
                });
            let mut h = Herramienta::nueva(cual, al_dia.or(texto.map(str::to_string))?);
            h.vinculo = vinculo;
            h.borrada = borrada;
            let (ancho, alto) =
                herramienta::tamano_natural(&h, 100, &herramienta::moneda(textos()));
            self.herramientas.insert(id, h);
            return Some(Contenido::Herramienta { ancho, alto });
        }
        if origen == "pizarra" {
            let estado = self
                .ruta_pizarra(id)
                .and_then(|r| std::fs::read_to_string(r).ok())
                .map_or((0, 0), |t| pizarra::leer_estado(&t));
            self.pizarras.insert(id, estado);
        }
        None
    }

    /// Cuelga en el pin recien creado lo que le toca: el pintor y el latido
    /// de una herramienta, o el submenu de una pizarra.
    pub(super) fn vestir(&self, id: u64) {
        if self.herramientas.contains_key(&id) {
            self.colgar_herramienta(id);
        } else if let (Some(pin), Some(estado)) = (self.vivos.get(&id), self.pizarras.get(&id)) {
            pin.poner_pizarra(Some(*estado));
        }
    }

    /// Le da al pin lo que tiene que pintar ahora y su latido.
    fn colgar_herramienta(&self, id: u64) {
        let (Some(pin), Some(h)) = (self.vivos.get(&id), self.herramientas.get(&id)) else {
            return;
        };
        let moneda = herramienta::moneda(textos());
        let ahora = pindesk_shell::entorno::ahora_utc_ms();
        // El de color late una vez tras copiarse, para quitar su «Copiado».
        pin.poner_latido(if h.copiado {
            Some(DURA_EL_COPIADO_MS)
        } else {
            h.late_cada_ms(&moneda, ahora)
        });
        pin.poner_temporizador(h.cual == pindesk_proyecto::mini::TEMPORIZADOR);
        let mut herramienta = h.clone();
        // Un widget se lee del disco cada vez que se cuelga (al nacer y en
        // cada latido): las tareas o el horario de ahora.
        if h.es_widget() {
            herramienta.widget = Some(widget::leer(&h.cual, textos()));
        }
        let cuadro = Cuadro {
            herramienta,
            escala: pin.escala_por_cien(),
            claro: self.tema_claro,
            moneda,
        };
        pin.poner_pintor_interior(Box::new(move |p, caja| cuadro.pintar(p, caja, textos())));
    }

    /// El documento de una herramienta, a su nota del almacen.
    fn guardar_herramienta(&self, id: u64) -> Result<()> {
        let Some(h) = self.herramientas.get(&id) else {
            return Ok(());
        };
        // Una lista del chat ya se guardo en su mensaje al cumplir el toque
        // (`dentro`, con el cerrojo del cuaderno); aqui solo se le dice al
        // chat que relea, y la nota del almacen se queda como copia por si
        // el mensaje desaparece.
        if h.vinculo.is_some() {
            crate::ventana_chat::refrescar();
        }
        let ruta = {
            let a = self.almacen.borrow();
            let e = a
                .entradas()
                .iter()
                .find(|e| e.id == id)
                .context("la herramienta ya no esta en el almacen")?;
            a.ruta_objeto(e)
        };
        reescribir(&ruta, h.documento.as_bytes())
    }

    /// Cierra un pin como lo cierra su Esc: se apunta donde estaba para
    /// poder devolverlo y el almacen lo da por cerrado.
    fn cerrar_uno(&mut self, id: u64) {
        if let Some(g) = super::posicion_guardada(&self.almacen, id) {
            self.reabrir.borrow_mut().push((id, g));
        }
        if let Err(e) = self.almacen.borrow_mut().actualizar_pin(id, None) {
            tracing::warn!(?e, id, "no se pudo marcar el pin como cerrado");
        }
        self.vivos.remove(&id);
        self.herramientas.remove(&id);
        self.pizarras.remove(&id);
    }

    /// Lo que pide una herramienta o una pizarra. Devuelve `false` si el
    /// pedido no era de estos, para que siga su camino.
    pub(super) fn atender_herramienta(&mut self, id: u64, cambio: CambioPin) -> Result<bool> {
        match cambio {
            CambioPin::ConvertirPedido(i) => {
                let app = MiniApp::por_indice(i).context("herramienta fuera de la lista")?;
                self.convertir(id, app)?;
            }
            CambioPin::PizarraPedida { color, pauta } => self.pizarra_pedida(id, color, pauta)?,
            CambioPin::PanelPulsado(p) => self.panel_pulsado(id, p)?,
            CambioPin::ClicInterior { .. }
            | CambioPin::RuedaInterior { .. }
            | CambioPin::TeclaInterior { .. }
            | CambioPin::CaracterInterior(_)
            | CambioPin::Latido => self.dentro(id, cambio)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Copia el color de un pin de color como `#RRGGBB` (`copyColor`) y lo
    /// dice en el propio pin un momento.
    pub(super) fn copiar_color(&mut self, id: u64) -> Result<()> {
        let Some(h) = self.herramientas.get_mut(&id) else {
            return Ok(());
        };
        let argb = h.color().context("el pin de color no tiene color")?;
        let hex = pindesk_pin::color::a_hex(argb);
        pindesk_codec::copiar_texto(&hex).context("no se pudo copiar el color")?;
        h.copiado = true;
        tracing::info!(id, %hex, "color copiado");
        self.colgar_herramienta(id);
        Ok(())
    }

    /// Una pegatina de tiempo en un temporizador: lo deja en esos minutos y
    /// en marcha desde ya (`startTimer` del movil), lo pinte y lo guarde.
    pub(super) fn arrancar_temporizador(&mut self, id: u64, minutos: u32) -> Result<()> {
        use pindesk_proyecto::mini::tiempos;
        let Some(h) = self.herramientas.get_mut(&id) else {
            return Ok(());
        };
        let ahora = pindesk_shell::entorno::ahora_utc_ms();
        let t = tiempos::leer_temporizador(&h.documento);
        let nuevo = tiempos::lanzar(
            &tiempos::con_duracion(&tiempos::detener(&t), minutos as i64 * 60_000, ahora),
            ahora,
        );
        h.documento =
            tiempos::escribir_temporizador(&pindesk_proyecto::mini::titulo(&h.documento), &nuevo);
        h.avisado = false;
        self.colgar_herramienta(id);
        self.guardar_herramienta(id)
    }

    /// Un toque, una tecla o el latido de un widget, o un toque en el pin de
    /// una lista borrada.
    fn dentro_de_widget(&mut self, id: u64, cambio: CambioPin) -> Result<()> {
        let Some(h) = self.herramientas.get(&id) else {
            return Ok(());
        };
        match cambio {
            CambioPin::Latido => self.colgar_herramienta(id),
            CambioPin::ClicInterior { .. } if h.borrada => self.elegir_otra_lista(id)?,
            CambioPin::ClicInterior { .. } => {
                if !pindesk_shell::mensajero::pedir_ventana_principal(widget::comando_del_clic(
                    &h.cual,
                )) {
                    tracing::warn!("widget: no contesta la ventana principal");
                }
            }
            CambioPin::TeclaInterior { vk: 0x1B, .. } => self.cerrar_uno(id),
            _ => {}
        }
        Ok(())
    }

    /// **Elegir otra lista** para el pin de una lista borrada: el menu de las
    /// listas y, si se elige una, su pin en lugar de este.
    fn elegir_otra_lista(&mut self, id: u64) -> Result<()> {
        let Some(raiz) = crate::oscuro::ubicacion().map(|u| u.raiz().to_path_buf()) else {
            return Ok(());
        };
        let v = match widget::elegir_lista(&raiz, textos()) {
            Ok(Some(v)) => v,
            Ok(None) => return Ok(()),
            Err(widget::SinListas) => {
                let mut aviso = pindesk_shell::aviso::Aviso::sobre_la_bandeja(self.hwnd_app);
                let _ = aviso.mostrar(
                    &textos().t("widget-lista-nombre"),
                    &textos().t("widget-lista-sin-listas"),
                );
                return Ok(());
            }
        };
        let rect = self
            .vivos
            .get(&id)
            .map(|p| p.rect_contenido())
            .context("el pin ya no esta abierto")?;
        let disposicion = pindesk_capture::enumerar_monitores().context("sin monitores")?;
        let monitor = disposicion
            .monitores()
            .iter()
            .find(|m| m.area.interseccion(rect).is_some())
            .or_else(|| disposicion.principal())
            .copied()
            .context("sin monitor")?;
        self.cerrar_uno(id);
        self.pinear_lista_del_chat(v, &monitor).map(|_| ())
    }

    /// Un toque, una tecla, la rueda o el latido de una herramienta.
    fn dentro(&mut self, id: u64, cambio: CambioPin) -> Result<()> {
        if self
            .herramientas
            .get(&id)
            .is_some_and(|h| h.es_widget() || h.borrada)
        {
            return self.dentro_de_widget(id, cambio);
        }
        if self
            .herramientas
            .get(&id)
            .is_some_and(Herramienta::es_tarea)
        {
            return self.dentro_de_tarea(id, cambio);
        }
        // El pin de color: un toque copia; el latido quita el «Copiado».
        if self
            .herramientas
            .get(&id)
            .is_some_and(Herramienta::es_color)
        {
            match cambio {
                CambioPin::ClicInterior { .. } => return self.copiar_color(id),
                CambioPin::Latido => {
                    if let Some(h) = self.herramientas.get_mut(&id) {
                        h.copiado = false;
                    }
                    self.colgar_herramienta(id);
                    return Ok(());
                }
                _ => {}
            }
        }
        let Some(pin) = self.vivos.get(&id) else {
            return Ok(());
        };
        let rect = pin.rect_contenido();
        let tam = (rect.ancho, rect.alto);
        let escala = pin.escala_por_cien();
        let moneda = herramienta::moneda(textos());
        let ahora = pindesk_shell::entorno::ahora_utc_ms();
        let azar = pindesk_motor2d::azar::Azar::nuevo(ahora as u32).siguiente() as f64;
        let Some(h) = self.herramientas.get_mut(&id) else {
            return Ok(());
        };
        // La rueda sobre el temporizador, el cronometro o el contador, sin
        // lista que bajar, agranda o achica el pin como en cualquier otro
        // (6-dic-2026): se hace al final, con la herramienta ya soltada.
        let mut agrandar = None;
        // Lo que puede cambiar el documento: un toque, una tecla, una letra.
        let interior = |h: &mut Herramienta| match cambio {
            CambioPin::ClicInterior { x, y } => {
                let e = h.clic(Punto { x, y }, tam, escala, &moneda, ahora);
                h.cumplir(e, tam, escala, &moneda, ahora, azar)
            }
            CambioPin::TeclaInterior {
                vk,
                shift,
                ctrl,
                alt,
            } => h.tecla(
                crate::mini_panel::Tecla {
                    vk,
                    shift,
                    ctrl,
                    alt,
                },
                tam,
                escala,
                &moneda,
                ahora,
                azar,
            ),
            CambioPin::CaracterInterior(c) => h.caracter(c, tam, escala, &moneda, ahora, azar),
            _ => Hecho::Nada,
        };
        let hecho = match cambio {
            CambioPin::ClicInterior { .. }
            | CambioPin::TeclaInterior { .. }
            | CambioPin::CaracterInterior(_) => match h.vinculo.clone() {
                None => interior(h),
                // Una lista del chat: se lee su mensaje, se cumple el toque
                // sobre lo que diga AHORA (el chat pudo cambiarlo) y se
                // guarda, todo con el cerrojo del cuaderno tomado.
                Some(v) => {
                    let mut hecho = None;
                    let mut releida = false;
                    let guardado =
                        pindesk_proyecto::cuaderno::cambiar(&v.carpeta, &v.mensaje, |m| {
                            if m.texto != h.documento {
                                h.documento = m.texto.clone();
                                releida = true;
                            }
                            let e = interior(h);
                            hecho = Some(e);
                            if e == Hecho::Guardar {
                                m.texto = h.documento.clone();
                                true
                            } else {
                                false
                            }
                        });
                    match &guardado {
                        Err(e) => {
                            tracing::warn!(?e, id, "no se pudo guardar la lista en su mensaje")
                        }
                        // Tachada en el pin: a los demas aparatos, ya.
                        Ok(Some(_)) if hecho == Some(Hecho::Guardar) => {
                            crate::sincronizar::automatica::avisar_tareas_en(&v.carpeta)
                        }
                        Ok(_) => {}
                    }
                    match hecho {
                        // Releida, hay que repintar aunque el toque no hiciera nada.
                        Some(Hecho::Nada) if releida => Hecho::Repintar,
                        Some(e) => e,
                        // El mensaje ya no esta: el pin lo dice (Android
                        // 0.242) y un clic deja elegir otra lista. Si no se
                        // pudo leer, la lista sigue viva en su copia.
                        None if matches!(guardado, Ok(None)) => {
                            h.borrada = true;
                            Hecho::Repintar
                        }
                        None => interior(h),
                    }
                }
            },
            CambioPin::RuedaInterior { delta } => {
                if h.rueda(delta, tam, escala, &moneda, ahora) {
                    Hecho::Repintar
                } else {
                    if h.rueda_agranda(&moneda, ahora) {
                        agrandar = Some(delta);
                    }
                    Hecho::Nada
                }
            }
            CambioPin::Latido => {
                // El pin ya se repinto solo; aqui solo el aviso del
                // temporizador (`onTimerFinished`: el globo en vez del toast).
                if h.vencio(&moneda, ahora) {
                    let mut titulo = pindesk_proyecto::mini::titulo(&h.documento);
                    if titulo.is_empty() {
                        titulo = textos().t(herramienta::clave_del_nombre(&h.cual));
                    }
                    let mut aviso = pindesk_shell::aviso::Aviso::sobre_la_bandeja(self.hwnd_app);
                    if let Err(e) = aviso.mostrar(&titulo, &textos().t("pin-tiempo-cumplido")) {
                        tracing::warn!(?e, "no se pudo avisar del temporizador");
                    }
                    // Y que suene aunque el globo este silenciado (el pin,
                    // ademas, se tine de rojo y parpadea).
                    pindesk_shell::aviso::sonar();
                    // Ya en cero: el latido se apaga.
                    Hecho::Repintar
                } else {
                    Hecho::Nada
                }
            }
            _ => Hecho::Nada,
        };
        match hecho {
            Hecho::Nada => {}
            Hecho::Repintar => self.colgar_herramienta(id),
            Hecho::Guardar => {
                self.colgar_herramienta(id);
                if let Err(e) = self.guardar_herramienta(id) {
                    tracing::warn!(?e, id, "no se pudo guardar la herramienta");
                }
            }
            Hecho::Cerrar => self.cerrar_uno(id),
        }
        if let Some(delta) = agrandar {
            self.zoom(id, delta, pindesk_shell::posicion_del_cursor())?;
        }
        Ok(())
    }

    /// «Convertir en…» una nota: la herramienta nace en su sitio con sus
    /// lineas, y la nota se cierra (se puede devolver con «restaurar el
    /// ultimo cerrado», como cualquier pin cerrado).
    fn convertir(&mut self, id: u64, app: MiniApp) -> Result<()> {
        let (texto, rect, escala) = {
            let pin = self.vivos.get(&id).context("la nota ya no esta abierta")?;
            let a = self.almacen.borrow();
            let e = a
                .entradas()
                .iter()
                .find(|e| e.id == id)
                .context("la nota ya no esta en el almacen")?;
            let texto = std::fs::read_to_string(a.ruta_objeto(e)).unwrap_or_default();
            (texto, pin.rect_contenido(), pin.escala_por_cien())
        };
        let disposicion = pindesk_capture::enumerar_monitores().context("sin monitores")?;
        let monitor = disposicion
            .monitores()
            .iter()
            .find(|m| m.area.interseccion(rect).is_some())
            .or_else(|| disposicion.principal())
            .copied()
            .context("sin monitor donde convertir")?;
        let donde = Punto {
            x: rect.x,
            y: rect.y,
        };
        let nuevo = self.pinear_herramienta(app, &texto, Some(donde), &monitor)?;
        tracing::info!(
            id,
            nuevo,
            herramienta = app.nombre(),
            escala,
            "nota convertida"
        );
        self.cerrar_uno(id);
        Ok(())
    }

    /// Cambia el fondo de una pizarra: se rehace la imagen del mismo tamano
    /// y lo dibujado encima se queda (`regenerateBoard` del movil).
    fn pizarra_pedida(&mut self, id: u64, color: u8, pauta: u8) -> Result<()> {
        let imagen = pizarra::fondo(color, pauta);
        let png = codificar_png(&imagen).context("no se pudo codificar la pizarra")?;
        let objeto = {
            let a = self.almacen.borrow();
            let e = a
                .entradas()
                .iter()
                .find(|e| e.id == id)
                .context("la pizarra ya no esta en el almacen")?;
            a.ruta_objeto(e)
        };
        // Primero el disco y luego la pantalla: si no se pudo guardar, el pin
        // sigue ensenando lo que de verdad hay.
        reescribir(&objeto, &png)?;
        if let Some(ruta) = self.ruta_pizarra(id) {
            reescribir(&ruta, pizarra::escribir_estado(color, pauta).as_bytes())?;
        }
        self.pizarras.insert(id, (color, pauta));
        if let Some(pin) = self.vivos.get(&id) {
            pin.poner_imagen(imagen);
            pin.poner_pizarra(Some((color, pauta)));
        }
        tracing::info!(id, color, pauta, "fondo de la pizarra cambiado");
        Ok(())
    }

    // --- El panel de propiedades de la anotacion -----------------------

    /// La ventana del panel, creada escondida: sale en cuanto hay algo que
    /// ajustar (`repintar_panel`).
    pub(super) fn panel_nuevo(&self, id: u64) -> Result<Paleta> {
        let pedidos = Rc::clone(&self.pedidos);
        let hwnd_app = self.hwnd_app;
        let panel = Paleta::nueva(
            &self.d3d,
            Rc::clone(&self.motor),
            Rect {
                x: -10_000,
                y: -10_000,
                ancho: 1,
                alto: 1,
            },
            Box::new(move |p| {
                pedidos.borrow_mut().push((id, CambioPin::PanelPulsado(p)));
                pindesk_shell::despertar(hwnd_app);
            }),
        )
        .context("no se pudo crear el panel del pin")?;
        panel.recolocar(None);
        Ok(panel)
    }

    /// Donde van el punto y el panel del pin que se anota, en el
    /// escritorio, con la escala y el rect del pin.
    fn area_del_panel(&self) -> Option<(pindesk_ui::panel_del_pin::JuntoAlPin, u32, Rect)> {
        let a = self.anotacion.as_ref()?;
        let pin = self.vivos.get(&a.id)?.rect_contenido();
        let junto = super::panel::junto_al_pin(pin, a.trabajo, a.caja.marco, a.escala_por_cien);
        Some((junto, a.escala_por_cien, pin))
    }

    /// Vuelve a montar el panel con lo de ahora (la herramienta, lo elegido)
    /// y lo pone donde toca, o lo esconde si no hay nada que ajustar.
    pub(super) fn repintar_panel(&self) {
        let Some((junto, escala, pin)) = self.area_del_panel() else {
            return;
        };
        let Some(a) = &self.anotacion else {
            return;
        };
        // Con el boton del lienzo para quitarlo y sacarlo (22-nov-2026),
        // pegado al borde del pin (12-dic-2026).
        let panel = crate::panel_dibujo::con_el_boton_de(crate::panel_dibujo::tipo::PIN, || {
            crate::panel_dibujo::con_el_punto_en(junto.punto, || {
                crate::panel_dibujo::panel_para(&a.gesto, &a.escena, junto.area_panel, escala)
            })
        });
        match panel {
            None => a.panel.recolocar(None),
            Some(panel) => {
                let marco = super::panel::marco_de(&panel, escala, pin, &junto);
                a.panel.recolocar(Some(marco));
                a.panel.poner_pintor(Box::new(move |p| {
                    p.desplazar(-(marco.x as f32), -(marco.y as f32));
                    crate::panel_dibujo::pintar(p, &panel, escala);
                    p.desplazar(0.0, 0.0);
                }));
            }
        }
    }

    /// Un clic en el panel, en coordenadas de su ventana: lo lleva por el
    /// mismo camino que el lienzo (`panel_dibujo::atender_clic`), pulsar y
    /// soltar, porque la ventanita solo avisa al soltar.
    fn panel_pulsado(&mut self, id: u64, p: Punto) -> Result<()> {
        let Some((junto, escala, pin)) = self.area_del_panel() else {
            return Ok(());
        };
        let area = junto.area_panel;
        let Some(a) = self.anotacion.as_mut().filter(|a| a.id == id) else {
            return Ok(());
        };
        use crate::panel_dibujo::ClicPanel;
        let pulsado = crate::panel_dibujo::con_el_boton_de(crate::panel_dibujo::tipo::PIN, || {
            crate::panel_dibujo::con_el_punto_en(junto.punto, || {
                let panel = crate::panel_dibujo::panel_para(&a.gesto, &a.escena, area, escala)?;
                let marco = super::panel::marco_de(&panel, escala, pin, &junto);
                let global = Punto {
                    x: p.x + marco.x,
                    y: p.y + marco.y,
                };
                let pulsado = crate::panel_dibujo::atender_clic(
                    global,
                    true,
                    &mut a.gesto,
                    &mut a.escena,
                    area,
                    escala,
                );
                let _ = crate::panel_dibujo::atender_clic(
                    global,
                    false,
                    &mut a.gesto,
                    &mut a.escena,
                    area,
                    escala,
                );
                Some(pulsado)
            })
        });
        let Some(pulsado) = pulsado else {
            return Ok(());
        };
        // Un color nuevo para lo elegido cambia el dibujo; uno para la
        // herramienta, solo el panel. Se repintan los dos: es un clic.
        if matches!(
            pulsado,
            ClicPanel::Suyo { repintar: true } | ClicPanel::Fuera { cerro: true }
        ) {
            self.repintar_anotacion(id);
        }
        self.repintar_panel();
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reescribir_deja_el_fichero_nuevo_entero_y_sin_temporal() {
        let dir = std::env::temp_dir().join(format!("pixpin-sacar-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("000001.txt");
        std::fs::write(&ruta, "viejo").unwrap();
        reescribir(&ruta, b"# Compra\n\n- [ ] pan").unwrap();
        assert_eq!(
            std::fs::read_to_string(&ruta).unwrap(),
            "# Compra\n\n- [ ] pan"
        );
        assert!(!ruta.with_extension("tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn reescribir_en_una_carpeta_que_no_existe_falla_sin_crear_nada() {
        let ruta = std::env::temp_dir()
            .join("pixpin-no-existe-jamas-8812")
            .join("x.txt");
        assert!(reescribir(&ruta, b"x").is_err());
        assert!(!ruta.exists());
    }

    #[test]
    fn la_imagen_de_la_pizarra_se_codifica_y_vuelve_igual() {
        let img: pindesk_codec::ImagenRgba = pizarra::fondo(1, 4);
        let png = codificar_png(&img).unwrap();
        let ruta = std::env::temp_dir().join(format!("pixpin-pizarra-{}.png", std::process::id()));
        std::fs::write(&ruta, &png).unwrap();
        let vuelta = pindesk_codec::cargar(&ruta).unwrap();
        std::fs::remove_file(&ruta).unwrap();
        assert_eq!((vuelta.ancho, vuelta.alto), (img.ancho, img.alto));
        assert_eq!(vuelta.pixeles, img.pixeles);
    }
}
