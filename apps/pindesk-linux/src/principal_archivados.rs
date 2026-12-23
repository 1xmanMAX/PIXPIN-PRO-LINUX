//! **Chats archivados** en la ventana de PinDesk, como en Windows 0.25.21
//! (`ventana_chat/archivados.rs`, el puerto de Android 0.286).
//!
//! El almacen es el mismo que alli (`pindesk_proyecto::chats_archivados`):
//! archivar mete el chat comprimido en `archivados/chats-archivados.zip` y lo
//! saca de la lista y del disco; desarchivar lo devuelve tal cual. Asi un
//! chat archivado en Windows o en el movil se ve aqui, y al reves.
//!
//! - Clic derecho en un chat › «Archivar» (o por que no se puede).
//! - «Archivados · N» al pie de la lista: la lista cambia a los archivados;
//!   uno elegido se ve a la derecha **en solo lectura** con «Desarchivar».
//!   Esc o la flecha vuelven a los chats.

use pindesk_proyecto::chats_archivados::{self as almacen, Archivado, Motivo};
use pindesk_render::icono::material;
use pindesk_render::{Color, Pintor, RectF};

use super::{
    ARRIBA_LISTA, CABECERA, Foco, Principal, Respuesta, Z, avatar_de_chat, mezclar, sombra_pastilla,
};
use crate::ui::{self, Pantalla, caja, iconos, rgba};

/// Lo que se dice cuando un chat no se puede archivar.
pub(super) fn motivo(m: Motivo) -> &'static str {
    match m {
        Motivo::General => "«Mensajes guardados» no se archiva",
        Motivo::Local => "«Enviados» es solo de este equipo",
        Motivo::Asistente => "El chat del asistente no se archiva",
        Motivo::Compartido => "Está compartido con otras personas",
        Motivo::EnOtraCarpeta => "Está guardado en una carpeta tuya",
        Motivo::YaArchivado => "Ya está archivado",
        Motivo::NoExiste => "Ese chat ya no existe",
        Motivo::Ajeno => "Lo archivó otro equipo",
        Motivo::Cambio => "Se escribió en él mientras se archivaba",
    }
}

/// `1,2 MB`, `340 KB`.
pub(super) fn tamano(bytes: i64) -> String {
    let b = bytes.max(0) as f64;
    if b >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} GB", b / 1024.0 / 1024.0 / 1024.0)
    } else if b >= 1024.0 * 1024.0 {
        format!("{:.1} MB", b / 1024.0 / 1024.0)
    } else {
        format!("{} KB", (b / 1024.0).ceil() as i64)
    }
    .replace('.', ",")
}

/// La segunda linea de un archivado: mensajes, tamano y cuando.
fn detalle(a: &Archivado) -> String {
    let n = a.chat.mensajes;
    let mensajes = if n == 1 {
        "1 mensaje".to_string()
    } else {
        format!("{n} mensajes")
    };
    format!("{mensajes} · {}", tamano(a.chat.bytes()))
}

fn fecha(ms: i64) -> String {
    if ms <= 0 {
        return String::new();
    }
    let hoy = ui::dia_local(pindesk_sistema::entorno::ahora_utc_ms());
    let dia = ui::dia_local(ms);
    if dia == hoy {
        ui::hora(ms)
    } else {
        let (_, m, d) = ui::fecha_de_dia(dia);
        format!("{d:02}/{m:02}")
    }
}

impl Principal {
    /// La lista cambia a los chats archivados.
    pub(super) fn ver_archivados(&mut self) -> Respuesta {
        self.archivo = Some(almacen::lista(&self.raiz));
        self.visto = None;
        self.lineas.clear();
        self.menu = None;
        self.desplazada_lista = 0.0;
        self.foco = Foco::Escribir;
        Respuesta::Repintar
    }

    pub(super) fn salir_de_archivados(&mut self) -> Respuesta {
        self.archivo = None;
        self.visto = None;
        self.lineas.clear();
        self.desplazada_lista = 0.0;
        self.desde_abajo = 0.0;
        Respuesta::Repintar
    }

    pub(super) fn ver_archivado(&mut self, k: usize) -> Respuesta {
        let Some(a) = self.archivo.as_ref().and_then(|v| v.get(k)) else {
            return Respuesta::Nada;
        };
        self.lineas = almacen::mensajes(&self.raiz, &a.chat.id);
        self.visto = Some(k);
        self.desde_abajo = 0.0;
        Respuesta::Repintar
    }

    /// Por que no se puede archivar el chat `i` de la lista, o nada.
    pub(super) fn por_que_no(&self, i: usize) -> Option<&'static str> {
        let f = self.chats.get(i)?;
        almacen::motivo_para_no(&self.raiz, f).map(motivo)
    }

    /// **Archiva** el chat `i` de la lista.
    pub(super) fn archivar(&mut self, i: usize) -> Respuesta {
        self.menu = None;
        let Some(f) = self.chats.get(i).cloned() else {
            return Respuesta::Repintar;
        };
        let ahora = pindesk_sistema::entorno::ahora_utc_ms();
        let hecho =
            almacen::Archivador::nuevo(&self.raiz).archivar(std::slice::from_ref(&f.id), ahora);
        match hecho {
            Ok(r) if !r.hechos.is_empty() => {
                self.aviso = Some(format!("«{}» archivado", f.nombre));
                if self.elegido.as_deref() == Some(f.id.as_str()) {
                    self.elegido = None;
                }
                self.refrescar();
                Respuesta::Repintar
            }
            Ok(r) => {
                let m = r.saltados.first().map_or("No se pudo", |(_, m)| motivo(*m));
                self.aviso = Some(m.to_string());
                Respuesta::Repintar
            }
            Err(e) => Respuesta::Avisar("No se pudo archivar".into(), e.to_string()),
        }
    }

    /// **Desarchiva** el que se esta viendo y lo abre en la lista.
    pub(super) fn desarchivar(&mut self) -> Respuesta {
        let Some(a) = self
            .visto
            .and_then(|k| self.archivo.as_ref().and_then(|v| v.get(k)))
            .cloned()
        else {
            return Respuesta::Nada;
        };
        match almacen::Archivador::nuevo(&self.raiz).desarchivar(&[a.id()]) {
            Ok(r) if !r.hechos.is_empty() => {
                self.aviso = Some(format!("«{}» vuelve a la lista", a.chat.nombre));
                self.salir_de_archivados();
                self.refrescar();
                if let Some(f) = &a.ficha
                    && self.chats.iter().any(|c| c.id == f.id)
                {
                    let id = f.id.clone();
                    self.abrir(&id);
                }
                Respuesta::Repintar
            }
            Ok(r) => {
                let m = r.saltados.first().map_or("No se pudo", |(_, m)| motivo(*m));
                self.aviso = Some(m.to_string());
                Respuesta::Repintar
            }
            Err(e) => Respuesta::Avisar("No se pudo desarchivar".into(), e.to_string()),
        }
    }

    // ---- Pintar ---------------------------------------------------------

    /// La columna de la lista con los archivados.
    pub(super) fn pintar_lista_archivados(&mut self, p: &Pintor, lista: f32, alto: f32) {
        let c = self.c;
        let volver = caja(8.0, 16.0, 36.0, 36.0);
        if self.encima == Some(Z::Volver) {
            p.circulo((volver.x + 18.0, volver.y + 18.0), 18.0, c.fila_sobre);
        }
        ui::icono_en(p, &material::ARROW_BACK, volver, 22.0, c.texto);
        self.zonas.poner(volver, Z::Volver);
        ui::negrita(p, "Chats archivados", 52.0, 24.0, 16.0, c.texto);

        let arriba = ARRIBA_LISTA;
        let mut y = arriba - self.desplazada_lista;
        let archivados = self.archivo.clone().unwrap_or_default();
        self.alto_lista = archivados.len() as f32 * super::FILA + super::PIE_LISTA;
        p.con_recorte(caja(0.0, arriba, lista - 1.0, alto - arriba), |p| {
            if archivados.is_empty() {
                ui::centrado(
                    p,
                    "No hay chats archivados",
                    caja(0.0, y + 20.0, lista, 24.0),
                    13.0,
                    c.apagado,
                );
                return;
            }
            for (k, a) in archivados.iter().enumerate() {
                let r = caja(0.0, y, lista - 1.0, super::FILA);
                y += super::FILA;
                if r.y > alto || r.y + r.alto < arriba {
                    continue;
                }
                let elegido = self.visto == Some(k);
                if elegido {
                    p.rellenar(r, c.fila_elegida);
                } else if self.encima == Some(Z::Archivado(k)) {
                    p.rellenar(r, c.fila_sobre);
                }
                let (tinta, suave) = if elegido {
                    (c.texto_elegido, rgba(0xffffff, 0.85))
                } else {
                    (c.texto, c.apagado)
                };
                let centro = (33.0, r.y + super::FILA / 2.0);
                match &a.ficha {
                    Some(f) => avatar_de_chat(p, f, centro, 23.0),
                    None => {
                        p.circulo(centro, 23.0, mezclar(c.apagado, c.lista, 0.3));
                        ui::centrado(
                            p,
                            &ui::iniciales(&a.chat.nombre),
                            caja(centro.0 - 23.0, centro.1 - 23.0, 46.0, 46.0),
                            15.0,
                            Color::BLANCO,
                        );
                    }
                }
                let x = 68.0;
                let cuando = fecha(a.chat.archivado);
                let (ancho_c, _) = p.medir_texto(&cuando, 12.0);
                p.texto(&cuando, lista - 14.0 - ancho_c, r.y + 12.0, 12.0, suave);
                p.texto_linea(
                    &a.chat.nombre,
                    x,
                    r.y + 10.0,
                    14.0,
                    lista - x - 22.0 - ancho_c,
                    tinta,
                );
                p.texto_linea(&detalle(a), x, r.y + 34.0, 13.0, lista - x - 14.0, suave);
                self.zonas.poner(r, Z::Archivado(k));
            }
        });
    }

    /// A la derecha, el archivado elegido en solo lectura.
    pub(super) fn pintar_archivado(&mut self, p: &Pintor, x0: f32, ancho: f32, alto: f32) {
        let c = self.c;
        let ancho_c = ancho - x0;
        p.rect_degradado(
            caja(x0, 0.0, ancho_c, alto),
            (x0, 0.0),
            (ancho, alto),
            c.papel.0,
            c.papel.1,
        );
        let Some(a) = self
            .visto
            .and_then(|k| self.archivo.as_ref().and_then(|v| v.get(k)))
            .cloned()
        else {
            let t = "Elige un chat archivado para verlo";
            let (w, _) = p.medir_texto(t, 13.0);
            let r = caja(
                x0 + (ancho_c - w - 28.0) / 2.0,
                alto / 2.0 - 14.0,
                w + 28.0,
                28.0,
            );
            p.rellenar_redondeado(r, 14.0, rgba(0x000000, 0.22));
            ui::centrado(p, t, r, 13.0, Color::BLANCO);
            return;
        };

        // Los mensajes, de abajo arriba, en burbujas sin dueno.
        let arriba = CABECERA;
        let abajo = alto - super::ABAJO;
        self.alto_vista = abajo - arriba;
        let maximo = Principal::ancho_max(ancho_c);
        let hoy = ui::dia_local(pindesk_sistema::entorno::ahora_utc_ms());
        let tam = super::TEXTO_TAM;
        let mut altos = Vec::with_capacity(self.lineas.len());
        let mut total = 14.0;
        let mut dia_antes = None;
        for l in &self.lineas {
            let dia = ui::dia_local(l.cuando);
            let sep = if dia_antes != Some(dia) { 40.0 } else { 0.0 };
            dia_antes = Some(dia);
            let texto = if l.texto.trim().is_empty() {
                0.0
            } else {
                p.medir_parrafo(l.texto.trim(), tam, maximo - 24.0, &[]).1 + 4.0
            };
            let adj = if l.adjunto.is_some() { 24.0 } else { 0.0 };
            let h = 12.0 + texto + adj + 18.0;
            altos.push((sep, h));
            total += sep + h + 6.0;
        }
        self.alto_chat = total;
        self.desde_abajo = self.desde_abajo.min((total - self.alto_vista).max(0.0));
        let mut y = abajo - total + self.desde_abajo + 6.0;
        let lineas = std::mem::take(&mut self.lineas);
        p.con_recorte(caja(x0, 0.0, ancho_c, abajo), |p| {
            if lineas.is_empty() {
                let t = "Este chat no tenía mensajes";
                let (w, _) = p.medir_texto(t, 13.0);
                let r = caja(
                    x0 + (ancho_c - w - 28.0) / 2.0,
                    alto / 2.0 - 40.0,
                    w + 28.0,
                    28.0,
                );
                p.rellenar_redondeado(r, 14.0, c.dia);
                ui::centrado(p, t, r, 13.0, c.dia_texto);
            }
            let mut dia_antes = None;
            for (k, l) in lineas.iter().enumerate() {
                let (sep, h) = altos[k];
                let dia = ui::dia_local(l.cuando);
                if dia_antes != Some(dia) {
                    dia_antes = Some(dia);
                    if y + sep > 0.0 && y < abajo {
                        let t = ui::nombre_de_dia(dia, hoy);
                        let (w, _) = p.medir_texto(&t, 12.5);
                        let r = caja(x0 + (ancho_c - w - 24.0) / 2.0, y + 9.0, w + 24.0, 24.0);
                        p.rellenar_redondeado(r, 12.0, c.dia);
                        ui::centrado(p, &t, r, 12.5, c.dia_texto);
                    }
                    y += sep;
                }
                if y + h > 0.0 && y < abajo {
                    let texto = l.texto.trim();
                    let mut w = if texto.is_empty() {
                        0.0
                    } else {
                        p.medir_parrafo(texto, tam, maximo - 24.0, &[]).0
                    };
                    if let Some(n) = &l.adjunto {
                        w = w.max(p.medir_texto(n, 13.0).0 + 26.0);
                    }
                    let hora = ui::hora(l.cuando);
                    w = w.max(p.medir_texto(&hora, 11.5).0).min(maximo - 24.0);
                    let b = caja(x0 + 14.0, y, w + 24.0, h);
                    p.rellenar_redondeado(b, super::RADIO_BURBUJA, c.burbuja_otra);
                    let mut ty = y + 8.0;
                    if !texto.is_empty() {
                        p.parrafo(texto, b.x + 12.0, ty, tam, maximo - 24.0, &[], c.tinta_otra);
                        ty += p.medir_parrafo(texto, tam, maximo - 24.0, &[]).1 + 4.0;
                    }
                    if let Some(n) = &l.adjunto {
                        ui::icono_en(
                            p,
                            &material::ATTACH_FILE,
                            caja(b.x + 8.0, ty, 20.0, 20.0),
                            17.0,
                            c.hora_otra,
                        );
                        p.texto_linea(n, b.x + 30.0, ty + 2.0, 13.0, w - 18.0, c.tinta_otra);
                        ty += 24.0;
                    }
                    p.texto(&hora, b.x + 12.0, ty + 1.0, 11.5, c.hora_otra);
                }
                y += h + 6.0;
            }
        });
        self.lineas = lineas;

        // La cabecera: el nombre y que es de solo lectura.
        let velo = c.papel.0;
        p.rect_degradado(
            caja(x0, 0.0, ancho_c, CABECERA),
            (x0, 0.0),
            (x0, CABECERA),
            Color { a: 0.85, ..velo },
            Color { a: 0.0, ..velo },
        );
        let h = 44.0;
        let nota = "solo lectura";
        let (wn, _) = p.medir_texto(&a.chat.nombre, 15.0);
        let (wl, _) = p.medir_texto(nota, 12.0);
        let ancho_p = (wn + wl + 16.0 + 32.0 + 10.0 + 14.0 + 18.0).min(ancho_c - 40.0);
        let r = caja(x0 + (ancho_c - ancho_p) / 2.0, 8.0, ancho_p, h);
        sombra_pastilla(p, r, h / 2.0);
        p.rellenar_redondeado(r, h / 2.0, c.pildora);
        let centro = (r.x + 8.0 + 16.0, r.y + h / 2.0);
        p.circulo(centro, 16.0, c.circulo);
        ui::icono_en(
            p,
            &iconos::ARCHIVAR,
            caja(centro.0 - 16.0, centro.1 - 16.0, 32.0, 32.0),
            18.0,
            c.circulo_icono,
        );
        let tx = r.x + 8.0 + 32.0 + 10.0;
        ui::texto_en(
            p,
            &a.chat.nombre,
            caja(tx, r.y, wn + 2.0, h),
            15.0,
            c.pildora_texto,
        );
        ui::texto_en(
            p,
            nota,
            caja(tx + wn + 14.0, r.y + 1.0, wl + 2.0, h),
            12.0,
            c.campo_apagado,
        );

        // Abajo, en vez de la caja de escribir: «Desarchivar».
        let isla = caja(
            x0 + 8.0,
            alto - super::ABAJO + 8.0,
            ancho_c - 16.0,
            super::ABAJO - 16.0,
        );
        sombra_pastilla(p, isla, isla.alto / 2.0);
        p.rellenar_redondeado(isla, isla.alto / 2.0, c.isla);
        p.trazar_redondeado(isla, isla.alto / 2.0, 1.0, c.isla_borde);
        let t = "Desarchivar";
        let (w, _) = p.medir_texto(t, 14.0);
        let bw = w + 30.0 + 44.0;
        let boton = caja(
            isla.x + (isla.ancho - bw) / 2.0,
            isla.y + 7.0,
            bw,
            isla.alto - 14.0,
        );
        let fondo = if self.encima == Some(Z::Desarchivar) {
            mezclar(c.enviar, Color::NEGRO, 0.1)
        } else {
            c.enviar
        };
        p.rellenar_redondeado(boton, boton.alto / 2.0, fondo);
        ui::icono_en(
            p,
            &iconos::DESARCHIVAR,
            caja(boton.x + 14.0, boton.y, 24.0, boton.alto),
            20.0,
            Color::BLANCO,
        );
        ui::texto_en(
            p,
            t,
            caja(boton.x + 44.0, boton.y, w + 4.0, boton.alto),
            14.0,
            Color::BLANCO,
        );
        self.zonas.poner(boton, Z::Desarchivar);
    }

    /// El menu del clic derecho en un chat, encima de todo.
    pub(super) fn pintar_menu(&mut self, p: &Pintor, ancho: f32, alto: f32) {
        let Some((i, x, y)) = self.menu else { return };
        let c = self.c;
        let no = self.por_que_no(i);
        let filas: [(Z, &pindesk_render::icono::Icono, &str, Option<&str>); 2] = [
            (Z::MenuArchivar, &iconos::ARCHIVAR, "Archivar", no),
            (
                Z::MenuArchivados,
                &material::INBOX,
                "Chats archivados",
                None,
            ),
        ];
        let w = no.map_or(240.0, |n| (p.medir_texto(n, 11.5).0 + 60.0).max(240.0));
        let alto_fila = |n: &Option<&str>| if n.is_some() { 54.0 } else { 40.0 };
        let h: f32 = filas.iter().map(|f| alto_fila(&f.3)).sum::<f32>() + 12.0;
        let r = caja(x.min(ancho - w - 6.0), y.min(alto - h - 6.0), w, h);
        sombra_pastilla(p, r, 12.0);
        p.rellenar_redondeado(r, 12.0, c.isla);
        p.trazar_redondeado(r, 12.0, 1.0, c.isla_borde);
        let mut fy = r.y + 6.0;
        for (z, icono, rotulo, nota) in filas {
            let fh = alto_fila(&nota);
            let fr: RectF = caja(r.x + 6.0, fy, w - 12.0, fh);
            let apagada = nota.is_some();
            if self.encima == Some(z) && !apagada {
                p.rellenar_redondeado(fr, 8.0, c.fila_sobre);
            }
            let tinta = if apagada { c.apagado } else { c.texto };
            ui::icono_en(p, icono, caja(fr.x + 6.0, fr.y, 28.0, 40.0), 20.0, tinta);
            p.texto(rotulo, fr.x + 42.0, fr.y + 11.0, 14.0, tinta);
            if let Some(n) = nota {
                p.texto_linea(
                    n,
                    fr.x + 42.0,
                    fr.y + 31.0,
                    11.5,
                    fr.ancho - 48.0,
                    c.apagado,
                );
            }
            self.zonas.poner(fr, z);
            fy += fh;
        }
    }
}
