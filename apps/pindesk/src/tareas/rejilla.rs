//! **La vista de Tareas en tarjetas cuadradas** (tareas-v4): la logica pura.
//!
//! El usuario (5-oct): «que en la ventana de tareas se tenga dos
//! visualizaciones: uno como la actual en lista y dos en formato de
//! tarjetas cuadradas, de forma que si pego una foto la foto este dentro
//! como fondo del cuadrado [...] y si tiene varias fotos que aparezca como
//! si en el borde hubiera mas bordes simbolizando que hay mas tarjetas
//! detras».
//!
//! La rejilla de cuadrados se quito el 29-nov-2026 (Android a05992b9: «quita
//! la visualizacion de lista y manten solo la de kanban y horario»); sus
//! tarjetas siguen siendo las del tablero ([`super::kanban`]), y aqui queda
//! lo comun: la vista recordada, las celdas, el clic y las partes de una
//! tarjeta.
//!
//! Aqui se decide donde va cada cosa dentro de una tarjeta; la
//! ventana pinta Y apunta los clics con estas mismas cajas (regla del
//! proyecto: una sola disposicion para las dos cosas, asi el clic nunca cae
//! al lado de lo pintado). Los grupos son los mismos que los de la lista
//! ([`super::tarjetas::agrupar`]): cambiar de vista no cambia que se ve.

#![forbid(unsafe_code)]

use std::path::Path;

use pindesk_render::RectF;

use super::tarjetas::{Colocada, Pieza};

// ------------------------------------------------------------------- vista

/// Como se ensenan las tareas: Kanban u Horario. Lo puro (su
/// palabra, su atajo, el ancho de la ventana) vive en `pindesk-ui`; aqui,
/// recordarla en disco ([`Recordada`]).
pub use pindesk_ui::vista_tareas::Vista;

/// Donde se recuerda la vista elegida, en la carpeta de datos: una palabra.
const FICHERO_VISTA: &str = "tareas-vista.txt";

/// La vista elegida, recordada en `tareas-vista.txt`. Quien la tenia en la
/// «lista» (que se quito el 25-oct-2026) o en las «tarjetas» (29-nov-2026)
/// abre en el tablero.
pub trait Recordada: Sized {
    fn leer(raiz: &Path) -> Self;
    fn guardar(self, raiz: &Path);
}

impl Recordada for Vista {
    fn leer(raiz: &Path) -> Vista {
        std::fs::read_to_string(raiz.join(FICHERO_VISTA))
            .map(|s| Vista::de_texto(&s))
            .unwrap_or_default()
    }

    /// Recordarla es un detalle: si no se puede escribir, se dice en el
    /// registro y la ventana sigue con la elegida.
    fn guardar(self, raiz: &Path) {
        if let Err(e) = std::fs::write(raiz.join(FICHERO_VISTA), self.como_texto()) {
            tracing::warn!(?e, "tareas: no se pudo recordar la vista");
        }
    }
}

// ----------------------------------------------------------------- colocar

/// Una pieza en su caja: `x` desde el borde del contenido, `y` desde lo
/// alto del contenido.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Celda {
    pub pieza: Pieza,
    pub caja: RectF,
}

/// Las celdas como piezas de la columna (su `y` y su alto): lo que usan el
/// orden del teclado y llevar la del foco a la vista, igual en las dos
/// vistas.
pub fn colocadas(celdas: &[Celda]) -> Vec<Colocada> {
    celdas
        .iter()
        .map(|c| Colocada {
            pieza: c.pieza,
            y: c.caja.y,
            alto: c.caja.alto,
        })
        .collect()
}

fn dentro(r: RectF, x: f32, y: f32) -> bool {
    x >= r.x && x <= r.x + r.ancho && y >= r.y && y <= r.y + r.alto
}

/// La pieza bajo el punto `(x, y)` del contenido. Los huecos no son de
/// nadie.
pub fn pieza_en(celdas: &[Celda], x: f32, y: f32) -> Option<Pieza> {
    celdas
        .iter()
        .find(|c| dentro(c.caja, x, y))
        .map(|c| c.pieza)
}

// ------------------------------------------------------------------ teclado

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direccion {
    Izquierda,
    Derecha,
    Arriba,
    Abajo,
}

// ------------------------------------------------------------ una tarjeta

/// Los bordes de detras de una tarea con varias fotos, del mas lejano al
/// mas cercano: uno con dos fotos, dos con tres o mas (mas no se distingue).
/// Cada uno es la tarjeta corrida arriba a la derecha, como una pila de
/// cartas. Las tareas ya pintan la pila con `v2::tarjeta::pila`; esta
/// cuenta se queda porque el timeline coloca con ella sus tarjetas.
pub fn pila(c: RectF, fotos: usize, s: f32) -> Vec<RectF> {
    let capas = fotos.saturating_sub(1).min(2);
    (1..=capas)
        .rev()
        .map(|k| RectF {
            x: c.x + 5.0 * s * k as f32,
            y: c.y - 5.0 * s * k as f32,
            ..c
        })
        .collect()
}

/// El texto recortado para que quepa en `max_alto` (lo mide `medir`, con
/// los renglones partidos como se pintan): si no cabe, lo mas largo que
/// quepa con «…» al final. Por letras, no por bytes.
pub fn recortar_a_renglones(
    texto: &str,
    max_alto: f32,
    medir: &mut dyn FnMut(&str) -> f32,
) -> String {
    if texto.is_empty() || medir(texto) <= max_alto {
        return texto.to_string();
    }
    let cortes: Vec<usize> = texto.char_indices().map(|(i, _)| i).collect();
    let con_puntos = |k: usize| format!("{}…", texto[..cortes[k]].trim_end());
    // El prefijo de `k` letras mas largo que cabe: a saltos.
    let (mut bajo, mut alto) = (0usize, cortes.len() - 1);
    while bajo < alto {
        let mitad = (bajo + alto).div_ceil(2);
        if medir(&con_puntos(mitad)) <= max_alto {
            bajo = mitad;
        } else {
            alto = mitad - 1;
        }
    }
    con_puntos(bajo)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una celda en `(x, y)` de `ancho` x `alto`.
    fn celda(pieza: Pieza, x: f32, y: f32, ancho: f32, alto: f32) -> Celda {
        Celda {
            pieza,
            caja: RectF { x, y, ancho, alto },
        }
    }

    #[test]
    fn el_clic_cae_en_la_tarjeta_que_se_pinto_y_los_huecos_no_son_de_nadie() {
        // Un encabezado y dos tarjetas de 200 con 12 de hueco, como las
        // coloca el tablero.
        let c = [
            celda(Pieza::Encabezado(0), 0.0, 0.0, 412.0, 40.0),
            celda(Pieza::Tarjeta(0, 1), 0.0, 48.0, 200.0, 200.0),
            celda(Pieza::Tarjeta(0, 2), 212.0, 48.0, 200.0, 120.0),
        ];
        assert_eq!(pieza_en(&c, 10.0, 10.0), Some(Pieza::Encabezado(0)));
        assert_eq!(pieza_en(&c, 1.0, 50.0), Some(Pieza::Tarjeta(0, 1)));
        assert_eq!(pieza_en(&c, 213.0, 50.0), Some(Pieza::Tarjeta(0, 2)));
        // Caso negativo: el hueco entre columnas, debajo de la corta y
        // fuera de todo.
        assert_eq!(pieza_en(&c, 206.0, 50.0), None);
        assert_eq!(pieza_en(&c, 220.0, 200.0), None);
        assert_eq!(pieza_en(&c, -1.0, 50.0), None);
        // Las piezas de columna conservan el orden y la altura.
        let col = colocadas(&c);
        assert_eq!(col[1].y, 48.0);
        assert_eq!(col[2].alto, 120.0);
    }

    #[test]
    fn la_pila_tiene_un_borde_por_foto_de_mas_hasta_dos() {
        let c = RectF {
            x: 0.0,
            y: 20.0,
            ancho: 200.0,
            alto: 200.0,
        };
        assert!(pila(c, 0, 1.0).is_empty());
        assert!(
            pila(c, 1, 1.0).is_empty(),
            "caso negativo: una foto no es pila"
        );
        let dos = pila(c, 2, 1.0);
        assert_eq!(dos.len(), 1);
        assert_eq!((dos[0].x, dos[0].y), (5.0, 15.0));
        let muchas = pila(c, 7, 1.0);
        assert_eq!(muchas.len(), 2);
        // El mas lejano primero (se pinta debajo).
        assert_eq!((muchas[0].x, muchas[0].y), (10.0, 10.0));
        assert_eq!(muchas[1].ancho, 200.0);
    }

    #[test]
    fn el_texto_largo_se_corta_con_puntos_suspensivos() {
        // Diez letras por renglon de 20 de alto.
        let mut medir = |t: &str| (t.chars().count() as f32 / 10.0).ceil() * 20.0;
        assert_eq!(recortar_a_renglones("corto", 40.0, &mut medir), "corto");
        let largo = "ñandú come mucho pan con queso cada mañana";
        let r = recortar_a_renglones(largo, 40.0, &mut medir);
        assert!(r.ends_with('…'), "{r}");
        assert!(r.chars().count() <= 20, "{r}");
        assert!(largo.starts_with(r.trim_end_matches('…')));
        // Caso negativo: lo vacio sigue vacio, y si no cabe ni una letra
        // queda solo «…», sin partir una letra por la mitad.
        assert_eq!(recortar_a_renglones("", 0.0, &mut medir), "");
        assert_eq!(recortar_a_renglones("ñu", 0.0, &mut medir), "…");
    }

    #[test]
    fn la_vista_se_lee_de_una_palabra_y_la_lista_y_las_tarjetas_de_antes_son_kanban() {
        assert_eq!(Vista::de_texto("tarjetas\n"), Vista::Kanban);
        assert_eq!(Vista::de_texto(Vista::Horario.como_texto()), Vista::Horario);
        let raiz = std::env::temp_dir().join(format!("pixpin-tareas-vista-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        Vista::Horario.guardar(&raiz);
        assert_eq!(Vista::leer(&raiz), Vista::Horario);
        // Quien la tenia en la lista o en las tarjetas (quitadas) abre en
        // el tablero.
        std::fs::write(raiz.join(FICHERO_VISTA), "lista").unwrap();
        assert_eq!(Vista::leer(&raiz), Vista::Kanban);
        std::fs::write(raiz.join(FICHERO_VISTA), "tarjetas").unwrap();
        assert_eq!(Vista::leer(&raiz), Vista::Kanban);
        // Caso negativo: sin fichero o con basura, el tablero.
        assert_eq!(Vista::de_texto("rejilla"), Vista::Kanban);
        let _ = std::fs::remove_dir_all(&raiz);
        assert_eq!(Vista::leer(&raiz), Vista::Kanban);
    }
}
