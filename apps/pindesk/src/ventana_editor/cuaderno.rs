//! **El modo «solo hojas» del cuaderno** (Android 0.214, `ModoCuaderno`).
//!
//! El usuario (11-dic-2026): «en Android me deja elegir el tipo de hoja (A4,
//! cuadriculada, rayada, etc.) y entra en un modo de solo hojas; aca no me
//! deja elegir ni puedo ver esas hojas». Un lienzo con
//! `disposicion: "cuaderno"` se abre aqui como en el movil:
//!
//! - **la mesa**: alrededor de las hojas, el papel oscurecido
//!   (`cuaderno::color_de_la_mesa`), para que las hojas se lean como hojas;
//! - **las hojas en fila, clavadas** y la primera al ancho de la ventana al
//!   abrir (`cuaderno::normalizar`, `cuaderno::camara_al_ancho`);
//! - **la rueda baja** por las hojas, como un visor de PDF (Ctrl+rueda
//!   acerca; `navegacion::Navegador::rueda_desplaza`);
//! - **la pastilla «Hoja n de m»** abajo en el centro: su menu lleva a la
//!   primera o a la ultima, encaja la hoja, inserta una debajo, le cambia el
//!   papel (`elegir_papel`), la sube, la baja o la quita;
//! - **«+ Añadir hoja»** bajo la ultima hoja, con la escena;
//! - **Re Pag / Av Pag** pasan de hoja y **Ctrl+Inicio / Ctrl+Fin** van a la
//!   primera y a la ultima (lo que en el movil es deslizar).
//!
//! Quien abre la hoja dice si es un cuaderno (`en_cuaderno`, en
//! `ventana_chat::abrir_una_hoja`): el editor solo recibe la `Escena`, que no
//! lleva la `disposicion` del fichero.

use std::cell::Cell;

use pindesk_motor2d::camara::Camara;
use pindesk_motor2d::cuaderno;
use pindesk_motor2d::elemento::ColorRgba;
use pindesk_motor2d::escena::Escena;
use pindesk_motor2d::vector::Punto2;
use pindesk_render::icono::material;
use pindesk_render::{Color, Pintor, RectF};
use pindesk_shell::exportar::EntradaMenu;
use windows::Win32::Foundation::HWND;

use crate::caja_dibujo::{hex, sombra_isla};

thread_local! {
    static ACTIVO: Cell<bool> = const { Cell::new(false) };
    /// El ancho de «+ Añadir hoja» medido al pintarlo (pixeles): se pinta con
    /// la escena, lejos de [`Cuaderno`], y el clic lo necesita.
    static ANCHO_BOTON: Cell<f32> = const { Cell::new(0.0) };
}

/// Mientras vive, el lienzo que se abre en este hilo es un cuaderno.
pub(crate) struct EnCuaderno(bool);

impl Drop for EnCuaderno {
    fn drop(&mut self) {
        ACTIVO.with(|a| a.set(self.0));
    }
}

/// **El lienzo que se va a abrir es un cuaderno** (o no): dura lo que la
/// guarda.
pub(crate) fn en_cuaderno(si: bool) -> EnCuaderno {
    EnCuaderno(ACTIVO.with(|a| a.replace(si)))
}

/// Si el lienzo abierto en este hilo es un cuaderno.
pub(crate) fn activo() -> bool {
    ACTIVO.with(Cell::get)
}

/// El color con el que se limpia la escena: la mesa en un cuaderno, el
/// papel en un lienzo.
pub(super) fn fondo_de_la_escena(papel: ColorRgba) -> ColorRgba {
    if activo() {
        cuaderno::color_de_la_mesa(papel)
    } else {
        papel
    }
}

const ISLA: Color = hex(0xffffff);
const TINTA: Color = hex(0x1b1b1f);
const AZUL: Color = hex(0x3d5afe);
const ALTO_PASTILLA: f32 = 34.0;
const TAM_TEXTO: f32 = 13.0;
const ALTO_BOTON: f32 = 40.0;

/// Lo que se pide desde la pastilla, el boton o el teclado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Accion {
    /// Ir a la hoja `i` (indice en las paginas), con el mismo aumento.
    IrA(usize),
    /// La hoja `i` entera a la vista.
    Encajar(usize),
    /// Una hoja nueva debajo de la ultima.
    Anadir,
    /// Una hoja nueva justo debajo de esta.
    Insertar(u64),
    /// El selector del papel para esta hoja.
    Papel(u64),
    Mover(u64, i32),
    Quitar(u64),
}

/// Lo que se recuerda del modo mientras dura el editor.
#[derive(Debug, Default)]
pub(super) struct Cuaderno {
    /// La pastilla tal como se pinto (pixeles de la ventana).
    pastilla: Cell<Option<RectF>>,
    /// La hoja y el total que dice la pastilla, para repintarla solo si
    /// cambian.
    dicho: Cell<Option<(usize, usize)>>,
}

fn dentro(r: RectF, x: f32, y: f32) -> bool {
    x >= r.x && y >= r.y && x < r.x + r.ancho && y < r.y + r.alto
}

/// La hoja que se esta mirando (indice) y cuantas hay.
fn hoja_actual(escena: &Escena, camara: &Camara, ancho: f32, alto: f32) -> Option<(usize, usize)> {
    let hojas = cuaderno::paginas(&escena.elementos);
    let (_, arriba, _, abajo) = camara.ventana(ancho, alto);
    cuaderno::hoja_a_la_vista(&hojas, arriba, abajo).map(|i| (i, hojas.len()))
}

/// Donde va el boton «+ Añadir hoja» en la ventana, con `efectiva`.
fn caja_del_boton(escena: &Escena, efectiva: &Camara, ancho: f32, k: f32) -> Option<RectF> {
    let sitio = cuaderno::sitio_del_boton_anadir(&escena.elementos)?;
    let s = efectiva.a_pantalla(Punto2::nuevo(
        sitio.x,
        sitio.y + pindesk_motor2d::marco::HUECO_ENTRE_HOJAS,
    ));
    let alto = ALTO_BOTON * k;
    Some(RectF {
        x: s.x - ancho / 2.0,
        y: s.y,
        ancho,
        alto,
    })
}

impl Cuaderno {
    /// `true` si la hoja que dice la pastilla ya no es la que se ve: hay que
    /// repintar la interfaz.
    pub fn folio_cambio(&self, escena: &Escena, efectiva: &Camara, ancho: f32, alto: f32) -> bool {
        hoja_actual(escena, efectiva, ancho, alto) != self.dicho.get()
    }

    /// **La pastilla «Hoja n de m»**, abajo en el centro, en la interfaz.
    #[allow(clippy::too_many_arguments)]
    pub fn pintar_pastilla(
        &self,
        p: &Pintor<'_>,
        base: (f32, f32),
        ancho: f32,
        alto: f32,
        escala_por_cien: u32,
        escena: &Escena,
        efectiva: &Camara,
        textos: &pindesk_store::Catalogo,
    ) {
        let actual = hoja_actual(escena, efectiva, ancho, alto);
        self.dicho.set(actual);
        let Some((i, total)) = actual else {
            self.pastilla.set(None);
            return;
        };
        p.desplazar(base.0, base.1);
        let k = crate::navegacion::escala_de(escala_por_cien);
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("hoja", (i + 1) as i64);
        args.set("total", total as i64);
        let texto = textos.t_args("cuaderno-hoja-de", &args);
        let (tw, th) = p.medir_texto(&texto, TAM_TEXTO * k);
        let icono = 18.0 * k;
        let w = 16.0 * k + tw + 4.0 * k + icono + 10.0 * k;
        let h = ALTO_PASTILLA * k;
        let isla = RectF {
            x: ((ancho - w) / 2.0).max(0.0),
            y: (alto - h - 18.0 * k).max(0.0),
            ancho: w,
            alto: h,
        };
        self.pastilla.set(Some(isla));
        sombra_isla(p, isla, h / 2.0, k);
        p.rellenar_redondeado(isla, h / 2.0, ISLA);
        p.texto(
            &texto,
            isla.x + 16.0 * k,
            isla.y + (h - th) / 2.0,
            TAM_TEXTO * k,
            TINTA,
        );
        p.icono(
            &material::KEYBOARD_ARROW_DOWN,
            RectF {
                x: isla.x + 16.0 * k + tw + 4.0 * k,
                y: isla.y + (h - icono) / 2.0,
                ancho: icono,
                alto: icono,
            },
            TINTA,
        );
    }

    /// **Un clic** en `(x, y)` de la ventana: `None` si no era de la pastilla
    /// ni del boton; `Some(None)` si era suyo pero no se eligio nada.
    /// `menu_en` es donde sale el menu (coordenadas del evento).
    #[allow(clippy::too_many_arguments)]
    pub fn pulsar(
        &self,
        x: f32,
        y: f32,
        menu_en: (i32, i32),
        escena: &Escena,
        efectiva: &Camara,
        escala_por_cien: u32,
        editable: bool,
        dueno: HWND,
    ) -> Option<Option<Accion>> {
        if let Some(r) = self.pastilla.get()
            && dentro(r, x, y)
        {
            return Some(self.menu(escena, menu_en, editable, dueno));
        }
        let k = crate::navegacion::escala_de(escala_por_cien);
        let ancho = ANCHO_BOTON.with(Cell::get);
        if editable
            && ancho > 0.0
            && caja_del_boton(escena, efectiva, ancho, k).is_some_and(|r| dentro(r, x, y))
        {
            return Some(Some(Accion::Anadir));
        }
        None
    }

    /// El menu de la pastilla (`MenuDeLaHoja` del movil).
    fn menu(
        &self,
        escena: &Escena,
        (x, y): (i32, i32),
        editable: bool,
        dueno: HWND,
    ) -> Option<Accion> {
        let (i, total) = self.dicho.get()?;
        let hojas = cuaderno::paginas(&escena.elementos);
        let id = hojas.get(i)?.id;
        let t = super::exportar::textos();
        let e = |id: u32, clave: &str| EntradaMenu {
            id,
            texto: t.t(clave),
        };
        let mut entradas = vec![
            e(1, "cuaderno-primera-hoja"),
            e(2, "cuaderno-ultima-hoja"),
            e(3, "cuaderno-encajar-hoja"),
        ];
        if editable {
            entradas.push(e(0, ""));
            entradas.push(e(4, "cuaderno-insertar-hoja"));
            entradas.push(e(5, "lienzo-hoja-papel"));
            if i > 0 {
                entradas.push(e(6, "lienzo-hoja-subir"));
            }
            if i + 1 < total {
                entradas.push(e(7, "lienzo-hoja-bajar"));
            }
            if total > 1 {
                entradas.push(e(8, "lienzo-hoja-quitar"));
            }
        }
        Some(
            match pindesk_shell::exportar::menu_emergente(dueno, x, y, &entradas)? {
                1 => Accion::IrA(0),
                2 => Accion::IrA(total.saturating_sub(1)),
                3 => Accion::Encajar(i),
                4 => Accion::Insertar(id),
                5 => Accion::Papel(id),
                6 => Accion::Mover(id, -1),
                7 => Accion::Mover(id, 1),
                8 => Accion::Quitar(id),
                _ => return None,
            },
        )
    }

    /// **Re Pag / Av Pag / Ctrl+Inicio / Ctrl+Fin**: a que hoja llevan.
    pub fn tecla(
        &self,
        vk: u32,
        ctrl: bool,
        escena: &Escena,
        efectiva: &Camara,
        ancho: f32,
        alto: f32,
    ) -> Option<Accion> {
        let (i, total) = hoja_actual(escena, efectiva, ancho, alto)?;
        destino_de_tecla(vk, ctrl, i, total).map(Accion::IrA)
    }
}

/// **«+ Añadir hoja»** bajo la ultima hoja, con la escena: se va con el
/// lienzo cuando se desplaza. `margen` es el colchon de la superficie.
pub(super) fn pintar_boton(
    p: &Pintor<'_>,
    escena: &Escena,
    efectiva: &Camara,
    margen: f32,
    escala_por_cien: u32,
    textos: &pindesk_store::Catalogo,
) {
    if !activo() {
        return;
    }
    let k = crate::navegacion::escala_de(escala_por_cien);
    let texto = textos.t("cuaderno-anadir-hoja");
    let (tw, th) = p.medir_texto(&texto, TAM_TEXTO * k);
    let icono = 18.0 * k;
    let ancho = 14.0 * k + icono + 6.0 * k + tw + 16.0 * k;
    ANCHO_BOTON.with(|a| a.set(ancho));
    let Some(r) = caja_del_boton(escena, efectiva, ancho, k) else {
        return;
    };
    p.desplazar(margen, margen);
    p.rellenar_redondeado(r, r.alto / 2.0, ISLA);
    p.trazar_redondeado(r, r.alto / 2.0, 1.0 * k, AZUL);
    p.icono(
        &material::ADD,
        RectF {
            x: r.x + 14.0 * k,
            y: r.y + (r.alto - icono) / 2.0,
            ancho: icono,
            alto: icono,
        },
        AZUL,
    );
    p.texto(
        &texto,
        r.x + 14.0 * k + icono + 6.0 * k,
        r.y + (r.alto - th) / 2.0,
        TAM_TEXTO * k,
        AZUL,
    );
}

/// La hoja a la que lleva una tecla desde la hoja `i` de `total`. Pura.
fn destino_de_tecla(vk: u32, ctrl: bool, i: usize, total: usize) -> Option<usize> {
    let ultima = total.checked_sub(1)?;
    const VK_REPAG: u32 = 0x21;
    const VK_AVPAG: u32 = 0x22;
    const VK_FIN: u32 = 0x23;
    const VK_INICIO: u32 = 0x24;
    match (vk, ctrl) {
        (VK_REPAG, _) => Some(i.saturating_sub(1)),
        (VK_AVPAG, _) => Some((i + 1).min(ultima)),
        (VK_INICIO, true) => Some(0),
        (VK_FIN, true) => Some(ultima),
        _ => None,
    }
}

/// **Hace lo pedido**: cambia la escena (con deshacer) y lleva la camara del
/// usuario (pixeles logicos; `ancho` y `alto` de la vista, logicos) adonde
/// toca. `true` si cambio el dibujo.
pub(super) fn aplicar(
    accion: Accion,
    escena: &mut Escena,
    camara: &mut Camara,
    ancho: f32,
    alto: f32,
) -> bool {
    let ir_a = |escena: &Escena, camara: &mut Camara, id: u64| {
        if let Some(h) = escena.buscar(id) {
            *camara = cuaderno::camara_en_la_hoja(h, camara, ancho);
        }
    };
    let id_de =
        |escena: &Escena, i: usize| cuaderno::paginas(&escena.elementos).get(i).map(|h| h.id);
    match accion {
        Accion::IrA(i) => {
            if let Some(id) = id_de(escena, i) {
                ir_a(escena, camara, id);
            }
            false
        }
        Accion::Encajar(i) => {
            if let Some(h) = id_de(escena, i).and_then(|id| escena.buscar(id)) {
                *camara = cuaderno::camara_hoja_entera(h, ancho, alto);
            }
            false
        }
        Accion::Anadir => {
            let (x0, y0, x1, y1) = camara.ventana(ancho, alto);
            let id = cuaderno::anadir_hoja(escena, Punto2::nuevo((x0 + x1) / 2.0, (y0 + y1) / 2.0));
            // Nace clavada como la anterior (`anadir_hoja`).
            ir_a(escena, camara, id);
            true
        }
        Accion::Insertar(id) => match cuaderno::insertar_hoja_debajo(escena, id) {
            Some(nueva) => {
                ir_a(escena, camara, nueva);
                true
            }
            None => false,
        },
        Accion::Papel(id) => cambiar_papel(escena, Some(id)),
        Accion::Mover(id, d) => {
            let hecho = cuaderno::mover_hoja(escena, id, d);
            if hecho {
                ir_a(escena, camara, id);
            }
            hecho
        }
        Accion::Quitar(id) => cuaderno::quitar_hoja(escena, id),
    }
}

/// **El papel de una hoja** con el selector (`ElegirPapel`): esta hoja o
/// todas, y el color del papel del lienzo. Un paso de deshacer.
///
/// Sin hoja (`None`: el boton de los ajustes de la barra de arriba, Android
/// 0.286), el de todas las hojas, sin preguntar a cuales: abre con el de la
/// primera.
pub(super) fn cambiar_papel(escena: &mut Escena, id: Option<u64>) -> bool {
    let paginas = cuaderno::paginas(&escena.elementos);
    let total = paginas.len();
    let de_la_hoja = id.or_else(|| paginas.first().map(|h| h.id));
    let inicial =
        cuaderno::papel_de_la_hoja(de_la_hoja.and_then(|i| escena.buscar(i)), escena.fondo);
    let Some((papel, solo)) = crate::elegir_papel::elegir(&crate::elegir_papel::Pedido {
        textos: super::exportar::textos(),
        inicial,
        con_alcance: id.is_some() && total > 1,
        crear: false,
    }) else {
        return false;
    };
    let abierto_aqui = escena.paso_abierto();
    escena.abrir_paso();
    let ids: Vec<u64> = id.into_iter().collect();
    let solo_esta = id.is_some() && (solo || total <= 1);
    let mut cambio = cuaderno::cambiar_papel(escena, &papel, solo_esta.then_some(&ids[..]));
    if let Some(c) = papel.color {
        cambio |= escena.poner_fondo(c);
    }
    if !abierto_aqui {
        escena.cerrar_paso();
    }
    cambio
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn re_pag_y_av_pag_pasan_de_hoja_sin_salirse() {
        assert_eq!(destino_de_tecla(0x22, false, 0, 3), Some(1));
        assert_eq!(destino_de_tecla(0x22, false, 2, 3), Some(2));
        assert_eq!(destino_de_tecla(0x21, false, 0, 3), Some(0));
        assert_eq!(destino_de_tecla(0x24, true, 2, 3), Some(0));
        assert_eq!(destino_de_tecla(0x23, true, 0, 3), Some(2));
        // Inicio y Fin sin Ctrl son del texto, no del cuaderno.
        assert_eq!(destino_de_tecla(0x24, false, 2, 3), None);
        assert_eq!(destino_de_tecla(0x22, false, 0, 0), None);
    }

    #[test]
    fn la_guarda_vuelve_a_lo_de_antes() {
        assert!(!activo());
        {
            let _g = en_cuaderno(true);
            assert!(activo());
        }
        assert!(!activo());
    }
}
