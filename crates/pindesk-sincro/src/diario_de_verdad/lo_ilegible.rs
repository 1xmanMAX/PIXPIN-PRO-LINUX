//! **Un archivo con el que un aparato no puede no corta la sincronizacion**
//! (27-dic-2026, `ArchivoIlegibleContraElPcTest.kt` de Android): en uso por
//! otro programa, un disco malo, un sitio donde no se puede escribir. Lo
//! demas pasa, nadie corta y, cuando se puede, llega.

use super::*;

/// Un archivo que se abre pero al leerlo da error de disco (tambien a root).
#[cfg(target_os = "linux")]
fn estropear(f: &std::path::Path) {
    std::fs::remove_file(f).unwrap();
    std::os::unix::fs::symlink("/proc/self/mem", f).unwrap();
}

fn adjunto(p: &Par, d: &DiscoAndroid, id: &str, rel: &str, bytes: usize) -> Vec<u8> {
    let datos = binario(d, rel, bytes, id.len() as u64 + bytes as u64);
    mensaje(
        d,
        &p.reloj,
        Nuevo {
            clase: "ARCHIVO",
            ruta: Some(d.absoluta(rel)),
            ..nota(id, "")
        },
    );
    datos
}

fn una_vuelta(
    p: &Par,
    desde: &DiscoAndroid,
    hacia: &DiscoAndroid,
    caps: &[&str],
) -> Resultado<Hecho> {
    let como = Como {
        caps_dirige: caps,
        ..Como::default()
    };
    conectado(desde, hacia, false, None, &p.reloj, como, |s| {
        let mut hecho = Hecho::default();
        crate::vuelta::una(s, None, &mut hecho, "", &|| p.reloj.ahora(), &mut |_| {})?;
        Ok(hecho)
    })
}

/// Con trozos y sin ellos.
fn las_dos_maneras() -> [Vec<&'static str>; 2] {
    let todas = crate::CAPACIDADES.to_vec();
    let sin = todas
        .iter()
        .copied()
        .filter(|c| *c != crate::TROZOS)
        .collect();
    [todas, sin]
}

fn leido(d: &DiscoAndroid, rel: &str) -> Option<Vec<u8>> {
    std::fs::read(d.raiz().join(rel)).ok()
}

#[cfg(target_os = "linux")]
#[test]
fn lo_que_no_se_deja_leer_no_para_a_los_demas_y_llega_cuando_se_puede() {
    for (n, caps) in las_dos_maneras().iter().enumerate() {
        for dirige_quien_lo_tiene in [true, false] {
            let p = montar(&format!("ilegible-{n}-{dirige_quien_lo_tiene}"));
            p.emparejar();
            let ir = || {
                if dirige_quien_lo_tiene {
                    una_vuelta(&p, &p.tel, &p.tab, caps)
                } else {
                    una_vuelta(&p, &p.tab, &p.tel, caps)
                }
            };
            let malo = "guardados/malo.jpg";
            let bueno = "guardados/bueno.jpg";
            let datos = adjunto(&p, &p.tel, "a-malo", malo, 70_000);
            let sano = adjunto(&p, &p.tel, "b-bueno", bueno, 50_000);
            estropear(&p.tel.raiz().join(malo));

            let hecho = ir().unwrap();
            assert_eq!(leido(&p.tab, bueno), Some(sano), "lo demas llega");
            assert_eq!(leido(&p.tab, malo), None);
            assert_eq!(hecho.saltados.is_empty(), !dirige_quien_lo_tiene);

            // Ya se puede leer, sin que nadie lo diga: pasa.
            let f = p.tel.raiz().join(malo);
            std::fs::remove_file(&f).unwrap();
            std::fs::write(&f, &datos).unwrap();
            ir().unwrap();
            assert_eq!(leido(&p.tab, malo), Some(datos), "ahora si llega");
        }
    }
}

#[cfg(target_os = "linux")]
#[test]
fn lo_que_aqui_no_se_deja_leer_no_se_pisa_con_lo_del_otro() {
    for caps in las_dos_maneras() {
        for dirige_el_ilegible in [true, false] {
            let p = montar(&format!("no-se-pisa-{}-{dirige_el_ilegible}", caps.len()));
            p.emparejar();
            let rel = "guardados/plano.pdf";
            adjunto(&p, &p.tel, "plano", rel, 60_000);
            una_vuelta(&p, &p.tel, &p.tab, &caps).unwrap();
            // Cambia en la tableta y, en el telefono, esta en uso.
            binario(&p.tab, rel, 61_000, 9);
            let f = p.tel.raiz().join(rel);
            estropear(&f);
            let r = if dirige_el_ilegible {
                una_vuelta(&p, &p.tel, &p.tab, &caps)
            } else {
                una_vuelta(&p, &p.tab, &p.tel, &caps)
            };
            r.unwrap();
            assert!(f.is_symlink(), "el de aqui sigue como estaba");
        }
    }
}

#[test]
fn donde_no_se_puede_escribir_se_leen_los_trozos_y_se_sigue() {
    for (n, caps) in las_dos_maneras().iter().enumerate() {
        for manda_quien_dirige in [true, false] {
            let p = montar(&format!("sin-sitio-{n}-{manda_quien_dirige}"));
            p.emparejar();
            // En la tableta, donde iria la carpeta hay un archivo.
            std::fs::create_dir_all(p.tab.raiz().join("guardados")).unwrap();
            std::fs::write(p.tab.raiz().join("guardados/sub"), b"estorba").unwrap();
            let no = "guardados/sub/a.jpg";
            let si = "guardados/z.jpg";
            adjunto(&p, &p.tel, "a", no, 300_000);
            let sano = adjunto(&p, &p.tel, "z", si, 40_000);
            let hecho = if manda_quien_dirige {
                una_vuelta(&p, &p.tel, &p.tab, caps)
            } else {
                una_vuelta(&p, &p.tab, &p.tel, caps)
            }
            .unwrap();
            assert_eq!(leido(&p.tab, si), Some(sano), "lo demas llega");
            assert_eq!(leido(&p.tab, "guardados/sub").unwrap(), b"estorba");
            assert_eq!(hecho.saltados.len(), 1, "{:?}", hecho.saltados);
        }
    }
}
