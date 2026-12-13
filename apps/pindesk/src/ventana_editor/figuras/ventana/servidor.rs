//! **«Más figuras»** en la ventana de las figuras (Android v0.207.0,
//! `MasFigurasActivity`): los paquetes del servidor, uno por categoria,
//! con cuantas figuras traen y lo que pesan.
//!
//! - **Descargar** (uno o todos): sus figuras entran en la biblioteca y
//!   salen en su categoria, tambien sin conexion; **Quitar** las saca.
//! - **Ver y elegir**: abre un paquete sin descargarlo; se marcan las que se
//!   quieran y «Añadir a Mis figuras» las copia a la lista propia (la que
//!   viaja con el movil).
//! - **Subir SVG** esta en la cabecera, siempre (no necesita el servidor).
//!
//! La red va en hilos de fondo (`crate::figuras_del_servidor`) y vuelve por
//! un canal que el bucle de la ventana mira en cada vuelta: la ventana nunca
//! espera a la red. Lo que cambia la biblioteca la marca como cambiada, y se
//! guarda al cerrar, como renombrar o quitar.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use pindesk_motor2d::biblioteca::FiguraGuardada;
use pindesk_motor2d::figuras_del_servidor::{self as serv, Indice, Paquete};
use pindesk_render::icono::material as mi;
use pindesk_render::{Color, MotorRender, Pintor, RectF};
use pindesk_store::Catalogo;
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

use super::{Accion, Estado, encajar, recortar};
use crate::lecciones::ui::boton_v2;
use crate::v2::geom::{cortar, encoger};
use crate::v2::{self as d};
use crate::ventanita::dentro;

/// Lo que vuelve de los hilos de la red.
pub(super) enum Vuelta {
    Indice(Result<Indice, String>),
    Descargado(Paquete, Result<Vec<FiguraGuardada>, String>),
    Visto(String, Result<Vec<FiguraGuardada>, String>),
}

/// El estado de «Más figuras» (se queda aunque se vuelva a las categorias:
/// al volver, la lista ya esta).
pub(super) struct Servidor {
    raiz: PathBuf,
    /// `None`: leyendo la lista.
    pub indice: Option<Result<Indice, String>>,
    pub descargados: HashSet<String>,
    /// Los que se estan bajando.
    pub bajando: HashSet<String>,
    /// El paquete abierto (su posicion en el indice) y sus figuras
    /// (`None`: bajandolas).
    pub viendo: Option<usize>,
    pub vistas: Option<Result<Vec<FiguraGuardada>, String>>,
    pub marcadas: HashSet<usize>,
    pub minis: HashMap<usize, (ID2D1Bitmap1, u32, u32)>,
    pub scroll: f32,
    /// Lo que mide lo pintado, para el desplazamiento.
    pub alto: f32,
    tx: Sender<Vuelta>,
    rx: Receiver<Vuelta>,
}

impl Servidor {
    /// Abre «Más figuras» y pide la lista.
    pub fn nuevo(raiz: PathBuf) -> Servidor {
        let (tx, rx) = channel();
        let mut s = Servidor {
            descargados: crate::figuras_del_servidor::descargados(&raiz),
            raiz,
            indice: None,
            bajando: HashSet::new(),
            viendo: None,
            vistas: None,
            marcadas: HashSet::new(),
            minis: HashMap::new(),
            scroll: 0.0,
            alto: 0.0,
            tx,
            rx,
        };
        s.pedir_indice();
        s
    }

    fn en_su_hilo(
        &self,
        nombre: &str,
        f: impl FnOnce(&std::path::Path) -> Vuelta + Send + 'static,
    ) {
        let tx = self.tx.clone();
        let raiz = self.raiz.clone();
        let hecho = std::thread::Builder::new()
            .name(nombre.into())
            .spawn(move || {
                let _ = tx.send(f(&raiz));
            });
        if let Err(e) = hecho {
            tracing::warn!(?e, "figuras: no se pudo lanzar el hilo de la red");
        }
    }

    pub fn pedir_indice(&mut self) {
        self.indice = None;
        self.en_su_hilo("figuras-indice", |raiz| {
            Vuelta::Indice(crate::figuras_del_servidor::indice(raiz))
        });
    }

    pub fn paquetes(&self) -> &[Paquete] {
        match &self.indice {
            Some(Ok(i)) => &i.paquetes,
            _ => &[],
        }
    }

    /// Baja estos paquetes, uno tras otro, en un hilo.
    pub fn descargar(&mut self, ps: Vec<Paquete>) {
        let ps: Vec<Paquete> = ps
            .into_iter()
            .filter(|p| !self.bajando.contains(&p.id))
            .collect();
        if ps.is_empty() {
            return;
        }
        self.bajando.extend(ps.iter().map(|p| p.id.clone()));
        let tx = self.tx.clone();
        let raiz = self.raiz.clone();
        let hecho = std::thread::Builder::new()
            .name("figuras-descargar".into())
            .spawn(move || {
                for p in ps {
                    let r = crate::figuras_del_servidor::descargar(&raiz, &p);
                    if tx.send(Vuelta::Descargado(p, r)).is_err() {
                        break;
                    }
                }
            });
        if let Err(e) = hecho {
            tracing::warn!(?e, "figuras: no se pudo lanzar la descarga");
            self.bajando.clear();
        }
    }

    /// Abre el paquete `k` para elegir.
    pub fn ver(&mut self, k: usize) {
        let Some(p) = self.paquetes().get(k).cloned() else {
            return;
        };
        self.viendo = Some(k);
        self.vistas = None;
        self.marcadas.clear();
        self.minis.clear();
        self.scroll = 0.0;
        self.en_su_hilo("figuras-ver", move |raiz| {
            let r = crate::figuras_del_servidor::ver(raiz, &p);
            Vuelta::Visto(p.id, r)
        });
    }

    pub fn volver(&mut self) {
        self.viendo = None;
        self.vistas = None;
        self.marcadas.clear();
        self.minis.clear();
        self.scroll = 0.0;
    }

    /// Lo que llego desde la ultima vuelta.
    pub fn recoger(&mut self) -> Vec<Vuelta> {
        self.rx.try_iter().collect()
    }

    /// Si algo esta en camino (la ventana mira mas a menudo).
    pub fn ocupado(&self) -> bool {
        self.indice.is_none()
            || !self.bajando.is_empty()
            || (self.viendo.is_some() && self.vistas.is_none())
    }

    pub fn quitar(&mut self, id: &str) -> Vec<FiguraGuardada> {
        self.descargados.remove(id);
        crate::figuras_del_servidor::quitar(&self.raiz, id)
    }

    pub fn vistas(&self) -> &[FiguraGuardada] {
        match &self.vistas {
            Some(Ok(v)) => v,
            _ => &[],
        }
    }
}

/// Los ids de las figuras de serie que trae el PC (`figuras_de_serie`),
/// calculados una vez.
fn de_fabrica() -> &'static HashSet<String> {
    static IDS: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    IDS.get_or_init(|| {
        pindesk_motor2d::figuras_de_serie::catalogo()
            .into_iter()
            .map(|f| f.id)
            .collect()
    })
}

fn kb(bytes: u64) -> u64 {
    (bytes / 1024).max(1)
}

/// **Lo que llego de la red**, ya en la ventana: la biblioteca cambia aqui.
pub(super) fn atender(e: &mut Estado, ancho_rejilla: f32, s: f32, t: &Catalogo) -> bool {
    let Some(sv) = e.servidor.as_mut() else {
        return false;
    };
    let vueltas = sv.recoger();
    if vueltas.is_empty() {
        return false;
    }
    let mut rehacer = false;
    for v in vueltas {
        match v {
            Vuelta::Indice(r) => {
                if let Some(sv) = e.servidor.as_mut() {
                    sv.indice = Some(r);
                }
            }
            Vuelta::Descargado(p, r) => {
                if let Some(sv) = e.servidor.as_mut() {
                    sv.bajando.remove(&p.id);
                }
                let mut a = fluent_bundle::FluentArgs::new();
                a.set("nombre", p.nombre.as_str());
                match r {
                    Ok(figuras) => {
                        if serv::fusionar(&mut e.figuras, &figuras) > 0 {
                            e.cambiada = true;
                            e.minis.clear();
                            rehacer = true;
                        }
                        if let Some(sv) = e.servidor.as_mut() {
                            sv.descargados.insert(p.id.clone());
                        }
                        a.set("n", figuras.len());
                        e.aviso = Some(t.t_args("figuras-servidor-descargado", &a));
                    }
                    Err(m) => {
                        a.set("motivo", m);
                        e.aviso = Some(t.t_args("figuras-servidor-fallo-paquete", &a));
                    }
                }
            }
            Vuelta::Visto(id, r) => {
                if let Some(sv) = e.servidor.as_mut() {
                    let es_el = sv
                        .viendo
                        .and_then(|k| sv.paquetes().get(k))
                        .is_some_and(|p| p.id == id);
                    if es_el {
                        sv.vistas = Some(r);
                        sv.minis.clear();
                    }
                }
            }
        }
    }
    if rehacer {
        e.rehacer_lista(ancho_rejilla, s);
    }
    true
}

/// **Los clics de «Más figuras».** `true` si era uno de ellos.
pub(super) fn clic(e: &mut Estado, a: Accion, ancho_rejilla: f32, s: f32, t: &Catalogo) -> bool {
    let Some(sv) = e.servidor.as_mut() else {
        return false;
    };
    match a {
        Accion::Reintentar => sv.pedir_indice(),
        Accion::VerPaquete(k) => sv.ver(k),
        Accion::Paquetes => sv.volver(),
        Accion::DescargarPaquete(k) => {
            if let Some(p) = sv.paquetes().get(k).cloned() {
                sv.descargar(vec![p]);
            }
        }
        Accion::DescargarViendo => {
            if let Some(p) = sv.viendo.and_then(|k| sv.paquetes().get(k)).cloned() {
                sv.descargar(vec![p]);
            }
        }
        Accion::DescargarTodas => {
            let faltan: Vec<Paquete> = sv
                .paquetes()
                .iter()
                .filter(|p| !sv.descargados.contains(&p.id))
                .cloned()
                .collect();
            sv.descargar(faltan);
        }
        Accion::QuitarPaquete(k) => {
            let Some(id) = sv.paquetes().get(k).map(|p| p.id.clone()) else {
                return true;
            };
            // Las que el PC ya trae de fabrica se quedan: quitar lo
            // descargado deja la biblioteca como estaba antes de bajarlo.
            let figuras: Vec<FiguraGuardada> = sv
                .quitar(&id)
                .into_iter()
                .filter(|f| !de_fabrica().contains(&f.id))
                .collect();
            if serv::quitar(&mut e.figuras, &figuras) > 0 {
                e.cambiada = true;
                e.minis.clear();
                e.elegida = None;
                e.rehacer_lista(ancho_rejilla, s);
            }
        }
        Accion::Marcar(i) => {
            if !sv.marcadas.remove(&i) {
                sv.marcadas.insert(i);
            }
        }
        Accion::AnadirAMias => {
            let mut orden: Vec<usize> = sv.marcadas.iter().copied().collect();
            orden.sort_unstable();
            let elegidas: Vec<FiguraGuardada> = orden
                .iter()
                .filter_map(|i| sv.vistas().get(*i).cloned())
                .collect();
            sv.marcadas.clear();
            let n = serv::anadir_a_mias(&mut e.figuras, &elegidas);
            e.aviso = Some(if n == 0 {
                t.t("figuras-servidor-ya-estaban")
            } else {
                e.cambiada = true;
                e.rehacer_lista(ancho_rejilla, s);
                let mut a = fluent_bundle::FluentArgs::new();
                a.set("n", n);
                t.t_args("figuras-servidor-anadidas", &a)
            });
        }
        _ => return false,
    }
    true
}

/// **Subir SVG**: el dialogo de abrir (varios a la vez) y cada uno, a «Mis
/// figuras». La del mismo nombre se sustituye (como guardar una seleccion).
pub(super) fn subir_svg(
    e: &mut Estado,
    hwnd: windows::Win32::Foundation::HWND,
    ancho_rejilla: f32,
    s: f32,
    t: &Catalogo,
) {
    let rutas = pindesk_shell::elegir::pedir_svg(hwnd);
    if rutas.is_empty() {
        return;
    }
    let mut bien = 0;
    let mut fallos = Vec::new();
    for r in crate::figuras_del_servidor::leer_svgs(&rutas) {
        match r {
            Ok(f) => {
                match e
                    .figuras
                    .iter()
                    .position(|x| x.nombre.eq_ignore_ascii_case(&f.nombre))
                {
                    Some(i) => {
                        e.figuras[i] = f;
                        e.minis.remove(&i);
                    }
                    None => e.figuras.push(f),
                }
                bien += 1;
            }
            Err(m) => fallos.push(m),
        }
    }
    let mut partes = Vec::new();
    if bien > 0 {
        e.cambiada = true;
        // Lo subido, a la vista: «Mis figuras», sin buscar.
        e.consulta.poner("");
        e.cat = e.cats.iter().position(|c| c == &e.mis);
        e.en_servidor = false;
        e.rehacer_lista(ancho_rejilla, s);
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("n", bien);
        partes.push(t.t_args("figuras-svg-subidas", &a));
    }
    partes.extend(fallos);
    e.aviso = Some(partes.join("\n"));
}

/// Sube las miniaturas de las figuras del paquete abierto que falten.
pub(super) fn subir_miniaturas(e: &mut Estado, motor: &MotorRender, lado: u32) {
    let Some(sv) = e.servidor.as_mut() else {
        return;
    };
    let figuras = sv.vistas().to_vec();
    if figuras.is_empty() || sv.minis.len() == figuras.len() {
        return;
    }
    let imgs = super::miniaturas(&figuras, lado);
    for (i, img) in imgs.into_iter().enumerate() {
        if sv.minis.contains_key(&i) {
            continue;
        }
        if let Some(img) = img
            && let Ok(b) = motor.bitmap_desde_pixeles(img.ancho, img.alto, &img.pixeles)
        {
            sv.minis.insert(i, (b, img.ancho, img.alto));
        }
    }
}

// --------------------------------------------------------------- pintar

const FILA: f32 = 64.0;

/// Lo de en medio: la lista de paquetes o, abierto uno, sus figuras.
pub(super) fn pintar_rejilla(e: &mut Estado, p: &Pintor, z: RectF, s: f32, t: &Catalogo) {
    let Some(sv) = e.servidor.as_ref() else {
        return;
    };
    let m = d::MARGEN * 1.25 * s;
    let tam = d::LETRA_CUERPO * s;
    let mensaje = |e: &mut Estado, texto: &str, reintentar: bool| {
        let y = z.y + z.alto / 2.0 - 30.0 * s;
        let ancho = z.ancho - 4.0 * m;
        let (_, th) = p.medir_texto_ajustado(texto, tam, ancho);
        p.texto_ajustado(texto, z.x + 2.0 * m, y, tam, ancho, d::pal().gris);
        if reintentar {
            let b = RectF {
                x: z.x + (z.ancho - 160.0 * s) / 2.0,
                y: y + th + 16.0 * s,
                ancho: 160.0 * s,
                alto: d::BOTON * s,
            };
            boton_v2(
                p,
                &mut e.botones,
                b,
                Accion::Reintentar,
                Some(&mi::REPLAY),
                &t.t("figuras-servidor-reintentar"),
                None,
                Some(d::pal().caja),
                d::pal().texto,
                s,
            );
        }
    };
    match &sv.indice {
        None => return mensaje(e, &t.t("figuras-servidor-cargando"), false),
        Some(Err(m)) => {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("motivo", m.as_str());
            let texto = t.t_args("figuras-servidor-fallo", &a);
            return mensaje(e, &texto, true);
        }
        Some(Ok(_)) => {}
    }
    if sv.viendo.is_some() {
        pintar_vistas(e, p, z, s, t);
    } else {
        pintar_paquetes(e, p, z, s, t);
    }
}

fn pintar_paquetes(e: &mut Estado, p: &Pintor, z: RectF, s: f32, t: &Catalogo) {
    let Some(sv) = e.servidor.as_ref() else {
        return;
    };
    let paquetes = sv.paquetes().to_vec();
    let descargados = sv.descargados.clone();
    let bajando = sv.bajando.clone();
    let scroll = sv.scroll;
    let m = d::MARGEN * 1.25 * s;
    let fila = FILA * s;
    let boton_h = d::BOTON * s * 0.9;
    let (x, ancho) = (z.x + m, z.ancho - 2.0 * m);
    let mut y = z.y + m - scroll;
    let alto_total = m + fila + paquetes.len() as f32 * fila + m;
    p.con_recorte(z, |p| {
        // Arriba: cuantas hay y «Descargar todas».
        let hay: usize = paquetes
            .iter()
            .filter(|q| descargados.contains(&q.id))
            .count();
        let mut a = fluent_bundle::FluentArgs::new();
        a.set("descargadas", hay);
        a.set("total", paquetes.len());
        a.set("figuras", paquetes.iter().map(|q| q.n).sum::<usize>());
        let resumen = t.t_args("figuras-servidor-resumen", &a);
        let tam = d::LETRA_SECUNDARIO * s;
        p.texto(
            &resumen,
            x,
            y + (fila - 18.0 * s) / 2.0,
            tam,
            d::pal().cuerpo,
        );
        let faltan: Vec<&Paquete> = paquetes
            .iter()
            .filter(|q| !descargados.contains(&q.id))
            .collect();
        if !faltan.is_empty() && bajando.is_empty() {
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("kb", faltan.iter().map(|q| kb(q.bytes)).sum::<u64>());
            let rotulo = t.t_args("figuras-servidor-descargar-todas", &a);
            let w = p.medir_texto(&rotulo, tam).0 + 56.0 * s;
            let b = RectF {
                x: x + ancho - w,
                y: y + (fila - boton_h) / 2.0,
                ancho: w,
                alto: boton_h,
            };
            if let Some(b) = cortar(b, z) {
                boton_v2(
                    p,
                    &mut e.botones,
                    b,
                    Accion::DescargarTodas,
                    Some(&mi::FILE_DOWNLOAD),
                    &rotulo,
                    None,
                    Some(d::pal().relleno),
                    Color::BLANCO,
                    s,
                );
            }
        }
        y += fila;
        for (k, q) in paquetes.iter().enumerate() {
            let caja = RectF {
                x,
                y,
                ancho,
                alto: fila - 4.0 * s,
            };
            if caja.y > z.y + z.alto || caja.y + caja.alto < z.y {
                y += fila;
                continue;
            }
            let encima = dentro(caja, e.botones.raton) && dentro(z, e.botones.raton);
            p.rellenar_redondeado(
                caja,
                d::RADIO_TARJETA * s,
                if encima {
                    d::pal().tarjeta_encima
                } else {
                    d::pal().tarjeta
                },
            );
            let esta = descargados.contains(&q.id);
            let tam_n = d::LETRA_CUERPO * s;
            let botones_w = 300.0 * s;
            let texto_w = (ancho - botones_w - 28.0 * s).max(60.0 * s);
            p.texto(
                &recortar(p, &q.nombre, tam_n, texto_w),
                x + 14.0 * s,
                y + 10.0 * s,
                tam_n,
                d::pal().texto,
            );
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("n", q.n);
            a.set("kb", kb(q.bytes));
            let mut sub = t.t_args("figuras-servidor-paquete", &a);
            if esta {
                sub = format!("{sub} · {}", t.t("figuras-servidor-descargada"));
            }
            p.texto(
                &recortar(p, &sub, tam, texto_w),
                x + 14.0 * s,
                y + 34.0 * s,
                tam,
                if esta { d::pal().enlace } else { d::pal().gris },
            );
            // A la derecha: ver y, al lado, descargar o quitar.
            let by = y + (caja.alto - boton_h) / 2.0;
            let bw = 140.0 * s;
            let segundo = RectF {
                x: x + ancho - 10.0 * s - bw,
                y: by,
                ancho: bw,
                alto: boton_h,
            };
            let primero = RectF {
                x: segundo.x - 8.0 * s - bw,
                ..segundo
            };
            if let Some(b) = cortar(primero, z) {
                boton_v2(
                    p,
                    &mut e.botones,
                    b,
                    Accion::VerPaquete(k),
                    Some(&mi::VISIBILITY),
                    &t.t("figuras-servidor-ver"),
                    None,
                    Some(d::pal().caja),
                    d::pal().texto,
                    s,
                );
            }
            if bajando.contains(&q.id) {
                let r = t.t("figuras-servidor-bajando");
                let (tw, th) = p.medir_texto(&r, tam);
                p.texto(
                    &r,
                    segundo.x + (segundo.ancho - tw) / 2.0,
                    segundo.y + (segundo.alto - th) / 2.0,
                    tam,
                    d::pal().gris,
                );
            } else if let Some(b) = cortar(segundo, z) {
                if esta {
                    boton_v2(
                        p,
                        &mut e.botones,
                        b,
                        Accion::QuitarPaquete(k),
                        Some(&mi::DELETE),
                        &t.t("figuras-servidor-quitar"),
                        None,
                        None,
                        d::pal().rojo_texto,
                        s,
                    );
                } else {
                    boton_v2(
                        p,
                        &mut e.botones,
                        b,
                        Accion::DescargarPaquete(k),
                        Some(&mi::FILE_DOWNLOAD),
                        &t.t("figuras-servidor-descargar"),
                        None,
                        Some(d::pal().relleno),
                        Color::BLANCO,
                        s,
                    );
                }
            }
            y += fila;
        }
    });
    if let Some(sv) = e.servidor.as_mut() {
        sv.alto = alto_total;
    }
}

fn pintar_vistas(e: &mut Estado, p: &Pintor, z: RectF, s: f32, t: &Catalogo) {
    let Some(sv) = e.servidor.as_ref() else {
        return;
    };
    let tam = d::LETRA_CUERPO * s;
    match &sv.vistas {
        None => {
            let msg = t.t("figuras-servidor-cargando");
            crate::ventanita::centrado_en(p, &msg, z, z.y + z.alto / 2.0, tam, d::pal().gris);
            return;
        }
        Some(Err(m)) => {
            let ancho = z.ancho - 4.0 * d::MARGEN * s;
            p.texto_ajustado(
                m,
                z.x + 2.0 * d::MARGEN * s,
                z.y + z.alto / 2.0,
                tam,
                ancho,
                d::pal().rojo_texto,
            );
            return;
        }
        Some(Ok(_)) => {}
    }
    let figuras = sv.vistas().to_vec();
    let marcadas = sv.marcadas.clone();
    let scroll = sv.scroll;
    let (m, hueco) = (d::MARGEN * 1.25 * s, d::HUECO_GRANDE * 1.4 * s);
    let celda_w = super::CELDA * s;
    let celda_h = (super::MINI_ALTO + super::NOMBRE_ALTO) * s;
    let columnas = (((z.ancho - 2.0 * m + hueco) / (celda_w + hueco)).floor() as usize).max(1);
    let celda_w =
        ((z.ancho - 2.0 * m - hueco * (columnas - 1) as f32) / columnas as f32).max(celda_w * 0.6);
    let pista_h = 34.0 * s;
    let filas = figuras.len().div_ceil(columnas);
    let alto_total = m + pista_h + filas as f32 * (celda_h + hueco) + m;
    p.con_recorte(z, |p| {
        p.texto(
            &t.t("figuras-servidor-elegir-pista"),
            z.x + m,
            z.y + m - scroll,
            d::LETRA_SECUNDARIO * s,
            d::pal().cuerpo,
        );
        for (i, f) in figuras.iter().enumerate() {
            let (fila, col) = (i / columnas, i % columnas);
            let c = RectF {
                x: z.x + m + (celda_w + hueco) * col as f32,
                y: z.y + m + pista_h + (celda_h + hueco) * fila as f32 - scroll,
                ancho: celda_w,
                alto: celda_h,
            };
            if c.y > z.y + z.alto || c.y + c.alto < z.y {
                continue;
            }
            let marcada = marcadas.contains(&i);
            let encima = dentro(c, e.botones.raton) && dentro(z, e.botones.raton);
            if marcada {
                p.rellenar_redondeado(
                    encoger(c, -3.0 * s),
                    d::RADIO_TARJETA * s + 3.0 * s,
                    d::pal().acento,
                );
                p.rellenar_redondeado(
                    encoger(c, -s),
                    d::RADIO_TARJETA * s + 1.0 * s,
                    d::pal().fondo,
                );
            }
            p.rellenar_redondeado(
                c,
                d::RADIO_TARJETA * s,
                if encima {
                    d::pal().tarjeta_encima
                } else {
                    d::pal().tarjeta
                },
            );
            let papel = encoger(
                RectF {
                    alto: super::MINI_ALTO * s,
                    ..c
                },
                10.0 * s,
            );
            p.rellenar_redondeado(papel, 8.0 * s, crate::caja_dibujo::hex(0xF2F2F5));
            if let Some((b, w, h)) = e.servidor.as_ref().and_then(|sv| sv.minis.get(&i)) {
                p.bitmap(
                    b,
                    encajar(encoger(papel, 8.0 * s), *w as f32, *h as f32),
                    None,
                    false,
                );
            }
            // La casilla de marcar, arriba a la izquierda.
            let lado = 26.0 * s;
            p.icono(
                if marcada {
                    &mi::CHECK_BOX
                } else {
                    &mi::CHECK_BOX_OUTLINE_BLANK
                },
                RectF {
                    x: papel.x + 6.0 * s,
                    y: papel.y + 6.0 * s,
                    ancho: lado,
                    alto: lado,
                },
                if marcada {
                    d::pal().acento
                } else {
                    d::pal().gris
                },
            );
            let tam_n = d::LETRA_SECUNDARIO * s;
            let nombre = serv::nombre_corto(&f.nombre);
            let corto = recortar(p, nombre, tam_n, c.ancho - 20.0 * s);
            let (_, th) = p.medir_texto(&corto, tam_n);
            p.texto(
                &corto,
                c.x + 10.0 * s,
                c.y + super::MINI_ALTO * s + (super::NOMBRE_ALTO * s - th) / 2.0 - 4.0 * s,
                tam_n,
                if marcada {
                    d::pal().texto
                } else {
                    d::pal().cuerpo
                },
            );
            if let Some(zc) = cortar(c, z) {
                e.botones.zona(zc, Accion::Marcar(i));
            }
        }
    });
    if let Some(sv) = e.servidor.as_mut() {
        sv.alto = alto_total;
    }
}

/// El panel de la derecha en «Más figuras».
pub(super) fn pintar_panel(e: &mut Estado, p: &Pintor, z: RectF, s: f32, t: &Catalogo) {
    let Some(sv) = e.servidor.as_ref() else {
        return;
    };
    let m = d::MARGEN * s * 1.25;
    let x = z.x + m;
    let ancho = z.ancho - 2.0 * m;
    let mut y = z.y + m;
    let boton_h = d::BOTON * s;
    let tam = d::LETRA_SECUNDARIO * s;
    let viendo = sv.viendo.and_then(|k| sv.paquetes().get(k).cloned());
    let marcadas = sv.marcadas.len();
    let descargado = viendo
        .as_ref()
        .is_some_and(|q| sv.descargados.contains(&q.id));
    let bajando = viendo.as_ref().is_some_and(|q| sv.bajando.contains(&q.id));
    let fin = z.y + z.alto - m;
    match viendo {
        Some(q) => {
            let tam_t = d::LETRA_TITULO_TARJETA * s * 1.15;
            p.texto(
                &recortar(p, &q.nombre, tam_t, ancho),
                x,
                y,
                tam_t,
                d::pal().texto,
            );
            y += 28.0 * s;
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("n", q.n);
            a.set("kb", kb(q.bytes));
            p.texto(
                &t.t_args("figuras-servidor-paquete", &a),
                x,
                y,
                tam,
                d::pal().gris,
            );
            y += 34.0 * s;
            let mut a = fluent_bundle::FluentArgs::new();
            a.set("n", marcadas);
            boton_v2(
                p,
                &mut e.botones,
                RectF {
                    x,
                    y,
                    ancho,
                    alto: boton_h,
                },
                Accion::AnadirAMias,
                Some(&mi::LIBRARY_ADD),
                &t.t_args("figuras-servidor-anadir", &a),
                None,
                Some(if marcadas > 0 {
                    d::pal().relleno
                } else {
                    d::pal().caja
                }),
                if marcadas > 0 {
                    Color::BLANCO
                } else {
                    d::pal().gris
                },
                s,
            );
            y += boton_h + d::HUECO * s;
            if !descargado && !bajando {
                boton_v2(
                    p,
                    &mut e.botones,
                    RectF {
                        x,
                        y,
                        ancho,
                        alto: boton_h,
                    },
                    Accion::DescargarViendo,
                    Some(&mi::FILE_DOWNLOAD),
                    &t.t("figuras-servidor-descargar-todo"),
                    None,
                    Some(d::pal().caja),
                    d::pal().texto,
                    s,
                );
                y += boton_h + d::HUECO * s;
            }
            let _ = y;
            boton_v2(
                p,
                &mut e.botones,
                RectF {
                    x,
                    y: fin - boton_h,
                    ancho,
                    alto: boton_h,
                },
                Accion::Paquetes,
                Some(&mi::ARROW_BACK),
                &t.t("figuras-servidor-paquetes"),
                Some("Esc"),
                None,
                d::pal().texto,
                s,
            );
        }
        None => {
            let texto = t.t("figuras-servidor-explica");
            let (_, th) = p.medir_texto_ajustado(&texto, tam, ancho);
            p.texto_ajustado(&texto, x, y, tam, ancho, d::pal().cuerpo);
            y += th + m;
            let _ = y;
        }
    }
    // Lo ultimo que paso (descargado, añadidas, un fallo), encima del boton
    // de abajo.
    if let Some(aviso) = e.aviso.clone() {
        let (_, th) = p.medir_texto_ajustado(&aviso, tam, ancho);
        let y = fin - boton_h - d::HUECO_GRANDE * s - th;
        p.texto_ajustado(&aviso, x, y, tam, ancho, d::pal().enlace);
    }
}
