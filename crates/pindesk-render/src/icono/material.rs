//! Los iconos de Material Icons que usa el chat de PinDesk Android.
//!
//! El movil pinta su chat con `Icons.Filled.*` de Compose, que son los
//! Material Icons de Google en su estilo relleno. Para que las dos apps sean
//! la misma se copian los MISMOS dibujos, no unos parecidos: cada trazado es
//! el `d` del `24px.svg` oficial del repositorio `google/material-design-icons`
//! (carpeta `src/<categoria>/<nombre>/materialicons/`), sin retocar. Un
//! `<circle>` se reescribe como dos arcos, que es la misma figura.
//!
//! Licencia: Apache-2.0 (Copyright Google LLC), compatible con la MIT de
//! PixPin Max y admitida por `deny.toml`. Ver THIRD-PARTY-NOTICES.md.
//!
//! Los `AutoMirrored` de Compose (volver, responder, enviar, reenviar,
//! libro, lista) son el mismo dibujo girado solo en idiomas de derecha a
//! izquierda; aqui no hay ninguno, asi que van tal cual.

use super::{Icono, Pintura, TrazoIcono};

/// La caja de todos: 24 x 24, como el `viewBox` de Material.
const VISTA: (f32, f32, f32, f32) = (0.0, 0.0, 24.0, 24.0);

/// Un trazado relleno del color de quien pinta, que es como se dibujan todos
/// los de Material: sin trazo, solo relleno.
const fn relleno(d: &'static str, par_impar: bool) -> TrazoIcono {
    TrazoIcono {
        d,
        relleno: Pintura::Actual,
        trazo: Pintura::Nada,
        grosor: 0.0,
        extremo_redondo: false,
        union_redonda: false,
        opacidad: 1.0,
        par_impar,
        matriz: None,
        mascara: None,
    }
}

/// `add` (`src/content/add/materialicons/24px.svg`): el «+» de apuntar una
/// tarea nueva (tareas-v5).
pub const ADD: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno("M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z", false)],
};

/// `alarm` (`src/action/alarm/materialicons/24px.svg`).
pub const ALARM: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M22 5.72l-4.6-3.86-1.29 1.53 4.6 3.86L22 5.72zM7.88 3.39L6.6 1.86 2 5.71l1.29 1.53 4.59-3.85zM12.5 8H11v6l4.75 2.85.75-1.23-4-2.37V8zM12 4c-4.97 0-9 4.03-9 9s4.02 9 9 9c4.97 0 9-4.03 9-9s-4.03-9-9-9zm0 16c-3.87 0-7-3.13-7-7s3.13-7 7-7 7 3.13 7 7-3.13 7-7 7z",
        false,
    )],
};

/// `arrow_back` (`src/navigation/arrow_back/materialicons/24px.svg`).
pub const ARROW_BACK: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M20 11H7.83l5.59-5.59L12 4l-8 8 8 8 1.41-1.41L7.83 13H20v-2z",
        false,
    )],
};

/// `arrow_forward` (`src/navigation/arrow_forward/materialicons/24px.svg`).
pub const ARROW_FORWARD: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 4l-1.41 1.41L16.17 11H4v2h12.17l-5.58 5.59L12 20l8-8z",
        false,
    )],
};

/// `attach_file` (`src/editor/attach_file/materialicons/24px.svg`).
pub const ATTACH_FILE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M16.5 6v11.5c0 2.21-1.79 4-4 4s-4-1.79-4-4V5c0-1.38 1.12-2.5 2.5-2.5s2.5 1.12 2.5 2.5v10.5c0 .55-.45 1-1 1s-1-.45-1-1V6H10v9.5c0 1.38 1.12 2.5 2.5 2.5s2.5-1.12 2.5-2.5V5c0-2.21-1.79-4-4-4S7 2.79 7 5v12.5c0 3.04 2.46 5.5 5.5 5.5s5.5-2.46 5.5-5.5V6h-1.5z",
        false,
    )],
};

/// `bookmark_add` (`src/action/bookmark_add/materialicons/24px.svg`): poner
/// un marcador aqui, el de la cabecera del visor (v0.66 del movil).
pub const BOOKMARK_ADD: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M21,7h-2v2h-2V7h-2V5h2V3h2v2h2V7z M19,21l-7-3l-7,3V5c0-1.1,0.9-2,2-2l7,0c-0.63,0.84-1,1.87-1,3c0,2.76,2.24,5,5,5 c0.34,0,0.68-0.03,1-0.1V21z",
        false,
    )],
};

/// `bookmark` (`src/action/bookmark/materialicons/24px.svg`): el marcador
/// lleno, el logo de fabrica de «Mensajes guardados» (`logo_de_fabrica`).
pub const BOOKMARK: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M17 3H7c-1.1 0-1.99.9-1.99 2L5 21l7-3 7 3V5c0-1.1-.9-2-2-2z",
        false,
    )],
};

/// `auto_awesome` (`src/image/auto_awesome/materialicons/24px.svg`): las
/// chispas, el logo de fabrica del chat «Asistente» (`logo_de_fabrica`),
/// el mismo `Icons.Filled.AutoAwesome` que el movil pone al asistente.
pub const AUTO_AWESOME: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19 9l1.25-2.75L23 5l-2.75-1.25L19 1l-1.25 2.75L15 5l2.75 1.25L19 9zm-7.5.5L9 4 6.5 9.5 1 12l5.5 2.5L9 20l2.5-5.5L17 12l-5.5-2.5zM19 15l-1.25 2.75L15 19l2.75 1.25L19 23l1.25-2.75L23 19l-2.75-1.25L19 15z",
        false,
    )],
};

/// `bookmark_border` (`src/action/bookmark_border/materialicons/24px.svg`).
pub const BOOKMARK_BORDER: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M17 3H7c-1.1 0-1.99.9-1.99 2L5 21l7-3 7 3V5c0-1.1-.9-2-2-2zm0 15l-5-2.18L7 18V5h10v13z",
        false,
    )],
};

/// `check_box` (`src/toggle/check_box/materialicons/24px.svg`).
pub const CHECK_BOX: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19 3H5c-1.11 0-2 .9-2 2v14c0 1.1.89 2 2 2h14c1.11 0 2-.9 2-2V5c0-1.1-.89-2-2-2zm-9 14l-5-5 1.41-1.41L10 14.17l7.59-7.59L19 8l-9 9z",
        false,
    )],
};

/// `check_box_outline_blank` (`src/toggle/check_box_outline_blank/materialicons/24px.svg`).
pub const CHECK_BOX_OUTLINE_BLANK: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19 5v14H5V5h14m0-2H5c-1.1 0-2 .9-2 2v14c0 1.1.9 2 2 2h14c1.1 0 2-.9 2-2V5c0-1.1-.9-2-2-2z",
        false,
    )],
};

/// `check_circle` (`src/action/check_circle/materialicons/24px.svg`).
pub const CHECK_CIRCLE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm-2 15-5-5 1.41-1.41L10 14.17l7.59-7.59L19 8l-9 9z",
        false,
    )],
};

/// `checklist` (`src/editor/checklist/materialicons/24px.svg`).
pub const CHECKLIST: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M22,7h-9v2h9V7z M22,15h-9v2h9V15z M5.54,11L2,7.46l1.41-1.41l2.12,2.12l4.24-4.24l1.41,1.41L5.54,11z M5.54,19L2,15.46 l1.41-1.41l2.12,2.12l4.24-4.24l1.41,1.41L5.54,19z",
        false,
    )],
};

/// `close` (`src/navigation/close/materialicons/24px.svg`).
pub const CLOSE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19 6.41L17.59 5 12 10.59 6.41 5 5 6.41 10.59 12 5 17.59 6.41 19 12 13.41 17.59 19 19 17.59 13.41 12z",
        false,
    )],
};

/// `compress` (`src/action/compress/materialicons/24px.svg`).
pub const COMPRESS: Icono = Icono {
    vista: VISTA,
    trazos: &[
        relleno(
            "M8 19h3v3h2v-3h3l-4-4-4 4zm8-15h-3V1h-2v3H8l4 4 4-4zM4 9v2h16V9H4z",
            false,
        ),
        relleno("M4 12h16v2H4z", false),
    ],
};

/// `content_copy` (`src/content/content_copy/materialicons/24px.svg`).
pub const CONTENT_COPY: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M16 1H4c-1.1 0-2 .9-2 2v14h2V3h12V1zm3 4H8c-1.1 0-2 .9-2 2v14c0 1.1.9 2 2 2h11c1.1 0 2-.9 2-2V7c0-1.1-.9-2-2-2zm0 16H8V7h11v14z",
        false,
    )],
};

/// `content_paste` (`src/content/content_paste/materialicons/24px.svg`).
pub const CONTENT_PASTE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19 2h-4.18C14.4.84 13.3 0 12 0c-1.3 0-2.4.84-2.82 2H5c-1.1 0-2 .9-2 2v16c0 1.1.9 2 2 2h14c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2zm-7 0c.55 0 1 .45 1 1s-.45 1-1 1-1-.45-1-1 .45-1 1-1zm7 18H5V4h2v3h10V4h2v16z",
        false,
    )],
};

/// `crop` (`src/image/crop/materialicons/24px.svg`).
pub const CROP: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M17 15h2V7c0-1.1-.9-2-2-2H9v2h8v8zM7 17V1H5v4H1v2h4v10c0 1.1.9 2 2 2h10v4h2v-4h4v-2H7z",
        false,
    )],
};

/// `delete` (`src/action/delete/materialicons/24px.svg`).
pub const DELETE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M6 19c0 1.1.9 2 2 2h8c1.1 0 2-.9 2-2V7H6v12zM19 4h-3.5l-1-1h-5l-1 1H5v2h14V4z",
        false,
    )],
};

/// `description` (`src/action/description/materialicons/24px.svg`).
pub const DESCRIPTION: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M14 2H6c-1.1 0-1.99.9-1.99 2L4 20c0 1.1.89 2 1.99 2H18c1.1 0 2-.9 2-2V8l-6-6zm2 16H8v-2h8v2zm0-4H8v-2h8v2zm-3-5V3.5L18.5 9H13z",
        false,
    )],
};

/// `draw` (`src/editor/draw/materialicons/24px.svg`).
pub const DRAW: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M18.85,10.39l1.06-1.06c0.78-0.78,0.78-2.05,0-2.83L18.5,5.09c-0.78-0.78-2.05-0.78-2.83,0l-1.06,1.06L18.85,10.39z M13.19,7.56L4,16.76V21h4.24l9.19-9.19L13.19,7.56z M19,17.5c0,2.19-2.54,3.5-5,3.5c-0.55,0-1-0.45-1-1s0.45-1,1-1 c1.54,0,3-0.73,3-1.5c0-0.47-0.48-0.87-1.23-1.2l1.48-1.48C18.32,15.45,19,16.29,19,17.5z M4.58,13.35C3.61,12.79,3,12.06,3,11 c0-1.8,1.89-2.63,3.56-3.36C7.59,7.18,9,6.56,9,6c0-0.41-0.78-1-2-1C5.74,5,5.2,5.61,5.17,5.64C4.82,6.05,4.19,6.1,3.77,5.76 C3.36,5.42,3.28,4.81,3.62,4.38C3.73,4.24,4.76,3,7,3c2.24,0,4,1.32,4,3c0,1.87-1.93,2.72-3.64,3.47C6.42,9.88,5,10.5,5,11 c0,0.31,0.43,0.6,1.07,0.86L4.58,13.35z",
        false,
    )],
};

/// `edit` (`src/image/edit/materialicons/24px.svg`).
pub const EDIT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3 17.25V21h3.75L17.81 9.94l-3.75-3.75L3 17.25zM20.71 7.04c.39-.39.39-1.02 0-1.41l-2.34-2.34c-.39-.39-1.02-.39-1.41 0l-1.83 1.83 3.75 3.75 1.83-1.83z",
        false,
    )],
};

/// `emoji_emotions` (`src/social/emoji_emotions/materialicons/24px.svg`).
pub const EMOJI_EMOTIONS: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M11.99,2C6.47,2,2,6.48,2,12c0,5.52,4.47,10,9.99,10C17.52,22,22,17.52,22,12C22,6.48,17.52,2,11.99,2z M8.5,8 C9.33,8,10,8.67,10,9.5S9.33,11,8.5,11S7,10.33,7,9.5S7.67,8,8.5,8z M12,18c-2.28,0-4.22-1.66-5-4h10C16.22,16.34,14.28,18,12,18z M15.5,11c-0.83,0-1.5-0.67-1.5-1.5S14.67,8,15.5,8S17,8.67,17,9.5S16.33,11,15.5,11z",
        false,
    )],
};

/// `folder` (`src/file/folder/materialicons/24px.svg`).
pub const FOLDER: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M10 4H4c-1.1 0-1.99.9-1.99 2L2 18c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V8c0-1.1-.9-2-2-2h-8l-2-2z",
        false,
    )],
};

/// `forum` (`src/communication/forum/materialicons/24px.svg`).
pub const FORUM: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M21 6h-2v9H6v2c0 .55.45 1 1 1h11l4 4V7c0-.55-.45-1-1-1zm-4 6V3c0-.55-.45-1-1-1H3c-.55 0-1 .45-1 1v14l4-4h10c.55 0 1-.45 1-1z",
        false,
    )],
};

/// `forward` (`src/content/forward/materialicons/24px.svg`).
pub const FORWARD: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno("M12 8V4l8 8-8 8v-4H4V8z", false)],
};

/// `forward_10` (`src/av/forward_10/materialicons/24px.svg`): adelantar diez
/// segundos en el reproductor. Son tres figuras: la flecha en circulo, el
/// «1» —que en el SVG es un `<polygon>` y aqui se escribe como trayecto, los
/// mismos puntos con `M` y las lineas implicitas— y el «0» con su hueco.
pub const FORWARD_10: Icono = Icono {
    vista: VISTA,
    trazos: &[
        relleno(
            "M18,13c0,3.31-2.69,6-6,6s-6-2.69-6-6s2.69-6,6-6v4l5-5l-5-5v4c-4.42,0-8,3.58-8,8c0,4.42,3.58,8,8,8s8-3.58,8-8H18z",
            false,
        ),
        relleno(
            "M10.86,15.94 10.86,11.67 10.77,11.67 9,12.3 9,12.99 10.01,12.68 10.01,15.94z",
            false,
        ),
        relleno(
            "M12.25,13.44v0.74c0,1.9,1.31,1.82,1.44,1.82c0.14,0,1.44,0.09,1.44-1.82v-0.74c0-1.9-1.31-1.82-1.44-1.82 C13.55,11.62,12.25,11.53,12.25,13.44z M14.29,13.32v0.97c0,0.77-0.21,1.03-0.59,1.03c-0.38,0-0.6-0.26-0.6-1.03v-0.97 c0-0.75,0.22-1.01,0.59-1.01C14.07,12.3,14.29,12.57,14.29,13.32z",
            false,
        ),
    ],
};

/// `grid_view` (`src/action/grid_view/materialicons/24px.svg`): la vista
/// de Tareas en cuadrados (tareas-v5).
pub const GRID_VIEW: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3 3v8h8V3H3zm6 6H5V5h4v4zm-6 4v8h8v-8H3zm6 6H5v-4h4v4zm4-16v8h8V3h-8zm6 6h-4V5h4v4zm-6 4v8h8v-8h-8zm6 6h-4v-4h4v4z",
        false,
    )],
};

/// `view_sidebar` (`src/action/view_sidebar/materialicons/24px.svg`): el
/// boton del panel lateral del chat (25-nov-2026, como el `ViewSidebar` de
/// Android 0.256).
pub const VIEW_SIDEBAR: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M16 20H2V4h14v16zm2-12h4V4h-4v4zm0 12h4v-4h-4v4zm0-6h4v-4h-4v4z",
        false,
    )],
};

/// La vista Kanban de Tareas (17-oct-2026): tres columnas de alto distinto,
/// como las listas del tablero. Hecho a mano sobre la rejilla de 24.
pub const VIEW_KANBAN: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3 4h5v16H3V4zM9.5 4h5v10h-5V4zM16 4h5v13h-5V4z",
        false,
    )],
};

/// `hearing` (`src/av/hearing/materialicons/24px.svg`).
pub const HEARING: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M17 20c-.29 0-.56-.06-.76-.15-.71-.37-1.21-.88-1.71-2.38-.51-1.56-1.47-2.29-2.39-3-.79-.61-1.61-1.24-2.32-2.53C9.29 10.98 9 9.93 9 9c0-2.8 2.2-5 5-5s5 2.2 5 5h2c0-3.93-3.07-7-7-7S7 5.07 7 9c0 1.26.38 2.65 1.07 3.9.91 1.65 1.98 2.48 2.85 3.15.81.62 1.39 1.07 1.71 2.05.6 1.82 1.37 2.84 2.73 3.55.51.23 1.07.35 1.64.35 2.21 0 4-1.79 4-4h-2c0 1.1-.9 2-2 2zM7.64 2.64L6.22 1.22C4.23 3.21 3 5.96 3 9s1.23 5.79 3.22 7.78l1.41-1.41C6.01 13.74 5 11.49 5 9s1.01-4.74 2.64-6.36zM11.5 9c0 1.38 1.12 2.5 2.5 2.5s2.5-1.12 2.5-2.5-1.12-2.5-2.5-2.5-2.5 1.12-2.5 2.5z",
        false,
    )],
};

/// `image` (`src/image/image/materialicons/24px.svg`).
pub const IMAGE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M21 19V5c0-1.1-.9-2-2-2H5c-1.1 0-2 .9-2 2v14c0 1.1.9 2 2 2h14c1.1 0 2-.9 2-2zM8.5 13.5l2.5 3.01L14.5 12l4.5 6H5l3.5-4.5z",
        false,
    )],
};

/// `ios_share` (`src/social/ios_share/materialicons/24px.svg`).
/// `file_download` (`src/file/file_download/materialicons/24px.svg`): el
/// «Exportar» del timeline, que no es compartir.
pub const FILE_DOWNLOAD: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno("M19 9h-4V3H9v6H5l7 7 7-7zM5 18v2h14v-2H5z", false)],
};

pub const IOS_SHARE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M16 5l-1.42 1.42-1.59-1.59V16h-1.98V4.83L9.42 6.42 8 5l4-4 4 4zm4 5v11c0 1.1-.9 2-2 2H6c-1.11 0-2-.9-2-2V10c0-1.11.89-2 2-2h3v2H6v11h12V10h-3V8h3c1.1 0 2 .89 2 2z",
        false,
    )],
};

/// `keyboard_arrow_down` (`src/hardware/keyboard_arrow_down/materialicons/24px.svg`).
pub const KEYBOARD_ARROW_DOWN: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M7.41 8.59L12 13.17l4.59-4.58L18 10l-6 6-6-6 1.41-1.41z",
        false,
    )],
};

/// `launch` (`src/action/launch/materialicons/24px.svg`).
pub const LAUNCH: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19 19H5V5h7V3H5c-1.11 0-2 .9-2 2v14c0 1.1.89 2 2 2h14c1.1 0 2-.9 2-2v-7h-2v7zM14 3v2h3.59l-9.83 9.83 1.41 1.41L19 6.41V10h2V3h-7z",
        false,
    )],
};

/// `library_add` (`src/av/library_add/materialicons/24px.svg`).
pub const LIBRARY_ADD: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M4 6H2v14c0 1.1.9 2 2 2h14v-2H4V6zm16-4H8c-1.1 0-2 .9-2 2v12c0 1.1.9 2 2 2h12c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2zm-1 9h-4v4h-2v-4H9V9h4V5h2v4h4v2z",
        false,
    )],
};

/// `library_music` (`src/av/library_music/materialicons/24px.svg`).
pub const LIBRARY_MUSIC: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M20 2H8c-1.1 0-2 .9-2 2v12c0 1.1.9 2 2 2h12c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2zm-2 5h-3v5.5c0 1.38-1.12 2.5-2.5 2.5S10 13.88 10 12.5s1.12-2.5 2.5-2.5c.57 0 1.08.19 1.5.51V5h4v2zM4 6H2v14c0 1.1.9 2 2 2h14v-2H4V6z",
        false,
    )],
};

/// `lightbulb` (`src/action/lightbulb/materialicons/24px.svg`). Las
/// lecciones aprendidas, como `Icons.Filled.Lightbulb` en el movil.
pub const LIGHTBULB: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M9 21c0 .5.4 1 1 1h4c.6 0 1-.5 1-1v-1H9v1zm3-19C8.1 2 5 5.1 5 9c0 2.4 1.2 4.5 3 5.7V17c0 .5.4 1 1 1h6c.6 0 1-.5 1-1v-2.3c1.8-1.3 3-3.4 3-5.7 0-3.9-3.1-7-7-7z",
        false,
    )],
};

/// `link` (`src/content/link/materialicons/24px.svg`).
pub const LINK: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3.9 12c0-1.71 1.39-3.1 3.1-3.1h4V7H7c-2.76 0-5 2.24-5 5s2.24 5 5 5h4v-1.9H7c-1.71 0-3.1-1.39-3.1-3.1zM8 13h8v-2H8v2zm9-6h-4v1.9h4c1.71 0 3.1 1.39 3.1 3.1s-1.39 3.1-3.1 3.1h-4V17h4c2.76 0 5-2.24 5-5s-2.24-5-5-5z",
        false,
    )],
};

/// `list` (`src/action/list/materialicons/24px.svg`).
pub const LIST: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3 13h2v-2H3v2zm0 4h2v-2H3v2zm0-8h2V7H3v2zm4 4h14v-2H7v2zm0 4h14v-2H7v2zM7 7v2h14V7H7z",
        false,
    )],
};

/// `lyrics` (`src/av/lyrics/materialicons/24px.svg`).
pub const LYRICS: Icono = Icono {
    vista: VISTA,
    trazos: &[
        relleno(
            "M14,9c0-2.04,1.24-3.79,3-4.57V4c0-1.1-0.9-2-2-2H4C2.9,2,2.01,2.9,2.01,4L2,22l4-4h9c1.1,0,2-0.9,2-2v-2.42 C15.24,12.8,14,11.05,14,9z M10,14H6v-2h4V14z M13,11H6V9h7V11z M13,8H6V6h7V8z",
            false,
        ),
        relleno(
            "M20,6.18C19.69,6.07,19.35,6,19,6c-1.66,0-3,1.34-3,3c0,1.66,1.34,3,3,3s3-1.34,3-3V3h2V1h-4V6.18z",
            false,
        ),
    ],
};

/// `menu_book` (`src/maps/menu_book/materialicons/24px.svg`).
pub const MENU_BOOK: Icono = Icono {
    vista: VISTA,
    trazos: &[
        relleno(
            "M21,5c-1.11-0.35-2.33-0.5-3.5-0.5c-1.95,0-4.05,0.4-5.5,1.5c-1.45-1.1-3.55-1.5-5.5-1.5S2.45,4.9,1,6v14.65 c0,0.25,0.25,0.5,0.5,0.5c0.1,0,0.15-0.05,0.25-0.05C3.1,20.45,5.05,20,6.5,20c1.95,0,4.05,0.4,5.5,1.5c1.35-0.85,3.8-1.5,5.5-1.5 c1.65,0,3.35,0.3,4.75,1.05c0.1,0.05,0.15,0.05,0.25,0.05c0.25,0,0.5-0.25,0.5-0.5V6C22.4,5.55,21.75,5.25,21,5z M21,18.5 c-1.1-0.35-2.3-0.5-3.5-0.5c-1.7,0-4.15,0.65-5.5,1.5V8c1.35-0.85,3.8-1.5,5.5-1.5c1.2,0,2.4,0.15,3.5,0.5V18.5z",
            false,
        ),
        relleno(
            "M17.5,10.5c0.88,0,1.73,0.09,2.5,0.26V9.24C19.21,9.09,18.36,9,17.5,9c-1.7,0-3.24,0.29-4.5,0.83v1.66 C14.13,10.85,15.7,10.5,17.5,10.5z",
            false,
        ),
        relleno(
            "M13,12.49v1.66c1.13-0.64,2.7-0.99,4.5-0.99c0.88,0,1.73,0.09,2.5,0.26V11.9c-0.79-0.15-1.64-0.24-2.5-0.24 C15.8,11.66,14.26,11.96,13,12.49z",
            false,
        ),
        relleno(
            "M17.5,14.33c-1.7,0-3.24,0.29-4.5,0.83v1.66c1.13-0.64,2.7-0.99,4.5-0.99c0.88,0,1.73,0.09,2.5,0.26v-1.52 C19.21,14.41,18.36,14.33,17.5,14.33z",
            false,
        ),
    ],
};

/// `mic` (`src/av/mic/materialicons/24px.svg`).
pub const MIC: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 14c1.66 0 2.99-1.34 2.99-3L15 5c0-1.66-1.34-3-3-3S9 3.34 9 5v6c0 1.66 1.34 3 3 3zm5.3-3c0 3-2.54 5.1-5.3 5.1S6.7 14 6.7 11H5c0 3.41 2.72 6.23 6 6.72V21h2v-3.28c3.28-.48 6-3.3 6-6.72h-1.7z",
        false,
    )],
};

/// `mic_off` (`src/av/mic_off/materialicons/24px.svg`): el microfono
/// apagado de la pildora del agente (Android `Icons.Filled.MicOff`).
pub const MIC_OFF: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19 11h-1.7c0 .74-.16 1.43-.43 2.05l1.23 1.23c.56-.98.9-2.09.9-3.28zm-4.02.17c0-.06.02-.11.02-.17V5c0-1.66-1.34-3-3-3S9 3.34 9 5v.18l5.98 5.99zM4.27 3L3 4.27l6.01 6.01V11c0 1.66 1.33 3 2.99 3 .22 0 .44-.03.65-.08l1.66 1.66c-.71.33-1.5.52-2.31.52-2.76 0-5.3-2.1-5.3-5.1H5c0 3.41 2.72 6.23 6 6.72V21h2v-3.28c.91-.13 1.77-.45 2.54-.9L19.73 21 21 19.73 4.27 3z",
        false,
    )],
};

/// `power_settings_new` (`src/action/power_settings_new/materialicons/24px.svg`):
/// terminar la conversacion con el agente (Android
/// `Icons.Filled.PowerSettingsNew`).
pub const POWER_SETTINGS_NEW: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M13 3h-2v10h2V3zm4.83 2.17l-1.42 1.42C17.99 7.86 19 9.81 19 12c0 3.87-3.13 7-7 7s-7-3.13-7-7c0-2.19 1.01-4.14 2.58-5.42L6.17 5.17C4.23 6.82 3 9.26 3 12c0 4.97 4.03 9 9 9s9-4.03 9-9c0-2.74-1.23-5.18-3.17-6.83z",
        false,
    )],
};

/// `more_vert` (`src/navigation/more_vert/materialicons/24px.svg`).
pub const MORE_VERT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 8c1.1 0 2-.9 2-2s-.9-2-2-2-2 .9-2 2 .9 2 2 2zm0 2c-1.1 0-2 .9-2 2s.9 2 2 2 2-.9 2-2-.9-2-2-2zm0 6c-1.1 0-2 .9-2 2s.9 2 2 2 2-.9 2-2-.9-2-2-2z",
        false,
    )],
};

/// `edit_note` (`src/editor/edit_note/materialicons/24px.svg`): editar el
/// TEXTO (las celdas de una hoja, una nota). El lapiz a secas (`EDIT`) es
/// anotar encima, en todos los visores: no se confunden (19-oct-2026).
pub const EDIT_NOTE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3 10h11v2H3v-2zm0-2h11V6H3v2zm0 8h7v-2H3v2zm15.01-3.13.71-.71c.39-.39 1.02-.39 1.41 0l.71.71c.39.39.39 1.02 0 1.41l-.71.71-2.12-2.12zm-.71.71-5.3 5.3V21h2.12l5.3-5.3-2.12-2.12z",
        false,
    )],
};

/// `crop_free` (`src/image/crop_free/materialicons/24px.svg`): el marco
/// para imprimir de los visores (las cuatro esquinas de un recuadro).
pub const CROP_FREE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3 5v4h2V5h4V3H5c-1.1 0-2 .9-2 2zm2 10H3v4c0 1.1.9 2 2 2h4v-2H5v-4zm14 4h-4v2h4c1.1 0 2-.9 2-2v-4h-2v4zm0-16h-4v2h4v4h2V5c0-1.1-.9-2-2-2z",
        false,
    )],
};

/// `open_in_new` (`src/action/open_in_new/materialicons/24px.svg`).
pub const OPEN_IN_NEW: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19 19H5V5h7V3H5c-1.11 0-2 .9-2 2v14c0 1.1.89 2 2 2h14c1.1 0 2-.9 2-2v-7h-2v7zM14 3v2h3.59l-9.83 9.83 1.41 1.41L19 6.41V10h2V3h-7z",
        false,
    )],
};

/// `palette` (`src/image/palette/materialicons/24px.svg`).
pub const PALETTE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12,2C6.49,2,2,6.49,2,12s4.49,10,10,10c1.38,0,2.5-1.12,2.5-2.5c0-0.61-0.23-1.2-0.64-1.67c-0.08-0.1-0.13-0.21-0.13-0.33 c0-0.28,0.22-0.5,0.5-0.5H16c3.31,0,6-2.69,6-6C22,6.04,17.51,2,12,2z M17.5,13c-0.83,0-1.5-0.67-1.5-1.5c0-0.83,0.67-1.5,1.5-1.5 s1.5,0.67,1.5,1.5C19,12.33,18.33,13,17.5,13z M14.5,9C13.67,9,13,8.33,13,7.5C13,6.67,13.67,6,14.5,6S16,6.67,16,7.5 C16,8.33,15.33,9,14.5,9z M5,11.5C5,10.67,5.67,10,6.5,10S8,10.67,8,11.5C8,12.33,7.33,13,6.5,13S5,12.33,5,11.5z M11,7.5 C11,8.33,10.33,9,9.5,9S8,8.33,8,7.5C8,6.67,8.67,6,9.5,6S11,6.67,11,7.5z",
        false,
    )],
};

/// `pause` (`src/av/pause/materialicons/24px.svg`).
pub const PAUSE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno("M6 19h4V5H6v14zm8-14v14h4V5h-4z", false)],
};

/// `photo_library` (`src/image/photo_library/materialicons/24px.svg`). La
/// galeria de capturas, como `Icons.Filled.PhotoLibrary` en el movil.
pub const PHOTO_LIBRARY: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M22 16V4c0-1.1-.9-2-2-2H8c-1.1 0-2 .9-2 2v12c0 1.1.9 2 2 2h12c1.1 0 2-.9 2-2zm-11-4l2.03 2.71L16 11l4 5H8l3-4zM2 6v14c0 1.1.9 2 2 2h14v-2H4V6H2z",
        false,
    )],
};

/// `play_arrow` (`src/av/play_arrow/materialicons/24px.svg`).
pub const PLAY_ARROW: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno("M8 5v14l11-7z", false)],
};

/// `public` (`src/social/public/materialicons/24px.svg`).
pub const PUBLIC: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm-1 17.93c-3.95-.49-7-3.85-7-7.93 0-.62.08-1.21.21-1.79L9 15v1c0 1.1.9 2 2 2v1.93zm6.9-2.54c-.26-.81-1-1.39-1.9-1.39h-1v-3c0-.55-.45-1-1-1H8v-2h2c.55 0 1-.45 1-1V7h2c1.1 0 2-.9 2-2v-.41c2.93 1.19 5 4.06 5 7.41 0 2.08-.8 3.97-2.1 5.39z",
        false,
    )],
};

/// `push_pin` (`src/content/push_pin/materialicons/24px.svg`).
pub const PUSH_PIN: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M16,9V4l1,0c0.55,0,1-0.45,1-1v0c0-0.55-0.45-1-1-1H7C6.45,2,6,2.45,6,3v0 c0,0.55,0.45,1,1,1l1,0v5c0,1.66-1.34,3-3,3h0v2h5.97v7l1,1l1-1v-7H19v-2h0C17.34,12,16,10.66,16,9z",
        true,
    )],
};

/// `inbox` (`src/content/inbox/materialicons/24px.svg`): la bandeja
/// temporal (12-dic-2026).
pub const INBOX: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19 3H4.99c-1.11 0-1.98.89-1.98 2L3 19c0 1.1.88 2 1.99 2H19c1.1 0 2-.9 2-2V5c0-1.11-.9-2-2-2zm0 12h-4c0 1.66-1.35 3-3 3s-3-1.34-3-3H4.99V5H19v10z",
        false,
    )],
};

/// `record_voice_over` (`src/action/record_voice_over/materialicons/24px.svg`).
pub const RECORD_VOICE_OVER: Icono = Icono {
    vista: VISTA,
    trazos: &[
        relleno(
            "M9 15c-2.67 0-8 1.34-8 4v2h16v-2c0-2.66-5.33-4-8-4zm7.76-9.64l-1.68 1.69c.84 1.18.84 2.71 0 3.89l1.68 1.69c2.02-2.02 2.02-5.07 0-7.27zM20.07 2l-1.63 1.63c2.77 3.02 2.77 7.56 0 10.74L20.07 16c3.9-3.89 3.91-9.95 0-14z",
            false,
        ),
        relleno("M5 9a4 4 0 1 0 8 0a4 4 0 1 0 -8 0z", false),
    ],
};

/// `replay_10` (`src/av/replay_10/materialicons/24px.svg`): retroceder diez
/// segundos. Las mismas tres figuras que `forward_10`, con la flecha al
/// otro lado; aqui el «1» ya viene como trayecto en el SVG.
pub const REPLAY_10: Icono = Icono {
    vista: VISTA,
    trazos: &[
        relleno(
            "M11.99,5V1l-5,5l5,5V7c3.31,0,6,2.69,6,6s-2.69,6-6,6s-6-2.69-6-6h-2c0,4.42,3.58,8,8,8s8-3.58,8-8S16.41,5,11.99,5z",
            false,
        ),
        relleno(
            "M10.89,16h-0.85v-3.26l-1.01,0.31v-0.69l1.77-0.63h0.09V16z",
            false,
        ),
        relleno(
            "M15.17,14.24c0,0.32-0.03,0.6-0.1,0.82s-0.17,0.42-0.29,0.57s-0.28,0.26-0.45,0.33s-0.37,0.1-0.59,0.1 s-0.41-0.03-0.59-0.1s-0.33-0.18-0.46-0.33s-0.23-0.34-0.3-0.57s-0.11-0.5-0.11-0.82V13.5c0-0.32,0.03-0.6,0.1-0.82 s0.17-0.42,0.29-0.57s0.28-0.26,0.45-0.33s0.37-0.1,0.59-0.1s0.41,0.03,0.59,0.1c0.18,0.07,0.33,0.18,0.46,0.33 s0.23,0.34,0.3,0.57s0.11,0.5,0.11,0.82V14.24z M14.32,13.38c0-0.19-0.01-0.35-0.04-0.48s-0.07-0.23-0.12-0.31 s-0.11-0.14-0.19-0.17s-0.16-0.05-0.25-0.05s-0.18,0.02-0.25,0.05s-0.14,0.09-0.19,0.17s-0.09,0.18-0.12,0.31 s-0.04,0.29-0.04,0.48v0.97c0,0.19,0.01,0.35,0.04,0.48s0.07,0.24,0.12,0.32s0.11,0.14,0.19,0.17s0.16,0.05,0.25,0.05 s0.18-0.02,0.25-0.05s0.14-0.09,0.19-0.17s0.09-0.19,0.11-0.32s0.04-0.29,0.04-0.48V13.38z",
            false,
        ),
    ],
};

/// `reply` (`src/content/reply/materialicons/24px.svg`).
pub const REPLY: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M10 9V5l-7 7 7 7v-4.1c5 0 8.5 1.6 11 5.1-1-5-4-10-11-11z",
        false,
    )],
};

/// `save` (`src/content/save/materialicons/24px.svg`): «Guardar» lo
/// abierto de paso en un chat (`guardar_de_paso`).
pub const SAVE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M17 3H5c-1.11 0-2 .9-2 2v14c0 1.1.89 2 2 2h14c1.1 0 2-.9 2-2V7l-4-4zm-5 16c-1.66 0-3-1.34-3-3s1.34-3 3-3 3 1.34 3 3-1.34 3-3 3zm3-10H5V5h10v4z",
        false,
    )],
};

/// `settings` (`src/action/settings/materialicons/24px.svg`): el engranaje
/// de la cabecera del visor, al lado del marcador (v0.66 del movil).
pub const SETTINGS: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19.14,12.94c0.04-0.3,0.06-0.61,0.06-0.94c0-0.32-0.02-0.64-0.07-0.94l2.03-1.58c0.18-0.14,0.23-0.41,0.12-0.61 l-1.92-3.32c-0.12-0.22-0.37-0.29-0.59-0.22l-2.39,0.96c-0.5-0.38-1.03-0.7-1.62-0.94L14.4,2.81c-0.04-0.24-0.24-0.41-0.48-0.41 h-3.84c-0.24,0-0.43,0.17-0.47,0.41L9.25,5.35C8.66,5.59,8.12,5.92,7.63,6.29L5.24,5.33c-0.22-0.08-0.47,0-0.59,0.22L2.74,8.87 C2.62,9.08,2.66,9.34,2.86,9.48l2.03,1.58C4.84,11.36,4.8,11.69,4.8,12s0.02,0.64,0.07,0.94l-2.03,1.58 c-0.18,0.14-0.23,0.41-0.12,0.61l1.92,3.32c0.12,0.22,0.37,0.29,0.59,0.22l2.39-0.96c0.5,0.38,1.03,0.7,1.62,0.94l0.36,2.54 c0.05,0.24,0.24,0.41,0.48,0.41h3.84c0.24,0,0.44-0.17,0.47-0.41l0.36-2.54c0.59-0.24,1.13-0.56,1.62-0.94l2.39,0.96 c0.22,0.08,0.47,0,0.59-0.22l1.92-3.32c0.12-0.22,0.07-0.47-0.12-0.61L19.14,12.94z M12,15.6c-1.98,0-3.6-1.62-3.6-3.6 s1.62-3.6,3.6-3.6s3.6,1.62,3.6,3.6S13.98,15.6,12,15.6z",
        false,
    )],
};

/// `search` (`src/action/search/materialicons/24px.svg`).
pub const SEARCH: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M15.5 14h-.79l-.28-.27C15.41 12.59 16 11.11 16 9.5 16 5.91 13.09 3 9.5 3S3 5.91 3 9.5 5.91 16 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z",
        false,
    )],
};

/// `send` (`src/content/send/materialicons/24px.svg`).
pub const SEND: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno("M2.01 21L23 12 2.01 3 2 10l15 2-15 2z", false)],
};

/// `stop` (`src/av/stop/materialicons/24px.svg`).
pub const STOP: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno("M6 6h12v12H6z", false)],
};

/// `subtitles` (`src/av/subtitles/materialicons/24px.svg`).
pub const SUBTITLES: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M20 4H4c-1.1 0-2 .9-2 2v12c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V6c0-1.1-.9-2-2-2zM4 12h4v2H4v-2zm10 6H4v-2h10v2zm6 0h-4v-2h4v2zm0-4H10v-2h10v2z",
        false,
    )],
};

/// `table_chart` (`src/editor/table_chart/materialicons/24px.svg`).
pub const TABLE_CHART: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M10 10.02h5V21h-5zM17 21h3c1.1 0 2-.9 2-2v-9h-5v11zm3-18H5c-1.1 0-2 .9-2 2v3h19V5c0-1.1-.9-2-2-2zM3 19c0 1.1.9 2 2 2h3V10H3v9z",
        false,
    )],
};

/// `view_in_ar` (`src/action/view_in_ar/materialicons/24px.svg`).
pub const VIEW_IN_AR: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M18.25 7.6l-5.5-3.18c-.46-.27-1.04-.27-1.5 0L5.75 7.6c-.46.27-.75.76-.75 1.3v6.35c0 .54.29 1.03.75 1.3l5.5 3.18c.46.27 1.04.27 1.5 0l5.5-3.18c.46-.27.75-.76.75-1.3V8.9c0-.54-.29-1.03-.75-1.3zM7 14.96v-4.62l4 2.32v4.61l-4-2.31zm5-4.03L8 8.61l4-2.31 4 2.31-4 2.32zm1 6.34v-4.61l4-2.32v4.62l-4 2.31zM7 2H3.5C2.67 2 2 2.67 2 3.5V7h2V4h3V2zm10 0h3.5c.83 0 1.5.67 1.5 1.5V7h-2V4h-3V2zM7 22H3.5c-.83 0-1.5-.67-1.5-1.5V17h2v3h3v2zm10 0h3.5c.83 0 1.5-.67 1.5-1.5V17h-2v3h-3v2z",
        false,
    )],
};

/// `wifi` (`src/notification/wifi/materialicons/24px.svg`).
pub const WIFI: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M1 9l2 2c4.97-4.97 13.03-4.97 18 0l2-2C16.93 2.93 7.08 2.93 1 9zm8 8l3 3 3-3c-1.65-1.66-4.34-1.66-6 0zm-4-4l2 2c2.76-2.76 7.24-2.76 10 0l2-2C15.14 9.14 8.87 9.14 5 13z",
        false,
    )],
};

// --- Los de la voz (B7, B9, B11): banderita, llamada, persona, altavoz y
// repetir, los mismos `Icons.Filled.*` que `LetraActivity`,
// `LlamadaSecretaActivity` y `PronunciarActivity`.

/// `flag` (`src/content/flag/materialicons/24px.svg`).
pub const FLAG: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno("M14.4 6L14 4H5v17h2v-7h5.6l.4 2h7V6z", false)],
};

/// `call` (`src/communication/call/materialicons/24px.svg`).
pub const CALL: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M20.01 15.38c-1.23 0-2.42-.2-3.53-.56-.35-.12-.74-.03-1.01.24l-1.57 1.97c-2.83-1.35-5.48-3.9-6.89-6.83l1.95-1.66c.27-.28.35-.67.24-1.02-.37-1.11-.56-2.3-.56-3.53 0-.54-.45-.99-.99-.99H4.19C3.65 3 3 3.24 3 3.99 3 13.28 10.73 21 20.01 21c.71 0 .99-.63.99-1.18v-3.45c0-.54-.45-.99-.99-.99z",
        false,
    )],
};

/// `call_end` (`src/communication/call_end/materialicons/24px.svg`).
pub const CALL_END: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 9c-1.6 0-3.15.25-4.6.72v3.1c0 .39-.23.74-.56.9-.98.49-1.87 1.12-2.66 1.85-.18.18-.43.28-.7.28-.28 0-.53-.11-.71-.29L.29 13.08c-.18-.17-.29-.42-.29-.7 0-.28.11-.53.29-.71C3.34 8.78 7.46 7 12 7s8.66 1.78 11.71 4.67c.18.18.29.43.29.71 0 .28-.11.53-.29.71l-2.48 2.48c-.18.18-.43.29-.71.29-.27 0-.52-.11-.7-.28-.79-.74-1.69-1.36-2.67-1.85-.33-.16-.56-.5-.56-.9v-3.1C15.15 9.25 13.6 9 12 9z",
        false,
    )],
};

/// `person` (`src/social/person/materialicons/24px.svg`).
pub const PERSON: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 12c2.21 0 4-1.79 4-4s-1.79-4-4-4-4 1.79-4 4 1.79 4 4 4zm0 2c-2.67 0-8 1.34-8 4v2h16v-2c0-2.66-5.33-4-8-4z",
        false,
    )],
};

/// `volume_up` (`src/av/volume_up/materialicons/24px.svg`).
pub const VOLUME_UP: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3 9v6h4l5 5V4L7 9H3zm13.5 3c0-1.77-1.02-3.29-2.5-4.03v8.05c1.48-.73 2.5-2.25 2.5-4.02zM14 3.23v2.06c2.89.86 5 3.54 5 6.71s-2.11 5.85-5 6.71v2.06c4.01-.91 7-4.49 7-8.77s-2.99-7.86-7-8.77z",
        false,
    )],
};

/// `replay` (`src/av/replay/materialicons/24px.svg`).
pub const REPLAY: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 5V1L7 6l5 5V7c3.31 0 6 2.69 6 6s-2.69 6-6 6-6-2.69-6-6H4c0 4.42 3.58 8 8 8s8-3.58 8-8-3.58-8-8-8z",
        false,
    )],
};

/// `undo` (`src/content/undo/materialicons/24px.svg`): «Deshacer» de una
/// tarea quitada en la ventana de tareas.
pub const UNDO: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12.5 8c-2.65 0-5.05.99-6.9 2.6L2 7v9h9l-3.62-3.62c1.39-1.16 3.16-1.88 5.12-1.88 3.54 0 6.55 2.31 7.6 5.5l2.37-.78C21.08 11.03 17.15 8 12.5 8z",
        false,
    )],
};

/// `keyboard_arrow_up` (`src/hardware/keyboard_arrow_up/materialicons/24px.svg`):
/// subir una tarea en su lista.
pub const KEYBOARD_ARROW_UP: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M7.41 15.41L12 10.83l4.59 4.58L18 14l-6-6-6 6z",
        false,
    )],
};

/// `calendar_month` (`src/action/calendar_month/materialicons/24px.svg`):
/// el calendario del timeline.
pub const CALENDAR_MONTH: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19 4h-1V2h-2v2H8V2H6v2H5c-1.11 0-1.99.9-1.99 2L3 20c0 1.1.89 2 2 2h14c1.1 0 2-.9 2-2V6c0-1.1-.9-2-2-2zm0 16H5V10h14v10zM9 14H7v-2h2v2zm4 0h-2v-2h2v2zm4 0h-2v-2h2v2zm-8 4H7v-2h2v2zm4 0h-2v-2h2v2zm4 0h-2v-2h2v2z",
        false,
    )],
};

/// `timeline` (`src/action/timeline/materialicons/24px.svg`): el boton y la
/// entrada de la bandeja del timeline.
/// `terrain` (el perfil del replanteo, Android 0.239).
pub const TERRAIN: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M14 6l-3.75 5 2.85 3.8-1.6 1.2C9.81 13.75 7 10 7 10l-6 8h22L14 6z",
        false,
    )],
};

pub const TIMELINE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M23 8c0 1.1-.9 2-2 2-.18 0-.35-.02-.51-.07l-3.56 3.55c.05.16.07.34.07.52 0 1.1-.9 2-2 2s-2-.9-2-2c0-.18.02-.36.07-.52l-2.55-2.55c-.16.05-.34.07-.52.07s-.36-.02-.52-.07l-4.55 4.56c.05.16.07.33.07.51 0 1.1-.9 2-2 2s-2-.9-2-2 .9-2 2-2c.18 0 .35.02.51.07l4.56-4.55C8.02 9.36 8 9.18 8 9c0-1.1.9-2 2-2s2 .9 2 2c0 .18-.02.36-.07.52l2.55 2.55c.16-.05.34-.07.52-.07s.36.02.52.07l3.55-3.56C19.02 8.35 19 8.18 19 8c0-1.1.9-2 2-2s2 .9 2 2z",
        false,
    )],
};

/// `chevron_left` y `chevron_right` (`src/navigation/…/materialicons/24px.svg`):
/// el mes anterior y el siguiente del calendario del timeline.
pub const CHEVRON_LEFT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M15.41 7.41L14 6l-6 6 6 6 1.41-1.41L10.83 12z",
        false,
    )],
};

pub const CHEVRON_RIGHT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M10 6L8.59 7.41 13.17 12l-4.58 4.59L10 18l6-6z",
        false,
    )],
};

/// `redo` (`src/content/redo/materialicons/24px.svg`): «Rehacer» en la hoja
/// del pin.
pub const REDO: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M18.4 10.6C16.55 8.99 14.15 8 11.5 8c-4.65 0-8.58 3.03-9.96 7.22L3.9 16c1.05-3.19 4.05-5.5 7.6-5.5 1.95 0 3.73.72 5.12 1.88L13 16h9V7l-3.6 3.6z",
        false,
    )],
};

/// `visibility` (`src/action/visibility/materialicons/24px.svg`): «Ver», de
/// vuelta del modo editar de la hoja del pin.
pub const VISIBILITY: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 4.5C7 4.5 2.73 7.61 1 12c1.73 4.39 6 7.5 11 7.5s9.27-3.11 11-7.5c-1.73-4.39-6-7.5-11-7.5zM12 17c-2.76 0-5-2.24-5-5s2.24-5 5-5 5 2.24 5 5-2.24 5-5 5zm0-8c-1.66 0-3 1.34-3 3s1.34 3 3 3 3-1.34 3-3-1.34-3-3-3z",
        false,
    )],
};

/// `visibility_off` (`src/action/visibility_off/materialicons/24px.svg`):
/// el ojito tachado de las listas de los visores, con la lista escondida
/// (Android `Icons.Filled.VisibilityOff`).
pub const VISIBILITY_OFF: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 7c2.76 0 5 2.24 5 5 0 .65-.13 1.26-.36 1.83l2.92 2.92c1.51-1.26 2.7-2.89 3.43-4.75-1.73-4.39-6-7.5-11-7.5-1.4 0-2.74.25-3.98.7l2.16 2.16C10.74 7.13 11.35 7 12 7zM2 4.27l2.28 2.28.46.46C3.08 8.3 1.78 10.02 1 12c1.73 4.39 6 7.5 11 7.5 1.55 0 3.03-.3 4.38-.84l.42.42L19.73 22 21 20.73 3.27 3 2 4.27zM7.53 9.8l1.55 1.55c-.05.21-.08.43-.08.65 0 1.66 1.34 3 3 3 .22 0 .44-.03.65-.08l1.55 1.55c-.67.33-1.41.53-2.2.53-2.76 0-5-2.24-5-5 0-.79.2-1.53.53-2.2zm4.31-.78l3.15 3.15.02-.16c0-1.66-1.34-3-3-3l-.17.01z",
        false,
    )],
};

/// `format_bold` (`src/editor/format_bold/materialicons/24px.svg`): la
/// negrita de la hoja del pin.
pub const FORMAT_BOLD: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M15.6 10.79c.97-.67 1.65-1.77 1.65-2.79 0-2.26-1.75-4-4-4H7v14h7.04c2.09 0 3.71-1.7 3.71-3.79 0-1.52-.86-2.82-2.15-3.42zM10 6.5h3c.83 0 1.5.67 1.5 1.5s-.67 1.5-1.5 1.5h-3v-3zm3.5 9H10v-3h3.5c.83 0 1.5.67 1.5 1.5s-.67 1.5-1.5 1.5z",
        false,
    )],
};

/// `format_italic` (`src/editor/format_italic/materialicons/24px.svg`): la
/// cursiva de la hoja del pin.
pub const FORMAT_ITALIC: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M10 4v3h2.21l-3.42 8H6v3h8v-3h-2.21l3.42-8H18V4z",
        false,
    )],
};

/// `format_underlined` (`src/editor/format_underlined/materialicons/24px.svg`).
pub const FORMAT_UNDERLINED: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 17c3.31 0 6-2.69 6-6V3h-2.5v8c0 1.93-1.57 3.5-3.5 3.5S8.5 12.93 8.5 11V3H6v8c0 3.31 2.69 6 6 6zm-7 2v2h14v-2H5z",
        false,
    )],
};

/// `format_strikethrough` (`src/editor/format_strikethrough/materialicons/24px.svg`).
pub const FORMAT_STRIKETHROUGH: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M10 19h4v-3h-4v3zM5 4v3h5v3h4V7h5V4H5zM3 14h18v-2H3v2z",
        false,
    )],
};

/// `format_color_fill` (`src/editor/format_color_fill/materialicons/24px.svg`):
/// resaltar (el fondo de la celda).
pub const FORMAT_COLOR_FILL: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M16.56 8.94L7.62 0 6.21 1.41l2.38 2.38-5.15 5.15c-.59.59-.59 1.54 0 2.12l5.5 5.5c.29.29.68.44 1.06.44s.77-.15 1.06-.44l5.5-5.5c.59-.58.59-1.53 0-2.12zM5.21 10L10 5.21 14.79 10H5.21zM19 11.5s-2 2.17-2 3.5c0 1.1.9 2 2 2s2-.9 2-2c0-1.33-2-3.5-2-3.5zM2 20h20v4H2v-4z",
        false,
    )],
};

/// `dark_mode` (`src/device/dark_mode/materialicons/24px.svg`): la luna de
/// la barra de los pines-lector, para pasar los visores a oscuro.
pub const DARK_MODE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12,3c-4.97,0-9,4.03-9,9s4.03,9,9,9s9-4.03,9-9c0-0.46-0.04-0.92-0.1-1.36c-0.98,1.37-2.58,2.26-4.4,2.26 c-2.98,0-5.4-2.42-5.4-5.4c0-1.81,0.89-3.42,2.26-4.4C12.92,3.04,12.46,3,12,3L12,3z",
        false,
    )],
};

/// `format_color_text` (`src/editor/format_color_text/materialicons/24px.svg`):
/// el color de la letra.
pub const FORMAT_COLOR_TEXT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M2 20h20v4H2v-4zm3.49-3h2.42l1.27-3.58h5.65L16.09 17h2.42L13.25 3h-2.5L5.49 17zm4.42-5.61l2.03-5.79h.12l2.03 5.79H9.91z",
        false,
    )],
};

/// `format_align_left` (`src/editor/format_align_left/materialicons/24px.svg`).
pub const FORMAT_ALIGN_LEFT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M15 15H3v2h12v-2zm0-8H3v2h12V7zM3 13h18v-2H3v2zm0 8h18v-2H3v2zM3 3v2h18V3H3z",
        false,
    )],
};

/// `format_align_center` (`src/editor/format_align_center/materialicons/24px.svg`).
pub const FORMAT_ALIGN_CENTER: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M7 15v2h10v-2H7zm-4 6h18v-2H3v2zm0-8h18v-2H3v2zm4-6v2h10V7H7zM3 3v2h18V3H3z",
        false,
    )],
};

/// `format_align_right` (`src/editor/format_align_right/materialicons/24px.svg`).
pub const FORMAT_ALIGN_RIGHT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3 21h18v-2H3v2zm6-4h12v-2H9v2zm-6-4h18v-2H3v2zm6-4h12V7H9v2zM3 3v2h18V3H3z",
        false,
    )],
};

/// `wrap_text` (`src/editor/wrap_text/materialicons/24px.svg`): ajustar el
/// texto a la celda.
pub const WRAP_TEXT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M4 19h6v-2H4v2zM20 5H4v2h16V5zm-3 6H4v2h13.25c1.1 0 2 .9 2 2s-.9 2-2 2H15v-2l-3 3 3 3v-2h2c2.21 0 4-1.79 4-4s-1.79-4-4-4z",
        false,
    )],
};

/// `format_clear` (`src/editor/format_clear/materialicons/24px.svg`): borrar
/// el formato.
pub const FORMAT_CLEAR: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3.27 5L2 6.27l6.97 6.97L6.5 19h3l1.57-3.66L16.73 21 18 19.73 3.55 5.27 3.27 5zM6 5v.18L8.82 8h2.4l-.72 1.68 2.1 2.1L14.21 8H20V5H6z",
        false,
    )],
};

/// `numbers` (`src/editor/numbers/materialicons/24px.svg`): el formato del
/// numero (general, moneda, porcentaje, fecha).
pub const NUMBERS: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M20.5 10l.5-2h-4l1-4h-2l-1 4h-4l1-4h-2L9 8H5l-.5 2h4l-1 4h-4L3 16h4l-1 4h2l1-4h4l-1 4h2l1-4h4l.5-2h-4l1-4h4zm-7 4h-4l1-4h4l-1 4z",
        false,
    )],
};

/// `light_mode` (`src/device/light_mode/materialicons/24px.svg`): el sol,
/// para volver a claro.
pub const LIGHT_MODE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12,7c-2.76,0-5,2.24-5,5s2.24,5,5,5s5-2.24,5-5S14.76,7,12,7L12,7z M2,13l2,0c0.55,0,1-0.45,1-1s-0.45-1-1-1l-2,0 c-0.55,0-1,0.45-1,1S1.45,13,2,13z M20,13l2,0c0.55,0,1-0.45,1-1s-0.45-1-1-1l-2,0c-0.55,0-1,0.45-1,1S19.45,13,20,13z M11,2v2 c0,0.55,0.45,1,1,1s1-0.45,1-1V2c0-0.55-0.45-1-1-1S11,1.45,11,2z M11,20v2c0,0.55,0.45,1,1,1s1-0.45,1-1v-2c0-0.55-0.45-1-1-1 C11.45,19,11,19.45,11,20z M5.99,4.58c-0.39-0.39-1.03-0.39-1.41,0c-0.39,0.39-0.39,1.03,0,1.41l1.06,1.06 c0.39,0.39,1.03,0.39,1.41,0s0.39-1.03,0-1.41L5.99,4.58z M18.36,16.95c-0.39-0.39-1.03-0.39-1.41,0c-0.39,0.39-0.39,1.03,0,1.41 l1.06,1.06c0.39,0.39,1.03,0.39,1.41,0c0.39-0.39,0.39-1.03,0-1.41L18.36,16.95z M19.42,5.99c0.39-0.39,0.39-1.03,0-1.41 c-0.39-0.39-1.03-0.39-1.41,0l-1.06,1.06c-0.39,0.39-0.39,1.03,0,1.41s1.03,0.39,1.41,0L19.42,5.99z M7.05,18.36 c0.39-0.39,0.39-1.03,0-1.41c-0.39-0.39-1.03-0.39-1.41,0l-1.06,1.06c-0.39,0.39-0.39,1.03,0,1.41s1.03,0.39,1.41,0L7.05,18.36z",
        false,
    )],
};

/// `group` (`src/social/group/materialicons/24px.svg`): las dos personas
/// de la chapa de un chat compartido y de «Chat compartido» en el «+».
pub const GROUP: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M16 11c1.66 0 2.99-1.34 2.99-3S17.66 5 16 5c-1.66 0-3 1.34-3 3s1.34 3 3 3zm-8 0c1.66 0 2.99-1.34 2.99-3S9.66 5 8 5C6.34 5 5 6.34 5 8s1.34 3 3 3zm0 2c-2.33 0-7 1.17-7 3.5V19h14v-2.5c0-2.33-4.67-3.5-7-3.5zm8 0c-.29 0-.62.02-.97.05 1.16.84 1.97 1.97 1.97 3.45V19h6v-2.5c0-2.33-4.67-3.5-7-3.5z",
        false,
    )],
};

/// `directions_walk` (`src/maps/directions_walk/materialicons/24px.svg`):
/// el paseo en primera persona del visor de modelos 3D (21-nov-2026, como
/// el boton del paseo de Android).
pub const DIRECTIONS_WALK: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M13.5 5.5c1.1 0 2-.9 2-2s-.9-2-2-2-2 .9-2 2 .9 2 2 2zM9.8 8.9L7 23h2.1l1.8-8 2.1 2v6h2v-7.5l-2.1-2 .6-3C14.8 12 16.8 13 19 13v-2c-1.9 0-3.5-1-4.3-2.4l-1-1.6c-.4-.6-1-1-1.7-1-.3 0-.5.1-.8.1L6 8.3V13h2V9.6l1.8-.7",
        false,
    )],
};

/// `info` (`src/action/info/materialicons/24px.svg`): «Datos y planos» del
/// visor de modelos 3D (lo que trae un Revit), como en Android.
pub const INFO: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm1 15h-2v-6h2v6zm0-8h-2V7h2v2z",
        false,
    )],
};

/// `grid_on` (`src/image/grid_on/materialicons/24px.svg`): las aristas del
/// visor de modelos 3D, a la vista en su barra como en Android (`GridOn`,
/// 21-nov-2026).
pub const GRID_ON: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M20 2H4c-1.1 0-2 .9-2 2v16c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2zM8 20H4v-4h4v4zm0-6H4v-4h4v4zm0-6H4V4h4v4zm6 12h-4v-4h4v4zm0-6h-4v-4h4v4zm0-6h-4V4h4v4zm6 12h-4v-4h4v4zm0-6h-4v-4h4v4zm0-6h-4V4h4v4z",
        false,
    )],
};

/// `map` (`src/maps/map/materialicons/24px.svg`): la vista en planta del
/// visor de modelos 3D, como en Android (`Map`, 21-nov-2026).
pub const MAP: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M20.5 3l-.16.03L15 5.1 9 3 3.36 4.9c-.21.07-.36.25-.36.48V20.5c0 .28.22.5.5.5l.16-.03L9 18.9l6 2.1 5.64-1.9c.21-.07.36-.25.36-.48V3.5c0-.28-.22-.5-.5-.5zM15 19l-6-2.11V5l6 2.11V19z",
        false,
    )],
};

/// `format_size` (`src/editor/format_size/materialicons/24px.svg`): «Letra
/// y espaciado» del lector de Word, a la vista en su barra como en Android
/// (`FormatSize`, 21-nov-2026).
pub const FORMAT_SIZE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M9 4v3h5v12h3V7h5V4H9zm-6 8h3v7h3v-7h3V9H3v3z",
        false,
    )],
};

/// `skip_next` (`src/av/skip_next/materialicons/24px.svg`; la barra de lo que
/// suena, Android 0.248).
pub const SKIP_NEXT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno("M6 18l8.5-6L6 6v12zM16 6v12h2V6h-2z", false)],
};

/// `skip_previous` (`src/av/skip_previous/materialicons/24px.svg`; la barra de lo que
/// suena, Android 0.248).
pub const SKIP_PREVIOUS: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno("M6 6h2v12H6zm3.5 6l8.5 6V6z", false)],
};

/// `repeat` (`src/av/repeat/materialicons/24px.svg`; la barra de lo que
/// suena, Android 0.248).
pub const REPEAT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M7 7h10v3l4-4-4-4v3H5v6h2V7zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2v4z",
        false,
    )],
};

/// `shuffle` (`src/av/shuffle/materialicons/24px.svg`; la barra de lo que
/// suena, Android 0.248).
pub const SHUFFLE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M10.59 9.17L5.41 4 4 5.41l5.17 5.17 1.42-1.41zM14.5 4l2.04 2.04L4 18.59 5.41 20 17.96 7.46 20 9.5V4h-5.5zm.33 9.41l-1.41 1.41 3.13 3.13L14.5 20H20v-5.5l-2.04 2.04-3.13-3.13z",
        false,
    )],
};

/// `check` (`src/navigation/check/materialicons/24px.svg`; la barra de lo que
/// suena, Android 0.248).
pub const CHECK: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M9 16.17L4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z",
        false,
    )],
};

/// `zoom_out_map` (`src/maps/zoom_out_map/materialicons/24px.svg`): «Encuadrar»
/// del visor de puntos (Android `Icons.Filled.ZoomOutMap`).
pub const ZOOM_OUT_MAP: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M15,3l2.3,2.3l-2.89,2.87l1.42,1.42L18.7,6.7L21,9V3H15z M3,9l2.3-2.3l2.87,2.89l1.42-1.42L6.7,5.3L9,3H3V9z M9,21 l-2.3-2.3l2.89-2.87l-1.42-1.42L5.3,17.3L3,15v6H9z M21,15l-2.3,2.3l-2.87-2.89l-1.42,1.42l2.89,2.87L15,21h6V15z",
        false,
    )],
};

/// `text_fields` (`src/editor/text_fields/materialicons/24px.svg`): las
/// etiquetas del visor de puntos (Android `Icons.Filled.TextFields`).
pub const TEXT_FIELDS: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M2.5,4v3h5v12h3V7h5V4H2.5z M21.5,9h-9v3h3v7h3v-7h3V9z",
        false,
    )],
};

/// `satellite_alt` (`src/action/satellite_alt/materialicons/24px.svg`): el
/// fondo de satelite del visor de puntos (Android `Icons.Filled.SatelliteAlt`).
pub const SATELLITE_ALT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M15.44,0.59l-3.18,3.18c-0.78,0.78-0.78,2.05,0,2.83l1.24,1.24l-0.71,0.71L11.55,7.3c-0.78-0.78-2.05-0.78-2.83,0 L7.3,8.72c-0.78,0.78-0.78,2.05,0,2.83l1.24,1.24l-0.71,0.71L6.6,12.25c-0.78-0.78-2.05-0.78-2.83,0l-3.18,3.18 c-0.78,0.78-0.78,2.05,0,2.83l3.54,3.54c0.78,0.78,2.05,0.78,2.83,0l3.18-3.18c0.78-0.78,0.78-2.05,0-2.83l-1.24-1.24l0.71-0.71 l1.24,1.24c0.78,0.78,2.05,0.78,2.83,0l1.41-1.41c0.78-0.78,0.78-2.05,0-2.83L13.84,9.6l0.71-0.71l1.24,1.24 c0.78,0.78,2.05,0.78,2.83,0l3.18-3.18c0.78-0.78,0.78-2.05,0-2.83l-3.54-3.54C17.48-0.2,16.22-0.2,15.44,0.59z M6.6,19.32 l-1.06,1.06L2,16.85l1.06-1.06L6.6,19.32z M8.72,17.2l-1.06,1.06l-3.54-3.54l1.06-1.06L8.72,17.2z M18.26,7.66L17.2,8.72 l-3.54-3.54l1.06-1.06L18.26,7.66z M20.38,5.54L19.32,6.6l-3.54-3.54L16.85,2L20.38,5.54z M14,21l0,2c4.97,0,9-4.03,9-9l-2,0 C21,17.87,17.87,21,14,21z M14,17l0,2c2.76,0,5-2.24,5-5l-2,0C17,15.66,15.66,17,14,17z",
        false,
    )],
};

/// `sentiment_satisfied` (`src/social/sentiment_satisfied/materialicons/24px.svg`):
/// los stickers del chat (27-dic-2026). Los dos ojos van como arcos.
pub const SENTIMENT_SATISFIED: Icono = Icono {
    vista: VISTA,
    trazos: &[
        relleno("M15.5 8a1.5 1.5 0 1 0 0 3a1.5 1.5 0 1 0 0-3z", false),
        relleno("M8.5 8a1.5 1.5 0 1 0 0 3a1.5 1.5 0 1 0 0-3z", false),
        relleno(
            "M12 16c-1.48 0-2.75-.81-3.45-2H6.88c.8 2.05 2.79 3.5 5.12 3.5s4.32-1.45 5.12-3.5h-1.67c-.7 1.19-1.97 2-3.45 2zm-.01-14C6.47 2 2 6.48 2 12s4.47 10 9.99 10C17.52 22 22 17.52 22 12S17.52 2 11.99 2zM12 20c-4.42 0-8-3.58-8-8s3.58-8 8-8 8 3.58 8 8-3.58 8-8 8z",
            false,
        ),
    ],
};

/// Todos, para poder comprobarlos de una vez.
pub const TODOS: &[Icono] = &[
    MORE_HORIZ,
    MIC_LINEA,
    SETTINGS_LINEA,
    SYNC_LINEA,
    DRAW_LINEA,
    IMAGE_LINEA,
    LAYERS_LINEA,
    SCHEDULE,
    FORUM_LINEA,
    SENTIMENT_SATISFIED,
    NOTIFICATIONS_ACTIVE,
    SEARCH_OFF,
    FAVORITE,
    WB_TWILIGHT,
    STYLUS,
    SELECT,
    OPEN_IN_FULL,
    CLOSE_FULLSCREEN,
    QR_CODE_2,
    PRINT,
    PRINT_DISABLED,
    FILTER_NONE,
    ZOOM_OUT_MAP,
    TEXT_FIELDS,
    SATELLITE_ALT,
    VIEW_SIDEBAR,
    SKIP_NEXT,
    SKIP_PREVIOUS,
    REPEAT,
    SHUFFLE,
    CHECK,
    GRID_ON,
    MAP,
    FORMAT_SIZE,
    DIRECTIONS_WALK,
    INFO,
    GROUP,
    SAVE,
    VIDEOCAM,
    PHOTO_CAMERA,
    EDIT_NOTE,
    CROP_FREE,
    MORE_VERT,
    STRAIGHTEN,
    LAYERS,
    CONTENT_CUT,
    FONT_DOWNLOAD,
    FORMAT_ITALIC,
    FORMAT_UNDERLINED,
    FORMAT_STRIKETHROUGH,
    FORMAT_COLOR_FILL,
    FORMAT_COLOR_TEXT,
    FORMAT_ALIGN_LEFT,
    FORMAT_ALIGN_CENTER,
    FORMAT_ALIGN_RIGHT,
    WRAP_TEXT,
    FORMAT_CLEAR,
    NUMBERS,
    DARK_MODE,
    LIGHT_MODE,
    FULLSCREEN,
    FULLSCREEN_EXIT,
    SCREEN_SHARE,
    DRAG_INDICATOR,
    SORT,
    FILTER_LIST,
    TUNE,
    ADD,
    GRID_VIEW,
    CALENDAR_MONTH,
    TERRAIN,
    TIMELINE,
    CHEVRON_LEFT,
    CHEVRON_RIGHT,
    LIGHTBULB,
    PHOTO_LIBRARY,
    FLAG,
    CALL,
    CALL_END,
    PERSON,
    VOLUME_UP,
    REPLAY,
    UNDO,
    REDO,
    VISIBILITY,
    VISIBILITY_OFF,
    FORMAT_BOLD,
    ALARM,
    ARROW_BACK,
    ARROW_FORWARD,
    ATTACH_FILE,
    BOOKMARK_ADD,
    BOOKMARK_BORDER,
    CHECK_BOX,
    CHECK_BOX_OUTLINE_BLANK,
    CHECK_CIRCLE,
    CHECKLIST,
    CLOSE,
    COMPRESS,
    CONTENT_COPY,
    CONTENT_PASTE,
    CROP,
    DELETE,
    DESCRIPTION,
    DRAW,
    EDIT,
    EMOJI_EMOTIONS,
    FOLDER,
    FORUM,
    FORWARD,
    FORWARD_10,
    HEARING,
    IMAGE,
    FILE_DOWNLOAD,
    IOS_SHARE,
    KEYBOARD_ARROW_DOWN,
    KEYBOARD_ARROW_UP,
    LAUNCH,
    LIBRARY_ADD,
    LIBRARY_MUSIC,
    MUSIC_NOTE,
    TIMER,
    SPEED,
    DOCUMENT_SCANNER,
    CLOUD,
    CLOUD_DONE,
    CLOUD_OFF,
    CLOUD_UPLOAD,
    BOOKMARK,
    AUTO_AWESOME,
    LINK,
    LIST,
    LYRICS,
    MENU_BOOK,
    MIC,
    MIC_OFF,
    POWER_SETTINGS_NEW,
    MORE_VERT,
    INBOX,
    OPEN_IN_NEW,
    PALETTE,
    PAUSE,
    PLAY_ARROW,
    PUBLIC,
    PUSH_PIN,
    RECORD_VOICE_OVER,
    REPLAY_10,
    REPLY,
    SEARCH,
    SEND,
    SETTINGS,
    STOP,
    SUBTITLES,
    TABLE_CHART,
    VIEW_IN_AR,
    WIFI,
];

/// `videocam` (`src/av/videocam/materialicons/24px.svg`): grabar tambien el
/// video de la pantalla en «Grabar clase» (25-oct-2026).
pub const VIDEOCAM: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M17 10.5V7c0-.55-.45-1-1-1H4c-.55 0-1 .45-1 1v10c0 .55.45 1 1 1h12c.55 0 1-.45 1-1v-3.5l4 4v-11l-4 4z",
        false,
    )],
};

/// `photo_camera` (`src/image/photo_camera/materialicons/24px.svg`): «Foto»
/// con la camara del equipo en la reunion presencial (27-oct-2026). El
/// `<circle>` del centro va como dos arcos.
pub const PHOTO_CAMERA: Icono = Icono {
    vista: VISTA,
    trazos: &[
        relleno("M12 8.8a3.2 3.2 0 1 0 0 6.4a3.2 3.2 0 1 0 0-6.4z", false),
        relleno(
            "M9 2L7.17 4H4c-1.1 0-2 .9-2 2v12c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V6c0-1.1-.9-2-2-2h-3.17L15 2H9zm3 15c-2.76 0-5-2.24-5-5s2.24-5 5-5 5 2.24 5 5-2.24 5-5 5z",
            false,
        ),
    ],
};

/// `fullscreen` (`src/navigation/fullscreen/materialicons/24px.svg`): los
/// lectores, de pin a pantalla completa.
pub const FULLSCREEN: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M7 14H5v5h5v-2H7v-3zm-2-4h2V7h3V5H5v5zm12 7h-3v2h5v-5h-2v3zM14 5v2h3v3h2V5h-5z",
        false,
    )],
};

/// `fullscreen_exit` (`src/navigation/fullscreen_exit/materialicons/24px.svg`).
pub const FULLSCREEN_EXIT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M5 16h3v3h2v-5H5v2zm3-8H5v2h5V5H8v3zm6 11h2v-3h3v-2h-5v5zm2-11V5h-2v5h5V8h-3z",
        false,
    )],
};

/// `screen_share` (`src/hardware/screen_share/materialicons/24px.svg`):
/// «Pantalla» de la barra de grabar (29-oct-2026), que enciende o apaga el
/// video de la pantalla mientras el audio sigue. El mismo dibujo que
/// `ic_reunion_pantalla` del movil.
pub const SCREEN_SHARE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M20 18c1.1 0 1.99-.9 1.99-2L22 6c0-1.11-.9-2-2-2H4c-1.11 0-2 .89-2 2v10c0 1.1.89 2 2 2H0v2h24v-2h-4zM4 16V6h16v10.01L4 16zM13 13.52v-2.19c-2.78 0-4.61.85-6 2.72.56-2.67 2.11-5.33 6-5.87V6l4 3.73-4 3.79z",
        false,
    )],
};

/// `sort` (`src/content/sort/materialicons/24px.svg`): ordenar las filas de una base.
pub const SORT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3 18h6v-2H3v2zM3 6v2h18V6H3zm0 7h12v-2H3v2z",
        false,
    )],
};

/// `filter_list` (`src/content/filter_list/materialicons/24px.svg`): filtrar las filas de una base.
pub const FILTER_LIST: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M10 18h4v-2h-4v2zM3 6v2h18V6H3zm3 7h12v-2H6v2z",
        false,
    )],
};

/// `tune` (`src/image/tune/materialicons/24px.svg`): como se ve una vista.
pub const TUNE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3 17v2h6v-2H3zM3 5v2h10V5H3zm10 16v-2h8v-2h-8v-2h-2v6h2zM7 9v2H3v2h4v2h2V9H7zm14 4v-2H11v2h10zm-6-4h2V7h4V5h-4V3h-2v6z",
        false,
    )],
};

/// `drag_indicator` (`src/action/drag_indicator/materialicons/24px.svg`): el
/// asa de la barra de un pin, de donde se arrastra la ventana.
pub const DRAG_INDICATOR: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M11 18c0 1.1-.9 2-2 2s-2-.9-2-2 .9-2 2-2 2 .9 2 2zm-2-8c-1.1 0-2 .9-2 2s.9 2 2 2 2-.9 2-2-.9-2-2-2zm0-6c-1.1 0-2 .9-2 2s.9 2 2 2 2-.9 2-2-.9-2-2-2zm6 4c1.1 0 2-.9 2-2s-.9-2-2-2-2 .9-2 2 .9 2 2 2zm0 2c-1.1 0-2 .9-2 2s.9 2 2 2 2-.9 2-2-.9-2-2-2zm0 6c-1.1 0-2 .9-2 2s.9 2 2 2 2-.9 2-2-.9-2-2-2z",
        false,
    )],
};

/// `straighten` (`src/image/straighten/materialicons/24px.svg`): la regla
/// de acotar en el visor de planos.
pub const STRAIGHTEN: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M21 6H3c-1.1 0-2 .9-2 2v8c0 1.1.9 2 2 2h18c1.1 0 2-.9 2-2V8c0-1.1-.9-2-2-2zm0 10H3V8h2v4h2V8h2v4h2V8h2v4h2V8h2v4h2V8h2v8z",
        false,
    )],
};

/// `layers` (`src/maps/layers/materialicons/24px.svg`): los niveles y las
/// categorias del visor de modelos 3D.
pub const LAYERS: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M11.99 18.54l-7.37-5.73L3 14.07l9 7 9-7-1.63-1.27-7.38 5.74zM12 16l7.36-5.73L21 9l-9-7-9 7 1.63 1.27L12 16z",
        false,
    )],
};

/// `content_cut` (`src/content/content_cut/materialicons/24px.svg`): la
/// caja de seccion del visor de modelos 3D (los `<circle>` del original son
/// `fill="none"`, no pintan).
pub const CONTENT_CUT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M9.64 7.64c.23-.5.36-1.05.36-1.64 0-2.21-1.79-4-4-4S2 3.79 2 6s1.79 4 4 4c.59 0 1.14-.13 1.64-.36L10 12l-2.36 2.36C7.14 14.13 6.59 14 6 14c-2.21 0-4 1.79-4 4s1.79 4 4 4 4-1.79 4-4c0-.59-.13-1.14-.36-1.64L12 14l7 7h3v-1L9.64 7.64zM6 8c-1.1 0-2-.89-2-2s.9-2 2-2 2 .89 2 2-.9 2-2 2zm0 12c-1.1 0-2-.89-2-2s.9-2 2-2 2 .89 2 2-.9 2-2 2zm6-7.5c-.28 0-.5-.22-.5-.5s.22-.5.5-.5.5.22.5.5-.22.5-.5.5zM19 3l-6 6 2 2 7-7V3z",
        false,
    )],
};

/// `font_download` (`src/content/font_download/materialicons/24px.svg`): el
/// boton de las letras (fuentes) del visor de planos.
pub const FONT_DOWNLOAD: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M9.93 13.5h4.14L12 7.98zM20 2H4c-1.1 0-2 .9-2 2v16c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2zm-4.05 16.5l-1.14-3H9.17l-1.12 3H5.96l5.11-13h1.86l5.11 13h-2.09z",
        false,
    )],
};

/// `music_note` (`src/image/music_note/materialicons/24px.svg`): la
/// portada de una cancion que no la trae y la entrada «Musica» de la hoja
/// del «+» (27-oct-2026).
pub const MUSIC_NOTE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 3v10.55c-.59-.34-1.27-.55-2-.55-2.21 0-4 1.79-4 4s1.79 4 4 4 4-1.79 4-4V7h4V3h-6z",
        false,
    )],
};

/// `timer` (`src/image/timer/materialicons/24px.svg`): «Sincronizar la
/// letra» del karaoke, como el reloj del movil.
pub const TIMER: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M15 1H9v2h6V1zm-4 13h2V8h-2v6zm8.03-6.61l1.42-1.42c-.43-.51-.9-.99-1.41-1.41l-1.42 1.42C16.07 4.74 14.12 4 12 4c-4.97 0-9 4.03-9 9s4.02 9 9 9 9-4.03 9-9c0-2.12-.74-4.07-1.97-5.61zM12 20c-3.87 0-7-3.13-7-7s3.13-7 7-7 7 3.13 7 7-3.13 7-7 7z",
        false,
    )],
};

/// `speed` (`src/av/speed/materialicons/24px.svg`): «Lectura veloz», en el
/// menu del mensaje y en su chapa de la burbuja (`Icons.Filled.Speed` del
/// movil, 27-oct-2026).
pub const SPEED: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M20.38 8.57l-1.23 1.85a8 8 0 01-.22 7.58H5.07A8 8 0 0115.58 6.85l1.85-1.23A10 10 0 003.35 19a2 2 0 001.72 1h13.85a2 2 0 001.74-1 10 10 0 00-.27-10.44zm-9.79 6.84a2 2 0 002.83 0l5.66-8.49-8.49 5.66a2 2 0 000 2.83z",
        false,
    )],
};

/// `document_scanner` (`src/action/document_scanner/materialicons/24px.svg`):
/// la chapa «Escaneado» de la burbuja (`Icons.Filled.DocumentScanner` del
/// movil). Par-impar: las rayas del papel son huecos.
pub const DOCUMENT_SCANNER: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M7 3H4v3H2V1h5v2zm15 3V1h-5v2h3v3h2zM7 21H4v-3H2v5h5v-2zm13-3v3h-3v2h5v-5h-2zM19 18c0 1.1-.9 2-2 2H7c-1.1 0-2-.9-2-2V6c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2v12zM15 8H9v2h6V8zm0 3H9v2h6v-2zm0 3H9v2h6v-2z",
        true,
    )],
};

// --- La nube de los chats compartidos (1-nov-2026): la chapa del chat y
// «En línea / Sin conexión» de los visores.

/// `cloud` (`src/file/cloud/materialicons/24px.svg`; el `d` tal cual
/// del `filled/cloud.svg` de `@material-design-icons/svg` 0.14.15).
pub const CLOUD: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19.35 10.04A7.49 7.49 0 0 0 12 4C9.11 4 6.6 5.64 5.35 8.04A5.994 5.994 0 0 0 0 14c0 3.31 2.69 6 6 6h13c2.76 0 5-2.24 5-5 0-2.64-2.05-4.78-4.65-4.96z",
        false,
    )],
};

/// `cloud_done` (`src/file/cloud_done/materialicons/24px.svg`; el `d` tal cual
/// del `filled/cloud_done.svg` de `@material-design-icons/svg` 0.14.15).
pub const CLOUD_DONE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19.35 10.04A7.49 7.49 0 0 0 12 4C9.11 4 6.6 5.64 5.35 8.04A5.994 5.994 0 0 0 0 14c0 3.31 2.69 6 6 6h13c2.76 0 5-2.24 5-5 0-2.64-2.05-4.78-4.65-4.96zM10 17l-3.5-3.5 1.41-1.41L10 14.17 15.18 9l1.41 1.41L10 17z",
        true,
    )],
};

/// `cloud_off` (`src/file/cloud_off/materialicons/24px.svg`; el `d` tal cual
/// del `filled/cloud_off.svg` de `@material-design-icons/svg` 0.14.15).
pub const CLOUD_OFF: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19.35 10.04A7.49 7.49 0 0 0 12 4c-1.48 0-2.85.43-4.01 1.17l1.46 1.46a5.497 5.497 0 0 1 8.05 4.87v.5H19c1.66 0 3 1.34 3 3 0 1.13-.64 2.11-1.56 2.62l1.45 1.45C23.16 18.16 24 16.68 24 15c0-2.64-2.05-4.78-4.65-4.96zM3 5.27l2.75 2.74C2.56 8.15 0 10.77 0 14c0 3.31 2.69 6 6 6h11.73l2 2L21 20.73 4.27 4 3 5.27zM7.73 10l8 8H6c-2.21 0-4-1.79-4-4s1.79-4 4-4h1.73z",
        false,
    )],
};

/// `cloud_upload` (`src/file/cloud_upload/materialicons/24px.svg`; el `d` tal cual
/// del `filled/cloud_upload.svg` de `@material-design-icons/svg` 0.14.15).
pub const CLOUD_UPLOAD: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19.35 10.04A7.49 7.49 0 0 0 12 4C9.11 4 6.6 5.64 5.35 8.04A5.994 5.994 0 0 0 0 14c0 3.31 2.69 6 6 6h13c2.76 0 5-2.24 5-5 0-2.64-2.05-4.78-4.65-4.96zM14 13v4h-4v-4H7l5-5 5 5h-3z",
        true,
    )],
};

/// `notifications_active` (`src/social/notifications_active/materialicons/24px.svg`;
/// el `d` tal cual del `filled/notifications_active.svg` de
/// `@material-design-icons/svg` 0.14.15): la campana de Programadas en la
/// cabecera de Tareas, la de Android (`Icons.Filled.NotificationsActive`).
pub const NOTIFICATIONS_ACTIVE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M7.58 4.08 6.15 2.65C3.75 4.48 2.17 7.3 2.03 10.5h2a8.445 8.445 0 0 1 3.55-6.42zm12.39 6.42h2c-.15-3.2-1.73-6.02-4.12-7.85l-1.42 1.43a8.495 8.495 0 0 1 3.54 6.42zM18 11c0-3.07-1.64-5.64-4.5-6.32V4c0-.83-.67-1.5-1.5-1.5s-1.5.67-1.5 1.5v.68C7.63 5.36 6 7.92 6 11v5l-2 2v1h16v-1l-2-2v-5zm-6 11c.14 0 .27-.01.4-.04.65-.14 1.18-.58 1.44-1.18.1-.24.15-.5.15-.78h-4c.01 1.1.9 2 2.01 2z",
        false,
    )],
};

/// «Mañana temprano» del arco de la hora: `wb_twilight` de Material Symbols
/// (Apache-2.0), el del movil (`ms_wb_twilight_fill.xml`) pasado de su caja
/// de 960 a la de 24.
pub const WB_TWILIGHT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19.8 7.25 q0.225 0.225 0.225 0.525 t-0.225 0.525 l-1.075 1.075 q-0.227 0.225 -0.538 0.225 -0.312 0 -0.533 -0.226 -0.228 -0.227 -0.216 -0.537 Q17.45 8.525 17.675 8.3 l1.075 -1.05 q0.225 -0.2 0.525 -0.212 t0.525 0.212 ZM2.75 19.75 q-0.319 0 -0.534 -0.217 -0.216 -0.217 -0.216 -0.537 0 -0.321 0.216 -0.533 Q2.431 18.25 2.75 18.25 h18.5 q0.319 0 0.534 0.217 0.215 0.217 0.215 0.537 0 0.321 -0.215 0.533 -0.216 0.212 -0.534 0.212 H2.75 Zm9.787 -15.534 q0.212 0.216 0.212 0.534 v1.5 q0 0.319 -0.217 0.534 -0.217 0.216 -0.537 0.216 -0.321 0 -0.533 -0.216 -0.212 -0.215 -0.212 -0.534 v-1.5 q0 -0.319 0.217 -0.534 0.217 -0.215 0.537 -0.215 0.321 0 0.533 0.215 ZM4.225 7.2 q0.225 -0.225 0.525 -0.225 t0.525 0.225 l1.1 1.1 q0.225 0.227 0.225 0.538 0 0.312 -0.225 0.546 -0.225 0.215 -0.537 0.203 T5.3 9.35 l-1.075 -1.1 q-0.2 -0.225 -0.212 -0.525 t0.212 -0.525 Zm0.775 8.8 q0 -2.925 2.038 -4.963 T12 9 q2.925 0 4.963 2.038 T19 16 H5 Z",
        false,
    )],
};

/// `search_off` (`src/action/search_off/materialicons/24px.svg`; los dos `d`
/// tal cual del `filled/search_off.svg` de `@material-design-icons/svg`
/// 0.14.15): la lupa de Tareas con la busqueda abierta, como en Android
/// (`Icons.Filled.SearchOff`).
pub const SEARCH_OFF: Icono = Icono {
    vista: VISTA,
    trazos: &[
        relleno(
            "M15.5 14h-.79l-.28-.27A6.471 6.471 0 0 0 16 9.5 6.5 6.5 0 0 0 9.5 3C6.08 3 3.28 5.64 3.03 9h2.02C5.3 6.75 7.18 5 9.5 5 11.99 5 14 7.01 14 9.5S11.99 14 9.5 14c-.17 0-.33-.03-.5-.05v2.02c.17.02.33.03.5.03 1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5z",
            false,
        ),
        relleno(
            "M6.47 10.82 4 13.29l-2.47-2.47-.71.71L3.29 14 .82 16.47l.71.71L4 14.71l2.47 2.47.71-.71L4.71 14l2.47-2.47z",
            false,
        ),
    ],
};

/// `open_in_full` (Material Symbols, el mismo dibujo que el movil, a 24): el boton de pantalla completa del visor: «dejar solo el documento».
pub const OPEN_IN_FULL: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3.75 21q-0.319 0 -0.534 -0.216Q3 20.569 3 20.25v-6q0 -0.319 0.217 -0.534 0.217 -0.215 0.537 -0.215 0.321 0 0.533 0.215 0.212 0.216 0.212 0.534v4.2l13.95 -13.95H14.25q-0.319 0 -0.534 -0.217 -0.216 -0.217 -0.216 -0.537 0 -0.321 0.216 -0.533 0.215 -0.212 0.534 -0.212h6q0.319 0 0.534 0.215Q21 3.431 21 3.75v6q0 0.319 -0.217 0.534 -0.217 0.216 -0.537 0.216 -0.321 0 -0.533 -0.216 -0.212 -0.215 -0.212 -0.534v-4.2L5.55 19.5h4.2q0.319 0 0.534 0.217 0.215 0.217 0.215 0.537 0 0.321 -0.215 0.533 -0.216 0.212 -0.534 0.212H3.75Z",
        false,
    )],
};

/// `close_fullscreen` (Material Symbols, el mismo dibujo que el movil, a 24): el mismo boton con el documento solo: «mostrar los botones».
pub const CLOSE_FULLSCREEN: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M10.5 14.55 3.575 21.475q-0.225 0.225 -0.525 0.225t-0.525 -0.225q-0.225 -0.225 -0.225 -0.525t0.225 -0.525l6.925 -6.925H4.75q-0.325 0 -0.537 -0.212T4 12.75q0 -0.325 0.212 -0.537T4.75 12h6.5q0.325 0 0.537 0.212T12 12.75v6.5q0 0.325 -0.212 0.537T11.25 20q-0.325 0 -0.537 -0.212T10.5 19.25v-4.7Zm4.05 -4.05h4.7q0.325 0 0.537 0.212T20 11.25q0 0.325 -0.212 0.537T19.25 12H12.75q-0.325 0 -0.537 -0.212T12 11.25v-6.5q0 -0.325 0.212 -0.537T12.75 4q0.325 0 0.537 0.212T13.5 4.75v4.7l6.925 -6.925q0.225 -0.225 0.525 -0.225t0.525 0.225q0.225 0.225 0.225 0.525t-0.225 0.525L14.55 10.5Z",
        false,
    )],
};

/// `qr_code_2` (Material Symbols, el mismo dibujo que el movil, a 24): «Código QR» de la hoja de compartir.
pub const QR_CODE_2: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M13 21v-2h2v2h-2Zm-2 -2v-5h2v5h-2Zm8 -3v-4h2v4h-2Zm-2 -4v-2h2v2h-2Zm-12 2v-2h2v2h-2Zm-2 -2v-2h2v2h-2Zm9 -7v-2h2v2h-2ZM4.25 7.75h3.5v-3.5H4.25v3.5Zm-1.25 0.5v-4.5q0 -0.319 0.216 -0.534Q3.431 3 3.75 3h4.5q0.319 0 0.534 0.215Q9 3.431 9 3.75v4.5q0 0.319 -0.215 0.534Q8.569 9 8.25 9H3.75q-0.319 0 -0.534 -0.216Q3 8.569 3 8.25Zm1.25 11.5h3.5v-3.5H4.25v3.5Zm-1.25 0.5v-4.5q0 -0.319 0.216 -0.534Q3.431 15 3.75 15h4.5q0.319 0 0.534 0.215Q9 15.431 9 15.75v4.5q0 0.319 -0.215 0.534Q8.569 21 8.25 21H3.75q-0.319 0 -0.534 -0.216Q3 20.569 3 20.25Zm13.25 -12.5h3.5v-3.5H16.25v3.5Zm-1.25 0.5v-4.5q0 -0.319 0.216 -0.534Q15.431 3 15.75 3h4.5q0.319 0 0.534 0.215Q21 3.431 21 3.75v4.5q0 0.319 -0.215 0.534Q20.569 9 20.25 9H15.75q-0.319 0 -0.534 -0.216Q15 8.569 15 8.25Zm2 12.75v-3h-2v-2h4v3h2v2H17ZM13 14v-2h4v2H13Zm-4 0v-2h-2v-2h6v2h-2v2h-2Zm1 -5v-4h2v2h2v2H10Zm-4.75 -2.25v-1.5h1.5v1.5h-1.5Zm0 12v-1.5h1.5v1.5h-1.5Zm12 -12v-1.5h1.5v1.5h-1.5Z",
        false,
    )],
};

/// `print` (Material Symbols, el mismo dibujo que el movil, a 24): «Imprimir» de la hoja de compartir.
pub const PRINT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M7.55 21q-0.619 0 -1.059 -0.441Q6.05 20.119 6.05 19.5v-2.9H3.5q-0.619 0 -1.059 -0.441Q2 15.719 2 15.1v-4.65q0 -1.126 0.762 -1.888Q3.525 7.8 4.65 7.8h14.7q1.126 0 1.888 0.762Q22 9.324 22 10.45v4.65q0 0.619 -0.441 1.059Q21.119 16.6 20.5 16.6H17.95v2.9q0 0.619 -0.441 1.059Q17.069 21 16.45 21H7.55ZM3.5 15.1h2.55v-0.4q0 -0.619 0.441 -1.06Q6.931 13.2 7.55 13.2h8.9q0.619 0 1.06 0.441Q17.95 14.081 17.95 14.7v0.4h2.55v-4.655Q20.5 9.95 20.169 9.625q-0.331 -0.325 -0.82 -0.325H4.65q-0.489 0 -0.819 0.331Q3.5 9.961 3.5 10.45v4.65Zm12.95 -7.3v-3.3H7.55v3.3h-1.5v-3.3q0 -0.619 0.441 -1.06Q6.931 3 7.55 3h8.9q0.619 0 1.06 0.441Q17.95 3.881 17.95 4.5v3.3h-1.5Zm2.025 3.875q0.3 0 0.525 -0.225t0.225 -0.525q0 -0.3 -0.225 -0.525t-0.525 -0.225q-0.3 0 -0.525 0.225t-0.225 0.525q0 0.3 0.225 0.525t0.525 0.225Zm-2.025 7.825v-4.8H7.55v4.8h8.9ZM3.5 9.3h17 -17Z",
        false,
    )],
};

/// `print_disabled` (Material Symbols, el mismo dibujo que el movil, a 24): una hoja que no se imprime.
pub const PRINT_DISABLED: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M19.8 21.925 16.45 18.6h1.5v0.9q0 0.619 -0.441 1.059Q17.069 21 16.45 21H7.55q-0.619 0 -1.059 -0.441Q6.05 20.119 6.05 19.5v-2.9H3.5q-0.619 0 -1.059 -0.441Q2 15.719 2 15.1v-4.65q0 -1.126 0.762 -1.888Q3.525 7.8 4.65 7.8h1L2.05 4.2q-0.225 -0.227 -0.225 -0.538Q1.825 3.35 2.051 3.125q0.227 -0.225 0.537 -0.225 0.311 0 0.536 0.225l17.75 17.75q0.225 0.225 0.225 0.525t-0.226 0.525q-0.227 0.225 -0.537 0.225Q20.025 22.15 19.8 21.925Zm-12.25 -2.425h8.9v-0.9L12.55 14.7H7.55v4.8Zm14.45 -4.4q0 0.619 -0.441 1.059Q21.119 16.6 20.5 16.6h-1.45q-0.319 0 -0.534 -0.217 -0.216 -0.217 -0.216 -0.537 0 -0.321 0.216 -0.533 0.215 -0.212 0.534 -0.212h1.45v-4.655Q20.5 9.95 20.169 9.625q-0.331 -0.325 -0.82 -0.325H11.75q-0.375 0 -0.562 -0.233t-0.188 -0.512q0 -0.279 0.188 -0.517T11.75 7.8h7.6q1.126 0 1.888 0.762Q22 9.324 22 10.45v4.65ZM3.5 10.45v4.65h2.55v-0.4q0 -0.619 0.441 -1.06Q6.931 13.2 7.55 13.2h3.5L7.15 9.3H4.645Q4.15 9.3 3.825 9.631q-0.325 0.331 -0.325 0.82Zm12.95 -2.65v-3.3H6.95q-0.375 0 -0.562 -0.233t-0.188 -0.512q0 -0.279 0.188 -0.517T6.95 3h9.5q0.619 0 1.06 0.441Q17.95 3.881 17.95 4.5v3.3h-1.5Zm2.025 3.875q0.3 0 0.525 -0.225t0.225 -0.525q0 -0.3 -0.225 -0.525t-0.525 -0.225q-0.3 0 -0.525 0.225t-0.225 0.525q0 0.3 0.225 0.525t0.525 0.225Zm0.875 -2.375h1.15 -8.75 7.6Zm-15.85 0h3.65 -3.65Z",
        false,
    )],
};

/// `filter_none` (Material Symbols, el mismo dibujo que el movil, a 24): los documentos abiertos.
pub const FILTER_NONE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M6.5 19q-0.6 0 -1.05 -0.45t-0.45 -1.05v-14q0 -0.6 0.45 -1.05t1.05 -0.45h14q0.6 0 1.05 0.45t0.45 1.05v14q0 0.6 -0.45 1.05t-1.05 0.45H6.5Zm0 -1.5h14v-14H6.5v14ZM3.5 22q-0.6 0 -1.05 -0.45t-0.45 -1.05v-14.75q0 -0.319 0.217 -0.534 0.217 -0.215 0.537 -0.215 0.321 0 0.533 0.215 0.212 0.216 0.212 0.534v14.75h14.75q0.319 0 0.534 0.217 0.215 0.217 0.215 0.537 0 0.321 -0.215 0.533Q18.569 22 18.25 22H3.5Zm3 -18.5v14 -14Z",
        false,
    )],
};

/// `stylus` (Material Symbols, el mismo dibujo que el movil, a 24): el lapiz de anotar del riel de los visores.
pub const STYLUS: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M4.175 21q-0.525 0.125 -0.912 -0.263T3 19.825l1 -4.775 4.95 4.95 -4.775 1Zm4.775 -1L4 15.05l11.825 -11.825q0.425 -0.425 1.05 -0.425t1.05 0.425l2.85 2.85q0.425 0.425 0.425 1.05t-0.425 1.05L8.95 20Zm7.925 -15.7L5.825 15.35l2.825 2.825 11.05 -11.05 -2.825 -2.825Z",
        false,
    )],
};

/// `select` (Material Symbols, el mismo dibujo que el movil, a 24): los marcos, en el riel de los visores.
pub const SELECT: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3.212 4.283q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm4.125 0q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm4.125 0q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm4.125 0q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm4.125 0q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm-16.5 4.125q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm16.5 0q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm-16.5 4.125q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm16.5 0q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm-16.5 4.125q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm16.5 0q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm-16.5 4.125q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm4.125 0q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm4.125 0q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm4.125 0q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Zm4.125 0q-0.212 -0.217 -0.212 -0.537 0 -0.321 0.217 -0.533 0.217 -0.212 0.537 -0.212 0.321 0 0.533 0.217 0.212 0.217 0.212 0.537 0 0.321 -0.217 0.533 -0.217 0.212 -0.537 0.212 -0.321 0 -0.533 -0.217Z",
        false,
    )],
};

/// `more_horiz` (Material Symbols, el mismo dibujo que el movil, a 24): los tres puntos en fila: el «⋯» de la pantalla principal y del karaoke.
pub const MORE_HORIZ: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M5.197 13.2Q4.7 13.2 4.35 12.847t-0.35 -0.85Q4 11.5 4.353 11.15t0.85 -0.35Q5.7 10.8 6.05 11.153t0.35 0.85Q6.4 12.5 6.046 12.85t-0.85 0.35Zm6.8 0Q11.5 13.2 11.15 12.847t-0.35 -0.85Q10.8 11.5 11.153 11.15t0.85 -0.35Q12.5 10.8 12.85 11.153t0.35 0.85Q13.2 12.5 12.847 12.85t-0.85 0.35Zm6.8 0Q18.3 13.2 17.95 12.847t-0.35 -0.85Q17.6 11.5 17.953 11.15t0.85 -0.35Q19.3 10.8 19.65 11.153t0.35 0.85Q20 12.5 19.646 12.85t-0.85 0.35Z",
        false,
    )],
};

/// `mic` (Material Symbols, el mismo dibujo que el movil, a 24): «Grabar» en la barra inferior, de linea.
pub const MIC_LINEA: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M10.2 12.652q-0.725 -0.773 -0.725 -1.877v-6.275q0 -1.042 0.736 -1.771Q10.947 2 11.998 2t1.789 0.729Q14.525 3.458 14.525 4.5v6.275q0 1.104 -0.725 1.877Q13.075 13.425 12 13.425t-1.8 -0.773ZM12 7.725Zm-0.75 12.525v-2.65q-2.4 -0.275 -4.162 -1.938T5.05 11.55q-0.05 -0.321 0.165 -0.548 0.215 -0.227 0.537 -0.227 0.323 0 0.535 0.225t0.263 0.55q0.3 2.025 1.868 3.312Q9.986 16.15 11.991 16.15q2.034 0 3.596 -1.288T17.45 11.55q0.05 -0.325 0.267 -0.55 0.217 -0.225 0.537 -0.225 0.321 0 0.533 0.227 0.212 0.227 0.163 0.548 -0.275 2.425 -2.025 4.1t-4.175 1.95v2.65q0 0.319 -0.217 0.534 -0.217 0.216 -0.537 0.216 -0.321 0 -0.533 -0.216 -0.212 -0.215 -0.212 -0.534Zm1.488 -8.662Q13.025 11.25 13.025 10.775v-6.275q0 -0.425 -0.295 -0.713T12 3.5q-0.436 0 -0.73 0.287T10.975 4.5v6.275q0 0.475 0.287 0.812T12 11.925q0.45 0 0.738 -0.338Z",
        false,
    )],
};

/// `settings` (Material Symbols, el mismo dibujo que el movil, a 24): «Ajustes» en la barra inferior, de linea.
pub const SETTINGS_LINEA: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M10.525 22q-0.35 0 -0.625 -0.225t-0.325 -0.575l-0.375 -2.35q-0.475 -0.175 -1 -0.475t-0.925 -0.625l-2.15 1q-0.35 0.15 -0.7 0.037T3.875 18.35L2.425 15.75q-0.2 -0.325 -0.113 -0.675t0.388 -0.575l2 -1.475q-0.05 -0.225 -0.062 -0.512T4.625 12q0 -0.225 0.013 -0.512T4.7 10.975l-2 -1.475q-0.3 -0.225 -0.388 -0.575t0.113 -0.675l1.45 -2.6q0.2 -0.325 0.55 -0.438t0.7 0.037l2.15 1q0.4 -0.325 0.925 -0.625t1 -0.45l0.375 -2.375q0.05 -0.35 0.325 -0.575t0.625 -0.225h2.95q0.35 0 0.625 0.225t0.325 0.575l0.375 2.35q0.475 0.175 1.012 0.463T16.725 6.25l2.15 -1q0.35 -0.15 0.688 -0.037T20.1 5.65l1.475 2.6q0.2 0.325 0.113 0.688T21.3 9.5l-2 1.425q0.05 0.25 0.062 0.537t0.013 0.537q0 0.25 -0.013 0.525t-0.062 0.525l2 1.45q0.3 0.2 0.388 0.562T21.575 15.75l-1.45 2.6q-0.2 0.325 -0.55 0.438t-0.7 -0.037l-2.15 -1q-0.4 0.325 -0.912 0.637T14.8 18.85l-0.375 2.35q-0.05 0.35 -0.325 0.575t-0.625 0.225H10.525Zm0.375 -1.5h2.2l0.35 -2.8q0.825 -0.2 1.562 -0.625t1.337 -1.025l2.65 1.15 1 -1.8 -2.35 -1.725q0.1 -0.425 0.163 -0.838T17.875 12q0 -0.425 -0.05 -0.838t-0.175 -0.838l2.35 -1.725 -1 -1.8 -2.65 1.15q-0.575 -0.65 -1.3 -1.087T13.45 6.3l-0.35 -2.8h-2.2l-0.35 2.8q-0.85 0.175 -1.587 0.6T7.65 7.95l-2.65 -1.15 -1 1.8 2.35 1.725q-0.1 0.425 -0.163 0.838T6.125 12q0 0.425 0.062 0.838T6.35 13.675l-2.35 1.725 1 1.8 2.65 -1.15q0.6 0.6 1.337 1.025t1.562 0.625l0.35 2.8Zm1.1 -5.25q1.35 0 2.3 -0.95t0.95 -2.3q0 -1.35 -0.95 -2.3t-2.3 -0.95q-1.35 0 -2.3 0.95t-0.95 2.3q0 1.35 0.95 2.3t2.3 0.95Zm0 -3.25Z",
        false,
    )],
};

/// `sync` (Material Symbols, el mismo dibujo que el movil, a 24): «Sincronizar» en la barra inferior, de linea.
pub const SYNC_LINEA: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M5.5 12.075q0 1.575 0.588 2.737T7.675 16.825l0.75 0.525v-2.35q0 -0.325 0.212 -0.537T9.175 14.25q0.325 0 0.537 0.212T9.925 15v4.25q0 0.325 -0.212 0.537T9.175 20H4.925q-0.325 0 -0.537 -0.212T4.175 19.25q0 -0.325 0.212 -0.537T4.925 18.5h2.5l-0.375 -0.3q-1.6 -1.275 -2.325 -2.775t-0.725 -3.35q0 -2.35 1.238 -4.287T8.55 4.85q0.275 -0.125 0.525 0t0.35 0.4q0.125 0.275 0 0.562T9.025 6.25q-1.6 0.85 -2.562 2.413T5.5 12.075Zm13 -0.15q0 -1.2 -0.588 -2.438T16.375 7.3l-0.725 -0.65v2.35q0 0.325 -0.212 0.537T14.9 9.75q-0.325 0 -0.537 -0.212T14.15 9v-4.25q0 -0.325 0.212 -0.537T14.9 4h4.25q0.325 0 0.537 0.212T19.9 4.75q0 0.325 -0.212 0.537T19.15 5.5H16.625l0.375 0.35q1.5 1.4 2.25 3t0.75 3.075q0 2.325 -1.2 4.237T15.575 19.125q-0.275 0.15 -0.562 0.037T14.6 18.75q-0.125 -0.275 0 -0.562t0.4 -0.438q1.625 -0.825 2.562 -2.4T18.5 11.925Z",
        false,
    )],
};

/// `draw` (Material Symbols, el mismo dibujo que el movil, a 24): «Lienzo» en la barra inferior, de linea.
pub const DRAW_LINEA: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M4.75 21q-0.325 0 -0.537 -0.212T4 20.25v-1.825q0 -0.3 0.125 -0.588t0.325 -0.487l13.825 -13.825q0.275 -0.275 0.562 -0.4t0.613 -0.125q0.3 0 0.588 0.125t0.562 0.4l0.875 0.875q0.275 0.25 0.4 0.537t0.125 0.613q0 0.3 -0.125 0.6t-0.4 0.575L7.65 20.55q-0.2 0.2 -0.487 0.325t-0.588 0.125h-1.825Zm0.75 -1.5h1.1l11.15 -11.15 -0.55 -0.55 -0.55 -0.55 -11.15 11.15v1.1Zm15.025 -13.925 -1.1 -1.1 1.1 1.1Zm-3.325 2.225 -0.55 -0.55 1.1 1.1 -0.55 -0.55ZM14 21q1.95 0 3.475 -0.912T19 17.5q0 -0.9 -0.6 -1.65t-1.85 -1.3q-0.275 -0.125 -0.588 -0.1T15.475 14.75q-0.175 0.275 -0.113 0.6t0.338 0.45q0.825 0.375 1.312 0.812T17.5 17.5q0 0.8 -1.012 1.4T14 19.5q-0.3 0 -0.525 0.212t-0.225 0.537q0 0.3 0.225 0.525t0.525 0.225ZM9.25 6.025q0 0.5 -0.475 0.875t-2.125 0.975q-2.35 0.85 -3 1.55t-0.65 1.575q0 0.95 0.675 1.525t1.5 0.875q0.3 0.125 0.575 -0.013t0.375 -0.438q0.1 -0.3 -0.025 -0.562T5.675 12q-0.575 -0.225 -0.875 -0.475t-0.3 -0.525q0 -0.4 0.537 -0.762T7.25 9.25q2.075 -0.775 2.788 -1.488T10.75 6.025q0 -1.4 -1.025 -2.212T7 3q-1.05 0 -1.9 0.362T3.825 4.275q-0.2 0.225 -0.188 0.525t0.287 0.5q0.25 0.2 0.562 0.163T5 5.225q0.375 -0.375 0.85 -0.55t1.15 -0.175q1.15 0 1.7 0.45t0.55 1.075Z",
        false,
    )],
};

/// `image` (Material Symbols, el mismo dibujo que el movil, a 24): «Capturas» en la barra inferior, de linea.
pub const IMAGE_LINEA: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M4.5 21q-0.6 0 -1.05 -0.45t-0.45 -1.05v-15q0 -0.6 0.45 -1.05t1.05 -0.45h15q0.6 0 1.05 0.45t0.45 1.05v15q0 0.6 -0.45 1.05t-1.05 0.45H4.5Zm0 -1.5h15v-15H4.5v15Zm0 0v-15 15Zm2.15 -2.425h10.725q0.212 0 0.319 -0.2t-0.019 -0.4L14.75 12.575q-0.125 -0.15 -0.3 -0.15t-0.3 0.15L11.15 16.45l-2.025 -2.775q-0.125 -0.15 -0.3 -0.15t-0.3 0.15l-2.15 2.8q-0.15 0.2 -0.044 0.4t0.319 0.2Z",
        false,
    )],
};

/// `layers` (Material Symbols, el mismo dibujo que el movil, a 24): «Figuras» en la barra inferior, de linea.
pub const LAYERS_LINEA: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M3.775 14.35q-0.3 -0.223 -0.287 -0.587T3.802 13.175q0.208 -0.15 0.453 -0.15 0.245 0 0.445 0.15l7.3 5.675 7.3 -5.675q0.208 -0.15 0.454 -0.15t0.452 0.149q0.3 0.224 0.309 0.587Q20.525 14.125 20.225 14.35L12.925 20.025q-0.412 0.325 -0.919 0.325T11.075 20.025L3.775 14.35Zm7.3 1.875L4.525 11.125q-0.575 -0.447 -0.575 -1.173T4.525 8.775l6.55 -5.1q0.412 -0.325 0.919 -0.325T12.925 3.675l6.55 5.1q0.575 0.447 0.575 1.173T19.475 11.125L12.925 16.225q-0.412 0.325 -0.919 0.325T11.075 16.225Zm0.925 -1.175 6.55 -5.1 -6.55 -5.1 -6.55 5.1 6.55 5.1Zm0 -5.1Z",
        false,
    )],
};

/// `schedule` (Material Symbols, el mismo dibujo que el movil, a 24): el reloj de la muestra del tema automatico.
pub const SCHEDULE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12.825 11.7v-4.275q0 -0.325 -0.212 -0.537T12.075 6.675q-0.325 0 -0.537 0.212T11.325 7.425v4.575q0 0.15 0.05 0.275t0.15 0.25l3.6 3.725q0.225 0.25 0.562 0.237T16.25 16.25q0.225 -0.225 0.225 -0.55t-0.225 -0.55L12.825 11.7ZM12 22q-2.05 0 -3.875 -0.787t-3.188 -2.15Q3.575 17.7 2.788 15.875T2 12q0 -2.05 0.787 -3.875t2.15 -3.188Q6.3 3.575 8.125 2.788T12 2q2.05 0 3.875 0.787t3.188 2.15Q20.425 6.3 21.212 8.125T22 12q0 2.05 -0.787 3.875t-2.15 3.188Q17.7 20.425 15.875 21.212T12 22Z",
        false,
    )],
};

/// `forum` de linea (`src/communication/forum/materialiconsoutlined/24px.svg`):
/// «Chats» en la barra inferior.
pub const FORUM_LINEA: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M15 4v7H5.17L4 12.17V4h11m1-2H3c-.55 0-1 .45-1 1v14l4-4h10c.55 0 1-.45 1-1V3c0-.55-.45-1-1-1zm5 4h-2v9H6v2c0 .55.45 1 1 1h11l4 4V7c0-.55-.45-1-1-1z",
        false,
    )],
};

/// `favorite` de Material: el corazon de guardar un color en los favoritos.
pub const FAVORITE: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z",
        false,
    )],
};

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::trayecto_svg::analizar;

    #[test]
    fn todos_los_trazados_de_material_se_leen_y_dibujan_algo() {
        // Un trazado que no se entiende no pinta nada, y el boton se quedaria
        // en blanco sin que ninguna otra cosa lo avisara.
        for icono in TODOS {
            assert!(!icono.trazos.is_empty());
            for t in icono.trazos {
                let tramos = analizar(t.d).unwrap_or_else(|e| panic!("{:?}: {e:?}", t.d));
                assert!(tramos.len() >= 2, "{}", t.d);
            }
        }
    }

    #[test]
    fn todos_caben_en_su_caja_de_veinticuatro() {
        // Caso negativo: un trazado copiado a otra escala (el de 48 px, por
        // ejemplo) se saldria de la caja y el icono saldria recortado.
        use crate::trayecto_svg::Tramo;
        for icono in TODOS {
            for t in icono.trazos {
                for tramo in analizar(t.d).unwrap() {
                    let puntos = match tramo {
                        Tramo::Mover(p) | Tramo::Linea(p) => vec![p],
                        Tramo::Cubica { c1, c2, fin } => vec![c1, c2, fin],
                        Tramo::Cerrar => vec![],
                    };
                    for (x, y) in puntos {
                        assert!(
                            (-0.5..=24.5).contains(&x) && (-0.5..=24.5).contains(&y),
                            "{} sale a ({x}, {y})",
                            t.d
                        );
                    }
                }
            }
        }
    }
}
