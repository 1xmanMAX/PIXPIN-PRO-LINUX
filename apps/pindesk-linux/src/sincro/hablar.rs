//! **Una vuelta con otro aparato**, las dos caras: la que llama
//! ([`vuelta_con`]) y la que atiende ([`atender`]). Es lo de `una_vuelta` y
//! `responder` de Windows sobre el mismo protocolo (`pindesk_sincro`): si el
//! otro corta a mitad se vuelve a conectar y se sigue, y lo que corta dos
//! veces se aparta para que pase todo lo demas (`tras_corte`).

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use pindesk_proyecto::vista::DiscoPc;
use pindesk_sincro::al_lienzo::{Donde, Llegada, Recibe, Suelto};
use pindesk_sincro::disco::{Cambio, Disco};
use pindesk_sincro::mensajes::Aparato;
use pindesk_sincro::protocolo::{ErrorSincro, Hecho, Respondedor, Sesion};
use pindesk_sincro::{tras_corte, turno, vuelta};
use pindesk_sistema::entorno::ahora_utc_ms;
use pindesk_store::{Ubicacion, ajustes};

use super::galeria::CapturasDeLinux;
use super::red;

/// Que chats entran.
pub enum Alcance {
    /// Lo elegido la ultima vez con ese aparato (o todo, la primera).
    Todo,
    /// Solo estos chats (ids como viajan): las tareas al instante.
    Solo(BTreeSet<String>),
}

/// Lo que salio de una vuelta.
#[derive(Debug, Clone, Default)]
pub struct Resultado {
    pub otro: Aparato,
    /// Donde escucha el, para llamarle la proxima vez.
    pub puerto: u16,
    /// La frase de lo hecho, y los avisos.
    pub texto: String,
    pub avisos: Vec<String>,
    /// Si llego algo (hay que releer las ventanas y repartirlo).
    pub trajo: bool,
}

/// Por que no salio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fallo {
    /// El otro (o este) esta con otra vuelta, o cedio el paso: no es un
    /// fallo, se repite.
    Ocupado,
    /// «Detener».
    Detenida,
    De(String),
}

impl std::fmt::Display for Fallo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fallo::Ocupado => f.write_str("está ocupado con otra sincronización"),
            Fallo::Detenida => f.write_str("sincronización detenida"),
            Fallo::De(t) => f.write_str(t),
        }
    }
}

fn fallo(e: ErrorSincro) -> Fallo {
    if e.detenida() {
        Fallo::Detenida
    } else if e.cedio()
        || matches!(&e, ErrorSincro::Remoto(t) if t == pindesk_sincro::mensajes::OCUPADO)
    {
        Fallo::Ocupado
    } else {
        Fallo::De(e.to_string())
    }
}

fn disco_de(raiz: &Path) -> DiscoPc {
    DiscoPc::nuevo(raiz).con_resumenes(pindesk_almacen::resumenes_para_disco(raiz))
}

/// **Se une al grupo de `codigo`** con el aparato que escucha en
/// `host:puerto`. Los chats se pasan despues, con [`vuelta_con`].
pub fn unirse(raiz: &Path, host: &str, puerto: u16, codigo: &str, mio: u16) -> Result<(), String> {
    super::grupo::identidad(raiz).map_err(|e| e.to_string())?;
    let flujo = red::conectar(host, puerto)?;
    let disco = DiscoPc::nuevo(raiz);
    let mut s = Sesion::conectar(
        flujo,
        &disco,
        true,
        Some(codigo),
        ahora_utc_ms,
        u32::from(mio),
        red::azar()?,
    )
    .map_err(|e| {
        if e.es_corte() {
            "el otro aparato no aceptó el código: comprueba que es el que enseña ahora".to_string()
        } else {
            e.to_string()
        }
    })?;
    let suyo = u16::try_from(s.puerto_del_otro)
        .ok()
        .filter(|p| *p > 0)
        .unwrap_or(puerto);
    super::grupo::apuntar(raiz, &s.otro.id, host, suyo);
    s.adios();
    Ok(())
}

/// **Una vuelta entera** con el aparato de `host:puerto`: sin preguntar, con
/// las tareas primero, los mensajes detras y los archivos al final. `ensenar`
/// se llama en cuanto las tareas, y luego los mensajes, estan iguales: se ven
/// sin esperar a los archivos.
#[allow(clippy::too_many_arguments)]
pub fn vuelta_con(
    raiz: &Path,
    host: &str,
    puerto: u16,
    mio: u16,
    alcance: &Alcance,
    manual: bool,
    progreso: &mut dyn FnMut(vuelta::Trabajo),
    ensenar: &(dyn Fn() + Send + Sync),
) -> Result<Resultado, Fallo> {
    let mut espera = turno::EsperaManual::nueva(ahora_utc_ms());
    loop {
        let r = una(raiz, host, puerto, mio, alcance, manual, progreso, ensenar);
        // Pulsada a mano, un «ocupado» se espera y se repite; la automatica
        // vuelve sola a los pocos segundos.
        if manual && matches!(r, Err(Fallo::Ocupado)) && espera.otra_vez(ahora_utc_ms()) {
            progreso(vuelta::Trabajo::solo(
                "El otro aparato está con otra sincronización: esperando…".into(),
            ));
            std::thread::sleep(Duration::from_millis(turno::CADA_MANUAL as u64));
            continue;
        }
        return r;
    }
}

#[allow(clippy::too_many_arguments)]
fn una(
    raiz: &Path,
    host: &str,
    puerto: u16,
    mio: u16,
    alcance: &Alcance,
    manual: bool,
    progreso: &mut dyn FnMut(vuelta::Trabajo),
    ensenar: &(dyn Fn() + Send + Sync),
) -> Result<Resultado, Fallo> {
    let inicio = Instant::now();
    let mut flujo = red::conectar(host, puerto).map_err(Fallo::De)?;
    let disco = disco_de(raiz);
    let capturas = CapturasDeLinux::nuevas(raiz);
    let nombre_del_chat = |c: &str| {
        disco
            .chats()
            .ok()
            .and_then(|l| l.into_iter().find(|x| x.id == c).map(|x| x.nombre))
            .unwrap_or_else(|| "…".into())
    };
    let ajustes = ajustes::cargar(&Ubicacion::Instalado {
        raiz: raiz.to_path_buf(),
    })
    .ok();
    let lo_mio_manda = ajustes.as_ref().is_some_and(|a| a.sincro.lo_mio_manda);
    // La vuelta a mano hace tambien la verificacion del dia: con la
    // automatica apagada no la haria nadie (Windows 0.25.44).
    let verifica_tambien_a_mano = ajustes.as_ref().is_some_and(|a| !a.sincro.automatica);
    let mut hecho = Hecho::default();
    let mut bytes = 0u64;
    let mut cortes = tras_corte::Cortes::default();
    let (v, otro, suyo) = loop {
        let mio = u32::from(mio);
        let nonce = red::azar().map_err(Fallo::De)?;
        let abierta = if manual {
            Sesion::conectar_a_mano(
                flujo,
                &disco,
                false,
                None,
                ahora_utc_ms,
                mio,
                nonce,
                &mut |t| progreso(vuelta::Trabajo::solo(t.to_string())),
            )
        } else {
            Sesion::conectar(flujo, &disco, false, None, ahora_utc_ms, mio, nonce)
        };
        let mut s = abierta.map_err(|e| {
            // Cortar en el saludo es lo que hace quien no descifra.
            if e.es_corte() {
                Fallo::De("no aceptó la conexión: ¿tiene el mismo código de grupo?".into())
            } else {
                fallo(e)
            }
        })?;
        s.con_galeria(&capturas);
        s.apartado = cortes.apartado.clone();
        s.de_uno_en_uno = cortes.hubo();
        // Lo que ya paso y no llego a cerrarse antes del corte (Android
        // 744455ab): la conexion siguiente sabe quien lo toco.
        s.pasados = cortes.pasados.clone();
        s.verifica_tambien_a_mano = verifica_tambien_a_mano;
        s.ceder_el_paso(!manual);
        s.al_hito = Some(Box::new(move |_| ensenar()));
        if lo_mio_manda {
            s.quien_manda(pindesk_sincro::mezcla::Mando::LoMioManda);
        }
        let otro = s.otro.clone();
        let suyo = u16::try_from(s.puerto_del_otro)
            .ok()
            .filter(|p| *p > 0)
            .unwrap_or(puerto);
        let r = match alcance {
            Alcance::Todo => vuelta::una(&mut s, None, &mut hecho, "", &ahora_utc_ms, progreso),
            Alcance::Solo(chats) => {
                vuelta::solo_estos(&mut s, chats, &mut hecho, "", &ahora_utc_ms, progreso)
            }
        };
        bytes += s.enviados() + s.recibidos();
        if r.is_err() {
            s.soltar();
        }
        let en_curso = s.en_curso.clone();
        let pasados = std::mem::take(&mut s.pasados);
        drop(s);
        match r {
            Ok(v) => break (v, otro, suyo),
            Err(e) if e.es_corte() => {
                cortes.pasados = pasados;
                let sigue = cortes
                    .apuntar(&en_curso)
                    .then(|| red::reconectar(host, puerto))
                    .flatten();
                let Some(f) = sigue else {
                    return Err(Fallo::De(tras_corte::en_palabras(
                        &en_curso,
                        &otro.nombre,
                        &nombre_del_chat,
                    )));
                };
                flujo = f;
            }
            Err(e) => return Err(fallo(e)),
        }
    };
    let mut avisos = vuelta::avisos_de_lo_hecho(&hecho);
    avisos.extend(v.avisos);
    avisos.extend(cortes.aviso(&otro.nombre, &nombre_del_chat));
    Ok(Resultado {
        puerto: suyo,
        texto: vuelta::contar_lo_hecho(&hecho, bytes, inicio.elapsed().as_secs_f64()),
        avisos,
        trajo: hecho.traidos > 0
            || hecho.fusionados > 0
            || hecho.archivos > 0
            || hecho.borrados > 0
            || hecho.capturas > 0
            || hecho.capturas_tiradas > 0,
        otro,
    })
}

// ------------------------------------------------------------- quien atiende

/// A quien se atendio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Atendido {
    /// Una sonda: alguien mira si este equipo esta. No cambia nada.
    Sonda,
    /// Un aparato (o una persona de un chat compartido), con los nombres de
    /// los archivos sueltos que dejo en «Enviados».
    Aparato {
        nombre: String,
        sueltos: Vec<String>,
    },
}

/// Los cuatro primeros bytes, sin sacarlos: dicen a quien se atiende. Pueden
/// no llegar juntos: se espera un poco a que esten.
fn mirar_cuatro(flujo: &TcpStream) -> std::io::Result<Option<[u8; 4]>> {
    let mut cuatro = [0u8; 4];
    let tope = Instant::now() + Duration::from_secs(1);
    loop {
        let n = flujo.peek(&mut cuatro)?;
        if n == 4 {
            return Ok(Some(cuatro));
        }
        if n == 0 || Instant::now() > tope {
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// Atiende una conexion entera. `empieza` se llama si no es una sonda;
/// `al_saludar`, con quien es y en que puerto escucha; `escribe`, con cada
/// cosa que el otro deja aqui.
pub fn atender(
    mut flujo: TcpStream,
    raiz: &Path,
    mio: u16,
    empieza: &dyn Fn(),
    al_saludar: &dyn Fn(&Aparato, &str, u16),
    escribe: impl Fn(Cambio) + Send + Sync + 'static,
) -> Result<Atendido, String> {
    let texto = |e: std::io::Error| e.to_string();
    let de = flujo.peer_addr().map_err(texto)?.ip();
    // Un socket `::` da las IPv4 como `::ffff:192.168.1.20`.
    let de = de.to_canonical().to_string();
    let _ = flujo.set_nodelay(true);
    flujo
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(texto)?;
    let cuatro = mirar_cuatro(&flujo).map_err(texto)?;
    let Some(cuatro) = cuatro else {
        return Err("se fue sin decir nada".into());
    };
    if &cuatro == pindesk_sincro::SONDA {
        flujo.read_exact(&mut [0u8; 4]).map_err(texto)?;
        flujo
            .write_all(pindesk_sincro::SONDA_RESPUESTA)
            .map_err(texto)?;
        return Ok(Atendido::Sonda);
    }
    empieza();
    // Largo: mientras el otro decide que sincronizar, aqui no llega nada.
    flujo
        .set_read_timeout(Some(Duration::from_millis(
            turno::ESPERA_DE_QUIEN_ATIENDE as u64,
        )))
        .map_err(texto)?;
    let disco = disco_de(raiz).con_avisos(escribe);
    let quien = RefCell::new(String::new());
    let sueltos = RefCell::new(Vec::new());
    let r = Respondedor {
        disco: &disco,
        estado: &|_| {},
        ahora: &ahora_utc_ms,
        mi_puerto: u32::from(mio),
        al_saludar: &|otro: &Aparato, puerto: u32| {
            *quien.borrow_mut() = otro.nombre.clone();
            al_saludar(otro, &de, u16::try_from(puerto).unwrap_or(0));
        },
        suelto: Some(&|otro: &Aparato| {
            Box::new(AEnviados {
                raiz: raiz.to_path_buf(),
                de: otro.id.clone(),
                llegados: &sueltos,
            }) as Box<dyn Recibe + '_>
        }),
    };
    // Se le puede cerrar si se queda quieto con una manual esperando aqui.
    let para_cerrar = flujo.try_clone().ok();
    let cerrar = move || {
        if let Some(f) = &para_cerrar {
            let _ = f.shutdown(std::net::Shutdown::Both);
        }
    };
    let nonce = red::azar()?;
    let hecho = if &cuatro == pindesk_sincro::canal::MAGIA_DE_PERSONA {
        turno::con_cierre(cerrar, || r.atender_persona(flujo, nonce))
    } else {
        let capturas = CapturasDeLinux::nuevas(raiz);
        // Quien dirige puede mandar varias cosas de seguido sin leer nada:
        // mientras aqui se escribe, se sigue leyendo (Windows 0.25.43,
        // Android 8668cdeb: dos aparatos que se mandan fotos a la vez ya no
        // se quedan esperando).
        let flujo =
            pindesk_sincro::lectura_por_delante::PorDelante::de_tcp(flujo).map_err(texto)?;
        turno::con_cierre(cerrar, || {
            r.atender_con_galeria(flujo, nonce, Some(&capturas))
        })
    };
    hecho.map_err(|e| e.to_string())?;
    let nombre = quien.take();
    let sueltos = sueltos.take();
    Ok(Atendido::Aparato { nombre, sueltos })
}

/// Un archivo suelto que manda otro aparato: al chat «Enviados», que es solo
/// de este equipo y no viaja.
struct AEnviados<'a> {
    raiz: PathBuf,
    de: String,
    llegados: &'a RefCell<Vec<String>>,
}

impl Recibe for AEnviados<'_> {
    fn aceptar(&mut self, _: &Suelto) -> Result<(), String> {
        Ok(())
    }

    fn guardar(&mut self, p: &Suelto, fichero: &Path) -> Result<Llegada, String> {
        let nombre = Path::new(&p.nombre)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| "archivo".into());
        let aparato = pindesk_proyecto::codigos::de_aparato(&self.de);
        let ahora = ahora_utc_ms();
        let ficha = pindesk_proyecto::enviados::asegurar(
            &self.raiz,
            turno::NOMBRE_ENVIADOS,
            ahora,
            &aparato,
        )
        .map_err(|e| e.to_string())?;
        crate::chat::adjuntar_como(&self.raiz, &ficha.id, fichero, &nombre)
            .map_err(|e| e.to_string())?;
        self.llegados.borrow_mut().push(nombre);
        Ok(Llegada {
            donde: Donde::ChatAbierto,
            chat: Some(ficha.nombre),
            solo_aqui: true,
        })
    }
}
