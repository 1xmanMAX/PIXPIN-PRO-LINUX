//! **PinDesk como app para abrir sus formatos** (el usuario, 3-oct: «que
//! la app sea la predeterminada que abra imagenes y videos, todos en formato
//! de pin»; y los audios. Y el dueño, 6-dic-2026: «que a todos los formatos
//! que abre PinDesk la aplicacion pueda estar dentro de Windows como
//! aplicacion predeterminada… los iconos de estos formatos, que aparezcan
//! como aparecen dentro de PinDesk… pero en la esquinita una bolita
//! moradita»).
//!
//! Se registra en `HKCU` (sin permisos de administrador) como lo hace
//! cualquier visor, **un tipo propio por extension** (`PinDesk.pdf`,
//! `PinDesk.dwg`…, la lista de `pindesk_docs::formatos`), cada uno con su
//! nombre («PDF (PinDesk)»), **su icono** (el logo del formato con la bolita
//! de PinDesk, dentro de `pindesk.exe`: `formatos.rc`) y la orden
//! `"pindesk.exe" "%1"`; la app en «Abrir con» de cada extension
//! (`OpenWithProgids`) y sus capacidades en `RegisteredApplications`, que es
//! lo que ensena Configuracion → Aplicaciones predeterminadas.
//!
//! **Lo que no se hace: ponerse predeterminada sola.** Desde Windows 8 la
//! eleccion del usuario (`UserChoice`) va firmada y Windows la deshace si la
//! escribe un programa; la unica forma buena es que el usuario pulse
//! «Establecer como predeterminada» en Configuracion. [`abrir_configuracion`]
//! lleva ahi, a la pagina de PinDesk.
//!
//! En la edicion restringida solo se registra lo que el catalogo deja ver
//! (`registrar` recibe la regla). En modo portable no se toca, por lo mismo
//! que el arranque con Windows (`arranque.rs`): cero rastro en el equipo.

use std::path::Path;

use pindesk_docs::formatos::{self, Familia};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
    RegCloseKey, RegCreateKeyExW, RegGetValueW, RegOpenKeyExW, RegSetValueExW,
};
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify};
use windows::core::HSTRING;

pub use pindesk_docs::formatos::{AUDIOS, IMAGENES, VIDEOS};

/// El nombre con que sale en Configuracion.
pub const NOMBRE: &str = "PinDesk";
/// El nombre de antes de nov-2026 en `RegisteredApplications`: [`registrar`]
/// lo borra para que Configuracion no ensene la app dos veces.
const NOMBRE_VIEJO: &str = "PixPin Max";
/// El MIME de un lienzo `.pindesk` suelto (Android `FormatoLienzo.MIME`).
const MIME_DEL_LIENZO: &str = "application/vnd.pindesk+json";
const CAPACIDADES: &str = r"Software\PinDesk\Capabilities";
/// Los ProgID de antes de PixPin Max y su clave de capacidades: [`registrar`]
/// los borra.
const PROGID_VIEJOS: [&str; 3] = ["PixPinMax.Imagen", "PixPinMax.Video", "PixPinMax.Audio"];
const RAIZ_VIEJA: &str = r"Software\PixPinMax";
/// **Los tipos de antes del 6-dic-2026**, uno por familia, con el icono de
/// la app. Quien ya eligio PinDesk como predeterminada para las fotos lo
/// hizo con `PinDesk.Imagen` (la eleccion de Windows apunta a ese nombre),
/// asi que se dejan con su orden para que su doble clic siga funcionando;
/// solo salen de «Abrir con» (estan los nuevos, con su icono). Volver a
/// pulsar «Hacer PinDesk predeterminado» pasa a los nuevos.
const TIPOS_DE_ANTES: [(&str, &str); 4] = [
    ("PinDesk.Imagen", "Imagen (PinDesk)"),
    ("PinDesk.Video", "Video (PinDesk)"),
    ("PinDesk.Audio", "Audio (PinDesk)"),
    ("PinDesk.Lienzo", "Lienzo (PinDesk)"),
];
/// Las extensiones que llevaban los tipos de antes en «Abrir con».
const EXTENSIONES_DE_ANTES: [&str; 37] = [
    "png",
    "jpg",
    "jpeg",
    "jfif",
    "gif",
    "bmp",
    "webp",
    "tif",
    "tiff",
    "ico",
    "heic",
    "heif",
    "avif",
    "jxl",
    "jxr",
    "mp4",
    "mkv",
    "webm",
    "mov",
    "avi",
    "m4v",
    "wmv",
    "mpg",
    "mpeg",
    "ts",
    "mp3",
    "m4a",
    "wav",
    "aac",
    "flac",
    "ogg",
    "opus",
    "wma",
    "3gp",
    "amr",
    "pindesk",
    "excalidraw",
];

/// Si `ruta` es un audio de [`AUDIOS`], por su extension (sin tocar disco).
pub fn es_audio(ruta: &Path) -> bool {
    ruta.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIOS.iter().any(|a| a.eq_ignore_ascii_case(e)))
}

/// Una clave abierta (o creada) para escribir; se cierra al soltarla.
struct Clave(HKEY);

impl Clave {
    fn crear(ruta: &str) -> windows::core::Result<Clave> {
        let mut h = HKEY::default();
        // SAFETY: `ruta` vive en un HSTRING propio durante la llamada y `h` es
        // una variable propia que la llamada rellena si sale bien.
        unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                &HSTRING::from(ruta),
                None,
                None,
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut h,
                None,
            )
            .ok()?;
        }
        Ok(Clave(h))
    }

    /// Escribe un texto; `nombre` vacio es el valor «(predeterminado)».
    fn texto(&self, nombre: &str, valor: &str) -> windows::core::Result<()> {
        let v = HSTRING::from(valor);
        // SAFETY: el buffer UTF-16 de `v` sigue vivo hasta el final de la
        // funcion y `HSTRING` pone un cero tras `len()` unidades, asi que
        // `(len + 1) * 2` bytes caen dentro de lo inicializado.
        let bytes: &[u8] =
            unsafe { std::slice::from_raw_parts(v.as_ptr() as *const u8, (v.len() + 1) * 2) };
        let n = HSTRING::from(nombre);
        // SAFETY: `self.0` es una clave abierta para escribir; `n` y `bytes`
        // viven durante la llamada.
        unsafe { RegSetValueExW(self.0, &n, None, REG_SZ, Some(bytes)).ok() }
    }
}

impl Drop for Clave {
    fn drop(&mut self) {
        // SAFETY: la clave la abrio `crear` y solo se cierra aqui, una vez.
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

/// El texto de `HKCU\ruta`, valor `nombre` (vacio: el predeterminado), o
/// `None` si no esta (o no es un texto).
fn leer(ruta: &str, nombre: &str) -> Option<String> {
    let r = HSTRING::from(ruta);
    let n = HSTRING::from(nombre);
    let mut bytes = 0u32;
    // SAFETY: las cadenas viven en HSTRING propios; primero solo el tamano.
    let e = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &r,
            &n,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut bytes),
        )
    };
    if e != ERROR_SUCCESS {
        return None;
    }
    let mut buf = vec![0u16; (bytes as usize).div_ceil(2).max(1)];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: `buf` mide `bytes` bytes y vive durante la llamada.
    let e = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &r,
            &n,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if e != ERROR_SUCCESS {
        return None;
    }
    buf.truncate((bytes as usize) / 2);
    while buf.last() == Some(&0) {
        buf.pop();
    }
    Some(String::from_utf16_lossy(&buf))
}

/// Si existe la clave `HKCU\ruta`.
fn existe(ruta: &str) -> bool {
    let mut h = HKEY::default();
    // SAFETY: la ruta vive en un HSTRING propio; `h` se cierra si se abrio.
    unsafe {
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(ruta),
            None,
            KEY_READ,
            &mut h,
        ) == ERROR_SUCCESS
        {
            let _ = RegCloseKey(h);
            return true;
        }
    }
    false
}

/// Una entrada del registro: (clave, valor, texto); valor vacio es el
/// «(predeterminado)».
pub type Entrada = (String, String, String);

/// **Lo que falta o es distinto** de lo que [`registrar`] escribiria, lo que
/// sobra (de familias que ya no se ven) y si queda algo de PixPin Max o de
/// los tipos de antes en «Abrir con»: con todo igual no se escribe nada ni
/// se avisa al Explorador (antes se hacia en cada arranque).
fn por_escribir(
    exe: &Path,
    vale: &dyn Fn(&Familia) -> bool,
) -> (Vec<Entrada>, Vec<(String, String)>, bool) {
    let faltan = entradas(exe, vale)
        .into_iter()
        .filter(|(clave, valor, texto)| leer(clave, valor).as_deref() != Some(texto.as_str()))
        .collect();
    let sobran = sobrantes(vale)
        .into_iter()
        .filter(|(clave, valor)| leer(clave, valor).is_some())
        .collect();
    (faltan, sobran, hay_lo_de_antes())
}

/// Si queda algo de lo que registraba PixPin Max, o los tipos de antes en
/// «Abrir con».
fn hay_lo_de_antes() -> bool {
    existe(RAIZ_VIEJA)
        || leer(r"Software\RegisteredApplications", NOMBRE_VIEJO).is_some()
        || PROGID_VIEJOS
            .iter()
            .any(|t| existe(&format!(r"Software\Classes\{t}")))
        || valores_de_antes()
            .iter()
            .any(|(clave, valor)| leer(clave, valor).is_some())
}

/// Los valores `OpenWithProgids` de los tipos de antes (los de PixPin Max y
/// los de PinDesk por familia).
fn valores_de_antes() -> Vec<(String, String)> {
    let mut v = Vec::new();
    for ext in EXTENSIONES_DE_ANTES {
        let clave = format!(r"Software\Classes\.{ext}\OpenWithProgids");
        for t in PROGID_VIEJOS
            .iter()
            .copied()
            .chain(TIPOS_DE_ANTES.iter().map(|(t, _)| *t))
        {
            v.push((clave.clone(), t.to_string()));
        }
    }
    v
}

/// **Lo que se escribe**, como (clave, valor, texto): puro para poder
/// probarlo sin tocar el registro. `vale` dice que familias van (la edicion
/// restringida esconde las funciones que no da).
pub fn entradas(exe: &Path, vale: &dyn Fn(&Familia) -> bool) -> Vec<Entrada> {
    let exe = exe.display().to_string();
    let abrir = format!("\"{exe}\" \"%1\"");
    let mut v = Vec::new();
    let mut e = |clave: &str, valor: &str, texto: &str| {
        v.push((clave.to_string(), valor.to_string(), texto.to_string()));
    };
    // Los tipos de antes siguen abriendo (por quien ya los eligio).
    for (tipo, nombre) in TIPOS_DE_ANTES {
        let base = format!(r"Software\Classes\{tipo}");
        e(&base, "", nombre);
        e(&format!(r"{base}\DefaultIcon"), "", &format!("\"{exe}\",0"));
        e(&format!(r"{base}\shell\open\command"), "", &abrir);
    }
    e(CAPACIDADES, "ApplicationName", NOMBRE);
    e(
        CAPACIDADES,
        "ApplicationDescription",
        "Abre PDF, planos, Office, modelos, fotos, videos y audios en sus visores flotantes",
    );
    for (familia, ext) in formatos::todas() {
        if !vale(familia) {
            continue;
        }
        let tipo = formatos::progid(ext);
        let base = format!(r"Software\Classes\{tipo}");
        e(&base, "", &formatos::nombre_del_tipo(ext));
        let icono = match formatos::id_del_icono(ext) {
            // El numero negativo es el del recurso (`formatos.rc`).
            Some(id) => format!("\"{exe}\",-{id}"),
            None => format!("\"{exe}\",0"),
        };
        e(&format!(r"{base}\DefaultIcon"), "", &icono);
        e(&format!(r"{base}\shell\open\command"), "", &abrir);
        e(
            &format!(r"Software\Classes\.{ext}\OpenWithProgids"),
            &tipo,
            "",
        );
        e(
            &format!(r"{CAPACIDADES}\FileAssociations"),
            &format!(".{ext}"),
            &tipo,
        );
    }
    if formatos::familia_de("pindesk").is_some_and(vale) {
        e(
            r"Software\Classes\.pindesk",
            "Content Type",
            MIME_DEL_LIENZO,
        );
        e(r"Software\Classes\.pindesk", "PerceivedType", "document");
    }
    e(r"Software\RegisteredApplications", NOMBRE, CAPACIDADES);
    v
}

/// **Lo de las familias que no van** (escondidas en la restringida): sus
/// valores en «Abrir con» y en las capacidades, como (clave, valor). Sus
/// tipos se borran enteros aparte ([`tipos_que_no_van`]).
pub fn sobrantes(vale: &dyn Fn(&Familia) -> bool) -> Vec<(String, String)> {
    let mut v = Vec::new();
    for (familia, ext) in formatos::todas() {
        if vale(familia) {
            continue;
        }
        let tipo = formatos::progid(ext);
        v.push((format!(r"Software\Classes\.{ext}\OpenWithProgids"), tipo));
        v.push((
            format!(r"{CAPACIDADES}\FileAssociations"),
            format!(".{ext}"),
        ));
    }
    v
}

/// Los tipos (`Software\Classes\PinDesk.<ext>`) de las familias que no van.
fn tipos_que_no_van(vale: &dyn Fn(&Familia) -> bool) -> Vec<String> {
    formatos::todas()
        .filter(|(f, _)| !vale(f))
        .map(|(_, ext)| format!(r"Software\Classes\{}", formatos::progid(ext)))
        .collect()
}

/// Registra PinDesk para abrir sus formatos con `exe` (los de las familias
/// que `vale`). Se puede llamar cada vez que arranca: si ya esta todo como
/// toca no escribe nada (ni avisa al Explorador, que con ese aviso revisa
/// todos los iconos), y si el .exe se movio deja la ruta nueva.
pub fn registrar(exe: &Path, vale: &dyn Fn(&Familia) -> bool) -> windows::core::Result<()> {
    let (faltan, sobran, viejo) = por_escribir(exe, vale);
    if faltan.is_empty() && sobran.is_empty() && !viejo {
        return Ok(());
    }
    for (clave, valor, texto) in faltan {
        Clave::crear(&clave)?.texto(&valor, &texto)?;
    }
    if !sobran.is_empty() {
        for (clave, valor) in &sobran {
            borrar_valor(clave, valor);
        }
        for t in tipos_que_no_van(vale) {
            borrar_arbol(&t);
        }
    }
    if viejo {
        quitar_lo_de_antes();
    }
    // Que el Explorador se entere sin cerrar sesion (y repinte los iconos).
    // SAFETY: sin punteros: avisa de un cambio global de asociaciones.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    Ok(())
}

/// Borra un arbol de `HKCU`; lo que ya no esta no es un fallo.
fn borrar_arbol(ruta: &str) {
    use windows::Win32::System::Registry::RegDeleteTreeW;
    // SAFETY: la ruta vive en un HSTRING propio durante la llamada.
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(ruta)) };
}

/// Borra lo que escribio [`registrar`]: con «Abrir con» apagado en Ajustes no
/// puede quedar rastro (la misma regla que `abrir_con::desinscribir`). Lo que
/// ya no esta no es un fallo.
pub fn quitar() {
    let todas = |_: &Familia| true;
    // Con nada puesto (lo normal si «Abrir con» esta apagado), nada que
    // borrar ni de que avisar al Explorador.
    let puesto = existe(r"Software\PinDesk")
        || entradas(Path::new(""), &todas)
            .iter()
            .any(|(clave, valor, _)| leer(clave, valor).is_some());
    if !puesto && !hay_lo_de_antes() {
        return;
    }
    for (tipo, _) in TIPOS_DE_ANTES {
        borrar_arbol(&format!(r"Software\Classes\{tipo}"));
    }
    for (_, ext) in formatos::todas() {
        let tipo = formatos::progid(ext);
        borrar_arbol(&format!(r"Software\Classes\{tipo}"));
        borrar_valor(&format!(r"Software\Classes\.{ext}\OpenWithProgids"), &tipo);
    }
    borrar_valor(r"Software\Classes\.pindesk", "Content Type");
    borrar_valor(r"Software\Classes\.pindesk", "PerceivedType");
    borrar_arbol(r"Software\PinDesk");
    borrar_valor(r"Software\RegisteredApplications", NOMBRE);
    quitar_lo_de_antes();
    // SAFETY: sin punteros: avisa de un cambio global de asociaciones.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// Lo que registraba PixPin Max (sus ProgID, su «Abrir con» por extension,
/// sus capacidades y su nombre en `RegisteredApplications`) y los tipos de
/// PinDesk por familia en «Abrir con» (los tipos en si se quedan:
/// [`TIPOS_DE_ANTES`]). Lo que ya no esta no es un fallo.
fn quitar_lo_de_antes() {
    for tipo in PROGID_VIEJOS {
        borrar_arbol(&format!(r"Software\Classes\{tipo}"));
    }
    for (clave, valor) in valores_de_antes() {
        borrar_valor(&clave, &valor);
    }
    borrar_arbol(RAIZ_VIEJA);
    borrar_valor(r"Software\RegisteredApplications", NOMBRE_VIEJO);
}

/// Borra el valor `nombre` de `HKCU\ruta`; lo que ya no esta no es un fallo.
fn borrar_valor(ruta: &str, nombre: &str) {
    use windows::Win32::System::Registry::RegDeleteKeyValueW;
    // SAFETY: las dos cadenas viven en HSTRING propios durante la llamada.
    let _ = unsafe {
        RegDeleteKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(ruta),
            &HSTRING::from(nombre),
        )
    };
}

/// **Abre Configuracion donde se hace predeterminada**: en Windows 11 la
/// pagina de PinDesk (`registeredAppUser`, el mismo [`NOMBRE`] que va en
/// `RegisteredApplications`), con su boton «Establecer predeterminado»; en
/// Windows 10, Aplicaciones predeterminadas (no tiene pagina directa).
/// Devuelve si es Windows 11, para que quien llama diga que pulsar.
pub fn abrir_configuracion() -> bool {
    let once = es_windows_11();
    let uri = pindesk_sistema::predeterminada::uri_de_configuracion(NOMBRE, once);
    if let Err(e) = crate::abrir::abrir(Path::new(&uri)) {
        tracing::warn!(?e, %uri, "no se pudo abrir Configuracion de apps predeterminadas");
    }
    once
}

/// Si el equipo es Windows 11, por `CurrentBuildNumber` (22000 o mas). Si no
/// se puede leer, se supone que si: es lo que hay en casi todos los equipos
/// y la pagina directa, en Windows 10, cae en la general.
pub fn es_windows_11() -> bool {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    let r = HSTRING::from(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let n = HSTRING::from("CurrentBuildNumber");
    let mut buf = [0u16; 32];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: `buf` mide `bytes` bytes y vive durante la llamada; las
    // cadenas viven en HSTRING propios.
    let e = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            &r,
            &n,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
    };
    if e != ERROR_SUCCESS {
        return true;
    }
    let largo = (bytes as usize / 2).min(buf.len());
    String::from_utf16_lossy(&buf[..largo])
        .trim_end_matches('\0')
        .trim()
        .parse::<u32>()
        .map_or(true, pindesk_sistema::predeterminada::es_windows_11)
}

/// **El tipo (ProgID) que Windows abre hoy** con doble clic para `.ext`
/// (`IApplicationAssociationRegistration::QueryCurrentDefault`, solo
/// lectura: la eleccion del usuario no se toca nunca). `None` si no tiene o
/// no se pudo saber. Hace falta COM en el hilo (`ComDelHilo`).
pub fn predeterminada_de(ext: &str) -> Option<String> {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, CoTaskMemFree};
    use windows::Win32::UI::Shell::{
        AL_EFFECTIVE, AT_FILEEXTENSION, ApplicationAssociationRegistration,
        IApplicationAssociationRegistration,
    };
    // SAFETY: CLSID e interfaz del sistema; la cadena que devuelve es
    // nuestra y se libera con CoTaskMemFree despues de copiarla.
    unsafe {
        let r: IApplicationAssociationRegistration = CoCreateInstance(
            &ApplicationAssociationRegistration,
            None,
            CLSCTX_INPROC_SERVER,
        )
        .ok()?;
        let p = r
            .QueryCurrentDefault(
                &HSTRING::from(format!(".{ext}")),
                AT_FILEEXTENSION,
                AL_EFFECTIVE,
            )
            .ok()?;
        if p.is_null() {
            return None;
        }
        let t = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        t.filter(|t| !t.trim().is_empty())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const EXE: &str = r"C:\Apps\PinDesk\pindesk.exe";

    fn valor<'a>(v: &'a [Entrada], clave: &str, nombre: &str) -> Option<&'a str> {
        v.iter()
            .find(|(c, n, _)| c == clave && n == nombre)
            .map(|(_, _, t)| t.as_str())
    }

    fn todas(_: &Familia) -> bool {
        true
    }

    #[test]
    fn cada_formato_tiene_su_tipo_con_su_icono_y_abre_con_el_exe() {
        let v = entradas(Path::new(EXE), &todas);
        let abrir = r#""C:\Apps\PinDesk\pindesk.exe" "%1""#;
        for (ext, tipo) in [
            ("pdf", "PinDesk.pdf"),
            ("dwg", "PinDesk.dwg"),
            ("xlsx", "PinDesk.xlsx"),
        ] {
            let base = format!(r"Software\Classes\{tipo}");
            assert_eq!(
                valor(&v, &format!(r"{base}\shell\open\command"), ""),
                Some(abrir)
            );
            let icono = valor(&v, &format!(r"{base}\DefaultIcon"), "").unwrap_or_default();
            let id = formatos::id_del_icono(ext).unwrap();
            assert_eq!(icono, format!(r#""C:\Apps\PinDesk\pindesk.exe",-{id}"#));
            assert_eq!(
                valor(
                    &v,
                    &format!(r"{CAPACIDADES}\FileAssociations"),
                    &format!(".{ext}")
                ),
                Some(tipo)
            );
            assert_eq!(
                valor(
                    &v,
                    &format!(r"Software\Classes\.{ext}\OpenWithProgids"),
                    tipo
                ),
                Some("")
            );
        }
        assert_eq!(
            valor(&v, r"Software\Classes\PinDesk.pdf", ""),
            Some("PDF (PinDesk)")
        );
        assert_eq!(
            valor(&v, r"Software\RegisteredApplications", NOMBRE),
            Some(CAPACIDADES)
        );
        // Todas las extensiones de la lista, cada una con su tipo.
        let asociadas = v
            .iter()
            .filter(|(c, _, _)| c.ends_with("FileAssociations"))
            .count();
        assert_eq!(asociadas, formatos::todas().count());
        // Caso negativo: nada con los nombres de antes de PinDesk, y ni un
        // texto ni un .ts (TypeScript) se toman.
        assert!(
            v.iter()
                .all(|(c, _, t)| !c.contains("PixPinMax") && !t.contains("PixPinMax")),
            "{v:?}"
        );
        for fuera in [".txt", ".ts", ".html", ".csv"] {
            assert_eq!(
                valor(&v, &format!(r"{CAPACIDADES}\FileAssociations"), fuera),
                None
            );
        }
    }

    #[test]
    fn los_tipos_de_antes_siguen_abriendo_pero_no_salen_en_abrir_con() {
        let v = entradas(Path::new(EXE), &todas);
        assert_eq!(
            valor(
                &v,
                r"Software\Classes\PinDesk.Imagen\shell\open\command",
                ""
            ),
            Some(r#""C:\Apps\PinDesk\pindesk.exe" "%1""#)
        );
        assert!(
            v.iter()
                .all(|(c, n, _)| !(c.ends_with("OpenWithProgids") && n == "PinDesk.Imagen")),
        );
        // Y se borran de «Abrir con» de sus extensiones.
        assert!(valores_de_antes().contains(&(
            r"Software\Classes\.png\OpenWithProgids".to_string(),
            "PinDesk.Imagen".to_string()
        )));
    }

    #[test]
    fn la_restringida_solo_registra_lo_que_se_ve() {
        // Sin los planos (`planos.cad` escondido): ni su tipo ni su sitio en
        // «Abrir con», y se borran si estaban.
        let sin_planos = |f: &Familia| f.funcion.id() != Some("planos.cad");
        let v = entradas(Path::new(EXE), &sin_planos);
        assert_eq!(valor(&v, r"Software\Classes\PinDesk.dwg", ""), None);
        assert!(valor(&v, r"Software\Classes\PinDesk.pdf", "").is_some());
        let s = sobrantes(&sin_planos);
        assert!(s.contains(&(
            r"Software\Classes\.dwg\OpenWithProgids".to_string(),
            "PinDesk.dwg".to_string()
        )));
        assert!(s.contains(&(
            format!(r"{CAPACIDADES}\FileAssociations"),
            ".dxf".to_string()
        )));
        assert!(!s.iter().any(|(_, n)| n == "PinDesk.pdf" || n == ".pdf"));
        assert_eq!(
            tipos_que_no_van(&sin_planos),
            vec![
                r"Software\Classes\PinDesk.dwg".to_string(),
                r"Software\Classes\PinDesk.dxf".to_string()
            ]
        );
        // Con todo, nada sobra.
        assert!(sobrantes(&todas).is_empty());
    }

    #[test]
    fn los_lienzos_pindesk_llevan_su_mime() {
        let v = entradas(Path::new(EXE), &todas);
        for ext in [".pindesk", ".excalidraw"] {
            assert!(valor(&v, &format!(r"{CAPACIDADES}\FileAssociations"), ext).is_some());
        }
        assert_eq!(
            valor(&v, r"Software\Classes\.pindesk", "Content Type"),
            Some("application/vnd.pindesk+json")
        );
    }

    #[test]
    fn es_audio_por_la_extension_sin_mirar_mayusculas() {
        assert!(es_audio(Path::new(r"C:\musica\Cancion.MP3")));
        assert!(es_audio(Path::new("nota de voz.m4a")));
        // Caso negativo: ni un video ni algo sin extension.
        assert!(!es_audio(Path::new("clip.mp4")));
        assert!(!es_audio(Path::new("mp3")));
    }
}
