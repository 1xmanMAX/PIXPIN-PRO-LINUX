# El almacén de PinDesk Windows sobre SQLite (plan; aún no se migra)

13-dic-2026. Port de la decisión de PinDesk Android (`4abd9b5b`, `77d0bcc6`,
`f0a66676`, `d3bce2f0`): **toda la app pasa a SQLite con la arquitectura que
se conoce públicamente de los clientes de mensajería grandes** (un escritor
serie que agrupa, WAL, cachés en memoria), en sala limpia: solo lo público,
**nada de código GPL** de Telegram ni de TDLib. Las fuentes de Android son
`docs/bases-de-datos/evaluacion-almacen.md`, `docs/bases-de-datos/checklist.md`
(sección «Almacén», paquetes S1–S6), `docs/almacen/arquitectura-telegram-android.md`
y `docs/almacen/arquitectura-tdlib.md` del repositorio de Android.

**Estado de Android a esta fecha:** S1–S4 y S6 «en curso», S5 sin empezar, y
**ningún código del almacén publicado aún en `origin/main`** (solo los
documentos y el banco de evaluación, que no se porta). Por eso esta ronda de
Windows hace el **paso 0** (abajo, ya hecho) y deja escrito cómo se trasladan
S1–S6; la migración de Windows a SQLite **no se empieza** hasta que Android
publique S1/S2 en código y el esquema quede cerrado: la sincronización entre
los dos tiene que dar el mismo SHA de cada mensaje.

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

## Qué falta de Android para empezar

1. **S1 en código**: la firma exacta de `AlmacenDeMensajes` (operaciones,
   avisos, qué promete «guardado») para copiarla tal cual.
2. **S2 en código**: el `CREATE TABLE` definitivo (columnas, índices, FTS,
   `user_version` 1) y cómo se normaliza el texto para FTS.
3. **La versión del resumen** (`version_sha`) y cuándo se recalcula.
4. **Los casos de S4**: el conjunto de mensajes de prueba con su SHA esperado
   antes y después, para correrlos en `pindesk-sincro` igual que en Android.
5. **El formato del registro del verificador** y del interruptor, si se quiere
   que viajen en las copias.

Hasta entonces, Windows sigue con su JSONL, ya con escritura duradera (paso 0).
