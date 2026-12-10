//! **Cuanto tarda lo que se arrastra en salir en pantalla**, medido en el
//! equipo del usuario: `PINDESK_MEDIR_ARRASTRE=1` (cualquier valor) y al
//! registro.
//!
//! Por cada aviso del raton que mueve la capa de lo arrastrado (o la
//! repinta) sale una linea con las horas de cada paso, en milisegundos y
//! contadas desde que el aviso llego al `WndProc`:
//!
//! - **aviso→atendido**: lo que espero el `WM_MOUSEMOVE` en la cola del
//!   editor antes de que el bucle lo mirara (si el hilo estaba pintando otra
//!   cosa, aqui se ve);
//! - **atendido→publicado**: gesto, capa y `Commit` (o el repintado de la
//!   capa, en el modo que repinta);
//! - **cursor por delante**: cuanto se habia movido ya el cursor del
//!   hardware (`GetCursorPos`) respecto al punto que se publico, justo al
//!   publicar. Con la lectura tardia tiene que ser casi siempre 0;
//! - **fotograma**: en Windows 11, el fotograma de DWM que lo recogio
//!   (`DCompositionGetFrameId` / `DCompositionGetStatistics`), cuanto
//!   tardo en empezar y para cuando lo queria en pantalla; de ahi
//!   **aviso→pantalla**. En Windows 10 esas funciones no existen y se da la
//!   estimacion de `IDCompositionDevice::GetFrameStatistics` («estimado»).
//!
//! El cursor del hardware sale en el barrido siguiente al aviso; lo que se
//! arrastra, en `aviso→pantalla`. La diferencia es lo que se ve de retraso,
//! y lo que la prediccion (`prediccion`, en px) intenta tapar.
//!
//! Cada [`RESUMEN_CADA`] lineas, un resumen con la mediana y el p95.
//! Apagado no cuesta nada: ni una consulta a DWM.

use std::collections::VecDeque;

use pindesk_render::reloj_dwm;

/// Cada cuantas medidas sale el resumen.
pub const RESUMEN_CADA: usize = 120;
/// Lo mas que se espera a que DWM diga en que fotograma salio algo.
const FOTOGRAMAS_DE_ESPERA: u64 = 4;
/// Las que esperan a su fotograma, como mucho (si DWM no avanza, la ventana
/// tapada por ejemplo, no se acumulan sin fin).
const PENDIENTES_MAX: usize = 256;

/// Lo que se sabe de un aviso al publicarlo.
#[derive(Debug, Clone, Copy)]
pub struct Publicado {
    /// «traslada» (la matriz de la capa) o «repinta» (la capa redibujada).
    pub clase: &'static str,
    /// Cuando llego el `WM_MOUSEMOVE` al `WndProc` (contador de rendimiento).
    pub llegada: Option<i64>,
    /// Cuando lo empezo a atender el bucle.
    pub atendido: i64,
    /// Cuando acabo el `Commit`.
    pub publicado: i64,
    /// Cuanto iba el cursor por delante del punto publicado, en pixeles.
    pub adelanto_px: f32,
    /// Cuanto se adelanto la capa por la prediccion, en pixeles.
    pub prediccion_px: f32,
    /// Si el punto se leyo tarde (`GetCursorPos`) y no del mensaje.
    pub tardio: bool,
}

#[derive(Debug, Clone, Copy)]
struct Pendiente {
    n: u64,
    p: Publicado,
    /// El ultimo fotograma que DWM habia empezado al publicar (Windows 11).
    empezado: Option<u64>,
    /// La estimacion de Windows 10.
    estimado: Option<i64>,
}

/// La mediana y el p95 de una lista (la ordena).
pub fn mediana_y_p95(v: &mut [f32]) -> Option<(f32, f32)> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let en = |q: f32| v[(((v.len() - 1) as f32) * q).round() as usize];
    Some((en(0.5), en(0.95)))
}

pub struct MedidorLatencia {
    activo: bool,
    n: u64,
    pendientes: VecDeque<Pendiente>,
    a_pantalla: Vec<f32>,
    adelanto: Vec<f32>,
    atender: Vec<f32>,
}

impl MedidorLatencia {
    pub fn nuevo() -> Self {
        Self::con(std::env::var_os("PINDESK_MEDIR_ARRASTRE").is_some())
    }

    fn con(activo: bool) -> Self {
        if activo {
            tracing::info!(
                windows_11 = reloj_dwm::hay_fotogramas_de_windows_11(),
                "medir arrastre: encendido (PINDESK_MEDIR_ARRASTRE)"
            );
        }
        Self {
            activo,
            n: 0,
            pendientes: VecDeque::new(),
            a_pantalla: Vec::new(),
            adelanto: Vec::new(),
            atender: Vec::new(),
        }
    }

    pub fn activo(&self) -> bool {
        self.activo
    }

    /// Un aviso recien publicado. `estimado` es la hora de pantalla que
    /// estima DirectComposition (`Superficie::estimado_en_pantalla`), para
    /// Windows 10.
    pub fn publicado(&mut self, p: Publicado, estimado: Option<i64>) {
        if !self.activo {
            return;
        }
        self.n += 1;
        if self.pendientes.len() >= PENDIENTES_MAX {
            self.pendientes.pop_front();
        }
        self.pendientes.push_back(Pendiente {
            n: self.n,
            p,
            empezado: reloj_dwm::ultimo_empezado(),
            estimado,
        });
        self.al_dia();
    }

    /// Escribe las que ya saben su fotograma. Se llama en cada vuelta.
    pub fn al_dia(&mut self) {
        if !self.activo || self.pendientes.is_empty() {
            return;
        }
        let terminado = reloj_dwm::ultimo_terminado();
        while let Some(&pe) = self.pendientes.front() {
            let fotograma = match (pe.empezado, terminado) {
                (Some(e), Some(t)) => {
                    if t <= e {
                        break;
                    }
                    let hasta = t.min(e + FOTOGRAMAS_DE_ESPERA);
                    let lista: Vec<_> = (e + 1..=hasta).filter_map(reloj_dwm::fotograma).collect();
                    match reloj_dwm::el_que_lo_recoge(pe.p.publicado, &lista) {
                        Some(f) => Some(f),
                        // Aun puede llegar uno que lo recoja.
                        None if t < e + FOTOGRAMAS_DE_ESPERA => break,
                        None => None,
                    }
                }
                _ => None,
            };
            self.pendientes.pop_front();
            self.escribir(pe, fotograma);
        }
    }

    fn escribir(&mut self, pe: Pendiente, f: Option<reloj_dwm::FotogramaDwm>) {
        let p = pe.p;
        let desde = p.llegada.unwrap_or(p.atendido);
        let ms = |a: i64, b: i64| reloj_dwm::a_ms(b - a) as f32;
        let atender = ms(desde, p.atendido);
        let publicar = ms(p.atendido, p.publicado);
        let (fuente, inicio, pantalla) = match (f, pe.estimado) {
            (Some(f), _) => (
                "dwm",
                Some(ms(p.publicado, f.inicio)),
                Some(ms(desde, f.objetivo)),
            ),
            (None, Some(e)) => ("estimado", None, Some(ms(desde, e))),
            (None, None) => ("sin datos", None, None),
        };
        tracing::info!(
            n = pe.n,
            clase = p.clase,
            aviso_a_atendido_ms = atender,
            atendido_a_publicado_ms = publicar,
            cursor_por_delante_px = p.adelanto_px,
            prediccion_px = p.prediccion_px,
            lectura_tardia = p.tardio,
            fotograma = f.map(|f| f.id),
            publicado_a_inicio_ms = inicio,
            aviso_a_pantalla_ms = pantalla,
            fuente,
            "medir arrastre"
        );
        self.atender.push(atender);
        self.adelanto.push(p.adelanto_px);
        if let Some(v) = pantalla {
            self.a_pantalla.push(v);
        }
        if self.atender.len() >= RESUMEN_CADA {
            let a = mediana_y_p95(&mut self.atender);
            let d = mediana_y_p95(&mut self.adelanto);
            let s = mediana_y_p95(&mut self.a_pantalla);
            tracing::info!(
                medidas = self.atender.len(),
                aviso_a_atendido_ms_mediana = a.map(|x| x.0),
                aviso_a_atendido_ms_p95 = a.map(|x| x.1),
                cursor_por_delante_px_mediana = d.map(|x| x.0),
                cursor_por_delante_px_p95 = d.map(|x| x.1),
                aviso_a_pantalla_ms_mediana = s.map(|x| x.0),
                aviso_a_pantalla_ms_p95 = s.map(|x| x.1),
                "medir arrastre: resumen"
            );
            self.atender.clear();
            self.adelanto.clear();
            self.a_pantalla.clear();
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_mediana_y_el_p95_salen_de_la_lista_ordenada() {
        let mut v: Vec<f32> = (1..=100).rev().map(|i| i as f32).collect();
        assert_eq!(mediana_y_p95(&mut v), Some((51.0, 95.0)));
        assert_eq!(mediana_y_p95(&mut []), None);
        assert_eq!(mediana_y_p95(&mut [7.0]), Some((7.0, 7.0)));
    }

    #[test]
    fn apagado_no_guarda_nada() {
        let mut m = MedidorLatencia::con(false);
        m.publicado(
            Publicado {
                clase: "traslada",
                llegada: Some(0),
                atendido: 1,
                publicado: 2,
                adelanto_px: 0.0,
                prediccion_px: 0.0,
                tardio: false,
            },
            None,
        );
        assert!(!m.activo());
        assert!(m.pendientes.is_empty());
        assert_eq!(m.n, 0);
    }
}
