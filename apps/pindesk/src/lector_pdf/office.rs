//! **Un Word o un PowerPoint en el lector de PDF**, con sus paginas tal como
//! las imprime Office (`pindesk-office`) en vez de las de un PDF.
//!
//! El lector de PDF ya tiene todo lo que pide un documento de paginas: las
//! hojas una debajo de otra, el aumento con la rueda, el pin y su barra, la
//! tinta del lienzo (`lector_tinta::Tinta`) en cada hoja, los marcadores,
//! buscar, escuchar y el negativo. Aqui solo cambia **de donde salen las
//! hojas**: en un PDF las rasteriza un hilo y llegan como imagenes; en un
//! Office se maquetan en este mismo hilo (el medidor y el pintor de
//! DirectWrite no cruzan de hilo) **unas pocas cada vuelta del bucle**, y se
//! pintan **en vectores** con `PintorOffice` a la transformada de la hoja:
//! nitidas a cualquier aumento y sin esperar a ningun rasterizado.
//!
//! - **Abrir es casi inmediato**: solo se lee el ZIP y los estilos; la
//!   primera hoja se maqueta en la primera vuelta y se ensena enseguida. Las
//!   demas van llegando mientras se lee; las que faltan ocupan el sitio de la
//!   ultima conocida (Word guarda cuantas son en `docProps/app.xml`), asi que
//!   la barra de avance apenas salta.
//! - **El texto** de cada hoja sale de sus trozos ya colocados
//!   ([`texto_de_pagina`]), letra a letra con los mismos avances con que se
//!   pinta: sirve para buscar, para escuchar y para **elegir con el raton y
//!   copiar** (Ctrl+C). Un clic en un hipervinculo lo abre.
//! - **PowerPoint**: cada diapositiva es una hoja; AvPag/RePag y las flechas
//!   pasan de una en una, y «Presentar» (F5) la pone a pantalla completa con
//!   la presentacion de siempre (`diapositivas`), ya sin PowerPoint.
//! - **Imprimir** (Ctrl+P): el dialogo de Windows con vista previa, cada
//!   hoja con lo anotado encima, en vectores.
//! - **Desplazar sin repintar los vectores** (9-nov-2026): cada hoja que se
//!   ve se pinta una vez a un mapa de bits al aumento de ahora y en cada
//!   fotograma solo se copia (`pindesk_ui::mapas_de_hojas`); acercando, el
//!   de antes se estira, y al quedarse quieto el aumento se pinta otra vez
//!   en vectores. Lo de encima (lo elegido, lo encontrado, la tinta) no va
//!   en el mapa: se sigue pintando encima en cada fotograma.

use std::ops::Range;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use pindesk_office::pagina::Texto;
use pindesk_office::{Documento, Medidor, Pagina, Recursos, Tipo};
use pindesk_pdf::texto::PaginaDeTexto;
use pindesk_render::pagina_office::PintorOffice;
use pindesk_shell::overlay::FormaCursorWin;
use pindesk_ui::mapas_de_hojas::{
    ClaveMapa, ComoPintar, MapasDeHojas, como_pintar, medidas_del_mapa,
};

use super::*;

/// Lo que se maqueta como mucho en cada vuelta del bucle: menos de un
/// fotograma, para que leer y desplazar no noten nada mientras se hace.
const PRESUPUESTO: Duration = Duration::from_millis(8);
/// Con el texto pedido (buscar, escuchar) se va mas deprisa: es lo que se
/// esta esperando.
const PRESUPUESTO_CON_PRISA: Duration = Duration::from_millis(40);
/// **El presupuesto de los mapas de las hojas** (`mapas_de_hojas`), como el
/// de las hojas de un PDF (`PRESUPUESTO_MAPAS`): lo que se ve entra siempre;
/// las que se dejaron de ver se quedan mientras quepan, para volver a ellas
/// sin pintarlas otra vez. Dividido en los equipos justos.
const PRESUPUESTO_MAPAS_OFFICE: usize = 96 << 20;
/// El tope de pixeles del mapa de una hoja (el de una hoja de PDF): mas
/// cerca, la hoja se pinta en vectores como antes. Dividido igual: en un
/// equipo de 4 GB una hoja de 64 MB de mapa no compensa.
const PIXELES_POR_MAPA: usize = 16_000_000;
/// Cuantas hojas se pintan a su mapa en un fotograma, como mucho: las demas
/// van ese fotograma en vectores y su mapa llega en el siguiente.
const MAPAS_POR_FOTOGRAMA: usize = 2;

/// Un A4 en puntos: el tamano de una hoja que aun no se conoce si no se
/// conoce ninguna.
const A4: (f32, f32) = (595.0, 842.0);

/// Lo que llega de fuera al abrir: el documento ya leido y desde cuando se
/// esta abriendo (para los tiempos del registro).
pub(crate) struct DeOffice {
    pub(crate) documento: Documento,
    pub(crate) idioma: pindesk_store::Idioma,
    pub(crate) empezo: Instant,
}

/// Lo elegido con el raton: desde donde se pulso (`ancla`) hasta donde va
/// (`punta`), cada uno como (hoja, letra) en el texto de su hoja.
/// Lo elegido: del ancla a la punta, `(hoja, letra)` (lo puro, en
/// `pindesk_docs::seleccion_texto`).
pub(crate) use pindesk_docs::seleccion_texto::Seleccion;

/// Un clic o un arrastre que empezo sobre texto.
#[derive(Debug, Clone)]
pub(super) struct Pulsado {
    desde: (f32, f32),
    movido: bool,
    enlace: Option<Arc<str>>,
}

pub(crate) struct HojasOffice {
    documento: Documento,
    pintor: PintorOffice,
    recursos: Arc<Recursos>,
    paginas: Vec<Arc<Pagina>>,
    /// El texto de cada hoja, cuando se pidio una vez.
    textos: Vec<Option<PaginaDeTexto>>,
    pub(super) tipo: Tipo,
    pub(super) idioma: pindesk_store::Idioma,
    acabado: bool,
    empezo: Instant,
    primera_pintada: bool,
    /// Quien espera el texto de todas las hojas (buscar, escuchar).
    texto_pedido: Option<mpsc::Sender<TextoPdf>>,
    pub(super) seleccion: Option<Seleccion>,
    pub(super) pulsado: Option<Pulsado>,
    pub(super) cursor: Option<FormaCursorWin>,
    /// Pedidos que necesitan la ventana y los atiende el bucle.
    pub(super) pedir_imprimir: bool,
    /// **Cada hoja pintada a un mapa de bits**, para copiarla en vez de
    /// pintar sus vectores en cada fotograma.
    mapas: MapasDeHojas<ID2D1Bitmap1>,
    /// Como se ve este fotograma (lo fija [`HojasOffice::preparar_mapas`]):
    /// `None`, todo en vectores.
    vista_mapas: Option<VistaMapas>,
    /// El lado mas grande que admite un bitmap en esta GPU.
    lado_maximo: u32,
}

/// Lo que decide los mapas de un fotograma: los pixeles por unidad, el modo
/// oscuro y si el aumento esta quieto.
#[derive(Debug, Clone, Copy)]
pub(super) struct VistaMapas {
    pub(super) s: f32,
    pub(super) oscuro: bool,
    pub(super) zoom_quieto: bool,
}

impl Drop for HojasOffice {
    fn drop(&mut self) {
        // Las imagenes subidas a la GPU no esperan al siguiente documento.
        self.pintor.olvidar_imagenes();
    }
}

impl HojasOffice {
    /// El pintor sale del motor de esta ventana (uno por dispositivo: si el
    /// dispositivo se pierde, la ventana se rehace y con ella esto).
    pub(super) fn nuevo(de: DeOffice, motor: &pindesk_render::MotorRender) -> Option<HojasOffice> {
        let pintor = PintorOffice::nuevo(motor)?;
        let recursos = de.documento.recursos();
        Some(HojasOffice {
            tipo: de.documento.tipo(),
            documento: de.documento,
            pintor,
            recursos,
            paginas: Vec::new(),
            textos: Vec::new(),
            idioma: de.idioma,
            acabado: false,
            empezo: de.empezo,
            primera_pintada: false,
            texto_pedido: None,
            seleccion: None,
            pulsado: None,
            cursor: None,
            pedir_imprimir: false,
            mapas: MapasDeHojas::nueva(pindesk_render::memoria::presupuesto(
                PRESUPUESTO_MAPAS_OFFICE,
            )),
            vista_mapas: None,
            lado_maximo: motor.lado_maximo_bitmap(),
        })
    }

    /// Si aun quedan hojas por maquetar.
    pub(super) fn maquetando(&self) -> bool {
        !self.acabado
    }

    /// Maqueta hojas en orden hasta gastar `presupuesto`. `true` si llego
    /// alguna.
    fn maquetar(&mut self, presupuesto: Duration) -> bool {
        let t = Instant::now();
        let antes = self.paginas.len();
        while !self.acabado && (self.paginas.len() == antes || t.elapsed() < presupuesto) {
            match self
                .documento
                .pagina(self.paginas.len(), &self.pintor.letras)
            {
                Some(p) => {
                    self.paginas.push(p);
                    if self.tipo == Tipo::PowerPoint && self.paginas.len() >= self.documento.total()
                    {
                        self.acabado = true;
                    }
                }
                None => self.acabado = true,
            }
            if self.acabado {
                tracing::info!(
                    hojas = self.paginas.len(),
                    ms = self.empezo.elapsed().as_millis() as u64,
                    "office: maquetado entero"
                );
            }
        }
        self.paginas.len() > antes
    }

    /// Maqueta lo que falte de una vez (imprimir lo necesita entero).
    fn maquetar_todo(&mut self) {
        while self.maquetar(Duration::from_secs(3600)) {}
    }

    /// Lo que mide cada hoja, con las que aun faltan estimadas.
    fn medidas(&self) -> Vec<(f32, f32)> {
        let listas: Vec<(f32, f32)> = self.paginas.iter().map(|p| (p.ancho, p.alto)).collect();
        medidas_estimadas(&listas, self.documento.total(), self.acabado)
    }

    pub(super) fn pagina(&self, i: usize) -> Option<&Arc<Pagina>> {
        self.paginas.get(i)
    }

    /// El modo oscuro para las hojas que se pinten despues (luna/sol).
    pub(super) fn poner_oscuro(&self, si: bool) {
        self.pintor.poner_oscuro(si);
    }

    /// El numero de hojas para los campos `NUMPAGES`: las que diga el
    /// documento mientras se maqueta, las que hay al acabar.
    fn total(&self) -> usize {
        if self.acabado {
            self.paginas.len()
        } else {
            self.documento.total().max(self.paginas.len())
        }
    }

    /// Con que se pintaria ahora el mapa de la hoja `i` (`None` si no esta
    /// maquetada o si seria demasiado grande).
    fn clave_de(&self, i: usize, v: VistaMapas) -> Option<ClaveMapa> {
        let pagina = self.paginas.get(i)?;
        let alto = vista::ANCHO_HOJA * pagina.alto / pagina.ancho.max(1.0);
        let (ancho, alto) = medidas_del_mapa(
            vista::ANCHO_HOJA,
            alto,
            v.s,
            pindesk_render::memoria::presupuesto(PIXELES_POR_MAPA) as u64,
            self.lado_maximo,
        )?;
        Some(ClaveMapa {
            ancho,
            alto,
            oscuro: v.oscuro,
            total: self.total() as u32,
        })
    }

    /// Como se pinta la hoja `i` en el fotograma de `v`.
    fn como(&self, i: usize, v: VistaMapas) -> ComoPintar {
        como_pintar(self.mapas.clave(i), self.clave_de(i, v), v.zoom_quieto)
    }

    /// **Antes de pintar un fotograma** (fuera de `MotorRender::dibujar`: el
    /// mapa se pinta con el mismo contexto): las hojas `vis` que lo
    /// necesiten, a su mapa, como mucho [`MAPAS_POR_FOTOGRAMA`]. Con `vista`
    /// a `None` (fotografiando los marcos para imprimir) todo va en
    /// vectores. `true` si quedaron hojas sin mapa: toca otro fotograma
    /// enseguida.
    pub(super) fn preparar_mapas(
        &mut self,
        motor: &pindesk_render::MotorRender,
        vis: Range<usize>,
        vista: Option<VistaMapas>,
    ) -> bool {
        self.mapas.nuevo_fotograma();
        self.vista_mapas = vista;
        let Some(v) = vista else {
            return false;
        };
        self.pintor.poner_oscuro(v.oscuro);
        let mut rehacer = Vec::new();
        for i in vis {
            match self.como(i, v) {
                // Lo que se ve no se suelta al guardar las demas.
                ComoPintar::Mapa | ComoPintar::Estirado => {
                    self.mapas.usar(i);
                }
                ComoPintar::Rehacer => rehacer.push(i),
                ComoPintar::Vectores => {}
            }
        }
        let faltan = rehacer.len() > MAPAS_POR_FOTOGRAMA;
        for i in rehacer.into_iter().take(MAPAS_POR_FOTOGRAMA) {
            self.pintar_mapa(motor, i, v);
        }
        faltan
    }

    /// Pinta la hoja `i` en vectores a un mapa nuevo y lo guarda.
    fn pintar_mapa(&mut self, motor: &pindesk_render::MotorRender, i: usize, v: VistaMapas) {
        let (Some(clave), Some(pagina)) = (self.clave_de(i, v), self.paginas.get(i).cloned())
        else {
            return;
        };
        let t = Instant::now();
        let mapa = match motor.mapa_de_dibujo(clave.ancho, clave.alto) {
            Ok(m) => m,
            Err(err) => {
                // Sin mapa (sin memoria de video): en vectores, como antes.
                tracing::info!(?err, hoja = i, "office: sin mapa para la hoja");
                self.mapas.quitar(i);
                return;
            }
        };
        let escala = v.s * vista::ANCHO_HOJA / pagina.ancho.max(1.0);
        let total = self.total() as u32;
        let hecho = motor.dibujar(&mapa, |p| {
            // Sin datos al crearlo: lo que la hoja no cubre (el pixel de
            // mas del redondeo), transparente.
            p.limpiar_transparente();
            self.pintor
                .pintar(p, &pagina, &self.recursos, escala, (0.0, 0.0), total);
        });
        match hecho {
            Ok(()) => {
                self.mapas.guardar(i, clave, v.s, mapa);
                self.al_pintar(i);
                if t.elapsed().as_millis() > 50 {
                    tracing::info!(
                        ms = t.elapsed().as_millis() as u64,
                        hoja = i,
                        ancho = clave.ancho,
                        "office: mapa de hoja lento"
                    );
                }
            }
            Err(err) => {
                // Si se perdio el dispositivo, la ventana se rehace entera;
                // si no, la hoja sigue en vectores.
                tracing::warn!(
                    ?err,
                    hoja = i,
                    "office: no se pudo pintar el mapa de la hoja"
                );
                self.mapas.quitar(i);
            }
        }
    }

    /// El registro de la primera hoja pintada.
    fn al_pintar(&mut self, i: usize) {
        if i == 0 && !self.primera_pintada {
            self.primera_pintada = true;
            tracing::info!(
                ms = self.empezo.elapsed().as_millis() as u64,
                "office: primera hoja pintada"
            );
        }
    }

    /// Pinta la hoja `i` en la transformada de la hoja (cero en su esquina,
    /// `vista::ANCHO_HOJA` de ancho): su mapa si lo tiene (estirado si se
    /// esta cambiando el aumento) y si no, en vectores. `false` si aun no
    /// esta maquetada.
    pub(super) fn pintar_hoja(&mut self, p: &Pintor, i: usize) -> bool {
        let Some(pagina) = self.paginas.get(i) else {
            return false;
        };
        let alto = vista::ANCHO_HOJA * pagina.alto / pagina.ancho.max(1.0);
        if let Some(v) = self.vista_mapas {
            let como = self.como(i, v);
            if matches!(como, ComoPintar::Mapa | ComoPintar::Estirado)
                && let Some((_, sm, mapa)) = self.mapas.usar(i)
            {
                let fuente = RectF {
                    x: 0.0,
                    y: 0.0,
                    ancho: vista::ANCHO_HOJA * sm,
                    alto: alto * sm,
                };
                let destino = RectF {
                    x: 0.0,
                    y: 0.0,
                    ancho: vista::ANCHO_HOJA,
                    alto,
                };
                // A su aumento es una copia pixel a pixel (sin suavizar, que
                // la emborronaria medio pixel); estirado, suavizado.
                p.bitmap(mapa, destino, Some(fuente), como == ComoPintar::Mapa);
                return true;
            }
        }
        let escala = vista::ANCHO_HOJA / pagina.ancho.max(1.0);
        let total = self.total() as u32;
        let pagina = Arc::clone(pagina);
        self.pintor
            .pintar(p, &pagina, &self.recursos, escala, (0.0, 0.0), total);
        self.al_pintar(i);
        true
    }

    /// El texto de la hoja `i` (se saca la primera vez que se pide).
    pub(super) fn texto(&mut self, i: usize) -> Option<&PaginaDeTexto> {
        let pagina = self.paginas.get(i)?;
        if self.textos.len() <= i {
            self.textos.resize(i + 1, None);
        }
        if self.textos[i].is_none() {
            self.textos[i] = Some(texto_de_pagina(pagina, &self.pintor.letras));
        }
        self.textos[i].as_ref()
    }

    fn todo_el_texto(&mut self) -> Vec<PaginaDeTexto> {
        (0..self.paginas.len())
            .map(|i| self.texto(i).cloned().unwrap_or_default())
            .collect()
    }

    /// El hipervinculo bajo un punto de la hoja `i` (en unidades del lector).
    fn enlace_en(&self, i: usize, x: f32, y: f32) -> Option<Arc<str>> {
        let p = self.paginas.get(i)?;
        let k = p.ancho / vista::ANCHO_HOJA;
        p.texto_en(x * k, y * k).and_then(|t| t.enlace.clone())
    }

    /// Lo elegido, como texto.
    pub(super) fn texto_elegido(&mut self) -> String {
        let Some(sel) = self.seleccion else {
            return String::new();
        };
        let (a, b) = sel.ordenada();
        let mut salida = String::new();
        for i in a.0..=b.0 {
            let Some(t) = self.texto(i) else { break };
            let largo = t.texto.chars().count();
            if let Some(r) = sel.rango_en(i, largo) {
                if !salida.is_empty() && !salida.ends_with('\n') {
                    salida.push('\n');
                }
                salida.extend(t.texto.chars().skip(r.start).take(r.end - r.start));
            }
        }
        salida
    }
}

/// **Las medidas de todas las hojas**, las que faltan estimadas: tantas como
/// diga el documento (o una mas que las ya listas, mientras se maqueta),
/// del tamano de la ultima conocida. Maquetado entero, exactamente las que
/// hay.
pub(super) fn medidas_estimadas(
    listas: &[(f32, f32)],
    total: usize,
    acabado: bool,
) -> Vec<(f32, f32)> {
    if acabado {
        return listas.to_vec();
    }
    let n = total.max(listas.len() + 1);
    let relleno = listas.last().copied().unwrap_or(A4);
    let mut v = listas.to_vec();
    v.resize(n, relleno);
    v
}

/// **El texto de una hoja maquetada**, letra a letra y con la caja de cada
/// una en fracciones de la hoja (como `pindesk_pdf::texto`, para que buscar,
/// escuchar y elegir sirvan igual). Los avances son los del medidor con el
/// interletrado y el justificado sumados, como los pinta `PintorOffice`.
/// Entre trozos de un mismo renglon se pone un espacio si estan separados;
/// al cambiar de renglon, un salto si hay hueco de parrafo, y si no un
/// espacio (un parrafo que sigue en el renglon de abajo).
pub(crate) fn texto_de_pagina(pagina: &Pagina, medidor: &dyn Medidor) -> PaginaDeTexto {
    let (w, h) = (pagina.ancho.max(1.0), pagina.alto.max(1.0));
    let mut texto = String::new();
    let mut cajas: Vec<Option<[f32; 4]>> = Vec::new();
    // La linea base, el tamano y donde acabo el trozo anterior.
    let mut antes: Option<(f32, f32, f32)> = None;
    let mut avances = Vec::new();
    for (t, r) in pagina.textos() {
        if t.texto.is_empty() {
            continue;
        }
        if let Some((y0, tam0, fin)) = antes {
            let tam = tam0.max(t.letra.tam);
            let blanco =
                texto.ends_with(char::is_whitespace) || t.texto.starts_with(char::is_whitespace);
            if (t.y - y0).abs() > tam * 0.5 {
                let salto = if (t.y - y0).abs() > tam * 1.9 || t.y < y0 {
                    '\n'
                } else {
                    ' '
                };
                if !blanco || salto == '\n' {
                    texto.push(salto);
                    cajas.push(None);
                }
            } else if t.x - fin > tam * 0.2 && !blanco {
                texto.push(' ');
                cajas.push(None);
            }
        }
        avances.clear();
        avances_de(t, medidor, &mut avances);
        let mut x = r.x;
        for (c, a) in t.texto.chars().zip(avances.iter()) {
            texto.push(c);
            cajas.push(Some([x / w, r.y / h, (x + a) / w, (r.y + r.alto) / h]));
            x += a;
        }
        antes = Some((t.y, t.letra.tam, r.x + t.ancho));
    }
    PaginaDeTexto { texto, cajas }
}

/// Lo que avanza cada letra de un trozo, con el interletrado y el
/// justificado. Si el medidor no da una por letra, el ancho del trozo
/// repartido a partes iguales.
fn avances_de(t: &Texto, medidor: &dyn Medidor, salida: &mut Vec<f32>) {
    let n = t.texto.chars().count();
    medidor.avances(&t.texto, &t.letra, salida);
    if salida.len() != n {
        salida.clear();
        salida.extend(std::iter::repeat_n(t.ancho / n.max(1) as f32, n));
        return;
    }
    for (a, c) in salida.iter_mut().zip(t.texto.chars()) {
        *a += t.espaciado;
        if c == ' ' {
            *a += t.extra_espacio;
        }
    }
}

/// **Donde cae el cursor de elegir** en una hoja, para un punto en
/// fracciones de ella: entre que dos letras (0 = antes de la primera). Se
/// busca el renglon mas cercano en vertical y en el la letra mas cercana en
/// horizontal; pasada su mitad, el cursor va detras. `None` si la hoja no
/// tiene texto.
pub(crate) fn letra_cercana(t: &PaginaDeTexto, x: f32, y: f32) -> Option<usize> {
    pindesk_docs::seleccion_texto::letra_cercana(&t.cajas, x, y)
}

/// La letra que hay justo debajo de un punto (en fracciones de la hoja).
pub(crate) fn letra_debajo(t: &PaginaDeTexto, x: f32, y: f32) -> bool {
    pindesk_docs::seleccion_texto::letra_debajo(&t.cajas, x, y).is_some()
}

// ---------------------------------------------------------------------------
// En el bucle del lector

/// Una vuelta: maqueta un poco, coloca las hojas que llegaron sin mover lo
/// que se esta leyendo y entrega el texto si alguien lo esperaba. `true` si
/// hay que repintar.
pub(super) fn vuelta(e: &mut Estado, ruta: &Path, m: Marco) -> bool {
    let Some(o) = e.office.as_mut() else {
        return false;
    };
    let primera = o.paginas.is_empty();
    let prisa = if o.texto_pedido.is_some() {
        PRESUPUESTO_CON_PRISA
    } else {
        PRESUPUESTO
    };
    let antes = o.paginas.len();
    let llegaron = !o.acabado && o.maquetar(prisa);
    let nuevas = antes..o.paginas.len();
    let mut cambio = false;
    if llegaron || primera {
        let medidas = o.medidas();
        if medidas != e.medidas {
            let sitio = (!e.hojas.arriba.is_empty() && !primera).then(|| e.hojas.sitio(e.y));
            e.medidas = medidas;
            e.hojas = vista::Hojas::colocar(&e.medidas);
            // La primera vez, a donde se dejo; despues, donde se esta.
            e.y = e.hojas.y_de(sitio.unwrap_or(e.ajustes.pagina));
            cambio = true;
        }
        if primera {
            tracing::info!(
                ms = o.empezo.elapsed().as_millis() as u64,
                estimadas = e.medidas.len(),
                "office: primera hoja maquetada"
            );
        }
    }
    let Some(o) = e.office.as_mut() else {
        return cambio;
    };
    if o.acabado && llegaron {
        al_saber_las_hojas(e, ruta);
    }
    let Some(o) = e.office.as_mut() else {
        return cambio;
    };
    if o.acabado
        && let Some(tx) = o.texto_pedido.take()
    {
        let _ = tx.send(Ok(o.todo_el_texto()));
        cambio = true;
    }
    // Solo se repinta si cambio donde va cada hoja o llego una que se ve:
    // maquetar el resto mientras se lee no cuesta fotogramas.
    let vis = visibles(e, m);
    cambio || (llegaron && nuevas.start < vis.end && vis.start < nuevas.end)
}

/// **Antes de pintar un fotograma**: las hojas de Office que se ven, a su
/// mapa de bits (`HojasOffice::preparar_mapas`). Fotografiando los marcos
/// para imprimirlos, en vectores, como lo impreso. `true` si quedaron hojas
/// sin mapa: toca otro fotograma enseguida.
pub(super) fn preparar_mapas(
    e: &mut Estado,
    motor: &pindesk_render::MotorRender,
    m: Marco,
) -> bool {
    if e.office.is_none() || e.hojas.cuantas() == 0 {
        return false;
    }
    let vis = visibles(e, m);
    let vista = (!e.fotografiando).then(|| VistaMapas {
        s: px(e, m),
        oscuro: e.oscuro,
        zoom_quieto: e.zoom_cambiado == 0,
    });
    let Some(o) = e.office.as_mut() else {
        return false;
    };
    o.preparar_mapas(motor, vis, vista)
}

/// Buscar o escuchar piden el texto de todas las hojas: llega cuando se
/// acaben de maquetar (ver [`vuelta`]), por el mismo camino que el del PDF.
pub(super) fn pedir_el_texto(e: &mut Estado) {
    if e.hallar.texto.is_some() || e.hallar.leyendo.is_some() {
        return;
    }
    let Some(o) = e.office.as_mut() else { return };
    let (tx, rx) = mpsc::channel();
    o.texto_pedido = Some(tx);
    e.hallar.leyendo = Some(rx);
}

/// La hoja bajo el raton, su texto y el punto en fracciones de ella.
fn bajo_el_raton(e: &mut Estado, m: Marco) -> Option<(usize, f32, f32)> {
    let (i, punto) = en_la_hoja(e, m)?;
    let alto = *e.hojas.altos.get(i)?;
    e.office.as_ref()?.pagina(i)?;
    Some((i, punto.x / vista::ANCHO_HOJA, punto.y / alto))
}

/// Al pulsar leyendo (sin anotar): sobre texto empieza a elegir, con el
/// gesto de [`super::vivo`] (doble clic, Mayus, asas…), y si es un
/// hipervinculo se apunta para abrirlo al soltar sin moverse. `false` si no
/// hay texto debajo: entonces el lector arrastra la hoja, como siempre.
pub(super) fn pulsar(e: &mut Estado, m: Marco) -> bool {
    if e.office.is_none() {
        return false;
    }
    let mut sobre_letra = false;
    let mut enlace = None;
    if let Some((i, fx, fy)) = bajo_el_raton(e, m)
        && let Some((_, punto)) = en_la_hoja(e, m)
        && let Some(o) = e.office.as_mut()
        && let Some(t) = o.texto(i)
    {
        sobre_letra = letra_debajo(t, fx, fy);
        if sobre_letra {
            enlace = o.enlace_en(i, punto.x, punto.y);
        }
    }
    if !super::vivo::pulsar(e, m, sobre_letra) {
        if let Some(o) = e.office.as_mut() {
            o.seleccion = None;
        }
        return false;
    }
    if let Some(o) = e.office.as_mut() {
        o.pulsado = Some(Pulsado {
            desde: e.raton,
            movido: false,
            enlace,
        });
    }
    true
}

/// Arrastrando sobre texto: la punta de lo elegido va al raton, en vivo (a
/// la hoja que haya debajo, aunque sea otra o se salga de ella).
pub(super) fn mover(e: &mut Estado, m: Marco) {
    let raton = e.raton;
    let Some(p) = e.office.as_mut().and_then(|o| o.pulsado.as_mut()) else {
        return;
    };
    if !p.movido
        && (raton.0 - p.desde.0).abs().max((raton.1 - p.desde.1).abs()) > lector::UMBRAL_DE_ARRASTRE
    {
        p.movido = true;
    }
    if p.movido {
        super::vivo::mover(e, m);
    }
}

/// Al soltar: un clic sin moverse en un hipervinculo lo abre; sin moverse
/// en texto normal, se quita lo elegido (salvo doble clic, Mayus o un asa).
pub(super) fn soltar(e: &mut Estado) -> bool {
    let fijo = super::vivo::soltar(e);
    let Some(o) = e.office.as_mut() else {
        return false;
    };
    let Some(p) = o.pulsado.take() else {
        return false;
    };
    if fijo {
        if o.seleccion.is_some_and(|s| s.vacia()) {
            o.seleccion = None;
        }
    } else if !p.movido {
        o.seleccion = None;
        if let Some(enlace) = p.enlace {
            abrir_enlace(&enlace);
        }
    } else if o.seleccion.is_some_and(|s| s.vacia()) {
        o.seleccion = None;
    }
    true
}

/// Solo se abre lo que es de la web o del correo: un enlace a un fichero o a
/// un programa dentro de un documento no se ejecuta con un clic.
pub(super) fn enlace_que_se_abre(enlace: &str) -> bool {
    let e = enlace.trim().to_ascii_lowercase();
    e.starts_with("http://") || e.starts_with("https://") || e.starts_with("mailto:")
}

fn abrir_enlace(enlace: &str) {
    if !enlace_que_se_abre(enlace) {
        tracing::info!("office: hipervinculo que no se abre desde el lector (no es web ni correo)");
        return;
    }
    if let Err(err) = pindesk_shell::abrir::abrir(Path::new(enlace.trim())) {
        tracing::warn!(?err, "office: no se pudo abrir el hipervinculo");
    }
}

/// La forma del cursor leyendo: la mano en un hipervinculo, la barra en el
/// texto, la flecha en lo demas. `None` si no cambia.
pub(super) fn cursor(e: &mut Estado, m: Marco) -> Option<FormaCursorWin> {
    if e.anotando {
        e.office.as_mut()?.cursor = None;
        return None;
    }
    let forma = match bajo_el_raton(e, m) {
        Some((i, fx, fy)) => {
            let (_, punto) = en_la_hoja(e, m)?;
            let o = e.office.as_mut()?;
            if o.enlace_en(i, punto.x, punto.y)
                .is_some_and(|l| enlace_que_se_abre(&l))
            {
                FormaCursorWin::Giro
            } else if o.texto(i).is_some_and(|t| letra_debajo(t, fx, fy)) {
                FormaCursorWin::Texto
            } else {
                FormaCursorWin::Flecha
            }
        }
        None => FormaCursorWin::Flecha,
    };
    let o = e.office.as_mut()?;
    if o.cursor == Some(forma) {
        return None;
    }
    o.cursor = Some(forma);
    Some(forma)
}

/// Ctrl+C: lo elegido al portapapeles. `false` si no habia nada elegido.
pub(super) fn copiar(e: &mut Estado, textos: Option<&Catalogo>) -> bool {
    let Some(o) = e.office.as_mut() else {
        return false;
    };
    let texto = o.texto_elegido();
    if texto.is_empty() {
        return false;
    }
    match pindesk_codec::portapapeles::copiar_texto(&texto) {
        Ok(()) => {
            if let Some(t) = textos {
                e.aviso = Some((t.t("lector-copiado"), ahora_ms() + 1500));
            }
        }
        Err(err) => tracing::warn!(?err, "office: no se pudo copiar el texto elegido"),
    }
    true
}

/// Lo elegido en la hoja `i`, ya con la transformada de la hoja puesta (`s`
/// pixeles por unidad): el mismo azul que en un PDF
/// (`elegir::pintar_cajas_elegidas`).
pub(super) fn pintar_seleccion(e: &mut Estado, p: &Pintor, i: usize, s: f32, escala: f32) {
    let Some(alto) = e.hojas.altos.get(i).copied() else {
        return;
    };
    let Some(o) = e.office.as_mut() else { return };
    let Some(sel) = o.seleccion else { return };
    if sel.vacia() {
        return;
    }
    let Some(t) = o.texto(i) else { return };
    let Some(r) = sel.rango_en(i, t.cajas.len()) else {
        return;
    };
    let cajas = t.cajas_de(r.start, r.end - r.start);
    super::elegir::pintar_cajas_elegidas(e, p, &cajas, alto, s, escala);
}

// ---------------------------------------------------------------------------
// PowerPoint: pasar diapositivas y presentar

/// La diapositiva que se esta mirando: la que ocupa el centro de la ventana.
pub(super) fn la_de_ahora(e: &Estado, m: Marco) -> usize {
    if e.hojas.cuantas() == 0 {
        return 0;
    }
    let s = px(e, m);
    e.hojas.en((e.y + m.alto / s / 2.0).max(0.0))
}

/// Lleva la vista a la diapositiva `i`, centrada si cabe entera.
pub(super) fn ir_a(e: &mut Estado, i: usize, m: Marco) {
    let Some((&arriba, &alto)) = e.hojas.arriba.get(i).zip(e.hojas.altos.get(i)) else {
        return;
    };
    let s = px(e, m);
    let visto = m.alto / s;
    e.y = if alto <= visto {
        arriba - (visto - alto) / 2.0
    } else {
        arriba
    };
}

/// Las teclas de pasar diapositivas en un PowerPoint (las de la
/// presentacion: AvPag/RePag, flechas, Espacio, Inicio/Fin). `true` si era
/// una de ellas.
pub(super) fn tecla_de_diapositivas(
    e: &mut Estado,
    vk: u32,
    shift: bool,
    ctrl: bool,
    m: Marco,
) -> bool {
    if ctrl
        || e.office.as_ref().is_none_or(|o| o.tipo != Tipo::PowerPoint)
        || e.hojas.cuantas() == 0
    {
        return false;
    }
    let ahora = la_de_ahora(e, m);
    let ultima = e.hojas.cuantas() - 1;
    let destino = match vk {
        VK_NEXT | VK_RIGHT | VK_DOWN => (ahora + 1).min(ultima),
        VK_ESPACIO if !shift => (ahora + 1).min(ultima),
        VK_PRIOR | VK_LEFT | VK_UP => ahora.saturating_sub(1),
        VK_ESPACIO => ahora.saturating_sub(1),
        VK_HOME => 0,
        VK_END => ultima,
        _ => return false,
    };
    ir_a(e, destino, m);
    true
}

/// «Presentar»: la presentacion a pantalla completa desde la diapositiva que
/// se mira, en su ventana (`diapositivas`), sin PowerPoint.
pub(super) fn presentar(e: &Estado, ubicacion: &Ubicacion, ruta: &Path, m: Marco) {
    let Some(o) = &e.office else { return };
    crate::diapositivas::presentar_nativa(o.idioma, ubicacion.clone(), ruta, la_de_ahora(e, m));
}

/// «Modo lectura»: el Word reflujado en el lector de documentos de siempre.
pub(super) fn modo_lectura(e: &Estado, ubicacion: &Ubicacion, ruta: &Path) {
    let Some(o) = &e.office else { return };
    crate::visor::lanzar(o.idioma, ubicacion.clone(), ruta);
}

// ---------------------------------------------------------------------------
// Imprimir

/// Lo que se imprime: las hojas maquetadas, sus imagenes y lo anotado.
struct OfficeImpreso {
    paginas: Vec<Arc<Pagina>>,
    recursos: Arc<Recursos>,
    capas: Vec<Option<lector_tinta::Capa>>,
    tinta: std::cell::RefCell<Tinta>,
    pintor: Option<PintorOffice>,
}

impl pindesk_render::imprimir_moderno::Documento for OfficeImpreso {
    fn paginar(&mut self, motor: &pindesk_render::MotorRender, _alcance: Option<&str>) -> usize {
        if self.pintor.is_none() {
            self.pintor = PintorOffice::para_imprimir(motor);
        }
        self.paginas.len()
    }

    fn pintar(&self, i: usize, hoja: pindesk_render::imprimir_moderno::Pagina, p: &Pintor) {
        let (Some(pagina), Some(pintor)) = (self.paginas.get(i), &self.pintor) else {
            return;
        };
        let (x, y, k) = encajar_en_el_papel((pagina.ancho, pagina.alto), hoja.papel);
        // Las unidades del lector: la hoja mide `ANCHO_HOJA` de ancho, como
        // la tinta.
        let unidades = k * pagina.ancho / vista::ANCHO_HOJA * hoja.escala;
        p.poner_vista((x * hoja.escala, y * hoja.escala), unidades, (0.0, 0.0));
        let alto = vista::ANCHO_HOJA * pagina.alto / pagina.ancho.max(1.0);
        pintor.pintar(
            p,
            pagina,
            &self.recursos,
            vista::ANCHO_HOJA / pagina.ancho.max(1.0),
            (0.0, 0.0),
            self.paginas.len() as u32,
        );
        if let Some(Some(capa)) = self.capas.get(i) {
            p.con_recorte(
                RectF {
                    x: 0.0,
                    y: 0.0,
                    ancho: vista::ANCHO_HOJA,
                    alto,
                },
                |p| {
                    self.tinta.borrow_mut().pintar_capa(
                        p,
                        i,
                        capa,
                        (0.0, 0.0, vista::ANCHO_HOJA, alto),
                        unidades,
                        lector_tinta::papel(Color::BLANCO),
                        false,
                    );
                },
            );
        }
    }
}

/// Donde va una hoja de `pagina` puntos en un papel de `papel` DIP: a su
/// tamano si cabe (centrada), y si no, reducida hasta caber. Devuelve la
/// esquina en DIP y los DIP por punto.
pub(super) fn encajar_en_el_papel(pagina: (f32, f32), papel: (f32, f32)) -> (f32, f32, f32) {
    let dip = 96.0 / 72.0;
    let (w, h) = (pagina.0.max(1.0) * dip, pagina.1.max(1.0) * dip);
    let cabe = (papel.0 / w).min(papel.1 / h).min(1.0);
    let k = dip * cabe;
    (
        (papel.0 - pagina.0 * k) / 2.0,
        (papel.1 - pagina.1 * k) / 2.0,
        k,
    )
}

/// Ctrl+P: el dialogo de imprimir de Windows con todas las hojas y lo
/// anotado (lo pendiente se guarda antes).
pub(super) fn imprimir(e: &mut Estado, ventana: isize, ruta: &Path, textos: &Catalogo) {
    // Con contrasena no se imprime lo descifrado (Android 0.210).
    if pindesk_conclave::archivos::esta(ruta) {
        e.aviso = Some((textos.t("clave-no-disponible"), ahora_ms() + 4000));
        return;
    }
    let Some((doc, titulo, apaisada)) = impreso(e, ruta) else {
        return;
    };
    let hecho = (|| -> Result<()> {
        let d = pindesk_capture::Dispositivo::nuevo().context("sin dispositivo para imprimir")?;
        let motor =
            pindesk_render::MotorRender::nuevo(d.d3d()).context("sin motor para imprimir")?;
        let pedido = pindesk_render::imprimir_moderno::Pedido {
            titulo,
            apaisada,
            opcion: None,
            ppp_previa: 144.0,
        };
        pindesk_render::imprimir_moderno::mostrar(
            windows::Win32::Foundation::HWND(ventana as *mut _),
            pedido,
            d.d3d().clone(),
            motor,
            Box::new(doc),
        )
        .context("el dialogo de imprimir no se abrio")
    })();
    if let Err(err) = hecho {
        tracing::warn!(?err, "office: no se pudo imprimir");
        e.aviso = Some((textos.t("lector-no-imprime"), ahora_ms() + 4000));
    }
}

/// **Lo que exporta un Word o un PowerPoint con hoja** (el «Exportar»
/// comun): sus hojas como se imprimen, con lo anotado, y el original.
pub(super) fn exportable(e: &mut Estado, ruta: &Path) -> Option<crate::compartir::Cosa> {
    let (doc, titulo, apaisada) = impreso(e, ruta)?;
    let OfficeImpreso {
        paginas,
        recursos,
        capas,
        ..
    } = doc;
    let raiz = e.ubicacion.raiz().to_path_buf();
    let original = ruta.to_path_buf();
    // Pintar las hojas (todas, al doble) es lo que tarda: va en el hilo de
    // la hoja de compartir, que ya se ve con su circulito (22-nov-2026).
    let hacer = move || {
        let mut doc = OfficeImpreso {
            paginas,
            recursos,
            capas,
            tinta: std::cell::RefCell::new(Tinta::nueva()),
            pintor: None,
        };
        let papel = if apaisada {
            (1123.0, 794.0)
        } else {
            (794.0, 1123.0)
        };
        match crate::compartir::exportable::hojas_impresas(&mut doc, papel, 2.0, 400) {
            Ok(hojas) => {
                let mut x = crate::compartir::exportable::Exportable::nuevo(&titulo);
                x.raiz = Some(raiz);
                x.original = Some(original);
                x.hojas = hojas;
                Ok(crate::compartir::Cosa::Visor(x))
            }
            Err(err) => {
                tracing::warn!(
                    ?err,
                    "office: no se pudieron pintar las hojas para exportar"
                );
                Ok(crate::compartir::Cosa::Documento(original))
            }
        }
    };
    Some(crate::compartir::Cosa::Diferida {
        titulo: pindesk_docs::sin_extension(&pindesk_docs::nombre(ruta)),
        hacer: Box::new(hacer),
    })
}

/// Lo que se imprime (y se exporta): las hojas maquetadas y su tinta.
fn impreso(e: &mut Estado, ruta: &Path) -> Option<(OfficeImpreso, String, bool)> {
    guardar_capas(e, ruta);
    let o = e.office.as_mut()?;
    o.maquetar_todo();
    let paginas = o.paginas.clone();
    let recursos = o.recursos.clone();
    let capas = (0..paginas.len())
        .map(|i| {
            let alto = vista::ANCHO_HOJA * paginas[i].alto / paginas[i].ancho.max(1.0);
            let r = e.donde.para_leer(ruta, i);
            r.is_file()
                .then(|| e.donde.leer_capa(ruta, i, e.ajustes.espacios, alto))
                .filter(|c| !c.vacia())
        })
        .collect();
    let titulo = pindesk_docs::sin_extension(&pindesk_docs::nombre(ruta));
    let apaisada = paginas.first().is_some_and(|p| p.ancho > p.alto);
    let doc = OfficeImpreso {
        paginas,
        recursos,
        capas,
        tinta: std::cell::RefCell::new(Tinta::nueva()),
        pintor: None,
    };
    Some((doc, titulo, apaisada))
}

/// **El PDF en vectores de un Word o un PowerPoint, para «Tomar»**
/// (Android `OfficeAPdf.enCache`): sus hojas maquetadas, sin lo anotado,
/// impresas con «Microsoft Print to PDF» a un fichero de la cache. Las hojas
/// del PDF miden lo mismo que las del lector, asi que lo que se toca en
/// fracciones de una cae en la otra.
///
/// Devuelve donde queda y, si aun no esta hecho, el trabajo que lo hace
/// (lento: va en otro hilo). `None` si no es un Office.
pub(super) type HacerPdf = Box<dyn FnOnce() -> bool + Send>;

pub(super) fn pdf_para_tomar(e: &mut Estado, ruta: &Path) -> Option<(PathBuf, Option<HacerPdf>)> {
    use std::hash::{Hash, Hasher};
    e.office.as_ref()?;
    let m = std::fs::metadata(ruta).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    ruta.hash(&mut h);
    m.len().hash(&mut h);
    m.modified().ok().hash(&mut h);
    let destino = std::env::temp_dir()
        .join("pindesk-tomar")
        .join(format!("{:016x}.pdf", h.finish()));
    if destino.is_file() {
        return Some((destino, None));
    }
    let (doc, titulo, _) = impreso(e, ruta)?;
    let OfficeImpreso {
        paginas, recursos, ..
    } = doc;
    let fichero = destino.clone();
    let hacer = move || {
        let capas = paginas.iter().map(|_| None).collect();
        let mut doc = OfficeImpreso {
            paginas,
            recursos,
            capas,
            tinta: std::cell::RefCell::new(Tinta::nueva()),
            pintor: None,
        };
        let hecho = (|| -> Result<()> {
            let d = pindesk_capture::Dispositivo::nuevo().context("sin dispositivo")?;
            let motor = pindesk_render::MotorRender::nuevo(d.d3d()).context("sin motor")?;
            let n = pindesk_render::imprimir_moderno::Documento::paginar(&mut doc, &motor, None);
            // Cada hoja de PDF, a la medida de la suya (puntos a DIP).
            let dip = 96.0 / 72.0;
            let medidas: Vec<(f32, f32)> = doc.paginas[..n]
                .iter()
                .map(|p| (p.ancho.max(1.0) * dip, p.alto.max(1.0) * dip))
                .collect();
            if let Some(dir) = fichero.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let mut temporal = fichero.as_os_str().to_owned();
            temporal.push(".tmp");
            let temporal = PathBuf::from(temporal);
            pindesk_render::imprimir::imprimir(
                &motor,
                &pindesk_render::imprimir::Trabajo {
                    impresora: "Microsoft Print to PDF",
                    nombre: &titulo,
                    devmode: None,
                    paginas: &medidas,
                    fichero: Some(&temporal),
                },
                &mut |i, p| {
                    let papel = medidas.get(i).copied().unwrap_or((1.0, 1.0));
                    pindesk_render::imprimir_moderno::Documento::pintar(
                        &doc,
                        i,
                        pindesk_render::imprimir_moderno::Pagina { papel, escala: 1.0 },
                        p,
                    );
                },
            )
            .context("no se pudo imprimir a PDF")?;
            std::fs::rename(&temporal, &fichero)?;
            Ok(())
        })();
        match hecho {
            Ok(()) => true,
            Err(err) => {
                tracing::warn!(?err, "office: sin PDF para tomar");
                false
            }
        }
    };
    Some((destino, Some(Box::new(hacer))))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_office::MedidorFijo;
    use pindesk_office::pagina::{Color as ColorO, Elemento, Letra};

    fn trozo(x: f32, y: f32, texto: &str, enlace: Option<&str>) -> Elemento {
        Elemento::Texto(Texto {
            x,
            y,
            letra: Letra::nueva("Arial", 10.0),
            color: ColorO::NEGRO,
            texto: texto.into(),
            subrayado: None,
            tachado: false,
            espaciado: 0.0,
            extra_espacio: 0.0,
            ancho: texto.chars().count() as f32 * 5.0,
            campo: None,
            enlace: enlace.map(Arc::from),
        })
    }

    fn hoja(elementos: Vec<Elemento>) -> Pagina {
        Pagina {
            ancho: 200.0,
            alto: 100.0,
            elementos,
            ..Default::default()
        }
    }

    #[test]
    fn las_hojas_que_faltan_ocupan_el_sitio_de_la_ultima_conocida() {
        let listas = [(595.0, 842.0), (842.0, 595.0)];
        let v = medidas_estimadas(&listas, 5, false);
        assert_eq!(v.len(), 5);
        assert_eq!(v[4], (842.0, 595.0));
        // Mas listas que las que dijo Word: siempre una de mas por llegar.
        assert_eq!(medidas_estimadas(&listas, 1, false).len(), 3);
        // Sin ninguna conocida, un A4.
        assert_eq!(medidas_estimadas(&[], 2, false), vec![A4, A4]);
        // Caso negativo: acabado, ni una de mas aunque Word dijera otra cosa.
        assert_eq!(medidas_estimadas(&listas, 9, true), listas.to_vec());
    }

    #[test]
    fn el_texto_de_la_hoja_va_letra_a_letra_con_su_caja() {
        let p = hoja(vec![
            trozo(10.0, 20.0, "Hola", None),
            trozo(40.0, 20.0, "mundo", None),
            trozo(10.0, 32.0, "dos", None),
        ]);
        let t = texto_de_pagina(&p, &MedidorFijo::default());
        // Separados en el mismo renglon: un espacio; renglon siguiente
        // pegado: otro espacio (el parrafo sigue).
        assert_eq!(t.texto, "Hola mundo dos");
        assert_eq!(t.cajas.len(), t.texto.chars().count());
        // La «H» empieza en x = 10 de 200 y mide 5 puntos (la mitad de 10).
        let h = t.cajas[0].unwrap();
        assert!(
            (h[0] - 0.05).abs() < 1e-5 && (h[2] - 0.075).abs() < 1e-5,
            "{h:?}"
        );
        // El espacio puesto no tiene caja.
        assert!(t.cajas[4].is_none());
    }

    #[test]
    fn un_parrafo_lejos_va_tras_un_salto_de_renglon() {
        let p = hoja(vec![
            trozo(10.0, 20.0, "Uno", None),
            trozo(10.0, 60.0, "Dos", None),
        ]);
        assert_eq!(
            texto_de_pagina(&p, &MedidorFijo::default()).texto,
            "Uno\nDos"
        );
        // Caso negativo: trozos pegados en el mismo renglon no llevan espacio.
        let p = hoja(vec![
            trozo(10.0, 20.0, "Pal", None),
            trozo(25.0, 20.0, "abra", None),
        ]);
        assert_eq!(
            texto_de_pagina(&p, &MedidorFijo::default()).texto,
            "Palabra"
        );
    }

    #[test]
    fn el_cursor_de_elegir_cae_en_la_letra_mas_cercana_de_su_renglon() {
        let p = hoja(vec![
            trozo(10.0, 20.0, "abcd", None),
            trozo(10.0, 60.0, "efgh", None),
        ]);
        let t = texto_de_pagina(&p, &MedidorFijo::default());
        // En la segunda mitad de la «b» (x 15..20 de 200): detras de ella.
        assert_eq!(letra_cercana(&t, 19.0 / 200.0, 17.0 / 100.0), Some(2));
        // Muy a la derecha del primer renglon: al final de el.
        assert_eq!(letra_cercana(&t, 0.9, 0.17), Some(4));
        // Mas cerca del segundo renglon: en el.
        assert_eq!(letra_cercana(&t, 0.0, 0.58), Some(5));
        // Caso negativo: una hoja sin texto no tiene donde poner el cursor.
        assert_eq!(letra_cercana(&PaginaDeTexto::default(), 0.5, 0.5), None);
    }

    #[test]
    fn lo_elegido_va_de_la_ancla_a_la_punta_en_cualquier_sentido_y_entre_hojas() {
        let s = Seleccion {
            ancla: (2, 5),
            punta: (0, 3),
        };
        assert_eq!(s.rango_en(0, 10), Some(3..10));
        assert_eq!(s.rango_en(1, 7), Some(0..7));
        assert_eq!(s.rango_en(2, 10), Some(0..5));
        // Caso negativo: fuera de las hojas elegidas, o vacia, nada.
        assert_eq!(s.rango_en(3, 10), None);
        assert_eq!(
            Seleccion {
                ancla: (1, 4),
                punta: (1, 4)
            }
            .rango_en(1, 10),
            None
        );
    }

    #[test]
    fn solo_se_abren_los_enlaces_de_la_web_y_del_correo() {
        assert!(enlace_que_se_abre("https://pixpin.app"));
        assert!(enlace_que_se_abre(" HTTP://a.b "));
        assert!(enlace_que_se_abre("mailto:max@ejemplo.com"));
        // Caso negativo: un fichero o un programa no se ejecutan con un clic.
        assert!(!enlace_que_se_abre("file:///C:/Windows/System32/calc.exe"));
        assert!(!enlace_que_se_abre("C:\\a.exe"));
        assert!(!enlace_que_se_abre("#_Toc123"));
    }

    /// **El lector con un Word de verdad**, pintado fuera de pantalla: la
    /// hoja en vectores con texto elegido, la misma en negativo y la hoja tal
    /// como sale a la impresora, en PNG para mirarlos; y el texto elegido
    /// tal como lo copia Ctrl+C. `PINDESK_OFFICE` es el `.docx` (por defecto
    /// una muestra publica de `E:\pixpin-office-muestras`). Necesita GPU:
    /// `cargo test -p pindesk --bin pindesk muestra_del_lector_de_office -- --ignored --nocapture`.
    #[test]
    #[ignore = "necesita GPU y un .docx de muestra"]
    fn muestra_del_lector_de_office() {
        use pindesk_render::fuera_de_pantalla::FueraDePantalla;
        use pindesk_render::imprimir_moderno::Documento as _;

        let ruta = std::env::var_os("PINDESK_OFFICE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "E:/pixpin-office-muestras/docx/poi-imagenes-listas.docx".into());
        if !ruta.is_file() {
            println!("sin muestra en {}", ruta.display());
            return;
        }
        let carpeta = std::env::var_os("PINDESK_MUESTRAS")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let _com = pindesk_shell::ComDelHilo::iniciar();
        let d = pindesk_capture::Dispositivo::nuevo().expect("GPU real");
        let motor = pindesk_render::MotorRender::nuevo(d.d3d()).expect("motor");
        let m = super::super::pruebas::marco();
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let empezo = Instant::now();
        let documento = Documento::abrir(&ruta).expect("abre");
        let mut e = super::super::pruebas::estado(0);
        e.office = HojasOffice::nuevo(
            DeOffice {
                documento,
                idioma: pindesk_store::Idioma::Espanol,
                empezo,
            },
            &motor,
        );
        assert!(e.office.is_some(), "pintor de Office");
        while e.office.as_ref().is_some_and(|o| o.maquetando()) {
            vuelta(&mut e, &ruta, m);
        }
        println!(
            "maquetado en {} ms, {} hojas",
            empezo.elapsed().as_millis(),
            e.hojas.cuantas()
        );
        acotar(&mut e, m);
        // Lo que se elegiria arrastrando por el principio de la primera hoja.
        let largo = e
            .office
            .as_mut()
            .and_then(|o| o.texto(0))
            .map(|t| t.texto.chars().count())
            .unwrap_or(0);
        assert!(largo > 0, "la primera hoja tiene texto");
        e.office.as_mut().unwrap().seleccion = Some(Seleccion {
            ancla: (0, 0),
            punta: (0, largo.min(120)),
        });
        let copiado = e.office.as_mut().unwrap().texto_elegido();
        println!("Ctrl+C copiaria: {copiado:?}");
        assert!(!copiado.trim().is_empty());
        let fuera = FueraDePantalla::nuevo(&motor, d.d3d(), m.ancho as u32, m.alto as u32)
            .expect("superficie");
        let guardar = |nombre: &str, fuera: &FueraDePantalla| {
            fuera.esperar_gpu().expect("esperar");
            let (ancho, alto, pixeles) = fuera.leer_rgba().expect("leer");
            let png = pindesk_codec::imagen::codificar_png(&ImagenRgba {
                ancho,
                alto,
                pixeles,
            })
            .expect("png");
            let salida = carpeta.join(nombre);
            std::fs::write(&salida, png).expect("guardar");
            println!("{}", salida.display());
        };
        motor
            .dibujar(&fuera.destino, |p| pintar(&mut e, p, m, &textos))
            .expect("pintar");
        guardar("lector-office-elegido.png", &fuera);
        e.en_negativo = true;
        motor
            .dibujar(&fuera.destino, |p| pintar(&mut e, p, m, &textos))
            .expect("pintar");
        guardar("lector-office-negativo.png", &fuera);
        // En oscuro (luna/sol): el papel oscuro y el texto claro; las
        // imagenes y los rellenos con sus colores.
        e.en_negativo = false;
        e.oscuro = true;
        motor
            .dibujar(&fuera.destino, |p| pintar(&mut e, p, m, &textos))
            .expect("pintar");
        guardar("lector-office-oscuro.png", &fuera);
        e.oscuro = false;

        // La primera hoja tal como va a la impresora, en un A4.
        let o = e.office.as_ref().unwrap();
        let mut impreso = OfficeImpreso {
            paginas: o.paginas.clone(),
            recursos: o.recursos.clone(),
            capas: (0..o.paginas.len()).map(|_| None).collect(),
            tinta: std::cell::RefCell::new(Tinta::nueva()),
            pintor: None,
        };
        assert_eq!(impreso.paginar(&motor, None), o.paginas.len());
        let papel = pindesk_render::imprimir_moderno::A4;
        let hoja =
            FueraDePantalla::nuevo(&motor, d.d3d(), papel.0 as u32, papel.1 as u32).expect("papel");
        motor
            .dibujar(&hoja.destino, |p| {
                p.limpiar(Color::BLANCO);
                impreso.pintar(
                    0,
                    pindesk_render::imprimir_moderno::Pagina { papel, escala: 1.0 },
                    p,
                );
            })
            .expect("imprimir");
        guardar("lector-office-impreso.png", &hoja);
    }

    #[test]
    fn la_hoja_va_a_su_tamano_en_el_papel_y_si_no_cabe_se_reduce() {
        // Un A4 en un A4: a su tamano (96/72 DIP por punto), sin margen.
        let (x, y, k) = encajar_en_el_papel((595.0, 842.0), (793.7, 1122.5));
        assert!(
            (k - 96.0 / 72.0).abs() < 1e-3 && x.abs() < 1.0 && y.abs() < 1.0,
            "{x} {y} {k}"
        );
        // Una hoja apaisada en papel vertical: reducida y centrada en alto.
        let (x, y, k) = encajar_en_el_papel((842.0, 595.0), (793.7, 1122.5));
        assert!(k < 96.0 / 72.0 && x.abs() < 1.0 && y > 100.0, "{x} {y} {k}");
    }
}
