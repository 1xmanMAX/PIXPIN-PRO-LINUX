//! **La red**: llegar a `host:puerto`, escuchar, la sonda `PING`/`PONG` y las
//! redes de este equipo. Es `red.rs` del Mac con lo de Linux.
//!
//! IPv4 primero: Windows y Android escuchan en `0.0.0.0`.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::time::Duration;

use pindesk_sincro::baliza::Interfaz;

/// Lo que se espera a que el otro conteste al conectar.
const ESPERA_AL_CONECTAR: Duration = Duration::from_secs(8);
/// Y a que llegue algo una vez hablando: mientras el otro decide no llega
/// nada.
const ESPERA_AL_LEER: Duration = Duration::from_secs(120);

/// Las direcciones de `host:puerto`, IPv4 primero. Una IP escrita no pasa por
/// el DNS.
pub fn direcciones(host: &str, puerto: u16) -> Result<Vec<SocketAddr>, String> {
    let h = host.trim().trim_start_matches('[').trim_end_matches(']');
    if h.is_empty() {
        return Err("falta la dirección del otro aparato".into());
    }
    let mut v: Vec<SocketAddr> = match h.parse::<IpAddr>() {
        Ok(ip) => vec![SocketAddr::new(ip, puerto)],
        Err(_) => (h, puerto)
            .to_socket_addrs()
            .map_err(|e| format!("no se encuentra {h}: {e}"))?
            .collect(),
    };
    v.sort_by_key(SocketAddr::is_ipv6);
    v.dedup();
    Ok(v)
}

/// Conecta con `host:puerto`, ya sin Nagle (los mensajes del protocolo son
/// pequenos y van y vienen).
pub fn conectar(host: &str, puerto: u16) -> Result<TcpStream, String> {
    let mut ultimo = format!("no se llega a {host}");
    for d in direcciones(host, puerto)? {
        match TcpStream::connect_timeout(&d, ESPERA_AL_CONECTAR) {
            Ok(s) => {
                s.set_read_timeout(Some(ESPERA_AL_LEER))
                    .and_then(|()| s.set_nodelay(true))
                    .map_err(|e| e.to_string())?;
                return Ok(s);
            }
            Err(e) => ultimo = format!("no se llega a {host}: {e}"),
        }
    }
    Err(ultimo)
}

/// Otra vez con quien acaba de cortar: soltar la vuelta le lleva un momento.
pub fn reconectar(host: &str, puerto: u16) -> Option<TcpStream> {
    [700u64, 2_000].into_iter().find_map(|ms| {
        std::thread::sleep(Duration::from_millis(ms));
        conectar(host, puerto).ok()
    })
}

/// Escucha en `puerto` por IPv6 con IPv4 dentro y, si no hay IPv6, solo por
/// IPv4. Si esta tomado, en otro cualquiera (se anuncia ese).
pub fn escuchar(puerto: u16) -> std::io::Result<TcpListener> {
    TcpListener::bind(("::", puerto))
        .or_else(|_| TcpListener::bind(("0.0.0.0", puerto)))
        .or_else(|_| TcpListener::bind(("0.0.0.0", 0)))
}

/// Un `PING` y esperar el `PONG`, con topes cortos: si esta y contesta.
pub fn sondear(host: &str, puerto: u16) -> bool {
    let Ok(dirs) = direcciones(host, puerto) else {
        return false;
    };
    dirs.iter().any(|d| {
        let Ok(mut s) = TcpStream::connect_timeout(d, Duration::from_millis(1_200)) else {
            return false;
        };
        let _ = s.set_read_timeout(Some(Duration::from_millis(1_500)));
        let mut b = [0u8; 4];
        s.write_all(pindesk_sincro::SONDA).is_ok()
            && s.read_exact(&mut b).is_ok()
            && &b == pindesk_sincro::SONDA_RESPUESTA
    })
}

/// El azar de cada conexion. Sin azar del sistema no se habla: uno fijo
/// repetiria claves.
pub fn azar<const N: usize>() -> Result<[u8; N], String> {
    let mut b = [0u8; N];
    let mut f = std::fs::File::open("/dev/urandom").map_err(|e| e.to_string())?;
    f.read_exact(&mut b).map_err(|e| e.to_string())?;
    Ok(b)
}

/// Un numero uniforme por debajo de `n`, sin el sesgo del modulo.
pub fn azar_menor_que(n: usize) -> Result<usize, String> {
    let n = n as u32;
    let limite = u32::MAX - u32::MAX % n;
    loop {
        let v = u32::from_le_bytes(azar::<4>()?);
        if v < limite {
            return Ok((v % n) as usize);
        }
    }
}

/// Las tarjetas que no llevan a ningun aparato: los puentes de Docker, de
/// las maquinas virtuales y sus parejas.
fn es_de_mentira(nombre: &str) -> bool {
    ["docker", "br-", "veth", "virbr", "vmnet", "vboxnet", "lxc"]
        .iter()
        .any(|p| nombre.starts_with(p))
}

/// Las redes IPv4 de este equipo, la de salir a internet primero.
pub fn redes() -> Vec<Interfaz> {
    let mut v: Vec<Interfaz> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter(|i| !es_de_mentira(&i.name))
        .filter_map(|i| match i.addr {
            if_addrs::IfAddr::V4(a) if !a.ip.is_loopback() => Some(Interfaz {
                ip: a.ip,
                prefijo: a.prefixlen,
            }),
            _ => None,
        })
        .collect();
    let preferida = ip_de_salida();
    v.sort_by_key(|r| Some(r.ip) != preferida);
    v
}

/// La IP con que se sale (no manda nada: atar un UDP solo mira la tabla).
fn ip_de_salida() -> Option<Ipv4Addr> {
    let s = std::net::UdpSocket::bind(("0.0.0.0", 0)).ok()?;
    s.connect(("192.0.2.1", 9)).ok()?;
    match s.local_addr().ok()?.ip() {
        IpAddr::V4(ip) => Some(ip),
        IpAddr::V6(_) => None,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_ip_escritas_no_pasan_por_el_dns() {
        assert_eq!(
            direcciones("192.168.1.20", 47474).unwrap(),
            vec!["192.168.1.20:47474".parse().unwrap()]
        );
        assert!(direcciones("[::1]", 5).unwrap()[0].is_ipv6());
        assert!(direcciones("  ", 5).is_err());
    }

    #[test]
    fn caso_negativo_nadie_contesta_a_la_sonda() {
        // Un puerto que se acaba de soltar: nadie detras.
        let puerto = escuchar(0).unwrap().local_addr().unwrap().port();
        assert!(!sondear("127.0.0.1", puerto));
        assert!(es_de_mentira("docker0") && !es_de_mentira("enp3s0"));
    }

    #[test]
    fn con_el_puerto_tomado_se_escucha_en_otro() {
        let a = escuchar(0).unwrap();
        let p = a.local_addr().unwrap().port();
        let b = escuchar(p).unwrap();
        assert_ne!(b.local_addr().unwrap().port(), p);
    }

    #[test]
    fn el_azar_cae_por_debajo() {
        for _ in 0..200 {
            assert!(azar_menor_que(31).unwrap() < 31);
        }
    }
}
