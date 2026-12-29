# Cuentas, funciones y PinDesk Pro en Windows (7-nov-2026)

Decidido por el dueño: Windows se organiza **igual que Android** y con **el mismo servidor y las mismas cuentas**.
Un solo servidor para todas las apps: `servidor/pindesk` del repositorio de Android (Node 22, para una VPS; su
README explica cómo instalarlo). El Cloudflare Worker `servidor/licencias` que hubo aquí unas horas (token `pdl1.`
Ed25519, dispositivos, Lemon Squeezy y Mercado Pago) **se quitó**; su lógica de pagos queda como propuesta al final
de este documento, para llevarla a `servidor/pindesk`.

Lo que da el servidor, y Windows ya usa:

- **Entrar con Google** (`POST /v1/entrar {"idToken"}`) → sesión, cuenta, licencia y catálogo. Las cuentas nuevas
  tienen **30 días de Pro** de prueba.
- **El catálogo firmado** (`GET /v1/catalogo`): cada función es *oculta*, *gratis* o *pro*, con cambios programados
  («desde el 1 de diciembre, Pro») y un aviso. Se cambia desde el panel, sin sacar una versión nueva.
- **La licencia firmada** de cada cuenta (`GET /v1/estado`, con la sesión): plan (`gratis`, `prueba`, `pro`), hasta
  cuándo, funciones regaladas, bloqueada, y `vence` (7 días: sin red, pasado eso vuelve a gratis).
- **El asistente** (`POST /v1/messages`, igual que la API de Anthropic) con la clave de Claude del servidor y un cupo
  por persona y día (15 gratis, 150 con Pro).
- **La versión firmada** (`GET /v1/version`) para actualizarse sola.
- El panel (`/admin`) con *+1 mes Pro* / *+1 año Pro* cuando se paga por Yape, regalar funciones, bloquear.

## Las ediciones

Ver [ramas.md](ramas.md). La edición está en **`edicion.txt`** (en la raíz del repositorio, una palabra) y llega al
programa al compilar (`crates/pindesk-cuenta/build.rs` → `env!("PINDESK_EDICION")`), como `app/edicion.txt` →
`BuildConfig.EDICION` en Android.

- **`completa`** (`main` y `microsoft-store`): todo se ve y se usa; el catálogo no manda, no hay hoja «Función Pro»
  ni «Qué incluye Pro» (`Disponible.todoAbierto` de Android). La cuenta de Google y el asistente con cupo siguen
  funcionando si la compilación trae el servidor.
- **`restringida`** (su rama, que solo cambia `edicion.txt`): manda el catálogo.

Lo que el dueño tiene que configurar para Windows (Google, la VPS, las variables de GitHub, el panel): en
**[servidor-windows.md](servidor-windows.md)**.

## Desde el 7-dic-2026: cuenta opcional y todo gratis (Android 0.278)

> **Solo mientras dure la beta** (el dueño, 7-dic-2026): «mientras esté en beta se pondrá gratis; una vez salga
> de beta se pasará de pago», cuando el servidor esté arreglado. Entonces: `TODO_GRATIS = false` en la restringida
> (y en Android), y decidir si `CUENTA_OBLIGATORIA` vuelve a `true`.

Dos interruptores de compilación en `crates/pindesk-cuenta/src/config.rs` (junto a `ACTUALIZARSE_SOLA`), los mismos
que `TODO_GRATIS` y `CUENTA_OBLIGATORIA` de `app/build.gradle.kts` de Android y con sus valores, **en las dos
ediciones**:

| Constante | De fábrica | Qué hace |
|---|---|---|
| `TODO_GRATIS` | `true` | Nada se cierra por plan, licencia, Pro ni prueba (`pindesk_cuenta::todo_abierto`: la completa siempre; la restringida, con esto). Sin hoja «Función Pro» ni «Qué incluye Pro». |
| `CUENTA_OBLIGATORIA` | `false` | No se pide entrar al abrir: PinDesk arranca directo y, recién instalada, con el chat «Ejemplos». Entrar es opcional: Ajustes › Cuenta › «Iniciar sesión» (Google o código por correo, «Ahora no» para volver). |

- **Para la restringida cambia** lo que era de pago: con `TODO_GRATIS = true` ya no mira el catálogo firmado ni la
  licencia (todo se ve y se puede usar, como la completa). Lo que de verdad hace el servidor (el asistente con su cupo,
  la voz en la nube) sigue pidiendo servidor y sesión. Para volver a cobrar: `TODO_GRATIS = false` (y, si se quiere,
  `CUENTA_OBLIGATORIA = true`, que devuelve lo de abajo tal cual).
- **Si el servidor no contesta** (`GET /salud` al pulsar Google): «El servidor no está disponible ahora. Puedes seguir
  usando PinDesk sin cuenta.» y el navegador de Google no se abre.
- **Avisos del servidor más ricos**: formato, imagen `https://` y botón (`pindesk_licencia::avisos`). En el PC los
  tres formatos son la notificación de Windows de siempre (una vez), con la imagen grande dentro (bajada de fondo a
  `avisos-imagenes`, 16 como mucho, 2 MB cada una; sin red, sin imagen) y el botón con su texto.

## Entrar con Google es obligatorio (9-nov-2026; apagado desde el 7-dic-2026)

Como Android 0.184.0 (`Cuenta.obligatoria = configurada`): **si y solo si la compilación trae cuentas**
(`SERVIDOR_PINDESK`, `FIRMA_PUBLICA` y `GOOGLE_CLIENTE_ESCRITORIO`; `pindesk_cuenta::cuenta_obligatoria`), en **las dos
ediciones** (Android no mira la edición). Sin esas variables no se pide nada, como siempre.

- **Sin haber entrado**, al arrancar (`hoja_pro::entrar_al_arrancar`, en `main.rs` antes de la bandeja, los atajos, el
  chat y los pedidos): solo la ventana «Entra con tu cuenta de Google», con **Entrar con Google** y **Salir de
  PinDesk** (cerrarla es salir). No hay bandeja ni atajos; lo que mande otra copia mientras (un pedido de Flow, un
  enlace `pindesk:`, la Jump List) se pierde. Flow enseña un solo resultado: «Entra en PinDesk con tu cuenta de
  Google», que abre PinDesk.
- **Con la sesión guardada** no hace falta red: sin ella se sigue con la licencia firmada hasta su `vence` (7 días) y
  después con lo gratis, como Android.
- **Salir de la cuenta** (Ajustes → Cuenta) o que el servidor diga que la sesión ya no vale: vuelve la ventana de
  entrar. Mientras falte entrar, el bucle de `main.rs` no hace nada salvo **Salir**: ni atajos, ni gestos, ni
  pedidos; el menú de la bandeja solo trae «Salir» y cada intento vuelve a sacar la ventana. Lo que ya estaba abierto
  (el chat, los Ajustes) se queda.
- **Para desarrollar**: en una compilación de depuración, `PINDESK_SIN_CUENTA=1` la quita (en `--release`, no).
  `PINDESK_INSTANCIA` (la instancia de prueba) tampoco la pide.

## Cómo decide la app

`pindesk_cuenta::ve(id)` y `pindesk_cuenta::puede(id)`, con las reglas de `Disponible.kt` (en
`crates/pindesk-licencia/src/disponible.rs`, portable y con pruebas):

| Estado en el catálogo | En la restringida |
|---|---|
| **oculta** | No se ve en absoluto: no sale en la bandeja, su atajo no se registra, no se hace si llega por otro camino y **nada suyo arranca de fondo**. |
| **gratis** | Para todos. |
| **pro** | Con la licencia Pro o la prueba al día (o regalada a esa persona). Sin ella se ve, y al pulsarla se abre la hoja **«Función Pro»**. |

- **Sin servidor** (una compilación sin `SERVIDOR_PINDESK` y `FIRMA_PUBLICA`), o hasta que llega el primer catálogo:
  el **de fábrica**, el mismo que Android 0.184.0 y la revisión 3 de `catalogo-inicial.mjs`: `visores` (para ver),
  `tareas` y `cuenta` gratis; lo demás oculto (también `asistente`, `pines` y `flow`). Nada se rompe.
- Lo que no está en el catálogo, oculto (también los ids nuevos de Windows hasta que el dueño los añada en el panel).
- El último catálogo y la última licencia **con firma buena** se guardan: sin red se sigue con ellos (la licencia,
  hasta su `vence`). Al leerlos de disco se vuelven a comprobar: tocar el fichero no da Pro.
- **Nunca se borra nada del usuario.** Una función oculta o de Pro solo deja de ofrecerse; lo hecho con ella sigue en
  su disco (una grabación cortada, por ejemplo, se queda sin tocar hasta que Grabar vuelva).
- Los cambios del catálogo valen al momento para las puertas; la bandeja, los atajos y lo de fondo, desde el
  siguiente arranque (como Android: «llega a las apps la próxima vez que se abren»).

### La hoja «Función Pro»

`apps/pindesk/src/hoja_pro.rs`, como `CuentaActivity.abrirParaPro` de Android: el nombre de la función y, sin cuenta,
«Entra con Google: las cuentas nuevas tienen 30 días de Pro»; con cuenta, que la prueba terminó (lo suyo sigue siendo
suyo). Botones: **Cómo tener Pro** (solo si la compilación trae `PAGINA_PRO`), **Entrar con Google** o **Ya pagué:
actualizar**, y **Cerrar**. Cada puerta llama a `crate::hoja_pro::exigir(ids::…)`.

### Ajustes → Cuenta

`apps/pindesk/src/ajustes_cuenta.rs`: quién entró (y salir), el plan (Gratis, Prueba de Pro con los días que quedan,
Pro hasta cuándo) con «Actualizar», el **cupo del asistente de hoy** («te quedan 12 de 15 preguntas»), «Cómo tener
Pro», **Qué incluye Pro** (lo que el catálogo tiene como Pro, con su aviso) y **Actualizaciones**. Se pide lo nuevo
al servidor al abrir la sección (como mucho una vez por minuto).

**Borrar mi cuenta** (Android `c78f78af`, lo exigen las tiendas, en las dos ediciones): dice qué se borra en el
servidor (la cuenta, la licencia, los cupos y lo subido a la comunidad; las compras se desvinculan) y qué se queda en
el PC (todo: solo se cierra la sesión), pide escribir la palabra (BORRAR) y llama a **`DELETE /v1/cuenta`** con la
sesión, como el móvil. Borrada, o un 401 (la sesión ya no valía), sale de la cuenta aquí. Sin la app:
`https://mairumax.me/pindesk-borrar-cuenta.html`. Y la **Política de privacidad**
(`https://mairumax.me/pindesk-privacidad.html`; en inglés aún no está publicada), como en Ajustes → Privacidad y en la ventana de entrar.

## Las funciones de Windows en el catálogo

Los ids son los de Android (`servidor/pindesk/src/catalogo-inicial.mjs`, `cuenta/Disponible.kt`). La lista está en
`crates/pindesk-licencia/src/funciones.rs`; lo que es cada cosa de Windows, en
`apps/pindesk/src/funciones_del_catalogo.rs` y `funcion_del_menu` de `main.rs`.

| Id | En Windows | Puertas (se ve / se puede usar) | De fondo (no arranca si está oculta) |
|---|---|---|---|
| `visores` | Abrir un documento (PDF, Office, planos, 3D); y Lectura Veloz («⚡ Lectura veloz» del mensaje, de la nota y de lo elegido en los lectores, `integraciones::lectura_veloz`) | Bandeja «Abrir documento» | — |
| `asistente` | El Asistente y lo que lo usa (también «Enviar a PixAgent»: menú del mensaje, barra de la captura y bandeja, `integraciones::pixagent`; la llamada con IA, `llamada_con_ia`; y «Agente en todas las pantallas», el comando `agente` y su barra, `agente_global`) | `asistente/nube.rs::motor` (el único que crea el motor: chat, Flow, automatizaciones, cola) y `critico`; al enviar en el chat | Retomar lo cortado, el motor de automatizaciones y la cola de encargos |
| `tareas` | Las tareas | Bandeja «Tareas» | Los recordatorios (con `chats`) |
| `pines` | Recortar y fijar (Pinear, en vivo, del portapapeles, de la selección), ocultar/restaurar pines, paso de clics, ventana encima («Cerrar todos los pines» no: cerrar siempre está) | Atajos, bandeja, gestos Alt + derecho y Alt + central | — |
| `capturas` | Capturar (región, copiar, con scroll, anotar, la última, con retardo, regiones guardadas), GIF, cuentagotas, copiar texto (OCR), anotar la pantalla, la galería | Atajos, bandeja, gesto Alt + izquierdo | El aviso de las capturas que caducan |
| `chats` | La ventana de chats y proyectos | Comando y bandeja «Chat» | Los recordatorios (con `tareas`) |
| `lecciones` | Lecciones y timeline, lección nueva | Bandeja | — |
| `lienzo` | Las figuras | Bandeja «Figuras» | — |
| `horario` | El horario y grabar para la próxima clase | Bandeja | Vigilar el horario y el calendario de Google |
| `sincronizar` | Sincronizar con el móvil y la nube, recibir del móvil | Comando y bandeja; guardar/probar la nube (`nube_ui.rs`), pasar un chat a la nube (`compartidos_ui.rs`); los hilos de `sincronizar/nube.rs` esperan | La presencia (mDNS), la nube y la sincronización automática |
| `grabar` | Grabar clase o reunión | Comando y `grabar_clase.rs::lanzar` | Recuperar una grabación cortada (se queda en su carpeta) |
| `jev` | Jev / TypeSafe: la urgencia de las tareas, la de en vivo, lo importante de una clase | `jev.rs::para`, `jev/en_vivo.rs` (sin avisos: como sin Jev) | — |
| `comentarios` | Poner un comentario avanzado (los que hay se ven y se abren) | `comentarios.rs` | — |
| `exportar` | La página HTML interactiva (`web`, `web-imagen`) | `compartir/ventana.rs::pulsar` | — |
| `flow` | PinDesk en Flow Launcher (`p …`, el plugin `pindesk-lanzador`) | Lo que pide el plugin (`"origen": "flow"` en cada pedido, `puerta_de_flow::frenar`: oculta, un globo; Pro sin Pro, la hoja); lo que enseña al buscar (`<raiz>/cache/flow-puerta.json`, que escribe la app y lee `pindesk-lanzador/src/puerta.rs`: un solo resultado que lo dice) | Pegar una imagen en Flow con Ctrl+V (`pegar_en_flow`) |
| `asistente.documentos` | Excel, Word, PowerPoint y PDF de verdad del asistente, hechos en el servidor (`crear_documento`, 12-nov-2026) | Solo se ofrece la herramienta con sesión y la función abierta (`asistente::al_servidor::filtrar`); el servidor lo comprueba otra vez | — |
| `memoria.clases` | La memoria de las clases grabadas: resumen con minutos, apuntes en PDF y `preguntar_a_la_clase` (12-nov-2026) | El botón «Memoria de la clase» de «Estudiar la clase» y la herramienta, solo con sesión y la función abierta | — |
| `comunidad` | La galería de la comunidad: explorar, publicar y «Mis aportes» | `comunidad.rs::abrir` (el mosaico de Funciones; solo con servidor) | — |
| **`planos.cad`** *(solo Windows)* | Abrir y editar planos CAD | `plano_cad.rs::lanzar` | — |
| **`plantillas.ia`** *(solo Windows)* | La IA de PinDesk Plantillas (sin IA, Plantillas es de todos) | `apps/pindesk-plantillas/src/app.rs::lanzar_ia` (oculta: como sin clave) | — |
| **`grupos.ventanas`** *(solo Windows)* | Los grupos de ventanas | Bandeja | — |
| `cuenta` | Ajustes → Cuenta | (siempre se ve en Windows) | — |
| `riel.marcador`, `riel.lapiz`, `riel.marco`, `marcas.texto`, `escaner`, `musica`, `anki`, `planos.medir`, `widgets` | Sin puerta en Windows todavía | — | — |

Sin id (siempre están): Ajustes, Salir, Buscar, silenciar los atajos y el editor.

## Cómo está hecho

```
 PinDesk (Windows)                                        servidor/pindesk (Node 22, la VPS)
 ┌─────────────────────────────────────┐   id_token    ┌──────────────────────────────────────┐
 │ Entrar con Google (PKCE, navegador, │ ────────────▶ │ POST /v1/entrar → sesión, cuenta,    │
 │ 127.0.0.1:<puerto>)  pindesk-cuenta │               │   licencia y catálogo (firmados)     │
 │ WinHTTP · DPAPI · build.rs (edición)│ ◀──────────── │ GET  /v1/estado (Bearer) + cupo      │
 │                                     │               │ GET  /v1/catalogo · GET /v1/version  │
 │ pindesk-licencia (portable):        │               │ POST /v1/messages (Bearer) → Claude  │
 │  firma ECDSA P-256 · Disponible     │               │ /admin (panel: Yape, +1 mes / +1 año)│
 └─────────────────────────────────────┘               └──────────────────────────────────────┘
```

- `crates/pindesk-licencia` (portable, en la lista del núcleo de `ci.yml`): `firma` (comprobar), `funciones` (ids y
  catálogo de fábrica), `documentos` (catálogo, licencia, cuenta, cupo, respuestas), `disponible` (edición, `ve`,
  `puede`), `version` (la versión para Windows y el `.cmd` que la instala), `guardado` (cifrado con la `Boveda`).
- `crates/pindesk-cuenta` (Windows): `config` (lo de la compilación), `red` (Google y el servidor), `actualizacion`,
  y el estado global (`ve`, `puede`, `ficha`, `entrar`, `actualizar`, `vigilar`, `salir`,
  `asistente_por_el_servidor`). Lo usan PinDesk y PinDesk Plantillas.

### Las firmas

Lo de `servidor/pindesk/src/firma.mjs`, igual que `Firmado.kt`: un documento es
`{"datos": "<JSON en base64url>", "firma": "<firma DER en base64url>", "clave": "<id>"}`; se firman **los bytes del
texto de `datos`** con ECDSA P-256 y SHA-256. La app lleva la clave pública (SPKI DER en base64, `FIRMA_PUBLICA`) y
comprueba con el crate `p256` (MIT o Apache-2.0, ya estaba en el workspace por `pindesk-sincro`; `deny.toml` no
cambia). Las firmas de «s alta» que da Node también valen (Java también las acepta).

**Rust y Node comprueban igual, probado**: `crates/pindesk-licencia/pruebas/servidor.json` lo hace
`herramientas/vectores-firma.mjs` arrancando el servidor de verdad con un Google de mentira (catálogo con una función
Pro y otra programada, entrar con la prueba de 30 días, `/v1/estado` con el cupo, una versión con su parte de Windows,
32 firmas seguidas y cuatro documentos tocados que no deben valer). `src/pruebas_del_servidor.rs` los comprueba. Para
rehacerlas (si cambia el servidor):

```sh
node herramientas/vectores-firma.mjs <repositorio de Android>/servidor/pindesk > crates/pindesk-licencia/pruebas/servidor.json
cargo test -p pindesk-licencia
```

### Lo que se guarda en el PC

| Fichero | Qué |
|---|---|
| `%LOCALAPPDATA%\PinDesk\claves\cuenta.cifrado` | La sesión, la cuenta, el último catálogo y la última licencia firmados, el cupo y cuándo contestó el servidor. Cifrado con DPAPI del usuario, como las claves de la IA. |

Salir de la cuenta quita la sesión, la cuenta, la licencia y el cupo (el catálogo se queda: es el de todos). El
`cuenta.cifrado` del Worker de antes se lee como una sesión vieja: el servidor la rechaza al primer `/v1/estado` y se
quita sin tocar nada más. El `dispositivo.id` de entonces ya no se usa (no se borra). PinDesk Plantillas lee el mismo
fichero: entrar en PinDesk vale para las dos.

## Entrar con Google en Windows

La app de escritorio no puede usar el selector de cuentas de Android: abre el **navegador del sistema** con OAuth 2.0
para apps instaladas (PKCE y la vuelta a `http://127.0.0.1:<puerto al azar>`, lo de `pindesk_ia::conexiones::oauth`),
con los alcances `openid email profile`. Google da un `id_token` cuyo **`aud` es el ID de cliente de escritorio**, y
eso es lo que se manda a `POST /v1/entrar`. El servidor solo lo acepta si ese ID está en **`GOOGLE_CLIENT_IDS`**
(`/etc/pindesk/config.env`, separados por comas; `config.env.ejemplo` ya lo dice: «el web que usa Android; el de
escritorio de Windows»). Si falta, entrar dice que el servidor no aceptó la cuenta de Google, con el código
(`token_no_valido`); un cliente de escritorio sin registrar o de otro proyecto (`invalid_client`,
`redirect_uri_mismatch`), que falta registrarlo en Google Cloud; y un permiso que no se dio o un navegador que se
cerró, que se cortó (`pindesk_licencia::fallo_de_google`, Android `FalloDeGoogle`).

## El asistente por el servidor

Como en Android (`ClavesDeLaNube.leer`): con **clave propia** guardada en Ajustes → Asistente, se usa esa. **Sin
ella y con la cuenta**, Claude va por el servidor (`MotorNube::por_el_servidor` en `pindesk-ia`: `POST
<servidor>/v1/messages` con `Authorization: Bearer <sesión>`; el servidor pone su clave, el modelo de su lista, el
tope de la respuesta y cuenta el cupo). La tarjeta del chat ya no pide clave entonces. Los avisos del servidor
(`cupo_de_hoy_agotado`, `asistente_no_disponible`, `sin_sesion`, `sin_clave_de_claude`) se dicen en palabras y no se
reintentan. El crítico de respaldo y el jefe siguen solo con clave propia (no gastan cupo). El cupo se ve en Ajustes →
Cuenta.

## Actualizarse sola (como Telegram)

`crates/pindesk-cuenta/src/actualizacion.rs`, lo de `Actualizar.kt`: al arrancar y cada 6 horas se mira
`/v1/version` (firmada); si el servidor no dice nada (o no hay servidor), las releases de GitHub de la edición
(`PINDESK-` para la restringida, ver [ramas.md](ramas.md)); si hay una más nueva, una notificación de Windows y su
fila en Ajustes → Cuenta. Al pulsar
**Actualizar**: se baja el ZIP con su avance, se comprueba que su **SHA-256** es el de la firma (si no, se borra y no
se instala nada), se pide a PinDesk que salga (guarda lo suyo) y un `.cmd` aparte espera a que se cierre,
descomprime el ZIP y ejecuta su **`Instalar.cmd`** (el de siempre: copia a `%LOCALAPPDATA%\Programs\PinDesk` y la
abre). Desde 0.24, si la release trae el instalador (`PinDesk-Windows-x64-Setup.exe`, o una `url` del servidor que
acaba en `.exe`), se baja ese, se comprueba igual y se ejecuta con `/S` ([distribucion.md](distribucion.md)); en el
panel conviene seguir poniendo el ZIP mientras queden apps de antes de 0.24, que solo saben instalar un ZIP. Desde una copia que no está instalada ahí (portable, desarrollo) se abre la descarga en el navegador.

**Si el servidor trae la parte de Windows, manda él** (aunque no sea más nueva: entonces no hay versión y GitHub no
se mira, `version::con_windows`); solo si no dice nada de Windows (o no contesta) se miran las releases.

**La parte de Windows de la versión**: Android lee `versionCode`, `url` y `sha256` de arriba; Windows lee un campo
propio que Android ignora:

```json
{"tipo": "version", "versionCode": 300, "versionName": "1.0.0", "url": "https://…/PixPin.apk", "sha256": "…",
 "windows": {"version": "0.2.0", "url": "https://github.com/1xmanMAX/PINDESK-/releases/download/v0.2.0/PinDesk-Windows-x64.zip",
             "sha256": "<64 hex>", "tamano": 52000000, "notas": "…", "minimo": "0.1.0"}}
```

`version` se compara con la de `[workspace.package]` de `Cargo.toml`; `minimo` hace la actualización obligatoria; la
`url` tiene que ser `https://`. **El panel ya lo guarda** (panel → Versión → «Windows: publicar una versión»,
`versionDeWindows` de `servidor.mjs`), sin pisar la de Android y al revés. Las muestras de `servidor.json` ya traen una versión con
esta forma, firmada por el servidor de verdad. `entrega.yml` escribe en el resumen del trabajo la `url`, el `sha256` y
el `tamano` listos para pegarlos.

**En la Microsoft Store no**: `pindesk_cuenta::ACTUALIZARSE_SOLA` (`config.rs`) es `true` en `main`; la rama
`microsoft-store` lo pondrá a `false` cuando se junte (la tienda actualiza ella).

## Las variables de compilación

En GitHub: *Settings → Secrets and variables → Actions → **Variables*** (no son secretos). Los mismos nombres que
Android para lo compartido; `entrega.yml` las pasa a `cargo build`. Para compilar en el PC, las mismas como variables
de entorno.

| Variable | Qué |
|---|---|
| `SERVIDOR_PINDESK` | `https://api.mairumax.me` (la misma de Android). |
| `FIRMA_PUBLICA` | La clave pública que enseñó `instalar.sh` (`node src/claves.mjs`). La misma de Android (la nueva, si se rotaron). Basta el base64; con las líneas PEM también vale. |
| `GOOGLE_CLIENTE_ESCRITORIO` | El ID de cliente OAuth de tipo **App de escritorio**. |
| `GOOGLE_SECRETO_ESCRITORIO` | Su «secreto» (en una app de escritorio Google no lo trata como secreto: va en el programa). |
| `PAGINA_PRO` | Opcional: la página de «Cómo tener Pro» (precios, cómo pagar por Yape). Sin ella el botón no sale. |

Sin `SERVIDOR_PINDESK` y `FIRMA_PUBLICA` la app va sola con el catálogo de fábrica; sin las de Google no se puede
entrar (y entonces tampoco se pide: el resto funciona). **Con las tres, entrar es obligatorio** (arriba). Se quitaron `PINDESK_LICENCIAS_URL`, `PINDESK_GOOGLE_CLIENTE`, `PINDESK_GOOGLE_SECRETO` y
`PINDESK_LICENCIA_CLAVE_PUBLICA`.

## Lo que tiene que hacer el dueño (una vez)

**La lista al día, con el servidor ya instalado, está en [servidor-windows.md](servidor-windows.md).** Lo de abajo es
la de antes (7-nov), por si hay que montar el servidor de cero.

Nada de esto lo hizo el agente: no se creó ninguna cuenta ni se tocó el servidor.

1. **El servidor**: instalarlo en la VPS como dice su README (`instalar.sh` o `instalar-nginx.sh`). Es el mismo de
   Android: si ya está, no hay que hacer otro.
2. **Google**, en [console.cloud.google.com](https://console.cloud.google.com) (el mismo proyecto del ID web de
   Android) → *APIs y servicios → Credenciales → Crear credenciales → ID de cliente de OAuth* → tipo **App de
   escritorio** («PinDesk Windows»). La pantalla de consentimiento tiene que estar publicada («En producción») con los
   alcances `openid`, `email` y `profile`.
3. En la VPS, `/etc/pindesk/config.env`: añadir ese ID a **`GOOGLE_CLIENT_IDS`** junto al web
   (`GOOGLE_CLIENT_IDS=<id web>,<id escritorio>`) y `systemctl restart pindesk`.
4. **En el panel → Funciones**, añadir los ids de Windows que quiera ver en la restringida (si no, están ocultos):
   `planos.cad`, `plantillas.ia`, `grupos.ventanas`. Y decidir `capturas`, `chats`, `sincronizar`… (de fábrica están
   ocultos; en Windows, sin `capturas` solo queda recortar y fijar con `pines`). Mejor aún: añadirlos a
   `catalogo-inicial.mjs` del servidor.
5. ~~El cambio del panel para la versión de Windows~~: ya está en el servidor (panel → Versión → Windows).
6. **GitHub, este repositorio → Variables**: `SERVIDOR_PINDESK`, `FIRMA_PUBLICA`, `GOOGLE_CLIENTE_ESCRITORIO`,
   `GOOGLE_SECRETO_ESCRITORIO` y, si quiere, `PAGINA_PRO`. Borrar las cuatro `PINDESK_*` de las licencias de antes.
7. Si llegó a crear el Worker de Cloudflare, la base D1 o los webhooks de Lemon Squeezy y Mercado Pago del documento
   anterior: ya no se usan (borrarlos, o dejarlos hasta portar los pagos).
8. Crear la rama `restringida` (los comandos están en [ramas.md](ramas.md)) y publicar su entrega.

## Propuesta: los pagos con tarjeta, PayPal y Yape en `servidor/pindesk`

Hoy el servidor cobra a mano: Yape o transferencia y, en el panel, *+1 mes Pro* / *+1 año Pro* (con una nota). El
dueño quiere también **tarjetas de todo el mundo y PayPal**, además de Yape. Lo que hacía el Worker que se quitó, para
llevarlo a `servidor/pindesk` (Node sin dependencias: `crypto.createHmac`, `fetch` y el `Almacen` de JSON):

- **Un fichero por cobrador**, `src/pagos/<cobrador>.mjs`, con dos funciones: `crearCompra(cfg, usuario, plan)` (la
  dirección adonde mandar a pagar, con la referencia de la cuenta dentro) y `aviso(req, cuerpo)` (el webhook:
  comprobar su firma, confirmar y guardar). Uno nuevo (Culqi, Izipay) es otro fichero así.
- **La referencia**: `pd|<uid>|<plan>|<azar>` viaja con la compra (Lemon Squeezy: `checkout[custom][uid]`, vuelve en
  `meta.custom_data`; Mercado Pago: `external_reference`). Si no viene, el correo del pagador; si nadie entró aún con
  ese correo, la compra espera y se une al entrar.
- **Guardar una compra** = lo que hace hoy el panel: `proHasta = max(ahora, proHasta) + días del plan` (y una nota
  «pagó por Lemon Squeezy, pedido 123»). Repetir el mismo aviso no suma dos veces: cada aviso atendido se apunta en
  `pagos.json` por su id (Lemon Squeezy no numera sus avisos: el SHA-256 del cuerpo; Mercado Pago: recurso + estado).
- **Lemon Squeezy** (tarjetas internacionales y PayPal; es *merchant of record*: cobra, factura y paga los impuestos
  de cada país) → `POST /v1/pago/lemonsqueezy`. Cabecera `X-Signature` = HMAC-SHA256 (hex) del cuerpo tal cual con el
  *signing secret*, comparado en tiempo fijo. Eventos: `order_created` (pago único), `order_refunded`,
  `subscription_created`, `subscription_updated`, `subscription_cancelled` (vale hasta el final del periodo),
  `subscription_resumed`, `subscription_expired`, `subscription_paused`, `subscription_unpaused`,
  `subscription_payment_failed` (unos días de gracia), `subscription_payment_success`,
  `subscription_payment_recovered`, `subscription_payment_refunded`.
- **Mercado Pago** (Perú: **Yape** y tarjetas peruanas) → `POST /v1/pago/mercadopago`. Cabecera
  `x-signature: ts=…,v1=…` = HMAC-SHA256 (hex), con la clave secreta del webhook, de
  `id:<data.id>;request-id:<x-request-id>;ts:<ts>;`. Después se **lee el recurso en su API** con el Access Token
  (`/v1/payments/<id>`, `/preapproval/<id>`, `/authorized_payments/<id>`): manda lo que dice la API, no el aviso.
  Checkout Pro (pago único) admite Yape; la preaprobación es una suscripción con tarjeta.
- **Los planes y precios** en `config.env` (`PLANES` en JSON: `mensual` 30 días, `anual` 365; precio, la variante y
  el enlace de Lemon Squeezy, el monto en soles de Mercado Pago) y una ruta `GET /v1/planes`.
- **En la app**: «Cómo tener Pro» pasaría a abrir `https://<servidor>/v1/comprar?plan=…` con la sesión; al volver,
  «Ya pagué: actualizar» (que ya existe) trae la licencia nueva.
- **Las tiendas** (Google Play, Microsoft Store) exigen su propio cobro para lo digital: en esas ediciones no se
  enseña «Cómo tener Pro».

Los secretos (`LEMONSQUEEZY_SECRETO_WEBHOOK`, `MERCADOPAGO_TOKEN`, `MERCADOPAGO_SECRETO_WEBHOOK`) irían en
`/etc/pindesk/secretos.env`, como los demás del servidor.

## Desarrollar y probar

- `cargo test -p pindesk-licencia` (en Linux también: es del núcleo portable): las reglas, las firmas y las muestras
  del servidor.
- Para probar la restringida en el PC: `PINDESK_EDICION=restringida cargo run -p pindesk` (build.rs la lee) o cambiar
  `edicion.txt` sin subirlo.
- Las pruebas de la nube de `pindesk-ia` (`nube/pruebas.rs`, solo en Windows) prueban el asistente por el servidor
  con un servidor de mentira: la sesión en `Authorization: Bearer`, sin `x-api-key`, y el cupo agotado sin reintentar.

## Lo que queda

- Las ventanas (la hoja «Función Pro» y Ajustes → Cuenta) y actualizarse sola solo se compilaron para Windows desde
  Linux: falta probarlas de verdad, con el servidor, en un PC.
- Las secciones de Ajustes de lo oculto (Sincronizar, por ejemplo) siguen saliendo (solo son ajustes: nada arranca), y
  los pedidos de fuera (`pindesk:` o la Jump List) a una ventana oculta todavía se atienden (los de Flow ya miran
  `flow`).
- La cuenta obligatoria y la puerta de Flow solo se compilaron para Windows desde Linux: falta probarlas en un PC
  ([servidor-windows.md](servidor-windows.md), «Cómo probarlo»). PinDesk Plantillas no pide cuenta.
- Las funciones quitadas por cuenta (`quitadas` de la licencia, Android 0.192.0) todavía no se leen en Windows.
- Los pagos de arriba, en el repositorio de Android.
