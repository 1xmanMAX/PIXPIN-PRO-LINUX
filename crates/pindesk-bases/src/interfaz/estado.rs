//! **El estado de la pantalla de una coleccion** (`EstadoDeBase.kt`, PT5,
//! §13.2): todo lo que la pantalla ensena y todo lo que hace, fuera del
//! pintado. La pantalla solo lee sus datos y llama a sus funciones; asi se
//! prueba sin pintar y cada vista (PT6) recibe lo mismo.
//!
//! - Lee del [`RepositorioDeBases`] (el doble en memoria de PT1 hoy; el
//!   almacen de PT2 manana) y escucha sus cambios **de esta base**
//!   ([`EstadoDeBase::escuchar`]).
//! - Consulta con el [`MotorDeConsultas`] que se le de (el sencillo de PT1;
//!   el de PT3 cuando exista): la vista puesta, con la busqueda de la
//!   coleccion combinada con Y (§6.4) y nunca guardada en la vista.
//! - **Deshacer y rehacer** (§11.1): cada escritura pasa por
//!   [`EstadoDeBase::aplicar`] y su inversa va a la pila (100 pasos; un lote
//!   cuenta como uno). Deshacer es una escritura nueva.
//!
//! En Android las funciones son `suspend`; aqui el repositorio es sincrono.
//! En pantalla esto es una «Coleccion» (decision 2); en el codigo, `Base`.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use crate::botones;
use crate::consultas::{Consulta, MotorDeConsultas, MotorDeConsultasColumnar, ResultadoConsulta};
use crate::conversion::{self, ContextoDeConversion, ConversionDeColumna};
use crate::formateador::Formateador;
use crate::formulas::{Ahora, Contexto, MotorDeFormulas, TipoDato};
use crate::interfaz::enlaces::titulo_de_fila;
use crate::interfaz::enlazada::valores_del_filtro;
use crate::interfaz::fuera::{Fuera, Llego};
use crate::interfaz::relacionadas::{Relacionadas, conservar, conservar_filas};
use crate::interfaz::renombrar;
use crate::interfaz::valores::ValoresDeFila;
use crate::modelo::*;
use crate::orden;
use crate::plantillas::fila::{ContextoDePlantilla, persona_de};
use crate::repositorio::{ALFABETO_IDS, Azar, InstantaneaFilas, RepositorioDeBases};
use crate::servicios::*;

/// El repositorio que comparten la Mesa y las pantallas de coleccion.
pub type RepoCompartido = Rc<RefCell<dyn RepositorioDeBases>>;

/// Lo que se acaba de hacer, para el aviso «Hecho · Deshacer» (§11.1);
/// `n` filas afectadas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hecho {
    pub accion: Accion,
    pub n: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accion {
    Borradas,
    Duplicadas,
    Editadas,
    VistaBorrada,
    Convertida,
    /// Lo que hizo un boton.
    Boton,
}

/// Lo que paso al pulsar un boton ([`EstadoDeBase::pulsar_boton`]).
#[derive(Clone, Debug, PartialEq)]
pub enum Pulsado {
    /// Nada que hacer: no esta la fila o el boton, o era un doble clic.
    Nada,
    /// No se puede, y no se ha escrito nada.
    NoSePuede(botones::NoSePuede),
    /// Hay que preguntar antes; con el titulo de su fila.
    Preguntar { boton: String, titulo: String },
    /// Hecho; quedan por abrir estos enlaces.
    Hecho(Vec<String>),
    /// Estaba bien, pero no se pudo escribir ([`EstadoDeBase::error`]).
    Fallo,
}

/// Lo que paso con un deshacer (o rehacer) que no se podia dar tal cual.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasoPerdido {
    /// No se puede: lo que tocaba ya no esta. Pedirlo otra vez lo salta.
    Avisado,
    /// Se han dejado atras estos, que no se podian dar.
    Saltados(usize),
    /// Se hizo menos lo de las filas que ya no estan.
    EnParte,
}

pub struct EstadoDeBase {
    pub id: IdBase,
    repo: RepoCompartido,
    motor: Arc<dyn MotorDeConsultas>,
    /// Si las consultas largas van en otro hilo ([`Self::con_hilos`]).
    hilos: bool,
    /// La consulta en marcha; [`Self::recoger`] la trae.
    pendiente: Option<Fuera<ResultadoConsulta>>,
    /// La vista y la busqueda de las que es `resultado`.
    resultado_de: Option<(Vista, Option<String>)>,
    /// La fila desde cuya pagina se mira la base («Ver todas» de una vista
    /// enlazada): la `EstaFila` de los filtros y de los valores nuevos.
    esta_fila: Option<IdFila>,
    /// Las filas que han cambiado de id, hasta que la pantalla las siga.
    renombradas: Vec<(IdFila, IdFila)>,
    perdido: Option<PasoPerdido>,
    /// Ya se dijo que el de arriba de esa pila (deshacer, o rehacer) no se
    /// puede dar.
    avisado: Option<bool>,
    /// «Ahora» de las fechas relativas: en las pruebas, una hora fija.
    ahora: Box<dyn Fn() -> Ahora>,
    /// Quien soy (`ap:<aparato>`…): para «soy yo» y los permisos.
    yo: BTreeSet<String>,
    pub formateador: Formateador,
    azar: Azar,
    /// El reloj de las marcas de borrado (ms).
    reloj: Box<dyn Fn() -> i64>,

    base: Option<Arc<Base>>,
    filas: Arc<InstantaneaFilas>,
    /// Las otras bases de sus relaciones y de lo que calcula.
    relacionadas: Arc<Relacionadas>,
    /// Las que hacen falta para la propiedad que se esta editando, que aun
    /// no esta en la base ([`EstadoDeBase::preparar_edicion`]).
    de_la_edicion: Arc<Relacionadas>,
    resultado: ResultadoConsulta,
    id_vista: Option<IdVista>,
    busqueda: Option<String>,
    seleccion: BTreeSet<IdFila>,
    seleccionando: bool,
    error: Option<ErrorDeBase>,
    hecho: Option<Hecho>,
    cargada: bool,
    pila_deshacer: VecDeque<Operacion>,
    pila_rehacer: VecDeque<Operacion>,
    freno: botones::Freno,
}

impl EstadoDeBase {
    pub const PASOS: usize = 100;
    pub const ETIQUETA_DUPLICAR: &'static str = "duplicar";
    pub const ETIQUETA_LOTE: &'static str = "lote";
    pub const ETIQUETA_CONVERTIR: &'static str = "convertir";
    pub const ETIQUETA_PROPIEDAD: &'static str = "propiedad";
    pub const ETIQUETA_MOVER: &'static str = "mover";
    pub const DEMASIADAS_OPCIONES: &'static str = "opciones";
    /// Con tantas filas (con las de las bases que mira), la consulta va en
    /// otro hilo (`FILAS_EN_SEGUNDO_PLANO` de Android).
    pub const FILAS_EN_OTRO_HILO: usize = 2_000;
    /// Lo que se le espera aqui mismo: casi siempre llega, y no parpadea.
    const ESPERA: Duration = Duration::from_millis(25);

    /// Un estado sin cargar (llama a [`EstadoDeBase::recargar`]).
    pub fn new(id: IdBase, repo: RepoCompartido, ahora: Box<dyn Fn() -> Ahora>) -> EstadoDeBase {
        EstadoDeBase {
            filas: Arc::new(InstantaneaFilas::vacia(id.clone())),
            relacionadas: Arc::default(),
            de_la_edicion: Arc::default(),
            id,
            repo,
            motor: Arc::new(MotorDeConsultasColumnar::default()),
            hilos: false,
            pendiente: None,
            resultado_de: None,
            esta_fila: None,
            renombradas: Vec::new(),
            perdido: None,
            avisado: None,
            ahora,
            yo: BTreeSet::new(),
            formateador: Formateador::default(),
            azar: Azar::new(semilla_del_reloj()),
            reloj: Box::new(reloj_del_sistema),
            base: None,
            resultado: ResultadoConsulta::vacio(),
            id_vista: None,
            busqueda: None,
            seleccion: BTreeSet::new(),
            seleccionando: false,
            error: None,
            hecho: None,
            cargada: false,
            pila_deshacer: VecDeque::new(),
            pila_rehacer: VecDeque::new(),
            freno: botones::Freno::default(),
        }
    }

    pub fn con_yo(mut self, yo: BTreeSet<String>) -> Self {
        self.yo = yo;
        self
    }
    pub fn con_azar(mut self, semilla: u64) -> Self {
        self.azar = Azar::new(semilla);
        self
    }
    pub fn con_reloj(mut self, reloj: Box<dyn Fn() -> i64>) -> Self {
        self.reloj = reloj;
        self
    }
    pub fn con_motor(mut self, motor: Box<dyn MotorDeConsultas>) -> Self {
        self.motor = motor.into();
        self
    }
    /// **Las consultas largas, en otro hilo**: quien lo pide mira de vez en
    /// cuando [`Self::recoger`] mientras [`Self::calculando`]. Sin pedirlo,
    /// todo se hace al momento.
    pub fn con_hilos(mut self) -> Self {
        self.hilos = true;
        self
    }
    /// Mirada desde la pagina de `fila`.
    pub fn con_esta_fila(mut self, fila: Option<IdFila>) -> Self {
        self.esta_fila = fila;
        self
    }
    pub fn con_formateador(mut self, f: Formateador) -> Self {
        self.formateador = f;
        self
    }

    // ─────────────────────────────── Lo que se lee ───────────────────────────────

    pub fn base(&self) -> Option<&Base> {
        self.base.as_deref()
    }
    pub fn filas(&self) -> &InstantaneaFilas {
        &self.filas
    }
    /// El de la vista puesta. Mientras [`Self::calculando`], el de antes (si
    /// es de la misma vista y busqueda) o ninguno.
    pub fn resultado(&self) -> &ResultadoConsulta {
        &self.resultado
    }
    /// Si falta por llegar el resultado de lo que hay puesto.
    pub fn calculando(&self) -> bool {
        self.pendiente.is_some()
    }
    pub fn busqueda(&self) -> Option<&str> {
        self.busqueda.as_deref()
    }
    pub fn seleccion(&self) -> &BTreeSet<IdFila> {
        &self.seleccion
    }
    /// En modo seleccion. Sigue puesto con 0 elegidas hasta que se cancela.
    pub fn seleccionando(&self) -> bool {
        self.seleccionando
    }
    /// El ultimo error de una escritura, para el aviso.
    pub fn error(&self) -> Option<&ErrorDeBase> {
        self.error.as_ref()
    }
    pub fn hecho(&self) -> Option<Hecho> {
        self.hecho
    }
    /// Lo que hay que decir del ultimo deshacer o rehacer, si no fue tal cual.
    pub fn tomar_perdido(&mut self) -> Option<PasoPerdido> {
        self.perdido.take()
    }
    /// Las filas que han cambiado de id desde la ultima vez (el de antes y
    /// el de ahora). La seleccion y lo que se deshace ya van con el nuevo.
    pub fn tomar_renombradas(&mut self) -> Vec<(IdFila, IdFila)> {
        std::mem::take(&mut self.renombradas)
    }
    pub fn cargada(&self) -> bool {
        self.cargada
    }
    pub fn puede_deshacer(&self) -> bool {
        !self.pila_deshacer.is_empty()
    }
    pub fn puede_rehacer(&self) -> bool {
        !self.pila_rehacer.is_empty()
    }
    pub fn repo(&self) -> &RepoCompartido {
        &self.repo
    }

    /// La vista elegida (si se borra o aun no hay, la primera viva).
    pub fn vista(&self) -> Option<&Vista> {
        let b = self.base.as_ref()?;
        let vivas = b.vistas_vivas();
        vivas
            .iter()
            .find(|v| Some(&v.id) == self.id_vista.as_ref())
            .or(vivas.first())
            .copied()
    }

    pub fn solo_lectura(&self) -> bool {
        self.base
            .as_ref()
            .is_none_or(|b| b.formato_futuro() || !b.puede_editar(&self.yo))
    }

    /// Recarga si algun cambio es de esta base o de las que lee (sus
    /// relaciones, formulas y rollups). Devuelve si recargo.
    pub fn escuchar(&mut self, cambios: &[CambioEnBase]) -> bool {
        if cambios
            .iter()
            .any(|c| c.base == self.id || self.relacionadas.mira(&c.base))
        {
            self.recargar();
            true
        } else {
            false
        }
    }

    pub fn recargar(&mut self) {
        {
            let r = self.repo.borrow();
            self.base = r.base(&self.id).map(|b| match &self.base {
                Some(antes) => conservar(antes, b),
                None => Arc::new(b),
            });
            self.filas = conservar_filas(&self.filas, r.filas(&self.id));
            self.relacionadas = Arc::new(match &self.base {
                Some(b) => Relacionadas::leer(&*r, b, &self.relacionadas),
                None => Relacionadas::default(),
            });
        }
        self.seguir_renombradas();
        if let Some(b) = &self.base {
            let vivas = b.vistas_vivas();
            if !vivas.iter().any(|v| Some(&v.id) == self.id_vista.as_ref()) {
                self.id_vista = vivas.first().map(|v| v.id.clone());
            }
        }
        let filas = &self.filas;
        self.seleccion.retain(|f| filas.fila(f).is_some());
        self.recalcular();
        self.cargada = true;
    }

    pub fn contexto(&self) -> Contexto {
        let mut c = self
            .relacionadas
            .contexto((self.ahora)(), self.base.as_ref(), &self.filas);
        c.yo = self.yo.clone();
        c.esta_fila = self.esta_fila.clone();
        c
    }

    /// Una tarea que pasa a llamarse por su marcador sigue elegida, y lo que
    /// se hizo con ella se sigue pudiendo deshacer.
    fn seguir_renombradas(&mut self) {
        let nuevas = self.repo.borrow().tomar_renombradas(&self.id);
        for (de, a) in &nuevas {
            if self.seleccion.remove(de) {
                self.seleccion.insert(a.clone());
            }
            for op in self
                .pila_deshacer
                .iter_mut()
                .chain(self.pila_rehacer.iter_mut())
            {
                renombrar::en_operacion(op, &self.id, de, a);
            }
        }
        self.renombradas.extend(nuevas);
    }

    /// **Lo que fija el filtro de una vista prestada** en una fila nueva
    /// (`crearConPlantilla` de Android): asi aparece en la vista que la crea.
    pub fn relleno(&self) -> BTreeMap<IdProp, Valor> {
        let (Some(b), Some(v), Some(_)) = (self.base(), self.vista(), &self.esta_fila) else {
            return BTreeMap::new();
        };
        valores_del_filtro(
            b,
            v.filtro.as_ref(),
            self.esta_fila.as_ref(),
            persona_de(&self.yo).as_ref(),
            (self.ahora)().fecha,
        )
    }

    pub fn esta_fila(&self) -> Option<&IdFila> {
        self.esta_fila.as_ref()
    }

    pub fn relacionadas(&self) -> &Relacionadas {
        &self.relacionadas
    }

    /// Lo que vale cada celda, tambien lo calculado con datos de otras bases.
    /// `motor`: el mismo de las consultas, que recuerda lo ya calculado.
    pub fn valores(
        &self,
        motor: Arc<MotorDeFormulas>,
        desfase_ms: i64,
    ) -> Option<ValoresDeFila<'_>> {
        let ctx = self.contexto();
        let hoy = ctx.ahora.fecha;
        Some(
            ValoresDeFila::new(
                self.base()?,
                &self.filas,
                &self.formateador,
                hoy,
                desfase_ms,
            )
            .con_formulas(motor, ctx)
            .con_relacionadas(&self.relacionadas),
        )
    }

    /// La base como quedaria con `editada` guardada.
    fn con_editada(&self, editada: &Propiedad) -> Option<Base> {
        let mut b = self.base()?.clone();
        match b.propiedades.iter_mut().find(|p| p.id == editada.id) {
            Some(p) => *p = editada.clone(),
            None => b.propiedades.push(editada.clone()),
        }
        Some(b)
    }

    /// Lee las bases que hacen falta para comprobar `editada`: una vez al
    /// abrir su editor (o al cambiar a que base apunta), no con cada letra.
    pub fn preparar_edicion(&mut self, editada: &Propiedad) {
        if let Some(b) = self.con_editada(editada) {
            let r = Relacionadas::leer(&*self.repo.borrow(), &b, &self.relacionadas);
            self.de_la_edicion = Arc::new(r);
        }
    }

    /// Las bases leidas para el editor.
    pub fn de_la_edicion(&self) -> &Relacionadas {
        &self.de_la_edicion
    }

    /// **Lo que dice el compilador de una FORMULA o un RESUMEN** sin guardar:
    /// el tipo de su resultado, si se sabe, o su primer error (una propiedad
    /// que no existe, un ciclo…).
    pub fn comprobar(
        &self,
        motor: &MotorDeFormulas,
        editada: &Propiedad,
    ) -> Result<Option<TipoDato>, ErrorDeFormula> {
        let Some(b) = self.con_editada(editada).map(Arc::new) else {
            return Ok(None);
        };
        let ctx = self
            .de_la_edicion
            .contexto((self.ahora)(), Some(&b), &self.filas);
        let f = motor.compilar_propiedad_en(&editada.id, &b.propiedades, &ctx);
        match f.errores.first() {
            Some(e) => Err(e.clone()),
            None => Ok(f.tipo),
        }
    }

    fn recalcular(&mut self) {
        // Lo que estuviera en marcha era de antes: se corta y no llega.
        self.pendiente = None;
        let (Some(b), Some(v)) = (self.base.as_ref(), self.vista()) else {
            self.resultado = ResultadoConsulta::vacio();
            self.resultado_de = None;
            return;
        };
        let c = Consulta {
            base: (**b).clone(),
            vista: v.clone(),
            filtro_extra: None,
            busqueda: self.busqueda.clone().filter(|t| !t.trim().is_empty()),
        };
        let ctx = self.contexto();
        let de = (c.vista.clone(), c.busqueda.clone());
        let fuera = (self.hilos && self.es_larga()).then(|| {
            let (motor, filas) = (self.motor.clone(), self.filas.clone());
            let (c, ctx) = (c.clone(), ctx.clone());
            Fuera::lanzar(move |corte| motor.ejecutar_si_sigue(&c, &filas, &ctx, corte))
        });
        match fuera.flatten().map(|f| (f.esperar(Self::ESPERA), f)) {
            Some((Llego::Listo(r), _)) => self.resultado = r,
            Some((Llego::Aun, f)) => {
                // Mientras, lo de antes solo si se pregunta lo mismo.
                if !self
                    .resultado_de
                    .as_ref()
                    .is_some_and(|x| misma_pregunta(x, &de))
                {
                    self.resultado = ResultadoConsulta::vacio();
                }
                self.pendiente = Some(f);
            }
            Some((Llego::Nada, _)) | None => {
                self.resultado = self.motor.ejecutar(&c, &self.filas, &ctx);
            }
        }
        self.resultado_de = Some(de);
    }

    fn es_larga(&self) -> bool {
        let calcula = self.base.as_ref().is_some_and(|b| {
            b.vivas()
                .iter()
                .any(|p| matches!(p.tipo, TipoProp::Formula | TipoProp::Resumen))
        });
        let otras = if calcula {
            self.relacionadas.cuantas_filas()
        } else {
            0
        };
        self.filas.tamano() + otras >= Self::FILAS_EN_OTRO_HILO
    }

    /// Trae el resultado que se estaba calculando, si ya esta. Devuelve si
    /// lo trajo.
    pub fn recoger(&mut self) -> bool {
        match self.pendiente.as_ref().map(Fuera::mirar) {
            Some(Llego::Listo(r)) => {
                self.resultado = r;
                self.pendiente = None;
                true
            }
            Some(Llego::Nada) => {
                self.aqui_mismo();
                true
            }
            Some(Llego::Aun) | None => false,
        }
    }

    /// Espera el resultado de lo que hay puesto: lo que va a usar todas sus
    /// filas (elegirlas, exportarlas) no puede trabajar con el de antes.
    pub fn asentar(&mut self) {
        let Some(f) = self.pendiente.take() else {
            return;
        };
        match f.hasta_el_final() {
            Some(r) => self.resultado = r,
            None => self.aqui_mismo(),
        }
    }

    /// La consulta en este hilo (el suyo se cayo).
    fn aqui_mismo(&mut self) {
        let hilos = std::mem::replace(&mut self.hilos, false);
        self.recalcular();
        self.hilos = hilos;
    }

    /// **El recuento en directo del constructor** (§4.4 de D2): cuantas filas
    /// cumplirian `filtro` en la vista puesta (o en `en_vista`).
    pub fn contar(&self, filtro: Option<&Filtro>, en_vista: Option<&Vista>) -> usize {
        self.para_contar(filtro, en_vista).map_or(0, |c| {
            self.motor
                .ejecutar(&c, &self.filas, &self.contexto())
                .coinciden
        })
    }

    /// El mismo recuento en otro hilo, si la base es grande y se pidieron
    /// ([`Self::con_hilos`]); nada si es mejor hacerlo aqui.
    pub fn contar_fuera(&self, filtro: Option<&Filtro>) -> Option<Fuera<usize>> {
        if !self.hilos || !self.es_larga() {
            return None;
        }
        let c = self.para_contar(filtro, None)?;
        let (motor, filas, ctx) = (self.motor.clone(), self.filas.clone(), self.contexto());
        Fuera::lanzar(move |corte| {
            motor
                .ejecutar_si_sigue(&c, &filas, &ctx, corte)
                .map(|r| r.coinciden)
        })
    }

    fn para_contar(&self, filtro: Option<&Filtro>, en_vista: Option<&Vista>) -> Option<Consulta> {
        let (b, v) = (self.base.as_ref()?, en_vista.or(self.vista())?);
        let mut v = v.clone();
        v.filtro = filtro.cloned();
        v.agrupar = None;
        v.subagrupar = None;
        Some(Consulta {
            base: (**b).clone(),
            vista: v,
            filtro_extra: None,
            busqueda: None,
        })
    }

    // ─────────────────────────────── Vistas, busqueda y seleccion ───────────────────────────────

    pub fn elegir_vista(&mut self, v: &IdVista) {
        self.id_vista = Some(v.clone());
        self.recalcular();
    }

    pub fn buscar(&mut self, texto: Option<&str>) {
        self.busqueda = texto.map(str::to_string);
        self.recalcular();
    }

    pub fn empezar_seleccion(&mut self, f: Option<&IdFila>) {
        self.seleccionando = true;
        self.seleccion = f.into_iter().cloned().collect();
    }

    pub fn alternar(&mut self, f: &IdFila) {
        self.seleccionando = true;
        if !self.seleccion.remove(f) {
            self.seleccion.insert(f.clone());
        }
    }

    pub fn elegir_todas(&mut self) {
        self.asentar();
        self.seleccionando = true;
        self.seleccion = self.resultado.filas().into_iter().collect();
    }

    pub fn cancelar_seleccion(&mut self) {
        self.seleccionando = false;
        self.seleccion.clear();
    }

    pub fn olvidar_error(&mut self) {
        self.error = None;
    }

    pub fn olvidar_hecho(&mut self) {
        self.hecho = None;
    }

    // ─────────────────────────────── Escribir, deshacer, rehacer ───────────────────────────────

    /// La unica puerta de escritura de la pantalla: aplica, apila la inversa
    /// y recarga.
    pub fn aplicar(&mut self, op: Operacion) -> Option<Aplicado> {
        let r = self.repo.borrow_mut().aplicar(&op);
        match r {
            Err(e) => {
                self.error = Some(e);
                None
            }
            Ok(a) => {
                apilar(&mut self.pila_deshacer, a.inversa.clone());
                self.pila_rehacer.clear();
                self.avisado = None;
                self.recargar();
                Some(a)
            }
        }
    }

    pub fn deshacer(&mut self) -> bool {
        self.paso(true)
    }

    pub fn rehacer(&mut self) -> bool {
        self.paso(false)
    }

    fn pila(&mut self, deshacer: bool) -> &mut VecDeque<Operacion> {
        if deshacer {
            &mut self.pila_deshacer
        } else {
            &mut self.pila_rehacer
        }
    }

    /// Da un paso atras o adelante. **Uno que ya no se puede dar** (la fila
    /// que tocaba se borro) no tapa los de antes: la primera vez se dice y
    /// se queda, por si la fila vuelve; pedirlo otra vez lo salta, con los
    /// que esten igual, y sigue por el anterior.
    fn paso(&mut self, deshacer: bool) -> bool {
        self.perdido = None;
        let saltar = self.avisado.take() == Some(deshacer);
        let mut saltados = 0;
        loop {
            let Some(op) = self.pila(deshacer).pop_back() else {
                if saltados > 0 {
                    self.perdido = Some(PasoPerdido::Saltados(saltados));
                    self.error = None;
                }
                return false;
            };
            self.hecho = None;
            match self.dar(&op) {
                Ok((a, entero)) => {
                    apilar(self.pila(!deshacer), a.inversa);
                    self.perdido = match (saltados, entero) {
                        (0, true) => None,
                        (0, false) => Some(PasoPerdido::EnParte),
                        (n, _) => Some(PasoPerdido::Saltados(n)),
                    };
                    self.error = None;
                    self.recargar();
                    return true;
                }
                Err(e) if saltar && es_imposible(e.codigo) => saltados += 1,
                Err(e) => {
                    // No se ha hecho nada: el paso sigue pendiente.
                    if es_imposible(e.codigo) {
                        self.avisado = Some(deshacer);
                        self.perdido = Some(PasoPerdido::Avisado);
                    }
                    self.pila(deshacer).push_back(op);
                    self.error = Some(e);
                    return false;
                }
            }
        }
    }

    /// Aplica un paso de la pila; `false`: solo lo de las filas que siguen
    /// estando.
    fn dar(&mut self, op: &Operacion) -> Result<(Aplicado, bool), ErrorDeBase> {
        // En el historial, como deshecho (no como un cambio a mano).
        let aplicar = |op: &Operacion| {
            self.repo
                .borrow_mut()
                .aplicar_como(op, crate::historial::DESHACER)
        };
        let e = match aplicar(op) {
            Ok(a) => return Ok((a, true)),
            Err(e) => e,
        };
        if !es_imposible(e.codigo) {
            return Err(e);
        }
        let queda = {
            let repo = self.repo.borrow();
            let leidas = RefCell::new(BTreeMap::<IdBase, InstantaneaFilas>::new());
            renombrar::sin_las_que_faltan(op, &|b, f| {
                let mut l = leidas.borrow_mut();
                l.entry(b.clone())
                    .or_insert_with(|| repo.filas(b))
                    .fila(f)
                    .is_some()
            })
        };
        match queda.filter(|x| x != op) {
            Some(resto) => aplicar(&resto).map(|a| (a, false)),
            None => Err(e),
        }
    }

    /// **Pulsar el boton `prop` de `fila`**, igual en la tabla y en su
    /// pagina: con la fila y las bases como estan ahora, planea
    /// ([`botones::planear`]) y lo aplica como un solo paso de deshacer,
    /// aunque escriba en otra base. Si algo no se puede, no se escribe nada.
    /// Un doble clic cuenta una vez ([`botones::Freno`]), tambien el que
    /// cae sobre la pregunta recien abierta (`confirmado`).
    pub fn pulsar_boton(&mut self, fila: &IdFila, prop: &IdProp, confirmado: bool) -> Pulsado {
        if !self.freno.pasa(fila, prop, (self.reloj)()) {
            return Pulsado::Nada;
        }
        let r = self.pulsar_ya(fila, prop, confirmado);
        self.freno.apuntar(fila, prop, (self.reloj)());
        r
    }

    /// Si ese boton se acaba de pulsar: otra pulsacion seria el doble clic.
    pub fn recien_pulsado(&self, fila: &IdFila, prop: &IdProp) -> bool {
        self.freno.es_doble(fila, prop, (self.reloj)())
    }

    fn pulsar_ya(&mut self, fila: &IdFila, prop: &IdProp, confirmado: bool) -> Pulsado {
        let plan = {
            let repo = self.repo.borrow();
            let Some(b) = repo.base(&self.id) else {
                return Pulsado::Nada;
            };
            let filas = repo.filas(&self.id);
            let (Some(f), Some(p)) = (
                filas.fila(fila),
                b.propiedad(prop)
                    .filter(|p| p.tipo == TipoProp::Boton && p.borrada.is_none()),
            ) else {
                return Pulsado::Nada;
            };
            let (acciones, confirmar) = match &p.config {
                ConfigProp::Boton {
                    acciones,
                    confirmar,
                    ..
                } => (acciones.as_slice(), *confirmar),
                _ => (&[][..], false),
            };
            let ahora = (self.ahora)();
            let cx = ContextoDePlantilla {
                hoy: ahora.fecha,
                hora: ahora.hora,
                yo: persona_de(&self.yo),
                pagina: None,
            };
            let plan = botones::planear(&b, f, acciones, &|id| repo.base(id), &self.yo, &cx);
            if plan.is_ok() && confirmar && !confirmado {
                let titulo = match b.titulo().and_then(|t| f.valores.get(&t.id)) {
                    Some(Valor::Texto(t)) => t.clone(),
                    _ => String::new(),
                };
                return Pulsado::Preguntar {
                    boton: botones::texto_del_boton(p).to_string(),
                    titulo,
                };
            }
            plan
        };
        let plan = match plan {
            Ok(plan) => plan,
            Err(e) => return Pulsado::NoSePuede(e),
        };
        if let Some(op) = plan.op {
            if self.aplicar(op).is_none() {
                return Pulsado::Fallo;
            }
            self.hecho = Some(Hecho {
                accion: Accion::Boton,
                n: 1,
            });
        }
        Pulsado::Hecho(plan.enlaces)
    }

    /// El historial de `fila` (§11.2), del mas viejo al mas nuevo.
    pub fn historial_de(&self, fila: &IdFila) -> Vec<crate::historial::EntradaDeHistorial> {
        self.repo.borrow().historial_de_fila(&self.id, fila)
    }

    pub fn nuevo_id(&mut self) -> String {
        let a: Vec<char> = ALFABETO_IDS.chars().collect();
        (0..6).map(|_| a[self.azar.siguiente(a.len())]).collect()
    }

    // ─────────────────────────────── Gestion de vistas (§9.8) ───────────────────────────────

    fn editar_vista(&self, v: Vista) -> Operacion {
        Operacion::EditarVista {
            base: self.id.clone(),
            id: v.id.clone(),
            vista: Some(Box::new(v)),
        }
    }

    /// **Crea una vista** (maqueta 09): al final, con `opciones` del tipo;
    /// con `filtros_de`, copia su filtro, ordenes y agrupacion («Empezar con:
    /// Filtros de "…"»). La deja elegida.
    pub fn crear_vista(
        &mut self,
        nombre: &str,
        tipo: TipoVista,
        opciones: OpcionesVista,
        filtros_de: Option<&Vista>,
    ) -> Option<IdVista> {
        let b = self.base.as_ref()?;
        let ultima = b
            .vistas_vivas()
            .last()
            .map(|v| v.orden.clone())
            .or_else(|| b.vistas.iter().map(|v| v.orden.clone()).max());
        let visibles = b
            .vivas()
            .into_iter()
            .filter(|p| !p.oculta)
            .map(|p| ColumnaVisible::de(p.id.clone()))
            .collect();
        let agrupar_por_defecto = match &opciones {
            OpcionesVista::Tablero { columnas_por, .. } => {
                Some(Agrupacion::de(columnas_por.clone()))
            }
            _ => None,
        };
        let id_nuevo = IdVista::new(self.nuevo_id());
        let v = Vista {
            id: id_nuevo.clone(),
            nombre: nombre.trim().to_string(),
            tipo,
            orden: orden::despues(ultima.as_ref()),
            filtro: filtros_de.and_then(|f| f.filtro.clone()),
            ordenes: filtros_de.map(|f| f.ordenes.clone()).unwrap_or_default(),
            agrupar: filtros_de
                .and_then(|f| f.agrupar.clone())
                .or(agrupar_por_defecto),
            subagrupar: filtros_de.and_then(|f| f.subagrupar.clone()),
            visibles,
            calculos: BTreeMap::new(),
            opciones,
            plantilla_por_defecto: None,
            manual: BTreeMap::new(),
            borrada: None,
            resto: None,
        };
        let op = self.editar_vista(v);
        self.aplicar(op)?;
        self.elegir_vista(&id_nuevo);
        Some(id_nuevo)
    }

    /// Duplicar: justo detras de la original, con `nombre` (la pantalla pone
    /// «… (copia)»).
    pub fn duplicar_vista(&mut self, origen: &IdVista, nombre: &str) -> Option<IdVista> {
        let b = self.base.as_ref()?;
        let vivas = b.vistas_vivas();
        let i = vivas.iter().position(|v| &v.id == origen)?;
        let mut copia = vivas[i].clone();
        let siguiente = vivas.get(i + 1).map(|v| v.orden.clone());
        let id_nuevo = IdVista::new(self.nuevo_id());
        copia.orden = orden::entre(Some(&copia.orden), siguiente.as_ref());
        copia.id = id_nuevo.clone();
        copia.nombre = nombre.to_string();
        copia.manual = BTreeMap::new();
        copia.resto = None;
        let op = self.editar_vista(copia);
        self.aplicar(op)?;
        self.elegir_vista(&id_nuevo);
        Some(id_nuevo)
    }

    fn vista_viva(&self, v: &IdVista) -> Option<Vista> {
        self.base
            .as_ref()?
            .vistas_vivas()
            .into_iter()
            .find(|x| &x.id == v)
            .cloned()
    }

    pub fn renombrar_vista(&mut self, v: &IdVista, nombre: &str) -> bool {
        let Some(mut actual) = self.vista_viva(v) else {
            return false;
        };
        let nombre = nombre.trim();
        if nombre.is_empty() || nombre == actual.nombre {
            return false;
        }
        actual.nombre = nombre.to_string();
        let op = self.editar_vista(actual);
        self.aplicar(op).is_some()
    }

    /// Reordenar con Subir (-1) o Bajar (+1): cambia solo el orden de esa
    /// vista (§9.8).
    pub fn mover_vista(&mut self, v: &IdVista, delta: i32) -> bool {
        let Some(b) = self.base.as_ref() else {
            return false;
        };
        let vivas = b.vistas_vivas();
        let Some(i) = vivas.iter().position(|x| &x.id == v) else {
            return false;
        };
        let j = i as i64 + i64::from(delta);
        if j < 0 || j as usize >= vivas.len() {
            return false;
        }
        let j = j as usize;
        let (antes, despues) = if delta < 0 {
            (
                j.checked_sub(1).map(|k| vivas[k].orden.clone()),
                Some(vivas[j].orden.clone()),
            )
        } else {
            (
                Some(vivas[j].orden.clone()),
                vivas.get(j + 1).map(|x| x.orden.clone()),
            )
        };
        let mut nueva = vivas[i].clone();
        nueva.orden = orden::entre(antes.as_ref(), despues.as_ref());
        let op = self.editar_vista(nueva);
        self.aplicar(op).is_some()
    }

    /// Borrar deja la marca (§9.8); la ultima no se puede
    /// ([`CodigoDeError::UltimaVista`]).
    pub fn borrar_vista(&mut self, v: &IdVista) -> bool {
        let Some(b) = self.base.as_ref() else {
            return false;
        };
        let n = b.vistas_vivas().len();
        let Some(mut actual) = self.vista_viva(v) else {
            return false;
        };
        if n <= 1 {
            self.error = Some(ErrorDeBase::de(CodigoDeError::UltimaVista));
            return false;
        }
        actual.borrada = Some((self.reloj)());
        let op = self.editar_vista(actual);
        let ok = self.aplicar(op).is_some();
        if ok {
            self.hecho = Some(Hecho {
                accion: Accion::VistaBorrada,
                n: 1,
            });
        }
        ok
    }

    /// Guarda un cambio de una vista (filtro, orden, agrupar, calculos,
    /// columnas, diseno): se ve en directo.
    pub fn cambiar_vista(&mut self, nueva: Vista) -> bool {
        let Some(actual) = self
            .base
            .as_ref()
            .and_then(|b| b.vistas.iter().find(|v| v.id == nueva.id))
        else {
            return false;
        };
        if *actual == nueva {
            return true;
        }
        let op = self.editar_vista(nueva);
        self.aplicar(op).is_some()
    }

    // ─────────────────────────────── Filas: crear, lote ───────────────────────────────

    pub fn crear_fila(&mut self, valores: BTreeMap<IdProp, Valor>) -> Option<IdFila> {
        let op = Operacion::crear_fila(self.id.clone(), valores, Vec::new());
        self.aplicar(op)?.creadas.into_iter().next()
    }

    /// Borrar o duplicar una sola fila (el menu de la fila), sin tocar lo
    /// elegido.
    pub fn borrar_fila(&mut self, f: &IdFila) -> bool {
        self.con_solo(f, Self::borrar_seleccion)
    }
    pub fn duplicar_fila(&mut self, f: &IdFila) -> bool {
        self.con_solo(f, Self::duplicar_seleccion)
    }

    fn con_solo(&mut self, f: &IdFila, hacer: fn(&mut Self) -> bool) -> bool {
        let antes = (self.seleccion.clone(), self.seleccionando);
        self.seleccion = [f.clone()].into();
        let r = hacer(self);
        self.seleccion = antes.0;
        self.seleccionando = antes.1;
        if self.filas.fila(f).is_none() {
            self.seleccion.remove(f);
        }
        r
    }

    pub fn borrar_seleccion(&mut self) -> bool {
        if self.seleccion.is_empty() {
            return false;
        }
        let s = self.seleccion.clone();
        let n = s.len();
        let ok = self
            .aplicar(Operacion::BorrarFilas {
                base: self.id.clone(),
                filas: s,
            })
            .is_some();
        if ok {
            self.hecho = Some(Hecho {
                accion: Accion::Borradas,
                n,
            });
            self.cancelar_seleccion();
        }
        ok
    }

    /// Duplica las elegidas (sin el ID automatico, que se asigna solo, ni lo
    /// calculado), en el orden de la vista.
    pub fn duplicar_seleccion(&mut self) -> bool {
        self.asentar();
        let Some(b) = self.base.as_ref() else {
            return false;
        };
        if self.seleccion.is_empty() {
            return false;
        }
        let sin_copiar: BTreeSet<&IdProp> = b
            .propiedades
            .iter()
            .filter(|p| p.tipo.es_de_solo_lectura())
            .map(|p| &p.id)
            .collect();
        let ops: Vec<Operacion> = self
            .resultado
            .filas()
            .into_iter()
            .filter(|f| self.seleccion.contains(f))
            .filter_map(|f| self.filas.fila(&f))
            .map(|f| {
                let valores = f
                    .valores
                    .iter()
                    .filter(|(k, _)| !sin_copiar.contains(k))
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                Operacion::crear_fila(self.id.clone(), valores, f.cuerpo.clone())
            })
            .collect();
        let n = ops.len();
        let ok = self
            .aplicar(Operacion::Lote {
                base: self.id.clone(),
                ops,
                etiqueta: Self::ETIQUETA_DUPLICAR.into(),
            })
            .is_some();
        if ok {
            self.hecho = Some(Hecho {
                accion: Accion::Duplicadas,
                n,
            });
            self.cancelar_seleccion();
        }
        ok
    }

    /// «Editar una propiedad en lote» (§9.1): el mismo valor (o vacio) en
    /// todas las elegidas, como un solo paso.
    pub fn poner_en_lote(&mut self, prop: &IdProp, v: Option<Valor>) -> bool {
        if self.seleccion.is_empty() {
            return false;
        }
        let n = self.seleccion.len();
        let ops = self
            .seleccion
            .iter()
            .map(|f| Operacion::PonerValor {
                base: self.id.clone(),
                fila: f.clone(),
                prop: prop.clone(),
                v: v.clone(),
            })
            .collect();
        let ok = self
            .aplicar(Operacion::Lote {
                base: self.id.clone(),
                ops,
                etiqueta: Self::ETIQUETA_LOTE.into(),
            })
            .is_some();
        if ok {
            self.hecho = Some(Hecho {
                accion: Accion::Editadas,
                n,
            });
        }
        ok
    }

    pub fn poner_valor(&mut self, fila: &IdFila, prop: &IdProp, v: Option<Valor>) -> bool {
        let op = Operacion::PonerValor {
            base: self.id.clone(),
            fila: fila.clone(),
            prop: prop.clone(),
            v,
        };
        self.aplicar(op).is_some()
    }

    /// **Mover una fila** (PT6b/PT6d): varios valores de una fila y sus
    /// registros `vm` como **un solo paso** de deshacer
    /// (`AccionesDeVista.moverFila`). Nada que escribir = no hace nada.
    pub fn mover_fila(
        &mut self,
        fila: &IdFila,
        valores: &BTreeMap<IdProp, Option<Valor>>,
        ordenes: &[(IdFila, Option<Orden>)],
    ) -> bool {
        let Some(v) = self.vista().map(|v| v.id.clone()) else {
            return false;
        };
        let mut ops: Vec<Operacion> = valores
            .iter()
            .map(|(p, x)| Operacion::PonerValor {
                base: self.id.clone(),
                fila: fila.clone(),
                prop: p.clone(),
                v: x.clone(),
            })
            .collect();
        ops.extend(ordenes.iter().map(|(f, o)| Operacion::EditarEsquema {
            base: self.id.clone(),
            cambio: CambioEsquema::OrdenManual(v.clone(), f.clone(), o.clone()),
        }));
        if ops.is_empty() {
            return false;
        }
        let op = if ops.len() == 1 {
            ops.pop().expect("una")
        } else {
            Operacion::Lote {
                base: self.id.clone(),
                ops,
                etiqueta: Self::ETIQUETA_MOVER.into(),
            }
        };
        self.aplicar(op).is_some()
    }

    /// Varios valores de otras filas (y de esta) como un solo paso: mover
    /// una barra del cronograma y empujar las que dependen de ella (PT6d).
    pub fn poner_valores(&mut self, cambios: &[(IdFila, IdProp, Option<Valor>)]) -> bool {
        let mut ops: Vec<Operacion> = cambios
            .iter()
            .map(|(f, p, v)| Operacion::PonerValor {
                base: self.id.clone(),
                fila: f.clone(),
                prop: p.clone(),
                v: v.clone(),
            })
            .collect();
        if ops.is_empty() {
            return false;
        }
        let op = if ops.len() == 1 {
            ops.pop().expect("una")
        } else {
            Operacion::Lote {
                base: self.id.clone(),
                ops,
                etiqueta: Self::ETIQUETA_MOVER.into(),
            }
        };
        self.aplicar(op).is_some()
    }

    /// **Cambiar bloques del cuerpo de una fila** (PT7): un paso de
    /// deshacer. Nada que cambiar = nada.
    pub fn editar_bloques(&mut self, fila: &IdFila, cambios: Vec<CambioBloque>) -> bool {
        if cambios.is_empty() {
            return false;
        }
        let op = Operacion::EditarBloques {
            base: self.id.clone(),
            fila: fila.clone(),
            cambios,
        };
        self.aplicar(op).is_some()
    }

    // ─────────────────────────────── Propiedades (maqueta 04) ───────────────────────────────

    fn contexto_de_conversion(&self) -> ContextoDeConversion<'static> {
        let a = (self.ahora)();
        let mut c = ContextoDeConversion::nuevo(self.id.clone(), a.fecha, &a.zona);
        c.formateador = self.formateador.clone();
        // Una relacion pasa a texto por los titulos de sus filas, tambien
        // las de otra base.
        let (base, filas, otras) = (
            self.base.clone(),
            self.filas.clone(),
            self.relacionadas.clone(),
        );
        c.titulo_de = Box::new(move |id| {
            let propio = base
                .as_ref()
                .and_then(|b| filas.fila(id).map(|f| titulo_de_fila(b, f)));
            propio
                .or_else(|| otras.titulo(id))
                .filter(|t| !t.trim().is_empty())
        });
        c
    }

    /// **El texto que se edita** de un valor de `prop` (el editor de celda
    /// de una linea, PT6a): el de [`conversion::texto`].
    pub fn texto_para_editar(&self, prop: &Propiedad, v: Option<&Valor>) -> String {
        match v {
            Some(v) => conversion::texto(prop, v, &self.contexto_de_conversion()),
            None => String::new(),
        }
    }

    /// **Lo escrito, convertido al tipo de `prop`** (el editor de una linea y
    /// pegar con Ctrl+V, D8 de PT6a): `Some(None)` = vaciar; `None` = no vale.
    pub fn valor_de_texto(&self, prop: &Propiedad, texto: &str) -> Option<Option<Valor>> {
        let t = texto.trim();
        if t.is_empty() {
            return Some(None);
        }
        if prop.tipo.es_de_solo_lectura() {
            return None;
        }
        let de = Propiedad::nueva(
            prop.id.clone(),
            &prop.nombre,
            TipoProp::Texto,
            ConfigProp::texto(),
            prop.orden.clone(),
        );
        let r = conversion::convertir(
            Some(&Valor::texto(t)),
            &de,
            prop.tipo,
            &prop.config,
            &self.contexto_de_conversion(),
        );
        match r.estado {
            conversion::EstadoConversion::Convertido => Some(r.valor),
            conversion::EstadoConversion::Vacio => Some(None),
            conversion::EstadoConversion::SinConvertir => None,
        }
    }

    /// **El aviso de conversion, antes de cambiar** (§3.1): cuantos valores
    /// se convierten, cuantos no (van a «(antes)») y cuantas filas estan
    /// vacias. Nada si no hay que convertir (mismo tipo o propiedad nueva).
    pub fn previsualizar_conversion(
        &mut self,
        prop: &IdProp,
        a: TipoProp,
        config_destino: &ConfigProp,
    ) -> Option<ConversionDeColumna> {
        let p = self.base.as_ref()?.propiedad(prop)?.clone();
        if p.tipo == a {
            return None;
        }
        let valores: Vec<(IdFila, Option<Valor>)> = self
            .filas
            .filas()
            .map(|f| (f.id.clone(), f.valores.get(prop).cloned()))
            .collect();
        let ctx = self.contexto_de_conversion();
        Some(conversion::columna(
            &valores,
            &p,
            a,
            config_destino,
            &ctx,
            &mut || self.nuevo_id(),
        ))
    }

    /// **Guarda el editor de propiedad**: si es nueva, la crea (con sus
    /// opciones, y visible en todas las vistas); si cambio de tipo, primero
    /// la conversion (que se puede deshacer, con «(antes)»); despues el
    /// nombre, la configuracion y las opciones cambiadas (cada una con su
    /// `PonerOpcion`, §4.3). `nombre_antes` da «(antes) Nombre» traducido.
    pub fn guardar_propiedad(
        &mut self,
        editada: &Propiedad,
        nombre_antes: &dyn Fn(&str) -> String,
    ) -> bool {
        let Some(b) = self.base.clone() else {
            return false;
        };
        let esquema = |c: CambioEsquema| Operacion::EditarEsquema {
            base: b.id.clone(),
            cambio: c,
        };
        let mut ops = Vec::new();
        let mut convertida = false;
        match b.propiedad(&editada.id) {
            None => {
                let mut nueva = editada.clone();
                nueva.orden = orden::despues(b.propiedades.iter().map(|p| &p.orden).max());
                let opciones = editada.opciones().cloned();
                if let Some(o) = &opciones {
                    nueva.config = ConfigProp::Opciones(Opciones {
                        opciones: Vec::new(),
                        orden_grupos: o.orden_grupos,
                    });
                }
                ops.push(esquema(CambioEsquema::PonerPropiedad(Box::new(nueva))));
                for o in opciones.iter().flat_map(|o| o.opciones.iter()) {
                    ops.push(esquema(CambioEsquema::PonerOpcion(
                        editada.id.clone(),
                        o.clone(),
                    )));
                }
                // Y visible en todas las vistas (al final), que es lo que se
                // espera al anadir una columna.
                for v in b.vistas_vivas() {
                    if !v.visibles.iter().any(|c| c.prop == editada.id) {
                        let mut v = v.clone();
                        v.visibles.push(ColumnaVisible::de(editada.id.clone()));
                        ops.push(self.editar_vista(v));
                    }
                }
            }
            Some(original) if cambia_de_base(original, editada) => {
                // Las filas ya relacionadas son de la base de antes: se
                // quedarian apuntando a nada.
                let mut e = ErrorDeBase::de(CodigoDeError::ValorNoValido);
                e.prop = Some(editada.id.clone());
                self.error = Some(e);
                return false;
            }
            Some(original) => {
                let mut actual = original.clone();
                if original.tipo != editada.tipo {
                    let ctx = self.contexto_de_conversion();
                    let filas: Vec<Fila> = self.filas.filas().cloned().collect();
                    let Some((col, lote)) = conversion::plan_cambio_de_tipo(
                        &b,
                        &filas,
                        &editada.id,
                        editada.tipo,
                        &editada.config,
                        &ctx,
                        &mut || self.nuevo_id(),
                        nombre_antes,
                    ) else {
                        return false;
                    };
                    if col.cancelada {
                        let mut e = ErrorDeBase::de(CodigoDeError::ValorNoValido);
                        e.prop = Some(editada.id.clone());
                        e.detalle = Some(Self::DEMASIADAS_OPCIONES.into());
                        self.error = Some(e);
                        return false;
                    }
                    let plan = match lote {
                        Operacion::Lote { ops, .. } => ops,
                        otra => vec![otra],
                    };
                    convertida = true;
                    // Lo que deja la conversion (con sus opciones nuevas) es
                    // el punto de partida del resto.
                    actual = plan
                        .iter()
                        .filter_map(|op| match op {
                            Operacion::EditarEsquema {
                                cambio: CambioEsquema::PonerPropiedad(p),
                                ..
                            } if p.id == editada.id => Some((**p).clone()),
                            _ => None,
                        })
                        .next_back()
                        .unwrap_or_else(|| {
                            let mut p = original.clone();
                            p.tipo = editada.tipo;
                            p.config = editada.config.clone();
                            p
                        });
                    ops.extend(plan);
                }
                // Al convertir, las opciones son las que crea la conversion
                // (las del editor eran una vista previa).
                let opciones_editadas = editada.opciones().filter(|_| !convertida);
                let config = match actual.opciones() {
                    Some(o) => ConfigProp::Opciones(Opciones {
                        opciones: o.opciones.clone(),
                        orden_grupos: editada
                            .opciones()
                            .map_or(o.orden_grupos, |e| e.orden_grupos),
                    }),
                    None if convertida => actual.config.clone(),
                    None => editada.config.clone(),
                };
                let mut cabecera = actual.clone();
                cabecera.nombre = editada.nombre.trim().to_string();
                cabecera.descripcion = editada.descripcion.clone();
                cabecera.oculta = editada.oculta;
                cabecera.config = config;
                if cabecera != actual {
                    ops.push(esquema(CambioEsquema::PonerPropiedad(Box::new(
                        cabecera.clone(),
                    ))));
                }
                if let Some(editadas) = opciones_editadas {
                    let previas: BTreeMap<&IdOpcion, &Opcion> = cabecera
                        .opciones()
                        .map(|o| o.opciones.iter().map(|x| (&x.id, x)).collect())
                        .unwrap_or_default();
                    for o in &editadas.opciones {
                        if previas.get(&o.id) != Some(&o) {
                            ops.push(esquema(CambioEsquema::PonerOpcion(
                                editada.id.clone(),
                                o.clone(),
                            )));
                        }
                    }
                }
            }
        }
        // Un ID recien puesto numera las filas que ya hay, de la mas antigua
        // a la mas nueva.
        let era_id = b
            .propiedad(&editada.id)
            .is_some_and(|p| p.tipo == TipoProp::Id);
        if editada.tipo == TipoProp::Id && !era_id {
            let filas: Vec<Fila> = self.filas.filas().cloned().collect();
            ops.extend(
                crate::ids::renumerar_todo(&filas, &editada.id)
                    .into_iter()
                    .map(|(fila, n)| Operacion::PonerValor {
                        base: b.id.clone(),
                        fila,
                        prop: editada.id.clone(),
                        v: Some(Valor::Ident(n)),
                    }),
            );
        }
        if ops.is_empty() {
            return true;
        }
        let etiqueta = if convertida {
            Self::ETIQUETA_CONVERTIR
        } else {
            Self::ETIQUETA_PROPIEDAD
        };
        let ok = self
            .aplicar(Operacion::Lote {
                base: self.id.clone(),
                ops,
                etiqueta: etiqueta.into(),
            })
            .is_some();
        if ok && convertida {
            self.hecho = Some(Hecho {
                accion: Accion::Convertida,
                n: self.filas.tamano(),
            });
        }
        ok
    }

    /// Ocultar o ensenar en la vista puesta (el ojo del editor).
    pub fn alternar_visible(&mut self, prop: &IdProp) -> bool {
        let Some(mut v) = self.vista().cloned() else {
            return false;
        };
        if v.visibles.iter().any(|c| &c.prop == prop) {
            v.visibles.retain(|c| &c.prop != prop);
        } else {
            v.visibles.push(ColumnaVisible::de(prop.clone()));
        }
        self.cambiar_vista(v)
    }

    /// Reordena una columna en la vista puesta (`delta` -1 o +1).
    pub fn mover_columna(&mut self, prop: &IdProp, delta: i32) -> bool {
        let Some(mut v) = self.vista().cloned() else {
            return false;
        };
        let Some(i) = v.visibles.iter().position(|c| &c.prop == prop) else {
            return false;
        };
        let j = i as i64 + i64::from(delta);
        if j < 0 || j as usize >= v.visibles.len() {
            return false;
        }
        let x = v.visibles.remove(i);
        v.visibles.insert(j as usize, x);
        self.cambiar_vista(v)
    }

    pub fn duplicar_propiedad(&mut self, prop: &IdProp, nombre: &str) -> Option<IdProp> {
        let mut p = self.base.as_ref()?.propiedad(prop)?.clone();
        if p.tipo == TipoProp::Titulo {
            return None;
        }
        let nueva = IdProp::new(self.nuevo_id());
        if let Some(o) = p.opciones().cloned() {
            let opciones = o
                .opciones
                .into_iter()
                .filter(|x| x.borrada.is_none())
                .map(|mut x| {
                    x.id = IdOpcion::new(self.nuevo_id());
                    x.resto = None;
                    x
                })
                .collect();
            p.config = ConfigProp::Opciones(Opciones {
                opciones,
                orden_grupos: o.orden_grupos,
            });
        }
        p.id = nueva.clone();
        p.nombre = nombre.to_string();
        p.resto = None;
        self.guardar_propiedad(&p, &|n| n.to_string())
            .then_some(nueva)
    }

    /// Borrar una propiedad: marca de borrado (se restaura 90 dias, §11.3).
    /// El titulo no se borra.
    pub fn borrar_propiedad(&mut self, prop: &IdProp) -> bool {
        let Some(mut p) = self.base.as_ref().and_then(|b| b.propiedad(prop)).cloned() else {
            return false;
        };
        if p.tipo == TipoProp::Titulo {
            return false;
        }
        p.borrada = Some((self.reloj)());
        let op = Operacion::EditarEsquema {
            base: self.id.clone(),
            cambio: CambioEsquema::PonerPropiedad(Box::new(p)),
        };
        self.aplicar(op).is_some()
    }

    /// Una opcion nueva, con el siguiente color de la rueda y al final de su
    /// grupo.
    pub fn opcion_nueva(
        &mut self,
        p: &Propiedad,
        nombre: &str,
        actuales: &[Opcion],
        grupo: Option<GrupoEstado>,
    ) -> Opcion {
        let vivas: Vec<&Opcion> = actuales.iter().filter(|o| o.borrada.is_none()).collect();
        let color = Color::TODOS[vivas.len() % Color::TODOS.len()];
        Opcion {
            id: IdOpcion::new(self.nuevo_id()),
            nombre: nombre.to_string(),
            color,
            orden: orden::despues(vivas.iter().map(|o| &o.orden).max()),
            grupo: (p.tipo == TipoProp::Estado).then(|| grupo.unwrap_or(GrupoEstado::PorHacer)),
            borrada: None,
            resto: None,
        }
    }
}

/// Si las dos preguntan lo mismo a la base: el nombre, el ancho de las
/// columnas o el orden a mano no cambian que filas salen.
fn misma_pregunta(a: &(Vista, Option<String>), b: &(Vista, Option<String>)) -> bool {
    a.1 == b.1
        && a.0.id == b.0.id
        && a.0.tipo == b.0.tipo
        && a.0.filtro == b.0.filtro
        && a.0.ordenes == b.0.ordenes
        && a.0.agrupar == b.0.agrupar
        && a.0.subagrupar == b.0.subagrupar
        && a.0.opciones == b.0.opciones
}

/// **Lo que no se arregla reintentando** (`PilaDeDeshacer.IMPOSIBLES` de
/// Android): lo que se queria tocar ya no esta o ya no es lo que era. Un
/// fallo del disco, del permiso o del formato si puede arreglarse.
fn es_imposible(c: CodigoDeError) -> bool {
    use CodigoDeError as C;
    matches!(
        c,
        C::FilaNoExiste
            | C::BloqueNoExiste
            | C::PropiedadNoExiste
            | C::VistaNoExiste
            | C::BaseNoExiste
            | C::PropiedadCalculada
            | C::ValorNoValido
            | C::UltimaVista
            | C::OperacionVacia
    )
}

/// Una relacion guardada no cambia de base (como en Android): para eso se
/// crea otra.
fn cambia_de_base(antes: &Propiedad, ahora: &Propiedad) -> bool {
    matches!((&antes.config, &ahora.config),
        (ConfigProp::Relacion { destino: a, .. }, ConfigProp::Relacion { destino: b, .. }) if a != b)
}

fn apilar(pila: &mut VecDeque<Operacion>, op: Operacion) {
    pila.push_back(op);
    while pila.len() > EstadoDeBase::PASOS {
        pila.pop_front();
    }
}

fn reloj_del_sistema() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn semilla_del_reloj() -> u64 {
    reloj_del_sistema() as u64 ^ 0x9e37_79b9_7f4a_7c15
}
