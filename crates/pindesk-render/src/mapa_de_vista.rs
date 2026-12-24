//! **Cada vista previa pintada una vez a su mapa, y despues copiada**
//! (9-nov-2026, P1 de `docs/investigacion/2026-11-09-telegram-tecnicas.md`).
//!
//! Las vistas previas de los dibujos en el chat (los lienzos, las tablas,
//! las carpetas, el grafito) repetian en cada fotograma cada orden en
//! vectores: cada poligono una geometria nueva, cada trazo su teselado. Es
//! lo que mas cuesta desplazar una conversacion con dibujos en un i3 de
//! tercera con graficos integrados. Telegram prepara cada imagen al tamano
//! exacto al que se ve y en cada fotograma solo la copia: aqui igual.
//!
//! [`Pintor::mapa_o_pintar`] pinta lo que se le da a un mapa de bits del
//! tamano exacto de la caja en pixeles del destino y en su misma fraccion de
//! pixel, asi que copiarlo pixel a pixel (vecino mas cercano, sin escalar)
//! da lo mismo que pintarlo encima. La regla de cuando (la llave, la segunda
//! vez que se ve, cuantos por fotograma, el tope) vive en
//! `pindesk_nivel::mapas_de_vista`, con pruebas en Linux.
//!
//! - **Con el contexto de los mapas** (`MotorRender::contexto_de_mapas`), no
//!   con el del fotograma: el principal no puede cambiar de destino con
//!   recortes empujados. El mapa se pinta en su propio `BeginDraw`/`EndDraw`,
//!   fuera del del fotograma (como la mascara de `invertir_colores`), y los
//!   pinceles y bitmaps del motor valen en los dos: son del dispositivo.
//! - **Solo con una transformada que solo traslada** y a 96 ppp: girado o
//!   ampliado (la vista acercada de un lienzo), lo copiado se veria
//!   borroso, y se pinta como antes. Imprimiendo (`imprimir.rs`) y dentro de
//!   otro mapa, siempre en vectores.
//! - El mapa es transparente: lo que va debajo (el papel de la burbuja) se
//!   sigue pintando en el fotograma. El texto no deberia ir dentro: sobre un
//!   mapa transparente no hay ClearType, y se pintaria en grises (quien
//!   llama lo deja fuera; ver `pintar_lienzo` del chat).
//! - Vive en el motor, que es del dispositivo: con el dispositivo perdido
//!   la ventana se rehace con un motor nuevo y los mapas se van con el
//!   viejo; `olvidar_recursos_de_dispositivo` tambien los suelta.

use pindesk_nivel::mapas_de_vista::{ClaveMapa, MapasDeVista, Sitio, Toca};
use windows::Win32::Graphics::Direct2D::Common::D2D_RECT_F;
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    D2D1_PRIMITIVE_BLEND_SOURCE_OVER, D2D1_TEXT_ANTIALIAS_MODE_ALIASED,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, ID2D1Bitmap1,
};
use windows::core::Interface;
use windows_numerics::Matrix3x2;

use crate::lienzo::{Pintor, RectF};
use crate::motor::Color;

/// **Lo que pueden pesar los mapas de las vistas** en un equipo con memoria
/// de sobra, dividido en los justos (`memoria::presupuesto`): en uno de
/// 4 GB con graficos integrados (la GPU es la RAM) se queda en 16 MB, unas
/// ochenta vistas de burbuja. Lo que se ve no se suelta nunca.
pub const PESO_MAPAS: usize = 64 << 20;

/// El tope de pixeles de un mapa: lo que pase (una vista enorme, una
/// exportacion) se pinta en vectores como antes.
const PIXELES_POR_MAPA: u64 = 4_000_000;

/// Cuantos mapas nuevos se pintan como mucho en un fotograma: abrir un chat
/// con veinte dibujos a la vista no hace un fotograma de veinte mapas; los
/// que no caben se pintan ese fotograma como antes y su mapa llega en otro.
const MAPAS_POR_FOTOGRAMA: u32 = 4;

/// La cache de los mapas de un motor.
pub(crate) fn nueva() -> MapasDeVista<ID2D1Bitmap1> {
    MapasDeVista::nueva(crate::memoria::presupuesto(PESO_MAPAS), MAPAS_POR_FOTOGRAMA)
}

impl Pintor<'_> {
    /// **Pinta `pintar` desde su mapa** (ver el modulo): la primera vez que
    /// se ve en vectores, como siempre; la segunda, a un mapa del tamano de
    /// `caja` en pixeles del destino; despues, solo se copia el mapa.
    ///
    /// `contenido` es la huella de lo que `pintar` pinta DENTRO de `caja`,
    /// con sus posiciones contadas desde la esquina de la caja: si cambia lo
    /// pintado, o donde cae dentro de la caja, tiene que cambiar. Moverlo
    /// todo junto con la caja (desplazar la conversacion) no la cambia. Lo
    /// que cae fuera de `caja` no sale en el mapa: quien llama recorta a
    /// `caja` tambien cuando se pinta en vectores, o no seria lo mismo.
    ///
    /// Devuelve si se copio (o se hizo) el mapa.
    pub fn mapa_o_pintar(&self, contenido: u64, caja: RectF, pintar: impl Fn(&Pintor)) -> bool {
        // Con mapa o sin el, lo de dentro no se apunta para el lector de
        // pantalla: si no, estaria unas vueltas si y otras no. Quien llama
        // dice que es (`Pintor::accesible`).
        let _callado = pindesk_accesible::apunte::callar();
        let hecho = self.desde_el_mapa(contenido, caja, &pintar);
        if !hecho {
            pintar(self);
        }
        hecho
    }

    /// Lo de [`Self::mapa_o_pintar`] con mapa: `false` si toca pintar en
    /// vectores.
    fn desde_el_mapa(&self, contenido: u64, caja: RectF, pintar: &dyn Fn(&Pintor)) -> bool {
        if self.sin_mapas {
            return false;
        }
        let c = self.ctx();
        let mut m = Matrix3x2::default();
        let (mut ppp_x, mut ppp_y) = (0.0f32, 0.0f32);
        // SAFETY: lecturas del estado del contexto vivo, dentro del fotograma.
        let (mezcla, destino) = unsafe {
            c.GetTransform(&mut m);
            c.GetDpi(&mut ppp_x, &mut ppp_y);
            (c.GetPrimitiveBlend(), c.GetTarget())
        };
        let solo_traslada = m.M11 == 1.0 && m.M22 == 1.0 && m.M12 == 0.0 && m.M21 == 0.0;
        // Un destino que no es un bitmap es una lista de ordenes (imprimir,
        // una mascara): ahi en vectores.
        let a_un_bitmap = destino.is_ok_and(|d| d.cast::<ID2D1Bitmap1>().is_ok());
        if !(solo_traslada
            && ppp_x == 96.0
            && ppp_y == 96.0
            && mezcla == D2D1_PRIMITIVE_BLEND_SOURCE_OVER
            && a_un_bitmap)
        {
            return false;
        }
        // La caja en pixeles del destino.
        let (x, y) = (caja.x + m.M31, caja.y + m.M32);
        let Some(sitio) = Sitio::de(
            x,
            y,
            caja.ancho,
            caja.alto,
            self.motor.lado_maximo_bitmap(),
            crate::memoria::presupuesto(PIXELES_POR_MAPA as usize) as u64,
        ) else {
            return false;
        };
        let clave = ClaveMapa::de(contenido, x, y, caja.ancho, caja.alto);
        let ahora = self.motor.fotograma.get();
        let toca = self
            .motor
            .mapas_de_vista
            .borrow_mut()
            .que_toca(clave, ahora);
        let mapa = match toca {
            Toca::Copiar(mapa) => mapa,
            Toca::Pintar => return false,
            Toca::Hacer => match self.hacer_mapa(&sitio, &m, caja, pintar) {
                Some(mapa) => {
                    self.motor.mapas_de_vista.borrow_mut().guardar(
                        clave,
                        mapa.clone(),
                        sitio.bytes(),
                        ahora,
                    );
                    mapa
                }
                None => {
                    self.motor.mapas_de_vista.borrow_mut().no_se_pudo(clave);
                    return false;
                }
            },
        };
        let donde = D2D_RECT_F {
            left: sitio.x,
            top: sitio.y,
            right: sitio.x + sitio.ancho as f32,
            bottom: sitio.y + sitio.alto as f32,
        };
        // SAFETY: dentro del fotograma; el mapa es de este dispositivo. Se
        // copia sin transformada, pixel a pixel, y la de antes se repone.
        unsafe {
            c.SetTransform(&Matrix3x2::identity());
            c.DrawBitmap(
                &mapa,
                Some(&donde),
                1.0,
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                None,
                None,
            );
            c.SetTransform(&m);
        }
        true
    }

    /// Pinta `pintar` a un mapa nuevo de `sitio`, con la transformada `m` del
    /// fotograma llevada a la esquina del mapa. `None` si no se pudo (sin
    /// memoria de video, o el contexto de los mapas fallo).
    fn hacer_mapa(
        &self,
        sitio: &Sitio,
        m: &Matrix3x2,
        caja: RectF,
        pintar: &dyn Fn(&Pintor),
    ) -> Option<ID2D1Bitmap1> {
        let c = self.ctx();
        let c2 = self.motor.contexto_de_mapas()?;
        let mapa = self.motor.mapa_de_dibujo(sitio.ancho, sitio.alto).ok()?;
        // SAFETY: protocolo SetTarget/BeginDraw/EndDraw completo sobre el
        // contexto de los mapas, que no tiene nada empujado; el recorte se
        // quita y el destino se desliga siempre, tambien si algo falla.
        unsafe {
            c2.SetTarget(&mapa);
            c2.BeginDraw();
            c2.Clear(Some(
                &Color {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                }
                .a_d2d(),
            ));
            c2.SetTransform(&Matrix3x2::translation(m.M31 - sitio.x, m.M32 - sitio.y));
            c2.SetAntialiasMode(c.GetAntialiasMode());
            // Sobre transparente no hay ClearType (ver el modulo).
            c2.SetTextAntialiasMode(
                if c.GetTextAntialiasMode() == D2D1_TEXT_ANTIALIAS_MODE_ALIASED {
                    D2D1_TEXT_ANTIALIAS_MODE_ALIASED
                } else {
                    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE
                },
            );
            c2.PushAxisAlignedClip(
                &D2D_RECT_F {
                    left: caja.x,
                    top: caja.y,
                    right: caja.x + caja.ancho,
                    bottom: caja.y + caja.alto,
                },
                D2D1_ANTIALIAS_MODE_ALIASED,
            );
        }
        let dentro = Pintor {
            motor: self.motor,
            contexto: &c2,
            sin_mapas: true,
        };
        pintar(&dentro);
        // SAFETY: cierra el Push y el BeginDraw de arriba; None desliga el
        // destino.
        let fin = unsafe {
            c2.PopAxisAlignedClip();
            let fin = c2.EndDraw(None, None);
            c2.SetTarget(None);
            fin
        };
        fin.ok()?;
        Some(mapa)
    }
}
