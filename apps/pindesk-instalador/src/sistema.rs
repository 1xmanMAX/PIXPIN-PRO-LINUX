//! **Instalar y desinstalar de verdad** (Windows): lo mismo que
//! `Instalar.cmd`, paso a paso y en las mismas carpetas y claves
//! ([`crate::rutas`], [`crate::registro`]).
//!
//! Instalar:
//!
//! 1. Cierra PinDesk: primero le pide «Salir» (guarda lo suyo, como al
//!    pulsarlo en la bandeja) y, si a los diez segundos sigue, la cierra a la
//!    fuerza con sus ayudantes y los de PixPin Max (el `taskkill /f` de
//!    `Instalar.cmd`).
//! 2. Saca la carga junto a cada fichero (`.pindesk-nuevo`) y, solo si ha
//!    salido entera, los pone en su sitio. Si Windows no deja reemplazar uno
//!    (un antivirus que lo esta mirando), lo intenta un rato y luego aparta
//!    el viejo (`.pindesk-viejo`, se borra la proxima vez).
//! 3. Quita lo que ya no va (`lector_project.dll` y los ayudantes
//!    `pixpin-*`) y deja `pixpin-mcp.exe` solo si Claude aun lo nombra.
//! 4. Migra PixPin Max: su entrada de arranque pasa a `PinDesk`, sus `.exe`
//!    se quitan (salvo en una copia portable) y su acceso del menu Inicio
//!    tambien. Los datos los mueve la propia app al abrirse.
//! 5. Los accesos del menu Inicio (PinDesk y, si viene, PinDesk Plantillas)
//!    y, si se pide, el del escritorio.
//! 6. Se copia a la carpeta (`PinDesk-Setup.exe`) y se apunta en
//!    «Aplicaciones instaladas».
//!
//! Desinstalar quita los programas, los accesos y las claves (las suyas y
//! las que escribe la app); los datos de la persona, solo si lo pide.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD, REG_SZ, RRF_RT_REG_SZ, RegCloseKey,
    RegDeleteKeyValueW, RegDeleteTreeW, RegEnumValueW, RegGetValueW, RegOpenKeyExW,
    RegSetKeyValueW,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, IShellLinkW, KF_FLAG_DEFAULT, SHCNE_ASSOCCHANGED, SHCNF_IDLIST,
    SHChangeNotify, SHGetKnownFolderPath, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, HWND_MESSAGE, PostMessageW, WM_COMMAND,
};
use windows::core::{HSTRING, Interface};

use crate::carga;
use crate::registro::{self, Valor};
use crate::rutas;
use crate::textos::Textos;

/// En que va el trabajo (para la ventana).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paso {
    Cerrando,
    Copiando,
    Accesos,
    Quitando,
}

impl Paso {
    pub fn clave(self) -> &'static str {
        match self {
            Paso::Cerrando => "paso-cerrando",
            Paso::Copiando => "paso-copiando",
            Paso::Accesos => "paso-accesos",
            Paso::Quitando => "paso-quitando",
        }
    }
}

/// Lo que puede salir mal al instalar, para decirlo claro.
#[derive(Debug)]
pub enum Fallo {
    /// Compilado sin `PINDESK_CARGA`.
    SinCarga,
    /// La carga no cuadra (descarga cortada o cambiada).
    Rota(String),
    /// Windows no deja reemplazar este fichero (sigue abierto).
    EnUso(String),
    /// No se puede escribir en la carpeta.
    Disco { carpeta: String, motivo: String },
    /// Algo del sistema (sin `LOCALAPPDATA`, por ejemplo).
    Otro(String),
}

impl Fallo {
    /// El texto para la persona, en su idioma.
    pub fn texto(&self, t: &Textos) -> String {
        match self {
            Fallo::SinCarga => t.t("fallo-sin-carga"),
            Fallo::Rota(_) => t.t("fallo-rota"),
            Fallo::EnUso(archivo) => t.con("fallo-en-uso", &[("archivo", archivo)]),
            Fallo::Disco { carpeta, motivo } => {
                t.con("fallo-disco", &[("carpeta", carpeta), ("motivo", motivo)])
            }
            Fallo::Otro(m) => m.clone(),
        }
    }
}

impl std::fmt::Display for Fallo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fallo::SinCarga => write!(f, "sin carga"),
            Fallo::Rota(m) => write!(f, "carga rota: {m}"),
            Fallo::EnUso(a) => write!(f, "en uso: {a}"),
            Fallo::Disco { carpeta, motivo } => write!(f, "{carpeta}: {motivo}"),
            Fallo::Otro(m) => write!(f, "{m}"),
        }
    }
}

fn disco(carpeta: &Path, e: &io::Error) -> Fallo {
    Fallo::Disco {
        carpeta: carpeta.display().to_string(),
        motivo: e.to_string(),
    }
}

// ---------------------------------------------------------------------------
// Las carpetas

fn variable(nombre: &str) -> Option<PathBuf> {
    std::env::var_os(nombre)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// `%LOCALAPPDATA%`, `%APPDATA%` y `%USERPROFILE%`, como en `Instalar.cmd`.
pub struct Carpetas {
    pub local: PathBuf,
    pub appdata: PathBuf,
    pub perfil: PathBuf,
}

impl Carpetas {
    pub fn del_usuario() -> Result<Carpetas, Fallo> {
        let falta = |v: &str| Fallo::Otro(format!("Windows no dice donde esta %{v}%"));
        Ok(Carpetas {
            local: variable("LOCALAPPDATA").ok_or_else(|| falta("LOCALAPPDATA"))?,
            appdata: variable("APPDATA").ok_or_else(|| falta("APPDATA"))?,
            perfil: variable("USERPROFILE").unwrap_or_default(),
        })
    }

    pub fn dest(&self) -> PathBuf {
        rutas::carpeta_instalacion(&self.local)
    }

    pub fn inicio(&self) -> PathBuf {
        rutas::menu_inicio(&self.appdata)
    }
}

/// El escritorio de verdad (puede estar en OneDrive), o `%USERPROFILE%\Desktop`.
pub fn escritorio() -> Option<PathBuf> {
    // SAFETY: GUID estatico; Windows devuelve una cadena que se libera
    // abajo con CoTaskMemFree.
    unsafe {
        match SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None) {
            Ok(p) => {
                let ruta = p.to_string().ok().map(PathBuf::from);
                windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
                ruta
            }
            Err(_) => variable("USERPROFILE").map(|p| p.join("Desktop")),
        }
    }
}

/// Si ya hay un acceso de PinDesk en el escritorio (para la casilla).
pub fn hay_acceso_en_el_escritorio() -> bool {
    escritorio().is_some_and(|e| e.join(rutas::ACCESO).exists())
}

/// Si PinDesk ya estaba instalada aqui (otra version).
pub fn ya_instalada() -> bool {
    Carpetas::del_usuario().is_ok_and(|c| c.dest().join(rutas::PRINCIPAL).exists())
}

// ---------------------------------------------------------------------------
// Los procesos

/// Los procesos que se llaman asi (`pindesk.exe`...), menos este.
fn procesos(nombres: &[&str]) -> Vec<u32> {
    let mio = std::process::id();
    let mut v = Vec::new();
    // SAFETY: la foto de procesos es un HANDLE propio que se cierra al
    // final; `e` es una estructura propia con su tamano puesto.
    unsafe {
        let Ok(foto) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return v;
        };
        let mut e = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut hay = Process32FirstW(foto, &mut e).is_ok();
        while hay {
            let largo = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(260);
            let nombre = String::from_utf16_lossy(&e.szExeFile[..largo]).to_ascii_lowercase();
            let sin_exe = nombre.strip_suffix(".exe").unwrap_or(&nombre);
            if e.th32ProcessID != mio && nombres.contains(&sin_exe) {
                v.push(e.th32ProcessID);
            }
            hay = Process32NextW(foto, &mut e).is_ok();
        }
        let _ = CloseHandle(foto);
    }
    v
}

/// La ventana de mensajes de PinDesk, si esta abierta. Es de solo
/// mensajes: `FindWindowW` no tiene por que verla, asi que primero se busca
/// entre esas (como `pindesk_shell::mensajero`).
fn ventana_de_pindesk() -> Option<HWND> {
    let clase = HSTRING::from(crate::CLASE_MENSAJES);
    // SAFETY: la clase es un HSTRING vivo durante la llamada.
    unsafe {
        FindWindowExW(Some(HWND_MESSAGE), None, &clase, None)
            .ok()
            .filter(|h| !h.0.is_null())
            .or_else(|| FindWindowW(&clase, None).ok().filter(|h| !h.0.is_null()))
    }
}

/// Espera a que el proceso `pid` acabe (hasta `tope`). `true` si acabo (o no
/// existia).
pub fn esperar_proceso(pid: u32, tope: Duration) -> bool {
    // SAFETY: un HANDLE propio que se cierra al final.
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else {
            return true;
        };
        let r = WaitForSingleObject(h, tope.as_millis().min(u32::MAX as u128) as u32);
        let _ = CloseHandle(h);
        r == WAIT_OBJECT_0
    }
}

/// **Cierra PinDesk**: «Salir» primero y, si no basta, a la fuerza (con
/// sus ayudantes y los de PixPin Max, como `Instalar.cmd`).
pub fn cerrar_pindesk() {
    let principales = ["pindesk", "pixpinmax"];
    if let Some(h) = ventana_de_pindesk() {
        // SAFETY: un mensaje sin punteros a una ventana de otro proceso.
        let pedido = unsafe {
            PostMessageW(
                Some(h),
                WM_COMMAND,
                WPARAM(crate::ID_SALIR as usize),
                LPARAM(0),
            )
        };
        if pedido.is_ok() {
            crate::apuntar("se pide a PinDesk que salga");
            let hasta = Instant::now() + Duration::from_secs(10);
            while !procesos(&principales).is_empty() && Instant::now() < hasta {
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
    let quedan = procesos(&rutas::PROCESOS);
    for pid in &quedan {
        // SAFETY: un HANDLE propio que se cierra al final.
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, *pid) {
                let _ = TerminateProcess(h, 1);
                let _ = WaitForSingleObject(h, 5000);
                let _ = CloseHandle(h);
            }
        }
    }
    if !quedan.is_empty() {
        crate::apuntar(&format!("cerrados a la fuerza: {quedan:?}"));
    }
}

// ---------------------------------------------------------------------------
// El registro (todo en HKCU)

fn poner(clave: &str, nombre: &str, valor: &Valor) -> windows::core::Result<()> {
    let (k, n) = (HSTRING::from(clave), HSTRING::from(nombre));
    // SAFETY: las cadenas son HSTRING vivas durante la llamada; los datos
    // apuntan a un buffer propio de exactamente `cb` bytes.
    unsafe {
        match valor {
            Valor::Texto(t) => {
                let w: Vec<u16> = t.encode_utf16().chain(Some(0)).collect();
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    &k,
                    &n,
                    REG_SZ.0,
                    Some(w.as_ptr().cast()),
                    (w.len() * 2) as u32,
                )
                .ok()
            }
            Valor::Numero(x) => RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &k,
                &n,
                REG_DWORD.0,
                Some((x as *const u32).cast()),
                4,
            )
            .ok(),
        }
    }
}

fn leer(clave: &str, nombre: &str) -> Option<String> {
    let (k, n) = (HSTRING::from(clave), HSTRING::from(nombre));
    let mut buf = vec![0u16; 2048];
    let mut cb = (buf.len() * 2) as u32;
    // SAFETY: `buf` es propio y `cb` dice su tamano en bytes.
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &k,
            &n,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut cb),
        )
    };
    if r.is_err() {
        return None;
    }
    let largo = (cb as usize / 2).min(buf.len());
    let fin = buf[..largo].iter().position(|&c| c == 0).unwrap_or(largo);
    Some(String::from_utf16_lossy(&buf[..fin]))
}

fn borrar_valor(clave: &str, nombre: &str) {
    // SAFETY: las cadenas son HSTRING vivas durante la llamada; lo que no
    // esta no es un fallo.
    let _ = unsafe {
        RegDeleteKeyValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(clave),
            &HSTRING::from(nombre),
        )
    };
}

/// **Los valores de texto de `HKCU\clave`** como (nombre, texto); vacio si
/// la clave no esta.
fn valores_de(clave: &str) -> Vec<(String, String)> {
    let mut h = HKEY::default();
    // SAFETY: la ruta es un HSTRING vivo durante la llamada; `h` se cierra
    // abajo si se abrio.
    if unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(clave),
            None,
            KEY_READ,
            &mut h,
        )
    }
    .is_err()
    {
        return Vec::new();
    }
    let mut v = Vec::new();
    for i in 0.. {
        let mut nombre = vec![0u16; 512];
        let mut largo = nombre.len() as u32;
        let mut tipo = 0u32;
        let mut datos = vec![0u8; 1024];
        let mut cb = datos.len() as u32;
        // SAFETY: los buffers son propios y sus tamanos van en `largo` (en
        // caracteres) y `cb` (en bytes).
        let r = unsafe {
            RegEnumValueW(
                h,
                i,
                Some(windows::core::PWSTR(nombre.as_mut_ptr())),
                &mut largo,
                None,
                Some(&mut tipo),
                Some(datos.as_mut_ptr()),
                Some(&mut cb),
            )
        };
        if r.is_err() {
            break;
        }
        if tipo != REG_SZ.0 {
            continue;
        }
        let n = String::from_utf16_lossy(&nombre[..largo as usize]);
        let w: Vec<u16> = datos[..cb as usize]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&c| c != 0)
            .collect();
        v.push((n, String::from_utf16_lossy(&w)));
    }
    // SAFETY: la clave la abrio RegOpenKeyExW y se cierra una vez.
    unsafe {
        let _ = RegCloseKey(h);
    }
    v
}

fn borrar_arbol(clave: &str) {
    // SAFETY: igual que arriba.
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(clave)) };
}

// ---------------------------------------------------------------------------
// Los accesos directos

fn acceso(lnk: &Path, exe: &Path, descripcion: &str) -> windows::core::Result<()> {
    let carpeta = exe.parent().unwrap_or(exe);
    // SAFETY: COM ya esta iniciado en este hilo (`iniciar_com`); las cadenas
    // son HSTRING vivas durante cada llamada.
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe.as_os_str()))?;
        l.SetWorkingDirectory(&HSTRING::from(carpeta.as_os_str()))?;
        l.SetIconLocation(&HSTRING::from(exe.as_os_str()), 0)?;
        l.SetDescription(&HSTRING::from(descripcion))?;
        let f: IPersistFile = l.cast()?;
        f.Save(&HSTRING::from(lnk.as_os_str()), true)
    }
}

/// COM en este hilo, para los accesos directos (se llama una vez por hilo;
/// que ya estuviera iniciado no es un fallo).
pub fn iniciar_com() {
    // SAFETY: sin punteros; se queda iniciado hasta que acaba el hilo.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
}

// ---------------------------------------------------------------------------
// Los ficheros

/// Un escritor que cuenta lo escrito para la barra de avance.
struct Contando<'a, W> {
    dentro: W,
    hecho: &'a mut u64,
    cada: &'a mut dyn FnMut(u64),
}

impl<W: Write> Write for Contando<'_, W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.dentro.write(b)?;
        *self.hecho += n as u64;
        (self.cada)(*self.hecho);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.dentro.flush()
    }
}

/// Pone `nuevo` en el sitio de `ruta`. Si Windows no deja (el fichero sigue
/// abierto), lo intenta unos segundos y despues aparta el viejo: un `.exe`
/// en marcha no se puede borrar ni pisar, pero si cambiar de nombre.
fn reemplazar(nuevo: &Path, ruta: &Path) -> io::Result<()> {
    let mut ultimo = None;
    for _ in 0..20 {
        match std::fs::rename(nuevo, ruta) {
            Ok(()) => return Ok(()),
            Err(e) => ultimo = Some(e),
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    let apartado = rutas::con_sufijo(ruta, rutas::SUFIJO_APARTADO);
    let _ = std::fs::remove_file(&apartado);
    if std::fs::rename(ruta, &apartado).is_ok() {
        std::fs::rename(nuevo, ruta)?;
        let _ = std::fs::remove_file(&apartado);
        return Ok(());
    }
    Err(ultimo.unwrap_or_else(|| io::Error::other("no se pudo reemplazar")))
}

/// Los `.pindesk-nuevo` y `.pindesk-viejo` que quedaran de otra vez.
fn limpiar_restos(dir: &Path) {
    let Ok(lista) = std::fs::read_dir(dir) else {
        return;
    };
    for e in lista.flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        if n.ends_with(rutas::SUFIJO_NUEVO) || n.ends_with(rutas::SUFIJO_APARTADO) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Saca la carga en `dest` y la pone en su sitio. Devuelve lo que ocupa.
fn poner_la_carga(
    carga_bytes: &[u8],
    dest: &Path,
    avance: &mut dyn FnMut(f32),
) -> Result<u64, Fallo> {
    let (entradas, _) = carga::indice(carga_bytes).map_err(de_carga)?;
    let total = carga::total(&entradas).max(1);
    std::fs::create_dir_all(dest).map_err(|e| disco(dest, &e))?;
    limpiar_restos(dest);
    let mut hecho = 0u64;
    let mut escritos: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut ultimo = 0u64;
    let mut cada = |h: u64| {
        if h - ultimo > 512 * 1024 {
            ultimo = h;
            avance(h as f32 / total as f32);
        }
    };
    let r = carga::recorrer(carga_bytes, |e, datos: &mut dyn Read| {
        let ruta = rutas::en_disco(dest, &e.nombre);
        if let Some(padre) = ruta.parent() {
            std::fs::create_dir_all(padre)?;
        }
        let nuevo = rutas::con_sufijo(&ruta, rutas::SUFIJO_NUEVO);
        let f = std::fs::File::create(&nuevo)?;
        escritos.push((nuevo, ruta));
        let mut w = Contando {
            dentro: io::BufWriter::with_capacity(1 << 20, f),
            hecho: &mut hecho,
            cada: &mut cada,
        };
        io::copy(datos, &mut w)?;
        w.flush()?;
        Ok(())
    });
    if let Err(e) = r {
        for (nuevo, _) in &escritos {
            let _ = std::fs::remove_file(nuevo);
        }
        return Err(match e {
            carga::Fallo::Io(e) if e.kind() != io::ErrorKind::InvalidData => disco(dest, &e),
            otro => de_carga(otro),
        });
    }
    // Todo salio entero: ahora si, cada uno a su sitio.
    for (i, (nuevo, ruta)) in escritos.iter().enumerate() {
        if let Err(e) = reemplazar(nuevo, ruta) {
            crate::apuntar(&format!("no se reemplaza {}: {e}", ruta.display()));
            for (n, _) in &escritos[i..] {
                let _ = std::fs::remove_file(n);
            }
            let nombre = ruta
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            return Err(Fallo::EnUso(nombre));
        }
    }
    Ok(total)
}

fn de_carga(e: carga::Fallo) -> Fallo {
    match e {
        carga::Fallo::Vacia => Fallo::SinCarga,
        carga::Fallo::Rota(m) => Fallo::Rota(m),
        carga::Fallo::Io(e) => Fallo::Rota(e.to_string()),
    }
}

/// Se copia a la carpeta como `PinDesk-Setup.exe` (lo abre «Desinstalar»).
fn copiarse_a(dest: &Path) -> io::Result<()> {
    let yo = std::env::current_exe()?;
    let destino = dest.join(rutas::INSTALADOR);
    let canon = |p: &Path| std::fs::canonicalize(p).ok();
    if canon(&yo).is_some() && canon(&yo) == canon(&destino) {
        return Ok(()); // Se abrio el de la carpeta (reparar).
    }
    let nuevo = rutas::con_sufijo(&destino, rutas::SUFIJO_NUEVO);
    std::fs::copy(&yo, &nuevo)?;
    reemplazar(&nuevo, &destino)
}

fn quitar(ruta: &Path) {
    if ruta.exists() {
        let _ = std::fs::remove_file(ruta);
    }
}

/// La fecha de hoy como `AAAAMMDD`.
fn hoy() -> String {
    // SAFETY: sin punteros.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    registro::fecha(t.wYear, t.wMonth, t.wDay)
}

/// **Instala PinDesk.** `escritorio`: `Some(true)` crea el acceso del
/// escritorio, `Some(false)` lo quita y `None` solo lo refresca si ya
/// estaba (el modo `/S`). Devuelve la carpeta.
pub fn instalar(
    carga_bytes: &[u8],
    escritorio_pedido: Option<bool>,
    textos: &Textos,
    avance: &mut dyn FnMut(Paso, f32),
) -> Result<PathBuf, Fallo> {
    // Antes de cerrar nada: que la carga este (y su indice cuadre).
    carga::indice(carga_bytes).map_err(de_carga)?;
    let c = Carpetas::del_usuario()?;
    let dest = c.dest();
    crate::apuntar(&format!("instalar en {}", dest.display()));
    iniciar_com();

    avance(Paso::Cerrando, 0.0);
    cerrar_pindesk();

    avance(Paso::Copiando, 0.05);
    let mut parte = |f: f32| avance(Paso::Copiando, 0.05 + 0.85 * f);
    let mut tamano = poner_la_carga(carga_bytes, &dest, &mut parte)?;
    if !dest.join(rutas::PRINCIPAL).exists() {
        return Err(Fallo::Rota("la carga no trae pindesk.exe".into()));
    }

    avance(Paso::Accesos, 0.9);
    // Lo que ya no va.
    for f in rutas::OBSOLETOS {
        quitar(&dest.join(f));
    }
    // pixpin-mcp.exe, solo si la configuracion de Claude aun lo nombra.
    let mcp_viejo = dest.join(rutas::MCP_VIEJO);
    let configs: Vec<String> = rutas::configs_de_claude(&c.appdata, &c.perfil)
        .iter()
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect();
    if rutas::necesita_mcp_viejo(mcp_viejo.exists(), &configs) {
        if let Err(e) = std::fs::copy(dest.join(rutas::MCP), &mcp_viejo) {
            crate::apuntar(&format!("pixpin-mcp.exe: {e}"));
        }
        crate::apuntar("la configuracion de Claude usa pixpin-mcp.exe: se deja la copia");
    } else {
        quitar(&mcp_viejo);
    }
    // El arranque de PixPin Max pasa a PinDesk.
    if leer(registro::CLAVE_RUN, registro::VALOR_RUN_VIEJO).is_some() {
        let orden = Valor::Texto(rutas::orden_de_arranque(&dest));
        if poner(registro::CLAVE_RUN, registro::VALOR_RUN, &orden).is_ok() {
            borrar_valor(registro::CLAVE_RUN, registro::VALOR_RUN_VIEJO);
        }
    }
    // Los .exe de PixPin Max, salvo en una copia portable (con datos).
    let vieja = rutas::carpeta_vieja(&c.local);
    if !vieja.join(rutas::AJUSTES_VIEJOS).exists() {
        for f in rutas::VIEJOS_PIXPINMAX {
            quitar(&vieja.join(f));
        }
    }
    // Los accesos.
    let inicio = c.inicio();
    let _ = std::fs::create_dir_all(&inicio);
    quitar(&inicio.join(rutas::ACCESO_VIEJO));
    let principal = dest.join(rutas::PRINCIPAL);
    let descripcion = textos.t("acceso");
    if let Err(e) = acceso(&inicio.join(rutas::ACCESO), &principal, &descripcion) {
        crate::apuntar(&format!("acceso del menu Inicio: {e}"));
    }
    let plantillas = dest.join(rutas::PLANTILLAS);
    if plantillas.exists() {
        let d = textos.t("acceso-plantillas");
        if let Err(e) = acceso(&inicio.join(rutas::ACCESO_PLANTILLAS), &plantillas, &d) {
            crate::apuntar(&format!("acceso de Plantillas: {e}"));
        }
    }
    if let Some(escr) = escritorio() {
        let lnk = escr.join(rutas::ACCESO);
        let poner_acceso = escritorio_pedido.unwrap_or_else(|| lnk.exists());
        if poner_acceso {
            if let Err(e) = acceso(&lnk, &principal, &descripcion) {
                crate::apuntar(&format!("acceso del escritorio: {e}"));
            }
        } else if escritorio_pedido == Some(false) {
            quitar(&lnk);
        }
    }

    // La copia del instalador y «Aplicaciones instaladas».
    match copiarse_a(&dest) {
        Ok(()) => {
            tamano += std::fs::metadata(dest.join(rutas::INSTALADOR))
                .map(|m| m.len())
                .unwrap_or(0);
            for (nombre, valor) in
                registro::valores_desinstalar(&dest, crate::VERSION, tamano, &hoy())
            {
                if let Err(e) = poner(registro::CLAVE_DESINSTALAR, nombre, &valor) {
                    crate::apuntar(&format!("Uninstall\\PinDesk {nombre}: {e}"));
                }
            }
        }
        // Sin la copia no hay con que desinstalar: mejor no apuntarse que
        // dejar una entrada que no hace nada.
        Err(e) => crate::apuntar(&format!("no se copia el instalador: {e}")),
    }
    avance(Paso::Accesos, 1.0);
    crate::apuntar("instalado");
    Ok(dest)
}

/// Abre PinDesk ya instalada.
pub fn abrir_pindesk(dest: &Path) {
    let exe = dest.join(rutas::PRINCIPAL);
    if let Err(e) = std::process::Command::new(&exe).current_dir(dest).spawn() {
        crate::apuntar(&format!("no se abre {}: {e}", exe.display()));
    }
}

// ---------------------------------------------------------------------------
// Desinstalar

/// **Desinstala PinDesk.** Con `borrar_datos`, tambien los datos de la
/// persona (y la carpeta entera, aunque sea una copia portable). Devuelve
/// lo que no se pudo quitar, si algo.
pub fn desinstalar(borrar_datos: bool, avance: &mut dyn FnMut(Paso, f32)) -> Result<(), String> {
    let c = Carpetas::del_usuario().map_err(|e| e.to_string())?;
    let dest = c.dest();
    crate::apuntar(&format!(
        "desinstalar {} (borrar datos: {borrar_datos})",
        dest.display()
    ));
    iniciar_com();
    avance(Paso::Cerrando, 0.0);
    cerrar_pindesk();
    avance(Paso::Quitando, 0.3);

    let mut quedan = Vec::new();
    // Los ficheros: lo de la carga de este instalador, lo de cualquier
    // entrega y lo de antes.
    let mut nombres: Vec<String> = carga::indice(crate::CARGA)
        .map(|(e, _)| e.into_iter().map(|e| e.nombre).collect())
        .unwrap_or_default();
    nombres.extend(
        rutas::PROGRAMAS
            .iter()
            .chain(&rutas::OBSOLETOS)
            .chain(&[rutas::MCP_VIEJO, rutas::INSTALADOR])
            .map(|s| s.to_string()),
    );
    for n in &nombres {
        let ruta = rutas::en_disco(&dest, n);
        if ruta.exists()
            && let Err(e) = std::fs::remove_file(&ruta)
        {
            quedan.push(format!("{}: {e}", ruta.display()));
        }
    }
    limpiar_restos(&dest);
    if borrar_datos {
        if dest.exists()
            && let Err(e) = std::fs::remove_dir_all(&dest)
        {
            quedan.push(format!("{}: {e}", dest.display()));
        }
        for d in rutas::datos_de_usuario(&c.appdata, &c.local) {
            if d.exists()
                && let Err(e) = std::fs::remove_dir_all(&d)
            {
                quedan.push(format!("{}: {e}", d.display()));
            }
        }
    } else {
        // Vacia (sin datos portables al lado), fuera.
        let _ = std::fs::remove_dir(&dest);
    }
    avance(Paso::Quitando, 0.7);

    // Los accesos.
    let inicio = c.inicio();
    for a in [rutas::ACCESO, rutas::ACCESO_PLANTILLAS, rutas::ACCESO_VIEJO] {
        quitar(&inicio.join(a));
    }
    if let Some(e) = escritorio() {
        quitar(&e.join(rutas::ACCESO));
    }

    // El registro: el arranque (si es el de esta instalacion), lo que
    // escribio la app y «Aplicaciones instaladas».
    if leer(registro::CLAVE_RUN, registro::VALOR_RUN)
        .is_some_and(|o| rutas::arranque_apunta_a(&o, &dest))
    {
        borrar_valor(registro::CLAVE_RUN, registro::VALOR_RUN);
    }
    // Un tipo por formato (`PinDesk.pdf`…): los que apunto la app, antes
    // de borrar su clave.
    let (valores, arboles) = registro::de_las_asociaciones(&valores_de(registro::ASOCIACIONES));
    for (clave, valor) in &valores {
        borrar_valor(clave, valor);
    }
    for arbol in &arboles {
        borrar_arbol(arbol);
    }
    for arbol in registro::ARBOLES_DE_LA_APP {
        borrar_arbol(arbol);
    }
    for (clave, valor) in registro::valores_de_la_app() {
        borrar_valor(&clave, valor);
    }
    // SAFETY: sin punteros: avisa al Explorador de que cambiaron las
    // asociaciones.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    avance(Paso::Quitando, 1.0);
    if quedan.is_empty() {
        crate::apuntar("desinstalado");
        Ok(())
    } else {
        crate::apuntar(&format!("desinstalado a medias: {quedan:?}"));
        Err(quedan.join("\n"))
    }
}

/// Si este `.exe` esta dentro de la carpeta de PinDesk (y entonces no puede
/// borrarse a si mismo al desinstalar).
pub fn estoy_en_la_carpeta() -> bool {
    let (Ok(c), Ok(yo)) = (Carpetas::del_usuario(), std::env::current_exe()) else {
        return false;
    };
    let canon = |p: &Path| std::fs::canonicalize(p).ok();
    match (canon(&c.dest()), yo.parent().and_then(canon)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// «Desinstalar» desde la copia de la carpeta: se copia a `%TEMP%` y se
/// relanza desde alli (con `--fuera --esperar=<este>`), para poder borrar la
/// carpeta entera.
pub fn relanzar_desde_fuera(args: &crate::argumentos::Argumentos) -> io::Result<()> {
    let yo = std::env::current_exe()?;
    let copia =
        std::env::temp_dir().join(format!("PinDesk-desinstalar-{}.exe", std::process::id()));
    std::fs::copy(&yo, &copia)?;
    std::process::Command::new(&copia)
        .args(args.para_la_copia(std::process::id()))
        .current_dir(std::env::temp_dir())
        .spawn()?;
    Ok(())
}

/// La copia de `%TEMP%` se borra sola al acabar: un `cmd` oculto espera un
/// par de segundos (a que este proceso suelte el `.exe`) y la borra.
pub fn borrarse_al_salir() {
    use std::os::windows::process::CommandExt as _;
    let Ok(yo) = std::env::current_exe() else {
        return;
    };
    const SIN_VENTANA: u32 = 0x0800_0000; // CREATE_NO_WINDOW
    let _ = std::process::Command::new("cmd.exe")
        .raw_arg(format!(
            "/c ping 127.0.0.1 -n 3 >nul & del /f /q \"{}\"",
            yo.display()
        ))
        .current_dir(std::env::temp_dir())
        .creation_flags(SIN_VENTANA)
        .spawn();
}

/// El locale del usuario (`es-PE`...), para elegir el idioma.
pub fn locale() -> String {
    let mut buf = [0u16; 85];
    // SAFETY: `buf` es propio y de LOCALE_NAME_MAX_LENGTH.
    let n = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut buf) };
    if n <= 1 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..(n as usize - 1)])
}
