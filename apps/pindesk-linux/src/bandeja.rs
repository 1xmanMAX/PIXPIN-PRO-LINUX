//! **El icono de la bandeja** por StatusNotifierItem (D-Bus): KDE, XFCE,
//! Cinnamon, MATE, Budgie, Sway/Hyprland con waybar, y GNOME con la
//! extension AppIndicator (la de Ubuntu viene puesta). Si el escritorio no
//! tiene bandeja, PinDesk sigue igual: se maneja con el atajo y con
//! `pindesk <orden>`.

use ksni::blocking::TrayMethods;
use ksni::menu::StandardItem;
use ksni::{MenuItem, Tray};

use crate::orden::Orden;

struct Icono<F: Fn(Orden) + Send + 'static> {
    mandar: F,
    atajo: String,
}

impl<F: Fn(Orden) + Send + 'static> Tray for Icono<F> {
    fn id(&self) -> String {
        "pindesk".into()
    }

    fn title(&self) -> String {
        "PinDesk".into()
    }

    fn icon_name(&self) -> String {
        "pindesk".into()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: "PinDesk".into(),
            description: format!("Capturar: {}", self.atajo),
            ..Default::default()
        }
    }

    /// Clic en el icono: el panel, como en Windows v2.
    fn activate(&mut self, _x: i32, _y: i32) {
        (self.mandar)(Orden::AbrirPanel);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let item = |rotulo: String, o: Orden| -> MenuItem<Self> {
            StandardItem {
                label: rotulo,
                activate: Box::new(move |t: &mut Self| (t.mandar)(o.clone())),
                ..Default::default()
            }
            .into()
        };
        vec![
            // Sin tabulador: casi ningun panel lo pinta como columna de atajo.
            item(format!("Capturar ({})", self.atajo), Orden::Capturar),
            item("Copiar la pantalla entera".into(), Orden::CapturarYCopiar),
            item("Pinear el portapapeles".into(), Orden::PinearPortapapeles),
            MenuItem::Separator,
            item("Abrir PinDesk".into(), Orden::AbrirPinDesk),
            item("Abrir la galería".into(), Orden::AbrirGaleria),
            item("Sincronizar ahora".into(), Orden::SincronizarYa),
            MenuItem::Separator,
            item("Salir".into(), Orden::Salir),
        ]
    }
}

/// Pone el icono. Devuelve el asa (al soltarla, el icono se va) o el motivo.
pub fn poner(mandar: impl Fn(Orden) + Send + 'static, atajo: String) -> Result<impl Sized, String> {
    Icono { mandar, atajo }.spawn().map_err(|e| e.to_string())
}
