//! **Como se pinta la ventana de entrar y la hoja «Función Pro»**
//! (15-nov-2026). Las medidas, los colores y los estados salen de
//! `pindesk_ui::entrar` (alli estan probados); aqui solo se mide el texto con
//! DirectWrite, se colocan las piezas en una columna centrada y se pintan.
//!
//! Cada pantalla es una lista de piezas (el logo, el titulo, los botones, la
//! caja del correo, los seis cuadros...) con su alto y el hueco de antes; la
//! columna se centra en alto entre «Volver» y el pie (la politica y «Salir de
//! PinDesk»). Lo que se pulsa se apunta en [`Zonas`], en el orden del
//! tabulador.

use std::time::Instant;

use fluent_bundle::FluentArgs;
use pindesk_render::icono::{Icono, Pintura, TrazoIcono, material as mi};
use pindesk_render::letras::{Letra, SIN_PARTIR};
use pindesk_render::{Color, Pintor, RectF};
use pindesk_store::Catalogo;
use pindesk_ui::aurora;
use pindesk_ui::entrar::{self as en, Caja, Paso, Tema, Tipo};

use super::{Accion, FormCorreo, Linea, Ocupa, Que, explicacion, nombre_de};
use crate::caja_texto::{self, CajaLinea};
use crate::ventanita::Botones;

/// Lo que hay que pintar.
pub(super) struct Vista<'a> {
    pub que: Que,
    pub paso: Paso,
    pub linea: &'a Linea,
    pub form: Option<&'a FormCorreo>,
    pub caja: &'a CajaLinea,
    pub codigo: &'a en::Codigo,
    /// Lo que fue mal en el paso del correo o del codigo.
    pub error: Option<&'a str>,
    pub foco: Option<Accion>,
    /// El anillo de foco se ve solo tras usar el teclado (como
    /// `:focus-visible`): con el raton no estorba.
    pub foco_visible: bool,
    pub pulsado: Option<Accion>,
    pub ocupado: Option<Ocupa>,
    pub esperando: bool,
    pub t: &'a Catalogo,
    pub ahora: Instant,
    /// Para el circulo que gira.
    pub ms: u64,
}

/// Lo que deja el pintado para el raton y el teclado.
#[derive(Default)]
pub(super) struct Zonas {
    pub botones: Botones<Accion>,
    /// Lo enfocable, en el orden del tabulador.
    pub orden: Vec<Accion>,
    /// La accion principal de la pantalla (Intro sin nada enfocado).
    pub principal: Option<Accion>,
    /// Hay algo que se mueve (el circulo): repintar seguido.
    pub anima: bool,
}

fn c(rgb: u32) -> Color {
    crate::caja_dibujo::hex(rgb)
}

fn caja_rect(k: Caja) -> RectF {
    RectF {
        x: k.x,
        y: k.y,
        ancho: k.ancho,
        alto: k.alto,
    }
}

const SEMI: Letra<'static> = Letra {
    familia: "Segoe UI Semibold",
    negrita: false,
    cursiva: false,
    interlineado: None,
};

fn medir(p: &Pintor, s: &str, tam: f32, semi: bool) -> (f32, f32) {
    if semi {
        p.medir_con_letra(s, tam, SIN_PARTIR, &SEMI)
    } else {
        p.medir_texto(s, tam)
    }
}

fn escribir(p: &Pintor, s: &str, x: f32, y: f32, tam: f32, semi: bool, color: Color) {
    if semi {
        p.texto_con_letra(s, x, y, tam, SIN_PARTIR, &SEMI, color);
    } else {
        p.texto(s, x, y, tam, color);
    }
}

// ------------------------------------------------------------------ iconos

const fn relleno(d: &'static str) -> TrazoIcono {
    TrazoIcono {
        d,
        relleno: Pintura::Actual,
        trazo: Pintura::Nada,
        grosor: 0.0,
        extremo_redondo: false,
        union_redonda: false,
        opacidad: 1.0,
        par_impar: false,
        matriz: None,
        mascara: None,
    }
}

const VISTA_G: (f32, f32, f32, f32) = (0.0, 0.0, 48.0, 48.0);
const VISTA: (f32, f32, f32, f32) = (0.0, 0.0, 24.0, 24.0);

/// La «G» de Google, una pieza por color (los iconos llevan un color cada
/// uno: `currentColor`).
const G: [(Icono, u32); 4] = [
    (
        Icono {
            vista: VISTA_G,
            trazos: &[relleno(
                "M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z",
            )],
        },
        0xEA4335,
    ),
    (
        Icono {
            vista: VISTA_G,
            trazos: &[relleno(
                "M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z",
            )],
        },
        0x4285F4,
    ),
    (
        Icono {
            vista: VISTA_G,
            trazos: &[relleno(
                "M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z",
            )],
        },
        0xFBBC05,
    ),
    (
        Icono {
            vista: VISTA_G,
            trazos: &[relleno(
                "M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z",
            )],
        },
        0x34A853,
    ),
];

/// `mail_outline` de Material.
const CORREO: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M20 4H4c-1.1 0-1.99.9-1.99 2L2 18c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V6c0-1.1-.9-2-2-2zm0 14H4V8l8 5 8-5v10zm-8-7L4 6h16l-8 5z",
    )],
};

/// `error_outline` de Material.
const ERROR: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M11 15h2v2h-2zm0-8h2v6h-2zm.99-5C6.47 2 2 6.48 2 12s4.47 10 9.99 10C17.52 22 22 17.52 22 12S17.52 2 11.99 2zM12 20c-4.42 0-8-3.58-8-8s3.58-8 8-8 8 3.58 8 8-3.58 8-8 8z",
    )],
};

/// La estrella de «Función Pro».
const ESTRELLA: Icono = Icono {
    vista: VISTA,
    trazos: &[relleno(
        "M12 2l2.4 7.2H22l-6 4.5 2.3 7.3-6.3-4.6-6.3 4.6 2.3-7.3-6-4.5h7.6z",
    )],
};

fn logo_google(p: &Pintor, caja: RectF) {
    for (icono, color) in &G {
        p.icono(icono, caja, c(*color));
    }
}

/// **El circulo que gira** (`entrar::giro`).
fn circulo(p: &Pintor, centro: (f32, f32), radio: f32, grosor: f32, color: Color, ms: u64) {
    let (inicio, barrido) = en::giro(ms);
    let puntos = en::puntos_del_arco(centro, radio, inicio, barrido, 32);
    p.polilinea(&puntos, grosor, color);
}

/// Un rectangulo redondeado con borde de `grosor` (el borde por fuera del
/// relleno, todo dentro de `caja`).
fn con_borde(p: &Pintor, caja: Caja, radio: f32, fondo: u32, borde: u32, grosor: f32) {
    p.rellenar_redondeado(caja_rect(caja), radio, c(borde));
    p.rellenar_redondeado(
        caja_rect(caja.crecida(-grosor)),
        (radio - grosor).max(0.0),
        c(fondo),
    );
}

/// **El anillo de foco** alrededor de `caja`: el color de foco y, entre los
/// dos, el fondo (se pinta antes que lo enfocado).
fn anillo(p: &Pintor, tema: &Tema, caja: Caja, radio: f32, e: f32) {
    let fuera = en::ANILLO * e + en::SEPARA_ANILLO * e;
    p.rellenar_redondeado(caja_rect(caja.crecida(fuera)), radio + fuera, c(tema.foco));
    let medio = en::SEPARA_ANILLO * e;
    p.rellenar_redondeado(caja_rect(caja.crecida(medio)), radio + medio, c(tema.fondo));
}

// ------------------------------------------------------------------ parrafos

/// Un texto partido en renglones para pintarlos centrados.
struct Parrafo {
    renglones: Vec<String>,
    tam: f32,
    semi: bool,
    alto_renglon: f32,
    color: u32,
}

impl Parrafo {
    fn nuevo(p: &Pintor, texto: &str, tam: f32, ancho: f32, semi: bool, color: u32) -> Self {
        let renglones = en::renglones(texto, ancho, |s| medir(p, s, tam, semi).0);
        Parrafo {
            renglones,
            tam,
            semi,
            alto_renglon: medir(p, "Ág", tam, semi).1,
            color,
        }
    }

    fn alto(&self) -> f32 {
        self.renglones.len() as f32 * self.alto_renglon
    }

    fn pintar(&self, p: &Pintor, centro: f32, y: f32) {
        for (i, r) in self.renglones.iter().enumerate() {
            let w = medir(p, r, self.tam, self.semi).0;
            escribir(
                p,
                r,
                centro - w / 2.0,
                y + i as f32 * self.alto_renglon,
                self.tam,
                self.semi,
                c(self.color),
            );
        }
    }
}

// ------------------------------------------------------------------ piezas

#[derive(Clone, Copy, PartialEq, Eq)]
enum IconoBoton {
    Nada,
    Google,
    Correo,
}

struct Boton {
    accion: Accion,
    tipo: Tipo,
    rotulo: String,
    icono: IconoBoton,
    apagado: bool,
    /// Esperando: el circulo en vez del icono, sin poder pulsarlo.
    ocupado: bool,
}

impl Boton {
    fn nuevo(accion: Accion, tipo: Tipo, rotulo: String) -> Self {
        Boton {
            accion,
            tipo,
            rotulo,
            icono: IconoBoton::Nada,
            apagado: false,
            ocupado: false,
        }
    }

    fn con_icono(mut self, i: IconoBoton) -> Self {
        self.icono = i;
        self
    }

    fn apagado_si(mut self, si: bool) -> Self {
        self.apagado = si;
        self
    }

    fn ocupado_si(mut self, si: bool) -> Self {
        self.ocupado = si;
        self
    }
}

enum Pieza {
    Logo(f32),
    Listo,
    Chip(String),
    Texto(Parrafo),
    Botones(Vec<Boton>),
    /// Un boton de solo texto, centrado y a su medida («Cancelar»).
    BotonSuelto(Boton),
    Campo,
    Cuadros,
    /// Un aviso (con el icono de error si lo es), centrado o a la izquierda.
    Mensaje {
        parrafo: Parrafo,
        error: bool,
        izquierda: bool,
    },
    /// «Reenviar en 0:42 · Otro correo».
    Enlaces(Vec<(Option<Accion>, String)>),
}

/// Lo que mide el hueco del icono de un aviso (16 + 6).
const SANGRIA_AVISO: f32 = 22.0;

struct Pintando<'p, 'a, 'z> {
    p: &'p Pintor<'p>,
    v: &'a Vista<'a>,
    z: &'z mut Zonas,
    tema: Tema,
    e: f32,
    x: f32,
    ancho: f32,
}

impl Pintando<'_, '_, '_> {
    fn alto_de(&self, pieza: &Pieza) -> f32 {
        let e = self.e;
        match pieza {
            Pieza::Logo(l) => l * e,
            Pieza::Listo => en::LOGO * e,
            Pieza::Chip(_) => 28.0 * e,
            Pieza::Texto(t) => t.alto(),
            Pieza::Botones(b) => {
                en::alto_de_apilados(b.len(), en::ALTO_BOTON * e, en::HUECO_BOTONES * e)
            }
            Pieza::BotonSuelto(_) => 32.0 * e,
            Pieza::Campo => {
                medir(self.p, "Ág", en::LETRA_ETIQUETA * e, true).1 + 8.0 * e + en::ALTO_BOTON * e
            }
            Pieza::Cuadros => en::CUADRO.1 * e,
            Pieza::Mensaje { parrafo, .. } => parrafo.alto(),
            Pieza::Enlaces(_) => medir(self.p, "Ág", 13.0 * e, true).1,
        }
    }

    fn pintar(&mut self, pieza: &Pieza, y: f32) {
        let (p, e) = (self.p, self.e);
        let centro = self.x + self.ancho / 2.0;
        match pieza {
            Pieza::Logo(l) => {
                let lado = l * e;
                p.logo_pindesk(RectF {
                    x: centro - lado / 2.0,
                    y,
                    ancho: lado,
                    alto: lado,
                });
            }
            Pieza::Listo => {
                let lado = en::LOGO * e;
                p.icono(
                    &mi::CHECK_CIRCLE,
                    RectF {
                        x: centro - lado / 2.0,
                        y,
                        ancho: lado,
                        alto: lado,
                    },
                    c(self.tema.exito),
                );
            }
            Pieza::Chip(s) => {
                let tam = 13.0 * e;
                let (w, h) = medir(p, s, tam, true);
                let ancho = 12.0 * e + 14.0 * e + 6.0 * e + w + 12.0 * e;
                let caja = RectF {
                    x: centro - ancho / 2.0,
                    y,
                    ancho,
                    alto: 28.0 * e,
                };
                p.rellenar_redondeado(
                    caja,
                    14.0 * e,
                    c(aurora::mezclar(self.tema.dorado, 0.14, self.tema.fondo)),
                );
                p.icono(
                    &ESTRELLA,
                    RectF {
                        x: caja.x + 12.0 * e,
                        y: y + 7.0 * e,
                        ancho: 14.0 * e,
                        alto: 14.0 * e,
                    },
                    c(self.tema.dorado),
                );
                escribir(
                    p,
                    s,
                    caja.x + 32.0 * e,
                    y + (caja.alto - h) / 2.0,
                    tam,
                    true,
                    c(self.tema.dorado),
                );
            }
            Pieza::Texto(t) => t.pintar(p, centro, y),
            Pieza::Botones(lista) => {
                let cajas = en::apilados(
                    self.x,
                    y,
                    self.ancho,
                    lista.len(),
                    en::ALTO_BOTON * e,
                    en::HUECO_BOTONES * e,
                );
                for (b, k) in lista.iter().zip(cajas) {
                    self.boton(b, k);
                }
            }
            Pieza::BotonSuelto(b) => {
                let k = self.caja_de_texto(b, centro, y);
                self.boton(b, k);
            }
            Pieza::Campo => self.campo(y),
            Pieza::Cuadros => self.cuadros(y),
            Pieza::Mensaje {
                parrafo,
                error,
                izquierda,
            } => {
                let sangria = if *error { SANGRIA_AVISO * e } else { 0.0 };
                let anchos: Vec<f32> = parrafo
                    .renglones
                    .iter()
                    .map(|r| medir(p, r, parrafo.tam, false).0)
                    .collect();
                let w_max = anchos.iter().copied().fold(0.0, f32::max);
                // A la izquierda, desde el margen; centrado, el bloque (el
                // icono y el renglon mas ancho) en medio y cada renglon
                // centrado en el.
                let izq = if *izquierda {
                    self.x
                } else {
                    centro - (w_max + sangria) / 2.0
                };
                if *error {
                    p.icono(
                        &ERROR,
                        RectF {
                            x: izq,
                            y: y + (parrafo.alto_renglon - 16.0 * e) / 2.0,
                            ancho: 16.0 * e,
                            alto: 16.0 * e,
                        },
                        c(self.tema.error),
                    );
                }
                for (i, (r, w)) in parrafo.renglones.iter().zip(anchos).enumerate() {
                    let rx = if *izquierda {
                        izq + sangria
                    } else {
                        izq + sangria + (w_max - w) / 2.0
                    };
                    let ry = y + i as f32 * parrafo.alto_renglon;
                    p.texto(r, rx, ry, parrafo.tam, c(parrafo.color));
                }
            }
            Pieza::Enlaces(lista) => {
                let tam = 13.0 * e;
                let punto = " · ";
                let anchos: Vec<f32> = lista
                    .iter()
                    .map(|(_, s)| medir(p, s, tam, true).0)
                    .collect();
                let w_punto = medir(p, punto, tam, false).0;
                let total: f32 =
                    anchos.iter().sum::<f32>() + w_punto * lista.len().saturating_sub(1) as f32;
                let mut x = centro - total / 2.0;
                for (i, ((a, s), w)) in lista.iter().zip(anchos).enumerate() {
                    if i > 0 {
                        p.texto(punto, x, y, tam, c(self.tema.tenue));
                        x += w_punto;
                    }
                    let h = medir(p, s, tam, true).1;
                    let k = Caja::nueva(x, y, w, h);
                    match a {
                        Some(a) => self.enlace(*a, s, k, tam),
                        None => escribir(p, s, x, y, tam, true, c(self.tema.tenue)),
                    }
                    x += w;
                }
            }
        }
    }

    /// La caja de un boton de solo texto a su medida, centrado en `centro`.
    fn caja_de_texto(&self, b: &Boton, centro: f32, y: f32) -> Caja {
        let w = medir(self.p, &b.rotulo, 13.0 * self.e, true).0 + 32.0 * self.e;
        Caja::nueva(centro - w / 2.0, y, w, 32.0 * self.e)
    }

    /// **Un boton**: su fondo y borde segun el estado, el anillo de foco, el
    /// icono (o el circulo) a la izquierda y el rotulo centrado.
    fn boton(&mut self, b: &Boton, k: Caja) {
        let (p, e, v) = (self.p, self.e, self.v);
        let encima = self.z.botones.encima(caja_rect(k));
        let estado = en::estado(b.apagado, encima && !b.ocupado, v.pulsado == Some(b.accion));
        let pinta = en::pinta(&self.tema, b.tipo, estado);
        let suelto = matches!(b.tipo, Tipo::Texto | Tipo::Enlace);
        let radio = if suelto { 8.0 * e } else { en::RADIO * e };
        let activo = !b.apagado && !b.ocupado;
        if activo && v.foco_visible && v.foco == Some(b.accion) {
            anillo(p, &self.tema, k, radio, e);
        }
        match (pinta.fondo, pinta.borde) {
            (Some(f), Some(bo)) => con_borde(p, k, radio, f, bo, e),
            (Some(f), None) => p.rellenar_redondeado(caja_rect(k), radio, c(f)),
            _ => {}
        }
        let tam = if suelto {
            13.0 * e
        } else {
            en::LETRA_BOTON * e
        };
        let (w, h) = medir(p, &b.rotulo, tam, true);
        // El icono va en un hueco de 32 a 8 del borde (o se aparta el rotulo
        // en los de texto, como «← Volver»).
        let hueco = RectF {
            x: k.x + 8.0 * e,
            y: k.y + (k.alto - 32.0 * e) / 2.0,
            ancho: 32.0 * e,
            alto: 32.0 * e,
        };
        let centro_hueco = (hueco.x + hueco.ancho / 2.0, hueco.y + hueco.alto / 2.0);
        if b.ocupado {
            circulo(p, centro_hueco, 8.75 * e, 2.5 * e, c(pinta.texto), v.ms);
            self.z.anima = true;
        } else {
            match b.icono {
                IconoBoton::Google => {
                    p.rellenar_redondeado(hueco, 8.0 * e, c(0xFFFFFF));
                    logo_google(
                        p,
                        RectF {
                            x: centro_hueco.0 - 9.0 * e,
                            y: centro_hueco.1 - 9.0 * e,
                            ancho: 18.0 * e,
                            alto: 18.0 * e,
                        },
                    );
                }
                IconoBoton::Correo => p.icono(
                    &CORREO,
                    RectF {
                        x: centro_hueco.0 - 10.0 * e,
                        y: centro_hueco.1 - 10.0 * e,
                        ancho: 20.0 * e,
                        alto: 20.0 * e,
                    },
                    c(pinta.texto),
                ),
                IconoBoton::Nada => {}
            }
        }
        escribir(
            p,
            &b.rotulo,
            k.x + (k.ancho - w) / 2.0,
            k.y + (k.alto - h) / 2.0,
            tam,
            true,
            c(pinta.texto),
        );
        if activo {
            self.z.botones.zona(caja_rect(k), b.accion);
            self.z.orden.push(b.accion);
            if b.tipo == Tipo::Principal && self.z.principal.is_none() {
                self.z.principal = Some(b.accion);
            }
        }
    }

    /// Un enlace: el texto en su color, subrayado con el raton encima.
    fn enlace(&mut self, a: Accion, s: &str, k: Caja, tam: f32) {
        let (p, e, v) = (self.p, self.e, self.v);
        let zona = k.crecida(4.0 * e);
        let encima = self.z.botones.encima(caja_rect(zona));
        let estado = en::estado(false, encima, v.pulsado == Some(a));
        let pinta = en::pinta(&self.tema, Tipo::Enlace, estado);
        if v.foco_visible && v.foco == Some(a) {
            anillo(p, &self.tema, zona, 6.0 * e, e);
        }
        escribir(p, s, k.x, k.y, tam, true, c(pinta.texto));
        if pinta.subrayado {
            let y = k.y + k.alto - 2.0 * e;
            p.linea((k.x, y), (k.x + k.ancho, y), e, c(pinta.texto));
        }
        self.z.botones.zona(caja_rect(zona), a);
        self.z.orden.push(a);
    }

    /// **La caja del correo**: la etiqueta, la caja (borde de foco o de
    /// error) y lo escrito con su rayita (la caja comun de la app).
    fn campo(&mut self, y: f32) {
        let (p, e, v) = (self.p, self.e, self.v);
        let tema = self.tema;
        let tam_etq = en::LETRA_ETIQUETA * e;
        let etiqueta = v.t.t("entrar-correo-etiqueta");
        escribir(p, &etiqueta, self.x, y, tam_etq, true, c(tema.tenue));
        let y = y + medir(p, "Ág", tam_etq, true).1 + 8.0 * e;
        let k = Caja::nueva(self.x, y, self.ancho, en::ALTO_BOTON * e);
        let enfocada = v.foco == Some(Accion::Campo);
        let encima = self.z.botones.encima(caja_rect(k));
        let (borde, g) = if v.error.is_some() {
            (tema.error, 2.0 * e)
        } else if enfocada {
            (tema.foco, 2.0 * e)
        } else if encima {
            (tema.borde_encima, e)
        } else {
            (tema.borde, e)
        };
        con_borde(p, k, en::RADIO * e, tema.campo, borde, g);
        let hueco = RectF {
            x: k.x + 16.0 * e,
            y: k.y,
            ancho: k.ancho - 32.0 * e,
            alto: k.alto,
        };
        let colores = caja_texto::Colores {
            texto: c(tema.texto),
            invitacion: c(tema.tenue),
            seleccion: Color {
                a: 0.35,
                ..c(tema.foco)
            },
            rayita: c(tema.foco),
        };
        v.caja.pintar(
            p,
            caja_rect(k),
            hueco,
            15.0 * e,
            &v.t.t("entrar-correo-invitacion"),
            &colores,
            enfocada,
            v.ahora,
        );
        self.z.botones.zona(caja_rect(k), Accion::Campo);
        self.z.orden.push(Accion::Campo);
    }

    /// **Los seis cuadros del codigo**: la cifra de cada uno, el activo con
    /// el borde de foco y su rayita, y todos en rojo si el codigo no valio.
    fn cuadros(&mut self, y: f32) {
        let (p, e, v) = (self.p, self.e, self.v);
        let tema = self.tema;
        let centro = self.x + self.ancho / 2.0;
        let enfocado = v.foco == Some(Accion::Codigo);
        let tam = en::LETRA_CIFRA * e;
        for (i, k) in en::cuadros(centro, y, e).into_iter().enumerate() {
            let cifra = v.codigo.cifra(i);
            let activo = enfocado && i == v.codigo.activo() && v.error.is_none();
            let (borde, g) = if v.error.is_some() {
                (tema.error, 2.0 * e)
            } else if activo {
                (tema.foco, 2.0 * e)
            } else if cifra.is_some() {
                (tema.borde_encima, e)
            } else {
                (tema.borde, e)
            };
            con_borde(p, k, en::RADIO * e, tema.campo, borde, g);
            if let Some(d) = cifra {
                let s = d.to_string();
                let (w, h) = medir(p, &s, tam, true);
                escribir(
                    p,
                    &s,
                    k.x + (k.ancho - w) / 2.0,
                    k.y + (k.alto - h) / 2.0,
                    tam,
                    true,
                    c(tema.texto),
                );
            } else if activo && v.caja.rayita_visible(v.ahora) {
                let alto = 26.0 * e;
                p.rellenar(
                    RectF {
                        x: k.x + k.ancho / 2.0 - e,
                        y: k.y + (k.alto - alto) / 2.0,
                        ancho: 2.0 * e,
                        alto,
                    },
                    c(tema.foco),
                );
            }
            self.z.botones.zona(caja_rect(k), Accion::Cuadro(i as u8));
        }
        self.z.orden.push(Accion::Codigo);
    }
}

/// Lo que dice la linea de lo que paso (Google, «Ya pague»): el texto y si es
/// un fallo. `Listo` tiene su propia pantalla.
fn texto_de_linea(linea: &Linea, t: &Catalogo) -> Option<(String, bool)> {
    match linea {
        Linea::Nada | Linea::Listo | Linea::Esperando => None,
        Linea::Comprobando => Some((t.t("pro-comprobando"), false)),
        Linea::SigueSin => Some((t.t("pro-sigue-sin"), false)),
        Linea::SinRed => Some((t.t("pro-sin-red-ahora"), true)),
        Linea::ServidorCaido => Some((t.t("srv-no-disponible"), false)),
        Linea::Bloqueada => Some((t.t("cuenta-bloqueada"), true)),
        Linea::Fallo(m) => Some((crate::ajustes_cuenta::texto_del_fallo(t, m), true)),
    }
}

/// **Pinta la hoja entera** en `w` x `h` pixeles a escala `e`.
pub(super) fn pintar(p: &Pintor, v: &Vista<'_>, z: &mut Zonas, w: f32, h: f32, e: f32) {
    let tema = en::tema(aurora::actual());
    z.botones.vaciar();
    z.orden.clear();
    z.principal = None;
    z.anima = false;
    // El fondo con su borde fino (Windows 11 redondea la ventana).
    p.limpiar(c(tema.borde));
    p.rellenar_redondeado(
        RectF {
            x: e,
            y: e,
            ancho: w - 2.0 * e,
            alto: h - 2.0 * e,
        },
        (en::RADIO_VENTANA - 1.0) * e,
        c(tema.fondo),
    );
    let x = en::MARGEN * e;
    let ancho = w - 2.0 * x;
    let t = v.t;
    let mut pp = Pintando {
        p,
        v,
        z,
        tema,
        e,
        x,
        ancho,
    };
    let listo = *v.linea == Linea::Listo;
    let con_cuenta = pindesk_cuenta::con_cuenta();
    // Mientras se escribe el correo o el codigo: «Volver», arriba a la
    // izquierda (y Escape).
    if v.paso != Paso::Inicio && !listo {
        let b = Boton::nuevo(Accion::Volver, Tipo::Texto, t.t("entrar-volver"));
        let tam = 13.0 * e;
        let wr = medir(p, &b.rotulo, tam, true).0;
        let k = Caja::nueva(
            24.0 * e,
            24.0 * e,
            8.0 * e + 18.0 * e + 6.0 * e + wr + 12.0 * e,
            32.0 * e,
        );
        pp.boton_volver(&b, k);
    }
    // El pie, de abajo arriba: la politica (si se va a entrar) y «Salir de
    // PinDesk» o «Cerrar».
    if !listo {
        let legal = !con_cuenta;
        let mut y = h - 24.0 * e;
        if legal {
            y = pp.pintar_legal(y);
            y -= 8.0 * e;
        }
        let pie = match v.que {
            Que::Entrar if pindesk_cuenta::falta_entrar() => Boton::nuevo(
                Accion::SalirDePinDesk,
                Tipo::Texto,
                t.t("cuenta-salir-de-pindesk"),
            ),
            // Entrar es opcional (Android 0.278): «Ahora no» y se sigue.
            Que::Entrar => Boton::nuevo(Accion::Cerrar, Tipo::Texto, t.t("ent-ahora-no")),
            _ => Boton::nuevo(Accion::Cerrar, Tipo::Texto, t.t("pro-cerrar")),
        };
        y -= 32.0 * e;
        let k = pp.caja_de_texto(&pie, x + ancho / 2.0, y);
        // El pie se apunta al final del orden del tabulador (se pinta
        // despues de la columna, mas abajo).
        let pie_y = y;
        let columna = piezas(&pp, v, con_cuenta);
        let arriba = (en::ARRIBA + 32.0) * e;
        let altos: Vec<(f32, f32)> = columna
            .iter()
            .map(|(pz, hueco)| (pp.alto_de(pz), hueco * e))
            .collect();
        let ys = en::columna(arriba, pie_y - 16.0 * e, &altos);
        for ((pz, _), y) in columna.iter().zip(ys) {
            pp.pintar(pz, y);
        }
        pp.boton(&pie, k);
        // La politica va tras el pie en el tabulador.
        if let Some(i) = pp.z.orden.iter().position(|a| *a == Accion::Politica) {
            let a = pp.z.orden.remove(i);
            pp.z.orden.push(a);
        }
        return;
    }
    // «¡Listo!»: el circulo verde y el texto, sin nada mas.
    let texto = match v.que {
        Que::Pro(_) => t.t("pro-listo"),
        Que::Entrar if pindesk_cuenta::ficha().nueva => t.t("cuenta-bienvenido-nuevo"),
        Que::Entrar => t.t("cuenta-listo"),
    };
    let columna = [
        (Pieza::Listo, 0.0),
        (
            Pieza::Texto(Parrafo::nuevo(
                p,
                &texto,
                en::LETRA_TITULO * e,
                ancho,
                true,
                tema.texto,
            )),
            24.0,
        ),
    ];
    let altos: Vec<(f32, f32)> = columna
        .iter()
        .map(|(pz, hueco)| (pp.alto_de(pz), hueco * e))
        .collect();
    let ys = en::columna(en::ARRIBA * e, h - en::ARRIBA * e, &altos);
    for ((pz, _), y) in columna.iter().zip(ys) {
        pp.pintar(pz, y);
    }
}

impl Pintando<'_, '_, '_> {
    /// «← Volver»: el boton de texto con la flecha.
    fn boton_volver(&mut self, b: &Boton, k: Caja) {
        let (p, e, v) = (self.p, self.e, self.v);
        let encima = self.z.botones.encima(caja_rect(k));
        let estado = en::estado(false, encima, v.pulsado == Some(b.accion));
        let pinta = en::pinta(&self.tema, Tipo::Texto, estado);
        let radio = 8.0 * e;
        if v.foco_visible && v.foco == Some(b.accion) {
            anillo(p, &self.tema, k, radio, e);
        }
        if let Some(f) = pinta.fondo {
            p.rellenar_redondeado(caja_rect(k), radio, c(f));
        }
        p.icono(
            &mi::ARROW_BACK,
            RectF {
                x: k.x + 8.0 * e,
                y: k.y + 7.0 * e,
                ancho: 18.0 * e,
                alto: 18.0 * e,
            },
            c(pinta.texto),
        );
        let tam = 13.0 * e;
        let h = medir(p, &b.rotulo, tam, true).1;
        escribir(
            p,
            &b.rotulo,
            k.x + 32.0 * e,
            k.y + (k.alto - h) / 2.0,
            tam,
            true,
            c(pinta.texto),
        );
        self.z.botones.zona(caja_rect(k), b.accion);
        self.z.orden.push(b.accion);
    }

    /// **«Al continuar, aceptas la Política de privacidad»**, centrado y con
    /// el enlace, acabando en `abajo`. Devuelve donde empieza.
    fn pintar_legal(&mut self, abajo: f32) -> f32 {
        let (p, e, t) = (self.p, self.e, self.v.t);
        let tam = en::LETRA_PEQUENA * e;
        let politica = t.t("entrar-politica");
        // Sin partir el enlace: sus espacios, duros.
        let enlace = politica.replace(' ', "\u{a0}");
        let mut a = FluentArgs::new();
        a.set("politica", enlace.clone());
        let texto = t.t_args("entrar-legal", &a);
        let parrafo = Parrafo::nuevo(p, &texto, tam, self.ancho, false, self.tema.tenue);
        let y0 = abajo - parrafo.alto();
        let centro = self.x + self.ancho / 2.0;
        for (i, r) in parrafo.renglones.iter().enumerate() {
            let w = medir(p, r, tam, false).0;
            let x = centro - w / 2.0;
            let y = y0 + i as f32 * parrafo.alto_renglon;
            match r.find(&enlace) {
                Some(j) => {
                    let (antes, resto) = r.split_at(j);
                    let despues = &resto[enlace.len()..];
                    p.texto(antes, x, y, tam, c(self.tema.tenue));
                    let xa = x + medir(p, antes, tam, false).0;
                    let wa = medir(p, &enlace, tam, false).0;
                    let k = Caja::nueva(xa, y, wa, parrafo.alto_renglon);
                    self.enlace_legal(&enlace, k, tam);
                    p.texto(despues, xa + wa, y, tam, c(self.tema.tenue));
                }
                None => p.texto(r, x, y, tam, c(self.tema.tenue)),
            }
        }
        y0
    }

    fn enlace_legal(&mut self, s: &str, k: Caja, tam: f32) {
        let (p, e, v) = (self.p, self.e, self.v);
        let encima = self.z.botones.encima(caja_rect(k));
        let estado = en::estado(false, encima, v.pulsado == Some(Accion::Politica));
        let color = en::pinta(&self.tema, Tipo::Enlace, estado).texto;
        if v.foco_visible && v.foco == Some(Accion::Politica) {
            anillo(p, &self.tema, k.crecida(2.0 * e), 4.0 * e, e);
        }
        p.texto(s, k.x, k.y, tam, c(color));
        // El enlace siempre subrayado (es texto corrido, sin otra marca).
        let y = k.y + k.alto - 2.0 * e;
        p.linea((k.x, y), (k.x + k.ancho, y), e, c(color));
        self.z.botones.zona(caja_rect(k), Accion::Politica);
        self.z.orden.push(Accion::Politica);
    }
}

/// **Las piezas de la columna** de cada pantalla, con el hueco de antes (en
/// pixeles logicos).
fn piezas(pp: &Pintando<'_, '_, '_>, v: &Vista<'_>, con_cuenta: bool) -> Vec<(Pieza, f32)> {
    let (p, e, t, tema) = (pp.p, pp.e, v.t, pp.tema);
    let ancho = pp.ancho;
    let titulo = |s: &str| {
        Pieza::Texto(Parrafo::nuevo(
            p,
            s,
            en::LETRA_TITULO * e,
            ancho,
            true,
            tema.texto,
        ))
    };
    let texto = |s: &str| {
        Pieza::Texto(Parrafo::nuevo(
            p,
            s,
            en::LETRA_TEXTO * e,
            ancho,
            false,
            tema.tenue,
        ))
    };
    let mensaje = |s: &str, error: bool, izquierda: bool| {
        let sangria = if error { SANGRIA_AVISO * e } else { 0.0 };
        Pieza::Mensaje {
            parrafo: Parrafo::nuevo(
                p,
                s,
                13.0 * e,
                ancho - sangria,
                false,
                if error { tema.error } else { tema.tenue },
            ),
            error,
            izquierda,
        }
    };
    let nota = |s: &str| {
        Pieza::Texto(Parrafo::nuevo(
            p,
            s,
            en::LETRA_PEQUENA * e,
            ancho,
            false,
            tema.tenue,
        ))
    };
    let mut col: Vec<(Pieza, f32)> = Vec::new();
    match v.paso {
        Paso::Correo => {
            col.push((Pieza::Logo(en::LOGO_PASO), 0.0));
            col.push((titulo(&t.t("entrar-correo-titulo")), 24.0));
            col.push((texto(&t.t("cuenta-correo-ayuda")), 8.0));
            col.push((Pieza::Campo, 32.0));
            if let Some(err) = v.error {
                col.push((mensaje(err, true, true), 8.0));
            }
            let mandando = v.ocupado == Some(Ocupa::Mandando);
            col.push((
                Pieza::Botones(vec![
                    Boton::nuevo(
                        Accion::EnviarCorreo,
                        Tipo::Principal,
                        if mandando {
                            t.t("cuenta-correo-mandando")
                        } else {
                            t.t("cuenta-correo-pedir")
                        },
                    )
                    .apagado_si(v.caja.trim().is_empty())
                    .ocupado_si(mandando),
                ]),
                24.0,
            ));
        }
        Paso::Codigo => {
            col.push((Pieza::Logo(en::LOGO_PASO), 0.0));
            col.push((titulo(&t.t("entrar-codigo-titulo")), 24.0));
            let mut a = FluentArgs::new();
            a.set(
                "correo",
                v.form.map(|f| f.direccion.clone()).unwrap_or_default(),
            );
            col.push((texto(&t.t_args("cuenta-correo-mandado", &a)), 8.0));
            col.push((Pieza::Cuadros, 32.0));
            match v.error {
                Some(err) => col.push((mensaje(err, true, false), 8.0)),
                None => col.push((nota(&t.t("entrar-codigo-ayuda")), 8.0)),
            }
            let comprobando = v.ocupado == Some(Ocupa::Comprobando);
            col.push((
                Pieza::Botones(vec![
                    Boton::nuevo(
                        Accion::EntrarCodigo,
                        Tipo::Principal,
                        if comprobando {
                            t.t("cuenta-correo-comprobando")
                        } else {
                            t.t("cuenta-correo-entrar-boton")
                        },
                    )
                    .apagado_si(v.codigo.completo().is_none())
                    .ocupado_si(comprobando),
                ]),
                24.0,
            ));
            // «Reenviar en 0:42» (quieto) o «Reenviar código» (enlace), y
            // «Otro correo».
            let quedan = v.form.map_or(0, |f| f.segundos_para_reenviar(v.ahora));
            let reenviar = if v.ocupado == Some(Ocupa::Mandando) {
                (None, t.t("cuenta-correo-mandando"))
            } else if quedan > 0 {
                let mut a = FluentArgs::new();
                a.set("espera", en::reloj(quedan));
                (None, t.t_args("cuenta-correo-reenviar-en", &a))
            } else {
                (
                    v.ocupado.is_none().then_some(Accion::Reenviar),
                    t.t("cuenta-correo-reenviar"),
                )
            };
            let otro = (
                v.ocupado.is_none().then_some(Accion::OtroCorreo),
                t.t("cuenta-correo-otro"),
            );
            col.push((Pieza::Enlaces(vec![reenviar, otro]), 16.0));
        }
        Paso::Inicio => {
            let por_correo = pindesk_cuenta::configurado() && !con_cuenta;
            let google = pindesk_cuenta::con_google() && !con_cuenta;
            let mut botones = Vec::new();
            match v.que {
                Que::Entrar => {
                    col.push((Pieza::Logo(en::LOGO), 0.0));
                    col.push((titulo(&t.t("entrar-titulo")), 24.0));
                    col.push((texto(&t.t("cuenta-bienvenida-texto")), 8.0));
                }
                Que::Pro(id) => {
                    col.push((Pieza::Logo(en::LOGO_PASO), 0.0));
                    col.push((Pieza::Chip(t.t("pro-titulo")), 16.0));
                    col.push((titulo(&nombre_de(id, t)), 16.0));
                    col.push((texto(&explicacion(id, t)), 8.0));
                    if con_cuenta {
                        if pindesk_cuenta::pagina_pro().is_some() {
                            botones.push(Boton::nuevo(
                                Accion::ComoTener,
                                Tipo::Principal,
                                t.t("pro-como-tener"),
                            ));
                        }
                        let comprobando = v.esperando && *v.linea == Linea::Comprobando;
                        botones.push(
                            Boton::nuevo(Accion::YaPague, Tipo::Secundario, t.t("pro-ya-pague"))
                                .ocupado_si(comprobando),
                        );
                    }
                }
            }
            if google {
                let esperando = v.esperando && *v.linea == Linea::Esperando;
                botones.push(
                    Boton::nuevo(
                        Accion::Entrar,
                        Tipo::Principal,
                        if esperando {
                            t.t("entrar-esperando")
                        } else {
                            t.t("entrar-google")
                        },
                    )
                    .con_icono(IconoBoton::Google)
                    .ocupado_si(esperando),
                );
            }
            if por_correo {
                botones.push(
                    Boton::nuevo(
                        Accion::Correo,
                        if google {
                            Tipo::Secundario
                        } else {
                            Tipo::Principal
                        },
                        t.t("entrar-correo"),
                    )
                    .con_icono(IconoBoton::Correo)
                    .apagado_si(v.ocupado.is_some()),
                );
            }
            if let Que::Pro(_) = v.que
                && !con_cuenta
                && pindesk_cuenta::pagina_pro().is_some()
            {
                botones.push(Boton::nuevo(
                    Accion::ComoTener,
                    Tipo::Secundario,
                    t.t("pro-como-tener"),
                ));
            }
            if !botones.is_empty() {
                col.push((Pieza::Botones(botones), 32.0));
            }
            if v.esperando && *v.linea == Linea::Esperando {
                col.push((mensaje(&t.t("cuenta-entrar-esperando"), false, false), 16.0));
                col.push((
                    Pieza::BotonSuelto(Boton::nuevo(
                        Accion::CancelarGoogle,
                        Tipo::Texto,
                        t.t("cuenta-correo-cancelar"),
                    )),
                    8.0,
                ));
            } else if let Some((s, error)) = texto_de_linea(v.linea, t) {
                col.push((mensaje(&s, error, false), 16.0));
            } else if v.que == Que::Entrar && pindesk_cuenta::falta_entrar() {
                col.push((nota(&t.t("entrar-una-vez")), 24.0));
            }
        }
    }
    col
}
