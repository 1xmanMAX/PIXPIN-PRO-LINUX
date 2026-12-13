//! **Lo comun de las ventanitas de la voz** (Pronunciar, la conversacion por
//! turnos y la llamada secreta): un boton pintado que se apunta para el raton y el marco
//! centrado en el monitor.
//!
//! El telepronter lleva su propia copia de esto desde antes; las tres
//! nuevas comparten esta para no repetirla tres veces mas.

#![forbid(unsafe_code)]

use pindesk_geom::Rect;
use pindesk_render::{Color, Pintor, RectF};

// Los colores ya no son el «papel oscuro» fijo: son los de las ventanas de
// las funciones (`crate::v2::pal`), que siguen el dia o la noche y el color
// del tema del chat.

/// Los botones pintados en este fotograma, para saber cual hay bajo el
/// raton. Se vacian al empezar cada fotograma.
pub struct Botones<A: Copy> {
    v: Vec<(RectF, A)>,
    pub raton: (f32, f32),
    /// Lo que el pintado miro si tenia el raton encima sin ser una zona
    /// ([`Botones::encima`]): con esto y las zonas se sabe, sin pintar, si
    /// mover el raton cambia algo de lo pintado.
    sensibles: std::cell::RefCell<Vec<RectF>>,
}

impl<A: Copy> Default for Botones<A> {
    fn default() -> Self {
        Botones {
            v: Vec::new(),
            raton: (-1.0, -1.0),
            sensibles: Default::default(),
        }
    }
}

pub fn dentro(r: RectF, p: (f32, f32)) -> bool {
    p.0 >= r.x && p.0 <= r.x + r.ancho && p.1 >= r.y && p.1 <= r.y + r.alto
}

impl<A: Copy> Botones<A> {
    pub fn vaciar(&mut self) {
        self.v.clear();
        self.sensibles.get_mut().clear();
    }

    /// **Si el raton esta encima de `r`**, apuntando que el pintado lo
    /// pregunto: lo que se pinta distinto con el raton encima pregunta por
    /// aqui y no con [`dentro`] a secas, o moverlo no lo repintaria (ver
    /// [`Botones::cambia_lo_de_debajo`]).
    pub fn encima(&self, r: RectF) -> bool {
        self.sensibles.borrow_mut().push(r);
        dentro(r, self.raton)
    }

    /// **Si llevar el raton a `nuevo` cambia algo de lo pintado**: si entra
    /// o sale de alguna zona o de algo que el pintado miro con
    /// [`Botones::encima`]. Si no, repintar daria lo mismo.
    pub fn cambia_lo_de_debajo(&self, nuevo: (f32, f32)) -> bool {
        let cambia = |r: &RectF| dentro(*r, self.raton) != dentro(*r, nuevo);
        self.v.iter().any(|(r, _)| cambia(r)) || self.sensibles.borrow().iter().any(cambia)
    }

    /// Apunta una zona pulsable sin pintarla (un circulo, una ficha).
    pub fn zona(&mut self, caja: RectF, que: A) {
        self.v.push((caja, que));
    }

    /// Pinta un boton con su rotulo centrado y lo apunta. `color` es el
    /// fondo si esta encendido (rojo de grabar, verde de contestar…).
    pub fn boton(
        &mut self,
        p: &Pintor,
        caja: RectF,
        que: A,
        rotulo: &str,
        color: Option<Color>,
        escala: f32,
    ) {
        let fondo = match color {
            Some(c) => c,
            None if dentro(caja, self.raton) => crate::v2::pal().caja_encima,
            None => crate::v2::pal().caja,
        };
        p.rellenar_redondeado(caja, 8.0 * escala, fondo);
        let tam = 15.0 * escala;
        let (w, h) = p.medir_texto(rotulo, tam);
        p.texto(
            rotulo,
            caja.x + (caja.ancho - w) / 2.0,
            caja.y + (caja.alto - h) / 2.0,
            tam,
            // Sobre un color lleno (azul, rojo, verde), en blanco.
            if color.is_some() {
                Color::BLANCO
            } else {
                crate::v2::pal().texto
            },
        );
        self.v.push((caja, que));
    }

    /// Las zonas apuntadas, en pixeles enteros del cliente, cubiertas
    /// hacia fuera: lo que no puede ser zona de arrastre.
    pub fn rectas(&self) -> Vec<Rect> {
        self.v
            .iter()
            .map(|(r, _)| pindesk_geom::marco_vivo::cubrir(r.x, r.y, r.ancho, r.alto))
            .collect()
    }

    /// La ultima zona apuntada bajo el raton (las de encima se apuntan
    /// despues).
    pub fn bajo_el_raton(&self) -> Option<A> {
        self.v
            .iter()
            .rev()
            .find(|(r, _)| dentro(*r, self.raton))
            .map(|(_, a)| *a)
    }
}

impl<A: Copy + PartialEq> Botones<A> {
    /// **Donde quedo la zona de `que`** en este fotograma (la ultima, la de
    /// encima): para la pista de un boton que pinto otro (la barra comun)
    /// sin repetir alli sus cuentas.
    pub fn zona_de(&self, que: A) -> Option<RectF> {
        self.v
            .iter()
            .rev()
            .find(|(_, a)| *a == que)
            .map(|(r, _)| *r)
    }
}

/// **Se arrastra por arriba, como por una barra de titulo**: la franja de
/// `alto` pixeles (fisicos) de lo alto de la ventana, menos los `botones`
/// de este fotograma, contesta `HTCAPTION`. Para las ventanitas sin barra
/// de Windows que no se mueven por su cuenta; se llama tras pintar, que es
/// cuando los botones estan al dia (docs/ventanas.md).
pub fn arrastre_por_arriba<A: Copy>(
    ventana: &pindesk_shell::overlay::VentanaOverlay,
    ancho: u32,
    alto: f32,
    botones: &Botones<A>,
) {
    let franja = pindesk_geom::marco_vivo::cubrir(0.0, 0.0, ancho as f32, alto);
    ventana.poner_arrastre(vec![franja], botones.rectas());
}

/// Un marco de `ancho` x `alto` (logicos) centrado en `area`, sin salirse.
pub fn centrado(area: Rect, ancho: u32, alto: u32, escala_por_cien: u32) -> Rect {
    let w = (ancho * escala_por_cien / 100).min(area.ancho);
    let h = (alto * escala_por_cien / 100).min(area.alto);
    Rect {
        x: area.x + (area.ancho - w) as i32 / 2,
        y: area.y + (area.alto - h) as i32 / 2,
        ancho: w,
        alto: h,
    }
}

/// Un texto centrado a lo ancho de `caja`, con la y dada.
pub fn centrado_en(p: &Pintor, texto: &str, caja: RectF, y: f32, tam: f32, color: Color) {
    let (w, _) = p.medir_texto(texto, tam);
    p.texto(texto, caja.x + (caja.ancho - w) / 2.0, y, tam, color);
}

/// **Una pantalla pintada de verdad, en PNG**, para mirarla sin abrir la
/// ventana (necesita GPU). Deja el fichero en `PINDESK_MUESTRAS` o en la
/// carpeta temporal y devuelve su ruta.
/// **Cierra una grabacion en otro hilo**: parar y escribir el final del
/// `.m4a` tarda 25-50 ms (medido), y en Pronunciar se hace cada vez que se
/// suelta la tecla.
pub fn cerrar_microfono(
    g: pindesk_audio::Grabadora,
) -> std::sync::mpsc::Receiver<Result<pindesk_audio::Grabacion, pindesk_audio::ErrorAudio>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let lanzado = std::thread::Builder::new()
        .name("cerrar-microfono".into())
        .spawn(move || {
            let _ = tx.send(g.parar());
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el hilo de cerrar el microfono");
    }
    rx
}

/// **Abre el microfono en otro hilo** y devuelve la grabadora por un canal.
///
/// Medido en este equipo: `Grabadora::empezar` tarda ~0,5 s la primera vez
/// (arranca Media Foundation, el codificador AAC y el microfono). En el hilo
/// de una ventana eso es medio segundo sin pintar ni atender teclas; aqui la
/// ventana sigue y recoge la grabadora cuando llega.
pub fn abrir_microfono(
    fichero: std::path::PathBuf,
) -> std::sync::mpsc::Receiver<Result<pindesk_audio::Grabadora, pindesk_audio::ErrorAudio>> {
    abrir_audio(fichero, pindesk_audio::Fuentes::MICROFONO)
}

/// [`abrir_microfono`] con las fuentes elegidas: el microfono, el sonido del
/// equipo o los dos (grabar una clase o una reunion).
pub fn abrir_audio(
    fichero: std::path::PathBuf,
    fuentes: pindesk_audio::Fuentes,
) -> std::sync::mpsc::Receiver<Result<pindesk_audio::Grabadora, pindesk_audio::ErrorAudio>> {
    abrir_audio_con_copia(fichero, fuentes, None)
}

/// [`abrir_audio`] mandando ademas el sonido mezclado por `copia` (ver
/// `pindesk_audio::Copia`): el video de una reunion lleva ese mismo sonido.
pub fn abrir_audio_con_copia(
    fichero: std::path::PathBuf,
    fuentes: pindesk_audio::Fuentes,
    copia: Option<pindesk_audio::Copia>,
) -> std::sync::mpsc::Receiver<Result<pindesk_audio::Grabadora, pindesk_audio::ErrorAudio>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let lanzado = std::thread::Builder::new()
        .name("abrir-microfono".into())
        .spawn(move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let _ = tx.send(pindesk_audio::Grabadora::empezar_con_copia(
                &fichero, fuentes, copia,
            ));
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el hilo del microfono");
    }
    rx
}

/// [`abrir_audio_con_copia`] **a prueba de cortes** (ver
/// `pindesk_audio::Grabadora::empezar_a_prueba_de_cortes`): la grabadora de
/// clases y reuniones, que escribe ademas el respaldo WAV.
pub fn abrir_reunion(
    fichero: std::path::PathBuf,
    fuentes: pindesk_audio::Fuentes,
    copia: Option<pindesk_audio::Copia>,
) -> std::sync::mpsc::Receiver<Result<pindesk_audio::Grabadora, pindesk_audio::ErrorAudio>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let lanzado = std::thread::Builder::new()
        .name("abrir-microfono".into())
        .spawn(move || {
            let _com = pindesk_shell::ComDelHilo::iniciar();
            let _ = tx.send(pindesk_audio::Grabadora::empezar_a_prueba_de_cortes(
                &fichero, fuentes, copia,
            ));
        });
    if let Err(e) = lanzado {
        tracing::warn!(?e, "no se pudo lanzar el hilo del microfono");
    }
    rx
}

#[cfg(test)]
pub fn muestra(
    nombre: &str,
    ancho: u32,
    alto: u32,
    pintar: impl FnOnce(&Pintor, &pindesk_render::MotorRender),
) -> std::path::PathBuf {
    use pindesk_render::MotorRender;
    use pindesk_render::fuera_de_pantalla::FueraDePantalla;
    let d = pindesk_capture::Dispositivo::nuevo().expect("GPU real");
    let motor = MotorRender::nuevo(d.d3d()).expect("motor");
    let fuera = FueraDePantalla::nuevo(&motor, d.d3d(), ancho, alto).expect("superficie");
    motor
        .dibujar(&fuera.destino, |p| pintar(p, &motor))
        .expect("pintar");
    fuera.esperar_gpu().expect("esperar");
    let (_, _, pixeles) = fuera.leer_rgba().expect("leer");
    let png = pindesk_codec::imagen::codificar_png(&pindesk_codec::imagen::ImagenRgba {
        ancho,
        alto,
        pixeles,
    })
    .expect("codificar");
    let carpeta = std::env::var_os("PINDESK_MUESTRAS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let ruta = carpeta.join(format!("{nombre}.png"));
    std::fs::write(&ruta, png).expect("guardar");
    println!("{nombre}: {}", ruta.display());
    ruta
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_marco_centrado_no_se_sale_del_monitor() {
        let area = Rect {
            x: 1920,
            y: 0,
            ancho: 1280,
            alto: 720,
        };
        let m = centrado(area, 1000, 600, 100);
        assert_eq!((m.x, m.y, m.ancho, m.alto), (2060, 60, 1000, 600));
        let grande = centrado(area, 1000, 600, 200);
        assert_eq!(
            (grande.ancho, grande.alto),
            (1280, 720),
            "se recorta al monitor"
        );
        assert_eq!(grande.x, 1920);
    }

    #[test]
    fn gana_la_zona_de_encima_y_fuera_de_todas_no_hay_ninguna() {
        let mut b: Botones<u8> = Botones::default();
        let r = RectF {
            x: 0.0,
            y: 0.0,
            ancho: 10.0,
            alto: 10.0,
        };
        b.zona(r, 1);
        b.zona(r, 2);
        b.raton = (5.0, 5.0);
        assert_eq!(b.bajo_el_raton(), Some(2));
        b.raton = (50.0, 5.0);
        assert_eq!(b.bajo_el_raton(), None);
        b.vaciar();
        b.raton = (5.0, 5.0);
        assert_eq!(b.bajo_el_raton(), None);
    }
}
