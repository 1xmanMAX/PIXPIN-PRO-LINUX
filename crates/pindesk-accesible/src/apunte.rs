//! **Apuntar lo que se pinta.** Lo llama el `Pintor` de `pindesk-render`
//! (y quien pinta un control, con `Pintor::accesible`), siempre en el hilo
//! de la ventana y ya en pixeles de la ventana.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};

use crate::claves::{principio_sin_claves, sin_claves, sin_claves_a_la_medida};
use crate::{Caja, Papel, Vivo};

/// Lo escrito en una caja, para leerlo letra a letra: donde esta la rayita
/// y lo elegido, en bytes de `texto`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Escrito {
    pub texto: String,
    pub cursor: usize,
    /// Lo elegido (principio, final); iguales si no hay nada.
    pub elegido: (usize, usize),
}

/// Un control tal como lo dice quien lo pinta.
#[derive(Debug, Clone, PartialEq)]
pub struct Zona {
    pub papel: Papel,
    pub caja: Caja,
    pub clave: Option<u64>,
    /// Sin nombre, el de lo que lleva escrito dentro.
    pub nombre: Option<String>,
    pub valor: Option<String>,
    pub ayuda: Option<String>,
    pub marcado: Option<bool>,
    pub elegido: Option<bool>,
    pub desactivado: bool,
    pub foco: bool,
    pub vivo: Vivo,
    /// Donde pulsar, si no es el centro (una fila con botones encima).
    pub punto: Option<(f32, f32)>,
    /// Si pulsarlo no hace nada (un mensaje que solo se lee).
    pub quieto: bool,
    /// Existe pero esta fuera de la vista (mas arriba en la lista).
    pub fuera: bool,
    /// El que es, contando desde uno, de cuantos.
    pub lugar: Option<(u32, u32)>,
    /// En una tabla: su fila y su columna, desde cero.
    pub celda: Option<(u32, u32)>,
    /// Una tabla: cuantas filas y columnas tiene entera.
    pub medidas: Option<(u32, u32)>,
    pub escrito: Option<Escrito>,
    /// La clave del grupo del que es, si no es el que esta abierto.
    pub padre: Option<u64>,
}

impl Zona {
    pub fn nueva(papel: Papel, caja: impl Into<Caja>) -> Zona {
        Zona {
            papel,
            caja: caja.into(),
            clave: None,
            nombre: None,
            valor: None,
            ayuda: None,
            marcado: None,
            elegido: None,
            desactivado: false,
            foco: false,
            vivo: Vivo::No,
            punto: None,
            quieto: false,
            fuera: false,
            lugar: None,
            celda: None,
            medidas: None,
            escrito: None,
            padre: None,
        }
    }

    pub fn clave(mut self, de: impl std::hash::Hash) -> Zona {
        self.clave = Some(crate::clave(de));
        self
    }

    pub fn nombre(mut self, n: impl Into<String>) -> Zona {
        self.nombre = Some(n.into());
        self
    }

    pub fn valor(mut self, v: impl Into<String>) -> Zona {
        self.valor = Some(v.into());
        self
    }

    /// Lo que se dice detras del nombre (la explicacion de un ajuste).
    pub fn ayuda(mut self, a: impl Into<String>) -> Zona {
        let a = a.into();
        self.ayuda = (!a.trim().is_empty()).then_some(a);
        self
    }

    pub fn marcado(mut self, si: bool) -> Zona {
        self.marcado = Some(si);
        self
    }

    pub fn elegido(mut self, si: bool) -> Zona {
        self.elegido = Some(si);
        self
    }

    pub fn desactivado(mut self, si: bool) -> Zona {
        self.desactivado = si;
        self
    }

    /// Lo que se teclee ahora va aqui.
    pub fn foco(mut self, si: bool) -> Zona {
        self.foco = si;
        self
    }

    pub fn vivo(mut self, v: Vivo) -> Zona {
        self.vivo = v;
        self
    }

    pub fn punto(mut self, x: f32, y: f32) -> Zona {
        self.punto = Some((x, y));
        self
    }

    pub fn quieto(mut self) -> Zona {
        self.quieto = true;
        self
    }

    pub fn fuera(mut self, si: bool) -> Zona {
        self.fuera = si;
        self
    }

    pub fn lugar(mut self, cual: usize, de: usize) -> Zona {
        self.lugar = Some((cual as u32, de as u32));
        self
    }

    pub fn celda(mut self, fila: usize, columna: usize) -> Zona {
        self.celda = Some((fila as u32, columna as u32));
        self
    }

    pub fn medidas(mut self, filas: usize, columnas: usize) -> Zona {
        self.medidas = Some((filas as u32, columnas as u32));
        self
    }

    pub fn escrito(mut self, texto: &str, cursor: usize, elegido: (usize, usize)) -> Zona {
        self.escrito = Some(Escrito {
            texto: texto.to_owned(),
            cursor,
            elegido,
        });
        self
    }

    /// Dentro del grupo de esa clave, aunque no sea el abierto.
    pub fn en(mut self, padre: impl std::hash::Hash) -> Zona {
        self.padre = Some(crate::clave(padre));
        self
    }
}

/// Un apunte, en el orden en que se pinto.
#[derive(Debug, Clone, PartialEq)]
pub enum Apunte {
    Texto(Caja, String),
    Zona(Box<Zona>),
    /// Un grupo: lo de hasta su `Cierra` es suyo.
    Abre(Box<Zona>),
    Cierra,
    /// Un relleno opaco: lo de debajo ya no se ve.
    Tapa(Caja),
    /// Lo de debajo se ve pero no se puede tocar (un cuadro delante).
    Modal,
}

/// Lo mas que se apunta en un fotograma: un lienzo con miles de textos no
/// puede hacer un arbol sin fin.
const TOPE: usize = 6000;
/// Lo mas largo de un texto pintado.
const TOPE_DE_TEXTO: usize = 4000;

#[derive(Default)]
struct Mesa {
    apuntes: Vec<Apunte>,
    recortes: Vec<Option<Caja>>,
}

thread_local! {
    static APUNTANDO: Cell<bool> = const { Cell::new(false) };
    /// Dentro de `secreto` o de algo que se pinta fuera de la ventana.
    static CALLADO: Cell<u32> = const { Cell::new(0) };
    static MESA: RefCell<Mesa> = const { RefCell::new(Mesa { apuntes: Vec::new(), recortes: Vec::new() }) };
}

/// **Si este fotograma se esta apuntando.** Lo unico que se paga cuando no
/// hay lector: leer un `Cell`.
#[inline]
pub fn apuntando() -> bool {
    APUNTANDO.with(Cell::get) && CALLADO.with(Cell::get) == 0
}

/// Empieza a apuntar un fotograma de este hilo.
pub fn empezar() {
    MESA.with(|m| {
        let mut m = m.borrow_mut();
        m.apuntes.clear();
        m.recortes.clear();
    });
    APUNTANDO.with(|a| a.set(true));
}

/// Deja de apuntar y da lo apuntado.
pub fn acabar() -> Vec<Apunte> {
    APUNTANDO.with(|a| a.set(false));
    MESA.with(|m| std::mem::take(&mut m.borrow_mut().apuntes))
}

/// Mira lo apuntado hasta ahora en este fotograma.
pub fn con_lo_apuntado<R>(f: impl FnOnce(&[Apunte]) -> R) -> R {
    MESA.with(|m| f(&m.borrow().apuntes))
}

/// Deja de callar al soltarse, pase lo que pase.
pub struct Silencio(());

impl Drop for Silencio {
    fn drop(&mut self) {
        CALLADO.with(|c| c.set(c.get().saturating_sub(1)));
    }
}

/// No apunta nada hasta que se suelte lo que da: lo que se pinta en un mapa
/// aparte no esta en la ventana.
pub fn callar() -> Silencio {
    CALLADO.with(|c| c.set(c.get() + 1));
    Silencio(())
}

/// **Pinta algo secreto** (un codigo para emparejar, una clave a la vista):
/// nada de lo que se pinte dentro llega al lector de pantalla.
pub fn secreto<R>(pintar: impl FnOnce() -> R) -> R {
    let _callado = callar();
    pintar()
}

fn poner(a: Apunte) {
    MESA.with(|m| {
        // Si alguien ya la tiene cogida (no deberia), se pierde el apunte,
        // nunca el programa.
        if let Ok(mut m) = m.try_borrow_mut()
            && m.apuntes.len() < TOPE
        {
            m.apuntes.push(a);
        }
    });
}

fn recortada(c: Caja) -> Caja {
    MESA.with(|m| {
        m.try_borrow()
            .ok()
            .and_then(|m| m.recortes.iter().rev().flatten().next().copied())
            .map_or(c, |r| c.cruce(&r))
    })
}

/// Un texto pintado en `caja`. Fuera del recorte no se ve y no se apunta.
pub fn texto(caja: Caja, t: &str) {
    if !apuntando() || t.trim().is_empty() {
        return;
    }
    let caja = recortada(caja);
    if caja.vacia() {
        return;
    }
    let corto: String = principio_sin_claves(t, TOPE_DE_TEXTO).into_owned();
    poner(Apunte::Texto(caja, corto));
}

/// Lo que diga una zona, sin lo que parezca una clave. De lo escrito en una
/// caja se tapa solo ese trozo, sin mover la rayita: el resto se sigue
/// leyendo.
fn callada(mut z: Zona) -> Zona {
    if let Some(e) = &mut z.escrito
        && let Cow::Owned(t) = sin_claves_a_la_medida(&e.texto)
    {
        e.texto = t;
    }
    for t in [&mut z.nombre, &mut z.valor, &mut z.ayuda] {
        if let Some(Cow::Owned(n)) = t.as_deref().map(sin_claves) {
            *t = Some(n);
        }
    }
    z
}

fn a_la_vista(mut z: Zona) -> Option<Zona> {
    if !z.fuera {
        z.caja = recortada(z.caja);
        if z.caja.vacia() {
            return None;
        }
    }
    Some(z)
}

/// Si ya hay un control apuntado con esa caja (en pixeles enteros).
pub fn hay_zona(caja: Caja) -> bool {
    let c = recortada(caja);
    let cerca = |a: f32, b: f32| (a - b).abs() < 1.0;
    apuntando()
        && con_lo_apuntado(|v| {
            v.iter().any(|a| {
                matches!(a, Apunte::Zona(z) if cerca(z.caja.x, c.x)
                    && cerca(z.caja.y, c.y)
                    && cerca(z.caja.ancho, c.ancho)
                    && cerca(z.caja.alto, c.alto))
            })
        })
}

/// Un control. Fuera del recorte no se ve y no se apunta, salvo que diga
/// que esta [`Zona::fuera`].
pub fn zona(z: Zona) {
    if apuntando()
        && let Some(z) = a_la_vista(z)
    {
        poner(Apunte::Zona(Box::new(callada(z))));
    }
}

/// Abre un grupo: lo que se apunte hasta [`cerrar`] es suyo. Se abre
/// siempre (tambien fuera de la vista) para que las parejas cuadren.
pub fn abrir(z: Zona) {
    if apuntando() {
        poner(Apunte::Abre(Box::new(callada(Zona {
            caja: recortada(z.caja),
            ..z
        }))));
    }
}

pub fn cerrar() {
    if apuntando() {
        poner(Apunte::Cierra);
    }
}

/// Lo de debajo ya no se puede tocar.
pub fn modal() {
    if apuntando() {
        poner(Apunte::Modal);
    }
}

/// Un relleno opaco. Los pequenos no tapan nada que se lea.
pub fn tapar(caja: Caja) {
    if !apuntando() || caja.ancho < 24.0 || caja.alto < 12.0 {
        return;
    }
    let caja = recortada(caja);
    if caja.vacia() {
        return;
    }
    poner(Apunte::Tapa(caja));
}

pub fn empujar_recorte(caja: Caja) {
    if APUNTANDO.with(Cell::get) {
        let c = recortada(caja);
        MESA.with(|m| {
            if let Ok(mut m) = m.try_borrow_mut() {
                m.recortes.push(Some(c));
            }
        });
    }
}

/// Un recorte que no esconde nada: el del trozo que se repinta de un
/// fotograma que se pinta entero.
pub fn empujar_recorte_de_repintado() {
    if APUNTANDO.with(Cell::get) {
        MESA.with(|m| {
            if let Ok(mut m) = m.try_borrow_mut() {
                m.recortes.push(None);
            }
        });
    }
}

pub fn soltar_recorte() {
    if APUNTANDO.with(Cell::get) {
        MESA.with(|m| {
            if let Ok(mut m) = m.try_borrow_mut() {
                m.recortes.pop();
            }
        });
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn c(x: f32, y: f32, w: f32, h: f32) -> Caja {
        Caja::nueva(x, y, w, h)
    }

    #[test]
    fn sin_empezar_no_se_apunta_nada() {
        texto(c(0.0, 0.0, 10.0, 10.0), "hola");
        zona(Zona::nueva(Papel::Boton, c(0.0, 0.0, 10.0, 10.0)));
        assert!(!apuntando());
        assert!(acabar().is_empty());
    }

    #[test]
    fn lo_que_parece_una_clave_no_se_apunta() {
        empezar();
        let caja = c(0.0, 0.0, 90.0, 20.0);
        let enlace = "https://a.es/?token=abc";
        texto(caja, enlace);
        zona(Zona::nueva(Papel::Boton, caja).nombre(enlace).ayuda(enlace));
        zona(Zona::nueva(Papel::Cuadro, caja).escrito(enlace, 3, (0, 0)));
        let v = acabar();
        assert!(!format!("{v:?}").contains("abc"), "{v:?}");
        // La caja sigue siendolo, con su rayita y lo demas de lo escrito.
        let Apunte::Zona(z) = &v[2] else { panic!() };
        assert_eq!(z.papel, Papel::Cuadro);
        let e = z.escrito.as_ref().unwrap();
        assert_eq!((e.texto.as_str(), e.cursor), ("https://a.es/?token=***", 3));
    }

    #[test]
    fn lo_de_fuera_del_recorte_no_se_apunta_y_lo_cortado_se_recorta() {
        empezar();
        empujar_recorte(c(0.0, 0.0, 100.0, 50.0));
        texto(c(0.0, 60.0, 40.0, 10.0), "debajo");
        texto(c(0.0, 45.0, 40.0, 10.0), "a medias");
        zona(Zona::nueva(Papel::Boton, c(0.0, 200.0, 10.0, 10.0)).nombre("no"));
        zona(
            Zona::nueva(Papel::Fila, c(0.0, 200.0, 10.0, 10.0))
                .nombre("de la lista")
                .fuera(true),
        );
        soltar_recorte();
        texto(c(0.0, 60.0, 40.0, 10.0), "ya si");
        let v = acabar();
        assert_eq!(v.len(), 3, "{v:?}");
        assert_eq!(
            v[0],
            Apunte::Texto(c(0.0, 45.0, 40.0, 5.0), "a medias".into())
        );
        assert!(matches!(&v[1], Apunte::Zona(z) if z.fuera));
    }

    #[test]
    fn el_recorte_del_repintado_no_esconde_y_las_parejas_cuadran() {
        empezar();
        empujar_recorte_de_repintado();
        texto(c(300.0, 300.0, 40.0, 10.0), "lejos");
        soltar_recorte();
        soltar_recorte();
        assert_eq!(acabar().len(), 1);
    }

    #[test]
    fn lo_secreto_no_se_apunta() {
        empezar();
        secreto(|| {
            texto(c(0.0, 0.0, 40.0, 10.0), "123 456");
            secreto(|| ());
            texto(c(0.0, 0.0, 40.0, 10.0), "789");
        });
        texto(c(0.0, 0.0, 40.0, 10.0), "hola");
        assert_eq!(acabar().len(), 1);
    }

    #[test]
    fn hay_un_tope_por_fotograma() {
        empezar();
        for i in 0..TOPE + 10 {
            texto(c(0.0, 0.0, 40.0, 10.0), &i.to_string());
        }
        assert_eq!(acabar().len(), TOPE);
    }
}
