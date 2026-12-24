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

### Segunda tanda (14-dic-2026)

- **S4: `apuntes` desde la columna `sha`.** `Disco::mensajes_con_resumen`
  (nuevo, con la versión de serie que no da ninguno) y `apuntes` lo usa.
  `DiscoPc::con_resumenes` recibe de `pindesk_almacen::resumenes_para_disco`
  los resúmenes de la sombra **solo de los chats que sirve** (generaciones
  iguales, nada pendiente), con la **huella de la línea cruda** de la que
  salió cada uno: un resumen solo vale para esa línea exacta (si alguien
  tocó el cuaderno entre medias, se calcula) y se comprueba uno
  calculándolo (si cambió el chat de la ficha, no se usa ninguno). Lo usan
  las cinco sincronizaciones de la app (escucha, vuelta, compartidos,
  automática y nube). Prueba: `apuntes_desde_la_columna_sha`.
- **El vigía**: la migración mira cada 20 s el diario de la sincronización
  (por donde pasa cualquier escritura de un cuaderno) y, si se movió, da una
  **vuelta ligera** (`Migracion::vuelta_ligera`: solo los chats cuya
  generación ya no cuadra). Así la sombra vuelve a servir enseguida un chat
  escrito por fuera del contrato, sin esperar a los 15 min.
- **Historial de filas** (`pindesk_almacen::historial`,
  `HistorialDeFilas.kt`): `<raiz>/mesa/historial/<IdBase>.jsonl`, local, una
  línea canónica por registro cambiado, recorte a 90 días y 20 MB con
  `duradero`; `RepositorioDeBasesAlmacen` apunta cada mensaje escrito (y lo
  que va a la papelera) sin la llave del chat, con `aplicar_como(op,
  origen)` y `historial_de(base, fila)`. La tabla `pendientes` existe en el
  esquema pero Android no la usa (su cola es en memoria): nada que portar.
- **`ademanda1`** (`pindesk_sincro::ademanda`): el PC dice
  en el saludo que **baja todo solo** («Todos», lo que pide §7 para el PC),
  contesta `ademanda_copias` (cuántos aparatos más del grupo, vistos en los
  últimos 30 días, tienen acordada esa versión: W1) y `ademanda_ofrezco`
  (`{}`); solo dentro del grupo. Con «Todos», un Android que dirige le manda
  todo como antes. **Al dirigir, el PC aplica la política del otro**
  (`Sesion::apartar_a_demanda`): el adjunto de un mensaje que pesa más de lo
  que el móvil baja solo, y que no tiene en ninguna versión, se le ofrece
  (`ademanda_ofrezco`, con previa y copias) en vez de mandarse, y el chat
  queda al día. Se manda siempre lo que no es un adjunto (también el PDF de
  un proyecto y las fotos de un lienzo), una versión nueva de algo que ya
  tiene, con «Lo mío manda» y a quien no dice su política. En Sincronizar
  sale **«Archivos que solo están en este aparato»** (`ademanda::solo_aqui`)
  con «Copiar a otro aparato»: la vuelta siguiente los manda a un aparato
  que guarde copia o, si no hay ninguno, a un móvil; si no le caben, se dice
  y se espera (de media hora a un día). `VERSION` sigue en 4. La sincronización por trozos (`trozos1`) ya estaba
  portada; lo único nuevo de Android allí (no caducar lo pendiente) depende
  del registro de pendientes. Los remates de `437efc4c` (I-V1, M-V2, M-V3)
  son de `variante1` y de la interfaz, que aquí no están: nada que portar.
- **Búsqueda desde SQLite, esquema v4** (Android `878942df`, `f7c8bac6`,
  `eacd3324`, `29116d61`, `a27b52af`, `941486bf`): `pindesk.db` pasa a la
  **versión 4 igual que Android**, sentencia a sentencia: tablas `firmas` e
  `indices` (paso 3 → 4, que no firma nada) e `INDICE_LISTO` al crear una
  base nueva (también en `todo_el_sql`, la prueba de 3.22).
  `sqlite::firma` es `FirmaDeTrigramas` bit a bit (trigramas UTF-16 por
  trozo, SplitMix64, tres sondas, 8 bits por trigrama, 4 B–32 KB), con los
  valores fijos de su prueba (`"28001000"`, la de «Revisión del forjado 👷
  E-102»). `codec::{normalizar_para_subcadena, palabras_de,
  texto_de_busqueda, casa}` son la coincidencia por subcadena de
  `AlmacenJsonl` (minúsculas, NFD sin `Mn`). **El interruptor queda apagado
  de fábrica, como en Android** (`indiceDeBusqueda = false`), y aquí no hay
  forma de encenderlo: al abrir se marca el índice «sin construir» y se
  vacía `firmas` (primero se marca, luego se vacía), no se firma nada al
  escribir y no hay hilo. Pruebas: `esquema_v1_migra_a_v4`,
  `el_indice_de_busqueda_apagado_no_deja_firmas` y las de `firma`.
- **Marcador de tarea** (estado final `4919042c`, punto 347 de Android
  0.287.0): `pindesk_frase::marcador` es `MarcadorDeTarea` puro (`de`,
  `visible` sin cortar enlaces `🔗https://…`, `en_documento`, `casillas`,
  `nuevo`, `con_marca`, `poner`); vive en `pindesk-frase` para que lo usen
  la app y el lanzador. `mini::Tarea::marca` lo lleva aparte: `leer_tareas`
  lo saca del texto y `escribir_tareas` lo repone (marcar, renombrar y
  mover lo conservan), así que ninguna pantalla de tareas lo pinta; el
  filtro del chat, copiar un mensaje, la vista previa del almacén y el
  lanzador pasan por `visible`. `Disco::apuntar_capacidades` /
  `capacidades_vistas` son `CapacidadesVistas` (`sincro/capacidades/<id>.txt`,
  en los cuatro saludos), `pindesk_sincro::puerta_del_marcador` es
  `PuertaDelMarcador` y **`marcas1` va en `CAPACIDADES`** (y en
  `CAPACIDADES_CON_CAMARA`, que además no llevaba `ademanda1`: arreglado).
  Este PC no pone marcadores nuevos; solo conserva los que escribe Android.

- **Base de datos rápida encendida, como Android 0.287.0** (punto 342): los
  valores de fábrica ya eran los de Android (`sombra` encendida, `lecturas`
  `todo`, `copia` apagada, búsqueda desde la sombra apagada); ahora la
  migración **arranca sola** tras el primer fotograma (`main.rs`,
  `del_proceso`; espera 90 s antes de lo caro) y no solo al abrir la Mesa o
  sincronizar. `EstadoDeMigracion` y `EstadoVisible` son los de Android
  («activa», «migrando NN %» solo pasado 1 s y nunca 100 %, «en espera
  (motivo)»); `AlmacenDoble::apagar(liberar)` es «Volver al almacén
  anterior» (apaga en el acto, desconecta, suelta el archivo y borra la base
  y la copia; lo que no se deje borrar se apunta en `almacen/borrar` y se
  termina al arrancar) y `encender` despierta a la migración. El JSONL se
  sigue escribiendo siempre. **Ajustes › General › Rendimiento › «Base de
  datos rápida»** enseña el estado, lo que ocupa y el botón (con pregunta),
  con los textos de Android en los 14 idiomas. Prueba:
  `base_rapida_activa_vuelta_atras_y_otra_vez`.

### Lo que falta

- **Que la app entera lea y escriba por el contrato.** Mesa usa
  `AlmacenDoble` y la sincronización usa sus resúmenes; la ventana del chat,
  `vista` y los demás lectores directos de `guardados.jsonl` (lista de S1,
  abajo) siguen yendo al cuaderno. No se han movido: `pindesk-almacen`
  depende de `pindesk-proyecto` (que es donde viven `cuaderno` y `vista`), y
  pasar cincuenta sitios a la vez sin pruebas de pantalla era romper cosas.
  Mientras, la sombra se mantiene al día por la firma y el vigía y nunca
  sirve un chat desfasado.
- **S4, el resto**: `aplicar_mensajes` por transacción del contrato.
- **Descarga a demanda, lo demás** (Android `10c1090a`, con §14): el
  registro de pendientes, la cola y el botón en la galería, y los PDF y
  fotos de lienzo a demanda (§14.1, apagados también en Android). Con la
  política «Todos» del PC nada de eso hace falta para no perder archivos
  (M4 de la revisión: el PC es la copia que protege de la única copia), así
  que queda apagado a propósito. `variante1` ya está (abajo).
- **Anunciar `bases1`**: hecho el 23-dic-2026, ver «`bases1` anunciada».
- **Propiedades del sistema que viajan** (Android `20dee05c`, `b382d3cf`,
  `35c1f494`, «a medias» allí): Windows aún no tiene colecciones del sistema
  (PT9). Portado lo de la capa de datos que hace falta ya: el chat reservado
  «Mesa» (`pindesk_almacen::sistema`, `colMesa000000`) se reconoce, queda
  oculto en la lista de chats y sus documentos de esquema no salen como
  colecciones (el filtro de `RepositorioDeBasesAlmacen` de Android); y
  `propiedades` de `Mensaje` y de `Ficha` se conservan tal cual (`resto`), con
  el mismo SHA (la normalización de `kotlin.rs` deja los campos que no conoce
  y el canónico ordena). Pendiente con PT9 (int-colecciones):
  `LoPropioQueViaja` (leer y escribir lo propio, reducir el esquema, juntar a
  tres bandas), el uso de `MarcadorDeTarea` (ya portado, ver arriba) y la
  migración del archivo local.
- **Búsqueda desde SQLite encendida**: firmar en cada escritura, construir
  el índice de fondo (`entorno` de texto: aquí sería la versión de Unicode de
  `unicode-normalization`/`unicode-properties`), las firmas en memoria y
  `buscar_por_subcadena`; y que la búsqueda JSONL de Windows (hoy por
  principio de palabra, `codec::coincide`) pase a la subcadena de Android.
- **Marcador de tarea**: poner marcadores desde Windows (valores propios de
  una tarea en Colecciones) con la puerta y su aviso, cuando haya interfaz.
- El deshacer de la Mesa apunta en el historial como `local` (la interfaz
  llama a `aplicar`; `aplicar_como(…, DESHACER)` queda para int-colecciones),
  las pruebas de corte (S5) y medir en un portátil modesto (S6).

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

## Lo propio de las colecciones del sistema que viaja (Android 0.287.0)

`pindesk_almacen::lo_propio_que_viaja::LoPropioQueViaja` implementa
`pindesk_bases::sistema::AlmacenDeLoPropio` sobre el almacen
(`SitioEnElAlmacen`): el esquema propio de cada coleccion es un documento
`basedatos` (`fuente = "sistema:<n>"`) en el chat «Mesa» (`colMesa000000`), y
los valores van en `propiedades` del mensaje (`sistema:<n>`), del mensaje de la
lista (`sistema:tareas#<marcador>`) o de la ficha del chat (`sistema:chats`;
«Mensajes guardados» en la ficha de Mesa, `sistema:chats#guardados`). Igual que
Android: esquema a tres bandas con `registros::juntar`, valores clave a clave,
nunca un objeto vacio, marcas `pq` de propiedad borrada con 7 dias de gracia y
limpieza perezosa (50 por guardado), tareas movidas de lista (adoptadas), y la
migracion una sola vez de `<raiz>/mesa/sistema/<nombre>.json` (`.json.migrado`
al acabar; las tareas por posicion reciben marcador salvo que la puerta lo
impida, y entonces se aplaza). Falta: `filaEstable` (marcador al primer valor
de una tarea) y conectarlo a la interfaz cuando el PC ensene las colecciones
del sistema.

## `variante1`: el PC sirve la versión de pantalla (Android 0.287.0, §14.2)

`pindesk_sincro::variantes`: a un móvil que deja a demanda una foto pesada
del PC (cuando dirige él, con su política), el PC le contesta
`variante_dame` con un JPEG de 1.280 px de lado largo, calidad 82, girado
por su EXIF, de 2 MB como mucho, con su propio SHA y en trozos de 256 KB;
`{}` si no hay (no es una foto, ya es pequeña). La hace la aplicación
(`apps/pindesk/src/sincronizar/variantes.rs`, con `pindesk_codec::imagen`),
que la pone al arrancar: sin eso `variante1` no se anuncia. Caché en
`<raíz>/sincro/variantes/`, rehecha si cambia el original (tamaño y fecha),
como mucho 2 s haciendo variantes por conversación (después, «Variante: en
la próxima vuelta») y 200 MB (fuera las menos usadas). Solo dentro del grupo
y a quien la dijo; a una persona de un chat compartido, «No sé qué es». El PC
nunca la pide: con «Todos» no deja nada a demanda.

## Datos y sincronización de Android 0.288.0 (22-dic-2026)

`VERSION` sigue en 4. `bases1` se anuncia desde el 23-dic-2026 (abajo). No
cambia el formato de ningún archivo del usuario.

### Archivos enlazados (Mesa v3)

`pindesk_sincro::registros` (dos referencias son la misma si citan el mismo
`m`; una con datos no se cambia por la misma sin ellos, tampoco si solo cambió
un lado: los dos «Aviso a PT11») y la capa de datos de la papelera, los
rescates y el alcance de la sincronización. Nada que enlace una fila viva se
destruye; si las filas no se pueden leer, no se borra nada. Distinto de
Android:

- Borrar para siempre una base lleva su carpeta a la papelera de proyectos.
- Mientras el chat borrado está en la papelera puede haber dos copias del
  archivo enlazado: la suya y la que usa la base.
- `sinSoltar` no tiene uso en Windows.

### Sincronización rápida

- **Inventario por diferencias** (`diferencias`, capacidad `desde1`). Los dos
  lados tienen que decirla; con quien no la dice (Android 0.287.0, PC 0.25.28)
  se usa el inventario entero de siempre. También el entero ante cualquier
  duda: otra base, un cursor que no cuadra o un cambio que el diario no apuntó.
- **En el PC el diario apunta el cuaderno, no el mensaje.**
  `CambiadosDesde::sin_decir_cual` lo tiene en cuenta (`vista::DiscoPc`). Lo
  cambiado sale siempre de comparar con la base; el diario solo avisa de huecos.
- **Resúmenes de archivos recordados** (`resumenes`) y **dañado no es
  cambiado**: un archivo dañado por el disco no pisa la copia buena de los
  demás. En Windows solo se da por dañado si ningún programa lo tiene abierto
  para escribir.
- **Medidas de la vuelta** (`medidas`) y «Última vuelta» en Sincronizar.
- **`op1`** se retiró en Android antes de publicarse: nada que portar.
- Poner su fecha a lo que se descarga más tarde a demanda no hace falta: el PC
  lo baja todo solo.

### Lo que encontró la prueba de tres aparatos

`diario_de_verdad/tres_aparatos.rs` lleva operaciones al azar con semilla fija
entre tres aparatos (cortes, relojes movidos, copias restauradas, uno sin
`desde1`). El resultado por diferencias es el mismo que con el inventario
entero, pero encontró cuatro fallos anteriores a `desde1`, arreglados sin
cambiar nada en el cable:

- **Lo acordado es lo que viajó** (`Sesion::aplicar`, `mandar_archivo`), no lo
  que haya aquí al acabar: lo editado mientras se mandaba se daba por acordado
  y la vuelta siguiente lo pisaba con lo viejo. Android 0.288.0 tiene el mismo
  código (`Protocolo.kt`, `ahoraAqui[clave]` al final de `aplicar`).
- **Lo editado entre mirar y aplicar se junta** con lo que llega (`a_mitad.rs`),
  en los dos lados. Android 0.288.0 no lo tiene.
- **Lo devuelto de la papelera gana a la marca de ese mismo borrado**
  (`lo_devuelto_gana`): un aparato restaurado de una copia de cuando estaba
  borrado lo volvía a borrar en todos (quedaba en la papelera). La regla es la
  de `Diferencia.plan`, compartida con Android: si dirige un Android 0.288.0,
  aún puede pasar.
- **Un archivo citado en dos chats no va dos veces a la vez por trozos**
  (`Sesion::aplicar_lote`): con pasos distintos en cada chat, o distinto en
  los dos lados, el segundo paraba la vuelta («Sin trozos_pon»).

### Almacén, paso 8, fase A

El JSONL sigue siendo la verdad y queda byte a byte como antes.

- **En su sitio** (`IndicePorUid`, `EnSuSitio`): si una transacción solo cambia
  mensajes que ya estaban o añade nuevos, solo se rehacen esas líneas. Quitar,
  reemplazar la lista o tener códigos repetidos va por el camino entero.
- **La transacción lee siempre los bytes del cuaderno**, con su cerrojo, y los
  compara con los de la última vez; si son los mismos se ahorra entenderlos. No
  se fía del tamaño y la fecha.
- **`final_del_chat`** lee solo el final del archivo, por trozos de 64 KB.
- **`cambiar_uno`** está en el contrato y probado, pero la app aún no lo llama:
  los mensajes del chat se editan con `cuaderno::cambiar`, que ya cambia uno, y
  las colecciones ya usan `poner`.
- **SQLite**: `secure_delete` en `FAST`, y en `ON` cuando se quitan mensajes.
- **Colecciones**: aplicar una operación reutiliza las filas ya leídas y no
  copia todos los mensajes del chat.

Medido en Linux, sin optimizar (`tests/medidas_paso8.rs`, medianas, chat de
10.000 mensajes y base de 3.000 filas):

| | Antes | Ahora |
|---|---|---|
| Cambiar un mensaje | 397 ms | 34 ms |
| Añadir uno | 411 ms | 19 ms |
| El final del chat, sin nada en memoria | 161 ms | 0,4 ms |
| El chat entero, sin nada en memoria | 160 ms | 174 ms |
| Mesa: una celda y volver a leer | 367 ms | 143 ms |

Leer un chat entero por primera vez cuesta algo más (el índice y el resumen).

### Lo que no se porta

- **Lista de chats rápida** (`lista-de-chats.json`): en Windows la lista sale de
  `indice.json` y no lee los cuadernos.
- **Fase B** (SQLite como única verdad, abrir un chat por páginas), el buscador
  con firmas y su tabla `huellas` (apagado en Android) y el PDF de proyecto a
  demanda.
- La papelera dentro de la base de Android: aquí la papelera son archivos
  aparte y la sombra borra directamente.

## `bases1` anunciada (23-dic-2026)

El PC dice `bases1` en el saludo, como Android 0.289.0. `VERSION` sigue en 4.
Las reglas puras están en `bases1.rs`; lo que se recupera al actualizar, en
`recuperar.rs`; los archivos de solo lectura, en `solo_lectura.rs`; y el
enganche, en `para_el_par.rs`
(`ParaElPar`: un chat como lo ve el otro aparato), que usan quien dirige y
quien responde, con aparatos del grupo y con personas.

### Con quién se habla

| El otro | `propiedades` | Que falten al llegar | Filas |
|---|---|---|---|
| Dice `bases1` | viajan | es que se quitaron | registro a registro |
| PC 0.25.28 a 0.25.31 (dice `marcas1`, no `bases1`) | no se le mandan; las suyas se suman | no las borra | registro a registro, como hasta ahora |
| Android sin `bases1` | no se le mandan | no las borra | por párrafos si dirige él; lo que pierda se rescata |

Es la regla de Android. Al principio este PC sí se las mandaba a los PC sin
actualizar, que las conservan, pero la prueba de tres aparatos encontró que así
se perdían: un Android 0.289.0 toma las que trae un PC sin `bases1` por todas las
que hay, y borra las que aún no habían viajado. Efecto a la vista: un PC sin
actualizar deja de enseñar las `propiedades` de los mensajes que se sincronicen
con uno al día, y las recupera al actualizarse. Y quitar una en el PC sin
actualizar no la quita en los demás.

### La primera vez

Dos aparatos con cosas acordadas de antes: esa base sirve igual para las filas
(el resumen no cambia), así que no hay duplicados ni vuelve lo borrado. Para
las `propiedades` no: pudo darse por acordado algo que el otro nunca guardó.
`sincro/bases1/<aparato>.json` (no viaja) apunta en qué chats se cerró ya una
vuelta con `bases1` en los dos. Hasta entonces, que falten no las borra, y ni
el cursor ni las diferencias valen: cada chat se mira entero una vez. Si uno
vuelve a la versión de antes, se desapunta.

**Lo que un Android le quitó al PC antes de actualizarse** (`recuperar.rs`). El
PC de antes guardaba los mensajes que Android le mandaba sin `propiedades`. Al
actualizarse, el primer aparato con el que se veía tomaba esa falta por un
borrado, y se perdían en todos. Ahora:

- La primera vez que esta versión mira un chat, antes de decirle nada a nadie,
  devuelve a los mensajes y al proyecto las que tengan en lo último acordado
  con **cualquiera** de los demás. Quedan escritas en el PC, así que el orden da
  igual.
- **Una sola vez por chat** (`sincro/recuperado.json`, no viaja): lo que se
  quite después no vuelve, aunque otro aparato aún lo traiga.
- Lo recuperado puede ser viejo. En la primera vuelta con cada aparato, lo que
  él no tenía acordado y no se puso aquí no se le enseña: si tiene otro valor,
  gana el suyo; si no tiene ninguno, le llega en otra pasada al final de esa
  misma vuelta (si dirige este PC) o en la siguiente.

### Lo demás

- **Lo que se guarda distinto de como llegó** (un rescate, unas `propiedades`
  conservadas, los permisos, lo tocado a mitad) deja lo que llegó como objeto
  de la base. Sin él, la vuelta siguiente juntaría sin base.
- **Colecciones de solo lectura**: lo de quien no puede editar no entra, no se
  manda, no cambia el proyecto y no borra la colección (la recupera). Nadie se
  da permisos a sí mismo. Tampoco cambia sus **archivos** (adjuntos y lo
  dibujado encima), ni dirigiendo ni respondiendo, por trozos, enteros o por
  parches: se contesta «saltado», que no para su vuelta. Un lector sí puede
  darle a otro lector lo que le falta, y devolverle al dueño un adjunto que
  perdió. Los chats corrientes y los compartidos no tienen lectores: igual que
  antes. Android 0.289.0 no mira los archivos.
- **Archivo reescrito con el mismo tamaño y su fecha de antes**: el barrido del
  diario solo lo veía si pasaba a menos de 3 s de escribirse. Ahora `huellas.tsv`
  lleva también la fecha de cambio del disco (`ChangeTime` en NTFS, `ctime` en
  Unix). Si solo se movió esa, se compara el CRC. Las huellas de antes no la
  llevan y se dan por buenas: actualizar no obliga a mirar nada. En FAT y exFAT
  no hay fecha de cambio y queda como antes.
- **Nube**: no negocia `bases1`; que falten las `propiedades` no las borra. Los
  documentos se juntan desde lo último que se supo de la nube
  (`sincro/nube/bases/<chat>.json.gz`): antes, sin base, lo quitado volvía.

### Distinto de Android

- **Salir de una colección ajena** (`salirDeColeccion`) no está: si un lector
  la borra en el PC, vuelve en la vuelta siguiente. El PC sí le pide `volver` al
  móvil que salió y ahora tiene permiso.
- El **historial por fila** no apunta lo que llega por sincronización.
- El rescate no se hace con los PC de antes: ya juntan por registros.
- Lo que trae un PC de antes se **suma** a las `propiedades` de aquí; Android las
  cambia por las suyas.

### Límites conocidos

- Una celda quitada en un aparato puede volver si otro la tenía y esos dos
  nunca la habían acordado entre sí, o si una vuelta cortada o una copia
  restaurada dejan a los dos sin base común. Es la regla de siempre: sin base,
  se junta todo. En Android es igual.
- Un Android sin `bases1` al que se le toca una fila justo mientras recibe otra
  versión puede perder lo que llegaba. Es cosa de ese aparato.
- Mientras quede un PC sin actualizar junto a un Android, el PC puede darle al
  móvil un valor viejo como si fuera un cambio. Se acaba al actualizarlo.
- Dos aparatos que se ven con valores distintos de lo mismo y nunca lo acordaron
  entre sí (el cambio le llegó a uno por un tercero): queda uno de los dos
  valores, el mismo en todos, y puede ser el viejo. Es la regla de siempre para un
  choque sin base; no se pierde la propiedad. Vale también para la **celda de una
  fila** y para cualquier otro campo de una base de datos.
- Lo que se quitó en un móvil **antes** de actualizar el PC puede volver una vez:
  el PC recupera las `propiedades` que recuerda y no puede saber si faltan porque
  se las quitó un Android al mandárselas o porque el usuario las quitó. Quitarlas
  otra vez, con el PC ya actualizado, es definitivo.
- Si el usuario quitó todas las `propiedades` de un mensaje en el PC de antes y
  lo actualiza sin haber sincronizado, vuelven. Entre perder y repetir, se
  repite.
- La 0.25.32 daba por cerrada una vuelta con `bases1` cuando un Android se ponía
  al día con un solo lienzo. Esas marcas ya no cuentan (`Acuerdo::leer`), pero lo
  que se borrara por ellas no se recupera solo: no se distingue de lo quitado a
  propósito. Vuelve si el PC se ve con un aparato que aún lo tenga antes de que
  ese se vea con uno que ya lo perdió; si no, está en las copias «Antes de
  sincronizar» del móvil. Y lo quitado a propósito en un chat con marca falsa
  que el PC aún no hubiera mirado entero puede volver una vez.
- Un aparato que vuelve a una versión que no conoce las `propiedades`, reescribe
  sus mensajes y se actualiza otra vez **sin sincronizar entre medias** las
  borra en los demás.

### Pruebas

`diario_de_verdad/bases.rs` (los casos de `ColeccionesEnLaSincroTest`, el PC de
antes y la primera vez, dirigiendo cada uno), `bases1::pruebas` (200 escenarios
de `ParesAntiguosTest`), `nube/pruebas.rs`, `compartidos_de_verdad.rs`, el
almacén de verdad del PC en `sincronizar_con_el_movil.rs`, y
`tres_aparatos/actualizar.rs` (actualizar un PC con móviles 0.289.0 delante, en
todos los órdenes; cada aparato hace lo de su versión, también el PC 0.25.31), y
`diario_de_verdad/tres_aparatos.rs`: `filas_a_la_vez` (la misma fila en columnas
distintas, celdas y filas quitadas, uno o dos aparatos sin `bases1` que se
actualizan a mitad) y las dos de antes, ahora con versiones mezcladas. Las
largas llevan `#[ignore]`; `PINDESK_PRIMERA` y `PINDESK_SEMILLAS` las reparten
en varios procesos.
