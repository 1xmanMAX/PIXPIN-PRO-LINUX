//! **Donde esta el fichero de cada burbuja, sin leer el disco en cada
//! fotograma** (fluidez, 22-nov-2026).
//!
//! `ruta_del_mensaje` de una foto que llego del movil (`pixpin:files/…`)
//! lee y desmenuza `proyectos/indice.json` entero, y el `proyecto.json` de
//! cada ficha sin marca de chat, para saber en que carpeta vive
//! (`vista::chat_de_ficha`). Lo preguntaban en cada fotograma, por cada foto,
//! quien pinta (`pintar_foto`), quien pide las previas que se ven y las de
//! dos pantallas por cada lado (`fotos_de_los_puestos`) y la onda de la nota
//! de voz que suena: decenas de lecturas de disco por fotograma mientras se
//! desliza, que es lo que hacia ir a tirones un chat con fotos del movil.
//!
//! Aqui se guarda lo ya resuelto. Solo para MIRAR (pintar, pedir previas):
//! quien abre, envia o escribe un fichero sigue preguntando al disco. Se
//! olvida todo si el indice cambia (se mira, como mucho, cada
//! [`MIRAR_CADA`]) y, por si cambio un `proyecto.json`, cada [`OLVIDAR_CADA`].

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use pindesk_proyecto::cuaderno::Mensaje;

/// Cada cuanto se mira si el indice cambio.
const MIRAR_CADA: Duration = Duration::from_millis(500);
/// Cada cuanto se olvida todo aunque el indice no cambie.
const OLVIDAR_CADA: Duration = Duration::from_secs(10);
/// Mas de estas y se empieza de cero: un chat enorme no llena la memoria.
const MAXIMO: usize = 8192;

struct Memo {
    raiz: PathBuf,
    creado: Instant,
    mirado: Instant,
    huella: Option<(SystemTime, u64)>,
    /// El chat de cada ficha (`vista::chat_de_ficha`).
    chats: HashMap<String, Option<String>>,
    /// La ruta del mensaje -> (ficha, nombre, la ruta en el disco).
    rutas: HashMap<String, Vec<(String, String, Option<PathBuf>)>>,
    cuantas: usize,
}

fn huella(raiz: &Path) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(pindesk_proyecto::almacen::ruta(raiz)).ok()?;
    Some((m.modified().ok()?, m.len()))
}

impl Memo {
    fn nuevo(raiz: &Path) -> Self {
        let ahora = Instant::now();
        Memo {
            raiz: raiz.to_path_buf(),
            creado: ahora,
            mirado: ahora,
            huella: huella(raiz),
            chats: HashMap::new(),
            rutas: HashMap::new(),
            cuantas: 0,
        }
    }

    /// Si lo guardado sigue valiendo para `raiz`.
    fn vale(&mut self, raiz: &Path) -> bool {
        if self.raiz != raiz || self.creado.elapsed() >= OLVIDAR_CADA || self.cuantas >= MAXIMO {
            return false;
        }
        if self.mirado.elapsed() >= MIRAR_CADA {
            self.mirado = Instant::now();
            if huella(raiz) != self.huella {
                return false;
            }
        }
        true
    }
}

thread_local! {
    static MEMO: RefCell<Option<Memo>> = const { RefCell::new(None) };
}

/// **`ruta_del_mensaje` para mirar**: lo mismo, recordado (ver el modulo).
pub(super) fn ruta_a_la_vista(raiz: &Path, proyecto: &str, m: &Mensaje) -> Option<PathBuf> {
    let relativa = m.ruta.as_deref().filter(|r| !r.is_empty())?;
    MEMO.with_borrow_mut(|memo| {
        if !memo.as_mut().is_some_and(|g| g.vale(raiz)) {
            *memo = Some(Memo::nuevo(raiz));
        }
        let g = memo.as_mut()?;
        // Por la ruta y sin crear llave: en cada fotograma casi todo esta.
        if let Some((_, _, r)) = g
            .rutas
            .get(relativa)
            .and_then(|v| v.iter().find(|(f, n, _)| f == proyecto && *n == m.nombre))
        {
            return r.clone();
        }
        let chats = &mut g.chats;
        let ruta = pindesk_proyecto::vista::ruta_real_con(raiz, proyecto, relativa, || {
            chats
                .entry(proyecto.to_string())
                .or_insert_with(|| pindesk_proyecto::vista::chat_de_ficha(raiz, proyecto))
                .clone()
        })
        .map(|ruta| pindesk_proyecto::vista::con_la_extension_del_nombre(raiz, ruta, &m.nombre));
        g.rutas.entry(relativa.to_string()).or_default().push((
            proyecto.to_string(),
            m.nombre.clone(),
            ruta.clone(),
        ));
        g.cuantas += 1;
        ruta
    })
}
