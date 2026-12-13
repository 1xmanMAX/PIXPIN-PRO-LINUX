//! «Aparatos del grupo», dentro de Sincronizar: quitar del grupo los que ya
//! no se usan (dic-2026, Android 0.284, `sincro/AparatosDelGrupoUi.kt`;
//! pedido del usuario: «emparejé 5 o 6 aparatos y ya solo uso 2»).
//!
//! Una lista con cada aparato del grupo —menos este, que no se quita desde
//! aqui: para eso esta «Salir del grupo»—, con su nombre, su tipo y cuando se
//! vio por ultima vez, y su boton de quitar (con confirmacion). Abajo,
//! «Quitar los que no se usan»: la misma lista con casillas, ya marcados los
//! que no se ven hace [`qa::DIAS_SIN_USO`] dias o mas, para quitarlos de una
//! vez. Que significa quitar (y lo que se avisa al resto del grupo):
//! `pindesk_sincro::quitar_aparatos`.
//!
//! **Los duplicados** (12-dic-2026, el dueño: al desinstalar y reconectar
//! una app sale dos veces, la conexion vieja y la nueva): los viejos
//! (`qa::duplicados`: mismo nombre y tipo) salen marcados «Duplicado · visto
//! hace …» y, encima de la lista, «Quitar duplicados (n)» los quita de una
//! vez, tras confirmar, dejando de cada aparato el visto mas recientemente.
//! Desde la portada se llega aqui directo a una confirmacion (la ✕ de un
//! aparato en «Tus aparatos», o su «Quitar duplicados»), y al decidir se
//! vuelve a la portada ([`Aparatos::acabado`]).
//!
//! Es una pantalla de las que cuelgan de la portada (como «Copias de
//! seguridad») y no un dialogo: en el panel estrecho del chat cabe igual,
//! con los textos partidos a lo ancho.

use crate::v2::pal;
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use pindesk_proyecto::vista::DiscoPc;
use pindesk_render::RectF;
use pindesk_render::icono::material;
use pindesk_sincro::disco::Disco;
use pindesk_sincro::quitar_aparatos::{self as qa, Ficha};
use pindesk_store::Catalogo;

use super::{Accion, Lienzo, QUITAR_APARATO, VELO, caja, letra, rect};

/// Lo que se pulsa en esta pantalla. Los aparatos van por su id, no por su
/// sitio: la lista se relee si llega un saludo mientras se mira.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Toque {
    /// El boton de quitar de una fila: abre la confirmacion.
    Quitar(String),
    /// «Quitar» de la confirmacion.
    Confirmar,
    /// «Cancelar» de la confirmacion, o salir de «Quitar los que no se usan».
    Cancelar,
    /// «Quitar los que no se usan»: la lista con casillas.
    SinUso,
    /// La casilla de un aparato.
    Marcar(String),
    /// «Quitar (n)»: los marcados, de una vez.
    QuitarMarcados,
    /// La flecha de arriba: de las casillas a la lista, de la lista fuera.
    Atras,
    /// «Quitar duplicados (n)»: abre su confirmacion.
    Duplicados,
}

/// Lo que pide un toque a la pantalla de Sincronizar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Salida {
    Sigue,
    /// A la portada.
    Fuera,
    /// Se quitaron estos (sus ids): que se olviden tambien en la pantalla.
    Quitados(Vec<String>),
}

pub(super) struct Aparatos {
    raiz: PathBuf,
    fichas: Vec<Ficha>,
    /// El rotulo de cada uno (`grupo::rotulos`), por id.
    rotulos: HashMap<String, String>,
    /// El que se pregunta si quitar (su id).
    preguntando: Option<String>,
    /// En «Quitar los que no se usan»: los marcados.
    sin_uso: Option<BTreeSet<String>>,
    /// Los que se propusieron solos al entrar en «Quitar los que no se usan».
    propuestos: usize,
    /// Cuantos se quitaron la ultima vez, para decirlo arriba.
    quitados: Option<usize>,
    /// Lo que salio mal al quitar.
    error: Option<String>,
    /// Los viejos de los duplicados (`qa::duplicados`), por id.
    duplicados: Vec<String>,
    /// La confirmacion de «Quitar duplicados» abierta.
    preguntando_duplicados: bool,
    /// Se entro desde la portada solo para una confirmacion: al decidir, se
    /// vuelve a ella.
    solo_preguntar: bool,
}

impl Aparatos {
    pub(super) fn nuevo(raiz: PathBuf) -> Aparatos {
        let mut a = Aparatos {
            raiz,
            fichas: Vec::new(),
            rotulos: HashMap::new(),
            preguntando: None,
            sin_uso: None,
            propuestos: 0,
            quitados: None,
            error: None,
            duplicados: Vec::new(),
            preguntando_duplicados: false,
            solo_preguntar: false,
        };
        a.releer();
        a
    }

    /// **Directo a la confirmacion de quitar `id`** (la ✕ de un aparato en
    /// «Tus aparatos»): al decidir, de vuelta a la portada.
    pub(super) fn preguntar(raiz: PathBuf, id: &str) -> Aparatos {
        let mut a = Aparatos::nuevo(raiz);
        if a.ficha(id).is_some() {
            a.preguntando = Some(id.to_string());
            a.solo_preguntar = true;
        }
        a
    }

    /// **Directo a la confirmacion de «Quitar duplicados»** (desde la
    /// portada): al decidir, de vuelta a ella.
    pub(super) fn preguntar_duplicados(raiz: PathBuf) -> Aparatos {
        let mut a = Aparatos::nuevo(raiz);
        if !a.duplicados.is_empty() {
            a.preguntando_duplicados = true;
            a.solo_preguntar = true;
        }
        a
    }

    /// Si se entro solo para una confirmacion y ya se decidio: toca volver a
    /// la portada.
    pub(super) fn acabado(&self) -> bool {
        self.solo_preguntar && self.preguntando.is_none() && !self.preguntando_duplicados
    }

    fn es_duplicado(&self, id: &str) -> bool {
        self.duplicados.iter().any(|d| d == id)
    }

    /// Vuelve a leer el grupo y cuando se vio cada uno (llego un saludo, se
    /// quito alguno). Lo marcado que ya no esta se olvida.
    pub(super) fn releer(&mut self) {
        let disco = DiscoPc::nuevo(&self.raiz);
        let Ok(i) = disco.identidad() else {
            return;
        };
        self.fichas = qa::fichas(&i, |id| disco.visto_por_ultima_vez(id));
        self.duplicados = qa::duplicados(&self.fichas, Some(&i.yo));
        if self.duplicados.is_empty() {
            self.preguntando_duplicados = false;
        }
        self.rotulos = pindesk_sincro::grupo::rotulos(&i.miembros)
            .into_iter()
            .collect();
        let hay = |id: &String| self.fichas.iter().any(|f| f.aparato.id == *id);
        if self.preguntando.as_ref().is_some_and(|id| !hay(id)) {
            self.preguntando = None;
        }
        if let Some(m) = &mut self.sin_uso {
            m.retain(|id| self.fichas.iter().any(|f| f.aparato.id == *id));
        }
    }

    /// El titulo de la barra.
    pub(super) fn titulo(&self, textos: &Catalogo) -> String {
        if self.sin_uso.is_some() {
            textos.t("qa-sin-uso")
        } else {
            textos.t("qa-gestionar")
        }
    }

    fn ficha(&self, id: &str) -> Option<&Ficha> {
        self.fichas.iter().find(|f| f.aparato.id == id)
    }

    /// Quita `ids` del grupo (`Disco::quitar_del_grupo`): nunca a este
    /// aparato, que ni sale en la lista.
    fn quitar(&mut self, ids: Vec<String>) -> Salida {
        let disco = DiscoPc::nuevo(&self.raiz);
        let r = disco.quitar_del_grupo(&ids, super::ahora_ms());
        self.releer();
        match r {
            Ok(q) => {
                self.error = None;
                self.quitados = Some(q.len());
                Salida::Quitados(q.into_iter().map(|a| a.id).collect())
            }
            Err(e) => {
                self.quitados = None;
                self.error = Some(e.to_string());
                Salida::Sigue
            }
        }
    }
}

pub(super) fn tocar(a: &mut Aparatos, t: Toque) -> Salida {
    match t {
        Toque::Quitar(id) => {
            if a.ficha(&id).is_some() {
                a.preguntando = Some(id);
            }
            Salida::Sigue
        }
        Toque::Duplicados => {
            a.preguntando_duplicados = !a.duplicados.is_empty();
            Salida::Sigue
        }
        Toque::Confirmar if a.preguntando_duplicados => {
            a.preguntando_duplicados = false;
            // Los de ahora (la lista se pudo releer), con las bajas de siempre.
            let ids = a.duplicados.clone();
            if ids.is_empty() {
                Salida::Sigue
            } else {
                a.quitar(ids)
            }
        }
        Toque::Confirmar => match a.preguntando.take() {
            // Un toque que llega tarde (la lista se releyo) no quita nada.
            Some(id) if a.ficha(&id).is_some() => a.quitar(vec![id]),
            _ => Salida::Sigue,
        },
        Toque::Cancelar => {
            if !std::mem::take(&mut a.preguntando_duplicados) && a.preguntando.take().is_none() {
                a.sin_uso = None;
            }
            Salida::Sigue
        }
        Toque::SinUso => {
            let propuestos: BTreeSet<String> =
                qa::sin_uso(&a.fichas, super::ahora_ms(), qa::DIAS_SIN_USO)
                    .into_iter()
                    .map(|f| f.aparato.id)
                    .collect();
            a.propuestos = propuestos.len();
            a.sin_uso = Some(propuestos);
            a.quitados = None;
            a.error = None;
            Salida::Sigue
        }
        Toque::Marcar(id) => {
            if let Some(m) = &mut a.sin_uso
                && !m.remove(&id)
                && a.fichas.iter().any(|f| f.aparato.id == id)
            {
                m.insert(id);
            }
            Salida::Sigue
        }
        Toque::QuitarMarcados => {
            let ids: Vec<String> = a.sin_uso.take().unwrap_or_default().into_iter().collect();
            if ids.is_empty() {
                return Salida::Sigue;
            }
            a.quitar(ids)
        }
        Toque::Atras => {
            // Primero la confirmacion, luego las casillas (sin tocarlas si
            // se cerro la confirmacion), y si no hay nada encima, fuera.
            if std::mem::take(&mut a.preguntando_duplicados)
                || a.preguntando.take().is_some()
                || a.sin_uso.take().is_some()
            {
                Salida::Sigue
            } else {
                Salida::Fuera
            }
        }
    }
}

fn con_n(textos: &Catalogo, clave: &str, nombre: &str, n: i64) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    // Un numero y no un texto: con el se elige la forma del plural.
    args.set(nombre, n);
    textos.t_args(clave, &args)
}

fn texto_de_tipo(textos: &Catalogo, tipo: Option<&str>) -> String {
    textos.t(match tipo {
        Some(qa::TIPO_MOVIL) => "qa-tipo-movil",
        Some(qa::TIPO_TABLETA) => "qa-tipo-tableta",
        Some(qa::TIPO_PC) => "qa-tipo-pc",
        _ => "qa-tipo-desconocido",
    })
}

fn texto_de_visto(textos: &Catalogo, f: &Ficha, ahora: i64) -> String {
    match f.dias(ahora) {
        -1 => textos.t("qa-visto-nunca"),
        0 => textos.t("qa-visto-hoy"),
        1 => textos.t("qa-visto-ayer"),
        d => con_n(textos, "qa-visto-hace-dias", "n", i64::from(d)),
    }
}

/// «Duplicado · Visto hace 45 dias»: lo de un aparato viejo de los
/// duplicados (`qa::duplicados`), en la lista y en «Tus aparatos».
pub(super) fn detalle_de_duplicado(textos: &Catalogo, f: &Ficha, ahora: i64) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("visto", texto_de_visto(textos, f, ahora));
    textos.t_args("qa-duplicado", &args)
}

/// «Ordenador · Visto hace 45 dias».
pub(super) fn detalle(textos: &Catalogo, f: &Ficha, ahora: i64) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("tipo", texto_de_tipo(textos, f.aparato.tipo.as_deref()));
    args.set("visto", texto_de_visto(textos, f, ahora));
    textos.t_args("qa-tipo-y-visto", &args)
}

/// Una fila: (la casilla), la letra, el nombre y debajo tipo y visto. `quitar`
/// pone el boton de quitar a la derecha. Devuelve su alto.
#[allow(clippy::too_many_arguments)]
fn fila(
    l: &mut Lienzo<'_>,
    textos: &Catalogo,
    a: &Aparatos,
    f: &Ficha,
    x: f32,
    w: f32,
    y: f32,
    ahora: i64,
    casilla: Option<bool>,
    medir: bool,
) -> f32 {
    let (p, e) = (l.p, l.e);
    let ancho_casilla = if casilla.is_some() { 36.0 * e } else { 0.0 };
    let ancho_boton = if casilla.is_none() { 48.0 * e } else { 0.0 };
    let xt = x + ancho_casilla + 48.0 * e;
    let wt = (w - ancho_casilla - 48.0 * e - ancho_boton).max(40.0 * e);
    let duplicado = a.es_duplicado(&f.aparato.id);
    let det = if duplicado {
        detalle_de_duplicado(textos, f, ahora)
    } else {
        detalle(textos, f, ahora)
    };
    let alto = (12.0 * e + 22.0 * e + l.alto_de(&det, 12.0 * e, wt) + 12.0 * e).max(64.0 * e);
    if medir {
        return alto;
    }
    let cy = y + alto / 2.0;
    if let Some(m) = casilla {
        let (icono, color) = if m {
            (&material::CHECK_BOX, pal().acento)
        } else {
            (&material::CHECK_BOX_OUTLINE_BLANK, pal().suave)
        };
        let lado = 24.0 * e;
        p.icono(icono, rect(x, cy - lado / 2.0, lado, lado), color);
        // Toda la fila marca y desmarca, como un `toggleable`.
        l.zonas.push((
            rect(x, y, w, alto),
            Accion::Aparatos(Toque::Marcar(f.aparato.id.clone())),
        ));
    }
    let rotulo = a
        .rotulos
        .get(&f.aparato.id)
        .cloned()
        .or_else(|| f.aparato.letra.clone());
    letra(
        p,
        rotulo.as_deref(),
        x + ancho_casilla + 18.0 * e,
        cy,
        36.0 * e,
    );
    p.texto_linea(
        &f.aparato.nombre,
        xt,
        y + 12.0 * e,
        15.0 * e,
        wt,
        pal().texto,
    );
    let color_det = if duplicado {
        pal().naranja_texto
    } else {
        pal().suave
    };
    l.parrafo(&det, xt, y + 34.0 * e, wt, 12.0 * e, color_det);
    if casilla.is_none() {
        l.icono(
            &QUITAR_APARATO,
            x + w - 24.0 * e,
            cy,
            pal().rojo_texto,
            Accion::Aparatos(Toque::Quitar(f.aparato.id.clone())),
        );
    }
    alto
}

/// La pantalla. Devuelve donde acaba.
pub(super) fn pintar(
    l: &mut Lienzo<'_>,
    textos: &Catalogo,
    a: &Aparatos,
    x: f32,
    w: f32,
    mut y: f32,
) -> f32 {
    let (p, e) = (l.p, l.e);
    let ahora = super::ahora_ms();
    y += 8.0 * e;

    // Lo que acaba de pasar, arriba: la fila ya no esta donde se pulso.
    if let Some(n) = a.quitados.filter(|n| *n > 0) {
        y += l.parrafo(
            &con_n(textos, "qa-quitados", "n", n as i64),
            x,
            y,
            w,
            13.0 * e,
            pal().verde_texto,
        ) + 12.0 * e;
    }
    if let Some(motivo) = &a.error {
        y += l.parrafo(motivo, x, y, w, 13.0 * e, pal().rojo_texto) + 12.0 * e;
    }

    let marcados = a.sin_uso.as_ref();
    if let Some(m) = marcados {
        let como = if a.propuestos == 0 {
            con_n(
                textos,
                "qa-sin-uso-ninguno",
                "dias",
                qa::DIAS_SIN_USO.into(),
            )
        } else {
            con_n(textos, "qa-sin-uso-texto", "dias", qa::DIAS_SIN_USO.into())
        };
        y += l.parrafo(&como, x, y, w, 14.0 * e, pal().texto) + 12.0 * e;
        y = lista(l, textos, a, x, w, y, ahora, Some(m));
        y += 12.0 * e;
        y += l.parrafo(&textos.t("qa-quitar-texto"), x, y, w, 12.0 * e, pal().suave) + 16.0 * e;
        // «Cancelar» y «Quitar (n)», en rojo y sin zona si no hay ninguno.
        let medio = (w - 10.0 * e) / 2.0;
        l.boton(
            rect(x, y, medio, 48.0 * e),
            &textos.t("sinc-cancelar"),
            None,
            false,
            Accion::Aparatos(Toque::Cancelar),
        );
        boton_rojo(
            l,
            rect(x + medio + 10.0 * e, y, medio, 48.0 * e),
            &con_n(textos, "qa-quitar-marcados", "n", m.len() as i64),
            (!m.is_empty()).then_some(Accion::Aparatos(Toque::QuitarMarcados)),
        );
        return y + 48.0 * e + 10.0 * e;
    }

    if a.fichas.is_empty() {
        let txt = textos.t("qa-sin-otros");
        let h = l.alto_de(&txt, 14.0 * e, w - 32.0 * e);
        caja(p, rect(x, y, w, h + 32.0 * e), e);
        l.parrafo(
            &txt,
            x + 16.0 * e,
            y + 16.0 * e,
            w - 32.0 * e,
            14.0 * e,
            pal().texto,
        );
        y += h + 32.0 * e + 12.0 * e;
    } else {
        // **Los duplicados**, lo primero: que se vean y se quiten de una vez.
        if !a.duplicados.is_empty() {
            let n = a.duplicados.len() as i64;
            y += l.parrafo(
                &con_n(textos, "qa-duplicados-texto", "n", n),
                x,
                y,
                w,
                13.0 * e,
                pal().naranja_texto,
            ) + 10.0 * e;
            l.boton(
                rect(x, y, w, 48.0 * e),
                &con_n(textos, "qa-quitar-duplicados", "n", n),
                None,
                true,
                Accion::Aparatos(Toque::Duplicados),
            );
            y += 48.0 * e + 12.0 * e;
        }
        y = lista(l, textos, a, x, w, y, ahora, None) + 12.0 * e;
        l.boton(
            rect(x, y, w, 48.0 * e),
            &textos.t("qa-sin-uso"),
            None,
            false,
            Accion::Aparatos(Toque::SinUso),
        );
        y += 48.0 * e + 12.0 * e;
    }
    y += l.parrafo(
        &textos.t("qa-no-a-si-mismo"),
        x,
        y,
        w,
        12.0 * e,
        pal().suave,
    );
    y + 10.0 * e
}

/// La caja con una fila por aparato, separadas por una raya. Devuelve donde
/// acaba.
#[allow(clippy::too_many_arguments)]
fn lista(
    l: &mut Lienzo<'_>,
    textos: &Catalogo,
    a: &Aparatos,
    x: f32,
    w: f32,
    y: f32,
    ahora: i64,
    marcados: Option<&BTreeSet<String>>,
) -> f32 {
    let (p, e) = (l.p, l.e);
    let xi = x + 16.0 * e;
    let wi = w - 32.0 * e;
    let casilla = |f: &Ficha| marcados.map(|m| m.contains(&f.aparato.id));
    let altos: Vec<f32> = a
        .fichas
        .iter()
        .map(|f| fila(l, textos, a, f, xi, wi, 0.0, ahora, casilla(f), true))
        .collect();
    let total: f32 = altos.iter().sum::<f32>() + 8.0 * e;
    caja(p, rect(x, y, w, total), e);
    let mut yy = y + 4.0 * e;
    for (n, (f, alto)) in a.fichas.iter().zip(&altos).enumerate() {
        if n > 0 {
            p.rellenar(rect(xi, yy, wi, e.max(1.0)), pal().borde);
        }
        fila(l, textos, a, f, xi, wi, yy, ahora, casilla(f), false);
        yy += alto;
    }
    y + total
}

/// Un boton lleno en rojo, el de lo que no tiene vuelta atras. Sin accion,
/// apagado.
fn boton_rojo(l: &mut Lienzo<'_>, r: RectF, texto: &str, a: Option<Accion>) {
    let (p, e) = (l.p, l.e);
    let (fondo, color) = match a {
        Some(_) => (pal().rojo, pal().fondo),
        None => (pal().caja, pal().suave),
    };
    p.rellenar_redondeado(r, r.alto / 2.0, fondo);
    let tam = 14.0 * e;
    let (w, h) = p.medir_texto(texto, tam);
    if w <= r.ancho - 16.0 * e {
        p.texto(
            texto,
            r.x + (r.ancho - w) / 2.0,
            r.y + (r.alto - h) / 2.0,
            tam,
            color,
        );
    } else {
        p.texto_linea(
            texto,
            r.x + 8.0 * e,
            r.y + (r.alto - h) / 2.0,
            tam,
            r.ancho - 16.0 * e,
            color,
        );
    }
    if let Some(a) = a {
        l.zonas.push((r, a));
    }
}

/// La confirmacion de quitar uno, si hay uno en pregunta. Devuelve si la
/// pinto: entonces lo de debajo no se toca.
pub(super) fn dialogo(
    l: &mut Lienzo<'_>,
    textos: &Catalogo,
    a: &Aparatos,
    ancho: f32,
    alto: f32,
) -> bool {
    let (titulo, texto) = if a.preguntando_duplicados {
        (
            con_n(
                textos,
                "qa-duplicados-titulo",
                "n",
                a.duplicados.len() as i64,
            ),
            format!(
                "{}\n\n{}",
                textos.t("qa-duplicados-confirmar"),
                textos.t("qa-quitar-texto")
            ),
        )
    } else {
        let Some(f) = a.preguntando.as_deref().and_then(|id| a.ficha(id)) else {
            return false;
        };
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("nombre", f.aparato.nombre.clone());
        (
            textos.t_args("qa-quitar-titulo", &args),
            textos.t("qa-quitar-texto"),
        )
    };
    let (p, e) = (l.p, l.e);
    p.rellenar(rect(0.0, 0.0, ancho, alto), VELO);
    let w = (ancho - 32.0 * e).min(380.0 * e);
    let x = (ancho - w) / 2.0;
    let xi = x + 24.0 * e;
    let wi = w - 48.0 * e;
    let htit = l.alto_de(&titulo, 18.0 * e, wi);
    let ht = l.alto_de(&texto, 14.0 * e, wi);
    let h = 24.0 * e + htit + 14.0 * e + ht + 20.0 * e + 48.0 * e + 24.0 * e;
    let y = ((alto - h) / 2.0).max(8.0 * e);
    p.rellenar_redondeado(rect(x, y, w, h), 20.0 * e, pal().dialogo);
    l.parrafo(&titulo, xi, y + 24.0 * e, wi, 18.0 * e, pal().texto);
    l.parrafo(&texto, xi, y + 38.0 * e + htit, wi, 14.0 * e, pal().suave);
    let yb = y + h - 24.0 * e - 48.0 * e;
    let medio = (wi - 10.0 * e) / 2.0;
    l.boton(
        rect(xi, yb, medio, 48.0 * e),
        &textos.t("sinc-cancelar"),
        None,
        false,
        Accion::Aparatos(Toque::Cancelar),
    );
    boton_rojo(
        l,
        rect(xi + medio + 10.0 * e, yb, medio, 48.0 * e),
        &textos.t("qa-quitar-si"),
        Some(Accion::Aparatos(Toque::Confirmar)),
    );
    true
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_proyecto::identidad::{Aparato, Identidad};

    const DIA: i64 = 24 * 60 * 60 * 1000;

    /// Este PC y cuatro mas: uno que se usa, dos dormidos hace meses y uno
    /// que nunca se vio desde aqui.
    fn sembrar(etiqueta: &str) -> PathBuf {
        let raiz = std::env::temp_dir().join(format!(
            "pixpin-aparatos-ui-{etiqueta}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&raiz);
        let ap = |id: &str, nombre: &str, letra: &str, tipo: Option<&str>| Aparato {
            id: id.into(),
            nombre: nombre.into(),
            letra: Some(letra.into()),
            desde: 2,
            tipo: tipo.map(str::to_string),
            ..Default::default()
        };
        let yo = ap("pc-yo", "PC de Max", "a", Some(qa::TIPO_PC));
        Identidad {
            yo: yo.clone(),
            codigo: Some("ABCDE23456".into()),
            miembros: vec![
                yo,
                ap("tab-nueva", "Tableta nueva", "c", Some(qa::TIPO_TABLETA)),
                ap("tab-vieja", "Tableta vieja", "d", Some(qa::TIPO_TABLETA)),
                ap("movil-viejo", "Móvil viejo", "e", Some(qa::TIPO_MOVIL)),
                ap("portatil", "Portátil del trabajo", "f", None),
            ],
            ..Default::default()
        }
        .guardar(&raiz)
        .unwrap();
        let d = DiscoPc::nuevo(&raiz);
        let ahora = super::super::ahora_ms();
        d.apuntar_visto("tab-nueva", ahora - DIA - 60_000).unwrap();
        d.apuntar_vez("tab-vieja", ahora - 95 * DIA).unwrap();
        d.apuntar_visto("movil-viejo", ahora - 41 * DIA).unwrap();
        raiz
    }

    fn ids(a: &Aparatos) -> Vec<&str> {
        a.fichas.iter().map(|f| f.aparato.id.as_str()).collect()
    }

    #[test]
    fn cada_uno_sale_con_su_tipo_y_cuando_se_vio_y_este_no() {
        let raiz = sembrar("lista");
        let a = Aparatos::nuevo(raiz.clone());
        assert!(!ids(&a).contains(&"pc-yo"), "este aparato no sale");
        let t = super::super::textos();
        let ahora = super::super::ahora_ms();
        let det = |id: &str| detalle(t, a.ficha(id).unwrap(), ahora);
        assert_eq!(det("tab-nueva"), "Tableta · Visto ayer");
        assert_eq!(det("tab-vieja"), "Tableta · Visto hace 95 días");
        assert_eq!(det("portatil"), "Aparato · Nunca visto desde este aparato");
        assert_eq!(det("movil-viejo"), "Móvil · Visto hace 41 días");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn quitar_uno_pide_confirmacion_y_luego_los_que_no_se_usan() {
        let raiz = sembrar("quitar");
        let mut a = Aparatos::nuevo(raiz.clone());
        // Preguntar no quita nada; cancelar, tampoco.
        assert_eq!(
            tocar(&mut a, Toque::Quitar("tab-nueva".into())),
            Salida::Sigue
        );
        assert_eq!(a.preguntando.as_deref(), Some("tab-nueva"));
        tocar(&mut a, Toque::Cancelar);
        assert!(ids(&a).contains(&"tab-nueva"));
        // Con la confirmacion, se va.
        tocar(&mut a, Toque::Quitar("tab-nueva".into()));
        assert_eq!(
            tocar(&mut a, Toque::Confirmar),
            Salida::Quitados(vec!["tab-nueva".into()])
        );
        assert!(!ids(&a).contains(&"tab-nueva"));
        // Un «Confirmar» de mas no quita otro.
        assert_eq!(tocar(&mut a, Toque::Confirmar), Salida::Sigue);

        // Los que no se usan: marcados los de 30 dias o mas; el que nunca se
        // vio, sin marcar.
        tocar(&mut a, Toque::SinUso);
        let m = a.sin_uso.clone().unwrap();
        assert_eq!(m, ["movil-viejo".to_string(), "tab-vieja".into()].into());
        // Se puede marcar otro a mano, y desmarcar.
        tocar(&mut a, Toque::Marcar("portatil".into()));
        tocar(&mut a, Toque::Marcar("portatil".into()));
        assert_eq!(a.sin_uso.as_ref().unwrap().len(), 2);
        let s = tocar(&mut a, Toque::QuitarMarcados);
        assert!(
            matches!(s, Salida::Quitados(ref v) if v.len() == 2),
            "{s:?}"
        );
        assert_eq!(ids(&a), ["portatil"]);
        // Este equipo sigue en su grupo, con las bajas apuntadas.
        let i = pindesk_proyecto::identidad::Identidad::leer_o_crear(&raiz, "x").unwrap();
        assert!(i.codigo.is_some() && i.miembros.iter().any(|m| m.id == "pc-yo"));
        let bajas: BTreeSet<&str> = i.bajas.iter().map(|b| b.id.as_str()).collect();
        assert_eq!(bajas, ["movil-viejo", "tab-nueva", "tab-vieja"].into());
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// **Los duplicados** (12-dic-2026): la tableta reinstalada sale dos
    /// veces; la vieja se marca y «Quitar duplicados» la quita tras
    /// confirmar, con su baja. Desde la portada, al decidir se vuelve.
    #[test]
    fn quitar_duplicados_deja_el_visto_mas_reciente() {
        let raiz = sembrar("duplicados");
        let mut i = pindesk_proyecto::identidad::Identidad::leer_o_crear(&raiz, "x").unwrap();
        i.miembros.push(Aparato {
            id: "tab-nueva-2".into(),
            nombre: "Tableta nueva".into(),
            letra: Some("g".into()),
            desde: 3,
            tipo: Some(qa::TIPO_TABLETA.into()),
            ..Default::default()
        });
        i.guardar(&raiz).unwrap();
        DiscoPc::nuevo(&raiz)
            .apuntar_visto("tab-nueva-2", super::super::ahora_ms())
            .unwrap();
        let mut a = Aparatos::nuevo(raiz.clone());
        assert_eq!(a.duplicados, ["tab-nueva"]);
        let t = super::super::textos();
        let f = a.ficha("tab-nueva").unwrap();
        assert_eq!(
            detalle_de_duplicado(t, f, super::super::ahora_ms()),
            "Duplicado · Visto ayer"
        );
        tocar(&mut a, Toque::Duplicados);
        assert!(a.preguntando_duplicados);
        tocar(&mut a, Toque::Cancelar);
        assert!(ids(&a).contains(&"tab-nueva"));
        tocar(&mut a, Toque::Duplicados);
        assert_eq!(
            tocar(&mut a, Toque::Confirmar),
            Salida::Quitados(vec!["tab-nueva".into()])
        );
        assert!(a.duplicados.is_empty());
        assert!(ids(&a).contains(&"tab-nueva-2"));
        // Desde la ✕ de la portada: directo a la confirmacion y, al
        // cancelar, acabado (se vuelve a la portada).
        let mut b = Aparatos::preguntar(raiz.clone(), "portatil");
        assert_eq!(b.preguntando.as_deref(), Some("portatil"));
        assert!(!b.acabado());
        tocar(&mut b, Toque::Cancelar);
        assert!(b.acabado());
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn la_flecha_sale_de_las_casillas_antes_que_de_la_pantalla() {
        let raiz = sembrar("atras");
        let mut a = Aparatos::nuevo(raiz.clone());
        tocar(&mut a, Toque::SinUso);
        assert_eq!(tocar(&mut a, Toque::Atras), Salida::Sigue);
        assert!(a.sin_uso.is_none());
        assert_eq!(tocar(&mut a, Toque::Atras), Salida::Fuera);
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
