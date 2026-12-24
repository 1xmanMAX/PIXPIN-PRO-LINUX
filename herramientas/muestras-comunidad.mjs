// **Lo que contesta la galeria de la comunidad**, para las pruebas de Windows (`crates/pindesk-licencia/src/comunidad.rs`).
//
// Usa el `galeria.mjs` de verdad (`servidor/pindesk` del repositorio de Android) con un almacen en memoria y dos
// cuentas de mentira, sin red. El `pedido` es el que arma `Borrador::cuerpo`: la prueba comprueba que son iguales.
//
//   node herramientas/muestras-comunidad.mjs <carpeta de servidor/pindesk> > crates/pindesk-licencia/pruebas/comunidad.json
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";

const raiz = path.resolve(process.argv[2] ?? "servidor/pindesk");
const { crearGaleria } = await import(pathToFileURL(path.join(raiz, "src/galeria.mjs")));

const datos = {};
const almacen = {
  leer: (k) => (datos[k] ? structuredClone(datos[k]) : null),
  cambiar: (k, f) => structuredClone((datos[k] = f(almacen.leer(k)))),
};
const carpeta = fs.mkdtempSync(path.join(os.tmpdir(), "pindesk-comunidad-"));
let reloj = 1_790_000_000_000;
const g = crearGaleria({ almacen, cfg: { galeriaRevision: true, galeriaPorDia: 4, galeriaMaxBytes: 1000 }, ahora: () => reloj++, carpeta });

const ana = { uid: "u1", nombre: "Ana Pérez", email: "ana@x.org" };
const luis = { uid: "u2", nombre: "Luis", email: "luis@x.org" };

async function pedir(metodo, ruta, quien, cuerpo) {
  let salida;
  await g.manejar(new URL(ruta, "http://x"), { method: metodo }, {}, {
    quien: () => quien,
    cuerpo: async () => cuerpo ?? {},
    responder: (_res, codigo, c) => { salida = { codigo, cuerpo: c }; },
  });
  return salida;
}
async function panel(cuerpo) {
  await g.panel("galeria/estado", null, { method: "POST" }, null, { cuerpo: async () => cuerpo, responder: () => {}, usuarios: () => ({}) });
}
const b64 = (b) => Buffer.from(b).toString("base64");

const pedido = {
  tipo: "figura", titulo: "Árbol de «prueba»", descripcion: "Para planos", etiquetas: ["árboles", "plano"], nombre: "arbol.svg",
  contenido: b64("<svg xmlns='http://www.w3.org/2000/svg'/>"), vista: b64([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0]),
};
const m = { pedido };
m.publicar = await pedir("POST", "/v1/galeria", ana, pedido);
const id = m.publicar.cuerpo.item.id;
m.antes_de_revisar = await pedir("GET", "/v1/galeria", null);
m.mias = await pedir("GET", "/v1/galeria/mias", ana);
await panel({ id, estado: "publicada" });
m.lista = await pedir("GET", "/v1/galeria?orden=nuevas&tipo=figura&q=arbol", luis);
// Una version nueva: sin decir nada de la portada, sigue la de antes; con `vista: null`, se quita.
m.callada = await pedir("POST", "/v1/galeria", ana, { ...pedido, vista: undefined, reemplaza: id });
m.quitada = await pedir("POST", "/v1/galeria", ana, { ...pedido, vista: null, reemplaza: id });
await pedir("POST", "/v1/galeria", ana, { ...pedido, reemplaza: id });
await panel({ id, estado: "publicada" });
m.gusta = await pedir("POST", `/v1/galeria/${id}/gusta`, luis, { si: true });
m.denunciar = await pedir("POST", `/v1/galeria/${id}/denunciar`, luis, { motivo: "spam" });
m.no_es_tuya = await pedir("POST", `/v1/galeria/${id}/borrar`, luis);
await panel({ id, estado: "rechazada", motivo: "No es tuyo" });
m.mias_rechazada = await pedir("GET", "/v1/galeria/mias", ana);
m.sin_sesion = await pedir("POST", "/v1/galeria", null, pedido);
m.bloqueada = await pedir("POST", "/v1/galeria", { ...luis, bloqueada: true }, pedido);
m.falta_titulo = await pedir("POST", "/v1/galeria", luis, { ...pedido, titulo: "ab" });
m.grande = await pedir("POST", "/v1/galeria", luis, { ...pedido, contenido: b64("x".repeat(1001)) });
m.no_existe = await pedir("GET", "/v1/galeria/no-esta/archivo", null);
for (let i = 0; i < 4; i++) await pedir("POST", "/v1/galeria", luis, pedido);
m.demasiadas_hoy = await pedir("POST", "/v1/galeria", luis, pedido);
m.borrar = await pedir("POST", `/v1/galeria/${id}/borrar`, ana);

fs.rmSync(carpeta, { recursive: true, force: true });
console.log(JSON.stringify(m, null, 1));
