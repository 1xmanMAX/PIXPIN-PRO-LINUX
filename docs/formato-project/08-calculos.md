# 08. Lo que Project no guarda: reglas de cálculo

Varios datos que el producto muestra no están en el `.mpp` (o no en todos los formatos) y hay que deducirlos:

- si una tarea es **resumen**;
- la **holgura total**;
- si una tarea es **crítica**;
- la **EDT** y el **número de esquema** cuando faltan;
- la jerarquía, cuando el formato solo da el nivel de esquema;
- si una fecha es **laborable** (para sombrear los días no laborables) y cuánto tiempo de trabajo hay entre dos
  instantes.

Estas reglas valen para todos los formatos salvo donde se indique (XER tiene las suyas en el documento 11).

## 1. Conversión entre unidades de tiempo

Toda conversión pasa por minutos, con tres parámetros del proyecto: minutos por día (*mpd*, 480 por defecto), minutos
por semana (*mps*, 2400) y días por mes (*dpm*, 20).

| Unidad | Minutos que vale una unidad |
|---|---|
| minuto, minuto transcurrido | 1 |
| hora, hora transcurrida | 60 |
| día | *mpd* |
| semana | *mps* |
| mes | *mpd* × *dpm* |
| año | *mps* × 52 |
| día transcurrido | 1440 |
| semana transcurrida | 10 080 |
| mes transcurrido | 43 200 (30 días) |
| año transcurrido | 524 160 (52 semanas de 7 días) |

Para pasar un valor de la unidad A a la B: se multiplica por los minutos de A y se divide por los de B. Si los minutos
de B son 0 (parámetro del proyecto a cero), el resultado es 0. Los porcentajes no se convierten.

La conversión «a días» que usa el modelo de salida para presentar duraciones y holguras es distinta en un punto: las
unidades **transcurridas** se pasan a **días de calendario** (minutos / 1440, horas / 24, semanas × 7, meses × 30,
años × 365), no a días laborables. Ver documento 12, § 3.

## 2. Tiempo laborable de un calendario

### 2.1. Horas de trabajo de una fecha

Son la lista de tramos [desde, hasta) en minutos desde medianoche que resulta de aplicar el documento 05, § 7
(excepciones → semana laboral con vigencia → semana tipo → herencia del calendario base). En los formatos de texto las
excepciones periódicas ya vienen desplegadas en fechas y la regla es la misma.

Una fecha es **laborable** si tiene al menos un tramo. Sin calendario alguno (archivo sin calendarios), el producto
considera laborables de lunes a viernes.

### 2.2. Trabajo entre dos instantes

El tiempo laborable entre los instantes A y B (A ≤ B) de un calendario es la suma, para cada fecha desde la de A hasta
la de B, de la parte de sus tramos que queda dentro del intervalo: en la fecha de A solo cuenta lo que hay después de
la hora de A; en la fecha de B, lo que hay antes de la hora de B; las fechas intermedias cuentan enteras. Si B < A, el
resultado es el de (B, A) con signo negativo. Si A y B son la misma fecha y hora, es 0.

Hay que acotar el recorrido (por ejemplo a 200 000 días) para que dos fechas absurdas no bloqueen el programa.

Ejemplo: calendario estándar (lunes a viernes, 08:00–12:00 y 13:00–17:00). De viernes 17:00 a lunes 08:00 → 0 minutos.
De lunes 08:00 a martes 17:00 → 960 minutos. De lunes 10:00 a lunes 15:00 → 240 minutos (10–12 y 13–15).

## 3. Holgura total

Project no guarda la holgura total. Se calcula por tarea, a partir de sus fechas tempranas y tardías, **en la unidad
de la duración de la tarea**.

Calendario de la tarea: el suyo propio si lo tiene; si no, el del proyecto.

1. Si la tarea no tiene duración, no tiene holgura total.
2. **Holgura de comienzo** = trabajo entre el comienzo temprano y el comienzo tardío. **Holgura de fin** = trabajo entre
   el fin temprano y el fin tardío. (Si falta alguna de las dos fechas, esa holgura no existe.)
   - Si la restricción de la tarea es «lo más tarde posible», ambas valen 0.
   - Si la unidad de la duración es **transcurrida**, el «trabajo» es simplemente el tiempo de reloj entre las dos
     fechas (no se mira el calendario).
   - Si no hay calendario, el trabajo es 0.
   - El resultado, en minutos, se convierte a la unidad de la duración: minutos tal cual; horas / 60; días / *mpd*;
     semanas / *mps*; meses / (*mpd* × *dpm*); y las transcurridas con sus equivalencias de § 1. Para unidades de
     porcentaje o años no se calcula (sin holgura).
3. Si la tarea **tiene comienzo real**, la holgura total es la **holgura de fin**.
4. Si no, es la **menor** de las dos; si falta alguna, no hay holgura total.

La holgura puede ser negativa (la tarea va tarde respecto a una restricción o fecha límite).

Los formatos de texto traen la holgura total escrita (MSPDI `TotalSlack`, MPX campo 94, XER `total_float_hr_cnt`): ahí
se lee y no se calcula.

## 4. Tarea crítica

Una tarea es **crítica** cuando se cumplen todas estas condiciones:

1. no es una tarea nula;
2. no tiene fin real;
3. tiene holgura total (§ 3);
4. su holgura total, expresada en días, es **menor o igual que el límite** de holgura crítica del proyecto (propiedad
   37748756, en días; casi siempre 0). Con límite 0 basta con que la holgura sea ≤ 0, sin convertir;
5. su porcentaje completado (parte entera) no es 100;
6. no es una tarea **manual con textos**: en MPP14, una tarea programada manualmente, sin comienzo real, que tiene
   presente alguno de los datos variables «Start Text» (1285), «Finish Text» (1286) o «Duration Text» (1287) —**aunque
   sea como cadena vacía**— nunca se marca crítica.

Sobre la condición 6: es el comportamiento de la implementación de referencia, y con él coincide la marca de crítica
en 8628 de 8629 tareas de las muestras. En las muestras, 1319 tareas manuales traen esos datos (1307 de ellas vacíos)
y 329 no. No se ha podido contrastar con lo que muestra Project para esas tareas; se mantiene por compatibilidad con
el lector actual y se señala como punto débil.

En MSPDI la marca viene en el archivo (`Critical`); en MPX, si viene la columna 82 se usa y si no se calcula (documento
10, § 7); en XER, documento 11, § 8.

## 5. Jerarquía, resumen, EDT y número de esquema

### 5.1. Madre de cada tarea a partir del nivel

Cuando el formato no da la madre (MPX, MSPDI, MPP8, o un `.mpp` sin el campo 160), se deduce recorriendo las tareas
**en orden de ID** y llevando la «cadena de madres abiertas»:

- una tarea nula no participa (no tiene madre ni puede serlo);
- para cada tarea de nivel *n*, se cierran las madres abiertas de nivel ≥ *n*; la madre es la última que queda abierta
  (si no queda ninguna, la tarea es de primer nivel); y la tarea pasa a ser la última abierta.

Con una sola tarea en el archivo no hay jerarquía que armar.

### 5.2. Madre en el modelo de salida

En el modelo de salida, **las tareas de primer nivel no tienen madre**: aunque en el archivo cuelguen de la tarea de
resumen del proyecto (ID único 0, nivel 0), su madre se entrega vacía. Solo tienen madre las tareas de nivel 2 o más.

### 5.3. Resumen

Una tarea es resumen si alguna tarea la tiene por madre (contando aquí también a la tarea de resumen del proyecto como
madre de las de primer nivel), o si es un proyecto insertado (documento 04, § 9.2). En MSPDI la tarea de ID único 0 es
siempre resumen.

### 5.4. EDT (WBS) y número de esquema

Se recorren las tareas no nulas en orden de ID, contando para cada madre cuántas hijas lleva (*k* = posición de la
tarea entre sus hermanas, empezando en 1).

- **Número de esquema**: la tarea de resumen del proyecto tiene «0». Una tarea de primer nivel tiene *k*. Las demás, el
  número de su madre + «.» + *k* (si el de la madre es «0», solo *k*).
- **EDT**: si el archivo trae la EDT de la tarea, se respeta. Si no la trae, se genera igual que el número de esquema
  pero encadenando la EDT de la madre: EDT de la madre + «.» + *k* (o solo *k* si la madre es la tarea de resumen del
  proyecto o no tiene EDT; «0» para la propia tarea de resumen del proyecto).

Hecho observado: en los `.mpp`, el dato variable de la EDT **casi nunca está** (solo en 43 de 8629 tareas de las
muestras): Project la guarda solo cuando el usuario la ha cambiado. Generándola así coincide con la referencia en 8477
de 8478 tareas (la excepción es de `sf248.mpp`).

## 6. Vínculos que se descartan

Antes de entregar los vínculos: los que apuntan a tareas inexistentes o a la propia tarea, los repetidos, y los de una
tarea resumen hacia sus propias subtareas (se reconoce porque el número de esquema de la sucesora empieza por el de la
predecesora seguido de un punto).

## 7. Calendario del proyecto y calendarios sin uso

- El calendario del proyecto es el indicado por el archivo (por nombre en `.mpp` y MPX, por ID único en MSPDI y XER);
  si no existe, el calendario base llamado «Standard»; si no, el primer calendario base; si no hay ninguno, el proyecto
  no tiene calendario.
- Los calendarios derivados que no usa ningún recurso válido no se entregan.
