//! **La ventana de PinDesk**: los proyectos a la izquierda y el chat del
//! elegido a la derecha, como la de Windows (y como el movil). Lee y escribe
//! los mismos ficheros (`chat.rs`), asi que un proyecto que llega de
//! Windows o de Android se abre aqui tal cual.
//!
//! - La lista: «Mensajes guardados» arriba, luego lo ultimo tocado; el
//!   buscador filtra por nombre y por la ultima linea; «+» crea uno.
//! - El chat: las notas, las fotos (un clic la deja flotando como pin), los
//!   archivos y las notas de voz (con su texto si ya se paso), con el dia
//!   entre medias y el codigo de cada mensaje (`#12·K7Q2`) como en Windows.
//! - Escribir: Intro manda la nota; Ctrl+V pega la imagen copiada; un
//!   fichero soltado encima entra en el chat.
//!
//! Teclado: escribir va a la caja de abajo; Ctrl+F busca un proyecto;
//! Ctrl+N crea uno; Alt o Ctrl con ↑ ↓ cambian de proyecto; AvPag y RePag
//! desplazan el chat; Esc borra la busqueda o cancela.

use std::path::PathBuf;

use pindesk_proyecto::almacen::Ficha;
use pindesk_proyecto::cuaderno::{Clase, Mensaje};
use pindesk_render::icono::{Icono, material};
use pindesk_render::{Color, Pintor, RectF};

use crate::chat;
use crate::orden::Orden;
use crate::ui::{self, Contexto, Pantalla, Respuesta, Tecla, Zonas, caja, tema};

const LISTA: f32 = 340.0;
const FILA: f32 = 68.0;
const CABECERA: f32 = 64.0;
const CAJA: f32 = 72.0;
const ANCHO_BURBUJA: f32 = 520.0;
const LADO_FOTO: f32 = 340.0;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Z {
    Buscar,
    Nuevo,
    Proyecto(usize),
    Escribir,
    Enviar,
    Pegar,
    Mensaje(usize),
    Foto(usize),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Foco {
    Escribir,
    Buscar,
    Nuevo,
}

pub struct Principal {
    raiz: PathBuf,
    proyectos: Vec<Ficha>,
    elegido: Option<String>,
    mensajes: Vec<Mensaje>,
    escrito: String,
    buscado: String,
    nuevo: String,
    foco: Foco,
    /// Cuanto se subio el chat desde abajo del todo.
    desde_abajo: f32,
    alto_chat: f32,
    alto_vista: f32,
    desplazada_lista: f32,
    zonas: Zonas<Z>,
    encima: Option<Z>,
}

impl Principal {
    pub fn nueva(raiz: PathBuf) -> Principal {
        let mut p = Principal {
            raiz,
            proyectos: Vec::new(),
            elegido: None,
            mensajes: Vec::new(),
            escrito: String::new(),
            buscado: String::new(),
            nuevo: String::new(),
            foco: Foco::Escribir,
            desde_abajo: 0.0,
            alto_chat: 0.0,
            alto_vista: 0.0,
            desplazada_lista: 0.0,
            zonas: Zonas::default(),
            encima: None,
        };
        p.refrescar();
        p
    }

    fn visibles(&self) -> Vec<usize> {
        let q = self.buscado.to_lowercase();
        (0..self.proyectos.len())
            .filter(|&i| {
                let f = &self.proyectos[i];
                q.is_empty()
                    || f.nombre.to_lowercase().contains(&q)
                    || f.resumen.to_lowercase().contains(&q)
            })
            .collect()
    }

    fn abrir(&mut self, id: &str) {
        self.elegido = Some(id.to_string());
        self.mensajes = chat::mensajes(&self.raiz, id);
        self.desde_abajo = 0.0;
        self.foco = Foco::Escribir;
    }

    fn ficha(&self) -> Option<&Ficha> {
        let id = self.elegido.as_deref()?;
        self.proyectos.iter().find(|f| f.id == id)
    }

    fn enviar(&mut self) -> Respuesta {
        let texto = self.escrito.trim().to_string();
        let Some(id) = self.elegido.clone() else {
            return Respuesta::Nada;
        };
        if texto.is_empty() {
            return Respuesta::Nada;
        }
        match chat::escribir(&self.raiz, &id, &texto) {
            Ok(_) => {
                self.escrito.clear();
                self.refrescar();
                Respuesta::Repintar
            }
            Err(e) => Respuesta::Avisar("No se pudo guardar el mensaje".into(), e.to_string()),
        }
    }

    fn crear(&mut self) -> Respuesta {
        let nombre = self.nuevo.trim().to_string();
        if nombre.is_empty() {
            self.foco = Foco::Escribir;
            return Respuesta::Repintar;
        }
        match chat::crear(&self.raiz, &nombre) {
            Ok(id) => {
                self.nuevo.clear();
                self.refrescar();
                self.abrir(&id);
                Respuesta::Repintar
            }
            Err(e) => Respuesta::Avisar("No se pudo crear el proyecto".into(), e.to_string()),
        }
    }

    fn mover_eleccion(&mut self, paso: isize) -> Respuesta {
        let v = self.visibles();
        if v.is_empty() {
            return Respuesta::Nada;
        }
        let ahora = v
            .iter()
            .position(|&i| Some(self.proyectos[i].id.as_str()) == self.elegido.as_deref())
            .unwrap_or(0) as isize;
        let k = (ahora + paso).clamp(0, v.len() as isize - 1) as usize;
        let id = self.proyectos[v[k]].id.clone();
        self.abrir(&id);
        Respuesta::Repintar
    }

    fn desplazar_chat(&mut self, dy: f32) -> Respuesta {
        let max = (self.alto_chat - self.alto_vista).max(0.0);
        let nuevo = (self.desde_abajo + dy).clamp(0.0, max);
        if nuevo == self.desde_abajo {
            return Respuesta::Nada;
        }
        self.desde_abajo = nuevo;
        Respuesta::Repintar
    }

    // ---- Pintar ---------------------------------------------------------

    fn pintar_lista(&mut self, p: &Pintor, alto: f32) {
        p.rellenar(caja(0.0, 0.0, LISTA, alto), tema::PANEL);
        p.rellenar(caja(LISTA - 1.0, 0.0, 1.0, alto), tema::BORDE);
        let buscar = caja(12.0, 12.0, LISTA - 24.0 - 50.0, 40.0);
        ui::campo(
            p,
            buscar,
            &self.buscado,
            "Buscar",
            self.foco == Foco::Buscar,
            true,
        );
        self.zonas.poner(buscar, Z::Buscar);
        let mas = caja(LISTA - 12.0 - 42.0, 11.0, 42.0, 42.0);
        p.circulo(
            (mas.x + 21.0, mas.y + 21.0),
            21.0,
            if self.encima == Some(Z::Nuevo) {
                tema::ACENTO_ENCIMA
            } else {
                tema::ACENTO
            },
        );
        ui::icono_en(p, &material::ADD, mas, 24.0, Color::BLANCO);
        self.zonas.poner(mas, Z::Nuevo);

        let arriba = 64.0;
        p.rellenar(caja(0.0, arriba - 1.0, LISTA - 1.0, 1.0), tema::BORDE);
        let mut y = arriba - self.desplazada_lista;
        p.con_recorte(caja(0.0, arriba, LISTA - 1.0, alto - arriba), |p| {
            if self.foco == Foco::Nuevo {
                let r = caja(12.0, y + 12.0, LISTA - 24.0, 44.0);
                ui::campo(
                    p,
                    r,
                    &self.nuevo,
                    "Nombre del proyecto nuevo · Intro",
                    true,
                    false,
                );
                y += FILA;
            }
            let visibles = self.visibles();
            if visibles.is_empty() {
                ui::centrado(
                    p,
                    "Ningún proyecto se llama así",
                    caja(0.0, y + 20.0, LISTA, 24.0),
                    13.0,
                    tema::TEXTO_2,
                );
            }
            for i in visibles {
                let r = caja(0.0, y, LISTA - 1.0, FILA);
                y += FILA;
                if r.y > alto || r.y + r.alto < arriba {
                    continue;
                }
                let f = &self.proyectos[i];
                let elegido = Some(f.id.as_str()) == self.elegido.as_deref();
                if elegido {
                    p.rellenar(r, ui::rgb(0x2b4a6e));
                } else if self.encima == Some(Z::Proyecto(i)) {
                    p.rellenar(r, tema::TARJETA);
                }
                ui::avatar(p, &f.nombre, (36.0, r.y + FILA / 2.0), 24.0);
                let x = 72.0;
                let ancho = LISTA - x - 14.0;
                let cuando = if f.tocado > 0 {
                    let hoy = ui::dia_local(pindesk_sistema::entorno::ahora_utc_ms());
                    let dia = ui::dia_local(f.tocado);
                    if dia == hoy {
                        ui::hora(f.tocado)
                    } else {
                        ui::nombre_de_dia(dia, hoy)
                    }
                } else {
                    String::new()
                };
                let (ancho_c, _) = p.medir_texto(&cuando, 12.0);
                p.texto(
                    &cuando,
                    LISTA - 14.0 - ancho_c,
                    r.y + 15.0,
                    12.0,
                    tema::TEXTO_3,
                );
                p.texto_linea(
                    &f.nombre,
                    x,
                    r.y + 13.0,
                    15.0,
                    ancho - ancho_c - 8.0,
                    tema::TEXTO,
                );
                let resumen = if !f.resumen.is_empty() {
                    f.resumen.replace('\n', " ")
                } else if f.hojas > 0 {
                    format!("{} hojas", f.hojas)
                } else {
                    "Sin mensajes todavía".into()
                };
                p.texto_linea(
                    &resumen,
                    x,
                    r.y + 37.0,
                    13.0,
                    ancho,
                    if elegido {
                        ui::rgb(0xc7d6ea)
                    } else {
                        tema::TEXTO_2
                    },
                );
                self.zonas.poner(r, Z::Proyecto(i));
            }
        });
    }

    /// Lo que mide de alto un mensaje en el chat (sin el hueco).
    fn alto_de(&self, p: &Pintor, cx: &mut Contexto, m: &Mensaje) -> f32 {
        let pie = 22.0;
        if let Some(f) = self.foto_de(m) {
            let (w, h) = cx
                .miniaturas
                .de(p.motor(), &f, 720)
                .map(|m| m.tamano())
                .unwrap_or((340, 220));
            let escala = (LADO_FOTO / w as f32).min(LADO_FOTO / h as f32).min(1.0);
            let pie_texto = if m.texto.trim().is_empty() {
                0.0
            } else {
                p.medir_parrafo(m.texto.trim(), 14.0, ANCHO_BURBUJA - 28.0, &[])
                    .1
                    + 8.0
            };
            return h as f32 * escala + 16.0 + pie_texto + pie;
        }
        let texto = cuerpo(m);
        p.medir_parrafo(
            &texto,
            14.0,
            ANCHO_BURBUJA - 28.0 - icono_de(m).map_or(0.0, |_| 30.0),
            &[],
        )
        .1 + 20.0
            + pie
    }

    fn foto_de(&self, m: &Mensaje) -> Option<PathBuf> {
        if !chat::es_imagen(m) {
            return None;
        }
        chat::fichero(&self.raiz, self.elegido.as_deref()?, m)
    }

    fn pintar_chat(&mut self, p: &Pintor, cx: &mut Contexto, ancho: f32, alto: f32) {
        let x0 = LISTA;
        let ancho_c = ancho - LISTA;
        p.rellenar(caja(x0, 0.0, ancho_c, alto), ui::rgb(0x161618));
        let Some(f) = self.ficha().cloned() else {
            ui::icono_en(
                p,
                &material::FORUM,
                caja(x0, alto / 2.0 - 70.0, ancho_c, 48.0),
                44.0,
                tema::TEXTO_3,
            );
            ui::centrado(
                p,
                "Elige un proyecto",
                caja(x0, alto / 2.0 - 10.0, ancho_c, 24.0),
                17.0,
                tema::TEXTO,
            );
            return;
        };

        // Cabecera.
        p.rellenar(caja(x0, 0.0, ancho_c, CABECERA), tema::FONDO_C);
        p.rellenar(caja(x0, CABECERA - 1.0, ancho_c, 1.0), tema::BORDE);
        ui::avatar(p, &f.nombre, (x0 + 36.0, CABECERA / 2.0), 20.0);
        ui::negrita(p, &f.nombre, x0 + 68.0, 11.0, 17.0, tema::TEXTO);
        let n = self.mensajes.len();
        let mut sub = format!("{n} {}", if n == 1 { "mensaje" } else { "mensajes" });
        if let Some(a) = &f.aparato {
            sub.push_str(&format!(" · creado en {a}"));
        }
        p.texto(&sub, x0 + 68.0, 37.0, 12.0, tema::TEXTO_2);

        // Los mensajes, de abajo arriba.
        let arriba = CABECERA;
        let abajo = alto - CAJA;
        self.alto_vista = abajo - arriba;
        let hoy = ui::dia_local(pindesk_sistema::entorno::ahora_utc_ms());
        let mut altos = Vec::with_capacity(self.mensajes.len());
        let mut total = 16.0;
        let mut dia_antes = None;
        for m in &self.mensajes {
            let dia = ui::dia_local(m.cuando);
            let separador = if dia_antes != Some(dia) { 44.0 } else { 0.0 };
            dia_antes = Some(dia);
            let h = self.alto_de(p, cx, m);
            altos.push((separador, h));
            total += separador + h + 10.0;
        }
        self.alto_chat = total;
        self.desde_abajo = self.desde_abajo.min((total - self.alto_vista).max(0.0));
        let mut y = if total < self.alto_vista {
            arriba + 8.0
        } else {
            abajo - total + self.desde_abajo
        };
        let mensajes = std::mem::take(&mut self.mensajes);
        p.con_recorte(caja(x0, arriba, ancho_c, abajo - arriba), |p| {
            if mensajes.is_empty() {
                ui::icono_en(
                    p,
                    &material::EDIT_NOTE,
                    caja(x0, alto / 2.0 - 80.0, ancho_c, 48.0),
                    44.0,
                    tema::TEXTO_3,
                );
                ui::centrado(
                    p,
                    "Aún no hay mensajes",
                    caja(x0, alto / 2.0 - 20.0, ancho_c, 24.0),
                    17.0,
                    tema::TEXTO,
                );
                ui::centrado(
                    p,
                    "Escribe abajo, pega una imagen (Ctrl+V) o arrastra un archivo aquí.",
                    caja(x0, alto / 2.0 + 8.0, ancho_c, 20.0),
                    13.0,
                    tema::TEXTO_2,
                );
            }
            let mut dia_antes = None;
            for (i, m) in mensajes.iter().enumerate() {
                let (sep, h) = altos[i];
                let dia = ui::dia_local(m.cuando);
                if dia_antes != Some(dia) {
                    dia_antes = Some(dia);
                    if y + sep > arriba && y < abajo {
                        let t = ui::nombre_de_dia(dia, hoy);
                        let (w, _) = p.medir_texto(&t, 12.0);
                        let r = caja(x0 + (ancho_c - w - 24.0) / 2.0, y + 10.0, w + 24.0, 24.0);
                        p.rellenar_redondeado(r, 12.0, ui::rgb(0x2a2d3e));
                        ui::centrado(p, &t, r, 12.0, tema::TEXTO);
                    }
                    y += sep;
                }
                if y + h > arriba && y < abajo {
                    self.pintar_mensaje(p, cx, i, m, x0 + 20.0, y, h);
                }
                y += h + 10.0;
            }
        });
        self.mensajes = mensajes;

        // La caja de escribir.
        p.rellenar(caja(x0, abajo, ancho_c, CAJA), tema::FONDO_C);
        p.rellenar(caja(x0, abajo, ancho_c, 1.0), tema::BORDE);
        let pegar = caja(x0 + 14.0, abajo + 14.0, 44.0, 44.0);
        boton_redondo(
            p,
            pegar,
            &material::CONTENT_PASTE,
            self.encima == Some(Z::Pegar),
            false,
        );
        self.zonas.poner(pegar, Z::Pegar);
        let campo = caja(x0 + 66.0, abajo + 14.0, ancho_c - 66.0 - 72.0, 44.0);
        ui::campo(
            p,
            campo,
            &self.escrito,
            "Escribe algo…",
            self.foco == Foco::Escribir,
            false,
        );
        self.zonas.poner(campo, Z::Escribir);
        let enviar = caja(x0 + ancho_c - 58.0, abajo + 14.0, 44.0, 44.0);
        boton_redondo(
            p,
            enviar,
            &material::SEND,
            self.encima == Some(Z::Enviar),
            true,
        );
        self.zonas.poner(enviar, Z::Enviar);
    }

    #[allow(clippy::too_many_arguments)]
    fn pintar_mensaje(
        &mut self,
        p: &Pintor,
        cx: &mut Contexto,
        i: usize,
        m: &Mensaje,
        x: f32,
        y: f32,
        h: f32,
    ) {
        let foto = self.foto_de(m);
        let mapa = foto
            .as_ref()
            .and_then(|f| cx.miniaturas.de(p.motor(), f, 720));
        let ancho = if let Some(mp) = &mapa {
            let (w, hh) = mp.tamano();
            let escala = (LADO_FOTO / w as f32).min(LADO_FOTO / hh as f32).min(1.0);
            (w as f32 * escala + 16.0).max(180.0)
        } else if foto.is_some() {
            LADO_FOTO + 16.0
        } else {
            let t = cuerpo(m);
            let extra = icono_de(m).map_or(0.0, |_| 30.0);
            let (w, _) = p.medir_parrafo(&t, 14.0, ANCHO_BURBUJA - 28.0 - extra, &[]);
            (w + 28.0 + extra).max(150.0)
        };
        let r = caja(x, y, ancho.min(ANCHO_BURBUJA), h);
        let encima = matches!(self.encima, Some(Z::Mensaje(k) | Z::Foto(k)) if k == i);
        p.rellenar_redondeado(
            r,
            14.0,
            if encima {
                ui::rgb(0x375a86)
            } else {
                tema::BURBUJA
            },
        );
        self.zonas.poner(r, Z::Mensaje(i));
        let mut ty = y + 10.0;
        if let Some(f) = &foto {
            let zona = caja(x + 8.0, y + 8.0, r.ancho - 16.0, LADO_FOTO);
            if let Some(mp) = &mapa {
                let d = ui::imagen_cabiendo(p, mp, zona, 10.0);
                self.zonas.poner(d, Z::Foto(i));
                ty = d.y + d.alto + 8.0;
            } else {
                let d = caja(zona.x, zona.y, zona.ancho, 204.0);
                p.rellenar_redondeado(d, 10.0, ui::rgba(0x000000, 0.25));
                ui::icono_en(p, &material::IMAGE, d, 32.0, tema::TEXTO_2);
                ty = d.y + d.alto + 8.0;
            }
            let _ = f;
            if !m.texto.trim().is_empty() {
                p.parrafo(
                    m.texto.trim(),
                    x + 14.0,
                    ty,
                    14.0,
                    ANCHO_BURBUJA - 28.0,
                    &[],
                    tema::TEXTO,
                );
            }
        } else {
            let mut tx = x + 14.0;
            if let Some(ic) = icono_de(m) {
                ui::icono_en(p, ic, caja(x + 10.0, ty, 24.0, 22.0), 20.0, tema::TEXTO);
                tx += 30.0;
            }
            p.parrafo(
                &cuerpo(m),
                tx,
                ty,
                14.0,
                ANCHO_BURBUJA - 28.0 - (tx - x - 14.0),
                &[],
                tema::TEXTO,
            );
        }
        // El pie: el codigo del mensaje y la hora.
        let pie_y = y + h - 20.0;
        let mut px = x + 12.0;
        if let Some(c) = m.codigo_chat() {
            let t = format!("#{c}");
            let (w, _) = p.medir_texto(&t, 11.0);
            let et = caja(px, pie_y - 1.0, w + 10.0, 17.0);
            p.rellenar_redondeado(et, 5.0, ui::rgba(0xffffff, 0.12));
            p.texto(&t, px + 5.0, pie_y, 11.0, ui::rgb(0xc7d6ea));
            px += et.ancho + 8.0;
        }
        p.texto(&ui::hora(m.cuando), px, pie_y, 11.0, ui::rgb(0xa9b8cc));
    }
}

/// Lo que se lee de un mensaje que no es foto.
fn cuerpo(m: &Mensaje) -> String {
    match m.clase {
        Some(Clase::Voz) => {
            let s = m.duracion_ms / 1000;
            let t = m
                .transcripcion
                .as_deref()
                .filter(|t| !t.trim().is_empty())
                .unwrap_or("Nota de voz");
            format!("{t}  ({}:{:02})", s / 60, s % 60)
        }
        Some(Clase::Archivo | Clase::Pagina) => {
            let kb = m.bytes as f64 / 1024.0;
            let peso = if kb >= 1024.0 {
                format!("{:.1} MB", kb / 1024.0)
            } else {
                format!("{kb:.0} KB")
            };
            let nombre = if m.nombre.is_empty() {
                "Archivo"
            } else {
                &m.nombre
            };
            if m.bytes > 0 {
                format!("{nombre}\n{peso}")
            } else {
                nombre.to_string()
            }
        }
        _ => {
            let t = m.resumen();
            if t.trim().is_empty() {
                if m.nombre.is_empty() {
                    "(vacío)".into()
                } else {
                    m.nombre.clone()
                }
            } else {
                t
            }
        }
    }
}

fn icono_de(m: &Mensaje) -> Option<&'static Icono> {
    match m.clase {
        Some(Clase::Voz) => Some(&material::MIC),
        Some(Clase::Archivo) => Some(&material::DESCRIPTION),
        Some(Clase::Pagina) => Some(&material::MENU_BOOK),
        Some(Clase::Proyecto) => Some(&material::FOLDER),
        Some(Clase::MiniApp) => Some(&material::CHECKLIST),
        Some(Clase::Imagen | Clase::Dibujo) => Some(&material::IMAGE),
        _ => None,
    }
}

fn boton_redondo(p: &Pintor, r: RectF, icono: &Icono, encima: bool, lleno: bool) {
    let c = (r.x + r.ancho / 2.0, r.y + r.alto / 2.0);
    let fondo = match (lleno, encima) {
        (true, false) => tema::ACENTO,
        (true, true) => tema::ACENTO_ENCIMA,
        (false, true) => tema::TARJETA_ENCIMA,
        (false, false) => tema::TARJETA,
    };
    p.circulo(c, r.ancho / 2.0, fondo);
    ui::icono_en(
        p,
        icono,
        r,
        20.0,
        if lleno { Color::BLANCO } else { tema::TEXTO },
    );
}

impl Pantalla for Principal {
    fn nombre(&self) -> &'static str {
        "proyectos"
    }

    fn refrescar(&mut self) {
        self.proyectos = chat::proyectos(&self.raiz);
        let sigue = self
            .elegido
            .as_ref()
            .is_some_and(|id| self.proyectos.iter().any(|f| &f.id == id));
        if sigue {
            let id = self.elegido.clone().unwrap_or_default();
            self.mensajes = chat::mensajes(&self.raiz, &id);
        } else if let Some(f) = self.proyectos.first() {
            let id = f.id.clone();
            self.abrir(&id);
        }
    }

    fn pintar(&mut self, p: &Pintor, cx: &mut Contexto, ancho: f32, alto: f32) {
        self.zonas.limpiar();
        p.limpiar(tema::FONDO_C);
        self.pintar_chat(p, cx, ancho, alto);
        self.pintar_lista(p, alto);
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
        let z = self.zonas.en(x, y);
        if derecho {
            return match z {
                Some(Z::Mensaje(i) | Z::Foto(i)) => match self.mensajes.get(i) {
                    Some(m) if !m.texto.trim().is_empty() => {
                        Respuesta::CopiarTexto(m.texto.trim().to_string())
                    }
                    _ => Respuesta::Nada,
                },
                _ => Respuesta::Nada,
            };
        }
        match z {
            Some(Z::Buscar) => {
                self.foco = Foco::Buscar;
                Respuesta::Repintar
            }
            Some(Z::Nuevo) => {
                self.foco = Foco::Nuevo;
                self.desplazada_lista = 0.0;
                Respuesta::Repintar
            }
            Some(Z::Proyecto(i)) => {
                let id = self.proyectos[i].id.clone();
                self.abrir(&id);
                Respuesta::Repintar
            }
            Some(Z::Escribir) => {
                self.foco = Foco::Escribir;
                Respuesta::Repintar
            }
            Some(Z::Enviar) => self.enviar(),
            Some(Z::Pegar) => match &self.elegido {
                Some(id) => Respuesta::PegarEnChat(id.clone()),
                None => Respuesta::Nada,
            },
            Some(Z::Foto(i)) => match self.mensajes.get(i).and_then(|m| self.foto_de(m)) {
                Some(f) => Respuesta::Hacer(Orden::Pinear(f)),
                None => Respuesta::Nada,
            },
            Some(Z::Mensaje(_)) | None => Respuesta::Nada,
        }
    }

    fn rueda(&mut self, pasos: f32) -> Respuesta {
        if self.encima.is_some_and(|z| matches!(z, Z::Proyecto(_))) {
            let max =
                (self.visibles().len() as f32 * FILA - (self.alto_vista + CAJA - 64.0)).max(0.0);
            let nuevo = (self.desplazada_lista - pasos * 60.0).clamp(0.0, max);
            if nuevo != self.desplazada_lista {
                self.desplazada_lista = nuevo;
                return Respuesta::Repintar;
            }
            return Respuesta::Nada;
        }
        self.desplazar_chat(pasos * 60.0)
    }

    fn tecla(&mut self, t: Tecla, ctrl: bool) -> Respuesta {
        let pagina = (self.alto_vista - 60.0).max(60.0);
        if ctrl {
            return match t {
                Tecla::Texto(s) if s.eq_ignore_ascii_case("f") => {
                    self.foco = Foco::Buscar;
                    Respuesta::Repintar
                }
                Tecla::Texto(s) if s.eq_ignore_ascii_case("n") => {
                    self.foco = Foco::Nuevo;
                    Respuesta::Repintar
                }
                Tecla::Texto(s) if s.eq_ignore_ascii_case("v") => match &self.elegido {
                    Some(id) => Respuesta::PegarEnChat(id.clone()),
                    None => Respuesta::Nada,
                },
                Tecla::Arriba => self.mover_eleccion(-1),
                Tecla::Abajo => self.mover_eleccion(1),
                _ => Respuesta::Nada,
            };
        }
        let texto = match self.foco {
            Foco::Escribir => &mut self.escrito,
            Foco::Buscar => &mut self.buscado,
            Foco::Nuevo => &mut self.nuevo,
        };
        match t {
            Tecla::Texto(s) => {
                texto.push_str(&s);
                if self.foco == Foco::Buscar {
                    self.desplazada_lista = 0.0;
                }
                Respuesta::Repintar
            }
            Tecla::Borrar => {
                texto.pop();
                Respuesta::Repintar
            }
            Tecla::Intro => match self.foco {
                Foco::Escribir => self.enviar(),
                Foco::Nuevo => self.crear(),
                Foco::Buscar => {
                    if let Some(&i) = self.visibles().first() {
                        let id = self.proyectos[i].id.clone();
                        self.abrir(&id);
                    }
                    Respuesta::Repintar
                }
            },
            Tecla::Esc => {
                match self.foco {
                    Foco::Buscar => self.buscado.clear(),
                    Foco::Nuevo => self.nuevo.clear(),
                    Foco::Escribir => {}
                }
                self.foco = Foco::Escribir;
                Respuesta::Repintar
            }
            Tecla::Arriba if self.escrito.is_empty() || self.foco != Foco::Escribir => {
                self.mover_eleccion(-1)
            }
            Tecla::Abajo if self.escrito.is_empty() || self.foco != Foco::Escribir => {
                self.mover_eleccion(1)
            }
            Tecla::RePag => self.desplazar_chat(pagina),
            Tecla::AvPag => self.desplazar_chat(-pagina),
            _ => Respuesta::Nada,
        }
    }

    fn soltado(&mut self, ruta: PathBuf) -> Respuesta {
        let Some(id) = self.elegido.clone() else {
            return Respuesta::Nada;
        };
        match chat::adjuntar(&self.raiz, &id, &ruta) {
            Ok(_) => {
                self.refrescar();
                Respuesta::Repintar
            }
            Err(e) => Respuesta::Avisar("No se pudo añadir".into(), e.to_string()),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn crear_escribir_y_cambiar_de_proyecto() {
        let raiz = std::env::temp_dir().join(format!("pindesk-principal-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        let mut v = Principal::nueva(raiz.clone());
        // Al abrir, «Mensajes guardados» esta y se abre.
        assert_eq!(v.proyectos.len(), 1);
        assert!(v.elegido.is_some());
        v.tecla(Tecla::Texto("n".into()), true);
        for c in "Obra".chars() {
            v.tecla(Tecla::Texto(c.to_string()), false);
        }
        v.tecla(Tecla::Intro, false);
        assert_eq!(v.ficha().unwrap().nombre, "Obra");
        for c in "hola".chars() {
            v.tecla(Tecla::Texto(c.to_string()), false);
        }
        v.tecla(Tecla::Intro, false);
        assert_eq!(v.mensajes.len(), 1);
        assert_eq!(v.mensajes[0].texto, "hola");
        assert!(v.escrito.is_empty());
        v.tecla(Tecla::Arriba, true);
        assert!(v.ficha().unwrap().es_guardados());
        std::fs::remove_dir_all(&raiz).ok();
    }
}
