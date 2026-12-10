//! **El panel de la bandeja** (el de Windows v2, `centro_bandeja.rs`): sale
//! al hacer clic izquierdo en el icono de PinDesk, o con `pindesk panel`.
//!
//! De arriba abajo: el estado y los ajustes, un buscador de acciones,
//! «Capturar» grande con sus modos, los pines, las ultimas capturas, las
//! ventanas (PinDesk, la galeria) y «Salir», apartado y en rojo. Como en
//! Windows, no hace nada por su cuenta: cada boton manda la misma orden que
//! la entrada del menu de la bandeja, y se cierra al perder el foco o con
//! Esc.
//!
//! Teclado: escribir busca una accion; ↑ ↓ e Intro la eligen; sin buscar,
//! Intro captura; Esc borra lo buscado y luego cierra.

use std::path::PathBuf;

use pindesk_render::icono::{Icono, material};
use pindesk_render::{Pintor, RectF};

use crate::datos;
use crate::orden::Orden;
use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja, tema};

pub const ANCHO: f32 = 420.0;
pub const ALTO: f32 = 724.0;
const MARGEN: f32 = 14.0;

/// Lo que se puede pulsar.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    Ajustes,
    Buscar,
    Accion(usize),
    Captura(usize),
    VerGaleria,
    Resultado(usize),
}

/// Una accion del panel: icono, nombre, lo que hace y palabras para
/// encontrarla.
struct Accion {
    icono: &'static Icono,
    nombre: &'static str,
    orden: Orden,
    claves: &'static str,
}

fn acciones() -> Vec<Accion> {
    let a = |icono, nombre, orden, claves| Accion {
        icono,
        nombre,
        orden,
        claves,
    };
    vec![
        // 0-3: los modos de capturar.
        a(
            &material::CROP_FREE,
            "Zona",
            Orden::Capturar,
            "capturar zona recorte",
        ),
        a(
            &material::FULLSCREEN,
            "Pantalla",
            Orden::CapturarYCopiar,
            "copiar pantalla entera completa",
        ),
        a(
            &material::TIMER,
            "Retardo 3 s",
            Orden::CapturarEn(3),
            "retardo esperar temporizador",
        ),
        a(
            &material::CONTENT_PASTE,
            "Pinear copiado",
            Orden::PinearPortapapeles,
            "pinear portapapeles copiado pegar",
        ),
        // 4-5: los pines.
        a(
            &material::VISIBILITY_OFF,
            "Ocultar los pines",
            Orden::OcultarPines,
            "ocultar mostrar pines esconder",
        ),
        a(
            &material::CLOSE,
            "Cerrar todos los pines",
            Orden::CerrarPines,
            "cerrar pines todos",
        ),
        // 6-9: las ventanas.
        a(
            &material::FORUM,
            "Abrir PinDesk",
            Orden::AbrirProyectos,
            "abrir pindesk proyectos chat",
        ),
        a(
            &material::PHOTO_LIBRARY,
            "Galería",
            Orden::AbrirGaleria,
            "galeria capturas fotos",
        ),
        a(
            &material::FOLDER,
            "Carpeta de capturas",
            Orden::AbrirCarpetaGaleria,
            "carpeta capturas archivos",
        ),
        a(
            &material::SETTINGS,
            "Ajustes",
            Orden::AbrirAjustes,
            "ajustes configuracion atajo",
        ),
        // 10: salir.
        a(
            &material::POWER_SETTINGS_NEW,
            "Salir de PinDesk",
            Orden::Salir,
            "salir cerrar terminar",
        ),
    ]
}

const SALIR: usize = 10;

pub struct Panel {
    acciones: Vec<Accion>,
    atajo: String,
    raiz: PathBuf,
    capturas: Vec<PathBuf>,
    pines: usize,
    ocultos: bool,
    buscado: String,
    elegido: usize,
    zonas: Zonas<Z>,
    encima: Option<Z>,
}

impl Panel {
    pub fn nuevo(raiz: PathBuf, atajo: String, pines: usize, ocultos: bool) -> Panel {
        let mut p = Panel {
            acciones: acciones(),
            atajo,
            raiz,
            capturas: Vec::new(),
            pines,
            ocultos,
            buscado: String::new(),
            elegido: 0,
            zonas: Zonas::default(),
            encima: None,
        };
        p.refrescar();
        p
    }

    /// Las acciones que casan con lo buscado (sin acentos ni mayusculas).
    fn resultados(&self) -> Vec<usize> {
        let q = sin_acentos(&self.buscado);
        let palabras: Vec<&str> = q.split_whitespace().collect();
        (0..self.acciones.len())
            .filter(|&i| {
                let a = &self.acciones[i];
                let donde = sin_acentos(&format!("{} {}", a.nombre, a.claves));
                palabras.iter().all(|w| donde.contains(w))
            })
            .collect()
    }

    fn elegir(&self, i: usize) -> Respuesta {
        Respuesta::HacerYCerrar(self.acciones[i].orden.clone())
    }

    fn fila(&mut self, p: &Pintor, r: RectF, i: usize, z: Z, resaltada: bool) {
        let a = &self.acciones[i];
        let encima = self.encima == Some(z) || resaltada;
        if encima {
            p.rellenar_redondeado(r, 10.0, tema::TARJETA_ENCIMA);
        }
        let rojo = i == SALIR;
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
        }
    }

    fn titulo_de_seccion(p: &Pintor, t: &str, y: f32) {
        ui::negrita(p, t, MARGEN + 4.0, y, 11.0, tema::TEXTO_2);
    }

    fn pintar_cuerpo(&mut self, p: &Pintor, cx: &mut Contexto, mut y: f32) {
        // «Capturar» y sus modos.
        let tarjeta = caja(MARGEN, y, ANCHO - 2.0 * MARGEN, 148.0);
        p.rellenar_redondeado(tarjeta, 14.0, tema::PANEL);
        let grande = caja(MARGEN + 8.0, y + 8.0, tarjeta.ancho - 16.0, 64.0);
        let encima = self.encima == Some(Z::Accion(0));
        p.rellenar_redondeado(
            grande,
            10.0,
            if encima {
                tema::ACENTO_ENCIMA
            } else {
                tema::ACENTO
            },
        );
        ui::icono_en(
            p,
            &material::CROP_FREE,
            caja(grande.x + 10.0, grande.y, 36.0, grande.alto),
            24.0,
            pindesk_render::Color::BLANCO,
        );
        ui::negrita(
            p,
            "Capturar",
            grande.x + 56.0,
            grande.y + 12.0,
            16.0,
            pindesk_render::Color::BLANCO,
        );
        p.texto(
            "Elige la zona con el ratón",
            grande.x + 56.0,
            grande.y + 35.0,
            12.0,
            ui::rgba(0xffffff, 0.8),
        );
        let (ancho_atajo, _) = p.medir_texto(&self.atajo, 12.0);
        if ancho_atajo < 150.0 {
            ui::tecla(
                p,
                &self.atajo,
                grande.x + grande.ancho - ancho_atajo - 24.0,
                grande.y + grande.alto / 2.0,
                12.0,
                true,
            );
        }
        self.zonas.poner(grande, Z::Accion(0));
        let ancho_modo = (tarjeta.ancho - 16.0 - 3.0 * 6.0) / 4.0;
        for k in 0..4 {
            let i = k; // 0 es «Zona», el mismo que el boton grande.
            let r = caja(
                tarjeta.x + 8.0 + k as f32 * (ancho_modo + 6.0),
                y + 80.0,
                ancho_modo,
                60.0,
            );
            let z = Z::Accion(i + 100);
            p.rellenar_redondeado(
                r,
                10.0,
                if self.encima == Some(z) {
                    tema::TARJETA_ENCIMA
                } else {
                    tema::TARJETA
                },
            );
            let a = &self.acciones[i];
            ui::icono_en(
                p,
                a.icono,
                caja(r.x, r.y + 8.0, r.ancho, 24.0),
                20.0,
                tema::TEXTO,
            );
            ui::centrado(
                p,
                a.nombre,
                caja(r.x, r.y + 34.0, r.ancho, 18.0),
                12.0,
                tema::TEXTO,
            );
            self.zonas.poner(r, z);
        }
        y += tarjeta.alto + 18.0;

        // Los pines.
        let titulo = match self.pines {
            0 => "PINES · NINGUNO ABIERTO".to_string(),
            1 => "PINES · 1 A LA VISTA".to_string(),
            n => format!("PINES · {n} A LA VISTA"),
        };
        Self::titulo_de_seccion(p, &titulo, y);
        y += 22.0;
        let tarjeta = caja(MARGEN, y, ANCHO - 2.0 * MARGEN, 96.0);
        p.rellenar_redondeado(tarjeta, 14.0, tema::PANEL);
        let r = caja(tarjeta.x + 4.0, y + 4.0, tarjeta.ancho - 8.0, 42.0);
        self.fila(p, r, 4, Z::Accion(4), false);
        interruptor(p, (r.x + r.ancho - 52.0, r.y + 11.0), self.ocultos);
        p.rellenar(
            caja(tarjeta.x + 14.0, y + 48.0, tarjeta.ancho - 28.0, 1.0),
            tema::BORDE,
        );
        let r = caja(tarjeta.x + 4.0, y + 50.0, tarjeta.ancho - 8.0, 42.0);
        self.fila(p, r, 5, Z::Accion(5), false);
        y += tarjeta.alto + 18.0;

        // Las ultimas capturas.
        Self::titulo_de_seccion(p, "ÚLTIMAS CAPTURAS", y);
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
            if self.encima == Some(Z::VerGaleria) {
                tema::ACENTO_ENCIMA
            } else {
                tema::ACENTO
            },
        );
        self.zonas.poner(r, Z::VerGaleria);
        y += 22.0;
        let tarjeta = caja(MARGEN, y, ANCHO - 2.0 * MARGEN, 84.0);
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
                    68.0,
                );
                p.rellenar_redondeado(r, 8.0, tema::TARJETA);
                if let Some(m) = cx.miniaturas.de(p.motor(), ruta, 240) {
                    ui::imagen_cubriendo(p, &m, r, 8.0);
                }
                if self.encima == Some(Z::Captura(n)) {
                    p.trazar_redondeado(r, 8.0, 2.0, tema::ACENTO);
                }
                self.zonas.poner(r, Z::Captura(n));
            }
        }
        y += tarjeta.alto + 14.0;

        // Las ventanas, de dos en dos.
        let ancho_b = (ANCHO - 2.0 * MARGEN - 8.0) / 2.0;
        for k in 0..4 {
            let i = 6 + k;
            let r = caja(
                MARGEN + (k % 2) as f32 * (ancho_b + 8.0),
                y + (k / 2) as f32 * 52.0,
                ancho_b,
                46.0,
            );
            let z = Z::Accion(i);
            p.rellenar_redondeado(
                r,
                12.0,
                if self.encima == Some(z) {
                    tema::TARJETA_ENCIMA
                } else {
                    tema::PANEL
                },
            );
            let a = &self.acciones[i];
            ui::icono_en(
                p,
                a.icono,
                caja(r.x + 8.0, r.y, 32.0, r.alto),
                20.0,
                tema::ACENTO,
            );
            ui::texto_en(
                p,
                a.nombre,
                caja(r.x + 44.0, r.y, r.ancho - 50.0, r.alto),
                14.0,
                tema::TEXTO,
            );
            self.zonas.poner(r, z);
        }
        y += 2.0 * 52.0 + 6.0;

        // Salir, apartado.
        p.rellenar(caja(MARGEN, y, ANCHO - 2.0 * MARGEN, 1.0), tema::BORDE);
        let r = caja(MARGEN, y + 6.0, ANCHO - 2.0 * MARGEN, 40.0);
        self.fila(p, r, SALIR, Z::Accion(SALIR), false);
        let nota = "los pines se cierran";
        let (ancho_n, _) = p.medir_texto(nota, 12.0);
        p.texto(
            nota,
            r.x + r.ancho - ancho_n - 12.0,
            r.y + 12.0,
            12.0,
            tema::TEXTO_3,
        );
    }
}

/// Un interruptor de 40x20 en `(x, y)`.
fn interruptor(p: &Pintor, (x, y): (f32, f32), si: bool) {
    let r = caja(x, y, 40.0, 22.0);
    p.rellenar_redondeado(r, 11.0, if si { tema::VERDE } else { ui::rgb(0x48484a) });
    let cx = if si { x + 29.0 } else { x + 11.0 };
    p.circulo((cx, y + 11.0), 9.0, pindesk_render::Color::BLANCO);
}

fn sin_acentos(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            c => c,
        })
        .collect()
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
        p.trazar_redondeado(
            caja(0.5, 0.5, ancho - 1.0, alto - 1.0),
            0.0,
            1.0,
            tema::BORDE,
        );

        // Cabecera.
        let logo = caja(MARGEN, 16.0, 34.0, 34.0);
        p.rellenar_redondeado(logo, 9.0, tema::ACENTO);
        ui::centrado(p, "P", logo, 18.0, pindesk_render::Color::BLANCO);
        ui::negrita(p, "PinDesk", MARGEN + 46.0, 14.0, 16.0, tema::TEXTO);
        p.circulo((MARGEN + 50.0, 43.0), 4.0, tema::VERDE);
        p.texto(
            "En marcha · Linux",
            MARGEN + 60.0,
            35.0,
            12.0,
            tema::TEXTO_2,
        );
        let ajustes = caja(ANCHO - MARGEN - 38.0, 14.0, 38.0, 38.0);
        if self.encima == Some(Z::Ajustes) {
            p.rellenar_redondeado(ajustes, 10.0, tema::TARJETA_ENCIMA);
        }
        ui::icono_en(p, &material::SETTINGS, ajustes, 22.0, tema::TEXTO);
        self.zonas.poner(ajustes, Z::Ajustes);

        let buscar = caja(MARGEN, 64.0, ANCHO - 2.0 * MARGEN, 44.0);
        ui::campo(
            p,
            buscar,
            &self.buscado,
            "Buscar una acción… (escribe sin más)",
            true,
            true,
        );
        self.zonas.poner(buscar, Z::Buscar);

        if self.buscado.is_empty() {
            self.pintar_cuerpo(p, cx, 122.0);
        } else {
            self.pintar_resultados(p, 122.0);
        }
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
            Some(Z::Accion(i)) => self.elegir(if i >= 100 { i - 100 } else { i }),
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

    fn tecla(&mut self, t: Tecla, _ctrl: bool) -> Respuesta {
        match t {
            Tecla::Esc if !self.buscado.is_empty() => {
                self.buscado.clear();
                self.elegido = 0;
                Respuesta::Repintar
            }
            Tecla::Esc => Respuesta::Cerrar,
            Tecla::Intro if self.buscado.is_empty() => self.elegir(0),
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
        Panel::nuevo(PathBuf::from("/no-existe"), "Ctrl+Alt+X".into(), 2, false)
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
