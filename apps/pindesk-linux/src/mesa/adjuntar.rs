//! **Adjuntar archivos a una fila** (Mesa v3, decisiones 4 y 7): desde el
//! Inbox, desde archivos del equipo (el dialogo de Windows, arrastrandolos o
//! con Ctrl+V) o pegando un enlace. Lo del Inbox se enlaza sin copiarlo; lo
//! del equipo se guarda en el chat de la propia base y se enlaza ahi.
//!
//! Quitar un archivo de una fila **nunca lo borra**: solo deja de estar
//! enlazado.

use std::path::{Path, PathBuf};

use pindesk_bases::interfaz::enlaces::{self, AEnlazar};
use pindesk_bases::modelo::*;
use pindesk_geom::Punto;
use pindesk_store::Catalogo;

use super::conectores::PedidoAVentana;
use super::inbox::ParaElegir;
use super::pintores::PedidoDeVista;
use super::textos::{con, t};
use super::{Accion, Mesa, OpcionDeMenu};
use pindesk_almacen::por_enlazar::PorEnlazar;

/// Que hace falta de la celda para adjuntar algo en ella.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum AccionDeAdjuntar {
    DelInbox(ParaElegir),
    DelEquipo(ParaElegir),
    PegarEnlace(ParaElegir),
}

/// El primer enlace de un texto copiado, si el texto es solo eso.
fn enlace_pegado(texto: &str) -> Option<String> {
    let s = texto.trim();
    if s.is_empty() || s.contains(char::is_whitespace) {
        return None;
    }
    pindesk_proyecto::cuaderno::primer_enlace(s)
}

/// Lo que sabe leer el importador de bases de datos.
pub(super) fn es_importable(ruta: &Path) -> bool {
    let ext = ruta
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "csv" | "tsv" | "xlsx" | "json" | "md" | "markdown"
    )
}

/// Cada fichero con el nombre con que entra en el chat.
pub(super) fn con_su_nombre(rutas: &[PathBuf]) -> Vec<(PathBuf, String)> {
    rutas
        .iter()
        .map(|r| {
            let n = r.file_name().unwrap_or(r.as_os_str());
            (r.clone(), n.to_string_lossy().into_owned())
        })
        .collect()
}

impl Mesa {
    fn para_la_celda(&self, f: &IdFila, p: &IdProp) -> Option<ParaElegir> {
        Some(ParaElegir {
            base: self.coleccion.as_ref()?.estado.id.clone(),
            fila: Some((f.clone(), Some(p.clone()))),
        })
    }

    /// Las formas de adjuntar.
    pub(super) fn menu_de_adjuntar(tx: &Catalogo, para: &ParaElegir) -> Vec<OpcionDeMenu> {
        [
            (
                "mesa-b-elegir-inbox",
                AccionDeAdjuntar::DelInbox(para.clone()),
            ),
            (
                "mesa-win-del-equipo",
                AccionDeAdjuntar::DelEquipo(para.clone()),
            ),
            (
                "mesa-b-pegar-enlace",
                AccionDeAdjuntar::PegarEnlace(para.clone()),
            ),
        ]
        .into_iter()
        .map(|(clave, a)| OpcionDeMenu {
            texto: tx.t(clave),
            marcada: false,
            accion: Accion::Adjuntar(a),
        })
        .collect()
    }

    pub(super) fn hacer_adjuntar(&mut self, a: AccionDeAdjuntar, textos: &Catalogo) {
        match a {
            AccionDeAdjuntar::DelInbox(para) => self.abrir_inbox(Some(para)),
            AccionDeAdjuntar::DelEquipo(para) => {
                self.adjuntar_a = Some(para);
                self.pedido = Some(PedidoAVentana::ElegirArchivo);
            }
            AccionDeAdjuntar::PegarEnlace(para) => {
                let enlace = super::leer_texto().as_deref().and_then(enlace_pegado);
                match enlace {
                    Some(u) => {
                        self.enlazar_aqui(
                            &para,
                            &[AEnlazar {
                                nombre: u.clone(),
                                archivo: RefArchivo::Enlace(u),
                            }],
                            textos,
                        );
                    }
                    None => self.avisar(textos.t("mesa-win-sin-enlace")),
                }
            }
        }
    }

    pub(super) fn enlazar_aqui(&mut self, para: &ParaElegir, l: &[AEnlazar], textos: &Catalogo) {
        self.enlazar_en(&para.base, para.fila.as_ref(), l, textos);
    }

    /// Los archivos del equipo entran en esa fila (o en filas nuevas): antes
    /// se copian al chat de la base, en otro hilo.
    pub(super) fn adjuntar_del_equipo(
        &mut self,
        para: &ParaElegir,
        rutas: &[PathBuf],
        textos: &Catalogo,
    ) {
        self.adjuntar_y_tirar(para, rutas, None, textos);
    }

    fn adjuntar_y_tirar(
        &mut self,
        para: &ParaElegir,
        rutas: &[PathBuf],
        tirar: Option<PathBuf>,
        textos: &Catalogo,
    ) {
        self.enlazar_luego(
            PorEnlazar {
                fila: para.fila.clone(),
                ficheros: con_su_nombre(rutas),
                tirar,
                ..PorEnlazar::nuevo(para.base.clone())
            },
            textos,
        );
    }

    /// La celda de archivos (fila y propiedad) pintada bajo `l`.
    fn celda_de_archivos_en(&self, l: Punto) -> Option<(IdFila, IdProp)> {
        let base = self.coleccion.as_ref()?.estado.base()?;
        let zonas = self.zonas.borrow();
        zonas
            .iter()
            .rev()
            .filter(|z| !z.derecho && z.r.contiene(l))
            .find_map(|z| match &z.accion {
                Accion::Vista(
                    PedidoDeVista::Adjuntar(f, p)
                    | PedidoDeVista::AbrirArchivo(f, p, _)
                    | PedidoDeVista::Celda(f, p)
                    | PedidoDeVista::EditarCelda(f, p),
                ) if base
                    .propiedad(p)
                    .is_some_and(|x| x.tipo == TipoProp::Archivos) =>
                {
                    Some((f.clone(), p.clone()))
                }
                _ => None,
            })
    }

    /// A que fila van unos archivos soltados en `donde`: la de la celda de
    /// debajo; si no, la abierta como pagina; si no, filas nuevas. Nada si la
    /// base no se puede escribir.
    fn a_donde_se_sueltan(&self, donde: Option<Punto>) -> Option<(ParaElegir, bool)> {
        let c = self.coleccion.as_ref()?;
        if c.estado.solo_lectura() || c.estado.id.es_del_sistema() || c.plantilla.is_some() {
            return None;
        }
        let base = c.estado.id.clone();
        if let Some((f, p)) = donde.and_then(|l| self.celda_de_archivos_en(l)) {
            return Some((
                ParaElegir {
                    base,
                    fila: Some((f, Some(p))),
                },
                true,
            ));
        }
        if let Some(d) = &c.documento {
            return Some((
                ParaElegir {
                    base,
                    fila: Some((d.fila.clone(), None)),
                },
                true,
            ));
        }
        Some((ParaElegir { base, fila: None }, false))
    }

    /// **Ficheros soltados sobre la Mesa**: en una fila, se adjuntan; una
    /// tabla (CSV, XLSX…) fuera de ellas va al importador; lo demas, filas
    /// nuevas de la base abierta o, sin ninguna, se pregunta a cual.
    /// Devuelve si eran suyos.
    pub(in super::super) fn soltar_ficheros(
        &mut self,
        rutas: &[PathBuf],
        donde: Option<Punto>,
        textos: &Catalogo,
    ) -> bool {
        use super::conectores::Encima;
        if !self.abierta || rutas.is_empty() {
            return false;
        }
        if matches!(self.encima, Some(Encima::Importar(_) | Encima::Ia(_))) {
            self.archivos_elegidos(rutas, textos);
            return true;
        }
        let destino = self.a_donde_se_sueltan(donde).filter(|_| !self.en_inbox());
        match destino {
            Some((para, true)) => self.adjuntar_del_equipo(&para, rutas, textos),
            _ if es_importable(&rutas[0]) => {
                self.abrir_importar(true);
                self.archivos_elegidos(rutas, textos);
            }
            Some((para, _)) => self.adjuntar_del_equipo(&para, rutas, textos),
            None => self.abrir_a_una_base(Vec::new(), rutas.to_vec(), true),
        }
        true
    }

    /// Ctrl+V sobre una celda de archivos o la pagina de una fila: los
    /// ficheros o la imagen copiados. Devuelve si habia algo que adjuntar.
    pub(super) fn pegar_archivos(&mut self, textos: &Catalogo) -> bool {
        let Some(c) = self.coleccion.as_ref() else {
            return false;
        };
        let celda = c.celda.clone().filter(|(_, p)| {
            c.estado
                .base()
                .and_then(|b| b.propiedad(p))
                .is_some_and(|x| x.tipo == TipoProp::Archivos)
        });
        let fila = match (&c.documento, celda) {
            (Some(d), _) => (d.fila.clone(), None),
            (None, Some((f, p))) => (f, Some(p)),
            _ => return false,
        };
        if c.estado.solo_lectura() || c.estado.id.es_del_sistema() || c.plantilla.is_some() {
            return false;
        }
        let para = ParaElegir {
            base: c.estado.id.clone(),
            fila: Some(fila),
        };
        if let Some(u) = super::leer_texto().as_deref().and_then(enlace_pegado) {
            let l = [AEnlazar {
                nombre: u.clone(),
                archivo: RefArchivo::Enlace(u),
            }];
            self.enlazar_aqui(&para, &l, textos);
            return true;
        }
        let rutas = ficheros_copiados();
        if !rutas.is_empty() {
            self.adjuntar_del_equipo(&para, &rutas, textos);
            return true;
        }
        let Some(png) = foto_copiada() else {
            return false;
        };
        let nombre = format!("{}.png", textos.t("mesa-inbox-tipo-foto"));
        let carpeta = std::env::temp_dir().join(format!("pindesk-{}", super::reloj_ms()));
        let ruta = carpeta.join(nombre);
        if std::fs::create_dir_all(&carpeta).is_ok() && std::fs::write(&ruta, png).is_ok() {
            // La carpeta se tira cuando la foto ya esta copiada.
            self.adjuntar_y_tirar(&para, &[ruta], Some(carpeta), textos);
        } else {
            let _ = std::fs::remove_dir_all(&carpeta);
        }
        true
    }

    // ─────────────────────────────── Las fichas ───────────────────────────────

    pub(super) fn pedido_de_archivo(&mut self, p: PedidoDeVista, textos: &Catalogo) {
        match p {
            PedidoDeVista::Adjuntar(f, p) => {
                let escribe = self.coleccion.as_ref().is_some_and(|c| {
                    !c.estado.solo_lectura()
                        && !c.estado.id.es_del_sistema()
                        && c.plantilla.is_none()
                });
                if let Some(para) = self.para_la_celda(&f, &p).filter(|_| escribe) {
                    let l = Mesa::menu_de_adjuntar(textos, &para);
                    self.pedido_de_vista(PedidoDeVista::Menu(l), textos);
                }
            }
            p @ PedidoDeVista::AbrirArchivo(..) => self.abrir_ficha(p),
            PedidoDeVista::OpcionesDeArchivo(f, p, r) => {
                let l = self.opciones_de_archivo(&f, &p, &r, textos);
                self.pedido_de_vista(PedidoDeVista::Menu(l), textos);
            }
            PedidoDeVista::QuitarArchivo(f, p, r) => self.quitar_archivo(&f, Some(&p), &r, textos),
            _ => {}
        }
    }

    /// Abre lo enlazado en su visor (o el enlace en el navegador). `de`: la
    /// fila y la propiedad desde las que se abre.
    pub(super) fn abrir_referencia(&mut self, r: &RefArchivo, de: Option<(&IdFila, &IdProp)>) {
        let de = de.and_then(|(f, p)| self.procedencia_de(f, p, r));
        self.pedido = match r {
            RefArchivo::Enlace(u) => Some(PedidoAVentana::AbrirEnlace(u.clone())),
            _ => r.uid().map(str::to_string).and_then(|uid| {
                if let Some(u) = self
                    .inbox
                    .indice
                    .con_uid(&uid)
                    .and_then(|e| e.enlace.clone())
                {
                    return Some(PedidoAVentana::AbrirEnlace(u));
                }
                // Una hoja, un dibujo o una lista no tienen fichero: se abren
                // por su mensaje.
                if self.fichero_de(r).is_none() {
                    self.para_abrir(r)
                        .filter(|(_, m)| super::desde_chat::sin_fichero(m))?;
                }
                Some(PedidoAVentana::AbrirArchivo(r.clone(), de.map(Box::new)))
            }),
        };
        if self.pedido.is_none() {
            let texto = super::texto_en(self.idioma, "mesa-b-archivo-no-esta");
            self.avisar(texto);
        }
    }

    pub(super) fn abrir_del_inbox(&mut self, uid: &str, _textos: &Catalogo) {
        self.abrir_referencia(&RefArchivo::mensaje(uid), None);
    }

    /// El titulo de una fila de la base abierta (o «Sin titulo»).
    pub(super) fn titulo_de_la_fila(&self, f: &IdFila, textos: &Catalogo) -> String {
        self.coleccion
            .as_ref()
            .and_then(|c| {
                Some(enlaces::titulo_de_fila(
                    c.estado.base()?,
                    c.estado.filas().fila(f)?,
                ))
            })
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| textos.t("mesa-fila-sin-titulo"))
    }

    fn opciones_de_archivo(
        &self,
        f: &IdFila,
        p: &IdProp,
        r: &RefArchivo,
        textos: &Catalogo,
    ) -> Vec<OpcionDeMenu> {
        let mut l = Vec::new();
        let mut poner = |texto: String, accion: Accion| {
            l.push(OpcionDeMenu {
                texto,
                marcada: false,
                accion,
            })
        };
        poner(
            textos.t("mesa-b-ver-archivo"),
            Accion::Vista(PedidoDeVista::AbrirArchivo(f.clone(), p.clone(), r.clone())),
        );
        if let Some(uid) = r.uid().filter(|_| self.se_ve_en_el_chat(r)) {
            poner(
                textos.t("mesa-b-ver-en-chat"),
                Accion::Inbox(super::inbox::AccionDeInbox::VerEnElChat(uid.to_string())),
            );
        }
        let escribe = self
            .coleccion
            .as_ref()
            .is_some_and(|c| !c.estado.solo_lectura() && !c.estado.id.es_del_sistema());
        if escribe {
            if let Some(para) = self.para_la_celda(f, p) {
                for o in Mesa::menu_de_adjuntar(textos, &para) {
                    poner(o.texto, o.accion);
                }
            }
            poner(
                con(
                    textos,
                    "mesa-b-quitar-de",
                    &[t(&self.titulo_de_la_fila(f, textos))],
                ),
                Accion::Vista(PedidoDeVista::QuitarArchivo(
                    f.clone(),
                    p.clone(),
                    r.clone(),
                )),
            );
        }
        l
    }

    /// Quita el archivo de la fila (sin borrarlo) y lo dice.
    pub(super) fn quitar_archivo(
        &mut self,
        f: &IdFila,
        p: Option<&IdProp>,
        r: &RefArchivo,
        textos: &Catalogo,
    ) {
        let Some(id) = self.coleccion.as_ref().map(|c| c.estado.id.clone()) else {
            return;
        };
        let op = {
            let Some(c) = self.coleccion.as_ref() else {
                return;
            };
            let (Some(b), Some(fila)) = (c.estado.base(), c.estado.filas().fila(f)) else {
                return;
            };
            enlaces::quitar(b, fila, r, p)
        };
        let texto = con(
            textos,
            "mesa-b-quitado",
            &[t(&self.titulo_de_la_fila(f, textos))],
        );
        if let Some(op) = op {
            self.aplicar_en(&id, op, texto, textos);
        }
    }
}

use super::{ficheros_copiados, foto_copiada};

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_se_pega_como_enlace_lo_que_es_un_enlace() {
        assert_eq!(
            enlace_pegado(" https://azulejos.es/gris \n").as_deref(),
            Some("https://azulejos.es/gris")
        );
        assert_eq!(enlace_pegado("mira https://azulejos.es"), None);
        assert_eq!(enlace_pegado("Contrato"), None);
        assert_eq!(enlace_pegado(""), None);
    }

    #[test]
    fn las_tablas_van_al_importador_y_lo_demas_se_adjunta() {
        assert!(es_importable(Path::new("C:/x/Clientes.CSV")));
        assert!(es_importable(Path::new("notas.md")));
        assert!(!es_importable(Path::new("contrato.pdf")));
        assert!(!es_importable(Path::new("foto")));
    }
}
