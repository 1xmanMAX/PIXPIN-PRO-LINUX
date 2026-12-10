// El logo de PinDesk (rediseñado el 9-nov-2026, el de Android 1e21577f:
// docs/logo/pindesk-logo.svg y res/drawable/logo_pindesk.xml) en todos los
// iconos de Windows: la «P» con su punto sobre una ciudad en obra (edificios,
// una grua y un puente) y una orbita, en el degradado turquesa → azul →
// violeta. Sale de dos vectores:
//
//   - herramientas/logo/pindesk-logo.svg: el logo entero (copia del de
//     Android), para 40 px en adelante y los PNG.
//   - herramientas/logo/pindesk-logo-pequeno.svg: el mismo fondo con solo la
//     «P» y su punto, para 16, 20, 24 y 32 px: la ciudad no se lee a ese
//     tamaño (Android hace lo mismo en ic_notificacion.xml).
//
// Destinos:
//
//   - apps/pindesk/recursos/pindesk.ico (el .exe, la bandeja y las ventanas:
//     todo carga el recurso 1 de pindesk.rc)
//   - apps/pindesk-plantillas/recursos/pindesk-plantillas.ico
//   - apps/pindesk-lanzador/plugin/Images/pindesk.png (Flow Launcher)
//   - extensiones/navegador/iconos/pindesk.png (la extension del navegador)
//
// El .ico lleva 16, 20, 24, 32, 40, 48, 64 y 256 px, cada uno en PNG (Windows
// Vista en adelante). Cada tamaño se pinta desde el vector con Chromium (no
// se encoge uno grande), y en los pequeños la «P» va ajustada a la rejilla
// de pixeles (trazo entero, sin bordes a medio pixel) para que se lea nitida.
//
// Uso: node herramientas/logo-pindesk.mjs [--muestras <carpeta>]
//   --muestras: deja tambien cada tamaño en PNG para mirarlo.
//
// Necesita Playwright con Chromium (`npm i -g playwright`, `npx playwright
// install chromium`). Lo de tienda/ (la Microsoft Store) no se toca aqui.

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const { chromium } = require("playwright");

const raiz = join(dirname(fileURLToPath(import.meta.url)), "..");
const vector = readFileSync(join(raiz, "herramientas/logo/pindesk-logo.svg"), "utf8");
const pequeno = readFileSync(join(raiz, "herramientas/logo/pindesk-logo-pequeno.svg"), "utf8");

const TAMANOS = [16, 20, 24, 32, 40, 48, 64, 256];

/**
 * Los tamaños pequeños, en pixeles enteros: el trazo de la «P» (el del
 * vector, 13 de 100 por 0,56, da 1,2 px a 16 y 2,3 a 32) y el ancho del punto
 * (1,6 px a 16). Enteros para que nada quede a medio pixel; a 16, trazo de 1
 * para que el hueco de la «P» se vea y el punto no se junte con ella (con 2
 * parecia una «R»).
 */
const REJILLA = {
  16: { trazo: 1, punto: 2 },
  20: { trazo: 2, punto: 2 },
  24: { trazo: 2, punto: 3 },
  32: { trazo: 3, punto: 4 },
};

/**
 * El SVG a `lado` px: el entero desde 40, el pequeño (solo la «P») hasta 32.
 * En los pequeños, la «P» se ajusta a la rejilla de
 * pixeles (REJILLA): trazo entero, el palo y la barra de arriba movidos
 * menos de medio pixel para que sus bordes caigan en pixeles enteros, y el
 * punto de ancho entero y centrado en la rejilla. Entre las dos barras de la
 * «P» hay 44 × 0,56 = 24,64 unidades: casi un numero entero de pixeles en
 * todos estos tamaños, asi que la de abajo cae tambien en su sitio.
 */
function svgA(lado) {
  const rejilla = REJILLA[lado];
  const fuente = rejilla ? pequeno : vector;
  let s = fuente.replace(/width="\d+" height="\d+"/, `width="${lado}" height="${lado}"`);
  if (!rejilla) return s;
  const { trazo: w, punto: d } = rejilla;
  const px = lado / 100; // pixeles por unidad del cuadro de 100
  const k = 0.56 * px; // pixeles por unidad de la «P»
  const ajuste = (v) => Math.round(v) - v;
  // El borde izquierdo del palo (x = 30) y el de arriba de la barra (y = 14).
  const dx = ajuste((22 + 30 * 0.56) * px - w / 2);
  const dy = ajuste((22 + 14 * 0.56) * px - w / 2);
  s = s.replace(
    'transform="translate(22 22) scale(0.56)"',
    `transform="translate(${22 + dx / px} ${22 + dy / px}) scale(0.56)"`,
  );
  s = s.replace('stroke-width="13"', `stroke-width="${w / k}"`);
  // El punto: un cuadro de `d` pixeles enteros (redondo dentro), en su
  // sitio pero con al menos un pixel libre bajo la barra de abajo de la
  // «P»: en el vector los separan 6,5 unidades, medio pixel a 16, y pegados
  // la «P» parece una «R».
  const arriba = Math.round((22 + 14 * 0.56) * px - w / 2); // la barra de arriba
  const bajoLaP = arriba + Math.round(44 * k) + w; // debajo de la de abajo
  const x0 = Math.round((22 + 70 * 0.56) * px - d / 2);
  const y0 = Math.max(Math.round((22 + 80 * 0.56) * px - d / 2), bajoLaP + 1);
  // De pixeles del icono a unidades de la «P» (con su translate ya movido).
  const enP = (v, mov) => (v - mov) / k - 22 / 0.56;
  const cx = enP(x0 + d / 2, dx);
  const cy = enP(y0 + d / 2, dy);
  // Un punto de 2 o 3 pixeles con el radio justo sale gris en las esquinas:
  // un poco mas lleno para que se vea blanco.
  const radio = (d / 2) * (d <= 3 ? 1.2 : 1);
  s = s.replace('cx="70" cy="80" r="9"', `cx="${cx}" cy="${cy}" r="${radio / k}"`);
  return s;
}

/** Un PNG de `lado` px con el fondo transparente. */
async function pintar(pagina, lado) {
  await pagina.setViewportSize({ width: lado, height: lado });
  await pagina.setContent(
    `<!doctype html><html><body style="margin:0;background:transparent">${svgA(lado)}</body></html>`,
  );
  return pagina.locator("svg").screenshot({ omitBackground: true, type: "png" });
}

/** Un .ico con cada PNG tal cual (cabecera, entradas de 16 bytes, datos). */
function ico(pngs) {
  const cabecera = Buffer.alloc(6);
  cabecera.writeUInt16LE(0, 0);
  cabecera.writeUInt16LE(1, 2); // 1: icono
  cabecera.writeUInt16LE(pngs.length, 4);
  const entradas = [];
  let desplazamiento = 6 + 16 * pngs.length;
  for (const { lado, png } of pngs) {
    const e = Buffer.alloc(16);
    e.writeUInt8(lado >= 256 ? 0 : lado, 0); // 0 quiere decir 256
    e.writeUInt8(lado >= 256 ? 0 : lado, 1);
    e.writeUInt8(0, 2); // sin paleta
    e.writeUInt8(0, 3);
    e.writeUInt16LE(1, 4); // planos
    e.writeUInt16LE(32, 6); // bits por pixel
    e.writeUInt32LE(png.length, 8);
    e.writeUInt32LE(desplazamiento, 12);
    desplazamiento += png.length;
    entradas.push(e);
  }
  return Buffer.concat([cabecera, ...entradas, ...pngs.map((p) => p.png)]);
}

const i = process.argv.indexOf("--muestras");
const muestras = i > 0 ? process.argv[i + 1] : null;

const navegador = await chromium.launch();
try {
  const pagina = await navegador.newPage({ deviceScaleFactor: 1 });
  const pngs = [];
  for (const lado of TAMANOS) pngs.push({ lado, png: await pintar(pagina, lado) });
  const icono = ico(pngs);
  for (const destino of [
    "apps/pindesk/recursos/pindesk.ico",
    "apps/pindesk-plantillas/recursos/pindesk-plantillas.ico",
  ]) {
    writeFileSync(join(raiz, destino), icono);
    console.log(`${destino}: ${icono.length} bytes, ${TAMANOS.join("/")} px`);
  }
  const grande = pngs.find((p) => p.lado === 256).png;
  for (const destino of [
    "apps/pindesk-lanzador/plugin/Images/pindesk.png",
    "extensiones/navegador/iconos/pindesk.png",
  ]) {
    writeFileSync(join(raiz, destino), grande);
    console.log(`${destino}: 256 px`);
  }
  if (muestras) {
    mkdirSync(muestras, { recursive: true });
    for (const { lado, png } of pngs) writeFileSync(join(muestras, `logo-${lado}.png`), png);
    console.log(`muestras en ${muestras}`);
  }
} finally {
  await navegador.close();
}
