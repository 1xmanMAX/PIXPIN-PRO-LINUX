//! **Ver planos DWG y DXF** (8-oct-2026): el usuario pidio un visor «ligero,
//! preciso y fluido aunque el plano sea grande y el equipo modesto», que se
//! abra como un pin. El visor esta en `pindesk-cad`; aqui, como se abre desde
//! PinDesk.
//!
//! **El plano se lee en otro proceso** (`pindesk.exe --cad-convertir
//! <plano> <cache>`): la libreria que lee los DWG se defiende de un fichero
//! roto con `catch_unwind`, y el ejecutable va con `panic = "abort"`; asi un
//! plano dañado solo tumba a ese proceso, no a PinDesk. De paso, la memoria
//! que usa la lectura se devuelve entera al terminar, y lo leido queda en
//! `<raiz>/cache/cad/`: abrir otra vez el mismo plano es instantaneo.

use std::path::{Path, PathBuf};

use pindesk_store::{Idioma, Ubicacion};

/// Lo anotado sobre el plano (la capa anot-<uid>).
pub(crate) mod anotar;
/// Exportar el plano: HTML por capas, PDF, PNG y DXF (13-oct-2026).
pub(crate) mod exportar;
/// Imprimir los marcos del plano, con su lamina y su membrete.
mod imprimir;
/// Lo que hay en el plano para el asistente (PXINFO, 12-nov-2026).
pub(crate) mod info;
/// Los textos del plano con su sitio, para buscar en ellos (14-oct-2026).
pub(crate) mod textos;

/// Donde mirar al abrir un plano (`[x, y, ancho]` del dibujo): el
/// asistente llevando a un texto encontrado (`abrir` con `zona`). Como la
/// pagina del lector de PDF, se toma al abrir.
static VISTA_AL_ABRIR: std::sync::Mutex<Vec<(PathBuf, [f64; 3])>> =
    std::sync::Mutex::new(Vec::new());

/// **Que la proxima vez que se abra `plano` mire ahi.**
pub fn abrir_en(plano: &Path, vista: [f64; 3]) {
    let mut v = VISTA_AL_ABRIR.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|(r, _)| r != plano);
    v.push((plano.to_path_buf(), vista));
}

fn tomar_vista_al_abrir(plano: &Path) -> Option<[f64; 3]> {
    let mut v = VISTA_AL_ABRIR.lock().unwrap_or_else(|e| e.into_inner());
    let i = v.iter().position(|(r, _)| r == plano)?;
    Some(v.remove(i).1)
}

/// El plano leido (de la cache o en el proceso aparte), para quien no es
/// el visor: el asistente anotando encima.
pub(crate) fn modelo(raiz: &Path, plano: &Path) -> Result<pindesk_cad::modelo::Modelo, String> {
    cargar(raiz, plano)
}

/// La orden con que PinDesk se llama a si misma para exportar un plano.
pub const ORDEN_EXPORTAR: &str = exportar::ORDEN;

/// La orden con que PinDesk se llama a si misma para leer un plano.
pub const ORDEN: &str = "--cad-convertir";

/// La orden con que PinDesk se llama a si misma para leer una presentacion
/// de un plano (Android 0.237): `pindesk.exe --cad-presentacion <n> <plano>
/// <cache> [letras]`, con la `n` de las del plano leido.
pub const ORDEN_PRESENTACION: &str = "--cad-presentacion";

/// Cuantos planos se guardan ya leidos (los mas recientes).
const EN_CACHE: usize = 24;

pub fn se_abre(nombre: &str) -> bool {
    matches!(pindesk_docs::extension(nombre).as_str(), "dwg" | "dxf")
}

/// Si PinDesk se lanzo para leer un plano, lo lee y dice con que codigo
/// salir. `None`: es un arranque normal.
pub fn convertir_si_toca() -> Option<i32> {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.get(1).is_some_and(|a| a == ORDEN_EXPORTAR) {
        return Some(exportar::en_este_proceso(&args[2..]));
    }
    if args.get(1).is_some_and(|a| a == textos::ORDEN) {
        return Some(textos::en_este_proceso(&args[2..]));
    }
    if args.get(1).is_some_and(|a| a == info::ORDEN) {
        return Some(info::en_este_proceso(&args[2..]));
    }
    if args.get(1).is_some_and(|a| a == ORDEN_PRESENTACION) {
        return Some(presentacion_en_este_proceso(&args[2..]));
    }
    if args.get(1).is_none_or(|a| a != ORDEN) {
        return None;
    }
    let (Some(entrada), Some(salida)) = (args.get(2), args.get(3)) else {
        return Some(2);
    };
    let (entrada, salida) = (PathBuf::from(entrada), PathBuf::from(salida));
    // La carpeta de letras del usuario (el boton «Aa»), si la hay: manda
    // sobre las de Autodesk, Windows y Hershey.
    let letras = args.get(4).map(PathBuf::from);
    Some(
        match pindesk_cad::letras::convertir_con_letras_y_civil(&entrada, letras) {
            Ok((modelo, civil)) => {
                // Lo de Civil 3D y las presentaciones, al lado y antes que el
                // plano (Android 0.236 y 0.237): quien ve el plano ya lo tiene.
                let temporal = salida.with_extension("tmp");
                let escrito = pindesk_cad::civil::escribir(&salida, civil.as_ref())
                    .and_then(|()| escribir_presentaciones(&salida, &modelo.presentaciones))
                    .and_then(|()| std::fs::write(&temporal, modelo.a_bytes()))
                    .and_then(|()| std::fs::rename(&temporal, &salida));
                if escrito.is_ok() { 0 } else { 3 }
            }
            Err(e) => {
                let _ = std::fs::write(salida.with_extension("error"), e);
                1
            }
        },
    )
}

/// **Una presentacion, en este proceso** (el lanzado con
/// [`ORDEN_PRESENTACION`]): la lee y dice con que codigo salir.
fn presentacion_en_este_proceso(args: &[std::ffi::OsString]) -> i32 {
    let (Some(n), Some(entrada), Some(salida)) = (
        args.first()
            .and_then(|n| n.to_str())
            .and_then(|n| n.parse::<usize>().ok()),
        args.get(1),
        args.get(2),
    ) else {
        return 2;
    };
    let (entrada, salida) = (PathBuf::from(entrada), PathBuf::from(salida));
    let letras = args.get(3).map(PathBuf::from);
    match pindesk_cad::letras::convertir_presentacion_con_letras(&entrada, letras, n) {
        Ok(modelo) => {
            let temporal = salida.with_extension("tmp");
            let escrito = std::fs::write(&temporal, modelo.a_bytes())
                .and_then(|()| std::fs::rename(&temporal, &salida));
            if escrito.is_ok() { 0 } else { 3 }
        }
        Err(e) => {
            let _ = std::fs::write(salida.with_extension("error"), e);
            1
        }
    }
}

/// Lo que se deja al lado de un plano leido con sus presentaciones:
/// `<plano>.pxcad.presentaciones`, una por renglon (como Android).
fn ruta_de_las_presentaciones(pxcad: &Path) -> PathBuf {
    let mut n = pxcad.as_os_str().to_os_string();
    n.push(AL_LADO_PRESENTACIONES);
    PathBuf::from(n)
}

const AL_LADO_PRESENTACIONES: &str = ".presentaciones";

/// Las deja al lado (o quita las de antes si no hay ninguna).
fn escribir_presentaciones(pxcad: &Path, nombres: &[String]) -> std::io::Result<()> {
    let al_lado = ruta_de_las_presentaciones(pxcad);
    if nombres.is_empty() {
        return match std::fs::remove_file(&al_lado) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    let tmp = al_lado.with_extension("tmp-presentaciones");
    std::fs::write(&tmp, pindesk_cad::presentaciones::en_texto(nombres))?;
    std::fs::rename(&tmp, &al_lado)
}

/// Las de al lado de un plano leido (ninguna si no hay).
fn presentaciones_de(pxcad: &Path) -> Vec<String> {
    std::fs::read_to_string(ruta_de_las_presentaciones(pxcad))
        .map(|t| pindesk_cad::presentaciones::de_texto(&t))
        .unwrap_or_default()
}

/// El nombre del plano en la cache: su ruta, su tamano y su fecha.
pub fn clave(ruta: &Path) -> Option<String> {
    let m = std::fs::metadata(ruta).ok()?;
    let fecha = m
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_millis();
    let texto = format!("{}|{}|{}", ruta.display(), m.len(), fecha);
    // FNV-1a de 64 bits: basta para no confundir dos planos.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in texto.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    Some(format!("{h:016x}"))
}

/// **La carpeta local de los marcadores de un plano o un modelo** que no es
/// de ningun chat (19-oct-2026): `<raiz>/marcadores/<huella de su ruta>/`,
/// con `vistas.json`, `marcos.json` y, en un modelo, la capa de lo anotado
/// sobre cada marcador (`<id>.excalidraw` y `<id>.hoja`). Por la ruta y no
/// por la fecha: lo marcado sigue alli aunque el fichero se guarde de
/// nuevo. Fuera de la cache, que se poda. Solo en este PC: la ruta es de
/// este aparato (hasta el 19-oct aqui iban tambien los de los adjuntos del
/// chat; ver [`SitioDeMarcadores::abrir`]).
pub fn carpeta_de_marcadores(raiz: &Path, ruta: &Path) -> PathBuf {
    let texto = ruta.to_string_lossy().to_lowercase().replace('/', "\\");
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in texto.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    raiz.join("marcadores").join(format!("{h:016x}"))
}

/// **«Guardar» en un chat** un plano o un modelo abierto de paso (de fuera
/// de los chats; `guardar_de_paso`): su capa de la cache y sus marcadores
/// pasan a los `anot-<uid>…` del mensaje nuevo. `None` si ya es de un chat.
pub(crate) fn guardar_de_paso(
    idioma: Idioma,
    raiz: &Path,
    ruta: &Path,
) -> Option<Box<dyn Fn(isize)>> {
    if !crate::guardar_de_paso::es_de_paso(raiz, ruta) {
        return None;
    }
    let (raiz, ruta) = (raiz.to_path_buf(), ruta.to_path_buf());
    Some(Box::new(move |v: isize| {
        let capa = anotar::rutas_de_la_capa(&raiz, &ruta);
        crate::guardar_de_paso::preguntar_y_guardar(
            windows::Win32::Foundation::HWND(v as *mut _),
            &raiz,
            &ruta,
            crate::guardar_de_paso::Visor::Plano,
            &[capa.tinta, capa.hoja],
            &pindesk_store::Catalogo::nuevo(idioma),
        );
    }))
}

/// **«Abrir con otra aplicación»** un plano o un modelo abierto de paso (de
/// fuera de los chats): el cuadro «Abrir con» de Windows, como la pastilla
/// de los lectores (`barra_de_paso`). `None` si ya es de un chat.
pub(crate) fn abrir_con_de_paso(
    idioma: Idioma,
    raiz: &Path,
    ruta: &Path,
) -> Option<Box<dyn Fn(isize)>> {
    if !crate::guardar_de_paso::es_de_paso(raiz, ruta) {
        return None;
    }
    let ruta = ruta.to_path_buf();
    Some(Box::new(move |v: isize| {
        crate::abrir_con::abrir_con_o_avisar(
            windows::Win32::Foundation::HWND(v as *mut _),
            &ruta,
            &pindesk_store::Catalogo::nuevo(idioma),
        );
    }))
}

/// La marca de que lo de una carpeta local ya paso a los ficheros del
/// mensaje (se pasa una vez; lo de antes se queda, como `copiarSiFalta`).
const YA_PASADO: &str = "pasado-al-chat.txt";

/// **Donde viven los marcadores de un plano o un modelo** (19-oct-2026).
///
/// - De un adjunto del chat, **en los ficheros de su mensaje, que viajan**
///   (`pins/draw/` portatil, sin subcarpetas: `pindesk_sincro::anotado`):
///   `anot-<uid>.vistas.json` (los marcadores, del plano y del modelo),
///   `anot-<uid>.marcos.json` (los marcos para imprimir del modelo) y, por
///   cada marcador del modelo con algo anotado, `anot-<uid>-m<id>.excalidraw.gz`
///   y `anot-<uid>-m<id>.hoja` (`<id>` es el `id` del marcador tal cual,
///   asi que en el PC sale `-mm…`).
/// - Si no, en la carpeta local ([`carpeta_de_marcadores`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SitioDeMarcadores {
    Adjunto(pindesk_proyecto::anotado::Base),
    Local(PathBuf),
}

/// El id de un marcador sin nada que salga de su carpeta (lo pone el visor:
/// `m` y cifras).
fn id_limpio(id: &str) -> String {
    id.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}

impl SitioDeMarcadores {
    /// El sitio de `ruta`, sin tocar nada.
    pub fn de(raiz: &Path, ruta: &Path) -> SitioDeMarcadores {
        use pindesk_proyecto::anotado as an;
        if let Some(r) = an::raiz_de(ruta)
            && let Some(b) = an::base_del_documento(&r, ruta)
        {
            return SitioDeMarcadores::Adjunto(b);
        }
        SitioDeMarcadores::Local(carpeta_de_marcadores(raiz, ruta))
    }

    /// **El sitio de `ruta` al abrirlo**: si es un adjunto y en la carpeta
    /// local quedaba algo de antes (lo del 19-oct, por la ruta), pasa a los
    /// ficheros del mensaje una vez, sumado a lo que ya hubiera (lo que
    /// trajo el movil se queda).
    pub fn abrir(raiz: &Path, ruta: &Path) -> SitioDeMarcadores {
        let s = SitioDeMarcadores::de(raiz, ruta);
        if matches!(s, SitioDeMarcadores::Adjunto(_)) {
            s.pasar_de(&carpeta_de_marcadores(raiz, ruta));
        }
        s
    }

    /// Pasa lo de la carpeta local `vieja` a este sitio, una vez. Dice si paso algo.
    pub fn pasar_de(&self, vieja: &Path) -> bool {
        let fichero = vieja.join("vistas.json");
        let marca = vieja.join(YA_PASADO);
        if self == &SitioDeMarcadores::Local(vieja.to_path_buf())
            || marca.exists()
            || !(fichero.is_file() || vieja.join("marcos.json").is_file())
        {
            return false;
        }
        let antes = pindesk_cad::marcadores::leer(&fichero);
        let mut aqui = pindesk_cad::marcadores::Guardados::de(Some(&self.vistas()));
        let sumado = aqui.sumar(&antes);
        if sumado {
            aqui.guardar();
        }
        // Lo anotado sobre cada marcador del modelo, a su fichero del mensaje.
        for m in &antes.modelo {
            let viejas =
                anotar::rutas_de_marcador(&SitioDeMarcadores::Local(vieja.to_path_buf()), &m.id);
            let nuevas = anotar::rutas_de_marcador(self, &m.id);
            pindesk_proyecto::anotado::copiar_si_falta(&viejas.tinta, &nuevas.tinta);
            pindesk_proyecto::anotado::copiar_si_falta(&viejas.hoja, &nuevas.hoja);
        }
        let destino = self.vistas();
        if let Err(e) = std::fs::write(&marca, destino.to_string_lossy().as_bytes()) {
            tracing::warn!(?e, carpeta = %vieja.display(), "marcadores: no se pudo marcar lo pasado");
        }
        tracing::info!(sumado, a = %destino.display(), "marcadores de antes pasados al mensaje");
        true
    }

    /// **El sitio de lo de una presentacion** (Android 0.237): aparte de lo
    /// del modelo, con `-pres-` y la huella de su nombre
    /// ([`pindesk_cad::presentaciones::huella`]): `anot-<uid>-pres-<huella>…`
    /// en los ficheros del mensaje, o `pres-<huella>/` en la carpeta local.
    pub fn de_presentacion(&self, nombre: &str) -> SitioDeMarcadores {
        let h = pindesk_cad::presentaciones::huella(nombre);
        match self {
            SitioDeMarcadores::Adjunto(b) => {
                SitioDeMarcadores::Adjunto(base_de_presentacion(b, nombre))
            }
            SitioDeMarcadores::Local(c) => SitioDeMarcadores::Local(c.join(format!("pres-{h}"))),
        }
    }

    /// El fichero de los marcadores (el de los marcos va a su lado:
    /// `pindesk_cad::marcadores::marcos_junto_a`).
    pub fn vistas(&self) -> PathBuf {
        match self {
            SitioDeMarcadores::Adjunto(b) => b.fichero(pindesk_sincro::anotado::VISTAS),
            SitioDeMarcadores::Local(c) => c.join("vistas.json"),
        }
    }

    /// El fichero de los marcos para imprimir del modelo (la ventana lo saca
    /// sola del de los marcadores; aqui, para las pruebas).
    #[cfg(test)]
    pub fn marcos(&self) -> PathBuf {
        pindesk_cad::marcadores::marcos_junto_a(&self.vistas())
    }
}

/// La base de lo de la presentacion `nombre` del adjunto de base `b`
/// (`anot-<uid>`): `anot-<uid>-pres-<huella>`, como Android
/// (`PresentacionesDelPlano.idDeLaCapa`).
pub(crate) fn base_de_presentacion(
    b: &pindesk_proyecto::anotado::Base,
    nombre: &str,
) -> pindesk_proyecto::anotado::Base {
    pindesk_proyecto::anotado::Base {
        base: format!(
            "{}-pres-{}",
            b.base,
            pindesk_cad::presentaciones::huella(nombre)
        ),
        ..b.clone()
    }
}

/// La base de los ficheros de lo anotado sobre el marcador `id` del
/// adjunto de base `b` (`anot-<uid>`): `anot-<uid>-m<id>`.
fn base_de_marcador(
    b: &pindesk_proyecto::anotado::Base,
    id: &str,
) -> pindesk_proyecto::anotado::Base {
    pindesk_proyecto::anotado::Base {
        base: format!("{}-m{}", b.base, id_limpio(id)),
        ..b.clone()
    }
}

/// Cambia cuando cambia lo que se guarda del plano leido: la `l1` trae las
/// letras que faltan (lo leido antes no las tenia y se vuelve a leer); la
/// `l2` (nov-2026), si el plano tiene 3D (`3d: …` en `sin_dibujar`, para
/// ofrecer el visor 3D); la `l3` (10-nov-2026, lector-cad unificado y lo de
/// Android 94d8548), las curvas redondas por su radio, las rayas seguidas
/// unidas, las polilineas anchas en inglete, los solidos en alambre y los
/// testigos de lo pequeno: lo leido antes se ve peor y se vuelve a leer;
/// la `l4` (10-nov-2026, Android ee72f73c), la rejilla de lo que se ve con
/// celdas cuadradas y las letras en clases mas finas (el formato es el
/// mismo, pero lo leido antes se pinta mas lento); la `l5` (18-nov-2026,
/// Android 0.236), los puntos COGO de Civil 3D con su cruz y su numero y, al
/// lado, `<plano>.pxcad.civil.json` (`pindesk_cad::civil`); la `l6`
/// (19-nov-2026, Android 0.237), al lado `<plano>.pxcad.presentaciones` con
/// las presentaciones del plano y la lectura nueva de las ventanas graficas
/// (su recorte y sus capas inutilizadas). Cada presentacion se lee aparte, al
/// elegirla, en `<plano>.pres<n>.pxcad` ([`nombre_de_presentacion_en_cache`]);
/// la `l7` (20-nov-2026, Android 0.239), la lamina de una presentacion en sus
/// limites cuando miden lo que el papel (antes caia corrida y su borde
/// cruzaba el cajetin) y los `\U+XXXX` de las cadenas de un DWG 2007+
/// cambiados por su caracter (`m\U+00b2` de Civil 3D).
/// Tambien va en el plano por capas (`exportar.rs`).
const REVISION_DE_LETRAS: &str = "l7";

/// El nombre del plano leido en la cache: su clave, la revision y, si el
/// usuario puso letras, su huella (`huellaDeLetras` de Android): con una
/// letra nueva el plano se vuelve a leer con ella.
fn nombre_en_cache(clave: &str, huella: &str) -> String {
    if huella.is_empty() {
        format!("{clave}-{REVISION_DE_LETRAS}.pxcad")
    } else {
        format!("{clave}-{REVISION_DE_LETRAS}-{huella}.pxcad")
    }
}

/// **Una presentacion leida en la cache**: la del plano leido
/// ([`nombre_en_cache`]) con `.pres<n>` (como Android).
fn nombre_de_presentacion_en_cache(clave: &str, huella: &str, n: usize) -> String {
    let m = nombre_en_cache(clave, huella);
    format!("{}.pres{n}.pxcad", m.trim_end_matches(".pxcad"))
}

/// Lo que va al lado de un plano leido y se va con el: lo de Civil 3D y sus
/// presentaciones.
const AL_LADO: [&str; 2] = [".civil.json", AL_LADO_PRESENTACIONES];

/// Deja solo los `EN_CACHE` planos mas recientes. Lo de al lado de cada uno
/// ([`AL_LADO`]) no cuenta: se va con su plano.
fn podar(carpeta: &Path) {
    let Ok(d) = std::fs::read_dir(carpeta) else {
        return;
    };
    let de_al_lado = |p: &Path| {
        let t = p.to_string_lossy();
        AL_LADO.iter().find(|a| t.ends_with(*a)).copied()
    };
    let (al_lado, mut v): (Vec<_>, Vec<_>) = d
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .partition(|(_, p)| de_al_lado(p).is_some());
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    for (_, p) in v.into_iter().skip(EN_CACHE * 2) {
        let _ = std::fs::remove_file(&p);
    }
    for (_, c) in al_lado {
        let Some(fin) = de_al_lado(&c) else { continue };
        let plano = c.to_string_lossy().trim_end_matches(fin).to_string();
        if !Path::new(&plano).exists() {
            let _ = std::fs::remove_file(c);
        }
    }
}

/// Lee el plano: de la cache, o en el proceso aparte.
fn cargar(raiz: &Path, ruta: &Path) -> Result<pindesk_cad::modelo::Modelo, String> {
    let carpeta = raiz.join("cache").join("cad");
    std::fs::create_dir_all(&carpeta).map_err(|e| e.to_string())?;
    let clave = clave(ruta).ok_or("no se puede leer el fichero")?;
    let letras = pindesk_cad::letras::carpeta_en(raiz);
    let destino = carpeta.join(nombre_en_cache(
        &clave,
        &pindesk_cad::letras::huella(&letras),
    ));
    if let Ok(b) = std::fs::read(&destino)
        && let Some(mut m) = pindesk_cad::modelo::Modelo::de_bytes(&b)
    {
        // Tocarlo: es de los recientes.
        let _ = std::fs::File::options().append(true).open(&destino);
        m.civil = civil_de(&destino);
        m.presentaciones = presentaciones_de(&destino);
        return Ok(m);
    }
    // En las pruebas el ejecutable es el de las pruebas, que no sabe la
    // orden: se lee aqui mismo.
    if cfg!(test) {
        return pindesk_cad::letras::convertir_con_letras_y_civil(ruta, Some(letras)).map(
            |(mut m, civil)| {
                m.civil = civil;
                m
            },
        );
    }
    let mut m = leer_en_otro_proceso(&carpeta, ruta, &destino, |o| {
        o.arg(ORDEN).arg(ruta).arg(&destino).arg(&letras);
    })?;
    m.civil = civil_de(&destino);
    m.presentaciones = presentaciones_de(&destino);
    Ok(m)
}

/// **Lee en el proceso aparte** (la orden la pone `orden`) y trae lo leido
/// en `destino`; despues poda la cache.
fn leer_en_otro_proceso(
    carpeta: &Path,
    ruta: &Path,
    destino: &Path,
    orden: impl FnOnce(&mut std::process::Command),
) -> Result<pindesk_cad::modelo::Modelo, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut o = std::process::Command::new(exe);
    orden(&mut o);
    {
        use std::os::windows::process::CommandExt;
        // Sin ventana de consola.
        o.creation_flags(0x0800_0000);
    }
    let t = std::time::Instant::now();
    let estado = o.status().map_err(|e| e.to_string())?;
    tracing::info!(ms = t.elapsed().as_millis() as u64, codigo = ?estado.code(), ruta = %ruta.display(), "plano leido aparte");
    if !estado.success() {
        let motivo = std::fs::read_to_string(destino.with_extension("error")).unwrap_or_default();
        let _ = std::fs::remove_file(destino.with_extension("error"));
        return Err(if motivo.is_empty() {
            "el plano no se pudo leer (puede estar dañado)".into()
        } else {
            motivo
        });
    }
    podar(carpeta);
    let b = std::fs::read(destino).map_err(|e| e.to_string())?;
    pindesk_cad::modelo::Modelo::de_bytes(&b).ok_or_else(|| "lo leido no se entiende".to_string())
}

/// **Las presentaciones del plano** (las de su lectura en la cache; ninguna
/// si aun no se leyo).
pub(crate) fn presentaciones_del_plano(raiz: &Path, ruta: &Path) -> Vec<String> {
    let Some(clave) = clave(ruta) else {
        return Vec::new();
    };
    let letras = pindesk_cad::letras::carpeta_en(raiz);
    let leido = raiz.join("cache").join("cad").join(nombre_en_cache(
        &clave,
        &pindesk_cad::letras::huella(&letras),
    ));
    presentaciones_de(&leido)
}

/// **Una presentacion del plano** (Android 0.237): de la cache, o leida en
/// el proceso aparte como el plano, en las coordenadas del papel y con las
/// presentaciones del plano en `presentaciones`. Si la lista cambio (el plano
/// se cambio en el PC donde se dibujo), por su nombre; si ya no esta,
/// `no_esta`.
fn cargar_presentacion(
    raiz: &Path,
    ruta: &Path,
    p: &Presentacion,
    no_esta: &str,
) -> Result<pindesk_cad::modelo::Modelo, String> {
    let carpeta = raiz.join("cache").join("cad");
    std::fs::create_dir_all(&carpeta).map_err(|e| e.to_string())?;
    let clave = clave(ruta).ok_or("no se puede leer el fichero")?;
    let letras = pindesk_cad::letras::carpeta_en(raiz);
    let huella = pindesk_cad::letras::huella(&letras);
    // La lista sale con el plano leido: si aun no esta, se lee.
    let leido = carpeta.join(nombre_en_cache(&clave, &huella));
    let lista = if leido.is_file() {
        presentaciones_de(&leido)
    } else {
        cargar(raiz, ruta)?.presentaciones
    };
    let n = pindesk_cad::presentaciones::buscar(&lista, p.n, &p.nombre)
        .ok_or_else(|| no_esta.to_string())?;
    let destino = carpeta.join(nombre_de_presentacion_en_cache(&clave, &huella, n));
    if let Ok(b) = std::fs::read(&destino)
        && let Some(mut m) = pindesk_cad::modelo::Modelo::de_bytes(&b)
    {
        let _ = std::fs::File::options().append(true).open(&destino);
        m.presentaciones = lista;
        return Ok(m);
    }
    if cfg!(test) {
        return pindesk_cad::letras::convertir_presentacion_con_letras(ruta, Some(letras), n);
    }
    let mut m = leer_en_otro_proceso(&carpeta, ruta, &destino, |o| {
        o.arg(ORDEN_PRESENTACION)
            .arg(n.to_string())
            .arg(ruta)
            .arg(&destino)
            .arg(&letras);
    })?;
    m.presentaciones = lista;
    Ok(m)
}

/// Lo de Civil 3D al lado del plano leido, si hay algo.
fn civil_de(pxcad: &Path) -> Option<pindesk_cad::civil::LoCivil> {
    Some(pindesk_cad::civil::leer(pxcad)).filter(|c| !c.vacio())
}

fn textos(idioma: Idioma) -> pindesk_cad::ventana::TextosUi {
    let mut t = textos_sin_menu(idioma);
    // El clic derecho en el boton del marco, como en los demas visores.
    t.imprimir_menu =
        crate::marcos_doc::textos_de_imprimir(idioma, crate::marcos_doc::Entero::Plano);
    t
}

fn textos_sin_menu(idioma: Idioma) -> pindesk_cad::ventana::TextosUi {
    let t = pindesk_store::Catalogo::nuevo(idioma);
    let tecla = |clave: &str, atajo: &str| con_tecla(&t, clave, atajo);
    let supr = t.t("v2menus-tecla-supr");
    // `pindesk-cad` pone el numero donde va «{n}».
    let mut n = fluent_bundle::FluentArgs::new();
    n.set("n", "{n}");
    pindesk_cad::ventana::TextosUi {
        abriendo: t.t("cad-plano-abriendo"),
        vacio: t.t("cad-plano-vacio"),
        error: t.t("cad-plano-error"),
        pista_acotar: t.t("cad-plano-pista-acotar"),
        todo: tecla("cad-plano-todo", "F"),
        tema: tecla("cad-tema", "B"),
        acotar: tecla("cad-acotar", "D"),
        borrar_cotas: tecla("cad-borrar-cotas", &supr),
        encima: tecla("cad-encima", "T"),
        cerrar: tecla("cad-cerrar", "Esc"),
        tres: tecla("cad-tres", "3"),
        marcos: tecla("cad-marcos", "I"),
        imprimir: tecla("cad-imprimir", "Ctrl+P"),
        exportar: tecla("cad-exportar", "Ctrl+E"),
        borrar_marcos: t.t("cad-borrar-marcos"),
        pista_marcos: t.t("cad-plano-pista-marcos"),
        marcador: tecla("cad-plano-marcador", "Ctrl+M"),
        botones: nombres_de_botones(&t),
        anotar: tecla("cad-anotar", "A"),
        sin_dibujo_civil: t.t_args("cad-sin-dibujo-civil", &n),
        letras: tecla("cad-letras", "L"),
        letras_faltan: t.t("cad-letras-faltan"),
        letras_no_falta: t.t("cad-letras-no-falta"),
        letras_donde: t.t("cad-letras-donde"),
        letras_anadir: t.t("cad-letras-anadir"),
        letras_quitar: t.t_args("cad-letras-quitar", &n),
        faltan_letras: t.t_args("cad-faltan-letras", &n),
        releyendo: t.t("cad-releyendo"),
        tiene_3d: t.t("cad-plano-tiene-3d"),
        solo_3d: t.t("cad-plano-solo-3d"),
        hay_algo_lejos: t.t("cad-plano-hay-algo-lejos"),
        viendo_lo_lejano: t.t("cad-plano-viendo-lo-lejano"),
        imprimir_menu: pindesk_cad::ventana::TextosImprimir::plano(),
        lista_marcos: pindesk_cad::ventana::TextosListaMarcos {
            fila: t.t_args("marcos-lista-fila", &n),
            quitado: t.t("marcos-lista-quitado"),
            deshacer: t.t("marcos-lista-deshacer"),
            ver: t.t("lista-mostrar-marcos"),
            ocultar: t.t("lista-ocultar-marcos"),
        },
    }
}

/// Un rotulo de menu con su tecla a la derecha (`\t`, como en Win32).
pub(crate) fn con_tecla(t: &pindesk_store::Catalogo, clave: &str, atajo: &str) -> String {
    format!("{}\t{atajo}", t.t(clave))
}

/// «Quitar corte» del visor 3D, con su tecla (Mayus+C, en el idioma).
pub(crate) fn tecla_quitar_corte(t: &pindesk_store::Catalogo) -> String {
    let atajo = format!("{}+C", t.t("cad-tecla-mayus"));
    con_tecla(t, "cad-quitar-corte", &atajo)
}

/// **Los textos del modo paseo** del visor 3D (Android v0.203). La altura
/// de los ojos la pone el visor donde va `{ojos}`.
pub(crate) fn textos_paseo(t: &pindesk_store::Catalogo) -> pindesk_cad::ventana3d::TextosPaseo {
    let mut ojos = fluent_bundle::FluentArgs::new();
    ojos.set("ojos", "{ojos}");
    pindesk_cad::ventana3d::TextosPaseo {
        menu: con_tecla(t, "cad-paseo", "V"),
        preparando: t.t("cad-paseo-preparando"),
        sin_choques: t.t("cad-paseo-sin-choques"),
        fantasma: t.t_args("cad-paseo-fantasma", &ojos),
        creativo: t.t_args("cad-paseo-creativo", &ojos),
        teclas_fantasma: t.t("cad-paseo-teclas-fantasma"),
        teclas_creativo: t.t("cad-paseo-teclas-creativo"),
        rumbos: t.t("cad-paseo-rumbos"),
        brujula: {
            let mut r = fluent_bundle::FluentArgs::new();
            r.set("rumbo", "{rumbo}");
            t.t_args("cad-paseo-brujula", &r)
        },
        corriendo: t.t("cad-paseo-corriendo"),
        agachado: t.t("cad-paseo-agachado"),
        ajustes: t.t("cad-paseo-ajustes"),
        sensibilidad: t.t("cad-paseo-sensibilidad"),
        campo: t.t("cad-paseo-campo"),
        balanceo: t.t("cad-paseo-balanceo"),
        curvo: con_tecla(t, "cad-paseo-curvo", "O"),
    }
}

/// Los nombres de los botones de la barra de los planos y los modelos.
pub(crate) fn nombres_de_botones(
    t: &pindesk_store::Catalogo,
) -> pindesk_cad::ventana::NombresDeBotones {
    pindesk_cad::ventana::NombresDeBotones {
        mover: t.t("cad-boton-mover"),
        marcador: t.t("cad-boton-marcador"),
        anotar: t.t("cad-boton-anotar"),
        marcos: t.t("cad-marcos"),
        acotar: t.t("cad-acotar"),
        tres: t.t("cad-tres"),
        letras: t.t("cad-boton-letras"),
        corte: t.t("cad-corte"),
        capas: t.t("cad-capas"),
        tema: t.t("cad-tema"),
        pantalla: t.t("cad-boton-pantalla"),
        fijar: t.t("cad-encima"),
        cerrar: t.t("cad-cerrar"),
        guardar: t.t("cad-boton-guardar"),
        abrir_con: t.t("paso-abrir-con-otra"),
        nube: format!("{} / {}", t.t("nube-en-linea"), t.t("nube-sin-conexion")),
        // Lo de la barra a la vista como en Android y el ⋮ (21-nov-2026).
        mas: t.t("cad-boton-mas"),
        exportar: t.t("cad-boton-exportar"),
        preguntar: t.t("cad-plano-preguntar-asistente"),
        aristas: t.t("cad-aristas"),
        planta: t.t("cad-planta"),
        satelite: t.t("satelite-boton"),
    }
}

/// **El globo de los botones de la barra** de los planos y los modelos
/// (19-oct-2026): su barra es una ventana aparte, asi que el nombre y la
/// tecla salen debajo en la ventanita de `globo_pista`, la de las barras de
/// los demas pines. Texto vacio: esconderlo.
pub fn globo_de_la_barra() -> pindesk_cad::ventana::Globo {
    Box::new(|texto: &str, r: [i32; 4], e: f64| {
        if texto.is_empty() {
            crate::globo_pista::ocultar();
        } else {
            let boton = pindesk_geom::Rect {
                x: r[0],
                y: r[1],
                ancho: r[2].max(1) as u32,
                alto: r[3].max(1) as u32,
            };
            crate::globo_pista::mostrar(texto, boton, e as f32);
        }
    })
}

/// Lee lo que se ve del plano (el modelo o una presentacion) en otro hilo;
/// llega por el canal. `no_esta`: lo que se dice si la presentacion ya no
/// esta en el plano.
fn leer_aparte_la(
    raiz: &Path,
    ruta: &Path,
    vista: Option<&Presentacion>,
    no_esta: &str,
) -> std::sync::mpsc::Receiver<Result<pindesk_cad::modelo::Modelo, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let (r2, raiz2) = (ruta.to_path_buf(), raiz.to_path_buf());
    let (vista, no_esta) = (vista.cloned(), no_esta.to_string());
    let _ = std::thread::Builder::new()
        .name("plano-cad-leer".into())
        .spawn(move || {
            let _ = tx.send(match &vista {
                Some(p) => cargar_presentacion(&raiz2, &r2, p, &no_esta),
                None => cargar(&raiz2, &r2),
            });
        });
    rx
}

/// **El recuadro del tipo** para la barra de los visores de planos y
/// modelos: el mismo rotulo y el color del logo de su tipo que en el chat
/// (ambar AutoCAD los DWG y DXF, azul Revit los RVT...).
pub fn tipo_de_archivo(ruta: &Path) -> Option<pindesk_cad::ventana::TipoDeArchivo> {
    let ext = ruta.extension()?.to_string_lossy().into_owned();
    let nombre = format!("x.{ext}");
    let rotulo = pindesk_ui::color_de_extension::rotulo(&nombre);
    if rotulo.is_empty() {
        return None;
    }
    let logo = pindesk_ui::logo_de_tipo::de(&nombre);
    let (r, g, b) = pindesk_ui::logo_de_tipo::rgb(&logo);
    let a_byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(pindesk_cad::ventana::TipoDeArchivo {
        rotulo,
        fondo: [a_byte(r), a_byte(g), a_byte(b)],
        tinta_oscura: logo.texto_oscuro,
    })
}

/// El nombre para la barra y el titulo: sin la extension ni el numero con
/// que Android guarda los adjuntos, como en los demas pines.
pub fn nombre_para_la_barra(ruta: &Path) -> String {
    crate::lector_pin::nombre_limpio(
        &ruta
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default(),
    )
}

/// Abre el plano en su ventana, en su propio hilo.
pub fn lanzar(idioma: Idioma, ubicacion: Ubicacion, ruta: &Path) {
    lanzar_con_vecinas(idioma, ubicacion, ruta, None);
}

/// **Las otras vistas del modelo de donde sale un plano** (21-nov-2026, el
/// dueño: «los planos del modelo de Revit no aparecen… sus láminas no se
/// ven dentro de los planos»): el plano de una vista o lamina de un Revit
/// (`revit_del_modelo`) se abre con las demas a mano, arriba del clic
/// derecho y con Ctrl+RePag y Ctrl+AvPag (`pindesk_cad::otras_vistas`).
pub struct Vecinas {
    /// «Vistas del modelo», en el idioma.
    pub rotulo: String,
    /// Por clase: su nombre y el de cada vista (ver
    /// `pindesk_cad::otras_vistas::OtrasVistas::grupos`).
    pub grupos: Vec<(String, Vec<String>)>,
    /// La que se abre.
    pub actual: Option<usize>,
    /// El plano de la vista `k` (hecho si no esta); `None` si no tiene nada
    /// que dibujar (ya avisa quien lo hace). Bloquea.
    #[allow(clippy::type_complexity)]
    pub abrir: std::sync::Arc<dyn Fn(usize) -> Option<PathBuf> + Send + Sync>,
}

/// Como [`lanzar`], con las otras vistas del mismo modelo (ver [`Vecinas`]):
/// elegir otra cierra el visor y abre la suya donde estaba.
pub fn lanzar_con_vecinas(
    idioma: Idioma,
    ubicacion: Ubicacion,
    ruta: &Path,
    mut vecinas: Option<Vecinas>,
) {
    // Los planos CAD son de PinDesk Pro (docs/licencias.md): el fichero sigue
    // en su sitio y se puede compartir o abrir con otro programa.
    if !crate::hoja_pro::exigir(pindesk_cuenta::ids::PLANOS_CAD) {
        return;
    }
    let ruta = ruta.to_path_buf();
    let raiz = ubicacion.raiz().to_path_buf();
    let lanzado = std::thread::Builder::new()
        .name("plano-cad".into())
        .spawn(move || {
            // El dialogo «Abrir» del boton «Aa» es COM.
            let _com = pindesk_shell::ComDelHilo::iniciar();
            // Las letras: fuera lo que llego y no lo es, y que viajen las que el
            // usuario ya tenia. Antes de leer, para leer con lo que queda.
            crate::letras_que_viajan::al_abrir(&raiz);
            // El asistente sabe que plano esta abierto (`asistente::planos`).
            let mut ruta = ruta;
            crate::asistente::planos::abrio(&ruta);
            // **Las presentaciones** (Android 0.237): cada pestaña abre el
            // visor otra vez con la suya, donde estaba la ventana.
            let mut vista: Option<Presentacion> = None;
            let mut donde: Option<[i32; 4]> = None;
            loop {
                // Cuenta como abierto para los grupos de trabajo mientras
                // dure esta vista (cada vista es una ventana nueva).
                let _grupo =
                    crate::grupos_ventanas::apuntar(crate::grupos_ventanas::Clase::Lector {
                        ruta: ruta.clone(),
                    });
                let elegida: std::rc::Rc<std::cell::RefCell<Option<(Option<usize>, [i32; 4])>>> =
                    Default::default();
                let otra: std::rc::Rc<std::cell::RefCell<Option<(usize, [i32; 4])>>> =
                    Default::default();
                let en_linea = ver_una_vez(
                    idioma,
                    &ubicacion,
                    &raiz,
                    &ruta,
                    vista.as_ref(),
                    donde.take(),
                    &elegida,
                    vecinas.as_ref().map(|v| (v, &otra)),
                );
                // **Otra vista del mismo modelo**: se hace su plano (si no
                // estaba) y se abre en su lugar; si no tiene nada, vuelve la
                // de antes.
                let otra = otra.borrow_mut().take();
                if let (Some((k, d)), Some(v)) = (otra, vecinas.as_mut()) {
                    en_linea.al_cerrar(&pindesk_store::Catalogo::nuevo(idioma));
                    donde = Some(d);
                    if let Some(nueva) = (v.abrir)(k) {
                        crate::asistente::planos::cerro(&ruta);
                        ruta = nueva;
                        crate::asistente::planos::abrio(&ruta);
                        v.actual = Some(k);
                        vista = None;
                    }
                    continue;
                }
                let Some((n, d)) = elegida.borrow_mut().take() else {
                    en_linea.al_cerrar(&pindesk_store::Catalogo::nuevo(idioma));
                    break;
                };
                donde = Some(d);
                vista = n.and_then(|n| {
                    let lista = presentaciones_del_plano(&raiz, &ruta);
                    lista.get(n).map(|nombre| Presentacion {
                        n,
                        nombre: nombre.clone(),
                    })
                });
            }
            crate::asistente::planos::cerro(&ruta);
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el visor de planos");
    }
}

/// **Lo que se ve de un plano**, si no es el modelo: una de sus
/// presentaciones (Android 0.237), por su sitio en la lista
/// ([`pindesk_cad::modelo::Modelo::presentaciones`]) y su nombre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Presentacion {
    pub n: usize,
    pub nombre: String,
}

/// **El visor del plano, una vez**: con el modelo (`vista` `None`) o con una
/// presentacion, todo lo suyo (lo anotado, los marcadores...) va con lo que
/// se ve. No vuelve hasta que se cierra; si se eligio otra presentacion,
/// queda en `elegida` (con donde estaba la ventana).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn ver_una_vez(
    idioma: Idioma,
    ubicacion: &Ubicacion,
    raiz: &Path,
    ruta: &Path,
    vista: Option<&Presentacion>,
    donde: Option<[i32; 4]>,
    elegida: &std::rc::Rc<std::cell::RefCell<Option<(Option<usize>, [i32; 4])>>>,
    vecinas: Option<(
        &Vecinas,
        &std::rc::Rc<std::cell::RefCell<Option<(usize, [i32; 4])>>>,
    )>,
) -> std::rc::Rc<crate::en_linea::EnLinea> {
    let catalogo = pindesk_store::Catalogo::nuevo(idioma);
    let no_esta = catalogo.t("cad-presentacion-no-esta");
    let ruta = ruta.to_path_buf();
    let raiz = raiz.to_path_buf();
    let rx = leer_aparte_la(&raiz, &ruta, vista, &no_esta);
    let titulo = match vista {
        Some(p) => format!("{} · {}", nombre_para_la_barra(&ruta), p.nombre),
        None => nombre_para_la_barra(&ruta),
    };
    let nombre_pres = vista.map(|p| p.nombre.clone());
    // Lo anotado en lo que se ve: el modelo o la presentacion, aparte.
    let capa_de_la_vista = anotar::rutas_de_la_capa_en(&raiz, &ruta, nombre_pres.as_deref());
    // El boton «3D»: el mismo plano en el visor de modelos.
    let (u3, r3) = (ubicacion.clone(), ruta.clone());
    let abrir_3d: Box<dyn Fn()> =
        Box::new(move || crate::modelo_bim::lanzar(idioma, u3.clone(), &r3));
    // Imprimir: el dialogo de Windows con la vista previa, cada marco una hoja.
    let (r4, c4) = (ruta.clone(), capa_de_la_vista.clone());
    let imprimir: Box<dyn Fn(isize, &pindesk_cad::modelo::Modelo, &[[f64; 4]], &[Vec<[f64; 2]>])> =
        Box::new(move |v, m, marcos, cotas| {
            let anotado = anotar::ParaImprimir::leer(&c4, m);
            if let Err(e) = imprimir::imprimir(v, m, marcos, cotas, anotado, &r4) {
                tracing::warn!(?e, "no se pudo imprimir el plano");
            }
        });
    // Anotar: el motor del lienzo sobre la capa de lo que se ve (anot-<uid>
    // o anot-<uid>-pres-<huella>) y, en el modelo, las pegatinas de
    // comentario del plano encima.
    let (capa, doc, en_el_modelo) = (capa_de_la_vista.clone(), ruta.clone(), vista.is_none());
    let anotador: Box<
        dyn FnOnce(&pindesk_cad::modelo::Modelo) -> Box<dyn pindesk_cad::anotado::Anotador>,
    > = Box::new(move |m| {
        let motor = anotar::MotorDelPlano::nuevo(capa, m);
        Box::new(if en_el_modelo {
            motor.con_comentarios(&doc)
        } else {
            motor
        }) as Box<dyn pindesk_cad::anotado::Anotador>
    });
    // El boton «Aa»: las letras del usuario, en `<raiz>/fuentes-shx`, que
    // viajan con sus otros aparatos (`letras_que_viajan`).
    let carpeta = pindesk_cad::letras::carpeta_en(&raiz);
    let (c1, c4) = (carpeta.clone(), carpeta);
    let (raiz_a, raiz_q, raiz5, r5) = (raiz.clone(), raiz.clone(), raiz.clone(), ruta.clone());
    let (vista5, no_esta5) = (vista.cloned(), no_esta.clone());
    let letras = pindesk_cad::ventana::Letras {
        mias: Box::new(move || pindesk_cad::letras::letras_en(&c1).len()),
        anadir: Box::new(move |v| {
            let elegidas = pindesk_shell::elegir::pedir_ficheros(windows::Win32::Foundation::HWND(
                v as *mut _,
            ));
            let ahora = pindesk_shell::entorno::ahora_utc_ms();
            crate::letras_que_viajan::anadir(
                &raiz_a,
                &crate::letras_que_viajan::aparato(&raiz_a),
                ahora,
                &elegidas,
            )
        }),
        quitar: Box::new(move || {
            crate::letras_que_viajan::quitar_todas(&raiz_q, pindesk_shell::entorno::ahora_utc_ms())
        }),
        releer: Box::new(move || leer_aparte_la(&raiz5, &r5, vista5.as_ref(), &no_esta5)),
        huella: Box::new(move || pindesk_cad::letras::huella(&c4)),
    };
    // Exportar: el componente comun con los formatos del plano (de una
    // presentacion, lo del visor y lo anotado en ella).
    let (r6, raiz6, u6, c6) = (
        ruta.clone(),
        raiz.clone(),
        ubicacion.clone(),
        capa_de_la_vista,
    );
    let es_presentacion = vista.is_some();
    let exportar: Box<dyn Fn(isize, &pindesk_cad::modelo::Modelo, &[[f64; 4]], &[Vec<[f64; 2]>])> =
        Box::new(move |_, m, marcos, cotas| {
            let mut p = exportar::Plano::nuevo(&raiz6, &r6, m, cotas, marcos);
            if es_presentacion {
                p = p.de_presentacion(c6.clone());
            }
            crate::compartir::ventana::abrir(
                idioma,
                u6.clone(),
                crate::compartir::Cosa::Visor(exportar::exportable(p, idioma)),
            );
        });
    // **«Preguntar al asistente sobre esta zona»** (12-nov-2026, Android
    // v0.206): la zona (el ultimo marco o lo que se ve) queda como «la zona
    // elegida» para el asistente, y el chat «Asistente» se abre con la
    // pregunta empezada. Solo si el asistente se puede usar, y en el modelo
    // (la zona va en sus coordenadas).
    let preguntar = (pindesk_cuenta::puede(pindesk_cuenta::ids::ASISTENTE) && vista.is_none())
        .then(|| {
            let (r7, u7) = (ruta.clone(), ubicacion.clone());
            let rotulo = catalogo.t("cad-plano-preguntar-asistente");
            let hacer: Box<dyn Fn(&pindesk_cad::modelo::Modelo, [f64; 4])> =
                Box::new(move |_m, zona| preguntar_sobre_la_zona(idioma, &u7, &r7, zona));
            (rotulo, hacer)
        });
    // «En línea / Sin conexión» si el plano es de un chat de la nube.
    let (en_linea, boton) = crate::en_linea::para_cad(&ruta);
    // Lo de Civil 3D (donde buscar su ortofoto y los textos): es del modelo.
    let civil = vista
        .is_none()
        .then(|| civil_del_visor(idioma, &raiz, &ruta));
    // El fondo de satelite (Android 0.256+), con lo civil (su sistema).
    let satelite = civil.is_some().then(|| satelite_del_visor(&catalogo));
    // Los marcadores de lo que se ve.
    let sitio = SitioDeMarcadores::abrir(&raiz, &ruta);
    let marcadores = match &nombre_pres {
        Some(n) => sitio.de_presentacion(n).vistas(),
        None => sitio.vistas(),
    };
    // Las presentaciones: elegir otra cierra este visor y abre el de ella.
    let e2 = elegida.clone();
    let presentaciones = pindesk_cad::ventana::Presentaciones {
        actual: vista.map(|p| p.n),
        nombres: if vista.is_some() {
            presentaciones_del_plano(&raiz, &ruta)
        } else {
            Vec::new()
        },
        rotulo: catalogo.t("cad-presentaciones"),
        modelo: catalogo.t("cad-presentacion-modelo"),
        elegir: Box::new(move |n, d| *e2.borrow_mut() = Some((n, d))),
    };
    let acciones = pindesk_cad::ventana::Acciones {
        civil,
        satelite,
        abrir_3d: Some(abrir_3d),
        imprimir: Some(imprimir),
        anotador: Some(anotador),
        letras: Some(letras),
        exportar: Some(exportar),
        vista_inicial: if vista.is_none() {
            tomar_vista_al_abrir(&ruta)
        } else {
            None
        },
        tipo: tipo_de_archivo(&ruta),
        marcadores: Some(marcadores),
        globo: Some(globo_de_la_barra()),
        guardar: guardar_de_paso(idioma, &raiz, &ruta),
        abrir_con: abrir_con_de_paso(idioma, &raiz, &ruta),
        en_linea: boton,
        preguntar,
        presentaciones: Some(presentaciones),
        otras_vistas: vecinas.map(|(v, otra)| {
            let otra = otra.clone();
            pindesk_cad::otras_vistas::OtrasVistas {
                rotulo: v.rotulo.clone(),
                grupos: v.grupos.clone(),
                actual: v.actual,
                elegir: Box::new(move |k, d| *otra.borrow_mut() = Some((k, d))),
            }
        }),
        donde,
    };
    // `Ctrl` + arrastrar sobre el plano: sale su fichero (el DWG, el DXF...).
    crate::arrastrar_original::en_las_ventanas_de_cad(&ruta);
    if let Err(e) = pindesk_cad::ventana::ver(&titulo, rx, textos(idioma), acciones) {
        tracing::warn!(%e, "no se pudo abrir el visor de planos");
        let _ = pindesk_shell::abrir(&ruta);
    }
    en_linea
}

/// Donde se sacan los ZIP del chat para abrir lo de dentro
/// (`carpeta_zip`): un plano de ahi busca su ortofoto en su ZIP.
pub(crate) fn cache_de_zip(raiz: &Path) -> PathBuf {
    raiz.join("cache").join("zip")
}

/// **Donde busca un plano lo que referencia** (su ortofoto, Android 0.236):
/// su carpeta; si salio de un ZIP del chat, la raiz de ese ZIP; y si es un
/// adjunto de un chat, la carpeta del chat (los demas adjuntos).
fn raices_de_referencias(raiz: &Path, ruta: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    let mut poner = |p: PathBuf| {
        if !v.contains(&p) {
            v.push(p);
        }
    };
    if let Some(p) = ruta.parent() {
        poner(p.to_path_buf());
    }
    if let Some(z) = pindesk_docs::zip_carpeta::raiz_de(&cache_de_zip(raiz), ruta) {
        poner(z);
    }
    if let Some(p) = pindesk_proyecto::anotado::raiz_de(ruta) {
        poner(p);
    }
    v
}

/// Lo civil del visor: donde buscar la ortofoto, su cache y los textos.
fn civil_del_visor(
    idioma: Idioma,
    raiz: &Path,
    ruta: &Path,
) -> pindesk_cad::ventana_civil::CivilDelVisor {
    pindesk_cad::ventana_civil::CivilDelVisor {
        raices: raices_de_referencias(raiz, ruta),
        sueltos: Vec::new(),
        nombre_plano: ruta.file_name().map(|n| n.to_string_lossy().into_owned()),
        cache: Some(raiz.join("cache").join("ortofotos")),
        // «Abrir en el mapa»: solo un enlace web, en el navegador.
        abrir_url: Box::new(|u: &str| {
            if u.starts_with("https://")
                && let Err(e) = pindesk_shell::abrir::abrir(Path::new(u))
            {
                tracing::warn!(?e, "plano: no se pudo abrir el mapa");
            }
        }),
        textos: textos_civil(idioma),
    }
}

/// **El fondo de satelite del visor**: la capa de la app (las descargas y
/// la cache, las mismas del visor de puntos), la atribucion y los textos.
fn satelite_del_visor(t: &pindesk_store::Catalogo) -> pindesk_cad::satelite::SateliteDelVisor {
    pindesk_cad::satelite::SateliteDelVisor {
        capa: Box::new(|hwnd| {
            Box::new(crate::satelite::Capa::nueva(hwnd)) as Box<dyn pindesk_cad::satelite::Teselas>
        }),
        atribucion: crate::satelite::ATRIBUCION.to_string(),
        textos: pindesk_cad::satelite::TextosSatelite {
            boton: con_tecla(t, "satelite-boton", "S"),
            locales: t.t("satelite-locales"),
            sin_red: t.t("satelite-sin-red"),
            velo: t.t("satelite-velo"),
            sin_sistema: t.t("satelite-sin-sistema"),
        },
    }
}

/// Los textos de lo civil del visor, en el idioma.
pub(crate) fn textos_civil(idioma: Idioma) -> pindesk_cad::ventana_civil::TextosCivil {
    let t = pindesk_store::Catalogo::nuevo(idioma);
    let con = |clave: &str, var: &str| {
        let mut a = fluent_bundle::FluentArgs::new();
        a.set(var, format!("{{{var}}}"));
        t.t_args(clave, &a)
    };
    pindesk_cad::ventana_civil::TextosCivil {
        coordenadas: con_tecla(&t, "civil-coordenadas", "G"),
        sistema: t.t("civil-sistema"),
        sin_sistema: t.t("civil-sin-sistema"),
        del_dibujo: con("civil-del-dibujo", "s"),
        zona: t.t("civil-zona"),
        sur: t.t("civil-sur"),
        norte: t.t("civil-norte"),
        copiar: con_tecla(&t, "civil-copiar", "Ctrl+C"),
        abrir_mapa: t.t("civil-abrir-mapa"),
        punto: con("civil-punto", "n"),
        puntos: con("civil-puntos", "n"),
        copiar_puntos: t.t("civil-copiar-puntos"),
        ortofoto: t.t("civil-ortofoto"),
        opacidad: t.t("civil-opacidad"),
        leyendo: t.t("civil-ortofoto-leyendo"),
        fondo: t.t("civil-ortofoto-fondo"),
        ortofoto_ecw_v3: con("civil-ortofoto-ecw-v3", "nombre"),
        ortofoto_jp2: con("civil-ortofoto-jp2", "nombre"),
        ortofoto_no_esta: con("civil-ortofoto-no-esta", "nombre"),
        ortofoto_rota: con("civil-ortofoto-rota", "motivo"),
        pista: t.t("civil-pista"),
        coma: t.t("civil-separador-decimal").trim() == ",",
    }
}

/// **La zona, al asistente**: queda como la zona elegida
/// (`asistente::planos::elegir_zona`) y el chat «Asistente» se abre con la
/// pregunta empezada, para que el usuario la complete y la envie.
fn preguntar_sobre_la_zona(idioma: Idioma, u: &Ubicacion, ruta: &Path, zona: [f64; 4]) {
    crate::asistente::planos::elegir_zona(ruta, zona);
    let raiz = u.raiz();
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    let aparato = crate::letras_que_viajan::aparato(raiz);
    let ficha = match pindesk_proyecto::almacen::asegurar_asistente(raiz, ahora, &aparato) {
        Ok(f) => f,
        Err(e) => {
            tracing::warn!(%e, "plano: no se pudo abrir el chat del asistente");
            return;
        }
    };
    let n = pindesk_ia::artefactos::al_plano::n;
    let mut args = fluent_bundle::FluentArgs::new();
    args.set(
        "archivo",
        ruta.file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default(),
    );
    args.set(
        "zona",
        format!(
            "({}, {}) – ({}, {})",
            n(zona[0]),
            n(zona[1]),
            n(zona[2]),
            n(zona[3])
        ),
    );
    let borrador =
        pindesk_store::Catalogo::nuevo(idioma).t_args("cad-plano-preguntar-borrador", &args);
    crate::ventana_chat::ir_a_con_borrador(
        idioma,
        u.clone(),
        crate::notas_md::paginas_vivas::opciones_del_lienzo(),
        ficha.id,
        borrador,
    );
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_abren_los_dwg_y_los_dxf() {
        assert!(se_abre("Planta.DWG") && se_abre("corte.dxf"));
        // Caso negativo: lo demas no.
        assert!(!se_abre("plano.pdf") && !se_abre("dwg"));
    }

    /// **Los iconos de la barra y el riel de los planos y los modelos son
    /// los mismos que los de los demas visores** (el usuario, 19-oct-2026:
    /// «no variar, para evitar confusiones»): `pindesk-cad` los lleva
    /// copiados y aqui se comprueba que siguen siendo identicos.
    #[test]
    fn los_iconos_de_los_planos_son_los_de_los_demas_visores() {
        use pindesk_render::icono::material as m;
        let de_material = |nombre: &str| -> &'static pindesk_render::icono::Icono {
            match nombre {
                "DRAG_INDICATOR" => &m::DRAG_INDICATOR,
                "STRAIGHTEN" => &m::STRAIGHTEN,
                "CROP_FREE" => &m::CROP_FREE,
                "EDIT" => &m::EDIT,
                "VIEW_IN_AR" => &m::VIEW_IN_AR,
                "FONT_DOWNLOAD" => &m::FONT_DOWNLOAD,
                "CONTENT_CUT" => &m::CONTENT_CUT,
                "LAYERS" => &m::LAYERS,
                "DARK_MODE" => &m::DARK_MODE,
                "LIGHT_MODE" => &m::LIGHT_MODE,
                "FULLSCREEN" => &m::FULLSCREEN,
                "FULLSCREEN_EXIT" => &m::FULLSCREEN_EXIT,
                "PUSH_PIN" => &m::PUSH_PIN,
                "CLOSE" => &m::CLOSE,
                "BOOKMARK_ADD" => &m::BOOKMARK_ADD,
                "SAVE" => &m::SAVE,
                "CLOUD_DONE" => &m::CLOUD_DONE,
                "DELETE" => &m::DELETE,
                "CLOUD_OFF" => &m::CLOUD_OFF,
                "MORE_VERT" => &m::MORE_VERT,
                "IOS_SHARE" => &m::IOS_SHARE,
                "FORUM" => &m::FORUM,
                "GRID_ON" => &m::GRID_ON,
                "MAP" => &m::MAP,
                "PUBLIC" => &m::PUBLIC,
                "VISIBILITY" => &m::VISIBILITY,
                "VISIBILITY_OFF" => &m::VISIBILITY_OFF,
                otro => panic!("{otro} no esta en la lista: anadelo aqui"),
            }
        };
        for (nombre, i) in pindesk_cad::iconos::TODOS {
            let t = de_material(nombre).trazos;
            assert_eq!(t.len(), 1, "{nombre}");
            assert_eq!(
                (i.d, i.par_impar),
                (t[0].d, t[0].par_impar),
                "{nombre} no es el de material"
            );
        }
        // Los de la barra comun del lector, con su mismo boton.
        let mismo = |b: &str, claro: bool, icono: &pindesk_render::icono::Icono| {
            assert_eq!(
                pindesk_cad::iconos::de_boton(b, claro, false).map(|i| i.d),
                Some(icono.trazos[0].d),
                "{b}"
            );
        };
        mismo("fijar", false, &m::PUSH_PIN);
        mismo("cerrar", false, &m::CLOSE);
        mismo("pantalla", false, &m::FULLSCREEN);
        mismo("asa", false, &m::DRAG_INDICATOR);
        mismo("anotar", false, &m::EDIT);
        mismo("marcos", false, &m::CROP_FREE);
        mismo("marcador", false, &m::BOOKMARK_ADD);
        mismo("guardar", false, &m::SAVE);
        mismo("nube", false, &m::CLOUD_DONE);
        mismo("nube-sin", false, &m::CLOUD_OFF);
        mismo("satelite", false, &m::PUBLIC);
        // En oscuro, el sol para volver a claro (como el lector); en claro, la luna.
        mismo("tema", false, &m::LIGHT_MODE);
        mismo("tema", true, &m::DARK_MODE);
    }

    #[test]
    fn la_barra_lleva_el_tipo_y_el_nombre_como_los_demas_pines() {
        let t =
            tipo_de_archivo(Path::new(r"C:\planos\1791239986208_Planta baja.DWG")).expect("tipo");
        assert_eq!(t.rotulo, pindesk_ui::color_de_extension::rotulo("x.dwg"));
        let c = crate::lector_pin::color_de_tipo("dwg");
        assert_eq!(t.fondo, [c.r, c.g, c.b].map(|v| (v * 255.0).round() as u8));
        assert_eq!(
            nombre_para_la_barra(Path::new(r"C:\planos\1791239986208_Planta baja.DWG")),
            "Planta baja"
        );
        // Un Revit, con el azul de su logo y no el amarillo de los planos.
        let rvt = tipo_de_archivo(Path::new(r"C:\obra\Nave.RVT")).expect("tipo");
        assert!(
            rvt.fondo[2] > rvt.fondo[0] && !rvt.tinta_oscura,
            "{:?}",
            rvt.fondo
        );
        // Caso negativo: sin extension no hay recuadro.
        assert!(tipo_de_archivo(Path::new(r"C:\planos\plano")).is_none());
    }

    #[test]
    fn con_letras_nuevas_el_plano_se_vuelve_a_leer() {
        // Sin letras del usuario, el nombre no lleva huella.
        assert_eq!(nombre_en_cache("abc", ""), "abc-l7.pxcad");
        let d = std::env::temp_dir().join(format!("pixpin-cad-huella-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let vacia = pindesk_cad::letras::huella(&d);
        assert_eq!(nombre_en_cache("abc", &vacia), "abc-l7.pxcad");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("romans.shx"), b"x").unwrap();
        let con = nombre_en_cache("abc", &pindesk_cad::letras::huella(&d));
        assert_ne!(con, "abc-l7.pxcad");
        assert!(con.starts_with("abc-l7-") && con.ends_with(".pxcad"));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// **Los marcadores viven por la ruta del plano** (no por su fecha):
    /// guardar el fichero otra vez no los pierde; otro fichero, otra carpeta.
    #[test]
    fn los_marcadores_van_por_la_ruta_y_no_por_la_fecha() {
        let raiz = Path::new(r"C:\raiz");
        let a = carpeta_de_marcadores(raiz, Path::new(r"D:\obra\Planta.DWG"));
        assert_eq!(
            a,
            carpeta_de_marcadores(raiz, Path::new(r"d:/obra/planta.dwg")),
            "la misma ruta escrita de otra manera"
        );
        assert!(
            a.starts_with(raiz.join("marcadores")) && !a.starts_with(raiz.join("cache")),
            "fuera de la cache, que se poda"
        );
        // Un plano que no es de ningun chat: en la carpeta local.
        let s = SitioDeMarcadores::de(raiz, Path::new(r"D:\obra\Planta.DWG"));
        assert_eq!(s, SitioDeMarcadores::Local(a.clone()));
        assert_eq!(s.vistas(), a.join("vistas.json"));
        assert_eq!(s.marcos(), a.join("marcos.json"));
        // Caso negativo: otro plano, otra carpeta.
        assert_ne!(
            a,
            carpeta_de_marcadores(raiz, Path::new(r"D:\obra\Alzado.dwg"))
        );
    }

    /// Lo anotado sobre un marcador 3D: una capa por marcador, con la unidad
    /// de la pantalla (1) y sin salir de su carpeta.
    #[test]
    fn la_tinta_de_un_marcador_3d_tiene_su_capa_y_su_unidad() {
        let c = Path::new(r"C:\raiz\marcadores\abc");
        let s = SitioDeMarcadores::Local(c.to_path_buf());
        let r = anotar::rutas_de_marcador(&s, "m18f2a");
        assert_eq!(r.tinta, c.join("m18f2a.excalidraw"));
        assert_eq!(r.hoja, c.join("m18f2a.hoja"));
        assert!(
            anotar::rutas_de_marcador(&s, r"..\..\x")
                .tinta
                .starts_with(c)
        );
        assert!(
            (pindesk_cad::anotado::unidad_de_la_capa(&anotar::modelo_de_pantalla()) - 1.0).abs()
                < 1e-12
        );
    }

    /// Una capa con un trazo, como la escribe el motor.
    const CAPA_CON_UN_TRAZO: &str = r##"{"type":"excalidraw","version":2,"source":"pixpin","elements":[{"id":"t1","type":"freedraw","x":0,"y":0,"width":10,"height":10,"angle":0,"strokeColor":"#e03131","backgroundColor":"transparent","fillStyle":"solid","strokeWidth":2,"strokeStyle":"solid","roughness":0,"opacity":100,"groupIds":[],"seed":1,"version":1,"versionNonce":1,"isDeleted":false,"boundElements":null,"updated":1,"link":null,"locked":false,"points":[[0,0],[10,10]],"pressures":[],"simulatePressure":true}],"appState":{},"files":{}}"##;

    /// **De un adjunto del chat, todo en los ficheros de su mensaje**: los
    /// nombres planos `anot-<uid>…` que la sincronizacion reconoce y manda
    /// con el mensaje; quitar no borra ningun fichero.
    #[test]
    fn de_un_adjunto_los_marcadores_van_en_los_ficheros_de_su_mensaje_y_viajan() {
        use crate::anotado_del_adjunto::pruebas::{con_adjunto, raiz};
        use pindesk_sincro::anotado as an;
        let r = raiz("cad-marcadores");
        let doc = con_adjunto(&r, "obra.dwg", b"AC1032");
        let s = SitioDeMarcadores::abrir(&r, &doc);
        let SitioDeMarcadores::Adjunto(b) = &s else {
            panic!("es un adjunto: {s:?}")
        };
        let uid = b.base.strip_prefix("anot-").unwrap().to_string();
        let nombre = |p: &Path| p.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(nombre(&s.vistas()), format!("anot-{uid}.vistas.json"));
        assert_eq!(nombre(&s.marcos()), format!("anot-{uid}.marcos.json"));
        assert_eq!(
            s.marcos().parent(),
            s.vistas().parent(),
            "en la carpeta de lo anotado del mensaje"
        );
        let t = anotar::rutas_de_marcador(&s, "m18f2a");
        assert_eq!(
            t.tinta,
            b.fichero(".excalidraw.gz")
                .with_file_name(format!("anot-{uid}-mm18f2a.excalidraw"))
        );
        assert_eq!(nombre(&t.hoja), format!("anot-{uid}-mm18f2a.hoja"));
        // Los nombres portatiles son de su mensaje para la sincronizacion.
        let portatiles = [
            an::rel(&b.base, an::VISTAS),
            an::rel(&b.base, an::MARCOS),
            an::rel(&format!("{}-mm18f2a", b.base), ".excalidraw.gz"),
            an::rel(&format!("{}-mm18f2a", b.base), an::HOJA),
        ];
        let por = an::por_uid(portatiles.iter().map(String::as_str));
        assert_eq!(por.get(&uid).map(Vec::len), Some(4), "{por:?}");
        // Un marcador del modelo, con su tinta, y un marco.
        let mut g = pindesk_cad::marcadores::Guardados::de(Some(&s.vistas()));
        let estado = pindesk_cad::marcadores::Estado3d {
            objetivo: [1.0, 2.0, 3.0],
            rumbo: 0.5,
            altura: 0.3,
            dist: 20.0,
            seccion: None,
            aislado: None,
            aislado_clave: None,
            ocultos: Vec::new(),
            claro: false,
            aristas: true,
            caja_oculta: None,
        };
        g.c.modelo.push(pindesk_cad::marcadores::Marcador3d {
            id: "m18f2a".into(),
            nombre: String::new(),
            estado: estado.clone(),
        });
        g.c.marcos.push(pindesk_cad::marcadores::Marco3d {
            id: "m1".into(),
            caja: [-0.1, -0.1, 0.1, 0.1],
            estado,
        });
        g.guardar();
        pindesk_proyecto::anotado::escribir(&t.tinta, CAPA_CON_UN_TRAZO).unwrap();
        pindesk_proyecto::anotado::escribir(&t.hoja, "-2500,-2500,2500,2500\n1\n").unwrap();
        // Lo manda la sincronizacion con su mensaje.
        let chat = pindesk_proyecto::vista::chat_de_ficha(
            &r,
            &pindesk_proyecto::almacen::Indice::leer(&r).proyectos[0].id,
        )
        .unwrap();
        let alcance: Vec<String> = pindesk_sincro::disco::Disco::alcance(
            &pindesk_proyecto::vista::DiscoPc::nuevo(&r),
            &chat,
        )
        .unwrap()
        .into_iter()
        .map(|(x, _)| x)
        .collect();
        for p in &portatiles {
            assert!(alcance.contains(p), "{p} no viaja: {alcance:?}");
        }
        // **Quitar no borra**: el marcador, los marcos y su tinta quedan escritos vacios.
        anotar::vaciar_capa(&t).unwrap();
        g.c.modelo.clear();
        g.c.marcos.clear();
        g.guardar();
        let json = |p: &Path| {
            serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(p).unwrap()).unwrap()
        };
        assert_eq!(json(&s.vistas())["modelo"], serde_json::json!([]));
        assert_eq!(json(&s.marcos())["marcos"], serde_json::json!([]));
        let capa = json(&t.tinta);
        let elementos = capa["elements"].as_array().unwrap();
        assert!(
            !elementos.is_empty() && elementos.iter().all(|e| e["isDeleted"] == true),
            "{capa}"
        );
        assert!(t.hoja.is_file());
        // Caso negativo: vaciar lo que no existe no crea nada.
        let otra = anotar::rutas_de_marcador(&s, "m-no-esta");
        anotar::vaciar_capa(&otra).unwrap();
        assert!(!otra.tinta.exists());
        let _ = std::fs::remove_dir_all(&r);
    }

    /// **Lo de antes** (`<raiz>/marcadores/<huella>/`, el 19-oct, por la
    /// ruta) pasa a los ficheros del mensaje una vez, sumado a lo que ya
    /// trajera el movil.
    #[test]
    fn los_marcadores_de_antes_pasan_al_mensaje_una_vez() {
        use crate::anotado_del_adjunto::pruebas::{con_adjunto, raiz};
        let r = raiz("cad-marcadores-antes");
        let doc = con_adjunto(&r, "edificio.ifc", b"ISO-10303-21;");
        let vieja = carpeta_de_marcadores(&r, &doc);
        std::fs::create_dir_all(&vieja).unwrap();
        let estado = r#"{"objetivo":[0,0,0],"rumbo":0,"altura":0,"dist":1}"#;
        std::fs::write(
            vieja.join("vistas.json"),
            format!(r#"{{"plano":[{{"id":"p1","x":1,"y":2,"ancho":3,"alto":4}}],"modelo":[{{"id":"m1","estado":{estado}}}],"marcos":[{{"caja":[0,0,0.1,0.1],"estado":{estado}}}]}}"#),
        )
        .unwrap();
        std::fs::write(vieja.join("m1.excalidraw"), CAPA_CON_UN_TRAZO).unwrap();
        std::fs::write(vieja.join("m1.hoja"), "-2500,-2500,2500,2500\n1\n").unwrap();
        // Lo que ya trajo el movil se queda.
        let s = SitioDeMarcadores::de(&r, &doc);
        std::fs::create_dir_all(s.vistas().parent().unwrap()).unwrap();
        std::fs::write(s.vistas(), r#"{"version":1,"plano":[],"modelo":[{"id":"movil","estado":{"objetivo":[0,0,0],"rumbo":1,"altura":0,"dist":1}}]}"#).unwrap();
        assert_eq!(SitioDeMarcadores::abrir(&r, &doc), s);
        let c = pindesk_cad::marcadores::leer(&s.vistas());
        let ids: Vec<&str> = c.modelo.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["movil", "m1"]);
        assert_eq!(c.plano.len(), 1);
        assert_eq!(c.marcos.len(), 1);
        assert!(!c.marcos[0].id.is_empty(), "los marcos de antes, con su id");
        let t = anotar::rutas_de_marcador(&s, "m1");
        assert_eq!(
            std::fs::read_to_string(&t.tinta).unwrap(),
            CAPA_CON_UN_TRAZO
        );
        assert!(t.hoja.is_file());
        // Lo de antes se queda donde estaba.
        assert!(vieja.join("vistas.json").is_file() && vieja.join("m1.excalidraw").is_file());
        // Una vez: quitado aqui, no vuelve al abrir otra vez.
        let mut g = pindesk_cad::marcadores::Guardados::de(Some(&s.vistas()));
        g.c.modelo.retain(|m| m.id != "m1");
        g.guardar();
        SitioDeMarcadores::abrir(&r, &doc);
        assert_eq!(pindesk_cad::marcadores::leer(&s.vistas()).modelo.len(), 1);
        let _ = std::fs::remove_dir_all(&r);
    }
    #[test]
    fn la_clave_cambia_si_cambia_el_fichero() {
        let d = std::env::temp_dir().join(format!("pixpin-cad-clave-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a.dxf");
        std::fs::write(&f, "0\nEOF\n").unwrap();
        let k1 = clave(&f).unwrap();
        std::fs::write(&f, "0\nSECTION\n0\nEOF\n").unwrap();
        assert_ne!(clave(&f).unwrap(), k1);
        assert_eq!(clave(&d.join("no-esta.dwg")), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
