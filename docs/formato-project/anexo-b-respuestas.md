# Anexo B. Respuestas conocidas de archivos de muestra

Generado por guion a partir de las respuestas de la implementación de referencia para los archivos del juego de
pruebas (rutas relativas a `junit/data`). Sirve para que quien implemente compruebe su lector contra resultados
conocidos. Las muestras no forman parte del repositorio.

Convenciones de las tablas:

- «Nivel», «Madre», «Resumen» y «Crítica» siguen el modelo de salida (documento 12): la madre aparece solo para tareas
  de nivel 2 o más.
- «Días» es la duración convertida a días laborables con los minutos por día del archivo. Para duraciones en unidades
  **transcurridas** la referencia divide también por los minutos por día (1 hora transcurrida = 0,125 días), mientras
  que el modelo de salida las pasa a días de calendario (documento 12, § 3). Afecta a las tareas cuyo nombre termina en
  «el» de `DurationTest8.mpp` y `DurationTest9.mpp` (por ejemplo «Task 3el», 1 día transcurrido: la tabla dice 3 y el
  modelo de salida debe dar 1).
- «Pred.» lista las predecesoras como «ID único + tipo (+ posposición en días si no es 0)», con los tipos en la
  notación de Project en inglés: FS fin-comienzo, SS comienzo-comienzo, FF fin-fin, SF comienzo-fin.
- Una tarea nula aparece con nombre «(nula)».
- Se muestran como mucho las 12 primeras tareas de cada archivo; los totales cuentan todas.


## `DurationTest8.mpp`

Formato MPP. Tareas: 8 (de ellas 0 nulas). Recursos: 0. Asignaciones: 0. Calendarios listados: 1.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 1 | 1 | Task 1 | 1 |  | 2006-03-13T08:00 | 2006-03-13T08:01 | 0.0021 | 0 | no | no | no | 1 |  |
| 2 | 2 | Task 2 | 1 |  | 2006-03-13T08:00 | 2006-03-13T09:00 | 0.125 | 0 | no | no | no | 2 |  |
| 3 | 3 | Task 3 | 1 |  | 2006-03-13T08:00 | 2006-03-13T17:00 | 1 | 0 | no | no | no | 3 |  |
| 4 | 4 | Task 4 | 1 |  | 2006-03-13T08:00 | 2006-03-17T17:00 | 5 | 0 | no | no | sí | 4 |  |
| 5 | 11 | Task 1el | 1 |  | 2006-03-13T08:00 | 2006-03-13T08:01 | 0.0021 | 0 | no | no | no | 5 |  |
| 6 | 12 | Task 2el | 1 |  | 2006-03-13T08:00 | 2006-03-13T09:00 | 0.125 | 0 | no | no | no | 6 |  |
| 7 | 13 | Task 3el | 1 |  | 2006-03-13T08:00 | 2006-03-14T08:00 | 3 | 0 | no | no | no | 7 |  |
| 8 | 14 | Task 4el | 1 |  | 2006-03-13T08:00 | 2006-03-20T08:00 | 21 | 0 | no | no | sí | 8 |  |

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2006-03-20: `L`.

## `DurationTest9.mpp`

Formato MPP. Tareas: 16 (de ellas 0 nulas). Recursos: 1. Asignaciones: 15. Calendarios listados: 2.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | DurationUnitTest | 0 |  | 2006-03-13T08:00 | 2006-04-12T08:00 | 22 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Task 1 | 1 |  | 2006-03-13T08:00 | 2006-03-13T08:01 | 0.0021 | 0 | no | no | no | 1 |  |
| 2 | 2 | Task 2 | 1 |  | 2006-03-13T08:00 | 2006-03-13T09:00 | 0.125 | 0 | no | no | no | 2 |  |
| 3 | 3 | Task 3 | 1 |  | 2006-03-13T08:00 | 2006-03-13T17:00 | 1 | 0 | no | no | no | 3 |  |
| 4 | 4 | Task 4 | 1 |  | 2006-03-13T08:00 | 2006-03-17T17:00 | 5 | 0 | no | no | no | 4 |  |
| 5 | 5 | Task 5 | 1 |  | 2006-03-13T08:00 | 2006-04-07T17:00 | 20 | 0 | no | no | no | 5 |  |
| 6 | 7 | Task 1e | 1 |  | 2006-03-13T08:00 | 2006-03-13T08:01 | 0.0021 | 0 | no | no | no | 6 |  |
| 7 | 8 | Task 2e | 1 |  | 2006-03-13T08:00 | 2006-03-13T09:00 | 0.125 | 0 | no | no | no | 7 |  |
| 8 | 9 | Task 3e | 1 |  | 2006-03-13T08:00 | 2006-03-13T17:00 | 1 | 0 | no | no | no | 8 |  |
| 9 | 10 | Task 4e | 1 |  | 2006-03-13T08:00 | 2006-03-17T17:00 | 5 | 0 | no | no | no | 9 |  |
| 10 | 11 | Task 5e | 1 |  | 2006-03-13T08:00 | 2006-04-07T17:00 | 20 | 0 | no | no | no | 10 |  |
| 11 | 12 | Task 1el | 1 |  | 2006-03-13T08:00 | 2006-03-13T08:01 | 0.0021 | 0 | no | no | no | 11 |  |

Recursos: 0 «None» (trabajo).

Asignaciones (tarea → recurso, unidades): 1 → sin recurso, 100 %; 2 → sin recurso, 100 %; 3 → sin recurso, 100 %; 4 → sin recurso, 100 %; 5 → sin recurso, 100 %; 7 → sin recurso, 100 %; 8 → sin recurso, 100 %; 9 → sin recurso, 100 %….

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2006-03-13: `LLLLLNNLLLLLNNLLLLLNNLLLLLNNLLL`.

## `mpp9task.mpp`

Formato MPP. Tareas: 2 (de ellas 0 nulas). Recursos: 1. Asignaciones: 1. Calendarios listados: 3.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | MPP12 Test | 0 |  | 2006-08-23T08:00 | 2006-08-29T17:00 | 5 | 45 | no | sí | sí | 0 |  |
| 1 | 1 | Task #1 | 1 |  | 2006-08-23T08:00 | 2006-08-29T17:00 | 5 | 45 | sí | no | sí | 1 |  |

Recursos: 1 «Wade Golden» (trabajo).

Asignaciones (tarea → recurso, unidades): 1 → 1, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2006-08-23: `LLLNNLL`.

## `mpp12task.mpp`

Formato MPP. Tareas: 2 (de ellas 0 nulas). Recursos: 2. Asignaciones: 1. Calendarios listados: 3.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | MPP12 Test | 0 |  | 2006-08-23T08:00 | 2006-08-29T17:00 | 5 | 45 | no | sí | sí | 0 |  |
| 1 | 1 | Task #1 | 1 |  | 2006-08-23T08:00 | 2006-08-29T17:00 | 5 | 45 | sí | no | sí | 1 |  |

Recursos: 0 «None» (trabajo); 1 «Wade Golden» (trabajo).

Asignaciones (tarea → recurso, unidades): 1 → 1, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2006-08-23: `LLLNNLL`.

## `mpp14task.mpp`

Formato MPP. Tareas: 2 (de ellas 0 nulas). Recursos: 2. Asignaciones: 1. Calendarios listados: 3.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | MPP12 Test | 0 |  | 2006-08-23T08:00 | 2006-08-29T17:00 | 5 | 45 | no | sí | sí | 0 |  |
| 1 | 1 | Task #1 | 1 |  | 2006-08-23T08:00 | 2006-08-29T17:00 | 5 | 45 | sí | no | sí | 1 |  |

Recursos: 0 «None» (trabajo); 1 «Wade Golden» (trabajo).

Asignaciones (tarea → recurso, unidades): 1 → 1, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2006-08-23: `LLLNNLL`.

## `mpp14task-from2013.mpp`

Formato MPP. Tareas: 2 (de ellas 0 nulas). Recursos: 2. Asignaciones: 1. Calendarios listados: 3.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | MPP12 Test | 0 |  | 2006-08-23T08:00 | 2006-08-29T17:00 | 5 | 45 | no | sí | sí | 0 |  |
| 1 | 1 | Task #1 | 1 |  | 2006-08-23T08:00 | 2006-08-29T17:00 | 5 | 45 | sí | no | sí | 1 |  |

Recursos: 0 «None» (trabajo); 1 «Wade Golden» (trabajo).

Asignaciones (tarea → recurso, unidades): 1 → 1, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2006-08-23: `LLLNNLL`.

## `mpp9nulltasks.mpp`

Formato MPP. Tareas: 9 (de ellas 3 nulas). Recursos: 1. Asignaciones: 3. Calendarios listados: 2.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | Project1 | 0 |  | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Task 1 | 1 |  | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | sí | sí | 1 |  |
| 2 | 2 | (nula) | | | | | | | | | | | |
| 3 | 3 | Task 2 | 2 | 1 | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | no | sí | 1.1 |  |
| 4 | 4 | Task 3 | 2 | 1 | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | no | sí | 1.2 |  |
| 5 | 5 | (nula) | | | | | | | | | | | |
| 6 | 6 | Task 4 | 1 |  | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | sí | sí | 2 |  |
| 7 | 7 | (nula) | | | | | | | | | | | |
| 8 | 8 | Task 5 | 2 | 6 | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | no | sí | 2.1 |  |

Recursos: 0 «None» (trabajo).

Asignaciones (tarea → recurso, unidades): 3 → sin recurso, 100 %; 4 → sin recurso, 100 %; 8 → sin recurso, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2008-11-03: `LLLLLNNLLLLL`.

## `mpp12nulltasks.mpp`

Formato MPP. Tareas: 9 (de ellas 3 nulas). Recursos: 0. Asignaciones: 3. Calendarios listados: 1.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | Project1 | 0 |  | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Task 1 | 1 |  | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | sí | sí | 1 |  |
| 2 | 2 | (nula) | | | | | | | | | | | |
| 3 | 3 | Task 2 | 2 | 1 | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | no | sí | 1.1 |  |
| 4 | 4 | Task 3 | 2 | 1 | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | no | sí | 1.2 |  |
| 5 | 5 | (nula) | | | | | | | | | | | |
| 6 | 6 | Task 4 | 1 |  | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | sí | sí | 2 |  |
| 7 | 7 | (nula) | | | | | | | | | | | |
| 8 | 8 | Task 5 | 2 | 6 | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | no | sí | 2.1 |  |

Asignaciones (tarea → recurso, unidades): 3 → sin recurso, 100 %; 4 → sin recurso, 100 %; 8 → sin recurso, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2008-11-03: `LLLLLNNLLLLL`.

## `mpp14nulltasks.mpp`

Formato MPP. Tareas: 9 (de ellas 3 nulas). Recursos: 1. Asignaciones: 3. Calendarios listados: 2.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | Project1 | 0 |  | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Task 1 | 1 |  | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | sí | sí | 1 |  |
| 2 | 2 | (nula) | | | | | | | | | | | |
| 3 | 3 | Task 2 | 2 | 1 | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | no | sí | 1.1 |  |
| 4 | 4 | Task 3 | 2 | 1 | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | no | sí | 1.2 |  |
| 5 | 5 | (nula) | | | | | | | | | | | |
| 6 | 6 | Task 4 | 1 |  | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | sí | sí | 2 |  |
| 7 | 7 | (nula) | | | | | | | | | | | |
| 8 | 8 | Task 5 | 2 | 6 | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | no | sí | 2.1 |  |

Recursos: 0 «None» (trabajo).

Asignaciones (tarea → recurso, unidades): 3 → sin recurso, 100 %; 4 → sin recurso, 100 %; 8 → sin recurso, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2008-11-03: `LLLLLNNLLLLL`.

## `mpp9relations.mpp`

Formato MPP. Tareas: 6 (de ellas 0 nulas). Recursos: 0. Asignaciones: 5. Calendarios listados: 1.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 |  | 0 |  | 2006-09-21T08:00 | 2006-09-25T17:00 | 3 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Task 1 | 1 |  | 2006-09-21T08:00 | 2006-09-21T17:00 | 1 | 0 | no | no | sí | 1 |  |
| 2 | 2 | Task 2 | 1 |  | 2006-09-22T08:00 | 2006-09-22T17:00 | 1 | 0 | no | no | sí | 2 | 1 FS |
| 3 | 3 | Task 3 | 1 |  | 2006-09-25T08:00 | 2006-09-25T17:00 | 1 | 0 | no | no | sí | 3 | 2 SS +1 d |
| 4 | 4 | Task 4 | 1 |  | 2006-09-25T08:00 | 2006-09-25T17:00 | 1 | 0 | no | no | sí | 4 | 3 FF |
| 5 | 5 | Task 5 | 1 |  | 2006-09-22T08:00 | 2006-09-25T08:00 | 1 | 0 | no | no | no | 5 | 4 SF |

Asignaciones (tarea → recurso, unidades): 1 → sin recurso, 100 %; 2 → sin recurso, 100 %; 3 → sin recurso, 100 %; 4 → sin recurso, 100 %; 5 → sin recurso, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2006-09-21: `LLNNL`.

## `mpp12relations.mpp`

Formato MPP. Tareas: 6 (de ellas 0 nulas). Recursos: 1. Asignaciones: 5. Calendarios listados: 2.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | mpp12relations | 0 |  | 2006-09-21T08:00 | 2006-09-25T17:00 | 3 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Task 1 | 1 |  | 2006-09-21T08:00 | 2006-09-21T17:00 | 1 | 0 | no | no | sí | 1 |  |
| 2 | 2 | Task 2 | 1 |  | 2006-09-22T08:00 | 2006-09-22T17:00 | 1 | 0 | no | no | sí | 2 | 1 FS |
| 3 | 3 | Task 3 | 1 |  | 2006-09-25T08:00 | 2006-09-25T17:00 | 1 | 0 | no | no | sí | 3 | 2 SS +1 d |
| 4 | 4 | Task 4 | 1 |  | 2006-09-25T08:00 | 2006-09-25T17:00 | 1 | 0 | no | no | sí | 4 | 3 FF |
| 5 | 5 | Task 5 | 1 |  | 2006-09-22T08:00 | 2006-09-25T08:00 | 1 | 0 | no | no | no | 5 | 4 SF |

Recursos: 0 «None» (trabajo).

Asignaciones (tarea → recurso, unidades): 1 → sin recurso, 100 %; 2 → sin recurso, 100 %; 3 → sin recurso, 100 %; 4 → sin recurso, 100 %; 5 → sin recurso, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2006-09-21: `LLNNL`.

## `mpp14relations.mpp`

Formato MPP. Tareas: 6 (de ellas 0 nulas). Recursos: 1. Asignaciones: 5. Calendarios listados: 2.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | mpp14relations | 0 |  | 2006-09-21T08:00 | 2006-09-25T17:00 | 3 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Task 1 | 1 |  | 2006-09-21T08:00 | 2006-09-21T17:00 | 1 | 0 | no | no | sí | 1 |  |
| 2 | 2 | Task 2 | 1 |  | 2006-09-22T08:00 | 2006-09-22T17:00 | 1 | 0 | no | no | sí | 2 | 1 FS |
| 3 | 3 | Task 3 | 1 |  | 2006-09-25T08:00 | 2006-09-25T17:00 | 1 | 0 | no | no | sí | 3 | 2 SS +1 d |
| 4 | 4 | Task 4 | 1 |  | 2006-09-25T08:00 | 2006-09-25T17:00 | 1 | 0 | no | no | sí | 4 | 3 FF |
| 5 | 5 | Task 5 | 1 |  | 2006-09-22T08:00 | 2006-09-25T08:00 | 1 | 0 | no | no | no | 5 | 4 SF |

Recursos: 0 «None» (trabajo).

Asignaciones (tarea → recurso, unidades): 1 → sin recurso, 100 %; 2 → sin recurso, 100 %; 3 → sin recurso, 100 %; 4 → sin recurso, 100 %; 5 → sin recurso, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2006-09-21: `LLNNL`.

## `mpp9subproject.mpp`

Formato MPP. Tareas: 4 (de ellas 0 nulas). Recursos: 0. Asignaciones: 1. Calendarios listados: 1.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 |  | 0 |  | 2006-08-28T08:00 | 2006-08-29T17:00 | 2 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Normal Task | 1 |  | 2006-08-28T08:00 | 2006-08-28T17:00 | 1 | 0 | no | no | no | 1 |  |
| 2 | 2 | SubprojectA-9 | 1 |  | 2006-08-28T08:00 | 2006-08-29T17:00 | 2 | 0 | no | sí | sí | 2 |  |
| 3 | 3 | SubprojectB-9 | 1 |  | 2006-08-28T08:00 | 2006-08-29T17:00 | 2 | 0 | no | sí | sí | 3 |  |

Asignaciones (tarea → recurso, unidades): 1 → sin recurso, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2006-08-28: `LL`.

## `mpp14subproject.mpp`

Formato MPP. Tareas: 4 (de ellas 0 nulas). Recursos: 1. Asignaciones: 1. Calendarios listados: 2.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | SubprojectParent-9 | 0 |  | 2006-08-28T08:00 | 2006-08-29T17:00 | 2 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Normal Task | 1 |  | 2006-08-28T08:00 | 2006-08-28T17:00 | 1 | 0 | no | no | no | 1 |  |
| 2 | 2 | SubprojectA-9 | 1 |  | 2006-08-28T08:00 | 2006-08-29T17:00 | 2 | 0 | no | sí | sí | 2 |  |
| 3 | 3 | SubprojectB-9 | 1 |  | 2006-08-28T08:00 | 2006-08-29T17:00 | 2 | 0 | no | sí | sí | 3 |  |

Recursos: 0 «None» (trabajo).

Asignaciones (tarea → recurso, unidades): 1 → sin recurso, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2006-08-28: `LL`.

## `mpp9resource.mpp`

Formato MPP. Tareas: 4 (de ellas 0 nulas). Recursos: 5. Asignaciones: 5. Calendarios listados: 7.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | mpp9resource | 0 |  | 2006-08-25T08:00 | 2006-09-08T09:08 | 10.1425 | 13 | no | sí | sí | 0 |  |
| 1 | 2 | Task A | 1 |  | 2006-08-25T08:00 | 2006-08-30T08:00 | 6 | 0 | no | no | sí | 1 |  |
| 2 | 3 | Contoured Task | 1 |  | 2006-08-30T08:00 | 2006-09-08T09:08 | 7.1425 | 0 | no | no | sí | 2 | 2 FS |
| 3 | 4 | Completed Task | 1 |  | 2006-08-26T08:00 | 2006-08-29T17:00 | 2 | 100 | no | no | no | 3 |  |

Recursos: 0 «None» (trabajo); 1 «Wade Golden» (trabajo); 2 «Jon Iles» (trabajo); 3 «Brian Leach» (trabajo); 4 «Concrete» (material).

Asignaciones (tarea → recurso, unidades): 2 → 1, 100 %; 2 → 2, 100 %; 2 → 3, 100 %; 3 → 1, 100 %; 4 → 1, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2006-08-25: `LNNLLLLLNNLLLLL`.

## `mpp14resource.mpp`

Formato MPP. Tareas: 4 (de ellas 0 nulas). Recursos: 5. Asignaciones: 5. Calendarios listados: 7.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | mpp14resource | 0 |  | 2006-08-25T08:00 | 2006-09-08T09:08 | 10.1425 | 13 | no | sí | sí | 0 |  |
| 1 | 2 | Task A | 1 |  | 2006-08-25T08:00 | 2006-08-30T08:00 | 6 | 0 | no | no | sí | 1 |  |
| 2 | 3 | Contoured Task | 1 |  | 2006-08-30T08:00 | 2006-09-08T09:08 | 7.1425 | 0 | no | no | sí | 2 | 2 FS |
| 3 | 4 | Completed Task | 1 |  | 2006-08-26T08:00 | 2006-08-29T17:00 | 2 | 100 | no | no | no | 3 |  |

Recursos: 0 «None» (trabajo); 1 «Wade Golden» (trabajo); 2 «Jon Iles» (trabajo); 3 «Brian Leach» (trabajo); 4 «Concrete» (material).

Asignaciones (tarea → recurso, unidades): 2 → 1, 100 %; 2 → 2, 100 %; 2 → 3, 100 %; 3 → 1, 100 %; 4 → 1, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2006-08-25: `LNNLLLLLNNLLLLL`.

## `task/task-deletion/task-deletion2-project2007-mpp12.mpp`

Formato MPP. Tareas: 6 (de ellas 1 nulas). Recursos: 1. Asignaciones: 4. Calendarios listados: 2.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | task-deletion1-project2007-mpp12 | 0 |  | 2014-11-11T08:00 | 2014-11-11T17:00 | 1 | 0 | no | sí | sí | 0 |  |
| 1 | 2 | T1 | 1 |  | 2014-11-11T08:00 | 2014-11-11T17:00 | 1 | 0 | no | no | sí | 1 |  |
| 2 | 4 | T2 | 1 |  | 2014-11-11T08:00 | 2014-11-11T17:00 | 1 | 0 | no | no | sí | 2 |  |
| 3 | 6 | T4 | 1 |  | 2014-11-11T08:00 | 2014-11-11T17:00 | 1 | 0 | no | no | sí | 3 |  |
| 4 | 8 | (nula) | | | | | | | | | | | |
| 5 | 9 | T5 | 1 |  | 2014-11-11T08:00 | 2014-11-11T17:00 | 1 | 0 | no | no | sí | 4 |  |

Recursos: 0 «None» (trabajo).

Asignaciones (tarea → recurso, unidades): 2 → sin recurso, 100 %; 4 → sin recurso, 100 %; 6 → sin recurso, 100 %; 9 → sin recurso, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2014-11-11: `L`.

## `generated/task-links/task-links-project2003-mpp9.mpp`

Formato MPP. Tareas: 17 (de ellas 0 nulas). Recursos: 1. Asignaciones: 16. Calendarios listados: 2.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | task-links-project2003-mpp9 | 0 |  | 2014-10-17T08:00 | 2014-11-03T17:00 | 12 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 1 |  |
| 2 | 2 | Task 2 | 1 |  | 2014-10-20T08:00 | 2014-10-20T17:00 | 1 | 0 | no | no | no | 2 | 1 FS |
| 3 | 3 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 3 |  |
| 4 | 4 | Task 2 | 1 |  | 2014-10-21T08:00 | 2014-10-21T17:00 | 1 | 0 | no | no | no | 4 | 3 FS +1 d |
| 5 | 5 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 5 |  |
| 6 | 6 | Task 2 | 1 |  | 2014-10-22T08:00 | 2014-10-22T17:00 | 1 | 0 | no | no | no | 6 | 5 FS +2 d |
| 7 | 7 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 7 |  |
| 8 | 8 | Task 2 | 1 |  | 2014-10-27T08:00 | 2014-10-27T17:00 | 1 | 0 | no | no | no | 8 | 7 FS +5 d |
| 9 | 9 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | sí | 9 |  |
| 10 | 10 | Task 2 | 1 |  | 2014-11-03T08:00 | 2014-11-03T17:00 | 1 | 0 | no | no | sí | 10 | 9 FS +10 d |
| 11 | 11 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 11 |  |

Recursos: 0 «None» (trabajo).

Asignaciones (tarea → recurso, unidades): 1 → sin recurso, 100 %; 2 → sin recurso, 100 %; 3 → sin recurso, 100 %; 4 → sin recurso, 100 %; 5 → sin recurso, 100 %; 6 → sin recurso, 100 %; 7 → sin recurso, 100 %; 8 → sin recurso, 100 %….

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2014-10-17: `LNNLLLLLNNLLLLLNNL`.

## `generated/task-links/task-links-project2010-mpp14.mpp`

Formato MPP. Tareas: 17 (de ellas 0 nulas). Recursos: 1. Asignaciones: 16. Calendarios listados: 2.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | task-links-project2010-mpp14 | 0 |  | 2014-10-17T08:00 | 2014-11-03T17:00 | 12 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 1 |  |
| 2 | 2 | Task 2 | 1 |  | 2014-10-20T08:00 | 2014-10-20T17:00 | 1 | 0 | no | no | no | 2 | 1 FS |
| 3 | 3 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 3 |  |
| 4 | 4 | Task 2 | 1 |  | 2014-10-21T08:00 | 2014-10-21T17:00 | 1 | 0 | no | no | no | 4 | 3 FS +1 d |
| 5 | 5 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 5 |  |
| 6 | 6 | Task 2 | 1 |  | 2014-10-22T08:00 | 2014-10-22T17:00 | 1 | 0 | no | no | no | 6 | 5 FS +2 d |
| 7 | 7 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 7 |  |
| 8 | 8 | Task 2 | 1 |  | 2014-10-27T08:00 | 2014-10-27T17:00 | 1 | 0 | no | no | no | 8 | 7 FS +5 d |
| 9 | 9 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | sí | 9 |  |
| 10 | 10 | Task 2 | 1 |  | 2014-11-03T08:00 | 2014-11-03T17:00 | 1 | 0 | no | no | sí | 10 | 9 FS +10 d |
| 11 | 11 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 11 |  |

Recursos: 0 «None» (trabajo).

Asignaciones (tarea → recurso, unidades): 1 → sin recurso, 100 %; 2 → sin recurso, 100 %; 3 → sin recurso, 100 %; 4 → sin recurso, 100 %; 5 → sin recurso, 100 %; 6 → sin recurso, 100 %; 7 → sin recurso, 100 %; 8 → sin recurso, 100 %….

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2014-10-17: `LNNLLLLLNNLLLLLNNL`.

## `generated/task-links/task-links-project2010-mspdi.xml`

Formato MSPDI. Tareas: 17 (de ellas 0 nulas). Recursos: 1. Asignaciones: 16. Calendarios listados: 1.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 |  | 0 |  | 2014-10-17T08:00 | 2014-11-03T17:00 | 12 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 1 |  |
| 2 | 2 | Task 2 | 1 |  | 2014-10-20T08:00 | 2014-10-20T17:00 | 1 | 0 | no | no | no | 2 | 1 FS |
| 3 | 3 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 3 |  |
| 4 | 4 | Task 2 | 1 |  | 2014-10-21T08:00 | 2014-10-21T17:00 | 1 | 0 | no | no | no | 4 | 3 FS +1 d |
| 5 | 5 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 5 |  |
| 6 | 6 | Task 2 | 1 |  | 2014-10-22T08:00 | 2014-10-22T17:00 | 1 | 0 | no | no | no | 6 | 5 FS +2 d |
| 7 | 7 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 7 |  |
| 8 | 8 | Task 2 | 1 |  | 2014-10-27T08:00 | 2014-10-27T17:00 | 1 | 0 | no | no | no | 8 | 7 FS +5 d |
| 9 | 9 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | sí | 9 |  |
| 10 | 10 | Task 2 | 1 |  | 2014-11-03T08:00 | 2014-11-03T17:00 | 1 | 0 | no | no | sí | 10 | 9 FS +10 d |
| 11 | 11 | Task 1 | 1 |  | 2014-10-17T08:00 | 2014-10-17T17:00 | 1 | 0 | no | no | no | 11 |  |

Recursos: 0 «None» (trabajo).

Asignaciones (tarea → recurso, unidades): 1 → sin recurso, 100 %; 2 → sin recurso, 100 %; 3 → sin recurso, 100 %; 4 → sin recurso, 100 %; 5 → sin recurso, 100 %; 6 → sin recurso, 100 %; 7 → sin recurso, 100 %; 8 → sin recurso, 100 %….

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2014-10-17: `LNNLLLLLNNLLLLLNNL`.

## `generated/task-links/task-links-project98.mpx`

Formato MPX. Tareas: 17 (de ellas 0 nulas). Recursos: 0. Asignaciones: 0. Calendarios listados: 1.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | task-links-project98 | 0 |  | 2014-10-17T00:00 | 2014-11-03T00:00 | 12 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Task 1 | 1 |  | 2014-10-17T00:00 | 2014-10-17T00:00 | 1 | 0 | no | no | no | 1 |  |
| 2 | 2 | Task 2 | 1 |  | 2014-10-20T00:00 | 2014-10-20T00:00 | 1 | 0 | no | no | no | 2 | 1 FS |
| 3 | 3 | Task 1 | 1 |  | 2014-10-17T00:00 | 2014-10-17T00:00 | 1 | 0 | no | no | no | 3 |  |
| 4 | 4 | Task 2 | 1 |  | 2014-10-21T00:00 | 2014-10-21T00:00 | 1 | 0 | no | no | no | 4 | 3 FS +1 d |
| 5 | 5 | Task 1 | 1 |  | 2014-10-17T00:00 | 2014-10-17T00:00 | 1 | 0 | no | no | no | 5 |  |
| 6 | 6 | Task 2 | 1 |  | 2014-10-22T00:00 | 2014-10-22T00:00 | 1 | 0 | no | no | no | 6 | 5 FS +2 d |
| 7 | 7 | Task 1 | 1 |  | 2014-10-17T00:00 | 2014-10-17T00:00 | 1 | 0 | no | no | no | 7 |  |
| 8 | 8 | Task 2 | 1 |  | 2014-10-27T00:00 | 2014-10-27T00:00 | 1 | 0 | no | no | no | 8 | 7 FS +5 d |
| 9 | 9 | Task 1 | 1 |  | 2014-10-17T00:00 | 2014-10-17T00:00 | 1 | 0 | no | no | sí | 9 |  |
| 10 | 10 | Task 2 | 1 |  | 2014-11-03T00:00 | 2014-11-03T00:00 | 1 | 0 | no | no | sí | 10 | 9 FS +10 d |
| 11 | 11 | Task 1 | 1 |  | 2014-10-17T00:00 | 2014-10-17T00:00 | 1 | 0 | no | no | no | 11 |  |

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2014-10-17: `LNNLLLLLNNLLLLLNNL`.

## `legacy/sample.mpx`

Formato MPX. Tareas: 20 (de ellas 0 nulas). Recursos: 2. Asignaciones: 2. Calendarios listados: 4.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | sample | 0 |  | 2003-01-07T00:00 | 2003-03-18T00:00 | 50 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | First Task | 1 |  | 2003-01-07T00:00 | 2003-03-18T00:00 | 50 | 0 | no | sí | sí | 1 |  |
| 2 | 2 | Second Task | 2 | 1 | 2003-01-07T00:00 | 2003-03-18T00:00 | 100 | 0 | no | no | sí | 1.1 |  |
| 3 | 3 | Third task | 2 | 1 | 2003-01-07T00:00 | 2003-01-07T00:00 | 0 | 0 | sí | no | no | 1.2 |  |
| 4 | 6 | Recurring Task | 1 |  | 2003-02-03T00:00 | 2003-03-03T00:00 | 21 | 0 | no | sí | no | 1.3 |  |
| 5 | 7 | Recurring Task 1 | 2 | 6 | 2003-02-03T00:00 | 2003-02-03T00:00 | 1 | 0 | no | no | no | 1.3.1 |  |
| 6 | 8 | Recurring Task 2 | 2 | 6 | 2003-03-03T00:00 | 2003-03-03T00:00 | 1 | 0 | no | no | no | 1.3.2 |  |
| 7 | 19 | Task Relationships | 1 |  | 2003-01-07T00:00 | 2003-01-09T00:00 | 3 | 0 | no | sí | no | 3 |  |
| 8 | 9 | Related Task 1a | 2 | 19 | 2003-01-07T00:00 | 2003-01-07T00:00 | 1 | 0 | no | no | no | 3.1 |  |
| 9 | 10 | Related Task 1b | 2 | 19 | 2003-01-08T00:00 | 2003-01-08T00:00 | 1 | 0 | no | no | no | 3.2 | 9 FS |
| 10 | 11 | Related Task 2a | 2 | 19 | 2003-01-07T00:00 | 2003-01-07T00:00 | 1 | 0 | no | no | no | 3.3 |  |
| 11 | 12 | Related Task 2b | 2 | 19 | 2003-01-09T00:00 | 2003-01-09T00:00 | 1 | 0 | no | no | no | 3.4 | 11 FS +1 d, 10 FS |

Recursos: 1 «First Resource» (trabajo); 2 «Second Resource» (trabajo).

Asignaciones (tarea → recurso, unidades): 2 → 1, 50 %; 2 → 2, 75 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2003-01-07: `LLLLNNLLLLLNNLLLLLNNLLLLLNNLLLLLNNLLLLLNNL`.

## `sample.de.mpx`

La implementación de referencia no lo lee sin que se le indique el idioma (alemán). Es el mismo proyecto que `legacy/sample.mpx` guardado por un Project en alemán: el resultado esperado es el de ese archivo, tarea por tarea.


## `mspdinulltasks.xml`

Formato MSPDI. Tareas: 9 (de ellas 3 nulas). Recursos: 1. Asignaciones: 3. Calendarios listados: 1.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | Project1 | 0 |  | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Task 1 | 1 |  | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | sí | sí | 1 |  |
| 2 | 2 | (nula) | | | | | | | | | | | |
| 3 | 3 | Task 2 | 2 | 1 | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | no | sí | 1.1 |  |
| 4 | 4 | Task 3 | 2 | 1 | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | no | sí | 1.2 |  |
| 5 | 5 | (nula) | | | | | | | | | | | |
| 6 | 6 | Task 4 | 1 |  | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | sí | sí | 2 |  |
| 7 | 7 | (nula) | | | | | | | | | | | |
| 8 | 8 | Task 5 | 2 | 6 | 2008-11-03T09:00 | 2008-11-14T12:00 | 10 | 0 | no | no | sí | 2.1 |  |

Recursos: 0 «None» (trabajo).

Asignaciones (tarea → recurso, unidades): 3 → sin recurso, 100 %; 4 → sin recurso, 100 %; 8 → sin recurso, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2008-11-03: `LLLLLNNLLLLL`.

## `mspdirelations.xml`

Formato MSPDI. Tareas: 6 (de ellas 0 nulas). Recursos: 1. Asignaciones: 5. Calendarios listados: 1.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 |  | 0 |  | 2006-09-21T08:00 | 2006-09-25T17:00 | 3 | 0 | no | sí | sí | 0 |  |
| 1 | 1 | Task 1 | 1 |  | 2006-09-21T08:00 | 2006-09-21T17:00 | 1 | 0 | no | no | sí | 1 |  |
| 2 | 2 | Task 2 | 1 |  | 2006-09-22T08:00 | 2006-09-22T17:00 | 1 | 0 | no | no | sí | 2 | 1 FS |
| 3 | 3 | Task 3 | 1 |  | 2006-09-25T08:00 | 2006-09-25T17:00 | 1 | 0 | no | no | sí | 3 | 2 SS +1 d |
| 4 | 4 | Task 4 | 1 |  | 2006-09-25T08:00 | 2006-09-25T17:00 | 1 | 0 | no | no | sí | 4 | 3 FF |
| 5 | 5 | Task 5 | 1 |  | 2006-09-22T08:00 | 2006-09-25T08:00 | 1 | 0 | no | no | no | 5 | 4 SF |

Recursos: 0 «None» (trabajo).

Asignaciones (tarea → recurso, unidades): 1 → sin recurso, 100 %; 2 → sin recurso, 100 %; 3 → sin recurso, 100 %; 4 → sin recurso, 100 %; 5 → sin recurso, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2006-09-21: `LLNNL`.

## `PredecessorCalendar.xer`

Formato XER. Tareas: 2 (de ellas 0 nulas). Recursos: 0. Asignaciones: 0. Calendarios listados: 1.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 1 | 355248 | TEST PROJECT | 1 |  | 2019-06-10T08:00 | 2019-06-12T17:00 | 3 | 100 | no | sí | no | TEST |  |
| 2 | 1338401 | Test | 2 | 355248 | 2019-06-10T08:00 | 2019-06-12T17:00 | 3 | 100 | no | no | no | TEST |  |

Primer calendario: 44739 «5 Day»; laborable (L) o no (N) desde 2019-06-10: `LLL`.

## `assignment/resource-rates-test.xer`

Formato XER. Tareas: 2 (de ellas 0 nulas). Recursos: 2. Asignaciones: 5. Calendarios listados: 1.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 1 | 3680 | Resource Rates Test | 1 |  | 2022-08-22T08:00 | 2022-09-30T17:00 | 30 | 0 | no | sí | no | NEWPROJ |  |
| 2 | 35845 | Activity 1 | 2 | 3680 | 2022-08-22T08:00 | 2022-09-30T17:00 | 30 | 0 | no | no | no | NEWPROJ |  |

Recursos: 1316 «Resource 1» (trabajo); 332 «Role 1» (trabajo).

Asignaciones (tarea → recurso, unidades): 35845 → 1316, 100 %; 35845 → 1316, 100 %; 35845 → 1316, 100 %; 35845 → 1316, 100 %; 35845 → 1316, 100 %.

Primer calendario: 597 «Standard 5 Day Workweek»; laborable (L) o no (N) desde 2022-08-22: `LLLLLNNLLLLLNNLLLLLNNLLLLLNNLLLLLNNLLLLL`.

## `assignment/assignment-deletion/sf248.mpp`

Formato MPP. Tareas: 4 (de ellas 0 nulas). Recursos: 3. Asignaciones: 2. Calendarios listados: 4.

| ID | ID único | Nombre | Nivel | Madre | Comienzo | Fin | Días | % | Hito | Resumen | Crítica | EDT | Pred. |
|---:|---:|---|---:|---:|---|---|---:|---:|---|---|---|---|---|
| 0 | 0 | Project1 | 0 |  | 2014-08-01T08:00 | 2014-08-05T17:00 | 3 | 0 | no | sí | sí | 0 |  |
| 2 | 86 | Task1 | 1 |  | 2014-08-01T08:00 | 2014-08-05T17:00 | 3 | 0 | no | sí | sí | 1 |  |
| 3 | 87 |  | 2 | 86 | 2014-08-01T08:00 | 2014-08-04T17:00 | 2 | 0 | no | no | sí | 1.1 |  |
| 4 | 41 | Task2 | 1 |  | 2014-08-01T08:00 | 2014-08-05T17:00 | 3 | 0 | no | no | sí | 2 |  |

Recursos: 56 «Roshan» (trabajo); 57 «Anil» (trabajo); 58 «Vijay» (trabajo).

Asignaciones (tarea → recurso, unidades): 41 → 58, 100 %; 86 → 57, 100 %.

Primer calendario: 1 «Standard»; laborable (L) o no (N) desde 2014-08-01: `LNNLL`.

Nota sobre `sf248.mpp`: es el archivo con registros residuales comentado en el documento 04, § 1. La tabla de arriba es
la respuesta de la implementación de referencia (con una tarea sin nombre y un hueco en los ID); el resultado que pide
esta especificación son tres tareas: la 0 «Project1», «Task1» (ID único 86, ID 1) y «Task2» (ID único 41, ID 2), sin
vínculos entre ellas.

## `dump/c.mpp` (fuera de `junit/data`)

Archivo MPP14 guardado por Project 2016 o posterior, en español. Datos obtenidos con el lector de comprobación escrito
a partir de esta especificación (no con la implementación de referencia):

- 55 tareas, ninguna nula: la tarea 0 «Cronongrama de Ingeniería de facilidades» (sic), 15 tareas resumen más y 39
  tareas sin subtareas. 36 vínculos vigentes. Un recurso.
- Proyecto: del 2025-11-28 08:00 al 2026-01-23 18:00; 480 minutos por día, 2880 por semana, 24 días por mes; moneda
  «S/»; calendario del proyecto «Calendario lunes - viernes» (ID único 3), que trabaja de lunes a sábado de 08:00 a
  13:00 y de 15:00 a 18:00, con cuatro excepciones no laborables: 2025-12-08, 2025-12-09, 2025-12-25 y 2026-01-01.
  Así, 2025-12-06 (sábado) es laborable, 2025-12-07 (domingo) no, y 2025-12-10 sí.
- Primeras tareas en orden de ID:

| ID | ID único | Nombre | Nivel | Madre (campo 160) | Comienzo | Fin | Duración |
|---:|---:|---|---:|---:|---|---|---|
| 0 | 0 | Cronongrama de Ingeniería de facilidades | 0 | −1 | 2025-11-28 08:00 | 2026-01-23 18:00 | 45 d |
| 1 | 55 | Inicio | 1 | 0 | 2025-11-28 08:00 | 2025-11-28 08:00 | 0 d |
| 2 | 73 | Ingeniería de factivilidad | 1 | 0 | 2025-11-28 08:00 | 2026-01-23 18:00 | 45 d |
| 3 | 59 | ACTIVIDADES | 2 | 73 | 2025-11-28 08:00 | 2025-12-11 18:00 | 10 d |
| 4 | 2 | Preliminares | 3 | 59 | 2025-11-28 08:00 | 2025-12-02 18:00 | 4 d |
| 5 | 3 | Reunion de KOM | 4 | 2 | 2025-11-28 08:00 | 2025-11-28 18:00 | 1 d |

  Ninguna tarea trae EDT guardada: se genera (existe, por ejemplo, la «2.1.1»). El título del resumen del documento
  está en UTF-8 (página de códigos 65001).

