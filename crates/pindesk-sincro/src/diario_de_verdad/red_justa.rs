//! **Las tandas de seguido con una red justa** y la verificacion del final
//! (27-dic-2026, `MuchasFotosConElPcTest.kt` y `VerificacionAlFinalTest.kt`
//! de Android 8668cdeb).

use super::*;
use crate::lectura_por_delante::tubo;

fn foto(p: &Par, d: &DiscoAndroid, rel: &str, bytes: usize, semilla: u64) {
    binario(d, rel, bytes, semilla);
    mensaje(
        d,
        &p.reloj,
        Nuevo {
            clase: "IMAGEN",
            ruta: Some(d.absoluta(rel)),
            ..nota(rel, "")
        },
    );
}

/// Una vuelta de `tel` a `tab` por un camino donde caben `cabe` bytes.
fn una_vuelta(p: &Par, cabe: usize, al_hito: &dyn Fn(protocolo::Hito)) -> Hecho {
    let (dirige, responde) = tubo::par(cabe);
    std::thread::scope(|h| {
        h.spawn(|| {
            let r = Respondedor {
                disco: &p.tab,
                estado: &|_| {},
                ahora: &|| p.reloj.ahora(),
                mi_puerto: 0,
                al_saludar: &|_, _| {},
                suelto: None,
            };
            let _ = r.atender_con(responde, [7u8; 32], None, &crate::CAPACIDADES);
        });
        let reloj = || p.reloj.ahora();
        let mut s = Sesion::conectar(dirige, &p.tel, false, None, reloj, 0, [3u8; 32]).unwrap();
        s.al_hito = Some(Box::new(al_hito));
        let mut hecho = Hecho::default();
        crate::vuelta::una(&mut s, None, &mut hecho, "", &reloj, &mut |_| {}).unwrap();
        hecho
    })
}

#[test]
fn muchas_fotos_en_los_dos_sentidos_no_dejan_a_nadie_esperando() {
    let p = montar("red-justa");
    p.emparejar();
    // Alternadas, para que caigan en las mismas tandas.
    for n in 0..24u64 {
        foto(&p, &p.tel, &format!("guardados/de-tel-{n}.jpg"), 60_000, n);
        foto(
            &p,
            &p.tab,
            &format!("guardados/de-tab-{n}.jpg"),
            60_000,
            100 + n,
        );
    }
    // Por el camino caben 64 KB en cada sentido.
    let hecho = una_vuelta(&p, 64 << 10, &|_| {});
    assert!(hecho.saltados.is_empty(), "{:?}", hecho.saltados);
    for n in 0..24 {
        for rel in [
            format!("guardados/de-tel-{n}.jpg"),
            format!("guardados/de-tab-{n}.jpg"),
        ] {
            let de = |d: &DiscoAndroid| std::fs::read(d.raiz().join(&rel)).ok();
            assert!(de(&p.tel).is_some() && de(&p.tel) == de(&p.tab), "{rel}");
        }
    }
}

#[test]
fn un_proyecto_borrado_mientras_se_verifica_no_vuelve() {
    for borra_quien_dirige in [true, false] {
        let p = montar(&format!("borrado-al-verificar-{borra_quien_dirige}"));
        p.emparejar();
        for c in ["obra", "otra"] {
            proyecto(&p.tel, c, c);
            mensaje(
                &p.tel,
                &p.reloj,
                Nuevo {
                    proyecto: Some(c),
                    ..nota(&format!("m-{c}"), "hola")
                },
            );
        }
        let vuelta = |borrar: bool| {
            una_vuelta(&p, 1 << 20, &|h| {
                // Con los mensajes ya pasados, antes de verificar.
                if borrar && h == protocolo::Hito::Mensajes {
                    let (d, yo) = if borra_quien_dirige {
                        (&p.tel, "id-tel")
                    } else {
                        (&p.tab, "id-tab")
                    };
                    d.borrar_chat("obra", "a mano", p.reloj.tic(), yo).unwrap();
                }
            })
        };
        vuelta(false);
        // Toca verificar, y hay algo nuevo para que se avise del hito.
        p.tel.diario().cambiar_cursores("id-tab", |mut c| {
            c.verificado -= diario::VERIFICAR_CADA_MS;
            c
        });
        mensaje(&p.tel, &p.reloj, nota("nuevo", "uno nuevo"));
        let antes = p.tel.diario().cursores("id-tab").verificado;
        vuelta(true);
        let despues = p.tel.diario().cursores("id-tab").verificado;
        assert!(despues > antes, "se verifico");
        let hay = |d: &DiscoAndroid| d.chats().unwrap().iter().any(|c| c.id == "obra");
        let quien = if borra_quien_dirige { &p.tel } else { &p.tab };
        assert!(!hay(quien), "lo borrado no vuelve");
        // Y la vuelta siguiente lo borra tambien en el otro.
        vuelta(false);
        assert!(!hay(&p.tel) && !hay(&p.tab));
        assert!(p.tab.chats().unwrap().iter().any(|c| c.id == "otra"));
    }
}
