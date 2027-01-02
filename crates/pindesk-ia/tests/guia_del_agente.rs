//! **Los ejemplos de la guia del agente valen para el esquema de verdad**
//! (Android `GuiaDeHerramientasTest`): usan campos que existen, con los
//! obligatorios y con una de sus opciones. La guia esta en `pindesk-agente`,
//! que no ve el catalogo del asistente: por eso la prueba va aqui.

use pindesk_agente::{guia, registro};
use serde_json::Value;

#[test]
fn los_ejemplos_valen_para_su_esquema() {
    let catalogo = pindesk_ia::herramientas::catalogo();
    let mut malos = Vec::new();
    for a in registro::ACCIONES {
        let Some(f) = guia::ficha(a.nombre) else {
            continue;
        };
        let esquema: Value = if a.nativa {
            serde_json::from_str(a.parametros).unwrap()
        } else {
            // Las de la conversacion las describe la app: `manejar_app`, sin mas
            // que su «que»; las otras dos, con las de siempre.
            let propia = match a.nombre {
                "manejar_app" => continue,
                registro::DIBUJAR => Some(pindesk_ia::svg::herramienta()),
                registro::MEMORIA => Some(pindesk_ia::memoria::herramienta()),
                _ => None,
            };
            match propia
                .as_ref()
                .or_else(|| catalogo.iter().find(|h| h.nombre == a.nombre))
            {
                Some(h) => h.parametros.clone(),
                None => {
                    malos.push(format!("{}: no esta en el catalogo", a.nombre));
                    continue;
                }
            }
        };
        let Ok(Value::Object(e)) = serde_json::from_str::<Value>(f.ejemplo) else {
            malos.push(format!("{}: el ejemplo no es JSON", a.nombre));
            continue;
        };
        for (k, v) in &e {
            let campo = &esquema["properties"][k];
            if campo.is_null() {
                malos.push(format!("{}: «{k}» no esta en su esquema", a.nombre));
            } else if campo["enum"].as_array().is_some_and(|l| !l.contains(v)) {
                malos.push(format!("{}: {k}={v} no es una de sus opciones", a.nombre));
            }
        }
        for o in esquema["required"].as_array().into_iter().flatten() {
            if !e.contains_key(o.as_str().unwrap_or_default()) {
                malos.push(format!("{}: al ejemplo le falta {o}", a.nombre));
            }
        }
    }
    assert!(malos.is_empty(), "{}", malos.join("\n"));
}
