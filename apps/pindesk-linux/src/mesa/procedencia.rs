//! **La Mesa y lo que se abre desde fuera de ella**: la base que se pide por
//! su chat o por un enlace (`ColeccionPedida` de Android), de que fila viene
//! un archivo que se abre en su visor y «Quitar de Pepito» desde su barra
//! (`crate::procedencia`).

use pindesk_bases::interfaz::enlaces;
use pindesk_bases::modelo::*;
use pindesk_store::Catalogo;

use super::de_la_fila::Procedencia;

use super::Mesa;
use super::textos::{con, t};

/// Si ese «chat» se ve en la Mesa: el de una base, o una base del sistema
/// por su id.
pub(in super::super) fn es_de_la_mesa(chat: &str) -> bool {
    base_de(chat).is_some()
}

fn base_de(chat: &str) -> Option<IdBase> {
    if chat.starts_with(IdBase::PREFIJO_SISTEMA) {
        return Some(IdBase::new(chat));
    }
    let id = chat.strip_prefix("col")?;
    pindesk_proyecto::almacen::es_chat_de_coleccion(chat).then(|| IdBase::new(id))
}

/// Lo que se pide de una base: una vista (`vista:<id>`) o una fila.
#[derive(Debug, PartialEq)]
enum Pedida {
    Vista(IdVista),
    Fila(IdFila),
}

fn leer_pedida(codigo: &str) -> Pedida {
    match codigo.strip_prefix("vista:") {
        Some(v) => Pedida::Vista(IdVista::new(v)),
        None => Pedida::Fila(IdFila::new(codigo)),
    }
}

impl Mesa {
    /// **Abre la base del chat `chat`**, en la vista o en la fila que pida
    /// `codigo` si siguen estando. Si la base ya no esta, lo dice.
    pub(in super::super) fn abrir_pedida(
        &mut self,
        chat: &str,
        codigo: Option<&str>,
        textos: &Catalogo,
    ) {
        let Some(id) = base_de(chat) else {
            return;
        };
        self.encima = None;
        self.menu = None;
        // Lo que se estaba escribiendo en la abierta no se pierde.
        if self
            .coleccion
            .as_ref()
            .is_some_and(|c| c.editando.is_some())
        {
            self.guardar_celda(textos);
        }
        self.guardar_bloque(false, textos);
        self.foco_campo = None;
        let esta = self.repo.borrow().base(&id);
        if esta.is_none_or(|b| b.en_papelera.is_some()) {
            self.avisar(textos.t("col-no-disponible"));
            return;
        }
        self.abrir_coleccion(&id, textos);
        match codigo.map(leer_pedida) {
            Some(Pedida::Vista(v)) => {
                if let Some(c) = self.coleccion.as_mut()
                    && c.estado
                        .base()
                        .is_some_and(|b| b.vistas_vivas().iter().any(|x| x.id == v))
                {
                    c.estado.elegir_vista(&v);
                }
            }
            Some(Pedida::Fila(f)) => self.abrir_fila(&f, textos),
            None => {}
        }
    }

    /// De donde viene el archivo `r` de la fila `f`, para la barra del visor.
    pub(super) fn procedencia_de(
        &self,
        f: &IdFila,
        p: &IdProp,
        r: &RefArchivo,
    ) -> Option<Procedencia> {
        let c = self.coleccion.as_ref().filter(|c| c.plantilla.is_none())?;
        let b = c.estado.base()?;
        let titulo = enlaces::titulo_de_fila(b, c.estado.filas().fila(f)?);
        let o = |s: String, clave: &str| {
            if s.trim().is_empty() {
                super::texto_en(self.idioma, clave)
            } else {
                s
            }
        };
        let suelto = matches!(b.propiedad(p)?.tipo, TipoProp::Archivos);
        Some(Procedencia {
            raiz: self.raiz.clone()?,
            base: b.id.clone(),
            nombre_base: o(b.nombre.clone(), "col-sin-nombre"),
            fila: f.clone(),
            nombre_fila: o(titulo, "mesa-fila-sin-titulo"),
            prop: Some(p.clone()),
            archivo: r.clone(),
            en_el_chat: self.sitio_en_el_chat(r),
            se_puede_quitar: suelto && !c.estado.solo_lectura() && !b.id.es_del_sistema(),
        })
    }

    /// El chat y el mensaje de `r`, si es un chat que se pueda ensenar (lo
    /// subido a una base vive en el suyo, que no lo es).
    pub(super) fn sitio_en_el_chat(&self, r: &RefArchivo) -> Option<(String, String)> {
        let (chat, m) = self.para_abrir(r)?;
        // Hecho con los datos de la referencia: el mensaje ya no esta.
        let esta = !m.id.starts_with("enlace-");
        (esta && !chat.is_empty() && !pindesk_proyecto::almacen::es_chat_reservado(&chat))
            .then(|| (chat, m.codigo_unico()))
    }

    /// «Quitar de Pepito» pulsado en la barra de un visor. Con su deshacer.
    // En Linux los visores son los del escritorio, sin barra: solo las pruebas.
    #[allow(dead_code)]
    pub(in super::super) fn quitar_desde_el_visor(&mut self, p: &Procedencia, textos: &Catalogo) {
        let op = {
            let r = self.repo.borrow();
            r.base(&p.base).and_then(|b| {
                let filas = r.filas(&p.base);
                enlaces::quitar(&b, filas.fila(&p.fila)?, &p.archivo, p.prop.as_ref())
            })
        };
        if let Some(op) = op {
            let texto = con(textos, "mesa-b-quitado", &[t(&p.nombre_fila)]);
            self.aplicar_en(&p.base, op, texto, textos);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_chat_de_una_base_y_una_del_sistema_se_ven_en_la_mesa() {
        assert_eq!(base_de("colAbCdE12345"), Some(IdBase::new("AbCdE12345")));
        assert_eq!(
            base_de("sistema:tareas"),
            Some(IdBase::new("sistema:tareas"))
        );
        assert_eq!(base_de("colcolAbCdE12"), Some(IdBase::new("colAbCdE12")));
        assert!(!es_de_la_mesa("obra") && !es_de_la_mesa("coleccion de sellos"));
        assert_eq!(leer_pedida("vista:v1"), Pedida::Vista(IdVista::new("v1")));
        assert_eq!(leer_pedida("AbC"), Pedida::Fila(IdFila::new("AbC")));
    }

    #[test]
    fn se_abre_la_pedida_en_su_vista_o_en_su_fila() {
        let tx = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut m = Mesa::default();
        m.elegir(true);
        m.crear_coleccion_desde(None, None, &tx);
        let id = m.coleccion.as_ref().unwrap().estado.id.clone();
        let f = m.crear_fila_con(None, Default::default()).unwrap();
        m.coleccion = None;
        // Por el id tal cual: el repositorio de pruebas no sigue la forma
        // de los codigos.
        let chat = pindesk_almacen::colecciones::chat_de(id.as_str());
        if es_de_la_mesa(&chat) {
            m.abrir_pedida(&chat, Some(f.as_str()), &tx);
            assert!(m.coleccion.as_ref().unwrap().documento.is_some());
        }
        m.coleccion = None;
        m.abrir_pedida("colZZZZZZZZZZ", None, &tx);
        assert!(m.coleccion.is_none() && m.aviso.is_some());
    }
}
