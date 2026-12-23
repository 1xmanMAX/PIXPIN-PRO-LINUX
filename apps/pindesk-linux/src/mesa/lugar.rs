//! **Los lugares de una base** (propiedad LUGAR, Android 0.288.1): abrirlos
//! en el mapa y poner la ubicacion de este equipo. Lo que se escribe o se
//! pega en la celda lo entiende `pindesk_bases::lugar`, sin preguntar a nadie:
//! nada sale del equipo hasta que se pide abrir el mapa, y la ubicacion solo
//! se le pide a Windows, tras confirmarlo.

use std::time::Duration;

use pindesk_bases::lugar::{LugarDeMapa, QueAbrir, codificado};
use pindesk_bases::modelo::*;
use pindesk_bases::validacion;
use pindesk_store::Catalogo;

use super::conectores::{Confirmacion, Encima};
use super::pintores::PedidoDeVista;
use super::{Accion, Mesa, OpcionDeMenu};

/// Lo que se espera a que Windows diga donde esta el equipo.
const ESPERA: Duration = Duration::from_secs(20);

/// La direccion del mapa de un lugar: el punto con su marca, el enlace que
/// lleve el texto o la busqueda de su nombre. Nada si esta vacio.
fn direccion(guardado: &str) -> Option<String> {
    let l = LugarDeMapa::de(guardado);
    let buscar = |t: &str| {
        format!(
            "https://www.openstreetmap.org/search?query={}",
            codificado(t)
        )
    };
    Some(match l.que_abrir()? {
        QueAbrir::Punto(la, lo) => pindesk_geom::civil::url_del_mapa(la, lo),
        QueAbrir::Enlace(u) => validacion::url(&u).unwrap_or_else(|| buscar(&u)),
        QueAbrir::Buscar(t) => buscar(&t),
    })
}

/// Abre una direccion `http(s)`; `false` si no es una o no se pudo.
pub(super) fn abrir_en_el_navegador(url: &str) -> bool {
    let Some(u) = validacion::url(url) else {
        return false;
    };
    match super::abrir_fuera(std::path::Path::new(&u)) {
        Ok(()) => true,
        Err(e) => {
            tracing::warn!(?e, "no se pudo abrir un enlace de una base");
            false
        }
    }
}

/// Lo que se ofrece con el boton derecho sobre un lugar.
pub(super) fn menu(
    tx: &Catalogo,
    f: &Fila,
    p: &Propiedad,
    solo_lectura: bool,
) -> Vec<OpcionDeMenu> {
    let guardado = match f.valores.get(&p.id) {
        Some(Valor::Texto(t)) => LugarDeMapa::de(t),
        _ => LugarDeMapa::default(),
    };
    let op = |clave: &str, pedido: PedidoDeVista| OpcionDeMenu {
        texto: tx.t(clave),
        marcada: false,
        accion: Accion::Vista(pedido),
    };
    let ids = || (f.id.clone(), p.id.clone());
    let mut l = Vec::new();
    if guardado.que_abrir().is_some() {
        let (f, p) = ids();
        l.push(op("col-lugar-abrir", PedidoDeVista::AbrirLugar(f, p)));
    }
    if !solo_lectura {
        let (f, p) = ids();
        l.push(op(
            "col-lugar-usar",
            PedidoDeVista::UsarMiUbicacion(f, p, false),
        ));
        if guardado.punto.is_some() && !guardado.nombre.trim().is_empty() {
            let (f, p) = ids();
            let solo_nombre = Some(Valor::Texto(guardado.nombre.clone()));
            l.push(op(
                "col-lugar-quitar",
                PedidoDeVista::PonerValor(f, p, solo_nombre),
            ));
        }
    }
    l
}

impl Mesa {
    fn guardado_en(&self, f: &IdFila, p: &IdProp) -> Option<String> {
        let c = self.coleccion.as_ref()?;
        match c.estado.filas().fila(f)?.valores.get(p)? {
            Valor::Texto(t) => Some(t.clone()),
            _ => None,
        }
    }

    pub(super) fn abrir_lugar(&mut self, f: &IdFila, p: &IdProp, textos: &Catalogo) {
        let Some(u) = self.guardado_en(f, p).and_then(|t| direccion(&t)) else {
            return;
        };
        if !abrir_en_el_navegador(&u) {
            self.avisar(textos.t("col-boton-no-abre"));
        }
    }

    /// **«Usar mi ubicacion»**: primero se pregunta; despues la busca otro
    /// hilo y, si llega, se guarda con el nombre que hubiera.
    pub(super) fn usar_mi_ubicacion(
        &mut self,
        f: IdFila,
        p: IdProp,
        confirmado: bool,
        textos: &Catalogo,
    ) {
        let Some(c) = self.coleccion.as_ref() else {
            return;
        };
        if c.estado.solo_lectura() {
            return;
        }
        if !confirmado {
            self.encima = Some(Encima::Confirmar(Box::new(Confirmacion {
                titulo: textos.t("col-lugar-usar"),
                texto: textos.t("col-lugar-pregunta"),
                boton: textos.t("col-lugar-usar"),
                accion: Accion::Vista(PedidoDeVista::UsarMiUbicacion(f, p, true)),
            })));
            self.encima_scroll = 0.0;
            return;
        }
        let base = c.estado.id.clone();
        self.avisar(textos.t("col-lugar-buscando"));
        self.en_fondo(
            move || {
                let donde = pindesk_sistema::lugar::ubicacion(ESPERA);
                Box::new(move |m: &mut Mesa, textos: &Catalogo| {
                    m.ubicacion_hallada(&base, &f, &p, donde, textos)
                })
            },
            |m, textos| m.avisar(textos.t("col-lugar-no")),
        );
    }

    fn ubicacion_hallada(
        &mut self,
        base: &IdBase,
        f: &IdFila,
        p: &IdProp,
        donde: Option<[f64; 2]>,
        textos: &Catalogo,
    ) {
        let Some([la, lo]) = donde else {
            self.avisar(textos.t("col-lugar-no"));
            return;
        };
        let nombre = self
            .guardado_en(f, p)
            .map(|t| LugarDeMapa::de(&t).nombre)
            .unwrap_or_default();
        self.aviso = None;
        // Si mientras tanto se paso a otra base, no se escribe en ella.
        if let Some(c) = self.coleccion.as_mut()
            && c.estado.id == *base
            && c.estado.filas().fila(f).is_some()
        {
            let l = LugarDeMapa::nuevo(&nombre, Some((la, lo)));
            c.estado.poner_valor(f, p, Some(Valor::Texto(l.texto())));
            self.despues(textos);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn que_se_abre_de_cada_lugar() {
        assert_eq!(direccion(""), None);
        let u = direccion("Nave 3 (40.416800, -3.703800)").unwrap();
        assert!(
            u.contains("mlat=40.4168") && u.contains("mlon=-3.7038"),
            "{u}"
        );
        assert!(!u.contains("Nave"), "el nombre no hace falta y no se manda");
        assert_eq!(
            direccion("Calle Olmo 3&x").as_deref(),
            Some("https://www.openstreetmap.org/search?query=Calle%20Olmo%203%26x")
        );
        assert_eq!(
            direccion("https://ejemplo.org/abc").as_deref(),
            Some("https://ejemplo.org/abc")
        );
        // Solo se abren direcciones web: lo demas se busca como un nombre.
        for otro in ["file:///c:/windows", "javascript:alert(1)", "calc.exe"] {
            let u = direccion(otro).unwrap();
            assert!(
                u.starts_with("https://www.openstreetmap.org/search?"),
                "{u}"
            );
        }
        assert!(!abrir_en_el_navegador("file:///c:/windows"));
    }
}
