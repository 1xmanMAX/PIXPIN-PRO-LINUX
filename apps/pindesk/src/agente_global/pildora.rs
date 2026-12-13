//! **La pildora del agente**, sus cuentas (Android `BarraDelAgente.kt`,
//! `283391f6`, `e09d3635` y `d88a4744`): donde va, que mide, que zona es
//! cada boton y cuando se queda tenue. Sin Windows ni pintar: lo usa la
//! ventana de `agente_global` y se prueba solo.
//!
//! - **Una pildora vertical estrecha y alargada** ([`ANCHO`] x [`ALTO`],
//!   como la de Comet en vertical), fija abajo a la izquierda del area de
//!   trabajo del monitor (sin la barra de tareas). Arriba **encender o
//!   apagar el agente** (mantenerlo: parar solo la respuesta); en medio
//!   **«…»**, que abre la hoja para escribir; abajo **solo el microfono**,
//!   abierto o silenciado (Android 0.241). Activa crece [`CRECE`] hacia
//!   arriba.
//! - **La animacion va con un reloj** ([`Ritmo`], Android 0.241): un paso
//!   cada [`PASO_MS`], no un repintado por cada cosa que llegue (el raton
//!   moviendose encima daba uno por evento); con las animaciones de Windows
//!   quitadas, quieta.
//! - **La hoja**, a su derecha y apoyada abajo: lo ultimo que dijo, lo que
//!   hace, el «Sí / No» y la caja de escribir con el microfono de una frase
//!   y enviar. Abierta, la ventana es pildora + hoja; cerrada, solo pildora
//!   (lo transparente de una ventana tambien se come los clics).
//! - **Encima de la caja de escribir del chat** (Android: «súbela un poco
//!   sobre la barra del chat»): si la pildora la pisaria, sube hasta quedar
//!   encima, con aire ([`subir_sobre`]).
//! - **Tenue mientras no se usa** ([`Tenue`]): en reposo, sin el raton
//!   encima, sin pregunta ni hoja abierta, a los [`TENUE_TRAS_MS`] baja a
//!   [`ALFA_TENUE`]; el raton encima, un clic o que el agente se ponga a lo
//!   suyo la devuelven entera.

use pindesk_geom::Rect;

/// Lo que mide la pildora en reposo, en pixeles logicos (Android: 36 x 136
/// dp; en el PC un poco mas ancha para el raton).
pub const ANCHO: f32 = 40.0;
pub const ALTO: f32 = 144.0;
/// Lo que crece hacia arriba cuando escucha, piensa o habla.
pub const CRECE: f32 = 20.0;
/// La separacion de los cantos del area de trabajo.
pub const MARGEN: f32 = 8.0;
/// El aire entre la pildora y la caja de escribir del chat.
pub const AIRE_SOBRE_EL_CHAT: f32 = 10.0;
/// Los botones redondos de arriba y abajo.
pub const BOTON: f32 = 30.0;

/// La hoja: su ancho, su alto y la separacion de la pildora.
pub const HOJA_ANCHO: f32 = 380.0;
pub const HOJA_ALTO: f32 = 232.0;
pub const HUECO: f32 = 8.0;
/// La caja de escribir de la hoja, abajo, con sus dos botones.
pub const CAJA_ALTO: f32 = 38.0;

/// **Tenue mientras no se toca** (Android `PildoraDelAgente.ALFA_TENUE` y
/// `TENUE_TRAS_MS`).
pub const ALFA_TENUE: f32 = 0.38;
pub const TENUE_TRAS_MS: u64 = 3_500;
/// Lo que tarda en bajar o volver (la animacion de Android, 450 ms).
pub const FUNDIDO_MS: f32 = 450.0;

/// El tamano de la ventana, en pixeles logicos: la pildora (con lo que crece)
/// y, abierta, la hoja.
pub fn tamano(hoja: bool) -> (f32, f32) {
    let alto_pildora = ALTO + CRECE;
    if hoja {
        (ANCHO + HUECO + HOJA_ANCHO, alto_pildora.max(HOJA_ALTO))
    } else {
        (ANCHO, alto_pildora)
    }
}

/// El aire entre la barra de lo que suena y la pildora, encima (Android
/// `SitioDeLaPildora.AIRE_SOBRE_LA_BARRA`).
pub const AIRE_SOBRE_LA_BARRA: f32 = 4.0;

/// **Donde va la ventana**, en pixeles fisicos: abajo a la izquierda de
/// `trabajo` (el area de trabajo del monitor) o, si pisaria `chat` (la caja
/// de escribir del chat en pantalla), encima de ella.
/// Y ademas **encima de la barra de lo que suena** del chat (`barra`, en
/// pantalla) si la pisaria (Android 5d896e2f, 29-nov-2026): la
/// barra va a todo el ancho y la pildora, justo encima.
pub fn marco(
    trabajo: Rect,
    escala: f32,
    hoja: bool,
    chat: Option<Rect>,
    barra: Option<Rect>,
) -> Rect {
    let (w, h) = tamano(hoja);
    let (ancho, alto) = ((w * escala).round() as u32, (h * escala).round() as u32);
    let margen = (MARGEN * escala).round() as i32;
    let x = trabajo.x + margen;
    let abajo = trabajo.y + trabajo.alto as i32 - margen;
    let abajo = match chat {
        Some(c) => subir_sobre(
            x,
            ancho,
            abajo,
            alto,
            c,
            (AIRE_SOBRE_EL_CHAT * escala) as i32,
        ),
        None => abajo,
    };
    let abajo = pindesk_ui::reproductor::techo_sobre_la_barra(
        x,
        ancho,
        abajo,
        barra,
        (AIRE_SOBRE_LA_BARRA * escala).round() as u32,
    );
    // Nunca por encima del area de trabajo.
    let y = (abajo - alto as i32).max(trabajo.y);
    Rect { x, y, ancho, alto }
}

/// **Sube la pildora sobre la caja del chat** si la pisaria: `x`/`ancho`
/// son los suyos, `abajo` donde acabaria y `alto` lo que mide. Si no la
/// pisa, se queda donde estaba.
pub fn subir_sobre(x: i32, ancho: u32, abajo: i32, alto: u32, chat: Rect, aire: i32) -> i32 {
    let arriba = abajo - alto as i32;
    let cruza_x = x < chat.x + chat.ancho as i32 && chat.x < x + ancho as i32;
    let cruza_y = arriba < chat.y + chat.alto as i32 && chat.y < abajo;
    if cruza_x && cruza_y {
        abajo.min(chat.y - aire)
    } else {
        abajo
    }
}

/// Un rectangulo en pixeles logicos dentro de la ventana.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zona {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
}

impl Zona {
    pub fn dentro(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 <= self.x + self.ancho && p.1 >= self.y && p.1 <= self.y + self.alto
    }
}

/// **Las zonas de la ventana**, en pixeles logicos y desde su esquina de
/// arriba a la izquierda.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zonas {
    /// La pildora entera (con lo que crece, si esta activa).
    pub pildora: Zona,
    /// Arriba: parar a la IA, o terminar.
    pub arriba: Zona,
    /// En medio: «…», la hoja.
    pub menu: Zona,
    /// Abajo: el microfono (alargado si esta activa).
    pub micro: Zona,
    /// La hoja, si esta abierta.
    pub hoja: Option<Hoja>,
}

/// Las zonas de la hoja.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hoja {
    pub marco: Zona,
    /// Lo que dice (lo ultimo, lo que hace, lo oido).
    pub texto: Zona,
    /// El «Sí» y el «No» de una pregunta.
    pub si: Zona,
    pub no: Zona,
    /// Cerrar la hoja.
    pub cerrar: Zona,
    /// **«Marcar zona»** (Android 0.280, asistente de estudio): elegir con
    /// el recorte de la captura la zona por la que se pregunta; marcada, la
    /// quita.
    pub zona: Zona,
    pub caja: Zona,
    /// El microfono de una frase (mantener para hablar).
    pub hablar: Zona,
    pub enviar: Zona,
}

/// **Las zonas** con la hoja abierta o no y la pildora activa o no.
pub fn zonas(hoja: bool, activa: bool) -> Zonas {
    let (_, alto_ventana) = tamano(hoja);
    let alto = if activa { ALTO + CRECE } else { ALTO };
    let pildora = Zona {
        x: 0.0,
        y: alto_ventana - alto,
        ancho: ANCHO,
        alto,
    };
    let lado = BOTON;
    let x = (ANCHO - lado) / 2.0;
    let arriba = Zona {
        x,
        y: pildora.y + (ANCHO - lado) / 2.0,
        ancho: lado,
        alto: lado,
    };
    let alto_micro = if activa { 56.0 } else { lado };
    let micro = Zona {
        x,
        y: pildora.y + pildora.alto - (ANCHO - lado) / 2.0 - alto_micro,
        ancho: lado,
        alto: alto_micro,
    };
    let menu = Zona {
        x: 0.0,
        y: arriba.y + arriba.alto,
        ancho: ANCHO,
        alto: (micro.y - (arriba.y + arriba.alto)).max(0.0),
    };
    let hoja = hoja.then(|| {
        let marco = Zona {
            x: ANCHO + HUECO,
            y: alto_ventana - HOJA_ALTO,
            ancho: HOJA_ANCHO,
            alto: HOJA_ALTO,
        };
        let r = 12.0;
        let caja = Zona {
            x: marco.x + r,
            y: marco.y + marco.alto - r - CAJA_ALTO,
            ancho: marco.ancho - 2.0 * r - 2.0 * (CAJA_ALTO + 6.0),
            alto: CAJA_ALTO,
        };
        let hablar = Zona {
            x: caja.x + caja.ancho + 6.0,
            y: caja.y,
            ancho: CAJA_ALTO,
            alto: CAJA_ALTO,
        };
        let enviar = Zona {
            x: hablar.x + hablar.ancho + 6.0,
            ..hablar
        };
        let fila = 30.0;
        let no = Zona {
            x: marco.x + marco.ancho - r - 72.0,
            y: caja.y - 8.0 - fila,
            ancho: 72.0,
            alto: fila,
        };
        let si = Zona {
            x: no.x - 8.0 - 72.0,
            ..no
        };
        let cerrar = Zona {
            x: marco.x + marco.ancho - 6.0 - 26.0,
            y: marco.y + 6.0,
            ancho: 26.0,
            alto: 26.0,
        };
        let zona = Zona {
            x: cerrar.x - 4.0 - cerrar.ancho,
            ..cerrar
        };
        let texto = Zona {
            x: marco.x + r,
            y: marco.y + 34.0,
            ancho: marco.ancho - 2.0 * r,
            alto: (no.y - 6.0 - (marco.y + 34.0)).max(0.0),
        };
        Hoja {
            marco,
            texto,
            si,
            no,
            cerrar,
            zona,
            caja,
            hablar,
            enviar,
        }
    });
    Zonas {
        pildora,
        arriba,
        menu,
        micro,
        hoja,
    }
}

/// **Cuando se queda tenue**: se le dice cada vuelta si esta en reposo (sin
/// raton encima, sin pregunta, sin hoja, sin hacer nada) y da el alfa de
/// ahora, con su fundido.
#[derive(Debug, Clone, Copy)]
pub struct Tenue {
    /// Desde cuando esta en reposo (ms del reloj de quien llama).
    reposo_desde: Option<u64>,
    alfa: f32,
    ultimo_ms: u64,
}

impl Default for Tenue {
    fn default() -> Self {
        Tenue {
            reposo_desde: None,
            alfa: 1.0,
            ultimo_ms: 0,
        }
    }
}

impl Tenue {
    /// El alfa de ahora (`ahora_ms` del mismo reloj siempre).
    pub fn alfa(&mut self, reposo: bool, ahora_ms: u64) -> f32 {
        let paso = ahora_ms.saturating_sub(self.ultimo_ms) as f32;
        self.ultimo_ms = ahora_ms;
        if !reposo {
            self.reposo_desde = None;
        } else if self.reposo_desde.is_none() {
            self.reposo_desde = Some(ahora_ms);
        }
        let tenue = self
            .reposo_desde
            .is_some_and(|d| ahora_ms.saturating_sub(d) >= TENUE_TRAS_MS);
        let meta = if tenue { ALFA_TENUE } else { 1.0 };
        // Volver entera es al instante (se va a usar); bajar, con fundido.
        if meta > self.alfa {
            self.alfa = meta;
        } else {
            let d = (1.0 - ALFA_TENUE) * (paso / FUNDIDO_MS).min(1.0);
            self.alfa = (self.alfa - d).max(meta);
        }
        self.alfa
    }

    /// Si esta bajando o aun no ha llegado (pide vueltas seguidas).
    pub fn moviendose(&self) -> bool {
        self.alfa > ALFA_TENUE && self.reposo_desde.is_some()
    }
}

/// **Cada cuanto se mueve la animacion** (Android `PildoraDelAgente.PASO_MS`:
/// unos 30 pasos por segundo).
pub const PASO_MS: u64 = 33;
/// Lo que duerme sin nada que mover.
pub const REPOSO_MS: u64 = 250;

/// **El reloj de la animacion** (Android 0.241, «la animacion va con un
/// reloj, no pidiendo un fotograma en cada vsync»): se pinta al llegar algo
/// que cambia lo que se ve (un clic, una tecla, lo que despierta la
/// ventana) y, mientras algo se mueve, un paso cada [`PASO_MS`]; el raton
/// que solo se mueve encima espera al paso.
///
/// Los pasos van en la rejilla del reloj comun del proceso (3-dic-2026,
/// `pindesk_sistema::reloj_decorativo`, Android `RelojDecorativo`): `ahora`
/// es su [`ahora_ms`](pindesk_sistema::reloj_decorativo::ahora_ms), y la
/// pildora despierta a la vez que el giro del chat o la grabadora.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ritmo {
    ultimo: Option<u64>,
}

impl Ritmo {
    /// **Si toca pintar** en `ahora` (ms): `nuevo`, llego algo que cambia lo
    /// que se ve; `animando`, algo se mueve.
    pub fn pintar(&mut self, ahora: u64, nuevo: bool, animando: bool) -> bool {
        // Otro paso de la rejilla, aunque se despierte un poco antes o
        // despues de su instante.
        let vencido = self.ultimo.is_none_or(|u| ahora / PASO_MS != u / PASO_MS);
        let si = nuevo || (animando && vencido) || self.ultimo.is_none();
        if si {
            self.ultimo = Some(ahora);
        }
        si
    }

    /// **Cuanto dormir** hasta el proximo paso (o el reposo, sin nada que
    /// mover).
    pub fn dormir_ms(&self, ahora: u64, animando: bool) -> u64 {
        if !animando {
            return REPOSO_MS;
        }
        match self.ultimo {
            Some(_) => u64::from(pindesk_sistema::reloj_decorativo::hasta_el_paso(
                ahora,
                PASO_MS as u32,
            )),
            None => 1,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const TRABAJO: Rect = Rect {
        x: 0,
        y: 0,
        ancho: 1920,
        alto: 1040,
    };

    #[test]
    fn va_abajo_a_la_izquierda_del_area_de_trabajo() {
        let m = marco(TRABAJO, 1.0, false, None, None);
        assert_eq!(m.x, 8);
        assert_eq!(m.y + m.alto as i32, 1040 - 8);
        assert_eq!(m.ancho, ANCHO as u32);
        // Con la hoja crece a la derecha, apoyada abajo igual.
        let h = marco(TRABAJO, 1.5, true, None, None);
        assert_eq!(h.x, 12);
        assert_eq!(h.y + h.alto as i32, 1040 - 12);
        assert!(h.ancho > m.ancho);
    }

    #[test]
    fn sube_sobre_la_caja_del_chat_si_la_pisa() {
        // La caja de escribir del chat, abajo a la izquierda.
        let chat = Rect {
            x: 0,
            y: 960,
            ancho: 900,
            alto: 64,
        };
        let m = marco(TRABAJO, 1.0, false, Some(chat), None);
        assert_eq!(m.y + m.alto as i32, 960 - AIRE_SOBRE_EL_CHAT as i32);
        // Un chat a la derecha no la mueve.
        let lejos = Rect { x: 1000, ..chat };
        let n = marco(TRABAJO, 1.0, false, Some(lejos), None);
        assert_eq!(n.y + n.alto as i32, 1040 - 8);
    }

    #[test]
    fn la_pildora_sube_encima_de_la_barra_de_lo_que_suena() {
        // La barra a todo el ancho del chat, abajo; la pildora la pisaria.
        let barra = Rect {
            x: 0,
            y: 980,
            ancho: 900,
            alto: 46,
        };
        let m = marco(TRABAJO, 1.0, false, None, Some(barra));
        assert_eq!(m.y + m.alto as i32, 980 - AIRE_SOBRE_LA_BARRA as i32);
        // Una barra a la derecha no la mueve.
        let lejos = Rect { x: 1000, ..barra };
        let n = marco(TRABAJO, 1.0, false, None, Some(lejos));
        assert_eq!(n.y + n.alto as i32, 1040 - 8);
    }

    #[test]
    fn las_zonas_no_se_pisan_y_caben() {
        for (hoja, activa) in [(false, false), (false, true), (true, false), (true, true)] {
            let z = zonas(hoja, activa);
            let (w, h) = tamano(hoja);
            assert!(z.arriba.y + z.arriba.alto <= z.menu.y + 0.01);
            assert!(z.menu.y + z.menu.alto <= z.micro.y + 0.01);
            assert!(z.micro.y + z.micro.alto <= z.pildora.y + z.pildora.alto);
            assert!(z.pildora.y >= 0.0 && z.pildora.y + z.pildora.alto <= h + 0.01);
            if let Some(o) = z.hoja {
                assert!(o.marco.x >= ANCHO && o.marco.x + o.marco.ancho <= w + 0.01);
                assert!(o.caja.x + o.caja.ancho <= o.hablar.x);
                assert!(o.hablar.x + o.hablar.ancho <= o.enviar.x);
                assert!(o.si.x + o.si.ancho <= o.no.x);
                assert!(o.texto.y + o.texto.alto <= o.si.y);
                // «Marcar zona», arriba junto a cerrar, sin pisarlo.
                assert!(o.zona.x + o.zona.ancho <= o.cerrar.x);
                assert!(o.zona.x > o.marco.x + o.marco.ancho / 2.0);
            }
        }
    }

    #[test]
    fn se_queda_tenue_en_reposo_y_vuelve_al_instante() {
        let mut t = Tenue::default();
        assert_eq!(t.alfa(true, 0), 1.0);
        assert_eq!(t.alfa(true, TENUE_TRAS_MS - 1), 1.0);
        // Baja con su fundido hasta el tenue.
        let mut a = 1.0;
        for k in 0..20 {
            a = t.alfa(true, TENUE_TRAS_MS + k * 50);
        }
        assert!((a - ALFA_TENUE).abs() < 1e-6);
        // El raton encima: entera ya.
        assert_eq!(t.alfa(false, TENUE_TRAS_MS + 2_000), 1.0);
    }

    #[test]
    fn la_animacion_va_al_paso_del_reloj_y_no_de_cada_evento() {
        let mut r = Ritmo::default();
        // Lo primero se pinta siempre.
        assert!(r.pintar(0, false, true));
        // El raton moviendose encima (sin nada nuevo) no pinta antes del paso.
        assert!(!r.pintar(5, false, true));
        assert!(!r.pintar(20, false, true));
        assert_eq!(r.dormir_ms(20, true), PASO_MS - 20);
        assert!(r.pintar(PASO_MS, false, true));
        // Un clic o lo que despierta la ventana, ya.
        assert!(r.pintar(PASO_MS + 2, true, true));
        // Sin nada que mover, se duerme el reposo y no se repinta solo.
        assert!(!r.pintar(1_000, false, false));
        assert_eq!(r.dormir_ms(1_000, false), REPOSO_MS);
        // En la rejilla comun: pintado en el 40, el paso siguiente empieza
        // en el 66 aunque no hayan pasado 33 ms.
        let mut r = Ritmo::default();
        assert!(r.pintar(40, false, true));
        assert_eq!(r.dormir_ms(40, true), 2 * PASO_MS - 40);
        assert!(r.pintar(2 * PASO_MS, false, true));
        // Unos 30 pasos por segundo.
        let mut r = Ritmo::default();
        let pasos = (0..1_000u64).filter(|t| r.pintar(*t, false, true)).count();
        assert!((29..=31).contains(&pasos), "{pasos}");
    }
}
