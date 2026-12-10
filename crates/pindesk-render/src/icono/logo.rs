//! **El logo de PinDesk** (rediseñado el 9-nov-2026), el de Android 1e21577f
//! (`ui/LogoPinDesk.kt`, `res/drawable/logo_pindesk.xml`): el mismo del icono
//! de la app, para que se vea igual por todas partes. La «P» blanca con su
//! punto sobre una ciudad en obra —edificios, una grua y un puente— y una
//! orbita, en un cuadrado redondeado (radio 26 de 108) con el degradado
//! diagonal turquesa #19D3F5 → azul #2F5BFF → violeta #8A2BFF y un brillo
//! arriba a la izquierda.
//!
//! La ciudad no se lee a 28-30 px, que es como lo pintan la cabecera de la
//! lista de chats y Ajustes → Cuenta: ahi va la variante sencilla, el mismo
//! fondo con solo la «P» y su punto, como el icono de las notificaciones de
//! Android (`ic_notificacion.xml`) y los tamaños pequeños del `.ico`. La
//! ciudad sale desde [`LADO_CIUDAD`] pixeles, para que esos dos sitios
//! lleven la sencilla tambien con la pantalla al 200 %. Los dos vectores estan en `herramientas/logo/`
//! (`pindesk-logo.svg` y `pindesk-logo-pequeno.svg`), de donde salen los
//! iconos de Windows.

use super::{Icono, Pintura, TrazoIcono};
use crate::lienzo::{Pintor, RectF};
use crate::motor::Color;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: 1.0,
    }
}

/// Arriba a la izquierda del degradado.
pub const TURQUESA: Color = rgb(0x19, 0xD3, 0xF5);
/// En medio del degradado; tambien las ventanas de los edificios.
pub const AZUL: Color = rgb(0x2F, 0x5B, 0xFF);
/// Abajo a la derecha.
pub const VIOLETA: Color = rgb(0x8A, 0x2B, 0xFF);
/// El radio de las esquinas, en parte del lado (26 de 108).
pub const RADIO: f32 = 26.0 / 108.0;
/// Lo que ocupa la caja de 100 de la «P» sencilla, en parte del lado.
pub const ESCALA_P: f32 = 0.56;
/// Desde este lado (en pixeles) se pinta la ciudad; por debajo, solo la «P».
/// Como el `.ico`, que la lleva a 64 y 256.
pub const LADO_CIUDAD: f32 = 64.0;

/// Un trazo blanco del logo.
const fn trazo(d: &'static str, grosor: f32, redondo: bool) -> TrazoIcono {
    TrazoIcono {
        d,
        relleno: Pintura::Nada,
        trazo: Pintura::Blanco,
        grosor,
        extremo_redondo: redondo,
        union_redonda: redondo,
        opacidad: 1.0,
        par_impar: false,
        matriz: None,
        mascara: None,
    }
}

/// Un relleno del logo: blanco, o del color con que se pinta (las ventanas).
const fn relleno(d: &'static str, pintura: Pintura) -> TrazoIcono {
    TrazoIcono {
        d,
        relleno: pintura,
        trazo: Pintura::Nada,
        grosor: 0.0,
        extremo_redondo: false,
        union_redonda: false,
        opacidad: 1.0,
        par_impar: false,
        matriz: None,
        mascara: None,
    }
}

// --- El logo entero, en su caja de 108 (las coordenadas del SVG) ---

/// La orbita: la elipse de (54, 63), radios 45 y 10.
const ORBITA: &str = "M9,63 a45,10 0 1,0 90,0 a45,10 0 1,0 -90,0 Z";
/// `rotate(-10 54 63)` como `matrix(a b c d e f)`.
const GIRO_ORBITA: [f32; 6] = {
    // cos y sen de -10 grados.
    let (c, s) = (0.984_807_8_f32, -0.173_648_18_f32);
    [
        c,
        s,
        -s,
        c,
        54.0 - c * 54.0 + s * 63.0,
        63.0 - s * 54.0 - c * 63.0,
    ]
};
/// La «P», con trazo 8 redondo.
const CIUDAD_P: &str = "M44,56 V21 h10 a11.5,11.5 0 0,1 0,23 H44";
/// Su punto: el circulo de (60, 53) y radio 4,4.
const CIUDAD_PUNTO: &str = "M55.6,53 a4.4,4.4 0 1,0 8.8,0 a4.4,4.4 0 1,0 -8.8,0 Z";
/// Los dos edificios.
const EDIFICIOS: &str = "M23,86 V65 h9 V61 h7 v25 z M39,86 V70 h7 v16 z";
/// Sus ventanas, del azul del degradado.
const VENTANAS: &str = "M25,68h2v2.3h-2z M28.5,68h2v2.3h-2z M25,73h2v2.3h-2z M28.5,73h2v2.3h-2z \
     M25,78h2v2.3h-2z M28.5,78h2v2.3h-2z M34.5,64h2v2.3h-2z M34.5,69h2v2.3h-2z \
     M34.5,74h2v2.3h-2z M34.5,79h2v2.3h-2z M41.5,73h2v2.2h-2z M41.5,77.5h2v2.2h-2z";
/// La grua: la torre de celosia, la pluma, los tirantes y el cable.
const GRUA: &str = "M76,86 V60 M79,86 V60 M76,83 L79,79 M76,79 L79,75 M76,75 L79,71 \
     M76,71 L79,67 M76,67 L79,63 M67,60 H90 M77.5,54 L67,60 M77.5,54 L90,60 \
     M77.5,54 V60 M87,60 V69";
/// Lo que cuelga del cable de la grua.
const CARGA: &str = "M85.7,69h2.6v2.3h-2.6z";
/// El arco del puente.
const ARCO: &str = "M21,88 Q54,72 88,88";
/// El tablero del puente.
const TABLERO: &str = "M21,90.5 H88";
/// Las pendolas, del arco al tablero.
const PENDOLAS: &str = "M48,80.6 V90 M54,80 V90 M60,80.4 V90 M66,81.4 V90 M42,81.9 V90 M72,83 V90";

/// Todo lo que va sobre el fondo del logo entero, en su caja de 108. Se
/// pinta con el color [`AZUL`] (el de las ventanas).
pub const CIUDAD: Icono = Icono {
    vista: (0.0, 0.0, 108.0, 108.0),
    trazos: &[
        TrazoIcono {
            opacidad: 0.3,
            matriz: Some(GIRO_ORBITA),
            ..trazo(ORBITA, 1.5, false)
        },
        trazo(CIUDAD_P, 8.0, true),
        relleno(CIUDAD_PUNTO, Pintura::Blanco),
        relleno(EDIFICIOS, Pintura::Blanco),
        relleno(VENTANAS, Pintura::Actual),
        trazo(GRUA, 1.4, true),
        relleno(CARGA, Pintura::Blanco),
        trazo(ARCO, 2.2, true),
        TrazoIcono {
            union_redonda: false,
            ..trazo(TABLERO, 1.6, true)
        },
        trazo(PENDOLAS, 0.9, false),
    ],
};

// --- La variante sencilla, en una caja de 100 ---

/// El palo, la barra y la panza de la «P», con trazo 13 redondo.
const TRAZO_P: &str = "M30,88 V14 h26 a22,22 0 0,1 0,44 H30";
/// El punto: el circulo de (70, 80) y radio 9, como dos arcos.
const PUNTO: &str = "M61,80 a9,9 0 1,0 18,0 a9,9 0 1,0 -18,0 Z";

/// La «P» y su punto, en blanco, en su caja de 100.
pub const P: Icono = Icono {
    vista: (0.0, 0.0, 100.0, 100.0),
    trazos: &[trazo(TRAZO_P, 13.0, true), relleno(PUNTO, Pintura::Blanco)],
};

/// El cuadrado del logo dentro de `caja`: el mayor que cabe, centrado.
pub fn cuadrado(caja: RectF) -> RectF {
    let lado = caja.ancho.min(caja.alto).max(0.0);
    RectF {
        x: caja.x + (caja.ancho - lado) / 2.0,
        y: caja.y + (caja.alto - lado) / 2.0,
        ancho: lado,
        alto: lado,
    }
}

/// Donde va la «P» sencilla (su caja de 100) dentro del cuadrado del logo.
pub fn caja_de_la_p(logo: RectF) -> RectF {
    let lado = logo.ancho * ESCALA_P;
    RectF {
        x: logo.x + (logo.ancho - lado) / 2.0,
        y: logo.y + (logo.alto - lado) / 2.0,
        ancho: lado,
        alto: lado,
    }
}

/// Si a este lado (en pixeles) se pinta la ciudad o solo la «P».
pub fn con_ciudad(lado: f32) -> bool {
    lado >= LADO_CIUDAD
}

impl Pintor<'_> {
    /// **Pinta el logo de PinDesk** encajado en `caja` (cuadrado y centrado):
    /// el entero desde [`LADO_CIUDAD`], y por debajo solo la «P» y su punto.
    pub fn logo_pindesk(&self, caja: RectF) {
        let l = cuadrado(caja);
        if l.ancho < 1.0 {
            return;
        }
        let radio = l.ancho * RADIO;
        if self.empujar_recorte_redondeado(l, radio) {
            self.rect_degradado_paradas(
                l,
                (l.x, l.y),
                (l.x + l.ancho, l.y + l.alto),
                &[(0.0, TURQUESA), (0.5, AZUL), (1.0, VIOLETA)],
            );
            // El brillo: blanco al 30 % en (30 %, 18 %) que se apaga al 75 %
            // del lado.
            self.circulo_degradado(
                (l.x + 0.3 * l.ancho, l.y + 0.18 * l.alto),
                0.75 * l.ancho,
                Color {
                    a: 0.3,
                    ..Color::BLANCO
                },
                Color {
                    a: 0.0,
                    ..Color::BLANCO
                },
            );
            self.soltar_recorte_redondeado();
        } else {
            self.rellenar_redondeado(l, radio, AZUL);
        }
        if con_ciudad(l.ancho) {
            self.icono(&CIUDAD, l, AZUL);
        } else {
            self.icono(&P, caja_de_la_p(l), Color::BLANCO);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::trayecto_svg::{Tramo, analizar};

    #[test]
    fn la_p_y_el_punto_se_leen_como_en_el_svg() {
        let p = analizar(TRAZO_P).expect("la P se lee");
        assert_eq!(p.first(), Some(&Tramo::Mover((30.0, 88.0))));
        assert_eq!(p[1], Tramo::Linea((30.0, 14.0)));
        assert_eq!(p[2], Tramo::Linea((56.0, 14.0)));
        // La panza baja hasta (56, 58) y vuelve al palo.
        assert!(p.iter().any(|t| matches!(t, Tramo::Cubica { fin, .. }
            if (fin.0 - 56.0).abs() < 1e-3 && (fin.1 - 58.0).abs() < 1e-3)));
        assert_eq!(p.last(), Some(&Tramo::Linea((30.0, 58.0))));
        let punto = analizar(PUNTO).expect("el punto se lee");
        assert!(punto.iter().any(|t| matches!(t, Tramo::Cubica { fin, .. }
            if (fin.0 - 79.0).abs() < 1e-3 && (fin.1 - 80.0).abs() < 1e-3)));
    }

    #[test]
    fn la_ciudad_entera_se_lee() {
        for t in CIUDAD.trazos {
            let tramos = analizar(t.d).unwrap_or_else(|_| panic!("no se lee {}", t.d));
            assert!(!tramos.is_empty(), "{}", t.d);
        }
        let p = analizar(CIUDAD_P).expect("la P se lee");
        assert_eq!(p.first(), Some(&Tramo::Mover((44.0, 56.0))));
        assert_eq!(p.last(), Some(&Tramo::Linea((44.0, 44.0))));
        // Dos edificios y doce ventanas.
        let mover = |d| {
            analizar(d)
                .expect("se lee")
                .iter()
                .filter(|t| matches!(t, Tramo::Mover(_)))
                .count()
        };
        assert_eq!(mover(EDIFICIOS), 2);
        assert_eq!(mover(VENTANAS), 12);
    }

    #[test]
    fn la_orbita_gira_diez_grados_sobre_su_centro() {
        let [a, b, c, d, e, f] = GIRO_ORBITA;
        let aplicar = |x: f32, y: f32| (a * x + c * y + e, b * x + d * y + f);
        // El centro no se mueve.
        let (x, y) = aplicar(54.0, 63.0);
        assert!((x - 54.0).abs() < 1e-3 && (y - 63.0).abs() < 1e-3);
        // El extremo derecho sube (en pantalla, y hacia abajo): -10 grados.
        let (x, y) = aplicar(99.0, 63.0);
        assert!((x - (54.0 + 45.0 * 0.984_807_8)).abs() < 1e-3);
        assert!((y - (63.0 - 45.0 * 0.173_648_18)).abs() < 1e-3);
    }

    #[test]
    fn el_logo_se_centra_y_la_p_ocupa_el_56_por_ciento() {
        let l = cuadrado(RectF {
            x: 10.0,
            y: 0.0,
            ancho: 50.0,
            alto: 30.0,
        });
        assert_eq!((l.x, l.y, l.ancho, l.alto), (20.0, 0.0, 30.0, 30.0));
        let p = caja_de_la_p(RectF {
            x: 0.0,
            y: 0.0,
            ancho: 100.0,
            alto: 100.0,
        });
        assert!((p.x - 22.0).abs() < 1e-4 && (p.ancho - 56.0).abs() < 1e-4);
    }

    #[test]
    fn la_cabecera_y_la_cuenta_llevan_la_variante_sencilla() {
        // La lista de chats (30) y Ajustes → Cuenta (28), aun al 200 %.
        assert!(!con_ciudad(30.0 * 2.0));
        assert!(!con_ciudad(28.0 * 2.0));
        assert!(con_ciudad(64.0) && con_ciudad(256.0));
    }
}
