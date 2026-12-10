//! **Ver modelos BIM (IFC y Revit)** (9-oct-2026): el usuario pidio «un visor
//! sencillo como un pin, que se pueda ver facilmente cualquier modelo». Se
//! lee con `pindesk-bim` y se ve en `pindesk_cad::ventana3d`; aqui, como se
//! abre desde PinDesk. Igual que los planos (`plano_cad`): el modelo se lee en
//! otro proceso (`pindesk.exe --bim-convertir <modelo> <cache>`), asi un
//! fichero roto solo tumba a ese proceso, y lo leido queda en
//! `<raiz>/cache/bim/`.
//!
//! Desde el 9-nov-2026 con los lectores propios (`lector-ifc` y
//! `lector-rvt`, ver `pindesk_bim`): tambien las familias de Revit (`.rfa`),
//! y de un Revit se ve su version y su proyecto mientras abre, con un aviso
//! antes de convertir si la version no es de las que se leen
//! (`ficha_revit`). Revit y archivos enormes siguen leyendose aparte: son
//! datos que llegan de fuera.

use std::path::{Path, PathBuf};

use pindesk_store::{Idioma, Ubicacion};

pub const ORDEN: &str = "--bim-convertir";
const EN_CACHE: usize = 16;

/// Quien leyo lo que esta en la cache: con otro lector, el modelo sale
/// distinto (las plantas en pies de antes, las claves de un Revit), y un
/// `.px3d` viejo no debe valer. `lp1`: lector-ifc y lector-rvt; `lp2`
/// (10-nov-2026): las mallas cosidas de lector-ifc, la escena directa de
/// lector-rvt (colores por cara) y las aristas de cada elemento sin repetir;
/// `lp3` (10-nov-2026): los huecos de lector-ifc que atraviesan un muro
/// caja se restan en 2D (otros triangulos, mismo volumen); `lp4`
/// (12-nov-2026, Android 0.208): lector-rvt pone cada elemento en su planta
/// (las vigas no tenian) y da la misma malla en cada lectura; `lp5`
/// (13-nov-2026, Android 0.209-0.216): Revit sin masas conceptuales, sin
/// copias de grupos sin colocar ni caras calcadas, losas sin cunas y la
/// rampa curva, y las orejas de geometria-comun (tambien en IFC); `lp6`
/// (21-nov-2026, el dueño: «los planos del modelo de Revit no aparecen»): un
/// Revit leido con `lp5` antes de que se escribiera lo de al lado (datos,
/// vistas y tablas) se quedaba sin el menu «Revit» y sin volverse a leer
/// (solo se relee si tiene datos y le faltan las vistas): ahora todos se
/// leen de nuevo, con lo de al lado.
const LECTOR: &str = "lp6";

/// Lo mismo para un plano DWG o DXF visto en 3D: `lc1` (nov-2026), con los
/// solidos, superficies, mallas y espesores de `lector_cad::tres_d` (antes
/// solo salia lo que tenia cota); `lc2` (10-nov-2026), el 3D unificado de
/// lector-cad (ACIS 1.x, el SAB de ASM, los pliegues de los MESH).
const LECTOR_DE_PLANOS: &str = "lc2";

/// Lo mismo para un modelo de calculo de estructuras (SAP2000, ETABS…):
/// `le1` (20-nov-2026, Android 0.240), el primer lector-estructural; `le2`
/// (29-nov-2026, Android `00c1e6cf`/`12f2fef1`): la vista rapida de los
/// binarios de CSI, el `.$sf` de SAFE, las tablas de SAFE 2016, los
/// diafragmas del `.e2k` y las tablas de geometria sin cortar en 50 000 filas;
/// `le3` (29-nov-2026, Android `fd27b67e`, su `REVISION_3D` 12): los
/// binarios de ETABS con la seccion de cada barra, el espesor de las areas,
/// los apoyos, las cargas y los ejes, y al lado las plantas y los alzados ya
/// dibujados (`vistas.jsonl`).
const LECTOR_ESTRUCTURAL: &str = "le3";

/// Si `ruta` es un plano (DWG o DXF) abierto en 3D.
fn es_plano(ruta: &Path) -> bool {
    crate::plano_cad::se_abre(&ruta.to_string_lossy())
}

/// El nombre de lo leido en la cache: la clave del fichero y quien lo leyo.
fn nombre_en_cache(clave: &str, ruta: &Path) -> String {
    let lector = if es_plano(ruta) {
        LECTOR_DE_PLANOS
    } else if pindesk_bim::estructural::es_estructural(ruta) {
        LECTOR_ESTRUCTURAL
    } else {
        LECTOR
    };
    format!("{clave}-{lector}.px3d")
}

/// Por el nombre: IFC, Revit y los modelos de calculo de estructuras (los
/// `.tcl` y `.str`, mirando dentro: `pindesk_bim::se_abre_fichero`).
pub fn se_abre(nombre: &str) -> bool {
    pindesk_bim::se_abre(&pindesk_docs::extension(nombre))
}

/// **Un binario de calculo que no se dibuja, dicho con claridad** (Android
/// 0.240; 29-nov-2026, Android `00c1e6cf`/`12f2fef1`, con Robot, CYPECAD y
/// Tekla y la ficha de la lectura): uno antiguo de CSI (sin comprimir), un
/// `.rtd` de Robot, un `.c3e`/`.cyp` de CYPECAD o un `.db1` de Tekla. Los de
/// CSI de 2013 en adelante si se ven (su vista rapida). En vez de «no se pudo
/// abrir», que es —el programa y la version que lo guardo, como es por dentro
/// y lo que se sabe de el: titulo, cuantos nudos, pisos, materiales…— y como
/// exportarlo a algo que se ve. El titulo va en el error del visor y lo demas
/// detras, un renglon por cosa.
fn texto_del_binario(
    c: &pindesk_store::Catalogo,
    ficha: &pindesk_bim::estructural::Ficha,
    nombre: &str,
) -> (String, String) {
    let con = |clave: &str, vars: &[(&str, &str)]| {
        let mut a = fluent_bundle::FluentArgs::new();
        for (k, v) in vars {
            a.set(*k, v.to_string());
        }
        c.t_args(clave, &a)
    };
    let titulo = con(
        "estructural-binario-titulo",
        &[("programa", &ficha.programa)],
    );
    let mut partes = Vec::new();
    if let Some(g) = &ficha.guardado_con {
        partes.push(con("estructural-binario-guardado", &[("version", g)]));
    }
    if let Some(k) = ficha.contenedor.as_deref().and_then(clave_del_contenedor) {
        partes.push(format!("{}: {}", c.t("estructural-f-contenedor"), c.t(k)));
    }
    let nombres = crate::revit_del_modelo::nombres_del_binario(c);
    for (k, v) in &ficha.datos {
        let k = nombres.get(k).cloned().unwrap_or_else(|| k.clone());
        let v = valor_del_binario(v)
            .map(|clave| c.t(clave))
            .unwrap_or_else(|| corto(v));
        partes.push(format!("{k}: {v}"));
    }
    partes.push(if ficha.es_antiguo() {
        c.t("estructural-binario-antiguo")
    } else {
        con(
            "estructural-binario-no-se-ve",
            &[("archivo", nombre), ("programa", &ficha.programa)],
        )
    });
    partes.push(format!(
        "{}: {}",
        c.t("estructural-binario-como"),
        c.t(como_exportar(&ficha.extension))
    ));
    if ficha.es_de_csi() {
        partes.push(c.t("estructural-binario-tambien2"));
    }
    (titulo, format!("\n{}", partes.join("\n")))
}

/// **Como exportarlo**: el texto del catalogo para cada binario.
fn como_exportar(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "edb" | "ebk" => "estructural-exportar-etabs",
        "fdb" | "fbk" => "estructural-exportar-safe",
        "bdb" | "bbk" => "estructural-exportar-csibridge",
        "rtd" => "estructural-exportar-robot",
        "c3e" | "cyp" => "estructural-exportar-cype",
        "db1" => "estructural-exportar-tekla",
        _ => "estructural-exportar-sap2000",
    }
}

/// Como es por dentro (el codigo de la ficha), en el catalogo.
fn clave_del_contenedor(codigo: &str) -> Option<&'static str> {
    Some(match codigo {
        "csi" => "estructural-cont-csi",
        "csi_antiguo" => "estructural-cont-csi-antiguo",
        "ole" => "estructural-cont-ole",
        "zip" => "estructural-cont-zip",
        "gzip" => "estructural-cont-gzip",
        "sqlite" => "estructural-cont-sqlite",
        "access" => "estructural-cont-access",
        "comprimido" => "estructural-cont-comprimido",
        "propio" => "estructural-cont-propio",
        _ => return None,
    })
}

/// Los valores de la ficha que la libreria da en espanol (el tipo de una
/// base de Tekla y las notas de `binario::examinar`), en el catalogo.
fn valor_del_binario(v: &str) -> Option<&'static str> {
    Some(match v {
        "base del modelo" => "estructural-tekla-modelo",
        "registros del modelo" => "estructural-tekla-registros",
        "dibujo" => "estructural-tekla-dibujo",
        "Es una base de datos de Access (como la exportación a Access de CSI), no el modelo" => {
            "estructural-nota-access"
        }
        "Es un comprimido RAR o 7z: descomprímelo en el ordenador" => {
            "estructural-nota-comprimido"
        }
        "No es un modelo de SAFE reconocible (¿una base de datos Firebird?)" => {
            "estructural-nota-firebird"
        }
        "Es una base de entorno u opciones de Tekla, no el modelo" => {
            "estructural-nota-tekla-entorno"
        }
        _ => return None,
    })
}

/// Un valor de la ficha en un renglon: las listas (lo que hay en un ZIP, los
/// nombres de las tablas), separadas por comas y sin pasar de 12.
fn corto(v: &str) -> String {
    let t: Vec<&str> = v
        .split(['\n', '·'])
        .map(str::trim)
        .filter(|x| !x.is_empty())
        .collect();
    if t.len() <= 12 {
        return t.join(", ");
    }
    format!("{}, … (+{})", t[..12].join(", "), t.len() - 12)
}

/// Si PinDesk se lanzo para leer un modelo, lo lee y dice con que codigo
/// salir. `None`: es un arranque normal.
pub fn convertir_si_toca() -> Option<i32> {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.get(1).is_none_or(|a| a != ORDEN) {
        return None;
    }
    let (Some(entrada), Some(salida)) = (args.get(2), args.get(3)) else {
        return Some(2);
    };
    let (entrada, salida) = (PathBuf::from(entrada), PathBuf::from(salida));
    Some(match pindesk_bim::convertir_fichero_con_datos(&entrada) {
        Ok((modelo, al_lado)) => {
            // Lo que un Revit trae ademas de sus formas (datos, vistas y
            // tablas), al lado y antes que el modelo: quien ve el modelo ya
            // tiene sus datos (`revit_del_modelo`).
            if let Err(e) = pindesk_bim::al_lado::guardar(&salida, al_lado.as_ref()) {
                tracing::warn!(?e, "no se pudo guardar lo de al lado del modelo");
            }
            // De a poco en el archivo (a `.tmp` y renombrado): sin el modelo
            // otra vez entero en memoria, que era el pico (Android 41bfed7d).
            if modelo.guardar(&salida).is_ok() {
                0
            } else {
                3
            }
        }
        Err(e) => {
            let _ = std::fs::write(salida.with_extension("error"), e);
            1
        }
    })
}

/// Deja en la cache los `EN_CACHE` modelos mas recientes; de los demas se
/// va tambien lo de al lado (datos, vistas, tablas y lo dibujado de ellas).
fn podar(carpeta: &Path) {
    let Ok(d) = std::fs::read_dir(carpeta) else {
        return;
    };
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = d
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "px3d"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    for (_, p) in v.into_iter().skip(EN_CACHE) {
        let _ = pindesk_bim::al_lado::guardar(&p, None);
        if let Some(n) = p.file_stem() {
            let _ = std::fs::remove_dir_all(carpeta.join("vistas").join(n));
        }
        let _ = std::fs::remove_file(p);
    }
}

/// El modelo leido (de la cache o en el proceso aparte), para quien no es el
/// visor: el asistente preguntandole (`asistente::planos`).
pub(crate) fn modelo(raiz: &Path, ruta: &Path) -> Result<pindesk_cad::modelo3d::Modelo3d, String> {
    let leido = if cfg!(test) {
        pindesk_bim::convertir_fichero(ruta)
    } else {
        cargar(raiz, ruta)
    };
    // Un binario que no se dibuja: su ficha, en espanol (como los demas
    // motivos que lee el asistente), y no el texto de la lectura.
    leido.map_err(|e| match pindesk_bim::estructural::Ficha::de(&e) {
        Some(f) => f.resumen(),
        None => e,
    })
}

fn cargar(raiz: &Path, ruta: &Path) -> Result<pindesk_cad::modelo3d::Modelo3d, String> {
    cargar_con_ruta(raiz, ruta).map(|(m, _)| m)
}

/// Como [`cargar`], y donde quedo en la cache (lo de al lado de un Revit va
/// junto: `revit_del_modelo`). Un Revit leido con sus datos y sin sus vistas
/// (se perdieron) se vuelve a leer.
pub(crate) fn cargar_con_ruta(
    raiz: &Path,
    ruta: &Path,
) -> Result<(pindesk_cad::modelo3d::Modelo3d, PathBuf), String> {
    use pindesk_cad::modelo3d::Modelo3d;
    let carpeta = raiz.join("cache").join("bim");
    std::fs::create_dir_all(&carpeta).map_err(|e| e.to_string())?;
    let clave = crate::plano_cad::clave(ruta).ok_or("no se puede leer el fichero")?;
    let destino = carpeta.join(nombre_en_cache(&clave, ruta));
    if !crate::revit_del_modelo::faltan_las_vistas(ruta, &destino)
        && let Ok(b) = std::fs::read(&destino)
        && let Some(m) = Modelo3d::de_bytes(&b)
    {
        let _ = std::fs::File::options().append(true).open(&destino);
        return Ok((m, destino));
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut orden = std::process::Command::new(exe);
    orden.arg(ORDEN).arg(ruta).arg(&destino);
    {
        use std::os::windows::process::CommandExt;
        orden.creation_flags(0x0800_0000);
    }
    let t = std::time::Instant::now();
    let estado = orden.status().map_err(|e| e.to_string())?;
    tracing::info!(ms = t.elapsed().as_millis() as u64, codigo = ?estado.code(), ruta = %ruta.display(), "modelo BIM leido aparte");
    if !estado.success() {
        let motivo = std::fs::read_to_string(destino.with_extension("error")).unwrap_or_default();
        let _ = std::fs::remove_file(destino.with_extension("error"));
        return Err(if motivo.is_empty() {
            "el modelo no se pudo leer (puede estar dañado)".into()
        } else {
            motivo
        });
    }
    podar(&carpeta);
    let b = std::fs::read(&destino).map_err(|e| e.to_string())?;
    Modelo3d::de_bytes(&b)
        .map(|m| (m, destino))
        .ok_or_else(|| "lo leido no se entiende".to_string())
}

pub(crate) fn textos(idioma: Idioma) -> pindesk_cad::ventana3d::TextosUi3d {
    let t = pindesk_store::Catalogo::nuevo(idioma);
    let tecla = |clave: &str, atajo: &str| crate::plano_cad::con_tecla(&t, clave, atajo);
    pindesk_cad::ventana3d::TextosUi3d {
        abriendo: t.t("cad-modelo-abriendo"),
        vacio: t.t("cad-modelo-vacio"),
        error: t.t("cad-modelo-error"),
        todo: tecla("cad-modelo-todo", "F"),
        tema: tecla("cad-tema", "B"),
        corte: tecla("cad-corte", "C"),
        aislar: tecla("cad-aislar", "I"),
        panel: tecla("cad-capas", "L"),
        niveles: t.t("cad-niveles"),
        categorias: t.t("cad-categorias"),
        sin_nivel: t.t("cad-sin-nivel"),
        mostrar_todo: t.t("cad-mostrar-todo"),
        aristas: tecla("cad-aristas", "E"),
        planta: tecla("cad-planta", "P"),
        encima: tecla("cad-encima", "T"),
        cerrar: tecla("cad-cerrar", "Esc"),
        altura_corte: t.t("cad-altura-corte"),
        esconder_caja: tecla("cad-esconder-caja", "C"),
        quitar_corte: crate::plano_cad::tecla_quitar_corte(&t),
        paseo: crate::plano_cad::textos_paseo(&t),
        riel: textos_riel(&t),
        pista: t.t("cad-modelo-pista"),
    }
}

/// **Los botones de mas del riel del modelo** (21-nov-2026: el paseo, las
/// piezas, medir y «Datos y planos», como en Android), en el idioma de la app.
pub(crate) fn textos_riel(t: &pindesk_store::Catalogo) -> pindesk_cad::ventana3d::TextosRiel3d {
    let tecla = |clave: &str, atajo: &str| crate::plano_cad::con_tecla(t, clave, atajo);
    let mut medida = fluent_bundle::FluentArgs::new();
    medida.set("distancia", "{distancia}");
    medida.set("altura", "{altura}");
    pindesk_cad::ventana3d::TextosRiel3d {
        paseo: t.t("cad-modelo-paseo-boton"),
        paseo_creativo: tecla("cad-modelo-paseo-creativo", "V"),
        paseo_fantasma: t.t("cad-modelo-paseo-fantasma"),
        paseo_salir: tecla("cad-modelo-paseo-salir", "Esc"),
        medir: t.t("cad-modelo-medir"),
        medir_menu: tecla("cad-modelo-medir", "D"),
        medir_pista: t.t("cad-modelo-medir-pista"),
        medida: t.t_args("cad-modelo-medida", &medida),
        datos: t.t("cad-modelo-datos-y-planos"),
    }
}

/// Los textos del visor para `ruta`: los de siempre y, si es un Revit, su
/// ficha mientras abre («Abriendo el modelo… · Revit 2024 · Obra») y, si su
/// version no es de las que se leen, el aviso, que se queda tambien en el
/// error y en el «no hay nada que dibujar» si la conversion no sale.
fn textos_de(idioma: Idioma, ruta: &Path) -> pindesk_cad::ventana3d::TextosUi3d {
    let mut t = textos(idioma);
    if es_plano(ruta) {
        de_plano(&mut t, &pindesk_store::Catalogo::nuevo(idioma));
    }
    if let Some(d) = crate::ficha_revit::de(ruta) {
        let c = pindesk_store::Catalogo::nuevo(idioma);
        con_ficha(&mut t, &d.ficha, &c);
    }
    if pindesk_bim::estructural::es_binario(ruta) {
        let c = pindesk_store::Catalogo::nuevo(idioma);
        let ficha = pindesk_bim::estructural::cabecera(ruta);
        t.error = texto_del_binario(&c, &ficha, &pindesk_docs::nombre(ruta)).0;
    }
    t
}

/// **Lo que se dice si no se pudo leer**: de un binario de calculo que no se
/// dibuja, su ficha (la que da la lectura); de un binario que fallo por otra
/// cosa (demasiado grande, la lectura se cayo), el motivo y la ficha de su
/// cabecera, con como exportarlo; de lo demas, el motivo tal cual.
fn motivo_legible(c: &pindesk_store::Catalogo, ruta: &Path, motivo: String) -> String {
    use pindesk_bim::estructural::{Ficha, cabecera, es_binario};
    let nombre = pindesk_docs::nombre(ruta);
    match Ficha::de(&motivo) {
        Some(f) => texto_del_binario(c, &f, &nombre).1,
        None if es_binario(ruta) => {
            let ficha = texto_del_binario(c, &cabecera(ruta), &nombre).1;
            format!("\n{}{ficha}", motivo.trim())
        }
        None => motivo,
    }
}

/// Un plano en 3D no tiene plantas sino capas: el panel las llama asi
/// (`convertir3d` las pone como los niveles del visor).
fn de_plano(t: &mut pindesk_cad::ventana3d::TextosUi3d, c: &pindesk_store::Catalogo) {
    t.niveles = c.t("cad-modelo-capas");
    t.sin_nivel = c.t("cad-modelo-sin-capa");
    t.panel = crate::plano_cad::con_tecla(c, "cad-modelo-panel-capas", "L");
}

/// Pone la ficha de un Revit en los textos del visor.
fn con_ficha(
    t: &mut pindesk_cad::ventana3d::TextosUi3d,
    f: &pindesk_bim::revit::Ficha,
    c: &pindesk_store::Catalogo,
) {
    // Una sola linea: el aviso del visor no parte renglones. El aviso ya
    // lleva la version delante.
    match crate::ficha_revit::aviso_de_version(f, c) {
        None => {
            let ficha = crate::ficha_revit::detalle(f, c);
            t.abriendo = format!("{} · {ficha}", t.abriendo);
        }
        Some(aviso) => {
            tracing::info!(
                version = f.version,
                "revit: version que no se lee del todo; se avisa antes de convertir"
            );
            t.abriendo = format!("{} · {aviso}", t.abriendo);
            t.vacio = format!("{} · {aviso}", t.vacio);
            t.error = format!("{} · {aviso}", t.error);
        }
    }
}

/// Los textos de los marcadores y los marcos del modelo.
fn textos_marcos(idioma: Idioma) -> pindesk_cad::ventana3d::TextosMarcos3d {
    let mut t = textos_marcos_sin_menu(idioma);
    // El clic derecho en el boton del marco, como en los demas visores.
    t.imprimir_menu =
        crate::marcos_doc::textos_de_imprimir(idioma, crate::marcos_doc::Entero::Modelo);
    t
}

fn textos_marcos_sin_menu(idioma: Idioma) -> pindesk_cad::ventana3d::TextosMarcos3d {
    let t = pindesk_store::Catalogo::nuevo(idioma);
    let tecla = |clave: &str, atajo: &str| crate::plano_cad::con_tecla(&t, clave, atajo);
    pindesk_cad::ventana3d::TextosMarcos3d {
        marcador: tecla("cad-modelo-marcador", "Ctrl+M"),
        marcos: tecla("cad-marcos", "I"),
        imprimir: tecla("cad-imprimir-marcos", "Ctrl+P"),
        borrar_marcos: t.t("cad-borrar-marcos"),
        pista_marcos: t.t("cad-modelo-pista-marcos"),
        pista_anotar: t.t("cad-modelo-pista-anotar"),
        anotar: tecla("cad-modelo-anotar", "A"),
        botones: crate::plano_cad::nombres_de_botones(&t),
        imprimir_menu: pindesk_cad::ventana::TextosImprimir::modelo(),
    }
}

/// **El riel del modelo** (19-oct-2026): los marcadores con todo el estado
/// de la vista, lo anotado sobre cada uno con el motor del lienzo (una capa
/// por marcador) y los marcos numerados que se imprimen en grupo: se
/// fotografia cada uno en su vista y van juntos al dialogo
/// (`marco_imprimir::imprimir_fotos`). De un adjunto del chat, todo en los
/// ficheros `anot-<uid>…` de su mensaje, que viajan
/// (`plano_cad::SitioDeMarcadores`).
fn barra_del_modelo(
    idioma: Idioma,
    raiz: &Path,
    ruta: &Path,
    nombre: &str,
    en_linea: Option<pindesk_cad::ventana::EnLinea>,
) -> pindesk_cad::ventana3d::Barra3d {
    use pindesk_cad::ventana3d::Foto;
    let sitio = crate::plano_cad::SitioDeMarcadores::abrir(raiz, ruta);
    let (s1, s2) = (sitio.clone(), sitio.clone());
    let titulo = nombre.to_string();
    pindesk_cad::ventana3d::Barra3d {
        tipo: crate::plano_cad::tipo_de_archivo(ruta),
        marcadores: Some(sitio.vistas()),
        anotador: Some(Box::new(move |id: &str| {
            Box::new(crate::plano_cad::anotar::motor_de_marcador(&s1, id))
                as Box<dyn pindesk_cad::anotado::Anotador>
        })),
        // Sin borrar los ficheros: la capa con todo borrado (ver `vaciar_capa`).
        quitar_tinta: Some(Box::new(move |id: &str| {
            let r = crate::plano_cad::anotar::rutas_de_marcador(&s2, id);
            if let Err(e) = crate::plano_cad::anotar::vaciar_capa(&r) {
                tracing::warn!(?e, tinta = %r.tinta.display(), "no se pudo vaciar lo anotado del marcador");
            }
        })),
        foto: Some(Box::new(|r: [i32; 4]| {
            let area = pindesk_geom::Rect {
                x: r[0],
                y: r[1],
                ancho: r[2].max(0) as u32,
                alto: r[3].max(0) as u32,
            };
            crate::marco_imprimir::foto_de_pantalla(area).map(|i| (i.ancho, i.alto, i.pixeles))
        })),
        imprimir: Some(Box::new(move |v: isize, fotos: Vec<Foto>| {
            let fotos = fotos
                .into_iter()
                .map(|(ancho, alto, pixeles)| pindesk_codec::imagen::ImagenRgba {
                    ancho,
                    alto,
                    pixeles,
                })
                .collect();
            if let Err(e) = crate::marco_imprimir::imprimir_fotos(v, fotos, &titulo) {
                tracing::warn!(?e, "no se pudieron imprimir los marcos del modelo");
            }
        })),
        textos: {
            let mut t = textos_marcos(idioma);
            if es_plano(ruta) {
                let c = pindesk_store::Catalogo::nuevo(idioma);
                t.botones.capas = c.t("cad-modelo-panel-capas");
            }
            t
        },
        globo: Some(crate::plano_cad::globo_de_la_barra()),
        guardar: crate::plano_cad::guardar_de_paso(idioma, raiz, ruta),
        abrir_con: crate::plano_cad::abrir_con_de_paso(idioma, raiz, ruta),
        en_linea,
    }
}

/// Abre el modelo en su ventana, en su propio hilo.
pub fn lanzar(idioma: Idioma, ubicacion: Ubicacion, ruta: &Path) {
    let ruta = ruta.to_path_buf();
    let raiz = ubicacion.raiz().to_path_buf();
    let lanzado = std::thread::Builder::new()
        .name("modelo-bim".into())
        .spawn(move || {
            // Cuenta como abierto para los grupos de trabajo mientras viva.
            let _grupo = crate::grupos_ventanas::apuntar(crate::grupos_ventanas::Clase::Lector {
                ruta: ruta.clone(),
            });
            let (tx, rx) = std::sync::mpsc::channel();
            let (r2, raiz2) = (ruta.clone(), raiz.clone());
            // Lo que un Revit trae al lado (datos, vistas, laminas, tablas).
            let al_lado = crate::revit_del_modelo::Estado::default();
            let al_lado2 = al_lado.clone();
            let _ = std::thread::Builder::new()
                .name("modelo-bim-leer".into())
                .spawn(move || {
                    // Un binario de calculo tambien se lee (29-nov-2026): los
                    // de CSI de 2013 en adelante dan su vista rapida; los que
                    // no se dibujan, su ficha, en el motivo.
                    let leido = cargar_con_ruta(&raiz2, &r2)
                        .map(|(m, px3d)| {
                            al_lado2.al_cargar(&r2, &px3d, &m);
                            m
                        })
                        .map_err(|e| {
                            motivo_legible(&pindesk_store::Catalogo::nuevo(idioma), &r2, e)
                        });
                    let _ = tx.send(leido);
                });
            let titulo = ruta
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let extras = pindesk_cad::ventana3d::Extras {
                exportar: Some(crate::compartir::exportable::al_exportar_3d(
                    idioma,
                    titulo.clone(),
                    Some(ruta.clone()),
                    None,
                )),
                del_modelo: Some(crate::revit_del_modelo::menu(
                    idioma,
                    ubicacion.clone(),
                    &ruta,
                    &al_lado,
                )),
                ..Default::default()
            };
            // En la barra, el tipo y el nombre, como en los demas pines.
            let nombre = crate::plano_cad::nombre_para_la_barra(&ruta);
            // «En línea / Sin conexión» si el modelo es de un chat de la nube.
            let (en_linea, boton) = crate::en_linea::para_cad(&ruta);
            let barra = barra_del_modelo(idioma, &raiz, &ruta, &nombre, boton);
            // El asistente sabe que modelo esta abierto (`asistente::planos`).
            crate::asistente::planos::abrio(&ruta);
            // `Ctrl` + arrastrar sobre el modelo: sale su fichero (IFC, RVT...).
            crate::arrastrar_original::en_las_ventanas_de_cad(&ruta);
            if let Err(e) = pindesk_cad::ventana3d::ver_con_barra(
                &nombre,
                barra,
                rx,
                textos_de(idioma, &ruta),
                extras,
            ) {
                tracing::warn!(%e, "no se pudo abrir el visor de modelos");
                let _ = pindesk_shell::abrir(&ruta);
            }
            crate::asistente::planos::cerro(&ruta);
            en_linea.al_cerrar(&pindesk_store::Catalogo::nuevo(idioma));
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el visor de modelos");
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_plano_en_3d_tiene_su_cache_y_capas_en_vez_de_niveles() {
        // Lo leido con el 3D de antes (sin solidos) no vale para los planos;
        // lo de los IFC y Revit sigue valiendo.
        assert_eq!(
            nombre_en_cache("abc", Path::new(r"C:\p\Casa.DWG")),
            "abc-lc2.px3d"
        );
        assert_eq!(
            nombre_en_cache("abc", Path::new(r"C:\p\casa.dxf")),
            "abc-lc2.px3d"
        );
        assert_eq!(
            nombre_en_cache("abc", Path::new(r"C:\p\obra.ifc")),
            "abc-lp6.px3d"
        );
        // Un modelo de calculo, con su lector (Android 0.240).
        assert_eq!(
            nombre_en_cache("abc", Path::new(r"C:\p\edificio.E2K")),
            "abc-le3.px3d"
        );
        let c = pindesk_store::Catalogo::nuevo(Idioma::Espanol);
        let t = textos_de(Idioma::Espanol, Path::new(r"C:\no-existe\casa.dwg"));
        assert_eq!(t.niveles, c.t("cad-modelo-capas"));
        assert!(t.panel.starts_with(&c.t("cad-modelo-panel-capas")));
        // Caso negativo: un IFC sigue con sus niveles.
        let t = textos_de(Idioma::Espanol, Path::new(r"C:\no-existe\obra.ifc"));
        assert_eq!(t.niveles, c.t("cad-niveles"));
    }

    #[test]
    fn los_iconos_del_riel_del_modelo_son_los_de_material() {
        // Como la de `plano_cad` con `iconos::TODOS`: los del riel del
        // modelo (el paseo y los datos, 21-nov-2026) no se separan.
        use pindesk_render::icono::material as m;
        for (nombre, i) in pindesk_cad::iconos::DEL_RIEL_3D {
            let t = match *nombre {
                "DIRECTIONS_WALK" => m::DIRECTIONS_WALK.trazos,
                "INFO" => m::INFO.trazos,
                otro => panic!("{otro} no esta en la lista: anadelo aqui"),
            };
            assert_eq!(t.len(), 1, "{nombre}");
            assert_eq!((i.d, i.par_impar), (t[0].d, t[0].par_impar), "{nombre}");
        }
    }

    #[test]
    fn se_abren_los_ifc_y_los_revit() {
        assert!(se_abre("Edificio.IFC") && se_abre("obra.rvt") && se_abre("Silla.RFA"));
        // Caso negativo: lo demas no (un DWG va al visor de planos; las
        // plantillas de Revit tampoco).
        assert!(!se_abre("plano.dwg") && !se_abre("ifc") && !se_abre("plantilla.rte"));
    }

    #[test]
    fn un_binario_que_no_se_dibuja_dice_que_es_y_como_exportarlo() {
        // `ModeloEstructuralEnElVisorTest` y `ModelosEstructuralesMasTest`: los
        // modelos de calculo van al visor por su nombre (tambien los de
        // Robot, CYPECAD y Tekla), y un binario que no se dibuja da su ficha.
        assert!(se_abre("Edificio.e2k") && se_abre("portico.$2k") && se_abre("nave.std"));
        assert!(se_abre("modelo.sdb") && se_abre("MODELO.EDB") && se_abre("losa.$SF"));
        assert!(se_abre("obra.c3e") && se_abre("nave.rtd") && se_abre("acero.db1"));
        let d = std::env::temp_dir().join(format!("pindesk-binario-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("torre.edb");
        std::fs::write(&f, b"no es una cabecera").unwrap();
        let c = pindesk_store::Catalogo::nuevo(Idioma::Espanol);
        // Lo que da la lectura (en el proceso aparte), a la ventana.
        let motivo = pindesk_bim::convertir_fichero(&f).err().unwrap();
        let texto = motivo_legible(&c, &f, motivo);
        let (titulo, _) = texto_del_binario(&c, &pindesk_bim::estructural::cabecera(&f), "x");
        assert!(titulo.contains("ETABS"), "{titulo}");
        assert!(
            texto.contains("torre.edb") && texto.contains(".e2k") && texto.contains(".$et"),
            "{texto}"
        );
        assert!(texto.contains(&c.t("estructural-cont-propio")), "{texto}");
        // Un renglon por cosa, sin el codigo de la ficha.
        assert!(
            texto.lines().count() >= 4 && !texto.contains("PXBIN1"),
            "{texto}"
        );
        assert_eq!(textos_de(Idioma::Espanol, &f).error, titulo);
        // Un CYPECAD: como exportarlo a IFC, sin la copia de texto de CSI.
        let cype = d.join("obra.c3e");
        std::fs::write(&cype, b"PK\x03\x04 lo que sea").unwrap();
        let texto = motivo_legible(
            &c,
            &cype,
            pindesk_bim::convertir_fichero(&cype).err().unwrap(),
        );
        assert!(texto.contains(&c.t("estructural-exportar-cype")), "{texto}");
        assert!(texto.contains(&c.t("estructural-cont-zip")), "{texto}");
        assert!(
            !texto.contains(&c.t("estructural-binario-tambien2")),
            "{texto}"
        );
        // Un binario que fallo por otra cosa: el motivo y su ficha.
        let texto = motivo_legible(&c, &f, "demasiado grande".into());
        assert!(
            texto.starts_with("\ndemasiado grande\n") && texto.contains(".e2k"),
            "{texto}"
        );
        // Caso negativo: un motivo que no es una ficha se dice tal cual.
        let otro = d.join("modelo.e2k");
        assert_eq!(motivo_legible(&c, &otro, "roto".into()), "roto");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn las_notas_y_los_contenedores_de_la_ficha_estan_en_el_catalogo() {
        // Lo que la libreria da en espanol tiene su texto en todos los
        // idiomas: si cambia una nota alli, se nota aqui.
        let c = pindesk_store::Catalogo::nuevo(Idioma::Ingles);
        for v in [
            "base del modelo",
            "Es una base de datos de Access (como la exportación a Access de CSI), no el modelo",
            "Es un comprimido RAR o 7z: descomprímelo en el ordenador",
            "No es un modelo de SAFE reconocible (¿una base de datos Firebird?)",
            "Es una base de entorno u opciones de Tekla, no el modelo",
        ] {
            let k = valor_del_binario(v).unwrap();
            assert_ne!(c.t(k), k, "{k}");
        }
        for k in [
            "csi",
            "csi_antiguo",
            "ole",
            "zip",
            "gzip",
            "sqlite",
            "access",
            "comprimido",
            "propio",
        ] {
            let k = clave_del_contenedor(k).unwrap();
            assert_ne!(c.t(k), k, "{k}");
        }
        assert_eq!(clave_del_contenedor("otro"), None);
        assert_eq!(valor_del_binario("algo"), None);
        assert_eq!(corto("a\nb · c"), "a, b, c");
        let largo: Vec<String> = (0..20).map(|i| i.to_string()).collect();
        assert!(corto(&largo.join("\n")).ends_with("(+8)"));
    }

    #[test]
    fn un_revit_dice_su_ficha_al_abrir_y_avisa_si_su_version_no_se_lee() {
        let c = pindesk_store::Catalogo::nuevo(Idioma::Espanol);
        let base = textos(Idioma::Espanol);
        let mut f = pindesk_bim::revit::Ficha {
            version: 2024,
            proyecto: Some("Obra".into()),
            ..Default::default()
        };
        let mut t = textos(Idioma::Espanol);
        con_ficha(&mut t, &f, &c);
        assert_eq!(t.abriendo, format!("{} · Revit 2024 · Obra", base.abriendo));
        // Sin aviso, el error y el vacio, los de siempre.
        assert_eq!(
            (t.error.as_str(), t.vacio.as_str()),
            (base.error.as_str(), base.vacio.as_str())
        );
        // Una familia de 2013: el aviso, antes de convertir y en el error.
        f.version = 2013;
        f.familia = true;
        let mut t = textos(Idioma::Espanol);
        con_ficha(&mut t, &f, &c);
        let aviso = crate::ficha_revit::aviso_de_version(&f, &c).unwrap();
        assert!(t.abriendo.ends_with(&aviso) && t.abriendo.starts_with(&base.abriendo));
        assert!(t.error.contains(&aviso) && t.vacio.contains(&aviso));
        assert!(!t.abriendo.contains('\n'), "una sola linea");
        // El visor sigue esperando mientras el mensaje sea el de abrir.
        assert_ne!(t.abriendo, t.error);
    }
}
