//! **Revit en el visor 3D, como en Android 0.209-0.216** (13-nov-2026, el
//! usuario: «aprovechar todo lo que hay dentro de un Revit: planos,
//! esquemas, elementos»). Al leer un Revit, el proceso aparte deja al lado
//! del modelo sus datos, lo que dibuja cada vista y lamina y sus tablas
//! (`pindesk_bim::AlLado`, el mismo JSON que Android). Aqui se ofrecen en el
//! clic derecho del visor, en «Revit», y de un clic en el boton «Datos y
//! planos» del riel (21-nov-2026, como en Android):
//!
//! - **Datos del proyecto**: el proyecto, el archivo, las revisiones, cada
//!   lamina con su cajetin, las vistas, los ejes y las habitaciones, en una
//!   pagina (el visor HTML).
//! - **Propiedades de lo elegido**: categoria, familia, tipo, nivel, fases,
//!   materiales y parametros (tambien los del tipo).
//! - **La planta de cada nivel**, sacada del modelo, y **las plantas,
//!   techos, secciones, alzados, vistas de diseno y leyendas** del archivo
//!   con sus anotaciones: un DXF (`pindesk_bim::dibujo_vista`) que se abre
//!   en el visor de planos.
//! - **Las laminas** (cada una del cajetin, emparejada con la que se
//!   dibuja) y **todas en un PDF**, cada pagina a su papel.
//! - **Las tablas de planificacion**, en CSV, en el visor de hojas.
//! - Si faltan las vistas (la cache se borro a medias), «Volver a leer».
//!
//! Lo hecho se guarda en `cache/bim/vistas/<clave del px3d>/` y la segunda
//! vez se abre sin rehacerlo.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use pindesk_bim::al_lado::{self, Datos, Etiquetas, Fallo, Indice, Tabla};
use pindesk_cad::ventana3d::{EntradaDeMenu, MenuDelModelo};
use pindesk_store::{Catalogo, Idioma, Ubicacion};

/// Sube si cambia lo que sale en un DXF o un PDF de las vistas (la cache
/// vieja deja de valer). 1: 13-nov-2026, Android 0.216 (vistas revision 2:
/// sin los «?» de los rotulos vacios, los ejes hasta el recorte, sin las
/// lineas invisibles del cajetin, los rellenos de los detalles). 2:
/// 21-nov-2026 (el dueño: «sus láminas no se ven dentro de los planos»):
/// las laminas hechas sin ninguna de sus vistas dentro (un modelo que no se
/// pudo leer en ese momento) se quedaban asi en la cache; ahora no se
/// guardan, y las de antes se rehacen. 3: 29-nov-2026, Android `fd27b67e`
/// (vistas revision 5): las vistas que ya traen todo dibujado (las plantas
/// y los alzados de un modelo de calculo) no cortan el modelo y llevan el
/// color y el grosor de sus capas. 4: 29-nov-2026, el titulo bajo el
/// dibujo, colgado de su borde de arriba como en Android (`escribirDxf`).
const REVISION_DE_VISTAS: u32 = 4;

const DATOS: u32 = 1;
const PROPIEDADES: u32 = 2;
const PDF: u32 = 3;
const RELEER: u32 = 4;
const NIVEL: u32 = 100;
const TABLA: u32 = 1_000;
const VISTA: u32 = 5_000;
/// Cuantas vistas caben en el menu (los numeros de las ordenes son de 16
/// bits).
const MAX_VISTAS: usize = 50_000;

/// Lo leido de un modelo: donde esta y lo que trae al lado.
pub struct Leido {
    pub px3d: PathBuf,
    /// El nombre del archivo original (para nombrar lo hecho).
    nombre: String,
    /// Si es un modelo de calculo de estructuras (SAP2000, ETABS…; Android
    /// 0.240): su menu no se llama «Revit».
    estructural: bool,
    niveles: Vec<(String, f64)>,
    datos: Option<Arc<Datos>>,
    indice: Result<Indice, Fallo>,
    tablas: Vec<Tabla>,
}

/// Lo que el visor de un modelo sabe de lo de al lado (se llena al leerlo).
#[derive(Default, Clone)]
pub struct Estado(Arc<Mutex<Option<Leido>>>);

impl Estado {
    /// Al leer el modelo en `px3d`: lo de al lado, si es un Revit.
    pub fn al_cargar(&self, original: &Path, px3d: &Path, m: &pindesk_cad::modelo3d::Modelo3d) {
        let datos = Datos::de(px3d).map(Arc::new);
        let leido = Leido {
            px3d: px3d.to_path_buf(),
            nombre: original
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "modelo".into()),
            estructural: pindesk_bim::estructural::es_estructural(original),
            niveles: m
                .niveles
                .iter()
                .map(|n| (n.nombre.clone(), n.cota))
                .collect(),
            indice: Indice::leer(px3d),
            tablas: Tabla::de(px3d),
            datos,
        };
        if let Ok(mut g) = self.0.lock() {
            *g = Some(leido);
        }
    }

    fn con<R>(&self, f: impl FnOnce(&Leido) -> R) -> Option<R> {
        let g = self.0.lock().ok()?;
        g.as_ref().map(f)
    }
}

/// Si el modelo leido es de un Revit y le faltan sus vistas (se perdieron de
/// la cache o se cortaron al escribir): entonces se vuelve a leer.
pub fn faltan_las_vistas(original: &Path, px3d: &Path) -> bool {
    crate::ficha_revit::es_revit(original)
        && al_lado::ruta_de_los_datos(px3d).is_file()
        && Indice::leer(px3d).is_err()
}

/// Las etiquetas de las fichas en el idioma de la app.
fn etiquetas(c: &Catalogo) -> Etiquetas {
    Etiquetas {
        proyecto: c.t("revit-campo-proyecto"),
        numero: c.t("revit-campo-numero"),
        edificio: c.t("revit-campo-edificio"),
        cliente: c.t("revit-campo-cliente"),
        direccion: c.t("revit-campo-direccion"),
        estado: c.t("revit-campo-estado"),
        fecha_emision: c.t("revit-campo-fecha-emision"),
        autor: c.t("revit-campo-autor"),
        organizacion: c.t("revit-campo-organizacion"),
        descripcion_organizacion: c.t("revit-campo-descripcion-org"),
        guardado_con: c.t("revit-campo-guardado-con"),
        guardado_en: c.t("revit-campo-guardado-en"),
        veces_guardado: c.t("revit-campo-veces-guardado"),
        trabajo_compartido: c.t("revit-campo-trabajo-compartido"),
        modelo_central: c.t("revit-campo-modelo-central"),
        usuario: c.t("revit-campo-usuario"),
        idioma: c.t("revit-campo-idioma"),
        fecha: c.t("revit-campo-fecha"),
        dibujo: c.t("revit-campo-dibujo"),
        comprobo: c.t("revit-campo-comprobo"),
        diseno: c.t("revit-campo-diseno"),
        aprobo: c.t("revit-campo-aprobo"),
        vistas: c.t("revit-campo-vistas"),
        revision: c.t("revit-campo-revision"),
        numero_corto: c.t("revit-numero-corto"),
        para: c.t("revit-para"),
        por: c.t("revit-por"),
        sin_datos: c.t("revit-sin-datos"),
        categoria: c.t("revit-campo-categoria"),
        familia: c.t("revit-campo-familia"),
        tipo: c.t("revit-campo-tipo"),
        nivel: c.t("revit-campo-nivel"),
        fase_creada: c.t("revit-campo-fase-creacion"),
        fase_demolida: c.t("revit-campo-fase-derribo"),
        material: c.t("revit-campo-material"),
        materiales: c.t("revit-campo-materiales"),
        del_tipo: c.t("revit-del-tipo"),
        id_revit: c.t("revit-campo-id-revit"),
        unidades: c.t("estructural-unidades"),
        nombres: nombres_estructurales(c),
        carga: c
            .t_args("estructural-carga", &{
                let mut a = fluent_bundle::FluentArgs::new();
                a.set("patron", "\u{1}");
                a
            })
            .replace('\u{1}', "{}"),
    }
}

/// Lo que dice un modelo de calculo de estructuras (`lector_estructural::ficha`,
/// en espanol) y su clave en el catalogo (`FichaDelModelo.kt` de Android).
const NOMBRES_ESTRUCTURALES: &[(&str, &str)] = &[
    ("Programa", "estructural-programa"),
    ("Unidades", "estructural-unidades"),
    ("Nudos", "estructural-nudos"),
    ("Vigas", "estructural-vigas"),
    ("Columnas", "estructural-columnas"),
    ("Arriostres", "estructural-arriostres"),
    ("Barras", "estructural-barras"),
    ("Enlaces", "estructural-enlaces"),
    ("Cables", "estructural-cables"),
    ("Tendones", "estructural-tendones"),
    ("Losas", "estructural-losas"),
    ("Muros", "estructural-muros"),
    ("Rampas", "estructural-rampas"),
    ("Áreas", "estructural-areas"),
    ("Sólidos", "estructural-solidos"),
    ("Apoyos", "estructural-apoyos"),
    ("Pisos", "estructural-pisos"),
    ("Niveles", "estructural-niveles"),
    ("Cargas", "estructural-cargas"),
    ("Avisos", "estructural-avisos"),
    ("Etiqueta", "estructural-etiqueta"),
    ("Sección", "estructural-seccion"),
    ("Forma", "estructural-forma"),
    ("Medidas", "estructural-medidas"),
    ("Medidas (aprox.)", "estructural-medidas-aprox"),
    ("Longitud", "estructural-longitud"),
    ("Nudo I", "estructural-nudo-i"),
    ("Nudo J", "estructural-nudo-j"),
    ("Nudo", "estructural-nudo"),
    ("Ángulo", "estructural-angulo"),
    ("Punto de inserción", "estructural-insercion"),
    ("Espesor", "estructural-espesor"),
    ("Superficie", "estructural-superficie"),
    ("Tipo de apoyo", "estructural-tipo-apoyo"),
    ("Restricciones", "estructural-restricciones"),
    ("Muelle", "estructural-muelle"),
];

fn nombres_estructurales(c: &Catalogo) -> std::collections::HashMap<String, String> {
    NOMBRES_ESTRUCTURALES
        .iter()
        .map(|(n, k)| (n.to_string(), c.t(k)))
        .collect()
}

/// Lo que dice la ficha de un binario de calculo que no se dibuja
/// (`binario::examinar` y `csi_binario::ficha` de lector-estructural, en
/// espanol) y su clave en el catalogo (`etiquetasDelBinario` de
/// `ModeloBinarioDeCalculo.kt` de Android, 29-nov-2026).
const NOMBRES_DEL_BINARIO: &[(&str, &str)] = &[
    ("Título", "estructural-f-titulo"),
    ("Asunto", "estructural-f-asunto"),
    ("Palabras clave", "estructural-f-palabras"),
    ("Creado con la versión", "estructural-f-creado"),
    ("Guardado con la versión", "estructural-f-guardado-version"),
    ("Tipo de estructura", "estructural-f-tipo-estructura"),
    ("Barras, paneles y objetos", "estructural-f-objetos"),
    ("Elementos finitos de barra", "estructural-f-ef-barra"),
    (
        "Elementos finitos de superficie",
        "estructural-f-ef-superficie",
    ),
    ("Elementos finitos sólidos", "estructural-f-ef-solidos"),
    ("Extensión del modelo", "estructural-f-extension"),
    ("Contenido", "estructural-f-contenido"),
    ("Versión de almacenamiento", "estructural-f-almacenamiento"),
    ("Secciones", "estructural-f-secciones"),
    ("Secciones de área", "estructural-f-secciones-area"),
    ("Patrones de carga", "estructural-f-patrones"),
    ("Combinaciones", "estructural-f-combinaciones"),
    ("Nota", "estructural-f-nota"),
    ("Tipo", "estructural-f-tipo"),
    ("Materiales", "estructural-f-materiales"),
];

/// Los nombres de la ficha de un binario en el idioma de la app: los suyos y
/// los de un modelo de calculo («Nudos», «Pisos», «Unidades»…).
pub(crate) fn nombres_del_binario(c: &Catalogo) -> std::collections::HashMap<String, String> {
    let mut m = nombres_estructurales(c);
    m.extend(
        NOMBRES_DEL_BINARIO
            .iter()
            .map(|(n, k)| (n.to_string(), c.t(k))),
    );
    m
}

/// Las laminas del menu: el titulo y el indice de la que se dibuja.
fn laminas(l: &Leido) -> Vec<(String, usize)> {
    let Ok(ind) = &l.indice else {
        return Vec::new();
    };
    let dibujables: Vec<(usize, &al_lado::Resumen)> = ind
        .vistas
        .iter()
        .enumerate()
        .filter(|(_, r)| r.es_lamina())
        .collect();
    let solo: Vec<al_lado::Resumen> = dibujables.iter().map(|(_, r)| (*r).clone()).collect();
    let del_cajetin = l
        .datos
        .as_ref()
        .map(|d| d.laminas.as_slice())
        .unwrap_or(&[]);
    al_lado::emparejar(del_cajetin, &solo)
        .into_iter()
        .filter_map(|(c, r)| {
            let r = r?;
            let titulo = c
                .and_then(|c| del_cajetin.get(c))
                .map(|c| c.titulo())
                .unwrap_or_else(|| solo[r].titulo());
            Some((titulo, dibujables[r].0))
        })
        .collect()
}

/// **La planta de cada nivel** (su nombre con su cota y su orden), **de
/// arriba abajo**, como se lee un edificio (Android `FichaDelModelo`,
/// «Plantas del modelo»): el ultimo nivel primero.
fn plantas_por_nivel(l: &Leido) -> Vec<(String, u32)> {
    let mut v: Vec<(String, u32)> = l
        .niveles
        .iter()
        .enumerate()
        .take((TABLA - NIVEL) as usize)
        .map(|(k, (n, cota))| (format!("{n}  ({cota:.2} m)"), NIVEL + k as u32))
        .collect();
    v.reverse();
    v
}

/// **Lo que se puede dibujar del modelo, por clase** (el nombre de cada
/// clase y, de cada vista, su nombre y su orden): las plantas por nivel, las
/// vistas del archivo por clase y las laminas. Lo mismo en el menu «Revit»
/// del 3D y en el del visor de planos (las otras vistas del modelo).
fn grupos(c: &Catalogo, l: &Leido) -> Vec<(String, Vec<(String, u32)>)> {
    let mut g = Vec::new();
    if !l.niveles.is_empty() {
        g.push((c.t("revit-plantas-por-nivel"), plantas_por_nivel(l)));
    }
    let Ok(ind) = &l.indice else { return g };
    for clase in al_lado::ORDEN_DE_CLASES.iter().filter(|c| **c != "lamina") {
        let mut de: Vec<(usize, &al_lado::Resumen)> = ind
            .vistas
            .iter()
            .enumerate()
            .take(MAX_VISTAS)
            .filter(|(_, r)| r.clase == *clase)
            .collect();
        if de.is_empty() {
            continue;
        }
        // Las plantas de arriba abajo, como se lee un edificio; lo demas,
        // por nombre (Android `FichaDelModelo`).
        de.sort_by(|a, b| al_lado::orden_en_su_clase(a.1, b.1));
        let de = de
            .into_iter()
            .map(|(k, r)| {
                let e = r.escala.map(|e| format!("  (1:{e})")).unwrap_or_default();
                (format!("{}{e}", r.nombre), VISTA + k as u32)
            })
            .collect();
        g.push((c.t(al_lado::clave_de_clase(clase)), de));
    }
    let ls: Vec<(String, u32)> = laminas(l)
        .into_iter()
        .filter(|(_, k)| *k < MAX_VISTAS)
        .map(|(t, k)| (t, VISTA + k as u32))
        .collect();
    if !ls.is_empty() {
        g.push((c.t("revit-clase-laminas"), ls));
    }
    g
}

/// **Las entradas del menu «Revit»**. Un modelo que no trae nada al lado (un
/// IFC, un plano en 3D) tiene, si tiene niveles, la planta de cada uno, en
/// «Datos y planos» (21-nov-2026, como el boton del riel de Android, que sale
/// con datos o con niveles); sin niveles, nada.
fn entradas(c: &Catalogo, l: &Leido, elegido: Option<u32>) -> Vec<EntradaDeMenu> {
    let orden = |id: u32, texto: String| EntradaDeMenu::Orden { id, texto };
    let plantas = || EntradaDeMenu::Sub {
        texto: c.t("revit-plantas-por-nivel"),
        dentro: plantas_por_nivel(l)
            .into_iter()
            .map(|(t, id)| orden(id, t))
            .collect(),
    };
    if l.datos.is_none() && l.indice.is_err() {
        if l.niveles.is_empty() {
            return Vec::new();
        }
        return vec![EntradaDeMenu::Sub {
            texto: c.t("cad-modelo-datos-y-planos"),
            dentro: vec![plantas()],
        }];
    }
    let mut dentro = Vec::new();
    if l.datos.is_some() {
        dentro.push(orden(DATOS, c.t("revit-datos")));
    }
    if let (Some(e), Some(d)) = (elegido, &l.datos)
        && d.ficha_del_elemento(e as usize, &Etiquetas::default())
            .is_some()
    {
        dentro.push(orden(PROPIEDADES, c.t("revit-propiedades")));
    }
    dentro.push(EntradaDeMenu::Raya);
    let laminas = c.t("revit-clase-laminas");
    for (texto, vistas) in grupos(c, l) {
        let mut sub: Vec<EntradaDeMenu> = Vec::new();
        // Las laminas, con «Todas en un PDF» delante.
        if texto == laminas && l.indice.is_ok() {
            sub.push(orden(PDF, c.t("revit-laminas-pdf")));
            sub.push(EntradaDeMenu::Raya);
        }
        sub.extend(vistas.into_iter().map(|(t, id)| orden(id, t)));
        dentro.push(EntradaDeMenu::Sub { texto, dentro: sub });
    }
    if l.indice.is_err() {
        dentro.push(orden(RELEER, c.t("revit-releer")));
    }
    if !l.tablas.is_empty() {
        dentro.push(EntradaDeMenu::Sub {
            texto: c.t("revit-tablas"),
            dentro: l
                .tablas
                .iter()
                .enumerate()
                .take((VISTA - TABLA) as usize)
                .map(|(k, t)| orden(TABLA + k as u32, t.nombre.clone()))
                .collect(),
        });
    }
    vec![EntradaDeMenu::Sub {
        texto: c.t(if l.estructural {
            "estructural-menu"
        } else {
            "revit-menu"
        }),
        dentro,
    }]
}

/// El menu del visor para el modelo de `original`.
pub fn menu(
    idioma: Idioma,
    ubicacion: Ubicacion,
    original: &Path,
    estado: &Estado,
) -> MenuDelModelo {
    let (e1, e2) = (estado.clone(), estado.clone());
    let original = original.to_path_buf();
    MenuDelModelo {
        entradas: Arc::new(move |elegido| {
            let c = Catalogo::nuevo(idioma);
            e1.con(|l| entradas(&c, l, elegido)).unwrap_or_default()
        }),
        hacer: Arc::new(move |id, elegido| {
            let (estado, ubicacion, original) = (e2.clone(), ubicacion.clone(), original.clone());
            let _ = std::thread::Builder::new()
                .name("revit-del-modelo".into())
                .spawn(move || hacer(idioma, &ubicacion, &original, &estado, id, elegido));
        }),
    }
}

/// Un aviso de Windows.
fn avisar(c: &Catalogo, texto: String) {
    let toast = pindesk_shell::notificacion::Toast {
        titulo: c.t("revit-menu"),
        texto,
        ..Default::default()
    };
    pindesk_shell::notificacion::mostrar_o(toast, |_| {});
}

/// La carpeta de lo hecho de un modelo leido.
fn carpeta(raiz: &Path, px3d: &Path) -> PathBuf {
    let clave = px3d
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    raiz.join("cache").join("bim").join("vistas").join(clave)
}

/// Si lo de `ruta` ya esta hecho.
fn ya_hecho(ruta: &Path) -> bool {
    std::fs::metadata(ruta).is_ok_and(|m| m.len() > 0)
}

/// Lo hecho en `ruta` o, si no esta, hecho con `hacer` y guardado.
fn hecho_o(ruta: &Path, hacer: impl FnOnce() -> Option<Vec<u8>>) -> Option<PathBuf> {
    hecho_o_de_paso(ruta, || hacer().map(|b| (b, true)))
}

/// Como [`hecho_o`], y si `hacer` dice que no vale para la proxima vez (una
/// lamina sin ninguna de sus vistas dentro), va aparte (`de-paso-…`, que se
/// pisa cada vez) y la proxima se vuelve a hacer.
fn hecho_o_de_paso(
    ruta: &Path,
    hacer: impl FnOnce() -> Option<(Vec<u8>, bool)>,
) -> Option<PathBuf> {
    if ya_hecho(ruta) {
        return Some(ruta.to_path_buf());
    }
    let (b, guardar) = hacer()?;
    let ruta = if guardar {
        ruta.to_path_buf()
    } else {
        let nombre = ruta.file_name()?.to_string_lossy().into_owned();
        ruta.with_file_name(format!("de-paso-{nombre}"))
    };
    std::fs::create_dir_all(ruta.parent()?).ok()?;
    let t = ruta.with_extension("tmp");
    std::fs::write(&t, b).ok()?;
    std::fs::rename(&t, &ruta).ok()?;
    Some(ruta)
}

/// **Si una lamina dibujada vale para la proxima vez**: si trae ventanas,
/// alguna tiene que haber quedado dentro (sin el modelo o sin las vistas,
/// solo salia el cajetin, y asi se quedaba).
fn lamina_completa(ventanas: usize, puestas: usize) -> bool {
    ventanas == 0 || puestas > 0
}

fn modelo_de(px3d: &Path) -> Option<pindesk_cad::modelo3d::Modelo3d> {
    pindesk_cad::modelo3d::Modelo3d::de_bytes(&std::fs::read(px3d).ok()?)
}

/// El DXF de la vista `k` del indice (hecho si no esta).
fn dxf_de_vista(
    raiz: &Path,
    l: &Leido,
    k: usize,
    m: &mut Option<pindesk_cad::modelo3d::Modelo3d>,
) -> Option<PathBuf> {
    let ruta = ruta_de_vista(raiz, l, k)?;
    let ind = l.indice.as_ref().ok()?;
    let r = ind.vistas.get(k)?;
    hecho_o_de_paso(&ruta, || {
        let v = al_lado::leer_vista(&l.px3d, r.id)?;
        if m.is_none() && (!r.es_lamina() || !v.ventanas.is_empty()) {
            *m = modelo_de(&l.px3d);
        }
        let px3d = l.px3d.clone();
        let (dxf, hecho) = pindesk_bim::dibujo_vista::dxf_de_vista(
            m.as_ref(),
            &v,
            l.datos.as_deref(),
            &ind.capas,
            &ind.estilos,
            &move |id| al_lado::leer_vista(&px3d, id),
        )?;
        tracing::info!(vista = r.id, clase = %r.clase, ?hecho, ventanas = v.ventanas.len(), "vista de Revit dibujada");
        let completa = !r.es_lamina() || lamina_completa(v.ventanas.len(), hecho.vistas);
        if !completa {
            tracing::warn!(
                vista = r.id,
                ventanas = v.ventanas.len(),
                modelo = m.is_some(),
                "lamina de Revit sin ninguna de sus vistas: no se guarda"
            );
        }
        Some((dxf.into_bytes(), completa))
    })
}

/// Donde va el DXF de la vista `k` del indice.
fn ruta_de_vista(raiz: &Path, l: &Leido, k: usize) -> Option<PathBuf> {
    let r = l.indice.as_ref().ok()?.vistas.get(k)?;
    Some(carpeta(raiz, &l.px3d).join(format!(
        "v{REVISION_DE_VISTAS}-{}-{}",
        r.id,
        al_lado::nombre_de_archivo(&l.nombre, &r.titulo(), "dxf")
    )))
}

/// Donde va el DXF de la planta del nivel `k`, sacada del modelo.
fn ruta_de_nivel(raiz: &Path, l: &Leido, k: usize) -> Option<PathBuf> {
    let (nivel, _) = l.niveles.get(k)?;
    Some(carpeta(raiz, &l.px3d).join(format!(
        "v{REVISION_DE_VISTAS}-n{k}-{}",
        al_lado::nombre_de_archivo(&l.nombre, nivel, "dxf")
    )))
}

/// La vista ya dibujada (su indice) de la planta del nivel `k`, si la hay.
fn planta_dibujada(l: &Leido, k: usize) -> Option<usize> {
    let (nivel, _) = l.niveles.get(k)?;
    l.indice
        .as_ref()
        .ok()?
        .planta_dibujada(nivel)
        .filter(|v| *v < MAX_VISTAS)
}

/// **El plano de la orden `id`** (una planta por nivel o una vista o lamina
/// del archivo), hecho si no esta; si no hay nada que dibujar, la clave del
/// aviso. Mientras se hace uno nuevo, un aviso lo dice.
fn plano_de_orden(c: &Catalogo, raiz: &Path, l: &Leido, id: u32) -> Result<PathBuf, &'static str> {
    let avisar_si_falta = |ruta: Option<&Path>, nombre: &str| {
        if ruta.is_some_and(|r| !ya_hecho(r)) {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("vista", nombre.to_string());
            avisar(c, c.t_args("revit-dibujando", &a));
        }
    };
    match id {
        n if (NIVEL..TABLA).contains(&n) => {
            let k = (n - NIVEL) as usize;
            // Un modelo de calculo trae la planta de cada piso ya dibujada
            // (secciones, ejes, cotas): esa (29-nov-2026, Android `fd27b67e`).
            if let Some(v) = planta_dibujada(l, k) {
                return plano_de_orden(c, raiz, l, VISTA + v as u32);
            }
            let (ruta, (nivel, _)) = ruta_de_nivel(raiz, l, k)
                .zip(l.niveles.get(k))
                .ok_or("revit-planta-sin-corte")?;
            avisar_si_falta(Some(&ruta), nivel);
            hecho_o(&ruta, || {
                let m = modelo_de(&l.px3d)?;
                let titulo = |n: &str, corte: f64| {
                    let mut a = fluent_bundle::FluentArgs::new();
                    a.set("nivel", n.to_string());
                    a.set("corte", format!("{corte:.2}"));
                    c.t_args("revit-planta-titulo", &a)
                };
                pindesk_bim::dibujo_vista::planta_de_nivel(&m, k, l.datos.as_deref(), &titulo)
                    .map(|(d, _)| d.into_bytes())
            })
            .ok_or("revit-planta-sin-corte")
        }
        n if n >= VISTA => {
            let k = (n - VISTA) as usize;
            let titulo = l
                .indice
                .as_ref()
                .ok()
                .and_then(|i| i.vistas.get(k))
                .map(|r| r.titulo())
                .unwrap_or_default();
            avisar_si_falta(ruta_de_vista(raiz, l, k).as_deref(), &titulo);
            let mut m = None;
            dxf_de_vista(raiz, l, k, &mut m).ok_or("revit-vista-sin-dibujo")
        }
        _ => Err("revit-vista-sin-dibujo"),
    }
}

/// **Las otras vistas del modelo** para el visor del plano de la orden `id`
/// (ver `plano_cad::Vecinas`): las mismas del menu, y al elegir una se hace
/// su plano.
fn vecinas(idioma: Idioma, raiz: &Path, l: Arc<Leido>, id: u32) -> crate::plano_cad::Vecinas {
    let c = Catalogo::nuevo(idioma);
    let g = grupos(&c, &l);
    let ordenes: Vec<u32> = g.iter().flat_map(|(_, v)| v.iter().map(|x| x.1)).collect();
    let actual = ordenes.iter().position(|o| *o == id);
    let raiz = raiz.to_path_buf();
    crate::plano_cad::Vecinas {
        rotulo: c.t("revit-otras-vistas"),
        grupos: g
            .into_iter()
            .map(|(t, v)| (t, v.into_iter().map(|x| x.0).collect()))
            .collect(),
        actual,
        abrir: Arc::new(move |k| {
            let c = Catalogo::nuevo(idioma);
            let id = *ordenes.get(k)?;
            match plano_de_orden(&c, &raiz, &l, id) {
                Ok(r) => Some(r),
                Err(clave) => {
                    avisar(&c, c.t(clave));
                    None
                }
            }
        }),
    }
}

fn hacer(
    idioma: Idioma,
    ubicacion: &Ubicacion,
    original: &Path,
    estado: &Estado,
    id: u32,
    elegido: Option<u32>,
) {
    let c = Catalogo::nuevo(idioma);
    let raiz = ubicacion.raiz().to_path_buf();
    if id == RELEER {
        releer(&c, &raiz, original, estado);
        return;
    }
    // Lo de al lado se lee una vez: aqui se copia lo que hace falta.
    let Some(l) = estado.con(|l| Leido {
        px3d: l.px3d.clone(),
        nombre: l.nombre.clone(),
        estructural: l.estructural,
        niveles: l.niveles.clone(),
        datos: l.datos.clone(),
        indice: l.indice.clone(),
        tablas: l.tablas.clone(),
    }) else {
        return;
    };
    let l = Arc::new(l);
    let dir = carpeta(&raiz, &l.px3d);
    match id {
        DATOS | PROPIEDADES => {
            let Some(d) = &l.datos else { return };
            let html = if id == DATOS {
                Some(html_del_proyecto(&c, &l, d))
            } else {
                elegido.and_then(|e| html_del_elemento(&c, d, e as usize))
            };
            let Some(html) = html else { return };
            let nombre = if id == DATOS {
                al_lado::nombre_de_archivo(&l.nombre, &c.t("revit-datos"), "html")
            } else {
                al_lado::nombre_de_archivo(&l.nombre, &format!("{}", elegido.unwrap_or(0)), "html")
            };
            let ruta = dir.join(nombre);
            if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&ruta, html).is_ok() {
                crate::visor_html::lanzar(idioma, &ruta);
            }
        }
        PDF => {
            avisar(&c, c.t("revit-laminas-pdf-haciendo"));
            match laminas_en_pdf(&raiz, &c, &l) {
                Some(r) => crate::lector_pdf::lanzar(idioma, ubicacion.clone(), &r),
                None => avisar(&c, c.t("revit-laminas-pdf-fallo")),
            }
        }
        // Una planta por nivel, una vista o una lamina: su plano, con las
        // demas del modelo a mano en el visor.
        n if (NIVEL..TABLA).contains(&n) || n >= VISTA => match plano_de_orden(&c, &raiz, &l, n) {
            Ok(r) => {
                let v = vecinas(idioma, &raiz, l.clone(), n);
                crate::plano_cad::lanzar_con_vecinas(idioma, ubicacion.clone(), &r, Some(v));
            }
            Err(clave) => avisar(&c, c.t(clave)),
        },
        n if (TABLA..VISTA).contains(&n) => {
            let Some(t) = l.tablas.get((n - TABLA) as usize) else {
                return;
            };
            let ruta = dir.join(al_lado::nombre_de_archivo(&l.nombre, &t.nombre, "csv"));
            if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&ruta, t.csv()).is_ok() {
                crate::visor_hoja::lanzar(idioma, &ruta);
            }
        }
        _ => {}
    }
}

/// **Todas las laminas en un PDF**, una por pagina a su papel (A1: 2384 ×
/// 1684 pt). Una a una: de cada lamina solo esta en memoria la suya.
fn laminas_en_pdf(raiz: &Path, c: &Catalogo, l: &Leido) -> Option<PathBuf> {
    let ind = l.indice.as_ref().ok()?;
    let ruta = carpeta(raiz, &l.px3d).join(format!(
        "v{REVISION_DE_VISTAS}-{}",
        al_lado::nombre_de_archivo(&l.nombre, &c.t("revit-clase-laminas"), "pdf")
    ));
    hecho_o(&ruta, || {
        let mut m = None;
        let mut hojas: Vec<(PathBuf, Option<[f64; 4]>)> = Vec::new();
        for (_, k) in laminas(l) {
            let Some(dxf) = dxf_de_vista(raiz, l, k, &mut m) else {
                continue;
            };
            // El papel de la lamina, en milimetros (lo dibujado va en mm).
            let papel = al_lado::leer_vista(&l.px3d, ind.vistas[k].id)
                .and_then(|v| v.papel)
                .map(|p| p.map(|x| x * 1000.0))
                .filter(|p| p[2] > p[0] && p[3] > p[1]);
            hojas.push((dxf, papel));
        }
        drop(m);
        if hojas.is_empty() {
            return None;
        }
        match crate::plano_cad::exportar::laminas_en_pdf(raiz, &hojas) {
            Ok(b) => Some(b),
            Err(e) => {
                tracing::warn!(?e, "no se pudo hacer el PDF de las laminas");
                None
            }
        }
    })
}

/// «Volver a leer»: el modelo se lee otra vez (las vistas se escriben al
/// lado) y lo de al lado se pone al dia.
fn releer(c: &Catalogo, raiz: &Path, original: &Path, estado: &Estado) {
    avisar(c, c.t("revit-releyendo"));
    if let Some(px3d) = estado.con(|l| l.px3d.clone()) {
        let _ = std::fs::remove_file(&px3d);
    }
    match crate::modelo_bim::cargar_con_ruta(raiz, original) {
        Ok((m, px3d)) => estado.al_cargar(original, &px3d, &m),
        Err(e) => {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("motivo", e);
            avisar(c, c.t_args("revit-releer-fallo", &a));
        }
    }
}

// ------------------------------------------------------------ las fichas

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '&' => o.push_str("&amp;"),
            '"' => o.push_str("&quot;"),
            c => o.push(c),
        }
    }
    o
}

fn pagina(titulo: &str, cuerpo: &str) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{t}</title><style>\
         body{{font-family:'Segoe UI',sans-serif;margin:24px;color:#1b1b1f;background:#fff}}\
         h1{{font-size:22px}}h2{{font-size:17px;margin-top:26px;border-bottom:1px solid #ddd;padding-bottom:4px}}\
         h3{{font-size:14px;margin:14px 0 4px}}table{{border-collapse:collapse;margin:4px 0}}\
         td,th{{padding:3px 10px 3px 0;vertical-align:top;text-align:left;font-size:13px}}\
         th{{color:#666;font-weight:600}}.n{{color:#666}}\
         @media (prefers-color-scheme:dark){{body{{background:#1e1e22;color:#e8e8ea}}th,.n{{color:#aaa}}h2{{border-color:#444}}}}\
         </style></head><body><h1>{t}</h1>{cuerpo}</body></html>",
        t = esc(titulo)
    )
}

fn tabla(filas: &[(String, String)]) -> String {
    let mut s = String::from("<table>");
    for (n, v) in filas {
        s.push_str(&format!("<tr><th>{}</th><td>{}</td></tr>", esc(n), esc(v)));
    }
    s.push_str("</table>");
    s
}

/// **La ficha del proyecto**: datos, archivo, revisiones, laminas con su
/// cajetin, vistas por clase, ejes y habitaciones.
fn html_del_proyecto(c: &Catalogo, l: &Leido, d: &Datos) -> String {
    let e = etiquetas(c);
    let mut s = String::new();
    let p = d.ficha_del_proyecto(&e);
    s.push_str(&format!("<h2>{}</h2>", esc(&c.t("revit-datos"))));
    if p.is_empty() {
        s.push_str(&format!(
            "<p class=n>{}</p>",
            esc(&c.t("revit-sin-proyecto"))
        ));
    } else {
        s.push_str(&tabla(&p));
    }
    let a = d.ficha_del_archivo(&e);
    if !a.is_empty() {
        s.push_str(&format!(
            "<h2>{}</h2>{}",
            esc(&c.t("revit-archivo")),
            tabla(&a)
        ));
    }
    if !d.revisiones.is_empty() {
        s.push_str(&format!("<h2>{}</h2><ul>", esc(&c.t("revit-revisiones"))));
        for r in &d.revisiones {
            s.push_str(&format!("<li>{}</li>", esc(&d.en_un_renglon(r, &e))));
        }
        s.push_str("</ul>");
    }
    if !d.laminas.is_empty() {
        s.push_str(&format!(
            "<h2>{} ({})</h2>",
            esc(&c.t("revit-clase-laminas")),
            d.laminas.len()
        ));
        for x in &d.laminas {
            s.push_str(&format!(
                "<h3>{}</h3>{}",
                esc(&x.titulo()),
                tabla(&d.ficha_de_la_lamina(x, &e))
            ));
        }
    }
    if let Ok(ind) = &l.indice {
        for clase in al_lado::ORDEN_DE_CLASES.iter().filter(|c| **c != "lamina") {
            let mut v: Vec<&al_lado::Resumen> =
                ind.vistas.iter().filter(|r| r.clase == *clase).collect();
            if v.is_empty() {
                continue;
            }
            v.sort_by_key(|r| r.nombre.to_lowercase());
            s.push_str(&format!(
                "<h2>{} ({})</h2><ul>",
                esc(&c.t(al_lado::clave_de_clase(clase))),
                v.len()
            ));
            for r in v {
                let mas: Vec<String> = [
                    r.escala.map(|x| format!("1:{x}")),
                    r.lamina.clone(),
                    r.nivel.clone(),
                ]
                .into_iter()
                .flatten()
                .collect();
                let mas = if mas.is_empty() {
                    String::new()
                } else {
                    format!(" <span class=n>({})</span>", esc(&mas.join(" · ")))
                };
                s.push_str(&format!("<li>{}{mas}</li>", esc(&r.nombre)));
            }
            s.push_str("</ul>");
        }
    }
    if !d.ejes.is_empty() {
        let nombres: Vec<&str> = d.ejes.iter().map(|g| g.nombre.as_str()).collect();
        s.push_str(&format!(
            "<h2>{} ({})</h2><p>{}</p>",
            esc(&c.t("revit-ejes")),
            d.ejes.len(),
            esc(&nombres.join(", "))
        ));
    }
    if !d.habitaciones.is_empty() {
        s.push_str(&format!(
            "<h2>{} ({})</h2><table>",
            esc(&c.t("revit-habitaciones")),
            d.habitaciones.len()
        ));
        for h in &d.habitaciones {
            s.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td class=n>{}</td></tr>",
                esc(h.numero.as_deref().unwrap_or("")),
                esc(h.nombre.as_deref().unwrap_or("")),
                esc(h.nivel.as_deref().unwrap_or(""))
            ));
        }
        s.push_str("</table>");
    }
    let titulo = d
        .proyecto
        .as_ref()
        .and_then(|p| p.nombre.clone())
        .unwrap_or_else(|| l.nombre.clone());
    pagina(&titulo, &s)
}

/// **Las propiedades de un elemento** (por su indice en el modelo 3D).
fn html_del_elemento(c: &Catalogo, d: &Datos, indice: usize) -> Option<String> {
    let f = d.ficha_del_elemento(indice, &etiquetas(c))?;
    let x = d.elementos.get(indice)?;
    let titulo: Vec<&str> = [x.familia.as_deref(), x.tipo.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    let titulo = if titulo.is_empty() {
        c.t("revit-propiedades")
    } else {
        titulo.join(" · ")
    };
    Some(pagina(&titulo, &tabla(&f)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_nombres_de_la_ficha_de_un_binario_estan_en_el_catalogo() {
        // Lo que dice lector-estructural de un binario, en otro idioma: cada
        // nombre tiene su texto (y los de un modelo de calculo siguen).
        let c = Catalogo::nuevo(pindesk_store::Idioma::Ingles);
        let m = nombres_del_binario(&c);
        for (n, k) in NOMBRES_DEL_BINARIO {
            assert_ne!(m[*n], *k, "{n}");
        }
        assert_eq!(m["Nudos"], c.t("estructural-nudos"));
        assert_eq!(m["Título"], "Title");
        // Caso negativo: lo que no esta no se inventa.
        assert!(!m.contains_key("Autor"));
    }

    fn leido(datos: Option<Datos>, indice: Result<Indice, Fallo>) -> Leido {
        Leido {
            px3d: PathBuf::from("x.px3d"),
            nombre: "obra.rvt".into(),
            estructural: false,
            niveles: vec![("Nivel 1".into(), 0.0)],
            datos: datos.map(Arc::new),
            indice,
            tablas: vec![Tabla {
                nombre: "Puertas".into(),
                columnas: vec!["Marca".into()],
                ..Default::default()
            }],
        }
    }

    fn ordenes(e: &[EntradaDeMenu], v: &mut Vec<u32>) {
        for x in e {
            match x {
                EntradaDeMenu::Orden { id, .. } => v.push(*id),
                EntradaDeMenu::Sub { dentro, .. } => ordenes(dentro, v),
                EntradaDeMenu::Raya => {}
            }
        }
    }

    #[test]
    fn el_menu_de_un_revit_trae_sus_vistas_laminas_y_tablas() {
        let c = Catalogo::nuevo(Idioma::Espanol);
        let ind = Indice::de_texto(r#"{"capas":[],"indice":[{"id":5,"clase":"planta","nombre":"N1"},{"id":6,"clase":"lamina","nombre":"Planta","numero":"A1"}]}"#).unwrap();
        let datos = Datos {
            laminas: vec![al_lado::Lamina {
                numero: Some("A1".into()),
                nombre: "Planta".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let l = leido(Some(datos), Ok(ind));
        let m = entradas(&c, &l, None);
        let mut v = Vec::new();
        ordenes(&m, &mut v);
        assert!(v.contains(&DATOS) && v.contains(&PDF) && v.contains(&NIVEL) && v.contains(&TABLA));
        assert!(v.contains(&VISTA) && v.contains(&(VISTA + 1)));
        // Caso negativo: sin elemento elegido no hay propiedades; sin las
        // vistas, «Volver a leer»; sin nada al lado (un IFC), sin menu.
        assert!(!v.contains(&PROPIEDADES));
        let l = leido(Some(Datos::default()), Err(Fallo::SinArchivo));
        let mut v = Vec::new();
        ordenes(&entradas(&c, &l, None), &mut v);
        assert!(v.contains(&RELEER) && !v.contains(&VISTA));
        // Un IFC con niveles: solo sus plantas; sin niveles, sin menu.
        let ifc = leido(None, Err(Fallo::SinArchivo));
        let mut v = Vec::new();
        ordenes(&entradas(&c, &ifc, None), &mut v);
        assert_eq!(v, vec![NIVEL]);
        let sin_niveles = Leido {
            niveles: Vec::new(),
            ..leido(None, Err(Fallo::SinArchivo))
        };
        assert!(entradas(&c, &sin_niveles, None).is_empty());
    }

    /// **Las otras vistas del visor de planos** (21-nov-2026): las mismas
    /// del menu, por clase, con la abierta marcada; y una lamina sin
    /// ninguna de sus vistas dentro no se guarda para la proxima vez.
    #[test]
    fn el_visor_de_planos_lleva_las_otras_vistas_del_modelo() {
        let c = Catalogo::nuevo(Idioma::Espanol);
        let ind = Indice::de_texto(r#"{"capas":[],"indice":[{"id":5,"clase":"planta","nombre":"N1","escala":100},{"id":7,"clase":"seccion","nombre":"Corte A"},{"id":6,"clase":"lamina","nombre":"Planta","numero":"A1"}]}"#).unwrap();
        let datos = Datos {
            laminas: vec![al_lado::Lamina {
                numero: Some("A1".into()),
                nombre: "Planta".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let l = Arc::new(leido(Some(datos), Ok(ind)));
        let g = grupos(&c, &l);
        let clases: Vec<&str> = g.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(
            clases,
            vec![
                c.t("revit-plantas-por-nivel"),
                c.t("revit-clase-plantas"),
                c.t("revit-clase-secciones"),
                c.t("revit-clase-laminas"),
            ]
        );
        assert_eq!(g[1].1, vec![("N1  (1:100)".to_string(), VISTA)]);
        assert_eq!(g[3].1, vec![("A1 · Planta".to_string(), VISTA + 2)]);
        // En el visor: la lamina abierta es la cuarta de todas.
        let v = vecinas(Idioma::Espanol, Path::new("."), l.clone(), VISTA + 2);
        assert_eq!(v.actual, Some(3));
        assert_eq!(pindesk_cad::otras_vistas::cuantas(&v.grupos), 4);
        assert_eq!(v.rotulo, c.t("revit-otras-vistas"));
        // Caso negativo: una orden que no es de ninguna vista no marca nada.
        assert_eq!(
            vecinas(Idioma::Espanol, Path::new("."), l, TABLA).actual,
            None
        );
        // Una lamina con ventanas y ninguna puesta no vale para despues.
        assert!(lamina_completa(0, 0) && lamina_completa(2, 1));
        assert!(!lamina_completa(2, 0));
    }

    #[test]
    fn lo_de_paso_no_se_toma_por_hecho() {
        let dir =
            std::env::temp_dir().join(format!("pindesk-revit-de-paso-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ruta = dir.join("v2-6-obra - A1.dxf");
        let r = hecho_o_de_paso(&ruta, || Some((b"a".to_vec(), false))).unwrap();
        assert_ne!(r, ruta);
        assert!(!ruta.exists() && r.exists());
        // La proxima vez se hace otra vez y, si vale, se guarda en su sitio.
        let r = hecho_o_de_paso(&ruta, || Some((b"b".to_vec(), true))).unwrap();
        assert_eq!(r, ruta);
        assert_eq!(std::fs::read(&ruta).unwrap(), b"b");
        // Ya hecho: no se vuelve a hacer.
        assert_eq!(
            hecho_o(&ruta, || panic!("no se rehace")),
            Some(ruta.clone())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn un_modelo_de_calculo_tiene_su_menu_y_sus_nombres_traducidos() {
        let c = Catalogo::nuevo(Idioma::Ingles);
        let ind = Indice::de_texto(r#"{"capas":[],"indice":[]}"#).unwrap();
        let l = Leido {
            estructural: true,
            nombre: "edificio.e2k".into(),
            ..leido(Some(Datos::default()), Ok(ind))
        };
        let m = entradas(&c, &l, None);
        assert!(
            matches!(&m[..], [EntradaDeMenu::Sub { texto, .. }] if *texto == c.t("estructural-menu"))
        );
        // Sin vistas que volver a leer: el indice vacio vale.
        let mut v = Vec::new();
        ordenes(&m, &mut v);
        assert!(!v.contains(&RELEER));
        let e = etiquetas(&c);
        assert_eq!(e.nombre("Longitud"), c.t("estructural-longitud"));
        assert!(e.nombre("Carga Dead").contains("Dead"));
        assert_ne!(e.nombre("Carga Dead"), "Carga Dead");
        // Caso negativo: lo que no es de la lista, como viene.
        assert_eq!(e.nombre("Otra cosa"), "Otra cosa");
    }

    /// Los pisos y sus plantas dibujadas, de arriba abajo (Android
    /// `FichaDelModelo`): «Story10» antes que «Story2», no por nombre.
    #[test]
    fn las_plantas_de_un_edificio_van_de_arriba_abajo() {
        let c = Catalogo::nuevo(Idioma::Espanol);
        let ind = Indice::de_texto(r#"{"capas":[],"indice":[{"id":1,"clase":"planta","nombre":"Base","nivel":"Base","cota_nivel":0,"solo_anotado":true},{"id":2,"clase":"planta","nombre":"Story10","nivel":"Story10","cota_nivel":30,"solo_anotado":true},{"id":3,"clase":"planta","nombre":"Story2","nivel":"Story2","cota_nivel":6,"solo_anotado":true}]}"#).unwrap();
        let l = Leido {
            estructural: true,
            niveles: vec![
                ("Base".into(), 0.0),
                ("Story2".into(), 6.0),
                ("Story10".into(), 30.0),
            ],
            ..leido(Some(Datos::default()), Ok(ind))
        };
        let g = grupos(&c, &l);
        let pisos: Vec<u32> = g[0].1.iter().map(|x| x.1).collect();
        assert_eq!(pisos, [NIVEL + 2, NIVEL + 1, NIVEL]);
        assert!(g[0].1[0].0.starts_with("Story10"));
        let plantas: Vec<&str> = g[1].1.iter().map(|x| x.0.as_str()).collect();
        assert_eq!(plantas, ["Story10", "Story2", "Base"]);
        // Cada piso abre su planta ya dibujada.
        assert_eq!(planta_dibujada(&l, 2), Some(1));
    }

    #[test]
    fn las_fichas_son_html_escapado() {
        let c = Catalogo::nuevo(Idioma::Espanol);
        let d = Datos {
            elementos: vec![al_lado::ElementoDatos {
                id: 9,
                familia: Some("Puerta <simple>".into()),
                categoria: Some("Puertas".into()),
                ..Default::default()
            }],
            ..Default::default()
        };
        let h = html_del_elemento(&c, &d, 0).unwrap();
        assert!(h.contains("Puerta &lt;simple&gt;") && h.contains("<td>9</td>"));
        assert!(html_del_elemento(&c, &d, 3).is_none());
        let p = html_del_proyecto(&c, &leido(Some(d.clone()), Err(Fallo::Ilegible)), &d);
        assert!(p.contains(&c.t("revit-sin-proyecto")));
    }
}
