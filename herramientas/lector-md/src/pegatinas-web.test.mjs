// `node --test herramientas/lector-md/src/pegatinas-web.test.mjs`.
import test from 'node:test'
import assert from 'node:assert/strict'
import { instalarPegatinas } from './pegatinas-web.js'

test('la pagina responde por sus pegatinas sin colar lo que no es un numero', () => {
  globalThis.window = {}
  instalarPegatinas({
    version: () => 3,
    texto: () => 'La losa ya esta hormigonada.',
    posEn: (x, y) => (x < 0 ? null : x + y),
    cajaEn: p => (p > 10 ? null : [p * 2, 5]),
  })
  const P = window.__pixpinPeg
  assert.equal(P.version(), 3)
  assert.equal(P.texto().length, 28)
  assert.equal(P.posEn(2, 3), 5)
  assert.deepEqual(P.cajas([1, 4]), [[2, 5], [8, 5]])
  // Casos negativos: fuera del texto, una posicion que no se ve y basura.
  assert.equal(P.posEn(-1, 3), null)
  assert.deepEqual(P.cajas([11, 'x', null]), [null, null, null])
  assert.deepEqual(P.cajas(undefined), [])
})
