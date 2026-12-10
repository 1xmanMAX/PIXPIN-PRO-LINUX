//! **Los topes de las caches segun el equipo** (9-nov-2026).
//!
//! Cada cache de imagenes tenia un tope fijo (96 MB las miniaturas, 96 MB
//! el grafito, 256 MB las imagenes de Office, 96 MB las hojas de un PDF...)
//! pensado para un equipo con memoria de sobra. Sumados, en uno de 4 GB con
//! graficos integrados —donde cada bitmap de Direct2D vive tambien en la
//! RAM— eran mas de lo que cabe. Aqui se dividen todos por lo mismo
//! ([`pindesk_nivel::divisor_de_caches`]): a la mitad en nivel Ligero o con
//! 4 GB, a la cuarta parte con las dos cosas.
//!
//! Es un valor del proceso que fija `main` una vez al arrancar, con los
//! hechos del equipo, antes de abrir ninguna ventana (como el nivel, no
//! cambia en caliente). Sin fijar (las pruebas), los topes van enteros.

use std::sync::atomic::{AtomicU8, Ordering};

use pindesk_nivel::Nivel;

/// Por cuanto se dividen los topes. 1 hasta que `main` lo fije.
static DIVISOR: AtomicU8 = AtomicU8::new(1);

/// Lo fija `main` con la RAM del equipo y el nivel decidido. Devuelve el
/// divisor, para el registro.
pub fn fijar_equipo(ram_fisica_bytes: u64, nivel: Nivel) -> u8 {
    let d = pindesk_nivel::divisor_de_caches(ram_fisica_bytes, nivel);
    DIVISOR.store(d, Ordering::Relaxed);
    d
}

/// **El tope de una cache** con base `base` (lo que pesa en un equipo con
/// memoria de sobra), ya dividido para este equipo.
pub fn presupuesto(base: usize) -> usize {
    base / DIVISOR.load(Ordering::Relaxed).max(1) as usize
}

/// **Modo cuidadoso**: 4 GB o menos, o nivel Ligero (la misma regla que
/// `aligerar::modo_cuidadoso` de la app). Ahi las imagenes del lienzo se
/// leen a 2048 de lado y lo que espera vivo por si acaso (las ventanas del
/// overlay, el WebView2 de Python) se suelta antes.
pub fn cuidadoso() -> bool {
    DIVISOR.load(Ordering::Relaxed) >= 2
}

/// **Devuelve la reserva de memoria de video al quedarse detras** (9-nov-2026):
/// lo que el editor ya hacia (`MotorRender::devolver_memoria`), para las
/// demas ventanas con motor propio (el chat, el lector de PDF, los visores).
/// Se llama al principio de cada vuelta del bucle de la ventana, entre
/// fotogramas: al pasar de delante a detras (otra ventana delante, o
/// minimizada) devuelve una vez lo que Direct2D y el controlador guardan de
/// reserva. Perder el primer plano manda mensajes a la ventana
/// (`WM_ACTIVATE`), asi que esa vuelta llega aunque no se mueva el raton.
#[cfg(windows)]
pub struct AlQuedarseDetras {
    detras: bool,
    /// Los avisos de poca memoria de Windows (`pindesk_nivel::presion`):
    /// con uno nuevo, el motor recorta sus caches segun el aviso
    /// (`MotorRender::recortar`).
    presion: pindesk_nivel::presion::Vigia,
}

#[cfg(windows)]
impl Default for AlQuedarseDetras {
    fn default() -> Self {
        Self::nuevo()
    }
}

#[cfg(windows)]
impl AlQuedarseDetras {
    /// La ventana empieza delante.
    pub fn nuevo() -> Self {
        Self {
            detras: false,
            presion: pindesk_nivel::presion::Vigia::default(),
        }
    }

    /// Una vuelta: si `hwnd` acaba de quedarse detras o minimizada, devuelve
    /// la memoria del motor `motor` (cuyo D3D es `d3d`). Si a Windows le
    /// falta memoria desde la vuelta anterior, ademas recorta las caches del
    /// motor (`MotorRender::recortar`) segun el aviso: a la mitad con la
    /// ventana delante, todo lo que no se ve con ella detras
    /// (`presion::para_la_ventana`). Devuelve el recorte hecho, para que la
    /// ventana recorte tambien las suyas (las vistas previas del chat).
    pub fn vuelta(
        &mut self,
        hwnd: windows::Win32::Foundation::HWND,
        motor: &crate::MotorRender,
        d3d: &windows::Win32::Graphics::Direct3D11::ID3D11Device,
    ) -> pindesk_nivel::presion::Recorte {
        use pindesk_nivel::presion::{self, Recorte};
        // SAFETY: consulta de solo lectura del estado de una ventana.
        let minimizada = unsafe { windows::Win32::UI::WindowsAndMessaging::IsIconic(hwnd) };
        let detras = minimizada.as_bool() || !crate::superficie::en_primer_plano(hwnd);
        let ahora = detras && !self.detras;
        self.detras = detras;
        let recorte = presion::para_la_ventana(self.presion.recorte(), detras);
        if recorte != Recorte::Nada {
            motor.recortar(d3d, recorte);
        } else if ahora {
            motor.devolver_memoria(d3d);
        }
        recorte
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_fijar_los_topes_van_enteros() {
        // Las pruebas no fijan el equipo: nada de esto puede depender de la
        // maquina en la que corren.
        assert_eq!(presupuesto(96), 96);
        assert!(!cuidadoso());
    }
}
