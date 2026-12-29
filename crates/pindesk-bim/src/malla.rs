//! **Las mallas de escaner y de impresion** (28-dic-2026, como en el
//! iPhone): glTF y GLB, 3MF y OFF. Las lee `lector-nubes`; una con foto
//! llega con el color de la foto en cada vertice.

use std::path::Path;

use pindesk_cad::modelo3d::{Constructor3d, Modelo3d, color_a_u32};

/// Las extensiones que se leen aqui.
pub fn es_malla(extension: &str) -> bool {
    lector_nubes::malla::EXTENSIONES.contains(&extension.to_ascii_lowercase().as_str())
}

pub fn convertir(ruta: &Path) -> Result<Modelo3d, String> {
    let (piezas, y_arriba) = lector_nubes::malla::leer(ruta)?;
    let mut c = Constructor3d::nuevo();
    // En el visor lo de arriba es la Z; en glTF, la Y.
    let gira = |p: &[f32]| {
        if y_arriba {
            [p[0], -p[2], p[1]]
        } else {
            [p[0], p[1], p[2]]
        }
    };
    let mut colores: Vec<(usize, Vec<u32>)> = Vec::new();
    for p in &piezas {
        let el = c.elemento("", &p.nombre);
        let puntos: Vec<[f64; 3]> = p
            .posiciones
            .chunks_exact(3)
            .map(|x| gira(x).map(f64::from))
            .collect();
        let normales: Vec<[f32; 3]> = p.normales.chunks_exact(3).map(gira).collect();
        let con_foto = p.colores.len() == puntos.len() * 4;
        // Con foto (o muchas caras) las aristas solo ensucian.
        if normales.len() == puntos.len() {
            let desde = c.marca();
            if con_foto || p.indices.len() > 300_000 {
                c.malla_de_elemento(el, &puntos, Some(&normales), &p.indices, p.color);
            } else {
                c.malla(el, &puntos, Some(&normales), &p.indices, p.color);
            }
            if con_foto && c.marca() == desde + puntos.len() {
                let v = p
                    .colores
                    .chunks_exact(4)
                    .map(|x| color_a_u32([x[0], x[1], x[2], 255].map(|v| f32::from(v) / 255.0)))
                    .collect();
                colores.push((desde, v));
            }
        } else {
            c.malla_lisa(el, &puntos, &p.indices, p.color, 30.0);
        }
    }
    let mut m = c.terminar();
    // glTF va en metros; un 3MF o un OFF no lo dicen (o son milimetros).
    m.metros = if y_arriba { 1.0 } else { 0.0 };
    for (desde, v) in colores {
        for (a, b) in m.vertices[desde..].iter_mut().zip(v) {
            a.color = b;
        }
    }
    if m.vacio() {
        return Err("el modelo no tiene nada que dibujar".into());
    }
    Ok(m)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn muestra(n: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../librerias/lector-nubes/tests/muestras")
            .join(n)
    }

    #[test]
    fn un_glb_se_ve_como_un_modelo_con_sus_colores() {
        let m = convertir(&muestra("BoxTextured.glb")).unwrap();
        assert!(!m.vacio() && m.opacos.len() >= 36, "{}", m.opacos.len());
        // La caja mide uno por lado, y la foto le da mas de un color.
        for k in 0..3 {
            assert!((m.caja[k + 3] - m.caja[k] - 1.0).abs() < 1e-4);
        }
        let v = convertir(&muestra("BoxVertexColors.glb")).unwrap();
        let mut c: Vec<u32> = v.vertices.iter().map(|x| x.color).collect();
        c.sort_unstable();
        c.dedup();
        assert!(c.len() > 1, "un color por vertice");
        assert!(es_malla("GLB") && es_malla("3mf") && !es_malla("las"));
        assert!(convertir(&muestra("autzen.las")).is_err());
    }
}
