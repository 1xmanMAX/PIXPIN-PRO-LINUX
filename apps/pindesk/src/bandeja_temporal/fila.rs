//! **Una fila de la bandeja, pintada**: la misma en la barra de los visores
//! y en la ventana de la bandeja. La miniatura (o el logo de su tipo), el
//! nombre, de donde vino y cuando, la chincheta si esta fijada y los
//! puntitos de agarre que dicen «esto se arrastra».
//!
//! 13-dic-2026: un **texto copiado** ensena sus primeras palabras; un
//! **grupo** de capturas, su miniatura apilada con el numero; las piezas de
//! un grupo desplegado van sangradas debajo; las filas **elegidas** se
//! resaltan (y con las casillas a la vista, cada una lleva la suya). Y
//! **la pestana** de la barra plegada ([`pintar_pestana`]) es la misma en
//! los visores y en el borde de la pantalla.

use std::collections::HashMap;

use pindesk_bandeja::modelo::{Cuando, cuando};
use pindesk_bandeja::{Origen, Tipo};
use pindesk_render::icono::material as mi;
use pindesk_render::{Color, MotorRender, Pintor, RectF};
use pindesk_store::Catalogo;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

use super::Fila;

/// Las miniaturas de las filas, ya subidas al motor de una ventana (cada
/// ventana tiene el suyo). Por la clave de la fila (`Fila::clave`); `None`
/// si no tiene o no se pudo leer.
#[derive(Default)]
pub(crate) struct Miniaturas {
    por_id: HashMap<u64, Option<(ID2D1Bitmap1, u32, u32)>>,
}

impl Miniaturas {
    /// Sube las que falten de `filas` (unas pocas por vuelta: son PNG de
    /// 160 px) y olvida las de filas que ya no estan. `true` si hay que
    /// repintar.
    pub(crate) fn subir(&mut self, motor: &MotorRender, filas: &[Fila]) -> bool {
        let antes = self.por_id.len();
        self.por_id
            .retain(|clave, _| filas.iter().any(|f| f.clave() == *clave));
        let mut cambio = self.por_id.len() != antes;
        for f in filas {
            if self.por_id.contains_key(&f.clave()) {
                continue;
            }
            let hecha = f.miniatura.as_deref().and_then(|r| {
                let img = pindesk_codec::cargar(r).ok()?;
                let b = motor
                    .bitmap_desde_pixeles(img.ancho, img.alto, &img.pixeles)
                    .map_err(|err| tracing::debug!(?err, "bandeja: miniatura sin bitmap"))
                    .ok()?;
                Some((b, img.ancho, img.alto))
            });
            self.por_id.insert(f.clave(), hecha);
            cambio = true;
        }
        cambio
    }

    /// Las suelta todas (el motor se va a rehacer).
    pub(crate) fn soltar(&mut self) {
        self.por_id.clear();
    }

    pub(crate) fn de(&self, clave: u64) -> Option<&(ID2D1Bitmap1, u32, u32)> {
        self.por_id.get(&clave)?.as_ref()
    }
}

/// «Captura · 15:30», «Exportado · ayer», «Soltado · 9/12».
pub(crate) fn detalle(f: &Fila, textos: &Catalogo) -> String {
    if f.es_marco() && !f.existe {
        return textos.t("btemp-sin-vista");
    }
    let origen = textos.t(match f.origen {
        Origen::Soltado => "btemp-origen-soltado",
        Origen::Captura => "btemp-origen-captura",
        Origen::Exportado => "btemp-origen-exportado",
        Origen::Marco => "btemp-origen-marco",
        Origen::Archivo => "btemp-origen-archivo",
        Origen::Copiado => "btemp-origen-copiado",
    });
    let origen = if f.piezas > 1 {
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("n", f.piezas);
        textos.t_args("btemp-grupo-n", &a)
    } else {
        origen
    };
    if !f.existe {
        return format!("{origen} · {}", textos.t("btemp-no-esta"));
    }
    let ahora = pindesk_shell::entorno::ahora_utc_ms().max(0) as u64;
    let desfase = (crate::asistente::desfase_local_ms() / 60_000) as i32;
    let cuando = match cuando(f.usado_ms, ahora, desfase) {
        Cuando::Hoy { hora, minuto } => format!("{hora:02}:{minuto:02}"),
        Cuando::Ayer => textos.t("btemp-ayer"),
        Cuando::Dia { dia, mes } => {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("dia", dia);
            a.set("mes", mes);
            textos.t_args("btemp-dia", &a)
        }
    };
    format!("{origen} · {cuando}")
}

/// Como se ve una fila ademas de su contenido.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Marca {
    /// Con el raton encima (o la que se esta arrastrando).
    pub encima: bool,
    /// Elegida (resaltada).
    pub elegida: bool,
    /// Con las casillas a la vista: la suya.
    pub casilla: bool,
}

/// **Pinta una fila** en `c`.
pub(crate) fn pintar(
    p: &Pintor,
    c: RectF,
    f: &Fila,
    minis: &Miniaturas,
    marca: Marca,
    textos: &Catalogo,
    s: f32,
) {
    if f.cabecera {
        pintar_cabecera(p, c, f, s);
        return;
    }
    let t = crate::v2::pal();
    let encima = marca.encima;
    let radio = 8.0 * s;
    // Una pieza de un grupo desplegado, sangrada bajo su grupo.
    let c = if f.pieza.is_some() {
        RectF {
            x: c.x + 14.0 * s,
            ancho: (c.ancho - 14.0 * s).max(1.0),
            ..c
        }
    } else {
        c
    };
    let fondo = if marca.elegida {
        t.velo(0.12)
    } else if encima {
        t.tarjeta_encima
    } else {
        t.tarjeta
    };
    p.rellenar_redondeado(c, radio, if marca.elegida { t.tarjeta } else { fondo });
    if marca.elegida {
        p.rellenar_redondeado(c, radio, fondo);
    }
    p.trazar_redondeado(
        c,
        radio,
        if encima || marca.elegida { 1.5 } else { 1.0 } * s,
        if encima || marca.elegida {
            t.acento
        } else {
            t.borde
        },
    );
    let mut x0 = c.x + 5.0 * s;
    if marca.casilla {
        let l = 18.0 * s;
        p.icono(
            if marca.elegida {
                &mi::CHECK_BOX
            } else {
                &mi::CHECK_BOX_OUTLINE_BLANK
            },
            RectF {
                x: x0,
                y: c.y + (c.alto - l) / 2.0,
                ancho: l,
                alto: l,
            },
            if marca.elegida { t.acento } else { t.suave },
        );
        x0 += l + 4.0 * s;
    }
    let lado = c.alto - 10.0 * s;
    let mini = RectF {
        x: x0,
        y: c.y + 5.0 * s,
        ancho: lado,
        alto: lado,
    };
    if f.piezas > 1 {
        // El montoncito: dos hojas detras, como el recuadro de antes.
        for k in [2.0, 1.0] {
            let d = 3.0 * k * s;
            let hoja = RectF {
                x: mini.x + d,
                y: mini.y - d * 0.6,
                ..mini
            };
            p.rellenar_redondeado(hoja, 6.0 * s, t.caja);
            p.trazar_redondeado(hoja, 6.0 * s, 1.0 * s, t.borde);
        }
    }
    match minis.de(f.clave()) {
        Some((b, w, h)) => {
            crate::miniaturas::pintar_recortado(p, b, mini, *w, *h);
        }
        None if f.es_marco() => {
            // Un marco sin recorte (aun, o de un documento que no se
            // recorta): su numero, como en el visor.
            p.rellenar_redondeado(mini, 6.0 * s, t.caja);
            let n = f.marco.as_ref().map_or(0, |m| m.n);
            insignia(
                p,
                mini.x + mini.ancho / 2.0,
                mini.y + mini.alto / 2.0,
                n,
                1.0,
                s,
            );
        }
        None => {
            p.rellenar_redondeado(mini, 6.0 * s, t.caja);
            if f.tipo == Tipo::Carpeta {
                let l = lado * 0.6;
                p.icono(
                    &mi::FOLDER,
                    RectF {
                        x: mini.x + (lado - l) / 2.0,
                        y: mini.y + (lado - l) / 2.0,
                        ancho: l,
                        alto: l,
                    },
                    t.suave,
                );
            } else {
                crate::ventana_chat::icono_de_tipo::pintar_en_el_centro(p, &f.nombre, mini, 0.86);
            }
        }
    }
    if f.piezas > 1 {
        insignia(
            p,
            mini.x + mini.ancho - 6.0 * s,
            mini.y + mini.alto - 6.0 * s,
            f.piezas,
            1.0,
            s,
        );
    }
    let tx = mini.x + lado + 8.0 * s;
    let agarre_x = c.x + c.ancho - 10.0 * s;
    let derecha = if f.fijado {
        agarre_x - 22.0 * s
    } else {
        agarre_x - 8.0 * s
    };
    let tw = (derecha - tx).max(0.0);
    let nombre = match (&f.extracto, f.piezas > 1) {
        (Some(e), _) if !e.is_empty() => e.clone(),
        (_, true) => {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("n", f.piezas);
            textos.t_args("btemp-tanda-n", &a)
        }
        _ => f.nombre.clone(),
    };
    p.texto_linea(
        &nombre,
        tx,
        c.y + 8.0 * s,
        12.5 * s,
        tw,
        if f.existe || f.es_marco() {
            t.texto
        } else {
            t.gris
        },
    );
    p.texto_linea(
        &detalle(f, textos),
        tx,
        c.y + 27.0 * s,
        11.0 * s,
        tw,
        if f.existe || f.es_marco() {
            t.gris
        } else {
            t.rojo_texto
        },
    );
    if f.fijado {
        let l = 14.0 * s;
        p.icono(
            &mi::PUSH_PIN,
            RectF {
                x: agarre_x - 8.0 * s - l,
                y: c.y + 6.0 * s,
                ancho: l,
                alto: l,
            },
            t.acento,
        );
    }
    crate::salida::agarre(
        p,
        agarre_x,
        c.y + c.alto / 2.0,
        if encima { t.texto } else { t.velo(0.3) },
        s,
    );
}

/// **La cabecera de un documento** en la seccion «Marcos»: el logo de su
/// tipo, su nombre y cuantos marcos tiene.
fn pintar_cabecera(p: &Pintor, c: RectF, f: &Fila, s: f32) {
    let t = crate::v2::pal();
    let lado = (c.alto - 8.0 * s).max(1.0);
    let logo = RectF {
        x: c.x + 2.0 * s,
        y: c.y + (c.alto - lado) / 2.0,
        ancho: lado,
        alto: lado,
    };
    crate::ventana_chat::icono_de_tipo::pintar_en_el_centro(p, &f.nombre, logo, 0.9);
    let n = f.marco.as_ref().map_or(0, |m| m.n);
    let num = n.to_string();
    let tam = 11.0 * s;
    let (nw, nh) = p.medir_texto(&num, tam);
    let tx = logo.x + lado + 6.0 * s;
    let nx = c.x + c.ancho - nw - 6.0 * s;
    let tam_nombre = 12.0 * s;
    let (_, th) = p.medir_texto(&f.nombre, tam_nombre);
    crate::lecciones::ui::negrita(
        p,
        &f.nombre,
        tx,
        c.y + (c.alto - th) / 2.0,
        tam_nombre,
        (nx - tx - 8.0 * s).max(0.0),
        t.texto,
    );
    p.texto(&num, nx, c.y + (c.alto - nh) / 2.0, tam, t.gris);
    p.linea(
        (c.x, c.y + c.alto - 0.5 * s),
        (c.x + c.ancho, c.y + c.alto - 0.5 * s),
        (1.0 * s).max(1.0),
        t.borde,
    );
}

/// **El hueco de soltar** (la bandeja vacia o algo pasando por encima): un
/// recuadro de rayas con la pista en medio. `activo`: algo encima ahora.
pub(crate) fn pintar_hueco(p: &Pintor, c: RectF, texto: &str, activo: bool, s: f32) {
    let t = crate::v2::pal();
    p.rellenar_redondeado(c, 10.0 * s, t.velo(if activo { 0.10 } else { 0.04 }));
    p.trazar_discontinuo(
        c,
        (1.4 * s).max(1.0),
        if activo { t.acento } else { t.velo(0.3) },
    );
    let lado = 22.0 * s;
    let (tw, th) = p.medir_texto_ajustado(texto, 12.0 * s, c.ancho - 16.0 * s);
    let alto = lado + 6.0 * s + th;
    let y = c.y + ((c.alto - alto) / 2.0).max(4.0 * s);
    p.icono(
        &mi::INBOX,
        RectF {
            x: c.x + (c.ancho - lado) / 2.0,
            y,
            ancho: lado,
            alto: lado,
        },
        if activo { t.acento } else { t.suave },
    );
    p.texto_ajustado(
        texto,
        c.x + (c.ancho - tw) / 2.0,
        y + lado + 6.0 * s,
        12.0 * s,
        tw + 1.0,
        t.gris,
    );
}

/// **Un numero en su circulito** (centrado en `cx`, `cy`): el de capturas
/// de un grupo y el de elementos en la pestana del borde.
pub(crate) fn insignia(p: &Pintor, cx: f32, cy: f32, n: usize, opacidad: f32, s: f32) {
    let t = crate::v2::pal();
    let texto = if n > 99 {
        "99+".to_string()
    } else {
        n.to_string()
    };
    let tam = 10.5 * s;
    let (w, h) = p.medir_texto(&texto, tam);
    let alto = 16.0 * s;
    let ancho = (w + 8.0 * s).max(alto);
    let r = RectF {
        x: cx - ancho / 2.0,
        y: cy - alto / 2.0,
        ancho,
        alto,
    };
    p.rellenar_redondeado(r, alto / 2.0, opaco(t.acento, opacidad));
    p.texto(
        &texto,
        r.x + (ancho - w) / 2.0,
        r.y + (alto - h) / 2.0,
        tam,
        opaco(Color::BLANCO, opacidad),
    );
}

/// Un color con su alfa por `o`.
pub(crate) fn opaco(c: Color, o: f32) -> Color {
    Color { a: c.a * o, ..c }
}

/// **La pestana de la barra plegada** (la pastilla redondeada con «‹» arriba
/// y, con `bandeja`, el icono de la bandeja debajo), la MISMA en la barra de
/// los visores y en el borde de la pantalla (13-dic-2026: «le gusta la
/// pestana plegada [...] quiero que aparezca en todo Windows»). `encima`:
/// con el raton encima; `opacidad`: la de la pestana del borde en reposo.
pub(crate) fn pintar_pestana(
    p: &Pintor,
    caja: RectF,
    encima: bool,
    bandeja: bool,
    opacidad: f32,
    s: f32,
) {
    let t = crate::v2::pal();
    let radio = 12.0 * s;
    p.rellenar_redondeado(
        RectF {
            x: caja.x - 1.0 * s,
            y: caja.y + 2.0 * s,
            ancho: caja.ancho + 2.0 * s,
            alto: caja.alto + 2.0 * s,
        },
        radio,
        Color {
            a: 0.18 * opacidad,
            ..Color::NEGRO
        },
    );
    p.rellenar_redondeado(caja, radio, opaco(t.panel, opacidad));
    p.trazar_redondeado(caja, radio, 1.0 * s, opaco(t.borde, opacidad));
    if encima {
        p.rellenar_redondeado(caja, radio, t.velo(0.08));
    }
    let lado = 18.0 * s;
    p.icono(
        &mi::CHEVRON_LEFT,
        RectF {
            x: caja.x + (caja.ancho - lado) / 2.0,
            y: caja.y + 8.0 * s,
            ancho: lado,
            alto: lado,
        },
        opaco(t.texto, opacidad),
    );
    if bandeja {
        p.icono(
            &mi::INBOX,
            RectF {
                x: caja.x + (caja.ancho - lado) / 2.0,
                y: caja.y + 36.0 * s,
                ancho: lado,
                alto: lado,
            },
            opaco(t.suave, opacidad),
        );
    }
}
