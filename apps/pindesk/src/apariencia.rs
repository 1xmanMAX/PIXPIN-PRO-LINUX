//! **El aspecto de toda la app, en un sitio** (22-nov-2026, el dueño: «se
//! te olvido traer lo de Apariencia: cambiar el aspecto de la app con la
//! paleta de colores que tiene Android»).
//!
//! Lo que decide de que color se pinta cada ventana vive repartido en
//! estaticos que cada hilo lee al pintar: el dia o la noche
//! (`pindesk_sistema::entorno::fijar_aspecto`, que es lo que contesta
//! `tema_claro` a todas), Cosmos (`tema_cosmos`), el estilo Aurora y el color
//! del tema (`pindesk_ui::aurora`). [`aplicar`] los pone todos a la vez desde
//! unos `Ajustes`, sube la version del aspecto (`aurora::version`) y
//! despierta a quien tiene que repintarse. Lo llaman el arranque (antes del
//! primer pintado), Ajustes **en cuanto se toca algo** (no al cerrar: se ve
//! al momento, como en el movil) y el hilo principal al recoger los ajustes
//! guardados.

use pindesk_sistema::entorno::Aspecto;
use pindesk_store::{Ajustes, ColorTema, EstiloColor, ModoNoche};

/// Lo de los ajustes que cambia el aspecto, para saber si hay que volver a
/// aplicarlo (Ajustes lo compara en cada vuelta).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Huella {
    modo_noche: ModoNoche,
    tema_cosmos: bool,
    estilo_color: EstiloColor,
    color_tema: ColorTema,
    color_tema_ultimo: Option<ColorTema>,
}

impl Huella {
    pub fn de(a: &Ajustes) -> Huella {
        Huella {
            modo_noche: a.modo_noche,
            tema_cosmos: a.tema_cosmos,
            estilo_color: a.estilo_color,
            color_tema: a.color_tema,
            color_tema_ultimo: a.color_tema_ultimo,
        }
    }
}

/// El «Aspecto» guardado, en lo que entiende `entorno`.
pub fn aspecto_de(m: ModoNoche) -> Aspecto {
    match m {
        ModoNoche::Sistema => Aspecto::Sistema,
        ModoNoche::Claro => Aspecto::Claro,
        ModoNoche::Oscuro => Aspecto::Oscuro,
        ModoNoche::Automatico => Aspecto::PorLaHora,
    }
}

/// **Pone el aspecto de `config` para toda la app** y avisa a las ventanas
/// abiertas. Con Cosmos manda Cosmos, como en el movil (es su propio juego de
/// colores): Ajustes ya apaga uno al poner el otro, esto es por un
/// `pindesk.toml` tocado a mano.
pub fn aplicar(config: &Ajustes) {
    pindesk_sistema::entorno::fijar_aspecto(aspecto_de(config.modo_noche));
    crate::tema_cosmos::fijar(config.tema_cosmos);
    pindesk_ui::aurora::fijar(config.estilo_color == EstiloColor::Aurora && !config.tema_cosmos);
    // El color del tema (Android 0.242) manda sobre el estilo; con Cosmos,
    // Cosmos. El negro puro, solo de noche.
    let semilla = config
        .color_tema
        .semilla_con(
            config.color_tema_ultimo,
            pindesk_shell::entorno::color_de_acento(),
        )
        .filter(|_| !config.tema_cosmos);
    pindesk_ui::aurora::fijar_color(semilla, config.color_tema == ColorTema::Negro);
    // El dia o la noche y Cosmos no son de `aurora`: que suba la version
    // igual y que el dia o la noche se vuelva a mirar ya.
    pindesk_ui::aurora::avisar_cambio();
    // Las ventanas que duermen hasta que algo las despierta: el chat y los
    // visores (que miran sus colores al pintar).
    crate::ventana_chat::repintar_por_el_aspecto();
    // Y las de las funciones (Tareas, Timeline, la galeria…), que pintan con
    // los mismos colores (`v2::tema`).
    crate::v2::tema::despertar_todas();
    crate::timbre::tocar();
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_aspecto_guardado_es_el_suyo_y_la_huella_ve_cada_cambio() {
        assert_eq!(aspecto_de(ModoNoche::Sistema), Aspecto::Sistema);
        assert_eq!(aspecto_de(ModoNoche::Claro), Aspecto::Claro);
        assert_eq!(aspecto_de(ModoNoche::Oscuro), Aspecto::Oscuro);
        assert_eq!(aspecto_de(ModoNoche::Automatico), Aspecto::PorLaHora);
        let a = Ajustes::default();
        let mut b = a.clone();
        assert_eq!(Huella::de(&a), Huella::de(&b));
        b.modo_noche = ModoNoche::Oscuro;
        assert_ne!(Huella::de(&a), Huella::de(&b));
        let mut c = a.clone();
        c.color_tema = ColorTema::Rosa;
        assert_ne!(Huella::de(&a), Huella::de(&c));
        // Caso negativo: lo que no es del aspecto no cuenta.
        let mut d = a.clone();
        d.limite_scroll_px += 1;
        assert_eq!(Huella::de(&a), Huella::de(&d));
    }
}
