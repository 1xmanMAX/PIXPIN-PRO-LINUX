//! **Los aparatos del grupo**: crear uno, sus miembros, donde estan
//! (`sincro/direcciones.txt`, el formato del movil) y salir. Sobre los mismos
//! ficheros que Windows, el Mac y Android.

use std::path::{Path, PathBuf};

use pindesk_proyecto::identidad::Identidad;
use pindesk_proyecto::vista::DiscoPc;
use pindesk_sincro::disco::Disco;

use super::red;

/// El nombre que lleva este equipo si nadie le puso otro.
pub fn nombre_del_equipo() -> String {
    std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Linux".into())
}

pub fn identidad(raiz: &Path) -> std::io::Result<Identidad> {
    Identidad::leer_o_crear(raiz, &nombre_del_equipo())
}

/// Crea un grupo con este equipo dentro (letra `a`) y devuelve su codigo.
pub fn crear(raiz: &Path) -> Result<String, String> {
    identidad(raiz).map_err(|e| e.to_string())?;
    let disco = DiscoPc::nuevo(raiz);
    let actual = disco.identidad().map_err(|e| e.to_string())?;
    if let Some(c) = actual.codigo {
        return Ok(c);
    }
    let mut fallo = None;
    let codigo = pindesk_sincro::grupo::nuevo_codigo(|n| {
        red::azar_menor_que(n).unwrap_or_else(|e| {
            fallo = Some(e);
            0
        })
    });
    if let Some(e) = fallo {
        return Err(e);
    }
    let yo = pindesk_sincro::mensajes::Aparato {
        letra: Some("a".into()),
        desde: pindesk_sistema::entorno::ahora_utc_ms(),
        ..actual.yo
    };
    disco
        .guardar_identidad(&pindesk_sincro::disco::Identidad {
            yo: yo.clone(),
            codigo: Some(codigo.clone()),
            miembros: vec![yo],
            bajas: Vec::new(),
        })
        .and_then(|()| disco.sellar())
        .map_err(|e| e.to_string())?;
    Ok(codigo)
}

/// Sale del grupo y olvida lo acordado con los demas (`sincro/base/`). No se
/// borra ningun chat.
pub fn salir(raiz: &Path) -> std::io::Result<()> {
    let actual = identidad(raiz)?;
    let mut yo = actual.yo.clone();
    yo.letra = None;
    yo.desde = 0;
    Identidad {
        yo,
        codigo: None,
        miembros: Vec::new(),
        bajas: Vec::new(),
        resto: actual.resto,
    }
    .guardar(raiz)?;
    let base = raiz.join("sincro").join("base");
    if base.exists() {
        std::fs::remove_dir_all(base)?;
    }
    Ok(())
}

/// Un aparato del grupo (no este).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Miembro {
    pub id: String,
    pub nombre: String,
    /// Es un telefono o una tableta.
    pub movil: bool,
    /// La ultima vez que se sincronizo con el (ms UTC), 0 si nunca.
    pub ultima_vez: i64,
}

pub fn miembros(raiz: &Path, i: &Identidad) -> Vec<Miembro> {
    if i.codigo.is_none() {
        return Vec::new();
    }
    let disco = DiscoPc::nuevo(raiz);
    let mut v: Vec<Miembro> = i
        .miembros
        .iter()
        .filter(|m| m.id != i.yo.id && !m.id.is_empty())
        .map(|m| Miembro {
            id: m.id.clone(),
            nombre: m.nombre.clone(),
            movil: matches!(m.tipo.as_deref(), Some("movil" | "tableta")),
            ultima_vez: disco.ultima_vez(&m.id),
        })
        .collect();
    v.sort_by_key(|m| m.nombre.to_lowercase());
    v
}

// ------------------------------------------------------- las direcciones

fn fichero(raiz: &Path) -> PathBuf {
    raiz.join("sincro").join("direcciones.txt")
}

/// Donde estaba cada uno la ultima vez: id, host y puerto. Lo roto se salta.
pub fn direcciones(raiz: &Path) -> Vec<(String, String, u16)> {
    std::fs::read_to_string(fichero(raiz))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut p = l.split('\t');
            let (id, host) = (p.next()?, p.next()?);
            let puerto = p.next()?.trim().parse().ok()?;
            Some((id.to_string(), host.to_string(), puerto))
        })
        .collect()
}

pub fn direccion(raiz: &Path, id: &str) -> Option<(String, u16)> {
    direcciones(raiz)
        .into_iter()
        .find(|d| d.0 == id)
        .map(|(_, h, p)| (h, p))
}

/// Apunta donde esta `id`; lo mismo otra vez no se vuelve a escribir.
pub fn apuntar(raiz: &Path, id: &str, host: &str, puerto: u16) {
    static CERROJO: std::sync::Mutex<()> = std::sync::Mutex::new(());
    if puerto == 0 || host.is_empty() || id.is_empty() {
        return;
    }
    let _c = CERROJO.lock().unwrap_or_else(|e| e.into_inner());
    let mut todas = direcciones(raiz);
    if todas
        .iter()
        .any(|d| d.0 == id && d.1 == host && d.2 == puerto)
    {
        return;
    }
    todas.retain(|d| d.0 != id);
    todas.push((id.into(), host.into(), puerto));
    let texto: String = todas
        .iter()
        .map(|(i, h, p)| format!("{i}\t{h}\t{p}\n"))
        .collect();
    let f = fichero(raiz);
    let _ = std::fs::create_dir_all(raiz.join("sincro"));
    let _ = pindesk_sincro::disco::escribir_atomico(&f, texto.as_bytes());
}

/// «hace 5 min»: sin horas exactas, que no hacen falta para decidir.
pub fn hace_cuanto(cuando: i64, ahora: i64) -> String {
    let min = (ahora - cuando).max(0) / 60_000;
    match min {
        0 => "ahora mismo".into(),
        1..=59 => format!("hace {min} min"),
        60..=1439 => format!("hace {} h", min / 60),
        1440..=2879 => "ayer".into(),
        _ => format!("hace {} días", min / 1440),
    }
}
