//! **Una bandeja de mentira para probar la de verdad**: hace de
//! `org.kde.StatusNotifierWatcher` (lo que ponen KDE, XFCE, waybar o la
//! extension AppIndicator de GNOME) en el bus de sesion y escribe por la
//! salida cada icono que se registra. Con eso la prueba de punta a punta
//! (`paquete/probar-bandeja.sh`) comprueba que PinDesk pone su icono y,
//! con `gdbus`, que el clic y el menu hacen lo que dicen.
//!
//! ```text
//! cargo run -p pindesk-linux --example vigia_bandeja
//! ```

#[cfg(target_os = "linux")]
fn main() -> zbus::Result<()> {
    use std::io::Write;

    struct Vigia {
        items: Vec<String>,
    }

    #[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
    impl Vigia {
        fn register_status_notifier_item(
            &mut self,
            servicio: &str,
            #[zbus(header)] cabecera: zbus::message::Header<'_>,
        ) {
            // ksni manda su nombre de bus o una ruta: el que llama es quien.
            let quien = cabecera.sender().map(|s| s.to_string()).unwrap_or_default();
            let item = if servicio.starts_with('/') {
                format!("{quien}{servicio}")
            } else {
                servicio.to_string()
            };
            println!("ITEM {item} {quien}");
            let _ = std::io::stdout().flush();
            self.items.push(item);
        }

        fn register_status_notifier_host(&mut self, _servicio: &str) {}

        #[zbus(property)]
        fn registered_status_notifier_items(&self) -> Vec<String> {
            self.items.clone()
        }

        #[zbus(property)]
        fn is_status_notifier_host_registered(&self) -> bool {
            true
        }

        #[zbus(property)]
        fn protocol_version(&self) -> i32 {
            0
        }
    }

    let _conexion = zbus::blocking::connection::Builder::session()?
        .name("org.kde.StatusNotifierWatcher")?
        .serve_at("/StatusNotifierWatcher", Vigia { items: Vec::new() })?
        .build()?;
    println!("LISTO");
    let _ = std::io::stdout().flush();
    loop {
        std::thread::park();
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {}
