//! `PinDesk-Setup.exe`: instala PinDesk (con ventana, o sin ella con `/S`)
//! y la desinstala (`--desinstalar`). Ver `src/argumentos.rs`.

#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() {
    #[cfg(windows)]
    std::process::exit(en_windows());
    #[cfg(not(windows))]
    {
        eprintln!("El instalador de PinDesk es para Windows.");
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn en_windows() -> i32 {
    use std::time::Duration;

    use pindesk_instalador::argumentos::Argumentos;
    use pindesk_instalador::ventana::Modo;
    use pindesk_instalador::{apuntar, sistema, textos::Textos, ventana};

    let args = Argumentos::leer(std::env::args().skip(1));
    apuntar(&format!("argumentos: {args:?}"));
    if let Some(pid) = args.esperar {
        sistema::esperar_proceso(pid, Duration::from_secs(30));
    }
    let textos = Textos::de_locale(&sistema::locale());

    if args.desinstalar {
        // Desde la copia de la carpeta no se puede borrar la carpeta: se
        // sigue desde una copia en %TEMP%.
        if !args.fuera && sistema::estoy_en_la_carpeta() {
            match sistema::relanzar_desde_fuera(&args) {
                Ok(()) => return 0,
                Err(e) => apuntar(&format!("no se relanza fuera ({e}): se sigue aqui")),
            }
        }
        let codigo = if args.silencioso {
            match sistema::desinstalar(args.borrar_datos, &mut |_, _| {}) {
                Ok(()) => 0,
                Err(_) => 2,
            }
        } else {
            ventana::ejecutar(Modo::Desinstalar, textos)
        };
        if args.fuera {
            sistema::borrarse_al_salir();
        }
        return codigo;
    }

    if !args.silencioso {
        return ventana::ejecutar(Modo::Instalar, textos);
    }
    // `/S` (el actualizador): sin ventana. Al acabar abre PinDesk, como
    // `Instalar.cmd`; si fallo, abre la que hubiera (lo de antes sigue
    // entero: la carga solo se pone en su sitio si salio entera).
    let escritorio = args.escritorio.then_some(true);
    match sistema::instalar(
        pindesk_instalador::CARGA,
        escritorio,
        &textos,
        &mut |_, _| {},
    ) {
        Ok(dest) => {
            if !args.no_abrir {
                sistema::abrir_pindesk(&dest);
            }
            0
        }
        Err(e) => {
            apuntar(&format!("fallo al instalar (/S): {e}"));
            if !args.no_abrir
                && let Ok(c) = sistema::Carpetas::del_usuario()
                && c.dest().join(pindesk_instalador::rutas::PRINCIPAL).exists()
            {
                sistema::abrir_pindesk(&c.dest());
            }
            2
        }
    }
}
