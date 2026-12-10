# El servidor de PinDesk en Windows: lo que tiene que hacer el dueño (9-nov-2026)

Windows usa **el mismo servidor y las mismas cuentas que Android**: **https://api.mairumax.me**
(`servidor/pindesk` del repositorio de Android; dónde quedó, en su `docs/servidor-lo-que-falta.md`).

> **11-nov-2026:** la dirección vieja `pindesk.66-70-198-135.nip.io` ya no es PinDesk (lleva a otra app de la
> VPS y su certificado no vale). Una compilación con esa dirección no puede entrar: `SERVIDOR_PINDESK` tiene que ser
> `https://api.mairumax.me` en las variables de GitHub de los dos repositorios. Esta lista es
**solo lo que añade Windows**. Cómo decide la app, en [licencias.md](licencias.md); las ramas, en [ramas.md](ramas.md).

Desde esta versión de Windows, **entrar es obligatorio** cuando la compilación trae cuentas (`SERVIDOR_PINDESK` y
`FIRMA_PUBLICA`), en las dos ediciones (completa y restringida), igual que Android 0.184.0: sin haber entrado,
PinDesk solo enseña «Entrar con Google» (si la compilación trae `GOOGLE_CLIENTE_ESCRITORIO`), «Entrar con correo»
(siempre: un código de 6 cifras que manda el servidor) y «Salir de PinDesk». Una vez dentro funciona sin red con la licencia firmada (7 días; pasado
eso, con lo gratis hasta que vuelva la red). Sin estas variables, la app no pide cuenta y va como siempre.

> **Nunca pegues claves en un chat** (la del panel, Google Authenticator, Anthropic, el secreto de Google, tokens de
> GitHub). Las variables de abajo se escriben directamente en GitHub o en la VPS.

## 1. Google Cloud: el cliente de escritorio

En [console.cloud.google.com](https://console.cloud.google.com), **el mismo proyecto** del ID web de Android:

1. *APIs y servicios → Pantalla de consentimiento de OAuth*: tiene que estar **publicada** («En producción»), con los
   alcances `openid`, `email` y `profile`. Si está «En pruebas», solo entran las cuentas de la lista de prueba.
2. *APIs y servicios → Credenciales → Crear credenciales → ID de cliente de OAuth*:
   - Tipo de aplicación: **App de escritorio**.
   - Nombre: **PinDesk Windows**.
3. Google enseña el **ID de cliente** (`…apps.googleusercontent.com`) y el **secreto de cliente**. Se apuntan para
   los pasos 2 y 3 (en una app de escritorio Google no trata el secreto como secreto: va dentro del programa, pero no
   hace falta pegarlo en ningún chat).

## 2. La VPS: aceptar el ID de escritorio

Como root en la VPS (`ssh ubuntu@66.70.198.135`, luego `sudo -i`):

```sh
nano /etc/pindesk/config.env
#   GOOGLE_CLIENT_IDS=<ID web de Android>,<ID de escritorio de Windows>
#   (separados por una coma, sin espacios)
systemctl restart pindesk
curl -s https://api.mairumax.me/salud     # → {"ok":true}
```

Sin el ID de escritorio en `GOOGLE_CLIENT_IDS`, entrar desde Windows dice «No se pudo: token_no_valido».

## 3. GitHub: las variables de la compilación

En **GitHub → PIXPIN_PRO_WINDOWS → Settings → Secrets and variables → Actions**.

**Pestaña *Variables*** (no son secretos; `entrega.yml` las pasa a `cargo build` en las dos ediciones):

| Variable | Valor |
|---|---|
| `SERVIDOR_PINDESK` | `https://api.mairumax.me` |
| `FIRMA_PUBLICA` | La **misma clave pública que Android**: la **nueva**, la que enseñó `claves.mjs` al rotar las claves del panel (paso 1 de `servidor-lo-que-falta.md`). Solo el texto en base64 (si se pega con `-----BEGIN PUBLIC KEY-----`, también vale). |
| `GOOGLE_CLIENTE_ESCRITORIO` | El ID de cliente del paso 1. |
| `GOOGLE_SECRETO_ESCRITORIO` | El secreto de cliente del paso 1. |
| `PAGINA_PRO` | Opcional: la página de «Cómo tener Pro» (`https://…`, precios y cómo pagar por Yape). Sin ella el botón no sale. |

**Pestaña *Secrets*** → *New repository secret*:

| Secreto | Qué |
|---|---|
| `TOKEN_PINDESK` | El mismo token que en Android: *fine-grained*, solo el repositorio `1xmanMAX/PINDESK-`, *Contents: Read and write*. Con él, la entrega de la restringida se publica en `PINDESK-` como `windows-v<versión>` ([distribucion.md](distribucion.md)). |

Si quedan las variables viejas `PINDESK_LICENCIAS_URL`, `PINDESK_GOOGLE_CLIENTE`, `PINDESK_GOOGLE_SECRETO` o
`PINDESK_LICENCIA_CLAVE_PUBLICA`, se pueden borrar: ya no se usan.

**Importante: si cambia `FIRMA_PUBLICA`** (otra rotación de claves), hay que volver a compilar y publicar: las
copias con la clave vieja dejan de aceptar el catálogo y la licencia nuevos (siguen con lo último bueno guardado y,
pasados 7 días, con lo gratis).

## 4. El panel → Funciones: lo que controla cada id en Windows

En **https://api.mairumax.me/admin → Funciones**. Un servidor ya instalado guarda el catálogo que tenía:
al actualizarlo con la revisión 3 de `catalogo-inicial.mjs`, los ids nuevos (`flow`, `planos.cad`, `plantillas.ia`,
`grupos.ventanas`) **se añaden solos** como «oculta», pero **`asistente` y `pines` hay que ponerlos en «oculta» a
mano** si se quiere lo mismo que el catálogo de fábrica de las apps (visores, tareas y cuenta gratis; lo demás oculto).

El catálogo solo manda en la **edición restringida** (rama `restringida`); en la completa todo está abierto.

| Id | Qué abre en Windows |
|---|---|
| `visores` | Abrir documentos (PDF, Office, planos, 3D) y Lectura Veloz. |
| `tareas` | Las tareas (y sus recordatorios, con `chats`). |
| `cuenta` | Ajustes → Cuenta (en Windows se ve siempre). |
| `asistente` | El Asistente con IA, «Enviar a PixAgent», las automatizaciones y la cola de encargos. |
| `pines` | Recortar y fijar (Pinear, en vivo, del portapapeles…), y los gestos Alt + derecho / Alt + central. |
| `capturas` | Capturar, GIF, cuentagotas, copiar texto (OCR), anotar la pantalla, la galería, Alt + izquierdo. |
| `chats` | La ventana de chats y proyectos. |
| `lecciones` | Lecciones y timeline. |
| `lienzo` | Las figuras. |
| `horario` | El horario y grabar para la próxima clase. |
| `sincronizar` | Sincronizar con el móvil y la nube. |
| `grabar` | Grabar clase o reunión. |
| `jev` | Jev / TypeSafe (la urgencia de las tareas, lo importante de una clase). |
| `comentarios` | Los comentarios avanzados. |
| `exportar` | La página HTML interactiva. |
| `flow` | **PinDesk en Flow Launcher** (`p …`): lo que el plugin enseña al buscar y lo que pide a la app. Oculta: Flow enseña un solo resultado «PinDesk en Flow no está disponible»; de Pro sin Pro: la hoja «Función Pro». |
| **`planos.cad`** *(solo Windows)* | Abrir y editar planos CAD (DWG/DXF). |
| **`plantillas.ia`** *(solo Windows)* | La IA de PinDesk Plantillas (sin ella, Plantillas es de todos). |
| **`grupos.ventanas`** *(solo Windows)* | Los grupos de ventanas. |

La tabla completa, con cada puerta y lo que no arranca de fondo, está en
[licencias.md → Las funciones de Windows en el catálogo](licencias.md#las-funciones-de-windows-en-el-catálogo).
Lo que no está en el catálogo, Windows lo trata como oculto.

## 5. Publicar una versión (y que se actualicen solas)

1. Actions → **Entrega** → *Run workflow* → rama `restringida` (o `main` para la completa) → «Publicar».
2. El resumen del trabajo deja la versión, la `url`, el `sha256` y el tamaño.
3. Panel → **Versión → Windows: publicar una versión** → pegar esos datos (y «mínima» si es obligatoria).

Las apps miran `/v1/version` (firmada) al arrancar y cada 6 horas. Si el servidor trae una versión de Windows,
**manda el servidor**; si no dice nada de Windows, la restringida mira las releases `windows-v<versión>` de
`1xmanMAX/PINDESK-` (con la huella SHA-256 de GitHub). Siempre se comprueba la huella antes de instalar.

## 6. Cómo probarlo

Con un ZIP de la entrega **restringida** compilada con las variables de arriba:

1. **Primera vez, sin cuenta**: al abrir PinDesk sale solo «Entra con tu cuenta de Google» con **Entrar con Google** y
   **Salir de PinDesk**. No hay icono en la bandeja ni atajos; Flow (`p algo`) enseña «Entra en PinDesk con tu cuenta
   de Google». «Salir de PinDesk» la cierra sin abrir nada.
2. **Entrar**: se abre el navegador, se elige la cuenta, vuelve solo («¡Bienvenido! Tienes 30 días de Pro» si es
   nueva) y PinDesk arranca: el chat, la bandeja y los atajos.
3. **Lo oculto**: con el catálogo de fábrica (o el panel con asistente y pines ocultos), la bandeja solo trae lo de
   `visores` y `tareas`; los atajos de captura y pines no hacen nada; Flow enseña «PinDesk en Flow no está
   disponible».
4. **Lo de Pro**: en el panel pon, por ejemplo, `chats` en «pro». Con la prueba de 30 días se abre; con una cuenta sin
   Pro (panel → quitar la prueba), pulsarlo abre la hoja «Función Pro». «Qué incluye Pro» en Ajustes → Cuenta lo
   lista.
5. **Sin red**: desconecta el PC y reinicia PinDesk: abre sin pedir cuenta y con lo mismo. Pasados 7 días sin red
   (la licencia caduca), lo de Pro deja de abrirse y lo gratis sigue.
6. **Salir de la cuenta** (Ajustes → Cuenta → Salir): vuelve la ventana de entrar; mientras, la bandeja solo trae
   «Salir» y nada más se abre.
7. **La completa** (rama `main`) con las mismas variables: también pide entrar, y después todo está abierto.

Para desarrollar sin cuenta: una compilación de depuración (`cargo run -p pindesk`) con `PINDESK_SIN_CUENTA=1` no la
pide; sin las variables de arriba, tampoco.
