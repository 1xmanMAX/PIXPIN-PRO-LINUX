//! **La ventana del instalador**: pequena, pintada con Direct2D y
//! DirectWrite como el resto de PinDesk, de dia o de noche segun Windows.
//!
//! ```text
//!        [logo]
//!   Instalar PinDesk 0.23.0
//!  Capturas, pines, chat y lienzo...
//!  [x] Crear un acceso directo en el escritorio
//!        [ Instalar ]
//! ```
//!
//! Mientras trabaja, una barra de avance y el paso; al acabar, «Abrir
//! PinDesk» y «Cerrar»; si falla, el motivo en claro y «Reintentar». La de
//! desinstalar es la misma con su casilla «Borrar tambien mis datos».
//! El trabajo va en su hilo ([`crate::sistema`]); la ventana solo pinta.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_DRAW_TEXT_OPTIONS_NONE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES, D2D1_ROUNDED_RECT, D2D1CreateFactory,
    ID2D1Bitmap, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1SolidColorBrush,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL,
    DWRITE_FONT_WEIGHT, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_READING_DIRECTION_RIGHT_TO_LEFT, DWRITE_TEXT_ALIGNMENT,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_WORD_WRAPPING_WRAP,
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat,
};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetMonitorInfoW, InvalidateRect, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromWindow, PAINTSTRUCT,
};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeMedianCut,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VK_ESCAPE, VK_RETURN,
    VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    HICON, HTCLIENT, IDC_ARROW, IDC_HAND, IMAGE_ICON, LR_DEFAULTCOLOR, LoadCursorW, LoadImageW,
    MSG, PostMessageW, PostQuitMessage, RegisterClassExW, SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER,
    SetCursor, SetWindowPos, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WM_APP, WM_CLOSE,
    WM_DESTROY, WM_DPICHANGED, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT,
    WM_SETCURSOR, WM_SIZE, WNDCLASSEXW, WS_CAPTION, WS_MINIMIZEBOX, WS_OVERLAPPED, WS_SYSMENU,
};
use windows::core::{HSTRING, PCWSTR, w};

use crate::sistema::{self, Paso};
use crate::textos::Textos;

/// Lo que hace la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    Instalar,
    Desinstalar,
}

/// El hilo de trabajo avisa con este mensaje (lo nuevo esta en `Progreso`).
const WM_AVANCE: u32 = WM_APP + 1;
/// El icono de PinDesk: el recurso 1 del `.rc` de build.rs (`MAKEINTRESOURCE(1)`).
const ICONO: PCWSTR = PCWSTR(std::ptr::without_provenance(1));
/// `WM_MOUSELEAVE` (de `Win32_UI_Controls`, que no hace falta entera).
const WM_MOUSELEAVE: u32 = 0x02A3;

/// Medidas en DIP (a 96 ppp); se escalan con el DPI del monitor.
const ANCHO: f32 = 460.0;
const ALTO: f32 = 380.0;

#[derive(Debug, Clone, PartialEq)]
enum Fase {
    Inicio,
    Trabajando,
    Hecho,
    Fallo { texto: String, reintentar: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zona {
    Casilla,
    Primario,
    Secundario,
}

/// Lo que comparte el hilo de trabajo con la ventana.
#[derive(Default)]
struct Progreso {
    paso: Option<Paso>,
    avance: f32,
    /// Al acabar: la carpeta (instalar), o el fallo.
    fin: Option<Result<Option<PathBuf>, (String, bool)>>,
}

struct Colores {
    fondo: D2D1_COLOR_F,
    texto: D2D1_COLOR_F,
    tenue: D2D1_COLOR_F,
    acento: D2D1_COLOR_F,
    acento_encima: D2D1_COLOR_F,
    sobre_acento: D2D1_COLOR_F,
    boton: D2D1_COLOR_F,
    boton_encima: D2D1_COLOR_F,
    pista: D2D1_COLOR_F,
    error: D2D1_COLOR_F,
}

fn color(rgb: u32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((rgb >> 16) & 0xFF) as f32 / 255.0,
        g: ((rgb >> 8) & 0xFF) as f32 / 255.0,
        b: (rgb & 0xFF) as f32 / 255.0,
        a: 1.0,
    }
}

impl Colores {
    /// El azul del logo de PinDesk (herramientas/logo/pindesk-logo.svg).
    fn de(oscuro: bool) -> Colores {
        if oscuro {
            Colores {
                fondo: color(0x1E1F24),
                texto: color(0xECECEF),
                tenue: color(0xA4A7B0),
                acento: color(0x5B7CFF),
                acento_encima: color(0x7491FF),
                sobre_acento: color(0xFFFFFF),
                boton: color(0x2C2E35),
                boton_encima: color(0x383B44),
                pista: color(0x33363E),
                error: color(0xFF8A80),
            }
        } else {
            Colores {
                fondo: color(0xFFFFFF),
                texto: color(0x1B1B1F),
                tenue: color(0x5F6368),
                acento: color(0x2F5BFF),
                acento_encima: color(0x2348D6),
                sobre_acento: color(0xFFFFFF),
                boton: color(0xEEF1F8),
                boton_encima: color(0xE1E6F2),
                pista: color(0xE3E7F1),
                error: color(0xC62828),
            }
        }
    }
}

struct Formatos {
    titulo: IDWriteTextFormat,
    texto: IDWriteTextFormat,
    casilla: IDWriteTextFormat,
    boton: IDWriteTextFormat,
    pequeno: IDWriteTextFormat,
    marca: IDWriteTextFormat,
}

struct App {
    hwnd: HWND,
    modo: Modo,
    textos: Textos,
    fase: Fase,
    casilla: bool,
    encima: Option<Zona>,
    apretado: Option<Zona>,
    dest: Option<PathBuf>,
    progreso: Arc<Mutex<Progreso>>,
    dpi: f32,
    colores: Colores,
    d2d: ID2D1Factory,
    formatos: Formatos,
    destino: Option<(ID2D1HwndRenderTarget, ID2D1SolidColorBrush)>,
    logo: Option<ID2D1Bitmap>,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn rect(l: f32, t: f32, r: f32, b: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}

fn dentro(r: &D2D_RECT_F, x: f32, y: f32) -> bool {
    x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
}

/// Si Windows esta en modo oscuro para las apps.
fn modo_oscuro() -> bool {
    let mut v: u32 = 1;
    let mut cb = 4u32;
    // SAFETY: `v` y `cb` son propios y del tamano dicho.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut v as *mut u32).cast()),
            Some(&mut cb),
        )
    };
    r.is_ok() && v == 0
}

fn formato(
    dw: &IDWriteFactory,
    textos: &Textos,
    familia: &str,
    tam: f32,
    peso: DWRITE_FONT_WEIGHT,
    alineado: DWRITE_TEXT_ALIGNMENT,
) -> windows::core::Result<IDWriteTextFormat> {
    // SAFETY: las cadenas son HSTRING vivas durante la llamada.
    unsafe {
        let f = dw.CreateTextFormat(
            &HSTRING::from(familia),
            None,
            peso,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            tam,
            &HSTRING::from(textos.etiqueta()),
        )?;
        f.SetTextAlignment(alineado)?;
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
        f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
        if textos.de_derecha_a_izquierda() {
            f.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?;
        }
        Ok(f)
    }
}

fn formatos(textos: &Textos) -> windows::core::Result<Formatos> {
    // SAFETY: una fabrica compartida de DirectWrite.
    let dw: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
    let fuente = "Segoe UI";
    let centro = DWRITE_TEXT_ALIGNMENT_CENTER;
    let boton = formato(
        &dw,
        textos,
        fuente,
        14.0,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        centro,
    )?;
    // SAFETY: un formato propio recien creado.
    unsafe { boton.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)? };
    let casilla = formato(
        &dw,
        textos,
        fuente,
        13.0,
        DWRITE_FONT_WEIGHT_NORMAL,
        DWRITE_TEXT_ALIGNMENT_LEADING,
    )?;
    // SAFETY: igual.
    unsafe { casilla.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)? };
    let marca = formato(
        &dw,
        textos,
        "Segoe UI Symbol",
        13.0,
        DWRITE_FONT_WEIGHT_SEMI_BOLD,
        centro,
    )?;
    // SAFETY: igual.
    unsafe { marca.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)? };
    Ok(Formatos {
        titulo: formato(
            &dw,
            textos,
            fuente,
            21.0,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            centro,
        )?,
        texto: formato(&dw, textos, fuente, 13.5, DWRITE_FONT_WEIGHT_NORMAL, centro)?,
        casilla,
        boton,
        pequeno: formato(&dw, textos, fuente, 12.0, DWRITE_FONT_WEIGHT_NORMAL, centro)?,
        marca,
    })
}

/// El icono de PinDesk (el recurso 1 de este `.exe`) como mapa de Direct2D,
/// a `px` pixeles.
fn logo(destino: &ID2D1HwndRenderTarget, px: i32) -> Option<ID2D1Bitmap> {
    // SAFETY: el modulo de este proceso; el icono se pide al recurso 1 (el
    // del .rc de build.rs); COM esta iniciado en este hilo.
    unsafe {
        let modulo = GetModuleHandleW(None).ok()?;
        let h = LoadImageW(
            Some(modulo.into()),
            ICONO,
            IMAGE_ICON,
            px,
            px,
            LR_DEFAULTCOLOR,
        )
        .ok()?;
        let icono = HICON(h.0);
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let mapa = wic.CreateBitmapFromHICON(icono).ok()?;
        let _ = windows::Win32::UI::WindowsAndMessaging::DestroyIcon(icono);
        let conv = wic.CreateFormatConverter().ok()?;
        conv.Initialize(
            &mapa,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeMedianCut,
        )
        .ok()?;
        destino.CreateBitmapFromWicBitmap(&conv, None).ok()
    }
}

impl App {
    fn escala(&self) -> f32 {
        self.dpi / 96.0
    }

    fn rtl(&self) -> bool {
        self.textos.de_derecha_a_izquierda()
    }

    // ------------------------------------------------------------- el plano

    fn caja_casilla(&self) -> D2D_RECT_F {
        if self.rtl() {
            rect(ANCHO - 74.0, 229.0, ANCHO - 56.0, 247.0)
        } else {
            rect(56.0, 229.0, 74.0, 247.0)
        }
    }

    fn fila_casilla(&self) -> D2D_RECT_F {
        rect(48.0, 220.0, ANCHO - 48.0, 256.0)
    }

    fn texto_casilla(&self) -> D2D_RECT_F {
        if self.rtl() {
            rect(40.0, 220.0, ANCHO - 84.0, 256.0)
        } else {
            rect(84.0, 220.0, ANCHO - 40.0, 256.0)
        }
    }

    /// Los botones que hay ahora: (zona, rectangulo, texto, principal).
    fn botones(&self) -> Vec<(Zona, D2D_RECT_F, String)> {
        let t = &self.textos;
        let (y0, y1) = (304.0, 344.0);
        let uno = |z: Zona, texto: String| {
            vec![(
                z,
                rect(ANCHO / 2.0 - 100.0, y0, ANCHO / 2.0 + 100.0, y1),
                texto,
            )]
        };
        let dos = |p: String, s: String| {
            let (izq, der) = (
                rect(ANCHO / 2.0 - 176.0, y0, ANCHO / 2.0 - 6.0, y1),
                rect(ANCHO / 2.0 + 6.0, y0, ANCHO / 2.0 + 176.0, y1),
            );
            // El principal a la derecha (a la izquierda en arabe), como en
            // los dialogos de PinDesk.
            let (rp, rs) = if self.rtl() { (izq, der) } else { (der, izq) };
            vec![(Zona::Primario, rp, p), (Zona::Secundario, rs, s)]
        };
        match (&self.fase, self.modo) {
            (Fase::Inicio, Modo::Instalar) => uno(Zona::Primario, t.t("instalar")),
            (Fase::Inicio, Modo::Desinstalar) => uno(Zona::Primario, t.t("desinstalar")),
            (Fase::Trabajando, _) => Vec::new(),
            (Fase::Hecho, Modo::Instalar) => dos(t.t("abrir"), t.t("cerrar")),
            (Fase::Hecho, Modo::Desinstalar) => uno(Zona::Primario, t.t("cerrar")),
            (
                Fase::Fallo {
                    reintentar: true, ..
                },
                _,
            ) => dos(t.t("reintentar"), t.t("cerrar")),
            (Fase::Fallo { .. }, _) => uno(Zona::Secundario, t.t("cerrar")),
        }
    }

    fn zona_en(&self, x: f32, y: f32) -> Option<Zona> {
        if self.fase == Fase::Inicio && dentro(&self.fila_casilla(), x, y) {
            return Some(Zona::Casilla);
        }
        self.botones()
            .into_iter()
            .find(|(_, r, _)| dentro(r, x, y))
            .map(|(z, _, _)| z)
    }

    fn titulo_y_texto(&self) -> (String, String, bool) {
        let t = &self.textos;
        let v = [("version", crate::VERSION)];
        match (&self.fase, self.modo) {
            (Fase::Inicio | Fase::Trabajando, Modo::Instalar) => {
                (t.con("titulo", &v), t.t("subtitulo"), false)
            }
            (Fase::Inicio | Fase::Trabajando, Modo::Desinstalar) => {
                (t.t("desinstalar-titulo"), t.t("desinstalar-detalle"), false)
            }
            (Fase::Hecho, Modo::Instalar) => (t.con("listo", &v), t.t("listo-detalle"), false),
            (Fase::Hecho, Modo::Desinstalar) => (
                t.t("desinstalado"),
                if self.casilla {
                    t.t("desinstalado-datos")
                } else {
                    t.t("desinstalado-detalle")
                },
                false,
            ),
            (Fase::Fallo { texto, .. }, Modo::Instalar) => (t.t("fallo"), texto.clone(), true),
            (Fase::Fallo { texto, .. }, Modo::Desinstalar) => {
                (t.t("fallo-desinstalar"), texto.clone(), true)
            }
        }
    }

    // ------------------------------------------------------------- pintar

    fn crear_destino(&mut self) -> windows::core::Result<()> {
        if self.destino.is_some() {
            return Ok(());
        }
        let mut r = RECT::default();
        // SAFETY: la ventana es nuestra y `r` es propio.
        unsafe { windows::Win32::UI::WindowsAndMessaging::GetClientRect(self.hwnd, &mut r)? };
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: self.dpi,
            dpiY: self.dpi,
            ..Default::default()
        };
        let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
            hwnd: self.hwnd,
            pixelSize: D2D_SIZE_U {
                width: (r.right - r.left).max(1) as u32,
                height: (r.bottom - r.top).max(1) as u32,
            },
            presentOptions: D2D1_PRESENT_OPTIONS_NONE,
        };
        // SAFETY: estructuras propias, vivas durante la llamada.
        let destino = unsafe { self.d2d.CreateHwndRenderTarget(&props, &hwnd_props)? };
        // SAFETY: un color propio.
        let pincel = unsafe { destino.CreateSolidColorBrush(&self.colores.texto, None)? };
        self.logo = logo(&destino, (72.0 * self.escala()).round() as i32);
        self.destino = Some((destino, pincel));
        Ok(())
    }

    fn pintar(&mut self) {
        if self.crear_destino().is_err() {
            return;
        }
        let Some((d, p)) = self.destino.clone() else {
            return;
        };
        let c = &self.colores;
        let texto = |s: &str, f: &IDWriteTextFormat, r: D2D_RECT_F, col: &D2D1_COLOR_F| {
            let w: Vec<u16> = s.encode_utf16().collect();
            // SAFETY: el destino esta entre BeginDraw y EndDraw; todo vive
            // durante la llamada.
            unsafe {
                p.SetColor(col);
                d.DrawText(
                    &w,
                    f,
                    &r,
                    &p,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
        };
        let relleno = |r: D2D_RECT_F, radio: f32, col: &D2D1_COLOR_F| {
            let rr = D2D1_ROUNDED_RECT {
                rect: r,
                radiusX: radio,
                radiusY: radio,
            };
            // SAFETY: igual.
            unsafe {
                p.SetColor(col);
                d.FillRoundedRectangle(&rr, &p);
            }
        };
        // SAFETY: el destino es nuestro; entre BeginDraw y EndDraw.
        unsafe {
            d.BeginDraw();
            d.Clear(Some(&c.fondo));
        }
        // El logo.
        let cx = ANCHO / 2.0;
        if let Some(l) = &self.logo {
            // SAFETY: igual.
            unsafe {
                d.DrawBitmap(
                    l,
                    Some(&rect(cx - 36.0, 28.0, cx + 36.0, 100.0)),
                    1.0,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
            }
        } else {
            relleno(rect(cx - 36.0, 28.0, cx + 36.0, 100.0), 18.0, &c.acento);
            texto(
                "P",
                &self.formatos.titulo,
                rect(cx - 36.0, 44.0, cx + 36.0, 100.0),
                &c.sobre_acento,
            );
        }
        let (titulo, detalle, es_error) = self.titulo_y_texto();
        texto(
            &titulo,
            &self.formatos.titulo,
            rect(24.0, 112.0, ANCHO - 24.0, 148.0),
            &c.texto,
        );
        texto(
            &detalle,
            &self.formatos.texto,
            rect(36.0, 152.0, ANCHO - 36.0, 218.0),
            if es_error { &c.error } else { &c.tenue },
        );
        match &self.fase {
            Fase::Inicio => {
                let caja = self.caja_casilla();
                let encima = self.encima == Some(Zona::Casilla);
                if self.casilla {
                    relleno(caja, 4.0, if encima { &c.acento_encima } else { &c.acento });
                    texto("\u{2713}", &self.formatos.marca, caja, &c.sobre_acento);
                } else {
                    let borde = rect(
                        caja.left - 1.5,
                        caja.top - 1.5,
                        caja.right + 1.5,
                        caja.bottom + 1.5,
                    );
                    relleno(borde, 5.0, if encima { &c.acento } else { &c.tenue });
                    relleno(caja, 3.5, &c.fondo);
                }
                let clave = match self.modo {
                    Modo::Instalar => "escritorio",
                    Modo::Desinstalar => "borrar-datos",
                };
                texto(
                    &self.textos.t(clave),
                    &self.formatos.casilla,
                    self.texto_casilla(),
                    &c.texto,
                );
            }
            Fase::Trabajando => {
                let (paso, avance) = self
                    .progreso
                    .lock()
                    .map(|p| (p.paso, p.avance))
                    .unwrap_or((None, 0.0));
                let pista = rect(70.0, 248.0, ANCHO - 70.0, 254.0);
                relleno(pista, 3.0, &c.pista);
                let ancho = (pista.right - pista.left) * avance.clamp(0.02, 1.0);
                let lleno = if self.rtl() {
                    rect(pista.right - ancho, pista.top, pista.right, pista.bottom)
                } else {
                    rect(pista.left, pista.top, pista.left + ancho, pista.bottom)
                };
                relleno(lleno, 3.0, &c.acento);
                if let Some(paso) = paso {
                    texto(
                        &self.textos.t(paso.clave()),
                        &self.formatos.pequeno,
                        rect(36.0, 262.0, ANCHO - 36.0, 284.0),
                        &c.tenue,
                    );
                }
            }
            Fase::Hecho | Fase::Fallo { .. } => {}
        }
        for (zona, r, etiqueta) in self.botones() {
            let encima = self.encima == Some(zona);
            let principal = zona == Zona::Primario;
            let (fondo, letra) = match (principal, encima) {
                (true, false) => (&c.acento, &c.sobre_acento),
                (true, true) => (&c.acento_encima, &c.sobre_acento),
                (false, false) => (&c.boton, &c.texto),
                (false, true) => (&c.boton_encima, &c.texto),
            };
            relleno(r, 10.0, fondo);
            texto(&etiqueta, &self.formatos.boton, r, letra);
        }
        // SAFETY: cierra el BeginDraw de arriba.
        let r = unsafe { d.EndDraw(None, None) };
        if r.is_err() {
            // La grafica se perdio (D2DERR_RECREATE_TARGET): se rehace en
            // el proximo WM_PAINT.
            self.destino = None;
            self.logo = None;
        }
    }

    fn repintar(&self) {
        // SAFETY: la ventana es nuestra.
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    // ------------------------------------------------------------- actuar

    fn empezar(&mut self) {
        self.fase = Fase::Trabajando;
        self.encima = None;
        *self.progreso.lock().unwrap_or_else(|e| e.into_inner()) = Progreso::default();
        let progreso = self.progreso.clone();
        let hwnd = self.hwnd.0 as isize;
        let modo = self.modo;
        let casilla = self.casilla;
        let textos = self.textos;
        let avisar = move || {
            // SAFETY: un mensaje sin punteros a nuestra ventana (si ya no
            // esta, PostMessage falla y no pasa nada).
            unsafe {
                let _ = PostMessageW(Some(HWND(hwnd as *mut _)), WM_AVANCE, WPARAM(0), LPARAM(0));
            }
        };
        let lanzado = std::thread::Builder::new()
            .name("instalar".into())
            .spawn(move || {
                let mut ultimo = (None, -1.0f32);
                let mut avance = |paso: Paso, f: f32| {
                    if ultimo.0 == Some(paso) && (f - ultimo.1).abs() < 0.005 {
                        return;
                    }
                    ultimo = (Some(paso), f);
                    if let Ok(mut p) = progreso.lock() {
                        p.paso = Some(paso);
                        p.avance = f;
                    }
                    avisar();
                };
                let fin = match modo {
                    Modo::Instalar => {
                        sistema::instalar(crate::CARGA, Some(casilla), &textos, &mut avance)
                            .map(Some)
                            .map_err(|e| {
                                crate::apuntar(&format!("fallo al instalar: {e}"));
                                let reintentar = !matches!(
                                    e,
                                    sistema::Fallo::SinCarga | sistema::Fallo::Rota(_)
                                );
                                (e.texto(&textos), reintentar)
                            })
                    }
                    Modo::Desinstalar => sistema::desinstalar(casilla, &mut avance)
                        .map(|()| None)
                        .map_err(|e| (e, true)),
                };
                if let Ok(mut p) = progreso.lock() {
                    p.fin = Some(fin);
                }
                avisar();
            });
        if let Err(e) = lanzado {
            self.fase = Fase::Fallo {
                texto: e.to_string(),
                reintentar: true,
            };
        }
        self.repintar();
    }

    fn al_avanzar(&mut self) {
        let fin = self.progreso.lock().ok().and_then(|mut p| p.fin.take());
        match fin {
            Some(Ok(dest)) => {
                self.dest = dest;
                self.fase = Fase::Hecho;
            }
            Some(Err((texto, reintentar))) => {
                self.fase = Fase::Fallo {
                    texto: corto(&texto),
                    reintentar,
                }
            }
            None => {}
        }
        self.repintar();
    }

    /// Pulsar una zona. Devuelve si hay que cerrar la ventana.
    fn pulsar(&mut self, zona: Zona) -> bool {
        match (zona, &self.fase) {
            (Zona::Casilla, Fase::Inicio) => {
                self.casilla = !self.casilla;
                self.repintar();
                false
            }
            (Zona::Primario, Fase::Inicio) => {
                self.empezar();
                false
            }
            (Zona::Primario, Fase::Hecho) => {
                if self.modo == Modo::Instalar
                    && let Some(d) = &self.dest
                {
                    sistema::abrir_pindesk(d);
                }
                true
            }
            (
                Zona::Primario,
                Fase::Fallo {
                    reintentar: true, ..
                },
            ) => {
                self.empezar();
                false
            }
            (Zona::Secundario, Fase::Hecho | Fase::Fallo { .. }) => true,
            _ => false,
        }
    }

    fn puede_cerrar(&self) -> bool {
        self.fase != Fase::Trabajando
    }
}

/// Lo que cabe debajo del titulo: tres lineas y unos 260 caracteres (lo
/// entero queda en `%TEMP%\PinDesk-instalador.log`).
fn corto(texto: &str) -> String {
    let lineas: Vec<&str> = texto.lines().take(3).collect();
    let mut s = lineas.join("\n");
    if s.chars().count() > 260 {
        s = s.chars().take(259).collect::<String>() + "…";
    } else if texto.lines().count() > 3 {
        s.push('…');
    }
    s
}

fn con_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.try_borrow_mut().ok()?.as_mut().map(f))
}

fn punto(lparam: LPARAM, escala: f32) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as u16 as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as u16 as i16 as f32;
    (x / escala, y / escala)
}

extern "system" fn procedimiento(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let cerrar = |hwnd: HWND| {
        // SAFETY: la ventana es nuestra.
        unsafe {
            let _ = DestroyWindow(hwnd);
        }
    };
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            // SAFETY: el par BeginPaint/EndPaint de un WM_PAINT.
            unsafe { BeginPaint(hwnd, &mut ps) };
            con_app(|a| a.pintar());
            // SAFETY: igual.
            unsafe {
                let _ = EndPaint(hwnd, &ps);
            }
            return LRESULT(0);
        }
        WM_SIZE => {
            let ancho = (lparam.0 & 0xFFFF) as u32;
            let alto = ((lparam.0 >> 16) & 0xFFFF) as u32;
            con_app(|a| {
                if let Some((d, _)) = &a.destino {
                    // SAFETY: un tamano propio.
                    let _ = unsafe {
                        d.Resize(&D2D_SIZE_U {
                            width: ancho.max(1),
                            height: alto.max(1),
                        })
                    };
                }
            });
            return LRESULT(0);
        }
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xFFFF) as f32;
            con_app(|a| {
                a.dpi = dpi;
                a.destino = None;
                a.logo = None;
            });
            // SAFETY: Windows manda en lparam el rectangulo propuesto.
            unsafe {
                let r = &*(lparam.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            con_app(|a| a.repintar());
            return LRESULT(0);
        }
        WM_MOUSEMOVE => {
            con_app(|a| {
                let (x, y) = punto(lparam, a.escala());
                let z = a.zona_en(x, y);
                if z != a.encima {
                    a.encima = z;
                    a.repintar();
                }
                let mut t = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                // SAFETY: estructura propia.
                let _ = unsafe { TrackMouseEvent(&mut t) };
            });
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            con_app(|a| {
                if a.encima.take().is_some() {
                    a.repintar();
                }
            });
            return LRESULT(0);
        }
        WM_SETCURSOR if (lparam.0 & 0xFFFF) as u32 == HTCLIENT => {
            let mano = con_app(|a| a.encima.is_some()).unwrap_or(false);
            // SAFETY: cursores del sistema.
            unsafe {
                if let Ok(c) = LoadCursorW(None, if mano { IDC_HAND } else { IDC_ARROW }) {
                    SetCursor(Some(c));
                }
            }
            return LRESULT(1);
        }
        WM_LBUTTONDOWN => {
            con_app(|a| {
                let (x, y) = punto(lparam, a.escala());
                a.apretado = a.zona_en(x, y);
            });
            // SAFETY: la ventana es nuestra.
            unsafe { SetCapture(hwnd) };
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            // SAFETY: suelta la captura de arriba.
            unsafe {
                let _ = ReleaseCapture();
            }
            let cierra = con_app(|a| {
                let (x, y) = punto(lparam, a.escala());
                let z = a.zona_en(x, y);
                match (a.apretado.take(), z) {
                    (Some(p), Some(z)) if p == z => a.pulsar(z),
                    _ => false,
                }
            });
            if cierra == Some(true) {
                cerrar(hwnd);
            }
            return LRESULT(0);
        }
        WM_KEYDOWN => {
            let tecla = wparam.0 as u16;
            let cierra = con_app(|a| {
                if tecla == VK_RETURN.0 {
                    let primero = a.botones().first().map(|b| b.0);
                    primero.is_some_and(|z| a.pulsar(z))
                } else if tecla == VK_SPACE.0 && a.fase == Fase::Inicio {
                    a.pulsar(Zona::Casilla)
                } else {
                    tecla == VK_ESCAPE.0 && a.puede_cerrar()
                }
            });
            if cierra == Some(true) {
                cerrar(hwnd);
            }
            return LRESULT(0);
        }
        WM_AVANCE => {
            con_app(|a| a.al_avanzar());
            return LRESULT(0);
        }
        WM_CLOSE => {
            // Mientras trabaja no se cierra: dejaria la instalacion a medias.
            if con_app(|a| a.puede_cerrar()).unwrap_or(true) {
                cerrar(hwnd);
            }
            return LRESULT(0);
        }
        WM_DESTROY => {
            // SAFETY: sin punteros.
            unsafe { PostQuitMessage(0) };
            return LRESULT(0);
        }
        _ => {}
    }
    // SAFETY: lo demas, al procedimiento por defecto.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

/// Coloca la ventana en el centro del monitor, a su tamano para su DPI.
fn colocar(hwnd: HWND, estilo: windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE) -> f32 {
    // SAFETY: la ventana es nuestra; las estructuras, propias.
    unsafe {
        let dpi = GetDpiForWindow(hwnd).max(96);
        let esc = dpi as f32 / 96.0;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: (ANCHO * esc).round() as i32,
            bottom: (ALTO * esc).round() as i32,
        };
        let _ = AdjustWindowRectExForDpi(&mut r, estilo, false, WINDOW_EX_STYLE(0), dpi);
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let (x, y) = if GetMonitorInfoW(monitor, &mut mi).as_bool() {
            let t = mi.rcWork;
            (
                t.left + ((t.right - t.left) - w) / 2,
                t.top + ((t.bottom - t.top) - h) / 2,
            )
        } else {
            (CW_USEDEFAULT, CW_USEDEFAULT)
        };
        let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        dpi as f32
    }
}

/// **Abre la ventana** y espera a que se cierre. Devuelve el codigo de
/// salida (0 si acabo bien).
pub fn ejecutar(modo: Modo, textos: Textos) -> i32 {
    sistema::iniciar_com();
    let casilla = match modo {
        // El acceso del escritorio: marcado la primera vez, y despues como
        // lo dejo la persona.
        Modo::Instalar => !sistema::ya_instalada() || sistema::hay_acceso_en_el_escritorio(),
        Modo::Desinstalar => false,
    };
    let estilo = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let titulo = HSTRING::from(match modo {
        Modo::Instalar => textos.con("titulo", &[("version", crate::VERSION)]),
        Modo::Desinstalar => textos.t("desinstalar-titulo"),
    });
    // SAFETY: la clase y la ventana son nuestras; las cadenas, estaticas o
    // HSTRING vivas durante las llamadas.
    let hwnd = unsafe {
        let Ok(modulo) = GetModuleHandleW(None) else {
            return 1;
        };
        let icono = LoadImageW(
            Some(modulo.into()),
            ICONO,
            IMAGE_ICON,
            0,
            0,
            windows::Win32::UI::WindowsAndMessaging::LR_DEFAULTSIZE,
        )
        .ok()
        .map(|h| HICON(h.0));
        let clase = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedimiento),
            hInstance: modulo.into(),
            hIcon: icono.unwrap_or_default(),
            hIconSm: icono.unwrap_or_default(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: w!("PinDeskInstalador"),
            ..Default::default()
        };
        RegisterClassExW(&clase);
        match CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("PinDeskInstalador"),
            &titulo,
            estilo,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            480,
            400,
            None,
            None,
            Some(modulo.into()),
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                crate::apuntar(&format!("sin ventana: {e}"));
                return 1;
            }
        }
    };
    let oscuro = modo_oscuro();
    if oscuro {
        let si: i32 = 1;
        // SAFETY: un BOOL propio de 4 bytes.
        let _ = unsafe {
            DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                (&si as *const i32).cast(),
                4,
            )
        };
    }
    let dpi = colocar(hwnd, estilo);
    // SAFETY: una fabrica propia de un solo hilo (la ventana).
    let d2d: windows::core::Result<ID2D1Factory> =
        unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) };
    let (Ok(d2d), Ok(formatos)) = (d2d, formatos(&textos)) else {
        crate::apuntar("sin Direct2D o DirectWrite");
        return 1;
    };
    APP.with(|a| {
        *a.borrow_mut() = Some(App {
            hwnd,
            modo,
            textos,
            fase: Fase::Inicio,
            casilla,
            encima: None,
            apretado: None,
            dest: None,
            progreso: Arc::new(Mutex::new(Progreso::default())),
            dpi,
            colores: Colores::de(oscuro),
            d2d,
            formatos,
            destino: None,
            logo: None,
        })
    });
    // Sin carga, se dice ya (sin hacer pulsar «Instalar» para nada).
    if modo == Modo::Instalar && crate::carga::indice(crate::CARGA).is_err() {
        con_app(|a| {
            a.fase = Fase::Fallo {
                texto: textos.t("fallo-sin-carga"),
                reintentar: false,
            };
        });
    }
    // SAFETY: la ventana es nuestra.
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOW);
    }
    let mut m = MSG::default();
    // SAFETY: el bucle de mensajes de este hilo.
    unsafe {
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    let codigo = APP.with(|a| match a.borrow().as_ref().map(|a| &a.fase) {
        Some(Fase::Hecho) => 0,
        Some(Fase::Fallo { .. }) => 2,
        _ => 3, // Cerrada sin hacer nada.
    });
    APP.with(|a| a.borrow_mut().take());
    codigo
}
