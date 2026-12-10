# 05. `.mpp` (MPP9/12/14): calendarios

Un calendario dice, para cada fecha, si se trabaja y en qué horas. Consta de:

- una **semana tipo**: para cada día de la semana, «laborable con estas horas», «no laborable» o «heredado»;
- **excepciones**: fechas o tramos de fechas con horas distintas (o sin horas: feriados). Desde Project 2007 pueden
  ser **periódicas** («el segundo martes de cada mes»);
- desde Project 2007, **semanas laborales** con vigencia: semanas tipo alternativas válidas entre dos fechas.

Hay calendarios **base** (completos) y calendarios **derivados**, que pertenecen a un recurso y heredan de un base
todo lo que no definen. Los calendarios de MPP8 están en el documento 07.

## 1. Flujos

«TBkndCal» / «FixedMeta» (10 bytes por elemento), «FixedData» (registros de 12 bytes; puede estar cifrado), «VarMeta»,
«Var2Data». En MPP12/14 existen además «Fixed2Meta» y «Fixed2Data», que no se necesitan.

Datos variables de un calendario (clave → contenido):

| Clave | Contenido |
|---:|---|
| 1 | **Nombre** (UTF-16LE) |
| 3 | Datos del calendario en **MPP9** (§ 4) |
| 8 | Datos del calendario en **MPP12 y MPP14** (§ 4) |

## 2. Registros de calendario

Se recorren los elementos de «FixedMeta». Se saltan los que tienen los bits `0x04` (cabeceras: son los cuatro
primeros) o `0x02` (**calendario eliminado**). El registro de 12 bytes contiene tres `i32`:

| Versión | Offset 0 | Offset 4 | Offset 8 |
|---|---|---|---|
| MPP9, MPP12, MPP14/2010 | ID único del calendario | ID único del calendario base | ID único del recurso |
| MPP14/2013+ | ID único del calendario base | ID único del recurso | ID único del calendario |

Reglas:

- ID único del calendario ≤ 0: se ignora. Si un ID único se repite, vale el primero.
- Es un **calendario base** si su «base» es ≤ 0 (se ven −1 y 0) o igual a su propio ID. Si no, es **derivado** de ese
  base.
- El «recurso» de un calendario derivado es el recurso dueño: **el calendario de un recurso es el calendario derivado
  cuyo campo «recurso» es su ID único** (vale el último registro si hubiera varios). En un calendario base ese campo
  suele ser −1 o 0; si es mayor que 0, ese recurso usa directamente el calendario base.
- Un calendario derivado cuyo base no existe se descarta.
- Para el modelo de salida, además, se descartan los calendarios derivados cuyo recurso no figura entre los recursos
  válidos (documento 04, § 5): por ejemplo, el del recurso interno de ID único 0.
- Los calendarios derivados no tienen nombre propio (clave 1 ausente). Para mostrarlos se usa el nombre del recurso.

Ejemplo verificado (`mpp14resource.mpp`, Project 2010): registros (1, −1, −1) = calendario base 1 «Standard»;
(2, 1, 0) = derivado de 1, del recurso 0; (3, 1, 1) = derivado de 1, del recurso 1. En
`ResourceIdAndUniqueId-project2013-mpp14.mpp` (Project 2013): (0, 0, 1) = base 1; (1, 0, 2) = derivado de 1, recurso 0;
(1, 11, 13) = calendario 13, derivado de 1, del recurso 11. Ese mismo archivo tiene diez registros con el bit `0x02`
(calendarios 3 a 12, con base y recurso a cero): esta especificación los descarta; la implementación de referencia los
lista como calendarios base sin nombre.

**Calendario del proyecto**: el calendario base cuyo nombre coincide con la propiedad 37748750 del proyecto. Si no hay
coincidencia: el base llamado «Standard»; si no, el primer calendario base.

## 3. Registro de un día (60 bytes)

Tanto la semana tipo como las semanas laborales y las horas por defecto se componen de registros de día de 60 bytes:

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 2 | Indicador: **1 = «por defecto»** (el día no está definido aquí); otro valor = definido |
| 2 | 2 | Número de tramos horarios (0 a 5). 0 = día **no laborable** |
| 4 | 4 | Desconocido |
| 8 | 2 × 5 | Hora de comienzo de cada tramo (décimas de minuto desde medianoche) |
| 18 | 2 | Desconocido |
| 20 | 4 × 5 | Duración de cada tramo (décimas de minuto) |
| 40 | 20 | Desconocido |

Fin del tramo = comienzo + duración. Si el fin da exactamente 24:00 se representa como «fin del día» (1440 minutos);
si lo supera, da la vuelta (módulo 24 horas). En la semana tipo y en las excepciones la duración se lee de los 16 bits
bajos; en las semanas laborales se lee como `i32` y se ignoran los tramos cuya duración no esté entre 1 y 14 400.

Los siete registros van siempre en el orden **domingo, lunes, …, sábado**.

**Horas por defecto.** La propiedad 37753736 del proyecto contiene siete registros de día: desde el offset 0 en
MPP12/14 (420 bytes) y desde el offset 4 en MPP9 (424 bytes). Son las horas de un día «por defecto» en los calendarios
base. Si un día de esas horas por defecto está a su vez marcado «por defecto», o la propiedad no existe, valen las
horas estándar: lunes a viernes de 08:00 a 12:00 y de 13:00 a 17:00; sábado y domingo no laborables.

## 4. Datos de un calendario

### 4.1. MPP12 y MPP14 (clave 8)

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 420 | Semana tipo: siete registros de día |
| 420 | 2 | Número de excepciones *n* |
| 422 | 2 | Desconocido |
| 424 | … | *n* excepciones (§ 4.3), de longitud variable |
| … | 4 | Desconocido (cabecera de las semanas laborales) |
| … | … | Semanas laborales (§ 4.4) hasta el final del bloque |

Si el bloque mide 420 bytes o menos, no hay excepciones ni semanas laborales.

### 4.2. MPP9 (clave 3)

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 2 | Número de excepciones *n* |
| 2 | 2 | Desconocido |
| 4 | 420 | Semana tipo: siete registros de día |
| 424 | 64 × *n* | Excepciones de 64 bytes |

Excepción de MPP9 (64 bytes):

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 2 | Fecha inicial (solo fecha, documento 03, § 3.2) |
| 2 | 2 | Fecha final (inclusive) |
| 6 | 2 | Número de tramos horarios (0 = no laborable) |
| 12 | 2 × 5 | Comienzos de los tramos |
| 24 | 4 × 5 | Duraciones de los tramos |

No hay excepciones periódicas ni semanas laborales en MPP9.

### 4.3. Excepción de MPP12/MPP14

Cada excepción ocupa 92 bytes más su nombre:

| Offset | Tamaño | Contenido |
|---:|---:|---|
| 0 | 2 | Fecha inicial |
| 2 | 2 | Fecha final (inclusive). En una excepción periódica, la fecha de la última repetición |
| 4 | 2 | Número de repeticiones |
| 14 | 2 | Número de tramos horarios (0 = no laborable) |
| 20 | 2 × 5 | Comienzos de los tramos |
| 32 | 4 × 5 | Duraciones de los tramos |
| 72 | 2 | **Tipo de periodicidad** (ver abajo) |
| 76 | 4 | Parámetros de la periodicidad (ver abajo) |
| 88 | 4 | Longitud *L* del nombre en bytes (`i32`) |
| 92 | *L′* | Nombre en UTF-16LE terminado en nulo; *L′* = *L* redondeado hacia arriba a múltiplo de 4 |

La excepción siguiente empieza en `92 + L′`. Una longitud negativa indica datos dañados: se deja de leer.

Tipo de periodicidad y parámetros (bytes en los offsets 76, 77, 78 y 79 de la excepción):

| Tipo | Significado | Parámetros |
|---:|---|---|
| 0 | No periódica (algunos archivos) | — |
| 1 | Diaria, cada día | — |
| 7 | Diaria, cada *N* días | *N* = `u16` en 76 |
| 6 | Semanal | Byte 76: días de la semana como bits (domingo `0x01`, lunes `0x02`, martes `0x04`, miércoles `0x08`, jueves `0x10`, viernes `0x20`, sábado `0x40`). `u16` en 78: cada cuántas semanas |
| 4 | Mensual, día fijo del mes | Byte 76: día del mes (1–31). Byte 78: cada cuántos meses |
| 5 | Mensual, día relativo («el segundo martes») | Byte 76: posición (0 primero, 1 segundo, 2 tercero, 3 cuarto, 4 último). Byte 77: día de la semana + 2 (3 domingo, 4 lunes, … 9 sábado). `u16` en 78: cada cuántos meses |
| 2 | Anual, fecha fija | Byte 76: mes − 1 (0 enero … 11 diciembre). Byte 77: día del mes |
| 3 | Anual, día relativo | Byte 76: mes − 1. Byte 77: posición (0–4, como arriba). Byte 78: día de la semana + 2 |

(Solo cuenta el byte bajo de la máscara semanal: el byte 77 puede traer basura.)

Estos códigos y parámetros son los mismos que MSPDI escribe en `Type`, `Period`, `DaysOfWeek`, `MonthDay`,
`MonthItem`, `MonthPosition` y `Month` (documento 09, § 5).

Verificación: en `generated/calendar-recurring-exceptions` (7 archivos MPP12/MPP14 de Project 2007 a 2016, 27
excepciones con nombre en cada uno: «Daily 1»…«Yearly Absolute 3»), cada excepción leída así coincide campo a campo
con la del XML del mismo proyecto.

**Una excepción de tipo 1 (diaria, cada día)** no es en realidad periódica: es un tramo continuo de la fecha inicial a
la final. Lo mismo vale para el tipo 7 con *N* = 1.

### 4.4. Semanas laborales (MPP12/MPP14)

Tras la última excepción hay 4 bytes y luego, repetido mientras queden al menos 436 bytes:

| Tamaño | Contenido |
|---:|---|
| 420 | Siete registros de día (indicador 1 = ese día no se redefine: vale el de la semana tipo) |
| 2 | Fecha inicial de vigencia |
| 2 | Fecha final de vigencia (inclusive) |
| 8 | Desconocido |
| 4 | Longitud *L* del nombre en bytes |
| *L′* | Nombre UTF-16LE (*L* redondeado a múltiplo de 4) |

**(Sin verificar con muestras: ningún archivo del juego de pruebas trae semanas laborales con vigencia. La estructura
se documenta según el lector actual.)**

## 5. Interpretación de la semana tipo

Para cada día de la semana, según su registro:

| Registro | En un calendario base | En un calendario derivado |
|---|---|---|
| Indicador 1 («por defecto») | Toma las horas por defecto del proyecto para ese día (§ 3): laborable si allí tiene tramos | **Heredado**: vale lo que diga el calendario base |
| Definido, 0 tramos | No laborable | No laborable |
| Definido, con tramos | Laborable con esos tramos | Laborable con esos tramos |

Si un calendario **no tiene bloque de datos** (falta la clave 3 u 8):

- base: usa las horas por defecto del proyecto en los siete días; si tampoco existen, la semana estándar (lunes a
  viernes, 08:00–12:00 y 13:00–17:00);
- derivado: los siete días heredados y sin excepciones.

## 6. Despliegue de una excepción periódica

Una excepción periódica equivale a una lista de fechas sueltas, cada una con las mismas horas (y el mismo nombre). El
modelo de salida las quiere **ya desplegadas**. Datos de partida: fecha inicial *I*, fecha final *F* (puede faltar),
número de repeticiones *R*, y los parámetros del tipo.

**Cuándo parar.** Si hay fecha final, se generan las fechas ≤ *F*. Si no la hay, se generan *R* fechas (al menos
una). En los archivos de Project vienen ambas y son coherentes: la fecha final es la de la repetición número *R*.
Conviene imponer además un tope (20 000 fechas).

**Diaria cada *N* días** (*N* ≥ 2): *I*, *I* + *N*, *I* + 2*N*, …

**Semanal** (días marcados *D*, cada *N* semanas): se parte de la semana (de domingo a sábado) que contiene a *I*. En
esa semana y en cada *N*-ésima semana siguiente, se toman los días marcados en orden de domingo a sábado, descartando
los anteriores a *I*. Si no hay ningún día marcado, no hay fechas.

**Mensual, día fijo *d***, cada *N* meses: el primer mes es el de *I* si *d* ≥ día de *I*; si no, el siguiente. En
cada mes elegido la fecha es el día *d*, o el último día del mes si el mes tiene menos de *d* días. Luego se avanza
*N* meses. Si *d* < 1, no hay fechas.

**Mensual, día relativo** (posición *p*, día de la semana *w*), cada *N* meses: empezando por el mes de *I*, la fecha
de cada mes es la *p*-ésima vez que cae *w* en ese mes (posición «último» = la última vez que cae *w* en el mes). Se
descartan las fechas anteriores a *I* (sin que cuenten como repetición) y se avanza *N* meses.

**Anual, fecha fija** (mes *m*, día *d*): la fecha de cada año es el día *d* del mes *m* (o el último día de ese mes
si no existe, p. ej. 29 de febrero). El primer año es el de *I* si esa fecha no es anterior a *I*; si no, el siguiente.
Se avanza de año en año. El período no se usa.

**Anual, día relativo** (mes *m*, posición *p*, día de la semana *w*): como la mensual relativa, pero solo en el mes
*m* de cada año, descartando las fechas anteriores a *I*.

Verificación: para las 27 excepciones de cada uno de los 7 archivos citados, desplegar con el número de repeticiones
(sin mirar la fecha final) termina exactamente en la fecha final guardada, y desplegar hasta la fecha final da
exactamente ese número de fechas. Ejemplos: «Weekly 2 Tuesday» (desde 2001-01-01, martes, cada 2 semanas, 4 veces) →
última fecha 2001-02-13; «Monthly Relative 2» (desde 2002-01-01, segundo martes, cada 3 meses, 4 veces) → 2002-10-08;
«Yearly Relative 2» (desde 2004-01-01, mes 3 = abril, posición 1 = segundo, día 6 − 2 = 4 = miércoles contando
domingo = 1; 5 veces) → 2004-04-14, 2005-04-13, 2006-04-12, 2007-04-11 y 2008-04-09, que es la fecha final guardada.

Si una excepción periódica se despliega en **una sola fecha**, se trata como excepción simple de ese día.

## 7. Qué manda en una fecha

Para saber las horas de trabajo de una fecha en un calendario:

1. Si la fecha cae en una **excepción** del calendario, valen las horas de la excepción (sin tramos = no laborable).
   Si varias excepciones cubren la fecha, el orden de precedencia, de menor a mayor, es: periódicas semanales,
   mensuales, anuales, diarias y, por encima de todas, las no periódicas; dentro de un mismo grupo, la que aparece
   después en el archivo.
2. Si no, y el calendario es derivado, se miran las excepciones del **calendario base** (y así hacia arriba).
3. Si no hay excepción: si la fecha cae en la vigencia de una **semana laboral** del calendario (o, si es derivado, de
   su base), vale el día de esa semana laboral, salvo que esté marcado «por defecto».
4. Si no: el día de la **semana tipo**. Laborable → sus tramos; no laborable → ninguno; heredado → se pregunta al
   calendario base por ese día de la semana (sin volver a mirar excepciones).
5. Sin calendario base al que preguntar: no laborable.

La herencia debe recorrerse con tope de pasos (un archivo dañado puede hacer que un calendario herede de sí mismo).

Verificación: laborable/no laborable de 3132 calendarios en los días que van del comienzo al fin de cada proyecto de
muestra (67 268 días en total) coincide con la referencia. Como la mayoría de esos proyectos son cortos, esta
comprobación ejercita sobre todo la semana tipo y la herencia; las excepciones están comprobadas por § 4.3 y § 6, y
con `dump/c.mpp`, cuyo calendario «Calendario lunes - viernes» (ID único 3) trabaja de lunes a sábado de 08:00 a 13:00
y de 15:00 a 18:00, no trabaja los domingos y tiene cuatro excepciones no laborables: 2025-12-08, 2025-12-09,
2025-12-25 y 2026-01-01. La precedencia entre excepciones solapadas (paso 1) se documenta según el lector actual; las
muestras `calendar-exception-precedence*.mpp` existen para comprobarla (documento 13).
