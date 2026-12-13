//! **Figuras**: la biblioteca de figuras de los lienzos, la MISMA que en
//! Windows y Android (`pindesk_motor2d::biblioteca`, el `figuras.json` que
//! viaja en el chat «Asistente»). Cada figura con su miniatura y su nombre;
//! pulsarla la pone en un lienzo nuevo de «Mensajes guardados» y lo abre.
//! Supr quita la que tiene el raton encima.

use std::path::{Path, PathBuf};

use pindesk_motor2d::Escena;
use pindesk_motor2d::biblioteca::{self, FiguraGuardada};
use pindesk_motor2d::excalidraw::{self, Lienzo as Documento};
use pindesk_proyecto::almacen;
use pindesk_proyecto::cuaderno::{self, Mensaje};
use pindesk_render::Pintor;
use pindesk_ui::funciones::Funcion;

use super::{CABECERA, cabecera, colores};
use crate::chat;
use crate::orden::Orden;
use crate::principal::Colores;
use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja};

const LADO: f32 = 150.0;
/// Dentro de la carpeta del chat «Asistente» (`biblioteca_figuras.rs`).
const EN_EL_CHAT: &str = "android/pins/draw/figuras.json";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    Una(usize),
}

pub struct Figuras {
    raiz: PathBuf,
    c: Colores,
    ruta: PathBuf,
    figuras: Vec<FiguraGuardada>,
    zonas: Zonas<Z>,
    encima: Option<Z>,
    desplazado: f32,
    alto_total: f32,
    alto_vista: f32,
    aviso: Option<String>,
}

/// Donde esta la biblioteca: en el chat «Asistente» si lo hay, y si no el
/// `figuras.json` de antes en la raiz.
fn ruta(raiz: &Path) -> PathBuf {
    chat::proyectos(raiz)
        .into_iter()
        .find(|f| f.es_asistente())
        .map(|f| almacen::carpeta(raiz, &f.id).join(EN_EL_CHAT))
        .filter(|r| r.exists())
        .unwrap_or_else(|| raiz.join("figuras.json"))
}

impl Figuras {
    pub fn nuevas(raiz: PathBuf, oscuro: bool) -> Figuras {
        let mut f = Figuras {
            ruta: ruta(&raiz),
            raiz,
            c: colores(oscuro),
            figuras: Vec::new(),
            zonas: Zonas::default(),
            encima: None,
            desplazado: 0.0,
            alto_total: 0.0,
            alto_vista: 0.0,
            aviso: None,
        };
        f.refrescar();
        f
    }

    /// Un lienzo nuevo en «Mensajes guardados» con la figura dentro.
    fn usar(&mut self, i: usize) -> Respuesta {
        let Some(f) = self.figuras.get(i) else {
            return Respuesta::Nada;
        };
        let mut escena = Escena::nueva();
        for e in &f.elementos {
            let mut e = e.clone();
            e.mover(100.0, 100.0);
            escena.anadir(e);
        }
        let doc = excalidraw::con_escena(&Documento::vacio(), &escena);
        let json = excalidraw::escribir(&doc);
        let nombre = f.nombre.clone();
        let raiz = self.raiz.clone();
        let hecho = (|| -> std::io::Result<(String, String)> {
            let proyecto = chat::guardados(&raiz)?;
            let referencia = pindesk_proyecto::codigos::nuevo();
            let ruta = almacen::lienzo(&raiz, &proyecto, &referencia);
            if let Some(padre) = ruta.parent() {
                std::fs::create_dir_all(padre)?;
            }
            std::fs::write(&ruta, &json)?;
            let mut m = Mensaje::adjunto(
                cuaderno::Clase::Dibujo,
                cuaderno::NOMBRE_DE_SERIE_DEL_LIENZO,
                &format!("lienzos/{referencia}.excalidraw"),
                json.len() as i64,
                &chat::sello(&raiz, &proyecto)?,
            );
            m.referencia = Some(referencia.clone());
            m.nombre = nombre.chars().take(80).collect();
            cuaderno::anadir(&almacen::carpeta(&raiz, &proyecto), &m)?;
            chat::subir(&raiz, &proyecto, m.cuando, &m.nombre)?;
            Ok((proyecto, referencia))
        })();
        match hecho {
            Ok((p, r)) => Respuesta::Hacer(Orden::AbrirLienzo(p, r)),
            Err(e) => {
                self.aviso = Some(format!("No se pudo crear el lienzo: {e}"));
                Respuesta::Repintar
            }
        }
    }

    fn quitar(&mut self, i: usize) -> Respuesta {
        if i >= self.figuras.len() {
            return Respuesta::Nada;
        }
        self.figuras.remove(i);
        if !biblioteca::guardar(&self.ruta, &self.figuras) {
            self.aviso = Some("No se pudo guardar la biblioteca".into());
        }
        self.encima = None;
        Respuesta::Repintar
    }

    fn desplazar(&mut self, dy: f32) -> Respuesta {
        let max = (self.alto_total - self.alto_vista).max(0.0);
        let nuevo = (self.desplazado + dy).clamp(0.0, max);
        if nuevo == self.desplazado {
            return Respuesta::Nada;
        }
        self.desplazado = nuevo;
        Respuesta::Repintar
    }
}

impl Pantalla for Figuras {
    fn fondo(&self) -> u32 {
        0
    }

    fn nombre(&self) -> &'static str {
        "figuras"
    }

    fn refrescar(&mut self) {
        self.ruta = ruta(&self.raiz);
        self.figuras = biblioteca::cargar(&self.ruta);
    }

    fn pintar(&mut self, p: &Pintor, _cx: &mut Contexto, ancho: f32, alto: f32) {
        let c = self.c;
        self.zonas.limpiar();
        p.limpiar(c.lista);
        let linea = match self.figuras.len() {
            0 => "La biblioteca está vacía".to_string(),
            1 => "1 figura · pulsa para usarla en un lienzo".to_string(),
            n => format!("{n} figuras · pulsa una para usarla en un lienzo"),
        };
        cabecera(p, &c, Funcion::Figuras, &linea, ancho);
        let arriba = CABECERA + 10.0;
        self.alto_vista = alto - arriba;
        let columnas = ((ancho - 20.0) / (LADO + 14.0)).floor().max(1.0) as usize;
        let x0 = (ancho - columnas as f32 * (LADO + 14.0) + 14.0) / 2.0;
        self.alto_total = self.figuras.len().div_ceil(columnas) as f32 * (LADO + 40.0) + 20.0;
        p.con_recorte(caja(0.0, arriba, ancho, alto - arriba), |p| {
            if self.figuras.is_empty() {
                ui::centrado(
                    p,
                    "Las figuras que guardes desde un lienzo (aquí, en Windows o en el móvil) salen aquí.",
                    caja(0.0, arriba + 50.0, ancho, 24.0),
                    14.0,
                    c.apagado,
                );
            }
            for (i, f) in self.figuras.iter().enumerate() {
                let (fi, co) = (i / columnas, i % columnas);
                let x = x0 + co as f32 * (LADO + 14.0);
                let y = arriba + 10.0 + fi as f32 * (LADO + 40.0) - self.desplazado;
                if y > alto || y + LADO + 40.0 < arriba {
                    continue;
                }
                let r = caja(x, y, LADO, LADO);
                let sobre = self.encima == Some(Z::Una(i));
                p.rellenar_redondeado(r, 12.0, if sobre { c.fila_sobre } else { c.buscador });
                p.rellenar_redondeado(
                    caja(r.x + 6.0, r.y + 6.0, r.ancho - 12.0, r.alto - 12.0),
                    8.0,
                    pindesk_render::Color::BLANCO,
                );
                super::lienzo::miniatura(p, &f.elementos, r);
                p.texto_linea(&f.nombre, x + 2.0, y + LADO + 8.0, 13.0, LADO - 4.0, c.texto);
                self.zonas.poner(caja(x, y, LADO, LADO + 28.0), Z::Una(i));
            }
            if let Some(a) = &self.aviso {
                p.texto(a, 16.0, alto - 26.0, 12.0, ui::tema::ROJO);
            }
        });
    }

    fn raton(&mut self, x: f32, y: f32) -> Respuesta {
        let z = self.zonas.en(x, y);
        if z != self.encima {
            self.encima = z;
            return Respuesta::Repintar;
        }
        Respuesta::Nada
    }

    fn pulsar(&mut self, x: f32, y: f32, derecho: bool) -> Respuesta {
        match self.zonas.en(x, y) {
            Some(Z::Una(i)) if !derecho => self.usar(i),
            Some(Z::Una(i)) => Respuesta::CopiarTexto(self.figuras[i].nombre.clone()),
            None => Respuesta::Nada,
        }
    }

    fn rueda(&mut self, pasos: f32) -> Respuesta {
        self.desplazar(-pasos * 60.0)
    }

    fn tecla(&mut self, t: Tecla, ctrl: bool) -> Respuesta {
        match t {
            Tecla::Esc => Respuesta::Cerrar,
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("w") => Respuesta::Cerrar,
            Tecla::Supr => match self.encima {
                Some(Z::Una(i)) => self.quitar(i),
                None => Respuesta::Nada,
            },
            Tecla::Arriba => self.desplazar(-60.0),
            Tecla::Abajo => self.desplazar(60.0),
            _ => Respuesta::Nada,
        }
    }
}
