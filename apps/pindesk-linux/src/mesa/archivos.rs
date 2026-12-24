//! **Los archivos enlazados en la Mesa** (Mesa v3): de una referencia a lo
//! que se ve (su nombre real, su tipo, su miniatura y si esta en este
//! equipo), y las piezas con que se pintan en la tabla, la galeria, la
//! pagina de una fila y el Inbox.
//!
//! Los mensajes se buscan por su uid: el indice del Inbox dice en que chat
//! estan y cada chat se lee una sola vez mientras la Mesa esta delante.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use pindesk_bases::interfaz::inbox::Elemento;
use pindesk_bases::modelo::*;
use pindesk_bases::sistema::clasificador::{self, TipoDelInbox};
use pindesk_proyecto::cuaderno::{self, Clase, Mensaje};
use pindesk_render::RectF;
use pindesk_render::icono::Icono;
use pindesk_store::Idioma;

use super::{Mesa, Pz, con_alfa, mi};

/// Los mensajes de un chat, por uid, y los ficheros que ya se buscaron.
#[derive(Default)]
pub(super) struct AdjuntosDelChat {
    leido: Option<Instant>,
    mensajes: Arc<Vec<Mensaje>>,
    por_uid: HashMap<String, usize>,
    rutas: HashMap<String, Option<PathBuf>>,
}

/// Lo que se ve de un archivo enlazado.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ArchivoVisto {
    pub nombre: String,
    pub tipo: TipoDelInbox,
    /// La imagen que lo ensena (la foto, la primera pagina de un PDF).
    pub imagen: Option<PathBuf>,
    /// El chat (o la base) de donde viene: id y nombre.
    pub chat: Option<(String, String)>,
    /// Si el mensaje o el fichero estan en este equipo.
    pub esta: bool,
    /// El chat de origen esta aqui, pero su mensaje ya no.
    pub origen_borrado: bool,
}

/// El tipo que se saca de un nombre de archivo.
pub(super) fn tipo_por_nombre(nombre: &str) -> TipoDelInbox {
    let ext = clasificador::extension(nombre);
    if super::galeria::es_imagen(std::path::Path::new(nombre)) {
        TipoDelInbox::Foto
    } else if clasificador::AUDIO.contains(&ext.as_str()) {
        TipoDelInbox::Audio
    } else if matches!(
        ext.as_str(),
        "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" | "wmv"
    ) {
        TipoDelInbox::Video
    } else {
        TipoDelInbox::Documento
    }
}

/// «0:48», «1:02:05».
pub(super) fn duracion(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// El nombre con que se ve un elemento del Inbox: una nota de voz sin nombre
/// es «Nota de voz · 0:48».
pub(super) fn nombre_visible(idioma: Idioma, e: &Elemento) -> String {
    if !e.nombre.trim().is_empty() {
        return e.nombre.clone();
    }
    let clave = match e.tipo {
        TipoDelInbox::Audio => "mesa-inbox-nota-de-voz",
        t => clave_de_tipo(t),
    };
    let base = super::texto_en(idioma, clave);
    if e.tipo == TipoDelInbox::Audio && e.duracion_ms > 0 {
        format!("{base} · {}", duracion(e.duracion_ms))
    } else {
        base
    }
}

pub(super) fn clave_de_tipo(t: TipoDelInbox) -> &'static str {
    match t {
        TipoDelInbox::Foto => "mesa-inbox-tipo-foto",
        TipoDelInbox::Video => "mesa-inbox-tipo-video",
        TipoDelInbox::Documento => "mesa-inbox-tipo-documento",
        TipoDelInbox::Audio => "mesa-inbox-tipo-audio",
        TipoDelInbox::Enlace => "mesa-inbox-tipo-enlace",
    }
}

fn icono_de(t: TipoDelInbox) -> &'static Icono {
    match t {
        TipoDelInbox::Foto => &mi::IMAGE,
        TipoDelInbox::Video => &mi::VIDEOCAM,
        TipoDelInbox::Documento => &mi::DESCRIPTION,
        TipoDelInbox::Audio => &mi::MIC,
        TipoDelInbox::Enlace => &mi::LINK,
    }
}

/// Una ruta de las que viajan (`guardados/…`) que no se sale de su carpeta.
fn ruta_valida(r: &str) -> bool {
    !r.trim().is_empty()
        && !r.starts_with(['/', '\\'])
        && !r.contains(':')
        && !r.split(['/', '\\']).any(|p| p == "..")
}

/// El mensaje con que abrir un archivo cuyo mensaje de origen no esta: lo
/// que sabe la referencia (`ArchivosDeFila.mensajeParaAbrir` de Android).
fn mensaje_de_datos(uid: &str, d: &DatosDeArchivo) -> Option<Mensaje> {
    let ruta = d.ruta.as_deref().filter(|r| ruta_valida(r))?;
    Some(Mensaje {
        id: format!("enlace-{uid}"),
        uid: Some(uid.to_string()),
        cuando: d.cuando.unwrap_or(0),
        clase: Some(if d.tipo.as_deref() == Some("imagen") {
            Clase::Imagen
        } else {
            cuaderno::clase_de_nombre(&d.nombre)
        }),
        nombre: d.nombre.clone(),
        ruta: Some(format!("{}{ruta}", pindesk_sincro::disco::PORTATIL)),
        bytes: d.bytes,
        proyecto: d.chat.clone(),
        ..Default::default()
    })
}

/// El tipo que dice la referencia, o el que sale del nombre.
fn tipo_de_datos(d: &DatosDeArchivo) -> TipoDelInbox {
    match d.tipo.as_deref() {
        Some("imagen") => TipoDelInbox::Foto,
        Some("audio") => TipoDelInbox::Audio,
        Some("video") => TipoDelInbox::Video,
        Some(pindesk_proyecto::referencia_de_archivo::TIPO_ENLACE) => TipoDelInbox::Enlace,
        Some(_) => TipoDelInbox::Documento,
        None => tipo_por_nombre(&d.nombre),
    }
}

impl Mesa {
    /// Hace `f` con lo leido del chat `chat`. Si `uid` falta se vuelve a
    /// leer, como mucho cada 3 s.
    fn en_el_chat<R>(
        &self,
        chat: &str,
        uid: &str,
        f: impl FnOnce(&mut AdjuntosDelChat, usize) -> R,
    ) -> Option<R> {
        let mut todos = self.adjuntos.borrow_mut();
        let a = todos.entry(chat.to_string()).or_default();
        let viejo = a.leido.is_none_or(|t| t.elapsed().as_secs() >= 3);
        if !a.por_uid.contains_key(uid) && viejo {
            a.leido = Some(Instant::now());
            a.mensajes = self.almacen.as_ref()?.del_chat(chat).ok()?;
            a.rutas.clear();
            a.por_uid = a
                .mensajes
                .iter()
                .enumerate()
                .filter(|(_, m)| !m.en_buzon)
                .map(|(i, m)| (m.uid.clone().unwrap_or_else(|| m.id.clone()), i))
                .collect();
        }
        let i = *a.por_uid.get(uid)?;
        Some(f(a, i))
    }

    /// Los chats donde puede estar `uid`: el que dice el Inbox y el de la
    /// base abierta (lo que se subio a ella).
    fn chats_de(&self, uid: &str) -> Vec<String> {
        let ix = &self.inbox.indice;
        let mut l: Vec<String> = ix
            .con_uid(uid)
            .map(|x| ix.origen(x).chat.clone())
            .into_iter()
            .collect();
        if let Some(b) = self.coleccion.as_ref().and_then(|c| c.estado.base()) {
            let propio = pindesk_almacen::colecciones::chat_de(b.id.as_str());
            if !l.contains(&propio) {
                l.push(propio);
            }
        }
        l
    }

    /// Lo que se abre de una referencia: su mensaje o, si ya no esta, uno
    /// hecho con sus datos. Con el chat donde esta.
    pub(in super::super) fn para_abrir(&self, r: &RefArchivo) -> Option<(String, Mensaje)> {
        let uid = r.uid()?;
        if let Some(x) = self.mensaje_de(uid) {
            return Some(x);
        }
        let d = r.datos()?;
        let chat = d.chat.clone().unwrap_or_default();
        if !chat.is_empty()
            && let Some(m) = self.en_el_chat(&chat, uid, |a, i| a.mensajes[i].clone())
        {
            return Some((chat, m));
        }
        Some((chat, mensaje_de_datos(uid, d)?))
    }

    /// El fichero de una referencia, si esta en este equipo.
    pub(super) fn fichero_de(&self, r: &RefArchivo) -> Option<PathBuf> {
        let uid = r.uid()?;
        self.adjunto(uid).or_else(|| {
            r.datos()?;
            let (chat, m) = self.para_abrir(r)?;
            super::fichero_del_mensaje(self.raiz.as_ref()?, &chat, &m)
        })
    }

    pub(super) fn bytes_de(&self, r: &RefArchivo) -> i64 {
        r.uid()
            .and_then(|u| self.mensaje_de(u))
            .map(|(_, m)| m.bytes)
            .filter(|b| *b > 0)
            .or(r.datos().map(|d| d.bytes).filter(|b| *b > 0))
            .or_else(|| {
                let l = self.fichero_de(r)?.metadata().ok()?.len();
                Some(l as i64)
            })
            .unwrap_or(0)
    }

    /// Si lo que pasa en `chat` se sabe aqui (entonces, un mensaje que falta
    /// es que se borro).
    fn chat_esta_aqui(&self, chat: &str) -> bool {
        self.inbox.indice.origenes.iter().any(|o| o.chat == chat)
            || self
                .almacen
                .as_ref()
                .and_then(|a| a.del_chat(chat).ok())
                .is_some_and(|l| !l.is_empty())
    }

    /// El mensaje `uid`, con el chat donde esta.
    pub(in super::super) fn mensaje_de(&self, uid: &str) -> Option<(String, Mensaje)> {
        self.chats_de(uid).into_iter().find_map(|chat| {
            let m = self.en_el_chat(&chat, uid, |a, i| a.mensajes[i].clone())?;
            Some((chat, m))
        })
    }

    /// **El fichero de un mensaje** (`AdjuntosDelChat` de Android), este en
    /// el chat que este.
    pub(super) fn adjunto(&self, uid: &str) -> Option<PathBuf> {
        let raiz = self.raiz.as_ref()?;
        self.chats_de(uid).into_iter().find_map(|chat| {
            self.en_el_chat(&chat, uid, |a, i| {
                if let Some(r) = a.rutas.get(uid) {
                    return r.clone();
                }
                let r = super::fichero_del_mensaje(raiz, &chat, &a.mensajes[i]);
                a.rutas.insert(uid.to_string(), r.clone());
                r
            })?
        })
    }

    /// **La portada de un mensaje**: su fichero si es una imagen; si es un
    /// PDF, su primera pagina, pintada en el hilo de las vistas previas del
    /// chat (`pdf_en_chat`): mientras llega, nada.
    pub(super) fn portada_de(&self, uid: &str) -> Option<PathBuf> {
        let r = self.adjunto(uid)?;
        self.portada_del_fichero(r)
    }

    pub(super) fn portada_del_fichero(&self, r: PathBuf) -> Option<PathBuf> {
        let es_pdf = r
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
        if !es_pdf {
            return Some(r);
        }
        let raiz = self.raiz.as_ref()?;
        super::pagina_de_pdf(raiz, &r).map(|(png, _, _)| png)
    }

    fn imagen_de(&self, uid: &str) -> Option<PathBuf> {
        self.portada_de(uid)
            .filter(|r| super::galeria::es_imagen(r))
    }

    /// Lo que se ve de un elemento del Inbox.
    pub(super) fn ver_elemento(&self, e: &Elemento) -> ArchivoVisto {
        let o = self.inbox.indice.origen(e);
        ArchivoVisto {
            nombre: nombre_visible(self.idioma, e),
            tipo: e.tipo,
            imagen: match e.tipo {
                TipoDelInbox::Foto | TipoDelInbox::Documento => self.imagen_de(&e.uid),
                _ => None,
            },
            chat: Some((o.chat.clone(), o.nombre.clone())),
            esta: e.tipo == TipoDelInbox::Enlace || self.adjunto(&e.uid).is_some(),
            origen_borrado: false,
        }
    }

    /// Lo que se ve de una referencia de la propiedad de archivos.
    pub(super) fn ver_archivo(&self, r: &RefArchivo) -> ArchivoVisto {
        let Some(uid) = r.uid() else {
            let url = match r {
                RefArchivo::Enlace(u) => u.as_str(),
                _ => "",
            };
            return ArchivoVisto {
                nombre: clasificador::nombre_de_enlace(url),
                tipo: TipoDelInbox::Enlace,
                imagen: None,
                chat: None,
                esta: true,
                origen_borrado: false,
            };
        };
        if let Some(e) = self.inbox.indice.con_uid(uid) {
            return self.ver_elemento(e);
        }
        // Lo que el Inbox no lleva (una copia de la 0.25.28, un lienzo, una
        // hoja): en el chat que dice la referencia.
        let ruta = self.fichero_de(r);
        let mensaje = self.mensaje_de(uid).or_else(|| {
            let chat = r.datos()?.chat.clone().filter(|c| !c.is_empty())?;
            let m = self.en_el_chat(&chat, uid, |a, i| a.mensajes[i].clone())?;
            Some((chat, m))
        });
        if let Some((chat, m)) = mensaje
            .as_ref()
            .filter(|(_, m)| super::desde_chat::sin_fichero(m) && ruta.is_none())
        {
            let nombre = pindesk_proyecto::referencia_de_archivo::nombre_de(m);
            return ArchivoVisto {
                nombre: if nombre.trim().is_empty() {
                    super::texto_en(self.idioma, "mesa-inbox-p-archivo")
                } else {
                    nombre
                },
                tipo: TipoDelInbox::Documento,
                imagen: None,
                chat: Some((
                    chat.clone(),
                    r.datos()
                        .and_then(|d| d.nombre_del_chat.clone())
                        .unwrap_or_default(),
                )),
                esta: true,
                origen_borrado: false,
            };
        }
        let hay_mensaje = mensaje.is_some();
        let del_mensaje = mensaje.map(|(_, m)| m.nombre);
        if let Some(d) = r.datos().filter(|_| !hay_mensaje) {
            let tipo = tipo_de_datos(d);
            return ArchivoVisto {
                imagen: ruta
                    .clone()
                    .and_then(|r| self.portada_del_fichero(r))
                    .filter(|r| super::galeria::es_imagen(r)),
                chat: d
                    .chat
                    .clone()
                    .map(|c| (c, d.nombre_del_chat.clone().unwrap_or_default())),
                esta: ruta.is_some() || tipo == TipoDelInbox::Enlace,
                origen_borrado: d.chat.as_deref().is_some_and(|c| self.chat_esta_aqui(c)),
                nombre: d.nombre.clone(),
                tipo,
            };
        }
        let nombre = del_mensaje.filter(|n| !n.trim().is_empty()).or_else(|| {
            ruta.as_ref()
                .and_then(|r| r.file_name())
                .map(|n| n.to_string_lossy().into_owned())
        });
        ArchivoVisto {
            tipo: nombre
                .as_deref()
                .map_or(TipoDelInbox::Documento, tipo_por_nombre),
            imagen: self.imagen_de(uid),
            chat: None,
            esta: ruta.is_some(),
            origen_borrado: false,
            nombre: nombre.unwrap_or_else(|| super::texto_en(self.idioma, "mesa-inbox-p-archivo")),
        }
    }
}

/// La miniatura de un archivo: su foto recortada, o el icono de su tipo.
pub(super) fn miniatura(pz: &Pz, r: RectF, a: &ArchivoVisto) {
    let e = pz.e;
    let radio = (r.alto * 0.18).min(8.0 * e);
    let foto = a
        .imagen
        .as_deref()
        .and_then(|x| pz.foto(x))
        .filter(|(_, w, h)| *w > 0 && *h > 0);
    if let Some((b, w, h)) = foto {
        let (w, h) = (w as f32, h as f32);
        let k = (r.ancho / w).max(r.alto / h);
        let destino = RectF {
            x: r.x + (r.ancho - w * k) / 2.0,
            y: r.y + (r.alto - h * k) / 2.0,
            ancho: w * k,
            alto: h * k,
        };
        pz.p.con_recorte(r, |p| p.bitmap(b, destino, None, false));
        return;
    }
    match a.tipo {
        TipoDelInbox::Documento if a.nombre.contains('.') => {
            pz.p.rellenar_redondeado(r, radio, pz.t.buscador);
            super::icono_de_tipo::pintar_en_el_centro(pz.p, &a.nombre, r, 0.72);
        }
        t => {
            pz.p.rellenar_redondeado(r, radio, con_alfa(pz.t.enviar, 0.14));
            let lado = r.alto.min(r.ancho) * 0.55;
            pz.p.icono(
                icono_de(t),
                RectF {
                    x: r.x + (r.ancho - lado) / 2.0,
                    y: r.y + (r.alto - lado) / 2.0,
                    ancho: lado,
                    alto: lado,
                },
                pz.t.enviar,
            );
        }
    }
}

/// Una ficha de archivo: su miniatura y su nombre, en una linea.
pub(super) fn ficha(pz: &Pz, r: RectF, a: &ArchivoVisto) {
    let e = pz.e;
    let fondo = if pz.sobre(r) {
        pz.t.fila_sobre
    } else {
        pz.t.buscador
    };
    pz.p.rellenar_redondeado(r, 6.0 * e, fondo);
    pz.p.trazar_redondeado(r, 6.0 * e, 1.0, con_alfa(pz.t.separador, 0.8));
    let lado = (r.alto - 6.0 * e).max(8.0 * e);
    miniatura(
        pz,
        RectF {
            x: r.x + 3.0 * e,
            y: r.y + (r.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        a,
    );
    let x = r.x + lado + 8.0 * e;
    pz.texto_centrado(
        &a.nombre,
        x,
        r,
        12.0 * e,
        r.x + r.ancho - x - 6.0 * e,
        if a.esta { pz.t.texto } else { pz.t.apagado },
    );
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_duracion_se_lee_en_minutos_u_horas() {
        assert_eq!(duracion(48_900), "0:48");
        assert_eq!(duracion(62_000), "1:02");
        assert_eq!(duracion(3_725_000), "1:02:05");
        assert_eq!(duracion(-1), "0:00");
    }

    #[test]
    fn sin_el_mensaje_se_abre_con_los_datos_de_la_referencia() {
        let mut d = DatosDeArchivo {
            nombre: "Presupuesto.pdf".into(),
            tipo: Some("pdf".into()),
            bytes: 12,
            chat: Some("obra".into()),
            ruta: Some("guardados/obra/1_Presupuesto.pdf".into()),
            ..Default::default()
        };
        let m = mensaje_de_datos("u1", &d).expect("mensaje");
        assert_eq!(m.uid.as_deref(), Some("u1"));
        assert_eq!(m.clase, Some(Clase::Archivo));
        assert_eq!(
            m.ruta.as_deref(),
            Some("pixpin:files/guardados/obra/1_Presupuesto.pdf")
        );
        assert_eq!(tipo_de_datos(&d), TipoDelInbox::Documento);
        // Una ruta que se sale no se abre.
        for mala in ["../fuera.pdf", "/etc/x", "C:/x.pdf", "a/../../x", ""] {
            d.ruta = Some(mala.into());
            assert!(mensaje_de_datos("u1", &d).is_none(), "{mala}");
        }
    }

    #[test]
    fn el_tipo_sale_del_nombre() {
        assert_eq!(tipo_por_nombre("a.JPG"), TipoDelInbox::Foto);
        assert_eq!(tipo_por_nombre("a.pdf"), TipoDelInbox::Documento);
        assert_eq!(tipo_por_nombre("a.m4a"), TipoDelInbox::Audio);
        assert_eq!(tipo_por_nombre("a.mp4"), TipoDelInbox::Video);
        assert_eq!(tipo_por_nombre("sin extension"), TipoDelInbox::Documento);
    }
}
