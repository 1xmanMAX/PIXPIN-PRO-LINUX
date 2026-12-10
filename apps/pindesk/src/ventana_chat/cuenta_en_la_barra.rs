//! **La cuenta en la fila del buscador** (9-dic-2026, el dueno: «todo
//! alineado en una recta como en Android»). Como en la lista de chats de
//! Android 0.278 (`ListaDeChats.kt`: buscar, ajustes, IA, la cuenta y
//! sincronizar), un boton redondo a la izquierda del de sincronizar. Las
//! cuentas (cuando se ve) son de `pindesk_ui::cuenta_en_la_barra` y el sitio
//! de `Disposicion::boton_cuenta`; aqui se pinta, se apunta donde quedo para
//! que el clic busque en lo mismo que se pinto, y se hace lo pulsado.
//!
//! - Sin sesion y con servidor en la compilacion: la persona en el redondo
//!   marron. Pulsada, la ventana de entrar de siempre (Google o el codigo
//!   por correo), con «Ahora no».
//! - Con sesion: el circulo con la inicial; pulsada, Ajustes › Cuenta
//!   dentro del chat.
//! - Sin servidor en la compilacion: nada (nunca un boton que lleve a «no
//!   disponible»).

use std::cell::Cell;

use pindesk_geom::{Punto, Rect};
use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Pintor};
use pindesk_ui::cuenta_en_la_barra::{self as ui, Boton};

use super::{Tema, con_alfa, rf};

/// Donde quedo el boton en el ultimo fotograma (sin pintar, ninguno).
#[derive(Default)]
pub(super) struct CuentaEnLaBarra {
    pintado: Cell<Option<(Boton, Rect)>>,
}

/// Lo que se ve ahora, sin red (lo guardado de la cuenta).
fn ahora() -> Option<(Boton, String)> {
    let f = pindesk_cuenta::ficha();
    let con_cuenta = pindesk_cuenta::con_cuenta();
    let b = ui::boton(pindesk_cuenta::configurado(), con_cuenta, f.entrando)?;
    let nombre = f
        .cuenta
        .map(|c| c.nombre.filter(|n| !n.trim().is_empty()).unwrap_or(c.email))
        .unwrap_or_default();
    Some((b, nombre))
}

impl CuentaEnLaBarra {
    /// Que hay bajo el punto.
    pub(super) fn en(&self, l: Punto) -> Option<Boton> {
        self.pintado
            .get()
            .filter(|(_, r)| r.contiene(l))
            .map(|(b, _)| b)
    }

    /// Lo pinta en la fila del buscador, en su sitio
    /// (`Disposicion::boton_cuenta`). `sobre`: el raton esta encima.
    pub(super) fn pintar(
        &self,
        p: &Pintor,
        d: &pindesk_ui::chat::Disposicion,
        tema: &Tema,
        escala: u32,
        sobre: bool,
    ) {
        let r = d.boton_cuenta(escala);
        let Some((boton, nombre)) = ahora().filter(|_| r.ancho > 0) else {
            self.pintado.set(None);
            return;
        };
        self.pintado.set(Some((boton, r)));
        match (boton, ui::inicial(&nombre)) {
            (Boton::Cuenta, Some(letra)) => {
                let c = rf(r);
                let centro = (c.x + c.ancho / 2.0, c.y + c.alto / 2.0);
                p.circulo(centro, c.alto / 2.0, tema.enviar);
                if sobre {
                    p.circulo(centro, c.alto / 2.0, con_alfa(tema.texto, 0.18));
                }
                let tam = c.alto * 0.46;
                let (w, h) = p.medir_texto(&letra, tam);
                p.texto(
                    &letra,
                    c.x + (c.ancho - w) / 2.0,
                    c.y + (c.alto - h) / 2.0,
                    tam,
                    Color::BLANCO,
                );
            }
            _ => super::pintar_boton_de_la_cabecera(p, r, &mi::PERSON, sobre, tema),
        }
    }
}

/// **Lo pulsado**: sin sesion, la ventana de entrar de siempre; con ella,
/// Ajustes › Cuenta (se piden con el mismo `WM_COMMAND` que manda la
/// bandeja, y el hilo principal los abre dentro de este chat).
pub(super) fn pulsar(b: Boton) {
    match b {
        Boton::IniciarSesion | Boton::Entrando => crate::hoja_pro::iniciar_sesion(),
        Boton::Cuenta => {
            crate::ventana_ajustes::ir_a_seccion("cuenta");
            pindesk_shell::mensajero::pedir_ventana_principal(
                pindesk_store::comandos::Comando::AbrirAjustes.id(),
            );
        }
    }
}

/// Lo que se apunta, para las pruebas.
#[cfg(test)]
impl CuentaEnLaBarra {
    fn apuntar(&self, b: Boton, r: Rect) {
        self.pintado.set(Some((b, r)));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_clic_busca_donde_se_pinto() {
        let v = CuentaEnLaBarra::default();
        assert_eq!(v.en(Punto { x: 1, y: 1 }), None, "sin pintar no hay boton");
        let r = Rect {
            x: 200,
            y: 40,
            ancho: 32,
            alto: 32,
        };
        v.apuntar(Boton::IniciarSesion, r);
        assert_eq!(v.en(Punto { x: 216, y: 56 }), Some(Boton::IniciarSesion));
        assert_eq!(v.en(Punto { x: 5, y: 5 }), None);
    }
}
