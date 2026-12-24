//! **Apuntar lo que se pinta para los lectores de pantalla** (el Narrador,
//! NVDA). Ver `pindesk-accesible` y docs/accesibilidad-windows.md.
//!
//! Cuando una [`Superficie`](crate::Superficie) empieza el fotograma de una
//! ventana que alguien lee, los textos, los recortes y los rellenos opacos
//! del `Pintor` se apuntan en pixeles de la ventana, y quien pinta un control
//! lo dice con [`Pintor::accesible`] al lado de donde lo pinta. Sin lector,
//! cada una de estas funciones mira un `Cell` y vuelve.

use std::cell::Cell;

use pindesk_accesible::ventana::{self, Capa};
use pindesk_accesible::{Caja, Zona, apuntando, apunte};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetWindowTextW};
use windows::core::Interface;
use windows_numerics::Matrix3x2;

use crate::lienzo::{Pintor, RectF};
use crate::motor::{Color, MotorRender};

/// El destino que se pintara en la ventana, y lo que hay que restar a lo
/// pintado en el para estar en pixeles de la ventana.
#[derive(Clone, Copy)]
struct Esperado {
    hwnd: isize,
    destino: usize,
    capa: Capa,
    corrido: (f32, f32),
}

thread_local! {
    static ESPERADO: Cell<Option<Esperado>> = const { Cell::new(None) };
    static CORRIDO: Cell<(f32, f32)> = const { Cell::new((0.0, 0.0)) };
}

impl From<RectF> for Caja {
    fn from(r: RectF) -> Caja {
        Caja::nueva(r.x, r.y, r.ancho, r.alto)
    }
}

/// `destino` es el fotograma siguiente de esa capa de `hwnd`.
pub(crate) fn esperar(hwnd: HWND, destino: &ID2D1Bitmap1, capa: Capa, corrido: (f32, f32)) {
    let hwnd = hwnd.0 as isize;
    ESPERADO.with(|e| {
        e.set(ventana::de(hwnd).map(|_| Esperado {
            hwnd,
            destino: destino.as_raw() as usize,
            capa,
            corrido,
        }))
    });
}

/// Pinta y, si `destino` es el fotograma de una ventana que se lee, apunta.
pub(crate) fn pintar_apuntando(
    motor: &MotorRender,
    destino: &ID2D1Bitmap1,
    p: &Pintor,
    pintar: impl FnOnce(&Pintor),
) {
    let es = ESPERADO
        .with(Cell::get)
        .filter(|e| e.destino == destino.as_raw() as usize);
    let Some(es) = es.filter(|e| ventana::empezar(e.hwnd, e.capa)) else {
        pintar(p);
        return;
    };
    ESPERADO.with(|e| e.set(None));
    CORRIDO.with(|c| c.set(es.corrido));
    pintar(p);
    pintar_el_foco(motor, p);
    let (titulo, tamano) = de_la_ventana(es.hwnd);
    ventana::acabar(titulo, tamano);
}

/// El titulo y el tamano de la ventana.
fn de_la_ventana(hwnd: isize) -> (Option<String>, Option<(f32, f32)>) {
    let h = HWND(hwnd as *mut _);
    let mut buffer = [0u16; 256];
    let mut r = RECT::default();
    // SAFETY: consultas sobre una ventana de este hilo con salidas locales;
    // si ya no existe fallan sin escribir.
    unsafe {
        let n = GetWindowTextW(h, &mut buffer).max(0) as usize;
        let titulo = (n > 0).then(|| String::from_utf16_lossy(&buffer[..n.min(buffer.len())]));
        let tamano = GetClientRect(h, &mut r)
            .is_ok()
            .then_some((r.right as f32, r.bottom as f32));
        (titulo, tamano)
    }
}

/// **El anillo del foco del teclado** alrededor del control al que se llego
/// con Tab: el mismo que se anuncia. Se pinta lo ultimo, encima de todo, y
/// solo mientras se anda con el teclado.
fn pintar_el_foco(motor: &MotorRender, p: &Pintor) {
    let Some(clave) = ventana::navega() else {
        return;
    };
    let caja = apunte::con_lo_apuntado(|v| {
        // El arbol es quien sabe la clave de cada uno; el del fotograma de
        // antes tambien vale para saber cual es, pero la caja es la de ahora.
        pindesk_accesible::arbol::montar(&[v], &Default::default())
            .de(clave)
            .map(|e| e.caja)
    });
    let Some(c) = caja else {
        return;
    };
    let _callado = apunte::callar();
    let (dx, dy) = CORRIDO.with(Cell::get);
    let ctx = motor.contexto();
    // Entero dentro de su caja, que un boton pegado al borde no lo corte.
    let anillo = |mete: f32| RectF {
        x: c.x + dx + mete,
        y: c.y + dy + mete,
        ancho: (c.ancho - 2.0 * mete).max(1.0),
        alto: (c.alto - 2.0 * mete).max(1.0),
    };
    let mut antes = Matrix3x2::default();
    // SAFETY: dentro del fotograma; la transformada se lee y se repone.
    unsafe {
        ctx.GetTransform(&mut antes);
        ctx.SetTransform(&Matrix3x2::identity());
    }
    // Negro por fuera y blanco por dentro: se ve sobre cualquier fondo.
    p.trazar_redondeado(anillo(1.0), 5.0, 2.0, Color::NEGRO);
    p.trazar_redondeado(anillo(3.0), 4.0, 2.0, Color::BLANCO);
    // SAFETY: lo mismo; vuelve la de antes.
    unsafe { ctx.SetTransform(&antes) };
}

impl Pintor<'_> {
    /// **Dice que es lo que se acaba de pintar** a quien lee la ventana:
    /// `p.accesible(|| Zona::nueva(Papel::Boton, caja).nombre(...))`, en las
    /// mismas coordenadas en que se pinta y DESPUES de su fondo (un relleno
    /// opaco esconde lo de debajo). Sin lector, `que` ni se llama.
    pub fn accesible(&self, que: impl FnOnce() -> Zona) {
        if apuntando() {
            apunte::zona(self.en_la_ventana(que()));
        }
    }

    /// Un grupo (una lista, un cuadro, un menu): lo que `pintar` apunte es
    /// suyo.
    pub fn grupo_accesible<R>(&self, que: impl FnOnce() -> Zona, pintar: impl FnOnce() -> R) -> R {
        if !apuntando() {
            return pintar();
        }
        apunte::abrir(self.en_la_ventana(que()));
        let r = pintar();
        apunte::cerrar();
        r
    }

    /// Como [`Self::grupo_accesible`], hasta que se suelte lo que da: para un
    /// trozo largo que en una clausura solo se leeria peor.
    #[must_use = "el grupo se cierra al soltarlo"]
    pub fn abrir_grupo(&self, que: impl FnOnce() -> Zona) -> GrupoAbierto {
        let abierto = apuntando();
        if abierto {
            apunte::abrir(self.en_la_ventana(que()));
        }
        GrupoAbierto(abierto)
    }

    /// Si ya se dijo un control justo en `r`: un boton que se dice al
    /// pintarse y que quien recorre sus zonas no tiene que repetir.
    pub fn ya_dicho(&self, r: RectF) -> bool {
        if !apuntando() {
            return false;
        }
        let (c, _) = self.a_la_ventana(r.into());
        apunte::hay_zona(c)
    }

    fn en_la_ventana(&self, mut z: Zona) -> Zona {
        let (caja, m) = self.a_la_ventana(z.caja);
        z.caja = caja;
        z.punto = z.punto.map(|p| punto(&m, p));
        z
    }

    /// `c` en pixeles de la ventana, con la transformada de ahora (y esta,
    /// ya sin el corrido de la capa).
    fn a_la_ventana(&self, c: Caja) -> (Caja, Matrix3x2) {
        let mut m = Matrix3x2::default();
        // SAFETY: lectura de la transformada del contexto vivo.
        unsafe { self.contexto.GetTransform(&mut m) };
        let (dx, dy) = CORRIDO.with(Cell::get);
        m.M31 -= dx;
        m.M32 -= dy;
        // Las cuatro esquinas: con un giro, la caja que las abarca.
        let e = [
            punto(&m, (c.x, c.y)),
            punto(&m, (c.derecha(), c.y)),
            punto(&m, (c.x, c.abajo())),
            punto(&m, (c.derecha(), c.abajo())),
        ];
        let lado = |f: fn(f32, f32) -> f32, de: fn(&(f32, f32)) -> f32| {
            e.iter().map(de).reduce(f).unwrap_or(0.0)
        };
        let (x0, y0) = (lado(f32::min, |p| p.0), lado(f32::min, |p| p.1));
        let (x1, y1) = (lado(f32::max, |p| p.0), lado(f32::max, |p| p.1));
        (Caja::nueva(x0, y0, x1 - x0, y1 - y0), m)
    }

    pub(crate) fn apuntar_texto(&self, texto: &str, x: f32, y: f32, ancho: f32, alto: f32) {
        if apuntando() {
            let (caja, _) = self.a_la_ventana(Caja::nueva(x, y, ancho, alto));
            apunte::texto(caja, texto);
        }
    }

    pub(crate) fn apuntar_relleno(&self, r: RectF, color: Color) {
        if color.a >= 0.99 && apuntando() {
            apunte::tapar(self.a_la_ventana(r.into()).0);
        }
    }

    pub(crate) fn apuntar_limpiar(&self) {
        if apuntando() {
            apunte::tapar(Caja::nueva(-1.0e6, -1.0e6, 2.0e6, 2.0e6));
        }
    }

    pub(crate) fn apuntar_recorte(&self, r: RectF) {
        if apuntando() {
            apunte::empujar_recorte(self.a_la_ventana(r.into()).0);
        } else {
            // Callado tambien se empuja: su pareja se soltara.
            apunte::empujar_recorte(r.into());
        }
    }
}

/// Un grupo de [`Pintor::abrir_grupo`]: se cierra al soltarlo.
pub struct GrupoAbierto(bool);

impl Drop for GrupoAbierto {
    fn drop(&mut self) {
        if self.0 {
            apunte::cerrar();
        }
    }
}

fn punto(m: &Matrix3x2, (x, y): (f32, f32)) -> (f32, f32) {
    (x * m.M11 + y * m.M21 + m.M31, x * m.M12 + y * m.M22 + m.M32)
}
