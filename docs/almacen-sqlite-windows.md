# El almacén de PinDesk Windows sobre SQLite

13-dic-2026 (plan) y 14-dic-2026 (port). Port de la decisión de PinDesk
Android (`4abd9b5b`, `77d0bcc6`, `f0a66676`, `d3bce2f0`, y el código de la
rama de integración `231537ab3b`): **toda la app pasa a SQLite con la
arquitectura que se conoce públicamente de los clientes de mensajería
grandes** (un escritor serie que agrupa, WAL, cachés en memoria), en sala
limpia: solo lo público, **nada de código GPL** de Telegram ni de TDLib.

## Estado en Windows (14-dic-2026)

Portado en `crates/pindesk-almacen` (nuevo, portable) desde `almacen/**` y
`bases/almacen/**` de Android:

| Módulo | Android | Qué hace en Windows |
|---|---|---|
| `contrato` | `AlmacenDeMensajes.kt` | el trait (`chats`, `del_chat`, `por_uid`, `buscar`, `resumenes`, `valores`, `transaccion` con `Espera::{Duradera, Agrupada}`, `exportar_jsonl`, `vaciar`, avisos por chat con `version`/`cambios_desde`, `firma`) y `Transaccion` (`anadir`, `poner`, `quitar`, `reemplazar_todo`) |
| `codec` | `CodecSqlite.kt` | la línea JSON de cada mensaje (la misma que el cuaderno), la normalización para FTS (NFD, sin marcas, ligaduras, minúsculas, como Android), las celdas de `valores` |
| `jsonl` | `AlmacenJsonl.kt` | el de siempre: un `guardados.jsonl` **por ficha** (Android tiene uno solo), bajo `cuaderno::cerrojo()`, releyendo antes de decidir; altas con `duradero::anadir`, lo demás con `duradero::escribir`; conserva las líneas ilegibles tras su ancla y la línea original de lo que no cambió. **N1**: un fallo de lectura es error, nunca un chat vacío |
| `sqlite` | `AlmacenSqlite.kt`, `EsquemaSqlite.kt` | el esquema V3 de Android **byte a byte** (mismas tablas, FTS4 `tokenize=simple`, índices diferidos y la migración desde V1), WAL + `synchronous=FULL` + `busy_timeout`, un hilo escritor que agrupa (40 ms si es duradera o solo altas, 400 ms si no, tope 50 lotes, una transacción `IMMEDIATE` por tanda), caché por chat; una base dañada se aparta (`pindesk.db.danada-<ms>`) y se rehace |
| `migracion` | `almacen/migracion/*.kt` | la migración en sombra (abajo) |
| `resumen` | `Disco.resumenDe` | la columna `sha`: `kotlin::resumen_de(portatil(m))` sobre la línea cruda (`vista::resumen_de_linea`), con el chat de sincronización de la ficha (`vista::chats_por_ficha`) |
| `colecciones` | `RepositorioDeBasesAlmacen.kt` | el repositorio de colecciones persistente (PT2): chat `col<uid>` (una ficha más, que viaja), mensaje `base-<uid>` (`MINIAPP "basedatos"`) y `fila-<uid>` (`MINIAPP "fila"`); cada operación pasa por el aplicador y escribe **solo lo que cambió** en una transacción decidida sobre lo último; borrar deja marca con testigo (`vista::anotar_borrados`) y va a la papelera de siempre; restaurar la devuelve (`borrados::devolver_varios`); `tomar_cambios` ve también lo que llega de fuera (avisos del almacén y firma de cada chat) |

Y en `pindesk-sincro`: `registros` (`FusionDeRegistros.kt` + `Citas.kt`: el
`registrosJunta` de los documentos «un registro por línea», enganchado en
`fusion::json` antes de `tablaJunta`) y `bases1` (`ReglasBases1.kt`: `paraPar`
sin `propiedades`, `alRecibir`, rescates y permisos). Los 77 casos de
`casos-fusion-bases.json` de Android corren tal cual
(`crates/pindesk-sincro/tests/casos_fusion_bases.rs`).

**La Mesa guarda de verdad**: `Mesa::en(raiz)` usa
`colecciones::RepositorioDeBasesAlmacen` sobre `pindesk_almacen::del_proceso`
(un `AlmacenDoble` por raiz y la migración de fondo). El aviso «no se guarda»
solo sale si no hay identidad de este equipo (y en las pruebas). Los chats de
colección no salen en la lista de chats (`Indice::visibles`, el
`sinLosDeColeccion` de Android); la sincronización los sigue viendo.

### La migración en sombra en Windows

- **El JSONL sigue siendo el principal y se sigue escribiendo siempre**;
  `AlmacenDoble` refleja cada transacción en la sombra (`<raiz>/pindesk.db`)
  desde su hilo (`pindesk-reflejo`).
- **Generación por chat** = la firma del cuaderno (largo, fecha y los últimos
  4 KB; FNV). La sombra apunta la suya (`migracion.gen.<chat>` en `ajustes`)
  en la misma transacción SQL, encadenada (solo si era la de justo antes; si
  no, la borra). **Un chat se sirve de SQLite solo si las dos coinciden y no
  hay nada pendiente de reflejar.** Como en el PC aún hay muchos sitios que
  escriben el cuaderno a mano, cualquier escritura así cambia la firma y el
  chat vuelve a leerse del JSONL hasta que el vigía lo pone al día.
- `Migracion` (hilo `pindesk-migracion`, a los 90 s y cada 15 min): espacio
  mínimo 200 MB, importa cada chat en una transacción con su generación
  (reanudable), verifica (recuento, claves en orden y SHA) y reimporta lo que
  no cuadre; verificación completa semanal; exportación a
  `<raiz>/almacen/copia/<chat>.jsonl` diaria si está encendida.
- **Interruptor** en `<raiz>/almacen/{lecturas,sombra,copia}` con los valores
  por omisión de Android: sombra encendida, lecturas `todo`, copia apagada;
  `volver_al_anterior`. Registro local sin datos personales en
  `<raiz>/almacen/registro.txt` (el chat resumido).
- Diferencias con Android, por el cuaderno por chat: las líneas ilegibles van
  en `ajustes` (`ilegibles.<chat>`) en vez de en la tabla `ilegibles`; la
  generación es la firma del fichero y no un contador.

### Lo que falta

- **Que la app entera lea y escriba por el contrato.** Hoy solo Mesa (las
  colecciones) usa `AlmacenDoble`; la ventana del chat, `vista`, la
  sincronización (`disco.rs`) y los demás lectores directos de
  `guardados.jsonl` (lista de S1, abajo) siguen yendo al cuaderno. Mientras,
  la sombra se mantiene al día por la firma y nunca sirve un chat desfasado.
- **S4 sobre el contrato**: `Disco::apuntes` desde la columna `sha`,
  `aplicar_mensajes` por transacción, descarga a demanda y sincronización por
  trozos (`sincronizacion-a-demanda.md`, `sincro-por-trozos.md` de Android).
- **Anunciar `bases1`**: las reglas están portadas pero no enganchadas en
  `protocolo.rs`/`de_verdad.rs` ni en `CAPACIDADES` (Windows sigue siendo un
  par sin `bases1`, que Android trata con seguridad). `VERSION` sigue en 4.
- Historial de filas (`HistorialDeFilas`), `pendientes`, las pruebas de
  corte (S5) y medir en un portátil modesto (S6).

El resto de este documento es el plan del 13-dic, que sigue valiendo como
mapa de S1–S6.

## Paso 0: escritura atómica y duradera (hecho en Windows)

`pindesk_sistema::duradero` (capa 0, portable), **una sola implementación**
para todos los crates:

| Función | Qué hace |
|---|---|
| `escribir(destino, bytes)` / `escribir_con(destino, |w| …)` | temporal `<destino>.tmp` en la misma carpeta, `sync_all`, cambio de nombre duradero; un fallo borra el temporal y deja el de antes |
| `bajar(ruta)` | `sync_all` de un fichero ya escrito (antes de renombrarlo) |
| `renombrar(origen, destino)` | Windows: `MoveFileExW(REPLACE_EXISTING \| WRITE_THROUGH)`; si Windows no deja (el destino abierto por otro), `std::fs::rename` (semántica POSIX de NTFS). Unix: `rename` + `fsync` de la carpeta |
| `anadir(ruta, bytes)` | añade al final y baja con `sync_data` **agrupando**: el primero va al disco ya; los que llegan al mismo fichero en menos de `VENTANA` (300 ms) los baja un hilo al cerrar la ventana, todos de una vez |
| `bajar_lo_pendiente()` | baja ya lo que espera su ventana (cierre, copia, antes de sincronizar) |

Quién la usa ya:

- `pindesk-sincro::disco::reemplazar` (y con él `escribir_atomico`, que usan
  los índices de `base/`, el diario, lo acordado, lo recibido, las copias…):
  baja el temporal, renombra con `duradero::renombrar` y, en el caso de
  escribir encima, baja también. La regla del PDF apartado no cambia.
- `pindesk-sincro::disco::anadir_lineas` (marcas de borrado, chats borrados).
- `pindesk-proyecto::cuaderno`: `anadir`/`anadir_lineas` (los mensajes, con
  `anadir` agrupado) y `quitar`/`reemplazar`/`cambiar` (reescritura entera con
  `escribir_con`, línea a línea por un búfer como antes).
- `pindesk-proyecto`: `almacen::Indice::guardar`, `identidad`, `por_su_hora`,
  `Paquete::guardar` (el `.pindesk`).
- Al salir de PinDesk se baja lo que aún esperaba su ventana
  (`main.rs`, `bajar_lo_pendiente`).
- `pindesk-store`: `almacen::persistir` (índice de pines), **ajustes**
  (`guardar` y `guardar_conservando`, que antes escribían encima sin
  temporal), favoritos de la bandeja, `estado`.
- `pindesk-bandeja::Almacen::guardar`, `pindesk-timeline` (`guardar_todos` y
  `anadir`), `pindesk-ia::memoria`, la app (`lecciones/almacen`,
  `notas_md/guardar`).

Quedan sitios con su propio temporal + `rename` para datos que no son del
usuario o que se rehacen solos (cachés, descargas de modelos, grabaciones a
medias con su propio `sync_all`, el instalador); se pueden ir pasando a
`duradero` cuando se toquen.

Rendimiento: un mensaje suelto cuesta un `FlushFileBuffers` (1–10 ms en un
SSD, fuera del hilo de la ventana en todos los sitios que guardan mensajes);
el asistente que reescribe su respuesta cada 2 s, uno cada 2 s; una ráfaga de
líneas, uno cada 300 ms.

## Cómo se trasladan S1–S6 a los crates de Windows

### S1: el contrato del almacén de mensajes

En Android, `AlmacenDeMensajes` (leer un chat, leer todo, guardar un lote,
borrar, cambios por chat) por el que pasan `MensajesStore`, `Disco` y los
otros ocho lectores directos de `guardados.jsonl`.

En Windows el equivalente ya existe a medias en dos sitios:

- `pindesk-proyecto::cuaderno` (`anadir`, `anadir_lineas`, `reemplazar`,
  `cambiar`, `quitar`, `Cuaderno::leer_desde`) con su cerrojo único, y
  `pindesk-proyecto::vista` (lo que lee la ventana del chat, con caché por
  firma del cuaderno).
- El trait `pindesk_sincro::disco::Disco` (`chats`, `mensajes`,
  `aplicar_mensajes`, `apuntes`, `sellar`…), que es el contrato de la
  sincronización y ya tiene dos implementaciones (`disco.rs` para el PC y
  `disco_android.rs` para las pruebas cruzadas).

Plan: un trait `AlmacenDeMensajes` en **`pindesk-proyecto`** (nuevo módulo
`almacen_de_mensajes`), con la misma forma que el de Android, y la
implementación JSONL de hoy detrás (`cuaderno`). Todos los que hoy leen o
escriben `guardados.jsonl` a mano pasan por él (la lista sale de
`grep -rn guardados.jsonl crates apps`: `vista`, `editado_fuera`,
`por_su_hora`, `enviados`, `ubicacion`, `lienzo_de_la_foto`,
`referencia_de_cuaderno`, `sincro::disco`, `diario`, `archivados`, y en la app
`buscar_en_chats`, `todos_los_cuadernos`, `carpetas`, `estudiar_clase`,
`tareas`, `renombrar_doc`, `foto_anotada`, `notas_md::paginas_vivas`,
`asistente::documentos`, `guardar_de_paso`…). Las pruebas que escriben
`guardados.jsonl` a mano reciben un ayudante que escribe por el contrato (S5).
Sin cambio de comportamiento: la suite entera en verde antes de seguir.

### S1 (cont.): escritor serie agrupado y avisos por chat

Un hilo escritor (en `pindesk-proyecto`, `std::sync::mpsc` + un hilo propio)
que recibe lotes y los aplica en una transacción; la interfaz nunca espera al
disco. Ventanas como en Android: inmediato para un mensaje nuevo del chat,
400 ms para fusionar ediciones del mismo `uid` (celdas de colección), y la
durabilidad de cada transacción la da SQLite (`synchronous=FULL`). Los avisos
de cambio pasan a ser **por chat** (hoy hay una `Campana` por proceso y el
`Diario` de sincronizar); se vacía antes de cada vuelta de sincronización, al
cerrar la app y al quedarse en segundo plano.

### S2: `AlmacenSqlite` con el esquema de Android

**El esquema tiene que ser el de Android S2** para que la sincronización dé el
mismo SHA y para poder compartir las pruebas. Lo que dice Android hoy (aún no
cerrado):

- `mensajes(rowid, uid, chat, cuando, orden, sha, version_sha, clase, borrado, json)`:
  el `Mensaje` como **JSON compacto** en una columna (el formato que viaja no
  cambia), con índice compuesto `(chat, cuando, orden)`, índice **no único**
  sobre `uid` (en datos antiguos puede repetirse; «reemplazar» toca todos los
  que la tengan) y, si se mide mejor, índices parciales por clase.
- `chats` (recuento, último `cuando`, mayor número y el JSON del último
  mensaje), actualizada en la misma transacción.
- FTS4 sobre el texto normalizado (no sobre el JSON).
- `valores(fila, prop, base, num, txt)` con índices `(base, prop, txt)` y
  `(base, prop, num)` para las colecciones.
- `diario` (qué chats cambiaron, para la sincronización) en la misma
  transacción; `pendientes` (intenciones que deben terminarse aunque la app
  muera) y `ajustes(k, v)` como propuestas de los estudios.
- `PRAGMA user_version` para migraciones, `journal_mode=WAL`,
  `synchronous=FULL`, `BEGIN IMMEDIATE` en el escritor.
- SQL compatible con **SQLite 3.22** (Android 10): sin `UPSERT`, sin
  funciones JSON en SQL, sin FTS5, sin funciones de ventana. En Windows no
  haría falta (el SQLite va empaquetado), pero se respeta para que el mismo
  SQL y los mismos casos de prueba valgan en los dos.

En Windows la columna `sha` es `pindesk_sincro::kotlin::resumen_de(&m)` (el
`Disco.resumenDe` de Android: SHA-256 de `canonico::de(portatil(m))`), y
`Disco::apuntes` pasa de «leer todo el cuaderno y calcular un SHA por
mensaje» a leer la columna. **Prueba de aceptación** (la de Android S4/PT2):
todos los mensajes tienen el mismo resumen antes y después de migrar, y la
sincronización cruzada con `disco_android.rs` y con los casos de
`docs/casos-fusion-bases.json` sigue en verde.

Dependencia: **`rusqlite` con la característica `bundled`** (MIT; trae el
código de SQLite, que es de dominio público, compilado con `cc` por
`libsqlite3-sys`, MIT). Entra en la lista de `deny.toml` sin tocarla (MIT).
Versión fija y anotada en `THIRD-PARTY-NOTICES.md`. Se compila con MSVC sin
nada más; activar `FTS4` (va por defecto en el empaquetado) y no activar
extensiones cargables. Alternativas descartadas: el `winsqlite3.dll` del
sistema (versión distinta según Windows, sin garantía de FTS), `sqlx` (async,
de más), las bases no SQL (sled, redb) porque la sincronización y Android
quieren SQL y transacciones entre tablas.

El crate: `crates/pindesk-almacen` nuevo (portable: también lo usaría la
versión de Apple), con el trait de S1 re-exportado desde `pindesk-proyecto`
para no mover a nadie de sitio.

### S3: migración en sombra, doble escritura y vuelta atrás

Igual que Android (pasos 4–5 de la evaluación):

1. Al arrancar, de fondo y por trozos reanudables (marca de progreso en la
   propia base), se importa cada `proyectos/<ficha>/guardados.jsonl` a
   `<raiz>/pindesk.db`, idempotente por `uid`.
2. Desde ahí, **doble escritura** por el escritor serie: el JSONL sigue siendo
   el principal y SQLite la sombra.
3. Un **verificador** compara por chat el recuento y un resumen de los
   resúmenes SHA (lo mismo que mira la sincronización); si difieren, se
   reimporta ese chat y se apunta en un registro local.
4. **Interruptor** en `pindesk-store::ajustes` (no visible al principio): las
   lecturas pasan a SQLite cuando el verificador lleva N arranques en verde;
   primero las colecciones, después el resto. El JSONL **se sigue escribiendo**
   (agrupado) durante una versión entera: **vuelta atrás = apagar el
   interruptor**, el JSONL está completo.
5. Exportación periódica a `guardados.jsonl` (ya es el formato de copia, de
   `.pixpin`/`.pindesk` y de archivar).

### S4: la sincronización sobre el contrato

`Disco` para el PC pasa a leer/escribir por el contrato: `apuntes` desde la
columna `sha`, `aplicar_mensajes` en una transacción por tanda (200, como
`MENSAJES_POR_TANDA`), el `Diario` en la misma transacción. El protocolo
(`VERSION = 4`) y el JSON portátil no cambian; los cubos (`cubos1`, §2.4 de la
evaluación) solo cuando los dos aparatos los anuncien, después.

### S5 y S6

Pruebas de corte sobre el almacén de verdad (como `robustezAnteCortes` de
Android), migración de ida y vuelta con 60.000 mensajes sintéticos, el
ayudante para las pruebas que escriben `guardados.jsonl` a mano y medir en un
portátil modesto. Cada paquete con una revisión independiente (pérdida de
datos, concurrencia, migración, seguridad) antes de fusionarlo.

## Qué faltaba de Android para empezar (13-dic)

1. **S1 en código**: la firma exacta de `AlmacenDeMensajes` (operaciones,
   avisos, qué promete «guardado») para copiarla tal cual.
2. **S2 en código**: el `CREATE TABLE` definitivo (columnas, índices, FTS,
   `user_version` 1) y cómo se normaliza el texto para FTS.
3. **La versión del resumen** (`version_sha`) y cuándo se recalcula.
4. **Los casos de S4**: el conjunto de mensajes de prueba con su SHA esperado
   antes y después, para correrlos en `pindesk-sincro` igual que en Android.
5. **El formato del registro del verificador** y del interruptor, si se quiere
   que viajen en las copias.

Los puntos 1–4 ya los publicó Android en la rama de integración y están portados (arriba).
