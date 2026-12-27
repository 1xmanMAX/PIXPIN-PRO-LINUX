//! **El plano entero como DXF 2004** (AC1018, ASCII): lo que guarda un DWG editado en Universal Editor.
//!
//! Se escribe desde el modelo de `lector-cad` (lo mismo da que venga de un DWG o de un DXF) con todo lo que ese
//! modelo tiene, sin bajarlo de nivel: capas (color, color verdadero, tipo de línea, grosor, encendida, congelada,
//! bloqueada, imprimible), tipos de línea con su patrón, estilos de texto (con la familia TrueType), bloques con su
//! punto base y sus atributos (ATTDEF), INSERT (y MINSERT) con sus ATTRIB, y las entidades 2D tal cual: LINE, POINT,
//! CIRCLE, ARC, ELLIPSE, LWPOLYLINE con bultos y anchos, POLYLINE 2D/3D y de caras, SPLINE, TEXT, MTEXT, DIMENSION
//! con su bloque `*D`, LEADER, HATCH con sus contornos y su patrón, SOLID, 3DFACE, RAY, XLINE, IMAGE (con su
//! IMAGEDEF) y los sólidos y regiones ACIS en texto (SAT). También el color verdadero (420), la transparencia (440),
//! el grosor (370), la escala del tipo de línea (48), el espesor (39), las unidades (`$INSUNITS`) y las
//! presentaciones (LAYOUT con su espacio papel y sus VIEWPORT, con las capas inutilizadas en cada ventana).
//!
//! Los handles del original se conservan (las entidades, las capas y los bloques): lo que apunta a ellos (el recorte
//! de una ventana, sus capas inutilizadas) sigue valiendo. Lo demás (tablas, diccionarios) lleva handles nuevos por
//! encima del mayor.
//!
//! Lo que el DXF 2004 no tiene o el modelo no guarda entero se convierte (MULTILEADER a LEADER con su MTEXT, MESH a
//! una malla de caras) o se queda fuera (objetos de otros programas, como los de Civil 3D; sólidos ACIS binarios),
//! y se cuenta en [`Salida::perdidas`]: si esa lista está vacía, no se perdió nada de lo que el plano dibuja.
//!
//! Depende solo de la API pública de `lector-cad`. Viene de Universal Editor (`crates/ue-cad/src/dxf2004.rs`, 13-dic-2026),
//! donde es la copia `.dxf` que guarda un DWG editado; aquí es la segunda exportación, junto a [`crate::escribir`]
//! (DXF R12): `lector_cad::escribir2004::escribir(&dibujo).bytes`.
// Escribe un modelo ya leído y comprobado (no lee bytes del fichero): los índices son los de sus propias tablas.
#![allow(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]
// Igual que en Universal Editor (para que las dos copias sigan iguales).
#![allow(clippy::collapsible_if, clippy::collapsible_match)]

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::modelo::*;
use crate::Color;

/// El DXF escrito y lo que no pasó tal cual.
pub struct Salida {
    pub bytes: Vec<u8>,
    /// (tipo, cuántos, qué pasa con ellos).
    pub perdidas: Vec<(String, usize, String)>,
}

/// La versión que se escribe.
pub const ACADVER: &str = "AC1018";

// ---------------------------------------------------------------------------------------------- escritura de pares

struct W {
    o: Vec<u8>,
}

/// Un número como lo escribe AutoCAD: siempre con punto decimal y sin NaN ni infinitos.
fn numero(v: f64) -> String {
    let v = if v.is_finite() { v } else { 0.0 };
    let v = if v == 0.0 { 0.0 } else { v }; // sin «-0»
    let s = if v.abs() >= 1e15 || (v != 0.0 && v.abs() < 1e-10) {
        format!("{v:E}")
    } else {
        format!("{v}")
    };
    if s.contains(['.', 'E', 'e']) {
        s
    } else {
        s + ".0"
    }
}

/// Las letras de la página 1252 de 0x80 a 0x9F (el resto de 0xA0 a 0xFF es Latin-1).
const CP1252_ALTO: [u16; 32] = [
    0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
    0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
];

/// Un texto en la página ANSI_1252 de `$DWGCODEPAGE`; lo que no cabe, como `\U+XXXX` (y `\M+` no hace falta).
fn cp1252(s: &str, mtext: bool) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len());
    for ch in s.chars() {
        let u = ch as u32;
        match ch {
            '\r' => {}
            '\n' if mtext => o.extend_from_slice(b"\\P"),
            '\n' | '\t' => o.push(b' '),
            _ if u < 0x20 => {}
            _ if u < 0x80 => o.push(u as u8),
            _ if (0xA0..=0xFF).contains(&u) => o.push(u as u8),
            _ => {
                if let Some(k) = CP1252_ALTO
                    .iter()
                    .position(|&x| x as u32 == u && !(0x80..0xA0).contains(&u))
                {
                    o.push(0x80 + k as u8);
                } else if u <= 0xFFFF {
                    o.extend_from_slice(format!("\\U+{u:04X}").as_bytes());
                } else {
                    // fuera del plano básico: dos \U+ (sustitutos), que es como lo escribe AutoCAD
                    let v = u - 0x10000;
                    o.extend_from_slice(
                        format!(
                            "\\U+{:04X}\\U+{:04X}",
                            0xD800 + (v >> 10),
                            0xDC00 + (v & 0x3FF)
                        )
                        .as_bytes(),
                    );
                }
            }
        }
    }
    o
}

impl W {
    fn cod(&mut self, c: i32) {
        self.o.extend_from_slice(format!("{c:>3}\n").as_bytes());
    }
    /// Un valor ASCII tal cual.
    fn s(&mut self, c: i32, v: &str) {
        self.cod(c);
        self.o.extend_from_slice(v.as_bytes());
        self.o.push(b'\n');
    }
    /// Bytes tal cual (los del SAT cifrado).
    fn b(&mut self, c: i32, v: &[u8]) {
        self.cod(c);
        self.o.extend_from_slice(v);
        self.o.push(b'\n');
    }
    /// Un texto del usuario (nombres, textos), en la página del archivo.
    fn t(&mut self, c: i32, v: &str) {
        let b = cp1252(v, false);
        self.b(c, &b);
    }
    fn i(&mut self, c: i32, v: i64) {
        self.s(c, &v.to_string());
    }
    fn f(&mut self, c: i32, v: f64) {
        self.s(c, &numero(v));
    }
    fn h(&mut self, c: i32, v: u64) {
        self.s(c, &format!("{v:X}"));
    }
    fn p2(&mut self, c: i32, p: [f64; 2]) {
        self.f(c, p[0]);
        self.f(c + 10, p[1]);
    }
    fn p3(&mut self, c: i32, p: P3) {
        self.f(c, p[0]);
        self.f(c + 10, p[1]);
        self.f(c + 20, p[2]);
    }
    /// La normal (210), solo si no es la de siempre.
    fn normal(&mut self, n: P3) {
        if n[0].abs() > 1e-12 || n[1].abs() > 1e-12 || n[2] < 0.0 {
            self.p3(210, n);
        }
    }
}

fn grados(r: f64) -> f64 {
    r.to_degrees()
}

// ---------------------------------------------------------------------------------------------------- handles

struct Handles {
    usados: HashSet<u64>,
    sig: u64,
}

impl Handles {
    fn nuevo(&mut self) -> u64 {
        while self.usados.contains(&self.sig) {
            self.sig += 1;
        }
        let h = self.sig;
        self.usados.insert(h);
        self.sig += 1;
        h
    }
    /// El handle del original si vale y no se ha dado ya; si no, uno nuevo.
    fn conservar(&mut self, h: u64) -> u64 {
        if h != 0 && h < self.sig && self.usados.insert(h) {
            h
        } else {
            self.nuevo()
        }
    }
}

// ------------------------------------------------------------------------------------------------- el escritor

struct Esc<'a> {
    d: &'a Dibujo,
    w: W,
    hs: Handles,
    /// Handle (escrito) de cada entidad de cada bloque.
    hent: Vec<Vec<u64>>,
    /// Handle (escrito) del BLOCK_RECORD de cada bloque.
    hbr: Vec<u64>,
    /// Handle del original de una capa → el escrito.
    hcapa: HashMap<u64, u64>,
    hcapa_i: Vec<u64>,
    /// Las IMAGEDEF: ruta → (handle de la IMAGEDEF, handles de sus reactores).
    imagenes: Vec<(String, u64, Vec<u64>)>,
    estilos_cota: Vec<String>,
    h_dimstyle: Vec<u64>,
    /// Handles de los objetos fijos.
    h_dic_raiz: u64,
    h_dic_layout: u64,
    h_dic_plotstyle: u64,
    h_normal: u64,
    h_dic_mline: u64,
    h_mline_std: u64,
    h_dic_group: u64,
    h_dic_imagen: u64,
    h_rastervars: u64,
    /// Los bloques que no se escriben (vacíos de verdad: espacio modelo y papel activo van en ENTITIES).
    i_modelo: usize,
    i_papel: usize,
    /// Las presentaciones que se escriben: (nombre, orden, bloque, handle del LAYOUT, presentación del original).
    layouts: Vec<(String, i32, usize, u64, Option<&'a Presentacion>)>,
}

/// Un «*Model_Space1» vacío (lo deja algún programa que escribe DWG): no es un bloque de verdad y no se escribe.
fn fantasma(b: &Bloque) -> bool {
    b.entidades.is_empty()
        && b.nombre.len() > 12
        && b.nombre
            .get(..12)
            .is_some_and(|n| n.eq_ignore_ascii_case("*Model_Space"))
}

/// Lo que de una entidad no pasa tal cual al DXF 2004: (tipo, qué pasa con ella). Lo mismo que hace
/// [`Esc::entidad`].
fn clasificar(d: &Dibujo, e: &Entidad) -> Option<(String, &'static str)> {
    Some(match &e.forma {
        Forma::Cota(c) if c.tipo > 6 && !c.bloque.is_empty() && d.bloque(&c.bloque).is_some() => (
            if c.tipo == 7 { "ARC_DIMENSION" } else { "LARGE_RADIAL_DIMENSION" }.into(),
            "pasan a una referencia a su bloque (se ven igual, pero ya no son cotas)",
        ),
        Forma::Cota(c) if c.bloque.is_empty() || d.bloque(&c.bloque).is_none() => ("DIMENSION".into(), "sin su bloque de dibujo: se quedan fuera"),
        Forma::Spline(x) if x.control.len() < 2 && x.ajuste.len() < 2 => ("SPLINE".into(), "vacías (sin puntos): se quedan fuera"),
        Forma::LiderM(_) => ("MULTILEADER".into(), "pasan a LEADER con su texto (MTEXT): se ven igual, pero ya no son directrices múltiples"),
        Forma::Desconocida { tipo, .. } => {
            let t = tipo.to_ascii_uppercase();
            match e.tres_d.as_deref() {
                Some(Geom3d::Acis(a)) if !a.binario && matches!(t.as_str(), "3DSOLID" | "REGION" | "BODY") && !a.bytes.is_empty() => return None,
                Some(Geom3d::Acis(_)) => (t, "sólidos y superficies ACIS en binario: se quedan fuera"),
                Some(Geom3d::Subd(m)) if t == "MESH" && !m.caras.is_empty() => (t, "pasan a una malla de caras (POLYLINE) con su caja de control"),
                _ => {
                    let como = match t.as_str() {
                        "ACAD_TABLE" => "tablas: su dibujo (bloque *T) se conserva, pero la tabla no se ve",
                        "WIPEOUT" => "coberturas (WIPEOUT): se quedan fuera",
                        "MLINE" => "multilíneas: se quedan fuera",
                        "TOLERANCE" => "tolerancias geométricas: se quedan fuera",
                        "OLE2FRAME" | "OLEFRAME" => "objetos OLE incrustados: se quedan fuera",
                        "LIGHT" | "SUN" => "luces: se quedan fuera (no se dibujan)",
                        _ if t.starts_with("AECC") || t.starts_with("AEC_") => "objetos de Civil 3D: se quedan fuera",
                        _ => "objetos de otros programas: se quedan fuera",
                    };
                    (t, como)
                }
            }
        }
        _ => return None,
    })
}

/// Lo que el plano pierde o cambia al pasar a DXF 2004 (sin escribirlo): (tipo, cuántos, qué pasa). Vacío si
/// todo pasa tal cual.
pub fn perdidas(d: &Dibujo) -> Vec<(String, usize, String)> {
    let mut m: BTreeMap<String, (usize, &'static str)> = BTreeMap::new();
    for b in &d.bloques {
        if b.es_xref {
            continue;
        }
        for e in &b.entidades {
            if let Some((t, como)) = clasificar(d, e) {
                let x = m.entry(t).or_insert((0, como));
                x.0 += 1;
            }
        }
    }
    let mut v: Vec<(String, usize, String)> = m
        .into_iter()
        .map(|(t, (n, c))| (t, n, c.to_string()))
        .collect();
    if !d.puntos_cogo.is_empty() {
        v.push((
            "COGO".into(),
            d.puntos_cogo.len(),
            "puntos COGO de Civil 3D: pasan a POINT con su número (capa COGO)".into(),
        ));
    }
    if d.geo.is_some() {
        v.push((
            "GEODATA".into(),
            1,
            "la georreferencia (sistema de coordenadas) no pasa al DXF 2004".into(),
        ));
    }
    v.sort();
    v
}

/// El plano entero como DXF 2004 (ver el módulo).
pub fn escribir(d: &Dibujo) -> Salida {
    // 1. Los bloques que tiene que haber: el espacio modelo y el papel activo.
    let mut extra: Vec<Bloque> = Vec::new();
    // (un «*Model_Space1» vacío, que deja algún programa que escribe DWG, no es un bloque de verdad)
    let mut bloques: Vec<&Bloque> = d.bloques.iter().filter(|b| !fantasma(b)).collect();
    if !bloques.iter().any(|b| b.es_modelo()) {
        extra.push(Bloque {
            nombre: "*Model_Space".into(),
            ..Default::default()
        });
    }
    if !bloques
        .iter()
        .any(|b| b.nombre.eq_ignore_ascii_case("*Paper_Space"))
    {
        extra.push(Bloque {
            nombre: "*Paper_Space".into(),
            ..Default::default()
        });
    }
    for b in &extra {
        bloques.push(b);
    }
    let i_modelo = bloques.iter().position(|b| b.es_modelo()).unwrap_or(0);
    let i_papel = bloques
        .iter()
        .position(|b| b.nombre.eq_ignore_ascii_case("*Paper_Space"))
        .unwrap_or(0);

    // 2. Los handles del original: los de las entidades, las capas y los bloques se conservan.
    let mut max = 0u64;
    for b in &bloques {
        max = max.max(b.handle);
        for e in &b.entidades {
            max = max.max(e.handle);
            if let Forma::Insercion(i) = &e.forma {
                for a in &i.atributos {
                    max = max.max(a.handle);
                }
            }
        }
    }
    for c in &d.capas {
        max = max.max(c.handle);
    }
    // si el plano usa handles disparatados (o inventados para dibujar), se empiezan de nuevo
    let limite = 0x0000_7000_0000_0000u64;
    let conservar = max < limite;
    let mut hs = Handles {
        usados: HashSet::new(),
        sig: if conservar { max + 1 } else { 1 },
    };
    let orig = |h: u64, hs: &mut Handles| {
        if conservar {
            hs.conservar(h)
        } else {
            hs.nuevo()
        }
    };
    // primero los de las entidades (lo que más se referencia), luego capas y bloques
    let mut hent: Vec<Vec<u64>> = Vec::with_capacity(bloques.len());
    for b in &bloques {
        hent.push(
            b.entidades
                .iter()
                .map(|e| orig(e.handle, &mut hs))
                .collect(),
        );
    }
    let mut hcapa = HashMap::new();
    let mut hcapa_i = Vec::new();
    for c in &d.capas {
        let h = orig(c.handle, &mut hs);
        if c.handle != 0 {
            hcapa.entry(c.handle).or_insert(h);
        }
        hcapa_i.push(h);
    }
    let hbr: Vec<u64> = bloques.iter().map(|b| orig(b.handle, &mut hs)).collect();

    // 3. Las presentaciones: cada espacio papel con su LAYOUT (uno por bloque; si falta, se crea).
    let mut layouts: Vec<(String, i32, usize, u64, Option<&Presentacion>)> = Vec::new();
    let mut con_layout: HashSet<usize> = HashSet::new();
    let mut nombres: HashSet<String> = HashSet::new();
    let mut pres: Vec<&Presentacion> = d.presentaciones.iter().collect();
    pres.sort_by_key(|p| (!p.bloque.eq_ignore_ascii_case("*Model_Space"), p.orden));
    for p in pres {
        let Some(bi) = bloques
            .iter()
            .position(|b| b.nombre.eq_ignore_ascii_case(&p.bloque))
        else {
            continue;
        };
        if !(bi == i_modelo || bloques[bi].es_papel()) || con_layout.contains(&bi) {
            continue;
        }
        let mut nombre = if bi == i_modelo {
            "Model".to_string()
        } else {
            p.nombre.clone()
        };
        if nombre.trim().is_empty() || nombres.contains(&nombre.to_lowercase()) {
            nombre = format!("Presentación {}", layouts.len());
        }
        nombres.insert(nombre.to_lowercase());
        con_layout.insert(bi);
        layouts.push((nombre, p.orden, bi, 0, Some(p)));
    }
    if !con_layout.contains(&i_modelo) {
        layouts.insert(0, ("Model".into(), 0, i_modelo, 0, None));
        con_layout.insert(i_modelo);
    }
    for (bi, b) in bloques.iter().enumerate() {
        if b.es_papel() && !con_layout.contains(&bi) {
            let mut k = layouts.len();
            let mut nombre = format!("Layout{k}");
            while nombres.contains(&nombre.to_lowercase()) {
                k += 1;
                nombre = format!("Layout{k}");
            }
            nombres.insert(nombre.to_lowercase());
            layouts.push((nombre, k as i32, bi, 0, None));
        }
    }
    // el papel activo (*Paper_Space) va el primero tras el modelo
    let orden_modelo = |x: &(String, i32, usize, u64, Option<&Presentacion>)| {
        (x.2 != i_modelo, x.2 != i_papel, x.1)
    };
    layouts.sort_by_key(orden_modelo);
    for (k, l) in layouts.iter_mut().enumerate() {
        l.3 = hs.nuevo();
        l.1 = k as i32;
    }

    // 4. Los estilos de cota que se usan (siempre Standard).
    let mut estilos_cota = vec!["Standard".to_string()];
    for b in &bloques {
        for e in &b.entidades {
            let n = match &e.forma {
                Forma::Cota(c) => c.estilo.as_str(),
                Forma::Lider { estilo, .. } => estilo.as_str(),
                _ => continue,
            };
            if !n.is_empty() && !estilos_cota.iter().any(|x| x.eq_ignore_ascii_case(n)) {
                estilos_cota.push(n.to_string());
            }
        }
    }
    let h_dimstyle: Vec<u64> = estilos_cota.iter().map(|_| hs.nuevo()).collect();

    let mut x = Esc {
        d,
        w: W {
            o: Vec::with_capacity(1 << 20),
        },
        h_dic_raiz: hs.nuevo(),
        h_dic_layout: hs.nuevo(),
        h_dic_plotstyle: hs.nuevo(),
        h_normal: hs.nuevo(),
        h_dic_mline: hs.nuevo(),
        h_mline_std: hs.nuevo(),
        h_dic_group: hs.nuevo(),
        h_dic_imagen: 0,
        h_rastervars: 0,
        hs,
        hent,
        hbr,
        hcapa,
        hcapa_i,
        imagenes: Vec::new(),
        estilos_cota,
        h_dimstyle,
        i_modelo,
        i_papel,
        layouts,
    };
    // las imágenes: una IMAGEDEF por ruta
    for b in &bloques {
        for e in &b.entidades {
            if let Forma::Imagen(im) = &e.forma {
                if !x.imagenes.iter().any(|i| i.0 == im.ruta) {
                    let h = x.hs.nuevo();
                    x.imagenes.push((im.ruta.clone(), h, Vec::new()));
                }
            }
        }
    }
    if !x.imagenes.is_empty() {
        x.h_dic_imagen = x.hs.nuevo();
        x.h_rastervars = x.hs.nuevo();
    }

    // 5. A escribir: las entidades primero en un búfer aparte (así se sabe qué tablas y objetos hacen falta).
    let mut cuerpo = W {
        o: Vec::with_capacity(1 << 20),
    };
    std::mem::swap(&mut x.w, &mut cuerpo);
    x.bloques(&bloques);
    let pos_entities = x.w.o.len();
    x.entities(&bloques);
    std::mem::swap(&mut x.w, &mut cuerpo);
    let objetos = {
        let mut ob = W { o: Vec::new() };
        std::mem::swap(&mut x.w, &mut ob);
        x.objetos(&bloques);
        std::mem::swap(&mut x.w, &mut ob);
        ob.o
    };
    let handseed =
        x.hs.sig
            .max(x.hs.usados.iter().max().copied().unwrap_or(0) + 1);
    x.cabecera(handseed);
    x.clases();
    x.tablas(&bloques);
    let (bl, en) = cuerpo.o.split_at(pos_entities);
    x.w.s(0, "SECTION");
    x.w.s(2, "BLOCKS");
    x.w.o.extend_from_slice(bl);
    x.w.s(0, "ENDSEC");
    x.w.s(0, "SECTION");
    x.w.s(2, "ENTITIES");
    x.w.o.extend_from_slice(en);
    x.w.s(0, "ENDSEC");
    x.w.s(0, "SECTION");
    x.w.s(2, "OBJECTS");
    x.w.o.extend_from_slice(&objetos);
    x.w.s(0, "ENDSEC");
    x.w.s(0, "EOF");
    let perdidas = perdidas(d);
    Salida {
        bytes: x.w.o,
        perdidas,
    }
}

impl Esc<'_> {
    // ---------------------------------------------------------------------------------------------- cabecera

    fn cabecera(&mut self, handseed: u64) {
        let c = &self.d.cabecera;
        let w = &mut self.w;
        w.s(999, "Universal Editor: DXF 2004 escrito desde el plano");
        w.s(0, "SECTION");
        w.s(2, "HEADER");
        w.s(9, "$ACADVER");
        w.s(1, ACADVER);
        w.s(9, "$ACADMAINTVER");
        w.i(70, 0);
        w.s(9, "$DWGCODEPAGE");
        w.s(3, "ANSI_1252");
        w.s(9, "$INSBASE");
        w.p3(10, c.base);
        let (emin, emax) = match (c.ext_min, c.ext_max) {
            (Some(a), Some(b)) => (a, b),
            _ => ([1e20, 1e20, 1e20], [-1e20, -1e20, -1e20]),
        };
        w.s(9, "$EXTMIN");
        w.p3(10, emin);
        w.s(9, "$EXTMAX");
        w.p3(10, emax);
        w.s(9, "$LIMMIN");
        w.p2(10, c.lim_min);
        w.s(9, "$LIMMAX");
        w.p2(10, c.lim_max);
        w.s(9, "$LTSCALE");
        w.f(40, if c.ltscale > 0.0 { c.ltscale } else { 1.0 });
        w.s(9, "$TEXTSIZE");
        w.f(40, if c.textsize > 0.0 { c.textsize } else { 2.5 });
        w.s(9, "$TEXTSTYLE");
        w.s(7, "Standard");
        w.s(9, "$CLAYER");
        let capa = if self.d.capa(&c.capa_actual).is_some() {
            c.capa_actual.as_str()
        } else {
            "0"
        };
        w.t(8, capa);
        w.s(9, "$CELTYPE");
        w.s(6, "ByLayer");
        w.s(9, "$CECOLOR");
        w.i(62, 256);
        w.s(9, "$DIMSCALE");
        w.f(40, if c.dimscale > 0.0 { c.dimscale } else { 1.0 });
        w.s(9, "$DIMASZ");
        w.f(40, if c.dimasz > 0.0 { c.dimasz } else { 0.18 });
        w.s(9, "$DIMSTYLE");
        w.s(2, "Standard");
        w.s(9, "$LUNITS");
        w.i(70, c.lunits as i64);
        w.s(9, "$ANGBASE");
        w.f(50, grados(c.angbase));
        w.s(9, "$ANGDIR");
        w.i(70, c.angdir as i64);
        w.s(9, "$PDMODE");
        w.i(70, c.pdmode as i64);
        w.s(9, "$PDSIZE");
        w.f(40, c.pdsize);
        w.s(9, "$TILEMODE");
        w.i(70, if c.tilemode == 0 { 0 } else { 1 });
        if let (Some(a), Some(b)) = (c.pext_min, c.pext_max) {
            w.s(9, "$PEXTMIN");
            w.p3(10, a);
            w.s(9, "$PEXTMAX");
            w.p3(10, b);
        }
        w.s(9, "$HANDSEED");
        w.h(5, handseed);
        w.s(9, "$INSUNITS");
        w.i(70, c.insunits as i64);
        w.s(9, "$MEASUREMENT");
        w.i(
            70,
            c.medicion
                .unwrap_or(if matches!(c.insunits, 1 | 2 | 3 | 10) {
                    0
                } else {
                    1
                }) as i64,
        );
        w.s(9, "$LWDISPLAY");
        w.i(290, 0);
        w.s(0, "ENDSEC");
    }

    fn clases(&mut self) {
        let w = &mut self.w;
        w.s(0, "SECTION");
        w.s(2, "CLASSES");
        let mut clase = |dxf: &str, cpp: &str, app: &str, flags: i64, entidad: bool| {
            w.s(0, "CLASS");
            w.s(1, dxf);
            w.s(2, cpp);
            w.s(3, app);
            w.i(90, flags);
            w.i(91, 0);
            w.i(280, 0);
            w.i(281, entidad as i64);
        };
        clase(
            "ACDBDICTIONARYWDFLT",
            "AcDbDictionaryWithDefault",
            "ObjectDBX Classes",
            0,
            false,
        );
        clase(
            "ACDBPLACEHOLDER",
            "AcDbPlaceHolder",
            "ObjectDBX Classes",
            0,
            false,
        );
        clase("LAYOUT", "AcDbLayout", "ObjectDBX Classes", 0, false);
        if !self.imagenes.is_empty() {
            clase("IMAGE", "AcDbRasterImage", "ISM", 127, true);
            clase("IMAGEDEF", "AcDbRasterImageDef", "ISM", 0, false);
            clase(
                "IMAGEDEF_REACTOR",
                "AcDbRasterImageDefReactor",
                "ISM",
                1,
                false,
            );
            clase("RASTERVARIABLES", "AcDbRasterVariables", "ISM", 0, false);
        }
        w.s(0, "ENDSEC");
    }

    // ------------------------------------------------------------------------------------------------ tablas

    fn tabla(&mut self, nombre: &str, n: usize) -> u64 {
        let h = self.hs.nuevo();
        self.w.s(0, "TABLE");
        self.w.s(2, nombre);
        self.w.h(5, h);
        self.w.h(330, 0);
        self.w.s(100, "AcDbSymbolTable");
        self.w.i(70, n as i64);
        h
    }
    fn registro(&mut self, tipo: &str, h: u64, tabla: u64, sub: &str) {
        self.w.s(0, tipo);
        self.w.h(if tipo == "DIMSTYLE" { 105 } else { 5 }, h);
        self.w.h(330, tabla);
        self.w.s(100, "AcDbSymbolTableRecord");
        self.w.s(100, sub);
    }

    /// Los tipos de línea que hacen falta: los del plano, los que piden capas y entidades, y los tres de siempre.
    fn tipos_linea(&self) -> Vec<TipoLinea> {
        let mut v: Vec<TipoLinea> = Vec::new();
        let poner = |t: TipoLinea, v: &mut Vec<TipoLinea>| {
            if !t.nombre.trim().is_empty()
                && !v.iter().any(|x| x.nombre.eq_ignore_ascii_case(&t.nombre))
            {
                v.push(t);
            }
        };
        for n in ["ByBlock", "ByLayer", "Continuous"] {
            let t = self
                .d
                .tipos_linea
                .iter()
                .find(|t| t.nombre.eq_ignore_ascii_case(n))
                .cloned();
            let mut t = t.unwrap_or_else(|| TipoLinea {
                nombre: n.into(),
                descripcion: if n == "Continuous" {
                    "Solid line".into()
                } else {
                    String::new()
                },
                ..Default::default()
            });
            t.nombre = n.into();
            poner(t, &mut v);
        }
        for t in &self.d.tipos_linea {
            poner(t.clone(), &mut v);
        }
        let nombres = self
            .d
            .capas
            .iter()
            .map(|c| c.tipo_linea.clone())
            .chain(self.d.nombres_tipo_linea.iter().cloned());
        for n in nombres {
            poner(
                TipoLinea {
                    nombre: n,
                    ..Default::default()
                },
                &mut v,
            );
        }
        v
    }

    /// Los estilos de texto: los del plano y los que piden los textos (siempre Standard).
    fn estilos_texto(&self, bloques: &[&Bloque]) -> Vec<EstiloTexto> {
        let mut v: Vec<EstiloTexto> = Vec::new();
        let std = self
            .d
            .estilos_texto
            .iter()
            .find(|e| e.nombre.eq_ignore_ascii_case("Standard"))
            .cloned();
        let mut std = std.unwrap_or_else(|| EstiloTexto {
            nombre: "Standard".into(),
            fuente: "txt".into(),
            factor_ancho: 1.0,
            ..Default::default()
        });
        std.nombre = "Standard".into();
        v.push(std);
        for e in &self.d.estilos_texto {
            if !e.nombre.trim().is_empty()
                && !v.iter().any(|x| x.nombre.eq_ignore_ascii_case(&e.nombre))
            {
                v.push(e.clone());
            }
        }
        let pedir = |n: &str, v: &mut Vec<EstiloTexto>| {
            if !n.trim().is_empty() && !v.iter().any(|x| x.nombre.eq_ignore_ascii_case(n)) {
                v.push(EstiloTexto {
                    nombre: n.into(),
                    fuente: "txt".into(),
                    factor_ancho: 1.0,
                    ..Default::default()
                });
            }
        };
        for b in bloques {
            for e in &b.entidades {
                match &e.forma {
                    Forma::Texto(t) => pedir(&t.estilo, &mut v),
                    Forma::TextoM(t) => pedir(&t.estilo, &mut v),
                    Forma::DefAtributo(a) => pedir(&a.texto.estilo, &mut v),
                    Forma::Insercion(i) => {
                        for a in &i.atributos {
                            if let Forma::Atributo(a) = &a.forma {
                                pedir(&a.texto.estilo, &mut v);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        v
    }

    fn tablas(&mut self, bloques: &[&Bloque]) {
        self.w.s(0, "SECTION");
        self.w.s(2, "TABLES");
        // VPORT: la vista activa, en la extensión del modelo
        let t = self.tabla("VPORT", 1);
        let h = self.hs.nuevo();
        self.registro("VPORT", h, t, "AcDbViewportTableRecord");
        let c = &self.d.cabecera;
        let (centro, alto) = match (c.ext_min, c.ext_max) {
            (Some(a), Some(b)) if b[0] >= a[0] && b[1] >= a[1] => (
                [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0],
                ((b[1] - a[1]).max((b[0] - a[0]) * 0.6)).max(1e-6) * 1.1,
            ),
            _ => (
                [c.lim_max[0] / 2.0, c.lim_max[1] / 2.0],
                (c.lim_max[1] - c.lim_min[1]).abs().max(1.0),
            ),
        };
        let w = &mut self.w;
        w.s(2, "*Active");
        w.i(70, 0);
        w.p2(10, [0.0, 0.0]);
        w.p2(11, [1.0, 1.0]);
        w.p2(12, centro);
        w.p2(13, [0.0, 0.0]);
        w.p2(14, [10.0, 10.0]);
        w.p2(15, [10.0, 10.0]);
        w.p3(16, [0.0, 0.0, 1.0]);
        w.p3(17, [0.0, 0.0, 0.0]);
        w.f(40, alto);
        w.f(41, 1.6);
        w.f(42, 50.0);
        w.f(43, 0.0);
        w.f(44, 0.0);
        w.f(50, 0.0);
        w.f(51, 0.0);
        w.i(71, 0);
        w.i(72, 1000);
        w.i(73, 1);
        w.i(74, 3);
        w.i(75, 0);
        w.i(76, 0);
        w.i(77, 0);
        w.i(78, 0);
        w.s(0, "ENDTAB");

        // LTYPE
        let tipos = self.tipos_linea();
        let t = self.tabla("LTYPE", tipos.len());
        for tl in &tipos {
            let h = self.hs.nuevo();
            self.registro("LTYPE", h, t, "AcDbLinetypeTableRecord");
            let w = &mut self.w;
            w.t(2, &tl.nombre);
            w.i(70, 0);
            w.t(3, &tl.descripcion);
            w.i(72, 65);
            w.i(73, tl.trazos.len() as i64);
            let largo = if tl.largo > 0.0 {
                tl.largo
            } else {
                tl.trazos.iter().map(|x| x.abs()).sum()
            };
            w.f(40, largo);
            for x in &tl.trazos {
                w.f(49, *x);
                w.i(74, 0);
            }
        }
        self.w.s(0, "ENDTAB");

        // LAYER
        let mut capas: Vec<(usize, &Capa)> = self.d.capas.iter().enumerate().collect();
        let cero = Capa::cero();
        let falta_cero = !capas.iter().any(|(_, c)| c.nombre == "0");
        let t = self.tabla("LAYER", capas.len() + falta_cero as usize);
        if falta_cero {
            capas.insert(0, (usize::MAX, &cero));
        }
        for (i, c) in capas {
            let h = if i == usize::MAX {
                self.hs.nuevo()
            } else {
                self.hcapa_i[i]
            };
            self.registro("LAYER", h, t, "AcDbLayerTableRecord");
            let hn = self.h_normal;
            let w = &mut self.w;
            w.t(2, &c.nombre);
            w.i(70, (c.congelada as i64) | ((c.bloqueada as i64) << 2));
            let aci = match c.color {
                Color::Indice(i) => i as i64,
                Color::Rgb(_) => c.color.aci().clamp(1, 255) as i64,
                _ => 7,
            };
            w.i(62, if c.encendida { aci } else { -aci });
            if let Color::Rgb(rgb) = c.color {
                w.i(420, (rgb & 0xFF_FFFF) as i64);
            }
            w.t(
                6,
                if c.tipo_linea.trim().is_empty() {
                    "Continuous"
                } else {
                    &c.tipo_linea
                },
            );
            if !c.imprimible {
                w.i(290, 0);
            }
            w.i(
                370,
                if c.grosor == GROSOR_POR_CAPA || c.grosor == GROSOR_POR_BLOQUE {
                    GROSOR_NORMAL as i64
                } else {
                    c.grosor as i64
                },
            );
            w.h(390, hn);
        }
        self.w.s(0, "ENDTAB");

        // STYLE
        let estilos = self.estilos_texto(bloques);
        let t = self.tabla("STYLE", estilos.len());
        for e in &estilos {
            let h = self.hs.nuevo();
            self.registro("STYLE", h, t, "AcDbTextStyleTableRecord");
            let w = &mut self.w;
            w.t(2, &e.nombre);
            w.i(70, if e.es_forma { 1 } else { 0 });
            w.f(40, e.alto);
            w.f(
                41,
                if e.factor_ancho > 0.0 {
                    e.factor_ancho
                } else {
                    1.0
                },
            );
            w.f(50, grados(e.oblicuo));
            w.i(71, 0);
            w.f(42, if e.alto > 0.0 { e.alto } else { 2.5 });
            w.t(
                3,
                if e.fuente.is_empty() {
                    "txt"
                } else {
                    &e.fuente
                },
            );
            w.t(4, &e.fuente_grande);
            if let Some(f) = &e.familia_ttf {
                w.s(1001, "ACAD");
                w.t(1000, f);
                w.i(1071, 0);
            }
        }
        self.w.s(0, "ENDTAB");

        // VIEW y UCS, vacías
        self.tabla("VIEW", 0);
        self.w.s(0, "ENDTAB");
        self.tabla("UCS", 0);
        self.w.s(0, "ENDTAB");

        // APPID
        let t = self.tabla("APPID", 1);
        let h = self.hs.nuevo();
        self.registro("APPID", h, t, "AcDbRegAppTableRecord");
        self.w.s(2, "ACAD");
        self.w.i(70, 0);
        self.w.s(0, "ENDTAB");

        // DIMSTYLE: los que piden las cotas, con lo que dice la cabecera
        let t = self.tabla("DIMSTYLE", self.estilos_cota.len());
        self.w.s(100, "AcDbDimStyleTable");
        self.w.i(71, 0);
        let c = &self.d.cabecera;
        let (esc, asz, txt) = (
            if c.dimscale > 0.0 { c.dimscale } else { 1.0 },
            if c.dimasz > 0.0 { c.dimasz } else { 0.18 },
            if c.textsize > 0.0 { c.textsize } else { 2.5 },
        );
        for k in 0..self.estilos_cota.len() {
            let h = self.h_dimstyle[k];
            let n = self.estilos_cota[k].clone();
            self.registro("DIMSTYLE", h, t, "AcDbDimStyleTableRecord");
            let w = &mut self.w;
            w.t(2, &n);
            w.i(70, 0);
            w.f(40, esc);
            w.f(41, asz);
            w.f(140, txt.min(asz.max(txt)));
        }
        self.w.s(0, "ENDTAB");

        // BLOCK_RECORD
        let t = self.tabla("BLOCK_RECORD", bloques.len());
        for (bi, b) in bloques.iter().enumerate() {
            let h = self.hbr[bi];
            self.registro("BLOCK_RECORD", h, t, "AcDbBlockTableRecord");
            let lay = self.layouts.iter().find(|l| l.2 == bi).map(|l| l.3);
            let w = &mut self.w;
            w.t(2, &b.nombre);
            w.h(340, lay.unwrap_or(0));
            w.i(70, 0);
            w.i(280, 1);
            w.i(281, 0);
        }
        self.w.s(0, "ENDTAB");
        self.w.s(0, "ENDSEC");
    }

    // ----------------------------------------------------------------------------------------------- bloques

    fn bloques(&mut self, bloques: &[&Bloque]) {
        for (bi, b) in bloques.iter().enumerate() {
            let papel = b.es_papel();
            let br = self.hbr[bi];
            let h = self.hs.nuevo();
            let w = &mut self.w;
            w.s(0, "BLOCK");
            w.h(5, h);
            w.h(330, br);
            w.s(100, "AcDbEntity");
            if papel {
                w.i(67, 1);
            }
            w.s(8, "0");
            w.s(100, "AcDbBlockBegin");
            w.t(2, &b.nombre);
            let attdef = b
                .entidades
                .iter()
                .any(|e| matches!(e.forma, Forma::DefAtributo(_)));
            let flags = (b.anonimo as i64) | ((attdef as i64) << 1) | ((b.es_xref as i64) << 2);
            w.i(70, flags);
            w.p3(10, b.base);
            w.t(3, &b.nombre);
            w.t(1, &b.ruta_xref);
            // el espacio modelo y el papel activo van en ENTITIES
            if bi != self.i_modelo && bi != self.i_papel && !b.es_xref {
                for (k, e) in b.entidades.iter().enumerate() {
                    let he = self.hent[bi][k];
                    self.entidad(e, he, br, papel, Some(b));
                }
            }
            let h = self.hs.nuevo();
            let w = &mut self.w;
            w.s(0, "ENDBLK");
            w.h(5, h);
            w.h(330, br);
            w.s(100, "AcDbEntity");
            if papel {
                w.i(67, 1);
            }
            w.s(8, "0");
            w.s(100, "AcDbBlockEnd");
        }
    }

    fn entities(&mut self, bloques: &[&Bloque]) {
        for (bi, papel) in [(self.i_modelo, false), (self.i_papel, true)] {
            let b = bloques[bi];
            let br = self.hbr[bi];
            for (k, e) in b.entidades.iter().enumerate() {
                let he = self.hent[bi][k];
                self.entidad(e, he, br, papel, Some(b));
            }
        }
        // los puntos COGO de Civil 3D (no son entidades del plano): como POINT con su número
        if !self.d.puntos_cogo.is_empty() {
            let br = self.hbr[self.i_modelo];
            let alto = if self.d.cabecera.textsize > 0.0 {
                self.d.cabecera.textsize
            } else {
                2.5
            };
            for p in &self.d.puntos_cogo {
                let mut e = Entidad::nueva(Forma::Punto {
                    p: [p.x, p.y, p.z],
                    angulo: 0.0,
                });
                e.capa = u32::MAX;
                let h = self.hs.nuevo();
                self.comun_capa(&e, "POINT", h, br, false, "COGO");
                self.w.s(100, "AcDbPoint");
                self.w.p3(10, [p.x, p.y, p.z]);
                let h = self.hs.nuevo();
                self.comun_capa(&e, "TEXT", h, br, false, "COGO");
                self.w.s(100, "AcDbText");
                self.w.p3(10, [p.x + alto * 0.5, p.y + alto * 0.5, p.z]);
                self.w.f(40, alto);
                self.w.t(1, &p.numero.to_string());
                self.w.s(100, "AcDbText");
            }
        }
    }

    // --------------------------------------------------------------------------------------------- entidades

    /// El alto de un texto que no lo dice (0 no vale en un DXF): el de la cabecera.
    fn alto_texto(&self) -> f64 {
        if self.d.cabecera.textsize > 0.0 {
            self.d.cabecera.textsize
        } else {
            2.5
        }
    }

    fn nombre_capa(&self, e: &Entidad) -> &str {
        &self.d.capa_de(e).nombre
    }

    fn comun(&mut self, e: &Entidad, tipo: &str, h: u64, owner: u64, papel: bool) {
        let capa = self.nombre_capa(e).to_string();
        self.comun_capa(
            e,
            tipo,
            h,
            owner,
            papel,
            if capa.is_empty() { "0" } else { &capa },
        );
    }

    fn comun_capa(&mut self, e: &Entidad, tipo: &str, h: u64, owner: u64, papel: bool, capa: &str) {
        let lt = match e.tipo_linea {
            RefTipoLinea::PorCapa => None,
            RefTipoLinea::PorBloque => Some("ByBlock".to_string()),
            RefTipoLinea::Nombre(_) => self.d.nombre_tipo_linea(e.tipo_linea).map(str::to_string),
        };
        let w = &mut self.w;
        w.s(0, tipo);
        w.h(5, h);
        w.h(330, owner);
        w.s(100, "AcDbEntity");
        if papel {
            w.i(67, 1);
        }
        w.t(8, capa);
        if let Some(lt) = lt.filter(|l| !l.is_empty()) {
            w.t(6, &lt);
        }
        match e.color {
            Color::PorCapa => {}
            Color::PorBloque => w.i(62, 0),
            Color::Indice(i) => w.i(62, i as i64),
            Color::Rgb(c) => {
                w.i(62, e.color.aci().clamp(1, 255) as i64);
                w.i(420, (c & 0xFF_FFFF) as i64);
            }
        }
        if e.grosor != GROSOR_POR_CAPA {
            w.i(370, e.grosor as i64);
        }
        if e.escala_tipo_linea != 1.0 && e.escala_tipo_linea > 0.0 {
            w.f(48, e.escala_tipo_linea);
        }
        if e.invisible {
            w.i(60, 1);
        }
        if let Some(t) = e.transparencia {
            w.i(440, (0x0200_0000u32 | (255 - t as u32)) as i64);
        }
    }

    /// El espesor (39) y, para LINE y POINT, su extrusión (210).
    fn espesor(&mut self, e: &Entidad, con_extrusion: bool) {
        if let Some(Geom3d::Espesor { espesor, extrusion }) = e.tres_d.as_deref() {
            self.w.f(39, *espesor);
            if con_extrusion {
                self.w.normal(*extrusion);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn texto(
        &mut self,
        e: &Entidad,
        t: &Texto,
        tipo: &str,
        at: Option<&Atributo>,
        h: u64,
        owner: u64,
        papel: bool,
    ) {
        self.comun(e, tipo, h, owner, papel);
        self.w.s(100, "AcDbText");
        self.espesor(e, false);
        let alto_def = self.alto_texto();
        let w = &mut self.w;
        w.p3(10, t.pos);
        w.f(40, if t.alto > 0.0 { t.alto } else { alto_def });
        w.t(1, &t.texto);
        if t.giro != 0.0 {
            w.f(50, grados(t.giro));
        }
        if t.factor_ancho != 1.0 && t.factor_ancho > 0.0 {
            w.f(41, t.factor_ancho);
        }
        if t.oblicuo != 0.0 {
            w.f(51, grados(t.oblicuo));
        }
        w.t(
            7,
            if t.estilo.is_empty() {
                "Standard"
            } else {
                &t.estilo
            },
        );
        if t.volteo != 0 {
            w.i(71, t.volteo as i64);
        }
        if t.alin_h != 0 {
            w.i(72, t.alin_h as i64);
        }
        if let Some(a) = t.alineado {
            w.p3(11, a);
        }
        w.normal(t.normal);
        match (tipo, at) {
            ("ATTDEF", Some(a)) => {
                w.s(100, "AcDbAttributeDefinition");
                w.t(3, &a.pregunta);
                w.t(2, &a.etiqueta);
                w.i(70, (a.invisible as i64) | ((a.constante as i64) << 1));
                if t.alin_v != 0 {
                    w.i(74, t.alin_v as i64);
                }
            }
            ("ATTRIB", Some(a)) => {
                w.s(100, "AcDbAttribute");
                w.t(2, &a.etiqueta);
                w.i(70, (a.invisible as i64) | ((a.constante as i64) << 1));
                if t.alin_v != 0 {
                    w.i(74, t.alin_v as i64);
                }
            }
            _ => {
                w.s(100, "AcDbText");
                if t.alin_v != 0 {
                    w.i(73, t.alin_v as i64);
                }
            }
        }
    }

    fn mtext(&mut self, e: &Entidad, t: &TextoM, h: u64, owner: u64, papel: bool) {
        self.comun(e, "MTEXT", h, owner, papel);
        let alto_def = self.alto_texto();
        let w = &mut self.w;
        w.s(100, "AcDbMText");
        w.p3(10, t.pos);
        w.f(40, if t.alto > 0.0 { t.alto } else { alto_def });
        w.f(41, t.ancho.max(0.0));
        w.i(71, t.adjunto.clamp(1, 9) as i64);
        w.i(72, 1);
        // el texto en trozos de 250 bytes (los 3 primero, el último en 1), sin cortar un \U+XXXX
        let b = cp1252(&t.texto, true);
        let mut trozos: Vec<&[u8]> = Vec::new();
        let mut i = 0;
        while b.len() - i > 250 {
            let mut fin = i + 250;
            // no partir un «\U+XXXX» ni un «\P»
            if let Some(k) = b[fin.saturating_sub(7)..fin]
                .iter()
                .rposition(|&c| c == b'\\')
            {
                let k = fin.saturating_sub(7) + k;
                if k > i {
                    fin = k;
                }
            }
            trozos.push(&b[i..fin]);
            i = fin;
        }
        for x in &trozos {
            w.b(3, x);
        }
        w.b(1, &b[i..]);
        w.t(
            7,
            if t.estilo.is_empty() {
                "Standard"
            } else {
                &t.estilo
            },
        );
        w.normal(t.normal);
        match t.direccion {
            Some(d) if d[0] != 0.0 || d[1] != 0.0 || d[2] != 0.0 => w.p3(11, d),
            _ => {
                if t.giro != 0.0 {
                    w.f(50, t.giro);
                }
            }
        }
        w.i(73, 1);
        w.f(
            44,
            if t.interlineado > 0.0 {
                t.interlineado
            } else {
                1.0
            },
        );
    }

    fn polilinea_3d(
        &mut self,
        e: &Entidad,
        pts: &[P3],
        cerrada: bool,
        h: u64,
        owner: u64,
        papel: bool,
    ) {
        self.comun(e, "POLYLINE", h, owner, papel);
        self.w.s(100, "AcDb3dPolyline");
        self.w.i(66, 1);
        self.w.p3(10, [0.0; 3]);
        self.w.i(70, 8 | cerrada as i64);
        for p in pts {
            let hv = self.hs.nuevo();
            self.comun(e, "VERTEX", hv, h, papel);
            self.w.s(100, "AcDbVertex");
            self.w.s(100, "AcDb3dPolylineVertex");
            self.w.p3(10, *p);
            self.w.i(70, 32);
        }
        let hs = self.hs.nuevo();
        self.comun(e, "SEQEND", hs, h, papel);
    }

    fn malla_caras(
        &mut self,
        e: &Entidad,
        vertices: &[P3],
        caras: &[[i32; 4]],
        h: u64,
        owner: u64,
        papel: bool,
    ) {
        self.comun(e, "POLYLINE", h, owner, papel);
        self.w.s(100, "AcDbPolyFaceMesh");
        self.w.i(66, 1);
        self.w.p3(10, [0.0; 3]);
        self.w.i(70, 64);
        self.w.i(71, vertices.len() as i64);
        self.w.i(72, caras.len() as i64);
        for p in vertices {
            let hv = self.hs.nuevo();
            self.comun(e, "VERTEX", hv, h, papel);
            self.w.s(100, "AcDbVertex");
            self.w.s(100, "AcDbPolyFaceMeshVertex");
            self.w.p3(10, *p);
            self.w.i(70, 192);
        }
        for c in caras {
            let hv = self.hs.nuevo();
            self.comun(e, "VERTEX", hv, h, papel);
            self.w.s(100, "AcDbFaceRecord");
            self.w.p3(10, [0.0; 3]);
            self.w.i(70, 128);
            for (k, i) in c.iter().enumerate() {
                if *i != 0 {
                    self.w.i(71 + k as i32, *i as i64);
                }
            }
        }
        let hs = self.hs.nuevo();
        self.comun(e, "SEQEND", hs, h, papel);
    }

    #[allow(clippy::too_many_arguments)]
    fn lider(
        &mut self,
        e: &Entidad,
        vertices: &[P3],
        flecha: bool,
        estilo: &str,
        h: u64,
        owner: u64,
        papel: bool,
    ) {
        self.comun(e, "LEADER", h, owner, papel);
        let est = self
            .estilos_cota
            .iter()
            .find(|x| x.eq_ignore_ascii_case(estilo))
            .cloned()
            .unwrap_or_else(|| "Standard".into());
        let w = &mut self.w;
        w.s(100, "AcDbLeader");
        w.t(3, &est);
        w.i(71, flecha as i64);
        w.i(72, 0);
        w.i(73, 3);
        w.i(74, 0);
        w.i(75, 0);
        w.f(40, 0.0);
        w.f(41, 0.0);
        w.i(76, vertices.len() as i64);
        for v in vertices {
            w.p3(10, *v);
        }
    }

    fn insert(&mut self, e: &Entidad, i: &Insercion, h: u64, owner: u64, papel: bool) {
        self.comun(e, "INSERT", h, owner, papel);
        let minsert = i.columnas > 1 || i.filas > 1;
        let w = &mut self.w;
        w.s(
            100,
            if minsert {
                "AcDbMInsertBlock"
            } else {
                "AcDbBlockReference"
            },
        );
        if !i.atributos.is_empty() {
            w.i(66, 1);
        }
        w.t(2, &i.bloque);
        w.p3(10, i.pos);
        if i.escala[0] != 1.0 {
            w.f(41, i.escala[0]);
        }
        if i.escala[1] != 1.0 {
            w.f(42, i.escala[1]);
        }
        if i.escala[2] != 1.0 {
            w.f(43, i.escala[2]);
        }
        if i.giro != 0.0 {
            w.f(50, grados(i.giro));
        }
        if minsert {
            w.i(70, i.columnas as i64);
            w.i(71, i.filas as i64);
            w.f(44, i.esp_columnas);
            w.f(45, i.esp_filas);
        }
        w.normal(i.normal);
        if !i.atributos.is_empty() {
            for a in &i.atributos {
                if let Forma::Atributo(at) = &a.forma {
                    let ha = self.hs.conservar(a.handle);
                    self.texto(a, &at.texto, "ATTRIB", Some(at), ha, h, papel);
                }
            }
            let hs = self.hs.nuevo();
            self.comun(e, "SEQEND", hs, h, papel);
        }
    }

    fn cota(&mut self, e: &Entidad, c: &Cota, h: u64, owner: u64, papel: bool) -> bool {
        if c.bloque.is_empty() || self.d.bloque(&c.bloque).is_none() || c.tipo > 6 {
            return false;
        }
        self.comun(e, "DIMENSION", h, owner, papel);
        let est = self
            .estilos_cota
            .iter()
            .find(|x| x.eq_ignore_ascii_case(&c.estilo))
            .cloned()
            .unwrap_or_else(|| "Standard".into());
        let w = &mut self.w;
        w.s(100, "AcDbDimension");
        w.t(2, &c.bloque);
        w.p3(10, c.def);
        w.p3(11, c.medio_texto);
        // 32: el bloque es solo de esta cota; 128: el texto en su sitio (no el de por defecto)
        // 64: la cota de ordenada mide la X
        w.i(
            70,
            c.tipo as i64 | 32 | 128 | if c.tipo == 6 && c.ordenada_x { 64 } else { 0 },
        );
        if !c.texto.is_empty() {
            w.t(1, &c.texto);
        }
        w.t(3, &est);
        if let Some(m) = c.medida {
            w.f(42, m);
        }
        w.normal(c.normal);
        match c.tipo {
            0 | 1 => {
                w.s(100, "AcDbAlignedDimension");
                w.p3(13, c.p13);
                w.p3(14, c.p14);
                if c.tipo == 0 {
                    w.f(50, grados(c.giro));
                    w.s(100, "AcDbRotatedDimension");
                }
            }
            2 => {
                w.s(100, "AcDb2LineAngularDimension");
                w.p3(13, c.p13);
                w.p3(14, c.p14);
                w.p3(15, c.p15);
                // el punto del arco (los planos leídos antes de tenerlo, sin él: el medio del texto)
                w.p3(
                    16,
                    if c.p16 == [0.0; 3] {
                        c.medio_texto
                    } else {
                        c.p16
                    },
                );
            }
            5 => {
                w.s(100, "AcDb3PointAngularDimension");
                w.p3(13, c.p13);
                w.p3(14, c.p14);
                w.p3(15, c.p15);
            }
            3 => {
                w.s(100, "AcDbDiametricDimension");
                w.p3(15, c.p15);
                w.f(40, 0.0);
            }
            4 => {
                w.s(100, "AcDbRadialDimension");
                w.p3(15, c.p15);
                w.f(40, 0.0);
            }
            _ => {
                w.s(100, "AcDbOrdinateDimension");
                w.p3(13, c.p13);
                w.p3(14, c.p14);
            }
        }
        true
    }

    fn sombreado(&mut self, e: &Entidad, s: &Sombreado, h: u64, owner: u64, papel: bool) {
        self.comun(e, "HATCH", h, owner, papel);
        let w = &mut self.w;
        w.s(100, "AcDbHatch");
        w.p3(10, [0.0, 0.0, s.elevacion]);
        w.p3(210, s.normal);
        w.t(
            2,
            if s.patron.is_empty() {
                if s.solido {
                    "SOLID"
                } else {
                    "ANSI31"
                }
            } else {
                &s.patron
            },
        );
        w.i(70, s.solido as i64);
        w.i(71, 0);
        w.i(91, s.contornos.len() as i64);
        for c in &s.contornos {
            let poli = c.bordes.len() == 1 && matches!(c.bordes[0], Borde::Polilinea { .. });
            let flags = if poli { c.flags | 2 } else { c.flags & !2 };
            w.i(92, flags as i64);
            if poli {
                if let Borde::Polilinea { vertices, cerrada } = &c.bordes[0] {
                    let bultos = vertices.iter().any(|v| v[2] != 0.0);
                    w.i(72, bultos as i64);
                    w.i(73, *cerrada as i64);
                    w.i(93, vertices.len() as i64);
                    for v in vertices {
                        w.p2(10, [v[0], v[1]]);
                        if bultos {
                            w.f(42, v[2]);
                        }
                    }
                }
            } else {
                // bordes sueltos; una polilínea dentro de otros bordes, en tramos rectos y arcos
                let mut bordes: Vec<Borde> = Vec::new();
                for b in &c.bordes {
                    match b {
                        Borde::Polilinea { vertices, cerrada } => {
                            let n = vertices.len();
                            let tramos = if *cerrada { n } else { n.saturating_sub(1) };
                            for k in 0..tramos {
                                let a = vertices[k];
                                let z = vertices[(k + 1) % n];
                                bordes.push(borde_bulto([a[0], a[1]], [z[0], z[1]], a[2]));
                            }
                        }
                        otro => bordes.push(otro.clone()),
                    }
                }
                w.i(93, bordes.len() as i64);
                for b in &bordes {
                    match b {
                        Borde::Linea { a, b } => {
                            w.i(72, 1);
                            w.p2(10, *a);
                            w.p2(11, *b);
                        }
                        Borde::Arco {
                            centro,
                            radio,
                            inicio,
                            fin,
                            antihorario,
                        } => {
                            w.i(72, 2);
                            w.p2(10, *centro);
                            w.f(40, *radio);
                            w.f(50, grados(*inicio));
                            w.f(51, grados(*fin));
                            w.i(73, *antihorario as i64);
                        }
                        Borde::Elipse {
                            centro,
                            eje,
                            razon,
                            inicio,
                            fin,
                            antihorario,
                        } => {
                            w.i(72, 3);
                            w.p2(10, *centro);
                            w.p2(11, *eje);
                            w.f(40, *razon);
                            w.f(50, grados(*inicio));
                            w.f(51, grados(*fin));
                            w.i(73, *antihorario as i64);
                        }
                        Borde::Spline {
                            grado,
                            nudos,
                            control,
                            pesos,
                        } => {
                            let racional = !pesos.is_empty() && pesos.len() == control.len();
                            w.i(72, 4);
                            w.i(94, *grado as i64);
                            w.i(73, racional as i64);
                            w.i(74, 0);
                            w.i(95, nudos.len() as i64);
                            w.i(96, control.len() as i64);
                            for k in nudos {
                                w.f(40, *k);
                            }
                            for (k, p) in control.iter().enumerate() {
                                w.p2(10, *p);
                                if racional {
                                    w.f(42, pesos[k]);
                                }
                            }
                        }
                        Borde::Polilinea { .. } => {}
                    }
                }
            }
            w.i(97, 0);
        }
        w.i(75, 0);
        w.i(76, 1);
        if !s.solido {
            w.f(52, grados(s.angulo));
            w.f(41, if s.escala != 0.0 { s.escala } else { 1.0 });
            w.i(77, 0);
            w.i(78, s.lineas.len() as i64);
            for l in &s.lineas {
                w.f(53, grados(l.angulo));
                w.f(43, l.base[0]);
                w.f(44, l.base[1]);
                w.f(45, l.desplazamiento[0]);
                w.f(46, l.desplazamiento[1]);
                w.i(79, l.trazos.len() as i64);
                for t in &l.trazos {
                    w.f(49, *t);
                }
            }
        }
        w.i(98, 0);
        if let Some(g) = &s.degradado {
            // el modelo no guarda los colores del degradado: los de la entidad
            let rgb = e
                .color
                .rgb()
                .or_else(|| self.d.capa_de(e).color.rgb())
                .unwrap_or(0x808080);
            w.i(450, 1);
            w.i(451, 0);
            w.i(452, 0);
            w.i(453, 2);
            w.f(460, 0.0);
            w.f(461, 0.0);
            w.f(462, 0.0);
            w.f(463, 0.0);
            w.i(63, 5);
            w.i(421, rgb as i64);
            w.f(463, 1.0);
            w.i(63, 7);
            w.i(421, 0xFFFFFF);
            w.t(470, if g.is_empty() { "LINEAR" } else { g });
        }
    }

    fn ventana(&mut self, e: &Entidad, v: &Ventana, id: i32, h: u64, owner: u64) {
        self.comun(e, "VIEWPORT", h, owner, true);
        let congeladas: Vec<u64> = v
            .capas_congeladas
            .iter()
            .filter_map(|c| self.hcapa.get(c).copied())
            .collect();
        let recorte = (v.recorte != 0
            && self.hs.usados.contains(&v.recorte)
            && self.hent.iter().any(|b| b.contains(&v.recorte)))
        .then_some(v.recorte);
        let w = &mut self.w;
        w.s(100, "AcDbViewport");
        w.p3(10, v.centro);
        w.f(40, v.ancho);
        w.f(41, v.alto);
        w.i(68, if v.estado & 0x20000 != 0 { -1 } else { 1 });
        w.i(69, id as i64);
        w.p2(12, v.centro_vista);
        w.p2(13, [0.0, 0.0]);
        w.p2(14, [10.0, 10.0]);
        w.p2(15, [10.0, 10.0]);
        w.p3(16, v.direccion);
        w.p3(17, v.objetivo);
        w.f(42, 50.0);
        w.f(43, 0.0);
        w.f(44, 0.0);
        w.f(
            45,
            if v.alto_vista > 0.0 {
                v.alto_vista
            } else {
                v.alto.max(1e-6)
            },
        );
        w.f(50, 0.0);
        w.f(51, grados(v.giro));
        w.i(72, 1000);
        for c in congeladas {
            w.h(331, c);
        }
        w.i(
            90,
            v.estado as i64 | if recorte.is_some() { 0x10000 } else { 0 },
        );
        if let Some(r) = recorte {
            w.h(340, r);
        }
        w.s(1, "");
        w.i(281, 0);
        w.i(71, 1);
        w.i(74, 0);
        w.p3(110, [0.0; 3]);
        w.p3(111, [1.0, 0.0, 0.0]);
        w.p3(112, [0.0, 1.0, 0.0]);
        w.i(79, 0);
        w.f(146, 0.0);
        w.i(170, 0);
    }

    fn imagen(&mut self, e: &Entidad, im: &Imagen, h: u64, owner: u64, papel: bool) {
        let k = self
            .imagenes
            .iter()
            .position(|i| i.0 == im.ruta)
            .unwrap_or(0);
        let reactor = self.hs.nuevo();
        let def = self.imagenes[k].1;
        self.imagenes[k].2.push(reactor);
        self.imagenes[k].2.push(h);
        self.comun(e, "IMAGE", h, owner, papel);
        let w = &mut self.w;
        w.s(100, "AcDbRasterImage");
        w.i(90, 0);
        w.p3(10, im.pos);
        w.p3(11, im.u);
        w.p3(12, im.v);
        w.p2(13, im.tamano);
        w.h(340, def);
        w.i(70, 7);
        w.i(280, 0);
        w.i(281, 50);
        w.i(282, 50);
        w.i(283, 0);
        w.h(360, reactor);
        w.i(71, 1);
        w.i(91, 2);
        w.p2(14, [-0.5, -0.5]);
        w.p2(14, [im.tamano[0] - 0.5, im.tamano[1] - 0.5]);
    }

    /// Un 3DSOLID, REGION o BODY con su SAT (texto), cifrado como en el DXF.
    fn acis(&mut self, e: &Entidad, tipo: &str, sat: &[u8], h: u64, owner: u64, papel: bool) {
        self.comun(e, tipo, h, owner, papel);
        self.w.s(100, "AcDbModelerGeometry");
        self.w.i(70, 1);
        for linea in sat.split(|&c| c == b'\n') {
            let l: Vec<u8> = linea
                .iter()
                .filter(|&&c| c != b'\r')
                .map(|&c| {
                    if (0x21..=0x7E).contains(&c) {
                        0x9F - c
                    } else {
                        c
                    }
                })
                .collect();
            let mut trozos = l.chunks(255);
            self.w.b(1, trozos.next().unwrap_or(&[]));
            for t in trozos {
                self.w.b(3, t);
            }
        }
        if tipo == "3DSOLID" {
            self.w.s(100, "AcDb3dSolid");
        }
    }

    /// Una entidad. `h`: su handle escrito; `owner`: el BLOCK_RECORD de su bloque.
    fn entidad(&mut self, e: &Entidad, h: u64, owner: u64, papel: bool, bloque: Option<&Bloque>) {
        match &e.forma {
            Forma::Linea { a, b } => {
                self.comun(e, "LINE", h, owner, papel);
                self.w.s(100, "AcDbLine");
                self.espesor(e, false);
                self.w.p3(10, *a);
                self.w.p3(11, *b);
                if let Some(Geom3d::Espesor { extrusion, .. }) = e.tres_d.as_deref() {
                    self.w.normal(*extrusion);
                }
            }
            Forma::Punto { p, angulo } => {
                self.comun(e, "POINT", h, owner, papel);
                self.w.s(100, "AcDbPoint");
                self.w.p3(10, *p);
                self.espesor(e, true);
                if *angulo != 0.0 {
                    self.w.f(50, grados(*angulo));
                }
            }
            Forma::Circulo {
                centro,
                radio,
                normal,
            } => {
                self.comun(e, "CIRCLE", h, owner, papel);
                self.w.s(100, "AcDbCircle");
                self.espesor(e, false);
                self.w.p3(10, *centro);
                self.w.f(40, *radio);
                self.w.normal(*normal);
            }
            Forma::Arco {
                centro,
                radio,
                inicio,
                fin,
                normal,
            } => {
                self.comun(e, "ARC", h, owner, papel);
                self.w.s(100, "AcDbCircle");
                self.espesor(e, false);
                self.w.p3(10, *centro);
                self.w.f(40, *radio);
                self.w.normal(*normal);
                self.w.s(100, "AcDbArc");
                self.w.f(50, grados(*inicio));
                self.w.f(51, grados(*fin));
            }
            Forma::Elipse(x) => {
                self.comun(e, "ELLIPSE", h, owner, papel);
                let w = &mut self.w;
                w.s(100, "AcDbEllipse");
                w.p3(10, x.centro);
                w.p3(11, x.eje);
                w.p3(210, x.normal);
                w.f(40, x.razon);
                w.f(41, x.inicio);
                w.f(42, x.fin);
            }
            Forma::Polilinea {
                tipo: TipoPolilinea::Ligera,
                vertices,
                cerrada,
                elevacion,
                ancho_constante,
                normal,
            } => {
                self.comun(e, "LWPOLYLINE", h, owner, papel);
                let anchos = vertices.tiene_anchos();
                let bultos = vertices.tiene_bultos();
                self.w.s(100, "AcDbPolyline");
                self.w.i(90, vertices.len() as i64);
                self.w.i(70, *cerrada as i64);
                if !anchos {
                    self.w.f(43, *ancho_constante);
                }
                if *elevacion != 0.0 {
                    self.w.f(38, *elevacion);
                }
                self.espesor(e, false);
                for v in vertices.iter() {
                    self.w.p2(10, [v.p[0], v.p[1]]);
                    if anchos {
                        self.w.f(40, v.ancho_ini);
                        self.w.f(41, v.ancho_fin);
                    }
                    if bultos && v.bulto != 0.0 {
                        self.w.f(42, v.bulto);
                    }
                }
                self.w.normal(*normal);
            }
            Forma::Polilinea {
                tipo: TipoPolilinea::D2,
                vertices,
                cerrada,
                elevacion,
                ancho_constante,
                normal,
            } => {
                self.comun(e, "POLYLINE", h, owner, papel);
                self.w.s(100, "AcDb2dPolyline");
                self.w.i(66, 1);
                self.w.p3(10, [0.0, 0.0, *elevacion]);
                self.espesor(e, false);
                self.w.i(70, *cerrada as i64);
                if *ancho_constante != 0.0 {
                    self.w.f(40, *ancho_constante);
                    self.w.f(41, *ancho_constante);
                }
                self.w.normal(*normal);
                for v in vertices.iter() {
                    let hv = self.hs.nuevo();
                    self.comun(e, "VERTEX", hv, h, papel);
                    self.w.s(100, "AcDbVertex");
                    self.w.s(100, "AcDb2dVertex");
                    self.w.p3(10, [v.p[0], v.p[1], *elevacion]);
                    if v.ancho_ini != 0.0 || v.ancho_fin != 0.0 {
                        self.w.f(40, v.ancho_ini);
                        self.w.f(41, v.ancho_fin);
                    }
                    if v.bulto != 0.0 {
                        self.w.f(42, v.bulto);
                    }
                    self.w.i(70, 0);
                }
                let hs = self.hs.nuevo();
                self.comun(e, "SEQEND", hs, h, papel);
            }
            Forma::Polilinea {
                tipo: TipoPolilinea::D3,
                vertices,
                cerrada,
                ..
            } => {
                let pts: Vec<P3> = vertices.iter().map(|v| v.p).collect();
                self.polilinea_3d(e, &pts, *cerrada, h, owner, papel);
            }
            Forma::Malla { vertices, caras } => {
                self.malla_caras(e, vertices, caras, h, owner, papel)
            }
            Forma::Spline(s) if s.control.len() < 2 && s.ajuste.len() < 2 => {}
            Forma::Spline(s) => {
                self.comun(e, "SPLINE", h, owner, papel);
                let racional = !s.pesos.is_empty() && s.pesos.iter().any(|p| *p != 1.0);
                let plana = s
                    .control
                    .iter()
                    .chain(s.ajuste.iter())
                    .all(|p| p[2] == s.control.first().map_or(0.0, |q| q[2]));
                let w = &mut self.w;
                w.s(100, "AcDbSpline");
                w.p3(210, s.normal);
                w.i(
                    70,
                    (s.cerrada as i64) | ((racional as i64) << 2) | ((plana as i64) << 3),
                );
                w.i(71, s.grado as i64);
                w.i(72, s.nudos.len() as i64);
                w.i(73, s.control.len() as i64);
                w.i(74, s.ajuste.len() as i64);
                w.f(42, 1e-10);
                w.f(43, 1e-10);
                w.f(44, 1e-10);
                for k in &s.nudos {
                    w.f(40, *k);
                }
                if racional {
                    for p in &s.pesos {
                        w.f(41, *p);
                    }
                }
                for p in &s.control {
                    w.p3(10, *p);
                }
                for p in &s.ajuste {
                    w.p3(11, *p);
                }
            }
            Forma::Texto(t) => self.texto(e, t, "TEXT", None, h, owner, papel),
            Forma::DefAtributo(a) => self.texto(e, &a.texto, "ATTDEF", Some(a), h, owner, papel),
            Forma::Atributo(a) => {
                // un ATTRIB suelto (no debería pasar): como texto
                self.texto(e, &a.texto, "TEXT", None, h, owner, papel);
            }
            Forma::TextoM(t) => self.mtext(e, t, h, owner, papel),
            Forma::Insercion(i) => self.insert(e, i, h, owner, papel),
            Forma::Cota(c) => {
                if !self.cota(e, c, h, owner, papel) {
                    if !c.bloque.is_empty() && self.d.bloque(&c.bloque).is_some() {
                        // longitud de arco y radio grande (no son DIMENSION en el DXF 2004): su dibujo como bloque
                        let i = Insercion {
                            bloque: c.bloque.clone(),
                            escala: [1.0; 3],
                            normal: Z,
                            columnas: 1,
                            filas: 1,
                            ..Default::default()
                        };
                        self.insert(e, &i, h, owner, papel);
                    }
                }
            }
            Forma::Sombreado(s) => self.sombreado(e, s, h, owner, papel),
            Forma::Solido(s) => {
                self.comun(e, "SOLID", h, owner, papel);
                self.w.s(100, "AcDbTrace");
                for (k, q) in s.esquinas.iter().enumerate() {
                    self.w.p3(10 + k as i32, *q);
                }
                self.espesor(e, false);
                self.w.normal(s.normal);
            }
            Forma::Cara3d(c) => {
                self.comun(e, "3DFACE", h, owner, papel);
                self.w.s(100, "AcDbFace");
                for (k, q) in c.esquinas.iter().enumerate() {
                    self.w.p3(10 + k as i32, *q);
                }
                if c.invisibles != 0 {
                    self.w.i(70, c.invisibles as i64);
                }
            }
            Forma::Lider {
                vertices,
                flecha,
                estilo,
            } => {
                if vertices.len() >= 2 {
                    self.lider(e, vertices, *flecha, estilo, h, owner, papel);
                }
            }
            Forma::LiderM(m) => {
                // el DXF 2004 no tiene MULTILEADER: sus líneas como LEADER, su texto como MTEXT y su bloque
                let mut primero = true;
                for l in m.lineas.iter().filter(|l| l.len() >= 2) {
                    let hl = if primero { h } else { self.hs.nuevo() };
                    primero = false;
                    self.lider(e, l, m.flecha >= 0.0, "Standard", hl, owner, papel);
                }
                if let Some(t) = &m.texto {
                    let tm = TextoM {
                        texto: t.clone(),
                        pos: m.pos_texto,
                        alto: if m.alto_texto > 0.0 {
                            m.alto_texto
                        } else {
                            2.5
                        },
                        adjunto: 1,
                        interlineado: 1.0,
                        normal: Z,
                        ..Default::default()
                    };
                    let ht = if primero { h } else { self.hs.nuevo() };
                    primero = false;
                    self.mtext(e, &tm, ht, owner, papel);
                }
                if let Some(b) = m.bloque.as_ref().filter(|b| self.d.bloque(b).is_some()) {
                    let i = Insercion {
                        bloque: b.clone(),
                        pos: m.pos_bloque,
                        escala: [1.0; 3],
                        normal: Z,
                        columnas: 1,
                        filas: 1,
                        ..Default::default()
                    };
                    let hb = if primero { h } else { self.hs.nuevo() };
                    self.insert(e, &i, hb, owner, papel);
                }
            }
            Forma::Ventana(v) => {
                if papel {
                    // el número de cada ventana: la primera de la presentación es la del papel (1)
                    let id = bloque.map_or(1, |b| {
                        b.entidades
                            .iter()
                            .filter(|x| matches!(x.forma, Forma::Ventana(_)))
                            .position(|x| std::ptr::eq(x, e))
                            .map_or(1, |k| k as i32 + 1)
                    });
                    self.ventana(e, v, id, h, owner);
                }
            }
            Forma::Imagen(im) => self.imagen(e, im, h, owner, papel),
            Forma::Rayo { origen, dir } => {
                self.comun(e, "RAY", h, owner, papel);
                self.w.s(100, "AcDbRay");
                self.w.p3(10, *origen);
                self.w.p3(11, *dir);
            }
            Forma::LineaX { origen, dir } => {
                self.comun(e, "XLINE", h, owner, papel);
                self.w.s(100, "AcDbXline");
                self.w.p3(10, *origen);
                self.w.p3(11, *dir);
            }
            Forma::Desconocida { tipo, .. } => {
                let t = tipo.to_ascii_uppercase();
                match e.tres_d.as_deref() {
                    Some(Geom3d::Acis(a))
                        if !a.binario
                            && matches!(t.as_str(), "3DSOLID" | "REGION" | "BODY")
                            && !a.bytes.is_empty() =>
                    {
                        let sat = a.bytes.clone();
                        self.acis(e, &t, &sat, h, owner, papel);
                    }
                    Some(Geom3d::Subd(m)) if t == "MESH" && !m.caras.is_empty() => {
                        // la caja de control, como malla de caras (de 4 en 4: las de más lados, en abanico)
                        let mut caras: Vec<[i32; 4]> = Vec::new();
                        for c in &m.caras {
                            let ix: Vec<i32> = c.iter().map(|&i| i as i32 + 1).collect();
                            if ix.len() <= 4 {
                                caras.push([ix[0], ix[1], ix[2], *ix.get(3).unwrap_or(&0)]);
                            } else {
                                for k in 1..ix.len() - 1 {
                                    caras.push([ix[0], ix[k], ix[k + 1], 0]);
                                }
                            }
                        }
                        self.malla_caras(e, &m.vertices, &caras, h, owner, papel);
                    }
                    _ => {}
                }
            }
        }
    }

    // ---------------------------------------------------------------------------------------------- objetos

    fn diccionario(&mut self, h: u64, owner: u64, entradas: &[(String, u64)]) {
        let w = &mut self.w;
        w.s(0, "DICTIONARY");
        w.h(5, h);
        w.h(330, owner);
        w.s(100, "AcDbDictionary");
        w.i(281, 1);
        for (n, x) in entradas {
            w.t(3, n);
            w.h(350, *x);
        }
    }

    fn objetos(&mut self, _bloques: &[&Bloque]) {
        let raiz = self.h_dic_raiz;
        let mut e = vec![
            ("ACAD_GROUP".to_string(), self.h_dic_group),
            ("ACAD_LAYOUT".to_string(), self.h_dic_layout),
            ("ACAD_MLINESTYLE".to_string(), self.h_dic_mline),
            ("ACAD_PLOTSTYLENAME".to_string(), self.h_dic_plotstyle),
        ];
        if !self.imagenes.is_empty() {
            e.push(("ACAD_IMAGE_DICT".into(), self.h_dic_imagen));
            e.push(("ACAD_IMAGE_VARS".into(), self.h_rastervars));
        }
        self.diccionario(raiz, 0, &e);
        self.diccionario(self.h_dic_group, raiz, &[]);
        let lays: Vec<(String, u64)> = self.layouts.iter().map(|l| (l.0.clone(), l.3)).collect();
        self.diccionario(self.h_dic_layout, raiz, &lays);
        self.diccionario(
            self.h_dic_mline,
            raiz,
            &[("Standard".into(), self.h_mline_std)],
        );
        // ACAD_PLOTSTYLENAME, con su «Normal» por defecto (al que apuntan las capas)
        let w = &mut self.w;
        w.s(0, "ACDBDICTIONARYWDFLT");
        w.h(5, self.h_dic_plotstyle);
        w.h(330, raiz);
        w.s(100, "AcDbDictionary");
        w.i(281, 1);
        w.s(3, "Normal");
        w.h(350, self.h_normal);
        w.s(100, "AcDbDictionaryWithDefault");
        w.h(340, self.h_normal);
        w.s(0, "ACDBPLACEHOLDER");
        w.h(5, self.h_normal);
        w.h(330, self.h_dic_plotstyle);
        // MLINESTYLE Standard
        w.s(0, "MLINESTYLE");
        w.h(5, self.h_mline_std);
        w.h(330, self.h_dic_mline);
        w.s(100, "AcDbMlineStyle");
        w.s(2, "Standard");
        w.i(70, 0);
        w.s(3, "");
        w.i(62, 256);
        w.f(51, 90.0);
        w.f(52, 90.0);
        w.i(71, 2);
        w.f(49, 0.5);
        w.i(62, 256);
        w.s(6, "BYLAYER");
        w.f(49, -0.5);
        w.i(62, 256);
        w.s(6, "BYLAYER");
        // las presentaciones
        let c = self.d.cabecera.clone();
        for k in 0..self.layouts.len() {
            let (nombre, orden, bi, h, p) = self.layouts[k].clone();
            let modelo = bi == self.i_modelo;
            let br = self.hbr[bi];
            let dic = self.h_dic_layout;
            let w = &mut self.w;
            w.s(0, "LAYOUT");
            w.h(5, h);
            w.h(330, dic);
            w.s(100, "AcDbPlotSettings");
            w.s(1, "");
            w.s(2, "none_device");
            let papel = p.and_then(|p| p.papel);
            w.s(4, "");
            w.s(6, "");
            let pp = papel.unwrap_or(Papel {
                ancho: 297.0,
                alto: 210.0,
                margenes: [7.5, 20.0, 7.5, 20.0],
                origen: [0.0, 0.0],
                unidades: 1,
                giro: 0,
            });
            w.f(40, pp.margenes[0]);
            w.f(41, pp.margenes[1]);
            w.f(42, pp.margenes[2]);
            w.f(43, pp.margenes[3]);
            w.f(44, pp.ancho);
            w.f(45, pp.alto);
            w.f(46, pp.origen[0]);
            w.f(47, pp.origen[1]);
            w.f(48, 0.0);
            w.f(49, 0.0);
            w.f(140, 0.0);
            w.f(141, 0.0);
            w.f(142, 1.0);
            w.f(143, 1.0);
            w.i(70, if modelo { 1712 } else { 688 });
            w.i(72, pp.unidades as i64);
            w.i(73, pp.giro as i64);
            w.i(74, if modelo { 0 } else { 5 });
            w.s(7, "");
            w.i(75, if modelo { 0 } else { 16 });
            w.f(147, 1.0);
            w.f(148, 0.0);
            w.f(149, 0.0);
            w.s(100, "AcDbLayout");
            w.t(1, &nombre);
            w.i(70, 1);
            w.i(71, orden as i64);
            let (lmin, lmax, emin, emax) = match p {
                Some(p) => (p.lim_min, p.lim_max, p.ext_min, p.ext_max),
                None if modelo => (
                    c.lim_min,
                    c.lim_max,
                    c.ext_min.unwrap_or([0.0; 3]),
                    c.ext_max.unwrap_or([0.0; 3]),
                ),
                None => ([0.0, 0.0], [pp.ancho, pp.alto], [0.0; 3], [0.0; 3]),
            };
            w.p2(10, lmin);
            w.p2(11, lmax);
            w.p3(12, [0.0; 3]);
            w.p3(14, emin);
            w.p3(15, emax);
            w.f(146, 0.0);
            w.p3(13, [0.0; 3]);
            w.p3(16, [1.0, 0.0, 0.0]);
            w.p3(17, [0.0, 1.0, 0.0]);
            w.i(76, 0);
            w.h(330, br);
        }
        // las imágenes
        if !self.imagenes.is_empty() {
            let ents: Vec<(String, u64)> = self
                .imagenes
                .iter()
                .enumerate()
                .map(|(k, (r, h, _))| {
                    let base = r.rsplit(['/', '\\']).next().unwrap_or(r);
                    let base = base.rsplit_once('.').map_or(base, |x| x.0);
                    (
                        if base.is_empty() {
                            format!("imagen{k}")
                        } else {
                            format!("{base}-{k}")
                        },
                        *h,
                    )
                })
                .collect();
            self.diccionario(self.h_dic_imagen, raiz, &ents);
            let w = &mut self.w;
            w.s(0, "RASTERVARIABLES");
            w.h(5, self.h_rastervars);
            w.h(330, raiz);
            w.s(100, "AcDbRasterVariables");
            w.i(90, 0);
            w.i(70, 0);
            w.i(71, 1);
            w.i(72, 0);
            let imgs = self.imagenes.clone();
            let dic = self.h_dic_imagen;
            for (ruta, h, reactores) in imgs {
                // el tamaño en píxeles, el de la primera imagen que la usa
                let tam = self.tamano_imagen(&ruta);
                let w = &mut self.w;
                w.s(0, "IMAGEDEF");
                w.h(5, h);
                w.s(102, "{ACAD_REACTORS");
                w.h(330, dic);
                for r in reactores.chunks(2) {
                    w.h(330, r[0]);
                }
                w.s(102, "}");
                w.h(330, dic);
                w.s(100, "AcDbRasterImageDef");
                w.i(90, 0);
                w.t(1, &ruta);
                w.p2(10, tam);
                w.p2(11, [1.0, 1.0]);
                w.i(280, 1);
                w.i(281, 0);
                for r in reactores.chunks(2) {
                    w.s(0, "IMAGEDEF_REACTOR");
                    w.h(5, r[0]);
                    w.h(330, r[1]);
                    w.s(100, "AcDbRasterImageDefReactor");
                    w.i(90, 2);
                    w.h(330, r[1]);
                }
            }
        }
    }

    fn tamano_imagen(&self, ruta: &str) -> [f64; 2] {
        for b in &self.d.bloques {
            for e in &b.entidades {
                if let Forma::Imagen(im) = &e.forma {
                    if im.ruta == ruta {
                        return im.tamano;
                    }
                }
            }
        }
        [1.0, 1.0]
    }
}

/// Un tramo de polilínea con bulto como borde de sombreado (recta o arco).
fn borde_bulto(a: [f64; 2], b: [f64; 2], bulto: f64) -> Borde {
    if bulto.abs() < 1e-12 {
        return Borde::Linea { a, b };
    }
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let cuerda = (dx * dx + dy * dy).sqrt().max(1e-300);
    let theta = 4.0 * bulto.atan(); // ángulo abarcado, con signo
    let radio = cuerda / (2.0 * (theta / 2.0).sin()).abs();
    // el centro: desde el punto medio, perpendicular a la cuerda
    let m = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let s = (radio * radio - cuerda * cuerda / 4.0).max(0.0).sqrt();
    let n = [-dy / cuerda, dx / cuerda];
    let lado = if (bulto > 0.0) == (bulto.abs() < 1.0) {
        1.0
    } else {
        -1.0
    };
    let centro = [m[0] + n[0] * s * lado, m[1] + n[1] * s * lado];
    let ang = |p: [f64; 2]| (p[1] - centro[1]).atan2(p[0] - centro[0]);
    if bulto > 0.0 {
        Borde::Arco {
            centro,
            radio,
            inicio: ang(a),
            fin: ang(b),
            antihorario: true,
        }
    } else {
        // horario: en el DXF los ángulos van como si fuera antihorario reflejado
        Borde::Arco {
            centro,
            radio,
            inicio: -ang(a),
            fin: -ang(b),
            antihorario: false,
        }
    }
}

/// Para las pruebas y la verificación: en qué se diferencian dos planos (el original y el releído del DXF), sin
/// contar lo que la copia cambia a propósito (ver [`perdidas`]) ni lo que da igual (el estilo «Standard» que se
/// escribe donde no había, el número de cada ventana). Las coordenadas se comparan con 10 cifras.
pub mod verificar {
    use super::*;

    /// Los números de un texto `{:?}` redondeados a 10 cifras significativas.
    fn redondear(s: &str) -> String {
        let b = s.as_bytes();
        let mut o = String::with_capacity(s.len());
        let mut i = 0;
        while i < b.len() {
            let c = b[i];
            let inicio_num = (c.is_ascii_digit()
                || (c == b'-' && b.get(i + 1).is_some_and(u8::is_ascii_digit)))
                && (i == 0 || !(b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_'));
            if inicio_num {
                let mut j = i + 1;
                while j < b.len()
                    && (b[j].is_ascii_digit() || matches!(b[j], b'.' | b'e' | b'E' | b'-' | b'+'))
                {
                    j += 1;
                }
                let t = &s[i..j];
                match t.parse::<f64>() {
                    Ok(v) if t.contains(['.', 'e', 'E']) => {
                        let v = if v.abs() < 1e-9 { 0.0 } else { v };
                        o.push_str(&format!("{v:.9e}"));
                    }
                    _ => o.push_str(t),
                }
                i = j;
            } else {
                o.push(c as char);
                i += 1;
            }
        }
        o
    }

    /// Lo que se compara de una entidad (su capa por nombre y su forma, normalizada).
    fn huella(d: &Dibujo, e: &Entidad) -> String {
        let mut f = e.forma.clone();
        match &mut f {
            Forma::Texto(t) => {
                if t.estilo.is_empty() {
                    t.estilo = "Standard".into();
                }
                if t.alto <= 0.0 {
                    t.alto = if d.cabecera.textsize > 0.0 {
                        d.cabecera.textsize
                    } else {
                        2.5
                    };
                }
            }
            Forma::TextoM(t) => {
                if t.estilo.is_empty() {
                    t.estilo = "Standard".into();
                }
                // un alto 0 no vale en un DXF: se escribe el de la cabecera (y el interlineado 0, como 1)
                if t.alto <= 0.0 {
                    t.alto = if d.cabecera.textsize > 0.0 {
                        d.cabecera.textsize
                    } else {
                        2.5
                    };
                }
                if t.interlineado <= 0.0 {
                    t.interlineado = 1.0;
                }
            }
            Forma::Cota(c) => {
                if c.estilo.is_empty() {
                    c.estilo = "Standard".into();
                }
            }
            Forma::Polilinea {
                tipo: TipoPolilinea::D2,
                ancho_constante,
                ..
            } => *ancho_constante = 0.0,
            Forma::Lider { estilo, .. } if estilo.is_empty() => *estilo = "Standard".into(),
            Forma::Ventana(v) => {
                v.id = 0;
                v.estado &= !0x10000;
            }
            Forma::Insercion(i) => {
                for a in &mut i.atributos {
                    if let Forma::Atributo(x) = &mut a.forma {
                        if x.texto.estilo.is_empty() {
                            x.texto.estilo = "Standard".into();
                        }
                    }
                    a.capa = 0;
                }
            }
            Forma::DefAtributo(x) => {
                if x.texto.estilo.is_empty() {
                    x.texto.estilo = "Standard".into();
                }
            }
            _ => {}
        }
        let lt = match e.tipo_linea {
            RefTipoLinea::Nombre(_) => d
                .nombre_tipo_linea(e.tipo_linea)
                .unwrap_or("")
                .to_ascii_lowercase(),
            RefTipoLinea::PorBloque => "byblock".into(),
            RefTipoLinea::PorCapa => String::new(),
        };
        redondear(&format!(
            "{} capa={} color={:?} lt={} lts={} grosor={} inv={} transp={:?} 3d={:?} {:?}",
            e.tipo(),
            d.capa_de(e).nombre,
            e.color,
            lt,
            e.escala_tipo_linea,
            e.grosor,
            e.invisible,
            e.transparencia,
            e.tres_d.as_deref().map(|g| match g {
                Geom3d::Espesor { espesor, .. } => format!("espesor {espesor}"),
                Geom3d::Acis(a) => format!("acis {} bytes", a.bytes.len()),
                Geom3d::Subd(m) => format!("subd {}", m.vertices.len()),
            }),
            f
        ))
    }

    /// Las diferencias (vacío: iguales).
    pub fn diferencias(a: &Dibujo, b: &Dibujo) -> Vec<String> {
        let mut v = Vec::new();
        if a.cabecera.insunits != b.cabecera.insunits {
            v.push(format!(
                "$INSUNITS {} ≠ {}",
                a.cabecera.insunits, b.cabecera.insunits
            ));
        }
        // capas
        for c in &a.capas {
            match b.capa(&c.nombre) {
                None => v.push(format!("falta la capa {}", c.nombre)),
                Some(x) => {
                    let lt = |s: &str| {
                        if s.is_empty() {
                            "continuous".to_string()
                        } else {
                            s.to_ascii_lowercase()
                        }
                    };
                    let g = |g: Grosor| if g < 0 { GROSOR_NORMAL } else { g };
                    if (
                        c.color,
                        c.encendida,
                        c.congelada,
                        c.bloqueada,
                        c.imprimible,
                        g(c.grosor),
                        lt(&c.tipo_linea),
                    ) != (
                        x.color,
                        x.encendida,
                        x.congelada,
                        x.bloqueada,
                        x.imprimible,
                        g(x.grosor),
                        lt(&x.tipo_linea),
                    ) {
                        v.push(format!("capa {} distinta: {c:?} ≠ {x:?}", c.nombre));
                    }
                }
            }
        }
        for t in &a.tipos_linea {
            match b
                .tipos_linea
                .iter()
                .find(|x| x.nombre.eq_ignore_ascii_case(&t.nombre))
            {
                None => v.push(format!("falta el tipo de línea {}", t.nombre)),
                Some(x)
                    if redondear(&format!("{:?}", x.trazos))
                        != redondear(&format!("{:?}", t.trazos)) =>
                {
                    v.push(format!("tipo de línea {} distinto", t.nombre))
                }
                _ => {}
            }
        }
        for e in a
            .estilos_texto
            .iter()
            .filter(|e| !e.nombre.trim().is_empty())
        {
            match b.estilo(&e.nombre) {
                None => v.push(format!("falta el estilo {}", e.nombre)),
                Some(x)
                    if (x.fuente.to_lowercase(), &x.familia_ttf)
                        != (e.fuente.to_lowercase(), &e.familia_ttf) =>
                {
                    v.push(format!("estilo {} distinto: {e:?} ≠ {x:?}", e.nombre))
                }
                _ => {}
            }
        }
        // presentaciones
        for p in &a.presentaciones {
            if !b.presentaciones.iter().any(|x| {
                x.nombre.eq_ignore_ascii_case(&p.nombre) && x.bloque.eq_ignore_ascii_case(&p.bloque)
            }) {
                v.push(format!("falta la presentación {} ({})", p.nombre, p.bloque));
            }
        }
        // bloques y entidades
        for ba in a.bloques.iter().filter(|b| !fantasma(b)) {
            let Some(bb) = b.bloque(&ba.nombre) else {
                v.push(format!("falta el bloque {}", ba.nombre));
                continue;
            };
            if ba.es_xref {
                continue;
            }
            if redondear(&format!("{:?}", ba.base)) != redondear(&format!("{:?}", bb.base)) {
                v.push(format!("bloque {}: otro punto base", ba.nombre));
            }
            let por_handle: HashMap<u64, &Entidad> =
                bb.entidades.iter().map(|e| (e.handle, e)).collect();
            for e in &ba.entidades {
                if clasificar(a, e).is_some() {
                    continue;
                }
                match por_handle.get(&e.handle) {
                    None => v.push(format!("{}: falta {} #{:X}", ba.nombre, e.tipo(), e.handle)),
                    Some(x) => {
                        let (ha, hb) = (huella(a, e), huella(b, x));
                        if ha != hb {
                            v.push(format!(
                                "{}: {} #{:X} distinta:\n  {ha}\n  {hb}",
                                ba.nombre,
                                e.tipo(),
                                e.handle
                            ));
                        }
                    }
                }
            }
        }
        v
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn numeros_como_autocad() {
        assert_eq!(numero(1.0), "1.0");
        assert_eq!(numero(-0.0), "0.0");
        assert_eq!(numero(0.25), "0.25");
        assert_eq!(numero(f64::NAN), "0.0");
        assert_eq!(numero(1e20), "1E20");
    }

    #[test]
    fn textos_en_1252() {
        assert_eq!(
            cp1252("Año €", false),
            "A\u{f1}o \u{80}"
                .chars()
                .map(|c| c as u8)
                .collect::<Vec<u8>>()
        );
        assert_eq!(cp1252("m²", false), vec![b'm', 0xB2]);
        assert_eq!(cp1252("α", false), b"\\U+03B1".to_vec());
        assert_eq!(cp1252("a\nb", true), b"a\\Pb".to_vec());
    }
}
