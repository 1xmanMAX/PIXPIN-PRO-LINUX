//! **Un video que aun esta llegando de otro aparato** (Android
//! `fluidez/video/ArchivoQueLlega.kt`): lo que se puede ver ya, y leer un
//! archivo que crece. Sin Windows, para probarlo con archivos de verdad.
//!
//! La sincronizacion escribe el `.parte` a saltos y apunta los trozos
//! confirmados; aqui solo se leen los **bytes seguidos desde el principio**
//! (`pindesk_sincro::trozos::llegando_de`).
//!
//! **No todos se pueden ver a medias**: un MP4 lleva un indice (`moov`) sin el
//! que nadie sabe donde esta cada fotograma. Si va delante de la imagen, se
//! ve mientras llega; si va al final (lo normal en lo grabado por una camara
//! que no lo recoloca), hay que esperar al archivo entero. [`indice_de`] lo
//! mira en vez de probar suerte, y la ventana lo dice.

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Donde tiene el indice un video.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Indice {
    /// Delante, y ya llego entero: se puede ver mientras llega el resto.
    Delante,
    /// Detras de la imagen: hasta que llegue entero, no.
    Detras,
    /// Aun no se sabe (falta por llegar la cabecera).
    NoSeSabe,
    /// No es un MP4 (o esta roto): entero o nada.
    Otro,
}

/// **Donde esta el indice** de lo que hay en `f`, mirando solo los
/// `seguidos` primeros bytes. Recorre las cajas de arriba del MP4 (tamano y
/// nombre), sin leer su contenido.
pub fn indice_de<F: Read + Seek>(f: &mut F, seguidos: u64) -> io::Result<Indice> {
    let mut donde = 0u64;
    let mut primera = true;
    loop {
        if donde + 16 > seguidos {
            return Ok(Indice::NoSeSabe);
        }
        let mut c = [0u8; 16];
        f.seek(SeekFrom::Start(donde))?;
        f.read_exact(&mut c)?;
        let corto = u64::from(u32::from_be_bytes([c[0], c[1], c[2], c[3]]));
        let largo = match corto {
            // «Hasta el final del archivo».
            0 => u64::MAX,
            1 => c[8..16].iter().fold(0u64, |n, b| (n << 8) | u64::from(*b)),
            n => n,
        };
        if largo < 8 {
            return Ok(Indice::Otro);
        }
        let caja = &c[4..8];
        if primera
            && !matches!(
                caja,
                b"ftyp" | b"moov" | b"wide" | b"free" | b"skip" | b"mdat"
            )
        {
            return Ok(Indice::Otro);
        }
        primera = false;
        match caja {
            b"moov" => {
                return Ok(if donde.saturating_add(largo) <= seguidos {
                    Indice::Delante
                } else {
                    Indice::NoSeSabe
                });
            }
            b"mdat" => return Ok(Indice::Detras),
            _ => donde = donde.saturating_add(largo),
        }
    }
}

/// **Un archivo que crece**, para un reproductor: lo que ya llego se lee al
/// momento y lo que falta se espera, mientras siga llegando.
pub struct ArchivoQueCrece {
    archivo: Mutex<File>,
    total: u64,
    /// Los bytes seguidos que ya son buenos; `None`: ahora no se sabe.
    seguidos: Box<dyn Fn() -> Option<u64> + Send + Sync>,
    /// Que se deje de esperar (se cerro la ventana).
    parar: AtomicBool,
    paciencia: Duration,
}

/// Cada cuanto se mira si llego mas.
const PASO: Duration = Duration::from_millis(60);
/// Lo que se espera sin que llegue ni un byte antes de darlo por cortado (el
/// de Android).
pub const PACIENCIA: Duration = Duration::from_secs(20);

impl ArchivoQueCrece {
    /// Abre `parte` (que otro esta escribiendo y al acabar renombra: abierto
    /// asi, Windows deja las dos cosas), de `total` bytes al final.
    pub fn abrir(
        parte: &Path,
        total: u64,
        paciencia: Duration,
        seguidos: impl Fn() -> Option<u64> + Send + Sync + 'static,
    ) -> io::Result<ArchivoQueCrece> {
        Ok(ArchivoQueCrece {
            archivo: Mutex::new(File::open(parte)?),
            total,
            seguidos: Box::new(seguidos),
            parar: AtomicBool::new(false),
            paciencia,
        })
    }

    pub fn total(&self) -> u64 {
        self.total
    }

    /// Que las lecturas que esperan fallen ya.
    pub fn parar(&self) {
        self.parar.store(true, Ordering::SeqCst);
    }

    /// **Lee desde `donde`** lo que quepa en `b` de lo que ya llego (al menos
    /// un byte), esperando si hace falta. `0`: es el final. Falla si se para
    /// o si deja de llegar durante toda la paciencia.
    pub fn leer(&self, donde: u64, b: &mut [u8]) -> io::Result<usize> {
        if b.is_empty() || donde >= self.total {
            return Ok(0);
        }
        let mut desde = Instant::now();
        let mut antes = None;
        loop {
            if self.parar.load(Ordering::SeqCst) {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let hay = (self.seguidos)().map(|n| n.min(self.total));
            if let Some(hay) = hay.filter(|h| *h > donde) {
                let cuanto = (hay - donde).min(b.len() as u64) as usize;
                let mut f = self.archivo.lock().unwrap_or_else(|e| e.into_inner());
                f.seek(SeekFrom::Start(donde))?;
                return f.read(&mut b[..cuanto]);
            }
            if hay.is_some() && hay != antes {
                antes = hay;
                desde = Instant::now();
            }
            if desde.elapsed() >= self.paciencia {
                return Err(io::ErrorKind::TimedOut.into());
            }
            std::thread::sleep(PASO.min(self.paciencia));
        }
    }
}

/// Lo que ensena la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paso {
    /// Entero en su sitio: se abre como cualquiera.
    Entero,
    /// Llega y ya se puede ver.
    SeVeYa,
    /// Llega, pero hasta el final no se puede ver.
    AlFinal,
    /// Llega y aun no se sabe si se podra ver antes.
    Llegando,
    /// No hay nada: ni entero ni a medias.
    Nada,
}

/// **Que hacer ahora**: `entero`, si ya esta en su sitio; `indice`, el de lo
/// que va llegando (`None`: no llega nada); `fallo`, si ya se probo a verlo a
/// medias y el reproductor no pudo (no se vuelve a probar).
pub fn paso(entero: bool, indice: Option<Indice>, fallo: bool) -> Paso {
    match (entero, indice) {
        (true, _) => Paso::Entero,
        (false, None) => Paso::Nada,
        (false, Some(Indice::Delante)) if !fallo => Paso::SeVeYa,
        (false, Some(Indice::NoSeSabe)) if !fallo => Paso::Llegando,
        (false, Some(_)) => Paso::AlFinal,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::io::{Cursor, Write};
    use std::sync::Arc;
    use std::sync::atomic::AtomicU64;

    fn caja(nombre: &[u8; 4], dentro: usize) -> Vec<u8> {
        let mut v = ((dentro + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(nombre);
        v.resize(dentro + 8, 7);
        v
    }

    fn indice(cajas: &[Vec<u8>], seguidos: usize) -> Indice {
        let v = cajas.concat();
        let n = seguidos.min(v.len()) as u64;
        indice_de(&mut Cursor::new(v), n).unwrap()
    }

    #[test]
    fn el_indice_delante_se_ve_ya_y_detras_no() {
        let delante = [caja(b"ftyp", 16), caja(b"moov", 100), caja(b"mdat", 5000)];
        // Con el indice a medias, aun no se sabe; entero, se ve.
        assert_eq!(indice(&delante, 10), Indice::NoSeSabe);
        assert_eq!(indice(&delante, 24 + 60), Indice::NoSeSabe);
        assert_eq!(indice(&delante, 24 + 108), Indice::Delante);
        let detras = [caja(b"ftyp", 16), caja(b"mdat", 5000), caja(b"moov", 100)];
        assert_eq!(indice(&detras, 60), Indice::Detras);
        // Entero en bytes pero sin renombrar: sigue siendo «detras».
        assert_eq!(indice(&detras, usize::MAX), Indice::Detras);
        // Con una caja de relleno por medio y una de 64 bits.
        let mut larga = 1u32.to_be_bytes().to_vec();
        larga.extend_from_slice(b"free");
        larga.extend_from_slice(&40u64.to_be_bytes());
        larga.resize(40, 0);
        let con_relleno = [
            caja(b"ftyp", 16),
            larga,
            caja(b"moov", 30),
            caja(b"mdat", 50),
        ];
        assert_eq!(indice(&con_relleno, usize::MAX), Indice::Delante);
    }

    #[test]
    fn lo_que_no_es_un_mp4_o_esta_roto_no_se_prueba() {
        let mkv = [vec![0x1A, 0x45, 0xDF, 0xA3], vec![1; 60]];
        assert_eq!(indice(&mkv, usize::MAX), Indice::Otro);
        // Un tamano imposible no da vueltas para siempre.
        let roto = [
            caja(b"ftyp", 16),
            vec![0, 0, 0, 3, b'f', b'r', b'e', b'e'],
            vec![0; 40],
        ];
        assert_eq!(indice(&roto, usize::MAX), Indice::Otro);
        assert_eq!(indice(&[Vec::new()], 0), Indice::NoSeSabe);
    }

    fn carpeta(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("pindesk-llega-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn se_lee_mientras_llega_y_al_renombrarse_sigue() {
        let d = carpeta("crece");
        let (parte, final_) = (d.join("v.parte"), d.join("v.mp4"));
        let todo: Vec<u8> = (0..60_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(&parte, vec![0; todo.len()]).unwrap();
        let llegados = Arc::new(AtomicU64::new(0));
        let mira = Arc::clone(&llegados);
        let a = ArchivoQueCrece::abrir(&parte, todo.len() as u64, PACIENCIA, move || {
            Some(mira.load(Ordering::SeqCst))
        })
        .unwrap();
        let (p2, f2, t2) = (parte.clone(), final_.clone(), todo.clone());
        let escritor = std::thread::spawn(move || {
            let mut f = std::fs::OpenOptions::new().write(true).open(&p2).unwrap();
            for (i, t) in t2.chunks(10_000).enumerate() {
                std::thread::sleep(Duration::from_millis(30));
                f.seek(SeekFrom::Start(i as u64 * 10_000)).unwrap();
                f.write_all(t).unwrap();
                f.flush().unwrap();
                llegados.fetch_add(t.len() as u64, Ordering::SeqCst);
            }
            drop(f);
            // Lo que hace la sincronizacion al acabar, con el lector abierto.
            std::fs::rename(&p2, &f2).unwrap();
        });
        let mut leido = Vec::new();
        let mut b = vec![0u8; 7_000];
        loop {
            let n = a.leer(leido.len() as u64, &mut b).unwrap();
            if n == 0 {
                break;
            }
            leido.extend_from_slice(&b[..n]);
        }
        escritor.join().unwrap();
        assert_eq!(leido, todo, "nunca se leen los huecos del .parte");
        assert_eq!(a.leer(3, &mut b[..4]).unwrap(), 4);
        assert_eq!(b[..4], todo[3..7]);
        assert_eq!(a.leer(todo.len() as u64 + 9, &mut b).unwrap(), 0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn si_deja_de_llegar_falla_y_parar_no_espera() {
        let d = carpeta("corta");
        let parte = d.join("v.parte");
        std::fs::write(&parte, vec![1; 100]).unwrap();
        let corto = Duration::from_millis(80);
        let a = ArchivoQueCrece::abrir(&parte, 100, corto, || Some(10)).unwrap();
        let mut b = [0u8; 50];
        assert_eq!(a.leer(0, &mut b).unwrap(), 10, "solo lo confirmado");
        let e = a.leer(10, &mut b).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::TimedOut);
        // Lo que ya no se sabe tampoco se inventa.
        let a = ArchivoQueCrece::abrir(&parte, 100, corto, || None).unwrap();
        assert!(a.leer(0, &mut b).is_err());
        let a = Arc::new(ArchivoQueCrece::abrir(&parte, 100, PACIENCIA, || Some(0)).unwrap());
        let otro = Arc::clone(&a);
        let h = std::thread::spawn(move || otro.leer(0, &mut [0; 5]).unwrap_err().kind());
        std::thread::sleep(Duration::from_millis(50));
        let t0 = Instant::now();
        a.parar();
        assert_eq!(h.join().unwrap(), io::ErrorKind::Interrupted);
        assert!(t0.elapsed() < Duration::from_secs(2));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn que_se_ensena_en_cada_momento() {
        assert_eq!(paso(true, None, false), Paso::Entero);
        assert_eq!(paso(true, Some(Indice::Detras), true), Paso::Entero);
        assert_eq!(paso(false, Some(Indice::Delante), false), Paso::SeVeYa);
        // El reproductor no pudo: no se insiste, se espera al final.
        assert_eq!(paso(false, Some(Indice::Delante), true), Paso::AlFinal);
        assert_eq!(paso(false, Some(Indice::Detras), false), Paso::AlFinal);
        assert_eq!(paso(false, Some(Indice::Otro), false), Paso::AlFinal);
        assert_eq!(paso(false, Some(Indice::NoSeSabe), false), Paso::Llegando);
        assert_eq!(paso(false, None, false), Paso::Nada);
    }
}
