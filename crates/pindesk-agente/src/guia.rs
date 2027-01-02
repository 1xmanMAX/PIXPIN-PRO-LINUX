//! **La guia de herramientas que el agente consulta** (Android
//! `GuiaDeHerramientas` y `FichasDeHerramientas`, 31-dic-2026; el dueno:
//! «algo como un MCP… que pueda rapidamente ver como usarlas y comprobar su
//! trabajo»). Como la lista de herramientas de un servidor MCP, pero dentro:
//! el nombre, para que es y los parametros salen de [`registro`] (lo mismo que
//! se le manda al modelo) y aqui va lo que el catalogo no dice: donde esta, un
//! ejemplo, que hacer si falla y con que se comprueba.
//!
//! **No engorda el prompt**: al modelo le va solo [`GUIA`] con un indice de una
//! linea. La misma guia le dice al planificador que otra via hay cuando una
//! falla ([`que_hacer`]).
//!
//! **Al anadir una herramienta al registro hay que ponerle su ficha**: lo mira
//! una prueba de aqui, y la de `pindesk-ia/tests/guia_del_agente.rs` comprueba
//! que los ejemplos valen para el esquema de verdad.

use serde_json::Value;

use crate::app::App;
use crate::registro::{self, Herramienta};
use crate::texto::llano;

/// El nombre de la accion.
pub const GUIA: &str = "guia_de_herramientas";

/// **La ficha de una herramienta.**
#[derive(Debug, Clone, Copy)]
pub struct Ficha {
    pub id: &'static str,
    pub para: &'static str,
    /// Que tiene que estar delante (vacio: nada).
    pub donde: &'static str,
    /// Los argumentos de una llamada, en JSON.
    pub ejemplo: &'static str,
    /// Con que se ve que quedo.
    pub comprobar: &'static str,
    /// Otras maneras de pedirlo.
    pub claves: &'static str,
    /// Que hacer ante un error, por un trozo de su mensaje en llano (vacio:
    /// cualquier otro).
    pub si_falla: &'static [(&'static str, &'static str)],
}

const fn f(
    id: &'static str,
    para: &'static str,
    ejemplo: &'static str,
    comprobar: &'static str,
    claves: &'static str,
    si_falla: &'static [(&'static str, &'static str)],
) -> Ficha {
    Ficha {
        id,
        para,
        donde: "",
        ejemplo,
        comprobar,
        claves,
        si_falla,
    }
}

const fn en(donde: &'static str, mut x: Ficha) -> Ficha {
    x.donde = donde;
    x
}

const LEE: &str = "solo lee: su resultado es la respuesta";
const COMPROBADO: &str = "su resultado trae «Comprobado» con lo releído";
const SE_VE: &str = "ventanas_abiertas dice que está delante";
const RESULTADO: &str = "el resultado dice lo que se hizo";

const CUAL: (&str, &str) = (
    "no hay ningun",
    "buscar con una o dos palabras del nombre, y repite con el nombre exacto",
);
const VER_TAREAS: (&str, &str) = (
    "",
    "consultar_tareas para ver su texto y su lista exactos, y repite con ellos",
);
const VER_CHATS: (&str, &str) = (
    "",
    "buscar con el nombre del chat para ver cómo se llama, y repite",
);

/// **Las fichas**, una por fila del registro.
pub const FICHAS: &[Ficha] = &[
    // ---- anotar y cambiar
    f(
        "anotar_documento",
        "Poner una nota, resaltar, subrayar, tachar, encerrar o señalar en un documento, abierto o no",
        r#"{"archivo":"contrato","tipo":"resaltar","texto":"plazo de entrega"}"#,
        COMPROBADO,
        "anota escribe nota encima marca señala resalta subraya encierra rodea flecha comentario pdf plano foto word excel",
        &[
            (
                "no aparece",
                "localizar_en_documento o leer_documento para ver cómo está escrito y repite con ese texto; si no sale, tipo=nota con «nota» y sin «texto»",
            ),
            CUAL,
            (
                "falta tipo",
                "repite con «tipo» (nota, resaltar, subrayar, encerrar…)",
            ),
            (
                "necesita",
                "nota_en_chat en el chat del documento, diciendo a qué se refiere",
            ),
            (
                "",
                "abrir_documento y repite; o nota_en_chat diciendo a qué se refiere",
            ),
        ],
    ),
    f(
        "proponer_cambios",
        "Cambiar celdas o textos de un Excel, CSV, Word, texto o Markdown en una copia que el usuario acepta",
        r#"{"archivo":"presupuesto","cambios":["B3 = 150"]}"#,
        COMPROBADO,
        "edita corrige cambia word excel csv documento texto reemplaza celda valor",
        &[
            (
                "tal cual",
                "leer_documento para copiar el texto exacto y repite",
            ),
            (
                "anotado encima",
                "anotar_documento: pon el cambio como nota encima",
            ),
            ("se cambian celdas", "repite con cambios como «B3 = 150»"),
            (
                "se cambia texto",
                "repite con cambios como «antes => después»",
            ),
            ("ninguna hoja", "repite con el nombre exacto de la hoja"),
            CUAL,
        ],
    ),
    en(
        "una tabla o un Excel",
        f(
            "cambiar_celda",
            "Cambiar una celda de la tabla o el Excel que se ve",
            r#"{"celda":"B3","valor":"150"}"#,
            COMPROBADO,
            "celda corrige cambia valor excel hoja tabla csv",
            &[(
                "",
                "proponer_cambios con el nombre del archivo y «B3 = 150»; o anotar_documento con la nota junto a la celda",
            )],
        ),
    ),
    en(
        "una nota",
        f(
            "escribir_en_la_nota",
            "Añadir o cambiar texto en la nota que se ve",
            r#"{"texto":"- Llamar a Ana","donde":"final"}"#,
            COMPROBADO,
            "escribe añade apunta nota texto corrige frase editar",
            &[
                (
                    "tal cual",
                    "repite con el trozo como está escrito en la nota; o añádelo al final sin «buscar»",
                ),
                ("archivo", "proponer_cambios con «antes => después»"),
                ("", "nota_en_chat, o nota_nueva si no hay nota"),
            ],
        ),
    ),
    f(
        "marcar_en_imagen",
        "Marcar algo visual por los píxeles de la captura",
        r#"{"forma":"circulo","desde":"captura","cx":320,"cy":210,"radio":40}"#,
        RESULTADO,
        "pegatina simbolo foto visual pixeles rodea",
        &[
            (
                "captura",
                "ver_pantalla otra vez y usa los píxeles de esa captura",
            ),
            ("", "anotar_documento con el texto de al lado"),
        ],
    ),
    // ---- mirar
    f(
        "ver_pantalla",
        "Mirar una captura de la ventana de delante",
        r#"{"rejilla":true}"#,
        LEE,
        "mira imagen captura foto comprobar ver",
        &[("", "arbol_de_la_pantalla o leer_documento")],
    ),
    f(
        "acercar",
        "Mirar de cerca una zona de la captura",
        r#"{"celda":"C7"}"#,
        LEE,
        "acerca zoom detalle pequeño lupa",
        &[("", "ver_pantalla otra vez y repite con sus píxeles")],
    ),
    f(
        "acercar_cuadrantes",
        "Mirar de cerca los cuatro cuartos de la captura",
        "{}",
        LEE,
        "cuadrantes busca pequeño detalle",
        &[("", "ver_pantalla primero")],
    ),
    // ---- documentos
    f(
        "abrir_documento",
        "Abrir un documento por su nombre",
        r#"{"nombre":"contrato de obra","pagina":2}"#,
        SE_VE,
        "abre archivo pdf word excel plano foto modelo",
        &[(
            "",
            "buscar con una o dos palabras del nombre, y abrir_encontrado",
        )],
    ),
    f(
        "leer_documento",
        "Leer un documento guardado por su nombre, sin abrirlo",
        r#"{"archivo":"contrato"}"#,
        LEE,
        "lee documento sin abrir resume pregunta",
        &[CUAL, ("", "abrir_documento y texto_con_estructura")],
    ),
    f(
        "leer_excel",
        "Leer las celdas de un Excel",
        r#"{"archivo":"presupuesto","rango":"A1:D20"}"#,
        LEE,
        "celdas excel hoja tabla valores",
        &[CUAL, ("", "leer_documento")],
    ),
    f(
        "buscar_en_documento",
        "Buscar un texto en un documento y abrirlo ahí",
        r#"{"texto":"cimentación"}"#,
        RESULTADO,
        "busca encuentra palabra documento donde dice",
        &[(
            "",
            "repite con otras palabras o una sola; si no está, buscar_en_otros_documentos",
        )],
    ),
    f(
        "localizar_en_documento",
        "Encontrar el título, un párrafo, la firma, la fecha o un texto de un PDF y su sitio exacto",
        r#"{"que":"titulo"}"#,
        LEE,
        "ubica sitio posicion titulo firma fecha parrafo",
        &[
            ("no es un pdf", "anotar_documento con «texto» directamente"),
            ("", "buscar_en_documento con sus palabras"),
        ],
    ),
    f(
        "texto_acotado",
        "Leer, traducir, resumir o explicar solo una parte de un PDF",
        r#"{"para":"resumir","seccion":"3.2"}"#,
        LEE,
        "seccion parrafo parte trozo traduce resume",
        &[(
            "",
            "texto_con_estructura para ver qué secciones hay y repite; o leer_documento",
        )],
    ),
    f(
        "texto_con_estructura",
        "Ver los bloques y títulos de unas páginas",
        r#"{"pagina":2}"#,
        LEE,
        "estructura bloques secciones titulos indice",
        &[("", "leer_documento")],
    ),
    f(
        "ir_a_pagina",
        "Ir a una página o a un texto del documento que se ve",
        r#"{"pagina":12}"#,
        RESULTADO,
        "pagina ve lleva hoja",
        &[("", "abrir_documento con su nombre y la página")],
    ),
    f(
        "ir_a_lo_de_estudio",
        "Ir a un ejercicio, un tema, una figura o a donde se habla de algo",
        r#"{"que":"ejercicio 3 del tema 4"}"#,
        RESULTADO,
        "ejercicio tema problema figura capitulo estudio",
        &[("", "buscar_en_documento con sus palabras")],
    ),
    f(
        "buscar_en_otros_documentos",
        "Buscar lo que falta en los otros documentos del chat",
        r#"{"pregunta":"resistencia del hormigón"}"#,
        LEE,
        "otros documentos chat busca respuesta",
        &[("", "buscar_en_mis_cosas")],
    ),
    f(
        "exportar_documento",
        "Exportar un documento en otro formato",
        r#"{"formato":"pdf","archivo":"plano de la cocina"}"#,
        RESULTADO,
        "exporta convierte guarda como formato",
        &[CUAL, ("", "repite con formato=original o pdf")],
    ),
    f(
        "comprimir_pdf",
        "Aligerar un PDF",
        r#"{"archivo":"memoria"}"#,
        RESULTADO,
        "comprime aligera pdf pesa",
        &[CUAL],
    ),
    f(
        "traducir_pagina",
        "Traducir lo que se ve",
        r#"{"idioma":"inglés"}"#,
        LEE,
        "traduce pagina idioma translate",
        &[("", "texto_acotado con para=traducir")],
    ),
    // ---- abrir y buscar
    f(
        "buscar",
        "Buscar archivos y chats por su nombre",
        r#"{"consulta":"factura luz"}"#,
        LEE,
        "busca encuentra archivo chat donde esta",
        &[("", "filtrar_contenido o buscar_en_mis_cosas")],
    ),
    f(
        "abrir_encontrado",
        "Abrir uno de lo último encontrado",
        r#"{"cual":"el segundo"}"#,
        SE_VE,
        "abre segundo ese ultimo",
        &[("", "buscar otra vez")],
    ),
    f(
        "buscar_en_mis_cosas",
        "Buscar un texto dentro de los documentos, notas y chats guardados",
        r#"{"consulta":"resistencia del hormigón"}"#,
        LEE,
        "busca dentro documentos guardados contenido",
        &[("", "buscar, por el nombre")],
    ),
    f(
        "filtrar_contenido",
        "Enseñar los archivos, fotos o notas por tipo y fechas",
        r#"{"tipo":"archivos","extension":"pdf","fechas":"la semana pasada"}"#,
        LEE,
        "filtra enseña solo pdf fotos semana",
        &[
            (
                "fecha",
                "di las fechas como «la semana pasada» o «en octubre»",
            ),
            ("", "buscar"),
        ],
    ),
    f(
        "abrir_chat",
        "Abrir un chat por su nombre",
        r#"{"nombre":"Obra Norte"}"#,
        SE_VE,
        "abre chat conversacion proyecto",
        &[("", "buscar con el nombre, y abrir_encontrado")],
    ),
    f(
        "abrir_pantalla",
        "Abrir una pantalla de PinDesk",
        r#"{"pantalla":"tareas"}"#,
        SE_VE,
        "abre pantalla tareas ajustes chats horario galeria",
        &[("", "mapa_de_la_app para ver cómo se llama")],
    ),
    f(
        "abrir_ajuste",
        "Abrir Ajustes en una sección",
        r#"{"seccion":"voz"}"#,
        SE_VE,
        "ajustes opcion configuracion settings",
        &[("", "abrir_pantalla con ajustes")],
    ),
    f(
        "abrir_web",
        "Abrir una web o un asistente web en el navegador",
        r#"{"sitio":"ChatGPT"}"#,
        SE_VE,
        "web navegador chatgpt deepseek gemini direccion",
        &[],
    ),
    f(
        "ventanas_abiertas",
        "Saber qué hay abierto",
        "{}",
        LEE,
        "ventanas abiertas delante",
        &[],
    ),
    f(
        "cerrar_ventana",
        "Cerrar una ventana de PinDesk",
        r#"{"cual":"ajustes"}"#,
        SE_VE,
        "cierra ventana",
        &[("", "ventanas_abiertas para ver cómo se llama")],
    ),
    f(
        "arbol_de_la_pantalla",
        "Leer lo que hay en las ventanas abiertas, con el id de cada cosa",
        "{}",
        LEE,
        "pantalla botones elementos que hay",
        &[("", "ver_pantalla")],
    ),
    f(
        "pulsar_elemento",
        "Pulsar algo del árbol de la pantalla",
        r#"{"elemento":"e12"}"#,
        "arbol_de_la_pantalla otra vez",
        "pulsa toca clic boton",
        &[("", "arbol_de_la_pantalla otra vez y toma el id nuevo")],
    ),
    f(
        "ir_en_la_app",
        "Ir a un sitio de PinDesk diciéndolo",
        r#"{"objetivo":"abre Ajustes › Voz"}"#,
        SE_VE,
        "llevame ve donde sitio",
        &[("", "mapa_de_la_app")],
    ),
    f(
        "mapa_de_la_app",
        "El mapa de las pantallas, ajustes, chats y documentos",
        r#"{"consulta":"voz"}"#,
        LEE,
        "mapa donde esta pantallas",
        &[],
    ),
    f(
        "navegar_web",
        "Buscar algo en internet",
        r#"{"objetivo":"precio del cemento en Lima"}"#,
        LEE,
        "internet web navega precio busca online",
        &[],
    ),
    // ---- tareas y horario
    f(
        "anadir_tarea",
        "Apuntar una tarea o un recordatorio con su hora",
        r#"{"texto":"Comprar cemento","fecha":"2027-01-04 09:00"}"#,
        COMPROBADO,
        "apunta tarea recordatorio recuerda pendiente",
        &[(
            "lista",
            "repite sin «lista» o crea la lista con lista_nueva",
        )],
    ),
    f(
        "anadir_tareas",
        "Apuntar varias tareas de una vez",
        r#"{"tareas":["Comprar pan","Llamar a Ana"]}"#,
        COMPROBADO,
        "varias tareas apunta lista",
        &[("", "anadir_tarea una a una")],
    ),
    f(
        "marcar_tarea",
        "Tachar una tarea hecha",
        r#"{"tarea":"comprar cemento"}"#,
        COMPROBADO,
        "tacha tachar hecha completa marca tarea",
        &[VER_TAREAS],
    ),
    f(
        "editar_tarea",
        "Cambiar el texto o la fecha de una tarea",
        r#"{"tarea":"comprar cemento","texto":"Comprar 20 sacos de cemento"}"#,
        COMPROBADO,
        "cambia edita tarea fecha",
        &[VER_TAREAS],
    ),
    f(
        "mover_tarea",
        "Pasar una tarea a otra lista",
        r#"{"tarea":"comprar cemento","a_lista":"Obra"}"#,
        COMPROBADO,
        "mueve tarea lista",
        &[VER_TAREAS],
    ),
    f(
        "quitar_tarea",
        "Borrar una tarea",
        r#"{"tarea":"comprar cemento"}"#,
        COMPROBADO,
        "borra quita tarea",
        &[VER_TAREAS],
    ),
    f(
        "lista_nueva",
        "Crear una lista de tareas",
        r#"{"titulo":"Compra"}"#,
        COMPROBADO,
        "lista nueva tareas crea crear",
        &[],
    ),
    f(
        "borrar_lista",
        "Borrar una lista de tareas entera",
        r#"{"lista":"Compra"}"#,
        COMPROBADO,
        "borra lista tareas",
        &[VER_TAREAS],
    ),
    f(
        "consultar_tareas",
        "Leer las tareas",
        r#"{"estado":"pendientes"}"#,
        LEE,
        "que tengo pendiente tareas hoy",
        &[],
    ),
    f(
        "poner_temporizador",
        "Avisar dentro de un rato",
        r#"{"minutos":15,"motivo":"horno"}"#,
        RESULTADO,
        "temporizador alarma minutos cuenta atras",
        &[("", "anadir_tarea con la hora")],
    ),
    f(
        "consultar_horario",
        "Leer el horario de clases",
        r#"{"dia":"lunes"}"#,
        LEE,
        "horario clases que clase toca",
        &[],
    ),
    f(
        "anadir_clase",
        "Añadir una clase al horario",
        r#"{"asignatura":"Física","dias":"martes y jueves","inicio":"10:00","fin":"12:00"}"#,
        "consultar_horario",
        "clase horario añade asignatura",
        &[(
            "",
            "consultar_horario, y repite con los días y las horas que falten",
        )],
    ),
    f(
        "cambiar_clase",
        "Cambiar una clase de día, hora o aula",
        r#"{"asignatura":"Física","inicio":"11:00"}"#,
        "consultar_horario",
        "cambia clase horario aula",
        &[("", "consultar_horario para ver cómo se llama")],
    ),
    f(
        "quitar_clase",
        "Quitar una clase del horario",
        r#"{"asignatura":"Física","dia":"martes"}"#,
        "consultar_horario",
        "quita clase horario",
        &[("", "consultar_horario para ver cómo se llama")],
    ),
    // ---- notas y chats
    f(
        "nota_nueva",
        "Crear una nota y abrirla",
        "{\"texto\":\"# Visita de obra\\n- Revisar la losa\"}",
        COMPROBADO,
        "nota nueva crea escribe markdown",
        &[("", "nota_en_chat")],
    ),
    f(
        "lienzo_nuevo",
        "Crear un lienzo vacío y abrirlo",
        r#"{"nombre":"Esquema"}"#,
        SE_VE,
        "lienzo nuevo dibujo canvas",
        &[],
    ),
    f(
        "nota_en_chat",
        "Escribir una nota en un chat",
        r#"{"texto":"Falta el visado","chat":"Obra Norte"}"#,
        COMPROBADO,
        "nota mensaje escribe manda chat",
        &[("", "repite sin «chat»: va a Mensajes guardados")],
    ),
    f(
        "escribir_en_chat",
        "Dejar un texto en Mensajes guardados",
        r#"{"texto":"Falta el visado"}"#,
        COMPROBADO,
        "guarda escribe apunta guardados",
        &[("", "nota_en_chat")],
    ),
    f(
        "guardar_en_chat",
        "Guardar la última respuesta o un texto en un chat",
        r#"{"chat":"Física"}"#,
        COMPROBADO,
        "guarda guardalo manda respuesta explicacion",
        &[("", "nota_en_chat")],
    ),
    f(
        "apuntar_en_notas",
        "Apuntar algo en las notas de una asignatura",
        r#"{"asignatura":"Cálculo"}"#,
        COMPROBADO,
        "apunta notas asignatura curso",
        &[("", "nota_en_chat")],
    ),
    f(
        "crear_chat",
        "Crear un chat",
        r#"{"nombre":"Obra Norte"}"#,
        COMPROBADO,
        "chat nuevo crea crear proyecto",
        &[],
    ),
    f(
        "renombrar_chat",
        "Cambiar el nombre de un chat",
        r#"{"chat":"Obra","nombre":"Obra Norte"}"#,
        COMPROBADO,
        "renombra nombre chat",
        &[VER_CHATS],
    ),
    f(
        "borrar_chat",
        "Borrar un chat",
        r#"{"chat":"Obra Norte"}"#,
        COMPROBADO,
        "borra elimina chat",
        &[VER_CHATS],
    ),
    f(
        "compartir_chat",
        "Compartir un chat con otras personas",
        r#"{"chat":"Obra Norte"}"#,
        SE_VE,
        "comparte invita personas qr",
        &[VER_CHATS],
    ),
    f(
        "reenviar_mensaje",
        "Copiar un mensaje o archivo a otro chat",
        r#"{"mensaje":"presupuesto","destino":"Obra Norte"}"#,
        COMPROBADO,
        "reenvia copia manda mensaje archivo",
        &[VER_CHATS],
    ),
    f(
        "mover_mensaje",
        "Mover un mensaje a otro chat",
        r#"{"mensaje":"presupuesto","destino":"Obra Norte"}"#,
        COMPROBADO,
        "mueve mensaje",
        &[VER_CHATS],
    ),
    f(
        "fijar_mensaje",
        "Fijar o soltar un mensaje",
        r#"{"mensaje":"presupuesto"}"#,
        RESULTADO,
        "fija ancla mensaje",
        &[(
            "",
            "buscar_en_mis_cosas para ver cómo dice el mensaje, y repite",
        )],
    ),
    f(
        "copiar_mensaje",
        "Copiar un mensaje al portapapeles",
        r#"{"mensaje":"dirección"}"#,
        "queda en el portapapeles",
        "copia portapapeles texto",
        &[(
            "",
            "buscar_en_mis_cosas para ver cómo dice el mensaje, y repite",
        )],
    ),
    f(
        "borrar_mensaje",
        "Borrar un mensaje",
        r#"{"mensaje":"presupuesto"}"#,
        COMPROBADO,
        "borra mensaje archivo",
        &[("", "buscar_en_mis_cosas para ver cómo dice el mensaje")],
    ),
    f(
        "tarjetas_anki",
        "Mandar tarjetas a Anki",
        r#"{"titulo":"Física","tarjetas":"¿Qué es la inercia? | La resistencia a cambiar de velocidad"}"#,
        RESULTADO,
        "anki tarjetas repaso flashcards",
        &[],
    ),
    f(
        "dibujar",
        "Dibujar de verdad encima de lo que tiene delante (una página, un plano, un lienzo)",
        r##"{"svg":"<svg viewBox='0 0 100 100'><circle cx='50' cy='50' r='40' fill='#2f9e44'/></svg>"}"##,
        COMPROBADO,
        "dibuja pinta ilustra esboza boceto pinguino animal casa esquema sketch draw",
        &[],
    ),
    f(
        "memoria",
        "Recordar o mirar lo que sabe del usuario de otras conversaciones",
        r#"{"command":"view","path":"/memoria"}"#,
        "queda guardado en su memoria",
        "recuerda acuerdate memoria apunta sobre mi olvida perfil remember",
        &[],
    ),
    f(
        "manejar_app",
        "Mover lo que tiene delante: pasar página, subir, bajar, acercar, alejar, atrás, modo oscuro o claro",
        r#"{"que":"pagina_siguiente"}"#,
        "se ve en la ventana de delante",
        "siguiente anterior pagina sube baja acerca aleja zoom atras oscuro claro noche",
        &[],
    ),
    f(
        "delegar_al_chat",
        "Pasar al asistente del chat un trabajo largo: un informe, comparar documentos, investigar",
        r#"{"tarea":"Compara los dos presupuestos y haz un informe"}"#,
        "la respuesta queda en el chat «Asistente»",
        "informe compara comparar resume varios diagrama tabla investiga",
        &[],
    ),
    // ---- capturas, pines y voz
    f(
        "capturar_pantalla",
        "Empezar una captura de una zona",
        "{}",
        "el usuario elige la zona",
        "captura pantallazo zona",
        &[],
    ),
    f(
        "capturar_con_modo",
        "Empezar otra clase de captura (texto, con scroll, a un pin…)",
        r#"{"modo":"texto"}"#,
        "el usuario elige la zona",
        "captura texto scroll larga pin",
        &[],
    ),
    f(
        "borrar_captura",
        "Mandar una captura a la papelera",
        r#"{"ruta":"C:\\capturas\\a.png"}"#,
        RESULTADO,
        "borra captura",
        &[],
    ),
    f(
        "conservar_captura",
        "Conservar una captura",
        r#"{"ruta":"C:\\capturas\\a.png"}"#,
        RESULTADO,
        "conserva guarda captura",
        &[("", "abrir_pantalla con galeria para que la elija")],
    ),
    f(
        "pinear_ultima_captura",
        "Sacar la última captura como pin",
        "{}",
        SE_VE,
        "pin pinea captura flotante",
        &[],
    ),
    f(
        "pinear_fichero",
        "Sacar un fichero como pin",
        r#"{"ruta":"C:\\fotos\\plano.png"}"#,
        SE_VE,
        "pin pinea fichero imagen",
        &[("", "abrir_documento con su nombre")],
    ),
    f(
        "manejar_pines",
        "Esconder, enseñar o devolver los pines",
        r#"{"operacion":"ocultar_mostrar"}"#,
        SE_VE,
        "pines oculta esconde enseña devuelve",
        &[],
    ),
    f(
        "cerrar_pines",
        "Cerrar todos los pines",
        "{}",
        RESULTADO,
        "cierra pines quita",
        &[],
    ),
    f(
        "copiar_imagen",
        "Poner una imagen en el portapapeles",
        r#"{"ruta":"C:\\fotos\\plano.png"}"#,
        "queda en el portapapeles",
        "copia imagen foto",
        &[("", "abrir_documento con su nombre")],
    ),
    f(
        "grabar_pantalla",
        "Grabar un GIF de una zona",
        "{}",
        "el usuario elige la zona",
        "graba gif pantalla video",
        &[],
    ),
    f(
        "grabar_voz",
        "Grabar una nota de voz",
        r#"{"nombre":"Visita de obra"}"#,
        SE_VE,
        "graba audio voz nota",
        &[],
    ),
    f(
        "transcribir_audio",
        "Pasar un audio a texto",
        r#"{"archivo":"clase de física"}"#,
        LEE,
        "transcribe audio texto",
        &[CUAL],
    ),
    f(
        "reproducir_audio",
        "Hacer sonar un audio",
        r#"{"ruta":"C:\\audios\\clase.m4a"}"#,
        "suena",
        "reproduce audio escucha",
        &[("", "abrir_documento con su nombre")],
    ),
    f(
        "leer_en_voz_alta",
        "Leer en voz alta un texto o un documento",
        r#"{"archivo":"memoria"}"#,
        "suena",
        "lee voz alta escuchar",
        &[CUAL],
    ),
    f(
        "parar_lectura",
        "Callar la lectura en voz alta",
        "{}",
        "se calla",
        "para calla lectura",
        &[],
    ),
    // ---- lecciones, timeline, movil y cuenta
    f(
        "leccion_nueva",
        "Abrir una lección aprendida nueva",
        r#"{"texto":"Revisar los niveles antes de hormigonar"}"#,
        SE_VE,
        "leccion aprendida nueva",
        &[],
    ),
    f(
        "buscar_lecciones",
        "Buscar en las lecciones aprendidas",
        r#"{"consulta":"hormigón"}"#,
        SE_VE,
        "leccion aprendida busca",
        &[],
    ),
    f(
        "apuntar_en_timeline",
        "Apuntar un momento en el timeline",
        r#"{"texto":"Llegó el acero"}"#,
        RESULTADO,
        "timeline bitacora momento apunta",
        &[("", "nota_en_chat")],
    ),
    f(
        "sincronizar_movil",
        "Sincronizar con el móvil",
        "{}",
        RESULTADO,
        "sincroniza movil celular",
        &[("", "abrir_pantalla con sincronizar")],
    ),
    f(
        "enviar_al_movil",
        "Mandar imágenes al lienzo del móvil",
        r#"{"imagenes":["C:\\fotos\\plano.png"]}"#,
        RESULTADO,
        "manda imagen movil celular",
        &[],
    ),
    f(
        "estado_de_la_cuenta",
        "Ver el plan y el cupo",
        "{}",
        LEE,
        "cuenta plan cupo licencia",
        &[],
    ),
    f(
        "lo_que_hice",
        "Lo que se hizo en esta sesión",
        r#"{"que":"ultimo"}"#,
        LEE,
        "hiciste hecho ultimo",
        &[],
    ),
    f(
        "deshacer_lo_ultimo",
        "Deshacer lo último que hizo el agente",
        r#"{"idioma":"es"}"#,
        "lo_que_hice",
        "deshaz deshacer undo quita vuelve atras",
        &[("", "dile qué cambió después y pregúntale qué quita")],
    ),
    f(
        "dibujar_en_lienzo",
        "Dibujar o escribir en el lienzo que se ve: textos, recuadros, flechas, tablas",
        r#"{"elementos":[{"tipo":"texto","x":0,"y":0,"texto":"Revisar"}]}"#,
        RESULTADO,
        "dibuja lienzo pizarra diagrama esquema nota recuadro flecha canvas anota",
        &[("", "delegar_al_chat con el encargo entero")],
    ),
];

/// La ficha de `id`.
pub fn ficha(id: &str) -> Option<&'static Ficha> {
    FICHAS.iter().find(|f| f.id == id)
}

/// Lo que no dice nada al buscar.
const VACIAS: &[&str] = &[
    "como",
    "que",
    "un",
    "una",
    "el",
    "la",
    "los",
    "las",
    "en",
    "de",
    "del",
    "al",
    "a",
    "y",
    "o",
    "con",
    "para",
    "por",
    "se",
    "puedo",
    "puede",
    "hago",
    "hacer",
    "quiero",
    "usar",
    "uso",
    "herramienta",
    "herramientas",
    "mi",
    "su",
    "lo",
    "es",
    "esta",
    "este",
    "ese",
    "eso",
    "sin",
    "the",
    "to",
    "how",
    "do",
    "i",
    "an",
    "in",
    "on",
    "it",
];
/// Lo que nombran muchas: casi no separa.
const CORRIENTES: &[&str] = &[
    "pdf",
    "documento",
    "archivo",
    "texto",
    "pagina",
    "pantalla",
    "chat",
    "ver",
    "lista",
];

/// La palabra sin su terminacion («resaltar», «resalto» → «resalt»).
fn raiz(p: &str) -> &str {
    const FINALES: &[&str] = &[
        "aciones", "acion", "ando", "iendo", "ados", "adas", "ado", "ada", "amos", "emos", "ales",
        "ar", "er", "ir", "as", "es", "os", "an", "en", "a", "e", "o", "s",
    ];
    FINALES
        .iter()
        .find_map(|f| p.strip_suffix(f).filter(|r| r.chars().count() >= 3))
        .unwrap_or(p)
}

fn raices(t: &str) -> Vec<String> {
    llano(&t.replace('_', " "))
        .split_whitespace()
        .filter(|w| !VACIAS.contains(w) && w.chars().count() > 1)
        .map(|w| raiz(w).to_string())
        .collect()
}

/// Cuanto casa una ficha con lo pedido: su nombre y sus otras maneras de
/// decirlo pesan mas que para que es.
fn puntos(pedido: &[String], f: &Ficha) -> usize {
    let (nombre, claves, para) = (raices(f.id), raices(f.claves), raices(f.para));
    pedido
        .iter()
        .map(|p| {
            let n = usize::from(nombre.contains(p)) * 5
                + usize::from(claves.contains(p)) * 5
                + usize::from(para.contains(p)) * 3;
            if CORRIENTES.iter().any(|c| raiz(c) == p) {
                n.min(2)
            } else {
                n
            }
        })
        .sum()
}

/// **Las herramientas que mejor hacen `consulta`**, la mejor primero.
pub fn buscar(consulta: &str, max: usize) -> Vec<&'static Ficha> {
    let exacta = consulta
        .trim()
        .trim_matches(['«', '»', '"', '.', '?', '¿'])
        .to_lowercase();
    if let Some(f) = ficha(&exacta) {
        return vec![f];
    }
    let mut pedido = raices(consulta);
    pedido.sort();
    pedido.dedup();
    let mut l: Vec<(usize, &Ficha)> = FICHAS
        .iter()
        .map(|f| (puntos(&pedido, f), f))
        .filter(|(n, _)| *n > 2)
        .collect();
    l.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    let mejor = l.first().map_or(0, |(n, _)| *n);
    l.into_iter()
        .filter(|(n, _)| n * 5 >= mejor * 2)
        .take(max)
        .map(|(_, f)| f)
        .collect()
}

/// **Lo que contesta la guia** a `consulta`, con lo que hay ahora.
pub fn contestar(consulta: &str, app: &dyn App) -> String {
    let l = buscar(consulta, 4);
    if l.is_empty() {
        return format!(
            "No hay una herramienta para «{consulta}» tal cual. Prueba con otras palabras (anotar, buscar, abrir, tarea, chat…), mira arbol_de_la_pantalla y pulsa por el id, o usa delegar_al_chat con el encargo entero."
        );
    }
    l.into_iter()
        .map(|f| {
            let h = registro::por_nombre(f.id).and_then(|a| registro::herramienta(a, app));
            en_texto(f, h.as_ref())
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// La ficha para el modelo: del catalogo (`h`, si se puede ahora) y de aqui.
fn en_texto(f: &Ficha, h: Option<&Herramienta>) -> String {
    let mut s = format!("{}: {}.", f.id, f.para);
    match h {
        None => s.push_str(" (Ahora está apagada o no está en esta edición.)"),
        Some(_) if !f.donde.is_empty() => {
            s.push_str(&format!(" (Con {} delante.)", f.donde));
        }
        Some(_) => {}
    }
    if let Some(p) = h
        .map(|h| parametros(&h.parametros))
        .filter(|p| !p.is_empty())
    {
        s.push_str(&format!("\n  Parámetros: {p}"));
    }
    s.push_str(&format!("\n  Ejemplo: {} {}", f.id, f.ejemplo));
    if !f.si_falla.is_empty() {
        let l: Vec<String> = f
            .si_falla
            .iter()
            .map(|(k, v)| {
                if k.is_empty() {
                    v.to_string()
                } else {
                    format!("«{k}» → {v}")
                }
            })
            .collect();
        s.push_str(&format!("\n  Si falla: {}", l.join("; ")));
    }
    s.push_str(&format!("\n  Se comprueba con: {}", f.comprobar));
    if registro::por_nombre(f.id).is_some_and(|a| a.confirmar.is_some()) {
        s.push_str("\n  La app le pregunta al usuario antes de hacerlo.");
    }
    s
}

/// Los parametros del esquema en una linea: el nombre (* si es obligatorio),
/// para que y sus opciones.
fn parametros(e: &Value) -> String {
    let obligatorios: Vec<&str> = e["required"]
        .as_array()
        .map(|l| l.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let Some(campos) = e["properties"].as_object() else {
        return String::new();
    };
    campos
        .iter()
        .map(|(k, v)| {
            let dicho: String = v["description"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(110)
                .collect();
            let opciones: Vec<&str> = v["enum"]
                .as_array()
                .map(|l| l.iter().filter_map(Value::as_str).take(14).collect())
                .unwrap_or_default();
            format!(
                "{k}{}{}{}",
                if obligatorios.contains(&k.as_str()) {
                    "*"
                } else {
                    ""
                },
                if dicho.is_empty() {
                    String::new()
                } else {
                    format!(" ({dicho})")
                },
                if opciones.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", opciones.join("|"))
                }
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// **Que otra via hay** cuando `id` falla con `mensaje`, o `None`.
pub fn que_hacer(id: &str, mensaje: &str) -> Option<&'static str> {
    let f = ficha(id)?;
    let m = llano(mensaje);
    f.si_falla
        .iter()
        .find(|(k, _)| !k.is_empty() && m.contains(k))
        .or_else(|| f.si_falla.iter().find(|(k, _)| k.is_empty()))
        .map(|(_, v)| *v)
}

/// Las herramientas que nombra `consejo` (para saber que lo hecho despues era
/// esa otra via).
pub fn nombradas_en(consejo: &str) -> Vec<&'static str> {
    consejo
        .split(|c: char| !(c.is_ascii_lowercase() || c == '_'))
        .filter_map(ficha)
        .map(|f| f.id)
        .collect()
}

/// Lo que se le dice al modelo cuando pide `id` y no existe.
pub fn no_esta(id: &str) -> String {
    let parecidas: Vec<&str> = buscar(&id.replace('_', " "), 3)
        .iter()
        .map(|f| f.id)
        .collect();
    let mut s = format!("no hay ninguna acción «{id}».");
    if !parecidas.is_empty() {
        s.push_str(&format!(" Parecidas: {}.", parecidas.join(", ")));
    }
    s.push_str(&format!(" Si dudas, {GUIA}."));
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_herramienta_tiene_su_ficha_y_una_sola() {
        let sin: Vec<&str> = registro::ACCIONES
            .iter()
            .map(|a| a.nombre)
            .filter(|n| *n != GUIA && ficha(n).is_none())
            .collect();
        assert!(sin.is_empty(), "sin ficha (ponla en FICHAS): {sin:?}");
        let mut vistas = std::collections::HashSet::new();
        for f in FICHAS {
            assert!(vistas.insert(f.id), "repetida: {}", f.id);
            assert!(registro::por_nombre(f.id).is_some(), "no existe: {}", f.id);
            assert!(!f.para.is_empty() && !f.claves.is_empty() && !f.comprobar.is_empty());
            for (k, _) in f.si_falla {
                assert_eq!(llano(k), *k, "{}: la clave va en llano", f.id);
            }
        }
    }

    #[test]
    fn las_alternativas_existen() {
        for f in FICHAS {
            for t in f.si_falla.iter().map(|(_, v)| *v).chain([f.comprobar]) {
                for w in t.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
                    if w.contains('_') {
                        assert!(registro::por_nombre(w).is_some(), "{} → {w}", f.id);
                    }
                }
            }
        }
    }

    #[test]
    fn se_encuentra_por_lo_que_se_quiere_hacer() {
        for (q, id) in [
            ("¿cómo resalto un texto en un PDF?", "anotar_documento"),
            ("anotar en un plano sin abrirlo", "anotar_documento"),
            ("corregir una celda", "cambiar_celda"),
            ("corregir una celda", "proponer_cambios"),
            ("subraya el título", "anotar_documento"),
            ("tachar una tarea", "marcar_tarea"),
            ("crear una lista de tareas", "lista_nueva"),
            ("añadir una clase al horario", "anadir_clase"),
            ("comparar presupuestos en un informe", "delegar_al_chat"),
            ("traducir la página", "traducir_pagina"),
        ] {
            let l: Vec<&str> = buscar(q, 3).iter().map(|f| f.id).collect();
            assert!(l.contains(&id), "«{q}» → {l:?}");
        }
        assert_eq!(buscar("marcar_tarea", 4).len(), 1);
        // Caso negativo: lo que no es nada no se inventa.
        assert!(buscar("xyzzy plugh", 4).is_empty());
    }

    #[test]
    fn la_otra_via_sale_del_motivo() {
        let q = |id, m| que_hacer(id, m).unwrap_or_default();
        assert!(
            q("anotar_documento", "«plazo» no aparece en «a.pdf»")
                .contains("localizar_en_documento")
        );
        assert!(
            q(
                "proponer_cambios",
                "pon el cambio anotado encima con anotar_documento"
            )
            .starts_with("anotar_documento")
        );
        assert_eq!(que_hacer("no_existe", "algo"), None);
        assert_eq!(
            nombradas_en("buscar y luego abrir_encontrado; o nota_en_chat"),
            ["buscar", "abrir_encontrado", "nota_en_chat"]
        );
    }
}
