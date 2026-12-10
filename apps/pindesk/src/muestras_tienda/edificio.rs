//! **Un edificio creible, hecho aqui** (IFC4, metros): la «Obra Miraflores»,
//! cinco pisos de concreto con sus losas, columnas, vigas, muros de
//! fachada con ventanas, balcones con baranda, la caja de la escalera con
//! sus peldanos, el parapeto de la azotea y la caseta. Cada pieza es una
//! caja extruida (`IfcExtrudedAreaSolid` de un rectangulo) colocada en su
//! piso, como lo exportaria cualquier programa de BIM. Para la captura de la
//! Store del visor 3D: sin binarios en el repositorio y leido por el mismo
//! camino que un IFC de verdad.
//!
//! Solo usa `std`: se puede comprobar fuera de la app con `lector-ifc`.

/// Los pisos, el alto de cada uno y la planta (metros).
pub(crate) const PISOS: usize = 5;
const ALTO_PISO: f64 = 3.2;
const LOSA: f64 = 0.2;
const EJES_X: [f64; 4] = [0.0, 6.0, 12.0, 18.0];
const EJES_Y: [f64; 3] = [0.0, 6.0, 12.0];
/// El vuelo de los balcones de la fachada sur.
const BALCON: f64 = 1.4;

/// El nombre de la columna del cruce de ejes `i` (1-4) y `j` (A-C) en el
/// piso `p` (1-5): asi la encuentra la muestra para elegirla.
pub(crate) fn nombre_columna(i: usize, j: usize, p: usize) -> String {
    format!("Columna C-{}{} · Piso {p}", ["A", "B", "C"][j], i + 1)
}

struct Ifc {
    lineas: Vec<String>,
    siguiente: u32,
    /// El contexto, la colocacion del mundo y la direccion Z.
    contexto: u32,
    eje_z: u32,
    mundo: u32,
}

impl Ifc {
    fn poner(&mut self, entidad: String) -> u32 {
        let id = self.siguiente;
        self.siguiente += 1;
        self.lineas.push(format!("#{id}={};", step(&entidad)));
        id
    }

    /// Un GlobalId valido (22 caracteres del alfabeto de IFC), distinto
    /// para cada id.
    fn guid(&self) -> String {
        const ALFABETO: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";
        let mut n = u64::from(self.siguiente).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let mut s = String::from("3Pd");
        for _ in 0..19 {
            s.push(char::from(ALFABETO[(n % 64) as usize]));
            n /= 64;
            if n == 0 {
                n = u64::from(self.siguiente) + 7;
            }
        }
        s
    }

    /// **Una caja**: un rectangulo en planta `[x0, y0]-[x1, y1]` extruido de
    /// `z0` a `z1`, de la clase `clase` (sus argumentos despues de la forma:
    /// `resto`), colocada respecto al piso `piso`.
    #[allow(clippy::too_many_arguments)]
    fn caja(
        &mut self,
        clase: &str,
        nombre: &str,
        piso: u32,
        a: [f64; 2],
        b: [f64; 2],
        z0: f64,
        z1: f64,
        resto: &str,
    ) -> u32 {
        let (x0, x1) = (a[0].min(b[0]), a[0].max(b[0]));
        let (y0, y1) = (a[1].min(b[1]), a[1].max(b[1]));
        let p = self.poner(format!("IFCCARTESIANPOINT(({x0:.3},{y0:.3},{z0:.3}))"));
        let ejes = self.poner(format!("IFCAXIS2PLACEMENT3D(#{p},$,$)"));
        let lugar = self.poner(format!("IFCLOCALPLACEMENT(#{piso},#{ejes})"));
        let c = self.poner(format!(
            "IFCCARTESIANPOINT(({:.3},{:.3}))",
            (x1 - x0) / 2.0,
            (y1 - y0) / 2.0
        ));
        let c2 = self.poner(format!("IFCAXIS2PLACEMENT2D(#{c},$)"));
        let perfil = self.poner(format!(
            "IFCRECTANGLEPROFILEDEF(.AREA.,$,#{c2},{:.3},{:.3})",
            x1 - x0,
            y1 - y0
        ));
        let solido = self.poner(format!(
            "IFCEXTRUDEDAREASOLID(#{perfil},#{},#{},{:.3})",
            self.mundo,
            self.eje_z,
            z1 - z0
        ));
        let rep = self.poner(format!(
            "IFCSHAPEREPRESENTATION(#{},'Body','SweptSolid',(#{solido}))",
            self.contexto
        ));
        let forma = self.poner(format!("IFCPRODUCTDEFINITIONSHAPE($,$,(#{rep}))"));
        let g = self.guid();
        self.poner(format!(
            "{clase}('{g}',$,'{nombre}',$,$,#{lugar},#{forma},$,{resto})"
        ))
    }

    /// Un muro con huecos (`(desde, ancho, antepecho, alto)` a lo largo) y
    /// su ventana en cada uno. Devuelve lo que va en el piso.
    #[allow(clippy::too_many_arguments)]
    fn muro_con_ventanas(
        &mut self,
        nombre: &str,
        piso: u32,
        a: [f64; 2],
        b: [f64; 2],
        grosor: f64,
        z0: f64,
        z1: f64,
        huecos: &[(f64, f64, f64, f64)],
    ) -> Vec<u32> {
        let horizontal = (b[1] - a[1]).abs() < 1e-9;
        let g = grosor / 2.0;
        let (p, q) = if horizontal {
            ([a[0], a[1] - g], [b[0], b[1] + g])
        } else {
            ([a[0] - g, a[1]], [b[0] + g, b[1]])
        };
        let muro = self.caja("IFCWALL", nombre, piso, p, q, z0, z1, ".STANDARD.");
        let mut en_piso = vec![muro];
        for (k, (desde, ancho, antepecho, alto)) in huecos.iter().enumerate() {
            let (s0, s1) = (desde, desde + ancho);
            let rect = |h: f64| -> ([f64; 2], [f64; 2]) {
                if horizontal {
                    ([a[0] + s0, a[1] - h], [a[0] + s1, a[1] + h])
                } else {
                    ([a[0] - h, a[1] + s0], [a[0] + h, a[1] + s1])
                }
            };
            let (zh0, zh1) = (z0 + antepecho, z0 + antepecho + alto);
            let (hp, hq) = rect(g + 0.05);
            let hueco = self.caja(
                "IFCOPENINGELEMENT",
                &format!("Hueco {}", k + 1),
                piso,
                hp,
                hq,
                zh0,
                zh1,
                ".OPENING.",
            );
            let gv = self.guid();
            self.poner(format!("IFCRELVOIDSELEMENT('{gv}',$,$,$,#{muro},#{hueco})"));
            let (vp, vq) = rect(0.03);
            let ventana = self.caja(
                "IFCWINDOW",
                &format!("{nombre} · ventana {}", k + 1),
                piso,
                vp,
                vq,
                zh0,
                zh1,
                &format!("{alto:.2},{ancho:.2},.WINDOW.,.SINGLE_PANEL.,$"),
            );
            let gf = self.guid();
            self.poner(format!(
                "IFCRELFILLSELEMENT('{gf}',$,$,$,#{hueco},#{ventana})"
            ));
            en_piso.push(ventana);
        }
        en_piso
    }
}

/// Un texto en STEP: solo ASCII; lo demas, con `\X2\` (UTF-16 en hex).
fn step(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for c in t.chars() {
        if c.is_ascii() {
            s.push(c);
        } else {
            let mut u = [0u16; 2];
            s.push_str("\\X2\\");
            for x in c.encode_utf16(&mut u) {
                s.push_str(&format!("{x:04X}"));
            }
            s.push_str("\\X0\\");
        }
    }
    s
}

/// **El IFC**, en texto (STEP, ASCII).
pub(crate) fn ifc() -> String {
    let mut f = Ifc {
        lineas: Vec::new(),
        siguiente: 1,
        contexto: 0,
        eje_z: 0,
        mundo: 0,
    };
    let origen = f.poner("IFCCARTESIANPOINT((0.,0.,0.))".into());
    f.eje_z = f.poner("IFCDIRECTION((0.,0.,1.))".into());
    let eje_x = f.poner("IFCDIRECTION((1.,0.,0.))".into());
    f.mundo = f.poner(format!(
        "IFCAXIS2PLACEMENT3D(#{origen},#{},#{eje_x})",
        f.eje_z
    ));
    f.contexto = f.poner(format!(
        "IFCGEOMETRICREPRESENTATIONCONTEXT($,'Model',3,1.E-05,#{},$)",
        f.mundo
    ));
    let metro = f.poner("IFCSIUNIT(*,.LENGTHUNIT.,$,.METRE.)".into());
    let unidades = f.poner(format!("IFCUNITASSIGNMENT((#{metro}))"));
    let g = f.guid();
    let proyecto = f.poner(format!(
        "IFCPROJECT('{g}',$,'Obra Miraflores',$,$,$,$,(#{}),#{unidades})",
        f.contexto
    ));
    let lugar_sitio = f.poner(format!("IFCLOCALPLACEMENT($,#{})", f.mundo));
    let g = f.guid();
    let sitio = f.poner(format!(
        "IFCSITE('{g}',$,'Miraflores',$,$,#{lugar_sitio},$,$,.ELEMENT.,$,$,$,$,$)"
    ));
    let lugar_edificio = f.poner(format!("IFCLOCALPLACEMENT(#{lugar_sitio},#{})", f.mundo));
    let g = f.guid();
    let edificio = f.poner(format!(
        "IFCBUILDING('{g}',$,'Edificio Miraflores',$,$,#{lugar_edificio},$,$,.ELEMENT.,$,$,$)"
    ));
    for (de, a) in [(proyecto, sitio), (sitio, edificio)] {
        let g = f.guid();
        f.poner(format!("IFCRELAGGREGATES('{g}',$,$,$,#{de},(#{a}))"));
    }

    let (x_max, y_max) = (EJES_X[3], EJES_Y[2]);
    let mut pisos = Vec::new();
    for p in 0..=PISOS {
        let z = p as f64 * ALTO_PISO;
        let pt = f.poner(format!("IFCCARTESIANPOINT((0.,0.,{z:.3}))"));
        let ejes = f.poner(format!("IFCAXIS2PLACEMENT3D(#{pt},$,$)"));
        let lugar = f.poner(format!("IFCLOCALPLACEMENT(#{lugar_edificio},#{ejes})"));
        let nombre = if p == PISOS {
            "Azotea".to_string()
        } else {
            format!("Piso {}", p + 1)
        };
        let g = f.guid();
        let piso = f.poner(format!(
            "IFCBUILDINGSTOREY('{g}',$,'{nombre}',$,$,#{lugar},$,$,.ELEMENT.,{z:.3})"
        ));
        let mut dentro: Vec<u32> = Vec::new();
        // La losa (con el balcon al sur, menos en la planta baja).
        let sur = if p == 0 { -0.2 } else { -BALCON };
        dentro.push(f.caja(
            "IFCSLAB",
            &format!("Losa · {nombre}"),
            lugar,
            [-0.2, sur],
            [x_max + 0.2, y_max + 0.2],
            0.0,
            LOSA,
            if p == PISOS { ".ROOF." } else { ".FLOOR." },
        ));
        if p == PISOS {
            // La azotea: parapeto y la caseta de la escalera.
            for (a, b) in [
                ([-0.2, -0.2], [x_max + 0.2, -0.05]),
                ([-0.2, y_max + 0.05], [x_max + 0.2, y_max + 0.2]),
                ([-0.2, -0.05], [-0.05, y_max + 0.05]),
                ([x_max + 0.05, -0.05], [x_max + 0.2, y_max + 0.05]),
            ] {
                dentro.push(f.caja(
                    "IFCWALL",
                    "Parapeto",
                    lugar,
                    a,
                    b,
                    LOSA,
                    LOSA + 1.0,
                    ".PARAPET.",
                ));
            }
            for (a, b) in caja_de_escalera() {
                dentro.push(f.caja(
                    "IFCWALL",
                    "Caseta",
                    lugar,
                    a,
                    b,
                    LOSA,
                    LOSA + 2.6,
                    ".SHEAR.",
                ));
            }
            dentro.push(f.caja(
                "IFCSLAB",
                "Techo de la caseta",
                lugar,
                [6.9, 3.9],
                [11.1, 8.1],
                LOSA + 2.6,
                LOSA + 2.8,
                ".ROOF.",
            ));
        } else {
            let arriba = ALTO_PISO;
            // Columnas en cada cruce de ejes.
            for (i, x) in EJES_X.iter().enumerate() {
                for (j, y) in EJES_Y.iter().enumerate() {
                    dentro.push(f.caja(
                        "IFCCOLUMN",
                        &nombre_columna(i, j, p + 1),
                        lugar,
                        [x - 0.25, y - 0.25],
                        [x + 0.25, y + 0.25],
                        LOSA,
                        arriba,
                        ".COLUMN.",
                    ));
                }
            }
            // Vigas en los ejes, bajo la losa de arriba.
            for y in EJES_Y {
                for par in EJES_X.windows(2) {
                    dentro.push(f.caja(
                        "IFCBEAM",
                        "Viga",
                        lugar,
                        [par[0] + 0.25, y - 0.15],
                        [par[1] - 0.25, y + 0.15],
                        arriba - 0.55,
                        arriba,
                        ".BEAM.",
                    ));
                }
            }
            for x in EJES_X {
                for par in EJES_Y.windows(2) {
                    dentro.push(f.caja(
                        "IFCBEAM",
                        "Viga",
                        lugar,
                        [x - 0.15, par[0] + 0.25],
                        [x + 0.15, par[1] - 0.25],
                        arriba - 0.55,
                        arriba,
                        ".BEAM.",
                    ));
                }
            }
            // Fachadas: entre columnas, con ventanas (la planta baja, de
            // vidrio casi entero: locales).
            let (antepecho, alto) = if p == 0 { (0.1, 2.3) } else { (0.9, 1.6) };
            let z1 = arriba - 0.55;
            for (k, y) in [0.0, y_max].into_iter().enumerate() {
                for par in EJES_X.windows(2) {
                    let largo = par[1] - par[0] - 0.5;
                    let huecos = [
                        (0.6, largo / 2.0 - 1.0, antepecho, alto),
                        (largo / 2.0 + 0.4, largo / 2.0 - 1.0, antepecho, alto),
                    ];
                    dentro.extend(f.muro_con_ventanas(
                        if k == 0 {
                            "Fachada sur"
                        } else {
                            "Fachada norte"
                        },
                        lugar,
                        [par[0] + 0.25, y],
                        [par[1] - 0.25, y],
                        0.2,
                        LOSA,
                        z1,
                        &huecos,
                    ));
                }
            }
            for (k, x) in [0.0, x_max].into_iter().enumerate() {
                for par in EJES_Y.windows(2) {
                    let largo = par[1] - par[0] - 0.5;
                    dentro.extend(f.muro_con_ventanas(
                        if k == 0 {
                            "Fachada oeste"
                        } else {
                            "Fachada este"
                        },
                        lugar,
                        [x, par[0] + 0.25],
                        [x, par[1] - 0.25],
                        0.2,
                        LOSA,
                        z1,
                        &[(1.0, largo - 2.0, antepecho, alto)],
                    ));
                }
            }
            // La baranda de los balcones.
            if p > 0 {
                dentro.push(f.caja(
                    "IFCRAILING",
                    "Baranda",
                    lugar,
                    [-0.2, -BALCON],
                    [x_max + 0.2, -BALCON + 0.06],
                    LOSA,
                    LOSA + 1.0,
                    ".GUARDRAIL.",
                ));
            }
            // La caja de la escalera y sus peldanos (de ida y vuelta).
            for (a, b) in caja_de_escalera() {
                dentro.push(f.caja(
                    "IFCWALL",
                    "Placa de la escalera",
                    lugar,
                    a,
                    b,
                    LOSA,
                    arriba,
                    ".SHEAR.",
                ));
            }
            let peldanos = 10;
            let contrahuella = (ALTO_PISO - LOSA) / (2 * peldanos) as f64;
            for k in 0..peldanos {
                let z = LOSA + contrahuella * k as f64;
                let x = 7.2 + 0.28 * k as f64;
                dentro.push(f.caja(
                    "IFCSTAIRFLIGHT",
                    "Tramo de ida",
                    lugar,
                    [x, 4.2],
                    [x + 0.28, 5.9],
                    z,
                    z + contrahuella,
                    &format!(
                        "{},{},{contrahuella:.3},0.28,.STRAIGHT.",
                        peldanos,
                        peldanos - 1
                    ),
                ));
                let z2 = LOSA + contrahuella * (peldanos + k) as f64;
                let x2 = 10.0 - 0.28 * (k + 1) as f64;
                dentro.push(f.caja(
                    "IFCSTAIRFLIGHT",
                    "Tramo de vuelta",
                    lugar,
                    [x2, 6.1],
                    [x2 + 0.28, 7.8],
                    z2,
                    z2 + contrahuella,
                    &format!(
                        "{},{},{contrahuella:.3},0.28,.STRAIGHT.",
                        peldanos,
                        peldanos - 1
                    ),
                ));
            }
        }
        let lista: Vec<String> = dentro.iter().map(|i| format!("#{i}")).collect();
        let g = f.guid();
        f.poner(format!(
            "IFCRELCONTAINEDINSPATIALSTRUCTURE('{g}',$,$,$,({}),#{piso})",
            lista.join(",")
        ));
        pisos.push(piso);
    }
    let lista: Vec<String> = pisos.iter().map(|i| format!("#{i}")).collect();
    let g = f.guid();
    f.poner(format!(
        "IFCRELAGGREGATES('{g}',$,$,$,#{edificio},({}))",
        lista.join(",")
    ));
    let mut s = String::from(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION(('ViewDefinition [ReferenceView]'),'2;1');\n\
         FILE_NAME('Obra Miraflores.ifc','2026-12-09T12:00:00',('PinDesk'),('PinDesk'),'PinDesk','PinDesk','');\n\
         FILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n",
    );
    for l in &f.lineas {
        s.push_str(l);
        s.push('\n');
    }
    s.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    s
}

/// Los cuatro muros de la caja de la escalera (en el centro de la planta).
fn caja_de_escalera() -> [([f64; 2], [f64; 2]); 4] {
    [
        ([7.0, 4.0], [11.0, 4.2]),
        ([7.0, 7.8], [11.0, 8.0]),
        ([7.0, 4.2], [7.2, 7.8]),
        ([10.8, 4.2], [11.0, 6.0]),
    ]
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_edificio_trae_sus_pisos_columnas_y_ventanas() {
        let s = ifc();
        assert!(s.starts_with("ISO-10303-21;"));
        assert_eq!(s.matches("IFCBUILDINGSTOREY(").count(), PISOS + 1);
        assert_eq!(s.matches("IFCCOLUMN(").count(), PISOS * 12);
        assert!(s.contains(&format!("'{}'", step(&nombre_columna(1, 1, 3)))));
        // Solo ASCII: el punto medio va como \X2\.
        assert!(s.is_ascii());
        assert!(s.contains("Columna C-B2 \\X2\\00B7\\X0\\ Piso 3"));
        // Cada ventana va en su hueco y cada hueco en su muro.
        let ventanas = s.matches("IFCWINDOW(").count();
        assert!(ventanas > 50, "{ventanas}");
        assert_eq!(s.matches("IFCRELVOIDSELEMENT(").count(), ventanas);
        assert_eq!(s.matches("IFCRELFILLSELEMENT(").count(), ventanas);
        // Los GlobalId no se repiten.
        let mut ids: Vec<&str> = s
            .lines()
            .filter_map(|l| l.split("('").nth(1))
            .filter_map(|r| r.get(..22))
            .filter(|g| !g.contains('\''))
            .collect();
        let n = ids.len();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), n, "GlobalId repetidos");
    }
}
