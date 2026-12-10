//! **Donde cae cada cosa** de la captura v2, sin pantalla.
//!
//! Todo en pixeles fisicos del escritorio virtual (los mismos que trae el
//! raton), con las medidas de la maqueta en pixeles logicos multiplicadas
//! por la escala del monitor. Pintar y repartir el clic salen de aqui: si
//! salieran de dos sitios, un dia el boton responderia donde no se ve.

use pindesk_geom::{Punto, Rect};

/// Lo que se elige en la barra de abajo. Cada uno con su letra (D: solo
/// valen dentro del overlay enfocado).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modo {
    /// Arrastrar una zona libre, o un clic sobre lo resaltado.
    Zona,
    /// La ventana entera bajo el raton.
    Ventana,
    /// La pantalla entera bajo el raton.
    Pantalla,
    Scroll,
    Gif,
    PinEnVivo,
    /// Leer el texto de la zona (OCR) y copiarlo.
    Texto,
}

impl Modo {
    pub const TODOS: [Modo; 7] = [
        Modo::Zona,
        Modo::Ventana,
        Modo::Pantalla,
        Modo::Scroll,
        Modo::Gif,
        Modo::PinEnVivo,
        Modo::Texto,
    ];

    /// **Los que salen en la barra de abajo** (7-dic-2026, el dueno: quitar
    /// «Pantalla» y «Texto»). Los dos siguen existiendo por sus otros
    /// caminos: la pantalla entera con Ctrl+A y su letra, y el texto (OCR)
    /// con el comando «Copiar texto» de la bandeja o de su atajo, con su
    /// letra y con Ctrl+T sobre la zona ya elegida.
    pub const EN_LA_BARRA: [Modo; 5] = [
        Modo::Zona,
        Modo::Ventana,
        Modo::Scroll,
        Modo::Gif,
        Modo::PinEnVivo,
    ];

    pub fn letra(self) -> char {
        match self {
            Modo::Zona => 'Z',
            Modo::Ventana => 'V',
            Modo::Pantalla => 'P',
            Modo::Scroll => 'S',
            Modo::Gif => 'G',
            Modo::PinEnVivo => 'L',
            Modo::Texto => 'T',
        }
    }

    /// El modo de una tecla virtual (las letras van en mayuscula).
    pub fn de_tecla(vk: u32) -> Option<Modo> {
        let c = char::from_u32(vk)?;
        Modo::TODOS.into_iter().find(|m| m.letra() == c)
    }
}

/// Que hay bajo el raton en la barra de los modos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnModos {
    Modo(Modo),
    /// Dentro del panel pero en ningun boton: el clic se lo traga igual.
    Fondo,
}

/// Medidas de la maqueta (pixeles logicos).
const PADDING: u32 = 8;
const MODO_ANCHO: u32 = 100;
const MODO_ALTO: u32 = 76;
const HUECO: u32 = 4;
const SEPARADOR: u32 = 13;
const MARGEN_ABAJO: u32 = 24;

fn e(v: u32, escala: u32) -> u32 {
    v * escala.max(100) / 100
}

/// La barra de los modos, abajo en el centro del monitor. Una sola fila:
/// la seleccion es siempre libre (7-dic-2026, el dueno quito las medidas,
/// las proporciones y «Repetir la ultima zona»).
#[derive(Debug, Clone, PartialEq)]
pub struct BarraModos {
    pub panel: Rect,
    pub modos: Vec<(Modo, Rect)>,
    /// Donde va la raya entre los de capturar y los de hacer otra cosa.
    pub separador_x: i32,
    pub escala: u32,
}

impl BarraModos {
    pub fn colocar(area_trabajo: Rect, escala: u32) -> BarraModos {
        let s = |v| e(v, escala);
        let n = Modo::EN_LA_BARRA.len() as u32;
        let interior = n * s(MODO_ANCHO) + (n - 1) * s(HUECO) + s(SEPARADOR);
        let ancho = interior + 2 * s(PADDING);
        let alto = s(PADDING) * 2 + s(MODO_ALTO);
        let x = area_trabajo.x + (area_trabajo.ancho as i32 - ancho as i32) / 2;
        let y = area_trabajo.abajo() - s(MARGEN_ABAJO) as i32 - alto as i32;
        let panel = Rect { x, y, ancho, alto };

        // Los cinco, con la raya delante del GIF: los de capturar a la
        // izquierda y los que graban o siguen en vivo a la derecha.
        let mut cx = x + s(PADDING) as i32;
        let fy = y + s(PADDING) as i32;
        let mut modos = Vec::with_capacity(Modo::EN_LA_BARRA.len());
        let mut separador_x = 0;
        for m in Modo::EN_LA_BARRA {
            if m == Modo::Gif {
                separador_x = cx - s(HUECO) as i32 + s(SEPARADOR) as i32 / 2;
                cx += s(SEPARADOR) as i32;
            }
            modos.push((
                m,
                Rect {
                    x: cx,
                    y: fy,
                    ancho: s(MODO_ANCHO),
                    alto: s(MODO_ALTO),
                },
            ));
            cx += (s(MODO_ANCHO) + s(HUECO)) as i32;
        }
        BarraModos {
            panel,
            modos,
            separador_x,
            escala,
        }
    }

    pub fn en(&self, p: Punto) -> Option<EnModos> {
        if !self.panel.contiene(p) {
            return None;
        }
        if let Some((m, _)) = self.modos.iter().find(|(_, r)| r.contiene(p)) {
            return Some(EnModos::Modo(*m));
        }
        Some(EnModos::Fondo)
    }
}

/// La fila de pistas de arriba (los gestos con Alt). Solo informa: no
/// tiene botones, y el clic pasa a la seleccion.
pub fn fila_de_pistas(area_trabajo: Rect, escala: u32) -> Rect {
    let s = |v| e(v, escala);
    Rect {
        x: area_trabajo.x + s(24) as i32,
        y: area_trabajo.y + s(20) as i32,
        ancho: area_trabajo.ancho.saturating_sub(2 * s(24)),
        alto: s(48),
    }
}

/// Las acciones de despues de elegir, en su orden: la principal primero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accion {
    Copiar,
    Pinear,
    /// Al chat de un proyecto (Ctrl+M). Ya no tiene boton (7-dic-2026):
    /// sigue con su atajo, y su selector cuelga de la barra de acciones.
    AlChat,
    /// «PixAgent» (8-nov-2026): la captura como tarea del agente avanzado.
    /// Solo con su integracion encendida. Sin boton desde el 7-dic-2026;
    /// sigue con Ctrl+G.
    PixAgent,
    /// Leer el texto (OCR). Sin boton desde el 7-dic-2026; sigue con Ctrl+T.
    Texto,
    Guardar,
    Descartar,
}

impl Accion {
    /// **Las de la barra de acciones** (7-dic-2026, el dueno): Copiar,
    /// Pinear y Guardar, y la X de descartar en su propio grupo, como la X
    /// de la barra universal. «Al chat», «PixAgent» y «Texto» salieron de la
    /// barra y se quedan en sus atajos.
    pub const DE_LA_BARRA: [Accion; 4] = [
        Accion::Copiar,
        Accion::Pinear,
        Accion::Guardar,
        Accion::Descartar,
    ];

    /// Todas, en el orden de sus rotulos (`Textos::acciones`).
    pub const TODAS: [Accion; 7] = [
        Accion::Copiar,
        Accion::Pinear,
        Accion::AlChat,
        Accion::PixAgent,
        Accion::Texto,
        Accion::Guardar,
        Accion::Descartar,
    ];

    /// La tecla del atajo, para el globo del boton.
    pub fn atajo(self) -> &'static str {
        match self {
            Accion::Copiar => "Enter",
            Accion::Pinear => "Ctrl+P",
            Accion::AlChat => "Ctrl+M",
            Accion::PixAgent => "Ctrl+G",
            Accion::Texto => "Ctrl+T",
            Accion::Guardar => "Ctrl+S",
            Accion::Descartar => "Esc",
        }
    }

    /// Si el boton es solo el icono (con su nombre en el globo), como los de
    /// la barra universal. Pinear lleva ademas su nombre escrito.
    pub fn solo_icono(self) -> bool {
        self != Accion::Pinear
    }

    fn ancho_logico(self) -> u32 {
        if self.solo_icono() {
            LADO_ACCION
        } else {
            ANCHO_PINEAR
        }
    }

    /// La accion de una tecla, con Ctrl o sin el. Enter y Ctrl+C copian.
    pub fn de_tecla(vk: u32, ctrl: bool, shift: bool) -> Option<Accion> {
        const VK_RETURN: u32 = 0x0D;
        const VK_ESCAPE: u32 = 0x1B;
        match (vk, ctrl, shift) {
            (VK_RETURN, false, _) => Some(Accion::Copiar),
            (VK_ESCAPE, _, _) => Some(Accion::Descartar),
            (v, true, false) if v == u32::from(b'C') => Some(Accion::Copiar),
            (v, true, false) if v == u32::from(b'P') => Some(Accion::Pinear),
            (v, true, false) if v == u32::from(b'M') => Some(Accion::AlChat),
            (v, true, false) if v == u32::from(b'G') => Some(Accion::PixAgent),
            (v, true, false) if v == u32::from(b'T') => Some(Accion::Texto),
            (v, true, false) if v == u32::from(b'S') => Some(Accion::Guardar),
            _ => None,
        }
    }
}

/// La barra de acciones con las medidas de la barra universal
/// (`pindesk_ui::caja_herramientas`, las de Excalidraw): isla con 4 px de
/// relleno, botones de 36 separados 4, y un separador de 1 px con 4 de
/// margen antes de la X.
const LADO_ACCION: u32 = 36;
const ANCHO_PINEAR: u32 = 112;
const RELLENO_ACCIONES: u32 = 4;
const HUECO_ACCIONES: u32 = 4;
const SEPARADOR_ACCIONES: u32 = 1 + 2 * 4;

/// La barra de acciones, pegada bajo la zona.
#[derive(Debug, Clone, PartialEq)]
pub struct BarraAcciones {
    pub panel: Rect,
    pub botones: Vec<(Accion, Rect)>,
    /// La raya antes de la X, en x.
    pub separador_x: i32,
}

impl BarraAcciones {
    /// Lo que mide con estas `acciones`.
    pub fn ancho_de(acciones: &[Accion], escala: u32) -> u32 {
        let s = |v| e(v, escala);
        let n = acciones.len() as u32;
        let con_x = acciones.contains(&Accion::Descartar) && n > 1;
        2 * s(RELLENO_ACCIONES)
            + acciones.iter().map(|a| s(a.ancho_logico())).sum::<u32>()
            + n.saturating_sub(1) * s(HUECO_ACCIONES)
            + if con_x { s(SEPARADOR_ACCIONES) } else { 0 }
    }

    pub fn alto(escala: u32) -> u32 {
        e(LADO_ACCION + 2 * RELLENO_ACCIONES, escala)
    }

    pub fn en_origen_con(acciones: &[Accion], x: i32, y: i32, escala: u32) -> BarraAcciones {
        let s = |v| e(v, escala);
        let panel = Rect {
            x,
            y,
            ancho: Self::ancho_de(acciones, escala),
            alto: Self::alto(escala),
        };
        let mut cx = x + s(RELLENO_ACCIONES) as i32;
        let mut botones = Vec::new();
        let mut separador_x = 0;
        for (i, &a) in acciones.iter().enumerate() {
            if a == Accion::Descartar && i > 0 {
                separador_x = cx - s(HUECO_ACCIONES) as i32 + s(SEPARADOR_ACCIONES) as i32 / 2;
                cx += s(SEPARADOR_ACCIONES) as i32;
            }
            botones.push((
                a,
                Rect {
                    x: cx,
                    y: y + s(RELLENO_ACCIONES) as i32,
                    ancho: s(a.ancho_logico()),
                    alto: s(LADO_ACCION),
                },
            ));
            cx += (s(a.ancho_logico()) + s(HUECO_ACCIONES)) as i32;
        }
        BarraAcciones {
            panel,
            botones,
            separador_x,
        }
    }

    pub fn en(&self, p: Punto) -> Option<Option<Accion>> {
        if !self.panel.contiene(p) {
            return None;
        }
        Some(
            self.botones
                .iter()
                .find(|(_, r)| r.contiene(p))
                .map(|(a, _)| *a),
        )
    }

    pub fn boton(&self, a: Accion) -> Option<Rect> {
        self.botones.iter().find(|(b, _)| *b == a).map(|(_, r)| *r)
    }
}

/// **Donde van las dos barras de despues**, alrededor de la zona elegida:
/// la esquina de la barra universal (`barra`: lo que mide, de
/// `CajaHerramientas`) y la barra de acciones.
///
/// Lo preferido es la barra universal encima y la de acciones debajo. Si
/// arriba no cabe, la universal baja detras de la de acciones; si abajo
/// tampoco, las dos entran en la zona, pegadas a sus bordes. Siempre dentro
/// del area de trabajo del monitor.
pub fn colocar_despues(
    acciones: &[Accion],
    barra: (u32, u32),
    sel: Rect,
    area: Rect,
    escala: u32,
) -> (Punto, BarraAcciones) {
    let s = |v| e(v, escala);
    let (wa, ha) = barra;
    let (wb, hb) = (
        BarraAcciones::ancho_de(acciones, escala),
        BarraAcciones::alto(escala),
    );
    let x_de = |w: u32| {
        let min = area.x + s(8) as i32;
        let max = (area.derecha() - w as i32 - s(8) as i32).max(min);
        sel.x.clamp(min, max)
    };
    let hueco = s(10) as i32;
    let cabe_abajo = |y: i32, h: u32| y + h as i32 <= area.abajo() - s(8) as i32;

    let y_b_abajo = sel.abajo() + hueco;
    let acciones_fuera = cabe_abajo(y_b_abajo, hb);
    let y_b = if acciones_fuera {
        y_b_abajo
    } else {
        sel.abajo() - hueco - hb as i32
    };
    let y_a_arriba = sel.y - hueco - ha as i32;
    let y_a = if y_a_arriba >= area.y + s(8) as i32 {
        y_a_arriba
    } else if acciones_fuera && cabe_abajo(y_b + hb as i32 + s(8) as i32, ha) {
        y_b + hb as i32 + s(8) as i32
    } else {
        sel.y + hueco
    };
    (
        Punto {
            x: x_de(wa),
            y: y_a,
        },
        BarraAcciones::en_origen_con(acciones, x_de(wb), y_b.max(area.y), escala),
    )
}

/// El boton unico de confirmar de los modos que no preguntan (con scroll,
/// GIF, pin en vivo, texto): bajo la zona, o dentro si no cabe.
pub fn boton_confirmar(sel: Rect, area: Rect, escala: u32) -> Rect {
    let s = |v| e(v, escala);
    let (w, h) = (s(220), s(40));
    let min = area.x + s(8) as i32;
    let max = (area.derecha() - w as i32 - s(8) as i32).max(min);
    let x = sel.x.clamp(min, max);
    let y = if sel.abajo() + s(10) as i32 + h as i32 <= area.abajo() - s(8) as i32 {
        sel.abajo() + s(10) as i32
    } else {
        sel.abajo() - s(10) as i32 - h as i32
    };
    Rect {
        x,
        y,
        ancho: w,
        alto: h,
    }
}

/// Lo que mide la chapa de la clase en marcha (logico).
const ANCHO_CHAPA_CLASE: u32 = 200;

/// **La chapa de la clase en marcha** («● A la clase · 12:34»,
/// `a_la_clase`), junto a la barra de acciones (`acciones`, su panel): a su
/// derecha si cabe en el area de trabajo, si no a su izquierda, y si
/// tampoco, debajo. Mide lo que la barra de alto.
pub fn chapa_clase(acciones: Rect, area: Rect, escala: u32) -> Rect {
    let s = |v| e(v, escala);
    let (w, h) = (s(ANCHO_CHAPA_CLASE), acciones.alto);
    let hueco = s(8) as i32;
    let derecha = acciones.derecha() + hueco;
    let izquierda = acciones.x - hueco - w as i32;
    let (x, y) = if derecha + w as i32 <= area.derecha() - hueco {
        (derecha, acciones.y)
    } else if izquierda >= area.x + hueco {
        (izquierda, acciones.y)
    } else {
        let min = area.x + hueco;
        let max = (area.derecha() - w as i32 - hueco).max(min);
        (acciones.x.clamp(min, max), acciones.abajo() + hueco)
    };
    Rect {
        x,
        y,
        ancho: w,
        alto: h,
    }
}

/// Que hay bajo el raton en el selector de proyecto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnSelector {
    Buscar,
    Fila(usize),
    Comentario,
    Enviar,
    Fondo,
}

/// Cuantos proyectos se ensenan a la vez. Los demas, buscando.
pub const FILAS_SELECTOR: usize = 6;

/// El selector de proyecto de «Al chat», colgado del boton.
#[derive(Debug, Clone, PartialEq)]
pub struct Selector {
    pub panel: Rect,
    pub buscar: Rect,
    pub rotulo_y: i32,
    pub filas: Vec<Rect>,
    pub linea_y: i32,
    pub comentario: Rect,
    pub enviar: Rect,
}

impl Selector {
    pub fn colocar(boton: Rect, area: Rect, filas: usize, escala: u32) -> Selector {
        let s = |v| e(v, escala);
        let n = filas.clamp(1, FILAS_SELECTOR) as u32;
        let ancho = s(340);
        let alto = s(8) + s(40) + s(28) + n * s(44) + s(13) + s(40) + s(8);
        let min = area.x + s(8) as i32;
        let max = (area.derecha() - ancho as i32 - s(8) as i32).max(min);
        let x = boton.x.clamp(min, max);
        let abajo = boton.abajo() + s(14) as i32;
        let y = if abajo + alto as i32 <= area.abajo() - s(8) as i32 {
            abajo
        } else {
            (boton.y - s(14) as i32 - alto as i32).max(area.y + s(8) as i32)
        };
        let panel = Rect { x, y, ancho, alto };
        let ix = x + s(8) as i32;
        let iw = ancho - 2 * s(8);
        let buscar = Rect {
            x: ix,
            y: y + s(8) as i32,
            ancho: iw,
            alto: s(40),
        };
        let rotulo_y = buscar.abajo();
        let mut v = Vec::new();
        let mut fy = rotulo_y + s(28) as i32;
        for _ in 0..filas.min(FILAS_SELECTOR) {
            v.push(Rect {
                x: ix,
                y: fy,
                ancho: iw,
                alto: s(44),
            });
            fy += s(44) as i32;
        }
        // Sin filas que ensenar (la busqueda no encontro nada) el hueco de
        // una fila se queda para el aviso: el panel no da saltos.
        let fin_filas = rotulo_y + s(28) as i32 + (n * s(44)) as i32;
        let linea_y = fin_filas + s(6) as i32;
        let wy = linea_y + s(7) as i32;
        let enviar_w = s(84);
        let comentario = Rect {
            x: ix,
            y: wy,
            ancho: iw - enviar_w - s(8),
            alto: s(40),
        };
        let enviar = Rect {
            x: comentario.derecha() + s(8) as i32,
            y: wy,
            ancho: enviar_w,
            alto: s(40),
        };
        Selector {
            panel,
            buscar,
            rotulo_y,
            filas: v,
            linea_y,
            comentario,
            enviar,
        }
    }

    pub fn en(&self, p: Punto) -> Option<EnSelector> {
        if !self.panel.contiene(p) {
            return None;
        }
        if self.buscar.contiene(p) {
            return Some(EnSelector::Buscar);
        }
        if let Some(i) = self.filas.iter().position(|r| r.contiene(p)) {
            return Some(EnSelector::Fila(i));
        }
        if self.comentario.contiene(p) {
            return Some(EnSelector::Comentario);
        }
        if self.enviar.contiene(p) {
            return Some(EnSelector::Enviar);
        }
        Some(EnSelector::Fondo)
    }
}

/// Los proyectos que casan con lo buscado, en el orden de la lista: sin
/// distinguir mayusculas ni tildes, por cualquier trozo del nombre.
pub fn filtrar<'a>(proyectos: &'a [(String, String)], busqueda: &str) -> Vec<&'a (String, String)> {
    let b = sin_tildes(busqueda.trim());
    proyectos
        .iter()
        .filter(|(_, nombre)| b.is_empty() || sin_tildes(nombre).contains(&b))
        .collect()
}

fn sin_tildes(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            otro => otro,
        })
        .collect()
}

const LUPA_ANCHO: u32 = 200;
const LUPA_IMAGEN_ALTO: u32 = 120;
const LUPA_ALTO: u32 = 252;

/// La lupa con el codigo de color, junto al cursor y del lado donde quepa.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelLupa {
    pub panel: Rect,
    pub imagen: Rect,
    /// Cuantos pixeles reales caben a lo ancho y a lo alto del cristal.
    pub fuente: (u32, u32),
}

/// Aumento de la lupa: cada pixel de la pantalla se ve de ocho.
pub const AUMENTO_LUPA: u32 = 8;

impl PanelLupa {
    pub fn colocar(cursor: Punto, monitor: Rect, escala: u32) -> PanelLupa {
        let s = |v| e(v, escala);
        let (w, h) = (s(LUPA_ANCHO), s(LUPA_ALTO));
        let m = s(24) as i32;
        let mut x = cursor.x + m;
        let mut y = cursor.y + m;
        if x + w as i32 > monitor.derecha() {
            x = cursor.x - m - w as i32;
        }
        if y + h as i32 > monitor.abajo() {
            y = cursor.y - m - h as i32;
        }
        x = x.clamp(monitor.x, (monitor.derecha() - w as i32).max(monitor.x));
        y = y.clamp(monitor.y, (monitor.abajo() - h as i32).max(monitor.y));
        let imagen = Rect {
            x: x + s(10) as i32,
            y: y + s(10) as i32,
            ancho: w - 2 * s(10),
            alto: s(LUPA_IMAGEN_ALTO),
        };
        // Impar, para que el pixel del cursor caiga justo en el centro.
        let impar = |v: u32| {
            let n = (v / (AUMENTO_LUPA * escala.max(100) / 100)).max(1);
            if n % 2 == 0 { n - 1 } else { n }.max(1)
        };
        PanelLupa {
            panel: Rect {
                x,
                y,
                ancho: w,
                alto: h,
            },
            imagen,
            fuente: (impar(imagen.ancho), impar(imagen.alto)),
        }
    }

    /// La region de la pantalla que se amplia, centrada en el cursor y
    /// corrida (no encogida) para no salirse del monitor.
    pub fn region(&self, cursor: Punto, monitor: Rect) -> Rect {
        let (fw, fh) = self.fuente;
        let x = (cursor.x - fw as i32 / 2).clamp(monitor.x, monitor.derecha() - fw as i32);
        let y = (cursor.y - fh as i32 / 2).clamp(monitor.y, monitor.abajo() - fh as i32);
        Rect {
            x,
            y,
            ancho: fw,
            alto: fh,
        }
    }
}

/// La etiqueta con el nombre de la ventana resaltada, encima de ella (o
/// dentro, si arriba no cabe).
pub fn etiqueta_de_ventana(resaltado: Rect, ancho: u32, monitor: Rect, escala: u32) -> Rect {
    let s = |v| e(v, escala);
    let alto = s(38);
    let y = if resaltado.y - (s(12) + alto) as i32 >= monitor.y {
        resaltado.y - (s(12) + alto) as i32
    } else {
        resaltado.y.max(monitor.y) + s(8) as i32
    };
    let min = monitor.x + s(8) as i32;
    let max = (monitor.derecha() - ancho as i32 - s(8) as i32).max(min);
    Rect {
        x: resaltado.x.clamp(min, max),
        y,
        ancho,
        alto,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn area() -> Rect {
        Rect {
            x: 0,
            y: 0,
            ancho: 1920,
            alto: 1040,
        }
    }

    #[test]
    fn la_chapa_de_la_clase_va_al_lado_de_la_barra_y_nunca_fuera() {
        let barra = Rect {
            x: 100,
            y: 500,
            ancho: 300,
            alto: 44,
        };
        let c = chapa_clase(barra, area(), 100);
        assert_eq!((c.x, c.y, c.alto), (408, 500, 44), "a la derecha");
        // Pegada al borde derecho: a la izquierda.
        let al_borde = Rect { x: 1600, ..barra };
        let c = chapa_clase(al_borde, area(), 100);
        assert_eq!((c.x, c.y), (1600 - 8 - 200, 500));
        // Caso negativo: no cabe a ningun lado; debajo, dentro del area.
        let estrecha = Rect {
            ancho: 500,
            ..area()
        };
        let ancha = Rect {
            x: 50,
            ancho: 400,
            ..barra
        };
        let c = chapa_clase(ancha, estrecha, 100);
        assert_eq!(c.y, 500 + 44 + 8);
        assert!(c.x >= 8 && c.derecha() <= 500 - 8);
    }

    #[test]
    fn las_letras_de_los_modos_son_las_de_la_maqueta_y_no_se_repiten() {
        let letras: String = Modo::TODOS.iter().map(|m| m.letra()).collect();
        assert_eq!(letras, "ZVPSGLT");
        for m in Modo::TODOS {
            assert_eq!(Modo::de_tecla(m.letra() as u32), Some(m));
        }
        // Caso negativo: R es repetir la ultima zona, C copiar el color; no
        // son modos.
        assert_eq!(Modo::de_tecla(u32::from(b'R')), None);
        assert_eq!(Modo::de_tecla(u32::from(b'C')), None);
        assert_eq!(Modo::de_tecla(0x31), None);
    }

    #[test]
    fn la_barra_de_modos_va_abajo_en_el_centro_y_reparte_el_clic() {
        let b = BarraModos::colocar(area(), 100);
        assert!(b.panel.abajo() <= 1040 - 24);
        let centro = b.panel.x + b.panel.ancho as i32 / 2;
        assert!((centro - 960).abs() <= 1);
        for (m, r) in &b.modos {
            let p = Punto {
                x: r.x + 10,
                y: r.y + 10,
            };
            assert_eq!(b.en(p), Some(EnModos::Modo(*m)));
            assert!(r.ancho >= 40 && r.alto >= 40, "objetivos de 40 px o mas");
            assert!(b.panel.interseccion(*r) == Some(*r), "dentro del panel");
        }
        for w in b.modos.windows(2) {
            assert!(w[0].1.interseccion(w[1].1).is_none(), "no se pisan");
        }
        // Caso negativo: fuera del panel no es de la barra.
        assert_eq!(b.en(Punto { x: 5, y: 5 }), None);
    }

    /// **Lo que quito el dueno de la barra de abajo** (7-dic-2026): la
    /// pantalla completa y el texto (OCR) no salen; Zona, Ventana, Con
    /// scroll, Grabar GIF y En vivo si, en ese orden. Y una sola fila: sin
    /// medidas, proporciones ni «Repetir».
    #[test]
    fn la_barra_de_modos_lleva_solo_los_cinco_que_quedan_y_una_fila() {
        let b = BarraModos::colocar(area(), 100);
        let modos: Vec<Modo> = b.modos.iter().map(|(m, _)| *m).collect();
        assert_eq!(
            modos,
            [
                Modo::Zona,
                Modo::Ventana,
                Modo::Scroll,
                Modo::Gif,
                Modo::PinEnVivo
            ]
        );
        assert!(!modos.contains(&Modo::Pantalla) && !modos.contains(&Modo::Texto));
        let fila = b.modos[0].1;
        assert!(b.modos.iter().all(|(_, r)| r.y == fila.y), "una sola fila");
        assert!(b.panel.alto < fila.alto * 2, "sin la segunda fila");
        // La raya entre «Con scroll» y «Grabar GIF».
        assert!(b.separador_x > b.modos[2].1.derecha() && b.separador_x < b.modos[3].1.x);
        // Caso negativo: sus letras siguen siendo atajos (otros caminos).
        assert_eq!(Modo::de_tecla(u32::from(b'P')), Some(Modo::Pantalla));
        assert_eq!(Modo::de_tecla(u32::from(b'T')), Some(Modo::Texto));
    }

    #[test]
    fn la_barra_crece_con_la_escala() {
        let a = BarraModos::colocar(area(), 100);
        let b = BarraModos::colocar(area(), 150);
        assert!(b.panel.ancho > a.panel.ancho && b.panel.alto > a.panel.alto);
        assert_eq!(b.modos[0].1.ancho, 150);
    }

    /// La barra de acciones (7-dic-2026): Copiar y Guardar solo con icono,
    /// Pinear con su nombre, y la X aparte; sin «Al chat», «PixAgent» ni
    /// «Texto», que se quedan en sus atajos.
    #[test]
    fn la_barra_de_acciones_lleva_copiar_pinear_guardar_y_la_x() {
        let sel = Rect {
            x: 400,
            y: 300,
            ancho: 500,
            alto: 300,
        };
        let (_, b) = colocar_despues(&Accion::DE_LA_BARRA, (600, 44), sel, area(), 100);
        let orden: Vec<Accion> = b.botones.iter().map(|(a, _)| *a).collect();
        assert_eq!(
            orden,
            [
                Accion::Copiar,
                Accion::Pinear,
                Accion::Guardar,
                Accion::Descartar
            ]
        );
        for a in [Accion::AlChat, Accion::PixAgent, Accion::Texto] {
            assert!(b.boton(a).is_none(), "{a:?} ya no tiene boton");
        }
        // Las de solo icono miden lo que un boton de la barra universal.
        assert_eq!(b.boton(Accion::Copiar).unwrap().ancho, 36);
        assert_eq!(b.boton(Accion::Guardar).unwrap().ancho, 36);
        assert!(b.boton(Accion::Pinear).unwrap().ancho > 36);
        assert_eq!(b.panel.alto, 44, "la altura de la barra universal");
        // Los botones no se pisan, caben en la barra y la raya va antes de
        // la X.
        for w in b.botones.windows(2) {
            assert!(w[0].1.derecha() <= w[1].1.x);
        }
        let x = b.boton(Accion::Descartar).unwrap();
        assert!(b.separador_x < x.x && b.separador_x > b.boton(Accion::Guardar).unwrap().derecha());
        assert!(x.derecha() <= b.panel.derecha());
    }

    #[test]
    fn las_acciones_de_despues_y_sus_atajos() {
        assert_eq!(Accion::de_tecla(0x0D, false, false), Some(Accion::Copiar));
        assert_eq!(
            Accion::de_tecla(u32::from(b'C'), true, false),
            Some(Accion::Copiar)
        );
        assert_eq!(
            Accion::de_tecla(u32::from(b'P'), true, false),
            Some(Accion::Pinear)
        );
        // Sin boton, pero con su atajo de siempre.
        assert_eq!(
            Accion::de_tecla(u32::from(b'M'), true, false),
            Some(Accion::AlChat)
        );
        assert_eq!(
            Accion::de_tecla(u32::from(b'G'), true, false),
            Some(Accion::PixAgent)
        );
        assert_eq!(
            Accion::de_tecla(u32::from(b'T'), true, false),
            Some(Accion::Texto)
        );
        assert_eq!(
            Accion::de_tecla(u32::from(b'S'), true, false),
            Some(Accion::Guardar)
        );
        assert_eq!(
            Accion::de_tecla(0x1B, false, false),
            Some(Accion::Descartar)
        );
        // Casos negativos: sin Ctrl la letra no es una accion (es un modo o
        // una herramienta), y Ctrl+Mayus+S es «guardar como», que va aparte.
        assert_eq!(Accion::de_tecla(u32::from(b'P'), false, false), None);
        assert_eq!(Accion::de_tecla(u32::from(b'S'), true, true), None);
        assert_eq!(Accion::de_tecla(u32::from(b'Z'), true, false), None);
        // Copiar es la primera, como pide la maqueta.
        assert_eq!(Accion::DE_LA_BARRA[0], Accion::Copiar);
        assert_eq!(Accion::TODAS.len(), 7, "un rotulo para cada una");
    }

    #[test]
    fn despues_la_barra_universal_va_encima_y_acciones_debajo() {
        let sel = Rect {
            x: 240,
            y: 300,
            ancho: 680,
            alto: 340,
        };
        let barra = (700, 44);
        let (esquina, b) = colocar_despues(&Accion::DE_LA_BARRA, barra, sel, area(), 100);
        assert!(esquina.y + barra.1 as i32 <= sel.y);
        assert_eq!(esquina.x, 240);
        assert!(b.panel.y >= sel.abajo());
        assert_eq!(b.panel.x, 240);
        for (acc, r) in &b.botones {
            assert_eq!(
                b.en(Punto {
                    x: r.x + 4,
                    y: r.y + 4
                }),
                Some(Some(*acc))
            );
        }
    }

    #[test]
    fn despues_con_la_zona_a_pantalla_completa_las_barras_entran_en_ella() {
        // Caso negativo de la anterior: no hay sitio fuera.
        let sel = Rect {
            x: 0,
            y: 0,
            ancho: 1920,
            alto: 1040,
        };
        let barra = (700, 44);
        let (esquina, b) = colocar_despues(&Accion::DE_LA_BARRA, barra, sel, area(), 100);
        let a = Rect {
            x: esquina.x,
            y: esquina.y,
            ancho: barra.0,
            alto: barra.1,
        };
        assert!(a.y >= 0 && a.abajo() <= 1040);
        assert!(b.panel.y >= 0 && b.panel.abajo() <= 1040);
        assert!(a.interseccion(b.panel).is_none());
    }

    #[test]
    fn despues_sin_sitio_arriba_la_barra_universal_baja_tras_las_acciones() {
        let sel = Rect {
            x: 100,
            y: 10,
            ancho: 600,
            alto: 300,
        };
        let (esquina, b) = colocar_despues(&Accion::DE_LA_BARRA, (700, 44), sel, area(), 100);
        assert!(b.panel.y >= sel.abajo());
        assert!(esquina.y >= b.panel.abajo());
        // Y a la derecha del todo no se sale del monitor.
        let a_la_derecha = Rect { x: 1700, ..sel };
        let (esquina, _) =
            colocar_despues(&Accion::DE_LA_BARRA, (700, 44), a_la_derecha, area(), 100);
        assert!(esquina.x + 700 <= 1920);
    }

    #[test]
    fn el_selector_cuelga_del_boton_y_reparte_filas() {
        let boton = Rect {
            x: 568,
            y: 498,
            ancho: 156,
            alto: 40,
        };
        let s = Selector::colocar(boton, area(), 4, 100);
        assert!(s.panel.y > boton.abajo());
        assert_eq!(s.filas.len(), 4);
        for (i, f) in s.filas.iter().enumerate() {
            assert!(f.alto >= 44);
            assert_eq!(
                s.en(Punto {
                    x: f.x + 2,
                    y: f.y + 2
                }),
                Some(EnSelector::Fila(i))
            );
        }
        assert_eq!(
            s.en(Punto {
                x: s.enviar.x + 2,
                y: s.enviar.y + 2
            }),
            Some(EnSelector::Enviar)
        );
        // Muy abajo, se abre hacia arriba.
        let bajo = Rect { y: 1000, ..boton };
        let s2 = Selector::colocar(bajo, area(), 4, 100);
        assert!(s2.panel.abajo() <= bajo.y);
        // Caso negativo: mas proyectos que filas no estira el panel.
        let s3 = Selector::colocar(boton, area(), 40, 100);
        assert_eq!(s3.filas.len(), FILAS_SELECTOR);
    }

    #[test]
    fn filtrar_proyectos_sin_tildes_ni_mayusculas() {
        let p = vec![
            ("a".to_string(), "Tesis".to_string()),
            ("b".to_string(), "Obra Miraflores".to_string()),
            ("c".to_string(), "Exámenes".to_string()),
        ];
        assert_eq!(filtrar(&p, "").len(), 3);
        assert_eq!(filtrar(&p, "mira")[0].0, "b");
        assert_eq!(filtrar(&p, "EXAMEN")[0].0, "c");
        // Caso negativo.
        assert!(filtrar(&p, "zzz").is_empty());
    }

    #[test]
    fn la_lupa_cambia_de_lado_en_los_bordes_y_centra_el_pixel() {
        let m = Rect {
            x: 0,
            y: 0,
            ancho: 1920,
            alto: 1080,
        };
        let l = PanelLupa::colocar(Punto { x: 100, y: 100 }, m, 100);
        assert!(l.panel.x > 100 && l.panel.y > 100);
        assert_eq!(l.fuente.0 % 2, 1);
        assert_eq!(l.fuente.1 % 2, 1);
        let r = l.region(Punto { x: 100, y: 100 }, m);
        assert_eq!(r.x + r.ancho as i32 / 2, 100);
        // Caso negativo: junto al borde de abajo a la derecha no se sale.
        let l2 = PanelLupa::colocar(Punto { x: 1910, y: 1070 }, m, 100);
        assert!(l2.panel.derecha() <= 1920 && l2.panel.abajo() <= 1080);
        assert!(l2.panel.x < 1910);
        let r2 = l2.region(Punto { x: 1919, y: 1079 }, m);
        assert!(r2.derecha() <= 1920 && r2.abajo() <= 1080);
    }

    #[test]
    fn la_etiqueta_de_la_ventana_va_encima_o_dentro() {
        let m = Rect {
            x: 0,
            y: 0,
            ancho: 1920,
            alto: 1080,
        };
        let r = Rect {
            x: 470,
            y: 200,
            ancho: 620,
            alto: 400,
        };
        let et = etiqueta_de_ventana(r, 400, m, 100);
        assert!(et.abajo() <= r.y);
        // Caso negativo: una ventana maximizada no deja sitio encima.
        let max = Rect {
            x: 0,
            y: 0,
            ancho: 1920,
            alto: 1040,
        };
        let et2 = etiqueta_de_ventana(max, 400, m, 100);
        assert!(et2.y >= 0);
    }
}
