//! **El motor de dibujo fuera de Windows**: lo mismo que `motor.rs` (el de
//! Direct2D) con los mismos nombres, pintando en la CPU con `tiny-skia`.
//!
//! En Windows un mapa es un `ID2D1Bitmap1` en la GPU; aqui es un [`Mapa`]:
//! pixeles RGBA premultiplicados en memoria, que la ventana copia a su bufer
//! (`softbuffer`) tal cual. Sin GPU no hay dispositivo que perder, asi que
//! `ErrorRender` no tiene la variante de Windows y `es_perdida` es siempre
//! falso.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use tiny_skia::Pixmap;

/// Fallos al dibujar. Mismo nombre y misma forma que el de Windows, sin lo
/// que solo existe alli (el error COM y la superficie DXGI).
#[derive(Debug, thiserror::Error)]
pub enum ErrorRender {
    #[error("el buffer tiene {tiene} bytes pero {ancho}x{alto} necesita {espera}")]
    TamanoIncoherente {
        ancho: u32,
        alto: u32,
        tiene: usize,
        espera: usize,
    },
    #[error("no hay memoria para un mapa de {ancho}x{alto}")]
    SinMemoria { ancho: u32, alto: u32 },
}

impl ErrorRender {
    /// Sin GPU no hay dispositivo que se pierda.
    pub fn es_perdida(&self) -> bool {
        false
    }
}

/// Validacion pura del buffer RGBA, igual que en Windows.
pub fn validar_tamano_rgba(ancho: u32, alto: u32, bytes: usize) -> Result<(), ErrorRender> {
    let espera = ancho as usize * alto as usize * 4;
    if ancho == 0 || alto == 0 || bytes != espera {
        return Err(ErrorRender::TamanoIncoherente {
            ancho,
            alto,
            tiene: bytes,
            espera,
        });
    }
    Ok(())
}

/// Color RGBA en coma flotante 0..1, como en Windows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const NEGRO: Color = Color {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 1.0,
    };
    pub const BLANCO: Color = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    /// El azul de acento de la seleccion.
    pub const ACENTO: Color = Color {
        r: 0.13,
        g: 0.55,
        b: 0.95,
        a: 1.0,
    };

    /// El color en negativo: cada canal pasa a `1 - canal` y el alfa se
    /// queda (ver `Pintor::invertir_colores`).
    pub fn invertido(self) -> Color {
        Color {
            r: 1.0 - self.r,
            g: 1.0 - self.g,
            b: 1.0 - self.b,
            a: self.a,
        }
    }

    /// El velo que oscurece lo no seleccionado.
    pub fn oscurecido() -> Color {
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.55,
        }
    }

    /// El mismo color para `tiny-skia` (recto, sin premultiplicar).
    pub fn a_skia(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba(
            self.r.clamp(0.0, 1.0),
            self.g.clamp(0.0, 1.0),
            self.b.clamp(0.0, 1.0),
            self.a.clamp(0.0, 1.0),
        )
        .unwrap_or(tiny_skia::Color::TRANSPARENT)
    }
}

/// RGBA recto (lo que da un PNG) a premultiplicado. Pura.
pub fn premultiplicar(rgba: &[u8]) -> Vec<u8> {
    let mut v = rgba.to_vec();
    premultiplicar_en_su_sitio(&mut v);
    v
}

/// [`premultiplicar`] sin copia: cambia los mismos pixeles.
pub fn premultiplicar_en_su_sitio(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a == 255 {
            continue;
        }
        for c in &mut p[..3] {
            *c = ((*c as u32 * a + 127) / 255) as u8;
        }
    }
}

/// Lo contrario de [`premultiplicar_en_su_sitio`]: de premultiplicado a recto.
pub fn despremultiplicar_en_su_sitio(rgba: &mut [u8]) {
    for p in rgba.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a == 255 {
            continue;
        }
        if a == 0 {
            p[..3].fill(0);
            continue;
        }
        for c in &mut p[..3] {
            *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
        }
    }
}

/// **Un mapa de pixeles**: lo que en Windows es un `ID2D1Bitmap1`. RGBA
/// premultiplicado en memoria. Se clona barato (comparte los pixeles),
/// como un puntero COM: quien guarda un mapa en una cache y lo pinta luego
/// no copia nada.
#[derive(Clone)]
pub struct Mapa(std::rc::Rc<RefCell<Pixmap>>);

impl std::fmt::Debug for Mapa {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (w, h) = self.tamano();
        write!(f, "Mapa({w}x{h})")
    }
}

impl Mapa {
    /// Un mapa transparente de `ancho`x`alto` (al menos 1x1).
    pub fn nuevo(ancho: u32, alto: u32) -> Result<Mapa, ErrorRender> {
        Pixmap::new(ancho.max(1), alto.max(1))
            .map(|p| Mapa(std::rc::Rc::new(RefCell::new(p))))
            .ok_or(ErrorRender::SinMemoria { ancho, alto })
    }

    /// De pixeles RGBA ya premultiplicados (sin validar: lo hace quien llama).
    fn de_premultiplicados(ancho: u32, alto: u32, rgba: Vec<u8>) -> Result<Mapa, ErrorRender> {
        let tam = tiny_skia::IntSize::from_wh(ancho, alto)
            .ok_or(ErrorRender::SinMemoria { ancho, alto })?;
        Pixmap::from_vec(rgba, tam)
            .map(|p| Mapa(std::rc::Rc::new(RefCell::new(p))))
            .ok_or(ErrorRender::SinMemoria { ancho, alto })
    }

    /// `GetPixelSize` de Direct2D: ancho y alto en pixeles.
    pub fn tamano(&self) -> (u32, u32) {
        let p = self.0.borrow();
        (p.width(), p.height())
    }

    /// Los pixeles tal cual: RGBA premultiplicado, fila a fila.
    pub fn premultiplicados(&self) -> Vec<u8> {
        self.0.borrow().data().to_vec()
    }

    /// **Lo contrario de [`Mapa::volcar_en`]**: pone en el mapa, opacos,
    /// los pixeles `0x00RRGGBB` del bufer de una ventana, para pintar
    /// encima de lo que ya hay.
    pub fn cargar_desde(&self, origen: &[u32]) {
        let mut p = self.0.borrow_mut();
        for (d, s) in p.data_mut().chunks_exact_mut(4).zip(origen) {
            d[0] = (s >> 16) as u8;
            d[1] = (s >> 8) as u8;
            d[2] = *s as u8;
            d[3] = 255;
        }
    }

    /// Los pixeles en RGBA recto, como los quiere un PNG.
    pub fn a_rgba(&self) -> Vec<u8> {
        let mut v = self.premultiplicados();
        despremultiplicar_en_su_sitio(&mut v);
        v
    }

    /// **Lo que pide el bufer de una ventana** (`softbuffer`): un `u32` por
    /// pixel, `0x00RRGGBB`, compuesto sobre `fondo` (que tambien es
    /// `0x00RRGGBB`) donde el mapa es transparente. Escribe en `destino`,
    /// que tiene que medir lo mismo que el mapa.
    pub fn volcar_en(&self, destino: &mut [u32], fondo: u32) {
        let p = self.0.borrow();
        let (fr, fg, fb) = ((fondo >> 16) & 0xff, (fondo >> 8) & 0xff, fondo & 0xff);
        for (d, s) in destino.iter_mut().zip(p.data().chunks_exact(4)) {
            let a = s[3] as u32;
            let (r, g, b) = if a == 255 {
                (s[0] as u32, s[1] as u32, s[2] as u32)
            } else {
                let inv = 255 - a;
                (
                    s[0] as u32 + (fr * inv + 127) / 255,
                    s[1] as u32 + (fg * inv + 127) / 255,
                    s[2] as u32 + (fb * inv + 127) / 255,
                )
            };
            *d = (r.min(255) << 16) | (g.min(255) << 8) | b.min(255);
        }
    }

    /// Los pixeles para leer, si nadie esta pintando en el ahora mismo.
    pub(crate) fn intentar(&self) -> Option<std::cell::Ref<'_, Pixmap>> {
        self.0.try_borrow().ok()
    }

    pub(crate) fn pixmap_mut(&self) -> std::cell::RefMut<'_, Pixmap> {
        self.0.borrow_mut()
    }

    /// Si dos mapas son el mismo (comparten pixeles).
    pub fn mismo(&self, otro: &Mapa) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &otro.0)
    }
}

/// Cuantas cosas se han creado, como los `Contadores` de Windows: aqui solo
/// los mapas, que son lo que pesa.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Contadores {
    pub bitmaps: u32,
}

impl Contadores {
    pub fn total(self) -> u32 {
        self.bitmaps
    }
}

/// **El motor**: no tiene dispositivo (es la CPU); guarda las caches que en
/// Windows guarda el suyo (los brillos y los dibujos cacheados) y es por
/// donde se mide el texto.
pub struct MotorRender {
    pub(crate) brillos: RefCell<HashMap<[u8; 3], Mapa>>,
    pub(crate) dibujos: RefCell<HashMap<u64, Mapa>>,
    contadores: Cell<Contadores>,
}

impl Default for MotorRender {
    fn default() -> Self {
        Self {
            brillos: RefCell::new(HashMap::new()),
            dibujos: RefCell::new(HashMap::new()),
            contadores: Cell::new(Contadores::default()),
        }
    }
}

impl MotorRender {
    /// El motor. No falla: sin GPU no hay nada que crear.
    pub fn nuevo() -> Result<Self, ErrorRender> {
        Ok(Self::default())
    }

    pub(crate) fn conto(&self, f: impl FnOnce(&mut Contadores)) {
        let mut c = self.contadores.get();
        f(&mut c);
        self.contadores.set(c);
    }

    pub fn contadores(&self) -> Contadores {
        self.contadores.get()
    }

    /// Suelta lo cacheado (brillos y dibujos): lo que hace Windows al
    /// perder el dispositivo o al aligerar.
    pub fn olvidar_recursos_de_dispositivo(&self) {
        self.brillos.borrow_mut().clear();
        self.dibujos.borrow_mut().clear();
    }

    /// Suelta lo cacheado y devuelve cuantos mapas eran.
    pub fn aligerar(&self) -> usize {
        let n = self.brillos.borrow().len() + self.dibujos.borrow().len();
        self.olvidar_recursos_de_dispositivo();
        n
    }

    /// Cuantos textos hay dispuestos en la cache.
    pub fn textos_cacheados(&self) -> usize {
        crate::cpu::texto::cacheados()
    }

    /// Ancho y alto de `texto` en la letra de la interfaz a `tam`,
    /// partiendo renglones en `ancho_max`.
    pub fn medir_texto(&self, texto: &str, tam: f32, ancho_max: f32) -> (f32, f32) {
        let d = crate::cpu::texto::disponer(texto, tam, ancho_max, &[], None, false);
        (d.ancho, d.alto)
    }

    /// Como [`MotorRender::medir_texto`] pero el ancho es el de la linea mas
    /// larga sin contar el espacio del final.
    pub fn medir_texto_ajustado(&self, texto: &str, tam: f32, ancho_max: f32) -> (f32, f32) {
        let d = crate::cpu::texto::disponer(texto, tam, ancho_max, &[], None, false);
        (d.ancho_sin_espacios(), d.alto)
    }

    /// El tamano de un parrafo con estilos por tramos.
    pub fn medir_parrafo(
        &self,
        texto: &str,
        tam: f32,
        ancho_max: f32,
        tramos: &[crate::lienzo::Tramo],
    ) -> (f32, f32) {
        let d = crate::cpu::texto::disponer(texto, tam, ancho_max, tramos, None, false);
        (d.ancho, d.alto)
    }

    /// Un mapa de pixeles RGBA rectos y opacos (el alfa se ignora, como
    /// `D2D1_ALPHA_MODE_IGNORE`).
    pub fn bitmap_desde_pixeles(
        &self,
        ancho: u32,
        alto: u32,
        rgba: &[u8],
    ) -> Result<Mapa, ErrorRender> {
        validar_tamano_rgba(ancho, alto, rgba.len())?;
        let mut v = rgba.to_vec();
        for p in v.chunks_exact_mut(4) {
            p[3] = 255;
        }
        self.conto(|c| c.bitmaps += 1);
        Mapa::de_premultiplicados(ancho, alto, v)
    }

    /// Un mapa de pixeles RGBA rectos con su alfa.
    pub fn bitmap_desde_pixeles_premultiplicado(
        &self,
        ancho: u32,
        alto: u32,
        rgba: &[u8],
    ) -> Result<Mapa, ErrorRender> {
        validar_tamano_rgba(ancho, alto, rgba.len())?;
        self.conto(|c| c.bitmaps += 1);
        Mapa::de_premultiplicados(ancho, alto, premultiplicar(rgba))
    }

    /// Como el anterior, premultiplicando `rgba` en su sitio.
    pub fn bitmap_premultiplicando(
        &self,
        ancho: u32,
        alto: u32,
        rgba: &mut [u8],
    ) -> Result<Mapa, ErrorRender> {
        validar_tamano_rgba(ancho, alto, rgba.len())?;
        premultiplicar_en_su_sitio(rgba);
        self.conto(|c| c.bitmaps += 1);
        Mapa::de_premultiplicados(ancho, alto, rgba.to_vec())
    }

    /// Cambia los pixeles de un mapa que ya existe (mismo tamano).
    pub fn rellenar_bitmap(
        &self,
        bitmap: &Mapa,
        ancho: u32,
        alto: u32,
        rgba: &mut [u8],
    ) -> Result<(), ErrorRender> {
        validar_tamano_rgba(ancho, alto, rgba.len())?;
        let (w, h) = bitmap.tamano();
        if (w, h) != (ancho, alto) {
            return Err(ErrorRender::TamanoIncoherente {
                ancho,
                alto,
                tiene: w as usize * h as usize * 4,
                espera: rgba.len(),
            });
        }
        premultiplicar_en_su_sitio(rgba);
        bitmap.pixmap_mut().data_mut().copy_from_slice(rgba);
        Ok(())
    }

    /// Un mapa en blanco donde dibujar (transparente).
    pub fn mapa_de_dibujo(&self, ancho: u32, alto: u32) -> Result<Mapa, ErrorRender> {
        self.conto(|c| c.bitmaps += 1);
        Mapa::nuevo(ancho, alto)
    }

    /// El lado mas grande de un mapa. En la CPU solo lo limita la memoria;
    /// se da el de una GPU modesta para que quien trocea lo haga igual.
    pub fn lado_maximo_bitmap(&self) -> u32 {
        16_384
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn premultiplicar_ida_y_vuelta() {
        let mut v = vec![200, 100, 50, 128, 10, 20, 30, 255, 9, 9, 9, 0];
        premultiplicar_en_su_sitio(&mut v);
        assert_eq!(&v[..4], &[100, 50, 25, 128]);
        assert_eq!(&v[8..], &[0, 0, 0, 0]);
        despremultiplicar_en_su_sitio(&mut v);
        assert_eq!(&v[4..8], &[10, 20, 30, 255]);
        assert!((v[0] as i32 - 200).abs() <= 2);
    }

    #[test]
    fn un_mapa_opaco_ignora_el_alfa() {
        let m = MotorRender::nuevo().unwrap();
        let b = m.bitmap_desde_pixeles(1, 1, &[10, 20, 30, 0]).unwrap();
        assert_eq!(b.a_rgba(), vec![10, 20, 30, 255]);
        assert!(m.bitmap_desde_pixeles(2, 2, &[0; 4]).is_err());
    }

    #[test]
    fn volcar_compone_sobre_el_fondo() {
        let m = MotorRender::nuevo().unwrap();
        let b = m
            .bitmap_desde_pixeles_premultiplicado(2, 1, &[255, 0, 0, 255, 0, 0, 0, 0])
            .unwrap();
        let mut d = [0u32; 2];
        b.volcar_en(&mut d, 0x00_20_40_60);
        assert_eq!(d, [0x00ff_0000, 0x0020_4060]);
    }
}
