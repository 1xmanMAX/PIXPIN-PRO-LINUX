# Formatos de MS Project y Primavera: especificación para un lector propio

Este conjunto de documentos describe, como **hechos del formato**, lo que hace falta para escribir desde cero un
lector de:

- `.mpp` y `.mpt` de Microsoft Project 98 (MPP8), 2000–2003 (MPP9), 2007 (MPP12) y 2010–2024 (MPP14);
- MSPDI (el XML de Project);
- MPX (el formato de texto de Project 4.0/98);
- XER (la exportación de texto de Primavera P6).

Está pensado para que quien implemente **no necesite mirar ningún lector existente**. No contiene código ni
seudocódigo: solo estructuras, valores, reglas y tablas. Cuando una regla viene de observar archivos y no de
documentación publicada, se dice; cuando algo no se pudo comprobar con una muestra, se marca **(sin verificar)**.

## Los documentos

| N.º | Archivo | Contenido |
|---|---|---|
| 00 | `00-LEEME.md` | Este índice, convenciones y glosario |
| 01 | `01-contenedor-cfb.md` | El archivo compuesto (CFB/OLE2) y los conjuntos de propiedades (resumen del documento) |
| 02 | `02-mpp-estructura.md` | Carpetas y flujos de un `.mpp` por versión; bloques Props, datos variables y datos fijos; contraseña |
| 03 | `03-mpp-campos.md` | Mapa de campos, tipos de almacenamiento, fechas, duraciones, unidades, costos, tasas |
| 04 | `04-mpp-tareas-recursos-asignaciones.md` | Registros de tareas, recursos, asignaciones y vínculos de MPP9/12/14: bits, tareas nulas, orden, jerarquía, subproyectos, notas |
| 05 | `05-mpp-calendarios.md` | Calendarios, semanas laborales, excepciones y excepciones periódicas |
| 06 | `06-mpp-campos-personalizados.md` | Campos personalizados, alias, códigos de esquema y listas de valores |
| 07 | `07-mpp8-project98.md` | Project 98 (MPP8), que es distinto de los demás |
| 08 | `08-calculos.md` | Lo que Project no guarda: tiempo laborable, holgura total, tarea crítica, jerarquía y numeración |
| 09 | `09-mspdi.md` | MSPDI (XML) |
| 10 | `10-mpx.md` | MPX: registros, delimitadores y tablas de palabras por idioma |
| 11 | `11-xer.md` | Primavera XER: tablas, calendarios, fechas, avance y holguras |
| 12 | `12-modelo-de-salida.md` | Los datos que espera el producto y sus convenciones |
| 13 | `13-plan-de-pruebas.md` | Qué muestra ejercita qué, y qué resultado esperar |
| A | `anexo-a-campos.md` | Tablas completas de identificadores de campo y ubicaciones por defecto |
| B | `anexo-b-respuestas.md` | Respuestas conocidas de archivos de muestra, para autocomprobarse |
| — | `PROCEDENCIA.md` | De dónde salió cada parte y la declaración de que no hay código |

Orden de lectura sugerido para el `.mpp`: 01 → 02 → 03 → 04 → 05 → 06 → 08; después 07. Los formatos de texto
(09, 10, 11) son independientes entre sí, pero todos usan 08 y 12.

## Convenciones de estos documentos

- Todos los enteros de los formatos binarios son **little-endian** (el byte menos significativo primero), salvo que se
  diga otra cosa. `u8`, `u16`, `u32`, `u64` son enteros sin signo de 1, 2, 4 y 8 bytes; `i16`, `i32`, `i64`, con signo;
  `f64` es un real IEEE 754 de doble precisión (8 bytes).
- Los **desplazamientos** («offset») se cuentan en bytes desde el principio de la estructura de la que se habla, empezando
  en 0, y se escriben en decimal salvo que lleven `0x`.
- «Bit 0» es el menos significativo. Una **máscara** como `0x20` aplicada a un byte selecciona su bit 5.
- **UTF-16LE**: texto Unicode de dos bytes por unidad, byte bajo primero. Salvo indicación, las cadenas de un `.mpp`
  terminan en una unidad `0x0000` (o en el final del bloque, lo que llegue primero).
- Los nombres de carpetas y flujos se escriben entre comillas angulares; el carácter `␠` representa un espacio y
  `\x01`, `\x05` un carácter de control con ese código.
- «Versión del archivo» es el formato (MPP8, MPP9, MPP12, MPP14). «Versión de la aplicación» es el programa que lo
  guardó (8 = Project 98, 9 = 2000, 10 = 2002, 11 = 2003, 12 = 2007, 14 = 2010, 15 = 2013, 16 = 2016 y posteriores,
  incluidos 2019, 2021 y 2024). Un mismo formato puede venir de varias aplicaciones (Project 2016 guarda MPP14, MPP12 y
  MPP9), y eso cambia detalles: se indica en cada sitio.

## Glosario

| Término | Significado |
|---|---|
| ID | El número de fila visible de una tarea o recurso en Project (1, 2, 3…). Cambia si se reordena. |
| ID único (UID) | El número permanente de una tarea, recurso, asignación o calendario. No cambia nunca dentro del archivo. |
| EDT (WBS) | Código de la estructura de desglose del trabajo: texto como `1.2.3`, editable por el usuario. |
| Número de esquema | Código `1.2.3` que sale solo de la posición en la jerarquía. |
| Nivel de esquema | Profundidad en la jerarquía: 1 = primer nivel; 0 = la tarea de resumen del proyecto. |
| Tarea de resumen del proyecto | La tarea con ID 0 e ID único 0, que representa al proyecto entero. |
| Tarea resumen | La que tiene tareas subordinadas. |
| Tarea nula | Una fila en blanco de la tabla de tareas: ocupa un ID pero no tiene datos. |
| Hito | Tarea marcada como hito (normalmente de duración cero). |
| Vínculo (relación) | Dependencia entre dos tareas: predecesora → sucesora, con tipo y posposición. |
| Posposición (lag) | Tiempo de espera de un vínculo; negativo es adelanto. |
| Tipos de vínculo | FC fin-comienzo (FS), CC comienzo-comienzo (SS), FF fin-fin (FF), CF comienzo-fin (SF). |
| Holgura total | Cuánto puede retrasarse una tarea sin retrasar el fin del proyecto. |
| Holgura libre | Cuánto puede retrasarse sin retrasar a ninguna sucesora. |
| Línea base | Copia guardada del plan (comienzo, fin, duración, trabajo, costo). Project guarda hasta 11: la 0 y las 1 a 10. |
| Calendario base | Calendario completo. Un calendario **derivado** (de recurso) hereda de uno base lo que no define. |
| Excepción | Días concretos en que el calendario se aparta de la semana normal (feriado, o día que sí se trabaja). |
| Duración transcurrida | Duración contada en tiempo de reloj (24 h/día, 7 días/semana), no en tiempo laborable. Sufijo «e» o «t». |
| Campo personalizado | Texto1…30, Número1…20, Fecha1…10, Comienzo1…10, Fin1…10, Costo1…10, Duración1…10, Marca1…20, Código de esquema1…10. |
| Alias | El nombre que el usuario le puso a un campo personalizado. |

## Cómo reconocer el formato de un archivo

Por los primeros bytes, y solo si no bastan, por la extensión del nombre:

| Comienzo del archivo | Formato |
|---|---|
| `D0 CF 11 E0 A1 B1 1A E1` | Archivo compuesto: `.mpp` / `.mpt` (documentos 01–07) |
| `MPX` (tras una posible marca BOM y espacios) | MPX (documento 10) |
| `ERMHDR` (tras una posible BOM y espacios) | XER (documento 11) |
| `<` y, en los primeros 4096 bytes, `schemas.microsoft.com/project` o `<Project` | MSPDI (documento 09) |

Si nada coincide: extensión `.mpp`/`.mpt` → archivo compuesto; `.mpx` → MPX; `.xml` → MSPDI; `.xer` → XER. Un archivo
compuesto que no es de Project (un `.doc`, por ejemplo) se descarta porque le falta el flujo «\x01CompObj» con un
formato de Project (documento 02).

Las bases de datos `.mpd` (Access) y los archivos de Project anteriores a 98 (Project 4.0/4.1, formato «MPP4») quedan
fuera de esta especificación: el lector debe rechazarlos con un error de «versión no soportada».

## Robustez exigida

El lector abre archivos que vienen de terceros. Reglas generales, válidas para todos los formatos:

1. Ninguna lectura puede salirse del bloque del que lee. Un desplazamiento o tamaño que apunte fuera se trata como «dato
   ausente» (cero, vacío o «sin valor»), nunca como error fatal, salvo que impida abrir el archivo.
2. Toda cadena de enlaces (sectores del archivo compuesto, bloques encadenados de MPP8, herencia entre calendarios,
   cadenas de padres en listas de valores, jerarquías) debe recorrerse con un tope de pasos o con detección de ciclos.
3. Los contadores leídos del archivo (número de excepciones, de repeticiones de una excepción periódica, de registros)
   deben acotarse por el tamaño real de los datos y por un máximo razonable (por ejemplo, 20 000 fechas por excepción
   periódica).
4. Un archivo truncado o con bytes alterados debe producir un error limpio o una lectura parcial; nunca un fallo del
   programa.
