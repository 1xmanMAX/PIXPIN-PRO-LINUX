//! **Quitar lo que una foto cuenta de quien la hizo** antes de publicarla:
//! el sitio (GPS), el aparato, las fechas, la miniatura de antes de recortar,
//! los comentarios. Puro, y **sin recomprimir**: los pixeles son los mismos
//! bytes.
//!
//! Se queda lo que hace falta para verla igual: el perfil de color y la
//! orientacion, que si hacia falta se escribe otra vez, sola, en un EXIF
//! nuevo. Lo que no se reconoce no pasa: va por lista de lo que se queda, no
//! de lo que se quita, y una imagen que no se entiende entera da
//! [`NoSeLimpia`].

/// La imagen no se entiende: no se sabe que lleva dentro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoSeLimpia;

const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

fn extension(nombre: &str) -> String {
    nombre
        .rsplit_once('.')
        .map(|(_, e)| e.trim().to_lowercase())
        .unwrap_or_default()
}

/// **`b` sin sus metadatos** si es una foto (por lo que es, no por como se
/// llama); `None` si no lo es y no hay nada que quitar aqui. Con nombre de
/// foto y sin serlo, [`NoSeLimpia`].
pub fn limpiar(nombre: &str, b: &[u8]) -> Result<Option<Vec<u8>>, NoSeLimpia> {
    let limpio = if b.starts_with(&[0xFF, 0xD8]) {
        jpeg(b)
    } else if b.starts_with(PNG) {
        png(b)
    } else if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") {
        webp(b)
    } else if matches!(extension(nombre).as_str(), "jpg" | "jpeg" | "png" | "webp") {
        None
    } else {
        return Ok(None);
    };
    limpio.map(Some).ok_or(NoSeLimpia)
}

/// **Si un archivo asi puede llevar dentro** el nombre del autor, rutas del
/// PC, fechas o una ubicacion que PinDesk no sabe quitar: se avisa.
pub fn puede_delatar(nombre: &str) -> bool {
    matches!(
        extension(nombre).as_str(),
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "odp"
            | "dwg" | "dxf" | "ifc" | "rvt"
            // Llevan fotos u otros archivos dentro, tal cual.
            | "pindesk" | "excalidraw" | "html" | "htm"
            | "mp3" | "m4a" | "aac" | "ogg" | "opus" | "wav" | "flac"
            | "mp4" | "m4v" | "mov" | "mkv" | "webm" | "avi" | "3gp"
    )
}

fn be32(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_be_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?) as usize)
}

fn le32(b: &[u8], i: usize) -> Option<usize> {
    Some(u32::from_le_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?) as usize)
}

/// La orientacion (2 a 8) de un bloque TIFF, el de dentro del EXIF. `None`:
/// la normal, o no la dice.
fn orientacion(tiff: &[u8]) -> Option<u16> {
    let al_reves = match tiff.get(..4)? {
        [b'I', b'I', 42, 0] => true,
        [b'M', b'M', 0, 42] => false,
        _ => return None,
    };
    let n16 = |i: usize| -> Option<u16> {
        let v: [u8; 2] = tiff.get(i..i.checked_add(2)?)?.try_into().ok()?;
        Some(if al_reves {
            u16::from_le_bytes(v)
        } else {
            u16::from_be_bytes(v)
        })
    };
    let ifd = if al_reves {
        le32(tiff, 4)?
    } else {
        be32(tiff, 4)?
    };
    (0..usize::from(n16(ifd)?)).find_map(|k| {
        let e = ifd.checked_add(2 + k * 12)?;
        (n16(e)? == 0x0112)
            .then(|| n16(e + 8))
            .flatten()
            .filter(|o| (2..=8).contains(o))
    })
}

/// Un bloque TIFF con la orientacion y nada mas.
fn tiff_con(o: u16) -> Vec<u8> {
    let mut v = b"MM\0\x2A\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01".to_vec();
    v.extend(o.to_be_bytes());
    v.extend([0; 6]);
    v
}

fn jpeg(b: &[u8]) -> Option<Vec<u8>> {
    let mut hecho = vec![0xFF, 0xD8];
    let mut gira = None;
    let mut resto: Vec<u8> = Vec::with_capacity(b.len());
    let mut con_imagen = false;
    let mut i = 2;
    loop {
        if *b.get(i)? != 0xFF {
            return None;
        }
        // Se puede rellenar con FF antes de una marca.
        while *b.get(i + 1)? == 0xFF {
            i += 1;
        }
        let marca = b[i + 1];
        if marca == 0xD9 {
            // Lo de detras del final (el video de una foto con movimiento,
            // otra foto) no es de la imagen.
            break;
        }
        let largo = usize::from(u16::from_be_bytes([*b.get(i + 2)?, *b.get(i + 3)?]));
        let fin = i + 2 + largo;
        let dentro = b.get(i + 4..fin)?;
        match marca {
            // JFIF, sin su miniatura.
            0xE0 if dentro.starts_with(b"JFIF\0") => {
                hecho.extend([0xFF, 0xE0, 0, 16]);
                hecho.extend(dentro.get(..12)?);
                hecho.extend([0, 0]);
            }
            0xE1 if dentro.starts_with(b"Exif\0") => {
                gira = gira.or_else(|| orientacion(dentro.get(6..)?));
            }
            // El perfil de color, y si los colores son YCbCr o CMYK.
            0xE2 if dentro.starts_with(b"ICC_PROFILE\0") => resto.extend(&b[i..fin]),
            0xEE if dentro.starts_with(b"Adobe") => resto.extend(&b[i..fin]),
            // Lo demas de las aplicaciones y los comentarios.
            0xE0..=0xEF | 0xFE => {}
            // Los cuadros, las tablas y los reinicios.
            0xC0..=0xCF | 0xDB..=0xDF => resto.extend(&b[i..fin]),
            0xDA => {
                con_imagen = true;
                // Lo comprimido llega hasta la marca siguiente.
                let mut k = fin;
                while k < b.len() {
                    if b[k] == 0xFF && !matches!(b.get(k + 1), Some(0 | 0xD0..=0xD7 | 0xFF)) {
                        break;
                    }
                    k += 1;
                }
                resto.extend(&b[i..k]);
                if k + 1 >= b.len() {
                    // Cortada sin su final: se le pone.
                    break;
                }
                i = k;
                continue;
            }
            _ => return None,
        }
        i = fin;
    }
    if !con_imagen {
        return None;
    }
    if let Some(o) = gira {
        let t = tiff_con(o);
        hecho.extend([0xFF, 0xE1]);
        hecho.extend((2 + 6 + t.len() as u16).to_be_bytes());
        hecho.extend(b"Exif\0\0");
        hecho.extend(t);
    }
    hecho.extend(resto);
    hecho.extend([0xFF, 0xD9]);
    Some(hecho)
}

/// La suma de un trozo de PNG.
fn crc(b: &[u8]) -> u32 {
    !b.iter().fold(!0u32, |c, x| {
        (0..8).fold(c ^ u32::from(*x), |c, _| {
            (c >> 1) ^ if c & 1 == 1 { 0xEDB8_8320 } else { 0 }
        })
    })
}

fn png(b: &[u8]) -> Option<Vec<u8>> {
    const SE_QUEDAN: [&[u8; 4]; 18] = [
        b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"gAMA", b"cHRM", b"sRGB", b"iCCP", b"sBIT",
        b"bKGD", b"pHYs", b"cICP", b"mDCV", b"cLLI", b"acTL", b"fcTL", b"fdAT",
    ];
    // Donde esta puede ir detras de la imagen: se busca antes.
    let mut trozos = Vec::new();
    let mut gira = None;
    let mut i = PNG.len();
    loop {
        let largo = be32(b, i)?;
        let tipo: &[u8; 4] = b.get(i + 4..i + 8)?.try_into().ok()?;
        let fin = (i + 12).checked_add(largo)?;
        let trozo = b.get(i..fin)?;
        if tipo == b"eXIf" {
            gira = gira.or_else(|| orientacion(&trozo[8..8 + largo]));
        } else if SE_QUEDAN.contains(&tipo) {
            trozos.push((tipo, trozo));
        } else if tipo[0].is_ascii_uppercase() {
            // De los que hacen falta para verla, y no se conoce.
            return None;
        }
        if tipo == b"IEND" {
            break;
        }
        i = fin;
    }
    let primera = trozos.iter().position(|(t, _)| *t == b"IDAT")?;
    if trozos[0].0 != b"IHDR" {
        return None;
    }
    let mut v = PNG.to_vec();
    for (k, (_, trozo)) in trozos.iter().enumerate() {
        if k == primera
            && let Some(o) = gira
        {
            let mut t = b"eXIf".to_vec();
            t.extend(tiff_con(o));
            v.extend((t.len() as u32 - 4).to_be_bytes());
            v.extend(&t);
            v.extend(crc(&t).to_be_bytes());
        }
        v.extend(*trozo);
    }
    Some(v)
}

/// Los trozos de un RIFF: su nombre y lo de dentro.
fn trozos_de(mut b: &[u8]) -> Option<Vec<(&[u8], &[u8])>> {
    let mut v = Vec::new();
    // Un byte suelto al final es relleno.
    while b.len() > 1 {
        let largo = le32(b, 4)?;
        let fin = largo.checked_add(8)?;
        v.push((&b[..4], b.get(8..fin)?));
        b = b.get(fin + (largo & 1)..).unwrap_or_default();
    }
    Some(v)
}

fn poner(v: &mut Vec<u8>, tipo: &[u8], dentro: &[u8]) {
    v.extend(tipo);
    v.extend((dentro.len() as u32).to_le_bytes());
    v.extend(dentro);
    if dentro.len() % 2 == 1 {
        v.push(0);
    }
}

fn webp(b: &[u8]) -> Option<Vec<u8>> {
    const CON_EXIF: u8 = 0x08;
    const CON_XMP: u8 = 0x04;
    // Lo de detras de lo que dice medir no es de la imagen.
    let dentro = b.get(12..le32(b, 4)?.checked_add(8)?)?;
    let trozos = trozos_de(dentro)?;
    let extendido = trozos.first()?.0 == b"VP8X";
    let gira = trozos
        .iter()
        .find(|(t, _)| *t == b"EXIF")
        .and_then(|(_, d)| orientacion(d.strip_prefix(b"Exif\0\0").unwrap_or(d)))
        .filter(|_| extendido);
    let mut v = b"RIFF\0\0\0\0WEBP".to_vec();
    let mut con_imagen = false;
    for (tipo, d) in trozos {
        match tipo {
            b"VP8X" => {
                let mut d = d.to_vec();
                let marcas = d.first_mut()?;
                *marcas &= !(CON_EXIF | CON_XMP);
                if gira.is_some() {
                    *marcas |= CON_EXIF;
                }
                poner(&mut v, tipo, &d);
            }
            b"VP8 " | b"VP8L" => {
                con_imagen = true;
                poner(&mut v, tipo, d);
            }
            b"ALPH" | b"ICCP" | b"ANIM" => poner(&mut v, tipo, d),
            b"ANMF" => {
                con_imagen = true;
                let mut cuadro = d.get(..16)?.to_vec();
                for (t, d) in trozos_de(&d[16..])? {
                    if matches!(t, b"VP8 " | b"VP8L" | b"ALPH") {
                        poner(&mut cuadro, t, d);
                    }
                }
                poner(&mut v, tipo, &cuadro);
            }
            _ => {}
        }
    }
    if !con_imagen {
        return None;
    }
    if let Some(o) = gira {
        poner(&mut v, b"EXIF", &tiff_con(o));
    }
    let largo = (v.len() as u32 - 8).to_le_bytes();
    v[4..8].copy_from_slice(&largo);
    Some(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Lo que no puede salir publicado.
    const SECRETO: &[u8] = b"SECRETO";

    fn lleva(b: &[u8], que: &[u8]) -> bool {
        b.windows(que.len()).any(|w| w == que)
    }

    /// Un TIFF del aparato: la marca, la orientacion y algo escondido.
    fn tiff(o: u16, al_reves: bool) -> Vec<u8> {
        let mut v = if al_reves {
            b"II\x2A\0\x08\0\0\0".to_vec()
        } else {
            b"MM\0\x2A\0\0\0\x08".to_vec()
        };
        let p16 = |v: &mut Vec<u8>, n: u16| {
            v.extend(if al_reves {
                n.to_le_bytes()
            } else {
                n.to_be_bytes()
            })
        };
        let p32 = |v: &mut Vec<u8>, n: u32| {
            v.extend(if al_reves {
                n.to_le_bytes()
            } else {
                n.to_be_bytes()
            })
        };
        p16(&mut v, 2);
        // La marca del aparato (0x010F, texto) y la orientacion.
        p16(&mut v, 0x010F);
        p16(&mut v, 2);
        p32(&mut v, SECRETO.len() as u32);
        p32(&mut v, 38);
        p16(&mut v, 0x0112);
        p16(&mut v, 3);
        p32(&mut v, 1);
        p16(&mut v, o);
        p16(&mut v, 0);
        p32(&mut v, 0);
        v.extend(SECRETO);
        v
    }

    fn marca(m: u8, dentro: &[u8]) -> Vec<u8> {
        let mut v = vec![0xFF, m];
        v.extend((dentro.len() as u16 + 2).to_be_bytes());
        v.extend(dentro);
        v
    }

    /// Lo comprimido, con un FF de los datos y un reinicio dentro.
    const DATOS: &[u8] = &[1, 2, 0xFF, 0, 3, 0xFF, 0xD0, 4];

    fn foto_jpeg(exif: Option<Vec<u8>>) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8];
        let mut jfif = b"JFIF\0\x01\x02\0\0\x01\0\x01\x01\x01".to_vec();
        jfif.extend(b"SECRETO.."); // la miniatura
        v.extend(marca(0xE0, &jfif));
        if let Some(t) = exif {
            v.extend(marca(0xE1, &[b"Exif\0\0".as_slice(), &t].concat()));
        }
        v.extend(marca(0xE1, b"http://ns.adobe.com/xap/1.0/\0SECRETO"));
        v.extend(marca(0xE2, b"ICC_PROFILE\0\x01\x01perfil"));
        v.extend(marca(0xE2, b"MPF\0SECRETO"));
        v.extend(marca(0xED, b"Photoshop 3.0\0SECRETO"));
        v.extend(marca(0xEE, b"Adobe\0\x64\0\0\0\0\x01"));
        v.extend(marca(0xFE, SECRETO));
        v.extend(marca(0xDB, b"tabla"));
        v.extend(marca(0xC2, b"cuadro"));
        // Dos pasadas, como un JPEG progresivo, con un comentario en medio.
        v.extend(marca(0xDA, b"uno"));
        v.extend(DATOS);
        v.extend(marca(0xFE, SECRETO));
        v.extend(marca(0xDA, b"dos"));
        v.extend(DATOS);
        v.extend([0xFF, 0xD9]);
        v.extend(b"SECRETO: el video de la foto con movimiento");
        v
    }

    #[test]
    fn un_jpeg_se_queda_con_la_imagen_el_color_y_la_orientacion() {
        for al_reves in [true, false] {
            let l = limpiar("a.jpg", &foto_jpeg(Some(tiff(6, al_reves))))
                .unwrap()
                .unwrap();
            assert!(!lleva(&l, SECRETO) && !lleva(&l, b"adobe.com"));
            let igual = [
                &marca(0xDB, b"tabla")[..],
                &marca(0xC2, b"cuadro"),
                &marca(0xDA, b"uno"),
                DATOS,
                &marca(0xDA, b"dos"),
                DATOS,
                &[0xFF, 0xD9],
            ]
            .concat();
            assert!(l.ends_with(&igual), "la imagen, byte a byte");
            assert!(lleva(&l, b"ICC_PROFILE\0\x01\x01perfil"));
            assert!(lleva(&l, b"Adobe\0\x64"));
            // El JFIF delante y detras un EXIF que solo dice como girarla.
            assert_eq!(&l[2..4], [0xFF, 0xE0]);
            assert_eq!(&l[20..22], [0xFF, 0xE1]);
            assert_eq!(orientacion(&l[30..]), Some(6));
            // Limpiarla otra vez no la cambia.
            assert_eq!(limpiar("a.jpg", &l), Ok(Some(l.clone())));
        }
        // Derecha o sin EXIF: ninguno.
        for t in [
            None,
            Some(tiff(1, true)),
            Some(b"II*\0\xFF\xFF\xFF\xFF".to_vec()),
        ] {
            let l = limpiar("a.jpg", &foto_jpeg(t)).unwrap().unwrap();
            assert!(!lleva(&l, b"Exif") && !lleva(&l, SECRETO));
        }
        // Por lo que es, no por el nombre.
        let l = limpiar("a.txt", &foto_jpeg(None)).unwrap().unwrap();
        assert!(!lleva(&l, SECRETO));
    }

    fn trozo(tipo: &[u8; 4], d: &[u8]) -> Vec<u8> {
        let mut v = (d.len() as u32).to_be_bytes().to_vec();
        let t = [tipo, d].concat();
        v.extend(&t);
        v.extend(crc(&t).to_be_bytes());
        v
    }

    #[test]
    fn un_png_se_queda_con_la_imagen_el_color_y_la_orientacion() {
        // La suma conocida del final de cualquier PNG.
        assert_eq!(crc(b"IEND"), 0xAE42_6082);
        let hacer = |de_mas: &[Vec<u8>]| {
            let mut v = PNG.to_vec();
            v.extend(trozo(b"IHDR", b"cabecera"));
            v.extend(trozo(b"iCCP", b"perfil"));
            v.extend(trozo(b"tEXt", b"Author\0SECRETO"));
            v.extend(trozo(b"iTXt", b"XML:com.adobe.xmp\0SECRETO"));
            v.extend(trozo(b"tIME", SECRETO));
            v.extend(trozo(b"prVt", SECRETO));
            v.extend(trozo(b"IDAT", b"uno"));
            v.extend(trozo(b"IDAT", b"dos"));
            v.extend(de_mas.concat());
            v.extend(trozo(b"IEND", b""));
            v.extend(SECRETO);
            v
        };
        let l = limpiar("a.png", &hacer(&[trozo(b"eXIf", &tiff(8, false))]))
            .unwrap()
            .unwrap();
        let igual = [
            PNG,
            &trozo(b"IHDR", b"cabecera"),
            &trozo(b"iCCP", b"perfil"),
            &trozo(b"eXIf", &tiff_con(8)),
            &trozo(b"IDAT", b"uno"),
            &trozo(b"IDAT", b"dos"),
            &trozo(b"IEND", b""),
        ]
        .concat();
        assert_eq!(l, igual);
        assert_eq!(orientacion(&tiff_con(8)), Some(8));
        assert!(!lleva(
            &limpiar("a.png", &hacer(&[])).unwrap().unwrap(),
            b"eXIf"
        ));
        // Uno que hace falta para verla y no se conoce.
        assert_eq!(
            limpiar("a.png", &hacer(&[trozo(b"RARO", b"x")])),
            Err(NoSeLimpia)
        );
    }

    fn riff(trozos: &[(&[u8], &[u8])]) -> Vec<u8> {
        let mut v = b"RIFF\0\0\0\0WEBP".to_vec();
        for (t, d) in trozos {
            poner(&mut v, t, d);
        }
        let n = (v.len() as u32 - 8).to_le_bytes();
        v[4..8].copy_from_slice(&n);
        v
    }

    #[test]
    fn un_webp_se_queda_con_la_imagen_el_color_y_la_orientacion() {
        let mut t = b"Exif\0\0".to_vec();
        t.extend(tiff(3, true));
        let mut b = riff(&[
            (b"VP8X", &[0x2C, 0, 0, 0, 9, 0, 0, 9, 0, 0]),
            (b"ICCP", b"perfil!"),
            (b"VP8 ", b"imagen"),
            (b"EXIF", &t),
            (b"XMP ", SECRETO),
            (b"raro", SECRETO),
        ]);
        b.extend(SECRETO);
        let l = limpiar("a.webp", &b).unwrap().unwrap();
        assert_eq!(
            l,
            riff(&[
                (b"VP8X", &[0x28, 0, 0, 0, 9, 0, 0, 9, 0, 0]),
                (b"ICCP", b"perfil!"),
                (b"VP8 ", b"imagen"),
                (b"EXIF", &tiff_con(3)),
            ])
        );
        // Una animada: lo escondido en un cuadro tampoco sale.
        let cuadro = |con: bool| {
            let mut c = vec![7; 16];
            poner(&mut c, b"VP8L", b"abc");
            if con {
                poner(&mut c, b"raro", SECRETO);
            }
            c
        };
        let animada = |con: bool| {
            riff(&[
                (b"VP8X", &[2, 0, 0, 0, 9, 0, 0, 9, 0, 0]),
                (b"ANIM", b"fondo."),
                (b"ANMF", &cuadro(con)),
            ])
        };
        assert_eq!(limpiar("a.webp", &animada(true)), Ok(Some(animada(false))));
        // La sencilla se queda igual.
        let sencilla = riff(&[(b"VP8L", b"abc")]);
        assert_eq!(limpiar("a.webp", &sencilla), Ok(Some(sencilla)));
    }

    #[test]
    fn lo_que_no_se_entiende_no_pasa_y_nunca_revienta() {
        for (n, b) in [
            ("a.jpg", &b"no es una foto"[..]),
            ("a.JPEG", b""),
            ("a.png", PNG),
            ("a.webp", b"RIFF\xFF\xFF\xFF\xFFWEBPVP8 "),
            ("a.jpg", &[0xFF, 0xD8, 0xFF, 0xE1, 0xFF, 0xFF, 1]),
            ("a.jpg", &[0xFF, 0xD8, 0xFF, 0xD9]),
        ] {
            assert_eq!(limpiar(n, b), Err(NoSeLimpia), "{n}");
        }
        assert_eq!(limpiar("a.dxf", b"0\nSECTION"), Ok(None));
        // Cortadas por cualquier sitio y con cualquier byte cambiado.
        let mut exif = b"Exif\0\0".to_vec();
        exif.extend(tiff(3, true));
        let mut p = PNG.to_vec();
        p.extend(trozo(b"IHDR", b"cabecera"));
        p.extend(trozo(b"eXIf", &tiff(5, false)));
        p.extend(trozo(b"IDAT", b"uno"));
        p.extend(trozo(b"IEND", b""));
        let w = riff(&[
            (b"VP8X", &[0x2C, 0, 0, 0, 9, 0, 0, 9, 0, 0]),
            (b"VP8 ", b"imagen"),
            (b"EXIF", &exif),
        ]);
        for foto in [foto_jpeg(Some(tiff(6, true))), p, w] {
            for i in 0..foto.len() {
                let _ = limpiar("a.jpg", &foto[..i]);
                for x in [0, 0x7F, 0xFF] {
                    let mut f = foto.clone();
                    f[i] = x;
                    let _ = limpiar("a.jpg", &f);
                }
            }
        }
    }

    #[test]
    fn se_avisa_de_lo_que_no_se_sabe_limpiar() {
        for si in [
            "a.PDF",
            "a.docx",
            "plano.dwg",
            "voz.m4a",
            "v.mp4",
            "l.pindesk",
        ] {
            assert!(puede_delatar(si), "{si}");
        }
        for no in ["a.jpg", "a.md", "a.csv", "b.figura.json", "pdf"] {
            assert!(!puede_delatar(no), "{no}");
        }
    }
}
