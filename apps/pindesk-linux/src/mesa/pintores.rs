//! **El punto de enganche de las vistas** (`PintorDeVista.kt`, PT5 → PT6).
//! Cada tipo de vista (tabla, tablero, lista, galeria, calendario,
//! cronograma, grafico) lo pintara su propio modulo: implementa
//! [`PintorDeVista`] y se registra en [`RegistroDePintores`] al crear Mesa.
//!
//! La pantalla de la coleccion pone encima la cabecera, las pestanas, la
//! barra (buscar, «Ver», deshacer, «+») y la barra de seleccion; el pintor
//! solo dibuja las filas que le llegan en [`DatosDeVista::resultado`] (ya
//! filtradas, buscadas, ordenadas y agrupadas por el motor) y pide todo
//! cambio apuntando un [`PedidoDeVista`] en la zona que lo hace (nunca
//! escribe en el repositorio por su cuenta: asi cada gesto entra en
//! deshacer). Mientras un tipo no tenga pintor se usa [`PintorDeListaMinima`].
//!
//! Reglas (§9, §11.4, §12.1): nada de consultas dentro (los datos de cada
//! fila con `datos.filas.fila(id)`); filas de al menos 40 px a escala 100;
//! en modo seleccion pulsar = [`PedidoDeVista::Alternar`]; Ctrl+clic empieza
//! la seleccion y el doble clic abre la fila.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use pindesk_bases::consultas::{GrupoResultado, ResultadoConsulta};
use pindesk_bases::fecha::Dia;
use pindesk_bases::formateador::Formateador;
use pindesk_bases::interfaz::valores::ValoresDeFila;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::InstantaneaFilas;
use pindesk_render::RectF;

use super::{Accion, Pz};

/// Lo que recibe un pintor, de solo lectura.
pub(super) struct DatosDeVista<'a> {
    pub base: &'a Base,
    pub vista: &'a Vista,
    pub resultado: &'a ResultadoConsulta,
    pub filas: &'a InstantaneaFilas,
    pub seleccion: &'a BTreeSet<IdFila>,
    pub seleccionando: bool,
    pub solo_lectura: bool,
    pub formateador: &'a Formateador,
    pub hoy: Dia,
    /// La fila con el foco (el ultimo clic), resaltada.
    pub enfocada: Option<&'a IdFila>,
    /// Lo que se ha desplazado de lado (la tabla, el tablero).
    pub scroll_x: f32,
    /// Un arrastre con el raton en marcha (una tarjeta, el borde de una
    /// columna, una barra del cronograma).
    pub arrastre: Option<&'a Arrastre>,
    /// La celda activa de la tabla (teclado) y la que se esta editando.
    pub celda: Option<&'a (IdFila, IdProp)>,
    pub editando: Option<&'a (IdFila, IdProp)>,
    /// Lo que vale cada celda, tambien las calculadas.
    pub valores: &'a ValoresDeFila<'a>,
    /// La imagen de un mensaje del chat de la coleccion, para las portadas:
    /// su foto o, si es un PDF, su primera pagina ya pintada.
    pub adjunto: &'a dyn Fn(&str) -> Option<std::path::PathBuf>,
    /// Lo que se ve de un archivo enlazado (su nombre, su miniatura).
    pub archivo: &'a dyn Fn(&RefArchivo) -> super::archivos::ArchivoVisto,
}

/// **Un arrastre con el raton** (el dedo de Android): que se agarro, donde
/// empezo y donde va. `activo` cuando ya se ha movido lo bastante (antes es
/// un clic).
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) struct Arrastre {
    pub agarre: Agarre,
    pub desde: (f32, f32),
    pub punto: (f32, f32),
    pub activo: bool,
}

impl Arrastre {
    pub fn dx(&self) -> f32 {
        self.punto.0 - self.desde.0
    }
    pub fn dy(&self) -> f32 {
        self.punto.1 - self.desde.1
    }
}

/// Lo que se agarra.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum Agarre {
    /// Una tarjeta del tablero o una fila de la lista.
    Fila(IdFila),
    /// Una fila de la tabla por su asa; la clave es la de su elemento (una
    /// fila de varios grupos sale una vez en cada uno).
    FilaDeTabla(IdFila, String),
    /// El borde derecho de la cabecera de una columna de la tabla, con su
    /// ancho de partida (px a escala 100).
    BordeColumna(IdProp, i32),
    /// Una barra del cronograma: moverla entera, o solo su inicio o su fin.
    /// Un bloque del documento de una fila (PT7), con sus hijos.
    Bloque(IdBloque),
    Barra(IdFila, ParteDeBarra),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum ParteDeBarra {
    Entera,
    Inicio,
    Fin,
}

/// **Lo que un pintor puede pedir** (`AccionesDeVista`): la pantalla lo hace
/// con el estado de la coleccion, y entra en deshacer.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum PedidoDeVista {
    /// Un clic en la fila: en modo seleccion la alterna; si no, la enfoca
    /// (y el doble clic la abre, PT7).
    Fila(IdFila),
    /// Ctrl+clic o la casilla: entra en modo seleccion con esa fila.
    Alternar(IdFila),
    /// Editar un valor en su sitio. Nada = vaciar.
    PonerValor(IdFila, IdProp, Option<Valor>),
    /// Una fila nueva con lo que fija la vista.
    CrearFila(BTreeMap<IdProp, Valor>),
    /// Abrir el editor de la propiedad; nada = una nueva.
    EditarPropiedad(Option<IdProp>),
    /// El editor de la propiedad con el selector de tipo abierto.
    CambiarTipo(IdProp),
    /// Pulsar el boton (propiedad BOTON) de una fila; `true`: ya confirmado.
    PulsarBoton(IdFila, IdProp, bool),
    /// Abrir en el mapa el lugar de esa celda.
    AbrirLugar(IdFila, IdProp),
    /// Poner en esa celda donde esta este equipo; `true`: ya confirmado.
    UsarMiUbicacion(IdFila, IdProp, bool),
    /// Abrir la fila como documento (PT7).
    Abrir(IdFila),
    /// Pulsar sobre algo que se puede arrastrar: empieza un arrastre (si el
    /// raton no se mueve, es un clic y se hace `y_ademas`).
    Agarrar(Agarre, Box<Option<PedidoDeVista>>),
    /// Mover una fila (otra columna, otro carril, otro sitio): valores y
    /// orden manual como un solo paso de deshacer.
    MoverFila {
        fila: IdFila,
        valores: BTreeMap<IdProp, Option<Valor>>,
        ordenes: Vec<(IdFila, Option<Orden>)>,
    },
    /// Varios valores de varias filas como un solo paso (el cronograma al
    /// empujar las que dependen de una barra).
    PonerValores(Vec<(IdFila, IdProp, Option<Valor>)>),
    /// Guardar la vista cambiada (ancho, orden y fijas de columnas, columnas
    /// plegadas u ocultas del tablero, escala del cronograma…).
    CambiarVista(Box<Vista>),
    /// Un clic en una celda: la hace activa (y el doble clic la edita).
    Celda(IdFila, IdProp),
    /// Editar la celda en su sitio.
    EditarCelda(IdFila, IdProp),
    /// Ctrl+V en una celda: el texto convertido al tipo (si no se puede,
    /// nada).
    Pegar(IdFila, IdProp, String),
    /// Cerrar el documento de la fila (PT7) y volver a la vista.
    CerrarFila,
    /// Pasar a otra fila sin cerrar el documento (anterior, siguiente).
    IrAFila(IdFila),
    /// Un gesto sobre el cuerpo de bloques de la fila abierta.
    Bloque(AccionDeBloque),
    /// Copiar la fila abierta como texto.
    CopiarFila,
    /// Mover una barra del cronograma (entera, su inicio o su fin) tantos
    /// dias: Mesa lo resuelve con las dependientes («Al mover»).
    MoverBarra(IdFila, ParteDeBarra, i64),
    /// Un menu hecho por el pintor, junto al raton (preguntar si se empujan
    /// las dependientes).
    Menu(Vec<super::OpcionDeMenu>),
    /// Duplicar o borrar una fila (su menu), sin tocar lo elegido.
    DuplicarFila(IdFila),
    BorrarFila(IdFila),
    /// Quitar una propiedad de la base (ya confirmado).
    BorrarPropiedad(IdProp),
    /// Las opciones para enlazar archivos en esa celda.
    Adjuntar(IdFila, IdProp),
    /// Abrir un archivo enlazado de esa fila en su visor.
    AbrirArchivo(IdFila, IdProp, RefArchivo),
    /// Las opciones de un archivo enlazado (boton derecho).
    OpcionesDeArchivo(IdFila, IdProp, RefArchivo),
    /// Quitar un archivo de la fila: no borra nada del chat.
    QuitarArchivo(IdFila, IdProp, RefArchivo),
    /// Algo que solo entiende el pintor de la vista (el mes que ensena el
    /// calendario…): se le devuelve con [`PintorDeVista::interno`].
    Interno(i64),
}

/// **Lo que se hace con el cuerpo de una fila** (PT7, `CuerpoDeBloques`):
/// cada uno es un paso de deshacer.
#[derive(Debug, Clone, PartialEq)]
pub(in super::super) enum AccionDeBloque {
    /// Escribir en el bloque (el editor de una linea encima).
    Editar(IdBloque),
    /// Un bloque nuevo detras de otro (nada = al principio).
    Nuevo(Option<IdBloque>, EstiloTexto),
    Estilo(IdBloque, EstiloTexto, bool),
    Sangrar(IdBloque, i32),
    Mover(IdBloque, bool),
    MoverAntesDe(IdBloque, Option<IdBloque>),
    Quitar(IdBloque),
    Duplicar(IdBloque),
    Casilla(IdBloque, bool),
    Plegar(IdBloque),
    /// Vistas enlazadas (PT8): una nueva de esa coleccion detras de un
    /// bloque, otra vista, otra altura y una fila nueva en ella.
    NuevaEnlazada(Option<IdBloque>, IdBase),
    VistaEnlazada(IdBloque, IdVista),
    AltoEnlazada(IdBloque, i32),
    FilaEnlazada(IdBloque),
    /// «Editar el filtro» de la vista enlazada (su filtro extra).
    FiltroEnlazada(IdBloque),
}

/// Un pintor de un tipo de vista.
pub(super) trait PintorDeVista {
    fn tipo(&self) -> TipoVista;
    /// Pinta la vista en `zona`, corrida `scroll` px hacia arriba, y apunta
    /// sus zonas con `pz`. Devuelve lo que mide de alto todo lo pintable
    /// (para el tope del scroll).
    fn pintar(&self, pz: &Pz, zona: RectF, datos: &DatosDeVista, scroll: f32) -> f32;
    /// Lo maximo que se puede desplazar de lado (lo apunta al pintar).
    fn tope_x(&self) -> f32 {
        0.0
    }
    /// Al soltar un arrastre activo: lo que hay que hacer (con lo que se
    /// apunto al pintar el ultimo fotograma).
    fn soltar(&self, _a: &Arrastre, _datos: &DatosDeVista) -> Option<PedidoDeVista> {
        None
    }
    /// La caja de una celda en el ultimo fotograma (para poner encima el
    /// editor de una linea).
    fn caja_de(&self, _fila: &IdFila, _prop: &IdProp) -> Option<RectF> {
        None
    }
    /// Una tecla con la vista delante (la tabla se mueve por celdas).
    fn tecla(
        &self,
        _vk: u32,
        _shift: bool,
        _ctrl: bool,
        _datos: &DatosDeVista,
    ) -> Option<Vec<PedidoDeVista>> {
        None
    }
    /// Un [`PedidoDeVista::Interno`] de este pintor.
    fn interno(&self, _valor: i64, _datos: &DatosDeVista) {}
    /// Ctrl+rueda: el zoom de la vista (el cronograma). Devuelve si lo uso.
    fn zoom(&self, _delta: i32, _datos: &DatosDeVista) -> Option<PedidoDeVista> {
        None
    }
}

/// **El registro de pintores**: uno por tipo; el ultimo que se registra
/// manda. Sin ninguno para un tipo, [`RegistroDePintores::de`] da la lista
/// minima.
#[derive(Default)]
pub(super) struct RegistroDePintores {
    pintores: HashMap<TipoVista, Box<dyn PintorDeVista>>,
}

#[allow(dead_code)] // quitar/tiene, para las pruebas
impl RegistroDePintores {
    pub fn registrar(&mut self, p: Box<dyn PintorDeVista>) {
        self.pintores.insert(p.tipo(), p);
    }
    pub fn quitar(&mut self, tipo: TipoVista) {
        self.pintores.remove(&tipo);
    }
    pub fn tiene(&self, tipo: TipoVista) -> bool {
        self.pintores.contains_key(&tipo)
    }
    pub fn de(&self, tipo: TipoVista) -> &dyn PintorDeVista {
        self.pintores
            .get(&tipo)
            .map_or(&PintorDeListaMinima as &dyn PintorDeVista, |p| p.as_ref())
    }
}

/// Lo que va en la lista, ya aplanado: cabeceras de grupo y filas.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Elemento<'a> {
    Cabecera(&'a GrupoResultado, usize),
    DeFila(&'a IdFila),
}

pub(super) fn aplanar(grupos: &[GrupoResultado]) -> Vec<Elemento<'_>> {
    fn rec<'a>(g: &'a GrupoResultado, nivel: usize, r: &mut Vec<Elemento<'a>>) {
        if g.clave != GrupoResultado::SIN_GRUPO {
            r.push(Elemento::Cabecera(g, nivel));
        }
        if g.subgrupos.is_empty() {
            r.extend(g.filas.iter().map(Elemento::DeFila));
        } else {
            for s in &g.subgrupos {
                rec(s, nivel + 1, r);
            }
        }
    }
    let mut r = Vec::new();
    for g in grupos {
        rec(g, 0, &mut r);
    }
    r
}

/// **La vista minima** (`PintorDeListaMinima`): el titulo y hasta tres
/// propiedades por fila, con sus grupos. Sirve para cualquier tipo de vista
/// mientras PT6 no registre el suyo. No es la «Lista» de verdad (§9.3).
pub(super) struct PintorDeListaMinima;

pub(super) const ALTO_FILA: f32 = 52.0;
pub(super) const ALTO_CABECERA: f32 = 36.0;

impl PintorDeVista for PintorDeListaMinima {
    fn tipo(&self) -> TipoVista {
        TipoVista::Lista
    }

    fn pintar(&self, pz: &Pz, zona: RectF, datos: &DatosDeVista, scroll: f32) -> f32 {
        let e = pz.e;
        let titulo = datos.base.titulo();
        let mostrar: Vec<&Propiedad> = datos
            .vista
            .visibles
            .iter()
            .filter_map(|c| datos.base.propiedad(&c.prop))
            .filter(|p| p.borrada.is_none() && p.tipo != TipoProp::Titulo)
            .take(3)
            .collect();
        let elementos = aplanar(&datos.resultado.grupos);
        let mut y = zona.y - scroll;
        for el in &elementos {
            let alto = match el {
                Elemento::Cabecera(..) => ALTO_CABECERA * e,
                Elemento::DeFila(_) => ALTO_FILA * e,
            };
            let r = RectF {
                x: zona.x,
                y,
                ancho: zona.ancho,
                alto,
            };
            y += alto;
            if r.y + r.alto < zona.y || r.y > zona.y + zona.alto {
                continue;
            }
            match el {
                Elemento::Cabecera(g, nivel) => {
                    pz.p.rellenar(r, pz.t.buscador);
                    let texto = super::textos::con(
                        pz.tx,
                        "col-grupo-con-n",
                        &[
                            super::textos::t(&g.etiqueta),
                            super::textos::n(g.filas.len()),
                        ],
                    );
                    let x = r.x + (16.0 + 16.0 * *nivel as f32) * e;
                    pz.texto_centrado(
                        &texto,
                        x,
                        r,
                        13.0 * e,
                        r.ancho - x + r.x - 8.0 * e,
                        pz.t.texto,
                    );
                }
                Elemento::DeFila(id) => {
                    let Some(f) = datos.filas.fila(id) else {
                        continue;
                    };
                    pintar_fila(pz, r, f, titulo, &mostrar, datos);
                }
            }
        }
        elementos
            .iter()
            .map(|el| match el {
                Elemento::Cabecera(..) => ALTO_CABECERA * e,
                Elemento::DeFila(_) => ALTO_FILA * e,
            })
            .sum()
    }
}

pub(super) fn pintar_fila(
    pz: &Pz,
    r: RectF,
    f: &Fila,
    titulo: Option<&Propiedad>,
    mostrar: &[&Propiedad],
    datos: &DatosDeVista,
) {
    let e = pz.e;
    let elegida = datos.seleccion.contains(&f.id);
    let enfocada = datos.enfocada == Some(&f.id);
    let fondo = if elegida {
        Some(pz.t.fila_elegida)
    } else if enfocada || pz.sobre(r) {
        Some(pz.t.fila_sobre)
    } else {
        None
    };
    if let Some(c) = fondo {
        pz.p.rellenar(r, c);
    }
    let (texto, apagado) = if elegida {
        (pz.t.texto_elegido, pz.t.texto_elegido)
    } else {
        (pz.t.texto, pz.t.apagado)
    };
    pz.p.linea(
        (r.x + 16.0 * e, r.y + r.alto - 0.5),
        (r.x + r.ancho, r.y + r.alto - 0.5),
        1.0,
        super::con_alfa(pz.t.separador, 0.6),
    );
    let mut x = r.x + 16.0 * e;
    if datos.seleccionando {
        let lado = 20.0 * e;
        let caja = RectF {
            x,
            y: r.y + (r.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        };
        let icono = if elegida {
            &super::mi::CHECK_BOX
        } else {
            &super::mi::CHECK_BOX_OUTLINE_BLANK
        };
        pz.p.icono(icono, caja, texto);
        x += lado + 10.0 * e;
    }
    let nombre = titulo
        .and_then(|p| match f.valores.get(&p.id) {
            Some(Valor::Texto(t)) if !t.trim().is_empty() => Some(t.clone()),
            _ => None,
        })
        .unwrap_or_else(|| pz.tx.t("col-fmt-sin-titulo"));
    let ancho = (r.x + r.ancho - x - 12.0 * e).max(0.0);
    pz.p.texto_linea(&nombre, x, r.y + 7.0 * e, 14.0 * e, ancho, texto);
    // Los valores en pequeno: las opciones como fichas de color; lo demas
    // en texto con el formateador.
    let mut vx = x;
    let vy = r.y + 29.0 * e;
    for p in mostrar {
        let Some(v) = f.valores.get(&p.id) else {
            continue;
        };
        if vx > r.x + r.ancho - 40.0 * e {
            break;
        }
        let ops = p.opciones();
        let resto = r.x + r.ancho - vx - 12.0 * e;
        match (v, ops) {
            (Valor::Opcion(id), Some(o)) => {
                if let Some(op) = o.opcion(id) {
                    vx = pz.ficha(&op.nombre, op.color, vx, vy, resto) + 6.0 * e;
                }
            }
            (Valor::Opciones(ids), Some(o)) => {
                let vivas: Vec<_> = o
                    .vivas()
                    .into_iter()
                    .filter(|x| ids.contains(&x.id))
                    .collect();
                for op in vivas.iter().take(2) {
                    vx = pz.ficha(&op.nombre, op.color, vx, vy, r.x + r.ancho - vx - 12.0 * e)
                        + 4.0 * e;
                }
                if vivas.len() > 2 {
                    let mas = format!("+{}", vivas.len() - 2);
                    pz.p.texto(&mas, vx, vy, 12.0 * e, apagado);
                    vx += pz.p.medir_texto(&mas, 12.0 * e).0 + 6.0 * e;
                }
            }
            _ => {
                let t = datos.formateador.valor(p, Some(v), &datos.hoy, &|_| None);
                if t.is_empty() {
                    continue;
                }
                let tam = 12.0 * e;
                let w = pz.p.medir_texto(&t, tam).0.min(resto.min(220.0 * e));
                pz.p.texto_linea(&t, vx, vy, tam, w, apagado);
                vx += w + 12.0 * e;
            }
        }
    }
    pz.zona(r, Accion::Vista(PedidoDeVista::Fila(f.id.clone())));
}
