//! **Saber si cambio algo bajo una carpeta**, sin recorrerla: Windows
//! (`FindFirstChangeNotificationW`) marca el aviso y quien vigila lo mira
//! cuando le viene bien (sin esperar).
//!
//! Lo usa el indice de documentos del asistente
//! (`apps/pindesk/src/asistente/documentos.rs`) para ponerse al dia solo
//! cuando entra o cambia algo en `proyectos\`. Aqui y no en la aplicacion
//! porque la aplicacion prohibe `unsafe`.
//!
//! **Una vigia por carpeta para todo el proceso** ([`oir`]): la nube, la
//! sincronizacion automatica y Jev quieren saber lo mismo de `proyectos\`.
//! En vez de que cada uno recorra la carpeta entera cada pocos segundos, un
//! solo hilo espera el aviso de Windows y se lo cuenta a todos. Los avisos
//! de Windows no son de fiar en todas partes (una unidad de red o un USB
//! pueden no darlos): quien escucha sigue mirando de vez en cuando, despacio.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pindesk_sistema::campana::Campana;

use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::{
    FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
    FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
};
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::core::HSTRING;

/// Un aviso de cambios en una carpeta y sus subcarpetas.
pub struct VigiaCarpeta(HANDLE);

// SAFETY: el HANDLE de una notificacion de cambios se puede usar desde
// cualquier hilo (FindNextChangeNotification y WaitForSingleObject no estan
// atados al que lo creo), y solo lo cierra el Drop de su dueno.
unsafe impl Send for VigiaCarpeta {}

impl VigiaCarpeta {
    /// `None` si la carpeta no esta o Windows no deja vigilarla.
    pub fn nueva(carpeta: &Path) -> Option<VigiaCarpeta> {
        Self::de(carpeta, true)
    }

    /// [`Self::nueva`] sin mirar dentro de sus subcarpetas.
    pub fn solo_esta(carpeta: &Path) -> Option<VigiaCarpeta> {
        Self::de(carpeta, false)
    }

    fn de(carpeta: &Path, con_las_de_dentro: bool) -> Option<VigiaCarpeta> {
        if !carpeta.is_dir() {
            return None;
        }
        // SAFETY: una ruta valida; el HANDLE se cierra en `drop`.
        let h = unsafe {
            FindFirstChangeNotificationW(
                &HSTRING::from(carpeta.as_os_str()),
                con_las_de_dentro,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_LAST_WRITE
                    | FILE_NOTIFY_CHANGE_SIZE,
            )
        }
        .ok()?;
        Some(VigiaCarpeta(h))
    }

    /// Si cambio algo desde la ultima vez que se pregunto. No espera.
    pub fn cambio(&self) -> bool {
        // SAFETY: HANDLE vivo de `FindFirstChangeNotificationW`.
        unsafe {
            if WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 {
                let _ = FindNextChangeNotification(self.0);
                return true;
            }
        }
        false
    }

    /// Espera hasta que cambie algo o pase `tope`. `true` si cambio. Para
    /// un hilo que solo vive para vigilar (la impresora «PinDesk»).
    pub fn esperar(&self, tope: std::time::Duration) -> bool {
        let ms = u32::try_from(tope.as_millis()).unwrap_or(u32::MAX - 1);
        // SAFETY: HANDLE vivo de `FindFirstChangeNotificationW`.
        unsafe {
            if WaitForSingleObject(self.0, ms) == WAIT_OBJECT_0 {
                let _ = FindNextChangeNotification(self.0);
                return true;
            }
        }
        false
    }
}

impl Drop for VigiaCarpeta {
    fn drop(&mut self) {
        // SAFETY: HANDLE de `FindFirstChangeNotificationW`, cerrado una vez.
        unsafe {
            let _ = FindCloseChangeNotification(self.0);
        }
    }
}

// --------------------------------------------------- la de todo el proceso

/// Tras un aviso, lo que se deja pasar antes de contarlo: guardar un chat
/// son varias escrituras seguidas, y asi llegan como una.
const RAFAGA: Duration = Duration::from_millis(500);
/// Si la carpeta no esta (aun) o Windows no deja vigilarla, cada cuanto se
/// vuelve a probar.
const REINTENTAR: Duration = Duration::from_secs(60);
/// Lo mas que se espera de una vez a Windows (para ver si la carpeta sigue).
const ESPERA_MAXIMA: Duration = Duration::from_secs(10 * 60);

/// Las carpetas vigiladas, cada una con su campana.
static VIGILADAS: Mutex<Vec<(PathBuf, Arc<Campana>)>> = Mutex::new(Vec::new());

/// **Quien escucha una carpeta** ([`oir`]). Mientras viva, su aviso corre
/// con cada cambio; [`Oido::cambio`] dice si hubo alguno desde la ultima vez
/// que se pregunto. Al soltarlo deja de avisar.
pub struct Oido {
    campana: Arc<Campana>,
    id: u64,
    visto: u64,
}

impl Oido {
    /// Si cambio algo desde la ultima vez que se pregunto (o desde que se
    /// apunto). No espera.
    pub fn cambio(&mut self) -> bool {
        let v = self.campana.version();
        let hubo = v != self.visto;
        self.visto = v;
        hubo
    }
}

impl Drop for Oido {
    fn drop(&mut self) {
        self.campana.dejar(self.id);
    }
}

/// **Apuntarse a los cambios bajo `carpeta`** (y sus subcarpetas). `aviso`
/// corre en el hilo de la vigia tras cada rafaga de cambios: tiene que ser
/// corto (mandar por un canal, despertar un `Condvar`). La primera vez que
/// alguien pide una carpeta se lanza su hilo; los demas comparten el mismo.
/// Si la carpeta aun no esta, se vigila en cuanto aparezca (y eso cuenta
/// como cambio).
pub fn oir(carpeta: &Path, aviso: impl Fn() + Send + 'static) -> Oido {
    let campana = {
        let mut v = VIGILADAS.lock().unwrap_or_else(|e| e.into_inner());
        match v.iter().find(|(c, _)| c == carpeta) {
            Some((_, campana)) => campana.clone(),
            None => {
                let campana = Arc::new(Campana::nueva());
                let suya = campana.clone();
                let ruta = carpeta.to_path_buf();
                let lanzado = std::thread::Builder::new()
                    .name("vigia-carpeta".into())
                    .spawn(move || {
                        // En los nucleos eficientes (EcoQoS): no tiene prisa.
                        pindesk_sistema::hilo_de_fondo();
                        vigilar(&ruta, &suya)
                    });
                if let Err(e) = lanzado {
                    tracing::warn!(?e, "no se pudo lanzar la vigia de la carpeta");
                }
                v.push((carpeta.to_path_buf(), campana.clone()));
                campana
            }
        }
    };
    let id = campana.oir(aviso);
    Oido {
        visto: campana.version(),
        campana,
        id,
    }
}

/// El hilo de una carpeta: duerme en Windows hasta que algo cambia.
fn vigilar(carpeta: &Path, campana: &Campana) {
    let mut vigia: Option<VigiaCarpeta> = None;
    let mut falto = false;
    loop {
        if vigia.is_none() {
            vigia = VigiaCarpeta::nueva(carpeta);
            match &vigia {
                // Aparecio (o se dejo vigilar) tras no estar: lo de mientras
                // no se vio, asi que cuenta como cambio.
                Some(_) if falto => campana.tocar(),
                Some(_) => {}
                None => {
                    falto = true;
                    std::thread::sleep(REINTENTAR);
                    continue;
                }
            }
        }
        let Some(v) = vigia.as_ref() else { continue };
        if v.esperar(ESPERA_MAXIMA) {
            std::thread::sleep(RAFAGA);
            // Lo que llego durante la rafaga va en este mismo aviso.
            let _ = v.cambio();
            campana.tocar();
        }
        if !carpeta.is_dir() {
            // Se borro o se desmonto: se vuelve a probar luego.
            vigia = None;
            falto = true;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn avisa_de_un_fichero_nuevo_y_no_antes() {
        let d = std::env::temp_dir().join(format!("pixpin-vigia-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sub")).unwrap();
        let v = VigiaCarpeta::nueva(&d).unwrap();
        assert!(!v.cambio());
        std::fs::write(d.join("sub").join("x.txt"), "hola").unwrap();
        let mut visto = false;
        for _ in 0..50 {
            if v.cambio() {
                visto = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(visto);
        // Una carpeta que no esta: nada, sin panico.
        assert!(VigiaCarpeta::nueva(&d.join("no-esta")).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn la_de_todo_el_proceso_avisa_a_todos_y_deja_al_soltar() {
        let d = std::env::temp_dir().join(format!("pixpin-vigia-comun-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("sub")).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let t = tx.clone();
        let mut a = oir(&d, move || {
            let _ = t.send('a');
        });
        let b = oir(&d, move || {
            let _ = tx.send('b');
        });
        // Caso negativo: sin tocar nada, nada.
        assert!(!a.cambio());
        // Dejar que el hilo se ponga a esperar antes de escribir.
        std::thread::sleep(Duration::from_millis(200));
        std::fs::write(d.join("sub").join("x.txt"), "hola").unwrap();
        let mut oidos = Vec::new();
        while let Ok(c) = rx.recv_timeout(Duration::from_secs(5)) {
            oidos.push(c);
            if oidos.contains(&'a') && oidos.contains(&'b') {
                break;
            }
        }
        assert!(oidos.contains(&'a') && oidos.contains(&'b'), "{oidos:?}");
        assert!(a.cambio());
        assert!(!a.cambio(), "una vez por cambio");
        // Solto `b`: ya no le avisa.
        drop(b);
        while rx.try_recv().is_ok() {}
        std::fs::write(d.join("y.txt"), "otra").unwrap();
        let mut solo = Vec::new();
        while let Ok(c) = rx.recv_timeout(Duration::from_secs(3)) {
            solo.push(c);
        }
        assert!(!solo.contains(&'b'), "{solo:?}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
