//! **La ventana de Sincronizar**: sin grupo, crear uno o unirse con el
//! codigo; con el, sincronizar ahora, los aparatos y como anadir otro (el QR
//! y el codigo). Todo lo hace el [`Servicio`]; aqui solo se ensena.

use std::sync::Arc;

use pindesk_render::{Color, Pintor};
use pindesk_sistema::entorno::ahora_utc_ms;
use winit::window::{Window, WindowAttributes};

use super::{Foto, Servicio, grupo::hace_cuanto};
use crate::funciones::{boton, campo, colores};
use crate::principal::Colores;
use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja, tema};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Z {
    Ya,
    Detener,
    Crear,
    Codigo,
    Direccion,
    Unirse,
    Copiar,
    Salir,
}

pub struct Sincronizar {
    s: Arc<Servicio>,
    c: Colores,
    foto: Foto,
    /// El QR del enlace, con cuando se hizo: caduca a los diez minutos.
    qr: Option<(i64, qrcodegen::QrCode)>,
    codigo: String,
    direccion: String,
    foco: Z,
    zonas: Zonas<Z>,
    encima: Option<Z>,
    /// Ya pulso «Salir del grupo» una vez.
    seguro: bool,
}

pub fn abrir(s: Arc<Servicio>, oscuro: bool) -> (WindowAttributes, Box<dyn Pantalla>) {
    let atr = Window::default_attributes()
        .with_title("PinDesk — Sincronizar")
        .with_inner_size(winit::dpi::LogicalSize::new(540.0, 720.0))
        .with_min_inner_size(winit::dpi::LogicalSize::new(420.0, 560.0));
    (atr, Box::new(Sincronizar::nueva(s, oscuro)))
}

const MARGEN: f32 = 24.0;
const CABECERA: f32 = 64.0;

impl Sincronizar {
    fn nueva(s: Arc<Servicio>, oscuro: bool) -> Sincronizar {
        let mut v = Sincronizar {
            foto: Foto::default(),
            s,
            c: colores(oscuro),
            qr: None,
            codigo: String::new(),
            direccion: String::new(),
            foco: Z::Codigo,
            zonas: Zonas::default(),
            encima: None,
            seguro: false,
        };
        v.refrescar();
        v
    }

    fn hacer(&mut self, z: Z) -> Respuesta {
        if z != Z::Salir {
            self.seguro = false;
        }
        match z {
            Z::Ya => self.s.sincronizar_ya(),
            Z::Detener => self.s.detener(),
            Z::Crear => self.s.crear_grupo(),
            Z::Codigo | Z::Direccion => self.foco = z,
            Z::Unirse => self.s.unirse(&self.codigo, &self.direccion),
            Z::Copiar => {
                if let Some(c) = &self.foto.codigo {
                    return Respuesta::CopiarTexto(c.clone());
                }
            }
            Z::Salir if self.seguro => {
                self.seguro = false;
                self.s.salir_del_grupo();
            }
            Z::Salir => self.seguro = true,
        }
        Respuesta::Repintar
    }

    fn un_boton(&mut self, p: &Pintor, z: Z, r: pindesk_render::RectF, texto: &str, fuerte: bool) {
        boton(p, &self.c, r, None, texto, fuerte, self.encima == Some(z));
        self.zonas.poner(r, z);
    }

    /// Lo que se esta haciendo o como acabo lo ultimo. Devuelve donde acaba.
    fn pintar_marcha(&mut self, p: &Pintor, y: f32, ancho: f32) -> f32 {
        let c = self.c;
        let m = self.s.marcha();
        let w = ancho - 2.0 * MARGEN;
        if let Some(t) = &m.trabajo {
            p.texto_linea(&t.texto, MARGEN, y, 13.0, w, c.texto);
            let r = caja(MARGEN, y + 24.0, w, 5.0);
            p.rellenar_redondeado(r, 2.5, c.buscador);
            if let Some(parte) = t.parte {
                p.rellenar_redondeado(caja(r.x, r.y, (w * parte).max(5.0), 5.0), 2.5, c.enviar);
            }
            return y + 42.0;
        }
        let Some((texto, bien)) = &m.ultimo else {
            return y;
        };
        let color = if *bien { c.apagado } else { tema::ROJO };
        // Los avisos pueden ser muchos: los primeros renglones bastan.
        let corto: String = texto.lines().take(6).collect::<Vec<_>>().join("\n");
        let (_, h) = p.medir_texto_ajustado(&corto, 12.5, w);
        p.texto_ajustado(&corto, MARGEN, y, 12.5, w, color);
        y + h + 14.0
    }

    fn pintar_sin_grupo(&mut self, p: &Pintor, ancho: f32) {
        let c = self.c;
        let w = ancho - 2.0 * MARGEN;
        let parrafo = |t: &str, y: f32| {
            let (_, h) = p.medir_texto_ajustado(t, 13.0, w);
            p.texto_ajustado(t, MARGEN, y, 13.0, w, c.apagado);
            y + h
        };
        let mut y = CABECERA + 22.0;
        ui::negrita(
            p,
            "¿Ya usas PinDesk en otro aparato?",
            MARGEN,
            y,
            15.0,
            c.texto,
        );
        y = parrafo(
            "En el iPhone, el móvil o el otro ordenador, abre Sincronizar y escribe aquí el código \
             que enseña. También vale pegar su enlace.",
            y + 26.0,
        ) + 14.0;
        let r = caja(MARGEN, y, w, 40.0);
        campo(
            p,
            &c,
            r,
            &self.codigo,
            "Código, como K7Q2M-9XMPA",
            self.foco == Z::Codigo,
        );
        self.zonas.poner(r, Z::Codigo);
        y += 50.0;
        let r = caja(MARGEN, y, w - 130.0, 40.0);
        campo(
            p,
            &c,
            r,
            &self.direccion,
            "Su dirección, si no aparece solo",
            self.foco == Z::Direccion,
        );
        self.zonas.poner(r, Z::Direccion);
        self.un_boton(
            p,
            Z::Unirse,
            caja(ancho - MARGEN - 118.0, y, 118.0, 40.0),
            "Unirme",
            true,
        );
        y = self.pintar_marcha(p, y + 56.0, ancho) + 14.0;
        p.rellenar(caja(MARGEN, y, w, 1.0), c.separador);
        y += 20.0;
        ui::negrita(p, "¿Es el primero?", MARGEN, y, 15.0, c.texto);
        y = parrafo(
            "Crea un grupo aquí y une después los demás con su código. Todo va directo de un \
             aparato a otro por tu Wi-Fi, cifrado; no pasa por ningún servidor.",
            y + 26.0,
        ) + 14.0;
        self.un_boton(
            p,
            Z::Crear,
            caja(MARGEN, y, 170.0, 38.0),
            "Crear un grupo",
            false,
        );
    }

    fn pintar_con_grupo(&mut self, p: &Pintor, ancho: f32, alto: f32, codigo: &str) {
        let c = self.c;
        let w = ancho - 2.0 * MARGEN;
        let m = self.s.marcha();
        let mut y = CABECERA + 18.0;
        let r = caja(MARGEN, y, w, 42.0);
        if m.trabajo.as_ref().is_some_and(|t| t.manual) {
            self.un_boton(p, Z::Detener, r, "Detener", false);
        } else {
            self.un_boton(p, Z::Ya, r, "Sincronizar ahora", true);
        }
        y = self.pintar_marcha(p, y + 56.0, ancho) + 8.0;

        ui::negrita(p, "Tus aparatos", MARGEN, y, 14.0, c.texto);
        y += 28.0;
        if self.foto.filas.is_empty() {
            p.texto_linea(
                "Todavía ninguno: une el primero con el código de abajo.",
                MARGEN,
                y,
                13.0,
                w,
                c.apagado,
            );
            y += 26.0;
        }
        // Lo de abajo (el QR) ocupa siempre lo mismo: los que no quepan se
        // cuentan.
        let abajo = 250.0;
        let caben = (((alto - abajo - y) / 44.0).floor() as usize).max(1);
        let filas = std::mem::take(&mut self.foto.filas);
        for f in filas.iter().take(caben) {
            let contesta = m.contestan.contains(&f.miembro.id);
            p.circulo(
                (MARGEN + 6.0, y + 17.0),
                5.0,
                if contesta { tema::VERDE } else { c.separador },
            );
            p.texto_linea(&f.miembro.nombre, MARGEN + 24.0, y, 14.0, w - 24.0, c.texto);
            let cuando = if f.miembro.ultima_vez > 0 {
                format!(
                    "Sincronizado {}",
                    hace_cuanto(f.miembro.ultima_vez, ahora_utc_ms())
                )
            } else {
                "Sin sincronizar todavía".into()
            };
            let que = if f.miembro.movil {
                "Móvil"
            } else {
                "Ordenador"
            };
            let linea = format!(
                "{que} · {} · {cuando}",
                if contesta {
                    "conectado"
                } else {
                    "sin conexión"
                }
            );
            p.texto_linea(&linea, MARGEN + 24.0, y + 19.0, 12.0, w - 24.0, c.apagado);
            y += 44.0;
        }
        if filas.len() > caben {
            let mas = format!("y {} más", filas.len() - caben);
            p.texto_linea(&mas, MARGEN + 24.0, y - 4.0, 12.0, w, c.apagado);
        }
        self.foto.filas = filas;

        let y = alto - abajo + 14.0;
        p.rellenar(caja(MARGEN, y, w, 1.0), c.separador);
        let y = y + 16.0;
        let lado = 150.0;
        self.pintar_qr(p, MARGEN, y, lado);
        let x = MARGEN + lado + 20.0;
        let ancho_t = ancho - MARGEN - x;
        ui::negrita(p, "Añadir otro aparato", x, y, 14.0, c.texto);
        p.texto_ajustado(
            "En el otro, abre Sincronizar y escanea este QR, o escribe el código:",
            x,
            y + 24.0,
            12.5,
            ancho_t,
            c.apagado,
        );
        let (_, h) = p.medir_texto_ajustado(
            "En el otro, abre Sincronizar y escanea este QR, o escribe el código:",
            12.5,
            ancho_t,
        );
        let y2 = y + 24.0 + h + 8.0;
        ui::negrita(p, codigo, x, y2, 20.0, c.texto);
        self.un_boton(
            p,
            Z::Copiar,
            caja(x, y2 + 34.0, 130.0, 30.0),
            "Copiar código",
            false,
        );
        let texto = if self.seguro {
            "Pulsa otra vez para salir"
        } else {
            "Salir del grupo"
        };
        let (wt, _) = p.medir_texto(texto, 12.5);
        let r = caja(MARGEN, alto - 40.0, wt + 8.0, 24.0);
        p.texto(texto, r.x, r.y + 4.0, 12.5, tema::ROJO);
        self.zonas.poner(r, Z::Salir);
        if self.seguro {
            p.texto_linea(
                "No se borra ningún chat.",
                r.x + r.ancho + 8.0,
                r.y + 4.0,
                12.5,
                w - r.ancho,
                c.apagado,
            );
        }
    }

    fn pintar_qr(&mut self, p: &Pintor, x: f32, y: f32, lado: f32) {
        let ahora = ahora_utc_ms();
        // Se rehace a media vida: el que se esta escaneando aun vale.
        let vale = pindesk_sincro::emparejar::VIGENCIA_QR_MS / 2;
        if self.qr.as_ref().is_none_or(|(t, _)| ahora - t > vale) {
            self.qr = self.s.enlace().and_then(|e| {
                qrcodegen::QrCode::encode_text(&e, qrcodegen::QrCodeEcc::Medium)
                    .ok()
                    .map(|q| (ahora, q))
            });
        }
        let Some((_, q)) = &self.qr else {
            return;
        };
        // Siempre negro sobre blanco, tambien de noche: si no, no se lee.
        p.rellenar_redondeado(caja(x, y, lado, lado), 8.0, Color::BLANCO);
        let n = q.size();
        let punto = (lado - 14.0) / n as f32;
        for j in 0..n {
            // Los seguidos de una fila, de una vez: sin rayitas entre ellos.
            let mut i = 0;
            while i < n {
                let desde = i;
                while i < n && q.get_module(i, j) {
                    i += 1;
                }
                if i > desde {
                    p.rellenar(
                        caja(
                            x + 7.0 + desde as f32 * punto,
                            y + 7.0 + j as f32 * punto,
                            (i - desde) as f32 * punto,
                            punto + 0.3,
                        ),
                        Color::NEGRO,
                    );
                }
                i += 1;
            }
        }
    }
}

impl Pantalla for Sincronizar {
    fn nombre(&self) -> &'static str {
        "sincronizar"
    }

    fn refrescar(&mut self) {
        let antes = self.foto.codigo.take();
        self.foto = self.s.foto();
        if antes != self.foto.codigo {
            self.qr = None;
            self.codigo.clear();
            self.direccion.clear();
        }
    }

    fn pintar(&mut self, p: &Pintor, _cx: &mut Contexto, ancho: f32, alto: f32) {
        let c = self.c;
        self.zonas.limpiar();
        p.limpiar(c.lista);
        p.rellenar(caja(0.0, CABECERA - 1.0, ancho, 1.0), c.separador);
        p.circulo((35.0, CABECERA / 2.0), 19.0, c.enviar);
        ui::icono_en(
            p,
            &ui::iconos::SINCRONIZAR,
            caja(16.0, CABECERA / 2.0 - 19.0, 38.0, 38.0),
            22.0,
            Color::BLANCO,
        );
        ui::negrita(p, "Sincronizar", 66.0, 13.0, 17.0, c.texto);
        let linea = format!("Este equipo es «{}»", self.foto.nombre);
        p.texto_linea(&linea, 66.0, 37.0, 12.0, ancho - 90.0, c.apagado);
        match self.foto.codigo.clone() {
            Some(cod) => self.pintar_con_grupo(p, ancho, alto, &cod),
            None => self.pintar_sin_grupo(p, ancho),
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
        match self.zonas.en(x, y) {
            Some(z) if !derecho => self.hacer(z),
            _ => Respuesta::Nada,
        }
    }

    fn tecla(&mut self, t: Tecla, ctrl: bool) -> Respuesta {
        let sin_grupo = self.foto.codigo.is_none();
        let escrito = if self.foco == Z::Direccion {
            &mut self.direccion
        } else {
            &mut self.codigo
        };
        match t {
            Tecla::Esc => Respuesta::Cerrar,
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("w") => Respuesta::Cerrar,
            Tecla::Intro if sin_grupo => self.hacer(Z::Unirse),
            Tecla::Intro => self.hacer(Z::Ya),
            Tecla::Borrar if sin_grupo => {
                escrito.pop();
                Respuesta::Repintar
            }
            Tecla::Arriba | Tecla::Abajo if sin_grupo => {
                self.foco = if self.foco == Z::Codigo {
                    Z::Direccion
                } else {
                    Z::Codigo
                };
                Respuesta::Repintar
            }
            Tecla::Texto(s) if ctrl && s.eq_ignore_ascii_case("v") && sin_grupo => {
                if let Some(t) = arboard::Clipboard::new()
                    .ok()
                    .and_then(|mut c| c.get_text().ok())
                {
                    // Un enlace o un codigo caben de sobra.
                    *escrito = t.trim().chars().take(400).collect();
                }
                Respuesta::Repintar
            }
            Tecla::Texto(s) if !ctrl && sin_grupo => {
                escrito.extend(s.chars().filter(|c| !c.is_control()));
                Respuesta::Repintar
            }
            _ => Respuesta::Nada,
        }
    }
}

/// Lo que se ve en la barra de los chats: trabajando, o que lo ultimo fallo.
pub fn punto() -> Option<Color> {
    let m = super::servicio()?.marcha();
    if m.trabajo.is_some() {
        Some(tema::ACENTO)
    } else if m.ultimo.is_some_and(|(_, bien)| !bien) {
        Some(tema::ROJO)
    } else {
        None
    }
}
