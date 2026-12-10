//! **Lo que crea el asistente, en el chat** (7-nov-2026, puerto de
//! `asistente/ArtefactosDelChat.kt` de Android v0.176.0). Cada archivo de
//! `pindesk_ia::artefactos` entra como un adjunto mas, del aparato «IA», y
//! se abre con su visor (la miniapp en el visor de HTML, el PDF en el
//! lector, el DXF en el de planos). Crear otra vez el mismo nombre en el
//! mismo chat lo **reemplaza** (la misma burbuja): asi «cambiale el color»
//! no llena el chat de copias.
//!
//! Editar y leer valen tambien para los archivos de texto que el usuario
//! adjunto, siempre que vivan dentro de los datos de PinDesk (nunca un
//! fichero de fuera).
//!
//! Corre en el hilo del turno: escribe en el disco del chat y le cuenta a la
//! ventana lo nuevo por [`Aviso::Archivo`], que lo pone en la conversacion
//! abierta sin releerla.
//!
//! Desde Android v0.180.0 (commit da672680): **Python** (`ejecutar_python`,
//! Pyodide en un WebView2 sin pantalla: lo del chat va a `entrada/` y lo que
//! guarda vuelve al chat), **fotos en un PDF** (`juntar_en_pdf`) y **la
//! prueba en vivo** (`en_vivo`): de cada miniapp, PDF, plano o grafico sale
//! una foto que va al modelo con el resultado.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::Duration;

use pindesk_ia::artefactos::{self as art, Pedido, dxf, juntar, python};
use pindesk_proyecto::almacen;
use pindesk_proyecto::cuaderno::{self, Cuaderno, Mensaje};

use super::chat::APARATO;
use super::turno::Aviso;

/// Lo mas que se espera al navegador para hacer un PDF.
const TOPE_PDF: Duration = Duration::from_secs(60);

/// **Hace una de las siete** en el chat `proyecto`. `Ok`: lo que se le
/// cuenta al modelo (con la revision); `Err`, el motivo. En `captura` deja
/// la foto de lo hecho (JPEG), si es algo que se ve: va al modelo con el
/// resultado.
#[cfg_attr(not(test), allow(dead_code))]
pub fn hacer(
    p: &Pedido,
    raiz: &Path,
    proyecto: &str,
    tx: &Sender<Aviso>,
    captura: &mut Option<Vec<u8>>,
) -> Result<String, String> {
    hacer_parando(p, raiz, proyecto, tx, captura, &AtomicBool::new(false))
}

/// Como [`hacer`], con el «parar» del usuario (un documento de la nube
/// tarda minutos).
pub fn hacer_parando(
    p: &Pedido,
    raiz: &Path,
    proyecto: &str,
    tx: &Sender<Aviso>,
    captura: &mut Option<Vec<u8>>,
    parar: &AtomicBool,
) -> Result<String, String> {
    *captura = None;
    let chat = Chat { raiz, proyecto, tx };
    // Preguntar al plano y mirar una zona: con o sin chat (el plano puede
    // ser el abierto en el visor).
    if let Pedido::AlPlano(p) = p {
        // Lo que el usuario acaba de adjuntar manda (Android 4a2e2b0d):
        // antes que lo abierto en el visor y que lo que hizo el asistente.
        let (archivos, del_turno) = if proyecto.trim().is_empty() {
            (Vec::new(), 0)
        } else {
            let desde = chat.ultima_respuesta();
            super::planos::por_turno(
                chat.archivos()
                    .into_iter()
                    .map(|(m, f)| {
                        let del_asistente = super::chat::es_del_asistente(&m);
                        (m.nombre, f, del_asistente, m.cuando)
                    })
                    .collect(),
                desde,
            )
        };
        return super::planos::hacer_en_turno(p, raiz, &archivos, del_turno, captura);
    }
    if proyecto.trim().is_empty() {
        return Err("aqui no hay un chat donde dejar el archivo; pidelo desde un chat".into());
    }
    match p {
        Pedido::Crear {
            nombre,
            contenido,
            descripcion,
        } => {
            let (reemplazado, _) = chat.guardar(nombre, contenido.as_bytes(), descripcion)?;
            let mut dicho = art::resultado_crear(nombre, contenido, reemplazado);
            dicho.push_str(&en_vivo(nombre, contenido, captura));
            Ok(dicho)
        }
        Pedido::Editar { nombre, cambios } => chat.editar(nombre, cambios, captura),
        Pedido::Leer {
            nombre,
            desde,
            hasta,
        } => chat.leer(nombre.as_deref(), *desde, *hasta),
        Pedido::Pdf {
            nombre,
            html,
            papel,
            horizontal,
        } => {
            let temporal = pindesk_web::imprimir::temporal();
            let (ancho, alto) = papel.pulgadas();
            let hecho = pindesk_web::imprimir::html_a_pdf(
                html,
                &temporal,
                pindesk_web::imprimir::Hoja {
                    ancho,
                    alto,
                    horizontal: *horizontal,
                },
                TOPE_PDF,
            )
            .map_err(|e| format!("no salio el PDF: {e}"))
            .and_then(|()| std::fs::read(&temporal).map_err(|e| format!("no salio el PDF: {e}")));
            if hecho.is_ok() {
                *captura = super::en_vivo::pdf(&temporal);
            }
            let _ = std::fs::remove_file(&temporal);
            let bytes = hecho?;
            let (reemplazado, _) = chat.guardar(nombre, &bytes, "")?;
            Ok(art::resultado_pdf(
                nombre,
                art::hojas_de_pdf(&bytes),
                *papel,
                *horizontal,
                bytes.len(),
                html,
                reemplazado,
                captura.is_some(),
            ))
        }
        Pedido::Plano { nombre, plano } => {
            let texto = dxf::escribir(plano);
            let (reemplazado, _) = chat.guardar(nombre, texto.as_bytes(), "")?;
            *captura = super::en_vivo::plano(plano);
            Ok(art::resultado_plano(
                nombre,
                plano,
                reemplazado,
                captura.is_some(),
            ))
        }
        Pedido::Python {
            codigo,
            archivos,
            paquetes,
        } => chat.python(codigo, archivos, paquetes, captura),
        Pedido::Juntar {
            nombre,
            titulo,
            imagenes,
            ultimas,
            por_hoja,
            pies,
            papel,
            horizontal,
        } => chat.juntar(
            &Fotos {
                nombre,
                titulo,
                imagenes,
                ultimas: *ultimas,
                por_hoja: *por_hoja,
                pies,
                papel: *papel,
                horizontal: *horizontal,
            },
            captura,
        ),
        Pedido::Documento {
            tipos,
            pedido,
            nombre,
            archivos,
        } => chat.documento(tipos, pedido, nombre.as_deref(), archivos, captura, parar),
        // Preguntar a una clase grabada del chat, con su memoria.
        Pedido::Clase { clase, pregunta } => {
            let c = Cuaderno::leer_de(&chat.carpeta()).unwrap_or_default();
            super::clase::contestar(raiz, &c.mensajes, clase.as_deref(), pregunta)
        }
        // Ya se hizo arriba (con o sin chat).
        Pedido::AlPlano(p) => super::planos::hacer(p, raiz, &[], captura),
    }
}

/// **La prueba en vivo** de una miniapp o un SVG (`en_vivo`): sus errores de
/// JavaScript al abrirla, y su foto en `captura`. Vacio si no es algo que se
/// vea o no se pudo abrir.
fn en_vivo(nombre: &str, texto: &str, captura: &mut Option<Vec<u8>>) -> String {
    match super::en_vivo::miniapp(nombre, texto) {
        Some((dicho, foto)) => {
            *captura = foto;
            dicho
        }
        None => String::new(),
    }
}

/// Lo de `juntar_en_pdf`, ya validado.
struct Fotos<'a> {
    nombre: &'a str,
    titulo: &'a str,
    imagenes: &'a [String],
    ultimas: usize,
    por_hoja: usize,
    pies: &'a [String],
    papel: art::Papel,
    horizontal: bool,
}

/// Una imagen de 1 px blanca: la foto que no se pudo leer deja su hueco y
/// su pie.
const SIN_FOTO: &str =
    "data:image/gif;base64,R0lGODlhAQABAIAAAP///wAAACH5BAEAAAAALAAAAAABAAEAAAICRAEAOw==";

struct Chat<'a> {
    raiz: &'a Path,
    proyecto: &'a str,
    tx: &'a Sender<Aviso>,
}

impl Chat<'_> {
    fn carpeta(&self) -> PathBuf {
        almacen::carpeta(self.raiz, self.proyecto)
    }

    /// **Todo lo del chat con su fichero** en este equipo (archivos y fotos),
    /// del mas nuevo al mas viejo, con el nombre que se le ve: el suyo o, si
    /// no tiene (una foto pegada), el de su fichero.
    fn con_fichero(&self) -> Vec<(String, Mensaje, PathBuf)> {
        let c = Cuaderno::leer_de(&self.carpeta()).unwrap_or_default();
        let mut v: Vec<(String, Mensaje, PathBuf)> = c
            .mensajes
            .into_iter()
            .filter(|m| m.ruta.as_deref().is_some_and(|r| !r.is_empty()) && !m.en_buzon)
            .filter_map(|m| {
                let f = crate::ventana_chat::fichero_del_mensaje(self.raiz, self.proyecto, &m)?;
                let n = if m.nombre.trim().is_empty() {
                    f.file_name()?.to_string_lossy().to_string()
                } else {
                    m.nombre.clone()
                };
                Some((n, m, f))
            })
            .collect();
        v.sort_by_key(|(_, m, _)| std::cmp::Reverse(m.cuando));
        v
    }

    /// **Un archivo o una foto del chat por su nombre** (como en Android):
    /// igual sin mirar mayusculas, con otra extension o el unico que lo
    /// contiene.
    fn cualquiera(&self, nombre: &str) -> Option<(String, PathBuf)> {
        let n = nombre.trim().to_lowercase();
        let base = |s: &str| match s.rfind('.') {
            Some(i) if i > 0 => s[..i].to_string(),
            _ => s.to_string(),
        };
        let b = base(&n);
        let todos: Vec<(String, PathBuf)> = self
            .con_fichero()
            .into_iter()
            .map(|(n, _, f)| (n, f))
            .collect();
        let i = todos
            .iter()
            .position(|(x, _)| x.to_lowercase() == n)
            .or_else(|| todos.iter().position(|(x, _)| base(&x.to_lowercase()) == b))
            .or_else(|| {
                let v: Vec<usize> = (0..todos.len())
                    .filter(|&i| todos[i].0.to_lowercase().contains(&b))
                    .collect();
                (v.len() == 1).then(|| v[0])
            })?;
        todos.into_iter().nth(i)
    }

    /// Los archivos del chat que estan en este equipo, del mas nuevo al mas
    /// viejo, con su fichero.
    /// Cuando contesto el asistente por ultima vez en este chat (ms); 0 si
    /// nunca. Lo de despues es lo del turno.
    fn ultima_respuesta(&self) -> i64 {
        Cuaderno::leer_de(&self.carpeta())
            .map(|c| {
                c.mensajes
                    .iter()
                    .filter(|m| super::chat::es_del_asistente(m) && m.ruta.is_none())
                    .map(|m| m.cuando)
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0)
    }

    fn archivos(&self) -> Vec<(Mensaje, PathBuf)> {
        let c = Cuaderno::leer_de(&self.carpeta()).unwrap_or_default();
        let mut v: Vec<(Mensaje, PathBuf)> = c
            .mensajes
            .into_iter()
            .filter(|m| m.ruta.as_deref().is_some_and(|r| !r.is_empty()) && !m.nombre.is_empty())
            .filter_map(|m| {
                let f = crate::ventana_chat::fichero_del_mensaje(self.raiz, self.proyecto, &m)?;
                Some((m, f))
            })
            .collect();
        v.sort_by_key(|(m, _)| std::cmp::Reverse(m.cuando));
        v
    }

    /// El archivo con ese nombre: igual, sin mirar mayusculas, con otra
    /// extension o el unico que lo contiene (el mas reciente).
    fn buscar(&self, nombre: &str) -> Option<(Mensaje, PathBuf)> {
        let todos = self.archivos();
        let n = nombre.trim();
        let bajo = n.to_lowercase();
        let base = |s: &str| match s.rfind('.') {
            Some(i) if i > 0 => s[..i].to_string(),
            _ => s.to_string(),
        };
        let b = base(&bajo);
        let pos = todos
            .iter()
            .position(|(m, _)| m.nombre == n)
            .or_else(|| {
                todos
                    .iter()
                    .position(|(m, _)| m.nombre.to_lowercase() == bajo)
            })
            .or_else(|| {
                todos
                    .iter()
                    .position(|(m, _)| base(&m.nombre.to_lowercase()) == b)
            })
            .or_else(|| {
                let v: Vec<usize> = todos
                    .iter()
                    .enumerate()
                    .filter(|(_, (m, _))| m.nombre.to_lowercase().contains(&b))
                    .map(|(i, _)| i)
                    .collect();
                (v.len() == 1).then(|| v[0])
            })?;
        todos.into_iter().nth(pos)
    }

    /// Los de texto y los PDF, para que el modelo sepa cuales hay.
    fn lista(&self) -> String {
        let t: Vec<(Mensaje, PathBuf)> = self
            .archivos()
            .into_iter()
            .filter(|(m, _)| art::es_texto(&m.nombre) || art::extension(&m.nombre) == "pdf")
            .take(30)
            .collect();
        if t.is_empty() {
            return "No hay archivos de texto en este chat.".into();
        }
        let mut s = String::from("Archivos del chat (del mas nuevo al mas viejo):");
        for (m, f) in t {
            let bytes = std::fs::metadata(&f).map_or(m.bytes.max(0) as usize, |x| x.len() as usize);
            s.push_str(&format!(
                "\n- {} ({} KB{})",
                m.nombre,
                art::kb(bytes),
                if m.aparato.as_deref() == Some(APARATO) {
                    ", tuyo"
                } else {
                    ""
                }
            ));
        }
        s
    }

    /// Dentro de los datos de PinDesk: lo unico que se puede reescribir.
    fn es_de_la_app(&self, f: &Path) -> bool {
        match (f.canonicalize(), self.raiz.canonicalize()) {
            (Ok(f), Ok(r)) => f.starts_with(r),
            _ => false,
        }
    }

    fn avisar(&self, mensaje: Mensaje, reemplazado: bool) {
        let _ = self.tx.send(Aviso::Archivo {
            proyecto: self.proyecto.to_string(),
            mensaje,
            reemplazado,
        });
    }

    /// **Deja `bytes` en el chat como `nombre`**: si el asistente ya hizo
    /// uno con ese nombre en este chat, lo reemplaza (la misma burbuja); si
    /// no, uno nuevo. Devuelve si reemplazo y su fichero.
    fn guardar(
        &self,
        nombre: &str,
        bytes: &[u8],
        descripcion: &str,
    ) -> Result<(bool, Option<PathBuf>), String> {
        let previo = self.archivos().into_iter().find(|(m, _)| {
            m.aparato.as_deref() == Some(APARATO) && m.nombre.eq_ignore_ascii_case(nombre)
        });
        if let Some((m, f)) = previo
            && self.es_de_la_app(&f)
        {
            std::fs::write(&f, bytes)
                .map_err(|e| format!("no se pudo escribir «{nombre}»: {e}"))?;
            let nuevo = cuaderno::cambiar(&self.carpeta(), &m.id, |m| {
                m.bytes = bytes.len() as i64;
                if !descripcion.trim().is_empty() {
                    m.texto = descripcion.trim().to_string();
                }
                true
            })
            .map_err(|e| format!("no se pudo apuntar «{nombre}» en el chat: {e}"))?;
            self.avisar(nuevo.unwrap_or(m), true);
            return Ok((true, Some(f)));
        }
        let numero = crate::ventana_chat::siguiente_numero_en(self.raiz, self.proyecto)
            .map_err(|e| format!("no se pudo leer el chat: {e}"))?;
        let m = crate::ventana_chat::adjuntar_con_pie(
            self.raiz,
            self.proyecto,
            APARATO,
            nombre,
            bytes,
            numero,
            descripcion,
            None,
        )
        .map_err(|e| format!("no se pudo dejar «{nombre}» en el chat: {e}"))?;
        let f = crate::ventana_chat::fichero_del_mensaje(self.raiz, self.proyecto, &m);
        self.avisar(m, false);
        Ok((false, f))
    }

    fn de_texto(&self, nombre: &str) -> Result<(Mensaje, PathBuf), String> {
        let (m, f) = self.buscar(nombre).ok_or_else(|| {
            format!(
                "no hay ningun archivo «{nombre}» en este chat. {}",
                self.lista()
            )
        })?;
        if art::extension(&m.nombre) == "pdf" {
            return Err(format!("«{}» es un PDF: para leerlo usa ocr", m.nombre));
        }
        if !art::es_texto(&m.nombre) {
            return Err(format!("«{}» no es un archivo de texto", m.nombre));
        }
        Ok((m, f))
    }

    fn leer_texto(f: &Path, nombre: &str) -> Result<String, String> {
        if std::fs::metadata(f).is_ok_and(|x| x.len() > art::MAX_AL_LEER) {
            return Err(format!("«{nombre}» es demasiado grande para leerlo entero"));
        }
        let bytes = std::fs::read(f).map_err(|e| format!("no se pudo leer «{nombre}»: {e}"))?;
        String::from_utf8(bytes).map_err(|_| format!("«{nombre}» no es texto UTF-8"))
    }

    fn editar(
        &self,
        nombre: &str,
        cambios: &[art::Cambio],
        captura: &mut Option<Vec<u8>>,
    ) -> Result<String, String> {
        let (m, f) = self.de_texto(nombre).map_err(|e| {
            e.replace(
                "no es un archivo de texto",
                "no es un archivo de texto que se pueda editar",
            )
        })?;
        if !self.es_de_la_app(&f) {
            return Err(format!(
                "«{}» no esta dentro de PinDesk: no se puede cambiar",
                m.nombre
            ));
        }
        let antes = Self::leer_texto(&f, &m.nombre)?;
        let (despues, hechos) = art::editar(&antes, cambios)?;
        std::fs::write(&f, despues.as_bytes())
            .map_err(|e| format!("no se pudo escribir «{}»: {e}", m.nombre))?;
        let nuevo = cuaderno::cambiar(&self.carpeta(), &m.id, |x| {
            x.bytes = despues.len() as i64;
            true
        })
        .ok()
        .flatten();
        let mut dicho = art::resultado_editar(&m.nombre, &despues, hechos);
        dicho.push_str(&en_vivo(&m.nombre, &despues, captura));
        self.avisar(nuevo.unwrap_or(m), true);
        Ok(dicho)
    }

    // ------------------------------------------------------------------ Python

    /// **Corre el programa** en el Python sin pantalla (`pindesk_web`): los
    /// `archivos` del chat van a `entrada/`; cada archivo que guarde queda en
    /// el chat, y del primero que se vea sale la captura.
    fn python(
        &self,
        codigo: &str,
        archivos: &[String],
        paquetes: &[String],
        captura: &mut Option<Vec<u8>>,
    ) -> Result<String, String> {
        let mut entradas = Vec::new();
        let mut faltan = Vec::new();
        let mut total = 0u64;
        for n in archivos {
            let Some((nombre, f)) = self.cualquiera(n) else {
                faltan.push(n.clone());
                continue;
            };
            total += std::fs::metadata(&f).map_or(0, |m| m.len());
            if total > python::MAX_ENTRADA {
                return Err("los archivos pasan de 40 MB: pasa menos".into());
            }
            let bytes =
                std::fs::read(&f).map_err(|e| format!("no se pudo leer «{nombre}»: {e}"))?;
            entradas.push(python::Archivo {
                nombre: art::nombre_limpio(&nombre, None),
                bytes,
            });
        }
        if !faltan.is_empty() {
            return Err(python::faltan(&faltan, &self.lista()));
        }
        let pedido = python::pedido(codigo, &entradas, paquetes);
        drop(entradas);
        let r = match pindesk_web::sin_pantalla::python(
            python::PAGINA,
            pedido,
            Duration::from_secs(python::TOPE_SEGUNDOS),
            Duration::from_secs(if pindesk_render::memoria::cuidadoso() {
                python::VIVO_SIN_USO_CUIDADOSO_SEGUNDOS
            } else {
                python::VIVO_SIN_USO_SEGUNDOS
            }),
        ) {
            Ok(json) => python::leer(&json),
            Err(pindesk_web::ErrorWeb::SinRuntime) => python::Resultado::fallo(
                "No se pudo abrir Python: falta el runtime de WebView2 en este equipo",
            ),
            Err(pindesk_web::ErrorWeb::Navegacion(m))
                if m.contains("a tiempo") || m.contains("no contesto") =>
            {
                python::Resultado::fallo(python::tardo_demasiado())
            }
            Err(e) => python::Resultado::fallo(format!("No se pudo abrir Python: {e}")),
        };
        let mut creados = Vec::new();
        for a in &r.archivos {
            let nombre = art::nombre_limpio(&a.nombre, None);
            let (_, f) = self.guardar(&nombre, &a.bytes, "")?;
            creados.push((nombre, a.bytes.len()));
            if captura.is_none()
                && let Some(f) = f
            {
                *captura = super::en_vivo::de_archivo(&f);
            }
        }
        python::para_el_modelo(&r, &creados, captura.is_some())
    }

    // ------------------------------------------------------------ fotos a PDF

    /// **Fotos en un PDF** (sin internet): cada foto se lee derecha segun su
    /// EXIF y reducida (`juntar::LADO`), va dentro del HTML de
    /// `juntar::html` y el navegador lo pasa a PDF como `crear_pdf`.
    /// **Un Excel, Word, PowerPoint o PDF de verdad** (12-nov-2026, Android
    /// v0.206), hecho por el servidor de PinDesk con las skills de Claude
    /// (`pindesk_artefactos::documento`): se pide, se espera preguntando y
    /// los archivos entran al chat como un adjunto mas. Si el servidor no
    /// puede, el error le dice al modelo que lo haga con Python.
    fn documento(
        &self,
        tipos: &[String],
        pedido: &str,
        nombre: Option<&str>,
        archivos: &[String],
        captura: &mut Option<Vec<u8>>,
        parar: &AtomicBool,
    ) -> Result<String, String> {
        use pindesk_ia::artefactos::documento as doc;
        let mut contexto = String::new();
        for n in archivos {
            let (m, f) = self.de_texto(n)?;
            let t = Chat::leer_texto(&f, &m.nombre)?;
            contexto.push_str(&format!("## {}\n", m.nombre));
            contexto.extend(t.chars().take(150_000));
            contexto.push_str("\n\n");
        }
        let contexto: String = contexto.chars().take(doc::MAX_CONTEXTO).collect();
        let Some(servidor) = super::al_servidor::Servidor::con_sesion() else {
            return Err(doc::fallo_del_servidor(Some(401), None).mensaje);
        };
        let empezo = std::time::Instant::now();
        let hecho = doc::hacer(
            &servidor,
            &doc::cuerpo(tipos, pedido, &contexto, nombre),
            &|| parar.load(Ordering::Relaxed),
            &|d| {
                // A trozos cortos, para que «parar» se note enseguida.
                let fin = std::time::Instant::now() + d;
                while std::time::Instant::now() < fin && !parar.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(250));
                }
            },
            &|| empezo.elapsed(),
            &mut |llevado| {
                tracing::debug!(
                    segundos = llevado.as_secs(),
                    "asistente: esperando el documento"
                );
            },
        )
        .map_err(|e| e.mensaje)?;
        let descripcion: String = hecho
            .texto
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .chars()
            .take(200)
            .collect();
        let mut creados = Vec::new();
        for a in &hecho.archivos {
            let n = art::nombre_limpio(&a.nombre, None);
            let (reemplazado, f) = self.guardar(&n, &a.bytes, &descripcion)?;
            if captura.is_none()
                && art::extension(&n) == "pdf"
                && let Some(f) = f
            {
                *captura = super::en_vivo::pdf(&f);
            }
            creados.push((n, a.bytes.len(), reemplazado));
        }
        Ok(doc::para_el_modelo(
            &creados,
            &hecho.texto,
            captura.is_some(),
        ))
    }

    fn juntar(&self, p: &Fotos<'_>, captura: &mut Option<Vec<u8>>) -> Result<String, String> {
        let fotos: Vec<(String, PathBuf)> = if p.imagenes.is_empty() {
            let mut v: Vec<(String, PathBuf)> = self
                .con_fichero()
                .into_iter()
                .filter(|(n, m, _)| {
                    m.clase == Some(pindesk_proyecto::cuaderno::Clase::Imagen) || juntar::es_foto(n)
                })
                .take(p.ultimas)
                .map(|(n, _, f)| (n, f))
                .collect();
            v.reverse();
            v
        } else {
            let mut v = Vec::new();
            for n in p.imagenes {
                v.push(
                    self.cualquiera(n).ok_or_else(|| {
                        format!("no encuentro «{n}» en el chat. {}", self.lista())
                    })?,
                );
            }
            v
        };
        if fotos.is_empty() {
            return Err("no hay fotos en este chat".into());
        }
        let listas: Vec<juntar::Foto> = fotos
            .iter()
            .enumerate()
            .map(|(i, (nombre, f))| juntar::Foto {
                src: foto_en_data(f).unwrap_or_else(|| SIN_FOTO.to_string()),
                pie: juntar::pie(p.pies, i, nombre),
            })
            .collect();
        let html = juntar::html(p.titulo, &listas, p.por_hoja, p.papel, p.horizontal);
        drop(listas);
        let temporal = pindesk_web::imprimir::temporal();
        let (ancho, alto) = p.papel.pulgadas();
        let hecho = pindesk_web::imprimir::html_a_pdf(
            &html,
            &temporal,
            pindesk_web::imprimir::Hoja {
                ancho,
                alto,
                horizontal: p.horizontal,
            },
            TOPE_PDF,
        )
        .map_err(|e| format!("no salio el PDF: {e}"))
        .and_then(|()| std::fs::read(&temporal).map_err(|e| format!("no salio el PDF: {e}")));
        if hecho.is_ok() {
            *captura = super::en_vivo::pdf(&temporal);
        }
        let _ = std::fs::remove_file(&temporal);
        let bytes = hecho?;
        let (reemplazado, _) = self.guardar(p.nombre, &bytes, p.titulo)?;
        Ok(juntar::resultado(
            p.nombre,
            fotos.len(),
            juntar::hojas(fotos.len(), p.por_hoja),
            p.papel,
            p.por_hoja,
            bytes.len(),
            reemplazado,
            captura.is_some(),
        ))
    }

    fn leer(
        &self,
        nombre: Option<&str>,
        desde: usize,
        hasta: Option<usize>,
    ) -> Result<String, String> {
        let Some(n) = nombre else {
            return Ok(self.lista());
        };
        let (m, f) = self.de_texto(n)?;
        let t = Self::leer_texto(&f, &m.nombre)?;
        Ok(format!(
            "«{}»:\n{}",
            m.nombre,
            art::numerar(&t, desde, hasta, art::LETRAS_AL_LEER)
        ))
    }
}

/// Una foto del chat lista para el PDF: derecha segun su EXIF, con el lado
/// largo a `juntar::LADO` como mucho, en JPEG y en `data:`.
fn foto_en_data(f: &Path) -> Option<String> {
    use pindesk_codec::imagen;
    let i = imagen::cargar(f).ok()?;
    let lado = i.ancho.max(i.alto).max(1);
    let i = if lado > juntar::LADO {
        let e = f64::from(juntar::LADO) / f64::from(lado);
        let (a, h) = (
            ((f64::from(i.ancho) * e).round() as u32).max(1),
            ((f64::from(i.alto) * e).round() as u32).max(1),
        );
        imagen::redimensionar(i, a, h).ok()?
    } else {
        i
    };
    let jpg = imagen::codificar_jpg(&i, juntar::CALIDAD).ok()?;
    Some(format!(
        "data:image/jpeg;base64,{}",
        art::base64::codificar(&jpg)
    ))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn crear_reemplazar_editar_y_leer_en_el_chat() {
        let mut foto = None;
        let mut hacer = |p: &Pedido, raiz: &Path, proyecto: &str, tx: &Sender<Aviso>| {
            hacer(p, raiz, proyecto, tx, &mut foto)
        };
        let raiz = std::env::temp_dir().join(format!("pindesk-artefactos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let (tx, rx) = std::sync::mpsc::channel();
        let crear = |c: &str| Pedido::Crear {
            nombre: "a.html".into(),
            contenido: c.into(),
            descripcion: "Una pagina".into(),
        };
        let r = hacer(&crear("<html><body>uno"), &raiz, "p1", &tx).unwrap();
        assert!(
            r.starts_with("Creado «a.html»") && r.contains("</html>"),
            "{r}"
        );
        let r = hacer(&crear("<html><body>dos</body></html>"), &raiz, "p1", &tx).unwrap();
        assert!(r.starts_with("Reemplazado"), "{r}");
        let c = Cuaderno::leer_de(&almacen::carpeta(&raiz, "p1")).unwrap();
        assert_eq!(c.mensajes.len(), 1, "la misma burbuja");
        assert_eq!(c.mensajes[0].aparato.as_deref(), Some(APARATO));
        let editar = Pedido::Editar {
            nombre: "A.HTML".into(),
            cambios: vec![art::Cambio {
                buscar: "dos".into(),
                poner: "tres".into(),
                todas: false,
            }],
        };
        assert!(
            hacer(&editar, &raiz, "p1", &tx)
                .unwrap()
                .starts_with("Cambiado")
        );
        let leer = |nombre: Option<&str>| Pedido::Leer {
            nombre: nombre.map(str::to_string),
            desde: 1,
            hasta: None,
        };
        let leido = hacer(&leer(Some("a")), &raiz, "p1", &tx).unwrap();
        assert!(leido.contains("tres") && leido.contains("1│"), "{leido}");
        let lista = hacer(&leer(None), &raiz, "p1", &tx).unwrap();
        assert!(lista.contains("- a.html (1 KB, tuyo)"), "{lista}");
        // Ya no dice «dos»: no se cambia nada.
        assert!(
            hacer(&editar, &raiz, "p1", &tx)
                .unwrap_err()
                .contains("no aparece")
        );
        assert!(hacer(&leer(Some("otro.md")), &raiz, "p1", &tx).is_err());
        let avisos: Vec<bool> = rx
            .try_iter()
            .filter_map(|a| match a {
                Aviso::Archivo { reemplazado, .. } => Some(reemplazado),
                _ => None,
            })
            .collect();
        assert_eq!(avisos, vec![false, true, true]);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// Python y juntar dicen que falta antes de abrir nada: el modelo sabe
    /// que nombrar (la lista del chat va en el motivo).
    #[test]
    fn python_y_juntar_sin_lo_que_piden() {
        let raiz =
            std::env::temp_dir().join(format!("pindesk-artefactos-py-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let (tx, _rx) = std::sync::mpsc::channel();
        let mut foto = Some(vec![9]);
        let py = Pedido::Python {
            codigo: "print(1)".into(),
            archivos: vec!["datos.csv".into()],
            paquetes: Vec::new(),
        };
        let e = hacer(&py, &raiz, "p1", &tx, &mut foto).unwrap_err();
        assert!(e.starts_with("no encuentro en el chat: datos.csv."), "{e}");
        assert!(foto.is_none(), "sin captura vieja");
        let juntar = Pedido::Juntar {
            nombre: "fotos.pdf".into(),
            titulo: String::new(),
            imagenes: Vec::new(),
            ultimas: 12,
            por_hoja: 4,
            pies: Vec::new(),
            papel: art::Papel::A4,
            horizontal: false,
        };
        assert_eq!(
            hacer(&juntar, &raiz, "p1", &tx, &mut foto).unwrap_err(),
            "no hay fotos en este chat"
        );
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
