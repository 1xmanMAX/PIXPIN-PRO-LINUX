//! **Las propuestas de cambios que esperan al usuario** (Android
//! `PropuestaDeCambios.alProponer`, `d7efdc36`): `proponer_cambios`
//! (`documentos_acciones`) deja aqui la copia con los cambios
//! (`pindesk_docs::propuesta`) y la pildora del agente la ensena con
//! **Aceptar / Rechazar**. Aceptar la mete como version nueva en el mismo
//! chat («Nombre (revisado).ext»); rechazar la borra. El original no se toca
//! en ningun caso.

use std::path::PathBuf;
use std::sync::Mutex;

use serde_json::json;

use super::acciones::Mandar;

/// Una propuesta lista para decidir.
#[derive(Debug, Clone, PartialEq)]
pub struct Propuesta {
    /// Un numero para no confundirlas.
    pub id: u64,
    /// El nombre del original, como lo ve el usuario.
    pub nombre: String,
    /// La copia con los cambios (en la carpeta temporal).
    pub copia: PathBuf,
    /// Lo que cambia, dicho para una persona.
    pub cambios: Vec<String>,
    /// El chat del original (la version nueva va al mismo).
    pub proyecto: String,
    pub motivo: Option<String>,
}

static PENDIENTES: Mutex<Vec<Propuesta>> = Mutex::new(Vec::new());
static SIGUIENTE: Mutex<u64> = Mutex::new(1);

/// **Deja una propuesta** para que la vea el usuario.
pub fn apuntar(mut p: Propuesta) -> u64 {
    let id = {
        let mut s = SIGUIENTE.lock().unwrap_or_else(|e| e.into_inner());
        let id = *s;
        *s += 1;
        id
    };
    p.id = id;
    PENDIENTES.lock().unwrap_or_else(|e| e.into_inner()).push(p);
    id
}

/// La primera que espera, si hay.
pub fn primera() -> Option<Propuesta> {
    PENDIENTES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .first()
        .cloned()
}

fn quitar(id: u64) -> Option<Propuesta> {
    let mut v = PENDIENTES.lock().unwrap_or_else(|e| e.into_inner());
    let i = v.iter().position(|p| p.id == id)?;
    Some(v.remove(i))
}

/// **Aceptar**: la copia entra en su chat como «Nombre (revisado).ext».
/// Devuelve ese nombre.
pub fn aceptar(id: u64, mandar: &Mandar) -> Result<String, String> {
    let p = quitar(id).ok_or("esa propuesta ya no espera")?;
    let nombre = pindesk_docs::propuesta::nombre_revisado(&p.nombre);
    let carpeta = std::env::temp_dir().join("pixpin-asistente").join(format!(
        "revisado-{}",
        pindesk_shell::entorno::ahora_utc_ms()
    ));
    std::fs::create_dir_all(&carpeta).map_err(|e| e.to_string())?;
    let destino = carpeta.join(&nombre);
    std::fs::copy(&p.copia, &destino).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&p.copia);
    let texto = match &p.motivo {
        Some(m) if !m.trim().is_empty() => format!("[archivo 01] «{nombre}»: {}", m.trim()),
        _ => format!("[archivo 01] «{nombre}»"),
    };
    let proyecto = if p.proyecto.trim().is_empty() {
        serde_json::Value::Null
    } else {
        json!(p.proyecto)
    };
    let pedido = json!({"pindesk": 1, "accion": "chat", "proyecto": proyecto,
        "texto": texto, "archivos": [destino]});
    match mandar(&pedido.to_string()) {
        pindesk_shell::mensajero::respuesta::ACEPTADO => Ok(nombre),
        _ => Err("PinDesk no acepto la version nueva".into()),
    }
}

/// **Rechazar**: la copia se borra.
pub fn rechazar(id: u64) {
    if let Some(p) = quitar(id) {
        let _ = std::fs::remove_file(&p.copia);
    }
}
