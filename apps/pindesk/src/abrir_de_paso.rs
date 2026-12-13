//! **Lo que llega de fuera: tocado o compartido** (Android 0.254,
//! `AbrirConPixPinActivity`, `ModoDePaso`, `AbrirDePaso`).
//!
//! - **Tocado** («Abrir con» PinDesk, doble clic, la linea de mandatos): lo
//!   que PinDesk ve se abre de paso en su visor, como siempre (con la
//!   pastilla de `barra_de_paso`). Lo que no ve, y un paquete de proyecto,
//!   que antes se importaba sin preguntar, salen en un aviso corto
//!   ([`aviso_sin_visor`]): «Abrir con otra aplicación», «Guardar en un
//!   chat…» y, para un paquete, «Importar como proyecto nuevo».
//! - **Compartido** (el panel Compartir de Windows): siempre la hoja de
//!   opciones ([`hoja_de_compartir`]), con «Abrir en PinDesk» la primera si
//!   PinDesk lo ve. Antes iba derecho a «Mensajes guardados».
//!
//! Lo que se decide (que opciones y en que orden) es puro, en
//! `pindesk_ui::modo_de_paso`; aqui los menus de Windows y lo que hace cada
//! opcion. Los menus salen junto al raton, como el del «Guardar» de paso:
//! es donde el usuario acaba de tocar el archivo.

use std::path::{Path, PathBuf};

use pindesk_shell::exportar::{EntradaMenu, menu_emergente};
use pindesk_store::{Catalogo, Ubicacion};
use pindesk_ui::modo_de_paso::{self as modo, AlCompartir, SinVisor};
use windows::Win32::Foundation::HWND;

/// La accion del pedido de lo compartido con PinDesk (la hoja de opciones),
/// que solo se manda a si misma la copia que lee la activacion.
pub const ACCION: &str = "compartido";

/// La accion del pedido de lo tocado de fuera («Abrir con», doble clic, la
/// linea de mandatos): la copia que arranca se lo manda a la que corre (o a
/// si misma). Va aparte de los ficheros que la app saca como pin, que
/// siguen como siempre.
pub const ACCION_TOCADO: &str = "tocado";

/// El pedido de lo tocado: `rutas`, con cuando nacio esta copia (para
/// medir lo que tarda en abrirse, `medir_apertura`).
pub fn pedido_tocado(rutas: &[PathBuf]) -> String {
    serde_json::json!({
        "pindesk": 1,
        "accion": ACCION_TOCADO,
        "rutas": rutas,
        "nacio_ms": pindesk_shell::entorno::nacimiento_del_proceso_ms(),
    })
    .to_string()
}

/// Cuando nacio la copia que mando el pedido de lo tocado, si lo dijo.
pub fn nacio_del_pedido_tocado(json: &str) -> Option<i64> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    v.get("nacio_ms")?.as_i64()
}

/// Las rutas, si `json` es el pedido [`ACCION_TOCADO`].
pub fn de_pedido_tocado(json: &str) -> Option<Vec<PathBuf>> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if v.get("accion").and_then(|a| a.as_str()) != Some(ACCION_TOCADO) {
        return None;
    }
    serde_json::from_value(v.get("rutas")?.clone()).ok()
}

/// El id del renglon de arriba de los menus (el nombre de lo que llega): no
/// hace nada.
const ID_CABECERA: u32 = 1;
/// Desde aqui, las opciones, por su posicion.
const PRIMERA: u32 = 10;

/// Si los chats se ven en esta edicion (la restringida los puede quitar).
fn con_chats() -> bool {
    pindesk_cuenta::ve(pindesk_cuenta::ids::CHATS)
}

/// Un menu con `cabecera` arriba y las `opciones`; la elegida.
fn elegir<T: Copy>(hwnd: HWND, cabecera: String, opciones: &[(T, String)]) -> Option<T> {
    let mut entradas = vec![
        EntradaMenu {
            id: ID_CABECERA,
            texto: cabecera,
        },
        EntradaMenu {
            id: 0,
            texto: String::new(),
        },
    ];
    for (i, (_, texto)) in opciones.iter().enumerate() {
        entradas.push(EntradaMenu {
            id: PRIMERA + i as u32,
            texto: texto.clone(),
        });
    }
    let raton = pindesk_shell::overlay::raton_en_pantalla();
    let id = menu_emergente(hwnd, raton.x, raton.y, &entradas)?;
    let i = id.checked_sub(PRIMERA)? as usize;
    opciones.get(i).map(|(o, _)| *o)
}

fn con_nombre(textos: &Catalogo, clave: &str, nombre: &str) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("nombre", nombre.to_string());
    textos.t_args(clave, &args)
}

// ---------------------------------------------------------------- tocado

/// **El aviso de un archivo tocado que PinDesk no ve** (o de un paquete de
/// proyecto). Hace lo elegido y devuelve `true` si se eligio importar el
/// paquete (eso lo hace quien llama, que tiene los pines).
pub fn aviso_sin_visor(
    hwnd: HWND,
    ruta: &Path,
    es_paquete: bool,
    ubicacion: &Ubicacion,
    textos: &Catalogo,
) -> bool {
    let nombre = pindesk_docs::nombre(ruta);
    let cabecera = if es_paquete {
        con_nombre(textos, "paso-paquete", &nombre)
    } else {
        con_nombre(textos, "paso-sin-visor", &nombre)
    };
    let opciones: Vec<(SinVisor, String)> = modo::opciones_sin_visor(es_paquete, con_chats())
        .into_iter()
        .map(|o| {
            let t = match o {
                SinVisor::AbrirConOtra => textos.t("paso-abrir-con-otra"),
                SinVisor::Guardar => textos.t("paso-guardar-en-el-chat"),
                SinVisor::ImportarProyecto => textos.t("paso-importar-proyecto"),
            };
            (o, t)
        })
        .collect();
    match elegir(hwnd, cabecera, &opciones) {
        Some(SinVisor::AbrirConOtra) => {
            crate::abrir_con::abrir_con_o_avisar(hwnd, ruta, textos);
            false
        }
        Some(SinVisor::Guardar) => {
            crate::guardar_de_paso::preguntar_y_guardar(
                hwnd,
                ubicacion.raiz(),
                ruta,
                crate::guardar_de_paso::Visor::Otro,
                &[],
                textos,
            );
            false
        }
        Some(SinVisor::ImportarProyecto) => true,
        None => false,
    }
}

// ---------------------------------------------------------------- compartido

/// Lo compartido con PinDesk, como llega en el pedido [`ACCION`].
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
pub struct Compartido {
    #[serde(default)]
    pub texto: String,
    #[serde(default)]
    pub imagenes: Vec<PathBuf>,
    #[serde(default)]
    pub archivos: Vec<PathBuf>,
}

impl Compartido {
    /// Todos los archivos, fotos primero.
    pub fn ficheros(&self) -> Vec<PathBuf> {
        self.imagenes
            .iter()
            .chain(&self.archivos)
            .cloned()
            .collect()
    }

    /// El pedido `chat` de siempre, a `proyecto` (`None`: «Mensajes
    /// guardados»).
    pub fn pedido_chat(&self, proyecto: Option<&str>) -> String {
        serde_json::json!({
            "pindesk": 1,
            "accion": "chat",
            "texto": self.texto,
            "proyecto": proyecto,
            "imagenes": self.imagenes,
            "archivos": self.archivos,
        })
        .to_string()
    }
}

/// El pedido de la hoja para lo `recibido` del panel Compartir.
pub fn pedido(recibido: &pindesk_shell::compartido::Recibido) -> String {
    serde_json::json!({
        "pindesk": 1,
        "accion": ACCION,
        "texto": recibido.texto,
        "imagenes": recibido.imagenes,
        "archivos": recibido.archivos,
    })
    .to_string()
}

/// Lo compartido, si `json` es el pedido [`ACCION`].
pub fn de_pedido(json: &str) -> Option<Compartido> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    if v.get("accion").and_then(|a| a.as_str()) != Some(ACCION) {
        return None;
    }
    serde_json::from_value(v).ok()
}

/// Lo que hay que hacer con lo compartido, ya elegido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hacer {
    /// Abrirlo de paso («Abrir en PinDesk»).
    Abrir(PathBuf),
    /// Importar el paquete (y sus hojas como pines, lo de siempre).
    Importar(PathBuf),
    /// El pedido `chat` que lo guarda.
    Chat(String),
    /// «Como tarea»: una tarea del Inbox con lo compartido de adjuntos
    /// ([`crate::tareas::como_tarea`]).
    Tarea,
}

/// **La hoja de lo compartido a PinDesk**: el menu de opciones; lo que se
/// hace solo (Wi-Fi, otra aplicacion) se hace aqui, y lo demas lo devuelve.
pub fn hoja_de_compartir(
    hwnd: HWND,
    c: &Compartido,
    idioma: pindesk_store::Idioma,
    ubicacion: &Ubicacion,
    textos: &Catalogo,
) -> Option<Hacer> {
    let ficheros = c.ficheros();
    let unico = match ficheros.as_slice() {
        [uno] => Some(uno.clone()),
        _ => None,
    };
    let es_paquete = unico.as_deref().is_some_and(es_paquete);
    let indice = pindesk_proyecto::almacen::Indice::leer(ubicacion.raiz());
    let sitios =
        crate::guardar_de_paso::destinos(&indice, crate::guardar_de_paso::CHATS_EN_EL_MENU);
    let datos = modo::Compartido {
        archivos: ficheros.len(),
        se_ve_el_unico: unico
            .as_deref()
            .is_some_and(crate::desde_flow::se_ve_en_pindesk),
        es_paquete,
        con_chats: con_chats(),
        hay_chats: sitios.len() > 1,
        con_sincro: pindesk_cuenta::ve(pindesk_cuenta::ids::SINCRONIZAR),
        // En el PC el pin de un archivo ya es «Abrir en PinDesk» (una foto,
        // un video): no hay otro que ofrecer.
        con_pines: false,
        con_tareas: pindesk_cuenta::ve(pindesk_cuenta::ids::TAREAS),
    };
    let opciones: Vec<(AlCompartir, String)> = modo::opciones_al_compartir(datos)
        .into_iter()
        .filter_map(|o| {
            let t = match o {
                AlCompartir::Abrir => textos.t("compartido-abrir"),
                AlCompartir::ProyectoNuevo => textos.t("paso-importar-proyecto"),
                AlCompartir::GuardarGeneral => textos.t("compartido-en-guardados"),
                AlCompartir::GuardarEnChat => textos.t("compartido-en-un-chat"),
                AlCompartir::Wifi => textos.t("compartir-wifi"),
                AlCompartir::OtraApp => textos.t("paso-abrir-con-otra"),
                AlCompartir::Pin => return None,
                AlCompartir::Tarea => textos.t("compartir-como-tarea"),
            };
            Some((o, t))
        })
        .collect();
    let cabecera = match &unico {
        Some(u) => con_nombre(textos, "compartido-cabecera", &pindesk_docs::nombre(u)),
        None => textos.t("compartido-cabecera-varios"),
    };
    match elegir(hwnd, cabecera, &opciones)? {
        AlCompartir::Abrir => unico.map(Hacer::Abrir),
        AlCompartir::ProyectoNuevo => unico.map(Hacer::Importar),
        AlCompartir::GuardarGeneral => Some(Hacer::Chat(c.pedido_chat(sitios[0].chat.as_deref()))),
        AlCompartir::GuardarEnChat => {
            let chats: Vec<(usize, String)> = sitios
                .iter()
                .enumerate()
                .skip(1)
                .map(|(i, d)| {
                    let mut args = fluent_bundle::FluentArgs::new();
                    args.set("chat", d.nombre.clone());
                    (i, textos.t_args("guardar-de-paso-en", &args))
                })
                .collect();
            let i = elegir(hwnd, textos.t("compartido-en-un-chat"), &chats)?;
            Some(Hacer::Chat(c.pedido_chat(sitios[i].chat.as_deref())))
        }
        AlCompartir::Wifi => {
            crate::sincronizar::enviar_por_wifi(idioma, ubicacion.clone(), ficheros);
            None
        }
        AlCompartir::OtraApp => {
            if let Some(u) = &unico {
                crate::abrir_con::abrir_con_o_avisar(hwnd, u, textos);
            }
            None
        }
        AlCompartir::Pin => None,
        AlCompartir::Tarea => Some(Hacer::Tarea),
    }
}

/// Si `ruta` es un paquete de proyecto (`.pindesk` ZIP o `.pixpin`), no un
/// lienzo suelto.
pub fn es_paquete(ruta: &Path) -> bool {
    !crate::recibir::lienzo_suelto::es_lienzo(ruta) && pindesk_proyecto::es_paquete(ruta)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_ventana_deja_pasar_lo_tocado_y_lo_compartido() {
        // Sin esto, con PinDesk ya abierta, un video del chat o una foto de
        // Telegram (abiertos con la app predeterminada) no se veian: la
        // ventana contestaba «no se entiende» y la otra copia se iba.
        use pindesk_shell::mensajero::{respuesta, validar_pedido};
        let tocado = pedido_tocado(&[PathBuf::from(r"C:\v\clip.mp4")]);
        assert_eq!(validar_pedido(&tocado), respuesta::ACEPTADO);
        assert!(de_pedido_tocado(&tocado).is_some());
        let compartido = serde_json::json!({
            "pindesk": 1, "accion": ACCION, "texto": "", "imagenes": [], "archivos": [],
        })
        .to_string();
        assert_eq!(validar_pedido(&compartido), respuesta::ACEPTADO);
        assert!(ACCION_TOCADO != ACCION);
        assert!(pindesk_shell::mensajero::ACCIONES_DE_LA_APP.contains(&ACCION_TOCADO));
        assert!(pindesk_shell::mensajero::ACCIONES_DE_LA_APP.contains(&ACCION));
    }

    #[test]
    fn lo_compartido_va_por_su_pedido_y_guardado_es_un_chat_valido() {
        let r = pindesk_shell::compartido::Recibido {
            texto: "de WhatsApp".into(),
            imagenes: vec![PathBuf::from(r"C:\c\foto.jpg")],
            archivos: vec![PathBuf::from(r"C:\c\Planta.dwg")],
        };
        let c = de_pedido(&pedido(&r)).expect("es el de la hoja");
        assert_eq!(c.texto, "de WhatsApp");
        assert_eq!(c.ficheros().len(), 2);
        assert!(crate::pedidos::leer(&c.pedido_chat(None)).is_ok());
        assert!(crate::pedidos::leer(&c.pedido_chat(Some("pr-1"))).is_ok());
        // Caso negativo: un pedido `chat` de siempre no es el de la hoja.
        assert!(de_pedido(&r.pedido()).is_none());
        assert!(de_pedido("no es json").is_none());
    }

    #[test]
    fn lo_tocado_va_por_su_pedido_con_las_rutas_tal_cual() {
        let rutas = vec![
            PathBuf::from(r"C:\Obra\Planta baja.dwg"),
            PathBuf::from(r"C:\Obra\año 2026.pindesk"),
        ];
        assert_eq!(de_pedido_tocado(&pedido_tocado(&rutas)), Some(rutas));
        // Caso negativo: lo compartido no es tocado, ni al reves.
        let r = pindesk_shell::compartido::Recibido::default();
        assert!(de_pedido_tocado(&pedido(&r)).is_none());
        assert!(de_pedido(&pedido_tocado(&[])).is_none());
    }
}
