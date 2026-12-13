//! **Los colores de las ventanas de las funciones, los del chat** (11-dic-2026,
//! el dueno: «siempre la misma UI: modo dia, modo noche, color del tema»).
//!
//! Tareas, el horario, el Timeline, la galeria, Estudiar la clase, Buscar
//! todo, Grabar, Figuras, el menu rapido y Sincronizar piden aqui sus colores
//! con [`pal`] en cada fotograma. Salen de `pindesk_ui::paleta_ventanas` (un
//! solo sitio, con sus pruebas de contraste) y siguen lo mismo que el chat:
//!
//! - el dia o la noche de Ajustes (con «Sistema» y «Automatico», Windows o la
//!   hora; con Cosmos, la noche);
//! - el color del tema o Aurora, si estan puestos; si no, los de siempre.
//!
//! **En vivo**: cada ventana guarda la [`huella`] que pinto y, si cambia, se
//! repinta entera. Las que duermen sin plazo se apuntan con [`Despertador`]
//! y [`despertar_todas`] (lo llama `apariencia::aplicar`) las despierta.

#![forbid(unsafe_code)]

use std::cell::Cell;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use pindesk_render::Color;
use pindesk_ui::paleta_ventanas::{self as pv, Paleta};

use super::color::con_alfa;
use crate::caja_dibujo::hex;

/// La paleta de ahora, ya en `Color` de pintar. Los nombres son los de
/// [`Paleta`]: ver alli que es cada uno.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tema {
    pub noche: bool,
    pub fondo: Color,
    pub panel: Color,
    pub tarjeta: Color,
    pub tarjeta_encima: Color,
    pub tarjeta_hecha: Color,
    pub caja: Color,
    pub caja_encima: Color,
    pub dialogo: Color,
    pub borde: Color,
    pub contorno: Color,
    pub texto: Color,
    pub cuerpo: Color,
    pub suave: Color,
    pub gris: Color,
    pub tinta: Color,
    pub acento: Color,
    pub relleno: Color,
    pub sobre_relleno: Color,
    pub contenedor: Color,
    pub sobre_contenedor: Color,
    pub enlace: Color,
    pub rojo: Color,
    pub rojo_texto: Color,
    pub verde: Color,
    pub verde_texto: Color,
    pub naranja: Color,
    pub naranja_texto: Color,
    pub amarillo: Color,
    pub amarillo_texto: Color,
}

impl Tema {
    pub const fn de(p: &Paleta) -> Tema {
        Tema {
            noche: p.noche,
            fondo: hex(p.fondo),
            panel: hex(p.panel),
            tarjeta: hex(p.tarjeta),
            tarjeta_encima: hex(p.tarjeta_encima),
            tarjeta_hecha: hex(p.tarjeta_hecha),
            caja: hex(p.caja),
            caja_encima: hex(p.caja_encima),
            dialogo: hex(p.dialogo),
            borde: hex(p.borde),
            contorno: hex(p.contorno),
            texto: hex(p.texto),
            cuerpo: hex(p.cuerpo),
            suave: hex(p.suave),
            gris: hex(p.gris),
            tinta: hex(p.tinta),
            acento: hex(p.acento),
            relleno: hex(p.relleno),
            sobre_relleno: hex(p.sobre_relleno),
            contenedor: hex(p.contenedor),
            sobre_contenedor: hex(p.sobre_contenedor),
            enlace: hex(p.enlace),
            rojo: hex(p.rojo),
            rojo_texto: hex(p.rojo_texto),
            verde: hex(p.verde),
            verde_texto: hex(p.verde_texto),
            naranja: hex(p.naranja),
            naranja_texto: hex(p.naranja_texto),
            amarillo: hex(p.amarillo),
            amarillo_texto: hex(p.amarillo_texto),
        }
    }

    /// La tinta de los velos con alfa `a`: blanca de noche, oscura de dia
    /// (pasar el raton, rayas y realces translucidos).
    pub fn velo(&self, a: f32) -> Color {
        con_alfa(self.tinta, a)
    }
}

static CLASICA_NOCHE: Tema = Tema::de(&pv::CLASICA_NOCHE);
static CLASICA_DIA: Tema = Tema::de(&pv::CLASICA_DIA);

/// **Si la app va de noche**: lo mismo que mira el chat (el «Aspecto» de
/// Ajustes, Windows o la hora) y, con Cosmos, siempre de noche.
pub fn noche() -> bool {
    !(pindesk_shell::entorno::tema_claro() && !crate::tema_cosmos::activo())
}

/// El tema para un dia o una noche dados (y el juego puesto de ahora).
pub fn con_noche(noche: bool) -> &'static Tema {
    match pindesk_ui::aurora::con_noche(noche) {
        Some(a) => pindesk_ui::aurora::derivado(a, |a| Tema::de(&pv::de_aurora(a))),
        None if noche => &CLASICA_NOCHE,
        None => &CLASICA_DIA,
    }
}

/// Cada cuanto se vuelve a mirar el dia o la noche aunque nadie avise (un
/// cambio de Windows con «Sistema», la hora con «Automatico»).
const RELEER: Duration = Duration::from_millis(700);

thread_local! {
    /// Lo ultimo calculado en este hilo (cada ventana tiene el suyo): el
    /// tema, la version del aspecto con que se hizo y cuando.
    static VISTO: Cell<Option<(&'static Tema, u64, Instant)>> = const { Cell::new(None) };
}

/// **Los colores de ahora** para pintar una ventana de funcion. Barato: se
/// recalcula al cambiar el aspecto (`aurora::version`) o cada [`RELEER`].
pub fn pal() -> &'static Tema {
    let version = pindesk_ui::aurora::version();
    VISTO.with(|v| {
        if let Some((t, ver, cuando)) = v.get()
            && ver == version
            && cuando.elapsed() < RELEER
        {
            return t;
        }
        let t = con_noche(noche());
        v.set(Some((t, version, Instant::now())));
        t
    })
}

/// La tinta de los velos de ahora con alfa `a` (ver [`Tema::velo`]): lo que
/// antes era `blanco(a)` sobre las ventanas oscuras.
pub fn velo(a: f32) -> Color {
    pal().velo(a)
}

/// **Que tema se pinto**: si cambia, la ventana se repinta entera.
pub fn huella() -> usize {
    pal() as *const Tema as usize
}

/// Si el tema cambio desde `visto` (y lo apunta): para el bucle de cada
/// ventana, que entonces repinta.
pub fn cambio(visto: &mut usize) -> bool {
    let h = huella();
    if *visto != h {
        *visto = h;
        true
    } else {
        false
    }
}

/// Las ventanas abiertas que quieren enterarse ya de un cambio de aspecto.
static APUNTADAS: Mutex<Vec<isize>> = Mutex::new(Vec::new());

/// **Apunta una ventana** para que [`despertar_todas`] la despierte; se
/// borra sola al soltarlo (al cerrar la ventana).
pub struct Despertador(isize);

impl Despertador {
    pub fn nuevo(hwnd: isize) -> Despertador {
        APUNTADAS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(hwnd);
        Despertador(hwnd)
    }
}

impl Drop for Despertador {
    fn drop(&mut self) {
        APUNTADAS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|h| *h != self.0);
    }
}

/// **Despierta a las ventanas apuntadas** (cambio el aspecto en Ajustes):
/// miran [`cambio`] y se repintan con los colores nuevos.
pub fn despertar_todas() {
    let v = APUNTADAS.lock().unwrap_or_else(|e| e.into_inner());
    for h in v.iter() {
        pindesk_shell::overlay::despertar(*h);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_tema_de_dia_es_claro_y_el_de_noche_oscuro() {
        assert!(!CLASICA_DIA.noche && CLASICA_NOCHE.noche);
        assert!(CLASICA_DIA.fondo.r > 0.9 && CLASICA_DIA.texto.r < 0.2);
        assert!(CLASICA_NOCHE.fondo.r < 0.2 && CLASICA_NOCHE.texto.r > 0.9);
        // Caso negativo: el velo de dia oscurece, no aclara.
        assert_eq!(CLASICA_DIA.velo(0.1).r, 0.0);
        assert_eq!(CLASICA_NOCHE.velo(0.1).r, 1.0);
    }

    #[test]
    fn el_despertador_se_borra_al_soltarlo() {
        let d = Despertador::nuevo(-12345);
        assert!(APUNTADAS.lock().unwrap().contains(&-12345));
        drop(d);
        assert!(!APUNTADAS.lock().unwrap().contains(&-12345));
    }
}
