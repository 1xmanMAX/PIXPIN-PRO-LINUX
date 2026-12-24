//! **Lo que el usuario anade a una coleccion del sistema** (`LoPropio.kt`):
//! sus propiedades propias, los cambios de nombre, orden u ocultacion de las
//! calculadas, sus vistas y plantillas (el `esquema`, con el id de la
//! coleccion del sistema) y los valores de sus propiedades propias por fila.
//!
//! Mientras el almacen de verdad no tenga sitio para ello vive en un archivo
//! por coleccion ([`LoPropioEnDisco`]), con el formato de copia JSON de los
//! conectores; otra implementacion de [`AlmacenDeLoPropio`] basta para
//! cambiarlo.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use crate::conectores::formato_json;
use crate::modelo::*;

use super::datos::BaseDelSistema;

#[derive(Clone, Debug, PartialEq)]
pub struct LoPropio {
    pub esquema: Base,
    pub valores: BTreeMap<IdFila, BTreeMap<IdProp, Valor>>,
}

/// Por que una fila no puede recibir un valor propio.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SinFilaEstable {
    /// Algun aparato que recibe la lista pintaria el marcador.
    NoSePuede,
    /// La tarea ya no esta donde se vio (o no se pudo escribir en su lista).
    NoEsta,
}

pub trait AlmacenDeLoPropio {
    /// Lo que haya que hacer antes de leer la fuente por primera vez (migrar
    /// lo de antes puede marcar tareas).
    fn preparar(&self) {}
    fn leer(&self, b: BaseDelSistema) -> Option<LoPropio>;
    fn guardar(&mut self, b: BaseDelSistema, l: &LoPropio);
    /// Lo de varias a la vez (el que lo lee todo cada vez, de una pasada).
    fn leer_varias(&self, l: &[BaseDelSistema]) -> HashMap<BaseDelSistema, LoPropio> {
        l.iter()
            .filter_map(|b| Some((*b, self.leer(*b)?)))
            .collect()
    }
    /// Si lo guardado puede cambiar sin pasar por aqui (la sincronizacion):
    /// entonces se vuelve a leer al refrescar y tras guardar.
    fn cambia_por_fuera(&self) -> bool {
        false
    }
    /// **El id con que se guardan los valores de `fila`**: el mismo o, en una
    /// tarea nombrada por su posicion, el del marcador que recibe ahora.
    /// `texto`: el de la tarea que se ve; si en su sitio ya hay otra, no se
    /// marca.
    fn fila_estable(
        &mut self,
        b: BaseDelSistema,
        fila: &IdFila,
        texto: Option<&str>,
    ) -> Result<IdFila, SinFilaEstable> {
        let _ = (b, texto);
        Ok(fila.clone())
    }
}

#[derive(Default)]
pub struct LoPropioEnMemoria {
    datos: HashMap<BaseDelSistema, LoPropio>,
}

impl AlmacenDeLoPropio for LoPropioEnMemoria {
    fn leer(&self, b: BaseDelSistema) -> Option<LoPropio> {
        self.datos.get(&b).cloned()
    }
    fn guardar(&mut self, b: BaseDelSistema, l: &LoPropio) {
        self.datos.insert(b, l.clone());
    }
}

/// Un archivo por coleccion en `carpeta` (`<nombre>.json`), con el formato
/// de copia de las colecciones: el esquema propio y una «fila» por cada fila
/// del sistema que tiene algun valor propio. Se escribe a un temporal y se
/// renombra (o lo de antes entero o lo nuevo entero).
pub struct LoPropioEnDisco {
    carpeta: PathBuf,
}

impl LoPropioEnDisco {
    pub fn new(carpeta: impl Into<PathBuf>) -> Self {
        LoPropioEnDisco {
            carpeta: carpeta.into(),
        }
    }

    fn archivo(&self, b: BaseDelSistema) -> PathBuf {
        self.carpeta.join(format!("{}.json", b.nombre()))
    }
}

impl AlmacenDeLoPropio for LoPropioEnDisco {
    fn leer(&self, b: BaseDelSistema) -> Option<LoPropio> {
        let texto = std::fs::read_to_string(self.archivo(b)).ok()?;
        let c = formato_json::leer(&texto)?;
        Some(LoPropio {
            esquema: c.base,
            valores: c.filas.into_iter().map(|f| (f.id, f.valores)).collect(),
        })
    }

    fn guardar(&mut self, b: BaseDelSistema, l: &LoPropio) {
        let filas: Vec<Fila> = l
            .valores
            .iter()
            .filter(|(_, v)| !v.is_empty())
            .map(|(id, v)| {
                Fila::nueva(
                    id.clone(),
                    l.esquema.id.clone(),
                    v.clone(),
                    Vec::new(),
                    MetaFila {
                        creado: 0,
                        editado: 0,
                        creado_por: None,
                        editado_por: None,
                        chat: "sistema".into(),
                        padre: None,
                        aparato_creador: String::new(),
                    },
                )
            })
            .collect();
        let texto = formato_json::texto(&l.esquema, &filas);
        if std::fs::create_dir_all(&self.carpeta).is_err() {
            return;
        }
        let destino = self.archivo(b);
        let temporal = destino.with_extension("json.tmp");
        let escrito = (|| -> std::io::Result<()> {
            use std::io::Write;
            let mut f = std::fs::File::create(&temporal)?;
            f.write_all(texto.as_bytes())?;
            f.sync_all()?;
            drop(f);
            std::fs::rename(&temporal, &destino)
        })();
        if escrito.is_err() {
            let _ = std::fs::remove_file(&temporal);
        }
    }
}
