//! El panel de propiedades de un pin que se anota: el color, el grosor y lo
//! demas de la herramienta o de lo elegido, **el mismo panel del lienzo**
//! (`panel_dibujo`, que monta `pindesk_ui::panel_lateral` con la tabla de
//! `pindesk_ui::propiedades`).
//!
//! Antes la barra del pin no tenia color: habia que abrir el pin en el
//! lienzo para cambiar de tinta. Ahora va en una ventanita al lado del pin,
//! una `Paleta` como la de la barra, que no se activa nunca para que el
//! teclado siga en el pin.
//!
//! El punto del estilo (el boton de plegarlo) va pegado al borde del pin,
//! al lado contrario de su riel, y el panel cuelga debajo
//! (`pindesk_ui::panel_del_pin`, 12-dic-2026).
//!
//! Aqui solo vive donde se pone. Que sale y que hace cada clic es de
//! `panel_dibujo`, igual que en el lienzo, el lector y la hojita.

use pindesk_geom::Rect;
use pindesk_ui::panel_del_pin::{self, JuntoAlPin};
use pindesk_ui::panel_lateral::PanelLateral;

/// Lo que se sale la sombra de la isla por los lados y por abajo.
const SOMBRA: u32 = 14;

/// **Donde van el punto y el panel** junto al pin: el punto pegado a su
/// borde y el panel debajo, sin meterse bajo la `barra` de anotar.
pub fn junto_al_pin(pin: Rect, trabajo: Rect, barra: Rect, escala: u32) -> JuntoAlPin {
    panel_del_pin::colocar(pin, trabajo, barra, escala)
}

/// La ventana que lo muestra: el panel, su punto y su desplegable, si los
/// hay, con sitio para la sombra, pero sin meter la sombra en el pin (la
/// ventana se queda los clics de todo su rect). Un rect del escritorio.
pub fn marco_de(panel: &PanelLateral, escala: u32, pin: Rect, junto: &JuntoAlPin) -> Rect {
    let mut r = panel.marco;
    if let Some(b) = panel.plegar {
        r = r.union(b);
    }
    if let Some(em) = &panel.emergente {
        r = r.union(em.marco);
    }
    panel_del_pin::ventana(r, (SOMBRA * escala / 100) as i32, pin, junto.lado)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_motor2d::escena::Escena;
    use pindesk_motor2d::gesto::{Gesto, Herramienta};

    const TRABAJO: Rect = Rect {
        x: 0,
        y: 0,
        ancho: 1920,
        alto: 1040,
    };
    /// La barra de arriba, en el centro.
    const BARRA: Rect = Rect {
        x: 560,
        y: 16,
        ancho: 800,
        alto: 44,
    };

    fn panel_de(junto: &JuntoAlPin, escala: u32) -> PanelLateral {
        let mut gesto = Gesto::nuevo();
        gesto.herramienta = Herramienta::Lapiz;
        crate::panel_dibujo::con_el_boton_de(crate::panel_dibujo::tipo::PIN, || {
            crate::panel_dibujo::con_el_punto_en(junto.punto, || {
                crate::panel_dibujo::panel_para(&gesto, &Escena::nueva(), junto.area_panel, escala)
            })
        })
        .expect("el lapiz tiene color y grosor")
    }

    #[test]
    fn el_punto_va_pegado_al_pin_y_el_panel_a_su_lado_debajo() {
        let pin = Rect {
            x: 800,
            y: 300,
            ancho: 400,
            alto: 300,
        };
        for escala in [100, 150, 200] {
            let j = junto_al_pin(pin, TRABAJO, BARRA, escala);
            let panel = panel_de(&j, escala);
            let punto = panel.plegar.expect("con su punto");
            assert_eq!(punto, j.punto);
            let d = pin.x - punto.derecha();
            assert!((0..=4).contains(&d), "{escala}: {d}");
            assert_eq!(punto.y, pin.y, "a la altura del borde de arriba");
            assert_eq!(panel.marco.derecha(), pin.x - 8 * escala as i32 / 100);
            assert!(
                panel.marco.y >= punto.abajo(),
                "{escala}: {:?}",
                panel.marco
            );
            // La ventana lo cubre todo y no entra en el pin.
            let v = marco_de(&panel, escala, pin, &j);
            assert!(v.x < panel.marco.x && v.abajo() > panel.marco.abajo());
            assert!(v.interseccion(pin).is_none(), "{escala}: {v:?}");
        }
    }

    #[test]
    fn pegado_a_la_izquierda_el_punto_y_el_panel_pasan_a_la_derecha() {
        let pin = Rect {
            x: 40,
            y: 300,
            ancho: 400,
            alto: 300,
        };
        let j = junto_al_pin(pin, TRABAJO, BARRA, 100);
        let panel = panel_de(&j, 100);
        assert_eq!(panel.marco.x, pin.derecha() + 8, "{:?}", panel.marco);
        assert_eq!(j.punto.x, pin.derecha() + 2);
    }

    #[test]
    fn plegado_el_punto_se_queda_en_el_mismo_sitio() {
        let pin = Rect {
            x: 800,
            y: 300,
            ancho: 400,
            alto: 300,
        };
        let j = junto_al_pin(pin, TRABAJO, BARRA, 150);
        let quitado = PanelLateral::plegado_en(j.punto);
        assert_eq!(quitado.plegar, Some(j.punto));
        let v = marco_de(&quitado, 150, pin, &j);
        assert!(v.interseccion(pin).is_none());
        assert!(v.x <= j.punto.x && v.derecha() >= j.punto.derecha());
    }

    #[test]
    fn con_la_mano_no_hay_panel_que_ensenar() {
        // Caso negativo: la mano no deja rastro y no tiene nada que ajustar.
        let mut gesto = Gesto::nuevo();
        gesto.herramienta = Herramienta::Mano;
        let j = junto_al_pin(
            Rect {
                x: 800,
                y: 300,
                ancho: 400,
                alto: 300,
            },
            TRABAJO,
            BARRA,
            100,
        );
        assert!(
            crate::panel_dibujo::panel_para(&gesto, &Escena::nueva(), j.area_panel, 100).is_none()
        );
    }
}
