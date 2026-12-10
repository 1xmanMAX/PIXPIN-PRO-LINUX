//! **El texto fuera de Windows**: lo que alli hace DirectWrite.
//!
//! - **Que letra.** La pide a fontconfig (`fc-match`), que es quien sabe
//!   que hay instalado y que se parece a lo pedido: «Segoe UI» pasa a la
//!   sans-serif del sistema y «Consolas» a la monoespaciada. Sin fontconfig
//!   (un contenedor minimo) prueba las rutas de siempre de DejaVu y Noto.
//! - **Las letras de reserva.** Lo que la letra principal no tiene (un
//!   ideograma, una letra arabe) se busca en la lista ordenada que da
//!   `fc-match -s`, cargando cada fichero solo cuando hace falta, como hace
//!   DirectWrite con su reserva.
//! - **Disponer.** Renglones partidos por los espacios (y por letras si una
//!   palabra sola no cabe), saltos de linea a mano, interlineado de la
//!   propia letra o fijo (`Letra::interlineado`), «…» al recortar.
//!
//! Las posiciones de los tramos y de las cajas van en **unidades UTF-16**,
//! como las de DirectWrite: asi el resto del codigo no cambia.
//!
//! Lo dispuesto se guarda (por hilo) para no volver a partir el mismo texto
//! en cada fotograma.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Mutex, OnceLock};

use ab_glyph::{Font, FontArc, FontVec, GlyphId};

use crate::lienzo::{EstiloTexto, Tramo};

/// Las de siempre, por si no hay `fc-match`.
const CONOCIDAS: [&str; 8] = [
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
    "/usr/share/fonts/TTF/LiberationSans-Regular.ttf",
];

/// Cuantas letras de reserva se miran como mucho para un caracter.
const MAX_RESERVA: usize = 48;

/// Las letras cargadas del proceso. Una `FontArc` se comparte entre hilos.
#[derive(Default)]
struct Registro {
    fuentes: Vec<FontArc>,
    /// Por consulta de fontconfig: el indice en `fuentes`, o `None` si no
    /// hay ninguna.
    por_consulta: HashMap<String, Option<usize>>,
    /// Por fichero e indice dentro de el (las `.ttc`).
    por_fichero: HashMap<(String, u32), Option<usize>>,
    /// La lista de reserva de `fc-match -s`, sin cargar.
    reserva: Option<Vec<(String, u32)>>,
}

fn registro() -> &'static Mutex<Registro> {
    static R: OnceLock<Mutex<Registro>> = OnceLock::new();
    R.get_or_init(Mutex::default)
}

/// Lo que pide `fc-match`: «fichero\tindice» de cada resultado.
fn fc_match(args: &[&str]) -> Vec<(String, u32)> {
    let Ok(salida) = std::process::Command::new("fc-match").args(args).output() else {
        return Vec::new();
    };
    if !salida.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&salida.stdout)
        .lines()
        .filter_map(|l| {
            let (f, i) = l.split_once('\t')?;
            Some((f.to_string(), i.trim().parse().unwrap_or(0)))
        })
        .filter(|(f, _)| !f.is_empty())
        .collect()
}

fn cargar(r: &mut Registro, fichero: &str, indice: u32) -> Option<usize> {
    let clave = (fichero.to_string(), indice);
    if let Some(i) = r.por_fichero.get(&clave) {
        return *i;
    }
    let i = std::fs::read(fichero)
        .ok()
        .and_then(|b| FontVec::try_from_vec_and_index(b, indice).ok())
        .map(|f| {
            r.fuentes.push(FontArc::new(f));
            r.fuentes.len() - 1
        });
    r.por_fichero.insert(clave, i);
    i
}

/// La familia de Windows que se pide, en el nombre que entiende fontconfig.
fn familia_de_fontconfig(familia: &str, mono: bool) -> &str {
    if mono {
        return "monospace";
    }
    match familia.trim().to_ascii_lowercase().as_str() {
        "" | "segoe ui" | "segoe ui variable" | "segoe ui emoji" => "sans-serif",
        "consolas" | "cascadia code" | "cascadia mono" | "courier new" => "monospace",
        "times new roman" | "georgia" | "cambria" => "serif",
        _ => familia,
    }
}

/// **La letra para una familia y un estilo**: su indice en el registro.
/// `None` solo si no hay ninguna letra en el sistema.
pub(crate) fn fuente_para(familia: &str, estilo: EstiloTexto) -> Option<usize> {
    let fam = familia_de_fontconfig(familia, estilo.mono);
    let consulta = format!(
        "{fam}:weight={}:slant={}",
        if estilo.negrita { 200 } else { 80 },
        if estilo.cursiva { 100 } else { 0 }
    );
    let mut r = registro().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = r.por_consulta.get(&consulta) {
        return *i;
    }
    let mut i = None;
    for (f, idx) in fc_match(&["-f", "%{file}\t%{index}\n", &consulta]) {
        i = cargar(&mut r, &f, idx);
        if i.is_some() {
            break;
        }
    }
    if i.is_none() {
        i = CONOCIDAS.iter().find_map(|f| cargar(&mut r, f, 0));
    }
    r.por_consulta.insert(consulta, i);
    i
}

/// La letra (de la principal o de la reserva) que tiene `c`.
fn fuente_con(principal: usize, c: char) -> usize {
    let mut r = registro().lock().unwrap_or_else(|e| e.into_inner());
    if r.fuentes[principal].glyph_id(c).0 != 0 || c.is_whitespace() || c.is_control() {
        return principal;
    }
    if r.reserva.is_none() {
        let lista = fc_match(&["-s", "-f", "%{file}\t%{index}\n", "sans-serif"]);
        r.reserva = Some(lista.into_iter().take(MAX_RESERVA).collect());
    }
    let lista = r.reserva.clone().unwrap_or_default();
    for (f, idx) in lista {
        if let Some(i) = cargar(&mut r, &f, idx) {
            if r.fuentes[i].glyph_id(c).0 != 0 {
                return i;
            }
        }
    }
    principal
}

/// La letra numero `i` del registro.
pub(crate) fn fuente(i: usize) -> FontArc {
    registro().lock().unwrap_or_else(|e| e.into_inner()).fuentes[i].clone()
}

/// Pixeles por unidad de la letra para un tamano `tam` de em, el que usa
/// DirectWrite (no el de ab_glyph, que mide de ascenso a descenso).
pub(crate) fn px_por_unidad(f: &FontArc, tam: f32) -> f32 {
    tam / f.units_per_em().unwrap_or(1000.0)
}

/// Una letra ya puesta en su sitio.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Glifo {
    pub fuente: usize,
    pub id: GlyphId,
    /// Origen de la letra: izquierda y linea de base.
    pub x: f32,
    pub base: f32,
    pub avance: f32,
    /// Pixeles por unidad de la letra.
    pub escala: f32,
    /// Posicion y largo en UTF-16 del caracter del que sale.
    pub u16: u32,
    pub u16_largo: u32,
    pub renglon: u32,
}

/// Un renglon dispuesto.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Renglon {
    pub y: f32,
    pub alto: f32,
    pub ancho: f32,
    /// El ancho sin los espacios del final.
    pub ancho_tinta: f32,
}

/// **Un texto dispuesto**: sus letras, sus renglones y lo que mide.
#[derive(Debug, Clone, Default)]
pub(crate) struct Disposicion {
    pub glifos: Vec<Glifo>,
    pub renglones: Vec<Renglon>,
    pub ancho: f32,
    pub alto: f32,
}

impl Disposicion {
    pub fn ancho_sin_espacios(&self) -> f32 {
        self.renglones
            .iter()
            .map(|r| r.ancho_tinta)
            .fold(0.0, f32::max)
    }

    /// Las cajas de las letras `inicio..inicio+largo` (UTF-16), una por
    /// renglon tocado, con el origen en la esquina del texto.
    pub fn cajas(&self, inicio: u32, largo: u32) -> Vec<crate::lienzo::RectF> {
        let fin = inicio.saturating_add(largo);
        let mut cajas: Vec<(u32, crate::lienzo::RectF)> = Vec::new();
        for g in &self.glifos {
            if g.u16 + g.u16_largo <= inicio || g.u16 >= fin {
                continue;
            }
            let r = self.renglones[g.renglon as usize];
            match cajas.last_mut() {
                Some((n, c)) if *n == g.renglon => {
                    let derecha = (c.x + c.ancho).max(g.x + g.avance);
                    c.x = c.x.min(g.x);
                    c.ancho = derecha - c.x;
                }
                _ => cajas.push((
                    g.renglon,
                    crate::lienzo::RectF {
                        x: g.x,
                        y: r.y,
                        ancho: g.avance,
                        alto: r.alto,
                    },
                )),
            }
        }
        cajas.into_iter().map(|(_, c)| c).collect()
    }
}

/// La letra pedida: familia, marcas e interlineado fijo (ver
/// `letras::Letra`), por valor para poder ser clave.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LetraPedida {
    pub familia: String,
    pub negrita: bool,
    pub cursiva: bool,
    pub interlineado: Option<f32>,
}

impl LetraPedida {
    pub fn de(l: &crate::letras::Letra) -> Self {
        Self {
            familia: l.familia.to_string(),
            negrita: l.negrita,
            cursiva: l.cursiva,
            interlineado: l.interlineado,
        }
    }
}

type Clave = (
    String,
    u32,
    u32,
    Vec<(u32, u32, u8)>,
    Option<(String, u8, u32)>,
    bool,
);

thread_local! {
    static CACHE: RefCell<HashMap<Clave, Rc<Disposicion>>> = RefCell::new(HashMap::new());
}

/// Cuantas disposiciones se guardan por hilo antes de vaciar.
const MAX_CACHE: usize = 512;

/// Cuantas disposiciones hay guardadas en este hilo.
pub(crate) fn cacheados() -> usize {
    CACHE.with(|c| c.borrow().len())
}

fn bits_estilo(e: EstiloTexto) -> u8 {
    e.negrita as u8 | (e.cursiva as u8) << 1 | (e.mono as u8) << 2
}

/// [`disponer`] guardado: el mismo texto, tamano, ancho y estilos dan la
/// misma disposicion sin rehacerla.
pub(crate) fn disponer(
    texto: &str,
    tam: f32,
    ancho_max: f32,
    tramos: &[Tramo],
    letra: Option<&LetraPedida>,
    una_linea: bool,
) -> Rc<Disposicion> {
    let clave: Clave = (
        texto.to_string(),
        tam.to_bits(),
        ancho_max.to_bits(),
        tramos
            .iter()
            .map(|t| (t.inicio, t.longitud, bits_estilo(t.estilo)))
            .collect(),
        letra.map(|l| {
            (
                l.familia.clone(),
                l.negrita as u8 | (l.cursiva as u8) << 1,
                l.interlineado.map_or(0, f32::to_bits),
            )
        }),
        una_linea,
    );
    if let Some(d) = CACHE.with(|c| c.borrow().get(&clave).cloned()) {
        return d;
    }
    let d = Rc::new(disponer_sin_cache(
        texto, tam, ancho_max, tramos, letra, una_linea,
    ));
    CACHE.with(|c| {
        let mut c = c.borrow_mut();
        if c.len() >= MAX_CACHE {
            c.clear();
        }
        c.insert(clave, d.clone());
    });
    d
}

/// Un caracter con su letra y su avance, antes de partir renglones.
struct Pieza {
    c: char,
    fuente: usize,
    id: GlyphId,
    avance: f32,
    escala: f32,
    u16: u32,
}

fn estilo_en(tramos: &[Tramo], u16: u32, base: EstiloTexto) -> EstiloTexto {
    let mut e = base;
    for t in tramos {
        if u16 >= t.inicio && u16 < t.inicio.saturating_add(t.longitud) {
            e.negrita |= t.estilo.negrita;
            e.cursiva |= t.estilo.cursiva;
            e.mono |= t.estilo.mono;
        }
    }
    e
}

/// **Dispone `texto`**: letras, renglones partidos en `ancho_max` y lo que
/// mide. Con `una_linea`, los saltos son espacios y lo que no cabe se
/// recorta con «…».
pub(crate) fn disponer_sin_cache(
    texto: &str,
    tam: f32,
    ancho_max: f32,
    tramos: &[Tramo],
    letra: Option<&LetraPedida>,
    una_linea: bool,
) -> Disposicion {
    let tam = if tam.is_finite() && tam > 0.0 {
        tam
    } else {
        1.0
    };
    let familia = letra.map_or("Segoe UI", |l| l.familia.as_str());
    let base = EstiloTexto {
        negrita: letra.is_some_and(|l| l.negrita),
        cursiva: letra.is_some_and(|l| l.cursiva),
        mono: false,
    };
    let Some(principal) = fuente_para(familia, base) else {
        return Disposicion::default();
    };
    let fp = fuente(principal);
    let escala_p = px_por_unidad(&fp, tam);
    let ascenso = fp.ascent_unscaled() * escala_p;
    let descenso = -fp.descent_unscaled() * escala_p;
    let hueco = fp.line_gap_unscaled() * escala_p;
    let (alto_renglon, a_la_base) = match letra.and_then(|l| l.interlineado) {
        Some(k) => {
            let alto = tam * k;
            (alto, (alto - (ascenso + descenso)) / 2.0 + ascenso)
        }
        None => (ascenso + descenso + hueco, ascenso + hueco / 2.0),
    };

    let texto = if una_linea {
        crate::lienzo::en_una_linea(texto)
    } else {
        std::borrow::Cow::Borrowed(texto)
    };

    // Las piezas, con su letra (la del estilo o una de reserva).
    let mut piezas: Vec<Pieza> = Vec::with_capacity(texto.len());
    let mut u16 = 0u32;
    let mut fuentes_estilo: HashMap<u8, Option<usize>> = HashMap::new();
    let mut previo: Option<(usize, GlyphId)> = None;
    for c in texto.chars() {
        let estilo = estilo_en(tramos, u16, base);
        let de_estilo = *fuentes_estilo
            .entry(bits_estilo(estilo))
            .or_insert_with(|| fuente_para(familia, estilo));
        let de_estilo = de_estilo.unwrap_or(principal);
        let fi = fuente_con(de_estilo, c);
        let f = fuente(fi);
        let escala = px_por_unidad(&f, tam);
        let id = f.glyph_id(c);
        let mut avance = if c == '\n' || c == '\r' {
            0.0
        } else if c == '\t' {
            f.h_advance_unscaled(f.glyph_id(' ')) * escala * 4.0
        } else {
            f.h_advance_unscaled(id) * escala
        };
        if let Some((pf, pid)) = previo {
            if pf == fi {
                if let Some(p) = piezas.last_mut() {
                    p.avance += f.kern_unscaled(pid, id) * escala;
                }
            }
        }
        if avance.is_nan() {
            avance = 0.0;
        }
        piezas.push(Pieza {
            c,
            fuente: fi,
            id,
            avance,
            escala,
            u16,
        });
        previo = Some((fi, id));
        u16 += c.len_utf16() as u32;
    }

    // Los renglones: rangos de piezas.
    let ancho_max = if ancho_max.is_finite() && ancho_max > 0.0 {
        ancho_max
    } else {
        f32::INFINITY
    };
    let partir = !una_linea && ancho_max < crate::letras::SIN_PARTIR;
    let mut rangos: Vec<(usize, usize)> = Vec::new();
    let mut inicio = 0usize;
    let mut x = 0.0f32;
    let mut ultimo_corte: Option<usize> = None;
    let mut i = 0usize;
    while i < piezas.len() {
        let p = &piezas[i];
        if p.c == '\n' {
            rangos.push((inicio, i));
            inicio = i + 1;
            x = 0.0;
            ultimo_corte = None;
            i += 1;
            continue;
        }
        if p.c == '\r' {
            // `\r\n` es un salto; un `\r` solo tambien.
            rangos.push((inicio, i));
            inicio = if piezas.get(i + 1).is_some_and(|q| q.c == '\n') {
                i + 2
            } else {
                i + 1
            };
            x = 0.0;
            ultimo_corte = None;
            i = inicio;
            continue;
        }
        let espacio = p.c.is_whitespace();
        if partir && !espacio && x + p.avance > ancho_max && i > inicio {
            let corte = ultimo_corte.filter(|&c| c > inicio).unwrap_or(i);
            rangos.push((inicio, corte));
            inicio = corte;
            x = piezas[corte..i].iter().map(|q| q.avance).sum();
            ultimo_corte = None;
        }
        x += p.avance;
        if espacio {
            ultimo_corte = Some(i + 1);
        }
        i += 1;
    }
    rangos.push((inicio, piezas.len()));

    // Las letras en su sitio.
    let mut d = Disposicion::default();
    for (n, (a, b)) in rangos.into_iter().enumerate() {
        let y = n as f32 * alto_renglon;
        let mut x = 0.0f32;
        let mut tinta = 0.0f32;
        for p in &piezas[a..b] {
            if p.c != '\n' && p.c != '\r' {
                d.glifos.push(Glifo {
                    fuente: p.fuente,
                    id: p.id,
                    x,
                    base: y + a_la_base,
                    avance: p.avance,
                    escala: p.escala,
                    u16: p.u16,
                    u16_largo: p.c.len_utf16() as u32,
                    renglon: n as u32,
                });
            }
            x += p.avance;
            if !p.c.is_whitespace() {
                tinta = x;
            }
        }
        d.renglones.push(Renglon {
            y,
            alto: alto_renglon,
            ancho: x,
            ancho_tinta: tinta,
        });
        d.ancho = d.ancho.max(x);
    }
    d.alto = d.renglones.len() as f32 * alto_renglon;

    if una_linea && d.ancho > ancho_max {
        recortar(&mut d, ancho_max, principal, tam, a_la_base);
    }
    d
}

/// Quita letras del final hasta que quepan con «…» detras.
fn recortar(d: &mut Disposicion, ancho_max: f32, fuente_i: usize, tam: f32, a_la_base: f32) {
    let f = fuente(fuente_i);
    let escala = px_por_unidad(&f, tam);
    let id = f.glyph_id('…');
    let (id, avance, puntos) = if id.0 != 0 {
        (id, f.h_advance_unscaled(id) * escala, 1)
    } else {
        let p = f.glyph_id('.');
        (p, f.h_advance_unscaled(p) * escala, 3)
    };
    let sitio = ancho_max - avance * puntos as f32;
    while let Some(g) = d.glifos.last() {
        if g.x + g.avance <= sitio && !d.glifos.is_empty() {
            break;
        }
        d.glifos.pop();
    }
    // Sin espacios colgando antes de los puntos.
    let mut x = d.glifos.last().map_or(0.0, |g| g.x + g.avance);
    let u16 = d.glifos.last().map_or(0, |g| g.u16 + g.u16_largo);
    for _ in 0..puntos {
        d.glifos.push(Glifo {
            fuente: fuente_i,
            id,
            x,
            base: a_la_base,
            avance,
            escala,
            u16,
            u16_largo: 0,
            renglon: 0,
        });
        x += avance;
    }
    if let Some(r) = d.renglones.first_mut() {
        r.ancho = x.min(ancho_max);
        r.ancho_tinta = r.ancho;
    }
    d.ancho = x.min(ancho_max);
}

/// Si hay alguna letra en el sistema (sin ella no se rotula nada).
pub(crate) fn hay_letras() -> bool {
    fuente_para("Segoe UI", EstiloTexto::default()).is_some()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn con_letras() -> bool {
        let hay = hay_letras();
        if !hay {
            eprintln!("sin letras en el sistema: prueba saltada");
        }
        hay
    }

    #[test]
    fn mide_y_parte_renglones() {
        if !con_letras() {
            return;
        }
        let una = disponer_sin_cache("hola mundo", 16.0, f32::INFINITY, &[], None, false);
        assert_eq!(una.renglones.len(), 1);
        assert!(una.ancho > 40.0 && una.ancho < 140.0, "{}", una.ancho);
        let partida = disponer_sin_cache("hola mundo", 16.0, una.ancho * 0.7, &[], None, false);
        assert_eq!(partida.renglones.len(), 2);
        assert!((partida.alto - 2.0 * una.alto).abs() < 0.01);
        let saltos = disponer_sin_cache("a\nb\r\nc", 16.0, 1e6, &[], None, false);
        assert_eq!(saltos.renglones.len(), 3);
        assert_eq!(saltos.glifos.len(), 3);
        assert_eq!(saltos.glifos[2].u16, 5);
    }

    #[test]
    fn una_palabra_larga_se_parte_por_letras() {
        if !con_letras() {
            return;
        }
        let d = disponer_sin_cache("abcdefghijklmnop", 16.0, 30.0, &[], None, false);
        assert!(d.renglones.len() > 2);
        assert!(d.renglones.iter().all(|r| r.ancho <= 30.0 + 16.0));
    }

    #[test]
    fn recortar_pone_puntos_y_cabe() {
        if !con_letras() {
            return;
        }
        let d = disponer_sin_cache("un texto bastante largo", 16.0, 60.0, &[], None, true);
        assert_eq!(d.renglones.len(), 1);
        assert!(d.ancho <= 60.0);
    }

    #[test]
    fn interlineado_fijo() {
        if !con_letras() {
            return;
        }
        let l = LetraPedida {
            familia: "Excalifont".into(),
            negrita: false,
            cursiva: false,
            interlineado: Some(1.25),
        };
        let d = disponer_sin_cache("a\nb", 20.0, 1e6, &[], Some(&l), false);
        assert!((d.alto - 50.0).abs() < 1e-3);
    }

    #[test]
    fn cajas_en_utf16() {
        if !con_letras() {
            return;
        }
        let d = disponer_sin_cache("añ😀b", 16.0, 1e6, &[], None, false);
        // a(0) ñ(1) 😀(2,3) b(4)
        let c = d.cajas(4, 1);
        assert_eq!(c.len(), 1);
        let todo = d.cajas(0, 5);
        assert!((todo[0].ancho - d.ancho).abs() < 0.01);
    }
}
