//! **De los apuntes de un fotograma al arbol que se lee.** Funciones puras.

use std::collections::HashMap;

use crate::apunte::{Apunte, Escrito, Zona};
use crate::{Caja, Papel, Vivo};

/// Un elemento del arbol, ya con todo decidido.
#[derive(Debug, Clone, PartialEq)]
pub struct Elemento {
    pub clave: u64,
    pub papel: Papel,
    pub nombre: String,
    pub valor: Option<String>,
    pub ayuda: Option<String>,
    pub marcado: Option<bool>,
    pub elegido: Option<bool>,
    pub desactivado: bool,
    pub vivo: Vivo,
    pub caja: Caja,
    /// Donde se pulsa; `None` si no hace nada.
    pub punto: Option<(f32, f32)>,
    pub fuera: bool,
    pub lugar: Option<(u32, u32)>,
    pub celda: Option<(u32, u32)>,
    pub medidas: Option<(u32, u32)>,
    pub escrito: Option<Escrito>,
    pub padre: usize,
    pub hijos: Vec<usize>,
}

/// La raiz siempre esta y es el primero.
pub const RAIZ: usize = 0;
/// La clave de la raiz.
pub const CLAVE_RAIZ: u64 = 0;

/// **Lo que se lee de una ventana**, de un fotograma. No cambia: el
/// siguiente fotograma trae otro, y quien este leyendo este lo acaba.
#[derive(Debug, Clone, PartialEq)]
pub struct Arbol {
    elementos: Vec<Elemento>,
    por_clave: HashMap<u64, usize>,
    foco: Option<usize>,
}

/// Lo que se sabe de la ventana aparte de lo pintado.
#[derive(Debug, Clone, Default)]
pub struct Contexto {
    pub titulo: String,
    pub ancho: f32,
    pub alto: f32,
    /// Lo que tiene el foco con el teclado, si se llego con Tab.
    pub navega: Option<u64>,
    /// Lo que la aplicacion quiere decir, sin que se pinte.
    pub anuncio: Option<(String, Vivo)>,
}

enum Que {
    Texto(String),
    Zona(Box<Zona>),
}

struct Pieza {
    que: Que,
    caja: Caja,
    padre: Option<usize>,
    viva: bool,
    /// Los textos pintados encima, si no trae nombre.
    dentro: Vec<(Caja, String)>,
}

impl Pieza {
    fn zona(&self) -> Option<&Zona> {
        match &self.que {
            Que::Zona(z) => Some(z),
            Que::Texto(_) => None,
        }
    }

    fn agrupa(&self) -> bool {
        self.zona().is_some_and(|z| z.papel.agrupa())
    }

    fn fuera(&self) -> bool {
        self.zona().is_some_and(|z| z.fuera)
    }
}

fn area(c: &Caja) -> f32 {
    c.ancho * c.alto
}

/// Los apuntes, en orden, quitando lo que otra cosa tapo.
fn piezas_de(capas: &[&[Apunte]]) -> Vec<Pieza> {
    let mut piezas: Vec<Pieza> = Vec::new();
    for capa in capas {
        // Los grupos abiertos: lo que se pinta debajo de ellos (su propio
        // fondo) no los tapa.
        let mut abiertos: Vec<usize> = Vec::new();
        for a in *capa {
            match a {
                Apunte::Texto(caja, t) => piezas.push(Pieza {
                    que: Que::Texto(t.clone()),
                    caja: *caja,
                    padre: abiertos.last().copied(),
                    viva: true,
                    dentro: Vec::new(),
                }),
                Apunte::Zona(z) | Apunte::Abre(z) => {
                    piezas.push(Pieza {
                        caja: z.caja,
                        que: Que::Zona(z.clone()),
                        padre: abiertos.last().copied(),
                        viva: true,
                        dentro: Vec::new(),
                    });
                    if matches!(a, Apunte::Abre(_)) {
                        abiertos.push(piezas.len() - 1);
                    }
                }
                Apunte::Cierra => {
                    abiertos.pop();
                }
                Apunte::Tapa(c) => {
                    for (i, p) in piezas.iter_mut().enumerate() {
                        if p.viva && !p.fuera() && p.caja.tapada_por(c) && !abiertos.contains(&i) {
                            p.viva = false;
                        }
                    }
                }
                Apunte::Modal => {
                    for (i, p) in piezas.iter_mut().enumerate() {
                        if !abiertos.contains(&i) {
                            p.viva = false;
                        }
                    }
                }
            }
        }
    }
    piezas
}

/// Los textos pintados encima de un control son suyos (su nombre, si no lo
/// trae); los demas se leen sueltos.
fn repartir_textos(piezas: &mut [Pieza]) {
    let hojas: Vec<usize> = (0..piezas.len())
        .filter(|i| piezas[*i].viva && piezas[*i].zona().is_some() && !piezas[*i].agrupa())
        .filter(|i| !piezas[*i].fuera())
        .collect();
    for i in 0..piezas.len() {
        if !piezas[i].viva || piezas[i].zona().is_some() {
            continue;
        }
        let caja = piezas[i].caja;
        let (cx, cy) = caja.centro();
        let duena = hojas
            .iter()
            .copied()
            .filter(|h| piezas[*h].caja.contiene(cx, cy))
            .min_by(|a, b| area(&piezas[*a].caja).total_cmp(&area(&piezas[*b].caja)));
        let Some(duena) = duena else {
            continue;
        };
        piezas[i].viva = false;
        if let Que::Texto(t) = &piezas[i].que {
            let t = t.clone();
            piezas[duena].dentro.push((caja, t));
        }
    }
}

/// Un control dentro de una fila del mismo grupo (sus botones) es suyo. Los
/// de otro grupo no: la cabecera del chat flota encima de los mensajes.
fn meter_en_filas(piezas: &mut [Pieza]) {
    let filas: Vec<usize> = (0..piezas.len())
        .filter(|i| {
            piezas[*i].viva
                && piezas[*i]
                    .zona()
                    .is_some_and(|z| matches!(z.papel, Papel::Fila | Papel::Celda) && !z.fuera)
        })
        .collect();
    for i in 0..piezas.len() {
        let Some(z) = piezas[i].zona().filter(|_| piezas[i].viva) else {
            continue;
        };
        if z.papel.agrupa() || z.padre.is_some() || z.fuera {
            continue;
        }
        let caja = piezas[i].caja;
        let fila = filas
            .iter()
            .copied()
            .filter(|f| {
                *f != i
                    && piezas[*f].padre == piezas[i].padre
                    && caja.tapada_por(&piezas[*f].caja)
                    && area(&piezas[*f].caja) > area(&caja)
            })
            .min_by(|a, b| area(&piezas[*a].caja).total_cmp(&area(&piezas[*b].caja)));
        if fila.is_some() {
            piezas[i].padre = fila;
        }
    }
}

/// El orden en que se leen unas cajas: primero lo que va en bandas de
/// arriba abajo, dentro de cada banda lo que va en columnas, y asi. Lo que
/// se pisa, por su esquina.
fn en_orden_de_lectura(cuales: &mut [usize], caja: &impl Fn(usize) -> Caja, hondo: u8) {
    if cuales.len() < 2 {
        return;
    }
    if hondo > 0 {
        for por_filas in [true, false] {
            let lado = |i: usize| {
                let c = caja(i);
                if por_filas {
                    (c.y, c.abajo())
                } else {
                    (c.x, c.derecha())
                }
            };
            cuales.sort_by(|a, b| lado(*a).0.total_cmp(&lado(*b).0));
            let mut cortes = vec![0];
            let mut fin = f32::MIN;
            for (n, i) in cuales.iter().enumerate() {
                let (desde, hasta) = lado(*i);
                if n > 0 && desde >= fin - 2.0 {
                    cortes.push(n);
                }
                fin = fin.max(hasta);
            }
            if cortes.len() > 1 {
                cortes.push(cuales.len());
                for c in cortes.windows(2) {
                    en_orden_de_lectura(&mut cuales[c[0]..c[1]], caja, hondo - 1);
                }
                return;
            }
        }
    }
    cuales.sort_by(|a, b| {
        let (a, b) = (caja(*a), caja(*b));
        a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x))
    });
}

fn unir(mut trozos: Vec<(Caja, String)>) -> String {
    let cajas: Vec<Caja> = trozos.iter().map(|(c, _)| *c).collect();
    let mut orden: Vec<usize> = (0..trozos.len()).collect();
    en_orden_de_lectura(&mut orden, &|i| cajas[i], 8);
    let mut junto = String::new();
    let mut ultimo = String::new();
    for i in orden {
        let t = limpio(&std::mem::take(&mut trozos[i].1));
        // Un texto con halo o sombra se pinta dos veces.
        if t.is_empty() || t == ultimo {
            continue;
        }
        if !junto.is_empty() {
            junto.push_str(", ");
        }
        junto.push_str(&t);
        ultimo = t;
    }
    junto
}

/// Sin blancos de mas ni caracteres de control.
fn limpio(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    for trozo in t.split(|c: char| c.is_whitespace() || c.is_control()) {
        if !trozo.is_empty() {
            if !s.is_empty() {
                s.push(' ');
            }
            s.push_str(trozo);
        }
    }
    s
}

/// **Monta el arbol** de lo apuntado: las capas de la ventana, de abajo
/// arriba.
pub fn montar(capas: &[&[Apunte]], cx: &Contexto) -> Arbol {
    let mut piezas = piezas_de(capas);
    repartir_textos(&mut piezas);
    meter_en_filas(&mut piezas);

    // Los padres dichos por su clave.
    let grupos: HashMap<u64, usize> = piezas
        .iter()
        .enumerate()
        .filter(|(_, p)| p.viva)
        .filter_map(|(i, p)| Some((p.zona()?.clave?, i)))
        .collect();
    for (i, p) in piezas.iter_mut().enumerate() {
        if let Some(k) = p.zona().and_then(|z| z.padre) {
            p.padre = grupos.get(&k).copied().filter(|g| *g != i);
        }
    }
    // Lo que cuelga de algo que ya no esta, tampoco esta. Con tope, que un
    // padre dicho a mano podria cerrar un circulo.
    let vive = |mut i: usize| {
        for _ in 0..32 {
            if !piezas[i].viva {
                return false;
            }
            match piezas[i].padre {
                Some(p) => i = p,
                None => return true,
            }
        }
        false
    };
    let vivas: Vec<usize> = (0..piezas.len()).filter(|i| vive(*i)).collect();

    let marco = Caja::nueva(0.0, 0.0, cx.ancho, cx.alto);
    let mut elementos = vec![Elemento {
        clave: CLAVE_RAIZ,
        papel: Papel::Ventana,
        nombre: cx.titulo.clone(),
        valor: None,
        ayuda: None,
        marcado: None,
        elegido: None,
        desactivado: false,
        vivo: Vivo::No,
        caja: marco,
        punto: None,
        fuera: false,
        lugar: None,
        celda: None,
        medidas: None,
        escrito: None,
        padre: RAIZ,
        hijos: Vec::new(),
    }];
    let mut nuevo: HashMap<usize, usize> = HashMap::new();
    let mut foco = None;
    for i in &vivas {
        nuevo.insert(*i, elementos.len());
        let p = &mut piezas[*i];
        let dentro = std::mem::take(&mut p.dentro);
        let e = match &p.que {
            Que::Texto(t) => elemento_de_texto(p.caja, t),
            Que::Zona(z) => {
                if z.foco {
                    foco = Some(elementos.len());
                }
                elemento_de_zona(z, dentro)
            }
        };
        elementos.push(e);
    }
    // Padres e hijos.
    for i in &vivas {
        let yo = nuevo[i];
        let padre = piezas[*i]
            .padre
            .and_then(|p| nuevo.get(&p).copied())
            .unwrap_or(RAIZ);
        elementos[yo].padre = padre;
        elementos[padre].hijos.push(yo);
    }
    if let Some((dicho, vivo)) = cx.anuncio.as_ref().filter(|(t, _)| !t.trim().is_empty()) {
        let mut z = Zona::nueva(Papel::Aviso, marco)
            .clave("anuncio")
            .nombre(dicho.as_str())
            .vivo(*vivo);
        z.caja.y = (cx.alto - 1.0).max(0.0);
        z.caja.alto = 1.0;
        elementos.push(elemento_de_zona(&z, Vec::new()));
        let yo = elementos.len() - 1;
        elementos[RAIZ].hijos.push(yo);
    }
    // El orden de lectura.
    for i in 0..elementos.len() {
        if !elementos[i].papel.en_su_orden() {
            let mut hijos = std::mem::take(&mut elementos[i].hijos);
            en_orden_de_lectura(&mut hijos, &|h| elementos[h].caja, 12);
            elementos[i].hijos = hijos;
        }
    }
    let por_clave = poner_claves(&mut elementos);
    let foco = cx
        .navega
        .and_then(|k| por_clave.get(&k).copied())
        .or(foco)
        .filter(|f| *f != RAIZ);
    Arbol {
        elementos,
        por_clave,
        foco,
    }
}

fn elemento_de_texto(caja: Caja, t: &str) -> Elemento {
    let mut e = elemento_de_zona(&Zona::nueva(Papel::Texto, caja).nombre(t), Vec::new());
    e.punto = None;
    e
}

fn elemento_de_zona(z: &Zona, dentro: Vec<(Caja, String)>) -> Elemento {
    let secreta = z.papel == Papel::Clave;
    let nombre = match &z.nombre {
        Some(n) => limpio(n),
        // Lo pintado en una caja de clave son sus puntos: no es un nombre.
        None if secreta => String::new(),
        None => unir(dentro),
    };
    let quieta = z.quieto || z.papel.agrupa() || !z.papel.se_enfoca();
    Elemento {
        clave: z.clave.unwrap_or(CLAVE_RAIZ),
        papel: z.papel,
        nombre,
        valor: z.valor.clone().filter(|_| !secreta),
        ayuda: z.ayuda.as_deref().map(limpio),
        marcado: z.marcado,
        elegido: z.elegido,
        desactivado: z.desactivado,
        vivo: z.vivo,
        caja: z.caja,
        punto: (!quieta).then(|| z.punto.unwrap_or(z.caja.centro())),
        fuera: z.fuera,
        lugar: z.lugar,
        celda: z.celda,
        medidas: z.medidas,
        escrito: z.escrito.clone().filter(|_| !secreta).map(cuadrar),
        padre: RAIZ,
        hijos: Vec::new(),
    }
}

/// Las posiciones dentro del texto y en el borde de una letra.
fn cuadrar(mut e: Escrito) -> Escrito {
    let en = |i: usize| {
        let mut i = i.min(e.texto.len());
        while !e.texto.is_char_boundary(i) {
            i -= 1;
        }
        i
    };
    let (a, b) = (en(e.elegido.0), en(e.elegido.1));
    e.cursor = en(e.cursor);
    e.elegido = (a.min(b), a.max(b));
    e
}

/// La clave de cada uno: la que trae o, sin ella, la de su padre, su papel,
/// su nombre y cuantos iguales van antes. Nunca hay dos iguales.
fn poner_claves(elementos: &mut [Elemento]) -> HashMap<u64, usize> {
    let mut vistas = HashMap::with_capacity(elementos.len());
    vistas.insert(CLAVE_RAIZ, RAIZ);
    // De la raiz a las hojas: la clave de un hijo sale de la de su padre.
    let mut cola: Vec<usize> = elementos[RAIZ].hijos.iter().rev().copied().collect();
    while let Some(i) = cola.pop() {
        cola.extend(elementos[i].hijos.iter().rev().copied());
        let e = &elementos[i];
        let de_quien = elementos[e.padre].clave;
        let mut k = if e.clave != CLAVE_RAIZ {
            e.clave
        } else {
            crate::clave((de_quien, e.papel, e.nombre.as_str()))
        };
        let mut n = 0u32;
        while vistas.contains_key(&k) {
            n += 1;
            k = crate::clave((k, n));
        }
        elementos[i].clave = k;
        vistas.insert(k, i);
    }
    vistas
}

impl Arbol {
    /// Una ventana de la que todavia no se ha pintado nada.
    pub fn vacio(cx: &Contexto) -> Arbol {
        montar(&[], cx)
    }

    pub fn elementos(&self) -> &[Elemento] {
        &self.elementos
    }

    pub fn raiz(&self) -> &Elemento {
        &self.elementos[RAIZ]
    }

    pub fn indice(&self, clave: u64) -> Option<usize> {
        self.por_clave.get(&clave).copied()
    }

    pub fn de(&self, clave: u64) -> Option<&Elemento> {
        self.elementos.get(self.indice(clave)?)
    }

    /// El que tiene el foco.
    pub fn foco(&self) -> Option<&Elemento> {
        self.elementos.get(self.foco?)
    }

    fn vecino(&self, clave: u64, delante: bool) -> Option<&Elemento> {
        let i = self.indice(clave).filter(|i| *i != RAIZ)?;
        let hermanos = &self.elementos[self.elementos[i].padre].hijos;
        let n = hermanos.iter().position(|h| *h == i)?;
        let otro = if delante {
            n.checked_add(1)?
        } else {
            n.checked_sub(1)?
        };
        self.elementos.get(*hermanos.get(otro)?)
    }

    pub fn siguiente(&self, clave: u64) -> Option<&Elemento> {
        self.vecino(clave, true)
    }

    pub fn anterior(&self, clave: u64) -> Option<&Elemento> {
        self.vecino(clave, false)
    }

    pub fn padre(&self, clave: u64) -> Option<&Elemento> {
        let i = self.indice(clave).filter(|i| *i != RAIZ)?;
        self.elementos.get(self.elementos[i].padre)
    }

    pub fn primer_hijo(&self, clave: u64) -> Option<&Elemento> {
        self.elementos.get(*self.de(clave)?.hijos.first()?)
    }

    pub fn ultimo_hijo(&self, clave: u64) -> Option<&Elemento> {
        self.elementos.get(*self.de(clave)?.hijos.last()?)
    }

    /// El mas hondo que hay en ese punto de la ventana.
    pub fn en(&self, x: f32, y: f32) -> &Elemento {
        let mut yo = RAIZ;
        // Nunca mas vueltas que elementos.
        for _ in 0..self.elementos.len() {
            let dentro = self.elementos[yo].hijos.iter().copied().filter(|h| {
                let e = &self.elementos[*h];
                !e.fuera && e.caja.contiene(x, y)
            });
            // El mas pequeno: un boton encima de una foto.
            match dentro.min_by(|a, b| {
                area(&self.elementos[*a].caja).total_cmp(&area(&self.elementos[*b].caja))
            }) {
                Some(h) => yo = h,
                None => break,
            }
        }
        &self.elementos[yo]
    }

    /// La clave a la que se va con Tab desde `desde` (`None`: desde nada).
    /// Las filas de una lista cuentan como una sola parada, la elegida o la
    /// primera, para no pasar por mil mensajes.
    pub fn tab(&self, desde: Option<u64>, atras: bool) -> Option<u64> {
        let paradas = self.paradas();
        if paradas.is_empty() {
            return None;
        }
        let ahora = desde.and_then(|k| {
            paradas.iter().position(|p| *p == k).or_else(|| {
                // En medio de una lista: la parada de su lista.
                let padre = self.padre(k)?.clave;
                paradas
                    .iter()
                    .position(|p| self.padre(*p).is_some_and(|e| e.clave == padre))
            })
        });
        let n = paradas.len();
        let i = match (ahora, atras) {
            (None, false) => 0,
            (None, true) => n - 1,
            (Some(i), false) => (i + 1) % n,
            (Some(i), true) => (i + n - 1) % n,
        };
        Some(paradas[i])
    }

    /// La fila siguiente o la anterior de la lista donde se esta.
    pub fn flecha(&self, desde: u64, atras: bool) -> Option<u64> {
        let padre = self.padre(desde)?;
        if !matches!(padre.papel, Papel::Lista | Papel::Menu) {
            return None;
        }
        self.vecino(desde, !atras).map(|e| e.clave)
    }

    fn paradas(&self) -> Vec<u64> {
        let mut v = Vec::new();
        let mut pila = vec![RAIZ];
        while let Some(i) = pila.pop() {
            let e = &self.elementos[i];
            if e.papel == Papel::Lista {
                let filas: Vec<usize> = e
                    .hijos
                    .iter()
                    .copied()
                    .filter(|h| self.se_para_en(*h))
                    .collect();
                let una = filas
                    .iter()
                    .copied()
                    .find(|h| self.elementos[*h].elegido == Some(true))
                    .or_else(|| filas.iter().copied().find(|h| !self.elementos[*h].fuera));
                v.extend(una.map(|h| self.elementos[h].clave));
                continue;
            }
            if self.se_para_en(i) {
                v.push(e.clave);
            }
            pila.extend(e.hijos.iter().rev().copied());
        }
        v
    }

    fn se_para_en(&self, i: usize) -> bool {
        let e = &self.elementos[i];
        e.papel.se_enfoca() && !e.desactivado
    }

    /// El arbol en texto, sangrado: para las pruebas y para mirar.
    pub fn escrito(&self) -> String {
        let mut s = String::new();
        let mut pila = vec![(RAIZ, 0usize)];
        while let Some((i, hondo)) = pila.pop() {
            let e = &self.elementos[i];
            s.push_str(&"  ".repeat(hondo));
            s.push_str(&format!("{:?} «{}»", e.papel, e.nombre));
            if let Some(v) = &e.valor {
                s.push_str(&format!(" = «{v}»"));
            }
            for (si, que) in [
                (e.marcado == Some(true), "marcado"),
                (e.marcado == Some(false), "sin marcar"),
                (e.elegido == Some(true), "elegido"),
                (e.desactivado, "apagado"),
                (e.fuera, "fuera"),
                (self.foco == Some(i), "foco"),
            ] {
                if si {
                    s.push_str(&format!(" [{que}]"));
                }
            }
            s.push('\n');
            pila.extend(e.hijos.iter().rev().map(|h| (*h, hondo + 1)));
        }
        s
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn c(x: f32, y: f32, w: f32, h: f32) -> Caja {
        Caja::nueva(x, y, w, h)
    }

    fn texto(x: f32, y: f32, t: &str) -> Apunte {
        Apunte::Texto(c(x, y, 60.0, 14.0), t.into())
    }

    fn zona(z: Zona) -> Apunte {
        Apunte::Zona(Box::new(z))
    }

    fn abre(z: Zona) -> Apunte {
        Apunte::Abre(Box::new(z))
    }

    fn cx() -> Contexto {
        Contexto {
            titulo: "PinDesk".into(),
            ancho: 800.0,
            alto: 600.0,
            ..Default::default()
        }
    }

    fn arbol(v: &[Apunte]) -> Arbol {
        montar(&[v], &cx())
    }

    #[test]
    fn el_texto_pintado_encima_de_un_boton_es_su_nombre_y_no_se_lee_dos_veces() {
        let a = arbol(&[
            texto(110.0, 105.0, "Guardar"),
            zona(Zona::nueva(Papel::Boton, c(100.0, 100.0, 80.0, 24.0))),
            texto(10.0, 10.0, "Un titulo"),
        ]);
        assert_eq!(
            a.escrito(),
            "Ventana «PinDesk»\n  Texto «Un titulo»\n  Boton «Guardar»\n"
        );
        assert_eq!(a.elementos()[a.raiz().hijos[1]].punto, Some((140.0, 112.0)));
    }

    #[test]
    fn una_fila_se_llama_por_lo_que_lleva_y_sus_botones_son_suyos() {
        let a = arbol(&[
            abre(Zona::nueva(Papel::Lista, c(0.0, 0.0, 300.0, 200.0)).nombre("Chats")),
            zona(Zona::nueva(Papel::Fila, c(0.0, 0.0, 300.0, 60.0))),
            texto(200.0, 8.0, "10:32"),
            texto(50.0, 8.0, "Ana"),
            texto(50.0, 30.0, "Hola\n  que tal"),
            zona(Zona::nueva(Papel::Boton, c(270.0, 30.0, 20.0, 20.0)).nombre("Mas")),
            Apunte::Cierra,
        ]);
        assert_eq!(
            a.escrito(),
            "Ventana «PinDesk»\n  Lista «Chats»\n    Fila «Ana, 10:32, Hola que tal»\n      Boton «Mas»\n"
        );
    }

    #[test]
    fn lo_que_flota_encima_de_una_fila_de_otro_grupo_no_es_suyo() {
        let a = arbol(&[
            abre(Zona::nueva(Papel::Lista, c(0.0, 0.0, 300.0, 500.0)).nombre("Mensajes")),
            zona(
                Zona::nueva(Papel::Fila, c(0.0, 0.0, 300.0, 500.0))
                    .nombre("uno largo")
                    .clave("m"),
            ),
            Apunte::Cierra,
            zona(Zona::nueva(Papel::Boton, c(5.0, 5.0, 40.0, 40.0)).nombre("Volver")),
            zona(
                Zona::nueva(Papel::Boton, c(5.0, 300.0, 40.0, 40.0))
                    .nombre("Abrir")
                    .en("m"),
            ),
        ]);
        assert_eq!(
            a.escrito(),
            "Ventana «PinDesk»\n  Lista «Mensajes»\n    Fila «uno largo»\n      Boton «Abrir»\n  Boton «Volver»\n"
        );
        assert_eq!(a.en(10.0, 10.0).nombre, "Volver");
    }

    #[test]
    fn lo_que_tapa_un_panel_ya_no_se_lee_y_el_panel_si() {
        let a = arbol(&[
            texto(10.0, 100.0, "debajo"),
            zona(Zona::nueva(Papel::Boton, c(0.0, 90.0, 90.0, 40.0)).nombre("debajo")),
            texto(10.0, 10.0, "la barra"),
            abre(Zona::nueva(Papel::Grupo, c(0.0, 50.0, 800.0, 550.0)).nombre("Ajustes")),
            Apunte::Tapa(c(0.0, 50.0, 800.0, 550.0)),
            texto(10.0, 60.0, "encima"),
            Apunte::Cierra,
        ]);
        assert_eq!(
            a.escrito(),
            "Ventana «PinDesk»\n  Texto «la barra»\n  Grupo «Ajustes»\n    Texto «encima»\n"
        );
    }

    #[test]
    fn el_fondo_de_un_boton_encima_de_una_fila_no_se_la_lleva() {
        let a = arbol(&[
            zona(Zona::nueva(Papel::Fila, c(0.0, 0.0, 300.0, 200.0)).nombre("Una foto")),
            Apunte::Tapa(c(130.0, 80.0, 40.0, 40.0)),
            zona(Zona::nueva(Papel::Boton, c(130.0, 80.0, 40.0, 40.0)).nombre("Reproducir")),
        ]);
        assert_eq!(a.elementos().len(), 3);
    }

    #[test]
    fn con_un_cuadro_delante_solo_se_lee_el_cuadro() {
        let a = arbol(&[
            texto(10.0, 10.0, "la conversacion"),
            Apunte::Modal,
            abre(Zona::nueva(Papel::Dialogo, c(200.0, 200.0, 300.0, 200.0)).nombre("¿Borrar?")),
            texto(210.0, 240.0, "No se puede deshacer"),
            zona(Zona::nueva(Papel::Boton, c(210.0, 300.0, 80.0, 30.0)).nombre("Borrar")),
            Apunte::Cierra,
        ]);
        assert_eq!(
            a.escrito(),
            "Ventana «PinDesk»\n  Dialogo «¿Borrar?»\n    Texto «No se puede deshacer»\n    Boton «Borrar»\n"
        );
    }

    #[test]
    fn una_clave_nunca_lleva_lo_escrito() {
        let a = arbol(&[
            zona(
                Zona::nueva(Papel::Clave, c(0.0, 0.0, 200.0, 30.0))
                    .nombre("Clave de Claude")
                    .valor("sk-secreta")
                    .escrito("sk-secreta", 3, (0, 3)),
            ),
            texto(10.0, 8.0, "••••••"),
        ]);
        let e = &a.elementos()[1];
        assert_eq!((e.valor.as_ref(), e.escrito.as_ref()), (None, None));
        assert!(!format!("{a:?}").contains("secreta"));
        assert!(!a.escrito().contains('•'));
        // Y sin nombre, sus puntos tampoco lo son.
        let a = arbol(&[
            zona(Zona::nueva(Papel::Clave, c(0.0, 0.0, 200.0, 30.0))),
            texto(10.0, 8.0, "••••••"),
        ]);
        assert_eq!(a.elementos()[1].nombre, "");
    }

    #[test]
    fn se_lee_por_bandas_y_columnas() {
        // Una barra arriba; debajo, una columna alta a la izquierda y tres
        // cosas a la derecha.
        let a = arbol(&[
            texto(400.0, 300.0, "derecha 2"),
            texto(400.0, 100.0, "derecha 1"),
            texto(10.0, 500.0, "izquierda 2"),
            texto(10.0, 100.0, "izquierda 1"),
            texto(700.0, 5.0, "barra 2"),
            texto(10.0, 5.0, "barra 1"),
        ]);
        // Los textos sueltos van por renglones...
        let nombres = |a: &Arbol| {
            a.raiz()
                .hijos
                .iter()
                .map(|h| a.elementos()[*h].nombre.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(nombres(&a)[..2], ["barra 1", "barra 2"]);
        // ...y con sus grupos, cada columna entera.
        let grupo =
            |x: f32, n: &str| abre(Zona::nueva(Papel::Grupo, c(x, 50.0, 390.0, 500.0)).nombre(n));
        let a = arbol(&[
            grupo(400.0, "chat"),
            texto(400.0, 100.0, "mensaje"),
            Apunte::Cierra,
            grupo(0.0, "lista"),
            texto(10.0, 100.0, "fila"),
            Apunte::Cierra,
            texto(10.0, 5.0, "barra"),
        ]);
        assert_eq!(nombres(&a), ["barra", "lista", "chat"]);
    }

    #[test]
    fn las_claves_no_se_repiten_y_son_las_mismas_en_el_siguiente_fotograma() {
        let v = [
            zona(Zona::nueva(Papel::Boton, c(0.0, 0.0, 30.0, 20.0)).nombre("Abrir")),
            zona(Zona::nueva(Papel::Boton, c(50.0, 0.0, 30.0, 20.0)).nombre("Abrir")),
            zona(
                Zona::nueva(Papel::Boton, c(90.0, 0.0, 30.0, 20.0))
                    .nombre("x")
                    .clave(7u32),
            ),
            zona(
                Zona::nueva(Papel::Boton, c(130.0, 0.0, 30.0, 20.0))
                    .nombre("x")
                    .clave(7u32),
            ),
        ];
        let (a, b) = (arbol(&v), arbol(&v));
        let k: Vec<u64> = a.elementos().iter().map(|e| e.clave).collect();
        let unicas: std::collections::HashSet<_> = k.iter().collect();
        assert_eq!(unicas.len(), 5);
        assert_eq!(k, b.elementos().iter().map(|e| e.clave).collect::<Vec<_>>());
        assert!(a.de(crate::clave(7u32)).is_some());
    }

    #[test]
    fn se_navega_entre_hermanos_y_bajo_un_punto() {
        let a = arbol(&[
            zona(Zona::nueva(Papel::Fila, c(0.0, 0.0, 300.0, 200.0)).nombre("fila")),
            zona(Zona::nueva(Papel::Boton, c(10.0, 10.0, 40.0, 40.0)).nombre("uno")),
            zona(Zona::nueva(Papel::Boton, c(60.0, 10.0, 40.0, 40.0)).nombre("dos")),
        ]);
        let uno = a.en(20.0, 20.0);
        assert_eq!(uno.nombre, "uno");
        let dos = a.siguiente(uno.clave).unwrap();
        assert_eq!(dos.nombre, "dos");
        assert!(a.siguiente(dos.clave).is_none());
        assert_eq!(a.anterior(dos.clave).unwrap().nombre, "uno");
        assert_eq!(a.padre(dos.clave).unwrap().nombre, "fila");
        assert_eq!(a.en(200.0, 150.0).nombre, "fila");
        assert_eq!(a.en(790.0, 590.0).papel, Papel::Ventana);
        assert!(a.padre(CLAVE_RAIZ).is_none() && a.siguiente(CLAVE_RAIZ).is_none());
        assert!(a.de(12345).is_none());
    }

    #[test]
    fn tab_da_la_vuelta_y_una_lista_es_una_sola_parada() {
        let fila = |y: f32, n: &str, elegida: bool| {
            zona(
                Zona::nueva(Papel::Fila, c(0.0, y, 100.0, 20.0))
                    .nombre(n)
                    .elegido(elegida),
            )
        };
        let a = arbol(&[
            zona(Zona::nueva(Papel::Cuadro, c(0.0, 0.0, 100.0, 20.0)).nombre("Buscar")),
            abre(Zona::nueva(Papel::Lista, c(0.0, 30.0, 100.0, 80.0)).nombre("Chats")),
            fila(30.0, "a", false),
            fila(50.0, "b", true),
            fila(70.0, "c", false),
            Apunte::Cierra,
            zona(
                Zona::nueva(Papel::Boton, c(0.0, 120.0, 100.0, 20.0))
                    .nombre("Apagado")
                    .desactivado(true),
            ),
            zona(Zona::nueva(Papel::Boton, c(0.0, 150.0, 100.0, 20.0)).nombre("Enviar")),
        ]);
        let n = |k: Option<u64>| a.de(k.unwrap()).unwrap().nombre.clone();
        let buscar = a.tab(None, false);
        assert_eq!(n(buscar), "Buscar");
        let b = a.tab(buscar, false);
        assert_eq!(n(b), "b");
        let c_ = a.flecha(b.unwrap(), false);
        assert_eq!(n(c_), "c");
        assert_eq!(a.flecha(c_.unwrap(), false), None);
        // Desde «c», Tab sale de la lista.
        assert_eq!(n(a.tab(c_, false)), "Enviar");
        assert_eq!(a.tab(a.tab(c_, false), false), buscar);
        assert_eq!(n(a.tab(buscar, true)), "Enviar");
        assert_eq!(a.flecha(buscar.unwrap(), false), None);
    }

    #[test]
    fn el_foco_es_el_ultimo_que_lo_dice_y_el_teclado_manda() {
        let v = [
            zona(
                Zona::nueva(Papel::Cuadro, c(0.0, 0.0, 100.0, 20.0))
                    .nombre("debajo")
                    .foco(true),
            ),
            zona(
                Zona::nueva(Papel::EntradaDeMenu, c(0.0, 50.0, 100.0, 20.0))
                    .nombre("encima")
                    .foco(true)
                    .clave("m"),
            ),
        ];
        assert_eq!(arbol(&v).foco().unwrap().nombre, "encima");
        let k = arbol(&v).elementos()[1].clave;
        let a = montar(
            &[&v],
            &Contexto {
                navega: Some(k),
                ..cx()
            },
        );
        assert_eq!(a.foco().unwrap().clave, k);
        let a = montar(
            &[&v],
            &Contexto {
                navega: Some(99),
                ..cx()
            },
        );
        assert_eq!(a.foco().unwrap().nombre, "encima");
    }

    #[test]
    fn un_padre_en_circulo_no_cuelga() {
        let a = arbol(&[
            abre(
                Zona::nueva(Papel::Grupo, c(0.0, 0.0, 10.0, 10.0))
                    .clave("a")
                    .en("b"),
            ),
            Apunte::Cierra,
            abre(
                Zona::nueva(Papel::Grupo, c(0.0, 0.0, 10.0, 10.0))
                    .clave("b")
                    .en("a"),
            ),
            Apunte::Cierra,
            texto(0.0, 100.0, "sigue"),
        ]);
        assert_eq!(a.elementos().len(), 2);
    }

    #[test]
    fn el_anuncio_y_lo_escrito_cuadran() {
        let a = montar(
            &[&[zona(
                Zona::nueva(Papel::Cuadro, c(0.0, 0.0, 100.0, 20.0)).escrito("añil", 2, (900, 1)),
            )]],
            &Contexto {
                anuncio: Some(("Ana: hola".into(), Vivo::Cortes)),
                ..cx()
            },
        );
        let e = a.elementos()[1].escrito.clone().unwrap();
        assert_eq!((e.cursor, e.elegido), (1, (1, 5)));
        assert_eq!(a.de(crate::clave("anuncio")).unwrap().nombre, "Ana: hola");
    }
}
