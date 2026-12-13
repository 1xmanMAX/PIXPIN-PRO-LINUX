//! **Un visor abierto cuyo archivo cambia en el disco se vuelve a abrir con
//! lo nuevo** (Android `40b700b0`, `ArchivoAlDia.Vigia`: al volver al frente
//! con el archivo cambiado, la chapa y otra vez abierto con lo nuevo).
//!
//! En el PC el caso es «Editar en Word / Excel…» o «Abrir con otra
//! aplicacion» desde la pastilla del visor: la otra aplicacion guarda encima
//! del mismo archivo y el visor de PinDesk seguia ensenando lo de antes hasta
//! cerrarlo y abrirlo otra vez. Ahora:
//!
//! - Al abrir, el sello del archivo (fecha y peso) se apunta
//!   (`pindesk_sistema::al_dia::al_dia`, que suelta lo de antes si cambio
//!   desde la ultima vez que se abrio).
//! - Mientras esta abierto, el visor mira el sello **cuando Windows avisa**
//!   de un cambio bajo `proyectos\` (la vigia que ya comparten la nube y la
//!   sincronizacion, `pindesk_shell::vigia_carpeta`; despierta a la ventana)
//!   y, para un archivo de fuera de los proyectos, **cuando el visor vuelve a
//!   moverse** (el raton al volver de Word es la vuelta al frente), como
//!   mucho cada [`CADA`].
//! - Si cambio, el visor guarda lo suyo (la pagina, el aumento, lo anotado:
//!   lo que guarda siempre al cerrar), se cierra y se abre otra vez **en el
//!   mismo sitio de la pantalla** ([`reabrir_en`]) con un aviso corto
//!   ([`tomar_reapertura`]). La pagina y el aumento vuelven solos: el visor
//!   los lee al abrir de lo que guardo al cerrar.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use pindesk_geom::Rect;
use pindesk_sistema::al_dia::Vigia;

/// Lo mas a menudo que se mira el disco sin aviso de Windows.
pub const CADA: Duration = Duration::from_secs(1);

/// La clave del aviso al volver a abrirse.
pub const CLAVE_DEL_AVISO: &str = "visor-actualizado-fuera";

/// Lo que dura el aviso, en milisegundos.
pub const MS_DEL_AVISO: u64 = 3000;

/// **La vigia de un visor abierto.** Mientras viva, la vigia de la carpeta
/// despierta a la ventana con cada cambio.
pub struct AlDiaDelVisor {
    vigia: Vigia,
    oido: Option<pindesk_shell::vigia_carpeta::Oido>,
    hwnd: isize,
    /// Desde cuando cambio por ultima vez: se espera a que se quede quieto
    /// ([`QUIETO`]) para no abrir un archivo a medio guardar.
    desde: Option<Instant>,
}

/// Lo que el archivo tiene que estar sin cambiar antes de volver a abrirlo
/// (Word y Excel lo escriben en varios pasos).
pub const QUIETO: Duration = Duration::from_millis(800);

impl AlDiaDelVisor {
    /// Al abrir el visor de `ruta` en la ventana `hwnd`.
    pub fn nuevo(raiz: &Path, ruta: &Path, hwnd: isize) -> AlDiaDelVisor {
        pindesk_sistema::al_dia::al_dia(ruta);
        let oido = carpeta_que_oir(raiz, ruta).map(|c| {
            pindesk_shell::vigia_carpeta::oir(&c, move || {
                pindesk_shell::overlay::despertar(hwnd);
            })
        });
        AlDiaDelVisor {
            vigia: Vigia::nueva(ruta),
            oido,
            hwnd,
            desde: None,
        }
    }

    /// **Si toca volver a abrir**: el archivo cambio desde que se abrio y ya
    /// lleva [`QUIETO`] sin cambiar (y esta). Barato: un `stat` como mucho
    /// cada [`CADA`], o enseguida si Windows aviso de un cambio.
    pub fn cambio(&mut self) -> bool {
        let avisado = self.oido.as_mut().is_some_and(|o| o.cambio());
        let ahora = Instant::now();
        let esperando = self.desde.is_some();
        if self.vigia.cambio_cada(ahora, CADA, avisado || esperando) {
            self.desde = Some(ahora);
            self.despertar_en(QUIETO);
            return false;
        }
        let Some(t) = self.desde else { return false };
        if ahora.saturating_duration_since(t) < QUIETO {
            return false;
        }
        if pindesk_sistema::al_dia::Sello::de(self.vigia.ruta()).is_none() {
            // Borrado para escribirlo otra vez: aun no.
            self.despertar_en(QUIETO);
            return false;
        }
        self.desde = None;
        tracing::info!(ruta = %self.vigia.ruta().display(), "visor: el archivo cambio fuera; se vuelve a abrir");
        true
    }

    /// **Lo de ahora es lo que se ve**: el propio visor acaba de escribir el
    /// archivo (exportar encima) y no hay nada que volver a abrir.
    pub fn ya_visto(&mut self) {
        self.vigia = Vigia::nueva(self.vigia.ruta());
        self.desde = None;
    }

    /// Despierta a la ventana dentro de `cuanto` (su bucle duerme sin plazo
    /// cuando no hay nada que hacer).
    fn despertar_en(&self, cuanto: Duration) {
        let hwnd = self.hwnd;
        let _ = std::thread::Builder::new()
            .name("visor-al-dia".into())
            .spawn(move || {
                std::thread::sleep(cuanto);
                pindesk_shell::overlay::despertar(hwnd);
            });
    }
}

/// La carpeta cuya vigia se oye: `proyectos\` (una para todo el proceso,
/// que ya usan la nube y la sincronizacion) si el archivo vive alli. Fuera
/// de los proyectos no se lanza otra (seria un hilo mas por carpeta para
/// siempre): basta mirar al volver al visor.
fn carpeta_que_oir(raiz: &Path, ruta: &Path) -> Option<PathBuf> {
    let proyectos = raiz.join("proyectos");
    ruta.starts_with(&proyectos).then_some(proyectos)
}

/// Los visores que se van a volver a abrir: donde estaban.
static REAPERTURAS: Mutex<Vec<(PathBuf, Rect)>> = Mutex::new(Vec::new());

/// **Apunta que el visor de `ruta` se vuelve a abrir** en `area`.
pub fn reabrir_en(ruta: &Path, area: Rect) {
    let mut v = REAPERTURAS.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|(r, _)| r != ruta);
    v.push((ruta.to_path_buf(), area));
}

/// **Al abrir un visor**: si es que se vuelve a abrir porque su archivo
/// cambio, el sitio donde estaba (y toca el aviso). Una vez.
pub fn tomar_reapertura(ruta: &Path) -> Option<Rect> {
    let mut v = REAPERTURAS.lock().unwrap_or_else(|e| e.into_inner());
    let i = v.iter().position(|(r, _)| r == ruta)?;
    Some(v.remove(i).1)
}

/// El sitio de un visor al abrir: el que tenia si se vuelve a abrir, o el
/// de siempre (`lector_pin::area_inicial`). Con si toca el aviso.
pub fn area_al_abrir(ruta: &Path) -> (Rect, bool) {
    match tomar_reapertura(ruta) {
        Some(a) => (a, true),
        None => (crate::lector_pin::area_inicial().0, false),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_se_oye_proyectos_y_lo_de_fuera_no_lanza_otra_vigia() {
        let raiz = Path::new("C:/datos/PinDesk");
        assert_eq!(
            carpeta_que_oir(
                raiz,
                &raiz.join("proyectos").join("abc").join("informe.docx")
            ),
            Some(raiz.join("proyectos"))
        );
        assert_eq!(
            carpeta_que_oir(raiz, Path::new("C:/Users/yo/Downloads/libro.xlsx")),
            None
        );
    }

    #[test]
    fn la_reapertura_se_toma_una_vez_y_la_ultima_manda() {
        let r = Path::new("C:/x/plano-reapertura.pdf");
        let a = Rect {
            x: 10,
            y: 20,
            ancho: 300,
            alto: 400,
        };
        let b = Rect {
            x: 50,
            y: 60,
            ancho: 700,
            alto: 800,
        };
        reabrir_en(r, a);
        reabrir_en(r, b);
        assert_eq!(tomar_reapertura(r), Some(b));
        assert_eq!(tomar_reapertura(r), None);
        // Caso negativo: otro archivo no se lleva el sitio de este.
        reabrir_en(r, a);
        assert_eq!(tomar_reapertura(Path::new("C:/x/otro.pdf")), None);
        assert_eq!(tomar_reapertura(r), Some(a));
    }
}
