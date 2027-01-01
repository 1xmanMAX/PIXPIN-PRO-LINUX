//! **Los núcleos rápidos del teléfono**: los pasos del modelo esperan al hilo más lento, así que mezclar núcleos grandes y
//! pequeños va peor que usar solo los grandes (lo recomienda y mide TinyASR en `include/tinyasr.h`).

/// Deja **este hilo** (y los que abra) en los núcleos rápidos y dice cuántos son (0: no se sabe, no se toca nada).
#[cfg(any(target_os = "android", target_os = "linux"))]
pub fn fijar() -> usize {
    unsafe extern "C" {
        fn sched_setaffinity(pid: i32, largo: usize, mascara: *const u64) -> i32;
    }
    let cap: Vec<u32> = (0..64)
        .map_while(|n| std::fs::read_to_string(format!("/sys/devices/system/cpu/cpu{n}/cpu_capacity")).ok())
        .map(|s| s.trim().parse().unwrap_or(0))
        .collect();
    let (mascara, cuantos) = rapidos(&cap);
    if cuantos == 0 || cuantos == cap.len() {
        return cuantos;
    }
    // SAFETY: la máscara son 8 bytes vivos durante la llamada; 0 es el hilo que llama.
    if unsafe { sched_setaffinity(0, 8, &mascara) } == 0 { cuantos } else { 0 }
}

#[cfg(not(any(target_os = "android", target_os = "linux")))]
pub fn fijar() -> usize {
    0
}

/// Los que llegan al 90 % del más rápido. Con uno solo (un núcleo «prime»), también los del grupo siguiente no: con uno basta
/// para una frase y los demás quedan para el resto de la app.
fn rapidos(cap: &[u32]) -> (u64, usize) {
    let max = cap.iter().copied().max().unwrap_or(0);
    if max == 0 {
        return (0, 0);
    }
    cap.iter().enumerate().filter(|(_, c)| **c * 10 >= max * 9).fold((0, 0), |(m, n), (i, _)| (m | 1 << i, n + 1))
}

#[cfg(test)]
mod tests {
    #[test]
    fn solo_los_grandes() {
        assert_eq!(super::rapidos(&[250, 250, 800, 800, 1024, 1024]), (0b110000, 2));
        assert_eq!(super::rapidos(&[1024; 4]), (0b1111, 4));
        assert_eq!(super::rapidos(&[0, 0]), (0, 0));
        assert_eq!(super::rapidos(&[]), (0, 0));
    }
}
