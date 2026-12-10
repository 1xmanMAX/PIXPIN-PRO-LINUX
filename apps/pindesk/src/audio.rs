//! **El reproductor de la aplicacion: uno para todo.**
//!
//! Es el `object Reproductor` del movil (`guardados/Reproductor.kt:9-19`) y
//! el razonamiento se copia entero: antes cada chat tenia su reproductor y
//! una nota de voz era un boton de play y poco mas —ni adelantar, ni
//! atrasar, ni velocidad— y al salir del chat se cortaba. Aqui vive el
//! estado —que suena, por donde va, a que velocidad— en un solo sitio, y lo
//! leen la barra de arriba, las burbujas del chat y la biblioteca.
//!
//! ## Por que un `thread_local` y no un `static`
//!
//! Lo que hay debajo es un `IMFMediaEngine`, que es un objeto COM del hilo
//! que lo creo. Un `static` global obligaria a un cerrojo y a prometer que
//! es seguro pasarlo entre hilos, que no lo es. La aplicacion reproduce
//! desde el hilo de la interfaz y solo desde ahi —es donde estan los botones
//! y la lista—, asi que el singleton vive en ese hilo y el compilador lo
//! vigila gratis.
//!
//! ## Lo que este modulo NO hace
//!
//! No pinta nada y no sabe de rotulos: la barra
//! (`BarraDelReproductor.kt:46-106`) y la pantalla de la letra viven en
//! `pindesk-ui`/`ventana_chat.rs` y se enganchan en la tanda de costura.
//! Aqui solo esta el estado y las ordenes.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use pindesk_audio::reloj::{self, Estado, Pista};
use pindesk_audio::salida::Salida;
use pindesk_audio::{ErrorAudio, SALTO_MS};
use pindesk_motor_audio::VigiaDeLaSalida;
use pindesk_shell::reproductor_sistema::{BotonDelSistema, MandosDelSistema};

thread_local! {
    /// El unico reproductor. Nace vacio y no abre la tarjeta hasta que
    /// alguien toca una nota.
    static REPRODUCTOR: RefCell<Reproductor> = RefCell::new(Reproductor::default());
    /// **Los mandos de Windows** mientras hay algo cargado (7-nov-2026,
    /// Android v0.173.0: «el sistema no reconoce que reproduzco musica; que
    /// salgan los mandos como con Spotify»). Nacen al sonar por primera vez y
    /// se van al descargar.
    static MANDOS: RefCell<Option<Mandos>> = const { RefCell::new(None) };
}

/// Lo que se le dijo a Windows de lo que suena.
struct Mandos {
    smtc: MandosDelSistema,
    /// Para pausar si se quitan los cascos.
    vigia: Option<VigiaDeLaSalida>,
    /// La pista que tiene puesta (titulo, caratula).
    ruta: Option<PathBuf>,
    /// Lo ultimo puesto en la barra: si sonaba, la duracion, la velocidad,
    /// cuando y por donde iba. Windows la mueve sola mientras suena.
    puesto: Option<(bool, i64, f32, std::time::Instant, i64)>,
}

#[derive(Default)]
struct Reproductor {
    salida: Option<Salida>,
    estado: Estado,
}

/// Lo que se sabe de lo que suena ahora mismo.
///
/// Devuelve una copia: quien pinta la lee y la suelta, y asi no se queda
/// nadie con el `RefCell` cogido mientras dibuja.
pub fn estado() -> Estado {
    REPRODUCTOR.with(|r| r.borrow().estado.clone())
}

/// Si hay algo cargado. La barra no se pinta cuando no lo hay
/// (`BarraDelReproductor.kt:48`).
pub fn hay_algo() -> bool {
    REPRODUCTOR.with(|r| r.borrow().estado.ruta.is_some())
}

/// Toca lo que ya suena: pausa o sigue. Toca otra cosa: la carga y arranca.
///
/// `Reproductor.alternar` (`Reproductor.kt:54-61`). Es lo que hace un clic
/// en la burbuja de una nota de voz y un clic en una fila de la biblioteca.
pub fn alternar(ruta: &Path, titulo: &str) -> Result<(), ErrorAudio> {
    let misma = REPRODUCTOR.with(|r| {
        let r = r.borrow();
        r.salida.is_some() && r.estado.ruta.as_deref() == Some(ruta)
    });
    if misma {
        if estado().sonando {
            pausar();
        } else {
            seguir()?;
        }
        return Ok(());
    }
    cargar(ruta, titulo, true)
}

/// Carga un audio, y opcionalmente arranca.
///
/// Suelta lo que hubiera antes: **uno solo a la vez**, como en el movil
/// (`Reproductor.cargar` :63-79). La velocidad **sobrevive** al cambio de
/// pista: quien escucha todo a `1,5x` no quiere volver a ponerlo.
pub fn cargar(ruta: &Path, titulo: &str, arrancar: bool) -> Result<(), ErrorAudio> {
    // Lo de antes de parar: `parar` olvida la cola, y la de quien carga de
    // ella sigue (Android 0.248). El bucle y el aleatorio se quedan.
    let antes = estado();
    parar();

    let salida = Salida::abrir(ruta)?;
    REPRODUCTOR.with(|r| {
        let mut r = r.borrow_mut();
        r.estado = Estado {
            ruta: Some(ruta.to_path_buf()),
            titulo: titulo.to_string(),
            sonando: false,
            posicion_ms: 0,
            // Todavia no se sabe: la carga es asincrona y la duracion
            // aparece en el primer latido que la encuentre.
            duracion_ms: 0,
            velocidad: antes.velocidad,
            repetir: antes.repetir,
            aleatorio: antes.aleatorio,
            // Un audio que no es de la cola la deja: vuelve a uno suelto.
            cola: if antes.cola.iter().any(|p| p.ruta == ruta) {
                antes.cola.clone()
            } else {
                Vec::new()
            },
        };
        r.salida = Some(salida);
    });

    if arrancar { seguir() } else { Ok(()) }
}

/// Arranca o sigue.
pub fn seguir() -> Result<(), ErrorAudio> {
    REPRODUCTOR.with(|r| {
        let mut r = r.borrow_mut();
        let velocidad = r.estado.velocidad;
        let Some(s) = r.salida.as_ref() else {
            return Ok(());
        };
        s.tocar(velocidad)?;
        r.estado.sonando = true;
        Ok(())
    })
}

pub fn pausar() {
    REPRODUCTOR.with(|r| {
        let mut r = r.borrow_mut();
        if let Some(s) = r.salida.as_ref() {
            s.pausar();
            let donde = s.posicion_ms();
            r.estado.posicion_ms = donde;
        }
        r.estado.sonando = false;
    });
}

/// Descarga lo que hubiera: la barra desaparece y se suelta la tarjeta.
///
/// Conserva la velocidad (`Reproductor.parar` :101-106).
pub fn parar() {
    REPRODUCTOR.with(|r| {
        let mut r = r.borrow_mut();
        // El `Drop` de `Salida` llama a `Shutdown`: soltarla es soltar el
        // motor y sus hilos.
        r.salida = None;
        r.estado = r.estado.vacio_conservando();
    });
    // Sin nada cargado, los mandos de Windows se van.
    MANDOS.with_borrow_mut(|m| *m = None);
}

/// Adelanta o atrasa. `SALTO_MS` en negativo para atras.
///
/// `Reproductor.saltar` (:109-115).
pub fn saltar(ms: i64) {
    REPRODUCTOR.with(|r| {
        let mut r = r.borrow_mut();
        let destino = reloj::destino_al_saltar(r.estado.posicion_ms, ms, r.estado.duracion_ms);
        if let Some(s) = r.salida.as_ref() {
            s.ir_a_ms(destino);
        }
        r.estado.posicion_ms = destino;
    });
}

/// Los diez segundos de los botones de la barra.
pub fn atras() {
    saltar(-SALTO_MS);
}

pub fn adelante() {
    saltar(SALTO_MS);
}

/// Va a un punto, en milisegundos (la barra del recuadro de Windows).
pub fn ir_a_ms(ms: i64) {
    REPRODUCTOR.with(|r| {
        let mut r = r.borrow_mut();
        let duracion = r.estado.duracion_ms;
        if duracion <= 0 {
            return;
        }
        let destino = ms.clamp(0, duracion);
        if let Some(s) = r.salida.as_ref() {
            s.ir_a_ms(destino);
        }
        r.estado.posicion_ms = destino;
    });
}

/// Va a un punto de la barra, de 0 a 1.
///
/// `Reproductor.irA` (:118-125). Sin duracion todavia no hace nada: pinchar
/// en la mitad de una barra que aun no sabe cuanto mide no significa nada, y
/// mandar a cero seria rebobinar sin que nadie lo pidiera.
pub fn ir_a(fraccion: f32) {
    REPRODUCTOR.with(|r| {
        let mut r = r.borrow_mut();
        let Some(destino) = reloj::destino_de_fraccion(fraccion, r.estado.duracion_ms) else {
            return;
        };
        if let Some(s) = r.salida.as_ref() {
            s.ir_a_ms(destino);
        }
        r.estado.posicion_ms = destino;
    });
}

/// La siguiente de las **cinco** velocidades, en ciclo.
///
/// `Reproductor.otraVelocidad` (:128-135). Devuelve la nueva para poder
/// rotular el boton sin volver a preguntar por el estado entero.
pub fn otra_velocidad() -> f32 {
    REPRODUCTOR.with(|r| {
        let mut r = r.borrow_mut();
        let nueva = reloj::siguiente_velocidad(r.estado.velocidad);
        r.estado.velocidad = nueva;
        if let Some(s) = r.salida.as_ref() {
            s.poner_velocidad(nueva);
        }
        nueva
    })
}

/// **Una velocidad concreta** (Android 0.247, `Reproductor.ponerVelocidad`):
/// la barra compacta va de 1× a 1,5× y a 2× con un clic, y las otras se
/// eligen en su «⋮».
pub fn poner_velocidad(nueva: f32) {
    if !(nueva.is_finite() && nueva > 0.0) {
        return;
    }
    REPRODUCTOR.with(|r| {
        let mut r = r.borrow_mut();
        r.estado.velocidad = nueva;
        if let Some(s) = r.salida.as_ref() {
            s.poner_velocidad(nueva);
        }
    });
}

/// **Toca `ruta` con `cola` detras** (la musica de la biblioteca, Android
/// 0.248): anterior y siguiente en la barra, y al acabar pasa sola a la
/// siguiente. Si ya es la que suena, pausa o sigue.
pub fn tocar_en_cola(ruta: &Path, titulo: &str, cola: Vec<Pista>) -> Result<(), ErrorAudio> {
    let misma = REPRODUCTOR.with(|r| {
        let r = r.borrow();
        r.salida.is_some() && r.estado.ruta.as_deref() == Some(ruta)
    });
    REPRODUCTOR.with(|r| r.borrow_mut().estado.cola = cola);
    if misma {
        return alternar(ruta, titulo);
    }
    cargar(ruta, titulo, true)
}

/// La siguiente de la cola (con el aleatorio, otra cualquiera). Sin cola no
/// hace nada.
pub fn siguiente() -> Result<(), ErrorAudio> {
    let e = estado();
    let Some(i) = pindesk_ui::reproductor::siguiente_en_la_cola(
        e.en_la_cola(),
        e.cola.len(),
        e.aleatorio,
        azar(),
    ) else {
        return Ok(());
    };
    let p = e.cola[i].clone();
    cargar(&p.ruta, &p.titulo, true)
}

/// La anterior de la cola. Pasados tres segundos, vuelve al principio de la
/// que suena (como todos los reproductores); sin cola, tambien.
pub fn anterior() -> Result<(), ErrorAudio> {
    let e = estado();
    if e.posicion_ms > pindesk_ui::reproductor::ANTERIOR_REINICIA_MS || e.cola.len() < 2 {
        ir_a_ms(0);
        return Ok(());
    }
    let Some(i) = pindesk_ui::reproductor::anterior_en_la_cola(e.en_la_cola(), e.cola.len()) else {
        return Ok(());
    };
    let p = e.cola[i].clone();
    cargar(&p.ruta, &p.titulo, true)
}

/// **«Cambiar por dónde suena»** del «⋮» de la barra (Android f53ee82d,
/// `SalidaDeAudio.alternar`): en el movil cambia entre el altavoz y el
/// auricular; en el PC suena por la salida de Windows, asi que se abre su
/// pagina de sonido, donde se elige.
pub fn elegir_la_salida() {
    if let Err(e) = pindesk_shell::abrir::abrir(std::path::Path::new("ms-settings:sound")) {
        tracing::warn!(?e, "no se pudo abrir la salida de sonido de Windows");
    }
}

/// Un numero cualquiera para el aleatorio: el reloj basta (no es para
/// nada que se tenga que adivinar).
fn azar() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        >> 17
}

/// El latido: se llama cada [`reloj::MS_ENTRE_LATIDOS`] desde el temporizador
/// de la ventana.
///
/// Hace tres cosas y las tres tienen que pasar aqui y no en un hilo aparte:
/// recoge la duracion en cuanto Media Foundation la sabe (la carga es
/// asincrona), copia por donde va, y rebobina al llegar al final, que es el
/// `setOnCompletionListener` del movil (`Reproductor.kt:69-72`).
///
/// Devuelve `true` si hay que repintar la barra.
///
/// Y pone al dia los mandos de Windows ([`al_sistema`]).
pub fn latido() -> bool {
    let (cambio, al_acabar) = latido_del_reproductor();
    // **Al acabar** (Android 0.248, `Reproductor.alAcabar`): con el bucle,
    // otra vez; con cola, la siguiente. Fuera del prestamo del reproductor:
    // cargar la siguiente lo vuelve a coger.
    match al_acabar {
        Some(pindesk_ui::reproductor::AlAcabar::OtraVez) => {
            if let Err(e) = seguir() {
                tracing::warn!(?e, "no se pudo volver a empezar");
            }
        }
        Some(pindesk_ui::reproductor::AlAcabar::Siguiente) => {
            if let Err(e) = siguiente() {
                tracing::warn!(?e, "no se pudo pasar a la siguiente");
            }
        }
        _ => {}
    }
    al_sistema() || cambio
}

/// Cuanto se puede desviar la barra de Windows de la de verdad antes de
/// volver a ponerla (lo de Android: 1,5 s).
const DESVIO_MS: i64 = 1_500;

/// **Los mandos de Windows, al dia**: los botones (teclas multimedia, el
/// recuadro del volumen) se hacen aqui; el titulo y la caratula al cambiar
/// de pista; la barra al cambiar algo o al desviarse; y si se quitan los
/// cascos mientras suena, pausa. `true` si algo cambio por ellos.
fn al_sistema() -> bool {
    let e = estado();
    let Some(ruta) = e.ruta.clone() else {
        MANDOS.with_borrow_mut(|m| *m = None);
        return false;
    };
    let mut pausar_ya = false;
    let botones = MANDOS.with_borrow_mut(|m| {
        if m.is_none() {
            // Hasta que suene no se ensena nada (una nota cargada sin tocar).
            if !e.sonando {
                return Vec::new();
            }
            let Some(smtc) = MandosDelSistema::nuevos() else {
                return Vec::new();
            };
            *m = Some(Mandos {
                smtc,
                vigia: VigiaDeLaSalida::nueva(),
                ruta: None,
                puesto: None,
            });
        }
        let Some(md) = m.as_mut() else {
            return Vec::new();
        };
        if md.ruta.as_deref() != Some(ruta.as_path()) {
            md.smtc.poner_cancion(e.sonando, &e.titulo, Some(&ruta));
            md.ruta = Some(ruta.clone());
            md.puesto = None;
        }
        let ahora = std::time::Instant::now();
        let al_dia = md.puesto.is_some_and(|(sonaba, dura, vel, cuando, donde)| {
            let previsto = donde
                + if sonaba {
                    (ahora.duration_since(cuando).as_millis() as f32 * vel) as i64
                } else {
                    0
                };
            sonaba == e.sonando
                && dura == e.duracion_ms
                && vel == e.velocidad
                && (previsto - e.posicion_ms).abs() <= DESVIO_MS
        });
        if !al_dia {
            md.smtc.poner_estado(e.sonando);
            if e.duracion_ms > 0 {
                md.smtc.poner_tiempo(e.posicion_ms, e.duracion_ms);
            }
            md.puesto = Some((e.sonando, e.duracion_ms, e.velocidad, ahora, e.posicion_ms));
        }
        if let Some(v) = md.vigia.as_mut()
            && v.se_quito()
            && e.sonando
        {
            pausar_ya = true;
        }
        md.smtc.botones()
    });
    if pausar_ya {
        tracing::info!("se quito la salida de sonido: la musica se pausa");
        pausar();
    }
    let hubo = pausar_ya || !botones.is_empty();
    for b in botones {
        match b {
            BotonDelSistema::Tocar => {
                if let Err(e) = seguir() {
                    tracing::warn!(?e, "no se pudo seguir desde los mandos de Windows");
                }
            }
            BotonDelSistema::Pausar => pausar(),
            BotonDelSistema::Parar => parar(),
            // Con cola, la siguiente y la anterior; sin ella, los diez
            // segundos de siempre.
            BotonDelSistema::Siguiente if estado().cola.len() > 1 => {
                if let Err(e) = siguiente() {
                    tracing::warn!(?e, "no se pudo pasar a la siguiente");
                }
            }
            BotonDelSistema::Anterior if estado().cola.len() > 1 => {
                if let Err(e) = anterior() {
                    tracing::warn!(?e, "no se pudo volver a la anterior");
                }
            }
            BotonDelSistema::Siguiente | BotonDelSistema::Adelantar => adelante(),
            BotonDelSistema::Anterior | BotonDelSistema::Atrasar => atras(),
            BotonDelSistema::IrA(ms) => ir_a_ms(ms),
        }
    }
    hubo
}

fn latido_del_reproductor() -> (bool, Option<pindesk_ui::reproductor::AlAcabar>) {
    REPRODUCTOR.with(|r| {
        let mut r = r.borrow_mut();
        let Some(s) = r.salida.as_ref() else {
            return (false, None);
        };

        if s.fallo() {
            // Un fichero que Media Foundation no sabe abrir se descarga: la
            // barra desaparece en vez de quedarse parada en 0:00 para
            // siempre.
            r.salida = None;
            r.estado = r.estado.vacio_conservando();
            return (true, None);
        }

        // Se pregunta todo a la tarjeta **antes** de tocar el estado: el
        // prestamo de `salida` y el de `estado` salen del mismo `RefCell`,
        // y mezclarlos no compila.
        let duracion = s.duracion_ms();
        let termino = s.termino();
        let sonando = r.estado.sonando;
        let donde = if sonando { s.posicion_ms() } else { 0 };
        if termino {
            s.pausar();
            s.ir_a_ms(0);
        }

        if termino {
            r.estado.duracion_ms = duracion;
            r.estado.sonando = false;
            r.estado.posicion_ms = 0;
            let e = &r.estado;
            let que = pindesk_ui::reproductor::al_acabar(
                e.repetir,
                e.en_la_cola(),
                e.cola.len(),
                e.aleatorio,
            );
            return (true, Some(que));
        }

        let mut cambio = false;
        if duracion != r.estado.duracion_ms {
            r.estado.duracion_ms = duracion;
            cambio = true;
        }
        if sonando && donde != r.estado.posicion_ms {
            r.estado.posicion_ms = donde;
            cambio = true;
        }
        (cambio, None)
    })
}

/// Si el audio que suena es este. Lo pregunta cada burbuja del chat para
/// saber si pinta el boton de pausa o el de play.
pub fn suena(ruta: &Path) -> bool {
    REPRODUCTOR.with(|r| {
        let r = r.borrow();
        r.estado.sonando && r.estado.ruta.as_deref() == Some(ruta)
    })
}

/// La ruta de lo que esta cargado, suene o no.
pub fn cargado() -> Option<PathBuf> {
    REPRODUCTOR.with(|r| r.borrow().estado.ruta.clone())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Las pruebas de este modulo no abren la tarjeta: comprueban el estado
    /// cuando **no hay nada cargado**, que es donde estan los fallos de
    /// verdad (ordenes que llegan antes de que haya audio y revientan).
    #[test]
    fn sin_nada_cargado_las_ordenes_no_revientan_ni_inventan_estado() {
        parar();
        assert!(!hay_algo());
        assert!(!latido());
        pausar();
        saltar(SALTO_MS);
        ir_a(0.5);
        seguir().unwrap();
        let e = estado();
        assert!(e.ruta.is_none());
        assert!(!e.sonando);
        assert_eq!(e.posicion_ms, 0);
        assert_eq!(e.duracion_ms, 0);
    }

    #[test]
    fn la_velocidad_cicla_y_sobrevive_a_parar() {
        parar();
        assert_eq!(estado().velocidad, 1.0);
        assert_eq!(otra_velocidad(), 1.25);
        assert_eq!(otra_velocidad(), 1.5);
        parar();
        assert_eq!(
            estado().velocidad,
            1.5,
            "parar no puede olvidar la velocidad elegida"
        );
        // Y sigue el ciclo donde estaba.
        assert_eq!(otra_velocidad(), 2.0);
        assert_eq!(otra_velocidad(), 0.75);
        assert_eq!(otra_velocidad(), 1.0);
    }

    #[test]
    fn un_fichero_que_no_existe_no_deja_la_barra_puesta() {
        parar();
        let e = cargar(Path::new("C:/no/existe/nada.m4a"), "nada", true).unwrap_err();
        assert!(matches!(e, ErrorAudio::NoEsAudio { .. }), "salio {e:?}");
        assert!(!hay_algo(), "quedo una barra apuntando a un hueco");
    }
}
