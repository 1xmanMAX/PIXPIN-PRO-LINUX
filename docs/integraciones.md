# Integraciones: pedirle cosas a PinDesk desde fuera (15-oct-2026)

Todo lo de aquí es **un adaptador fino** sobre los pedidos de siempre
(`docs/protocolo-pedidos.md`): la orden convierte lo que se le pide en un pedido v1 y lo manda
por `WM_COPYDATA` a la PinDesk que está abierta (y la abre si no lo está). Nada nuevo en
pantalla: lo que pasa se ve como con Flow Launcher, en el aviso de PinDesk.

| Puerta | Cómo | Dónde vive |
|---|---|---|
| Línea de órdenes | `pindesk <verbo> …`, `pindesk --pedido '<json>'` | `crates/pindesk-shell/src/orden.rs` (puro), `apps/pindesk/src/orden.rs` (el proceso) |
| Enlaces | `pindesk://tarea?texto=…`, `pindesk://atajo/…` (Android) | `orden::de_enlace`, `orden::seguridad`, `orden::firma` |
| Menú del Explorador y «Enviar a» | clic derecho → «Mostrar más opciones» → PinDesk ▸ | `herramientas/integraciones.ps1`, `pindesk_shell::juntar` |
| PowerShell | `Import-Module …\PinDesk.psm1` | `herramientas/PinDesk.psm1` |
| AutoHotkey | `#Include …\pindesk.ahk` | `herramientas/pindesk.ahk` |
| Stream Deck, accesos directos, Programador de tareas | la acción «Abrir» con un enlace o con `pindesk.exe <verbo>` | (nada que instalar) |
| Calculator PROMAX (la calculadora del autor) | `= 2x+3=7` en un chat, `p = …` en Flow Launcher, la herramienta `calcular` del asistente | `crates/pindesk-calculadora`, `crates/promax-core` (copiado); ver [§ 7](#7-calculator-promax) |

`herramientas/instalar.ps1` lo pone todo en cada instalación (HKCU, sin administrador), llamando a
`herramientas/integraciones.ps1 -Exe <instalado>`. Para quitarlo:
`powershell -ExecutionPolicy Bypass -File herramientas\integraciones.ps1 -Quitar`. Para ver lo que
haría sin tocar nada: `-SoloMostrar`. `instalar.ps1 -SinIntegraciones` no las pone.

## 1. La línea de órdenes

```text
pindesk <verbo> [argumentos] [--sin-arrancar]
pindesk --pedido '<json>'
pindesk --pedido-archivo <ruta|->        (- = la entrada estándar)
pindesk --url "pindesk://<verbo>?campo=valor"
pindesk ayuda
```

| Verbo (alias) | Uso | Pedido |
|---|---|---|
| `capturar` | `capturar` | `capturar` |
| `pinear` (`pin`) | `pinear <fichero>… \| --codigo <id> [--proyecto P]` | un `pinear` por fichero |
| `pinear-ultima` | | `pinear_ultima` |
| `archivo` | `archivo <id del mensaje> [--proyecto P]` | `pinear {codigo}` (el `atajo/archivo` de Android) |
| `chat` (`mensaje`) | `chat [texto] [fichero…] [--proyecto P]` | `chat` (png/jpg/bmp como fotos, el resto como adjuntos: la regla de `--al-chat`, `compartido::es_foto`); sin nada, abre ese chat |
| `mensajes` | | `abrir` Mensajes guardados |
| `proyectos` | | `ventana_principal` |
| `proyecto` | `proyecto <id\|nombre>` | `abrir {tipo:"proyecto"}` |
| `base` | `base <id> [--vista V]` | `abrir` del chat de esa base (`col<id>`), que se ve en la Mesa, en esa vista. Es el enlace de «Copiar enlace a la vista»: `pindesk://base/<id>?vista=<id>` |
| `tarea` (`task`, `todo`) | `tarea "<texto>" [--proyecto P] [--lista <id>] [--asignatura <nombre>]` | `anadir_tarea` (sin nada, al Inbox; con `--asignatura`, a la lista de esa asignatura del horario); sin texto, la ventana de tareas |
| `tareas` | `tareas [--asignatura <nombre>]` | `ventana {cual:"tareas"}`; con `--asignatura`, `abrir_lista` (la ventana en la lista de esa asignatura) |
| `capturas` (`galeria`) | | `ventana {cual:"galeria"}` |
| `nota` | `nota [texto] [imagen…] [--proyecto P]` | `nota_nueva` |
| `lienzo` | `lienzo [nombre] [--proyecto P]` | `lienzo_nuevo` |
| `lista` | `lista [titulo] [--proyecto P]` | `lista_nueva` («Tareas» si no se dice) |
| `leccion` | `leccion [texto] [imagen…]` | `leccion_nueva` |
| `lecciones` | `lecciones [buscar]` | `lecciones` |
| `grabar` (`voz`) | `grabar [nombre]` | `grabar` («Nota de voz» si no se dice) |
| `soltar` | `soltar [--proyecto P]` | `soltar` |
| `sincronizar` (`sync`) | `sincronizar [todos\|<aparato>]` | sin nada, `ventana {cual:"sincronizar"}`; con aparato, `sincronizar` |
| `al-movil` (`movil`) | `al-movil <fichero>… [--aparato <id>]` | `enviar_al_movil` (a `todos` si no se dice) |
| `ocr` (`texto`) | `ocr <imagen>… [--copiar]` | **ninguno**: lee el texto aquí mismo y lo escribe en la salida (sin PinDesk abierta) |
| `copiar-texto` | `copiar-texto <imagen>…` | `ocr {ruta, rutas}` (el de la extensión del navegador): PinDesk lo lee, lo copia y lo dice en su globo |
| `leer` (`leer-en-voz`) | `leer "<texto>" [--titulo T]` | `leer_en_voz` (el de la extensión del navegador) |
| `asistente` (`ia`, `preguntar`) | `asistente ["pedido"] [fichero…] [--proyecto P]` | `asistente`; con ficheros y sin pedido, pregunta en una caja qué hacer con ellos |
| `abrir` (`open`) | `abrir <fichero>… [--pagina N] [--buscar T]` | `abrir {tipo:"fichero"}` |
| `ventana` | `ventana tareas\|galeria\|lecciones\|sincronizar` | `ventana` |
| `pedido` | `pedido '<json>'` | tal cual |
| `ayuda` (`help`, `--help`, `/?`) | | la ayuda |

- `--proyecto` acepta el **id o el nombre** (sin mirar mayúsculas; «Mensajes guardados» o
  «guardados» es ese chat). El nombre lo cambia por su id la orden, leyendo
  `proyectos/indice.json`; uno que no existe se manda tal cual y PinDesk lo dice.
- Las rutas relativas son de la carpeta donde se escribe la orden.
- Una orden que no conoce una `--opción` no se adivina: sale con 3 y lo dice.
- `--sin-arrancar`: si PinDesk no está abierta, no la abre (sale con 4).
- Lo que no es una orden (una ruta de «Abrir con», `--atajo` de la Jump List) sigue el arranque de
  siempre.

### Códigos de salida

| Código | Significa |
|---|---|
| 0 | Aceptado (en la cola de PinDesk), o la orden local (`ocr`, `ayuda`) salió bien |
| 1 | Fallo aquí mismo: un fichero que no está, una imagen que no lo es, un OCR que no leyó nada |
| 2 | PinDesk no entiende esa versión del protocolo |
| 3 | La orden, el enlace o el JSON no se entienden |
| 4 | PinDesk no está abierta y no se pudo abrir (o `--sin-arrancar`) |
| 5 | PinDesk no contestó (colgada) |
| 6 | Rechazado: un enlace que no puede pedir eso, o el usuario dijo que no al confirmar |

0, 2, 3 y 4 son los mismos de `pindesk-lanzador pedido`.

### La consola

`pindesk.exe` es una aplicación de ventanas (si no, cada doble clic abriría una ventana negra).
Por eso:

- **Con la salida redirigida** (`| Out-String`, `> fichero`, `Start-Process -Redirect…`, el
  módulo de PowerShell) escribe en ella en UTF-8, y el que llama espera y ve el código.
- **Escrito a mano en una consola**, se engancha a ella para escribir, pero la consola no le
  espera: el texto sale después del símbolo del sistema. En `cmd`, `start /wait pindesk ocr x.png`;
  en PowerShell, `pindesk ocr x.png | Out-String` (o `Get-PinDeskTexto`). `$LASTEXITCODE` solo
  vale si se espera.
- **Sin consola** (un enlace, el menú del Explorador, un Stream Deck), los fallos se dicen en un
  cuadro.
- `PINDESK_ORDEN_SIN_CUADROS=1`: ningún cuadro (scripts desatendidos): lo que se avisaría va a la
  salida de errores y lo que se preguntaría se contesta «no».
- `PINDESK_ORDEN_TIEMPO=1`: escribe cuánto tardó PinDesk en aceptar.

### Lo que tarda

El proceso de la orden no carga nada de la app: es lo primero de `main`, antes de los ajustes, el
registro a fichero, Direct2D, la GPU o el idioma (el catálogo de textos solo se lee si hay que
enseñar un cuadro). Lo que cuesta es arrancar el proceso: el exe importa estáticamente `d2d1`,
`d3d11`, `dwrite`, `dxgi`, `mfplat`… y Windows mapea esos DLL al cargarlo aunque no se llamen.

Medido (`apps/pindesk/tests/orden_de_punta_a_punta.rs`, `medir_el_tiempo_hasta_aceptado`,
compilación de depuración, 15 vueltas, de lanzar el proceso a que sale con «aceptado»):

| Orden | Mínimo | Mediana | Máximo |
|---|---|---|---|
| `pindesk capturar` → «aceptado» (proceso entero, contra la ventana de prueba) | 60 ms | 88 ms | 172 ms |
| `pindesk ayuda` (arrancar, escribir y salir) | | 107 ms | |
| `pindesk ocr captura.png` (una captura de 228 letras, OCR de Windows incluido) | | 284 ms | |

Con otras compilaciones corriendo a la vez en el equipo; en `release` es menos. Está por debajo
de los 0,5 s, así que no se ha tocado el enlazado (cargar `d2d1` y compañía en diferido,
`/DELAYLOAD`, ahorraría unos milisegundos más pero cambia el arranque de toda la app).

### Para otros programas en Rust

`pindesk_shell::mensajero::enviar_pedidos_o_arrancar(&[json], Some(exe))` manda pedidos a la
PinDesk que corre y, si no hay ninguna, abre `exe` y la espera (8 s); devuelve `Envio`, con
`codigo_de_salida()`. Con `None` no abre nada. Es la que usan la línea de órdenes, los enlaces y el
menú del Explorador, y la que deben usar el servidor MCP, el puente del navegador o los avisos con
botones si no son ya la propia app. `pindesk_shell::orden` arma los pedidos de los verbos y de los
enlaces (`de_argumentos`, `de_enlace`, `pedido`, `pedido_al_asistente`), dice cuánto se fía de un
enlace (`seguridad`) y firma los de la casa (`orden::firma::firmar`).

## 2. Los enlaces `pindesk://`

`pindesk://<verbo>/<trozos>?campo=valor&…` es **el mismo verbo** con sus campos con nombre:

```text
pindesk://capturar
pindesk://tarea?texto=llamar%20al%20ingeniero&proyecto=Obra
pindesk://proyecto/pr-1789412424738
pindesk://abrir?tipo=mensaje&proyecto=pr-1789412424738&codigo=m-12
pindesk://abrir?ruta=C:%5Cobra%5Cplano.pdf&pagina=12        (pregunta antes: es un fichero)
pindesk://pedido?json=%7B%22pindesk%22%3A1%2C%22accion%22%3A%22capturar%22%7D
```

- **Android**: `pindesk://atajo/<accion>/<id>?…` (`atajos/AtajoActivity.kt`; antes de PinDesk,
  `pixpin://atajo/…`) se entiende igual, así
  que un enlace sirve en los dos aparatos: `capturar`, `mensajes`, `proyectos`, `sincronizar` (la
  pantalla), `proyecto/<id>`, `archivo/<id>`, `grabar`, `tarea?texto=`, `tareas`, `capturas`,
  `soltar?proyecto=`, `chat?texto=&proyecto=`, `nota?texto=`, `lista?titulo=&proyecto=`,
  `leccion`, `lecciones`. `buscar?texto=` aún no tiene pedido en el PC (sale con 3).
- **Esquemas**: `pindesk://` es el de PinDesk y el que usan los enlaces que hace el PC
  (`orden::enlace`, los botones de los avisos: `notificacion::sena`). Los de antes de PinDesk,
  `pixpinmax://` (el del PC) y `pixpin://` (el de Android), **se siguen entendiendo** con el mismo
  traductor y la misma lista blanca. La app, al arrancar (`notificacion::registrar`), da de alta
  `pindesk://` y `pixpinmax://` (lo llevan avisos ya mostrados y enlaces guardados). `pixpin://`
  ya no se registra: lo usa también el **PixPin original de DepthPixel** si está instalado
  (`…\Programs\PixPin\PixPin.exe`); si lo tenía una versión vieja de PinDesk, se suelta.
  `pindesk:pedido?json=…` (sin barras) también vale (docs/formato-pindesk.md).
- Mayúsculas en el esquema o el verbo, `%20` o `+`, una barra final: da igual. Un campo repetido:
  vale el primero. Un `%` mal escrito o UTF-8 roto: 3. Más de 16 KB: 3.
- Los verbos `ocr`, `al-movil` y `ayuda` no se pueden pedir por enlace (6).

### La lista blanca

Un enlace lo puede lanzar cualquier página web (el navegador pregunta antes, pero pregunta
«¿abrir PinDesk?», no «¿borrar tu lista?»). Por eso se mira **el pedido ya armado** (también el de
`pedido?json=`), no el verbo:

| | Qué | Cómo |
|---|---|---|
| **Directa** | `abrir` (proyecto, mensaje, hoja, nota), `chat`, `nota_nueva`, `lienzo_nuevo`, `lista_nueva`, `anadir_tarea`, `abrir_lista`, `abrir_asignatura`, `ventana_principal`, `ventana`, `capturar`, `lecciones`, `leccion_nueva`, `soltar`, `pinear` de un mensaje del chat, `pinear_ultima`, `marcar_tarea`, `posponer`, `conservar_captura` (los botones de los avisos), `asistente` sin pedido (abre su chat) | Se hace sin preguntar |
| **Pregunta** | Todo lo que lleva una ruta del disco (`abrir` un fichero, `pinear` una ruta, imágenes…), `asistente` con un pedido (puede hacer cosas), `grabar` (el micrófono), `sincronizar` y `enviar_al_movil`, `automatizacion` (activar, apagar, correr, borrar), lo que borra o quita, y cualquier acción que no esté en la lista | Un cuadro por encima de todo con lo que se pide, por qué pregunta y «No» por defecto |
| **Nunca** | Una ruta que no es de una unidad de este equipo (`\\servidor\…`, `//…`, `\\?\…`, `file:`, relativa): Windows le daría las credenciales del usuario al servidor solo por mirarla. Crear una automatización | Un cuadro que dice que no se hizo nada (6) |

Una acción nueva del protocolo **pregunta** hasta que alguien la ponga a propósito en
`orden::SEGURAS` (lo comprueba `toda_accion_del_protocolo_tiene_su_seguridad`).

### Una sola lista blanca

Los avisos con botones (`notificacion`, rama flow-asistente) usan este mismo protocolo: sus botones (`marcar_tarea`, `posponer`, `conservar_captura` de una captura de la carpeta de capturas) están en `orden::SEGURAS`, `notificacion::permitido` y `pedido_de` llaman a `orden::seguridad` y `orden::de_enlace`, y `--atajo url` es un alias de `--url`.

### Los enlaces firmados (para los avisos con botones)

Los botones de los avisos de la propia app («Hecha», «+10 min», «Conservar») son enlaces, y
preguntar si de verdad quieres lo que acabas de pulsar en tu propio aviso sería absurdo. La app
los **firma**: `pindesk_shell::orden::firma::firmar(&url)` añade `&firma=<hex>`, un HMAC-SHA256 con
una clave de 32 bytes al azar de `%LOCALAPPDATA%\PinDesk\enlaces.clave` (se crea la primera
vez). Se firma la forma canónica (verbo, trozos y campos descodificados y en orden), así que
reescribir el enlace por el camino no lo invalida. Un enlace con una firma buena se hace sin
preguntar (salvo una ruta que no sea de este equipo, que nunca). Una firma inventada o de otra
clave no vale nada: el enlace pasa por la lista blanca como cualquiera.

```rust
let url = pindesk_shell::orden::enlace("pedido", &[("json", &pedido.to_string())]);
let url = pindesk_shell::orden::firma::firmar(&url)?;   // pindesk://pedido?json=…&firma=…
```

## 3. El menú del Explorador y «Enviar a»

`integraciones.ps1` pone, en `HKCU\Software\Classes\*\shell\PinDesk` (para todos los ficheros;
la clave de antes, `*\shell\PixPinMax`, la quita;
en Windows 11, bajo «Mostrar más opciones»):

```text
PinDesk ▸ Al chat               pindesk.exe --juntar chat "%1"
         Pinear                pindesk.exe --juntar pinear "%1"
         Copiar texto (OCR)    pindesk.exe --juntar copiar-texto "%1"   (solo imágenes: AppliesTo)
         Enviar al movil       pindesk.exe --juntar al-movil "%1"
         Preguntar al asistente pindesk.exe --juntar asistente "%1"
```

y los mismos cinco en «Enviar a» (`%APPDATA%\Microsoft\Windows\SendTo\PinDesk - ….lnk`, con el
verbo de argumento: ahí Windows pasa todos los ficheros en una sola llamada).

**Varios ficheros a la vez.** Un verbo del menú clásico no recibe todos los elegidos: el
Explorador lanza **una copia por fichero**. `--juntar` (`pindesk_shell::juntar`) hace que cada copia
apunte su ruta en `%TEMP%\pixpin-juntar\<verbo>` y pida un mutex con nombre; la primera espera
200 ms de silencio, se lleva todas y las demás se van sin hacer nada. Así tres capturas con
«Copiar texto (OCR)» dan un solo texto con las tres, «Al chat» un solo mensaje y «Preguntar al
asistente» una sola caja.

## 4. PowerShell

```powershell
Import-Module "$env:LOCALAPPDATA\Programs\PinDesk\PinDesk.psm1"

New-PinDeskTarea "llamar al ingeniero" -Proyecto Obra
'pan', 'leche' | New-PinDeskTarea                          # una tarea por línea
Get-Clipboard | New-PinDeskNota
Get-ChildItem .\fotos\*.jpg | Send-PinDeskChat -Texto 'Avance de obra' -Proyecto Obra
Get-PinDeskTexto .\factura.png -Copiar                       # OCR, sin abrir PinDesk
Import-Csv .\gastos.csv | Out-PinDesk -Tabla 'Gastos'        # una tabla del chat, abierta
Invoke-PinDeskAsistente 'resume mis tareas de hoy'
Open-PinDesk .\tesis.pdf -Pagina 12 -Buscar 'losa'
Send-PinDesk -Accion ventana -Campos @{ cual = 'galeria' }   # cualquier pedido
Send-PinDesk -Accion capturar -ComoJson                      # solo ver el JSON
```

Funciones: `Invoke-PinDesk` (la orden tal cual, esperando y con la salida), `Send-PinDesk`,
`New-PinDeskTarea`, `New-PinDeskNota`, `Send-PinDeskChat`, `Add-PinDeskPin`, `Open-PinDesk`,
`Get-PinDeskTexto`, `Invoke-PinDeskAsistente`, `Start-PinDeskCaptura`, `Send-PinDeskAlMovil`,
`Out-PinDesk`, `Open-PinDeskEnlace`, `Get-PinDeskExe`. Los pedidos van por la entrada estándar
(`--pedido-archivo -`): un texto con comillas, saltos de línea o acentos llega entero. El código
queda en `$LASTEXITCODE` y, si no es 0, además sale un error. El exe: `$env:PINDESK_EXE` (o el `$env:PIXPIN_EXE` de antes), el que
está junto al módulo o el instalado.

## 5. AutoHotkey (v2)

```autohotkey
#Include "C:\Users\<tu>\AppData\Local\Programs\PinDesk\pindesk.ahk"

^!t:: PinDeskTarea(InputBox("¿Qué hay que hacer?", "PinDesk").Value)
^!c:: PinDeskCapturar()
^!o:: MsgBox(PinDeskTexto("C:\capturas\factura.png"))
^!i:: PinDeskAsistente("resume mis tareas de hoy")
```

`PinDesk(args*)` corre cualquier orden y espera (devuelve el código); `PinDeskPedido(json)`,
`PinDeskEnlace(url)`, `PinDeskTarea`, `PinDeskNota`, `PinDeskChat`, `PinDeskAsistente`,
`PinDeskCapturar`, `PinDeskPinear`, `PinDeskPinearUltima`, `PinDeskGrabar`, `PinDeskAlMovil`,
`PinDeskAbrir(ruta, pagina)`, `PinDeskTexto(ruta)` (OCR por el portapapeles, que deja como estaba).
Cada argumento va entre comillas como lo lee Windows (`CommandLineToArgvW`).

## 6. Stream Deck, accesos directos y el Programador de tareas

Sin plugin:

- **Stream Deck → Sistema → «Sitio web»** con `pindesk://capturar`,
  `pindesk://grabar?nombre=Reunión`, `pindesk://tarea`, `pindesk://atajo/sincronizar`… (el
  Stream Deck lo abre como un enlace; desmarca «Acceder en segundo plano» si lo ofrece). Lo que
  pide confirmar (grabar, sincronizar ya) saca su cuadro.
- **Stream Deck → Sistema → «Abrir»** con
  `"%LOCALAPPDATA%\Programs\PinDesk\pindesk.exe" capturar` (o cualquier verbo): no pasa por la
  lista blanca, como cualquier orden.
- **Un acceso directo** (escritorio, barra de tareas, un teclado de macros): destino
  `…\pindesk.exe pinear-ultima`.
- **Programador de tareas**: acción «Iniciar un programa», `pindesk.exe` con argumentos
  `asistente "resume mis pendientes"`; con `--sin-arrancar` si no debe abrir PinDesk.

Un plugin propio (iconos que cambian, p. ej. «sincronizando») solo si se pide.

## 7. Calculator PROMAX

[Calculator PROMAX](https://github.com/1xmanMAX/calculator-PROMAX) (privado, MIT, del mismo autor) es una
calculadora científica y algebraica al estilo de la Casio ClassPad, con su propio motor de álgebra sin
dependencias, `promax-core`. PinDesk **lleva una copia del motor** (`crates/promax-core`, byte a byte; de
dónde sale y cómo se actualiza en su `PROCEDENCIA.md`) y lo usa a través de `crates/pindesk-calculadora`, que
pone lo de PinDesk alrededor. No hace falta tener la app instalada para nada de esto.

| Dónde | Cómo | Qué sale |
|---|---|---|
| Un chat (cualquiera, también el del asistente) | una nota que empieza por `=`: `= 2x+3=7`, `=1/3+1/6`, `= diff(x^3 sin(x), x)` | la nota con su resultado debajo: `= 2x+3=7` / `→ x = 2` |
| Flow Launcher | `p = 2x+3=7` o `p calc sqrt(8)` (también `calcular`, `calculadora`, `calculator`) | el resultado exacto y su decimal; Intro copia el que se elija; el texto de ayuda del subtítulo dice lo hecho |
| El asistente | la herramienta `calcular` (`{"expresion": "…", "angulos": "grados"}`) | las cuentas las hace el motor y el modelo las repite (regla del sistema y de la descripción) |

Lo común (`pindesk_calculadora::calcular`):

- **Exacto y su decimal**: `1/2 ≈ 0.5`, `2√2 ≈ 2.828427125`, `π`, `2^100` entero. Sintaxis y funciones: las de
  Calculator PROMAX (su `docs/FUNCIONES.md`): `solve`, `diff`, `integrate`, `limit`, `taylor`, `sum`, matrices
  (`det`, `inv`, `rref`, `eigvals`), estadística, combinatoria, complejos, bases.
- **Una ecuación sola se resuelve sola**: con una sola incógnita (o un sistema `{x+y=3, x-y=1}` con tantas
  incógnitas como ecuaciones, o una desigualdad `x^2 < 4`) se calcula `solve(…, x)`. Lo que ya se pidió con
  `solve` va tal cual.
- **Varias líneas** comparten variables y funciones (`a := 2`, `f(x) := x^2`), como la hoja de la app.
- **Ángulos en radianes** (`30°` siempre en grados); el asistente puede pedir `"angulos": "grados"`.
- **Sin pasos intermedios ni unidades**: el motor no los tiene. Los «pasos» que se enseñan son lo que se hizo
  (cómo se leyó cada línea, si se resolvió y para qué incógnita, el resultado). Por eso la regla de medir planos
  y lienzos sigue con sus propias cuentas: el motor no convierte unidades.
- **No congela nada**: cada cálculo corre en su hilo con 64 MB de pila y se deja de esperar a los 3 s
  (`Fallo::Tarda`); hasta 2 000 letras y 24 líneas.

### El `=` del chat

Se eligió escribir `= …` en la caja (y no un botón «Calculadora» en el panel de adjuntar) porque es lo que
ya se hace en una calculadora y en una hoja de cálculo, no pide abrir nada y deja la cuenta en el chat, donde se
sincroniza como una nota más (el móvil la ve como texto). Para que no choque con lo que ya se escribe:

- solo si la nota **empieza** por `=` y lo de detrás **parece una cuenta**: el motor lee `hola que tal` como el
  producto `hola·que·tal`, así que no vale ninguna letra libre de más de una letra salvo las griegas escritas
  (`theta`) y los nombres que define el propio cálculo (`costo := 5`);
- `==`, `=)`, `=SUMA(A1:A3)` de Excel, `= hola` o lo que el motor no lee o no puede calcular (`= 1/0`) se
  mandan **como se escribieron**;
- en el chat del asistente, una nota de cuenta no se le pregunta al modelo: ya trae su resultado.

### «Abrir en Calculator PROMAX»

La app de Windows se publica como un ZIP con `calculator-promax.exe`: **no registra un enlace propio ni lee
argumentos** (su `main.rs` solo llama a `run_native`). Así que «Abrir en Calculator PROMAX» (en el menú de una
nota de cuenta del chat y como resultado de Flow) **copia la cuenta al portapapeles y abre la app**, para
pegarla allí con Ctrl+V. Solo se ofrece si se encuentra el exe (`pindesk_calculadora::app::instalada`), en este
orden:

1. `%LOCALAPPDATA%\Programs\Calculator PROMAX\calculator-promax.exe` (la misma carpeta de programas que PinDesk);
2. `%LOCALAPPDATA%\Programs\calculator-promax\`, `%LOCALAPPDATA%\Calculator PROMAX\` y
   `%ProgramFiles%\Calculator PROMAX\`;
3. cualquier carpeta del `PATH`.

Si algún día la app acepta una expresión (`calculator-promax.exe "2x+3=7"` o `promax://calcular?e=…`), basta
con pasársela en `app::abrir`.

### Ediciones

En la edición restringida (docs/ramas.md) la herramienta `calcular` va con el asistente (id `asistente` del
catálogo): sin asistente no hay modelo que la llame. El `=` del chat no lleva puerta propia: es parte de escribir
en un chat (que ya tiene la suya, `chats`) y no gasta nada (sin red ni cuenta). La calculadora de Flow tampoco:
el plugin no tiene puertas (no habla con la cuenta) y la cuenta se hace en su proceso, sin pedirle nada a la app.

### Ajustes → Integraciones

Los textos de su entrada están en los 14 catálogos: `integracion-promax` (el nombre),
`integracion-promax-detalle` (qué hace), `integracion-promax-instalada` (`{ $ruta }` del exe encontrado) e
`integracion-promax-sin-app`. Lo que enseña: el detalle y, con `pindesk_calculadora::app::instalada()`, una de las
dos últimas líneas.


## 8. Las otras apps del usuario: PixAgent, Lectura Veloz y LetraSync Pro (8-nov-2026)

Además de que lo de fuera le pida cosas a PinDesk, PinDesk habla con tres apps del propio usuario.
Cada una tiene su fila en **Ajustes → Integraciones** (`ventana_ajustes::filas_de_integraciones`):
qué hace, si está en este equipo, su interruptor y un botón a su página. Los interruptores viven en
`[integraciones]` del fichero de ajustes (`pindesk_store::ajustes::Integraciones`), encendidos de
fábrica; en la edición restringida además cuelgan de una función del catálogo
(`apps/pindesk/src/integraciones.rs`):

| App | Interruptor | Función del catálogo | Está si… | Página |
|---|---|---|---|---|
| **PixAgent** | `pixagent` (y `pixagent_fijar`) | `asistente` | Hay `%USERPROFILE%\.pixagent\config.json` (o `%PIXAGENT_HOME%`) o `~/PixAgent/.sessions`; **abierto** si contesta `GET /api/status` | `github.com/1xmanMAX/agente-ia-avanzado-` |
| **Lectura Veloz** | `lectura_veloz` | `visores` | `HKCR\lecturaveloz\shell\open\command` | `github.com/1xmanMAX/Speed-Reading-Tool/releases` |
| **LetraSync Pro** | — (en el PC no hay nada que encender) | — | Solo Android | `github.com/1xmanMAX/LetraSync-Pro/releases` |

```toml
[integraciones]
pixagent = true          # «Enviar a PixAgent» en el menú del mensaje, la captura y la bandeja
pixagent_fijar = false   # fijar en pantalla todo lo que vuelve (lo que el agente pide fijar, siempre)
lectura_veloz = true     # «⚡ Lectura veloz» del mensaje, de la nota y de lo elegido en los lectores
```

### 8.1 PixAgent: «Enviar a PixAgent»

PixAgent (`1xmanMAX/agente-ia-avanzado-`) es «el modo avanzado de PixPin»: un agente de Python con
Claude que hace lo que necesita varios pasos (planos con fotos, informes PDF, diagramas, mini apps,
Python). Corre en este equipo con `iniciar.bat` (`python -m pixagent serve`): un servidor FastAPI en
`127.0.0.1:8765` con su interfaz web. **PinDesk habla con ese servidor con el mismo protocolo que su
interfaz**, sin nada nuevo en su lado (`crates/pindesk-pixagent`, portable y sin `unsafe`):

| Paso | Petición |
|---|---|
| ¿Está abierto? | `GET /api/status` → `{workspace, version, permission_mode, api_key…}` |
| Adjuntos | `POST /api/upload` (multipart, un campo `files` por fichero) → `{files: ["uploads/<día>/<nombre>"]}` |
| La tarea | WebSocket `/ws`: `{"type":"chat","text":…,"attachments":[…],"client":"pindesk-<azar>","session":null}` |
| Cuál es la nuestra | El servidor manda **los eventos de todas las sesiones a todos**; la nuestra es la del evento `session` con nuestro `client`, y solo se mira esa |
| Lo que hace | `tool_start`, `tool_end` (con `files` e `images`), `assistant`, `error`, `done` |
| Permisos | `approval_request` → un cuadro por encima de todo con la herramienta, lo que haría y su modo, **«No» por defecto** → `{"type":"approve","id","ok"}` |
| Preguntas | `question` → la caja de escribir con la pregunta y sus opciones numeradas (un número elige la opción) → `{"type":"answer","id","text"}` |
| Si se corta | Se vuelve a conectar y se manda `{"type":"hello","after":<último seq>}` (como su interfaz web) |
| Lo hecho | `GET /files/<ruta>` |

- **Entradas**: «Enviar a PixAgent» en el **menú del mensaje** (un archivo va de adjunto; el texto
  del mensaje es el de partida de la caja; lo hecho vuelve a **ese** chat), el botón **«PixAgent»
  de la barra de la captura** (Ctrl+G, detrás de «Al chat»: la captura con lo anotado, en PNG) y
  **«🤖 Enviar a PixAgent…» en la bandeja** (comando `enviar-a-pixagent`, sin atajo de fábrica; se
  puede atar uno en Ajustes → Atajos). Lo de la captura y la bandeja vuelve a «Mensajes guardados».
- **Si no contesta**: si está instalado, «ábrelo con `iniciar.bat`»; si no, que no está y para qué
  sirve; las dos con su página a un clic. Un 401 (abierto con `--lan`/`--remote`) o un servidor que
  no es PixAgent en ese puerto se dicen tal cual. Con `require_token`, PinDesk manda el
  `access_token` de su `config.json` (`Authorization: Bearer` y `?token=` en el WebSocket).
- **Permisos**: los decide PixAgent con su `permission_mode` (`auto`: pide para la shell; `ask`:
  también Python y PixPin; `full`: nada). **PinDesk nunca aprueba solo**: cada `approval_request`
  de su sesión sale en el cuadro, y cerrarlo o «No» es no. Los de otras sesiones (su interfaz web)
  no los contesta PinDesk.
- **Lo que vuelve**: los `files`/`images` de cada `tool_end` sin error, dentro del workspace y fuera
  de `uploads/`, `inbox/`, `.tmp/`, `.thumbs/`, `.sessions/`, `pixpin_scripts/` y `apps/` (una mini
  app es una carpeta entera), sin `*.scene.json`, `*.diagram.json` ni `*.pin.png` — la regla de su
  `/api/library` (`protocolo::es_resultado`), 24 como mucho. Se bajan a
  `<raíz>\cache\pixagent\<sesión>\` y un pedido `chat` los mete en el chat (imágenes como fotos, lo
  demás como adjuntos) con «🤖 PixAgent · «tarea»», su última respuesta y lo que falló (sin clave de
  API, un tope de coste…).
- **Fijar en pantalla**: lo que el agente pide fijar con su herramienta `pixpin` (`action: "pin"`)
  lo fija PinDesk (`mensajero::enviar_ficheros`); con `pixagent_fijar`, todo lo que vuelve.
- Avisos de Windows al empezar y al acabar («Abrir» lleva al chat). Uno a la vez.

**Probar con PixAgent de verdad, sin clave**: `herramientas/pixagent_de_prueba.py` arranca su
`create_app` (su servidor, su WebSocket y sus herramientas de verdad) con un modelo de mentira, como
el `FakeLLM` de su `tests/test_pixagent.py`, que escribe `outputs/resultado.md` y pide una shell:

```sh
# con las dependencias de PixAgent (pip install -e ".[dev]" en su repositorio)
python herramientas/pixagent_de_prueba.py <repo de PixAgent> <carpeta temporal> 8799
PIXAGENT_PRUEBA=127.0.0.1:8799 cargo test -p pindesk-pixagent con_el_pixagent -- --ignored --nocapture
```

sube un adjunto, manda la tarea, deniega la shell (el único permiso que pide en `auto`) y baja el
resultado. Las pruebas normales (`cargo test -p pindesk-pixagent`) usan un servidor de mentira que
habla como el suyo (tramas sin máscara, eventos de otra sesión mezclados, un corte a mitad).

### 8.2 Lectura Veloz

El protocolo, en [integracion-lectura-veloz.md](integracion-lectura-veloz.md). Desde el 8-nov-2026:
el interruptor quita «⚡ Lectura veloz» del menú del mensaje, su chapa y el ⋮ de la nota; y la
**barrita de lo elegido** de los lectores (PDF, Office, Word, libros, el modo lectura) lleva un
botón ⚡ detrás de copiar que manda **el texto elegido** con `lecturaveloz://read?text=<texto>`
(su `docs/PIXPIN.md`, §4.7 y §10.1); si codificado pasa de 24 000 letras, como `.md` en
`lectura-veloz\seleccion\` por `lecturaveloz://pindesk/abrir` (como una nota). Sin la app, el aviso
de siempre.

### 8.3 LetraSync Pro (solo Android)

LetraSync Pro sincroniza letras de canciones **en el teléfono**; en el PC no hay nada que instalar ni
que construir. Lo que hace llega por la sincronización de siempre: el móvil guarda la letra que
devuelve (`com.letrasyncpro.extra.LETRA`, `[m:ss] línea` con un renglón en blanco entre líneas) en
el `transcripcion` de la nota de voz con `estadoDelTexto: "letra"` (`LetraSyncPro.kt` y
`LetraDevuelta.kt` del móvil). **Comprobado el 8-nov-2026** que el PC la lee: es el mismo formato que
canta el karaoke del chat (`pindesk_voz::letra_de_cancion::leer`, prueba
`la_letra_que_devuelve_letrasync_pro_se_lee_igual`), `biblioteca_audio::es_musica` la reconoce por
`estadoDelTexto`, y un `transcripcion` que cambia en el móvil llega al PC
(`crates/pindesk-proyecto/tests/sincronizar_con_el_movil.rs`, el que acaba con
`cambiar_en_movil(… "transcripcion" …)`). Ajustes → Integraciones solo lo dice, con su página.
