//! **«Mias»: las figuras propias y la foto** (Android `9d8453b7` y
//! `4813c2ee`, 4 y 5-dic-2026): la tercera pestana del panel de piezas.
//!
//! - Las figuras son PNG en `<datos>/figuras-propias/` (la carpeta del movil
//!   y la que viaja al sincronizar, `pindesk_sincro::figuras`). Llegan con
//!   «Anadir la mia» (un fichero), con Ctrl+V, soltando un fichero encima del
//!   lienzo o con la tarjeta **«Pegar el recorte que copiaste»**, que sale
//!   arriba con su miniatura cuando hay una imagen en el portapapeles y no se
//!   vuelve a ofrecer la misma (`OfertaDelPortapapeles`).
//! - Lo que llega **con transparencia** se guarda tal cual (un PNG que ya
//!   cabe, byte a byte); lo **opaco** abre el [`Taller`]: recortar, rodear
//!   con el raton, quitar el fondo, solo las lineas y el pincel de retoque,
//!   con la rueda para acercar y el damero debajo. Nada de aprendizaje
//!   automatico: la cuenta es `pindesk_motor2d::figuras_propias::recortes`.
//! - Un clic en una la coge; un clic en el documento la pone **como una
//!   imagen normal** (se mueve, se agranda y se gira como las demas). El boton
//!   derecho abre su menu: **«Compartir»** (PNG) primero, «Compartir en SVG»
//!   (si es vectorial) y «en PDF» con el panel Compartir de Windows, y
//!   borrarla (Android `246201d8`). Pegar dos veces lo mismo no la duplica.
//! - **«Foto»**: una foto de un fichero, derecha segun su EXIF
//!   (`pindesk_codec::cargar`) y reducida a 2048 px, que se pone igual. Va al
//!   PDF exportado como cualquier imagen del lienzo.
//!
//! Solo el lienzo sabe guardar imagenes (`ImagenesLienzo`): en el lector de
//! PDF la pestana lo dice y no deja poner nada, pero ensena las figuras
//! (para «Ver» lo recien tomado y compartirlo).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use pindesk_codec::ImagenRgba;
use pindesk_motor2d::figuras_propias::foto;
use pindesk_motor2d::figuras_propias::libreria::{
    self, Destino, Figura, FormatoAlCompartir, OfertaDelPortapapeles,
};
use pindesk_motor2d::figuras_propias::recortes::{
    self, AjustesDeFigura, EfectoDeFigura, LADO_MAXIMO, Mapa, RecorteEnFracciones, Resultado,
    TrazoDeRetoque,
};
use pindesk_render::{Color, Interpolacion, Pintor, RectF};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

use super::{Accion, Dibujo, Montaje, boton, dentro, pintar_dibujo, t, tonos};

/// Lo que dura un aviso de «Mias».
const AVISO: std::time::Duration = std::time::Duration::from_millis(2500);
/// El lado de las miniaturas, en pixeles de la imagen.
const LADO_MINIATURA: u32 = 192;

/// Lo cogido para poner con un clic en el documento.
pub(super) enum Elegida {
    /// Una figura de la libreria, por su id.
    Figura(String),
    /// Una foto ya leida, derecha y reducida.
    Foto(ImagenRgba),
}

/// Lo que se pone con el clic: una imagen, o una figura vectorial (lo
/// tomado de un PDF), que el lienzo pinta en vectores.
pub(super) enum PorPoner {
    Imagen(ImagenRgba),
    Vectorial(std::sync::Arc<crate::figura_vectorial::Vectorial>),
}

/// Lo que se pide abrir con el cuadro de Windows (fuera del panel: el
/// cuadro es modal y no puede abrirse con el panel prestado).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pedido {
    Figura,
    Foto,
}

/// La imagen que hay en el portapapeles, mirada con su marca.
pub(super) struct Copiada {
    marca: u64,
    imagen: ImagenRgba,
    png: Option<Vec<u8>>,
    transparente: bool,
}

/// Un bitmap subido a un motor (los motores se pierden y se rehacen).
struct Subido {
    motor: usize,
    clave: u64,
    bitmap: Option<Bitmap>,
}

/// Un bitmap subido y lo que mide (en pixeles de la imagen).
pub(super) type Bitmap = (ID2D1Bitmap1, (f32, f32));

fn motor_de(p: &Pintor) -> usize {
    std::ptr::from_ref(p.motor()) as usize
}

/// Sube `imagen` a la GPU (con su alfa).
fn subir(p: &Pintor, imagen: &ImagenRgba) -> Option<Bitmap> {
    p.motor()
        .bitmap_desde_pixeles_premultiplicado(imagen.ancho, imagen.alto, &imagen.pixeles)
        .inspect_err(|e| tracing::warn!(?e, "no se pudo subir una figura propia"))
        .ok()
        .map(|b| (b, (imagen.ancho as f32, imagen.alto as f32)))
}

/// `imagen` con su lado mayor a `lado` como mucho.
fn reducida_a(imagen: ImagenRgba, lado: u32) -> Option<ImagenRgba> {
    let (w, h) =
        recortes::medida_reducida(imagen.ancho as usize, imagen.alto as usize, lado as usize);
    if (w as u32, h as u32) == (imagen.ancho, imagen.alto) {
        return Some(imagen);
    }
    pindesk_codec::redimensionar(imagen, w as u32, h as u32)
        .inspect_err(|e| tracing::warn!(?e, "no se pudo reducir una figura propia"))
        .ok()
}

fn mapa_de(imagen: &ImagenRgba) -> Option<Mapa> {
    Mapa::de_rgba(imagen.ancho as usize, imagen.alto as usize, &imagen.pixeles)
}

fn imagen_de(m: &Mapa) -> ImagenRgba {
    ImagenRgba {
        ancho: m.ancho as u32,
        alto: m.alto as u32,
        pixeles: m.a_rgba(),
    }
}

/// `m` con su lado mayor a [`LADO_MAXIMO`] como mucho.
fn reducido(m: Mapa) -> Mapa {
    let (w, h) = recortes::medida_reducida(m.ancho, m.alto, LADO_MAXIMO);
    if (w, h) == (m.ancho, m.alto) {
        m
    } else {
        recortes::reducir(&m, w, h)
    }
}

fn ahora_ms() -> i64 {
    super::ahora_ms()
}

/// La carpeta de las figuras propias de este PC.
fn carpeta_de_datos() -> PathBuf {
    libreria::carpeta(&crate::biblioteca_figuras::raiz_de_datos())
}

#[derive(Default)]
pub(super) struct Mias {
    carpeta: Option<PathBuf>,
    pub figuras: Vec<Figura>,
    /// La hora de la carpeta cuando se leyo (la sincro anade y borra).
    leidas: Option<Option<SystemTime>>,
    pub elegida: Option<Elegida>,
    miniaturas: HashMap<String, Subido>,
    oferta: OfertaDelPortapapeles,
    /// La secuencia del portapapeles de lo ultimo mirado.
    mirado: Option<u32>,
    copiada: Option<Copiada>,
    copiada_subida: Option<Subido>,
    pub taller: Option<Taller>,
    aviso: Option<(String, Instant)>,
    /// Si el anfitrion sabe poner imagenes (el lienzo si, el PDF no).
    pub con_imagenes: bool,
    /// El cuadro de Windows que hay que abrir, y donde se pidio.
    pub pedido: Option<(Pedido, pindesk_geom::Punto)>,
    /// La figura con su menu (boton derecho) abierto.
    pub menu_de: Option<String>,
    /// La figura que hay que compartir (con el panel de Windows, fuera del
    /// panel prestado), en que formato y donde se pidio.
    pub compartir: Option<(String, FormatoAlCompartir, pindesk_geom::Punto)>,
}

impl Mias {
    fn carpeta(&mut self) -> PathBuf {
        self.carpeta.get_or_insert_with(carpeta_de_datos).clone()
    }

    /// Las figuras al dia con su carpeta.
    pub fn al_dia(&mut self) {
        let c = self.carpeta();
        let hora = std::fs::metadata(&c).and_then(|m| m.modified()).ok();
        if self.leidas == Some(hora) {
            return;
        }
        self.figuras = libreria::todas(&c);
        let vivas: std::collections::HashSet<&str> =
            self.figuras.iter().map(|f| f.id.as_str()).collect();
        self.miniaturas.retain(|id, _| vivas.contains(id.as_str()));
        if let Some(Elegida::Figura(id)) = &self.elegida
            && !vivas.contains(id.as_str())
        {
            self.elegida = None;
        }
        self.leidas = Some(hora);
    }

    /// Que la siguiente vez se lea la carpeta aunque su hora no cambie (lo
    /// recien guardado en el mismo segundo).
    pub fn releer(&mut self) {
        self.leidas = None;
    }

    pub fn avisar(&mut self, texto: String) {
        self.aviso = Some((texto, Instant::now()));
    }

    pub fn aviso(&self) -> Option<&str> {
        self.aviso
            .as_ref()
            .filter(|(_, cuando)| cuando.elapsed() < AVISO)
            .map(|(t, _)| t.as_str())
    }

    /// **Mira el portapapeles** si cambio desde la ultima vez (por su
    /// secuencia): el PNG tal cual si lo hay; si no, la imagen.
    pub fn mirar_portapapeles(&mut self) {
        let s = pindesk_codec::portapapeles::secuencia();
        if self.mirado == Some(s) {
            return;
        }
        self.mirado = Some(s);
        self.copiada = leer_portapapeles(s as u64);
        self.copiada_subida = None;
    }

    /// La imagen del portapapeles, si toca ofrecerla.
    fn ofrecida(&self) -> Option<&Copiada> {
        self.copiada
            .as_ref()
            .filter(|c| self.oferta.ofrecer(true, c.marca))
    }

    /// **Pegar** (la tarjeta o Ctrl+V): lo que haya ahora en el
    /// portapapeles.
    pub fn pegar(&mut self) {
        self.mirado = None;
        self.mirar_portapapeles();
        match self.copiada.take() {
            Some(c) => {
                self.oferta.hecho(c.marca);
                self.llega(c.imagen, c.png);
            }
            None => self.avisar(t("figp-sin-imagen-portapapeles")),
        }
    }

    /// «Ahora no»: la tarjeta no vuelve a salir con esa imagen.
    pub fn descartar(&mut self) {
        if let Some(c) = &self.copiada {
            self.oferta.hecho(c.marca);
        }
    }

    /// **Un fichero** (elegido o soltado encima) para la libreria.
    pub fn llega_fichero(&mut self, ruta: &Path) {
        match pindesk_codec::cargar(ruta) {
            Ok(imagen) => {
                let png = std::fs::read(ruta).ok().filter(|b| libreria::es_png(b));
                self.llega(imagen, png);
            }
            Err(e) => {
                tracing::warn!(?e, "figura propia ilegible");
                self.avisar(t("figp-no-se-lee"));
            }
        }
    }

    /// **Una foto** para poner: derecha, reducida y en la mano.
    pub fn llega_foto(&mut self, ruta: &Path) {
        let foto = pindesk_codec::cargar(ruta)
            .inspect_err(|e| tracing::warn!(?e, "foto ilegible"))
            .ok()
            .filter(|i| i.ancho > 0 && i.alto > 0)
            .and_then(|i| reducida_a(i, foto::LADO_DE_FOTO as u32));
        match foto {
            Some(f) => {
                self.elegida = Some(Elegida::Foto(f));
                self.avisar(t("figp-foto-elegida"));
            }
            None => self.avisar(t("figp-no-se-lee")),
        }
    }

    /// **Lo que llega**: con transparencia se guarda (los bytes del PNG si
    /// ya cabe); opaco, al taller.
    fn llega(&mut self, imagen: ImagenRgba, png: Option<Vec<u8>>) {
        let Some(mapa) = mapa_de(&imagen) else {
            self.avisar(t("figp-no-se-lee"));
            return;
        };
        match libreria::destino_de(mapa.con_transparencia()) {
            Destino::TalCual => {
                let bytes = match png {
                    Some(b) if libreria::png_listo(&b, true, mapa.ancho, mapa.alto) => Some(b),
                    _ => pindesk_codec::codificar_png(&imagen_de(&reducido(mapa))).ok(),
                };
                match bytes {
                    Some(b) => self.guardar(&b),
                    None => self.avisar(t("figp-no-se-lee")),
                }
            }
            Destino::Taller => self.taller = Some(Taller::nuevo(reducido(mapa))),
        }
    }

    /// Guarda un PNG en la libreria (o coge el que ya era igual).
    fn guardar(&mut self, png: &[u8]) {
        let c = self.carpeta();
        match libreria::guardar_png(&c, png, ahora_ms()) {
            Ok((f, _nueva)) => {
                self.elegida = Some(Elegida::Figura(f.id));
                self.leidas = None;
                self.avisar(t("figp-guardada"));
            }
            Err(e) => {
                tracing::warn!(?e, "no se pudo guardar la figura propia");
                self.avisar(t("figp-no-se-lee"));
            }
        }
    }

    /// **«Guardar» del taller**: lo hecho, a la libreria.
    pub fn guardar_el_taller(&mut self) {
        let Some(taller) = self.taller.take() else {
            return;
        };
        let r = recortes::procesar(&taller.original, &taller.ajustes);
        if !r.mapa.px.iter().any(|p| (p >> 24) > 0) {
            // Todo borrado: nada que guardar.
            self.taller = Some(taller);
            return;
        }
        match pindesk_codec::codificar_png(&imagen_de(&r.mapa)) {
            Ok(png) => self.guardar(&png),
            Err(e) => {
                tracing::warn!(?e, "no se pudo codificar la figura propia");
                self.avisar(t("figp-no-se-lee"));
            }
        }
    }

    pub fn borrar(&mut self, id: &str) {
        let c = self.carpeta();
        if libreria::borrar(&c, id) {
            self.leidas = None;
            if matches!(&self.elegida, Some(Elegida::Figura(e)) if e == id) {
                self.elegida = None;
            }
        }
    }

    pub fn elegir(&mut self, id: String) {
        self.elegida = Some(Elegida::Figura(id));
        self.menu_de = None;
    }

    /// **Lo que se pone** con el clic: la imagen y el lado mayor con el que
    /// entra en el dibujo (unidades de la capa a escala 1).
    pub fn para_poner(&mut self) -> Option<(PorPoner, f32)> {
        match self.elegida.as_ref()? {
            Elegida::Foto(f) => Some((PorPoner::Imagen(f.clone()), foto::ANCHO_DE_FOTO)),
            Elegida::Figura(id) => {
                let figura = self.figuras.iter().find(|f| &f.id == id)?;
                let ruta = figura.ruta.clone();
                if figura.vectorial() {
                    return match crate::figura_vectorial::de_fichero(&ruta) {
                        Some(v) => Some((PorPoner::Vectorial(v), foto::ANCHO_DE_FIGURA)),
                        None => {
                            self.avisar(t("figp-no-se-lee"));
                            None
                        }
                    };
                }
                match pindesk_codec::cargar(&ruta) {
                    Ok(i) => Some((PorPoner::Imagen(i), foto::ANCHO_DE_FIGURA)),
                    Err(e) => {
                        tracing::warn!(?e, "figura propia ilegible");
                        self.avisar(t("figp-no-se-lee"));
                        None
                    }
                }
            }
        }
    }

    /// Ya puesta: la foto se suelta (la figura se queda, para poner otra).
    pub fn puesta(&mut self) {
        if matches!(self.elegida, Some(Elegida::Foto(_))) {
            self.elegida = None;
        }
    }

    /// La miniatura de la figura `id`, subida (o `None` si no se lee).
    fn miniatura(&mut self, p: &Pintor, id: &str) -> Option<Bitmap> {
        let motor = motor_de(p);
        if let Some(s) = self.miniaturas.get(id)
            && s.motor == motor
        {
            return s.bitmap.clone();
        }
        let ruta = self.figuras.iter().find(|f| f.id == id)?.ruta.clone();
        // Una figura vectorial, pintada a la medida de la miniatura.
        let leida = match crate::figura_vectorial::de_fichero(&ruta) {
            Some(v) => crate::figura_vectorial::reserva_a_lado(&v, LADO_MINIATURA),
            None => pindesk_codec::cargar(&ruta).ok(),
        };
        let bitmap = leida
            .and_then(|i| reducida_a(i, LADO_MINIATURA))
            .and_then(|i| subir(p, &i));
        self.miniaturas.insert(
            id.to_string(),
            Subido {
                motor,
                clave: 0,
                bitmap: bitmap.clone(),
            },
        );
        bitmap
    }

    /// La miniatura de lo copiado.
    fn miniatura_copiada(&mut self, p: &Pintor) -> Option<Bitmap> {
        let c = self.copiada.as_ref()?;
        let motor = motor_de(p);
        if let Some(s) = &self.copiada_subida
            && s.motor == motor
            && s.clave == c.marca
        {
            return s.bitmap.clone();
        }
        let bitmap = reducida_a(c.imagen.clone(), LADO_MINIATURA).and_then(|i| subir(p, &i));
        self.copiada_subida = Some(Subido {
            motor,
            clave: c.marca,
            bitmap: bitmap.clone(),
        });
        bitmap
    }

    /// La pista de abajo con «Mias» abierta.
    pub fn pista(&self) -> String {
        if let Some(a) = self.aviso() {
            return a.to_string();
        }
        if !self.con_imagenes {
            return t("figp-solo-lienzo");
        }
        if self.elegida.is_some() {
            return t("piezas-toca");
        }
        t("figp-pista")
    }
}

/// Lo que hay en el portapapeles, si es una imagen.
fn leer_portapapeles(marca: u64) -> Option<Copiada> {
    let png = pindesk_codec::portapapeles::leer_png();
    let imagen = match &png {
        Some(b) => pindesk_codec::imagen::cargar_bytes(b).ok(),
        None => None,
    };
    let (imagen, png) = match imagen {
        Some(i) => (i, png),
        None => match pindesk_codec::portapapeles::leer()? {
            pindesk_codec::ContenidoPortapapeles::Imagen(i) => (i, None),
            pindesk_codec::ContenidoPortapapeles::Rutas(r) => {
                let ruta = r.into_iter().find(|r| {
                    r.extension()
                        .and_then(|e| e.to_str())
                        .and_then(pindesk_codec::FormatoImagen::por_extension)
                        .is_some()
                })?;
                let i = pindesk_codec::cargar(&ruta).ok()?;
                let png = std::fs::read(&ruta).ok().filter(|b| libreria::es_png(b));
                (i, png)
            }
            _ => return None,
        },
    };
    if imagen.ancho == 0 || imagen.alto == 0 {
        return None;
    }
    let transparente = mapa_de(&imagen).is_some_and(|m| m.con_transparencia());
    Some(Copiada {
        marca,
        imagen,
        png,
        transparente,
    })
}

// -------------------------------------------------------------------------
// La pestana en el panel
// -------------------------------------------------------------------------

/// Lo que se pinta con bitmap en la lista: donde y que.
pub(super) type Miniaturas = Vec<(RectF, Bitmap)>;

/// **La pestana «Mias»**: la tarjeta del portapapeles, «Anadir la mia» y
/// «Foto», y la cuadricula.
pub(super) fn pestana(mias: &mut Mias, p: &Pintor, m: &mut Montaje, miniaturas: &mut Miniaturas) {
    let tn = tonos();
    if mias.con_imagenes {
        anadir(mias, p, m, miniaturas);
    } else {
        // En el lector no se pone nada, pero las figuras se ven (para «Ver»
        // lo recien tomado) y se comparten con el boton derecho.
        m.parrafo(&t("figp-solo-lienzo"), 12.0, tn.apagada);
        m.salto(6.0);
    }
    mias.al_dia();
    if mias.figuras.is_empty() {
        if mias.con_imagenes {
            m.parrafo(&t("figp-vacia"), 12.0, tn.apagada);
        }
        return;
    }
    cuadricula(mias, p, m, miniaturas);
}

/// La tarjeta del portapapeles, «Anadir la mia» y «Foto».
fn anadir(mias: &mut Mias, p: &Pintor, m: &mut Montaje, miniaturas: &mut Miniaturas) {
    let e = m.e;
    let tn = tonos();
    mias.mirar_portapapeles();
    // La tarjeta: «Pegar el recorte que copiaste».
    if let Some(transparente) = mias.ofrecida().map(|c| c.transparente) {
        m.salto(0.0);
        let lado = 64.0 * e;
        let alto = lado + 16.0 * e;
        let tarjeta = RectF {
            x: m.x0,
            y: m.y,
            ancho: m.ancho,
            alto: alto + 34.0 * e,
        };
        m.dibujos.push(Dibujo::Tarjeta {
            r: tarjeta,
            fondo: tn.pastilla,
        });
        m.botones.push((tarjeta, Accion::Nada));
        let mini = RectF {
            x: tarjeta.x + 8.0 * e,
            y: tarjeta.y + 8.0 * e,
            ancho: lado,
            alto: lado,
        };
        if let Some(b) = mias.miniatura_copiada(p) {
            miniaturas.push((mini, b));
        }
        let x_texto = mini.x + lado + 10.0 * e;
        let ancho_texto = tarjeta.x + tarjeta.ancho - 8.0 * e - x_texto;
        let (titulo, detalle) = if transparente {
            ("figp-pegar-recorte", "figp-pegar-recorte-detalle")
        } else {
            ("figp-pegar-imagen", "figp-pegar-imagen-detalle")
        };
        m.dibujos.push(Dibujo::Parrafo {
            x: x_texto,
            y: mini.y,
            ancho: ancho_texto,
            texto: t(titulo),
            tam: 12.5 * e,
            color: tn.tinta,
        });
        m.dibujos.push(Dibujo::Parrafo {
            x: x_texto,
            y: mini.y + 34.0 * e,
            ancho: ancho_texto,
            texto: t(detalle),
            tam: 11.0 * e,
            color: tn.apagada,
        });
        m.y = tarjeta.y + alto;
        m.x = m.x0 + 8.0 * e;
        m.alto_fila = 0.0;
        m.pastilla(&t("figp-pegar"), Accion::MiaPegar, true, true, None);
        m.pastilla(
            &t("figp-descartar"),
            Accion::MiaDescartar,
            false,
            false,
            None,
        );
        m.y = tarjeta.y + tarjeta.alto;
        m.x = m.x0;
        m.alto_fila = 0.0;
        m.salto(8.0);
    }
    m.pastilla(
        &format!("＋  {}", t("figp-anadir")),
        Accion::MiaPedir(Pedido::Figura),
        false,
        true,
        None,
    );
    m.pastilla(
        &format!("🖼  {}", t("figp-foto")),
        Accion::MiaPedir(Pedido::Foto),
        matches!(mias.elegida, Some(Elegida::Foto(_))),
        true,
        None,
    );
    m.salto(6.0);
}

/// La cuadricula de las figuras.
fn cuadricula(mias: &mut Mias, p: &Pintor, m: &mut Montaje, miniaturas: &mut Miniaturas) {
    let e = m.e;
    let tn = tonos();
    let hueco = 8.0 * e;
    let columnas = ((m.ancho + hueco) / (84.0 * e + hueco)).floor().max(3.0);
    let lado = (m.ancho - hueco * (columnas - 1.0)) / columnas;
    let y0 = m.y;
    let mut fin = y0;
    let ids: Vec<String> = mias.figuras.iter().map(|f| f.id.clone()).collect();
    for (i, id) in ids.iter().enumerate() {
        let (col, fila) = ((i as f32) % columnas, (i as f32 / columnas).floor());
        let r = RectF {
            x: m.x0 + col * (lado + hueco),
            y: y0 + fila * (lado + hueco),
            ancho: lado,
            alto: lado,
        };
        let elegida = matches!(&mias.elegida, Some(Elegida::Figura(e)) if e == id);
        m.dibujos.push(Dibujo::Tarjeta {
            r,
            fondo: if elegida { tn.elegida_suave } else { tn.fondo },
        });
        if let Some(b) = mias.miniatura(p, id) {
            let pad = 6.0 * e;
            miniaturas.push((
                RectF {
                    x: r.x + pad,
                    y: r.y + pad,
                    ancho: r.ancho - 2.0 * pad,
                    alto: r.alto - 2.0 * pad,
                },
                b,
            ));
        }
        m.botones.push((r, Accion::Mia(id.clone())));
        fin = fin.max(r.y + lado + hueco);
    }
    m.x = m.x0;
    m.alto_fila = 0.0;
    m.y = fin;
}

/// Pinta `b` dentro de `r`, en proporcion y centrado, con el damero debajo
/// si `damero`.
pub(super) fn pintar_ajustada(p: &Pintor, (b, (w, h)): &Bitmap, r: RectF, e: f32, damero: bool) {
    let (w, h) = (*w, *h);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let s = (r.ancho / w).min(r.alto / h);
    let d = RectF {
        x: r.x + (r.ancho - w * s) / 2.0,
        y: r.y + (r.alto - h * s) / 2.0,
        ancho: w * s,
        alto: h * s,
    };
    if damero {
        pintar_damero(p, d, 6.0 * e);
    }
    p.bitmap_con(b, d, None, Interpolacion::Lineal);
}

/// **El damero** que ensena lo transparente.
pub(super) fn pintar_damero(p: &Pintor, r: RectF, lado: f32) {
    let claro = Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };
    let oscuro = Color {
        r: 0.86,
        g: 0.86,
        b: 0.88,
        a: 1.0,
    };
    p.rellenar(r, claro);
    let lado = lado.max(2.0);
    let (columnas, filas) = (
        (r.ancho / lado).ceil() as usize,
        (r.alto / lado).ceil() as usize,
    );
    p.con_recorte(r, |p| {
        for f in 0..filas {
            for c in (f % 2..columnas).step_by(2) {
                p.rellenar(
                    RectF {
                        x: r.x + c as f32 * lado,
                        y: r.y + f as f32 * lado,
                        ancho: lado,
                        alto: lado,
                    },
                    oscuro,
                );
            }
        }
    });
}

// -------------------------------------------------------------------------
// El taller
// -------------------------------------------------------------------------

/// Lo que hace el raton encima de la imagen del taller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Modo {
    Rodear,
    Recortar,
    Borrar,
    Devolver,
}

/// Lo que se pulsa en el taller.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Orden {
    Modo(Modo),
    Efecto(EfectoDeFigura),
    Tolerancia(i32),
    Fuerza(i32),
    /// El pincel, por este factor.
    Pincel(f64),
    QuitarLazo,
    Deshacer,
    Acercar,
    Alejar,
    Encajar,
    Guardar,
    Cancelar,
}

/// El lado del pincel de fabrica, en fraccion del lado mayor.
const PINCEL: f64 = 0.03;
/// El aumento maximo de la vista del taller.
const AUMENTO_MAXIMO: f64 = 8.0;

/// **El taller de la figura** (`EditorDeFigura` del movil), sin aprendizaje
/// automatico: todo se combina y se rehace al soltar el raton.
pub(super) struct Taller {
    original: Mapa,
    ajustes: AjustesDeFigura,
    resultado: Resultado,
    version: u64,
    historia: Vec<AjustesDeFigura>,
    pub modo: Modo,
    pincel: f64,
    /// El trazo o el recuadro que se esta haciendo, en fracciones.
    trazo: Vec<(f64, f64)>,
    arrastrando: bool,
    aumento: f64,
    /// La fraccion de la imagen que cae en el centro de la vista.
    centro: (f64, f64),
    subido_original: Option<Subido>,
    subido_resultado: Option<Subido>,
    /// Lo pintado la ultima vez: la tarjeta, la vista, donde cae la imagen
    /// entera y lo que se pulsa.
    pub tarjeta: Option<RectF>,
    vista: Option<RectF>,
    imagen: Option<RectF>,
    pub botones: Vec<(RectF, Accion)>,
}

/// **Donde cae la imagen entera** (`ancho` x `alto` px) en la `vista`, con
/// `aumento` sobre el encaje y la fraccion `centro` en el medio.
pub(super) fn encuadre(
    vista: RectF,
    ancho: usize,
    alto: usize,
    aumento: f64,
    centro: (f64, f64),
) -> RectF {
    let (w, h) = (ancho.max(1) as f64, alto.max(1) as f64);
    let s = (vista.ancho as f64 / w).min(vista.alto as f64 / h) * aumento;
    let (cx, cy) = (
        vista.x as f64 + vista.ancho as f64 / 2.0,
        vista.y as f64 + vista.alto as f64 / 2.0,
    );
    RectF {
        x: (cx - centro.0 * w * s) as f32,
        y: (cy - centro.1 * h * s) as f32,
        ancho: (w * s) as f32,
        alto: (h * s) as f32,
    }
}

/// El punto de la pantalla en fracciones de la imagen pintada en `imagen`.
pub(super) fn fraccion(imagen: RectF, (x, y): (f32, f32)) -> (f64, f64) {
    (
        ((x - imagen.x) / imagen.ancho.max(1e-3)) as f64,
        ((y - imagen.y) / imagen.alto.max(1e-3)) as f64,
    )
}

/// El recuadro de arrastrar de `a` a `b` (fracciones), dentro de la
/// imagen; `None` si es casi un punto (un clic suelto no recorta).
pub(super) fn recuadro(a: (f64, f64), b: (f64, f64)) -> Option<RecorteEnFracciones> {
    let (x1, x2) = (a.0.min(b.0).clamp(0.0, 1.0), a.0.max(b.0).clamp(0.0, 1.0));
    let (y1, y2) = (a.1.min(b.1).clamp(0.0, 1.0), a.1.max(b.1).clamp(0.0, 1.0));
    (x2 - x1 >= 0.02 && y2 - y1 >= 0.02).then(|| RecorteEnFracciones::default().con(x1, y1, x2, y2))
}

/// El centro que deja la fraccion `f` bajo el punto `q` de la vista con el
/// aumento nuevo (la rueda acerca hacia el raton).
fn centro_para(
    vista: RectF,
    ancho: usize,
    alto: usize,
    aumento: f64,
    f: (f64, f64),
    q: (f32, f32),
) -> (f64, f64) {
    let (w, h) = (ancho.max(1) as f64, alto.max(1) as f64);
    let s = (vista.ancho as f64 / w).min(vista.alto as f64 / h) * aumento;
    let cx = vista.x as f64 + vista.ancho as f64 / 2.0;
    let cy = vista.y as f64 + vista.alto as f64 / 2.0;
    (
        (f.0 - (q.0 as f64 - cx) / (w * s)).clamp(0.0, 1.0),
        (f.1 - (q.1 as f64 - cy) / (h * s)).clamp(0.0, 1.0),
    )
}

impl Taller {
    pub fn nuevo(original: Mapa) -> Taller {
        let ajustes = AjustesDeFigura::default();
        let resultado = recortes::procesar(&original, &ajustes);
        Taller {
            original,
            ajustes,
            resultado,
            version: 0,
            historia: Vec::new(),
            // Lo opaco empieza por rodear, como en el movil.
            modo: Modo::Rodear,
            pincel: PINCEL,
            trazo: Vec::new(),
            arrastrando: false,
            aumento: 1.0,
            centro: (0.5, 0.5),
            subido_original: None,
            subido_resultado: None,
            tarjeta: None,
            vista: None,
            imagen: None,
            botones: Vec::new(),
        }
    }

    /// Cambia los ajustes (y se puede deshacer) y rehace la figura.
    fn cambiar(&mut self, f: impl FnOnce(&mut AjustesDeFigura)) {
        let antes = self.ajustes.clone();
        f(&mut self.ajustes);
        if self.ajustes != antes {
            self.historia.push(antes);
            self.rehacer();
        }
    }

    fn rehacer(&mut self) {
        self.resultado = recortes::procesar(&self.original, &self.ajustes);
        self.version += 1;
    }

    /// Una orden de sus botones. Devuelve `Some(guardar)` si se cierra.
    pub fn orden(&mut self, o: Orden) -> Option<bool> {
        match o {
            Orden::Modo(m) => self.modo = m,
            Orden::Efecto(e) => self.cambiar(|a| a.efecto = e),
            Orden::Tolerancia(d) => {
                self.cambiar(|a| a.tolerancia = (a.tolerancia as i32 + d).clamp(0, 100) as u32)
            }
            Orden::Fuerza(d) => {
                self.cambiar(|a| a.fuerza = (a.fuerza as i32 + d).clamp(0, 100) as u32)
            }
            Orden::Pincel(f) => self.pincel = (self.pincel * f).clamp(0.005, 0.15),
            Orden::QuitarLazo => self.cambiar(|a| a.lazo = None),
            Orden::Deshacer => {
                if let Some(a) = self.historia.pop() {
                    self.ajustes = a;
                    self.rehacer();
                }
            }
            Orden::Acercar => self.aumento = (self.aumento * 1.5).min(AUMENTO_MAXIMO),
            Orden::Alejar => {
                self.aumento = (self.aumento / 1.5).max(1.0);
                if self.aumento <= 1.0 {
                    self.centro = (0.5, 0.5);
                }
            }
            Orden::Encajar => {
                self.aumento = 1.0;
                self.centro = (0.5, 0.5);
            }
            Orden::Guardar => return Some(true),
            Orden::Cancelar => return Some(false),
        }
        None
    }

    /// Si el punto cae en la imagen que se edita.
    pub fn en_la_vista(&self, q: (f32, f32)) -> bool {
        self.vista.as_ref().is_some_and(|v| dentro(v, q))
    }

    /// Empieza un trazo, un lazo o un recuadro.
    pub fn pulsar(&mut self, q: (f32, f32)) {
        let Some(img) = self.imagen else {
            return;
        };
        self.trazo = vec![fraccion(img, q)];
        self.arrastrando = true;
    }

    /// Sigue el trazo. Devuelve si hay que repintar.
    pub fn mover(&mut self, q: (f32, f32)) -> bool {
        let (true, Some(img)) = (self.arrastrando, self.imagen) else {
            return false;
        };
        let f = fraccion(img, q);
        if self.modo == Modo::Recortar {
            self.trazo.truncate(1);
            self.trazo.push(f);
            return true;
        }
        let lejos = self.trazo.last().is_none_or(|u| {
            let (dx, dy) = (
                (f.0 - u.0) * img.ancho as f64,
                (f.1 - u.1) * img.alto as f64,
            );
            dx * dx + dy * dy >= 4.0
        });
        if lejos {
            self.trazo.push(f);
        }
        lejos
    }

    /// Suelta el raton: lo hecho entra en los ajustes.
    pub fn soltar(&mut self) -> bool {
        if !std::mem::take(&mut self.arrastrando) {
            return false;
        }
        let trazo = std::mem::take(&mut self.trazo);
        match self.modo {
            Modo::Rodear if trazo.len() >= 3 => self.cambiar(|a| a.lazo = Some(trazo)),
            Modo::Recortar => {
                if let (Some(&a), Some(&b)) = (trazo.first(), trazo.last())
                    && let Some(r) = recuadro(a, b)
                {
                    self.cambiar(|x| x.recorte = r);
                }
            }
            Modo::Borrar | Modo::Devolver if !trazo.is_empty() => {
                let (radio, restaurar) = (self.pincel, self.modo == Modo::Devolver);
                self.cambiar(|a| {
                    a.trazos.push(TrazoDeRetoque {
                        puntos: trazo,
                        radio,
                        restaurar,
                    })
                });
            }
            _ => {}
        }
        true
    }

    /// La rueda encima de la imagen: acerca o aleja hacia el raton.
    pub fn rueda(&mut self, delta: i32, q: (f32, f32)) -> bool {
        let (Some(vista), Some(img)) = (self.vista, self.imagen) else {
            return false;
        };
        let f = fraccion(img, q);
        let factor = 1.25f64.powf(delta as f64 / 120.0);
        let nuevo = (self.aumento * factor).clamp(1.0, AUMENTO_MAXIMO);
        if nuevo <= 1.0 {
            self.aumento = 1.0;
            self.centro = (0.5, 0.5);
        } else {
            self.centro = centro_para(vista, self.original.ancho, self.original.alto, nuevo, f, q);
            self.aumento = nuevo;
        }
        true
    }

    /// La ayuda de lo que hace el raton ahora.
    fn ayuda(&self) -> String {
        t(match self.modo {
            Modo::Rodear => "figp-ayuda-rodear",
            Modo::Recortar => "figp-ayuda-recortar",
            Modo::Borrar | Modo::Devolver => "figp-ayuda-retocar",
        })
    }

    fn bitmap_original(&mut self, p: &Pintor) -> Option<Bitmap> {
        let motor = motor_de(p);
        if let Some(s) = &self.subido_original
            && s.motor == motor
        {
            return s.bitmap.clone();
        }
        let b = subir(p, &imagen_de(&self.original));
        self.subido_original = Some(Subido {
            motor,
            clave: 0,
            bitmap: b.clone(),
        });
        b
    }

    fn bitmap_resultado(&mut self, p: &Pintor) -> Option<Bitmap> {
        let motor = motor_de(p);
        if let Some(s) = &self.subido_resultado
            && s.motor == motor
            && s.clave == self.version
        {
            return s.bitmap.clone();
        }
        let b = subir(p, &imagen_de(&self.resultado.mapa));
        self.subido_resultado = Some(Subido {
            motor,
            clave: self.version,
            bitmap: b.clone(),
        });
        b
    }

    /// **Pinta el taller** encima de `zona` (la de la interfaz del visor).
    pub fn pintar(&mut self, p: &Pintor, zona: RectF, e: f32) {
        let tn = tonos();
        let margen = 16.0 * e;
        let ancho = (zona.ancho - 2.0 * margen).min(760.0 * e).max(200.0 * e);
        let alto = (zona.alto - 2.0 * margen).min(680.0 * e).max(240.0 * e);
        let tarjeta = RectF {
            x: zona.x + (zona.ancho - ancho) / 2.0,
            y: zona.y + (zona.alto - alto) / 2.0,
            ancho,
            alto,
        };
        // Lo de abajo, oscurecido: es modal.
        p.rellenar(
            zona,
            Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.35,
            },
        );
        crate::caja_dibujo::sombra_isla(p, tarjeta, 12.0 * e, e);
        p.rellenar_redondeado(tarjeta, 12.0 * e, tn.filo);
        p.rellenar_redondeado(
            RectF {
                x: tarjeta.x + e,
                y: tarjeta.y + e,
                ancho: tarjeta.ancho - 2.0 * e,
                alto: tarjeta.alto - 2.0 * e,
            },
            11.0 * e,
            tn.fondo,
        );
        let relleno = 14.0 * e;
        let (x0, interior) = (tarjeta.x + relleno, tarjeta.ancho - 2.0 * relleno);
        let mut m = Montaje::nuevo(p, e, x0, tarjeta.y + relleno, interior);
        m.texto(&t("figp-editor-titulo"), 14.0, tn.tinta);
        // Que hace el raton.
        for (modo, clave) in [
            (Modo::Rodear, "figp-rodear"),
            (Modo::Recortar, "figp-recortar"),
            (Modo::Borrar, "figp-pincel-borrar"),
            (Modo::Devolver, "figp-pincel-restaurar"),
        ] {
            m.pastilla(
                &t(clave),
                Accion::Taller(Orden::Modo(modo)),
                self.modo == modo,
                true,
                None,
            );
        }
        m.salto(2.0);
        // El efecto.
        for (efecto, clave) in [
            (EfectoDeFigura::Ninguno, "figp-tal-cual"),
            (EfectoDeFigura::QuitarFondo, "figp-quitar-fondo"),
            (EfectoDeFigura::SoloLineas, "figp-solo-lineas"),
        ] {
            m.pastilla(
                &t(clave),
                Accion::Taller(Orden::Efecto(efecto)),
                self.ajustes.efecto == efecto,
                false,
                None,
            );
        }
        m.salto(2.0);
        // Sus numeros y el pincel.
        let numero = |m: &mut Montaje, rotulo: String, menos: Orden, mas: Orden| {
            m.pastilla(&rotulo, Accion::Nada, false, false, Some(tn.apagada));
            m.pastilla("−", Accion::Taller(menos), false, false, None);
            m.pastilla("+", Accion::Taller(mas), false, false, None);
        };
        match self.ajustes.efecto {
            EfectoDeFigura::QuitarFondo => numero(
                &mut m,
                format!("{} {}", t("figp-tolerancia"), self.ajustes.tolerancia),
                Orden::Tolerancia(-10),
                Orden::Tolerancia(10),
            ),
            EfectoDeFigura::SoloLineas => numero(
                &mut m,
                format!("{} {}", t("figp-fuerza"), self.ajustes.fuerza),
                Orden::Fuerza(-10),
                Orden::Fuerza(10),
            ),
            EfectoDeFigura::Ninguno => {}
        }
        if matches!(self.modo, Modo::Borrar | Modo::Devolver) {
            numero(
                &mut m,
                t("figp-tamano-pincel"),
                Orden::Pincel(1.0 / 1.4),
                Orden::Pincel(1.4),
            );
        }
        if self.ajustes.lazo.is_some() {
            m.pastilla(
                &t("figp-quitar-lazo"),
                Accion::Taller(Orden::QuitarLazo),
                false,
                false,
                None,
            );
        }
        if !self.historia.is_empty() {
            m.pastilla(
                &format!("↶ {}", t("figp-deshacer")),
                Accion::Taller(Orden::Deshacer),
                false,
                false,
                None,
            );
        }
        m.salto(2.0);
        m.parrafo(&self.ayuda(), 11.5, tn.apagada);
        // Abajo: «Cancelar» y «Guardar».
        let alto_boton = 34.0 * e;
        let y_abajo = tarjeta.y + tarjeta.alto - relleno - alto_boton;
        let mitad = (interior - 8.0 * e) / 2.0;
        for (i, (clave, orden, fuerte)) in [
            ("piezas-cancelar", Orden::Cancelar, false),
            ("figp-guardar", Orden::Guardar, true),
        ]
        .into_iter()
        .enumerate()
        {
            let r = RectF {
                x: x0 + i as f32 * (mitad + 8.0 * e),
                y: y_abajo,
                ancho: mitad,
                alto: alto_boton,
            };
            m.dibujos.push(Dibujo::Pastilla {
                r,
                texto: t(clave),
                tam: 13.5 * e,
                elegida: fuerte,
                fuerte: true,
                tinta: None,
            });
            m.botones.push((r, Accion::Taller(orden)));
        }
        // La vista: el damero, lo de partida apagado y la figura encima.
        m.salto(4.0);
        let vista = RectF {
            x: x0,
            y: m.y,
            ancho: interior,
            alto: (y_abajo - 8.0 * e - m.y).max(60.0 * e),
        };
        let img = encuadre(
            vista,
            self.original.ancho,
            self.original.alto,
            self.aumento,
            self.centro,
        );
        let (w, h) = (self.original.ancho as f32, self.original.alto as f32);
        let r = &self.resultado;
        let destino = RectF {
            x: img.x + r.x as f32 / w * img.ancho,
            y: img.y + r.y as f32 / h * img.alto,
            ancho: r.mapa.ancho as f32 / w * img.ancho,
            alto: r.mapa.alto as f32 / h * img.alto,
        };
        let original = self.bitmap_original(p);
        let hecha = self.bitmap_resultado(p);
        p.rellenar_redondeado(vista, 8.0 * e, tn.filo);
        p.con_recorte(vista, |p| {
            if let Some(v) = super::recortado(img, vista) {
                pintar_damero(p, v, 8.0 * e);
            }
            if let Some((b, _)) = &original {
                p.bitmap_translucido(b, img, None, Interpolacion::Lineal, 0.22);
            }
            if let Some((b, _)) = &hecha {
                p.bitmap_con(b, destino, None, Interpolacion::Lineal);
            }
            // El recorte elegido y lo que se esta haciendo.
            let a_pantalla = |f: (f64, f64)| {
                (
                    img.x + f.0 as f32 * img.ancho,
                    img.y + f.1 as f32 * img.alto,
                )
            };
            let rc = self.ajustes.recorte;
            if !rc.entero() {
                let (a, b) = (a_pantalla((rc.x1, rc.y1)), a_pantalla((rc.x2, rc.y2)));
                p.trazar_discontinuo(
                    RectF {
                        x: a.0,
                        y: a.1,
                        ancho: b.0 - a.0,
                        alto: b.1 - a.1,
                    },
                    1.5 * e,
                    tn.elegida,
                );
            }
            if let Some(l) = &self.ajustes.lazo {
                let mut v: Vec<(f32, f32)> = l.iter().map(|&f| a_pantalla(f)).collect();
                if let Some(&primero) = v.first() {
                    v.push(primero);
                }
                p.polilinea_discontinua(&v, 1.5 * e, tn.elegida);
            }
            if self.arrastrando && !self.trazo.is_empty() {
                let v: Vec<(f32, f32)> = self.trazo.iter().map(|&f| a_pantalla(f)).collect();
                match self.modo {
                    Modo::Recortar => {
                        if let (Some(a), Some(b)) = (v.first(), v.last()) {
                            p.trazar_discontinuo(
                                RectF {
                                    x: a.0.min(b.0),
                                    y: a.1.min(b.1),
                                    ancho: (b.0 - a.0).abs(),
                                    alto: (b.1 - a.1).abs(),
                                },
                                1.5 * e,
                                tn.elegida,
                            );
                        }
                    }
                    Modo::Rodear => p.polilinea(&v, 2.0 * e, tn.elegida),
                    Modo::Borrar | Modo::Devolver => {
                        let grosor = (self.pincel * 2.0) as f32 * img.ancho.max(img.alto);
                        let color = Color {
                            a: 0.45,
                            ..tn.elegida
                        };
                        p.polilinea(&v, grosor.max(1.0), color);
                    }
                }
            }
        });
        for d in &m.dibujos {
            pintar_dibujo(p, d, &tn, e);
        }
        // Los botones de acercar, abajo a la derecha de la vista.
        let lado = 26.0 * e;
        let mut xb = vista.x + vista.ancho - 6.0 * e;
        let yb = vista.y + vista.alto - lado - 6.0 * e;
        let mut extra = Vec::new();
        let mut botones = std::mem::take(&mut m.botones);
        for (signo, orden) in [
            ("+", Orden::Acercar),
            ("−", Orden::Alejar),
            ("⤢", Orden::Encajar),
        ] {
            xb -= lado;
            let r = RectF {
                x: xb,
                y: yb,
                ancho: lado,
                alto: lado,
            };
            boton(
                &mut extra,
                &mut botones,
                r,
                signo,
                Accion::Taller(orden),
                false,
                e,
            );
            xb -= 4.0 * e;
        }
        for d in &extra {
            pintar_dibujo(p, d, &tn, e);
        }
        self.tarjeta = Some(tarjeta);
        self.vista = Some(vista);
        self.imagen = Some(img);
        self.botones = botones;
    }
}

/// **El fichero de una figura de «Mias» para compartir** (Android
/// `FigurasPropias.archivoParaCompartir`), en la carpeta temporal de
/// compartir: el PNG tal cual o la vectorial pintada a 2048 px; el SVG tal
/// cual; un PDF de una hoja con su imagen. `None` si no se puede.
pub(super) fn fichero_para_compartir(f: &Figura, formato: FormatoAlCompartir) -> Option<PathBuf> {
    let carpeta = crate::compartir::carpeta_temporal().join("figuras");
    std::fs::create_dir_all(&carpeta).ok()?;
    let destino = carpeta.join(libreria::nombre_para_compartir(&f.id, formato));
    let vectorial = if f.vectorial() {
        Some(crate::figura_vectorial::de_fichero(&f.ruta)?)
    } else {
        None
    };
    // Los pixeles: la vectorial pintada a 2048 px de lado mayor, o el PNG.
    let pixeles = || -> Option<ImagenRgba> {
        match &vectorial {
            Some(v) => crate::figura_vectorial::reserva(
                v,
                libreria::ancho_al_compartir(v.dibujo.ancho, v.dibujo.alto),
            ),
            None => pindesk_codec::cargar(&f.ruta).ok(),
        }
    };
    let bytes = match formato {
        FormatoAlCompartir::Svg => vectorial.as_ref()?.svg.clone(),
        FormatoAlCompartir::Png if vectorial.is_none() => std::fs::read(&f.ruta).ok()?,
        FormatoAlCompartir::Png => pindesk_codec::codificar_png(&pixeles()?).ok()?,
        FormatoAlCompartir::Pdf => pindesk_pdf::union::de_imagenes(&[pixeles()?])?,
    };
    std::fs::write(&destino, bytes)
        .inspect_err(|e| tracing::warn!(?e, "mias: no se pudo preparar para compartir"))
        .ok()?;
    Some(destino)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn caja(x: f32, y: f32, ancho: f32, alto: f32) -> RectF {
        RectF { x, y, ancho, alto }
    }

    #[test]
    fn la_imagen_encaja_en_la_vista_y_el_punto_vuelve_a_su_fraccion() {
        let v = caja(10.0, 20.0, 400.0, 200.0);
        // 200 x 100 px en 400 x 200: el doble, entera.
        let i = encuadre(v, 200, 100, 1.0, (0.5, 0.5));
        assert_eq!((i.x, i.y, i.ancho, i.alto), (10.0, 20.0, 400.0, 200.0));
        let f = fraccion(i, (110.0, 70.0));
        assert!((f.0 - 0.25).abs() < 1e-6 && (f.1 - 0.25).abs() < 1e-6);
        // Acercada x2 sobre la esquina: la esquina cae en el medio.
        let i2 = encuadre(v, 200, 100, 2.0, (0.0, 0.0));
        assert_eq!((i2.x, i2.y), (210.0, 120.0));
    }

    #[test]
    fn la_rueda_acerca_hacia_el_raton() {
        let v = caja(0.0, 0.0, 400.0, 400.0);
        let antes = encuadre(v, 100, 100, 1.0, (0.5, 0.5));
        let q = (100.0, 300.0);
        let f = fraccion(antes, q);
        let c = centro_para(v, 100, 100, 2.0, f, q);
        let despues = encuadre(v, 100, 100, 2.0, c);
        let g = fraccion(despues, q);
        assert!((g.0 - f.0).abs() < 1e-6 && (g.1 - f.1).abs() < 1e-6);
    }

    #[test]
    fn un_clic_suelto_no_recorta_y_el_recuadro_se_ordena() {
        assert!(recuadro((0.5, 0.5), (0.505, 0.51)).is_none());
        let r = recuadro((0.8, 0.9), (0.2, -0.3)).expect("recuadro");
        assert_eq!((r.x1, r.y1, r.x2, r.y2), (0.2, 0.0, 0.8, 0.9));
    }

    #[test]
    fn el_taller_rodea_deshace_y_guarda_lo_de_dentro() {
        // Un cuadro rojo en el medio de un fondo blanco opaco.
        let m = Mapa::de(40, 40, |x, y| {
            if (10..30).contains(&x) && (10..30).contains(&y) {
                0xFFFF_0000
            } else {
                0xFFFF_FFFF
            }
        });
        let mut tl = Taller::nuevo(m);
        tl.imagen = Some(caja(0.0, 0.0, 40.0, 40.0));
        tl.vista = tl.imagen;
        tl.pulsar((8.0, 8.0));
        for q in [(32.0, 8.0), (32.0, 32.0), (8.0, 32.0)] {
            tl.mover(q);
        }
        assert!(tl.soltar());
        assert!(tl.ajustes.lazo.is_some());
        assert!(
            tl.resultado.mapa.ancho < 40,
            "sin el margen de fuera del lazo"
        );
        assert_eq!(tl.orden(Orden::Deshacer), None);
        assert!(tl.ajustes.lazo.is_none());
        assert_eq!(tl.orden(Orden::Guardar), Some(true));
    }
}
