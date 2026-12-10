//! **El atajo global en X11** (`XGrabKey` en la ventana raiz): lo que en
//! Windows es `RegisterHotKey`. Un hilo con su propia conexion espera la
//! tecla y no gasta nada mientras tanto.
//!
//! En Wayland ninguna app puede escuchar el teclado de las demas; ahi el
//! atajo lo pone el escritorio llamando a `pindesk capturar` (ver
//! `orden::AYUDA`).

use pindesk_sistema::Atajo;
use pindesk_sistema::atajo::Tecla;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode, ModMask};

/// El keysym de X11 de la tecla final.
pub fn keysym(t: Tecla) -> u32 {
    match t {
        Tecla::Letra(c) => u32::from(c.to_ascii_lowercase()),
        Tecla::Digito(d) => u32::from(b'0' + d),
        Tecla::Funcion(n) => 0xFFBE + u32::from(n.saturating_sub(1)),
        Tecla::Imprimir => 0xFF61,
        Tecla::Insertar => 0xFF63,
    }
}

/// Los modificadores de X11 del atajo.
pub fn mascara(a: &Atajo) -> ModMask {
    let m = a.modificadores;
    let mut r = ModMask::from(0u16);
    if m.ctrl {
        r |= ModMask::CONTROL;
    }
    if m.alt {
        r |= ModMask::M1;
    }
    if m.shift {
        r |= ModMask::SHIFT;
    }
    if m.win {
        r |= ModMask::M4;
    }
    r
}

/// Registra `atajo` y llama a `al_pulsar` cada vez. Devuelve error si otra
/// app ya lo tiene (X11 contesta `BadAccess`).
pub fn escuchar(atajo: Atajo, al_pulsar: impl Fn() + Send + 'static) -> Result<(), String> {
    let (c, n) = x11rb::connect(None).map_err(|e| e.to_string())?;
    let raiz = c.setup().roots[n].root;
    let (min, max) = (c.setup().min_keycode, c.setup().max_keycode);
    let mapa = c
        .get_keyboard_mapping(min, max - min + 1)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?;
    let buscado = keysym(atajo.tecla);
    let por_tecla = mapa.keysyms_per_keycode.max(1) as usize;
    let codigo = mapa
        .keysyms
        .chunks(por_tecla)
        .position(|s| s.contains(&buscado))
        .map(|i| min + i as u8)
        .ok_or("esa tecla no esta en el teclado")?;
    let base = mascara(&atajo);
    // Con y sin Bloq Mayus y Bloq Num: si no, con Bloq Num encendido el
    // atajo no llegaria nunca.
    for extra in [
        ModMask::from(0u16),
        ModMask::LOCK,
        ModMask::M2,
        ModMask::LOCK | ModMask::M2,
    ] {
        c.grab_key(
            true,
            raiz,
            base | extra,
            codigo,
            GrabMode::ASYNC,
            GrabMode::ASYNC,
        )
        .map_err(|e| e.to_string())?
        .check()
        .map_err(|_| format!("{atajo:?} ya lo usa otra aplicacion"))?;
    }
    c.flush().map_err(|e| e.to_string())?;
    std::thread::Builder::new()
        .name("pindesk-atajo".into())
        .spawn(move || {
            while let Ok(ev) = c.wait_for_event() {
                if let Event::KeyPress(k) = ev
                    && k.detail == codigo
                {
                    al_pulsar();
                }
            }
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ctrl_alt_x_en_x11() {
        let a: Atajo = "Ctrl+Alt+X".parse().unwrap();
        assert_eq!(keysym(a.tecla), u32::from(b'x'));
        assert_eq!(mascara(&a), ModMask::CONTROL | ModMask::M1);
        assert_eq!(keysym(Tecla::Funcion(1)), 0xFFBE);
        assert_eq!(keysym(Tecla::Funcion(12)), 0xFFC9);
        assert_eq!(keysym(Tecla::Digito(3)), u32::from(b'3'));
    }
}
