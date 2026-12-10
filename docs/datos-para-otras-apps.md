# Datos de PinDesk para otras apps (solo lectura)

Lo que otro programa del mismo equipo (rustyfiles, el plugin de Flow Launcher, un script)
puede **leer** del disco de PinDesk sin pedirle nada, aunque PinDesk este cerrada. Para
**cambiar** algo se manda un pedido (`docs/protocolo-pedidos.md`): los ficheros de aqui los
escribe solo PinDesk, con su cerrojo y a un temporal que luego se renombra; quien los lee
puede encontrarlos a medio cambiar de nombre un instante y debe tolerar un fichero roto o que
no esta (= vacio).

Reglas para quien lee:

- **La raiz** (`<raiz>` abajo) es `%APPDATA%\PinDesk`, o la carpeta del exe
  (`%LOCALAPPDATA%\Programs\PinDesk\`) si al lado de `pindesk.exe` hay un `pindesk.toml`
  (copia portable). Un `%APPDATA%\PixPinMax` sin `MOVIDO-A-PINDESK.txt` es la raiz de antes.
- **Todo es UTF-8.** Los JSON pueden traer campos que no se conocen: se ignoran (leer con
  campos opcionales, `#[serde(default)]`). Un campo nuevo nunca rompe a nadie; quitar o
  cambiar uno sube la `version` del fichero.
- Las horas son **milisegundos UTC desde 1970** salvo que se diga otra cosa.

Lo que ya estaba documentado: los proyectos (chats), sus mensajes y las listas de tareas
(`proyectos/indice.json`, `proyectos/<id>/guardados.jsonl`), las lecciones y las asignaturas,
en «Donde leer» de `docs/protocolo-pedidos.md`.

## Grupos de trabajo (Ctrl+G)

**Fichero:** `<raiz>\grupos-de-ventanas.json`. Es de este equipo: no viaja al movil ni a
otros PC (una posicion de ventana no significa nada en otra pantalla). Lo escribe
`apps/pindesk/src/grupos_ventanas.rs`; el formato y sus reglas estan en
`crates/pindesk-store/src/grupos_de_trabajo.rs` (con pruebas).

```json
{
  "version": 2,
  "actual": "g-1765100000000",
  "grupos": [
    {
      "id": "g-1765100000000",
      "nombre": "Obra Norte",
      "guardado": 1765100300000,
      "miembros": [
        { "clase": { "clase": "lector", "ruta": "C:\\Obra\\plano final.pdf" },
          "colocacion": { "mostrar": 1, "banderas": 0, "izquierda": 40, "arriba": 30,
                          "derecha": 1240, "abajo": 930, "min_x": -1, "min_y": -1,
                          "max_x": -1, "max_y": -1 },
          "escala_por_cien": 150, "visible": true },
        { "clase": { "clase": "nota", "destino": { "tipo": "fichero", "ruta": "C:\\Obra\\acta.md" } },
          "colocacion": { "mostrar": 0, "banderas": 0, "izquierda": 0, "arriba": 0, "derecha": 0,
                          "abajo": 0, "min_x": 0, "min_y": 0, "max_x": 0, "max_y": 0 },
          "escala_por_cien": 0, "visible": false },
        { "clase": { "clase": "pin", "entrada": 42 },
          "pin": { "x": 100, "y": 80, "ancho": 640, "alto": 480, "escala_por_cien": 150 },
          "escala_por_cien": 150, "visible": true }
      ]
    }
  ]
}
```

- `version`: 2 (la 1, de antes, era una lista de grupos con `ventanas` en vez de
  `miembros`; PinDesk la sigue leyendo).
- `actual`: el `id` del grupo al que va Ctrl+G (el ultimo usado). Puede faltar o ser `null`.
- `grupos[]`, el mas nuevo primero, como mucho 24:
  - `id` (`g-<ms>`, estable: es lo que se usa en el pedido `grupo`), `nombre` (unico sin mirar
    mayusculas), `guardado` (ms de su ultimo cambio).
  - `miembros[]`, en el orden en que se añadieron:
    - `clase.clase` dice que es:
      - `"lector"` + `ruta`: un documento en su visor (PDF, Word, Excel, plano DWG/DXF,
        modelo IFC/Revit, PowerPoint, cronograma...).
      - `"nota"` + `destino`: el editor de notas. `destino.tipo` es `"fichero"` (+ `ruta`, un
        `.md` o texto suelto), `"mensaje"` (+ `proyecto`, `codigo`: una nota de un chat) o
        `"nueva"` (+ `proyecto`).
      - `"lienzo"` + `proyecto` + `referencia`: una hoja dibujada de un chat.
      - `"pin"` + `entrada`: un pin del almacen (una captura, una foto, la ficha de un
        archivo, una nota pineada). `entrada` es el `id` de `<raiz>\almacen\indice.json`
        (`entradas[]`: `id`, `tipo`, `objeto` —ruta relativa a `<raiz>\almacen\`— y, en una
        ficha de archivo, `ruta`, la absoluta del fichero del usuario).
      - Otra `clase` (de una version mas nueva): saltarla.
    - `colocacion`: el `WINDOWPLACEMENT` de su ventana (`mostrar` = `showCmd`: 1 normal,
      2 minimizada, 3 maximizada; `izquierda/arriba/derecha/abajo`, el rectangulo normal en
      coordenadas del area de trabajo). Todo a 0 = sin sitio guardado (se abre donde toque).
      No sirve en un pin.
    - `pin`: donde estaba un pin (`x`, `y`, `ancho`, `alto` en pixeles de pantalla y mas
      campos del pin). Solo en los pines.
    - `escala_por_cien`: el DPI del monitor donde estaba (100, 125, 150...). 0 = de antes,
      sin reescalar.
    - `visible`: `false` = oculto por un rato (sigue en el grupo pero no se abre con el).
- **Si un fichero ya no esta**, PinDesk abre la copia que guardo el grupo cuando el original
  era temporal (un adjunto abierto desde el correo, `%TEMP%` o `<raiz>\cache`):
  `<raiz>\grupos\archivos\<clave>\<nombre>`. Lo que un visor recuerda de un fichero de un
  grupo (pagina, zoom, lo anotado) va a `<raiz>\grupos\de-paso\<nombre>\`.
- **Que grupo esta abierto** no se apunta en disco (son ventanas vivas): un grupo cuenta como
  abierto si alguno de sus miembros visibles tiene su ventana abierta.
- Para cambiar algo: el pedido `grupo` (`anadir`, `abrir`, `cerrar`).

## Capturas y su texto (galeria, Ctrl+Alt+G)

**Carpeta:** `<raiz>\capturas\`. Cada captura es un fichero `png`, `jpg`, `jpeg`, `bmp`, `gif`,
`webp` o `mp4` (una grabacion); el nombre de las nuevas es `captura-AAAAMMDD-HHMMSS.png`
(hora local; `-2`, `-3`… si en ese segundo ya habia otra). La galeria las ordena por **fecha
de modificacion**, la mas nueva primero; un fichero de 0 bytes es una captura escribiendose:
saltarlo. La papelera de PinDesk es `<raiz>\papelera\capturas\`.

**Caducidad:** `<raiz>\capturas-caducidad.json` (lo lee tambien el plugin de Flow, ver
`apps/pindesk/src/caducidad_capturas.rs` y `pindesk_sincro::galeria::Caducidad`):
`{"desde": ms, "conservadas": ["captura-….png", …], "prorrogadas": {"captura-….png": ms},
"fijadas": {"captura-….png": ms}}`. Una captura se va (a la Papelera de reciclaje de Windows)
a los `[capturas] dias_caducidad` dias (7 de fabrica) de lo mas tarde entre su fecha y
`desde`, salvo las `conservadas` (nunca); `fijadas` y `prorrogadas` dan la fecha exacta.

**El indice OCR (el texto de cada captura).** La galeria lee el texto de las capturas con el
OCR de Windows en segundo plano (tambien con la galeria cerrada) y lo deja en
`<raiz>\cache\galeria\`, **un `.txt` UTF-8 por captura**, con el nombre:

```
<nombre de la captura sin extension>-<segundos de su fecha de modificacion>-<bytes>.txt
```

Por ejemplo, `captura-20261207-101530.png` de 284 113 bytes, modificada a las
1765100130 s, tiene su texto en `cache\galeria\captura-20261207-101530-1765100130-284113.txt`
(su miniatura es el mismo nombre en `.png`). Asi:

- Si la captura cambia (otra fecha u otro tamaño), el nombre cambia y el texto viejo deja de
  valer: buscar siempre con la fecha y el tamaño de ahora (segundos enteros, sin decimales,
  de `GetFileTime`/`metadata().modified()` desde 1970).
- **Un `.txt` vacio** es una captura ya leida **sin letras**. **Sin `.txt`** = aun no leida (o
  un `mp4`, que no se lee): buscarla solo por nombre y fecha.
- El texto va en orden de lectura, un renglon por linea. La galeria busca sin mirar mayusculas
  ni tildes y perdonando erratas del OCR (`pindesk_ui::buscar_capturas`); para otra app basta
  con buscar el texto normalizado (minusculas, sin tildes) dentro del `.txt`.
- Sin el OCR de Windows (falta el paquete del idioma) no se escribe ningun `.txt`.

Para abrir la galeria buscando: el atajo `Ctrl+Alt+G`; para pinear o conservar una captura,
los pedidos `pinear`, `pinear_ultima`, `conservar_captura` y `borrar_captura`.

## Recordatorios y notas de voz pendientes (las tarjetas del escritorio)

No hay un fichero de alarmas: **lo pendiente esta en los mensajes de los chats**, y PinDesk lo
vuelve a leer al arrancar y tras cada sincronizacion (`apps/pindesk/src/recordatorios.rs`,
`crates/pindesk-proyecto/src/proximos_recordatorios.rs`). Hay dos clases:

1. **Un mensaje con hora**: cualquier linea de `proyectos/<id>/guardados.jsonl` con el campo
   **`recuerdaEn`** (entero, ms UTC; el mismo nombre que en el movil). Una **nota de voz**
   (`clase: "VOZ"`, `nombre: "Llamar a mamá.m4a"`, el audio en `ruta`) con `recuerdaEn` es un
   **recordatorio de llamada**: a su hora sale la tarjeta de llamada (Contestar / Colgar).
   Una nota u otro mensaje con `recuerdaEn` sale como pin con el aviso (con su archivo o foto,
   si tiene). El titulo es el `nombre` sin `.m4a` o, si no hay, la primera linea de `texto`.
2. **Una tarea con hora**: en una lista de tareas (mensaje `clase: "MINIAPP"`,
   `miniapp: "tareas"`), una casilla **sin marcar** `- [ ] …` (tambien una subtarea con
   sangria) cuyo texto lleva la marca **`⏰ AAAA-MM-DD HH:MM`** en **hora local** del equipo.
   A su hora sale la tarjeta de aviso (la ventanita apilada arriba a la derecha) o la llamada,
   segun su nivel (`<raiz>\niveles-de-aviso.txt`, de este equipo).

**Que lo hace pendiente:** que tenga la hora puesta. Cuando suena, PinDesk **quita la hora**
del mensaje (borra la clave `recuerdaEn`) o la marca `⏰ …` del texto de la tarea, y el
cambio viaja al movil. Por tanto:

- Hora en el futuro = **por sonar**.
- Hora ya pasada y todavia escrita = **vencido sin atender**: PinDesk estaba cerrada a esa hora
  y lo sacara como tarjeta en cuanto se abra.
- Un mensaje con `"enBuzon": true` (en el buzon de entrada, sin guardar) no cuenta.
- Una tarea marcada (`- [x]`) no suena aunque conserve la marca.
- Ademas del texto de los chats, el horario de clases (`<raiz>\horario.md`) tambien avisa; sus
  clases estan en `cache/asignaturas.json` (ver `docs/protocolo-pedidos.md`).

Para posponer o marcar desde fuera: los pedidos `posponer` y `marcar_tarea`.

## Y al reves: PinDesk abre carpetas en rustyfiles

«Abrir ubicacion» de un pin, «Mostrar en carpeta» de la galeria, del buscador y de los
visores, y las carpetas que abre PinDesk (la de un proyecto, la de capturas, la de datos...)
van a **rustyfiles** si esta instalado y el ajuste **Ajustes → Integraciones → «Abrir carpetas
con rustyfiles»** (`[integraciones] rustyfiles` en `ajustes.toml`; sin tocar = encendido si
esta instalado) lo deja. Si no esta o no arranca, el Explorador, como antes.

- Se busca en `%LOCALAPPDATA%\Programs\rustyfiles\rustyfiles.exe` (su `scripts/install.ps1`)
  y despues en `%LOCALAPPDATA%\rustyfiles\current\rustyfiles.exe` (su instalador Velopack).
- Un fichero se señala con `rustyfiles.exe --select "<ruta>"`; una carpeta se abre con
  `rustyfiles.exe "<carpeta>"`. El Explorador recibe `/select,"<ruta>"` o la carpeta.
- La eleccion y los argumentos: `crates/pindesk-explorador` (puro, con pruebas); el
  lanzamiento: `pindesk_shell::abrir`.
