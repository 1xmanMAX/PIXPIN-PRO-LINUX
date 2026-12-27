//! **El boton que deja el plano (o el modelo) limpio** (26-dic-2026, Android
//! `ui/BotonDeLimpio.kt`): lo pinta y lo lleva la app, con su propia ventana
//! (el mismo de los demas visores, `pindesk_ui::boton_de_limpio`); aqui solo
//! lo que el visor le cuenta en cada vuelta y lo que se le pide de vuelta.

/// F9: la tecla del boton.
pub const VK_F9: u32 = 0x78;

/// Lo que el boton necesita saber del visor.
#[derive(Debug, Clone)]
pub struct Situacion {
    /// La ventana del visor (el `HWND`) y lo que ocupa: `[x, y, ancho, alto]`.
    pub ventana: isize,
    pub area: [i32; 4],
    pub e: f64,
    /// Con el raton encima.
    pub a_la_vista: bool,
    pub se_mueve: bool,
    /// Se mira: ni se anota ni se acota ni se ponen marcos.
    pub mirando: bool,
    pub fijada: bool,
    /// Las funciones rapidas, por el nombre de su boton (`buscar`, `todo`,
    /// `tema`...), y si estan puestas. El icono y el rotulo los pone la app.
    pub funciones: Vec<(&'static str, bool)>,
}

/// **El boton, visto desde el visor.**
pub trait Limpio {
    /// La vuelta del bucle. Devuelve lo pulsado: una de las funciones, o
    /// [`CERRAR`].
    fn al_dia(&mut self, s: &Situacion) -> Option<&'static str>;
    /// F9.
    fn alternar(&mut self);
    /// Si esta limpio: ni barra ni riel.
    fn limpio(&self) -> bool;
    /// Si se ve (hay que seguir dando vueltas para que se vaya).
    fn a_la_vista(&self) -> bool;
}

/// La ✕ del boton: cerrar el visor.
pub const CERRAR: &str = "cerrar";
