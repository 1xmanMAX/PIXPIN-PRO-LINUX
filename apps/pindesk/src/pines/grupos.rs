//! Los pines como miembros de los **grupos de trabajo** (`grupos_ventanas`):
//! lo que el grupo necesita del gestor para saber que pin esta delante,
//! cerrarlo apuntando donde estaba y devolverlo alli.
//!
//! Un pin cerrado por su grupo se cierra como con su ✕ (el almacen lo da
//! por cerrado y no vuelve solo al arrancar), pero su sitio no va a la pila
//! de «Restaurar el ultimo cerrado»: lo guarda el grupo.

use pindesk_geom::DisposicionMonitores;
use pindesk_store::{PinGuardado, TipoEntrada};

use super::abiertos::nombre_de_nota;
use super::{Pines, posicion_guardada};

impl Pines {
    /// El pin (su entrada del almacen) que tiene esa ventana, si es uno
    /// abierto. Los pines en vivo no cuentan: no tienen entrada.
    pub fn pin_de_ventana(&self, hwnd: isize) -> Option<u64> {
        self.vivos
            .iter()
            .find(|(_, p)| p.hwnd().0 as isize == hwnd)
            .map(|(id, _)| *id)
    }

    /// Los pines a la vista (no escondidos), con donde estan: lo que entra
    /// al guardar todo lo abierto como grupo.
    pub fn pines_a_la_vista(&self) -> Vec<(u64, Option<PinGuardado>)> {
        let mut v: Vec<(u64, Option<PinGuardado>)> = self
            .vivos
            .iter()
            .filter(|(id, p)| p.visible() && !self.escondidos.contains(id))
            .map(|(id, _)| (*id, posicion_guardada(&self.almacen, *id)))
            .collect();
        v.sort_by_key(|(id, _)| *id);
        v
    }

    /// Donde esta un pin abierto ahora.
    pub fn sitio_del_pin(&self, id: u64) -> Option<PinGuardado> {
        posicion_guardada(&self.almacen, id)
    }

    pub fn pin_abierto(&self, id: u64) -> bool {
        self.vivos.contains_key(&id)
    }

    /// Si el pin sigue en el almacen (no se elimino).
    pub fn pin_existe(&self, id: u64) -> bool {
        self.almacen.borrow().entradas().iter().any(|e| e.id == id)
    }

    /// **Cierra un pin de un grupo** y devuelve donde estaba (para el grupo).
    pub fn cerrar_pin_del_grupo(&mut self, id: u64) -> Option<PinGuardado> {
        let sitio = posicion_guardada(&self.almacen, id);
        if !self.vivos.contains_key(&id) {
            return sitio;
        }
        if let Err(e) = self.almacen.borrow_mut().actualizar_pin(id, None) {
            tracing::warn!(?e, id, "no se pudo marcar el pin del grupo como cerrado");
        }
        self.vivos.remove(&id);
        self.escondidos.remove(&id);
        self.herramientas.remove(&id);
        self.pizarras.remove(&id);
        self.marcas.remove(&id);
        self.refrescar_panel();
        sitio
    }

    /// **Devuelve un pin de un grupo** a `sitio` (o a donde lo tenga el
    /// almacen). Si ya estaba abierto, lo saca si estaba escondido. `false`
    /// si ya no existe (se elimino) o no hay donde ponerlo.
    pub fn abrir_pin_del_grupo(
        &mut self,
        id: u64,
        sitio: Option<PinGuardado>,
        disposicion: &DisposicionMonitores,
    ) -> bool {
        if !self.pin_existe(id) {
            return false;
        }
        if let Some(p) = self.vivos.get(&id) {
            if self.escondidos.remove(&id) {
                p.esconder(false);
            }
            return true;
        }
        let guardado = sitio.or_else(|| posicion_guardada(&self.almacen, id));
        let Some(g) = guardado else {
            return false;
        };
        if let Err(e) = self.almacen.borrow_mut().actualizar_pin(id, Some(g)) {
            tracing::warn!(?e, id, "no se pudo devolver el pin del grupo al almacen");
            return false;
        }
        // Solo este, aunque su grupo de color este oculto: lo pidio el grupo.
        self.restaurar_donde(disposicion, Some(id));
        self.refrescar_panel();
        self.vivos.contains_key(&id)
    }

    /// El nombre de un pin para la lista del grupo (como en «Pines
    /// abiertos»), este abierto o no.
    pub fn nombre_del_pin(&self, id: u64) -> Option<String> {
        let t = &self.textos.v2;
        let a = self.almacen.borrow();
        let e = a.entradas().iter().find(|e| e.id == id)?;
        let nombre = match e.tipo {
            TipoEntrada::Imagen => {
                format!("{} · {}", t.tipo_foto, e.creado.get(..10).unwrap_or(""))
            }
            TipoEntrada::Nota => {
                let texto = std::fs::read_to_string(a.ruta_objeto(e)).unwrap_or_default();
                match nombre_de_nota(&texto) {
                    n if n.is_empty() => t.tipo_nota.clone(),
                    n => n,
                }
            }
            TipoEntrada::Archivo => e
                .ruta
                .as_ref()
                .and_then(|r| r.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| t.tipo_archivo.clone()),
        };
        Some(nombre)
    }

    /// Donde estaba un pin recien cerrado con su ✕: lo apunto la pila de
    /// «Restaurar el ultimo cerrado».
    pub(super) fn sitio_al_cerrar(&self, id: u64) -> Option<PinGuardado> {
        self.reabrir
            .borrow()
            .iter()
            .rev()
            .find(|(i, _)| *i == id)
            .map(|(_, g)| *g)
    }
}
