// **Las pegatinas de comentario en una pagina** (11-nov-2026): el boton de
// comentar, la tira y las pegatinas son los de todos los visores
// (`apps/pindesk/src/comentarios.rs`), pintados por PinDesk en una ventana
// encima de la pagina (`apps/pindesk/src/visor_html/comentar.rs`). La pagina
// solo responde a lo que el texto sabe y PinDesk no: que posicion del texto
// hay en un punto y en que punto esta una posicion. El ancla (la cita con su
// contexto) y buscarla otra vez se cuentan en PinDesk
// (`pindesk_comentarios::Ancla::texto` y `ubicar`), sobre el texto que da
// la pagina: el de las marcas de texto (`html`) o el Markdown de la nota
// (`markdown`).
//
// `window.__pixpinPeg`:
// - `version()`: cambia cuando cambia el texto.
// - `texto()`: el texto entero (unidades UTF-16).
// - `posEn(x, y)`: la posicion del texto en ese punto de la vista (pixeles
//   CSS, como `clientX`), o `null`.
// - `cajas(lista)`: el punto de la vista (`[x, y]`, arriba a la izquierda)
//   de cada posicion de `lista`, o `null` si no se ve ni se sabe.

/** Pone `window.__pixpinPeg` con lo que sabe la pagina. */
export function instalarPegatinas({ version, texto, posEn, cajaEn }) {
  window.__pixpinPeg = {
    version,
    texto,
    posEn(x, y) {
      const p = posEn(x, y)
      return Number.isFinite(p) ? p : null
    },
    cajas(lista) {
      return (Array.isArray(lista) ? lista : []).map(p => {
        if (!Number.isFinite(p)) return null
        const c = cajaEn(p)
        return c && Number.isFinite(c[0]) && Number.isFinite(c[1]) ? c : null
      })
    },
  }
}
