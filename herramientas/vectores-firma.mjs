// **Las muestras firmadas del servidor de PinDesk para las pruebas de Windows** (7-nov-2026).
//
// Arranca el servidor de verdad (`servidor/pindesk` del repositorio de Android, el unico servidor de todas las
// apps) con un Google de mentira, y guarda lo que firma: el catalogo (`/v1/catalogo`), la respuesta de entrar
// (`/v1/entrar`: sesion, cuenta, licencia de prueba de 30 dias y catalogo), la de `/v1/estado` (con el cupo) y una
// version con su parte para Windows (`windows: {version, url, sha256}`, ver docs/licencias.md). Ademas, unas
// tocadas a mano que NO deben valer. Las pruebas de `crates/pindesk-licencia` (`pruebas_del_servidor.rs`) las
// comprueban con la clave publica que va al lado: si Rust y Node no firman y comprueban igual, fallan.
//
//   node herramientas/vectores-firma.mjs <carpeta de servidor/pindesk> > crates/pindesk-licencia/pruebas/servidor.json
import http from "node:http";
import crypto from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { pathToFileURL } from "node:url";

const raiz = path.resolve(process.argv[2] ?? "servidor/pindesk");
const { crearServidor } = await import(pathToFileURL(path.join(raiz, "src/servidor.mjs")));
const { clavesNuevas, firmar, b64url, deB64url, idDeClave } = await import(pathToFileURL(path.join(raiz, "src/firma.mjs")));

const ID_CLIENTE = "escritorio-123.apps.googleusercontent.com";
const google = crypto.generateKeyPairSync("rsa", { modulusLength: 2048 });
const jwk = { ...google.publicKey.export({ format: "jwk" }), kid: "k1", alg: "RS256", use: "sig" };
function idToken(datos) {
  const cab = b64url(JSON.stringify({ alg: "RS256", kid: "k1", typ: "JWT" }));
  const cuerpo = b64url(JSON.stringify({ iss: "https://accounts.google.com", aud: ID_CLIENTE, exp: Math.floor(Date.now() / 1000) + 600, email_verified: true, ...datos }));
  return `${cab}.${cuerpo}.${b64url(crypto.sign("sha256", Buffer.from(`${cab}.${cuerpo}`), google.privateKey))}`;
}
const escuchar = (s) => new Promise((ok) => s.listen(0, "127.0.0.1", () => ok(`http://127.0.0.1:${s.address().port}`)));

const certs = await escuchar(http.createServer((q, r) => { r.writeHead(200, { "content-type": "application/json" }); r.end(JSON.stringify({ keys: [jwk] })); }));
const { privada, publica } = clavesNuevas();
// La hora del servidor: ahora (el id_token de Google de mentira caduca en 10 minutos de verdad).
const t = Date.now();
const { servidor } = crearServidor({
  puerto: 0, host: "127.0.0.1", datos: fs.mkdtempSync(path.join(os.tmpdir(), "pindesk-vectores-")), clavePrivada: privada,
  secretoSesion: "x".repeat(40), googleClientIds: [ID_CLIENTE], googleCerts: certs, claudeKey: null, anthropic: "http://127.0.0.1:1",
  adminClave: "panel", adminTotp: null, adminCorreos: [], diasDePrueba: 30, diasDeSesion: 90, diasDeLicencia: 7,
  cupoGratis: 15, cupoPro: 150, modelosPermitidos: [], maxTokens: 1000, galeriaRevision: true, galeriaPorDia: 10, galeriaMaxBytes: 1000,
}, () => t);
const base = await escuchar(servidor);
const pedir = async (ruta, { metodo = "GET", cuerpo, sesion, admin } = {}) => {
  const h = { "content-type": "application/json" };
  if (sesion) h.authorization = `Bearer ${sesion}`;
  if (admin) h["x-admin-clave"] = "panel";
  const r = await fetch(base + ruta, { method: metodo, headers: h, body: cuerpo ? JSON.stringify(cuerpo) : undefined });
  return r.json();
};

// Una funcion de Pro y otra con un cambio programado, para que el catalogo traiga de todo.
await pedir("/admin/api/funcion", { metodo: "POST", admin: true, cuerpo: { id: "chats", estado: "pro", nombre: "Chats y proyectos" } });
await pedir("/admin/api/funcion", { metodo: "POST", admin: true, cuerpo: { id: "capturas", estado: "gratis", programar: { estado: "pro", desde: t + 7 * 86_400_000 }, aviso: "Desde el 14 será parte de Pro" } });
const catalogo = await pedir("/v1/catalogo");
const entrar = await pedir("/v1/entrar", { metodo: "POST", cuerpo: { idToken: idToken({ sub: "111", email: "Ana@Gmail.com", name: "Ana Pérez ✦" }) } });
const estado = await pedir("/v1/estado", { sesion: entrar.sesion });
// La version: lo de Android tal cual y, al lado, la parte de Windows propuesta (el panel de hoy aun no la guarda).
const version = firmar({ tipo: "version", versionCode: 300, versionName: "1.0.0", url: "https://x/a.apk", sha256: "a".repeat(64), tamano: null, notas: "Nuevo", minimo: 280,
  windows: { version: "0.2.0", url: "https://example.com/PinDesk-Windows-x64.zip", sha256: "b".repeat(64), tamano: 52_000_000, notas: "Novedades de Windows", minimo: "0.1.0" },
  emitido: t }, privada);
const sinVersion = await pedir("/v1/version");
// Muchas firmas del mismo tipo: ECDSA saca una distinta cada vez (la mitad con la «s» alta), y todas valen.
const muchas = Array.from({ length: 32 }, (_, i) => firmar({ tipo: "prueba", i, texto: "ñandú ✦ 😀 «comillas» \"y\" \\" }, privada));

// Las tocadas: cambiar una letra de los datos, la firma de otro documento, firmado con otra clave, la firma rota.
const tocado = JSON.parse(deB64url(catalogo.datos)); tocado.funciones.chats.estado = "gratis";
const otra = clavesNuevas();
const malos = {
  datos_cambiados: { ...catalogo, datos: b64url(JSON.stringify(tocado)) },
  firma_de_otro: { ...catalogo, firma: entrar.licencia.firma },
  otra_clave: firmar(tocado, otra.privada),
  firma_rota: { ...catalogo, firma: catalogo.firma.slice(0, -6) + "AAAAAA" },
};

process.stdout.write(JSON.stringify({ publica, clave: idDeClave(publica), ahora: t, catalogo, entrar, estado, version, sin_version: sinVersion, muchas, malos }, null, 2) + "\n");
servidor.close();
process.exit(0);
