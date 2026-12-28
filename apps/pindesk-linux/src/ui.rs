//! **La base de las ventanas con interfaz**: el panel de la bandeja, la
//! galeria y la ventana de proyectos. Se pintan con el mismo `Pintor` de
//! `pindesk-render` que Windows (aqui en la CPU, con tiny-skia), con los
//! colores del rediseno v2 de Windows, y se manejan igual: cada pantalla
//! pinta, apunta donde quedo cada cosa que se puede pulsar ([`Zonas`]) y
//! responde al raton y al teclado con una [`Respuesta`].
//!
//! Las miniaturas se leen y se achican en otro hilo ([`Miniaturas`]): abrir
//! la galeria con cien capturas no espera a ninguna.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};

use pindesk_render::icono::Icono;
use pindesk_render::{Color, EstiloTexto, Mapa, MotorRender, Pintor, RectF, Tramo};

use crate::orden::Orden;

/// Un color de `0xRRGGBB`.
pub const fn rgb(c: u32) -> Color {
    Color {
        r: ((c >> 16) & 0xff) as f32 / 255.0,
        g: ((c >> 8) & 0xff) as f32 / 255.0,
        b: (c & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

/// Lo mismo con transparencia.
pub const fn rgba(c: u32, a: f32) -> Color {
    let mut k = rgb(c);
    k.a = a;
    k
}

/// Los colores del tema oscuro v2 de PinDesk para Windows.
pub mod tema {
    use super::{rgb, rgba};
    use pindesk_render::Color;

    pub const FONDO: u32 = 0x1c1c1e;
    pub const FONDO_C: Color = rgb(FONDO);
    pub const PANEL: Color = rgb(0x232325);
    pub const TARJETA: Color = rgb(0x2c2c2e);
    pub const TARJETA_ENCIMA: Color = rgb(0x3a3a3c);
    pub const BORDE: Color = rgba(0xffffff, 0.08);
    pub const TEXTO: Color = rgb(0xf2f2f7);
    pub const TEXTO_2: Color = rgb(0x98989f);
    pub const TEXTO_3: Color = rgb(0x6c6c70);
    pub const ACENTO: Color = rgb(0x0a84ff);
    pub const ACENTO_ENCIMA: Color = rgb(0x2b95ff);
    pub const ROJO: Color = rgb(0xff453a);
    pub const VERDE: Color = rgb(0x30d158);
}

/// Lo que pide una pantalla tras un evento.
#[derive(Debug, Clone, PartialEq)]
pub enum Respuesta {
    Nada,
    Repintar,
    /// Cerrar esta ventana.
    Cerrar,
    /// Una orden para la app (capturar, abrir un pin...).
    Hacer(Orden),
    /// La orden, y cerrar esta ventana (el panel, tras elegir).
    HacerYCerrar(Orden),
    /// Copiar una imagen del disco al portapapeles.
    CopiarImagen(PathBuf),
    /// Copiar un texto.
    CopiarTexto(String),
    /// Mandar la imagen del portapapeles al chat del proyecto (id).
    PegarEnChat(String),
    /// Un aviso corto del escritorio.
    Avisar(String, String),
    /// Elegir archivos (el dialogo del escritorio) para el chat (id).
    ElegirArchivo(String),
    /// Abrir un fichero con su programa (`xdg-open`).
    AbrirFuera(PathBuf),
    /// Mover la ventana con el raton (la barra de titulo propia).
    ArrastrarVentana,
    Minimizar,
    /// Maximizar, o devolverla a su tamano si ya lo esta.
    Maximizar,
    /// Que todas las ventanas vuelvan a leer (un ajuste o un mensaje nuevo).
    RefrescarTodo,
}

/// Las teclas que entienden las pantallas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tecla {
    Esc,
    Intro,
    Arriba,
    Abajo,
    Izquierda,
    Derecha,
    Borrar,
    Supr,
    AvPag,
    RePag,
    Inicio,
    Fin,
    /// Lo que se escribe (ya con mayusculas, acentos...).
    Texto(String),
}

/// Una ventana con interfaz.
pub trait Pantalla {
    /// El color de fondo (`0xRRGGBB`), para lo que no se pinte.
    fn fondo(&self) -> u32 {
        tema::FONDO
    }
    /// Pinta todo en `ancho` x `alto` (pixeles logicos).
    fn pintar(&mut self, p: &Pintor, cx: &mut Contexto, ancho: f32, alto: f32);
    fn raton(&mut self, _x: f32, _y: f32) -> Respuesta {
        Respuesta::Nada
    }
    /// El raton salio de la ventana.
    fn fuera(&mut self) -> Respuesta {
        Respuesta::Nada
    }
    /// Un boton pulsado (`derecho` o izquierdo) en `x`, `y`.
    fn pulsar(&mut self, _x: f32, _y: f32, _derecho: bool) -> Respuesta {
        Respuesta::Nada
    }
    /// El boton soltado (para lo que se arrastra: el lapiz del lienzo).
    fn soltar(&mut self, _x: f32, _y: f32) -> Respuesta {
        Respuesta::Nada
    }
    fn rueda(&mut self, _pasos: f32) -> Respuesta {
        Respuesta::Nada
    }
    /// La rueda de lado (o el panel tactil en horizontal).
    fn rueda_lado(&mut self, _pasos: f32) -> Respuesta {
        Respuesta::Nada
    }
    /// Archivos que llegan de fuera para una base de la Mesa.
    /// Abrir el chat `chat` de una base en la Mesa, en `codigo` (una vista
    /// `vista:<id>` o una fila). `false`: esta pantalla no tiene Mesa.
    fn abrir_base(&mut self, _chat: &str, _codigo: Option<&str>) -> bool {
        false
    }
    fn a_una_base(&mut self, _rutas: Vec<PathBuf>) -> bool {
        false
    }
    fn tecla(&mut self, _t: Tecla, _ctrl: bool) -> Respuesta {
        Respuesta::Nada
    }
    /// Un fichero soltado encima.
    fn soltado(&mut self, _ruta: PathBuf) -> Respuesta {
        Respuesta::Nada
    }
    /// Se cierra si pierde el foco (el panel de la bandeja).
    fn efimera(&self) -> bool {
        false
    }
    /// Algo cambio fuera (una captura nueva, un mensaje): volver a leer.
    fn refrescar(&mut self) {}
    /// Pinta su propia barra de titulo (sin el marco del escritorio): la
    /// app se encarga de los bordes para cambiar el tamano.
    fn marco_propio(&self) -> bool {
        false
    }
    /// La opacidad que pide su ventana (la pestana del borde: la mitad en
    /// reposo). `None`: la de siempre.
    fn opacidad(&self) -> Option<f32> {
        None
    }
    /// Quiere repintarse solo cada poco (el reloj de una grabacion).
    fn latido(&self) -> bool {
        false
    }
    /// Para las pruebas y el depurado: que pantalla es.
    fn nombre(&self) -> &'static str;
}

/// Donde quedo pintada cada cosa que se puede pulsar, en el ultimo pintado.
#[derive(Debug)]
pub struct Zonas<T: Copy> {
    v: Vec<(RectF, T)>,
}

impl<T: Copy> Default for Zonas<T> {
    fn default() -> Self {
        Zonas { v: Vec::new() }
    }
}

impl<T: Copy> Zonas<T> {
    pub fn limpiar(&mut self) {
        self.v.clear();
    }
    pub fn poner(&mut self, r: RectF, que: T) {
        self.v.push((r, que));
    }
    /// Deja solo lo que cae dentro de `r`, cortado a `r` (lo que se
    /// desplazo fuera de la vista no se pulsa).
    pub fn recortar(&mut self, r: RectF) {
        self.v.retain_mut(|(z, _)| {
            let x0 = z.x.max(r.x);
            let y0 = z.y.max(r.y);
            let x1 = (z.x + z.ancho).min(r.x + r.ancho);
            let y1 = (z.y + z.alto).min(r.y + r.alto);
            *z = caja(x0, y0, x1 - x0, y1 - y0);
            x1 > x0 && y1 > y0
        });
    }

    /// La de mas arriba (la ultima pintada) bajo `x`, `y`.
    pub fn en(&self, x: f32, y: f32) -> Option<T> {
        self.v
            .iter()
            .rev()
            .find(|(r, _)| dentro(r, x, y))
            .map(|(_, t)| *t)
    }
}

pub fn dentro(r: &RectF, x: f32, y: f32) -> bool {
    x >= r.x && y >= r.y && x < r.x + r.ancho && y < r.y + r.alto
}

pub const fn caja(x: f32, y: f32, ancho: f32, alto: f32) -> RectF {
    RectF { x, y, ancho, alto }
}

/// Lo que comparten todas las pantallas al pintar.
pub struct Contexto {
    pub miniaturas: Miniaturas,
}

// ---- Dibujos de siempre -------------------------------------------------

/// Texto en negrita en una linea.
pub fn negrita(p: &Pintor, t: &str, x: f32, y: f32, tam: f32, color: Color) {
    let largo = t.encode_utf16().count() as u32;
    p.parrafo(
        t,
        x,
        y,
        tam,
        10_000.0,
        &[Tramo {
            inicio: 0,
            longitud: largo,
            estilo: EstiloTexto {
                negrita: true,
                ..Default::default()
            },
        }],
        color,
    );
}

/// Texto centrado en vertical en `r`, desde su izquierda (con `...` si no
/// cabe).
pub fn texto_en(p: &Pintor, t: &str, r: RectF, tam: f32, color: Color) {
    let (_, alto) = p.medir_texto("Ag", tam);
    p.texto_linea(t, r.x, r.y + (r.alto - alto) / 2.0, tam, r.ancho, color);
}

/// Texto centrado del todo en `r`.
pub fn centrado(p: &Pintor, t: &str, r: RectF, tam: f32, color: Color) {
    let (ancho, alto) = p.medir_texto(t, tam);
    p.texto(
        t,
        r.x + (r.ancho - ancho) / 2.0,
        r.y + (r.alto - alto) / 2.0,
        tam,
        color,
    );
}

/// Un icono de Material de `lado` centrado en `r`.
pub fn icono_en(p: &Pintor, i: &Icono, r: RectF, lado: f32, color: Color) {
    p.icono(
        i,
        caja(
            r.x + (r.ancho - lado) / 2.0,
            r.y + (r.alto - lado) / 2.0,
            lado,
            lado,
        ),
        color,
    );
}

/// Una tecla dibujada (`Ctrl Alt X`), con su borde; devuelve su ancho.
pub fn tecla(p: &Pintor, t: &str, x: f32, centro_y: f32, tam: f32, claro: bool) -> f32 {
    let (ancho, alto) = p.medir_texto(t, tam);
    let r = caja(x, centro_y - (alto + 6.0) / 2.0, ancho + 12.0, alto + 6.0);
    let (fondo, borde, letra) = if claro {
        (rgba(0xffffff, 0.18), rgba(0xffffff, 0.35), rgb(0xffffff))
    } else {
        (rgba(0xffffff, 0.06), tema::BORDE, tema::TEXTO_2)
    };
    p.rellenar_redondeado(r, 5.0, fondo);
    p.trazar_redondeado(r, 5.0, 1.0, borde);
    p.texto(t, x + 6.0, r.y + 3.0, tam, letra);
    r.ancho
}

/// Un campo de texto con lupa: lo escrito o, vacio, la pista.
pub fn campo(p: &Pintor, r: RectF, escrito: &str, pista: &str, foco: bool, lupa: bool) {
    p.rellenar_redondeado(r, 10.0, tema::TARJETA);
    p.trazar_redondeado(
        r,
        10.0,
        if foco { 1.5 } else { 1.0 },
        if foco { tema::ACENTO } else { tema::BORDE },
    );
    let mut x = r.x + 14.0;
    if lupa {
        icono_en(
            p,
            &pindesk_render::icono::material::SEARCH,
            caja(r.x + 8.0, r.y, 24.0, r.alto),
            18.0,
            tema::TEXTO_2,
        );
        x = r.x + 38.0;
    }
    let dentro = caja(x, r.y, r.ancho - (x - r.x) - 10.0, r.alto);
    if escrito.is_empty() {
        texto_en(p, pista, dentro, 14.0, tema::TEXTO_3);
        if foco {
            p.rellenar(caja(x, r.y + r.alto / 2.0 - 9.0, 1.5, 18.0), tema::TEXTO);
        }
    } else {
        texto_en(p, escrito, dentro, 14.0, tema::TEXTO);
        if foco {
            let (ancho, _) = p.medir_texto(escrito, 14.0);
            let cx = (x + ancho + 1.0).min(dentro.x + dentro.ancho);
            p.rellenar(caja(cx, r.y + r.alto / 2.0 - 9.0, 1.5, 18.0), tema::TEXTO);
        }
    }
}

/// `m` cubriendo `r` (recortada por el centro), con esquinas de `radio`.
pub fn imagen_cubriendo(p: &Pintor, m: &Mapa, r: RectF, radio: f32) {
    let (w, h) = m.tamano();
    let (w, h) = (w as f32, h as f32);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let escala = (r.ancho / w).max(r.alto / h);
    let (fw, fh) = (r.ancho / escala, r.alto / escala);
    let fuente = caja((w - fw) / 2.0, (h - fh) / 2.0, fw, fh);
    let recorta = radio > 0.0 && p.empujar_recorte_redondeado(r, radio);
    p.bitmap(m, r, Some(fuente), false);
    if recorta {
        p.soltar_recorte_redondeado();
    }
}

/// El logo de PinDesk: el cuadrado azul con la «P».
pub fn logo(p: &Pintor, r: RectF) {
    // El logo de Windows y Android, el mismo dibujo (`icono::logo`): el
    // degradado turquesa, azul y violeta con la «P» y su punto (o la ciudad
    // si es grande).
    p.logo_pindesk(r);
}

/// Las iniciales de un nombre: `Casa Lima` → `CL`.
pub fn iniciales(nombre: &str) -> String {
    let mut s: String = nombre
        .split_whitespace()
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect();
    if s.is_empty() {
        s = "?".into();
    }
    s
}

/// En minusculas y sin tildes: para buscar sin que importen.
pub fn sin_acentos(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            c => c,
        })
        .collect()
}

// ---- Fechas -------------------------------------------------------------

/// El dia local (dias desde 1970) de un instante en ms UTC.
pub fn dia_local(utc_ms: i64) -> i64 {
    (utc_ms + pindesk_sistema::entorno::desfase_local_ms()).div_euclid(86_400_000)
}

/// Los minutos desde la medianoche local de un instante en ms UTC.
pub fn minutos_del_dia(utc_ms: i64) -> u32 {
    (utc_ms + pindesk_sistema::entorno::desfase_local_ms())
        .div_euclid(60_000)
        .rem_euclid(1440) as u32
}

/// `HH:MM` local de un instante en ms UTC.
pub fn hora(utc_ms: i64) -> String {
    let s = (utc_ms + pindesk_sistema::entorno::desfase_local_ms()).div_euclid(1000);
    let m = s.div_euclid(60);
    format!(
        "{:02}:{:02}",
        m.div_euclid(60).rem_euclid(24),
        m.rem_euclid(60)
    )
}

/// Año, mes y dia de un dia desde 1970 (algoritmo de Howard Hinnant).
pub fn fecha_de_dia(dia: i64) -> (i64, u32, u32) {
    let z = dia + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

const DIAS: [&str; 7] = [
    "jueves",
    "viernes",
    "sábado",
    "domingo",
    "lunes",
    "martes",
    "miércoles",
];
const MESES: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic",
];

/// `martes 6 oct`.
pub fn fecha_corta(dia: i64) -> String {
    let (_, m, d) = fecha_de_dia(dia);
    format!(
        "{} {d} {}",
        DIAS[dia.rem_euclid(7) as usize],
        MESES[(m - 1) as usize]
    )
}

/// `6 oct`.
pub fn fecha_sin_dia(dia: i64) -> String {
    let (_, m, d) = fecha_de_dia(dia);
    format!("{d} {}", MESES[(m - 1) as usize])
}

/// `Hoy`, `Ayer` o el dia de la semana con mayuscula (y la fecha si queda
/// lejos), como en la galeria de Windows.
pub fn nombre_de_dia(dia: i64, hoy: i64) -> String {
    match hoy - dia {
        0 => "Hoy".into(),
        1 => "Ayer".into(),
        2..=6 => {
            let mut s = DIAS[dia.rem_euclid(7) as usize].to_string();
            if let Some(c) = s.get_mut(0..1) {
                c.make_ascii_uppercase();
            }
            s
        }
        _ => {
            let (a, m, d) = fecha_de_dia(dia);
            format!("{d} {} {a}", MESES[(m - 1) as usize])
        }
    }
}

// ---- Miniaturas ---------------------------------------------------------

type Pedida = (PathBuf, u32);
type Hecha = (Pedida, Option<(u32, u32, Vec<u8>)>);

enum Estado {
    Pidiendo,
    Lista(Mapa),
    Mala,
}

/// Las miniaturas de las imagenes del disco, hechas en otro hilo.
pub struct Miniaturas {
    pedir: Sender<Pedida>,
    llegan: Receiver<Hecha>,
    hechas: HashMap<Pedida, Estado>,
}

impl Miniaturas {
    /// `aviso` se llama (desde el hilo de las miniaturas) cuando hay una
    /// lista: es para despertar al bucle y repintar.
    pub fn nuevas(aviso: impl Fn() + Send + 'static) -> Miniaturas {
        let (pedir, piden) = channel::<Pedida>();
        let (hecha, llegan) = channel::<Hecha>();
        std::thread::Builder::new()
            .name("miniaturas".into())
            .spawn(move || {
                while let Ok(p) = piden.recv() {
                    let r = achicar(&p.0, p.1);
                    if hecha.send((p, r)).is_err() {
                        break;
                    }
                    aviso();
                }
            })
            .ok();
        Miniaturas {
            pedir,
            llegan,
            hechas: HashMap::new(),
        }
    }

    /// La miniatura de `ruta` con el lado mayor de `lado` pixeles, si ya esta
    /// hecha; si no, se pide y llegara.
    pub fn de(&mut self, motor: &MotorRender, ruta: &Path, lado: u32) -> Option<Mapa> {
        while let Ok((p, r)) = self.llegan.try_recv() {
            // Con su transparencia: un sticker o un PNG recortado no salen
            // sobre negro.
            let e = match r
                .and_then(|(w, h, px)| motor.bitmap_desde_pixeles_premultiplicado(w, h, &px).ok())
            {
                Some(m) => Estado::Lista(m),
                None => Estado::Mala,
            };
            self.hechas.insert(p, e);
        }
        let clave = (ruta.to_path_buf(), lado);
        match self.hechas.get(&clave) {
            Some(Estado::Lista(m)) => Some(m.clone()),
            Some(_) => None,
            None => {
                self.hechas.insert(clave.clone(), Estado::Pidiendo);
                let _ = self.pedir.send(clave);
                None
            }
        }
    }
}

/// Lee `ruta` y la achica a `lado` como mucho, en RGBA.
fn achicar(ruta: &Path, lado: u32) -> Option<(u32, u32, Vec<u8>)> {
    let img = image::open(ruta).ok()?;
    let img = if img.width() > lado || img.height() > lado {
        img.thumbnail(lado, lado)
    } else {
        img
    };
    let r = img.to_rgba8();
    Some((r.width(), r.height(), r.into_raw()))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn fechas() {
        assert_eq!(fecha_de_dia(0), (1970, 1, 1));
        // 2026-12-10 es jueves.
        let d = 20_797;
        assert_eq!(fecha_de_dia(d), (2026, 12, 10));
        assert_eq!(fecha_corta(d), "jueves 10 dic");
        assert_eq!(nombre_de_dia(d, d), "Hoy");
        assert_eq!(nombre_de_dia(d - 1, d), "Ayer");
        assert_eq!(nombre_de_dia(d - 2, d), "Martes");
        assert_eq!(nombre_de_dia(d - 30, d), "10 nov 2026");
    }

    #[test]
    fn iniciales_y_zonas() {
        assert_eq!(iniciales("Casa Lima"), "CL");
        assert_eq!(iniciales("mensajes guardados y más"), "MG");
        assert_eq!(iniciales("  "), "?");
        let mut z = Zonas::default();
        z.poner(caja(0.0, 0.0, 100.0, 100.0), 1);
        z.poner(caja(10.0, 10.0, 10.0, 10.0), 2);
        assert_eq!(z.en(15.0, 15.0), Some(2));
        assert_eq!(z.en(50.0, 50.0), Some(1));
        assert_eq!(z.en(150.0, 50.0), None);
    }
}

/// Iconos de Material que `pindesk-render` aun no trae (los de archivar).
pub mod iconos {
    use pindesk_render::icono::{Icono, Pintura, TrazoIcono};

    const fn relleno(d: &'static str) -> TrazoIcono {
        TrazoIcono {
            d,
            relleno: Pintura::Actual,
            trazo: Pintura::Nada,
            grosor: 0.0,
            extremo_redondo: false,
            union_redonda: false,
            opacidad: 1.0,
            par_impar: false,
            matriz: None,
            mascara: None,
        }
    }

    /// `sync`.
    pub const SINCRONIZAR: Icono = Icono {
        vista: (0.0, 0.0, 24.0, 24.0),
        trazos: &[relleno(
            "M12 4V1L8 5l4 4V6c3.31 0 6 2.69 6 6 0 1.01-.25 1.97-.7 2.8l1.46 1.46C19.54 15.03 20 13.57 20 12c0-4.42-3.58-8-8-8zm0 14c-3.31 0-6-2.69-6-6 0-1.01.25-1.97.7-2.8L5.24 7.74C4.46 8.97 4 10.43 4 12c0 4.42 3.58 8 8 8v3l4-4-4-4v3z",
        )],
    };

    /// `archive`.
    pub const ARCHIVAR: Icono = Icono {
        vista: (0.0, 0.0, 24.0, 24.0),
        trazos: &[relleno(
            "M20.54 5.23l-1.39-1.68C18.88 3.21 18.47 3 18 3H6c-.47 0-.88.21-1.16.55L3.46 5.23C3.17 5.57 3 6.02 3 6.5V19c0 1.1.9 2 2 2h14c1.1 0 2-.9 2-2V6.5c0-.48-.17-.93-.46-1.27zM12 17.5L6.5 12H10v-2h4v2h3.5L12 17.5zM5.12 5l.81-1h12l.94 1H5.12z",
        )],
    };

    /// `unarchive`.
    pub const DESARCHIVAR: Icono = Icono {
        vista: (0.0, 0.0, 24.0, 24.0),
        trazos: &[relleno(
            "M20.55 5.22l-1.39-1.68C18.88 3.21 18.47 3 18 3H6c-.47 0-.88.21-1.15.55L3.46 5.22C3.17 5.57 3 6.01 3 6.5V19c0 1.1.89 2 2 2h14c1.1 0 2-.9 2-2V6.5c0-.49-.17-.93-.45-1.28zM12 9.5l5.5 5.5H14v2h-4v-2H6.5L12 9.5zM5.12 5l.82-1h12l.93 1H5.12z",
        )],
    };
}
