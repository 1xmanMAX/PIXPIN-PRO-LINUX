# 13. Plan de pruebas

Cómo comprobar un lector nuevo contra resultados conocidos. Las muestras son el juego de pruebas público de MPXJ
(carpeta `junit/data`, unos 780 archivos legibles: 609 `.mpp`, 143 MSPDI, 19 MPX, 7 XER) más dos `.mpp` propios
(`dump/c.mpp`, `dump/ptari.mpp`). **Las muestras no van al repositorio**; las pruebas que dependan de ellas deben
saltarse limpiamente si la carpeta no está.

Cuando un nombre de muestra se cita sin carpeta, está en la raíz de `junit/data` o se localiza por nombre (`bug1.mpp`
y `bug2.mpp` están en `legacy/`; `sf248.mpp` y `deleted-resource-assignments-*` en
`assignment/assignment-deletion/`).

## 1. Niveles de prueba

1. **Pruebas unitarias sin muestras** (siempre se ejecutan): con datos construidos a mano a partir de los ejemplos
   literales de estos documentos. Lista mínima en § 2.
2. **Respuestas conocidas** (anexo B): para cada archivo listado, comparar tarea por tarea.
3. **Coherencia entre formatos**: la carpeta `generated/` contiene **el mismo proyecto** guardado por varias versiones
   de Project en MPP8, MPP9, MPP12, MPP14, MSPDI y MPX. Para cada grupo, todos los archivos deben dar las mismas
   tareas con los mismos datos (§ 4).
4. **Barrido completo**: abrir todas las muestras; ninguna debe hacer fallar el programa, y solo deben dar error las
   de § 5.
5. **Robustez**: archivos truncados y alterados (§ 6).

## 2. Pruebas unitarias mínimas (sin muestras)

| Qué | Dato de entrada | Resultado esperado |
|---|---|---|
| Fecha y hora de `.mpp` | Bytes `C0 12 51 20` | 2006-08-25 08:00 |
| Fecha vacía | Días = 0, 1 o 65535 | Sin valor |
| Duración | 4800 décimas de minuto, unidad días, 480 min/día | 1 día |
| Duración | 4800, unidad horas | 8 horas |
| Duración | 14 400, unidad días transcurridos | 1 día transcurrido |
| Duración | −1 | Sin valor |
| Trabajo | `f64` 4 800 000 | 80 horas |
| Costo | `f64` 400 000 | 4000 |
| Código de unidad | 7, 5, 9, 39 (con máscara), 21 | días, horas, semanas, días, la unidad por defecto |
| Cifrado | Byte `0x26` con código 29 | `0x26 XOR 0xE2` = `0xC4` |
| Bloque Props | Cabecera con 2 elementos, uno de tamaño impar | El segundo empieza en posición par |
| Nota RTF | El ejemplo del documento 04, § 10 | «Notes Example» |
| Nota RTF con `\'e1` y `\u237?` | `Hola \'e1rbol\par l\u237?nea` | «Hola árbol», salto de línea, «línea» |
| Excepción semanal | Desde 2001-01-01, martes, cada 2 semanas, 4 veces | 2001-01-02, 01-16, 01-30, 02-13 |
| Excepción mensual relativa | Desde 2002-01-01, segundo martes, cada 3 meses, 4 veces | Termina el 2002-10-08 |
| Excepción anual relativa | Desde 2004-01-01, segundo miércoles de abril, 5 veces | 2004-04-14 … 2008-04-09 |
| Excepción mensual por día 31 | Desde un 31 de enero, cada mes, 3 veces | 31 de enero, último día de febrero, 31 de marzo |
| Trabajo entre instantes | Calendario estándar, de viernes 17:00 a lunes 08:00 | 0 minutos |
| Trabajo entre instantes | De lunes 08:00 a martes 17:00 | 960 minutos |
| EDT generada | Tarea 0 y tres tareas de niveles 1, 2, 1 | «0», «1», «1.1», «2» |
| Numeración MPP12/14 | Claves 1, 3, 5, 7, 10 con una nula en el ID 4 | ID 0, 1, 2, 3, (nula 4), 5 |
| Duración XSD | `PT16H0M0S`, formato 7, 480 min/día | 2 días |
| Posposición MSPDI | `LinkLag` 4800, `LagFormat` 7 | 1 día |
| Tokenizado MPX | `10,£,1,2,",",.` | Campos: `10`, `£`, `1`, `2`, `,`, `.` |
| Fecha MPX | `Tue 07/01/03` con orden día-mes-año | 2003-01-07 |
| Vínculo MPX | `12SS+2d` | Predecesora de ID 12, comienzo-comienzo, +2 días |
| Texto estructurado XER | El ejemplo del documento 11, § 3.1 | Días 2–6 con dos tramos, 1 y 7 sin tramos; excepción 43650 = 2019-07-04 |
| Días de un mes transcurrido | 1 mes transcurrido «en días» | 30 |

## 3. Qué muestra ejercita qué

### 3.1. `.mpp`

| Característica | Muestras | Qué esperar |
|---|---|---|
| Identificación de versión | Todas | 29 MPP8, 238 MPP9, 178 MPP12, 164 MPP14 (documento 02, § 1) |
| Carpeta sobrante | `mpp12filter.mpp`, `mpp12group.mpp`, `mpp12viewstate.mpp` | Se leen como MPP12 |
| Contraseña | `password-protected-mpp9.mpp`, `legacy/readpassword9.mpp`, `legacy/bothpassword9.mpp` | Error «con contraseña» |
| Contraseña solo de escritura | `legacy/writepassword9.mpp` | Se lee normalmente |
| Mapa de campos ausente | MPP9 de Project 2000/2002/2003 en `generated/` (p. ej. `generated/task-text/task-text-project2000-mpp9.mpp`) | Se leen con las ubicaciones por defecto o con el mapa secundario |
| Dos disposiciones de MPP9, MPP12 y MPP14 | Cualquier grupo de `generated/` | Mismos datos en todas |
| Disposición 2010 frente a 2013+ | `mpp14task.mpp` / `mpp14task-from2013.mpp`; `ResourceIdAndUniqueId-project2010-mpp14.mpp` / `…project2013-mpp14.mpp` | Mismos ID e ID únicos en ambos |
| Tareas básicas | `mpp9task.mpp`, `mpp12task.mpp`, `mpp14task.mpp` | Anexo B |
| Duraciones y unidades | `DurationTest8.mpp`, `DurationTest9.mpp`, `mpp9duration.mpp`, `mpp12duration.mpp`, `mpp14duration.mpp`, `generated/task-durations/*` | Anexo B; coherencia entre formatos |
| Fechas | `generated/task-dates`, `task-starts`, `task-finishes` | Coherencia entre formatos |
| Tareas nulas | `mpp9nulltasks.mpp`, `mpp12nulltasks.mpp`, `mpp14nulltasks.mpp`, `mspdinulltasks.xml` | Nulas con ID único = ID = 2, 5 y 7 |
| Tareas eliminadas y renumeración | `task/task-deletion/*` | Anexo B (`task-deletion2-project2007-mpp12.mpp`): ID 0, 1, 2, 3, nula 4, 5 |
| Registros residuales | `sf248.mpp`, `bug1.mpp`, `mpp9calendar.mpp` | Documento 04, § 1; anexo B |
| Vínculos y posposición | `mpp9relations.mpp`, `mpp12relations.mpp`, `mpp14relations.mpp`, `generated/task-links/*` | Anexo B |
| Manual / automática | Los MPP14 de `generated/` (1648 tareas manuales) | Comienzo, fin y duración iguales a los de sus gemelos MSPDI |
| Hito, marcas de tarea | `generated/task-flags/*`, `taskFlags-*.mpp` | La tarea «Flag*n*» tiene solo la Marca*n* |
| Marcas de recurso | `generated/resource-flags/*`, `resourceFlags-*.mpp` | El recurso «Flag*n*» tiene solo la Marca*n* (incluida la 10) |
| Tipo de recurso | `generated/resource-type/*`, `resource/resource-type/*` | Trabajo, material y costo según el nombre del recurso |
| Recursos, tasas, costos | `mpp9resource.mpp`, `mpp12resource.mpp`, `mpp14resource.mpp`, `mspdiresource.xml`, `generated/resource-misc/*` | Documento 03, § 2 (50/75/100 por hora; 80 h; 4000) |
| Asignaciones | `generated/assignment-assignments/*`, `mpp*assignmentfields.mpp` | Pares y unidades; anexo B |
| Asignaciones eliminadas | `assignment/assignment-deletion/*` | Las eliminadas no aparecen |
| Textos y números personalizados | `generated/task-text/*`, `task-numbers/*`, `resource-text/*`, `resource-numbers/*` | Tarea *n* con Text*n* = «*n*», Number*n* = *n* |
| Costos, fechas y duraciones personalizados | `generated/task-costs/*`, `task-dates/*`, `task-durations/*` | Coherencia entre formatos |
| Alias | `legacy/alias.mpp` (MPP9), `sf248.mpp` (MPP14) | Documento 06, § 2 |
| Códigos de esquema y listas | `generated/task-outlinecodes/*`, `generated/task-textvalues/*`, `generated/project-valuelists/*` | «OC1A», «OC1A.OC1B» (documento 06) |
| Campos de empresa | `mpp9enterprise.mpp`, `mpp12enterprise.mpp`, `mpp14enterprise.mpp` | Se leen sin error |
| Líneas base | `mpp9baseline.mpp`, `mpp12baseline.mpp`, `mpp14baseline.mpp`, `mpp*baselines.mpp`, `generated/task-baselines/*` | Comienzo y fin de línea base como en el anexo B; las 11 líneas base en `task-baselines` |
| Calendarios | `mpp9calendar.mpp`, `mpp12calendar.mpp`, `mpp14calendar.mpp`, `generated/calendar-calendars/*`, `legacy/caltest.mpp` | Cadena L/N del anexo B |
| Excepciones | `mpp9exceptions.mpp`, `mpp12exceptions.mpp`, `mpp14exceptions.mpp`, `calendar/multi-day-exceptions/*` | Días no laborables en las fechas de las excepciones |
| Excepciones periódicas | `generated/calendar-recurring-exceptions/*` | 27 excepciones; cada despliegue termina en su fecha final (documento 05, § 6) |
| Precedencia de excepciones | `calendar-exception-precedence*.mpp` | Documento 05, § 7 (sin respuesta de referencia detallada: comprobar a mano) |
| Calendarios eliminados | `ResourceIdAndUniqueId-project2013-mpp14.mpp` | Calendarios 1, 2, 13, 14, 15; no los 3–12 |
| Subproyectos | `mpp9subproject.mpp`, `mpp12subproject.mpp`, `mpp14subproject.mpp`, `SubprojectA-9.mpp` | Tareas 2 y 3 marcadas resumen |
| Notas RTF | `mpp9task.mpp`, `mpp12task.mpp`, `mpp14task.mpp` | Nota de la tarea 1: «Notes Example» |
| Hipervínculo | `mpp12task.mpp`, `mpp14task-from2013.mpp` | `http://www.steelray.com` |
| Holgura y crítica | `slack9.mpp`, todas | Marca de crítica del anexo B |
| Resumen del documento | `dump/c.mpp` | Título en UTF-8 con «í» |
| Proyecto real en español | `dump/c.mpp`, `dump/ptari.mpp` | Anexo B |
| MPP8 completo | `DurationTest8.mpp`, `mpp8recurring.mpp`, `generated/*/*-mpp8.mpp`, `legacy/*8*.mpp` | 568 tareas en 29 archivos, como la referencia |
| Flujos que no se usan | `mpp*timephased*.mpp`, `mpp*gantt.mpp`, `mpp*filter*.mpp`, `mpp*viewstate.mpp`… | Se leen sin error |

### 3.2. MSPDI

| Característica | Muestras | Qué esperar |
|---|---|---|
| Básico | `mspdiduration.xml`, `mspdirelations.xml`, `mspdiresource.xml`, `mspdinulltasks.xml` | Anexo B |
| Todas las versiones de Project | `generated/*/*-mspdi.xml` (2002 a 2019) | Coherencia con sus gemelos `.mpp` |
| Excepciones al estilo antiguo y nuevo | `generated/calendar-calendars/*-mspdi.xml` (2003 frente a 2007+) | Mismas fechas no laborables |
| Excepciones periódicas | `generated/calendar-recurring-exceptions/*-mspdi.xml` | Como los `.mpp` |
| Líneas base | `baselines.xml`, `generated/task-baselines/*-mspdi.xml` | Líneas base 0–10 |
| Campos de empresa | `enterprise.xml` | Se lee sin error |
| Tasas con vigencia | `mspdicostratetable.xml`, `mspdiavailability.xml`, `assignment/resource-rates-test.xml` | Tasa y capacidad del recurso |
| Calendarios | `PredecessorCalendar.xml`, `SuccessorCalendar.xml`, `ProjectDefaultCalendar.xml`, `TwentyFourHourCalendar.xml` | Se leen; calendario de 24 horas con tramo hasta medianoche |

### 3.3. MPX

| Característica | Muestras | Qué esperar |
|---|---|---|
| Inglés | `legacy/sample.mpx`, `legacy/sample1.mpx` | Anexo B |
| Alemán (delimitador `;`, coma decimal) | `sample.de.mpx` | Lo mismo que `legacy/sample.mpx` |
| Project 98 | `generated/*/*-project98.mpx` | Coherencia con sus gemelos |
| Calendarios y excepciones | `legacy/calendarExceptions.mpx`, `legacy/caltest98.mpx`, `generated/calendar-calendars/calendar-calendars-project98.mpx` | Días no laborables |
| Prioridades | `legacy/mpxpriority.mpx` | Las diez prioridades, de 100 a 1000 |
| Cabecera del proyecto | `legacy/headertest.mpx` | Título, empresa, responsable, fechas |
| Archivo sin tareas | `empty.mpx` | Se lee; ninguna tarea |
| Tarea repetitiva | `mpxrecurring.mpx` | Se lee (el registro 72 se ignora) |

### 3.4. XER

| Característica | Muestras | Qué esperar |
|---|---|---|
| Básico, EDT como resumen | `PredecessorCalendar.xer`, `SuccessorCalendar.xer`, `ProjectDefaultCalendar.xer`, `TwentyFourHourCalendar.xer` | Anexo B: resumen «TEST PROJECT» (EDT «TEST») y su actividad |
| Recursos, tarifas y asignaciones | `assignment/resource-rates-test.xer` | Anexo B |
| Calendario con datos inválidos | `calendar/invalid/invalid-8.4.xer` | Se lee sin fallar |

## 4. Coherencia entre formatos (`generated/`)

Cada subcarpeta de `generated/` es un proyecto de prueba guardado en muchos formatos; el nombre del archivo dice la
versión de Project y el formato (`task-links-project2010-mpp14.mpp`, `…-project2010-mspdi.xml`, `…-project98.mpx`).
Subcarpetas: `assignment-assignments`, `assignment-flags`, `assignment-text`, `calendar-calendars`,
`calendar-recurring-exceptions`, `data-links`, `project-properties`, `project-valuelists`, `resource-flags`,
`resource-misc`, `resource-numbers`, `resource-text`, `resource-type`, `task-baselines`, `task-costs`, `task-dates`,
`task-durations`, `task-finishes`, `task-flags`, `task-links`, `task-numbers`, `task-outlinecodes`,
`task-percentcomplete`, `task-starts`, `task-text`, `task-textvalues`.

Prueba: dentro de cada subcarpeta, leer todos los archivos y comparar, para las tareas con el mismo nombre: nivel,
comienzo, fin, duración en días, % completado, hito, predecesoras (tipo y posposición en días) y los campos
personalizados que el formato admite. Diferencias legítimas que hay que excluir de la comparación:

- el nombre de la tarea 0 (es el del archivo);
- los archivos de versiones distintas de Project no siempre tienen las mismas fechas (cada uno se guardó en un momento
  distinto: comparar solo entre formatos de la **misma versión** de Project);
- MPX y MPP8 no tienen los campos posteriores a Project 98 (Text11–30, Number6–20, líneas base 1–10, tareas manuales,
  recursos de costo…);
- los archivos `.mpd` y `.fts` de esas carpetas no son de este proyecto.

## 5. Archivos que deben dar error

| Archivo | Error |
|---|---|
| `password-protected-mpp9.mpp`, `legacy/readpassword9.mpp`, `legacy/bothpassword9.mpp` | Con contraseña |
| Un archivo vacío; solo la firma de 8 bytes; 4096 bytes con la firma y lo demás a cero | Formato desconocido o archivo dañado (nunca un fallo del programa) |
| Un `.doc` o `.xls` (archivo compuesto que no es de Project) | Formato desconocido |
| XML con `<!DOCTYPE` o con raíz distinta de `Project` | XML no admitido |
| Texto que empieza por `MPX` seguido de una letra | Archivo dañado |

Todo lo demás del juego de pruebas debe abrirse.

## 6. Robustez

Para una selección de muestras de cada formato (o todas, en una ejecución larga):

- **Truncado**: el archivo cortado a 1/16, 2/16, 3/16, 5/16, 8/16 y 13/16 de su tamaño, y a 511 bytes.
- **Alteración**: entre 1 y 64 bytes cambiados al azar (varias rondas con un generador pseudoaleatorio de semilla
  fija, para que la prueba sea repetible).
- **Bloque a `0xFF`**: 4096 bytes consecutivos puestos a `0xFF` en una posición al azar (simula punteros de sector y
  offsets rotos).

En todos los casos el lector debe devolver un error o un resultado parcial, sin detener el programa, sin consumir
memoria ni tiempo desproporcionados (ninguna muestra tarda más de unos cientos de milisegundos; un tope razonable es
un segundo por megabyte).

## 7. Cifras de control del juego completo

Totales obtenidos con el lector de comprobación de esta especificación sobre las 579 muestras MPP9/12/14 sin
contraseña, coincidentes con la referencia salvo donde se indica:

| Dato | Total | Discrepancias con la referencia |
|---|---:|---|
| Tareas con nombre | 8629 | — |
| Tareas contando las nulas | 8696 | 3 de `sf248.mpp` (documento 04, § 1) y una nula duplicada de `bug1.mpp` |
| Comienzo, fin, nombre, nivel, % | 8629 | 0 |
| Duraciones (min, h, d, sem, mes) | 8594 | 2, en `mpp14timephasedsegmentsmanualoffsets.mpp` (tareas 27 y 29) |
| ID | 8696 | Solo `sf248.mpp` |
| Madre (campo 160) | 8577 | 0 |
| Hito | 8577 | 0 |
| Vínculos (por tarea) | 8696 | Solo `sf248.mpp` |
| Posposiciones | 467 | 0 |
| Resumen | 8629 | 1 (`sf248.mpp`) |
| Crítica | 8629 | 1 (`mpp14timephasedsegmentsmanualoffsets.mpp`, tarea 14) |
| EDT (leída o generada) | 8478 | 1 (`sf248.mpp`) |
| Línea base 0 (comienzo y fin) | 8577 | 0 |
| Recursos (tipo) | 3271 | 1 (documento 04, § 5) |
| Asignaciones (pares y unidades) | 7829 | 0 |
| Calendarios (laborable/no por día) | 3132 calendarios, 67 268 días | 0 (la referencia lista además calendarios eliminados) |

Y sobre las 29 muestras MPP8: 568 tareas, sus vínculos, recursos y asignaciones, sin discrepancias.

Las dos duraciones y la marca de crítica discrepantes de `mpp14timephasedsegmentsmanualoffsets.mpp` no se han
investigado.
