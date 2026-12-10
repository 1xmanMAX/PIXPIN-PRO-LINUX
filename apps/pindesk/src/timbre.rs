//! **El timbre de los visores** (rendimiento fase 2, 8-nov-2026).
//!
//! Los visores (el de documentos, el de hojas) despertaban veinte o cinco
//! veces por segundo aunque nadie los tocara, solo para mirar cosas que
//! cambian otros hilos: el modo oscuro de otro lector, la voz que lee, lo
//! que llega de Lectura Veloz, lo que anoto el asistente, los comentarios
//! que trae la sincronizacion. Ahora duermen hasta su siguiente hora de
//! verdad (la pastilla que se va, guardar lo anotado) y quien cambia algo
//! **toca el timbre**: cada visor apuntado se despierta una vez y mira.
//!
//! - [`tocar`] despierta a todos (es raro: una luna/sol, un parrafo nuevo).
//! - Cada [`Timbre`] de un documento de un chat oye ademas a Windows en
//!   `proyectos\` (la vigia de todo el proceso, la misma de la
//!   sincronizacion: no cuesta un hilo mas): lo que traiga otro aparato
//!   despierta a quien lo tiene abierto. Uno suelto (de Descargas, de otro
//!   disco) no se vigila: nadie le trae nada, y vigilar su carpeta entera
//!   (o la raiz de un disco) seria despertar con cada fichero ajeno.
//! - [`Timbre::tomar`] dice si sono desde la ultima vez. Lo que mira el disco
//!   lo hace con su propio tope (los comentarios, cada 1,5 s como mucho), asi
//!   que quien lo oye tiene que volver a mirar pasado ese tope:
//!   [`Timbre::espera`] lo cuenta.
//!
//! Lo que Windows no avisa (una unidad de red, otro programa por un camino
//! raro) sigue llegando por el respaldo lento: [`RESPALDO`].

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Sin timbre, cada esto se mira igual (lo que nadie avisa).
pub(crate) const RESPALDO: Duration = Duration::from_secs(5);
/// Tras sonar, se vuelve a mirar pasado esto: lo bastante para que los que
/// miran el disco con tope (los comentarios, 1,5 s; la tinta, 0,7 s) ya lo
/// hayan hecho de verdad.
pub(crate) const MIRAR_OTRA_VEZ: Duration = Duration::from_millis(1_600);

/// Los visores apuntados: su ventana y su marca.
static APUNTADOS: Mutex<Vec<(isize, Arc<AtomicBool>)>> = Mutex::new(Vec::new());

/// **Despierta a todos los visores** (desde cualquier hilo).
pub(crate) fn tocar() {
    let v = APUNTADOS.lock().unwrap_or_else(|e| e.into_inner());
    for (h, sonado) in v.iter() {
        sonado.store(true, Ordering::SeqCst);
        pindesk_shell::overlay::despertar(*h);
    }
}

/// El timbre de un visor: vive lo que su ventana.
pub(crate) struct Timbre {
    hwnd: isize,
    sonado: Arc<AtomicBool>,
    _oido: Option<pindesk_shell::vigia_carpeta::Oido>,
    /// Hasta cuando hay que volver a mirar tras el ultimo toque.
    otra_vez: Option<Instant>,
    /// Cuando se miro por el respaldo.
    respaldo: Instant,
}

impl Timbre {
    /// Apunta la ventana `hwnd` y, si hay `doc`, oye su carpeta.
    pub(crate) fn nuevo(hwnd: isize, doc: Option<&Path>) -> Timbre {
        let sonado = Arc::new(AtomicBool::new(false));
        APUNTADOS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((hwnd, sonado.clone()));
        let oido = doc.and_then(carpeta_a_oir).map(|c| {
            let s = sonado.clone();
            pindesk_shell::vigia_carpeta::oir(&c, move || {
                s.store(true, Ordering::SeqCst);
                pindesk_shell::overlay::despertar(hwnd);
            })
        });
        Timbre {
            hwnd,
            sonado,
            _oido: oido,
            otra_vez: None,
            respaldo: Instant::now(),
        }
    }

    /// **Una vuelta del bucle**: si sono (o toca el respaldo, o volver a
    /// mirar tras un toque). Lo que diga, que se mire: es barato, cada cosa
    /// lleva su tope.
    pub(crate) fn tomar(&mut self) -> bool {
        let ahora = Instant::now();
        let sono = self.sonado.swap(false, Ordering::SeqCst);
        if sono {
            self.otra_vez = Some(ahora + MIRAR_OTRA_VEZ);
        }
        let otra_vez = self.otra_vez.is_some_and(|t| ahora >= t);
        if otra_vez {
            self.otra_vez = None;
        }
        let respaldo = ahora.duration_since(self.respaldo) >= RESPALDO;
        if respaldo || sono || otra_vez {
            self.respaldo = ahora;
        }
        sono || otra_vez || respaldo
    }

    /// Cuanto puede dormir el visor por el timbre: hasta volver a mirar
    /// tras un toque o hasta el respaldo.
    pub(crate) fn espera(&self) -> Duration {
        espera(Instant::now(), self.respaldo, self.otra_vez)
    }
}

/// Lo puro de [`Timbre::espera`].
fn espera(ahora: Instant, respaldo: Instant, otra_vez: Option<Instant>) -> Duration {
    let r = (respaldo + RESPALDO).saturating_duration_since(ahora);
    match otra_vez {
        Some(t) => r.min(t.saturating_duration_since(ahora)),
        None => r,
    }
    .max(Duration::from_millis(1))
}

impl Drop for Timbre {
    fn drop(&mut self) {
        APUNTADOS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(h, s)| !(*h == self.hwnd && Arc::ptr_eq(s, &self.sonado)));
    }
}

/// Que carpeta se oye por un documento: `proyectos\` entera si esta dentro
/// (la vigia que ya tiene el proceso); si no, ninguna.
fn carpeta_a_oir(doc: &Path) -> Option<std::path::PathBuf> {
    let proyectos = crate::oscuro::ubicacion().map(|u| u.raiz().join("proyectos"));
    carpeta_para(doc, proyectos.as_deref())
}

/// Lo puro de [`carpeta_a_oir`].
fn carpeta_para(doc: &Path, proyectos: Option<&Path>) -> Option<std::path::PathBuf> {
    proyectos
        .filter(|p| doc.starts_with(p))
        .map(Path::to_path_buf)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn dentro_de_proyectos_se_oye_proyectos_y_fuera_nada() {
        let p = Path::new(r"C:\datos\proyectos");
        assert_eq!(
            carpeta_para(
                Path::new(r"C:\datos\proyectos\abc\adjuntos\a.docx"),
                Some(p)
            ),
            Some(p.to_path_buf())
        );
        // Caso negativo: uno suelto no vigila su carpeta (ni la raiz).
        assert_eq!(
            carpeta_para(Path::new(r"C:\Descargas\a.docx"), Some(p)),
            None
        );
        assert_eq!(carpeta_para(Path::new(r"C:\a.docx"), Some(p)), None);
        assert_eq!(carpeta_para(Path::new("a.docx"), None), None);
    }

    #[test]
    fn duerme_hasta_el_respaldo_o_hasta_volver_a_mirar() {
        let t0 = Instant::now();
        assert_eq!(espera(t0, t0, None), RESPALDO);
        let t = t0 + Duration::from_millis(500);
        assert_eq!(espera(t0, t0, Some(t)), Duration::from_millis(500));
        // Caso negativo: pasado todo, no cero (seria girar sin dormir).
        assert_eq!(
            espera(t0 + RESPALDO * 2, t0, None),
            Duration::from_millis(1)
        );
    }

    #[test]
    fn un_toque_avisa_ahora_y_otra_vez_despues() {
        let mut t = Timbre::nuevo(0, None);
        assert!(!t.tomar(), "caso negativo: nadie toco");
        tocar();
        assert!(t.tomar());
        assert!(!t.tomar(), "ya lo tomo");
        assert!(t.otra_vez.is_some(), "y se vuelve a mirar luego");
        assert!(t.espera() <= MIRAR_OTRA_VEZ);
        drop(t);
        assert!(
            APUNTADOS.lock().unwrap().iter().all(|(h, _)| *h != 0),
            "al soltarlo se desapunta"
        );
    }
}
