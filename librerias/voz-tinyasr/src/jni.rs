//! **El puente de la app**: `com.forge.pixpin.guardados.tinyasr.TinyAsrNativo`.
//!
//! Las asas son punteros a cajas con su `Mutex`; la clase de Kotlin no las usa tras soltarlas. Cualquier fallo (también un
//! `panic`) sale como `IllegalStateException`: nunca tumba la app.

use crate::{Archivo, Cortador, Voz, a_f32, lineas};
use jni::JNIEnv;
use jni::objects::{JClass, JLongArray, JShortArray, JString};
use jni::sys::{jboolean, jint, jlong, jshortArray, jstring};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;

type R<T> = Result<T, String>;

fn seguro<T>(env: &mut JNIEnv, nada: T, f: impl FnOnce(&mut JNIEnv) -> R<T>) -> T {
    let r = catch_unwind(AssertUnwindSafe(|| f(env))).unwrap_or_else(|_| Err("TinyASR: fallo interno".into()));
    r.unwrap_or_else(|e| {
        if !env.exception_check().unwrap_or(true) {
            let _ = env.throw_new("java/lang/IllegalStateException", e);
        }
        nada
    })
}

fn asa<T>(v: T) -> jlong {
    Box::into_raw(Box::new(Mutex::new(v))) as jlong
}

fn con<T, S>(h: jlong, f: impl FnOnce(&mut T) -> R<S>) -> R<S> {
    if h == 0 {
        return Err("TinyASR: ya está cerrado".into());
    }
    // SAFETY: `h` sale de `asa` con este mismo tipo y Kotlin no lo usa tras `soltar`.
    let m = unsafe { &*(h as *const Mutex<T>) };
    let mut g = m.lock().map_err(|_| "TinyASR: quedó a medias tras un fallo".to_string())?;
    f(&mut g)
}

fn soltar<T>(h: jlong) {
    if h != 0 {
        // SAFETY: igual que en `con`; se suelta una sola vez.
        let _ = catch_unwind(AssertUnwindSafe(|| drop(unsafe { Box::from_raw(h as *mut Mutex<T>) })));
    }
}

fn texto(env: &mut JNIEnv, s: &JString) -> R<String> {
    env.get_string(s).map(Into::into).map_err(|e| e.to_string())
}

fn audio(env: &mut JNIEnv, a: &JShortArray, n: jint) -> R<Vec<f32>> {
    let largo = env.get_array_length(a).map_err(|e| e.to_string())?;
    let mut v = vec![0i16; n.clamp(0, largo) as usize];
    env.get_short_array_region(a, 0, &mut v).map_err(|e| e.to_string())?;
    Ok(a_f32(&v))
}

fn cadena(env: &mut JNIEnv, s: &str) -> R<jstring> {
    env.new_string(s).map(|x| x.into_raw()).map_err(|e| e.to_string())
}

const NADA: jstring = std::ptr::null_mut();

macro_rules! puente {
    ($nombre:ident, ($($a:ident: $t:ty),*) $(-> $r:ty)?, $env:ident, $nada:expr, $cuerpo:expr) => {
        #[unsafe(no_mangle)]
        pub extern "system" fn $nombre<'l>(mut env: JNIEnv<'l>, _c: JClass<'l>, $($a: $t),*) $(-> $r)? {
            seguro(&mut env, $nada, |$env| $cuerpo)
        }
    };
}

puente!(Java_com_forge_pixpin_guardados_tinyasr_TinyAsrNativo_fijarNucleos, () -> jint, _env, 0, Ok(crate::nucleos::fijar() as jint));

puente!(Java_com_forge_pixpin_guardados_tinyasr_TinyAsrNativo_abrir, (modelo: JString<'l>, vad: JString<'l>, hilos: jint) -> jlong, env, 0, {
    let (m, v) = (texto(env, &modelo)?, texto(env, &vad)?);
    Voz::abrir(&m, &v, hilos.max(1) as usize).map(asa)
});

puente!(Java_com_forge_pixpin_guardados_tinyasr_TinyAsrNativo_frase, (h: jlong, pcm: JShortArray<'l>, n: jint, idioma: JString<'l>, haz: jint, pista: JString<'l>) -> jstring, env, NADA, {
    let (x, i, p) = (audio(env, &pcm, n)?, texto(env, &idioma)?, texto(env, &pista)?);
    let r = con(h, |v: &mut Voz| v.frase(&x, &i, haz.max(1) as usize, &p))?;
    cadena(env, &lineas(&r))
});

puente!(Java_com_forge_pixpin_guardados_tinyasr_TinyAsrNativo_soltar, (h: jlong), _env, (), { soltar::<Voz>(h); Ok(()) });

puente!(Java_com_forge_pixpin_guardados_tinyasr_TinyAsrNativo_archivo, (h: jlong, idioma: JString<'l>, haz: jint, pista: JString<'l>) -> jlong, env, 0, {
    let (i, p) = (texto(env, &idioma)?, texto(env, &pista)?);
    con(h, |v: &mut Voz| v.archivo(&i, haz.max(1) as usize, &p)).map(asa)
});

puente!(Java_com_forge_pixpin_guardados_tinyasr_TinyAsrNativo_archivoDar, (h: jlong, pcm: JShortArray<'l>, n: jint, ultimo: jboolean) -> jstring, env, NADA, {
    let x = audio(env, &pcm, n)?;
    let r = con(h, |a: &mut Archivo| {
        let mut v = a.dar(&x);
        if ultimo != 0 { v.extend(a.acabar()) }
        Ok(v)
    })?;
    cadena(env, &lineas(&r))
});

puente!(Java_com_forge_pixpin_guardados_tinyasr_TinyAsrNativo_archivoSoltar, (h: jlong), _env, (), { soltar::<Archivo>(h); Ok(()) });

puente!(Java_com_forge_pixpin_guardados_tinyasr_TinyAsrNativo_oreja, (modelo: JString<'l>, vad: JString<'l>) -> jlong, env, 0, {
    let leer = |r: String| std::fs::read(&r).map_err(|e| format!("{r}: {e}"));
    let (m, v) = (leer(texto(env, &modelo)?)?, leer(texto(env, &vad)?)?);
    let mut o = tinyasr::lid::Model::from_bytes(&m).map_err(|e| e.to_string())?;
    o.set_vad(&v).map_err(|e| e.to_string())?;
    Ok(asa(o))
});

// «es\t0.93», o vacío si no hay voz.
puente!(Java_com_forge_pixpin_guardados_tinyasr_TinyAsrNativo_orejaIdioma, (h: jlong, pcm: JShortArray<'l>, n: jint, entre: JString<'l>) -> jstring, env, NADA, {
    let (x, e) = (audio(env, &pcm, n)?, texto(env, &entre)?);
    let c: Vec<&str> = e.split(',').filter(|s| !s.is_empty()).collect();
    let r = con(h, |o: &mut tinyasr::lid::Model| Ok(o.detect(&x, &c)))?;
    cadena(env, &r.map_or(String::new(), |(l, p)| format!("{l}\t{p:.3}")))
});

puente!(Java_com_forge_pixpin_guardados_tinyasr_TinyAsrNativo_orejaSoltar, (h: jlong), _env, (), { soltar::<tinyasr::lid::Model>(h); Ok(()) });

puente!(Java_com_forge_pixpin_guardados_tinyasr_TinyAsrNativo_cortador, (vad: JString<'l>, pausa_ms: jint) -> jlong, env, 0, {
    let r = texto(env, &vad)?;
    let b = std::fs::read(&r).map_err(|e| format!("{r}: {e}"))?;
    Cortador::nuevo(&b, pausa_ms.max(100) as usize).map(asa)
});

// La frase cerrada (o null). `datos`: [0] su primera muestra, [1] 1 si se está hablando. Un trozo de 100 ms cierra una como
// mucho; si cerrara más (un trozo larguísimo), se juntan: van seguidas.
puente!(Java_com_forge_pixpin_guardados_tinyasr_TinyAsrNativo_cortadorDar, (h: jlong, pcm: JShortArray<'l>, n: jint, ultimo: jboolean, datos: JLongArray<'l>) -> jshortArray, env, std::ptr::null_mut(), {
    let x = audio(env, &pcm, n)?;
    let (f, hablando) = con(h, |c: &mut Cortador| {
        let mut v = c.dar(&x);
        if ultimo != 0 { v.extend(c.acabar()) }
        Ok((v, c.hablando()))
    })?;
    let desde = f.first().map_or(0, |f| f.desde);
    env.set_long_array_region(&datos, 0, &[desde as jlong, hablando as jlong]).map_err(|e| e.to_string())?;
    if f.is_empty() { return Ok(std::ptr::null_mut()) }
    let mut s: Vec<i16> = Vec::new();
    for t in &f {
        // El hueco entre dos, en silencio: los tiempos cuadran.
        s.resize(((t.desde - desde) as usize).max(s.len()), 0);
        s.extend(t.audio.iter().map(|v| (v * 32_768.0).clamp(-32_768.0, 32_767.0) as i16));
    }
    let a = env.new_short_array(s.len() as i32).map_err(|e| e.to_string())?;
    env.set_short_array_region(&a, 0, &s).map_err(|e| e.to_string())?;
    Ok(a.into_raw())
});

puente!(Java_com_forge_pixpin_guardados_tinyasr_TinyAsrNativo_cortadorSoltar, (h: jlong), _env, (), { soltar::<Cortador>(h); Ok(()) });

// **Con dos idiomas** ([`crate::dos`]): la primera línea dice cuál manda (0 o 1) y las demás son las palabras. `h2` puede ser el
// mismo modelo. `antes`: el de la frase anterior.
puente!(Java_com_forge_pixpin_guardados_tinyasr_TinyAsrNativo_fraseDos, (h1: jlong, i1: JString<'l>, h2: jlong, i2: JString<'l>, oreja: jlong, pcm: JShortArray<'l>, n: jint, haz: jint, pista: JString<'l>, antes: jint) -> jstring, env, NADA, {
    let (x, i1, i2, p) = (audio(env, &pcm, n)?, texto(env, &i1)?, texto(env, &i2)?, texto(env, &pista)?);
    let par = [i1.as_str(), i2.as_str()];
    let lid = con(oreja, |o: &mut tinyasr::lid::Model| Ok(o.detect(&x, &par)))?.map(|(l, p)| ((l == par[1]) as usize, p));
    // Los candados, de uno en uno: h1 y h2 suelen ser el mismo.
    let (k, w) = crate::dos::oir(x.len() as f32 / crate::HERCIOS as f32, lid, (antes != 0) as usize, |k| {
        con(if k == 0 { h1 } else { h2 }, |v: &mut Voz| v.frase(&x, par[k], haz.max(1) as usize, &p))
    })?;
    cadena(env, &format!("{k}\n{}", lineas(&w)))
});
