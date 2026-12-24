use super::*;

const TODO: &[u8] =
    include_bytes!("../../../../pindesk-sincro/src/croquis/muestras/completo.croquis.gz");

/// Una ventana de 1000 x 800 que mira al cero desde arriba y de lado.
fn mirada() -> Mirada {
    Mirada {
        orbita: Orbita {
            objetivo: [0.0; 3],
            rumbo: -1.2,
            altura: 0.7,
            dist: 600.0,
        },
        origen: [0.0; 3],
        ancho: 1000,
        alto: 800,
        escala: 1.0,
    }
}

struct Caso {
    mesa: Mesa,
    m: Mirada,
    t: f64,
}

const NADA: Mods = Mods {
    mayus: false,
    ctrl: false,
};
const MAYUS: Mods = Mods {
    mayus: true,
    ctrl: false,
};
const CTRL: Mods = Mods {
    mayus: false,
    ctrl: true,
};

fn caso(doc: Documento) -> Caso {
    Caso {
        mesa: Mesa::nueva(doc, true),
        m: mirada(),
        t: 0.0,
    }
}

impl Caso {
    /// El pixel donde se ve un punto, en metros.
    fn en(&self, x: f64, y: f64, z: f64) -> Pt {
        self.m
            .a_pantalla(por(p3(x, y, z), METRO))
            .expect("a la vista")
    }
    fn ir(&mut self, p: Pt, mods: Mods) {
        self.t += 0.01;
        self.mesa.mover(p, &self.m, mods, self.t);
    }
    fn clic(&mut self, p: Pt) {
        self.clic_con(p, NADA)
    }
    fn clic_con(&mut self, p: Pt, mods: Mods) {
        self.ir(p, mods);
        self.mesa.bajar(p, &self.m, mods, self.t);
        self.mesa.subir(p, &self.m, mods);
    }
    fn arrastrar(&mut self, a: Pt, b: Pt, mods: Mods) {
        self.ir(a, mods);
        self.mesa.bajar(a, &self.m, mods, self.t);
        for i in 1..=10 {
            let k = f64::from(i) / 10.0;
            let p = Pt {
                x: a.x + (b.x - a.x) * k,
                y: a.y + (b.y - a.y) * k,
            };
            self.ir(p, mods);
        }
        self.mesa.subir(b, &self.m, mods);
    }
    fn tecla(&mut self, c: char) -> Option<bool> {
        self.mesa.tecla(c as u32, NADA)
    }
    fn escribir(&mut self, t: &str) {
        for c in t.chars() {
            assert!(self.mesa.caracter(c), "{c}");
        }
        assert_eq!(self.mesa.tecla(0x0D, NADA), Some(true));
    }
    fn puntos(&self, i: usize) -> Vec<Pt3> {
        self.mesa.c.trazos[i].puntos.clone()
    }
}

/// Que un punto esta donde se dice, en metros.
fn es(p: Pt3, x: f64, y: f64, z: f64) {
    let d = largo(menos(p, por(p3(x, y, z), METRO)));
    assert!(d < 1e-6, "{p:?} no es ({x}, {y}, {z}) m");
}

#[test]
fn la_mirada_va_y_vuelve_y_casa_con_la_matriz_de_la_ventana() {
    let mut m = mirada();
    m.origen = [30.0, -12.0, 5.0];
    let plano = Plano3D {
        punto: Pt3::default(),
        normal: p3(0.0, 0.0, 1.0),
    };
    let mat = m.orbita.matriz(m.ancho, m.alto, 300.0);
    for (x, y) in [(100.0, 650.0), (500.0, 400.0), (930.0, 700.0)] {
        let q = plano.corte(&m.rayo(Pt { x, y })).unwrap().0;
        assert!(lejos(m.a_pantalla(q).unwrap(), Pt { x, y }) < 1e-6);
        // Lo que se pinta encima cae sobre lo que pinta la tarjeta.
        let r = [q.x - 30.0, q.y + 12.0, q.z - 5.0, 1.0];
        let k = |j: usize| (0..4).map(|i| r[i] * f64::from(mat[i][j])).sum::<f64>();
        let px = (k(0) / k(3) + 1.0) * 500.0;
        let py = (1.0 - k(1) / k(3)) * 400.0;
        assert!((px - x).abs() < 0.05 && (py - y).abs() < 0.05, "{px} {py}");
    }
    let detras = mas(m.ojo(), por(de_v(m.orbita.adelante()), -10.0));
    assert!(m.a_pantalla(detras).is_none());
}

#[test]
fn una_linea_de_punta_a_punta_en_el_suelo_con_la_rejilla() {
    let mut c = caso(Documento::nuevo());
    c.tecla('L');
    let (a, b) = (c.en(0.0, 0.0, 0.0), c.en(2.0, 0.0, 0.0));
    // Un poco al lado: la rejilla lo pone en su sitio.
    c.clic(Pt {
        x: a.x + 1.0,
        y: a.y - 1.0,
    });
    c.clic(Pt {
        x: b.x - 1.0,
        y: b.y + 1.0,
    });
    assert_eq!(c.mesa.c.trazos.len(), 1);
    es(c.puntos(0)[0], 0.0, 0.0, 0.0);
    es(c.puntos(0)[1], 2.0, 0.0, 0.0);
    assert_eq!(c.puntos(0)[1].z, 0.0, "sin polvo de las cuentas");
    // La siguiente sigue desde ahi, y Esc la deja.
    c.clic(c.en(2.0, 1.5, 0.0));
    assert_eq!(c.mesa.c.trazos.len(), 2);
    es(c.puntos(1)[0], 2.0, 0.0, 0.0);
    assert_eq!(c.mesa.tecla(0x1B, NADA), Some(true));
    assert!(!c.mesa.ocupada());
    // Esc otra vez deja la herramienta; y otra ya no es de la mesa.
    assert_eq!(c.mesa.tecla(0x1B, NADA), Some(true));
    assert_eq!(c.mesa.tecla(0x1B, NADA), None);
}

#[test]
fn una_figura_que_vuelve_al_principio_se_cierra() {
    let mut c = caso(Documento::nuevo());
    c.tecla('L');
    for (x, y) in [(0.0, 0.0), (2.0, 0.0), (2.0, 1.0), (0.0, 0.0)] {
        c.clic(c.en(x, y, 0.0));
    }
    assert_eq!(c.mesa.c.trazos.len(), 3);
    assert!(!c.mesa.ocupada());
    assert_eq!(c.puntos(2)[1], c.puntos(0)[0]);
}

#[test]
fn las_medidas_escritas_mandan() {
    let mut c = caso(Documento::nuevo());
    c.tecla('L');
    c.clic(c.en(0.0, 0.0, 0.0));
    c.ir(c.en(1.0, 0.0, 0.0), NADA);
    c.escribir("3,25");
    es(c.puntos(0)[1], 3.25, 0.0, 0.0);
    // Atada a la Z, hacia arriba aunque el plano sea el suelo.
    assert_eq!(c.tecla('Z'), Some(true));
    c.ir(c.en(3.25, 0.0, 1.0), NADA);
    c.escribir("2.5");
    es(c.puntos(1)[1], 3.25, 0.0, 2.5);
    c.tecla('R');
    c.clic(c.en(-1.0, 0.0, 0.0));
    c.ir(c.en(-2.0, -1.0, 0.0), NADA);
    c.escribir("2x4");
    let r = c.puntos(2);
    assert_eq!(r.len(), 5);
    es(r[2], -3.0, -4.0, 0.0);
    assert_eq!(r[0], r[4]);
    c.tecla('C');
    c.clic(c.en(1.0, -1.0, 0.0));
    c.ir(c.en(1.5, -1.0, 0.0), NADA);
    c.escribir("0.75");
    for p in c.puntos(3) {
        let r = largo(menos(p, por(p3(1.0, -1.0, 0.0), METRO))) / METRO;
        assert!((r - 0.75).abs() < 1e-9);
    }
    // Una cifra sin nada en marcha no es de nadie.
    assert!(!c.mesa.caracter('3'));
    assert_eq!(medidas("a x -3 x 2"), [2.0]);
    assert!(medidas("").is_empty());
}

#[test]
fn engancha_a_las_puntas_y_a_los_medios_salvo_con_ctrl() {
    let mut c = caso(Documento::nuevo());
    c.tecla('L');
    c.clic(c.en(0.0, 0.0, 0.0));
    c.tecla('Z');
    c.ir(c.en(0.0, 0.0, 1.0), NADA);
    c.escribir("1.23");
    c.mesa.cancelar();
    let punta = c.en(0.0, 0.0, 1.23);
    let cerca = Pt {
        x: punta.x + 5.0,
        y: punta.y + 3.0,
    };
    let a = c.mesa.apoyo(cerca, &c.m, None, NADA).unwrap();
    assert_eq!(a.a, Enganche::Extremo);
    es(a.punto, 0.0, 0.0, 1.23);
    let medio = c.en(0.0, 0.0, 0.615);
    let a = c.mesa.apoyo(medio, &c.m, None, NADA).unwrap();
    assert_eq!(a.a, Enganche::Medio);
    let a = c.mesa.apoyo(cerca, &c.m, None, CTRL).unwrap();
    assert_eq!(a.a, Enganche::Nada);
    assert!(a.punto.z.abs() < 1e-6, "suelto cae en el suelo");
    // Fuera de tiro no engancha.
    let lejos = Pt {
        x: punta.x + 40.0,
        y: punta.y,
    };
    assert_eq!(
        c.mesa.apoyo(lejos, &c.m, None, NADA).unwrap().a,
        Enganche::Rejilla
    );
    // Mirando al cielo no hay suelo.
    assert!(
        c.mesa
            .apoyo(
                Pt {
                    x: 500.0,
                    y: -3000.0
                },
                &c.m,
                None,
                CTRL
            )
            .is_none()
    );
}

#[test]
fn con_mayus_la_linea_va_derecha() {
    let mut c = caso(Documento::nuevo());
    c.tecla('L');
    c.clic(c.en(0.0, 0.0, 0.0));
    c.clic_con(c.en(2.0, 0.2, 0.0), MAYUS);
    let p = c.puntos(0)[1];
    assert!(p.x > METRO && p.y.abs() < 1e-9 && p.z.abs() < 1e-9, "{p:?}");
}

#[test]
fn los_otros_planos_y_su_nivel() {
    let mut c = caso(Documento::nuevo());
    c.mesa.nivel = por(p3(0.0, 1.0, 0.0), METRO);
    c.tecla('W');
    assert_eq!(c.mesa.plano, Plano::Frente);
    c.tecla('R');
    c.arrastrar(c.en(0.0, 1.0, 0.0), c.en(2.0, 1.0, 1.5), NADA);
    let r = c.puntos(0);
    es(r[2], 2.0, 1.0, 1.5);
    assert!(r.iter().all(|p| (p.y - METRO).abs() < 1e-6));
    assert!(!c.mesa.dibujo(&c.m).rayas.is_empty());
    // El nivel, por la esquina de arriba: el suelo pasa a ser el techo.
    c.mesa.hacer(Orden::Sobre(Plano::Suelo));
    c.tecla('N');
    c.clic(c.en(2.0, 1.0, 1.5));
    assert_eq!(c.mesa.herramienta, Herramienta::Rectangulo);
    es(c.mesa.nivel, 2.0, 1.0, 1.5);
    c.arrastrar(c.en(0.0, 0.0, 1.5), c.en(1.0, 0.5, 1.5), NADA);
    es(c.puntos(1)[2], 1.0, 0.5, 1.5);
    // Sin hojas, la vuelta de los planos no pasa por la hoja.
    c.mesa.plano = Plano::Lado;
    c.tecla('W');
    assert_eq!(c.mesa.plano, Plano::Suelo);
}

#[test]
fn a_mano_alzada_se_aligera_y_lleva_sus_tiempos() {
    let mut c = caso(Documento::nuevo());
    c.tecla('P');
    let a = c.en(-1.0, 0.0, 0.0);
    c.ir(a, NADA);
    c.mesa.bajar(a, &c.m, NADA, c.t);
    let mut ultimo = a;
    for i in 1..200 {
        let x = f64::from(i) / 100.0 - 1.0;
        ultimo = c.en(x, (x * 3.0).sin() * 0.3, 0.0);
        c.ir(ultimo, NADA);
    }
    c.mesa.subir(ultimo, &c.m, NADA);
    let t = &c.mesa.c.trazos[0];
    assert!((5..80).contains(&t.puntos.len()), "{}", t.puntos.len());
    let tiempos = t.tiempos.as_ref().unwrap();
    assert_eq!(tiempos.len(), t.puntos.len());
    assert!(tiempos.windows(2).all(|w| w[1] > w[0]));
    assert!(t.normales.is_none() && t.punta.pulso);
    // Un toque no deja nada.
    c.clic(a);
    assert_eq!(c.mesa.c.trazos.len(), 1);
}

#[test]
fn en_la_hoja_curva_del_movil_se_dibuja_pegado_a_ella() {
    let cono =
        include_bytes!("../../../../pindesk-sincro/src/croquis/muestras/sobre-un-cono.croquis.gz");
    let mut c = caso(Documento::leer(cono).unwrap());
    let e = c.mesa.c.laminas[0].esfera.clone().unwrap();
    c.m.origen = [e.centro.x, e.centro.y, e.centro.z];
    c.mesa.plano = Plano::Hoja;
    c.tecla('P');
    let n = c.mesa.c.trazos.len();
    c.arrastrar(Pt { x: 470.0, y: 420.0 }, Pt { x: 530.0, y: 440.0 }, NADA);
    let t = c.mesa.c.trazos[n].clone();
    assert!(t.normales.is_some(), "la hoja se curva");
    // Cada punto esta sobre alguna de las caras del cuerpo.
    for p in &t.puntos {
        let d = c.mesa.c.laminas[0]
            .tiras()
            .iter()
            .map(|q| escalar(menos(*p, q[0]), normal_de(q)).abs())
            .fold(f64::MAX, f64::min);
        assert!(d < 1e-6, "{d}");
    }
    c.mesa.herramienta = Herramienta::Elegir;
    assert_eq!(caso(Documento::nuevo()).mesa.pista(), Pista::Elegir);
    let mut sin = caso(Documento::nuevo());
    sin.mesa.plano = Plano::Hoja;
    assert_eq!(sin.mesa.pista(), Pista::SinHoja);
    sin.tecla('L');
    sin.clic(Pt { x: 500.0, y: 400.0 });
    assert!(!sin.mesa.ocupada());
}

/// Tres rayas sueltas en el suelo, a y = 0, 1 y 2 metros.
fn tres_rayas() -> Caso {
    let mut c = caso(Documento::nuevo());
    c.tecla('L');
    for y in [0.0, 1.0, 2.0] {
        c.clic(c.en(-1.0, y, 0.0));
        c.clic(c.en(1.0, y, 0.0));
        c.mesa.cancelar();
    }
    c.tecla('S');
    c
}

#[test]
fn elegir_mover_y_deshacer() {
    let mut c = tres_rayas();
    let id = |c: &Caso, i: usize| c.mesa.c.trazos[i].id.clone();
    c.clic(c.en(0.3, 1.0, 0.0));
    assert_eq!(c.mesa.elegidos().iter().collect::<Vec<_>>(), [&id(&c, 1)]);
    assert_eq!(c.mesa.medida_de_lo_elegido().unwrap().0, Some(2.0));
    c.clic_con(c.en(0.3, 2.0, 0.0), MAYUS);
    assert_eq!(c.mesa.elegidos().len(), 2);
    c.clic_con(c.en(0.3, 2.0, 0.0), MAYUS);
    assert_eq!(c.mesa.elegidos().len(), 1);
    // De la punta y medio metro al lado.
    let antes = c.mesa.doc.texto();
    c.arrastrar(c.en(1.0, 1.0, 0.0), c.en(1.5, 1.0, 0.0), NADA);
    es(c.puntos(1)[0], -0.5, 1.0, 0.0);
    es(c.puntos(0)[0], -1.0, 0.0, 0.0);
    assert!(c.mesa.deshacer());
    assert_eq!(c.mesa.doc.texto(), antes);
    assert!(c.mesa.rehacer() && !c.mesa.rehacer());
    es(c.puntos(1)[0], -0.5, 1.0, 0.0);
    // Un clic en el vacio suelta; y fuera de todo no toca nada.
    c.clic(c.en(-2.0, -2.0, 0.0));
    assert!(c.mesa.elegidos().is_empty());
    assert!(c.mesa.tocado(Pt { x: 5.0, y: 5.0 }, &c.m).is_none());
}

#[test]
fn mover_por_un_eje_lo_escrito() {
    let mut c = tres_rayas();
    let a = c.en(1.0, 0.0, 0.0);
    c.ir(a, NADA);
    c.mesa.bajar(a, &c.m, NADA, 0.0);
    assert_eq!(c.tecla('Z'), Some(true));
    c.ir(c.en(1.0, 0.0, 0.8), NADA);
    c.escribir("3");
    c.mesa.subir(c.en(1.0, 0.0, 0.8), &c.m, NADA);
    es(c.puntos(0)[1], 1.0, 0.0, 3.0);
    assert!(!c.mesa.ocupada());
}

#[test]
fn el_marco_coge_lo_que_cae_entero_dentro() {
    let mut c = tres_rayas();
    let (a, b) = (c.en(-1.0, 1.0, 0.0), c.en(1.0, 1.0, 0.0));
    let (p, q) = (
        Pt {
            x: a.x.min(b.x) - 12.0,
            y: a.y.min(b.y) - 12.0,
        },
        Pt {
            x: a.x.max(b.x) + 12.0,
            y: a.y.max(b.y) + 12.0,
        },
    );
    c.arrastrar(p, q, NADA);
    assert!(c.mesa.elegidos().contains(&c.mesa.c.trazos[1].id));
    c.mesa.tecla('A' as u32, CTRL);
    assert_eq!(c.mesa.elegidos().len(), 3);
}

#[test]
fn borrar_agrupar_duplicar_color_y_grosor() {
    let mut c = tres_rayas();
    c.mesa.hacer(Orden::Todo);
    c.mesa.hacer(Orden::Agrupar);
    c.mesa.elegidos.clear();
    // Tocar una coge el grupo entero.
    c.clic(c.en(0.3, 1.0, 0.0));
    assert_eq!(c.mesa.elegidos().len(), 3);
    c.mesa.hacer(Orden::Color("#e03131".into()));
    c.mesa.hacer(Orden::Grosor(9.0));
    assert!(c.mesa.c.trazos.iter().all(|t| t.color == "#e03131"
        && t.grosor == 9.0
        && t.calibre == Some(9.0)
        && t.grupo.is_some()));
    c.mesa.hacer(Orden::Duplicar);
    assert_eq!(c.mesa.c.trazos.len(), 6);
    assert!(c.mesa.c.trazos[3..].iter().all(|t| t.grupo.is_none()));
    c.mesa.deshacer();
    c.mesa.hacer(Orden::Ocultar);
    assert_eq!(c.mesa.c.trazos.len(), 3);
    c.clic(c.en(0.3, 1.0, 0.0));
    c.mesa.hacer(Orden::Ocultar);
    assert!(c.mesa.c.trazos.iter().all(|t| t.oculto));
    c.mesa.hacer(Orden::Todo);
    assert!(c.mesa.elegidos().is_empty(), "lo oculto no se elige");
    c.mesa.hacer(Orden::Ensenar);
    c.mesa.hacer(Orden::Todo);
    assert_eq!(c.mesa.c.grupos.len(), 1);
    c.mesa.tecla(0x2E, NADA);
    assert!(c.mesa.c.trazos.is_empty() && c.mesa.c.grupos.is_empty());
    while c.mesa.deshacer() {}
    assert_eq!(c.mesa.doc.lista("trazos").len(), 0);
    while c.mesa.rehacer() {}
    assert!(c.mesa.c.trazos.is_empty());
    // Lo que se ve es siempre lo del documento.
    assert_eq!(vista(&c.mesa.doc).trazos.len(), 0);
}

#[test]
fn un_croquis_de_android_se_edita_y_lo_demas_no_cambia() {
    let mut c = caso(Documento::leer(TODO).unwrap());
    let original = c.mesa.doc.clone();
    c.mesa.hacer(Orden::Todo);
    // Cuatro trazos, una foto y un modelo; dos de los trazos, en un grupo.
    assert_eq!(c.mesa.elegidos().len(), 6);
    c.mesa.llevar(p3(10.0, 0.0, 0.0));
    let x = |d: &Documento| {
        super::super::cosa_de::<super::super::Modelo3D>(&d.lista("modelos")[0])
            .unwrap()
            .origen
            .x
    };
    assert!((x(&c.mesa.doc) - x(&original) - 10.0).abs() < 1e-9);
    for k in ["laminas", "vistas", "espejo", "luna", "enfoque", "puntas"] {
        assert_eq!(c.mesa.doc.campo(k), original.campo(k), "{k}");
    }
    let t = |d: &Documento| {
        let mut o = d.lista("trazos")[3].como_objeto().unwrap().clone();
        o.quitar("puntos");
        o
    };
    assert_eq!(t(&c.mesa.doc), t(&original));
    assert!(c.mesa.deshacer());
    assert_eq!(c.mesa.doc.texto(), original.texto());
    // Guardar la vista: otra mas, y mira desde el mismo sitio.
    assert!(c.mesa.guardar_vista(&c.m));
    let v = c.mesa.c.vistas.last().unwrap();
    let mut con_recorte = v.clone();
    con_recorte.recorte = Some(ENTERO);
    for v in [v, &con_recorte] {
        let o = super::super::orbita_de(v, c.m.origen, 1000, 800, 1.0);
        assert!((o.dist - c.m.orbita.dist).abs() < 1e-6);
        assert!((o.rumbo - c.m.orbita.rumbo).abs() < 1e-9);
        assert!((o.altura - c.m.orbita.altura).abs() < 1e-9);
    }
}

#[test]
fn lo_que_llega_del_movil_entra_sin_perder_el_deshacer() {
    let mut c = tres_rayas();
    let otro = {
        let mut d = c.mesa.doc.clone();
        let id = c.mesa.c.trazos[0].id.clone();
        d.quitar("trazos", &id);
        d.cambiar("trazos", &c.mesa.c.trazos[2].id, |o| {
            o.poner("color", Json::cadena("#2f9e44"))
        });
        d
    };
    c.mesa.hacer(Orden::Todo);
    let v = c.mesa.version();
    c.mesa.releer(otro);
    assert!(c.mesa.version() > v);
    assert_eq!(c.mesa.elegidos().len(), 2);
    // Deshacer la ultima raya: la pinto el movil entre medias, se queda.
    c.mesa.deshacer();
    assert_eq!(c.mesa.c.trazos.len(), 2);
    c.mesa.deshacer();
    assert_eq!(c.mesa.c.trazos.len(), 1);
}

#[test]
fn la_paleta_no_se_pisa_y_lleva_los_favoritos() {
    let mut d = Documento::nuevo();
    d.poner_campo(
        "favoritos",
        Some(Json::analizar(r##"["#0ca678","roto","#1e1e1e"]"##).unwrap()),
    );
    let c = Mesa::nueva(d, false);
    assert_eq!(c.color, "#f1f3f5");
    let colores = c.colores();
    assert_eq!(colores.len(), 8);
    let (fondo, v) = paleta(&colores, 900.0, 50.0, 1.5);
    assert_eq!(v.len(), 13 + 4 + 6 + 4);
    for (i, (a, _)) in v.iter().enumerate() {
        assert!(a[0] >= fondo[0] && a[2] <= fondo[2] && a[1] >= fondo[1] && a[3] <= fondo[3]);
        for (b, _) in &v[i + 1..] {
            assert!(a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1]);
        }
    }
}

#[test]
fn extruir_un_rectangulo_da_una_caja_y_se_deshace_de_una_vez() {
    let mut c = caso(Documento::nuevo());
    // Sin nada elegido no hay que levantar, y la E sigue siendo de otro.
    assert_eq!(c.tecla('E'), None);
    assert!(!c.mesa.hacer(Orden::Con(Herramienta::Extruir)));
    c.tecla('R');
    c.arrastrar(c.en(0.0, 0.0, 0.0), c.en(2.0, 1.0, 0.0), NADA);
    let antes = c.mesa.doc.texto();
    c.tecla('S');
    c.clic(c.en(1.0, 0.0, 0.0));
    assert_eq!(c.tecla('E'), Some(true));
    c.ir(c.en(0.0, 0.0, 1.0), NADA);
    assert!(!c.mesa.dibujo(&c.m).rotulos.is_empty());
    c.escribir("2.4");
    // El rectangulo, su tapa y cuatro postes, en un grupo y elegidos.
    assert_eq!(c.mesa.c.trazos.len(), 6);
    es(c.puntos(1)[2], 2.0, 1.0, 2.4);
    let postes = &c.mesa.c.trazos[2..];
    assert!(postes.iter().all(|t| t.puntos.len() == 2));
    assert_eq!(c.mesa.c.grupos.len(), 1);
    assert!(c.mesa.c.trazos.iter().all(|t| t.grupo.is_some()));
    assert_eq!(c.mesa.elegidos().len(), 6);
    assert_eq!(c.mesa.herramienta, Herramienta::Elegir);
    assert!(c.mesa.deshacer());
    assert_eq!(c.mesa.c.trazos.len(), 1);
    assert_eq!(
        vista(&c.mesa.doc).trazos[0].grupo,
        vista(&Documento::de_texto(&antes).unwrap()).trazos[0].grupo
    );
    // Con el raton, hacia arriba hasta la rejilla; y Esc no deja nada.
    c.clic(c.en(1.0, 0.0, 0.0));
    c.tecla('E');
    c.ir(c.en(0.0, 0.0, 1.0), NADA);
    assert_eq!(c.mesa.tecla(0x1B, NADA), Some(true));
    assert_eq!(c.mesa.c.trazos.len(), 1);
    c.tecla('E');
    c.clic(c.en(0.0, 0.0, 1.0));
    es(c.puntos(1)[0], 0.0, 0.0, 1.0);
    // Otra vez sobre el mismo grupo no hace otro.
    c.tecla('E');
    c.escribir("1");
    assert_eq!(c.mesa.c.grupos.len(), 1);
    // Con el historial lleno, tambien de una vez.
    for i in 0..HISTORIAL {
        c.mesa.hacer(Orden::Grosor(GROSORES[i % 2]));
    }
    let (antes, hay) = (c.mesa.doc.texto(), c.mesa.c.trazos.len());
    c.tecla('E');
    c.escribir("1");
    assert!(c.mesa.c.trazos.len() > hay && c.mesa.deshacer());
    assert_eq!(c.mesa.doc.texto(), antes);
}

#[test]
fn los_postes_de_cada_forma() {
    let d = p3(0.0, 0.0, 5.0);
    let (x, y) = (p3(1.0, 0.0, 0.0), p3(0.0, 1.0, 0.0));
    let postes = |v: &[Pt3]| levantar(v, d).iter().filter(|x| !x.1).count();
    assert_eq!(postes(&circulo(Pt3::default(), 3.0, x, y)), 4);
    let abierta: Vec<Pt3> = (0..30).map(|i| p3(f64::from(i), 0.0, 0.0)).collect();
    assert_eq!(postes(&abierta), 2);
    assert_eq!(postes(&abierta[..2]), 2);
    assert_eq!(levantar(&abierta[..1], d).len(), 1);
    assert!(levantar(&[], d).is_empty());
}

#[test]
fn lo_que_se_dibuja_va_a_la_capa_puesta() {
    let mut c = caso(Documento::nuevo());
    assert!(c.mesa.hacer(Orden::CapaNueva));
    let g = c.mesa.capa().unwrap().to_string();
    c.tecla('L');
    c.clic(c.en(0.0, 0.0, 0.0));
    c.clic(c.en(1.0, 0.0, 0.0));
    c.mesa.cancelar();
    assert_eq!(c.mesa.c.trazos[0].grupo.as_deref(), Some(g.as_str()));
    // Vaciarla no la quita mientras se dibuja en ella.
    c.mesa.hacer(Orden::Todo);
    c.mesa.hacer(Orden::Borrar);
    assert_eq!(c.mesa.c.grupos.len(), 1);
    // Si el otro aparato la quito, se dibuja suelto.
    let mut d = c.mesa.doc.clone();
    d.quitar("grupos", &g);
    c.mesa.releer(d);
    assert!(c.mesa.capa().is_none());
    c.mesa.hacer(Orden::EnLaCapa(None));
    c.tecla('L');
    c.clic(c.en(0.0, 0.0, 0.0));
    c.clic(c.en(1.0, 0.0, 0.0));
    assert!(c.mesa.c.trazos[0].grupo.is_none());
}

/// Una caja de 2 x 1 en el suelo, elegida, con el centro en el cero.
fn caja_elegida() -> Caso {
    let mut c = caso(Documento::nuevo());
    c.tecla('R');
    c.arrastrar(c.en(-1.0, -0.5, 0.0), c.en(1.0, 0.5, 0.0), NADA);
    c.tecla('S');
    c.clic(c.en(0.0, -0.5, 0.0));
    c
}

#[test]
fn girar_con_el_raton_y_con_grados_escritos() {
    let mut c = caja_elegida();
    let antes = c.mesa.doc.texto();
    assert_eq!(c.tecla('G'), Some(true));
    c.ir(c.en(2.0, 0.0, 0.0), NADA);
    c.clic(c.en(0.1, 2.0, 0.0));
    es(c.puntos(0)[0], 0.5, -1.0, 0.0);
    assert_eq!(c.mesa.herramienta, Herramienta::Elegir);
    assert_eq!(c.mesa.elegidos().len(), 1);
    // Y escrito, para el otro lado, vuelve a donde estaba.
    c.tecla('G');
    c.ir(c.en(2.0, 0.0, 0.0), NADA);
    c.escribir("-90");
    es(c.puntos(0)[0], -1.0, -0.5, 0.0);
    // Alrededor de la X, se pone de pie; y su normal con el.
    c.tecla('G');
    assert_eq!(c.tecla('X'), Some(true));
    c.ir(c.en(2.0, 1.0, 0.0), NADA);
    c.escribir("90");
    es(c.puntos(0)[0], -1.0, 0.0, -0.5);
    let n = c.mesa.c.trazos[0].normal.unwrap();
    assert!((n.y.abs() - 1.0).abs() < 1e-9, "{n:?}");
    for _ in 0..3 {
        assert!(c.mesa.deshacer());
    }
    assert_eq!(c.mesa.doc.texto(), antes);
    // Esc lo deja como estaba.
    c.tecla('G');
    c.ir(c.en(2.0, 0.0, 0.0), NADA);
    c.ir(c.en(0.0, 2.0, 0.0), NADA);
    assert_eq!(c.mesa.tecla(0x1B, NADA), Some(true));
    assert_eq!(c.mesa.doc.texto(), antes);
    // Sin nada elegido la G no es de la mesa.
    c.mesa.elegidos.clear();
    assert_eq!(c.tecla('G'), None);
}

#[test]
fn escalar_parejo_por_un_eje_y_con_el_raton() {
    let mut c = caja_elegida();
    c.tecla('K');
    c.ir(c.en(1.0, 0.0, 0.0), NADA);
    c.escribir("2");
    es(c.puntos(0)[2], 2.0, 1.0, 0.0);
    c.tecla('K');
    c.tecla('X');
    c.ir(c.en(1.0, 0.0, 0.0), NADA);
    c.escribir("0,5");
    es(c.puntos(0)[2], 1.0, 1.0, 0.0);
    c.tecla('K');
    let (o, p) = (c.en(0.0, 0.0, 0.0), c.en(1.0, 0.0, 0.0));
    c.ir(p, NADA);
    c.clic(Pt {
        x: o.x + (p.x - o.x) * 1.5,
        y: o.y + (p.y - o.y) * 1.5,
    });
    es(c.puntos(0)[2], 1.5, 1.5, 0.0);
    // Cero o letras no aplastan nada: se sigue.
    c.tecla('K');
    c.ir(p, NADA);
    c.escribir("0");
    assert!(c.mesa.ocupada());
    c.mesa.cancelar();
    es(c.puntos(0)[2], 1.5, 1.5, 0.0);
}

#[test]
fn girar_y_reflejar_un_modelo_una_foto_y_un_cuerpo() {
    let mut c = caso(Documento::leer(TODO).unwrap());
    c.mesa.hacer(Orden::Todo);
    let original = c.mesa.doc.clone();
    let m = c.mesa.c.modelos[0].clone();
    let centro = c.mesa.centro_de_lo_elegido().unwrap();
    let giro = Mudanza::Girar {
        centro,
        eje: p3(0.0, 0.0, 1.0),
        radianes: 0.7,
    };
    assert!(c.mesa.mudar_lo_elegido(&giro));
    // Cada esquina del modelo cae donde cae girada.
    let g = &c.mesa.c.modelos[0];
    for q in [[0.0, 0.0, 0.0], [8.5, 0.0, 3.1], [1.0, 6.25, 0.0]] {
        let (a, b) = (
            g.al_mundo(q[0], q[1], q[2]),
            giro.punto(m.al_mundo(q[0], q[1], q[2])),
        );
        assert!(largo(menos(a, b)) < 1e-6);
    }
    assert!(!c.mesa.mudar_lo_elegido(&Mudanza::Correr(Pt3::default())));
    assert!(c.mesa.deshacer());
    assert_eq!(c.mesa.doc.texto(), original.texto());

    let cono =
        include_bytes!("../../../../pindesk-sincro/src/croquis/muestras/sobre-un-cono.croquis.gz");
    let d = Documento::leer(cono).unwrap();
    let e = vista(&d).laminas[0].esfera.clone().unwrap();
    let centro = p3(1.0, 2.0, 3.0);
    let pruebas = [
        Mudanza::Correr(p3(5.0, 0.0, 0.0)),
        Mudanza::Girar {
            centro,
            eje: normalizado(p3(1.0, 2.0, 0.5)),
            radianes: 1.1,
        },
        Mudanza::Escalar {
            centro,
            por: p3(2.0, 2.0, 2.0),
        },
        Mudanza::Escalar {
            centro,
            por: p3(1.0, 1.0, 3.0),
        },
    ];
    for m in pruebas {
        let mut o = d.lista("laminas")[0].como_objeto().unwrap().clone();
        mudar("laminas", &mut o, &m);
        let l: Lamina3D = super::super::cosa_de(&Json::Objeto(o)).unwrap();
        let n = l.esfera.unwrap();
        for (v, s) in [(0.0, 0.0), (1.3, 0.7), (4.0, -1.2)] {
            let d = largo(menos(n.punto(v, s), m.punto(e.punto(v, s))));
            assert!(d < 1e-6, "{m:?}: {d}");
        }
    }
}

#[test]
fn reflejar_lo_elegido_y_dibujar_con_el_espejo_del_movil() {
    let mut c = caja_elegida();
    // El eje, a un metro y medio: la copia sale al otro lado.
    c.tecla('J');
    assert_eq!(c.mesa.pista(), Pista::Espejo);
    c.clic(c.en(1.5, -1.0, 0.0));
    c.clic(c.en(1.5, 1.0, 0.0));
    assert_eq!(c.mesa.c.trazos.len(), 2);
    es(c.puntos(1)[0], 4.0, -0.5, 0.0);
    assert!(c.mesa.c.espejo.is_none());
    assert_eq!(
        c.mesa.elegidos().iter().next(),
        Some(&c.mesa.c.trazos[1].id)
    );
    assert!(c.mesa.deshacer());
    // Sin nada elegido, el espejo del croquis: el mismo del movil.
    c.mesa.elegidos.clear();
    c.tecla('J');
    c.clic(c.en(0.0, 0.0, 0.0));
    c.clic(c.en(0.0, 1.0, 0.0));
    let e = c.mesa.espejo().unwrap();
    assert!((e.normal.x.abs() - 1.0).abs() < 1e-9);
    c.tecla('L');
    c.clic(c.en(1.0, 1.0, 0.0));
    c.clic(c.en(2.0, 1.0, 0.0));
    assert_eq!(c.mesa.c.trazos.len(), 3);
    es(c.puntos(2)[1], -2.0, 1.0, 0.0);
    // De una vez con Ctrl+Z.
    assert!(c.mesa.deshacer());
    assert_eq!(c.mesa.c.trazos.len(), 1);
    // Por el eje no se repite.
    c.mesa.cancelar();
    c.clic(c.en(0.0, 1.0, 0.0));
    c.clic(c.en(0.0, 2.0, 0.0));
    assert_eq!(c.mesa.c.trazos.len(), 2);
    c.mesa.hacer(Orden::ConElEspejo(false));
    c.clic(c.en(1.0, 2.0, 0.0));
    assert_eq!(c.mesa.c.trazos.len(), 3);
    assert!(c.mesa.hacer(Orden::QuitarElEspejo));
    assert!(c.mesa.doc.campo("espejo").is_none());
    // Un eje de nada no pone espejo.
    c.tecla('J');
    c.clic(c.en(1.0, 1.0, 0.0));
    c.clic(c.en(1.0, 1.0, 0.0));
    assert!(c.mesa.c.espejo.is_none());
}

#[test]
fn el_espejo_de_un_croquis_de_android_refleja_lo_del_pc() {
    let mut c = caso(Documento::leer(TODO).unwrap());
    let e = c.mesa.espejo().expect("el movil puso uno");
    let n = c.mesa.c.trazos.len();
    c.tecla('L');
    c.clic(c.en(0.0, 0.0, 0.0));
    c.clic(c.en(1.0, 0.0, 0.0));
    assert_eq!(c.mesa.c.trazos.len(), n + 2);
    let (a, b) = (c.puntos(n), c.puntos(n + 1));
    for (p, q) in a.iter().zip(&b) {
        // El medio cae en el espejo y la recta va por su normal.
        let medio = por(mas(*p, *q), 0.5);
        assert!(escalar(menos(medio, e.punto), e.normal).abs() < 1e-6);
        assert!(largo(producto(menos(*q, *p), e.normal)) < 1e-6);
    }
}

#[test]
fn las_puntas_y_los_materiales_se_escriben_como_en_android() {
    let mut c = caso(Documento::nuevo());
    c.mesa.hacer(Orden::Pincel(Pincel::Resaltador));
    c.mesa.hacer(Orden::Material(Material::Rayado));
    c.mesa.hacer(Orden::Opacidad(0.5));
    c.mesa.hacer(Orden::Grosor(4.0));
    c.tecla('L');
    c.clic(c.en(0.0, 0.0, 0.0));
    c.clic(c.en(1.0, 0.0, 0.0));
    c.mesa.cancelar();
    let o = c.mesa.doc.lista("trazos")[0].clone();
    let o = o.como_objeto().unwrap();
    let j = |k: &str| o.obtener(k).map(Json::a_texto).unwrap_or_default();
    assert_eq!(j("pincel"), "\"RESALTADOR\"");
    assert_eq!((j("grosor"), j("calibre")), ("24.0".into(), "24.0".into()));
    assert_eq!(j("opacidad"), "0.5");
    assert_eq!(j("punta"), r#"{"trama":"RAYADO","pulso":false}"#);
    // A lo elegido: otra punta, otro material, y otra vez lo de fabrica.
    c.mesa.hacer(Orden::Todo);
    c.mesa.hacer(Orden::Pincel(Pincel::Redondo));
    c.mesa.hacer(Orden::Material(Material::Luz));
    c.mesa.hacer(Orden::Opacidad(1.0));
    let t = &c.mesa.c.trazos[0];
    assert!(t.alumbra() && t.pincel == Pincel::Redondo && !t.punta.pulso);
    let t = c.mesa.doc.texto();
    assert!(!t.contains("trama") && !t.contains("opacidad") && !t.contains("pincel"));
    // El liston dice hacia donde mira su canto.
    c.mesa.elegidos.clear();
    c.mesa.hacer(Orden::DeFabrica(1));
    assert_eq!(c.mesa.punta().material(), Material::Liso);
    c.tecla('L');
    c.clic(c.en(0.0, 1.0, 0.0));
    c.clic(c.en(1.0, 1.0, 0.0));
    assert!(c.mesa.c.trazos[1].eje_de_la_punta.is_some());
    assert!(!c.mesa.hacer(Orden::DeFabrica(9)));
}

#[test]
fn una_tinta_del_movil_se_usa_entera_y_se_guardan_otras() {
    let mut d = Documento::nuevo();
    let tinta = r##"{"id":"p1","punta":{"ancho":2.0,"dibujo":[{"puntos":[],"color":"#123456"}],"delFuturo":7},"color":"#0ca678","grosor":9.0,"opacidad":0.8,"pincel":"CUADRADO"}"##;
    let t = Json::analizar(tinta).unwrap();
    d.anadir("puntas", t.como_objeto().unwrap().clone());
    let mut c = caso(d);
    assert!(c.mesa.hacer(Orden::Tinta("p1".into())));
    assert!(!c.mesa.hacer(Orden::Tinta("no".into())));
    assert_eq!((c.mesa.color.as_str(), c.mesa.grosor), ("#0ca678", 9.0));
    c.tecla('P');
    c.arrastrar(c.en(0.0, 0.0, 0.0), c.en(1.0, 0.0, 0.0), NADA);
    let t = c.mesa.doc.lista("trazos")[0].a_texto();
    assert!(t.contains("\"delFuturo\":7") && t.contains("#123456") && t.contains("CUADRADO"));
    assert!(!t.contains("pulso"));
    assert!(c.mesa.hacer(Orden::GuardarTinta));
    let v = c.mesa.tintas();
    assert_eq!(v.len(), 2);
    assert!(v[1].1.opacidad == 0.8 && v[1].1.pincel == Pincel::Cuadrado);
}

#[test]
fn las_hojas_nuevas_sustituyen_a_la_que_habia() {
    let mut c = caso(Documento::leer(TODO).unwrap());
    // El espejo vuelve a su sitio o al final: da igual, es un objeto.
    let como =
        |c: &Caso| -> serde_json::Value { serde_json::from_str(&c.mesa.doc.texto()).unwrap() };
    let antes = como(&c);
    c.mesa.nivel = por(p3(0.0, 0.0, 1.0), METRO);
    assert!(c.mesa.hacer(Orden::HojaDelPlano));
    assert_eq!(c.mesa.c.laminas.len(), 1);
    assert!(c.mesa.c.espejo.is_none(), "estaba trazado en la de antes");
    assert_eq!(c.mesa.plano, Plano::Hoja);
    // Se dibuja en ella: a un metro.
    c.tecla('P');
    let n = c.mesa.c.trazos.len();
    c.arrastrar(c.en(0.0, 0.0, 1.0), c.en(1.0, 1.0, 1.0), NADA);
    assert!(c.puntos(n).iter().all(|p| (p.z - METRO).abs() < 1e-6));
    assert!(c.mesa.deshacer() && c.mesa.deshacer());
    assert!(como(&c) == antes);
    assert!(c.mesa.hacer(Orden::QuitarHoja));
    assert!(c.mesa.c.laminas.is_empty() && c.mesa.plano == Plano::Suelo);
}

#[test]
fn hoja_barrida_y_hoja_entre_dos_trazos() {
    let mut c = tres_rayas();
    assert!(!c.mesa.hacer(Orden::HojaDeLoElegido), "sin nada elegido");
    c.clic(c.en(0.3, 0.0, 0.0));
    assert!(c.mesa.hacer(Orden::HojaDeLoElegido));
    // De pie sobre la raya.
    let q = c.mesa.c.laminas[0].tiras()[0];
    assert!(normal_de(&q).y.abs() > 0.999);
    c.mesa.elegidos.clear();
    c.clic(c.en(0.3, 1.0, 0.0));
    c.clic_con(c.en(0.3, 2.0, 0.0), MAYUS);
    assert!(c.mesa.hacer(Orden::HojaDeLoElegido));
    let l = &c.mesa.c.laminas[0];
    assert_eq!(l.perfil.len(), l.otro_perfil.as_ref().unwrap().len());
    let q = l.tiras()[0];
    assert!(normal_de(&q).z.abs() > 0.999, "tumbada entre las dos");
    let r = remuestrear(
        &[p3(0.0, 0.0, 0.0), p3(1.0, 0.0, 0.0), p3(9.0, 0.0, 0.0)],
        4,
    );
    assert_eq!(r[1].x, 3.0);
    assert_eq!(remuestrear(&[Pt3::default(); 3], 5).len(), 5);
}

#[test]
fn un_cuerpo_con_su_radio_que_se_elige_y_se_gira() {
    let mut c = caso(Documento::nuevo());
    c.mesa.hacer(Orden::Cuerpo(FormaDeBola::Cilindro));
    assert_eq!(c.mesa.pista(), Pista::Cuerpo);
    c.clic(c.en(0.0, 0.0, 0.0));
    c.ir(c.en(1.0, 0.0, 0.0), NADA);
    c.escribir("1.5");
    let e = c.mesa.c.laminas[0].esfera.clone().unwrap();
    assert_eq!((e.radio, e.forma), (1.5 * METRO, FormaDeBola::Cilindro));
    // Nace elegido; se gira y se estira como lo demas.
    assert_eq!(c.mesa.elegidos().len(), 1);
    let m = Mudanza::Girar {
        centro: Pt3::default(),
        eje: p3(1.0, 0.0, 0.0),
        radianes: std::f64::consts::FRAC_PI_2,
    };
    assert!(c.mesa.mudar_lo_elegido(&m));
    let e = c.mesa.c.laminas[0].esfera.clone().unwrap();
    assert!(e.punto(0.0, std::f64::consts::FRAC_PI_2).y.abs() > METRO);
    // Se toca por sus aros, pero «todo» no lo coge.
    c.mesa.elegidos.clear();
    let aro = c.m.a_pantalla(e.punto(0.0, 0.0)).unwrap();
    assert_eq!(
        c.mesa.tocado(aro, &c.m),
        Some(c.mesa.c.laminas[0].id.clone())
    );
    c.mesa.hacer(Orden::Todo);
    assert!(c.mesa.elegidos().is_empty());
    // De pie en el frente.
    c.mesa.hacer(Orden::Sobre(Plano::Frente));
    c.mesa.hacer(Orden::Cuerpo(FormaDeBola::Cono));
    c.arrastrar(c.en(0.0, 0.0, 1.0), c.en(1.0, 0.0, 1.0), NADA);
    let e = c.mesa.c.laminas[0].esfera.clone().unwrap();
    let punta = menos(e.punto(0.0, std::f64::consts::FRAC_PI_2), e.centro);
    assert!(punta.y.abs() > 0.9 * e.radio && punta.z.abs() < 1e-6);
}

#[test]
fn el_suelo_de_la_mesa_se_ve_sin_nada_dibujado() {
    let c = Croquis::default();
    let m = super::super::malla::a_modelo_de_la_mesa(&c, &super::super::malla::SinRecursos);
    assert!(!m.vacio());
    assert!(super::super::malla::a_modelo(&c, &super::super::malla::SinRecursos).vacio());
}

/// Deja croquis hechos en el PC para que los lea el codigo de Android
/// (`PINDESK_CROQUIS_DEL_PC=<carpeta>`, ver `docs/croquis3d-windows.md`).
#[test]
#[ignore = "deja ficheros para comprobarlos con Android"]
fn croquis_del_pc_para_android() {
    let Some(carpeta) = std::env::var_os("PINDESK_CROQUIS_DEL_PC") else {
        return;
    };
    let mut c = caso(Documento::leer(TODO).unwrap());
    c.tecla('L');
    c.clic(c.en(0.0, 0.0, 0.0));
    c.clic(c.en(1.0, 0.0, 0.0));
    c.tecla('R');
    c.arrastrar(c.en(-1.0, -1.0, 0.0), c.en(-2.0, -2.0, 0.0), NADA);
    c.tecla('C');
    c.arrastrar(c.en(1.0, -1.0, 0.0), c.en(1.5, -1.0, 0.0), NADA);
    c.tecla('P');
    c.arrastrar(c.en(0.0, 1.0, 0.0), c.en(1.0, 1.5, 0.0), NADA);
    c.mesa.hacer(Orden::Todo);
    c.mesa.hacer(Orden::Agrupar);
    c.mesa.guardar_vista(&c.m);
    let mut vacio = tres_rayas();
    vacio.mesa.hacer(Orden::Todo);
    vacio.mesa.hacer(Orden::Borrar);
    // Todo lo que se puede poner desde el PC: puntas, materiales, espejo,
    // girado, una hoja de cada clase, una imagen y un modelo.
    let mut hechos = vec![
        ("editado".to_string(), c.mesa),
        ("vaciado".into(), vacio.mesa),
    ];
    let cuerpos = [
        FormaDeBola::Bola,
        FormaDeBola::Cilindro,
        FormaDeBola::Cono,
        FormaDeBola::Anillo,
    ];
    for (i, forma) in cuerpos.into_iter().enumerate() {
        let mut c = tres_rayas();
        c.mesa.hacer(Orden::Con(Herramienta::Espejo));
        c.clic(c.en(0.0, -3.0, 0.0));
        c.clic(c.en(1.0, -3.0, 0.0));
        for (p, m) in PINCELES.into_iter().cycle().zip(Material::TODOS) {
            c.mesa.hacer(Orden::Pincel(p));
            c.mesa.hacer(Orden::Material(m));
            c.mesa.hacer(Orden::Opacidad(0.5));
            c.tecla('L');
            c.clic(c.en(0.0, -1.0, 0.0));
            c.clic(c.en(1.0, -1.0, 0.0));
            c.mesa.cancelar();
        }
        c.mesa.hacer(Orden::GuardarTinta);
        let m = c.m;
        c.mesa.poner_imagen("pixpin:files/pins/f.png", 0.5, &m);
        c.mesa.poner_modelo(
            "pixpin:files/croquis3d/modelos/m-1.malla",
            "Casa",
            [0.0, 0.0, 0.0, 4.0, 3.0, 2.5],
            24,
            &m,
        );
        c.mesa.hacer(Orden::Todo);
        c.mesa.mudar_lo_elegido(&Mudanza::Girar {
            centro: Pt3::default(),
            eje: p3(0.0, 0.0, 1.0),
            radianes: 0.3,
        });
        match i {
            1 => c.mesa.hacer(Orden::HojaDelPlano),
            2 => {
                c.mesa.elegidos.clear();
                let suyos = c.mesa.c.trazos[..2].iter().map(|t| t.id.clone());
                c.mesa.elegidos = suyos.collect();
                c.mesa.hacer(Orden::HojaDeLoElegido)
            }
            _ => {
                c.mesa.hacer(Orden::Cuerpo(forma));
                c.arrastrar(c.en(0.0, 0.0, 0.0), c.en(1.0, 0.0, 0.0), NADA);
                true
            }
        };
        hechos.push((format!("todo-{i}"), c.mesa));
    }
    for (n, m) in hechos {
        let gz = pindesk_sincro::croquis::a_gz(&m.doc.texto()).unwrap();
        std::fs::write(
            std::path::Path::new(&carpeta).join(format!("{n}.croquis.gz")),
            gz,
        )
        .unwrap();
    }
}

#[test]
fn una_imagen_se_pone_en_el_plano_y_queda_elegida() {
    let mut c = caso(Documento::nuevo());
    c.tecla('L');
    let m = c.m;
    assert!(c.mesa.poner_imagen("pixpin:files/pins/f.png", 0.5, &m));
    let q = c.mesa.c.imagenes[0].esquinas.clone();
    assert_eq!(q.len(), 4);
    assert!(q.iter().all(|p| p.z.abs() < 1e-6), "en el suelo");
    let (ancho, alto) = (largo(menos(q[1], q[0])), largo(menos(q[3], q[0])));
    assert!((alto / ancho - 0.5).abs() < 1e-4);
    // Arriba a la izquierda, a la derecha y abajo, como las del movil.
    assert!(q[0].x < q[1].x && q[0].y > q[3].y);
    assert_eq!(c.mesa.herramienta, Herramienta::Elegir);
    assert_eq!(c.mesa.elegidos().len(), 1);
    let o = c.mesa.doc.lista("imagenes")[0].a_texto();
    assert!(o.contains("\"ruta\":\"pixpin:files/pins/f.png\""));
    assert!(c.mesa.deshacer() && c.mesa.c.imagenes.is_empty());
}

#[test]
fn un_modelo_se_pone_a_escala_y_no_se_apila() {
    let mut c = caso(Documento::nuevo());
    let caja = [10.0, 20.0, 5.0, 14.0, 23.0, 8.0];
    let m = c.m;
    assert!(c.mesa.poner_modelo(
        "pixpin:files/croquis3d/modelos/m-1.malla",
        "Casa",
        caja,
        24,
        &m
    ));
    let x = c.mesa.c.modelos[0].clone();
    let p = x.al_mundo(12.0, 21.5, 5.0);
    assert!(p.z.abs() < 1e-9, "la base, en el suelo");
    let arriba = x.al_mundo(12.0, 21.5, 8.0);
    assert!((arriba.z - 3.0 * METRO).abs() < 1e-9);
    assert_eq!(c.mesa.elegidos().len(), 1);
    // El mismo otra vez: el que ya estaba, aunque este escondido.
    c.mesa.hacer(Orden::Ocultar);
    assert!(!c.mesa.poner_modelo("otra", "Casa", caja, 24, &m));
    assert_eq!(
        (c.mesa.c.modelos.len(), c.mesa.c.modelos[0].oculto),
        (1, false)
    );
    // Se elige de un clic en medio, sin que arrastrar en vacio lo mueva.
    c.mesa.elegidos.clear();
    // Lejos de los postes, que se cogen por su raya.
    let mut medio = c.m.a_pantalla(mas(p, p3(0.0, 0.0, METRO * 1.3))).unwrap();
    medio.x += 24.0;
    let fuera = Pt {
        x: medio.x + 9.0,
        y: medio.y,
    };
    c.arrastrar(medio, fuera, NADA);
    assert!(c.mesa.elegidos().is_empty());
    assert_eq!(c.mesa.c.modelos[0].origen, x.origen);
    c.clic(medio);
    assert_eq!(c.mesa.elegidos().len(), 1);
    c.arrastrar(medio, fuera, NADA);
    assert_ne!(c.mesa.c.modelos[0].origen, x.origen);
}
