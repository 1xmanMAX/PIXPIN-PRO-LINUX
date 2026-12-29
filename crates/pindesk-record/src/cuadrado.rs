//! **El fotograma cuadrado de un mensaje de video corto** (27-dic-2026,
//! Android `ComprimirVideoCorto`): el cuadrado del centro de lo que ve la
//! camara, a su medida, con la de delante como en el espejo. Y dar la vuelta a
//! un fotograma que viene con marca de giro. Todo puro.

/// **El cuadrado del centro** de una imagen RGBA de `ancho` x `alto`, a
/// `lado` x `lado`, del derecho o como en el espejo. Bilineal, promediando de
/// dos en dos si se encoge mucho. Vacio si la imagen no cuadra.
pub fn cuadrar(rgba: &[u8], ancho: u32, alto: u32, lado: u32, espejo: bool) -> Vec<u8> {
    let (w, h, l) = (ancho as usize, alto as usize, lado as usize);
    if w == 0 || h == 0 || l == 0 || rgba.len() < w * h * 4 {
        return Vec::new();
    }
    let corto = w.min(h);
    let (x0, y0) = ((w - corto) / 2, (h - corto) / 2);
    // A su medida (lo normal desde que viajan a 1080): se copia, que
    // promediar un millon de pixeles por fotograma se nota.
    if corto == l {
        let mut v = Vec::with_capacity(l * l * 4);
        for y in y0..y0 + l {
            let fila = &rgba[(y * w + x0) * 4..(y * w + x0 + l) * 4];
            if espejo {
                fila.chunks_exact(4)
                    .rev()
                    .for_each(|p| v.extend_from_slice(p));
            } else {
                v.extend_from_slice(fila);
            }
        }
        return v;
    }
    // Donde cae cada pixel de salida, en 1/256 de pixel de entrada.
    let sitios: Vec<(usize, usize, u32)> = (0..l)
        .map(|k| {
            let s =
                ((k as f32 + 0.5) * corto as f32 / l as f32 - 0.5).clamp(0.0, (corto - 1) as f32);
            let i = s as usize;
            (i, (i + 1).min(corto - 1), ((s - i as f32) * 256.0) as u32)
        })
        .collect();
    let mut v = Vec::with_capacity(l * l * 4);
    for (a, b, fy) in &sitios {
        let (fila_a, fila_b) = ((y0 + a) * w, (y0 + b) * w);
        for k in 0..l {
            let (i, j, fx) = sitios[if espejo { l - 1 - k } else { k }];
            let en = |fila: usize, x: usize, c: usize| u32::from(rgba[(fila + x0 + x) * 4 + c]);
            for c in 0..4 {
                let arriba = en(fila_a, i, c) * (256 - fx) + en(fila_a, j, c) * fx;
                let abajo = en(fila_b, i, c) * (256 - fx) + en(fila_b, j, c) * fx;
                v.push(((arriba * (256 - fy) + abajo * fy + (1 << 15)) >> 16) as u8);
            }
        }
    }
    v
}

/// De RGBA a BGRA, que es lo que toma el codificador (o al reves).
pub fn cambiar_rojo_y_azul(pixeles: &mut [u8]) {
    for p in pixeles.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
}

/// **Una imagen de cuatro bytes por pixel, girada** `grados` (90, 180 o 270) a
/// la derecha. Con otro giro, tal cual. Devuelve sus medidas nuevas.
pub fn girar(pixeles: Vec<u8>, ancho: u32, alto: u32, grados: u32) -> (Vec<u8>, u32, u32) {
    let (w, h) = (ancho as usize, alto as usize);
    if !matches!(grados, 90 | 180 | 270) || pixeles.len() < w * h * 4 {
        return (pixeles, ancho, alto);
    }
    let (nw, nh) = if grados == 180 { (w, h) } else { (h, w) };
    let mut v = Vec::with_capacity(w * h * 4);
    for y in 0..nh {
        for x in 0..nw {
            let (sx, sy) = match grados {
                90 => (y, h - 1 - x),
                180 => (w - 1 - x, h - 1 - y),
                _ => (w - 1 - y, x),
            };
            let k = (sy * w + sx) * 4;
            v.extend_from_slice(&pixeles[k..k + 4]);
        }
    }
    (v, nw as u32, nh as u32)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una imagen con la columna en el rojo y la fila en el verde.
    fn regla(w: u32, h: u32) -> Vec<u8> {
        (0..w * h)
            .flat_map(|k| [(k % w) as u8, (k / w) as u8, 7, 255])
            .collect()
    }

    #[test]
    fn a_su_medida_se_copia_el_centro_del_derecho_o_en_espejo() {
        // 4 x 2: cada pixel lleva su columna y su fila.
        let img: Vec<u8> = (0..2u8)
            .flat_map(|y| (0..4u8).flat_map(move |x| [x, y, 7, 255]))
            .collect();
        let col = |v: &[u8]| v.chunks(4).map(|p| (p[0], p[1])).collect::<Vec<_>>();
        assert_eq!(
            col(&cuadrar(&img, 4, 2, 2, false)),
            [(1, 0), (2, 0), (1, 1), (2, 1)]
        );
        assert_eq!(
            col(&cuadrar(&img, 4, 2, 2, true)),
            [(2, 0), (1, 0), (2, 1), (1, 1)]
        );
    }

    #[test]
    fn sale_el_cuadrado_del_centro_y_en_el_espejo_al_reves() {
        let v = cuadrar(&regla(8, 4), 8, 4, 4, false);
        assert_eq!(v.len(), 4 * 4 * 4);
        assert_eq!(&v[..4], &[2, 0, 7, 255], "se quitan dos columnas por lado");
        assert_eq!(&v[60..], &[5, 3, 7, 255]);
        let espejo = cuadrar(&regla(8, 4), 8, 4, 4, true);
        assert_eq!(&espejo[..4], &[5, 0, 7, 255]);
        let alta = cuadrar(&regla(4, 8), 4, 8, 4, false);
        assert_eq!(&alta[..4], &[0, 2, 7, 255]);
        assert_eq!(
            cuadrar(&regla(100, 60), 100, 60, 480, false).len(),
            480 * 480 * 4
        );
        assert!(cuadrar(&[0; 8], 8, 4, 4, false).is_empty());
    }

    #[test]
    fn girar_lleva_cada_esquina_a_su_sitio() {
        let v = regla(3, 2);
        let (g, w, h) = girar(v.clone(), 3, 2, 90);
        assert_eq!((w, h), (2, 3));
        assert_eq!(&g[..2], &[0, 1], "la de abajo a la izquierda, arriba");
        let (g, _, _) = girar(v.clone(), 3, 2, 180);
        assert_eq!(&g[..2], &[2, 1]);
        let (g, w, _) = girar(v.clone(), 3, 2, 270);
        assert_eq!((w, &g[..2]), (2, &[2u8, 0][..]));
        assert_eq!(girar(v.clone(), 3, 2, 0).0, v);
        // Cuatro cuartos de vuelta lo dejan como estaba.
        let mut t = (v.clone(), 3, 2);
        for _ in 0..4 {
            t = girar(t.0, t.1, t.2, 90);
        }
        assert_eq!(t, (v, 3, 2));
    }
}
