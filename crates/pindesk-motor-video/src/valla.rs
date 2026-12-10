//! **Esperar a que la GPU acabe de escribir una textura** antes de darsela
//! al codificador (8-dic-2026, el usuario: «al ver el video, sobre todo
//! hacia el final, una parte de la imagen hace glitch: zonas verdes o
//! corruptas»).
//!
//! En el camino de la grafica el procesador de video escribe el NV12 en una
//! textura del repartidor de Media Foundation y esa misma textura va al
//! codificador de la grafica, que es **asincrono** y la lee desde sus hilos
//! (y, segun el controlador, desde otro dispositivo o desde el motor de
//! codificacion de la grafica, que no va en la cola del contexto inmediato).
//! Si la lee antes de que la conversion termine, codifica lo que hubiera:
//! la imagen de hace unos fotogramas (zonas «corruptas») o, en una textura
//! que el repartidor acaba de crear, ceros, que en NV12 son **verde**. El
//! repartidor crea texturas nuevas justo cuando el codificador se atrasa,
//! que es cuando la GPU va mas cargada: por eso sale mas hacia el final.
//!
//! El arreglo es una consulta de evento de D3D11 (`D3D11_QUERY_EVENT`)
//! detras de cada escritura y esperarla antes de dar la muestra. Con el
//! fotograma de retraso del motor (`tubo`) casi siempre ya esta lista. Lo
//! que se decide aqui, sin Windows: cuanto se espera y que se hace si no
//! llega.

use std::time::Duration;

/// Lo que se espera como mucho a que la GPU acabe una conversion. Una
/// conversion son unos milisegundos; si en medio segundo no ha acabado, la
/// grafica esta colgada (la recuperacion lo vera por su lado) y no se puede
/// parar el video por ello.
pub const TOPE: Duration = Duration::from_millis(500);

/// Como acabo la espera.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Espera<E> {
    /// La GPU ya escribio la textura.
    Lista,
    /// No acabo a tiempo: se da igual (y se apunta), mejor que congelar el
    /// video.
    Tarde,
    /// Preguntar fallo (la grafica se perdio): el error, para recuperarla.
    Fallo(E),
}

/// **Espera a que `lista` diga que si**, preguntando y durmiendo con
/// `dormir` entre pregunta y pregunta, hasta `tope` segun `reloj` (lo
/// transcurrido desde el principio). La primera pregunta va sin dormir: lo
/// normal es que ya este.
pub fn esperar<E>(
    mut lista: impl FnMut() -> Result<bool, E>,
    tope: Duration,
    mut reloj: impl FnMut() -> Duration,
    mut dormir: impl FnMut(),
) -> Espera<E> {
    loop {
        match lista() {
            Ok(true) => return Espera::Lista,
            Ok(false) => {}
            Err(e) => return Espera::Fallo(e),
        }
        if reloj() >= tope {
            return Espera::Tarde;
        }
        dormir();
    }
}

#[cfg(test)]
mod pruebas {
    use std::cell::Cell;

    use super::*;

    /// Un reloj de mentira: los milisegundos que lleve `t`.
    fn reloj(t: &Cell<u64>) -> impl FnMut() -> Duration + '_ {
        || Duration::from_millis(t.get())
    }

    #[test]
    fn lo_que_ya_esta_no_duerme() {
        let t = Cell::new(0);
        let siestas = Cell::new(0);
        let r = esperar::<()>(
            || Ok(true),
            TOPE,
            reloj(&t),
            || siestas.set(siestas.get() + 1),
        );
        assert_eq!(r, Espera::Lista);
        assert_eq!(siestas.get(), 0);
    }

    #[test]
    fn se_espera_hasta_que_la_gpu_acaba() {
        let t = Cell::new(0);
        let preguntas = Cell::new(0);
        let r = esperar::<()>(
            || {
                preguntas.set(preguntas.get() + 1);
                Ok(preguntas.get() >= 4)
            },
            TOPE,
            reloj(&t),
            || t.set(t.get() + 1),
        );
        assert_eq!(r, Espera::Lista);
        // Tres siestas: no se da antes de tiempo ni se pregunta de mas.
        assert_eq!(preguntas.get(), 4);
        assert_eq!(t.get(), 3);
    }

    #[test]
    fn una_gpu_colgada_no_congela_el_video() {
        // Caso negativo: nunca acaba. Se deja de esperar en el tope.
        let t = Cell::new(0);
        let r = esperar::<()>(|| Ok(false), TOPE, reloj(&t), || t.set(t.get() + 1));
        assert_eq!(r, Espera::Tarde);
        assert_eq!(t.get(), TOPE.as_millis() as u64);
    }

    #[test]
    fn un_fallo_al_preguntar_se_devuelve_para_recuperar_la_grafica() {
        let t = Cell::new(0);
        let r = esperar(|| Err("perdida"), TOPE, reloj(&t), || t.set(t.get() + 1));
        assert_eq!(r, Espera::Fallo("perdida"));
        assert_eq!(t.get(), 0);
    }
}
