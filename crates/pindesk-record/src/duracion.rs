//! **Lo que dura un MP4**, leido de su indice (`moov` → `mvhd`) sin abrir el
//! video: es lo que se apunta en el mensaje (`duracionMs`) al mandar un video
//! corto. Puro: salta de caja en caja, no lee el archivo entero.

use std::io::{Read, Seek, SeekFrom};

/// Los milisegundos que dura, o `None` si no es un MP4 o no lo dice.
pub fn de_mp4(f: &mut (impl Read + Seek)) -> Option<i64> {
    let fin = f.seek(SeekFrom::End(0)).ok()?;
    let (moov, moov_fin) = caja(f, 0, fin, b"moov")?;
    let (mvhd, _) = caja(f, moov, moov_fin, b"mvhd")?;
    f.seek(SeekFrom::Start(mvhd)).ok()?;
    let mut c = [0u8; 32];
    f.read_exact(&mut c).ok()?;
    let n32 = |i: usize| u32::from_be_bytes([c[i], c[i + 1], c[i + 2], c[i + 3]]);
    // La version 1 lleva las fechas y la duracion en 64 bits.
    let (escala, duracion) = if c[0] == 1 {
        (n32(20), (u64::from(n32(24)) << 32) | u64::from(n32(28)))
    } else {
        (n32(12), u64::from(n32(16)))
    };
    if escala == 0 || duracion == 0 {
        return None;
    }
    i64::try_from(u128::from(duracion) * 1000 / u128::from(escala)).ok()
}

/// Donde empieza y acaba el contenido de la primera caja `tipo` entre `desde`
/// y `hasta`.
fn caja(f: &mut (impl Read + Seek), desde: u64, hasta: u64, tipo: &[u8; 4]) -> Option<(u64, u64)> {
    let mut en = desde;
    // Un tope: un archivo roto no deja dando vueltas.
    for _ in 0..4_096 {
        if en + 8 > hasta {
            return None;
        }
        f.seek(SeekFrom::Start(en)).ok()?;
        let mut c = [0u8; 16];
        f.read_exact(&mut c[..8]).ok()?;
        let corto = u64::from(u32::from_be_bytes([c[0], c[1], c[2], c[3]]));
        let (cabeza, largo) = match corto {
            0 => (8, hasta - en),
            1 => {
                f.read_exact(&mut c[8..]).ok()?;
                let mut b = [0u8; 8];
                b.copy_from_slice(&c[8..]);
                (16, u64::from_be_bytes(b))
            }
            n => (8, n),
        };
        if largo < cabeza {
            return None;
        }
        let acaba = en.checked_add(largo)?;
        if &c[4..8] == tipo {
            return Some((en + cabeza, acaba.min(hasta)));
        }
        en = acaba;
    }
    None
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::io::Cursor;

    fn hacer(tipo: &[u8; 4], dentro: &[u8]) -> Vec<u8> {
        let mut v = ((dentro.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend(tipo);
        v.extend(dentro);
        v
    }

    fn mvhd(version: u8, escala: u32, dura: u64) -> Vec<u8> {
        let mut v = vec![version, 0, 0, 0];
        if version == 1 {
            v.extend([0; 16]);
            v.extend(escala.to_be_bytes());
            v.extend(dura.to_be_bytes());
        } else {
            v.extend([0; 8]);
            v.extend(escala.to_be_bytes());
            v.extend((dura as u32).to_be_bytes());
        }
        v.extend([0; 60]);
        hacer(b"mvhd", &v)
    }

    #[test]
    fn se_lee_del_indice_este_delante_o_detras() {
        for version in [0, 1] {
            let moov = hacer(b"moov", &mvhd(version, 600, 7_500));
            let mdat = hacer(b"mdat", &[9; 1000]);
            let delante = [hacer(b"ftyp", b"isom"), moov.clone(), mdat.clone()].concat();
            let detras = [hacer(b"ftyp", b"isom"), mdat, moov].concat();
            assert_eq!(de_mp4(&mut Cursor::new(delante)), Some(12_500));
            assert_eq!(de_mp4(&mut Cursor::new(detras)), Some(12_500));
        }
    }

    #[test]
    fn lo_que_no_es_un_mp4_no_dice_nada() {
        assert_eq!(de_mp4(&mut Cursor::new(b"hola".to_vec())), None);
        assert_eq!(de_mp4(&mut Cursor::new(vec![0u8; 64])), None);
        assert_eq!(de_mp4(&mut Cursor::new(vec![255u8; 64])), None);
        let sin_escala = hacer(b"moov", &mvhd(0, 0, 10));
        assert_eq!(de_mp4(&mut Cursor::new(sin_escala)), None);
    }
}
