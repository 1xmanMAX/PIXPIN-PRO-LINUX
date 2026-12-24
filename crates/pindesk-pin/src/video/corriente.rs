//! **Media Foundation leyendo un archivo que crece**: un `IMFByteStream`
//! sobre `pindesk_ui::video_que_llega::ArchivoQueCrece`.
//!
//! El reproductor pide los bytes con `BeginRead` y espera el aviso; las
//! lecturas se hacen en un hilo propio, que duerme mientras no llega lo que
//! falta. Asi ningun hilo de Media Foundation ni el de la ventana se queda
//! parado, y «no ha llegado aun» no es un error: es una lectura que tarda.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};

use pindesk_ui::video_que_llega::ArchivoQueCrece;
use windows::Win32::Foundation::{E_ABORT, E_FAIL, E_NOTIMPL, E_POINTER, S_OK};
use windows::Win32::Media::MediaFoundation::{
    IMFAsyncCallback, IMFAsyncResult, IMFByteStream, IMFByteStream_Impl,
    MFBYTESTREAM_DOES_NOT_USE_NETWORK, MFBYTESTREAM_IS_READABLE, MFBYTESTREAM_IS_SEEKABLE,
    MFBYTESTREAM_SEEK_ORIGIN, MFCreateAsyncResult, MFInvokeCallback, msoBegin,
};
use windows::core::{BOOL, HRESULT, IUnknown, Interface, Ref, Result, implement};

/// Una lectura pedida.
struct Peticion {
    destino: *mut u8,
    cuanto: u32,
    aviso: IMFAsyncResult,
}

// SAFETY: el bufer es de quien llamo a `BeginRead` y, por contrato, no se
// toca ni se suelta hasta que recibe el aviso; `IMFAsyncResult` es de Media
// Foundation, de apartamento libre.
unsafe impl Send for Peticion {}

struct Comun {
    archivo: Arc<ArchivoQueCrece>,
    posicion: AtomicU64,
    /// Lo leido por cada aviso, hasta que lo recoge `EndRead`.
    leido: Mutex<HashMap<usize, u32>>,
}

impl Comun {
    /// Lee en `destino` y mueve la posicion. Llena el bufer (o hasta el
    /// final): hay lectores que toman una lectura corta por el final.
    ///
    /// # Safety
    /// `destino` tiene que valer para escribir `cuanto` bytes.
    unsafe fn leer(&self, destino: *mut u8, cuanto: u32) -> std::io::Result<u32> {
        // SAFETY: lo promete quien llama.
        let b = unsafe { std::slice::from_raw_parts_mut(destino, cuanto as usize) };
        let desde = self.posicion.load(Ordering::SeqCst);
        let mut hechos = 0usize;
        while hechos < b.len() {
            match self.archivo.leer(desde + hechos as u64, &mut b[hechos..])? {
                0 => break,
                n => hechos += n,
            }
        }
        self.posicion.store(desde + hechos as u64, Ordering::SeqCst);
        Ok(hechos as u32)
    }
}

fn codigo(e: &std::io::Error) -> HRESULT {
    if e.kind() == std::io::ErrorKind::Interrupted {
        E_ABORT
    } else {
        E_FAIL
    }
}

#[implement(IMFByteStream)]
struct Corriente {
    comun: Arc<Comun>,
    pedir: Mutex<Option<Sender<Peticion>>>,
}

/// El `IMFByteStream` de `archivo`. Al soltarlo, su hilo acaba.
pub(super) fn de(archivo: Arc<ArchivoQueCrece>) -> std::io::Result<IMFByteStream> {
    let comun = Arc::new(Comun {
        archivo,
        posicion: AtomicU64::new(0),
        leido: Mutex::new(HashMap::new()),
    });
    let (pedir, llegan) = channel::<Peticion>();
    let suyo = Arc::clone(&comun);
    std::thread::Builder::new()
        .name("video-que-llega".into())
        .spawn(move || {
            for p in llegan {
                // SAFETY: ver `Peticion`: el bufer vale hasta el aviso.
                let r = unsafe { suyo.leer(p.destino, p.cuanto) };
                let estado = match r {
                    Ok(n) => {
                        suyo.leido
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .insert(p.aviso.as_raw() as usize, n);
                        S_OK
                    }
                    Err(e) => {
                        tracing::info!(%e, "el video que llega: lectura sin acabar");
                        codigo(&e)
                    }
                };
                // SAFETY: el aviso es nuestro y esta vivo.
                unsafe {
                    let _ = p.aviso.SetStatus(estado);
                    let _ = MFInvokeCallback(&p.aviso);
                }
            }
        })?;
    Ok(Corriente {
        comun,
        pedir: Mutex::new(Some(pedir)),
    }
    .into())
}

impl IMFByteStream_Impl for Corriente_Impl {
    fn GetCapabilities(&self) -> Result<u32> {
        Ok(MFBYTESTREAM_IS_READABLE | MFBYTESTREAM_IS_SEEKABLE | MFBYTESTREAM_DOES_NOT_USE_NETWORK)
    }

    fn GetLength(&self) -> Result<u64> {
        Ok(self.comun.archivo.total())
    }

    fn SetLength(&self, _largo: u64) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn GetCurrentPosition(&self) -> Result<u64> {
        Ok(self.comun.posicion.load(Ordering::SeqCst))
    }

    fn SetCurrentPosition(&self, donde: u64) -> Result<()> {
        self.comun
            .posicion
            .store(donde.min(self.comun.archivo.total()), Ordering::SeqCst);
        Ok(())
    }

    fn IsEndOfStream(&self) -> Result<BOOL> {
        let p = self.comun.posicion.load(Ordering::SeqCst);
        Ok((p >= self.comun.archivo.total()).into())
    }

    fn Read(&self, pb: *mut u8, cb: u32, pcbread: *mut u32) -> Result<()> {
        if pb.is_null() {
            return Err(E_POINTER.into());
        }
        // SAFETY: el contrato de `Read`: `pb` vale para `cb` bytes.
        let n = unsafe { self.comun.leer(pb, cb) }.map_err(|e| codigo(&e))?;
        if !pcbread.is_null() {
            // SAFETY: puntero de salida de quien llama, comprobado.
            unsafe { *pcbread = n };
        }
        Ok(())
    }

    fn BeginRead(
        &self,
        pb: *mut u8,
        cb: u32,
        pcallback: Ref<IMFAsyncCallback>,
        punkstate: Ref<IUnknown>,
    ) -> Result<()> {
        if pb.is_null() {
            return Err(E_POINTER.into());
        }
        // SAFETY: interfaces de quien llama, vivas durante la llamada.
        let aviso = unsafe { MFCreateAsyncResult(None, pcallback.as_ref(), punkstate.as_ref())? };
        let g = self.pedir.lock().unwrap_or_else(|e| e.into_inner());
        g.as_ref()
            .ok_or(E_ABORT)?
            .send(Peticion {
                destino: pb,
                cuanto: cb,
                aviso,
            })
            .map_err(|_| E_FAIL)?;
        Ok(())
    }

    fn EndRead(&self, presult: Ref<IMFAsyncResult>) -> Result<u32> {
        let r = presult.ok()?;
        // SAFETY: consulta sobre el aviso que da quien llama.
        unsafe { r.GetStatus()? };
        Ok(self
            .comun
            .leido
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&(r.as_raw() as usize))
            .unwrap_or(0))
    }

    fn Write(&self, _pb: *const u8, _cb: u32) -> Result<u32> {
        Err(E_NOTIMPL.into())
    }

    fn BeginWrite(
        &self,
        _pb: *const u8,
        _cb: u32,
        _pcallback: Ref<IMFAsyncCallback>,
        _punkstate: Ref<IUnknown>,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn EndWrite(&self, _presult: Ref<IMFAsyncResult>) -> Result<u32> {
        Err(E_NOTIMPL.into())
    }

    fn Seek(&self, origen: MFBYTESTREAM_SEEK_ORIGIN, cuanto: i64, _banderas: u32) -> Result<u64> {
        let total = self.comun.archivo.total();
        let base = if origen == msoBegin {
            0
        } else {
            self.comun.posicion.load(Ordering::SeqCst)
        };
        let a = base.saturating_add_signed(cuanto).min(total);
        self.comun.posicion.store(a, Ordering::SeqCst);
        Ok(a)
    }

    fn Flush(&self) -> Result<()> {
        Ok(())
    }

    fn Close(&self) -> Result<()> {
        self.comun.archivo.parar();
        *self.pedir.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;
    use windows::Win32::Media::MediaFoundation::{IMFAsyncCallback_Impl, msoCurrent};

    #[implement(IMFAsyncCallback)]
    struct Avisa(Sender<(usize, i32)>);

    impl IMFAsyncCallback_Impl for Avisa_Impl {
        fn GetParameters(&self, _f: *mut u32, _q: *mut u32) -> Result<()> {
            Err(E_NOTIMPL.into())
        }
        fn Invoke(&self, r: Ref<IMFAsyncResult>) -> Result<()> {
            let r = r.ok()?;
            // SAFETY: consulta sobre el aviso vivo.
            let hr = unsafe { r.GetStatus() }.map_or_else(|e| e.code().0, |_| 0);
            // Se cuenta uno mas: quien prueba llama a `EndRead` despues.
            let _ = self.0.send((r.clone().into_raw() as usize, hr));
            Ok(())
        }
    }

    #[test]
    fn media_foundation_lee_y_espera_lo_que_falta() {
        crate::video::arrancar_mf();
        let ruta = std::env::temp_dir().join(format!("pindesk-corriente-{}", std::process::id()));
        std::fs::write(&ruta, (0..100u8).collect::<Vec<_>>()).unwrap();
        let ya = Arc::new(AtomicBool::new(false));
        let mira = Arc::clone(&ya);
        let a = ArchivoQueCrece::abrir(&ruta, 100, Duration::from_secs(20), move || {
            Some(if mira.load(Ordering::SeqCst) { 100 } else { 40 })
        })
        .unwrap();
        let s = de(Arc::new(a)).unwrap();
        let (tx, rx) = channel();
        let cb: IMFAsyncCallback = Avisa(tx).into();
        let mut b = [0u8; 60];
        // SAFETY: interfaces propias; `b` vive hasta el ultimo aviso.
        unsafe {
            assert_eq!(s.GetLength().unwrap(), 100);
            let mut n = 0;
            s.Read(&mut b[..10], &mut n).unwrap();
            assert_eq!((n, b[9]), (10, 9));
            // Pide mas de lo que hay: espera, y no lo da por acabado.
            s.BeginRead(&mut b, &cb, None).unwrap();
            assert!(rx.recv_timeout(Duration::from_millis(200)).is_err());
            ya.store(true, Ordering::SeqCst);
            let (r, hr) = rx.recv_timeout(Duration::from_secs(5)).unwrap();
            assert_eq!(hr, 0);
            let r = IMFAsyncResult::from_raw(r as *mut _);
            assert_eq!(s.EndRead(&r).unwrap(), 60);
            assert_eq!((b[0], b[59]), (10, 69));
            assert_eq!(s.GetCurrentPosition().unwrap(), 70);
            assert_eq!(s.Seek(msoCurrent, -20, 0).unwrap(), 50);
            s.SetCurrentPosition(100).unwrap();
            assert!(s.IsEndOfStream().unwrap().as_bool());
            // Cerrada, ya no se piden mas.
            s.Close().unwrap();
            assert!(s.BeginRead(&mut b, &cb, None).is_err());
        }
        let _ = std::fs::remove_file(&ruta);
    }
}
