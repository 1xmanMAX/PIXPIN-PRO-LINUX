//! **La app de Windows para el nucleo del agente** (`pindesk_agente::App`):
//! lo que el agente lee de PinDesk y como hace lo que pide.
//!
//! **Todo lo que abre o cambia va por el canal de pedidos** (el JSON a la
//! ventana de mensajes, `asistente::acciones::mandar_a_pindesk`), y el bucle
//! principal lo hace con `pedidos::atender`, en su hilo, igual que si lo
//! pidiera el usuario desde Flow o un enlace. Asi lo que pide la pildora
//! (que vive en su propio hilo) pasa de verdad, con las ventanas del hilo
//! que toca:
//!
//! - **un archivo de un chat** se abre con el pedido `abrir` de tipo
//!   `adjunto`, que llama a la misma funcion que el chat al tocar la
//!   burbuja (`ventana_chat::abrir_el_mensaje`); con pagina o texto, en el
//!   lector (`abrir` de tipo `fichero`);
//! - un chat, con `ventana_principal`; una pantalla, con `ventana`; una
//!   seccion de Ajustes, eligiendola y abriendo Ajustes;
//! - cerrar una ventana es pedirle a ESA ventana que se cierre
//!   (`WM_CLOSE` a su cola, que la atiende su hilo);
//! - **las del asistente de siempre** (tareas, notas, mensajes, horario,
//!   capturas, PDF…) las hace el ejecutor del chat (`EjecutorDelChat`), el
//!   mismo que en el chat «Asistente», que a su vez manda sus pedidos por
//!   el mismo canal.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};

use pindesk_agente::app::{App, Archivo, Chat, Clase, Pantalla, Peticion, Seccion, Ventana};
use pindesk_frase::fechas::Momento;
use pindesk_ia::agente::Ejecutor;
use pindesk_proyecto::almacen;
use pindesk_proyecto::cuaderno::{Clase as ClaseDeMensaje, Cuaderno};
use pindesk_store::{Catalogo, Idioma, Ubicacion};
use serde_json::{Value, json};

use crate::asistente::acciones::Mandar;
use crate::asistente::ejecutor::EjecutorDelChat;
use crate::asistente::turno::Aviso;

/// Las herramientas del asistente que se ofrecen hoy (las del chat, con sus
/// filtros: lo del servidor, el navegador y la app manejable).
fn herramientas_del_asistente() -> Vec<pindesk_ia::Herramienta> {
    let mut h = crate::asistente::acciones::catalogo_filtrado();
    pindesk_ia::herramientas::para_la_nube(&mut h);
    h
}

/// **La app**, para un turno de la pildora.
pub struct AppDeWindows {
    ubicacion: Ubicacion,
    idioma: Idioma,
    mandar: Mandar,
    herramientas: Vec<pindesk_ia::Herramienta>,
    /// El ejecutor del chat (para las del asistente), al primer uso.
    ejecutor: Option<(EjecutorDelChat, Receiver<Aviso>)>,
    /// La pregunta de la pildora para lo que el ejecutor pregunte solo.
    preguntar: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    /// El agente ya pregunto por esta accion y le dijeron que si.
    ya_confirmado: Arc<AtomicBool>,
    parar: Arc<AtomicBool>,
    /// La pildora (no es una ventana de la app que cerrar).
    pildora: isize,
}

impl AppDeWindows {
    pub fn nueva(
        ubicacion: Ubicacion,
        idioma: Idioma,
        preguntar: Arc<dyn Fn(&str) -> bool + Send + Sync>,
        parar: Arc<AtomicBool>,
        pildora: isize,
    ) -> AppDeWindows {
        AppDeWindows {
            ubicacion,
            idioma,
            mandar: crate::asistente::acciones::mandar_a_pindesk(),
            herramientas: herramientas_del_asistente(),
            ejecutor: None,
            preguntar,
            ya_confirmado: Arc::new(AtomicBool::new(false)),
            parar,
            pildora,
        }
    }

    fn raiz(&self) -> &Path {
        self.ubicacion.raiz()
    }

    /// Manda un pedido al bucle principal; `Ok` si lo acepto.
    fn mandar(&self, pedido: Value) -> Result<(), String> {
        match (self.mandar)(&pedido.to_string()) {
            pindesk_shell::mensajero::respuesta::ACEPTADO => Ok(()),
            0 => Err("PinDesk no contestó (¿está cerrándose?)".into()),
            _ => Err("PinDesk no aceptó el pedido".into()),
        }
    }

    /// El chat «Asistente» (donde va lo que no dice su chat).
    fn chat_del_asistente(&self) -> String {
        almacen::Indice::leer(self.raiz())
            .proyectos
            .into_iter()
            .find(|f| f.es_asistente())
            .map(|f| f.id)
            .unwrap_or_default()
    }

    fn ejecutor(&mut self) -> &mut EjecutorDelChat {
        if self.ejecutor.is_none() {
            let (tx, rx) = channel();
            let ya = self.ya_confirmado.clone();
            let preguntar = self.preguntar.clone();
            let confirmar: crate::asistente::acciones::Confirmar =
                Box::new(move |q: &str| ya.load(Ordering::SeqCst) || preguntar(q));
            let e = EjecutorDelChat::nuevo(
                tx,
                self.chat_del_asistente(),
                Vec::new(),
                self.parar.clone(),
            )
            .en_la_nube(true)
            .con_acciones(confirmar, crate::asistente::acciones::mandar_a_pindesk())
            .con_raiz(Some(self.raiz().to_path_buf()));
            self.ejecutor = Some((e, rx));
        }
        &mut self.ejecutor.as_mut().expect("recien puesto").0
    }

    /// Una herramienta del asistente, validada con su esquema y hecha por el
    /// ejecutor del chat.
    fn herramienta(
        &mut self,
        nombre: &str,
        args: &Value,
        confirmado: bool,
    ) -> Result<String, String> {
        let cruda = pindesk_ia::motor::LlamadaCruda {
            id: format!("agente-{nombre}"),
            nombre: nombre.to_string(),
            argumentos: args.to_string(),
        };
        let v = pindesk_ia::herramientas::validar(&cruda, &self.herramientas)
            .map_err(|e| e.to_string())?;
        self.ya_confirmado.store(confirmado, Ordering::SeqCst);
        let r = self.ejecutor().ejecutar(&v.llamada);
        self.ya_confirmado.store(false, Ordering::SeqCst);
        // Lo que dejo para el chat (el texto de un OCR): al chat «Asistente».
        if let Some((_, rx)) = &self.ejecutor {
            let proyecto = self.chat_del_asistente();
            while let Ok(a) = rx.try_recv() {
                if let Aviso::TextoLeido { de, texto } = a
                    && let Err(e) = crate::ventana_chat::sin_ventana::texto_leido(
                        &self.ubicacion,
                        &proyecto,
                        &de,
                        &texto,
                    )
                {
                    tracing::warn!(?e, "agente: no se pudo dejar el texto leido");
                }
            }
        }
        r
    }
}

impl App for AppDeWindows {
    fn ve(&self, f: &str) -> bool {
        pindesk_cuenta::puede(f)
    }

    fn manejar(&self) -> bool {
        pindesk_store::cargar(&self.ubicacion)
            .map(|a| a.agente.manejar)
            .unwrap_or(true)
    }

    fn archivos(&self) -> Vec<Archivo> {
        let raiz = self.raiz();
        let mut v = Vec::new();
        for f in almacen::Indice::leer(raiz).proyectos {
            if f.es_asistente() {
                continue;
            }
            let Ok(c) = Cuaderno::leer_de(&almacen::carpeta(raiz, &f.id)) else {
                continue;
            };
            let chat = nombre_del_chat(&f, self.idioma);
            for m in &c.mensajes {
                if m.en_buzon
                    || !matches!(
                        m.clase,
                        Some(
                            ClaseDeMensaje::Archivo
                                | ClaseDeMensaje::Pagina
                                | ClaseDeMensaje::Imagen
                        )
                    )
                {
                    continue;
                }
                let Some(ruta) =
                    crate::asistente::la_app::ruta_de(raiz, &f.id, m).filter(|r| r.is_file())
                else {
                    continue;
                };
                let nombre = if m.nombre.trim().is_empty() {
                    pindesk_docs::nombre(&ruta)
                } else {
                    m.nombre.trim().to_string()
                };
                v.push(Archivo {
                    nombre,
                    ruta: ruta.display().to_string(),
                    chat_id: f.id.clone(),
                    chat: chat.clone(),
                    mensaje: m.id.clone(),
                    cuando: m.cuando,
                });
            }
        }
        v
    }

    fn chats(&self) -> Vec<Chat> {
        almacen::Indice::leer(self.raiz())
            .proyectos
            .iter()
            .map(|f| Chat {
                id: f.id.clone(),
                nombre: nombre_del_chat(f, self.idioma),
                cuando: f.tocado,
            })
            .collect()
    }

    fn ventanas(&self) -> Vec<Ventana> {
        let registradas = crate::grupos_ventanas::abiertas();
        let chat = crate::al_frente::chat();
        let ajustes = crate::ventana_ajustes::abierta();
        pindesk_shell::colocacion::ventanas_del_proceso()
            .into_iter()
            .filter(|h| *h != self.pildora && pindesk_shell::colocacion::es_principal(*h))
            .map(|hw| {
                let titulo = pindesk_shell::colocacion::titulo(hw);
                let (clase, documento) = if chat.as_ref().is_some_and(|(c, _)| *c == hw) {
                    (Clase::Chat, None)
                } else if ajustes.is_some_and(|(a, _)| a == hw) {
                    (Clase::Ajustes, None)
                } else {
                    match registradas.iter().find(|(_, w)| *w == hw).map(|(c, _)| c) {
                        Some(crate::grupos_ventanas::Clase::Lector { ruta }) => {
                            (Clase::Lector, Some(ruta.display().to_string()))
                        }
                        Some(crate::grupos_ventanas::Clase::Lienzo { .. }) => (Clase::Lienzo, None),
                        Some(crate::grupos_ventanas::Clase::Nota { .. }) => (Clase::Nota, None),
                        Some(crate::grupos_ventanas::Clase::Pin { .. }) | None => {
                            (Clase::Otra, None)
                        }
                    }
                };
                Ventana {
                    id: hw as i64,
                    titulo,
                    clase,
                    documento,
                }
            })
            .collect()
    }

    fn secciones(&self) -> Vec<Seccion> {
        crate::ventana_ajustes::secciones(&Catalogo::nuevo(self.idioma))
            .into_iter()
            .map(|(id, titulo)| Seccion {
                id: id.to_string(),
                titulo,
            })
            .collect()
    }

    fn esquema(&self, h: &str) -> Option<Value> {
        self.herramientas
            .iter()
            .find(|x| x.nombre == h)
            .map(|x| json!({"descripcion": x.descripcion, "parametros": x.parametros}))
    }

    fn ahora(&self) -> Momento {
        Momento::de_ms_locales(pindesk_shell::entorno::ahora_local_ms())
    }

    // **Los conectores** (Android `751dab1a`): las herramientas encendidas
    // de los servidores MCP del usuario (`crate::conectores`).
    fn conectores(&self) -> Vec<pindesk_agente::conectores::AccionDeConector> {
        crate::conectores::acciones()
    }

    fn usar_conector(
        &mut self,
        a: &pindesk_agente::conectores::AccionDeConector,
        args: &Value,
    ) -> Result<pindesk_agente::conectores::ResultadoMcp, pindesk_agente::conectores::ErrorMcp>
    {
        crate::conectores::usar(a, args)
    }

    fn mirar(
        &mut self,
        p: pindesk_agente::vista_precisa::Presupuesto,
    ) -> Result<pindesk_agente::Mirada, String> {
        super::ver::mirar_con_precision(p).map_err(|e| format!("no se pudo mirar la ventana: {e}"))
    }

    fn de_cerca(&mut self, z: &pindesk_agente::DeCerca) -> Result<pindesk_agente::Imagen, String> {
        // **Del documento**: la hoja repintada a lo que se pide, con lo
        // anotado encima (como la ve el usuario, pero nitida).
        if let Some((e, k)) = &z.en_capa
            && let (Some(ruta), Some(hoja)) = (e.documento.as_deref(), e.parte)
        {
            match repintar(
                self.raiz(),
                Path::new(ruta),
                hoja,
                e,
                *k,
                z.ancho.max(z.alto),
            ) {
                Ok(img) => return Ok(img),
                Err(err) => {
                    tracing::info!(%err, "agente: no se pudo repintar la hoja; de la pantalla")
                }
            }
        }
        let (bytes, ancho, alto, en_ventana) =
            super::ver::de_cerca(z.clave, z.en_ventana, z.ancho, z.alto)?;
        Ok(pindesk_agente::Imagen {
            bytes,
            mime: "image/jpeg".into(),
            ancho,
            alto,
            fuente: "de la pantalla, a su resolución de verdad".into(),
            en_ventana,
        })
    }

    /// La imagen que va con lo guardado, en la carpeta del agente (la unica
    /// de la que `nota_en_chat` adjunta); lo de mas de un dia se borra.
    fn guardar_imagen(&mut self, bytes: &[u8], mime: &str) -> Result<String, String> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static CUENTA: AtomicU64 = AtomicU64::new(0);
        let carpeta = crate::asistente::la_app::chats::carpeta_de_imagenes();
        std::fs::create_dir_all(&carpeta).map_err(|e| e.to_string())?;
        if let Ok(l) = std::fs::read_dir(&carpeta) {
            let dia = std::time::Duration::from_secs(24 * 3600);
            for f in l.flatten() {
                let viejo = f
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|d| d > dia);
                if viejo {
                    let _ = std::fs::remove_file(f.path());
                }
            }
        }
        let ext = if mime == "image/png" { "png" } else { "jpg" };
        let ruta = carpeta.join(format!(
            "imagen-{}-{}.{ext}",
            pindesk_shell::entorno::ahora_utc_ms(),
            CUENTA.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::write(&ruta, bytes).map_err(|e| e.to_string())?;
        Ok(ruta.to_string_lossy().into_owned())
    }

    fn jpeg(&self, rgba: &[u8], ancho: u32, alto: u32) -> Result<(Vec<u8>, String), String> {
        let img = pindesk_codec::ImagenRgba {
            ancho,
            alto,
            pixeles: rgba.to_vec(),
        };
        pindesk_codec::imagen::codificar_jpg(&img, super::ver::CALIDAD_PRECISA)
            .map(|b| (b, "image/jpeg".to_string()))
            .map_err(|e| format!("no se pudo hacer el JPEG: {e:?}"))
    }

    /// El texto de cada pagina del documento (para «el ejercicio 3 del tema
    /// 4»): lo mismo que lee el asistente, juntado por pagina.
    fn paginas(&mut self, ruta: &str) -> Result<Vec<String>, String> {
        let unidades = crate::asistente::documentos::leer_fichero(Path::new(ruta))?;
        Ok(por_pagina(
            unidades.into_iter().map(|u| (u.pagina, u.texto)),
        ))
    }

    fn hacer(&mut self, p: Peticion) -> Result<String, String> {
        match p {
            Peticion::AbrirDocumento {
                archivo,
                pagina,
                buscar,
            } => {
                if !Path::new(&archivo.ruta).is_file() {
                    return Err(format!("«{}» ya no está en este PC", archivo.nombre));
                }
                let pedido = if pagina.is_some() || buscar.is_some() || archivo.mensaje.is_empty() {
                    // En el lector, en esa pagina o buscando.
                    json!({"pindesk": 1, "accion": "abrir", "que": {"tipo": "fichero", "ruta": archivo.ruta, "pagina": pagina, "buscar": buscar}})
                } else {
                    // Como al tocar su burbuja en el chat.
                    json!({"pindesk": 1, "accion": "abrir", "que": {"tipo": "adjunto", "proyecto": archivo.chat_id, "codigo": archivo.mensaje}})
                };
                self.mandar(pedido)?;
                Ok(String::new())
            }
            Peticion::AbrirChat(c) => {
                self.mandar(
                    json!({"pindesk": 1, "accion": "ventana_principal", "proyecto": c.id}),
                )?;
                Ok(String::new())
            }
            Peticion::AbrirPantalla(p) => {
                let pedido = match p {
                    Pantalla::Chats => json!({"pindesk": 1, "accion": "ventana_principal"}),
                    Pantalla::Guardados | Pantalla::Asistente => {
                        let indice = almacen::Indice::leer(self.raiz());
                        let id = indice
                            .proyectos
                            .iter()
                            .find(|f| {
                                if p == Pantalla::Guardados {
                                    f.es_guardados()
                                } else {
                                    f.es_asistente()
                                }
                            })
                            .map(|f| f.id.clone());
                        json!({"pindesk": 1, "accion": "ventana_principal", "proyecto": id})
                    }
                    Pantalla::Tareas => {
                        json!({"pindesk": 1, "accion": "ventana", "cual": "tareas"})
                    }
                    Pantalla::Horario => {
                        json!({"pindesk": 1, "accion": "ventana", "cual": "horario"})
                    }
                    Pantalla::Galeria => {
                        json!({"pindesk": 1, "accion": "ventana", "cual": "galeria"})
                    }
                    Pantalla::Lecciones => {
                        json!({"pindesk": 1, "accion": "ventana", "cual": "lecciones"})
                    }
                    Pantalla::Timeline => {
                        json!({"pindesk": 1, "accion": "ventana", "cual": "timeline"})
                    }
                    Pantalla::Buscador => {
                        json!({"pindesk": 1, "accion": "ventana", "cual": "buscar"})
                    }
                    Pantalla::Sincronizar => {
                        json!({"pindesk": 1, "accion": "ventana", "cual": "sincronizar"})
                    }
                    Pantalla::Ajustes => {
                        json!({"pindesk": 1, "accion": "ventana", "cual": "ajustes"})
                    }
                    Pantalla::Grabadora => {
                        json!({"pindesk": 1, "accion": "ventana", "cual": "clase"})
                    }
                };
                self.mandar(pedido)?;
                Ok(String::new())
            }
            Peticion::AbrirAjuste(s) => {
                if !crate::ventana_ajustes::ir_a_seccion(&s.id) {
                    return Err(format!("no hay ninguna sección de Ajustes «{}»", s.id));
                }
                self.mandar(json!({"pindesk": 1, "accion": "ventana", "cual": "ajustes"}))?;
                Ok(String::new())
            }
            Peticion::AbrirWeb { url, .. } => {
                crate::navegar::abrir_web(&url)?;
                Ok(String::new())
            }
            Peticion::CerrarVentana(v) => cerrar(v.id as isize),
            Peticion::TraerVentana(v) => {
                pindesk_shell::overlay::VentanaOverlay::restaurar_de_hwnd(
                    windows::Win32::Foundation::HWND(v.id as isize as *mut _),
                );
                Ok(String::new())
            }
            Peticion::Herramienta {
                nombre,
                args,
                confirmado,
            } => self.herramienta(&nombre, &args, confirmado),
        }
    }
}

/// El nombre de un chat como se ve («Mensajes guardados» en su idioma).
/// Junta los trozos por pagina (desde 1). Lo que no tiene pagina (un Word,
/// un texto) es todo una sola.
fn por_pagina(trozos: impl Iterator<Item = (Option<u32>, String)>) -> Vec<String> {
    let mut paginas: Vec<String> = Vec::new();
    for (pagina, texto) in trozos {
        let i = pagina.map_or(paginas.len().max(1), |p| p.max(1) as usize) - 1;
        if paginas.len() <= i {
            paginas.resize(i + 1, String::new());
        }
        if !paginas[i].is_empty() {
            paginas[i].push('\n');
        }
        paginas[i].push_str(&texto);
    }
    paginas
}

fn nombre_del_chat(f: &almacen::Ficha, idioma: Idioma) -> String {
    if f.es_guardados() {
        Catalogo::nuevo(idioma).t("lista-icono-mensajes")
    } else {
        f.nombre.clone()
    }
}

/// **Cierra una ventana de la app**: se le pide a ella (su hilo atiende el
/// `WM_CLOSE` como si se pulsara su ✕), solo si es de este proceso.
fn cerrar(h: isize) -> Result<String, String> {
    if pindesk_shell::colocacion::pedir_que_se_cierre(h) {
        Ok(String::new())
    } else {
        Err("esa ventana ya no está abierta".into())
    }
}

/// **La hoja `hoja` de un PDF repintada** en la caja `k` (unidades de la
/// capa, `e.caja` la hoja entera) a `lado` px de lado mayor, con lo anotado
/// encima (`asistente::ojos`, el mismo pintor que el lienzo).
fn repintar(
    raiz: &Path,
    ruta: &Path,
    hoja: usize,
    e: &pindesk_agente::vista_precisa::Encaje,
    k: pindesk_agente::vista_precisa::Caja,
    lado: u32,
) -> Result<pindesk_agente::Imagen, String> {
    let (w, h) = (e.caja.ancho().max(1e-6), e.caja.alto().max(1e-6));
    let trozo = (
        (k.x0 / w) as f32,
        (k.y0 / h) as f32,
        (k.ancho() / w) as f32,
        (k.alto() / h) as f32,
    );
    let lado = lado.clamp(64, 4096);
    let largo = k.ancho().max(k.alto()).max(1e-6);
    let (pw, ph) = (
        ((k.ancho() / largo * lado as f64).round() as u32).max(1),
        ((k.alto() / largo * lado as f64).round() as u32).max(1),
    );
    let img = pindesk_pdf::Documento::abrir(ruta)
        .and_then(|d| d.renderizar_trozo(hoja as u32, trozo, pw, ph))
        .map_err(|e| format!("no se pudo pintar la hoja: {e}"))?;
    let d =
        crate::lector_pdf_proyecto::DondeVa::de(raiz, ruta, pindesk_shell::entorno::ahora_utc_ms());
    let capa = d.leer_capa(
        ruta,
        hoja,
        crate::anotado_del_adjunto::espacios_de_ahora(ruta),
        h as f32,
    );
    let caja = (k.x0 as f32, k.y0 as f32, k.x1 as f32, k.y1 as f32);
    let mut enc = crate::asistente::ojos::copiar(&capa.escena, caja, (0.0, 0.0), false, |_| None);
    enc.fondo = Some((img, caja));
    enc.lado = lado;
    let v = crate::asistente::ojos::pintar(enc)?;
    Ok(pindesk_agente::Imagen {
        bytes: v.png,
        mime: "image/png".into(),
        ancho: v.ancho,
        alto: v.alto,
        fuente: format!("repintada del documento (página {})", hoja + 1),
        en_ventana: e.a_ventana.caja(k),
    })
}

#[cfg(test)]
mod pruebas {
    use super::por_pagina;

    #[test]
    fn junta_el_texto_por_pagina() {
        let p = por_pagina(
            [
                (Some(1), "a".to_string()),
                (Some(1), "b".to_string()),
                (Some(3), "c".to_string()),
            ]
            .into_iter(),
        );
        assert_eq!(p, vec!["a\nb".to_string(), String::new(), "c".to_string()]);
        let sin = por_pagina([(None, "x".to_string()), (None, "y".to_string())].into_iter());
        assert_eq!(sin, vec!["x\ny".to_string()]);
    }
}
