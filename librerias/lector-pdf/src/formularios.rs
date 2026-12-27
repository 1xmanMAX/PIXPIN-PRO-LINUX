//! [Universal Editor] **Los campos de formulario de una página** (AcroForm, ISO 32000-1 12.7): cada widget con su
//! campo (nombre completo, tipo, banderas, valor, opciones, estado encendido), para que la app ponga encima sus propios
//! controles (texto, varias líneas, peine, casilla, opción, combinada, lista, firma) en el sitio exacto del widget.
//! Lo heredable (`/FT`, `/Ff`, `/V`, `/DA`, `/Q`, `/MaxLen`, `/Opt`) se busca subiendo por `/Parent`.

use crate::documento::Documento;
use crate::objeto::{rectangulo, Dicc, Obj};
use crate::texto::codificaciones::texto_pdf;

/// Un widget de formulario de la página.
#[derive(Clone, Debug, Default)]
pub struct Widget {
    /// El número de objeto del widget (para escribir su valor).
    pub num: u32,
    /// El número de objeto del campo (el mismo widget si van juntos).
    pub campo: u32,
    /// `/Rect` en el espacio de la página (puntos PDF), normalizado.
    pub rect: [f64; 4],
    /// `Tx`, `Btn`, `Ch`, `Sig` (o vacío si no lo dice).
    pub tipo: String,
    /// El nombre completo («padre.hijo»).
    pub nombre: String,
    /// `/TU`: el nombre para las personas.
    pub alt: String,
    /// `/Ff`.
    pub ff: i64,
    /// `/F` de la anotación.
    pub f: i64,
    /// El valor (`/V`): un texto, varios (lista de elección múltiple) o el nombre del estado (casillas).
    pub valor: Vec<String>,
    /// El estado de la apariencia de este widget (`/AS`).
    pub estado: Option<String>,
    /// Su estado «encendido» (la clave de `/AP /N` que no es `/Off`), en casillas y botones de opción.
    pub encendido: Option<String>,
    /// Opciones (`/Opt`): (valor que se exporta, texto que se ve).
    pub opciones: Vec<(String, String)>,
    pub max_len: Option<i64>,
    /// El tamaño de letra de `/DA` (0: automático).
    pub tam: Option<f64>,
    /// `/Q`: 0 izquierda, 1 centro, 2 derecha.
    pub alineacion: i64,
    /// Si tiene firma (un `/V` de firma).
    pub firmado: bool,
}

impl Widget {
    pub fn solo_lectura(&self) -> bool {
        self.ff & 1 != 0
    }
    pub fn varias_lineas(&self) -> bool {
        self.ff & (1 << 12) != 0
    }
    pub fn contrasena(&self) -> bool {
        self.ff & (1 << 13) != 0
    }
    pub fn peine(&self) -> bool {
        self.ff & (1 << 24) != 0
    }
    pub fn pulsador(&self) -> bool {
        self.ff & (1 << 16) != 0
    }
    pub fn opcion(&self) -> bool {
        self.ff & (1 << 15) != 0
    }
    pub fn combinada(&self) -> bool {
        self.ff & (1 << 17) != 0
    }
    pub fn multiple(&self) -> bool {
        self.ff & (1 << 21) != 0
    }
    pub fn oculto(&self) -> bool {
        self.f & 2 != 0 || self.f & 32 != 0
    }
}

/// Lo heredable de un campo, subiendo por `/Parent`.
pub fn heredado(doc: &Documento, d: &Dicc, k: &[u8]) -> Option<Obj> {
    let mut actual = d.clone();
    for _ in 0..32 {
        if let Some(v) = doc.get(&actual, k) {
            return Some(v.clone());
        }
        let p = doc.get(&actual, b"Parent")?.como_dicc()?.clone();
        actual = p;
    }
    None
}

/// Si un widget es de los que la app rellena con su propio control encima (y entonces no se pinta con los campos
/// aparte): texto y opciones que no son de solo lectura, y casillas y botones de opción que no son de solo lectura.
pub fn se_rellena_encima(doc: &Documento, d: &Dicc) -> bool {
    if d.nombre(b"Subtype") != Some(b"Widget") {
        return false;
    }
    let ff = heredado(doc, d, b"Ff").and_then(|o| o.como_entero()).unwrap_or(0);
    if ff & 1 != 0 {
        return false;
    }
    match heredado(doc, d, b"FT").as_ref().and_then(|o| o.como_nombre()) {
        Some(b"Tx") | Some(b"Ch") => true,
        Some(b"Btn") => ff & (1 << 16) == 0,
        _ => false,
    }
}

fn texto(doc: &Documento, o: &Obj) -> String {
    match &*doc.resolver(o) {
        Obj::Cadena(s) => texto_pdf(s),
        Obj::Nombre(n) => String::from_utf8_lossy(n).into_owned(),
        Obj::Entero(i) => i.to_string(),
        Obj::Real(r) => r.to_string(),
        _ => String::new(),
    }
}

fn nombre_completo(doc: &Documento, d: &Dicc) -> String {
    let mut partes = Vec::new();
    let mut actual = d.clone();
    for _ in 0..32 {
        if let Some(t) = doc.get(&actual, b"T").and_then(|o| o.como_cadena().map(texto_pdf)) {
            partes.push(t);
        }
        let Some(p) = doc.get(&actual, b"Parent").and_then(|o| o.como_dicc().cloned()) else { break };
        actual = p;
    }
    partes.reverse();
    partes.join(".")
}

fn tam_de_da(da: &[u8]) -> Option<f64> {
    let s = String::from_utf8_lossy(da);
    let t: Vec<&str> = s.split_whitespace().collect();
    t.iter().position(|x| *x == "Tf").and_then(|i| i.checked_sub(1)).and_then(|i| t[i].parse().ok())
}

impl Documento {
    /// [Universal Editor] **Los widgets de formulario de la página `i`**, en el orden de `/Annots`.
    pub fn campos_de_pagina(&self, i: usize) -> Vec<Widget> {
        let mut out = Vec::new();
        let Some(p) = self.pagina(i) else { return out };
        let Some(a) = self.get(p.diccionario(), b"Annots") else { return out };
        let Some(l) = a.como_lista().map(|l| l.to_vec()) else { return out };
        let acro = self.catalogo().and_then(|c| c.como_dicc().and_then(|c| self.get(c, b"AcroForm")).and_then(|a| a.como_dicc().cloned()));
        for x in l.iter().take(10_000) {
            let Some(r) = x.como_ref() else { continue };
            let v = self.resolver(x);
            let Some(d) = v.como_dicc() else { continue };
            if d.nombre(b"Subtype") != Some(b"Widget") {
                continue;
            }
            let Some(rect) = self.get(d, b"Rect").and_then(|o| rectangulo(&o)) else { continue };
            let campo = if d.get(b"T").is_some() { r.num } else { d.get(b"Parent").and_then(|p| p.como_ref()).map(|p| p.num).unwrap_or(r.num) };
            let tipo = heredado(self, d, b"FT").and_then(|o| o.como_nombre().map(|n| String::from_utf8_lossy(n).into_owned())).unwrap_or_default();
            let valor = match heredado(self, d, b"V") {
                Some(Obj::Lista(l)) => l.iter().map(|x| texto(self, x)).collect(),
                Some(o) if !matches!(o, Obj::Nulo) && tipo != "Sig" => vec![texto(self, &o)],
                _ => Vec::new(),
            };
            let firmado = tipo == "Sig" && heredado(self, d, b"V").map(|o| self.resolver(&o).como_dicc().is_some()).unwrap_or(false);
            let encendido = self.get(d, b"AP").and_then(|ap| ap.como_dicc().and_then(|ap| self.get(ap, b"N")).and_then(|n| n.como_dicc().map(|n| n.0.iter().map(|(k, _)| k.to_vec()).find(|k| k.as_slice() != b"Off")))).flatten().map(|k| String::from_utf8_lossy(&k).into_owned());
            let opciones = match heredado(self, d, b"Opt").map(|o| self.resolver(&o).clone()) {
                Some(Obj::Lista(l)) => l
                    .iter()
                    .map(|x| match &*self.resolver(x) {
                        Obj::Lista(p) if p.len() >= 2 => (texto(self, &p[0]), texto(self, &p[1])),
                        o => {
                            let t = texto(self, o);
                            (t.clone(), t)
                        }
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let da = heredado(self, d, b"DA").and_then(|o| o.como_cadena().map(|s| s.to_vec())).or_else(|| acro.as_ref().and_then(|a| self.get(a, b"DA")).and_then(|o| o.como_cadena().map(|s| s.to_vec())));
            out.push(Widget {
                num: r.num,
                campo,
                rect,
                tipo,
                nombre: nombre_completo(self, d),
                alt: self.get(d, b"TU").and_then(|o| o.como_cadena().map(texto_pdf)).unwrap_or_default(),
                ff: heredado(self, d, b"Ff").and_then(|o| o.como_entero()).unwrap_or(0),
                f: self.get(d, b"F").and_then(|o| o.como_entero()).unwrap_or(0),
                valor,
                estado: d.nombre(b"AS").map(|n| String::from_utf8_lossy(n).into_owned()),
                encendido,
                opciones,
                max_len: heredado(self, d, b"MaxLen").and_then(|o| o.como_entero()),
                tam: da.as_deref().and_then(tam_de_da),
                alineacion: heredado(self, d, b"Q").and_then(|o| o.como_entero()).unwrap_or(0),
                firmado,
            });
        }
        out
    }
}
