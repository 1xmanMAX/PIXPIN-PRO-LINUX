//! PinDesk — punto de entrada.
//!
//! PixPin es marca de DepthPixel. Este proyecto es una implementacion
//! personal e independiente.
//!
//! El orden de arranque no es arbitrario:
//!
//! 1. Instancia unica primero, para no hacer trabajo que habra que deshacer.
//! 2. Rutas, porque el registro a fichero necesita saber donde escribir.
//! 3. Registro a fichero, antes de leer los ajustes: con
//!    `#![windows_subsystem = "windows"]` no hay stderr, asi que si el
//!    usuario edito `pindesk.toml` a mano y se equivoco, el fallo tiene
//!    que quedar escrito en algun sitio en vez de perderse en silencio.
//! 4. Ajustes.
//! 5. Arranque con Windows, que solo depende de los ajustes.
//! 6. Idioma, antes de crear nada que muestre texto.
//! 7. Ventana, bandeja y atajos.
//! 8. Bucle, que duerme hasta que pasa algo.
//!
//! Todo el cuerpo vive en [`arrancar`], que devuelve `Result`. `main` solo
//! llama a `arrancar` y, si falla, ademas de dejar constancia en el
//! registro (si ya se pudo abrir) muestra un cuadro de error: es el unico
//! canal que le queda a esta aplicacion sin consola para avisar al usuario
//! de un fallo de arranque que ocurrio antes de tener bandeja con la que
//! decirlo. El catalogo de idiomas puede no estar cargado todavia cuando
//! esto pasa, asi que el mensaje puede salir sin traducir; es aceptable,
//! mejor eso que un fallo mudo.
//!
//! El guardia del registro (`WorkerGuard`) lo posee `main`, no `arrancar`:
//! `arrancar` recibe un `&mut Option<WorkerGuard>` y lo rellena en cuanto
//! sabe donde escribir. Si el guardia viviera dentro de `arrancar`, se
//! soltaria (cerrando el hilo de escritura no bloqueante) al salir con
//! `Err`, *antes* de que `main` pudiera registrar el error -- ese fue
//! exactamente el fallo que la re-revision encontro ejecutando el
//! programa con un `pindesk.toml` corrupto: el `tracing::error!` de
//! `main` se ejecutaba, pero el escritor ya estaba cerrado y la linea
//! nunca llegaba al fichero.

// Sin consola: es una aplicacion de bandeja, no una herramienta de linea de
// comandos. Sin esto se abriria una ventana negra al arrancar.
#![windows_subsystem = "windows"]
// Este ejecutable no esta en la lista de crates auditados para `unsafe` del
// documento maestro (esa es `pindesk-shell`, la unica que habla con Win32 de
// forma revisada). Sin este `forbid`, añadir una dependencia como `windows`
// aqui -- como paso por error en la revision anterior, para un unico
// `MessageBoxW` que ya se movio a `pindesk-shell::dialogo` -- crearia
// `unsafe` sin auditar por omision, no por decision, y ningun test de capas
// lo detectaria porque esas pruebas ignoran los crates externos. Este
// atributo es la unica guarda que lo habria detectado.
#![forbid(unsafe_code)]
// La fontaneria de ventanas de la app pasa muchas piezas y cierres con tipos
// largos de una sola vez (pintar, imprimir, exportar...): nombrar cada uno no
// lo aclara. En las librerias si se nombran.
#![allow(clippy::type_complexity, clippy::too_many_arguments)]
// `!(x > 0.0)` rechaza tambien los NaN, a proposito.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

mod abrir_con;
/// Lo tocado y lo compartido de fuera: de paso o con su hoja (Android 0.254).
mod abrir_de_paso;
/// Cuanto tarda en abrirse lo tocado de fuera, al registro.
mod medir_apertura;
// El aspecto de toda la app (dia o noche, Cosmos, Aurora, el color del tema).
mod apariencia;
// Ajustes → Cuenta (docs/licencias.md).
mod abrir_hoja;
mod abrir_imagen;
/// El agente en todas las pantallas: la barra flotante (Android 0.216).
mod agente_global;
mod ajustes_cuenta;
/// Ajustes › Voz › la llamada con IA (Android 0.209–0.216).
mod ajustes_voz;
/// Un visor cuyo archivo cambia en el disco se vuelve a abrir con lo nuevo.
mod al_dia_del_visor;
mod al_frente;
mod aligerar;
/// `Ctrl` + arrastrar el fichero original fuera de los visores.
mod arrastrar_original;
mod croquis3d;
mod ejemplos;
mod globo_pista;
mod guardar_de_paso;
mod marcas_web;
mod marco_imprimir;
mod marcos_doc;
// El asistente local del chat (modelo pequeno con llama.cpp, `pindesk-ia`).
mod anotado_del_adjunto;
mod anotador_al_chat;
mod asistente;
mod audio;
/// Las automatizaciones del asistente y el asistente sin abrir el chat
/// (`p ia` de Flow), 13-oct.
mod automatizaciones;
mod avisos_de_tareas;
// La bandeja temporal: el estante de lo que se suelta, se captura o se
// exporta, para jalarlo a otro sitio (12-dic-2026).
mod bandeja_temporal;
/// La pastilla de arriba de lo abierto de paso (como `BarraDePaso` de Android).
mod barra_de_paso;
mod biblioteca_audio;
/// La biblioteca de figuras del lienzo, en el chat «Asistente» para que viaje
/// con los aparatos propios (como las automatizaciones).
mod biblioteca_figuras;
/// El boton ☀/☾ redondo de las cabeceras, como el del movil.
mod boton_dia_noche;
mod buscador;
mod buscar_todo;
mod cabecera;
mod caducidad_capturas;
mod caja_dibujo;
/// El componente de escribir de toda la app: el cursor de la caja del chat
/// y la caja de una linea (buscar, renombrar, codigos) hecha con el.
mod caja_texto;
mod capa;
mod captura2;
/// Un ZIP del chat como mini carpeta (Android 0.236).
mod carpeta_zip;
mod centro_bandeja;
mod cielo;
/// La pegatina de comentario con su minichat, igual en todos los visores.
mod comentarios;
mod compartir;
mod con_clave;
mod conversacion;
mod cuenta_atras;
/// Lo que se abre desde Flow Launcher (`--desde-flow`).
mod desde_flow;
mod dialogo_pintado;
mod diapositivas;
mod dibujo;
mod dispositivo_perdido;
mod editor;
/// El selector del papel del cuaderno: pauta, tamano, orientacion y color.
mod elegir_papel;
/// Lo que se sabe de Claude, DeepSeek y Jev: los puntitos del chat.
mod estado_ia;
/// La figura vectorial de «Mías» (lo tomado de un PDF), pintada en vectores.
mod figura_vectorial;
/// Las figuras de serie del servidor: descargar, elegir para «Mías» y
/// subir SVG (Android v0.207.0).
mod figuras_del_servidor;
mod fondo_lienzo;
mod foto_anotada;
mod fusionar_paginas;
mod galeria_capturas;
mod gif;
mod grabador;
mod grupos_ventanas;
mod hoja_fecha;
mod hoja_pin;
/// El dibujo del boton «Tomar» de los visores, uno para toda la app.
mod icono_de_tomar;
// La hoja «Función Pro» y la de entrar con la cuenta (docs/licencias.md).
/// La clave de Soniox del usuario: la voz en la nube de alta precision.
mod clave_de_soniox;
/// Los conectores (servidores MCP) del agente (Android `751dab1a`).
mod conectores;
mod funciones_del_catalogo;
mod funciones_que_uso;
mod hoja_pro;
mod imagenes_lienzo;
/// Jev de TypeSafe: la clave, los ajustes y cada funcion que lo usa.
mod jev;
// Solo para desarrollar: `PINDESK_INSTANCIA` (ver el modulo).
/// Google Calendar, solo para ver: sus eventos en el horario y en los avisos.
mod calendario_google;
mod en_linea;
mod horario;
mod instancia_de_prueba;
// Las otras apps del usuario: PixAgent, Lectura Veloz y LetraSync Pro
// (Ajustes → Integraciones, docs/integraciones.md).
mod integraciones;
mod lecciones;
mod lector;
mod lector_pdf;
mod lector_pdf_proyecto;
/// Los lectores como un pin: su ventana y su barra de fuera.
mod lector_pin;
mod lector_tinta;
/// Lectura Veloz, la app de lectura rapida: ida y vuelta (27-oct).
mod lectura_veloz;
mod leer_en_voz;
mod letras_que_viajan;
mod lista_del_icono;
mod llamada;
/// La llamada con IA: contestar es querer algo (Android v0.206.0).
mod llamada_con_ia;
mod marco_de_la_tinta;
mod medir_fotogramas;
mod menu_rapido;
mod mini_panel;
mod miniaturas;
mod navegacion;
// «Navegar» (Android 0.221-0.222): el navegador del agente.
mod navegar;
mod notas_md;
/// Lo que dicen las notificaciones de Windows con botones (15-oct).
mod notificaciones;
// La linea de ordenes y los enlaces `pixpin://` (15-oct-2026).
/// La miniatura y la version de un Revit sin abrirlo (9-nov-2026).
mod ficha_revit;
mod modelo_bim;
/// Las muestras de las capturas de la Store que no tenian prueba propia.
#[cfg(test)]
mod muestras_tienda;
mod ocr_de_escaneados;
mod ocr_motor;
/// Los Word y PowerPoint de antes, convertidos para el visor propio (20-oct).
mod office_convertido;
mod orden;
mod oscuro;
mod overlay;
mod panel_dibujo;
mod pdf_del_proyecto;
mod pdf_en_chat;
mod pedidos;
mod pedir_clave;
mod pegar_en_flow;
mod piezas_favoritas;
mod pila_capturas;
mod pila_lienzo;
mod pin_office;
mod pin_vivo;
mod pines;
mod por_que_se_cerro;
mod puerta_de_flow;
mod revit_del_modelo;
// «Enviar a PixAgent»: su protocolo en `pindesk_pixagent`, aqui las ventanas.
/// El estilo «Aurora» en las paginas de WebView2 (visor de HTML, notas).
mod aurora_web;
mod pixagent;
mod plano_cad;
/// Privacidad y datos: lo que sale del PC y adonde, y reportar lo que
/// escribe la IA (1-nov-2026, lo del movil para las tiendas).
mod predeterminada;
mod privacidad;
mod pronunciar;
mod recibir;
mod recibir_de_windows;
mod recordatorios;
mod renombrar_doc;
// El replanteo y el levantamiento en campo (Android 0.238).
mod replanteo;
mod reproductor;
mod salida;
mod salto_por_enlace;
mod satelite;
mod scroll;
mod sincronizar;
mod tareas;
mod tarjeta_de_aviso;
mod teleprompter;
mod tema_cosmos;
mod timbre;
mod timeline;
mod turno_pesado;
mod v2;
mod va_lento;
mod ventana_ajustes;
mod ventana_chat;
mod ventana_editor;
mod ventanita;
mod visor;
mod visor_html;
// Cronogramas y presupuestos de obra en el visor de paginas (Android v0.181.0).
mod visor_obra;
mod vista_rapida;
// Las hojas de Excel (.xlsx) como pin (10-oct-2026).
/// El motor de voz unico, de gama alta o baja (Android `45d9962e`).
mod motor_de_voz;
mod visor_hoja;
mod voz;
mod voz_en_chat;
/// Con que se escucha en vivo una reunion (`[voz] en_vivo`): lo de
/// siempre o Vosk (1-nov-2026).
mod voz_en_vivo;
/// El motor de pasar a texto (`[voz] motor`): Whisper o Qwen3-ASR (25-oct).
mod voz_motor;
mod zona_al_chat;

use anyhow::{Context, Result};
use overlay::{AccionFinal, ModoConfirmacion, Recursos, TextosBarra, ejecutar_overlay};
use pindesk_nivel::{Nivel, Preferencia};
use pindesk_shell::{
    Bandeja, BotonGesto, Continuar, EtiquetasMenu, Evento, VentanaMensajes,
    adquirir_instancia_unica, arranque, atajos, entorno,
};
use pindesk_store::ajustes::PreferenciaNivel;
use pindesk_store::{Almacen, Catalogo, Ubicacion, ajustes, comandos, idioma, rutas};
use pindesk_ui::FormatoColorLupa;
use pines::Pines;

/// El identificador del «Editor» de la bandeja (tarea 11, el hito).
///
/// Ni pasa por `comandos::CATALOGO` (no tiene atajo, ni traduccion todavia:
/// es lo minimo para poder probar el editor a mano) ni cae en el rango de
/// las regiones guardadas (que empieza en `pindesk_store::regiones::PRIMER_ID`,
/// 1000): un hueco propio evita chocar con cualquiera de los dos.
///
/// **Este comentario se olvidaba de un tercero, y salio caro.** Los grupos
/// ocultos ocupaban «todo lo que pase de 200» sin tope, asi que el 900 caia
/// dentro y cada clic en «Editor» se convertia en «muestra el grupo 700».
/// No fallaba nada y no avisaba nadie: el editor era inalcanzable desde la
/// bandeja y su brazo en el bucle nunca llego a ejecutarse. Ahora el tramo
/// de los grupos tiene tope y la guarda de abajo lo comprueba al compilar.
const ID_VENTANA_EDITOR: u32 = 900;

/// Que el identificador del editor quede fuera del tramo de los grupos
/// ocultos no puede depender de que alguien se acuerde: si algun dia se
/// mueve cualquiera de los dos numeros, esto no compila. Una guarda en
/// tiempo de compilacion, no una prueba, porque el coste es cero y el aviso
/// llega antes.
const _: () = assert!(
    ID_VENTANA_EDITOR >= pindesk_shell::ventana::ID_MENU_GRUPO_TOPE,
    "el identificador del Editor cae dentro del tramo de los grupos ocultos: \
     el menu lo convertiria en MostrarGrupo y el editor no se abriria"
);

// El 901 era el del universo, que se quito (3-oct-2026, como en el movil).
/// «Abrir documento…»: el visor de Word, libros y paginas (tanda 2).
const ID_ABRIR_DOCUMENTO: u32 = 902;
/// «Grupos de ventanas…» (H9): guardar y reabrir lienzos, lectores y notas
/// con su sitio. Sin atajo: en el movil tambien es una entrada de menu.
const ID_GRUPOS_VENTANAS: u32 = 903;
/// «Galeria de capturas…» (2-oct): todas las capturas guardadas.
const ID_GALERIA_CAPTURAS: u32 = 904;
/// «Lecciones…» y «Nueva leccion…» (3-oct): las lecciones aprendidas, con
/// acceso facil desde fuera del chat, como el atajo del icono en el movil.
const ID_LECCIONES: u32 = 905;
const ID_LECCION_NUEVA: u32 = 906;
/// «Tareas…» (3-oct): las listas de tareas de todos los chats juntas.
const ID_TAREAS: u32 = 907;
/// «Timeline…» (5-oct): lo que pasa en el dia, minuto a minuto, con la voz,
/// a mano o con fotos; las ultimas 24 horas y el archivo por calendario.
const ID_TIMELINE: u32 = 908;
/// «Horario de clases…» y «Nota de voz para la próxima clase» (17-oct): el
/// horario que llama por telefono antes de cada clase (`horario.rs`).
const ID_HORARIO: u32 = 909;
const ID_HORARIO_GRABAR: u32 = 910;
/// La zona de las capturas de una clase que se graba (24-oct-2026): no sale
/// en ningun menu; la pide la barra de grabar con `pedir_ventana_principal`
/// y abre la captura de siempre en `ModoConfirmacion::ZonaGrabacion`.
const ID_ZONA_DE_LA_CLASE: u32 = 911;
/// «Figuras…» (25-oct-2026): la ventana de las figuras guardadas, con su
/// previsualizador.
const ID_FIGURAS: u32 = 912;
/// Una clase o reunion empezo o dejo de grabarse (27-oct-2026): no sale en
/// ningun menu; lo manda la barra de grabar para que el icono de la bandeja
/// diga «Grabando…» mientras tanto (la barra sigue aunque PinDesk no este
/// delante).
const ID_CLASE_EN_MARCHA: u32 = 913;
/// «Llamar a la IA…» (11-nov-2026, Android v0.206.0): la llamada con IA sin
/// esperar a un recordatorio (`llamada_con_ia`).
const ID_LLAMADA_IA: u32 = 914;
/// **Los widgets del movil, como pines** (Android 0.242, `pines::widget`):
/// «Lista de un grupo» (elegir una lista de Tareas y pinearla), «Hoy» y
/// «Próxima clase».
const ID_WIDGET_LISTA: u32 = 915;
const ID_WIDGET_HOY: u32 = 916;
const ID_WIDGET_CLASE: u32 = 917;
/// «Guardar lo abierto como grupo nuevo…» del submenu «Grupos» del icono
/// (6-dic-2026). Los grupos de ese submenu van aparte, de
/// `menu_del_icono::ID_PRIMER_GRUPO` en adelante.
const ID_GUARDAR_GRUPO_NUEVO: u32 = 918;
/// La linea apagada de «Aun no hay grupos»: no se puede elegir, pero una
/// linea con id cero seria una raya.
const ID_SIN_GRUPOS: u32 = 919;
/// **Abrir PinDesk otra vez** (otra copia, desde su icono): la pantalla al
/// abrir de «Funciones que uso» (Android 0.278). «Abrir PinDesk» del menu y
/// del panel es otra cosa: siempre la ventana de PinDesk.
const ID_ABRIR_PINDESK: u32 = 920;
/// **Mientras se graba una clase o reunion**, arriba del clic derecho del
/// icono (Android `fc573ad9`, la notificacion en vivo): traer la barra
/// delante, ★ marcar el momento y terminar y guardar
/// (`ventana_chat::mando_a_la_clase`).
const ID_CLASE_DELANTE: u32 = 921;
const ID_CLASE_MARCAR: u32 = 922;
const ID_CLASE_TERMINAR: u32 = 923;
/// **«Marcar zona» del agente** (Android 0.280, asistente de estudio): no
/// sale en ningun menu; la pide la pildora (`agente_global::zona`) y abre la
/// captura de siempre en `ModoConfirmacion::ZonaGrabacion`, que devuelve el
/// recorte a la pildora en vez de a la clase.
const ID_ZONA_DEL_AGENTE: u32 = 924;

const _: () = assert!(
    ID_ABRIR_PINDESK < ID_CLASE_DELANTE
        && ID_CLASE_TERMINAR < ID_ZONA_DEL_AGENTE
        && ID_ZONA_DEL_AGENTE < pindesk_store::menu_del_icono::ID_PRIMER_GRUPO,
    "los de la bandeja pisan los grupos de trabajo del menu del icono"
);

const _: () = assert!(
    ID_ABRIR_DOCUMENTO >= pindesk_shell::ventana::ID_MENU_GRUPO_TOPE,
    "los identificadores de la bandeja caen dentro del tramo de los grupos ocultos"
);

/// **La funcion del catalogo** de una entrada de la bandeja o de un atajo
/// (docs/licencias.md): la de su comando, o la de las entradas propias de
/// la bandeja. Sin funcion (Ajustes, Salir, el editor...), siempre esta.
fn funcion_del_menu(id: u32) -> Option<&'static str> {
    use pindesk_cuenta::ids;
    if let Some(c) = comandos::Comando::desde_id(id) {
        return funciones_del_catalogo::de_comando(c);
    }
    if pindesk_store::regiones::desde_id(id).is_some() {
        return Some(ids::CAPTURAS);
    }
    match id {
        ID_TIMELINE | ID_LECCIONES | ID_LECCION_NUEVA => Some(ids::LECCIONES),
        ID_GALERIA_CAPTURAS => Some(ids::CAPTURAS),
        ID_TAREAS | ID_WIDGET_LISTA | ID_WIDGET_HOY => Some(ids::TAREAS),
        ID_WIDGET_CLASE => Some(ids::HORARIO),
        ID_FIGURAS => Some(ids::LIENZO),
        ID_HORARIO | ID_HORARIO_GRABAR => Some(ids::HORARIO),
        ID_LLAMADA_IA => Some(ids::ASISTENTE),
        ID_ABRIR_DOCUMENTO => Some(ids::VISORES),
        ID_GRUPOS_VENTANAS | ID_GUARDAR_GRUPO_NUEVO => Some(ids::GRUPOS_VENTANAS),
        _ if pindesk_store::menu_del_icono::grupo_de_id(id).is_some() => Some(ids::GRUPOS_VENTANAS),
        _ => None,
    }
}

/// **Si una entrada de la bandeja (o del panel) se ensena**: la puerta del
/// catalogo y, encima, «Funciones que uso» (Android 0.278; solo interfaz:
/// los atajos de teclado siguen con el catalogo). «Abrir PinDesk» siempre
/// esta (sin chats abre Funciones), y el Timeline mira el suyo.
fn se_ensena_en_menu(id: u32) -> bool {
    use pindesk_store::funciones_que_uso::Funcion;
    let funcion = funcion_del_menu(id);
    if !funciones_del_catalogo::ve(funcion) {
        return false;
    }
    if id == comandos::Comando::AbrirChat.id() {
        return true;
    }
    if id == ID_TIMELINE && !funciones_que_uso::usa(Funcion::Timeline) {
        return false;
    }
    funciones_que_uso::se_ensena(funcion)
}

/// **El menu del clic derecho del icono de la bandeja**, ya traducido y con
/// sus numeros. Que sale y en que orden lo decide
/// `pindesk_store::menu_del_icono` (corto: lo demas esta en el panel del
/// clic izquierdo, en el menu rapido o en la ventana de PinDesk); aqui se le
/// ponen los titulos, el atajo de cada uno a la derecha, los grupos de
/// trabajo (`grupos`: etiqueta y si esta abierto) y los grupos ocultos.
fn entradas_de_bandeja(
    t: impl Fn(&str) -> String,
    estado: pindesk_store::menu_del_icono::Estado,
    atajo: impl Fn(comandos::Comando) -> Option<String>,
    grupos: &[(String, bool)],
    ocultos: &[(u32, String)],
) -> Vec<pindesk_shell::menu_rico::EntradaRica> {
    use pindesk_shell::menu_rico::EntradaRica;
    use pindesk_store::menu_del_icono::{self as m, Destino, Entrada};
    let id_de = |d: Destino| match d {
        Destino::Comando(c) => c.id(),
        Destino::Galeria => ID_GALERIA_CAPTURAS,
        Destino::GruposVentanas => ID_GRUPOS_VENTANAS,
        Destino::GuardarGrupoNuevo => ID_GUARDAR_GRUPO_NUEVO,
        Destino::GrabacionDelante => ID_CLASE_DELANTE,
        Destino::MarcarMomento => ID_CLASE_MARCAR,
        Destino::TerminarGrabacion => ID_CLASE_TERMINAR,
    };
    let estado = m::Estado {
        con_grupos_ocultos: !ocultos.is_empty(),
        con_grupos: !grupos.is_empty(),
        ..estado
    };
    let lista = m::entradas(estado, |d| se_ensena_en_menu(id_de(d)));
    struct Que<'a> {
        t: &'a dyn Fn(&str) -> String,
        atajo: &'a dyn Fn(comandos::Comando) -> Option<String>,
        id_de: &'a dyn Fn(Destino) -> u32,
        grupos: &'a [(String, bool)],
        ocultos: &'a [(u32, String)],
    }
    fn traducir(e: &Entrada, q: &Que) -> Vec<EntradaRica> {
        let Que {
            t,
            atajo,
            id_de,
            grupos,
            ocultos,
        } = *q;
        vec![match e {
            Entrada::Accion { destino, marcada } => {
                let mut texto = t(m::clave_titulo(*destino));
                // La galeria lleva el atajo que la abre buscando.
                let de = match destino {
                    Destino::Comando(c) => Some(*c),
                    Destino::Galeria => Some(comandos::Comando::BuscarCapturas),
                    _ => None,
                };
                if let Some(a) = de.and_then(atajo) {
                    texto = format!("{texto}\t{a}");
                }
                EntradaRica {
                    marcada: *marcada,
                    ..EntradaRica::de(id_de(*destino), texto)
                }
            }
            Entrada::Raya => EntradaRica::raya(),
            Entrada::Submenu {
                clave_titulo,
                hijas,
            } => EntradaRica::submenu(
                t(clave_titulo),
                hijas.iter().flat_map(|h| traducir(h, q)).collect(),
            ),
            // Los grupos de trabajo, uno por linea: pulsar abre o cierra.
            Entrada::ListaDeGrupos => {
                return grupos
                    .iter()
                    .enumerate()
                    .filter_map(|(i, (etiqueta, abierto))| {
                        Some(EntradaRica {
                            marcada: *abierto,
                            ..EntradaRica::de(m::id_de_grupo(i)?, etiqueta.clone())
                        })
                    })
                    .collect();
            }
            Entrada::SinGrupos => EntradaRica {
                apagada: true,
                ..EntradaRica::de(ID_SIN_GRUPOS, t("bandeja-grupos-vacio"))
            },
            // La UNICA via de vuelta para unos pines que ya no estan en
            // pantalla (D24).
            Entrada::GruposOcultos => EntradaRica::submenu(
                t("grupos-ocultos"),
                ocultos
                    .iter()
                    .map(|(id, etiqueta)| {
                        EntradaRica::de(
                            pindesk_shell::ventana::ID_MENU_GRUPO_BASE + id,
                            etiqueta.clone(),
                        )
                    })
                    .collect(),
            ),
        }]
    }
    let q = Que {
        t: &t,
        atajo: &atajo,
        id_de: &id_de,
        grupos,
        ocultos,
    };
    lista.iter().flat_map(|e| traducir(e, &q)).collect()
}

fn main() -> Result<()> {
    // `PIXPIN_*` (antes de PinDesk) valen como `PINDESK_*`.
    pindesk_sistema::nombre::aceptar_variables_de_antes();
    // PinDesk llamada para leer un plano DWG en un proceso aparte
    // (`plano_cad`): eso y nada mas.
    if let Some(codigo) = plano_cad::convertir_si_toca() {
        std::process::exit(codigo);
    }
    // Lo mismo para un modelo BIM (`modelo_bim`).
    if let Some(codigo) = modelo_bim::convertir_si_toca() {
        std::process::exit(codigo);
    }
    // Una orden de fuera (`pindesk tarea "…"`, `--pedido`, un enlace
    // `pixpin://`): se manda a la copia que corre y se sale, sin cargar nada
    // de lo de abajo (`orden`).
    if let Some(codigo) = orden::ejecutar_si_toca() {
        std::process::exit(codigo);
    }
    // Con panic = "abort" y sin consola, un panico moria MUDO: ni log ni
    // dialogo (costo una sesion de depuracion a ciegas). El hook escribe al
    // registro antes del abort; tracing puede no estar inicializado aun, y
    // entonces simplemente no hace nada, que ya es lo que habia.
    std::panic::set_hook(Box::new(|info| {
        // De que hilo: un panico al morir un hilo (el 4-nov-2026, «cannot
        // access a Thread Local Storage value during or after destruction»)
        // no dice donde, y sin simbolos el nombre es la unica pista.
        tracing::error!(
            %info,
            hilo = %pindesk_shell::colocacion::nombre_del_hilo(),
            id = pindesk_shell::colocacion::hilo_actual(),
            "panico fatal"
        );
        // **El informe de fallos** (Android 0.215–0.216): el motivo, el sitio,
        // la traza, la seccion de Ajustes abierta y los ultimos pasos, en
        // `registros/fallo.txt` sin pisar el anterior; al abrir otra vez se
        // ensena con «Copiar» y «Descartar» (`ensenar_fallo_pendiente`).
        let informe =
            pindesk_sistema::informe_de_fallo::al_panicar(info, env!("CARGO_PKG_VERSION"));
        tracing::error!(%informe, "informe de fallo");
        // Darle al escritor no bloqueante un instante para volcar la linea
        // antes de que abort() se lleve el proceso por delante.
        std::thread::sleep(std::time::Duration::from_millis(300));
    }));

    // La caja de los textos del dibujo, medida con DirectWrite y la misma
    // letra con que se pintan (el motor es puro y sin esto mide a ojo).
    pindesk_motor2d::texto::instalar_medidor(dibujo::pintar::medir_para_el_motor);

    // Vive aqui, no dentro de `arrancar`, precisamente para que sobreviva a
    // un `Err`: ver el comentario de modulo de mas arriba.
    let mut guardia_registro: Option<tracing_appender::non_blocking::WorkerGuard> = None;

    if let Err(error) = arrancar(&mut guardia_registro) {
        // `guardia_registro` sigue vivo aqui (es local a `main`, y `arrancar`
        // solo tiene un prestamo), asi que si el registro a fichero ya se
        // pudo abrir esto queda escrito de verdad. Si el fallo ocurrio antes
        // de eso (p. ej. al comprobar la instancia unica, que es antes del
        // paso 3), `guardia_registro` sigue en `None` y `tracing::error!`
        // sin un subscriber inicializado simplemente no hace nada, no entra
        // en panico.
        tracing::error!(?error, "PinDesk no pudo arrancar");
        pindesk_shell::mostrar_error_fatal("PinDesk", &format!("{error:#}"));
        return Err(error);
    }
    Ok(())
}

fn arrancar(
    guardia_registro: &mut Option<tracing_appender::non_blocking::WorkerGuard>,
) -> Result<()> {
    // 0. Solo para desarrollar: con `PINDESK_INSTANCIA` puesta, una PinDesk de
    // prueba aparte que solo abre los ficheros que se le pasan (ver
    // `instancia_de_prueba`). Sin la variable, el arranque de siempre.
    if let Some(nombre) = instancia_de_prueba::pedida() {
        return instancia_de_prueba::arrancar(&nombre, guardia_registro);
    }
    // 1. Una sola copia a la vez.
    //
    // Los dos casos de error se tratan distinto a proposito. Que ya haya otra
    // instancia no es un fallo: el usuario pulso el icono dos veces. Que
    // `CreateMutexW` falle de verdad si lo es, y confundirlos manda a quien
    // depure a buscar una segunda copia que no existe.
    // Lo compartido con este arranque (Compartir de Windows con el paquete de
    // identidad, o `--al-chat <rutas>`): se lee YA, antes de que esta copia
    // se vaya, porque Windows espera respuesta y la otra app puede borrar
    // sus temporales en cuanto la tiene.
    let compartido = recibir_de_windows::pedido_del_arranque();
    // Desde Flow Launcher, lo que PinDesk no sabe ver va ya a su programa
    // de siempre; si no queda nada mas, esta copia no tiene nada que hacer.
    if compartido.is_none() && desde_flow::atender_lo_ajeno() {
        return Ok(());
    }
    let _instancia = match adquirir_instancia_unica() {
        Ok(i) => i,
        Err(pindesk_shell::instancia::ErrorInstanciaUnica::YaHayOtraInstancia) => {
            // Si nos dieron ficheros («Abrir con», doble clic, arrastrar al
            // icono), se los pasamos a la copia que ya corre antes de
            // irnos. Sin esto, abrir una imagen con PinDesk no haria NADA:
            // esta copia se iria en silencio llevandose la ruta, y el
            // usuario veria que su fichero no se abre.
            let rutas = desde_flow::rutas_de_los_argumentos();
            // Que la ventana que abra la otra copia pueda pasar al frente: el
            // permiso lo trae esta (la lanzo quien tiene el foco, el
            // Explorador) y sin darselo Windows la deja detras o la retrasa.
            // Lo daba `enviar_ficheros`; el pedido de lo tocado lo perdio.
            pindesk_shell::mensajero::dejar_pasar_al_frente();
            if let Some(pedido) = &compartido {
                pindesk_shell::mensajero::enviar_pedido(pedido);
            // Un atajo de la Jump List del icono: a la copia que corre, como pedido.
            } else if let Some(pedido) = lista_del_icono::pedido_del_arranque() {
                pindesk_shell::mensajero::enviar_pedido(&pedido);
            } else if !rutas.is_empty() {
                // Tocados de fuera: de paso (Android 0.254), por su pedido
                // para no confundirlos con lo que la app saca como pin.
                pindesk_shell::mensajero::enviar_pedido(&abrir_de_paso::pedido_tocado(&rutas));
            } else {
                // Sin ficheros, abrir PinDesk otra vez es pedir SU ventana: el
                // chat, que es la pantalla principal. Antes esta copia se iba
                // en silencio y al usuario le parecia que el icono no hacia
                // nada.
                // Con la pantalla al abrir de «Funciones que uso».
                pindesk_shell::mensajero::pedir_ventana_principal(ID_ABRIR_PINDESK);
            }
            // Todavia no se han leido los ajustes, asi que no hay catalogo con
            // el que traducir un dialogo. Salir en silencio es lo correcto.
            return Ok(());
        }
        Err(e) => {
            return Err(anyhow::Error::new(e).context("no se pudo comprobar la instancia unica"));
        }
    };

    // 2. Donde vivimos.
    let dir_exe = entorno::directorio_del_ejecutable().context("no se pudo localizar el .exe")?;
    let appdata = entorno::appdata().context("no se pudo localizar APPDATA")?;
    // Una sola vez: `%APPDATA%\PixPinMax` y `%LOCALAPPDATA%\PixPinMax` pasan
    // a `PinDesk` (y el `pixpinmax.toml` a `pindesk.toml`). Va antes de que
    // nadie abra un fichero de ahi, y si no se puede, se sigue con la vieja
    // (docs/formato-pindesk.md). Se apunta en el registro mas abajo.
    let local = std::env::var_os("LOCALAPPDATA")
        .filter(|l| !l.is_empty())
        .map(std::path::PathBuf::from);
    let migracion =
        pindesk_sistema::nombre::migrar_al_arrancar(&appdata, local.as_deref(), &dir_exe);
    let ubicacion = rutas::resolver(&dir_exe, &appdata);
    // El modo oscuro de los visores (luna/sol), recordado en `estado.toml`.
    oscuro::iniciar(&ubicacion);
    // El ojito de las listas de los visores (marcos y marcadores), tambien.
    lector::iniciar_listas_del_visor(&ubicacion);
    // Lo de la vista rapida (el espacio) va a una carpeta temporal: la regla
    // y lo que quedara de otra vez.
    guardar_de_paso::iniciar(ubicacion.raiz());
    // Escuchar en voz alta es de la app, no de cada lector: sigue sonando
    // con el lector cerrado y la manejan los mandos de Windows y las teclas
    // multimedia (`leer_en_voz`). Su hilo espera sin gastar nada.
    leer_en_voz::iniciar();

    // 3. Registro a fichero, antes de leer los ajustes: si el TOML esta mal
    // escrito, el fallo de mas abajo queda documentado en vez de perderse.
    // Se guarda en el `Option` que paso `main`, no en una variable local de
    // esta funcion, para que siga vivo aunque `arrancar` devuelva `Err` mas
    // abajo (ver el comentario de modulo).
    *guardia_registro = Some(iniciar_registro(&ubicacion));
    // El informe de fallos vive junto al registro, en silencio y solo con
    // fallos de verdad (Android 29-nov-2026). Una sesion anterior que no se
    // cerro bien se apunta aqui, con su ultimo paso; por que se cerro lo
    // mira `por_que_se_cerro` en su hilo cuando ya hay idioma (mas abajo), y
    // solo avisa con una causa de verdad: apagar Windows, el Administrador
    // de tareas o el instalador no dicen nada.
    let carpeta_fallos = ubicacion.raiz().join("registros");
    pindesk_sistema::informe_de_fallo::instalar(&carpeta_fallos);
    let sesion_anterior = pindesk_sistema::informe_de_fallo::sesion_anterior(&carpeta_fallos);
    if let Some(s) = &sesion_anterior {
        tracing::info!(ultimo = %s.ultimo_paso, pid = ?s.pid, "la sesion anterior no se cerro bien");
    }
    pindesk_sistema::informe_de_fallo::abrir_sesion(&carpeta_fallos, env!("CARGO_PKG_VERSION"));
    pindesk_sistema::informe_de_fallo::paso("PinDesk arranca");
    // Los fallos nativos (acceso a memoria no valida, pila desbordada) no
    // pasan por el gancho del panico: su informe y su volcado los escribe el
    // filtro de excepciones (`pindesk_shell::vigia`).
    pindesk_shell::vigia::vigilar_fallos_nativos(env!("CARGO_PKG_VERSION"));
    tracing::info!(
        portable = ubicacion.es_portable(),
        raiz = ?ubicacion.raiz(),
        "PinDesk arrancando"
    );
    for (carpeta, m) in &migracion {
        match m {
            pindesk_sistema::nombre::Migracion::NadaQueHacer => {}
            pindesk_sistema::nombre::Migracion::Fallo(e) => {
                tracing::warn!(?carpeta, error = %e, "no se pudo pasar la carpeta vieja a PinDesk; se sigue usando la vieja")
            }
            otra => {
                tracing::info!(?carpeta, resultado = ?otra, "datos de PixPin Max pasados a PinDesk")
            }
        }
    }
    // La identidad de este equipo, en el formato de PinDesk Android
    // (`sincro/identidad.json`): de ella sale el codigo de aparato que llevan
    // los tres codigos de todo lo que nazca aqui. Sin ella la app funciona;
    // solo se registra el fallo.
    let nombre_equipo = std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PinDesk".into());
    // El codigo de este equipo: lo lleva cada cosa que nace aqui, y con el
    // se reconoce lo que vuelve del movil.
    let identidad_equipo = match pindesk_proyecto::identidad::Identidad::leer_o_crear(
        ubicacion.raiz(),
        &nombre_equipo,
    ) {
        Ok(i) => {
            tracing::info!(aparato = %i.yo.codigo(), nombre = %i.yo.nombre, "identidad del equipo");
            i.yo.codigo()
        }
        Err(e) => {
            tracing::warn!(?e, "no se pudo leer ni crear la identidad del equipo");
            String::new()
        }
    };

    // 4. Que nos han configurado.
    // Recien instalada: ni ajustes guardados ni ningun chat aun (el chat
    // «Ejemplos» al arrancar, Android 0.278; quien se actualiza ya tiene sus
    // chats).
    let recien_instalada = !ubicacion.fichero_ajustes().exists()
        && !pindesk_proyecto::almacen::ruta(ubicacion.raiz()).exists();
    let mut config = ajustes::cargar(&ubicacion).context("no se pudieron leer los ajustes")?;
    // **Al abrir, el chat** (Android 0.285): quien dejo Tareas u otra
    // pantalla al probar «Funciones que uso» vuelve una vez a los chats.
    if config.funciones_que_uso.volver_una_vez_a_los_chats()
        && let Err(e) = ajustes::guardar_conservando(&ubicacion, &config)
    {
        tracing::warn!(error = %e, "no se pudo guardar la vuelta a los chats al abrir");
    }
    funciones_que_uso::poner_de(&config);
    // «Abrir carpetas con rustyfiles» (7-dic): lo mira `pindesk_shell::abrir`.
    pindesk_shell::abrir::fijar_rustyfiles(config.integraciones.rustyfiles);

    // Las capturas se van solas a los `[capturas] dias_caducidad` dias salvo
    // las conservadas: se barre ahora y cada hora, en su hilo
    // (`caducidad_capturas`).
    caducidad_capturas::fijar_dias(config.capturas.dias_caducidad);
    // **Lo aplazable, tras el primer fotograma** (3-dic-2026, Android
    // `773b6f63`, `pindesk_sistema::tras_el_primer_fotograma`): lo que no
    // hace falta para pintar la primera pantalla se apunta con su nombre y
    // se suelta, en orden y de uno en uno en un hilo de fondo, cuando el chat
    // presenta su primer fotograma (o a los 5 s si no hay chat). La lista:
    //
    // 1. `caducidad-capturas`: barrer las capturas caducadas (y cada hora).
    // 2. `registro-de-windows`: «Abrir con», las aplicaciones predeterminadas
    //    y el arranque con Windows (antes, en este hilo, antes del chat).
    // 3. `enviados-limpiar`: lo caducado de «Enviados» (con sincronizar).
    // 4. `marco-de-la-tinta`: el marco de la tinta de lo ya anotado.
    // 5. `jev-urgencia`: la vigia de las urgencias de Jev.
    // 6. `lista-del-icono`: la Jump List al dia con los ultimos chats.
    // 7. `notificaciones`: el alta de las notificaciones de Windows.
    // 8. `avisos-de-caducidad`: las capturas que se van en 24 h.
    //
    // No se aplaza la limpieza de las copias en claro con contrasena (de
    // abajo): borraria la recien descifrada.
    pindesk_sistema::tras_el_primer_fotograma::informar_con(|i| {
        tracing::info!(
            trabajo = i.nombre,
            por = i.por,
            ms = i.tardo.as_millis() as u64,
            bien = i.bien,
            "tras el primer fotograma"
        );
    });
    pindesk_sistema::tras_el_primer_fotograma::soltar_con_plazo();
    {
        let raiz = ubicacion.raiz().to_path_buf();
        pindesk_sistema::tras_el_primer_fotograma::apuntar("caducidad-capturas", move || {
            caducidad_capturas::vigilar(raiz)
        });
    }
    // El texto de las capturas, leido de fondo para que la galeria lo
    // encuentre al momento (`Ctrl+Alt+G`). Solo si las capturas se ven en
    // esta edicion (docs/licencias.md).
    if funciones_del_catalogo::ve(Some(pindesk_cuenta::ids::CAPTURAS)) {
        let raiz = ubicacion.raiz().to_path_buf();
        pindesk_sistema::tras_el_primer_fotograma::apuntar("indice-capturas", move || {
            galeria_capturas::indexar_en_segundo_plano(raiz)
        });
    }
    // Las copias en claro de los archivos con contrasena que dejo un cierre
    // a la fuerza (Android 0.210): solo la instancia principal, que es la de
    // los visores. En su hilo: no hace esperar al arranque.
    let _ = std::thread::Builder::new()
        .name("con-clave-limpiar".into())
        .spawn(con_clave::limpiar_al_arrancar);
    // Donde viven las previas guardadas en disco (`.cache/previas`).
    pindesk_store::cache_previas::fijar_raiz(ubicacion.raiz());
    // El indice de los documentos para el asistente (`buscar_en_mis_cosas`):
    // en su hilo de fondo, y solo si el asistente se usa.
    asistente::documentos::arrancar(ubicacion.clone());
    // Si las API de Claude, DeepSeek y Jev funcionan (los puntitos de junto
    // al boton de sincronizar del chat): escucha cada peticion y comprueba
    // sin gastar, en su hilo, a los 10 s y cada media hora.
    estado_ia::arrancar();
    // Como se siente el lapiz (`[tinta]`). Va por aqui y no como parametro de
    // `ventana_editor::abrir` porque el editor se abre desde cinco sitios
    // distintos (la bandeja, el «abrir con», el chat, las lecciones) y ninguno
    // de ellos tiene por que enterarse de un ajuste que solo mira el bucle de
    // dibujo. Se fija una vez, antes de que exista el primer editor, y no
    // vuelve a cambiar mientras el programa viva.
    ventana_editor::fijar_ajustes_tinta(config.tinta);
    // Las guias de alineacion al mover (`[guias]`), por el mismo camino. Estas
    // si cambian en vivo: los lienzos abiertos las miran en cada vuelta.
    ventana_editor::fijar_guias_al_mover(config.guias);
    ventana_editor::fijar_ajustes_arrastre(config.arrastre);
    // M1: el tema Cosmos lo mira el hilo del chat al abrirse.
    tema_cosmos::fijar(config.tema_cosmos);
    // El estilo de color «Aurora» (Android 0.220): lo miran el chat, los
    // visores, Ajustes y la barra del agente al pintar.
    fijar_estilo_color(&config);
    // Las palabras de cada urgencia de las tareas (Ajustes → Tareas).
    tareas::frase::fijar(config.tareas.palabras());
    // Las herramientas de dibujo que el usuario apago en los ajustes: fuera
    // de la barra y de sus teclas en el lienzo, el lector, los pines y el
    // anotador de pantalla (`dibujo::permitidas`).
    dibujo::permitidas::fijar(config.herramientas.clone());
    // Las palabras magicas propias (Ajustes, «Pinear»), o las de fabrica.
    pindesk_pin::magia::fijar(config.pinear.guardadas());
    // Aligerar los PDF que entran al chat: el nivel lo lee el trabajador de
    // `aligerar` cada vez, asi que cambiarlo en Ajustes vale sin reiniciar.
    aligerar::configurar(&config.pdf);
    // El dibujo de «Tomar» de los visores (`[pdf] icono_de_tomar`) y si sale
    // su boton (`[pdf] boton_de_tomar`).
    icono_de_tomar::aplicar(&config.pdf);

    // 5. Reflejar en el registro de Windows lo que digan los ajustes.
    //
    // Se aplica en cada arranque y no solo al cambiar la casilla porque el
    // usuario puede haber editado el TOML a mano, o haber copiado su fichero
    // de ajustes a otro equipo. Asi el estado real y el declarado no divergen.
    let ruta_exe = dir_exe.join(pindesk_shell::entorno::EXE);
    // Se hace tras el primer fotograma (`registro-de-windows`, ver arriba):
    // tocar el registro y avisar al Explorador no hace falta para pintar.
    {
        let (abrir_con, con_windows, portable, exe) = (
            config.abrir_con,
            config.arranque_con_windows,
            ubicacion.es_portable(),
            ruta_exe.clone(),
        );
        pindesk_sistema::tras_el_primer_fotograma::apuntar("registro-de-windows", move || {
            reflejar_en_el_registro(abrir_con, con_windows, portable, &exe)
        });
    }

    // 5b. Nivel de rendimiento (D13-D19): se decide UNA vez, se registra con
    // sus razones y viaja por parametro. Sin globals. En S1-B1 la captura no
    // cambia con el nivel —los bytes son sagrados y los efectos no existen
    // aun—, pero la decision y su registro son lo que permitira diagnosticar
    // un "me va lento" sin adivinar. El primer consumidor real del
    // presupuesto sera el overlay de S1-B2.
    let hechos = pindesk_shell::hechos::recolectar();
    let preferencia = match config.rendimiento.nivel {
        PreferenciaNivel::Auto => Preferencia::Auto,
        PreferenciaNivel::Completo => Preferencia::Forzado(Nivel::Completo),
        PreferenciaNivel::Ligero => Preferencia::Forzado(Nivel::Ligero),
    };
    let decision = pindesk_nivel::decidir(&hechos, preferencia);
    // El ritmo del temporizador de los pines de video (D67): sin tope real
    // en Completo (16 ms ~ 60 Hz), 30 fps en Ligero.
    let ritmo_video: u32 = match decision.nivel {
        Nivel::Completo => 16,
        Nivel::Ligero => 33,
    };
    tracing::info!(?hechos, ?decision, "nivel de rendimiento decidido");
    // La gama y sus razones, para Ajustes → General → Rendimiento.
    va_lento::fijar_equipo(&hechos, &decision);
    // Aligerar PDF en modo cuidadoso (un hilo, esperar a la memoria) en los
    // equipos de 4 GB o en nivel Ligero: ver `aligerar::modo_cuidadoso`.
    aligerar::fijar_equipo(hechos.ram_fisica_bytes, decision.nivel == Nivel::Ligero);
    // Whisper, con la misma regla: sin arena y de uno en uno en modo cuidadoso.
    turno_pesado::fijar_equipo(hechos.ram_fisica_bytes, decision.nivel == Nivel::Ligero);
    // Cuanto se aligera el visor de planos al moverlo (como la gama de
    // Android): en gama alta, nada.
    let gama_planos = pindesk_cad::calidad::gama_del_equipo(
        decision.nivel == Nivel::Ligero,
        hechos.vram_dedicada_bytes,
        hechos.nucleos_fisicos,
    );
    pindesk_cad::calidad::fijar_gama(gama_planos);
    tracing::info!(?gama_planos, "gama del visor de planos");
    // Las capas de OCR de los PDF escaneados, en `<datos>\pdf-ocr` (Android
    // `17fd5876`).
    ocr_de_escaneados::preparar(ubicacion.raiz());
    // Lo aprendido de los niveles de optimizacion del 3D y de los planos
    // (medidos, no por la gama: Android bcd680f5), con la huella del equipo.
    pindesk_cad::calidad::poner_equipo(
        &ubicacion.raiz().join("cache"),
        &format!(
            "{}n/{}l/{}MB/{:?}/{:?}",
            hechos.nucleos_fisicos,
            hechos.nucleos_logicos,
            hechos.vram_dedicada_bytes >> 20,
            hechos.procesador,
            hechos.grafica
        ),
    );
    // Los topes de las caches de imagenes, a la mitad o a la cuarta parte en
    // los equipos justos (`pindesk_render::memoria`). Antes de abrir nada.
    let divisor = pindesk_render::memoria::fijar_equipo(hechos.ram_fisica_bytes, decision.nivel);
    tracing::info!(divisor, "topes de las caches de imagenes");
    // En automatico, las imagenes a menor resolucion en modo cuidadoso.
    pindesk_ui::ahorro::fijar_cuidadoso(pindesk_render::memoria::cuidadoso());
    // El grupo de hilos de fondo (`pindesk_sistema::fondo`, P5): tantos
    // como diga el presupuesto, antes de que nadie le encargue nada.
    let hilos_fondo = pindesk_nivel::Presupuesto::desde(&hechos, decision.nivel).hilos_trabajo;
    pindesk_sistema::fondo::fijar_hilos(hilos_fondo);
    tracing::info!(hilos_fondo, "hilos del grupo de fondo");
    // Cuando a Windows le falte memoria, las ventanas sueltan lo que no ven
    // (`pindesk_shell::memoria_baja`): un hilo dormido hasta entonces.
    pindesk_shell::memoria_baja::vigilar();
    apuntar_caches_del_proceso();
    // El ahorro de energia de la interfaz (`pindesk_ui::ahorro`, P10): el
    // nivel Ligero quita los adornos en automatico; el ajuste, lo que diga.
    pindesk_ui::ahorro::fijar_ligero(decision.nivel == Nivel::Ligero);
    fijar_ahorro(&config);
    // El motor de OCR de toda la app (`[ocr]`): despues del modo del
    // equipo, que decide cuantos hilos usa Indra.
    ocr_motor::aplicar(&ubicacion, &config);
    // El de pasar a texto (el motor de voz unico, `[voz] gama`), tambien
    // despues: la gama depende de la memoria y de la gama del equipo. Lo de
    // antes (`[voz] motor`, `[voz] en_vivo`) pasa a la gama una vez.
    motor_de_voz::migrar(&ubicacion, &mut config);
    voz_motor::aplicar(&ubicacion, &config);
    // Los visores de Markdown y HTML abren al instante con el navegador ya en
    // marcha (18-oct): se precalienta a los 6 s, cuando el arranque ya paso, y
    // solo con memoria de sobra (el proceso del navegador ocupa la suya).
    if decision.nivel == Nivel::Completo && hechos.ram_fisica_bytes >= 7 * 1024 * 1024 * 1024 {
        let _ = std::thread::Builder::new()
            .name("precalentar-web".into())
            .spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(6));
                pindesk_web::precalentar();
            });
    }
    // La urgencia de las tareas apuntadas aqui se revisa al momento, sin
    // esperar a abrir Tareas, y viaja con su lista (4-nov-2026). Sin clave
    // de Jev o con la funcion apagada no hace nada.
    {
        let u = ubicacion.clone();
        pindesk_sistema::tras_el_primer_fotograma::apuntar("jev-urgencia", move || {
            jev::urgencia::vigilar(u)
        });
    }

    // 6. Idioma, antes de crear nada con texto.
    let lengua = idioma::resolver_idioma(&entorno::locale_del_sistema(), config.idioma);
    let textos = Catalogo::nuevo(lengua);
    // Por que se cerro la vez anterior, si no se cerro bien (en su hilo).
    if let Some(s) = sesion_anterior {
        por_que_se_cerro::mirar(lengua, carpeta_fallos.clone(), s);
    }
    // DirectWrite, con el locale del idioma (las letras de reserva de cada
    // escritura) y su direccion (el arabe, de derecha a izquierda).
    pindesk_render::idioma::fijar(lengua.etiqueta(), lengua.es_rtl());
    // Y un lector de notas con su pagina ya cargada, para que un Markdown o
    // un texto (el espacio en el Explorador) salgan al instante (26-oct).
    if decision.nivel == Nivel::Completo && hechos.ram_fisica_bytes >= 7 * 1024 * 1024 * 1024 {
        notas_md::preparar_repuesto(lengua, ubicacion.clone(), std::time::Duration::from_secs(8));
    }
    // El panel de propiedades del lienzo vive en el hilo del editor y no
    // recibe el catalogo: se le dice aqui el idioma elegido, o usaria el de
    // Windows aunque el usuario haya puesto otro en los ajustes.
    panel_dibujo::fijar_idioma(lengua);
    // Lo mismo para lo que pintan las herramientas pineadas (C3).
    pines::fijar_idioma(lengua);

    // 6b. **Entrar con Google es obligatorio** si la compilacion trae cuentas
    // (docs/licencias.md, como Android 0.184.0, en las dos ediciones): antes
    // de la bandeja, los atajos, el chat y los pedidos, la ventana de entrar.
    // Con la sesion guardada no sale (y sin red se sigue con la licencia
    // firmada). «Salir de PinDesk» o cerrarla: se va sin abrir nada. Lo que
    // otra copia mande mientras tanto (un pedido de Flow, un enlace) se
    // pierde: no hay ventana que lo reciba.
    puerta_de_flow::al_dia(ubicacion.raiz(), &textos);
    // Si hubo que entrar ahora: al entrar, el chat «Ejemplos» (Android 0.278).
    let faltaba_al_arrancar = pindesk_cuenta::falta_entrar();
    if !hoja_pro::entrar_al_arrancar() {
        tracing::info!("sin entrar con Google: PinDesk se cierra sin abrir nada");
        pindesk_sistema::informe_de_fallo::cerrar_sesion(&carpeta_fallos);
        return Ok(());
    }
    puerta_de_flow::al_dia(ubicacion.raiz(), &textos);

    // 7. Ventana invisible, icono de bandeja y atajos.
    let ventana = VentanaMensajes::nueva().context("no se pudo crear la ventana de mensajes")?;
    // Si esta ventana deja de atender mensajes 5 s (el hilo principal
    // colgado), informe con el rastro y volcado de memoria; y si es con la
    // captura encima de todo, a los 20 s se sale para devolver la pantalla.
    pindesk_shell::vigia::vigilar_cuelgues(ventana.handle(), env!("CARGO_PKG_VERSION"));
    // El chat vive en su hilo: su cuelgue tambien deja rastro y volcado.
    pindesk_shell::vigia::vigilar_tambien("chat", ventana_chat::ventana_abierta);
    // Si la sesion se bloquea, lo de fondo va despacio hasta que vuelva
    // alguien (`pindesk_sistema::presencia`).
    pindesk_shell::sesion::vigilar(ventana.handle());
    // Y con el ahorro de bateria (o el de energia de Windows 11) encendido,
    // igual, solo con lo de fondo.
    pindesk_shell::sesion::vigilar_energia();
    let mut bandeja = Bandeja::nueva(ventana.handle(), &textos.t("app-nombre"))
        .context("no se pudo añadir el icono de bandeja")?;

    // Los atajos salen del registro de comandos: la tabla `[comandos]` del
    // TOML manda, y por debajo se sigue leyendo la tabla vieja `[atajos]`
    // para no romper el fichero de nadie. Tres funciones nacen sin atajo
    // (D81): la region con barra, el cuentagotas y la anotacion congelada.
    let (enlaces, avisos) = comandos::Enlaces::de_ajustes(&config);
    for aviso in &avisos {
        tracing::warn!(%aviso, "entrada de [comandos] que no se entiende; se ignora");
    }
    if let Some((a, b)) = enlaces.choque() {
        // Dos comandos con el mismo atajo: el segundo no llegaria a
        // dispararse nunca, y sin aviso parece que el programa lo ignora.
        tracing::warn!(?a, ?b, "dos comandos comparten atajo; solo actuara uno");
    }
    let mut peticiones = enlaces.registrables();
    // Lo oculto en el catalogo no toma su atajo (docs/licencias.md).
    peticiones.retain(|(id, _)| funciones_del_catalogo::ve(funcion_del_menu(*id)));
    // Y las regiones guardadas (P2.3), con sus identificadores propios
    // muy por encima de los de los comandos para que no se pisen.
    let (de_regiones, avisos_regiones) = pindesk_store::regiones::registrables(&config.regiones);
    for aviso in &avisos_regiones {
        tracing::warn!(%aviso, "region guardada que no se puede usar");
    }
    peticiones.extend(de_regiones);
    // En un `Option` porque silenciar los atajos es soltar el guardia:
    // `UnregisterHotKey` es lo unico que devuelve de verdad la
    // combinacion al sistema, para que el programa de delante la reciba.
    // Desviarlos a una bandera dejaria el atajo tomado y el otro programa
    // seguiria sin verlo.
    let (registrados, fallidos) = atajos::registrar(ventana.handle(), &peticiones);
    let mut registrados = Some(registrados);
    tracing::info!(
        pedidos = peticiones.len(),
        fallidos = fallidos.len(),
        "atajos globales registrados"
    );

    // Los gestos con Alt (D81): Alt + izquierdo copia, Alt + derecho pinea.
    let gancho = match pindesk_shell::GanchoRaton::instalar(ventana.handle()) {
        Ok(g) => Some(g),
        Err(e) => {
            tracing::warn!(?e, "sin gancho de raton: los gestos con Alt no funcionaran");
            None
        }
    };
    // Ctrl+V de una imagen en Flow Launcher la pega como `[img 01]` en la
    // tarea que se esta escribiendo (el plugin no ve las teclas).
    // Solo si Flow Launcher esta en este equipo: un gancho de teclado de
    // todo el sistema ve cada tecla que se pulsa, y sin Flow no sirve.
    // Es de PinDesk en Flow: oculto en el catalogo, no se instala.
    let _pegar_en_flow = (pindesk_cuenta::ve(pindesk_cuenta::ids::FLOW)
        && pegar_en_flow::hay_flow_launcher())
    .then(|| pegar_en_flow::instalar(ubicacion.raiz().to_path_buf()))
    .flatten();
    // Espacio en el Explorador: abrir lo elegido en PinDesk (vista rapida).
    // Su gancho, solo con la vista rapida encendida (se pone o se quita al
    // cambiar el ajuste).
    let mut gancho_espacio = config
        .vista_rapida
        .then(|| vista_rapida::instalar(true))
        .flatten();
    for (id, atajo) in &fallidos {
        // Se registra el problema pero no se aborta: otra aplicacion puede
        // tener ese atajo y el resto de PinDesk sigue siendo util.
        tracing::warn!(id, %atajo, "no se pudo registrar el atajo; otra aplicacion lo tiene");
    }

    // El menu del clic derecho del icono: corto, con lo que no esta a mano
    // en otro sitio (`pindesk_store::menu_del_icono`), sus atajos a la
    // derecha y las marcas de lo que esta encendido.
    let etiquetas_base = |grupos: Vec<(String, bool)>,
                          ocultos: Vec<(u32, String)>,
                          estado: pindesk_store::menu_del_icono::Estado,
                          config: &pindesk_store::Ajustes| {
        let (enlaces, _) = comandos::Enlaces::de_ajustes(config);
        EtiquetasMenu {
            entradas: entradas_de_bandeja(
                |clave| textos.t(clave),
                estado,
                |c| enlaces.atajo_de(c).map(|a| a.to_string()),
                &grupos,
                &ocultos,
            ),
        }
    };

    // 7b. Precalentamiento diferido (5.3 del diseno de rendimiento): cargar
    // los DLL del driver es la parte cara del primer atajo del dia; se paga
    // ya, en un hilo aparte, creando y soltando un dispositivo. No se
    // retiene: compartir un dispositivo D3D11 entre hilos pide una
    // disciplina que traera el overlay de S1-B2, y el beneficio de hoy esta
    // en calentar el driver, no en guardar el objeto. Sin SetThreadPriority:
    // este ejecutable es forbid(unsafe_code) y bajar la prioridad de un
    // trabajo de ~150 ms no justifica abrir un agujero en pindesk-shell.
    // 7c. La presencia de sincronizar: este equipo se deja encontrar por el
    // grupo mientras PinDesk viva, como `Presencia` en el movil, y no solo
    // mientras esta abierta la ventana de Sincronizar. Antes, al cerrarla el
    // anuncio mDNS se apagaba y al volver a abrirla tardaba uno o dos minutos
    // en llegar al movil; eso es lo que el usuario veia como «tengo que
    // esperar para que me aparezca». Se puede apagar con `[sincro] presencia
    // = false`.
    // Con Sincronizar oculto en el catalogo, nada de esto arranca
    // (docs/licencias.md: lo oculto no gasta de fondo).
    if pindesk_cuenta::ve(pindesk_cuenta::ids::SINCRONIZAR) {
        sincronizar::presencia::instalar(ubicacion.raiz().to_path_buf(), config.sincro.presencia);
        // Y la nube de los chats compartidos que van por ella
        // (`sincronizar::nube`): sin direccion ni llave no hace nada.
        sincronizar::nube::instalar(ubicacion.raiz().to_path_buf());
        // Y con ella, sincronizar solo con los que contesten (8-oct-2026).
        sincronizar::automatica::instalar(ubicacion.raiz().to_path_buf(), config.sincro.automatica);
        // Lo caducado de «Enviados» mientras estaba cerrado, fuera (Android
        // 0.236, `EnviadosEnElTelefono.alArrancar`), en un hilo aparte.
        let raiz = ubicacion.raiz().to_path_buf();
        pindesk_sistema::tras_el_primer_fotograma::apuntar("enviados-limpiar", move || {
            al_frente::limpiar_enviados(&raiz)
        });
    }
    // Y lo caducado del buzon de todos los chats, al arrancar y cada hora
    // mientras siga abierto (29-nov-2026): no solo al entrar en un chat.
    al_frente::vigilar_caducados(ubicacion.raiz().to_path_buf());
    // 7d. El marco de la tinta de lo ya anotado (K21): una vez por almacen,
    // en un hilo aparte; no toca ninguna tinta.
    {
        let raiz = ubicacion.raiz().to_path_buf();
        pindesk_sistema::tras_el_primer_fotograma::apuntar("marco-de-la-tinta", move || {
            marco_de_la_tinta::al_arrancar(raiz)
        });
    }

    std::thread::spawn(|| match pindesk_capture::Dispositivo::nuevo() {
        Ok(_) => tracing::debug!("dispositivo D3D11 precalentado"),
        Err(e) => {
            tracing::debug!(
                ?e,
                "precalentamiento fallido; el primer atajo pagara el camino lento"
            );
        }
    });

    // 8. A dormir hasta que pase algo. Los recursos caros del overlay
    // (dispositivo, motor, duplicadores) se crean en el primer atajo y
    // viven entre capturas: son la diferencia entre 200 ms y menos de 50.
    let mut recursos_overlay: Option<Recursos> = None;
    let mut pines: Option<Pines> = None;
    // La ultima region que el usuario confirmo, para poder repetirla sin
    // volver a dibujarla. Se pierde al cerrar: es una comodidad de la
    // sesion, no un ajuste que merezca ir al disco.
    let mut ultima_region: Option<pindesk_geom::Rect> = None;
    let hwnd = ventana.handle();
    // Ctrl+G con un pin o un visor delante: a su grupo de trabajo. Solo si
    // los grupos se ven en esta edicion (si son de Pro, al pulsar se ofrece).
    let _gancho_grupo = pindesk_cuenta::ve(pindesk_cuenta::ids::GRUPOS_VENTANAS)
        .then(|| grupos_ventanas::instalar_atajo(hwnd.0 as isize))
        .flatten();
    // Si la GPU se pierde (driver, TDR, suspension), el primer fallo
    // despierta este bucle, que lo rehace todo (`dispositivo_perdido`).
    dispositivo_perdido::instalar_aviso(hwnd);
    // Mandar al movil acaba en otro hilo: deja su aviso y despierta el bucle.
    sincronizar::al_movil::fijar_despertador(hwnd.0 as isize);
    // La pila de capturas: toda captura que va al portapapeles pasa por
    // ella y de ahi a la bandeja temporal (una sola vez, en su tanda si toca).
    let mut pila = pila_capturas::PilaCapturas::nueva(&config.capturas);
    // La bandeja en todo Windows (13-dic-2026): la pestana del borde y el
    // vigia del portapapeles, segun los ajustes.
    bandeja_temporal::arrancar(hwnd, &config.capturas);

    // 8b. Restauracion al arrancar (spec S2 5.2): el coste de crear los
    // recursos solo se paga si el almacen tiene pines abiertos, y la
    // bandeja ya esta visible, asi que el presupuesto de arranque no se
    // toca. Un almacen ilegible no impide arrancar: se registra y se sigue.
    //
    // Que vuelve (15-nov-2026, el usuario: «solo los que tenian grupo
    // aparezcan al abrir la app»): de fabrica, solo los pines de un grupo; los
    // sueltos se quedan en el historial y en «Restaurar ultimo pin»
    // (`Pines::al_arrancar`). Ninguno vuelve dejando pasar los clics. Con los
    // pines ocultos en el catalogo no sale nada.
    let pines_a_la_vista = pindesk_cuenta::ve(pindesk_cuenta::ids::PINES);
    match Almacen::abrir(ubicacion.raiz()) {
        Ok(a) if !pines_a_la_vista => {
            drop(a);
            tracing::info!("pines ocultos en el catalogo: no se restaura ninguno");
        }
        Ok(a) if a.entradas().iter().any(|e| e.pin.is_some()) => {
            drop(a); // Pines::nuevos abre el suyo; no dos indices vivos.
            let t = std::time::Instant::now();
            let restaurado = preparar_pines(
                &mut recursos_overlay,
                &mut pines,
                &ubicacion,
                &textos,
                hwnd,
                ritmo_video,
            )
            .and_then(|p| {
                let d = pindesk_capture::enumerar_monitores()
                    .context("sin monitores para restaurar")?;
                Ok(p.al_arrancar(&d, config.pines_al_abrir_solo_grupos))
            });
            match restaurado {
                Ok((restaurados, apartados)) => tracing::info!(
                    restaurados,
                    apartados,
                    ms = t.elapsed().as_millis() as u64,
                    "pines restaurados al arrancar"
                ),
                Err(e) => tracing::warn!(?e, "no se pudieron restaurar los pines"),
            }
        }
        Ok(_) => {}
        Err(e) => tracing::warn!(?e, "no se pudo abrir el almacen al arrancar"),
    }

    // 8c. Los ficheros de la linea de mandatos, si esta es la PRIMERA copia
    // («Abrir con» sin PinDesk corriendo).
    //
    // Se mandan por el mismo camino que usa una segunda copia: un
    // WM_COPYDATA a nuestra propia ventana. Reusar la via en vez de
    // duplicar el pineado aqui es lo que garantiza que abrir un fichero se
    // comporte IGUAL este PinDesk ya abierto o no; con dos caminos, uno de
    // los dos se queda atras en cuanto se cambie algo.
    let del_arranque = desde_flow::rutas_de_los_argumentos();
    if let Some(pedido) = &compartido {
        // Lo compartido va al chat; sus rutas no son ficheros que pinear.
        pindesk_shell::mensajero::enviar_pedido(pedido);
        pindesk_shell::despertar(ventana.handle());
    } else if !del_arranque.is_empty() {
        tracing::info!(
            cuantos = del_arranque.len(),
            "ficheros en la linea de mandatos"
        );
        pindesk_shell::mensajero::enviar_pedido(&abrir_de_paso::pedido_tocado(&del_arranque));
        // Y un toque a la cola. `enviar_ficheros` usa SendMessage, que entra
        // DIRECTO al procedimiento de ventana sin pasar por la cola: el
        // evento queda apuntado, pero el bucle todavia no ha empezado y al
        // empezar se duerme en GetMessage esperando algo que ya paso. Sin
        // esto, el fichero solo se abria cuando el usuario tocaba cualquier
        // otra cosa.
        pindesk_shell::despertar(ventana.handle());
    }
    // La Jump List del icono (los atajos del icono de Android): si esta
    // copia la lanzo un atajo, su pedido, por el mismo camino que los de
    // fuera; y la lista, al dia con los ultimos proyectos.
    if let Some(pedido) = lista_del_icono::pedido_del_arranque() {
        pindesk_shell::mensajero::enviar_pedido(&pedido);
        pindesk_shell::despertar(ventana.handle());
    }
    {
        let u = ubicacion.clone();
        pindesk_sistema::tras_el_primer_fotograma::apuntar("lista-del-icono", move || {
            lista_del_icono::poner_al_dia(lengua, u)
        });
    }
    // «Imprimir a PinDesk»: solo si la impresora esta instalada.
    recibir_de_windows::iniciar_impresora(&ubicacion);

    // El chat de proyectos es la interfaz principal (D141): se abre al
    // arrancar, como la ventana de cualquier aplicacion. Cerrarlo deja
    // PinDesk en la bandeja, con los gestos y el atajo vivos.
    let opciones_lienzo = ventana_chat::OpcionesLienzo {
        enganche: config.enganche,
        nivel: decision.nivel,
        medir_fotogramas: config.rendimiento.medir_fotogramas,
    };
    // Las hojas que se abren desde una nota (paginas vivas, enlaces), con
    // los mismos ajustes del lienzo.
    notas_md::paginas_vivas::poner_opciones_del_lienzo(opciones_lienzo);
    // Salvo si se arranco solo para abrir algo (20-oct-2026, el usuario:
    // «que directamente se abra la ventana del documento»): un fichero
    // («Abrir con» con PinDesk cerrada) o un pedido de Flow o de un enlace
    // (`--sin-chat`, lo ponen `pindesk-lanzador` y `mensajero`). Lo que
    // pida el chat ya lo abre el propio pedido.
    let sin_chat = (compartido.is_none() && !del_arranque.is_empty())
        || std::env::args_os().skip(1).any(|a| {
            a == "--sin-chat" || a == pindesk_shell::arranque::ARG_BANDEJA || a == desde_flow::ARG
        });
    if sin_chat {
        tracing::info!("arranque para abrir algo: sin el chat delante");
    } else {
        // La pantalla al abrir de «Funciones que uso» (Android 0.278): de
        // fabrica, el chat.
        funciones_que_uso::abrir_pindesk(funciones_que_uso::Para {
            idioma: lengua,
            ubicacion: &ubicacion,
            lienzo: opciones_lienzo,
            aparato: &identidad_equipo,
            buscador: buscar_todo::Opciones::de(&config, hwnd.0 as isize),
        });
    }
    // La cuenta (docs/licencias.md): si es obligatoria y aun no se entro,
    // la ventana de entrar con Google, delante del chat; si ya se entro, el
    // token se pone al dia en su hilo (sin red, se sigue con lo guardado).
    hoja_pro::pedir_cuenta();
    // **Al entrar por primera vez en este PC, el chat «Ejemplos» delante**
    // (Android `5ccc8c2d`): un ejemplo de cada cosa que PinDesk abre.
    ejemplos::al_entrar(
        faltaba_al_arrancar,
        lengua,
        ubicacion.clone(),
        opciones_lienzo,
    );
    // Y sin cuenta obligatoria (Android 0.278): recien instalada, al arrancar.
    ejemplos::al_arrancar(recien_instalada, lengua, ubicacion.clone(), opciones_lienzo);
    // Lo que el asistente dejo a medias al cerrarse PinDesk (Salir o un
    // cierre de golpe): se retoma o su burbuja dice que paso. Despues de
    // lanzar el chat, que asi ya consta como naciendo y se lo queda el.
    let ve = |id: &str| pindesk_cuenta::ve(id);
    if ve(pindesk_cuenta::ids::ASISTENTE) {
        ventana_chat::sin_ventana::retomar_lo_cortado(lengua, ubicacion.clone(), opciones_lienzo);
    }
    // Y una clase o reunion que se corto sin guardarse (PinDesk murio, se fue
    // la luz): «Recuperar / Descartar», en su hilo.
    // (Sin Grabar en el catalogo la grabacion cortada se queda en su
    // carpeta, sin tocar, para cuando vuelva.)
    if ve(pindesk_cuenta::ids::GRABAR) {
        ventana_chat::recuperar_grabaciones_cortadas(
            &textos,
            &ubicacion,
            lengua,
            &identidad_equipo,
        );
    }

    // 8e. Los recordatorios. Su hilo duerme hasta que vence el proximo y solo
    // da un toque a ESTA ventana: el pin y el globo los saca el bucle de
    // abajo, que es quien tiene la bandeja y los pines. Se arranca despues
    // del chat porque lo que vencio con el programa cerrado sale de golpe, y
    // asi el primer pin nace con la ventana ya en pie.
    // Los recordatorios son de las tareas y de los mensajes de los chats.
    if ve(pindesk_cuenta::ids::TAREAS) || ve(pindesk_cuenta::ids::CHATS) {
        recordatorios::vigilar(ubicacion.raiz(), hwnd.0 as isize);
    }
    // Y el horario de clases: relee la agenda si se edita o cambia el dia.
    if ve(pindesk_cuenta::ids::HORARIO) {
        horario::vigilar(ubicacion.raiz(), &identidad_equipo);
        calendario_google::vigilar(ubicacion.raiz());
    }
    // Las automatizaciones del asistente: su hilo mira la hora y espera a
    // las capturas y a la sincronizacion (13-oct).
    let con_asistente = ve(pindesk_cuenta::ids::ASISTENTE);
    if con_asistente {
        automatizaciones::motor::arrancar(automatizaciones::motor::DeLaApp {
            entorno: automatizaciones::encargo::Entorno {
                ubicacion: ubicacion.clone(),
                aparato: identidad_equipo.clone(),
            },
            idioma: lengua,
            opciones: opciones_lienzo,
        });
        // La cola de encargos del asistente (`p asistente …` de Flow, 15-oct):
        // lo que quedo pendiente se hace ya; cada uno avisa al acabar con una
        // notificacion de Windows, cuya identidad y protocolo («Abrir») se dan
        // de alta aqui, fuera del modo portable (cero rastro, como «Abrir con»).
        automatizaciones::cola::arrancar(automatizaciones::encargo::DeLaApp {
            entorno: automatizaciones::encargo::Entorno {
                ubicacion: ubicacion.clone(),
                aparato: identidad_equipo.clone(),
            },
            idioma: lengua,
            opciones: opciones_lienzo,
        });
        // La llamada con IA (Android v0.206.0): contestar una llamada de
        // PinDesk puede acabar en una conversacion, y lo hablado va al chat
        // «Asistente».
        llamada_con_ia::preparar(automatizaciones::encargo::DeLaApp {
            entorno: automatizaciones::encargo::Entorno {
                ubicacion: ubicacion.clone(),
                aparato: identidad_equipo.clone(),
            },
            idioma: lengua,
            opciones: opciones_lienzo,
        });
        // El agente en todas las pantallas (Android 0.216): su barra se
        // abre con su atajo o desde la bandeja.
        agente_global::preparar(automatizaciones::encargo::DeLaApp {
            entorno: automatizaciones::encargo::Entorno {
                ubicacion: ubicacion.clone(),
                aparato: identidad_equipo.clone(),
            },
            idioma: lengua,
            opciones: opciones_lienzo,
        });
        // La barra lateral del asistente (Android `900e7d60`): oculta de
        // serie; encendida en el chat «Asistente», a la vista al arrancar.
        if config.agente.barra_lateral {
            let a = config.clone();
            pindesk_sistema::tras_el_primer_fotograma::apuntar("barra-lateral", move || {
                agente_global::aplicar_barra_lateral(&a)
            });
        }
    }
    if !ubicacion.es_portable() {
        let (exe, raiz) = (ruta_exe.clone(), ubicacion.raiz().to_path_buf());
        pindesk_sistema::tras_el_primer_fotograma::apuntar("notificaciones", move || {
            automatizaciones::cola::registrar_notificaciones(exe, raiz)
        });
    }
    // «¿Abrir todos tus archivos con PinDesk?» (`predeterminada`): despues
    // de dar de alta las notificaciones y de registrar los formatos, que van
    // antes en la misma cola.
    if config.abrir_con && !ubicacion.es_portable() {
        let u = ubicacion.clone();
        pindesk_sistema::tras_el_primer_fotograma::apuntar("app-predeterminada", move || {
            predeterminada::al_arrancar(&u)
        });
    }
    // Las capturas que se van en las proximas 24 h, con «Conservar».
    if ve(pindesk_cuenta::ids::CAPTURAS) {
        let raiz = ubicacion.raiz().to_path_buf();
        pindesk_sistema::tras_el_primer_fotograma::apuntar("avisos-de-caducidad", move || {
            caducidad_capturas::vigilar_avisos(raiz, lengua)
        });
    }

    // Lo que ensenan los interruptores del panel de la bandeja (v2): lo
    // que dijeron los dos ultimos «alternar» de los pines.
    let mut pines_ocultos = false;
    let mut pines_pasantes = false;
    // La GPU en reposo: devolver su memoria al cerrarse el ultimo pin y
    // soltar las ventanas del overlay tras un rato sin capturar.
    let mut reposo_captura = overlay::ReposoDeLaCaptura::default();
    // Para ver cuando hace falta volver a entrar con la cuenta.
    let mut faltaba_entrar = pindesk_cuenta::falta_entrar();

    ventana.ejecutar(|evento| {
        // Antes de nada: si la GPU se perdio, todo lo de abajo (capturar,
        // pinear) fallaria sobre el dispositivo muerto. Mirarlo es una
        // consulta barata; rehacerlo, solo cuando de verdad se perdio.
        dispositivo_perdido::rehacer_si_se_perdio(&mut recursos_overlay, &mut pines);
        // La ventana de ajustes vive en su hilo (10-oct): si se cerro con
        // cambios, se aplican aqui, que es donde viven los atajos.
        if let Some(nuevos) = ventana_ajustes::tomar_cambios() {
            // En el rastro: si algo de aqui se colgara, lo que se ve despues
            // de «Ajustes cerrados» es esto y no lo siguiente que se pidio.
            pindesk_sistema::informe_de_fallo::paso("Ajustes: se aplican los cambios");
            // Los atajos se vuelven a registrar EN VIVO: es lo que evita el
            // «reinicia para aplicar», y lo que hace que grabar un atajo en la
            // ventana valga de algo al salir de ella. Lo que no se puede
            // aplicar sin reiniciar (el idioma, el nivel de rendimiento) queda
            // guardado y entra en el siguiente arranque.
            config = nuevos;
            pila.ajustar(&config.capturas);
            bandeja_temporal::ajustar(&config.capturas);
            funciones_que_uso::poner_de(&config);
            pindesk_shell::abrir::fijar_rustyfiles(config.integraciones.rustyfiles);
            ventana_editor::fijar_guias_al_mover(config.guias);
            ventana_editor::fijar_ajustes_arrastre(config.arrastre);
            pindesk_shell::espacio_explorador::activar(config.vista_rapida);
            if !config.vista_rapida {
                gancho_espacio = None;
            } else if gancho_espacio.is_none() {
                gancho_espacio = vista_rapida::instalar(true);
            }
            // M1: vale desde el siguiente chat que se abra.
            tema_cosmos::fijar(config.tema_cosmos);
            // Aurora: desde el siguiente fotograma de lo que lo mira.
            fijar_estilo_color(&config);
            // El ahorro de energia, al momento (las ventanas lo miran en
            // cada vuelta).
            fijar_ahorro(&config);
            tareas::frase::fijar(config.tareas.palabras());
            aligerar::configurar(&config.pdf);
            // Y el dibujo de «Tomar» y su boton, al momento en los visores
            // abiertos.
            icono_de_tomar::aplicar(&config.pdf);
            // El motor de OCR vale desde la siguiente lectura.
            ocr_motor::aplicar(&ubicacion, &config);
            // Y el de pasar a texto, desde la siguiente nota.
            voz_motor::aplicar(&ubicacion, &config);
            // Las herramientas apagadas valen desde el siguiente lienzo,
            // lector, pin o anotador que se abra.
            dibujo::permitidas::fijar(config.herramientas.clone());
            pindesk_pin::magia::fijar(config.pinear.guardadas());
            let (enlaces, _) = comandos::Enlaces::de_ajustes(&config);
            peticiones = enlaces.registrables();
            peticiones.retain(|(id, _)| funciones_del_catalogo::ve(funcion_del_menu(*id)));
            let (de_regiones, _) = pindesk_store::regiones::registrables(&config.regiones);
            peticiones.extend(de_regiones);
            // Soltar el guardia viejo ANTES de registrar el nuevo: si no, las
            // combinaciones que no cambiaron seguirian tomadas y el registro
            // nuevo fallaria en ellas.
            drop(registrados.take());
            let (guardia, fallidos) = atajos::registrar(ventana.handle(), &peticiones);
            registrados = Some(guardia);
            tracing::info!(
                pedidos = peticiones.len(),
                fallidos = fallidos.len(),
                "ajustes aplicados y atajos registrados de nuevo"
            );
            pindesk_sistema::informe_de_fallo::paso("Ajustes: cambios aplicados");
        }
        // **La cuenta obligatoria** (docs/licencias.md): si se salio de la
        // cuenta con PinDesk abierta (o el servidor cerro la sesion), no se
        // hace nada hasta volver a entrar salvo Salir: ni atajos, ni gestos,
        // ni la bandeja, ni pedidos de Flow o de un enlace. Cada intento
        // vuelve a sacar la ventana de entrar; el menu de la bandeja solo
        // trae «Salir».
        if pindesk_cuenta::falta_entrar() {
            let es_salir =
                |id: u32| comandos::Comando::desde_id(id) == Some(comandos::Comando::Salir);
            // Lo que este en pantalla se puede quitar siempre, tambien
            // mientras falta entrar (15-nov-2026).
            let es_cerrar_pines = |id: u32| {
                comandos::Comando::desde_id(id) == Some(comandos::Comando::CerrarTodosLosPines)
            };
            match evento {
                Evento::Despertar => {}
                Evento::Atajo(id) | Evento::Menu(id)
                    if es_salir(id) || es_cerrar_pines(id) || id == ID_CLASE_EN_MARCHA => {}
                Evento::IconoPulsado => {
                    use pindesk_shell::menu_rico::EntradaRica;
                    let cerrar = comandos::Comando::CerrarTodosLosPines;
                    let solo_salir = EtiquetasMenu {
                        entradas: vec![
                            EntradaRica::de(
                                cerrar.id(),
                                textos.t(cerrar.descriptor().clave_titulo),
                            ),
                            EntradaRica::raya(),
                            EntradaRica::de(
                                comandos::Comando::Salir.id(),
                                textos.t("comando-salir"),
                            ),
                        ],
                    };
                    if let Err(e) = bandeja.mostrar_menu(hwnd, &solo_salir) {
                        tracing::warn!(?e, "no se pudo mostrar el menu de bandeja");
                    }
                    return Continuar::Si;
                }
                _ => {
                    tracing::info!("falta entrar con Google: no se hace nada");
                    hoja_pro::pedir_entrar_otra_vez();
                    return Continuar::Si;
                }
            }
        }
        // Grabando un atajo en los ajustes, la combinacion que ya era un
        // atajo no debe capturar nada: es la que el usuario esta grabando.
        if let Evento::Atajo(id) = evento
            && ventana_ajustes::grabando_atajo()
        {
            if let Some((_, atajo)) = peticiones.iter().find(|(i, _)| *i == id) {
                ventana_ajustes::entregar_atajo(*atajo);
            }
            tracing::info!(
                id,
                "atajo pulsado mientras se graba en los ajustes: se entrega alli"
            );
            return Continuar::Si;
        }
        // Todo lo que abre el overlay de captura, en un sitio: los atajos,
        // «Capturar» de la bandeja y los gestos con Alt (D81). El gesto
        // trae el punto donde ya esta pulsado el boton: el overlay arranca
        // con el arrastre en marcha desde ahi.
        // Un atajo y una entrada del menu son la misma cosa vista por dos
        // vias: las dos traen el identificador del comando.
        let comando = match evento {
            Evento::Atajo(id) | Evento::Menu(id) => comandos::Comando::desde_id(id),
            _ => None,
        };
        // El rastro paso a paso del informe de fallos: que se pidio. Los
        // gestos con Alt y los pedidos de otros programas tambien: el
        // 15-nov-2026 un usuario capturo con el gesto, la app se paro, y el
        // rastro no decia nada de ninguna captura.
        match &evento {
            Evento::Atajo(id) | Evento::Menu(id) => {
                pindesk_sistema::informe_de_fallo::paso(match comando {
                    Some(c) => format!("{c:?}"),
                    None => format!("menu {id}"),
                });
            }
            Evento::Gesto { boton, .. } => {
                pindesk_sistema::informe_de_fallo::paso(format!("gesto con Alt: {boton:?}"));
            }
            Evento::Pedido(_) => {
                pindesk_sistema::informe_de_fallo::paso("pedido de otro programa");
            }
            Evento::AbrirFicheros(r) => {
                pindesk_sistema::informe_de_fallo::paso(format!("abrir {} fichero(s)", r.len()));
            }
            _ => {}
        }
        // Una region guardada, si el identificador cae en su espacio.
        let region_guardada = match evento {
            Evento::Atajo(id) | Evento::Menu(id) => pindesk_store::regiones::desde_id(id)
                .and_then(|i| config.regiones.get(i))
                .filter(|r| r.es_util()),
            _ => None,
        };
        // La lista de programas a ignorar (P1.8). Solo frena los ATAJOS y
        // los gestos: lo que se elige a mano en el menu de la bandeja se
        // hace siempre, porque ahi el usuario ya esta mirando a PinDesk y
        // no puede querer decir otra cosa.
        if !config.ignorar_programas.is_empty()
            && !matches!(evento, Evento::Menu(_))
            && let Some(programa) = pindesk_shell::primer_plano::programa_delante()
            && pindesk_shell::primer_plano::esta_en_la_lista(&programa, &config.ignorar_programas)
        {
            tracing::debug!(%programa, "atajo ignorado: el programa esta en la lista");
            return Continuar::Si;
        }
        // La barra de grabar clase empezo o termino: el titulo del icono.
        if matches!(evento, Evento::Menu(id) if id == ID_CLASE_EN_MARCHA) {
            let titulo = if ventana_chat::clase_grabandose() {
                textos.t("bandeja-grabando")
            } else if registrados.is_none() {
                textos.t("bandeja-silenciada")
            } else {
                textos.t("app-nombre")
            };
            let _ = bandeja.poner_titulo(&titulo);
            return Continuar::Si;
        }
        // **La puerta del catalogo** (docs/licencias.md): lo oculto no se
        // hace; lo de Pro sin Pro abre la hoja «Función Pro». Alt + izquierdo
        // es una captura; los otros gestos, un pin.
        let funcion = match evento {
            Evento::Gesto {
                boton: BotonGesto::Izquierdo,
                ..
            } => Some(pindesk_cuenta::ids::CAPTURAS),
            Evento::Gesto { .. } => Some(pindesk_cuenta::ids::PINES),
            Evento::Atajo(id) | Evento::Menu(id) => funcion_del_menu(id),
            _ => None,
        };
        if let Some(f) = funcion
            && !hoja_pro::exigir(f)
        {
            return Continuar::Si;
        }
        if comando == Some(comandos::Comando::SilenciarAtajos) {
            match registrados.take() {
                Some(guardia) => {
                    // Soltarlo es lo que los desregistra: el `Drop` del
                    // guardia llama a UnregisterHotKey uno por uno.
                    drop(guardia);
                    let _ = bandeja.poner_titulo(&textos.t("bandeja-silenciada"));
                    let _ = bandeja.avisar(
                        &textos.t("aviso-atajos-silenciados"),
                        &textos.t("aviso-atajos-silenciados-detalle"),
                    );
                    tracing::info!("atajos globales silenciados");
                }
                None => {
                    let (guardia, fallidos) = atajos::registrar(ventana.handle(), &peticiones);
                    let cuantos = peticiones.len() - fallidos.len();
                    registrados = Some(guardia);
                    let _ = bandeja.poner_titulo(&textos.t("app-nombre"));
                    let mut args = fluent_bundle::FluentArgs::new();
                    args.set("cuantos", cuantos.to_string());
                    let _ = bandeja.avisar(
                        &textos.t("aviso-atajos-activos"),
                        &textos.t_args("aviso-atajos-activos-detalle", &args),
                    );
                    tracing::info!(cuantos, "atajos globales devueltos");
                }
            }
            return Continuar::Si;
        }
        let modo_overlay: Option<(ModoConfirmacion, Option<pindesk_geom::Punto>)> = match evento {
            Evento::Gesto {
                boton: BotonGesto::Izquierdo,
                punto,
            } => Some((ModoConfirmacion::DirectoAlPortapapeles, Some(punto))),
            Evento::Gesto {
                boton: BotonGesto::Derecho,
                punto,
            } => Some((ModoConfirmacion::Pinear, Some(punto))),
            Evento::Gesto {
                boton: BotonGesto::Central,
                punto,
            } => Some((ModoConfirmacion::PinEnVivo, Some(punto))),
            Evento::Menu(id) if id == ID_ZONA_DE_LA_CLASE || id == ID_ZONA_DEL_AGENTE => {
                // La de la clase no es la del agente (una que se pidio y no
                // llego a abrirse no se queda con la de la clase).
                if id == ID_ZONA_DE_LA_CLASE {
                    agente_global::zona::no_esperar();
                }
                Some((ModoConfirmacion::ZonaGrabacion, None))
            }
            _ => match comando {
                Some(comandos::Comando::CapturarRegion) => Some((ModoConfirmacion::ConBarra, None)),
                // El retardo abre la MISMA captura; lo unico distinto es
                // que antes se cuenta. La cuenta corre mas abajo, ya con
                // los recursos a mano.
                Some(comandos::Comando::CapturarConRetardo) => {
                    Some((ModoConfirmacion::ConBarra, None))
                }
                Some(comandos::Comando::Pinear) => Some((ModoConfirmacion::Pinear, None)),
                Some(comandos::Comando::PinearEnVivo) => Some((ModoConfirmacion::PinEnVivo, None)),
                Some(comandos::Comando::CapturarConScroll) => {
                    Some((ModoConfirmacion::Scroll, None))
                }
                Some(comandos::Comando::Cuentagotas) => Some((ModoConfirmacion::Cuentagotas, None)),
                Some(comandos::Comando::CopiarTexto) => Some((ModoConfirmacion::Texto, None)),
                Some(comandos::Comando::GrabarGif) => Some((ModoConfirmacion::Gif, None)),
                // Capturar y anotar abre la misma captura que pinear; lo
                // que cambia es lo que pasa despues, ya con el pin hecho.
                Some(comandos::Comando::CapturarYAnotar) => Some((ModoConfirmacion::Pinear, None)),
                Some(comandos::Comando::CapturarYCopiar) => {
                    Some((ModoConfirmacion::DirectoAlPortapapeles, None))
                }
                _ => None,
            },
        };
        let seguir = match evento {
            // Salir a mitad de una grabacion: se pregunta antes. «Si»
            // termina y guarda (sin pasar a texto) y sale; «No» sigue
            // grabando (27-oct-2026: la reunion presencial no se puede
            // perder por un clic en la bandeja).
            _ if comando == Some(comandos::Comando::Salir)
                && ventana_chat::clase_grabandose()
                && !pindesk_shell::dialogo::preguntar_al_frente(
                    &textos.t("salir-grabando-titulo"),
                    &textos.t("salir-grabando-mensaje"),
                ) =>
            {
                tracing::info!("salida cancelada: se sigue grabando la clase");
                Continuar::Si
            }
            _ if comando == Some(comandos::Comando::Salir) => {
                tracing::info!("salida pedida por el usuario");
                // Lo que se estuviera grabando se termina y se guarda.
                if ventana_chat::clase_grabandose() {
                    let _adrede = pindesk_sistema::cuelgue::adrede();
                    let a_tiempo = ventana_chat::terminar_la_clase_para_salir(
                        std::time::Duration::from_secs(120),
                    );
                    tracing::info!(a_tiempo, "clase terminada para salir");
                }
                // El PDF que se estuviera aligerando se deja como estaba.
                aligerar::cancelar_todo();
                // Lo que se estuviera escuchando se calla y sus mandos se van.
                leer_en_voz::apagar();
                // Lo abierto de cada grupo de trabajo apunta donde esta: al
                // abrir el grupo mañana vuelve asi (6-dic-2026).
                let lanzador = grupos_ventanas::Lanzador {
                    idioma: lengua,
                    ubicacion: ubicacion.clone(),
                    opciones: opciones_lienzo,
                };
                grupos_ventanas::al_salir(&grupos_ventanas::Contexto {
                    lanzador: &lanzador,
                    textos: &textos,
                    pines: pines.as_mut(),
                });
                // Las lineas que aun esperaban su ventana para bajar al
                // disco (`pindesk_sistema::duradero`), ya.
                pindesk_sistema::duradero::bajar_lo_pendiente();
                Continuar::No
            }
            // Los comandos de pines: los tres necesitan la disposicion de
            // monitores para devolver cada uno a su sitio.
            _ if matches!(
                comando,
                Some(
                    comandos::Comando::AlternarPasoDeClics
                        | comandos::Comando::AlternarPines
                        | comandos::Comando::RestaurarUltimoPin
                        | comandos::Comando::CerrarTodosLosPines
                )
            ) =>
            {
                match pines.as_mut() {
                    None => tracing::info!("todavia no hay ningun pin"),
                    Some(p) => match comando {
                        Some(comandos::Comando::CerrarTodosLosPines) => {
                            tracing::info!(cuantos = p.cerrar_todos(), "pines cerrados");
                        }
                        Some(comandos::Comando::AlternarPasoDeClics) => {
                            let (pasantes, cuantos) = p.alternar_paso_de_clics();
                            pines_pasantes = pasantes;
                            tracing::info!(pasantes, cuantos, "paso de clics de los pines");
                        }
                        _ => match pindesk_capture::enumerar_monitores() {
                            Err(e) => tracing::warn!(?e, "sin monitores"),
                            Ok(d) if comando == Some(comandos::Comando::AlternarPines) => {
                                let (ocultados, cuantos) = p.alternar_todos(&d);
                                pines_ocultos = ocultados;
                                tracing::info!(ocultados, cuantos, "pines ocultados o mostrados");
                            }
                            Ok(d) => {
                                let hecho = p.restaurar_ultimo_cerrado(&d);
                                tracing::info!(hecho, "devolver el ultimo pin cerrado");
                            }
                        },
                    },
                }
                Continuar::Si
            }
            // Repetir el ultimo recorte sin overlay ni preguntas: para
            // capturar la misma zona una y otra vez, que es lo que se hace
            // al seguir un proceso que va cambiando en el mismo sitio.
            _ if comando == Some(comandos::Comando::CapturarUltimaRegion) => {
                match ultima_region {
                    None => tracing::info!("todavia no hay ninguna region que repetir"),
                    Some(region) => {
                        let hecho = (match &mut recursos_overlay {
                            Some(r) => Ok(r),
                            nada => Recursos::nuevos().map(|r| nada.insert(r)),
                        })
                        .and_then(|r| {
                            let d = pindesk_capture::enumerar_monitores()?;
                            let m = d
                                .monitores()
                                .iter()
                                .find(|m| m.area.interseccion(region).is_some())
                                .or_else(|| d.principal())
                                .context("sin monitor para la region")?
                                .to_owned();
                            let imagen = scroll::capturar(r, &m, region)?;
                            pila.entrar(imagen, &ubicacion)
                        });
                        match hecho {
                            Ok(()) => tracing::info!(?region, "ultima region repetida y copiada"),
                            Err(e) => tracing::warn!(?e, "no se pudo repetir la region"),
                        }
                    }
                }
                Continuar::Si
            }
            // Una region guardada captura y copia directamente, sin
            // overlay: la zona ya esta decidida, y volver a preguntarla
            // seria justo lo que esta funcion viene a ahorrar.
            _ if region_guardada.is_some() => {
                let r = region_guardada.expect("comprobado en la guarda");
                let region = pindesk_geom::Rect {
                    x: r.x,
                    y: r.y,
                    ancho: r.ancho,
                    alto: r.alto,
                };
                let hecho = (match &mut recursos_overlay {
                    Some(rec) => Ok(rec),
                    nada => Recursos::nuevos().map(|rec| nada.insert(rec)),
                })
                .and_then(|rec| {
                    let d = pindesk_capture::enumerar_monitores()?;
                    let m = d
                        .monitores()
                        .iter()
                        .find(|m| m.area.interseccion(region).is_some())
                        .or_else(|| d.principal())
                        .context("la region guardada no cae en ningun monitor")?
                        .to_owned();
                    let imagen = scroll::capturar(rec, &m, region)?;
                    pila.entrar(imagen, &ubicacion)
                });
                match hecho {
                    Ok(()) => {
                        tracing::info!(nombre = %r.nombre, ?region, "region guardada copiada")
                    }
                    Err(e) => {
                        tracing::warn!(?e, nombre = %r.nombre, "no se pudo capturar la region")
                    }
                }
                Continuar::Si
            }
            _ if comando == Some(comandos::Comando::VentanaEncima) => {
                match pindesk_shell::alternar_ventana_bajo_el_cursor() {
                    pindesk_shell::Fijada::Cambiada { encima, titulo } => {
                        tracing::info!(encima, %titulo, "ventana fijada encima o bajada")
                    }
                    pindesk_shell::Fijada::SinVentana => {
                        tracing::info!("bajo el cursor no hay ventana que fijar")
                    }
                }
                Continuar::Si
            }
            _ if comando == Some(comandos::Comando::RecibirDelMovil) => {
                // En su propio hilo, como el chat: esperar al movil no puede
                // dejar sordos los atajos ni los gestos.
                recibir::lanzar(lengua, ubicacion.clone());
                Continuar::Si
            }
            _ if comando == Some(comandos::Comando::Buscar) => {
                // En su propio hilo, como la galeria; si ya esta abierto
                // lo trae delante (lo vigila `buscar_todo::abrir`).
                buscar_todo::abrir(
                    lengua,
                    ubicacion.clone(),
                    buscar_todo::Opciones::de(&config, hwnd.0 as isize),
                );
                Continuar::Si
            }
            _ if comando == Some(comandos::Comando::BandejaTemporal) => {
                // Su hilo, como la Salida; si ya esta abierta, delante.
                bandeja_temporal::ventana::abrir();
                Continuar::Si
            }
            _ if comando == Some(comandos::Comando::BuscarCapturas) => {
                // La galeria con el cursor en su buscador; si ya estaba
                // abierta, delante y con el cursor alli igual.
                galeria_capturas::abrir_buscando(lengua, ubicacion.clone());
                Continuar::Si
            }
            _ if comando == Some(comandos::Comando::MenuRapido) => {
                // El menu donde este el raton (Android `a5de7b91`); lo que
                // tarda va en su hilo.
                menu_rapido::abrir(hwnd, &textos, lengua, &ubicacion, &identidad_equipo);
                Continuar::Si
            }
            _ if comando == Some(comandos::Comando::AgenteGlobal) => {
                // Su hilo, como el buscador; si ya esta abierta la trae
                // delante. Apagada en Ajustes o sin asistente, nada.
                agente_global::abrir();
                Continuar::Si
            }
            _ if comando == Some(comandos::Comando::EnviarAPixAgent) => {
                // Su hilo: la caja de la tarea y, al acabar, el resultado en
                // «Mensajes guardados». Con la integracion apagada, nada.
                if integraciones::pixagent() {
                    pixagent::enviar(pixagent::Encargo {
                        idioma: lengua,
                        raiz: ubicacion.raiz().to_path_buf(),
                        proyecto: None,
                        adjuntos: Vec::new(),
                        texto: String::new(),
                    });
                }
                Continuar::Si
            }
            _ if comando == Some(comandos::Comando::GrabarClase) => {
                // Su propio hilo, como el microfono flotante; si ya hay una
                // clase grabandose no abre otra.
                ventana_chat::grabar_clase(&textos, &ubicacion, lengua, &identidad_equipo, None);
                Continuar::Si
            }
            _ if comando == Some(comandos::Comando::Sincronizar) => {
                // Su propio hilo, como el chat; si ya esta abierta no abre
                // otra (lo vigila `sincronizar::lanzar`).
                sincronizar::lanzar(lengua, ubicacion.clone());
                Continuar::Si
            }
            _ if comando == Some(comandos::Comando::AbrirChat) => {
                // En su propio hilo (D141): el principal sigue atendiendo
                // atajos y gestos mientras el chat esta abierto.
                ventana_chat::lanzar(lengua, ubicacion.clone(), opciones_lienzo);
                Continuar::Si
            }
            _ if comando == Some(comandos::Comando::AbrirAjustes) => {
                // En su propio hilo (10-oct), como el chat: con los ajustes
                // abiertos los atajos y los gestos siguen capturando al
                // momento. Lo que cambie se aplica arriba, al volver
                // (`ventana_ajustes::tomar_cambios`).
                ventana_ajustes::lanzar(lengua, config.clone(), ubicacion.clone(), hwnd.0 as isize);
                Continuar::Si
            }
            Evento::AbrirFicheros(rutas) => {
                // Lo que la app saca a la pantalla (o una copia de antes):
                // como siempre. Lo tocado de fuera llega por su pedido.
                abrir_ficheros(
                    rutas,
                    lengua,
                    &ubicacion,
                    &identidad_equipo,
                    &mut recursos_overlay,
                    &mut pines,
                    &textos,
                    hwnd,
                    ritmo_video,
                    false,
                );
                Continuar::Si
            }
            // Un pedido de otro programa (`docs/protocolo-pedidos.md`): la
            // ventana ya le contesto; aqui se hace. Lo que no sale se dice con
            // el globo, que es lo unico que el usuario ve cuando lo pidio desde
            // un lanzador con PinDesk escondida en la bandeja.
            Evento::Pedido(json) => {
                // Lo que pide el plugin de Flow, con `flow` del catalogo
                // (oculto: un globo; de Pro sin Pro: la hoja «Función Pro»).
                if let Some(aviso) = puerta_de_flow::frenar(&json, &textos) {
                    if let Some(aviso) = aviso {
                        let _ = bandeja.avisar(&textos.t("flow-no-disponible-titulo"), &aviso);
                    }
                    return Continuar::Si;
                }
                // **Lo tocado de fuera** («Abrir con», doble clic, la linea
                // de mandatos; Android 0.254): de paso, sin importar nada.
                if let Some(rutas) = abrir_de_paso::de_pedido_tocado(&json) {
                    medir_apertura::apuntar(&rutas, abrir_de_paso::nacio_del_pedido_tocado(&json));
                    // Como con el espacio (6-dic-2026, el dueño: «que ya no
                    // tenga que ser espacio… sino directamente doble clic»):
                    // lo que sus visores guarden va a la carpeta temporal,
                    // no junto al fichero, y arriba sale la pastilla con
                    // «Abrir con otra aplicación» y «Guardar en un chat».
                    guardar_de_paso::apuntar_vista_rapida(&rutas);
                    abrir_ficheros(
                        rutas,
                        lengua,
                        &ubicacion,
                        &identidad_equipo,
                        &mut recursos_overlay,
                        &mut pines,
                        &textos,
                        hwnd,
                        ritmo_video,
                        true,
                    );
                    return Continuar::Si;
                }
                // **Lo compartido con PinDesk** (el panel Compartir de
                // Windows, Android 0.254): siempre la hoja de opciones.
                if let Some(c) = abrir_de_paso::de_pedido(&json) {
                    match abrir_de_paso::hoja_de_compartir(hwnd, &c, lengua, &ubicacion, &textos) {
                        Some(
                            abrir_de_paso::Hacer::Abrir(r) | abrir_de_paso::Hacer::Importar(r),
                        ) => {
                            // Abrir: de paso; importar: lo de siempre de un paquete.
                            let de_paso = !abrir_de_paso::es_paquete(&r);
                            abrir_ficheros(
                                vec![r],
                                lengua,
                                &ubicacion,
                                &identidad_equipo,
                                &mut recursos_overlay,
                                &mut pines,
                                &textos,
                                hwnd,
                                ritmo_video,
                                de_paso,
                            );
                        }
                        Some(abrir_de_paso::Hacer::Chat(pedido)) => {
                            let hecho = pedidos::atender(
                                &pedido,
                                &pedidos::Contexto {
                                    idioma: lengua,
                                    ubicacion: &ubicacion,
                                    opciones: opciones_lienzo,
                                    aparato: &identidad_equipo,
                                    textos: &textos,
                                },
                            );
                            if let Some(aviso) = hecho.aviso {
                                let _ = bandeja.avisar(&textos.t("app-nombre"), &aviso);
                            }
                        }
                        Some(abrir_de_paso::Hacer::Tarea) => {
                            let clave = match tareas::como_tarea(
                                ubicacion.raiz(),
                                &identidad_equipo,
                                &c.texto,
                                &c.ficheros(),
                            ) {
                                Ok(_) => "compartir-tarea-hecha",
                                Err(e) => {
                                    tracing::warn!(error = ?e, "lo compartido no paso a tarea");
                                    "tareas-adjunto-no-se-pudo"
                                }
                            };
                            let _ = bandeja.avisar(&textos.t("app-nombre"), &textos.t(clave));
                        }
                        None => {}
                    }
                    return Continuar::Si;
                }
                let hecho = pedidos::atender(
                    &json,
                    &pedidos::Contexto {
                        idioma: lengua,
                        ubicacion: &ubicacion,
                        opciones: opciones_lienzo,
                        aparato: &identidad_equipo,
                        textos: &textos,
                    },
                );
                if let Some(aviso) = hecho.aviso {
                    let _ = bandeja.avisar(&textos.t("app-nombre"), &aviso);
                }
                if !hecho.ficheros.is_empty() {
                    abrir_ficheros(
                        hecho.ficheros,
                        lengua,
                        &ubicacion,
                        &identidad_equipo,
                        &mut recursos_overlay,
                        &mut pines,
                        &textos,
                        hwnd,
                        ritmo_video,
                        false,
                    );
                }
                // `grupo` (7-dic, rustyfiles): como el submenu «Grupos» y
                // Ctrl+G, con el gestor de pines (los pines de un grupo).
                if let Some(pedido) = hecho.grupo {
                    let lanzador = grupos_ventanas::Lanzador {
                        idioma: lengua,
                        ubicacion: ubicacion.clone(),
                        opciones: opciones_lienzo,
                    };
                    let p = preparar_pines(
                        &mut recursos_overlay,
                        &mut pines,
                        &ubicacion,
                        &textos,
                        hwnd,
                        ritmo_video,
                    )
                    .map_err(|e| tracing::warn!(?e, "grupos: sin gestor de pines"))
                    .ok();
                    let mut cx = grupos_ventanas::Contexto {
                        lanzador: &lanzador,
                        textos: &textos,
                        pines: p,
                    };
                    if let Some(aviso) = grupos_ventanas::atender_pedido(&mut cx, pedido) {
                        let _ = bandeja.avisar(&textos.t("app-nombre"), &aviso);
                    }
                }
                Continuar::Si
            }
            Evento::Menu(id) if id == ID_ABRIR_DOCUMENTO => {
                // El visor recibe una ruta y no sabe de donde sale; desde la
                // bandeja la elige el usuario. Lo que no sepa abrir se salta:
                // mas vale no abrir nada que abrir una ventana en blanco.
                for ruta in pindesk_shell::elegir::pedir_ficheros(windows::Win32::Foundation::HWND(
                    std::ptr::null_mut(),
                ))
                .iter()
                {
                    // Word, libro, pagina o PDF: cada uno a su lector.
                    lector::abrir_en_su_lector(
                        lengua,
                        &ubicacion,
                        ruta,
                        &pindesk_docs::nombre(ruta),
                    );
                }
                Continuar::Si
            }
            Evento::Menu(id) if id == ID_LECCIONES => {
                // Desde el 5-oct-2026 las lecciones se ven en el timeline,
                // pestana «Lecciones» (el usuario pidio juntarlas).
                timeline::abrir_lecciones(lengua, ubicacion.clone());
                Continuar::Si
            }
            Evento::Menu(id) if id == ID_LECCION_NUEVA => {
                lecciones::nueva(
                    ubicacion.clone(),
                    lengua,
                    &identidad_equipo,
                    None,
                    None,
                    None,
                );
                Continuar::Si
            }
            Evento::Menu(id) if id == ID_FIGURAS => {
                ventana_chat::abrir_figuras(lengua);
                Continuar::Si
            }
            Evento::Menu(id) if id == ID_GALERIA_CAPTURAS => {
                galeria_capturas::abrir(lengua, ubicacion.clone());
                Continuar::Si
            }
            Evento::Menu(id) if id == ID_ABRIR_PINDESK => {
                funciones_que_uso::abrir_pindesk(funciones_que_uso::Para {
                    idioma: lengua,
                    ubicacion: &ubicacion,
                    lienzo: opciones_lienzo,
                    aparato: &identidad_equipo,
                    buscador: buscar_todo::Opciones::de(&config, hwnd.0 as isize),
                });
                Continuar::Si
            }
            Evento::Menu(id) if id == ID_TAREAS => {
                tareas::abrir(lengua, ubicacion.clone(), &identidad_equipo);
                Continuar::Si
            }
            Evento::Menu(id) if id == ID_LLAMADA_IA => {
                llamada::lanzar_contestada(
                    llamada::Llamada {
                        audio: None,
                        nombre: textos.t("llamada-ia-nombre"),
                        carpeta: std::path::PathBuf::new(),
                        mensaje: String::new(),
                        detalle: String::new(),
                        texto: None,
                        sin_tono: false,
                    },
                    rotulos_de_la_llamada(&textos),
                    hwnd.0 as isize,
                );
                Continuar::Si
            }
            Evento::Menu(id) if id == ID_HORARIO => {
                horario::abrir(lengua, ubicacion.clone(), &identidad_equipo);
                Continuar::Si
            }
            // Los widgets del movil, como pines (Android 0.242).
            Evento::Menu(id) if id == ID_WIDGET_HOY || id == ID_WIDGET_CLASE => {
                let cual = if id == ID_WIDGET_HOY {
                    pines::widget::HOY
                } else {
                    pines::widget::CLASE
                };
                let hecho = preparar_pines(
                    &mut recursos_overlay,
                    &mut pines,
                    &ubicacion,
                    &textos,
                    hwnd,
                    ritmo_video,
                )
                .and_then(|p| {
                    let d = pindesk_capture::enumerar_monitores()?;
                    let m = d
                        .monitor_en(pindesk_shell::posicion_del_cursor())
                        .or_else(|| d.principal())
                        .context("sin monitor")?
                        .to_owned();
                    p.pinear_widget(cual, &m)
                });
                if let Err(e) = hecho {
                    tracing::warn!(?e, cual, "no se pudo pinear el widget");
                }
                Continuar::Si
            }
            Evento::Menu(id) if id == ID_WIDGET_LISTA => {
                match pines::widget::elegir_lista(ubicacion.raiz(), &textos) {
                    Ok(None) => {}
                    Err(pines::widget::SinListas) => {
                        let _ = bandeja.avisar(
                            &textos.t("widget-lista-nombre"),
                            &textos.t("widget-lista-sin-listas"),
                        );
                    }
                    Ok(Some(v)) => {
                        let hecho = preparar_pines(
                            &mut recursos_overlay,
                            &mut pines,
                            &ubicacion,
                            &textos,
                            hwnd,
                            ritmo_video,
                        )
                        .and_then(|p| {
                            let d = pindesk_capture::enumerar_monitores()?;
                            let m = d
                                .monitor_en(pindesk_shell::posicion_del_cursor())
                                .or_else(|| d.principal())
                                .context("sin monitor")?
                                .to_owned();
                            p.pinear_lista_del_chat(v, &m)
                        });
                        if let Err(e) = hecho {
                            tracing::warn!(?e, "no se pudo pinear la lista elegida");
                        }
                    }
                }
                Continuar::Si
            }
            Evento::Menu(id) if id == ID_HORARIO_GRABAR => {
                if let Err(motivo) = horario::grabar_para_la_proxima(&textos, ubicacion.raiz()) {
                    let mut aviso = pindesk_shell::aviso::Aviso::sobre_la_bandeja(hwnd);
                    let _ = aviso.mostrar(&textos.t("bandeja-horario"), &motivo);
                }
                Continuar::Si
            }
            Evento::Menu(id) if id == ID_TIMELINE => {
                timeline::abrir(lengua, ubicacion.clone());
                Continuar::Si
            }
            Evento::Menu(id) if id == ID_GRUPOS_VENTANAS => {
                let lanzador = grupos_ventanas::Lanzador {
                    idioma: lengua,
                    ubicacion: ubicacion.clone(),
                    opciones: opciones_lienzo,
                };
                // Los pines de un grupo se abren con su gestor: se monta si
                // aun no estaba (sin el, el gestor lista igual).
                let p = preparar_pines(
                    &mut recursos_overlay,
                    &mut pines,
                    &ubicacion,
                    &textos,
                    hwnd,
                    ritmo_video,
                )
                .map_err(|e| tracing::warn!(?e, "grupos: sin gestor de pines"))
                .ok();
                let mut cx = grupos_ventanas::Contexto {
                    lanzador: &lanzador,
                    textos: &textos,
                    pines: p,
                };
                if let Some(aviso) = grupos_ventanas::menu(&mut cx) {
                    let _ = bandeja.avisar(&textos.t("app-nombre"), &aviso);
                }
                Continuar::Si
            }
            // Un grupo del submenu «Grupos» del icono: abrirlo entero, o
            // cerrarlo si ya estaba abierto. Y guardar lo abierto como uno
            // nuevo.
            Evento::Menu(id)
                if id == ID_GUARDAR_GRUPO_NUEVO
                    || pindesk_store::menu_del_icono::grupo_de_id(id).is_some() =>
            {
                let lanzador = grupos_ventanas::Lanzador {
                    idioma: lengua,
                    ubicacion: ubicacion.clone(),
                    opciones: opciones_lienzo,
                };
                let p = preparar_pines(
                    &mut recursos_overlay,
                    &mut pines,
                    &ubicacion,
                    &textos,
                    hwnd,
                    ritmo_video,
                )
                .map_err(|e| tracing::warn!(?e, "grupos: sin gestor de pines"))
                .ok();
                let mut cx = grupos_ventanas::Contexto {
                    lanzador: &lanzador,
                    textos: &textos,
                    pines: p,
                };
                let aviso = match pindesk_store::menu_del_icono::grupo_de_id(id) {
                    Some(i) => grupos_ventanas::alternar_grupo(&mut cx, i),
                    None => grupos_ventanas::guardar_lo_abierto(&mut cx),
                };
                if let Some(aviso) = aviso {
                    let _ = bandeja.avisar(&textos.t("app-nombre"), &aviso);
                }
                Continuar::Si
            }
            // Los mandos de la grabacion en marcha (el clic derecho del
            // icono mientras dice «Grabando…»).
            Evento::Menu(id)
                if id == ID_CLASE_DELANTE || id == ID_CLASE_MARCAR || id == ID_CLASE_TERMINAR =>
            {
                use pindesk_proyecto::reunion_de_un_vistazo::Mando;
                let m = match id {
                    ID_CLASE_MARCAR => Mando::Marcar,
                    ID_CLASE_TERMINAR => Mando::Terminar,
                    _ => Mando::Delante,
                };
                if !ventana_chat::mando_a_la_clase(m) {
                    tracing::debug!(?m, "no hay grabacion que lo oiga");
                }
                Continuar::Si
            }
            Evento::Menu(id) if id == ID_VENTANA_EDITOR => {
                match ventana_editor::abrir(
                    pindesk_motor2d::Escena::nueva(),
                    config.enganche,
                    decision.nivel,
                    config.rendimiento.medir_fotogramas,
                    // D137: la bandeja abre el editor en blanco, sin pin.
                    None,
                    &[],
                ) {
                    Ok((escena, _)) => {
                        tracing::info!(elementos = escena.cuantos_visibles(), "editor cerrado")
                    }
                    Err(e) => tracing::warn!(?e, "no se pudo abrir el editor"),
                }
                Continuar::Si
            }
            // Clic izquierdo: el panel de la bandeja (v2). Lo que se pulse en
            // el vuelve aqui como `Evento::Menu`, con los numeros del menu.
            Evento::PanelBandeja => {
                centro_bandeja::abrir(lengua, &ubicacion, &config);
                Continuar::Si
            }
            Evento::IconoPulsado => {
                // La lista de grupos ocultos se monta AL ABRIR el menu, no
                // al arrancar: si no, ocultar un grupo no aparecería hasta
                // reiniciar.
                let ocultos = pines
                    .as_ref()
                    .map(|p| p.grupos_ocultos(&textos))
                    .unwrap_or_default();
                // Las marcas, de como estan ahora: los pines que dejan pasar
                // el clic se cuentan en los pines (cada uno puede ponerse con
                // Ctrl+T o su menu), no en el ultimo comando global.
                // Los grupos de trabajo, tambien al abrirlo: con ✓ los que
                // estan abiertos ahora.
                let grupos = grupos_ventanas::para_la_bandeja(ubicacion.raiz(), pines.as_ref());
                let estado = pindesk_store::menu_del_icono::Estado {
                    atajos_silenciados: registrados.is_none(),
                    pines_ocultos,
                    pines_pasantes: pines.as_ref().is_some_and(|p| p.hay_pasantes()),
                    con_grupos_ocultos: !ocultos.is_empty(),
                    con_grupos: !grupos.is_empty(),
                    grabando: ventana_chat::clase_grabandose(),
                };
                let etiquetas = etiquetas_base(grupos, ocultos, estado, &config);
                if let Err(e) = bandeja.mostrar_menu(hwnd, &etiquetas) {
                    tracing::warn!(?e, "no se pudo mostrar el menu de bandeja");
                }
                Continuar::Si
            }
            _ if modo_overlay.is_some() => {
                let (modo, inicio) = modo_overlay.expect("comprobado en la guarda");
                // Una captura suele acabar leyendo texto (la de texto, o el
                // pin que salga): con Indra, sus modelos se van cargando
                // de fondo mientras se elige la zona. Con Windows, nada.
                ocr_motor::calentar();
                // Cuando lo pidio la mano: la pulsacion del gesto (la vio el
                // gancho) o el mensaje del atajo. El overlay mide desde aqui.
                let mut desde_ms = if inicio.is_some() {
                    pindesk_shell::gestos::hora_de_la_pulsacion()
                } else {
                    pindesk_shell::gestos::hora_del_mensaje()
                };
                // La cuenta atras va AQUI y no antes de decidir el modo:
                // hace falta tener los recursos de dibujo montados para
                // ensenar el cartel, y montarlos es lo primero que hace
                // esta rama de todas formas.
                if comando == Some(comandos::Comando::CapturarConRetardo) {
                    let recursos = match &mut recursos_overlay {
                        Some(r) => Ok(&*r),
                        nada => Recursos::nuevos().map(|r| &*nada.insert(r)),
                    };
                    match recursos {
                        Err(e) => tracing::warn!(?e, "sin recursos para la cuenta atras"),
                        Ok(r) => {
                            if !cuenta_atras::esperar(r, config.retardo_captura_s, &textos) {
                                return Continuar::Si;
                            }
                        }
                    }
                    desde_ms = pindesk_shell::gestos::reloj_ms();
                }
                let anotar_al_pinear = comando == Some(comandos::Comando::CapturarYAnotar);
                tracing::info!(?modo, ?inicio, anotar_al_pinear, "abrir captura");
                pindesk_sistema::informe_de_fallo::paso(format!(
                    "captura: abrir {modo:?} ({})",
                    if inicio.is_some() { "gesto" } else { "atajo" }
                ));
                let etiquetas_barra = TextosBarra {
                    todo: textos.t("barra-todo"),
                };
                // Con una clase grabandose (aqui o en el movil), lo que se
                // capture va tambien a ella, en el minuto de ahora
                // (`captura2::a_la_clase`).
                let clase = captura2::a_la_clase::al_abrir(modo);
                // La captura v2: rotulos, la ultima zona para «Repetir» y
                // donde estan los proyectos para «Al chat».
                let contexto_captura = captura2::Contexto {
                    textos: captura2::Textos::de(&textos),
                    ultima_region,
                    raiz: Some(ubicacion.raiz().to_path_buf()),
                    aparato: identidad_equipo.clone(),
                    gestos: gancho.is_some(),
                    pixagent: integraciones::pixagent(),
                    clase: clase
                        .as_ref()
                        .map(|m| captura2::a_la_clase::rotulos(m, &textos)),
                };
                let formato = match config.formato_color {
                    ajustes::FormatoColor::Hex => FormatoColorLupa::Hex,
                    ajustes::FormatoColor::Rgb => FormatoColorLupa::Rgb,
                    ajustes::FormatoColor::Hsl => FormatoColorLupa::Hsl,
                };
                // Con el overlay delante, un Alt+clic es del overlay: el
                // gancho se aparta mientras tanto.
                if let Some(g) = &gancho {
                    g.suspender(true);
                }
                let accion = match &mut recursos_overlay {
                    Some(r) => Ok(r),
                    nada => Recursos::nuevos().map(|r| nada.insert(r)),
                }
                .and_then(|r| {
                    ejecutar_overlay(
                        r,
                        decision.nivel,
                        modo,
                        &etiquetas_barra,
                        formato,
                        inicio,
                        desde_ms,
                        contexto_captura,
                    )
                });
                if let Some(g) = &gancho {
                    g.suspender(false);
                }
                // Grabando una clase, lo capturado con PinDesk se apunta para
                // que, si tambien acaba en el portapapeles (Copiar), la vigia
                // de capturas de fuera no lo adjunte otra vez.
                if let Ok(a) = &accion
                    && let Some(imagen) = a.imagen()
                {
                    ventana_chat::captura_para_la_clase(imagen);
                }
                // Lo que se lleva la clase, antes de que lo de siempre se
                // quede con la imagen.
                let para_la_clase = accion.as_ref().ok().and_then(|a| {
                    clase
                        .clone()
                        .zip(captura2::a_la_clase::para_la_clase(clase.as_ref(), a))
                });
                let resultado = accion.and_then(|accion| match accion {
                    // La captura con scroll (D75/D77): el overlay ya esta
                    // oculto; ahora la persona desplaza a mano, PinDesk
                    // cose lo que va apareciendo y la pagina cosida va al
                    // portapapeles y se queda como pin.
                    AccionFinal::Scroll { region } => {
                        let imagen = {
                            let r = recursos_overlay
                                .as_mut()
                                .context("sin recursos para la captura con scroll")?;
                            let _adrede = pindesk_sistema::cuelgue::adrede();
                            scroll::ejecutar_sesion(
                                r,
                                region,
                                hwnd,
                                Some(comandos::Comando::CapturarConScroll.id()),
                                // El tope de los ajustes (antes se ignoraba
                                // y mandaba uno fijo de 20 000).
                                config.limite_scroll_px.max(1000) as usize,
                                &textos,
                            )?
                        };
                        let Some(imagen) = imagen else {
                            tracing::info!("captura con scroll sin resultado");
                            return Ok(None);
                        };
                        if let Err(e) = pindesk_codec::copiar_imagen(&imagen) {
                            tracing::warn!(?e, "la pagina cosida no se pudo copiar");
                        }
                        let p = preparar_pines(
                            &mut recursos_overlay,
                            &mut pines,
                            &ubicacion,
                            &textos,
                            hwnd,
                            ritmo_video,
                        )?;
                        let d = pindesk_capture::enumerar_monitores()?;
                        let m = d.principal().context("sin monitor")?.to_owned();
                        let alto = imagen.alto;
                        p.pinear_imagen_centrada(imagen, &m)?;
                        tracing::info!(alto, "pagina cosida pineada");
                        Ok(None)
                    }
                    // Grabar en GIF (P5): como el scroll, el overlay ya esta
                    // oculto y ahora se captura la region una y otra vez.
                    AccionFinal::Gif { region } => {
                        let grabado = {
                            let r = recursos_overlay
                                .as_mut()
                                .context("sin recursos para grabar")?;
                            gif::ejecutar_sesion(
                                r,
                                region,
                                Some(comandos::Comando::GrabarGif.id()),
                                // Manda lo ultimo que se eligio en la
                                // barra; los ajustes ponen el punto de
                                // partida la primera vez.
                                pindesk_store::estado::cargar(&ubicacion)
                                    .gif_por_segundo
                                    .unwrap_or(config.gif.por_segundo),
                                std::time::Duration::from_secs(config.gif.retardo_s as u64),
                                &textos,
                            )?
                        };
                        let Some(g) = grabado else {
                            tracing::info!("grabacion sin fotogramas aprovechables");
                            return Ok(None);
                        };
                        // El ritmo elegido se recuerda para la proxima, y
                        // va a `estado.toml` y no a los ajustes: guardar
                        // los ajustes reescribe el fichero entero y se
                        // llevaria por delante los comentarios que el
                        // usuario tiene ahi explicando cada linea.
                        let mut estado = pindesk_store::estado::cargar(&ubicacion);
                        if estado.gif_por_segundo != Some(g.por_segundo) {
                            estado.gif_por_segundo = Some(g.por_segundo);
                            if let Err(e) = pindesk_store::estado::guardar(&ubicacion, &estado) {
                                tracing::warn!(?e, "no se pudo recordar el ritmo");
                            }
                        }
                        // El editor: se ve lo grabado antes de decidir que
                        // hacer con ello. Media grabacion sale mal a la
                        // primera, y guardarlas sin mirar llena la carpeta
                        // de ficheros que hay que borrar despues.
                        let (salida, formato) = {
                            let d = pindesk_capture::enumerar_monitores()?;
                            let m = d
                                .monitores()
                                .iter()
                                .find(|m| m.area.interseccion(region).is_some())
                                .or_else(|| d.principal())
                                .context("sin monitor para el editor")?
                                .to_owned();
                            let r = recursos_overlay
                                .as_ref()
                                .context("sin recursos para el editor")?;
                            editor::abrir(r, &g, &m, &textos)?
                        };
                        if salida == reproductor::Salida::Descartar {
                            tracing::info!("grabacion descartada");
                            return Ok(None);
                        }
                        // La ruta se decide ANTES de codificar: el MP4 se
                        // escribe directamente a fichero, asi que no hay un
                        // monton de bytes que ensenar antes de saber donde
                        // van. Y si se cancela el dialogo, se ahorra la
                        // codificacion entera.
                        let ruta = match salida {
                            reproductor::Salida::Guardar => {
                                match pindesk_shell::guardar::pedir_ruta_guardado(
                                    hwnd,
                                    &format!("grabacion.{}", formato.extension()),
                                    match formato {
                                        reproductor::Formato::Gif => {
                                            pindesk_shell::guardar::Formatos::Gif
                                        }
                                        reproductor::Formato::Mp4 => {
                                            pindesk_shell::guardar::Formatos::Mp4
                                        }
                                    },
                                ) {
                                    Some(r) => r,
                                    // Cancelar el dialogo cancela el guardado
                                    // entero. Dejarlo caer a la carpeta de
                                    // capturas seria escribir un fichero que
                                    // se acaba de decir que no.
                                    None => return Ok(None),
                                }
                            }
                            _ => {
                                ruta_captura_libre(&ubicacion)?.with_extension(formato.extension())
                            }
                        };
                        let pesa = match formato {
                            reproductor::Formato::Gif => {
                                let bytes = pindesk_codec::codificar_gif(
                                    &g.fotogramas,
                                    pindesk_codec::OpcionesGif {
                                        centesimas_por_fotograma: g.centesimas_por_fotograma(),
                                        bucle: true,
                                    },
                                )
                                .context("no se pudo codificar el GIF")?;
                                std::fs::write(&ruta, &bytes).with_context(|| {
                                    format!("no se pudo escribir {}", ruta.display())
                                })?;
                                bytes.len()
                            }
                            reproductor::Formato::Mp4 => {
                                pindesk_record::codificar_mp4(
                                    &g.fotogramas,
                                    pindesk_record::OpcionesMp4 {
                                        por_segundo: g.por_segundo,
                                        bitrate: None,
                                    },
                                    &ruta,
                                )
                                .context("no se pudo codificar el MP4")?;
                                std::fs::metadata(&ruta)
                                    .map(|m| m.len() as usize)
                                    .unwrap_or(0)
                            }
                        };
                        // Copiar deja el FICHERO en el portapapeles, no la
                        // imagen: el portapapeles de Windows solo guarda un
                        // fotograma, asi que pegar la imagen daria una foto
                        // quieta y pareceria que el GIF salio roto. Como
                        // fichero se pega entero y sigue moviendose.
                        if salida == reproductor::Salida::Copiar {
                            if let Err(e) =
                                pindesk_codec::copiar_ficheros(std::slice::from_ref(&ruta))
                            {
                                tracing::warn!(?e, "el GIF no se pudo copiar");
                            }
                        }
                        tracing::info!(
                            fotogramas = g.fotogramas.len(),
                            kb = pesa / 1024,
                            fin = ?g.fin,
                            ?salida,
                            ?formato,
                            "GIF guardado"
                        );
                        Ok(Some(ruta))
                    }
                    AccionFinal::PinEnVivo { region } => {
                        let p = preparar_pines(
                            &mut recursos_overlay,
                            &mut pines,
                            &ubicacion,
                            &textos,
                            hwnd,
                            ritmo_video,
                        )?;
                        let r = recursos_overlay
                            .as_ref()
                            .context("sin recursos para la captura en vivo")?;
                        // El mismo tope que el modo vivo del overlay (D14):
                        // en Ligero, 30 fps bastan para seguir una zona y no
                        // roban la GPU compartida.
                        let tope = match decision.nivel {
                            Nivel::Completo => std::time::Duration::ZERO,
                            Nivel::Ligero => std::time::Duration::from_millis(33),
                        };
                        p.pinear_en_vivo(r.dispositivo(), region, tope)?;
                        Ok(None)
                    }
                    AccionFinal::Pinear { imagen, region } => {
                        // El gestor consume la accion aqui, no en
                        // ejecutar_accion: el pin nace 1:1 en la region del
                        // recorte (D26), con la escala de su monitor.
                        let p = preparar_pines(
                            &mut recursos_overlay,
                            &mut pines,
                            &ubicacion,
                            &textos,
                            hwnd,
                            ritmo_video,
                        )?;
                        ultima_region = Some(region);
                        let nuevo = p.pinear(imagen, region, escala_del_monitor(region))?;
                        tracing::info!(abiertos = p.abiertos(), "pin creado");
                        // «Capturar y anotar» encadena las dos cosas: el pin
                        // nace ya con la paleta abierta y el lapiz listo,
                        // que es lo que se quiere al senalar algo deprisa.
                        if anotar_al_pinear {
                            p.anotar_pin(nuevo)?;
                        }
                        Ok(None)
                    }
                    // Al chat de un proyecto, elegido en la captura (v2).
                    AccionFinal::AlChat {
                        imagen,
                        region,
                        proyecto,
                        comentario,
                    } => {
                        ultima_region = Some(region);
                        let nombre = captura2::al_chat::mandar(
                            ubicacion.raiz(),
                            &proyecto,
                            &identidad_equipo,
                            &imagen,
                            &comentario,
                        )?;
                        let mut args = fluent_bundle::FluentArgs::new();
                        args.set("proyecto", nombre);
                        let _ = bandeja.avisar(
                            &textos.t("app-nombre"),
                            &textos.t_args("captura2-enviada", &args),
                        );
                        Ok(None)
                    }
                    // Copiar pasa por la pila de capturas (la bandeja
                    // temporal y sus tandas): por eso se atiende aqui y no en
                    // `ejecutar_accion`.
                    AccionFinal::Copiar { imagen, region } => {
                        ultima_region = Some(region);
                        pila.entrar(imagen, &ubicacion)?;
                        Ok(None)
                    }
                    // A PixAgent (8-nov-2026): la captura en PNG, y la caja
                    // pregunta que hacer con ella; lo hecho vuelve a
                    // «Mensajes guardados».
                    AccionFinal::PixAgent(imagen) => {
                        let datos = pindesk_codec::codificar_png(&imagen)?;
                        let nombre = format!(
                            "captura-{}.png",
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .map(|d| d.as_secs())
                                .unwrap_or(0)
                        );
                        pixagent::enviar(pixagent::Encargo {
                            idioma: lengua,
                            raiz: ubicacion.raiz().to_path_buf(),
                            proyecto: None,
                            adjuntos: vec![pixagent::Adjunto::Png { nombre, datos }],
                            texto: String::new(),
                        });
                        Ok(None)
                    }
                    // La zona de las capturas de la clase: a su barra, con
                    // la foto de cuando se pulso.
                    // O la zona que marca el agente («Marcar zona»): a la
                    // pildora.
                    AccionFinal::ZonaGrabacion { imagen, region } => {
                        if agente_global::zona::esperando() {
                            agente_global::zona::llego(Some(imagen));
                        } else {
                            ventana_chat::zona_de_la_clase(Some((region, imagen)));
                        }
                        Ok(None)
                    }
                    otra => {
                        if modo == ModoConfirmacion::ZonaGrabacion {
                            zona_sin_elegir();
                        }
                        ejecutar_accion(otra, &ubicacion, hwnd)
                    }
                });
                if modo == ModoConfirmacion::ZonaGrabacion && resultado.is_err() {
                    zona_sin_elegir();
                }
                if let (Ok(_), Some((m, imagen))) = (&resultado, para_la_clase) {
                    let aviso =
                        captura2::a_la_clase::adjuntar(ubicacion.raiz(), m, imagen, &textos);
                    let _ = bandeja.avisar(&textos.t("app-nombre"), &aviso);
                }
                match resultado {
                    Ok(Some(ruta)) => {
                        pindesk_sistema::informe_de_fallo::paso("captura: hecha");
                        let mut args = fluent_bundle::FluentArgs::new();
                        args.set("ruta", ruta.display().to_string());
                        tracing::info!("{}", textos.t_args("captura-guardada", &args));
                    }
                    Ok(None) => {
                        pindesk_sistema::informe_de_fallo::paso("captura: hecha");
                    }
                    Err(e) => {
                        pindesk_sistema::informe_de_fallo::paso("captura: fallo");
                        let mut args = fluent_bundle::FluentArgs::new();
                        args.set("motivo", format!("{e:#}"));
                        tracing::warn!("{}", textos.t_args("captura-fallo", &args));
                        // Que el usuario lo sepa: antes solo iba al registro y,
                        // con la captura desaparecida sin mas, parecia que la
                        // app se habia parado.
                        let _ = bandeja.avisar(
                            &textos.t("captura-fallo-titulo"),
                            &textos.t("captura-fallo-detalle"),
                        );
                    }
                }
                if overlay::tomar_cierre_solo().is_some() {
                    let _ = bandeja.avisar(
                        &textos.t("captura-fallo-titulo"),
                        &textos.t("captura-cerrada-sola"),
                    );
                }
                Continuar::Si
            }
            // Desde la bandeja (lo normal: de fabrica no tienen atajo, D81) o
            // desde el atajo que el usuario se ponga en el TOML, o con
            // Alt + doble clic central (el cuarto gesto, 2026-09-28), que abre
            // al instante el vivo: nada que capturar antes de ensenarlo.
            _ if matches!(
                comando,
                Some(comandos::Comando::Anotar | comandos::Comando::AnotarCongelada)
            ) || matches!(
                evento,
                Evento::Gesto {
                    boton: BotonGesto::DobleCentral,
                    ..
                }
            ) =>
            {
                let modo = if comando != Some(comandos::Comando::AnotarCongelada) {
                    capa::ModoCapa::Viva
                } else {
                    capa::ModoCapa::Congelada
                };
                let listo = match &mut recursos_overlay {
                    Some(r) => Ok(r),
                    nada => Recursos::nuevos().map(|r| nada.insert(r)),
                };
                if let Some(g) = &gancho {
                    g.suspender(true);
                }
                let capa_hecha = listo.and_then(|r| {
                    capa::ejecutar_capa(
                        r,
                        modo,
                        decision.nivel,
                        config.enganche,
                        Some(ubicacion.raiz().to_path_buf()),
                        hwnd.0 as isize,
                    )
                });
                if let Some(g) = &gancho {
                    g.suspender(false);
                }
                match capa_hecha {
                    // D54: cerrar sin avisar tirando cinco minutos de
                    // anotaciones es el peor fallo posible aqui. Se pregunta
                    // con la capa ya cerrada, para que el cuadro no salga en
                    // la captura.
                    Ok(Some(_))
                        if !pindesk_shell::preguntar(
                            hwnd,
                            &textos.t("capa-guardar-titulo"),
                            &textos.t("capa-guardar-pregunta"),
                        ) =>
                    {
                        tracing::info!("anotacion de pantalla descartada por el usuario");
                    }
                    Ok(Some(imagen)) => {
                        let hecho = preparar_pines(
                            &mut recursos_overlay,
                            &mut pines,
                            &ubicacion,
                            &textos,
                            hwnd,
                            ritmo_video,
                        )
                        .and_then(|p| {
                            let d = pindesk_capture::enumerar_monitores()?;
                            let m = d.principal().context("sin monitor")?.to_owned();
                            p.pinear_imagen_centrada(imagen, &m).map(|_| ())
                        });
                        match hecho {
                            Ok(()) => tracing::info!("anotacion de pantalla pineada"),
                            Err(e) => tracing::warn!(?e, "no se pudo pinear la anotacion"),
                        }
                    }
                    Ok(None) => tracing::info!("capa viva cerrada sin dibujo"),
                    Err(e) => tracing::warn!(?e, "no se pudo abrir la capa viva"),
                }
                Continuar::Si
            }
            // Pinear lo seleccionado en el Explorador (P1.6). NO pasa por
            // el portapapeles: usarlo obligaria a copiar y luego dejarlo
            // pisado, y el usuario perderia lo que tuviera copiado sin que
            // nadie se lo hubiera preguntado.
            _ if comando == Some(comandos::Comando::PinearSeleccion) => {
                let rutas = pindesk_shell::seleccion_del_explorador();
                if rutas.is_empty() {
                    tracing::info!("delante no hay un Explorador con nada seleccionado");
                    return Continuar::Si;
                }
                let hecho = preparar_pines(
                    &mut recursos_overlay,
                    &mut pines,
                    &ubicacion,
                    &textos,
                    hwnd,
                    ritmo_video,
                )
                .and_then(|p| {
                    pinear_portapapeles(p, pindesk_codec::ContenidoPortapapeles::Rutas(rutas))
                });
                match hecho {
                    Ok(cuantos) => tracing::info!(cuantos, "pineada la seleccion del Explorador"),
                    Err(e) => tracing::warn!(?e, "no se pudo pinear la seleccion"),
                }
                Continuar::Si
            }
            // Por el comando, venga del atajo, del menu o del panel de la
            // bandeja: antes se miraba un `ID_PORTAPAPELES` fijo (6) que ya no
            // era el del comando (es el 10), y «Pinear lo copiado» caia en
            // «comando sin accion» (17-oct).
            _ if pide_pinear_lo_copiado(&evento) => {
                // Pinear el portapapeles NO abre overlay: aparece un pin
                // centrado en el monitor del cursor y sin robar el foco
                // (4.4), asi que no interrumpe donde estabas escribiendo.
                // Imagen, archivos o texto, cada uno como lo suyo; sin nada
                // que pinear, la cajita para escribirlo
                // (`pindesk_store::lo_copiado`).
                let contenido = pindesk_codec::leer();
                match (que_hacer_con_lo_copiado(contenido.as_ref()), contenido) {
                    (pindesk_store::lo_copiado::QueHacer::AbrirCaja, _) | (_, None) => {
                        tracing::info!("nada que pinear en el portapapeles: la cajita");
                        // Lo escrito vuelve por
                        // `menu_rapido::tomar_pines_de_texto` (tras el match).
                        menu_rapido::pin_de_texto(hwnd.0 as isize, lengua, ubicacion.clone());
                    }
                    // Los archivos, como al abrirlos con doble clic: un PDF
                    // o un Word en su lector, un audio en el reproductor, una
                    // nota en su editor, una foto o un video como pin.
                    (_, Some(pindesk_codec::ContenidoPortapapeles::Rutas(rutas))) => {
                        abrir_ficheros(
                            rutas,
                            lengua,
                            &ubicacion,
                            &identidad_equipo,
                            &mut recursos_overlay,
                            &mut pines,
                            &textos,
                            hwnd,
                            ritmo_video,
                            false,
                        );
                    }
                    (_, Some(contenido)) => {
                        let hecho = preparar_pines(
                            &mut recursos_overlay,
                            &mut pines,
                            &ubicacion,
                            &textos,
                            hwnd,
                            ritmo_video,
                        )
                        .and_then(|p| pinear_portapapeles(p, contenido));
                        match hecho {
                            Ok(cuantos) => tracing::info!(cuantos, "pineado del portapapeles"),
                            Err(e) => tracing::warn!(?e, "no se pudo pinear el portapapeles"),
                        }
                    }
                }
                Continuar::Si
            }
            // Todo comando del catalogo se atiende arriba; si algo llega
            // hasta aqui es que se anadio una fila y se olvido la accion.
            Evento::Atajo(id) | Evento::Menu(id) => {
                tracing::warn!(id, ?comando, "comando sin accion");
                Continuar::Si
            }
            // Ya atendido por la guarda `modo_overlay` de arriba; queda
            // solo para que el match sea exhaustivo.
            Evento::Gesto { .. } => Continuar::Si,
            // Un pin dejo algo pendiente; el trabajo esta tras el match, en
            // `purgar`. Aqui no hay nada que hacer salvo haber girado.
            Evento::Despertar => Continuar::Si,
            Evento::MostrarGrupo(id_grupo) => {
                match pindesk_capture::enumerar_monitores() {
                    Ok(d) => {
                        let vueltos = pines
                            .as_mut()
                            .map(|p| p.mostrar_grupo(id_grupo, &d))
                            .unwrap_or(0);
                        tracing::info!(id_grupo, vueltos, "grupo mostrado de nuevo");
                    }
                    Err(e) => tracing::warn!(?e, "sin monitores para mostrar el grupo"),
                }
                Continuar::Si
            }
        };
        // Un pin cerrado desde su propio WndProc solo apunta su id; aqui
        // se saca de la lista. Barato: nada que hacer si no cerro ninguno.
        if let Some(p) = &mut pines {
            p.purgar();
            // D132/D144: el lienzo de un pin se abre aqui, fuera del gestor,
            // porque el editor tiene su propio bucle. Mientras dura, lo que
            // pidan otros pines espera en su cola; al cerrar se atiende con
            // otro `purgar` (que puede traer otro lienzo, de ahi el `while`).
            while let Some(pedido) = p.tomar_lienzo() {
                let crate::pines::PedidoLienzo {
                    id,
                    ruta,
                    habia_fichero,
                    escena,
                    fondo,
                } = pedido;
                // F5: las marcas de este lienzo viven junto a su dibujo.
                let _marcas = ventana_editor::marcas::junto_a(&ruta);
                // Las imagenes pegadas en el lienzo del pin, en la carpeta
                // de al lado del dibujo (`imagenes_lienzo`).
                let fotos = imagenes_lienzo::fotos_junto_a(&ruta, &escena);
                let mut pegadas = Vec::new();
                let resultado = ventana_editor::abrir_con_pegadas(
                    escena,
                    config.enganche,
                    decision.nivel,
                    config.rendimiento.medir_fotogramas,
                    Some(fondo),
                    &fotos,
                    &mut pegadas,
                );
                if let Ok((escena, _)) = &resultado
                    && let Err(e) =
                        imagenes_lienzo::guardar_pegadas_junto_a(&ruta, escena, &pegadas)
                {
                    tracing::error!(?e, "no se pudieron guardar las imagenes pegadas del pin");
                }
                p.terminar_lienzo(id, &ruta, habia_fichero, resultado.map(|(e, _)| e));
                p.purgar();
            }
            // Extraer paginas puede haber dejado algunas fuera por el
            // tope. Se avisa AQUI y no en el gestor porque la bandeja vive
            // en este bucle, y callarselo dejaria al usuario contando
            // pines para averiguar que falta la mitad.
            if let Some((hechas, total)) = p.tomar_paginas_extraidas() {
                if hechas < total {
                    let mut args = fluent_bundle::FluentArgs::new();
                    args.set("hechas", hechas.to_string());
                    args.set("total", total.to_string());
                    let _ = bandeja.avisar(
                        &textos.t("aviso-paginas-extraidas"),
                        &textos.t_args("aviso-paginas-extraidas-detalle", &args),
                    );
                }
            }
        }
        // Lo que la bandeja temporal pide abrir como pin (doble clic en una
        // fila): los ficheros como al abrirlos con PinDesk, un texto como
        // pin de texto.
        for pedido in bandeja_temporal::tomar_pines() {
            match pedido {
                bandeja_temporal::PinPedido::Ficheros(rutas) => abrir_ficheros(
                    rutas,
                    lengua,
                    &ubicacion,
                    &identidad_equipo,
                    &mut recursos_overlay,
                    &mut pines,
                    &textos,
                    hwnd,
                    ritmo_video,
                    false,
                ),
                bandeja_temporal::PinPedido::Texto(texto) => {
                    menu_rapido::encolar_pin_de_texto(texto);
                }
            }
        }
        // Lo escrito en la cajita de «Pinear lo copiado» (sale si no habia
        // nada copiado): una nota, o la herramienta de su palabra magica
        // («timer 5m»).
        for texto in menu_rapido::tomar_pines_de_texto() {
            let hecho = preparar_pines(
                &mut recursos_overlay,
                &mut pines,
                &ubicacion,
                &textos,
                hwnd,
                ritmo_video,
            )
            .and_then(|p| {
                let d = pindesk_capture::enumerar_monitores()?;
                let m = d
                    .monitor_en(pindesk_shell::posicion_del_cursor())
                    .or_else(|| d.principal())
                    .context("sin monitor")?
                    .to_owned();
                p.pinear_texto(&texto, &m)
            });
            if let Err(e) = hecho {
                tracing::warn!(?e, "no se pudo sacar el pin de texto");
            }
        }
        // Lo que dijo «mandar al movil» al acabar (pedido `enviar_al_movil`).
        // Ctrl+G con un pin o un visor delante: a su grupo de trabajo. Y lo
        // que dijo la caja del nombre de un grupo, desde su hilo.
        let atajos_de_grupo = grupos_ventanas::tomar_atajos();
        if !atajos_de_grupo.is_empty() {
            let lanzador = grupos_ventanas::Lanzador {
                idioma: lengua,
                ubicacion: ubicacion.clone(),
                opciones: opciones_lienzo,
            };
            for (h, elegir) in atajos_de_grupo {
                let mut cx = grupos_ventanas::Contexto {
                    lanzador: &lanzador,
                    textos: &textos,
                    pines: pines.as_mut(),
                };
                if let Some(aviso) = grupos_ventanas::atender_atajo(&mut cx, h, elegir) {
                    let _ = bandeja.avisar(&textos.t("app-nombre"), &aviso);
                }
            }
        }
        for aviso in grupos_ventanas::tomar_avisos() {
            let _ = bandeja.avisar(&textos.t("app-nombre"), &aviso);
        }
        for aviso in sincronizar::al_movil::tomar_avisos() {
            let _ = bandeja.avisar(&textos.t("app-nombre"), &aviso);
        }
        // Lo que ve el plugin de Flow al buscar, si cambio la cuenta o el
        // catalogo (`puerta_de_flow`).
        puerta_de_flow::al_dia(ubicacion.raiz(), &textos);
        // La sesion se acaba de ir (salir de la cuenta, o el servidor la
        // cerro): la ventana de entrar, sin esperar a que se pida algo.
        let falta = pindesk_cuenta::falta_entrar();
        if falta && !faltaba_entrar {
            hoja_pro::pedir_entrar_otra_vez();
        }
        if !falta && faltaba_entrar {
            ejemplos::al_entrar(true, lengua, ubicacion.clone(), opciones_lienzo);
        }
        faltaba_entrar = falta;
        // Lo que haya vencido mientras tanto. Va AQUI, tras el match y no
        // dentro de `Evento::Despertar`, por lo mismo que `purgar`: el toque
        // del vigia y otro evento cualquiera pueden llegar juntos, y entonces
        // el bucle da una sola vuelta. Mirar una lista vacia no cuesta nada.
        // Mientras falte entrar con la cuenta, no sale ningun pin: lo vencido
        // espera en su lista hasta volver a entrar.
        if !falta {
            atender_recordatorios(
                &mut recursos_overlay,
                &mut pines,
                &ubicacion,
                &textos,
                hwnd,
                ritmo_video,
            );
        }
        // «Abrir» de la tarjeta de un recordatorio: su lista, en Tareas.
        for clave in tarjeta_de_aviso::tomar_abrir() {
            tareas::abrir_en(lengua, ubicacion.clone(), &identidad_equipo, clave);
        }
        if let Some(r) = recursos_overlay.as_mut() {
            let abiertos = pines.as_ref().map_or(0, |p| p.abiertos());
            reposo_captura.vuelta(r, abiertos, hwnd.0 as isize);
        }
        // Los interruptores del panel de la bandeja, tal como quedaron.
        centro_bandeja::publicar(centro_bandeja::Interruptores {
            a_la_vista: if pines_ocultos {
                0
            } else {
                pines.as_ref().map_or(0, |p| p.abiertos())
            },
            ocultos: pines_ocultos,
            pasantes: pines_pasantes,
            silenciados: registrados.is_none(),
        });
        seguir
    });

    // Los servidores de vista previa de Office que se tuvieran sujetos (el
    // pin de Office), sueltos ya: si no, se quedarian minutos en marcha.
    pindesk_shell::vista_previa::soltar_todo(std::time::Duration::from_millis(800));
    tracing::info!("PinDesk terminado limpiamente");
    pindesk_sistema::informe_de_fallo::cerrar_sesion(&carpeta_fallos);
    Ok(())
}

/// Saca a la pantalla lo que se le pidio recordar y le quita la hora.
///
/// **El pin es lo que de verdad avisa**, y el globo va de propina: Windows
/// silencia los globos con la concentracion puesta, en modo presentacion o si
/// el usuario apago las notificaciones, y un recordatorio que solo sale por
/// ahi es un recordatorio que se pierde. Es la misma decision del movil
/// (`pin/RecordatorioReceiver.kt`: «no una notificacion... el pin vuelve a la
/// pantalla»).
///
/// Y acto seguido se le quita la hora al mensaje: si no, la conversacion queda
/// con una alarma fantasma que ya sono y volveria a sonar en el proximo
/// arranque. El movil hace lo mismo poniendo `recuerdaEn = null`.
/// El ajuste «Ahorro de energia» (`[rendimiento] ahorro`), a la interfaz.
fn fijar_ahorro(config: &pindesk_store::Ajustes) {
    use pindesk_store::ajustes::PreferenciaAhorro;
    use pindesk_ui::ahorro::Modo;
    pindesk_ui::ahorro::fijar_modo(match config.rendimiento.ahorro {
        PreferenciaAhorro::Auto => Modo::Automatico,
        PreferenciaAhorro::Siempre => Modo::Siempre,
        PreferenciaAhorro::Nunca => Modo::Nunca,
    });
    // Y el repintado parcial del chat (P8), que va con lo mismo: los dos
    // valen al momento.
    ventana_chat::fijar_repintado_parcial(config.rendimiento.repintado_parcial);
    // Las optimizaciones con nombre y el aviso «va lento» (Android v0.200).
    va_lento::aplicar(
        &config.rendimiento.optimizaciones,
        config.rendimiento.avisar_si_va_lento,
    );
    // La inercia de los planos al soltarlos (Android v0.205).
    pindesk_cad::inercia::fijar(config.rendimiento.inercia_planos);
}

fn atender_recordatorios(
    recursos: &mut Option<Recursos>,
    pines: &mut Option<Pines>,
    ubicacion: &Ubicacion,
    textos: &Catalogo,
    hwnd: windows::Win32::Foundation::HWND,
    ritmo_video: u32,
) {
    let perdidas = llamada::tomar_perdidas();
    let volver = llamada::tomar_volver();
    let vencidos = recordatorios::tomar_vencidos();
    if vencidos.is_empty() && perdidas.is_empty() && volver.is_empty() {
        return;
    }
    // «Volver a llamar en» (B11, v0.98.6): la misma alarma a otra hora y el
    // aviso de cuando, como el `Toast` del movil.
    for v in volver {
        // Una clase del horario: el aviso pospuesto vive en el horario.
        let puesta = if v.mensaje.starts_with(horario::PREFIJO) {
            horario::posponer(ubicacion.raiz(), &v.mensaje, v.cuando_utc_ms);
            Ok(true)
        } else if v
            .mensaje
            .starts_with(pindesk_frase::avisos::PREFIJO_LLAMADA)
        {
            // La llamada de una tarea: otra vez su hora, en la tarea.
            avisos_de_tareas::volver_a_poner(&v.carpeta, &v.mensaje, v.cuando_utc_ms)
        } else {
            recordatorios::volver_a_poner(&v.carpeta, &v.mensaje, v.cuando_utc_ms)
        };
        match puesta {
            Ok(true) => {
                let local = pindesk_shell::entorno::a_local(v.cuando_utc_ms);
                let mut args = fluent_bundle::FluentArgs::new();
                args.set(
                    "hora",
                    recordatorios::cuando_legible(local, pindesk_shell::entorno::ahora_local_ms()),
                );
                let mut aviso = pindesk_shell::aviso::Aviso::sobre_la_bandeja(hwnd);
                if let Err(e) = aviso.mostrar(
                    &textos.t("llamada-titulo"),
                    &textos.t_args("llamada-vuelve-a-las", &args),
                ) {
                    tracing::warn!(?e, "no se pudo avisar de cuando vuelve la llamada");
                }
                ventana_chat::refrescar();
            }
            Ok(false) => tracing::warn!(mensaje = %v.mensaje, "la nota de la llamada ya no esta"),
            Err(e) => tracing::warn!(?e, "no se pudo volver a poner la llamada"),
        }
    }
    // El monitor se busca UNA vez para todos: enumerar monitores es una
    // llamada al sistema y dos recordatorios para el mismo minuto son
    // normales (los de «lo que vencio con el programa cerrado» salen juntos).
    let monitor = pindesk_capture::enumerar_monitores().ok().and_then(|d| {
        d.monitor_en(pindesk_shell::posicion_del_cursor())
            .or_else(|| d.principal())
            .map(|m| m.to_owned())
    });
    let mut aviso = pindesk_shell::aviso::Aviso::sobre_la_bandeja(hwnd);
    let mut hubo = false;
    // Las llamadas secretas que nadie contesto (B11): su pin, como el
    // `pinTexto("Llamada perdida · …")` del movil. El globo ya salio.
    if let Some(monitor) = &monitor {
        for texto in perdidas {
            let pineado = preparar_pines(recursos, pines, ubicacion, textos, hwnd, ritmo_video)
                .and_then(|p| p.pinear_nota(&texto, monitor));
            if let Err(e) = pineado {
                tracing::warn!(?e, "no se pudo sacar el pin de la llamada perdida");
            }
        }
    }
    for v in vencidos {
        let r = v.recordatorio;
        tracing::info!(id = %r.id, "vencio un recordatorio");
        // **Una clase del horario llama por telefono** (17-oct-2026): su
        // tarjeta de llamada, sin pin, globo ni cuaderno que tocar.
        if r.id.starts_with(horario::PREFIJO) {
            horario::sonar(
                ubicacion.raiz(),
                &r,
                textos,
                rotulos_de_la_llamada(textos),
                hwnd.0 as isize,
            );
            continue;
        }
        // **Una nota de voz con hora es una llamada secreta** (B11,
        // `RecordatorioReceiver`): suena como una llamada y el recado se
        // oye por la salida de llamadas. Lo demas, un pin como siempre.
        // **Un aviso previo de una tarea escalonada** (Android `e1d5905a`):
        // su tarjeta, y nada mas (la tarea sigue con su hora).
        if r.id.starts_with(pindesk_frase::avisos::PREFIJO_PREVIO) {
            if let Some(c) = v.carpeta.as_deref() {
                avisos_de_tareas::sonar_previo(c, &r.id, textos, hwnd.0 as isize);
            }
            continue;
        }
        // **Una tarea con hora avisa con su nivel**: la tarjeta llamativa o
        // la llamada. Si no sale (la tarjeta), la notificacion de siempre.
        if r.id.starts_with("tarea:")
            && let Some(carpeta) = v.carpeta.as_deref()
        {
            let respaldo = notificaciones::proyecto_de(carpeta).map(|proyecto| {
                let tarea = pindesk_proyecto::cuaderno::Cuaderno::leer_de(carpeta)
                    .ok()
                    .and_then(|c| tareas::tarea_de_recordatorio(&c, &r.id));
                notificaciones::de_recordatorio(
                    textos,
                    &proyecto,
                    &r.id,
                    tarea.as_ref().map(|(l, i)| (l.as_str(), *i)),
                    &r.texto,
                )
            });
            if avisos_de_tareas::sonar(
                carpeta,
                &r,
                textos,
                rotulos_de_la_llamada(textos),
                hwnd.0 as isize,
                respaldo,
            ) {
                match recordatorios::olvidar(carpeta, &r.id) {
                    Ok(_) => hubo = true,
                    Err(e) => tracing::warn!(?e, "no se pudo quitar la hora ya sonada"),
                }
                continue;
            }
        }
        let secreta = v
            .carpeta
            .as_deref()
            .and_then(|c| llamada::de_un_recordatorio(c, &r.id));
        let es_secreta = secreta.is_some();
        if let Some(l) = secreta {
            llamada::lanzar(l, rotulos_de_la_llamada(textos), hwnd.0 as isize);
        } else if let Some(monitor) = &monitor {
            // De un archivo o una foto: el archivo y el aviso, juntos.
            let archivo = v
                .carpeta
                .as_deref()
                .and_then(|c| recordatorios::archivo_de(c, &r.id));
            let pineado = preparar_pines(recursos, pines, ubicacion, textos, hwnd, ritmo_video)
                .and_then(|p| p.pinear_recordatorio(&r.texto, archivo.as_deref(), monitor));
            if let Err(e) = pineado {
                tracing::warn!(?e, "no se pudo sacar el pin del recordatorio");
            }
        } else {
            tracing::warn!("sin monitor donde sacar el pin del recordatorio");
        }
        // La secreta no dice su recado en un globo: eso es lo secreto.
        // Lo demas, en una notificacion de Windows con «Hecha» (si es una
        // tarea), «+10 min» y «Abrir» (15-oct); si no sale, el globo.
        let proyecto = v.carpeta.as_deref().and_then(notificaciones::proyecto_de);
        if !es_secreta && let Some(proyecto) = proyecto {
            let tarea = v
                .carpeta
                .as_deref()
                .and_then(|c| pindesk_proyecto::cuaderno::Cuaderno::leer_de(c).ok())
                .and_then(|c| tareas::tarea_de_recordatorio(&c, &r.id));
            let toast = notificaciones::de_recordatorio(
                textos,
                &proyecto,
                &r.id,
                tarea.as_ref().map(|(l, i)| (l.as_str(), *i)),
                &r.texto,
            );
            let h = hwnd.0 as isize;
            pindesk_shell::notificacion::mostrar_o(toast, move |t| {
                let hwnd = windows::Win32::Foundation::HWND(h as *mut _);
                let _ = pindesk_shell::aviso::Aviso::sobre_la_bandeja(hwnd)
                    .mostrar(&t.titulo, &t.texto);
            });
        } else if !es_secreta
            && let Err(e) = aviso.mostrar(&textos.t("chat-recordatorio-titulo"), &r.texto)
        {
            tracing::warn!(?e, "no se pudo avisar del recordatorio");
        }
        match &v.carpeta {
            Some(carpeta) => {
                if let Err(e) = recordatorios::olvidar(carpeta, &r.id) {
                    tracing::warn!(?e, "no se pudo quitar la hora ya sonada");
                } else {
                    hubo = true;
                }
            }
            // El proyecto se borro entre que se puso la hora y que llego: no
            // hay cuaderno que tocar, pero el aviso ya salio, que es lo suyo.
            None => tracing::warn!(id = %r.id, "recordatorio sin carpeta conocida"),
        }
    }
    // El chat tiene el reloj de esa burbuja pintado: sin esto seguiria ahi
    // hasta que el usuario entrara y saliera del proyecto.
    if hubo {
        ventana_chat::refrescar();
    }
}

/// Los rotulos de la llamada secreta, traducidos aqui: la ventanita vive en
/// su hilo y el `Catalogo` no cruza hilos.
fn rotulos_de_la_llamada(textos: &Catalogo) -> llamada::Rotulos {
    llamada::Rotulos {
        entrante: textos.t("llamada-entrante"),
        contestar: textos.t("llamada-contestar"),
        colgar: textos.t("llamada-colgar"),
        llamada: textos.t("llamada-titulo"),
        perdida: textos.t("llamada-perdida"),
        volver_en: textos.t("llamada-volver-en"),
        ia: llamada_con_ia::Textos::de(textos),
        barra: llamada::TextosDeLaBarra::de(textos),
    }
}

/// Abre ficheros como «Abrir con PinDesk»: cada uno en lo suyo (una nota en
/// su editor, un documento en su lector, un `.pindesk` en la lista de
/// proyectos y como pines, lo demas como pin).
///
/// Aparte del bucle porque llegan por dos sitios —otra copia del programa
/// (`Evento::AbrirFicheros`) y un pedido `abrir` de tipo `fichero`— y los
/// dos tienen que hacer exactamente lo mismo.
#[allow(clippy::too_many_arguments)]
fn abrir_ficheros(
    rutas: Vec<std::path::PathBuf>,
    lengua: pindesk_store::Idioma,
    ubicacion: &Ubicacion,
    identidad_equipo: &str,
    recursos_overlay: &mut Option<Recursos>,
    pines: &mut Option<Pines>,
    textos: &Catalogo,
    hwnd: windows::Win32::Foundation::HWND,
    ritmo_video: u32,
    tocado: bool,
) {
    // **Tocado no es compartido** (Android 0.254): con `tocado` («Abrir con»,
    // doble clic), lo que PinDesk no ve y los paquetes de proyecto no se
    // pinean como una ficha muda ni se importan sin preguntar: el aviso corto
    // de `abrir_de_paso` (otra aplicacion, guardar, importar el paquete).
    let rutas: Vec<std::path::PathBuf> = if tocado {
        rutas
            .into_iter()
            .filter(|r| {
                let paquete = abrir_de_paso::es_paquete(r);
                let que = pindesk_ui::modo_de_paso::que_hacer_con_lo_tocado(
                    paquete || desde_flow::se_ve_en_pindesk(r),
                    paquete,
                );
                que == pindesk_ui::modo_de_paso::Tocado::DePaso
                    || abrir_de_paso::aviso_sin_visor(hwnd, r, paquete, ubicacion, textos)
            })
            .collect()
    } else {
        rutas
    };
    // Un Word, un libro o un PDF abiertos desde el Explorador
    // («Abrir con», doble clic) se LEEN, en su lector: es lo que
    // se pidio al abrirlos. Como pin solo eran una ficha con su
    // icono, que no se puede leer.
    // Un Markdown, en el editor de notas (no en el navegador).
    let (notas, rutas): (Vec<_>, Vec<_>) = rutas
        .into_iter()
        .partition(|r| destino_de_fichero(r) == DestinoDeFichero::Nota);
    for ruta in notas {
        notas_md::abrir(
            lengua,
            ubicacion.clone(),
            notas_md::Destino::Fichero { ruta },
        );
    }
    // Los Office viejos (.doc, .xls, .ppt), Visio, correos y OpenDocument: en
    // el pin de Office, con la vista previa que Office registra (Office vive
    // solo mientras el pin). Si el equipo no la tiene, su camino de antes.
    let (de_office, rutas): (Vec<_>, Vec<_>) = rutas
        .into_iter()
        .partition(|r| destino_de_fichero(r) == DestinoDeFichero::Office);
    for ruta in &de_office {
        tracing::info!(ruta = %ruta.display(), "al pin de Office");
        pin_office::lanzar(lengua, ubicacion.clone(), ruta);
    }
    let (a_leer, rutas): (Vec<_>, Vec<_>) = rutas
        .into_iter()
        .partition(|r| destino_de_fichero(r) == DestinoDeFichero::Lector);
    for ruta in &a_leer {
        lector::abrir_en_su_lector(lengua, ubicacion, ruta, &pindesk_docs::nombre(ruta));
    }
    // Un audio suena en el reproductor flotante, sin abrir la app (como el
    // Enter sobre un audio en Flow Launcher). Varios a la vez: en fila, uno
    // tras otro en la misma ventanita.
    let (audios, rutas): (Vec<_>, Vec<_>) = rutas
        .into_iter()
        .partition(|r| destino_de_fichero(r) == DestinoDeFichero::Audio);
    if !audios.is_empty() {
        tracing::info!(cuantos = audios.len(), "audios al reproductor flotante");
        ventana_chat::reproducir_flotante_en_fila(
            textos,
            audios
                .into_iter()
                .map(|r| {
                    let titulo = titulo_del_audio(&r);
                    (r, titulo)
                })
                .collect(),
        );
    }
    // Cada ruta cae en el pin que le toque por su extension:
    // imagen, video o ficha de archivo. Eso ya lo decide el
    // gestor, que es quien conoce los tipos.
    // La lista de tareas de un mensaje del chat («Sacar a la pantalla»):
    // no es un fichero, es la ruta que dice de que mensaje es.
    let (listas, rutas): (Vec<_>, Vec<_>) = rutas
        .into_iter()
        .partition(|r| destino_de_fichero(r) == DestinoDeFichero::ListaDelChat);
    // Un `.pindesk` no es un fichero que pinear: es un proyecto
    // entero, y cada hoja suya sale como su propio pin.
    let (proyectos, rutas): (Vec<_>, Vec<_>) = rutas
        .into_iter()
        .partition(|r| destino_de_fichero(r) == DestinoDeFichero::Proyecto);
    // Un lienzo sale como su hoja con el dibujo (`Pines::pinear_lienzo`).
    let (lienzos, sueltos): (Vec<_>, Vec<_>) = rutas
        .into_iter()
        .partition(|r| destino_de_fichero(r) == DestinoDeFichero::Lienzo);
    // Las fotos que solo lee Windows con una extension de la tienda (HEIC,
    // AVIF, RAW...): se leen aqui para que, si falta esa extension, salga
    // un pin que DIGA cual instalar, en vez de la ficha muda del archivo.
    let (de_la_tienda, sueltos): (Vec<_>, Vec<_>) = sueltos
        .into_iter()
        .partition(|r| pindesk_codec::wic::extension_de_la_tienda(r).is_some());
    // Y ademas entra en la LISTA de proyectos, que es donde el
    // usuario lo busca: un `.pindesk` es una conversacion entera.
    // Los pines de sus hojas siguen saliendo, que es lo de antes.
    for ruta in &proyectos {
        let hecho = pindesk_proyecto::Paquete::abrir(ruta)
            .map_err(|e| e.to_string())
            .and_then(|p| {
                pindesk_proyecto::almacen::importar_paquete(ubicacion.raiz(), &p, identidad_equipo)
                    .map_err(|e| e.to_string())
            });
        match hecho {
            Ok(f) => tracing::info!(id = %f.id, nombre = %f.nombre, "proyecto en la lista"),
            Err(e) => tracing::warn!(%e, ruta = %ruta.display(), "no se pudo importar"),
        }
    }
    // Solo audios, notas o documentos: nada que pinear, y los pines (que
    // crean el dispositivo de la GPU la primera vez) ni se tocan.
    if listas.is_empty()
        && proyectos.is_empty()
        && lienzos.is_empty()
        && de_la_tienda.is_empty()
        && sueltos.is_empty()
    {
        return;
    }
    let hecho = preparar_pines(
        recursos_overlay,
        pines,
        ubicacion,
        textos,
        hwnd,
        ritmo_video,
    )
    .and_then(|p| {
        let d = pindesk_capture::enumerar_monitores()?;
        let m = d.principal().context("sin monitor")?.to_owned();
        let mut cuantos = 0;
        for r in &listas {
            // Una tarea sola (su pin pequeño, 17-oct-2026) o la lista entera.
            let hecho = match pines::tarea::tarea_de_ruta(r) {
                Some((v, i)) => p.pinear_tarea_del_chat(v, i, &m),
                None => match pines::herramienta::vinculo_de_ruta(r) {
                    Some(v) => p.pinear_lista_del_chat(v, &m),
                    None => continue,
                },
            };
            match hecho {
                Ok(_) => cuantos += 1,
                Err(e) => tracing::warn!(?e, "no se pudo sacar la lista a la pantalla"),
            }
        }
        for proyecto in &proyectos {
            // Un proyecto que falle no puede llevarse los
            // demas ficheros que venian con el.
            match p.abrir_paquete(proyecto, &m, ubicacion) {
                Ok((hechas, _)) => cuantos += hechas,
                Err(e) => {
                    tracing::warn!(?e, ruta = %proyecto.display(), "proyecto que no se pudo abrir")
                }
            }
        }
        for lienzo in &lienzos {
            match p.pinear_lienzo(lienzo, &m) {
                Ok(_) => cuantos += 1,
                Err(e) => {
                    // Uno que no se entiende sale como lo que es, un fichero:
                    // mejor su ficha que nada.
                    tracing::warn!(?e, ruta = %lienzo.display(), "lienzo que no se pudo pinear");
                    if p.pinear_archivo(lienzo, &m).is_ok() {
                        cuantos += 1;
                    }
                }
            }
        }
        for foto in &de_la_tienda {
            // HEIC, AVIF, RAW...: leidas a la medida del pin, como las demas
            // fotos. Si Windows no puede (falta la extension), el camino de
            // siempre, que dice cual instalar.
            if p.pinear_foto(foto, &m).is_ok() {
                cuantos += 1;
                continue;
            }
            match pindesk_codec::cargar(foto) {
                Ok(img) => match p.pinear_imagen_centrada(img, &m) {
                    Ok(_) => cuantos += 1,
                    Err(e) => {
                        tracing::warn!(?e, ruta = %foto.display(), "no se pudo pinear la foto")
                    }
                },
                Err(e) => {
                    tracing::warn!(%e, ruta = %foto.display(), "foto que Windows no sabe leer");
                    let texto = match e.extension_que_falta() {
                        Some(tienda) => {
                            let mut args = fluent_bundle::FluentArgs::new();
                            args.set("nombre", pindesk_docs::nombre(foto));
                            args.set("extension", tienda);
                            textos.t_args("abrir-falta-extension", &args)
                        }
                        None => e.to_string(),
                    };
                    if p.pinear_nota(&texto, &m).is_ok() {
                        cuantos += 1;
                    }
                }
            }
        }
        if !sueltos.is_empty() {
            cuantos +=
                pinear_portapapeles(p, pindesk_codec::ContenidoPortapapeles::Rutas(sueltos))?;
        }
        Ok(cuantos)
    });
    match hecho {
        Ok(cuantos) => tracing::info!(cuantos, "ficheros abiertos como pines"),
        Err(e) => tracing::warn!(?e, "no se pudieron abrir los ficheros"),
    }
}

/// A donde va un fichero abierto «con PinDesk» (doble clic, «Abrir con»,
/// pedido `abrir`). Puro, por la ruta: [`abrir_ficheros`] lo reparte asi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DestinoDeFichero {
    /// Markdown: al editor de notas.
    Nota,
    /// `.doc`, `.xls`, `.ppt`, Visio, `.msg`, OpenDocument... (no los OOXML)
    /// con previsualizador de Office en el equipo: al pin de Office.
    Office,
    /// PDF, Word, libro: a su lector.
    Lector,
    /// Un audio: al reproductor flotante.
    Audio,
    /// La lista de tareas de un mensaje del chat («Sacar a la pantalla»).
    ListaDelChat,
    /// Un `.pindesk`: a la lista de proyectos y sus hojas como pines.
    Proyecto,
    /// El fichero de un lienzo (el `lienzos/<id>.excalidraw` de un chat que
    /// se saca a la pantalla, o uno de antes abierto con PinDesk): un pin con
    /// la hoja y su dibujo, no la ficha de un «.excalidraw» (21-nov-2026).
    Lienzo,
    /// Lo demas (fotos, videos, cualquier archivo): un pin.
    Pin,
}

fn destino_de_fichero(ruta: &std::path::Path) -> DestinoDeFichero {
    destino_con(ruta, pin_office::se_abre, pin_office::se_previsualiza)
}

/// [`destino_de_fichero`] con la pregunta del pin de Office aparte (si hay
/// previsualizador mira el registro del equipo): asi se prueba sin Office.
///
/// Solo los formatos viejos o no OOXML (`.doc`, `.xls`, `.ppt`, Visio,
/// `.msg`, OpenDocument...) van al pin de Office. Los OOXML (`.docx`,
/// `.xlsx`, `.pptx`) siguen como antes: los abrira el motor nativo.
fn destino_con(
    ruta: &std::path::Path,
    office: impl Fn(&std::path::Path) -> bool,
    previsualiza: impl Fn(&std::path::Path) -> bool,
) -> DestinoDeFichero {
    if notas_md::es_markdown(ruta) {
        DestinoDeFichero::Nota
    } else if office(ruta) {
        DestinoDeFichero::Office
    } else if lector::se_lee_al_tocar_fichero(ruta) {
        DestinoDeFichero::Lector
    } else if pindesk_shell::asociaciones::es_audio(ruta) {
        DestinoDeFichero::Audio
    } else if pines::herramienta::vinculo_de_ruta(ruta).is_some()
        || pines::tarea::tarea_de_ruta(ruta).is_some()
    {
        DestinoDeFichero::ListaDelChat
    } else if crate::recibir::lienzo_suelto::es_lienzo(ruta) {
        // Antes que el paquete: un `.pindesk` que por dentro es el JSON de un
        // lienzo (Android 0.243) es un lienzo; el ZIP sigue al proyecto.
        DestinoDeFichero::Lienzo
    } else if pindesk_proyecto::es_paquete(ruta) {
        DestinoDeFichero::Proyecto
    } else if notas_md::es_texto_para_nota(ruta) {
        // Un texto, un CSV, un JSON, codigo...: al lector de notas, como un
        // Markdown (el usuario, 26-oct-2026), no a la ficha del archivo.
        // Va despues del Lector: un LandXML o unos puntos, al visor 3D.
        DestinoDeFichero::Nota
    } else if visor::se_abre(&pindesk_docs::nombre(ruta)) {
        // Un HTML: al visor de documentos.
        DestinoDeFichero::Lector
    } else if previsualiza(ruta) {
        // Lo demas con previsualizador de Windows: al pin de Office.
        DestinoDeFichero::Office
    } else {
        DestinoDeFichero::Pin
    }
}

/// Lo que se lee en la barra del reproductor: el nombre sin la extension.
fn titulo_del_audio(ruta: &std::path::Path) -> String {
    ruta.file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| pindesk_docs::nombre(ruta))
}

/// **Aurora o el de siempre** (Android 0.220), el color del tema y el dia o
/// la noche: todo junto en `apariencia`.
fn fijar_estilo_color(config: &pindesk_store::Ajustes) {
    apariencia::aplicar(config);
}

#[cfg(test)]
mod pruebas_abrir_ficheros {
    use super::*;
    use std::path::Path;

    #[test]
    fn abrir_cada_fichero_va_a_lo_suyo() {
        let d = |r: &str| destino_de_fichero(Path::new(r));
        assert_eq!(d(r"C:\musica\Cancion.MP3"), DestinoDeFichero::Audio);
        for a in [
            "a.m4a", "b.wav", "c.flac", "d.ogg", "e.opus", "f.aac", "g.wma", "h.amr", "i.3gp",
        ] {
            assert_eq!(d(a), DestinoDeFichero::Audio, "{a}");
        }
        assert_eq!(d("notas.md"), DestinoDeFichero::Nota);
        assert_eq!(d("libro.pdf"), DestinoDeFichero::Lector);
        assert_eq!(d("proyecto.PIXPIN"), DestinoDeFichero::Proyecto);
        // Un lienzo sacado a la pantalla: su hoja con el dibujo, no la ficha
        // de un «.excalidraw» (21-nov-2026).
        assert_eq!(
            d(r"C:\PinDesk\proyectos\p1\lienzos\k7q2m9x3ab.excalidraw"),
            DestinoDeFichero::Lienzo
        );
        assert_eq!(d("Boceto.EXCALIDRAW"), DestinoDeFichero::Lienzo);
        // Un cronograma de Primavera y un presupuesto BC3, a su pagina.
        assert_eq!(d(r"C:\obras\Las Palmas.XER"), DestinoDeFichero::Lector);
        assert_eq!(d("Presupuesto.bc3"), DestinoDeFichero::Lector);
        for f in ["foto.png", "IMG_0001.HEIC", "b.avif", "clip.mp4", "c.tif"] {
            assert_eq!(d(f), DestinoDeFichero::Pin, "{f}");
        }
    }

    #[test]
    fn abrir_office_va_al_pin_de_office_si_hay_previsualizador() {
        let con = |r: &str| {
            destino_con(
                Path::new(r),
                |p| {
                    pin_office::va_al_pin(
                        &pindesk_shell::vista_previa::extension_de(p),
                        true,
                        false,
                    )
                },
                |_| false,
            )
        };
        let sin = |r: &str| destino_con(Path::new(r), |_| false, |_| false);
        for f in [
            "viejo.xls",
            "g.xlsb",
            "Carta.doc",
            "a.rtf",
            "b.odt",
            "c.ods",
            "d.odp",
            "Plano.vsdx",
            "e.vsd",
            "Correo.msg",
            "f.ppt",
            "h.pps",
        ] {
            assert_eq!(con(f), DestinoDeFichero::Office, "{f}");
        }
        // Los OOXML, aunque haya Office, siguen su camino de antes (los
        // abrira el motor nativo): el Word y el PowerPoint a su lector; el
        // Excel, como ficha.
        assert_eq!(con("Informe.docx"), DestinoDeFichero::Lector);
        assert_eq!(con("Clase.pptx"), DestinoDeFichero::Lector);
        assert_eq!(con("Gastos.xlsx"), DestinoDeFichero::Pin);
        // Sin previsualizador (un equipo sin Office): un .doc o un .xls, como
        // ficha; un .ppt, a presentar como antes.
        assert_eq!(sin("Carta.doc"), DestinoDeFichero::Pin);
        assert_eq!(sin("viejo.xls"), DestinoDeFichero::Pin);
        assert_eq!(sin("f.ppt"), DestinoDeFichero::Lector);
        // Caso negativo: con Office tampoco cambian un PDF, una nota, una
        // foto o un CSV.
        assert_eq!(con("libro.pdf"), DestinoDeFichero::Lector);
        assert_eq!(con("notas.md"), DestinoDeFichero::Nota);
        assert_eq!(con("foto.png"), DestinoDeFichero::Pin);
        assert_ne!(con("datos.csv"), DestinoDeFichero::Office);
    }

    #[test]
    fn abrir_caso_negativo_un_video_o_algo_sin_extension_no_va_al_reproductor() {
        let d = |r: &str| destino_de_fichero(Path::new(r));
        assert_ne!(d("pelicula.mp4"), DestinoDeFichero::Audio);
        assert_ne!(
            d("mp3"),
            DestinoDeFichero::Audio,
            "sin punto no es extension"
        );
        assert_ne!(d("cancion.mp3.txt"), DestinoDeFichero::Audio);
    }

    #[test]
    fn abrir_un_audio_lo_titula_sin_extension() {
        assert_eq!(
            titulo_del_audio(Path::new(r"C:\x\Nota de voz 3.m4a")),
            "Nota de voz 3"
        );
        // Caso negativo: un punto en medio no se come el resto del nombre.
        assert_eq!(titulo_del_audio(Path::new("v1.2 final.mp3")), "v1.2 final");
    }

    /// Un WAV de `ms` milisegundos, mono de 16 bits, con un tono casi mudo
    /// (no molesta a quien este trabajando al lado).
    fn wav(ruta: &Path, ms: u32) {
        let hz = 22_050u32;
        let n = hz * ms / 1000;
        let mut datos = Vec::with_capacity(n as usize * 2);
        for i in 0..n {
            let v = ((i as f32 * 440.0 * std::f32::consts::TAU / hz as f32).sin() * 300.0) as i16;
            datos.extend_from_slice(&v.to_le_bytes());
        }
        let mut f = Vec::new();
        f.extend_from_slice(b"RIFF");
        f.extend_from_slice(&(36 + datos.len() as u32).to_le_bytes());
        f.extend_from_slice(b"WAVEfmt ");
        f.extend_from_slice(&16u32.to_le_bytes());
        f.extend_from_slice(&1u16.to_le_bytes()); // PCM
        f.extend_from_slice(&1u16.to_le_bytes()); // mono
        f.extend_from_slice(&hz.to_le_bytes());
        f.extend_from_slice(&(hz * 2).to_le_bytes());
        f.extend_from_slice(&2u16.to_le_bytes());
        f.extend_from_slice(&16u16.to_le_bytes());
        f.extend_from_slice(b"data");
        f.extend_from_slice(&(datos.len() as u32).to_le_bytes());
        f.extend_from_slice(&datos);
        std::fs::write(ruta, f).unwrap();
    }

    /// **De verdad, en el escritorio**: abre dos audios, un GIF y (si se da
    /// en `PINDESK_PROBAR_HEIC`) una foto HEIC como lo haria el Explorador.
    /// Salen el reproductor flotante (que se va solo al acabar los dos
    /// audios) y los pines, que se cierran al acabar la prueba.
    /// `cargo test -p pindesk abrir_de_verdad -- --ignored --nocapture`.
    #[test]
    #[ignore = "abre ventanas de verdad en el escritorio"]
    fn abrir_de_verdad_audios_y_fotos() {
        let dir = std::env::temp_dir().join("pixpin-abrir-de-verdad");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("Primero.wav"), dir.join("Segundo.wav"));
        wav(&a, 2500);
        wav(&b, 2500);
        let rojo = pindesk_codec::ImagenRgba {
            ancho: 160,
            alto: 90,
            pixeles: [220u8, 40, 40, 255].repeat(160 * 90),
        };
        let gif = dir.join("rojo.gif");
        std::fs::write(
            &gif,
            pindesk_codec::codificar_gif(&[rojo], Default::default()).unwrap(),
        )
        .unwrap();
        let mut rutas = vec![a, b, gif];
        match std::env::var("PINDESK_PROBAR_HEIC") {
            Ok(heic) => rutas.push(heic.into()),
            // Sin foto de verdad, un «HEIC» que Windows no entiende: sale el
            // pin que dice que extension instalar.
            Err(_) => {
                let falso = dir.join("IMG_prueba.heic");
                std::fs::write(&falso, b"no es una foto").unwrap();
                rutas.push(falso);
            }
        }
        let ubicacion = rutas::resolver(&dir, &dir.join("appdata"));
        let textos = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let mut recursos = None;
        let mut pines = None;
        abrir_ficheros(
            rutas,
            pindesk_store::Idioma::Espanol,
            &ubicacion,
            "prueba",
            &mut recursos,
            &mut pines,
            &textos,
            windows::Win32::Foundation::HWND::default(),
            33,
            false,
        );
        println!("pines abiertos: {}", pines.is_some());
        // Tiempo para mirar (y hacer una captura); los pines se quedan
        // mientras, y bombear mensajes los deja pintarse.
        let hasta = std::time::Instant::now() + std::time::Duration::from_secs(9);
        while std::time::Instant::now() < hasta {
            pindesk_shell::overlay::bombear_pendientes();
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        drop(pines);
    }
}

/// Recursos y Pines comparten creacion perezosa: los pines necesitan el
/// dispositivo y el motor que viven en los recursos del overlay.
fn preparar_pines<'a>(
    recursos: &mut Option<Recursos>,
    pines: &'a mut Option<Pines>,
    ubicacion: &Ubicacion,
    textos: &Catalogo,
    hwnd_app: windows::Win32::Foundation::HWND,
    ritmo_video_ms: u32,
) -> Result<&'a mut Pines> {
    if pines.is_none() {
        let r = match recursos {
            Some(r) => r,
            nada => nada.insert(Recursos::nuevos()?),
        };
        *pines = Some(Pines::nuevos(
            ubicacion.raiz(),
            r.d3d(),
            r.motor(),
            textos.t("pin-no-encontrado"),
            textos_del_pin(textos),
            textos.t("pin-eliminar-confirmar"),
            textos.t("pin-sin-codec"),
            hwnd_app,
            // Sin soporte de video en el dispositivo (D66) no hay reproductor:
            // los videos se ensenan como documento.
            r.dispositivo().soporta_video().then_some(ritmo_video_ms),
        )?);
    }
    Ok(pines.as_mut().expect("recien comprobado o creado"))
}

/// Lee el texto de una imagen y lo devuelve ya puesto en orden.
///
/// Las lineas llegan del sistema SIN orden de lectura: agruparlas en
/// parrafos y columnas es lo que hace que el texto pegado se parezca al
/// que se veia, en vez de a una lista de renglones sueltos.
///
/// Esta a comun porque lo usan las dos vias que leen texto: una zona de la
/// pantalla y un pin ya hecho. Dos copias de esto acabarian dando
/// resultados distintos para la misma imagen.
pub fn texto_de_imagen(imagen: &pindesk_codec::ImagenRgba) -> Result<String> {
    let lineas = pindesk_ocr::reconocer(imagen.ancho, imagen.alto, &imagen.pixeles)
        .context("no se pudo reconocer el texto")?;
    Ok(texto_de_lineas(lineas))
}

/// Pone en orden de lectura unas lineas YA reconocidas.
///
/// Separado de la lectura para poder reusar un reconocimiento que ya se
/// pago: reconocer la misma imagen dos veces son entre 170 y 670
/// milisegundos de raton trabado por lo mismo.
pub fn texto_de_lineas(lineas: Vec<pindesk_ocr::Linea>) -> String {
    pindesk_geom::parrafos::a_texto(&pindesk_geom::parrafos::agrupar(
        lineas
            .into_iter()
            .map(|l| pindesk_geom::parrafos::LineaTexto {
                caja: l.caja,
                texto: l.texto,
            })
            .collect(),
    ))
}

/// Las etiquetas del menu del pin, traducidas de una vez.
pub(crate) fn textos_del_pin(textos: &Catalogo) -> pindesk_pin::TextosPin {
    pindesk_pin::TextosPin {
        copiar: textos.t("pin-copiar"),
        guardar_como: textos.t("pin-guardar-como"),
        exportar: textos.t("compartir-exportar"),
        abrir_ubicacion: textos.t("pin-abrir-ubicacion"),
        tamano_original: textos.t("pin-tamano-original"),
        grupo: textos.t("pin-grupo"),
        sin_grupo: textos.t("pin-sin-grupo"),
        colores: [
            textos.t("pin-color-rojo"),
            textos.t("pin-color-naranja"),
            textos.t("pin-color-ambar"),
            textos.t("pin-color-verde"),
            textos.t("pin-color-cian"),
            textos.t("pin-color-azul"),
            textos.t("pin-color-violeta"),
            textos.t("pin-color-rosa"),
        ],
        reproducir: textos.t("pin-reproducir"),
        pausar: textos.t("pin-pausar"),
        sonido: textos.t("pin-sonido"),
        dejar_pasar_clic: textos.t("pin-dejar-pasar-clic"),
        copiar_texto: textos.t("pin-copiar-texto"),
        abrir_en_lienzo: textos.t("pin-abrir-en-lienzo"),
        congelar: textos.t("pin-congelar"),
        manejar: textos.t("pin-manejar"),
        dejar_de_manejar: textos.t("pin-dejar-de-manejar"),
        pagina_siguiente: textos.t("pin-pagina-siguiente"),
        pagina_anterior: textos.t("pin-pagina-anterior"),
        extraer_pagina: textos.t("pin-extraer-pagina"),
        extraer_todas: textos.t("pin-extraer-todas"),
        ocultar_grupo: textos.t("pin-ocultar-grupo"),
        cerrar: textos.t("pin-cerrar"),
        eliminar: textos.t("pin-eliminar"),
        no_encontrado: textos.t("pin-no-encontrado"),
        convertir_en: textos.t("pin-convertir-en"),
        herramientas: [
            textos.t("pin-herramienta-temporizador"),
            textos.t("pin-herramienta-cronometro"),
            textos.t("pin-herramienta-tareas"),
            textos.t("pin-herramienta-contador"),
            textos.t("pin-herramienta-gastos"),
            textos.t("pin-herramienta-pizarra"),
            textos.t("pin-herramienta-ruleta"),
            textos.t("pin-herramienta-lienzo"),
            textos.t("pin-herramienta-hoja"),
        ],
        fondo_pizarra: textos.t("pin-fondo-pizarra"),
        colores_pizarra: [
            textos.t("pin-pizarra-blanca"),
            textos.t("pin-pizarra-negra"),
            textos.t("pin-pizarra-azul"),
            textos.t("pin-pizarra-verde"),
        ],
        pautas_pizarra: [
            textos.t("pin-pauta-lisa"),
            textos.t("pin-pauta-cuadros"),
            textos.t("pin-pauta-rayas"),
            textos.t("pin-pauta-columnas"),
            textos.t("pin-pauta-puntos"),
        ],
        // v2-pines: la barra, el menu y el panel «Pines abiertos».
        v2: pines::textos_v2(textos),
    }
}

/// Lo que hay que hacer con lo leido del portapapeles
/// (`pindesk_store::lo_copiado`).
fn que_hacer_con_lo_copiado(
    c: Option<&pindesk_codec::ContenidoPortapapeles>,
) -> pindesk_store::lo_copiado::QueHacer {
    use pindesk_codec::ContenidoPortapapeles as C;
    use pindesk_store::lo_copiado::{Copiado, que_hacer};
    que_hacer(match c {
        None => Copiado::Nada,
        Some(C::Imagen(i)) => Copiado::Imagen {
            ancho: i.ancho,
            alto: i.alto,
        },
        Some(C::Rutas(r)) => Copiado::Rutas(r.len()),
        Some(C::Texto(t)) => Copiado::Texto(t),
    })
}

/// Si el evento es «Pinear lo copiado» (`Comando::PinearPortapapeles`),
/// llegue por su atajo, por el menu o por el panel de la bandeja: los tres
/// traen el identificador del comando en el catalogo.
fn pide_pinear_lo_copiado(evento: &Evento) -> bool {
    matches!(evento, Evento::Atajo(id) | Evento::Menu(id)
        if comandos::Comando::desde_id(*id) == Some(comandos::Comando::PinearPortapapeles))
}

/// Crea un pin por cada cosa del portapapeles, en el monitor del cursor.
/// Devuelve cuantos nacieron: varias rutas copiadas dan varias fichas.
fn pinear_portapapeles(
    pines: &mut Pines,
    contenido: pindesk_codec::ContenidoPortapapeles,
) -> Result<usize> {
    use pindesk_codec::ContenidoPortapapeles as C;

    let disposicion = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let cursor = pindesk_shell::posicion_del_cursor();
    let monitor = disposicion
        .monitor_en(cursor)
        .or_else(|| disposicion.principal())
        .context("sin monitor donde pinear")?
        .to_owned();

    match contenido {
        C::Imagen(img) => {
            pines.pinear_imagen_centrada(img, &monitor)?;
            Ok(1)
        }
        C::Texto(t) => {
            // Una palabra magica sola saca su herramienta y una tabla pegada
            // sale como tabla (C3, L3); lo demas, nota.
            pines.pinear_texto(&t, &monitor)?;
            Ok(1)
        }
        C::Rutas(rutas) => {
            let mut hechas = 0;
            for r in rutas {
                // Una foto es una foto: se pinea como imagen y no como la
                // ficha de un archivo. Se decide leyendola, porque las del
                // movil no traen extension por la que guiarse. Primero el
                // camino rapido (leida a la medida del pin, copiada tal cual
                // al almacen: `pines::foto`); si Windows no sabe leerla, el
                // de siempre.
                if r.is_file() {
                    match pines.pinear_foto(&r, &monitor) {
                        Ok(_) => {
                            hechas += 1;
                            continue;
                        }
                        Err(e) => tracing::debug!(?e, ruta = ?r, "sin camino rapido de foto"),
                    }
                }
                if r.is_file()
                    && let Ok(img) = pindesk_codec::cargar(&r)
                {
                    match pines.pinear_imagen_centrada(img, &monitor) {
                        Ok(_) => hechas += 1,
                        Err(e) => tracing::warn!(?e, ruta = ?r, "no se pudo pinear la imagen"),
                    }
                    continue;
                }
                // Una ruta que falle no puede impedir que las demas se
                // pineen: se registra y se sigue.
                match pines.pinear_archivo(&r, &monitor) {
                    Ok(()) => hechas += 1,
                    Err(e) => tracing::warn!(?e, ruta = ?r, "no se pudo pinear el archivo"),
                }
            }
            Ok(hechas)
        }
    }
}

/// La escala del monitor que contiene la region; la del principal si no
/// toca ninguno; 100 como ultimo recurso si no se pueden enumerar.
fn escala_del_monitor(region: pindesk_geom::Rect) -> u32 {
    match pindesk_capture::enumerar_monitores() {
        Ok(d) => d
            .monitores()
            .iter()
            .find(|m| m.area.interseccion(region).is_some())
            .or_else(|| d.principal())
            .map_or(100, |m| m.escala_por_cien),
        Err(_) => 100,
    }
}

/// Cuenta las capturas de texto pedidas: cada una se queda con su numero y
/// solo copia si al acabar sigue siendo la ultima. Sin esto, dos capturas
/// seguidas podian acabar al reves y dejar en el portapapeles la vieja.
static CAPTURAS_DE_TEXTO: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Si lo leido para la captura `turno` sigue valiendo: solo la ultima pedida.
fn sigue_vigente(turno: u64, ultima: u64) -> bool {
    turno == ultima
}

/// Lee el texto de una captura en otro hilo y lo copia al acabar, si nadie
/// pidio otra mientras tanto.
fn copiar_texto_aparte(imagen: pindesk_codec::ImagenRgba) {
    use std::sync::atomic::Ordering;
    let turno = CAPTURAS_DE_TEXTO.fetch_add(1, Ordering::SeqCst) + 1;
    let lanzado = std::thread::Builder::new()
        .name("captura-texto".into())
        .spawn(move || {
            // El OCR de Windows es WinRT: el hilo necesita su COM.
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let leido = texto_de_imagen(&imagen);
            if !sigue_vigente(turno, CAPTURAS_DE_TEXTO.load(Ordering::SeqCst)) {
                tracing::info!(turno, "texto de una captura vieja; se descarta");
                return;
            }
            match leido {
                Err(e) => tracing::warn!(?e, "no se pudo reconocer el texto de la zona"),
                Ok(texto) if texto.trim().is_empty() => {
                    tracing::info!("no se leyo texto en la zona elegida");
                }
                Ok(texto) => match pindesk_codec::copiar_texto(&texto) {
                    Ok(()) => tracing::info!(largo = texto.len(), "texto copiado"),
                    Err(e) => tracing::warn!(?e, "no se pudo copiar el texto"),
                },
            }
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar la lectura del texto");
    }
}

/// **La zona de la captura se cancelo**: a quien la pidio (el agente o la
/// clase), sin ella.
fn zona_sin_elegir() {
    if agente_global::zona::esperando() {
        agente_global::zona::llego(None);
    } else {
        ventana_chat::zona_de_la_clase(None);
    }
}

/// Ejecuta la accion que el overlay decidio. Devuelve la ruta si se guardo.
fn ejecutar_accion(
    accion: AccionFinal,
    ubicacion: &Ubicacion,
    hwnd: windows::Win32::Foundation::HWND,
) -> Result<Option<std::path::PathBuf>> {
    match accion {
        AccionFinal::Nada => Ok(None),
        // Reconocer el texto del recorte y copiarlo. Las lineas llegan sin
        // orden de lectura: agruparlas en parrafos y columnas es lo que
        // hace que el texto pegado se parezca al que se veia.
        //
        // En un hilo: reconocer tarda de 0,2 a 1,5 s (mas la primera vez con
        // Indra), y en el bucle principal eso congelaba los pines, la
        // bandeja y los atajos mientras tanto.
        AccionFinal::Texto(imagen) => {
            copiar_texto_aparte(imagen);
            Ok(None)
        }
        AccionFinal::Guardar(imagen) => {
            let ruta = ruta_captura_libre(ubicacion)?;
            pindesk_codec::guardar(&imagen, &ruta, pindesk_codec::FormatoImagen::Png)?;
            automatizaciones::motor::al_capturar(&ruta);
            Ok(Some(ruta))
        }
        AccionFinal::Copiar { .. }
        | AccionFinal::Pinear { .. }
        | AccionFinal::Scroll { .. }
        | AccionFinal::Gif { .. }
        | AccionFinal::PinEnVivo { .. }
        | AccionFinal::ZonaGrabacion { .. }
        | AccionFinal::PixAgent(_)
        | AccionFinal::AlChat { .. } => {
            // El bucle los intercepta antes de llamar aqui, porque necesitan
            // el gestor o los recursos de captura; llegar seria un error de
            // cableado.
            tracing::warn!("una accion diferida llego a ejecutar_accion; se ignora");
            Ok(None)
        }
        AccionFinal::GuardarComo(imagen) => {
            match pindesk_shell::guardar::pedir_ruta_guardado(
                hwnd,
                "captura.png",
                pindesk_shell::guardar::Formatos::Imagen,
            ) {
                None => Ok(None), // cancelado: la imagen se descarta sin drama
                Some(ruta) => {
                    let formato = ruta
                        .extension()
                        .and_then(|e| e.to_str())
                        .and_then(pindesk_codec::FormatoImagen::por_extension)
                        .unwrap_or(pindesk_codec::FormatoImagen::Png);
                    pindesk_codec::guardar(&imagen, &ruta, formato)?;
                    Ok(Some(ruta))
                }
            }
        }
    }
}

/// La ruta libre de una captura nueva en la carpeta de capturas:
/// `captura-AAAAMMDD-HHMMSS.png` con la hora local.
///
/// Antes era `captura-NNNN.png` con el primer numero libre, pero el numero
/// se reutilizaba al borrar y, con la galeria que viaja entre aparatos, el
/// nombre es la clave de cada captura en todos (ver
/// `galeria_capturas::ruta_nueva_en`).
fn ruta_captura_libre(ubicacion: &Ubicacion) -> Result<std::path::PathBuf> {
    let carpeta = ubicacion.raiz().join("capturas");
    std::fs::create_dir_all(&carpeta)?;
    Ok(galeria_capturas::ruta_nueva_en(
        &carpeta,
        pindesk_shell::entorno::ahora_local_ms(),
    ))
}

/// Cuantos dias de registro se guardan: los de antes se borran solos (antes
/// la carpeta crecia sin fin).
const DIAS_DE_REGISTRO: usize = 14;

/// **Si una familia de formatos se ofrece a Windows**: la que no depende de
/// ninguna funcion, o la de una funcion que el catalogo deja ver (en la
/// edicion restringida, lo escondido no se registra; en la completa, todo).
pub(crate) fn formato_a_la_vista(f: &pindesk_docs::formatos::Familia) -> bool {
    f.funcion.id().is_none_or(pindesk_cuenta::ve)
}

/// Registro rotativo diario junto a los ajustes. Nada sale del equipo.
/// **Refleja en el registro de Windows lo que digan los ajustes** (el paso 5
/// del arranque): «Abrir con», las aplicaciones predeterminadas y el arranque
/// con Windows. Tras el primer fotograma (`tras_el_primer_fotograma`).
fn reflejar_en_el_registro(
    abrir_con: bool,
    con_windows: bool,
    portable: bool,
    ruta_exe: &std::path::Path,
) {
    // Salir en «Abrir con» para imagenes y videos. Se hace en cada
    // arranque porque es idempotente y porque el ejecutable puede haberse
    // movido: en modo portable la carpeta entera cambia de sitio, y una
    // orden que apunta a donde ya no esta el .exe es peor que no salir en
    // la lista.
    //
    // Solo se OFRECE, no se queda con las extensiones: eso ultimo es de lo
    // que mas molesta de un programa, y ademas Windows lo deshace y avisa.
    // Y como app de imagenes y videos en Configuracion → Aplicaciones
    // predeterminadas (`asociaciones`): ahi el usuario la hace la de siempre
    // con un boton, y todo se abre como pin.
    if abrir_con {
        if let Err(e) = pindesk_shell::asociaciones::registrar(ruta_exe, &formato_a_la_vista) {
            tracing::warn!(?e, "no se pudo registrar PinDesk para sus formatos");
        }
    } else {
        pindesk_shell::asociaciones::quitar();
    }
    let inscripcion = if abrir_con {
        pindesk_shell::abrir_con::inscribir(ruta_exe)
    } else {
        // Apagarlo BORRA lo escrito, no solo deja de escribir: si no, el
        // rastro se quedaria ahi para siempre y el interruptor no serviria
        // de nada a quien va en modo portable.
        pindesk_shell::abrir_con::desinscribir(ruta_exe)
    };
    if let Err(e) = inscripcion {
        tracing::warn!(?e, activo = abrir_con, "no se pudo tocar «Abrir con»");
    }
    match arranque::establecer(con_windows, portable, ruta_exe) {
        Ok(()) => {}
        Err(arranque::ErrorArranque::ModoPortable) => {
            // No es un fallo: es la regla del modo portable funcionando. Se
            // deja constancia para que nadie piense que la casilla esta rota.
            tracing::info!(
                "arranque con Windows ignorado: en modo portable no se toca el registro"
            );
        }
        Err(e) => tracing::warn!(?e, "no se pudo aplicar el arranque con Windows"),
    }
}

/// **Las caches del proceso que se recortan con poca memoria**
/// (`pindesk_nivel::presion::registrar`, 3-dic-2026): las que no son de
/// ningun hilo de ventana (las de cada ventana las recorta su bucle). Solo
/// saben vaciarse: no llevan cuenta de uso, y con el aviso «a la mitad» se
/// quedan. Lo que venga despues (la cache de Markdown del chat) se apunta
/// igual, con su `a_la_mitad` si la sabe.
fn apuntar_caches_del_proceso() {
    use pindesk_nivel::presion::{Recortable, registrar};
    registrar(Recortable::nuevo("revit.fichas", ficha_revit::vaciar, None));
    registrar(Recortable::nuevo(
        "lecciones",
        lecciones::almacen::vaciar,
        None,
    ));
}

fn iniciar_registro(ubicacion: &Ubicacion) -> tracing_appender::non_blocking::WorkerGuard {
    use tracing_appender::rolling::{RollingFileAppender, Rotation};
    let dir = ubicacion.raiz().join("registros");
    let _ = std::fs::create_dir_all(&dir);
    // Los mismos nombres de siempre (`pindesk.log.AAAA-MM-DD`), y solo los
    // ultimos [`DIAS_DE_REGISTRO`].
    let fichero = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("pindesk.log")
        .max_log_files(DIAS_DE_REGISTRO)
        .build(&dir)
        .unwrap_or_else(|_| tracing_appender::rolling::daily(&dir, "pindesk.log"));
    let (escritor, guardia) = tracing_appender::non_blocking(fichero);
    tracing_subscriber::fmt()
        .with_writer(escritor)
        .with_ansi(false)
        .init();
    guardia
}

#[cfg(test)]
mod pruebas_bandeja {
    use super::*;

    #[test]
    fn solo_copia_la_ultima_captura_de_texto() {
        assert!(sigue_vigente(3, 3));
        assert!(!sigue_vigente(2, 3), "otra captura la adelanto");
    }

    #[test]
    fn pinear_lo_copiado_se_atiende_por_su_comando() {
        let id = comandos::Comando::PinearPortapapeles.id();
        assert!(pide_pinear_lo_copiado(&Evento::Atajo(id)));
        assert!(pide_pinear_lo_copiado(&Evento::Menu(id)));
        // El 6 fijo de antes es «repetir la ultima region», no esto.
        assert_ne!(id, 6);
        assert!(!pide_pinear_lo_copiado(&Evento::Atajo(6)));
        assert!(!pide_pinear_lo_copiado(&Evento::Menu(
            comandos::Comando::Pinear.id()
        )));
        assert!(!pide_pinear_lo_copiado(&Evento::Despertar));
    }

    /// Los ids de todas las entradas del menu del icono, submenus incluidos.
    fn ids_del_menu(v: &[pindesk_shell::menu_rico::EntradaRica]) -> Vec<u32> {
        let mut r = Vec::new();
        for e in v {
            if e.hijas.is_empty() {
                if e.id != 0 {
                    r.push(e.id);
                }
            } else {
                r.extend(ids_del_menu(&e.hijas));
            }
        }
        r
    }

    #[test]
    fn el_menu_del_icono_es_corto_con_atajos_y_grupos_ocultos() {
        let atajo = |c: comandos::Comando| {
            (c == comandos::Comando::CapturarRegion).then(|| "Ctrl+Alt+X".to_string())
        };
        let ocultos = vec![(3, "● Verde (2)".to_string())];
        let grupos = vec![
            ("Obra · 3".to_string(), true),
            ("Tesis · 2".to_string(), false),
        ];
        let v = entradas_de_bandeja(
            |clave| clave.to_string(),
            Default::default(),
            atajo,
            &grupos,
            &ocultos,
        );
        let ids = ids_del_menu(&v);
        for id in &ids {
            assert_eq!(ids.iter().filter(|x| *x == id).count(), 1, "{id}");
        }
        assert!(ids.contains(&ID_GALERIA_CAPTURAS));
        assert!(ids.contains(&ID_GRUPOS_VENTANAS));
        assert!(ids.contains(&ID_GUARDAR_GRUPO_NUEVO));
        // Los grupos de trabajo, en su submenu: el abierto con ✓.
        let sub = v
            .iter()
            .find(|e| e.texto == "bandeja-menu-grupos")
            .expect("sin submenu de grupos");
        assert_eq!(sub.hijas[0].texto, "Obra · 3");
        assert!(sub.hijas[0].marcada && !sub.hijas[1].marcada);
        assert_eq!(
            pindesk_store::menu_del_icono::grupo_de_id(sub.hijas[1].id),
            Some(1)
        );
        // Sin grupos: la linea apagada y guardar, sin el gestor.
        let sin = entradas_de_bandeja(|c| c.to_string(), Default::default(), atajo, &[], &[]);
        let sub = sin
            .iter()
            .find(|e| e.texto == "bandeja-menu-grupos")
            .expect("sin submenu de grupos");
        assert!(sub.hijas[0].apagada && sub.hijas[0].id == ID_SIN_GRUPOS);
        assert!(!ids_del_menu(&sin).contains(&ID_GRUPOS_VENTANAS));
        assert!(ids.contains(&(pindesk_shell::ventana::ID_MENU_GRUPO_BASE + 3)));
        // Lo que ya esta en el panel, el menu rapido o PinDesk no sale.
        for fuera in [
            ID_TIMELINE,
            ID_TAREAS,
            ID_FIGURAS,
            ID_WIDGET_HOY,
            ID_VENTANA_EDITOR,
        ] {
            assert!(!ids.contains(&fuera), "{fuera}");
        }
        // El atajo va a la derecha, tras un tabulador.
        assert_eq!(v[0].texto, "bandeja2-capturar\tCtrl+Alt+X");
        // Salir, el ultimo.
        assert_eq!(ids.last(), Some(&comandos::Comando::Salir.id()));
    }
}
