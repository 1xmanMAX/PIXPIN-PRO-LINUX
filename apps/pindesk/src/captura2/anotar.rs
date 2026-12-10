//! **Anotar encima de la zona sin abrir otra ventana** (v2-captura).
//!
//! Es el mismo nucleo de dibujo que el lienzo, el pin y el anotador de
//! pantalla: una `Escena` y un `Gesto` de `pindesk-motor2d` y la `Mano`
//! comun (`dibujo::mano`), anfitrion `Captura`, pintados con
//! `dibujo::pintar`. **La barra es la universal del lienzo** (7-dic-2026, el
//! dueno: «exactamente la misma barra de herramientas»): la misma caja
//! (`dibujo::permitidas::botones(Anfitrion::Captura)`), los mismos grupos y
//! el mismo panel lateral de propiedades (color, grosor, trazo...). Antes
//! habia aqui una barra propia con cinco herramientas, cinco colores y tres
//! grosores.
//!
//! La escena vive en coordenadas de la zona, con un aumento igual a la
//! escala del monitor: el grosor «medio» mide lo mismo a ojo en un monitor
//! al 100 % que en uno al 150 %, como en el resto de la app.
//!
//! **El mosaico tapa de verdad**: en pantalla, la foto de la zona se baja a
//! la CPU la primera vez que hace falta y se tapa con la misma receta que el
//! lienzo (`mosaico::tapar_rgba`); al salir, la captura se tapa igual antes
//! de pintar encima lo demas. Mientras se arrastra un mosaico se ve su banda
//! maciza, que tapa igual y no cuesta rehacer la foto en cada movimiento.

use anyhow::{Context, Result};
use pindesk_codec::ImagenRgba;
use pindesk_geom::Rect;
use pindesk_motor2d::cache::Cache;
use pindesk_motor2d::camara::Camara;
use pindesk_motor2d::elemento::ColorRgba;
use pindesk_motor2d::gesto::{Gesto, Herramienta};
use pindesk_motor2d::mosaico::{self, Tapado};
use pindesk_motor2d::{Escena, Figura};
use pindesk_render::{MotorRender, Pintor, RectF};
use pindesk_shell::overlay::EventoOverlay;
use pindesk_ui::CajaHerramientas;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::Graphics::Direct3D11::ID3D11Device;

use crate::dibujo::mano::{Atendido, Mano, Vista};
use crate::dibujo::permitidas::{self, Anfitrion};
use crate::imagenes_lienzo::ImagenesLienzo;

/// El color con el que nace el trazo sobre una captura: el rojo de siempre
/// de la captura (sobre una foto de pantalla, el negro del lienzo se pierde).
/// Se cambia en el panel de propiedades, como en el lienzo.
pub const ROJO_DE_LA_CAPTURA: [u8; 3] = [0xFF, 0x3B, 0x30];

pub struct Anotacion {
    pub escena: Escena,
    pub gesto: Gesto,
    /// La mano de todos los anfitriones (`dibujo::mano`): la caja, el panel,
    /// las letras, el portapapeles, el lazo, la goma y el gesto del motor.
    pub mano: Mano,
    /// La zona en el escritorio virtual: su esquina es el origen del dibujo.
    zona: Rect,
    /// Pixeles fisicos por unidad del dibujo: la escala del monitor.
    zoom: f32,
    cache: Cache,
    cache_tinta: pindesk_render::CacheTinta,
    imagenes: ImagenesLienzo,
    /// La foto de la zona en CPU, para tapar. Se baja la primera vez que
    /// hay un mosaico.
    foto: Option<ImagenRgba>,
    /// La foto ya tapada en la GPU, con los tapados que lleva.
    tapada: Option<(Vec<Tapado>, ID2D1Bitmap1)>,
}

pub fn color_de(rgb: [u8; 3]) -> ColorRgba {
    let [r, g, b] = rgb;
    ColorRgba::opaco(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

impl Anotacion {
    pub fn nueva(zona: Rect, escala_por_cien: u32) -> Anotacion {
        let mut a = Anotacion {
            escena: Escena::nueva(),
            gesto: Gesto::nuevo(),
            mano: Mano::nueva(Anfitrion::Captura),
            zona,
            zoom: escala_por_cien.max(100) as f32 / 100.0,
            cache: Cache::nueva(),
            cache_tinta: pindesk_render::CacheTinta::nueva(),
            imagenes: ImagenesLienzo::nuevo(4096),
            foto: None,
            tapada: None,
        };
        // Trazo limpio de captura de pantalla: sin el temblor «artista» de
        // Excalidraw, que sobre una foto parece un error.
        a.gesto.estilo.rugosidad = 0.0;
        a.gesto.estilo.trazo = color_de(ROJO_DE_LA_CAPTURA);
        // Nace con la mano: hasta coger otra, la zona se sigue moviendo y
        // estirando como antes de anotar.
        crate::dibujo::teclas::elegir_herramienta(&mut a.gesto, Herramienta::Mano);
        permitidas::asegurar(Anfitrion::Captura, &mut a.gesto);
        a
    }

    /// La misma herramienta y el mismo estilo que `otra` (la zona se movio
    /// antes de dibujar nada y la anotacion se rehace en su sitio nuevo).
    pub fn heredar(&mut self, otra: &Anotacion) {
        self.gesto.estilo = otra.gesto.estilo;
        self.gesto.grosor_tinta = otra.gesto.grosor_tinta;
        self.gesto.variabilidad = otra.gesto.variabilidad;
        crate::dibujo::teclas::elegir_herramienta(&mut self.gesto, otra.gesto.herramienta);
        permitidas::asegurar(Anfitrion::Captura, &mut self.gesto);
        self.mano.desplegado = otra.mano.desplegado;
    }

    pub fn zona(&self) -> Rect {
        self.zona
    }

    #[cfg(test)]
    pub fn origen(&self) -> pindesk_geom::Punto {
        pindesk_geom::Punto {
            x: self.zona.x,
            y: self.zona.y,
        }
    }

    /// La herramienta puesta.
    pub fn puesta(&self) -> Herramienta {
        self.gesto.herramienta
    }

    /// Si no se ha dibujado nada (o se deshizo todo).
    pub fn vacia(&self) -> bool {
        self.escena.visibles().next().is_none()
    }

    fn camara(&self) -> Camara {
        Camara {
            x: 0.0,
            y: 0.0,
            zoom: self.zoom,
        }
    }

    /// **La barra y el panel** (`Mano::interfaz`): un clic en la caja elige,
    /// uno en el panel cambia el estilo, y mientras se escribe un texto las
    /// teclas son del texto. `interfaz` es el area de trabajo del monitor de
    /// la zona: donde va el panel.
    pub fn interfaz(
        &mut self,
        ev: &EventoOverlay,
        caja: &CajaHerramientas,
        interfaz: Rect,
        escala_por_cien: u32,
    ) -> Atendido {
        let camara = self.camara();
        let vista = Vista {
            camara: &camara,
            area: self.zona,
            escala_por_cien,
            interfaz,
        };
        self.mano.interfaz(
            ev,
            &mut self.gesto,
            &mut self.escena,
            Some(caja),
            true,
            vista,
        )
    }

    /// **Las herramientas** (`Mano::herramienta`): atajos, letras, Ctrl+Z,
    /// el lazo, la goma y el gesto del motor, igual que en el lienzo.
    pub fn herramienta(
        &mut self,
        ev: &EventoOverlay,
        interfaz: Rect,
        escala_por_cien: u32,
    ) -> Atendido {
        let camara = self.camara();
        let vista = Vista {
            camara: &camara,
            area: self.zona,
            escala_por_cien,
            interfaz,
        };
        let (w, h) = (self.zona.ancho as f32, self.zona.alto as f32);
        self.mano.herramienta(
            ev,
            &mut self.gesto,
            &mut self.escena,
            Some(&mut self.imagenes),
            vista,
            w,
            h,
        )
    }

    /// El panel de propiedades que toca ahora (el del lienzo), en el area de
    /// trabajo `interfaz`.
    pub fn panel(
        &self,
        interfaz: Rect,
        escala_por_cien: u32,
    ) -> Option<pindesk_ui::panel_lateral::PanelLateral> {
        crate::panel_dibujo::panel_para(&self.gesto, &self.escena, interfaz, escala_por_cien)
    }

    fn tapados(&self) -> Vec<Tapado> {
        mosaico::tapados(&self.escena.elementos)
            .into_iter()
            .map(|(_, t)| t)
            .collect()
    }

    /// Antes de pintar: si los mosaicos cambiaron y no se esta arrastrando,
    /// se rehace la foto tapada. `bajar_foto` trae la foto de la zona la
    /// primera vez.
    pub fn preparar(
        &mut self,
        motor: &MotorRender,
        bajar_foto: impl FnOnce() -> Option<ImagenRgba>,
    ) {
        self.imagenes.asegurar(motor);
        let tapados = self.tapados();
        if tapados.is_empty() {
            self.tapada = None;
            return;
        }
        if !self.gesto.en_reposo() {
            return;
        }
        if self.tapada.as_ref().is_some_and(|(t, _)| *t == tapados) {
            return;
        }
        if self.foto.is_none() {
            self.foto = bajar_foto();
        }
        let Some(foto) = &self.foto else {
            return;
        };
        let mut px = foto.pixeles.clone();
        tapar(&mut px, foto.ancho, foto.alto, &tapados, self.zoom);
        match motor.bitmap_desde_pixeles(foto.ancho, foto.alto, &px) {
            Ok(b) => self.tapada = Some((tapados, b)),
            Err(e) => tracing::warn!(?e, "no se pudo subir la foto tapada"),
        }
    }

    /// Pinta lo anotado sobre la zona. `zona` es la zona en coordenadas de
    /// la ventana que pinta.
    pub fn pintar(&mut self, p: &Pintor<'_>, zona: RectF) {
        p.con_recorte(zona, |p| {
            let tapados = self.tapados();
            let cocidos: &[Tapado] = match &self.tapada {
                Some((t, b)) => {
                    p.bitmap(b, zona, None, true);
                    t
                }
                None => &[],
            };
            p.poner_vista((zona.x, zona.y), self.zoom, (0.0, 0.0));
            // Los mosaicos que aun no estan en la foto (el que se arrastra):
            // su banda maciza, que tapa igual.
            for t in tapados.iter().filter(|t| !cocidos.contains(t)) {
                let (x0, y0, x1, y1) = t.caja;
                p.rellenar(
                    RectF {
                        x: x0,
                        y: y0,
                        ancho: x1 - x0,
                        alto: y1 - y0,
                    },
                    crate::dibujo::pintar::a_color(mosaico::TAPA_MACIZA),
                );
            }
            let vista = (0.0, 0.0, zona.ancho / self.zoom, zona.alto / self.zoom);
            crate::dibujo::pintar::pintar_escena(
                p,
                &self.escena,
                &mut self.cache,
                &mut self.cache_tinta,
                &self.imagenes,
                vista,
                self.zoom,
                |_| false,
            );
            crate::dibujo::pintar::pintar_encima(
                p,
                &self.gesto,
                &self.escena,
                vista,
                self.zoom,
                &self.imagenes,
                false,
                false,
                false,
            );
            p.desplazar(0.0, 0.0);
        });
    }

    /// **Lo anotado, dentro de la captura**: los mosaicos tapan la foto y lo
    /// demas se pinta encima, con la GPU y a la misma escala que se veia.
    pub fn hornear(
        &mut self,
        imagen: &mut ImagenRgba,
        motor: &MotorRender,
        d3d: &ID3D11Device,
    ) -> Result<()> {
        if self.gesto.esta_escribiendo() {
            self.gesto.cerrar_texto(&mut self.escena);
        }
        let tapados = self.tapados();
        tapar(
            &mut imagen.pixeles,
            imagen.ancho,
            imagen.alto,
            &tapados,
            self.zoom,
        );
        let hay_trazos = self
            .escena
            .visibles()
            .any(|e| !matches!(e.figura, Figura::Mosaico { .. }));
        if !hay_trazos {
            return Ok(());
        }
        let (w, h) = (imagen.ancho, imagen.alto);
        let fondo = motor
            .bitmap_desde_pixeles(w, h, &imagen.pixeles)
            .context("no se pudo subir la captura para anotarla")?;
        let fuera = pindesk_render::fuera_de_pantalla::FueraDePantalla::nuevo(motor, d3d, w, h)
            .context("sin superficie para hornear lo anotado")?;
        self.imagenes.asegurar(motor);
        let zoom = self.zoom;
        let vista = (0.0, 0.0, w as f32 / zoom, h as f32 / zoom);
        let (escena, cache, cache_tinta, imagenes) = (
            &self.escena,
            &mut self.cache,
            &mut self.cache_tinta,
            &self.imagenes,
        );
        motor
            .dibujar(&fuera.destino, |p| {
                p.bitmap(
                    &fondo,
                    RectF {
                        x: 0.0,
                        y: 0.0,
                        ancho: w as f32,
                        alto: h as f32,
                    },
                    None,
                    true,
                );
                p.poner_vista((0.0, 0.0), zoom, (0.0, 0.0));
                crate::dibujo::pintar::pintar_escena(
                    p,
                    escena,
                    cache,
                    cache_tinta,
                    imagenes,
                    vista,
                    zoom,
                    |_| true,
                );
            })
            .context("no se pudo pintar lo anotado")?;
        fuera.esperar_gpu().context("la GPU no acabo")?;
        let (_, _, px) = fuera.leer_rgba().context("no se pudo leer lo anotado")?;
        if px.len() == imagen.pixeles.len() {
            imagen.pixeles = px;
        }
        Ok(())
    }

    /// Cuanto se ha dibujado (para las pruebas).
    #[cfg(test)]
    pub fn cuantos(&self) -> usize {
        self.escena.visibles().count()
    }
}

/// Tapa en el sitio cada mosaico (en unidades del dibujo) sobre unos
/// pixeles fisicos a `zoom` pixeles por unidad.
fn tapar(px: &mut [u8], ancho: u32, alto: u32, tapados: &[Tapado], zoom: f32) {
    for t in tapados {
        let (x0, y0, x1, y1) = t.caja;
        let caja = (x0 * zoom, y0 * zoom, x1 * zoom, y1 * zoom);
        let lado = mosaico::lado_en_pantalla(t.grano, zoom);
        mosaico::tapar_rgba(px, ancho, alto, caja, lado, t.desenfoque);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_geom::Punto;

    fn zona(x: i32, y: i32) -> Rect {
        Rect {
            x,
            y,
            ancho: 400,
            alto: 300,
        }
    }

    fn trabajo() -> Rect {
        Rect {
            x: 0,
            y: 0,
            ancho: 1920,
            alto: 1040,
        }
    }

    /// Un arrastre de `a` a `b` por la mano, como lo manda el overlay.
    fn arrastrar(an: &mut Anotacion, a: Punto, b: Punto, escala: u32) {
        for ev in [
            EventoOverlay::BotonPulsado(a),
            EventoOverlay::RatonMovido(b),
            EventoOverlay::BotonSoltado(b),
        ] {
            an.herramienta(&ev, trabajo(), escala);
        }
    }

    #[test]
    fn nace_con_la_mano_y_el_rojo_de_la_captura() {
        let a = Anotacion::nueva(zona(100, 100), 100);
        assert_eq!(a.puesta(), Herramienta::Mano);
        assert_eq!(a.gesto.estilo.trazo, color_de(ROJO_DE_LA_CAPTURA));
        assert!(a.vacia());
    }

    #[test]
    fn un_rectangulo_se_dibuja_en_coordenadas_de_la_zona_y_se_deshace() {
        let mut a = Anotacion::nueva(zona(100, 200), 150);
        crate::dibujo::teclas::elegir_herramienta(&mut a.gesto, Herramienta::Rectangulo);
        arrastrar(
            &mut a,
            Punto { x: 130, y: 230 },
            Punto { x: 280, y: 380 },
            150,
        );
        assert_eq!(a.cuantos(), 1);
        let e = a.escena.visibles().next().unwrap();
        // 30 px fisicos al 150 % son 20 unidades del dibujo.
        assert!(
            (e.x - 20.0).abs() < 0.01 && (e.y - 20.0).abs() < 0.01,
            "{} {}",
            e.x,
            e.y
        );
        assert!((e.ancho - 100.0).abs() < 0.01);
        assert_eq!(e.trazo, color_de(ROJO_DE_LA_CAPTURA));
        assert!(!a.vacia());
        // Ctrl+Z por la misma tabla de atajos que el lienzo.
        let _ = a.gesto.evento(
            pindesk_motor2d::gesto::EventoGesto::Deshacer,
            &mut a.escena,
            1.0,
        );
        assert!(a.vacia(), "deshacer lo quita");
    }

    #[test]
    fn con_la_mano_arrastrar_no_dibuja() {
        // Caso negativo: sin coger nada, arrastrar no deja rastro.
        let mut a = Anotacion::nueva(zona(0, 0), 100);
        arrastrar(&mut a, Punto { x: 10, y: 10 }, Punto { x: 90, y: 90 }, 100);
        assert!(a.vacia());
    }

    #[test]
    fn la_caja_de_la_captura_elige_con_el_clic_del_lienzo() {
        // El clic en un boton de la barra universal lo atiende la mano,
        // como en el lienzo: elige y no llega al dibujo.
        let mut a = Anotacion::nueva(zona(300, 400), 100);
        let caja = CajaHerramientas::barra_superior(
            trabajo(),
            100,
            permitidas::botones(Anfitrion::Captura),
        );
        let b = pindesk_ui::BotonCaja::Elegir(Herramienta::Lapiz);
        let r = caja.rect_de_boton(b).expect("el lapiz esta en la barra");
        let p = Punto {
            x: r.x + 4,
            y: r.y + 4,
        };
        let pulsado = a.interfaz(&EventoOverlay::BotonPulsado(p), &caja, trabajo(), 100);
        assert!(pulsado.consumido && pulsado.eligio);
        assert!(
            a.interfaz(&EventoOverlay::BotonSoltado(p), &caja, trabajo(), 100)
                .consumido
        );
        assert_eq!(a.puesta(), Herramienta::Lapiz);
        assert!(a.vacia(), "elegir no deja un punto de tinta");
        // Caso negativo: un clic lejos de la barra y del panel no es suyo.
        let fuera = Punto { x: 900, y: 900 };
        assert!(
            !a.interfaz(&EventoOverlay::BotonPulsado(fuera), &caja, trabajo(), 100)
                .consumido
        );
    }

    #[test]
    fn heredar_lleva_la_herramienta_y_el_estilo_a_la_zona_nueva() {
        let mut vieja = Anotacion::nueva(zona(0, 0), 100);
        crate::dibujo::teclas::elegir_herramienta(&mut vieja.gesto, Herramienta::Flecha);
        vieja.gesto.estilo.trazo = color_de([0, 0, 255]);
        let mut nueva = Anotacion::nueva(zona(50, 50), 100);
        nueva.heredar(&vieja);
        assert_eq!(nueva.puesta(), Herramienta::Flecha);
        assert_eq!(nueva.gesto.estilo.trazo, color_de([0, 0, 255]));
        assert_eq!(nueva.origen(), Punto { x: 50, y: 50 });
    }

    #[test]
    fn el_mosaico_tapa_los_pixeles_de_su_caja_y_no_los_de_fuera() {
        let (w, h) = (64u32, 32u32);
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let v = ((x * 7 + y * 13) % 256) as u8;
                px.extend_from_slice(&[v, 255 - v, v / 2, 255]);
            }
        }
        let original = px.clone();
        let t = Tapado {
            caja: (0.0, 0.0, 16.0, 16.0),
            grano: 8.0,
            desenfoque: false,
        };
        tapar(&mut px, w, h, &[t], 1.0);
        let i = |x: u32, y: u32| ((y * w + x) * 4) as usize;
        // Dentro: un cuadro de 8 es del mismo color entero.
        assert_eq!(px[i(0, 0)..i(0, 0) + 4], px[i(7, 7)..i(7, 7) + 4]);
        assert_ne!(px[i(0, 0)..i(0, 0) + 4], original[i(0, 0)..i(0, 0) + 4]);
        // Caso negativo: fuera de la caja nada cambia.
        assert_eq!(
            px[i(40, 20)..i(40, 20) + 4],
            original[i(40, 20)..i(40, 20) + 4]
        );
    }
}
