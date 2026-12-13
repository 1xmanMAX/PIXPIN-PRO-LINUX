//! Los ajustes (v2, maqueta `Ajustes2`), **dentro de la ventana del chat**
//! (9-dic-2026, el dueno: «que todo aparezca dentro de la misma ventana,
//! como en Telegram»). Ya no hay ventana propia: [`lanzar`] y los demas
//! caminos piden al chat que abra su panel de ajustes, y cada seccion se
//! pinta ahi ([`Sesion`], hospedada por `ventana_chat::ajustes_en_el_chat`)
//! en una columna centrada, con «←» (o Esc) para volver al panel.
//!
//! Las secciones salen del panel del chat; aqui se pintan las opciones de
//! la elegida en tarjetas, cada una con su explicacion debajo. Un punto
//! azul marca lo que no esta como de fabrica, y al lado sale el boton de
//! volver a fabrica; arriba, «Restablecer <seccion>» hace lo mismo con
//! todas. Lo que se toca puede deshacerse con Ctrl+Z (o «Deshacer») sin
//! pedir confirmacion a nada.
//!
//! Se trabaja sobre una COPIA de los ajustes y se guarda al volver, sin
//! borrar los comentarios del fichero (`guardar_conservando`). Al cerrar se
//! aplica tambien lo que toca a Windows (arrancar con el, «Abrir con») y la
//! caducidad de las capturas; lo demas lo aplica quien llama
//! (`main.rs`: atajos, tema, herramientas…).
//!
//! La logica de donde cae cada cosa vive en `pindesk_ui::ajustes`, pura y
//! probada. Aqui estan las filas de cada seccion, que hace cada golpe y el
//! pintado.

use std::cell::Cell;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};

use windows::Win32::Foundation::HWND;

use crate::caja_texto::CajaLinea;
use fluent_bundle::FluentArgs;
use pindesk_geom::Punto;
use pindesk_render::icono::material as mi;
use pindesk_render::icono::{Icono, Pintura, TrazoIcono};
use pindesk_render::letras::{Letra, SIN_PARTIR};
use pindesk_render::{Color, Pintor, RectF};
use pindesk_shell::Atajo;
use pindesk_shell::overlay::EventoOverlay;
use pindesk_store::ajustes::{
    Ajustes, ColorTema, EstiloColor, FormatoColor, ModoDeIdiomas, ModoNoche, MotorOcr, NivelPdf,
    PreferenciaAhorro, PreferenciaIdioma, PreferenciaNivel, Suavizado, VistaPrincipal,
};
use pindesk_store::comandos::{CATALOGO, Comando, Enlaces};
use pindesk_store::funciones_que_uso::{Eleccion, Funcion, Inicio, Preset, preset_de};
use pindesk_store::herramientas::SITIOS;
use pindesk_store::{Catalogo, Idioma, Ubicacion};
#[cfg(test)]
use pindesk_ui::ajustes::contenido;
#[cfg(test)]
use pindesk_ui::ajustes::golpe_en;
use pindesk_ui::ajustes::{
    Cabecera, Control, Estado, FILA_ALTO, Fila, Foco, Golpe, NAV_ANCHO, Parte, Recta,
    ancho_de_textos, contenido_dentro, limitar_desplazamiento, numero_tras, partes_de_fila,
    punto_logico, rect_de_fila, zona_de_textos,
};
use pindesk_ui::ajustes::{
    ImagenDeTarjeta, TARJETA_MARCA, TARJETA_MARCA_MARGEN, TARJETA_TAM_DETALLE, TARJETA_TAM_NOMBRE,
    TARJETA_TAM_TITULO, alto_de_tarjetas, piezas_de_tarjeta,
};

/// Medidas de la ventana en pixeles logicos (se encogen si el monitor no
/// da para tanto).
#[cfg(test)]
const ANCHO: f32 = 1000.0;
#[cfg(test)]
const ALTO: f32 = 680.0;
#[cfg(test)]
const MEDIDAS: Medidas = Medidas {
    ancho: ANCHO,
    alto: ALTO,
    e: 1.0,
};
/// Cuantos pixeles baja la lista por cada muesca de la rueda (y flecha).
use pindesk_ui::ajustes::PASO_RUEDA;
/// Ctrl, que con la rueda corre mas deprisa (como en el chat).
const VK_CONTROL: u32 = 0x11;
/// Cuantos pasos guarda «Deshacer».
const HISTORIAL: usize = 100;

// --- Colores de la maqueta (tema oscuro, como el resto de ventanas) -------

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: 1.0,
    }
}
const fn blanco(a: f32) -> Color {
    Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a,
    }
}
/// **Los colores de la ventana**: los de la maqueta (oscuros, como el resto
/// de ventanas) o, con el estilo «Aurora» (Android 0.220), los suyos de dia
/// o de noche segun Windows ([`pal`]).
struct Paleta {
    fondo: Color,
    tarjeta: Color,
    hundido: Color,
    /// Lo elegido de un control segmentado; lleva letra blanca encima.
    seg_elegido: Color,
    tinta: Color,
    texto: Color,
    tenue: Color,
    /// El acento: lleno, con letra blanca encima («Listo», grabar un atajo).
    azul: Color,
    /// El acento como letra o icono sobre el fondo (la seccion elegida).
    azul_claro: Color,
    verde: Color,
    rojo: Color,
    borde: Color,
    separador: Color,
    boton: Color,
    boton_sobre: Color,
    /// La base de los velos translucidos (blanco de noche, tinta de dia).
    velo: Color,
}

const CLASICA: Paleta = Paleta {
    fondo: rgb(0x1C, 0x1C, 0x1E),
    tarjeta: rgb(0x2C, 0x2C, 0x2E),
    hundido: rgb(0x1C, 0x1C, 0x1E),
    seg_elegido: rgb(0x48, 0x48, 0x4A),
    tinta: rgb(0xF5, 0xF5, 0xF7),
    texto: rgb(0xE5, 0xE5, 0xEA),
    tenue: rgb(0x98, 0x98, 0x9D),
    azul: rgb(0x0A, 0x84, 0xFF),
    azul_claro: rgb(0x64, 0xD2, 0xFF),
    verde: rgb(0x30, 0xD1, 0x58),
    rojo: rgb(0xFF, 0x45, 0x3A),
    borde: blanco(0.10),
    separador: blanco(0.06),
    boton: blanco(0.08),
    boton_sobre: blanco(0.13),
    velo: blanco(1.0),
};

/// Tinta casi negra con alfa: los velos de la clasica de dia.
const fn tinta(a: f32) -> Color {
    Color {
        r: 0.07,
        g: 0.07,
        b: 0.09,
        a,
    }
}

/// **La clasica de dia** (9-dic-2026): dentro del chat claro, la seccion no
/// puede ser un bloque negro. Los grises de los ajustes de iOS y de
/// Telegram de dia, con el mismo azul.
const CLASICA_DIA: Paleta = Paleta {
    fondo: rgb(0xF2, 0xF2, 0xF7),
    tarjeta: rgb(0xFF, 0xFF, 0xFF),
    hundido: rgb(0xEF, 0xEF, 0xF4),
    seg_elegido: rgb(0x0A, 0x84, 0xFF),
    tinta: rgb(0x11, 0x11, 0x14),
    texto: rgb(0x1C, 0x1C, 0x1E),
    tenue: rgb(0x6C, 0x6C, 0x70),
    azul: rgb(0x0A, 0x84, 0xFF),
    azul_claro: rgb(0x00, 0x6E, 0xD6),
    verde: rgb(0x24, 0xA1, 0x48),
    rojo: rgb(0xE0, 0x35, 0x2B),
    borde: tinta(0.14),
    separador: tinta(0.08),
    boton: tinta(0.06),
    boton_sobre: tinta(0.11),
    velo: tinta(1.0),
};

thread_local! {
    /// **Si la seccion va de dia** sin Aurora: lo pone quien la hospeda en
    /// cada fotograma (el chat sabe su tema; mirarlo en el registro en cada
    /// color seria caro).
    static CLARO: Cell<bool> = const { Cell::new(false) };
}

/// Un color de Aurora (`0xRRGGBB`), opaco.
const fn aurora(c: u32) -> Color {
    rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

const fn con_alfa(c: Color, a: f32) -> Color {
    Color {
        r: c.r,
        g: c.g,
        b: c.b,
        a,
    }
}

const AURORA_DIA: Paleta = paleta_aurora_dia(&pindesk_ui::aurora::DIA);

/// La paleta de Ajustes de un juego de dia (Aurora o un color del tema).
const fn paleta_aurora_dia(a: &pindesk_ui::aurora::Aurora) -> Paleta {
    let (c, e) = (&a.colores, &a.esquema);
    let velo = aurora(e.on_surface);
    Paleta {
        fondo: aurora(e.surface),
        tarjeta: aurora(e.surface_container_lowest),
        hundido: aurora(e.surface_container_low),
        seg_elegido: aurora(e.primary),
        tinta: aurora(e.on_surface),
        texto: aurora(e.on_surface),
        tenue: aurora(e.on_surface_variant),
        azul: aurora(e.primary),
        azul_claro: aurora(e.primary),
        verde: aurora(c.exito),
        rojo: aurora(e.error),
        borde: aurora(e.outline_variant),
        separador: aurora(c.separador),
        boton: con_alfa(velo, 0.06),
        boton_sobre: con_alfa(velo, 0.11),
        velo,
    }
}

const AURORA_NOCHE: Paleta = paleta_aurora_noche(&pindesk_ui::aurora::NOCHE);

/// La de un juego de noche.
const fn paleta_aurora_noche(a: &pindesk_ui::aurora::Aurora) -> Paleta {
    let (c, e) = (&a.colores, &a.esquema);
    Paleta {
        fondo: aurora(e.surface),
        tarjeta: aurora(e.surface_container),
        hundido: aurora(e.surface),
        seg_elegido: aurora(a.acento_noche),
        tinta: aurora(e.on_surface),
        texto: aurora(e.on_surface),
        tenue: aurora(e.on_surface_variant),
        azul: aurora(a.acento_noche),
        azul_claro: aurora(e.primary),
        verde: aurora(c.exito),
        rojo: aurora(e.error),
        borde: aurora(e.outline_variant),
        separador: aurora(c.separador),
        boton: blanco(0.08),
        boton_sobre: blanco(0.13),
        velo: blanco(1.0),
    }
}

/// La paleta de ahora: la de siempre o la de Aurora de dia o de noche.
fn pal() -> &'static Paleta {
    match pindesk_ui::aurora::actual() {
        None if CLARO.get() => &CLASICA_DIA,
        None => &CLASICA,
        // Con el color del tema (Android 0.242), la de su juego, hecha una vez.
        Some(a) if pindesk_ui::aurora::semilla().is_some() => {
            pindesk_ui::aurora::derivado(a, |a| {
                if a.noche {
                    paleta_aurora_noche(a)
                } else {
                    paleta_aurora_dia(a)
                }
            })
        }
        Some(a) if a.noche => &AURORA_NOCHE,
        Some(_) => &AURORA_DIA,
    }
}

/// Un velo translucido de la base de la paleta (lo que antes era blanco con
/// alfa: de dia con Aurora, la tinta).
fn velo(a: f32) -> Color {
    con_alfa(pal().velo, a)
}

/// Los colores de las cajas de escribir de Ajustes (la caja comun).
fn colores_de_caja() -> crate::caja_texto::Colores {
    crate::caja_texto::Colores {
        texto: pal().tinta,
        invitacion: pal().tenue,
        seleccion: Color {
            a: 0.35,
            ..pal().azul
        },
        rayita: pal().azul_claro,
    }
}

// --- Iconos de Material que no estan en `material.rs` ---------------------

const fn relleno(d: &'static str) -> TrazoIcono {
    TrazoIcono {
        d,
        relleno: Pintura::Actual,
        trazo: Pintura::Nada,
        grosor: 0.0,
        extremo_redondo: false,
        union_redonda: false,
        opacidad: 1.0,
        par_impar: false,
        matriz: None,
        mascara: None,
    }
}
const VISTA: (f32, f32, f32, f32) = (0.0, 0.0, 24.0, 24.0);
/// `keyboard` de Material.
pub(crate) const TECLADO: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M20 5H4c-1.1 0-1.99.9-1.99 2L2 17c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V7c0-1.1-.9-2-2-2zm-9 3h2v2h-2V8zm0 3h2v2h-2v-2zM8 8h2v2H8V8zm0 3h2v2H8v-2zm-1 2H5v-2h2v2zm0-3H5V8h2v2zm9 7H8v-2h8v2zm0-4h-2v-2h2v2zm0-3h-2V8h2v2zm3 3h-2v-2h2v2zm0-3h-2V8h2v2z",
    )],
};
/// `sync` de Material.
pub(crate) const SINCRO: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 4V1L8 5l4 4V6c3.31 0 6 2.69 6 6 0 1.01-.25 1.97-.7 2.8l1.46 1.46C19.54 15.03 20 13.57 20 12c0-4.42-3.58-8-8-8zm0 14c-3.31 0-6-2.69-6-6 0-1.01.25-1.97.7-2.8L5.24 7.74C4.46 8.97 4 10.43 4 12c0 4.42 3.58 8 8 8v3l4-4-4-4v3z",
    )],
};
/// `apps` de Material.
pub(crate) const APPS: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M4 8h4V4H4v4zm6 12h4v-4h-4v4zm-6 0h4v-4H4v4zm0-6h4v-4H4v4zm6 0h4v-4h-4v4zm6-10v4h4V4h-4zm-6 4h4V4h-4v4zm6 6h4v-4h-4v4zm0 6h4v-4h-4v4z",
    )],
};
/// `tune` de Material.
pub(crate) const MANDOS: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3 17v2h6v-2H3zM3 5v2h10V5H3zm10 16v-2h8v-2h-8v-2h-2v6h2zM7 9v2H3v2h4v2h2V9H7zm14 4v-2H11v2h10zm-6-4h2V7h4V5h-4V3h-2v6z",
    )],
};
/// `smart_toy` de Material: el asistente.
pub(crate) const ROBOT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M20 9V7c0-1.1-.9-2-2-2h-3c0-1.66-1.34-3-3-3S9 3.34 9 5H6c-1.1 0-2 .9-2 2v2c-1.66 0-3 1.34-3 3s1.34 3 3 3v4c0 1.1.9 2 2 2h12c1.1 0 2-.9 2-2v-4c1.66 0 3-1.34 3-3s-1.34-3-3-3zM7.5 11.5c0-.83.67-1.5 1.5-1.5s1.5.67 1.5 1.5S9.83 13 9 13s-1.5-.67-1.5-1.5zM16 17H8v-2h8v2zm-1-4c-.83 0-1.5-.67-1.5-1.5S14.17 10 15 10s1.5.67 1.5 1.5S15.83 13 15 13z",
    )],
};
/// `restart_alt` de Material: volver al valor de fabrica.
const RESTABLECER: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 5V2L8 6l4 4V7c3.31 0 6 2.69 6 6 0 2.97-2.17 5.43-5 5.91v2.02c3.95-.49 7-3.85 7-7.93 0-4.42-3.58-8-8-8zm-6 8c0-1.65.67-3.15 1.76-4.24L6.34 7.34C4.9 8.79 4 10.79 4 13c0 4.08 3.05 7.44 7 7.93v-2.02c-2.83-.48-5-2.94-5-5.91z",
    )],
};
/// `undo` de Material.
const DESHACER: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12.5 8c-2.65 0-5.05.99-6.9 2.6L2 7v9h9l-3.62-3.62c1.39-1.16 3.16-1.88 5.12-1.88 3.54 0 6.55 2.31 7.6 5.5l2.37-.78C21.08 11.03 17.15 8 12.5 8z",
    )],
};

// --- Las secciones ----------------------------------------------------------

/// Las secciones de la columna, en orden. «Pines» no esta: no tiene aun
/// ningun ajuste propio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seccion {
    General,
    /// La cuenta de Google, el plan y los dispositivos (docs/licencias.md).
    Cuenta,
    Captura,
    Pinear,
    Tareas,
    Lienzo,
    Voz,
    Asistente,
    Atajos,
    Sincro,
    Apps,
    /// Las otras apps del usuario: PixAgent, Lectura Veloz y LetraSync Pro
    /// (8-nov-2026, `integraciones`).
    Integraciones,
    Apariencia,
    Avanzado,
}

const SECCIONES: [Seccion; 14] = [
    Seccion::General,
    Seccion::Cuenta,
    Seccion::Captura,
    Seccion::Pinear,
    Seccion::Tareas,
    Seccion::Lienzo,
    Seccion::Voz,
    Seccion::Asistente,
    Seccion::Atajos,
    Seccion::Sincro,
    Seccion::Apps,
    Seccion::Integraciones,
    Seccion::Apariencia,
    Seccion::Avanzado,
];

impl Seccion {
    fn nombre(self) -> &'static str {
        match self {
            Seccion::General => "general",
            Seccion::Cuenta => "cuenta",
            Seccion::Captura => "captura",
            Seccion::Pinear => "pinear",
            Seccion::Tareas => "tareas",
            Seccion::Lienzo => "lienzo",
            Seccion::Voz => "voz",
            Seccion::Asistente => "asistente",
            Seccion::Atajos => "atajos",
            Seccion::Sincro => "sincro",
            Seccion::Apps => "apps",
            Seccion::Integraciones => "integraciones",
            Seccion::Apariencia => "apariencia",
            Seccion::Avanzado => "avanzado",
        }
    }

    fn titulo(self, t: &Catalogo) -> String {
        t.t(&format!("ajustes2-sec-{}", self.nombre()))
    }

    fn subtitulo(self, t: &Catalogo) -> String {
        t.t(&format!("ajustes2-sec-{}-sub", self.nombre()))
    }

    /// Su icono: el mismo en la columna de esta ventana y en los ajustes
    /// dentro del chat (`ventana_chat::ajustes_en_el_chat`).
    fn icono(self) -> &'static Icono {
        match self {
            Seccion::General => &mi::SETTINGS,
            Seccion::Cuenta => &mi::PERSON,
            Seccion::Captura => &mi::CROP_FREE,
            Seccion::Pinear => &mi::PUSH_PIN,
            Seccion::Tareas => &mi::CHECKLIST,
            Seccion::Lienzo => &mi::DRAW,
            Seccion::Voz => &mi::MIC,
            Seccion::Asistente => &ROBOT,
            Seccion::Atajos => &TECLADO,
            Seccion::Sincro => &SINCRO,
            Seccion::Apps => &APPS,
            Seccion::Integraciones => &mi::LINK,
            Seccion::Apariencia => &mi::PALETTE,
            Seccion::Avanzado => &MANDOS,
        }
    }
}

/// Que hay detras de cada fila: a que campo de `Ajustes` corresponde, o que
/// accion hace. Anadir un ajuste es anadir una variante aqui, su fila en
/// `filas_de_seccion` y sus brazos en `aplicar_*` y `restablecer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::enum_variant_names)] // ClaveNube y BorrarClave dicen lo que son
enum Clave {
    Grupo,
    Comando(Comando),
    // General
    /// «Funciones que uso» (Android 0.278): un atajo de un toque (su
    /// posicion en `Preset::TODOS`), la pantalla al abrir y cada funcion
    /// (su posicion en `Funcion::TODAS`).
    FquPreset(u8),
    FquInicio,
    FquFuncion(u8),
    Arranque,
    Idioma,
    /// La escala de la interfaz del chat (25-oct-2026: salio de los tres
    /// puntos del chat). No esta en `Ajustes`: vive en el estado, al lado
    /// de donde quedo la ventana (`estado.escala_interfaz`).
    EscalaInterfaz,
    /// El menu de los grupos de ventanas guardados (H9), que tambien salio
    /// de los tres puntos del chat.
    GruposVentanas,
    /// «Ahorro de energia» (`[rendimiento] ahorro`, `pindesk_ui::ahorro`).
    Ahorro,
    /// Este equipo: su gama y por que (solo se lee; `va_lento`).
    RendEquipo,
    /// Una optimizacion con nombre (indice en
    /// `pindesk_ui::rendimiento::OPTIMIZACIONES`): automatica, activada o
    /// desactivada.
    RendOptimizacion(u8),
    /// «Avisar si va lento».
    RendAvisar,
    /// «Inercia al mover los planos» (`pindesk_cad::inercia`).
    RendInercia,
    /// «Recomendado para este equipo».
    RendRecomendado,
    PdfAligerar,
    PdfNivel,
    /// **El dibujo de «Tomar»** de los visores (`[pdf] icono_de_tomar`,
    /// Android 18c99979): el ladron, el cirujano o el estudiante, en tres
    /// tarjetas con su dibujo.
    PdfIconoTomar,
    /// **Si sale el boton «Tomar»** en el riel de los visores (`[pdf]
    /// boton_de_tomar`, Android `BotonesDeLosVisores`): en la misma tarjeta.
    PdfBotonTomar,
    // Privacidad y datos (1-nov-2026, `privacidad`)
    /// Abrir la politica de privacidad.
    PrivPolitica,
    /// Un sitio adonde sale algo (indice en `privacidad::DESTINOS`): su
    /// boton lleva a la seccion donde se enciende o se apaga.
    PrivDestino(u8),
    /// «Sin anuncios, sin analiticas…»: solo se lee.
    PrivNadaMas,
    /// Abrir la carpeta de datos (para llevarselos o borrarlos).
    PrivCarpeta,
    /// Abrir los reportes de la IA guardados.
    PrivReportes,
    // Captura
    RetardoCaptura,
    Color,
    LimiteScroll,
    GifRitmo,
    GifRetardo,
    Carpeta,
    Caducidad,
    /// La pestana de la bandeja en el borde de la pantalla (13-dic-2026).
    PestanaBandeja,
    /// «Guardar lo que copio» en la bandeja (13-dic-2026).
    GuardarCopiado,
    Apilar,
    IconoSegundos,
    /// Un programa de `ignorar_programas`, por su posicion.
    Ignorado(usize),
    AnadirIgnorado,
    /// Una de `regiones`, por su posicion: su atajo se graba aqui.
    Region(usize),
    // Reconocer texto (25-oct-2026, `[ocr]`)
    /// El motor: Windows o Indra. Elegir Indra sin bajar empieza la descarga.
    OcrMotor,
    /// Corregir con el diccionario espanol.
    OcrCorregir,
    /// «Mi vocabulario».
    OcrVocabulario,
    /// Abrir la licencia de los pesos de Indra.
    OcrLicencia,
    /// Borrar el lector bajado.
    OcrBorrar,
    // Pinear (Tanda 6)
    /// Las palabras magicas de una herramienta, por su indice en
    /// `MiniApp::TODAS` (`PalabrasMagicasCard` del movil: una fila por
    /// herramienta).
    PalabrasDe(u8),
    /// «De fabrica»: todas las palabras como vienen.
    PalabrasFabrica,
    /// «Al abrir PinDesk: solo los pines de un grupo»
    /// (`pines_al_abrir_solo_grupos`, 15-nov-2026): encendido de fabrica.
    PinesAlAbrir,
    // Tareas (18-oct-2026)
    /// Las palabras de una urgencia de las tareas: 0 urgente, 1 muy urgente
    /// (`[tareas]`).
    PalabrasUrgencia(u8),
    /// Los avisos de las tareas con hora (`[avisos]`, Android `e1d5905a`):
    /// el nivel de serie, cada aviso previo del nivel 3 (por su sitio en
    /// `avisos::OPCIONES`), la llamada final con «No molestar» y el sonido.
    AvisoNivel,
    AvisoAntes(u8),
    AvisoNoMolestar,
    AvisoSonido,
    // Lienzo
    ImanActivo,
    ImanEsquinas,
    ImanMedios,
    ImanCentros,
    ImanRadio,
    /// Las guias de alineacion al mover (`[guias]`), aparte del iman.
    GuiasAlMover,
    /// Arrastrar en el lienzo (`[arrastre]`): predecir el raton y el cursor
    /// dibujado en la capa de lo arrastrado.
    PredecirArrastre,
    CursorDibujado,
    Suavizado,
    /// En que sitio se eligen las herramientas de debajo (no es un ajuste:
    /// es por donde se mira, `SITIO_HERRAMIENTAS`).
    SitioHerramientas,
    /// Una herramienta de dibujo, por su nombre estable del TOML.
    Herramienta(&'static str),
    // Voz
    /// **El motor de voz unico** de toda la app (`[voz] gama`, Android
    /// `45d9962e`): automatico, gama alta o gama baja. Sustituye a «Pasar a
    /// texto con» (`[voz] motor`) y a «Escuchar en vivo con» (`[voz]
    /// en_vivo`), que solo se leen para migrar.
    VozGama,
    /// Bajar lo que le falta a la gama de ahora (Vosk y, en alta, Qwen3-ASR).
    VozGamaBajar,
    /// Abrir la ficha (y la licencia) de Qwen3-ASR.
    VozQwen3Licencia,
    /// Borrar Qwen3-ASR bajado.
    VozQwen3Borrar,
    /// Borrar Vosk bajado.
    VozVoskBorrar,
    VozSegundo,
    VozModo,
    // La llamada con IA, su oido (Android 0.209–0.216, `ajustes_voz`)
    /// Con que se oye la llamada (`[llamada] oido`).
    LlamadaOido,
    /// El modelo de lo elegido: lo que falta y «Bajar ahora». No es un ajuste.
    LlamadaModelo,
    /// Probar el microfono, con su barra. No es un ajuste.
    LlamadaMicro,
    /// Con que voz habla (`[llamada] voz`).
    LlamadaVoz,
    LlamadaInterrumpir,
    LlamadaSensibilidad,
    /// Silero y Smart Turn.
    LlamadaTurnos,
    LlamadaAdelantar,
    LlamadaMuletillas,
    /// Entender ingles y espanol a la vez (`[llamada] dos_idiomas`).
    LlamadaDosIdiomas,
    // Asistente (13-oct-2026)
    /// Si el asistente piensa antes de contestar (`[asistente] pensar`).
    AsistentePensar,
    /// Quien contesta: Claude o DeepSeek (`[asistente] motor`).
    AsistenteMotor,
    /// Con Claude, que modelo contesta cada pedido: Automatica, Maxima o
    /// Ahorro (`[asistente] calidad`, 12-nov-2026, Android v0.206).
    AsistenteCalidad,
    /// Borrar los modelos del asistente local que quedaron bajados
    /// (27-oct-2026, `asistente::modelos_viejos`). Solo mientras queden.
    AsistenteBorrarLocales,
    /// Si lo hallado en los documentos puede ir a la nube
    /// (`[asistente] documentos_a_la_nube`).
    AsistenteDocsNube,
    /// Ver lo dicho al microfono del asistente antes de enviarlo
    /// (`[asistente] revisar_lo_dicho`).
    AsistenteRevisarVoz,
    /// **El agente en todas las pantallas** (`[agente] encendido`, Android
    /// 0.216): la barra flotante.
    AgenteEncendido,
    /// Si contesta tambien en voz alta (`[agente] voz`).
    AgenteVoz,
    /// **El navegador del agente** (`[navegar] encendido`, Android 0.221).
    Navegar,
    /// **Dejar que el agente maneje la app** (`[agente] manejar`, Android
    /// `a1642fd5`).
    AgenteManejar,
    /// **La voz en la nube de alta precision** (`[agente] voz_en_vivo`,
    /// Android `deccefb7`): Soniox con la clave del usuario
    /// (`ClaveNube(CLAVE_SONIOX)`).
    AgenteVozEnVivo,
    /// «Probar el agente» (7-nov-2026, el banco de Android): un pedido real
    /// al modelo con las herramientas de crear y si paso
    /// (`asistente::probar_agente`). No es un ajuste.
    AsistenteProbarAgente,
    /// La caja de la clave de un proveedor (indice en `Proveedor::TODOS`).
    /// No es un ajuste: la clave va cifrada a su fichero, nunca al TOML.
    ClaveNube(u8),
    /// Borrar la clave guardada de un proveedor.
    BorrarClave(u8),
    /// Encender o apagar una funcion de Jev (`[jev]`, indice en
    /// `FUNCIONES_JEV`). La clave de TypeSafe va en `ClaveNube(CLAVE_JEV)`.
    JevFuncion(u8),
    /// La caja del ID de cliente de una conexion (indice en
    /// `conexiones::SERVICIOS`). Va cifrado a su fichero, nunca al TOML.
    ClienteConexion(u8),
    /// Conectar o desconectar una conexion (Google Drive...).
    Conexion(u8),
    /// **Los conectores del agente** (servidores MCP, Android `751dab1a`,
    /// `crate::conectores`): la caja de anadir uno. No son ajustes: viven
    /// en su JSON y sus secretos, cifrados, aparte.
    ConectorNuevo,
    /// Un conector, por su posicion en la lista: «Probar» o «Iniciar
    /// sesión», y su aspa (quitarlo, preguntando).
    Conector(u16),
    /// Como entra: sin nada, OAuth o cabecera con token.
    ConectorAuth(u16),
    /// La caja tapada de su token (cabecera). Va cifrado, nunca al TOML.
    ConectorToken(u16),
    /// La caja del `client_id` de OAuth puesto a mano.
    ConectorCliente(u16),
    /// Encender o apagar una herramienta: el conector y la herramienta.
    ConectorHerramienta(u16, u16),
    /// Una automatizacion del asistente, por su posicion en la lista: su
    /// interruptor y su aspa (13-oct). No es un ajuste: vive en su JSON.
    Automatizacion(u16),
    /// «Correr ahora» de una automatizacion a mano.
    CorrerAutomatizacion(u16),
    /// La fila de «ninguna todavia».
    SinAutomatizaciones,
    /// Una fila de Ajustes → Cuenta (`ajustes_cuenta`): entrar o salir, el
    /// plan, gestionar o un dispositivo. No es un ajuste: vive en la cuenta.
    Cuenta(u8),
    // Sincronizar
    Presencia,
    LoMioManda,
    // Integraciones (8-nov-2026)
    /// «Enviar a PixAgent» (`[integraciones] pixagent`).
    IntegracionPixAgent,
    /// Fijar en pantalla lo que vuelve de PixAgent.
    IntegracionPixAgentFijar,
    /// «⚡ Lectura veloz» (`[integraciones] lectura_veloz`).
    IntegracionLecturaVeloz,
    /// «Abrir carpetas con rustyfiles» (`[integraciones] rustyfiles`,
    /// 7-dic-2026).
    IntegracionRustyfiles,
    /// Abrir la pagina de una app (0 PixAgent, 1 Lectura Veloz, 2
    /// LetraSync Pro). No es un ajuste.
    IntegracionPagina(u8),
    /// Calculator PROMAX: abrir la app completa, si esta. No es un ajuste.
    IntegracionPromax,
    // Apps predeterminadas
    AbrirCon,
    Predeterminada,
    VistaRapida,
    // Apariencia
    /// El «Aspecto» (Android `ModoNoche`): Cosmos, Sistema, Claro, Oscuro o
    /// Automatico. Cosmos es `tema_cosmos`; lo demas, `modo_noche`.
    Aspecto,
    /// El estilo de color: el de siempre o Aurora (Android 0.220).
    EstiloColor,
    /// La «Vista principal» de la ventana del chat (Android PT5): Chat o
    /// Mesa (`vista_principal`).
    VistaPrincipal,
    /// El color del tema (Android 0.242): sus muestras redondas.
    ColorTema,
    // Avanzado
    Nivel,
    MedirFotogramas,
    Ritmo,
    Paneo,
    CorteMinimo,
    Beta,
    Fichero,
    /// **«Opciones avanzadas»** al final de una seccion (19-dic-2026): el
    /// interruptor que despliega lo poco usado ([`Clave::es_avanzada`]).
    /// No es un ajuste: vive en `Estado::avanzado`.
    VerAvanzado,
}

impl Clave {
    /// **Si es de las poco usadas**, que van plegadas al final de su seccion
    /// bajo «Opciones avanzadas» (19-dic-2026, el dueño: «pasar lo avanzado
    /// o poco usado a un apartado plegado», como Android). No se quita
    /// nada: el buscador las sigue encontrando y lleva a ellas desplegando.
    fn es_avanzada(self) -> bool {
        matches!(
            self,
            // General
            Clave::GruposVentanas
                | Clave::RendEquipo
                | Clave::RendOptimizacion(_)
                | Clave::RendAvisar
                | Clave::RendInercia
                | Clave::RendRecomendado
                | Clave::PdfNivel
                | Clave::FquFuncion(_)
                | Clave::PrivDestino(_)
                | Clave::PrivNadaMas
                | Clave::PrivCarpeta
                | Clave::PrivReportes
                // Captura
                | Clave::LimiteScroll
                | Clave::GifRitmo
                | Clave::GifRetardo
                | Clave::IconoSegundos
                | Clave::OcrLicencia
                | Clave::OcrCorregir
                | Clave::OcrVocabulario
                | Clave::OcrBorrar
                | Clave::Ignorado(_)
                | Clave::AnadirIgnorado
                | Clave::Region(_)
                // Lienzo
                | Clave::ImanEsquinas
                | Clave::ImanMedios
                | Clave::ImanCentros
                | Clave::ImanRadio
                | Clave::PredecirArrastre
                | Clave::CursorDibujado
                // Voz
                | Clave::VozQwen3Licencia
                | Clave::VozQwen3Borrar
                | Clave::VozVoskBorrar
                | Clave::LlamadaDosIdiomas
                | Clave::LlamadaSensibilidad
                | Clave::LlamadaTurnos
                | Clave::LlamadaAdelantar
                | Clave::LlamadaMuletillas
                // Asistente
                | Clave::JevFuncion(_)
                | Clave::AsistentePensar
                | Clave::AsistenteDocsNube
                | Clave::AsistenteRevisarVoz
                | Clave::AsistenteBorrarLocales
                | Clave::ClienteConexion(_)
                | Clave::Conexion(_)
                // Sincronizar, Integraciones, Pinear, Tareas
                | Clave::LoMioManda
                | Clave::IntegracionPixAgentFijar
                | Clave::IntegracionPagina(_)
                | Clave::PalabrasFabrica
                | Clave::AvisoAntes(_)
                | Clave::AvisoNoMolestar
                | Clave::AvisoSonido
        ) || self == Clave::Cuenta(crate::ajustes_cuenta::BORRAR)
    }

    /// Si tiene valor de fabrica al que volver. Las acciones (abrir algo) y
    /// lo que es una lista del usuario (sus programas, sus regiones) no.
    fn restablecible(self) -> bool {
        !matches!(
            self,
            Clave::Grupo
                | Clave::FquPreset(_)
                | Clave::EscalaInterfaz
                | Clave::GruposVentanas
                | Clave::SitioHerramientas
                | Clave::Carpeta
                | Clave::Ignorado(_)
                | Clave::AnadirIgnorado
                | Clave::Region(_)
                | Clave::Predeterminada
                | Clave::Fichero
                | Clave::VerAvanzado
                | Clave::PalabrasFabrica
                | Clave::ClaveNube(_)
                | Clave::BorrarClave(_)
                | Clave::ClienteConexion(_)
                | Clave::Conexion(_)
                | Clave::ConectorNuevo
                | Clave::Conector(_)
                | Clave::ConectorAuth(_)
                | Clave::ConectorToken(_)
                | Clave::ConectorCliente(_)
                | Clave::ConectorHerramienta(..)
                | Clave::Automatizacion(_)
                | Clave::CorrerAutomatizacion(_)
                | Clave::SinAutomatizaciones
                | Clave::OcrLicencia
                | Clave::OcrBorrar
                | Clave::VozQwen3Licencia
                | Clave::VozGamaBajar
                | Clave::VozQwen3Borrar
                | Clave::VozVoskBorrar
                | Clave::LlamadaModelo
                | Clave::LlamadaMicro
                | Clave::AsistenteBorrarLocales
                | Clave::AsistenteProbarAgente
                | Clave::PrivPolitica
                | Clave::PrivDestino(_)
                | Clave::PrivNadaMas
                | Clave::PrivCarpeta
                | Clave::PrivReportes
                | Clave::Cuenta(_)
                | Clave::IntegracionPagina(_)
                | Clave::IntegracionPromax
                | Clave::RendEquipo
                | Clave::RendRecomendado
        )
    }

    /// Las cajas de escribir que guardan con «Cambiar» o Intro (las
    /// palabras de una herramienta, de una urgencia y «Mi vocabulario»).
    fn es_de_palabras(self) -> bool {
        matches!(
            self,
            Clave::PalabrasDe(_) | Clave::PalabrasUrgencia(_) | Clave::OcrVocabulario
        )
    }
}

/// La caja de la clave de TypeSafe (Jev, 28-oct-2026) es una
/// `Clave::ClaveNube` mas, con este indice fuera de `Proveedor::TODOS`: asi
/// se pinta tapada, se guarda y se prueba por el mismo camino que las de
/// Claude y DeepSeek (y `BorrarClave(CLAVE_JEV)` la borra).
const CLAVE_JEV: u8 = u8::MAX;

/// La caja de la clave de Soniox (la voz en la nube de alta precision,
/// Android `b975f747`): otra `Clave::ClaveNube` fuera de `Proveedor::TODOS`,
/// como la de TypeSafe (`crate::clave_de_soniox`).
const CLAVE_SONIOX: u8 = u8::MAX - 1;

/// Las funciones de Jev de Ajustes, en orden: la funcion, su rotulo y su
/// ayuda.
const FUNCIONES_JEV: [(crate::jev::Funcion, &str, &str); 16] = [
    (
        crate::jev::Funcion::Reunion,
        "ajustes2-jev-reunion",
        "ajustes2-ayuda-jev-reunion",
    ),
    (
        crate::jev::Funcion::Anki,
        "ajustes2-jev-anki",
        "ajustes2-ayuda-jev-anki",
    ),
    (
        crate::jev::Funcion::Urgencia,
        "ajustes2-jev-urgencia",
        "ajustes2-ayuda-jev-urgencia",
    ),
    (
        crate::jev::Funcion::Modelo,
        "ajustes2-jev-modelo",
        "ajustes2-ayuda-jev-modelo",
    ),
    (
        crate::jev::Funcion::Temas,
        "ajustes2-jev-temas",
        "ajustes2-ayuda-jev-temas",
    ),
    (
        crate::jev::Funcion::TareasDichas,
        "ajustes2-jev-tareas-dichas",
        "ajustes2-ayuda-jev-tareas-dichas",
    ),
    (
        crate::jev::Funcion::UrgenciaEnVivo,
        "ajustes2-jev-urgencia-en-vivo",
        "ajustes2-ayuda-jev-urgencia-en-vivo",
    ),
    (
        crate::jev::Funcion::TemaOlvidado,
        "ajustes2-jev-tema-olvidado",
        "ajustes2-ayuda-jev-tema-olvidado",
    ),
    (
        crate::jev::Funcion::TiempoPorTema,
        "ajustes2-jev-tiempo-por-tema",
        "ajustes2-ayuda-jev-tiempo-por-tema",
    ),
    (
        crate::jev::Funcion::Decisiones,
        "ajustes2-jev-decisiones",
        "ajustes2-ayuda-jev-decisiones",
    ),
    (
        crate::jev::Funcion::PreguntasPendientes,
        "ajustes2-jev-preguntas-pendientes",
        "ajustes2-ayuda-jev-preguntas-pendientes",
    ),
    (
        crate::jev::Funcion::FechasAlHorario,
        "ajustes2-jev-fechas-al-horario",
        "ajustes2-ayuda-jev-fechas-al-horario",
    ),
    (
        crate::jev::Funcion::Dictado,
        "ajustes2-jev-dictado",
        "ajustes2-ayuda-jev-dictado",
    ),
    (
        crate::jev::Funcion::Repaso,
        "ajustes2-jev-repaso",
        "ajustes2-ayuda-jev-repaso",
    ),
    (
        crate::jev::Funcion::Navegar,
        "ajustes2-jev-navegar",
        "ajustes2-ayuda-jev-navegar",
    ),
    (
        crate::jev::Funcion::EnLaApp,
        "ajustes2-jev-en-la-app",
        "ajustes2-ayuda-jev-en-la-app",
    ),
];

/// El interruptor de una funcion de Jev en los ajustes.
fn jev_de(a: &mut pindesk_store::ajustes::Jev, f: crate::jev::Funcion) -> &mut bool {
    match f {
        crate::jev::Funcion::Reunion => &mut a.reunion,
        crate::jev::Funcion::Anki => &mut a.anki,
        crate::jev::Funcion::Urgencia => &mut a.urgencia,
        crate::jev::Funcion::Modelo => &mut a.modelo,
        crate::jev::Funcion::Temas => &mut a.temas,
        crate::jev::Funcion::TareasDichas => &mut a.tareas_dichas,
        crate::jev::Funcion::UrgenciaEnVivo => &mut a.urgencia_en_vivo,
        crate::jev::Funcion::TemaOlvidado => &mut a.tema_olvidado,
        crate::jev::Funcion::TiempoPorTema => &mut a.tiempo_por_tema,
        crate::jev::Funcion::Decisiones => &mut a.decisiones,
        crate::jev::Funcion::PreguntasPendientes => &mut a.preguntas_pendientes,
        crate::jev::Funcion::FechasAlHorario => &mut a.fechas_al_horario,
        crate::jev::Funcion::Dictado => &mut a.dictado,
        crate::jev::Funcion::Repaso => &mut a.repaso,
        crate::jev::Funcion::Navegar => &mut a.navegar,
        crate::jev::Funcion::EnLaApp => &mut a.en_la_app,
    }
}

/// El segundo idioma de las notas de voz que se ofrece (B6). Un codigo
/// escrito a mano que no este aqui sale como «ninguno» pero se respeta
/// mientras no se toque.
const SEGUNDOS_IDIOMAS: [(&str, &str); 4] = [
    ("", "ajustes-voz-ninguno"),
    ("en", "ajustes-voz-ingles"),
    ("es", "ajustes-voz-espanol"),
    ("pt", "ajustes-voz-portugues"),
];

/// Lo que las filas necesitan saber y no esta en `Ajustes`.
struct Contexto<'a> {
    t: &'a Catalogo,
    /// La carpeta de las capturas, para ensenarla y abrirla.
    carpeta: String,
    /// Las automatizaciones del asistente, leidas de su JSON al abrir y
    /// despues de cada cambio (no estan en `Ajustes`).
    automatizaciones: Vec<crate::automatizaciones::Resumen>,
    /// La escala de la interfaz del chat, en por ciento (del estado, no de
    /// `Ajustes`): se cambia al momento, sin esperar a cerrar.
    escala: u32,
}

/// Las automatizaciones de este PC, para la lista. Sin chat «Asistente»
/// todavia, ninguna (no se crea solo por mirar).
fn leer_automatizaciones(ubicacion: &Ubicacion) -> Vec<crate::automatizaciones::Resumen> {
    let raiz = ubicacion.raiz();
    let indice = pindesk_proyecto::almacen::Indice::leer(raiz);
    let Some(f) = indice.proyectos.iter().find(|f| f.es_asistente()) else {
        return Vec::new();
    };
    let aparato = codigo_del_equipo(raiz);
    match crate::automatizaciones::leer_de(&pindesk_proyecto::almacen::carpeta(raiz, &f.id)) {
        Ok(l) => crate::automatizaciones::resumenes(&l, &aparato),
        Err(e) => {
            tracing::warn!(%e, "ajustes: las automatizaciones no se entienden");
            Vec::new()
        }
    }
}

/// El codigo de este equipo (`K7Q2`), el de las automatizaciones nuevas.
fn codigo_del_equipo(raiz: &std::path::Path) -> String {
    let nombre = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PinDesk".into());
    pindesk_proyecto::identidad::Identidad::leer_o_crear(raiz, &nombre)
        .map(|i| i.yo.codigo())
        .unwrap_or_default()
}

/// Las filas de las automatizaciones: cada una con su interruptor y su
/// aspa; las «a mano», con «Correr ahora» debajo.
fn filas_de_automatizaciones(cx: &Contexto) -> Vec<(Clave, Fila)> {
    let t = cx.t;
    let mut v = vec![(
        Clave::Grupo,
        Fila::grupo(t.t("ajustes2-g-automatizaciones")),
    )];
    if cx.automatizaciones.is_empty() {
        v.push((
            Clave::SinAutomatizaciones,
            Fila {
                etiqueta: t.t("ajustes2-automatizaciones-vacio"),
                ayuda: t.t("ajustes2-ayuda-automatizaciones-vacio"),
                control: Control::Nada,
                cambiado: false,
                quitar: false,
                alto_de_textos: 0,
                anchos_de_control: Vec::new(),
            },
        ));
        return v;
    }
    for (i, r) in cx.automatizaciones.iter().enumerate() {
        let i = i as u16;
        let mut args = FluentArgs::new();
        let (ayuda, control) = match (&r.rota, &r.otro_aparato) {
            (Some(m), _) => {
                args.set("motivo", m.clone());
                (
                    t.t_args("ajustes2-automatizacion-rota", &args),
                    Control::Nada,
                )
            }
            (None, Some(ap)) => {
                args.set("aparato", ap.clone());
                (
                    format!(
                        "{} · {}",
                        r.detalle,
                        t.t_args("ajustes2-automatizacion-otro-aparato", &args)
                    ),
                    Control::Interruptor(r.activa),
                )
            }
            (None, None) => (r.detalle.clone(), Control::Interruptor(r.activa)),
        };
        v.push((
            Clave::Automatizacion(i),
            Fila {
                etiqueta: r.nombre.clone(),
                ayuda,
                control,
                cambiado: false,
                quitar: true,
                alto_de_textos: 0,
                anchos_de_control: Vec::new(),
            },
        ));
        if r.a_mano && r.otro_aparato.is_none() && r.rota.is_none() {
            v.push((
                Clave::CorrerAutomatizacion(i),
                Fila {
                    etiqueta: format!("▶ {}", r.nombre),
                    ayuda: r.detalle.clone(),
                    control: Control::Boton(t.t("ajustes2-automatizacion-correr")),
                    cambiado: false,
                    quitar: false,
                    alto_de_textos: 0,
                    anchos_de_control: Vec::new(),
                },
            ));
        }
    }
    v
}

/// **Ajustes › Asistente › Conectores** (Android `ConectoresPantalla`,
/// `751dab1a`): la caja de anadir uno (su direccion, o «Nombre https://…»)
/// y, por cada conector, su fila (estado, «Probar» o «Iniciar sesión» y su
/// aspa), como entra, la caja de su token o de su `client_id`, y una fila
/// por herramienta con su interruptor y su tipo. Solo si el catalogo la
/// deja ver (`agente.conectores`, oculta de fabrica).
fn filas_de_conectores(t: &Catalogo) -> Vec<(Clave, Fila)> {
    use crate::conectores as co;
    use pindesk_agente::conectores::Auth;
    let funcion = pindesk_agente::conectores::acciones::FUNCION;
    if !pindesk_cuenta::ve(funcion) {
        return Vec::new();
    }
    let fila = |clave: Clave, etiqueta: String, ayuda: String, control: Control, quitar: bool| {
        (
            clave,
            Fila {
                etiqueta,
                ayuda,
                control,
                cambiado: false,
                quitar,
                alto_de_textos: 0,
                anchos_de_control: Vec::new(),
            },
        )
    };
    let mut ayuda = format!(
        "{} {} {}",
        t.t("conectores-desc"),
        t.t("conectores-nombre-ayuda"),
        t.t("conectores-seguridad")
    );
    if let Some(aviso) = co::aviso_de_anadir() {
        ayuda = format!("⚠️ {} · {ayuda}", t.t(aviso));
    }
    if !pindesk_cuenta::puede(funcion) {
        ayuda = format!("{} {ayuda}", crate::hoja_pro::aviso_corto(funcion, t));
    }
    let mut v = vec![
        grupo(t, "conectores-titulo"),
        fila(
            Clave::ConectorNuevo,
            t.t("conectores-anadir"),
            ayuda,
            Control::Entrada {
                marcador: t.t("conectores-url"),
                boton: t.t("conectores-guardar"),
            },
            false,
        ),
    ];
    let lista = co::lista();
    if lista.is_empty() {
        v.push(fila(
            Clave::Grupo,
            t.t("conectores-vacio"),
            String::new(),
            Control::Nada,
            false,
        ));
    }
    for (i, c) in lista.iter().enumerate() {
        let i = i as u16;
        let boton = if co::pide_sesion(c) {
            "conectores-iniciar-sesion"
        } else {
            "conectores-probar"
        };
        v.push(fila(
            Clave::Conector(i),
            c.nombre.clone(),
            co::estado_texto(c, t),
            Control::Boton(t.t(boton)),
            true,
        ));
        v.push(fila(
            Clave::ConectorAuth(i),
            format!("{} · {}", c.nombre, t.t("conectores-auth")),
            String::new(),
            opcion(
                vec![
                    t.t("conectores-auth-ninguna"),
                    t.t("conectores-auth-oauth"),
                    t.t("conectores-auth-cabecera"),
                ],
                Auth::TODAS.iter().position(|a| *a == c.auth).unwrap_or(0),
            ),
            false,
        ));
        match c.auth {
            Auth::Cabecera => {
                let ayuda = match co::token_tapado(&c.id) {
                    Some(tapado) => {
                        let mut args = FluentArgs::new();
                        args.set("token", format!("{}: {tapado}", c.cabecera));
                        t.t_args("conectores-token-guardado", &args)
                    }
                    None => t.t("conectores-token-ayuda"),
                };
                v.push(fila(
                    Clave::ConectorToken(i),
                    format!("{} · {}", c.nombre, t.t("conectores-token")),
                    ayuda,
                    Control::Entrada {
                        marcador: t.t("ajustes2-clave-marcador"),
                        boton: t.t("ajustes2-conexion-guardar"),
                    },
                    false,
                ));
            }
            Auth::OAuth => {
                let ayuda = match &c.client_id {
                    Some(id) => id.clone(),
                    None => t.t("conectores-client-id-ayuda"),
                };
                v.push(fila(
                    Clave::ConectorCliente(i),
                    format!("{} · {}", c.nombre, t.t("conectores-client-id")),
                    ayuda,
                    Control::Entrada {
                        marcador: t.t("conectores-client-id"),
                        boton: t.t("ajustes2-conexion-guardar"),
                    },
                    false,
                ));
            }
            Auth::Ninguna => {}
        }
        for (j, h) in c.herramientas.iter().enumerate() {
            let titulo = h
                .titulo
                .clone()
                .filter(|x| !x.trim().is_empty())
                .unwrap_or_else(|| h.nombre.clone());
            let mut ayuda = t.t(co::tipo_de(h));
            let desc: String = h.descripcion.chars().take(160).collect();
            if !desc.trim().is_empty() {
                ayuda = format!("{ayuda} · {}", desc.trim());
            }
            v.push(fila(
                Clave::ConectorHerramienta(i, j as u16),
                format!("{} › {titulo}", c.nombre),
                ayuda,
                Control::Interruptor(!c.apagadas.contains(&h.nombre)),
                false,
            ));
        }
    }
    v
}

/// **Lo que se toca de un conector** en la lista: probar o iniciar sesion
/// (`Parte::Pulsar`), quitarlo preguntando (`Parte::Quitar`), como entra
/// (`Parte::Elegir`) y una herramienta (`Parte::Alternar`). Al momento:
/// no son ajustes.
fn tocar_conector(
    clave: Clave,
    parte: Parte,
    t: &Catalogo,
    hwnd: HWND,
    despertar: std::sync::Arc<dyn Fn() + Send + Sync>,
) {
    use crate::conectores as co;
    use pindesk_agente::conectores::Auth;
    let lista = co::lista();
    let de = |i: u16| lista.get(i as usize);
    match (clave, parte) {
        (Clave::Conector(i), Parte::Pulsar) => {
            let Some(c) = de(i) else { return };
            if co::ocupado(&c.id) {
                return;
            }
            if co::pide_sesion(c) {
                co::iniciar_sesion(&c.id, despertar);
            } else {
                co::probar(&c.id, despertar);
            }
        }
        (Clave::Conector(i), Parte::Quitar) => {
            let Some(c) = de(i) else { return };
            let mut args = FluentArgs::new();
            args.set("nombre", c.nombre.clone());
            let pregunta = t.t_args("conectores-quitar-pregunta", &args);
            if pindesk_shell::dialogo::confirmar_destructivo(
                hwnd,
                "PinDesk · Conectores",
                &pregunta,
            ) {
                co::quitar(&c.id, despertar);
            }
        }
        (Clave::ConectorAuth(i), Parte::Elegir(n)) => {
            let (Some(c), Some(a)) = (de(i), Auth::TODAS.get(n)) else {
                return;
            };
            co::poner_auth(&c.id, *a, despertar);
        }
        (Clave::ConectorHerramienta(i, j), Parte::Alternar) => {
            let Some(c) = de(i) else { return };
            let Some(h) = c.herramientas.get(j as usize) else {
                return;
            };
            co::encender(&c.id, &h.nombre, c.apagadas.contains(&h.nombre));
        }
        _ => {}
    }
}

/// **Lo que se toca de una automatizacion** en la lista: encender o apagar
/// (`Parte::Alternar`), borrarla preguntando (`Parte::Quitar`) o correrla
/// (`Parte::Pulsar`). Devuelve si cambio la lista (hay que releerla).
fn tocar_automatizacion(
    clave: Clave,
    parte: Parte,
    cx: &Contexto,
    ubicacion: &Ubicacion,
    hwnd: HWND,
) -> bool {
    use crate::automatizaciones as au;
    let (Clave::Automatizacion(i) | Clave::CorrerAutomatizacion(i)) = clave else {
        return false;
    };
    let Some(r) = cx.automatizaciones.get(i as usize) else {
        return false;
    };
    let raiz = ubicacion.raiz();
    let ahora = pindesk_shell::entorno::ahora_utc_ms();
    let aparato = codigo_del_equipo(raiz);
    let hecho = match (clave, parte) {
        (Clave::Automatizacion(_), Parte::Alternar) if r.rota.is_none() => {
            au::cambiar(raiz, &aparato, ahora, |l| {
                Ok(l.activar(&r.id, !r.activa, ahora))
            })
        }
        (Clave::Automatizacion(_), Parte::Quitar) => {
            let mut args = FluentArgs::new();
            args.set("nombre", r.nombre.clone());
            let pregunta = cx.t.t_args("ajustes2-automatizacion-borrar", &args);
            if !pindesk_shell::dialogo::confirmar_destructivo(
                hwnd,
                "PinDesk · Asistente",
                &pregunta,
            ) {
                return false;
            }
            au::cambiar(raiz, &aparato, ahora, |l| Ok(l.borrar(&r.id)))
        }
        (Clave::CorrerAutomatizacion(_), Parte::Pulsar) => {
            au::motor::a_mano(&r.id);
            return false;
        }
        _ => return false,
    };
    match hecho {
        Ok(cambio) => cambio,
        Err(e) => {
            tracing::warn!(%e, "ajustes: no se pudo cambiar la automatizacion");
            false
        }
    }
}

impl Contexto<'_> {
    fn n(&self, clave: &str, n: impl Into<fluent_bundle::FluentValue<'static>>) -> String {
        let mut args = FluentArgs::new();
        args.set("n", n.into());
        self.t.t_args(clave, &args)
    }
}

/// **Distinto del de fabrica**: lo que pone el punto azul.
fn distinto_de_fabrica(clave: Clave, a: &Ajustes) -> bool {
    match clave {
        // Los atajos se comparan por lo que valen, no por como estan
        // escritos: la tabla `[comandos]` puede nombrar un atajo igual al de
        // fabrica, o la vieja `[atajos]` decir lo mismo que la nueva.
        Clave::Comando(c) => Enlaces::de_ajustes(a).0.atajo_de(c) != Enlaces::default().atajo_de(c),
        _ if !clave.restablecible() => false,
        _ => {
            let mut copia = a.clone();
            restablecer(clave, &mut copia);
            copia != *a
        }
    }
}

/// Una fila de opcion, con el punto azul ya decidido.
fn op(
    a: &Ajustes,
    clave: Clave,
    etiqueta: String,
    ayuda: String,
    control: Control,
) -> (Clave, Fila) {
    (
        clave,
        Fila {
            etiqueta,
            ayuda,
            control,
            cambiado: distinto_de_fabrica(clave, a),
            quitar: matches!(clave, Clave::Ignorado(_) | Clave::Region(_)),
            alto_de_textos: 0,
            anchos_de_control: Vec::new(),
        },
    )
}

/// Que boton del «Aspecto» va elegido: Cosmos (el 0) si esta puesto, si no
/// el del dia o la noche.
fn eleccion_de_aspecto(a: &Ajustes) -> usize {
    if a.tema_cosmos {
        0
    } else {
        1 + ModoNoche::TODOS
            .iter()
            .position(|m| *m == a.modo_noche)
            .unwrap_or(0)
    }
}

/// **Las muestras del color del tema** (Android 0.242, `ColorDeTemaCard`):
/// el de siempre (con el acento del estilo puesto), el negro puro (negro,
/// con el anillo del color que pondria), el de Windows (su color de enfasis)
/// y los doce de la paleta, cada uno con su color de partida.
fn muestras_del_tema(a: &Ajustes, t: &Catalogo) -> Control {
    use pindesk_ui::ajustes::Muestra;
    let muestras = ColorTema::TODOS
        .into_iter()
        .map(|c| {
            let (relleno, anillo) = match c {
                ColorTema::DeSiempre => (
                    if a.estilo_color == EstiloColor::Aurora {
                        pindesk_ui::aurora::ESQUEMA_DIA.primary
                    } else {
                        0x2B5278
                    },
                    None,
                ),
                ColorTema::Negro => (0x000000, c.semilla_con(a.color_tema_ultimo, None)),
                ColorTema::DeWindows => (
                    pindesk_shell::entorno::color_de_acento().unwrap_or(0x0078D4),
                    None,
                ),
                otro => (otro.semilla().unwrap_or(0x808080), None),
            };
            Muestra {
                relleno,
                anillo,
                nombre: t.t(c.clave()),
            }
        })
        .collect();
    let elegida = ColorTema::TODOS
        .iter()
        .position(|c| *c == a.color_tema)
        .unwrap_or(0);
    Control::Muestras { muestras, elegida }
}

/// Pone lo elegido en «Funciones que uso» (la copia de la ventana; vale ya
/// en las demas ventanas porque `Copia::cambiar` lo publica).
fn poner_funciones_que_uso(a: &mut Ajustes, e: &Eleccion) {
    // A proposito: tambien la pantalla al abrir se respeta desde ahora.
    a.funciones_que_uso.elegir(e);
}

/// **«Funciones que uso»** (Android 0.278, `FuncionesQueUso`): los atajos
/// de un toque («Activar»), la pantalla al abrir (−/+ entre las de lo
/// encendido) y un interruptor por funcion. Ocultar es solo interfaz y no
/// borra nada.
fn filas_de_funciones_que_uso(a: &Ajustes, cx: &Contexto) -> Vec<(Clave, Fila)> {
    let t = cx.t;
    let tt = |k: &str| t.t(k);
    let e = a.funciones_que_uso.eleccion();
    let nombre_inicio = |i: Inicio| t.t(&i.clave_titulo());
    let resumen = |e: &Eleccion| {
        let mut x = FluentArgs::new();
        x.set("activas", e.activas().len());
        x.set("total", Funcion::TODAS.len());
        x.set("inicio", nombre_inicio(e.inicio_efectivo()));
        t.t_args("fqu-resumen", &x)
    };
    let actual = preset_de(&e);
    let mut v = vec![grupo(t, "fqu-titulo")];
    for (k, p) in Preset::TODOS.into_iter().enumerate() {
        let es = actual == Some(p);
        let titulo = tt(&p.clave_titulo());
        v.push(op(
            a,
            Clave::FquPreset(k as u8),
            if es { format!("✓ {titulo}") } else { titulo },
            if k == 0 {
                format!("{} {}", tt("fqu-desc"), resumen(&p.eleccion()))
            } else {
                resumen(&p.eleccion())
            },
            if es {
                Control::Nada
            } else {
                Control::Boton(tt("fqu-activar"))
            },
        ));
    }
    let posibles = e.inicios_posibles();
    let efectivo = e.inicio_efectivo();
    let n = posibles.iter().position(|i| *i == efectivo).unwrap_or(0);
    v.push(op(
        a,
        Clave::FquInicio,
        tt("fqu-al-abrir"),
        format!("{} · {}", resumen(&e), tt("fqu-nada-se-borra")),
        numero(
            n as u32,
            0,
            posibles.len().saturating_sub(1) as u32,
            1,
            nombre_inicio(efectivo),
        ),
    ));
    v.push(grupo(t, "fqu-funciones"));
    for (k, f) in Funcion::TODAS.into_iter().enumerate() {
        let usa = e.usa(f);
        let titulo = tt(&f.clave_titulo());
        let mut ayuda = tt(&f.clave_detalle());
        if !e.se_puede_apagar(f) {
            ayuda = format!("{ayuda} {}", tt("fqu-ultima"));
        }
        v.push(op(
            a,
            Clave::FquFuncion(k as u8),
            if usa {
                titulo
            } else {
                format!("{titulo} · {}", tt("fqu-oculta"))
            },
            ayuda,
            Control::Interruptor(usa),
        ));
    }
    v
}

fn grupo(t: &Catalogo, clave: &str) -> (Clave, Fila) {
    (Clave::Grupo, Fila::grupo(t.t(clave)))
}

fn numero(valor: u32, minimo: u32, maximo: u32, paso: u32, texto: String) -> Control {
    Control::Numero {
        valor,
        minimo,
        maximo,
        paso,
        texto,
    }
}

fn opcion(opciones: Vec<String>, elegida: usize) -> Control {
    Control::Opcion { opciones, elegida }
}

/// **El dibujo de «Tomar»** (Android `IconoDeTomarCard`, Ajustes › PDF):
/// su nombre y para que es, y los tres en tarjetas con su dibujo
/// ([`dibujar_tarjeta`]). Vale para todos los visores. Antes, el
/// interruptor que quita el boton del riel (Android `BotonesDeLosVisores`).
fn filas_del_icono_de_tomar(a: &Ajustes, cx: &Contexto) -> Vec<(Clave, Fila)> {
    use pindesk_store::ajustes::IconoDeTomar;
    let tt = |k: &str| cx.t.t(k);
    vec![
        (
            Clave::Grupo,
            Fila {
                etiqueta: tt("tomar-icono-titulo"),
                ayuda: tt("tomar-icono-desc"),
                control: Control::Nada,
                cambiado: false,
                quitar: false,
                alto_de_textos: 0,
                anchos_de_control: Vec::new(),
            },
        ),
        op(
            a,
            Clave::PdfBotonTomar,
            tt("tomar-boton-mostrar"),
            tt("tomar-boton-mostrar-desc"),
            Control::Interruptor(a.pdf.boton_de_tomar),
        ),
        op(
            a,
            Clave::PdfIconoTomar,
            tt("tomar-icono-titulo"),
            tt("tomar-icono-desc"),
            Control::Tarjetas {
                opciones: IconoDeTomar::TODOS
                    .iter()
                    .map(|i| pindesk_ui::ajustes::Tarjeta {
                        titulo: tt(i.clave_del_nombre()),
                        detalle: String::new(),
                    })
                    .collect(),
                elegida: a.pdf.icono_de_tomar.indice(),
            },
        ),
    ]
}

/// Licencia de los pesos de Indra (OpenRAIL-M modificada de Datalab).
const LICENCIA_INDRA: &str = "https://huggingface.co/datalab-to/indra-ocr/blob/main/LICENSE";

/// «Reconocer texto»: el motor de toda la app (`docs/ocr.md`). Indra se baja
/// solo al elegirlo, con la licencia de sus pesos dicha antes.
fn filas_de_ocr(a: &Ajustes, cx: &Contexto) -> Vec<(Clave, Fila)> {
    let t = cx.t;
    let tt = |k: &str| t.t(k);
    let raiz = crate::ocr_motor::raiz().unwrap_or_default();
    let bajado = crate::ocr_motor::indra_listo(&raiz);
    let mut v = vec![
        grupo(t, "ajustes2-g-ocr"),
        op(
            a,
            Clave::OcrMotor,
            tt("ajustes2-ocr-motor"),
            crate::ocr_motor::estado(t, &raiz, a.ocr.motor),
            opcion(
                vec![tt("ajustes2-ocr-windows"), tt("ajustes2-ocr-indra")],
                usize::from(a.ocr.motor == MotorOcr::Indra),
            ),
        ),
        op(
            a,
            Clave::OcrLicencia,
            tt("ajustes2-ocr-licencia"),
            tt("ajustes2-ayuda-ocr-licencia"),
            Control::Boton(tt("ajustes2-abrir")),
        ),
    ];
    if a.ocr.motor == MotorOcr::Indra || bajado {
        v.push(op(
            a,
            Clave::OcrCorregir,
            tt("ajustes2-ocr-corregir"),
            tt("ajustes2-ayuda-ocr-corregir"),
            Control::Interruptor(a.ocr.corregir),
        ));
        let terminos = pindesk_indra::lexico::Vocabulario::de_texto(&a.ocr.vocabulario).terminos;
        v.push(op(
            a,
            Clave::OcrVocabulario,
            tt("ajustes2-ocr-vocabulario"),
            if terminos.is_empty() {
                tt("ajustes2-ocr-vocabulario-ninguno")
            } else {
                terminos.join(", ")
            },
            Control::Entrada {
                marcador: tt("ajustes2-ocr-vocabulario-marcador"),
                boton: tt("ajustes2-palabras-cambiar"),
            },
        ));
    }
    if bajado {
        v.push(op(
            a,
            Clave::OcrBorrar,
            tt("ajustes2-ocr-borrar"),
            tt("ajustes2-ayuda-ocr-borrar"),
            Control::Boton(tt("ajustes2-ocr-borrar-boton")),
        ));
    }
    v
}

/// **El motor de voz** (Android `45d9962e`): toda la app oye con el mismo,
/// de gama alta o baja (`motor_de_voz`); con lo que falta por bajar, su
/// fila para bajarlo. Qwen3-ASR conserva su licencia y su borrar.
fn filas_de_motor_de_voz(a: &Ajustes, cx: &Contexto) -> Vec<(Clave, Fila)> {
    let t = cx.t;
    let tt = |k: &str| t.t(k);
    let raiz = crate::ocr_motor::raiz().unwrap_or_default();
    let idiomas = crate::motor_de_voz::idiomas(a, t.idioma());
    let mut v = vec![op(
        a,
        Clave::VozGama,
        tt("ajustes2-voz-gama"),
        crate::motor_de_voz::estado(t, &raiz, &idiomas),
        opcion(
            crate::motor_de_voz::opciones(t),
            crate::motor_de_voz::indice(&a.voz.gama),
        ),
    )];
    let falta = crate::motor_de_voz::falta(&raiz, &idiomas);
    if !falta.nada() && !crate::motor_de_voz::bajando() {
        let mut args = FluentArgs::new();
        args.set(
            "megas",
            crate::motor_de_voz::megas_que_faltan(&raiz, &falta) as i64,
        );
        v.push(op(
            a,
            Clave::VozGamaBajar,
            tt("ajustes2-voz-gama-bajar"),
            t.t_args("ajustes2-ayuda-voz-gama-bajar", &args),
            Control::Boton(tt("ajustes2-voz-gama-bajar-boton")),
        ));
    }
    v.push(op(
        a,
        Clave::VozQwen3Licencia,
        tt("ajustes2-voz-qwen3-licencia"),
        tt("ajustes2-ayuda-voz-qwen3-licencia"),
        Control::Boton(tt("ajustes2-abrir")),
    ));
    if crate::voz_motor::qwen3_bajado_algo(&raiz) {
        v.push(op(
            a,
            Clave::VozQwen3Borrar,
            tt("ajustes2-voz-qwen3-borrar"),
            tt("ajustes2-ayuda-voz-qwen3-borrar"),
            Control::Boton(tt("ajustes2-ocr-borrar-boton")),
        ));
    }
    if crate::voz_en_vivo::algo_bajado(&raiz) {
        v.push(op(
            a,
            Clave::VozVoskBorrar,
            tt("ajustes2-voz-vosk-borrar"),
            tt("ajustes2-ayuda-voz-vosk-borrar"),
            Control::Boton(tt("ajustes2-ocr-borrar-boton")),
        ));
    }
    v
}

/// **La llamada con IA: el oido** (Android `757db20a` y siguientes, la
/// tarjeta `OidoDeLaLlamadaCard`): con que se oye, el modelo y bajarlo ya,
/// probar el microfono, con que voz habla, interrumpirla y los turnos.
fn filas_de_la_llamada(a: &Ajustes, cx: &Contexto) -> Vec<(Clave, Fila)> {
    let t = cx.t;
    let tt = |k: &str| t.t(k);
    let raiz = crate::ocr_motor::raiz().unwrap_or_default();
    let idioma = t.idioma();
    let l = &a.llamada;
    let segundo = crate::ajustes_voz::segundo_idioma(a, idioma);
    let (modelo, falta) = crate::ajustes_voz::estado_del_modelo(
        t,
        &raiz,
        idioma,
        segundo.as_deref(),
        &l.oido,
        l.turnos_listos,
    );
    let voces = crate::ajustes_voz::voces(t, &raiz, idioma);
    let elegida = voces.iter().position(|(g, _)| *g == l.voz).unwrap_or(0);
    let mut v = vec![
        grupo(t, "ajustes2-g-llamada"),
        op(
            a,
            Clave::LlamadaOido,
            tt("ajustes2-llamada-oido"),
            crate::ajustes_voz::estado_del_oido(t, &raiz, idioma, &l.oido),
            opcion(
                crate::ajustes_voz::opciones_del_oido(t),
                crate::ajustes_voz::indice_del_oido(&l.oido),
            ),
        ),
        op(
            a,
            Clave::LlamadaModelo,
            tt("ajustes2-llamada-modelo"),
            modelo,
            if falta && !crate::ajustes_voz::bajando() {
                Control::Boton(tt("ajustes2-llamada-bajar"))
            } else {
                Control::Nada
            },
        ),
        op(
            a,
            Clave::LlamadaMicro,
            tt("ajustes2-llamada-micro"),
            crate::ajustes_voz::linea_del_micro(t),
            Control::Boton(if crate::ajustes_voz::probando() {
                tt("ajustes2-llamada-micro-parar")
            } else {
                tt("ajustes2-llamada-micro-probar")
            }),
        ),
        op(
            a,
            Clave::LlamadaDosIdiomas,
            tt("ajustes2-llamada-dos-idiomas"),
            tt("ajustes2-ayuda-llamada-dos-idiomas"),
            Control::Interruptor(l.dos_idiomas),
        ),
        op(
            a,
            Clave::LlamadaVoz,
            tt("ajustes2-llamada-voz"),
            tt("ajustes2-ayuda-llamada-voz"),
            opcion(voces.into_iter().map(|(_, r)| r).collect(), elegida),
        ),
        op(
            a,
            Clave::LlamadaInterrumpir,
            tt("ajustes2-llamada-interrumpir"),
            tt("ajustes2-ayuda-llamada-interrumpir"),
            Control::Interruptor(l.interrumpir),
        ),
    ];
    if l.interrumpir {
        v.push(op(
            a,
            Clave::LlamadaSensibilidad,
            tt("ajustes2-llamada-sensibilidad"),
            tt("ajustes2-ayuda-llamada-sensibilidad"),
            opcion(
                vec![
                    tt("ajustes2-llamada-sens-baja"),
                    tt("ajustes2-llamada-sens-normal"),
                    tt("ajustes2-llamada-sens-alta"),
                ],
                usize::from(l.sensibilidad.min(2)),
            ),
        ));
    }
    v.extend([
        op(
            a,
            Clave::LlamadaTurnos,
            tt("ajustes2-llamada-turnos"),
            tt("ajustes2-ayuda-llamada-turnos"),
            Control::Interruptor(l.turnos_listos),
        ),
        op(
            a,
            Clave::LlamadaAdelantar,
            tt("ajustes2-llamada-adelantar"),
            tt("ajustes2-ayuda-llamada-adelantar"),
            Control::Interruptor(l.adelantar),
        ),
        op(
            a,
            Clave::LlamadaMuletillas,
            tt("ajustes2-llamada-muletillas"),
            tt("ajustes2-ayuda-llamada-muletillas"),
            Control::Interruptor(l.muletillas),
        ),
    ]);
    v
}

/// **Privacidad y datos** (1-nov-2026, lo del movil para las tiendas; al
/// final de «General»): la politica, lo que sale de este PC y adonde (cada
/// uno con su boton a donde se enciende o se apaga), donde viven los datos
/// y los reportes de la IA. Lo dice `privacidad`.
fn filas_de_privacidad(a: &Ajustes, cx: &Contexto) -> Vec<(Clave, Fila)> {
    let t = cx.t;
    let tt = |k: &str| t.t(k);
    let mut v = vec![
        grupo(t, "ajustes2-g-privacidad"),
        op(
            a,
            Clave::PrivPolitica,
            tt("ajustes2-priv-politica"),
            tt("ajustes2-ayuda-priv-politica"),
            Control::Boton(tt("ajustes2-abrir")),
        ),
        grupo(t, "ajustes2-g-privacidad-sale"),
    ];
    for (i, d) in crate::privacidad::DESTINOS.iter().enumerate() {
        let control = match d.ajustes {
            Some(_) => Control::Boton(tt("ajustes2-priv-ver-ajustes")),
            None => Control::Nada,
        };
        v.push(op(
            a,
            Clave::PrivDestino(i as u8),
            d.que(t),
            d.adonde_y_cuando(t),
            control,
        ));
    }
    v.push(op(
        a,
        Clave::PrivNadaMas,
        tt("ajustes2-priv-nada-mas"),
        tt("ajustes2-ayuda-priv-nada-mas"),
        Control::Nada,
    ));
    v.push(grupo(t, "ajustes2-g-privacidad-datos"));
    let raiz = crate::ocr_motor::raiz().unwrap_or_default();
    let mut args = FluentArgs::new();
    args.set("carpeta", raiz.display().to_string());
    v.push(op(
        a,
        Clave::PrivCarpeta,
        tt("ajustes2-priv-carpeta"),
        t.t_args("ajustes2-ayuda-priv-carpeta", &args),
        Control::Boton(tt("ajustes2-abrir")),
    ));
    let reportes = crate::privacidad::leer(&raiz).len();
    if reportes > 0 {
        v.push(op(
            a,
            Clave::PrivReportes,
            tt("ajustes2-priv-reportes"),
            cx.n("ajustes2-ayuda-priv-reportes", reportes as u32),
            Control::Boton(tt("ajustes2-abrir")),
        ));
    }
    v
}

/// La seccion de Ajustes de un destino de `privacidad` («asistente»…).
/// **Ajustes → Integraciones** (8-nov-2026): cada app con lo que hace, si
/// esta en este equipo, su interruptor y su pagina. PixAgent solo con el
/// asistente en el catalogo y Lectura Veloz con los visores (la edicion
/// restringida); LetraSync Pro es del movil, y aqui solo se dice.
fn filas_de_integraciones(a: &Ajustes, cx: &Contexto) -> Vec<(Clave, Fila)> {
    let t = cx.t;
    let tt = |k: &str| t.t(k);
    let con = |clave: &str, estado: String| {
        let mut args = FluentArgs::new();
        args.set("estado", estado);
        t.t_args(clave, &args)
    };
    let mut v = vec![grupo(t, "ajustes2-g-integraciones")];
    if pindesk_cuenta::ve(pindesk_cuenta::ids::ASISTENTE) {
        let estado = crate::pixagent::rotulo(t, crate::pixagent::visto().as_ref());
        v.push(op(
            a,
            Clave::IntegracionPixAgent,
            tt("integraciones-pixagent"),
            con("integraciones-pixagent-ayuda", estado),
            Control::Interruptor(a.integraciones.pixagent),
        ));
        if a.integraciones.pixagent {
            v.push(op(
                a,
                Clave::IntegracionPixAgentFijar,
                tt("integraciones-pixagent-fijar"),
                tt("integraciones-pixagent-fijar-ayuda"),
                Control::Interruptor(a.integraciones.pixagent_fijar),
            ));
        }
        v.push(op(
            a,
            Clave::IntegracionPagina(0),
            tt("integraciones-pagina-pixagent"),
            pindesk_pixagent::REPOSITORIO.to_string(),
            Control::Boton(tt("integraciones-abrir-pagina")),
        ));
    }
    if pindesk_cuenta::ve(pindesk_cuenta::ids::VISORES) {
        let estado = if crate::integraciones::lectura_veloz_instalada() {
            tt("integraciones-instalada")
        } else {
            tt("integraciones-no-encontrada")
        };
        v.push(op(
            a,
            Clave::IntegracionLecturaVeloz,
            tt("integraciones-lectura-veloz"),
            con("integraciones-lectura-veloz-ayuda", estado),
            Control::Interruptor(a.integraciones.lectura_veloz),
        ));
        v.push(op(
            a,
            Clave::IntegracionPagina(1),
            tt("integraciones-pagina-lectura-veloz"),
            crate::integraciones::ENLACE_LECTURA_VELOZ.to_string(),
            Control::Boton(tt("integraciones-abrir-pagina")),
        ));
    }
    // rustyfiles (7-dic-2026): «Mostrar en carpeta» y las carpetas, alli.
    let rustyfiles = pindesk_shell::abrir::rustyfiles_instalado().is_some();
    v.push(op(
        a,
        Clave::IntegracionRustyfiles,
        tt("integraciones-rustyfiles"),
        con(
            "integraciones-rustyfiles-ayuda",
            if rustyfiles {
                tt("integraciones-instalada")
            } else {
                tt("integraciones-no-encontrada")
            },
        ),
        Control::Interruptor(pindesk_explorador::interruptor(
            a.integraciones.rustyfiles,
            rustyfiles,
        )),
    ));
    v.push(op(
        a,
        Clave::IntegracionPagina(2),
        tt("integraciones-letrasync"),
        tt("integraciones-letrasync-ayuda"),
        Control::Boton(tt("integraciones-abrir-pagina")),
    ));
    // Calculator PROMAX: sus cuentas van siempre dentro (`= 2x+3=7` en un
    // chat, `p = ...` en Flow, el asistente); la app completa, si esta.
    let (ayuda, control) = fila_de_promax(t, pindesk_calculadora::app::instalada().as_deref());
    v.push(op(
        a,
        Clave::IntegracionPromax,
        tt("integracion-promax"),
        ayuda,
        control,
    ));
    v
}

/// Lo que dice la fila de Calculator PROMAX y su boton: «Abrir» con la app
/// instalada en `exe`; sin ella, solo se dice donde se busco.
fn fila_de_promax(t: &Catalogo, exe: Option<&std::path::Path>) -> (String, Control) {
    let detalle = t.t("integracion-promax-detalle");
    match exe {
        Some(exe) => {
            let mut args = FluentArgs::new();
            args.set("ruta", exe.display().to_string());
            (
                format!(
                    "{detalle} {}",
                    t.t_args("integracion-promax-instalada", &args)
                ),
                Control::Boton(t.t("ajustes2-abrir")),
            )
        }
        None => (
            format!("{detalle} {}", t.t("integracion-promax-sin-app")),
            Control::Nada,
        ),
    }
}

fn seccion_de_destino(d: &crate::privacidad::Destino) -> Option<Seccion> {
    let nombre = d.ajustes?;
    SECCIONES.into_iter().find(|s| s.nombre() == nombre)
}

/// Las filas de una seccion, con la clave de lo que hay detras de cada una.
/// **Ajustes → General → Rendimiento** (Android v0.200): este equipo (su
/// gama por su procesador y su grafica, y por que), el ahorro de energia,
/// cada optimizacion por su nombre (automatica, activada o desactivada, con
/// lo que haria lo automatico aqui), «Avisar si va lento» y «Recomendado
/// para este equipo».
fn filas_de_rendimiento(a: &Ajustes, cx: &Contexto) -> Vec<(Clave, Fila)> {
    use pindesk_store::ajustes::Eleccion;
    use pindesk_ui::ahorro::Ahorro;
    use pindesk_ui::rendimiento::{Gama, OPTIMIZACIONES};
    let t = cx.t;
    let tt = |k: &str| t.t(k);
    let equipo = crate::va_lento::equipo();
    let mut ayuda = if equipo.procesador.is_empty() && equipo.grafica.is_empty() {
        tt("rend-sin-nombres")
    } else {
        let mut x = FluentArgs::new();
        x.set("procesador", equipo.procesador.clone());
        x.set("grafica", equipo.grafica.clone());
        t.t_args("rend-chip-y-grafica", &x)
    };
    for r in &equipo.razones {
        ayuda = format!("{ayuda} · {}", crate::va_lento::texto_de_razon(*r, t));
    }
    let mut v = vec![
        grupo(t, "ajustes2-g-rendimiento"),
        op(
            a,
            Clave::RendEquipo,
            tt(match equipo.gama {
                Gama::Alta => "rend-equipo-alta",
                Gama::Media => "rend-equipo-media",
                Gama::Baja => "rend-equipo-baja",
            }),
            ayuda,
            Control::Nada,
        ),
        op(
            a,
            Clave::Ahorro,
            tt("ajustes2-ahorro"),
            tt("ajustes2-ayuda-ahorro"),
            opcion(
                vec![
                    tt("ajustes-nivel-auto"),
                    tt("ajustes-ahorro-siempre"),
                    tt("ajustes-ahorro-nunca"),
                ],
                match a.rendimiento.ahorro {
                    PreferenciaAhorro::Auto => 0,
                    PreferenciaAhorro::Siempre => 1,
                    PreferenciaAhorro::Nunca => 2,
                },
            ),
        ),
    ];
    let automatico = pindesk_ui::ahorro::automatico();
    for (i, o) in OPTIMIZACIONES.iter().enumerate() {
        let aqui = if o.bandera == Ahorro::DETALLE {
            "rend-auto-segun"
        } else if automatico.contiene(o.bandera) {
            "rend-auto-si"
        } else {
            "rend-auto-no"
        };
        v.push(op(
            a,
            Clave::RendOptimizacion(i as u8),
            tt(&format!("rend-o-{}", o.id)),
            format!("{} · {}", tt(&format!("rend-o-{}-desc", o.id)), tt(aqui)),
            opcion(
                vec![
                    tt("rend-automatico"),
                    tt("rend-activada"),
                    tt("rend-desactivada"),
                ],
                match a.rendimiento.optimizaciones.de(o.id) {
                    Eleccion::Auto => 0,
                    Eleccion::Si => 1,
                    Eleccion::No => 2,
                },
            ),
        ));
    }
    v.push(op(
        a,
        Clave::RendAvisar,
        tt("rend-avisar"),
        tt("rend-avisar-desc"),
        Control::Interruptor(a.rendimiento.avisar_si_va_lento),
    ));
    v.push(op(
        a,
        Clave::RendInercia,
        tt("rend-inercia"),
        tt("rend-inercia-desc"),
        Control::Interruptor(a.rendimiento.inercia_planos),
    ));
    let rec = crate::va_lento::recomendado(&crate::va_lento::recuerdo().lentitudes);
    let nombres: Vec<String> = OPTIMIZACIONES
        .iter()
        .filter(|o| rec.de(o.id) == Eleccion::Si)
        .map(|o| tt(&format!("rend-o-{}", o.id)))
        .collect();
    let ayuda = if nombres.is_empty() {
        tt("rend-recomendado-nada")
    } else {
        let mut x = FluentArgs::new();
        x.set("lista", nombres.join(", "));
        t.t_args("rend-recomendado-activa", &x)
    };
    v.push(op(
        a,
        Clave::RendRecomendado,
        tt("rend-recomendado"),
        ayuda,
        if a.rendimiento.optimizaciones == rec {
            Control::Nada
        } else {
            Control::Boton(tt("rend-recomendado-boton"))
        },
    ));
    v
}

fn filas_de_seccion(s: Seccion, a: &Ajustes, cx: &Contexto) -> Vec<(Clave, Fila)> {
    let t = cx.t;
    let tt = |k: &str| t.t(k);
    match s {
        Seccion::Cuenta => crate::ajustes_cuenta::filas(t)
            .into_iter()
            .map(|(n, f)| {
                let clave = if n == u8::MAX {
                    Clave::Grupo
                } else {
                    Clave::Cuenta(n)
                };
                (clave, f)
            })
            .collect(),
        Seccion::General => vec![
            grupo(t, "ajustes2-g-arranque"),
            op(
                a,
                Clave::Arranque,
                tt("ajustes-arranque"),
                tt("ajustes2-ayuda-arranque"),
                Control::Interruptor(a.arranque_con_windows),
            ),
            op(
                a,
                Clave::Idioma,
                tt("ajustes-idioma"),
                tt("ajustes2-ayuda-idioma"),
                // Catorce idiomas no caben en botones seguidos: «−» y «+»
                // los recorren, cada uno con su nombre en su lengua («日本語»,
                // «العربية»): quien no entiende el actual encuentra el suyo.
                numero(
                    indice_de_idioma(a.idioma),
                    0,
                    PreferenciaIdioma::opciones().count() as u32 - 1,
                    1,
                    nombre_de_preferencia(a.idioma, cx.t),
                ),
            ),
            grupo(t, "ajustes2-g-ventanas"),
            op(
                a,
                Clave::EscalaInterfaz,
                tt("ajustes2-escala"),
                tt("ajustes2-ayuda-escala"),
                numero(
                    cx.escala,
                    pindesk_ui::chat::ESCALAS[0],
                    pindesk_ui::chat::ESCALAS[pindesk_ui::chat::ESCALAS.len() - 1],
                    // El paso de verdad es el escalon de la lista: lo da
                    // `escala_tras`, no este numero.
                    1,
                    format!("{} %", cx.escala),
                ),
            ),
            op(
                a,
                Clave::GruposVentanas,
                tt("ajustes2-grupos-ventanas"),
                tt("ajustes2-ayuda-grupos-ventanas"),
                Control::Boton(tt("ajustes2-abrir")),
            ),
        ]
        .into_iter()
        .chain(filas_de_rendimiento(a, cx))
        .chain([
            grupo(t, "ajustes2-g-pdf"),
            op(
                a,
                Clave::PdfAligerar,
                tt("ajustes-pdf-aligerar"),
                tt("ajustes2-ayuda-pdf-aligerar"),
                Control::Interruptor(a.pdf.aligerar_al_entrar),
            ),
            op(
                a,
                Clave::PdfNivel,
                tt("ajustes2-pdf-nivel"),
                tt("ajustes2-ayuda-pdf-nivel"),
                opcion(
                    vec![
                        tt("ajustes-pdf-nivel-sin-perdida"),
                        tt("ajustes-pdf-nivel-equilibrado"),
                        tt("ajustes-pdf-nivel-pequeno"),
                        tt("ajustes-pdf-nivel-extremo"),
                    ],
                    match a.pdf.nivel {
                        NivelPdf::SinPerdida => 0,
                        NivelPdf::Equilibrado => 1,
                        NivelPdf::Pequeno => 2,
                        NivelPdf::Extremo => 3,
                    },
                ),
            ),
        ])
        .chain(filas_del_icono_de_tomar(a, cx))
        .chain(filas_de_funciones_que_uso(a, cx))
        .chain(filas_de_privacidad(a, cx))
        .collect(),
        Seccion::Captura => {
            let mut v = vec![
                grupo(t, "ajustes2-g-al-capturar"),
                op(
                    a,
                    Clave::RetardoCaptura,
                    tt("ajustes2-retardo"),
                    tt("ajustes2-ayuda-retardo"),
                    numero(
                        a.retardo_captura_s,
                        0,
                        30,
                        1,
                        cx.n("ajustes2-u-s", a.retardo_captura_s),
                    ),
                ),
                op(
                    a,
                    Clave::Color,
                    tt("ajustes2-color"),
                    tt("ajustes2-ayuda-color"),
                    opcion(
                        vec!["HEX".into(), "RGB".into(), "HSL".into()],
                        match a.formato_color {
                            FormatoColor::Hex => 0,
                            FormatoColor::Rgb => 1,
                            FormatoColor::Hsl => 2,
                        },
                    ),
                ),
                op(
                    a,
                    Clave::LimiteScroll,
                    tt("ajustes2-scroll"),
                    tt("ajustes2-ayuda-scroll"),
                    numero(
                        a.limite_scroll_px,
                        2_000,
                        100_000,
                        2_000,
                        cx.n("ajustes2-u-px", a.limite_scroll_px),
                    ),
                ),
                grupo(t, "ajustes2-g-gif"),
                op(
                    a,
                    Clave::GifRitmo,
                    tt("ajustes2-gif-ritmo"),
                    tt("ajustes2-ayuda-gif-ritmo"),
                    numero(a.gif.por_segundo, 5, 30, 5, a.gif.por_segundo.to_string()),
                ),
                op(
                    a,
                    Clave::GifRetardo,
                    tt("ajustes2-gif-retardo"),
                    tt("ajustes2-ayuda-gif-retardo"),
                    numero(
                        a.gif.retardo_s,
                        0,
                        10,
                        1,
                        cx.n("ajustes2-u-s", a.gif.retardo_s),
                    ),
                ),
                grupo(t, "ajustes2-g-guardar"),
                op(
                    a,
                    Clave::Carpeta,
                    tt("ajustes2-carpeta"),
                    cx.carpeta.clone(),
                    Control::Boton(tt("ajustes2-abrir")),
                ),
                op(
                    a,
                    Clave::Caducidad,
                    tt("ajustes2-caducidad"),
                    tt("ajustes2-ayuda-caducidad"),
                    numero(
                        a.capturas.dias_caducidad,
                        0,
                        90,
                        1,
                        if a.capturas.dias_caducidad == 0 {
                            tt("ajustes2-nunca")
                        } else {
                            cx.n("ajustes2-u-dias", a.capturas.dias_caducidad)
                        },
                    ),
                ),
                grupo(t, "ajustes2-g-bandeja"),
                op(
                    a,
                    Clave::PestanaBandeja,
                    tt("ajustes2-pestana-bandeja"),
                    tt("ajustes2-ayuda-pestana-bandeja"),
                    Control::Interruptor(a.capturas.pestana_bandeja),
                ),
                op(
                    a,
                    Clave::GuardarCopiado,
                    tt("ajustes2-guardar-copiado"),
                    tt("ajustes2-ayuda-guardar-copiado"),
                    Control::Interruptor(a.capturas.guardar_copiado),
                ),
                op(
                    a,
                    Clave::Apilar,
                    tt("ajustes2-agrupar-bandeja"),
                    tt("ajustes2-ayuda-agrupar-bandeja"),
                    Control::Interruptor(a.capturas.apilar_segundos != 0),
                ),
                op(
                    a,
                    Clave::IconoSegundos,
                    tt("ajustes2-destello"),
                    tt("ajustes2-ayuda-destello"),
                    numero(
                        a.capturas.icono_segundos,
                        0,
                        60,
                        1,
                        if a.capturas.icono_segundos == 0 {
                            tt("ajustes2-siempre")
                        } else {
                            cx.n("ajustes2-u-s", a.capturas.icono_segundos)
                        },
                    ),
                ),
            ];
            v.extend(filas_de_ocr(a, cx));
            v.push(grupo(t, "ajustes2-g-ignorados"));
            for (i, programa) in a.ignorar_programas.iter().enumerate() {
                v.push(op(
                    a,
                    Clave::Ignorado(i),
                    programa.clone(),
                    tt("ajustes2-ayuda-ignorado"),
                    Control::Nada,
                ));
            }
            v.push(op(
                a,
                Clave::AnadirIgnorado,
                tt("ajustes2-anadir-programa"),
                tt("ajustes2-ayuda-anadir-programa"),
                Control::Entrada {
                    marcador: "programa.exe".into(),
                    boton: tt("ajustes2-anadir"),
                },
            ));
            // Las regiones guardadas solo salen si hay alguna: se crean
            // desde la captura, no desde aqui.
            if !a.regiones.is_empty() {
                v.push(grupo(t, "ajustes2-g-regiones"));
                for (i, r) in a.regiones.iter().enumerate() {
                    let mut args = FluentArgs::new();
                    args.set("x", r.x);
                    args.set("y", r.y);
                    args.set("ancho", r.ancho);
                    args.set("alto", r.alto);
                    v.push(op(
                        a,
                        Clave::Region(i),
                        r.nombre.clone(),
                        t.t_args("ajustes2-ayuda-region", &args),
                        Control::Atajo {
                            texto: r
                                .atajo
                                .clone()
                                .filter(|s| !s.trim().is_empty())
                                .unwrap_or_else(|| tt("ajustes-sin-atajo")),
                            choca: false,
                        },
                    ));
                }
            }
            v
        }
        Seccion::Lienzo => {
            let mut v = vec![
                grupo(t, "ajustes2-g-iman"),
                op(
                    a,
                    Clave::ImanActivo,
                    tt("ajustes-iman"),
                    tt("ajustes2-ayuda-iman"),
                    Control::Interruptor(a.enganche.activo),
                ),
                op(
                    a,
                    Clave::ImanEsquinas,
                    tt("ajustes-iman-esquinas"),
                    tt("ajustes2-ayuda-iman-esquinas"),
                    Control::Interruptor(a.enganche.esquinas),
                ),
                op(
                    a,
                    Clave::ImanMedios,
                    tt("ajustes-iman-medios"),
                    tt("ajustes2-ayuda-iman-medios"),
                    Control::Interruptor(a.enganche.medios),
                ),
                op(
                    a,
                    Clave::ImanCentros,
                    tt("ajustes-iman-centros"),
                    tt("ajustes2-ayuda-iman-centros"),
                    Control::Interruptor(a.enganche.centros),
                ),
                op(
                    a,
                    Clave::ImanRadio,
                    tt("ajustes2-iman-radio"),
                    tt("ajustes2-ayuda-iman-radio"),
                    // Por debajo de 6 px el iman no llega a nada; por encima
                    // de 40 agarra cosas que no estabas mirando.
                    numero(
                        a.enganche.radio_px as u32,
                        6,
                        40,
                        2,
                        cx.n("ajustes2-u-px", a.enganche.radio_px as u32),
                    ),
                ),
                // Con el iman porque es donde se busca, pero es otra cosa y
                // tiene su propio interruptor: el iman es de trazar; esto,
                // de mover lo ya dibujado. De fabrica apagadas.
                op(
                    a,
                    Clave::GuiasAlMover,
                    tt("ajustes2-guias-mover"),
                    tt("ajustes2-ayuda-guias-mover"),
                    Control::Interruptor(a.guias.activo),
                ),
                // Lo que pega lo arrastrado al cursor (11-nov-2026): la
                // prediccion, encendida de fabrica, y el cursor dibujado,
                // apagado (ver `prediccion_arrastre`).
                op(
                    a,
                    Clave::PredecirArrastre,
                    tt("ajustes2-predecir-arrastre"),
                    tt("ajustes2-ayuda-predecir-arrastre"),
                    Control::Interruptor(a.arrastre.predecir),
                ),
                op(
                    a,
                    Clave::CursorDibujado,
                    tt("ajustes2-cursor-dibujado"),
                    tt("ajustes2-ayuda-cursor-dibujado"),
                    Control::Interruptor(a.arrastre.cursor_dibujado),
                ),
                grupo(t, "ajustes2-g-trazo"),
                op(
                    a,
                    Clave::Suavizado,
                    tt("ajustes2-suavizado"),
                    tt("ajustes2-ayuda-suavizado"),
                    opcion(
                        vec!["Excalidraw".into(), tt("ajustes2-suavizado-natural")],
                        match a.tinta.suavizado {
                            Suavizado::Excalidraw => 0,
                            Suavizado::Natural => 1,
                        },
                    ),
                ),
            ];
            // Las herramientas de dibujo, agrupadas como en la barra
            // (`permitidas::secciones_de_ajustes`). Un grupo con todas
            // apagadas desaparece de la barra.
            //
            // Encima, DONDE: en todos los sitios a la vez o en uno solo (el
            // usuario: «elegir cuantas herramientas mostrar en diferentes
            // situaciones... para que no se muestren siempre todas»). En un
            // sitio solo salen las que ese sitio sabe hacer.
            let sitio = sitio_elegido();
            let mut opciones = vec![tt("ajustes-herramientas-sitio-todos")];
            opciones.extend(
                SITIOS
                    .iter()
                    .map(|s| tt(&format!("ajustes-herramientas-sitio-{s}"))),
            );
            v.push(op(
                a,
                Clave::SitioHerramientas,
                tt("ajustes-herramientas-donde"),
                tt("ajustes-herramientas-donde-ayuda"),
                opcion(opciones, SITIO_HERRAMIENTAS.with(Cell::get)),
            ));
            let anfitrion = sitio.and_then(crate::dibujo::permitidas::Anfitrion::de_sitio);
            for (g, nombres) in crate::dibujo::permitidas::secciones_de_ajustes() {
                let nombres: Vec<&'static str> = nombres
                    .into_iter()
                    .filter(|n| {
                        anfitrion.is_none_or(|anf| {
                            crate::dibujo::permitidas::boton_de_nombre(n)
                                .is_none_or(|b| anf.admite_boton(b))
                        })
                    })
                    .collect();
                if nombres.is_empty() {
                    continue;
                }
                let titulo = match g {
                    Some(g) => t.t(&format!("barra-grupo-{}", g.nombre())),
                    None => tt("ajustes-herramientas-sueltas"),
                };
                v.push((Clave::Grupo, Fila::grupo(titulo)));
                for n in nombres {
                    let activa = match sitio {
                        None => a.herramientas.activa(n),
                        Some(s) => a.herramientas.activa_en(s, n),
                    };
                    v.push(op(
                        a,
                        Clave::Herramienta(n),
                        t.t(&format!("herramientas-{n}")),
                        String::new(),
                        Control::Interruptor(activa),
                    ));
                }
            }
            v
        }
        Seccion::Voz => [grupo(t, "ajustes2-g-voz")]
            .into_iter()
            .chain(filas_de_motor_de_voz(a, cx))
            .chain([
                op(
                    a,
                    Clave::VozSegundo,
                    tt("ajustes-voz-segundo"),
                    tt("ajustes2-ayuda-voz-segundo"),
                    opcion(
                        SEGUNDOS_IDIOMAS.iter().map(|(_, k)| t.t(k)).collect(),
                        SEGUNDOS_IDIOMAS
                            .iter()
                            .position(|(c, _)| *c == a.voz.segundo_idioma)
                            .unwrap_or(0),
                    ),
                ),
                op(
                    a,
                    Clave::VozModo,
                    tt("ajustes-voz-modo"),
                    tt("ajustes2-ayuda-voz-modo"),
                    opcion(
                        vec![
                            tt("ajustes-voz-modo-cada-uno"),
                            tt("ajustes-voz-modo-todo-en-uno"),
                        ],
                        match a.voz.modo_de_idiomas {
                            ModoDeIdiomas::CadaUno => 0,
                            ModoDeIdiomas::TodoEnUno => 1,
                        },
                    ),
                ),
            ])
            .chain(filas_de_la_llamada(a, cx))
            .collect(),
        Seccion::Asistente => {
            // **Ajustes › Asistente, ordenado** (17-nov-2026, Android
            // 597ac3c5: «todo está enredado y mezclado»). Los mismos ajustes
            // de antes (las mismas claves y valores), en grupos y en este
            // orden: quien contesta (Claude o DeepSeek en dos tarjetas
            // grandes, la clave del elegido y la calidad), el agente en todas
            // las pantallas, las herramientas (el navegador y Jev) y lo
            // avanzado (pensar, documentos a la nube, el dictado y la clave
            // del otro). Detras, las conexiones y las automatizaciones.
            use crate::asistente::nube as ia_nube;
            use pindesk_ia::nube::Proveedor;
            let eleccion = ia_nube::eleccion(&a.asistente);
            // La clave de `p` (y su boton de borrar, si hay una guardada).
            let filas_de_clave = |p: Proveedor| {
                let i = Proveedor::TODOS.iter().position(|x| *x == p).unwrap_or(0);
                let mut args = FluentArgs::new();
                args.set("proveedor", p.nombre());
                let mut v = vec![op(
                    a,
                    Clave::ClaveNube(i as u8),
                    t.t_args("ajustes2-clave-de", &args),
                    ia_nube::estado(p, t),
                    Control::Entrada {
                        marcador: t.t("ajustes2-clave-marcador"),
                        boton: tt("ajustes2-clave-probar"),
                    },
                )];
                if ia_nube::hay_clave(p) {
                    v.push(op(
                        a,
                        Clave::BorrarClave(i as u8),
                        t.t_args("ajustes2-clave-borrar-de", &args),
                        tt("ajustes2-ayuda-clave-borrar"),
                        Control::Boton(tt("ajustes2-clave-borrar")),
                    ));
                }
                v
            };
            // 1. Quien contesta (en el chat «Asistente», con @asistente y al
            // agente): las dos tarjetas, la clave del elegido y la calidad.
            let mut v = vec![
                grupo(t, "ajustes2-g-quien-contesta"),
                op(
                    a,
                    Clave::AsistenteMotor,
                    tt("ajustes2-asistente-motor"),
                    tt("ajustes2-ayuda-asistente-motor"),
                    Control::Tarjetas {
                        opciones: ia_nube::OPCIONES
                            .iter()
                            .map(|p| pindesk_ui::ajustes::Tarjeta {
                                titulo: ia_nube::nombre_corto(*p).to_string(),
                                detalle: tt(match p {
                                    Proveedor::Claude => "ajustes2-proveedor-claude-desc",
                                    Proveedor::DeepSeek => "ajustes2-proveedor-deepseek-desc",
                                }),
                            })
                            .collect(),
                        elegida: ia_nube::OPCIONES
                            .iter()
                            .position(|e| *e == eleccion)
                            .unwrap_or(0),
                    },
                ),
            ];
            v.extend(filas_de_clave(eleccion));
            // **La calidad de las respuestas** (12-nov-2026, Android v0.206,
            // `pindesk_ia::nube::calidad`): con Claude, Sonnet u Opus segun
            // la tarea, siempre Opus, o siempre Sonnet.
            v.push(op(
                a,
                Clave::AsistenteCalidad,
                tt("ajustes2-asistente-calidad"),
                tt("ajustes2-ayuda-asistente-calidad"),
                opcion(
                    vec![
                        tt("asistente-calidad-auto"),
                        tt("asistente-calidad-maxima"),
                        tt("asistente-calidad-ahorro"),
                    ],
                    pindesk_ia::nube::calidad::Modo::TODOS
                        .iter()
                        .position(|m| {
                            *m == pindesk_ia::nube::calidad::Modo::de(&a.asistente.calidad)
                        })
                        .unwrap_or(0),
                ),
            ));
            // 2. El agente en todas las pantallas (Android 0.216): la
            // pildora, su voz, que maneje la app y el banco de pruebas.
            v.extend([
                grupo(t, "ajustes2-g-agente"),
                op(
                    a,
                    Clave::AgenteEncendido,
                    tt("ajustes2-agente-encendido"),
                    tt("ajustes2-ayuda-agente-encendido"),
                    Control::Interruptor(a.agente.encendido),
                ),
                op(
                    a,
                    Clave::AgenteVoz,
                    tt("ajustes2-agente-voz"),
                    tt("ajustes2-ayuda-agente-voz"),
                    Control::Interruptor(a.agente.voz),
                ),
                // Que lea y maneje la app (Android `a1642fd5`, `asistente::la_app`).
                op(
                    a,
                    Clave::AgenteManejar,
                    tt("ajustes2-agente-manejar"),
                    tt("ajustes2-ayuda-agente-manejar"),
                    Control::Interruptor(a.agente.manejar),
                ),
                // La voz en la nube de alta precision (Android `deccefb7`).
                op(
                    a,
                    Clave::AgenteVozEnVivo,
                    tt("ajustes2-agente-voz-en-vivo"),
                    tt("ajustes2-ayuda-agente-voz-en-vivo"),
                    Control::Interruptor(a.agente.voz_en_vivo),
                ),
                // «Probar el agente» (7-nov-2026, el banco de pruebas de
                // Android): un pedido real con las herramientas de crear (una
                // miniapp abierta en vivo y Python), y si paso.
                op(
                    a,
                    Clave::AsistenteProbarAgente,
                    tt("ajustes2-asistente-probar-agente"),
                    {
                        let ayuda = tt("ajustes2-ayuda-asistente-probar-agente");
                        let estado = crate::asistente::probar_agente::estado(t);
                        if estado.is_empty() {
                            ayuda
                        } else {
                            format!("{ayuda} {estado}")
                        }
                    },
                    Control::Boton(tt("ajustes2-asistente-probar-agente-boton")),
                ),
                // 3. Las herramientas: el navegador del agente (Android 0.221,
                // `crate::navegar`) y Jev de TypeSafe (28-oct-2026,
                // docs/jev.md: su clave, por el mismo camino que las de
                // arriba, y un interruptor por funcion).
                grupo(t, "ajustes2-g-asistente-herramientas"),
                op(
                    a,
                    Clave::Navegar,
                    tt("ajustes2-navegar"),
                    tt("ajustes2-ayuda-navegar"),
                    Control::Interruptor(a.navegar.encendido),
                ),
            ]);
            // La clave de Soniox (Android `b975f747`), con la voz precisa
            // encendida: tapada, guardar y probar, y borrar.
            if a.agente.voz_en_vivo {
                v.push(op(
                    a,
                    Clave::ClaveNube(CLAVE_SONIOX),
                    tt("agente-soniox-titulo"),
                    crate::clave_de_soniox::estado(t),
                    Control::Entrada {
                        marcador: t.t("ajustes2-clave-marcador"),
                        boton: tt("ajustes2-clave-probar"),
                    },
                ));
                if crate::clave_de_soniox::hay() {
                    let mut args = FluentArgs::new();
                    args.set("proveedor", "Soniox");
                    v.push(op(
                        a,
                        Clave::BorrarClave(CLAVE_SONIOX),
                        t.t_args("ajustes2-clave-borrar-de", &args),
                        tt("ajustes2-ayuda-clave-borrar"),
                        Control::Boton(tt("ajustes2-clave-borrar")),
                    ));
                }
            }
            let mut args = FluentArgs::new();
            args.set("proveedor", t.t("ajustes2-jev-proveedor"));
            v.push(op(
                a,
                Clave::ClaveNube(CLAVE_JEV),
                t.t_args("ajustes2-clave-de", &args),
                crate::jev::estado(t),
                Control::Entrada {
                    marcador: t.t("ajustes2-clave-marcador"),
                    boton: tt("ajustes2-clave-probar"),
                },
            ));
            if crate::jev::hay_clave() {
                v.push(op(
                    a,
                    Clave::BorrarClave(CLAVE_JEV),
                    t.t_args("ajustes2-clave-borrar-de", &args),
                    tt("ajustes2-ayuda-clave-borrar"),
                    Control::Boton(tt("ajustes2-clave-borrar")),
                ));
            }
            for (i, (f, rotulo, ayuda)) in FUNCIONES_JEV.into_iter().enumerate() {
                v.push(op(
                    a,
                    Clave::JevFuncion(i as u8),
                    tt(rotulo),
                    tt(ayuda),
                    Control::Interruptor(f.encendida_en(&a.jev)),
                ));
            }
            // 4. Avanzado: lo que casi nadie toca.
            v.extend([
                grupo(t, "ajustes2-g-asistente-avanzado"),
                // Que piense antes de contestar: lo que piensa se ve, plegable,
                // en la burbuja (con Claude y DeepSeek tambien).
                op(
                    a,
                    Clave::AsistentePensar,
                    tt("ajustes-asistente-pensar"),
                    tt("ajustes2-ayuda-asistente-pensar"),
                    opcion(
                        vec![
                            tt("asistente-pensar-auto"),
                            tt("asistente-pensar-si"),
                            tt("asistente-pensar-no"),
                        ],
                        match a.asistente.pensar {
                            None => 0,
                            Some(true) => 1,
                            Some(false) => 2,
                        },
                    ),
                ),
                // Lo hallado en los documentos del usuario, ¿a la nube?
                // (`buscar_en_mis_cosas`; por omision se pregunta la
                // primera vez).
                op(
                    a,
                    Clave::AsistenteDocsNube,
                    tt("ajustes2-asistente-docs-nube"),
                    tt("ajustes2-ayuda-asistente-docs-nube"),
                    opcion(
                        vec![
                            tt("ajustes2-docs-nube-preguntar"),
                            tt("ajustes2-docs-nube-si"),
                            tt("ajustes2-docs-nube-no"),
                        ],
                        match crate::asistente::documentos::PermisoNube::de(
                            &a.asistente.documentos_a_la_nube,
                        ) {
                            crate::asistente::documentos::PermisoNube::Preguntar => 0,
                            crate::asistente::documentos::PermisoNube::Si => 1,
                            crate::asistente::documentos::PermisoNube::No => 2,
                        },
                    ),
                ),
                // El dictado: el microfono de la caja (Whisper) deja lo dicho
                // para revisarlo antes de mandarlo.
                op(
                    a,
                    Clave::AsistenteRevisarVoz,
                    tt("ajustes2-asistente-revisar-voz"),
                    tt("ajustes2-ayuda-asistente-revisar-voz"),
                    Control::Interruptor(a.asistente.revisar_lo_dicho),
                ),
            ]);
            // Lo que quedo bajado del asistente local (27-oct-2026): el boton
            // para liberarlo, mientras quede algo.
            if let Some(bytes) = crate::asistente::modelos_viejos::ocupan() {
                let mut args = FluentArgs::new();
                args.set("tamano", crate::asistente::modelos_viejos::tamano(bytes));
                v.push(op(
                    a,
                    Clave::AsistenteBorrarLocales,
                    tt("ajustes2-asistente-borrar-locales"),
                    t.t_args("ajustes2-ayuda-asistente-borrar-locales", &args),
                    Control::Boton(t.t_args("asistente-viejos-liberar", &args)),
                ));
            }
            // La clave del que no contesta ahora: para tenerla lista al
            // cambiar (y borrarla), sin estorbar arriba.
            for p in ia_nube::OPCIONES.into_iter().filter(|p| *p != eleccion) {
                v.extend(filas_de_clave(p));
            }
            // Conexiones (17-oct-2026): Google Drive y los que vengan, un
            // par de filas por servicio con las mismas piezas que las claves.
            v.push(grupo(t, "ajustes2-g-conexiones"));
            for (i, s) in pindesk_ia::conexiones::SERVICIOS.iter().enumerate() {
                use crate::asistente::conexiones as conex;
                let mut args = FluentArgs::new();
                args.set("servicio", s.nombre);
                v.push(op(
                    a,
                    Clave::ClienteConexion(i as u8),
                    t.t_args("ajustes2-conexion-cliente", &args),
                    conex::estado_cliente(s, t),
                    Control::Entrada {
                        marcador: t.t("ajustes2-conexion-cliente-marcador"),
                        boton: tt("ajustes2-conexion-guardar"),
                    },
                ));
                if conex::hay_cliente(s) {
                    let boton = if conex::conectado(s) || conex::conectando(s) {
                        "ajustes2-conexion-desconectar"
                    } else {
                        "ajustes2-conexion-conectar"
                    };
                    v.push(op(
                        a,
                        Clave::Conexion(i as u8),
                        t.t_args("ajustes2-conexion-de", &args),
                        conex::estado(s, t),
                        Control::Boton(tt(boton)),
                    ));
                }
            }
            v.extend(filas_de_conectores(t));
            v.extend(filas_de_automatizaciones(cx));
            v
        }
        Seccion::Atajos => {
            let (enlaces, _) = Enlaces::de_ajustes(a);
            let mut v = vec![grupo(t, "ajustes2-g-atajos")];
            for d in CATALOGO {
                let atajo = enlaces.atajo_de(d.comando);
                // Choca si otro comando tiene exactamente el mismo atajo: se
                // mira aqui, con todos delante.
                let choca = atajo.is_some_and(|mio| {
                    CATALOGO
                        .iter()
                        .any(|o| o.comando != d.comando && enlaces.atajo_de(o.comando) == Some(mio))
                });
                // Los dos caminos de las palabras magicas dicen como se
                // usan: sin esto no se sabia por donde se entraba (6-dic).
                let ayuda = match d.comando {
                    Comando::PinearPortapapeles => tt("ajustes2-ayuda-pinear-portapapeles"),
                    Comando::MenuRapido => tt("ajustes2-ayuda-menu-rapido"),
                    _ => String::new(),
                };
                v.push(op(
                    a,
                    Clave::Comando(d.comando),
                    t.t(d.clave_titulo),
                    ayuda,
                    Control::Atajo {
                        texto: atajo
                            .map(|x| x.to_string())
                            .unwrap_or_else(|| tt("ajustes-sin-atajo")),
                        choca,
                    },
                ));
            }
            v
        }
        Seccion::Sincro => vec![
            grupo(t, "ajustes2-g-sincro"),
            op(
                a,
                Clave::Presencia,
                tt("ajustes2-presencia"),
                tt("ajustes2-ayuda-presencia"),
                Control::Interruptor(a.sincro.presencia),
            ),
            op(
                a,
                Clave::LoMioManda,
                tt("ajustes2-lo-mio"),
                tt("ajustes2-ayuda-lo-mio"),
                Control::Interruptor(a.sincro.lo_mio_manda),
            ),
        ],
        Seccion::Apps => {
            let mut v = vec![
                grupo(t, "ajustes2-g-apps"),
                op(
                    a,
                    Clave::VistaRapida,
                    tt("ajustes2-vista-rapida"),
                    tt("ajustes2-ayuda-vista-rapida"),
                    Control::Interruptor(a.vista_rapida),
                ),
                op(
                    a,
                    Clave::AbrirCon,
                    tt("ajustes2-abrir-con"),
                    tt("ajustes2-ayuda-abrir-con"),
                    Control::Interruptor(a.abrir_con),
                ),
            ];
            // Sin estar inscrita, Configuracion no tiene pagina de PinDesk
            // que abrir: el boton seria un boton muerto.
            if a.abrir_con {
                // **«Abrir archivos con PinDesk»** (6-dic-2026, el dueño:
                // «que a todos los formatos que abre PinDesk la aplicacion
                // pueda estar… como aplicacion predeterminada»): lo que se
                // ofrece a Windows, por familias, y el boton que lleva a
                // Configuracion (la unica que puede hacerla predeterminada).
                v.push(grupo(t, "ajustes2-g-formatos"));
                for f in pindesk_docs::formatos::FAMILIAS
                    .iter()
                    .filter(|f| crate::formato_a_la_vista(f))
                {
                    let exts: Vec<String> = f.extensiones.iter().map(|e| format!(".{e}")).collect();
                    v.push((
                        Clave::Grupo,
                        Fila {
                            etiqueta: tt(f.clave),
                            ayuda: exts.join(" · "),
                            control: Control::Nada,
                            cambiado: false,
                            quitar: false,
                            alto_de_textos: 0,
                            anchos_de_control: Vec::new(),
                        },
                    ));
                }
                v.push(op(
                    a,
                    Clave::Predeterminada,
                    tt("ajustes2-predeterminada"),
                    tt("ajustes2-ayuda-predeterminada"),
                    Control::Boton(tt("ajustes2-hacer-predeterminada")),
                ));
            }
            v
        }
        Seccion::Integraciones => filas_de_integraciones(a, cx),
        Seccion::Pinear => {
            use pindesk_pin::magia::{self, MiniApp};
            let palabras = magia::leer(a.pinear.guardadas());
            let mut v = vec![grupo(t, "ajustes2-g-palabras")];
            for (i, app) in MiniApp::TODAS.into_iter().enumerate() {
                let suyas = magia::de_la_app(&palabras, app);
                v.push(op(
                    a,
                    Clave::PalabrasDe(i as u8),
                    tt(nombre_de_herramienta(app)),
                    if suyas.is_empty() {
                        tt("ajustes2-palabras-ninguna")
                    } else {
                        suyas.join(", ")
                    },
                    Control::Entrada {
                        marcador: tt("ajustes2-palabras-marcador"),
                        boton: tt("ajustes2-palabras-cambiar"),
                    },
                ));
            }
            v.push(op(
                a,
                Clave::PalabrasFabrica,
                tt("ajustes2-palabras-fabrica"),
                tt("ajustes2-ayuda-palabras"),
                Control::Boton(tt("ajustes2-palabras-volver")),
            ));
            // Al final, para no correr las filas de las palabras: lo que hacen
            // los pines al abrir PinDesk (15-nov-2026).
            v.push(grupo(t, "ajustes2-g-pines-al-abrir"));
            v.push(op(
                a,
                Clave::PinesAlAbrir,
                tt("ajustes2-pines-al-abrir"),
                tt("ajustes2-ayuda-pines-al-abrir"),
                Control::Interruptor(a.pines_al_abrir_solo_grupos),
            ));
            v
        }
        Seccion::Tareas => {
            // Las palabras de cada urgencia (18-oct-2026): las mismas cajas
            // que las palabras magicas, separadas por comas.
            let mut v = vec![grupo(t, "ajustes2-g-urgencia")];
            for (i, (clave, lista)) in [
                ("ajustes2-urgente", &a.tareas.urgente),
                ("ajustes2-muy-urgente", &a.tareas.muy_urgente),
            ]
            .into_iter()
            .enumerate()
            {
                v.push(op(
                    a,
                    Clave::PalabrasUrgencia(i as u8),
                    tt(clave),
                    if lista.is_empty() {
                        tt("ajustes2-urgencia-ninguna")
                    } else {
                        lista.join(", ")
                    },
                    Control::Entrada {
                        marcador: tt("ajustes2-palabras-marcador"),
                        boton: tt("ajustes2-palabras-cambiar"),
                    },
                ));
            }
            // Como avisan las tareas con hora (Android `e1d5905a`).
            use pindesk_frase::avisos::{Nivel, OPCIONES, duracion};
            v.push(grupo(t, "aviso-ajustes-grupo"));
            v.push(op(
                a,
                Clave::AvisoNivel,
                tt("aviso-ajustes-nivel"),
                tt("aviso-ajustes-nivel-ayuda"),
                opcion(
                    Nivel::TODOS
                        .iter()
                        .map(|n| crate::avisos_de_tareas::rotulo(t, *n))
                        .collect(),
                    usize::from(a.avisos.nivel().numero() - 1),
                ),
            ));
            let antes = a.avisos.antes();
            let (d, h, m) = (
                tt("aviso-unidad-d"),
                tt("aviso-unidad-h"),
                tt("aviso-unidad-min"),
            );
            for (i, min) in OPCIONES.iter().enumerate() {
                let mut args = FluentArgs::new();
                args.set("cuanto", duracion(*min, &d, &h, &m));
                v.push(op(
                    a,
                    Clave::AvisoAntes(i as u8),
                    t.t_args("aviso-ajustes-antes", &args),
                    tt("aviso-ajustes-antes-ayuda"),
                    Control::Interruptor(antes.contains(min)),
                ));
            }
            v.push(op(
                a,
                Clave::AvisoNoMolestar,
                tt("aviso-ajustes-no-molestar"),
                tt("aviso-ajustes-no-molestar-ayuda"),
                Control::Interruptor(a.avisos.sonar_con_no_molestar),
            ));
            v.push(op(
                a,
                Clave::AvisoSonido,
                tt("aviso-ajustes-sonido"),
                tt("aviso-ajustes-sonido-ayuda"),
                Control::Interruptor(a.avisos.sonido),
            ));
            v
        }
        Seccion::Apariencia => vec![
            grupo(t, "ajustes2-g-tema"),
            op(
                a,
                Clave::EstiloColor,
                tt("ajustes2-estilo-color"),
                tt("ajustes2-ayuda-estilo-color"),
                opcion(
                    vec![tt("ajustes2-estilo-clasico"), tt("ajustes2-estilo-aurora")],
                    usize::from(a.estilo_color == EstiloColor::Aurora),
                ),
            ),
            // «Aspecto» (Android `ModoNocheCard`): el dia o la noche de toda
            // la app, con Cosmos delante como en el movil.
            op(
                a,
                Clave::Aspecto,
                tt("modo-noche-titulo"),
                tt("modo-noche-desc"),
                opcion(
                    std::iter::once(tt("modo-noche-cosmos"))
                        .chain(ModoNoche::TODOS.iter().map(|m| tt(m.clave())))
                        .collect(),
                    eleccion_de_aspecto(a),
                ),
            ),
            // «Vista principal» (Android PT5): con que empieza la ventana
            // del chat, la conversacion o Mesa.
            op(
                a,
                Clave::VistaPrincipal,
                tt("col-ajuste-vista-principal"),
                tt("col-ajuste-vista-principal-desc"),
                opcion(
                    vec![tt("proyectos-interruptor-chat"), tt("col-mesa")],
                    usize::from(a.vista_principal == VistaPrincipal::Mesa),
                ),
            ),
            // «¿Qué color de tema quieres?» (Android 0.242).
            grupo(t, "color-tema-titulo"),
            op(
                a,
                Clave::ColorTema,
                tt("color-tema-titulo"),
                tt("color-tema-desc"),
                muestras_del_tema(a, t),
            ),
        ],
        Seccion::Avanzado => {
            let corte = a
                .tinta
                .corte_minimo
                .map(|v| (v * 10.0).round().clamp(1.0, 50.0) as u32)
                .unwrap_or(0);
            let beta = a
                .tinta
                .beta
                .map(|v| (v * 1000.0).round().clamp(1.0, 50.0) as u32)
                .unwrap_or(0);
            vec![
                grupo(t, "ajustes2-g-rendimiento"),
                op(
                    a,
                    Clave::Nivel,
                    tt("ajustes2-nivel"),
                    tt("ajustes2-ayuda-nivel"),
                    opcion(
                        vec![
                            tt("ajustes-nivel-auto"),
                            tt("ajustes-nivel-completo"),
                            tt("ajustes-nivel-ligero"),
                        ],
                        match a.rendimiento.nivel {
                            PreferenciaNivel::Auto => 0,
                            PreferenciaNivel::Completo => 1,
                            PreferenciaNivel::Ligero => 2,
                        },
                    ),
                ),
                op(
                    a,
                    Clave::Paneo,
                    tt("ajustes2-paneo"),
                    tt("ajustes2-ayuda-paneo"),
                    Control::Interruptor(a.rendimiento.paneo_por_composicion),
                ),
                op(
                    a,
                    Clave::Ritmo,
                    tt("ajustes2-ritmo"),
                    tt("ajustes2-ayuda-ritmo"),
                    Control::Interruptor(a.rendimiento.ritmo),
                ),
                op(
                    a,
                    Clave::MedirFotogramas,
                    tt("ajustes2-medir"),
                    tt("ajustes2-ayuda-medir"),
                    Control::Interruptor(a.rendimiento.medir_fotogramas),
                ),
                grupo(t, "ajustes2-g-lapiz"),
                op(
                    a,
                    Clave::CorteMinimo,
                    tt("ajustes2-corte"),
                    tt("ajustes2-ayuda-corte"),
                    numero(
                        corte,
                        0,
                        50,
                        1,
                        if corte == 0 {
                            tt("ajustes2-auto")
                        } else {
                            let mut args = FluentArgs::new();
                            args.set("n", format!("{:.1}", corte as f32 / 10.0));
                            t.t_args("ajustes2-u-hz", &args)
                        },
                    ),
                ),
                op(
                    a,
                    Clave::Beta,
                    tt("ajustes2-beta"),
                    tt("ajustes2-ayuda-beta"),
                    numero(
                        beta,
                        0,
                        50,
                        1,
                        if beta == 0 {
                            tt("ajustes2-auto")
                        } else {
                            format!("{:.3}", beta as f32 / 1000.0)
                        },
                    ),
                ),
                grupo(t, "ajustes2-g-fichero"),
                op(
                    a,
                    Clave::Fichero,
                    tt("ajustes2-fichero"),
                    tt("ajustes2-ayuda-fichero"),
                    Control::Boton(tt("ajustes2-abrir-fichero")),
                ),
            ]
        }
    }
}

/// Las filas que se ven: las de la seccion elegida o, buscando, las que
/// coinciden de TODAS, cada tanda bajo el nombre de su seccion.
fn filas_actuales(estado: &Estado, a: &Ajustes, cx: &Contexto) -> Vec<(Clave, Fila)> {
    if !estado.buscando() {
        let s = SECCIONES[estado.seccion.min(SECCIONES.len() - 1)];
        let filas = filas_de_seccion(s, a, cx);
        // La seccion «Avanzado» ya es toda de lo poco usado: no se pliega.
        if s == Seccion::Avanzado {
            return filas;
        }
        return con_lo_avanzado_plegado(filas, estado.avanzado_abierto(), cx.t);
    }
    // **El buscador** (`pindesk_ui::buscador_ajustes`, Android 2dcc3d7f):
    // sin tildes, en plural, con erratas y sinonimos, en el idioma puesto.
    // Cada opcion se busca tambien por el titulo de su grupo y de su
    // seccion: «imán» encuentra las cinco del iman aunque ninguna lo diga.
    // Lo mejor primero: las secciones por su mejor fila y, dentro, cada fila
    // por sus puntos; lo flojo (erratas) solo si no hay nada mejor.
    let mut todas: Vec<(u32, (usize, Clave, Fila))> = Vec::new();
    for (k, s) in SECCIONES.iter().enumerate() {
        let titulo = s.titulo(cx.t);
        let mut grupo_actual = String::new();
        for (c, f) in filas_de_seccion(*s, a, cx) {
            if f.es_grupo() {
                grupo_actual = f.etiqueta.clone();
                continue;
            }
            let donde = format!("{grupo_actual} {titulo}");
            if let Some(p) = pindesk_ui::ajustes::puntos(&estado.busqueda, &f, &donde) {
                todas.push((p, (k, c, f)));
            }
        }
    }
    let palabras = pindesk_ui::buscador_ajustes::buscadas(&estado.busqueda).len();
    let todas = pindesk_ui::buscador_ajustes::quedarse_con_lo_bueno(todas, palabras);
    let mut por_seccion: Vec<(u32, usize, Vec<(u32, Clave, Fila)>)> = Vec::new();
    for (p, (k, c, f)) in todas {
        match por_seccion.iter_mut().find(|(_, s, _)| *s == k) {
            Some((mejor, _, filas)) => {
                *mejor = (*mejor).max(p);
                filas.push((p, c, f));
            }
            None => por_seccion.push((p, k, vec![(p, c, f)])),
        }
    }
    // Estables: a igualdad, el orden de siempre.
    por_seccion.sort_by_key(|(mejor, _, _)| std::cmp::Reverse(*mejor));
    let mut v = Vec::new();
    for (_, k, mut halladas) in por_seccion {
        halladas.sort_by_key(|(p, _, _)| std::cmp::Reverse(*p));
        v.push((Clave::Grupo, Fila::grupo(SECCIONES[k].titulo(cx.t))));
        v.extend(halladas.into_iter().map(|(_, c, f)| (c, f)));
    }
    v
}

/// **Lo poco usado, plegado al final** (19-dic-2026): las filas de siempre,
/// el interruptor «Opciones avanzadas» con cuantas esconde y, si esta
/// puesto, las avanzadas detras con sus titulos de grupo
/// ([`pindesk_ui::ajustes::repartir_avanzadas`]). Una seccion sin ninguna
/// avanzada se queda como esta, sin interruptor.
fn con_lo_avanzado_plegado(
    filas: Vec<(Clave, Fila)>,
    abierto: bool,
    t: &Catalogo,
) -> Vec<(Clave, Fila)> {
    let (mut v, avanzadas) = pindesk_ui::ajustes::repartir_avanzadas(
        filas,
        |c| c.es_avanzada(),
        // Las filas de informacion de un grupo (los formatos, «nada que
        // ensenar») no son opciones: van con su grupo.
        |c| *c == Clave::Grupo,
    );
    let cuantas = avanzadas
        .iter()
        .filter(|(c, f)| !f.es_grupo() && *c != Clave::Grupo)
        .count();
    if cuantas == 0 {
        return v;
    }
    let mut n = FluentArgs::new();
    n.set("n", cuantas);
    v.push((
        Clave::VerAvanzado,
        Fila {
            etiqueta: t.t("ajustes2-ver-avanzado"),
            ayuda: t.t_args("ajustes2-ver-avanzado-ayuda", &n),
            control: Control::Interruptor(abierto),
            cambiado: false,
            quitar: false,
            alto_de_textos: 0,
            anchos_de_control: Vec::new(),
        },
    ));
    if abierto {
        v.extend(avanzadas);
    }
    v
}

thread_local! {
    /// **El ajuste al que llevo un resultado del buscador**, resaltado un
    /// rato en su seccion (Android 2dcc3d7f: «cada resultado lleva a su
    /// ajuste y lo resalta»).
    static RESALTE: Cell<Option<(Clave, std::time::Instant)>> = const { Cell::new(None) };
}

/// Lo que dura resaltado el ajuste al que llevo un resultado.
const RESALTE_DURA: std::time::Duration = std::time::Duration::from_millis(2200);

/// El ajuste resaltado ahora, si aun dura.
fn resaltado_del_buscador() -> Option<Clave> {
    RESALTE
        .get()
        .filter(|(_, t)| t.elapsed() < RESALTE_DURA)
        .map(|(c, _)| c)
}

/// **Adonde lleva el resultado `i`** del buscador: la seccion de su tanda (la
/// fila de grupo de encima, que es su titulo) y el ajuste (ninguno si se
/// pulso el titulo de la seccion).
fn destino_del_resultado(
    filas: &[(Clave, Fila)],
    i: usize,
    t: &Catalogo,
) -> Option<(usize, Option<Clave>)> {
    let clave = filas.get(i)?.0;
    let titulo = filas[..=i]
        .iter()
        .rev()
        .find(|(c, _)| *c == Clave::Grupo)
        .map(|(_, f)| f.etiqueta.clone())?;
    let seccion = SECCIONES.iter().position(|s| s.titulo(t) == titulo)?;
    Some((seccion, (clave != Clave::Grupo).then_some(clave)))
}

/// Lo que miden los textos de una fila, en pixeles FISICOS: el ancho de la
/// etiqueta (para el punto azul), su alto, el de la explicacion y los dos
/// juntos con su aire.
struct TextosDeFila {
    ancho_etiqueta: f32,
    alto_etiqueta: f32,
    alto_ayuda: f32,
    total: f32,
}

/// **La unica cuenta de lo que miden la etiqueta y la explicacion**: la usa
/// el pintado ([`dibujar_fila`]) y la medida de antes de repartir los clics
/// ([`medir_filas`]). `medir` es `(texto, tam, ancho_max) -> (ancho, alto)`
/// en fisicos: el del pintor al pintar, el del motor fuera del fotograma,
/// los dos con la misma disposicion de DirectWrite.
fn textos_de_fila(
    medir: &impl Fn(&str, f32, f32) -> (f32, f32),
    fila: &Fila,
    r: Recta,
    e: f32,
) -> TextosDeFila {
    let ancho = ancho_de_textos(fila, r) * e;
    let (ancho_etiqueta, alto_etiqueta) = medir(&fila.etiqueta, 14.0 * e, ancho);
    let alto_ayuda = if fila.ayuda.is_empty() {
        0.0
    } else {
        medir(&fila.ayuda, 12.0 * e, ancho).1
    };
    let total = alto_etiqueta
        + if alto_ayuda > 0.0 {
            alto_ayuda + 2.0 * e
        } else {
            0.0
        };
    TextosDeFila {
        ancho_etiqueta,
        alto_etiqueta,
        alto_ayuda,
        total,
    }
}

/// Mide los textos de cada fila y le pone su alto (`alto_de_textos`, en
/// logicos): una explicacion de varias lineas hace la fila mas alta, para
/// el pintado y para el acierto del raton a la vez, porque los dos leen
/// `Fila::alto`. Solo cuentan la x y el ancho de la fila (donde caen sus
/// controles), no su y.
fn medir_filas(
    filas: &mut [(Clave, Fila)],
    zona: Recta,
    e: f32,
    medir: &impl Fn(&str, f32, f32) -> (f32, f32),
) {
    let r = Recta {
        alto: FILA_ALTO,
        ..zona
    };
    for (clave, fila) in filas.iter_mut() {
        // Primero lo que miden los rotulos del control: de ellos depende
        // donde cae (al lado o debajo) y lo que queda para los textos.
        let ancho_de =
            |texto: &str, tam: f32| (medir(texto, tam * e, SIN_PARTIR).0 / e).ceil() as u32;
        fila.anchos_de_control = match &fila.control {
            Control::Opcion { opciones, .. } => {
                let tam = 13.0;
                opciones.iter().map(|o| ancho_de(o, tam)).collect()
            }
            Control::Boton(rotulo) => vec![ancho_de(rotulo, 13.0)],
            Control::Entrada { boton, .. } => vec![ancho_de(boton, 13.0)],
            Control::Numero { texto, .. } => vec![ancho_de(texto, 14.0)],
            _ => Vec::new(),
        };
        fila.alto_de_textos = if fila.es_grupo() {
            0
        } else if matches!(fila.control, Control::Tarjetas { .. }) {
            // Lo que pide la tarjeta mas alta, con su nombre partido a su
            // ancho (`piezas_de_tarjeta`, la cuenta con la que se pinta).
            let imagen = imagen_de_tarjeta(*clave);
            alto_de_tarjetas(fila, r, imagen, &medir_de_tarjeta(medir, e, imagen))
        } else {
            (textos_de_fila(medir, fila, r, e).total / e).ceil() as u32
        };
    }
}

/// Las filas de lo que se ensena ahora, ya medidas.
fn filas_medidas(
    estado: &Estado,
    a: &Ajustes,
    cx: &Contexto,
    zona: Recta,
    e: f32,
    medir: &impl Fn(&str, f32, f32) -> (f32, f32),
) -> Vec<(Clave, Fila)> {
    let mut filas = filas_actuales(estado, a, cx);
    medir_filas(&mut filas, zona, e, medir);
    filas
}

// --- Cambiar los ajustes ----------------------------------------------------

/// Vuelve una clave a su valor de fabrica.
fn restablecer(clave: Clave, a: &mut Ajustes) {
    let d = Ajustes::default();
    match clave {
        Clave::Comando(c) => {
            let (mut e, _) = Enlaces::de_ajustes(a);
            e.poner(c, Enlaces::default().atajo_de(c));
            a.comandos = e.a_tabla();
        }
        Clave::Arranque => a.arranque_con_windows = d.arranque_con_windows,
        Clave::Idioma => a.idioma = d.idioma,
        Clave::FquInicio => {
            let e = a.funciones_que_uso.eleccion().con_inicio(Inicio::Chats);
            poner_funciones_que_uso(a, &e);
        }
        Clave::FquFuncion(i) => {
            if let Some(f) = Funcion::TODAS.get(usize::from(i)) {
                let e = a.funciones_que_uso.eleccion().con(*f, true);
                poner_funciones_que_uso(a, &e);
            }
        }
        Clave::PdfAligerar => a.pdf.aligerar_al_entrar = d.pdf.aligerar_al_entrar,
        Clave::PdfNivel => a.pdf.nivel = d.pdf.nivel,
        Clave::PdfIconoTomar => a.pdf.icono_de_tomar = d.pdf.icono_de_tomar,
        Clave::PdfBotonTomar => a.pdf.boton_de_tomar = d.pdf.boton_de_tomar,
        Clave::OcrMotor => a.ocr.motor = d.ocr.motor,
        Clave::OcrCorregir => a.ocr.corregir = d.ocr.corregir,
        Clave::OcrVocabulario => a.ocr.vocabulario = d.ocr.vocabulario.clone(),
        Clave::RetardoCaptura => a.retardo_captura_s = d.retardo_captura_s,
        Clave::Color => a.formato_color = d.formato_color,
        Clave::LimiteScroll => a.limite_scroll_px = d.limite_scroll_px,
        Clave::GifRitmo => a.gif.por_segundo = d.gif.por_segundo,
        Clave::GifRetardo => a.gif.retardo_s = d.gif.retardo_s,
        Clave::Caducidad => a.capturas.dias_caducidad = d.capturas.dias_caducidad,
        Clave::Apilar => a.capturas.apilar_segundos = d.capturas.apilar_segundos,
        Clave::PestanaBandeja => a.capturas.pestana_bandeja = d.capturas.pestana_bandeja,
        Clave::GuardarCopiado => a.capturas.guardar_copiado = d.capturas.guardar_copiado,
        Clave::IconoSegundos => a.capturas.icono_segundos = d.capturas.icono_segundos,
        Clave::ImanActivo => a.enganche.activo = d.enganche.activo,
        Clave::ImanEsquinas => a.enganche.esquinas = d.enganche.esquinas,
        Clave::ImanMedios => a.enganche.medios = d.enganche.medios,
        Clave::ImanCentros => a.enganche.centros = d.enganche.centros,
        Clave::ImanRadio => a.enganche.radio_px = d.enganche.radio_px,
        Clave::GuiasAlMover => a.guias.activo = d.guias.activo,
        Clave::PredecirArrastre => a.arrastre.predecir = d.arrastre.predecir,
        Clave::CursorDibujado => a.arrastre.cursor_dibujado = d.arrastre.cursor_dibujado,
        Clave::Suavizado => a.tinta.suavizado = d.tinta.suavizado,
        Clave::SitioHerramientas => {}
        Clave::Herramienta(n) => match sitio_elegido() {
            None => a.herramientas.poner(n, true),
            Some(s) => a.herramientas.poner_en(s, n, true),
        },
        Clave::VozSegundo => a.voz.segundo_idioma = d.voz.segundo_idioma,
        Clave::VozModo => a.voz.modo_de_idiomas = d.voz.modo_de_idiomas,
        Clave::VozGama => a.voz.gama = d.voz.gama.clone(),
        Clave::LlamadaOido => a.llamada.oido = d.llamada.oido,
        Clave::AgenteEncendido => a.agente.encendido = d.agente.encendido,
        Clave::AgenteVoz => a.agente.voz = d.agente.voz,
        Clave::Navegar => a.navegar.encendido = d.navegar.encendido,
        Clave::AgenteManejar => a.agente.manejar = d.agente.manejar,
        Clave::AgenteVozEnVivo => a.agente.voz_en_vivo = d.agente.voz_en_vivo,
        Clave::LlamadaVoz => a.llamada.voz = d.llamada.voz,
        Clave::LlamadaInterrumpir => a.llamada.interrumpir = d.llamada.interrumpir,
        Clave::LlamadaSensibilidad => a.llamada.sensibilidad = d.llamada.sensibilidad,
        Clave::LlamadaTurnos => a.llamada.turnos_listos = d.llamada.turnos_listos,
        Clave::LlamadaAdelantar => a.llamada.adelantar = d.llamada.adelantar,
        Clave::LlamadaMuletillas => a.llamada.muletillas = d.llamada.muletillas,
        Clave::LlamadaDosIdiomas => a.llamada.dos_idiomas = d.llamada.dos_idiomas,
        Clave::AsistentePensar => a.asistente.pensar = d.asistente.pensar,
        Clave::AsistenteMotor => a.asistente.motor = d.asistente.motor.clone(),
        Clave::AsistenteCalidad => a.asistente.calidad = d.asistente.calidad.clone(),
        Clave::AsistenteDocsNube => {
            a.asistente.documentos_a_la_nube = d.asistente.documentos_a_la_nube.clone()
        }
        Clave::AsistenteRevisarVoz => a.asistente.revisar_lo_dicho = d.asistente.revisar_lo_dicho,
        Clave::JevFuncion(i) => {
            if let Some((f, _, _)) = FUNCIONES_JEV.get(i as usize) {
                let mut de_fabrica = d.jev;
                *jev_de(&mut a.jev, *f) = *jev_de(&mut de_fabrica, *f);
            }
        }
        Clave::Presencia => a.sincro.presencia = d.sincro.presencia,
        Clave::LoMioManda => a.sincro.lo_mio_manda = d.sincro.lo_mio_manda,
        Clave::AbrirCon => a.abrir_con = d.abrir_con,
        Clave::VistaRapida => a.vista_rapida = d.vista_rapida,
        Clave::PinesAlAbrir => a.pines_al_abrir_solo_grupos = d.pines_al_abrir_solo_grupos,
        Clave::IntegracionPixAgent => a.integraciones.pixagent = d.integraciones.pixagent,
        Clave::IntegracionPixAgentFijar => {
            a.integraciones.pixagent_fijar = d.integraciones.pixagent_fijar
        }
        Clave::IntegracionLecturaVeloz => {
            a.integraciones.lectura_veloz = d.integraciones.lectura_veloz
        }
        Clave::IntegracionRustyfiles => a.integraciones.rustyfiles = d.integraciones.rustyfiles,
        Clave::Aspecto => {
            a.tema_cosmos = d.tema_cosmos;
            a.modo_noche = d.modo_noche;
        }
        Clave::EstiloColor => a.estilo_color = d.estilo_color,
        Clave::VistaPrincipal => a.vista_principal = d.vista_principal,
        Clave::ColorTema => a.color_tema = d.color_tema,
        Clave::Nivel => a.rendimiento.nivel = d.rendimiento.nivel,
        Clave::Ahorro => a.rendimiento.ahorro = d.rendimiento.ahorro,
        Clave::RendOptimizacion(i) => {
            if let Some(o) = pindesk_ui::rendimiento::OPTIMIZACIONES.get(i as usize) {
                a.rendimiento
                    .optimizaciones
                    .poner(o.id, d.rendimiento.optimizaciones.de(o.id));
            }
            crate::va_lento::aplicar(
                &a.rendimiento.optimizaciones,
                a.rendimiento.avisar_si_va_lento,
            );
        }
        Clave::RendInercia => {
            a.rendimiento.inercia_planos = d.rendimiento.inercia_planos;
            pindesk_cad::inercia::fijar(a.rendimiento.inercia_planos);
        }
        Clave::RendAvisar => {
            a.rendimiento.avisar_si_va_lento = d.rendimiento.avisar_si_va_lento;
            crate::va_lento::aplicar(
                &a.rendimiento.optimizaciones,
                a.rendimiento.avisar_si_va_lento,
            );
        }
        Clave::MedirFotogramas => a.rendimiento.medir_fotogramas = d.rendimiento.medir_fotogramas,
        Clave::Ritmo => a.rendimiento.ritmo = d.rendimiento.ritmo,
        Clave::Paneo => a.rendimiento.paneo_por_composicion = d.rendimiento.paneo_por_composicion,
        Clave::CorteMinimo => a.tinta.corte_minimo = d.tinta.corte_minimo,
        Clave::Beta => a.tinta.beta = d.tinta.beta,
        Clave::AvisoNivel => a.avisos.predeterminado = d.avisos.predeterminado,
        Clave::AvisoAntes(i) => {
            if let Some(m) = pindesk_frase::avisos::OPCIONES.get(usize::from(i)) {
                let de_fabrica = d.avisos.antes().contains(m);
                a.avisos.antelaciones =
                    pindesk_frase::avisos::con_antelacion(&a.avisos.antes(), *m, de_fabrica);
            }
        }
        Clave::AvisoNoMolestar => a.avisos.sonar_con_no_molestar = d.avisos.sonar_con_no_molestar,
        Clave::AvisoSonido => a.avisos.sonido = d.avisos.sonido,
        Clave::PalabrasUrgencia(0) => a.tareas.urgente = d.tareas.urgente.clone(),
        Clave::PalabrasUrgencia(_) => a.tareas.muy_urgente = d.tareas.muy_urgente.clone(),
        Clave::PalabrasDe(i) => {
            if let Some(app) = pindesk_pin::magia::MiniApp::por_indice(i) {
                let de_fabrica =
                    pindesk_pin::magia::de_la_app(&pindesk_pin::magia::por_defecto(), app);
                let de_fabrica: Vec<&str> = de_fabrica.iter().map(String::as_str).collect();
                poner_palabras(a, app, &de_fabrica);
            }
        }
        Clave::Grupo
        | Clave::FquPreset(_)
        | Clave::EscalaInterfaz
        | Clave::GruposVentanas
        | Clave::Carpeta
        | Clave::Ignorado(_)
        | Clave::AnadirIgnorado
        | Clave::Region(_)
        | Clave::Predeterminada
        | Clave::Fichero
        | Clave::PalabrasFabrica
        | Clave::ClaveNube(_)
        | Clave::BorrarClave(_)
        | Clave::ClienteConexion(_)
        | Clave::Conexion(_)
        | Clave::ConectorNuevo
        | Clave::Conector(_)
        | Clave::ConectorAuth(_)
        | Clave::ConectorToken(_)
        | Clave::ConectorCliente(_)
        | Clave::ConectorHerramienta(..)
        | Clave::Automatizacion(_)
        | Clave::CorrerAutomatizacion(_)
        | Clave::SinAutomatizaciones
        | Clave::OcrLicencia
        | Clave::OcrBorrar
        | Clave::VozQwen3Licencia
        | Clave::VozGamaBajar
        | Clave::VozQwen3Borrar
        | Clave::VozVoskBorrar
        | Clave::LlamadaModelo
        | Clave::LlamadaMicro
        | Clave::AsistenteBorrarLocales
        | Clave::AsistenteProbarAgente
        | Clave::PrivPolitica
        | Clave::PrivDestino(_)
        | Clave::PrivNadaMas
        | Clave::PrivCarpeta
        | Clave::PrivReportes
        | Clave::IntegracionPagina(_)
        | Clave::IntegracionPromax
        | Clave::RendEquipo
        | Clave::RendRecomendado
        | Clave::Cuenta(_)
        | Clave::VerAvanzado => {}
    }
}

/// El nombre de una herramienta, el mismo del menu «Convertir en…».
pub(crate) fn nombre_de_herramienta(app: pindesk_pin::magia::MiniApp) -> &'static str {
    use pindesk_pin::magia::MiniApp;
    match app {
        MiniApp::Temporizador => "pin-herramienta-temporizador",
        MiniApp::Cronometro => "pin-herramienta-cronometro",
        MiniApp::Tareas => "pin-herramienta-tareas",
        MiniApp::Contador => "pin-herramienta-contador",
        MiniApp::Gastos => "pin-herramienta-gastos",
        MiniApp::Pizarra => "pin-herramienta-pizarra",
        MiniApp::Ruleta => "pin-herramienta-ruleta",
        MiniApp::Lienzo => "pin-herramienta-lienzo",
        MiniApp::Hoja => "pin-herramienta-hoja",
    }
}

/// Cambia las palabras de una herramienta (`conLasDe`) y las deja en los
/// ajustes. Si con eso quedan las de fabrica, se guarda «de fabrica» y no
/// una copia: asi no sale el punto azul por algo que no ha cambiado.
fn poner_palabras(a: &mut Ajustes, app: pindesk_pin::magia::MiniApp, nuevas: &[&str]) {
    use pindesk_pin::magia;
    let actuales = magia::leer(a.pinear.guardadas());
    let cambiadas = magia::con_las_de(&actuales, app, nuevas);
    a.pinear = if cambiadas == magia::por_defecto() {
        pindesk_store::ajustes::Pinear::default()
    } else {
        pindesk_store::ajustes::Pinear {
            palabras_propias: true,
            palabras: magia::escribir(&cambiadas),
        }
    };
}

/// Lo que se escribe en la caja de una herramienta, partido por comas y
/// renglones como en el dialogo del movil.
fn poner_palabras_escritas(a: &mut Ajustes, clave: Clave, escrito: &str) {
    if let Clave::PalabrasDe(i) = clave
        && let Some(app) = pindesk_pin::magia::MiniApp::por_indice(i)
    {
        poner_palabras(a, app, &pindesk_pin::magia::partir_escrito(escrito));
    }
    // «Mi vocabulario»: los terminos, sin repetir, uno por linea.
    if clave == Clave::OcrVocabulario {
        a.ocr.vocabulario = pindesk_indra::lexico::Vocabulario::de_texto(escrito)
            .terminos
            .join("\n");
    }
    // Las de una urgencia: partidas igual, sin repetir y sin vacias.
    if let Clave::PalabrasUrgencia(i) = clave {
        let mut nuevas: Vec<String> = Vec::new();
        for p in pindesk_pin::magia::partir_escrito(escrito) {
            let p = p.trim().to_string();
            if !p.is_empty() && !nuevas.iter().any(|x| x.to_lowercase() == p.to_lowercase()) {
                nuevas.push(p);
            }
        }
        match i {
            0 => a.tareas.urgente = nuevas,
            _ => a.tareas.muy_urgente = nuevas,
        }
    }
}

/// Lo que sale en la caja de una herramienta al ir a escribir: sus palabras
/// de ahora, para corregirlas en vez de teclearlas de nuevo (el dialogo del
/// movil se abre con ellas puestas).
fn palabras_para_editar(a: &Ajustes, clave: Clave) -> String {
    match clave {
        Clave::PalabrasDe(i) => pindesk_pin::magia::MiniApp::por_indice(i)
            .map(|app| {
                pindesk_pin::magia::de_la_app(&pindesk_pin::magia::leer(a.pinear.guardadas()), app)
                    .join(", ")
            })
            .unwrap_or_default(),
        Clave::PalabrasUrgencia(0) => a.tareas.urgente.join(", "),
        Clave::PalabrasUrgencia(_) => a.tareas.muy_urgente.join(", "),
        Clave::OcrVocabulario => pindesk_indra::lexico::Vocabulario::de_texto(&a.ocr.vocabulario)
            .terminos
            .join(", "),
        _ => String::new(),
    }
}

thread_local! {
    /// En que sitio se estan eligiendo las herramientas: 0 = en todos, y
    /// desde 1 el de `SITIOS`. Es por donde se mira, no un ajuste: no se
    /// guarda ni se deshace.
    static SITIO_HERRAMIENTAS: Cell<usize> = const { Cell::new(0) };
}

/// El sitio elegido arriba de las herramientas, o `None` si son todos.
fn sitio_elegido() -> Option<&'static str> {
    SITIO_HERRAMIENTAS.with(|c| c.get().checked_sub(1).and_then(|i| SITIOS.get(i).copied()))
}

/// Enciende o apaga una herramienta: en todos los sitios (`None`) o en uno.
///
/// Encender en un sitio una que estaba apagada en TODOS la deja encendida
/// solo ahi: sale de la lista general y se apaga en los demas sitios, que
/// asi siguen como estaban.
fn alternar_herramienta(a: &mut Ajustes, sitio: Option<&str>, n: &str) {
    let h = &mut a.herramientas;
    match sitio {
        None => {
            let activa = h.activa(n);
            h.poner(n, !activa);
        }
        Some(s) if h.activa_en(s, n) => h.poner_en(s, n, false),
        Some(s) => {
            if !h.activa(n) {
                h.poner(n, true);
                for otro in SITIOS.iter().filter(|o| **o != s) {
                    h.poner_en(otro, n, false);
                }
            }
            h.poner_en(s, n, true);
        }
    }
}

/// «Restablecer <seccion>»: todo lo restablecible de la seccion. Las listas
/// del usuario (programas, regiones) no se tocan.
fn restablecer_seccion(s: Seccion, a: &mut Ajustes, cx: &Contexto) {
    let claves: Vec<Clave> = filas_de_seccion(s, a, cx)
        .into_iter()
        .map(|(c, _)| c)
        .collect();
    for c in claves {
        if c.restablecible() {
            restablecer(c, a);
        }
    }
}

fn aplicar_interruptor(a: &mut Ajustes, clave: Clave) {
    match clave {
        Clave::Arranque => a.arranque_con_windows = !a.arranque_con_windows,
        // Apagar la ultima no hace nada (siempre queda una).
        Clave::FquFuncion(i) => {
            if let Some(f) = Funcion::TODAS.get(usize::from(i)) {
                let ahora = a.funciones_que_uso.eleccion();
                let e = ahora.con(*f, !ahora.usa(*f));
                poner_funciones_que_uso(a, &e);
            }
        }
        Clave::AsistenteRevisarVoz => a.asistente.revisar_lo_dicho = !a.asistente.revisar_lo_dicho,
        Clave::LlamadaInterrumpir => a.llamada.interrumpir = !a.llamada.interrumpir,
        Clave::AgenteEncendido => a.agente.encendido = !a.agente.encendido,
        Clave::AgenteVoz => a.agente.voz = !a.agente.voz,
        Clave::Navegar => a.navegar.encendido = !a.navegar.encendido,
        Clave::AgenteManejar => a.agente.manejar = !a.agente.manejar,
        Clave::AgenteVozEnVivo => a.agente.voz_en_vivo = !a.agente.voz_en_vivo,
        Clave::LlamadaTurnos => a.llamada.turnos_listos = !a.llamada.turnos_listos,
        Clave::LlamadaAdelantar => a.llamada.adelantar = !a.llamada.adelantar,
        Clave::LlamadaMuletillas => a.llamada.muletillas = !a.llamada.muletillas,
        Clave::LlamadaDosIdiomas => a.llamada.dos_idiomas = !a.llamada.dos_idiomas,
        Clave::JevFuncion(i) => {
            if let Some((f, _, _)) = FUNCIONES_JEV.get(i as usize) {
                let s = jev_de(&mut a.jev, *f);
                *s = !*s;
            }
        }
        Clave::PdfAligerar => a.pdf.aligerar_al_entrar = !a.pdf.aligerar_al_entrar,
        Clave::PdfBotonTomar => a.pdf.boton_de_tomar = !a.pdf.boton_de_tomar,
        Clave::RendInercia => {
            a.rendimiento.inercia_planos = !a.rendimiento.inercia_planos;
            pindesk_cad::inercia::fijar(a.rendimiento.inercia_planos);
        }
        Clave::RendAvisar => {
            a.rendimiento.avisar_si_va_lento = !a.rendimiento.avisar_si_va_lento;
            crate::va_lento::aplicar(
                &a.rendimiento.optimizaciones,
                a.rendimiento.avisar_si_va_lento,
            );
        }
        Clave::Apilar => {
            // Cero apaga la pila; encenderla vuelve a su numero de fabrica
            // (el numero ya no mide nada, ver `Capturas::apilar_segundos`).
            a.capturas.apilar_segundos = if a.capturas.apilar_segundos == 0 {
                Ajustes::default().capturas.apilar_segundos.max(1)
            } else {
                0
            };
        }
        Clave::PestanaBandeja => a.capturas.pestana_bandeja = !a.capturas.pestana_bandeja,
        Clave::GuardarCopiado => a.capturas.guardar_copiado = !a.capturas.guardar_copiado,
        Clave::ImanActivo => a.enganche.activo = !a.enganche.activo,
        Clave::ImanEsquinas => a.enganche.esquinas = !a.enganche.esquinas,
        Clave::ImanMedios => a.enganche.medios = !a.enganche.medios,
        Clave::ImanCentros => a.enganche.centros = !a.enganche.centros,
        Clave::GuiasAlMover => a.guias.activo = !a.guias.activo,
        Clave::PredecirArrastre => a.arrastre.predecir = !a.arrastre.predecir,
        Clave::CursorDibujado => a.arrastre.cursor_dibujado = !a.arrastre.cursor_dibujado,
        Clave::Herramienta(n) => alternar_herramienta(a, sitio_elegido(), n),
        Clave::Presencia => a.sincro.presencia = !a.sincro.presencia,
        Clave::LoMioManda => a.sincro.lo_mio_manda = !a.sincro.lo_mio_manda,
        Clave::AbrirCon => a.abrir_con = !a.abrir_con,
        Clave::VistaRapida => a.vista_rapida = !a.vista_rapida,
        Clave::PinesAlAbrir => a.pines_al_abrir_solo_grupos = !a.pines_al_abrir_solo_grupos,
        Clave::IntegracionPixAgent => a.integraciones.pixagent = !a.integraciones.pixagent,
        Clave::IntegracionPixAgentFijar => {
            a.integraciones.pixagent_fijar = !a.integraciones.pixagent_fijar
        }
        Clave::IntegracionLecturaVeloz => {
            a.integraciones.lectura_veloz = !a.integraciones.lectura_veloz
        }
        Clave::IntegracionRustyfiles => {
            let instalado = pindesk_shell::abrir::rustyfiles_instalado().is_some();
            a.integraciones.rustyfiles = Some(!pindesk_explorador::interruptor(
                a.integraciones.rustyfiles,
                instalado,
            ));
        }
        Clave::MedirFotogramas => a.rendimiento.medir_fotogramas = !a.rendimiento.medir_fotogramas,
        Clave::Ritmo => a.rendimiento.ritmo = !a.rendimiento.ritmo,
        Clave::Paneo => a.rendimiento.paneo_por_composicion = !a.rendimiento.paneo_por_composicion,
        Clave::OcrCorregir => a.ocr.corregir = !a.ocr.corregir,
        Clave::AvisoAntes(i) => {
            if let Some(m) = pindesk_frase::avisos::OPCIONES.get(usize::from(i)) {
                let antes = a.avisos.antes();
                a.avisos.antelaciones =
                    pindesk_frase::avisos::con_antelacion(&antes, *m, !antes.contains(m));
            }
        }
        Clave::AvisoNoMolestar => a.avisos.sonar_con_no_molestar = !a.avisos.sonar_con_no_molestar,
        Clave::AvisoSonido => a.avisos.sonido = !a.avisos.sonido,
        _ => {}
    }
}

fn aplicar_opcion(a: &mut Ajustes, clave: Clave, cual: usize) {
    match clave {
        Clave::AvisoNivel => {
            if let Some(n) = pindesk_frase::avisos::Nivel::TODOS.get(cual) {
                a.avisos.predeterminado = n.numero();
            }
        }
        Clave::LlamadaOido => {
            if let Some(e) = pindesk_voz::llamada::oido::EleccionDelOido::OPCIONES.get(cual) {
                a.llamada.oido = e.guardar().to_string();
            }
        }
        Clave::LlamadaVoz => {
            let raiz = crate::ocr_motor::raiz().unwrap_or_default();
            let idioma = pindesk_store::resolver_idioma(
                &pindesk_shell::entorno::locale_del_sistema(),
                a.idioma,
            );
            let t = Catalogo::nuevo(idioma);
            if let Some((g, _)) = crate::ajustes_voz::voces(&t, &raiz, idioma).get(cual) {
                a.llamada.voz = g.clone();
            }
        }
        Clave::LlamadaSensibilidad => a.llamada.sensibilidad = cual.min(2) as u8,
        Clave::OcrMotor => {
            a.ocr.motor = if cual == 1 {
                MotorOcr::Indra
            } else {
                MotorOcr::Windows
            };
            // Elegir Indra es pedirlo: si no esta, se baja ya (la fila dice
            // antes cuanto pesa y de quien es la licencia). Volver a Windows
            // corta una descarga a medias.
            match (a.ocr.motor, crate::ocr_motor::raiz()) {
                (MotorOcr::Indra, Some(r)) if !crate::ocr_motor::indra_listo(&r) => {
                    crate::ocr_motor::empezar_descarga(r)
                }
                (MotorOcr::Windows, _) if crate::ocr_motor::bajando() => {
                    crate::ocr_motor::cancelar_descarga()
                }
                _ => {}
            }
        }
        Clave::SitioHerramientas => SITIO_HERRAMIENTAS.with(|c| c.set(cual.min(SITIOS.len()))),
        Clave::Color => {
            a.formato_color = match cual {
                1 => FormatoColor::Rgb,
                2 => FormatoColor::Hsl,
                _ => FormatoColor::Hex,
            }
        }
        // Cosmos es su propio juego de colores: ponerlo deja el estilo en el
        // de siempre (Android `setModoNoche`), y lo mismo el color del tema
        // (Android 0.242). El dia o la noche de debajo se queda: vuelve al
        // quitar Cosmos.
        Clave::Aspecto if cual == 0 => {
            a.tema_cosmos = true;
            a.estilo_color = EstiloColor::Clasico;
            a.color_tema = ColorTema::DeSiempre;
        }
        Clave::Aspecto => {
            if let Some(m) = ModoNoche::TODOS.get(cual - 1) {
                a.modo_noche = *m;
                a.tema_cosmos = false;
            }
        }
        Clave::EstiloColor => {
            a.estilo_color = if cual == 1 {
                EstiloColor::Aurora
            } else {
                EstiloColor::Clasico
            };
            // Aurora no se lleva con Cosmos: elegirlo lo apaga, para que se vea
            // (Android `setEstiloDeColor`).
            if a.estilo_color == EstiloColor::Aurora {
                a.tema_cosmos = false;
            }
            // Elegir un estilo es querer verlo: el color del tema, que
            // mandaria sobre el, vuelve al de siempre (Android 0.242).
            a.color_tema = ColorTema::DeSiempre;
        }
        Clave::VistaPrincipal => {
            a.vista_principal = if cual == 1 {
                VistaPrincipal::Mesa
            } else {
                VistaPrincipal::Chat
            };
        }
        Clave::ColorTema => {
            let c = ColorTema::TODOS.get(cual).copied().unwrap_or_default();
            a.color_tema = c;
            // Uno de la paleta queda como el ultimo, para los acentos del
            // negro; y un color no se lleva con Cosmos.
            if c.semilla().is_some() {
                a.color_tema_ultimo = Some(c);
            }
            if c != ColorTema::DeSiempre {
                a.tema_cosmos = false;
            }
        }
        Clave::Nivel => {
            a.rendimiento.nivel = match cual {
                1 => PreferenciaNivel::Completo,
                2 => PreferenciaNivel::Ligero,
                _ => PreferenciaNivel::Auto,
            }
        }
        Clave::RendOptimizacion(i) => {
            use pindesk_store::ajustes::Eleccion;
            if let Some(o) = pindesk_ui::rendimiento::OPTIMIZACIONES.get(i as usize) {
                a.rendimiento.optimizaciones.poner(
                    o.id,
                    match cual {
                        1 => Eleccion::Si,
                        2 => Eleccion::No,
                        _ => Eleccion::Auto,
                    },
                );
            }
            // Vale al momento, sin esperar a cerrar los ajustes.
            crate::va_lento::aplicar(
                &a.rendimiento.optimizaciones,
                a.rendimiento.avisar_si_va_lento,
            );
        }
        Clave::Ahorro => {
            a.rendimiento.ahorro = match cual {
                1 => PreferenciaAhorro::Siempre,
                2 => PreferenciaAhorro::Nunca,
                _ => PreferenciaAhorro::Auto,
            }
        }
        Clave::VozSegundo => {
            a.voz.segundo_idioma = SEGUNDOS_IDIOMAS
                .get(cual)
                .map(|(c, _)| c.to_string())
                .unwrap_or_default();
        }
        Clave::AsistenteMotor => {
            let p = crate::asistente::nube::OPCIONES
                .get(cual)
                .copied()
                .unwrap_or(pindesk_ia::nube::Proveedor::Claude);
            a.asistente.motor = p.id().to_string();
        }
        Clave::AsistenteDocsNube => {
            use crate::asistente::documentos::PermisoNube;
            let p = [PermisoNube::Preguntar, PermisoNube::Si, PermisoNube::No]
                .get(cual)
                .copied()
                .unwrap_or(PermisoNube::Preguntar);
            a.asistente.documentos_a_la_nube = p.clave().to_string();
        }
        Clave::AsistenteCalidad => {
            a.asistente.calidad = pindesk_ia::nube::calidad::Modo::TODOS
                .get(cual)
                .copied()
                .unwrap_or_default()
                .id()
                .to_string();
        }
        Clave::AsistentePensar => {
            a.asistente.pensar = match cual {
                1 => Some(true),
                2 => Some(false),
                _ => None,
            }
        }
        Clave::VozGama => {
            a.voz.gama = crate::motor_de_voz::guardar(cual);
            // Vale ya (no al cerrar): la fila dice enseguida lo de la gama
            // nueva. Elegir una a mano es pedirla: lo que le falte se baja.
            crate::motor_de_voz::aplicar(a);
            if cual != 0
                && let Some(r) = crate::ocr_motor::raiz()
            {
                let idioma = pindesk_store::resolver_idioma(
                    &pindesk_shell::entorno::locale_del_sistema(),
                    a.idioma,
                );
                let idiomas = crate::motor_de_voz::idiomas(a, idioma);
                crate::motor_de_voz::bajar_lo_que_falta(r, &idiomas);
            }
        }
        Clave::VozModo => {
            a.voz.modo_de_idiomas = if cual == 1 {
                ModoDeIdiomas::TodoEnUno
            } else {
                ModoDeIdiomas::CadaUno
            };
        }
        Clave::PdfIconoTomar => {
            if let Some(i) = pindesk_store::ajustes::IconoDeTomar::TODOS.get(cual) {
                a.pdf.icono_de_tomar = *i;
                // Al momento en los visores abiertos (Android 53ed8666); se
                // guarda al cerrar, con lo demas.
                crate::icono_de_tomar::poner(*i);
            }
        }
        Clave::PdfNivel => {
            a.pdf.nivel = match cual {
                0 => NivelPdf::SinPerdida,
                2 => NivelPdf::Pequeno,
                3 => NivelPdf::Extremo,
                _ => NivelPdf::Equilibrado,
            }
        }
        Clave::Suavizado => {
            a.tinta.suavizado = if cual == 1 {
                Suavizado::Natural
            } else {
                Suavizado::Excalidraw
            };
        }
        _ => {}
    }
}

/// La posicion de una preferencia de idioma en el selector (0, «el de
/// Windows»; despues `Idioma::TODOS`).
fn indice_de_idioma(p: PreferenciaIdioma) -> u32 {
    PreferenciaIdioma::opciones()
        .position(|o| o == p)
        .unwrap_or(0) as u32
}

/// Lo que se lee en el selector de idioma: el nombre en su lengua.
fn nombre_de_preferencia(p: PreferenciaIdioma, t: &Catalogo) -> String {
    match p.idioma() {
        Some(i) => i.nombre_propio().to_string(),
        None => t.t("ajustes-idioma-sistema"),
    }
}

fn aplicar_numero(a: &mut Ajustes, clave: Clave, n: u32) {
    match clave {
        Clave::FquInicio => {
            let ahora = a.funciones_que_uso.eleccion();
            if let Some(i) = ahora.inicios_posibles().get(n as usize) {
                poner_funciones_que_uso(a, &ahora.con_inicio(*i));
            }
        }
        Clave::Idioma => {
            a.idioma = PreferenciaIdioma::opciones()
                .nth(n as usize)
                .unwrap_or(PreferenciaIdioma::Sistema)
        }
        Clave::RetardoCaptura => a.retardo_captura_s = n,
        Clave::LimiteScroll => a.limite_scroll_px = n,
        Clave::GifRitmo => a.gif.por_segundo = n,
        Clave::GifRetardo => a.gif.retardo_s = n,
        Clave::Caducidad => a.capturas.dias_caducidad = n,
        Clave::IconoSegundos => a.capturas.icono_segundos = n,
        Clave::ImanRadio => a.enganche.radio_px = n as f32,
        // Cero es «Auto»: el valor del propio motor (`Mandos::default`).
        Clave::CorteMinimo => a.tinta.corte_minimo = (n > 0).then(|| n as f32 / 10.0),
        Clave::Beta => a.tinta.beta = (n > 0).then(|| n as f32 / 1000.0),
        _ => {}
    }
}

/// Quita un programa o una region de su lista.
fn quitar(a: &mut Ajustes, clave: Clave) {
    match clave {
        Clave::Ignorado(i) if i < a.ignorar_programas.len() => {
            a.ignorar_programas.remove(i);
        }
        Clave::Region(i) if i < a.regiones.len() => {
            a.regiones.remove(i);
        }
        _ => {}
    }
}

/// Anade un programa a la lista de ignorados. Vacio o repetido (sin
/// distinguir mayusculas ni el `.exe`) no anade nada.
fn anadir_ignorado(a: &mut Ajustes, texto: &str) -> bool {
    let nombre = texto.trim().trim_matches('"').trim();
    if nombre.is_empty() {
        return false;
    }
    let base = |s: &str| {
        let s = s.trim().to_lowercase();
        s.strip_suffix(".exe").map(str::to_string).unwrap_or(s)
    };
    if a.ignorar_programas.iter().any(|p| base(p) == base(nombre)) {
        return false;
    }
    a.ignorar_programas.push(nombre.to_string());
    true
}

/// Pone (o quita, con `None`) el atajo de un comando o de una region.
fn poner_atajo(a: &mut Ajustes, clave: Clave, atajo: Option<Atajo>) {
    match clave {
        Clave::Comando(c) => {
            let (mut e, _) = Enlaces::de_ajustes(a);
            e.poner(c, atajo);
            a.comandos = e.a_tabla();
        }
        Clave::Region(i) => {
            if let Some(r) = a.regiones.get_mut(i) {
                r.atajo = atajo.map(|x| x.to_string());
            }
        }
        _ => {}
    }
}

/// Los ajustes de trabajo y su «Deshacer».
struct Copia {
    a: Ajustes,
    historial: Vec<Ajustes>,
}

impl Copia {
    /// Cambia la copia y apunta como estaba, si de verdad cambio algo.
    fn cambiar(&mut self, f: impl FnOnce(&mut Ajustes)) {
        let antes = self.a.clone();
        f(&mut self.a);
        // «Funciones que uso» vale al momento en el menu del icono, el
        // panel, el menu rapido y la rejilla de Funciones (Android 0.278).
        if self.a.funciones_que_uso != antes.funciones_que_uso {
            crate::funciones_que_uso::poner_de(&self.a);
        }
        // El boton «Tomar», al momento en los visores abiertos (como su
        // dibujo): al tocarlo, al restablecerlo o con la seccion entera. Se
        // guarda al cerrar, con lo demas.
        if self.a.pdf.boton_de_tomar != antes.pdf.boton_de_tomar {
            crate::icono_de_tomar::poner_boton(self.a.pdf.boton_de_tomar);
        }
        if self.a != antes {
            self.historial.push(antes);
            if self.historial.len() > HISTORIAL {
                self.historial.remove(0);
            }
        }
    }

    fn deshacer(&mut self) -> bool {
        match self.historial.pop() {
            Some(a) => {
                if a.funciones_que_uso != self.a.funciones_que_uso {
                    crate::funciones_que_uso::poner_de(&a);
                }
                if a.pdf.boton_de_tomar != self.a.pdf.boton_de_tomar {
                    crate::icono_de_tomar::poner_boton(a.pdf.boton_de_tomar);
                }
                self.a = a;
                true
            }
            None => false,
        }
    }
}

/// La ruta del ejecutable instalado, la misma que inscribe `main.rs`.
fn ruta_exe() -> Option<std::path::PathBuf> {
    pindesk_shell::entorno::directorio_del_ejecutable()
        .ok()
        .map(|d| d.join(pindesk_shell::entorno::EXE))
}

/// Si la fila `i` es la caja de una clave de API (se pinta tapada, no se
/// copia y se vacia al salir).
fn es_clave(filas: &[(Clave, Fila)], i: usize) -> bool {
    matches!(
        filas.get(i),
        Some((
            Clave::ClaveNube(_)
                | Clave::ClienteConexion(_)
                | Clave::ConectorToken(_)
                | Clave::ConectorCliente(_),
            _
        ))
    )
}

/// «Guardar y probar» la clave del proveedor `n`: lo escrito, o la guardada
/// si no se escribio nada. Vuelve en seguida; la prueba va en su hilo.
fn probar_clave(n: u8, escrito: &str, despertar: std::sync::Arc<dyn Fn() + Send + Sync>) {
    if n == CLAVE_JEV {
        crate::jev::guardar_y_probar(escrito, despertar);
        return;
    }
    if n == CLAVE_SONIOX {
        crate::clave_de_soniox::guardar_y_probar(escrito, despertar);
        return;
    }
    let Some(p) = pindesk_ia::nube::Proveedor::TODOS.get(n as usize).copied() else {
        return;
    };
    let clave = if escrito.trim().is_empty() {
        pindesk_ia::nube::claves::leer(p).unwrap_or_default()
    } else {
        escrito.to_string()
    };
    crate::asistente::nube::guardar_y_probar(p, &clave, despertar);
}

/// Lo escrito en una caja tapada: la clave de un proveedor (guardar y
/// probar) o el ID de cliente de una conexion (guardar).
fn guardar_secreto(clave: Clave, escrito: &str, despertar: std::sync::Arc<dyn Fn() + Send + Sync>) {
    match clave {
        Clave::ClaveNube(n) => probar_clave(n, escrito, despertar),
        Clave::ClienteConexion(n) => {
            if let Some(s) = pindesk_ia::conexiones::SERVICIOS.get(n as usize) {
                crate::asistente::conexiones::guardar_cliente(s, escrito, despertar);
            }
        }
        // Los conectores (Android `751dab1a`): el token (cifrado, y se
        // prueba) o el `client_id` de OAuth.
        Clave::ConectorToken(i) | Clave::ConectorCliente(i) => {
            let Some(c) = crate::conectores::lista().get(i as usize).cloned() else {
                return;
            };
            if matches!(clave, Clave::ConectorToken(_)) {
                crate::conectores::guardar_token(&c.id, escrito, despertar);
            } else {
                crate::conectores::guardar_client_id(&c.id, escrito, despertar);
            }
        }
        _ => {}
    }
}

/// Conectar (o desconectar, si ya lo esta o esta esperando al navegador).
/// Vuelve en seguida: la espera va en su hilo.
fn pulsar_conexion(clave: Clave, despertar: std::sync::Arc<dyn Fn() + Send + Sync>) {
    use crate::asistente::conexiones as conex;
    let Clave::Conexion(n) = clave else { return };
    let Some(s) = pindesk_ia::conexiones::SERVICIOS.get(n as usize) else {
        return;
    };
    if conex::conectado(s) || conex::conectando(s) {
        conex::desconectar(s, despertar);
    } else {
        conex::conectar(s, despertar);
    }
}

/// La escala de la interfaz del chat que hay guardada, en un escalon valido.
fn escala_guardada(ubicacion: &Ubicacion) -> u32 {
    pindesk_ui::chat::escala_valida(
        pindesk_store::estado::cargar(ubicacion)
            .escala_interfaz
            .unwrap_or(pindesk_ui::chat::ESCALA_POR_DEFECTO),
    )
}

/// El escalon de la escala de al lado: los mismos que Ctrl + «+» / «-» en
/// el chat, y en los topes se queda donde esta.
fn escala_tras(actual: u32, subir: bool) -> u32 {
    if subir {
        pindesk_ui::chat::escala_siguiente(actual)
    } else {
        pindesk_ui::chat::escala_anterior(actual)
    }
}

/// Lo que se hace al pulsar un `Control::Boton`.
fn pulsar(clave: Clave, a: &Ajustes, ubicacion: &Ubicacion) {
    let resultado = match clave {
        // Los grupos de ventanas abren lo suyo en el hilo principal, que es
        // quien sabe lanzar cada ventana: el mismo `WM_COMMAND` de la bandeja.
        Clave::GruposVentanas => {
            if !pindesk_shell::mensajero::pedir_ventana_principal(crate::ID_GRUPOS_VENTANAS) {
                tracing::warn!("ajustes: nadie escucha para abrir los grupos de ventanas");
            }
            Ok(())
        }
        Clave::BorrarClave(i) => {
            if i == CLAVE_JEV {
                crate::jev::borrar();
            } else if i == CLAVE_SONIOX {
                crate::clave_de_soniox::borrar();
            } else if let Some(p) = pindesk_ia::nube::Proveedor::TODOS.get(i as usize) {
                crate::asistente::nube::borrar(*p);
            }
            Ok(())
        }
        Clave::Carpeta => {
            let carpeta = crate::galeria_capturas::carpeta(ubicacion);
            let _ = std::fs::create_dir_all(&carpeta);
            pindesk_shell::abrir::abrir(&carpeta)
        }
        Clave::Fichero => {
            // Si aun no existe (nadie cambio nada nunca) se crea con lo de
            // fabrica, para que haya algo que abrir.
            let ruta = ubicacion.fichero_ajustes();
            if !ruta.exists()
                && let Err(e) = pindesk_store::ajustes::guardar_conservando(ubicacion, a)
            {
                tracing::warn!(?e, "no se pudo crear el fichero de ajustes");
            }
            pindesk_shell::abrir::abrir(&ruta)
        }
        Clave::Predeterminada => {
            // Si se acaba de encender «Ofrecer PinDesk» y aun no se ha
            // guardado, se inscribe ya: sin eso Configuracion no la lista.
            if a.abrir_con
                && let Some(exe) = ruta_exe()
                && let Err(e) =
                    pindesk_shell::asociaciones::registrar(&exe, &crate::formato_a_la_vista)
            {
                tracing::warn!(?e, "no se pudo registrar PinDesk para imagenes y videos");
            }
            // La pagina de PinDesk en Configuracion (Windows 11:
            // `ms-settings:defaultapps?registeredAppUser=PinDesk`, con su
            // «Establecer predeterminado») y la linea de que pulsar.
            crate::predeterminada::abrir_y_explicar();
            Ok(())
        }
        Clave::OcrLicencia => pindesk_shell::abrir::abrir(std::path::Path::new(LICENCIA_INDRA)),
        Clave::OcrBorrar => {
            crate::ocr_motor::borrar(ubicacion.raiz());
            Ok(())
        }
        Clave::VozQwen3Licencia => pindesk_shell::abrir::abrir(std::path::Path::new(
            pindesk_voz::qwen3::catalogo::ENLACE_LICENCIA,
        )),
        Clave::VozGamaBajar => {
            let idioma = pindesk_store::resolver_idioma(
                &pindesk_shell::entorno::locale_del_sistema(),
                a.idioma,
            );
            let idiomas = crate::motor_de_voz::idiomas(a, idioma);
            crate::motor_de_voz::bajar_lo_que_falta(ubicacion.raiz().to_path_buf(), &idiomas);
            Ok(())
        }
        Clave::VozQwen3Borrar => {
            crate::voz_motor::borrar(ubicacion.raiz());
            Ok(())
        }
        Clave::VozVoskBorrar => {
            crate::voz_en_vivo::borrar(ubicacion.raiz());
            Ok(())
        }
        Clave::LlamadaModelo => {
            let idioma = pindesk_store::resolver_idioma(
                &pindesk_shell::entorno::locale_del_sistema(),
                a.idioma,
            );
            let segundo = crate::ajustes_voz::segundo_idioma(a, idioma);
            crate::ajustes_voz::bajar_ahora(
                ubicacion.raiz().to_path_buf(),
                idioma,
                segundo.as_deref(),
                &a.llamada.oido,
                a.llamada.turnos_listos,
            );
            Ok(())
        }
        Clave::LlamadaMicro => {
            crate::ajustes_voz::alternar_prueba();
            Ok(())
        }
        Clave::PrivPolitica => crate::privacidad::abrir_politica(),
        Clave::PrivDestino(i) => {
            // A la seccion donde se enciende o se apaga (la ventana la toma
            // en su siguiente vuelta, como `ir_a_las_claves`).
            let s = crate::privacidad::DESTINOS
                .get(usize::from(i))
                .and_then(seccion_de_destino);
            if let Some(i) = s.and_then(|s| SECCIONES.iter().position(|x| *x == s)) {
                SECCION_PEDIDA.store(i, Ordering::SeqCst);
            }
            Ok(())
        }
        Clave::PrivCarpeta => pindesk_shell::abrir::abrir(ubicacion.raiz()),
        Clave::IntegracionPagina(i) => {
            let url = match i {
                0 => pindesk_pixagent::README,
                1 => crate::integraciones::ENLACE_LECTURA_VELOZ,
                _ => crate::integraciones::ENLACE_LETRASYNC,
            };
            pindesk_shell::abrir::abrir(std::path::Path::new(url))
        }
        // Se mira otra vez: puede haberse desinstalado con Ajustes abierto.
        Clave::IntegracionPromax => {
            if let Some(exe) = pindesk_calculadora::app::instalada()
                && let Err(e) = pindesk_calculadora::app::abrir(&exe)
            {
                tracing::warn!(?e, exe = %exe.display(), "ajustes: no se pudo abrir Calculator PROMAX");
            }
            Ok(())
        }
        Clave::PrivReportes => {
            pindesk_shell::abrir::abrir(&crate::privacidad::fichero(ubicacion.raiz()))
        }
        Clave::AsistenteBorrarLocales => {
            if let Err(e) = crate::asistente::modelos_viejos::borrar() {
                tracing::warn!(?e, "ajustes: no se pudieron borrar los modelos locales");
            }
            Ok(())
        }
        _ => Ok(()),
    };
    if let Err(e) = resultado {
        tracing::warn!(?e, ?clave, "no se pudo abrir desde los ajustes");
    }
}

/// Lo que toca a Windows y no se aplica solo: al cerrar, si cambio.
fn aplicar_al_cerrar(antes: &Ajustes, a: &Ajustes, ubicacion: &Ubicacion) {
    crate::caducidad_capturas::fijar_dias(a.capturas.dias_caducidad);
    let Some(exe) = ruta_exe() else { return };
    if a.arranque_con_windows != antes.arranque_con_windows {
        match pindesk_shell::arranque::establecer(
            a.arranque_con_windows,
            ubicacion.es_portable(),
            &exe,
        ) {
            Ok(()) | Err(pindesk_shell::arranque::ErrorArranque::ModoPortable) => {}
            Err(e) => tracing::warn!(?e, "no se pudo cambiar el arranque con Windows"),
        }
    }
    if a.abrir_con != antes.abrir_con {
        // Lo mismo que hace `main.rs` al arrancar.
        if a.abrir_con {
            if let Err(e) = pindesk_shell::asociaciones::registrar(&exe, &crate::formato_a_la_vista)
            {
                tracing::warn!(?e, "no se pudo registrar PinDesk para imagenes y videos");
            }
            if let Err(e) = pindesk_shell::abrir_con::inscribir(&exe) {
                tracing::warn!(?e, "no se pudo inscribir en «Abrir con»");
            }
        } else {
            pindesk_shell::asociaciones::quitar();
            if let Err(e) = pindesk_shell::abrir_con::desinscribir(&exe) {
                tracing::warn!(?e, "no se pudo borrar de «Abrir con»");
            }
        }
    }
}

// --- Dentro de la ventana del chat ---------------------------------------------
//
// **Sin ventana propia (9-dic-2026).** El dueno: «quiero que TODAS las
// configuraciones se abran dentro de la misma ventana de PinDesk. Le doy a
// Sincronizacion o a alguna configuracion y me aparece la otra ventana
// antigua, y no esta bien [...] como en Telegram». Los ajustes son ahora una
// [`Sesion`]: la copia de trabajo, el estado, las cajas y las filas, que el
// chat (`ventana_chat::ajustes_en_el_chat`) hospeda en su panel. Recibe los
// eventos con los puntos ya en su «ventana» de siempre y se pinta con el
// origen corrido y sin la columna de las secciones (la lista del panel hace
// de columna). Las filas, los golpes y lo que hace cada uno son los de
// antes: no se duplica nada.
//
// Como antes en su hilo, el principal sigue capturando con los ajustes
// abiertos: al salir de una seccion con cambios, se guardan y se dejan para
// el (`tomar_cambios`), que los aplica (los atajos, sobre todo).

/// La ventana que hospeda una seccion ahora (la del chat), 0 si ninguna.
/// Despertarla hace que recoja lo pedido (otra seccion, un atajo).
static ABIERTA: AtomicIsize = AtomicIsize::new(0);
/// Los ajustes nuevos que dejo una seccion al cerrarse con cambios (ya
/// guardados en el fichero), a la espera de que el hilo principal los aplique.
static CAMBIOS: Mutex<Option<Ajustes>> = Mutex::new(None);
/// Los ajustes que valen ahora: los del hilo principal al pedir abrir, o
/// los que dejo la ultima seccion. Sin ninguno, los del fichero.
static VIGENTES: Mutex<Option<Ajustes>> = Mutex::new(None);
/// Hay una fila grabando un atajo.
static GRABANDO: AtomicBool = AtomicBool::new(false);
/// La combinacion pulsada mientras se graba que ya era un atajo registrado:
/// `RegisterHotKey` se la come antes de que llegue a la ventana, asi que se
/// la entrega el hilo principal (`entregar_atajo`).
static ATAJO_ENTREGADO: Mutex<Option<Atajo>> = Mutex::new(None);

/// **Abre los ajustes** (la bandeja, el menu del icono, «Ajustes…» de
/// cualquier sitio): dentro del chat, en la seccion pedida antes con
/// [`ir_a_seccion`] o [`buscar`], o en la lista si no se pidio ninguna. El
/// chat se abre si estaba cerrado. `actual` son los ajustes del hilo
/// principal; `app`, su ventana (ya no hace falta: se la encuentra al
/// guardar).
pub fn lanzar(idioma: Idioma, actual: Ajustes, ubicacion: Ubicacion, _app: isize) {
    poner_vigentes(actual);
    crate::ventana_chat::abrir_dentro(crate::ventana_chat::Dentro::Ajustes, idioma, ubicacion);
}

/// Los ajustes del hilo principal, para la proxima seccion que se abra.
pub fn poner_vigentes(a: Ajustes) {
    if let Ok(mut v) = VIGENTES.lock() {
        *v = Some(a);
    }
}

fn vigentes(ubicacion: &Ubicacion) -> Ajustes {
    if let Some(a) = VIGENTES.lock().ok().and_then(|v| v.clone()) {
        return a;
    }
    pindesk_store::ajustes::cargar(ubicacion).unwrap_or_else(|e| {
        tracing::warn!(?e, "ajustes: no se pudo leer el fichero; los de fabrica");
        Ajustes::default()
    })
}

/// Despierta a quien hospeda una seccion, si hay alguien.
fn despertar_la_abierta() {
    let ya = ABIERTA.load(Ordering::SeqCst);
    if ya > 0 {
        pindesk_shell::overlay::despertar(ya);
    }
}

/// La seccion que se pidio desde fuera, para la proxima vez que se mire
/// (al abrirse o en su siguiente vuelta); `usize::MAX`: ninguna.
static SECCION_PEDIDA: AtomicUsize = AtomicUsize::new(usize::MAX);

/// **Abrir en las claves de la IA** (1-nov-2026, los puntitos del estado de
/// las IA del chat): la proxima vez que se abran los ajustes, o ya si estan
/// abiertos, «Asistente», donde van las claves de Claude, DeepSeek y
/// TypeSafe (Jev). Quien llama pide despues abrir los ajustes como siempre.
pub fn ir_a_las_claves() {
    ir_a_seccion(Seccion::Asistente.nombre());
}

/// **Abrir en Ajustes → General → Rendimiento** (el aviso «va lento»): como
/// [`ir_a_las_claves`], con la seccion General, donde va su grupo.
pub fn ir_al_rendimiento() {
    ir_a_seccion(Seccion::General.nombre());
}

/// La seccion que se ve ahora (`usize::MAX`: ninguna). La lee el arbol de la
/// pantalla del agente (`asistente::la_app`).
static SECCION_ACTUAL: AtomicUsize = AtomicUsize::new(usize::MAX);

/// **Las secciones de Ajustes**: su nombre interno y su titulo, en orden
/// (el mapa de la app del agente).
pub fn secciones(t: &Catalogo) -> Vec<(&'static str, String)> {
    SECCIONES
        .iter()
        .map(|s| (s.nombre(), s.titulo(t)))
        .collect()
}

/// **El icono de una seccion** por su nombre interno (los ajustes dentro
/// del chat pintan los mismos). `None`: no hay ninguna asi.
pub(crate) fn icono_de_seccion(nombre: &str) -> Option<&'static Icono> {
    SECCIONES
        .iter()
        .find(|s| s.nombre() == nombre)
        .map(|s| s.icono())
}

/// Lo que se pidio buscar desde fuera (los ajustes dentro del chat, «Buscar
/// en todos los ajustes»), para la proxima vez que se mire.
static BUSQUEDA_PEDIDA: Mutex<Option<String>> = Mutex::new(None);

/// **Abrir buscando `texto`** (8-dic-2026, los ajustes dentro del chat):
/// lo que encuentra en todas las secciones. Como [`ir_a_seccion`], quien
/// llama abre despues los ajustes.
pub fn buscar(texto: &str) {
    if let Ok(mut b) = BUSQUEDA_PEDIDA.lock() {
        *b = Some(texto.trim().to_string());
    }
    despertar_la_abierta();
}

fn tomar_busqueda_pedida() -> Option<String> {
    BUSQUEDA_PEDIDA
        .lock()
        .ok()
        .and_then(|mut b| b.take())
        .filter(|t| !t.is_empty())
}

/// **Abrir en una seccion** por su nombre interno (`voz`, `asistente`…), como
/// [`ir_a_las_claves`]: quien llama abre despues los ajustes. `false`: no hay
/// ninguna asi.
pub fn ir_a_seccion(nombre: &str) -> bool {
    let Some(i) = SECCIONES.iter().position(|s| s.nombre() == nombre) else {
        return false;
    };
    SECCION_PEDIDA.store(i, Ordering::SeqCst);
    despertar_la_abierta();
    true
}

/// **Pide abrir una seccion por su indice**, con lo que tuviera escrito en
/// su buscador (volver atras a ella en una [`Sesion`] nueva).
pub(crate) fn pedir_lugar(seccion: usize, busqueda: &str) {
    if seccion < SECCIONES.len() {
        SECCION_PEDIDA.store(seccion, Ordering::SeqCst);
    }
    if !busqueda.trim().is_empty() {
        buscar(busqueda);
    }
}

/// Si hay pedida una seccion o una busqueda (quien hospeda abre entonces
/// una [`Sesion`] en vez de la lista).
pub(crate) fn hay_algo_pedido() -> bool {
    SECCION_PEDIDA.load(Ordering::SeqCst) < SECCIONES.len()
        || BUSQUEDA_PEDIDA
            .lock()
            .ok()
            .is_some_and(|b| b.as_ref().is_some_and(|t| !t.is_empty()))
}

/// La ventana que ensena una seccion de Ajustes (la del chat) y el nombre
/// interno de esa seccion, o nada.
pub fn abierta() -> Option<(isize, &'static str)> {
    let h = ABIERTA.load(Ordering::SeqCst);
    let i = SECCION_ACTUAL.load(Ordering::SeqCst);
    (h > 0).then(|| (h, SECCIONES.get(i).map(|s| s.nombre()).unwrap_or("general")))
}

fn tomar_seccion_pedida() -> Option<usize> {
    let i = SECCION_PEDIDA.swap(usize::MAX, Ordering::SeqCst);
    (i < SECCIONES.len()).then_some(i)
}

/// Los ajustes que dejo una seccion al cerrarse con cambios, una sola vez.
/// Lo mira el hilo principal en cada vuelta de su bucle.
pub fn tomar_cambios() -> Option<Ajustes> {
    CAMBIOS.lock().ok().and_then(|mut c| c.take())
}

/// Si una seccion esta grabando un atajo ahora mismo.
pub fn grabando_atajo() -> bool {
    GRABANDO.load(Ordering::SeqCst)
}

/// Entrega a la fila que graba la combinacion de un atajo ya registrado (ver
/// `ATAJO_ENTREGADO`) y despierta a quien la hospeda para que la recoja.
pub fn entregar_atajo(atajo: Atajo) {
    if let Ok(mut a) = ATAJO_ENTREGADO.lock() {
        *a = Some(atajo);
    }
    despertar_la_abierta();
}

fn tomar_atajo_entregado() -> Option<Atajo> {
    ATAJO_ENTREGADO.lock().ok().and_then(|mut a| a.take())
}

/// Lo que pide una [`Sesion`] a quien la hospeda tras un evento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Salida {
    Sigue,
    /// «←», Esc sin nada mas que soltar o Ctrl+F: de vuelta a la lista
    /// (lo cambiado se guarda al soltar la sesion).
    Cerrar,
}

/// **La «ventana» donde se pinta una seccion**: lo que mide en logicos
/// (con la columna escondida) y la escala.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Medidas {
    pub ancho: f32,
    pub alto: f32,
    pub e: f32,
}

/// **Una seccion de Ajustes abierta** dentro de otra ventana: la copia de
/// trabajo y su «Deshacer», el estado de `pindesk-ui`, las cajas de escribir
/// y las filas medidas. Al soltarla (`Drop`) se guarda lo cambiado, se
/// aplica lo de Windows y se deja para el hilo principal.
pub(crate) struct Sesion<'a> {
    cx: Contexto<'a>,
    ubicacion: Ubicacion,
    /// Como estaban al abrir: si al salir son iguales, no se guarda nada.
    actual: Ajustes,
    copia: Copia,
    estado: Estado,
    cajas: Cajas,
    resaltado: Option<Golpe>,
    /// El ajuste al que llevo un resultado del buscador: se busca en su
    /// seccion en cuanto sus filas estan medidas.
    ir_al_ajuste: Option<Clave>,
    resalte_visto: bool,
    pintado: Option<(Estado, Option<Golpe>, u64, Vec<(Clave, Fila)>)>,
    version: u64,
    novedades_claves: u64,
    /// **Las filas de lo que hay en pantalla.** Se rehacen (y se miden)
    /// despues de cada evento y antes de pintar, NUNCA entre el pintado y el
    /// siguiente clic: el clic se reparte con exactamente las filas que se
    /// pintaron. Una fila que aparece sola (la de borrar Indra en cuanto la
    /// descarga deja algo en el disco) no mueve los clics sin repintar.
    filas: Vec<(Clave, Fila)>,
    /// La cabecera repartida a lo ancho de ahora (se rehace con las filas):
    /// la lista empieza debajo de lo que mida.
    cabecera: Cabecera,
    medidas: Medidas,
    /// **El aspecto, al momento** (22-nov-2026): el que esta puesto; en
    /// cuanto la copia dice otro, se pone para toda la app y se repinta todo
    /// lo abierto.
    aspecto_puesto: crate::apariencia::Huella,
    /// La ventana que la hospeda: duena de los dialogos (quitar un
    /// conector) y la que se despierta al acabar algo en otro hilo.
    hwnd: HWND,
    despertar: std::sync::Arc<dyn Fn() + Send + Sync>,
    /// Los decimales que va dejando la rueda de un panel tactil.
    rueda: pindesk_ui::paso_de_rueda::PasoDeRueda,
}

/// La suma de las novedades de lo que acaba en otro hilo (probar una clave,
/// una descarga): cuando cambia, se repinta.
fn novedades() -> u64 {
    crate::asistente::nube::novedades()
        + crate::asistente::conexiones::novedades()
        + crate::conectores::novedades()
        + pindesk_cuenta::novedades()
        + crate::jev::novedades()
        + crate::clave_de_soniox::novedades()
        + crate::asistente::probar_agente::novedades()
        + crate::pixagent::novedades()
        + crate::ocr_motor::novedades()
        + crate::voz_motor::novedades()
}

impl<'a> Sesion<'a> {
    /// **La abre** en la seccion pedida (o la primera), con los ajustes que
    /// valen ahora. `hwnd` es la ventana que la hospeda.
    pub(crate) fn nueva(
        textos: &'a Catalogo,
        ubicacion: &Ubicacion,
        hwnd: HWND,
        medidas: Medidas,
        medir: &impl Fn(&str, f32, f32) -> (f32, f32),
    ) -> Sesion<'a> {
        let actual = vigentes(ubicacion);
        let cx = Contexto {
            t: textos,
            carpeta: crate::galeria_capturas::carpeta(ubicacion)
                .display()
                .to_string(),
            automatizaciones: leer_automatizaciones(ubicacion),
            escala: escala_guardada(ubicacion),
        };
        let mut copia = Copia {
            a: actual.clone(),
            historial: Vec::new(),
        };
        // El dibujo de «Tomar» se elige tambien desde los visores (y se
        // guarda alli): el de ahora, no el de cuando se leyo el fichero.
        copia.a.pdf.icono_de_tomar = crate::icono_de_tomar::elegido();
        let mut estado = Estado::default();
        if let Some(i) = tomar_seccion_pedida() {
            estado.seccion = i;
        }
        if let Some(q) = tomar_busqueda_pedida() {
            estado.busqueda = q;
        }
        // Lo que se entregara para una grabacion vieja no vale para esta.
        let _ = tomar_atajo_entregado();
        let mut cajas = Cajas::default();
        cajas.traer(&estado);
        ABIERTA.store(hwnd.0 as isize, Ordering::SeqCst);
        let h = hwnd.0 as isize;
        let despertar: std::sync::Arc<dyn Fn() + Send + Sync> =
            std::sync::Arc::new(move || pindesk_shell::overlay::despertar(h));
        // Las descargas de Indra y de Qwen3-ASR avisan para pintar su avance.
        crate::ocr_motor::al_cambiar(despertar.clone());
        crate::voz_motor::al_cambiar(despertar.clone());
        let aspecto_puesto = crate::apariencia::Huella::de(&actual);
        let cabecera = cabecera_de(&estado, &[], medidas, textos, medir);
        let mut s = Sesion {
            cx,
            ubicacion: ubicacion.clone(),
            actual,
            copia,
            estado,
            cajas,
            resaltado: None,
            ir_al_ajuste: None,
            resalte_visto: false,
            pintado: None,
            version: 0,
            novedades_claves: novedades(),
            filas: Vec::new(),
            cabecera,
            medidas,
            aspecto_puesto,
            hwnd,
            despertar,
            rueda: Default::default(),
        };
        s.rehacer_filas(medir);
        s
    }

    fn zona(&self) -> Recta {
        contenido_dentro(self.medidas.ancho, self.medidas.alto, &self.cabecera)
    }

    fn rehacer_filas(&mut self, medir: &impl Fn(&str, f32, f32) -> (f32, f32)) {
        // Medir las filas solo necesita la x y el ancho de la lista, que no
        // dependen de la cabecera; la cabecera si depende de las filas (el
        // numero de resultados del buscador).
        self.filas = filas_medidas(
            &self.estado,
            &self.copia.a,
            &self.cx,
            self.zona(),
            self.medidas.e,
            medir,
        );
        self.cabecera = cabecera_de(&self.estado, &self.filas, self.medidas, self.cx.t, medir);
        let solo: Vec<Fila> = self.filas.iter().map(|(_, f)| f.clone()).collect();
        self.estado.desplazamiento =
            limitar_desplazamiento(self.estado.desplazamiento, &solo, self.zona());
    }

    /// Lo que mide ahora donde se pinta (la ventana del chat cambia de
    /// tamano): si cambia, las filas se vuelven a medir.
    pub(crate) fn poner_medidas(
        &mut self,
        m: Medidas,
        medir: &impl Fn(&str, f32, f32) -> (f32, f32),
    ) {
        if m != self.medidas {
            self.medidas = m;
            self.version += 1;
            self.rehacer_filas(medir);
        }
    }

    /// Lo que hay en un punto (logicos de la «ventana»).
    fn golpe_aqui(&self, l: Punto) -> Option<Golpe> {
        let solo: Vec<Fila> = self.filas.iter().map(|(_, f)| f.clone()).collect();
        pindesk_ui::ajustes::golpe_dentro(
            l,
            self.medidas.ancho,
            self.medidas.alto,
            &solo,
            &self.estado,
            !self.copia.historial.is_empty(),
            &self.cabecera,
        )
    }

    /// **Un evento**. `local` lleva un punto de la pantalla a la «ventana»
    /// (fisicos desde su origen); `medir` mide como el pintor.
    pub(crate) fn evento(
        &mut self,
        evento: &EventoOverlay,
        local: impl Fn(Punto) -> Punto,
        medir: &impl Fn(&str, f32, f32) -> (f32, f32),
    ) -> Salida {
        let e = self.medidas.e;
        let logico = |p: Punto| punto_logico(local(p), Punto { x: 0, y: 0 }, e);
        // Lo que la logica cambio por su cuenta (vaciar el buscador, abrir
        // unas palabras) pasa antes a las cajas.
        self.cajas.traer(&self.estado);
        let zona = self.zona();
        let mut salida = Salida::Sigue;
        match *evento {
            EventoOverlay::BotonPulsado(p) => {
                let l = logico(p);
                let golpe = self.golpe_aqui(l);
                if self.pulsar(golpe, l, local(p)) {
                    salida = Salida::Cerrar;
                }
            }
            EventoOverlay::RatonMovido(p) => {
                let ahora = self.golpe_aqui(logico(p));
                if ahora != self.resaltado {
                    self.resaltado = ahora;
                    self.version += 1;
                }
            }
            EventoOverlay::Rueda(delta) => {
                // Como en el chat: una muesca corre su paso y un panel
                // tactil, cada trocito en proporcion (`delta / 120` en
                // enteros dejaba los trocitos en 0). Con Ctrl, mas deprisa.
                let rapido = pindesk_shell::entrada::tecla_pulsada_ahora(VK_CONTROL);
                let solo: Vec<Fila> = self.filas.iter().map(|(_, f)| f.clone()).collect();
                self.estado.desplazamiento = pindesk_ui::ajustes::desplazamiento_tras_rueda(
                    self.estado.desplazamiento,
                    &mut self.rueda,
                    delta,
                    rapido,
                    &solo,
                    zona,
                );
                self.version += 1;
            }
            EventoOverlay::Caracter(c) => {
                // En la caja con el foco (la comun de la app).
                let escrito = self.estado.capturando.is_none()
                    && self
                        .cajas
                        .con_foco(self.estado.foco)
                        .is_some_and(|caja| caja.caracter(c));
                if escrito {
                    if self.estado.foco == Foco::Buscador {
                        self.estado.desplazamiento = 0;
                    }
                    self.cajas.llevar(&mut self.estado);
                    self.version += 1;
                }
            }
            // Las teclas de una caja de texto (flechas, Inicio/Fin,
            // Retroceso y Supr con o sin Ctrl, Ctrl+A/C/X/V/Z/Y...) son de la
            // caja con el foco; Escape e Intro siguen abajo.
            EventoOverlay::Tecla {
                vk, shift, ctrl, ..
            } if self.estado.capturando.is_none()
                && self.estado.foco != Foco::Nada
                && CajaLinea::es_suya(vk, shift, ctrl)
                // De la caja de una clave no se copia ni se corta.
                && !(ctrl
                    && (vk == u32::from(b'C') || vk == u32::from(b'X'))
                    && matches!(self.estado.foco, Foco::Entrada(i) if es_clave(&self.filas, i))) =>
            {
                if let Some(caja) = self.cajas.con_foco(self.estado.foco)
                    && caja
                        .tecla(vk, shift, ctrl, &mut crate::caja_texto::PortapapelesWindows)
                        .cambio()
                {
                    if self.estado.foco == Foco::Buscador {
                        self.estado.desplazamiento = 0;
                    }
                    self.cajas.llevar(&mut self.estado);
                }
                self.version += 1;
            }
            EventoOverlay::Tecla { vk, ctrl, .. } => {
                if self.tecla(vk, ctrl, zona) {
                    salida = Salida::Cerrar;
                }
                self.version += 1;
            }
            _ => {}
        }
        // Las filas pueden haber cambiado con el golpe: se rehacen para el
        // siguiente evento.
        self.rehacer_filas(medir);
        salida
    }

    /// Corre la lista `cuanto` logicos (hacia abajo, positivo).
    fn correr(&mut self, cuanto: i32, zona: Recta) {
        let solo: Vec<Fila> = self.filas.iter().map(|(_, f)| f.clone()).collect();
        self.estado.desplazamiento =
            limitar_desplazamiento(self.estado.desplazamiento + cuanto, &solo, zona);
        self.version += 1;
    }

    /// Una tecla que no es de una caja. Devuelve si hay que volver a la
    /// lista.
    fn tecla(&mut self, vk: u32, ctrl: bool, zona: Recta) -> bool {
        if let Some(i) = self.estado.capturando {
            match vk {
                // Escape cancela la grabacion, NO cierra.
                0x1B => self.estado.capturando = None,
                // Suprimir o Retroceso: quitar el atajo.
                0x2E | 0x08 => {
                    if let Some((clave, _)) = self.filas.get(i).cloned() {
                        self.copia.cambiar(|a| poner_atajo(a, clave, None));
                    }
                    self.estado.capturando = None;
                }
                // Los modificadores solos no cuentan.
                0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5 => {}
                _ => {
                    let modificadores = pindesk_shell::modificadores_pulsados();
                    if let Some(atajo) = Atajo::desde_teclado(vk, modificadores) {
                        if let Some((clave, _)) = self.filas.get(i).cloned() {
                            self.copia.cambiar(|a| poner_atajo(a, clave, Some(atajo)));
                        }
                        self.estado.capturando = None;
                    }
                    // Una tecla que no vale como atajo se ignora y se sigue
                    // esperando.
                }
            }
            return false;
        }
        if ctrl && vk == u32::from(b'F') {
            // El buscador es el de la lista.
            return true;
        }
        if self.estado.foco != Foco::Nada {
            let filas = &self.filas;
            match vk {
                0x1B => {
                    // Escape en las palabras (o en una clave) es Cancelar; y
                    // suelta el foco. Volver a la lista es el siguiente.
                    if let Foco::Entrada(i) = self.estado.foco
                        && (filas.get(i).is_some_and(|(c, _)| c.es_de_palabras())
                            || es_clave(filas, i))
                    {
                        self.estado.entrada.clear();
                    }
                    self.estado.foco = Foco::Nada;
                }
                0x0D => match self.estado.foco {
                    // Intro en una clave: guardar y probar.
                    Foco::Entrada(i) if es_clave(filas, i) => {
                        let texto = std::mem::take(&mut self.estado.entrada);
                        if let Some((clave, _)) = filas.get(i) {
                            guardar_secreto(*clave, &texto, self.despertar.clone());
                        }
                        self.estado.foco = Foco::Nada;
                    }
                    Foco::Entrada(i) if matches!(filas.get(i), Some((Clave::ConectorNuevo, _))) => {
                        let texto = std::mem::take(&mut self.estado.entrada);
                        crate::conectores::anadir_desde_ajustes(&texto, self.despertar.clone());
                    }
                    Foco::Entrada(i)
                        if matches!(filas.get(i), Some((Clave::AnadirIgnorado, _))) =>
                    {
                        let texto = std::mem::take(&mut self.estado.entrada);
                        self.copia.cambiar(|a| {
                            anadir_ignorado(a, &texto);
                        });
                    }
                    // Intro guarda las palabras y cierra la caja.
                    Foco::Entrada(i) if filas.get(i).is_some_and(|(c, _)| c.es_de_palabras()) => {
                        let texto = std::mem::take(&mut self.estado.entrada);
                        if let Some((clave, _)) = filas.get(i).cloned() {
                            self.copia
                                .cambiar(|a| poner_palabras_escritas(a, clave, &texto));
                        }
                        self.estado.foco = Foco::Nada;
                    }
                    _ => self.estado.foco = Foco::Nada,
                },
                _ => {}
            }
            return false;
        }
        match vk {
            _ if ctrl && vk == u32::from(b'Z') => {
                self.copia.deshacer();
            }
            0x1B => return true,
            // Flechas y paginas: la lista sube y baja.
            0x26 => self.correr(-PASO_RUEDA, zona),
            0x28 => self.correr(PASO_RUEDA, zona),
            0x21 => self.correr(-(zona.alto * 0.9) as i32, zona),
            0x22 => self.correr((zona.alto * 0.9) as i32, zona),
            _ => {}
        }
        false
    }

    /// **Un clic**: `golpe` es lo que habia en `l` (logicos); `fisico`, el
    /// punto desde el origen (las cajas de escribir lo quieren asi).
    /// Devuelve si hay que volver a la lista.
    fn pulsar(&mut self, golpe: Option<Golpe>, l: Punto, fisico: Punto) -> bool {
        let zona = self.zona();
        let mut cerrar = false;
        // Buscando, un clic en un resultado (fuera de sus mandos) lleva a su
        // seccion y a ese ajuste, resaltado.
        if golpe.is_none() && self.estado.buscando() {
            let solo: Vec<Fila> = self.filas.iter().map(|(_, f)| f.clone()).collect();
            if let Some(i) = pindesk_ui::ajustes::fila_en(
                l.x as f32,
                l.y as f32,
                &solo,
                self.estado.desplazamiento,
                zona,
            ) && let Some((seccion, clave)) = destino_del_resultado(&self.filas, i, self.cx.t)
            {
                self.estado.seccion = seccion;
                self.estado.busqueda.clear();
                self.estado.desplazamiento = 0;
                self.estado.foco = Foco::Nada;
                self.ir_al_ajuste = clave;
                self.version += 1;
            }
        }
        // Cualquier clic termina una grabacion de atajo en curso y decide a
        // donde va lo que se escriba.
        self.estado.capturando = None;
        let foco_antes = self.estado.foco;
        let filas = self.filas.clone();
        let es_palabras = |i: usize| filas.get(i).is_some_and(|(c, _)| c.es_de_palabras());
        // «Cambiar» en las palabras de una herramienta: la primera vez abre
        // su caja con lo de ahora; con la caja abierta, guarda lo escrito.
        let guardar_palabras = match golpe {
            Some(Golpe::Fila(i, Parte::Pulsar))
                if es_palabras(i) && foco_antes == Foco::Entrada(i) =>
            {
                Some(i)
            }
            _ => None,
        };
        self.estado.foco = match golpe {
            Some(Golpe::Buscador) | Some(Golpe::BorrarBusqueda) => Foco::Buscador,
            Some(Golpe::Fila(i, Parte::Escribir)) => Foco::Entrada(i),
            // Pulsar «Añadir» deja el foco en su caja.
            Some(Golpe::Fila(i, Parte::Pulsar))
                if matches!(
                    filas.get(i),
                    Some((Clave::AnadirIgnorado | Clave::ConectorNuevo, _))
                ) =>
            {
                Foco::Entrada(i)
            }
            Some(Golpe::Fila(i, Parte::Pulsar)) if es_palabras(i) && guardar_palabras.is_none() => {
                Foco::Entrada(i)
            }
            _ => Foco::Nada,
        };
        // «Guardar y probar» una clave: con lo escrito en su caja, o la
        // guardada si no se escribio nada.
        if let Some(Golpe::Fila(i, Parte::Pulsar)) = golpe
            && let Some((
                clave @ (Clave::ClaveNube(_)
                | Clave::ClienteConexion(_)
                | Clave::ConectorToken(_)
                | Clave::ConectorCliente(_)),
                _,
            )) = filas.get(i)
        {
            let escrito = if foco_antes == Foco::Entrada(i) {
                std::mem::take(&mut self.estado.entrada)
            } else {
                String::new()
            };
            guardar_secreto(*clave, &escrito, self.despertar.clone());
        }
        if let Some(i) = guardar_palabras
            && let Some((clave, _)) = filas.get(i).cloned()
        {
            let escrito = std::mem::take(&mut self.estado.entrada);
            self.copia
                .cambiar(|a| poner_palabras_escritas(a, clave, &escrito));
        } else if self.estado.foco != foco_antes {
            // Al salir de la caja de unas palabras, lo escrito sin guardar
            // se olvida (como Cancelar); al entrar en una, sale con sus
            // palabras de ahora. Lo mismo con una clave: no se queda en
            // memoria a la vista.
            if let Foco::Entrada(j) = foco_antes
                && (es_palabras(j) || es_clave(&filas, j))
            {
                self.estado.entrada.clear();
            }
            if let Foco::Entrada(i) = self.estado.foco
                && let Some((clave, _)) = filas.get(i)
                && clave.es_de_palabras()
            {
                self.estado.entrada = palabras_para_editar(&self.copia.a, *clave);
            }
        }
        // En la caja de escribir con el foco: la rayita donde cae el clic
        // (dos, la palabra; tres, todo).
        self.cajas.traer(&self.estado);
        if let Some(caja) = self.cajas.con_foco(self.estado.foco) {
            caja.pulsar(
                fisico,
                pindesk_shell::modificadores_pulsados().shift,
                std::time::Instant::now(),
            );
            caja.soltar_raton();
        }
        match golpe {
            Some(Golpe::Seccion(i)) => {
                self.estado.seccion = i;
                self.estado.busqueda.clear();
                self.estado.desplazamiento = 0;
            }
            Some(Golpe::BorrarBusqueda) => {
                self.estado.busqueda.clear();
                self.estado.desplazamiento = 0;
            }
            Some(Golpe::Buscador) => {}
            Some(Golpe::RestablecerSeccion) => {
                let s = SECCIONES[self.estado.seccion];
                let cx = &self.cx;
                self.copia.cambiar(|a| restablecer_seccion(s, a, cx));
            }
            Some(Golpe::Deshacer) => {
                self.copia.deshacer();
            }
            Some(Golpe::Listo) => cerrar = true,
            Some(Golpe::Fila(i, parte)) => {
                if let Some((clave, fila)) = filas.get(i).cloned() {
                    self.tocar_fila(clave, &fila, i, parte);
                }
            }
            None => {}
        }
        self.version += 1;
        cerrar
    }

    /// Lo que hace tocar la parte `parte` de la fila `i`.
    fn tocar_fila(&mut self, clave: Clave, fila: &Fila, i: usize, parte: Parte) {
        let ubicacion = &self.ubicacion;
        let copia = &mut self.copia;
        match parte {
            // Los conectores tampoco (Android `751dab1a`): al momento, en su
            // JSON.
            Parte::Alternar | Parte::Quitar | Parte::Pulsar | Parte::Elegir(_)
                if matches!(
                    clave,
                    Clave::Conector(_) | Clave::ConectorAuth(_) | Clave::ConectorHerramienta(..)
                ) =>
            {
                tocar_conector(clave, parte, self.cx.t, self.hwnd, self.despertar.clone())
            }
            Parte::Pulsar if clave == Clave::ConectorNuevo => {
                let texto = std::mem::take(&mut self.estado.entrada);
                crate::conectores::anadir_desde_ajustes(&texto, self.despertar.clone());
            }
            // Las automatizaciones no son ajustes: se cambian en su JSON al
            // momento.
            Parte::Alternar | Parte::Quitar | Parte::Pulsar
                if matches!(
                    clave,
                    Clave::Automatizacion(_) | Clave::CorrerAutomatizacion(_)
                ) =>
            {
                if tocar_automatizacion(clave, parte, &self.cx, ubicacion, self.hwnd) {
                    self.cx.automatizaciones = leer_automatizaciones(ubicacion);
                }
            }
            // La escala no es de `Ajustes`: se pone ya, y el chat la coge al
            // vuelo. Desde la guardada, no desde la que se leyo al abrir: con
            // Ctrl + «+» en el chat pudo cambiar mientras tanto.
            Parte::Menos | Parte::Mas if clave == Clave::EscalaInterfaz => {
                self.cx.escala = escala_tras(escala_guardada(ubicacion), parte == Parte::Mas);
                crate::ventana_chat::poner_escala_interfaz(ubicacion, self.cx.escala);
            }
            // «Opciones avanzadas» no es un ajuste: despliega o pliega lo
            // poco usado de esta seccion.
            Parte::Alternar if clave == Clave::VerAvanzado => {
                self.estado.avanzado =
                    (!self.estado.avanzado_abierto()).then_some(self.estado.seccion);
                self.version += 1;
            }
            Parte::Alternar => copia.cambiar(|a| aplicar_interruptor(a, clave)),
            Parte::Elegir(c) => copia.cambiar(|a| aplicar_opcion(a, clave, c)),
            Parte::Menos | Parte::Mas => {
                if let Some(n) = numero_tras(&fila.control, parte == Parte::Mas) {
                    copia.cambiar(|a| aplicar_numero(a, clave, n));
                }
            }
            Parte::Capturar => self.estado.capturando = Some(i),
            Parte::Restablecer => copia.cambiar(|a| restablecer(clave, a)),
            Parte::Quitar => copia.cambiar(|a| quitar(a, clave)),
            Parte::Escribir => {}
            Parte::Pulsar if clave == Clave::AnadirIgnorado => {
                let texto = std::mem::take(&mut self.estado.entrada);
                copia.cambiar(|a| {
                    anadir_ignorado(a, &texto);
                });
            }
            // Ya resuelto en `pulsar`, con el foco.
            Parte::Pulsar
                if matches!(
                    clave,
                    Clave::PalabrasDe(_)
                        | Clave::PalabrasUrgencia(_)
                        | Clave::OcrVocabulario
                        | Clave::ClaveNube(_)
                        | Clave::ClienteConexion(_)
                        | Clave::ConectorToken(_)
                        | Clave::ConectorCliente(_)
                ) => {}
            Parte::Pulsar if let Clave::FquPreset(k) = clave => {
                if let Some(p) = Preset::TODOS.get(usize::from(k)) {
                    copia.cambiar(|a| poner_funciones_que_uso(a, &p.eleccion()));
                }
            }
            Parte::Pulsar if matches!(clave, Clave::Conexion(_)) => {
                pulsar_conexion(clave, self.despertar.clone())
            }
            Parte::Pulsar if clave == Clave::AsistenteProbarAgente => {
                crate::asistente::probar_agente::lanzar(
                    ubicacion.raiz().to_path_buf(),
                    self.despertar.clone(),
                )
            }
            Parte::Pulsar if matches!(clave, Clave::Cuenta(_)) => {
                if let Clave::Cuenta(n) = clave {
                    crate::ajustes_cuenta::pulsar(n, self.despertar.clone());
                }
            }
            Parte::Pulsar if clave == Clave::RendRecomendado => copia.cambiar(|a| {
                a.rendimiento.optimizaciones =
                    crate::va_lento::recomendado(&crate::va_lento::recuerdo().lentitudes);
                crate::va_lento::aplicar(
                    &a.rendimiento.optimizaciones,
                    a.rendimiento.avisar_si_va_lento,
                );
            }),
            Parte::Pulsar if clave == Clave::PalabrasFabrica => {
                copia.cambiar(|a| a.pinear = pindesk_store::ajustes::Pinear::default())
            }
            Parte::Pulsar => pulsar(clave, &copia.a, ubicacion),
        }
    }

    /// **Una vuelta del bucle de quien la hospeda**: lo que llega de fuera
    /// (un atajo, otra seccion, una busqueda, el final de una prueba), el
    /// aspecto al momento y las filas de lo que se va a pintar. Devuelve si
    /// hay que repintar.
    pub(crate) fn vuelta(&mut self, medir: &impl Fn(&str, f32, f32) -> (f32, f32)) -> bool {
        pindesk_sistema::informe_de_fallo::poner_seccion(Some(
            &SECCIONES[self.estado.seccion.min(SECCIONES.len() - 1)].titulo(self.cx.t),
        ));
        // Si PixAgent esta abierto (Integraciones), mirado de fondo.
        if SECCIONES.get(self.estado.seccion) == Some(&Seccion::Integraciones) {
            let d = self.despertar.clone();
            crate::pixagent::mirar_de_fondo(move || d());
        }
        let n = novedades();
        if n != self.novedades_claves {
            self.novedades_claves = n;
            self.version += 1;
        }
        // Un atajo ya registrado pulsado mientras se graba: no llega como
        // tecla (se lo come RegisterHotKey), lo entrega el hilo principal.
        if let Some(atajo) = tomar_atajo_entregado()
            && let Some(i) = self.estado.capturando.take()
        {
            if let Some((clave, _)) = self.filas.get(i).cloned() {
                self.copia.cambiar(|a| poner_atajo(a, clave, Some(atajo)));
            }
            self.version += 1;
        }
        // Otra seccion pedida (los puntitos de las IA, «ir a» de la
        // privacidad) o una busqueda.
        if let Some(i) = tomar_seccion_pedida() {
            self.estado.seccion = i;
            self.estado.busqueda.clear();
            self.estado.desplazamiento = 0;
            self.estado.foco = Foco::Nada;
            self.cajas.traer(&self.estado);
            self.version += 1;
        }
        if let Some(q) = tomar_busqueda_pedida() {
            self.estado.busqueda = q;
            self.estado.foco = Foco::Nada;
            self.estado.desplazamiento = 0;
            self.cajas.traer(&self.estado);
            self.version += 1;
        }
        SECCION_ACTUAL.store(self.estado.seccion, Ordering::SeqCst);
        GRABANDO.store(self.estado.capturando.is_some(), Ordering::SeqCst);
        let huella = crate::apariencia::Huella::de(&self.copia.a);
        if huella != self.aspecto_puesto {
            self.aspecto_puesto = huella;
            crate::apariencia::aplicar(&self.copia.a);
            self.version += 1;
        }
        // Lo que haya cambiado por su cuenta (el avance de una descarga, una
        // fila que aparece) se recoge aqui, justo antes de pintar, y entra
        // en la clave: si las filas cambian, se repintan YA, y el siguiente
        // clic se reparte con estas mismas.
        // Si el ajuste de un resultado del buscador es de los plegados, se
        // despliega antes de rehacer las filas, para que este.
        if self.ir_al_ajuste.is_some_and(Clave::es_avanzada) {
            self.estado.avanzado = Some(self.estado.seccion);
        }
        self.rehacer_filas(medir);
        let zona = self.zona();
        // El ajuste de un resultado del buscador: su fila, a la vista (un
        // poco por debajo de arriba) y resaltada.
        if let Some(c) = self.ir_al_ajuste.take()
            && let Some(j) = self.filas.iter().position(|(k, _)| *k == c)
        {
            let solo: Vec<Fila> = self.filas.iter().map(|(_, f)| f.clone()).collect();
            let r = rect_de_fila(&solo, j, 0, zona);
            self.estado.desplazamiento =
                limitar_desplazamiento((r.y - zona.y - 24.0).max(0.0) as i32, &solo, zona);
            RESALTE.set(Some((c, std::time::Instant::now())));
            self.resalte_visto = true;
        }
        // Se apaga el resaltado al rato: se repinta una vez.
        if self.resalte_visto && resaltado_del_buscador().is_none() {
            self.resalte_visto = false;
            self.version += 1;
        }
        let clave = (
            self.estado.clone(),
            self.resaltado,
            self.version,
            self.filas.clone(),
        );
        if self.pintado.as_ref() == Some(&clave) {
            return false;
        }
        self.pintado = Some(clave);
        true
    }

    /// **Donde esta**: la seccion y lo escrito en su buscador (para volver
    /// aqui con «atras», `pindesk_ui::ajustes_en_el_chat::Camino`).
    pub(crate) fn lugar(&self) -> (usize, String) {
        (self.estado.seccion, self.estado.busqueda.clone())
    }

    /// **Vuelve a un sitio** de antes (atras): su seccion, arriba del todo,
    /// con lo que hubiera escrito en su buscador.
    pub(crate) fn ir_a(&mut self, seccion: usize, busqueda: &str) {
        self.estado.seccion = seccion.min(SECCIONES.len() - 1);
        self.estado.busqueda = busqueda.to_string();
        self.estado.desplazamiento = 0;
        self.estado.foco = Foco::Nada;
        self.estado.capturando = None;
        self.cajas.traer(&self.estado);
        self.version += 1;
    }

    /// Si esta grabando un atajo: entonces Alt+← es el atajo que se graba,
    /// no «atras».
    pub(crate) fn grabando(&self) -> bool {
        self.estado.capturando.is_some()
    }

    /// Cuando volver a mirar sin que pase nada (el resaltado que se apaga).
    pub(crate) fn ms_hasta(&self) -> Option<u32> {
        self.resalte_visto.then_some(100)
    }

    /// **La pinta** con el (0, 0) de su «ventana» donde quien llama haya
    /// puesto el origen (fisicos), sin la columna de la izquierda.
    pub(crate) fn pintar(&self, p: &Pintor) {
        let vista = Vista {
            ancho: self.medidas.ancho,
            alto: self.medidas.alto,
            filas: &self.filas,
            cabecera: &self.cabecera,
            estado: &self.estado,
            cajas: &self.cajas,
            resaltado: self.resaltado,
            hay_deshacer: !self.copia.historial.is_empty(),
        };
        dibujar(p, self.medidas.e, &vista, self.cx.t);
    }
}

impl Drop for Sesion<'_> {
    /// **Al salir de la seccion** (o cerrarse el chat): lo cambiado se
    /// guarda conservando los comentarios del fichero, se aplica lo que toca
    /// a Windows y se deja para el hilo principal, que vuelve a registrar
    /// los atajos.
    fn drop(&mut self) {
        GRABANDO.store(false, Ordering::SeqCst);
        SECCION_ACTUAL.store(usize::MAX, Ordering::SeqCst);
        let _ =
            ABIERTA.compare_exchange(self.hwnd.0 as isize, 0, Ordering::SeqCst, Ordering::SeqCst);
        pindesk_sistema::informe_de_fallo::poner_seccion(None);
        let nuevos = self.copia.a.clone();
        if nuevos == self.actual {
            tracing::info!("ajustes cerrados sin cambios");
            return;
        }
        if let Err(e) = pindesk_store::ajustes::guardar_conservando(&self.ubicacion, &nuevos) {
            // Sin guardar, el aspecto que se puso al tocar no seria el del
            // fichero: vuelve el de antes.
            crate::apariencia::aplicar(&self.actual);
            tracing::warn!(?e, "no se pudieron guardar los ajustes");
            return;
        }
        // Los menus (el del mensaje, la captura, los lectores) ven ya las
        // integraciones nuevas, sin esperar a releer el fichero.
        crate::integraciones::poner(nuevos.integraciones);
        // Los avisos de las tareas: el vigia los rehace ya con lo nuevo.
        crate::avisos_de_tareas::poner_ajustes(nuevos.avisos.clone());
        if nuevos.avisos != self.actual.avisos {
            crate::recordatorios::releer(self.ubicacion.raiz());
        }
        aplicar_al_cerrar(&self.actual, &nuevos, &self.ubicacion);
        tracing::info!("ajustes guardados desde el chat");
        poner_vigentes(nuevos.clone());
        if let Ok(mut c) = CAMBIOS.lock() {
            *c = Some(nuevos);
        }
        if let Some(app) = pindesk_shell::mensajero::ventana_de_la_copia() {
            pindesk_shell::despertar(app);
        }
    }
}

/// Lo que lleva el (0, 0) de una sesion a quien la hospeda y lo que ocupa:
/// para el hospedaje, que no sabe de la columna escondida.
pub(crate) const OCULTO: f32 = NAV_ANCHO;

/// El fondo de una seccion (quien hospeda tapa con el lo de los lados de su
/// columna). `claro`: el chat va de dia (la paleta clasica tiene su dia).
pub(crate) fn fondo(claro: bool) -> Color {
    CLARO.set(claro);
    pal().fondo
}

fn rotulo_restablecer(estado: &Estado, t: &Catalogo) -> String {
    let mut args = FluentArgs::new();
    args.set("seccion", SECCIONES[estado.seccion].titulo(t));
    t.t_args("ajustes2-restablecer", &args)
}

/// El titulo y la explicacion de la cabecera: los de la seccion o, buscando,
/// lo buscado y cuantos ajustes salen.
fn titulos(estado: &Estado, filas: &[(Clave, Fila)], t: &Catalogo) -> (String, String) {
    if estado.buscando() {
        let mut args = FluentArgs::new();
        args.set("busqueda", estado.busqueda.trim().to_string());
        let n = filas.iter().filter(|(_, f)| !f.es_grupo()).count();
        let mut a2 = FluentArgs::new();
        a2.set("n", n);
        (
            t.t_args("ajustes2-resultados", &args),
            t.t_args("ajustes2-resultados-sub", &a2),
        )
    } else {
        let s = SECCIONES[estado.seccion];
        (s.titulo(t), s.subtitulo(t))
    }
}

/// Lo que ocupa delante del titulo el logo de PinDesk en Cuenta (como la
/// pantalla de la cuenta de Android, v0.178.0: el logo de 28 y «Cuenta»).
const LOGO_DE_CUENTA: f32 = 28.0;

fn con_logo(estado: &Estado) -> bool {
    !estado.buscando() && SECCIONES[estado.seccion] == Seccion::Cuenta
}

/// Tamano de las letras del titulo y de la explicacion de la cabecera.
const TAM_TITULO: f32 = 24.0;
const TAM_SUBTITULO: f32 = 13.0;

/// **La cabecera repartida** a lo ancho de `m` con lo que miden de verdad
/// sus textos (`medir`, el del pintor, en fisicos). El titulo va en negrita:
/// su ancho de un renglon se mide con su letra y, para partirlo, con la
/// normal a un 10 % menos de ancho (la negrita ocupa algo mas): asi el
/// alto reservado nunca se queda corto.
fn cabecera_de(
    estado: &Estado,
    filas: &[(Clave, Fila)],
    m: Medidas,
    t: &Catalogo,
    medir: &impl Fn(&str, f32, f32) -> (f32, f32),
) -> Cabecera {
    let e = m.e.max(0.01);
    let (titulo, sub) = titulos(estado, filas, t);
    let natural = pindesk_render::letras::medir(&titulo, TAM_TITULO * e, &negrita())
        .map(|(w, h)| (w / e, h / e))
        .unwrap_or_else(|| {
            let (w, h) = medir(&titulo, TAM_TITULO * e, SIN_PARTIR);
            (w * 1.1 / e, h / e)
        });
    let medir_titulo = |ancho: f32| {
        if ancho >= natural.0 {
            natural
        } else {
            let (w, h) = medir(&titulo, TAM_TITULO * e, ancho * 0.9 * e);
            (w / e, (h / e).max(natural.1))
        }
    };
    let medir_sub = |ancho: f32| {
        let a = if ancho.is_finite() {
            ancho * e
        } else {
            SIN_PARTIR
        };
        let (w, h) = medir(&sub, TAM_SUBTITULO * e, a);
        (w / e, h / e)
    };
    let rotulo = (!estado.buscando())
        .then(|| medir(&rotulo_restablecer(estado, t), 13.0 * e, SIN_PARTIR).0 / e + 2.0);
    let delante = if con_logo(estado) {
        LOGO_DE_CUENTA + 10.0
    } else {
        0.0
    };
    pindesk_ui::ajustes::cabecera_dentro(m.ancho, delante, medir_titulo, medir_sub, rotulo)
}

/// **Las cajas de escribir de Ajustes** con el componente comun de la app
/// (`caja_texto::CajaLinea`): la rayita donde se escribe, Ctrl+Retroceso,
/// Mayus+flechas, Ctrl+A/C/X/V/Z, el raton... `Estado` vive en `pindesk-ui`
/// (sin pintor ni portapapeles) y guarda lo escrito como `String` para su
/// logica; estas cajas son las que se editan y se pintan, y cada cambio se
/// copia alli. La rayita va quieta: esta ventana solo repinta al cambiar
/// algo.
struct Cajas {
    busqueda: CajaLinea,
    entrada: CajaLinea,
}

impl Default for Cajas {
    fn default() -> Self {
        let caja = || CajaLinea::nueva().sin_parpadeo().con_maximo(MAXIMO_CAJA);
        Cajas {
            busqueda: caja(),
            entrada: caja(),
        }
    }
}

impl Cajas {
    /// Lo que la logica de `pindesk-ui` cambio por su cuenta (vaciar el
    /// buscador, abrir las palabras de una herramienta) pasa a las cajas.
    fn traer(&mut self, e: &Estado) {
        for (caja, texto) in [
            (&mut self.busqueda, &e.busqueda),
            (&mut self.entrada, &e.entrada),
        ] {
            if caja.texto() != texto.as_str() {
                *caja = CajaLinea::nueva().sin_parpadeo().con_maximo(MAXIMO_CAJA);
                caja.poner_texto(texto);
            }
        }
    }

    /// La caja que tiene el foco, si es una de escribir.
    fn con_foco(&mut self, foco: Foco) -> Option<&mut CajaLinea> {
        match foco {
            Foco::Buscador => Some(&mut self.busqueda),
            Foco::Entrada(_) => Some(&mut self.entrada),
            Foco::Nada => None,
        }
    }

    /// Lo escrito en las cajas, de vuelta a `Estado`.
    fn llevar(&self, e: &mut Estado) {
        e.busqueda = self.busqueda.texto().to_owned();
        e.entrada = self.entrada.texto().to_owned();
    }
}

/// Lo mas largo de una caja de Ajustes (lo de `pindesk_ui::ajustes::escribir`).
/// 256 y no 120: una clave de API de Claude ya pasa de 100 letras.
const MAXIMO_CAJA: usize = 256;

// --- El pintado -----------------------------------------------------------------

/// Lo que hace falta para pintar un fotograma.
struct Vista<'a> {
    ancho: f32,
    alto: f32,
    filas: &'a [(Clave, Fila)],
    cabecera: &'a Cabecera,
    estado: &'a Estado,
    cajas: &'a Cajas,
    resaltado: Option<Golpe>,
    hay_deshacer: bool,
}

fn rf(r: Recta, e: f32) -> RectF {
    RectF {
        x: r.x * e,
        y: r.y * e,
        ancho: r.ancho * e,
        alto: r.alto * e,
    }
}

fn negrita() -> Letra<'static> {
    Letra {
        negrita: true,
        ..Letra::de("Segoe UI")
    }
}

fn semi() -> Letra<'static> {
    Letra::de("Segoe UI Semibold")
}

/// Un texto centrado en una caja (fisica).
fn centrar(p: &Pintor, texto: &str, r: RectF, tam: f32, color: Color, negrita: bool) {
    let (w, h) = if negrita {
        p.medir_con_letra(texto, tam, SIN_PARTIR, &semi())
    } else {
        p.medir_texto(texto, tam)
    };
    let (x, y) = (r.x + (r.ancho - w) / 2.0, r.y + (r.alto - h) / 2.0);
    if negrita {
        p.texto_con_letra(texto, x, y, tam, SIN_PARTIR, &semi(), color);
    } else {
        p.texto(texto, x, y, tam, color);
    }
}

/// Un borde de 1 px alrededor de una caja redondeada: la caja de debajo un
/// poco mas grande en el color del borde.
/// **El naranja de Claude** y **el azul de DeepSeek**, para sus tarjetas
/// (Android 597ac3c5; uso nominativo: decir cual se elige).
const NARANJA_CLAUDE: Color = rgb(0xD9, 0x77, 0x57);
const AZUL_DEEPSEEK: Color = rgb(0x4D, 0x6B, 0xFE);

/// **La marca de Claude, dibujada aqui** (como en Android): un destello de
/// doce rayos que se afinan hacia fuera, de largos un poco distintos. Un
/// dibujo propio que se reconoce, no el archivo de nadie.
const LOGO_CLAUDE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 11.2 L13 7.8 L12.42 1 L11.58 1 L11 7.8ZM12.45 11.34 L15.18 9.08 L17.49 4.61 L16.8 4.14 L13.52 7.96ZM12.67 11.56 L16.07 10.55 L21.03 6.63 L20.58 5.93 L14.98 8.87ZM12.8 12.03 L16.16 13.15 L20.78 12.73 L20.81 11.89 L16.23 11.15ZM12.72 12.35 L15.34 14.74 L21.7 17.2 L22.07 16.44 L16.21 12.94ZM12.36 12.71 L13.02 16.2 L15.94 20.66 L16.69 20.27 L14.8 15.29ZM12 12.8 L11 16.2 L11.58 22.2 L12.42 22.2 L13 16.2ZM11.62 12.71 L9.15 15.24 L7.4 19.75 L8.15 20.14 L10.91 16.18ZM11.28 12.35 L7.79 12.94 L1.93 16.44 L2.3 17.2 L8.66 14.74ZM11.2 12.04 L7.75 11.22 L2.69 12.07 L2.73 12.91 L7.86 13.22ZM11.32 11.58 L8.97 8.93 L3.23 6.03 L2.79 6.74 L7.91 10.62ZM11.59 11.31 L10.69 7.88 L7.78 4.15 L7.06 4.59 L8.98 8.91ZM14.2 12a2.2 2.2 0 1 1-4.4 0a2.2 2.2 0 1 1 4.4 0Z",
    )],
};

/// **La marca de DeepSeek, dibujada aqui**: una ballena de lado, la cabeza a
/// la izquierda y la cola arriba a la derecha, con el ojo hueco.
const LOGO_DEEPSEEK: Icono = Icono {
    vista: VISTA,
    trazos: &[TrazoIcono {
        par_impar: true,
        ..relleno(
            "M1.6 12.6C1.6 8.6 5.6 6.6 9.8 7.5C12.9 8.2 14.9 10.1 16.9 9.6C18.4 9.2 19.3 7.6 19.3 5.6L18.1 2.6C20 3.4 20.9 4.6 21.1 6.2C21.7 5 22.7 4.6 23.4 4.8C22.2 7.2 21 9 19.6 10.6C17.5 15.5 13 18.5 8.5 18.2C4.4 18 1.6 15.8 1.6 12.6ZM6.7 11.6a0.95 0.95 0 1 1-1.9 0a0.95 0.95 0 1 1 1.9 0Z",
        )
    }],
};

/// El logo y el color de la tarjeta `k` de una fila de tarjetas (las de
/// quien contesta: `asistente::nube::OPCIONES`).
fn marca_de_tarjeta(clave: Clave, k: usize) -> (Option<&'static Icono>, Color) {
    use pindesk_ia::nube::Proveedor;
    match (clave, crate::asistente::nube::OPCIONES.get(k)) {
        (Clave::AsistenteMotor, Some(Proveedor::Claude)) => (Some(&LOGO_CLAUDE), NARANJA_CLAUDE),
        (Clave::AsistenteMotor, Some(Proveedor::DeepSeek)) => (Some(&LOGO_DEEPSEEK), AZUL_DEEPSEEK),
        _ => (None, pal().azul),
    }
}

/// **Lo que lleva arriba cada tarjeta grande**: el dibujo de «Tomar»
/// (grande, con el nombre debajo) o el logo de quien contesta.
fn imagen_de_tarjeta(clave: Clave) -> ImagenDeTarjeta {
    if clave == Clave::PdfIconoTomar {
        ImagenDeTarjeta::Dibujo
    } else {
        ImagenDeTarjeta::Logo
    }
}

/// **Como se mide un texto de una tarjeta** a partir de lo que mide el
/// pintor (`medir`, fisicos) a la escala `e`, en logicos. El nombre al
/// lado de un logo va en negrita: se cuenta un 10 % mas ancho, para que
/// la cuenta de la fila (con la letra normal) y la del pintado digan lo
/// mismo y la negrita quepa siempre en lo contado.
fn medir_de_tarjeta(
    medir: &impl Fn(&str, f32, f32) -> (f32, f32),
    e: f32,
    imagen: ImagenDeTarjeta,
) -> impl Fn(&str, f32, f32) -> (f32, f32) + '_ {
    move |texto: &str, tam: f32, ancho: f32| {
        if texto.is_empty() {
            return (0.0, 0.0);
        }
        let negrita = imagen == ImagenDeTarjeta::Logo && tam == TARJETA_TAM_TITULO;
        let factor = if negrita { 1.1 } else { 1.0 };
        let a = if ancho.is_finite() {
            ancho * e / factor
        } else {
            SIN_PARTIR
        };
        let (w, h) = medir(texto, tam * e, a);
        (w * factor / e, h / e)
    }
}

/// **Una tarjeta grande** (`Control::Tarjetas`): el logo o el dibujo, el
/// nombre y de que va, repartidos con [`piezas_de_tarjeta`] (la misma
/// cuenta que da su alto a la fila), y la elegida con el borde de su
/// color, el fondo tenido y su marca arriba a la derecha. Se ve igual de
/// clara con el tema claro, el oscuro y Aurora: el tinte va sobre el fondo
/// del tema y el texto queda en su color. `c` en logicos.
#[allow(clippy::too_many_arguments)] // lo que se ve depende de todo esto
fn dibujar_tarjeta(
    p: &Pintor,
    e: f32,
    clave: Clave,
    k: usize,
    tarjeta: &pindesk_ui::ajustes::Tarjeta,
    elegida: bool,
    sobre: bool,
    c: Recta,
) {
    let caja = rf(c, e);
    let (logo, marca) = marca_de_tarjeta(clave, k);
    let radio = 16.0 * e;
    let fondo = if elegida {
        con_alfa(marca, 0.16)
    } else if sobre {
        velo(0.07)
    } else {
        pal().hundido
    };
    if elegida {
        caja_con_borde(p, caja, radio, pal().tarjeta, marca, 2.5 * e);
        p.rellenar_redondeado(caja, radio, fondo);
    } else {
        caja_con_borde(p, caja, radio, fondo, pal().borde, e);
    }
    let imagen = imagen_de_tarjeta(clave);
    let del_pintor = |texto: &str, tam: f32, ancho: f32| p.medir_texto_ajustado(texto, tam, ancho);
    let medir = medir_de_tarjeta(&del_pintor, e, imagen);
    let tam_titulo = match imagen {
        ImagenDeTarjeta::Logo => TARJETA_TAM_TITULO,
        ImagenDeTarjeta::Dibujo => TARJETA_TAM_NOMBRE,
    };
    let piezas = piezas_de_tarjeta(
        c,
        imagen,
        |w| medir(&tarjeta.titulo, tam_titulo, w),
        |w| medir(&tarjeta.detalle, TARJETA_TAM_DETALLE, w),
    );
    let img = rf(piezas.imagen, e);
    let tit = rf(piezas.titulo, e);
    match imagen {
        ImagenDeTarjeta::Dibujo => {
            if let Some(i) = pindesk_store::ajustes::IconoDeTomar::TODOS.get(k) {
                // El dibujo de «Tomar», con sus colores (sin el tinte de un
                // logo), y debajo su nombre, que es largo, partido a lo
                // ancho de la tarjeta y centrado.
                crate::icono_de_tomar::pintar(p, *i, img);
            }
            let tam = tam_titulo * e;
            let (w, _) = p.medir_texto_ajustado(&tarjeta.titulo, tam, tit.ancho);
            p.texto_ajustado(
                &tarjeta.titulo,
                tit.x + (tit.ancho - w).max(0.0) / 2.0,
                tit.y,
                tam,
                tit.ancho,
                pal().tinta,
            );
        }
        ImagenDeTarjeta::Logo => {
            if let Some(icono) = logo {
                p.icono(icono, img, marca);
            }
            p.texto_con_letra(
                &tarjeta.titulo,
                tit.x,
                tit.y,
                tam_titulo * e,
                tit.ancho,
                &negrita(),
                pal().tinta,
            );
        }
    }
    if !tarjeta.detalle.is_empty() {
        let d = rf(piezas.detalle, e);
        p.texto_ajustado(
            &tarjeta.detalle,
            d.x,
            d.y,
            TARJETA_TAM_DETALLE * e,
            d.ancho,
            pal().tenue,
        );
    }
    if elegida {
        let d = TARJETA_MARCA * e;
        let m = TARJETA_MARCA_MARGEN * e;
        let c = (caja.x + caja.ancho - m - d / 2.0, caja.y + m + d / 2.0);
        p.circulo(c, d / 2.0, marca);
        p.icono(
            &mi::CHECK_CIRCLE,
            RectF {
                x: c.0 - d / 2.0,
                y: c.1 - d / 2.0,
                ancho: d,
                alto: d,
            },
            blanco(1.0),
        );
    }
}

fn caja_con_borde(p: &Pintor, r: RectF, radio: f32, fondo: Color, borde: Color, e: f32) {
    p.rellenar_redondeado(
        RectF {
            x: r.x - e,
            y: r.y - e,
            ancho: r.ancho + 2.0 * e,
            alto: r.alto + 2.0 * e,
        },
        radio + e,
        borde,
    );
    p.rellenar_redondeado(r, radio, fondo);
}

/// El icono centrado en una caja, a `lado` logicos.
fn icono_en(p: &Pintor, icono: &Icono, r: RectF, lado: f32, e: f32, color: Color) {
    let l = lado * e;
    p.icono(
        icono,
        RectF {
            x: r.x + (r.ancho - l) / 2.0,
            y: r.y + (r.alto - l) / 2.0,
            ancho: l,
            alto: l,
        },
        color,
    );
}

/// **Pinta una seccion** con el (0, 0) de su «ventana» en el origen de
/// ahora: el fondo de lo que se ve (desde `NAV_ANCHO`; la columna de las
/// secciones ya no se pinta), las opciones, la cabecera con «←», el
/// titulo, «Deshacer» y «Restablecer».
fn dibujar(p: &Pintor, e: f32, v: &Vista, t: &Catalogo) {
    p.rellenar(
        RectF {
            x: NAV_ANCHO * e,
            y: 0.0,
            ancho: (v.ancho - NAV_ANCHO) * e,
            alto: v.alto * e,
        },
        pal().fondo,
    );
    dibujar_contenido(p, e, v, t);
    dibujar_cabecera(p, e, v, t);
    dibujar_atras_y_deshacer(p, e, v, t);
}

/// «←» delante del titulo y «Deshacer» junto a «Restablecer», redondos.
fn dibujar_atras_y_deshacer(p: &Pintor, e: f32, v: &Vista, t: &Catalogo) {
    let redondo = |r: Recta, icono: &Icono, golpe: Golpe, lado: f32| {
        let r = rf(r, e);
        let centro = (r.x + r.ancho / 2.0, r.y + r.alto / 2.0);
        if v.resaltado == Some(golpe) {
            p.circulo(centro, r.alto / 2.0, pal().boton_sobre);
        }
        icono_en(p, icono, r, lado, e, pal().tinta);
    };
    redondo(
        pindesk_ui::ajustes::atras_dentro(),
        &mi::ARROW_BACK,
        Golpe::Listo,
        24.0,
    );
    if v.hay_deshacer {
        redondo(v.cabecera.deshacer, &DESHACER, Golpe::Deshacer, 20.0);
    }
    // Solo el icono (cabecera estrecha): su nombre en un globo al pasar.
    if let Some(r) = v.cabecera.restablecer
        && !v.cabecera.restablecer_con_rotulo
        && v.resaltado == Some(Golpe::RestablecerSeccion)
    {
        crate::lector::globo_debajo(
            p,
            rf(r, e),
            &rotulo_restablecer(v.estado, t),
            v.ancho * e,
            e,
        );
    }
}

fn dibujar_cabecera(p: &Pintor, e: f32, v: &Vista, t: &Catalogo) {
    let cab = v.cabecera;
    // Fondo opaco: tapa lo que la lista haya desplazado por debajo.
    p.rellenar(
        RectF {
            x: (NAV_ANCHO + 1.0) * e,
            y: 0.0,
            ancho: (v.ancho - NAV_ANCHO - 14.0) * e,
            alto: cab.alto * e,
        },
        pal().fondo,
    );
    let (titulo, sub) = titulos(v.estado, v.filas, t);
    // En Cuenta, el logo de PinDesk delante del titulo, a la altura de su
    // primer renglon.
    if con_logo(v.estado) {
        let lado = LOGO_DE_CUENTA * e;
        let (_, h) = p.medir_con_letra("A", TAM_TITULO * e, SIN_PARTIR, &negrita());
        p.logo_pindesk(RectF {
            x: (cab.titulo.x - LOGO_DE_CUENTA - 10.0) * e,
            y: cab.titulo.y * e + (h - lado) / 2.0,
            ancho: lado,
            alto: lado,
        });
    }
    // El titulo entero, partido a su ancho si hace falta (su alto ya esta
    // reservado en la cabecera).
    p.texto_con_letra(
        &titulo,
        cab.titulo.x * e,
        cab.titulo.y * e,
        TAM_TITULO * e,
        cab.titulo.ancho * e,
        &negrita(),
        pal().tinta,
    );
    p.texto_ajustado(
        &sub,
        cab.subtitulo.x * e,
        cab.subtitulo.y * e,
        TAM_SUBTITULO * e,
        cab.subtitulo.ancho * e,
        pal().tenue,
    );

    if let Some(r) = cab.restablecer {
        let rotulo = rotulo_restablecer(v.estado, t);
        let r = rf(r, e);
        // Apagado si no hay nada que restablecer en la seccion.
        let algo = v.filas.iter().any(|(_, f)| f.cambiado);
        let sobre = algo && v.resaltado == Some(Golpe::RestablecerSeccion);
        let color = if algo { pal().tinta } else { pal().tenue };
        if cab.restablecer_con_rotulo {
            p.rellenar_redondeado(
                r,
                10.0 * e,
                if sobre {
                    pal().boton_sobre
                } else {
                    pal().boton
                },
            );
            let (w, h) = p.medir_texto(&rotulo, 13.0 * e);
            let total = 18.0 * e + 8.0 * e + w;
            let x0 = r.x + (r.ancho - total) / 2.0;
            p.icono(
                &RESTABLECER,
                RectF {
                    x: x0,
                    y: r.y + (r.alto - 18.0 * e) / 2.0,
                    ancho: 18.0 * e,
                    alto: 18.0 * e,
                },
                color,
            );
            p.texto(
                &rotulo,
                x0 + 26.0 * e,
                r.y + (r.alto - h) / 2.0,
                13.0 * e,
                color,
            );
        } else {
            // Solo el icono, redondo como «Deshacer» (el nombre, en su globo).
            p.circulo(
                (r.x + r.ancho / 2.0, r.y + r.alto / 2.0),
                r.alto / 2.0,
                if sobre {
                    pal().boton_sobre
                } else {
                    pal().boton
                },
            );
            icono_en(p, &RESTABLECER, r, 20.0, e, color);
        }
    }
}

fn dibujar_contenido(p: &Pintor, e: f32, v: &Vista, t: &Catalogo) {
    let zona = contenido_dentro(v.ancho, v.alto, v.cabecera);
    let solo: Vec<Fila> = v.filas.iter().map(|(_, f)| f.clone()).collect();
    let des = v.estado.desplazamiento;

    if v.estado.buscando() && solo.is_empty() {
        let mut args = FluentArgs::new();
        args.set("busqueda", v.estado.busqueda.trim().to_string());
        p.texto_ajustado(
            &t.t_args("ajustes2-sin-resultados", &args),
            zona.x * e,
            (zona.y + 24.0) * e,
            14.0 * e,
            zona.ancho * e,
            pal().tenue,
        );
        return;
    }

    // Recorte un poco mas ancho que la zona: el borde de las cajas con foco
    // sobresale 1 px.
    let recorte = RectF {
        x: (zona.x - 4.0) * e,
        y: zona.y * e,
        ancho: (zona.ancho + 8.0) * e,
        alto: zona.alto * e,
    };
    p.con_recorte(recorte, |p| {
        // Primero las tarjetas: cada tanda seguida de opciones va junta.
        let mut i = 0;
        while i < solo.len() {
            if solo[i].es_grupo() {
                i += 1;
                continue;
            }
            let primera = rect_de_fila(&solo, i, des, zona);
            let mut j = i;
            while j + 1 < solo.len() && !solo[j + 1].es_grupo() {
                j += 1;
            }
            let ultima = rect_de_fila(&solo, j, des, zona);
            p.rellenar_redondeado(
                RectF {
                    x: primera.x * e,
                    y: primera.y * e,
                    ancho: primera.ancho * e,
                    alto: (ultima.y + ultima.alto - primera.y) * e,
                },
                14.0 * e,
                pal().tarjeta,
            );
            // Separadores entre opciones de la misma tarjeta.
            for k in i..j {
                let r = rect_de_fila(&solo, k, des, zona);
                p.rellenar(
                    RectF {
                        x: (r.x + 16.0) * e,
                        y: (r.y + r.alto - 1.0) * e,
                        ancho: (r.ancho - 32.0) * e,
                        alto: e,
                    },
                    pal().separador,
                );
            }
            i = j + 1;
        }

        for (i, (clave, fila)) in v.filas.iter().enumerate() {
            let r = rect_de_fila(&solo, i, des, zona);
            if r.y + r.alto < zona.y || r.y > zona.y + zona.alto {
                continue;
            }
            if fila.es_grupo() {
                let texto = fila.etiqueta.to_uppercase();
                let (_, h) = p.medir_con_letra(&texto, 12.0 * e, SIN_PARTIR, &semi());
                p.texto_con_letra(
                    &texto,
                    (r.x + 4.0) * e,
                    (r.y + r.alto - 8.0) * e - h,
                    12.0 * e,
                    SIN_PARTIR,
                    &semi(),
                    pal().tenue,
                );
                continue;
            }
            // El ajuste al que llevo el buscador, resaltado un rato.
            let resaltada = resaltado_del_buscador() == Some(*clave);
            if resaltada {
                p.rellenar_redondeado(
                    rf(r, e),
                    12.0 * e,
                    Color {
                        a: 0.22,
                        ..pal().azul
                    },
                );
            }
            dibujar_fila(p, e, v, t, i, *clave, fila, r);
            if resaltada {
                p.trazar(rf(r, e), 2.0 * e, pal().azul);
            }
        }
    });
}

/// **Una pantalla en miniatura** pintada con `m` (Android `MaquetaDelTema`):
/// la barra de arriba con su titulo y el punto del acento, una ficha elegida
/// y otra con borde, una tarjeta con dos lineas, el boton principal con
/// `etiqueta` al lado y la barra de abajo con lo elegido marcado. `r` en
/// fisicos; las medidas de dentro, en logicos por `e`.
fn dibujar_maqueta(p: &Pintor, e: f32, m: &pindesk_ui::aurora::Maqueta, r: RectF, etiqueta: &str) {
    let c = aurora;
    let caja = |x: f32, y: f32, ancho: f32, alto: f32| RectF {
        x: r.x + x * e,
        y: r.y + y * e,
        ancho: ancho * e,
        alto: alto * e,
    };
    let raya = |x: f32, y: f32, ancho: f32, alto: f32, color: u32| {
        p.rellenar_redondeado(caja(x, y, ancho, alto), alto * e / 2.0, c(color));
    };
    let (ancho, alto) = (r.ancho / e, r.alto / e);
    caja_con_borde(p, r, 10.0 * e, c(m.fondo), c(m.borde), e);
    p.con_recorte(r, |p| {
        // Barra de arriba.
        p.rellenar_redondeado(caja(0.0, 0.0, ancho, 18.0), 10.0 * e, c(m.barra));
        p.rellenar(caja(0.0, 9.0, ancho, 9.0), c(m.barra));
        // Barra de abajo.
        p.rellenar_redondeado(caja(0.0, alto - 16.0, ancho, 16.0), 10.0 * e, c(m.barra));
        p.rellenar(caja(0.0, alto - 16.0, ancho, 8.0), c(m.barra));
    });
    raya(8.0, 7.0, 34.0, 5.0, m.tinta);
    p.circulo(
        (r.x + (ancho - 10.0) * e, r.y + 9.5 * e),
        4.0 * e,
        c(m.acento),
    );
    // Las fichas: la elegida y otra con borde.
    raya(8.0, 23.0, 30.0, 11.0, m.elegido);
    raya(15.0, 27.0, 16.0, 3.0, m.sobre_elegido);
    raya(42.0, 23.0, 26.0, 11.0, m.tenue);
    raya(43.0, 24.0, 24.0, 9.0, m.fondo);
    raya(49.0, 27.0, 12.0, 3.0, m.tenue);
    // La tarjeta.
    p.rellenar_redondeado(caja(8.0, 39.0, ancho - 16.0, 20.0), 6.0 * e, c(m.tarjeta));
    raya(14.0, 44.0, 38.0, 4.0, m.tinta);
    raya(14.0, 51.0, 26.0, 3.0, m.tenue);
    // El boton principal y, al lado, de dia o de noche.
    raya(8.0, 63.0, 38.0, 13.0, m.acento);
    raya(18.0, 68.0, 18.0, 3.0, m.sobre_acento);
    p.texto(
        etiqueta,
        r.x + 52.0 * e,
        r.y + 62.0 * e,
        10.0 * e,
        c(m.tenue),
    );
    // Lo elegido de la barra de abajo y las otras dos.
    let y = alto - 12.5;
    let paso = ancho / 4.0;
    raya(paso - 10.0, y, 20.0, 9.0, m.elegido);
    p.circulo(
        (r.x + paso * e, r.y + (y + 4.5) * e),
        3.0 * e,
        c(m.sobre_elegido),
    );
    for k in [2.0, 3.0] {
        p.circulo(
            (r.x + paso * k * e, r.y + (y + 4.5) * e),
            3.0 * e,
            c(m.tenue),
        );
    }
}

/// **Una muestra del color del tema**: el circulo de su color (con el
/// anillo de dentro si lo lleva) y, la elegida, con su aro y su marca.
fn dibujar_muestra(
    p: &Pintor,
    e: f32,
    m: &pindesk_ui::ajustes::Muestra,
    elegida: bool,
    encima: bool,
    caja: RectF,
) {
    let centro = (caja.x + caja.ancho / 2.0, caja.y + caja.alto / 2.0);
    let radio = caja.ancho / 2.0;
    if elegida || encima {
        p.anillo(
            centro,
            radio - 1.0 * e,
            2.0 * e,
            if elegida { pal().azul } else { pal().borde },
        );
    }
    let dentro = radio - 5.0 * e;
    p.circulo(centro, dentro, aurora(m.relleno));
    // El negro sobre el papel de noche no se veria: su filete, siempre.
    p.anillo(centro, dentro, 1.0 * e, pal().borde);
    if let Some(a) = m.anillo {
        p.anillo(centro, dentro * 0.55, 3.0 * e, aurora(a));
    }
    if elegida {
        // La marca, blanca con su sombra para leerse sobre cualquier color.
        let d = dentro * 0.45;
        let v = [
            (centro.0 - d, centro.1),
            (centro.0 - d * 0.3, centro.1 + d * 0.7),
            (centro.0 + d, centro.1 - d * 0.6),
        ];
        p.polilinea(
            &v,
            3.5 * e,
            Color {
                a: 0.45,
                ..aurora(0x000000)
            },
        );
        p.polilinea(&v, 2.0 * e, blanco(1.0));
    }
}

#[allow(clippy::too_many_arguments)]
fn dibujar_fila(
    p: &Pintor,
    e: f32,
    v: &Vista,
    t: &Catalogo,
    i: usize,
    clave: Clave,
    fila: &Fila,
    r: Recta,
) {
    let sobre = |parte: Parte| v.resaltado == Some(Golpe::Fila(i, parte));
    // La etiqueta y la explicacion, centradas en vertical juntas. La fila
    // ya mide lo que ellas (`medir_filas`, con esta misma cuenta).
    // A la izquierda del control o, si el control va debajo, a todo lo
    // ancho y arriba (`zona_de_textos`, la misma cuenta que reparte los
    // clics).
    let zona_textos = zona_de_textos(fila, r);
    let ancho_textos = zona_textos.ancho * e;
    let x = zona_textos.x * e;
    let tam = 14.0 * e;
    let tam_ayuda = 12.0 * e;
    let TextosDeFila {
        ancho_etiqueta: lw,
        alto_etiqueta: lh,
        alto_ayuda: ah,
        total,
    } = textos_de_fila(
        &|texto: &str, tam: f32, ancho: f32| p.medir_texto_ajustado(texto, tam, ancho),
        fila,
        r,
        e,
    );
    let y0 = zona_textos.y * e + (zona_textos.alto * e - total) / 2.0;
    // Las tarjetas grandes no llevan etiqueta al lado: las dice su grupo
    // (el buscador si las lee).
    let tarjetas = matches!(
        fila.control,
        Control::Tarjetas { .. } | Control::Muestras { .. }
    );
    if !tarjetas {
        p.texto_ajustado(&fila.etiqueta, x, y0, tam, ancho_textos, pal().tinta);
    }
    if fila.cambiado && !tarjetas {
        p.circulo((x + lw + 8.0 * e, y0 + lh / 2.0), 3.5 * e, pal().azul);
    }
    if ah > 0.0 && !tarjetas {
        p.texto_ajustado(
            &fila.ayuda,
            x,
            y0 + lh + 2.0 * e,
            tam_ayuda,
            ancho_textos,
            pal().tenue,
        );
    }

    // Las miniaturas del tema elegido, de dia y de noche (Android
    // `MaquetaDelTema`): como el tema ya esta puesto al elegirlo, son las del
    // juego de ahora.
    if let Some(sitios) = pindesk_ui::ajustes::sitios_de_la_maqueta(fila, r) {
        for (noche, sitio, nombre) in [
            (false, sitios[0], "color-tema-dia"),
            (true, sitios[1], "color-tema-noche"),
        ] {
            let m = pindesk_ui::aurora::con_noche(noche)
                .map(pindesk_ui::aurora::maqueta)
                .unwrap_or(pindesk_ui::aurora::maqueta_clasica(noche));
            dibujar_maqueta(p, e, &m, rf(sitio, e), &t.t(nombre));
        }
    }
    let partes = partes_de_fila(fila, r);
    // El fondo de una eleccion entera, debajo de sus botones.
    let elecciones: Vec<Recta> = partes
        .iter()
        .filter(|(pa, _)| matches!(pa, Parte::Elegir(_)))
        .map(|(_, c)| *c)
        .collect();
    // Lo que abarcan todos (puesta debajo, una eleccion puede ir en varios
    // renglones).
    if !elecciones.is_empty() && !tarjetas {
        let x0 = elecciones.iter().map(|c| c.x).fold(f32::MAX, f32::min);
        let y0 = elecciones.iter().map(|c| c.y).fold(f32::MAX, f32::min);
        let x1 = elecciones
            .iter()
            .map(|c| c.x + c.ancho)
            .fold(f32::MIN, f32::max);
        let y1 = elecciones
            .iter()
            .map(|c| c.y + c.alto)
            .fold(f32::MIN, f32::max);
        p.rellenar_redondeado(
            rf(
                Recta {
                    x: x0 - 3.0,
                    y: y0 - 3.0,
                    ancho: x1 - x0 + 6.0,
                    alto: y1 - y0 + 6.0,
                },
                e,
            ),
            9.0 * e,
            pal().hundido,
        );
    }
    // El fondo del numero, de «−» a «+».
    if let (Some((_, menos)), Some((_, mas))) = (
        partes.iter().find(|(pa, _)| *pa == Parte::Menos),
        partes.iter().find(|(pa, _)| *pa == Parte::Mas),
    ) {
        let fondo = rf(
            Recta {
                ancho: mas.x + mas.ancho - menos.x,
                ..*menos
            },
            e,
        );
        caja_con_borde(p, fondo, 9.0 * e, pal().hundido, pal().borde, e);
        if let Control::Numero { texto, .. } = &fila.control {
            centrar(
                p,
                texto,
                RectF {
                    x: (menos.x + menos.ancho) * e,
                    ancho: (mas.x - menos.x - menos.ancho) * e,
                    ..fondo
                },
                14.0 * e,
                pal().tinta,
                true,
            );
        }
    }

    for (parte, c) in &partes {
        let caja = rf(*c, e);
        match parte {
            Parte::Alternar => {
                let encendido = matches!(fila.control, Control::Interruptor(true));
                p.rellenar_redondeado(
                    caja,
                    caja.alto / 2.0,
                    if encendido {
                        pal().verde
                    } else if sobre(Parte::Alternar) {
                        velo(0.24)
                    } else {
                        velo(0.16)
                    },
                );
                let bola = 20.0 * e;
                let bx = if encendido {
                    caja.x + caja.ancho - bola - 3.0 * e
                } else {
                    caja.x + 3.0 * e
                };
                p.circulo(
                    (bx + bola / 2.0, caja.y + caja.alto / 2.0),
                    bola / 2.0,
                    blanco(1.0),
                );
            }
            Parte::Elegir(k) if matches!(fila.control, Control::Muestras { .. }) => {
                if let Control::Muestras { muestras, elegida } = &fila.control
                    && let Some(m) = muestras.get(*k)
                {
                    dibujar_muestra(p, e, m, *k == *elegida, sobre(*parte), caja);
                    // El nombre de la que esta bajo el raton o, si no hay,
                    // el de la elegida, debajo de las dos filas.
                    let bajo_el_raton = (0..muestras.len())
                        .find(|j| sobre(Parte::Elegir(*j)))
                        .unwrap_or(*elegida);
                    if *k == bajo_el_raton {
                        let mut nombre = m.nombre.clone();
                        if *k == *elegida {
                            nombre = format!("{nombre} · {}", t.t("color-tema-elegido"));
                        }
                        p.texto(
                            &nombre,
                            (r.x + pindesk_ui::ajustes::TARJETA_RELLENO) * e,
                            (r.y + pindesk_ui::ajustes::FILA_AIRE
                                + 2.0 * pindesk_ui::ajustes::MUESTRA
                                + pindesk_ui::ajustes::MUESTRAS_HUECO
                                + 4.0)
                                * e,
                            13.0 * e,
                            pal().tenue,
                        );
                    }
                }
            }
            Parte::Elegir(k) if tarjetas => {
                if let Control::Tarjetas { opciones, elegida } = &fila.control
                    && let Some(tarjeta) = opciones.get(*k)
                {
                    dibujar_tarjeta(p, e, clave, *k, tarjeta, *k == *elegida, sobre(*parte), *c);
                }
            }
            Parte::Elegir(k) => {
                let Control::Opcion { opciones, elegida } = &fila.control else {
                    continue;
                };
                let es = *k == *elegida;
                if es {
                    p.rellenar_redondeado(caja, 7.0 * e, pal().seg_elegido);
                } else if sobre(*parte) {
                    p.rellenar_redondeado(caja, 7.0 * e, velo(0.07));
                }
                let tam = 13.0;
                centrar(
                    p,
                    &opciones[*k],
                    caja,
                    tam * e,
                    if es { blanco(1.0) } else { pal().texto },
                    es,
                );
            }
            Parte::Menos | Parte::Mas => {
                if sobre(*parte) {
                    p.rellenar_redondeado(caja, 8.0 * e, pal().boton);
                }
                centrar(
                    p,
                    if *parte == Parte::Menos { "−" } else { "+" },
                    caja,
                    18.0 * e,
                    pal().tinta,
                    false,
                );
            }
            Parte::Capturar => {
                let Control::Atajo { texto, choca } = &fila.control else {
                    continue;
                };
                let grabando = v.estado.capturando == Some(i);
                if grabando {
                    p.rellenar_redondeado(caja, 9.0 * e, pal().azul);
                } else {
                    caja_con_borde(
                        p,
                        caja,
                        9.0 * e,
                        if sobre(*parte) {
                            velo(0.05)
                        } else {
                            pal().hundido
                        },
                        if *choca { pal().rojo } else { pal().borde },
                        e,
                    );
                }
                let sin = *texto == t.t("ajustes-sin-atajo");
                let (rotulo, color) = if grabando {
                    (t.t("ajustes-pulsa-combinacion"), blanco(1.0))
                } else if *choca {
                    (format!("{texto}  ·  {}", t.t("ajustes-choca")), pal().rojo)
                } else if sin {
                    (texto.clone(), pal().tenue)
                } else {
                    (texto.clone(), pal().tinta)
                };
                centrar(p, &rotulo, caja, 13.0 * e, color, !sin && !grabando);
            }
            Parte::Pulsar => {
                p.rellenar_redondeado(
                    caja,
                    9.0 * e,
                    if sobre(*parte) {
                        pal().boton_sobre
                    } else {
                        pal().boton
                    },
                );
                let rotulo = match &fila.control {
                    Control::Boton(s) => s.clone(),
                    Control::Entrada { boton, .. }
                        if matches!(
                            clave,
                            Clave::ClaveNube(_)
                                | Clave::ClienteConexion(_)
                                | Clave::ConectorToken(_)
                                | Clave::ConectorCliente(_)
                        ) =>
                    {
                        boton.clone()
                    }
                    Control::Entrada { boton, .. } => format!("+ {boton}"),
                    _ => String::new(),
                };
                let icono = match clave {
                    Clave::Carpeta => Some(&mi::FOLDER),
                    Clave::Predeterminada => Some(&mi::OPEN_IN_NEW),
                    Clave::Fichero => Some(&mi::DESCRIPTION),
                    _ => None,
                };
                match icono {
                    Some(ic) => {
                        let (w, h) = p.medir_texto(&rotulo, 13.0 * e);
                        let total = 16.0 * e + 8.0 * e + w;
                        let x0 = caja.x + (caja.ancho - total) / 2.0;
                        p.icono(
                            ic,
                            RectF {
                                x: x0,
                                y: caja.y + (caja.alto - 16.0 * e) / 2.0,
                                ancho: 16.0 * e,
                                alto: 16.0 * e,
                            },
                            pal().texto,
                        );
                        p.texto(
                            &rotulo,
                            x0 + 24.0 * e,
                            caja.y + (caja.alto - h) / 2.0,
                            13.0 * e,
                            pal().tinta,
                        );
                    }
                    None => centrar(p, &rotulo, caja, 13.0 * e, pal().tinta, false),
                }
            }
            Parte::Escribir => {
                let Control::Entrada { marcador, .. } = &fila.control else {
                    continue;
                };
                let enfocada = v.estado.foco == Foco::Entrada(i);
                caja_con_borde(
                    p,
                    caja,
                    9.0 * e,
                    pal().hundido,
                    if enfocada { pal().azul } else { pal().borde },
                    e,
                );
                // Lo escrito, solo en la caja que tiene el foco: hay varias
                // (programas, palabras) y comparten el mismo hueco. Es la
                // caja de una linea comun, con su rayita donde se escribe.
                let hueco = RectF {
                    x: caja.x + 10.0 * e,
                    ancho: (caja.ancho - 20.0 * e).max(1.0),
                    ..caja
                };
                if enfocada
                    && matches!(
                        clave,
                        Clave::ClaveNube(_)
                            | Clave::ClienteConexion(_)
                            | Clave::ConectorToken(_)
                            | Clave::ConectorCliente(_)
                    )
                {
                    // Una clave se escribe tapada: puntos y la rayita al final
                    // (sin elegir trozos: se pega entera y se prueba).
                    let n = v.cajas.entrada.texto().chars().count();
                    let tapado = if n == 0 {
                        String::new()
                    } else {
                        "•".repeat(n.min(64))
                    };
                    let (w, h) = p.medir_texto(if n == 0 { marcador } else { &tapado }, 13.0 * e);
                    p.con_recorte(hueco, |p| {
                        let y = caja.y + (caja.alto - h) / 2.0;
                        if n == 0 {
                            p.texto(marcador, hueco.x, y, 13.0 * e, pal().tenue);
                        } else {
                            p.texto(&tapado, hueco.x, y, 13.0 * e, pal().tinta);
                        }
                        let x = hueco.x + if n == 0 { 0.0 } else { w } + 1.0;
                        p.rellenar(
                            RectF {
                                x,
                                y,
                                ancho: (1.5 * e).max(1.0),
                                alto: h,
                            },
                            pal().azul_claro,
                        );
                    });
                } else if enfocada {
                    v.cajas.entrada.pintar(
                        p,
                        caja,
                        hueco,
                        13.0 * e,
                        marcador,
                        &colores_de_caja(),
                        true,
                        std::time::Instant::now(),
                    );
                } else {
                    let (_, h) = p.medir_texto(marcador, 13.0 * e);
                    p.con_recorte(hueco, |p| {
                        p.texto(
                            marcador,
                            hueco.x,
                            caja.y + (caja.alto - h) / 2.0,
                            13.0 * e,
                            pal().tenue,
                        )
                    });
                }
            }
            Parte::Restablecer => {
                if sobre(*parte) {
                    p.rellenar_redondeado(caja, 9.0 * e, pal().boton);
                }
                icono_en(
                    p,
                    &RESTABLECER,
                    caja,
                    17.0,
                    e,
                    if sobre(*parte) {
                        pal().tinta
                    } else {
                        pal().tenue
                    },
                );
            }
            Parte::Quitar => {
                // Quitar va en rojo al pasar por encima, y apartado a la
                // derecha del todo. Se deshace con Ctrl+Z.
                if sobre(*parte) {
                    p.rellenar_redondeado(
                        caja,
                        9.0 * e,
                        Color {
                            a: 0.16,
                            ..pal().rojo
                        },
                    );
                }
                icono_en(
                    p,
                    &mi::DELETE,
                    caja,
                    18.0,
                    e,
                    if sobre(*parte) {
                        pal().rojo
                    } else {
                        pal().tenue
                    },
                );
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn calculator_promax_dice_si_esta_y_solo_entonces_abre() {
        let t = Catalogo::nuevo(Idioma::Espanol);
        let exe = std::path::Path::new(r"C:\Programs\Calculator PROMAX\calculator-promax.exe");
        let (ayuda, control) = fila_de_promax(&t, Some(exe));
        assert!(ayuda.contains("calculator-promax.exe"), "{ayuda}");
        assert!(ayuda.starts_with(&t.t("integracion-promax-detalle")));
        assert_eq!(control, Control::Boton(t.t("ajustes2-abrir")));
        // Caso negativo: sin la app, nada que pulsar.
        let (ayuda, control) = fila_de_promax(&t, None);
        assert!(
            ayuda.ends_with(&t.t("integracion-promax-sin-app")),
            "{ayuda}"
        );
        assert_eq!(control, Control::Nada);
    }

    #[test]
    fn encender_en_un_sitio_una_apagada_en_todos_la_deja_solo_ahi() {
        let mut a = Ajustes::default();
        alternar_herramienta(&mut a, None, "lazo");
        assert!(!a.herramientas.activa("lazo"));
        alternar_herramienta(&mut a, Some("pin"), "lazo");
        assert!(a.herramientas.activa_en("pin", "lazo"));
        for s in SITIOS.iter().filter(|s| **s != "pin") {
            assert!(!a.herramientas.activa_en(s, "lazo"), "{s}");
        }
        // Y apagarla en un sitio no toca los demas.
        let mut b = Ajustes::default();
        alternar_herramienta(&mut b, Some("lienzo"), "mosaico");
        assert!(!b.herramientas.activa_en("lienzo", "mosaico"));
        assert!(b.herramientas.activa_en("pantalla", "mosaico"));
    }

    /// La cuenta inventada de las muestras (las capturas de la Store).
    const MUESTRA_NOMBRE: &str = "Lucía Torres";
    const MUESTRA_CORREO: &str = "lucia@ejemplo.com";

    fn textos() -> Catalogo {
        Catalogo::nuevo(pindesk_store::Idioma::Espanol)
    }

    fn cx(t: &Catalogo) -> Contexto<'_> {
        Contexto {
            t,
            carpeta: r"C:\Users\Lucia\AppData\Roaming\PinDesk\capturas".into(),
            automatizaciones: Vec::new(),
            escala: pindesk_ui::chat::ESCALA_POR_DEFECTO,
        }
    }

    /// Cada clave de cada seccion, para recorrerlas todas.
    fn todas(a: &Ajustes, cx: &Contexto) -> Vec<(Seccion, Clave, Fila)> {
        SECCIONES
            .iter()
            .flat_map(|s| {
                filas_de_seccion(*s, a, cx)
                    .into_iter()
                    .map(move |(c, f)| (*s, c, f))
            })
            .collect()
    }

    /// Un medidor sin GPU, lineal con la escala como DirectWrite: parte el
    /// texto en lineas del ancho dado (0,55 del tamano por letra) y cada
    /// linea mide 1,33 del tamano. Basta para que las explicaciones largas
    /// (el motor de OCR, el de voz) midan varias lineas.
    fn medir_sin_gpu(texto: &str, tam: f32, ancho: f32) -> (f32, f32) {
        let por_linea = (ancho / (tam * 0.55)).floor().max(1.0) as usize;
        let letras = texto.chars().count().max(1);
        let lineas = letras.div_ceil(por_linea);
        let w = (letras.min(por_linea) as f32) * tam * 0.55;
        (w, lineas as f32 * tam * 1.33)
    }

    /// **Cada fila de cada grupo de cada seccion se pulsa donde se ve**, a
    /// escala 1, 1,5 y 2 y con la lista bajada: el centro de la fila cae en
    /// esa fila, el de cada control en ese control, y lo que se pinta de sus
    /// textos cabe dentro de la fila que reparte los clics. Es lo que fallaba
    /// en una pantalla con mucha escala («los clics caen mas abajo»): las
    /// explicaciones largas desbordaban sus filas de 60 y las filas que
    /// aparecian solas movian los clics sin repintar.
    #[test]
    fn cada_fila_de_cada_seccion_se_pulsa_donde_se_pinta() {
        let t = textos();
        let cx = cx(&t);
        let mut con_indra = Ajustes::default();
        // Con Indra elegido salen tambien el diccionario y Mi vocabulario.
        con_indra.ocr.motor = MotorOcr::Indra;
        let zona = contenido(ANCHO, ALTO);
        let origen = Punto { x: 160, y: 90 };
        let mut alguna_alta = false;
        for a in [Ajustes::default(), con_indra] {
            for (s, seccion) in SECCIONES.iter().enumerate() {
                for e in [1.0f32, 1.5, 2.0] {
                    let estado0 = Estado {
                        seccion: s,
                        avanzado: Some(s),
                        ..Estado::default()
                    };
                    let filas = filas_medidas(&estado0, &a, &cx, zona, e, &medir_sin_gpu);
                    let solo: Vec<Fila> = filas.iter().map(|(_, f)| f.clone()).collect();
                    alguna_alta |= solo.iter().any(|f| f.alto() > FILA_ALTO);
                    for (i, fila) in solo.iter().enumerate() {
                        let arriba = rect_de_fila(&solo, i, 0, zona).y - zona.y;
                        // Arriba del todo, con la fila en medio de la zona y
                        // lo mas abajo posible.
                        let bajadas = [
                            0,
                            (arriba + fila.alto() / 2.0 - zona.alto / 2.0) as i32,
                            i32::MAX,
                        ];
                        for des in bajadas {
                            let des = limitar_desplazamiento(des, &solo, zona);
                            let estado = Estado {
                                desplazamiento: des,
                                ..estado0.clone()
                            };
                            let r = rect_de_fila(&solo, i, des, zona);
                            let pulsar = |x: f32, y: f32| {
                                let fisico = Punto {
                                    x: origen.x + (x * e).round() as i32,
                                    y: origen.y + (y * e).round() as i32,
                                };
                                let l = punto_logico(fisico, origen, e);
                                (
                                    pindesk_ui::ajustes::fila_en(
                                        l.x as f32, l.y as f32, &solo, des, zona,
                                    ),
                                    golpe_en(
                                        l,
                                        ANCHO,
                                        ALTO,
                                        SECCIONES.len(),
                                        &solo,
                                        &estado,
                                        true,
                                        None,
                                    ),
                                )
                            };
                            let (cx_, cy_) = (r.x + r.ancho / 2.0, r.y + r.alto / 2.0);
                            if !zona.contiene(cx_, cy_) {
                                continue;
                            }
                            let que = format!(
                                "{:?} fila {i} «{}» a escala {e} bajada {des}",
                                seccion, fila.etiqueta
                            );
                            let (en, golpe) = pulsar(cx_, cy_);
                            assert_eq!(en, Some(i), "{que}");
                            if let Some(g) = golpe {
                                assert!(matches!(g, Golpe::Fila(j, _) if j == i), "{que}: {g:?}");
                            }
                            for (parte, c) in partes_de_fila(fila, r) {
                                let (px, py) = (c.x + c.ancho / 2.0, c.y + c.alto / 2.0);
                                if !zona.contiene(px, py) {
                                    continue;
                                }
                                assert_eq!(
                                    pulsar(px, py).1,
                                    Some(Golpe::Fila(i, parte)),
                                    "{que}: {parte:?}"
                                );
                            }
                            // Lo pintado de sus textos cabe en la fila.
                            if !fila.es_grupo() {
                                let tx = textos_de_fila(&medir_sin_gpu, fila, r, e);
                                assert!(tx.total <= r.alto * e + 0.5, "{que}: desborda");
                            }
                        }
                    }
                }
            }
        }
        // Caso negativo: sin medir, una explicacion larga NO cabe en 60 (era
        // el fallo) y midiendo si; alguna fila de verdad crece.
        assert!(alguna_alta, "el motor de OCR tiene que crecer");
        let (_, mut ocr) = filas_de_ocr(&Ajustes::default(), &cx)
            .into_iter()
            .find(|(c, _)| *c == Clave::OcrMotor)
            .unwrap();
        // La de un equipo sin Indra bajado (la de este puede tenerlo).
        let mut args = FluentArgs::new();
        args.set("megas", 26);
        ocr.ayuda = t.t_args("ajustes2-ayuda-ocr", &args);
        let r = rect_de_fila(std::slice::from_ref(&ocr), 0, 0, zona);
        assert!(textos_de_fila(&medir_sin_gpu, &ocr, r, 1.0).total > r.alto);
    }

    fn se_cruzan(a: Recta, b: Recta) -> bool {
        a.x < b.x + b.ancho - 0.01
            && b.x < a.x + a.ancho - 0.01
            && a.y < b.y + b.alto - 0.01
            && b.y < a.y + a.alto - 0.01
    }

    /// **Nada se pinta encima de nada, a ningun ancho ni escala** (9-dic-2026,
    /// el dueno con los ajustes en un chat estrecho a 125 %: «Genera»
    /// cortado, la explicacion de la cabecera derramada sobre las opciones,
    /// «Animacio / nes» y la eleccion encima de su explicacion). En cada
    /// seccion, a 360, 650 y 860 de panel y a 100, 125 y 150 %: la cabecera
    /// reserva el alto de lo que lleva y nada suyo se pisa; en cada fila, los
    /// textos tienen su ancho (el control baja si no) y su alto, y ningun
    /// control pisa los textos, a otro control o el borde de la fila.
    #[test]
    fn a_cualquier_ancho_y_escala_nada_se_pinta_encima_de_nada() {
        let t = textos();
        let cx = cx(&t);
        for visible in [360.0f32, 650.0, 860.0] {
            let ancho = NAV_ANCHO + visible;
            for e in [1.0f32, 1.25, 1.5] {
                let m = Medidas {
                    ancho,
                    alto: ALTO,
                    e,
                };
                for (s, seccion) in SECCIONES.iter().enumerate() {
                    let estado = Estado {
                        seccion: s,
                        avanzado: Some(s),
                        ..Estado::default()
                    };
                    let que = format!("{seccion:?} a {visible} y {e}");
                    let filas = filas_medidas(
                        &estado,
                        &Ajustes::default(),
                        &cx,
                        contenido(ancho, ALTO),
                        e,
                        &medir_sin_gpu,
                    );
                    let cab = cabecera_de(&estado, &filas, m, &t, &medir_sin_gpu);
                    let mut cosas = vec![cab.titulo, cab.subtitulo, cab.deshacer];
                    cosas.extend(cab.restablecer);
                    for (i, a) in cosas.iter().enumerate() {
                        assert!(a.y + a.alto <= cab.alto, "{que}: la cabecera no lo cubre");
                        assert!(a.x + a.ancho <= ancho - 27.5, "{que}: se sale");
                        assert!(
                            !se_cruzan(*a, pindesk_ui::ajustes::atras_dentro()),
                            "{que}: pisa «←»"
                        );
                        for b in &cosas[i + 1..] {
                            assert!(!se_cruzan(*a, *b), "{que}: {a:?} pisa {b:?}");
                        }
                    }
                    let zona = contenido_dentro(ancho, ALTO, &cab);
                    assert!(zona.y >= cab.alto, "{que}");
                    let solo: Vec<Fila> = filas.iter().map(|(_, f)| f.clone()).collect();
                    for (i, fila) in solo.iter().enumerate() {
                        if fila.es_grupo() {
                            continue;
                        }
                        let que = format!("{que}, «{}»", fila.etiqueta);
                        let r = rect_de_fila(&solo, i, 0, zona);
                        let partes = partes_de_fila(fila, r);
                        for (k, (pa, c)) in partes.iter().enumerate() {
                            assert!(
                                c.x >= r.x - 0.01 && c.x + c.ancho <= r.x + r.ancho + 0.01,
                                "{que}: {pa:?} se sale a lo ancho"
                            );
                            assert!(
                                c.y >= r.y - 0.01 && c.y + c.alto <= r.y + r.alto + 0.01,
                                "{que}: {pa:?} se sale a lo alto"
                            );
                            for (pb, d) in &partes[k + 1..] {
                                assert!(!se_cruzan(*c, *d), "{que}: {pa:?} pisa {pb:?}");
                            }
                        }
                        // Las tarjetas y las muestras no pintan sus textos.
                        if matches!(
                            fila.control,
                            Control::Tarjetas { .. } | Control::Muestras { .. }
                        ) {
                            continue;
                        }
                        let zt = zona_de_textos(fila, r);
                        let tx = textos_de_fila(&medir_sin_gpu, fila, r, e);
                        let alto = tx.total / e;
                        assert!(alto <= zt.alto + 0.5, "{que}: los textos no caben");
                        let pintados = Recta {
                            y: zt.y + (zt.alto - alto) / 2.0,
                            alto,
                            ..zt
                        };
                        for (pa, c) in &partes {
                            assert!(!se_cruzan(pintados, *c), "{que}: {pa:?} pisa los textos");
                        }
                        let minimo = match fila.control {
                            Control::Interruptor(_) | Control::Nada => 140.0,
                            _ => pindesk_ui::ajustes::TEXTOS_MINIMO,
                        };
                        assert!(zt.ancho >= minimo, "{que}: {} para los textos", zt.ancho);
                    }
                }
            }
        }
    }

    /// **Ningun texto de ninguna fila de ninguna seccion se pinta con un
    /// ancho de nada** (11-dic-2026, el dueno: los nombres del icono de
    /// «Tomar» salian en columnas de una letra encima de todo): a 360, 650
    /// y 860 de panel y a 100, 125 y 150 %, cada texto que se parte en
    /// renglones tiene al menos `TEXTO_ANCHO_MINIMO` (40) o le basta un
    /// renglon, y cada rotulo de un renglon (una opcion, un boton, un
    /// atajo, un numero) cabe entero en su caja. Con la misma cuenta con la
    /// que se pinta (`huecos_de_texto`, `piezas_de_tarjeta`).
    #[test]
    fn ningun_texto_de_ninguna_seccion_se_queda_sin_ancho() {
        let t = textos();
        let cx = cx(&t);
        let mut con_indra = Ajustes::default();
        con_indra.ocr.motor = MotorOcr::Indra;
        let mut vistas = 0;
        for a in [Ajustes::default(), con_indra] {
            for visible in [360.0f32, 650.0, 860.0] {
                let ancho = NAV_ANCHO + visible;
                for e in [1.0f32, 1.25, 1.5] {
                    let m = Medidas {
                        ancho,
                        alto: ALTO,
                        e,
                    };
                    for (s, seccion) in SECCIONES.iter().enumerate() {
                        let estado = Estado {
                            seccion: s,
                            avanzado: Some(s),
                            ..Estado::default()
                        };
                        let filas = filas_medidas(
                            &estado,
                            &a,
                            &cx,
                            contenido(ancho, ALTO),
                            e,
                            &medir_sin_gpu,
                        );
                        let cab = cabecera_de(&estado, &filas, m, &t, &medir_sin_gpu);
                        let zona = contenido_dentro(ancho, ALTO, &cab);
                        let solo: Vec<Fila> = filas.iter().map(|(_, f)| f.clone()).collect();
                        for (i, (clave, fila)) in filas.iter().enumerate() {
                            let r = rect_de_fila(&solo, i, 0, zona);
                            let imagen = imagen_de_tarjeta(*clave);
                            let medir = medir_de_tarjeta(&medir_sin_gpu, e, imagen);
                            for h in pindesk_ui::ajustes::huecos_de_texto(fila, r, imagen, &medir) {
                                vistas += 1;
                                let natural = medir(&h.texto, h.tam, f32::INFINITY).0;
                                assert!(
                                    !h.sin_sitio(natural),
                                    "{seccion:?} a {visible} y {e}: «{}» en {:?} (mide {natural})",
                                    h.texto,
                                    h.caja
                                );
                                if h.partido {
                                    // Y lo partido, dentro de su fila.
                                    let (_, alto) = medir(&h.texto, h.tam, h.caja.ancho);
                                    assert!(
                                        h.caja.y + alto.min(h.caja.alto) <= r.y + r.alto + 0.5,
                                        "{seccion:?} a {visible} y {e}: «{}» se sale",
                                        h.texto
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(vistas > 1000, "se miraron {vistas} textos");
    }

    /// **Las muestras estrechas**: General, Cuenta y Asistente a 360, 650 y
    /// 1000 de panel, a 100, 125 y 150 %, como imagenes en `PINDESK_MUESTRAS`
    /// (o la carpeta temporal), para mirarlas a mano.
    #[test]
    #[ignore = "necesita GPU; se mira la imagen a mano"]
    fn muestras_estrechas() {
        pindesk_cuenta::ficticia_para_muestras(MUESTRA_NOMBRE, MUESTRA_CORREO);
        let t = textos();
        let cx = cx(&t);
        let a = Ajustes::default();
        let d = pindesk_capture::Dispositivo::nuevo().expect("GPU");
        let motor = pindesk_render::MotorRender::nuevo(d.d3d()).expect("motor");
        let dir = std::env::var_os("PINDESK_MUESTRAS")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        std::fs::create_dir_all(&dir).expect("carpeta");
        for seccion in [Seccion::General, Seccion::Cuenta, Seccion::Asistente] {
            for visible in [360.0f32, 650.0, 1000.0] {
                for e in [1.0f32, 1.25, 1.5] {
                    let ancho = NAV_ANCHO + visible;
                    let alto = 900.0;
                    let destino = pindesk_render::fuera_de_pantalla::FueraDePantalla::nuevo(
                        &motor,
                        d.d3d(),
                        (ancho * e) as u32,
                        (alto * e) as u32,
                    )
                    .expect("textura");
                    let estado = Estado {
                        seccion: SECCIONES.iter().position(|s| *s == seccion).unwrap(),
                        ..Estado::default()
                    };
                    let medir = |texto: &str, tam: f32, ancho: f32| {
                        motor.medir_texto_ajustado(texto, tam, ancho)
                    };
                    let m = Medidas { ancho, alto, e };
                    let filas = filas_medidas(&estado, &a, &cx, contenido(ancho, alto), e, &medir);
                    let cabecera = cabecera_de(&estado, &filas, m, &t, &medir);
                    let mut cajas = Cajas::default();
                    cajas.traer(&estado);
                    let vista = Vista {
                        ancho,
                        alto,
                        filas: &filas,
                        cabecera: &cabecera,
                        estado: &estado,
                        cajas: &cajas,
                        resaltado: None,
                        hay_deshacer: true,
                    };
                    motor
                        .dibujar(&destino.destino, |p| dibujar(p, e, &vista, &t))
                        .expect("pinta");
                    let (w, h, pixeles) = destino.leer_rgba().expect("lee");
                    let png = pindesk_codec::codificar_png(&pindesk_codec::ImagenRgba {
                        ancho: w,
                        alto: h,
                        pixeles,
                    })
                    .expect("png");
                    let nombre = format!(
                        "ajustes-estrecho-{}-{}-{}.png",
                        seccion.nombre(),
                        visible as u32,
                        (e * 100.0) as u32
                    );
                    std::fs::write(dir.join(nombre), png).expect("escribe");
                }
            }
        }
    }

    #[test]
    fn de_fabrica_no_hay_ningun_punto_azul_y_cada_opcion_lleva_su_explicacion() {
        let t = textos();
        let a = Ajustes::default();
        for (s, c, f) in todas(&a, &cx(&t)) {
            assert!(!f.cambiado, "{s:?} {c:?} sale cambiado de fabrica");
            // Ningun texto se queda en su clave sin traducir.
            assert!(!f.etiqueta.starts_with("ajustes"), "{}", f.etiqueta);
            assert!(!f.ayuda.starts_with("ajustes"), "{}", f.ayuda);
            // Todas las opciones explican algo, salvo los atajos y las
            // herramientas (su nombre ya lo dice).
            let sin_ayuda = matches!(c, Clave::Comando(_) | Clave::Herramienta(_) | Clave::Grupo);
            assert!(sin_ayuda || !f.ayuda.is_empty(), "{c:?} sin explicacion");
        }
        // Las secciones vacias no existen: cada una trae al menos una opcion.
        for s in SECCIONES {
            assert!(
                filas_de_seccion(s, &a, &cx(&t))
                    .iter()
                    .any(|(_, f)| !f.es_grupo())
            );
            assert!(!s.titulo(&t).starts_with("ajustes2"));
            assert!(!s.subtitulo(&t).starts_with("ajustes2"));
        }
    }

    #[test]
    fn todo_lo_del_fichero_tiene_su_control() {
        // La lista de lo que el usuario puede tocar en el TOML. Si se anade
        // un ajuste nuevo y no sale aqui, esta prueba lo dice.
        let t = textos();
        let a = Ajustes::default();
        let claves: Vec<Clave> = todas(&a, &cx(&t)).into_iter().map(|(_, c, _)| c).collect();
        for c in [
            Clave::Arranque,
            Clave::Idioma,
            Clave::Ahorro,
            Clave::RendOptimizacion(0),
            Clave::RendOptimizacion(6),
            Clave::RendAvisar,
            Clave::RendInercia,
            Clave::PdfAligerar,
            Clave::PdfNivel,
            Clave::PdfIconoTomar,
            Clave::PdfBotonTomar,
            Clave::RetardoCaptura,
            Clave::Color,
            Clave::LimiteScroll,
            Clave::GifRitmo,
            Clave::GifRetardo,
            Clave::Caducidad,
            Clave::PestanaBandeja,
            Clave::GuardarCopiado,
            Clave::Apilar,
            Clave::IconoSegundos,
            Clave::AnadirIgnorado,
            Clave::ImanActivo,
            Clave::ImanEsquinas,
            Clave::ImanMedios,
            Clave::ImanCentros,
            Clave::ImanRadio,
            Clave::GuiasAlMover,
            Clave::PredecirArrastre,
            Clave::CursorDibujado,
            Clave::Suavizado,
            Clave::VozGama,
            Clave::VozSegundo,
            Clave::VozModo,
            Clave::LlamadaOido,
            Clave::LlamadaVoz,
            Clave::LlamadaInterrumpir,
            Clave::LlamadaSensibilidad,
            Clave::LlamadaTurnos,
            Clave::LlamadaAdelantar,
            Clave::LlamadaMuletillas,
            Clave::LlamadaDosIdiomas,
            Clave::AgenteEncendido,
            Clave::AgenteVoz,
            Clave::Navegar,
            Clave::AgenteManejar,
            Clave::AsistenteDocsNube,
            Clave::AsistentePensar,
            Clave::AsistenteCalidad,
            Clave::Presencia,
            Clave::LoMioManda,
            Clave::AbrirCon,
            Clave::Predeterminada,
            Clave::VistaRapida,
            Clave::Aspecto,
            Clave::EstiloColor,
            Clave::VistaPrincipal,
            Clave::ColorTema,
            Clave::Nivel,
            Clave::MedirFotogramas,
            Clave::Ritmo,
            Clave::Paneo,
            Clave::CorteMinimo,
            Clave::Beta,
            Clave::Fichero,
        ] {
            assert!(claves.contains(&c), "falta {c:?}");
        }
        assert!(claves.contains(&Clave::Comando(Comando::CapturarRegion)));
        assert_eq!(
            claves
                .iter()
                .filter(|c| matches!(c, Clave::Herramienta(_)))
                .count(),
            pindesk_store::herramientas::NOMBRES.len()
        );
        // Caso negativo: sin regiones ni programas, no hay filas de ellos.
        assert!(
            !claves
                .iter()
                .any(|c| matches!(c, Clave::Region(_) | Clave::Ignorado(_)))
        );
    }

    #[test]
    fn cambiar_pone_el_punto_azul_y_restablecer_lo_quita() {
        let t = textos();
        let cx = cx(&t);
        let mut a = Ajustes::default();
        aplicar_numero(&mut a, Clave::GifRitmo, 15);
        let filas = filas_de_seccion(Seccion::Captura, &a, &cx);
        let (_, gif) = filas.iter().find(|(c, _)| *c == Clave::GifRitmo).unwrap();
        assert!(gif.cambiado);
        // Caso negativo: la de al lado sigue sin punto.
        let (_, otra) = filas.iter().find(|(c, _)| *c == Clave::GifRetardo).unwrap();
        assert!(!otra.cambiado);
        restablecer(Clave::GifRitmo, &mut a);
        assert_eq!(a, Ajustes::default());
    }

    #[test]
    fn aurora_y_cosmos_no_van_juntos_y_restablecer_vuelve_al_clasico() {
        let t = textos();
        let cx = cx(&t);
        let mut a = Ajustes::default();
        aplicar_opcion(&mut a, Clave::Aspecto, 0);
        assert!(a.tema_cosmos);
        aplicar_opcion(&mut a, Clave::EstiloColor, 1);
        assert_eq!(a.estilo_color, EstiloColor::Aurora);
        assert!(!a.tema_cosmos, "Aurora apaga Cosmos");
        let filas = filas_de_seccion(Seccion::Apariencia, &a, &cx);
        let (_, fila) = filas
            .iter()
            .find(|(c, _)| *c == Clave::EstiloColor)
            .unwrap();
        assert!(fila.cambiado);
        // Y al reves: encender Cosmos deja el de siempre.
        aplicar_opcion(&mut a, Clave::Aspecto, 0);
        assert!(a.tema_cosmos);
        assert_eq!(a.estilo_color, EstiloColor::Clasico);
        // Caso negativo: elegir «Clasico» no toca Cosmos.
        aplicar_opcion(&mut a, Clave::EstiloColor, 0);
        assert!(a.tema_cosmos);
        aplicar_opcion(&mut a, Clave::EstiloColor, 1);
        restablecer(Clave::EstiloColor, &mut a);
        assert_eq!(a.estilo_color, EstiloColor::Clasico);
    }

    #[test]
    fn el_aspecto_es_cosmos_o_el_dia_o_la_noche_y_restablecer_vuelve_a_sistema() {
        let t = textos();
        let cx = cx(&t);
        let mut a = Ajustes::default();
        let fila = |a: &Ajustes| {
            let filas = filas_de_seccion(Seccion::Apariencia, a, &cx);
            filas
                .iter()
                .find(|(c, _)| *c == Clave::Aspecto)
                .unwrap()
                .1
                .clone()
        };
        let f = fila(&a);
        let Control::Opcion { opciones, elegida } = &f.control else {
            panic!("{:?}", f.control);
        };
        // Cosmos y los cuatro del movil, en su orden; de fabrica, «Sistema».
        assert_eq!(opciones.len(), 5);
        assert_eq!(*elegida, 1);
        assert!(!f.cambiado);
        aplicar_opcion(&mut a, Clave::Aspecto, 3);
        assert_eq!(a.modo_noche, ModoNoche::Oscuro);
        assert!(fila(&a).cambiado);
        // Cosmos encima: se elige el 0 y apaga Aurora y el color; el oscuro
        // de debajo se queda para cuando se quite.
        aplicar_opcion(&mut a, Clave::ColorTema, 4);
        aplicar_opcion(&mut a, Clave::Aspecto, 0);
        assert!(a.tema_cosmos);
        assert_eq!(a.color_tema, ColorTema::DeSiempre);
        assert_eq!(a.modo_noche, ModoNoche::Oscuro);
        assert!(matches!(
            fila(&a).control,
            Control::Opcion { elegida: 0, .. }
        ));
        // Automatico quita Cosmos.
        aplicar_opcion(&mut a, Clave::Aspecto, 4);
        assert!(!a.tema_cosmos);
        assert_eq!(a.modo_noche, ModoNoche::Automatico);
        restablecer(Clave::Aspecto, &mut a);
        assert_eq!(a.modo_noche, ModoNoche::Sistema);
        assert!(!a.tema_cosmos);
        // Caso negativo: un boton que no existe no cambia nada.
        let antes = a.clone();
        aplicar_opcion(&mut a, Clave::Aspecto, 9);
        assert_eq!(a, antes);
    }

    #[test]
    fn el_color_del_tema_se_elige_en_sus_muestras_y_no_se_lleva_con_cosmos() {
        let t = textos();
        let cx = cx(&t);
        let mut a = Ajustes::default();
        let muestras = |a: &Ajustes| {
            let filas = filas_de_seccion(Seccion::Apariencia, a, &cx);
            let (_, f) = filas
                .iter()
                .find(|(c, _)| *c == Clave::ColorTema)
                .unwrap()
                .clone();
            f
        };
        let f = muestras(&a);
        let Control::Muestras {
            muestras: m,
            elegida,
        } = &f.control
        else {
            panic!("{:?}", f.control);
        };
        assert_eq!(m.len(), ColorTema::TODOS.len());
        assert_eq!(*elegida, 0, "de fabrica, el de siempre");
        assert!(!f.cambiado);
        // Elegir el azul: queda, y como el ultimo (los acentos del negro).
        aplicar_opcion(&mut a, Clave::Aspecto, 0);
        let azul = ColorTema::TODOS
            .iter()
            .position(|c| *c == ColorTema::Azul)
            .unwrap();
        aplicar_opcion(&mut a, Clave::ColorTema, azul);
        assert_eq!(a.color_tema, ColorTema::Azul);
        assert_eq!(a.color_tema_ultimo, Some(ColorTema::Azul));
        assert!(!a.tema_cosmos, "un color apaga Cosmos");
        assert!(muestras(&a).cambiado);
        // El negro guarda el ultimo; el anillo de su muestra es el azul.
        aplicar_opcion(&mut a, Clave::ColorTema, 1);
        assert_eq!(a.color_tema, ColorTema::Negro);
        assert_eq!(a.color_tema_ultimo, Some(ColorTema::Azul));
        let Control::Muestras { muestras: m, .. } = muestras(&a).control else {
            unreachable!()
        };
        assert_eq!(m[1].anillo, ColorTema::Azul.semilla());
        // Cosmos y elegir un estilo lo devuelven al de siempre.
        aplicar_opcion(&mut a, Clave::Aspecto, 0);
        assert_eq!(a.color_tema, ColorTema::DeSiempre);
        aplicar_opcion(&mut a, Clave::ColorTema, azul);
        aplicar_opcion(&mut a, Clave::EstiloColor, 1);
        assert_eq!(a.color_tema, ColorTema::DeSiempre);
        aplicar_opcion(&mut a, Clave::ColorTema, azul);
        restablecer(Clave::ColorTema, &mut a);
        assert_eq!(a.color_tema, ColorTema::DeSiempre);
    }

    #[test]
    fn restablecer_la_seccion_deja_sus_listas_y_no_toca_las_demas() {
        let t = textos();
        let cx = cx(&t);
        let mut a = Ajustes::default();
        aplicar_numero(&mut a, Clave::Caducidad, 30);
        aplicar_interruptor(&mut a, Clave::Apilar);
        aplicar_interruptor(&mut a, Clave::PestanaBandeja);
        aplicar_interruptor(&mut a, Clave::GuardarCopiado);
        assert!(anadir_ignorado(&mut a, "keepassxc.exe"));
        aplicar_opcion(&mut a, Clave::Aspecto, 0);
        restablecer_seccion(Seccion::Captura, &mut a, &cx);
        assert_eq!(a.capturas, Ajustes::default().capturas);
        // Los programas del usuario se quedan, y lo de otra seccion tambien.
        assert_eq!(a.ignorar_programas, vec!["keepassxc.exe".to_string()]);
        assert!(a.tema_cosmos);
    }

    #[test]
    fn los_atajos_se_graban_se_quitan_y_vuelven_al_de_fabrica() {
        let t = textos();
        let cx = cx(&t);
        let mut a = Ajustes::default();
        let otro: Atajo = "Ctrl+Alt+K".parse().unwrap();
        poner_atajo(&mut a, Clave::Comando(Comando::CapturarRegion), Some(otro));
        let filas = filas_de_seccion(Seccion::Atajos, &a, &cx);
        let (_, f) = filas
            .iter()
            .find(|(c, _)| *c == Clave::Comando(Comando::CapturarRegion))
            .unwrap();
        assert!(f.cambiado);
        assert_eq!(
            f.control,
            Control::Atajo {
                texto: otro.to_string(),
                choca: false
            }
        );
        restablecer(Clave::Comando(Comando::CapturarRegion), &mut a);
        assert_eq!(
            Enlaces::de_ajustes(&a).0.atajo_de(Comando::CapturarRegion),
            Enlaces::default().atajo_de(Comando::CapturarRegion)
        );
        // Caso negativo: quitar el atajo de fabrica SI es un cambio.
        poner_atajo(&mut a, Clave::Comando(Comando::CapturarRegion), None);
        assert!(distinto_de_fabrica(
            Clave::Comando(Comando::CapturarRegion),
            &a
        ));
    }

    #[test]
    fn el_atajo_de_una_region_se_graba_en_la_region() {
        let mut a = Ajustes::default();
        a.regiones.push(pindesk_store::regiones::Region {
            nombre: "panel".into(),
            x: 0,
            y: 0,
            ancho: 300,
            alto: 200,
            atajo: None,
        });
        poner_atajo(
            &mut a,
            Clave::Region(0),
            Some("Ctrl+Alt+1".parse().unwrap()),
        );
        assert_eq!(a.regiones[0].atajo.as_deref(), Some("Ctrl+Alt+1"));
        quitar(&mut a, Clave::Region(0));
        assert!(a.regiones.is_empty());
        // Caso negativo: quitar una que no existe no rompe nada.
        quitar(&mut a, Clave::Region(3));
    }

    #[test]
    fn los_programas_ignorados_no_se_repiten_ni_entran_vacios() {
        let mut a = Ajustes::default();
        assert!(anadir_ignorado(&mut a, "  KeePassXC.exe "));
        assert!(!anadir_ignorado(&mut a, "keepassxc"), "el .exe no cuenta");
        assert!(!anadir_ignorado(&mut a, "   "));
        assert!(anadir_ignorado(&mut a, "\"banca.exe\""));
        assert_eq!(a.ignorar_programas, vec!["KeePassXC.exe", "banca.exe"]);
        quitar(&mut a, Clave::Ignorado(0));
        assert_eq!(a.ignorar_programas, vec!["banca.exe"]);
    }

    #[test]
    fn la_pestana_y_guardar_lo_copiado_son_interruptores() {
        let mut a = Ajustes::default();
        assert!(a.capturas.pestana_bandeja && a.capturas.guardar_copiado);
        aplicar_interruptor(&mut a, Clave::PestanaBandeja);
        aplicar_interruptor(&mut a, Clave::GuardarCopiado);
        assert!(!a.capturas.pestana_bandeja && !a.capturas.guardar_copiado);
        // Caso negativo: tocar uno no mueve el otro.
        aplicar_interruptor(&mut a, Clave::PestanaBandeja);
        assert!(a.capturas.pestana_bandeja && !a.capturas.guardar_copiado);
    }

    #[test]
    fn apilar_es_un_interruptor_sobre_el_numero_de_siempre() {
        let mut a = Ajustes::default();
        assert_ne!(a.capturas.apilar_segundos, 0);
        aplicar_interruptor(&mut a, Clave::Apilar);
        assert_eq!(a.capturas.apilar_segundos, 0);
        aplicar_interruptor(&mut a, Clave::Apilar);
        assert_eq!(
            a.capturas.apilar_segundos,
            Ajustes::default().capturas.apilar_segundos
        );
    }

    #[test]
    fn el_filtro_del_lapiz_en_auto_es_none_y_con_numero_es_el_numero() {
        let mut a = Ajustes::default();
        aplicar_numero(&mut a, Clave::CorteMinimo, 5);
        aplicar_numero(&mut a, Clave::Beta, 20);
        assert_eq!(a.tinta.corte_minimo, Some(0.5));
        assert_eq!(a.tinta.beta, Some(0.02));
        // Caso negativo: cero no es 0 Hz, es «lo del motor».
        aplicar_numero(&mut a, Clave::CorteMinimo, 0);
        assert_eq!(a.tinta.corte_minimo, None);
    }

    #[test]
    fn lo_avanzado_va_plegado_al_final_y_no_se_pierde_nada() {
        let t = textos();
        let cx = cx(&t);
        let a = Ajustes::default();
        let opciones = |v: &[(Clave, Fila)]| -> Vec<Clave> {
            let mut c: Vec<Clave> = v
                .iter()
                .map(|(c, _)| *c)
                .filter(|c| !matches!(c, Clave::Grupo | Clave::VerAvanzado))
                .collect();
            c.sort_by_key(|c| format!("{c:?}"));
            c
        };
        let mut alguna = false;
        for (s, seccion) in SECCIONES.iter().enumerate() {
            let todas = filas_de_seccion(*seccion, &a, &cx);
            let plegado = Estado {
                seccion: s,
                ..Estado::default()
            };
            let cerradas = filas_actuales(&plegado, &a, &cx);
            let abierto = Estado {
                avanzado: Some(s),
                ..plegado.clone()
            };
            let abiertas = filas_actuales(&abierto, &a, &cx);
            let hay = *seccion != Seccion::Avanzado && todas.iter().any(|(c, _)| c.es_avanzada());
            alguna |= hay;
            // Plegado: nada avanzado a la vista, y el interruptor al final
            // de lo de siempre.
            assert!(
                !cerradas.iter().any(|(c, _)| c.es_avanzada()) || !hay,
                "{seccion:?}"
            );
            assert_eq!(
                cerradas.last().map(|(c, _)| *c) == Some(Clave::VerAvanzado),
                hay,
                "{seccion:?}"
            );
            // Desplegado: estan todas las opciones, ni una de menos ni de mas.
            assert_eq!(opciones(&abiertas), opciones(&todas), "{seccion:?}");
            // En otra seccion se vuelve a ver plegado.
            let otra = Estado {
                seccion: (s + 1) % SECCIONES.len(),
                ..abierto.clone()
            };
            assert!(!otra.avanzado_abierto());
        }
        assert!(alguna);
        // El buscador las sigue encontrando aunque esten plegadas.
        let estado = Estado {
            busqueda: "imán esquinas".into(),
            ..Estado::default()
        };
        assert!(
            filas_actuales(&estado, &a, &cx)
                .iter()
                .any(|(c, _)| *c == Clave::ImanEsquinas)
        );
        // Cuenta ya no repite la politica de privacidad (sigue en General).
        assert!(
            !filas_de_seccion(Seccion::Cuenta, &a, &cx)
                .iter()
                .any(|(c, _)| *c == Clave::Cuenta(crate::ajustes_cuenta::POLITICA))
        );
        assert!(
            filas_de_seccion(Seccion::General, &a, &cx)
                .iter()
                .any(|(c, _)| *c == Clave::PrivPolitica)
        );
    }

    #[test]
    fn el_boton_de_la_app_predeterminada_solo_sale_si_se_ofrece_pindesk() {
        let t = textos();
        let cx = cx(&t);
        let mut a = Ajustes::default();
        let tiene = |a: &Ajustes| {
            filas_de_seccion(Seccion::Apps, a, &cx)
                .iter()
                .any(|(c, _)| *c == Clave::Predeterminada)
        };
        assert!(tiene(&a));
        aplicar_interruptor(&mut a, Clave::AbrirCon);
        // Caso negativo: sin inscribirse, Configuracion no tiene su pagina.
        assert!(!tiene(&a));
    }

    #[test]
    fn el_buscador_encuentra_en_todas_las_secciones_bajo_su_nombre() {
        let t = textos();
        let cx = cx(&t);
        let a = Ajustes::default();
        let estado = Estado {
            busqueda: "dias".into(),
            ..Estado::default()
        };
        let filas = filas_actuales(&estado, &a, &cx);
        assert_eq!(filas[0].1.etiqueta, "Captura");
        assert!(filas.iter().any(|(c, _)| *c == Clave::Caducidad));
        let estado = Estado {
            busqueda: "imán".into(),
            ..Estado::default()
        };
        let filas = filas_actuales(&estado, &a, &cx);
        assert!(filas.iter().any(|(c, _)| *c == Clave::ImanActivo));
        // Caso negativo: lo que no esta en ningun sitio no da nada.
        let estado = Estado {
            busqueda: "zzzqx".into(),
            ..Estado::default()
        };
        assert!(filas_actuales(&estado, &a, &cx).is_empty());
    }

    /// **Ajustes › Asistente, ordenado** (17-nov-2026, Android 597ac3c5):
    /// arriba quien contesta en dos tarjetas grandes (Claude y DeepSeek),
    /// luego el agente, las herramientas y lo avanzado; los mismos ajustes de
    /// antes, todos a mano y en el buscador; y elegir una tarjeta cambia
    /// `[asistente] motor`.
    #[test]
    fn el_asistente_en_grupos_con_quien_contesta_en_dos_tarjetas() {
        use pindesk_ia::nube::Proveedor;
        let t = textos();
        let cx = cx(&t);
        let mut a = Ajustes::default();
        let filas = filas_de_seccion(Seccion::Asistente, &a, &cx);
        let grupos: Vec<&str> = filas
            .iter()
            .filter(|(c, _)| *c == Clave::Grupo)
            .map(|(_, f)| f.etiqueta.as_str())
            .collect();
        let pos = |k: &str| {
            grupos
                .iter()
                .position(|g| *g == t.t(k))
                .unwrap_or(usize::MAX)
        };
        assert_eq!(pos("ajustes2-g-quien-contesta"), 0, "{grupos:?}");
        assert!(pos("ajustes2-g-agente") < pos("ajustes2-g-asistente-herramientas"));
        assert!(pos("ajustes2-g-asistente-herramientas") < pos("ajustes2-g-asistente-avanzado"));
        assert!(pos("ajustes2-g-asistente-avanzado") < pos("ajustes2-g-conexiones"));
        // Las dos tarjetas, justo debajo del primer grupo.
        let (c, f) = &filas[1];
        assert_eq!(*c, Clave::AsistenteMotor);
        let Control::Tarjetas { opciones, elegida } = &f.control else {
            panic!("{:?}", f.control);
        };
        assert_eq!(opciones.len(), 2);
        assert_eq!(opciones[0].titulo, "Claude");
        assert_eq!(opciones[1].titulo, "DeepSeek");
        assert!(opciones.iter().all(|o| !o.detalle.is_empty()));
        assert_eq!(
            crate::asistente::nube::OPCIONES[*elegida],
            crate::asistente::nube::eleccion(&a.asistente)
        );
        // Todos los ajustes de antes siguen, una vez cada uno.
        for clave in [
            Clave::AsistenteMotor,
            Clave::AsistenteCalidad,
            Clave::AsistentePensar,
            Clave::AsistenteDocsNube,
            Clave::AsistenteRevisarVoz,
            Clave::AsistenteProbarAgente,
            Clave::AgenteEncendido,
            Clave::AgenteVoz,
            Clave::AgenteManejar,
            Clave::AgenteVozEnVivo,
            Clave::Navegar,
            Clave::ClaveNube(0),
            Clave::ClaveNube(1),
            Clave::ClaveNube(CLAVE_JEV),
            Clave::ClaveNube(CLAVE_SONIOX),
            Clave::JevFuncion(0),
        ] {
            assert_eq!(
                filas.iter().filter(|(c, _)| *c == clave).count(),
                1,
                "{clave:?}"
            );
        }
        // La clave del elegido va arriba, con quien contesta; la del otro, en
        // lo avanzado.
        let i_elegido = Proveedor::TODOS
            .iter()
            .position(|p| *p == crate::asistente::nube::eleccion(&a.asistente))
            .unwrap() as u8;
        let fila_de = |c: Clave| filas.iter().position(|(x, _)| *x == c).unwrap();
        assert!(fila_de(Clave::ClaveNube(i_elegido)) < fila_de(Clave::AgenteEncendido));
        assert!(fila_de(Clave::ClaveNube(1 - i_elegido)) > fila_de(Clave::AsistenteRevisarVoz));
        // El buscador las encuentra, con las tarjetas.
        for (busqueda, clave) in [
            ("deepseek", Clave::AsistenteMotor),
            ("calidad", Clave::AsistenteCalidad),
            ("pensar", Clave::AsistentePensar),
        ] {
            let estado = Estado {
                busqueda: busqueda.into(),
                ..Estado::default()
            };
            assert!(
                filas_actuales(&estado, &a, &cx)
                    .iter()
                    .any(|(c, _)| *c == clave),
                "{busqueda}"
            );
        }
        // Elegir la segunda tarjeta es DeepSeek; la primera, Claude.
        aplicar_opcion(&mut a, Clave::AsistenteMotor, 1);
        assert_eq!(a.asistente.motor, Proveedor::DeepSeek.id());
        let filas = filas_de_seccion(Seccion::Asistente, &a, &cx);
        assert!(matches!(
            &filas[1].1.control,
            Control::Tarjetas { elegida: 1, .. }
        ));
        aplicar_opcion(&mut a, Clave::AsistenteMotor, 0);
        assert_eq!(a.asistente.motor, Proveedor::Claude.id());
    }

    /// Ajustes → Tareas (18-oct-2026): las palabras de cada urgencia se
    /// cambian en su caja, ponen el punto azul y vuelven a fabrica.
    #[test]
    fn las_palabras_de_cada_urgencia_se_cambian_y_vuelven_a_fabrica() {
        let t = textos();
        let cx = cx(&t);
        let mut a = Ajustes::default();
        let filas = filas_de_seccion(Seccion::Tareas, &a, &cx);
        // El grupo y una fila por urgencia; luego los avisos (Android
        // `e1d5905a`): su grupo, el nivel, los 8 previos, «No molestar» y
        // el sonido.
        assert_eq!(
            filas.len(),
            3 + 12,
            "{:?}",
            filas.iter().map(|f| &f.1.etiqueta).collect::<Vec<_>>()
        );
        assert_eq!(filas[1].1.etiqueta, "Urgente");
        assert_eq!(filas[2].1.etiqueta, "Muy urgente");
        assert!(
            filas[1].1.ayuda.contains("prioridad alta"),
            "{}",
            filas[1].1.ayuda
        );
        assert!(!filas[1].1.cambiado && !filas[2].1.cambiado);
        assert!(palabras_para_editar(&a, Clave::PalabrasUrgencia(1)).contains("!!"));
        poner_palabras_escritas(
            &mut a,
            Clave::PalabrasUrgencia(0),
            "pronto, Pronto,, ya mismo\n",
        );
        assert_eq!(
            a.tareas.urgente,
            ["pronto", "ya mismo"],
            "sin repetidas ni vacias"
        );
        let filas = filas_de_seccion(Seccion::Tareas, &a, &cx);
        assert!(filas[1].1.cambiado);
        assert!(!filas[2].1.cambiado, "caso negativo: muy urgente no cambio");
        // Sin ninguna: valido («todo normal») y se dice.
        poner_palabras_escritas(&mut a, Clave::PalabrasUrgencia(1), " ");
        assert!(a.tareas.muy_urgente.is_empty());
        let filas = filas_de_seccion(Seccion::Tareas, &a, &cx);
        assert_eq!(filas[2].1.ayuda, t.t("ajustes2-urgencia-ninguna"));
        restablecer_seccion(Seccion::Tareas, &mut a, &cx);
        assert_eq!(a.tareas, pindesk_store::ajustes::Tareas::default());
    }

    #[test]
    fn los_avisos_de_las_tareas_se_eligen_y_vuelven_a_fabrica() {
        let t = textos();
        let cx = cx(&t);
        let mut a = Ajustes::default();
        aplicar_opcion(&mut a, Clave::AvisoNivel, 2);
        assert_eq!(a.avisos.nivel(), pindesk_frase::avisos::Nivel::Escalonado);
        // El de 1 h (sitio 4 de OPCIONES) se quita; el de 5 min (7) se pone.
        aplicar_interruptor(&mut a, Clave::AvisoAntes(4));
        aplicar_interruptor(&mut a, Clave::AvisoAntes(7));
        assert_eq!(a.avisos.antes(), [240, 30, 15, 5]);
        let filas = filas_de_seccion(Seccion::Tareas, &a, &cx);
        let fila = |c: Clave| filas.iter().find(|(x, _)| *x == c).map(|x| &x.1).unwrap();
        assert!(fila(Clave::AvisoNivel).cambiado);
        assert!(matches!(
            fila(Clave::AvisoAntes(7)).control,
            Control::Interruptor(true)
        ));
        assert!(matches!(
            fila(Clave::AvisoAntes(4)).control,
            Control::Interruptor(false)
        ));
        // Caso negativo: lo que no se toco sigue de fabrica.
        assert!(!fila(Clave::AvisoSonido).cambiado);
        restablecer_seccion(Seccion::Tareas, &mut a, &cx);
        assert_eq!(a.avisos.nivel(), pindesk_frase::avisos::Nivel::Tarjeta);
        assert_eq!(a.avisos.antes(), [240, 60, 30, 15]);
    }

    #[test]
    fn las_palabras_de_una_herramienta_se_cambian_y_vuelven_a_fabrica() {
        let t = textos();
        let cx = cx(&t);
        let mut a = Ajustes::default();
        let filas = filas_de_seccion(Seccion::Pinear, &a, &cx);
        // Una fila por herramienta y la de fabrica, sin punto azul.
        assert_eq!(
            filas
                .iter()
                .filter(|(c, _)| matches!(c, Clave::PalabrasDe(_)))
                .count(),
            pindesk_pin::magia::MiniApp::TODAS.len()
        );
        let (_, reloj) = &filas[1];
        assert_eq!(reloj.etiqueta, "Temporizador");
        assert!(reloj.ayuda.contains("pomodoro"), "{}", reloj.ayuda);
        // La caja se abre con las de ahora.
        assert!(palabras_para_editar(&a, Clave::PalabrasDe(0)).contains("time"));
        // Cambiar: punto azul, y lo guardado es el formato del movil.
        poner_palabras_escritas(&mut a, Clave::PalabrasDe(0), "Reloj, pomodoro");
        assert_eq!(
            a.pinear.guardadas().map(|g| g.contains("reloj=TIMER")),
            Some(true)
        );
        let filas = filas_de_seccion(Seccion::Pinear, &a, &cx);
        assert!(filas[1].1.cambiado);
        assert!(
            !filas[2].1.cambiado,
            "caso negativo: el cronometro no cambio"
        );
        // Restablecer esa fila deja TODO de fabrica, no una copia.
        restablecer(Clave::PalabrasDe(0), &mut a);
        assert_eq!(a.pinear, pindesk_store::ajustes::Pinear::default());
        // Sin ninguna palabra es una respuesta valida y distinta de fabrica.
        poner_palabras_escritas(&mut a, Clave::PalabrasDe(6), "");
        let mias = pindesk_pin::magia::leer(a.pinear.guardadas());
        assert_eq!(
            pindesk_pin::magia::detectar("ruleta", &mias),
            None,
            "la ruleta se quedo sin palabras"
        );
        restablecer_seccion(Seccion::Pinear, &mut a, &cx);
        assert_eq!(a.pinear.guardadas(), None);
        // Y el buscador las encuentra por su palabra.
        let estado = Estado {
            busqueda: "pomodoro".into(),
            ..Estado::default()
        };
        assert!(
            filas_actuales(&estado, &a, &cx)
                .iter()
                .any(|(c, _)| *c == Clave::PalabrasDe(0))
        );
    }

    #[test]
    fn al_abrir_solo_los_pines_de_un_grupo_esta_en_pinear_encendido_y_se_alterna() {
        let t = textos();
        let cx = cx(&t);
        let mut a = Ajustes::default();
        let filas = filas_de_seccion(Seccion::Pinear, &a, &cx);
        let (_, fila) = filas
            .iter()
            .find(|(c, _)| *c == Clave::PinesAlAbrir)
            .expect("la fila de los pines al abrir");
        assert!(matches!(fila.control, Control::Interruptor(true)));
        assert!(!fila.cambiado);
        aplicar_interruptor(&mut a, Clave::PinesAlAbrir);
        assert!(!a.pines_al_abrir_solo_grupos);
        assert!(distinto_de_fabrica(Clave::PinesAlAbrir, &a));
        restablecer(Clave::PinesAlAbrir, &mut a);
        assert!(
            a.pines_al_abrir_solo_grupos,
            "de fabrica, solo los de un grupo"
        );
    }

    #[test]
    fn deshacer_vuelve_paso_a_paso_y_lo_que_no_cambia_no_cuenta() {
        let mut c = Copia {
            a: Ajustes::default(),
            historial: Vec::new(),
        };
        c.cambiar(|a| aplicar_numero(a, Clave::GifRitmo, 20));
        c.cambiar(|a| aplicar_opcion(a, Clave::Aspecto, 0));
        // Caso negativo: un cambio que no cambia nada no deja paso.
        c.cambiar(|a| aplicar_numero(a, Clave::GifRitmo, 20));
        assert_eq!(c.historial.len(), 2);
        assert!(c.deshacer());
        assert!(!c.a.tema_cosmos && c.a.gif.por_segundo == 20);
        assert!(c.deshacer());
        assert_eq!(c.a, Ajustes::default());
        assert!(!c.deshacer());
    }

    /// **Muestras de la ventana**, a PNG: Captura con cambios, la caja de
    /// anadir con foco, la busqueda, la grabacion de un atajo y Avanzado. Se
    /// dejan en `PINDESK_MUESTRAS` (o la carpeta temporal). Fuera de
    /// pantalla: no abre nada en el escritorio.
    #[test]
    #[ignore = "necesita GPU; se mira la imagen a mano"]
    fn muestras_de_la_ventana() {
        // Cuenta enseña la cuenta: una inventada, nunca la de este equipo.
        pindesk_cuenta::ficticia_para_muestras(MUESTRA_NOMBRE, MUESTRA_CORREO);
        let t = textos();
        let cx = cx(&t);
        let mut a = Ajustes::default();
        aplicar_numero(&mut a, Clave::GifRitmo, 15);
        aplicar_numero(&mut a, Clave::Caducidad, 14);
        anadir_ignorado(&mut a, "KeePassXC.exe");
        anadir_ignorado(&mut a, "BancaBCP.exe");
        a.regiones.push(pindesk_store::regiones::Region {
            nombre: "Panel de la derecha".into(),
            x: 1520,
            y: 80,
            ancho: 400,
            alto: 900,
            atajo: Some("Ctrl+Alt+1".into()),
        });
        poner_atajo(
            &mut a,
            Clave::Comando(Comando::Pinear),
            Some("Ctrl+Alt+X".parse().unwrap()),
        );
        let d = pindesk_capture::Dispositivo::nuevo().expect("GPU");
        let motor = pindesk_render::MotorRender::nuevo(d.d3d()).expect("motor");
        let destino = pindesk_render::fuera_de_pantalla::FueraDePantalla::nuevo(
            &motor,
            d.d3d(),
            ANCHO as u32,
            ALTO as u32,
        )
        .expect("textura");
        let dir = std::env::var_os("PINDESK_MUESTRAS")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        std::fs::create_dir_all(&dir).expect("carpeta");
        let casos = [
            (
                "captura",
                Estado {
                    seccion: 1,
                    ..Estado::default()
                },
                Some(Golpe::Seccion(2)),
            ),
            (
                "captura-abajo",
                Estado {
                    seccion: 1,
                    desplazamiento: 9_999,
                    foco: Foco::Entrada(0),
                    entrada: "notepad".into(),
                    ..Estado::default()
                },
                None,
            ),
            (
                "busqueda",
                Estado {
                    busqueda: "segundos".into(),
                    foco: Foco::Buscador,
                    ..Estado::default()
                },
                None,
            ),
            (
                "atajos",
                Estado {
                    seccion: 7,
                    capturando: Some(3),
                    ..Estado::default()
                },
                None,
            ),
            (
                "avanzado",
                Estado {
                    seccion: 11,
                    ..Estado::default()
                },
                None,
            ),
            (
                "apps",
                Estado {
                    seccion: 9,
                    ..Estado::default()
                },
                None,
            ),
            (
                "asistente",
                Estado {
                    seccion: 6,
                    ..Estado::default()
                },
                None,
            ),
            (
                "pinear",
                Estado {
                    seccion: 2,
                    foco: Foco::Entrada(0),
                    entrada: "reloj, pomodoro".into(),
                    ..Estado::default()
                },
                None,
            ),
        ];
        for (nombre, estado, resaltado) in casos {
            let mut estado = estado;
            let medir =
                |texto: &str, tam: f32, ancho: f32| motor.medir_texto_ajustado(texto, tam, ancho);
            let filas = filas_medidas(&estado, &a, &cx, contenido(ANCHO, ALTO), 1.0, &medir);
            if let Foco::Entrada(_) = estado.foco {
                let i = filas
                    .iter()
                    .position(|(c, _)| *c == Clave::AnadirIgnorado || *c == Clave::PalabrasDe(0))
                    .unwrap();
                estado.foco = Foco::Entrada(i);
            }
            let solo: Vec<Fila> = filas.iter().map(|(_, f)| f.clone()).collect();
            estado.desplazamiento =
                limitar_desplazamiento(estado.desplazamiento, &solo, contenido(ANCHO, ALTO));
            let mut cajas = Cajas::default();
            cajas.traer(&estado);
            let cabecera = cabecera_de(&estado, &filas, MEDIDAS, &t, &medir);
            let vista = Vista {
                ancho: ANCHO,
                alto: ALTO,
                filas: &filas,
                cabecera: &cabecera,
                estado: &estado,
                cajas: &cajas,
                resaltado,
                hay_deshacer: true,
            };
            motor
                .dibujar(&destino.destino, |p| dibujar(p, 1.0, &vista, &t))
                .expect("pinta");
            let (w, h, pixeles) = destino.leer_rgba().expect("lee");
            assert!(pixeles.chunks(4).filter(|px| px[3] > 0).count() > 1000);
            let png = pindesk_codec::codificar_png(&pindesk_codec::ImagenRgba {
                ancho: w,
                alto: h,
                pixeles,
            })
            .expect("png");
            std::fs::write(dir.join(format!("ajustes2-{nombre}.png")), png).expect("escribe");
        }
    }

    /// Unas automatizaciones de ejemplo, leidas por el mismo camino que el
    /// fichero de verdad (una de otro aparato y una rota incluidas).
    fn automatizaciones_de_ejemplo() -> Vec<crate::automatizaciones::Resumen> {
        let json = r#"{"version":1,"automatizaciones":[
            {"id":"a1","nombre":"Capturas a la obra con OCR","activa":true,"aparato":"PC01",
             "disparador":{"tipo":"al_capturar"},
             "pasos":[{"tipo":"accion","herramienta":"escribir_en_chat","args":{"texto":"Captura {hora}"},"proyecto":"Obra","imagenes":["{captura}"]},
                      {"tipo":"asistente","pedido":"Hazle OCR a la captura"}]},
            {"id":"a2","nombre":"Resumen de pendientes","activa":true,"aparato":"PC01",
             "disparador":{"tipo":"a_la_hora","hora":"08:00","dias":[1,2,3,4,5]},
             "pasos":[{"tipo":"asistente","pedido":"Resume mis tareas pendientes"}]},
            {"id":"a3","nombre":"Lo del móvil al Inbox","activa":false,"aparato":"PC01",
             "disparador":{"tipo":"al_sincronizar"},
             "pasos":[{"tipo":"accion","herramienta":"anadir_tarea","args":{"texto":"Revisar lo que llegó: {sincro}"}}]},
            {"id":"a4","nombre":"Informe semanal","activa":true,"aparato":"PC01",
             "disparador":{"tipo":"a_mano"},
             "pasos":[{"tipo":"asistente","pedido":"Haz un resumen de la semana"}]},
            {"id":"a5","nombre":"Recordar fotos","activa":true,"aparato":"TEL9",
             "disparador":{"tipo":"a_la_hora","hora":"19:30"},
             "pasos":[{"tipo":"asistente","pedido":"¿Subí las fotos de hoy?"}]},
            {"id":"a6","nombre":"De una versión nueva","disparador":{"tipo":"al_llegar_correo"},"pasos":[]}
        ]}"#;
        let l = crate::automatizaciones::Lista::de_json(json).unwrap();
        crate::automatizaciones::resumenes(&l, "PC01")
    }

    #[test]
    fn las_automatizaciones_salen_en_el_asistente_con_su_interruptor_y_su_aspa() {
        let t = textos();
        let a = Ajustes::default();
        // Sin ninguna, una fila que dice como pedirlas.
        let filas = filas_de_seccion(Seccion::Asistente, &a, &cx(&t));
        let (c, f) = filas.last().unwrap();
        assert_eq!(*c, Clave::SinAutomatizaciones);
        assert!(f.ayuda.contains("cada vez que capture"), "{}", f.ayuda);
        let mut cx = cx(&t);
        cx.automatizaciones = automatizaciones_de_ejemplo();
        let filas = filas_de_seccion(Seccion::Asistente, &a, &cx);
        let autos: Vec<&(Clave, Fila)> = filas
            .iter()
            .filter(|(c, _)| matches!(c, Clave::Automatizacion(_)))
            .collect();
        assert_eq!(autos.len(), 6);
        assert!(autos.iter().all(|(_, f)| f.quitar && !f.cambiado));
        assert_eq!(autos[0].1.control, Control::Interruptor(true));
        assert_eq!(autos[2].1.control, Control::Interruptor(false));
        assert!(
            autos[1]
                .1
                .ayuda
                .starts_with("lun, mar, mié, jue, vie a las 08:00"),
            "{}",
            autos[1].1.ayuda
        );
        assert!(
            autos[4].1.ayuda.contains("corre en TEL9"),
            "{}",
            autos[4].1.ayuda
        );
        // Caso negativo: la rota no se enciende, dice por que.
        assert_eq!(autos[5].1.control, Control::Nada);
        assert!(
            autos[5].1.ayuda.starts_with("No se entiende"),
            "{}",
            autos[5].1.ayuda
        );
        // Solo la «a mano» de aqui tiene «Correr ahora».
        let correr: Vec<_> = filas
            .iter()
            .filter(|(c, _)| matches!(c, Clave::CorrerAutomatizacion(_)))
            .collect();
        assert_eq!(correr.len(), 1);
        assert_eq!(correr[0].0, Clave::CorrerAutomatizacion(3));
        // No son ajustes: restablecer no las toca.
        assert!(!Clave::Automatizacion(0).restablecible());
    }

    /// **La lista de automatizaciones, pintada a PNG** (`PINDESK_MUESTRAS`).
    #[test]
    #[ignore = "necesita GPU; se mira la imagen a mano"]
    fn muestra_de_las_automatizaciones() {
        pindesk_cuenta::ficticia_para_muestras(MUESTRA_NOMBRE, MUESTRA_CORREO);
        let t = textos();
        let mut cx = cx(&t);
        cx.automatizaciones = automatizaciones_de_ejemplo();
        let a = Ajustes::default();
        let d = pindesk_capture::Dispositivo::nuevo().expect("GPU");
        let motor = pindesk_render::MotorRender::nuevo(d.d3d()).expect("motor");
        let destino = pindesk_render::fuera_de_pantalla::FueraDePantalla::nuevo(
            &motor,
            d.d3d(),
            ANCHO as u32,
            ALTO as u32,
        )
        .expect("textura");
        let dir = std::env::var_os("PINDESK_MUESTRAS")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        std::fs::create_dir_all(&dir).expect("carpeta");
        let mut estado = Estado {
            seccion: SECCIONES
                .iter()
                .position(|s| *s == Seccion::Asistente)
                .unwrap(),
            desplazamiento: 9_999,
            ..Estado::default()
        };
        let medir =
            |texto: &str, tam: f32, ancho: f32| motor.medir_texto_ajustado(texto, tam, ancho);
        let filas = filas_medidas(&estado, &a, &cx, contenido(ANCHO, ALTO), 1.0, &medir);
        let solo: Vec<Fila> = filas.iter().map(|(_, f)| f.clone()).collect();
        estado.desplazamiento =
            limitar_desplazamiento(estado.desplazamiento, &solo, contenido(ANCHO, ALTO));
        let mut cajas = Cajas::default();
        cajas.traer(&estado);
        let cabecera = cabecera_de(&estado, &filas, MEDIDAS, &t, &medir);
        let vista = Vista {
            ancho: ANCHO,
            alto: ALTO,
            filas: &filas,
            cabecera: &cabecera,
            estado: &estado,
            cajas: &cajas,
            resaltado: None,
            hay_deshacer: false,
        };
        motor
            .dibujar(&destino.destino, |p| dibujar(p, 1.0, &vista, &t))
            .expect("pinta");
        let (w, h, pixeles) = destino.leer_rgba().expect("lee");
        let png = pindesk_codec::codificar_png(&pindesk_codec::ImagenRgba {
            ancho: w,
            alto: h,
            pixeles,
        })
        .expect("png");
        std::fs::write(dir.join("ajustes2-automatizaciones.png"), png).expect("escribe");
    }
}
