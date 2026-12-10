//! **El turno de la pildora con el nucleo del agente** (`pindesk_agente`):
//! el modelo de Ajustes visto como `Modelo`, la pildora como `Pildora` (su
//! «Sí / No» y lo que va pasando) y lo que dice traducido.
//!
//! Antes (hasta 0.23.0) la pildora mandaba el pedido al encargo del chat
//! «Asistente» con TODO el catalogo del asistente (~145 herramientas:
//! dibujar, editar el lienzo, Python, planos, la web…): con DeepSeek pasaba
//! del tope de 128 de su API y la peticion volvia con error; con Claude, el
//! modelo se perdia entre tantas y `abrir_fichero` pedia una ruta absoluta
//! que no sabia. Ahora va el registro del agente (pocas por vuelta), lo comun
//! se hace al instante y los nombres se resuelven aqui.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use pindesk_agente::planificador::{
    self, Llamada, Mensaje, Modelo, Opciones, Paso, Respuesta, Rol,
};
use pindesk_agente::{Agente, Dicho, Final, Motivo, Pildora};
use pindesk_ia::motor::{Motor, Seguir, Trozo};
use pindesk_store::Catalogo;

use super::DelPedido;

/// **Lo que recuerda la pildora** entre un pedido y otro: lo encontrado
/// («el segundo») y lo hablado.
#[derive(Default)]
pub struct Memoria {
    pub agente: Agente,
    pub historial: Vec<Mensaje>,
}

/// La memoria compartida: el turno la toma y la devuelve al acabar (uno
/// cancelado que aun corre no bloquea al siguiente: ese empieza de cero).
pub type MemoriaCompartida = Arc<Mutex<Option<Memoria>>>;

/// **El motor de Ajustes como `Modelo`** del nucleo.
pub struct ModeloDeAjustes {
    pub motor: Arc<dyn Motor>,
    pub parar: Arc<AtomicBool>,
    /// Lo mas que escribe en la vuelta que viene (0: lo de siempre); tras
    /// hacer algo que se ve, menos (Android `MAX_TOKENS_TRAS_ACTUAR`).
    pub tope: std::sync::atomic::AtomicU32,
}

fn a_ia(m: &Mensaje) -> pindesk_ia::Mensaje {
    use pindesk_ia::motor::{LlamadaCruda, Parte};
    match m.rol {
        Rol::Usuario => {
            let mut u = pindesk_ia::Mensaje::usuario(m.texto.clone());
            if let Some((bytes, mime)) = &m.adjunto {
                let parte = if mime == "application/pdf" {
                    Parte::Documento {
                        bytes: bytes.clone(),
                        mime: mime.clone(),
                    }
                } else {
                    Parte::Imagen {
                        bytes: bytes.clone(),
                        mime: mime.clone(),
                    }
                };
                u.partes.insert(0, parte);
            }
            u
        }
        Rol::Asistente => pindesk_ia::Mensaje {
            rol: pindesk_ia::Rol::Asistente,
            partes: vec![Parte::Texto(m.texto.clone())],
            llamadas: m
                .llamadas
                .iter()
                .map(|l| LlamadaCruda {
                    id: l.id.clone(),
                    nombre: l.nombre.clone(),
                    argumentos: l.argumentos.clone(),
                })
                .collect(),
            id_llamada: None,
        },
        Rol::Resultado => {
            let mut r = pindesk_ia::Mensaje::resultado(
                m.de_llamada.as_deref().unwrap_or_default(),
                m.texto.clone(),
            );
            // Lo mirado de cerca (`ver_pantalla`, `acercar`): sus imagenes en
            // el resultado; si la API no las admite ahi, el motor las pasa a
            // un mensaje del usuario (`nube::vision`).
            for (bytes, mime) in &m.imagenes {
                r.partes.push(Parte::Imagen {
                    bytes: bytes.clone(),
                    mime: mime.clone(),
                });
            }
            r
        }
    }
}

impl Modelo for ModeloDeAjustes {
    fn poner_tope(&self, max_tokens: u32) {
        self.tope.store(max_tokens, Ordering::SeqCst);
    }

    fn completar(
        &self,
        sistema: &str,
        mensajes: &[Mensaje],
        herramientas: &[pindesk_agente::Herramienta],
        al_texto: &mut dyn FnMut(&str),
    ) -> Result<Respuesta, String> {
        let mut m = vec![pindesk_ia::Mensaje::sistema(sistema)];
        m.extend(mensajes.iter().map(a_ia));
        let mut p = pindesk_ia::motor::Peticion::nueva(m);
        p.herramientas = herramientas
            .iter()
            .map(|h| pindesk_ia::Herramienta {
                nombre: h.nombre.clone(),
                descripcion: h.descripcion.clone(),
                parametros: h.parametros.clone(),
            })
            .collect();
        p.max_tokens = match self.tope.load(Ordering::SeqCst) {
            0 => pindesk_agente::planificador::MAX_TOKENS,
            t => t,
        };
        p.temperatura = 0.3;
        let parar = self.parar.clone();
        let r = self
            .motor
            .completar(&p, &mut |t| {
                if let Trozo::Texto(s) = t {
                    al_texto(s);
                }
                if parar.load(Ordering::SeqCst) {
                    Seguir::Parar
                } else {
                    Seguir::Si
                }
            })
            .map_err(|e| {
                tracing::warn!(error = %e, "agente: el modelo no contesto");
                pindesk_ia::agente::para_el_usuario(&e)
            })?;
        Ok(Respuesta {
            texto: r.texto,
            llamadas: r
                .llamadas
                .into_iter()
                .map(|l| Llamada {
                    id: l.id,
                    nombre: l.nombre,
                    argumentos: l.argumentos,
                })
                .collect(),
        })
    }
}

/// **Lo que dice el agente**, en el idioma de la app.
pub fn decir(t: &Catalogo, d: &Dicho) -> String {
    let mut a = fluent_bundle::FluentArgs::new();
    for (k, v) in &d.args {
        // La funcion del catalogo, por su nombre en este idioma.
        if d.clave == "agente-apagada-funcion" && *k == "funcion" {
            a.set(*k, crate::hoja_pro::nombre_de(v, t));
        } else {
            a.set(*k, v.clone());
        }
    }
    t.t_args(d.clave, &a)
}

/// El chat y la nota con que la pildora apunta sus preguntas
/// (`asistente::permiso`: la hoja las ve con `para_la_tarjeta`).
const PROYECTO_DE_LAS_PREGUNTAS: &str = "(agente)";

/// **La pildora** para el nucleo: sus preguntas, lo que va pasando y si se
/// paro.
pub struct PildoraDeWindows {
    pub textos: Catalogo,
    pub turno: u64,
    pub tx: Sender<(u64, DelPedido)>,
    pub despertar: Arc<dyn Fn() + Send + Sync>,
    pub parar: Arc<AtomicBool>,
}

/// **Pregunta en la hoja de la pildora** y espera el «Sí / No» (hablado o
/// pulsado). Sin respuesta en su tiempo, o parado, es un no.
pub fn preguntar_en_la_pildora(
    turno: u64,
    pregunta: &str,
    despertar: &(dyn Fn() + Send + Sync),
    parar: &AtomicBool,
) -> bool {
    let nota = format!("turno-{turno}");
    let rx = crate::asistente::permiso::registrar(PROYECTO_DE_LAS_PREGUNTAS, &nota, pregunta);
    despertar();
    let c = crate::asistente::permiso::esperar(
        &rx,
        crate::asistente::chat::CADUCA_LA_PREGUNTA,
        Some(parar),
    );
    crate::asistente::permiso::quitar(PROYECTO_DE_LAS_PREGUNTAS, &nota);
    despertar();
    c == crate::asistente::chat::Contestacion::Si
}

impl Pildora for PildoraDeWindows {
    fn confirmar(&mut self, pregunta: &Dicho) -> bool {
        let q = decir(&self.textos, pregunta);
        preguntar_en_la_pildora(self.turno, &q, self.despertar.as_ref(), &self.parar)
    }

    fn paso(&mut self, p: &Paso) {
        let d = match p {
            Paso::Texto(t) if !t.is_empty() => DelPedido::Texto(t.clone()),
            Paso::Herramientas => DelPedido::Herramienta,
            Paso::Haciendo(_) => {
                // Lo que hace puede cambiar lo que se ve: la proxima foto es
                // nueva.
                super::ver::olvidar();
                return;
            }
            _ => return,
        };
        let _ = self.tx.send((self.turno, d));
        (self.despertar)();
    }

    fn parado(&self) -> bool {
        self.parar.load(Ordering::SeqCst)
    }
}

/// **Como acabo, para la hoja**: lo que escribio el modelo y lo que dijo el
/// agente, en su idioma. `Err`: no se hizo (se ve con ⚠).
pub fn para_la_hoja(t: &Catalogo, f: &Final, sin_modelo: Option<&str>) -> Result<String, String> {
    let avisos: Vec<String> = f
        .avisos
        .iter()
        .map(|d| match (d.clave, sin_modelo) {
            // Sin modelo, el motivo de verdad (falta la clave, es de Pro…).
            ("agente-sin-modelo", Some(m)) => m.to_string(),
            _ => decir(t, d),
        })
        .collect();
    let mut partes = Vec::new();
    if !f.texto.trim().is_empty() {
        partes.push(f.texto.trim().to_string());
    }
    partes.extend(avisos);
    let todo = partes.join("\n");
    match f.motivo {
        Motivo::Error if f.texto.trim().is_empty() => Err(todo),
        Motivo::Parado => Ok(String::new()),
        _ => Ok(todo),
    }
}

/// Las opciones del turno de la pildora: con un modelo que ve, las acciones
/// de mirar con precision a su medida y la captura que va con el pedido.
pub fn opciones(
    nota: Option<String>,
    adjunto: Option<(Vec<u8>, String)>,
    ve_imagenes: bool,
    presupuesto: pindesk_agente::vista_precisa::Presupuesto,
    captura: Option<pindesk_agente::vista_precisa::NuevaCaptura>,
) -> Opciones {
    Opciones {
        nota,
        adjunto,
        ve_imagenes,
        presupuesto,
        captura,
        ..Opciones::default()
    }
}

/// **Un turno**, en el hilo del pedido.
#[allow(clippy::too_many_arguments)] // lo que lleva un turno de la pildora
pub fn hacer(
    app: &mut super::app::AppDeWindows,
    modelo: Option<&dyn Modelo>,
    pildora: &mut PildoraDeWindows,
    memoria: &MemoriaCompartida,
    pedido: &str,
    o: &Opciones,
) -> Final {
    let mut m = memoria
        .lock()
        .ok()
        .and_then(|mut g| g.take())
        .unwrap_or_default();
    let f = planificador::turno(
        &mut m.agente,
        app,
        modelo,
        pildora,
        &mut m.historial,
        pedido,
        o,
    );
    if let Ok(mut g) = memoria.lock() {
        *g = Some(m);
    }
    f
}

/// **Si lo hablado contesta la pregunta** que espera: `Some(true)` un «sí»,
/// `Some(false)` un «no».
pub fn contesta(dicho: &str) -> Option<bool> {
    let q = pindesk_agente::texto::llano(dicho);
    let q = q
        .trim_end_matches(" gracias")
        .trim_end_matches(" por favor");
    match q {
        "si" | "si si" | "vale" | "dale" | "claro" | "hazlo" | "adelante" | "si hazlo"
        | "si por favor" | "de acuerdo" | "ok" | "okay" | "yes" | "yeah" | "sure" | "do it"
        | "go ahead" => Some(true),
        "no" | "no no" | "nope" | "mejor no" | "no gracias" | "cancela" | "no lo hagas"
        | "dont" | "don t" | "no thanks" | "cancel" => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_si_o_un_no_hablados() {
        assert_eq!(contesta("Sí, hazlo"), Some(true));
        assert_eq!(contesta("vale"), Some(true));
        assert_eq!(contesta("No."), Some(false));
        assert_eq!(contesta("mejor no"), Some(false));
        assert_eq!(contesta("sí, y luego abre las tareas"), None);
    }

    #[test]
    fn lo_que_se_dice_sale_en_su_idioma() {
        let t = Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        for c in pindesk_agente::CLAVES {
            assert!(t.traducida(c), "{c}");
        }
        let d = Dicho::con("agente-abriendo", &[("nombre", "Presupuesto obra.pdf")]);
        assert!(decir(&t, &d).contains("Presupuesto obra.pdf"));
    }
}
