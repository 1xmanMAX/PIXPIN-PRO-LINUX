//! **Lo que hay en un plano, para el asistente** (12-nov-2026): capas,
//! cuentas, bloques puestos, textos, cotas y areas
//! (`pindesk_cad::info::InfoPlano`, el PXINFO de Android). Como los textos
//! (`super::textos`): se lee en el **proceso aparte** de siempre (un DWG roto
//! no tumba PinDesk) y queda en la cache junto al plano, en el texto PXINFO 1
//! de Android: `<raiz>/cache/cad/<clave>-info.pxinfo`.

use std::path::{Path, PathBuf};

pub use pindesk_cad::info::InfoPlano;

/// La orden con que PinDesk se llama a si misma para leer lo que hay.
pub const ORDEN: &str = "--cad-info";

/// En el proceso aparte: lee el plano y escribe su PXINFO. Codigo de salida.
pub fn en_este_proceso(args: &[std::ffi::OsString]) -> i32 {
    let (Some(entrada), Some(salida)) = (args.first(), args.get(1)) else {
        return 2;
    };
    match pindesk_cad::info::info_del_fichero(Path::new(entrada)) {
        Ok(i) => {
            let salida = PathBuf::from(salida);
            let tmp = salida.with_extension("tmp");
            let ok =
                std::fs::write(&tmp, i.a_pxinfo()).and_then(|()| std::fs::rename(&tmp, &salida));
            if ok.is_ok() { 0 } else { 3 }
        }
        Err(e) => {
            let _ = std::fs::write(PathBuf::from(salida).with_extension("error"), e);
            1
        }
    }
}

/// **Lo que hay en `plano`**: de la cache o leyendolo aparte (bloquea).
pub fn del_plano(raiz: &Path, plano: &Path) -> Result<InfoPlano, String> {
    let carpeta = raiz.join("cache").join("cad");
    std::fs::create_dir_all(&carpeta).map_err(|e| e.to_string())?;
    let clave = super::clave(plano).ok_or("no se puede leer el plano")?;
    let destino = carpeta.join(format!("{clave}-info.pxinfo"));
    if let Some(i) = std::fs::read_to_string(&destino)
        .ok()
        .and_then(|s| InfoPlano::de_pxinfo(&s))
    {
        return Ok(i);
    }
    // En las pruebas el ejecutable no sabe la orden: aqui mismo.
    if cfg!(test) {
        let i = pindesk_cad::info::info_del_fichero(plano)?;
        let _ = std::fs::write(&destino, i.a_pxinfo());
        return Ok(i);
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut orden = std::process::Command::new(exe);
    orden.arg(ORDEN).arg(plano).arg(&destino);
    {
        use std::os::windows::process::CommandExt;
        orden.creation_flags(0x0800_0000);
    }
    let estado = orden.status().map_err(|e| e.to_string())?;
    if !estado.success() {
        let motivo = std::fs::read_to_string(destino.with_extension("error")).unwrap_or_default();
        let _ = std::fs::remove_file(destino.with_extension("error"));
        return Err(format!("no se pudo leer el plano: {motivo}"));
    }
    std::fs::read_to_string(&destino)
        .ok()
        .and_then(|s| InfoPlano::de_pxinfo(&s))
        .ok_or_else(|| "lo leido del plano no se entiende".into())
}
