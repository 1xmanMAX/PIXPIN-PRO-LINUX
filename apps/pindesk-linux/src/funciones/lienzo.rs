//! **Lienzo y Cuaderno de hojas**: dibujar a mano, como el lienzo de
//! Windows y Android, en el formato unico de PinDesk (`.excalidraw` del
//! chat, `pindesk_motor2d::excalidraw`): lo que se dibuja aqui se abre alli
//! tal cual, y al reves.
//!
//! - «Nuevo lienzo»: uno en blanco en «Mensajes guardados».
//! - «Cuaderno de hojas»: el lienzo en hojas A4 de cuadros
//!   (`cuaderno::cuaderno_nuevo_con`), una debajo de otra.
//! - Desde «Cuadernos» se abre uno que ya existe.
//!
//! Herramientas: lapiz, resaltador y goma (borra el trazo que toca), cinco
//! colores, deshacer (Ctrl+Z) y rehacer (Ctrl+Y). Se guarda solo al acabar
//! cada trazo. El mensaje del chat nace con el primer trazo: abrir y cerrar
//! sin dibujar no deja un lienzo vacio en el chat.

use std::path::PathBuf;

use pindesk_motor2d::Escena;
use pindesk_motor2d::cuaderno::{self as cua, PapelDelCuaderno};
use pindesk_motor2d::elemento::{ColorRgba, Elemento, Figura};
use pindesk_motor2d::excalidraw::{self, Lienzo as Documento};
use pindesk_motor2d::pintado::{self, Orden as Dibujo};
use pindesk_motor2d::vector::Punto2;
use pindesk_proyecto::almacen;
use pindesk_proyecto::cuaderno::{self, Mensaje};
use pindesk_proyecto::lienzo_al_guardar::en_vivo::{self, EnComun};
use pindesk_render::icono::{Icono, material as mi};
use pindesk_render::{Color, Pintor};
use pindesk_ui::funciones::Funcion;

use super::{CABECERA, cabecera, colores};
use crate::chat;
use crate::principal::Colores;
use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja, rgb};

/// Que nace al abrir la ventana.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    Lienzo,
    Cuaderno,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Herramienta {
    Lapiz,
    Resaltador,
    Goma,
}

const COLORES: [u32; 5] = [0x1b1b1f, 0xE5484D, 0x0090FF, 0x1F7A3A, 0xF76B15];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    Herramienta(Herramienta),
    Color(usize),
    Deshacer,
    Rehacer,
    Hoja,
    Papel,
}

/// Donde vive el lienzo una vez creado.
#[derive(Debug, Clone)]
struct Destino {
    proyecto: String,
    referencia: String,
}

pub struct Lienzo {
    raiz: PathBuf,
    c: Colores,
    clase: Clase,
    escena: Escena,
    /// El documento tal cual se leyo (lo que no es la escena va en `resto`).
    base: Documento,
    destino: Option<Destino>,
    herramienta: Herramienta,
    color: usize,
    /// El trazo que se esta dibujando.
    trazo: Option<Vec<Punto2>>,
    borrando: bool,
    /// La vista: desplazamiento (en pixeles de la ventana) y escala.
    vista: (f32, f32),
    escala: f32,
    ancho: f32,
    zonas: Zonas<Z>,
    encima: Option<Z>,
    aviso: Option<String>,
    /// **Lo ultimo que se tiene en comun con el fichero** (Windows 0.25.48,
    /// `lienzo_al_guardar::en_vivo`): con ello entra lo que llega de otro
    /// aparato sin cerrar el lienzo, y guardar no lo pisa.
    comun: EnComun,
}

impl Lienzo {
    /// Uno nuevo, que se guardara en «Mensajes guardados».
    pub fn nuevo(raiz: PathBuf, clase: Clase, oscuro: bool) -> Lienzo {
        let base = match clase {
            Clase::Lienzo => Documento::vacio(),
            Clase::Cuaderno => cua::cuaderno_nuevo_con(&PapelDelCuaderno::default()),
        };
        Lienzo::con(raiz, clase, base, None, oscuro)
    }

    /// El lienzo `referencia` del chat `proyecto`.
    pub fn abrir(raiz: PathBuf, proyecto: &str, referencia: &str, oscuro: bool) -> Lienzo {
        let ruta = almacen::lienzo(&raiz, proyecto, referencia);
        let base = std::fs::read_to_string(&ruta)
            .ok()
            .and_then(|t| excalidraw::leer(&t).ok())
            .unwrap_or_else(Documento::vacio);
        let clase = if base
            .resto
            .get(cua::CLAVE_DISPOSICION)
            .and_then(|v| v.as_str())
            == Some("cuaderno")
        {
            Clase::Cuaderno
        } else {
            Clase::Lienzo
        };
        let destino = Destino {
            proyecto: proyecto.to_string(),
            referencia: referencia.to_string(),
        };
        Lienzo::con(raiz, clase, base, Some(destino), oscuro)
    }

    fn con(
        raiz: PathBuf,
        clase: Clase,
        base: Documento,
        destino: Option<Destino>,
        oscuro: bool,
    ) -> Lienzo {
        let sello = destino.as_ref().and_then(|d| {
            pindesk_motor2d::leidos::sello_de(&almacen::lienzo(&raiz, &d.proyecto, &d.referencia))
        });
        Lienzo {
            comun: EnComun::al_abrir(sello, std::sync::Arc::new(base.clone())),
            raiz,
            c: colores(oscuro),
            clase,
            escena: excalidraw::a_escena(&base),
            base,
            destino,
            herramienta: Herramienta::Lapiz,
            color: 0,
            trazo: None,
            borrando: false,
            vista: (0.0, 0.0),
            escala: 1.0,
            ancho: 0.0,
            zonas: Zonas::default(),
            encima: None,
            aviso: None,
        }
    }

    /// Las hojas del cuaderno (los marcos), en coordenadas del documento.
    fn hojas(&self) -> Vec<(f32, f32, f32, f32)> {
        self.escena
            .visibles()
            .filter(|e| matches!(e.figura, Figura::Marco { .. }))
            .map(|e| (e.x, e.y, e.ancho, e.alto))
            .collect()
    }

    fn a_documento(&self, x: f32, y: f32) -> Punto2 {
        Punto2 {
            x: (x - self.vista.0) / self.escala,
            y: (y - CABECERA - self.vista.1) / self.escala,
        }
    }

    /// Guarda el lienzo (creando su mensaje en «Mensajes guardados» la
    /// primera vez).
    fn guardar(&mut self) {
        // Primero lo que haya llegado de otro aparato: no se pisa.
        self.al_dia();
        // Lo dibujado aqui sale con su id de siempre: sin el, cada escritura
        // le daria otro y al juntar con lo escrito saldria repetido.
        for e in &mut self.escena.elementos {
            if e.extras.id_de_fichero.is_none() {
                e.extras.id_de_fichero = Some(pindesk_proyecto::codigos::nuevo());
            }
        }
        let doc =
            excalidraw::con_escena(&self.comun.lienzo, &self.comun.para_escribir(&self.escena));
        let json = excalidraw::escribir(&doc);
        let hecho = (|| -> std::io::Result<std::path::PathBuf> {
            let destino = match &self.destino {
                Some(d) => d.clone(),
                None => {
                    let proyecto = chat::guardados(&self.raiz)?;
                    let referencia = pindesk_proyecto::codigos::nuevo();
                    let mut m = Mensaje::adjunto(
                        cuaderno::Clase::Dibujo,
                        cuaderno::NOMBRE_DE_SERIE_DEL_LIENZO,
                        &format!("lienzos/{referencia}.excalidraw"),
                        json.len() as i64,
                        &chat::sello(&self.raiz, &proyecto)?,
                    );
                    m.referencia = Some(referencia.clone());
                    if self.clase == Clase::Cuaderno {
                        m.nombre = "Cuaderno".into();
                    }
                    let ruta = almacen::lienzo(&self.raiz, &proyecto, &referencia);
                    if let Some(padre) = ruta.parent() {
                        std::fs::create_dir_all(padre)?;
                    }
                    std::fs::write(&ruta, &json)?;
                    cuaderno::anadir(&almacen::carpeta(&self.raiz, &proyecto), &m)?;
                    chat::subir(&self.raiz, &proyecto, m.cuando, &m.nombre)?;
                    let d = Destino {
                        proyecto,
                        referencia,
                    };
                    self.destino = Some(d.clone());
                    d
                }
            };
            let ruta = almacen::lienzo(&self.raiz, &destino.proyecto, &destino.referencia);
            std::fs::write(&ruta, &json)?;
            Ok(ruta)
        })();
        match hecho {
            // Lo escrito es ahora lo comun con el fichero.
            Ok(ruta) => {
                self.aviso = None;
                self.tras_escribir(&ruta, &json);
            }
            Err(e) => self.aviso = Some(format!("No se pudo guardar: {e}")),
        }
    }

    /// **Lo recien escrito pasa a ser lo comun con el fichero**, sin juntarlo
    /// consigo mismo (`en_vivo::traer` lo tomaria por algo nacido en otro
    /// aparato). Cada figura del fichero es la de la escena con su mismo id.
    fn tras_escribir(&mut self, ruta: &std::path::Path, json: &str) {
        let Ok(escrito) = excalidraw::leer(json) else {
            return;
        };
        let por_id: std::collections::HashMap<&str, u64> = self
            .escena
            .elementos
            .iter()
            .filter_map(|e| Some((e.extras.id_de_fichero.as_deref()?, e.id)))
            .collect();
        let numeros: Option<Vec<u64>> = escrito
            .entradas
            .iter()
            .filter_map(|e| match e {
                excalidraw::Entrada::Nuestro { elemento, .. } => Some(elemento),
                excalidraw::Entrada::Ajeno(_) => None,
            })
            .map(|e| por_id.get(e.extras.id_de_fichero.as_deref()?).copied())
            .collect();
        let sello = pindesk_motor2d::leidos::sello_de(ruta);
        let escrito = std::sync::Arc::new(escrito);
        match numeros {
            Some(numeros) => {
                self.comun = EnComun {
                    sello,
                    lienzo: escrito.clone(),
                    numeros,
                }
            }
            // No se sabe cual es cual: se vuelve a partir de lo escrito.
            None => {
                self.escena = excalidraw::a_escena(&escrito);
                self.comun = EnComun::al_abrir(sello, escrito.clone());
            }
        }
        self.base = (*escrito).clone();
    }

    /// **Lo que llega de otro aparato, en el lienzo abierto**: se junta con
    /// lo de aqui (y su deshacer) si no se esta a medias de un trazo. Dice si
    /// cambio algo de lo que se ve.
    fn al_dia(&mut self) -> bool {
        if self.trazo.is_some() || self.borrando {
            return false;
        }
        let Some(d) = &self.destino else {
            return false;
        };
        let ruta = almacen::lienzo(&self.raiz, &d.proyecto, &d.referencia);
        let Some(t) = en_vivo::traer(&self.raiz, &ruta, &self.comun, &self.escena) else {
            return false;
        };
        self.escena = t.escena;
        self.base = (*t.comun.lienzo).clone();
        self.comun = t.comun;
        t.cambia
    }

    fn acabar_trazo(&mut self) -> Respuesta {
        self.borrando = false;
        let Some(puntos) = self.trazo.take() else {
            return Respuesta::Repintar;
        };
        if puntos.is_empty() {
            return Respuesta::Repintar;
        }
        let c = rgb(COLORES[self.color]);
        let resaltar = self.herramienta == Herramienta::Resaltador;
        let e = Elemento {
            figura: if resaltar {
                Figura::Resaltador { puntos }
            } else {
                Figura::Lapiz {
                    puntos,
                    presiones: Vec::new(),
                    opciones: None,
                }
            },
            trazo: ColorRgba {
                r: c.r,
                g: c.g,
                b: c.b,
                a: if resaltar { 0.4 } else { 1.0 },
            },
            grosor: if resaltar { 16.0 } else { 2.5 },
            semilla: (pindesk_sistema::entorno::ahora_utc_ms() & 0x7fff_ffff) as u32,
            ..Elemento::default()
        };
        self.escena.anadir(e);
        self.guardar();
        Respuesta::Repintar
    }

    fn borrar_en(&mut self, p: Punto2) -> bool {
        match self.escena.elemento_en(p) {
            Some(id)
                if self
                    .escena
                    .buscar(id)
                    .is_some_and(|e| !e.bloqueado && !matches!(e.figura, Figura::Marco { .. })) =>
            {
                self.escena.borrar_apuntando(id)
            }
            _ => false,
        }
    }

    /// Otra hoja debajo de la ultima (solo en el cuaderno).
    fn otra_hoja(&mut self) -> Respuesta {
        let Some(ultima) = self
            .escena
            .visibles()
            .filter(|e| matches!(e.figura, Figura::Marco { .. }))
            .max_by(|a, b| a.y.total_cmp(&b.y))
            .cloned()
        else {
            return Respuesta::Nada;
        };
        let nueva = Elemento {
            id: 0,
            y: ultima.y + ultima.alto + 40.0,
            ..ultima
        };
        self.escena.anadir(nueva);
        self.guardar();
        Respuesta::Repintar
    }

    fn pintar_dibujos(&self, p: &Pintor, ordenes: &[Dibujo]) {
        pintar_dibujos(p, ordenes);
    }
}

/// **Una miniatura** de unos elementos encajada en `r` (las de Cuadernos y
/// Figuras), con las hojas del cuaderno en blanco.
pub(crate) fn miniatura(p: &Pintor, elementos: &[Elemento], r: pindesk_render::RectF) {
    let caja_de = elementos
        .iter()
        .filter(|e| !e.borrado)
        .map(|e| e.caja())
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)));
    let Some((x0, y0, x1, y1)) = caja_de else {
        return;
    };
    let (w, h) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
    let e = ((r.ancho - 16.0) / w).min((r.alto - 16.0) / h).min(2.0);
    let dx = r.x + (r.ancho - w * e) / 2.0 - x0 * e;
    let dy = r.y + (r.alto - h * e) / 2.0 - y0 * e;
    p.con_recorte(r, |p| {
        p.con_vista_encima(e, (dx, dy), |p| {
            for m in elementos
                .iter()
                .filter(|m| !m.borrado && matches!(m.figura, Figura::Marco { .. }))
            {
                p.rellenar(caja(m.x, m.y, m.ancho, m.alto), Color::BLANCO);
                p.trazar(
                    caja(m.x, m.y, m.ancho, m.alto),
                    1.0 / e,
                    Color {
                        a: 0.2,
                        ..Color::NEGRO
                    },
                );
            }
            for m in elementos.iter().filter(|m| !m.borrado) {
                pintar_dibujos(p, &pintado::ordenes(m));
            }
        });
    });
}

/// Pinta las ordenes del motor (`pintado`) con el pintor.
pub(crate) fn pintar_dibujos(p: &Pintor, ordenes: &[Dibujo]) {
    {
        let col = |c: ColorRgba| Color {
            r: c.r,
            g: c.g,
            b: c.b,
            a: c.a,
        };
        let v = |pts: &[Punto2]| pts.iter().map(|q| (q.x, q.y)).collect::<Vec<_>>();
        for o in ordenes {
            match o {
                Dibujo::Poligono { puntos, color } | Dibujo::Relleno { puntos, color } => {
                    p.poligono(&v(puntos), col(*color))
                }
                Dibujo::Tinta { contorno, color } => p.tinta(&v(contorno), col(*color)),
                Dibujo::Polilinea {
                    puntos,
                    color,
                    grosor,
                    ..
                } => p.polilinea(&v(puntos), *grosor, col(*color)),
                Dibujo::Texto {
                    texto,
                    x,
                    y,
                    tam,
                    color,
                    ..
                } => p.texto(texto, *x, *y, *tam, col(*color)),
                _ => {}
            }
        }
    }
}

impl Lienzo {
    fn herramientas(&mut self, p: &Pintor, desde: f32) {
        let c = self.c;
        let mut x = desde.max(260.0);
        let boton = |p: &Pintor, x: f32, icono: &Icono, puesto: bool, sobre: bool| {
            let r = caja(x, 14.0, 36.0, 36.0);
            if puesto {
                p.circulo((x + 18.0, 32.0), 18.0, c.fila_elegida);
            } else if sobre {
                p.circulo((x + 18.0, 32.0), 18.0, c.fila_sobre);
            }
            ui::icono_en(
                p,
                icono,
                r,
                20.0,
                if puesto { c.texto_elegido } else { c.texto },
            );
            r
        };
        for (h, icono) in [
            (Herramienta::Lapiz, &mi::EDIT),
            (Herramienta::Resaltador, &mi::FORMAT_COLOR_FILL),
            (Herramienta::Goma, &mi::FORMAT_CLEAR),
        ] {
            let r = boton(
                p,
                x,
                icono,
                self.herramienta == h,
                self.encima == Some(Z::Herramienta(h)),
            );
            self.zonas.poner(r, Z::Herramienta(h));
            x += 40.0;
        }
        x += 10.0;
        for (i, &k) in COLORES.iter().enumerate() {
            let r = caja(x, 18.0, 28.0, 28.0);
            if self.color == i {
                p.circulo((x + 14.0, 32.0), 14.0, c.texto);
            }
            p.circulo((x + 14.0, 32.0), 11.0, rgb(k));
            self.zonas.poner(r, Z::Color(i));
            x += 32.0;
        }
        x += 10.0;
        for (z, icono) in [(Z::Deshacer, &mi::UNDO), (Z::Rehacer, &mi::REDO)] {
            let r = boton(p, x, icono, false, self.encima == Some(z));
            self.zonas.poner(r, z);
            x += 40.0;
        }
        if self.clase == Clase::Cuaderno {
            let r = caja(x + 6.0, 16.0, 118.0, 32.0);
            super::boton(
                p,
                &c,
                r,
                Some(&mi::ADD),
                "Otra hoja",
                false,
                self.encima == Some(Z::Hoja),
            );
            self.zonas.poner(r, Z::Hoja);
        }
    }
}

impl Pantalla for Lienzo {
    fn fondo(&self) -> u32 {
        0
    }

    /// Llega algo (la sincronizacion trajo datos): lo de otro aparato entra
    /// en el lienzo abierto.
    fn refrescar(&mut self) {
        self.al_dia();
    }

    fn nombre(&self) -> &'static str {
        match self.clase {
            Clase::Lienzo => "lienzo",
            Clase::Cuaderno => "cuaderno-lienzo",
        }
    }

    fn pintar(&mut self, p: &Pintor, _cx: &mut Contexto, ancho: f32, alto: f32) {
        let c = self.c;
        self.zonas.limpiar();
        let papel = excalidraw::fondo(&self.base);
        p.limpiar(Color {
            r: papel.r,
            g: papel.g,
            b: papel.b,
            a: 1.0,
        });
        // El cuaderno se ajusta al ancho de su hoja la primera vez.
        let hojas = self.hojas();
        if self.ancho == 0.0
            && let Some(&(x, y, w, _)) = hojas.first()
        {
            self.escala = ((ancho - 80.0) / w).clamp(0.3, 1.5);
            self.vista = (
                (ancho - w * self.escala) / 2.0 - x * self.escala,
                30.0 - y * self.escala,
            );
        }
        self.ancho = ancho;
        let escala = self.escala;
        let vista = self.vista;
        p.con_recorte(caja(0.0, CABECERA, ancho, alto - CABECERA), |p| {
            if self.clase == Clase::Cuaderno {
                p.rellenar(caja(0.0, CABECERA, ancho, alto - CABECERA), rgb(0xd9dce3));
            }
            p.con_vista_encima(escala, (vista.0, CABECERA + vista.1), |p| {
                // Las hojas: blancas, con su sombra y sus cuadros de 5 mm.
                for &(x, y, w, h) in &hojas {
                    p.rellenar(
                        caja(x + 3.0, y + 4.0, w, h),
                        Color {
                            a: 0.15,
                            ..Color::NEGRO
                        },
                    );
                    p.rellenar(caja(x, y, w, h), Color::BLANCO);
                    let paso = w / 42.0;
                    let raya = Color {
                        a: 0.12,
                        ..rgb(0x0090FF)
                    };
                    let mut gx = x + paso;
                    while gx < x + w {
                        p.rellenar(caja(gx, y, 0.6, h), raya);
                        gx += paso;
                    }
                    let mut gy = y + paso;
                    while gy < y + h {
                        p.rellenar(caja(x, gy, w, 0.6), raya);
                        gy += paso;
                    }
                }
                self.pintar_dibujos(p, &pintado::ordenes_de_escena(&self.escena));
                if let Some(t) = &self.trazo
                    && t.len() > 1
                {
                    let k = rgb(COLORES[self.color]);
                    let (a, g) = if self.herramienta == Herramienta::Resaltador {
                        (0.4, 16.0)
                    } else {
                        (1.0, 2.5)
                    };
                    let v: Vec<(f32, f32)> = t.iter().map(|q| (q.x, q.y)).collect();
                    p.polilinea(&v, g, Color { a, ..k });
                }
            });
        });
        let linea = match (&self.destino, self.clase) {
            (Some(_), _) => "Guardado en el chat · se guarda solo al dibujar".to_string(),
            (None, Clase::Cuaderno) => {
                "Hojas A4 de cuadros · se guarda en Mensajes guardados".to_string()
            }
            (None, Clase::Lienzo) => "Dibuja: se guarda en Mensajes guardados".to_string(),
        };
        let f = match self.clase {
            Clase::Lienzo => Funcion::Lienzo,
            Clase::Cuaderno => Funcion::CuadernoDelLienzo,
        };
        let fin = cabecera(p, &c, f, &linea, ancho);
        self.herramientas(p, fin + 20.0);
        self.zonas
            .poner(caja(0.0, CABECERA, ancho, alto - CABECERA), Z::Papel);
        if let Some(a) = &self.aviso {
            p.texto(a, 16.0, alto - 26.0, 12.0, ui::tema::ROJO);
        }
    }

    fn raton(&mut self, x: f32, y: f32) -> Respuesta {
        let d = self.a_documento(x, y);
        if self.borrando {
            return if self.borrar_en(d) {
                Respuesta::Repintar
            } else {
                Respuesta::Nada
            };
        }
        if let Some(t) = &mut self.trazo {
            if t.last()
                .is_none_or(|u| (u.x - d.x).hypot(u.y - d.y) > 0.8 / self.escala)
            {
                t.push(d);
                return Respuesta::Repintar;
            }
            return Respuesta::Nada;
        }
        let z = self.zonas.en(x, y);
        if z != self.encima {
            self.encima = z;
            return Respuesta::Repintar;
        }
        Respuesta::Nada
    }

    fn pulsar(&mut self, x: f32, y: f32, derecho: bool) -> Respuesta {
        match self.zonas.en(x, y) {
            Some(Z::Herramienta(h)) => self.herramienta = h,
            Some(Z::Color(i)) => {
                self.color = i;
                if self.herramienta == Herramienta::Goma {
                    self.herramienta = Herramienta::Lapiz;
                }
            }
            Some(Z::Deshacer) => {
                if self.escena.deshacer() {
                    self.guardar();
                }
            }
            Some(Z::Rehacer) => {
                if self.escena.rehacer() {
                    self.guardar();
                }
            }
            Some(Z::Hoja) => return self.otra_hoja(),
            Some(Z::Papel) => {
                let d = self.a_documento(x, y);
                // Con el derecho, o con la goma, se borra.
                if derecho || self.herramienta == Herramienta::Goma {
                    self.borrando = true;
                    if self.borrar_en(d) {
                        self.guardar();
                    }
                } else {
                    self.trazo = Some(vec![d]);
                }
            }
            None => {}
        }
        Respuesta::Repintar
    }

    fn soltar(&mut self, _x: f32, _y: f32) -> Respuesta {
        if self.borrando {
            self.borrando = false;
            self.guardar();
            return Respuesta::Repintar;
        }
        self.acabar_trazo()
    }

    fn rueda(&mut self, pasos: f32) -> Respuesta {
        self.vista.1 += pasos * 60.0;
        Respuesta::Repintar
    }

    fn tecla(&mut self, t: Tecla, ctrl: bool) -> Respuesta {
        let r = match t {
            Tecla::Esc => return Respuesta::Cerrar,
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("w") => return Respuesta::Cerrar,
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("z") => self.escena.deshacer(),
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("y") => self.escena.rehacer(),
            Tecla::Texto(s) if ctrl && (s == "+" || s == "=") => {
                self.escala = (self.escala * 1.2).min(6.0);
                return Respuesta::Repintar;
            }
            Tecla::Texto(s) if ctrl && s == "-" => {
                self.escala = (self.escala / 1.2).max(0.2);
                return Respuesta::Repintar;
            }
            Tecla::Texto(s) if !ctrl => {
                self.herramienta = match s.as_str() {
                    "p" | "P" => Herramienta::Lapiz,
                    "r" | "R" => Herramienta::Resaltador,
                    "e" | "E" | "g" | "G" => Herramienta::Goma,
                    _ => return Respuesta::Nada,
                };
                return Respuesta::Repintar;
            }
            Tecla::Arriba | Tecla::RePag => return self.rueda(3.0),
            Tecla::Abajo | Tecla::AvPag => return self.rueda(-3.0),
            _ => return Respuesta::Nada,
        };
        if r {
            self.guardar();
        }
        Respuesta::Repintar
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_primer_trazo_crea_el_lienzo_en_guardados_y_se_vuelve_a_abrir() {
        let raiz = std::env::temp_dir().join(format!("pindesk-lienzo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let mut l = Lienzo::nuevo(raiz.clone(), Clase::Cuaderno, false);
        assert_eq!(l.hojas().len(), 1, "el cuaderno nace con su hoja");
        assert!(l.destino.is_none());
        l.trazo = Some(vec![
            Punto2 { x: 10.0, y: 10.0 },
            Punto2 { x: 60.0, y: 40.0 },
        ]);
        l.acabar_trazo();
        let d = l.destino.clone().expect("el primer trazo lo guarda");
        let id = chat::guardados(&raiz).unwrap();
        assert_eq!(d.proyecto, id);
        let m = chat::mensajes(&raiz, &id);
        assert!(
            m.iter()
                .any(|m| m.referencia.as_deref() == Some(d.referencia.as_str()))
        );
        let otra = Lienzo::abrir(raiz.clone(), &d.proyecto, &d.referencia, false);
        assert_eq!(otra.clase, Clase::Cuaderno);
        assert_eq!(otra.hojas().len(), 1);
        assert_eq!(
            otra.escena
                .visibles()
                .filter(|e| matches!(e.figura, Figura::Lapiz { .. }))
                .count(),
            1
        );
        let _ = std::fs::remove_dir_all(&raiz);
    }

    fn trazos(l: &Lienzo) -> usize {
        l.escena
            .visibles()
            .filter(|e| matches!(e.figura, Figura::Lapiz { .. }))
            .count()
    }

    fn trazar(l: &mut Lienzo, x: f32) {
        l.trazo = Some(vec![
            Punto2 { x, y: 10.0 },
            Punto2 {
                x: x + 50.0,
                y: 40.0,
            },
        ]);
        l.acabar_trazo();
    }

    #[test]
    fn lo_que_llega_de_otro_aparato_entra_en_el_lienzo_abierto_y_no_se_pisa() {
        let raiz = std::env::temp_dir().join(format!("pindesk-lienzo-vivo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let mut aqui = Lienzo::nuevo(raiz.clone(), Clase::Lienzo, false);
        trazar(&mut aqui, 10.0);
        let d = aqui.destino.clone().unwrap();
        // Otro aparato (otra ventana del mismo fichero) dibuja y guarda.
        let mut alli = Lienzo::abrir(raiz.clone(), &d.proyecto, &d.referencia, false);
        std::thread::sleep(std::time::Duration::from_millis(20));
        trazar(&mut alli, 200.0);
        assert_eq!(trazos(&alli), 2);
        // Llega: se ve sin cerrar.
        aqui.refrescar();
        assert_eq!(trazos(&aqui), 2, "lo de alli entra en el lienzo abierto");
        // Y lo que se dibuja aqui se guarda con lo de alli dentro.
        std::thread::sleep(std::time::Duration::from_millis(20));
        trazar(&mut aqui, 400.0);
        let otra = Lienzo::abrir(raiz.clone(), &d.proyecto, &d.referencia, false);
        assert_eq!(trazos(&otra), 3, "guardar no pisa lo que llego");
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
