//! **La pagina para quien no tiene PinDesk** (26-dic-2026, Android
//! `sincro/cerca/PaginaCerca.kt`): el otro aparato apunta con su camara al
//! codigo QR, en la misma Wi-Fi, y se le abre una pagina con el boton de
//! descargar. Un servidor web minimo que da **lo que se comparte** y nada
//! mas, mientras el codigo esta a la vista. La direccion lleva una llave al
//! azar; sin ella, 404. Solo escucha en la red por la que se ofrece, se
//! cierra al soltarla y, si nadie la toca en [`CADUCA`], se cierra sola.
//!
//! - `GET /<llave>` → la pagina con su boton (uno por archivo).
//! - `GET /<llave>/archivo` → el primero; `/<llave>/archivo/<n>`, los demas.
//! - `GET /<llave>/info` → `{"de","nombre","mime","bytes"}`, como el movil.
//!
//! Va sin cifrar, como alli: un navegador no aceptaria el cifrado de un PC
//! sin asustar con un aviso.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rand_core::RngCore;

/// Lo que dice la pagina, ya en el idioma de quien envia.
#[derive(Debug, Clone, Default)]
pub struct Textos {
    /// «Portatil de Max te envia este archivo».
    pub te_envia: String,
    pub descargar: String,
    /// `es`, `en`...
    pub idioma: String,
}

struct Dentro {
    ficheros: Vec<(PathBuf, String)>,
    de: String,
    textos: Textos,
    llave: String,
    vivo: AtomicBool,
    en_marcha: AtomicU32,
    /// Lo que lleva la descarga y lo que mide.
    hechos: AtomicU64,
    total: AtomicU64,
    descargado: AtomicBool,
    /// La ultima vez que alguien con la llave pidio algo (o al abrirla).
    usada: Mutex<Instant>,
}

impl Dentro {
    fn tocar(&self) {
        if let Ok(mut u) = self.usada.lock() {
            *u = Instant::now();
        }
    }

    /// Nadie la usa hace `tanto` y no hay nada bajandose.
    fn olvidada(&self, tanto: Duration) -> bool {
        self.en_marcha.load(Ordering::SeqCst) == 0
            && self.usada.lock().is_ok_and(|u| u.elapsed() >= tanto)
    }
}

/// El servidor. Al soltarlo se cierra; una descarga en marcha acaba.
pub struct PaginaCerca {
    dentro: Arc<Dentro>,
    en: IpAddr,
    puerto: u16,
}

/// **Lo que espera sin que nadie la use**: un codigo olvidado en la pantalla
/// no puede dejar el archivo ofrecido toda la tarde.
pub const CADUCA: Duration = Duration::from_secs(10 * 60);
/// Cada cuanto mira si hay que cerrar.
const LATIDO: Duration = Duration::from_millis(120);
/// Lo mas largo que se lee de una linea o de una peticion: lo que llega de
/// la red no puede llenar la memoria.
const TOPE_DE_PETICION: u64 = 64 * 1024;
/// Cuantos pueden bajar a la vez.
const TOPE_A_LA_VEZ: u32 = 16;

impl PaginaCerca {
    /// Abre el servidor en un puerto libre de `en`, la direccion de este
    /// equipo en su red. `ficheros` no puede estar vacio. `al_cambiar` avisa
    /// del avance y de que se cerro sola ([`Self::cerrada`]).
    pub fn abrir(
        en: IpAddr,
        ficheros: &[PathBuf],
        de: &str,
        textos: Textos,
        al_cambiar: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<PaginaCerca> {
        Self::abrir_hasta(CADUCA, en, ficheros, de, textos, al_cambiar)
    }

    fn abrir_hasta(
        caduca: Duration,
        en: IpAddr,
        ficheros: &[PathBuf],
        de: &str,
        textos: Textos,
        al_cambiar: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<PaginaCerca> {
        if ficheros.is_empty() {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
        let escucha = TcpListener::bind((en, 0))?;
        escucha.set_nonblocking(true)?;
        let puerto = escucha.local_addr()?.port();
        let mut azar = [0u8; 16];
        rand_core::OsRng.fill_bytes(&mut azar);
        let dentro = Arc::new(Dentro {
            ficheros: ficheros.iter().map(|f| (f.clone(), nombre_de(f))).collect(),
            de: de.to_string(),
            textos,
            llave: azar.iter().map(|b| format!("{b:02x}")).collect(),
            vivo: AtomicBool::new(true),
            en_marcha: AtomicU32::new(0),
            hechos: AtomicU64::new(0),
            total: AtomicU64::new(0),
            descargado: AtomicBool::new(false),
            usada: Mutex::new(Instant::now()),
        });
        let al_cambiar: Arc<dyn Fn() + Send + Sync> = Arc::new(al_cambiar);
        let suyo = dentro.clone();
        std::thread::Builder::new()
            .name("pagina-cerca".into())
            .spawn(move || {
                while suyo.vivo.load(Ordering::SeqCst) {
                    if suyo.olvidada(caduca) {
                        suyo.vivo.store(false, Ordering::SeqCst);
                        al_cambiar();
                        break;
                    }
                    match escucha.accept() {
                        Ok((flujo, _)) => {
                            let (d, avisar) = (suyo.clone(), al_cambiar.clone());
                            if d.en_marcha.fetch_add(1, Ordering::SeqCst) >= TOPE_A_LA_VEZ {
                                d.en_marcha.fetch_sub(1, Ordering::SeqCst);
                                continue;
                            }
                            let para_hilo = d.clone();
                            let lanzado = std::thread::Builder::new()
                                .name("pagina-cerca-atender".into())
                                .spawn(move || {
                                    let _ = atender(&para_hilo, flujo, avisar.as_ref());
                                    para_hilo.en_marcha.fetch_sub(1, Ordering::SeqCst);
                                });
                            if lanzado.is_err() {
                                d.en_marcha.fetch_sub(1, Ordering::SeqCst);
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(LATIDO);
                        }
                        Err(_) => std::thread::sleep(LATIDO),
                    }
                }
            })?;
        Ok(PaginaCerca { dentro, en, puerto })
    }

    /// La direccion que lleva el codigo.
    pub fn url(&self) -> String {
        format!("http://{}:{}/{}", self.en, self.puerto, self.dentro.llave)
    }

    /// Si se cerro sola, sin usar.
    pub fn cerrada(&self) -> bool {
        !self.dentro.vivo.load(Ordering::SeqCst)
    }

    /// Lo que lleva la ultima descarga y lo que mide.
    pub fn avance(&self) -> (u64, u64) {
        (
            self.dentro.hechos.load(Ordering::SeqCst),
            self.dentro.total.load(Ordering::SeqCst),
        )
    }

    /// Si alguien se lo bajo entero.
    pub fn descargado(&self) -> bool {
        self.dentro.descargado.load(Ordering::SeqCst)
    }
}

impl Drop for PaginaCerca {
    fn drop(&mut self) {
        self.dentro.vivo.store(false, Ordering::SeqCst);
    }
}

fn nombre_de(f: &Path) -> String {
    f.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "PinDesk".into())
}

fn atender(d: &Dentro, flujo: TcpStream, avisar: &dyn Fn()) -> std::io::Result<()> {
    flujo.set_nonblocking(false)?;
    flujo.set_read_timeout(Some(Duration::from_secs(15)))?;
    flujo.set_write_timeout(Some(Duration::from_secs(60)))?;
    let mut entrada = BufReader::new(flujo.try_clone()?.take(TOPE_DE_PETICION));
    let mut primera = String::new();
    entrada.read_line(&mut primera)?;
    // Las cabeceras no dicen nada que haga falta: se leen hasta la vacia.
    loop {
        let mut l = String::new();
        if entrada.read_line(&mut l)? == 0 || l.trim().is_empty() {
            break;
        }
    }
    responder(d, &flujo, &primera, avisar)?;
    flujo.shutdown(Shutdown::Write)
}

/// Lo que se pide.
#[derive(Debug, PartialEq, Eq)]
enum Pedido {
    Pagina,
    Info,
    Archivo(usize),
    Nada,
}

fn pedido_de(ruta: &str, llave: &str) -> Pedido {
    let ruta = ruta.split('?').next().unwrap_or_default();
    let mut partes = ruta.trim_matches('/').split('/');
    if partes.next() != Some(llave) {
        return Pedido::Nada;
    }
    let resto: Vec<&str> = partes.collect();
    match resto.as_slice() {
        [] => Pedido::Pagina,
        ["info"] => Pedido::Info,
        ["archivo"] => Pedido::Archivo(0),
        ["archivo", n] => n.parse().map_or(Pedido::Nada, Pedido::Archivo),
        _ => Pedido::Nada,
    }
}

fn responder(
    d: &Dentro,
    flujo: &TcpStream,
    primera: &str,
    avisar: &dyn Fn(),
) -> std::io::Result<()> {
    let mut p = primera.split_whitespace();
    let (metodo, ruta) = (p.next().unwrap_or_default(), p.next().unwrap_or_default());
    let solo_cabeza = metodo == "HEAD";
    if metodo != "GET" && !solo_cabeza {
        return texto(flujo, "405 Method Not Allowed", "text/plain", "", false);
    }
    let pedido = pedido_de(ruta, &d.llave);
    if pedido != Pedido::Nada {
        d.tocar();
    }
    match pedido {
        Pedido::Pagina => texto(
            flujo,
            "200 OK",
            "text/html; charset=utf-8",
            &pagina(d),
            solo_cabeza,
        ),
        Pedido::Info => texto(
            flujo,
            "200 OK",
            "application/json; charset=utf-8",
            &info(d),
            solo_cabeza,
        ),
        Pedido::Archivo(n) if n < d.ficheros.len() => {
            dar_el_archivo(d, flujo, &d.ficheros[n], solo_cabeza, avisar)
        }
        _ => texto(flujo, "404 Not Found", "text/plain", "", solo_cabeza),
    }
}

fn cabeza(estado: &str, tipo: &str, largo: u64, mas: &str) -> String {
    format!(
        "HTTP/1.1 {estado}\r\nContent-Type: {tipo}\r\nContent-Length: {largo}\r\n\
         Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
         Referrer-Policy: no-referrer\r\nConnection: close\r\n{mas}\r\n"
    )
}

fn texto(
    mut flujo: &TcpStream,
    estado: &str,
    tipo: &str,
    cuerpo: &str,
    solo_cabeza: bool,
) -> std::io::Result<()> {
    flujo.write_all(cabeza(estado, tipo, cuerpo.len() as u64, "").as_bytes())?;
    if !solo_cabeza {
        flujo.write_all(cuerpo.as_bytes())?;
    }
    flujo.flush()
}

fn dar_el_archivo(
    d: &Dentro,
    mut flujo: &TcpStream,
    (ruta, nombre): &(PathBuf, String),
    solo_cabeza: bool,
    avisar: &dyn Fn(),
) -> std::io::Result<()> {
    let mut f = std::fs::File::open(ruta)?;
    let total = f.metadata()?.len();
    // `octet-stream` y no su tipo: que se descargue siempre, en vez de
    // abrirse dentro del navegador.
    let como = format!(
        "Content-Disposition: attachment; filename*=UTF-8''{}\r\n",
        en_la_url(nombre)
    );
    flujo.write_all(cabeza("200 OK", "application/octet-stream", total, &como).as_bytes())?;
    if solo_cabeza {
        return flujo.flush();
    }
    d.total.store(total, Ordering::SeqCst);
    let mut hechos = 0u64;
    let mut b = vec![0u8; 64 * 1024];
    let mut dicho = std::time::Instant::now();
    loop {
        let n = f.read(&mut b)?;
        if n == 0 {
            break;
        }
        flujo.write_all(&b[..n])?;
        hechos += n as u64;
        d.hechos.store(hechos, Ordering::SeqCst);
        if dicho.elapsed() > LATIDO {
            dicho = std::time::Instant::now();
            avisar();
        }
    }
    flujo.flush()?;
    d.tocar();
    if hechos == total {
        d.descargado.store(true, Ordering::SeqCst);
    }
    avisar();
    Ok(())
}

fn info(d: &Dentro) -> String {
    let (ruta, nombre) = &d.ficheros[0];
    serde_json::json!({
        "de": d.de,
        "nombre": nombre,
        "mime": "application/octet-stream",
        "bytes": peso(ruta),
    })
    .to_string()
}

fn peso(ruta: &Path) -> u64 {
    std::fs::metadata(ruta).map_or(0, |m| m.len())
}

/// `%XX` en todo lo que no sea letra, cifra o `-_.~`.
fn en_la_url(t: &str) -> String {
    t.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

fn html(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn legible(b: u64) -> String {
    let b = b as f64;
    if b < 1024.0 {
        format!("{b} B")
    } else if b < 1024.0 * 1024.0 {
        format!("{:.0} KB", b / 1024.0)
    } else {
        format!("{:.1} MB", b / (1024.0 * 1024.0))
    }
}

/// La pagina del movil, con un boton por archivo.
fn pagina(d: &Dentro) -> String {
    let uno_a_uno: String = d
        .ficheros
        .iter()
        .enumerate()
        .map(|(i, (ruta, nombre))| {
            format!(
                "<h1>{}</h1><p>{}</p>\n<a href=\"/{}/archivo/{i}\">{}</a>",
                html(nombre),
                legible(peso(ruta)),
                d.llave,
                html(&d.textos.descargar)
            )
        })
        .collect();
    format!(
        r#"<!doctype html><html lang="{}" dir="auto"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>PinDesk</title><style>
:root{{color-scheme:light dark}}body{{font:17px/1.45 system-ui,sans-serif;margin:0;min-height:100vh;display:grid;place-items:center;background:Canvas;color:CanvasText}}
main{{padding:24px;max-width:420px;text-align:center}}h1{{font-size:20px;overflow-wrap:anywhere;margin:12px 0 4px}}p{{margin:0;opacity:.7}}
a{{display:block;margin:28px 0;padding:16px;border-radius:14px;background:#2563eb;color:#fff;text-decoration:none;font-weight:600}}</style></head>
<body><main><p>{}</p>{uno_a_uno}</main></body></html>"#,
        html(&d.textos.idioma),
        html(&d.textos.te_envia),
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const LOCAL: IpAddr = IpAddr::V4(std::net::Ipv4Addr::LOCALHOST);

    fn pedir(puerto: u16, que: &str) -> (String, Vec<u8>) {
        let mut s = TcpStream::connect(("127.0.0.1", puerto)).unwrap();
        s.write_all(format!("{que} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes())
            .unwrap();
        let mut todo = Vec::new();
        s.read_to_end(&mut todo).unwrap();
        let corte = todo.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        (
            String::from_utf8_lossy(&todo[..corte]).into_owned(),
            todo[corte + 4..].to_vec(),
        )
    }

    #[test]
    fn quien_tiene_la_llave_se_lo_baja_y_los_demas_no() {
        let dir = std::env::temp_dir().join(format!("pagina-cerca-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("Plano ñ.pdf"), dir.join("dos.txt"));
        std::fs::write(&a, vec![7u8; 200_000]).unwrap();
        std::fs::write(&b, b"hola").unwrap();
        let p = PaginaCerca::abrir(
            LOCAL,
            &[a, b],
            "Portatil",
            Textos {
                te_envia: "<Portatil> te envia".into(),
                descargar: "Descargar".into(),
                idioma: "es".into(),
            },
            || {},
        )
        .unwrap();
        let llave = p.dentro.llave.clone();
        assert_eq!(llave.len(), 32);
        assert!(p.url().ends_with(&format!("/{llave}")));
        let (c, cuerpo) = pedir(p.puerto, &format!("GET /{llave}"));
        assert!(c.starts_with("HTTP/1.1 200"), "{c}");
        let pagina = String::from_utf8(cuerpo).unwrap();
        assert!(pagina.contains("&lt;Portatil&gt;"));
        assert!(pagina.contains("Plano ñ.pdf") && pagina.contains("/archivo/1"));
        assert!(!p.descargado());
        let (c, cuerpo) = pedir(p.puerto, &format!("GET /{llave}/archivo"));
        assert!(c.contains("filename*=UTF-8''Plano%20%C3%B1.pdf"), "{c}");
        assert_eq!(cuerpo.len(), 200_000);
        assert!(p.descargado());
        assert_eq!(p.avance(), (200_000, 200_000));
        let (_, cuerpo) = pedir(p.puerto, &format!("GET /{llave}/archivo/1"));
        assert_eq!(cuerpo, b"hola");
        let (_, info) = pedir(p.puerto, &format!("GET /{llave}/info"));
        let info: serde_json::Value = serde_json::from_slice(&info).unwrap();
        assert_eq!(info["bytes"], 200_000);
        assert_eq!(info["de"], "Portatil");
        // Casos negativos: sin la llave, otro archivo, otro metodo.
        for (que, estado) in [
            ("GET /".to_string(), "404"),
            ("GET /otra/archivo".to_string(), "404"),
            (format!("GET /{llave}/archivo/9"), "404"),
            (format!("GET /{llave}/../dos.txt"), "404"),
            (format!("POST /{llave}"), "405"),
        ] {
            let (c, _) = pedir(p.puerto, &que);
            assert!(c.starts_with(&format!("HTTP/1.1 {estado}")), "{que}: {c}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn sin_nada_que_dar_no_se_abre() {
        assert!(PaginaCerca::abrir(LOCAL, &[], "x", Textos::default(), || {}).is_err());
    }

    /// Se deja de escuchar al soltarla y tambien sola, si nadie la usa.
    #[test]
    fn se_cierra_al_soltarla_y_sola_si_nadie_la_usa() {
        let f = [std::env::temp_dir().join("no-hace-falta-que-este.txt")];
        let abrir = |caduca| {
            PaginaCerca::abrir_hasta(caduca, LOCAL, &f, "x", Textos::default(), || {}).unwrap()
        };
        let cerrado = |puerto: u16| {
            (0..100).any(|_| {
                std::thread::sleep(Duration::from_millis(50));
                TcpStream::connect(("127.0.0.1", puerto)).is_err()
            })
        };
        let p = abrir(CADUCA);
        let puerto = p.puerto;
        assert!(!p.cerrada() && TcpStream::connect(("127.0.0.1", puerto)).is_ok());
        drop(p);
        assert!(cerrado(puerto));
        let p = abrir(Duration::from_millis(200));
        assert!(cerrado(p.puerto));
        assert!(p.cerrada());
    }
}
