//! Las miniaturas de las fotos del proyecto, para el panel de informacion.
//!
//! No es lo mismo que `imagenes_lienzo`: aquel guarda por `id_objeto` lo que
//! se pega DENTRO de un dibujo, y la imagen ya la trae quien pega. Esto lee
//! del disco, por ruta, lo que ya esta guardado en el proyecto.
//!
//! Dos reglas que no son evidentes:
//!
//! 1. **Se lee poco a poco.** Un proyecto con trescientas fotos no puede
//!    parar la ventana medio segundo al abrir la pestana. Por eso solo se
//!    cargan unas pocas por fotograma; las que faltan salen como un recuadro
//!    y aparecen en los siguientes, que es lo que hace cualquier galeria.
//!
//! 2. **Se guarda reducida, no entera.** Una celda mide 82 px; guardar en
//!    memoria el JPEG de 12 MP seria tirar cien megas por foto. Se reduce al
//!    cargarla y lo grande se suelta enseguida.
//!
//! 3. **Con tope de memoria** ([`Cupo`]): pasado el tope se suelta lo que
//!    hace mas que no se ve. Sin el, recorrer un chat de mil fotos dejaba mil
//!    vistas previas en memoria y otras mil en la GPU.
//!
//! 4. **El historial del chat lee en otro hilo** ([`Miniaturas::en_segundo_plano`]):
//!    leer cuatro fotos de 12 MP en el hilo de la ventana eran tirones al
//!    subir. Su hilo lee a la medida a la que se van a ver (WIC reduce el
//!    JPEG en la propia transformada), primero lo que se ve y luego lo que
//!    se va a ver ([`Miniaturas::precargar`]), y despierta a la ventana con
//!    cada una. Lo que queda lejos se cancela antes de leerlo.
//!
//! 5. **Con su previa guardada en disco** (9-nov-2026,
//!    `pindesk_store::cache_previas`): el hilo mira primero ahi y solo si no
//!    esta (o la foto cambio) la descomprime, y luego la guarda. Mientras
//!    llega, lo que se ve ensena el borroso diminuto de la foto, estirado y
//!    suavizado, si se vio alguna vez.
//!
//! 6. **Deslizando, una subida por fotograma** ([`Miniaturas::deslizando`]):
//!    subir varias previas a la GPU en un mismo fotograma de desplazar es un
//!    tiron; las demas esperan al siguiente (el borroso, que es diminuto, no).
//!
//! 7. **Los bitmaps que se sueltan se vuelven a usar** (3-dic-2026, Android
//!    `PoolDeMapasDeBits`, el `inBitmap`): lo que el cupo suelta por viejo va
//!    a un pool pequeno ([`POOL_BYTES`]) y la siguiente previa de la misma
//!    medida (las fotos del movil casi todas) se copia encima en vez de crear
//!    otra textura. Al subir se premultiplica en los mismos pixeles, sin la
//!    copia de antes.
//!
//! 8. **Con poca memoria, a la mitad o fuera** ([`Miniaturas::recortar`],
//!    con el aviso de `pindesk_nivel::presion`): lo que se ve se queda.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};

use pindesk_store::cache_previas::{self, Borroso, CachePrevias, Firma};
use pindesk_ui::cupo::Cupo;

use pindesk_render::{Interpolacion, MotorRender, Pintor, RectF};
use windows::Win32::Graphics::Direct2D::ID2D1Bitmap1;

/// Lo que mide el lado mayor de una miniatura ya guardada.
///
/// El doble de la celda mas grande que se pinta (82 px al 100 %), para que
/// al 200 % de escala siga sin verse pastosa. Mas que eso es memoria que no
/// se llega a ver.
const LADO: u32 = 164;

/// Cuantas se cargan como mucho en un fotograma. Cargar una foto es leer del
/// disco y descomprimir; cuatro caben de sobra en 16 ms y el resto llega en
/// los siguientes.
const POR_FOTOGRAMA: usize = 4;

/// **El tope de memoria de unas miniaturas**, en bytes: los pixeles mientras
/// esperan a subir o su bitmap en la GPU, que nunca estan los dos a la vez
/// (9-nov-2026; antes se guardaban los dos y el tope era el doble para el
/// mismo numero). Las vistas previas del chat (520 px de lado mayor, ~0,8 MB
/// cada una) caben unas sesenta: seis pantallas de fotos, de sobra para la
/// que se ve y la precarga. Dividido
/// en los equipos justos (`pindesk_render::memoria::presupuesto`): lo que se
/// ve no se suelta nunca, y lo demas se vuelve a leer en su hilo.
pub const CUPO_BYTES: usize = 48 * 1024 * 1024;

/// **Lo que pueden ocupar en disco las previas guardadas**
/// (`cache_previas`), dividido en los equipos justos: unas seiscientas
/// previas de burbuja en uno con memoria de sobra, ciento cincuenta en el
/// minimo. Pasado, se tiran las que hace mas que no se leen.
pub const TOPE_DISCO: usize = 512 * 1024 * 1024;

/// **El tope del pool de bitmaps** para volver a usar (el de Android): unas
/// cinco vistas previas del chat de 520 px, dividido en los equipos justos.
pub const POOL_BYTES: usize = 4 * 1024 * 1024;

/// Cuantas veces se amplia el borroso de 16 pixeles antes de subirlo: lo
/// justo para que, suavizado, no se vean cuadros al estirarlo.
const AMPLIAR_BORROSO: u32 = 4;

/// Una miniatura: sus pixeles reducidos hasta que se suben, y luego su
/// bitmap.
///
/// Los pixeles se sueltan en cuanto el bitmap esta en la GPU (9-nov-2026):
/// en un equipo con graficos integrados la GPU es la misma RAM, y guardar
/// las dos copias por si se pierde el dispositivo era pagar el doble todo el
/// rato por algo que pasa casi nunca. Con el dispositivo perdido
/// ([`Miniaturas::soltar`]) la miniatura se olvida y se vuelve a leer del
/// disco, como la primera vez.
struct Miniatura {
    pixeles: Vec<u8>,
    ancho: u32,
    alto: u32,
    bitmap: Option<ID2D1Bitmap1>,
}

impl Miniatura {
    /// Lo que pesa: los pixeles o su bitmap, que no estan los dos a la vez.
    fn bytes(&self) -> usize {
        self.ancho as usize * self.alto as usize * 4
    }
}

/// Lo que se sabe de una ruta.
enum Estado {
    /// Cargada y lista (o a falta de subirla).
    Hecha(Miniatura),
    /// No se pudo leer, o no era una imagen. No se reintenta: si el fichero
    /// no esta, no va a estar en el fotograma siguiente, y reintentarlo seria
    /// leer del disco sesenta veces por segundo para nada.
    Imposible,
    /// Pedida a su hilo, que avisara al tenerla. Con el borroso de la foto
    /// si ya llego: es lo que se ensena mientras tanto.
    EnCamino(Option<Miniatura>),
}

/// Lo que deja el hilo para una ruta.
enum Llegada {
    /// Su borroso, mientras se lee la previa.
    Borrosa(Leida),
    /// La previa (`None`: no se pudo).
    Hecha(Option<Leida>),
}

/// Lo que el hilo de lectura comparte con la ventana.
#[derive(Default)]
struct Cola {
    /// Lo que se ve: va primero.
    urgentes: VecDeque<PathBuf>,
    /// Lo que se va a ver (la precarga), en el orden en que hara falta.
    luego: VecDeque<PathBuf>,
    /// Lo ya leido, a falta de que la ventana lo recoja.
    listas: Vec<(PathBuf, Llegada)>,
    cerrar: bool,
}

/// Los pixeles reducidos que deja el hilo (el bitmap lo crea la ventana:
/// los recursos de dibujo son de su hilo).
struct Leida {
    pixeles: Vec<u8>,
    ancho: u32,
    alto: u32,
}

/// El hilo de lectura de unas miniaturas. Al tirarlo, el hilo termina.
struct Hilo {
    cola: Arc<(Mutex<Cola>, Condvar)>,
}

impl Drop for Hilo {
    fn drop(&mut self) {
        let (m, cv) = &*self.cola;
        if let Ok(mut c) = m.lock() {
            c.cerrar = true;
        }
        cv.notify_all();
    }
}

/// Las miniaturas ya cargadas, por ruta.
pub struct Miniaturas {
    por_ruta: HashMap<PathBuf, Estado>,
    /// El lado mayor con el que se guardan. El panel usa `LADO`; la vista
    /// previa de las burbujas, que es mas grande, el suyo.
    lado: u32,
    /// Las cuentas del tope de memoria.
    cupo: Cupo<PathBuf>,
    /// Los bitmaps que el cupo solto, para la siguiente de su medida.
    pool: pindesk_nivel::PoolDeMapas<ID2D1Bitmap1>,
    /// Con hilo propio, se lee alli; sin el, aqui y poco a poco.
    hilo: Option<Hilo>,
    /// La ventana a la que despierta el hilo (cero sin hilo).
    hwnd: isize,
    /// Se esta deslizando la vista: una subida por fotograma
    /// ([`Miniaturas::deslizando`]).
    deslizando: bool,
    /// Cuantas previas se subieron en este fotograma.
    subidas: usize,
    /// Quedaron previas sin subir por deslizar: hace falta otro fotograma.
    aplazadas: bool,
}

impl Miniaturas {
    pub fn nuevo() -> Self {
        Self::con_lado(LADO)
    }

    /// Con otro tamano de guardado: la vista previa de una foto en su
    /// burbuja mide 260 px y con 164 se veria pastosa.
    pub fn con_lado(lado: u32) -> Self {
        Self {
            por_ruta: HashMap::new(),
            lado,
            cupo: Cupo::nuevo(pindesk_render::memoria::presupuesto(CUPO_BYTES)),
            pool: pindesk_nivel::PoolDeMapas::nuevo(pindesk_render::memoria::presupuesto(
                POOL_BYTES,
            )),
            hilo: None,
            hwnd: 0,
            deslizando: false,
            subidas: 0,
            aplazadas: false,
        }
    }

    /// **Si se esta deslizando la vista** (la rueda animada o arrastrando la
    /// barra): mientras, solo se sube a la GPU una previa por fotograma, y
    /// solo de lo que se pide en [`Miniaturas::asegurar`] (lo que se ve).
    /// Lo que espera se sube en los fotogramas siguientes: la ventana se
    /// despierta sola y [`Miniaturas::recoger`] dice que hay que pintar.
    ///
    /// Lo pone el bucle del chat en cada vuelta con su `Desliz`; mientras
    /// nadie lo llame, todo sube como antes.
    pub fn deslizando(&mut self, si: bool) {
        self.deslizando = si;
    }

    /// **Que lea en su propio hilo**, a prioridad por debajo de lo normal, y
    /// despierte a la ventana `hwnd` con cada foto leida. `asegurar` deja
    /// entonces de leer: pide, y lo pedido llega en [`Miniaturas::recoger`].
    ///
    /// Con la raiz de datos de la aplicacion fijada (`oscuro::ubicacion`),
    /// el hilo guarda y lee las previas en disco (`cache_previas`).
    pub fn en_segundo_plano(mut self, hwnd: isize) -> Self {
        let cola: Arc<(Mutex<Cola>, Condvar)> = Arc::default();
        let suya = cola.clone();
        let lado = self.lado;
        let cache = crate::oscuro::ubicacion().map(|u| {
            CachePrevias::en(
                u.raiz(),
                pindesk_render::memoria::presupuesto(TOPE_DISCO) as u64,
            )
        });
        self.hwnd = hwnd;
        let hecho = std::thread::Builder::new()
            .name("vistas-previas".into())
            .spawn(move || hilo_de_lectura(&suya, lado, hwnd, cache));
        match hecho {
            Ok(_) => self.hilo = Some(Hilo { cola }),
            // Sin hilo se sigue leyendo aqui, como siempre: peor, pero se ve.
            Err(e) => tracing::warn!(?e, "sin hilo de vistas previas"),
        }
        self
    }

    /// Empieza otro fotograma: lo que no se vuelva a pedir en este puede
    /// soltarse si no cabe, y lo urgente de antes que ya no se ve se cancela
    /// (si se sigue viendo, el fotograma lo vuelve a pedir enseguida).
    pub fn nuevo_fotograma(&mut self) {
        self.cupo.nuevo_fotograma();
        self.subidas = 0;
        let Some(h) = &self.hilo else { return };
        let urgentes = {
            let (m, _) = &*h.cola;
            let Ok(mut c) = m.lock() else { return };
            let urgentes = std::mem::take(&mut c.urgentes);
            urgentes
                .into_iter()
                .filter(|r| !c.luego.contains(r))
                .collect::<Vec<_>>()
        };
        for ruta in urgentes {
            self.olvidar_si_en_camino(&ruta);
        }
    }

    /// **Lo que se va a ver pronto**, en el orden en que hara falta: se lee
    /// en cuanto no quede nada de lo que se ve. Sustituye a la precarga de
    /// antes: lo que ya no esta en la lista y aun no se habia leido se
    /// cancela. Sin hilo propio no hace nada: leer aqui lo que no se ve
    /// seria dar tirones por adelantado.
    pub fn precargar(&mut self, rutas: &[PathBuf]) {
        let Some(h) = &self.hilo else { return };
        let mut cancelar = Vec::new();
        {
            let (m, cv) = &*h.cola;
            let Ok(mut c) = m.lock() else { return };
            let antes = std::mem::take(&mut c.luego);
            for ruta in rutas {
                match self.por_ruta.get(ruta) {
                    Some(Estado::Hecha(_)) => self.cupo.usar(ruta),
                    Some(Estado::Imposible) => {}
                    // En camino: sigue en su cola si estaba en esta; si no,
                    // es urgente o ya la tiene el hilo.
                    Some(Estado::EnCamino(_)) => {
                        if antes.contains(ruta) && !c.luego.contains(ruta) {
                            c.luego.push_back(ruta.clone());
                        }
                    }
                    None => {
                        self.por_ruta.insert(ruta.clone(), Estado::EnCamino(None));
                        c.luego.push_back(ruta.clone());
                    }
                }
            }
            // Lo que se pidio y ya queda lejos, sin leer: fuera.
            cancelar.extend(
                antes
                    .into_iter()
                    .filter(|r| !c.luego.contains(r) && !c.urgentes.contains(r)),
            );
            if !c.luego.is_empty() {
                cv.notify_one();
            }
        }
        for ruta in cancelar {
            self.olvidar_si_en_camino(&ruta);
        }
    }

    /// Recoge lo que haya leido el hilo. Devuelve si llego algo (o si
    /// quedo algo por subir al deslizar): entonces hay que pintar, que alguna
    /// burbuja tiene ya su foto o su borroso.
    pub fn recoger(&mut self) -> bool {
        let aplazadas = std::mem::take(&mut self.aplazadas);
        let Some(h) = &self.hilo else {
            return aplazadas;
        };
        let listas = {
            let (m, _) = &*h.cola;
            let Ok(mut c) = m.lock() else {
                return aplazadas;
            };
            std::mem::take(&mut c.listas)
        };
        let llego = !listas.is_empty();
        for (ruta, llegada) in listas {
            let miniatura = |l: Leida| Miniatura {
                pixeles: l.pixeles,
                ancho: l.ancho,
                alto: l.alto,
                bitmap: None,
            };
            match llegada {
                // El borroso solo vale para lo que aun se espera.
                Llegada::Borrosa(l) => {
                    if let Some(Estado::EnCamino(b)) = self.por_ruta.get_mut(&ruta) {
                        *b = Some(miniatura(l));
                    }
                }
                Llegada::Hecha(Some(l)) => self.guardar(ruta, Estado::Hecha(miniatura(l))),
                Llegada::Hecha(None) => self.guardar(ruta, Estado::Imposible),
            }
        }
        llego || aplazadas
    }

    /// Apunta lo leido y, si ya no cabe, suelta lo que hace mas que no se ve.
    /// Lo soltado por viejo deja su bitmap en el pool.
    fn guardar(&mut self, ruta: PathBuf, estado: Estado) {
        if let Estado::Hecha(m) = &estado {
            for fuera in self.cupo.meter(ruta.clone(), m.bytes()) {
                if let Some(Estado::Hecha(v)) = self.por_ruta.remove(&fuera)
                    && let Some(b) = v.bitmap
                {
                    self.pool.soltar(v.ancho, v.alto, b);
                }
            }
        }
        self.por_ruta.insert(ruta, estado);
    }

    /// **Falta memoria** (`pindesk_nivel::presion`): con
    /// [`Recorte::Mitad`](pindesk_nivel::presion::Recorte::Mitad) se queda
    /// la mitad (lo de uso mas reciente) y el pool a la mitad; con
    /// [`Recorte::Todo`](pindesk_nivel::presion::Recorte::Todo), solo lo que
    /// se ve y el pool vacio. Lo soltado no va al pool. Devuelve cuantas
    /// solto.
    pub fn recortar(&mut self, recorte: pindesk_nivel::presion::Recorte) -> usize {
        use pindesk_nivel::presion::Recorte;
        let fuera = match recorte {
            Recorte::Nada => return 0,
            Recorte::Mitad => {
                self.pool.a_la_mitad();
                self.cupo.a_la_mitad()
            }
            Recorte::Todo => {
                self.pool.vaciar();
                self.cupo.lo_que_no_se_ve()
            }
        };
        for ruta in &fuera {
            self.por_ruta.remove(ruta);
        }
        fuera.len()
    }

    /// Una ruta pedida que se deja de querer antes de leerla vuelve a ser
    /// desconocida: si se vuelve a ver, se pedira otra vez.
    fn olvidar_si_en_camino(&mut self, ruta: &Path) {
        if matches!(self.por_ruta.get(ruta), Some(Estado::EnCamino(_))) {
            self.por_ruta.remove(ruta);
        }
    }

    /// Pide `ruta` a su hilo delante de la precarga, salvo que ya la tenga.
    fn pedir_urgente(&mut self, ruta: &Path) {
        let Some(h) = &self.hilo else { return };
        let ya_pedida = matches!(self.por_ruta.get(ruta), Some(Estado::EnCamino(_)));
        let (m, cv) = &*h.cola;
        let Ok(mut c) = m.lock() else { return };
        if c.urgentes.iter().any(|r| r == ruta) {
            return;
        }
        let en_la_precarga = c.luego.iter().position(|r| r == ruta);
        if let Some(k) = en_la_precarga {
            c.luego.remove(k);
        } else if ya_pedida {
            // En camino y en ninguna cola: la esta leyendo el hilo.
            return;
        }
        c.urgentes.push_back(ruta.to_path_buf());
        cv.notify_one();
        drop(c);
        // Si ya estaba en camino, con su borroso si lo tiene.
        self.por_ruta
            .entry(ruta.to_path_buf())
            .or_insert(Estado::EnCamino(None));
    }

    /// Carga y sube lo que haga falta de `rutas`, hasta el cupo del
    /// fotograma. Se llama ANTES de pintar, nunca dentro: crear recursos de
    /// dibujo a medio fotograma es justo lo que no se puede hacer.
    ///
    /// Devuelve si quedaron rutas sin leer por el cupo: quien llama tiene que
    /// pedir otro fotograma, o las que faltan no saldrian hasta que el
    /// usuario moviera el raton.
    ///
    /// Con hilo propio (`en_segundo_plano`) no lee nada: pide lo que falte,
    /// delante de la precarga, y no cuenta como que falte, que lo pedido
    /// despierta a la ventana al llegar.
    ///
    /// Deslizando ([`Miniaturas::deslizando`]) sube una sola previa por
    /// fotograma; las demas, en los siguientes.
    pub fn asegurar(&mut self, rutas: &[PathBuf], motor: &MotorRender) -> bool {
        let mut cupo = POR_FOTOGRAMA;
        let mut faltan = false;
        for ruta in rutas {
            self.cupo.usar(ruta);
            if self.hilo.is_some() {
                if matches!(self.por_ruta.get(ruta), None | Some(Estado::EnCamino(_))) {
                    self.pedir_urgente(ruta);
                }
            } else if !self.por_ruta.contains_key(ruta) {
                if cupo == 0 {
                    // Las que faltan llegan en los fotogramas siguientes;
                    // mientras, su celda ensena el nombre.
                    faltan = true;
                    break;
                }
                cupo -= 1;
                let estado = match cargar_reducida(ruta, self.lado) {
                    Some(m) => Estado::Hecha(m),
                    None => Estado::Imposible,
                };
                self.guardar(ruta.clone(), estado);
            }
            // El borroso mientras llega: diminuto, se sube siempre (y se
            // quedan sus pixeles, que son nada).
            if let Some(Estado::EnCamino(Some(b))) = self.por_ruta.get_mut(ruta) {
                if b.bitmap.is_none() {
                    b.bitmap = motor
                        .bitmap_desde_pixeles_premultiplicado(b.ancho, b.alto, &b.pixeles)
                        .ok();
                }
                continue;
            }
            let Some(Estado::Hecha(m)) = self.por_ruta.get_mut(ruta) else {
                continue;
            };
            if m.bitmap.is_none() {
                if self.deslizando && self.subidas >= 1 {
                    // Deslizando, una por fotograma: esta en el siguiente.
                    self.aplazadas = true;
                    continue;
                }
                self.subidas += 1;
                // Uno del pool de su medida si lo hay; si no, uno nuevo. Los
                // dos premultiplican en los mismos pixeles: ya no valen
                // para volver a subirlos.
                let subido = match self.pool.tomar(m.ancho, m.alto) {
                    Some(b) => motor
                        .rellenar_bitmap(&b, m.ancho, m.alto, &mut m.pixeles)
                        .map(|()| b),
                    None => motor.bitmap_premultiplicando(m.ancho, m.alto, &mut m.pixeles),
                };
                match subido {
                    Ok(b) => {
                        m.bitmap = Some(b);
                        // Ya esta en la GPU: la copia de aqui sobra.
                        m.pixeles = Vec::new();
                    }
                    // Se olvida y se vuelve a leer (en su hilo, o aqui en el
                    // fotograma siguiente): a diferencia de un fichero que
                    // no esta, subir puede fallar por algo pasajero —el
                    // dispositivo perdiendose— y arreglarse.
                    Err(e) => {
                        tracing::warn!(?e, ruta = %ruta.display(), "no se pudo subir la miniatura");
                        self.por_ruta.remove(ruta);
                        self.cupo.quitar(ruta);
                        faltan |= self.hilo.is_none();
                    }
                }
            }
        }
        if self.aplazadas && self.hwnd != 0 {
            // Que la ventana vuelva aunque no se mueva nada: `recoger` dira
            // que hay que pintar.
            pindesk_shell::overlay::despertar(self.hwnd);
        }
        faltan
    }

    /// La miniatura ya lista de una ruta, con su tamano.
    ///
    /// `None` tanto si aun no ha llegado su turno como si el fichero no se
    /// pudo leer: quien pinta hace lo mismo en los dos casos —ensenar el
    /// recuadro con el nombre— y distinguirlos solo complicaria ese sitio.
    ///
    /// Mientras llega, el borroso de la foto si se tiene (con sus medidas,
    /// pequenas pero de la misma proporcion): quien pinta lo estira a la
    /// caja de la foto como estiraria la previa.
    pub fn ya(&self, ruta: &Path) -> Option<(&ID2D1Bitmap1, u32, u32)> {
        match self.por_ruta.get(ruta) {
            Some(Estado::Hecha(m)) | Some(Estado::EnCamino(Some(m))) => {
                Some((m.bitmap.as_ref()?, m.ancho, m.alto))
            }
            _ => None,
        }
    }

    /// Si una ruta todavia no se ha intentado leer. Lo que no se pudo leer
    /// no cuenta: volver a pedirlo no lo va a arreglar, y pedir fotogramas
    /// para nada mantendria la ventana despierta. Lo pedido a su hilo
    /// tampoco: llegara solo, y despertara a la ventana.
    pub fn pendiente(&self, ruta: &Path) -> bool {
        !self.por_ruta.contains_key(ruta)
    }

    /// Suelta los bitmaps: es lo que hay que hacer cuando se pierde el
    /// dispositivo de dibujo. Lo que ya se habia subido no guarda sus
    /// pixeles, asi que se olvida y se vuelve a leer del disco al pedirlo
    /// (en su hilo, si lo tiene); lo que aun esperaba a subir se queda.
    pub fn soltar(&mut self) {
        // Los del pool tampoco valen ya.
        self.pool.vaciar();
        let mut olvidar = Vec::new();
        for (ruta, estado) in self.por_ruta.iter_mut() {
            match estado {
                Estado::Hecha(m) => {
                    m.bitmap = None;
                    if m.pixeles.is_empty() {
                        olvidar.push(ruta.clone());
                    }
                }
                // El borroso guarda sus pixeles: se vuelve a subir.
                Estado::EnCamino(Some(b)) => b.bitmap = None,
                _ => {}
            }
        }
        for ruta in olvidar {
            self.por_ruta.remove(&ruta);
            self.cupo.quitar(&ruta);
        }
    }

    /// Cuantas rutas se conocen, buenas y malas. Solo lo miran las pruebas.
    #[cfg(test)]
    fn cuantas(&self) -> usize {
        self.por_ruta.len()
    }
}

/// Pinta un bitmap dentro de `destino` llenandolo, recortando lo que sobre.
///
/// Recorta en vez de encajarlo entero porque es una cuadricula: una foto
/// apaisada y una vertical tienen que ocupar la misma celda, y dejar bandas
/// de fondo a los lados haria que la rejilla pareciera rota. Es lo que hacen
/// Telegram y cualquier galeria.
pub fn pintar_recortado(p: &Pintor, b: &ID2D1Bitmap1, destino: RectF, ancho: u32, alto: u32) {
    let fuente = recorte_central(ancho, alto, destino.ancho, destino.alto);
    // Lineal y no cubica: la miniatura ya se guardo reducida con cuidado, y
    // lo que queda aqui es un ajuste pequeno de nada.
    p.bitmap_con(b, destino, Some(fuente), Interpolacion::Lineal);
}

/// Que trozo de una imagen de `ancho`x`alto` hay que tomar para llenar una
/// caja con esa proporcion, tomandolo del centro.
fn recorte_central(ancho: u32, alto: u32, caja_ancho: f32, caja_alto: f32) -> RectF {
    let (w, h) = (ancho as f32, alto as f32);
    let entera = RectF {
        x: 0.0,
        y: 0.0,
        ancho: w,
        alto: h,
    };
    if w <= 0.0 || h <= 0.0 || caja_ancho <= 0.0 || caja_alto <= 0.0 {
        return entera;
    }
    let quiere = caja_ancho / caja_alto;
    let tiene = w / h;
    if tiene > quiere {
        // Sobra por los lados: se toma una franja vertical del centro.
        let usado = h * quiere;
        RectF {
            x: (w - usado) / 2.0,
            y: 0.0,
            ancho: usado,
            alto: h,
        }
    } else {
        // Sobra por arriba y por abajo.
        let usado = w / quiere;
        RectF {
            x: 0.0,
            y: (h - usado) / 2.0,
            ancho: w,
            alto: usado,
        }
    }
}

/// **Lo que se lee para la miniatura de `ruta`**: la propia ruta, si es
/// una foto o un video. Un Revit, un plano o un documento no tienen
/// miniatura: se ensenan con el logo de su tipo (15-nov-2026,
/// `pindesk_ui::logo_de_tipo`), asi que ni se intenta leerlos como imagen.
fn fuente(ruta: &Path) -> Option<std::borrow::Cow<'_, Path>> {
    // Lo desconocido o sin extension se sigue intentando (un PNG sin nombre
    // del portapapeles); lo que seguro es un documento, no.
    let documento = pindesk_ui::logo_de_tipo::es_documento(&ruta.to_string_lossy());
    (!documento).then_some(std::borrow::Cow::Borrowed(ruta))
}

/// Lee una imagen del disco y la deja en tamano de miniatura.
fn cargar_reducida(ruta: &Path, lado: u32) -> Option<Miniatura> {
    let ruta = &*fuente(ruta)?;
    let imagen = pindesk_codec::imagen::cargar(ruta)
        .inspect_err(
            |e| tracing::info!(?e, ruta = %ruta.display(), "no es una imagen que sepamos leer"),
        )
        .ok()?;
    reducir(imagen, lado)
}

/// El hilo que lee las miniaturas pedidas: lo urgente primero, luego la
/// precarga, y avisa a la ventana con cada una.
///
/// Con la cache de disco (`cache`): antes de descomprimir una foto que no
/// esta guardada, manda su borroso (y el de las demas urgentes que esperan
/// detras), para que lo que se ve no sea un recuadro vacio mientras tanto.
fn hilo_de_lectura(
    cola: &(Mutex<Cola>, Condvar),
    lado: u32,
    hwnd: isize,
    cache: Option<CachePrevias>,
) {
    // Cede la CPU a la ventana: esto es trabajo por adelantado.
    pindesk_shell::prioridad::hilo_por_debajo_de_lo_normal();
    if let Some(c) = &cache {
        // Lo que quedo de la ultima vez, fuera, en su propio hilo.
        c.podar_en_segundo_plano();
    }
    let (m, cv) = cola;
    // Las rutas cuyo borroso ya se mando (o se miro y no habia).
    let mut avisadas: HashSet<PathBuf> = HashSet::new();
    // Deja lo leido a la ventana y la despierta. `false` si se cerro.
    let entregar = |llegadas: Vec<(PathBuf, Llegada)>| -> bool {
        let Ok(mut c) = m.lock() else { return false };
        if c.cerrar {
            return false;
        }
        c.listas.extend(llegadas);
        drop(c);
        if hwnd != 0 {
            pindesk_shell::overlay::despertar(hwnd);
        }
        true
    };
    // Los borrosos de `rutas` que esten en el indice, una vez por ruta.
    let borrosas = |rutas: Vec<PathBuf>, avisadas: &mut HashSet<PathBuf>| {
        let Some(c) = &cache else {
            return Vec::new();
        };
        rutas
            .into_iter()
            .filter(|r| avisadas.insert(r.clone()))
            .filter_map(|r| {
                let (b, _) = c.borroso(&r)?;
                Some((r, Llegada::Borrosa(leida_de_borroso(&b))))
            })
            .collect::<Vec<_>>()
    };
    loop {
        let (ruta, detras) = {
            let Ok(mut c) = m.lock() else { return };
            loop {
                if c.cerrar {
                    return;
                }
                if let Some(r) = c.urgentes.pop_front().or_else(|| c.luego.pop_front()) {
                    let detras: Vec<PathBuf> = if cache.is_some() {
                        c.urgentes
                            .iter()
                            .filter(|r| !avisadas.contains(*r))
                            .cloned()
                            .collect()
                    } else {
                        Vec::new()
                    };
                    break (r, detras);
                }
                c = match cv.wait(c) {
                    Ok(c) => c,
                    Err(_) => return,
                };
            }
        };
        let delante = borrosas(detras, &mut avisadas);
        if !delante.is_empty() && !entregar(delante) {
            return;
        }
        let (leida, pendiente) = leer_a_la_medida(&ruta, lado, cache.as_ref(), || {
            // No estaba guardada: su borroso mientras se descomprime.
            let suyo = borrosas(vec![ruta.clone()], &mut avisadas);
            !suyo.is_empty() && !entregar(suyo)
        });
        avisadas.remove(&ruta);
        if avisadas.len() > 4096 {
            avisadas.clear();
        }
        if !entregar(vec![(ruta.clone(), Llegada::Hecha(leida))]) {
            return;
        }
        // A disco despues de entregarla: la ventana no espera a escribir.
        if let (Some(c), Some(p)) = (&cache, pendiente) {
            p.escribir(c, &ruta, lado);
        }
    }
}

/// El borroso de una foto, ampliado y suavizado, como una miniatura mas.
fn leida_de_borroso(b: &Borroso) -> Leida {
    let s = b.suavizado(AMPLIAR_BORROSO);
    Leida {
        pixeles: s.rgba,
        ancho: s.ancho,
        alto: s.alto,
    }
}

/// Lo que queda por guardar en la cache de disco de una foto leida.
struct PorGuardar {
    firma: Firma,
    original: (u32, u32),
    borroso: Option<Borroso>,
    /// La previa ya codificada; `None` si no merece guardarla (una foto que
    /// ya era de su tamano se lee enseguida).
    bytes: Option<Vec<u8>>,
}

impl PorGuardar {
    fn escribir(self, cache: &CachePrevias, ruta: &Path, lado: u32) {
        if let Some(b) = &self.bytes
            && let Err(e) = cache.guardar_codificada(ruta, self.firma, lado, b)
        {
            tracing::debug!(?e, ruta = %ruta.display(), "no se pudo guardar la previa");
        }
        if let Some(b) = &self.borroso {
            cache.apuntar(ruta, self.firma, self.original, b);
        }
    }
}

/// Lee una foto ya a la medida de la miniatura: de su previa guardada en
/// disco si esta (y la foto no cambio); si no, con WIC, que reduce un JPEG
/// en su propia transformada, que cuesta mucho menos que descomprimirlo
/// entero y encogerlo despues. Si eso no sale (un formato que Windows no
/// trae), por el camino de siempre.
///
/// `antes_de_leer` se llama justo antes de descomprimir (no si estaba en
/// disco); si devuelve `true`, se deja (el hilo se cierra). Con la cache,
/// tambien devuelve lo que hay que guardar en ella.
fn leer_a_la_medida(
    ruta: &Path,
    lado: u32,
    cache: Option<&CachePrevias>,
    antes_de_leer: impl FnOnce() -> bool,
) -> (Option<Leida>, Option<PorGuardar>) {
    if let Some(p) = cache.and_then(|c| c.leer(ruta, lado)) {
        return (
            Some(Leida {
                pixeles: p.pixeles,
                ancho: p.ancho,
                alto: p.alto,
            }),
            None,
        );
    }
    if antes_de_leer() {
        return (None, None);
    }
    // La version que se lee: si cambia mientras, la guardada no se
    // encontrara con la nueva y se leera otra vez.
    let firma = cache.and_then(|_| Firma::de(ruta));
    // Un documento (un Revit, un plano...) no se lee: lleva su logo.
    let Some(origen) = fuente(ruta) else {
        return (None, None);
    };
    let leida = match pindesk_codec::vista::cargar_para_ver(&origen, (lado, lado)) {
        Ok(v) => {
            let original = (v.ancho_completo, v.alto_completo);
            reducir(v.imagen, lado).map(|m| (m, original))
        }
        Err(_) => pindesk_codec::imagen::cargar(&origen)
            .inspect_err(
                |e| tracing::info!(?e, ruta = %ruta.display(), "no es una imagen que sepamos leer"),
            )
            .ok()
            .and_then(|i| {
                let original = (i.ancho, i.alto);
                reducir(i, lado).map(|m| (m, original))
            }),
    };
    let Some((m, original)) = leida else {
        return (None, None);
    };
    let por_guardar = firma.map(|firma| {
        let borroso = Borroso::de(&m.pixeles, m.ancho, m.alto);
        let reducida = original.0.max(original.1) > lado;
        let bytes = borroso.as_ref().filter(|_| reducida).map(|b| {
            cache_previas::codificar_partes(
                ruta,
                firma,
                lado,
                original,
                (m.ancho, m.alto),
                &m.pixeles,
                b,
            )
        });
        PorGuardar {
            firma,
            original,
            borroso,
            bytes,
        }
    });
    (
        Some(Leida {
            pixeles: m.pixeles,
            ancho: m.ancho,
            alto: m.alto,
        }),
        por_guardar,
    )
}

/// Deja una imagen ya leida en tamano de miniatura.
fn reducir(imagen: pindesk_codec::ImagenRgba, lado: u32) -> Option<Miniatura> {
    if imagen.ancho == 0 || imagen.alto == 0 {
        return None;
    }
    let imagen = match encoger_a(imagen.ancho, imagen.alto, lado) {
        None => imagen,
        Some((w, h)) => pindesk_codec::redimensionar(imagen, w, h)
            .inspect_err(|e| tracing::warn!(?e, "no se pudo reducir la miniatura"))
            .ok()?,
    };
    Some(Miniatura {
        pixeles: imagen.pixeles,
        ancho: imagen.ancho,
        alto: imagen.alto,
        bitmap: None,
    })
}

/// A que tamano reducir una imagen para que su lado mayor sea `lado`.
/// `None` si ya es igual o mas pequena: una foto pequena NO se agranda, que
/// solo gastaria memoria y se veria igual de mal.
fn encoger_a(ancho: u32, alto: u32, lado: u32) -> Option<(u32, u32)> {
    let mayor = ancho.max(alto);
    if mayor <= lado || mayor == 0 {
        return None;
    }
    let factor = lado as f64 / mayor as f64;
    Some((
        ((ancho as f64 * factor).round() as u32).max(1),
        ((alto as f64 * factor).round() as u32).max(1),
    ))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_foto_grande_se_encoge_guardando_su_proporcion() {
        let (w, h) = encoger_a(4000, 3000, 164).expect("4000 pasa de 164");
        assert_eq!(w, 164);
        assert_eq!(h, 123, "tres cuartos de 164");
        // La alta se mide por su lado mayor, que es el alto.
        assert_eq!(encoger_a(1000, 2000, 164), Some((82, 164)));
    }

    #[test]
    fn una_foto_pequena_no_se_agranda() {
        // Caso negativo: agrandar no mejora nada y gasta memoria.
        assert_eq!(encoger_a(80, 60, 164), None);
        assert_eq!(encoger_a(164, 164, 164), None, "justo el tope tampoco");
        // Ni una degenerada tumba la cuenta.
        assert_eq!(encoger_a(0, 0, 164), None);
    }

    #[test]
    fn una_franja_muy_larga_no_se_queda_en_cero_pixeles() {
        // 2000x3 reducido a 164 de lado mayor da 0,246 de alto: redondear a
        // cero dejaria una imagen sin pixeles, y subirla fallaria.
        assert_eq!(encoger_a(2000, 3, 164), Some((164, 1)));
    }

    #[test]
    fn el_recorte_de_una_apaisada_toma_una_franja_del_centro() {
        // Una foto 200x100 en una celda cuadrada: sobra por los lados.
        let r = recorte_central(200, 100, 80.0, 80.0);
        assert_eq!((r.ancho, r.alto), (100.0, 100.0), "un cuadrado de lado 100");
        assert_eq!((r.x, r.y), (50.0, 0.0), "sobra lo mismo a cada lado");
    }

    #[test]
    fn el_recorte_de_una_vertical_toma_una_franja_de_enmedio() {
        let r = recorte_central(100, 200, 80.0, 80.0);
        assert_eq!((r.ancho, r.alto), (100.0, 100.0));
        assert_eq!((r.x, r.y), (0.0, 50.0));
    }

    #[test]
    fn una_foto_que_ya_encaja_se_toma_entera() {
        let r = recorte_central(120, 60, 40.0, 20.0);
        assert_eq!((r.x, r.y, r.ancho, r.alto), (0.0, 0.0, 120.0, 60.0));
        // Y una caja sin tamano no hace dividir por cero.
        let r = recorte_central(120, 60, 0.0, 0.0);
        assert_eq!((r.ancho, r.alto), (120.0, 60.0));
    }

    #[test]
    fn lo_que_no_se_puede_leer_se_apunta_como_imposible_y_no_se_reintenta() {
        let mut m = Miniaturas::nuevo();
        let ruta = Path::new("no-existe-de-verdad-0f3a.png");
        // Caso negativo: un fichero que no esta no da miniatura.
        assert!(cargar_reducida(ruta, LADO).is_none());
        m.por_ruta.insert(ruta.to_path_buf(), Estado::Imposible);
        assert_eq!(m.cuantas(), 1);
        assert!(
            matches!(m.por_ruta.get(ruta), Some(Estado::Imposible)),
            "queda apuntado, para no volver a tocar el disco"
        );
    }

    #[test]
    fn con_el_dispositivo_perdido_lo_subido_se_olvida_y_lo_que_esperaba_se_queda() {
        let mut m = Miniaturas::nuevo();
        let subida = PathBuf::from("subida.png");
        let esperando = PathBuf::from("esperando.png");
        // Ya en la GPU: sin pixeles (el bitmap no se puede hacer sin
        // dispositivo en una prueba; basta con que no tenga pixeles).
        m.guardar(
            subida.clone(),
            Estado::Hecha(Miniatura {
                pixeles: Vec::new(),
                ancho: 10,
                alto: 10,
                bitmap: None,
            }),
        );
        m.guardar(
            esperando.clone(),
            Estado::Hecha(Miniatura {
                pixeles: vec![0; 10 * 10 * 4],
                ancho: 10,
                alto: 10,
                bitmap: None,
            }),
        );
        assert_eq!(m.cupo.usado(), 2 * 400, "una copia cada una");
        m.soltar();
        assert!(m.pendiente(&subida), "se volvera a leer del disco");
        assert!(!m.pendiente(&esperando), "sus pixeles siguen aqui");
        assert_eq!(m.cupo.usado(), 400, "y lo olvidado sale de las cuentas");
    }

    #[test]
    fn lo_que_no_esta_cargado_no_da_miniatura() {
        let mut m = Miniaturas::nuevo();
        let ruta = Path::new("ni-cargada-ni-nada.png");
        assert!(m.ya(ruta).is_none(), "sin cargar no hay nada que pintar");
        // Y una que se supo imposible tampoco la da, aunque se conozca.
        m.por_ruta.insert(ruta.to_path_buf(), Estado::Imposible);
        assert!(m.ya(ruta).is_none());
    }

    #[test]
    fn el_borroso_vale_mientras_se_espera_y_la_previa_lo_sustituye() {
        let mut m = Miniaturas::nuevo();
        let cola: Arc<(Mutex<Cola>, Condvar)> = Arc::default();
        m.hilo = Some(Hilo { cola: cola.clone() });
        let esperada = PathBuf::from("esperada.jpg");
        let cancelada = PathBuf::from("cancelada.jpg");
        m.precargar(std::slice::from_ref(&esperada));
        let leida = |lado: u32| Leida {
            pixeles: vec![9; (lado * lado * 4) as usize],
            ancho: lado,
            alto: lado,
        };
        cola.0.lock().unwrap().listas.extend([
            (esperada.clone(), Llegada::Borrosa(leida(4))),
            // Llega el borroso de una que ya no se espera: no se apunta.
            (cancelada.clone(), Llegada::Borrosa(leida(4))),
        ]);
        assert!(m.recoger(), "hay que pintar el borroso");
        assert!(matches!(
            m.por_ruta.get(&esperada),
            Some(Estado::EnCamino(Some(b))) if b.ancho == 4
        ));
        assert!(m.pendiente(&cancelada));
        assert!(m.ya(&esperada).is_none(), "sin subir no hay que pintar");
        // Con el dispositivo perdido se queda (sus pixeles siguen aqui).
        m.soltar();
        assert!(matches!(
            m.por_ruta.get(&esperada),
            Some(Estado::EnCamino(Some(_)))
        ));
        // La previa de verdad lo sustituye, y entra en el cupo.
        cola.0
            .lock()
            .unwrap()
            .listas
            .push((esperada.clone(), Llegada::Hecha(Some(leida(10)))));
        assert!(m.recoger());
        assert!(matches!(
            m.por_ruta.get(&esperada),
            Some(Estado::Hecha(p)) if p.ancho == 10
        ));
        assert_eq!(m.cupo.usado(), 400);
        assert!(!m.recoger(), "nada mas");
    }

    #[test]
    fn deslizando_lo_que_espera_a_subir_pide_otro_fotograma() {
        let mut m = Miniaturas::nuevo();
        m.deslizando(true);
        // Lo que deja `asegurar` cuando aplaza una subida (sin GPU en la
        // prueba): `recoger` dice que hay que pintar, una vez.
        m.aplazadas = true;
        assert!(m.recoger());
        assert!(!m.recoger());
        m.subidas = 1;
        m.nuevo_fotograma();
        assert_eq!(m.subidas, 0, "cada fotograma su subida");
    }

    #[test]
    fn lo_precargado_que_queda_lejos_se_cancela_sin_leerlo() {
        let mut m = Miniaturas::nuevo();
        // Un hilo de mentira: la cola sin nadie que la vacie, para ver que
        // queda pedido y que se cancela.
        m.hilo = Some(Hilo {
            cola: Arc::default(),
        });
        let a = PathBuf::from("precarga-a.png");
        let b = PathBuf::from("precarga-b.png");
        m.precargar(&[a.clone(), b.clone()]);
        assert!(!m.pendiente(&a), "pedida: no hace falta otro fotograma");
        // La vista se fue: solo queda la «b» en la precarga.
        m.precargar(std::slice::from_ref(&b));
        assert!(
            m.pendiente(&a),
            "cancelada: si vuelve a verse, se pide otra vez"
        );
        assert!(!m.pendiente(&b));
        let cola = m.hilo.as_ref().map(|h| h.cola.clone()).expect("hilo");
        let c = cola.0.lock().expect("cola");
        assert_eq!(c.luego, VecDeque::from([b]));
    }

    #[test]
    fn pasado_el_cupo_se_suelta_lo_que_ya_no_se_ve() {
        let mut m = Miniaturas::nuevo();
        m.cupo = Cupo::nuevo(1000);
        let foto = |lado: u32| Miniatura {
            pixeles: vec![0; (lado * lado * 4) as usize],
            ancho: lado,
            alto: lado,
            bitmap: None,
        };
        // 2·10·10·4 = 800 bytes cada una: con dos ya no se cabe.
        m.guardar(PathBuf::from("vieja.png"), Estado::Hecha(foto(10)));
        m.cupo.nuevo_fotograma();
        m.guardar(PathBuf::from("nueva.png"), Estado::Hecha(foto(10)));
        assert!(m.pendiente(Path::new("vieja.png")), "soltada");
        assert!(!m.pendiente(Path::new("nueva.png")));
        assert_eq!(m.cupo.usado(), 800);
    }
}
