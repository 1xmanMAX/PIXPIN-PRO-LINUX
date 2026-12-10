//! **Que modelo contesta a la pildora** (Android `ModeloDelAgente.kt`,
//! `283391f6`, `d7efdc36` y `5b9e1c6f`).
//!
//! - **DeepSeek** (si es el motor elegido en Ajustes › Asistente, con la
//!   clave del usuario y la API normal en la forma de OpenAI, `tools` /
//!   `tool_calls`): **siempre el rapido**, `deepseek-flash` sin pensar
//!   (Android `d4e17f85`: tambien para lo importante; lo largo se delega al
//!   chat). **Con vision** (Android `0ed8ffc8`, 15-nov-2026: V4.1 Flash ve
//!   las capturas, ligeras y solo la ultima); si su API las rechaza
//!   (`pindesk_ia::nube::vision`), lo que se mira le llega en texto, con el
//!   OCR (`ver`).
//! - **Claude** (`pindesk_ia::nube::calidad::Ruta::del_agente`, Android
//!   `5b9e1c6f`): **Sonnet 5.5 a esfuerzo bajo** de serie, sin el resumen
//!   del pensamiento; **Opus 5.5 a esfuerzo bajo** solo para lo importante
//!   o en cuanto pide algo pesado (dibujar, anotar en la capa, proponer
//!   cambios); en Ahorro, Sonnet. Nunca Opus alto. Con la clave propia o,
//!   sin ella, por el servidor de PinDesk.
//! - **Sin reintentos** (Android `5b9e1c6f`): un corte de red se repite una
//!   vez, callado, y ya.

use std::sync::Arc;

use pindesk_ia::motor::Motor;
use pindesk_ia::nube::{MotorNube, Proveedor, calidad, claves};
use pindesk_store::Ubicacion;

/// Un corte de red se repite una vez, al segundo.
const UN_REINTENTO: [std::time::Duration; 1] = [std::time::Duration::from_secs(1)];

/// El motor de la pildora para `pedido` y si **ve imagenes** (la foto de lo
/// de delante, o su texto).
pub struct DelAgente {
    pub motor: Arc<dyn Motor>,
    pub ve_imagenes: bool,
    /// Si lee un PDF entero de una vez (Claude; DeepSeek ve imagenes, pero
    /// no lee documentos).
    pub lee_documentos: bool,
    /// Lo que aprovecha de cada imagen (Android `f581008e`): la captura va a
    /// su medida.
    pub presupuesto: pindesk_agente::vista_precisa::Presupuesto,
}

/// Minusculas sin tildes.
fn llano(t: &str) -> String {
    t.to_lowercase()
        .chars()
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

/// Las palabras que hacen importante un pedido, por como empiezan (la
/// expresion `IMPORTANTE` de Android).
const EMPIEZAN: &[&str] = &[
    "dibuj",
    "diagrama",
    "esquema",
    "organigrama",
    "flujograma",
    "ilustra",
    "croquis",
    "infograf",
    "icono",
    "logo",
    "analiza",
    "compara",
    "informe",
    "redacta",
    "presupuesto",
    "draw",
    "diagram",
    "flowchart",
    "icon",
    "analy",
    "compare",
];

/// Y las que valen enteras.
const ENTERAS: &[&str] = &["plano"];

/// Lo que se revisa o resume y es un documento.
const DOCUMENTOS: &[&str] = &[
    "documento",
    "pdf",
    "plano",
    "modelo",
    "excel",
    "hoja",
    "word",
    "archivo",
    "libro",
    "informe",
    "articulo",
    "capitulo",
    "document",
    "book",
    "report",
    "file",
];

/// **Si el pedido es importante o complejo** (dibujar, analizar, resumir o
/// revisar un documento, proponer cambios, largo o de tres ordenes): empieza
/// con el fuerte (Android `ModeloDelAgente.esImportante`).
pub fn es_importante(pedido: &str) -> bool {
    let t = pedido.trim();
    if t.is_empty() {
        return false;
    }
    let bajo = llano(t);
    let palabras: Vec<&str> = bajo
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    if palabras
        .iter()
        .any(|w| ENTERAS.contains(w) || EMPIEZAN.iter().any(|e| w.starts_with(e)))
    {
        return true;
    }
    // «resume / revisa / summarize / review (el|este…) documento»: el verbo
    // y, dos palabras despues como mucho, un documento.
    for (i, w) in palabras.iter().enumerate() {
        let verbo = ["resum", "revisa", "summari", "review", "mejora", "propon"]
            .iter()
            .any(|v| w.starts_with(v));
        if verbo
            && palabras[i + 1..]
                .iter()
                .take(3)
                .any(|d| DOCUMENTOS.iter().any(|x| d.starts_with(x)) || *d == "cambios")
        {
            return true;
        }
    }
    if t.chars().count() > 300 {
        return true;
    }
    // Tres ordenes o mas en una («abre…, luego…, y despues…»).
    let enlaces = palabras
        .iter()
        .filter(|w| matches!(**w, "luego" | "despues" | "then"))
        .count();
    enlaces >= 2
}

/// **El motor de la pildora** para `pedido`.
pub fn del_agente(ubicacion: &Ubicacion, pedido: &str) -> Result<DelAgente, String> {
    let aj = pindesk_store::cargar(ubicacion).unwrap_or_default();
    let p = crate::asistente::nube::eleccion(&aj.asistente);
    match p {
        Proveedor::DeepSeek => {
            if !pindesk_cuenta::puede(pindesk_cuenta::ids::ASISTENTE) {
                let textos = pindesk_store::Catalogo::nuevo(crate::salida::idioma_actual());
                return Err(crate::hoja_pro::aviso_corto(
                    pindesk_cuenta::ids::ASISTENTE,
                    &textos,
                ));
            }
            let clave = claves::leer(p).ok_or_else(|| crate::asistente::nube::falta_la_clave(p))?;
            // **Siempre el rapido** (Android `d4e17f85`, 15-nov-2026: «con
            // DeepSeek, que el agente use siempre el flash, por velocidad»):
            // sin subir al fuerte ni pensar. Lo largo y complejo va al
            // asistente del chat (`delegar_al_chat`), que si elige el fuerte.
            // **Ve** mientras su API admita las imagenes; solo manda las de
            // lo ultimo mirado.
            let m = MotorNube::nuevo(p, clave)
                .con_esperas(UN_REINTENTO.to_vec())
                .ligero()
                .solo_la_ultima_imagen();
            Ok(DelAgente {
                ve_imagenes: m.ve_imagenes(),
                lee_documentos: false,
                presupuesto: pindesk_agente::vista_precisa::DEEPSEEK,
                motor: Arc::new(m),
            })
        }
        Proveedor::Claude => {
            if !pindesk_cuenta::puede(pindesk_cuenta::ids::ASISTENTE) {
                let textos = pindesk_store::Catalogo::nuevo(crate::salida::idioma_actual());
                return Err(crate::hoja_pro::aviso_corto(
                    pindesk_cuenta::ids::ASISTENTE,
                    &textos,
                ));
            }
            let m = match claves::leer(p) {
                Some(clave) => MotorNube::nuevo(p, clave),
                None => {
                    let (servidor, sesion) = pindesk_cuenta::asistente_por_el_servidor()
                        .ok_or_else(|| crate::asistente::nube::falta_la_clave(p))?;
                    MotorNube::por_el_servidor(servidor, sesion)
                }
            };
            let ruta = calidad::Ruta::del_agente(
                calidad::Modo::de(&aj.asistente.calidad),
                es_importante(pedido),
            );
            let m = m
                .pensando(false)
                .con_calidad(Arc::new(ruta))
                .con_esperas(UN_REINTENTO.to_vec());
            Ok(DelAgente {
                ve_imagenes: m.ve_imagenes(),
                lee_documentos: true,
                presupuesto: pindesk_agente::vista_precisa::CLAUDE,
                motor: Arc::new(m),
            })
        }
    }
}

/// **La correccion final de lo oido** (Android `CorreccionDeLoOido`,
/// `24ca7223`): si la frase trae palabras dudosas
/// (`pindesk_agente::correccion_de_lo_oido::sospechosas`, frente a lo que
/// sabe la voz y lo que enseno el usuario), una pasada corta al modelo del
/// agente, esperando como mucho
/// [`pindesk_agente::correccion_de_lo_oido::PLAZO_MS`]; si tarda, falla o
/// cambia el sentido, la original. Sin modelo, la original. Bloquea: desde
/// el hilo del pedido.
///
/// Da tambien **lo que se espero** (Android 0.248, la etapa «corrección»
/// de `pindesk_voz::llamada::latencia`): `None` si no hizo falta.
pub fn corregir_lo_oido(ubicacion: &Ubicacion, texto: &str) -> LoOido {
    use pindesk_agente::correccion_de_lo_oido as c;
    let tal_cual = || LoOido {
        texto: texto.to_string(),
        esperado_ms: None,
        por_plazo: false,
    };
    let terminos = super::pista::terminos(ubicacion.raiz());
    if c::sospechosas(texto, None, &terminos).is_empty() {
        return tal_cual();
    }
    let Ok(m) = del_agente(ubicacion, texto) else {
        return tal_cual();
    };
    let mut vistos = std::collections::HashSet::new();
    let nombres: Vec<String> = terminos
        .iter()
        .map(|t| t.texto.clone())
        .filter(|t| vistos.insert(t.clone()))
        .collect();
    let peticion = pindesk_ia::Peticion {
        mensajes: vec![
            pindesk_ia::Mensaje::sistema(c::instrucciones(&nombres, &[])),
            pindesk_ia::Mensaje::usuario(texto),
        ],
        herramientas: Vec::new(),
        max_tokens: 200,
        temperatura: 0.0,
        pensar: false,
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let motor = m.motor;
    let lanzado = std::thread::Builder::new()
        .name("agente-corregir-lo-oido".into())
        .spawn(move || {
            let r = motor
                .completar(&peticion, &mut |_| pindesk_ia::motor::Seguir::Si)
                .ok()
                .map(|r| r.texto);
            let _ = tx.send(r);
        });
    if lanzado.is_err() {
        return tal_cual();
    }
    let t0 = std::time::Instant::now();
    let esperado = || Some(t0.elapsed().as_millis() as i64);
    match rx.recv_timeout(std::time::Duration::from_millis(c::PLAZO_MS)) {
        Ok(r) => match c::aceptable(texto, r.as_deref()) {
            Some(bueno) => {
                if bueno != texto {
                    tracing::info!(
                        antes = texto.chars().count(),
                        ahora = bueno.chars().count(),
                        "agente: correccion final de lo oido"
                    );
                }
                LoOido {
                    texto: bueno,
                    esperado_ms: esperado(),
                    por_plazo: false,
                }
            }
            None => LoOido {
                esperado_ms: esperado(),
                ..tal_cual()
            },
        },
        Err(_) => {
            tracing::debug!("agente: la correccion final tardo; la original");
            LoOido {
                esperado_ms: esperado(),
                por_plazo: true,
                ..tal_cual()
            }
        }
    }
}

/// **Lo oido tras la correccion final** ([`corregir_lo_oido`]).
pub struct LoOido {
    /// La version corregida (o la de antes, si no hubo que cambiar nada).
    pub texto: String,
    /// Lo que se espero al modelo (ms); `None`: la frase iba limpia.
    pub esperado_ms: Option<i64>,
    /// Paso el plazo y se quedo la de antes.
    pub por_plazo: bool,
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_importante_va_con_el_fuerte() {
        for si in [
            "dibuja un diagrama del proceso",
            "resume este documento",
            "revisa el plano y dime qué falta",
            "analiza las ventas",
            "propón cambios al presupuesto",
            "abre las tareas, luego busca el plano de Juliaca y después mándalo",
            "summarize this pdf",
        ] {
            assert!(es_importante(si), "{si}");
        }
        for no in [
            "abre las tareas",
            "¿qué hora es?",
            "pon un temporizador de 5 minutos",
            "busca el chat de la obra",
            "",
        ] {
            assert!(!es_importante(no), "{no}");
        }
    }
}
