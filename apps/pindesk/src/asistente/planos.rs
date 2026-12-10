//! **Preguntar al plano y mirar una zona, en este PC** (12-nov-2026, puerto
//! de `asistente/PlanosDelChat.kt` y `FotosDeZonas.kt` de Android v0.206).
//! La tabla, la validacion y las consultas son de
//! `pindesk_artefactos::al_plano`; aqui, de donde sale cada cosa:
//!
//! - **Que archivo** ([`resolver_en_turno`]): el nombrado (del chat, o el abierto en
//!   el visor), la zona que eligio el usuario en el visor, el abierto o el
//!   ultimo del chat. Lo de un modelo BIM (categorias, niveles, elementos)
//!   sin nombrar archivo busca antes un IFC/Revit (Android 75c98fd9).
//! - **Lo que se sabe de un plano** ([`info_del_plano`]): lo que lee
//!   `pindesk_cad::info` (capas con sus cuentas, bloques puestos, textos y
//!   atributos, cotas y areas de lo cerrado: el PXINFO de Android, leido
//!   aparte y en la cache, `plano_cad::info`) y la extension del modelo del
//!   visor, detras de la costura `al_plano::InfoDelPlano` ([`PlanoDelPc`]).
//!   Si esa lectura falla, quedan los textos de `plano_cad::textos`.
//! - **Un modelo BIM** ([`modelo_bim`]): sus elementos y niveles, del
//!   `Modelo3d` del visor 3D (`modelo_bim`).
//! - **La imagen de una zona** ([`foto_del_plano`]): el plano pintado en la
//!   CPU (`pindesk_cad::pruebas_png`, el rasterizador de las pruebas), sin
//!   tocar el visor; la de un PDF, su hoja con `pindesk_pdf`, recortada.
//! - **Lo que se ve** ([`abrio`], [`cerro`], [`elegir_zona`]): el plano
//!   abierto en el visor y la zona de «Preguntar al asistente sobre esta
//!   zona» (`pindesk_cad::ventana::Acciones::preguntar`).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use pindesk_cad::info::InfoPlano;
use pindesk_ia::artefactos::al_plano::{
    self, Donde, InfoDelPlano, ModeloBim, Opciones, Pedido, PlanoConTextos,
};

// ---------------------------------------------------------------------------
// Lo que se ve

/// La zona elegida en el visor: el plano, `[x0, y0, x1, y1]` (absolutas) y
/// cuando.
#[derive(Debug, Clone, PartialEq)]
pub struct ZonaElegida {
    pub ruta: PathBuf,
    pub zona: [f64; 4],
    pub cuando: i64,
}

/// Los planos abiertos en el visor (el ultimo, el de ahora).
static ABIERTOS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static ZONA: Mutex<Option<ZonaElegida>> = Mutex::new(None);

/// Lo que dura una zona elegida: pasado esto ya no es «la de ahora».
const ZONA_VALE_MS: i64 = 60 * 60 * 1000;

/// El visor abrio `ruta`.
pub fn abrio(ruta: &Path) {
    let mut g = ABIERTOS.lock().unwrap_or_else(|e| e.into_inner());
    g.retain(|r| r != ruta);
    g.push(ruta.to_path_buf());
}

/// El visor cerro `ruta`.
pub fn cerro(ruta: &Path) {
    ABIERTOS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .retain(|r| r != ruta);
}

fn abierto() -> Option<PathBuf> {
    ABIERTOS.lock().ok()?.last().cloned()
}

/// **El usuario eligio una zona** en el visor («Preguntar al asistente
/// sobre esta zona»).
pub fn elegir_zona(ruta: &Path, zona: [f64; 4]) {
    *ZONA.lock().unwrap_or_else(|e| e.into_inner()) = Some(ZonaElegida {
        ruta: ruta.to_path_buf(),
        zona,
        cuando: pindesk_shell::entorno::ahora_utc_ms(),
    });
}

fn zona_elegida() -> Option<ZonaElegida> {
    let z = ZONA.lock().ok()?.clone()?;
    (pindesk_shell::entorno::ahora_utc_ms() - z.cuando < ZONA_VALE_MS).then_some(z)
}

// ---------------------------------------------------------------------------
// Que archivo

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    Plano,
    Modelo,
    Pdf,
}

pub fn clase_de(nombre: &str) -> Option<Clase> {
    match pindesk_docs::extension(nombre).as_str() {
        "dwg" | "dxf" => Some(Clase::Plano),
        "ifc" | "rvt" | "rfa" => Some(Clase::Modelo),
        // Los modelos de calculo de estructuras (Android 0.240): al visor
        // 3D, como un IFC.
        "s2k" | "$2k" | "e2k" | "$et" | "f2k" | "b2k" | "$br" | "std" => Some(Clase::Modelo),
        // La copia de texto de SAFE y los binarios de calculo (29-nov-2026,
        // Android `00c1e6cf`): los de CSI de 2013 en adelante, con su vista
        // rapida; los que no se dibujan dicen su ficha
        // (`modelo_bim::modelo`).
        "$sf" | "sdb" | "edb" | "fdb" | "bdb" | "sbk" | "ebk" | "fbk" | "bbk" | "rtd" | "c3e"
        | "cyp" | "db1" => Some(Clase::Modelo),
        "pdf" => Some(Clase::Pdf),
        _ => None,
    }
}

fn nombre_de(r: &Path) -> String {
    r.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// **Que archivo**: `archivo` (del chat o el abierto), si no la zona
/// elegida (con `donde`), el abierto en el visor o el ultimo del chat de una
/// de `clases`. `chat`: los archivos del chat, del mas reciente al mas viejo,
/// con las `del_turno` primeras adjuntadas por el usuario en este turno (Android 4a2e2b0d, «le mando un plano y me
/// contesta sobre el que hizo el antes»): **lo que acaba de adjuntar va
/// antes que lo abierto en el visor** y que lo demas del chat.
pub fn resolver_en_turno(
    archivo: Option<&str>,
    clases: &[Clase],
    donde: Donde,
    chat: &[(String, PathBuf)],
    del_turno: usize,
) -> Result<(String, PathBuf, Clase), String> {
    let vale = |n: &str| clase_de(n).filter(|c| clases.contains(c));
    let mut candidatos: Vec<(String, PathBuf)> = chat.to_vec();
    if let Some(a) = abierto() {
        // Detras de lo del turno, si algo de ello es de estas clases; si no,
        // lo abierto va primero, como siempre.
        let del_turno = del_turno.min(chat.len());
        let sitio = if chat[..del_turno].iter().any(|(n, _)| vale(n).is_some()) {
            del_turno
        } else {
            0
        };
        candidatos.insert(sitio, (nombre_de(&a), a));
    }
    if let Some(a) = archivo {
        let bajo = al_plano::llano(a.trim());
        let encontrado = candidatos
            .iter()
            .find(|(n, _)| al_plano::llano(n) == bajo)
            .or_else(|| {
                candidatos
                    .iter()
                    .find(|(n, _)| al_plano::llano(n).contains(&bajo) && vale(n).is_some())
            });
        return match encontrado {
            Some((n, r)) => match clase_de(n) {
                Some(c) => Ok((n.clone(), r.clone(), c)),
                None => Err(format!(
                    "«{n}» no es un plano DWG/DXF, un modelo IFC/Revit ni un PDF"
                )),
            },
            None => Err(format!(
                "no encuentro «{a}» en el chat ni en el visor. {}",
                lista(chat)
            )),
        };
    }
    if donde != Donde::Todo
        && let Some(z) = zona_elegida()
        && let Some(c) = vale(&nombre_de(&z.ruta))
    {
        return Ok((nombre_de(&z.ruta), z.ruta, c));
    }
    candidatos
        .into_iter()
        .find_map(|(n, r)| vale(&n).map(|c| (n, r, c)))
        .ok_or_else(|| {
            format!(
                "no hay ningun plano ni modelo abierto ni en este chat. {}",
                lista(chat)
            )
        })
}

fn lista(chat: &[(String, PathBuf)]) -> String {
    let planos: Vec<&str> = chat
        .iter()
        .filter(|(n, _)| clase_de(n).is_some())
        .map(|(n, _)| n.as_str())
        .take(12)
        .collect();
    if planos.is_empty() {
        "Pidele al usuario que adjunte el plano o lo abra en el visor.".into()
    } else {
        format!("En el chat hay: {}.", planos.join(", "))
    }
}

/// **Lo del turno, lo del usuario y despues lo del asistente** (Android
/// `AdjuntosDelTurno`): de `archivos` (nombre, fichero, si es del asistente
/// y cuando, del mas nuevo al mas viejo), primero lo que el usuario adjunto
/// despues de `desde` (la ultima respuesta del asistente), luego lo demas
/// del usuario y al final lo que creo el asistente. Devuelve la lista y
/// cuantos son del turno.
pub fn por_turno(
    archivos: Vec<(String, PathBuf, bool, i64)>,
    desde: i64,
) -> (Vec<(String, PathBuf)>, usize) {
    let (turno, resto): (Vec<_>, Vec<_>) = archivos
        .into_iter()
        .partition(|(_, _, asistente, cuando)| !asistente && *cuando > desde);
    let (usuario, asistente): (Vec<_>, Vec<_>) = resto.into_iter().partition(|(_, _, a, _)| !a);
    let n = turno.len();
    let lista = turno
        .into_iter()
        .chain(usuario)
        .chain(asistente)
        .map(|(n, f, _, _)| (n, f))
        .collect();
    (lista, n)
}

/// **La zona de `donde`**, en coordenadas del dibujo.
fn zona_de_donde(donde: Donde, ruta: &Path) -> Result<Option<[f64; 4]>, String> {
    match donde {
        Donde::Todo => Ok(None),
        // El visor no cuenta lo que se ve mientras se mueve: lo que vio el
        // usuario al pedir es la zona elegida (sin marco, lo que se veia).
        Donde::LoQueSeVe | Donde::ZonaElegida => match zona_elegida() {
            Some(z) if z.ruta == ruta => Ok(Some(z.zona)),
            _ => Err(
                "el usuario no eligio ninguna zona de este plano: que use «Preguntar al asistente sobre esta zona» \
en el menu del visor, o da tu una «zona» o «centrar_en»"
                    .into(),
            ),
        },
    }
}

// ---------------------------------------------------------------------------
// Lo que se sabe

/// **Un plano para preguntarle**: lo de siempre (extension, unidades,
/// textos) y, si se pudo leer, lo que hay en el (`pindesk_cad::info`). Las
/// coordenadas son las del dibujo (WCS), las mismas del visor mas su origen.
#[derive(Debug, Clone)]
pub struct PlanoDelPc {
    base: PlanoConTextos,
    completa: Option<InfoPlano>,
}

impl PlanoDelPc {
    fn capa(&self, i: u32) -> String {
        self.completa
            .as_ref()
            .map(|c| c.nombre_de_capa(i).to_string())
            .unwrap_or_default()
    }
}

impl InfoDelPlano for PlanoDelPc {
    fn unidades(&self) -> u32 {
        self.base.unidades
    }
    fn extension(&self) -> Option<[f64; 4]> {
        self.base.extension
    }
    fn textos(&self) -> &[al_plano::TextoDelPlano] {
        &self.base.textos
    }
    fn sin_dibujar(&self) -> Vec<(String, u32)> {
        self.base.sin_dibujar.clone()
    }
    fn capas(&self) -> Option<Vec<al_plano::Capa>> {
        let c = self.completa.as_ref()?;
        let mut n = vec![0usize; c.capas.len()];
        for k in &c.cuentas {
            if let Some(x) = n.get_mut(k.capa as usize) {
                *x += k.cuantas;
            }
        }
        Some(
            c.capas
                .iter()
                .zip(n)
                .map(|(x, entidades)| al_plano::Capa {
                    nombre: x.nombre.clone(),
                    visible: x.encendida && !x.congelada,
                    entidades,
                })
                .collect(),
        )
    }
    fn bloques(&self) -> Option<Vec<al_plano::Puesto>> {
        let c = self.completa.as_ref()?;
        Some(
            c.bloques
                .iter()
                .flat_map(|b| {
                    let p = al_plano::Puesto {
                        bloque: b.bloque.clone(),
                        capa: self.capa(b.capa),
                        x: b.x,
                        y: b.y,
                    };
                    // Un MINSERT cuenta tantas copias como lleva.
                    std::iter::repeat_n(p, b.copias.max(1))
                })
                .collect(),
        )
    }
    fn cotas(&self) -> Option<Vec<al_plano::Cota>> {
        let c = self.completa.as_ref()?;
        Some(
            c.cotas
                .iter()
                .map(|d| al_plano::Cota {
                    capa: self.capa(d.capa),
                    x: d.x,
                    y: d.y,
                    medida: d.medida,
                    texto: d.texto.clone(),
                })
                .collect(),
        )
    }
    fn areas(&self) -> Option<Vec<al_plano::Area>> {
        let c = self.completa.as_ref()?;
        Some(
            c.areas
                .iter()
                .map(|a| al_plano::Area {
                    capa: self.capa(a.capa),
                    area: a.area,
                    perimetro: a.perimetro,
                    caja: a.caja,
                })
                .collect(),
        )
    }
}

/// **Lo que se sabe de un plano** (la costura `InfoDelPlano`): lo que hay en
/// el (`plano_cad::info`) o, si no se pudo leer, sus textos; y su extension y
/// sus unidades. Bloquea (un plano grande tarda unos segundos la primera vez).
pub fn info_del_plano(
    raiz: &Path,
    ruta: &Path,
) -> Result<(PlanoDelPc, pindesk_cad::modelo::Modelo), String> {
    let m = crate::plano_cad::modelo(raiz, ruta)?;
    let completa = crate::plano_cad::info::del_plano(raiz, ruta)
        .map_err(
            |e| tracing::info!(%e, "asistente: el plano sin lo que hay en el; solo sus textos"),
        )
        .ok();
    let textos: Vec<al_plano::TextoDelPlano> = match &completa {
        Some(c) => c
            .textos
            .iter()
            .map(|t| al_plano::TextoDelPlano {
                texto: t.texto.clone(),
                x: t.x,
                y: t.y,
                alto: t.alto,
            })
            .collect(),
        None => crate::plano_cad::textos::del_plano(raiz, ruta)
            .unwrap_or_else(|e| {
                tracing::info!(%e, "asistente: el plano sin sus textos");
                Vec::new()
            })
            .into_iter()
            .map(|t| al_plano::TextoDelPlano {
                texto: t.texto,
                x: t.x,
                y: t.y,
                alto: t.alto,
            })
            .collect(),
    };
    let c = m.caja_util();
    let extension = (c[2] > c[0] && c[3] > c[1])
        .then(|| {
            [
                c[0] as f64 + m.origen[0],
                c[1] as f64 + m.origen[1],
                c[2] as f64 + m.origen[0],
                c[3] as f64 + m.origen[1],
            ]
        })
        .or_else(|| completa.as_ref().and_then(|i| i.caja));
    let unidades = match completa.as_ref().map(|i| i.insunits) {
        Some(u) if u > 0 => u as u32,
        _ => m.unidades,
    };
    let base = PlanoConTextos {
        unidades,
        extension,
        textos,
        sin_dibujar: m.sin_dibujar.clone(),
    };
    Ok((PlanoDelPc { base, completa }, m))
}

/// **Un modelo IFC/Revit** para preguntarle: sus elementos y sus niveles.
pub fn modelo_bim(raiz: &Path, ruta: &Path) -> Result<ModeloBim, String> {
    let m = crate::modelo_bim::modelo(raiz, ruta)?;
    let nivel = |i: Option<u32>| {
        i.and_then(|i| m.niveles.get(i as usize))
            .map(|n| n.nombre.clone())
    };
    Ok(ModeloBim {
        elementos: m
            .elementos
            .iter()
            .map(|e| al_plano::ElementoBim {
                tipo: e.tipo.clone(),
                nombre: e.nombre.clone(),
                nivel: nivel(e.nivel),
                volumen: e.medidas.volumen as f64,
                area: e.medidas.planta as f64,
            })
            .collect(),
        niveles: m
            .niveles
            .iter()
            .map(|n| (n.nombre.clone(), n.cota))
            .collect(),
    })
}

// ---------------------------------------------------------------------------
// Las fotos

/// La calidad del JPEG de las zonas (como las capturas de lo creado).
const CALIDAD: u8 = 82;

/// **La zona de un plano en una imagen**: pintada en la CPU con el
/// rasterizador de las pruebas (`pindesk_cad::pruebas_png`), con el lado
/// mayor de `lado` px. JPEG.
pub fn foto_del_plano(
    m: &pindesk_cad::modelo::Modelo,
    zona: [f64; 4],
    lado: u32,
) -> Result<Vec<u8>, String> {
    let (w, h) = al_plano::pixeles(zona, lado);
    let centro = [(zona[0] + zona[2]) / 2.0, (zona[1] + zona[3]) / 2.0];
    let mut l = pindesk_cad::pruebas_png::Lienzo::nuevo(
        m,
        centro,
        zona[2] - zona[0],
        w as usize,
        h as usize,
    );
    l.pintar(m);
    let img = pindesk_codec::imagen::ImagenRgba {
        ancho: l.w as u32,
        alto: l.h as u32,
        pixeles: l.px.as_flattened().to_vec(),
    };
    pindesk_codec::imagen::codificar_jpg(&img, CALIDAD)
        .map_err(|e| format!("no se pudo hacer la imagen: {e}"))
}

/// **Una zona de una hoja de un PDF** (`zona` en fracciones 0-1 desde
/// arriba a la izquierda; sin ella, la hoja entera).
fn foto_del_pdf(
    ruta: &Path,
    pagina: usize,
    zona: Option<[f64; 4]>,
    lado: u32,
) -> Result<(Vec<u8>, String), String> {
    let doc =
        pindesk_pdf::Documento::abrir(ruta).map_err(|e| format!("no se pudo abrir el PDF: {e}"))?;
    let z = zona
        .map(|z| {
            [
                z[0].clamp(0.0, 1.0),
                z[1].clamp(0.0, 1.0),
                z[2].clamp(0.0, 1.0),
                z[3].clamp(0.0, 1.0),
            ]
        })
        .filter(|z| z[2] > z[0] && z[3] > z[1])
        .unwrap_or([0.0, 0.0, 1.0, 1.0]);
    // La hoja con tanto ancho que la zona salga con su `lado`.
    let ancho = ((lado as f64 / (z[2] - z[0]).max(0.05)).round() as u32).clamp(256, 4096);
    let hoja = doc
        .renderizar(pagina.saturating_sub(1) as u32, ancho)
        .map_err(|e| format!("no se pudo pintar la hoja {pagina}: {e}"))?;
    let (x0, y0) = (
        (z[0] * hoja.ancho as f64) as u32,
        (z[1] * hoja.alto as f64) as u32,
    );
    let (x1, y1) = (
        ((z[2] * hoja.ancho as f64).ceil() as u32).min(hoja.ancho),
        ((z[3] * hoja.alto as f64).ceil() as u32).min(hoja.alto),
    );
    let (w, h) = (x1.saturating_sub(x0).max(1), y1.saturating_sub(y0).max(1));
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in y0..y0 + h {
        let i = ((y * hoja.ancho + x0) * 4) as usize;
        px.extend_from_slice(&hoja.pixeles[i..i + (w * 4) as usize]);
    }
    let img = pindesk_codec::imagen::ImagenRgba {
        ancho: w,
        alto: h,
        pixeles: px,
    };
    let img = {
        let (a, b) = al_plano::pixeles([0.0, 0.0, w as f64, h as f64], lado.min(w.max(h)));
        if (a, b) == (w, h) {
            img
        } else {
            pindesk_codec::imagen::redimensionar(img, a, b).map_err(|e| e.to_string())?
        }
    };
    let jpg = pindesk_codec::imagen::codificar_jpg(&img, CALIDAD).map_err(|e| e.to_string())?;
    Ok((
        jpg,
        format!(
            "la hoja {pagina} de {}, de ({:.2}, {:.2}) a ({:.2}, {:.2}) en fracciones de la hoja",
            doc.paginas(),
            z[0],
            z[1],
            z[2],
            z[3]
        ),
    ))
}

// ---------------------------------------------------------------------------
// Hacerlas

/// **Hace una de las dos** con los archivos del chat (`chat`, del mas
/// reciente al mas viejo). `Ok`: lo que se le dice al modelo; en `captura`,
/// la imagen de `mirar_zona` (va con el resultado).
pub fn hacer(
    p: &Pedido,
    raiz: &Path,
    chat: &[(String, PathBuf)],
    captura: &mut Option<Vec<u8>>,
) -> Result<String, String> {
    hacer_en_turno(p, raiz, chat, 0, captura)
}

/// Como [`hacer`], con las `del_turno` primeras de `chat` adjuntadas en
/// este turno ([`resolver_en_turno`]).
pub fn hacer_en_turno(
    p: &Pedido,
    raiz: &Path,
    chat: &[(String, PathBuf)],
    del_turno: usize,
    captura: &mut Option<Vec<u8>>,
) -> Result<String, String> {
    let resolver = |a: Option<&str>, c: &[Clase], d: Donde, chat: &[(String, PathBuf)]| {
        resolver_en_turno(a, c, d, chat, del_turno)
    };
    match p {
        Pedido::Preguntar {
            archivo,
            que,
            buscar,
            capa,
            nivel,
            zona,
            donde,
            max,
        } => {
            let del_modelo = al_plano::DEL_MODELO.contains(&que.as_str());
            // Lo que solo tiene un modelo BIM, sin nombrar archivo: antes un
            // IFC/Revit que el plano 2D abierto.
            let (nombre, ruta, clase) = match (del_modelo, archivo) {
                (true, None) => resolver(None, &[Clase::Modelo], *donde, chat)
                    .or_else(|_| resolver(None, &[Clase::Plano, Clase::Modelo], *donde, chat))?,
                _ => resolver(
                    archivo.as_deref(),
                    &[Clase::Plano, Clase::Modelo],
                    *donde,
                    chat,
                )?,
            };
            let zona = match zona {
                Some(z) => Some(*z),
                None => zona_de_donde(*donde, &ruta)?,
            };
            let o = Opciones {
                buscar: buscar.clone(),
                capa: capa.clone(),
                zona,
                max: *max,
            };
            let dicho = match clase {
                Clase::Modelo => {
                    al_plano::consultar_modelo(&modelo_bim(raiz, &ruta)?, que, &o, nivel.as_deref())
                }
                Clase::Plano => al_plano::consultar_plano(&info_del_plano(raiz, &ruta)?.0, que, &o),
                Clase::Pdf => {
                    return Err(
                        "un PDF no se pregunta asi: usa ocr para leerlo o mirar_zona para verlo"
                            .into(),
                    );
                }
            };
            Ok(format!("«{nombre}»: {dicho}"))
        }
        Pedido::Mirar {
            archivo,
            zona,
            donde,
            centrar_en,
            pagina,
            rango,
            leer,
            ..
        } => {
            if rango.is_some() {
                return Err(
                    "mirar un rango de una hoja de calculo aun no se puede en Windows: abre la hoja con su visor o lee sus datos"
                        .into(),
                );
            }
            let lado = if *leer {
                al_plano::LADO_LEER
            } else {
                al_plano::LADO_DESCRIBIR
            };
            let (nombre, ruta, clase) = resolver(
                archivo.as_deref(),
                &[Clase::Plano, Clase::Pdf, Clase::Modelo],
                *donde,
                chat,
            )?;
            match clase {
                Clase::Pdf => {
                    let (jpg, que) = foto_del_pdf(&ruta, pagina.unwrap_or(1), *zona, lado)?;
                    *captura = Some(jpg);
                    Ok(format!("Va adjunta {que} de «{nombre}»."))
                }
                Clase::Modelo => Err(
                    "mirar un modelo 3D aun no se puede en Windows: preguntale con preguntar_al_plano (categorias, niveles, elementos) o pide al usuario que lo abra en el visor 3D"
                        .into(),
                ),
                Clase::Plano => {
                    let (info, m) = info_del_plano(raiz, &ruta)?;
                    let z = match (zona, centrar_en) {
                        (Some(z), _) => *z,
                        (None, Some(t)) => al_plano::zona_de_texto(&info, t).ok_or_else(|| {
                            format!("no hay ningun texto «{t}» en «{nombre}»: buscalo antes con preguntar_al_plano (que = textos)")
                        })?,
                        (None, None) => match zona_de_donde(*donde, &ruta)? {
                            Some(z) => z,
                            None => info.extension().ok_or("el plano esta vacio")?,
                        },
                    };
                    if !(z[2] > z[0] && z[3] > z[1]) {
                        return Err("la «zona» no tiene ancho o alto".into());
                    }
                    *captura = Some(foto_del_plano(&m, z, lado)?);
                    Ok(al_plano::leyenda_de_zona(z, info.unidades(), &nombre))
                }
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// **Las pruebas que pintan de verdad** (Android f6ffe2f1): un DXF
    /// pequeno escrito por `crear_plano`, leido como lo lee el visor y
    /// pintado en la zona de su texto; y la hoja de un PDF, recortada.
    #[test]
    fn mirar_una_zona_pinta_el_plano_y_la_hoja() {
        let raiz = std::env::temp_dir().join(format!("pindesk-planos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let a = match serde_json::json!({
            "nombre": "casa", "unidades": "m",
            "entidades": [
                {"tipo": "rectangulo", "capa": "MUROS", "esquina": [0, 0], "tam": [10, 8]},
                {"tipo": "linea", "capa": "MUROS", "puntos": [[5, 0], [5, 8]]},
                {"tipo": "texto", "en": [2, 4], "texto": "COCINA", "altura": 0.3}
            ]
        }) {
            serde_json::Value::Object(o) => o,
            _ => unreachable!(),
        };
        let plano = pindesk_ia::artefactos::dxf::validar(&a).unwrap();
        let ruta = raiz.join("casa.dxf");
        std::fs::write(&ruta, pindesk_ia::artefactos::dxf::escribir(&plano)).unwrap();
        let chat = vec![("casa.dxf".to_string(), ruta.clone())];
        // Preguntar: los textos y la extension.
        let p = al_plano::validar(
            al_plano::PREGUNTAR,
            &serde_json::from_str(r#"{"que":"textos","buscar":"cocina"}"#).unwrap(),
        )
        .unwrap();
        let mut foto = None;
        let r = hacer(&p, &raiz, &chat, &mut foto).unwrap();
        assert!(r.contains("«COCINA» en (2, 4)"), "{r}");
        // Con lo que lee pindesk_cad::info: el area del contorno que rodea
        // el rotulo (el rectangulo de 10 x 8) y sus capas.
        let p = al_plano::validar(
            al_plano::PREGUNTAR,
            &serde_json::from_str(r#"{"que":"areas","buscar":"COCINA"}"#).unwrap(),
        )
        .unwrap();
        let r = hacer(&p, &raiz, &chat, &mut foto).unwrap();
        assert!(r.contains("80 m²"), "{r}");
        let p = al_plano::validar(
            al_plano::PREGUNTAR,
            &serde_json::from_str(r#"{"que":"capas"}"#).unwrap(),
        )
        .unwrap();
        let r = hacer(&p, &raiz, &chat, &mut foto).unwrap();
        assert!(r.contains("MUROS"), "{r}");
        assert!(foto.is_none());
        // Mirar: la zona de su texto, pintada (con tinta, no en blanco).
        let p = al_plano::validar(
            al_plano::MIRAR,
            &serde_json::from_str(r#"{"centrar_en":"COCINA","para":"leer"}"#).unwrap(),
        )
        .unwrap();
        let r = hacer(&p, &raiz, &chat, &mut foto).unwrap();
        assert!(r.contains("Va adjunta la zona de «casa.dxf»"), "{r}");
        let jpg = foto.take().expect("la foto de la zona");
        let f = raiz.join("zona.jpg");
        std::fs::write(&f, &jpg).unwrap();
        let img = pindesk_codec::imagen::cargar(&f).unwrap();
        assert_eq!(img.ancho.max(img.alto), al_plano::LADO_LEER);
        let oscuros = img.pixeles.chunks_exact(4).filter(|p| p[0] < 128).count();
        assert!(oscuros > 50, "lo pintado tiene tinta: {oscuros}");
        // Sin zona elegida en el visor, donde=zona_elegida lo dice.
        let p = al_plano::validar(
            al_plano::MIRAR,
            &serde_json::from_str(r#"{"donde":"zona_elegida","archivo":"casa.dxf"}"#).unwrap(),
        )
        .unwrap();
        assert!(
            hacer(&p, &raiz, &chat, &mut foto)
                .unwrap_err()
                .contains("no eligio ninguna zona")
        );
        // Con ella, la de esa zona.
        elegir_zona(&ruta, [0.0, 0.0, 5.0, 8.0]);
        let r = hacer(&p, &raiz, &chat, &mut foto).unwrap();
        assert!(r.contains("de (0, 0) a (5, 8)"), "{r}");
        assert!(foto.is_some());
        // Un archivo que no esta.
        let p = al_plano::validar(
            al_plano::PREGUNTAR,
            &serde_json::from_str(r#"{"que":"resumen","archivo":"otro.dwg"}"#).unwrap(),
        )
        .unwrap();
        assert!(
            hacer(&p, &raiz, &chat, &mut foto)
                .unwrap_err()
                .contains("no encuentro")
        );
        let _ = std::fs::remove_dir_all(&raiz);
    }
}

#[cfg(test)]
mod pruebas_del_turno {
    use super::*;

    #[test]
    fn lo_que_acaba_de_adjuntar_el_usuario_va_antes_que_lo_del_asistente() {
        let f = |n: &str| PathBuf::from(n);
        // Del mas nuevo al mas viejo: el plano que hizo el asistente es lo
        // ultimo del chat, pero el usuario acaba de mandar el suyo.
        let archivos = vec![
            ("hecho.dxf".to_string(), f("hecho.dxf"), true, 300),
            ("mio.dwg".to_string(), f("mio.dwg"), false, 250),
            ("viejo.dwg".to_string(), f("viejo.dwg"), false, 100),
            ("antes.dxf".to_string(), f("antes.dxf"), true, 50),
        ];
        let (lista, n) = por_turno(archivos, 200);
        let nombres: Vec<&str> = lista.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(nombres, ["mio.dwg", "viejo.dwg", "hecho.dxf", "antes.dxf"]);
        assert_eq!(n, 1);
        let (_, _, clase) =
            resolver_en_turno(None, &[Clase::Plano], Donde::Todo, &lista, n).unwrap();
        assert_eq!(clase, Clase::Plano);
        // Caso negativo: sin nada del turno, lo del usuario igual va antes
        // que lo del asistente.
        let (lista, n) = por_turno(
            vec![
                ("hecho.dxf".to_string(), f("hecho.dxf"), true, 300),
                ("mio.dwg".to_string(), f("mio.dwg"), false, 100),
            ],
            400,
        );
        assert_eq!(n, 0);
        assert_eq!(lista[0].0, "mio.dwg");
    }
}
