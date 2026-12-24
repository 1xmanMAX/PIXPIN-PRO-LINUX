//! **Los triangulos de un modelo metido en el croquis**, como los guarda
//! Android (`Malla3D.kt`): `croquis3d/modelos/m-<hora>.malla`, un fichero
//! aparte que el croquis nombra por su ruta y que viaja con el. En metros y
//! con la Z arriba; enteros y decimales van en big-endian (`DataOutputStream`).

/// `PXM3`.
const MAGICO: u32 = 0x5058_4D33;
/// El color de un triangulo que no trae ninguno.
const SIN_COLOR: u32 = 0xFFBD_BDBD;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Malla {
    /// `x, y, z` seguidos.
    pub vertices: Vec<f32>,
    /// Tres indices de vertice por triangulo.
    pub triangulos: Vec<u32>,
    /// Un ARGB por triangulo.
    pub colores: Vec<u32>,
    /// Que triangulos son de que elemento, en tramos seguidos.
    pub piezas: Vec<Pieza>,
    pintada: Pintada,
}

/// Lo que se pinta de ella, hecho la primera vez que se pide. No cuenta al
/// comparar dos mallas ni se copia con ellas.
#[derive(Debug, Default)]
struct Pintada(std::sync::OnceLock<crate::modelo3d::Modelo3d>);

impl Clone for Pintada {
    fn clone(&self) -> Pintada {
        Pintada::default()
    }
}

impl PartialEq for Pintada {
    fn eq(&self, _: &Pintada) -> bool {
        true
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pieza {
    pub nombre: String,
    pub tipo: String,
    pub desde: u32,
    pub hasta: u32,
}

struct Lector<'a>(&'a [u8]);

impl<'a> Lector<'a> {
    fn tomar(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_be_bytes(self.tomar(4)?.try_into().ok()?))
    }
    fn lista(&mut self, n: u32) -> Option<impl Iterator<Item = [u8; 4]> + use<'a>> {
        let b = self.tomar((n as usize).checked_mul(4)?)?;
        Some(b.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]))
    }
    /// `readUTF`: el largo en dos bytes y el UTF-8 de Java. Sus dos rarezas
    /// (el cero en dos bytes y los emojis en dos mitades) salen como `?`.
    fn texto(&mut self) -> Option<String> {
        let n = u16::from_be_bytes(self.tomar(2)?.try_into().ok()?);
        Some(String::from_utf8_lossy(self.tomar(usize::from(n))?).into_owned())
    }
}

impl Malla {
    /// Con sus normales y sus aristas, en sus metros.
    pub(super) fn pintada(&self) -> &crate::modelo3d::Modelo3d {
        self.pintada
            .0
            .get_or_init(|| super::modelo::para_pintar(self))
    }

    pub fn cuantos(&self) -> usize {
        self.triangulos.len() / 3
    }

    pub fn color(&self, triangulo: usize) -> u32 {
        self.colores.get(triangulo).copied().unwrap_or(SIN_COLOR)
    }

    /// `None` si no es una malla, esta cortada o senala vertices que no hay.
    pub fn leer(bytes: &[u8]) -> Option<Malla> {
        let mut r = Lector(bytes);
        if r.u32()? != MAGICO {
            return None;
        }
        r.u32()?;
        let (nv, nt, nc, np) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?);
        let vertices: Vec<f32> = r.lista(nv)?.map(f32::from_be_bytes).collect();
        let triangulos: Vec<u32> = r.lista(nt)?.map(u32::from_be_bytes).collect();
        let colores = r.lista(nc)?.map(u32::from_be_bytes).collect();
        let hay = vertices.len() / 3;
        if triangulos.iter().any(|i| *i as usize >= hay) {
            return None;
        }
        // Cada pieza ocupa por lo menos doce bytes: un numero disparatado no
        // reserva memoria.
        let mut piezas = Vec::with_capacity((np as usize).min(r.0.len() / 12));
        for _ in 0..np {
            piezas.push(Pieza {
                nombre: r.texto()?,
                tipo: r.texto()?,
                desde: r.u32()?,
                hasta: r.u32()?,
            });
        }
        Some(Malla {
            vertices,
            triangulos,
            colores,
            piezas,
            pintada: Pintada::default(),
        })
    }

    /// Como la escribe Android.
    pub fn escribir(&self) -> Vec<u8> {
        let n = self.vertices.len() + self.triangulos.len() + self.colores.len();
        let mut b = Vec::with_capacity(24 + n * 4 + self.piezas.len() * 40);
        for x in [
            MAGICO,
            1,
            self.vertices.len() as u32,
            self.triangulos.len() as u32,
            self.colores.len() as u32,
            self.piezas.len() as u32,
        ] {
            b.extend(x.to_be_bytes());
        }
        for v in &self.vertices {
            b.extend(v.to_be_bytes());
        }
        for v in self.triangulos.iter().chain(&self.colores) {
            b.extend(v.to_be_bytes());
        }
        for p in &self.piezas {
            // Los topes de Android; y fuera del plano basico, que en el
            // UTF-8 de Java se escribe de otra manera.
            for (t, tope) in [(&p.nombre, 200), (&p.tipo, 80)] {
                let t: String = t
                    .chars()
                    .filter(|c| *c != '\0' && (*c as u32) < 0x1_0000)
                    .take(tope)
                    .collect();
                b.extend((t.len() as u16).to_be_bytes());
                b.extend(t.as_bytes());
            }
            b.extend(p.desde.to_be_bytes());
            b.extend(p.hasta.to_be_bytes());
        }
        b
    }

    /// `minX, minY, minZ, maxX, maxY, maxZ`; ceros si no hay nada.
    pub fn caja(&self) -> [f64; 6] {
        if self.vertices.len() < 3 {
            return [0.0; 6];
        }
        let (mut a, mut b) = ([f32::MAX; 3], [f32::MIN; 3]);
        for v in self.vertices.chunks_exact(3) {
            for k in 0..3 {
                a[k] = a[k].min(v[k]);
                b[k] = b[k].max(v[k]);
            }
        }
        [a[0], a[1], a[2], b[0], b[1], b[2]].map(f64::from)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_malla_de_android_se_lee_y_se_escribe_igual() {
        let oro = include_bytes!("oro/modelo.malla");
        let m = Malla::leer(oro).unwrap();
        assert_eq!((m.cuantos(), m.piezas.len()), (24, 2));
        assert_eq!(m.piezas[0].nombre, "Losa ñ");
        assert_eq!(m.piezas[1].tipo, "IFCWALL");
        assert_eq!(m.color(0), 0xFFB0_A090);
        assert_eq!(m.caja().map(|x| x as f32), [0.0, 0.0, 0.0, 8.5, 6.25, 3.1]);
        assert_eq!(m.escribir(), oro);
    }

    #[test]
    fn lo_cortado_o_roto_no_se_lee() {
        let oro = include_bytes!("oro/modelo.malla");
        for n in 0..oro.len() {
            assert!(Malla::leer(&oro[..n]).is_none(), "{n}");
        }
        let mut b = oro.to_vec();
        b[0] = 0;
        assert!(Malla::leer(&b).is_none());
        // Un indice fuera, y unas cuentas imposibles.
        let mut m = Malla::leer(oro).unwrap();
        m.triangulos[0] = 9999;
        assert!(Malla::leer(&m.escribir()).is_none());
        let mut b = oro.to_vec();
        b[8..12].fill(0xff);
        assert!(Malla::leer(&b).is_none());
        assert_eq!(Malla::default().caja(), [0.0; 6]);
    }
}
