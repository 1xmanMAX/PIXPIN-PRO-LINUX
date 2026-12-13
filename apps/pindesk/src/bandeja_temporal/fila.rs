//! **Una fila de la bandeja, pintada**: la misma en la barra de los visores
//! y en la ventana de la bandeja. La miniatura (o el logo de su tipo), el
//! nombre, de donde vino y cuando, la chincheta si esta fijada y los
//! puntitos de agarre que dicen «esto se arrastra».

use std::collections::HashMap;

use pindesk_bandeja::modelo::{Cuando, cuando};
use pindesk_bandeja::{Origen, Tipo};
use pindesk_render::icono::material as mi;
use pindesk_render::{MotorRender, Pintor, RectF};
use pindesk_store::Catalogo;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

use super::Fila;

/// Las miniaturas de las filas, ya subidas al motor de una ventana (cada
/// ventana tiene el suyo). Por id; `None` si no tiene o no se pudo leer.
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
            .retain(|id, _| filas.iter().any(|f| f.id == *id));
        let mut cambio = self.por_id.len() != antes;
        for f in filas {
            if self.por_id.contains_key(&f.id) {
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
            self.por_id.insert(f.id, hecha);
            cambio = true;
        }
        cambio
    }

    /// Las suelta todas (el motor se va a rehacer).
    pub(crate) fn soltar(&mut self) {
        self.por_id.clear();
    }

    fn de(&self, id: u64) -> Option<&(ID2D1Bitmap1, u32, u32)> {
        self.por_id.get(&id)?.as_ref()
    }
}

/// «Captura · 15:30», «Exportado · ayer», «Soltado · 9/12».
pub(crate) fn detalle(f: &Fila, textos: &Catalogo) -> String {
    let origen = textos.t(match f.origen {
        Origen::Soltado => "btemp-origen-soltado",
        Origen::Captura => "btemp-origen-captura",
        Origen::Exportado => "btemp-origen-exportado",
        Origen::Marco => "btemp-origen-marco",
        Origen::Archivo => "btemp-origen-archivo",
    });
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

/// **Pinta una fila** en `c`. `encima`: con el raton encima (o la que se
/// esta arrastrando).
pub(crate) fn pintar(
    p: &Pintor,
    c: RectF,
    f: &Fila,
    minis: &Miniaturas,
    encima: bool,
    textos: &Catalogo,
    s: f32,
) {
    let t = crate::v2::pal();
    let radio = 8.0 * s;
    p.rellenar_redondeado(c, radio, if encima { t.tarjeta_encima } else { t.tarjeta });
    p.trazar_redondeado(
        c,
        radio,
        if encima { 1.5 } else { 1.0 } * s,
        if encima { t.acento } else { t.borde },
    );
    let lado = c.alto - 10.0 * s;
    let mini = RectF {
        x: c.x + 5.0 * s,
        y: c.y + 5.0 * s,
        ancho: lado,
        alto: lado,
    };
    match minis.de(f.id) {
        Some((b, w, h)) => {
            crate::miniaturas::pintar_recortado(p, b, mini, *w, *h);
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
    let tx = mini.x + lado + 8.0 * s;
    let agarre_x = c.x + c.ancho - 10.0 * s;
    let derecha = if f.fijado {
        agarre_x - 22.0 * s
    } else {
        agarre_x - 8.0 * s
    };
    let tw = (derecha - tx).max(0.0);
    p.texto_linea(
        &f.nombre,
        tx,
        c.y + 8.0 * s,
        12.5 * s,
        tw,
        if f.existe { t.texto } else { t.gris },
    );
    p.texto_linea(
        &detalle(f, textos),
        tx,
        c.y + 27.0 * s,
        11.0 * s,
        tw,
        if f.existe { t.gris } else { t.rojo_texto },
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
