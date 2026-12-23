//! **La pestana de la bandeja en el borde de la pantalla** (Windows
//! 0.25.26, `bandeja_temporal/pestana.rs`).
//!
//! La pastilla con «‹» y el icono de la bandeja, en una ventana propia
//! pegada al borde derecho del monitor principal:
//!
//! - siempre encima, sin marco, sin robar el foco y (en X11) sin boton en
//!   la barra de tareas: es una ventana de utilidad;
//! - **semitransparente en reposo** y opaca con el raton encima (la
//!   opacidad del compositor, `_NET_WM_WINDOW_OPACITY`; sin compositor se
//!   ve opaca);
//! - se **arrastra arriba y abajo** por el borde y la altura se recuerda
//!   (`<datos>/bandeja/pestana.txt`, el mismo fichero que en Windows);
//! - **un clic** abre o cierra la ventana de la bandeja; **el clic
//!   derecho** la abre;
//! - **el numero** de elementos de la bandeja, en su insignia;
//! - **soltar encima** guarda en la bandeja.
//!
//! Solo en X11: en Wayland una ventana no puede elegir donde se pone (haria
//! falta la capa del compositor), asi que alli no sale. Se apaga con
//! `[capturas] pestana_bandeja = false`, como en Windows. Lo puro (medidas,
//! sitio) es `pindesk_ui::pestana_de_la_bandeja`, el mismo de Windows.

use std::path::{Path, PathBuf};

use pindesk_bandeja::Origen;
use pindesk_render::icono::material as mi;
use pindesk_render::{Color, Pintor, RectF};
use pindesk_ui::lista_de_marcos::Caja;
use pindesk_ui::pestana_de_la_bandeja::{self as pt, Modo};

use crate::bandeja_temporal::{carpeta, con_almacen, meter};
use crate::orden::Orden;
use crate::ui::{Contexto, Pantalla, Respuesta, caja, rgb, rgba};

/// Lo que se mueve el raton con el boton pulsado para que el clic pase a
/// ser arrastrarla.
const UMBRAL: f32 = 4.0;
/// La opacidad en reposo (la mitad, como en Windows).
pub const OPACIDAD_EN_REPOSO: f32 = 0.5;

/// El fichero donde se recuerda la altura.
fn fichero(raiz: &Path) -> PathBuf {
    carpeta(raiz).join("pestana.txt")
}

/// La altura recordada (0 arriba, 1 abajo); de fabrica, en medio.
pub fn fraccion_guardada(raiz: &Path) -> f32 {
    std::fs::read_to_string(fichero(raiz))
        .ok()
        .and_then(|t| pt::leer_fraccion(&t))
        .unwrap_or(0.5)
}

/// Recuerda la altura.
pub fn guardar_fraccion(raiz: &Path, f: f32) {
    let _ = std::fs::create_dir_all(carpeta(raiz));
    let _ = std::fs::write(fichero(raiz), format!("{f:.4}\n"));
}

/// Si los ajustes la quieren (`[capturas] pestana_bandeja`, de fabrica
/// encendida).
pub fn encendida(raiz: &Path) -> bool {
    std::fs::read_to_string(pindesk_sistema::nombre::ajustes_en(raiz))
        .ok()
        .and_then(|t| t.parse::<toml::Table>().ok())
        .and_then(|t| t.get("capturas")?.get("pestana_bandeja")?.as_bool())
        .unwrap_or(true)
}

/// Lo que mide su ventana, en pixeles logicos.
pub fn medida() -> (f32, f32) {
    pt::medida(Modo::Reposo)
}

/// **Donde va** en el monitor `(x, y, ancho, alto)` (fisicos) con la
/// escala `e`: pegada al borde derecho, a la `fraccion` de su alto.
pub fn sitio(monitor: (i32, i32, i32, i32), e: f64, fraccion: f32) -> (i32, i32, u32, u32) {
    let (w, h) = medida();
    let area = Caja {
        x: monitor.0 as f32,
        y: monitor.1 as f32,
        ancho: monitor.2 as f32,
        alto: monitor.3 as f32,
    };
    let c = pt::colocar(area, fraccion, (w * e as f32, h * e as f32));
    (
        c.x.round() as i32,
        c.y.round() as i32,
        c.ancho.round() as u32,
        c.alto.round() as u32,
    )
}

/// La fraccion de una ventana puesta en `y` (fisicos) de `alto`.
pub fn fraccion_de(monitor: (i32, i32, i32, i32), y: i32, alto: u32) -> f32 {
    let area = Caja {
        x: monitor.0 as f32,
        y: monitor.1 as f32,
        ancho: monitor.2 as f32,
        alto: monitor.3 as f32,
    };
    pt::fraccion(area, y as f32 + alto as f32 / 2.0)
}

/// La pestana: lo que se ve y por donde va el raton.
pub struct Pestana {
    raiz: PathBuf,
    oscuro: bool,
    cuantos: usize,
    encima: bool,
    /// Donde se pulso (para distinguir el clic del arrastre).
    pulsado: Option<(f32, f32)>,
    arrastrando: bool,
}

impl Pestana {
    pub fn nueva(raiz: PathBuf, oscuro: bool) -> Pestana {
        let mut p = Pestana {
            raiz,
            oscuro,
            cuantos: 0,
            encima: false,
            pulsado: None,
            arrastrando: false,
        };
        p.refrescar();
        p
    }

    fn colores(&self) -> (Color, Color, Color, Color) {
        // (fondo, borde, icono, icono suave)
        if self.oscuro {
            (
                rgb(0x2c2c2e),
                rgba(0xffffff, 0.12),
                rgb(0xf2f2f7),
                rgb(0x98989f),
            )
        } else {
            (
                rgb(0xffffff),
                rgba(0x000000, 0.14),
                rgb(0x222222),
                rgb(0x777777),
            )
        }
    }
}

impl Pantalla for Pestana {
    fn fondo(&self) -> u32 {
        if self.oscuro { 0x2c2c2e } else { 0xffffff }
    }

    fn pintar(&mut self, p: &Pintor, _cx: &mut Contexto, ancho: f32, alto: f32) {
        let (fondo, borde, icono, suave) = self.colores();
        let todo = caja(0.0, 0.0, ancho, alto);
        p.rellenar(todo, fondo);
        p.trazar(caja(0.5, 0.5, ancho - 1.0, alto - 1.0), 1.0, borde);
        if crate::bandeja_temporal::agrupando() {
            // «Agrupar» armado: el borde azul, como en Windows.
            p.trazar(caja(1.0, 1.0, ancho - 2.0, alto - 2.0), 2.0, rgb(0x3d9be0));
        }
        if self.encima {
            p.rellenar(
                todo,
                rgba(if self.oscuro { 0xffffff } else { 0x000000 }, 0.06),
            );
        }
        let lado = 18.0;
        let x = (ancho - lado) / 2.0;
        p.icono(&mi::CHEVRON_LEFT, caja(x, 8.0, lado, lado), icono);
        p.icono(&mi::INBOX, caja(x, 36.0, lado, lado), suave);
        if self.cuantos > 0 {
            // La insignia con el numero, abajo.
            let t = if self.cuantos > 99 {
                "99+".to_string()
            } else {
                self.cuantos.to_string()
            };
            let tam = 10.0;
            let (tw, _) = p.medir_texto(&t, tam);
            let w = (tw + 8.0).max(16.0);
            let r = RectF {
                x: (ancho - w) / 2.0,
                y: alto - 22.0,
                ancho: w,
                alto: 16.0,
            };
            p.rellenar_redondeado(r, 8.0, rgb(0x3d9be0));
            p.texto(&t, r.x + (w - tw) / 2.0, r.y + 2.0, tam, rgb(0xffffff));
        }
    }

    fn raton(&mut self, x: f32, y: f32) -> Respuesta {
        if let Some((px, py)) = self.pulsado
            && !self.arrastrando
            && ((x - px).abs() > UMBRAL || (y - py).abs() > UMBRAL)
        {
            // Se arrastra: la mueve el escritorio y la app la deja pegada
            // al borde.
            self.arrastrando = true;
            self.pulsado = None;
            return Respuesta::ArrastrarVentana;
        }
        if !self.encima {
            self.encima = true;
            return Respuesta::Repintar;
        }
        Respuesta::Nada
    }

    fn fuera(&mut self) -> Respuesta {
        self.encima = false;
        Respuesta::Repintar
    }

    fn pulsar(&mut self, x: f32, y: f32, derecho: bool) -> Respuesta {
        if derecho {
            // El menu: abrir, «Agrupar capturas» y «Limpiar» (Windows).
            return Respuesta::Hacer(Orden::MenuPestana);
        }
        self.pulsado = Some((x, y));
        self.arrastrando = false;
        Respuesta::Nada
    }

    fn soltar(&mut self, _x: f32, _y: f32) -> Respuesta {
        let clic = self.pulsado.take().is_some() && !self.arrastrando;
        self.arrastrando = false;
        if clic {
            Respuesta::Hacer(Orden::AlternarBandejaTemporal)
        } else {
            Respuesta::Nada
        }
    }

    fn soltado(&mut self, ruta: PathBuf) -> Respuesta {
        match meter(&self.raiz, &ruta, Origen::Soltado) {
            Ok(_) => {
                self.refrescar();
                Respuesta::RefrescarTodo
            }
            Err(e) => Respuesta::Avisar("No se pudo guardar en la bandeja".into(), e.to_string()),
        }
    }

    fn opacidad(&self) -> Option<f32> {
        Some(if self.encima { 1.0 } else { OPACIDAD_EN_REPOSO })
    }

    fn refrescar(&mut self) {
        self.cuantos = con_almacen(&self.raiz, |a| a.historial.elementos.len());
    }

    fn nombre(&self) -> &'static str {
        "pestana"
    }
}

// ---- El menu del clic derecho ---------------------------------------------

/// Lo que hay en el menu de la pestana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Opcion {
    Abrir,
    Agrupar,
    Limpiar,
}

const OPCIONES: [Opcion; 3] = [Opcion::Abrir, Opcion::Agrupar, Opcion::Limpiar];
/// El alto de una fila del menu (logicos).
pub const FILA_MENU: f32 = 36.0;
/// El ancho del menu (logicos).
pub const ANCHO_MENU: f32 = 230.0;

/// **El menu de la pestana** (el de Windows): una ventanita junto a ella que
/// se cierra al elegir o al perder el foco. «Limpiar» pide un segundo clic.
pub struct MenuPestana {
    oscuro: bool,
    encima: Option<Opcion>,
    confirmando: bool,
    zonas: crate::ui::Zonas<Opcion>,
}

impl MenuPestana {
    pub fn nuevo(oscuro: bool) -> MenuPestana {
        MenuPestana {
            oscuro,
            encima: None,
            confirmando: false,
            zonas: crate::ui::Zonas::default(),
        }
    }

    /// El alto del menu (logicos).
    pub fn alto() -> f32 {
        OPCIONES.len() as f32 * FILA_MENU + 8.0
    }

    fn rotulo(&self, o: Opcion) -> &'static str {
        match o {
            Opcion::Abrir => "Abrir la bandeja",
            Opcion::Agrupar if crate::bandeja_temporal::agrupando() => "Dejar de agrupar",
            Opcion::Agrupar => "Agrupar capturas",
            Opcion::Limpiar if self.confirmando => "Pulsa otra vez para vaciarla",
            Opcion::Limpiar => "Limpiar",
        }
    }
}

impl Pantalla for MenuPestana {
    fn fondo(&self) -> u32 {
        if self.oscuro { 0x2c2c2e } else { 0xffffff }
    }

    fn pintar(&mut self, p: &Pintor, _cx: &mut Contexto, ancho: f32, alto: f32) {
        self.zonas.limpiar();
        let (texto, borde, sobre) = if self.oscuro {
            (rgb(0xf2f2f7), rgba(0xffffff, 0.14), rgba(0xffffff, 0.08))
        } else {
            (rgb(0x222222), rgba(0x000000, 0.16), rgba(0x000000, 0.06))
        };
        p.trazar(caja(0.5, 0.5, ancho - 1.0, alto - 1.0), 1.0, borde);
        for (k, o) in OPCIONES.into_iter().enumerate() {
            let r = caja(4.0, 4.0 + k as f32 * FILA_MENU, ancho - 8.0, FILA_MENU);
            if self.encima == Some(o) {
                p.rellenar_redondeado(r, 6.0, sobre);
            }
            let icono = match o {
                Opcion::Abrir => &mi::INBOX,
                Opcion::Agrupar => &mi::CHECK_BOX_OUTLINE_BLANK,
                Opcion::Limpiar => &mi::DELETE,
            };
            let icono = if o == Opcion::Agrupar && crate::bandeja_temporal::agrupando() {
                &mi::CHECK_BOX
            } else {
                icono
            };
            let tinta = if o == Opcion::Limpiar && self.confirmando {
                rgb(0xe5484d)
            } else {
                texto
            };
            p.icono(icono, caja(r.x + 8.0, r.y + 8.0, 20.0, 20.0), tinta);
            p.texto(self.rotulo(o), r.x + 38.0, r.y + 9.0, 13.5, tinta);
            self.zonas.poner(r, o);
        }
    }

    fn raton(&mut self, x: f32, y: f32) -> Respuesta {
        let e = self.zonas.en(x, y);
        if e != self.encima {
            self.encima = e;
            return Respuesta::Repintar;
        }
        Respuesta::Nada
    }

    fn fuera(&mut self) -> Respuesta {
        self.encima = None;
        Respuesta::Repintar
    }

    fn pulsar(&mut self, x: f32, y: f32, _derecho: bool) -> Respuesta {
        match self.zonas.en(x, y) {
            Some(Opcion::Abrir) => Respuesta::HacerYCerrar(Orden::BandejaTemporal),
            Some(Opcion::Agrupar) => Respuesta::HacerYCerrar(Orden::AgruparCapturas),
            Some(Opcion::Limpiar) if self.confirmando => {
                Respuesta::HacerYCerrar(Orden::LimpiarBandeja)
            }
            Some(Opcion::Limpiar) => {
                self.confirmando = true;
                Respuesta::Repintar
            }
            None => Respuesta::Nada,
        }
    }

    fn tecla(&mut self, t: crate::ui::Tecla, _ctrl: bool) -> Respuesta {
        if t == crate::ui::Tecla::Esc {
            Respuesta::Cerrar
        } else {
            Respuesta::Nada
        }
    }

    fn efimera(&self) -> bool {
        true
    }

    fn nombre(&self) -> &'static str {
        "menu-pestana"
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn va_pegada_al_borde_derecho_y_recuerda_su_altura() {
        let m = (0, 0, 1920, 1080);
        let (x, y, w, h) = sitio(m, 1.0, 0.5);
        assert_eq!(x + w as i32, 1920, "pegada al borde derecho");
        assert!((y + h as i32 / 2 - 540).abs() <= 1, "en medio");
        let arriba = sitio(m, 1.0, 0.0);
        assert_eq!(arriba.1, 0, "sin salirse por arriba");
        let f = fraccion_de(m, y, h);
        assert!((f - 0.5).abs() < 0.01);
        // Guardada y leida.
        let raiz = std::env::temp_dir().join(format!("pindesk-pestana-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        assert_eq!(fraccion_guardada(&raiz), 0.5, "de fabrica, en medio");
        guardar_fraccion(&raiz, 0.25);
        assert!((fraccion_guardada(&raiz) - 0.25).abs() < 1e-3);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn clic_alterna_y_arrastrar_no() {
        let raiz = std::env::temp_dir().join(format!("pindesk-pestana2-{}", std::process::id()));
        let mut p = Pestana::nueva(raiz.clone(), false);
        p.pulsar(10.0, 10.0, false);
        assert!(matches!(
            p.soltar(10.0, 10.0),
            Respuesta::Hacer(Orden::AlternarBandejaTemporal)
        ));
        p.pulsar(10.0, 10.0, false);
        assert!(matches!(p.raton(10.0, 30.0), Respuesta::ArrastrarVentana));
        assert!(matches!(p.soltar(10.0, 30.0), Respuesta::Nada));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn limpiar_pide_un_segundo_clic() {
        let mut m = MenuPestana::nuevo(false);
        let r = caja(4.0, 4.0 + 2.0 * FILA_MENU, 200.0, FILA_MENU);
        m.zonas.poner(r, Opcion::Limpiar);
        assert_eq!(m.pulsar(20.0, r.y + 5.0, false), Respuesta::Repintar);
        assert_eq!(
            m.pulsar(20.0, r.y + 5.0, false),
            Respuesta::HacerYCerrar(Orden::LimpiarBandeja)
        );
    }
}
