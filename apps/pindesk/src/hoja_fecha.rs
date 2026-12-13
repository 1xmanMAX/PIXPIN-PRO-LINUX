//! **El selector de fecha y hora de ruedas** (Android 0.279,
//! `ui/fecha/SelectorDeFechaHora.kt`, 8-dic-2026; el usuario: «todos los
//! selectores de fecha y hora, como una rueda»). Sustituye a la hoja de
//! calendario del 21-nov: la que sale en todo PinDesk al pedir que una tarea
//! recuerde, al poner la hora de un recordatorio del chat y al dar la hora de
//! una llamada. Pintada con Direct2D y DirectWrite, como el dialogo de la
//! contrasena ([`crate::pedir_clave`]), con los colores del tema puesto
//! (`pindesk_ui::dialogo::Paleta`).
//!
//! De arriba abajo: el titulo, los atajos («En 10 min», «Mañana a las 9»…: un
//! clic lleva las ruedas alli, no cierra), **las ruedas** en una fila (el dia
//! «Hoy», «Mañana», «jue 17 dic»; la hora; los minutos; y AM o PM si el idioma
//! va con 12 horas) con dos rayas del acento en la fila del centro, el aviso
//! en rojo si lo elegido ya paso, **la pildora «Repetir: …»** (si quien abre
//! la admite) que despliega sus chips dentro de la hoja, y **el boton que
//! dice en vivo lo que va a pasar** («Recordar el 17 dic a las 08:41»), que
//! nunca acepta una hora pasada.
//!
//! Adaptado al escritorio: **la rueda del raton** (o el panel tactil) gira la
//! columna de debajo; **pulsar y arrastrar** una columna la hace rodar con el
//! raton; un clic en una fila la trae al centro. **Teclado**: ↑ ↓ giran la
//! rueda con el foco (Re Pag y Av Pag, a saltos), ← → y Tab pasan de una a
//! otra y a la pildora, Intro acepta y Esc cancela (o recoge los chips). Lo
//! que decide cada cosa esta en `pindesk_ui::selector_de_fecha`, con pruebas.
//!
//! Corre en el hilo que la llama, con su propio bucle, y vuelve con lo
//! elegido o `None`. Lo que llega mientras a otras ventanas del mismo hilo
//! que no es del raton ni del teclado (pintar, el DPI) se les devuelve al
//! salir.

#![forbid(unsafe_code)]

use anyhow::{Context, Result};
use pindesk_geom::Punto;
use pindesk_render::{Pintor, Superficie};
use pindesk_shell::overlay::{EventoOverlay, FormaCursorWin, VentanaOverlay};
use pindesk_store::Catalogo;
use pindesk_ui::dialogo::{self, Caja, Estado, Paleta};
use pindesk_ui::fecha_y_hora::{self as fy, Atajo};
use pindesk_ui::rueda_giratoria::Giro;
use pindesk_ui::selector_de_fecha::{
    self as sel, Columna, Foco, Modo, Repeticion, Respuesta, Selector, TipoDeAviso,
};
pub use pindesk_ui::selector_de_fecha::{Accion, Eleccion, Opciones};

use crate::dialogo_pintado::{self as pieza, color, rect};
use crate::overlay::Recursos;

/// El ancho de la tarjeta y su margen, en pixeles logicos.
const ANCHO: f32 = 460.0;
const MARGEN: f32 = 24.0;
/// Las filas de las ruedas que se ven (la del medio es la elegida) y su alto.
const FILAS_DE_RUEDA: i32 = 5;
const FILA: f32 = 44.0;
/// Lo que se mueve el raton pulsado antes de que cuente como arrastre.
const UMBRAL_ARRASTRE: f32 = 4.0;
/// El alto de un chip y el hueco entre chips.
const ALTO_CHIP: f32 = 30.0;
const HUECO: f32 = 8.0;

/// Lo que pide quien abre la hoja: el titulo y desde donde empieza.
pub struct Pedido<'a> {
    pub textos: &'a Catalogo,
    /// «¿Cuándo te lo recuerdo?», «¿Cuándo te llamo?»; vacio, el de la
    /// accion («Poner un recordatorio»).
    pub titulo: String,
    /// La hora que ya tenia (ms locales), si tenia.
    pub inicial: Option<i64>,
}

/// Lo que se puede pulsar.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Zona {
    Atajo(i64),
    /// Una fila de una rueda: cuantas por encima (−) o por debajo (+) de la
    /// elegida.
    Fila(Columna, i32),
    /// La rueda entera (la fila del centro y lo que no es otra fila).
    Rueda(Columna),
    Pildora,
    Chip(Repeticion),
    /// Un chip de «Cómo avisar» (Android 0.280).
    Tipo(TipoDeAviso),
    Cancelar,
    Principal,
}

/// Los textos ya traducidos.
struct Textos {
    titulo: String,
    /// Con la fila «Cómo avisar» y sin titulo propio: el titulo sigue al
    /// tipo elegido (recordar o llamar).
    titulos: Option<(String, String)>,
    /// «Cómo avisar», el nombre de cada tipo y lo que hace, y por que «Con
    /// mi voz» sale apagada.
    como_avisar: String,
    tipos: Vec<(TipoDeAviso, String, String)>,
    sin_grabacion: String,
    sel: sel::Textos,
    atajos: Vec<(Atajo, String)>,
    ya_paso: String,
    cancelar: String,
    /// «Repetir: {repeticion}» y el nombre de cada repeticion.
    repetir: String,
    repeticiones: Vec<(Repeticion, String)>,
    pista: String,
    dia: String,
    horas: String,
    minutos: String,
    am_pm: String,
}

/// El patron de una clave con sus huecos a la vista (`{dia}`…): Fluent pone
/// cada argumento donde va en ese idioma, y el selector los rellena.
fn patron(t: &Catalogo, clave: &str, huecos: &[&str]) -> String {
    let mut a = fluent_bundle::FluentArgs::new();
    for h in huecos {
        a.set(*h, format!("{{{h}}}"));
    }
    t.t_args(clave, &a)
}

/// Los textos de `fecha_y_hora` en el idioma de la app.
pub fn textos_de(t: &Catalogo) -> fy::Textos {
    let semana = |prefijo: &str| std::array::from_fn(|i| t.t(&format!("{prefijo}{i}")));
    fy::Textos {
        hoy: t.t("fecha-hoy"),
        manana: t.t("fecha-manana"),
        con_relativo: patron(t, "fecha-resumen-relativo", &["relativo", "dia", "hora"]),
        sin_relativo: patron(t, "fecha-resumen", &["dia", "hora"]),
        dia: patron(t, "fecha-dia", &["semana", "numero"]),
        dia_y_mes: patron(t, "fecha-dia-mes", &["semana", "numero", "mes"]),
        semana_corta: semana("tareas-dia-"),
        semana_larga: semana("galeria-dia-"),
        meses: std::array::from_fn(|i| t.t(&format!("fecha-mes-{}", i + 1))),
    }
}

/// Los textos del selector de ruedas en el idioma de la app.
pub fn textos_del_selector(t: &Catalogo) -> sel::Textos {
    sel::Textos {
        fecha: textos_de(t),
        fecha_corta: patron(t, "sel-fecha-corta", &["numero", "mes"]),
        am: t.t("sel-am"),
        pm: t.t("sel-pm"),
        cuando_dia_hora: patron(t, "sel-cuando-dia-hora", &["dia", "hora"]),
        cuando_hoy_hora: patron(t, "sel-cuando-hoy-hora", &["hora"]),
        cuando_manana_hora: patron(t, "sel-cuando-manana-hora", &["hora"]),
        cuando_dia: patron(t, "sel-cuando-dia", &["dia"]),
        cuando_hoy: t.t("sel-cuando-hoy"),
        cuando_manana: t.t("sel-cuando-manana"),
        cuando_hora: patron(t, "sel-cuando-hora", &["hora"]),
        boton_recordar: patron(t, "sel-boton-recordar", &["cuando"]),
        boton_llamar: patron(t, "sel-boton-llamar", &["cuando"]),
        boton_poner: patron(t, "sel-boton-poner", &["cuando"]),
    }
}

/// Si el idioma de la app va con el reloj de 24 horas (`sel-reloj`).
pub fn reloj_de_24(t: &Catalogo) -> bool {
    t.t("sel-reloj").trim() != "12"
}

impl Textos {
    fn de(p: &Pedido, o: &Opciones) -> Textos {
        let t = p.textos;
        Textos {
            titulo: if p.titulo.is_empty() {
                t.t(o.accion.clave_del_titulo(o.modo))
            } else {
                p.titulo.clone()
            },
            titulos: (o.aviso.is_some() && p.titulo.is_empty()).then(|| {
                (
                    t.t(sel::Accion::Recordar.clave_del_titulo(o.modo)),
                    t.t(sel::Accion::Llamar.clave_del_titulo(o.modo)),
                )
            }),
            como_avisar: t.t("aviso-tipo-titulo"),
            tipos: TipoDeAviso::TODOS
                .iter()
                .map(|x| (*x, t.t(x.clave()), t.t(x.clave_de_lo_que_hace())))
                .collect(),
            sin_grabacion: t.t("aviso-tipo-voz-sin-grabacion"),
            sel: textos_del_selector(t),
            atajos: Atajo::TODOS.iter().map(|a| (*a, t.t(a.clave()))).collect(),
            ya_paso: t.t("fecha-ya-paso"),
            cancelar: t.t("confirmar-cancelar"),
            repetir: patron(t, "sel-repetir", &["repeticion"]),
            repeticiones: Repeticion::TODAS
                .iter()
                .map(|r| (*r, t.t(r.clave())))
                .collect(),
            pista: t.t("sel-pista-teclado"),
            dia: t.t("sel-rueda-dia"),
            horas: t.t("fecha-rueda-horas"),
            minutos: t.t("fecha-rueda-minutos"),
            am_pm: t.t("sel-rueda-am-pm"),
        }
    }

    fn rotulo(&self, c: Columna) -> &str {
        match c {
            Columna::Dia => &self.dia,
            Columna::Hora => &self.horas,
            Columna::Minuto => &self.minutos,
            Columna::AmPm => &self.am_pm,
        }
    }

    fn repeticion(&self, r: Repeticion) -> &str {
        self.repeticiones
            .iter()
            .find(|(x, _)| *x == r)
            .map(|(_, s)| s.as_str())
            .unwrap_or_default()
    }
}

/// Una rueda pulsada: donde se pulso, los pasos ya aplicados y si ya se
/// movio lo bastante para ser un arrastre (si no, al soltar es un clic).
#[derive(Debug, Clone, Copy)]
struct Arrastre {
    columna: Columna,
    y0: f32,
    aplicados: i32,
    movido: bool,
    /// Lo corrida que tiene que verse la rueda, en filas.
    corrido: f32,
}

/// **Donde va cada cosa**, en pixeles logicos desde arriba de la tarjeta.
#[derive(Debug, Clone, Copy)]
struct Disposicion {
    atajos: Option<f32>,
    rotulos: f32,
    ruedas: f32,
    aviso: f32,
    pildora: Option<f32>,
    chips: Option<f32>,
    /// La fila «Cómo avisar»: su rotulo (y debajo los chips y lo que hace).
    tipo: Option<f32>,
    botones: f32,
    pista: f32,
    alto: f32,
}

fn disponer(s: &Selector, filas_chips: u32) -> Disposicion {
    let mut y = 58.0;
    let atajos = (s.opciones.con_atajos && s.opciones.modo == Modo::FechaYHora).then(|| {
        let a = y;
        y += 2.0 * ALTO_CHIP + HUECO + 14.0;
        a
    });
    let rotulos = y;
    y += 22.0;
    let ruedas = y;
    y += FILA * FILAS_DE_RUEDA as f32;
    let aviso = y + 6.0;
    y += 30.0;
    let pildora = s.repeticion.map(|_| {
        let p = y;
        y += 36.0;
        p
    });
    let chips = (s.repetir_abierta && pildora.is_some()).then(|| {
        let c = y + 10.0;
        y += 10.0 + filas_chips as f32 * (ALTO_CHIP + HUECO) - HUECO;
        c
    });
    let tipo = s.opciones.aviso.map(|a| {
        let t = y + 12.0;
        y += 12.0 + 20.0 + ALTO_CHIP + 6.0 + 18.0;
        if !a.hay_grabacion {
            y += 18.0;
        }
        t
    });
    y += 16.0;
    let botones = y;
    y += 48.0 + 12.0;
    let pista = y;
    y += 18.0 + 16.0;
    Disposicion {
        atajos,
        rotulos,
        ruedas,
        aviso,
        pildora,
        chips,
        tipo,
        botones,
        pista,
        alto: y,
    }
}

/// **Todo lo de la hoja** menos la ventana.
struct Abierta {
    sel: Selector,
    raton: (f32, f32),
    pulsado: Option<Zona>,
    arrastre: Option<Arrastre>,
    /// Lo que dejo el ultimo pintado para los clics, y las columnas.
    zonas: Vec<(Zona, Caja)>,
    columnas: Vec<(Columna, Caja)>,
    resto_rueda: i32,
    /// El ultimo movimiento fue con el teclado: se ensena el foco.
    teclado: bool,
    fin: Option<Option<Eleccion>>,
    paleta: Paleta,
    /// Lo que les falta a las ruedas para llegar a su sitio, la fila que
    /// ensenaban y cuando se movieron por ultima vez.
    giros: [Giro; 4],
    antes: [i64; 4],
    ultimo_giro: std::time::Instant,
    /// Las filas de chips de la repeticion que salieron al pintar.
    filas_chips: u32,
}

impl Abierta {
    fn indices(s: &Selector) -> [i64; 4] {
        let mut v = [0; 4];
        for c in s.columnas() {
            v[c.indice()] = s.indice(c);
        }
        v
    }

    /// **Las ruedas ruedan**: si una cambio (la rueda del raton, una flecha,
    /// un clic, un atajo), su tambor sale corrido lo que se movio; y cada
    /// vuelta se acerca a su sitio. Mientras se arrastra, la rueda va donde
    /// la lleva el raton. Devuelve si alguna sigue moviendose.
    fn girar_ruedas(&mut self) -> bool {
        let ahora = Self::indices(&self.sel);
        for c in self.sel.columnas() {
            let i = c.indice();
            if ahora[i] != self.antes[i] {
                let d = if c.en_bucle() {
                    pieza::pasos_en_vuelta(
                        self.antes[i] as i32,
                        ahora[i] as i32,
                        self.sel.cuantos(c) as i32,
                    )
                } else {
                    (ahora[i] - self.antes[i]).clamp(-100, 100) as i32
                };
                self.giros[i].empujar(d);
            }
        }
        self.antes = ahora;
        let ms = self.ultimo_giro.elapsed().as_millis() as u64;
        self.ultimo_giro = std::time::Instant::now();
        let mut sigue = false;
        for g in &mut self.giros {
            sigue |= g.avanzar(ms);
        }
        if let Some(a) = self.arrastre.filter(|a| a.movido) {
            self.giros[a.columna.indice()].corrido = a.corrido;
            sigue = true;
        }
        sigue
    }

    fn columna_en(&self, p: (f32, f32)) -> Option<Columna> {
        self.columnas
            .iter()
            .find(|(_, c)| c.contiene(p))
            .map(|(c, _)| *c)
    }
}

/// **Abre la hoja** para un recordatorio (con los atajos) y espera: lo
/// elegido (ms locales, en el futuro) o `None` si se cancela o no hay con
/// que pintar.
pub fn elegir(p: &Pedido) -> Option<i64> {
    let o = Opciones {
        con_atajos: true,
        ..Opciones::default()
    };
    elegir_con(p, o).map(|e| e.momento)
}

/// **Abre la hoja** con sus opciones (que se elige, que dice el boton, si se
/// deja el pasado, la repeticion y los atajos) y espera: lo elegido y la
/// repeticion, o `None`.
pub fn elegir_con(p: &Pedido, opciones: Opciones) -> Option<Eleccion> {
    let textos = Textos::de(p, &opciones);
    let ahora = pindesk_shell::entorno::ahora_local_ms();
    let s = Selector::nuevo(p.inicial, ahora, opciones, reloj_de_24(p.textos));
    let antes = Abierta::indices(&s);
    let mut st = Abierta {
        sel: s,
        raton: (-1.0, -1.0),
        pulsado: None,
        arrastre: None,
        zonas: Vec::new(),
        columnas: Vec::new(),
        resto_rueda: 0,
        teclado: false,
        fin: None,
        paleta: Paleta::actual(),
        giros: [Giro::default(); 4],
        antes,
        ultimo_giro: std::time::Instant::now(),
        filas_chips: 2,
    };
    let hecho = crate::dispositivo_perdido::con_recursos("hoja de fecha", |r| {
        if st.fin.is_some() {
            return Ok(());
        }
        abrir_ventana(r, &textos, &mut st)
    });
    if let Err(e) = hecho {
        tracing::warn!(?e, "la hoja de elegir dia y hora no se pudo abrir");
    }
    st.fin.flatten()
}

fn monitor_en(
    monitores: &pindesk_geom::monitores::DisposicionMonitores,
    p: Punto,
) -> Option<pindesk_geom::monitores::Monitor> {
    monitores
        .monitor_en(p)
        .or_else(|| monitores.principal())
        .cloned()
}

fn tamano(escala: f32, alto: f32) -> (u32, u32) {
    let s = dialogo::SOMBRA;
    (
        ((ANCHO + 2.0 * s) * escala).ceil() as u32,
        ((alto + 2.0 * s) * escala).ceil() as u32,
    )
}

/// Si un evento es de los que la ventana de debajo tiene que ver al volver.
fn es_para_luego(ev: &EventoOverlay) -> bool {
    matches!(
        ev,
        EventoOverlay::Pintar
            | EventoOverlay::CambioDpi
            | EventoOverlay::Despierta
            | EventoOverlay::Atajo(_)
    )
}

fn abrir_ventana(recursos: &Recursos, t: &Textos, st: &mut Abierta) -> Result<()> {
    let monitores = pindesk_capture::enumerar_monitores().context("sin monitores")?;
    let padre = pindesk_shell::overlay::rect_si_se_ve(pindesk_shell::overlay::ventana_delante());
    let centro = padre
        .map(|r| Punto {
            x: r.x + r.ancho as i32 / 2,
            y: r.y + r.alto as i32 / 2,
        })
        .unwrap_or_else(pindesk_shell::overlay::raton_en_pantalla);
    let monitor = monitor_en(&monitores, centro).context("sin monitor")?;
    let mut escala = monitor.escala_por_cien as f32 / 100.0;
    // Con sitio para los chips abiertos al colocarla: al abrirlos crece
    // hacia abajo sin salirse.
    let mut alto = disponer(&st.sel, st.filas_chips).alto;
    let (w, h) = tamano(escala, alto);
    let (_, h_max) = tamano(escala, alto + 2.0 * (ALTO_CHIP + HUECO) + 10.0);
    let (x, y) = pindesk_ui::pedir_clave::colocar(padre, monitor.area_trabajo, w, h_max);
    let mut marco = pindesk_geom::Rect {
        x,
        y,
        ancho: w,
        alto: h,
    };
    let mut ventana = VentanaOverlay::nueva_normal(marco, &t.titulo).context("sin ventana")?;
    let motor = recursos.motor();
    let superficie = Superficie::nueva(&motor, &recursos.d3d(), ventana.handle(), w, h)
        .context("sin superficie")?;
    ventana.poner_siempre_encima(true);
    ventana.mostrar();
    ventana.enfocar();
    poner_arrastre(&ventana, escala);

    let mut luego: Vec<(_, EventoOverlay)> = Vec::new();
    let resultado = loop {
        pindesk_shell::overlay::bombear_pendientes();
        ventana.seguir_sitio(&mut marco);
        let ahora = pindesk_shell::entorno::ahora_local_ms();
        for (hv, ev) in pindesk_shell::overlay::tomar_eventos_pendientes() {
            if hv != ventana.handle() {
                if es_para_luego(&ev) {
                    luego.push((hv, ev));
                }
                continue;
            }
            match ev {
                EventoOverlay::Cerrar => {
                    if recursos.perdido().is_some() {
                        pindesk_shell::overlay::devolver_eventos_pendientes(luego);
                        return Ok(());
                    }
                    st.fin = Some(None);
                }
                EventoOverlay::CambioDpi => {
                    let c = Punto {
                        x: marco.x + marco.ancho as i32 / 2,
                        y: marco.y + marco.alto as i32 / 2,
                    };
                    if let Some(m) = monitor_en(&monitores, c) {
                        escala = m.escala_por_cien as f32 / 100.0;
                        redimensionar(&mut ventana, &superficie, &mut marco, escala, alto);
                    }
                }
                EventoOverlay::RatonMovido(q) => {
                    st.raton = ((q.x - marco.x) as f32, (q.y - marco.y) as f32);
                    arrastrar(st, escala);
                    // La mano (`IDC_HAND`) sobre lo que se pulsa y gira.
                    let mano = st.arrastre.is_some()
                        || zona_en(st, st.raton).is_some()
                        || st.columna_en(st.raton).is_some();
                    ventana.poner_cursor(if mano {
                        FormaCursorWin::Giro
                    } else {
                        FormaCursorWin::Flecha
                    });
                }
                EventoOverlay::BotonPulsado(q) => {
                    st.raton = ((q.x - marco.x) as f32, (q.y - marco.y) as f32);
                    st.teclado = false;
                    st.pulsado = zona_en(st, st.raton);
                    st.arrastre = st.columna_en(st.raton).map(|c| {
                        st.sel.foco = Foco::Columna(c);
                        Arrastre {
                            columna: c,
                            y0: st.raton.1,
                            aplicados: 0,
                            movido: false,
                            corrido: 0.0,
                        }
                    });
                }
                EventoOverlay::BotonSoltado(q) => {
                    st.raton = ((q.x - marco.x) as f32, (q.y - marco.y) as f32);
                    let arrastrada = st.arrastre.take().is_some_and(|a| a.movido);
                    let soltado = zona_en(st, st.raton);
                    let pulsado = st.pulsado.take();
                    if !arrastrada && let Some(z) = pulsado.filter(|z| Some(*z) == soltado) {
                        pulsar(st, z, ahora);
                    }
                }
                EventoOverlay::Rueda(delta) => {
                    let pasos = fy::pasos_de_rueda(delta, &mut st.resto_rueda);
                    if pasos != 0 {
                        rodar(st, pasos);
                    }
                }
                EventoOverlay::Tecla {
                    vk,
                    shift,
                    ctrl: false,
                    alt: false,
                } => {
                    st.teclado = true;
                    match st.sel.tecla(vk, shift, ahora) {
                        Respuesta::Elegido(e) => st.fin = Some(Some(e)),
                        Respuesta::Cancelar => st.fin = Some(None),
                        Respuesta::Cambio | Respuesta::Nada => {}
                    }
                }
                _ => {}
            }
        }
        if let Some(fin) = st.fin {
            break fin;
        }
        // Los chips de repetir abiertos o cerrados cambian el alto.
        let nuevo = disponer(&st.sel, st.filas_chips).alto;
        if nuevo != alto {
            alto = nuevo;
            redimensionar(&mut ventana, &superficie, &mut marco, escala, alto);
        }
        // Se pinta en cada vuelta: tras lo que llego o, sin nada, cada pocos
        // segundos (el boton dice «hoy» o «mañana», lo pasado sale en rojo y
        // el tema de Windows pudo cambiar).
        let girando = st.girar_ruedas();
        pintar_fotograma(&superficie, recursos, escala, t, st, ahora);
        pindesk_shell::overlay::esperar_eventos(Some(if girando { 16 } else { 5_000 }));
        st.paleta = Paleta::actual();
    };
    st.fin = Some(resultado);
    drop(ventana);
    pindesk_shell::overlay::devolver_eventos_pendientes(luego);
    Ok(())
}

/// Al cambiar el DPI o el alto (los chips de repetir), la ventana y su
/// superficie se rehacen a la medida.
fn redimensionar(
    ventana: &mut VentanaOverlay,
    superficie: &Superficie,
    marco: &mut pindesk_geom::Rect,
    escala: f32,
    alto: f32,
) {
    let (w, h) = tamano(escala, alto);
    if (w, h) != (marco.ancho, marco.alto) {
        marco.ancho = w;
        marco.alto = h;
        ventana.mover(*marco);
        let _ = superficie.redimensionar(w, h);
    }
    poner_arrastre(ventana, escala);
}

/// Le dice a Windows que la franja de arriba (el titulo) arrastra la ventana.
fn poner_arrastre(ventana: &VentanaOverlay, escala: f32) {
    let s = dialogo::SOMBRA * escala;
    ventana.poner_arrastre(
        vec![pindesk_geom::marco_vivo::cubrir(
            s,
            s,
            ANCHO * escala,
            48.0 * escala,
        )],
        Vec::new(),
    );
}

fn zona_en(st: &Abierta, p: (f32, f32)) -> Option<Zona> {
    st.zonas
        .iter()
        .find(|(_, c)| c.contiene(p))
        .map(|(z, _)| *z)
}

/// El raton se movio con una rueda pulsada: pasado el umbral, la rueda va
/// con el (`selector_de_fecha::arrastre`).
fn arrastrar(st: &mut Abierta, escala: f32) {
    let Some(mut a) = st.arrastre else { return };
    let dy = st.raton.1 - a.y0;
    if !a.movido && dy.abs() < UMBRAL_ARRASTRE * escala {
        return;
    }
    a.movido = true;
    let (n, corrido) = sel::arrastre(dy, FILA * escala, a.aplicados);
    if n != 0 {
        st.sel.girar(a.columna, i64::from(n));
        a.aplicados += n;
    }
    a.corrido = corrido;
    st.arrastre = Some(a);
}

/// Lo que hace un clic en una zona.
fn pulsar(st: &mut Abierta, z: Zona, ahora: i64) {
    let s = &mut st.sel;
    match z {
        Zona::Atajo(m) => s.ir_a(m),
        Zona::Fila(c, k) => {
            s.foco = Foco::Columna(c);
            s.girar(c, i64::from(k));
        }
        Zona::Rueda(c) => s.foco = Foco::Columna(c),
        Zona::Pildora => {
            s.foco = Foco::Repetir;
            s.alternar_repetir();
        }
        Zona::Chip(r) => s.elegir_repeticion(r),
        Zona::Tipo(t) => {
            s.elegir_tipo(t);
        }
        Zona::Cancelar => st.fin = Some(None),
        // El boton apagado no tiene zona; y aun asi, el pasado no sale.
        Zona::Principal => {
            if let Some(e) = s.aceptar(ahora) {
                st.fin = Some(Some(e));
            }
        }
    }
}

/// La rueda del raton: gira la columna de debajo o, fuera de ellas, la que
/// tiene el foco.
fn rodar(st: &mut Abierta, pasos: i32) {
    let c = match (st.columna_en(st.raton), st.sel.foco) {
        (Some(c), _) | (None, Foco::Columna(c)) => c,
        (None, Foco::Repetir) => return,
    };
    st.sel.foco = Foco::Columna(c);
    st.sel.girar(c, i64::from(pasos));
}

fn pintar_fotograma(
    superficie: &Superficie,
    recursos: &Recursos,
    escala: f32,
    t: &Textos,
    st: &mut Abierta,
    ahora: i64,
) {
    let motor = recursos.motor();
    let pal = st.paleta;
    if let Ok(destino) = superficie.empezar(&motor) {
        let _ = motor.dibujar(&destino, |g: &Pintor| pintar(g, escala, &pal, t, st, ahora));
        let _ = superficie.presentar();
    }
}

/// Un color de la paleta mezclado con la tarjeta: lo tonal de las fichas.
fn tonal(pal: &Paleta, c: u32, cuanto: f32) -> u32 {
    pindesk_ui::aurora::mezclar(c, cuanto, pal.tarjeta)
}

/// Un chip redondeado (atajos y repeticiones).
fn chip(g: &Pintor, pal: &Paleta, c: Caja, rotulo: &str, elegido: bool, encima: bool, e: f32) {
    let fondo = if elegido {
        pal.acento
    } else if encima {
        tonal(pal, pal.texto, 0.12)
    } else {
        pal.chip
    };
    g.rellenar_redondeado(rect(c), c.alto / 2.0, color(fondo, 1.0));
    let tam = 13.0 * e;
    let (w, h) = g.medir_texto(rotulo, tam);
    g.texto(
        rotulo,
        c.x + (c.ancho - w) / 2.0,
        c.y + (c.alto - h) / 2.0,
        tam,
        color(if elegido { pal.sobre_acento } else { pal.texto }, 1.0),
    );
}

/// **La hoja entera**, en su estado.
fn pintar(g: &Pintor, e: f32, pal: &Paleta, t: &Textos, st: &mut Abierta, ahora: i64) {
    st.zonas.clear();
    st.columnas.clear();
    let s = dialogo::SOMBRA;
    let m = MARGEN;
    let caja = |x: f32, y: f32, w: f32, h: f32| Caja::nueva((s + x) * e, (s + y) * e, w * e, h * e);
    let dentro = ANCHO - 2.0 * m;
    let d = disponer(&st.sel, st.filas_chips);
    g.limpiar_transparente();
    pieza::tarjeta(g, pal, caja(0.0, 0.0, ANCHO, d.alto), e);
    let sel = st.sel.clone();
    let vale = sel.vale(ahora);
    let raton = st.raton;
    let encima = |c: Caja| c.contiene(raton);

    // El titulo (con «Cómo avisar», el del tipo elegido).
    let titulo = match (&t.titulos, sel.accion()) {
        (Some((_, llamar)), sel::Accion::Llamar) => llamar,
        (Some((recordar, _)), _) => recordar,
        (None, _) => &t.titulo,
    };
    g.texto_con_letra(
        titulo,
        (s + m) * e,
        (s + 20.0) * e,
        dialogo::LETRA_TITULO * e,
        dentro * e,
        &pieza::negrita(),
        color(pal.texto, 1.0),
    );

    // Los atajos: en la primera fila los de un rato (5, 10, 15 y 30 minutos
    // y una hora), en la segunda los de una hora del dia; los que no caben,
    // fuera. Un clic lleva las ruedas alli.
    if let Some(y0) = d.atajos {
        let (mut x, mut y) = (m, y0);
        let mut fila = 0;
        let mut de_un_rato = true;
        for (a, cuando) in fy::atajos(ahora) {
            let Some((_, rotulo)) = t.atajos.iter().find(|(b, _)| *b == a) else {
                continue;
            };
            let w = g.medir_texto(rotulo, 13.0 * e).0 / e + 28.0;
            if de_un_rato && a.minutos().is_none() {
                de_un_rato = false;
                fila += 1;
                x = m;
                y = y0 + ALTO_CHIP + HUECO;
            }
            if fila > 1 || x + w > m + dentro {
                continue;
            }
            let c = caja(x, y, w, ALTO_CHIP);
            chip(g, pal, c, rotulo, cuando == sel.elegido, encima(c), e);
            st.zonas.push((Zona::Atajo(cuando), c));
            x += w + HUECO;
        }
    }

    // Las ruedas, en una fila con sus pesos, y su nombre encima.
    let columnas = sel.columnas();
    let pesos: f32 = columnas.iter().map(|c| c.peso(sel.opciones.modo)).sum();
    let separacion = 6.0;
    let util = dentro - separacion * (columnas.len() as f32 - 1.0);
    let fila = FILA * e;
    let mitad = FILAS_DE_RUEDA / 2;
    let banda_y = d.ruedas + mitad as f32 * FILA;
    // La fila del centro: un fondo tonal suave y las dos rayas del acento.
    g.rellenar(
        rect(caja(m, banda_y, dentro, FILA)),
        color(tonal(pal, pal.acento, 0.08), 1.0),
    );
    for yy in [banda_y, banda_y + FILA] {
        g.linea(
            ((s + m) * e, (s + yy) * e),
            ((s + m + dentro) * e, (s + yy) * e),
            1.5 * e,
            color(pal.acento, 1.0),
        );
    }
    let mut x = m;
    for c in columnas {
        let w = util * c.peso(sel.opciones.modo) / pesos;
        let rotulo = t.rotulo(c);
        let tam_rotulo = dialogo::LETRA_NOTA * e;
        let (wr, _) = g.medir_texto(rotulo, tam_rotulo);
        g.texto(
            rotulo,
            (s + x + w / 2.0) * e - wr / 2.0,
            (s + d.rotulos) * e,
            tam_rotulo,
            color(pal.tenue, 1.0),
        );
        let caja_rueda = caja(x, d.ruedas, w, FILA * FILAS_DE_RUEDA as f32);
        let banda = caja(x, banda_y, w, FILA);
        if st.teclado && sel.foco == Foco::Columna(c) {
            pieza::anillo_de_foco(g, pal, banda, 10.0 * e, e);
        }
        let texto = |k: i32| {
            sel.fila_a(c, i64::from(k))
                .map(|i| sel.texto(c, i, &t.sel))
                .unwrap_or_default()
        };
        let tam = if c == Columna::Dia { 17.0 } else { 22.0 } * e;
        let filas = pieza::tambor(
            g,
            caja_rueda,
            fila,
            mitad,
            &st.giros[c.indice()],
            &texto,
            tam,
            color(pal.texto, 1.0),
        );
        let quieta = st.arrastre.is_none() && !st.giros[c.indice()].girando();
        for (k, f) in filas {
            if sel.fila_a(c, i64::from(k)).is_none() {
                continue;
            }
            if quieta && f.contiene(raton) {
                g.rellenar_redondeado(rect(f), 10.0 * e, color(tonal(pal, pal.texto, 0.06), 1.0));
            }
            st.zonas.push((Zona::Fila(c, k), f));
        }
        st.zonas.push((Zona::Rueda(c), caja_rueda));
        st.columnas.push((c, caja_rueda));
        x += w + separacion;
    }

    // Lo elegido ya paso: en rojo, y el boton no lo acepta.
    if !vale {
        let tam = dialogo::LETRA_NOTA * e;
        let (w, _) = g.medir_texto(&t.ya_paso, tam);
        g.texto(
            &t.ya_paso,
            (s + ANCHO / 2.0) * e - w / 2.0,
            (s + d.aviso) * e,
            tam,
            color(pal.error, 1.0),
        );
    }

    // La pildora «Repetir: …» y, desplegados, sus chips.
    if let (Some(y), Some(r)) = (d.pildora, sel.repeticion) {
        let rotulo = fy::rellenar(&t.repetir, &[("repeticion", t.repeticion(r))]);
        let tam = 13.5 * e;
        let (w, h) = g.medir_texto(&rotulo, tam);
        let ancho = w / e + 36.0;
        let c = caja((ANCHO - ancho) / 2.0, y, ancho, 36.0);
        let fondo = if encima(c) {
            tonal(pal, pal.texto, 0.12)
        } else {
            pal.chip
        };
        g.rellenar_redondeado(rect(c), c.alto / 2.0, color(fondo, 1.0));
        g.texto(
            &rotulo,
            c.x + (c.ancho - w) / 2.0,
            c.y + (c.alto - h) / 2.0,
            tam,
            color(pal.texto, 1.0),
        );
        if st.teclado && sel.foco == Foco::Repetir {
            pieza::anillo_de_foco(g, pal, c, c.alto / 2.0, e);
        }
        st.zonas.push((Zona::Pildora, c));
        if let Some(y0) = d.chips {
            // En filas centradas, tantas como hagan falta.
            let mut filas: Vec<Vec<(Repeticion, &str, f32)>> = vec![Vec::new()];
            let mut usado = 0.0;
            for (rr, nombre) in &t.repeticiones {
                let w = g.medir_texto(nombre, 13.0 * e).0 / e + 28.0;
                let ultima = filas.last_mut().expect("siempre hay una fila");
                if !ultima.is_empty() && usado + w > dentro {
                    filas.push(Vec::new());
                    usado = 0.0;
                }
                filas
                    .last_mut()
                    .expect("siempre hay una fila")
                    .push((*rr, nombre, w));
                usado += w + HUECO;
            }
            for (i, f) in filas.iter().enumerate() {
                let total: f32 = f.iter().map(|(_, _, w)| w + HUECO).sum::<f32>() - HUECO;
                let mut x = (ANCHO - total) / 2.0;
                let y = y0 + i as f32 * (ALTO_CHIP + HUECO);
                for (rr, nombre, w) in f {
                    let c = caja(x, y, *w, ALTO_CHIP);
                    chip(g, pal, c, nombre, *rr == r, encima(c), e);
                    st.zonas.push((Zona::Chip(*rr), c));
                    x += w + HUECO;
                }
            }
            st.filas_chips = filas.len() as u32;
        }
    }

    // «Cómo avisar» (Android 0.280): tres chips y, debajo, lo que hace el
    // elegido; «Con mi voz» sin grabacion, apagada y con su explicacion.
    if let (Some(y), Some(a), Some(actual)) = (d.tipo, sel.opciones.aviso, sel.tipo) {
        let tam = dialogo::LETRA_NOTA * e;
        g.texto(
            &t.como_avisar,
            (s + m) * e,
            (s + y) * e,
            tam,
            color(pal.tenue, 1.0),
        );
        let y_chips = y + 20.0;
        let anchos: Vec<f32> = t
            .tipos
            .iter()
            .map(|(_, n, _)| g.medir_texto(n, 13.0 * e).0 / e + 28.0)
            .collect();
        let total: f32 = anchos.iter().map(|w| w + HUECO).sum::<f32>() - HUECO;
        let mut x = m + ((dentro - total) / 2.0).max(0.0);
        for ((tt, nombre, _), w) in t.tipos.iter().zip(&anchos) {
            let c = caja(x, y_chips, *w, ALTO_CHIP);
            if a.se_puede(*tt) {
                chip(g, pal, c, nombre, *tt == actual, encima(c), e);
                st.zonas.push((Zona::Tipo(*tt), c));
            } else {
                g.rellenar_redondeado(rect(c), c.alto / 2.0, color(pal.chip, 0.45));
                let (w2, h2) = g.medir_texto(nombre, 13.0 * e);
                g.texto(
                    nombre,
                    c.x + (c.ancho - w2) / 2.0,
                    c.y + (c.alto - h2) / 2.0,
                    13.0 * e,
                    color(pal.tenue, 0.6),
                );
            }
            x += w + HUECO;
        }
        let mut yy = y_chips + ALTO_CHIP + 6.0;
        if let Some((_, _, hace)) = t.tipos.iter().find(|(x, _, _)| *x == actual) {
            g.texto(hace, (s + m) * e, (s + yy) * e, tam, color(pal.tenue, 1.0));
            yy += 18.0;
        }
        if !a.hay_grabacion {
            g.texto_con_letra(
                &t.sin_grabacion,
                (s + m) * e,
                (s + yy) * e,
                tam * 0.95,
                dentro * e,
                &pindesk_render::letras::Letra::de(pieza::FAMILIA),
                color(pal.tenue, 0.8),
            );
        }
    }

    // Los botones: Cancelar y el que dice lo que va a pasar.
    let cancelar_w = 120.0;
    let cancelar = caja(m, d.botones, cancelar_w, 48.0);
    let principal = caja(
        m + cancelar_w + 10.0,
        d.botones,
        dentro - cancelar_w - 10.0,
        48.0,
    );
    let pulsada = st.pulsado;
    let pulsado = |z: Zona, c: Caja| pulsada == Some(z) && encima(c);
    pieza::boton(
        g,
        pal,
        cancelar,
        &t.cancelar,
        false,
        Estado::de(false, pulsado(Zona::Cancelar, cancelar), encima(cancelar)),
        false,
        e,
        None,
    );
    pieza::boton(
        g,
        pal,
        principal,
        &sel.texto_del_boton(ahora, &t.sel),
        true,
        Estado::de(
            !vale,
            pulsado(Zona::Principal, principal),
            encima(principal),
        ),
        false,
        e,
        None,
    );
    st.zonas.push((Zona::Cancelar, cancelar));
    if vale {
        st.zonas.push((Zona::Principal, principal));
    }

    // La pista del teclado, apagada.
    let tam = dialogo::LETRA_NOTA * e;
    let (w, _) = g.medir_texto(&t.pista, tam);
    g.texto(
        &t.pista,
        (s + ANCHO / 2.0) * e - w / 2.0,
        (s + d.pista) * e,
        tam,
        color(pal.tenue, 1.0),
    );
}
