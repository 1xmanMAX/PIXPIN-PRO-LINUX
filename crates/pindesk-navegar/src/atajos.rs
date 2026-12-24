//! **Las teclas del navegador**, las de cualquier navegador: la dirección
//! (Ctrl+L, Alt+D, F6), las páginas (Ctrl+T, Ctrl+W, Ctrl+Tab, Ctrl+1…9) e
//! imprimir (Ctrl+P).

/// Lo que pide una tecla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Atajo {
    Direccion,
    Nueva,
    Cerrar,
    /// La página de `paso` puestos más allá.
    Vecina(i32),
    /// La número tal (9, la última).
    Numero(u32),
    Imprimir,
}

/// El atajo de una tecla (su código de Windows y sus modificadores), si lo
/// es. Con Ctrl y Alt a la vez, no: es AltGr (la «@»).
pub fn de_tecla(vk: u32, ctrl: bool, shift: bool, alt: bool) -> Option<Atajo> {
    match (vk, ctrl, alt) {
        (0x4C, true, false) if !shift => Some(Atajo::Direccion),
        (0x44, false, true) if !shift => Some(Atajo::Direccion),
        (0x75, false, false) if !shift => Some(Atajo::Direccion),
        (0x54, true, false) if !shift => Some(Atajo::Nueva),
        (0x57 | 0x73, true, false) if !shift => Some(Atajo::Cerrar),
        (0x09, true, false) => Some(Atajo::Vecina(if shift { -1 } else { 1 })),
        // Ctrl+AvPág y Ctrl+RePág.
        (0x22, true, false) if !shift => Some(Atajo::Vecina(1)),
        (0x21, true, false) if !shift => Some(Atajo::Vecina(-1)),
        (0x31..=0x39, true, false) if !shift => Some(Atajo::Numero(vk - 0x30)),
        (0x50, true, false) if !shift => Some(Atajo::Imprimir),
        _ => None,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_teclas_de_siempre() {
        assert_eq!(de_tecla(0x4C, true, false, false), Some(Atajo::Direccion));
        assert_eq!(de_tecla(0x44, false, false, true), Some(Atajo::Direccion));
        assert_eq!(de_tecla(0x54, true, false, false), Some(Atajo::Nueva));
        assert_eq!(de_tecla(0x57, true, false, false), Some(Atajo::Cerrar));
        assert_eq!(de_tecla(0x09, true, true, false), Some(Atajo::Vecina(-1)));
        assert_eq!(de_tecla(0x33, true, false, false), Some(Atajo::Numero(3)));
        assert_eq!(de_tecla(0x50, true, false, false), Some(Atajo::Imprimir));
    }

    #[test]
    fn lo_que_se_escribe_es_de_la_pagina() {
        // Una letra sola, AltGr (la «@» es AltGr+2) y Ctrl+C.
        assert_eq!(de_tecla(0x4C, false, false, false), None);
        assert_eq!(de_tecla(0x32, true, false, true), None);
        assert_eq!(de_tecla(0x43, true, false, false), None);
        assert_eq!(de_tecla(0x09, false, false, false), None);
    }
}
