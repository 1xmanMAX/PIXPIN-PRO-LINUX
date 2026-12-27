//! **La barra inferior de la lista de chats**, como en Windows 0.25.21
//! (`ventana_chat/barra_inferior.rs`, Android 0.284): una pastilla
//! flotante al pie de la columna, sin fondo detras (la lista pasa por
//! debajo, con una sombra suave), con el «+» de chat nuevo encima a la
//! derecha. Las medidas son las de `pindesk_ui::barra_inferior`.
//!
//! En Windows lleva Chats, dos huecos (Asistente y Tareas), Sincronizar y
//! Ajustes, con los iconos de `barra_inferior::icono`. En Linux, los mismos
//! iconos y el mismo orden con lo que aqui funciona: Chats, Capturas,
//! Tareas, Sincronizar y Ajustes. La bandeja temporal esta en el menu del
//! «⋮», en el icono de la bandeja y en su pestana.

use pindesk_render::icono::{Icono, material};
use pindesk_render::{Color, Pintor};

use super::{Principal, Z, mezclar};
use crate::orden::Orden;
use crate::ui::{self, caja};

/// El aire a cada lado de la barra.
const MARGEN: f32 = 12.0;
const ANCHO_MAXIMO: f32 = 520.0;
const RELLENO: f32 = 4.0;
const CELDA_MIN_CON_ETIQUETA: f32 = 50.0;
const CELDA_MAXIMA: f32 = 88.0;
const ALTO: f32 = 60.0;
const ALTO_SIN_ETIQUETAS: f32 = 52.0;
const AIRE_ABAJO: f32 = 8.0;
const AIRE_ARRIBA: f32 = 6.0;
/// Lo que la ultima fila puede subir por encima de la barra.
pub(super) const RESERVA: f32 = ALTO + AIRE_ABAJO + AIRE_ARRIBA;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Celda {
    Chats,
    Galeria,
    Tareas,
    Sincronizar,
    Ajustes,
}

impl Celda {
    pub(super) const TODAS: [Celda; 5] = [
        Celda::Chats,
        Celda::Galeria,
        Celda::Tareas,
        Celda::Sincronizar,
        Celda::Ajustes,
    ];

    fn icono(self) -> &'static Icono {
        match self {
            Celda::Chats => &material::FORUM,
            Celda::Galeria => &material::PHOTO_LIBRARY,
            Celda::Tareas => &material::CHECKLIST,
            Celda::Sincronizar => &ui::iconos::SINCRONIZAR,
            Celda::Ajustes => &material::SETTINGS,
        }
    }

    fn etiqueta(self) -> &'static str {
        match self {
            Celda::Chats => "Chats",
            Celda::Galeria => "Capturas",
            Celda::Tareas => "Tareas",
            Celda::Sincronizar => "Sincronizar",
            Celda::Ajustes => "Ajustes",
        }
    }

    /// La orden de la app que abre (Chats no: es esta misma lista).
    pub(super) fn orden(self) -> Option<Orden> {
        match self {
            Celda::Chats => None,
            Celda::Galeria => Some(Orden::AbrirGaleria),
            Celda::Tareas => Some(Orden::Funcion(pindesk_ui::funciones::Funcion::Tareas)),
            Celda::Sincronizar => Some(Orden::AbrirSincronizar),
            Celda::Ajustes => Some(Orden::AbrirAjustes),
        }
    }
}

/// El reparto de Android: celdas iguales hasta `CELDA_MAXIMA`, sin
/// etiqueta por debajo de `CELDA_MIN_CON_ETIQUETA`. Da el ancho de la
/// barra, el de cada celda y si llevan etiqueta.
pub(super) fn reparto(ancho: f32, celdas: usize) -> (f32, f32, bool) {
    let barra = (ancho - 2.0 * MARGEN).clamp(0.0, ANCHO_MAXIMO);
    let util = (barra - 2.0 * RELLENO).max(0.0);
    let celda = (util / celdas.max(1) as f32).floor().min(CELDA_MAXIMA);
    (
        2.0 * RELLENO + celda * celdas as f32,
        celda,
        celda >= CELDA_MIN_CON_ETIQUETA,
    )
}

impl Principal {
    /// Pinta la barra al pie de la columna de `lista` de ancho y devuelve
    /// donde queda su borde de arriba (el «+» va encima).
    pub(super) fn pintar_barra(&mut self, p: &Pintor, lista: f32, alto: f32) -> f32 {
        let c = self.c;
        let (ancho_b, celda, con_etiqueta) = reparto(lista, Celda::TODAS.len());
        let h = if con_etiqueta {
            ALTO
        } else {
            ALTO_SIN_ETIQUETAS
        };
        let pastilla = caja((lista - ancho_b) / 2.0, alto - AIRE_ABAJO - h, ancho_b, h);
        let radio = h / 2.0;
        for (i, alfa) in [0.10_f32, 0.06, 0.03].iter().enumerate() {
            let d = (i as f32 + 1.0) * 2.0;
            p.rellenar_redondeado(
                caja(
                    pastilla.x - d,
                    pastilla.y - d + 2.0,
                    pastilla.ancho + 2.0 * d,
                    pastilla.alto + 2.0 * d,
                ),
                radio + d,
                Color {
                    a: *alfa,
                    ..Color::NEGRO
                },
            );
        }
        p.rellenar_redondeado(pastilla, radio, c.buscador);
        p.trazar_redondeado(pastilla, radio, 1.0, c.separador);
        for (k, celda_de) in Celda::TODAS.iter().enumerate() {
            let r = caja(
                pastilla.x + RELLENO + k as f32 * celda,
                pastilla.y + RELLENO,
                celda,
                h - 2.0 * RELLENO,
            );
            let puesta = *celda_de == Celda::Chats && self.marco.parte == super::Parte::Chat;
            let radio_c = r.alto.min(r.ancho) / 2.0;
            if puesta {
                p.rellenar_redondeado(
                    r,
                    radio_c,
                    Color {
                        a: 0.16,
                        ..c.enviar
                    },
                );
            } else if self.encima == Some(Z::Barra(*celda_de)) {
                p.rellenar_redondeado(r, radio_c, Color { a: 0.08, ..c.texto });
            }
            let tinta = if puesta {
                c.enviar
            } else {
                mezclar(c.texto, c.buscador, 0.18)
            };
            let lado = 22.0;
            let (alto_t, etiqueta) = if con_etiqueta {
                (13.0, celda_de.etiqueta())
            } else {
                (0.0, "")
            };
            let y0 = r.y + (r.alto - lado - if con_etiqueta { 2.0 + alto_t } else { 0.0 }) / 2.0;
            ui::icono_en(
                p,
                celda_de.icono(),
                caja(r.x + (r.ancho - lado) / 2.0, y0, lado, lado),
                lado,
                tinta,
            );
            if *celda_de == Celda::Sincronizar
                && let Some(color) = crate::sincro::ventana::punto()
            {
                p.circulo((r.x + r.ancho / 2.0 + 11.0, y0 + 3.0), 4.0, color);
            }
            if con_etiqueta {
                ui::centrado(
                    p,
                    etiqueta,
                    caja(r.x, y0 + lado + 2.0, r.ancho, alto_t),
                    11.0,
                    tinta,
                );
            }
            self.zonas.poner(r, Z::Barra(*celda_de));
        }
        pastilla.y
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_reparto_de_android() {
        // Lista ancha: las celdas paran en 88 y la barra se centra.
        assert_eq!(reparto(392.0, 4), (360.0, 88.0, true));
        // Las cinco de Windows caben con su etiqueta en la lista de siempre.
        assert!(reparto(392.0, 5).2);
        // Estrecha: solo iconos.
        let (_, celda, etiqueta) = reparto(200.0, 4);
        assert!(celda < CELDA_MIN_CON_ETIQUETA && !etiqueta);
    }
}
