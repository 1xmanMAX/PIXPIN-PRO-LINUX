//! **La pastilla de arriba de lo abierto de paso** (22-nov-2026, el
//! usuario: «PinDesk, como en Android, muestra arriba una opcion como
//! "Guardar en el chat" o "Abrir con otra aplicación"»).
//!
//! Es la `BarraDePaso` de Android (`ui/BarraDePaso.kt`): en un visor abierto
//! de paso —un archivo de fuera, que no es de ningun chat: desde Flow
//! Launcher (`desde_flow`), con «Abrir con PinDesk», con la vista rapida—,
//! una pastilla oscura y redonda arriba, centrada, **con texto y no solo
//! icono**, porque es lo que se busca al abrir algo de fuera:
//!
//! - (Sin «Abrir con otra aplicación» desde el 12-dic-2026: el dueño lo
//!   quiere en todos los visores y en un solo sitio, el boton «Abrir con…»
//!   de la barra del visor, `lector_pin`.)
//! - **«Guardar en el chat»**: el mismo «Guardar» de la barra del lector
//!   (`guardar_de_paso`, con el menu «Mensajes guardados» / los chats). Ya
//!   guardado dice **«Guardado ✓»**; pulsado entonces, solo guarda una copia
//!   tal cual (el menu de «Guardar» la ofrece al final, Android 0.255).
//! - **×**, que la quita (este visor ya no la vuelve a sacar).
//!
//! La pinta su propia ventana, duena la del lector (va por encima de ella y
//! se minimiza con ella), como la barra de `lector_pin`; quien la lleva es
//! [`crate::lector_pin::PinLector`], que le reparte los eventos. Lo que no
//! depende de Windows (las piezas, el sitio) es puro y tiene sus pruebas.

use std::path::{Path, PathBuf};

use pindesk_geom::{Punto, Rect};
use pindesk_render::icono::material;
use pindesk_render::{Color, MotorRender, RectF, Superficie};
use pindesk_shell::overlay::{EventoOverlay, VentanaOverlay};
use pindesk_store::Catalogo;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D11::ID3D11Device;

/// Medidas en pixeles logicos (las de Android: botones de 13 sp con un
/// icono de 17 dp y 6 de aire, pastilla redonda).
const ALTO: f32 = 38.0;
const TAM_TEXTO: f32 = 13.0;
const ICONO: f32 = 17.0;
const AIRE_ICONO: f32 = 6.0;
const RELLENO: f32 = 10.0;
const BORDE: f32 = 4.0;
const QUITAR: f32 = 30.0;
/// Lo que baja desde arriba del visor (en pantalla completa, bajo la
/// pastilla propia del lector, como en Android bajo la de arriba).
const ARRIBA: f32 = 14.0;
const ARRIBA_PANTALLA_COMPLETA: f32 = 64.0;

/// El fondo `#CC14182B` de Android.
const FONDO: Color = Color {
    r: 0x14 as f32 / 255.0,
    g: 0x18 as f32 / 255.0,
    b: 0x2B as f32 / 255.0,
    a: 0.86,
};
const BLANCO: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};
const TENUE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.7,
};
const ENCIMA: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 0.12,
};

/// Lo que se pulso y tiene que hacer quien la lleva.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pulsado {
    Guardar,
    /// «Guardado ✓» pulsado: ya esta en un chat, y solo queda guardar una
    /// copia tal cual (Android 0.255, «solo queda Descargas»).
    CopiaTalCual,
}

/// Cada sitio de la pastilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pieza {
    Guardar,
    Quitar,
}

/// **Las piezas de izquierda a derecha** (x desde, x hasta, que) y lo que
/// mide la pastilla, puro: `texto` es el ancho del de «Guardar» ya medido.
fn piezas_de(texto: f32, e: f32) -> (Vec<(f32, f32, Pieza)>, u32, u32) {
    let mut x = BORDE * e;
    let mut piezas = Vec::with_capacity(2);
    let w = (RELLENO + ICONO + AIRE_ICONO + RELLENO) * e + texto.max(0.0);
    piezas.push((x, x + w, Pieza::Guardar));
    x += w;
    piezas.push((x, x + QUITAR * e, Pieza::Quitar));
    x += QUITAR * e + BORDE * e;
    (piezas, x.ceil() as u32, (ALTO * e).ceil() as u32)
}

/// **Donde va**: centrada arriba, dentro de la ventana del visor (nunca a
/// su izquierda si no cabe), y bajando lo suyo en pantalla completa.
fn colocar(ventana: Rect, ancho: u32, e: f32, pantalla_completa: bool) -> (i32, i32) {
    let libre = ventana.ancho as i32 - ancho as i32;
    let x = ventana.x + (libre / 2).max(0);
    let baja = if pantalla_completa {
        ARRIBA_PANTALLA_COMPLETA
    } else {
        ARRIBA
    };
    (x, ventana.y + (baja * e).round() as i32)
}

/// Hasta donde llega la pastilla desde arriba del visor (logicos).
fn hasta_donde_baja(pantalla_completa: bool) -> f32 {
    let baja = if pantalla_completa {
        ARRIBA_PANTALLA_COMPLETA
    } else {
        ARRIBA
    };
    baja + ALTO
}

fn dentro(r: &Rect, p: Punto) -> bool {
    p.x >= r.x && p.y >= r.y && p.x < r.x + r.ancho as i32 && p.y < r.y + r.alto as i32
}

/// Lo que se pinto la ultima vez: bajo el raton, guardado, el tamano.
type Pintado = (Option<Pieza>, bool, u32, u32);

pub struct BarraDePaso {
    ventana: VentanaOverlay,
    superficie: Superficie,
    area: Rect,
    /// El archivo de fuera que se esta viendo.
    ruta: PathBuf,
    guardar: String,
    guardado_texto: String,
    ocultar: String,
    piezas: Vec<(f32, f32, Pieza)>,
    encima: Option<Pieza>,
    guardado: bool,
    visible: bool,
    /// Quitada con su ×: no vuelve.
    quitada: bool,
    pintado: Option<Pintado>,
}

impl BarraDePaso {
    /// La pastilla (escondida hasta el primer [`Self::actualizar`]) para
    /// `ruta`, duena `dueno`. `None` si Windows no da la ventana.
    pub fn nueva(
        motor: &MotorRender,
        d3d: &ID3D11Device,
        dueno: HWND,
        ruta: &Path,
        fijado: bool,
        textos: &Catalogo,
    ) -> Option<BarraDePaso> {
        let area = Rect {
            x: 0,
            y: 0,
            ancho: 320,
            alto: ALTO as u32,
        };
        let ventana = VentanaOverlay::nueva(area).ok()?;
        ventana.poner_sin_activar();
        ventana.poner_dueno(dueno);
        // Nace TOPMOST (es un overlay): con el lector sin fijar, como el.
        if !fijado {
            ventana.poner_siempre_encima(false);
        }
        let superficie =
            Superficie::nueva(motor, d3d, ventana.handle(), area.ancho, area.alto).ok()?;
        Some(BarraDePaso {
            ventana,
            superficie,
            area,
            ruta: ruta.to_path_buf(),
            guardar: textos.t("paso-guardar-en-el-chat"),
            guardado_texto: textos.t("paso-guardado"),
            ocultar: textos.t("paso-ocultar"),
            piezas: Vec::new(),
            encima: None,
            guardado: false,
            visible: false,
            quitada: false,
            pintado: None,
        })
    }

    /// El archivo que se ve.
    /// **Lo que ocupa arriba**, en pixeles logicos desde el borde de arriba
    /// del visor (su sitio y su alto), o 0 si no se ve: la caja de buscar del
    /// visor se pone debajo para no taparla (11-dic-2026, el usuario: «la
    /// barra de búsqueda y la de abrir con otra aplicación se superponen»).
    pub fn ocupa_arriba(&self, pantalla_completa: bool) -> f32 {
        if self.quitada || !self.visible {
            return 0.0;
        }
        hasta_donde_baja(pantalla_completa)
    }

    pub fn ruta(&self) -> &Path {
        &self.ruta
    }

    /// Si `hwnd` es su ventana.
    pub fn es_suya(&self, hwnd: HWND) -> bool {
        self.ventana.handle() == hwnd
    }

    /// Siempre encima o no, como el lector al fijarlo.
    pub fn poner_siempre_encima(&self, si: bool) {
        self.ventana.poner_siempre_encima(si);
    }

    /// Si hay que seguir despertando al bucle: con el raton encima, para
    /// quitar el resaltado al salir.
    pub fn quiere_reloj(&self) -> bool {
        self.visible && self.encima.is_some()
    }

    fn esconder(&mut self) {
        if self.visible {
            self.ventana.ocultar();
            self.visible = false;
        }
        if self.encima.take() == Some(Pieza::Quitar) {
            crate::globo_pista::ocultar();
        }
    }

    /// **Al dia** con la ventana del visor (`ventana`, en pixeles fisicos,
    /// `e` su escala): la sigue, se repinta si cambio algo y se esconde con
    /// `esconder` (sin barra) o con `alfa` 0 (se aparta al mover la vista).
    #[allow(clippy::too_many_arguments)]
    pub fn actualizar(
        &mut self,
        motor: &MotorRender,
        ventana: Rect,
        e: f32,
        pantalla_completa: bool,
        guardado: bool,
        esconder: bool,
        alfa: f32,
    ) {
        if self.quitada || esconder || alfa <= 0.0 || ventana.ancho == 0 {
            self.esconder();
            return;
        }
        self.guardado = guardado;
        let segundo = if guardado {
            &self.guardado_texto
        } else {
            &self.guardar
        };
        let medir = |t: &str| motor.medir_texto(t, TAM_TEXTO * e, 600.0 * e).0.ceil();
        let (piezas, ancho, alto) = piezas_de(medir(segundo), e);
        self.piezas = piezas;
        let (x, y) = colocar(ventana, ancho, e, pantalla_completa);
        let area = Rect { x, y, ancho, alto };
        // Lo de debajo del raton (sin evento al salir: se mira aqui).
        let raton = pindesk_shell::overlay::raton_en_pantalla();
        if !dentro(&area, raton) && self.encima.is_some() {
            if self.encima == Some(Pieza::Quitar) {
                crate::globo_pista::ocultar();
            }
            self.encima = None;
        }
        let redimensionada = self.area.ancho != ancho || self.area.alto != alto;
        let movida = self.area != area;
        if movida {
            self.area = area;
            self.ventana.mover(area);
        }
        if redimensionada {
            let _ = self.superficie.redimensionar(ancho, alto);
        }
        self.superficie.poner_opacidad(alfa.min(1.0));
        if !self.visible {
            self.ventana.mostrar();
            self.visible = true;
        }
        let ahora = (self.encima, guardado, ancho, alto);
        if self.pintado == Some(ahora) && !redimensionada {
            return;
        }
        self.pintado = Some(ahora);
        let Ok(destino) = self.superficie.empezar(motor) else {
            return;
        };
        let (piezas, encima) = (&self.piezas, self.encima);
        let _ = motor.dibujar(&destino, |p| {
            p.limpiar_transparente();
            pintar(
                p,
                (ancho as f32, alto as f32),
                e,
                piezas,
                encima,
                segundo,
                guardado,
            );
        });
        let _ = self.superficie.presentar();
    }

    fn pieza_en(&self, p: Punto) -> Option<Pieza> {
        if !dentro(&self.area, p) {
            return None;
        }
        let x = (p.x - self.area.x) as f32;
        self.piezas
            .iter()
            .find(|(a, z, _)| x >= *a && x < *z)
            .map(|(_, _, pieza)| *pieza)
    }

    /// **Un evento de su ventana** (en coordenadas de pantalla).
    pub fn evento(&mut self, ev: &EventoOverlay, e: f32) -> Option<Pulsado> {
        match *ev {
            EventoOverlay::RatonMovido(p) => {
                let pieza = self.pieza_en(p);
                if pieza != self.encima {
                    self.encima = pieza;
                    self.pintado = None;
                    match pieza.and_then(|q| self.piezas.iter().find(|(_, _, x)| *x == q)) {
                        Some((a, z, Pieza::Quitar)) => crate::globo_pista::mostrar(
                            &self.ocultar,
                            Rect {
                                x: self.area.x + *a as i32,
                                y: self.area.y,
                                ancho: (z - a).max(1.0) as u32,
                                alto: self.area.alto,
                            },
                            e,
                        ),
                        _ => crate::globo_pista::ocultar(),
                    }
                }
                None
            }
            EventoOverlay::BotonPulsado(p) => match self.pieza_en(p) {
                Some(Pieza::Guardar) if !self.guardado => Some(Pulsado::Guardar),
                Some(Pieza::Guardar) => Some(Pulsado::CopiaTalCual),
                Some(Pieza::Quitar) => {
                    self.quitada = true;
                    self.esconder();
                    crate::globo_pista::ocultar();
                    None
                }
                _ => None,
            },
            _ => None,
        }
    }
}

impl Drop for BarraDePaso {
    fn drop(&mut self) {
        self.esconder();
    }
}

/// **Pinta la pastilla** en `p` (de `tam` pixeles), sin limpiar antes.
#[allow(clippy::too_many_arguments)]
fn pintar(
    p: &pindesk_render::Pintor,
    tam: (f32, f32),
    e: f32,
    piezas: &[(f32, f32, Pieza)],
    encima: Option<Pieza>,
    segundo: &str,
    guardado: bool,
) {
    let (w, h) = tam;
    p.rellenar_redondeado(
        RectF {
            x: 0.0,
            y: 0.0,
            ancho: w,
            alto: h,
        },
        h / 2.0,
        FONDO,
    );
    let alto_boton = h - 2.0 * BORDE * e;
    let y0 = BORDE * e;
    let icono = ICONO * e;
    let (_, th) = p.medir_texto("Ag", TAM_TEXTO * e);
    for (a, z, pieza) in piezas {
        let caja = RectF {
            x: *a,
            y: y0,
            ancho: z - a,
            alto: alto_boton,
        };
        let pulsable = !(guardado && *pieza == Pieza::Guardar);
        if encima == Some(*pieza) && pulsable {
            p.rellenar_redondeado(caja, alto_boton / 2.0, ENCIMA);
        }
        let (icono_de, texto, color) = match pieza {
            Pieza::Guardar if guardado => (&material::CHECK_CIRCLE, segundo, TENUE),
            Pieza::Guardar => (&material::SAVE, segundo, BLANCO),
            Pieza::Quitar => (&material::CLOSE, "", TENUE),
        };
        let x_icono = if texto.is_empty() {
            caja.x + (caja.ancho - icono) / 2.0
        } else {
            caja.x + RELLENO * e
        };
        p.icono(
            icono_de,
            RectF {
                x: x_icono,
                y: caja.y + (alto_boton - icono) / 2.0,
                ancho: icono,
                alto: icono,
            },
            color,
        );
        if !texto.is_empty() {
            let x = x_icono + icono + AIRE_ICONO * e;
            p.texto_linea(
                texto,
                x,
                caja.y + (alto_boton - th) / 2.0,
                TAM_TEXTO * e,
                caja.x + caja.ancho - x,
                color,
            );
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn guardar_y_al_final_la_x_sin_abrir_con() {
        let (piezas, ancho, alto) = piezas_de(110.0, 1.0);
        let orden: Vec<Pieza> = piezas.iter().map(|(_, _, p)| *p).collect();
        // «Abrir con…» va en la barra del visor (`lector_pin`), no aqui.
        assert_eq!(orden, vec![Pieza::Guardar, Pieza::Quitar]);
        // Seguidas, sin huecos ni solapes, y dentro de la pastilla.
        assert_eq!(piezas[0].1, piezas[1].0);
        assert!(piezas[1].1 <= ancho as f32);
        assert_eq!(alto, ALTO as u32);
        // El boton de texto deja sitio a su texto entero.
        assert!(piezas[0].1 - piezas[0].0 >= 110.0 + ICONO);
    }

    #[test]
    fn a_doble_escala_mide_el_doble() {
        let (_, a1, h1) = piezas_de(80.0, 1.0);
        let (_, a2, h2) = piezas_de(160.0, 2.0);
        assert!((a2 as i32 - 2 * a1 as i32).abs() <= 2);
        assert_eq!(h2, 2 * h1);
    }

    #[test]
    fn va_centrada_arriba_y_mas_abajo_en_pantalla_completa() {
        let v = Rect {
            x: 100,
            y: 50,
            ancho: 1000,
            alto: 800,
        };
        assert_eq!(colocar(v, 400, 1.0, false), (400, 50 + ARRIBA as i32));
        // La caja de buscar del visor va por debajo de la pastilla.
        assert!(hasta_donde_baja(false) > ARRIBA + ALTO - 0.5);
        assert!(hasta_donde_baja(true) > hasta_donde_baja(false));
        assert_eq!(
            colocar(v, 400, 1.0, true),
            (400, 50 + ARRIBA_PANTALLA_COMPLETA as i32)
        );
        // Caso negativo: si no cabe, no se sale por la izquierda del visor.
        assert_eq!(colocar(v, 1400, 1.0, false).0, 100);
    }
}
