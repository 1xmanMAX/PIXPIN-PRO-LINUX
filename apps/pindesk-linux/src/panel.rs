//! **El panel de la bandeja** (el de Windows hoy, `centro_bandeja`): sale al
//! hacer clic izquierdo en el icono de PinDesk, o con `pindesk panel`.
//!
//! De arriba abajo, como en Windows: el estado y los ajustes; el buscador
//! de acciones; «Capturar» grande con su atajo y los modos (zona, pantalla,
//! la ultima zona, con retardo, el cuentagotas); los favoritos; los pines
//! (ocultarlos, dejar pasar el clic) y los atajos (silenciarlos); las
//! ultimas capturas; las ventanas (PinDesk, la galeria, la carpeta, los
//! ajustes) y «Salir», apartado y en rojo.
//!
//! No hace nada por su cuenta: cada boton manda la misma orden que la
//! linea de comandos (`pindesk capturar`...). Los interruptores lo dejan
//! abierto, para ver el cambio; lo demas lo cierra. Tambien se cierra al
//! perder el foco o con Esc.
//!
//! Teclado: escribir busca una accion; ↑ ↓ e Intro la eligen; sin buscar,
//! Intro captura; Esc borra lo buscado y luego cierra. La rueda lo desplaza
//! si no cabe en la pantalla.

use std::path::PathBuf;

use pindesk_render::icono::{Icono, material};
use pindesk_render::{Color, Pintor, RectF};

use crate::datos;
use crate::orden::Orden;
use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja, rgb, tema};

pub const ANCHO: f32 = 440.0;
pub const ALTO: f32 = 812.0;
const MARGEN: f32 = 14.0;
/// Lo que queda fijo arriba: la cabecera y el buscador.
const FIJO: f32 = 118.0;

/// Como estan las cosas que el panel ensena y cambia.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Estado {
    pub pines: usize,
    pub ocultos: bool,
    pub paso_clics: bool,
    pub callados: bool,
    /// `X11` o `Wayland`.
    pub sesion: &'static str,
}

/// Lo que se puede pulsar.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    Ajustes,
    Buscar,
    Accion(A),
    Captura(usize),
    VerGaleria,
    Resultado(usize),
}

/// Las acciones del panel, por su sitio en `acciones()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct A(usize);

/// Una accion: icono, nombre, color de su ficha, lo que hace y palabras
/// para encontrarla.
struct Accion {
    icono: &'static Icono,
    nombre: &'static str,
    color: u32,
    orden: Orden,
    claves: &'static str,
}

const CAPTURAR: A = A(0);
const MODOS: [A; 5] = [A(1), A(2), A(3), A(4), A(5)];
const FAVORITOS: [A; 4] = [A(6), A(7), A(8), A(9)];
const OCULTAR: A = A(10);
const PASO: A = A(11);
const CALLAR: A = A(12);
const VENTANAS: [A; 4] = [A(13), A(14), A(15), A(16)];
const SALIR: A = A(17);

fn acciones() -> Vec<Accion> {
    let a = |icono, nombre, color, orden, claves| Accion {
        icono,
        nombre,
        color,
        orden,
        claves,
    };
    vec![
        a(
            &material::CROP_FREE,
            "Capturar",
            0x0a84ff,
            Orden::Capturar,
            "capturar zona recorte anotar",
        ),
        // Los modos.
        a(
            &material::CROP_FREE,
            "Zona",
            0x0a84ff,
            Orden::Capturar,
            "capturar zona recorte",
        ),
        a(
            &material::FULLSCREEN,
            "Pantalla",
            0x0a84ff,
            Orden::CapturarYCopiar,
            "copiar pantalla entera completa",
        ),
        a(
            &material::REPLAY,
            "Última",
            0x0a84ff,
            Orden::CapturarUltima,
            "ultima zona repetir anterior",
        ),
        a(
            &material::TIMER,
            "Retardo",
            0x0a84ff,
            Orden::CapturarEn(3),
            "retardo esperar temporizador 3 segundos",
        ),
        a(
            &material::PALETTE,
            "Color",
            0x0a84ff,
            Orden::Cuentagotas,
            "color cuentagotas hex pipeta",
        ),
        // Los favoritos.
        a(
            &material::CONTENT_PASTE,
            "Pinear copiado",
            0x2f9e44,
            Orden::PinearPortapapeles,
            "pinear portapapeles copiado pegar",
        ),
        a(
            &material::EDIT,
            "Anotar pantalla",
            0xd9822b,
            Orden::AnotarPantalla,
            "anotar dibujar pantalla lapiz",
        ),
        a(
            &material::CONTENT_COPY,
            "Copiar pantalla",
            0x5e5ce6,
            Orden::CapturarYCopiar,
            "copiar pantalla entera",
        ),
        a(
            &material::CLOSE,
            "Cerrar pines",
            0xe5484d,
            Orden::CerrarPines,
            "cerrar pines todos",
        ),
        // Los interruptores.
        a(
            &material::VISIBILITY_OFF,
            "Ocultar los pines",
            0,
            Orden::OcultarPines,
            "ocultar mostrar pines esconder",
        ),
        a(
            &material::LAYERS,
            "Dejar pasar el clic",
            0,
            Orden::DejarPasarClics,
            "dejar pasar clic atravesar pines",
        ),
        a(
            &material::MIC_OFF,
            "Silenciar los atajos",
            0,
            Orden::SilenciarAtajos,
            "silenciar atajos teclado jugar presentar",
        ),
        // Las ventanas.
        a(
            &material::FORUM,
            "Abrir PinDesk",
            0x0a84ff,
            Orden::AbrirPinDesk,
            "abrir pindesk chats chat mensajes",
        ),
        a(
            &material::PHOTO_LIBRARY,
            "Galería",
            0x30d158,
            Orden::AbrirGaleria,
            "galeria capturas fotos",
        ),
        a(
            &material::FOLDER,
            "Carpeta",
            0xffd60a,
            Orden::AbrirCarpetaGaleria,
            "carpeta capturas archivos",
        ),
        a(
            &material::SETTINGS,
            "Ajustes",
            0x98989f,
            Orden::AbrirAjustes,
            "ajustes configuracion atajo",
        ),
        a(
            &material::POWER_SETTINGS_NEW,
            "Salir de PinDesk",
            0xff453a,
            Orden::Salir,
            "salir cerrar terminar",
        ),
    ]
}

pub struct Panel {
    acciones: Vec<Accion>,
    atajo: String,
    raiz: PathBuf,
    capturas: Vec<PathBuf>,
    estado: Estado,
    buscado: String,
    elegido: usize,
    desplazado: f32,
    alto_cuerpo: f32,
    alto_vista: f32,
    zonas: Zonas<Z>,
    encima: Option<Z>,
}

impl Panel {
    pub fn nuevo(raiz: PathBuf, atajo: String, estado: Estado) -> Panel {
        let mut p = Panel {
            acciones: acciones(),
            atajo,
            raiz,
            capturas: Vec::new(),
            estado,
            buscado: String::new(),
            elegido: 0,
            desplazado: 0.0,
            alto_cuerpo: 0.0,
            alto_vista: 0.0,
            zonas: Zonas::default(),
            encima: None,
        };
        p.refrescar();
        p
    }

    /// Las acciones que casan con lo buscado (sin acentos ni mayusculas),
    /// sin repetir la misma orden.
    fn resultados(&self) -> Vec<usize> {
        let q = ui::sin_acentos(&self.buscado);
        let palabras: Vec<&str> = q.split_whitespace().collect();
        let mut vistas: Vec<&Orden> = Vec::new();
        let mut v = Vec::new();
        for (i, a) in self.acciones.iter().enumerate() {
            let donde = ui::sin_acentos(&format!("{} {}", a.nombre, a.claves));
            if palabras.iter().all(|w| donde.contains(w)) && !vistas.contains(&&a.orden) {
                vistas.push(&a.orden);
                v.push(i);
            }
        }
        v
    }

    fn elegir(&mut self, i: usize) -> Respuesta {
        let orden = self.acciones[i].orden.clone();
        // Los interruptores no cierran: se ve el cambio donde se pulso.
        match orden {
            Orden::OcultarPines => self.estado.ocultos = !self.estado.ocultos,
            Orden::DejarPasarClics => self.estado.paso_clics = !self.estado.paso_clics,
            Orden::SilenciarAtajos => self.estado.callados = !self.estado.callados,
            _ => return Respuesta::HacerYCerrar(orden),
        }
        Respuesta::Hacer(orden)
    }

    fn sobre(&self, z: Z) -> bool {
        self.encima == Some(z)
    }

    fn fila(&mut self, p: &Pintor, r: RectF, i: usize, z: Z, resaltada: bool) {
        let a = &self.acciones[i];
        if self.sobre(z) || resaltada {
            p.rellenar_redondeado(r, 10.0, tema::TARJETA_ENCIMA);
        }
        let rojo = A(i) == SALIR;
        let color = if rojo { tema::ROJO } else { tema::TEXTO };
        ui::icono_en(p, a.icono, caja(r.x + 8.0, r.y, 28.0, r.alto), 20.0, color);
        ui::texto_en(
            p,
            a.nombre,
            caja(r.x + 44.0, r.y, r.ancho - 52.0, r.alto),
            14.0,
            color,
        );
        self.zonas.poner(r, z);
    }

    fn pintar_resultados(&mut self, p: &Pintor, y: f32) {
        let rs = self.resultados();
        if rs.is_empty() {
            ui::centrado(
                p,
                "Ninguna acción se llama así",
                caja(0.0, y + 20.0, ANCHO, 30.0),
                14.0,
                tema::TEXTO_2,
            );
            return;
        }
        for (n, &i) in rs.iter().enumerate() {
            let r = caja(MARGEN, y + n as f32 * 44.0, ANCHO - 2.0 * MARGEN, 40.0);
            self.fila(p, r, i, Z::Resultado(n), n == self.elegido);
            if n == self.elegido {
                let x = r.x + r.ancho - 56.0;
                ui::tecla(p, "Intro", x, r.y + r.alto / 2.0, 11.0, false);
            }
        }
    }

    fn etiqueta(p: &Pintor, t: &str, x: f32, y: f32) {
        ui::negrita(p, t, x, y, 11.0, tema::TEXTO_2);
    }

    /// Un interruptor con su fila.
    fn interruptor(&mut self, p: &Pintor, r: RectF, a: A, si: bool, nota: &str) {
        self.fila(p, r, a.0, Z::Accion(a), false);
        if !nota.is_empty() {
            let (w, _) = p.medir_texto(nota, 12.0);
            p.texto(
                nota,
                r.x + r.ancho - 66.0 - w,
                r.y + (r.alto - 15.0) / 2.0,
                12.0,
                tema::TEXTO_3,
            );
        }
        interruptor(p, (r.x + r.ancho - 54.0, r.y + (r.alto - 24.0) / 2.0), si);
    }

    /// Pinta todo lo de debajo del buscador, desde `y`; devuelve donde acaba.
    fn pintar_cuerpo(&mut self, p: &Pintor, cx: &mut Contexto, y0: f32) -> f32 {
        let ancho = ANCHO - 2.0 * MARGEN;
        let mut y = y0;

        // «Capturar» y sus modos.
        let tarjeta = caja(MARGEN, y, ancho, 126.0);
        p.rellenar_redondeado(tarjeta, 14.0, tema::PANEL);
        let grande = caja(MARGEN + 8.0, y + 8.0, ancho - 16.0, 54.0);
        let z = Z::Accion(CAPTURAR);
        p.rellenar_redondeado(
            grande,
            10.0,
            if self.sobre(z) {
                tema::ACENTO_ENCIMA
            } else {
                tema::ACENTO
            },
        );
        ui::icono_en(
            p,
            &material::CROP_FREE,
            caja(grande.x + 8.0, grande.y, 36.0, grande.alto),
            24.0,
            Color::BLANCO,
        );
        ui::negrita(
            p,
            "Capturar",
            grande.x + 52.0,
            grande.y + 8.0,
            16.0,
            Color::BLANCO,
        );
        p.texto(
            "Elige la zona con el ratón y anótala",
            grande.x + 52.0,
            grande.y + 30.0,
            12.0,
            ui::rgba(0xffffff, 0.82),
        );
        let (ancho_atajo, _) = p.medir_texto(&self.atajo, 12.0);
        if ancho_atajo < 120.0 {
            ui::tecla(
                p,
                &self.atajo,
                grande.x + grande.ancho - ancho_atajo - 22.0,
                grande.y + grande.alto / 2.0,
                12.0,
                true,
            );
        }
        self.zonas.poner(grande, z);
        let n = MODOS.len() as f32;
        let ancho_modo = (ancho - 16.0 - (n - 1.0) * 6.0) / n;
        for (k, a) in MODOS.into_iter().enumerate() {
            let r = caja(
                tarjeta.x + 8.0 + k as f32 * (ancho_modo + 6.0),
                y + 70.0,
                ancho_modo,
                48.0,
            );
            let z = Z::Accion(a);
            p.rellenar_redondeado(
                r,
                10.0,
                if self.sobre(z) {
                    tema::TARJETA_ENCIMA
                } else {
                    tema::TARJETA
                },
            );
            let ac = &self.acciones[a.0];
            ui::icono_en(
                p,
                ac.icono,
                caja(r.x, r.y + 5.0, r.ancho, 22.0),
                19.0,
                tema::TEXTO,
            );
            ui::centrado(
                p,
                ac.nombre,
                caja(r.x, r.y + 28.0, r.ancho, 16.0),
                11.5,
                tema::TEXTO,
            );
            self.zonas.poner(r, z);
        }
        y += tarjeta.alto + 16.0;

        // Los favoritos.
        Self::etiqueta(p, "FAVORITOS", MARGEN + 4.0, y);
        y += 22.0;
        let n = FAVORITOS.len() as f32;
        let ancho_f = (ancho - (n - 1.0) * 8.0) / n;
        for (k, a) in FAVORITOS.into_iter().enumerate() {
            let r = caja(MARGEN + k as f32 * (ancho_f + 8.0), y, ancho_f, 64.0);
            let z = Z::Accion(a);
            p.rellenar_redondeado(
                r,
                12.0,
                if self.sobre(z) {
                    tema::TARJETA_ENCIMA
                } else {
                    tema::PANEL
                },
            );
            let ac = &self.acciones[a.0];
            let ficha = caja(r.x + (r.ancho - 30.0) / 2.0, r.y + 8.0, 30.0, 30.0);
            p.rellenar_redondeado(ficha, 8.0, rgb(ac.color));
            ui::icono_en(p, ac.icono, ficha, 18.0, Color::BLANCO);
            let (w, _) = p.medir_texto(ac.nombre, 11.5);
            let t = caja(r.x + 4.0, r.y + 42.0, r.ancho - 8.0, 16.0);
            if w <= t.ancho {
                ui::centrado(p, ac.nombre, t, 11.5, tema::TEXTO);
            } else {
                p.texto_linea(ac.nombre, t.x, t.y + 1.0, 11.5, t.ancho, tema::TEXTO);
            }
            self.zonas.poner(r, z);
        }
        y += 64.0 + 16.0;

        // Los pines y los atajos.
        let tarjeta = caja(MARGEN, y, ancho, 190.0);
        p.rellenar_redondeado(tarjeta, 14.0, tema::PANEL);
        let titulo = match self.estado.pines {
            0 => "PINES · NINGUNO ABIERTO".to_string(),
            1 => "PINES · 1 A LA VISTA".to_string(),
            n => format!("PINES · {n} A LA VISTA"),
        };
        Self::etiqueta(p, &titulo, MARGEN + 14.0, y + 12.0);
        let fila = |k: f32| {
            caja(
                tarjeta.x + 4.0,
                y + 30.0 + k * 44.0,
                tarjeta.ancho - 8.0,
                42.0,
            )
        };
        let estado = self.estado.clone();
        self.interruptor(p, fila(0.0), OCULTAR, estado.ocultos, "");
        self.interruptor(p, fila(1.0), PASO, estado.paso_clics, "");
        p.rellenar(
            caja(tarjeta.x + 14.0, y + 120.0, tarjeta.ancho - 28.0, 1.0),
            tema::BORDE,
        );
        Self::etiqueta(p, "ATAJOS", MARGEN + 14.0, y + 128.0);
        let r = caja(tarjeta.x + 4.0, y + 144.0, tarjeta.ancho - 8.0, 42.0);
        self.interruptor(p, r, CALLAR, estado.callados, "para jugar o presentar");
        y += tarjeta.alto + 16.0;

        // Las ultimas capturas.
        Self::etiqueta(p, "ÚLTIMAS CAPTURAS", MARGEN + 4.0, y);
        let ver = "Ver la galería";
        let (ancho_ver, _) = p.medir_texto(ver, 12.0);
        let r = caja(
            ANCHO - MARGEN - ancho_ver - 8.0,
            y - 4.0,
            ancho_ver + 8.0,
            22.0,
        );
        p.texto(
            ver,
            r.x + 4.0,
            y - 1.0,
            12.0,
            if self.sobre(Z::VerGaleria) {
                tema::ACENTO_ENCIMA
            } else {
                tema::ACENTO
            },
        );
        self.zonas.poner(r, Z::VerGaleria);
        y += 22.0;
        let tarjeta = caja(MARGEN, y, ancho, 76.0);
        p.rellenar_redondeado(tarjeta, 14.0, tema::PANEL);
        if self.capturas.is_empty() {
            ui::centrado(p, "Aún no hay capturas", tarjeta, 13.0, tema::TEXTO_2);
        } else {
            let ancho_m = (tarjeta.ancho - 16.0 - 3.0 * 8.0) / 4.0;
            for (n, ruta) in self.capturas.iter().take(4).enumerate() {
                let r = caja(
                    tarjeta.x + 8.0 + n as f32 * (ancho_m + 8.0),
                    y + 8.0,
                    ancho_m,
                    60.0,
                );
                p.rellenar_redondeado(r, 8.0, tema::TARJETA);
                if let Some(m) = cx.miniaturas.de(p.motor(), ruta, 240) {
                    ui::imagen_cubriendo(p, &m, r, 8.0);
                }
                if self.sobre(Z::Captura(n)) {
                    p.trazar_redondeado(r, 8.0, 2.0, tema::ACENTO);
                    let pista = caja(r.x + r.ancho - 26.0, r.y + 4.0, 22.0, 22.0);
                    p.circulo(
                        (pista.x + 11.0, pista.y + 11.0),
                        11.0,
                        ui::rgba(0x000000, 0.6),
                    );
                    ui::icono_en(p, &material::PUSH_PIN, pista, 14.0, Color::BLANCO);
                }
                self.zonas.poner(r, Z::Captura(n));
            }
        }
        y += tarjeta.alto + 14.0;

        // Las ventanas, de dos en dos.
        let ancho_b = (ancho - 8.0) / 2.0;
        for (k, a) in VENTANAS.into_iter().enumerate() {
            let r = caja(
                MARGEN + (k % 2) as f32 * (ancho_b + 8.0),
                y + (k / 2) as f32 * 52.0,
                ancho_b,
                46.0,
            );
            let z = Z::Accion(a);
            p.rellenar_redondeado(
                r,
                12.0,
                if self.sobre(z) {
                    tema::TARJETA_ENCIMA
                } else {
                    tema::PANEL
                },
            );
            let ac = &self.acciones[a.0];
            ui::icono_en(
                p,
                ac.icono,
                caja(r.x + 8.0, r.y, 32.0, r.alto),
                20.0,
                rgb(ac.color),
            );
            ui::texto_en(
                p,
                ac.nombre,
                caja(r.x + 44.0, r.y, r.ancho - 50.0, r.alto),
                14.0,
                tema::TEXTO,
            );
            self.zonas.poner(r, z);
        }
        y += 2.0 * 52.0 + 4.0;

        // Salir, apartado.
        p.rellenar(caja(MARGEN, y, ancho, 1.0), tema::BORDE);
        let r = caja(MARGEN, y + 6.0, ancho, 40.0);
        self.fila(p, r, SALIR.0, Z::Accion(SALIR), false);
        let nota = "los pines se cierran";
        let (ancho_n, _) = p.medir_texto(nota, 12.0);
        p.texto(
            nota,
            r.x + r.ancho - ancho_n - 12.0,
            r.y + 12.0,
            12.0,
            tema::TEXTO_3,
        );
        y + 54.0
    }
}

/// Un interruptor de 44x24 en `(x, y)`.
fn interruptor(p: &Pintor, (x, y): (f32, f32), si: bool) {
    let r = caja(x, y, 44.0, 24.0);
    p.rellenar_redondeado(r, 12.0, if si { tema::VERDE } else { rgb(0x48484a) });
    let cx = if si { x + 32.0 } else { x + 12.0 };
    p.circulo((cx, y + 12.0), 10.0, Color::BLANCO);
}

impl Pantalla for Panel {
    fn nombre(&self) -> &'static str {
        "panel"
    }

    fn efimera(&self) -> bool {
        true
    }

    fn refrescar(&mut self) {
        self.capturas = datos::capturas(&self.raiz)
            .into_iter()
            .take(4)
            .map(|(r, _)| r)
            .collect();
    }

    fn pintar(&mut self, p: &Pintor, cx: &mut Contexto, ancho: f32, alto: f32) {
        self.zonas.limpiar();
        p.limpiar(tema::FONDO_C);
        self.alto_vista = alto - FIJO;

        // Lo de debajo del buscador se desplaza; va primero para que la
        // cabecera lo tape.
        let desplazado = self.desplazado;
        p.con_recorte(caja(0.0, FIJO, ancho, alto - FIJO), |p| {
            let fin = if self.buscado.is_empty() {
                self.pintar_cuerpo(p, cx, FIJO + 4.0 - desplazado)
            } else {
                self.pintar_resultados(p, FIJO + 4.0);
                alto
            };
            self.alto_cuerpo = fin + desplazado - FIJO;
        });
        // Lo que quedo fuera de la vista no se puede pulsar.
        self.zonas.recortar(caja(0.0, FIJO, ancho, alto - FIJO));

        p.rellenar(caja(0.0, 0.0, ancho, FIJO), tema::FONDO_C);
        let logo = caja(MARGEN, 14.0, 34.0, 34.0);
        ui::logo(p, logo);
        ui::negrita(p, "PinDesk", MARGEN + 46.0, 12.0, 16.0, tema::TEXTO);
        p.circulo((MARGEN + 50.0, 41.0), 4.0, tema::VERDE);
        p.texto(
            &format!("En marcha · {}", self.estado.sesion),
            MARGEN + 60.0,
            33.0,
            12.0,
            tema::TEXTO_2,
        );
        let ajustes = caja(ANCHO - MARGEN - 40.0, 12.0, 40.0, 40.0);
        if self.sobre(Z::Ajustes) {
            p.rellenar_redondeado(ajustes, 10.0, tema::TARJETA_ENCIMA);
        }
        ui::icono_en(p, &material::SETTINGS, ajustes, 22.0, tema::TEXTO);
        self.zonas.poner(ajustes, Z::Ajustes);

        let buscar = caja(MARGEN, 62.0, ANCHO - 2.0 * MARGEN, 44.0);
        ui::campo(
            p,
            buscar,
            &self.buscado,
            "Buscar una acción… (escribe sin más)",
            true,
            true,
        );
        self.zonas.poner(buscar, Z::Buscar);
        if self.desplazado > 0.0 {
            p.rellenar(caja(0.0, FIJO - 1.0, ancho, 1.0), tema::BORDE);
        }
        p.trazar_redondeado(
            caja(0.5, 0.5, ancho - 1.0, alto - 1.0),
            0.0,
            1.0,
            tema::BORDE,
        );
    }

    fn raton(&mut self, x: f32, y: f32) -> Respuesta {
        let z = self.zonas.en(x, y);
        if z != self.encima {
            self.encima = z;
            return Respuesta::Repintar;
        }
        Respuesta::Nada
    }

    fn fuera(&mut self) -> Respuesta {
        self.encima = None;
        Respuesta::Repintar
    }

    fn pulsar(&mut self, x: f32, y: f32, derecho: bool) -> Respuesta {
        if derecho {
            return Respuesta::Nada;
        }
        match self.zonas.en(x, y) {
            Some(Z::Ajustes) => Respuesta::HacerYCerrar(Orden::AbrirAjustes),
            Some(Z::Accion(a)) => self.elegir(a.0),
            Some(Z::Resultado(n)) => match self.resultados().get(n) {
                Some(&i) => self.elegir(i),
                None => Respuesta::Nada,
            },
            Some(Z::Captura(n)) => match self.capturas.get(n) {
                Some(r) => Respuesta::HacerYCerrar(Orden::Pinear(r.clone())),
                None => Respuesta::Nada,
            },
            Some(Z::VerGaleria) => Respuesta::HacerYCerrar(Orden::AbrirGaleria),
            Some(Z::Buscar) | None => Respuesta::Nada,
        }
    }

    fn rueda(&mut self, pasos: f32) -> Respuesta {
        let max = (self.alto_cuerpo - self.alto_vista).max(0.0);
        let nuevo = (self.desplazado - pasos * 50.0).clamp(0.0, max);
        if nuevo == self.desplazado {
            return Respuesta::Nada;
        }
        self.desplazado = nuevo;
        Respuesta::Repintar
    }

    fn tecla(&mut self, t: Tecla, _ctrl: bool) -> Respuesta {
        match t {
            Tecla::Esc if !self.buscado.is_empty() => {
                self.buscado.clear();
                self.elegido = 0;
                Respuesta::Repintar
            }
            Tecla::Esc => Respuesta::Cerrar,
            Tecla::Intro if self.buscado.is_empty() => self.elegir(CAPTURAR.0),
            Tecla::Intro => match self.resultados().get(self.elegido) {
                Some(&i) => self.elegir(i),
                None => Respuesta::Nada,
            },
            Tecla::Abajo => {
                let n = self.resultados().len();
                if n > 0 {
                    self.elegido = (self.elegido + 1) % n;
                }
                Respuesta::Repintar
            }
            Tecla::Arriba => {
                let n = self.resultados().len();
                if n > 0 {
                    self.elegido = (self.elegido + n - 1) % n;
                }
                Respuesta::Repintar
            }
            Tecla::Borrar => {
                self.buscado.pop();
                self.elegido = 0;
                Respuesta::Repintar
            }
            Tecla::Texto(s) => {
                self.buscado.push_str(&s);
                self.elegido = 0;
                Respuesta::Repintar
            }
            _ => Respuesta::Nada,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn panel() -> Panel {
        Panel::nuevo(
            PathBuf::from("/no-existe"),
            "Ctrl+Alt+X".into(),
            Estado {
                pines: 2,
                sesion: "X11",
                ..Default::default()
            },
        )
    }

    #[test]
    fn buscar_una_accion_sin_acentos() {
        let mut p = panel();
        for c in "galeria".chars() {
            p.tecla(Tecla::Texto(c.to_string()), false);
        }
        let r = p.resultados();
        assert_eq!(r.len(), 1);
        assert_eq!(p.acciones[r[0]].nombre, "Galería");
        assert_eq!(
            p.tecla(Tecla::Intro, false),
            Respuesta::HacerYCerrar(Orden::AbrirGaleria)
        );
    }

    #[test]
    fn una_orden_sale_una_vez_aunque_este_en_dos_sitios() {
        let mut p = panel();
        for c in "pantalla".chars() {
            p.tecla(Tecla::Texto(c.to_string()), false);
        }
        let ordenes: Vec<Orden> = p
            .resultados()
            .iter()
            .map(|&i| p.acciones[i].orden.clone())
            .collect();
        let copiar = ordenes
            .iter()
            .filter(|o| **o == Orden::CapturarYCopiar)
            .count();
        assert_eq!(copiar, 1);
        assert!(ordenes.contains(&Orden::AnotarPantalla));
    }

    #[test]
    fn los_interruptores_no_cierran_y_cambian_en_el_sitio() {
        let mut p = panel();
        assert_eq!(p.elegir(PASO.0), Respuesta::Hacer(Orden::DejarPasarClics));
        assert!(p.estado.paso_clics);
        assert_eq!(p.elegir(CALLAR.0), Respuesta::Hacer(Orden::SilenciarAtajos));
        assert!(p.estado.callados);
        assert_eq!(
            p.elegir(MODOS[4].0),
            Respuesta::HacerYCerrar(Orden::Cuentagotas)
        );
    }

    #[test]
    fn esc_borra_y_luego_cierra_e_intro_captura() {
        let mut p = panel();
        p.tecla(Tecla::Texto("x".into()), false);
        assert_eq!(p.tecla(Tecla::Esc, false), Respuesta::Repintar);
        assert_eq!(p.tecla(Tecla::Esc, false), Respuesta::Cerrar);
        assert_eq!(
            p.tecla(Tecla::Intro, false),
            Respuesta::HacerYCerrar(Orden::Capturar)
        );
    }
}
