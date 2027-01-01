//! **Un audio mas ligero para la pagina web** (Android `AudioLigero`): cuanto
//! se aprieta y pasar la voz a otro muestreo. Puro; codificar es de
//! `sistema`.

/// Con que calidad va el audio dentro de una pagina web. Las claves son las
/// de Android (`audio:<clave>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Calidad {
    #[default]
    Original,
    Ligero,
    Ultraligero,
    Sin,
}

impl Calidad {
    pub const TODAS: [Calidad; 4] = [
        Calidad::Original,
        Calidad::Ligero,
        Calidad::Ultraligero,
        Calidad::Sin,
    ];

    pub fn clave(self) -> &'static str {
        match self {
            Calidad::Original => "original",
            Calidad::Ligero => "ligero",
            Calidad::Ultraligero => "ultraligero",
            Calidad::Sin => "sin",
        }
    }

    pub fn de(clave: &str) -> Option<Calidad> {
        Calidad::TODAS.into_iter().find(|c| c.clave() == clave)
    }

    /// Los bits por segundo que se piden; `None`, no se vuelve a codificar.
    pub fn bits(self) -> Option<u32> {
        match self {
            Calidad::Ligero => Some(32_000),
            Calidad::Ultraligero => Some(12_000),
            Calidad::Original | Calidad::Sin => None,
        }
    }
}

/// `pcm` (mono) de `de` hercios a `a`, en linea recta entre muestras: para
/// voz ya filtrada a 16 kHz sobra.
pub fn a_hercios(pcm: &[i16], de: u32, a: u32) -> Vec<i16> {
    if de == a || pcm.is_empty() || de == 0 || a == 0 {
        return pcm.to_vec();
    }
    let n = (pcm.len() as u64 * u64::from(a) / u64::from(de)) as usize;
    (0..n)
        .map(|i| {
            let x = i as f64 * f64::from(de) / f64::from(a);
            let k = x as usize;
            let (p, q) = (pcm[k.min(pcm.len() - 1)], pcm[(k + 1).min(pcm.len() - 1)]);
            (f64::from(p) + (f64::from(q) - f64::from(p)) * x.fract()).round() as i16
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cambia_de_muestreo_sin_cambiar_lo_que_dura() {
        let pcm: Vec<i16> = (0..16_000).map(|i| (i % 100) as i16 * 100).collect();
        assert_eq!(a_hercios(&pcm, 16_000, 48_000).len(), 48_000);
        assert_eq!(a_hercios(&[0, 100], 16_000, 32_000), [0, 50, 100, 100]);
        assert_eq!(a_hercios(&pcm, 16_000, 16_000), pcm);
        // Caso negativo: sin sonido no revienta.
        assert!(a_hercios(&[], 16_000, 48_000).is_empty());
    }

    #[test]
    fn las_claves_son_las_de_android() {
        for c in Calidad::TODAS {
            assert_eq!(Calidad::de(c.clave()), Some(c));
        }
        assert_eq!(Calidad::de("otra"), None);
        assert!(Calidad::Original.bits().is_none() && Calidad::Sin.bits().is_none());
    }
}
