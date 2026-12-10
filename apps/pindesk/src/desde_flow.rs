//! **Lo que se abre desde Flow Launcher** (22-nov-2026, el usuario: «que
//! CUALQUIER archivo que abra desde Flow Launcher se abra directamente en
//! PinDesk, y que PinDesk, como en Android, muestre arriba "Guardar en el
//! chat" o "Abrir con otra aplicación"»).
//!
//! El Flow Launcher del usuario (su copia, rama `pindesk-abrir-archivos`)
//! abre los archivos de sus resultados con `pindesk.exe --desde-flow
//! "<ruta>"` en vez de con su programa de siempre (ajuste «Abrir archivos
//! en PinDesk» del plugin Explorer). Lo demas ya estaba: la ruta llega como
//! la de un «Abrir con PinDesk» del Explorador (`abrir_ficheros`, por la
//! instancia unica si PinDesk ya corre) y se lee **de paso**, con la
//! pastilla de arriba del modo de paso (`barra_de_paso`).
//!
//! Lo unico propio de Flow: **lo que PinDesk no sabe ver** (un `.zip`, un
//! `.psd`, un `.exe` que se cuele...) no se queda en una ficha de archivo
//! pineada, que no sirve para nada si lo que se queria era abrirlo, sino que
//! se abre en el acto con su programa de siempre, desde ESTA copia (que es
//! la que trae el permiso de Flow para pasar al frente). Es el «si PixPin no
//! lo ve, a otra aplicacion» de Android (`AbrirConPixPinActivity`). Si todo
//! lo pedido era de eso, esta copia se va sin arrancar PinDesk.
//!
//! Sin `--desde-flow` (doble clic, «Abrir con» del Explorador) no cambia
//! nada: alli el usuario ya eligio PinDesk para ese archivo.

use std::path::{Path, PathBuf};

/// La marca de la linea de mandatos que pone Flow Launcher.
pub const ARG: &str = "--desde-flow";

/// Si esta copia la arranco Flow Launcher para abrir algo.
pub fn pedido() -> bool {
    std::env::args_os().skip(1).any(|a| a == ARG)
}

/// **Si PinDesk sabe ver `ruta`**: va a un lector, al editor de notas, al
/// pin de Office, al reproductor... o es una foto o un video que el pin
/// ensena. Lo demas acabaria en la ficha muda de un archivo.
pub fn se_ve_en_pindesk(ruta: &Path) -> bool {
    match crate::destino_de_fichero(ruta) {
        crate::DestinoDeFichero::Pin => {
            es_foto_o_video(ruta) || pindesk_codec::wic::extension_de_la_tienda(ruta).is_some()
        }
        _ => true,
    }
}

/// Una foto o un video de los que el pin abre, por la extension.
fn es_foto_o_video(ruta: &Path) -> bool {
    let Some(ext) = ruta.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    pindesk_shell::asociaciones::IMAGENES
        .iter()
        .chain(pindesk_shell::asociaciones::VIDEOS.iter())
        .any(|x| x.eq_ignore_ascii_case(ext))
}

/// Reparte `rutas` en (las de PinDesk, las de su programa), puro y en orden.
pub fn repartir(
    rutas: Vec<PathBuf>,
    se_ve: impl Fn(&Path) -> bool,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    rutas.into_iter().partition(|r| se_ve(r))
}

/// **Las rutas de la linea de mandatos que le tocan a PinDesk**: todas, o,
/// desde Flow, solo las que sabe ver (ver arriba).
pub fn rutas_de_los_argumentos() -> Vec<PathBuf> {
    let rutas = pindesk_shell::mensajero::rutas_de_los_argumentos();
    if !pedido() {
        return rutas;
    }
    repartir(rutas, se_ve_en_pindesk).0
}

/// **Al arrancar, antes de la instancia unica**: desde Flow, lo que PinDesk
/// no sabe ver se abre ya con su programa. `true` si no queda nada para
/// PinDesk y esta copia puede irse (sin arrancar la app entera para nada).
pub fn atender_lo_ajeno() -> bool {
    if !pedido() {
        return false;
    }
    let (propias, ajenas) = repartir(
        pindesk_shell::mensajero::rutas_de_los_argumentos(),
        se_ve_en_pindesk,
    );
    for r in &ajenas {
        tracing::info!(ruta = %r.display(), "desde Flow: a su programa de siempre");
        if let Err(e) = pindesk_shell::abrir::abrir(r) {
            tracing::warn!(%e, ruta = %r.display(), "desde Flow: no se pudo abrir con su programa");
        }
    }
    propias.is_empty() && !ajenas.is_empty()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_reparte_en_orden_y_sin_perder_ninguna() {
        let rutas = vec![
            PathBuf::from(r"C:\a\uno.pdf"),
            PathBuf::from(r"C:\a\dos.zip"),
            PathBuf::from(r"C:\a\tres.png"),
        ];
        let (propias, ajenas) = repartir(rutas, |r| {
            r.extension().is_some_and(|e| e == "pdf" || e == "png")
        });
        assert_eq!(
            propias,
            vec![
                PathBuf::from(r"C:\a\uno.pdf"),
                PathBuf::from(r"C:\a\tres.png")
            ]
        );
        assert_eq!(ajenas, vec![PathBuf::from(r"C:\a\dos.zip")]);
    }

    #[test]
    fn las_fotos_y_los_videos_se_ven_y_un_zip_no() {
        assert!(es_foto_o_video(Path::new(r"C:\a\Foto.JPG")));
        assert!(es_foto_o_video(Path::new(r"C:\a\clip.mp4")));
        assert!(!es_foto_o_video(Path::new(r"C:\a\copia.zip")));
        assert!(!es_foto_o_video(Path::new(r"C:\a\sin extension")));
    }

    #[test]
    fn un_pdf_y_una_nota_van_a_pindesk_y_un_ejecutable_no() {
        assert!(se_ve_en_pindesk(Path::new(r"C:\no-esta\informe.pdf")));
        assert!(se_ve_en_pindesk(Path::new(r"C:\no-esta\apuntes.md")));
        // Caso negativo: lo que PinDesk no ve, a su programa.
        assert!(!se_ve_en_pindesk(Path::new(r"C:\no-esta\instalar.exe")));
        assert!(!se_ve_en_pindesk(Path::new(r"C:\no-esta\copia.7z")));
    }
}
