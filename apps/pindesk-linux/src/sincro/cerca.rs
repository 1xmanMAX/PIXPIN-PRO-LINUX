//! **Encontrarse en la red local**, por dos caminos a la vez porque muchas
//! Wi-Fi filtran uno u otro:
//!
//! - **mDNS** ([`Mdns`]): se anuncia `_pindesk._tcp` (y `_pixpin._tcp`, el de
//!   antes) con el TXT `g`/`id`/`l`/`n`, y se buscan los dos. Convive con
//!   Avahi: el puerto 5353 se comparte.
//! - **La baliza** ([`baliza`]): un datagrama UDP firmado con la clave del
//!   grupo, por difusion y multidifusion (47475). Contesta tambien a quien se
//!   une con el codigo.
//!
//! Aqui solo se dice donde esta cada uno; si de verdad contesta lo dice la
//! sonda.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use pindesk_sincro::{baliza as b, emparejar};
use pindesk_sistema::entorno::ahora_utc_ms;

use super::red;

const TIPOS: [&str; 2] = ["_pindesk._tcp.local.", "_pixpin._tcp.local."];

/// Un aparato visto en la red.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visto {
    pub id: String,
    pub nombre: String,
    /// La etiqueta de su grupo (vacia si no la dice).
    pub grupo: String,
    pub host: String,
    pub puerto: u16,
}

/// Lo que este equipo dice de si mismo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Yo {
    pub id: String,
    pub nombre: String,
    pub letra: String,
    pub grupo: String,
    pub puerto: u16,
}

/// Una etiqueta DNS mide como mucho 63 bytes: se recorta sin partir una letra.
fn recortar(nombre: &str) -> &str {
    let mut corte = nombre.len().min(63);
    while !nombre.is_char_boundary(corte) {
        corte -= 1;
    }
    &nombre[..corte]
}

/// El anuncio y la busqueda por mDNS mientras viva.
pub struct Mdns {
    demonio: ServiceDaemon,
}

impl Mdns {
    /// Busca siempre; se anuncia si hay `yo` (sin grupo nadie sabria que
    /// hacer con el). `al_ver` se llama desde los hilos de la busqueda.
    pub fn encender(
        yo: Option<&Yo>,
        al_ver: Arc<dyn Fn(Visto) + Send + Sync>,
    ) -> Result<Mdns, String> {
        let demonio = ServiceDaemon::new().map_err(|e| e.to_string())?;
        for tipo in TIPOS {
            if let Some(yo) = yo {
                let corto: String = yo.nombre.chars().take(40).collect();
                let txt = [
                    ("g", yo.grupo.as_str()),
                    ("id", yo.id.as_str()),
                    ("l", yo.letra.as_str()),
                    ("n", corto.as_str()),
                ];
                let instancia = format!("PinDesk {}", yo.nombre);
                // Un nombre de maquina solo suyo: con el del equipo se
                // pelearia con el que ya anuncia Avahi.
                let maquina = format!(
                    "pindesk-{}.local.",
                    yo.id
                        .chars()
                        .filter(char::is_ascii_alphanumeric)
                        .take(16)
                        .collect::<String>()
                        .to_lowercase()
                );
                let info = ServiceInfo::new(
                    tipo,
                    recortar(&instancia),
                    &maquina,
                    "",
                    yo.puerto,
                    &txt[..],
                )
                .map_err(|e| e.to_string())?
                .enable_addr_auto();
                demonio.register(info).map_err(|e| e.to_string())?;
            }
            let llegan = demonio.browse(tipo).map_err(|e| e.to_string())?;
            let al_ver = al_ver.clone();
            std::thread::Builder::new()
                .name("sincro-mdns".into())
                .spawn(move || {
                    // Acaba solo: al apagar el demonio se cierra el canal.
                    while let Ok(e) = llegan.recv() {
                        if let ServiceEvent::ServiceResolved(s) = e
                            && let Some(v) = visto_de(&s)
                        {
                            al_ver(v);
                        }
                    }
                })
                .map_err(|e| e.to_string())?;
        }
        Ok(Mdns { demonio })
    }
}

impl Drop for Mdns {
    fn drop(&mut self) {
        // Con su despedida: los demas dejan de verlo al momento.
        let _ = self.demonio.shutdown();
    }
}

fn visto_de(s: &mdns_sd::ResolvedService) -> Option<Visto> {
    let dato = |k: &str| {
        s.get_property_val_str(k)
            .map(str::to_string)
            .unwrap_or_default()
    };
    let mut ips: Vec<Ipv4Addr> = s.get_addresses_v4().into_iter().collect();
    // Con varias, la que cae en una red nuestra.
    let redes = red::redes();
    ips.sort_by_key(|ip| (!redes.iter().any(|r| r.contiene(*ip)), *ip));
    let host = ips.first()?.to_string();
    let id = dato("id");
    (!id.is_empty() && s.get_port() > 0).then(|| Visto {
        nombre: dato("n"),
        grupo: dato("g"),
        host,
        puerto: s.get_port(),
        id,
    })
}

// ------------------------------------------------------------- la baliza

/// Cada cuanto se manda sin que nadie pregunte.
const CADA: Duration = Duration::from_millis(b::CADA_EN_REPOSO_MS);

/// **Oye y manda balizas** mientras `sigue`. Bloquea: va en su hilo, dormido
/// en el socket. Para acabar antes, [`despertar`] tras cambiar `sigue`.
pub fn baliza(
    clave: [u8; 32],
    yo: &Yo,
    conocidas: &dyn Fn() -> Vec<Ipv4Addr>,
    sigue: &dyn Fn() -> bool,
    al_oir: &dyn Fn(Visto),
) {
    let mut redes = red::redes();
    let mut oyente = None;
    let mut oidas = b::Oidas::default();
    let mut secuencia = 0u32;
    let mut ultima: Option<Instant> = None;
    let mut buf = [0u8; b::TOPE];
    while sigue() {
        // La Wi-Fi puede cambiar: se apunta a la multidifusion de la nueva.
        let ahora_redes = red::redes();
        if oyente.is_none() || ahora_redes != redes {
            redes = ahora_redes;
            drop(oyente.take());
            oyente = b::Oyente::abrir(b::PUERTO_BALIZA, &redes).ok();
        }
        let Some(o) = &oyente else {
            // Otro programa tiene el puerto: queda mDNS y la direccion de
            // siempre. Se vuelve a mirar de tarde en tarde.
            std::thread::sleep(Duration::from_secs(5));
            continue;
        };
        let mut mandar = |a: &[Ipv4Addr], puertos: &[u16]| {
            secuencia = secuencia.wrapping_add(1);
            let p = b::Baliza {
                etiqueta: b::etiqueta_cruda(&clave),
                id: yo.id.clone(),
                puerto: yo.puerto,
                reloj: ahora_utc_ms(),
                secuencia,
                banderas: 0,
                grabacion: String::new(),
                ms_actual: 0,
            }
            .escribir(&clave);
            for puerto in puertos {
                o.mandar(&p, a, *puerto);
            }
        };
        if ultima.is_none_or(|t| t.elapsed() >= CADA) {
            ultima = Some(Instant::now());
            let mut a = emparejar::destinos(&redes, 0);
            a.extend(conocidas());
            mandar(&a, &[b::PUERTO_BALIZA]);
        }
        let falta = ultima.map_or(CADA, |t| CADA.saturating_sub(t.elapsed()));
        let _ = o.esperar(falta);
        let Ok(Some((n, SocketAddr::V4(de)))) = o.oir(&mut buf) else {
            continue;
        };
        let Ok(oida) = b::Baliza::leer(&buf[..n], &clave) else {
            continue;
        };
        if oida.id == yo.id || oida.id.is_empty() || !oidas.admitir(&oida, ahora_utc_ms()) {
            continue;
        }
        if oida.pregunta() {
            // A quien busca al grupo con el codigo, al momento; tambien al
            // puerto del que salio, si no pudo usar el de siempre.
            let mut puertos = vec![b::PUERTO_BALIZA];
            if de.port() != b::PUERTO_BALIZA {
                puertos.push(de.port());
            }
            mandar(&[*de.ip()], &puertos);
        }
        al_oir(Visto {
            id: oida.id,
            nombre: String::new(),
            grupo: yo.grupo.clone(),
            host: de.ip().to_string(),
            puerto: if oida.puerto == 0 {
                pindesk_sincro::PUERTO
            } else {
                oida.puerto
            },
        });
    }
}

/// Saca de su espera a [`baliza`] (para que mire si `sigue`).
pub fn despertar() {
    if let Ok(s) = std::net::UdpSocket::bind(("127.0.0.1", 0)) {
        let _ = s.send_to(b"!", (Ipv4Addr::LOCALHOST, b::PUERTO_BALIZA));
    }
}

/// **Pregunta por el grupo de `clave`** hasta `fin`, una vez por segundo y, a
/// los cuatro, a cada direccion de la red (Wi-Fi que filtra la difusion).
/// Devuelve al primero que conteste, o nada si `basta` dice que ya.
pub fn preguntar(
    clave: &[u8; 32],
    yo: &str,
    puerto: u16,
    fin: Instant,
    basta: &dyn Fn() -> bool,
) -> Option<emparejar::Encontrado> {
    let redes = red::redes();
    let o = b::Oyente::abrir(b::PUERTO_BALIZA, &redes)
        .or_else(|_| b::Oyente::abrir(0, &redes))
        .ok()?;
    let cada = Duration::from_millis(emparejar::CADA_PREGUNTA_MS as u64);
    let mut vuelta = 0u32;
    let mut ultima: Option<Instant> = None;
    let mut buf = [0u8; b::TOPE];
    while Instant::now() < fin && !basta() {
        if ultima.is_none_or(|t| t.elapsed() >= cada) {
            ultima = Some(Instant::now());
            let p = emparejar::pregunta(clave, yo, puerto, ahora_utc_ms(), vuelta + 1);
            o.mandar(&p, &emparejar::destinos(&redes, vuelta), b::PUERTO_BALIZA);
            vuelta += 1;
        }
        if let Ok(Some((n, de))) = o.oir(&mut buf)
            && let IpAddr::V4(ip) = de.ip()
            && let Some(e) = emparejar::respuesta(&buf[..n], ip, clave, yo)
        {
            return Some(e);
        }
    }
    None
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_nombre_se_recorta_sin_partir_una_letra() {
        assert_eq!(recortar("PinDesk Casa"), "PinDesk Casa");
        let largo = "ñ".repeat(40);
        let r = recortar(&largo);
        assert!(r.len() <= 63 && largo.starts_with(r));
    }
}
