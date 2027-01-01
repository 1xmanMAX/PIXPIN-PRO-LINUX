//! **PinDesk para Linux**: la app de la bandeja que captura la pantalla,
//! deja lo capturado flotando (pines) y lo guarda en la galeria, con los
//! mismos datos que la version de Windows (`~/.local/share/PinDesk`).
//!
//! Un solo proceso, dirigido por eventos: sin nada que hacer no se despierta
//! (0 % de CPU en reposo, la misma regla que en Windows). La segunda vez que
//! se arranca `pindesk` no abre otra app: le pasa la orden a la que ya corre
//! (`pindesk capturar`, `pindesk pinear foto.png`), y asi cualquier
//! escritorio puede poner un atajo propio aunque Wayland no deje registrar
//! atajos globales.
//!
//! Plan y decisiones: docs/investigacion/2026-12-10-linux.md.

#[cfg(target_os = "linux")]
mod anotar;
#[cfg(target_os = "linux")]
mod app;
#[cfg(target_os = "linux")]
mod atajo_x11;
#[cfg(target_os = "linux")]
mod avisos;
#[cfg(target_os = "linux")]
mod bandeja;
#[cfg(target_os = "linux")]
mod bandeja_temporal;
#[cfg(target_os = "linux")]
mod espera;
#[cfg(target_os = "linux")]
mod stickers;
// El componente de escribir de Windows entero: aqui aun no se usa todo.
#[allow(dead_code)]
#[cfg(target_os = "linux")]
mod caja_texto;
#[cfg(target_os = "linux")]
mod captura;
#[cfg(target_os = "linux")]
mod chat;
#[cfg(target_os = "linux")]
mod con_la_ia;
#[cfg(target_os = "linux")]
mod datos;
#[cfg(target_os = "linux")]
mod escritorio;
#[cfg(target_os = "linux")]
mod funciones;
#[cfg(target_os = "linux")]
mod galeria;
#[cfg(target_os = "linux")]
mod instancia;
#[cfg(target_os = "linux")]
mod letra;
#[cfg(target_os = "linux")]
mod menu;
#[cfg(target_os = "linux")]
mod mesa;
#[cfg(target_os = "linux")]
mod orden;
#[cfg(target_os = "linux")]
mod panel;
#[cfg(target_os = "linux")]
mod pestana;
#[cfg(target_os = "linux")]
mod pin;
#[cfg(target_os = "linux")]
mod pixeles;
#[cfg(target_os = "linux")]
mod principal;
#[cfg(target_os = "linux")]
mod seleccion;
#[cfg(target_os = "linux")]
mod sincro;
#[cfg(target_os = "linux")]
mod ui;
#[cfg(target_os = "linux")]
mod vigia_portapapeles;
#[cfg(target_os = "linux")]
mod voz;

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    app::principal()
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("pindesk-linux es la version de Linux de PinDesk; en este sistema usa la suya.");
}
