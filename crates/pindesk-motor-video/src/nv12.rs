//! **Un NV12 de la GPU, sin el relleno de fila**: lo que hace el camino de
//! software (`win/tubo.rs`, `Software::bajar`) al bajar la textura NV12 por
//! una de escenificacion.
//!
//! D3D11 alinea cada fila a un `RowPitch` que casi nunca es el ancho, y en
//! un NV12 mapeado el plano UV (la mitad de filas, del mismo paso) va justo
//! detras de las `alto` filas del Y (`pData + RowPitch * Height`, lo mismo
//! que hace FFmpeg en `hwcontext_d3d11`). El codificador lo quiere sin
//! relleno (`MF_MT_DEFAULT_STRIDE` = ancho). Copiar con el paso equivocado,
//! o poner el UV donde no es, da la imagen inclinada o el color corrido, y
//! lo que quede sin escribir en el buffer son ceros: verde.

/// Lo que hay que poder leer del mapeo de un NV12 de `ancho`x`alto` con
/// filas de `paso` bytes: hasta el ultimo byte util de la ultima fila del
/// UV (el relleno de esa ultima fila puede no estar).
pub fn bytes_mapeados(paso: usize, ancho: usize, alto: usize) -> usize {
    let filas = alto + alto / 2;
    if filas == 0 {
        return 0;
    }
    paso * (filas - 1) + ancho
}

/// Lo que ocupa el NV12 sin relleno: el Y entero y el UV a media altura.
pub fn bytes_sin_relleno(ancho: usize, alto: usize) -> usize {
    ancho * alto + ancho * (alto / 2)
}

/// **Copia el NV12 de `origen`** (filas de `paso` bytes, el UV detras de
/// las `alto` filas del Y) **a `destino` sin relleno**. Devuelve `false`, sin
/// tocar nada, si las medidas no cuadran (paso menor que el ancho, lados
/// impares o vacios, o algun lado corto): mejor saltar el fotograma que
/// leer fuera o dejar parte del buffer sin escribir.
pub fn quitar_relleno(
    origen: &[u8],
    paso: usize,
    ancho: usize,
    alto: usize,
    destino: &mut [u8],
) -> bool {
    let vale = ancho > 0
        && alto > 0
        && ancho % 2 == 0
        && alto % 2 == 0
        && paso >= ancho
        && origen.len() >= bytes_mapeados(paso, ancho, alto)
        && destino.len() >= bytes_sin_relleno(ancho, alto);
    if !vale {
        return false;
    }
    for fila in 0..alto + alto / 2 {
        let o = fila * paso;
        let d = fila * ancho;
        destino[d..d + ancho].copy_from_slice(&origen[o..o + ancho]);
    }
    true
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un NV12 inventado de `ancho`x`alto` como lo da la GPU: cada fila
    /// util con su valor y el relleno de fila a cero.
    fn mapeado(paso: usize, ancho: usize, alto: usize) -> Vec<u8> {
        let mut m = vec![0u8; paso * (alto + alto / 2)];
        for fila in 0..alto {
            for x in 0..ancho {
                // Luz de estudio (16-235), distinta en cada fila.
                m[fila * paso + x] = 16 + (fila % 200) as u8;
            }
        }
        for fila in 0..alto / 2 {
            for x in 0..ancho {
                // Gris: U y V en 128.
                m[(alto + fila) * paso + x] = 128;
            }
        }
        m
    }

    #[test]
    fn un_nv12_con_relleno_de_fila_sale_sin_relleno_y_sin_verde() {
        // 1366x768: el ancho de un portatil normal, con el paso alineado a
        // 64 (lo tipico) y a 256 (hay controladores que lo hacen).
        for paso in [1408, 1536] {
            let (w, h) = (1366, 768);
            let m = mapeado(paso, w, h);
            let mut d = vec![0u8; bytes_sin_relleno(w, h)];
            assert!(quitar_relleno(&m, paso, w, h, &mut d));
            // Ni un cero: ningun byte se quedo sin escribir ni se copio
            // relleno (ceros en NV12 = verde).
            assert!(d.iter().all(|&b| b != 0), "paso {paso}");
            // Cada fila del Y en su sitio (sin inclinarse) y el UV detras.
            for fila in [0, 1, 199, 767] {
                assert!(
                    d[fila * w..(fila + 1) * w]
                        .iter()
                        .all(|&b| b == 16 + (fila % 200) as u8)
                );
            }
            assert!(d[w * h..].iter().all(|&b| b == 128));
        }
    }

    #[test]
    fn sin_relleno_es_una_copia_tal_cual() {
        let m = mapeado(8, 8, 4);
        let mut d = vec![0u8; bytes_sin_relleno(8, 4)];
        assert!(quitar_relleno(&m, 8, 8, 4, &mut d));
        assert_eq!(d, m);
    }

    #[test]
    fn no_hace_falta_el_relleno_de_la_ultima_fila() {
        let (paso, w, h) = (64, 10, 4);
        let mut m = mapeado(paso, w, h);
        m.truncate(bytes_mapeados(paso, w, h));
        let mut d = vec![0u8; bytes_sin_relleno(w, h)];
        assert!(quitar_relleno(&m, paso, w, h, &mut d));
        assert!(d.iter().all(|&b| b != 0));
    }

    #[test]
    fn unas_medidas_que_no_cuadran_no_tocan_nada() {
        let m = mapeado(16, 8, 4);
        let mut d = vec![7u8; bytes_sin_relleno(8, 4)];
        // Caso negativo: paso menor que el ancho, lados impares, origen o
        // destino cortos.
        assert!(!quitar_relleno(&m, 6, 8, 4, &mut d));
        assert!(!quitar_relleno(&m, 16, 7, 4, &mut d));
        assert!(!quitar_relleno(&m, 16, 8, 3, &mut d));
        assert!(!quitar_relleno(&m[..20], 16, 8, 4, &mut d));
        assert!(!quitar_relleno(&m, 16, 8, 4, &mut d[..10]));
        assert!(!quitar_relleno(&m, 16, 0, 0, &mut d));
        assert!(d.iter().all(|&b| b == 7));
    }
}
