//! **Las páginas abiertas del navegador** (Android `Burbujas`), sin
//! ventanas: abrir, cerrar, cambiar y **cuáles se duermen**.
//!
//! Solo la de delante trabaja. Las de fondo se suspenden (sin temporizadores
//! ni pintar, con la memoria baja) y, pasadas [`SUSPENDIDAS`], la que lleva
//! más sin verse se cierra por dentro: se queda su pestaña y al volver se
//! carga otra vez. No se duerme la que suena, la que usa el micrófono ni la
//! del agente mientras trabaja; y no se descarga la que tiene algo escrito
//! sin mandar.

/// Las de fondo que se dejan suspendidas (y no descargadas).
pub const SUSPENDIDAS: usize = 4;

/// Lo que se sabe de una página para decidir si se duerme.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pagina {
    pub id: u64,
    /// El turno en que se vio por última vez (cuanto más alto, más
    /// reciente).
    pub vista: u64,
    /// Tiene su navegador en marcha (o suspendido).
    pub cargada: bool,
    /// Suena, usa el micrófono o la lleva el agente.
    pub ocupada: bool,
    /// Con algo escrito sin mandar (un formulario a medias).
    pub con_escrito: bool,
}

/// En qué queda una página.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Estado {
    Despierta,
    Suspendida,
    Descargada,
}

/// **La lista, en el orden de la cinta**, y la de delante.
#[derive(Debug, Clone, Default)]
pub struct Paginas {
    lista: Vec<Pagina>,
    actual: u64,
    siguiente: u64,
    turno: u64,
}

impl Paginas {
    pub fn lista(&self) -> &[Pagina] {
        &self.lista
    }

    pub fn actual(&self) -> u64 {
        self.actual
    }

    pub fn de(&mut self, id: u64) -> Option<&mut Pagina> {
        self.lista.iter_mut().find(|p| p.id == id)
    }

    fn sitio(&self, id: u64) -> Option<usize> {
        self.lista.iter().position(|p| p.id == id)
    }

    /// **Una nueva**, al lado de la de delante, y se pone delante.
    pub fn nueva(&mut self) -> u64 {
        self.siguiente += 1;
        let id = self.siguiente;
        let i = self.sitio(self.actual).map_or(self.lista.len(), |i| i + 1);
        self.lista.insert(
            i,
            Pagina {
                id,
                ..Pagina::default()
            },
        );
        self.poner(id);
        id
    }

    /// Pone `id` delante.
    pub fn poner(&mut self, id: u64) -> bool {
        self.turno += 1;
        let turno = self.turno;
        let Some(p) = self.de(id) else { return false };
        p.vista = turno;
        self.actual = id;
        true
    }

    /// **Cierra** `id`; si era la de delante, pasa la de su derecha (o la de
    /// la izquierda). `false` si ya no queda ninguna.
    pub fn cerrar(&mut self, id: u64) -> bool {
        if let Some(i) = self.sitio(id) {
            self.lista.remove(i);
            let otra = self.lista.get(i).or(self.lista.last()).map(|p| p.id);
            if id == self.actual
                && let Some(otra) = otra
            {
                self.poner(otra);
            }
        }
        !self.lista.is_empty()
    }

    /// La de `paso` puestos más allá, dando la vuelta (Ctrl+Tab).
    pub fn vecina(&self, paso: i32) -> u64 {
        let n = self.lista.len() as i64;
        let Some(i) = self.sitio(self.actual) else {
            return self.actual;
        };
        self.lista[(i as i64 + i64::from(paso)).rem_euclid(n) as usize].id
    }

    /// La número `n` (Ctrl+1…8); 9 es la última.
    pub fn numero(&self, n: u32) -> Option<u64> {
        if n == 9 {
            self.lista.last().map(|p| p.id)
        } else {
            self.lista.get((n as usize).checked_sub(1)?).map(|p| p.id)
        }
    }

    /// **En qué tiene que quedar cada página cargada.**
    pub fn reparto(&self) -> Vec<(u64, Estado)> {
        let mut fondo: Vec<&Pagina> = self
            .lista
            .iter()
            .filter(|p| p.cargada && p.id != self.actual && !p.ocupada)
            .collect();
        fondo.sort_by_key(|p| std::cmp::Reverse(p.vista));
        self.lista
            .iter()
            .filter(|p| p.cargada)
            .map(|p| {
                let e = match fondo.iter().position(|q| q.id == p.id) {
                    None => Estado::Despierta,
                    Some(i) if i >= SUSPENDIDAS && !p.con_escrito => Estado::Descargada,
                    Some(_) => Estado::Suspendida,
                };
                (p.id, e)
            })
            .collect()
    }
}

/// **¿Hay algo escrito sin mandar?** Se pregunta al dejar una página: así no
/// se descarga una con un formulario a medias. Devuelve `true` o `false`.
pub const GUION_ESCRITO: &str = r#"(function(){try{
for(const e of document.querySelectorAll('input,textarea,[contenteditable=""],[contenteditable=true]')){
if(e.isContentEditable){if((e.textContent||'').trim())return true;continue;}
if(e.tagName==='TEXTAREA'){if(e.value!==e.defaultValue)return true;continue;}
if(/^(hidden|submit|button|image|reset)$/.test(e.type))continue;
if(/^(checkbox|radio)$/.test(e.type)){if(e.checked!==e.defaultChecked)return true;}
else if(e.value!==e.defaultValue)return true;}
return false;}catch(_){return true;}})()"#;

#[cfg(test)]
mod pruebas {
    use super::*;

    fn con(n: usize) -> Paginas {
        let mut p = Paginas::default();
        for _ in 0..n {
            let id = p.nueva();
            p.de(id).unwrap().cargada = true;
        }
        p
    }

    fn orden(p: &Paginas) -> Vec<u64> {
        p.lista().iter().map(|x| x.id).collect()
    }

    #[test]
    fn se_abren_al_lado_y_se_cierran_hacia_la_vecina() {
        let mut p = con(3);
        assert_eq!((orden(&p), p.actual()), (vec![1, 2, 3], 3));
        p.poner(1);
        assert_eq!(p.nueva(), 4);
        assert_eq!(orden(&p), [1, 4, 2, 3]);
        assert!(p.cerrar(4));
        assert_eq!(p.actual(), 2);
        // Cerrar una de fondo no cambia la de delante.
        assert!(p.cerrar(1));
        assert_eq!(p.actual(), 2);
        p.poner(3);
        assert!(p.cerrar(3));
        assert_eq!(p.actual(), 2);
        assert!(!p.cerrar(2));
        assert!(!p.poner(99));
    }

    #[test]
    fn ctrl_tab_da_la_vuelta_y_ctrl_9_es_la_ultima() {
        let mut p = con(3);
        assert_eq!((p.vecina(1), p.vecina(-1)), (1, 2));
        p.poner(1);
        assert_eq!(p.vecina(-1), 3);
        assert_eq!(
            (p.numero(2), p.numero(9), p.numero(7)),
            (Some(2), Some(3), None)
        );
        assert_eq!(p.numero(0), None);
        assert_eq!(con(1).vecina(1), 1);
        assert_eq!(Paginas::default().vecina(1), 0);
    }

    #[test]
    fn las_de_fondo_se_duermen_y_las_mas_viejas_se_descargan() {
        let mut p = con(7);
        let e = |p: &Paginas, id| p.reparto().into_iter().find(|x| x.0 == id).map(|x| x.1);
        assert_eq!(e(&p, 7), Some(Estado::Despierta));
        assert_eq!(e(&p, 6), Some(Estado::Suspendida));
        assert_eq!(e(&p, 3), Some(Estado::Suspendida));
        assert_eq!(e(&p, 2), Some(Estado::Descargada));
        // Con un formulario a medias no se descarga; sonando, ni se duerme.
        p.de(2).unwrap().con_escrito = true;
        assert_eq!(e(&p, 2), Some(Estado::Suspendida));
        p.de(1).unwrap().ocupada = true;
        assert_eq!(e(&p, 1), Some(Estado::Despierta));
        // La que se acaba de ver es de las recientes.
        p.poner(3);
        p.poner(7);
        assert_eq!(e(&p, 3), Some(Estado::Suspendida));
        // Las ya descargadas no cuentan.
        p.de(6).unwrap().cargada = false;
        assert_eq!(e(&p, 6), None);
    }
}
