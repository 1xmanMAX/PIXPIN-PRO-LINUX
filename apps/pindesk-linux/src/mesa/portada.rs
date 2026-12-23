//! **La portada de la Mesa** (Mesa v3, decision 2): vacia de entrada. Arriba
//! la tarjeta del Inbox (todo lo de los chats) y debajo «Tus bases de datos»,
//! o la invitacion a crear la primera. Los chats ya no salen aqui y las
//! vistas que PinDesk hace solas (chats, tareas, mensajes…) viven en «Mas
//! vistas de tus datos», que se abre desde «⋮» y desde el arbol.
//!
//! El arbol de la izquierda es lo propio del escritorio: Inicio, Inbox, tus
//! bases y «Mas vistas».

use pindesk_bases::conversion::sin_acentos;
use pindesk_bases::modelo::*;
use pindesk_bases::servicios::ResumenBase;
use pindesk_bases::sistema::{BaseDelSistema, TipoDelInbox};
use pindesk_render::RectF;
use pindesk_render::icono::Icono;

use super::inbox::plural;
use super::textos::{con, n, t};
use super::{Accion, Campo, Estilo, Mesa, OpcionDeMenu, Pantalla, Pz, archivos, con_alfa, mi};
use super::{nombre_de, pagina_de};

/// Las vistas que PinDesk hace solas, en el orden de «Mas vistas»: primero
/// lo que no esta en el Inbox.
pub(super) const MAS_VISTAS: [BaseDelSistema; 3] = [
    BaseDelSistema::Chats,
    BaseDelSistema::Tareas,
    BaseDelSistema::Lienzos,
];
pub(super) const TAMBIEN_EN_EL_INBOX: [BaseDelSistema; 4] = [
    BaseDelSistema::Mensajes,
    BaseDelSistema::Archivos,
    BaseDelSistema::Fotos,
    BaseDelSistema::Grabaciones,
];

fn icono_del_sistema(b: BaseDelSistema) -> &'static Icono {
    match b {
        BaseDelSistema::Chats | BaseDelSistema::Mensajes => &mi::FORUM,
        BaseDelSistema::Tareas => &mi::CHECK_BOX,
        BaseDelSistema::Archivos => &mi::DESCRIPTION,
        BaseDelSistema::Fotos => &mi::IMAGE,
        BaseDelSistema::Lienzos => &mi::EDIT,
        BaseDelSistema::Grabaciones => &mi::MIC,
        BaseDelSistema::Inbox => &mi::INBOX,
    }
}

/// El icono de una base: su emoji sobre su cuadro, o una tabla.
pub(super) fn icono_de_base(pz: &Pz, r: RectF, icono: Option<&str>) {
    pz.p.rellenar_redondeado(r, r.alto * 0.28, pz.t.circulo);
    // Los de las bases del sistema de antes son nombres («folder»), no emojis.
    let emoji = icono.filter(|i| !i.trim().is_empty() && !i.is_ascii());
    match emoji {
        Some(i) => {
            let tam = r.alto * 0.5;
            let (w, h) = pz.p.medir_texto(i, tam);
            pz.p.texto(
                i,
                r.x + (r.ancho - w) / 2.0,
                r.y + (r.alto - h) / 2.0,
                tam,
                pz.t.texto,
            );
        }
        None => {
            let lado = r.alto * 0.55;
            pz.p.icono(
                &mi::TABLE_CHART,
                RectF {
                    x: r.x + (r.ancho - lado) / 2.0,
                    y: r.y + (r.alto - lado) / 2.0,
                    ancho: lado,
                    alto: lado,
                },
                pz.t.circulo_icono,
            );
        }
    }
}

/// Un texto partido en lineas que caben en `ancho`, desde `y`; devuelve
/// donde acaba.
fn parrafo(pz: &Pz, texto: &str, x: f32, y: f32, tam: f32, ancho: f32) -> f32 {
    pz.p.texto_ajustado(texto, x, y, tam, ancho, pz.t.apagado);
    y + pz.p.medir_texto_ajustado(texto, tam, ancho).1
}

impl Mesa {
    /// Las bases de la persona (sin las que PinDesk hace solas).
    pub(super) fn bases_propias(&self) -> Vec<ResumenBase> {
        self.colecciones()
            .into_iter()
            .filter(|b| !b.id.es_del_sistema())
            .collect()
    }

    pub(super) fn bases_filtradas(&self, aguja: &str) -> Vec<ResumenBase> {
        let aguja = sin_acentos(aguja.trim()).to_lowercase();
        self.bases_propias()
            .into_iter()
            .filter(|b| aguja.is_empty() || sin_acentos(&b.nombre).to_lowercase().contains(&aguja))
            .collect()
    }

    // ─────────────────────────────── El arbol ───────────────────────────────

    pub(super) fn pintar_arbol(&self, pz: &Pz, r: RectF) {
        let e = pz.e;
        let x = r.x + 12.0 * e;
        let ancho = r.ancho - 24.0 * e;
        let alto = 36.0 * e;
        let mut y = r.y + 12.0 * e;
        let fila = |y: f32, icono: &Icono, texto: &str, cuenta: usize, a: Accion, elegida: bool| {
            let f = RectF { x, y, ancho, alto };
            if elegida {
                pz.p.rellenar_redondeado(f, 8.0 * e, pz.t.fila_elegida);
            } else if pz.sobre(f) {
                pz.p.rellenar_redondeado(f, 8.0 * e, pz.t.fila_sobre);
            }
            let c = if elegida {
                pz.t.texto_elegido
            } else {
                pz.t.texto
            };
            let lado = 18.0 * e;
            pz.p.icono(
                icono,
                RectF {
                    x: f.x + 8.0 * e,
                    y: f.y + (alto - lado) / 2.0,
                    ancho: lado,
                    alto: lado,
                },
                if elegida { c } else { pz.t.apagado },
            );
            let numero = if cuenta > 0 {
                cuenta.to_string()
            } else {
                String::new()
            };
            let w = pz.p.medir_texto(&numero, 12.0 * e).0;
            pz.texto_centrado(
                &numero,
                f.x + f.ancho - w - 8.0 * e,
                f,
                12.0 * e,
                w + 1.0,
                if elegida { c } else { pz.t.apagado },
            );
            pz.texto_centrado(
                texto,
                f.x + 34.0 * e,
                f,
                13.0 * e,
                f.ancho - w - 50.0 * e,
                c,
            );
            pz.zona(f, a);
        };
        let abierta = if self.en_inbox() {
            None
        } else {
            self.coleccion.as_ref().map(|c| c.estado.id.clone())
        };
        let en = |p: Pantalla| abierta.is_none() && !self.en_inbox() && self.pantalla == p;
        fila(
            y,
            &mi::GRID_VIEW,
            &pz.tx.t("col-mesa-inicio"),
            0,
            Accion::Inicio,
            en(Pantalla::Inicio),
        );
        y += alto;
        fila(
            y,
            &mi::INBOX,
            &pz.tx.t("mesa-inbox"),
            self.inbox.indice.tamano(),
            Accion::IrAlInbox,
            self.en_inbox(),
        );
        y += alto + 10.0 * e;
        pz.seccion(&pz.tx.t("mesa-tus-bases"), x + 4.0 * e, y, ancho);
        y += 24.0 * e;
        // Abajo, siempre a la vista: «Mas vistas».
        let fin = r.y + r.alto - alto - 16.0 * e;
        for b in self.bases_propias() {
            if y + 2.0 * alto > fin {
                break;
            }
            fila(
                y,
                &mi::TABLE_CHART,
                &nombre_de(pz.tx, &b),
                b.filas,
                Accion::AbrirColeccion(b.id.clone()),
                abierta.as_ref() == Some(&b.id),
            );
            y += alto;
        }
        fila(
            y,
            &mi::ADD,
            &pz.tx.t("mesa-nueva-base"),
            0,
            super::base::nueva_base(),
            false,
        );
        fila(
            fin,
            &mi::VISIBILITY,
            &pz.tx.t("mesa-mas-vistas"),
            0,
            Accion::MasVistas,
            en(Pantalla::MasVistas) || abierta.as_ref().is_some_and(IdBase::es_del_sistema),
        );
    }

    // ─────────────────────────────── La portada ───────────────────────────────

    pub(super) fn pintar_portada(
        &self,
        pz: &Pz,
        r: RectF,
        fichas: &[pindesk_proyecto::almacen::Ficha],
    ) {
        let e = pz.e;
        let margen = 24.0 * e;
        let x = r.x + margen;
        let ancho = (r.ancho - 2.0 * margen).max(0.0);
        let mut y = r.y + 16.0 * e - self.scroll;
        // La barra: el titulo, el buscador, «+ Nueva base de datos» y «⋮».
        pz.p.texto_linea(
            &pz.tx.t("col-mesa"),
            x,
            y + 6.0 * e,
            22.0 * e,
            160.0 * e,
            pz.t.texto,
        );
        let alto = 36.0 * e;
        let mas = RectF {
            x: x + ancho - alto,
            y,
            ancho: alto,
            alto,
        };
        pz.boton_icono(
            mas,
            &mi::MORE_VERT,
            Accion::Menu(self.menu_de_la_mesa(pz.tx)),
            true,
        );
        let nueva = pz.tx.t("mesa-nueva-base");
        let w = pz.p.medir_texto(&nueva, 13.0 * e).0 + 48.0 * e;
        let boton = RectF {
            x: mas.x - w - 6.0 * e,
            y,
            ancho: w,
            alto,
        };
        let crear = super::base::nueva_base();
        pz.boton(
            boton,
            Some(&mi::ADD),
            &nueva,
            crear.clone(),
            Estilo::Primario,
        );
        self.campo_buscar(
            pz,
            RectF {
                x: x + 100.0 * e,
                y,
                ancho: (boton.x - x - 112.0 * e).max(0.0),
                alto,
            },
            Campo::BuscarMesa,
            "col-mesa-buscar",
            Accion::CerrarBusquedaMesa,
        );
        y += 52.0 * e;
        // Solo si lo hecho vive en memoria (sin el almacen de verdad).
        if !self.guarda {
            y = parrafo(pz, &pz.tx.t("col-win-aviso-prueba"), x, y, 12.0 * e, ancho) + 14.0 * e;
        }
        let aguja = self.texto_de(&Campo::BuscarMesa);
        let buscando = !aguja.trim().is_empty();
        if buscando {
            pz.fila_grande(
                RectF {
                    x,
                    y,
                    ancho,
                    alto: 52.0 * e,
                },
                &mi::INBOX,
                &con(pz.tx, "mesa-buscar-en-inbox", &[t(aguja.trim())]),
                None,
                Accion::BuscarEnInbox(aguja.trim().to_string()),
            );
            y += 64.0 * e;
        } else {
            y = self.pintar_tarjeta_del_inbox(pz, x, y, ancho) + 24.0 * e;
        }
        pz.seccion(&pz.tx.t("mesa-tus-bases"), x, y, ancho);
        y += 28.0 * e;
        let bases = self.bases_filtradas(&aguja);
        if bases.is_empty() && buscando {
            y = parrafo(pz, &pz.tx.t("mesa-ninguna-base"), x, y, 13.0 * e, ancho) + 12.0 * e;
        } else if bases.is_empty() {
            y = self.pintar_sin_bases(pz, x, y, ancho, crear);
        } else {
            // En tarjetas, tantas por fila como quepan.
            let hueco = 12.0 * e;
            let columnas = super::inbox::columnas_de(ancho, 260.0 * e, hueco);
            let w = (ancho - (columnas as f32 - 1.0) * hueco) / columnas as f32;
            let alto = 72.0 * e;
            for (i, b) in bases.iter().enumerate() {
                let c = RectF {
                    x: x + (i % columnas) as f32 * (w + hueco),
                    y: y + (i / columnas) as f32 * (alto + hueco),
                    ancho: w,
                    alto,
                };
                let chat = pagina_de(b).and_then(|p| fichas.iter().find(|f| f.id == p));
                self.pintar_tarjeta_de_base(pz, c, b, chat.map(|f| f.nombre.as_str()));
            }
            y += bases.len().div_ceil(columnas) as f32 * (alto + hueco);
        }
        y = parrafo(
            pz,
            &pz.tx.t("mesa-nada-sale"),
            x,
            y + 14.0 * e,
            12.0 * e,
            ancho,
        );
        let alto_todo = y + self.scroll - r.y + 24.0 * e;
        self.tope.set((alto_todo - r.alto).max(0.0));
    }

    fn pintar_tarjeta_de_base(&self, pz: &Pz, r: RectF, b: &ResumenBase, chat: Option<&str>) {
        let e = pz.e;
        pz.p.rellenar_redondeado(
            r,
            14.0 * e,
            if pz.sobre(r) {
                pz.t.fila_sobre
            } else {
                pz.t.buscador
            },
        );
        let lado = 44.0 * e;
        let ic = RectF {
            x: r.x + 14.0 * e,
            y: r.y + (r.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        };
        icono_de_base(pz, ic, b.icono.as_deref());
        let x = ic.x + lado + 12.0 * e;
        let w = (r.x + r.ancho - x - 12.0 * e).max(0.0);
        pz.p.texto_linea(
            &nombre_de(pz.tx, b),
            x,
            r.y + 16.0 * e,
            15.0 * e,
            w,
            pz.t.texto,
        );
        let mut detalle = con(pz.tx, "col-n-filas", &[n(b.filas)]);
        if let Some(d) = b.descripcion.as_deref().or(chat) {
            detalle = format!("{detalle} · {d}");
        }
        pz.p.texto_linea(&detalle, x, r.y + 40.0 * e, 12.0 * e, w, pz.t.apagado);
        pz.zona(r, Accion::AbrirColeccion(b.id.clone()));
        pz.zona_derecha(r, || Accion::Menu(self.menu_de_tarjeta(pz.tx, b)));
    }

    /// La tarjeta del Inbox: lo ultimo, y cuanto hay de cada cosa.
    fn pintar_tarjeta_del_inbox(&self, pz: &Pz, x: f32, y: f32, ancho: f32) -> f32 {
        let e = pz.e;
        let tx = pz.tx;
        let ix = &self.inbox.indice;
        let total = ix.tamano();
        let vacia = total == 0;
        let r = RectF {
            x,
            y,
            ancho,
            alto: if vacia { 76.0 * e } else { 184.0 * e },
        };
        pz.p.rellenar_redondeado(r, 18.0 * e, con_alfa(pz.t.enviar, 0.12));
        if pz.sobre(r) {
            pz.p.trazar_redondeado(r, 18.0 * e, 1.5 * e, pz.t.enviar);
        }
        pz.zona(r, Accion::IrAlInbox);
        let ic = RectF {
            x: r.x + 18.0 * e,
            y: r.y + 16.0 * e,
            ancho: 44.0 * e,
            alto: 44.0 * e,
        };
        pz.p.rellenar_redondeado(ic, 12.0 * e, pz.t.enviar);
        pz.p.icono(
            &mi::INBOX,
            RectF {
                x: ic.x + 10.0 * e,
                y: ic.y + 10.0 * e,
                ancho: 24.0 * e,
                alto: 24.0 * e,
            },
            pindesk_render::Color::BLANCO,
        );
        let tx0 = ic.x + ic.ancho + 14.0 * e;
        let w = (r.x + r.ancho - tx0 - 40.0 * e).max(0.0);
        pz.p.texto_linea(
            &tx.t("mesa-inbox"),
            tx0,
            r.y + 16.0 * e,
            17.0 * e,
            w,
            pz.t.texto,
        );
        let detalle = if vacia {
            tx.t("mesa-inbox-tarjeta-vacia")
        } else {
            con(
                tx,
                "mesa-inbox-todo-lo-de",
                &[t(&plural(tx, "mesa-n-elementos", total))],
            )
        };
        pz.p.texto_linea(&detalle, tx0, r.y + 40.0 * e, 12.0 * e, w, pz.t.apagado);
        let flecha = 20.0 * e;
        pz.p.icono(
            &mi::CHEVRON_RIGHT,
            RectF {
                x: r.x + r.ancho - 34.0 * e,
                y: ic.y + 12.0 * e,
                ancho: flecha,
                alto: flecha,
            },
            pz.t.apagado,
        );
        if vacia {
            return r.y + r.alto;
        }
        // Lo mas reciente en miniaturas y «+N».
        let lado = 72.0 * e;
        let paso = lado + 8.0 * e;
        let caben = (((ancho - 36.0 * e) / paso).floor() as usize).max(1);
        let ver = caben.saturating_sub(1).min(total).clamp(1, 12);
        let my = r.y + 72.0 * e;
        for (k, i) in ix.recientes(ver).into_iter().enumerate() {
            archivos::miniatura(
                pz,
                RectF {
                    x: r.x + 18.0 * e + k as f32 * paso,
                    y: my,
                    ancho: lado,
                    alto: lado,
                },
                &self.ver_elemento(&ix.elementos[i]),
            );
        }
        if total > ver && caben > ver {
            let c = RectF {
                x: r.x + 18.0 * e + ver as f32 * paso,
                y: my,
                ancho: lado,
                alto: lado,
            };
            pz.p.rellenar_redondeado(c, 8.0 * e, con_alfa(pz.t.enviar, 0.16));
            let texto = format!("+{}", total - ver);
            let w = pz.p.medir_texto(&texto, 14.0 * e).0;
            pz.texto_centrado(
                &texto,
                c.x + (lado - w) / 2.0,
                c,
                14.0 * e,
                lado,
                pz.t.texto,
            );
        }
        let cuentas: Vec<String> = [
            ("mesa-n-fotos", ix.de_tipo(TipoDelInbox::Foto)),
            ("mesa-n-documentos", ix.de_tipo(TipoDelInbox::Documento)),
            ("mesa-n-audios", ix.de_tipo(TipoDelInbox::Audio)),
            ("mesa-n-enlaces", ix.de_tipo(TipoDelInbox::Enlace)),
        ]
        .into_iter()
        .filter(|(_, k)| *k > 0)
        .map(|(c, k)| plural(tx, c, k))
        .collect();
        pz.p.texto_linea(
            &cuentas.join(" · "),
            r.x + 18.0 * e,
            my + lado + 12.0 * e,
            12.0 * e,
            ancho - 36.0 * e,
            pz.t.apagado,
        );
        r.y + r.alto
    }

    /// «Aun no tienes bases de datos»: la tarjeta discontinua.
    fn pintar_sin_bases(&self, pz: &Pz, x: f32, y: f32, ancho: f32, crear: Accion) -> f32 {
        let e = pz.e;
        let texto = pz.tx.t("mesa-sin-bases-texto");
        let dentro = (ancho - 48.0 * e).max(0.0);
        let h = pz.p.medir_texto_ajustado(&texto, 13.0 * e, dentro).1;
        let r = RectF {
            x,
            y,
            ancho,
            alto: h + 124.0 * e,
        };
        pz.p.trazar_discontinuo(r, 1.5 * e, pz.t.separador);
        pz.p.texto_linea(
            &pz.tx.t("mesa-sin-bases-titulo"),
            x + 24.0 * e,
            y + 22.0 * e,
            16.0 * e,
            dentro,
            pz.t.texto,
        );
        let fin = parrafo(pz, &texto, x + 24.0 * e, y + 50.0 * e, 13.0 * e, dentro);
        let nueva = pz.tx.t("mesa-nueva-base");
        let w = pz.p.medir_texto(&nueva, 13.0 * e).0 + 48.0 * e;
        pz.boton(
            RectF {
                x: x + 24.0 * e,
                y: fin + 16.0 * e,
                ancho: w,
                alto: 36.0 * e,
            },
            Some(&mi::ADD),
            &nueva,
            crear,
            Estilo::Primario,
        );
        r.y + r.alto + 4.0 * e
    }

    // ─────────────────────────────── Mas vistas ───────────────────────────────

    pub(super) fn pintar_mas_vistas(&self, pz: &Pz, r: RectF) {
        let e = pz.e;
        let x = r.x + 24.0 * e;
        let ancho = (r.ancho - 48.0 * e).max(0.0);
        let mut y = r.y + 10.0 * e - self.scroll;
        pz.boton_icono(
            RectF {
                x: r.x + 8.0 * e,
                y,
                ancho: 36.0 * e,
                alto: 36.0 * e,
            },
            &mi::ARROW_BACK,
            Accion::Volver,
            true,
        );
        pz.p.texto_linea(
            &pz.tx.t("mesa-mas-vistas"),
            r.x + 52.0 * e,
            y + 4.0 * e,
            20.0 * e,
            ancho - 30.0 * e,
            pz.t.texto,
        );
        y += 48.0 * e;
        y = parrafo(pz, &pz.tx.t("mesa-mas-vistas-texto"), x, y, 13.0 * e, ancho) + 10.0 * e;
        let todas = self.colecciones();
        let grupos: [(Option<&str>, &[BaseDelSistema]); 2] = [
            (None, &MAS_VISTAS),
            (Some("mesa-mas-vistas-tambien"), &TAMBIEN_EN_EL_INBOX),
        ];
        let mut alguna = false;
        for (titulo, bases) in grupos {
            let hay: Vec<(BaseDelSistema, &ResumenBase)> = bases
                .iter()
                .filter_map(|b| Some((*b, todas.iter().find(|x| x.id == b.id())?)))
                .collect();
            if hay.is_empty() {
                continue;
            }
            alguna = true;
            if let Some(c) = titulo {
                y += 10.0 * e;
                pz.seccion(&pz.tx.t(c), x, y, ancho);
                y += 24.0 * e;
            }
            for (s, b) in hay {
                pz.fila_grande(
                    RectF {
                        x,
                        y,
                        ancho,
                        alto: 56.0 * e,
                    },
                    icono_del_sistema(s),
                    &nombre_de(pz.tx, b),
                    Some(&con(pz.tx, "col-n-filas", &[n(b.filas)])),
                    Accion::AbrirColeccion(b.id.clone()),
                );
                y += 56.0 * e;
            }
        }
        if !alguna {
            y = parrafo(
                pz,
                &pz.tx.t("mesa-mas-vistas-ninguna"),
                x,
                y,
                13.0 * e,
                ancho,
            );
        }
        let alto_todo = y + self.scroll - r.y + 24.0 * e;
        self.tope.set((alto_todo - r.alto).max(0.0));
    }

    /// El boton derecho sobre la tarjeta de una base.
    fn menu_de_la_mesa(&self, tx: &pindesk_store::Catalogo) -> Vec<OpcionDeMenu> {
        let opcion = |texto: String, accion: Accion| OpcionDeMenu {
            texto,
            marcada: false,
            accion,
        };
        let mut l = vec![
            opcion(tx.t("mesa-mas-vistas"), Accion::MasVistas),
            opcion(tx.t("col-mesa-importar"), Accion::Importar(false)),
        ];
        let tiradas = self.tiradas().len();
        if tiradas > 0 {
            l.push(opcion(
                plural(tx, "mesa-b-papelera-n", tiradas),
                super::base::hacer(super::base::AccionDeBase::Abrir(
                    super::base::HojaDeBase::Papelera,
                )),
            ));
        }
        l
    }

    fn menu_de_tarjeta(&self, tx: &pindesk_store::Catalogo, b: &ResumenBase) -> Vec<OpcionDeMenu> {
        let mut l = vec![OpcionDeMenu {
            texto: tx.t("col-accion-abrir"),
            marcada: false,
            accion: Accion::AbrirColeccion(b.id.clone()),
        }];
        l.extend(self.menu_de_base(tx, &b.id));
        l
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn mas_vistas_lleva_las_siete_y_no_el_inbox() {
        let l: Vec<BaseDelSistema> = MAS_VISTAS
            .iter()
            .chain(TAMBIEN_EN_EL_INBOX.iter())
            .copied()
            .collect();
        assert_eq!(l.len(), 7);
        assert!(!l.contains(&BaseDelSistema::Inbox));
        for b in BaseDelSistema::TODAS {
            assert!(b == BaseDelSistema::Inbox || l.contains(&b), "{b:?}");
        }
    }
}
