//! **La ventana de replanteo y levantamiento** (Android 0.238,
//! `planos/replanteo/ReplanteoActivity.kt`; el usuario, topografo: «ver las
//! coordenadas de replanteo que se pasan a traves de Civil 3D; eso lo paso a
//! la estacion total, hago el replanteo, y me gustaria ver las coordenadas
//! completas de cada punto y sus etiquetas; una malla o trazar de punto a
//! punto; e ir marcando los que ya hice y los que faltan»).
//!
//! Un `.csv` o `.txt` de puntos de Civil 3D (o un levantamiento nuevo del
//! «+» del chat) se abre aqui. **Como el visor de Android**
//! (`ReplanteoActivity`; 29-nov-2026, el dueño: «tiene un monton de
//! opciones; simplificalo y que sea como el del movil»):
//!
//! - **En la barra del pin**, junto al nombre (la pastilla de Android), con
//!   sus mismos iconos: ver todos, las etiquetas (nombre, codigo, todo o
//!   ninguna), medir, el satelite, la leyenda y el ⋮ con lo de vez en cuando
//!   (añadir punto, importar de la estacion total, unir puntos —en orden, a
//!   toques, por codigo o trazando una linea, todo en una ventanita—,
//!   deshacer, exportar, el orden de los ejes, el sistema de coordenadas y
//!   ver como tabla).
//! - **El plano a escala** (la malla, la escala, el norte, los puntos con
//!   sus figuras por codigo y sus etiquetas, lo unido y las lineas) y,
//!   encima, la leyenda arriba a la izquierda, el pie del satelite arriba a
//!   la derecha y abajo las vistas (2D, 3D y Perfil) con lo de cada una.
//! - **A la derecha, la ficha** del punto elegido (sus coordenadas enteras;
//!   desde la estacion, el azimut, la distancia y el desnivel; lo que se
//!   separo lo tomado del diseño) y **la lista** de los puntos con sus
//!   coordenadas (Todos/Faltan/Hechos/Tomados y el buscador): elegir uno lo
//!   centra en el plano.
//!
//! «Añadir punto» pide solo el nombre, el este, el norte, la cota y la
//! categoria (`pindesk_replanteo::formulario`): Tab y Mayus+Tab recorren los
//! campos, Intro guarda, Mayus+Intro guarda y deja otro listo, Esc cancela.
//!
//! El avance (hecho o pendiente, la estacion, la union, lo tomado y las
//! lineas) va en `anot-<uid del mensaje>.replanteo.json` y viaja con su chat
//! (`pindesk_replanteo::avance`); lo que llega de otro aparato mientras esta
//! abierta se junta solo. Un fichero que no es del chat guarda su avance
//! en `cache/replanteo/`, que no viaja. Sin GPS (la posicion del movil no
//! tiene sentido en el PC).
//!
//! **El perfil** (Android 0.239, `replanteo/perfil.rs`): un clic en una
//! linea del plano da su ficha (cada tramo con distancia, azimut, desnivel y
//! pendiente) y «Ver perfil»; P empieza a elegir puntos para uno. El perfil
//! se abre debajo del plano, con la pendiente en % de cada tramo, la
//! exageracion vertical y el sentido; se exporta en PNG y CSV, y va en el DXF
//! (`PD_PERFIL`).
//!
//! **El visor de puntos v2** (Android 0.255, 0.256 y el satelite;
//! `replanteo/visor.rs`): las vistas (2D, 3D y el perfil por una seccion,
//! trazada en la planta con dos clics o arrastrando y girada con la rueda
//! del azimut), medir entre puntos (horizontal, inclinada, desnivel,
//! pendiente y azimut, encadenado), las etiquetas (que no se pisan), el
//! color por cota y el fondo de satelite (Esri World Imagery, con su
//! atribucion siempre a la vista, el velo y la cache en
//! `%LOCALAPPDATA%\PinDesk`). **La zona UTM sale sola**
//! (`pindesk_replanteo::zona`): la elegida para el archivo, la que dice el
//! archivo o, si los puntos caen cerca, la de donde esta el PC (su
//! ubicacion, su pais o su zona horaria); solo si nada vale se pregunta, y
//! la respuesta se recuerda en el archivo. La leyenda de los codigos,
//! plegada de partida, es tambien el **filtro por categoria** (Android
//! 0.260): cada codigo con su casilla (el clic derecho deja solo ese;
//! «Todos», «Ninguno»), lo de fuera atenuado y sin tocar en las tres vistas,
//! el chip «Filtro: 2 de 9 · Quitar», «ver todos» encuadra lo filtrado y se
//! recuerda por archivo en `cache/`. Un `.csv` de puntos ya no se abre aqui
//! solo: se abre como tabla y llega aqui con «Ver puntos en plano» del
//! mensaje.
//!
//! **Los puntos de la estacion total** (Android 0.257,
//! `pindesk_replanteo::estacion_total`): «Importar archivo» del ⋮ lee
//! GSI-8/16, SDR33, Nikon RAW, JobXML, DXF de puntos o CSV/TXT y mete sus
//! puntos como tomados de una vez (diciendo cuantos, cuantos se calcularon
//! de observaciones y lo que no se entendio); un `.gsi`, `.sdr`, `.raw`,
//! `.jxl` o `.gts` se abre aqui solo. Ctrl+Z (o «Deshacer» del ⋮) deshace lo
//! ultimo de los tomados (importar, meter, editar o borrar).
//!
//! **La ventana es la de todos los visores** (`lector_pin`, nov-2026): sin
//! marco, con la barra fuera (el asa, el tipo y el nombre, las acciones,
//! luna/sol, pantalla completa, el pin y cerrar), se estira por los bordes y
//! los colores siguen la luna/sol de los visores. **Los gestos, los del
//! visor de planos** (`pindesk_ui::rueda_del_visor`): dos dedos en el panel
//! tactil mueven la vista (arriba, abajo y a los lados), el pellizco acerca,
//! la muesca de la rueda del raton acerca hacia el raton, arrastrar mueve y
//! el doble clic ve todo.
//!
//! Teclado: Espacio o Intro marca el elegido; S o F3, el siguiente que
//! falta; Insertar, un punto; L, trazar una linea (Retroceso deshace, C
//! la cierra, Intro o Esc la terminan); E edita y Suprimir borra el tomado
//! elegido; Ctrl+C copia; Ctrl+F busca; 0, Inicio o F, ver todo; + y −,
//! acercar y alejar; las flechas recorren la lista; F11, pantalla completa;
//! Esc, soltar el elegido, salir de pantalla completa o cerrar. Del perfil: P abre el de la
//! linea elegida (o empieza a elegir puntos, o lo cierra), I invierte el
//! sentido; eligiendo puntos, Retroceso deshace e Intro abre su perfil.

#![forbid(unsafe_code)]

mod perfil;
mod pintar;
mod visor;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Context, Result};
use pindesk_geom::Punto;
use pindesk_geom::civil::Sistema;
use pindesk_render::{Pintor, Superficie};
use pindesk_replanteo::avance::{self, Union};
use pindesk_replanteo::campo::{self as edicion, Hecho};
use pindesk_replanteo::estacion_total;
use pindesk_replanteo::estado::{Editando, Estado, Filtro, Fuente, Vista};
use pindesk_replanteo::formulario::{Campo as CampoForm, Falta, Formulario};
use pindesk_shell::overlay::{EventoOverlay, FormaCursorWin, VentanaOverlay};
use pindesk_store::{Catalogo, Idioma, Ubicacion};
use pindesk_ui::dialogo::{Caja, Paleta};

use crate::lector_pin::{AccionPin, BotonLector, PinLector};
use crate::overlay::Recursos;

/// Si `ruta` (con su nombre visible `nombre`, el del mensaje) se abre aqui:
/// un fichero de puntos por lo que lleva dentro, como en el movil. Una
/// tabla normal no; y un `.csv` de puntos tampoco (Android 0.256: se abre
/// como tabla, y «Ver puntos en plano» del mensaje lo trae aqui), salvo un
/// levantamiento de PinDesk.
pub fn se_abre(ruta: &Path, nombre: Option<&str>) -> bool {
    pindesk_replanteo::puntos::se_abre_como_puntos(ruta, nombre)
}

/// **Abre la ventana de replanteo de `ruta`** en su propio hilo. `nombre`:
/// el que se ve (el del mensaje).
pub fn lanzar(idioma: Idioma, ubicacion: Ubicacion, ruta: &Path, nombre: &str) {
    let (ruta, nombre) = (ruta.to_path_buf(), nombre.to_string());
    let lanzado = std::thread::Builder::new()
        .name("replanteo".into())
        .spawn(move || {
            // Los dialogos de guardar son COM.
            let _com = pindesk_shell::ComDelHilo::iniciar();
            // Cuenta como abierto para los grupos de trabajo mientras viva.
            let _grupo = crate::grupos_ventanas::apuntar(crate::grupos_ventanas::Clase::Lector {
                ruta: ruta.clone(),
            });
            let Some(mut st) = Ventana::nueva(idioma, &ubicacion, &ruta, &nombre) else {
                tracing::warn!(ruta = %ruta.display(), "replanteo: no se pudo leer");
                let _ = pindesk_shell::abrir::abrir(&ruta);
                return;
            };
            deducir_zona(&mut st);
            let hecho = crate::dispositivo_perdido::con_recursos("replanteo", |r| {
                if st.fin {
                    return Ok(());
                }
                abrir_ventana(r, &mut st)
            });
            st.guardar_si_hace_falta();
            if let Err(e) = hecho {
                tracing::warn!(?e, "replanteo: sin ventana, se abre con Windows");
                let _ = pindesk_shell::abrir::abrir(&ruta);
            }
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el replanteo");
    }
}

/// **Un levantamiento nuevo en el chat `proyecto`** (el «+» del chat,
/// «Levantamiento»): el `.csv` con solo su cabecera, como mensaje del chat.
/// Devuelve el mensaje y donde quedo el fichero.
pub fn crear_levantamiento(
    raiz: &Path,
    proyecto: &str,
    sello: &pindesk_proyecto::cuaderno::Sello,
    local_ms: i64,
) -> std::io::Result<(pindesk_proyecto::cuaderno::Mensaje, PathBuf)> {
    use pindesk_proyecto::{almacen, cuaderno};
    let nombre = pindesk_replanteo::nuevo::nombre(local_ms);
    let texto = pindesk_replanteo::nuevo::texto();
    let rel =
        almacen::guardar_adjunto(raiz, proyecto, &nombre.replace(' ', "_"), texto.as_bytes())?;
    let m = cuaderno::Mensaje::adjunto(
        cuaderno::Clase::Archivo,
        &nombre,
        &rel,
        texto.len() as i64,
        sello,
    );
    let carpeta = almacen::carpeta(raiz, proyecto);
    cuaderno::anadir(&carpeta, &m)?;
    Ok((m, carpeta.join(&rel)))
}

// ------------------------------------------------------------ lo que se pulsa

/// **Los botones de la barra del pin** (la pastilla de Android, con sus
/// iconos): ver todos, las etiquetas, medir, el satelite, la leyenda y el ⋮.
mod del_pin {
    pub const ENCUADRAR: u8 = 1;
    pub const ETIQUETAS: u8 = 2;
    pub const MEDIR: u8 = 3;
    pub const SATELITE: u8 = 4;
    pub const LEYENDA: u8 = 5;
    pub const MAS: u8 = 6;
}

/// Lo de la ficha del punto elegido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnFicha {
    Marcar,
    Copiar,
    /// «Abrir en el mapa», con su latitud y longitud.
    Mapa,
    Editar,
    Borrar,
}

/// Lo de la barra de la linea que se traza.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnLinea {
    Deshacer,
    Cerrar,
    Terminar,
}

/// Lo del panel del perfil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnPerfil {
    Invertir,
    Mas,
    Cerrar,
    /// La exageracion: la `i` de `EXAGERACIONES`, o la automatica despues.
    Exag(usize),
    /// Un tramo de la lista: elige su punto de llegada.
    Tramo(usize),
}

/// Lo de la barra de elegir puntos para un perfil.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnElegir {
    Deshacer,
    Cancelar,
    DeEstos,
}

/// Lo de la ficha de una linea tocada en el plano.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnFichaLinea {
    VerPerfil,
    Cerrar,
}

/// Lo del formulario de «Añadir punto».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EnForm {
    /// El campo `i` de `CampoForm::TODOS`.
    Foco(usize),
    Codigo(usize),
    Guardar,
    GuardarYOtro,
    Cancelar,
    Borrar,
}

/// Lo que se puede pulsar, como lo dejo el ultimo pintado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zona {
    Ejes,
    Filtro(Filtro),
    Buscar,
    Fila(usize),
    Circulo(usize),
    BorrarLinea(usize),
    Ficha(EnFicha),
    Plano,
    Linea(EnLinea),
    /// Lo que tapa un menu o una ventanita: pulsar fuera la cierra.
    Fondo,
    Opcion(usize),
    Eleccion(usize),
    ElegirBuscar,
    CodigoUnir(usize),
    CodigoCerrar(usize),
    Form(EnForm),
    /// El dibujo del perfil (la rueda acerca, arrastrar lo mueve).
    Lienzo,
    /// El resumen y los tramos del perfil (la rueda los recorre).
    ResumenPerfil,
    Perfil(EnPerfil),
    Elegir(EnElegir),
    FichaLinea(EnFichaLinea),
    /// El boton de perfil de la linea `i` de la lista.
    PerfilLinea(usize),
    /// Lo del visor de puntos v2 (Android 0.256): fichas, leyenda, rueda...
    Visor(visor::EnVisor),
    /// Lo que no hace nada pero no deja pasar el clic (una tarjeta).
    Nada,
}

/// Lo que hace una opcion de un menu (el ⋮ de la barra, como el de Android,
/// o el «Más» del perfil).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Orden {
    Punto,
    /// Importar un archivo de la estacion total (Android 0.257).
    Importar,
    /// Unir puntos: en orden, a toques, por codigo o trazando una linea.
    Unir,
    /// Deshacer el ultimo cambio de los tomados (Android 0.257).
    Deshacer,
    /// El avance en CSV, los puntos en PNEZD o PDENZ, o el DXF.
    Exportar,
    Ejes,
    Sistema,
    ComoTabla,
    En3d,
    PerfilPng,
    PerfilCsv,
    PerfilUmbrales,
}

struct Menu {
    ancla: Caja,
    opciones: Vec<(String, Orden)>,
}

/// Como se exporta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Formato {
    Avance,
    Pnezd,
    Pdenz,
    Dxf,
}

/// Lo que se elige en la ventanita de elegir.
#[derive(Debug, Clone, PartialEq)]
enum Valor {
    Union(Union),
    BorrarTrazo,
    /// Trazar una linea a mano, tocando sus puntos.
    Linea,
    Exportar(Formato),
    Sistema(Option<Sistema>),
    /// Los colores del perfil: suave por debajo y fuerte desde, en %.
    Umbrales(f64, f64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum QueSeElige {
    /// Unir puntos y, debajo, unir por codigo.
    Unir,
    Exportar,
    Sistema,
    Umbrales,
}

struct Eleccion {
    que: QueSeElige,
    titulo: String,
    /// El texto, lo que hace y si es lo de ahora.
    opciones: Vec<(String, Valor, bool)>,
    buscar: edicion::Campo,
    desplazado: f32,
}

struct Form {
    f: Formulario,
    /// El campo con el foco (su `i` en `CampoForm::TODOS`).
    foco: usize,
    campo: edicion::Campo,
    /// Lo que estaba mal al querer guardar (se marca su campo).
    mal: Option<Falta>,
}

/// Lo que se ensena un rato abajo.
struct Aviso {
    texto: String,
    desde: Instant,
}

/// **Todo lo de la ventana menos la ventana**: si el dispositivo grafico se
/// pierde y se vuelve a abrir, sigue igual.
struct Ventana {
    idioma: Idioma,
    ubicacion: Ubicacion,
    ruta: PathBuf,
    nombre: String,
    t: Catalogo,
    e: Estado,
    /// Donde va el avance, y si viaja (es de un mensaje del chat).
    fichero: PathBuf,
    viaja: bool,
    visto: Option<SystemTime>,
    ultimo_mirado: Instant,
    zonas: Vec<(Zona, Caja)>,
    raton: (f32, f32),
    encima: Option<Zona>,
    pulsado: Option<Zona>,
    /// Arrastrando el plano: desde donde (y si ya se movio).
    arrastre: Option<((f32, f32), bool)>,
    desplazado: f32,
    alto_lista: f32,
    buscando: Option<edicion::Campo>,
    menu: Option<Menu>,
    eleccion: Option<Eleccion>,
    form: Option<Form>,
    aviso: Option<Aviso>,
    /// A pantalla completa (lo dice el pin), y si se pidio entrar o salir.
    pantalla_completa: bool,
    pide_pantalla_completa: bool,
    paleta: Paleta,
    fin: bool,
    /// Lo que dejo el ultimo pintado: el plano, la escala y la lista.
    plano: Caja,
    escala: f32,
    lista: Caja,
    /// El panel del perfil abierto y su dibujo (como los dejo el pintado).
    perfil_caja: Caja,
    lienzo: Caja,
    /// Lo recorrido del resumen y los tramos del perfil, y cuanto se puede.
    desplazado_resumen: f32,
    alto_resumen: f32,
    /// Arrastrando el dibujo del perfil: desde donde (y si ya se movio).
    arrastre_perfil: Option<((f32, f32), bool)>,
    /// La imagen del perfil que hay que pintar y guardar ahi (se hace en el
    /// bucle, que tiene la GPU).
    pedido_png: Option<PathBuf>,
    // ---- el visor de puntos v2 (Android 0.256)
    /// La ventana, para que la despierte el satelite al llegar una tesela.
    hwnd: isize,
    /// El fondo de satelite: si esta puesto, el velo y la capa.
    satelite: bool,
    velo: bool,
    capa: Option<crate::satelite::Capa>,
    /// Ponerlo en cuanto se elija un sistema.
    satelite_al_elegir: bool,
    /// Lo de encima del plano (fichas, leyenda, pie): no lo pisan las
    /// etiquetas.
    cajas_encima: Vec<[f32; 4]>,
    /// Donde quedo cada punto en el 3D (su indice).
    en_pantalla_3d: Vec<(usize, (f32, f32))>,
    /// El centro de la rueda del azimut.
    rueda: (f32, f32),
    girando_rueda: bool,
    /// Donde empezo el arrastre (para trazar la seccion arrastrando).
    inicio_arrastre: (f32, f32),
    /// El arrastre del 3D con el boton central: mover, no girar.
    mover_3d: bool,
    /// Lo recorrido de las filas de la leyenda, y cuanto se puede.
    desplazado_leyenda: f32,
    alto_leyenda: f32,
    /// Donde se recuerda el filtro por categoria de este archivo (en el
    /// aparato; no viaja).
    fichero_filtro: PathBuf,
    /// La zona UTM deducida (`pindesk_replanteo::zona`), si no hay una
    /// elegida ni la dice el archivo.
    zona_auto: Option<pindesk_replanteo::zona::Deducida>,
    /// La ubicacion del PC: `None`, sin preguntar; `Some(None)`, Windows
    /// no la dio.
    donde_pc: Option<Option<[f64; 2]>>,
    /// La respuesta de la ubicacion, mientras se espera.
    pidiendo_ubicacion: Option<std::sync::mpsc::Receiver<Option<[f64; 2]>>>,
    /// La rueda del panel tactil (dos dedos mueven; la muesca acerca).
    racha: pindesk_ui::rueda_del_visor::Racha,
}

impl Ventana {
    fn nueva(idioma: Idioma, ubicacion: &Ubicacion, ruta: &Path, nombre: &str) -> Option<Ventana> {
        let bytes = std::fs::read(ruta).ok()?;
        let texto = pindesk_replanteo::texto::texto_de(&bytes);
        let (fichero, viaja) = match crate::anotado_del_adjunto::base_de(ruta) {
            Some(b) => (b.fichero(avance::TERMINACION), true),
            None => (
                avance::archivo_suelto(&ubicacion.raiz().join("cache"), &ruta.to_string_lossy()),
                false,
            ),
        };
        let yo = pindesk_proyecto::identidad::Identidad::leer_o_crear(ubicacion.raiz(), "PC")
            .map(|i| i.yo.codigo())
            .unwrap_or_default();
        let guardado = avance::leer(&fichero);
        let mut e = Estado::nuevo(texto, guardado, &yo, pindesk_shell::entorno::ahora_utc_ms);
        // El filtro por categoria de este archivo, como se dejo.
        let fichero_filtro = pindesk_replanteo::filtro::archivo(
            &ubicacion.raiz().join("cache"),
            &ruta.to_string_lossy(),
        );
        let guardado_filtro = std::fs::read_to_string(&fichero_filtro).ok();
        e.poner_filtro(
            pindesk_replanteo::filtro::leer(guardado_filtro.as_deref()),
            false,
        );
        Some(Ventana {
            idioma,
            ubicacion: ubicacion.clone(),
            ruta: ruta.to_path_buf(),
            nombre: nombre.to_string(),
            t: Catalogo::nuevo(idioma),
            e,
            visto: modificado(&fichero),
            fichero,
            viaja,
            ultimo_mirado: Instant::now(),
            zonas: Vec::new(),
            raton: (0.0, 0.0),
            encima: None,
            pulsado: None,
            arrastre: None,
            desplazado: 0.0,
            alto_lista: 0.0,
            buscando: None,
            menu: None,
            eleccion: None,
            form: None,
            aviso: None,
            pantalla_completa: false,
            pide_pantalla_completa: false,
            paleta: paleta_del_visor(),
            fin: false,
            plano: Caja::nueva(0.0, 0.0, 1.0, 1.0),
            escala: 1.0,
            lista: Caja::nueva(0.0, 0.0, 1.0, 1.0),
            perfil_caja: Caja::nueva(0.0, 0.0, 0.0, 0.0),
            lienzo: Caja::nueva(0.0, 0.0, 0.0, 0.0),
            desplazado_resumen: 0.0,
            alto_resumen: 0.0,
            arrastre_perfil: None,
            pedido_png: None,
            hwnd: 0,
            satelite: false,
            velo: true,
            capa: None,
            satelite_al_elegir: false,
            cajas_encima: Vec::new(),
            en_pantalla_3d: Vec::new(),
            rueda: (0.0, 0.0),
            girando_rueda: false,
            inicio_arrastre: (0.0, 0.0),
            mover_3d: false,
            desplazado_leyenda: 0.0,
            alto_leyenda: 0.0,
            fichero_filtro,
            zona_auto: None,
            donde_pc: None,
            pidiendo_ubicacion: None,
            racha: Default::default(),
        })
    }

    fn con(&self, clave: &str, vars: &[(&str, String)]) -> String {
        let mut a = fluent_bundle::FluentArgs::new();
        for (k, v) in vars {
            a.set(*k, v.clone());
        }
        self.t.t_args(clave, &a)
    }

    fn avisar(&mut self, texto: String) {
        self.aviso = Some(Aviso {
            texto,
            desde: Instant::now(),
        });
    }

    /// Lo cambiado aqui, al disco (juntado con lo que haya: puede haber
    /// llegado algo de otro aparato).
    fn guardar_si_hace_falta(&mut self) {
        if self.e.filtro_por_guardar {
            self.e.filtro_por_guardar = false;
            self.guardar_filtro();
        }
        if !self.e.por_guardar {
            return;
        }
        self.e.por_guardar = false;
        match avance::guardar(&self.fichero, &self.e.avance) {
            Ok(junto) => {
                tracing::debug!(viaja = self.viaja, "replanteo: avance guardado");
                self.e.al_llegar(&junto);
                self.visto = modificado(&self.fichero);
            }
            Err(x) => {
                tracing::warn!(?x, fichero = %self.fichero.display(), "replanteo: no se guardo");
                let m = self.con("replanteo-no-se-guardo", &[("motivo", x.to_string())]);
                self.avisar(m);
            }
        }
    }

    /// El filtro por categoria, a su fichero (sin filtro, fuera).
    fn guardar_filtro(&self) {
        let f = &self.fichero_filtro;
        let hecho = match pindesk_replanteo::filtro::escribir(&self.e.filtro_categorias) {
            Some(t) => f
                .parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::write(f, t)),
            None => match std::fs::remove_file(f) {
                Err(x) if x.kind() == std::io::ErrorKind::NotFound => Ok(()),
                r => r,
            },
        };
        if let Err(x) = hecho {
            tracing::debug!(?x, fichero = %f.display(), "replanteo: no se guardo el filtro");
        }
    }

    /// Lo que llego de otro aparato mientras esta abierta (se mira cada
    /// poco si el fichero del avance cambio).
    fn mirar_lo_que_llega(&mut self) -> bool {
        if self.ultimo_mirado.elapsed() < Duration::from_millis(2500) {
            return false;
        }
        self.ultimo_mirado = Instant::now();
        let ahora = modificado(&self.fichero);
        if ahora == self.visto {
            return false;
        }
        self.visto = ahora;
        let leido = avance::leer(&self.fichero);
        self.e.al_llegar(&leido)
    }

    fn zona_en(&self, p: (f32, f32)) -> Option<Zona> {
        self.zonas
            .iter()
            .rev()
            .find(|(_, c)| c.contiene(p))
            .map(|(z, _)| *z)
    }
}

fn modificado(f: &Path) -> Option<SystemTime> {
    std::fs::metadata(f).and_then(|m| m.modified()).ok()
}

/// Las medidas de la ventana (logicas, por la escala).
const ANCHO: f32 = 1240.0;
const ALTO: f32 = 800.0;

fn abrir_ventana(recursos: &Recursos, st: &mut Ventana) -> Result<()> {
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let padre = pindesk_shell::overlay::rect_si_se_ve(pindesk_shell::overlay::ventana_delante());
    let centro = padre
        .map(|r| Punto {
            x: r.x + r.ancho as i32 / 2,
            y: r.y + r.alto as i32 / 2,
        })
        .unwrap_or_else(pindesk_shell::overlay::raton_en_pantalla);
    let monitor = monitores
        .monitor_en(centro)
        .or_else(|| monitores.principal())
        .cloned()
        .context("sin monitor")?;
    let mut escala = monitor.escala_por_cien as f32 / 100.0;
    let area = monitor.area_trabajo;
    let w = ((ANCHO * escala) as u32).min(area.ancho * 95 / 100);
    let h = ((ALTO * escala) as u32).min(area.alto * 95 / 100);
    let (x, y) = pindesk_ui::pedir_clave::colocar(padre, area, w, h);
    // **La ventana de todos los visores** (`lector_pin`, nov-2026, el dueño:
    // «uniformiza su visualizador con todos los demas»): sin marco, la barra
    // fuera con el asa, el tipo y el nombre, luna/sol, pantalla completa, el
    // pin y cerrar; se estira por los bordes y nace sin fijar.
    let ext = pindesk_docs::extension(&st.nombre);
    let mut pin = PinLector::nuevo(
        pindesk_geom::Rect {
            x,
            y,
            ancho: w,
            alto: h,
        },
        escala,
    )
    .con_extension(if ext.is_empty() { "csv" } else { &ext })
    .con_minimo((640.0 * escala) as u32, (420.0 * escala) as u32);
    let mut marco = pin.area;
    let mut ventana = VentanaOverlay::nueva_normal(marco, &st.nombre).context("sin ventana")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(
        &motor,
        &recursos.d3d(),
        ventana.handle(),
        marco.ancho,
        marco.alto,
    )
    .context("sin superficie")?;
    ventana.redondear_esquinas();
    ventana.mostrar();
    ventana.enfocar();
    pin.al_nacer(&ventana);
    // Llevada a otro monitor, con la escala de Windows de ese monitor.
    pin.seguir_dpi(&ventana);
    // `Ctrl` + arrastrar: el fichero de puntos tal cual.
    crate::arrastrar_original::apuntar(ventana.handle(), &st.ruta);
    pin.crear_barra(&motor, &recursos.d3d(), &ventana);
    pin.poner_pistas(pistas_del_pin(st));
    let nombre_de_la_barra = crate::lector_pin::nombre_limpio(&st.nombre);
    let hwnd = ventana.handle();
    st.hwnd = hwnd.0 as isize;
    // Los dos dedos y el pellizco del panel tactil, por su lado (como en el
    // editor); lo que siga llegando como rueda lo decide
    // `pindesk_ui::rueda_del_visor`, la misma regla del visor de planos.
    ventana.pedir_gestos_tactiles();
    let mut pintar = true;
    // El doble clic en el plano (ver todo, como en los otros visores).
    let mut ultimo_clic: Option<(Instant, (f32, f32))> = None;
    loop {
        pindesk_shell::overlay::bombear_pendientes();
        let mut cambio_de_tamano = false;
        for (hv, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if pin.es_de_la_barra(hv) {
                let (accion, _) = pin.evento_barra(&ev, &mut ventana);
                match accion {
                    Some(AccionPin::PantallaCompleta) => {
                        pin.alternar_pantalla_completa(&mut ventana)
                    }
                    Some(AccionPin::Fijar) => pin.alternar_fijado(&ventana),
                    Some(AccionPin::Cerrar) => st.fin = true,
                    Some(AccionPin::Propio(id)) => {
                        pulsado_en_el_pin(st, id, marco.ancho as f32);
                        ventana.enfocar();
                    }
                    _ => {}
                }
                pintar = true;
                continue;
            }
            if hv != ventana.handle() {
                continue;
            }
            // Estirar por los bordes es del pin.
            let r = pin.evento_ventana(&ev, &mut ventana);
            if r.consumido {
                cambio_de_tamano |= r.cambio;
                continue;
            }
            // Mover el raton sin arrastrar solo repinta si cambia lo que hay
            // debajo (antes cada movimiento repintaba el plano entero).
            let antes = (st.encima, st.e.version);
            let mover_raton = matches!(ev, EventoOverlay::RatonMovido(_));
            if !mover_raton {
                pintar = true;
            }
            let local = |q: Punto| ((q.x - marco.x) as f32, (q.y - marco.y) as f32);
            match ev {
                EventoOverlay::Cerrar => {
                    if recursos.perdido().is_some() {
                        return Ok(());
                    }
                    st.fin = true;
                }
                EventoOverlay::RatonMovido(q) => {
                    st.raton = local(q);
                    raton_movido(st);
                    if (st.encima, st.e.version) != antes
                        || st.arrastre.is_some()
                        || st.arrastre_perfil.is_some()
                        || st.girando_rueda
                        || (st.e.trazando_seccion && st.e.inicio_de_seccion.is_some())
                    {
                        pintar = true;
                    }
                    ventana.poner_cursor(
                        if st.arrastre.is_some_and(|(_, m)| m)
                            || st.arrastre_perfil.is_some_and(|(_, m)| m)
                        {
                            FormaCursorWin::Mover
                        } else {
                            FormaCursorWin::Flecha
                        },
                    );
                }
                EventoOverlay::BotonPulsado(q) => {
                    st.raton = local(q);
                    st.pulsado = st.zona_en(st.raton);
                    // El segundo clic seguido en el mismo sitio del plano.
                    let doble = st.pulsado == Some(Zona::Plano)
                        && ultimo_clic.is_some_and(|(t, (x, y))| {
                            t.elapsed() < DOBLE_CLIC
                                && (x - st.raton.0).abs() <= 6.0 * escala
                                && (y - st.raton.1).abs() <= 6.0 * escala
                        });
                    ultimo_clic = (st.pulsado == Some(Zona::Plano) && !doble)
                        .then(|| (Instant::now(), st.raton));
                    if doble && doble_clic_en_el_plano(st) {
                        st.pulsado = None;
                        continue;
                    }
                    st.inicio_arrastre = st.raton;
                    st.mover_3d = false;
                    if st.pulsado == Some(Zona::Visor(visor::EnVisor::Rueda)) {
                        st.girando_rueda = true;
                        ventana.capturar_raton();
                    } else if st.pulsado == Some(Zona::Plano) {
                        st.arrastre = Some((st.raton, false));
                        ventana.capturar_raton();
                    } else if st.pulsado == Some(Zona::Lienzo) {
                        st.arrastre_perfil = Some((st.raton, false));
                        ventana.capturar_raton();
                    }
                }
                // El derecho en una fila de la leyenda: solo esa categoria.
                EventoOverlay::BotonDerechoPulsado(q) => {
                    st.raton = local(q);
                    if let Some(Zona::Visor(visor::EnVisor::Categoria(i))) = st.zona_en(st.raton)
                        && let Some(k) = st.e.categorias().get(i).cloned()
                    {
                        st.e.solo_categoria(&k);
                    }
                }
                EventoOverlay::BotonCentralPulsado(q) => {
                    st.raton = local(q);
                    if st.zona_en(st.raton) == Some(Zona::Plano) {
                        st.arrastre = Some((st.raton, true));
                        st.mover_3d = true;
                        ventana.capturar_raton();
                    }
                }
                EventoOverlay::BotonCentralSoltado(_) => {
                    st.arrastre = None;
                    ventana.soltar_raton();
                }
                EventoOverlay::BotonSoltado(q) => {
                    st.raton = local(q);
                    ventana.soltar_raton();
                    st.girando_rueda = false;
                    let movido = st.arrastre.take().is_some_and(|(_, m)| m)
                        | st.arrastre_perfil.take().is_some_and(|(_, m)| m);
                    // Trazando la seccion, arrastrar la traza (Android 0.256).
                    if movido && st.e.trazando_seccion && st.e.vista == Vista::Plano {
                        let a = pintar::en_el_plano(st, st.inicio_arrastre);
                        let b = pintar::en_el_plano(st, st.raton);
                        let (e0, n0) = st.e.encuadre.a_terreno(a.0, a.1);
                        let (e1, n1) = st.e.encuadre.a_terreno(b.0, b.1);
                        st.e.poner_seccion(e0, n0, e1, n1);
                    }
                    let z = st.zona_en(st.raton);
                    if let Some(p) = st.pulsado.take().filter(|p| Some(*p) == z)
                        && !movido
                    {
                        pulsar(st, p, hwnd);
                    }
                }
                EventoOverlay::Rueda(delta) => rueda(st, delta as f32 / 120.0, false),
                EventoOverlay::RuedaHorizontal(delta) => rueda(st, delta as f32 / 120.0, true),
                EventoOverlay::RuedaFina(r) => rueda_fina(st, r),
                EventoOverlay::DeslizTactil(d) => desliz(st, d.dx(), d.dy()),
                EventoOverlay::PellizcoTactil(p) => {
                    let en = local(p.en);
                    pellizco(st, f64::from(p.factor()), en);
                }
                EventoOverlay::Tecla {
                    vk,
                    shift,
                    ctrl,
                    alt: false,
                } => tecla(st, vk, shift, ctrl, hwnd),
                EventoOverlay::Caracter(c) => caracter(st, c),
                _ => {}
            }
        }
        if std::mem::take(&mut st.pide_pantalla_completa) {
            pin.alternar_pantalla_completa(&mut ventana);
        }
        if st.fin {
            break;
        }
        // Movida o estirada (por su borde, AltSnap, Win+flecha o pantalla
        // completa): el pin la sigue y lo de dentro se encuadra de nuevo.
        pin.seguir_ventana(&mut ventana);
        // Otro monitor, otra escala (8-dic-2026): todo se pinta a la suya.
        if (pin.escala() - escala).abs() > f32::EPSILON {
            escala = pin.escala();
            st.e.encuadre.listo = false;
            pintar = true;
        }
        st.pantalla_completa = pin.pantalla_completa;
        if pin.area != marco || cambio_de_tamano {
            if (pin.area.ancho, pin.area.alto) != (marco.ancho, marco.alto) {
                let _ = superficie.redimensionar(pin.area.ancho, pin.area.alto);
                st.e.encuadre.listo = false;
            }
            marco = pin.area;
            pintar = true;
        }
        if pin.actualizar(&motor, &nombre_de_la_barra, &botones_del_pin(st)) {
            pintar = true;
        }
        if llego_la_ubicacion(st) {
            pintar = true;
        }
        // La imagen del perfil pedida: aqui, que esta la GPU.
        if let Some(destino) = st.pedido_png.take() {
            let m = match perfil::png(recursos, st)
                .ok_or_else(|| st.t.t("perfil-sin-puntos"))
                .and_then(|b| std::fs::write(&destino, b).map_err(|x| x.to_string()))
            {
                Ok(()) => st.con(
                    "replanteo-guardado",
                    &[("ruta", destino.display().to_string())],
                ),
                Err(x) => st.con("replanteo-no-se-guardo", &[("motivo", x)]),
            };
            st.avisar(m);
            pintar = true;
        }
        st.guardar_si_hace_falta();
        if st.mirar_lo_que_llega() {
            pintar = true;
        }
        if st
            .aviso
            .as_ref()
            .is_some_and(|a| a.desde.elapsed() > Duration::from_secs(6))
        {
            st.aviso = None;
            pintar = true;
        }
        let pal = paleta_del_visor();
        if pal != st.paleta {
            st.paleta = pal;
            pintar = true;
        }
        if pintar {
            if let Ok(destino) = superficie.empezar(&motor) {
                let tam = (marco.ancho as f32, marco.alto as f32);
                let _ = motor.dibujar(&destino, |g: &Pintor| pintar::todo(g, st, tam, escala));
                let _ = superficie.presentar();
            }
            pintar = false;
        }
        // La rayita de un campo parpadea; lo demas espera a que pase algo
        // (las teselas que llegan despiertan la ventana).
        let escribiendo = st.form.is_some() || st.buscando.is_some() || st.eleccion.is_some();
        if st.satelite
            && st
                .capa
                .as_ref()
                .is_some_and(crate::satelite::Capa::pendientes)
        {
            pintar = true;
        }
        // La barra del pin sale y se va con el raton: mientras, mas a menudo.
        let espera = if pin.quiere_reloj() {
            100
        } else if escribiendo {
            530
        } else {
            1000
        };
        pindesk_shell::overlay::esperar_eventos(Some(espera));
        if escribiendo {
            pintar = true;
        }
    }
    Ok(())
}

// ------------------------------------------------------------ el raton

fn raton_movido(st: &mut Ventana) {
    if st.girando_rueda {
        visor::pulsar(st, visor::EnVisor::Rueda);
        return;
    }
    // Las otras vistas (Android 0.256): el 3D gira (o se mueve con el boton
    // central) y el perfil se mueve; trazando la seccion no se mueve nada.
    if let Some((desde, movido)) = st.arrastre
        && (st.e.vista != Vista::Plano || st.e.trazando_seccion)
    {
        let (dx, dy) = (st.raton.0 - desde.0, st.raton.1 - desde.1);
        if movido || dx.abs() + dy.abs() > 4.0 {
            match st.e.vista {
                Vista::TresD if st.mover_3d => st.e.camara = st.e.camara.movida(dx, dy),
                Vista::TresD => st.e.camara = st.e.camara.girada(dx, dy),
                Vista::Perfil => st.e.encuadre_corte.mover(dx, dy),
                Vista::Plano => {}
            }
            st.e.version += 1;
            st.arrastre = Some((st.raton, true));
        }
        return;
    }
    if let Some((desde, movido)) = st.arrastre_perfil {
        let (dx, dy) = (st.raton.0 - desde.0, st.raton.1 - desde.1);
        if movido || dx.abs() + dy.abs() > 4.0 {
            st.e.encuadre_perfil.mover(dx, dy);
            st.e.version += 1;
            st.arrastre_perfil = Some((st.raton, true));
        }
        return;
    }
    if let Some((desde, movido)) = st.arrastre {
        let (dx, dy) = (st.raton.0 - desde.0, st.raton.1 - desde.1);
        if movido || dx.abs() + dy.abs() > 4.0 {
            st.e.encuadre.mover(dx, dy);
            st.e.version += 1;
            st.arrastre = Some((st.raton, true));
        }
        return;
    }
    st.encima = st.zona_en(st.raton);
}

fn rueda(st: &mut Ventana, pasos: f32, de_lado: bool) {
    // Sobre la lista o la ventanita de elegir, la recorre; sobre el plano,
    // acerca y aleja donde esta el raton.
    match st.zona_en(st.raton) {
        Some(Zona::Plano) if st.e.vista == Vista::TresD => {
            st.e.camara = st.e.camara.acercada(1.2f64.powf(f64::from(pasos)));
            st.e.version += 1;
        }
        Some(Zona::Plano) if st.e.vista == Vista::Perfil => {
            let (x, y) = (st.raton.0 - st.plano.x, st.raton.1 - st.plano.y);
            st.e.encuadre_corte.acercar(1.2f32.powf(pasos), x, y);
            st.e.version += 1;
        }
        Some(Zona::Visor(visor::EnVisor::Leyenda | visor::EnVisor::Categoria(_))) => {
            st.desplazado_leyenda =
                (st.desplazado_leyenda - pasos * 40.0).clamp(0.0, st.alto_leyenda.max(0.0));
        }
        Some(Zona::Plano) if !de_lado => {
            let foco = pintar::en_el_plano(st, st.raton);
            st.e.encuadre.acercar(1.2f64.powf(f64::from(pasos)), foco);
            st.e.version += 1;
        }
        Some(Zona::Plano) => {
            st.e.encuadre.mover(-pasos * 60.0, 0.0);
            st.e.version += 1;
        }
        Some(Zona::Lienzo) if !de_lado => {
            let (x, y) = (st.raton.0 - st.lienzo.x, st.raton.1 - st.lienzo.y);
            st.e.encuadre_perfil.acercar(1.2f32.powf(pasos), x, y);
            st.e.version += 1;
        }
        Some(Zona::Lienzo) => {
            st.e.encuadre_perfil.mover(-pasos * 60.0, 0.0);
            st.e.version += 1;
        }
        Some(Zona::ResumenPerfil | Zona::Perfil(EnPerfil::Tramo(_))) => {
            st.desplazado_resumen =
                (st.desplazado_resumen - pasos * 60.0).clamp(0.0, st.alto_resumen.max(0.0));
        }
        Some(
            Zona::Eleccion(_) | Zona::ElegirBuscar | Zona::CodigoUnir(_) | Zona::CodigoCerrar(_),
        ) => {
            if let Some(el) = st.eleccion.as_mut() {
                el.desplazado = (el.desplazado - pasos * 80.0).max(0.0);
            }
        }
        Some(Zona::Fila(_) | Zona::Circulo(_) | Zona::BorrarLinea(_) | Zona::PerfilLinea(_))
        | None => {
            st.desplazado = (st.desplazado - pasos * 90.0).clamp(0.0, st.alto_lista.max(0.0));
        }
        _ => {}
    }
}

/// Si en `p` hay una vista que se mueve y se acerca (el plano, el 3D, el
/// perfil por la seccion o el dibujo del perfil).
fn en_una_vista(st: &Ventana, p: (f32, f32)) -> bool {
    matches!(st.zona_en(p), Some(Zona::Plano | Zona::Lienzo))
}

/// **La rueda de una ventana con gestos tactiles** (`RuedaFina`): sobre una
/// vista, la regla de los visores (`pindesk_ui::rueda_del_visor`: dos dedos
/// mueven, Ctrl o el pellizco y la muesca del raton acercan); sobre una
/// lista, la recorre como siempre.
fn rueda_fina(st: &mut Ventana, r: pindesk_shell::gestos_tactiles::RuedaCruda) {
    use pindesk_ui::rueda_del_visor::Gesto;
    if r.delta == 0 {
        return;
    }
    if !en_una_vista(st, st.raton) {
        rueda(st, r.delta as f32 / 120.0, r.horizontal);
        return;
    }
    match st.racha.gesto(r.ms, r.delta, r.horizontal, r.ctrl, r.shift) {
        Gesto::Acercar(d) => rueda(st, d as f32 / 120.0, false),
        Gesto::Mover(dx, dy) => mover_la_vista(st, dx as f32, dy as f32),
    }
}

/// **Dos dedos en el panel tactil** (DirectManipulation): sobre una vista,
/// la mueven en la direccion de los dedos; sobre una lista, la recorren.
fn desliz(st: &mut Ventana, dx: f32, dy: f32) {
    if en_una_vista(st, st.raton) {
        mover_la_vista(st, dx, dy);
    } else {
        rueda(st, dy / 90.0, false);
    }
}

/// Mueve lo que se ve en la vista de ahora (lo de dentro sigue a los dedos).
fn mover_la_vista(st: &mut Ventana, dx: f32, dy: f32) {
    if st.zona_en(st.raton) == Some(Zona::Lienzo) {
        st.e.encuadre_perfil.mover(dx, dy);
    } else {
        match st.e.vista {
            Vista::Plano => st.e.encuadre.mover(dx, dy),
            Vista::TresD => st.e.camara = st.e.camara.movida(dx, dy),
            Vista::Perfil => st.e.encuadre_corte.mover(dx, dy),
        }
    }
    st.e.version += 1;
}

/// **El pellizco**: acerca `factor` veces dejando quieto `en` (el cursor).
fn pellizco(st: &mut Ventana, factor: f64, en: (f32, f32)) {
    if !factor.is_finite() || factor <= 0.0 || !en_una_vista(st, en) {
        return;
    }
    if st.zona_en(en) == Some(Zona::Lienzo) {
        let (x, y) = (en.0 - st.lienzo.x, en.1 - st.lienzo.y);
        st.e.encuadre_perfil.acercar(factor as f32, x, y);
    } else {
        match st.e.vista {
            Vista::Plano => {
                let foco = pintar::en_el_plano(st, en);
                st.e.encuadre.acercar(factor, foco);
            }
            Vista::TresD => st.e.camara = st.e.camara.acercada(factor),
            Vista::Perfil => {
                let (x, y) = (en.0 - st.plano.x, en.1 - st.plano.y);
                st.e.encuadre_corte.acercar(factor as f32, x, y);
            }
        }
    }
    st.e.version += 1;
}

/// **Lo pulsado.**
fn pulsar(st: &mut Ventana, z: Zona, hwnd: windows::Win32::Foundation::HWND) {
    // Con un menu abierto, lo que no es suyo lo cierra.
    if st.menu.is_some() && !matches!(z, Zona::Opcion(_)) {
        st.menu = None;
        if z == Zona::Fondo {
            return;
        }
    }
    match z {
        Zona::Ejes => cambiar_ejes(st),
        Zona::Filtro(f) => {
            st.e.filtro = f;
            st.desplazado = 0.0;
        }
        Zona::Buscar => {
            let mut c = edicion::Campo::con(&st.e.buscar);
            c.elegir_todo();
            st.buscando = Some(c);
        }
        Zona::Fila(i) => {
            st.buscando = None;
            // Lo que el filtro por categoria deja fuera no se elige.
            let n =
                st.e.de_la_lista()
                    .get(i)
                    .filter(|p| st.e.se_ve(p))
                    .map(|p| p.nombre.clone());
            if let Some(n) = n {
                elegir(st, &n);
            }
        }
        Zona::Circulo(i) => {
            let n = st.e.de_la_lista().get(i).map(|p| p.nombre.clone());
            if let Some(n) = n {
                st.e.alternar(&n);
            }
        }
        Zona::BorrarLinea(i) => {
            let id =
                st.e.lineas()
                    .get(i)
                    .filter(|l| l.codigo.is_none())
                    .map(|l| l.id.clone());
            match id {
                Some(id) => st.e.borrar_linea(&id),
                // Una de codigo se quita quitando su codigo.
                None => {
                    if let Some(c) = st.e.lineas().get(i).and_then(|l| l.codigo.clone()) {
                        st.e.poner_por_codigo(&c, false, false);
                    }
                }
            }
        }
        Zona::Ficha(f) => ficha(st, f),
        Zona::Visor(v) => visor::pulsar(st, v),
        Zona::Plano if st.e.vista == Vista::TresD => visor::clic_en_3d(st),
        Zona::Plano if st.e.vista == Vista::Perfil => visor::clic_en_corte(st),
        Zona::Plano if st.e.trazando_seccion => {
            let (x, y) = pintar::en_el_plano(st, st.raton);
            let (e0, n0) = st.e.encuadre.a_terreno(x, y);
            st.e.tocar_seccion(e0, n0);
        }
        Zona::Plano if st.e.midiendo => {
            let (x, y) = pintar::en_el_plano(st, st.raton);
            // Lo atenuado por el filtro por categoria no se mide.
            let p =
                st.e.cercano_que_se_ve(x, y, 18.0 * pintar::escala_de(st))
                    .cloned();
            visor::elegir_o_medir(st, p);
        }
        Zona::Plano => {
            let (x, y) = pintar::en_el_plano(st, st.raton);
            let tocado =
                st.e.cercano_que_se_ve(x, y, 14.0 * pintar::escala_de(st))
                    .cloned();
            let n = tocado.as_ref().map(|p| p.nombre.clone());
            // Sin punto cerca (y sin trazar ni elegir): la linea que pasa
            // por ahi, con su ficha.
            if n.is_none() && st.e.trazando.is_none() && st.e.eligiendo.is_none() {
                let lineas: Vec<_> =
                    st.e.lineas()
                        .iter()
                        .filter(|l| st.e.se_ve_linea(l))
                        .cloned()
                        .collect();
                let l =
                    st.e.encuadre
                        .linea_cercana(&lineas, x, y, 10.0 * pintar::escala_de(st))
                        .map(|l| l.id.clone());
                if l.is_some() {
                    st.e.elegir_linea(l);
                    return;
                }
            }
            // El tocado, con su linea: dos con el mismo nombre se distinguen.
            match &tocado {
                Some(p) => st.e.tocar_punto(Some(p)),
                None => st.e.tocar(None),
            }
        }
        Zona::Lienzo => {
            let (x, y) = (st.raton.0 - st.lienzo.x, st.raton.1 - st.lienzo.y);
            let n = st.e.perfil_actual().and_then(|p| {
                st.e.encuadre_perfil
                    .cercano(&p, x, y, 20.0 * pintar::escala_de(st))
                    .map(|v| v.punto.nombre.clone())
            });
            match n {
                Some(n) => elegir(st, &n),
                None => {
                    st.e.elegido = None;
                    st.e.version += 1;
                }
            }
        }
        Zona::ResumenPerfil => {}
        Zona::Perfil(p) => en_perfil(st, p),
        Zona::Elegir(x) => match x {
            EnElegir::Deshacer => st.e.deshacer_elegido(),
            EnElegir::Cancelar => st.e.cancelar_elegir(),
            EnElegir::DeEstos => {
                st.e.perfil_de_los_elegidos();
            }
        },
        Zona::FichaLinea(x) => match x {
            EnFichaLinea::VerPerfil => {
                if let Some(id) = st.e.linea_elegida.clone() {
                    st.e.ver_perfil(Fuente::DeLinea(id));
                }
            }
            EnFichaLinea::Cerrar => st.e.elegir_linea(None),
        },
        Zona::PerfilLinea(i) => {
            let id = st.e.lineas().get(i).map(|l| l.id.clone());
            if let Some(id) = id {
                st.e.ver_perfil(Fuente::DeLinea(id));
            }
        }
        Zona::Linea(l) => match l {
            EnLinea::Deshacer => st.e.deshacer_en_linea(),
            EnLinea::Cerrar => st.e.terminar_linea(true),
            EnLinea::Terminar => st.e.terminar_linea(false),
        },
        Zona::Fondo => {
            st.eleccion = None;
        }
        Zona::Opcion(i) => {
            let o = st.menu.take().and_then(|m| m.opciones.get(i).map(|o| o.1));
            if let Some(o) = o {
                orden(st, o, hwnd);
            }
        }
        Zona::ElegirBuscar => {}
        Zona::Eleccion(i) => {
            let v = st
                .eleccion
                .as_ref()
                .and_then(|el| filtradas(el).get(i).map(|o| o.1.clone()));
            if let Some(v) = v {
                st.eleccion = None;
                elegido(st, v);
            }
        }
        Zona::CodigoUnir(i) | Zona::CodigoCerrar(i) => {
            let codigos = st.e.codigos();
            if let Some(c) = codigos.get(i) {
                let puesto =
                    st.e.avance
                        .ajustes
                        .as_ref()
                        .and_then(|a| a.por_codigo.get(c).copied());
                match z {
                    Zona::CodigoUnir(_) => {
                        st.e.poner_por_codigo(c, puesto.is_none(), puesto == Some(true))
                    }
                    _ => st.e.poner_por_codigo(c, true, puesto != Some(true)),
                }
            }
        }
        Zona::Form(f) => form_pulsado(st, f),
        Zona::Nada => {}
    }
}

/// Lo del panel del perfil.
fn en_perfil(st: &mut Ventana, p: EnPerfil) {
    match p {
        EnPerfil::Cerrar => st.e.cerrar_perfil(),
        EnPerfil::Invertir => st.e.invertir_perfil(),
        EnPerfil::Exag(i) => {
            let v = pindesk_replanteo::perfil::EXAGERACIONES
                .get(i)
                .copied()
                .unwrap_or(pindesk_replanteo::perfil::AUTO);
            st.e.poner_exageracion(v);
        }
        EnPerfil::Tramo(i) => {
            let n =
                st.e.perfil_actual()
                    .and_then(|p| p.tramos.get(i).map(|t| t.hasta.punto.nombre.clone()));
            if let Some(n) = n {
                elegir(st, &n);
            }
        }
        EnPerfil::Mas => {
            let ancla = st
                .zonas
                .iter()
                .find(|(z, _)| *z == Zona::Perfil(EnPerfil::Mas))
                .map(|(_, c)| *c)
                .unwrap_or(Caja::nueva(0.0, 0.0, 0.0, 0.0));
            let opciones = vec![
                (st.t.t("perfil-exportar-png"), Orden::PerfilPng),
                (st.t.t("perfil-exportar-csv"), Orden::PerfilCsv),
                (st.t.t("perfil-umbrales"), Orden::PerfilUmbrales),
            ];
            st.menu = Some(Menu { ancla, opciones });
        }
    }
}

fn elegir(st: &mut Ventana, nombre: &str) {
    st.e.elegido = Some(nombre.to_string());
    if let Some(p) = st.e.punto(nombre).cloned() {
        // Si se sale del plano, se trae al centro.
        let (x, y) = st.e.encuadre.de_punto(&p);
        let (w, h) = (st.e.encuadre.ancho, st.e.encuadre.alto);
        if x < 0.0 || y < 0.0 || x > w || y > h {
            st.e.encuadre.centrar_en(&p);
        }
    }
    st.e.version += 1;
}

fn cambiar_ejes(st: &mut Ventana) {
    st.e.cambiar_ejes();
    let m = st.con(
        "replanteo-ejes-cambiados",
        &[("orden", st.e.leido.formato.boton().to_string())],
    );
    st.avisar(m);
}

/// Los botones de la barra del pin, con lo que esta encendido.
fn botones_del_pin(st: &Ventana) -> Vec<BotonLector> {
    use pindesk_render::icono::material as m;
    use pindesk_replanteo::estado::Rotulo;
    let b = |id, icono, encendido| BotonLector {
        id,
        icono,
        encendido,
    };
    vec![
        b(del_pin::ENCUADRAR, &m::ZOOM_OUT_MAP, false),
        b(
            del_pin::ETIQUETAS,
            &m::TEXT_FIELDS,
            st.e.rotulo != Rotulo::Nombre,
        ),
        b(del_pin::MEDIR, &m::STRAIGHTEN, st.e.midiendo),
        b(del_pin::SATELITE, &m::SATELLITE_ALT, st.satelite),
        b(
            del_pin::LEYENDA,
            &m::PALETTE,
            st.e.leyenda_visible == Some(true),
        ),
        b(del_pin::MAS, &m::MORE_VERT, st.menu.is_some()),
    ]
}

/// El globo de cada boton de la barra del pin.
fn pistas_del_pin(st: &Ventana) -> Vec<(u8, String)> {
    vec![
        (del_pin::ENCUADRAR, st.t.t("replanteo-encuadrar")),
        (del_pin::ETIQUETAS, st.t.t("replanteo-etiquetas")),
        (del_pin::MEDIR, st.t.t("puntos-medir")),
        (del_pin::SATELITE, st.t.t("satelite-boton")),
        (del_pin::LEYENDA, st.t.t("puntos-leyenda")),
        (del_pin::MAS, st.t.t("replanteo-mas")),
    ]
}

/// **Lo pulsado en la barra del pin.** `ancho`: el de la ventana (el ⋮ se
/// abre arriba a la derecha).
fn pulsado_en_el_pin(st: &mut Ventana, id: u8, ancho: f32) {
    use pindesk_replanteo::estado::Rotulo;
    match id {
        del_pin::ENCUADRAR => ver_todo(st),
        del_pin::ETIQUETAS => {
            st.e.rotulo = st.e.rotulo.siguiente();
            st.e.version += 1;
            let clave = match st.e.rotulo {
                Rotulo::Nombre => "puntos-etiquetas-nombre",
                Rotulo::Codigo => "puntos-etiquetas-codigo",
                Rotulo::Todo => "puntos-etiquetas-todo",
                Rotulo::Ninguna => "puntos-etiquetas-ninguna",
            };
            let t = st.t.t(clave);
            st.avisar(t);
        }
        del_pin::MEDIR => st.e.alternar_medir(),
        del_pin::SATELITE => {
            visor::alternar_satelite(st);
            if st.satelite && st.e.vista != Vista::Plano {
                st.e.poner_vista(Vista::Plano);
            }
        }
        del_pin::LEYENDA => {
            st.e.leyenda_visible = Some(st.e.leyenda_visible != Some(true));
            st.e.version += 1;
        }
        del_pin::MAS if st.menu.is_some() => st.menu = None,
        del_pin::MAS => abrir_menu(st, ancho),
        _ => {}
    }
}

/// **El ⋮** (el `MenuDeLaPastilla` de Android): lo de vez en cuando.
fn abrir_menu(st: &mut Ventana, ancho: f32) {
    let e = st.escala;
    let ancla = Caja::nueva(ancho - 8.0 * e, 0.0, 0.0, 0.0);
    let t = &st.t;
    let mut opciones = vec![
        (t.t("replanteo-anadir-punto"), Orden::Punto),
        (t.t("levantamiento-importar"), Orden::Importar),
        (t.t("replanteo-unir"), Orden::Unir),
    ];
    if st.e.deshacibles() > 0 {
        opciones.push((t.t("levantamiento-deshacer"), Orden::Deshacer));
    }
    opciones.push((t.t("replanteo-exportar-varios"), Orden::Exportar));
    opciones.push((
        format!(
            "{} · {}",
            t.t("replanteo-intercambiar-ejes"),
            st.e.leido.formato.boton()
        ),
        Orden::Ejes,
    ));
    let zona = t.t("civil-zona");
    let sistema = sistema(st)
        .map(|s| s.nombre(&zona))
        .unwrap_or_else(|| t.t("civil-sin-sistema"));
    opciones.push((
        format!("{} · {sistema}", t.t("civil-sistema")),
        Orden::Sistema,
    ));
    opciones.push((t.t("replanteo-como-tabla"), Orden::ComoTabla));
    if pindesk_bim::es_de_civil(&st.ruta) {
        opciones.push((t.t("replanteo-en-3d"), Orden::En3d));
    }
    st.menu = Some(Menu { ancla, opciones });
}

fn orden(st: &mut Ventana, o: Orden, hwnd: windows::Win32::Foundation::HWND) {
    match o {
        Orden::Punto => abrir_form(st, None),
        Orden::Importar => importar(st),
        Orden::Unir => abrir_eleccion(st, QueSeElige::Unir),
        Orden::Deshacer => deshacer(st),
        Orden::Exportar => abrir_eleccion(st, QueSeElige::Exportar),
        Orden::Ejes => cambiar_ejes(st),
        Orden::Sistema => abrir_eleccion(st, QueSeElige::Sistema),
        Orden::ComoTabla => {
            if let Err(x) = pindesk_shell::abrir::abrir(&st.ruta) {
                tracing::warn!(?x, "replanteo: no se pudo abrir como tabla");
            }
        }
        Orden::En3d => crate::modelo_bim::lanzar(st.idioma, st.ubicacion.clone(), &st.ruta),
        Orden::PerfilCsv => {
            if let Some(p) = st.e.perfil_actual() {
                let t = pindesk_replanteo::perfil::csv(
                    &p,
                    st.e.decimales(),
                    &st.t.t("perfil-sin-z"),
                    &st.t.t("perfil-vertical-tramo"),
                );
                let n = perfil::nombre_del_perfil(st);
                exportar(st, hwnd, &format!("{n}.csv"), "CSV", "csv", &t);
            }
        }
        Orden::PerfilPng => {
            let n = perfil::nombre_del_perfil(st);
            if st.e.perfil_actual().is_some() {
                st.pedido_png = pindesk_shell::guardar::pedir_ruta_para(
                    hwnd,
                    &format!("{n}.png"),
                    "PNG",
                    "png",
                );
            }
        }
        Orden::PerfilUmbrales => abrir_eleccion(st, QueSeElige::Umbrales),
    }
}

/// **Exportar** en `f`: el avance en CSV, los puntos en PNEZD (Civil 3D) o
/// PDENZ, o el DXF de los puntos y las lineas.
fn exportar_como(st: &mut Ventana, f: Formato) {
    let hwnd = windows::Win32::Foundation::HWND(st.hwnd as *mut core::ffi::c_void);
    let base = st
        .nombre
        .rsplit_once('.')
        .map(|(b, _)| b.to_string())
        .unwrap_or_else(|| st.nombre.clone());
    match f {
        Formato::Avance => {
            let csv = avance::exportar_csv(
                st.e.puntos(),
                &st.e.avance,
                pindesk_shell::entorno::desfase_local_ms(),
                &st.t.t("replanteo-estado-hecho"),
                &st.t.t("replanteo-estado-falta"),
            );
            exportar(st, hwnd, &format!("{base}-avance.csv"), "CSV", "csv", &csv);
        }
        Formato::Pnezd | Formato::Pdenz => {
            if st.e.puntos().is_empty() {
                let t = st.t.t("levantamiento-nada-que-exportar");
                return st.avisar(t);
            }
            let (orden, sufijo) = if f == Formato::Pnezd {
                (estacion_total::Orden::Pnezd, "PNEZD")
            } else {
                (estacion_total::Orden::Pdenz, "PDENZ")
            };
            let t = estacion_total::exportar(st.e.puntos(), orden);
            exportar(st, hwnd, &format!("{base}-{sufijo}.csv"), "CSV", "csv", &t);
        }
        Formato::Dxf => {
            let t = avance::exportar_dxf(
                st.e.puntos(),
                st.e.lineas(),
                0.25,
                &st.e.perfiles_para_dxf(),
            );
            exportar(st, hwnd, &format!("{base}.dxf"), "DXF", "dxf", &t);
        }
    }
}

/// Empieza a trazar una linea a mano (o la termina si ya se trazaba).
fn alternar_linea(st: &mut Ventana) {
    if st.e.trazando.is_some() {
        st.e.terminar_linea(false);
    } else {
        st.e.empezar_linea();
        let t = st.t.t("levantamiento-toca-puntos");
        st.avisar(t);
    }
}

/// Elige el siguiente que falta (o dice que estan todos).
fn siguiente_que_falta(st: &mut Ventana) {
    if st.e.siguiente().is_none() {
        let t = st.t.t("replanteo-todos-hechos");
        st.avisar(t);
    }
}

/// Empieza a elegir puntos para su perfil.
fn elegir_para_el_perfil(st: &mut Ventana) {
    st.e.empezar_a_elegir();
    let t = st.t.t("perfil-toca-puntos");
    st.avisar(t);
}

/// **Importar puntos de la estacion total** (Android 0.257): GSI-8/16,
/// SDR33, Nikon RAW, JobXML, DXF de puntos o CSV/TXT
/// ([`estacion_total`]). Entran como tomados, de una vez (un solo paso de
/// deshacer), y se dice cuantos y lo que no se entendio.
fn importar(st: &mut Ventana) {
    let rutas = pindesk_shell::elegir::pedir_ficheros(windows::Win32::Foundation::HWND(
        st.hwnd as *mut core::ffi::c_void,
    ));
    let mut avisos = Vec::new();
    for ruta in rutas {
        let leido = std::fs::metadata(&ruta)
            .ok()
            .filter(|m| m.len() <= 64 * 1024 * 1024)
            .and_then(|_| std::fs::read(&ruta).ok())
            .filter(|b| !b.contains(&0))
            .map(|b| estacion_total::leer_bytes(&b));
        let m = match leido {
            None => st.t.t("levantamiento-no-se-pudo-leer"),
            Some(l) if l.puntos.is_empty() => st.t.t("levantamiento-sin-puntos"),
            Some(l) => {
                let r = st.e.anadir_tomados(&l.puntos);
                resumen(st, &l, r)
            }
        };
        avisos.push(m);
    }
    if !avisos.is_empty() {
        st.e.encuadre.listo = false;
        st.guardar_si_hace_falta();
        st.avisar(avisos.join(" — "));
    }
}

/// «12 puntos importados (Leica GSI-16) · 3 lineas sin entender...».
fn resumen(
    st: &Ventana,
    l: &estacion_total::Importado,
    r: pindesk_replanteo::estado::Anadidos,
) -> String {
    let mut v = vec![st.con(
        "levantamiento-importados",
        &[("n", r.nuevos.to_string()), ("formato", l.etiqueta())],
    )];
    for (clave, n) in [
        ("levantamiento-reducidos", l.reducidos),
        ("levantamiento-omitidas", l.no_entendidas()),
        ("levantamiento-repetidos", r.repetidos),
        ("levantamiento-renombrados", r.renombrados),
    ] {
        if n > 0 {
            v.push(st.con(clave, &[("n", n.to_string())]));
        }
    }
    v.join(" · ")
}

/// Deshace el ultimo cambio de los tomados (Ctrl+Z o «Más»).
fn deshacer(st: &mut Ventana) {
    if st.e.deshacer() {
        st.guardar_si_hace_falta();
    }
}

fn exportar(
    st: &mut Ventana,
    hwnd: windows::Win32::Foundation::HWND,
    nombre: &str,
    tipo: &str,
    ext: &str,
    texto: &str,
) {
    let Some(destino) = pindesk_shell::guardar::pedir_ruta_para(hwnd, nombre, tipo, ext) else {
        return;
    };
    let m = match std::fs::write(&destino, texto) {
        Ok(()) => st.con(
            "replanteo-guardado",
            &[("ruta", destino.display().to_string())],
        ),
        Err(x) => st.con("replanteo-no-se-guardo", &[("motivo", x.to_string())]),
    };
    st.avisar(m);
}

fn ficha(st: &mut Ventana, f: EnFicha) {
    let Some(p) = st.e.punto_elegido().cloned() else {
        return;
    };
    match f {
        EnFicha::Marcar => st.e.alternar(&p.nombre),
        EnFicha::Copiar => copiar(st, &Estado::texto_para_copiar(&p)),
        EnFicha::Mapa => {
            if let Some(g) = lat_lon(st, &p) {
                let url = pindesk_geom::civil::url_del_mapa(g[0], g[1]);
                if let Err(e) = pindesk_shell::abrir::abrir(Path::new(&url)) {
                    tracing::warn!(?e, "replanteo: no se pudo abrir el mapa");
                }
            }
        }
        EnFicha::Editar => {
            if p.tomado {
                abrir_form(st, Some(p.nombre.clone()));
            }
        }
        EnFicha::Borrar => {
            if p.tomado {
                st.e.borrar_tomado(&p.nombre);
            }
        }
    }
}

/// La latitud y la longitud WGS84 de `p` con el sistema del archivo, si sus
/// coordenadas parecen UTM.
fn lat_lon(st: &Ventana, p: &pindesk_replanteo::puntos::Punto) -> Option<[f64; 2]> {
    let s = sistema(st)?;
    pindesk_geom::civil::teselas::parece_utm(p.este, p.norte, s.sur)
        .then(|| s.a_geograficas(p.este, p.norte))
}

// ------------------------------------------------------------ la zona UTM

/// **El sistema de los puntos**: el elegido para el archivo, el que dice el
/// archivo o el deducido de donde esta el PC (`pindesk_replanteo::zona`).
fn sistema(st: &Ventana) -> Option<pindesk_geom::civil::Sistema> {
    match st.e.sistema_elegido() {
        Some(s) => s,
        None => {
            st.e.leido
                .sistema
                .or_else(|| st.zona_auto.map(|d| d.sistema))
        }
    }
}

/// El centro de lo dibujado (este, norte).
fn centro_de_los_puntos(st: &Ventana) -> (f64, f64) {
    let (ce, cn) = (st.e.encuadre.centro_e, st.e.encuadre.centro_n);
    st.e.caja_de_los_puntos()
        .map_or((ce, cn), |b| ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0))
}

/// **Deduce la zona** con lo que se sabe: lo del archivo y, del PC, la
/// ubicacion (si ya se pregunto), el pais y la zona horaria.
fn deducir_zona(st: &mut Ventana) {
    use pindesk_replanteo::zona;
    let pistas = zona::Pistas {
        elegida: st.e.sistema_elegido(),
        del_archivo: st.e.leido.sistema,
        ubicacion: st.donde_pc.flatten(),
        pais: pindesk_sistema::lugar::pais(),
        zona_horaria: pindesk_sistema::lugar::zona_horaria(),
    };
    st.zona_auto = zona::deducir(centro_de_los_puntos(st), &pistas);
    tracing::debug!(zona = ?st.zona_auto, "replanteo: la zona UTM");
}

/// **Pregunta a Windows donde esta el PC**, una vez y en un hilo (puede
/// tardar unos segundos). `true` si se acaba de pedir (y hay que esperar).
fn pedir_ubicacion(st: &mut Ventana) -> bool {
    if st.donde_pc.is_some() || st.pidiendo_ubicacion.is_some() {
        return st.pidiendo_ubicacion.is_some();
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let hwnd = st.hwnd;
    let lanzado = std::thread::Builder::new()
        .name("ubicacion".into())
        .spawn(move || {
            let u = pindesk_sistema::lugar::ubicacion(Duration::from_secs(4));
            let _ = tx.send(u);
            pindesk_shell::overlay::despertar(hwnd);
        });
    if lanzado.is_err() {
        st.donde_pc = Some(None);
        return false;
    }
    st.pidiendo_ubicacion = Some(rx);
    true
}

/// Si llego la ubicacion pedida: se deduce otra vez la zona y se sigue con
/// el satelite. `true` si hay que repintar.
fn llego_la_ubicacion(st: &mut Ventana) -> bool {
    let Some(rx) = st.pidiendo_ubicacion.as_ref() else {
        return false;
    };
    let u = match rx.try_recv() {
        Ok(u) => u,
        Err(std::sync::mpsc::TryRecvError::Empty) => return false,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
    };
    st.pidiendo_ubicacion = None;
    st.donde_pc = Some(u);
    deducir_zona(st);
    st.aviso = None;
    visor::alternar_satelite(st);
    true
}

fn copiar(st: &mut Ventana, t: &str) {
    if pindesk_codec::portapapeles::copiar_texto(t).is_ok() {
        let m = st.con("replanteo-copiado", &[("texto", t.to_string())]);
        st.avisar(m);
    }
}

// ------------------------------------------------------------ elegir

fn abrir_eleccion(st: &mut Ventana, que: QueSeElige) {
    let t = &st.t;
    let (titulo, opciones): (String, Vec<(String, Valor, bool)>) = match que {
        QueSeElige::Unir => {
            let u = st.e.union();
            let mut v = vec![
                (
                    t.t("replanteo-unir-no"),
                    Valor::Union(Union::Ninguna),
                    u == Union::Ninguna,
                ),
                (
                    t.t("replanteo-unir-archivo"),
                    Valor::Union(Union::Archivo),
                    u == Union::Archivo,
                ),
                (
                    t.t("replanteo-unir-toques"),
                    Valor::Union(Union::Toques),
                    u == Union::Toques,
                ),
            ];
            if u == Union::Toques && !st.e.unidos().is_empty() {
                v.push((t.t("replanteo-borrar-trazo"), Valor::BorrarTrazo, false));
            }
            // Una linea a mano tambien une puntos (antes era otro boton).
            v.push((
                t.t("levantamiento-linea"),
                Valor::Linea,
                st.e.trazando.is_some(),
            ));
            (t.t("replanteo-unir"), v)
        }
        QueSeElige::Exportar => (
            t.t("replanteo-exportar-varios"),
            vec![
                (
                    t.t("replanteo-exportar"),
                    Valor::Exportar(Formato::Avance),
                    false,
                ),
                (
                    t.t("levantamiento-exportar-pnezd"),
                    Valor::Exportar(Formato::Pnezd),
                    false,
                ),
                (
                    t.t("levantamiento-exportar-pdenz"),
                    Valor::Exportar(Formato::Pdenz),
                    false,
                ),
                (
                    t.t("levantamiento-exportar-dxf"),
                    Valor::Exportar(Formato::Dxf),
                    false,
                ),
            ],
        ),
        QueSeElige::Sistema => {
            let actual = sistema(st);
            let zona = t.t("civil-zona");
            let mut v = vec![(
                t.t("civil-sin-sistema"),
                Valor::Sistema(None),
                actual.is_none(),
            )];
            // El de ahora (el del archivo o el deducido) primero.
            let mut todos = Sistema::todos();
            if let Some(s) = actual.or(st.e.leido.sistema) {
                todos.retain(|x| *x != s);
                todos.insert(0, s);
            }
            v.extend(
                todos
                    .into_iter()
                    .map(|s| (s.nombre(&zona), Valor::Sistema(Some(s)), Some(s) == actual)),
            );
            (t.t("civil-sistema"), v)
        }
        // Los colores del perfil (Android los escribe a mano; aqui, de una
        // lista, con la de serie y la de ahora).
        QueSeElige::Umbrales => {
            let g = st.e.guardado_del_perfil();
            let mut pares = vec![
                (2.0, 5.0),
                (3.0, 8.0),
                (
                    pindesk_replanteo::perfil::SUAVE,
                    pindesk_replanteo::perfil::FUERTE,
                ),
                (8.0, 12.0),
                (10.0, 15.0),
                (12.0, 20.0),
            ];
            if !pares.contains(&(g.suave, g.fuerte)) {
                pares.push((g.suave, g.fuerte));
            }
            let v = pares
                .into_iter()
                .map(|(a, b)| {
                    (
                        perfil::leyenda(st, a, b),
                        Valor::Umbrales(a, b),
                        (a, b) == (g.suave, g.fuerte),
                    )
                })
                .collect();
            (t.t("perfil-umbrales"), v)
        }
    };
    st.eleccion = Some(Eleccion {
        que,
        titulo,
        opciones,
        buscar: edicion::Campo::default(),
        desplazado: 0.0,
    });
}

/// Las opciones que pasan el buscador (todas si no se escribio nada; las
/// dos o tres de arriba de «automatico» siempre).
fn filtradas(el: &Eleccion) -> Vec<&(String, Valor, bool)> {
    let t = el.buscar.texto().trim().to_lowercase();
    let palabras: Vec<&str> = t.split_whitespace().collect();
    el.opciones
        .iter()
        .filter(|(texto, _, _)| {
            let x = texto.to_lowercase();
            palabras.iter().all(|p| x.contains(p))
        })
        .collect()
}

fn elegido(st: &mut Ventana, v: Valor) {
    match v {
        Valor::Linea => alternar_linea(st),
        Valor::Exportar(f) => exportar_como(st, f),
        Valor::Union(u) => {
            st.e.poner_union(u);
            if u == Union::Toques {
                let t = st.t.t("replanteo-toca-para-unir");
                st.avisar(t);
            }
        }
        Valor::BorrarTrazo => st.e.borrar_trazo(),
        Valor::Sistema(s) => {
            // Se recuerda en el archivo (viaja con su avance).
            st.e.poner_sistema(s);
            if let Some(c) = st.capa.as_mut() {
                c.cancelar();
            }
            if std::mem::take(&mut st.satelite_al_elegir) && s.is_some() {
                visor::alternar_satelite(st);
            }
        }
        Valor::Umbrales(a, b) => st.e.poner_umbrales(a, b),
    }
}

// ------------------------------------------------------------ «Añadir punto»

fn abrir_form(st: &mut Ventana, tomado: Option<String>) {
    match tomado {
        Some(n) => {
            st.e.editando = Some(Editando::Tomado(n));
        }
        None => st.e.meter_punto(),
    }
    let Some(f) = Formulario::abrir(&st.e) else {
        st.e.editando = None;
        return;
    };
    let mut form = Form {
        f,
        foco: 0,
        campo: edicion::Campo::default(),
        mal: None,
    };
    // En uno nuevo, el nombre ya va puesto: se empieza por el este.
    let i = if form.f.es_nuevo() { 1 } else { 0 };
    poner_foco(&mut form, i);
    st.form = Some(form);
}

fn poner_foco(form: &mut Form, i: usize) {
    let i = i.min(CampoForm::TODOS.len() - 1);
    form.foco = i;
    form.campo = edicion::Campo::con(form.f.texto(CampoForm::TODOS[i]));
    form.campo.elegir_todo();
}

fn cerrar_form(st: &mut Ventana) {
    st.form = None;
    st.e.editando = None;
    st.e.version += 1;
}

/// Guarda lo del formulario; con `otro`, lo deja listo para el siguiente.
/// Si algo esta mal, el foco va a ese campo.
fn guardar_form(st: &mut Ventana, otro: bool) {
    let Some(mut form) = st.form.take() else {
        return;
    };
    match form.f.guardar(&mut st.e) {
        Ok(()) => {
            if otro && form.f.es_nuevo() {
                form.f.limpiar_para_otro(&st.e);
                form.mal = None;
                poner_foco(&mut form, 1);
                st.form = Some(form);
            } else {
                st.e.editando = None;
            }
            st.guardar_si_hace_falta();
        }
        Err(m) => {
            form.mal = Some(m);
            let i = CampoForm::TODOS
                .iter()
                .position(|c| *c == m.campo())
                .unwrap_or(0);
            poner_foco(&mut form, i);
            st.form = Some(form);
        }
    }
}

fn form_pulsado(st: &mut Ventana, z: EnForm) {
    match z {
        EnForm::Guardar => return guardar_form(st, false),
        EnForm::GuardarYOtro => return guardar_form(st, true),
        EnForm::Cancelar => return cerrar_form(st),
        EnForm::Borrar => {
            if let Some(Editando::Tomado(t)) = st.e.editando.clone() {
                st.e.borrar_tomado(&t);
            }
            return cerrar_form(st);
        }
        _ => {}
    }
    let Some(form) = st.form.as_mut() else {
        return;
    };
    match z {
        EnForm::Foco(i) => poner_foco(form, i),
        EnForm::Codigo(i) => {
            if let Some(c) = form.f.codigos_sugeridos(&st.e).get(i) {
                form.f.codigo = c.clone();
                if CampoForm::TODOS.get(form.foco) == Some(&CampoForm::Codigo) {
                    form.campo = edicion::Campo::con(c);
                }
            }
        }
        _ => {}
    }
}

/// Lo escrito en el campo con el foco, al formulario.
fn volcar(st: &mut Ventana) {
    let Some(form) = st.form.as_mut() else {
        return;
    };
    if let Some(c) = CampoForm::TODOS.get(form.foco).copied() {
        form.f.poner(c, form.campo.texto());
        if form.mal.is_some_and(|m| m.campo() == c) {
            form.mal = None;
        }
    }
}

// ------------------------------------------------------------ el teclado

const VK_TAB: u32 = 0x09;
const VK_INTRO: u32 = 0x0D;
const VK_ESC: u32 = 0x1B;
const VK_ESPACIO: u32 = 0x20;
const VK_ARRIBA: u32 = 0x26;
const VK_ABAJO: u32 = 0x28;
const VK_INSERTAR: u32 = 0x2D;
const VK_SUPRIMIR: u32 = 0x2E;
const VK_INICIO: u32 = 0x24;
const VK_RETROCESO: u32 = 0x08;
const VK_F3: u32 = 0x72;
const VK_F11: u32 = 0x7A;
const VK_MAS: u32 = 0x6B;
const VK_MENOS: u32 = 0x6D;
const VK_OEM_MAS: u32 = 0xBB;
const VK_OEM_MENOS: u32 = 0xBD;

/// Lo que hace una tecla con un campo de texto: pegar, copiar o editar.
fn al_campo(c: &mut edicion::Campo, vk: u32, shift: bool, ctrl: bool) -> bool {
    match c.tecla(vk, shift, ctrl) {
        Hecho::Cambiado => true,
        Hecho::Pegar => pindesk_codec::portapapeles::leer_texto_solo().is_some_and(|t| c.pegar(&t)),
        Hecho::Copiar(t) => {
            let _ = pindesk_codec::portapapeles::copiar_texto(&t);
            vk == edicion::vk::X
        }
        Hecho::Movido | Hecho::Nada => false,
    }
}

#[allow(clippy::too_many_arguments)] // la ventana, la tecla y sus modificadores, y el marco
fn tecla(
    st: &mut Ventana,
    vk: u32,
    shift: bool,
    ctrl: bool,
    hwnd: windows::Win32::Foundation::HWND,
) {
    // F11, como en todos los visores (`lector_pin::tecla`).
    if vk == VK_F11 {
        st.pide_pantalla_completa = true;
        return;
    }
    // El formulario de «Añadir punto».
    if let Some(form) = st.form.as_mut() {
        match vk {
            VK_ESC => cerrar_form(st),
            VK_INTRO => guardar_form(st, shift),
            VK_TAB => {
                let n = CampoForm::TODOS.len();
                let i = if shift {
                    (form.foco + n - 1) % n
                } else {
                    (form.foco + 1) % n
                };
                poner_foco(form, i);
            }
            _ => {
                if al_campo(&mut form.campo, vk, shift, ctrl) {
                    volcar(st);
                }
            }
        }
        return;
    }
    // La ventanita de elegir.
    if let Some(el) = st.eleccion.as_mut() {
        match vk {
            VK_ESC => st.eleccion = None,
            VK_INTRO => {
                let v = filtradas(el).first().map(|o| o.1.clone());
                if let Some(v) = v
                    && el.que != QueSeElige::Unir
                {
                    st.eleccion = None;
                    elegido(st, v);
                }
            }
            _ => {
                if al_campo(&mut el.buscar, vk, shift, ctrl) {
                    el.desplazado = 0.0;
                }
            }
        }
        return;
    }
    if st.menu.is_some() {
        if vk == VK_ESC {
            st.menu = None;
        }
        return;
    }
    // El buscador de la lista.
    if let Some(b) = st.buscando.as_mut() {
        match vk {
            VK_ESC | VK_INTRO | VK_TAB => st.buscando = None,
            VK_ARRIBA | VK_ABAJO => {
                st.buscando = None;
                mover_en_la_lista(st, if vk == VK_ABAJO { 1 } else { -1 });
            }
            _ => {
                if al_campo(b, vk, shift, ctrl) {
                    st.e.buscar = b.texto();
                    st.desplazado = 0.0;
                    st.e.version += 1;
                }
            }
        }
        return;
    }
    // Eligiendo puntos para un perfil.
    if st.e.eligiendo.is_some() {
        let hecho = match vk {
            VK_RETROCESO => {
                st.e.deshacer_elegido();
                true
            }
            VK_INTRO => {
                st.e.perfil_de_los_elegidos();
                true
            }
            VK_ESC => {
                st.e.cancelar_elegir();
                true
            }
            _ => false,
        };
        if hecho {
            return;
        }
    }
    // Trazando una linea.
    if st.e.trazando.is_some() {
        let hecho = match vk {
            VK_RETROCESO => {
                st.e.deshacer_en_linea();
                true
            }
            0x43 if !ctrl => {
                st.e.terminar_linea(true);
                true
            }
            VK_INTRO | VK_ESC | 0x4C => {
                st.e.terminar_linea(false);
                true
            }
            _ => false,
        };
        if hecho {
            return;
        }
    }
    // Trazando la seccion o midiendo (Android 0.256): Esc lo deja.
    if vk == VK_ESC && st.e.trazando_seccion {
        st.e.cancelar_seccion();
        return;
    }
    if vk == VK_ESC && st.e.midiendo {
        st.e.alternar_medir();
        return;
    }
    match vk {
        VK_ESC => {
            if st.e.elegido.is_some() || st.e.linea_elegida.is_some() {
                st.e.tocar(None);
            } else if st.e.perfil.is_some() {
                st.e.cerrar_perfil();
            } else if st.pantalla_completa {
                // Como en todos los visores: Esc sale de pantalla completa.
                st.pide_pantalla_completa = true;
            } else {
                st.fin = true;
            }
        }
        // P: el perfil de la linea elegida; si no, lo cierra o empieza a
        // elegir puntos.
        0x50 if !ctrl => {
            if let Some(id) = st.e.linea_elegida.clone() {
                st.e.ver_perfil(Fuente::DeLinea(id));
            } else if st.e.perfil.is_some() {
                st.e.cerrar_perfil();
            } else {
                elegir_para_el_perfil(st);
            }
        }
        0x49 if !ctrl && st.e.perfil.is_some() => st.e.invertir_perfil(),
        VK_ESPACIO | VK_INTRO => {
            let n =
                st.e.punto_elegido()
                    .filter(|p| st.e.cuenta(p))
                    .map(|p| p.nombre.clone());
            if let Some(n) = n {
                st.e.alternar(&n);
            }
        }
        // S o F3: el siguiente que falta.
        0x53 | VK_F3 if !ctrl => siguiente_que_falta(st),
        VK_INSERTAR => abrir_form(st, None),
        // + y −, con o sin Ctrl, acercan y alejan, como en los otros visores
        // (el punto nuevo es Insertar).
        VK_MAS | VK_OEM_MAS => zoom(st, 1.25),
        VK_MENOS | VK_OEM_MENOS => zoom(st, 0.8),
        0x4C if !ctrl => alternar_linea(st),
        0x45 if !ctrl => ficha(st, EnFicha::Editar),
        VK_SUPRIMIR => ficha(st, EnFicha::Borrar),
        0x43 if ctrl => ficha(st, EnFicha::Copiar),
        0x5A if ctrl => deshacer(st),
        0x46 if ctrl => {
            st.buscando = Some(edicion::Campo::con(&st.e.buscar));
        }
        // 0, Inicio o F: ver todo (en la vista que este puesta).
        0x30 | 0x60 | VK_INICIO => ver_todo(st),
        0x46 => ver_todo(st),
        VK_ARRIBA => mover_en_la_lista(st, -1),
        VK_ABAJO => mover_en_la_lista(st, 1),
        _ => {}
    }
    let _ = hwnd;
}

/// **Ver todo** en la vista de ahora (0, Inicio, F, «Ver todos» y el doble
/// clic, como en los otros visores): la planta encuadra los puntos (los del
/// filtro, si hay), el 3D vuelve a su camara y el perfil se encuadra.
fn ver_todo(st: &mut Ventana) {
    match st.e.vista {
        Vista::Plano => st.e.encuadre.listo = false,
        Vista::TresD => st.e.camara = pindesk_replanteo::tres_d::Camara::default(),
        Vista::Perfil => st.e.corte_listo = false,
    }
    st.e.version += 1;
}

/// Lo que separa dos clics de un doble clic.
const DOBLE_CLIC: Duration = Duration::from_millis(500);

/// **El doble clic en el plano**: ver todo, si no se esta trazando, midiendo
/// ni eligiendo y no cae en un punto (el primer clic ya lo eligio). Si lo
/// hizo, el clic no hace nada mas.
fn doble_clic_en_el_plano(st: &mut Ventana) -> bool {
    if st.e.trazando.is_some() || st.e.eligiendo.is_some() || st.e.trazando_seccion || st.e.midiendo
    {
        return false;
    }
    if st.e.vista == Vista::Plano {
        let (x, y) = pintar::en_el_plano(st, st.raton);
        if st
            .e
            .cercano_que_se_ve(x, y, 14.0 * pintar::escala_de(st))
            .is_some()
        {
            return false;
        }
    }
    ver_todo(st);
    true
}

/// **Los colores del visor**: los de los otros visores, que siguen su
/// luna/sol (`crate::oscuro`): con Aurora, su juego de dia o de noche; sin
/// el, el oscuro de siempre o el de dia de Aurora.
fn paleta_del_visor() -> Paleta {
    let noche = crate::oscuro::activo();
    if noche && !pindesk_ui::aurora::activo() {
        Paleta::CLASICA
    } else {
        Paleta::de_aurora(pindesk_ui::aurora::juego(noche))
    }
}

fn zoom(st: &mut Ventana, factor: f64) {
    let c = (st.e.encuadre.ancho / 2.0, st.e.encuadre.alto / 2.0);
    st.e.encuadre.acercar(factor, c);
    st.e.version += 1;
}

fn mover_en_la_lista(st: &mut Ventana, paso: i32) {
    let lista: Vec<String> =
        st.e.de_la_lista()
            .iter()
            .map(|p| p.nombre.clone())
            .collect();
    if lista.is_empty() {
        return;
    }
    let i =
        st.e.elegido
            .as_ref()
            .and_then(|n| lista.iter().position(|x| x == n))
            .map(|i| (i as i32 + paso).clamp(0, lista.len() as i32 - 1) as usize)
            .unwrap_or(0);
    elegir(st, &lista[i].clone());
    pintar::traer_a_la_vista(st, i);
}

fn caracter(st: &mut Ventana, c: char) {
    if let Some(form) = st.form.as_mut() {
        if form.campo.escribir(c) {
            volcar(st);
        }
        return;
    }
    if let Some(el) = st.eleccion.as_mut() {
        if el.buscar.escribir(c) {
            el.desplazado = 0.0;
        }
        return;
    }
    if let Some(b) = st.buscando.as_mut()
        && b.escribir(c)
    {
        st.e.buscar = b.texto();
        st.desplazado = 0.0;
        st.e.version += 1;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_proyecto::almacen::{Ficha, Indice};

    /// Un levantamiento nuevo del «+» es un archivo del chat que se abre
    /// aqui (aunque no tenga puntos) y cuyo avance viaja con su mensaje.
    #[test]
    fn un_levantamiento_nuevo_es_un_archivo_del_chat_que_se_abre_aqui() {
        let r = crate::anotado_del_adjunto::pruebas::raiz("replanteo");
        let ficha = Ficha::nueva("Obra", 5, "PC01");
        let mut i = Indice::default();
        i.proyectos.push(ficha.clone());
        i.guardar(&r).unwrap();
        let sello = pindesk_proyecto::cuaderno::Sello {
            cuando: 10,
            numero: 1,
            aparato: "PC01".into(),
            proyecto: ficha.id.clone(),
        };
        let (m, ruta) = crear_levantamiento(&r, &ficha.id, &sello, 1_795_075_500_000).unwrap();
        assert_eq!(m.nombre, "Levantamiento 2026-11-19 08.05.csv");
        assert!(ruta.is_file());
        assert!(se_abre(&ruta, Some(&m.nombre)));
        let b = crate::anotado_del_adjunto::base_de(&ruta).expect("es un adjunto del chat");
        assert!(
            b.fichero(avance::TERMINACION)
                .to_string_lossy()
                .ends_with(".replanteo.json")
        );
        // Caso negativo: una tabla normal del chat no se abre aqui.
        let tabla = ruta.with_file_name("gastos.csv");
        std::fs::write(&tabla, "Fecha,Importe\n2026-01-02,120\n").unwrap();
        assert!(!se_abre(&tabla, None));
        let _ = std::fs::remove_dir_all(&r);
    }
}
