# 04. `.mpp` (MPP9/12/14): tareas, recursos, asignaciones y vínculos

Este documento dice qué registros de cada tabla son válidos, qué bits del meta se usan y cómo se obtienen los datos
que no son simples campos. Presupone los documentos 02 (bloques) y 03 (mapa de campos y tipos).

Las reglas de selección de registros de este documento están formuladas sobre los **indicadores del meta** y se han
comprobado con un lector de prueba contra las respuestas de referencia de 579 archivos (8696 tareas contando las nulas,
3271 recursos, 7829 asignaciones); las pocas discrepancias se explican en cada sección.

## 1. Tareas: qué registros valen

Flujos: «TBkndTask» / «FixedMeta» (elementos de 47 bytes), «FixedData», «Fixed2Meta» y «Fixed2Data» (MPP12/14),
«VarMeta», «Var2Data». En MPP9 el «FixedData» de tareas puede estar cifrado (documento 02, § 3).

Se recorren los elementos de «FixedMeta» en orden. Para cada uno, con sus indicadores (u32 del offset 0) y su offset:

1. Los **tres primeros** elementos se saltan (cabeceras internas).
2. Offset fuera del flujo: se ignora.
3. Bit `0x02` (**eliminada**): se ignora. (El registro sigue ahí con los datos viejos; no debe mostrarse.)
4. Bit `0x04` (**registro corto**): es una **tarea nula** (§ 6). El registro contiene el ID único (`i32` en el offset
   0) y el ID (`i32` en el offset 4).
5. En otro caso es un **registro completo**: se leen sus campos con el mapa. El bloque fijo 1 es el registro de
   «Fixed2Data» al que apunta el elemento del mismo índice de «Fixed2Meta».

Sobre los registros completos:

- **ID único** e **ID** se leen por el mapa (ID de campo 86 y 23).
- **Truncados**: si el registro mide menos que el tamaño necesario del bloque 0, en MPP9 se descarta; en MPP12 se
  descarta salvo que sea la tarea de ID único 0; en MPP14 se completa con ceros y se lee.
- **Repetidos**: si dos registros completos tienen el mismo ID único, se usa el primero y se ignoran los demás. (En
  las muestras donde ocurre —`bug1.mpp`, `mpp9calendar.mpp`, `assignment/assignment-deletion/sf248.mpp`— las copias son idénticas.)
- **Restos sin datos**: un registro completo que **no tiene nombre** (no hay dato variable de nombre) y cuyo ID único
  **no aparece en «VarMeta»** es un resto de una tarea borrada y se descarta, **salvo el de ID único 0**, que es la
  tarea de resumen del proyecto y se conserva aunque no tenga nombre (pasa en archivos de Project 2000 y 2002).
- **Sin nombre pero con datos**: si no tiene nombre y además no tiene comienzo ni fin (o los tiene en la fecha
  «vacía»), se trata como tarea nula con el ID y el ID único del registro. Si tiene fechas, es una tarea de nombre
  vacío.

Contradicción conocida: en `assignment/assignment-deletion/sf248.mpp` (un archivo MPP14 muy editado, con 30 registros eliminados) quedan
cuatro registros completos sin nombre y sin datos variables (ID únicos 75, 76, 85 y 87). La regla de arriba los
descarta todos y deja las dos tareas reales («Task1» y «Task2») con ID 1 y 2. La implementación de referencia conserva
uno de ellos (el 87) como tarea sin nombre y deja un hueco en la numeración (ID 2, 3 y 4). Se considera más correcto
el resultado de esta especificación.

## 2. ID y orden de las tareas

- **MPP9**: el ID es el campo ID del registro. El orden de la tabla es el de ID creciente.
- **MPP12 y MPP14**: el campo ID del registro **puede estar desactualizado** (Project no lo reescribe al borrar o
  insertar filas). El orden verdadero lo da una **clave de posición**: un `f64` en el **offset 16 del registro de
  «Fixed2Data»** (bloque fijo 1). Las claves no son consecutivas (1, 3, 5, 7, 10…; al insertar una fila entre dos,
  Project le da un valor intermedio, como 20,65625).

  Numeración: se ordenan las tareas no nulas por clave creciente. El contador de ID empieza en 0 si existe la tarea
  de ID único 0, y en 1 si no. Se recorren en orden asignando a cada una el siguiente ID libre; **las tareas nulas
  conservan el ID que traen**, de modo que cuando el contador llega al ID de una nula, esa nula ocupa ese número y el
  contador sigue. Una tarea sin registro de «Fixed2Data» se ordena por su campo ID.

Ejemplo verificado (`task/task-deletion/task-deletion2-project2007-mpp12.mpp` y su gemelo `…2010-mpp14.mpp`): los
registros vivos tienen campo ID 0, 2, 4, 6 y 9, claves 1, 3, 5, 7 y 10, y hay una nula con ID 4. Resultado: ID 0, 1, 2,
3; la nula queda en el 4; la última tarea recibe el 5. Con esta regla coinciden los ID de todas las tareas de todas las
muestras MPP12/MPP14 (salvo `sf248.mpp`, por lo dicho en § 1).

Si dos tareas nulas reclaman el mismo ID, se conserva una sola.

## 3. Bits del meta de tareas

En el elemento de «FixedMeta» (47 bytes). «Byte *n*» es el byte en el offset *n* del elemento; «palabra en *n*» es el
u32 little-endian que empieza en el offset *n*.

**Hito**

| Versión | Dónde |
|---|---|
| MPP9, MPP12, MPP14/2010 | byte 8, máscara `0x20` |
| MPP14/2013+ | byte 10, máscara `0x02` |

**Marca1 … Marca20** (campos personalizados de tipo sí/no)

| Versión | Dónde |
|---|---|
| MPP9 y MPP12 | 20 bits consecutivos a partir del **bit 5 del byte 37**: Marca1 = byte 37 máscara `0x20`; Marca2 = `0x40`; Marca3 = `0x80`; Marca4 = byte 38 máscara `0x01`; … Marca11 = byte 38 `0x80`; Marca12 = byte 39 `0x01`; … Marca20 = byte 40 `0x01` |
| MPP14/2010 | palabra en 35: Marca*n* = bit (5 + *n*), es decir Marca1 = `0x40`, Marca2 = `0x80`, … Marca20 = `0x02000000` |
| MPP14/2013+ | Marca1…10: palabra en 24, bit *n* (Marca1 = `0x02`, … Marca10 = `0x400`). Marca11…20: palabra en 33, bit (*n* − 10) (Marca11 = `0x02`, … Marca20 = `0x400`) |

En el elemento de «Fixed2Meta» (solo MPP14), palabra en el offset 8:

| Dato | MPP14/2010 | MPP14/2013+ |
|---|---|---|
| Tarea **activa** | máscara `0x04` | máscara `0x40` |
| Tarea **programada manualmente** | máscara `0x08` | máscara `0x80` |

Si el elemento de «Fixed2Meta» falta o mide menos de 12 bytes: activa y automática. En MPP9 y MPP12 todas las tareas
son activas y automáticas (las tareas manuales e inactivas nacieron con Project 2010).

Los demás valores de sí/no que el producto usa (resumen, crítica) no se leen: se calculan (documento 08).

Verificación: hito, 8577 tareas; marcas, las 20 tareas «Flag*n*» de cada uno de los 13 archivos de
`generated/task-flags` (Project 2003 a 2019, formatos MPP9, MPP12 y MPP14): en cada tarea sale exactamente la marca de
su nombre. Manual/automática: decide correctamente comienzo, fin y duración de 2779 tareas MPP14 (§ 4).

## 4. Comienzo, fin y duración de la tarea

**MPP9 y MPP12**: campos Comienzo (ID 35), Fin (36) y Duración (29), con la unidad del campo 181.

**MPP14**: hay tres juegos de valores.

| Juego | Comienzo | Fin | Duración | Dónde suele estar |
|---|---:|---:|---:|---|
| «Programado» (lo que calcula Project) | 35 | 36 | 29 (unidad: 181) | bloque fijo 0 |
| «Del usuario» | 1283 | 1284 | 1288 (unidad: 1289) | bloque fijo 1 |
| Textos de una tarea manual | 1285 | 1286 | 1287 | datos variables |

Reglas:

- Tarea **automática**: comienzo, fin y duración son los **programados**. Si alguno falta, se usa el «del usuario».
- Tarea **manual**: comienzo y fin son los «del usuario» (1283, 1284); si alguno falta, el programado. La duración es
  la **duración manual** (1288) con su unidad (1289).
- En una tarea manual el usuario puede haber escrito texto libre en lugar de fechas («por definir»): entonces 1283/1284
  no tienen valor y el texto está en 1285/1286/1287. El producto usa las fechas programadas en ese caso y recuerda
  que la tarea «tiene textos» (influye en el cálculo de crítica, documento 08, § 4).

Verificación: con estas reglas coinciden comienzo, fin y duración de las 8629 tareas con nombre de las muestras; de
ellas, 1131 automáticas y 1648 manuales en MPP14.

Ajustes heredados de la práctica, **sin muestra que los ejercite** (se aplican después de lo anterior; ninguna muestra
cambia de resultado con o sin ellos):

- Restricción «lo más tarde posible»: si el comienzo es anterior al comienzo tardío, se toma el comienzo tardío; lo
  mismo con el fin y el fin tardío.
- Restricciones «no comenzar después del» y «no finalizar después del»: si el fin resulta anterior al comienzo, se
  toma el fin tardío.

## 5. Recursos

Flujos: «TBkndRsc» / «FixedMeta» (37 bytes por elemento), «FixedData», «Fixed2Meta» (49 en MPP12; 50 o 51 en MPP14),
«Fixed2Data», «VarMeta», «Var2Data». «FixedData» y «Fixed2Data» pueden estar cifrados.

Registros válidos:

1. Se saltan los tres primeros elementos (cabeceras) y los que tengan los bits `0x02` (eliminado) o `0x04` (corto).
2. El registro debe medir al menos el tamaño necesario del bloque 0.
3. El ID único y el ID se leen por el mapa (ID de campo 27 y 0).
4. Solo son recursos los registros cuyo ID único **aparece en «VarMeta»**. Consecuencia: el recurso de ID único 0,
   que Project crea en todos los archivos y no tiene nombre, queda fuera cuando no tiene datos variables (es lo normal).
5. Repetidos: en MPP9 vale el último registro con ese ID único; en MPP12/14, el primero.

**Tipo de recurso** (bits del meta):

| Versión | Es de **trabajo** si… | Si no es de trabajo |
|---|---|---|
| MPP9 | byte 9 de «FixedMeta», máscara `0x02` | material |
| MPP12, MPP14/2010 | byte 9 de «FixedMeta», máscara `0x02` | **costo** si el byte 8 de «Fixed2Meta» tiene `0x10`; si no, material |
| MPP14/2013+ | byte 12 de «FixedMeta», máscara `0x10` | costo si el byte 8 de «Fixed2Meta» tiene `0x10`; si no, material |

**Marca1 … Marca20 del recurso**

| Versión | Dónde |
|---|---|
| MPP9, MPP12, MPP14/2010 | palabra en 28 de «FixedMeta»: **Marca10 = `0x20`**; Marca1…9 = `0x40`, `0x80`, … `0x4000` (bit 5 + *n*); Marca11…20 = `0x8000` … `0x01000000` (bit 4 + *n*) |
| MPP14/2013+ | palabra en 19: Marca10 = `0x40`; Marca1…9 = `0x80` … `0x8000` (bit 6 + *n*). Palabra en 24: Marca11…20 = `0x80` … `0x10000` (bit *n* − 4) |

(Obsérvese que la Marca10 va **antes** que la Marca1.)

Campos: tabla del documento 03, § 7.2. El calendario propio del recurso se obtiene de la tabla de calendarios
(documento 05, § 2). Las notas son RTF (§ 10).

Verificación: tipo, 3270 de 3271 recursos (la excepción es el recurso 31 de `resourceFlags-mpp14Project2013.mpp`, que
la referencia da como trabajo y estos bits como costo; sin explicación). Marcas: los 20 recursos «Flag*n*» de cada
uno de los 10 archivos de `generated/resource-flags`, incluida la Marca10 en MPP14/2010.

## 6. Tareas nulas

Una fila en blanco de la tabla de tareas. Hay dos formas:

- **Registro corto** (bit `0x04` del meta): 8 bytes en MPP9, 16 en MPP12/14. Contiene ID único (offset 0) e ID
  (offset 4), ambos `i32`; el resto son ceros o basura.
- **Registro completo sin nombre y sin fechas** (§ 1).

Una tarea nula no tiene nombre, fechas ni nivel; solo ocupa un número de ID. No participa en la jerarquía (no es madre
ni hija de nadie), no puede tener vínculos ni asignaciones, y nunca es crítica. En el modelo de salida va marcada como
nula y el producto no la dibuja.

Verificación: `mpp9nulltasks.mpp`, `mpp12nulltasks.mpp`, `mpp14nulltasks.mpp`: tareas 0, 1, 3, 4, 6 y 8 con datos;
nulas con ID único = ID = 2, 5 y 7.

## 7. Vínculos entre tareas

Flujos: «TBkndCons» / «FixedMeta» (10 bytes por elemento), «FixedData» (registros de **20 bytes**; puede estar
cifrado). No hay cabeceras.

Un elemento del meta vale si sus dos primeros bytes (u16 en el offset 0) son 0; cualquier otro valor indica un vínculo
eliminado. El offset del registro es el `i32` del offset 4.

Registro:

| Offset | Tamaño | MPP9, MPP12, MPP14/2010 | MPP14/2013+ |
|---:|---:|---|---|
| 0 | 4 | ID único del vínculo | igual |
| 4 | 4 | ID único de la **predecesora** | igual |
| 8 | 4 | ID único de la **sucesora** | igual |
| 12 | 2 | Tipo: 0 FF, 1 FC, 2 CF, 3 CC | igual |
| 14 | 2 | Unidad de la posposición (código del documento 03, § 5) | — (ver abajo) |
| 16 | 4 | Posposición (`i32`, décimas de minuto; negativa = adelanto) | — |
| 14 | 4 | — | Posposición (`i32`) |
| 18 | 2 | — | Unidad de la posposición |

Reglas:

- Se descarta el vínculo si la predecesora o la sucesora valen 0, si son la misma tarea, o si alguna no existe entre
  las tareas leídas.
- Un tipo desconocido se toma como FC.
- La posposición se convierte como una duración (documento 03, § 4) con su unidad; código de unidad no reconocido =
  días. Una posposición en porcentaje (unidades 19 y 20) se guarda como el número tal cual (porcentaje de la duración
  de la predecesora).
- Entre las mismas dos tareas puede haber más de un registro; si dos coinciden en predecesora, sucesora, tipo y
  posposición, se deja uno.
- Se descarta el vínculo de una **tarea resumen hacia una de sus propias subtareas** (directas o indirectas): Project
  no lo permite y, cuando aparece, es un resto. **(Sin muestra que lo ejercite.)**

Verificación: los conjuntos (predecesora, tipo) de las 8696 tareas coinciden con la referencia, y 467 posposiciones
(95 distintas de cero en días y 28 en semanas). Todas las muestras con posposición tienen 480 minutos por día, así que
no se pudo distinguir si la conversión a días usa los minutos por día del proyecto o el valor fijo 480; se especifica
la primera opción.

## 8. Asignaciones

Flujos: «TBkndAssn» / «FixedMeta» (34 bytes por elemento), «FixedData», «Fixed2Meta» (53), «Fixed2Data» (registros de
48 bytes), «VarMeta», «Var2Data». Los datos fijos pueden estar cifrados. No hay cabeceras.

Registros válidos:

1. El primer **byte** del elemento meta debe ser 0 (`0x02` = asignación eliminada).
2. El registro empieza en el offset del meta y mide 110 bytes en MPP14 y 142 en MPP9/MPP12 (o lo que diga el tamaño
   necesario del bloque 0 según el mapa, si es mayor; un registro más corto se completa con ceros).
3. El ID único (campo 0) debe **aparecer en «VarMeta»**.
4. La tarea (campo 1) debe existir entre las tareas leídas.
5. Si el recurso (campo 2) no existe entre los recursos leídos —incluido el valor −65535, que significa «sin
   recurso»—, la asignación se conserva **sin recurso**.
6. Solo se admite una asignación por par (tarea, recurso): las repeticiones se descartan.

Campos: documento 03, § 7.3. El bloque fijo 1 de la asignación es el registro de 48 bytes de «Fixed2Data» en la misma
posición ordinal que el registro de «FixedData».

Verificación: 579 archivos, 7829 asignaciones; coinciden los pares (tarea, recurso) y las unidades. Las dos muestras
donde importa la regla 3 son `deleted-resource-assignments-mpp14-project2013.mpp` y `sf248.mpp`.

## 9. Jerarquía, proyectos insertados y tareas externas

### 9.1. Madre de cada tarea

El campo **«Parent Task Unique ID»** (ID 160, entero32; por defecto en el bloque fijo 0, offset 36 en MPP9, MPP12 y
MPP14/2010, y offset 142 en 2013+) contiene el ID único de la tarea madre:

- −1 en la tarea de resumen del proyecto (ID único 0);
- 0 en las tareas de primer nivel (su madre es la tarea de resumen del proyecto);
- el ID único de la tarea resumen que las contiene, en las demás.

El campo **«Outline Level»** (ID 85, entero16) da el nivel: 0 la tarea de resumen del proyecto, 1 el primer nivel,
etc.

Verificación: en las 8577 tareas con nombre de las muestras, este campo coincide con la madre que la referencia deduce
del nivel de esquema.

La jerarquía también puede reconstruirse solo con el orden de ID y el nivel de esquema (documento 08, § 5), que es el
método obligado en MPX y MSPDI; en `.mpp` se recomienda usar el campo 160 y, si falta o apunta a una tarea
inexistente, recurrir al nivel.

Una tarea es **resumen** si alguna otra tarea la tiene por madre.

### 9.2. Proyectos insertados (subproyectos)

Una tarea que representa un proyecto insertado tiene valor distinto de cero en el campo **«Subproject Tasks Unique ID
Offset»** (ID 458, entero32, en datos variables): es el desplazamiento que Project suma a los ID únicos de las tareas
de ese subproyecto (8 388 608 para el primero, 12 582 912 para el segundo…). Esas tareas se marcan como **resumen**
aunque en el archivo no tengan subtareas (las subtareas están en el otro archivo, que no se lee).

Verificación: `mpp9subproject.mpp` y `mpp14subproject.mpp`: las tareas 2 («SubprojectA-9») y 3 («SubprojectB-9»)
traen 8 388 608 y 12 582 912 y la referencia las da como resumen; la tarea 1 («Normal Task») no trae el campo.

Los detalles del subproyecto (ruta del archivo, etc.) están en la propiedad 37748898 del proyecto, un bloque con una
tabla de offsets de 4 bytes y registros de varios tipos; el producto no los necesita y su estructura no se
especifica.

### 9.3. Tareas externas

Una tarea «fantasma» que representa a una tarea de otro proyecto (el otro extremo de un vínculo entre proyectos)
tiene distinto de cero el campo **«Subproject Task ID»** (ID 255, entero32, datos variables). Se leen como tareas
normales; no se marcan como resumen. **(Sin verificar con muestras.)**

## 10. Notas (RTF)

El campo Notas (tareas: ID 15; recursos: ID 20; asignaciones: ID 71) es un texto de **8 bits** terminado en nulo. En
MPP9/12/14 casi siempre es **RTF** (empieza por `{\rtf`); si no empieza así, es texto plano en la página de códigos de
Windows (1252 por defecto).

Ejemplo real (`mpp14task.mpp`, tarea 1):
`{\rtf1\ansi\ansicpg1252\deff0\deflang1033{\fonttbl{\f0\fswiss\fprq2\fcharset0 Arial;}}` … `\viewkind4\uc1\pard\f0\fs16
Notes Example\par` … `}` → texto «Notes Example».

Para obtener el texto plano hace falta un intérprete mínimo de RTF con estas reglas:

| Elemento | Tratamiento |
|---|---|
| `{` y `}` | Abren y cierran un grupo. El estado (si se está saltando texto, y el valor de `\uc`) se guarda al abrir y se restaura al cerrar |
| `{\*` … `}` | Grupo de destino opcional: se salta entero |
| Grupos que empiezan por `\fonttbl`, `\colortbl`, `\stylesheet`, `\info`, `\pict`, `\object`, `\header`, `\footer`, `\listtable`, `\listoverridetable`, `\rsidtbl`, `\generator`, `\themedata`, `\datastore`, `\filetbl`, `\revtbl`, `\xmlnstbl`, `\latentstyles`, `\colorschememapping` | No son texto: se saltan enteros |
| `\par`, `\line`, `\row` | Salto de línea |
| `\tab`, `\cell` | Tabulador |
| `\'hh` | Un byte con valor hexadecimal `hh`, en la página de códigos del documento (`\ansicpgN`; 1252 si no se indica). Varios seguidos forman un carácter en páginas de dos bytes |
| `\uN` | El carácter Unicode N (si N es negativo, se le suman 65 536). Después hay que **saltar** tantos caracteres de reserva como indique el último `\ucN` vigente (1 por defecto); un `\'hh` cuenta como uno |
| `\ucN` | Fija cuántos caracteres de reserva siguen a cada `\u` |
| `\\`, `\{`, `\}` | Los caracteres `\`, `{`, `}` literales |
| `\~` | Espacio de no separación |
| `\_` | Guion |
| `\emdash`, `\endash`, `\bullet`, `\lquote`, `\rquote`, `\ldblquote`, `\rdblquote` | —, –, •, ‘, ’, “, ” |
| Cualquier otra palabra de control (letras, y opcionalmente un número con signo) | Se ignora. Un espacio justo después de la palabra de control es su separador y no forma parte del texto |
| Saltos de línea del propio RTF (CR, LF) | Se ignoran |
| Cualquier otro carácter | Texto |

Al final se quitan los espacios y saltos de línea del final. Una nota que queda vacía equivale a «sin nota». Hay que
limitar la profundidad de grupos (por ejemplo a 512) para no desbordar con archivos dañados.

## 11. Hipervínculo de la tarea

El campo «Hyperlink Data» (ID 215, datos variables) es un bloque binario:

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 4 | Tamaño total del bloque |
| 4 | 8 | Desconocido |
| 12 | … | Cuatro elementos seguidos |

Cada elemento: `u32` longitud *L* del texto en bytes (incluido el terminador), `u32` número de orden (0 a 3), `u32`
con valor 12, y *L* bytes de texto UTF-16LE terminado en nulo. Los cuatro textos son, por orden: **texto a mostrar**,
**dirección**, subdirección y sugerencia en pantalla. Un texto vacío ocupa 2 bytes (solo el terminador).

Ejemplo (`mpp14task-from2013.mpp`, tarea 1, bloque de 160 bytes): el primer texto empieza en el offset 24 y el segundo
en el 84, ambos `http://www.steelray.com`; los otros dos están vacíos.

Para el modelo de salida, el hipervínculo de la tarea es la dirección; si está vacía, el texto a mostrar. (El lector
actual hace lo contrario: da preferencia al texto a mostrar.)

## 12. Otros datos de la tarea

- **Calendario de la tarea**: campo «Calendar Unique ID» (ID 401); −1 (o un calendario inexistente) = sin calendario
  propio (usa el del proyecto).
- **Porcentaje completado** (32) y **porcentaje de trabajo completado** (33): enteros 0–100.
- **Holgura libre** (21): duración con la unidad del campo 181. La holgura total no se guarda (documento 08).
- **Prioridad** (25): 0–1000.
- **Fecha límite** (437), **fecha de restricción** (18) y **tipo de restricción** (17).
- **EDT** (16): texto. Si ninguna tarea del archivo tiene EDT, se genera (documento 08, § 5).
- **Líneas base**: para cada línea base 0…10 se leen comienzo, fin, duración, trabajo y costo (ID en el documento 03,
  § 7.1). En MPP14, si falta el comienzo, el fin o la duración «definitivos» se usa el «estimado» correspondiente. Una
  línea base sin ningún dato (sin fechas ni duración, trabajo 0 y costo 0) no existe.

Verificación de líneas base: comienzo y fin de la línea base 0 de 8577 tareas.
