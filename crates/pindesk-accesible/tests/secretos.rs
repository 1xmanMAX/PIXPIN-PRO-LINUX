//! **Que ningun codigo ni clave se pinte sin callarlo.** Mira el codigo de la
//! app: lo que saca un codigo a la pantalla (o lo que se teclea para entrar)
//! tiene que llevar al lado su `secreto`, su `como_clave` o decir por que no
//! hace falta. Es un vigilante de los sitios conocidos, no una demostracion:
//! las pruebas de cada ventana miran ademas el arbol pintado.

use std::path::{Path, PathBuf};

/// Lo que da o lleva un codigo o una clave, y en que ficheros (vacio, en
/// todos). Al anadir una pantalla con otro, se anade aqui.
const DAN_PASO: [(&str, &str); 10] = [
    // Los codigos en grupos de letras, listos para ensenar.
    ("envio::legible(", ""),
    ("invitacion::legible(", ""),
    ("grupo::legible(", ""),
    // Pintados de otra manera.
    ("&s.tecleado,", "sincronizar"),
    ("&s.llave,", "sincronizar"),
    ("identidad.codigo.as_deref().unwrap_or", "sincronizar"),
    ("QueCampo::Codigo => {\n                let", "sincronizar"),
    ("puerta.codigo),", "sincronizar"),
    ("&m.codigo)", "sincronizar"),
    ("&d.nombre,", "enviar_wifi"),
];

/// Lo que los calla, a esta distancia en lineas.
const CALLAN: [&str; 7] = [
    "secreto(",
    "como_clave(",
    "callar()",
    "campo_grande(", // Lleva su `como_clave` dentro.
    "Papel::Clave",
    "nombre_sin_codigo",
    "no se pinta:",
];
const CERCA: usize = 16;

fn ficheros(d: &Path, v: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let r = e.path();
        if r.is_dir() {
            ficheros(&r, v);
        } else if r.extension().is_some_and(|x| x == "rs") {
            v.push(r);
        }
    }
}

/// Los sitios de `texto` que ensenan algo de `DAN_PASO` sin callarlo, y
/// cuantos hay en total.
fn sin_callar(ruta: &str, texto: &str) -> (Vec<String>, usize) {
    // Las pruebas pintan lo que quieren.
    let texto = texto.split("#[cfg(test)]\nmod ").next().unwrap_or(texto);
    let lineas: Vec<&str> = texto.lines().collect();
    let (mut malos, mut hay) = (Vec::new(), 0);
    for (que, donde) in DAN_PASO {
        if !ruta.contains(donde) {
            continue;
        }
        for (i, _) in texto.match_indices(que) {
            let n = texto[..i].matches('\n').count();
            if lineas[n].trim_start().starts_with("//") {
                continue;
            }
            hay += 1;
            let cerca = lineas[n.saturating_sub(CERCA)..(n + CERCA).min(lineas.len())].join("\n");
            if !CALLAN.iter().any(|c| cerca.contains(c)) {
                malos.push(format!("{ruta}:{}: {}", n + 1, lineas[n].trim()));
            }
        }
    }
    (malos, hay)
}

#[test]
fn ningun_codigo_conocido_se_pinta_sin_callarlo() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/pindesk/src");
    let mut v = Vec::new();
    ficheros(&raiz, &mut v);
    assert!(v.len() > 100, "no se encuentra la app en {raiz:?}");
    let (mut malos, mut hay) = (Vec::new(), 0);
    for f in v {
        if f.file_name().is_some_and(|n| n == "pruebas.rs") {
            continue;
        }
        let t = std::fs::read_to_string(&f)
            .expect("leer")
            .replace("\r\n", "\n");
        let ruta = f.to_string_lossy().replace('\\', "/");
        let corta = ruta.split("pindesk/src/").last().unwrap_or(&ruta);
        let (m, n) = sin_callar(corta, &t);
        malos.extend(m);
        hay += n;
    }
    assert!(
        hay >= 8,
        "solo {hay}: cambiaron de nombre y ya no se vigilan"
    );
    assert!(
        malos.is_empty(),
        "se leerian en voz alta (docs/accesibilidad-windows.md):\n{}",
        malos.join("\n")
    );
}

#[test]
fn el_vigilante_ve_uno_nuevo() {
    let nuevo = "fn pintar() {\n    p.texto(&envio::legible(codigo), x, y);\n}\n";
    assert_eq!(sin_callar("nueva.rs", nuevo).0.len(), 1);
    let bien = "fn pintar() {\n    secreto(|| p.texto(&envio::legible(codigo), x, y));\n}\n";
    assert_eq!(sin_callar("nueva.rs", bien), (vec![], 1));
}
