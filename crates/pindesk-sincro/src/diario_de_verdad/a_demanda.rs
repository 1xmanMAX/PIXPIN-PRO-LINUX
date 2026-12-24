//! **Descarga a demanda con el PC dirigiendo** ([`crate::ademanda`]): `tel`
//! hace de PC y `tab`, de movil que no baja solo lo que pesa.

use super::*;
use crate::ademanda::{self, Politica};

const VIDEO: &str = "guardados/clase.mp4";
const FOTO: &str = "guardados/foto.jpg";
const PLANO: &str = "guardados/plano.pdf";

/// El movil baja solo hasta 1000 bytes; las fotos, hasta 3000.
fn par(etiqueta: &str) -> Par {
    let p = montar(etiqueta);
    p.emparejar();
    *p.tab.descarga.lock().unwrap() = Some(Politica {
        tope: 1_000,
        fotos: Some(3_000),
        voz: None,
        prefijo: 0,
    });
    p
}

fn adjunto(p: &Par, d: &DiscoAndroid, id: &str, rel: &str, bytes: usize) -> Vec<u8> {
    let b = binario(d, rel, bytes, bytes as u64);
    let clase = if ademanda::es_foto(rel) {
        "IMAGEN"
    } else {
        "ARCHIVO"
    };
    let ruta = Some(d.absoluta(rel));
    let n = nota(id, rel);
    mensaje(d, &p.reloj, Nuevo { clase, ruta, ..n });
    b
}

fn esta(d: &DiscoAndroid, rel: &str) -> bool {
    d.raiz().join(rel).is_file()
}

fn ofrecidos(p: &Par) -> usize {
    p.vuelta().hecho.ofrecidos
}

fn solo_aqui(p: &Par) -> Vec<String> {
    let l = ademanda::solo_aqui(&p.tel, p.reloj.ahora());
    l.into_iter().map(|s| s.rel).collect()
}

#[test]
fn lo_pesado_se_ofrece_y_no_se_manda_y_el_chat_queda_al_dia() {
    let p = par("ademanda-ofrece");
    adjunto(&p, &p.tel, "v", VIDEO, 9_000);
    adjunto(&p, &p.tel, "f", FOTO, 2_500);
    adjunto(&p, &p.tel, "p", PLANO, 800);
    let v = p.vuelta();
    assert_eq!((v.hecho.ofrecidos, v.hecho.archivos), (1, 2));
    assert!(v.hecho.saltados.is_empty());
    assert!(tiene(&p.tab, VIDEO), "el mensaje llega");
    assert!(!esta(&p.tab, VIDEO) && esta(&p.tab, FOTO) && esta(&p.tab, PLANO));
    assert!(esta(&p.tel, VIDEO), "aqui sigue");
    // Al dia: la siguiente ni lo mira, dirija quien dirija el PC.
    let v = p.vuelta();
    assert_eq!((v.hecho.ofrecidos, v.hecho.quietos), (0, 1));
    // Con el chat tocado se vuelve a ofrecer, y sigue sin mandarse.
    mensaje(&p.tel, &p.reloj, nota("n", "otra"));
    assert_eq!(ofrecidos(&p), 1);
    assert!(!esta(&p.tab, VIDEO));
    assert_eq!(solo_aqui(&p), [VIDEO]);
    // El movil lo pide: baja, y ya son dos copias.
    conectado(
        &p.tab,
        &p.tel,
        false,
        None,
        &p.reloj,
        Como::default(),
        |s| {
            let prep = s.solo_este_archivo(GENERAL, VIDEO)?;
            s.aplicar_archivos(&prep, &mut Hecho::default(), &mut |_| {})?;
            s.apuntar_archivo(GENERAL, VIDEO)
        },
    )
    .unwrap();
    assert!(esta(&p.tab, VIDEO));
    assert!(solo_aqui(&p).is_empty());
    assert_eq!(ofrecidos(&p), 0);
}

#[test]
fn el_pc_se_queda_con_todo_y_una_version_nueva_no_espera() {
    let p = par("ademanda-pc-todo");
    let b = adjunto(&p, &p.tab, "v", VIDEO, 9_000);
    let v = p.vuelta();
    assert_eq!((v.hecho.ofrecidos, v.hecho.archivos), (0, 1));
    assert_eq!(std::fs::read(p.tel.raiz().join(VIDEO)).unwrap(), b);
    // El movil la tiene: la version nueva va, pese lo que pese.
    let b = binario(&p.tel, VIDEO, 9_500, 77);
    p.tel.diario().archivo(VIDEO);
    let v = p.vuelta();
    assert_eq!((v.hecho.ofrecidos, v.hecho.archivos), (0, 1));
    assert_eq!(std::fs::read(p.tab.raiz().join(VIDEO)).unwrap(), b);
}

#[test]
fn lo_que_no_es_un_adjunto_o_no_se_sabe_va_siempre() {
    let p = par("ademanda-no-adjunto");
    // El PDF de un proyecto no se deja a demanda, aunque tambien sea adjunto.
    const OBRA: &str = "guardados/obra.pdf";
    binario(&p.tel, OBRA, 9_000, 5);
    let ruta = p.tel.absoluta(OBRA);
    p.tel
        .guardar_proyecto(&Json::de_valor(
            &json!({"id": "p1", "nombre": "Obra", "tocado": 1, "pdfOrigen": ruta}),
        ))
        .unwrap();
    let n = Nuevo {
        clase: "ARCHIVO",
        proyecto: Some("p1"),
        ruta: Some(ruta),
        ..nota("o", "la obra")
    };
    mensaje(&p.tel, &p.reloj, n);
    assert_eq!(ofrecidos(&p), 0);
    assert!(esta(&p.tab, OBRA));
    // Con uno de antes, que no sabe de esto, todo como siempre.
    adjunto(&p, &p.tel, "v", VIDEO, 9_000);
    let sin: Vec<&str> = crate::CAPACIDADES
        .into_iter()
        .filter(|c| *c != ademanda::CAPACIDAD)
        .collect();
    let de_antes = Como {
        caps_responde: &sin,
        ..Como::default()
    };
    let v = p.vuelta_de(&p.tel, &p.tab, de_antes).unwrap();
    assert_eq!(v.hecho.ofrecidos, 0);
    assert!(esta(&p.tab, VIDEO));
}

#[test]
fn lo_mio_manda_llena_el_otro_aparato() {
    let p = par("ademanda-lo-mio");
    adjunto(&p, &p.tel, "v", VIDEO, 9_000);
    conectado(
        &p.tel,
        &p.tab,
        false,
        None,
        &p.reloj,
        Como::default(),
        |s| {
            s.quien_manda(crate::mezcla::Mando::LoMioManda);
            let mut h = Hecho::default();
            crate::vuelta::una(s, None, &mut h, "", &|| p.reloj.ahora(), &mut |_| {})
        },
    )
    .unwrap();
    assert!(esta(&p.tab, VIDEO));
}

#[test]
fn copiar_a_otro_aparato_lo_que_solo_esta_aqui() {
    let p = par("ademanda-copiar");
    adjunto(&p, &p.tel, "v", VIDEO, 9_000);
    p.vuelta();
    assert_eq!(solo_aqui(&p), [VIDEO]);
    // No le cabe: se dice, y no se insiste en un rato.
    ademanda::pedir_copia(&p.tel, true).unwrap();
    disco::fingir_espacio(&p.tab.raiz(), Some(1));
    p.vuelta();
    assert!(!esta(&p.tab, VIDEO));
    let s = ademanda::copia_sin_sitio(&p.tel);
    assert_eq!(s["id-tab"].hasta, p.reloj.ahora() + 1_800_000);
    disco::fingir_espacio(&p.tab.raiz(), None);
    p.vuelta();
    assert!(!esta(&p.tab, VIDEO) && ademanda::copia_pedida(&p.tel));
    // Pasado el rato va, con el chat quieto, y el pedido se cumple.
    p.reloj.saltar(1_800_001);
    p.vuelta();
    assert!(esta(&p.tab, VIDEO));
    assert!(solo_aqui(&p).is_empty());
    assert!(!ademanda::copia_pedida(&p.tel) && ademanda::copia_sin_sitio(&p.tel).is_empty());
    // Otra version que nadie mas tiene vuelve a estar solo aqui.
    binario(&p.tel, VIDEO, 9_100, 8);
    p.tel.diario().archivo(VIDEO);
    assert_eq!(solo_aqui(&p), [VIDEO]);
    // Y un aparato que lleva un mes sin verse no guarda ninguna copia.
    p.vuelta();
    assert!(solo_aqui(&p).is_empty());
    p.reloj.saltar(31 * 86_400_000);
    assert_eq!(solo_aqui(&p), [VIDEO]);
}

/// **De un chat que no se sincroniza con ese aparato no sale nada**, tampoco
/// con «Copiar a otro aparato», y no se repite en cada vuelta.
#[test]
fn copiar_no_manda_lo_de_un_chat_no_elegido() {
    let p = par("ademanda-no-elegido");
    // Con un tercero en el grupo el pedido sigue en pie para el.
    let mut id = p.tel.identidad().unwrap();
    id.miembros.push(crate::mensajes::Aparato {
        id: "id-otro".into(),
        nombre: "Otro".into(),
        letra: Some("z".into()),
        ..Default::default()
    });
    p.tel.guardar_identidad(&id).unwrap();
    proyecto(&p.tel, "p1", "Privado");
    let ruta = p.tel.absoluta(VIDEO);
    binario(&p.tel, VIDEO, 50_000, 3);
    let n = Nuevo {
        clase: "ARCHIVO",
        proyecto: Some("p1"),
        ruta: Some(ruta),
        ..nota("v", "video")
    };
    mensaje(&p.tel, &p.reloj, n);
    mensaje(&p.tel, &p.reloj, nota("n", "en el general"));
    let lista = |l: &[&str]| l.iter().map(|c| c.to_string()).collect();
    p.tel
        .guardar_elegidos_de("id-tab", &lista(&[GENERAL]), &lista(&[GENERAL, "p1"]))
        .unwrap();
    ademanda::pedir_copia(&p.tel, true).unwrap();
    for _ in 0..3 {
        let v = p.vuelta();
        assert_eq!(v.hecho.archivos, 0);
        assert!(v.enviados < 20_000, "{}", v.enviados);
        assert!(ademanda::copia_pedida(&p.tel));
    }
    assert!(!esta(&p.tab, VIDEO) && tiene(&p.tab, "en el general"));
    assert_eq!(solo_aqui(&p), [VIDEO], "y se sigue diciendo");
    // Con el tercero podria ir: nadie ha dicho que no.
    let cuentas = || {
        let (l, sin) = ademanda::solo_aqui_y_sin_destino(&p.tel, p.reloj.ahora());
        (l.len(), sin)
    };
    assert_eq!(cuentas(), (1, 0));
    // Si tampoco va con el, no llegaria nunca: se dice y no se queda pedido.
    p.tel
        .guardar_elegidos_de("id-otro", &lista(&[GENERAL]), &lista(&[GENERAL, "p1"]))
        .unwrap();
    assert_eq!(cuentas(), (1, 1));
    p.vuelta();
    assert!(!ademanda::copia_pedida(&p.tel));
    assert_eq!(cuentas(), (1, 1));
}

/// **Lo que ya se le mando y no quedo alli no se repite** al tocar el chat:
/// se le ofrece, como lo demas que pesa.
#[test]
fn lo_mandado_en_balde_no_se_vuelve_a_mandar_con_el_chat_tocado() {
    let p = par("ademanda-en-balde");
    adjunto(&p, &p.tel, "v", VIDEO, 9_000);
    p.vuelta();
    ademanda::pedir_copia(&p.tel, true).unwrap();
    let s = ademanda::solo_aqui(&p.tel, p.reloj.ahora()).remove(0);
    let otro = p.tab.identidad().unwrap().yo;
    ademanda::apuntar_en_balde(&p.tel, &otro, &s).unwrap();
    mensaje(&p.tel, &p.reloj, nota("n", "otra"));
    assert_eq!(ofrecidos(&p), 1);
    assert!(!esta(&p.tab, VIDEO));
    // Y si se vuelve a pedir, va.
    adjunto(&p, &p.tel, "v2", "guardados/otra.mp4", 9_500);
    ademanda::pedir_copia(&p.tel, true).unwrap();
    p.vuelta();
    assert!(esta(&p.tab, VIDEO) && esta(&p.tab, "guardados/otra.mp4"));
}

/// El movil lo tuvo y ya no: no es una copia. Ni se borra aqui ni el mensaje
/// se va en ningun lado.
#[test]
fn si_el_otro_ya_no_lo_tiene_no_cuenta_como_copia() {
    for dirige_el_movil in [false, true] {
        let p = montar(&format!("ademanda-ya-no-{dirige_el_movil}"));
        p.emparejar();
        adjunto(&p, &p.tel, "v", VIDEO, 9_000);
        p.vuelta();
        assert!(esta(&p.tab, VIDEO) && solo_aqui(&p).is_empty());
        *p.tab.descarga.lock().unwrap() = Some(Politica {
            tope: 1_000,
            fotos: None,
            voz: None,
            prefijo: 0,
        });
        std::fs::remove_file(p.tab.raiz().join(VIDEO)).unwrap();
        p.tab.diario().archivo(VIDEO);
        if dirige_el_movil {
            // Lo que hace Android con lo que deja a demanda.
            conectado(
                &p.tab,
                &p.tel,
                false,
                None,
                &p.reloj,
                Como::default(),
                |s| {
                    let mut q = crate::mensajes::Peticion::sobre(ademanda::COPIAS, GENERAL);
                    q.rutas = vec![VIDEO.into()];
                    let r = s.pedir_sin_lanzar(&q)?;
                    assert_eq!(r.tengo, ["0"]);
                    Ok(())
                },
            )
            .unwrap();
        } else {
            assert_eq!(ofrecidos(&p), 1);
        }
        assert_eq!(solo_aqui(&p), [VIDEO], "{dirige_el_movil}");
        p.vuelta();
        p.vuelta_de(&p.tel, &p.tab, Como::default()).unwrap();
        assert!(esta(&p.tel, VIDEO) && tiene(&p.tel, VIDEO) && tiene(&p.tab, VIDEO));
        assert_eq!(solo_aqui(&p), [VIDEO], "{dirige_el_movil}");
        // Lo baja otra vez: vuelve a ser una copia.
        baja(&p);
        assert!(solo_aqui(&p).is_empty(), "{dirige_el_movil}");
        p.vuelta();
        assert!(solo_aqui(&p).is_empty());
    }
}

/// El movil pide el video, como al tocar su boton.
fn baja(p: &Par) {
    conectado(
        &p.tab,
        &p.tel,
        false,
        None,
        &p.reloj,
        Como::default(),
        |s| {
            let prep = s.solo_este_archivo(GENERAL, VIDEO)?;
            s.aplicar_archivos(&prep, &mut Hecho::default(), &mut |_| {})?;
            s.apuntar_archivo(GENERAL, VIDEO)
        },
    )
    .unwrap();
}

/// Con el chat quieto en los dos: «Lo mio manda» lo manda igual, y un movil
/// que sube su limite lo recibe.
#[test]
fn lo_aplazado_sale_con_lo_mio_manda_o_si_sube_el_limite() {
    for lo_mio in [true, false] {
        let p = par(&format!("ademanda-quieto-{lo_mio}"));
        adjunto(&p, &p.tel, "v", VIDEO, 9_000);
        assert_eq!(ofrecidos(&p), 1);
        assert_eq!(p.vuelta().hecho.quietos, 1);
        if !lo_mio {
            let sube = |tope| {
                let nueva = Politica {
                    tope,
                    ..Politica::del_pc()
                };
                *p.tab.descarga.lock().unwrap() = Some(nueva);
            };
            sube(8_000);
            assert_eq!(p.vuelta().hecho.quietos, 1, "aun no le toca");
            sube(10_000);
        }
        conectado(
            &p.tel,
            &p.tab,
            false,
            None,
            &p.reloj,
            Como::default(),
            |s| {
                if lo_mio {
                    s.quien_manda(crate::mezcla::Mando::LoMioManda);
                }
                let mut h = Hecho::default();
                crate::vuelta::una(s, None, &mut h, "", &|| p.reloj.ahora(), &mut |_| {})
            },
        )
        .unwrap();
        assert!(esta(&p.tab, VIDEO), "{lo_mio}");
        assert_eq!(p.vuelta().hecho.quietos, 1);
    }
}
