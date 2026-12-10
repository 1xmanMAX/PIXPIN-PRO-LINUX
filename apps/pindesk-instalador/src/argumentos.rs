//! **Lo que se le dice al instalador** por la linea de ordenes.
//!
//! | Argumento | Que hace |
//! |---|---|
//! | (nada) | La ventana de instalar |
//! | `/S` (o `/s`, `--silencioso`) | Sin ventana: lo usa el actualizador de la app. Al acabar abre PinDesk, como `Instalar.cmd` |
//! | `/ESCRITORIO` (`--escritorio`) | Con `/S`: crea tambien el acceso del escritorio (sin el, solo se refresca si ya estaba) |
//! | `/NOABRIR` (`--no-abrir`) | Con `/S`: no abre PinDesk al acabar |
//! | `--desinstalar` | La ventana de desinstalar (con `/S`, sin ventana) |
//! | `--borrar-datos` | Con `--desinstalar /S`: borra tambien los datos de la persona |
//! | `--esperar=<pid>` | Antes de nada, espera a que ese proceso acabe (la copia de desinstalar, que sale de la carpeta) |
//! | `--fuera` | Ya es la copia de fuera de la carpeta: no se vuelve a copiar |
//!
//! Lo que no se conoce se ignora (un acceso directo viejo con otro
//! argumento no tiene por que romperlo).

/// Lo que pide la linea de ordenes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Argumentos {
    pub silencioso: bool,
    pub desinstalar: bool,
    pub escritorio: bool,
    pub no_abrir: bool,
    pub borrar_datos: bool,
    pub esperar: Option<u32>,
    pub fuera: bool,
}

impl Argumentos {
    /// Lee los argumentos (sin el nombre del programa).
    pub fn leer<I, S>(args: I) -> Argumentos
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut a = Argumentos::default();
        for arg in args {
            let arg = arg.as_ref().trim();
            let bajo = arg.to_ascii_lowercase();
            match bajo.as_str() {
                "/s" | "-s" | "--silencioso" | "/silent" | "/verysilent" => a.silencioso = true,
                "--desinstalar" | "/desinstalar" | "/uninstall" => a.desinstalar = true,
                "/escritorio" | "--escritorio" => a.escritorio = true,
                "/noabrir" | "--no-abrir" => a.no_abrir = true,
                "--borrar-datos" | "/borrardatos" => a.borrar_datos = true,
                "--fuera" => a.fuera = true,
                _ => {
                    if let Some(pid) = bajo.strip_prefix("--esperar=") {
                        a.esperar = pid.parse().ok();
                    }
                }
            }
        }
        a
    }

    /// Los argumentos para la copia de fuera que hace «Desinstalar».
    pub fn para_la_copia(&self, pid: u32) -> Vec<String> {
        let mut v = vec![
            crate::registro::ARG_DESINSTALAR.to_string(),
            "--fuera".to_string(),
            format!("--esperar={pid}"),
        ];
        if self.silencioso {
            v.push("/S".into());
        }
        if self.borrar_datos {
            v.push("--borrar-datos".into());
        }
        v
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_nada_es_la_ventana_de_instalar() {
        assert_eq!(
            Argumentos::leer(Vec::<String>::new()),
            Argumentos::default()
        );
    }

    #[test]
    fn el_actualizador_y_desinstalar() {
        let a = Argumentos::leer(["/S"]);
        assert!(a.silencioso && !a.desinstalar && !a.escritorio && !a.no_abrir);
        let a = Argumentos::leer(["--desinstalar", "/s", "--BORRAR-DATOS"]);
        assert!(a.silencioso && a.desinstalar && a.borrar_datos);
        let a = Argumentos::leer(["/S", "/ESCRITORIO", "/NOABRIR", "--raro", "--esperar=x"]);
        assert!(a.escritorio && a.no_abrir && a.esperar.is_none());
        let a = Argumentos::leer(["--esperar=4242", "--fuera"]);
        assert_eq!(a.esperar, Some(4242));
        assert!(a.fuera);
    }

    #[test]
    fn la_copia_de_desinstalar_lleva_lo_pedido() {
        let a = Argumentos::leer(["--desinstalar", "/S", "--borrar-datos"]);
        let b = Argumentos::leer(a.para_la_copia(77));
        assert!(b.desinstalar && b.fuera && b.silencioso && b.borrar_datos);
        assert_eq!(b.esperar, Some(77));
        let c = Argumentos::leer(Argumentos::leer(["--desinstalar"]).para_la_copia(1));
        assert!(!c.silencioso && !c.borrar_datos);
    }
}
