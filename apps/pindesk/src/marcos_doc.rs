//! **Los marcos numerados de los documentos** (19-oct-2026), con la misma
//! logica que los «Marcos para imprimir» del plano (`pindesk-cad`,
//! `ventana.rs`), para que en todos los visores se usen igual:
//!
//! - El boton del marco del riel (o la **I**) entra y sale del modo; pulsado,
//!   azul.
//! - En el modo, **arrastrar** crea un marco (mas de 8 px de ancho y de alto;
//!   menos es un clic y no cuenta). Va al final: su numero es su sitio (1, 2,
//!   3…), y al quitar uno los demas se renumeran solos.
//! - **Supr** quita el ultimo; «Borrar los marcos» todos.
//! - **Ctrl+P** imprime todos en grupo: una hoja por marco, en su orden.
//! - Cada marco se pinta con su raya azul y su numero blanco en un cuadrito
//!   azul en la esquina de arriba a la izquierda. Lo impreso va sin la raya
//!   ni el numero.
//! - **Abajo a la izquierda, la barra de los marcos** ([`Marcos::pintar_barra`]):
//!   las fichas 1, 2, 3…, la ventanita de la lista y el ojito que la ensena y
//!   la esconde; sin marcos aun, solo la pista del primero (Android e91d9387).
//!   **Va encima de todo** lo del visor: se pinta la ultima y se mira la
//!   primera al pulsar ([`Marcos::en_la_barra`]).
//! - **La rueda y los dos dedos del panel tactil** siguen moviendo y
//!   ampliando el documento con el modo puesto: nunca hacen un marco
//!   (`pindesk_ui::interfaz_de_los_visores`).
//!
//! Los marcos van **en las coordenadas del documento** (las de cada visor:
//! la hoja de un PDF, el pixel de una hoja de calculo al 100 %, el pixel CSS
//! de una pagina…): se mueven con el, no con la pantalla. Se guardan al lado
//! del fichero, en `<fichero>.pixpin-marcos` (JSON).
//!
//! **Los de un adjunto del chat viajan** (20-oct-2026, el usuario: «todo lo
//! nuevo se tiene que sincronizar»): van en `anot-<uid>.marcos.json` de su
//! mensaje (`pins/draw/`, ver `anotado_del_adjunto::del_mensaje_o_junto`,
//! con sus mismas bases: el PDF de un proyecto con el codigo del proyecto,
//! un PDF leido como texto con `-texto`...), y las vistas en
//! `anot-<uid>.vistas.json`. Lo de junto al fichero se copia alli la primera
//! vez. Se escriben por un temporal y solo si cambian; vacios quedan `[]` y
//! `{}`, nunca borrados: un fichero borrado volveria del otro aparato.
//!
//! Imprimir: cada visor se acerca a cada marco hasta que llena la ventana, se
//! pinta sin su interfaz y se fotografia (`marco_imprimir::foto_de_pantalla`);
//! las fotos van juntas al dialogo (`marco_imprimir::imprimir_fotos`).
//!
//! Aqui tambien las **vistas de los marcadores** (`vistas`): lo que guarda un
//! marcador ademas de su sitio (el zoom; en un modelo 3D, la camara y el
//! corte), para volver justo a esa parte.

use std::path::{Path, PathBuf};

use pindesk_render::{Color, Pintor, RectF};
use pindesk_ui::lista_de_marcos as lm;
use pindesk_ui::listas_del_visor::{self, Lista};
use serde::{Deserialize, Serialize};

/// El azul de los marcos del plano (`0x0078D4`).
pub const AZUL: Color = Color {
    r: 0.0,
    g: 0x78 as f32 / 255.0,
    b: 0xD4 as f32 / 255.0,
    a: 1.0,
};
const BLANCO: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};
const CRISTAL: Color = Color {
    r: 0.08,
    g: 0.08,
    b: 0.09,
    a: 0.90,
};
/// Lo minimo que tiene que medir un marco en la pantalla, de ancho y de alto.
const MINIMO_PX: f64 = 8.0;

pub const VK_I: u32 = 0x49;
pub const VK_P: u32 = 0x50;
pub const VK_SUPR: u32 = 0x2E;

/// Un marco: su caja en el documento `[x0, y0, x1, y1]` (ordenada), la parte
/// del documento donde va (la hoja de un libro de calculo; 0 si no hay) y,
/// si el visor lo necesita, su vista (la camara de un modelo 3D).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Marco {
    pub caja: [f64; 4],
    #[serde(default)]
    pub parte: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub vista: String,
}

impl Marco {
    pub fn ancho(&self) -> f64 {
        self.caja[2] - self.caja[0]
    }
    pub fn alto(&self) -> f64 {
        self.caja[3] - self.caja[1]
    }
    pub fn centro(&self) -> [f64; 2] {
        [
            (self.caja[0] + self.caja[2]) / 2.0,
            (self.caja[1] + self.caja[3]) / 2.0,
        ]
    }
}

/// Lo que pide una tecla o un boton del modo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pedido {
    /// Entro o salio del modo (repintar).
    Alternado,
    /// Se quito un marco (repintar y guardar).
    Cambiado,
    /// Imprimir todos (Ctrl+P).
    Imprimir,
}

/// Los marcos de un documento y el modo de ponerlos.
#[derive(Debug, Clone, Default)]
pub struct Marcos {
    pub lista: Vec<Marco>,
    /// Si se estan poniendo (el boton del riel pulsado).
    pub activo: bool,
    /// El que se esta arrastrando: sus dos esquinas en el documento.
    nuevo: Option<([f64; 2], [f64; 2], u32)>,
    /// Donde se guardan (`None`: solo esta sesion).
    fichero: Option<Guardado>,
    /// El documento de estos marcos (para la seccion «Marcos» de la bandeja).
    doc: Option<PathBuf>,
    /// La ventanita de los marcos, encima de las fichas: ir, quitar y
    /// ordenar arrastrando.
    pub ventanita: ListaDeMarcos<Marco>,
}

/// **Donde se guarda algo de un documento** y si viaja: el de un adjunto del
/// chat (`anot-<uid>…`) no se borra nunca, vacio se escribe vacio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Guardado {
    pub ruta: PathBuf,
    pub viaja: bool,
}

impl Guardado {
    /// El de `doc` con esa `terminacion` del mensaje (`.marcos.json`) o, si
    /// no es un adjunto, `de_siempre` (junto al fichero). Con lo de antes
    /// copiado al mensaje la primera vez.
    fn de(doc: &Path, terminacion: &str, de_siempre: PathBuf) -> Guardado {
        let (ruta, viaja) =
            crate::anotado_del_adjunto::del_mensaje_o_junto(doc, terminacion, de_siempre);
        Guardado { ruta, viaja }
    }

    fn leer<T: serde::de::DeserializeOwned + Default>(&self) -> T {
        std::fs::read_to_string(&self.ruta)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    /// Escribe `texto` (por un temporal, y solo si cambia). `vacio`: no dice
    /// nada; junto al fichero entonces se quita (no viaja), y del mensaje se
    /// escribe tal cual si ya estaba (o no se crea).
    fn escribir(&self, texto: &str, vacio: bool) {
        let f = &self.ruta;
        if vacio && (!self.viaja || !f.exists()) {
            if !self.viaja {
                let _ = std::fs::remove_file(f);
            }
            return;
        }
        if let Err(e) = pindesk_proyecto::anotado::escribir(f, texto) {
            tracing::warn!(?e, fichero = %f.display(), "marcos: no se pudieron guardar");
        }
    }
}

impl Marcos {
    /// Los de `doc` (los de su mensaje si es un adjunto del chat; si no, los
    /// que tenga a su lado), o ninguno.
    ///
    /// La bandeja se entera (`bandeja_temporal::marcos`) si tiene alguno.
    pub fn de(doc: Option<&Path>) -> Marcos {
        let (lista, fichero) = doc.map(leer).unwrap_or_default();
        let m = Marcos {
            lista,
            fichero: fichero.clone(),
            doc: doc.map(Path::to_path_buf),
            ..Marcos::default()
        };
        if !m.lista.is_empty() {
            m.contar_a_la_bandeja();
        }
        m
    }

    /// La seccion «Marcos» de la bandeja recoge los de este documento (o
    /// los olvida si ya no tiene ninguno).
    fn contar_a_la_bandeja(&self) {
        if let Some(d) = &self.doc {
            crate::bandeja_temporal::marcos::conocer(
                d,
                &self.lista,
                self.fichero.as_ref().map(|f| f.ruta.as_path()),
            );
        }
    }

    /// Donde se guardan (`None`: solo esta sesion).
    #[cfg(test)]
    pub fn guardado(&self) -> Option<&Guardado> {
        self.fichero.as_ref()
    }

    /// Guarda la lista: en su mensaje (sin marcos, `[]`) o al lado del
    /// documento (sin marcos, se quita el fichero).
    pub fn guardar(&self) {
        let Some(f) = &self.fichero else { return };
        match serde_json::to_string_pretty(&self.lista) {
            Ok(t) => f.escribir(&t, self.lista.is_empty()),
            Err(e) => tracing::warn!(?e, "marcos: no se pudieron escribir"),
        }
        self.contar_a_la_bandeja();
    }

    /// El boton del marco o la I: entrar o salir del modo.
    pub fn alternar(&mut self) {
        self.activo = !self.activo;
        self.nuevo = None;
        self.ventanita.olvidar();
    }

    /// **Pulsar abajo a la izquierda** con el modo puesto (`q`, pixeles de
    /// la ventana de `alto`): una ficha (ir a ese marco) o la ventanita de
    /// los marcos, que se queda con el gesto hasta soltar. `None`: el clic
    /// es del documento (un marco nuevo).
    pub fn pulsar_abajo(&mut self, q: (f32, f32), alto: f32, e: f32) -> Option<Abajo> {
        if !self.activo {
            return None;
        }
        self.ventanita.pulsar(self.lista.len(), q, alto, e)
    }

    /// Si el gesto en marcha es de la ventanita (mover y soltar son suyos).
    pub fn en_la_lista(&self) -> bool {
        self.ventanita.pulsada()
    }

    /// Mover con el boton pulsado en la ventanita: `true` si hay que
    /// repintar.
    pub fn mover_en_la_lista(&mut self, q: (f32, f32), alto: f32, e: f32) -> bool {
        self.ventanita.mover(self.lista.len(), q, alto, e)
    }

    /// Soltar en la ventanita: lo quitado, devuelto u ordenado se guarda
    /// (es el orden de imprimir). Devuelve el marco al que ir, si fue un
    /// clic en su fila.
    pub fn soltar_en_la_lista(&mut self, q: (f32, f32), alto: f32, e: f32) -> Option<usize> {
        match self.ventanita.soltar(&mut self.lista, q, alto, e) {
            Hecho::Ir(i) => Some(i),
            Hecho::Cambiado => {
                self.guardar();
                None
            }
            Hecho::Nada => None,
        }
    }

    /// La rueda sobre la ventanita: `true` si se desplazo (y es suya).
    pub fn rueda_en_la_lista(&mut self, q: (f32, f32), muescas: f32, alto: f32, e: f32) -> bool {
        self.activo && self.ventanita.rueda(self.lista.len(), q, muescas, alto, e)
    }

    /// Pasado el rato del «Deshacer»: `true` si hay que repintar.
    pub fn caducar(&mut self) -> bool {
        self.ventanita.caducar()
    }

    pub fn arrastrando(&self) -> bool {
        self.nuevo.is_some()
    }

    /// Pulsar en el documento (`p`, sus coordenadas; `parte`, su hoja). Si
    /// el modo esta puesto se queda con el clic: empieza un marco.
    pub fn pulsar(&mut self, p: [f64; 2], parte: u32) -> bool {
        if !self.activo {
            return false;
        }
        self.nuevo = Some((p, p, parte));
        true
    }

    /// Mover con el boton pulsado: la segunda esquina. `true` si hay que
    /// repintar.
    pub fn mover(&mut self, p: [f64; 2]) -> bool {
        match &mut self.nuevo {
            Some((_, b, _)) => {
                *b = p;
                true
            }
            None => false,
        }
    }

    /// Soltar: el marco queda si mide mas de 8 px de ancho y de alto en la
    /// pantalla (`px` = pixeles de pantalla por unidad del documento).
    /// Devuelve si se anadio uno (entonces se guarda).
    pub fn soltar(&mut self, p: [f64; 2], px: f64) -> bool {
        let Some((a, _, parte)) = self.nuevo.take() else {
            return false;
        };
        let caja = [
            a[0].min(p[0]),
            a[1].min(p[1]),
            a[0].max(p[0]),
            a[1].max(p[1]),
        ];
        let px = px.max(1e-9);
        if (caja[2] - caja[0]) * px <= MINIMO_PX || (caja[3] - caja[1]) * px <= MINIMO_PX {
            return false;
        }
        self.lista.push(Marco {
            caja,
            parte,
            vista: String::new(),
        });
        self.guardar();
        true
    }

    /// Supr: quita el ultimo.
    pub fn quitar_ultimo(&mut self) -> bool {
        let quitado = self.lista.pop().is_some();
        if quitado {
            self.guardar();
        }
        quitado
    }

    /// «Borrar los marcos».
    pub fn borrar(&mut self) {
        self.lista.clear();
        self.guardar();
    }

    /// Las teclas del modo, como en el plano: I lo alterna, Supr (en el modo)
    /// quita el ultimo y Ctrl+P imprime. `None`: la tecla no es suya.
    pub fn tecla(&mut self, vk: u32, ctrl: bool) -> Option<Pedido> {
        match (vk, ctrl) {
            (VK_P, true) => Some(Pedido::Imprimir),
            (VK_I, false) => {
                self.alternar();
                Some(Pedido::Alternado)
            }
            (VK_SUPR, false) if self.activo => {
                self.quitar_ultimo();
                Some(Pedido::Cambiado)
            }
            _ => None,
        }
    }

    /// **Pinta los marcos** de la parte `parte` con `a_pantalla` (documento →
    /// pixeles de la ventana): la raya azul, el numero en su cuadrito y el
    /// que se esta arrastrando. La barra de abajo va aparte, encima de todo
    /// ([`Marcos::pintar_barra`]).
    pub fn pintar(
        &self,
        p: &Pintor,
        parte: u32,
        a_pantalla: &dyn Fn([f64; 2]) -> (f32, f32),
        e: f32,
    ) {
        for (i, m) in self.lista.iter().enumerate() {
            if m.parte != parte {
                continue;
            }
            let r = caja_en_pantalla(m.caja, a_pantalla);
            p.trazar(r, 2.0 * e, AZUL);
            insignia(p, r.x, r.y, i + 1, e);
        }
        if let Some((a, b, pa)) = self.nuevo
            && pa == parte
        {
            let caja = [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[0].max(b[0]),
                a[1].max(b[1]),
            ];
            p.trazar(caja_en_pantalla(caja, a_pantalla), 1.5 * e, AZUL);
        }
    }

    /// **La barra de los marcos**, con el modo puesto, abajo a la izquierda
    /// de una ventana de `alto`: las fichas 1, 2, 3… (pulsar una va a ese
    /// marco), encima la ventanita de la lista y, al final, su ojito; sin
    /// marcos, la pista del primero. Cada visor la pinta **la ultima**, para
    /// que nada se le ponga encima. `raton`, para el rotulo del ojito.
    pub fn pintar_barra(&self, p: &Pintor, alto: f32, e: f32, raton: (f32, f32)) {
        if self.activo {
            self.ventanita.pintar(p, self.lista.len(), alto, e, raton);
        }
    }

    /// Si `q` cae en la barra de los marcos (una ficha, la ventanita, su
    /// aviso o el ojito): el clic es suyo antes que de cualquier otra cosa
    /// del visor.
    pub fn en_la_barra(&self, q: (f32, f32), alto: f32, e: f32) -> bool {
        if !self.activo {
            return false;
        }
        let g = self.ventanita.geometria(self.lista.len(), alto, e);
        g.ficha_en(q).is_some() || g.zona(q).is_some()
    }

    /// **Las fichas de los marcos** abajo a la izquierda (como en el modelo
    /// 3D), con el modo puesto: una por marco, en su orden. Pixeles de la
    /// ventana de `alto`.
    pub fn fichas(&self, alto: f32, e: f32) -> Vec<RectF> {
        if !self.activo {
            return Vec::new();
        }
        fichas_de(self.lista.len(), alto, e)
    }

    /// La ficha bajo `q` (pixeles de la ventana): el numero de marco (desde
    /// cero) al que ir.
    pub fn ficha_en(&self, q: (f32, f32), alto: f32, e: f32) -> Option<usize> {
        if !self.activo {
            return None;
        }
        self.ventanita
            .geometria(self.lista.len(), alto, e)
            .ficha_en(q)
    }
}

/// **El numero de un marco**: blanco en su cuadrito azul, con la esquina en
/// `(x, y)` (la de arriba a la izquierda del marco), como en el plano.
pub fn insignia(p: &Pintor, x: f32, y: f32, n: usize, e: f32) {
    let n = n.to_string();
    let tam = 12.0 * e;
    let (w, _) = p.medir_texto(&n, tam);
    p.rellenar(
        RectF {
            x,
            y,
            ancho: w + 12.0 * e,
            alto: 20.0 * e,
        },
        AZUL,
    );
    p.texto(&n, x + 6.0 * e, y + 3.0 * e, tam, BLANCO);
}

/// **Las fichas de `n` marcos** abajo a la izquierda de una ventana de
/// `alto` (las de todos los visores, tambien el lienzo).
pub fn fichas_de(n: usize, alto: f32, e: f32) -> Vec<RectF> {
    lm::fichas(n, alto, e).into_iter().map(rf).collect()
}

/// Pinta las fichas (cuadritos azules con su numero).
pub fn pintar_fichas(p: &Pintor, fichas: &[RectF], e: f32) {
    for (i, r) in fichas.iter().enumerate() {
        p.rellenar_redondeado(*r, 6.0 * e, AZUL);
        let n = (i + 1).to_string();
        let tam = 13.0 * e;
        let (w, h) = p.medir_texto(&n, tam);
        p.texto(
            &n,
            r.x + (r.ancho - w) / 2.0,
            r.y + (r.alto - h) / 2.0,
            tam,
            BLANCO,
        );
    }
}

/// La ficha bajo `q` entre `fichas`.
pub fn ficha_bajo(fichas: &[RectF], q: (f32, f32)) -> Option<usize> {
    fichas
        .iter()
        .position(|r| q.0 >= r.x && q.0 <= r.x + r.ancho && q.1 >= r.y && q.1 <= r.y + r.alto)
}

// ---------------------------------------------------------------------------
// La ventanita de los marcos (Android 95fa49ba)

/// Lo que hizo un gesto en la ventanita de los marcos.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hecho {
    /// Nada que guardar (quiza repintar).
    Nada,
    /// Ir al marco `i`.
    Ir(usize),
    /// La lista cambio (se quito, devolvio u ordeno un marco): guardar y
    /// repintar.
    Cambiado,
}

/// Lo que es un clic abajo a la izquierda con el modo de los marcos puesto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Abajo {
    /// Una ficha: ir a ese marco.
    Ir(usize),
    /// La ventanita, su boton o su aviso: el gesto sigue con
    /// [`ListaDeMarcos::mover`] y [`ListaDeMarcos::soltar`].
    Lista,
}

/// **La ventanita de los marcos** de un visor (como la lista de los
/// marcadores, con su cristal): encima de las fichas, una fila por marco
/// con su numero; un clic va a el, la papelera lo quita (con «Deshacer») y
/// pulsar y arrastrar lo cambia de sitio, que es el orden de imprimir y de
/// exportar a PDF. La logica es la de `pindesk_ui::lista_de_marcos`; aqui
/// se pinta y se aplica a la lista de cada visor (`T`, su marco).
#[derive(Debug, Clone)]
pub struct ListaDeMarcos<T> {
    pub ventanita: lm::Ventanita<T>,
    /// Lo que median sus textos la ultima vez que se pinto: lo que hace
    /// falta para saber que hay bajo el raton fuera del pintado.
    medidas: std::cell::Cell<lm::Medidas>,
}

impl<T> Default for ListaDeMarcos<T> {
    fn default() -> Self {
        ListaDeMarcos {
            ventanita: lm::Ventanita::default(),
            medidas: std::cell::Cell::new(lm::Medidas::default()),
        }
    }
}

/// El azul del «Deshacer» (`#7FB2FF`), el del movil.
const AZUL_DESHACER: Color = crate::caja_dibujo::hex(0x7fb2ff);

fn rf(c: lm::Caja) -> RectF {
    RectF {
        x: c.x,
        y: c.y,
        ancho: c.ancho,
        alto: c.alto,
    }
}

/// Si la ventanita de los marcos se ve: su ojito, el mismo en todos los
/// visores y recordado en toda la app.
fn lista_a_la_vista() -> bool {
    listas_del_visor::se_ve(Lista::Marcos)
}

impl<T> ListaDeMarcos<T> {
    /// Donde va cada cosa con `n` marcos en una ventana de `alto`.
    pub fn geometria(&self, n: usize, alto: f32, e: f32) -> lm::Geometria {
        let v = &self.ventanita;
        lm::Geometria::colocar(
            n,
            alto,
            e,
            self.medidas.get(),
            lista_a_la_vista(),
            v.primera,
            v.con_aviso(),
        )
    }

    /// Pulsar en `q`: una ficha o la ventanita (`None`: es del visor).
    pub fn pulsar(&mut self, n: usize, q: (f32, f32), alto: f32, e: f32) -> Option<Abajo> {
        let g = self.geometria(n, alto, e);
        if let Some(i) = g.ficha_en(q) {
            return Some(Abajo::Ir(i));
        }
        self.ventanita.pulsar(&g, q).then_some(Abajo::Lista)
    }

    /// Si el boton se pulso en la ventanita y aun no se solto.
    pub fn pulsada(&self) -> bool {
        self.ventanita.pulsada()
    }

    /// Mover con el boton pulsado: `true` si hay que repintar.
    pub fn mover(&mut self, n: usize, q: (f32, f32), alto: f32, e: f32) -> bool {
        let g = self.geometria(n, alto, e);
        self.ventanita.mover(&g, q, e, n)
    }

    /// Soltar: aplica a `lista` lo que pida el gesto (quitar, devolver,
    /// ordenar). `Hecho::Cambiado`: guardarla.
    pub fn soltar(&mut self, lista: &mut Vec<T>, q: (f32, f32), alto: f32, e: f32) -> Hecho {
        let g = self.geometria(lista.len(), alto, e);
        match self.ventanita.soltar(&g, q) {
            lm::Pedido::Nada => Hecho::Nada,
            lm::Pedido::Ojo => {
                listas_del_visor::alternar(Lista::Marcos);
                Hecho::Nada
            }
            lm::Pedido::Ir(i) => Hecho::Ir(i),
            lm::Pedido::Mover { de, a } => {
                if lm::mover(lista, de, a) {
                    Hecho::Cambiado
                } else {
                    Hecho::Nada
                }
            }
            lm::Pedido::Quitar(i) => match lm::quitar(lista, i) {
                Some(m) => {
                    self.ventanita
                        .recordar_quitado(i, m, crate::lector::ahora_ms());
                    Hecho::Cambiado
                }
                None => Hecho::Nada,
            },
            lm::Pedido::Deshacer => match self.ventanita.deshacer() {
                Some((i, m)) => {
                    lm::devolver(lista, i, m);
                    Hecho::Cambiado
                }
                None => Hecho::Nada,
            },
        }
    }

    /// La rueda sobre la lista (`muescas` positivas, hacia arriba): `true`
    /// si se desplazo.
    pub fn rueda(&mut self, n: usize, q: (f32, f32), muescas: f32, alto: f32, e: f32) -> bool {
        let g = self.geometria(n, alto, e);
        self.ventanita.rueda(&g, q, muescas, n)
    }

    /// Pasado el rato del «Deshacer», el aviso se va: `true` si hay que
    /// repintar.
    pub fn caducar(&mut self) -> bool {
        self.ventanita.caducar(crate::lector::ahora_ms())
    }

    /// Al salir del modo: sin gesto ni «Deshacer».
    pub fn olvidar(&mut self) {
        self.ventanita.olvidar();
    }

    /// **Pinta las fichas, la ventanita, su aviso y el ojito** con `n`
    /// marcos (pixeles de la ventana de `alto`); sin marcos, la pista del
    /// primero. Con `raton` sobre el ojito, lo que hara.
    pub fn pintar(&self, p: &Pintor, n: usize, alto: f32, e: f32, raton: (f32, f32)) {
        let t = crate::ventana_editor::exportar::textos();
        let v = &self.ventanita;
        let pista = t.t("marcos-pista-primero");
        let aviso = t.t("marcos-lista-quitado");
        let deshacer = t.t("marcos-lista-deshacer");
        let (tam_pista, tam) = (12.0 * e, 13.0 * e);
        self.medidas.set(lm::Medidas {
            pista: p.medir_texto(&pista, tam_pista).0,
            aviso: p.medir_texto(&aviso, tam).0,
            deshacer: p.medir_texto(&deshacer, tam).0,
        });
        let g = self.geometria(n, alto, e);
        let fichas: Vec<RectF> = g.fichas.iter().copied().map(rf).collect();
        pintar_fichas(p, &fichas, e);
        let cristal = crate::lector::con_alfa(crate::lector::oscuro(), 0.9);
        if let Some(c) = g.pista.map(rf) {
            p.rellenar_redondeado(c, c.alto / 2.0, CRISTAL);
            let (_, h) = p.medir_texto(&pista, tam_pista);
            p.texto(
                &pista,
                c.x + 12.0 * e,
                c.y + (c.alto - h) / 2.0,
                tam_pista,
                BLANCO,
            );
        }
        if let Some(o) = g.ojo.map(rf) {
            pintar_ojo(p, o, lista_a_la_vista(), e);
            if crate::lector::dentro(&o, raton.0, raton.1) {
                let rotulo = t.t(Lista::Marcos.rotulo(lista_a_la_vista()));
                rotulo_encima(p, o, &rotulo, e);
            }
        }
        if let (Some(a), Some(d)) = (g.aviso.map(rf), g.deshacer.map(rf)) {
            p.rellenar_redondeado(a, a.alto / 2.0, cristal);
            let (_, h) = p.medir_texto(&aviso, tam);
            p.texto(
                &aviso,
                a.x + 16.0 * e,
                a.y + (a.alto - h) / 2.0,
                tam,
                BLANCO,
            );
            p.texto(
                &deshacer,
                d.x + 10.0 * e,
                d.y + (d.alto - h) / 2.0,
                tam,
                AZUL_DESHACER,
            );
        }
        let Some(lista) = g.lista.map(rf) else {
            return;
        };
        p.rellenar_redondeado(lista, 12.0 * e, cristal);
        let filas = v.filas(&g, n);
        p.con_recorte(lista, |p| {
            for f in &filas {
                pintar_fila(p, t, f, v.arrastre().is_some(), e);
            }
        });
    }
}

/// **El ojito de una lista de los visores** (`OjoDeLaLista` del movil):
/// abierto con la lista a la vista, tachado con ella escondida, sobre el
/// cristal de los visores. El mismo en los marcos y en los marcadores.
pub fn pintar_ojo(p: &Pintor, caja: RectF, se_ve: bool, e: f32) {
    let cristal = crate::lector::con_alfa(crate::lector::oscuro(), 0.9);
    let c = (caja.x + caja.ancho / 2.0, caja.y + caja.alto / 2.0);
    let radio = caja.ancho.min(caja.alto) / 2.0;
    p.circulo(c, radio, cristal);
    if se_ve {
        p.circulo(c, radio, Color { a: 0.16, ..BLANCO });
    }
    let lado = 18.0 * e;
    p.icono(
        if se_ve {
            &pindesk_render::icono::material::VISIBILITY
        } else {
            &pindesk_render::icono::material::VISIBILITY_OFF
        },
        RectF {
            x: c.0 - lado / 2.0,
            y: c.1 - lado / 2.0,
            ancho: lado,
            alto: lado,
        },
        Color {
            a: if se_ve { 1.0 } else { 0.7 },
            ..BLANCO
        },
    );
}

/// Un rotulo en su pastilla, encima de `caja` (el del ojito: abajo no cabe),
/// sin salirse por la izquierda.
pub fn rotulo_encima(p: &Pintor, caja: RectF, texto: &str, e: f32) {
    let tam = 12.0 * e;
    let (w, h) = p.medir_texto(texto, tam);
    let ancho = w + 20.0 * e;
    let x = (caja.x + caja.ancho / 2.0 - ancho / 2.0).max(4.0 * e);
    let r = RectF {
        x,
        y: caja.y - h - 18.0 * e,
        ancho,
        alto: h + 10.0 * e,
    };
    p.rellenar_redondeado(r, r.alto / 2.0, CRISTAL);
    p.texto(texto, r.x + 10.0 * e, r.y + 5.0 * e, tam, BLANCO);
}

/// Una fila de la ventanita: el numero en su cuadrito azul, «Marco N», el
/// asa de arrastrar y la papelera.
fn pintar_fila(p: &Pintor, t: &pindesk_store::Catalogo, f: &lm::Fila, arrastrando: bool, e: f32) {
    let caja = rf(f.caja);
    if f.elegida {
        p.rellenar_redondeado(caja, 8.0 * e, Color { a: 0.4, ..AZUL });
    }
    let lado = 24.0 * e;
    let cuadro = RectF {
        x: caja.x + 10.0 * e,
        y: caja.y + (caja.alto - lado) / 2.0,
        ancho: lado,
        alto: lado,
    };
    p.rellenar_redondeado(cuadro, 6.0 * e, AZUL);
    let n = f.numero.to_string();
    let tam = 12.0 * e;
    let (w, h) = p.medir_texto(&n, tam);
    p.texto(
        &n,
        cuadro.x + (cuadro.ancho - w) / 2.0,
        cuadro.y + (cuadro.alto - h) / 2.0,
        tam,
        BLANCO,
    );
    let mut a = fluent_bundle::FluentArgs::new();
    a.set("n", f.numero);
    let nombre = t.t_args("marcos-lista-fila", &a);
    let tam = 13.0 * e;
    let (_, h) = p.medir_texto(&nombre, tam);
    p.texto(
        &nombre,
        cuadro.x + cuadro.ancho + 12.0 * e,
        caja.y + (caja.alto - h) / 2.0,
        tam,
        Color { a: 0.9, ..BLANCO },
    );
    let q = rf(f.papelera);
    let asa = 16.0 * e;
    p.icono(
        &pindesk_render::icono::material::DRAG_INDICATOR,
        RectF {
            x: q.x - asa - 4.0 * e,
            y: caja.y + (caja.alto - asa) / 2.0,
            ancho: asa,
            alto: asa,
        },
        Color { a: 0.5, ..BLANCO },
    );
    let lado = 18.0 * e;
    p.icono(
        &pindesk_render::icono::material::DELETE,
        RectF {
            x: q.x + (q.ancho - lado) / 2.0,
            y: q.y + (q.alto - lado) / 2.0,
            ancho: lado,
            alto: lado,
        },
        Color {
            a: if arrastrando { 0.4 } else { 0.85 },
            ..BLANCO
        },
    );
}

/// La caja de un marco en la ventana.
pub fn caja_en_pantalla(caja: [f64; 4], a_pantalla: &dyn Fn([f64; 2]) -> (f32, f32)) -> RectF {
    let (x0, y0) = a_pantalla([caja[0], caja[1]]);
    let (x1, y1) = a_pantalla([caja[2], caja[3]]);
    RectF {
        x: x0.min(x1),
        y: y0.min(y1),
        ancho: (x1 - x0).abs(),
        alto: (y1 - y0).abs(),
    }
}

/// **Cuanto acercarse para que el marco llene la ventana** (con un poco de
/// aire): pixeles de pantalla por unidad del documento. Asi la foto de cada
/// marco sale con todos los pixeles que caben.
pub fn px_para_llenar(m: &Marco, ancho: f32, alto: f32) -> f64 {
    let aire = 0.94;
    ((ancho as f64 * aire) / m.ancho().max(1e-9)).min((alto as f64 * aire) / m.alto().max(1e-9))
}

/// Donde iban (y van, si no es un adjunto del chat) los marcos de `doc`.
/// De paso, en su carpeta temporal (`pindesk_docs::junto`).
/// **Los marcos guardados de `doc`** y donde estan, sin avisar a nadie (la
/// bandeja los relee asi).
pub fn leer(doc: &Path) -> (Vec<Marco>, Option<Guardado>) {
    let f = Guardado::de(doc, pindesk_sincro::anotado::MARCOS, ruta(doc));
    (f.leer::<Vec<Marco>>(), Some(f))
}

pub fn ruta(doc: &Path) -> PathBuf {
    pindesk_docs::junto::al_lado(doc, ".pixpin-marcos")
}

/// **La pista del primer marco**, del catalogo: lo unico que dice la barra
/// de los marcos sin marcos aun (con alguno, nada).
pub fn pista(textos: &pindesk_store::Catalogo) -> String {
    textos.t("marcos-pista-primero")
}

// ---------------------------------------------------------------------------
// El clic derecho en el boton del marco: que imprimir

/// **Que es «el documento entero»** en cada visor (27-oct-2026), para el
/// rotulo de la segunda entrada del menu del boton del marco: «el PDF
/// entero», «la hoja entera», «el plano entero»...
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entero {
    Pdf,
    Word,
    PowerPoint,
    /// Una hoja de calculo (la abierta del libro).
    Hoja,
    /// Una pagina web.
    Pagina,
    /// Lo demas (un libro, unas notas, un formato viejo de Office).
    Documento,
    /// Un modelo 3D: lo que se ve de el.
    Modelo,
}

impl Entero {
    /// Su clave del catalogo.
    pub fn clave(self) -> &'static str {
        match self {
            Entero::Pdf => "marcos-menu-entero-pdf",
            Entero::Word => "marcos-menu-entero-word",
            Entero::PowerPoint => "marcos-menu-entero-powerpoint",
            Entero::Hoja => "marcos-menu-entero-hoja",
            Entero::Pagina => "marcos-menu-entero-pagina",
            Entero::Documento => "marcos-menu-entero-documento",
            Entero::Modelo => "marcos-menu-entero-modelo",
        }
    }

    /// El de un fichero, por su extension: lo que no se reconoce es «el
    /// documento».
    pub fn de_fichero(ruta: &Path) -> Entero {
        let ext = ruta
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            "pdf" => Entero::Pdf,
            "doc" | "docx" | "docm" | "dot" | "dotx" | "rtf" | "odt" | "ott" | "fodt" => {
                Entero::Word
            }
            "ppt" | "pptx" | "pptm" | "pps" | "ppsx" | "odp" | "otp" | "fodp" => Entero::PowerPoint,
            "xls" | "xlsx" | "xlsm" | "xlsb" | "ods" | "ots" | "fods" | "csv" | "tsv" => {
                Entero::Hoja
            }
            "html" | "htm" | "xhtml" | "mht" | "mhtml" => Entero::Pagina,
            _ => Entero::Documento,
        }
    }
}

/// Lo elegido en el menu del boton del marco.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueImprimir {
    /// Los marcos numerados, en grupo (lo mismo que Ctrl+P con marcos).
    Marcos,
    /// El documento entero, con lo de imprimir de siempre de cada visor.
    Entero,
}

const MENU_LOS_MARCOS: u32 = 1;
const MENU_ENTERO: u32 = 2;

/// **Las entradas del menu del boton del marco** (el clic derecho; en el
/// movil, la pulsacion larga): «Imprimir los marcos (N)», en gris y con la
/// pista si aun no hay ninguno, e «Imprimir el … entero». Sin `entero` (un
/// visor que no sabe imprimirse entero), solo la primera. `(id, rotulo, si
/// se puede elegir)`, para [`pindesk_shell::menu_llano_con`].
pub fn entradas_de_imprimir(
    textos: &pindesk_store::Catalogo,
    n: usize,
    entero: Option<Entero>,
) -> Vec<(u32, String, bool)> {
    let marcos = if n == 0 {
        (MENU_LOS_MARCOS, textos.t("marcos-menu-sin-marcos"), false)
    } else {
        let mut args = fluent_bundle::FluentArgs::new();
        args.set("n", n);
        (
            MENU_LOS_MARCOS,
            textos.t_args("marcos-menu-los-marcos", &args),
            true,
        )
    };
    let mut v = vec![marcos];
    if let Some(e) = entero {
        v.push((MENU_ENTERO, textos.t(e.clave()), true));
    }
    v
}

/// **Los rotulos para un visor que pinta el solo su menu** (el plano y el
/// modelo 3D, en `pindesk-cad`), del catalogo como en los demas: el de los
/// marcos con `{n}` en el sitio del numero, el de sin marcos y el del
/// entero.
pub fn textos_de_imprimir(
    idioma: pindesk_store::Idioma,
    entero: Entero,
) -> pindesk_cad::ventana::TextosImprimir {
    let textos = pindesk_store::Catalogo::nuevo(idioma);
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("n", "{n}");
    pindesk_cad::ventana::TextosImprimir {
        los_marcos: textos.t_args("marcos-menu-los-marcos", &args),
        sin_marcos: textos.t("marcos-menu-sin-marcos"),
        entero: textos.t(entero.clave()),
    }
}

/// Lo que es cada entrada de [`entradas_de_imprimir`].
pub fn elegido_de_imprimir(id: u32) -> Option<QueImprimir> {
    match id {
        MENU_LOS_MARCOS => Some(QueImprimir::Marcos),
        MENU_ENTERO => Some(QueImprimir::Entero),
        _ => None,
    }
}

/// **El menu del boton del marco** junto al raton, sobre la ventana `hwnd`
/// del visor: lo elegido, o `None` si se cierra sin elegir.
pub fn menu_de_imprimir(
    hwnd: isize,
    textos: &pindesk_store::Catalogo,
    n: usize,
    entero: Option<Entero>,
) -> Option<QueImprimir> {
    let entradas = entradas_de_imprimir(textos, n, entero);
    let id = pindesk_shell::menu_llano_con(
        windows::Win32::Foundation::HWND(hwnd as *mut core::ffi::c_void),
        &entradas,
    )?;
    elegido_de_imprimir(id)
}

/// **El documento entero en hojas de papel** (`ancho` x `alto` en sus
/// unidades): trozos de `trozo` (ancho y alto, la forma del papel), de
/// izquierda a derecha y de arriba abajo, el ultimo de cada fila y de cada
/// columna recortado a lo que queda. Asi se imprime entero lo que no tiene
/// hojas propias (un Word leido como texto, una hoja de calculo), con las
/// mismas fotos que los marcos: cada trozo es un marco mas de `parte`.
pub fn trozos(ancho: f64, alto: f64, trozo: (f64, f64), parte: u32) -> Vec<Marco> {
    let (tw, th) = (trozo.0.max(1.0), trozo.1.max(1.0));
    if !(ancho > 0.0 && alto > 0.0) {
        return Vec::new();
    }
    let mut v = Vec::new();
    let mut y = 0.0;
    while y < alto && v.len() < MAXIMO_DE_TROZOS {
        let mut x = 0.0;
        while x < ancho && v.len() < MAXIMO_DE_TROZOS {
            v.push(Marco {
                caja: [x, y, (x + tw).min(ancho), (y + th).min(alto)],
                parte,
                vista: String::new(),
            });
            x += tw;
        }
        y += th;
    }
    v
}

/// Tope de hojas de [`trozos`]: un documento enorme no deja la ventana horas
/// fotografiando.
pub const MAXIMO_DE_TROZOS: usize = 200;

// ---------------------------------------------------------------------------
// Las vistas de los marcadores

/// **Las vistas de los marcadores** de un documento: por cada marcador (su
/// id), lo que hace falta para volver justo ahi ademas de su sitio (el zoom,
/// o la camara y el estado de un modelo 3D). Se guardan al lado del fichero,
/// en `<fichero>.pixpin-vistas` (JSON id → texto del visor), para no tocar el
/// `.pixpin-lectura` que tambien leen el movil y las versiones de antes.
/// Las de un adjunto del chat viajan en `anot-<uid>.vistas.json` (como los
/// marcos, ver arriba).
#[derive(Debug, Clone, Default)]
pub struct Vistas {
    pub de: std::collections::BTreeMap<String, String>,
    fichero: Option<Guardado>,
}

impl Vistas {
    pub fn de_documento(doc: Option<&Path>) -> Vistas {
        let fichero =
            doc.map(|d| Guardado::de(d, pindesk_sincro::anotado::VISTAS, ruta_de_vistas(d)));
        let de = fichero.as_ref().map(Guardado::leer).unwrap_or_default();
        Vistas { de, fichero }
    }

    pub fn poner(&mut self, id: &str, vista: String) {
        self.de.insert(id.to_string(), vista);
        self.guardar();
    }

    pub fn quitar(&mut self, id: &str) {
        if self.de.remove(id).is_some() {
            self.guardar();
        }
    }

    pub fn de_marca(&self, id: &str) -> Option<&str> {
        self.de.get(id).map(String::as_str)
    }

    fn guardar(&self) {
        let Some(f) = &self.fichero else { return };
        if let Ok(t) = serde_json::to_string_pretty(&self.de) {
            f.escribir(&t, self.de.is_empty());
        }
    }
}

/// Donde iban (y van, si no es un adjunto del chat) las vistas de `doc`.
/// De paso, en su carpeta temporal (`pindesk_docs::junto`).
pub fn ruta_de_vistas(doc: &Path) -> PathBuf {
    pindesk_docs::junto::al_lado(doc, ".pixpin-vistas")
}

/// Una vista sencilla «zoom x y» (la de casi todos los visores) a texto.
pub fn zoom_a_texto(zoom: f64, x: f64, y: f64) -> String {
    format!("{zoom} {x} {y}")
}

/// Y de vuelta: `(zoom, x, y)`.
pub fn zoom_de_texto(t: &str) -> Option<(f64, f64, f64)> {
    let mut v = t.split_whitespace().map(|s| s.parse::<f64>().ok());
    Some((v.next()??, v.next()??, v.next()??))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pixpin-marcos-{n}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn el_menu_del_marco_ofrece_los_marcos_y_el_documento_entero() {
        let t = pindesk_store::Catalogo::nuevo(pindesk_store::Idioma::Espanol);
        let sin = entradas_de_imprimir(&t, 0, Some(Entero::Pdf));
        assert_eq!(sin.len(), 2);
        assert!(!sin[0].2, "sin marcos, la primera va en gris");
        assert!(sin[0].1.contains("pulsa el marco"), "{}", sin[0].1);
        assert_eq!(sin[1].1, "Imprimir el PDF entero");
        assert!(sin[1].2);
        let con = entradas_de_imprimir(&t, 3, Some(Entero::Hoja));
        assert!(con[0].2 && con[0].1.contains('3'), "{}", con[0].1);
        assert_eq!(con[1].1, "Imprimir la hoja entera");
        assert_eq!(elegido_de_imprimir(con[0].0), Some(QueImprimir::Marcos));
        assert_eq!(elegido_de_imprimir(con[1].0), Some(QueImprimir::Entero));
        assert_eq!(entradas_de_imprimir(&t, 1, None).len(), 1);
    }

    #[test]
    fn el_modelo_lleva_los_rotulos_del_catalogo() {
        // Un plano no se imprime entero (12-dic-2026): solo sus marcos.
        let p = textos_de_imprimir(pindesk_store::Idioma::Espanol, Entero::Modelo);
        assert_eq!(p.los_marcos, "Imprimir los marcos ({n})");
        let m = textos_de_imprimir(pindesk_store::Idioma::Ingles, Entero::Modelo);
        assert_eq!(m.entero, "Print the model view");
        assert!(m.los_marcos.contains("{n}"));
    }

    #[test]
    fn cada_fichero_dice_que_es_entero() {
        assert_eq!(Entero::de_fichero(Path::new("a.PDF")), Entero::Pdf);
        assert_eq!(Entero::de_fichero(Path::new("b.docx")), Entero::Word);
        assert_eq!(Entero::de_fichero(Path::new("c.ppt")), Entero::PowerPoint);
        assert_eq!(Entero::de_fichero(Path::new("d.xlsx")), Entero::Hoja);
        assert_eq!(Entero::de_fichero(Path::new("e.html")), Entero::Pagina);
        assert_eq!(Entero::de_fichero(Path::new("f.epub")), Entero::Documento);
    }

    #[test]
    fn el_documento_entero_se_parte_en_trozos_de_papel() {
        let v = trozos(100.0, 250.0, (100.0, 141.0), 2);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].caja, [0.0, 0.0, 100.0, 141.0]);
        assert_eq!(v[1].caja, [0.0, 141.0, 100.0, 250.0]);
        assert!(v.iter().all(|m| m.parte == 2));
        let r = trozos(250.0, 100.0, (100.0, 100.0), 0);
        assert_eq!(r.len(), 3);
        assert_eq!(r[2].caja, [200.0, 0.0, 250.0, 100.0]);
        assert!(trozos(0.0, 10.0, (1.0, 1.0), 0).is_empty());
        assert_eq!(trozos(1e6, 1e6, (1.0, 1.0), 0).len(), MAXIMO_DE_TROZOS);
    }

    #[test]
    fn como_en_el_plano_se_numeran_por_orden_y_supr_quita_el_ultimo() {
        let mut m = Marcos::default();
        assert!(
            !m.pulsar([0.0, 0.0], 0),
            "sin el modo, el clic es del visor"
        );
        m.alternar();
        for i in 0..3 {
            let x = i as f64 * 100.0;
            assert!(m.pulsar([x, 0.0], 0));
            m.mover([x + 50.0, 40.0]);
            assert!(m.soltar([x + 50.0, 40.0], 1.0));
        }
        assert_eq!(m.lista.len(), 3);
        assert_eq!(m.lista[2].caja, [200.0, 0.0, 250.0, 40.0]);
        assert_eq!(m.tecla(VK_SUPR, false), Some(Pedido::Cambiado));
        assert_eq!(m.lista.len(), 2);
        assert_eq!(m.tecla(VK_P, true), Some(Pedido::Imprimir));
        assert_eq!(m.tecla(VK_I, false), Some(Pedido::Alternado));
        assert!(!m.activo);
        // Fuera del modo, Supr no es suyo (borra lo del visor).
        assert_eq!(m.tecla(VK_SUPR, false), None);
    }

    #[test]
    fn un_clic_no_es_un_marco_y_se_ordena_arrastre_hacia_donde_arrastre() {
        let mut m = Marcos::default();
        m.alternar();
        m.pulsar([10.0, 10.0], 0);
        assert!(!m.soltar([12.0, 30.0], 1.0), "2 px de ancho es un clic");
        // A doble zoom, 5 unidades son 10 px: si cuenta.
        m.pulsar([50.0, 50.0], 0);
        assert!(m.soltar([45.0, 40.0], 2.0));
        assert_eq!(m.lista[0].caja, [45.0, 40.0, 50.0, 50.0]);
    }

    #[test]
    fn se_guardan_al_lado_del_fichero_y_vuelven() {
        let d = dir("guardar");
        let doc = d.join("plano.pdf");
        let mut m = Marcos::de(Some(&doc));
        m.alternar();
        m.pulsar([0.0, 0.0], 2);
        m.soltar([100.0, 80.0], 1.0);
        assert!(ruta(&doc).is_file());
        let otra = Marcos::de(Some(&doc));
        assert_eq!(otra.lista, m.lista);
        assert_eq!(otra.lista[0].parte, 2);
        m.borrar();
        assert!(!ruta(&doc).exists(), "sin marcos no queda fichero");
    }

    #[test]
    fn la_vista_de_un_marcador_vuelve_igual() {
        let d = dir("vistas");
        let doc = d.join("hoja.xlsx");
        let mut v = Vistas::de_documento(Some(&doc));
        v.poner("a1", zoom_a_texto(1.75, 120.0, 3400.5));
        let otra = Vistas::de_documento(Some(&doc));
        assert_eq!(
            otra.de_marca("a1").and_then(zoom_de_texto),
            Some((1.75, 120.0, 3400.5))
        );
        assert_eq!(zoom_de_texto("roto"), None);
    }

    /// El fichero del mensaje de `doc` con esa terminacion.
    fn del_mensaje(doc: &Path, terminacion: &str) -> PathBuf {
        crate::anotado_del_adjunto::base_de(doc)
            .expect("es un adjunto del chat")
            .fichero(terminacion)
    }

    #[test]
    fn los_de_un_adjunto_del_chat_van_a_su_mensaje_y_vacios_quedan_vacios() {
        use crate::anotado_del_adjunto::pruebas::{con_adjunto, raiz};
        let r = raiz("marcos-adjunto");
        let doc = con_adjunto(&r, "plano.pdf", b"%PDF-1.4");
        let f = del_mensaje(&doc, pindesk_sincro::anotado::MARCOS);
        assert!(
            f.to_string_lossy()
                .replace('\\', "/")
                .contains("android/pins/draw/anot-"),
            "{}",
            f.display()
        );
        assert!(
            f.file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with(".marcos.json")
        );
        // Abrir sin marcos no crea nada (un fichero vacio mas que mandar).
        let mut m = Marcos::de(Some(&doc));
        assert_eq!(m.guardado().map(|g| (&g.ruta, g.viaja)), Some((&f, true)));
        m.guardar();
        assert!(!f.exists());
        m.alternar();
        m.pulsar([0.0, 0.0], 1);
        m.soltar([100.0, 80.0], 1.0);
        assert!(f.is_file());
        assert!(!ruta(&doc).exists(), "ya no al lado del fichero");
        assert_eq!(Marcos::de(Some(&doc)).lista, m.lista);
        // Guardar lo mismo no toca el fichero (cada fecha nueva es un envio).
        let fecha = std::fs::metadata(&f).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        m.guardar();
        assert_eq!(std::fs::metadata(&f).unwrap().modified().unwrap(), fecha);
        // Borrados todos: `[]`, no borrado (volveria del otro aparato).
        m.borrar();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "[]");
        assert!(Marcos::de(Some(&doc)).lista.is_empty());
        // Las vistas, igual: `{}` al quitar la ultima.
        let fv = del_mensaje(&doc, pindesk_sincro::anotado::VISTAS);
        let mut v = Vistas::de_documento(Some(&doc));
        v.poner("7", zoom_a_texto(2.0, 0.0, 10.0));
        assert!(fv.is_file());
        assert!(!ruta_de_vistas(&doc).exists());
        v.quitar("7");
        assert_eq!(std::fs::read_to_string(&fv).unwrap(), "{}");
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn lo_de_junto_a_un_adjunto_pasa_una_vez_a_su_mensaje_y_no_se_borra() {
        use crate::anotado_del_adjunto::pruebas::{con_adjunto, raiz};
        let r = raiz("marcos-migrar");
        let doc = con_adjunto(&r, "libro.xlsx", b"PK");
        let antes = r#"[{"caja":[0.0,0.0,50.0,40.0],"parte":2}]"#;
        std::fs::write(ruta(&doc), antes).unwrap();
        std::fs::write(ruta_de_vistas(&doc), r#"{"9":"1.5 0 300"}"#).unwrap();
        let m = Marcos::de(Some(&doc));
        assert_eq!(m.lista.len(), 1);
        assert_eq!(m.lista[0].parte, 2);
        let f = del_mensaje(&doc, pindesk_sincro::anotado::MARCOS);
        assert_eq!(
            std::fs::read_to_string(&f).unwrap(),
            antes,
            "copiado tal cual"
        );
        assert!(ruta(&doc).is_file(), "lo de antes se queda");
        let v = Vistas::de_documento(Some(&doc));
        assert_eq!(
            v.de_marca("9").and_then(zoom_de_texto),
            Some((1.5, 0.0, 300.0))
        );
        // Ya pasado, lo de junto al fichero no vuelve a pisar lo del mensaje
        // (aqui, vaciado en el otro aparato).
        std::fs::write(&f, "[]").unwrap();
        assert!(Marcos::de(Some(&doc)).lista.is_empty());
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn la_nota_de_un_proyecto_cuelga_del_codigo_de_la_nota() {
        use crate::anotado_del_adjunto::pruebas::{con_adjunto, raiz};
        let r = raiz("marcos-nota");
        let _ = con_adjunto(&r, "x.md", b"# x");
        let ficha = pindesk_proyecto::almacen::Indice::leer(&r).proyectos[0]
            .id
            .clone();
        let destino = crate::notas_md::Destino::Mensaje {
            proyecto: ficha,
            codigo: "ABCDE23456".into(),
        };
        let doc = crate::notas_md::lector_web::documento_del_riel(&r, &destino).unwrap();
        let f = del_mensaje(&doc, pindesk_sincro::anotado::MARCOS);
        assert_eq!(
            f.file_name().unwrap().to_string_lossy(),
            "anot-ABCDE23456.marcos.json"
        );
        // Caso negativo: un codigo que no es de diez signos no es una nota.
        let otro = r.join("cache").join("riel-notas").join("x-corto.md");
        assert!(crate::anotado_del_adjunto::base_de(&otro).is_none());
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn para_llenar_la_ventana_manda_el_lado_que_mas_aprieta() {
        let m = Marco {
            caja: [0.0, 0.0, 200.0, 100.0],
            parte: 0,
            vista: String::new(),
        };
        let px = px_para_llenar(&m, 1000.0, 1000.0);
        assert!((px - 4.7).abs() < 1e-6, "{px}");
    }
}
